//! mt-half-signed-bare-multisig-encoded: a bare output's scriptSig with only a
//! part of its signatures is not a signed one.
//!
//! The rows are `tests/fixtures/bare_multisig_signed_v1.json`, judged by Bitcoin
//! Core on regtest (`scripts/gen-bare-multisig-signed.py`): `signed` is whether
//! a block holding the transaction is valid, and `script_sig_alone` is what the
//! input says without the script it spends. me and the device take the same rows
//! when they take the same rule.

use assert_cmd::Command;

mod common;
use common::exit::INVALID;
use common::hex_to_bytes;

/// `mt`, offline: no `bitcoin-cli` on the child's `PATH`.
fn mt() -> Command {
    let mut c = Command::cargo_bin("mt").unwrap();
    c.env("PATH", "/nonexistent");
    c
}

fn vectors() -> Vec<serde_json::Value> {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/bare_multisig_signed_v1.json"
    );
    let doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    doc["vectors"].as_array().unwrap().clone()
}

fn named(name: &str) -> serde_json::Value {
    vectors()
        .into_iter()
        .find(|v| v["name"] == name)
        .unwrap_or_else(|| panic!("no vector named {name}"))
}

fn text<'a>(v: &'a serde_json::Value, key: &str) -> &'a str {
    v[key].as_str().unwrap()
}

/// The input a row is about.
fn about(v: &serde_json::Value) -> usize {
    usize::try_from(v["input"].as_u64().unwrap_or(0)).unwrap()
}

/// `(stdout, stderr, exit code)`.
fn run(c: &mut Command, stdin: &str) -> (String, String, Option<i32>) {
    let out = c.write_stdin(stdin.to_string()).output().unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code(),
    )
}

fn encode(hex: &str) -> (String, String, Option<i32>) {
    run(mt().args(["encode", "--qr", "--offline"]), hex)
}

