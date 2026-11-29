//! The value-shape layer judges every token (design/SPEC_repair_move.md §2.1
//! row 1, §3.2 "Which tokens" and item 2; T1 whole-diff review r1 I1, I2).
//!
//! - A value the flag-keyed guard judged PUBLIC (`--from xpub=`, `--slot
//!   @N.xpub=` or `@N.fingerprint=`, `--share xpub=`) is still judged, on the
//!   whole token and on each `=`-split part.
//! - A dash-led token that names no flag (`-mt1…`, `--mt1…`, `--ms1…`) is
//!   judged as the string it holds.
//! - A raw transaction is bearer on every verb, as in `mt`.
//!
//! Public vectors only: `mt-codec/src/test_vectors/mt1_v1.json` and the
//! BIP-93 ms1 vector the toolkit's other tests use.

use assert_cmd::Command;

const REFUSED: i32 = 8;
const USAGE: i32 = 64;

const MS1: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";

fn mnemonic() -> Command {
    Command::cargo_bin("mnemonic").unwrap()
}

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let o = mnemonic().args(args).write_stdin("").output().unwrap();
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

fn vector() -> serde_json::Value {
    let corpus: serde_json::Value = serde_json::from_str(mt_codec::VECTORS_V1_JSON).unwrap();
    corpus["vectors"][0].clone()
}

fn mt1() -> String {
    vector()["strings"][0].as_str().unwrap().to_string()
}

fn raw_hex() -> String {
    vector()["raw_hex"].as_str().unwrap().to_string()
}

/// No 16-symbol window of `material` (letters and digits, lowercased) in
/// `text`.
fn leaks(material: &str, text: &str) -> bool {
    let norm = |s: &str| {
        s.chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase()
    };
    let m: Vec<char> = norm(material).chars().collect();
    let t = norm(text);
    m.windows(16)
        .any(|w| t.contains(&w.iter().collect::<String>()))
}

fn assert_refused(args: &[&str], material: &str) {
    let (code, out, err) = run(args);
    assert_eq!(code, Some(REFUSED), "{args:?}: {err}");
    assert!(out.is_empty(), "{args:?}: nothing on stdout");
    assert!(
        !leaks(material, &err),
        "{args:?}: the refusal echoes:\n{err}"
    );
    assert!(
        err.contains("TO PURGE"),
        "{args:?}: the purge block:\n{err}"
    );
}

/// The values `argv_guard` judges public, each holding mt1 or ms1 material.
fn public_table_rows(mt1: &str) -> Vec<(Vec<String>, String)> {
    let row = |a: &[&str], m: &str| (a.iter().map(|s| s.to_string()).collect(), m.to_string());
    vec![
        row(
            &["convert", "--from", &format!("xpub={mt1}"), "--to", "mk1"],
            mt1,
        ),
        row(
            &["convert", &format!("--from=xpub={mt1}"), "--to", "mk1"],
            mt1,
        ),
        row(
            &["convert", "--from", &format!("xpub={MS1}"), "--to", "mk1"],
            MS1,
        ),
        row(&["bundle", "--slot", &format!("@0.xpub={MS1}")], MS1),
        row(&["bundle", "--slot", &format!("@0.xpub={mt1}")], mt1),
        row(&["bundle", "--slot", &format!("@0.fingerprint={mt1}")], mt1),
        row(
            &["seed-xor", "combine", "--share", &format!("xpub={mt1}")],
            mt1,
        ),
    ]
}

#[test]
fn public_table_values_are_judged() {
    let s = mt1();
    for (args, material) in public_table_rows(&s) {
        let a: Vec<&str> = args.iter().map(String::as_str).collect();
        assert_refused(&a, &material);
    }
}

