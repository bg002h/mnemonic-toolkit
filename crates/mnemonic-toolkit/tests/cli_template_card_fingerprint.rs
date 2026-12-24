//! A template md1 that declares a master fingerprint: `restore` and
//! `verify-bundle` compare it with the seed's (passphrase included) and with
//! the key cards'.
//!
//! The words are public test words. The cards with a fingerprint are written
//! by md-cli 0.25.0 (`md encode --fingerprint`); the toolkit and the SeedHammer
//! write template cards without one.

use assert_cmd::Command;
use serde_json::Value;

const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const LEGAL: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";

/// `wpkh` m/84'/0'/0' declaring the test words' fingerprint.
const SINGLE_RIGHT: &str = "md1pqpm6jzzqqvqpdqw0za5zsjujs7ztduaaur";
/// The same, declaring deadbeef.
const SINGLE_WRONG: &str = "md1pqpm6jzzqqvqpdqm6kmamc7nr8xeffmapgl";
/// The same, declaring 00000000.
const SINGLE_ZERO: &str = "md1pqpm6jzzqqvqpdqqqqqqqqdy8gqf5y5sz52";
/// The same, declaring 1d39a522: the test words with passphrase `x`.
const SINGLE_PASS: &str = "md1pqpm6jzzqqvqpdqr5u62gsfejnccvvj2zsl";
/// The four `wpkh` cards again, with no path written (as the toolkit writes a
/// standard one): `verify-bundle` compares the path as written.
const PATHLESS_RIGHT: &str = "md1pqqgqpsq95peutks2vgc4sfmfc4ph6";
const PATHLESS_WRONG: &str = "md1pqqgqpsq95r02m0h0eru3t6k65azmk";
const PATHLESS_ZERO: &str = "md1pqqgqpsq95qqqqqqqnen420nzmxmtt";
const PATHLESS_PASS: &str = "md1pqqgqpsq95qwnnffzjzlrf4le9mxfy";
/// The SeedHammer's BIP-49 card: no fingerprint.
const DEVICE_BIP49: &str = "md1pu3hssqqyq8d3sssqrqcqqu3k7nkx2qktgv";

/// 2-of-2 at 48': `@0` the test words, `@1` legal winner.
const MULTI_RIGHT: &str = "md1pq2tvyyy4qqxppcg2z7z883w6ptwrg3hcsngv8n9xhu72r8";
const MULTI_OWN_WRONG: &str = "md1pq2tvyyy4qqxppcg2z7zdatd7alwrg3hcsag4dc9ltpyjpy";
const MULTI_OTHER_WRONG: &str = "md1pq2tvyyy4qqxppcg2z7z883w6pth4dhmhsd5t2mvtdh7y2f";
const MULTI_ZERO: &str = "md1pq2tvyyy4qqxppcg2z7zqqqqqqzqqqqqqq49lln5sk5gfhz";
/// `@0` 1d39a522 (passphrase `x`), `@1` legal winner.
const MULTI_PASS: &str = "md1pq2tvyyy4qqxppcg2z7zp6wd9ytwrg3hcsyh8cqlqqlr5ra";

const ADDR_SINGLE: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";
const ADDR_MULTI: &str = "bc1qsks3qr92vdnr80q6y9vv6h4qwlzza9w8ts2pjp74wjj6ahvud5dsc3vhxe";

const P48: &str = "m/48'/0'/0'/2'";
const MISMATCH: &str = "✗ MISMATCH";

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn mn(args: &[String]) -> Out {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(args)
        .output()
        .unwrap();
    Out {
        code: out.status.code().unwrap(),
        stdout: String::from_utf8(out.stdout).unwrap(),
        stderr: String::from_utf8(out.stderr).unwrap(),
    }
}

fn s(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| a.to_string()).collect()
}

