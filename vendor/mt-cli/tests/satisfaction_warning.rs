//! mt-repair-verify-satisfaction-check: `repair` and `verify` run `encode`'s
//! satisfaction guard too, as a warning. Exit codes and stdout do not change.

use assert_cmd::Command;
use bitcoin::hex::DisplayHex;

mod common;
use common::exit::{INVALID, NO, OK};
use common::hex_to_bytes;

fn mt() -> Command {
    let mut c = Command::cargo_bin("mt").unwrap();
    c.env("PATH", "/nonexistent");
    c
}

/// A signature by its shape, with the hash type byte `flag`.
fn der(flag: u8) -> Vec<u8> {
    let mut s = vec![0x30, 68, 2, 32];
    s.extend([0x11u8; 32]);
    s.extend([2, 32]);
    s.extend([0x22u8; 32]);
    s.push(flag);
    s
}

/// A one-input transaction with this witness.
fn spend(witness: &[Vec<u8>]) -> Vec<u8> {
    bitcoin::consensus::serialize(&bitcoin::Transaction {
        version: bitcoin::transaction::Version::TWO,
        lock_time: bitcoin::absolute::LockTime::ZERO,
        input: vec![bitcoin::TxIn {
            previous_output: bitcoin::OutPoint {
                txid: "11".repeat(32).parse().unwrap(),
                vout: 0,
            },
            script_sig: bitcoin::ScriptBuf::new(),
            sequence: bitcoin::Sequence(0xFFFF_FFFD),
            witness: bitcoin::Witness::from_slice(witness),
        }],
        output: vec![bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(999_000),
            script_pubkey: bitcoin::ScriptBuf::from(vec![0x6a]),
        }],
    })
}

fn half_signed_bare() -> Vec<u8> {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/bare_multisig_signed_v1.json"
    );
    let doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    let row = doc["vectors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["name"] == "bare_2_of_2_first_signature_only")
        .unwrap()
        .clone();
    hex_to_bytes(row["hex"].as_str().unwrap())
}

fn strings(bytes: &[u8]) -> String {
    let tx: bitcoin::Transaction = bitcoin::consensus::deserialize(bytes).unwrap();
    let mut s = mt_codec::string_layer::pipeline::encode(bytes, &tx.compute_wtxid().to_string())
        .unwrap()
        .join("\n");
    s.push('\n');
    s
}

/// `(stdout, stderr, exit code)`.
fn run(args: &[&str], stdin: &str) -> (String, String, Option<i32>) {
    let out = mt()
        .args(args)
        .write_stdin(stdin.to_string())
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code(),
    )
}

