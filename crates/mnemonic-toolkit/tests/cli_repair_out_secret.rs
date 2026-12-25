//! `mnemonic repair --ms1 --out FILE` keeps the repaired secret off stdout
//! (ms-cli `design/SPEC_daybreak_ms1.md` 1.1 DP2 and DP3, section 9), and the
//! file remedy the private-key advisory prints works in bash, zsh and fish
//! (1.1 DP1).
//!
//! Public vectors only (BIP-39 entropy zero, the BIP-93 share vectors, the
//! mk-codec corpus).

#![cfg(unix)]

use assert_cmd::Command;
use std::os::unix::fs::PermissionsExt;

const GOOD: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
/// `GOOD` with its last symbol wrong.
const BAD: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7p";
/// The BIP-93 secret at index `s`, one symbol wrong: corrected, not a card.
const NOT_A_CARD: &str = "ms12testsqqqqqqqqqqqqqqqqqqqqqqqqqqqqkwe5qqrp6ykwa";
const MK1: [&str; 2] = [
    "mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l",
    "mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn",
];
const BECH32: &[u8] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";

struct Run {
    code: Option<i32>,
    out: String,
    err: String,
}

fn repair(args: &[&str], stdin: &str) -> Run {
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("repair")
        .args(args)
        .write_stdin(format!("{stdin}\n"))
        .output()
        .unwrap();
    Run {
        code: o.status.code(),
        out: String::from_utf8_lossy(&o.stdout).into_owned(),
        err: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

fn assert_private_file(p: &std::path::Path) {
    assert_eq!(std::fs::read_to_string(p).unwrap(), format!("{GOOD}\n"));
    let mode = std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "{mode:o}");
}

/// One data character dropped (an indel, recovered with `--max-indel 1`).
fn dropped() -> String {
    let mut s = GOOD.to_string();
    s.remove(4);
    s
}

/// `dropped()` with one more character wrong (needs `--max-subst 1`).
fn dropped_and_flipped() -> String {
    let mut s = dropped().into_bytes();
    let pos = BECH32.iter().position(|&b| b == s[8]).unwrap();
    s[8] = BECH32[(pos + 1) % 32];
    String::from_utf8(s).unwrap()
}

#[test]
fn repair_out_text_prints_no_report() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("o.ms1");
    let r = repair(&["--ms1", "-", "--out", f.to_str().unwrap()], BAD);
    assert_eq!(r.code, Some(20), "{}", r.err);
    assert_eq!(r.out, "");
    assert!(
        r.err
            .contains("repair: wrote the private file. Corrected symbols: 1\n"),
        "{}",
        r.err
    );
    assert!(!r.err.contains("warning: stdout"), "{}", r.err);
    assert!(!r.err.contains(&GOOD[4..30]), "{}", r.err);
    assert_private_file(&f);
}

#[test]
fn repair_out_json_prints_positions_only() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("o.ms1");
    let r = repair(&["--ms1", "-", "--out", f.to_str().unwrap(), "--json"], BAD);
    assert_eq!(r.code, Some(20), "{}", r.err);
    assert_eq!(
        r.out,
        "{\"schema_version\":\"1\",\"kind\":\"ms1\",\"verdict\":\"candidate\",\
         \"repairs\":[{\"chunk_index\":0,\"corrected_positions\":[{\"position\":46}]}]}\n"
    );
    assert!(r.err.contains("Corrected symbols: 1"), "{}", r.err);
    assert!(!r.err.contains("warning: stdout"), "{}", r.err);
    assert_private_file(&f);
}

#[test]
fn repair_out_clean_string_prints_nothing_and_counts_zero() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("o.ms1");
    let r = repair(&["--ms1", "-", "--out", f.to_str().unwrap()], GOOD);
    assert_eq!((r.code, r.out.as_str()), (Some(0), ""), "{}", r.err);
    assert!(r.err.contains("Corrected symbols: 0"), "{}", r.err);
    assert_private_file(&f);
}

#[test]
fn repair_out_not_a_card_shows_no_string() {
    for json in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("o.ms1");
        let mut a = vec!["--ms1", "-", "--out", f.to_str().unwrap()];
        if json {
            a.push("--json");
        }
        let r = repair(&a, NOT_A_CARD);
        assert_eq!(r.code, Some(22), "{}", r.err);
        assert!(!f.exists());
        assert!(!r.out.contains("qqqqqqqq"), "{}", r.out);
        assert!(!r.err.contains("qqqqqqqq"), "{}", r.err);
        assert!(
            r.err
                .contains("was not written: the corrected string is not a card"),
            "{}",
            r.err
        );
        if json {
            let v: serde_json::Value = serde_json::from_str(&r.out).unwrap();
            assert_eq!(v["not_a_card"]["kind"], "IsShareNotSingleString", "{v}");
            assert!(v.get("corrected_chunks").is_none(), "{v}");
        } else {
            assert_eq!(r.out, "");
        }
    }
}