fn with(base: &[String], extra: &[&str]) -> Vec<String> {
    let mut v = base.to_vec();
    v.extend(s(extra));
    v
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

fn flags(name: &str, cards: &[String]) -> Vec<String> {
    cards
        .iter()
        .flat_map(|c| [name.to_string(), c.clone()])
        .collect()
}

fn bundle(extra: &[String]) -> Value {
    let mut args = s(&[
        "bundle",
        "--network",
        "mainnet",
        "--md1-form",
        "template",
        "--group-size",
        "0",
        "--no-engraving-card",
        "--json",
    ]);
    args.extend_from_slice(extra);
    let out = mn(&args);
    assert_eq!(out.code, 0, "{}", out.stderr);
    serde_json::from_str(&out.stdout).unwrap()
}

/// A single-sig template bundle of the test words.
fn single(extra: &[&str]) -> Value {
    let slot = format!("@0.phrase={ABANDON}");
    bundle(&with(&s(&["--template", "bip84", "--slot", &slot]), extra))
}

/// The key cards of the 2-of-2 at 48', `@0` the test words.
fn multi_cards(passphrase: Option<&str>) -> Vec<Vec<String>> {
    let mut args = s(&["--scheme", "wsh-sortedmulti", "--threshold", "2"]);
    for (i, phrase) in [ABANDON, LEGAL].iter().enumerate() {
        let mut convert = s(&["convert", "--from"]);
        convert.push(format!("phrase={phrase}"));
        convert.extend(s(&["--to", "xpub", "--to", "fingerprint", "--path", P48]));
        if i == 0 {
            if let Some(p) = passphrase {
                convert.extend(s(&["--passphrase", p]));
            }
        }
        let out = mn(&convert);
        assert_eq!(out.code, 0, "{}", out.stderr);
        for line in out.stdout.lines() {
            let (name, value) = line.split_once(": ").unwrap();
            args.push("--slot".into());
            args.push(format!("@{i}.{name}={value}"));
        }
        args.push("--slot".into());
        args.push(format!("@{i}.path={P48}"));
    }
    bundle(&args)["mk1"]
        .as_array()
        .unwrap()
        .iter()
        .map(strings)
        .collect()
}

fn cosigner(card: &[String], at: &str) -> Vec<String> {
    card.iter()
        .flat_map(|c| ["--cosigner".to_string(), format!("{at}{c}")])
        .collect()
}

fn restore(md1: &str, extra: &[String]) -> Out {
    let mut args = s(&["restore", "--network", "mainnet", "--from"]);
    args.push(format!("phrase={ABANDON}"));
    args.extend(s(&["--md1", md1]));
    args.extend_from_slice(extra);
    mn(&args)
}

fn assert_wallet(o: &Out, addr: &str) {
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.contains(addr), "{addr}: {}", o.stdout);
}

/// Exit 1, both fingerprints, the two likely causes, and no wallet.
fn assert_mismatch(o: &Out, card: &str, got: &str) {
    assert_eq!(o.code, 1, "{}{}", o.stdout, o.stderr);
    let says = format!("--md1 declares master fingerprint {card} for @");
    assert!(o.stderr.contains(&says), "{says}: {}", o.stderr);
    for part in [got, "another seed, or a missing or other passphrase"] {
        assert!(o.stderr.contains(part), "{part}: {}", o.stderr);
    }
    assert!(!o.stdout.contains("first recv"), "{}", o.stdout);
}

#[test]
fn single_sig_restore_compares_the_fingerprint_the_card_declares() {
    assert_wallet(&restore(SINGLE_RIGHT, &[]), ADDR_SINGLE);
    assert_wallet(&restore(SINGLE_ZERO, &[]), ADDR_SINGLE);
    assert_mismatch(&restore(SINGLE_WRONG, &[]), "deadbeef", "73c5da0a");
    assert_mismatch(
        &restore(SINGLE_RIGHT, &s(&["--passphrase", "x"])),
        "73c5da0a",
        "1d39a522",
    );
    assert_mismatch(&restore(SINGLE_PASS, &[]), "1d39a522", "73c5da0a");
    let o = restore(SINGLE_PASS, &s(&["--passphrase", "x"]));
    assert_eq!(o.code, 0, "{}", o.stderr);
    // A matching --expect-fingerprint does not override the card's.
    assert_mismatch(
        &restore(SINGLE_WRONG, &s(&["--expect-fingerprint", "73c5da0a"])),
        "deadbeef",
        "73c5da0a",
    );
    let o = restore(SINGLE_WRONG, &s(&["--allow-mismatch"]));
    assert_wallet(&o, ADDR_SINGLE);
    assert!(o.stderr.contains("MISMATCH (overridden)"), "{}", o.stderr);
    assert!(o.stderr.contains("deadbeef"), "{}", o.stderr);
}

