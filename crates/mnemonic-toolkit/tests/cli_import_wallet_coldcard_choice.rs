//! A Coldcard export holds one wallet for each address type. `import-wallet`
//! took one of them (bip86 first) and said nothing of the others, though the
//! manual promises that they are named.
//!
//! Keys: the published test words "abandon ... about", test networks. The first
//! addresses are the published ones of BIP-44, 49, 84 and 86 for those words.

#![allow(missing_docs)]

use assert_cmd::Command;
use bitcoin::bip32::{DerivationPath, Xpriv, Xpub};
use serde_json::{json, Value};
use std::str::FromStr;

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const FIRST: [(&str, &str); 4] = [
    ("bip44", "mkpZhYtJu2r87Js3pDiWJDmPte2NRZ8bJV"),
    ("bip49", "2Mww8dCYPUpKHofjgcXcBCEGmniw9CoaiD2"),
    ("bip84", "tb1q6rz28mcfaxtmd6v789l9rrlrusdprr9pqcpvkl"),
    ("bip86", "tb1p8wpt9v4"), // its beginning
];

fn xpub_at(path: &str) -> String {
    let secp = bitcoin::secp256k1::Secp256k1::new();
    let seed = bip39::Mnemonic::parse(PHRASE).unwrap().to_seed("");
    let master = Xpriv::new_master(bitcoin::NetworkKind::Test, &seed).unwrap();
    let path = DerivationPath::from_str(path).unwrap();
    Xpub::from_priv(&secp, &master.derive_priv(&secp, &path).unwrap()).to_string()
}

/// A Coldcard generic export with the given blocks.
fn export(blocks: &[&str]) -> Value {
    let mut v = json!({
        "chain": "XTN", "xfp": "73C5DA0A", "account": 0, "xpub": xpub_at("m"),
    });
    for block in blocks {
        let path = match *block {
            "bip48_2" => "m/48'/1'/0'/2'".to_string(),
            _ => format!("m/{}'/1'/0'", &block[3..]),
        };
        v[*block] = json!({ "xfp": "73C5DA0A", "deriv": path, "xpub": xpub_at(&path) });
    }
    v
}

fn import(file: &Value, more: &[&str]) -> (String, String, i32) {
    let args = ["import-wallet", "--network", "testnet", "--blob", "-"];
    let a = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .args(more)
        .write_stdin(file.to_string())
        .assert();
    let o = a.get_output();
    (
        String::from_utf8(o.stdout.clone()).unwrap(),
        String::from_utf8(o.stderr.clone()).unwrap(),
        o.status.code().unwrap(),
    )
}

/// Several wallets and no choice: nothing is imported; each wallet is named
/// with its path, its first address and the words that choose it.
#[test]
fn several_wallets_ask_for_the_choice() {
    let file = export(&["bip44", "bip49", "bip84", "bip86", "bip48_2"]);
    for more in [&[][..], &["--json"][..], &["--format", "coldcard"][..]] {
        let (out, err, code) = import(&file, more);
        assert_eq!((out.as_str(), code), ("", 2), "{err}");
        assert!(err.contains("this Coldcard file holds 4 wallets"), "{err}");
        for (block, first) in FIRST {
            let line = err
                .lines()
                .find(|l| l.contains(&format!("--select-descriptor {block}")))
                .unwrap_or_else(|| panic!("{block}: {err}"));
            assert!(
                line.contains(&format!("m/{}'/1'/0'", &block[3..])),
                "{line}"
            );
            assert!(line.contains(first), "{line}");
        }
    }
}

/// The choice is taken, and the others are named as left out.
#[test]
fn the_chosen_wallet_is_taken_and_the_others_are_named() {
    let file = export(&["bip44", "bip49", "bip84", "bip86"]);
    for (block, _) in FIRST {
        let xpub = xpub_at(&format!("m/{}'/1'/0'", &block[3..]));
        let choose = ["--select-descriptor", block];
        let (out, err, code) = import(&file, &[&choose[..], &["--json"]].concat());
        assert_eq!(code, 0, "{err}");
        let v: Value = serde_json::from_str(&out).unwrap();
        let entry = v.get(0).unwrap_or(&v);
        let descriptor = entry["bundle"]["descriptor"].as_str().unwrap();
        assert!(descriptor.contains(&xpub), "{block}: {descriptor}");
        let dropped = entry["coldcard_source_metadata"]["dropped_fields"].to_string();
        assert!(
            err.contains(&format!("coldcard: took the {block} wallet")),
            "{err}"
        );
        for (other, _) in FIRST {
            assert_eq!(dropped.contains(other), other != block, "{dropped}");
        }
        let left_out = err.lines().find(|l| l.contains("left out")).unwrap();
        for (other, _) in FIRST.iter().filter(|(b, _)| *b != block) {
            assert!(left_out.contains(other), "{left_out}");
        }
    }
}

/// One wallet needs no choice; a choice that the file does not hold is refused.
#[test]
fn one_wallet_and_a_missing_choice() {
    let file = export(&["bip84"]);
    let (_, err, code) = import(&file, &[]);
    assert_eq!(code, 0, "{err}");
    let (_, err, code) = import(&file, &["--select-descriptor", "bip84"]);
    assert_eq!(code, 0, "{err}");
    let (out, err, code) = import(&file, &["--select-descriptor", "bip86"]);
    assert_eq!((out.as_str(), code), ("", 2), "{err}");
    assert!(err.contains("holds no bip86 wallet"), "{err}");
    assert!(err.contains("--select-descriptor bip84"), "{err}");
}

/// The new choices are for Coldcard files.
#[test]
fn an_address_type_is_no_choice_for_another_format() {
    let descriptor = json!({
        "wallet_name": "w",
        "descriptors": [{
            "desc": format!("wpkh([73c5da0a/84'/1'/0']{}/0/*)", xpub_at("m/84'/1'/0'")),
            "timestamp": 0, "active": true, "internal": false, "range": [0, 999], "next": 0,
        }],
    });
    let (out, err, code) = import(&descriptor, &["--select-descriptor", "bip84"]);
    assert_eq!((out.as_str(), code), ("", 64), "{err}");
    assert!(err.contains("only a Coldcard file"), "{err}");
}