#[test]
fn repair_out_indel_recovery_prints_no_string() {
    for json in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("o.ms1");
        let mut a = vec![
            "--ms1",
            "-",
            "--max-indel",
            "1",
            "--out",
            f.to_str().unwrap(),
        ];
        if json {
            a.push("--json");
        }
        let r = repair(&a, &dropped());
        assert_eq!(r.code, Some(16), "{}", r.err);
        assert!(!r.out.contains(&GOOD[4..30]), "{}", r.out);
        assert!(r.err.contains("Corrected symbols: 1"), "{}", r.err);
        assert_private_file(&f);
        if json {
            let v: serde_json::Value = serde_json::from_str(&r.out).unwrap();
            assert_eq!(v["status"], "unique", "{v}");
            assert!(v["candidates"][0].get("recovered").is_none(), "{v}");
            assert_eq!(v["candidates"][0]["indel_count"], 1, "{v}");
        } else {
            assert_eq!(r.out, "");
        }
    }
}

#[test]
fn repair_out_substitution_candidate_is_not_shown() {
    for json in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("o.ms1");
        let mut a = vec![
            "--ms1",
            "-",
            "--max-indel",
            "1",
            "--max-subst",
            "1",
            "--out",
            f.to_str().unwrap(),
        ];
        if json {
            a.push("--json");
        }
        let r = repair(&a, &dropped_and_flipped());
        assert_eq!(r.code, Some(20), "{}", r.err);
        assert!(!f.exists(), "{}", r.err);
        assert!(!r.out.contains(&GOOD[4..30]), "{}", r.out);
        assert!(
            r.err.contains("run again without --out to see it"),
            "{}",
            r.err
        );
        assert!(!r.err.contains("warning: stdout"), "{}", r.err);
    }
}

/// Only the ms1 goes to the file; a public card of the same run still prints.
#[test]
fn repair_out_keeps_the_public_report_of_a_mixed_call() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("o.ms1");
    let r = repair(
        &[
            "--ms1",
            "-",
            "--mk1",
            MK1[0],
            "--mk1",
            MK1[1],
            "--out",
            f.to_str().unwrap(),
        ],
        BAD,
    );
    assert_eq!(r.code, Some(20), "{}", r.err);
    assert!(
        r.out.contains(MK1[0]) && r.out.contains(MK1[1]),
        "{}",
        r.out
    );
    assert!(!r.out.contains(&GOOD[4..30]), "{}", r.out);
    assert!(r.err.contains("note: stdout is watch-only"), "{}", r.err);
    assert!(!r.err.contains("warning: stdout"), "{}", r.err);
    assert_private_file(&f);
}

/// `--out` that reaches stdout or stderr under another name is refused before
/// any read: the ms1 is on neither stream and nothing says it was written.
#[test]
fn repair_out_naming_an_open_stream_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("link");
    std::os::unix::fs::symlink("/dev/stdout", &link).unwrap();
    let mut names = vec![link.to_str().unwrap(), "/dev/./stdout", "/dev/stderr"];
    if cfg!(target_os = "linux") {
        names.push("/proc/thread-self/fd/1");
    }
    for name in names {
        for json in [false, true] {
            let mut a = vec!["--ms1", "-", "--out", name];
            if json {
                a.push("--json");
            }
            let r = repair(&a, BAD);
            assert_eq!(r.code, Some(8), "{name}: {}{}", r.out, r.err);
            assert!(!r.out.contains(&GOOD[4..30]), "{name}: {}", r.out);
            assert!(!r.err.contains(&GOOD[4..30]), "{name}: {}", r.err);
            assert!(
                !r.err.contains("wrote the private file"),
                "{name}: {}",
                r.err
            );
        }
    }
}

/// The advisory offers `--out FILE` only where the same call with `--out FILE`
/// writes the file.
#[test]
fn advisory_offers_out_only_where_out_works() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.txt");
    std::fs::write(&bad, format!("{BAD}\n")).unwrap();
    let bad = bad.to_str().unwrap();
    let subst = dropped_and_flipped();
    for (args, stdin, offered) in [
        (&["--ms1", "-"][..], BAD, true),
        (&["--ms1", "--in", bad][..], "", true),
        (&["-"][..], BAD, false),
        (&["--in", bad][..], "", false),
        (
            &["--ms1", "-"][..],
            "ms12testsqqqqqqqqqqqqqqqqqqqqqqqqqqqqkwe5qqrp6ykwa",
            false,
        ),
        (
            &["--ms1", "-", "--max-indel", "1", "--max-subst", "1"][..],
            subst.as_str(),
            false,
        ),
    ] {
        let r = repair(args, stdin);
        assert!(
            r.err.contains("warning: stdout carries private key"),
            "{}",
            r.err
        );
        assert_eq!(
            r.err.contains("rerun with --out FILE"),
            offered,
            "{args:?}: {}",
            r.err
        );
        let f = dir.path().join("o.ms1");
        let mut a = args.to_vec();
        a.extend(["--out", f.to_str().unwrap()]);
        let r = repair(&a, stdin);
        assert_eq!(f.exists(), offered, "{args:?}: {}", r.err);
        let _ = std::fs::remove_file(&f);
    }
}

