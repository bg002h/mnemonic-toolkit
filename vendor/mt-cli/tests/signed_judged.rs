//! Random transactions of every kind of input, unsigned, half signed, finished and
//! signed with another hash type, judged by Bitcoin Core on regtest
//! (`scripts/gen-signed-judged.py`). Whatever way one transaction goes into `mt`, the
//! verbs say the same of each input:
//!
//! - a finished input is never called unsigned or half signed, and a transaction that
//!   Core takes is encoded, but for a hash type that `encode` refuses;
//! - an input that is not finished is named, but for a spend of a bare output whose
//!   script nothing shows: there the holder is told that `mt` cannot see, or the
//!   signature that is there stands for the whole.
//!
//! `MT_JUDGED_ROWS` names another file of rows, and `MT_JUDGED_CLI` a `bitcoin-cli`
//! for a node that has their coins.
//!
//! A second file has a spend one below, at and one above each limit of Bitcoin Core's
//! script interpreter (`--limits`); `MT_LIMIT_ROWS` names another one. A limit of
//! `mt`'s own (the row `heavy`) says that it cannot judge, and refuses nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::process::{Command, Stdio};

use bitcoin::{ScriptBuf, Transaction};
use serde_json::Value;

mod common;
use common::exit::{INVALID, OK};
use common::hex_to_bytes;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Said {
    /// No signature, not all of them, or a script that fails.
    NotSigned,
    /// `mt` cannot tell.
    Unsure,
    /// A hash type other than ALL.
    HashType,
}

type Set = BTreeSet<(usize, Said)>;

struct Row {
    hex: String,
    tx: Transaction,
    spent: Vec<ScriptBuf>,
    valid: bool,
    inputs: Vec<Value>,
}

fn rows(other: &str, file: &str) -> Vec<Row> {
    let path = std::env::var(other)
        .unwrap_or_else(|_| format!("{}/tests/fixtures/{file}", env!("CARGO_MANIFEST_DIR")));
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    doc["transactions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let hex = r["hex"].as_str().unwrap().to_string();
            Row {
                tx: bitcoin::consensus::deserialize(&hex_to_bytes(&hex)).unwrap(),
                hex,
                spent: r["spent"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| ScriptBuf::from(hex_to_bytes(s.as_str().unwrap())))
                    .collect(),
                valid: r["valid"].as_bool().unwrap(),
                inputs: r["inputs"].as_array().unwrap().clone(),
            }
        })
        .collect()
}

fn psbt(row: &Row) -> Vec<u8> {
    let mut bare = row.tx.clone();
    for i in &mut bare.input {
        i.script_sig = ScriptBuf::new();
        i.witness = bitcoin::Witness::new();
    }
    let mut p = bitcoin::Psbt::from_unsigned_tx(bare).unwrap();
    for (n, i) in p.inputs.iter_mut().enumerate() {
        let from = &row.tx.input[n];
        i.final_script_sig = (!from.script_sig.is_empty()).then(|| from.script_sig.clone());
        i.final_script_witness = (!from.witness.is_empty()).then(|| from.witness.clone());
        i.witness_utxo = Some(bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(100_000),
            script_pubkey: row.spent[n].clone(),
        });
    }
    p.serialize()
}

/// A `bitcoin-cli` whose node has each coin of the rows: one file for each.
fn node(dir: &std::path::Path, rows: &[Row]) -> std::path::PathBuf {
    if let Ok(cli) = std::env::var("MT_JUDGED_CLI") {
        return cli.into();
    }
    for row in rows {
        for (i, s) in row.tx.input.iter().zip(&row.spent) {
            let op = i.previous_output;
            let reply = format!(
                "{{\"value\": 0.00100000, \"scriptPubKey\": {{\"hex\": \"{}\"}}}}\n",
                s.to_hex_string()
            );
            std::fs::write(dir.join(format!("{}-{}", op.txid, op.vout)), reply).unwrap();
        }
    }
    let cli = dir.join("bitcoin-cli");
    let text = r#"#!/bin/sh
read -r verb
read -r one
read -r two
while read -r _; do :; done
case "$verb" in
  getblockcount) echo 200 ;;
  getindexinfo) echo '{"txindex": {"synced": true}}' ;;
  getnetworkinfo) echo '{"version": 320100}' ;;
  signrawtransactionwithkey) echo '{"hex": "'"$one"'", "complete": true}' ;;
  getblockchaininfo) echo '{"chain": "regtest", "mediantime": 1700000000}' ;;
  gettxout) read -r reply < "DIR/$one-$two" && echo "$reply" ;;
  getrawtransaction) exit 5 ;;
  *) exit 1 ;;
