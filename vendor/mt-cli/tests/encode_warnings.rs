//! The warnings of `encode` for a fee, a size and a time lock.

use assert_cmd::Command;
use bitcoin::hex::DisplayHex;
use bitcoin::{ScriptBuf, Transaction};

mod common;
use common::exit::OK;

const PARENT: &str = "1111111111111111111111111111111111111111111111111111111111111111";

/// A one-input P2WPKH spend by its shape.
fn payment_of(sats: u64) -> Transaction {
    let mut sig = vec![0x30, 68, 2, 32];
    sig.extend([0x11; 32]);
    sig.extend([2, 32]);
    sig.extend([0x22; 32]);
    sig.push(1);
    let mut key = vec![2];
    key.extend([3; 32]);
    Transaction {
        version: bitcoin::transaction::Version::TWO,
        lock_time: bitcoin::absolute::LockTime::ZERO,
        input: vec![bitcoin::TxIn {
            previous_output: bitcoin::OutPoint {
                txid: PARENT.parse().unwrap(),
                vout: 0,
            },
            script_sig: ScriptBuf::new(),
            sequence: bitcoin::Sequence(0xFFFF_FFFD),
            witness: bitcoin::Witness::from_slice(&[sig, key]),
        }],
        output: vec![bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(sats),
            script_pubkey: ScriptBuf::from([&[0x00, 0x14][..], &[9; 20]].concat()),
        }],
    }
}

fn hex(tx: &Transaction) -> String {
    bitcoin::consensus::serialize(tx).to_lower_hex_string()
}

/// `(stdout, stderr, exit code)`, stdin a pipe.
fn run(args: &[&str], stub: Option<&common::Stub>, stdin: &[u8]) -> (String, String, Option<i32>) {
    let mut c = Command::cargo_bin("mt").unwrap();
    c.args(args);
    match stub {
        Some(s) => c.arg("--bitcoin-cli").arg(s.path()),
        None => c.env("PATH", "/nonexistent"),
    };
    let o = c.write_stdin(stdin.to_vec()).output().unwrap();
    (
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
        o.status.code(),
    )
}

