//! Codex/Astra companion security fixes, 2026-12-03 (branch `fix/codex-security-1203`).
//!
//! RED on the base (a18e398a), GREEN after the fixes. The probes were first written by the
//! triage (`triage-codex-tk-1203.md`); the findings are graded in `grade-codex-register-1203.md`:
//!
//! - `codex-tk-wallet-id` (Important): `--expect-wallet-id` was skipped under `--origin`, and
//!   silently ignored on routes that never check it.
//! - `codex-tk-overwrite` (Critical, data loss): `--output` truncated any existing file, including
//!   the one that supplied the seed on stdin.
//! - `codex-tk-fingerprint-verified` (Minor): `verification.status` stays `verified`; the new
//!   additive `verification.checks` names which reference matched.
//! - `codex-tk-export-wallet-output-clobber` (Minor): the same no-clobber rule for `export-wallet`.
//!
//! The terminal-echo rows (`codex-tk-echo`) need a pty and live in `cli_f687_passphrase_channels.rs`.

use assert_cmd::Command;
use std::io::Write;

const PHRASE_A: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const ACCT_XPUB_BIP84: &str = "xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V";

fn mnemonic() -> Command {
    let mut c = Command::cargo_bin("mnemonic").expect("bin");
    c.arg("--allow-argv-secret");
    c
}

/// The keyless template md1 cards for `PHRASE_A` at `account` (bip84, mainnet).
fn template_md1(account: &str) -> Vec<String> {
    let out = mnemonic()
        .args([
            "bundle",
            "--scheme",
            "bip84",
            "--network",
            "mainnet",
            "--md1-form",
            "template",
            "--account",
            account,
            "--group-size",
            "0",
            "--slot",
            &format!("@0.phrase={PHRASE_A}"),
        ])
        .assert()
        .success();
    let s = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let mut v = vec![];
    let mut on = false;
    for l in s.lines() {
        if l.starts_with("# md1") {
            on = true;
            continue;
        }
        if on {
            if l.trim().is_empty() {
                break;
            }
            v.push(l.trim().to_string());
        }
    }
    v
}

fn bundle_wallet_id_hex(scheme: &str, network: &str, account: &str) -> Option<String> {
    let out = mnemonic()
        .args([
            "bundle",
            "--scheme",
            scheme,
            "--network",
            network,
            "--md1-form",
            "template",
            "--account",
            account,
            "--group-size",
            "0",
            "--slot",
            &format!("@0.phrase={PHRASE_A}"),
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    stderr
        .lines()
        .find_map(|l| l.trim().strip_prefix("wallet-id (hex):"))
        .map(|s| s.trim().to_string())
}

// ---------------------------------------------------------------------------
// codex-tk-wallet-id
// ---------------------------------------------------------------------------

/// `restore --origin <canonical path> --expect-wallet-id <wrong>` must refuse (exit 1).
#[test]
fn restore_expect_wallet_id_checked_under_explicit_origin() {
    let mut cmd = mnemonic();
    cmd.args([
        "restore",
        "--network",
        "mainnet",
        "--from",
        &format!("phrase={PHRASE_A}"),
        "--origin",
        "m/84'/0'/3'",
        "--expect-wallet-id",
        "deadbeefdeadbeef",
        "--json",
    ]);
    for c in template_md1("3") {
        cmd.arg("--md1").arg(c);
    }
    let out = cmd.assert().code(1);
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).to_string();
    assert!(stderr.contains("WALLET-ID MISMATCH"), "{stderr}");
    assert!(
        !stderr.contains("is not checked"),
        "the skip notice is gone: {stderr}"
    );
}

/// The id the bundle printed for account 3 matches when `--origin` names account 3.
#[test]
fn restore_expect_wallet_id_matches_under_explicit_origin() {
    let id = bundle_wallet_id_hex("bip84", "mainnet", "3").expect("id printed");
    let mut cmd = mnemonic();
    cmd.args([
        "restore",
        "--network",
        "mainnet",
        "--from",
        &format!("phrase={PHRASE_A}"),
        "--origin",
        "m/84'/0'/3'",
        "--expect-wallet-id",
        &id,
        "--json",
    ]);
    for c in template_md1("3") {
        cmd.arg("--md1").arg(c);
    }
    let out = cmd.assert().code(0);
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).to_string();
    assert!(stderr.contains("wallet-id verified"), "{stderr}");
}