esac
"#;
    std::fs::write(&cli, text.replace("DIR", dir.to_str().unwrap())).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    cli
}

struct Answer {
    code: Option<i32>,
    wrote: bool,
    text: String,
    said: Set,
}

/// Each input number of the list after `mark`: "input 0", "inputs 0, 2".
fn listed(text: &str, mark: &str) -> Vec<usize> {
    let mut all = Vec::new();
    for (at, _) in text.match_indices(mark) {
        let rest = &text[at + mark.len()..];
        for part in rest.split(", ") {
            let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
            let Ok(n) = digits.parse() else { break };
            all.push(n);
            if digits.len() != part.len() {
                break;
            }
        }
    }
    all
}

fn said(text: &str, inputs: usize) -> Set {
    let mut set = Set::new();
    let mut add = |n: usize, s: Said| {
        set.insert((n, s));
    };
    for n in 0..inputs {
        for (words, s) in [
            ("'s satisfaction carries no signature", Said::NotSigned),
            (" holds a signature and not the public key", Said::NotSigned),
            (" carries only some of its signatures", Said::NotSigned),
            (" is half-signed: ", Said::NotSigned),
            (
                " is not fully signed, or its signatures do not fit: ",
                Said::NotSigned,
            ),
            (" may NOT be signed", Said::Unsure),
            (": signature recognition is uncertain", Said::Unsure),
            (" is signed with sighash 0x", Said::HashType),
        ] {
            if text.contains(&format!("input {n}{words}")) {
                add(n, s);
            }
        }
        if text.contains(&format!("cannot see how many signatures input {n} needs"))
            || text.contains(&format!("cannot judge the script of input {n}."))
        {
            add(n, Said::Unsure);
        }
    }
    for mark in [
        "not finalized (input ",
        "inputs: input ",
        "no signature for input ",
        "no signature for inputs ",
        "carry no signature (input ",
    ] {
        for n in listed(text, mark) {
            add(n, Said::NotSigned);
        }
    }
    set
}

fn mt(args: &[&str], input: &[u8], inputs: usize) -> Answer {
    use std::io::Write;
    let mut child = Command::new(assert_cmd::cargo::cargo_bin("mt"))
        .args(args)
        .env("PATH", "/nonexistent")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A refusal may close the pipe before all is read.
    let _ = child.stdin.take().unwrap().write_all(input);
    let o = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&o.stderr)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    Answer {
        code: o.status.code(),
        wrote: !o.stdout.is_empty(),
        said: said(&text, inputs),
        text,
    }
}

/// What a way into `mt` knows of the spent scripts.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Knows {
    Nothing,
    PsbtSays,
    NodeSays,
}

