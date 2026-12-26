//! Codex/Astra companion security fixes, 2026-12-03 (branch `fix/codex-security-1203`).
//!
//! RED on the base (a18e398a), GREEN after the fixes. The probes were first written by the
//! triage (`triage-codex-tk-1203.md`); the findings are graded in `grade-codex-register-1203.md`:
//!
//! - `codex-tk-wallet-id` (Important): `--expect-wallet-id` was skipped under `--origin`, and
//!   silently ignored on routes that never check it.
//! - `codex-tk-overwrite` (Critical, data loss): `--out` truncated any existing file, including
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
        stderr.contains("network, account or origin, seed and passphrase"),
        "{stderr}"
    );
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
    // Changed with the ruling that a card's path is never overridden: the
    // account 3 card states m/84'/0'/3', so `--origin` 9' is refused. The id
    // check itself is run on the account 0 card, which states no path.
    for c in template_md1("3") {
        cmd.arg("--md1").arg(c);
    }
    cmd.assert().code(2);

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
    for c in template_md1("0") {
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

/// Run the `restore with:` line a `--descriptor` template bundle printed, as printed, on the
/// holder's wallet at `origin` (signet, `PHRASE_A`), and return the `restore` output.
fn run_printed_restore_hint(origin: &str, scheme: &str) -> (String, std::process::Output) {
    // The account descriptor at `origin`, taken from restore itself (no hard-coded key).
    let out = mnemonic()
        .args([
            "restore",
            "--network",
            "signet",
            "--from",
            &format!("phrase={PHRASE_A}"),
            "--scheme",
            scheme,
            "--origin",
            origin,
            "--json",
        ])
        .assert()
        .success();
    let j: serde_json::Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    let desc = j["wallets"][0]["descriptor"].as_str().unwrap();
    let desc = desc.split('#').next().unwrap().to_string();

    let out = mnemonic()
        .args([
            "bundle",
            "--descriptor",
            &desc,
            "--network",
            "signet",
            "--md1-form",
            "template",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    let prefix = stderr
        .lines()
        .find_map(|l| l.trim().strip_prefix("wallet-id (prefix):"))
        .and_then(|s| s.split_whitespace().next())
        .expect("prefix printed")
        .to_string();
    let hint = stderr
        .lines()
        .find_map(|l| l.trim().strip_prefix("restore with:"))
        .expect("hint printed")
        .trim()
        .to_string();
    // `restore --md1 <template> --from <seed> <ORIGIN FLAGS> [--expect-wallet-id <prefix>]`
    let flags = hint
        .split_once("--from phrase=-")
        .and_then(|(_, r)| r.split_once("[--expect-wallet-id"))
        .map(|(f, _)| f.trim().to_string())
        .expect("hint shape");
    let mut cmd = mnemonic();
    cmd.args(["restore", "--from", "phrase=-"]);
    cmd.args(flags.split_whitespace());
    cmd.args(["--expect-wallet-id", &prefix]);
    for l in stdout.lines() {
        if l.trim().starts_with("md1") {
            cmd.arg("--md1").arg(l.trim());
        }
    }
    cmd.write_stdin(PHRASE_A);
    (hint, cmd.output().unwrap())
}

/// The printed recipe, run as printed, verifies the id on the holder's wallet when the template's
/// key sits at the canonical path of a non-zero account (the recipe names that account).
#[test]
fn bundle_restore_hint_runs_at_noncanonical_account_origin() {
    let (hint, out) = run_printed_restore_hint("m/84'/1'/5'", "bip84");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(hint.contains("--account 5"), "{hint}");
    assert_eq!(out.status.code(), Some(0), "{hint}\n{stderr}");
    assert!(stderr.contains("wallet-id verified"), "{stderr}");
}

/// ... and when the origin is not any account's canonical path, the recipe names `--origin`.
#[test]
fn bundle_restore_hint_runs_at_deeper_origin() {
    let (hint, out) = run_printed_restore_hint("m/84'/1'/0'/7'", "bip84");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(hint.contains("--origin m/84h/1h/0h/7h"), "{hint}");
    assert_eq!(out.status.code(), Some(0), "{hint}\n{stderr}");
    assert!(stderr.contains("wallet-id verified"), "{stderr}");
}

#[test]
fn bundle_restore_hint_runs_at_other_purpose_origin() {
    let (hint, out) = run_printed_restore_hint("m/49'/1'/0'", "bip84");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(hint.contains("--origin m/49h/1h/0h"), "{hint}");
    assert_eq!(out.status.code(), Some(0), "{hint}\n{stderr}");
}

/// A `--scheme` bundle keeps the plain `--account <n>` recipe.
#[test]
fn bundle_restore_hint_for_scheme_bundle_names_the_account() {
    let out = mnemonic()
        .args([
            "bundle",
            "--scheme",
            "bip84",
            "--network",
            "signet",
            "--md1-form",
            "template",
            "--account",
            "3",
            "--group-size",
            "0",
            "--slot",
            &format!("@0.phrase={PHRASE_A}"),
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(!stderr.contains("--cosigner @N=<mk1>"), "{stderr}");
    assert!(
        stderr.contains("--from phrase=- --network signet --account 3 [--expect-wallet-id "),
        "{stderr}"
    );
}

#[test]
fn template_refuses_an_account_md1_cannot_state() {
    // Changed with the ruling that another account's path stays on the card:
    // md1 cannot encode account 2147483647, so no card is written (the card
    // used to be written without the path; a keyed card was always refused).
    let out = mnemonic()
        .args([
            "bundle",
            "--scheme",
            "bip84",
            "--network",
            "signet",
            "--md1-form",
            "template",
            "--account",
            "2147483647",
            "--slot",
            &format!("@0.phrase={PHRASE_A}"),
        ])
        .assert()
        .code(2);
    let stderr = String::from_utf8_lossy(&out.get_output().stderr);
    assert!(
        stderr.contains("md1 varint overflow: 2147483647 (a step of a key path, such as the account, must be below 536870912 to stand on an md1 card)"),
        "{stderr}"
    );
    assert!(out.get_output().stdout.is_empty());
    assert!(
        !stderr.contains("wallet-id (prefix):") && !stderr.contains("restore with:"),
        "{stderr}"
    );
}

const PHRASE_B: &str =
    "legal winner thank year wave sausage worth useful legal winner thank yellow";

/// What `bundle --descriptor wsh(sortedmulti(2,A,B)) --md1-form template` printed (signet), with
/// `A` (`PHRASE_A`) at `origin_a` and `B` (`PHRASE_B`) at `origin_b`.
struct MultisigTemplateBundle {
    md1: Vec<String>,
    /// The mk1 chunks of cosigner 1 (`PHRASE_B`), as `--cosigner @1=<chunk>` values.
    mk1_b: Vec<String>,
    prefix: String,
    stderr: String,
}

fn multisig_template_bundle(origin_a: &str, origin_b: &str) -> MultisigTemplateBundle {
    let key_at = |phrase: &str, origin: &str| -> String {
        let out = mnemonic()
            .args([
                "restore",
                "--network",
                "signet",
                "--from",
                &format!("phrase={phrase}"),
                "--scheme",
                "bip84",
                "--origin",
                origin,
                "--json",
            ])
            .assert()
            .success();
        let j: serde_json::Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
        let d = j["wallets"][0]["descriptor"].as_str().unwrap();
        let d = d.split('#').next().unwrap();
        d.strip_prefix("wpkh(")
            .unwrap()
            .strip_suffix(')')
            .unwrap()
            .to_string()
    };
    let desc = format!(
        "wsh(sortedmulti(2,{},{}))",
        key_at(PHRASE_A, origin_a),
        key_at(PHRASE_B, origin_b)
    );
    let out = mnemonic()
        .args([
            "bundle",
            "--descriptor",
            &desc,
            "--network",
            "signet",
            "--md1-form",
            "template",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    let mut md1 = vec![];
    let mut mk1_b = vec![];
    let mut section = "";
    for l in stdout.lines() {
        let l = l.trim();
        if l.starts_with('#') {
            section = if l.starts_with("# mk1[1]") {
                "mk1_b"
            } else if l.starts_with("# md1") {
                "md1"
            } else {
                ""
            };
        } else if l.starts_with("md1") && section == "md1" {
            md1.push(l.to_string());
        } else if l.starts_with("mk1") && section == "mk1_b" {
            mk1_b.push(l.to_string());
        }
    }
    let prefix = stderr
        .lines()
        .find_map(|l| l.trim().strip_prefix("wallet-id (prefix):"))
        .and_then(|s| s.split_whitespace().next())
        .expect("prefix printed")
        .to_string();
    MultisigTemplateBundle {
        md1,
        mk1_b,
        prefix,
        stderr,
    }
}

/// Run the printed recipe on the holder's seed `PHRASE_A`, filling the other
/// key's slot and each of its mk1 chunks into the cosigner placeholder.
fn run_printed_multisig_hint(b: &MultisigTemplateBundle) -> (String, std::process::Output) {
    let hint = b
        .stderr
        .lines()
        .find_map(|l| l.trim().strip_prefix("restore with:"))
        .expect("hint printed")
        .trim()
        .to_string();
    assert!(
        hint.contains("--md1 <template> --cosigner @N=<mk1> --from phrase=-"),
        "{hint}"
    );
    assert!(
        b.stderr.contains("Repeat --cosigner for each chunk"),
        "{}",
        b.stderr
    );
    let flags = hint
        .split_once("--from phrase=-")
        .and_then(|(_, r)| r.split_once("[--expect-wallet-id"))
        .map(|(f, _)| f.trim().to_string())
        .expect("hint shape");
    let mut cmd = mnemonic();
    cmd.args(["restore", "--from", "phrase=-"]);
    cmd.args(flags.split_whitespace());
    cmd.args(["--expect-wallet-id", &b.prefix]);
    for m in &b.md1 {
        cmd.arg("--md1").arg(m);
    }
    for c in &b.mk1_b {
        cmd.arg("--cosigner").arg(format!("@1={c}"));
    }
    cmd.write_stdin(PHRASE_A);
    (hint, cmd.output().unwrap())
}

/// rv-fold I-1: a multisig template whose keys share a path no `--account` names. The printed
/// line names `--origin <path>`, and runs as printed: exit 0, the printed id.
#[test]
fn bundle_multisig_restore_hint_runs_at_origin_87h_1h_5h_7h() {
    let b = multisig_template_bundle("m/87h/1h/5h/7h", "m/87h/1h/5h/7h");
    let (hint, out) = run_printed_multisig_hint(&b);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(hint.contains("--origin m/87h/1h/5h/7h"), "{hint}");
    assert_eq!(out.status.code(), Some(0), "{hint}\n{stderr}");
    assert!(
        stderr.contains(&format!("wallet-id (completed): {}", b.prefix)),
        "{stderr}"
    );
}

/// rv-fold I-1: the canonical (BIP-87) path of account 5, while `bundle --descriptor` has
/// `--account 0` by default. The printed line names `--account 5`.
#[test]
fn bundle_multisig_restore_hint_runs_at_origin_87h_1h_5h() {
    let b = multisig_template_bundle("m/87h/1h/5h", "m/87h/1h/5h");
    let (hint, out) = run_printed_multisig_hint(&b);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(hint.contains("--account 5"), "{hint}");
    assert_eq!(out.status.code(), Some(0), "{hint}\n{stderr}");
    assert!(
        stderr.contains(&format!("wallet-id (completed): {}", b.prefix)),
        "{stderr}"
    );
}

/// rv-fold I-1: the BIP-48 path of account 0 (script type 2h): `--account 0`.
#[test]
fn bundle_multisig_restore_hint_runs_at_origin_48h_1h_0h_2h() {
    let b = multisig_template_bundle("m/48h/1h/0h/2h", "m/48h/1h/0h/2h");
    let (hint, out) = run_printed_multisig_hint(&b);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(hint.contains("--account 0"), "{hint}");
    assert_eq!(out.status.code(), Some(0), "{hint}\n{stderr}");
    assert!(
        stderr.contains(&format!("wallet-id (completed): {}", b.prefix)),
        "{stderr}"
    );
}

#[test]
fn bundle_multisig_bip48_restore_hint_preserves_account_and_script() {
    for script in [1, 2, 3] {
        let path = format!("m/48h/1h/3h/{script}h");
        let b = multisig_template_bundle(&path, &path);
        let (hint, out) = run_printed_multisig_hint(&b);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(hint.contains("--account 3 "), "{path}: {hint}");
        assert_eq!(out.status.code(), Some(0), "{path}: {hint}\n{stderr}");
        assert!(
            stderr.contains(&format!("wallet-id (completed): {}", b.prefix)),
            "{path}: {stderr}"
        );
    }
}

/// rv-fold I-1: keys at DIFFERENT origins. Restore of a keyless multisig template takes one
/// `--origin` (your key's) and refuses `--origin @N=<path>`, so no single printed line fits
/// every holder: the bundle prints the id but no `restore with:` line (fails closed).
#[test]
fn bundle_multisig_restore_hint_is_not_printed_for_differing_origins() {
    let b = multisig_template_bundle("m/87h/1h/5h/7h", "m/87h/1h/6h");
    assert!(b.stderr.contains("wallet-id (prefix):"), "{}", b.stderr);
    assert!(!b.stderr.contains("restore with:"), "{}", b.stderr);
}

/// ... the reason: restore refuses the per-slot form for a keyless multisig template (exit 2).
#[test]
fn restore_multisig_template_refuses_per_slot_origin() {
    let b = multisig_template_bundle("m/87h/1h/5h/7h", "m/87h/1h/6h");
    let mut cmd = mnemonic();
    cmd.args([
        "restore",
        "--network",
        "signet",
        "--from",
        "phrase=-",
        "--origin",
        "@0=m/87h/1h/5h/7h",
    ]);
    for m in &b.md1 {
        cmd.arg("--md1").arg(m);
    }
    for c in &b.mk1_b {
        cmd.arg("--cosigner").arg(format!("@1={c}"));
    }
    let out = cmd.write_stdin(PHRASE_A).assert().code(2);
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).to_string();
    assert!(
        stderr.contains("takes your key's path without @N="),
        "{stderr}"
    );
}

/// rv-fold M-1: `restore --md1 <keyed multisig policy> --expect-wallet-id` is a usage error
/// (exit 64): a keyed wallet-policy md1 never checks the id (restore.rs `reject_unused_wallet_id`).
#[test]
fn restore_keyed_multisig_md1_refuses_expect_wallet_id() {
    // A keyed multisig policy md1: the same descriptor bundled without `--md1-form template`.
    let key_at = |phrase: &str| -> String {
        let out = mnemonic()
            .args([
                "restore",
                "--network",
                "signet",
                "--from",
                &format!("phrase={phrase}"),
                "--scheme",
                "bip84",
                "--origin",
                "m/87h/1h/5h/7h",
                "--json",
            ])
            .assert()
            .success();
        let j: serde_json::Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
        let d = j["wallets"][0]["descriptor"].as_str().unwrap();
        let d = d.split('#').next().unwrap();
        d.strip_prefix("wpkh(")
            .unwrap()
            .strip_suffix(')')
            .unwrap()
            .to_string()
    };
    let desc = format!(
        "wsh(sortedmulti(2,{},{}))",
        key_at(PHRASE_A),
        key_at(PHRASE_B)
    );
    let out = mnemonic()
        .args(["bundle", "--descriptor", &desc, "--network", "signet"])
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let mut md1 = vec![];
    let mut on = false;
    for l in stdout.lines() {
        let l = l.trim();
        if l.starts_with('#') {
            on = l.starts_with("# md1");
        } else if on && l.starts_with("md1") {
            md1.push(l.to_string());
        }
    }
    assert!(!md1.is_empty());
    let mut cmd = mnemonic();
    cmd.args([
        "restore",
        "--network",
        "signet",
        "--expect-wallet-id",
        "deadbeef",
    ]);
    for m in &md1 {
        cmd.arg("--md1").arg(m);
    }
    let out = cmd.assert().code(64);
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).to_string();
    assert!(
        stderr.contains("--expect-wallet-id requires a keyless template md1"),
        "{stderr}"
    );
}

/// A hand-typed template md1 with one wrong character, plus the documented `--expect-wallet-id`,
/// is a decode error (exit 2), not the "requires a keyless template md1" refusal.
const MISTYPED_TEMPLATE_MD1: &str = "md1p65tgsqqpqpqqxqq53gxhz8hrtxe5";

#[test]
fn restore_expect_wallet_id_with_mistyped_md1_reports_the_decode_error() {
    let out = mnemonic()
        .args([
            "restore",
            "--md1",
            MISTYPED_TEMPLATE_MD1,
            "--from",
            "phrase=-",
            "--network",
            "signet",
            "--expect-wallet-id",
            "444be2c9",
        ])
        .write_stdin(PHRASE_A)
        .assert()
        .code(2);
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).to_string();
    assert!(stderr.contains("--md1 decode"), "{stderr}");
    assert!(
        !stderr.contains("requires a keyless template md1"),
        "{stderr}"
    );
}

#[test]
fn verify_bundle_expect_wallet_id_with_mistyped_md1_is_not_called_a_missing_template() {
    let out = mnemonic()
        .args([
            "verify-bundle",
            "--network",
            "signet",
            "--md1",
            MISTYPED_TEMPLATE_MD1,
            "--mk1",
            "mk1ppl004pqpcqejx4nkpeutks2lcpafqyqsqygrqyqsqygtqyqsqyqgdv8eu80fvd0hp2h7u9mxa2c0ys3dt95aj5u3pxew0nps002ysdjwgsy",
            "--mk1",
            "mk1ppl004pp7yhxkkunzclujdjcllr8v0grdgd2uqzf4ezdspn0vkpltu22ngh8e549sraekxpsqsu6p9nqe5hlhh667q7ztvqyhxwzhs6nf",
            "--slot",
            "@0.phrase=-",
            "--expect-wallet-id",
            "444be2c9",
        ])
        .write_stdin(PHRASE_A)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("--md1 decode:"), "{stderr}");
    assert!(!stderr.contains("--scheme is required"), "{stderr}");
    assert!(
        !stderr.contains("requires a keyless template md1"),
        "{stderr}"
    );
}

// ---------------------------------------------------------------------------
// codex-tk-overwrite
// ---------------------------------------------------------------------------

/// `--out` naming the file that supplies stdin must not destroy it; the run refuses (exit 32).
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
            "restore", "--from", "phrase=-", "--scheme", "bip84", "--out",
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
            "--out",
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
            "--out",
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
            "--out",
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
        "--out",
    ]);
    cmd.arg(&p);
    for c in template_md1("0") {
        cmd.arg("--md1").arg(c);
    }
    cmd.assert().code(32);
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "existing data");
}