/// A wrong id with a non-canonical `--origin` also refuses (the id covers the origin).
#[test]
fn restore_expect_wallet_id_canonical_id_refused_under_other_origin() {
    // The id printed for account 3 is NOT the id of the wallet at m/84'/0'/9'.
    let id = bundle_wallet_id_hex("bip84", "mainnet", "3").expect("id printed");
    let mut cmd = mnemonic();
    cmd.args([
        "restore",
        "--network",
        "mainnet",
        "--from",
        &format!("phrase={PHRASE_A}"),
        "--origin",
        "m/84'/0'/9'",
        "--expect-wallet-id",
        &id,
    ]);
    for c in template_md1("3") {
        cmd.arg("--md1").arg(c);
    }
    cmd.assert().code(1);
}

/// `verify-bundle --origin ... --expect-wallet-id <wrong>` must not report ok.
#[test]
fn verify_bundle_expect_wallet_id_checked_under_explicit_origin() {
    let out = mnemonic()
        .args([
            "bundle",
            "--scheme",
            "bip84",
            "--network",
            "mainnet",
            "--md1-form",
            "template",
            "--account",
            "7",
            "--slot",
            &format!("@0.phrase={PHRASE_A}"),
        ])
        .assert()
        .success();
    let s = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let mut args: Vec<String> = [
        "verify-bundle",
        "--network",
        "mainnet",
        "--origin",
        "m/84'/0'/7'",
        "--expect-wallet-id",
        "deadbeefdeadbeef",
        "--slot",
        &format!("@0.phrase={PHRASE_A}"),
        "--json",
    ]
    .iter()
    .map(|x| x.to_string())
    .collect();
    for l in s.lines() {
        let l = l.trim();
        if l.starts_with("ms1") {
            args.push("--ms1".into());
            args.push(l.into());
        } else if l.starts_with("mk1") {
            args.push("--mk1".into());
            args.push(l.into());
        } else if l.starts_with("md1") {
            args.push("--md1".into());
            args.push(l.into());
        }
    }
    let out = mnemonic().args(&args).assert().code(1);
    let v: serde_json::Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    assert_eq!(v["result"], "mismatch");
    assert!(v["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["name"] == "wallet_id_match" && c["passed"] == false));
}

/// Canonical-origin ids must not move: these were printed by the pre-fix binary (a18e398a) for the
/// `abandon x11 about` vector. The new preimage hashes `slot.path`, which equals the canonical
/// path for a `--scheme`/`--account` bundle slot. (bip49 has no keyless template form.)
#[test]
fn bundle_template_wallet_ids_unchanged_at_canonical_origins() {
    const PINNED: &[(&str, &str, &str, &str)] = &[
        ("mainnet", "bip44", "0", "fc90e097847e5544abb6d3f7b2e7d3d9"),
        ("mainnet", "bip44", "3", "3361085579e561eba9fe907e0f36f908"),
        ("mainnet", "bip84", "0", "1c0170fe82855f60eeca91a9899b0abe"),
        ("mainnet", "bip84", "3", "53e764eb3331ef26749555b4cf874a95"),
        ("mainnet", "bip86", "0", "6ae6d59e8d1e028caba2bced7c7d76f0"),
        ("mainnet", "bip86", "3", "960d5a71a013a9353e467e025ce709f6"),
        ("signet", "bip44", "0", "acf937b98fcf5d07a0a2caab24ce7c02"),
        ("signet", "bip44", "3", "9faf75e561549afc575b030dc9a4c35e"),
        ("signet", "bip84", "0", "444be2c90797d4a6770ac697579a5f27"),
        ("signet", "bip84", "3", "6b42f7fe2ed3075a7032c868ac6afc6c"),
        ("signet", "bip86", "0", "d2706a931fe1b284e502963c96f3ebfe"),
        ("signet", "bip86", "3", "7a9d136fedd1f4dacd95c9003dc51a7a"),
    ];
    for (network, scheme, account, want) in PINNED {
        let got = bundle_wallet_id_hex(scheme, network, account);
        assert_eq!(
            got.as_deref(),
            Some(*want),
            "{network} {scheme} account {account}"
        );
    }
}

/// `--expect-wallet-id` on a route that has no keyless template md1 is refused (usage, exit 64),
/// not accepted and ignored.
#[test]
fn restore_expect_wallet_id_refused_without_template_md1() {
    let out = mnemonic()
        .args([
            "restore",
            "--from",
            &format!("phrase={PHRASE_A}"),
            "--scheme",
            "bip84",
            "--expect-wallet-id",
            "deadbeefdeadbeef",
        ])
        .assert()
        .code(64);
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).to_string();
    assert!(
        stderr.contains("--expect-wallet-id requires a keyless template md1"),
        "{stderr}"
    );
}

#[test]
fn verify_bundle_expect_wallet_id_refused_without_template_bundle() {
    // A FULL bundle (md1 carries the keys), not a keyless template.
    let out = mnemonic()
        .args([
            "bundle",
            "--scheme",
            "bip84",
            "--network",
            "mainnet",
            "--slot",
            &format!("@0.phrase={PHRASE_A}"),
        ])
        .assert()
        .success();
    let s = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let mut args: Vec<String> = [
        "verify-bundle",
        "--network",
        "mainnet",
        "--scheme",
        "bip84",
        "--expect-wallet-id",
        "deadbeefdeadbeef",
        "--slot",
        &format!("@0.phrase={PHRASE_A}"),
    ]
    .iter()
    .map(|x| x.to_string())
    .collect();
    for l in s.lines() {
        let l = l.trim();
        for hrp in ["ms1", "mk1", "md1"] {
            if l.starts_with(hrp) {
                args.push(format!("--{hrp}"));
                args.push(l.into());
            }
        }
    }
    let out = mnemonic().args(&args).assert().code(64);
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).to_string();
    assert!(
        stderr.contains("--expect-wallet-id requires a keyless template md1"),
        "{stderr}"
    );
}