fn flat(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

const NO_SIGNATURE: &str = "WARNING: input 0's satisfaction carries no signature";
const SOME_SIGNATURES: &str = "WARNING: input 0 carries only some of its signatures";
const NO_SIGNATURE_BODY: &str = "Nothing in this input's witness or scriptSig is shaped like a \
     signature. If this path requires a key, finish signing in the wallet. If it requires only a \
     timelock and a hash preimage, no signature binds the outputs and another holder can rewrite \
     them.";
const SIGHASH_NONE: &str = "WARNING: input 0 is signed with sighash 0x02, not SIGHASH_ALL";

fn unsigned() -> Vec<u8> {
    spend(&[vec![0xab; 4], vec![0x51]])
}

fn sighash_none() -> Vec<u8> {
    spend(&[der(0x02), vec![2; 33]])
}

fn signed() -> Vec<u8> {
    spend(&[der(0x01), vec![2; 33]])
}

#[test]
fn mt_verify_warns_of_what_the_satisfaction_guard_finds() {
    for (tx, head) in [
        (unsigned(), NO_SIGNATURE),
        (sighash_none(), SIGHASH_NONE),
        (half_signed_bare(), SOME_SIGNATURES),
    ] {
        let (out, err, rc) = run(&["verify"], &strings(&tx));
        assert_eq!(rc, Some(OK), "{err}");
        assert!(out.is_empty(), "{out}");
        assert!(err.contains("mt verify: OK"), "{err}");
        assert!(err.contains(head), "{head}:\n{err}");
        assert!(!err.contains("REFUSED"), "{err}");
    }
    let (_, err, _) = run(&["verify"], &strings(&unsigned()));
    assert!(flat(&err).contains(NO_SIGNATURE_BODY), "{err}");
}

#[test]
fn mt_repair_warns_of_what_the_satisfaction_guard_finds() {
    for (tx, head) in [
        (unsigned(), NO_SIGNATURE),
        (sighash_none(), SIGHASH_NONE),
        (half_signed_bare(), SOME_SIGNATURES),
    ] {
        let given = strings(&tx);
        let (out, err, rc) = run(&["repair"], &given);
        assert_eq!(rc, Some(OK), "{err}");
        let printed: String = out.split_whitespace().collect();
        let wanted: String = given.split_whitespace().collect();
        assert_eq!(printed, wanted, "stdout is the strings and nothing else");
        assert!(err.contains(head), "{head}:\n{err}");
        assert!(!err.contains("REFUSED"), "{err}");
    }
}

/// A comparison that fails says so as before, and the warning is there too.
#[test]
fn mt_verify_warns_when_the_comparison_fails() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let other = signed().to_lower_hex_string();
    std::fs::write(file.path(), other).unwrap();
    let (out, err, rc) = run(
        &["verify", "--transaction", file.path().to_str().unwrap()],
        &strings(&sighash_none()),
    );
    assert_eq!(rc, Some(NO), "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(err.contains(SIGHASH_NONE), "{err}");
}

/// A transaction with one input for each `(scriptSig, witness)`.
fn spends(inputs: &[(Vec<u8>, Vec<Vec<u8>>)]) -> Vec<u8> {
    let mut tx: bitcoin::Transaction = bitcoin::consensus::deserialize(&signed()).unwrap();
    let like = tx.input[0].clone();
    tx.input = inputs
        .iter()
        .enumerate()
        .map(|(n, (script_sig, witness))| {
            let mut i = like.clone();
            i.previous_output.vout = u32::try_from(n).unwrap();
            i.script_sig = bitcoin::ScriptBuf::from(script_sig.clone());
            i.witness = bitcoin::Witness::from_slice(witness);
            i
        })
        .collect();
    bitcoin::consensus::serialize(&tx)
}

/// `<2> <key> <key> <2> OP_CHECKMULTISIG`.
fn two_of_two() -> Vec<u8> {
    let mut s = vec![0x52];
    for _ in 0..2 {
        s.push(33);
        s.extend([0x02u8; 33]);
    }
    s.extend([0x52, 0xae]);
    s
}

/// Each item as a direct push; an empty one is `OP_0`.
fn pushes(items: &[Vec<u8>]) -> Vec<u8> {
    let mut s = Vec::new();
    for e in items {
        s.push(u8::try_from(e.len()).unwrap());
        s.extend(e);
    }
    s
}

/// One signature of a 2-of-2 behind P2SH.
fn p2sh_half(flag: u8) -> (Vec<u8>, Vec<Vec<u8>>) {
    (pushes(&[vec![], der(flag), two_of_two()]), vec![])
}

/// One signature of a 2-of-2 behind P2WSH.
fn p2wsh_half(flag: u8) -> (Vec<u8>, Vec<Vec<u8>>) {
    (vec![], vec![vec![], der(flag), two_of_two()])
}

fn unsigned_input() -> (Vec<u8>, Vec<Vec<u8>>) {
    (vec![], vec![vec![0xab; 4], vec![0x51]])
}

fn half_signed(n: usize) -> String {
    format!("WARNING: input {n} is half-signed: 1 of 2 required signatures present")
}

fn no_signature(n: usize) -> String {
    format!("WARNING: input {n}'s satisfaction carries no signature")
}

fn sighash(n: usize) -> String {
    format!("WARNING: input {n} is signed with sighash 0x02, not SIGHASH_ALL")
}

/// Every finding once: an unsigned input beside one signed twice with
/// `SIGHASH_NONE`, beside one half-signed with it.
fn many_findings() -> (Vec<u8>, [String; 4]) {
    let tx = spends(&[
        unsigned_input(),
        (vec![], vec![vec![], der(0x02), der(0x02), two_of_two()]),
        p2wsh_half(0x02),
    ]);
    (
        tx,
        [no_signature(0), sighash(1), sighash(2), half_signed(2)],
    )
}

fn check_half_signed(verb: &str) {
    for input in [p2sh_half(0x01), p2wsh_half(0x01)] {
        let tx = spends(&[input]);
        let (out, err, rc) = run(&[verb], &strings(&tx));
        assert_eq!(rc, Some(OK), "{err}");
        assert_eq!(out.is_empty(), verb == "verify", "{out}");
        assert!(err.contains(&half_signed(0)), "{err}");
        assert!(
            flat(&err).contains(
                "Its multisig script needs every one of them, so no node will accept this \
                 transaction."
            ),
            "{err}"
        );
        assert!(!err.contains("REFUSED"), "{err}");
    }
}

fn check_every_finding(verb: &str) {
    let (tx, heads) = many_findings();
    let (_, err, rc) = run(&[verb], &strings(&tx));
    assert_eq!(rc, Some(OK), "{err}");
    for head in &heads {
        assert_eq!(err.matches(head.as_str()).count(), 1, "{head}:\n{err}");
    }
    // The bearer warning of `repair` is not one of them.
    assert_eq!(err.matches("WARNING: input").count(), heads.len(), "{err}");
}

#[test]
fn mt_verify_warns_of_a_half_signed_multisig() {
    check_half_signed("verify");
}

#[test]
fn mt_repair_warns_of_a_half_signed_multisig() {
    check_half_signed("repair");
}

#[test]
fn mt_verify_warns_of_every_finding() {
    check_every_finding("verify");
}

#[test]
fn mt_repair_warns_of_every_finding() {
    check_every_finding("repair");
}

/// `verify --transaction` of the same bytes as the strings.
fn verify_same(tx: &[u8], supplied: &[u8]) -> (String, Option<i32>) {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), supplied).unwrap();
    let (_, err, rc) = run(
        &["verify", "--transaction", file.path().to_str().unwrap()],
        &strings(tx),
    );
    (err, rc)
}

