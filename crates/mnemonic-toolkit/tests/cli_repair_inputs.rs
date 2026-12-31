//! `mnemonic repair`'s closed input gaps for ms1, mk1 and md1
//! (design/SPEC_repair_move.md §2.1, §3.2 items 4 and 7, §4.2 ms-1, ms-3,
//! ms-4, ms-6, md-1, mk-3; §7 items 3 and 4).
//!
//! Public vectors only: the toolkit's own `tests/cli_repair.rs` ms1 and mk1
//! strings (ms-codec's and mk-codec's corpora).

use assert_cmd::Command;

const OK: i32 = 0;
const INVALID: i32 = 2;
const REFUSED: i32 = 8;
const IO: i32 = 32;

const MS1: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
const MK1: &str =
    "mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn";

fn mnemonic() -> Command {
    Command::cargo_bin("mnemonic").unwrap()
}

fn run(args: &[&str], stdin: &str) -> (Option<i32>, String, String) {
    let o = mnemonic().args(args).write_stdin(stdin).output().unwrap();
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

fn private_file(dir: &std::path::Path, name: &str, body: &str) -> std::path::PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, body).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    p
}

/// §3.2 item 4 (Batch 5b): a positional ms1 is taken as given on the four
/// HRP-routing verbs with a warning, never refused (8), echoing nothing.
#[test]
fn positional_ms1_is_warned_on_the_four_verbs() {
    for verb in [
        vec!["repair"],
        vec!["inspect"],
        vec!["verify-bundle", "--network", "mainnet"],
        vec!["xpub-search"],
    ] {
        let mut a = verb.clone();
        a.push(MS1);
        let (code, out, err) = run(&a, "");
        assert_ne!(code, Some(REFUSED), "{a:?}: {err}");
        assert!(
            err.starts_with("warning: argument ")
                && err.contains("looks like a secret (an ms1 share)"),
            "{a:?}: {err}"
        );
        // `repair` prints the card it read: its output, not an echo.
        if a[0] != "repair" {
            assert!(!out.contains(&MS1[4..30]), "{a:?}");
        }
        assert!(!err.contains(&MS1[4..30]), "{a:?}: {err}");
        assert!(
            err.contains("YOUR SHELL MAY HAVE KEPT THIS COMMAND"),
            "{a:?}: {err}"
        );
    }
}

/// §3.2 item 4: the shape needs 48 or more bech32 characters, so short
/// `ms1`-led words and file names are not refused.
#[test]
fn ms1_led_file_names_are_not_refused() {
    let dir = tempfile::tempdir().unwrap();
    let p = private_file(dir.path(), "ms1-2026-08-23-backup.txt", &format!("{MS1}\n"));
    let o = mnemonic()
        .current_dir(dir.path())
        .args(["repair", "--ms1", "--in"])
        .arg(p.file_name().unwrap())
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(OK), "{o:?}");
    assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), MS1);
}

/// §2.1: `--ms1` reads `-`, `@env:VAR`, or `--in FILE` when given no value;
/// the positional `-` reads stdin lines routed by HRP.
#[test]
fn ms1_private_channels() {
    let (code, out, err) = run(&["repair", "-"], &format!("  \t{MS1}  \r\n"));
    assert_eq!((code, out.trim()), (Some(OK), MS1), "{err}");
    let (code, out, err) = run(&["repair", "--ms1", "-"], &format!("{MS1}\n"));
    assert_eq!((code, out.trim()), (Some(OK), MS1), "{err}");
    let (code, out, err) = run(&["repair", "-"], &format!("{MS1}\n"));
    assert_eq!((code, out.trim()), (Some(OK), MS1), "{err}");
    let o = mnemonic()
        .env("REPAIR_TEST_MS1", MS1)
        .args(["repair", "--ms1", "@env:REPAIR_TEST_MS1"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(OK));
    assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), MS1);
    // `--ms1` with no value and no `--in` is a usage error.
    let (code, _, err) = run(&["repair", "--ms1"], "");
    assert_eq!(code, Some(64), "{err}");
}

