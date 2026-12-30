//! Cards made before md-codec 0.52.0 whose tree its writers now refuse are
//! still read (`tk-md052-verify-bundle-existing-combinator-sortedmulti`,
//! `tk-md052-word-card-decode-untyped`, `tk-md052-word-card-from-untyped`), and
//! the preset that made one makes a card that restores
//! (`tk-md052-tiered-recovery-preset`).
//!
//! FIXTURES, made with mnemonic-toolkit 0.113.1 on md-codec 0.51.0 (the codec of
//! md-cli 0.25.0; that program's own text parser refuses both trees):
//! - `fixtures/old_cards/tiered-recovery-0.113.1.descriptor`: `build-descriptor
//!   --scheme tiered-recovery` over `KEYS`, 2 of 2, `--older 1000`, 2 of 2;
//! - `fixtures/old_cards/tiered-recovery-0.113.1.json`: `bundle --json
//!   --no-engraving-card` of it;
//! - `OR_B_CARD`: `wsh(or_b(pk(@0),pk(@1)))`, a template card; `OR_B_WORDS`: its
//!   words by the same toolkit.
//!
//! The md1 strings in the JSON were made again for field 0x06 (no program reads
//! the earlier field); the tree on the card is the one of 0.113.1.

#![allow(missing_docs)]

use assert_cmd::Command;
use serde_json::Value;

const OLD_BUNDLE: &str = "tests/fixtures/old_cards/tiered-recovery-0.113.1.json";
const OLD_DESCRIPTOR: &str = include_str!("fixtures/old_cards/tiered-recovery-0.113.1.descriptor");
const OR_B_CARD: &str = "md1p6dw7sqq9p8rj5kwl9he470qqxp93g2s6548l4cuyzje5";
const OR_B_WORDS: &str = "advice about remain gas exotic then swallow abandon abandon abandon \
     abandon anxiety organ news guess toss viable wheat abandon gauge rally between cupboard \
     voyage aware dragon physical usual sunset";

/// Account keys at m/87'/0'/0' of four published test phrases.
const KEYS: [&str; 4] = [
    "[73c5da0a/87'/0'/0']xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM",
    "[b8688df1/87'/0'/0']xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9",
    "[28645006/87'/0'/0']xpub6DB7HNqw6CZojxN85NuFTPWZhi2FagSnexPS1rv3nYQhngkmdHgb7iebYvTFmFKKDA3ozf5yezDsCH6cXAw3WZijviSZtZC2hjHn2uazz4z",
    "[3f635a63/87'/0'/0']xpub6DVvJu3xFotP7byMCoCa9B5EmDcCo9Yznz7kuEogMemnYTMumxxCnXhk1pfJZHPuoX79HbjaeAgnUVvf4kdrsRCyCeWEaA1ScWhHa75ENr8",
];

fn run(args: &[&str], stdin: &str) -> (String, String, i32) {
    let a = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .write_stdin(stdin)
        .assert();
    let o = a.get_output();
    (
        String::from_utf8(o.stdout.clone()).unwrap(),
        String::from_utf8(o.stderr.clone()).unwrap(),
        o.status.code().unwrap(),
    )
}

fn old_md1() -> Vec<String> {
    let v: Value = serde_json::from_str(include_str!(
        "fixtures/old_cards/tiered-recovery-0.113.1.json"
    ))
    .unwrap();
    v["md1"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_string())
        .collect()
}

/// The backup of a wallet that `bundle` no longer writes a card for still
/// checks out, and a changed card still does not.
#[test]
fn verify_bundle_reads_a_backup_of_the_old_preset() {
    let descriptor = OLD_DESCRIPTOR.trim();
    let base = ["verify-bundle", "--network", "mainnet"];
    let (out, err, code) = run(
        &[
            &base[..],
            &["--descriptor", descriptor, "--bundle-json", OLD_BUNDLE],
        ]
        .concat(),
        "",
    );
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("result: ok"), "{out}");

    // Another timelock is another wallet.
    let other = descriptor
        .split('#')
        .next()
        .unwrap()
        .replace("older(1000)", "older(1001)");
    let (out, err, code) = run(
        &[
            &base[..],
            &["--descriptor", &other, "--bundle-json", OLD_BUNDLE],
        ]
        .concat(),
        "",
    );
    assert_eq!(code, 1, "{out}{err}");
    assert!(out.contains("result: mismatch"), "{out}");
}

