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
        .args((verb == "encode").then_some("--offline"))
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

#[test]
fn one_leaf_bip360_with_known_signature_is_warned() {
    for signature in [sig(64, 0x07), sig(65, 0x01)] {
        let w = [signature, leaf(), control_block(0xc1, 0)];
        for (code, out, err) in [
            encode(&spks()[1], &w),
            run(
                "encode",
                consensus::encode::serialize_hex(&tx(&spks()[1], &w)).as_bytes(),
            ),
        ] {
            assert_eq!(code, Some(OK), "{err}");
            assert!(out.starts_with("mt1"));
            assert!(err.contains("signature recognition is uncertain"), "{err}");
        }
        assert_refused(&spks()[0], &w);
    }
}

#[test]
fn new_leaf_version_reports_uncertain_signature_context() {
    for spk in &spks()[..2] {
        let (code, _, err) = encode(spk, &[sig(64, 0x07), leaf(), control_block(0xc3, 1)]);
        assert_eq!(code, Some(OK), "{err}");
        assert!(err.contains("signature recognition is uncertain"), "{err}");
    }
}

/// For each signature size, encode both the lone and mixed witnesses as
/// strings another program could cut, independent of the writer verdict.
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
            let strings = mt_codec::encode(&bytes, &t.compute_wtxid().to_string()).unwrap();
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

/// `decode` and `inspect` warn of a set's signatures where `verify` does, in the
/// same words, and of no other.
#[test]
fn decode_and_inspect_warn_of_signatures_as_verify_does() {
    let heads = |err: &str| -> Vec<String> {
        err.lines()
            .filter(|l| l.starts_with("WARNING: input "))
            .map(str::to_string)
            .collect()
    };
    let mut warned = 0;
    for (_, strings) in foreign_sets() {
        let (_, _, verify) = run("verify", strings.as_bytes());
        warned += heads(&verify).len();
        for verb in ["decode", "inspect"] {
            let (code, _, err) = run(verb, strings.as_bytes());
            assert_eq!(code, Some(OK), "{verb}: {err}");
            assert_eq!(heads(&err), heads(&verify), "{verb}: {err}");
        }
    }
    assert!(warned > 0);
}

/// `verify` runs `encode`'s satisfaction guard, as a warning
/// (mt-repair-verify-satisfaction-check): it warns of a set whose raw hex
/// `encode` refuses there, in the same words, and of no other but those that `encode`
/// warns of.
#[test]
fn verify_warns_where_encode_of_the_raw_hex_refuses_the_signatures() {
    let mut warned = 0;
    for (hex, strings) in foreign_sets() {
        let (_, _, refusal) = run("encode", hex.as_bytes());
        let found = refusal
            .lines()
            .find_map(|l| l.split_once("§8.6, ").map(|(_, what)| what.to_string()));
        let (code, _, err) = run("verify", strings.as_bytes());
        assert_eq!(code, Some(OK), "{err}");
        match found {
            Some(what) => {
                warned += 1;
                assert!(err.contains(&format!("WARNING: {what}")), "{what}:\n{err}");
            }
            // "NOT CHECKED: the signatures" stands on every set with a witness.
            None => {
                let heads = |text: &str| -> Vec<String> {
                    text.lines()
                        .filter(|l| l.contains("WARNING: input ") && l.contains("signature"))
                        .map(str::to_string)
                        .collect()
                };
                assert_eq!(heads(&err), heads(&refusal), "{err}");
            }
        }
    }
    assert!(warned > 0);
}

/// A raw P2WSH spend whose witnessScript is 1 + 32m bytes long (2-of-15 is
/// 513) is not a script path of an unknown leaf version: its DER signatures
/// count, and a 64-byte preimage in an unsigned one does not.
#[test]
fn raw_wsh_script_of_control_block_length_is_read_as_v0() {
    let mut multi = vec![0x52u8];
    for i in 1..=15u8 {
        multi.extend([33, 2]);
        multi.extend([i; 32]);
    }
    multi.extend([0x5f, 0xae]);
    assert_eq!(multi.len(), 513);
    let mut der = vec![0x30u8, 68, 2, 32];
    der.extend([7u8; 32]);
    der.extend([2, 32]);
    der.extend([8u8; 32]);
    der.push(1);
    // <pk> CHECKSIGVERIFY SHA256 <h> EQUAL, then NOPs to 97 bytes.
    let mut hash = vec![33u8, 2];
    hash.extend([1u8; 32]);
    hash.extend([0xad, 0xa8, 32]);
    hash.extend([3u8; 32]);
    hash.push(0x87);
    hash.resize(97, 0x61);
    let raw = |w: &[Vec<u8>]| {
        run(
            "encode",
            consensus::encode::serialize_hex(&tx(&spks()[0], w)).as_bytes(),
        )
    };
    // The second does not hold the preimage of <h>, so its script fails (§8.6 c).
    for (w, ends) in [
        (vec![vec![], der.clone(), der.clone(), multi], OK),
        (vec![vec![9u8; 32], der, hash.clone()], INVALID),
    ] {
        let (code, _, err) = raw(&w);
        assert_eq!(code, Some(ends), "{err}");
        assert!(!err.contains("signature recognition is uncertain"), "{err}");
    }
    let (code, out, err) = raw(&[vec![9u8; 64], vec![], hash]);
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(err.contains(NO_SIGNATURE), "{err}");
    assert!(out.is_empty());
}

/// BIP-360 has no key path: one 64-byte element cannot spend a v2 output.
#[test]
fn one_element_bip360_witness_is_refused() {
    assert_refused(&spks()[1], &[sig(64, 0x07)]);
    assert_accepted(&spks()[0], &[sig(64, 0x07)]);
}
