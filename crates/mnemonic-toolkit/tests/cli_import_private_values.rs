//! No import repeats a value that stands where a private key stands: in a field
//! for private keys, in the script, or in the place of a public key. It is left
//! out for its place and not for its shape, so a key of another coin, a WIF glued
//! to other text or a word nobody knows is left out too. All values are made up.

use assert_cmd::Command;
use serde_json::{json, Value};

const MARK: &str = "madeup";

fn values() -> [String; 6] {
    [
        format!("Ltpv71G8qDifUiNet{MARK}"),
        format!("dgpv51eADS3spNJhA{MARK}"),
        format!("drkvjLumcoVjbqdnR{MARK}"),
        format!("xyzKwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qY{MARK}"),
        format!("0011223344556677{MARK}8899aabbccddeeff"),
        MARK.to_string(),
    ]
}

fn fixture(name: &str) -> Value {
    let path = format!("tests/fixtures/wallet_import/{name}");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Every import of `file`, as text and as JSON: the mark is nowhere.
fn silent(what: &str, format: &str, file: &str) -> i32 {
    let mut code = -1;
    for json in [&[][..], &["--json"]] {
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["import-wallet", "--format", format, "--blob", "-"])
            .args(json)
            .write_stdin(file)
            .output()
            .unwrap();
        for stream in [&out.stdout, &out.stderr] {
            let text = String::from_utf8_lossy(stream);
            assert!(!text.contains(MARK), "{what} {json:?}: {text}");
        }
        code = out.status.code().unwrap();
    }
    code
}

#[test]
fn a_field_for_private_keys_is_never_repeated() {
    for value in values() {
        let private = json!({
            "masterPrivateExtendedKey": {"key": value, "chainCode": value},
            "extendedPrivateKey": value,
            "seed": {"mnemonicString": value, "passphrase": value},
            "keyPair": {"privateKey": value},
            "xprv": value,
            "wif": value,
            "passphrase": value,
        });
        for (format, name, keystore) in [
            ("sparrow", "sparrow-singlesig-p2wpkh.json", "/keystores/0"),
            (
                "sparrow",
                "sparrow-signet-2of3-wsh-sortedmulti.json",
                "/keystores/1",
            ),
            (
                "electrum",
                "electrum-standard-bip84-mainnet.json",
                "/keystore",
            ),
        ] {
            let mut file = fixture(name);
            let keystore = file.pointer_mut(keystore).unwrap().as_object_mut().unwrap();
            for (field, v) in private.as_object().unwrap() {
                keystore.insert(field.clone(), v.clone());
            }
            silent(name, format, &file.to_string());
        }
    }
}

#[test]
fn a_private_value_in_the_place_of_a_public_one_is_never_repeated() {
    for value in values() {
        // The script of an unsorted multisig, which a warning shows (W1).
        for script in [
            format!("wsh(multi(2,{value},@1/**,@2/**))"),
            format!("wsh(multi(2,@0/**,@1/**,@2/**)){value}"),
            format!("wsh(multi(2,@0/{value}/**,@1/**,@2/**))"),
            format!("wsh(multi({value},@0/**,@1/**,@2/**))"),
            value.clone(),
        ] {
            let mut file = fixture("sparrow-signet-2of3-wsh-multi.json");
            file["defaultPolicy"]["miniscript"]["script"] = json!(script);
            assert_eq!(silent(&script, "sparrow", &file.to_string()), 2, "{script}");
        }
        for (format, name, place) in [
            (
                "sparrow",
                "sparrow-singlesig-p2wpkh.json",
                "/keystores/0/extendedPublicKey",
            ),
            (
                "electrum",
                "electrum-standard-bip84-mainnet.json",
                "/keystore/xpub",
            ),
            (
                "coldcard",
                "coldcard-singlesig-bip84-mainnet.json",
                "/bip84/xpub",
            ),
        ] {
            let mut file = fixture(name);
            *file.pointer_mut(place).unwrap() = json!(value);
            assert_ne!(silent(place, format, &file.to_string()), 0, "{place}");
        }
        let descriptor = format!("wpkh([5436d724/84'/0'/0']{value}/0/*)");
        for (format, name, place) in [
            (
                "bitcoin-core",
                "core-bip84-mainnet.json",
                "/descriptors/0/desc",
            ),
            ("specter", "specter-singlesig-p2wpkh.json", "/descriptor"),
        ] {
            let mut file = fixture(name);
            *file.pointer_mut(place).unwrap() = json!(descriptor);
            assert_ne!(silent(place, format, &file.to_string()), 0, "{place}");
        }
        assert_ne!(silent("descriptor", "descriptor", &descriptor), 0);
    }
}

/// A WIF glued to a public key without a delimiter, and private keys of other
/// coins, in every free text of every kind of file. Published keys (the key 1).
#[test]
fn a_private_key_in_a_free_text_is_never_repeated() {
    const WIF: &str = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";
    const LITECOIN: &str = "T33ydQRKp4FCW5LCLLUB7deioUMoveiwekdwUwyfRDeGZm76aUjV";
    const XPUB: &str = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";
    let mut shown = Vec::new();
    for (format, name) in [
        ("sparrow", "sparrow-singlesig-p2wpkh.json"),
        ("sparrow", "sparrow-signet-2of3-wsh-multi.json"),
        ("sparrow", "sparrow-signet-2of3-wsh-sortedmulti.json"),
        ("electrum", "electrum-standard-bip84-mainnet.json"),
        ("coldcard", "coldcard-singlesig-bip84-mainnet.json"),
        ("bitcoin-core", "core-bip84-mainnet.json"),
        ("specter", "specter-singlesig-p2wpkh.json"),
    ] {
        let file = fixture(name);
        let mut places = Vec::new();
        texts(&file, String::new(), &mut places);
        for place in places {
            for secret in [WIF, LITECOIN] {
                for text in [secret.to_string(), format!("{XPUB}{secret}")] {
                    let mut file = file.clone();
                    *file.pointer_mut(&place).unwrap() = json!(text);
                    for json in [&[][..], &["--json"]] {
                        let out = Command::cargo_bin("mnemonic")
                            .unwrap()
                            .args(["import-wallet", "--format", format, "--blob", "-"])
                            .args(json)
                            .write_stdin(file.to_string())
                            .output()
                            .unwrap();
                        let all = [out.stdout, out.stderr].concat();
                        if String::from_utf8_lossy(&all).contains(secret) {
                            shown.push(format!("{name} {place} {json:?} {text}"));
                        }
                    }
                }
            }
        }
    }
    assert!(shown.is_empty(), "{} shown: {shown:#?}", shown.len());
}

/// The JSON pointer of every string in `v`.
fn texts(v: &Value, at: String, out: &mut Vec<String>) {
    match v {
        Value::String(_) => out.push(at),
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                texts(v, format!("{at}/{i}"), out);
            }
        }
        Value::Object(fields) => {
            for (name, v) in fields {
                texts(
                    v,
                    format!("{at}/{}", name.replace('~', "~0").replace('/', "~1")),
                    out,
                );
            }
        }
        _ => {}
    }
}
