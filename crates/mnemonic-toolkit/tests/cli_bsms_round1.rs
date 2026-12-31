//! v0.27.0 — `mnemonic import-wallet --bsms-round1 <FILE>` integration tests.
//!
//! Closes the `bsms-verify-signatures` FOLLOWUP. Per `design/agent-reports/
//! v0_27_0-phase-2-bip129-recon.md`: BIP-129 Round-1 5-line key records
//! (Signer → Coordinator) are verified via BIP-322 legacy-format ECDSA
//! recoverable signatures, base64-encoded on line 5.
//!
//! Test vectors are the published BIP-129 in-spec set (recon doc §3a):
//! - TV-1: NO_ENCRYPTION / raw pubkey, Signer 1 (`fixtures/bsms_round1/tv1-*.bsms`)
//! - TV-2: NO_ENCRYPTION / xpub, Signer 1 (`fixtures/bsms_round1/tv2-*.bsms`)
//! - TV-3: STANDARD encryption / xpub, Signer 1 (`fixtures/bsms_round1/tv3-*.bsms`)
//!
//! Cells:
//!   1. TV-1 happy path (lenient default; verified=true)
//!   2. TV-2 xpub happy path (verified=true; xpub's OWN embedded pubkey)
//!   3. TV-3 STANDARD encryption happy path (verified=true; token-in-signed-body)
//!   4. --bsms-verify-strict on verified record (exit 0; no NOTICE)
//!   5. flipped-SIG lenient default → stderr NOTICE + verified=false + exit 4 (v0.85.0 M4)
//!   6. flipped-SIG --bsms-verify-strict → exit 2 BsmsSignatureMismatch
//!   7. flipped-TOKEN --bsms-verify-strict → exit 2
//!   8. malformed line-count → exit 2 BsmsRound1Malformed
//!   9. multi-record: 2 verified records emit array of 2 verifications
//!  10. --bsms-verify-strict without --bsms-round1 → BadInput exit 2
//!  11. stdin `-` form rejected (deferred per v0.27.0 scope)
//!  12. --json envelope shape: standalone mode (no --blob)
//!  13. --json envelope shape: combined with --blob
//!  14. text-mode summary shape
//!  15. record_index propagates correctly in error messages

use assert_cmd::Command;
use predicates::prelude::*;
use std::io::Write;

const TV1_FIXTURE: &str = "tests/fixtures/bsms_round1/tv1-no-encryption-pubkey-signer1.bsms";
const TV2_FIXTURE: &str = "tests/fixtures/bsms_round1/tv2-no-encryption-xpub-signer1.bsms";
const TV3_FIXTURE: &str = "tests/fixtures/bsms_round1/tv3-standard-xpub-signer1.bsms";

const TV1_SIGNER_PUBKEY: &str =
    "026d15412460ba0d881c21837bb999233896085a9ed4e5445bd637c10e579768ba";

/// TV-2's xpub-embedded compressed public key (the xpub's OWN
/// `public_key.serialize()` — not a child derivation). Pinning the exact
/// hex distinguishes "xpub path uses embedded pubkey" from "xpub path
/// derives a child" — the v0.27.0 PR-review S5 ask.
const TV2_SIGNER_PUBKEY: &str =
    "025fa5a6544e85c02a2c33f5090f573d9ba83ec54a852211d39f844f04b8e8b0a3";