// ---------------------------------------------------------------------------
// codex-tk-overwrite
// ---------------------------------------------------------------------------

/// `--output` naming the file that supplies stdin must not destroy it; the run refuses (exit 32).
#[test]
fn restore_output_same_file_as_stdin_keeps_the_seed() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("seed.txt");
    std::fs::File::create(&p)
        .unwrap()
        .write_all(PHRASE_A.as_bytes())
        .unwrap();
    let stdin = std::fs::File::open(&p).unwrap();
    let out = std::process::Command::new(assert_cmd::cargo::cargo_bin("mnemonic"))
        .args([
            "restore", "--from", "phrase=-", "--scheme", "bip84", "--output",
        ])
        .arg(&p)
        .stdin(stdin)
        .output()
        .unwrap();
    let after = std::fs::read_to_string(&p).unwrap();
    assert_eq!(after, PHRASE_A, "seed file replaced; now: {after:.80}");
    assert_eq!(out.status.code(), Some(32), "{:?}", out);
}

#[test]
fn restore_output_refuses_existing_file_and_keeps_it() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("existing.txt");
    std::fs::write(&p, "existing data").unwrap();
    let out = mnemonic()
        .args([
            "restore",
            "--from",
            &format!("phrase={PHRASE_A}"),
            "--scheme",
            "bip84",
            "--output",
        ])
        .arg(&p)
        .assert()
        .code(32);
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).to_string();
    assert!(stderr.contains("already exists"), "{stderr}");
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "existing data");
}

