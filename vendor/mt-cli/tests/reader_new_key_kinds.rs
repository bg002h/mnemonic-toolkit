//! What `mt` does with a transaction signed with a kind of key it does not
//! know, or spending an output of a witness version it does not know.
//! `bughunt.rs` holds the row for a lone signature of 63 to 4,096 bytes under
//! a control block; these are the rest.
//!
//! Names ending `_wanted` pin behaviour to keep. Names ending `_today` pin
//! behaviour that is a finding: a fix is meant to turn them red.

use assert_cmd::Command;
use bitcoin::{
    Amount, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut, Witness, absolute, consensus,
    transaction,
};
use std::io::Write;

mod common;
use common::exit::{INVALID, OK};

/// New kinds: P-521 (131, 132), SHRINCS stateful (324, 548, 4,615, 4,619),
/// SHRINCS stateless (5,777) and that joined with a 64-byte one (5,841).
const SIZES: [usize; 8] = [131, 132, 324, 548, 4_615, 4_619, 5_777, 5_841];

const NO_SIGNATURE: &str = "mt encode: REFUSED — §8.6, input 0's satisfaction carries no signature";

/// Witness versions 1 (taproot), 2 (BIP-360 `bc1z`), 3 and 16.
fn spks() -> [ScriptBuf; 4] {
    [0x51u8, 0x52, 0x53, 0x60].map(|op| {
        let mut b = vec![op, 0x20];
        b.extend([0x44u8; 32]);
        ScriptBuf::from(b)
    })
}

/// `<32 bytes> OP_CHECKSIG`.
fn leaf() -> Vec<u8> {
    let mut l = vec![0x20u8];
    l.extend([0x66u8; 32]);
    l.push(0xac);
    l
}

/// A control block: its first byte, then `hashes` 32-byte hashes. BIP-341 has
/// an internal key and then the path (1 + 32 + 32m); BIP-360 has the path only
/// (1 + 32m), so a one-leaf BIP-360 control block is one byte.
fn control_block(first: u8, hashes: usize) -> Vec<u8> {
    let mut c = vec![first];
    c.extend(vec![0x55u8; 32 * hashes]);
    c
}

fn sig(size: usize, last: u8) -> Vec<u8> {
    let mut s = vec![0x07u8; size];
    s[size - 1] = last;
    s
}

fn tx(spk: &ScriptBuf, witness: &[Vec<u8>]) -> Transaction {
    Transaction {
        version: transaction::Version::TWO,
        lock_time: absolute::LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint {
                txid: "11".repeat(32).parse().unwrap(),
                vout: 0,
            },
            script_sig: ScriptBuf::new(),
            sequence: Sequence(0xFFFF_FFFD),
            witness: Witness::from_slice(witness),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(999_000),
            script_pubkey: spk.clone(),
        }],
    }
}