/// What is wrong with the answers of one row, and how often each rule was put to use.
fn judge(row: &Row, cli: &str, dir: &std::path::Path) -> (Vec<String>, BTreeMap<String, usize>) {
    let n = row.tx.input.len();
    let set = {
        let bytes = hex_to_bytes(&row.hex);
        mt_codec::string_layer::pipeline::encode(&bytes, &row.tx.compute_wtxid().to_string())
            .unwrap()
            .join("\n")
    };
    let (raw, set, p) = (row.hex.as_bytes(), set.as_bytes(), psbt(row));
    let name = row.tx.compute_wtxid();
    let (raw_file, psbt_file) = (
        dir.join(format!("{name}.hex")),
        dir.join(format!("{name}.p")),
    );
    std::fs::write(&raw_file, raw).unwrap();
    std::fs::write(&psbt_file, &p).unwrap();
    let (raw_file, psbt_file) = (raw_file.to_str().unwrap(), psbt_file.to_str().unwrap());
    let asks = ["--bitcoin-cli", cli];
    let ways: Vec<(Knows, Vec<&str>, &[u8])> = vec![
        (Knows::Nothing, vec!["inspect", "--offline"], raw),
        (Knows::Nothing, vec!["inspect", "--offline"], set),
        (Knows::Nothing, vec!["decode", "--offline"], set),
        (Knows::Nothing, vec!["verify"], set),
        (Knows::Nothing, vec!["repair"], set),
        (
            Knows::Nothing,
            vec!["verify", "--transaction", raw_file],
            set,
        ),
        (Knows::Nothing, vec!["encode", "--qr", "--offline"], raw),
        (Knows::PsbtSays, vec!["inspect", "--offline"], &p),
        (
            Knows::PsbtSays,
            vec!["verify", "--transaction", psbt_file],
            set,
        ),
        (Knows::PsbtSays, vec!["encode", "--qr", "--offline"], &p),
        (Knows::NodeSays, [&["inspect"], &asks[..]].concat(), raw),
        (Knows::NodeSays, [&["inspect"], &asks[..]].concat(), &p),
        (Knows::NodeSays, [&["inspect"], &asks[..]].concat(), set),
        (Knows::NodeSays, [&["decode"], &asks[..]].concat(), set),
        (
            Knows::NodeSays,
            [&["encode", "--qr"], &asks[..]].concat(),
            raw,
        ),
        (
            Knows::NodeSays,
            [&["encode", "--qr"], &asks[..]].concat(),
            &p,
        ),
    ];
    let mut wrong = Vec::new();
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    let mut first: BTreeMap<Knows, Set> = BTreeMap::new();
    for (knows, args, input) in ways {
        let a = mt(&args, input, n);
        let refuses = args[0] == "encode" || args.contains(&"--transaction");
        let what = |why: &str| format!("{why}: {args:?}, {knows:?}, {:?}: {}", a.said, a.text);
        let group = first.entry(knows).or_insert_with(|| a.said.clone()).clone();
        let alone = &first[&Knows::Nothing];
        // One transaction, one answer. A refusal names the first input it meets.
        if a.code == Some(OK) {
            if a.said != group {
                wrong.push(what("the verbs differ"));
            }
        } else if !refuses || a.code != Some(INVALID) {
            wrong.push(what("exit code"));
        } else if a.said.is_empty()
            // Beside a refused file, the strings are judged on their own.
            || !a
                .said
                .iter()
                .all(|s| group.contains(s) || args[0] == "verify" && alone.contains(s))
        {
            wrong.push(what("a refusal the other verbs do not know"));
        }
        if refuses && a.code != Some(OK) {
            *count.entry("refused".into()).or_default() += 1;
            if args[0] == "encode" && a.wrote {
                wrong.push(what("a refusal wrote"));
            }
            continue;
        }
        for (i, input) in row.inputs.iter().enumerate() {
            let is = |s: Said| a.said.contains(&(i, s));
            let (place, state) = (
                input["where"].as_str().unwrap(),
                input["state"].as_str().unwrap(),
            );
            let alone = knows == Knows::Nothing;
            let bare = alone && place == "bare";
            let good = state == "finished";
            let anchor = alone && place == "anchor";
            if anchor && !a.text.contains("pay-to-anchor") {
                wrong.push(what("an anchor is not named"));
            }
            if good && !anchor && is(Said::NotSigned) {
                wrong.push(what(&format!("input {i} is finished")));
            }
            let some = input["signatures"].as_u64().unwrap() > 0;
            if !(good || is(Said::NotSigned) || bare && some) {
                wrong.push(what(&format!("input {i} is {state}, and nothing is said")));
            }
            let heavy = input["kind"] == "heavy";
            if heavy && !is(Said::Unsure) {
                wrong.push(what(&format!(
                    "input {i} was not judged, and nothing is said"
                )));
            }
            if is(Said::Unsure) && !(bare || heavy || alone && place == "tr_key") {
                wrong.push(what(&format!("input {i} can be told")));
            }
            let other = !matches!(input["type"].as_u64(), Some(0 | 1));
            if other != is(Said::HashType) {
                wrong.push(what(&format!("the hash type of input {i}")));
            }
            *count
                .entry(format!("{state} {}", if alone { "alone" } else { "known" }))
                .or_default() += 1;
        }
        // Core's answer, for the whole transaction.
        let doubt = a.said.iter().any(|(_, s)| *s == Said::NotSigned);
        if !alone_anchor(row, knows) && row.valid && doubt {
            wrong.push(what("Core takes it"));
        }
        if knows != Knows::Nothing && !row.valid && !doubt {
            wrong.push(what("Core does not take it"));
        }
    }
    (wrong, count)
}