/// The advisory's file remedy, run as printed in each shell installed here,
/// against an existing file of mode 0644. bash must be present.
#[test]
fn advisory_file_remedy_runs_in_bash_zsh_and_fish() {
    let first = repair(&["--ms1", "-"], BAD);
    let advice = first
        .err
        .lines()
        .find(|l| l.starts_with("warning: stdout carries private key material"))
        .unwrap_or_else(|| panic!("no advisory: {}", first.err));
    assert!(!advice.contains("noclobber"), "{advice}");
    assert!(!advice.contains("> file"), "{advice}");
    let remedy = advice
        .split_once("rerun with ")
        .and_then(|(_, r)| r.split_once(", which writes it owner-only"))
        .unwrap_or_else(|| panic!("no --out remedy: {advice}"))
        .0;
    assert_eq!(remedy, "--out FILE");
    let line = format!(
        "$M repair --ms1 - {} < bad.txt",
        remedy.replace("FILE", "file.txt")
    );
    let bin = assert_cmd::cargo::cargo_bin("mnemonic");
    for (shell, flags) in [
        ("bash", &["--norc", "--noprofile"][..]),
        ("zsh", &["-f"][..]),
        ("fish", &["--no-config"][..]),
    ] {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("bad.txt"), format!("{BAD}\n")).unwrap();
        let f = dir.path().join("file.txt");
        std::fs::write(&f, "OLD\n").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
        let o = match std::process::Command::new(shell)
            .args(flags)
            .args(["-c", &line])
            .current_dir(dir.path())
            .env("M", &bin)
            .env("HOME", dir.path())
            .output()
        {
            Ok(o) => o,
            Err(e) if shell != "bash" && e.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("{shell} is not installed; not run");
                continue;
            }
            Err(e) => panic!("{shell}: {e}"),
        };
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(20), "{shell}: {err}");
        assert_eq!(String::from_utf8_lossy(&o.stdout), "", "{shell}");
        assert_private_file(&f);
        eprintln!("{shell}: ran `{line}`");
    }
}

/// The advisory says "screen" on a terminal and "encrypt" on a pipe, each with
/// the `--out FILE` offer only where `--out` works (util-linux `script`).
#[cfg(target_os = "linux")]
#[test]
fn terminal_advisory_names_the_screen() {
    const HEAD: &str = "warning: stdout carries private key material (can spend) \u{2014} ";
    const SCREEN: &str =
        "it is on this screen and in the terminal's scrollback: clear both when done";
    const ENCRYPT: &str = "encrypt it (e.g. '| age -e ...')";
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("bad.txt"), format!("{BAD}\n")).unwrap();
    let bin = assert_cmd::cargo::cargo_bin("mnemonic");
    for (args, on_terminal, on_pipe) in [
        (
            "--ms1 -",
            " (or rerun with --out FILE)",
            " or rerun with --out FILE, which writes it owner-only",
        ),
        ("-", "", ""),
    ] {
        let line = format!("\"$M\" repair {args} < bad.txt");
        let o = std::process::Command::new("script")
            .args(["-qec", &line, "/dev/null"])
            .current_dir(dir.path())
            .env("M", &bin)
            .env("SHELL", "/bin/sh")
            .stdin(std::process::Stdio::null())
            .output()
            .expect("util-linux script");
        let screen = String::from_utf8_lossy(&o.stdout).replace('\r', "");
        let lines: Vec<&str> = screen
            .lines()
            .filter(|l| l.contains("private key material"))
            .collect();
        assert_eq!(lines.len(), 1, "{args}: {screen}");
        assert!(
            lines[0].ends_with(&format!("{HEAD}{SCREEN}{on_terminal}")),
            "{args}: {}",
            lines[0]
        );
        let r = repair(&args.split(' ').collect::<Vec<_>>(), BAD);
        assert!(
            r.err
                .lines()
                .any(|l| l == format!("{HEAD}{ENCRYPT}{on_pipe}")),
            "{args}: {}",
            r.err
        );
    }
}

#[test]
fn uppercase_index_s_repair_is_lowercase() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("upper.ms1");
    let r = repair(
        &["--ms1", "-", "--out", f.to_str().unwrap()],
        &BAD.to_ascii_uppercase(),
    );
    assert_eq!(r.code, Some(20), "{}", r.err);
    assert_eq!(std::fs::read_to_string(f).unwrap().trim(), GOOD);
}