#[test]
fn restore_output_writes_a_new_file() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("new.txt");
    mnemonic()
        .args([
            "restore",
            "--from",
            &format!("phrase={PHRASE_A}"),
            "--scheme",
            "bip84",
            "--output",
        ])
        .arg(&p)
        .assert()
        .code(0);
    let body = std::fs::read_to_string(&p).unwrap();
    assert!(body.contains("73c5da0a"), "{body}");
    // No temp file is left behind in the directory.
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn restore_output_refuses_a_dangling_symlink() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("target-not-yet.txt");
    let link = dir.path().join("link.txt");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    mnemonic()
        .args([
            "restore",
            "--from",
            &format!("phrase={PHRASE_A}"),
            "--scheme",
            "bip84",
            "--output",
        ])
        .arg(&link)
        .assert()
        .code(32);
    assert!(!target.exists(), "the link target must not be created");
}

/// The template-completion route (a different write site) keeps an existing file too.
#[test]
fn restore_template_completion_output_refuses_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("existing.txt");
    std::fs::write(&p, "existing data").unwrap();
    let mut cmd = mnemonic();
    cmd.args([
        "restore",
        "--network",
        "mainnet",
        "--from",
        &format!("phrase={PHRASE_A}"),
        "--output",
    ]);
    cmd.arg(&p);
    for c in template_md1("0") {
        cmd.arg("--md1").arg(c);
    }
    cmd.assert().code(32);
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "existing data");
}

/// Guard: no `std::fs::write(&args.output, ..)` is left in the verbs that take `--output`.
#[test]
fn no_direct_output_write_remains_in_restore_or_export_wallet() {
    for f in ["src/cmd/restore.rs", "src/cmd/export_wallet.rs"] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(f);
        let src = std::fs::read_to_string(&path).unwrap();
        for (i, l) in src.lines().enumerate() {
            let code = l.split("//").next().unwrap();
            assert!(
                !code.contains("fs::write(&args.output"),
                "{f}:{} still writes --output directly",
                i + 1
            );
        }
    }
}

// ---------------------------------------------------------------------------
// codex-tk-export-wallet-output-clobber
// ---------------------------------------------------------------------------

#[test]
fn export_wallet_output_refuses_existing_file_and_keeps_it() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("existing.txt");
    std::fs::write(&p, "existing data").unwrap();
    mnemonic()
        .args([
            "export-wallet",
            "--network",
            "mainnet",
            "--scheme",
            "bip84",
            "--slot",
            &format!("@0.xpub={ACCT_XPUB_BIP84}"),
            "--format",
            "descriptor",
            "--output",
        ])
        .arg(&p)
        .assert()
        .code(32);
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "existing data");
}

#[test]
fn export_wallet_output_writes_a_new_file() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("desc.txt");
    mnemonic()
        .args([
            "export-wallet",
            "--network",
            "mainnet",
            "--scheme",
            "bip84",
            "--slot",
            &format!("@0.xpub={ACCT_XPUB_BIP84}"),
            "--format",
            "descriptor",
            "--output",
        ])
        .arg(&p)
        .assert()
        .code(0);
    let body = std::fs::read_to_string(&p).unwrap();
    assert!(body.contains("wpkh("), "{body}");
}

// ---------------------------------------------------------------------------
// codex-tk-fingerprint-verified
// ---------------------------------------------------------------------------