/// §4.2 ms-3: a wrapped card joins only when no single line has a valid ms1
/// length and the joined text does.
#[test]
fn wrapped_ms1_joins() {
    let dir = tempfile::tempdir().unwrap();
    let p = private_file(
        dir.path(),
        "wrapped.txt",
        &format!("{}\n{}\n", &MS1[..25], &MS1[25..]),
    );
    let (code, out, err) = run(&["repair", "--ms1", "--in", p.to_str().unwrap()], "");
    assert_eq!(code, Some(OK), "{err}");
    assert_eq!(out.trim(), MS1);
}

/// §4.2 ms-1: `--ms1 --out FILE` writes the repaired string to a private
/// file; a failed repair writes nothing.
#[test]
fn ms1_out_writes_a_private_artifact() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("o.txt");
    let (code, _, err) = run(
        &["repair", "--ms1", "-", "--out", out.to_str().unwrap()],
        &format!("{MS1}\n"),
    );
    assert_eq!(code, Some(OK), "{err}");
    assert_eq!(std::fs::read_to_string(&out).unwrap().trim(), MS1);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&out).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "{mode:o}");
    }
    let out2 = dir.path().join("o2.txt");
    let (code, _, _) = run(
        &["repair", "--ms1", "-", "--out", out2.to_str().unwrap()],
        "notacard\n",
    );
    assert_eq!(code, Some(INVALID));
    assert!(!out2.exists(), "a failed repair writes nothing");
}

/// §4.2 mk-3, §7 item 4: U+212A in the HRP and a non-ASCII data part are
/// refused before decoding.
#[test]
fn non_ascii_card_strings_are_refused_before_decoding() {
    let kelvin = format!("m\u{212A}{}", &MK1[2..]);
    let (code, _, err) = run(&["repair", &kelvin], "");
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(err.contains("outside ASCII"), "{err}");
    let accented = format!("{}\u{e9}", &MK1[..MK1.len() - 1]);
    let (code, _, err) = run(&["repair", "--mk1", &accented], "");
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(err.contains("outside ASCII"), "{err}");
}

/// §3.2 item 7: `UnknownHrp` echoes nothing, for argv, stdin and `--in`.
#[test]
fn unknown_hrp_never_echoes() {
    let junk = "zzqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq";
    let (code, _, err) = run(&["repair", junk], "");
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(err.contains("expected one of: ms1, mk1, md1, mt1"), "{err}");
    assert!(!err.contains("zzqq"), "{err}");
    let (code, _, err) = run(&["repair", "-"], &format!("{junk}\n"));
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(err.contains("line 1 of stdin"), "{err}");
    assert!(err.contains("expected one of: ms1, mk1, md1, mt1"), "{err}");
    assert!(!err.contains("zzqq"), "{err}");
    let (code, _, err) = run(&["inspect", junk], "");
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(!err.contains("zzqq"), "{err}");
}

/// §2.1 md-1, mk-1: `--in` lines route by HRP and combine with typed strings.
#[test]
fn in_file_routes_mk1_with_a_typed_string() {
    let dir = tempfile::tempdir().unwrap();
    let p = private_file(dir.path(), "mk.txt", &format!("{MK1}\n"));
    let (code, _, err) = run(&["repair", "--in", p.to_str().unwrap()], "");
    assert_ne!(code, Some(IO), "{err}");
    assert!(
        !err.contains("does not begin with a recognized HRP"),
        "{err}"
    );
}

// ---- T1 whole-diff review r1 ------------------------------------------------

const REPAIRED: i32 = 16;