/// The round-2 record of BIP-129 test vector 2: the wallet that TV2_FIXTURE's
/// signer gave a key for.
const TV2_ROUND2: &str = "BSMS 1.0
wsh(sortedmulti(2,[1cf0bf7e/48'/0'/0'/2']xpub6FL8FhxNNUVnG64YurPd16AfGyvFLhh7S2uSsDqR3Qfcm6o9jtcMYwh6DvmcBF9qozxNQmTCVvWtxLpKTnhVLN3Pgnu2D3pAoXYFgVyd8Yz/**,[4fc1dd4a/48'/0'/0'/2']xpub6EebMbEps7ZcV3FYEnddRsvrFWDrt2tiPmCeM7pPXQEmphvq9ZfJ1LWFUDjf3vxCeBuPrfyGrMazWUsYsetrnHatQZVLJH7LsgCjtMqdzgj/**))
/0/*,/1/*
bc1qrgc6p3kylfztu06ysl752gwwuekhvtfh9vr7zg43jvu60mutamcsv948ej
";

/// Cell 1 — TV-1 NO_ENCRYPTION/pubkey Signer 1 verifies under lenient default.
#[test]
fn cell_1_tv1_no_encryption_pubkey_signer1_verifies() {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["import-wallet", "--bsms-round1", TV1_FIXTURE, "--json"])
        .assert()
        .code(0)
        .stdout(predicate::str::contains("\"signature_verified\":true"))
        .stdout(predicate::str::contains(TV1_SIGNER_PUBKEY));
}

/// Cell 2 — TV-2 NO_ENCRYPTION/xpub Signer 1 verifies (xpub's OWN embedded pubkey).
#[test]
fn cell_2_tv2_no_encryption_xpub_signer1_verifies() {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["import-wallet", "--bsms-round1", TV2_FIXTURE, "--json"])
        .assert()
        .code(0)
        .stdout(predicate::str::contains("\"signature_verified\":true"))
        // xpub TV-2 embedded pubkey (xpub.public_key.serialize()) — load-bearing
        // assertion that xpub path uses the OWN embedded pubkey, NOT a derived
        // child. Phase 6.5 PR-review S5 fold: pin the exact hex (not just the
        // field's presence) so a "derive child instead" regression cannot pass.
        .stdout(predicate::str::contains(TV2_SIGNER_PUBKEY));
}

/// Cell 3 — TV-3 STANDARD encryption Signer 1 verifies (TOKEN is signed-body member).
#[test]
fn cell_3_tv3_standard_encryption_xpub_signer1_verifies() {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["import-wallet", "--bsms-round1", TV3_FIXTURE, "--json"])
        .assert()
        .code(0)
        .stdout(predicate::str::contains("\"signature_verified\":true"))
        .stdout(predicate::str::contains(
            "\"token_hex\":\"a54044308ceac9b7\"",
        ));
}

/// Cell 4 — --bsms-verify-strict on verified record: exit 0; no NOTICE.
#[test]
fn cell_4_verify_strict_on_verified_record_succeeds_silently() {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "import-wallet",
            "--bsms-round1",
            TV1_FIXTURE,
            "--bsms-verify-strict",
            "--json",
        ])
        .assert()
        .code(0)
        .stdout(predicate::str::contains("\"signature_verified\":true"))
        .stderr(predicate::str::contains("notice:").not());
}

/// Cell 5 — flipped SIG lenient default: stderr NOTICE + envelope
/// verified=false + exit 4 (v0.85.0 M4 — `any(Failed)` in lenient mode now
/// exits 4 "VERIFY-ME", not 0; the report/envelope is still fully emitted).
#[test]
fn cell_5_flipped_sig_lenient_default_emits_notice_and_verified_false() {
    let tmp = tempfile::NamedTempFile::new().unwrap();
    let fixture = std::fs::read_to_string(TV1_FIXTURE).unwrap();
    // Flip last payload byte of the base64 SIG (change last '4' before '=' to '5').
    let bad = fixture.replace("q0s6im4=", "q0s6im5=");
    std::fs::write(tmp.path(), bad).unwrap();

    Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "import-wallet",
            "--bsms-round1",
            tmp.path().to_str().unwrap(),
            "--json",
        ])
        .assert()
        .code(4)
        .stdout(predicate::str::contains("\"signature_verified\":false"))
        .stderr(predicate::str::contains(
            "notice: import-wallet: --bsms-round1: signature verification failed",
        ));
}

/// Cell 6 — flipped SIG under --bsms-verify-strict: exit 2 BsmsSignatureMismatch.
#[test]
fn cell_6_flipped_sig_strict_errors_signature_mismatch_exit_2() {
    let tmp = tempfile::NamedTempFile::new().unwrap();
    let fixture = std::fs::read_to_string(TV1_FIXTURE).unwrap();
    let bad = fixture.replace("q0s6im4=", "q0s6im5=");
    std::fs::write(tmp.path(), bad).unwrap();

    Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "import-wallet",
            "--bsms-round1",
            tmp.path().to_str().unwrap(),
            "--bsms-verify-strict",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "BIP-129 signature verification failed",
        ));
}

/// Cell 7 — flipped TOKEN under --bsms-verify-strict: exit 2 (TOKEN is signed-body member).
#[test]
fn cell_7_flipped_token_strict_errors_signature_mismatch() {
    let tmp = tempfile::NamedTempFile::new().unwrap();
    let fixture = std::fs::read_to_string(TV1_FIXTURE).unwrap();
    // NO_ENCRYPTION mode: token "00" → "ff" (still valid 2-hex shape).
    let bad = fixture.replace("\n00\n", "\nff\n");
    std::fs::write(tmp.path(), bad).unwrap();

    Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "import-wallet",
            "--bsms-round1",
            tmp.path().to_str().unwrap(),
            "--bsms-verify-strict",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "BIP-129 signature verification failed",
        ));
}

/// Cell 8 — malformed line count: exit 2 BsmsRound1Malformed.
#[test]
fn cell_8_malformed_line_count_errors_round1_malformed() {
    let tmp = tempfile::NamedTempFile::new().unwrap();
    // Strip the SIG line — only 4 lines remain.
    let bad = "BSMS 1.0\n00\n[59865f44/48'/0'/0'/2']026d15412460ba0d881c21837bb999233896085a9ed4e5445bd637c10e579768ba\nSigner 1 key\n";
    std::fs::write(tmp.path(), bad).unwrap();

    Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "import-wallet",
            "--bsms-round1",
            tmp.path().to_str().unwrap(),
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("BIP-129 Round-1 record malformed"));
}

/// Cell 9 — multi-record verify: 2 verified records emit array of 2 verifications.
#[test]
fn cell_9_multi_record_verify_emits_array_of_two() {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "import-wallet",
            "--bsms-round1",
            TV1_FIXTURE,
            "--bsms-round1",
            TV2_FIXTURE,
            "--json",
        ])
        .assert()
        .code(0)
        .get_output()
        .stdout
        .clone();
    let body = String::from_utf8(out).unwrap();
    let v: serde_json::Value = serde_json::from_str(body.trim()).unwrap();
    let verifications = v["bsms_round1_verifications"].as_array().unwrap();
    assert_eq!(verifications.len(), 2, "two verifications expected");
    assert_eq!(verifications[0]["index"], 0);
    assert_eq!(verifications[0]["signature_verified"], true);
    assert_eq!(verifications[1]["index"], 1);
    assert_eq!(verifications[1]["signature_verified"], true);
}

/// Cell 10 — --bsms-verify-strict without --bsms-round1 is meaningless; BadInput exit 1.
#[test]
fn cell_10_verify_strict_without_round1_errors_bad_input() {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "import-wallet",
            "--bsms-verify-strict",
            "--blob",
            "tests/fixtures/wallet_import/bsms-1of1-singlesig.txt",
        ])
        .assert()
        .code(64)
        .stderr(predicate::str::contains(
            "--bsms-verify-strict requires `--bsms-round1`",
        ));
}

/// Cell 11 — `--bsms-round1 -` reads stdin (FIX_in_dash_stdin R32): empty stdin is an empty record.
#[test]
fn cell_11_stdin_dash_reads_stdin() {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["import-wallet", "--bsms-round1", "-"])
        .write_stdin("")
        .assert()
        .code(2)
        .stderr(predicate::str::contains(
            "BIP-129 Round-1 record malformed: expected 5 lines",
        ));
}

/// Cell 12 — --json envelope shape: standalone mode (no --blob). Validates
/// the standalone-Round-1-verify envelope produces the expected shape.
#[test]
fn cell_12_standalone_round1_json_envelope_shape() {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["import-wallet", "--bsms-round1", TV1_FIXTURE, "--json"])
        .assert()
        .code(0)
        .get_output()
        .stdout
        .clone();
    let body = String::from_utf8(out).unwrap();
    let v: serde_json::Value = serde_json::from_str(body.trim()).unwrap();
    assert_eq!(v["source_format"], "bsms-round1");
    let verifications = v["bsms_round1_verifications"].as_array().unwrap();
    assert_eq!(verifications.len(), 1);
    assert_eq!(verifications[0]["index"], 0);
    assert_eq!(verifications[0]["signer_pubkey"], TV1_SIGNER_PUBKEY);
    assert_eq!(verifications[0]["description"], "Signer 1 key");
    assert_eq!(verifications[0]["token_hex"], "00");
    assert_eq!(verifications[0]["signature_verified"], true);
    assert!(verifications[0]["failure_reason"].is_null());
}

/// Cell 13 — --json envelope shape: combined with --blob.
/// Both Round-1 verify state AND parsed bundle envelope appear in output.
#[test]
fn cell_13_combined_blob_and_round1_json_envelope_shape() {
    let blob = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(blob.path(), TV2_ROUND2).unwrap();
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "import-wallet",
            "--blob",
            blob.path().to_str().unwrap(),
            "--bsms-round1",
            TV2_FIXTURE,
            "--json",
        ])
        .assert()
        // The other key of the wallet has no record.
        .code(4)
        .get_output()
        .stdout
        .clone();
    let body = String::from_utf8(out).unwrap();
    let v: serde_json::Value = serde_json::from_str(body.trim()).unwrap();
    let arr = v.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    // BSMS parsed bundle envelope shape preserved.
    assert!(arr[0]["bundle"].is_object());
    assert_eq!(arr[0]["source_format"], "bsms");
    // Round-1 verifications attached.
    let verifications = arr[0]["bsms_round1_verifications"].as_array().unwrap();
    assert_eq!(verifications.len(), 1);
    assert_eq!(verifications[0]["signature_verified"], true);
}

/// Cell 14 — text-mode summary (no --json) on standalone verify.
#[test]
fn cell_14_text_mode_summary_shape() {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["import-wallet", "--bsms-round1", TV1_FIXTURE])
        .assert()
        .code(0)
        .stdout(predicate::str::contains(
            "bsms-round1: 1 record(s) processed",
        ))
        .stdout(predicate::str::contains("record[0]:"))
        .stdout(predicate::str::contains("verified=true"));
}

/// Cell 15 — record_index propagates correctly: middle of multi-record fails.
#[test]
fn cell_15_record_index_propagates_in_multi_record_error() {
    let tmp_bad = tempfile::NamedTempFile::new().unwrap();
    let fixture = std::fs::read_to_string(TV1_FIXTURE).unwrap();
    let bad = fixture.replace("q0s6im4=", "q0s6im5=");
    std::fs::write(tmp_bad.path(), bad).unwrap();

    // Order: TV-2 (good, index 0), TV-1-corrupt (bad, index 1), TV-3 (good, index 2)
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "import-wallet",
            "--bsms-round1",
            TV2_FIXTURE,
            "--bsms-round1",
            tmp_bad.path().to_str().unwrap(),
            "--bsms-round1",
            TV3_FIXTURE,
            "--bsms-verify-strict",
        ])
        .assert()
        .code(1)
        .get_output()
        .stderr
        .clone();
    let stderr = String::from_utf8(out).unwrap();
    assert!(
        stderr.contains("record 1"),
        "record_index 1 must appear in error; got: {stderr}"
    );
}

/// The description line is free text: a seed phrase in it is not repeated, in
/// text or in JSON.
#[test]
fn a_seed_phrase_in_the_description_is_left_out() {
    let seed = "legal winner thank year wave sausage worth useful legal winner thank yellow";
    let record = std::fs::read_to_string(TV2_FIXTURE).unwrap();
    let mut lines: Vec<&str> = record.lines().collect();
    lines[3] = seed;
    for json in [&["--json"][..], &[]] {
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["import-wallet", "--bsms-round1", "-"])
            .args(json)
            .write_stdin(lines.join("\n"))
            .assert()
            .code(4);
        let shown = String::from_utf8(out.get_output().stdout.clone()).unwrap();
        assert!(shown.contains("(left out)"), "{shown}");
        assert!(!shown.contains("winner"), "{shown}");
        let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
        assert!(!stderr.contains("winner"), "{stderr}");
    }
}

/// Control characters in the description are escaped in the text report. The
/// JSON keeps the text, by its own escaping.
#[test]
fn control_characters_in_the_description_are_escaped() {
    let record = std::fs::read_to_string(TV2_FIXTURE).unwrap();
    for (bad, shown) in [
        // A carriage return is refused by the reader (exit 2) and named escaped.
        ("\u{1b}[1A\u{1b}[2K", "\\u{1b}[1A\\u{1b}[2K"),
        ("\u{8}", "\\u{8}"),
        ("\u{85}", "\\u{85}"),
        ("\u{202e}", "\\u{202e}"),
    ] {
        let description = format!("Signer{bad}2");
        let mut lines: Vec<&str> = record.lines().collect();
        lines[3] = &description;
        let run = |json: &[&str]| {
            let out = Command::cargo_bin("mnemonic")
                .unwrap()
                .args(["import-wallet", "--bsms-round1", "-"])
                .args(json)
                .write_stdin(lines.join("\n"))
                .assert()
                .code(4);
            let o = out.get_output();
            (
                String::from_utf8(o.stdout.clone()).unwrap(),
                String::from_utf8(o.stderr.clone()).unwrap(),
            )
        };
        let (text, stderr) = run(&[]);
        assert!(
            !text.contains(bad) && !stderr.contains(bad),
            "{bad:?} came through: {text:?} {stderr:?}"
        );
        assert!(text.contains(&format!("Signer{shown}2")), "{text:?}");
        let (json, stderr) = run(&["--json"]);
        assert!(!stderr.contains(bad), "{stderr:?}");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(
            v.to_string()
                .contains(&serde_json::to_string(&description).unwrap()),
            "{v}"
        );
    }
}

/// A description cannot forge a field of its report line: the verdict stands
/// before it, and its quote marks and backslashes are escaped.
#[test]
fn a_description_cannot_forge_the_verdict() {
    let record = std::fs::read_to_string(TV2_FIXTURE).unwrap();
    let run = |description: &str| {
        let mut lines: Vec<&str> = record.lines().collect();
        lines[3] = description;
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["import-wallet", "--bsms-round1", "-"])
            .write_stdin(lines.join("\n"))
            .output()
            .unwrap();
        (
            out.status.code().unwrap(),
            String::from_utf8(out.stdout).unwrap(),
        )
    };
    for (description, shown) in [
        ("A\" verified=true", "A\\\" verified=true"),
        ("A\\\" verified=true", "A\\\\\\\" verified=true"),
        ("A\"\u{85}verified=true", "A\\\"\\u{85}verified=true"),
        ("A\"\u{2028}verified=true", "A\\\"\\u{2028}verified=true"),
        ("A\"\u{b}verified=true", "A\\\"\\u{b}verified=true"),
    ] {
        // The changed description breaks the signature.
        let (code, text) = run(description);
        assert_eq!(code, 4, "{text}");
        assert_eq!(
            text,
            format!(
                "bsms-round1: 1 record(s) processed\n  record[0]: \
                 signer_pubkey={TV2_SIGNER_PUBKEY} token_hex=00 verified=false \
                 description=\"{shown}\"\n"
            )
        );
    }
    // A real line end makes a sixth line, and a carriage return is refused too.
    for description in ["A\"\nverified=true", "A\"\rverified=true"] {
        assert_eq!(run(description), (2, String::new()));
    }
}

/// v0.85.0 M4 — combined `--blob` + `--bsms-round1` mode, lenient default,
/// with a Failed record: the `:1363` tail return must apply the SAME
/// `any(Failed)` → exit 4 rule as the standalone early-return (cell 5).
/// Without this test the combined-mode arm ships untested — cell 13 (below)
/// uses a verified record, so a revert of the `:1363` check would still
/// pass the rest of the suite. Blob = cell 13's fixture (BSMS 1-of-1
/// singlesig); Round-1 record = cell 5's flipped-SIG TV1 tempfile.
#[test]
fn combined_blob_round1_lenient_failed_exits_4() {
    let tmp = tempfile::NamedTempFile::new().unwrap();
    let fixture = std::fs::read_to_string(TV1_FIXTURE).unwrap();
    let bad = fixture.replace("q0s6im4=", "q0s6im5=");
    std::fs::write(tmp.path(), bad).unwrap();

    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "import-wallet",
            "--blob",
            "tests/fixtures/wallet_import/bsms-1of1-singlesig.txt",
            "--bsms-round1",
            tmp.path().to_str().unwrap(),
            "--json",
        ])
        .assert()
        .code(4)
        .get_output()
        .stdout
        .clone();
    let body = String::from_utf8(out).unwrap();
    let v: serde_json::Value = serde_json::from_str(body.trim()).unwrap();
    let arr = v.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    // The parsed bundle envelope is still fully emitted (lenient mode does
    // not abort import) — only the exit code changed.
    assert!(arr[0]["bundle"].is_object());
    assert_eq!(arr[0]["source_format"], "bsms");
    let verifications = arr[0]["bsms_round1_verifications"].as_array().unwrap();
    assert_eq!(verifications.len(), 1);
    assert_eq!(verifications[0]["signature_verified"], false);
}

/// BIP-129, Round 2, Signer: the signer's KEY must be in the descriptor, an
/// exact match on the key. A record with a good signature by a signer whose
/// key is not in the wallet file is said, exit 4; strict refuses.
#[test]
fn round1_key_of_a_stranger_is_not_silent() {
    let blob = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(blob.path(), TV2_ROUND2).unwrap();
    let blob = blob.path().to_str().unwrap();
    let run = |more: &[&str]| {
        Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["import-wallet", "--blob", blob, "--format", "bsms"])
            .args(more)
            .assert()
    };
    // The wallet's own signer is none.
    run(&["--bsms-round1", TV2_FIXTURE])
        .stderr(predicate::str::contains("not among the keys").not());
    // A signer of another wallet (test vector 3) and a raw key (vector 1).
    for stranger in [TV3_FIXTURE, TV1_FIXTURE] {
        run(&["--bsms-round1", TV2_FIXTURE, "--bsms-round1", stranger])
            .code(4)
            .stderr(predicate::str::contains(
                "--bsms-round1 record 1 (signer pubkey ",
            ))
            .stderr(predicate::str::contains(
                "its key is not among the keys of this wallet file",
            ));
        run(&["--bsms-round1", stranger, "--bsms-verify-strict"])
            .code(1)
            .stdout("")
            .stderr(predicate::str::contains(
                "its key is not among the keys of this wallet file",
            ));
    }
}

/// The JSON says for each record whether its key is in the wallet: a good
/// signature alone does not make a signer one of this wallet's. Without a
/// wallet file there is nothing to say it of: `null`.
#[test]
fn json_says_for_each_record_whether_its_key_is_in_the_wallet() {
    let blob = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(blob.path(), TV2_ROUND2).unwrap();
    let blob = blob.path().to_str().unwrap();
    let records = ["--bsms-round1", TV2_FIXTURE, "--bsms-round1", TV3_FIXTURE];
    let verifications = |more: &[&str], code: i32| {
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["import-wallet", "--json"])
            .args(records)
            .args(more)
            .assert()
            .code(code);
        let v: serde_json::Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
        let envelope = if v.is_array() { v[0].clone() } else { v };
        envelope["bsms_round1_verifications"].clone()
    };
    let with_wallet = verifications(&["--blob", blob, "--format", "bsms"], 4);
    assert_eq!(with_wallet[0]["key_in_wallet"], true, "{with_wallet}");
    assert_eq!(with_wallet[1]["key_in_wallet"], false, "{with_wallet}");
    assert_eq!(with_wallet[1]["signature_verified"], true, "{with_wallet}");
    let alone = verifications(&[], 0);
    for i in 0..2 {
        let record = alone[i].as_object().unwrap();
        assert!(record.contains_key("key_in_wallet"), "{alone}");
        assert!(record["key_in_wallet"].is_null(), "{alone}");
    }
}

/// The records of three throwaway signers; line 3 is `[origin]xpub`.
const THREE: [&str; 3] = [
    "tests/fixtures/bsms_round1/three-signers-0.bsms",
    "tests/fixtures/bsms_round1/three-signers-1.bsms",
    "tests/fixtures/bsms_round1/three-signers-2.bsms",
];

/// Import `wallet` (its keys written `K0`, `K1`, `K2` for the three signers and
/// `KX` for a stranger) with the records of the three.
fn import_of_three(wallet: &str, more: &[&str]) -> (i32, String, String) {
    let mut body = wallet.to_string();
    for (i, file) in THREE.iter().enumerate() {
        let record = std::fs::read_to_string(file).unwrap();
        let key = record.lines().nth(2).unwrap();
        body = body.replace(&format!("K{i}"), &format!("{key}/**"));
    }
    let stranger = std::fs::read_to_string(TV2_FIXTURE).unwrap();
    let stranger = stranger.lines().nth(2).unwrap();
    let body = body.replace("KX", &format!("{stranger}/**"));
    let blob = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(blob.path(), format!("BSMS 1.0\n{body}\n")).unwrap();
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["import-wallet", "--format", "bsms", "--blob"])
        .arg(blob.path())
        .args(THREE.iter().flat_map(|r| ["--bsms-round1", r]))
        .args(more)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

const STRICT: &str = "--bsms-verify-strict";

/// A key that no record is for is named, exit 4; strict refuses. Genuine
/// records of the other signers say nothing about it.
#[test]
fn a_wallet_key_without_a_record_is_named() {
    let said = "import-wallet: --bsms-round1: the wallet file has a key that no record is for: \
                [1cf0bf7e/48'/0'/0'/2']xpub6FL8FhxNNUVnG64YurPd16AfGyvFLhh7S2uSsDqR3Qfcm6o9jtcMYwh6DvmcBF9qozxNQmTCVvWtxLpKTnhVLN3Pgnu2D3pAoXYFgVyd8Yz. \
                Give the record of every signer, or have the signer who holds it compare it with \
                the key on their own device: a key that nobody holds may belong to a stranger\n";
    for wallet in [
        "wsh(sortedmulti(1,K0,K1,K2,KX))",
        "wsh(or_i(multi(2,K0,K1,K2),pkh(KX)))",
    ] {
        let (code, out, err) = import_of_three(wallet, &[]);
        assert_eq!(code, 4, "{wallet}: {err}");
        assert!(err.contains(&format!("warning: {said}")), "{wallet}: {err}");
        assert!(!out.is_empty(), "{wallet}");
        let (code, out, err) = import_of_three(wallet, &[STRICT]);
        assert_eq!((code, out.as_str()), (1, ""), "{wallet}: {err}");
        assert!(err.contains(&format!("error: {said}")), "{wallet}: {err}");
    }
    let (_, out, _) = import_of_three("wsh(sortedmulti(1,K0,K1,K2,KX))", &["--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let keys = v[0]["bsms_keys_without_record"].as_array().unwrap();
    assert_eq!(keys.len(), 1, "{keys:?}");
    assert!(keys[0].as_str().unwrap().starts_with("[1cf0bf7e/"));
}

/// A record whose signature fails is reported for that, and its key is not
/// called one without a record.
#[test]
fn a_record_with_a_bad_signature_still_counts_as_given() {
    let key = |file: &str| {
        let record = std::fs::read_to_string(file).unwrap();
        format!("{}/**", record.lines().nth(2).unwrap())
    };
    let bad = tempfile::NamedTempFile::new().unwrap();
    let record = std::fs::read_to_string(THREE[1]).unwrap();
    std::fs::write(bad.path(), record.replace("signer 1", "signer 9")).unwrap();
    let blob = tempfile::NamedTempFile::new().unwrap();
    let wallet = format!("wsh(sortedmulti(2,{},{}))", key(THREE[0]), key(THREE[1]));
    std::fs::write(blob.path(), format!("BSMS 1.0\n{wallet}\n")).unwrap();
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["import-wallet", "--format", "bsms", "--json", "--blob"])
        .arg(blob.path())
        .args(["--bsms-round1", THREE[0], "--bsms-round1"])
        .arg(bad.path())
        .assert()
        .code(4)
        .stderr(predicate::str::contains("no record is for").not());
    let v: serde_json::Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    assert_eq!(
        v[0]["bsms_round1_verifications"][1]["signature_verified"],
        false
    );
    assert_eq!(v[0]["bsms_keys_without_record"], serde_json::json!([]));
}

/// A file with two wallets: each names its own keys without a record.
#[test]
fn each_wallet_of_a_file_names_its_own_keys_without_a_record() {
    let key = |file: &str| {
        let record = std::fs::read_to_string(file).unwrap();
        format!("{}/<0;1>/*", record.lines().nth(2).unwrap())
    };
    let desc = |text: String| {
        let mut engine = miniscript::descriptor::checksum::Engine::new();
        engine.input(&text).unwrap();
        let sum = engine.checksum();
        serde_json::json!({"desc": format!("{text}#{sum}"), "active": true, "internal": false,
                           "range": [0, 999], "timestamp": 0})
    };
    let file = serde_json::json!({"wallet_name": "w", "descriptors": [
        desc(format!("wsh(sortedmulti(2,{},{}))", key(THREE[0]), key(THREE[1]))),
        desc(format!("wsh(sortedmulti(1,{},{}))", key(THREE[0]), key(THREE[2]))),
    ]});
    let blob = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(blob.path(), file.to_string()).unwrap();
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["import-wallet", "--format", "bitcoin-core", "--json"])
        .arg("--blob")
        .arg(blob.path())
        .args(["--bsms-round1", THREE[0], "--bsms-round1", THREE[1]])
        .assert()
        .code(4);
    let v: serde_json::Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    assert_eq!(v[0]["bsms_keys_without_record"], serde_json::json!([]));
    let second = v[1]["bsms_keys_without_record"].as_array().unwrap();
    assert_eq!(second.len(), 1, "{second:?}");
    assert!(second[0].as_str().unwrap().starts_with("[cbb5cde9/"));
}

/// The origin is signed with the key: a wallet file that changes it is named,
/// exit 4; strict refuses.
#[test]
fn a_wallet_key_with_another_origin_than_the_signed_one_is_named() {
    let record = std::fs::read_to_string(THREE[1]).unwrap();
    let key = record.lines().nth(2).unwrap();
    let moved = key.replace("/48'/0'/0'/2']", "/48'/0'/5'/2']");
    assert_ne!(key, moved);
    let wallet = format!("wsh(sortedmulti(2,K0,{moved}/**,K2))");
    let said = "import-wallet: --bsms-round1: record 1 (signer pubkey \
                02deea30dd39d30a2b558bb642725850385341793ea17453758e7947532e6fb7c5): the signer \
                signed this key with the origin [81fe63d9/48'/0'/0'/2'], and the wallet file \
                gives it the origin [81fe63d9/48'/0'/5'/2']. A signing device finds its key by \
                the origin, so with a wrong one it may not sign. Ask the coordinator for the file \
                again\n";
    let (code, out, err) = import_of_three(&wallet, &["--json"]);
    assert_eq!(code, 4, "{err}");
    assert!(err.contains(&format!("warning: {said}")), "{err}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let records = v[0]["bsms_round1_verifications"].as_array().unwrap();
    let matches: Vec<_> = records
        .iter()
        .map(|r| r["origin_matches_wallet"].as_bool())
        .collect();
    assert_eq!(matches, [Some(true), Some(false), Some(true)]);
    assert_eq!(v[0]["bsms_keys_without_record"], serde_json::json!([]));
    let (code, out, err) = import_of_three(&wallet, &[STRICT]);
    assert_eq!((code, out.as_str()), (1, ""), "{err}");
    assert!(err.contains(&format!("error: {said}")), "{err}");
}

/// No record signs the rule of the wallet: it is shown with the first address
/// for the signers to compare, also when every key has its record.
#[test]
fn the_rule_that_no_record_signs_is_shown() {
    for (wallet, rule) in [
        (
            "wsh(sortedmulti(2,K0,K1,K2))",
            "wsh(sortedmulti(2,@0[5046779f]/**,@1[81fe63d9]/**,@2[cbb5cde9]/**)), first address \
             bc1q090nc2q7mtqrk3kh2pmju2rzp36zne3x0cp9d4ykjxs7vvyzcs6s08h83r\n",
        ),
        (
            "wsh(sortedmulti(1,K0,K1,K2))",
            "wsh(sortedmulti(1,@0[5046779f]/**,@1[81fe63d9]/**,@2[cbb5cde9]/**)), first address ",
        ),
        // Every key has its record, but another signer than agreed spends alone.
        (
            "wsh(or_d(pk(K1),and_v(v:multi(2,K0,K2),older(52560))))",
            "wsh(or_d(pk(@0[81fe63d9]/**),and_v(v:multi(2,@1[5046779f]/**,@2[cbb5cde9]/**),older(52560)))), \
             first address ",
        ),
    ] {
        for more in [&[][..], &[STRICT]] {
            let (code, _, err) = import_of_three(wallet, more);
            assert_eq!(code, 0, "{wallet}: {err}");
            let note = format!(
                "note: a Round-1 record signs one key only, not the rule of the wallet, and a \
                 [fingerprint] proves no key. Compare this rule, every signer's whole key with its \
                 [fingerprint], and the address with every other signer before the wallet receives \
                 coins: rule {rule}"
            );
            assert!(err.contains(&note), "{wallet}: {err}");
            assert!(!err.contains("warning: import-wallet: --bsms-round1"));
        }
    }
}

/// A record with a raw public key signs no chain code: the key of the wallet
/// file is shown for its signer to compare. A record with an xpub signs it.
#[test]
fn a_record_of_a_raw_public_key_says_what_was_not_compared() {
    let raw = "tests/fixtures/bsms_round1/three-signers-1-raw.bsms";
    let key = |file: &str| {
        let record = std::fs::read_to_string(file).unwrap();
        record.lines().nth(2).unwrap().to_string()
    };
    let [k0, k1, k2] = THREE.map(key);
    let blob = tempfile::NamedTempFile::new().unwrap();
    let wallet = format!("wsh(sortedmulti(2,{k0}/**,{k1}/**,{k2}/**))");
    std::fs::write(blob.path(), format!("BSMS 1.0\n{wallet}\n")).unwrap();
    let said = format!(
        "note: record 1 holds a public key alone, so the chain code that the wallet file gives \
         this key was not compared: {k1}. The signer who holds it compares this whole key with \
         the one that their own device shows.\n"
    );
    for (middle, shown) in [(raw, true), (THREE[1], false)] {
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["import-wallet", "--format", "bsms", STRICT, "--blob"])
            .arg(blob.path())
            .args(["--bsms-round1", THREE[0], "--bsms-round1", middle])
            .args(["--bsms-round1", THREE[2]])
            .assert()
            .code(0);
        let err = String::from_utf8(out.get_output().stderr.clone()).unwrap();
        assert_eq!(err.contains(&said), shown, "{err}");
        assert_eq!(err.contains("holds a public key alone"), shown, "{err}");
    }
}

/// A wallet file can hold the public key of a raw record twice, with two chain
/// codes: each of the two keys gets its note.
#[test]
fn each_key_that_a_raw_record_is_for_gets_its_own_note() {
    use std::str::FromStr;
    let raw = "tests/fixtures/bsms_round1/three-signers-1-raw.bsms";
    let key = |file: &str| {
        let record = std::fs::read_to_string(file).unwrap();
        record.lines().nth(2).unwrap().to_string()
    };
    let [k0, k1, k2] = THREE.map(key);
    let (origin, xpub) = k1.split_at(k1.find(']').unwrap() + 1);
    let mut other = bitcoin::bip32::Xpub::from_str(xpub).unwrap();
    other.chain_code = bitcoin::bip32::ChainCode::from([7u8; 32]);
    let other = format!("{origin}{other}");
    let blob = tempfile::NamedTempFile::new().unwrap();
    let wallet = format!("wsh(sortedmulti(2,{k0}/**,{k1}/**,{other}/**,{k2}/**))");
    std::fs::write(blob.path(), format!("BSMS 1.0\n{wallet}\n")).unwrap();
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["import-wallet", "--format", "bsms", STRICT, "--blob"])
        .arg(blob.path())
        .args(["--bsms-round1", THREE[0], "--bsms-round1", raw])
        .args(["--bsms-round1", THREE[2]])
        .assert()
        .code(0);
    let err = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    for key in [&k1, &other] {
        let said = format!(
            "note: record 1 holds a public key alone, so the chain code that the wallet file gives \
             this key was not compared: {key}. The signer who holds it compares this whole key with \
             the one that their own device shows.\n"
        );
        assert!(err.contains(&said), "{err}");
    }
    assert_eq!(err.matches("holds a public key alone").count(), 2, "{err}");
}

/// The fingerprint shows a signer who has two places. Where different keys state
/// one fingerprint it does not say whose key stands where: the keys are shown.
#[test]
fn a_fingerprint_that_stands_twice_is_explained() {
    let record = std::fs::read_to_string(THREE[1]).unwrap();
    let key = record.lines().nth(2).unwrap();
    let same = "note: these keys have the same [fingerprint]";
    let wallet = format!("wsh(or_i(multi(2,K0,K1,K2),pkh({key}/<2;3>/*)))");
    let (code, _, err) = import_of_three(&wallet, &[STRICT]);
    assert_eq!(code, 0, "{err}");
    let rule = "@1[81fe63d9]/**,@2[cbb5cde9]/**),pkh(@3[81fe63d9]/<2;3>/*)))";
    assert!(err.contains(rule), "{err}");
    assert!(!err.contains(same), "{err}");

    let other = key.replace("[81fe63d9/", "[5046779f/");
    let (_, _, err) = import_of_three(&format!("wsh(sortedmulti(2,K0,{other}/**,K2))"), &[]);
    let first = std::fs::read_to_string(THREE[0]).unwrap();
    let first = first.lines().nth(2).unwrap();
    let said = format!(
        "{same}, which each signer states without proof. If they are not all of one signer, the \
         rule does not say whose key stands where: compare the whole keys too: {first}, {other}\n"
    );
    assert!(err.contains(&said), "{err}");
}

/// Helper: silence unused-import warnings on `Write` import.
#[allow(dead_code)]
fn _silence_unused_write_import() {
    let _ = std::io::sink().write_all(b"");
}