/// A word card is made of each old card, and its words give the card back.
#[test]
fn word_card_round_trips_old_cards_the_writers_refuse() {
    for card in [vec![OR_B_CARD.to_string()], old_md1()] {
        let mut args = vec!["word-card", "--json"];
        for c in &card {
            args.extend(["--from", c]);
        }
        let (out, err, code) = run(&args, "");
        assert_eq!(code, 0, "{err}");
        let v: Value = serde_json::from_str(&out).unwrap();
        let words: Vec<&str> = v["cards"][0]["words"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w.as_str().unwrap())
            .collect();
        let words = words.join(" ");
        if card.len() == 1 {
            assert_eq!(words, OR_B_WORDS);
        }
        let (out, err, code) = run(&["word-card", "--decode", "--json", "-"], &words);
        assert_eq!(code, 0, "{err}");
        let v: Value = serde_json::from_str(&out).unwrap();
        let back: Vec<&str> = v["recovered"]["mstring"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap())
            .collect();
        // One string comes back in the chunked form; the card is the same.
        let card: Vec<&str> = card.iter().map(String::as_str).collect();
        if card.len() > 1 {
            assert_eq!(back, card);
        }
        let read = |c: &[&str]| run(&[&["inspect"], c].concat(), "").0;
        assert_eq!(template_line(&read(&back)), template_line(&read(&card)));
    }
}

fn template_line(inspected: &str) -> String {
    inspected
        .lines()
        .find(|l| l.trim_start().starts_with("template:"))
        .unwrap_or_else(|| panic!("no template: {inspected}"))
        .to_string()
}

/// `tiered-recovery` gives a wallet Bitcoin Core takes, `bundle` backs up and
/// `restore --md1` rebuilds. The addresses are Bitcoin Core 31.1's.
#[test]
fn tiered_recovery_preset_is_backed_up_and_restored() {
    const CORE: [&str; 3] = [
        "bc1q3fwfpprqnh4mdp40ckgvahmqdjz9qwjmv23gnwl4murdgtuwjr3sqm7fwk",
        "bc1qq35pl9uvn996003p0kysjhjz5vzr953yprfkwlvzhkh7y3et9n9scj0xt7",
        "bc1q6eppmvjtlvlsawpzdxskga3ku69afgl9q6hv4jm20avc85y0wlzscnrwg5",
    ];
    let (descriptor, err, code) = run(
        &[
            "build-descriptor",
            "--scheme",
            "tiered-recovery",
            "--network",
            "mainnet",
            "--format",
            "descriptor",
            "--threshold",
            "2",
            "--older",
            "1000",
            "--recovery-threshold",
            "2",
            "--key",
            KEYS[0],
            "--key",
            KEYS[1],
            "--recovery-key",
            KEYS[2],
            "--recovery-key",
            KEYS[3],
        ],
        "",
    );
    assert_eq!(code, 0, "{err}");
    let (out, err, code) = run(
        &[
            "bundle",
            "--network",
            "mainnet",
            "--json",
            "--no-engraving-card",
            "--descriptor",
            descriptor.trim(),
        ],
        "",
    );
    assert_eq!(code, 0, "{err}");
    assert!(!err.contains("cannot reconstruct"), "{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let mut args = vec!["restore", "--network", "mainnet", "--count", "3"];
    for c in v["md1"].as_array().unwrap() {
        args.extend(["--md1", c.as_str().unwrap()]);
    }
    let (out, err, code) = run(&args, "");
    assert_eq!(code, 0, "{err}");
    let shown: Vec<&str> = out
        .lines()
        .filter_map(|l| l.trim().strip_prefix("first recv: "))
        .collect();
    assert_eq!(shown, CORE);
}
