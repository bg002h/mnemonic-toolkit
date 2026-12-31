//! `mtl` can stand in the data of a string. With that `l` typed as `1`, the string
//! still reads as one.

use assert_cmd::Command;
use bitcoin::hex::DisplayHex;
use bitcoin::{ScriptBuf, Transaction};

mod common;
use common::exit::{INVALID, OK, REPAIRED};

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

fn strings(tx: &Transaction) -> String {
    let bytes = bitcoin::consensus::serialize(tx);
    mt_codec::string_layer::pipeline::encode(&bytes, &tx.compute_wtxid().to_string())
        .unwrap()
        .join("\n")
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

/// The first `payment_of(n)`, from 90,000 up, with a string that is not the first of
/// its set and has `mtl` behind its 11th character: the hex, the strings, the number
/// of that string and the index of the `mtl` in it.
fn set() -> (String, Vec<String>, usize, usize) {
    for n in 90_000..95_000 {
        let tx = payment_of(n);
        let set: Vec<String> = strings(&tx).lines().map(str::to_string).collect();
        for (i, s) in set.iter().enumerate().skip(1) {
            if let Some(at) = s[11..].find("mtl") {
                return (hex(&tx), set, i, at + 11);
            }
        }
    }
    panic!("no set below 95,000 has `mtl` in its data");
}

/// `s` with the character at `at` replaced by `c`.
fn with(s: &str, at: usize, c: char) -> String {
    let mut chars: Vec<char> = s.chars().collect();
    chars[at] = c;
    chars.into_iter().collect()
}

/// `s` with each of the characters at `at` replaced by `q`, or by `p` where `q` stands.
fn wrong(s: &str, at: &[usize]) -> String {
    at.iter().fold(s.to_string(), |s, &i| {
        let c = if s.chars().nth(i) == Some('q') {
            'p'
        } else {
            'q'
        };
        with(&s, i, c)
    })
}

fn one_a_line(set: &[String]) -> String {
    set.join("\n")
}

fn one_line(set: &[String]) -> String {
    set.concat()
}

/// The first string whole and the others without their first 11 characters.
fn elided(set: &[String]) -> String {
    let mut lines = vec![set[0].clone()];
    lines.extend(set[1..].iter().map(|s| s[11..].to_string()));
    lines.join("\n")
}

const FORMS: [fn(&[String]) -> String; 3] = [one_a_line, one_line, elided];

/// `decode` gives the hex with the exit code `code`, `inspect` and `verify` that code.
fn reads(input: &str, want: &str, code: i32) {
    let (out, err, got) = run(&["decode"], None, input.as_bytes());
    assert_eq!(got, Some(code), "decode: {err}");
    assert_eq!(out.trim(), want, "{err}");
    for verb in ["inspect", "verify"] {
        let (_, err, got) = run(&[verb], None, input.as_bytes());
        assert_eq!(got, Some(code), "{verb}: {err}");
    }
}

/// The set, with the `mtl` in its data typed as `mt1`.
fn misread() -> (String, Vec<String>, usize) {
    let (raw, mut set, i, at) = set();
    set[i] = with(&set[i], at + 2, '1');
    (raw, set, i)
}

#[test]
fn an_l_typed_as_1_in_the_data_does_not_cut_a_string() {
    let (raw, set, _) = misread();
    for form in FORMS {
        reads(&form(&set), &raw, OK);
    }
}

#[test]
fn nor_with_three_more_wrong_characters() {
    let (raw, mut set, i) = misread();
    set[i] = wrong(&set[i], &[20, 40, 60]);
    for form in FORMS {
        reads(&form(&set), &raw, REPAIRED);
    }
}

#[test]
fn nor_with_the_separator_misread_too() {
    let (raw, mut set, i) = misread();
    set[i] = with(&set[i], 2, 'l');
    reads(&one_a_line(&set), &raw, OK);
}

#[test]
fn the_prefix_is_found_behind_a_misread_separator() {
    let (raw, mut set, _) = misread();
    set[0] = with(&set[0], 2, 'l');
    reads(&elided(&set), &raw, OK);
}

#[test]
fn two_strings_in_one_line_are_two_still() {
    let (raw, mut set, _, _) = set();
    let (out, err, code) = run(&["decode"], None, one_line(&set).as_bytes());
    assert_eq!(code, Some(OK), "{err}");
    assert_eq!(out.trim(), raw);
    set[1] = wrong(&set[1], &[20, 25, 30, 40, 50, 60]);
    let (out, err, code) = run(&["decode"], None, one_line(&set).as_bytes());
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(out.is_empty(), "{out}");
    let says = "string 2 could not be read: more than 4 characters differ from what was engraved";
    assert!(flat(&err).contains(says), "{err}");
}