fn flat(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

const HIGH: &str = "the fee is HIGH";
const LARGE: &str = "too large to be passed on";
const LOCK: &str = "the time lock does NOT work";

const FIRST: &str = "What no output receives goes to the miner, and nobody can get it back. A \
    fee like this is most often a forgotten change output or a wrong amount; with a small \
    payment it can be right. The figures use the input values in the report; check any \
    marked CLAIMED. If this is not what you want, do not cut the plate: build the \
    transaction again and sign it. Then destroy every copy of this one, for it can still \
    be sent.";

const SECOND: &str = "Bitcoin Core does not send a transaction above 10,000 sat/vB unless it \
    is told to (`Fee exceeds maximum configured by user`). To send it all the same, whoever \
    holds the plate writes its hex to tx.hex, puts a second line with only a 0 under it \
    (the maxfeerate), and runs `bitcoin-cli -stdin sendrawtransaction < tx.hex`.";

/// `encode --offline` of `tx`, with `more` behind it: stderr, after exit 0.
fn encode(tx: &Transaction, more: &[&str]) -> String {
    let args = [&["encode", "--offline"][..], more].concat();
    let (_, err, code) = run(&args, None, hex(tx).as_bytes());
    assert_eq!(code, Some(OK), "{args:?}: {err}");
    err
}

fn says(err: &str, what: &str) {
    assert_eq!(flat(err).matches(&flat(what)).count(), 1, "{what}: {err}");
}

fn silent(err: &str) {
    for what in [HIGH, LARGE, LOCK] {
        assert!(!err.contains(what), "{what}: {err}");
    }
}

#[test]
fn a_fee_above_one_part_in_twenty_is_high() {
    let tx = payment_of(90_000);
    let head = "WARNING: the fee is HIGH: 0.00004737 BTC, 5.0 percent of the coins this \
                transaction spends (43.1 sat/vB over 110 vB).";
    for more in [&[][..], &["--quiet"], &["--qr"]] {
        let args = [&["--input-value", "0:0.00094737"][..], more].concat();
        let err = encode(&tx, &args);
        says(&err, &format!("{head} {FIRST}"));
        assert!(!err.contains("Fee exceeds maximum"), "{err}");
    }
    silent(&encode(&tx, &["--input-value", "0:0.00094736"]));
}

#[test]
fn a_high_fee_and_a_low_fee_never_stand_together() {
    let tx = payment_of(1_000);
    let err = encode(&tx, &["--input-value", "0:0.00002099"]);
    says(
        &err,
        "WARNING: fee rate is 10.0 sat/vB (1099 sat over 110 vB).",
    );
    silent(&err);
    let err = encode(&tx, &["--input-value", "0:0.000021"]);
    says(&err, "the fee is HIGH: 0.00001100 BTC, 52.4 percent");
    assert!(!err.contains("fee rate is"), "{err}");
}

#[test]
fn a_fee_that_core_does_not_send_says_how() {
    let tx = payment_of(100_000_000);
    let err = encode(&tx, &["--input-value", "0:1.01100001"]);
    says(
        &err,
        "the fee is HIGH: 0.01100001 BTC, 1.1 percent of the coins this transaction spends \
         (10000.0 sat/vB over 110 vB).",
    );
    says(&err, SECOND);
    silent(&encode(&tx, &["--input-value", "0:1.011"]));
}

#[test]
fn without_the_value_of_a_coin_there_is_no_fee_warning() {
    silent(&encode(&payment_of(90_000), &[]));
}

/// `payment` with every input's sequence number `sequence` and the `nLockTime` `n`.
fn locked(sequence: u32, n: u32) -> Transaction {
    let mut tx = payment_of(90_000);
    tx.input[0].sequence = bitcoin::Sequence(sequence);
    tx.lock_time = bitcoin::absolute::LockTime::from_consensus(n);
    tx
}

#[test]
fn a_lock_that_no_input_enforces_is_warned_of() {
    for (n, until) in [
        (1_383_520, "block 1383520"),
        (1_893_456_000, "2030-01-01T00:00Z"),
    ] {
        let warning = format!(
            "WARNING: the time lock does NOT work: nLockTime {n} is ignored. Every input has \
             the sequence number 0xffffffff, and then Bitcoin does not look at nLockTime. \
             Whoever holds the plate does not have to wait (or can never send it, where the \
             script of a coin asks for a time lock itself). If the payment is meant to wait \
             until {until}, do not cut the plate: build the transaction again with the \
             sequence number 0xfffffffe in at least one input, and sign it. Then destroy \
             every copy of this one, for it may still be sent at once."
        );
        let tx = locked(0xFFFF_FFFF, n);
        says(&encode(&tx, &[]), &warning);
        says(&encode(&tx, &["--quiet"]), &warning);
    }
    silent(&encode(&locked(0xFFFF_FFFD, 1_383_520), &[]));
    silent(&encode(&locked(0xFFFF_FFFF, 0), &[]));
    let mut two = locked(0xFFFF_FFFF, 1_383_520);
    let mut second = two.input[0].clone();
    second.previous_output.vout = 1;
    second.sequence = bitcoin::Sequence(0xFFFF_FFFE);
    two.input.push(second);
    silent(&encode(&two, &[]));
}

/// `payment` with its output 3,300 times: 102,381 vB.
fn oversized() -> Transaction {
    let mut tx = payment_of(90_000);
    tx.output = vec![tx.output[0].clone(); 3_300];
    tx
}

#[test]
fn a_transaction_above_the_relay_limit_is_warned_of() {
    says(
        &encode(&oversized(), &["--quiet"]),
        "WARNING: this transaction is too large to be passed on: 102,381 vB, and Bitcoin \
         Core's limit is 100,000. A node with Bitcoin Core's rules refuses it (`tx-size`), \
         whatever its fee. Only a miner who takes it directly can put it in a block. Build \
         several smaller transactions, each for a part of the coins, and sign those.",
    );
}

#[test]
fn a_transaction_in_a_block_gets_none_of_these() {
    for (tx, value) in [
        (payment_of(90_000), "0:0.02"),
        (locked(0xFFFF_FFFF, 1_383_520), "0:0.02"),
        (oversized(), "0:5"),
    ] {
        let txid = tx.compute_txid().to_string();
        let stub = common::node_stub("", &[(PARENT, 9), (txid.as_str(), 3)]);
        let (_, err, code) = run(
            &["encode", "--quiet", "--input-value", value],
            Some(&stub),
            hex(&tx).as_bytes(),
        );
        assert_eq!(code, Some(OK), "{err}");
        silent(&err);
        says(&err, "this transaction is already in a block");
    }
}

#[test]
fn an_unsigned_transaction_gets_no_rate() {
    let mut tx = payment_of(90_000);
    tx.input[0].witness = bitcoin::Witness::new();
    let coin = format!(
        r#"{{"value": 0.00100000, "scriptPubKey": {{"hex": "0014{}"}}}}"#,
        "09".repeat(20)
    );
    let stub = common::node_stub(&coin, &[(PARENT, 9)]);
    let (out, err, code) = run(&["inspect"], Some(&stub), hex(&tx).as_bytes());
    assert_eq!(code, Some(OK), "{err}");
    assert!(
        out.lines().any(|l| l == "FEE       0.00010000 BTC"),
        "{out}"
    );
}
