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
