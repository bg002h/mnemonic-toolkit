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

/// Batch 5/5b (SPEC_repair_move §3.2 items 2 and 4): a bearer or secret value
/// on argv is ACCEPTED with a warning, never refused for its shape (8): the
/// warning comes first, the history block follows, and nothing is echoed. A
/// `repair` call prints the repaired strings, which are its output, not an
/// echo.
fn assert_warned(args: &[&str], material: &str) {
    let (code, out, err) = run(args);
    assert_ne!(code, Some(REFUSED), "{args:?}: {err}");
    assert!(err.starts_with("warning: argument "), "{args:?}: {err}");
    assert!(
        err.contains("looks like a bearer string") || err.contains("looks like a secret"),
        "{args:?}: {err}"
    );
    assert!(
        !leaks(material, &err),
        "{args:?}: the warning echoes:\n{err}"
    );
    if args.first() != Some(&"repair") {
        assert!(!leaks(material, &out), "{args:?}: stdout echoes:\n{out}");
    }
    assert!(
        err.contains("YOUR SHELL MAY HAVE KEPT THIS COMMAND"),
        "{args:?}: the history block:\n{err}"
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
        assert_warned(&a, &material);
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
            assert_warned(&a, m);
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
            assert_warned(&a, &hex);
            let (_, _, err) = run(&a);
            assert!(err.contains("transaction"), "{a:?}: names the kind:\n{err}");
        }
    }
    // With the override too: the same warning, nothing reads it, nothing echoed.
    let (code, _, err) = run(&["inspect", &hex, "--allow-argv-secret"]);
    assert_ne!(code, Some(REFUSED), "{err}");
    assert!(err.starts_with("warning: argument 2"), "{err}");
    assert!(!leaks(&hex, &err), "{err}");
}

// ---- T1 re-review r2 ----------------------------------------------------------

/// r3 R3-I1: mt's class is 100+ hex digits whatever they decode as, so long
/// hex is refused on every flag but `verify-message --message`, whose input
/// may legitimately be long hex. 128 hex digits that begin with no
/// transaction version.
#[test]
fn long_hex_is_bearer_except_on_verify_message() {
    let hex = "deadbeef".repeat(16);
    for a in [
        vec!["compare-cost", "--descriptor", &hex],
        vec!["nostr", "--pubkey", &hex],
        vec![
            "build-descriptor",
            "--template",
            "hashlock-gated",
            "--hash",
            &hex,
        ],
    ] {
        assert_warned(&a, &hex);
    }
    let mut a = verify_message_args();
    a.push(&hex);
    let (code, _, err) = run(&a);
    assert_ne!(code, Some(REFUSED), "{a:?}: {err}");
    assert!(!err.contains("BEARER"), "{a:?}: {err}");
    assert!(!leaks(&hex, &err), "{a:?}: echoes:\n{err}");
}

/// m4 (Batch 5b): the transaction warning's channel line names no
/// `mnemonic` channel (no verb takes a transaction): it says so for the
/// verb the call ran, and names `mt encode --in FILE`, which reads one.
#[test]
fn transaction_refusal_remedy_is_verb_neutral() {
    let hex = raw_hex();
    for verb in ["repair", "verify-message", "convert"] {
        let (code, _, err) = run(&[verb, &hex]);
        assert_ne!(code, Some(REFUSED), "{verb}: {err}");
        assert!(
            err.contains(&format!("none on `mnemonic {verb}`; `mt encode --in FILE`")),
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

// ---- T1 re-review r3 ----------------------------------------------------------

fn p5() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../../vendor/mt-cli/tests/fixtures/p5_base.json"
    ))
    .unwrap()
}

fn verify_message_args() -> Vec<&'static str> {
    vec![
        "verify-message",
        "--address",
        "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq",
        "--signature",
        "AAAA",
        "--message",
    ]
}