/// Guard: no `std::fs::write(&args.output, ..)` is left in the verbs that take `--out`.
#[test]
fn no_direct_output_write_remains_in_restore_or_export_wallet() {
    for f in ["src/cmd/restore.rs", "src/cmd/export_wallet.rs"] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(f);
        let src = std::fs::read_to_string(&path).unwrap();
        for (i, l) in src.lines().enumerate() {
            let code = l.split("//").next().unwrap();
            assert!(
                !code.contains("fs::write(&args.output"),
                "{f}:{} still writes --out directly",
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
            "--out",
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
            "--out",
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
// FIX_seed_visible (was codex-tk-echo): every seed-on-stdin reader goes through the seed reader
// (shown at a terminal); the passphrase-candidate list has its own hidden reader
// ---------------------------------------------------------------------------

/// Guard: the verbs that read a seed or secret from stdin use `read_seed_input` /
/// `read_secret_multiline` or the Nostr-specific `read_nostr_key` (visible terminal input), not a bare `read_to_string`. A
/// new reader that bypasses it fails here. (The pty rows in `cli_f687_passphrase_channels.rs` run
/// four verbs.)
#[test]
fn secret_stdin_readers_use_the_seed_reader() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for f in [
        "src/cmd/restore.rs",
        "src/cmd/convert.rs",
        "src/cmd/derive_child.rs",
        "src/seed_from.rs", // final-word reads through it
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
            src.contains("read_seed_input")
                || src.contains("read_secret_multiline")
                || (f == "src/cmd/nostr.rs" && src.contains("read_nostr_key(stdin)")),
            "{f} does not use the seed reader"
        );
    }
    // The files with no non-secret stdin reader left must not call the plain reader at all.
    for f in [
        "src/seed_from.rs",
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

/// `repair` has no plain stdin reader left: its `-` / `--ms1 -` / mt1-route reads all use the seed reader.
#[test]
fn repair_has_no_plain_stdin_reader() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let src = std::fs::read_to_string(root.join("src/cmd/repair.rs")).unwrap();
    for (i, l) in src.lines().enumerate() {
        let code = l.split("//").next().unwrap();
        for bad in ["read_to_end(", ".read_to_string(", "read_stdin_to_string("] {
            assert!(
                !code.contains(bad),
                "src/cmd/repair.rs:{} reads with {bad} (not the seed reader)",
                i + 1
            );
        }
    }
}

/// The id the bundle printed for account 3 is accepted by `verify-bundle --origin` (exit 0, check passed).
#[test]
fn verify_bundle_expect_wallet_id_matches_under_explicit_origin() {
    let id = bundle_wallet_id_hex("bip84", "mainnet", "3").expect("id printed");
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
            "3",
            "--group-size",
            "0",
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
        "m/84'/0'/3'",
        "--expect-wallet-id",
        &id,
        "--slot",
        &format!("@0.phrase={PHRASE_A}"),
        "--json",
    ]
    .iter()
    .map(|x| x.to_string())
    .collect();
    for l in s.lines() {
        let l = l.trim();
        for (p, f) in [("ms1", "--ms1"), ("mk1", "--mk1"), ("md1", "--md1")] {
            if l.starts_with(p) {
                args.push(f.into());
                args.push(l.into());
            }
        }
    }
    let out = mnemonic().args(&args).assert().code(0);
    let v: serde_json::Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    assert!(
        v["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["name"] == "wallet_id_match" && c["passed"] == true),
        "{v}"
    );
}

/// `export-wallet --from-import-json ... --out <existing>` keeps the existing file (second write site).
#[test]
fn export_wallet_import_json_output_refuses_existing_file_and_keeps_it() {
    let fixture = "tests/fixtures/wallet_import/sparrow-multisig-2of3-p2wsh-sortedmulti.json";
    let import = std::process::Command::new(assert_cmd::cargo::cargo_bin("mnemonic"))
        .args([
            "import-wallet",
            "--blob",
            fixture,
            "--format",
            "sparrow",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(import.status.success());
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("existing.txt");
    std::fs::write(&p, "existing data").unwrap();
    mnemonic()
        .args([
            "export-wallet",
            "--from-import-json",
            "-",
            "--format",
            "sparrow",
            "--out",
        ])
        .arg(&p)
        .write_stdin(import.stdout)
        .assert()
        .code(32);
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "existing data");
}

/// Guard: every `--out` write site goes through the no-clobber writer (5 in restore, 2 in export-wallet),
/// and so does each split `--json-out` (1 in seed-xor, 1 in slip39; FIX_cc1205_tk_outputs_restore).
#[test]
fn every_output_write_site_uses_the_no_clobber_writer() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let count = |f: &str, pat: &str| {
        std::fs::read_to_string(root.join(f))
            .unwrap()
            .lines()
            .filter(|l| l.contains(pat) && !l.trim_start().starts_with("//"))
            .count()
    };
    assert_eq!(
        count("src/cmd/restore.rs", "write_document(&args.output"),
        5
    );
    assert_eq!(
        count(
            "src/cmd/export_wallet.rs",
            "output_file::write_new_file(\"--out\", &args.output"
        ),
        2
    );
    for f in ["src/cmd/seed_xor.rs", "src/cmd/slip39.rs"] {
        assert_eq!(
            count(f, "output_file::write_new_file(\"--json-out\""),
            1,
            "{f}"
        );
    }
}

/// Guard (review tk271 s2 I-3b): the number of seed-reader calls in each verb that reads a seed
/// from stdin is PINNED, so one site reverted to a plain `read_to_string` (while the file still
/// names the seed reader elsewhere) changes a count and fails here. A new reader is added to
/// the table on purpose. Per-site behaviour on a terminal is run by the pty rows in
/// `cli_f687_passphrase_channels.rs`; this guard covers the sites those rows do not reach.
/// `passphrase_search.rs` reads a PASSPHRASE list and so calls `read_passphrase_list(`, never
/// `read_secret_multiline(` (FIX_seed_visible D3).
#[test]
fn seed_reader_site_counts_are_pinned() {
    // (file, calls of read_seed_input( + read_secret_multiline( in non-comment code)
    const SITES: &[(&str, usize)] = &[
        ("src/cmd/restore.rs", 4),
        ("src/cmd/convert.rs", 1),
        ("src/cmd/derive_child.rs", 1),
        ("src/seed_from.rs", 1),
        ("src/cmd/final_word.rs", 0),
        ("src/cmd/ms_shares.rs", 2),
        ("src/cmd/seed_xor.rs", 2),
        ("src/cmd/seedqr.rs", 1),
        ("src/cmd/slip39.rs", 2),
        ("src/cmd/nostr.rs", 1),
        ("src/cmd/silent_payment.rs", 1),
        ("src/cmd/verify_nonce.rs", 1),
        ("src/cmd/addresses.rs", 1),
        ("src/cmd/xpub_search/address_of_seed.rs", 1),
        ("src/cmd/xpub_search/seed_intake.rs", 2),
        ("src/slot_input.rs", 1),
        ("src/cmd/repair.rs", 2),
        ("src/cmd/xpub_search/passphrase_search.rs", 0),
    ];
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut wrong = vec![];
    for (f, want) in SITES {
        let src = std::fs::read_to_string(root.join(f)).unwrap();
        let got = src
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .map(|l| {
                l.matches("read_seed_input(").count()
                    + l.matches("read_secret_multiline(").count()
                    + if *f == "src/cmd/nostr.rs" {
                        l.matches("read_nostr_key(").count()
                    } else {
                        0
                    }
            })
            .sum::<usize>();
        if got != *want {
            wrong.push(format!("{f}: {got} seed reads, pinned {want}"));
        }
    }
    let src =
        std::fs::read_to_string(root.join("src/cmd/xpub_search/passphrase_search.rs")).unwrap();
    let lists = src
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .map(|l| l.matches("read_passphrase_list(").count())
        .sum::<usize>();
    if lists != 1 {
        wrong.push(format!(
            "src/cmd/xpub_search/passphrase_search.rs: {lists} read_passphrase_list( calls, pinned 1"
        ));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
