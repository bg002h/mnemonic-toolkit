//! `import-wallet` never shows a private field of the wallet file: not in the
//! round-trip diff (stderr, and `roundtrip.diff` of `--json`), nor in a refusal.
//! Every secret below is a dummy.

use assert_cmd::Command;
use serde_json::{json, Value};
use std::io::Write;

/// BIP-32 test vector 1's master private key (published).
const XPRV: &str = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
const DUMMIES: [&str; 5] = ["dummyseed", "dummypass", "dummywif", "dummycosigner", XPRV];

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("tests/fixtures/wallet_import/{name}")).unwrap()
}

/// Run on `text`; no dummy may be on either stream. Returns (code, stdout, stderr).
fn import(what: &str, text: &str, extra: &[&str]) -> (i32, String, String) {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(text.as_bytes()).unwrap();
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["import-wallet", "--network", "mainnet", "--blob"])
        .arg(file.path())
        .args(extra)
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    for dummy in DUMMIES {
        assert!(
            !stdout.contains(dummy),
            "{what} {extra:?}: stdout shows {dummy}"
        );
        assert!(
            !stderr.contains(dummy),
            "{what} {extra:?}: stderr shows {dummy}"
        );
    }
    (out.status.code().unwrap(), stdout, stderr)
}

/// The run succeeds in both modes, says once in `--json` that contents were
/// left out, and still gives a diff that names the fields.
fn assert_hidden(what: &str, wallet: &Value) {
    // On one line, as programs write it, the whole file is in the diff; on many
    // lines only the changed ones are.
    let text = wallet.to_string();
    let pretty = serde_json::to_string_pretty(wallet).unwrap();
    for (text, extra) in [(&text, &[][..]), (&pretty, &[]), (&pretty, &["--json"])] {
        let (code, _, stderr) = import(what, text, extra);
        assert_eq!(code, 0, "{what}: {stderr}");
    }
    let (code, stdout, stderr) = import(what, &text, &["--json"]);
    assert_eq!(code, 0, "{what}: {stderr}");
    assert_eq!(
        stderr.matches("which may be private").count(),
        1,
        "{what}: {stderr}"
    );
    let envelope: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(envelope[0]["roundtrip"]["status"], "ok", "{what}");
    assert_eq!(envelope[0]["roundtrip"]["semantic_match"], true, "{what}");
    let diff = envelope[0]["roundtrip"]["diff"].as_str().unwrap();
    assert!(diff.contains("(left out)"), "{what}: {diff}");
}

fn private_keystore_fields(keystore: &mut Value) {
    keystore["seed"] = json!("dummyseed one two");
    keystore["xprv"] = json!(XPRV);
    keystore["passphrase"] = json!("dummypass");
    keystore["keypairs"] = json!({"02aa": "dummywif"});
}

#[test]
fn electrum_single_key_wallet_hides_its_private_fields() {
    let mut w: Value =
        serde_json::from_str(&fixture("electrum-standard-bip84-mainnet.json")).unwrap();
    private_keystore_fields(&mut w["keystore"]);
    w["keypairs"] = json!({"02aa": "dummywif"});
    assert_hidden("electrum standard", &w);
}

/// `x1/` (file version 54 and older) and `x1` (55 and later).
#[test]
fn electrum_cosigners_hide_their_private_fields_with_and_without_a_slash() {
    let mut w: Value = serde_json::from_str(&fixture("electrum-multisig-2of3-wsh.json")).unwrap();
    private_keystore_fields(&mut w["x1/"]);
    w["x2/"]["seed"] = json!("dummycosigner");
    assert_hidden("electrum x1/", &w);

    let slashless: serde_json::Map<String, Value> = w
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.trim_end_matches('/').to_string(), v.clone()))
        .collect();
    assert_hidden("electrum x1", &Value::Object(slashless));
}