/// M5, §7 item 2a: prefix damage under the elided shape, typed to its flag,
/// is recovered by the indel search as before T1 (16): `mkqq…` (the `1`
/// lost) and `mdlqq…` (the `1` read as `l`), on public multi-chunk sets.
#[test]
fn prefix_damaged_typed_values_recover_under_max_indel() {
    const MK1_C0: &str = "mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l";
    const MD1: [&str; 3] = [
        "md1plmxzssqyq802gggqpsq95peutks2x4zsqqqqqqy55aq4vsmnhy4s6j40htjz6gcz6k",
        "md1plmxzss9cn5j59s3jnsrcrhnlagpftrf9apnc3m9fy8uqfc85cha4nc5ht24nzp7mkm",
        "md1plmxzssgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xc94ng595puywp4",
    ];
    let mk_lost = format!("mk{}", &MK1_C0[3..]);
    let (code, out, err) = run(
        &[
            "repair",
            "--mk1",
            &mk_lost,
            "--mk1",
            MK1,
            "--max-indel",
            "1",
        ],
        "",
    );
    assert_eq!(code, Some(REPAIRED), "{err}");
    assert!(out.contains(MK1_C0), "{out}");
    let md_l = format!("mdl{}", &MD1[0][3..]);
    let (code, out, err) = run(
        &[
            "repair",
            "--md1",
            &md_l,
            "--md1",
            MD1[1],
            "--md1",
            MD1[2],
            "--max-indel",
            "1",
        ],
        "",
    );
    assert_eq!(code, Some(REPAIRED), "{err}");
    assert!(out.contains(MD1[0]), "{out}");
}

/// M11, §4.2 ms-1: `--out` does not write an indel candidate that needed a
/// substitution (a VERIFY-ME candidate a file would hold without its
/// warning); stderr says so. Under `--out` stdout does not carry it either
/// (DP3); running again without `--out` shows it.
#[test]
fn out_does_not_write_a_substitution_candidate() {
    const BECH32: &[u8] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    // One data character dropped, then one flipped (cli_indel.rs's row).
    let mut bad: Vec<u8> = MS1.bytes().collect();
    bad.remove(3 + 1);
    let at = 3 + 5;
    let pos = BECH32.iter().position(|&b| b == bad[at]).unwrap();
    bad[at] = BECH32[(pos + 1) % 32];
    let bad = String::from_utf8(bad).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("o.txt");
    let (code, stdout, err) = run(
        &[
            "repair",
            "--ms1",
            "-",
            "--max-indel",
            "1",
            "--max-subst",
            "1",
            "--out",
            out.to_str().unwrap(),
        ],
        &format!("{bad}\n"),
    );
    assert_eq!(code, Some(20), "{err}");
    assert!(
        !out.exists(),
        "a substitution candidate is not filed:\n{err}"
    );
    assert!(err.contains("was not written"), "{err}");
    assert!(err.contains("substitution"), "{err}");
    assert_eq!(stdout, "", "nothing on stdout under --out");
    let (_, stdout, _) = run(
        &[
            "repair",
            "--ms1",
            "-",
            "--max-indel",
            "1",
            "--max-subst",
            "1",
        ],
        &format!("{bad}\n"),
    );
    assert!(stdout.contains(MS1), "the candidate is on stdout: {stdout}");
}

/// `--out` may not overwrite the `--in` file of an ms1 repair (§2.1): the
/// damaged copy is the evidence, and the refusal comes before any read.
#[test]
fn ms1_out_may_not_name_the_in_file() {
    let dir = tempfile::tempdir().unwrap();
    let damaged = format!("{}z{}", &MS1[..20], &MS1[21..]);
    let p = private_file(dir.path(), "in.txt", &format!("{damaged}\n"));
    let ps = p.to_str().unwrap();
    let (code, _, err) = run(&["repair", "--ms1", "--in", ps, "--out", ps], "");
    assert_eq!(code, Some(REFUSED), "{err}");
    assert_eq!(std::fs::read_to_string(&p).unwrap().trim(), damaged);
}

#[test]
fn padded_ms1_argument() {
    let (code, _, _) = run(&["repair", "--ms1", &format!("  {MS1} ")], "");
    assert_eq!(code, Some(OK));
}

#[cfg(unix)]
#[test]
fn ms1_out_preserves_stdin_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let source = private_file(dir.path(), "source", MS1);
    let alias = dir.path().join("alias");
    std::fs::hard_link(&source, &alias).unwrap();
    for path in [&source, &alias] {
        let result = std::process::Command::new(assert_cmd::cargo::cargo_bin("mnemonic"))
            .args(["repair", "--ms1", "-", "--out"])
            .arg(path)
            .stdin(std::fs::File::open(&source).unwrap())
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(REFUSED), "stdin alias accepted");
        assert_eq!(std::fs::read_to_string(path).unwrap(), MS1);
    }
}