fn hex_of(tx: &[u8]) -> Vec<u8> {
    tx.to_lower_hex_string().into_bytes()
}

/// Beside a refusal only the warning that says what the refusal says is left
/// out: never a sighash finding, nor another input's.
#[test]
fn mt_verify_half_signed_refusal_keeps_the_other_findings() {
    let tx = spends(&[p2sh_half(0x02), p2wsh_half(0x01), unsigned_input()]);
    let (err, rc) = verify_same(&tx, &hex_of(&tx));
    assert_eq!(rc, Some(INVALID), "{err}");
    assert!(
        err.contains("mt verify: REFUSED — §8.1, input 0 is half-signed"),
        "{err}"
    );
    for head in [sighash(0), half_signed(1), no_signature(2)] {
        assert_eq!(err.matches(head.as_str()).count(), 1, "{head}:\n{err}");
    }
    assert!(!err.contains(&half_signed(0)), "said twice:\n{err}");
}

/// The same beside the refusal of a half-signed bare multisig.
#[test]
fn mt_verify_bare_refusal_keeps_the_sighash_finding() {
    let tx = spends(&[(pushes(&[vec![], der(0x02), vec![]]), vec![])]);
    let (err, rc) = verify_same(&tx, &hex_of(&tx));
    assert_eq!(rc, Some(INVALID), "{err}");
    assert!(
        err.contains("mt verify: REFUSED — §8.6, input 0 carries only some of its signatures"),
        "{err}"
    );
    assert_eq!(err.matches(&sighash(0)).count(), 1, "{err}");
    assert!(!err.contains(SOME_SIGNATURES), "said twice:\n{err}");

    // A PSBT says what is spent, so the refusal counts the signatures (§8.1),
    // and the warning that says the input is not signed is still left out.
    let mut bare: bitcoin::Transaction = bitcoin::consensus::deserialize(&tx).unwrap();
    let script_sig = std::mem::take(&mut bare.input[0].script_sig);
    let mut psbt = bitcoin::Psbt::from_unsigned_tx(bare).unwrap();
    psbt.inputs[0].witness_utxo = Some(bitcoin::TxOut {
        value: bitcoin::Amount::from_sat(1_000_000),
        script_pubkey: bitcoin::ScriptBuf::from(two_of_two()),
    });
    psbt.inputs[0].final_script_sig = Some(script_sig);
    let (err, rc) = verify_same(&tx, &psbt.serialize());
    assert_eq!(rc, Some(INVALID), "{err}");
    assert!(
        err.contains("mt verify: REFUSED — §8.1, input 0 is half-signed"),
        "{err}"
    );
    assert_eq!(err.matches(&sighash(0)).count(), 1, "{err}");
    assert!(!err.contains(&no_signature(0)), "said twice:\n{err}");
    assert!(!err.contains(SOME_SIGNATURES), "said twice:\n{err}");
}

