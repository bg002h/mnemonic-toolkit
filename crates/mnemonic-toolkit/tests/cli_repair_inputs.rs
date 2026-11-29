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
    "mk1qprsqhpp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nwa2n977sw6zh34rma0nh";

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

/// §3.2 item 4, §4.2 ms-6: a positional ms1 is 8 on the four HRP-routing
/// verbs, echoing nothing, where it used to warn and print.
#[test]
fn positional_ms1_is_refused_on_the_four_verbs() {
    for verb in [
        vec!["repair"],
        vec!["inspect"],
        vec!["verify-bundle", "--network", "mainnet"],
        vec!["xpub-search"],
    ] {
        let mut a = verb.clone();
        a.push(MS1);
        let (code, out, err) = run(&a, "");
        assert_eq!(code, Some(REFUSED), "{a:?}: {err}");
        assert!(out.is_empty(), "{a:?}");
        assert!(!err.contains(&MS1[4..30]), "{a:?}: {err}");
        assert!(err.contains("TO PURGE"), "{a:?}: {err}");
    }
}

/// §3.2 item 4: the shape needs 48 or more bech32 characters, so short
/// `ms1`-led words and file names are not refused.
#[test]
fn ms1_led_file_names_are_not_refused() {
    let dir = tempfile::tempdir().unwrap();
    let p = private_file(dir.path(), "ms1-2026-08-23-backup.txt", &format!("{MS1}\n"));
    let (code, out, err) = run(&["repair", "--ms1", "--in", p.to_str().unwrap()], "");
    assert_eq!(code, Some(OK), "{err}");
    assert_eq!(out.trim(), MS1);
}

/// §2.1: `--ms1` reads `-`, `@env:VAR`, or `--in FILE` when given no value;
/// the positional `-` reads stdin lines routed by HRP.
#[test]
fn ms1_private_channels() {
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
    assert!(!err.contains("zzqq"), "{err}");
    let (code, _, err) = run(&["repair", "-"], &format!("{junk}\n"));
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(err.contains("line 1 of stdin"), "{err}");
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
