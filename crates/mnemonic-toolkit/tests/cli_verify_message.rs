//! v0.36.0 — `mnemonic verify-message` integration tests. Crypto oracle is the
//! unit suite in `src/verify_message.rs` (BIP-322 mediawiki vectors + a
//! self-generated legacy P2PKH vector). These exercise the CLI surface: the
//! exit-code convention, --format override, --json, and --message-* sources.

use assert_cmd::Command;
use predicates::prelude::*;

// BIP-322 simple vectors (the bip322 crate's SEGWIT_ADDRESS test = BIP-322 mediawiki).
const SEGWIT_ADDR: &str = "bc1q9vza2e8x573nczrlzms0wvx3gsqjx7vavgkx0l";
const SIG_HELLO: &str = "AkcwRAIgZRfIY3p7/DoVTty6YZbWS71bc5Vct9p9Fia83eRmw2QCICK/ENGfwLtptFluMGs2KsqoNSk89pO7F29zJLUx9a/sASECx/EgAxlkQpQ9hYjgGu6EBCPMVPwVIVJqO4XCsMvViHI=";

#[test]
fn bip322_valid_auto_exit_zero() {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "verify-message",
            "--address",
            SEGWIT_ADDR,
            "--message",
            "Hello World",
            "--signature",
            SIG_HELLO,
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("VALID").and(predicate::str::contains("bip322")));
}

#[test]
fn bip322_explicit_format() {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "verify-message",
            "--address",
            SEGWIT_ADDR,
            "--message",
            "Hello World",
            "--signature",
            SIG_HELLO,
            "--format",
            "bip322",
        ])
        .assert()
        .success();
}

#[test]
fn wrong_message_invalid_exit_one_clean_stdout() {
    // Cleanly-decoded-but-does-not-verify → exit 1, structured result on stdout (no stderr error).
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "verify-message",
            "--address",
            SEGWIT_ADDR,
            "--message",
            "Goodbye World",
            "--signature",
            SIG_HELLO,
        ])
        .assert()
        .code(1)
        .stdout(predicate::str::contains("INVALID"));
}

#[test]
fn legacy_format_on_segwit_errors() {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "verify-message",
            "--address",
            SEGWIT_ADDR,
            "--message",
            "Hello World",
            "--signature",
            SIG_HELLO,
            "--format",
            "legacy",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("P2PKH-only"));
}

#[test]
fn malformed_address_errors() {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "verify-message",
            "--address",
            "not-an-address",
            "--message",
            "x",
            "--signature",
            SIG_HELLO,
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("verify-message"));
}

#[test]
fn json_shape() {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "verify-message",
            "--address",
            SEGWIT_ADDR,
            "--message",
            "Hello World",
            "--signature",
            SIG_HELLO,
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(v["valid"], true);
    assert_eq!(v["format_matched"], "bip322");
    assert_eq!(v["format_requested"], "auto");
}

#[test]
fn message_via_stdin() {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "verify-message",
            "--address",
            SEGWIT_ADDR,
            "--message-stdin",
            "--signature",
            SIG_HELLO,
        ])
        .write_stdin("Hello World\n") // single trailing newline stripped
        .assert()
        .success()
        .stdout(predicate::str::contains("VALID"));
}

#[test]
fn message_source_mutually_exclusive() {
    // ArgGroup: --message + --message-stdin together is a clap error.
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "verify-message",
            "--address",
            SEGWIT_ADDR,
            "--message",
            "x",
            "--message-stdin",
            "--signature",
            SIG_HELLO,
        ])
        .assert()
        .failure();
}

// ── Key-binding forgery, end-to-end (responsible disclosure, 2026-08-02) ─────
// `bip322` 0.0.6–0.0.10 did not bind the witness public key to the challenged
// address for P2WPKH / P2SH-P2WPKH, so an unrelated key produced a proof the
// toolkit reported as VALID. Fixed upstream in 0.0.11 AND independently by the
// toolkit's own key-binding gate; these assert the CLI contract scripted
// consumers actually rely on: INVALID on stdout, exit 1, and `"valid": false`
// in the --json envelope.

// Frozen attack artifacts, generated with the vulnerable 0.0.10 signer (which
// performed no key↔address check either) against message "Hello World" using
// attacker key [0x42; 32] — a key controlling NEITHER address. Pinned as
// literals so these regressions do not depend on the crate's signing API, which
// changed shape in 0.0.11.
const FORGED_FOR_SEGWIT: &str = "AkgwRQIhAJTBOPamjqAO8JElIC5qar0xByZiH+vUa5TAeoPEwE+rAiABXk+5/GhuPg+Mc3spH+eLoSR/ln/EaNNG7+wXMIrGigEhAyRlPqxDRIgALMBrv7fxD+GJkeNfn+QwLb6m0jU9wKsc";
const P2SH_ADDR: &str = "3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy";
const FORGED_FOR_P2SH: &str = "AkgwRQIhAIqaalDGdYNZPLR61ST1AySk8LEJuYhNvMzHBCblydsgAiAV9e9FL69lt1KazEWAr6wjrDegUTDo/c0TNehBDflS1gEhAyRlPqxDRIgALMBrv7fxD+GJkeNfn+QwLb6m0jU9wKsc";

