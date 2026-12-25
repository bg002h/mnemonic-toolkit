//! FIX_in_dash_stdin (§6j J1): `-` is stdin for the input-file flags, `repair --in -`, `inspect -`.
//!
//! One test per R row of `design/FIX_in_dash_stdin.rows.tsv` (the exact commands, run under
//! `bash -c` in a fresh empty directory with the built `mnemonic` first on PATH, stdin `/dev/null`
//! unless the row redirects it). An `O` row gives the same input by a file or an existing stdin
//! flag; its R row equals it after the fix, except where a test names a changed label.

use std::collections::HashMap;
use std::process::{Command, Stdio};

const ROWS: &str = include_str!("../../../design/FIX_in_dash_stdin.rows.tsv");

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn row_cmd(id: &str) -> String {
    let m: HashMap<&str, &str> = ROWS
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('\t'))
        .collect();
    m.get(id)
        .unwrap_or_else(|| panic!("row {id} missing from the rows file"))
        .to_string()
}

fn run(id: &str) -> Out {
    let cmd = row_cmd(id);
    let dir = tempfile::tempdir().unwrap();
    let bin = std::path::Path::new(env!("CARGO_BIN_EXE_mnemonic"))
        .parent()
        .unwrap()
        .to_path_buf();
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let fixtures = format!("{}/tests/fixtures", env!("CARGO_MANIFEST_DIR"));
    let o = Command::new("bash")
        .arg("-c")
        .arg(&cmd)
        .current_dir(dir.path())
        .env("PATH", path)
        .env("TKFIX", fixtures)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    Out {
        code: o.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

/// Replace every "estimated <number> s" with "estimated N s": the derive estimate on stderr is
/// measured, so it differs between two runs of the same command.
fn mask_estimate(s: &str) -> String {
    const KEY: &str = "estimated ";
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find(KEY) {
        let after = &rest[i + KEY.len()..];
        let n = after
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(after.len());
        if n > 0 && after[n..].starts_with(" s") {
            out.push_str(&rest[..i + KEY.len()]);
            out.push('N');
            rest = &after[n..];
        } else {
            out.push_str(&rest[..i + KEY.len()]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// R equals O in exit code, stdout and stderr (stderr with the measured derive estimate masked).
fn same(r: &str, o: &str) -> Out {
    let (a, b) = (run(r), run(o));
    assert_eq!(a.code, b.code, "{r} vs {o} exit; {r} stderr: {}", a.stderr);
    assert_eq!(a.stdout, b.stdout, "{r} vs {o} stdout");
    assert_eq!(
        mask_estimate(&a.stderr),
        mask_estimate(&b.stderr),
        "{r} vs {o} stderr; unmasked {r}: {}; unmasked {o}: {}",
        a.stderr,
        b.stderr
    );
    a
}

#[test]
fn in_dash_r1_message_file() {
    let a = same("R1", "O1");
    assert_eq!(a.code, 0);
}

#[test]
fn in_dash_r2_nostr_secret_file() {
    let a = same("R2", "O2");
    assert_eq!(a.code, 0);
}

#[test]
fn in_dash_r3_sp_secret_file() {
    let a = same("R3", "O3");
    assert_eq!(a.code, 0);
}

#[test]
fn in_dash_r4_sp_secret_file_and_passphrase_dash() {
    let a = same("R4", "O4");
    assert_eq!(a.code, 2);
}

#[test]
fn in_dash_r5_electrum_password_file() {
    let a = same("R5", "O5");
    assert_eq!(a.code, 0);
}

#[test]
fn in_dash_r6_electrum_ciphertext_and_password_file() {
    let a = same("R6", "O6");
    assert_eq!(a.code, 64);
}

#[test]
fn in_dash_r7_import_wallet_password_file() {
    let a = same("R7", "O7");
    assert_eq!(a.code, 0);
}

#[test]
fn in_dash_r8_bsms_round1() {
    let a = same("R8", "O8");
    assert_eq!(a.code, 0);
}

#[test]
fn in_dash_r9_bsms_round1_twice() {
    let a = run("R9");
    assert_eq!(a.code, 64);
    assert!(
        a.stderr
            .contains("--bsms-round1 and --bsms-round1 all read stdin;"),
        "{}",
        a.stderr
    );
}

#[test]
fn in_dash_r10_bundle_descriptor_file() {
    let a = same("R10", "O10");
    assert_eq!(a.code, 0);
}

#[test]
fn in_dash_r11_bundle_descriptor_and_passphrase() {
    let a = run("R11");
    assert_eq!(a.code, 64);
    assert!(
        a.stderr.contains(
            "error: --passphrase - and --descriptor-file - all read stdin; only one input can come from stdin per invocation"
        ),
        "{}",
        a.stderr
    );
}

#[test]
fn in_dash_r12_verify_bundle_bundle_json() {
    let a = same("R12", "O12");
    assert_eq!(a.code, 0);
}

#[test]
fn in_dash_r13_verify_bundle_descriptor_file() {
    let a = same("R13", "O13");
    assert_eq!(a.code, 0);
}

#[test]
fn in_dash_r14_verify_bundle_two_dashes() {
    let a = run("R14");
    assert_eq!(a.code, 64);
    assert!(
        a.stderr.contains(
            "error: --bundle-json - and --descriptor-file - all read stdin; only one input can come from stdin per invocation"
        ),
        "{}",
        a.stderr
    );
}

#[test]
fn in_dash_r15_address_of_seed_descriptor_file() {
    let a = same("R15", "O15");
    assert_eq!(a.code, 0);
}

#[test]
fn in_dash_r16_candidates_file() {
    let a = run("R16");
    let o = run("O16");
    assert_eq!(a.code, 0, "{}", a.stderr);
    assert_eq!(a.code, o.code);
    assert_eq!(a.stdout, o.stdout);
    assert!(a.stdout.contains("candidate on line 2"), "{}", a.stdout);
    assert!(
        a.stderr
            .contains("note: stdin holds candidate passphrases — treat as sensitive"),
        "{}",
        a.stderr
    );
    assert!(o.stderr.contains("holds candidate passphrases"));
    assert!(!o.stderr.contains("note: stdin holds"));
}

#[test]
fn in_dash_r17_candidates_and_phrase_stdin() {
    let a = run("R17");
    assert_eq!(a.code, 64);
    assert!(
        a.stderr.contains(
            "error: --phrase-stdin/--ms1-stdin and --passphrase-candidates-file - all read stdin; only one input can come from stdin per invocation"
        ),
        "{}",
        a.stderr
    );
}

#[test]
fn in_dash_r18_repair_in() {
    let a = same("R18", "O18");
    assert_eq!(a.code, 0);
}

#[test]
fn in_dash_r19_repair_in_and_dash() {
    let a = same("R19", "O19");
    assert_eq!(a.code, 64);
    assert!(
        a.stderr
            .contains("error: repair: `-` was given twice; stdin can be read once. Give `-` once."),
        "{}",
        a.stderr
    );
}

#[test]
fn in_dash_r20_repair_in_empty() {
    let a = same("R20", "O20");
    assert_eq!(a.code, 2);
    assert!(a
        .stderr
        .contains("error: repair: no strings were read (the input held no non-blank line)"));
}

#[test]
fn in_dash_r21_repair_in_dot_slash_dash() {
    let a = run("R21");
    assert_eq!(a.code, 0, "{}", a.stderr);
}

#[test]
fn in_dash_r22_inspect_dash() {
    let a = same("R22", "O22");
    assert_eq!(a.code, 0);
}

#[test]
fn in_dash_r23_inspect_two_dashes() {
    let a = run("R23");
    assert_eq!(a.code, 64);
    assert!(
        a.stderr
            .contains("error: inspect: at most one `-` (stdin) value across all inspect inputs"),
        "{}",
        a.stderr
    );
}

#[test]
fn in_dash_r24_inspect_dash_and_mk1_dash() {
    let a = run("R24");
    assert_eq!(a.code, 64);
    assert!(
        a.stderr
            .contains("error: inspect: at most one `-` (stdin) value across all inspect inputs"),
        "{}",
        a.stderr
    );
}

#[test]
fn in_dash_r25_inspect_dash_empty() {
    let a = run("R25");
    assert_eq!(a.code, 2);
    assert!(
        a.stderr
            .contains("error: inspect: stdin (`-`) yielded no non-blank chunks"),
        "{}",
        a.stderr
    );
}

#[test]
fn in_dash_r26_secret_file_dot_slash_dash() {
    let a = run("R26");
    assert_eq!(a.code, 0, "{}", a.stderr);
}

#[test]
fn in_dash_r27_inspect_dash_bad_line() {
    let a = run("R27");
    let repair = run("O27");
    assert_eq!(repair.code, a.code);
    assert_eq!(repair.stdout, a.stdout);
    assert_eq!(
        repair.stderr,
        a.stderr.replace("mk1, md1)", "mk1, md1, mt1)")
    );
    assert_eq!(a.code, 2);
    assert!(
        a.stderr.contains(
            "error: line 1 of stdin (3 characters) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1); the value is not shown"
        ),
        "{}",
        a.stderr
    );
}

#[test]
fn in_dash_r28_blob_and_password_file() {
    let a = run("R28");
    assert_eq!(a.code, 64);
    assert!(
        a.stderr
            .contains("error: --blob=- and --decrypt-password-file - cannot both read from stdin"),
        "{}",
        a.stderr
    );
}

#[test]
fn in_dash_r29_phrase_stdin_and_descriptor_file() {
    let a = run("R29");
    assert_eq!(a.code, 64);
    assert!(
        a.stderr.contains(
            "error: --phrase-stdin/--ms1-stdin and --descriptor-file - all read stdin; only one input can come from stdin per invocation"
        ),
        "{}",
        a.stderr
    );
}

#[test]
fn in_dash_r30_repair_ms1_in() {
    let a = same("R30", "O30");
    assert_eq!(a.code, 0);
}

#[test]
fn in_dash_r31_repair_mt1_in() {
    let a = same("R31", "O31");
    assert_eq!(a.code, 0);
}

#[test]
fn in_dash_r32_bsms_round1_empty() {
    let a = same("R32", "O32");
    assert_eq!(a.code, 2);
    assert!(
        a.stderr.contains(
            "error: import-wallet: --bsms-round1: BIP-129 Round-1 record malformed: expected 5 lines (version / hex-TOKEN / KEY / description / SIG), got 0"
        ),
        "{}",
        a.stderr
    );
}

#[test]
fn in_dash_r33_inspect_dash_mt1_line() {
    let a = run("R33");
    assert_eq!(a.code, 2);
    assert!(
        a.stderr.contains(
            "error: line 1 of stdin (87 characters) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1); the value is not shown"
        ),
        "{}",
        a.stderr
    );
}

#[test]
fn mask_estimate_equal_when_only_seconds_differ() {
    let a = "x, estimated 0.1 s to derive; memory estimated 3 MB\n";
    let b = "x, estimated 12.5 s to derive; memory estimated 3 MB\n";
    assert_ne!(a, b);
    assert_eq!(mask_estimate(a), mask_estimate(b));
    assert_eq!(
        mask_estimate(a),
        "x, estimated N s to derive; memory estimated 3 MB\n"
    );
}

#[test]
fn mask_estimate_unequal_when_another_word_differs() {
    let a = "x, estimated 0.1 s to derive; memory estimated 3 MB\n";
    assert_ne!(
        mask_estimate(a),
        mask_estimate("y, estimated 0.1 s to derive; memory estimated 3 MB\n")
    );
    assert_ne!(
        mask_estimate(a),
        mask_estimate("x, estimated 0.1 s to derive; memory estimated 4 MB\n")
    );
}