/// The shapes R3-I1 lists, each with whether the toolkit's class names it
/// (mt's 100+ hex with `0x` stripped, plus `0X`): the transaction behind
/// `0x`/`0X`, with its first character or byte lost, and under version 0,
/// 4, 0x7fffffff and 0xffffffff (classified); with one non-hex typo, and a
/// base64 PSBT missing its first character (not classified: these reach the
/// verb, whose error must not print them).
fn r3_shapes() -> Vec<(&'static str, String, bool)> {
    let hex = raw_hex();
    let typo = {
        let mut h = hex.clone();
        h.replace_range(40..41, "g");
        h
    };
    let psbt = p5()["finalized_psbt_b64"].as_str().unwrap().to_string();
    vec![
        ("0x", format!("0x{hex}"), true),
        ("0X", format!("0X{hex}"), true),
        ("first character lost", hex[1..].to_string(), true),
        ("first byte lost", hex[2..].to_string(), true),
        ("version 0", format!("00000000{}", &hex[8..]), true),
        ("version 4", format!("04000000{}", &hex[8..]), true),
        ("version 0x7fffffff", format!("ffffff7f{}", &hex[8..]), true),
        ("version 0xffffffff", format!("ffffffff{}", &hex[8..]), true),
        ("one non-hex typo", typo, false),
        (
            "base64 PSBT, first character lost",
            psbt[1..].to_string(),
            false,
        ),
    ]
}

/// The five flags whose errors printed the value (R3-I1), by verb.
const ECHOING: &[(&str, &str)] = &[
    ("compare-cost", "--descriptor"),
    ("compare-cost", "--miniscript"),
    ("export-wallet", "--descriptor"),
    ("export-wallet", "--from-import-json"),
    ("build-descriptor", "--spec"),
];

/// R3-I1 and item 2: each shape as the value of each of the five flags,
/// spaced and inline: refused (8) when classified, and never echoed.
#[test]
fn r3_shapes_on_echoing_flags_never_echo() {
    for (verb, flag) in ECHOING {
        for (name, v, classified) in r3_shapes() {
            let inline = format!("{flag}={v}");
            for a in [vec![*verb, *flag, v.as_str()], vec![*verb, inline.as_str()]] {
                let (code, out, err) = run(&a);
                let what = format!("{verb} {flag} <{name}>");
                if classified {
                    assert_ne!(code, Some(REFUSED), "{what}: {err}");
                    assert!(err.starts_with("warning: argument "), "{what}: {err}");
                }
                assert!(!leaks(&v, &err), "{what}: stderr echoes:\n{err}");
                assert!(!leaks(&v, &out), "{what}: stdout echoes:\n{out}");
            }
        }
    }
}

/// R3-I1: `verify-message --message` is the one flag exempt from the hex
/// class (a message may be long hex), so the hex shapes reach the verb, and
/// its errors never print the value. A base64 PSBT is still refused there.
#[test]
fn r3_shapes_on_verify_message_never_echo() {
    for (name, v, _) in r3_shapes() {
        let inline = format!("--message={v}");
        let mut spaced = verify_message_args();
        spaced.push(&v);
        let mut joined = verify_message_args();
        joined.pop();
        joined.push(&inline);
        for a in [spaced, joined] {
            let (code, out, err) = run(&a);
            assert_ne!(code, Some(REFUSED), "<{name}>: {err}");
            assert!(!leaks(&v, &err), "<{name}>: stderr echoes:\n{err}");
            assert!(!leaks(&v, &out), "<{name}>: stdout echoes:\n{out}");
        }
    }
    let psbt = p5()["finalized_psbt_b64"].as_str().unwrap().to_string();
    let mut a = verify_message_args();
    a.push(&psbt);
    assert_warned(&a, &psbt);
}

/// Item 2: a dense value those five flags cannot use is named by argument
/// and length, as the dense-value rule names it.
#[test]
fn echoing_flags_name_a_dense_value_by_argument() {
    let v = "HNidP".to_string() + &"A".repeat(60);
    let n = v.chars().count();
    for (verb, flag) in ECHOING {
        let (_, _, err) = run(&[verb, flag, &v]);
        assert!(
            err.contains(&format!("the {flag} value (argument 3, {n} characters)")),
            "{verb} {flag}: {err}"
        );
        assert!(!leaks(&v, &err), "{verb} {flag}: {err}");
    }
}
