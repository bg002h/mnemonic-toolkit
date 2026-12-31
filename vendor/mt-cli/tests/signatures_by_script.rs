//! What the verbs say of an input's signatures where its script shows how many it
//! needs, where it needs none, and where only a PSBT's word says what it spends.
//! Every verb says the same.

use assert_cmd::Command;
use bitcoin::hashes::{Hash, sha256};
use bitcoin::hex::DisplayHex;
use bitcoin::{ScriptBuf, Transaction};

mod common;
use common::exit::{INVALID, NO, OK};

/// A signature by its shape, `r` and `s` of `size` bytes, with SIGHASH_ALL.
fn der_of(size: u8) -> Vec<u8> {
    let mut s = vec![0x30, 2 * size + 4, 2, size];
    s.extend(vec![0x11; usize::from(size)]);
    s.extend([2, size]);
    s.extend(vec![0x22; usize::from(size)]);
    s.push(1);
    s
}

fn der() -> Vec<u8> {
    der_of(32)
}

fn schnorr() -> Vec<u8> {
    vec![0x07; 64]
}

fn push(b: &[u8]) -> Vec<u8> {
    let mut v = vec![u8::try_from(b.len()).unwrap()];
    v.extend(b);
    v
}

/// `<key> <op>` for each: keys of 32 bytes (tapscript) or 33.
fn checks(tapscript: bool, ops: &[u8]) -> Vec<u8> {
    let mut s = Vec::new();
    for (n, op) in ops.iter().enumerate() {
        let mut key = vec![u8::try_from(n + 3).unwrap(); 32];
        if !tapscript {
            key.insert(0, 2);
        }
        s.extend(push(&key));
        s.push(*op);
    }
    s
}

const CHECKSIG: u8 = 0xac;
const CHECKSIGVERIFY: u8 = 0xad;
const CHECKSIGADD: u8 = 0xba;

fn control() -> Vec<u8> {
    let mut c = vec![0xc0];
    c.extend([5u8; 32]);
    c
}

/// `multi_a(2, A, B, C)`.
fn multi_a() -> Vec<u8> {
    let mut s = checks(true, &[CHECKSIG, CHECKSIGADD, CHECKSIGADD]);
    s.extend([0x52, 0x9c]);
    s
}

fn spend(inputs: &[(Vec<u8>, Vec<Vec<u8>>)]) -> Transaction {
    Transaction {
        version: bitcoin::transaction::Version::TWO,
        lock_time: bitcoin::absolute::LockTime::ZERO,
        input: inputs
            .iter()
            .enumerate()
            .map(|(n, (script_sig, witness))| bitcoin::TxIn {
                previous_output: bitcoin::OutPoint {
                    txid: "11".repeat(32).parse().unwrap(),
                    vout: u32::try_from(n).unwrap(),
                },
                script_sig: ScriptBuf::from(script_sig.clone()),
                sequence: bitcoin::Sequence(0xFFFF_FFFD),
                witness: bitcoin::Witness::from_slice(witness),
            })
            .collect(),
        output: vec![bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(90_000),
            script_pubkey: p2wpkh(&[9; 33]),
        }],
    }
}

fn witness(items: &[Vec<u8>]) -> Transaction {
    spend(&[(vec![], items.to_vec())])
}

fn p2wpkh(key: &[u8]) -> ScriptBuf {
    let mut s = vec![0x00, 0x14];
    s.extend(bitcoin::hashes::hash160::Hash::hash(key).to_byte_array());
    ScriptBuf::from(s)
}

fn p2wsh(script: &[u8]) -> ScriptBuf {
    let mut s = vec![0x00, 0x20];
    s.extend(sha256::Hash::hash(script).to_byte_array());
    ScriptBuf::from(s)
}

fn p2tr() -> ScriptBuf {
    let mut s = vec![0x51, 0x20];
    s.extend([7; 32]);
    ScriptBuf::from(s)
}

fn anchor() -> ScriptBuf {
    ScriptBuf::from(vec![0x51, 0x02, 0x4e, 0x73])
}