/// The same diff is printed for every other JSON format, and for Bitcoin Core on
/// stderr without `--json` as well.
#[test]
fn other_wallet_files_hide_their_private_fields() {
    let mut sparrow: Value =
        serde_json::from_str(&fixture("sparrow-singlesig-p2wpkh.json")).unwrap();
    sparrow["keystores"][0]["seed"] =
        json!({"mnemonicString": "dummyseed", "passphrase": "dummypass"});
    sparrow["keystores"][0]["masterPrivateExtendedKey"] = json!({"key": XPRV});
    assert_hidden("sparrow", &sparrow);

    for name in [
        "specter-singlesig-p2wpkh.json",
        "jade-multisig-2of3-p2wsh.json",
        "coldcard-singlesig-bip84-mainnet.json",
        "core-bip84-mainnet.json",
    ] {
        let mut w: Value = serde_json::from_str(&fixture(name)).unwrap();
        w["seed"] = json!("dummyseed");
        w["xprv"] = json!(XPRV);
        w["notes"] = json!([{"passphrase": "dummypass"}, "dummywif"]);
        assert_hidden(name, &w);
    }
}

/// A private key under a name that is read, and one written twice (JSON readers
/// keep the last), are hidden as well.
#[test]
fn a_private_key_in_a_public_field_or_a_repeated_one_is_hidden() {
    let text = fixture("sparrow-singlesig-p2wpkh.json");
    let mut w: Value = serde_json::from_str(&text).unwrap();
    w["keystores"][0]["label"] = json!(format!("backup {XPRV}"));
    // Hidden on both sides of the diff, so the diff itself says nothing of it.
    let (code, _, stderr) = import("sparrow label", &w.to_string(), &["--json"]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stderr.contains("which may be private"), "{stderr}");

    let twice = text.replacen('{', &format!("{{\"name\": \"{XPRV}\","), 1);
    let (code, _, stderr) = import("sparrow name twice", &twice, &["--json"]);
    assert_eq!(code, 0, "{stderr}");
}

/// A setup file whose cosigner line holds an `xprv` is refused without
/// repeating the key.
#[test]
fn setup_file_refusal_does_not_repeat_a_private_key() {
    let text = fixture("coldcard-ms-2of3-p2wsh-with-xfp.txt");
    let start = text.find(": xpub").unwrap() + 2;
    let end = start + text[start..].find('\n').unwrap();
    let edited = format!("{}{XPRV}{}", &text[..start], &text[end..]);
    for extra in [&[][..], &["--json"][..]] {
        let (code, stdout, stderr) = import("setup file", &edited, extra);
        assert_eq!((code, stdout.as_str()), (2, ""), "{stderr}");
        assert!(stderr.contains("private key"), "{stderr}");
    }
}

/// What a person may have written into a setup file: a phrase, a raw key.
const PHRASE: &str = "dummyseed zebra zone zoo dummypass";
const HEX_KEY: &str = "e8f32e723decf4051aefac8e2c93c9c5b214313817cdb01a1494b917c8436b35";