fn flat(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn some_signatures(n: usize) -> String {
    format!("input {n} carries only some of its signatures")
}

fn no_signature(n: usize) -> String {
    format!("input {n}'s satisfaction carries no signature")
}

fn unknown_count(n: usize) -> String {
    format!("mt cannot see how many signatures input {n} needs.")
}

/// Each text about half-signed inputs, counted.
fn said(err: &str, n: usize) -> (usize, usize, usize) {
    (
        err.matches(&some_signatures(n)).count(),
        err.matches(&format!("input {n} is half-signed: ")).count(),
        err.matches(&unknown_count(n)).count(),
    )
}

#[test]
fn mt_half_signed_bare_multisig_is_refused() {
    let v = named("bare_2_of_2_first_signature_only");
    let (out, err, rc) = encode(text(&v, "hex"));
    assert_eq!(rc, Some(INVALID), "{err}");
    assert!(
        err.contains(&format!(
            "mt encode: REFUSED — §8.6, {}",
            some_signatures(0)
        )),
        "{err}"
    );
    assert!(
        flat(&err).contains("Finish signing in the wallet, then encode the finalized PSBT."),
        "{err}"
    );
    assert!(!err.contains("carries no signature"), "{err}");
    assert!(out.is_empty(), "a refusal wrote to stdout:\n{out}");
}

/// Every row: `mt encode` takes what Bitcoin Core takes, and says so where the
/// scriptSig alone cannot tell. The one row that reads as half-signed and is
/// finished is a bare script no wallet makes.
#[test]
fn mt_bare_multisig_signed_vectors_agree_with_bitcoin_core() {
    let mut wrong = Vec::new();
    let mut counts = (0, 0, 0);
    for v in vectors() {
        let (name, alone, n) = (text(&v, "name"), text(&v, "script_sig_alone"), about(&v));
        let signed = v["signed"].as_bool().unwrap();
        let (out, err, rc) = encode(text(&v, "hex"));
        let taken = rc == Some(0) && !out.is_empty();
        let refused = rc == Some(INVALID) && out.is_empty();
        let agrees = match alone {
            "signed" => {
                counts.0 += 1;
                signed && taken && said(&err, n) == (0, 0, 0)
            }
            "cannot_tell" => {
                counts.1 += 1;
                taken && said(&err, n) == (0, 0, 1)
            }
            _ => {
                counts.2 += 1;
                let other_script = name == "bare_if_multisig_dummy_signature_op_0";
                let none = err.contains(&no_signature(n)) && said(&err, n) == (0, 0, 0);
                let part = !err.contains("carries no signature") && said(&err, n) == (1, 0, 0);
                signed == other_script && refused && (none || part)
            }
        };
        if !agrees {
            wrong.push(format!("{name}: {alone}, signed={signed}, exit {rc:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} rows: {wrong:#?}", wrong.len());
    assert!(
        counts.0 >= 7 && counts.1 >= 50 && counts.2 >= 50,
        "{counts:?}"
    );
}

fn strings_of(hex: &str) -> String {
    let bytes = hex_to_bytes(hex);
    let tx: bitcoin::Transaction = bitcoin::consensus::deserialize(&bytes).unwrap();
    mt_codec::string_layer::pipeline::encode(&bytes, &tx.compute_wtxid().to_string())
        .unwrap()
        .join("\n")
}

/// The row as a finalized PSBT that names the script of the row's input.
fn psbt_of(v: &serde_json::Value) -> Vec<u8> {
    let bytes = hex_to_bytes(text(v, "hex"));
    let mut tx: bitcoin::Transaction = bitcoin::consensus::deserialize(&bytes).unwrap();
    let mut filled = Vec::new();
    for i in &mut tx.input {
        filled.push((
            std::mem::take(&mut i.script_sig),
            std::mem::take(&mut i.witness),
        ));
    }
    let mut psbt = bitcoin::Psbt::from_unsigned_tx(tx).unwrap();
    for (i, (script_sig, witness)) in psbt.inputs.iter_mut().zip(filled) {
        i.final_script_sig = (!script_sig.is_empty()).then_some(script_sig);
        i.final_script_witness = (!witness.is_empty()).then_some(witness);
    }
    for (n, i) in psbt.inputs.iter_mut().enumerate() {
        let script_pubkey = if n == about(v) {
            bitcoin::ScriptBuf::from(hex_to_bytes(text(v, "script_pubkey")))
        } else {
            // The other input of a two-input row is a P2PKH spend.
            let script_sig = i.final_script_sig.as_ref().unwrap().as_bytes();
            let key = bitcoin::PublicKey::from_slice(&script_sig[script_sig.len() - 33..]);
            bitcoin::ScriptBuf::new_p2pkh(&key.unwrap().pubkey_hash())
        };
        i.witness_utxo = Some(bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(100_000),
            script_pubkey,
        });
    }
    psbt.serialize()
}

/// `mt verify --transaction` of `supplied`, against the strings of a row.
fn verify_against(v: &serde_json::Value, supplied: &[u8]) -> (String, Option<i32>) {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), supplied).unwrap();
    let (_, err, rc) = run(
        mt().args(["verify", "--transaction"]).arg(file.path()),
        &strings_of(text(v, "hex")),
    );
    (err, rc)
}

/// The byte-identical fast path of `verify` does not say OK to a half-signed
/// bare multisig, as it does not to a half-signed P2SH one.
#[test]
fn mt_half_signed_bare_multisig_verify_fast_path() {
    let v = named("bare_2_of_2_first_signature_only");
    let (err, rc) = verify_against(&v, text(&v, "hex").as_bytes());
    assert_eq!(rc, Some(INVALID), "{err}");
    assert!(
        err.contains(&format!(
            "mt verify: REFUSED — §8.6, {}",
            some_signatures(0)
        )),
        "{err}"
    );
    assert!(!err.contains("mt verify: OK"), "{err}");
    assert!(!err.contains("WARNING: input 0"), "said twice:\n{err}");
}

/// Every row through `verify --transaction`: a signed one is OK, a half-signed
/// one is refused, one that cannot be told is OK with the warning, and one with
/// no signature at all gets the warning it got before the rule.
#[test]
fn mt_bare_multisig_verify_transaction_agrees_with_bitcoin_core() {
    let mut wrong = Vec::new();
    for v in vectors() {
        let (name, n) = (text(&v, "name"), about(&v));
        let none = name.ends_with("_no_signature") || name.ends_with("_signatures_0");
        let (err, rc) = verify_against(&v, text(&v, "hex").as_bytes());
        let ok = rc == Some(0) && err.contains("mt verify: OK");
        let agrees = match text(&v, "script_sig_alone") {
            "signed" => ok && !err.contains("no signature") && said(&err, n) == (0, 0, 0),
            "cannot_tell" => ok && !err.contains("no signature") && said(&err, n) == (0, 0, 1),
            _ if none => {
                rc == Some(0) && err.contains(&format!("WARNING: no signature for input {n}."))
            }
            _ => {
                rc == Some(INVALID) && !err.contains("mt verify: OK") && said(&err, n) == (1, 0, 0)
            }
        };
        if !agrees {
            wrong.push(format!("{name}: exit {rc:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} rows: {wrong:#?}", wrong.len());
}

/// Where the spent script is known (a PSBT says it), the refusal keeps the
/// counts it had before the rule.
#[test]
fn mt_half_signed_bare_multisig_psbt_keeps_the_count() {
    let v = named("bare_2_of_2_first_signature_only");
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), psbt_of(&v)).unwrap();
    let (_, err, rc) = run(
        mt().args(["encode", "--qr", "--offline", "--in"])
            .arg(file.path()),
        "",
    );
    assert_eq!(rc, Some(INVALID), "{err}");
    assert!(
        err.contains("input 0 is half-signed: 1 of 2 required signatures present"),
        "{err}"
    );
}

/// Every row whose spent script is known, from a PSBT and from a node, through
/// each verb that can know it: Bitcoin Core's answer, and never the warning that
/// says it cannot be told.
#[test]
fn mt_bare_multisig_known_script_agrees_with_bitcoin_core() {
    let mut wrong = Vec::new();
    for v in vectors() {
        let (name, n) = (text(&v, "name"), about(&v));
        if name.ends_with("_no_signature") || name.ends_with("_signatures_0") {
            continue;
        }
        let signed = v["signed"].as_bool().unwrap();
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), psbt_of(&v)).unwrap();
        let stub = common::node_stub(
            &format!(
                r#"{{"value": 0.00100000, "scriptPubKey": {{"hex": "{}"}}}}"#,
                text(&v, "script_pubkey")
            ),
            &[],
        );
        let mut runs = vec![(
            "encode psbt",
            run(
                mt().args(["encode", "--qr", "--offline", "--in"])
                    .arg(file.path()),
                "",
            ),
        )];
        let (err, rc) = verify_against(&v, &psbt_of(&v));
        runs.push(("verify psbt", (String::new(), err, rc)));
        for (way, (_, err, rc)) in &runs {
            let (some, counted, unknown) = said(err, n);
            let agrees = if signed {
                *rc == Some(0) && some + counted + unknown == 0
            } else {
                *rc == Some(INVALID) && some + counted == 1 && unknown == 0
            };
            if !agrees {
                wrong.push(format!("{name}, {way}: signed={signed}, exit {rc:?}"));
            }
        }
        // A stub answers for every input, so a row with two is not for it.
        if n > 0 {
            continue;
        }
        let (_, err, rc) = run(
            Command::cargo_bin("mt")
                .unwrap()
                .args(["encode", "--qr", "--bitcoin-cli"])
                .arg(stub.path()),
            text(&v, "hex"),
        );
        let (some, counted, unknown) = said(&err, n);
        let agrees = if signed {
            rc == Some(0) && some + counted + unknown == 0
        } else {
            rc == Some(INVALID) && some + counted == 1 && unknown == 0
        };
        if !agrees {
            wrong.push(format!(
                "{name}, encode node: signed={signed}, exit {rc:?}\n{err}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{} runs: {wrong:#?}", wrong.len());
}

/// `inspect` calls nothing refused, and says of a half-signed input what the
/// other verbs say: from raw hex, a PSBT, strings, and with a node.
#[test]
fn mt_inspect_says_a_half_signed_input() {
    let half = named("bare_2_of_2_first_signature_only");
    let bare = named("bare_2_of_2_one_signature_no_padding");
    let whole = named("bare_2_of_2");
    let stub = common::node_stub(
        &format!(
            r#"{{"value": 0.00100000, "scriptPubKey": {{"hex": "{}"}}}}"#,
            text(&whole, "script_pubkey")
        ),
        &[],
    );
    let inspect = |input: &[u8], node: bool| {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), input).unwrap();
        let mut c = if node {
            let mut c = Command::cargo_bin("mt").unwrap();
            c.args(["inspect", "--bitcoin-cli"]).arg(stub.path());
            c
        } else {
            let mut c = mt();
            c.arg("inspect");
            c
        };
        let (_, err, rc) = run(c.arg("--in").arg(file.path()), "");
        assert_eq!(rc, Some(0), "{err}");
        said(&err, 0)
    };
    // (row, without the script, with it)
    for (v, alone, known) in [
        (&half, (1, 0, 0), (0, 1, 0)),
        (&bare, (0, 0, 1), (0, 1, 0)),
        (&whole, (0, 0, 1), (0, 0, 0)),
    ] {
        let name = text(v, "name");
        let hex = text(v, "hex");
        assert_eq!(inspect(hex.as_bytes(), false), alone, "{name}, raw");
        assert_eq!(
            inspect(strings_of(hex).as_bytes(), false),
            alone,
            "{name}, strings"
        );
        assert_eq!(inspect(&psbt_of(v), false), known, "{name}, psbt");
        assert_eq!(inspect(hex.as_bytes(), true), known, "{name}, raw and node");
        assert_eq!(
            inspect(strings_of(hex).as_bytes(), true),
            known,
            "{name}, strings and node"
        );
    }
}

/// The JSON of `inspect` carries the same warnings, by their first line.
#[test]
fn mt_inspect_json_says_a_half_signed_input() {
    for (name, wanted) in [
        ("bare_2_of_2_first_signature_only", some_signatures(0)),
        ("bare_2_of_2_one_signature_no_padding", unknown_count(0)),
    ] {
        let hex = text(&named(name), "hex").to_string();
        for input in [hex.clone(), strings_of(&hex)] {
            let (out, err, rc) = run(mt().args(["inspect", "--json"]), &input);
            assert_eq!(rc, Some(0), "{err}");
            let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
            let warnings = doc["warnings"].to_string();
            assert_eq!(
                warnings.matches(&wanted).count(),
                1,
                "{name}: {warnings}\n{err}"
            );
        }
    }
}

/// A confirmed transaction is signed: nothing is said of its signatures.
#[test]
fn mt_confirmed_bare_multisig_gets_no_signature_warning() {
    let hex = text(&named("bare_2_of_2"), "hex").to_string();
    let tx: bitcoin::Transaction = bitcoin::consensus::deserialize(&hex_to_bytes(&hex)).unwrap();
    let txid = tx.compute_txid().to_string();
    let stub = common::node_stub("", &[(txid.as_str(), 6)]);
    for verb in ["encode", "inspect"] {
        let (_, err, _) = run(
            Command::cargo_bin("mt")
                .unwrap()
                .args([verb, "--bitcoin-cli"])
                .arg(stub.path()),
            &hex,
        );
        assert_eq!(said(&err, 0), (0, 0, 0), "{verb}:\n{err}");
    }
}