#[test]
fn single_sig_verify_bundle_compares_the_fingerprint_the_card_declares() {
    let plain = flags("--mk1", &strings(&single(&[])["mk1"]));
    let pass = flags("--mk1", &strings(&single(&["--passphrase", "x"])["mk1"]));
    let run = |md1: &str, mk1: &[String], extra: &[&str]| {
        let mut args = s(&["verify-bundle", "--network", "mainnet", "--slot"]);
        args.push(format!("@0.phrase={ABANDON}"));
        args.extend(s(&["--md1", md1]));
        args.extend_from_slice(mk1);
        mn(&with(&args, extra))
    };
    for md1 in [PATHLESS_RIGHT, PATHLESS_ZERO] {
        let o = run(md1, &plain, &[]);
        assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    }
    let o = run(PATHLESS_PASS, &pass, &["--passphrase", "x"]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    for (md1, extra, declared, got) in [
        (PATHLESS_WRONG, &[][..], "deadbeef", "73c5da0a"),
        (PATHLESS_PASS, &[][..], "1d39a522", "73c5da0a"),
        (
            PATHLESS_RIGHT,
            &["--passphrase", "x"][..],
            "73c5da0a",
            "1d39a522",
        ),
        (SINGLE_WRONG, &[][..], "deadbeef", "73c5da0a"),
    ] {
        let o = run(md1, &plain, extra);
        assert_eq!(o.code, 1, "{}{}", o.stdout, o.stderr);
        for part in [
            "✗ card_fingerprint_match".to_string(),
            format!("declares master fingerprint {declared} for @0"),
            got.to_string(),
            "another seed, or a missing or other passphrase".to_string(),
        ] {
            assert!(o.stderr.contains(&part), "{md1} {part}: {}", o.stderr);
        }
    }
    let o = run(SINGLE_RIGHT, &plain, &[]);
    assert!(
        o.stderr.contains("✓ card_fingerprint_match"),
        "{}",
        o.stderr
    );
}

#[test]
fn multisig_template_restore_compares_the_fingerprints_the_card_declares() {
    let cards = multi_cards(None);
    let at1 = cosigner(&cards[1], "@1=");
    let unassigned = with(&cosigner(&cards[1], ""), &["--search-address", ADDR_MULTI]);
    for given in [&at1, &unassigned] {
        assert_wallet(&restore(MULTI_RIGHT, given), ADDR_MULTI);
        assert_wallet(&restore(MULTI_ZERO, given), ADDR_MULTI);
        assert_mismatch(&restore(MULTI_OWN_WRONG, given), "deadbeef", "73c5da0a");
        assert_mismatch(&restore(MULTI_OTHER_WRONG, given), "deadbeef", "b8688df1");
        assert_mismatch(
            &restore(MULTI_RIGHT, &with(given, &["--passphrase", "x"])),
            "73c5da0a",
            "1d39a522",
        );
        assert_mismatch(&restore(MULTI_PASS, given), "1d39a522", "73c5da0a");
        for md1 in [MULTI_OWN_WRONG, MULTI_OTHER_WRONG] {
            let o = restore(md1, &with(given, &["--allow-mismatch"]));
            assert_wallet(&o, ADDR_MULTI);
            assert!(o.stderr.contains("MISMATCH (overridden)"), "{}", o.stderr);
        }
    }
    // The passphrase the card was written for restores, with its key cards.
    let cards = multi_cards(Some("x"));
    let o = restore(
        MULTI_PASS,
        &with(&cosigner(&cards[1], "@1="), &["--passphrase", "x"]),
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    // A card without fingerprints still has nothing to override.
    let o = restore(
        "md1pk73dsqqyppqqxppcg2wvsdx779tpnzy",
        &with(
            &cosigner(&multi_cards(None)[1], "@1="),
            &["--allow-mismatch"],
        ),
    );
    assert_eq!(o.code, 64, "{}", o.stderr);
    assert!(!o.stderr.contains(MISMATCH), "{}", o.stderr);
}

#[test]
fn multisig_template_verify_bundle_compares_the_fingerprints_the_card_declares() {
    let cards = multi_cards(None);
    let run = |md1: &str| {
        let mut args = s(&["verify-bundle", "--network", "mainnet", "--from"]);
        args.push(format!("phrase={ABANDON}"));
        args.extend(s(&["--md1", md1]));
        args.extend(cosigner(&cards[1], "@1="));
        args.extend(flags("--mk1", &cards.concat()));
        mn(&args)
    };
    for md1 in [MULTI_RIGHT, MULTI_ZERO] {
        let o = run(md1);
        assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    }
    assert_mismatch(&run(MULTI_OWN_WRONG), "deadbeef", "73c5da0a");
    assert_mismatch(&run(MULTI_OTHER_WRONG), "deadbeef", "b8688df1");
}

#[test]
fn cards_written_for_a_passphrase_wallet_are_not_refused() {
    // The toolkit writes a template card without a fingerprint.
    let j = single(&["--passphrase", "x"]);
    for md1 in strings(&j["md1"]) {
        let o = restore(&md1, &s(&["--passphrase", "x"]));
        assert_eq!(o.code, 0, "{}", o.stderr);
    }
    // So does the SeedHammer.
    let o = restore(DEVICE_BIP49, &s(&["--passphrase", "x"]));
    assert_eq!(o.code, 0, "{}", o.stderr);
}