fn hex(tx: &Transaction) -> String {
    bitcoin::consensus::serialize(tx).to_lower_hex_string()
}

fn strings(tx: &Transaction) -> String {
    let bytes = bitcoin::consensus::serialize(tx);
    mt_codec::string_layer::pipeline::encode(&bytes, &tx.compute_wtxid().to_string())
        .unwrap()
        .join("\n")
}

/// `tx` as a PSBT whose `witness_utxo` names `spent` for each input.
fn psbt(tx: &Transaction, spent: &[ScriptBuf]) -> Vec<u8> {
    let mut bare = tx.clone();
    for i in &mut bare.input {
        i.script_sig = ScriptBuf::new();
        i.witness = bitcoin::Witness::new();
    }
    let mut p = bitcoin::Psbt::from_unsigned_tx(bare).unwrap();
    for (n, i) in p.inputs.iter_mut().enumerate() {
        let from = &tx.input[n];
        i.final_script_sig = (!from.script_sig.is_empty()).then(|| from.script_sig.clone());
        i.final_script_witness = (!from.witness.is_empty()).then(|| from.witness.clone());
        i.witness_utxo = Some(bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(100_000),
            script_pubkey: spent[n].clone(),
        });
    }
    p.serialize()
}

/// A node that holds a coin of 0.001 BTC with this script for every input.
fn node(spent: &ScriptBuf) -> common::Stub {
    common::node_stub(
        &format!(
            r#"{{"value": 0.00100000, "scriptPubKey": {{"hex": "{}"}}}}"#,
            spent.as_bytes().to_lower_hex_string()
        ),
        &[],
    )
}

/// The same node, with this answer about the signatures.
fn node_that_says(spent: &ScriptBuf, answer: &str) -> common::Stub {
    let stub = node(spent);
    let text = std::fs::read_to_string(stub.path()).unwrap();
    let line = text
        .lines()
        .find(|l| l.contains("signrawtransactionwithkey"))
        .unwrap();
    let says = format!("signrawtransactionwithkey) echo '{answer}' ;;");
    std::fs::write(stub.path(), text.replace(line, &says)).unwrap();
    stub
}

struct Run {
    out: String,
    err: String,
    code: Option<i32>,
}

fn run(args: &[&str], stub: Option<&common::Stub>, stdin: &[u8]) -> Run {
    let mut c = Command::cargo_bin("mt").unwrap();
    c.args(args);
    match stub {
        Some(s) => c.arg("--bitcoin-cli").arg(s.path()),
        None => c.env("PATH", "/nonexistent"),
    };
    let o = c.write_stdin(stdin.to_vec()).output().unwrap();
    Run {
        out: String::from_utf8_lossy(&o.stdout).into_owned(),
        err: String::from_utf8_lossy(&o.stderr).into_owned(),
        code: o.status.code(),
    }
}