/// The setup file as it is, and inside a Jade reply.
fn setup_file_and_jade_reply(text: &str) -> [(&'static str, String); 2] {
    let reply = json!({"id": "1", "multisig_name": "w", "multisig_file": text});
    [
        ("setup file", text.to_string()),
        ("jade", reply.to_string()),
    ]
}

/// A comment is not shown in the diff, whatever it says; the known lines are.
#[test]
fn setup_file_comment_is_left_out_of_the_diff() {
    let text = fixture("coldcard-ms-2of3-p2wsh-with-xfp.txt");
    for secret in [PHRASE, HEX_KEY] {
        for (what, file) in setup_file_and_jade_reply(&format!("# {secret}\n{text}")) {
            for extra in [&[][..], &["--json"][..]] {
                let (code, stdout, stderr) = import(what, &file, extra);
                assert_eq!(code, 0, "{what}: {stderr}");
                assert!(!stdout.contains(secret), "{what}: {stdout}");
                assert!(!stderr.contains(secret), "{what}: {stderr}");
                if !extra.is_empty() {
                    assert!(stdout.contains("(left out)"), "{what}");
                    assert!(stdout.contains("Policy: 2 of 3"), "{what}");
                    assert!(stderr.contains("which may be private"), "{what}: {stderr}");
                }
            }
        }
    }
}

/// A refusal names the line or the cosigner and the kind of fault, not the text.
#[test]
fn setup_file_refusals_do_not_repeat_the_line() {
    let text = fixture("coldcard-ms-2of3-p2wsh-with-xfp.txt");
    let key = text.find(": xpub").unwrap() + 2;
    let end = key + text[key..].find('\n').unwrap();
    let instead = |label: &str, value: &str| {
        let at = text.find(&format!("\n{label}:")).unwrap() + 1;
        let end = at + text[at..].find('\n').unwrap();
        format!("{}{label}: {value}{}", &text[..at], &text[end..])
    };
    for secret in [PHRASE, HEX_KEY] {
        let files = [
            (
                "cosigner",
                format!("{}{secret}{}", &text[..key], &text[end..]),
            ),
            ("bare line", format!("{text}{secret}\n")),
            ("bare first line", format!("{secret}\n{text}")),
            ("unknown header", format!("{text}{secret}: 1\n")),
            ("Policy", instead("Policy", secret)),
            ("Format", instead("Format", secret)),
            ("Derivation", instead("Derivation", secret)),
            ("XFP", instead("XFP", secret)),
            ("Sorted", format!("Sorted: {secret}\n{text}")),
        ];
        for (place, file) in files {
            for (what, file) in setup_file_and_jade_reply(&file) {
                for extra in [&[][..], &["--json"][..]] {
                    let what = format!("{what}, {place}");
                    let (code, stdout, stderr) = import(&what, &file, extra);
                    assert_eq!((code, stdout.as_str()), (2, ""), "{what}: {stderr}");
                    let repeated = [secret, "DUMMYSEED", "zebra", "ZEBRA"]
                        .iter()
                        .any(|s| stderr.contains(s));
                    assert!(!repeated, "{what}: {stderr}");
                    assert!(
                        stderr.contains("line ") || stderr.contains("cosigner"),
                        "{what}: {stderr}"
                    );
                }
            }
        }
    }
}

/// The BIP-39 test vector for zero entropy (published), and its first half.
const SEED: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const HALF: &str = "abandon abandon abandon abandon abandon about";

/// A path after the last cosigner belongs to nobody: the line is refused by
/// number, whatever it holds.
#[test]
fn setup_file_derivation_after_the_last_cosigner_is_refused() {
    let text = fixture("coldcard-ms-2of3-p2wsh-with-xfp.txt");
    let line = text.lines().count() + 1;
    for value in [SEED, HEX_KEY, "m/48'/0'/0'/2'"] {
        for (what, file) in setup_file_and_jade_reply(&format!("{text}Derivation: {value}\n")) {
            for extra in [&[][..], &["--json"][..]] {
                let (code, stdout, stderr) = import(what, &file, extra);
                assert_eq!((code, stdout.as_str()), (2, ""), "{what}: {stderr}");
                assert!(stderr.contains(&format!("line {line}: ")), "{stderr}");
                assert!(!stderr.contains(value), "{what}: {stderr}");
            }
        }
    }
}

/// A name is free text: the file is read, but a name that reads as a seed
/// phrase or a private key is not shown anywhere. Any other name is.
#[test]
fn setup_file_name_that_reads_as_a_secret_is_not_shown() {
    let text = fixture("coldcard-ms-2of3-p2wsh-with-xfp.txt");
    let unusual = format!("one two three {SEED}");
    let ms1 = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";
    for secret in [SEED, HALF, HEX_KEY, unusual.as_str(), ms1] {
        let named = text.replace("Name: TestMs2of3", &format!("Name: {secret}"));
        for (what, file) in setup_file_and_jade_reply(&named) {
            for extra in [&[][..], &["--json"][..]] {
                let (code, stdout, stderr) = import(what, &file, extra);
                assert_eq!(code, 0, "{what}: {stderr}");
                assert!(!stdout.contains(secret), "{what}: {stdout}");
                assert!(!stderr.contains(secret), "{what}: {stderr}");
            }
        }
    }
    let name = "Family vault, 2 of 3 (home)";
    let named = text.replace("Name: TestMs2of3", &format!("Name: {name}"));
    for (what, file) in setup_file_and_jade_reply(&named) {
        let (_, stdout, _) = import(what, &file, &["--json"]);
        assert!(stdout.contains(name), "{what}");
    }
}