#[test]
fn p2wpkh_foreign_key_forgery_rejected_by_cli() {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "verify-message",
            "--address",
            SEGWIT_ADDR,
            "--message",
            "Hello World",
            "--signature",
            FORGED_FOR_SEGWIT,
        ])
        .assert()
        .code(1)
        .stdout(predicate::str::contains("INVALID"));
}

#[test]
fn p2sh_foreign_key_forgery_rejected_by_cli_json() {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "verify-message",
            "--address",
            P2SH_ADDR,
            "--message",
            "Hello World",
            "--signature",
            FORGED_FOR_P2SH,
            "--json",
        ])
        .assert()
        .code(1)
        .stdout(predicate::str::contains("\"valid\": false"));
}

// ── The BIP's own vector files (bitcoin/bips, `bip-0322/`), byte for byte. ──

fn vectors(file: &str) -> serde_json::Value {
    let path = std::path::Path::new("tests/fixtures/bip322").join(file);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// `verify-message`: (exit code, stdout, stderr).
fn check(address: &str, message: &str, signature: &str) -> (i32, String, String) {
    let a = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["verify-message", "--address", address, "--message", message])
        .arg(format!("--signature={signature}"))
        .assert();
    let o = a.get_output();
    (
        o.status.code().unwrap(),
        String::from_utf8(o.stdout.clone()).unwrap(),
        String::from_utf8(o.stderr.clone()).unwrap(),
    )
}

/// The genuine signatures of the vector files: (what, address, message, signature).
fn genuine() -> Vec<(String, String, String, String)> {
    let mut out = Vec::new();
    for file in ["basic-test-vectors.json", "generated-test-vectors.json"] {
        let v = vectors(file);
        for group in ["simple", "full", "proof_of_funds", "valid"] {
            for row in v[group].as_array().into_iter().flatten() {
                let s = |k: &str| row[k].as_str().unwrap_or_default().to_string();
                let mut sigs: Vec<String> = Vec::new();
                sigs.extend(row["signature"].as_str().map(String::from));
                for x in row["bip322_signatures"].as_array().into_iter().flatten() {
                    sigs.push(x.as_str().unwrap().to_string());
                }
                assert!(!sigs.is_empty(), "{row}");
                for sig in sigs {
                    let what = format!("{file} {group} {}{}", s("type"), s("description"));
                    out.push((what, s("address"), s("message"), sig));
                }
            }
        }
    }
    out
}

/// A genuine signature is VALID, or "not checked" where the tool does not cover
/// its form. It is never INVALID.
#[test]
fn bip322_vectors_genuine_are_valid_or_not_checked() {
    let (mut valid, mut not_checked) = (0, 0);
    for (what, address, message, sig) in genuine() {
        let (code, out, err) = check(&address, &message, &sig);
        match code {
            0 => {
                assert_eq!(out, "VALID  (format: bip322)\n", "{what}");
                assert!(!sig.starts_with("ful") && !sig.starts_with("pof"), "{what}");
                valid += 1;
            }
            _ => {
                assert_eq!((code, out.as_str()), (2, ""), "{what}: {err}");
                assert!(err.contains("not checked: "), "{what}: {err}");
                not_checked += 1;
            }
        }
    }
    // All the key-path and plain multisig ones of the "simple" groups, and the
    // rest: scripts, uncompressed keys, `ful` and `pof`.
    assert_eq!((valid, not_checked), (10, 17));
}

/// The prefix `smp` changes nothing: the finished BIP requires it, and the
/// signatures made before that rule do not have it.
#[test]
fn bip322_simple_prefix_is_read() {
    let v = vectors("basic-test-vectors.json");
    for row in v["simple"].as_array().unwrap() {
        for sig in row["bip322_signatures"].as_array().unwrap() {
            let bare = sig.as_str().unwrap().trim_start_matches("smp");
            for sig in [bare.to_string(), format!("smp{bare}")] {
                let (address, message) = (&row["address"], &row["message"]);
                let (code, out, err) =
                    check(address.as_str().unwrap(), message.as_str().unwrap(), &sig);
                assert_eq!(
                    (code, out.as_str()),
                    (0, "VALID  (format: bip322)\n"),
                    "{err}"
                );
                let (code, out, _) = check(address.as_str().unwrap(), "another message", &sig);
                assert_eq!((code, out.as_str()), (1, "INVALID  (format: bip322)\n"));
            }
        }
    }
}

