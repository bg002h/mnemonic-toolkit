//! A key below the master cannot stand for the master fingerprint.
//!
//! `convert --to fingerprint` used to print an account key's own fingerprint
//! (hash160 of its public key) where help and manual promise the master's.
//! `bundle` then wrote that number into the origin on the cards, and
//! `verify-bundle` said ok.
//!
//! Keys: the published test phrase "abandon ... about", signet. The numbers
//! come from an independent BIP-32 implementation (promise hunt p1, `ref.py`):
//! master 73c5da0a, account key m/84'/1'/0' e99b8628.

#![allow(missing_docs)]

use assert_cmd::Command;
use std::str::FromStr;

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const ACCOUNT: &str = "tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M";
const MASTER_FP: &str = "73c5da0a";
const OWN_FP: &str = "e99b8628";

fn run(args: &[&str]) -> (String, String, i32) {
    let a = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(args)
        .assert();
    let o = a.get_output();
    (
        String::from_utf8(o.stdout.clone()).unwrap(),
        String::from_utf8(o.stderr.clone()).unwrap(),
        o.status.code().unwrap(),
    )
}

/// The key of the test phrase at `path`, private and public.
fn key_at(path: &str) -> (String, String) {
    let secp = bitcoin::secp256k1::Secp256k1::new();
    let seed = bip39::Mnemonic::parse(PHRASE).unwrap().to_seed("");
    let master = bitcoin::bip32::Xpriv::new_master(bitcoin::NetworkKind::Test, &seed).unwrap();
    let path = bitcoin::bip32::DerivationPath::from_str(path).unwrap();
    let xprv = master.derive_priv(&secp, &path).unwrap();
    let xpub = bitcoin::bip32::Xpub::from_priv(&secp, &xprv);
    (xprv.to_string(), xpub.to_string())
}

fn to_fingerprint(from: &str, extra: &[&str]) -> (String, String, i32) {
    let mut args = vec!["convert", "--from", from, "--network", "signet"];
    args.extend_from_slice(extra);
    run(&args)
}

#[test]
fn account_key_to_fingerprint_is_refused() {
    let (xprv, xpub) = key_at("m/84'/1'/0'");
    assert_eq!(xpub, ACCOUNT);
    for from in [format!("xpub={xpub}"), format!("xprv={xprv}")] {
        for extra in [
            &["--to", "fingerprint"][..],
            &["--to", "fingerprint", "--json"][..],
            &["--to", "xpub,fingerprint"][..],
        ] {
            let (out, err, code) = to_fingerprint(&from, extra);
            assert_eq!(code, 2, "{extra:?}\n{out}{err}");
            assert_eq!(out, "", "nothing may be captured by a script: {extra:?}");
            // It says what the number is, and what it must not be used for.
            assert!(
                err.contains(&format!("{OWN_FP} is this key's own fingerprint")),
                "{err}"
            );
            assert!(err.contains("Do not use it as an origin"), "{err}");
            assert!(!err.contains(&xprv), "{err}");
        }
    }
}

/// At depth 1 the key records its parent's fingerprint, and that parent is
/// the master, so the refusal can name the right number.
#[test]
fn depth_one_key_to_fingerprint_names_the_masters() {
    let (_, xpub) = key_at("m/45'");
    let (out, err, code) = to_fingerprint(&format!("xpub={xpub}"), &["--to", "fingerprint"]);
    assert_eq!((out.as_str(), code), ("", 2), "{err}");
    assert!(
        err.contains(&format!("The master fingerprint is {MASTER_FP}")),
        "{err}"
    );
}

#[test]
fn master_key_and_seed_to_fingerprint_are_unchanged() {
    let (xprv, xpub) = key_at("m");
    for (from, extra) in [
        (format!("xpub={xpub}"), &["--to", "fingerprint"][..]),
        (format!("xprv={xprv}"), &["--to", "fingerprint"][..]),
        (
            format!("phrase={PHRASE}"),
            &["--to", "fingerprint", "--scheme", "bip84"][..],
        ),
    ] {
        let (out, err, code) = to_fingerprint(&from, extra);
        assert_eq!(code, 0, "{err}");
        assert_eq!(out, format!("fingerprint: {MASTER_FP}\n"));
    }
}

