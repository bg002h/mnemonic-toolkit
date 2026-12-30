//! `mnemonic` reads key cards (`mk1`) whose path is in the short form.
//!
//! No `mnemonic` command writes such a card, so the cards here are fixed strings,
//! all from published test phrases on the test network. `SHORT` and `LONG` are
//! card 1 of the 2-of-3 set at `m/48'/1'/1'/2'` of the short-path spec (path bytes
//! `35 01` against the written-out path). `BUNDLE_SHORT` is the key card that
//! `bundle` makes of `abandon ... about` (bip86, account 1), made again by
//! mk-codec with `short_path` set.

use assert_cmd::Command;
use std::process::Output;

const SHORT: [&str; 2] = [
    "mk1ppf0gjpqp3eutks2x5qsgdv8eat9julfecdn7k23zsqzp08rxv5j2x8wj78337c4h6uca4dfkqn4rp8dqu9s9deyh39kzd300utqrhpt28qp",
    "mk1ppf0gjppq3qjhtke63865crkay8cyg828daxw9l3k2hq009tstn5h5f9syxenl94d5a9t36",
];
const LONG: [&str; 3] = [
    "mk1ppdjdtpqp3eutks2lcztpqyqsqygrqyqsqygrqyqsqyg9qyqsqyqgdv8eat9julfecdn7k23zsqzp08rxv5j2x8wj783sulajaa2ngku9phu",
    "mk1ppdjdtpplv2mawvw6k5mqf63snkswzczkujtcjmpq3qjhtke63865crkay8cyg828daxw9l3k2hq009tstnkex4m4qvw2jcmcfsyjz53c",
    "mk1ppdjdtpzz2xyuuhecs2ladfgmq",
];
const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const BUNDLE_LONG: [&str; 2] = [
    "mk1ppqsgrpqpcqs7wpdfpeutks2lcpadqyqsqygrqyqsqygrqyqsqyqgdv8elsp05dm6h7tqz3lh95nsuc3enmmd3kfqkxzqujjvsfa493ad63l",
    "mk1ppqsgrpp68adzp45lyyv307c0eummasrsyls2y5kequrm56vuc8sc98u8mxrqazuqaln7xx2gktqr828dwkqgyphkqayskwy4rhzydqs2",
];
const BUNDLE_SHORT: [&str; 2] = [
    "mk1ppwh40pqpcqs7wpdfpeutks2xsqsgdv8elsp05dm6h7tqz3lh95nsuc3enmmd3kfqkxzp5066yrtf7ggezlaslnehhmqxjnyyz88z63kfg0m",
    "mk1ppwh40ppsyls2y5kequrm56vuc8sc98u8mxrqazuqaln7xx2gktqr828dwk8t6huvunjm3fus0uhujf",
];

fn run(args: &[&str]) -> Output {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// `mnemonic inspect` of one key card.
fn inspect(card: &[&str]) -> Output {
    let mut args = vec!["inspect"];
    for s in card {
        args.extend(["--mk1", s]);
    }
    run(&args)
}

#[test]
fn toolkit_reads_short() {
    let short = inspect(&SHORT);
    let long = inspect(&LONG);
    let err = text(&short.stderr);
    assert_eq!(short.status.code(), Some(0), "stderr: {err}");
    assert_eq!(long.status.code(), Some(0), "{}", text(&long.stderr));
    let out = text(&short.stdout);
    assert!(out.contains("origin_path: m/48'/1'/1'/2'"), "{out}");
    assert_eq!(out, text(&long.stdout));
    assert_eq!(err, text(&long.stderr));
}

#[test]
fn toolkit_word_card_keeps_form() {
    let card = SHORT.join(" ");
    let o = run(&["word-card", "--from", &card, "--json"]);
    assert_eq!(o.status.code(), Some(0), "stderr: {}", text(&o.stderr));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let words: Vec<&str> = v["cards"][0]["words"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap())
        .collect();
    assert_eq!(words.len(), 84, "{v}");

    let mut args = vec!["word-card", "--decode"];
    args.extend(&words);
    let o = run(&args);
    assert_eq!(o.status.code(), Some(0), "stderr: {}", text(&o.stderr));
    let out = text(&o.stdout);
    let mk1: Vec<&str> = out
        .lines()
        .filter_map(|l| l.strip_prefix("mk1: "))
        .collect();
    assert_eq!(mk1, SHORT, "{out}");
}

#[test]
fn toolkit_verify_bundle_short() {
    let slot = format!("@0.phrase={PHRASE}");
    let wallet = [
        "--network",
        "testnet",
        "--template",
        "bip86",
        "--account",
        "1",
    ];
    let mut args = vec!["--allow-argv-secret", "bundle"];
    args.extend(wallet);
    args.extend(["--slot", &slot, "--json"]);
    let o = run(&args);
    assert_eq!(o.status.code(), Some(0), "stderr: {}", text(&o.stderr));
    let bundle: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let strings = |key: &str| -> Vec<String> {
        bundle[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().to_string())
            .collect()
    };
    // The short card below is this card, made again.
    assert_eq!(strings("mk1"), BUNDLE_LONG, "{bundle}");
    let ms1 = strings("ms1");
    let md1 = strings("md1");

    let verify = |mk1: &[&str]| -> Output {
        let mut args = vec!["--allow-argv-secret", "verify-bundle"];
        args.extend(wallet);
        args.extend(["--slot", &slot, "--ms1", &ms1[0], "--mk1"]);
        args.extend(mk1);
        for s in &md1 {
            args.extend(["--md1", s]);
        }
        run(&args)
    };
    let short = verify(&BUNDLE_SHORT);
    let out = text(&short.stdout);
    assert!(
        out.lines().any(|l| l == "result: ok"),
        "{out}{}",
        text(&short.stderr)
    );
    assert_eq!(short.status.code(), Some(0), "{out}");
    let rows: Vec<&str> = out.lines().filter(|l| l.starts_with("mk1_")).collect();
    assert!(!rows.is_empty(), "{out}");
    for row in &rows {
        assert!(row.contains(": ok "), "{out}");
    }
    let long = verify(&BUNDLE_LONG);
    assert_eq!(out, text(&long.stdout));
}

#[test]
fn toolkit_repair_short() {
    // The character at position 17 after `mk1`, counted from 0, is a `5`.
    let at = "mk1".len() + 17;
    let mut broken = SHORT[0].to_string();
    assert_eq!(&broken[at..=at], "5");
    broken.replace_range(at..=at, "q");
    let o = run(&["repair", "--mk1", &broken, "--mk1", SHORT[1]]);
    assert_eq!(o.status.code(), Some(16), "stderr: {}", text(&o.stderr));
    let out = text(&o.stdout);
    let mk1: Vec<&str> = out.lines().filter(|l| l.starts_with("mk1")).collect();
    assert_eq!(mk1, SHORT, "{out}");
}