fn run(verb: &str, content: &[u8]) -> (Option<i32>, String, String) {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(content).unwrap();
    f.flush().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(f.path(), std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    let o = Command::cargo_bin("mt")
        .unwrap()
        .env("PATH", "/nonexistent")
        .arg(verb)
        .arg("--in")
        .arg(f.path())
        .output()
        .unwrap();
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

/// `mt encode` of the finalized PSBT that spends into `spk` with `witness`.
fn encode(spk: &ScriptBuf, witness: &[Vec<u8>]) -> (Option<i32>, String, String) {
    let mut unsigned = tx(spk, &[]);
    unsigned.input[0].witness = Witness::new();
    let mut psbt = bitcoin::Psbt::from_unsigned_tx(unsigned).unwrap();
    psbt.inputs[0].witness_utxo = Some(TxOut {
        value: Amount::from_sat(1_000_000),
        script_pubkey: spk.clone(),
    });
    psbt.inputs[0].final_script_witness = Some(Witness::from_slice(witness));
    run("encode", &psbt.serialize())
}

fn assert_refused(spk: &ScriptBuf, witness: &[Vec<u8>]) {
    let (code, out, err) = encode(spk, witness);
    let shape: Vec<usize> = witness.iter().map(Vec::len).collect();
    assert_eq!(code, Some(INVALID), "{shape:?} {spk:?}: {err}");
    assert_eq!(err.lines().next(), Some(NO_SIGNATURE), "{shape:?} {spk:?}");
    assert!(out.is_empty(), "{shape:?}");
}

fn assert_accepted(spk: &ScriptBuf, witness: &[Vec<u8>]) {
    let (code, out, err) = encode(spk, witness);
    let shape: Vec<usize> = witness.iter().map(Vec::len).collect();
    assert_eq!(code, Some(OK), "{shape:?} {spk:?}: {err}");
    assert!(out.starts_with("mt1"), "{shape:?}: {out}");
}

#[test]
fn lone_new_signature_without_a_control_block_is_refused_wanted() {
    for spk in spks() {
        for size in SIZES {
            assert_refused(&spk, &[sig(size, 0x01)]);
            assert_refused(&spk, &[sig(size, 0x01), leaf()]);
        }
    }
}

/// `bughunt.rs` covers 132, 324 and 548 bytes on witness version 2.
#[test]
fn lone_new_signature_under_a_control_block_is_refused_wanted() {
    for (version, spk) in [1, 2, 3, 16].into_iter().zip(spks()) {
        for size in SIZES {
            if version == 2 && [132, 324, 548].contains(&size) {
                continue;
            }
            for hashes in [0, 1, 2] {
                assert_refused(
                    &spk,
                    &[sig(size, 0x01), leaf(), control_block(0xc1, hashes)],
                );
            }
        }
    }
}

/// One 64- or 65-byte element satisfies the check; the new signature beside it
/// is not looked at. A script that needs both is not told apart from one that
/// needs either.
#[test]
fn new_signature_beside_one_known_signature_is_accepted_today() {
    let spk = &spks()[1];
    for size in SIZES {
        for known in [sig(64, 0x07), sig(65, 0x01)] {
            assert_accepted(
                spk,
                &[sig(size, 0x01), known, leaf(), control_block(0xc1, 1)],
            );
        }
    }
}

/// The new signature ends 0x02, the `SIGHASH_NONE` byte of the known kinds.
/// Only the known signature's sighash is checked.
#[test]
fn new_signature_sighash_byte_is_not_checked_today() {
    let spk = &spks()[1];
    for size in SIZES {
        let w = [
            sig(size, 0x02),
            sig(64, 0x07),
            leaf(),
            control_block(0xc1, 1),
        ];
        assert_accepted(spk, &w);
    }
}

#[test]
fn known_signature_with_a_path_in_its_control_block_is_accepted_on_any_witness_version_wanted() {
    for spk in spks() {
        for hashes in [1, 2] {
            assert_accepted(&spk, &[sig(64, 0x07), leaf(), control_block(0xc1, hashes)]);
        }
    }
}

/// BIP-360: a one-leaf tree's control block is the single byte `0xc1`. `mt`
/// does not take that for a script path, reads the witness as segwit v0, and
/// says there is no signature.
#[test]
fn known_signature_in_a_one_leaf_bip360_spend_is_refused_as_unsigned_today() {
    assert_refused(&spks()[1], &[sig(64, 0x07), leaf(), control_block(0xc1, 0)]);
    assert_refused(&spks()[1], &[sig(65, 0x01), leaf(), control_block(0xc1, 0)]);
}

/// Only leaf version `0xc0` is taken for a script path.
#[test]
fn known_signature_under_a_new_leaf_version_is_refused_as_unsigned_today() {
    for spk in &spks()[..2] {
        assert_refused(spk, &[sig(64, 0x07), leaf(), control_block(0xc3, 1)]);
    }
}

/// Transactions `mt encode` would refuse, and one it accepts, as the strings
/// another program could cut.
fn foreign_sets() -> Vec<(String, String)> {
    let spk = &spks()[1];
    let mut sets = Vec::new();
    for size in SIZES {
        let lone = vec![sig(size, 0x02), leaf(), control_block(0xc1, 1)];
        let mut mixed = lone.clone();
        mixed.insert(1, sig(64, 0x07));
        for w in [lone, mixed] {
            let t = tx(spk, &w);
            let bytes = consensus::serialize(&t);
            let strings = mt_codec::encode(&bytes, &t.compute_txid().to_string()).unwrap();
            sets.push((
                consensus::encode::serialize_hex(&t),
                strings.join("\n") + "\n",
            ));
        }
    }
    sets
}

#[test]
fn decode_returns_a_new_kind_transaction_byte_for_byte_wanted() {
    for (hex, strings) in foreign_sets() {
        let (code, out, err) = run("decode", strings.as_bytes());
        assert_eq!(code, Some(OK), "{err}");
        assert_eq!(out, format!("{hex}\n"));
    }
}

#[test]
fn decode_inspect_and_verify_say_nothing_about_signatures_today() {
    for (_, strings) in foreign_sets() {
        for verb in ["decode", "inspect", "verify"] {
            let (code, out, err) = run(verb, strings.as_bytes());
            assert_eq!(code, Some(OK), "{verb}: {err}");
            let all = format!("{out}{err}").to_lowercase();
            assert!(!all.contains("signature"), "{verb}: {all}");
        }
    }
}
