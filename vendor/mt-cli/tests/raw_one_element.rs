//! Raw hex names no spent output. Bitcoin Core's `signrawtransactionwithwallet`
//! leaves the 64-byte witnessScript alone in the witness when it cannot satisfy
//! `wsh(and_v(and_v(v:pk(K),v:hash160(H)),older(10)))`; mt took it as signed.
mod common;

use assert_cmd::Command;
use bitcoin::{ScriptBuf, Transaction, consensus::encode};
use std::io::Write;

const CORE_UNSIGNED: &str = "02000000000101fcd23711277f79867b3d9c61e78e0b29f2fd1efc33671225c55b485bcfc3e28e01000000000a00000001f0b9f50500000000160014e9945df56610418a4ffdd5168fde703f46d4d7d30140210279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798ad82012088a9144444444444444444444444444444444444444444885ab200000000";

fn encode_raw(hex: &str) -> std::process::Output {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(hex.as_bytes()).unwrap();
    Command::cargo_bin("mt")
        .unwrap()
        .args(["encode", "--quiet", "--offline", "--in"])
        .arg(f.path())
        .output()
        .unwrap()
}

#[test]
fn raw_hex_whose_signature_rests_on_length_alone_is_warned_about() {
    let o = encode_raw(CORE_UNSIGNED);
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("input 0 may NOT be signed"), "{e}");
}

#[test]
fn raw_hex_nested_segwit_with_the_script_alone_is_refused() {
    let mut tx: Transaction = encode::deserialize_hex(CORE_UNSIGNED).unwrap();
    let script = ScriptBuf::from_bytes(tx.input[0].witness.nth(0).unwrap().to_vec());
    let redeem = script.to_p2wsh();
    let mut sig = vec![0x22];
    sig.extend_from_slice(redeem.as_bytes());
    tx.input[0].script_sig = ScriptBuf::from_bytes(sig);
    let o = encode_raw(&encode::serialize_hex(&tx));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(!o.status.success(), "{e}");
    assert!(e.contains("carries no signature"), "{e}");
}

/// Ask a stand-in node that names `spent` as the script of the coin.
fn encode_raw_with_node(hex: &str, spent: &ScriptBuf) -> std::process::Output {
    let stub = common::node_stub(
        &format!(
            r#"{{"value": 1.00000000, "scriptPubKey": {{"hex": "{}"}}}}"#,
            spent.to_hex_string()
        ),
        &[],
    );
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(hex.as_bytes()).unwrap();
    Command::cargo_bin("mt")
        .unwrap()
        .args(["encode", "--quiet", "--bitcoin-cli"])
        .arg(stub.path())
        .arg("--in")
        .arg(f.path())
        .output()
        .unwrap()
}

#[test]
fn raw_hex_with_the_node_naming_a_v0_output_is_refused() {
    let tx: Transaction = encode::deserialize_hex(CORE_UNSIGNED).unwrap();
    let script = ScriptBuf::from_bytes(tx.input[0].witness.nth(0).unwrap().to_vec());
    let o = encode_raw_with_node(CORE_UNSIGNED, &script.to_p2wsh());
    let e = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(2), "{e}");
    assert!(
        e.contains("input 0's satisfaction carries no signature"),
        "{e}"
    );
    assert!(!e.contains("may NOT be signed"), "{e}");

    // The refusal comes from the script named: a taproot output is accepted.
    let v1 = ScriptBuf::from_hex(&format!("5120{}", "11".repeat(32))).unwrap();
    let o = encode_raw_with_node(CORE_UNSIGNED, &v1);
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(o.status.success(), "{e}");
    assert!(!e.contains("may NOT be signed"), "{e}");
}
