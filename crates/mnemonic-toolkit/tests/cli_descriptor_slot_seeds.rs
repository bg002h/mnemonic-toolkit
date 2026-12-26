//! Descriptor mode takes a seed in each form that template mode takes, and a
//! path beside each of them where the descriptor has no path of its own.
//! Published test phrases only.

use assert_cmd::Command;

const PHRASE: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const ENTROPY: &str = "7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f";
/// The master fingerprint of the seed.
const FINGERPRINT: &str = "b8688df1";
/// A shape with a path of its own, and one without.
const CANONICAL: &str = "wpkh([b8688df1/84h/0h/0h]@0/<0;1>/*)";
const BARE: &str = "wsh(pk(@0/<0;1>/*))";

fn run(args: &[&str], seed: &str) -> (i32, String, String) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .env("SEED", seed)
        .write_stdin(seed)
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

fn forms() -> [(&'static str, String); 4] {
    let first = |args: &[&str]| {
        let (code, out, err) = run(args, PHRASE);
        assert_eq!(code, 0, "{err}");
        let line = out.lines().next().unwrap();
        line.split_once(": ").map_or(line, |(_, v)| v).to_string()
    };
    [
        ("phrase", PHRASE.to_string()),
        ("entropy", ENTROPY.to_string()),
        (
            "ms1",
            first(&["convert", "--from", "phrase=-", "--to", "ms1"]),
        ),
        ("seedqr", first(&["seedqr", "encode", "--from", "phrase=-"])),
    ]
}

fn bundle(descriptor: &str, form: &str, value: &str, more: &[&str]) -> (i32, String, String) {
    let slot = format!("@0.{form}=@env:SEED");
    let mut args = vec!["bundle", "--network", "mainnet", "--descriptor", descriptor];
    args.extend(["--json", "--slot", &slot]);
    args.extend(more);
    run(&args, value)
}

#[test]
fn each_form_of_a_seed_makes_the_same_cards() {
    let path = ["--slot", "@0.path=m/48h/0h/3h/2h"];
    let fingerprint = format!("@0.fingerprint={FINGERPRINT}");
    let stated = [&path[..], &["--slot", &fingerprint]].concat();
    for (descriptor, more) in [(CANONICAL, &[][..]), (BARE, &path[..]), (BARE, &stated[..])] {
        let (code, reference, err) = bundle(descriptor, "phrase", PHRASE, more);
        assert_eq!(code, 0, "{descriptor} {more:?}: {err}");
        for (form, value) in forms() {
            let (code, out, err) = bundle(descriptor, form, &value, more);
            assert_eq!(code, 0, "{descriptor} {form} {more:?}: {err}");
            assert_eq!(out, reference, "{descriptor} {form} {more:?}");
        }
    }
}

/// `verify-bundle` takes the same slots for the cards that `bundle` made.
#[test]
fn verify_bundle_takes_the_same_slots() {
    let path = ["--slot", "@0.path=m/48h/0h/3h/2h"];
    for (form, value) in forms() {
        let (code, out, err) = bundle(BARE, form, &value, &path);
        assert_eq!(code, 0, "{form}: {err}");
        let cards: serde_json::Value = serde_json::from_str(&out).unwrap();
        let slot = format!("@0.{form}=@env:SEED");
        let mut args = vec!["verify-bundle", "--network", "mainnet"];
        args.extend(["--descriptor", BARE, "--slot", &slot]);
        args.extend(path);
        for (flag, key) in [("--ms1", "ms1"), ("--mk1", "mk1"), ("--md1", "md1")] {
            for card in strings(&cards[key]) {
                let card = if key == "ms1" { "@env:MS1" } else { card };
                args.extend([flag, card]);
            }
        }
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(&args)
            .env("SEED", &value)
            .env("MS1", strings(&cards["ms1"])[0])
            .output()
            .unwrap();
        let err = String::from_utf8(out.stderr).unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(out.status.success(), "{form}: {err}{text}");
    }
}

fn strings(v: &serde_json::Value) -> Vec<&str> {
    match v {
        serde_json::Value::String(s) => vec![s],
        serde_json::Value::Array(a) => a.iter().flat_map(strings).collect(),
        _ => vec![],
    }
}

/// What a phrase slot is refused for, every other form is refused for.
#[test]
fn a_path_or_a_fingerprint_that_contradicts_is_refused_for_every_form() {
    for (form, value) in forms() {
        // The descriptor has a path of its own: one beside the seed is a conflict.
        let path = ["--slot", "@0.path=m/84h/0h/0h"];
        let (code, out, err) = bundle(CANONICAL, form, &value, &path);
        assert_eq!((code, out.as_str()), (2, ""), "{form}: {err}");
        assert!(err.contains("pick one per slot"), "{form}: {err}");
        // The fingerprint of another seed.
        let wrong = [
            "--slot",
            "@0.path=m/48h/0h/3h/2h",
            "--slot",
            "@0.fingerprint=73c5da0a",
        ];
        let (code, out, err) = bundle(BARE, form, &value, &wrong);
        assert_eq!((code, out.as_str()), (2, ""), "{form}: {err}");
        assert!(err.contains(FINGERPRINT), "{form}: {err}");
        // Damaged: the slot is named.
        let bad = if form == "seedqr" { "123" } else { "zz" };
        let (code, out, err) = bundle(BARE, form, bad, &["--slot", "@0.path=m/48h/0h/3h/2h"]);
        assert_eq!((code, out.as_str()), (2, ""), "{form}: {err}");
    }
}

/// Template mode derives at the path of the scheme and refuses one beside a seed.
#[test]
fn a_scheme_still_refuses_a_path_beside_entropy() {
    let (code, out, err) = run(
        &[
            "bundle",
            "--network",
            "mainnet",
            "--scheme",
            "bip84",
            "--slot",
            "@0.entropy=@env:SEED",
            "--slot",
            "@0.path=m/84h/0h/5h",
        ],
        ENTROPY,
    );
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("--account"), "{err}");
}

/// `restore` takes an `--account` that says what `--origin` says.
#[test]
fn restore_takes_an_account_that_agrees_with_the_origin() {
    let restore = |more: &[&str]| {
        let args = [&["restore", "--from", "phrase=@env:SEED"][..], more].concat();
        run(&args, PHRASE)
    };
    let origin = ["--origin", "m/84h/0h/5h"];
    let (code, reference, err) = restore(&origin);
    assert_eq!(code, 0, "{err}");
    for scheme in [&[][..], &["--scheme", "bip84"]] {
        let (code, out, err) = restore(&[&origin[..], &["--account", "5"], scheme].concat());
        assert_eq!(code, 0, "{err}");
        assert_eq!(out, reference);
        let (code, out, err) = restore(&[&origin[..], &["--account", "4"], scheme].concat());
        assert_eq!((code, out.as_str()), (64, ""), "{err}");
        assert!(err.contains("drop --account or drop --origin"), "{err}");
    }
    // A path that ends before the account, or below it, names no account.
    for short in ["m/84h/0h", "m/84h/0h/5h/5"] {
        let (code, out, err) = restore(&["--origin", short, "--scheme", "bip84", "--account", "5"]);
        assert_eq!((code, out.as_str()), (64, ""), "{short}: {err}");
    }
}