/// None of the BIP's bad signatures is VALID.
#[test]
fn bip322_vectors_bad_are_never_valid() {
    let mut seen = 0;
    for (file, groups) in [
        ("basic-test-vectors.json", &["error"][..]),
        ("generated-negative-test-vectors.json", &[][..]),
    ] {
        let v = vectors(file);
        let rows = v.as_object().unwrap().iter();
        for (_, rows) in rows.filter(|(k, _)| groups.is_empty() || groups.contains(&k.as_str())) {
            for row in rows.as_array().unwrap() {
                let s = |k: &str| row[k].as_str().unwrap_or_default();
                let mut sigs: Vec<&str> = row["signature"].as_str().into_iter().collect();
                for x in row["bip322_signatures"].as_array().into_iter().flatten() {
                    sigs.push(x.as_str().unwrap());
                }
                assert!(!sigs.is_empty(), "{row}");
                for sig in sigs {
                    let (code, out, err) = check(s("address"), s("message"), sig);
                    assert!(code == 1 || code == 2, "{row}\n{code} {out}{err}");
                    assert!(!out.starts_with("VALID"), "{row}");
                    seen += 1;
                }
            }
        }
    }
    assert!(seen > 23, "{seen}");
}

/// What cannot be read is not an answer about the signer (the manual: exit 2).
#[test]
fn unreadable_signature_is_an_error_not_invalid() {
    // Cut off; not base64; bytes after the witness stack.
    let cut = &SIG_HELLO[..SIG_HELLO.len() - 8];
    let longer = "AQEAAA==";
    for sig in ["%%%", cut, longer, "smp%%%"] {
        let (code, out, err) = check(SEGWIT_ADDR, "Hello World", sig);
        assert_eq!((code, out.as_str()), (2, ""), "{sig}: {err}");
        assert!(err.contains("the signature cannot be read"), "{sig}: {err}");
    }
    // An old-style signature for a segwit address (many wallets make these).
    let old =
        "HyiLDcQQ1p2bKmyqM0e5oIBQtKSZds4kJQ+VbZWpr0kYA6Qkam2MlUeTr+lm1teUGHuLapfa43JjyrRqdSA0pxs=";
    let (code, out, err) = check(SEGWIT_ADDR, "Hello World", old);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("not checked: "), "{err}");
}

/// The same for a signature pasted badly, whatever the address type (hunt
/// w-paste, find F3: every one of these was INVALID but for a P2PKH address).
#[test]
fn a_badly_pasted_signature_is_an_error_for_every_address_type() {
    let quoted = format!("\"{SIG_HELLO}\"");
    let cut = &SIG_HELLO[..SIG_HELLO.len() - 10];
    for address in [
        SEGWIT_ADDR,
        P2SH_ADDR,
        "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2",
        "bc1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3qccfmv3",
        "bc1p5d7rjq7g6rdk2yhzks9smlaqtedr4dekq08ge8ztwac72sfr9rusxg3297",
    ] {
        for sig in [&quoted, cut, "", "hello"] {
            let (code, out, err) = check(address, "Hello World", sig);
            assert_eq!((code, out.as_str()), (2, ""), "{address} {sig:?}: {err}");
        }
    }
}

/// The spender of a P2SH-P2WPKH address with an UNCOMPRESSED key signed this
/// (test key 0x1111). BIP-322 has no rule against such a key and the tool does
/// not check it: that is "not checked", as for P2WPKH, and never INVALID.
#[test]
fn an_uncompressed_key_behind_p2sh_is_not_checked() {
    let address = "2MtGWxysodhvKveutQkVKWH4HjMxFTt7vTe";
    let sig = "smpAkgwRQIhAJ6y36po4AK/eR5woHc+nKdphkeuNP0zkdwo4NLZZl4XAiBMuUkSg8x2j7TEfc8NUNMCwic5DqoZHnzBp6JyeeOJ5wFBBHWSqrXUNhjdoT+6ceOZPNdRenEtPaSWZMBu4b09H3CvVU7od690KE1awK7xzPqKsnqSIq6XehtFfXnThhbqpBA=";
    let (code, out, err) = check(address, "Hello World", sig);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("its key is uncompressed"), "{err}");
    // Another address: the key is not the one it commits to.
    let (code, out, _) = check(P2SH_ADDR, "Hello World", sig);
    assert_eq!(code, 1, "{out}");
}

#[test]
fn edge_spaces_are_significant_and_explained() {
    for text in [" Hello World", "Hello World "] {
        Command::cargo_bin("mnemonic")
            .unwrap()
            .args([
                "verify-message",
                "--address",
                SEGWIT_ADDR,
                "--message",
                text,
                "--signature",
                SIG_HELLO,
            ])
            .assert()
            .code(1)
            .stdout(predicate::str::contains("INVALID"))
            .stderr(predicate::str::contains("leading or trailing whitespace"));
    }
}
