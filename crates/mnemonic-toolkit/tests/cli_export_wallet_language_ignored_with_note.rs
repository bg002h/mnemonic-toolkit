//! `export-wallet --language` is hidden and ignored with a note
//! (design/FIX_tk_deadcode_g3.md, dead-code sweep tk-6). Signet data only.

use assert_cmd::Command;
use serde_json::Value;

const TPUB: &str = "tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M";
const DESC: &str = "wpkh([73c5da0a/84'/1'/0']tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M/<0;1>/*)#gwycrcrh\n";
const WATCH_ONLY_NOTE: &str = "note: stdout is watch-only — public keys only, cannot spend\n";
const LANG_NOTE: &str = "note: export-wallet ignores --language: it reads only public keys, so no wordlist applies. Drop --language; a later release refuses it.\n";
const MS1: &str = "ms10entrsqgqszqgpqyqszqgpqyqszqgpqyqsz8ecw5r9pj3pk3";
const R6_ERROR: &str = "error: mnemonic export-wallet is watch-only by definition; supply only xpub/fingerprint/path slots. To produce an artifact that includes secret material, use 'mnemonic bundle'.";

fn bin() -> Command {
    Command::cargo_bin("mnemonic").expect("binary built")
}

fn base(extra: &[&str]) -> std::process::Output {
    let xpub = format!("@0.xpub={TPUB}");
    let mut args = vec![
        "export-wallet",
        "--scheme",
        "bip84",
        "--network",
        "signet",
        "--format",
        "descriptor",
        "--slot",
        &xpub,
        "--slot",
        "@0.fingerprint=73c5da0a",
        "--slot",
        "@0.path=m/84'/1'/0'",
    ];
    args.extend_from_slice(extra);
    bin().args(args).output().unwrap()
}

fn ms1_run(extra: &[&str]) -> std::process::Output {
    let slot = format!("@0.ms1={MS1}");
    let mut args = vec![
        "export-wallet",
        "--scheme",
        "bip84",
        "--network",
        "signet",
        "--format",
        "descriptor",
        "--slot",
        &slot,
    ];
    args.extend_from_slice(extra);
    bin().args(args).output().unwrap()
}

fn error_lines(out: &std::process::Output) -> Vec<String> {
    String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter(|l| l.starts_with("error: "))
        .map(str::to_string)
        .collect()
}

#[test]
fn export_wallet_language_ignored_with_note_exit0() {
    let out = base(&["--language", "japanese"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), DESC);
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        format!("{LANG_NOTE}{WATCH_ONLY_NOTE}")
    );
}

#[test]
fn export_wallet_language_any_value_ignored_with_note() {
    let out = base(&["--language", "klingon"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), DESC);
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        format!("{LANG_NOTE}{WATCH_ONLY_NOTE}")
    );
}

#[test]
fn export_wallet_language_ignored_with_note_before_from_import_json() {
    let out = bin()
        .args([
            "export-wallet",
            "--from-import-json",
            "/nonexistent-tk-dc-g3/envelope.json",
            "--network",
            "signet",
            "--language",
            "english",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(32));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        format!(
            "{LANG_NOTE}error: --from-import-json: read /nonexistent-tk-dc-g3/envelope.json: No such file or directory (os error 2)\n"
        )
    );
}

#[test]
fn export_wallet_help_omits_language() {
    let out = bin().args(["export-wallet", "--help"]).output().unwrap();
    assert!(out.status.success());
    assert!(!String::from_utf8_lossy(&out.stdout).contains("--language"));
}

#[test]
fn gui_schema_export_wallet_omits_language() {
    let out = bin().arg("gui-schema").output().unwrap();
    assert!(out.status.success());
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let has = |sub: &str| -> bool {
        let s = &v["subcommands"];
        let found = if let Some(arr) = s.as_array() {
            arr.iter().find(|e| e["name"] == sub).cloned()
        } else {
            s.get(sub).cloned()
        }
        .unwrap_or_else(|| panic!("subcommand {sub} missing"));
        found["flags"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["name"] == "--language")
    };
    assert!(!has("export-wallet"));
    assert!(has("bundle"));
}

#[test]
fn export_wallet_without_language_unchanged() {
    let out = base(&[]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), DESC);
}

#[test]
fn export_wallet_ms1_mnem_slot_refused_secret_input() {
    let out = ms1_run(&[]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert_eq!(error_lines(&out), vec![R6_ERROR.to_string()]);
}

#[test]
fn export_wallet_ms1_mnem_slot_with_language_refused_exit64() {
    let out = ms1_run(&["--language", "english"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert_eq!(error_lines(&out), vec![R6_ERROR.to_string()]);
}
