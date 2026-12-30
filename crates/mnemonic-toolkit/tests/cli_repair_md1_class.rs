//! The note on what is on stdout, for an md1 card with public keys.
//!
//! `repair --md1` called every card "a keyless descriptor template (no keys)".
//! A card with keys shows the whole wallet history to whoever reads it; the
//! text is the one `md repair` prints for the same card.

#![allow(missing_docs)]

use assert_cmd::Command;
use serde_json::Value;

/// The bip84 descriptor card of the published test words (public keys).
const KEYED: [&str; 3] = [
    "md1plmxzssqyq802gggqpsq95peutks2x4zsqqqqqqy55aq4vsmnhy4s6j40htjz6gcz6k",
    "md1plmxzss9cn5j59s3jnsrcrhnlagpftrf9apnc3m9fy8uqfc85cha4nc5ht24nzp7mkm",
    "md1plmxzssgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xc94ng595puywp4",
];
const WATCH_ONLY: &str = "note: stdout is watch-only — public keys only, cannot spend";
const KEYLESS: &str = "note: stdout is a keyless descriptor template (no keys)";
const MAYBE: &str = "note: stdout may carry public keys";

fn mnemonic(args: &[&str]) -> (String, String, i32) {
    let a = Command::cargo_bin("mnemonic").unwrap().args(args).assert();
    let o = a.get_output();
    (
        String::from_utf8(o.stdout.clone()).unwrap(),
        String::from_utf8(o.stderr.clone()).unwrap(),
        o.status.code().unwrap(),
    )
}

/// A keyless card of two keys, in one or more strings.
fn keyless() -> Vec<String> {
    let desc = "wsh(sortedmulti(2,[73c5da0a/87'/0'/0']xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM/<0;1>/*,[b8688df1/87'/0'/0']xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9/<0;1>/*))";
    let args = [
        "bundle",
        "--network",
        "mainnet",
        "--json",
        "--descriptor",
        desc,
    ];
    let (out, err, code) = mnemonic(&[&args[..], &["--md1-form", "template"]].concat());
    assert_eq!(code, 0, "{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let chunks = v["md1"].as_array().unwrap().iter();
    chunks.map(|c| c.as_str().unwrap().to_string()).collect()
}

/// `s` with its character `i` changed, or left out.
fn damage(s: &str, i: usize, drop: bool) -> String {
    let mut c: Vec<char> = s.chars().collect();
    if drop {
        c.remove(i);
    } else {
        c[i] = if c[i] == 'q' { 'p' } else { 'q' };
    }
    c.into_iter().collect()
}

fn repair(strings: &[String], more: &[&str]) -> (String, i32) {
    let mut args = vec!["repair"];
    for s in strings {
        args.extend(["--md1", s]);
    }
    args.extend(more);
    let (_, err, code) = mnemonic(&args);
    (err, code)
}

fn assert_note(what: &str, err: &str, want: &str) {
    for note in [WATCH_ONLY, KEYLESS, MAYBE] {
        assert_eq!(err.contains(note), note == want, "{what}: {err}");
    }
}

#[test]
fn repair_names_a_card_with_keys_as_watch_only() {
    for (strings, want, want_one) in [
        (KEYED.map(String::from).to_vec(), WATCH_ONLY, MAYBE),
        (keyless(), KEYLESS, KEYLESS),
    ] {
        let (err, code) = repair(&strings, &[]);
        assert_eq!(code, 0, "{err}");
        assert_note("whole", &err, want);

        let mut wrong = strings.clone();
        wrong[0] = damage(&wrong[0], 20, false);
        let (err, code) = repair(&wrong, &[]);
        assert_ne!(code, 0, "{err}");
        assert_note("corrected", &err, want);

        let mut short = strings.clone();
        short[0] = damage(&short[0], 20, true);
        let (err, code) = repair(&short, &["--max-indel", "1"]);
        assert_ne!(code, 0, "{err}");
        // Only the string that was short is printed: one of three, and the
        // whole of the keyless card.
        assert_note("one character short", &err, want_one);
    }
}

/// A part of a card does not tell whether the card has keys.
#[test]
fn repair_of_a_part_of_a_card_says_that_it_may_carry_keys() {
    let (err, _) = repair(&[KEYED[1].to_string()], &[]);
    assert_note("one string of three", &err, MAYBE);
    let (err, code) = repair(&[damage(KEYED[1], 20, false)], &[]);
    assert_eq!(code, 16, "{err}");
    assert_note("one string of three, corrected", &err, MAYBE);
}

#[test]
fn inspect_names_a_card_with_keys_as_watch_only() {
    let keyless = keyless();
    let keyless: Vec<&str> = keyless.iter().map(String::as_str).collect();
    for (strings, want) in [(&KEYED[..], WATCH_ONLY), (&keyless[..], KEYLESS)] {
        let mut args = vec!["inspect"];
        for s in strings {
            args.extend(["--md1", s]);
        }
        let (_, err, _) = mnemonic(&args);
        assert_note("inspect", &err, want);
    }
}
