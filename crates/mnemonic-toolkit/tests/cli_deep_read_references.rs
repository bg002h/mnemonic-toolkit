//! What a person gives to compare with must be compared as what it is: a zpub is
//! the xpub it encodes, a wordlist makes another seed from the same entropy, and
//! the origin of a key is its master fingerprint and its path.

use assert_cmd::Command;

const SEED: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
/// BIP-84 "Test vectors": Account 0, `xpub` of the seed above.
const BIP84_ZPUB: &str = "zpub6rFR7y4Q2AijBEqTUquhVz398htDFrtymD9xYYfG1m4wAcvPhXNfE3EfH1r1ADqtfSdVCToUG868RvUUkgDKf31mGDtKsAYz2oz2AGutZYs";
const X0: &str = "tpubDDuXvjq5jan2D61HJDa31HeizPJdArvkNnax3csWXAmrggizBTFT5opWe81xufQv33vJUbzYaCEtPA3qJQY9hvQrMFckTU7zKvB3wHAnLHe";
const X1: &str = "tpubDDuXvjq5jan2ETxCozkpMQJ356YTAWA9cwom3XpZ5eNYhPbTUCiDjVTbpPZSKkoHXVy8jSDKHQhbcpg9fKo3sq62vNxYheTNr99mh3rfrjH";

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .env("SEED", SEED)
        .env("OTHER", "x")
        .env("ENTROPY", "00000000000000000000000000000000")
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn expect_xpub_takes_the_zpub_that_bip84_publishes() {
    let common = [
        "restore",
        "--from",
        "phrase=@env:SEED",
        "--network",
        "mainnet",
    ];
    let given = ["--scheme", "bip84", "--expect-xpub", BIP84_ZPUB];
    let (code, _, err) = run(&[&common[..], &given].concat());
    assert_eq!(code, Some(0), "{err}");
    // Another account's key is still a mismatch, shown as it was typed.
    let (code, _, err) = run(&[&common[..], &given, &["--account", "1"]].concat());
    assert_eq!(code, Some(1), "{err}");
    assert!(err.contains(&format!("expected {BIP84_ZPUB}")), "{err}");
}

#[test]
fn restore_does_not_drop_the_language_of_an_entropy_backup() {
    let (code, out, err) = run(&[
        "restore",
        "--from",
        "entropy=@env:ENTROPY",
        "--language",
        "french",
        "--scheme",
        "bip84",
        "--network",
        "mainnet",
    ]);
    assert_eq!(code, Some(64), "{out}{err}");
    assert!(out.is_empty(), "{out}");
    assert!(
        err.contains("mnemonic convert --from entropy=- --to phrase --language french"),
        "{err}"
    );
}

/// The slot's fingerprint beside a seed is a check of that seed (and of the
/// passphrase): `bundle` and `verify-bundle` refuse one that is another seed's.
#[test]
fn a_fingerprint_beside_a_seed_must_be_that_seeds() {
    let build = |fingerprint: &str, extra: &[&str]| {
        let stated = format!("@0.fingerprint={fingerprint}");
        let mut args = vec![
            "bundle",
            "--network",
            "signet",
            "--descriptor",
            "wsh(and_v(v:pk(@0/<0;1>/*),older(10)))",
            "--slot",
            "@0.phrase=@env:SEED",
            "--slot",
            &stated,
            "--slot",
            "@0.path=m/48'/1'/0'/2'",
        ];
        args.extend(extra);
        run(&args)
    };
    let (code, good, err) = build("73c5da0a", &[]);
    assert_eq!(code, Some(0), "{err}");
    for (fingerprint, extra) in [
        ("deadbeef", vec![]),
        ("73c5da0a", vec!["--passphrase", "@env:OTHER"]),
    ] {
        let (code, out, err) = build(fingerprint, &extra);
        assert_eq!(code, Some(2), "{err}");
        assert!(out.is_empty(), "{out}");
        assert!(
            err.contains(&format!("@0.fingerprint specifies {fingerprint}")),
            "{err}"
        );
    }
    let mut args = vec![
        "verify-bundle",
        "--network",
        "signet",
        "--descriptor",
        "wsh(and_v(v:pk(@0/<0;1>/*),older(10)))",
        "--slot",
        "@0.phrase=@env:SEED",
        "--slot",
        "@0.fingerprint=deadbeef",
        "--slot",
        "@0.path=m/48'/1'/0'/2'",
    ];
    for card in good.lines() {
        match card.get(..3) {
            Some("md1") => args.extend(["--md1", card]),
            Some("mk1") => args.extend(["--mk1", card]),
            _ => {}
        }
    }
    let (code, out, err) = run(&args);
    assert_eq!(code, Some(2), "{out}{err}");
    assert!(err.contains("@0.fingerprint specifies deadbeef"), "{err}");
}

