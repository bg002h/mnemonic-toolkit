//! A script from somebody else must not take the machine: each verb answers in time
//! and in little memory, and says what it could not judge.

#![cfg(unix)]

use std::fs::File;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use bitcoin::hashes::Hash;
use bitcoin::hex::DisplayHex;
use bitcoin::{ScriptBuf, Transaction};

mod common;
use common::exit::{INVALID, OK};

const CHECKSIG: u8 = 0xac;
const DROP: u8 = 0x75;

const FAILS: &str = "input 0 is not fully signed, or its signatures do not fit: \
                     its script fails with the 1 signature it holds.";
const TOO_MUCH: &str = "mt cannot judge the script of input 0.";

/// Seconds for one run, by the clock and of the processor, and KiB of address space.
const TIME: Duration = Duration::from_secs(20);
const PROCESSOR: &str = "8";
const MEMORY: &str = "2000000";

fn hex(tx: &Transaction) -> String {
    bitcoin::consensus::serialize(tx).to_lower_hex_string()
}

/// One tapscript spend for each: the items (a signature lies below them) and what
/// follows `<key> OP_CHECKSIG OP_DROP`.
fn spend(inputs: &[(&[Vec<u8>], Vec<u8>)]) -> Transaction {
    let input = |(n, (items, rest)): (usize, &(&[Vec<u8>], Vec<u8>))| {
        let mut script = vec![32];
        script.extend([3; 32]);
        script.extend([CHECKSIG, DROP]);
        script.extend(rest);
        let mut control = vec![0xc0];
        control.extend([5; 32]);
        let mut witness = vec![vec![7; 64]];
        witness.extend(items.iter().cloned());
        witness.extend([script, control]);
        bitcoin::TxIn {
            previous_output: bitcoin::OutPoint {
                txid: "11".repeat(32).parse().unwrap(),
                vout: u32::try_from(n).unwrap(),
            },
            script_sig: ScriptBuf::new(),
            sequence: bitcoin::Sequence(0xFFFF_FFFD),
            witness: bitcoin::Witness::from_slice(&witness),
        }
    };
    let mut payee = vec![0x00, 0x14];
    payee.extend(bitcoin::hashes::hash160::Hash::hash(&[9; 33]).to_byte_array());
    Transaction {
        version: bitcoin::transaction::Version::TWO,
        lock_time: bitcoin::absolute::LockTime::ZERO,
        input: inputs.iter().enumerate().map(input).collect(),
        output: vec![bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(90_000),
            script_pubkey: ScriptBuf::from(payee),
        }],
    }
}

fn psbt(tx: &Transaction) -> Vec<u8> {
    let mut bare = tx.clone();
    for i in &mut bare.input {
        i.witness = bitcoin::Witness::new();
    }
    let mut p = bitcoin::Psbt::from_unsigned_tx(bare).unwrap();
    let mut spent = vec![0x51, 0x20];
    spent.extend([7; 32]);
    for (i, from) in p.inputs.iter_mut().zip(&tx.input) {
        i.final_script_witness = Some(from.witness.clone());
        i.witness_utxo = Some(bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(100_000),
            script_pubkey: ScriptBuf::from(spent.clone()),
        });
    }
    p.serialize()
}