/// A multisig script reads as many items as it needs signatures, from the last
/// one, so an empty item among them leaves the input half-signed however many
/// signatures stand before it. Bitcoin Core refuses such a spend.
#[test]
fn mt_multisig_with_an_empty_place_is_not_signed() {
    let items = [vec![], der(0x01), vec![], der(0x01), two_of_two()];
    for input in [(pushes(&items), vec![]), (vec![], items.to_vec())] {
        let tx = spends(&[input]);
        for verb in ["verify", "repair"] {
            let (_, err, rc) = run(&[verb], &strings(&tx));
            assert_eq!(rc, Some(OK), "{err}");
            assert_eq!(err.matches(SOME_SIGNATURES).count(), 1, "{verb}:\n{err}");
        }
        let (out, err, rc) = run(&["encode", "--qr", "--offline"], &tx.to_lower_hex_string());
        assert_eq!(rc, Some(INVALID), "{err}");
        assert!(out.is_empty(), "{out}");
        assert!(
            err.contains("input 0 carries only some of its signatures"),
            "{err}"
        );
    }
}

/// `verify` and `repair` say once for each input that they cannot see how many
/// signatures it needs, beside every other finding.
#[test]
fn mt_verify_repair_say_each_unknown_count_once() {
    let one = || (pushes(&[vec![], der(0x02)]), vec![]);
    let two = (pushes(&[vec![], der(0x01), der(0x01)]), vec![]);
    let tx = spends(&[one(), p2sh_half(0x01), two]);
    for verb in ["verify", "repair"] {
        let (_, err, rc) = run(&[verb], &strings(&tx));
        assert_eq!(rc, Some(OK), "{err}");
        for head in [
            "WARNING: mt cannot see how many signatures input 0 needs.".to_string(),
            "WARNING: mt cannot see how many signatures input 2 needs.".to_string(),
            sighash(0),
            half_signed(1),
        ] {
            assert_eq!(err.matches(&head).count(), 1, "{verb}, {head}:\n{err}");
        }
        assert!(
            flat(&err).contains("Its scriptSig holds 1 signature, and"),
            "{err}"
        );
        assert!(
            flat(&err).contains("Its scriptSig holds 2 signatures, and"),
            "{err}"
        );
    }
}

/// Equal bytes with an unsigned input: `verify` has its own warning of it, and
/// says it once.
#[test]
fn mt_verify_says_an_unsigned_input_once() {
    let tx = unsigned();
    let (err, rc) = verify_same(&tx, &hex_of(&tx));
    assert_eq!(rc, Some(OK), "{err}");
    assert!(err.contains("WARNING: no signature for input 0."), "{err}");
    assert!(!err.contains(&no_signature(0)), "said twice:\n{err}");
}

/// The control: a signed transaction gets no such warning.
#[test]
fn mt_repair_verify_signed_transaction_gets_no_satisfaction_warning() {
    let given = strings(&signed());
    for verb in ["verify", "repair"] {
        let (_, err, rc) = run(&[verb], &given);
        assert_eq!(rc, Some(OK), "{err}");
        assert!(!err.contains("satisfaction"), "{verb}: {err}");
        assert!(!err.contains("sighash"), "{verb}: {err}");
    }
}