/// The spelling a refusal tells the reader to use is one the parser takes.
#[test]
fn the_language_a_refusal_names_is_accepted() {
    let bundle = |slot: &str, language: &str, ms1: &str| {
        Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["bundle", "--network", "signet", "--scheme", "bip84"])
            .args(["--slot", slot, "--language", language])
            .env("ENTROPY", "00000000000000000000000000000000")
            .env("MS1", ms1)
            .output()
            .unwrap()
    };
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    for language in ["simplifiedchinese", "traditionalchinese", "czech"] {
        let made = bundle("@0.entropy=@env:ENTROPY", language, "");
        let made = text(made.stdout);
        let ms1 = made.lines().find(|l| l.starts_with("ms1")).unwrap();
        let refused = bundle("@0.ms1=@env:MS1", "english", ms1);
        assert_eq!(refused.status.code(), Some(2));
        let err = text(refused.stderr);
        let told = err.split("use --language ").nth(1).unwrap();
        let told = told.split_whitespace().next().unwrap();
        let again = bundle("@0.ms1=@env:MS1", told, ms1);
        assert_eq!(again.status.code(), Some(0), "{told}");
        assert_eq!(text(again.stdout), made);
    }
}

/// The md1 strings of a 2-of-2 whose `@1` states `fingerprint`, with the mk1
/// strings of both keys.
fn cards(fingerprint: &str) -> (Vec<String>, Vec<String>) {
    let fp1 = format!("@1.fingerprint={fingerprint}");
    let (x0, x1) = (format!("@0.xpub={X0}"), format!("@1.xpub={X1}"));
    let mut args = vec!["bundle"];
    args.extend(slots(&x0, &x1, &fp1));
    let (code, out, err) = run(&args);
    assert_eq!(code, Some(0), "{err}");
    let strings = |hrp: &str| -> Vec<String> {
        out.lines()
            .filter(|l| l.starts_with(hrp))
            .map(String::from)
            .collect()
    };
    (strings("md1"), strings("mk1"))
}

fn slots<'a>(x0: &'a str, x1: &'a str, fp1: &'a str) -> Vec<&'a str> {
    vec![
        "--network",
        "signet",
        "--scheme",
        "wsh-sortedmulti",
        "--threshold",
        "2",
        "--slot",
        x0,
        "--slot",
        "@0.fingerprint=73c5da0a",
        "--slot",
        "@0.path=m/48'/1'/0'/2'",
        "--slot",
        x1,
        "--slot",
        fp1,
        "--slot",
        "@1.path=m/48'/1'/0'/2'",
    ]
}

#[test]
fn verify_bundle_compares_the_master_fingerprints_of_the_md1() {
    let (good_md1, mk1) = cards("b8688df1");
    let (bad_md1, _) = cards("deadbeef");
    let verify = |md1: &[String]| {
        let (x0, x1) = (format!("@0.xpub={X0}"), format!("@1.xpub={X1}"));
        let mut args = vec!["verify-bundle"];
        args.extend(slots(&x0, &x1, "@1.fingerprint=b8688df1"));
        for s in md1 {
            args.extend(["--md1", s]);
        }
        for s in &mk1 {
            args.extend(["--mk1", s]);
        }
        run(&args)
    };
    let (code, out, _) = verify(&good_md1);
    assert_eq!(code, Some(0), "{out}");
    let (code, out, _) = verify(&bad_md1);
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("md1_origin_match: fail") && out.contains("deadbeef"),
        "{out}"
    );
}
