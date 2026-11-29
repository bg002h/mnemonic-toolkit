//! The pin test of design/SPEC_repair_move.md §1.2 (T1 whole-diff review r1
//! I2): `mt`'s own table of argv spellings, `argv_spellings` in mt-cli's
//! `tests/common/mod.rs`, included from `vendor/` so it is the table at the
//! pinned rev and moves with the pin.
//!
//! - Every `classified` row (mt1 and transaction spellings alike) is refused
//!   on every toolkit verb (8).
//! - Every other row is answered without its value: the toolkit's redacted
//!   clap error (64), or on the HRP-routing verbs `UnknownHrp`'s 2 or §3.2
//!   item 8's 8 for an `mt1` prefix, or `decode-address`'s 2 for a rejected
//!   input value.
//! - No 16-symbol window of any row reaches stdout or stderr.
//! - The table's controls are not refused on the verbs that route nothing by
//!   HRP (on the four that do, §3.2 item 8 refuses an `mt1` prefix of any
//!   length, a stated difference, mt-3).
//!
//! Public vectors only (the corpus's `even` vector and `p5_base.json`).

#[path = "../../../vendor/mt-cli/tests/common/mod.rs"]
mod mt_common;

use assert_cmd::Command;
use mt_common::argv_spellings::{bearer, controls, leaks};

const INVALID: i32 = 2;
const REFUSED: i32 = 8;
const USAGE: i32 = 64;

/// The verbs, each with what it needs before a positional.
fn verbs() -> Vec<(Vec<&'static str>, bool)> {
    vec![
        (vec!["repair"], true),
        (vec!["inspect"], true),
        (vec!["verify-bundle", "--network", "mainnet"], true),
        (vec!["xpub-search"], true),
        (vec!["convert"], false),
        (vec!["bundle"], false),
        (vec!["decode-address"], false),
        (vec!["word-card"], false),
        (vec!["export-wallet"], false),
        (vec!["import-wallet"], false),
    ]
}

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .write_stdin("")
        .output()
        .unwrap();
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

#[test]
fn mt_argv_spellings_on_every_verb() {
    let mut failures = Vec::new();
    for row in bearer() {
        for (verb, routing) in verbs() {
            let mut a = verb.clone();
            a.push(&row.token);
            let (code, out, err) = run(&a);
            if leaks(&row.token, &err) || leaks(&row.token, &out) {
                failures.push(format!("{} on {verb:?}: echoed (exit {code:?})", row.name));
                continue;
            }
            // Unclassified rows: the redacted clap error (64), or on the
            // HRP-routing verbs `UnknownHrp` (2) or §3.2 item 8's refusal of
            // an `mt1` prefix at any length (8, a stated difference, mt-3).
            let ok = if row.classified {
                code == Some(REFUSED)
            } else {
                code == Some(USAGE)
                    || (routing && (code == Some(INVALID) || code == Some(REFUSED)))
                    // `decode-address` takes its positional as the input
                    // value: a rejected input value is 2 (exit-code
                    // decision 2), and the value is not shown.
                    || (verb[0] == "decode-address" && code == Some(INVALID))
            };
            if !ok {
                failures.push(format!(
                    "{} (classified {}) on {verb:?}: exit {code:?}\n{err}",
                    row.name, row.classified
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn mt_argv_controls_are_not_refused() {
    for c in controls() {
        for (verb, routing) in verbs() {
            if routing {
                continue;
            }
            let mut a = verb.clone();
            a.push(&c);
            let (code, _, err) = run(&a);
            assert_ne!(code, Some(REFUSED), "{c:?} on {verb:?}: {err}");
        }
    }
}