fn restore_json(extra: &[&str]) -> serde_json::Value {
    let mut args = vec![
        "restore".to_string(),
        "--from".to_string(),
        format!("phrase={PHRASE_A}"),
        "--scheme".to_string(),
        "bip84".to_string(),
        "--account".to_string(),
        "5".to_string(),
        "--json".to_string(),
    ];
    args.extend(extra.iter().map(|s| s.to_string()));
    let out = mnemonic().args(&args).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

/// The documented status value stays `verified`; the additive `checks` object names what matched:
/// a fingerprint alone matched, no account xpub reference was given.
#[test]
fn restore_json_fingerprint_reference_keeps_verified_and_names_the_check() {
    let j = restore_json(&["--expect-fingerprint", "73c5da0a"]);
    assert_eq!(j["verification"]["status"], "verified", "{j}");
    assert_eq!(
        j["verification"]["checks"]["master_fingerprint"], true,
        "{j}"
    );
    assert!(j["verification"]["checks"]["account_xpub"].is_null(), "{j}");
}

#[test]
fn restore_json_xpub_reference_names_the_check() {
    // The account-5 xpub of the vector, taken from the unreferenced run.
    let plain = restore_json(&[]);
    let desc = plain["wallets"][0]["descriptor"]
        .as_str()
        .unwrap()
        .to_string();
    let xpub = desc
        .split(']')
        .nth(1)
        .unwrap()
        .split('/')
        .next()
        .unwrap()
        .to_string();
    let j = restore_json(&["--expect-xpub", &xpub]);
    assert_eq!(j["verification"]["status"], "verified", "{j}");
    assert_eq!(j["verification"]["checks"]["account_xpub"], true, "{j}");
    assert!(
        j["verification"]["checks"]["master_fingerprint"].is_null(),
        "{j}"
    );
}

#[test]
fn restore_json_no_reference_has_unverified_and_empty_checks() {
    let j = restore_json(&[]);
    assert_eq!(j["verification"]["status"], "unverified", "{j}");
    assert!(j["verification"]["checks"].is_object(), "{j}");
    assert!(
        j["verification"]["checks"]["master_fingerprint"].is_null(),
        "{j}"
    );
    assert!(j["verification"]["checks"]["account_xpub"].is_null(), "{j}");
}

/// `--allow-mismatch` keeps the `overridden` status and the checks object shows the failed reference.
#[test]
fn restore_json_overridden_mismatch_shows_the_failed_check() {
    let j = restore_json(&["--expect-fingerprint", "00000000", "--allow-mismatch"]);
    assert_eq!(j["verification"]["status"], "overridden", "{j}");
    assert_eq!(
        j["verification"]["checks"]["master_fingerprint"], false,
        "{j}"
    );
}

// ---------------------------------------------------------------------------
// codex-tk-echo: every secret-on-stdin reader goes through the echo-off reader
// ---------------------------------------------------------------------------

/// Guard: the verbs that read a seed or secret from stdin use `read_seed_input` /
/// `read_secret_multiline` (echo off on a terminal), not a bare `read_to_string`. A new reader
/// that bypasses it fails here. (The pty rows in `cli_f687_passphrase_channels.rs` run four verbs.)
#[test]
fn secret_stdin_readers_use_the_echo_off_reader() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for f in [
        "src/cmd/restore.rs",
        "src/cmd/convert.rs",
        "src/cmd/derive_child.rs",
        "src/cmd/final_word.rs",
        "src/cmd/ms_shares.rs",
        "src/cmd/seed_xor.rs",
        "src/cmd/seedqr.rs",
        "src/cmd/slip39.rs",
        "src/cmd/nostr.rs",
        "src/cmd/silent_payment.rs",
        "src/cmd/verify_nonce.rs",
        "src/cmd/addresses.rs",
        "src/cmd/xpub_search/address_of_seed.rs",
        "src/cmd/xpub_search/seed_intake.rs",
        "src/slot_input.rs",
    ] {
        let src = std::fs::read_to_string(root.join(f)).unwrap();
        assert!(
            src.contains("read_seed_input") || src.contains("read_secret_multiline"),
            "{f} does not use the echo-off seed reader"
        );
    }
    // The files with no non-secret stdin reader left must not call the plain reader at all.
    for f in [
        "src/cmd/restore.rs",
        "src/cmd/derive_child.rs",
        "src/cmd/final_word.rs",
        "src/cmd/ms_shares.rs",
        "src/cmd/seed_xor.rs",
        "src/cmd/seedqr.rs",
        "src/cmd/slip39.rs",
        "src/cmd/verify_nonce.rs",
    ] {
        let src = std::fs::read_to_string(root.join(f)).unwrap();
        let code: String = src
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !code.contains("read_stdin_to_string("),
            "{f} still reads a secret with the plain stdin reader"
        );
    }
}