#[test]
fn public_table_values_admitted_never_echo() {
    let s = mt1();
    for (mut args, material) in public_table_rows(&s) {
        args.push("--allow-argv-secret".to_string());
        let a: Vec<&str> = args.iter().map(String::as_str).collect();
        let (code, out, err) = run(&a);
        assert_ne!(code, Some(0), "{a:?}: {err}");
        assert!(
            !leaks(&material, &err) && !leaks(&material, &out),
            "{a:?}: admitted material echoed:\n{err}"
        );
        if material == s {
            assert_eq!(code, Some(USAGE), "{a:?}: mt1 without --mt1: {err}");
        }
    }
}

#[test]
fn dash_led_tokens_are_judged() {
    let s = mt1();
    let one = format!("-{s}");
    let two = format!("--{s}");
    let ms_one = format!("-{MS1}");
    let ms_two = format!("--{MS1}");
    for verb in [
        vec!["inspect"],
        vec!["repair"],
        vec!["convert"],
        vec!["bundle"],
    ] {
        for (t, m) in [
            (&one, &s),
            (&two, &s),
            (&ms_one, &MS1.to_string()),
            (&ms_two, &MS1.to_string()),
        ] {
            let mut a = verb.clone();
            a.push(t);
            assert_refused(&a, m);
        }
    }
}

#[test]
fn raw_transactions_on_argv_are_bearer() {
    let hex = raw_hex();
    let quoted = format!("\"{hex}\"");
    let joined = format!("--md1={hex}");
    for verb in [
        vec!["repair"],
        vec!["inspect"],
        vec!["verify-bundle", "--network", "mainnet"],
        vec!["decode-address"],
        vec!["convert"],
        vec!["bundle"],
    ] {
        for t in [&hex, &quoted, &joined] {
            let mut a = verb.clone();
            a.push(t);
            assert_refused(&a, &hex);
            let (_, _, err) = run(&a);
            assert!(err.contains("transaction"), "{a:?}: names the kind:\n{err}");
        }
    }
    // Admitted without `--mt1`: nothing reads it (64), nothing echoed.
    let (code, _, err) = run(&["inspect", &hex, "--allow-argv-secret"]);
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(!leaks(&hex, &err), "{err}");
}

// ---- T1 re-review r2 ----------------------------------------------------------

/// m4: long hex that is no transaction stays on its verb's own path: not
/// refused (8), no bearer sentence. 128 hex digits that do not begin with a
/// transaction version.
#[test]
fn long_hex_that_is_no_transaction_is_not_bearer() {
    let hex = "deadbeef".repeat(16);
    let rows: Vec<Vec<&str>> = vec![
        vec![
            "verify-message",
            "--address",
            "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq",
            "--signature",
            "AAAA",
            "--message",
            &hex,
        ],
        vec!["compare-cost", "--descriptor", &hex],
        vec!["nostr", "--pubkey", &hex],
        vec![
            "build-descriptor",
            "--template",
            "hashlock-gated",
            "--hash",
            &hex,
        ],
    ];
    for a in rows {
        let (code, _, err) = run(&a);
        assert_ne!(code, Some(REFUSED), "{a:?}: {err}");
        assert!(!err.contains("BEARER"), "{a:?}: {err}");
    }
}

/// m4: the transaction refusal's remedy is verb-neutral: it names no
/// `mnemonic` channel and no particular `mt` verb.
#[test]
fn transaction_refusal_remedy_is_verb_neutral() {
    let hex = raw_hex();
    for verb in ["repair", "verify-message", "convert"] {
        let (code, _, err) = run(&[verb, &hex]);
        assert_eq!(code, Some(REFUSED), "{verb}: {err}");
        assert!(!err.contains("mt encode"), "{verb}: {err}");
        assert!(
            err.contains("no mnemonic verb takes a transaction"),
            "{verb}: {err}"
        );
    }
}

/// m5: an admitted value's length in a message is the value's, not its
/// placeholder's.
#[test]
fn admitted_value_length_is_its_own() {
    let (code, _, err) = run(&["word-card", "--from", MS1, "--allow-argv-secret"]);
    assert_eq!(code, Some(2), "{err}");
    let n = MS1.chars().count();
    assert!(err.contains(&format!("({n} characters)")), "{err}");
    assert!(!err.contains(MS1), "{err}");
}