/// The mark of the mistake: an origin below the master whose fingerprint is
/// the key's own. Every road by which a key gets an origin refuses it, and the
/// master's own number passes.
#[test]
fn own_fingerprint_as_origin_is_refused() {
    let xpub = format!("@0.xpub={ACCOUNT}");
    for (fp, ok) in [(OWN_FP, false), (MASTER_FP, true)] {
        let slot_fp = format!("@0.fingerprint={fp}");
        let concrete = format!("wpkh([{fp}/84'/1'/0']{ACCOUNT}/<0;1>/*)");
        let scheme = ["--scheme", "bip84", "--slot", &xpub, "--slot", &slot_fp];
        let template = [
            "--descriptor",
            "wpkh(@0/<0;1>/*)",
            "--slot",
            &xpub,
            "--slot",
            &slot_fp,
        ];
        let written = ["--descriptor", concrete.as_str()];
        let bundle = ["bundle", "--network", "signet", "--no-engraving-card"];
        let keyless = [
            "bundle",
            "--network",
            "signet",
            "--no-engraving-card",
            "--md1-form",
            "template",
        ];
        let export = [
            "export-wallet",
            "--network",
            "signet",
            "--format",
            "descriptor",
        ];
        for (verb, wallet) in [
            (&bundle[..], &scheme[..]),
            (&bundle[..], &template[..]),
            (&bundle[..], &written[..]),
            (&keyless[..], &scheme[..]),
            (&export[..], &scheme[..]),
            (&export[..], &written[..]),
        ] {
            let args: Vec<&str> = verb.iter().chain(wallet).copied().collect();
            let (out, err, code) = run(&args);
            if ok {
                // 4: the path was not stated, so the cards say "unverified".
                assert!(code == 0 || code == 4, "{args:?}\n{err}");
                assert!(!err.contains("own fingerprint"), "{args:?}\n{err}");
                continue;
            }
            assert_eq!(code, 2, "{args:?}\n{out}{err}");
            assert_eq!(out, "", "{args:?}");
            assert!(
                err.contains(&format!("{OWN_FP} is this key's own fingerprint")),
                "{args:?}\n{err}"
            );
        }
    }
}

/// Cards that already carry the mistake are not called ok.
#[test]
fn verify_bundle_does_not_pass_an_own_fingerprint_origin() {
    // Made by the released 0.113.1 with `--slot @0.fingerprint=e99b8628`; the
    // key card made again in the form that names its wallet by its tie.
    let cards = include_str!("fixtures/own_fingerprint_origin_0.113.1.txt");
    let fp = format!("@0.fingerprint={OWN_FP}");
    let xpub = format!("@0.xpub={ACCOUNT}");
    let mut args = vec![
        "verify-bundle",
        "--network",
        "signet",
        "--scheme",
        "bip84",
        "--slot",
        &xpub,
        "--slot",
        &fp,
    ];
    for card in cards.lines() {
        args.push(if card.starts_with("mk1") {
            "--mk1"
        } else {
            "--md1"
        });
        args.push(card);
    }
    let (out, err, code) = run(&args);
    assert!(!out.contains("result: ok"), "{out}");
    assert_eq!(code, 2, "{out}{err}");
    assert!(
        err.contains(&format!("{OWN_FP} is this key's own fingerprint")),
        "{err}"
    );
}

/// A wallet file is shown as it is, with a warning; the cards of such a wallet
/// are refused.
#[test]
fn imported_own_fingerprint_origin_warns_and_makes_no_cards() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("wallet.txt");
    let envelope = dir.path().join("wallet.json");
    let own = format!("{OWN_FP} is this key's own fingerprint");
    for (fp, warned) in [(OWN_FP, true), (MASTER_FP, false)] {
        std::fs::write(&file, format!("wpkh([{fp}/84'/1'/0']{ACCOUNT}/<0;1>/*)\n")).unwrap();
        let import = [
            "import-wallet",
            "--network",
            "signet",
            "--format",
            "descriptor",
            "--blob",
            file.to_str().unwrap(),
            "--json",
        ];
        let (out, err, code) = run(&import);
        assert_eq!(code, 0, "{err}");
        assert_eq!(
            err.contains(&format!("warning: key @0: the origin [{fp}/84'/1'/0']")),
            warned,
            "{err}"
        );
        assert_eq!(err.contains(&own), warned, "{err}");
        std::fs::write(&envelope, out).unwrap();
        let json = envelope.to_str().unwrap();
        let (out, err, code) = run(&["bundle", "--network", "signet", "--import-json", json]);
        assert_eq!(code == 2, warned, "{err}");
        assert_eq!(out.is_empty(), warned, "{out}");
        assert_eq!(err.contains(&own), warned, "{err}");
        let (_, err, code) = run(&[
            "export-wallet",
            "--network",
            "signet",
            "--from-import-json",
            json,
            "--format",
            "descriptor",
        ]);
        assert_eq!(code, 0, "{err}");
        assert_eq!(err.contains(&own), warned, "{err}");
    }
}

/// The refusal names a command for the seed. A wallet with a BIP-39 passphrase
/// has another master fingerprint: the text must say so, and its command, run
/// with what it says to add, gives the number of that wallet.
#[test]
fn the_advice_covers_a_wallet_with_a_passphrase() {
    let (_, err, code) = to_fingerprint(&format!("xpub={ACCOUNT}"), &["--to", "fingerprint"]);
    assert_eq!(code, 2, "{err}");
    assert!(
        err.contains(
            "--scheme bip84 (for a wallet with a BIP-39 passphrase add --passphrase @env:VAR"
        ),
        "{err}"
    );
    let a = Command::cargo_bin("mnemonic")
        .unwrap()
        .env("VAR", "TREZOR")
        .args(
            "convert --from phrase=- --to fingerprint --scheme bip84 --passphrase @env:VAR"
                .split(' '),
        )
        .write_stdin(PHRASE)
        .assert()
        .success();
    let out = String::from_utf8(a.get_output().stdout.clone()).unwrap();
    assert_eq!(out, "fingerprint: b4e3f5ed\n");
}