fn flat(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `tx` through every verb without a node: the way in, and all that is printed.
fn every_verb(tx: &Transaction) -> Vec<(&'static str, Run)> {
    let (raw, set) = (hex(tx), strings(tx));
    vec![
        (
            "encode",
            run(&["encode", "--offline"], None, raw.as_bytes()),
        ),
        ("verify", run(&["verify"], None, set.as_bytes())),
        ("decode", run(&["decode"], None, set.as_bytes())),
        (
            "decode --quiet",
            run(&["decode", "--quiet"], None, set.as_bytes()),
        ),
        (
            "decode --json",
            run(&["decode", "--json"], None, set.as_bytes()),
        ),
        ("inspect raw", run(&["inspect"], None, raw.as_bytes())),
        ("inspect strings", run(&["inspect"], None, set.as_bytes())),
        (
            "inspect --json",
            run(&["inspect", "--json"], None, set.as_bytes()),
        ),
        ("repair", run(&["repair"], None, set.as_bytes())),
    ]
}

const HALF: &str = "input 0 is not fully signed, or its signatures do not fit: \
                    its script fails with the ";

/// `<n> <lock opcode> OP_DROP <key> OP_CHECKSIG`, signed, in P2WSH and in a tapscript.
fn locked(n: &[u8], op: u8, change: impl Fn(&mut Transaction)) -> [Transaction; 2] {
    let script = |tap: bool| {
        let mut s = push(n);
        s.extend([op, 0x75]);
        s.extend(checks(tap, &[CHECKSIG]));
        s
    };
    [
        vec![der(), script(false)],
        vec![schnorr(), script(true), control()],
    ]
    .map(|items| {
        let mut tx = witness(&items);
        change(&mut tx);
        tx
    })
}

/// A lock that has not passed is fine; one that the transaction itself falls short of
/// never passes. The rule was compared with Bitcoin Core 32.1 over 465 pairs.
#[test]
fn a_lock_that_can_never_pass_is_refused_or_warned_of() {
    const CLTV: u8 = 0xb1;
    const CSV: u8 = 0xb2;
    const LATER: &str = "input 0: its script asks for a later lock than this transaction has";
    let set = |lock: u32, sequence: u32, version: i32| {
        move |tx: &mut Transaction| {
            tx.lock_time = bitcoin::absolute::LockTime::from_consensus(lock);
            tx.input[0].sequence = bitcoin::Sequence(sequence);
            tx.version = bitcoin::transaction::Version(version);
        }
    };
    let far = [0x00, 0x00, 0xe0, 0x07]; // 132,120,576: a height that is far away
    for (name, txs, met) in [
        (
            "height, equal",
            locked(&far, CLTV, set(132_120_576, 0, 2)),
            true,
        ),
        (
            "height, later",
            locked(&far, CLTV, set(132_120_577, 0, 2)),
            true,
        ),
        (
            "height, earlier",
            locked(&far, CLTV, set(132_120_575, 0, 2)),
            false,
        ),
        (
            "a time for a height",
            locked(&far, CLTV, set(1_900_000_000, 0, 2)),
            false,
        ),
        (
            "lock switched off",
            locked(&far, CLTV, set(132_120_576, u32::MAX, 2)),
            false,
        ),
        ("blocks, equal", locked(&[0x20], CSV, set(0, 0x20, 2)), true),
        (
            "blocks, fewer",
            locked(&[0x20], CSV, set(0, 0x1f, 2)),
            false,
        ),
        (
            "blocks, version 1",
            locked(&[0x20], CSV, set(0, 0x20, 1)),
            false,
        ),
        (
            "seconds for blocks",
            locked(&[0x20], CSV, set(0, 0x40_0020, 2)),
            false,
        ),
    ] {
        for tx in &txs {
            for (verb, r) in every_verb(tx) {
                let all = flat(&format!("{}{}", r.out, r.err));
                assert_eq!(all.contains(LATER), !met, "{name}, {verb}: {all}");
                let refused = !met && verb == "encode";
                let code = if refused { Some(INVALID) } else { Some(OK) };
                assert_eq!(r.code, code, "{name}, {verb}: {all}");
                assert_eq!(
                    r.out.is_empty(),
                    refused || verb == "verify",
                    "{name}, {verb}"
                );
            }
        }
    }
}

/// Bitcoin Core only says no. What `mt` sees is said before that.
#[test]
fn encode_names_the_lock_that_core_refuses() {
    let far = [0x00, 0x00, 0xe0, 0x07];
    let [tx, _] = locked(&far, 0xb1, |_| ());
    let coin = tx.input[0].previous_output;
    let no = format!(
        r#"{{"hex": "{}", "complete": false, "errors": [{{"txid": "{}", "vout": {}}}]}}"#,
        hex(&tx),
        coin.txid,
        coin.vout
    );
    let script = p2wsh(&tx.input[0].witness[1]);
    let r = run(
        &["encode"],
        Some(&node_that_says(&script, &no)),
        hex(&tx).as_bytes(),
    );
    let all = flat(&r.err);
    assert_eq!((r.code, r.out.as_str()), (Some(NO), ""), "{all}");
    let lock = all.find("its script asks for a later lock than this transaction has");
    let core = all.find("Bitcoin Core does not accept the signing data of input 0");
    assert!(lock.is_some() && lock < core, "{all}");
}

/// mt-half-signed-other-kinds-silent: a script that shows in the witness, other
/// than the exact multisig template, and a signature too few. `encode` refuses it, and
/// every other verb warns.
#[test]
fn a_script_with_a_signature_too_few_is_refused_or_warned_of() {
    let and_tap = checks(true, &[CHECKSIGVERIFY, CHECKSIG]);
    let and_v0 = checks(false, &[CHECKSIGVERIFY, CHECKSIG]);
    for (name, items, held) in [
        (
            "multi_a, 1 of 2",
            vec![vec![], schnorr(), vec![], multi_a(), control()],
            "1 signature",
        ),
        (
            "tapscript and(pk,pk), the first",
            vec![vec![], schnorr(), and_tap.clone(), control()],
            "1 signature",
        ),
        (
            "tapscript and(pk,pk), the second",
            vec![schnorr(), vec![], and_tap, control()],
            "1 signature",
        ),
        (
            "P2WSH and(pk,pk), the first",
            vec![vec![], der(), and_v0],
            "1 signature",
        ),
    ] {
        for (verb, r) in every_verb(&witness(&items)) {
            let all = flat(&format!("{}{}", r.out, r.err));
            if verb == "encode" {
                assert_eq!(r.code, Some(INVALID), "{name}: {all}");
                assert!(r.out.is_empty(), "{name}: strings made");
                assert!(!all.contains("raw hex"), "{name}: {all}");
                let kept = tempfile::NamedTempFile::new().unwrap();
                std::fs::write(kept.path(), "KEEP").unwrap();
                let to = kept.path().to_str().unwrap();
                let tx = hex(&witness(&items));
                let r = run(&["encode", "--offline", "--out", to], None, tx.as_bytes());
                assert_eq!(r.code, Some(INVALID), "{name}: {}", r.err);
                assert_eq!(std::fs::read_to_string(kept.path()).unwrap(), "KEEP");
            } else {
                assert_eq!(r.code, Some(OK), "{name}, {verb}: {all}");
            }
            assert_eq!(
                all.matches(&format!("{HALF}{held}")).count(),
                1,
                "{name}, {verb}: {all}"
            );
        }
    }
}

/// The controls: finished spends of the same scripts, an unused key's place empty.
#[test]
fn a_finished_script_gets_no_word() {
    let and_tap = checks(true, &[CHECKSIGVERIFY, CHECKSIG]);
    let and_v0 = checks(false, &[CHECKSIGVERIFY, CHECKSIG]);
    for items in [
        vec![schnorr(), vec![], schnorr(), multi_a(), control()],
        vec![schnorr(), schnorr(), and_tap, control()],
        vec![der(), der(), and_v0],
        vec![der(), [&[2u8][..], &[3; 32]].concat()],
        vec![vec![0xff; 64]],
    ] {
        for (verb, r) in every_verb(&witness(&items)) {
            let all = flat(&format!("{}{}", r.out, r.err));
            assert_eq!(r.code, Some(OK), "{verb}: {all}");
            for word in [
                "half-signed",
                "not fully signed",
                "carries no signature",
                "NOT be signed",
            ] {
                assert!(!all.contains(word), "{verb}, {word}: {all}");
            }
        }
    }
}

/// Where the spent output is known, a spend that fails for want of anything else
/// is named too: here a public key hash with a signature and no public key.
#[test]
fn a_spend_that_cannot_satisfy_its_known_script_is_warned_of() {
    let key = [&[2u8][..], &[3; 32]].concat();
    let mut p2pkh = vec![0x76, 0xa9, 0x14];
    p2pkh.extend(bitcoin::hashes::hash160::Hash::hash(&key).to_byte_array());
    p2pkh.extend([0x88, 0xac]);
    let p2pkh = ScriptBuf::from(p2pkh);
    let tx = spend(&[(push(&der()), vec![])]);
    let whole = spend(&[([push(&der()), push(&key)].concat(), vec![])]);
    let says = "input 0 is not fully signed, or its signatures do not fit: its script fails \
                with the 1 signature it holds.";
    for verb in ["encode", "inspect"] {
        let r = run(&[verb], Some(&node(&p2pkh)), hex(&tx).as_bytes());
        assert_eq!(r.code, Some(OK), "{verb}: {}", r.err);
        assert!(flat(&r.err).contains(says), "{verb}: {}", r.err);
        let r = run(&[verb], Some(&node(&p2pkh)), hex(&whole).as_bytes());
        assert!(!r.err.contains("not fully signed"), "{verb}: {}", r.err);
    }
}

/// A version 0 witness of one item: a signature without its public key is not a
/// signed input, whatever the length of the signature.
#[test]
fn a_signature_without_its_public_key_is_not_signed() {
    for size in [32, 29] {
        let tx = witness(&[der_of(size)]);
        let r = run(&["encode"], None, hex(&tx).as_bytes());
        assert_eq!(r.code, Some(INVALID), "{}", r.err);
        assert!(r.out.is_empty(), "{}", r.out);
        let says = "input 0 holds a signature and not the public key that goes with it";
        assert!(r.err.contains(says), "{}", r.err);
        for verb in ["verify", "decode", "inspect", "repair"] {
            let r = run(&[verb], None, strings(&tx).as_bytes());
            assert_eq!(r.code, Some(OK), "{verb}: {}", r.err);
            assert!(
                r.err.contains(&format!("WARNING: {says}")),
                "{verb}: {}",
                r.err
            );
        }
    }
}

/// mt-p2a-anchor-spend-refused-as-unsigned: a pay-to-anchor output needs no
/// signature. A PSBT or a node says that the empty input spends one.
#[test]
fn a_pay_to_anchor_input_needs_no_signature() {
    let key = [&[2u8][..], &[3; 32]].concat();
    let tx = spend(&[(vec![], vec![der(), key.clone()]), (vec![], vec![])]);
    let file = psbt(&tx, &[p2wpkh(&key), anchor()]);
    for args in [&["encode", "--offline"][..], &["inspect"]] {
        let r = run(args, None, &file);
        assert_eq!(r.code, Some(OK), "{args:?}: {}", r.err);
        assert!(!r.err.contains("not finalized"), "{args:?}: {}", r.err);
        assert!(!r.err.contains("no signature"), "{args:?}: {}", r.err);
    }

    let lone = witness(&[]);
    for verb in ["encode", "inspect"] {
        let r = run(&[verb], Some(&node(&anchor())), hex(&lone).as_bytes());
        assert_eq!(r.code, Some(OK), "{verb}: {}", r.err);
        assert!(!r.err.contains("no signature"), "{verb}: {}", r.err);
        // The node's word goes before the PSBT's.
        let claimed = psbt(&lone, &[anchor()]);
        let r = run(&[verb], Some(&node(&p2wpkh(&key))), &claimed);
        assert!(r.err.contains("signature"), "{verb}: {}", r.err);
    }

    // Raw and without a node: refused, and the refusal says what may be so.
    let r = run(&["encode", "--offline"], None, hex(&lone).as_bytes());
    assert_eq!(r.code, Some(INVALID), "{}", r.err);
    assert!(flat(&r.err).contains("pay-to-anchor"), "{}", r.err);
    for verb in ["verify", "decode", "inspect"] {
        let r = run(&[verb], None, strings(&lone).as_bytes());
        assert!(flat(&r.err).contains("pay-to-anchor"), "{verb}: {}", r.err);
    }
}

/// Bitcoin Core refuses a witness output's spend that has anything in its scriptSig.
#[test]
fn a_pay_to_anchor_input_with_a_script_sig_is_not_finished() {
    let tx = spend(&[(push(&der()), vec![])]);
    for verb in ["encode", "inspect"] {
        let r = run(&[verb], Some(&node(&anchor())), hex(&tx).as_bytes());
        assert!(
            flat(&r.err).contains("input 0 is not fully signed"),
            "{verb}: {}",
            r.err
        );
    }
}

/// Raw bytes with such an input, against the strings of another signing of the same
/// payment: the witness differs, and the anchor input is not held against the file.
#[test]
fn an_anchor_input_is_no_fault_of_the_file_in_verify() {
    let key = [&[2u8][..], &[3; 32]].concat();
    let with = |sig: Vec<u8>| spend(&[(vec![], vec![sig, key.clone()]), (vec![], vec![])]);
    let f = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(f.path(), hex(&with(der_of(31)))).unwrap();
    let r = run(
        &["verify", "--transaction", f.path().to_str().unwrap()],
        None,
        strings(&with(der())).as_bytes(),
    );
    assert_eq!(r.code, Some(NO), "{}", r.err);
    assert!(flat(&r.err).contains("differs at input 0"), "{}", r.err);
}

/// The same for one that has confirmed: the coin is spent, and the parent
/// transaction still holds its script. Unsigned bytes of a confirmed transaction
/// are refused as before.
#[test]
fn a_confirmed_pay_to_anchor_spend_is_encoded() {
    let lone = witness(&[]);
    let txid = lone.compute_txid().to_string();
    let parent = |spk: &ScriptBuf| {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bitcoin-cli");
        std::fs::write(
            &path,
            format!(
                "#!/bin/sh\nread -r verb\nread -r arg\nwhile read -r _; do :; done\ncase \"$verb\" in\n  \
                 getblockcount) echo 200 ;;\n  \
                 getnetworkinfo) echo '{{\"version\": 320100}}' ;;\n  \
                 signrawtransactionwithkey) echo '{{\"hex\": \"'\"$arg\"'\", \"complete\": true}}' ;;\n  \
                 getblockchaininfo) echo '{{\"chain\": \"regtest\", \"mediantime\": 1}}' ;;\n  \
                 getindexinfo) echo '{{\"txindex\": {{\"synced\": true}}}}' ;;\n  \
                 gettxout) exit 0 ;;\n  \
                 getrawtransaction) case \"$arg\" in\n    \
                 {txid}) echo '{{\"confirmations\": 3}}' ;;\n    \
                 *) echo '{{\"confirmations\": 9, \"vout\": [{{\"n\": 0, \"scriptPubKey\": {{\"hex\": \"{}\"}}}}]}}' ;;\n  \
                 esac ;;\nesac\n",
                spk.as_bytes().to_lower_hex_string()
            ),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        (dir, path)
    };
    for (spk, code) in [(anchor(), OK), (p2wpkh(&[9; 33]), INVALID)] {
        let (_dir, path) = parent(&spk);
        let o = Command::cargo_bin("mt")
            .unwrap()
            .args(["encode", "--bitcoin-cli"])
            .arg(&path)
            .write_stdin(hex(&lone))
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(code), "{err}");
    }
}

const CLAIM: &str =
    "input 0: the script this was checked against is the PSBT's claim; mt did not see the coin.";

/// mt-psbt-claim-judged-before-node: a finished taproot spend whose PSBT names
/// another script for the coin. The node's word decides.
#[test]
fn a_false_claim_of_a_psbt_does_not_refuse_a_finished_spend() {
    let file = psbt(&witness(&[schnorr()]), &[p2wsh(&[0x51])]);
    let r = run(&["encode"], Some(&node(&p2tr())), &file);
    assert_eq!(r.code, Some(OK), "{}", r.err);
    assert!(!r.err.contains("no signature"), "{}", r.err);
    assert!(!flat(&r.err).contains(CLAIM), "{}", r.err);
    // Without a node the claim is all there is.
    let r = run(&["encode"], None, &file);
    assert_eq!(r.code, Some(INVALID), "{}", r.err);
    // The refusal says whose word it goes by, and that raw hex carries no such word.
    let tx = witness(&[der(), checks(false, &[CHECKSIG])]);
    let r = run(
        &["encode", "--offline"],
        None,
        &psbt(&tx, &[p2wsh(&[0x51])]),
    );
    assert_eq!(r.code, Some(INVALID), "{}", r.err);
    let all = flat(&r.err);
    assert!(
        all.contains("By the script that the PSBT names for this coin"),
        "{all}"
    );
    assert!(
        all.contains("pass the signed transaction as raw hex"),
        "{all}"
    );
    let r = run(&["encode", "--offline"], None, hex(&tx).as_bytes());
    assert_eq!(r.code, Some(OK), "{}", r.err);
}

/// The whole transaction that made the coin, in the PSBT, proves the coin's script by
/// its txid. A node that names another one does not outweigh it.
#[test]
fn a_script_that_the_txid_proves_goes_before_the_node() {
    let mut parent = witness(&[schnorr()]);
    parent.output[0].script_pubkey = p2tr();
    let mut tx = witness(&[schnorr()]);
    tx.input[0].previous_output.txid = parent.compute_txid();
    let mut p = bitcoin::Psbt::deserialize(&psbt(&tx, &[p2tr()])).unwrap();
    p.inputs[0].witness_utxo = None;
    p.inputs[0].non_witness_utxo = Some(parent);
    let lie = common::node_stub(
        &format!(
            r#"{{"value": 0.00090000, "scriptPubKey": {{"hex": "{}"}}}}"#,
            p2wsh(&[0x51]).as_bytes().to_lower_hex_string()
        ),
        &[],
    );
    for verb in ["encode", "inspect"] {
        let r = run(&[verb], Some(&lie), &p.serialize());
        assert_eq!(r.code, Some(OK), "{verb}: {}", r.err);
        assert!(!r.err.contains("no signature"), "{verb}: {}", r.err);
        assert!(!r.err.contains("not fully signed"), "{verb}: {}", r.err);
    }
}

/// mt-witness-utxo-claim-unsaid: said once for each input whose script is only the
/// PSBT's word, and not where a node named it.
#[test]
fn a_script_that_only_the_psbt_names_is_said_to_be_its_claim() {
    let tx = witness(&[schnorr()]);
    let file = psbt(&tx, &[p2tr()]);
    for args in [&["encode"][..], &["inspect"], &["encode", "--quiet"]] {
        let r = run(args, None, &file);
        assert_eq!(
            flat(&r.err).matches(CLAIM).count(),
            1,
            "{args:?}: {}",
            r.err
        );
        let r = run(args, Some(&node(&p2tr())), &file);
        assert!(!flat(&r.err).contains(CLAIM), "{args:?}: {}", r.err);
    }
    let r = run(&["inspect", "--json"], None, &file);
    let doc: serde_json::Value = serde_json::from_str(&r.out).unwrap();
    let said = doc["warnings"].as_array().unwrap();
    assert_eq!(said.iter().filter(|w| *w == CLAIM).count(), 1, "{}", r.out);
    // Raw hex claims nothing.
    let r = run(&["encode"], None, hex(&tx).as_bytes());
    assert!(!flat(&r.err).contains("PSBT's claim"), "{}", r.err);

    let f = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(f.path(), &file).unwrap();
    let path = f.path().to_str().unwrap();
    let r = run(
        &["verify", "--transaction", path],
        None,
        strings(&tx).as_bytes(),
    );
    assert_eq!(r.code, Some(OK), "{}", r.err);
    assert_eq!(flat(&r.err).matches(CLAIM).count(), 1, "{}", r.err);
}

/// mt-verify-half-signed-file-verdict: good strings against a file that is half
/// signed. The file is at fault (2), and the strings are not blamed.
#[test]
fn verify_says_that_the_file_is_half_signed() {
    let mut two = vec![0x52];
    two.extend(push(&[&[2u8][..], &[3; 32]].concat()));
    two.extend(push(&[&[2u8][..], &[4; 32]].concat()));
    two.extend([0x52, 0xae]);
    let p2sh = |a: Vec<u8>, b: Vec<u8>| {
        let mut s = vec![0];
        for item in [a, b] {
            s.extend(if item.is_empty() {
                vec![0]
            } else {
                push(&item)
            });
        }
        s.extend([0x4c, u8::try_from(two.len()).unwrap()]);
        s.extend(&two);
        spend(&[(s, vec![])])
    };
    let v0 = |a: Vec<u8>, b: Vec<u8>| witness(&[vec![], a, b, two.clone()]);
    let and = |a: Vec<u8>| witness(&[a, der(), checks(false, &[CHECKSIGVERIFY, CHECKSIG])]);
    for (good, half, says) in [
        (
            p2sh(der(), der()),
            p2sh(der(), vec![]),
            "input 0 is half-signed: 1 of 2 required signatures present",
        ),
        (
            v0(der(), der()),
            v0(der(), vec![]),
            "input 0 is half-signed: 1 of 2 required signatures present",
        ),
        (
            and(der()),
            and(vec![]),
            "input 0 is not fully signed, or its signatures do not fit: its script fails with the 1 signature it holds",
        ),
    ] {
        let f = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(f.path(), hex(&half)).unwrap();
        let path = f.path().to_str().unwrap();
        let r = run(
            &["verify", "--transaction", path],
            None,
            strings(&good).as_bytes(),
        );
        assert_eq!(r.code, Some(INVALID), "{}", r.err);
        let all = flat(&r.err);
        assert!(
            all.contains(&format!("the supplied transaction is not signed: {says}")),
            "{}",
            r.err
        );
        assert!(
            all.contains("This says nothing against the strings"),
            "{}",
            r.err
        );
        assert!(
            !all.contains("is not the one on these strings"),
            "{}",
            r.err
        );
    }
    // Two finished signings of one payment are still told apart (1).
    let other = witness(&[vec![], der_of(31), der(), two.clone()]);
    let f = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(f.path(), hex(&other)).unwrap();
    let r = run(
        &["verify", "--transaction", f.path().to_str().unwrap()],
        None,
        strings(&v0(der(), der())).as_bytes(),
    );
    assert_eq!(r.code, Some(NO), "{}", r.err);
}

/// What `encode` cannot tell, the readers say too: a witness of one item that may
/// be a script, and a leaf version `mt` does not know.
#[test]
fn what_encode_cannot_tell_every_verb_says() {
    // 63 bytes of OP_NOP and OP_1: a taproot signature by its length, or a script.
    let mut script = vec![0x61; 63];
    script.push(0x51);
    let mut other_leaf = control();
    other_leaf[0] = 0xc4;
    for (tx, says) in [
        (
            witness(&[script]),
            "input 0 may NOT be signed: mt cannot see what it spends.",
        ),
        (
            witness(&[schnorr(), vec![0x51; 5], other_leaf]),
            "input 0: signature recognition is uncertain.",
        ),
    ] {
        for (verb, r) in every_verb(&tx) {
            let all = format!("{}{}", r.out, r.err);
            assert_eq!(r.code, Some(OK), "{verb}: {all}");
            assert_eq!(all.matches(says).count(), 1, "{verb}: {all}");
        }
    }
}

/// A confirmed transaction is signed: `decode` and `inspect` say nothing of its
/// signatures.
#[test]
fn a_confirmed_transaction_gets_no_signature_warning() {
    let tx = witness(&[vec![], schnorr(), vec![], multi_a(), control()]);
    let txid = tx.compute_txid().to_string();
    let confirmed = common::node_stub("", &[(txid.as_str(), 6)]);
    let other = common::node_stub("", &[]);
    for args in [
        &["decode"][..],
        &["decode", "--quiet"],
        &["decode", "--json"],
        &["inspect"],
        &["inspect", "--json"],
    ] {
        let set = strings(&tx);
        let r = run(args, Some(&other), set.as_bytes());
        assert!(r.err.contains("not fully signed") || r.out.contains("not fully signed"));
        let r = run(args, Some(&confirmed), set.as_bytes());
        assert_eq!(r.code, Some(OK), "{}", r.err);
        assert!(!r.err.contains("not fully signed"), "{args:?}: {}", r.err);
        assert!(!r.out.contains("not fully signed"), "{args:?}: {}", r.out);
    }
}