/// Run `mt` with the limits; its exit code and stderr in one line of words.
fn limited(dir: &std::path::Path, args: &[&str], input: &str) -> (Option<i32>, String) {
    let err = dir.join("err");
    let mut child = Command::new("sh")
        .args([
            "-c",
            "ulimit -v \"$1\"; ulimit -t \"$2\"; shift 2; exec \"$@\"",
            "sh",
            MEMORY,
            PROCESSOR,
        ])
        .arg(assert_cmd::cargo::cargo_bin("mt"))
        .args(args)
        .env("PATH", "/usr/bin:/bin")
        .stdin(File::open(dir.join(input)).unwrap())
        .stdout(Stdio::null())
        .stderr(File::create(&err).unwrap())
        .spawn()
        .unwrap();
    let start = Instant::now();
    let code = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status.code();
        }
        if start.elapsed() > TIME {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("{args:?} < {input}: no answer in {TIME:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let text = String::from_utf8_lossy(&std::fs::read(&err).unwrap()).into_owned();
    (code, text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Every verb and every way in answers, and says `wanted` of input 0.
fn every_verb_answers(tx: &Transaction, wanted: &str) {
    let dir = tempfile::tempdir().unwrap();
    let bytes = bitcoin::consensus::serialize(tx);
    let set =
        mt_codec::string_layer::pipeline::encode(&bytes, &tx.compute_wtxid().to_string()).unwrap();
    std::fs::write(dir.path().join("raw"), hex(tx)).unwrap();
    std::fs::write(dir.path().join("psbt"), psbt(tx)).unwrap();
    std::fs::write(dir.path().join("set"), set.join("\n")).unwrap();
    let (raw, psbt) = (dir.path().join("raw"), dir.path().join("psbt"));
    let ways: [(&[&str], &str); 10] = [
        (&["encode", "--offline"], "raw"),
        (&["encode", "--offline"], "psbt"),
        (&["encode", "--qr", "--offline"], "raw"),
        (&["inspect", "--offline"], "raw"),
        (&["inspect", "--offline"], "psbt"),
        (&["inspect", "--offline"], "set"),
        (&["decode", "--offline"], "set"),
        (&["verify"], "set"),
        (&["repair"], "set"),
        (&["verify", "--transaction", raw.to_str().unwrap()], "set"),
    ];
    for (args, input) in ways {
        let (code, err) = limited(dir.path(), args, input);
        // `encode` refuses what the other verbs warn of (§8.6 c), without a full stop.
        let fails = args[0] == "encode" && err.contains("its script fails");
        let ends = if fails { INVALID } else { OK };
        assert_eq!(code, Some(ends), "{args:?} < {input}: {err}");
        let wanted = wanted.trim_end_matches('.');
        assert!(err.contains(wanted), "{args:?} < {input}: {err}");
    }
    let args = ["verify", "--transaction", psbt.to_str().unwrap()];
    let (code, err) = limited(dir.path(), &args, "set");
    assert_eq!(code, Some(OK), "{err}");
    assert!(err.contains(wanted), "{err}");
}

/// An item larger than Bitcoin Core allows, copied by each `OP_DUP`.
#[test]
fn a_large_item_copied_many_times_takes_no_memory() {
    let items = [vec![1; 100_000], vec![]];
    every_verb_answers(&spend(&[(&items, vec![0x76; 200_000])]), FAILS);
}

#[test]
fn a_large_item_copied_by_ifdup_takes_no_memory() {
    let items = [vec![1; 100_000], vec![]];
    every_verb_answers(&spend(&[(&items, vec![0x73; 200_000])]), FAILS);
}

/// Each `OP_IF` stands within the ones before it.
#[test]
fn many_open_branches_take_no_time() {
    let rest = [0x51, 0x63].repeat(150_000);
    every_verb_answers(&spend(&[(&[vec![]], rest)]), FAILS);
}

/// Hashes of a large item, more of them than `mt` runs.
#[test]
fn a_long_walk_takes_no_time() {
    let rest = [0x76, 0xa8, DROP].repeat(130_000);
    every_verb_answers(&spend(&[(&[vec![1; 520], vec![]], rest)]), TOO_MUCH);
}

/// The limit is on the whole transaction.
#[test]
fn many_inputs_with_long_walks_take_no_time() {
    let items = [vec![1; 520], vec![]];
    let rest = [0x76, 0xa8, DROP].repeat(3_200);
    let inputs: Vec<(&[Vec<u8>], Vec<u8>)> = (0..40).map(|_| (&items[..], rest.clone())).collect();
    let wanted = "mt cannot judge the script of input 39.";
    every_verb_answers(&spend(&inputs), wanted);
}

/// `TAPROOT_CONTROL_MAX_NODE_COUNT`: a leaf may lie 128 deep and no deeper.
#[test]
fn a_leaf_deeper_than_128_is_not_signed() {
    for (depth, unsigned) in [(0, false), (128, false), (129, true)] {
        let mut tx = spend(&[(&[], vec![0x51])]);
        let mut items = tx.input[0].witness.to_vec();
        items.last_mut().unwrap().extend(vec![5; 32 * depth]);
        tx.input[0].witness = bitcoin::Witness::from_slice(&items);
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("psbt"), psbt(&tx)).unwrap();
        let (code, err) = limited(dir.path(), &["inspect", "--offline"], "psbt");
        assert_eq!(code, Some(OK), "{err}");
        assert_eq!(
            err.contains("input 0's satisfaction carries no signature"),
            unsigned,
            "{depth}: {err}"
        );
        assert!(!err.contains("its script fails"), "{depth}: {err}");
    }
}

/// One warning for each of many inputs.
#[test]
fn many_inputs_without_a_signature_take_no_time() {
    let mut tx = spend(&[(&[], vec![])]);
    let first = tx.input[0].clone();
    tx.input = (0..80_000)
        .map(|n| {
            let mut i = first.clone();
            i.previous_output.vout = n;
            if n > 0 {
                i.witness = bitcoin::Witness::new();
            }
            i
        })
        .collect();
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("raw"), hex(&tx)).unwrap();
    let (code, err) = limited(dir.path(), &["inspect", "--offline"], "raw");
    assert_eq!(code, Some(OK));
    assert!(err.contains("input 79999's satisfaction carries no signature"));
}