fn alone_anchor(row: &Row, knows: Knows) -> bool {
    knows == Knows::Nothing && row.inputs.iter().any(|i| i["where"] == "anchor")
}

/// `encode` takes what Core takes, but for a hash type and an anchor it cannot see.
fn encoded(row: &Row, cli: &str) -> Vec<String> {
    let mut wrong = Vec::new();
    let other = row
        .inputs
        .iter()
        .any(|i| !matches!(i["type"].as_u64(), Some(0 | 1)));
    if !row.valid || other {
        return wrong;
    }
    let n = row.tx.input.len();
    let p = psbt(row);
    let raw = row.hex.as_bytes();
    let mut ways: Vec<(Vec<&str>, &[u8])> = vec![
        (vec!["encode", "--offline"], &p),
        (vec!["encode", "--bitcoin-cli", cli], raw),
    ];
    if !alone_anchor(row, Knows::Nothing) {
        ways.push((vec!["encode", "--offline"], raw));
    }
    for (args, input) in ways {
        let a = mt(&args, input, n);
        if a.code != Some(OK) || !a.wrote {
            wrong.push(format!("not encoded, {args:?}: {}", a.text));
        }
    }
    wrong
}

/// Every row through every verb; how often each rule was put to use.
fn compare(rows: &[Row]) -> BTreeMap<String, usize> {
    let dir = tempfile::tempdir().unwrap();
    let cli = node(dir.path(), rows);
    let cli = cli.to_str().unwrap();
    let share = rows.len().div_ceil(8);
    let done: Vec<(Vec<String>, BTreeMap<String, usize>)> = std::thread::scope(|s| {
        let work: Vec<_> = rows
            .chunks(share)
            .map(|part| {
                let dir = dir.path();
                s.spawn(move || {
                    let mut wrong = Vec::new();
                    let mut counts = BTreeMap::new();
                    for row in part {
                        let (w, c) = judge(row, cli, dir);
                        wrong.extend(w);
                        wrong.extend(encoded(row, cli));
                        for (k, v) in c {
                            *counts.entry(k).or_default() += v;
                        }
                    }
                    (wrong, counts)
                })
            })
            .collect();
        work.into_iter().map(|w| w.join().unwrap()).collect()
    });
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut wrong = Vec::new();
    for (w, c) in done {
        wrong.extend(w);
        for (k, v) in c {
            *counts.entry(k).or_default() += v;
        }
    }
    println!("{} transactions: {counts:?}", rows.len());
    assert!(
        wrong.is_empty(),
        "{} wrong, the first: {:#?}",
        wrong.len(),
        &wrong[..wrong.len().min(8)]
    );
    counts
}

#[test]
fn no_limit_of_a_script_refuses_what_bitcoin_core_takes() {
    let rows = rows("MT_LIMIT_ROWS", "script_limits_v1.json");
    let valid = rows.iter().filter(|r| r.valid).count();
    assert!(valid >= 50 && rows.len() - valid >= 25, "{valid}");
    compare(&rows);
}

#[test]
fn every_verb_agrees_with_bitcoin_core() {
    let rows = rows("MT_JUDGED_ROWS", "signed_judged_v1.json");
    let counts = compare(&rows);
    // Each rule was put to use.
    for state in ["finished", "unsigned", "half", "broken"] {
        for knows in ["alone", "known"] {
            assert!(counts[&format!("{state} {knows}")] >= 40, "{counts:?}");
        }
    }
    let valid = rows.iter().filter(|r| r.valid).count();
    assert!(valid * 5 > rows.len() * 2 && valid * 5 < rows.len() * 3);
}
