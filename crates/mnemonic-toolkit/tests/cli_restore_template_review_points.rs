//! Template md1 cards: restore never borrows another slot's path or picks one
//! candidate in silence, and `verify-bundle` checks what `restore` checks.
//!
//! The cards are public test words. A card with a path on some slots and none
//! on others is one md-cli 0.25.0 writes and reads; the addresses are its
//! `md address --from-mk1` output.

use assert_cmd::Command;
use serde_json::Value;

const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const LEGAL: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const ZOO: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";

/// `@0` has no path, `@1` m/48'/0'/0'/2'.
const MIXED_OWN_PATHLESS: &str = "md1pggykcggf2qqvzrss5f57klrjp24x9n";
/// `@0` m/48'/0'/7'/2', `@1` none.
const MIXED_OWN_DECLARED: &str = "md1pg2tvyyljsgqpsgwzzswckx9g67q5k9z";
/// Standard 2-of-2 and 2-of-3: no path.
const PLAIN_2OF2: &str = "md1pk73dsqqyppqqxppcg2wvsdx779tpnzy";
const PLAIN_2OF3: &str = "md1pkzhtqqqyzpqqxppcgscqugqed5xu27qj2";

const ADDR_D: &str = "bc1qsks3qr92vdnr80q6y9vv6h4qwlzza9w8ts2pjp74wjj6ahvud5dsc3vhxe";
const ADDR_OWN7: &str = "bc1q50320wq5y789qhd0x6q3fkcwkjygn8u60r9yhhxdvnuyskn9hf9shh9k3a";
/// 2-of-3 of abandon at 48', legal at 87', zoo at 48'.
const ADDR_FAMILIES: &str = "bc1ql8vch64s87qc4wjhhtdaxkxn6a83j6faarurv5uf0wfj20jevdaqmnrku8";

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

struct Cards {
    md1: Vec<String>,
    mk1: Vec<Vec<String>>,
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

/// A 2-of-N template bundle of the (test words, path) holders.
fn bundle(network: &str, holders: &[(&str, &str)], more: &[&str]) -> Cards {
    let mut args = s(&[
        "bundle",
        "--network",
        network,
        "--scheme",
        "wsh-sortedmulti",
        "--threshold",
        "2",
        "--md1-form",
        "template",
        "--group-size",
        "0",
        "--no-engraving-card",
        "--json",
    ]);
    args.extend(s(more));
    for (i, (phrase, path)) in holders.iter().enumerate() {
        let mut convert = s(&["convert", "--network", network, "--from"]);
        convert.push(format!("phrase={phrase}"));
        convert.extend(s(&["--to", "xpub", "--to", "fingerprint", "--path", path]));
        let out = mn(&convert);
        assert_eq!(out.code, 0, "{}", out.stderr);
        for line in out.stdout.lines() {
            let (name, value) = line.split_once(": ").unwrap();
            args.push("--slot".into());
            args.push(format!("@{i}.{name}={value}"));
        }
        args.push("--slot".into());
        args.push(format!("@{i}.path={path}"));
    }
    let out = mn(&args);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let j: Value = serde_json::from_str(&out.stdout).unwrap();
    Cards {
        md1: strings(&j["md1"]),
        mk1: j["mk1"].as_array().unwrap().iter().map(strings).collect(),
    }
}

const P0: &str = "m/48'/0'/0'/2'";
const P87: &str = "m/87'/0'/0'";

/// The key card of one test-word holder at one path. It names no wallet: the
/// tests put it into several.
fn key_card(phrase: &str, path: &str) -> Vec<String> {
    let other = if phrase == ZOO { LEGAL } else { ZOO };
    bundle("mainnet", &[(phrase, path), (other, P0)], &["--untied"]).mk1[0].clone()
}

fn cosigner(card: &[String], at: &str) -> Vec<String> {
    card.iter()
        .flat_map(|c| ["--cosigner".to_string(), format!("{at}{c}")])
        .collect()
}

fn restore(md1: &str, network: &str, extra: &[String]) -> Out {
    let mut args = s(&["restore", "--network", network, "--from"]);
    args.push(format!("phrase={ABANDON}"));
    args.extend(s(&["--md1", md1]));
    args.extend_from_slice(extra);
    mn(&args)
}

fn with(base: &[String], extra: &[&str]) -> Vec<String> {
    let mut v = base.to_vec();
    v.extend(s(extra));
    v
}

fn assert_wallet(o: &Out, addr: &str) {
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.contains(addr), "{addr}: {}", o.stdout);
}

fn assert_refused(o: &Out, code: i32, says: &str) {
    assert_eq!(o.code, code, "{says}: {}{}", o.stdout, o.stderr);
    assert!(o.stderr.contains(says), "{says}: {}", o.stderr);
    assert!(!o.stdout.contains("first recv"), "{}", o.stdout);
}

#[test]
fn own_slot_without_a_path_takes_none_from_another_slot() {
    let b = cosigner(&key_card(LEGAL, P0), "@1=");
    assert_refused(
        &restore(MIXED_OWN_PATHLESS, "mainnet", &b),
        2,
        "--md1 carries no path for @0, while other slots carry one. Restore does not take \
         another slot's path for your key: give --origin. With --account 0 the standard path would be m/48'/0'/0'/2'.",
    );
    for extra in [["--account", "0"], ["--origin", P0]] {
        assert_wallet(
            &restore(MIXED_OWN_PATHLESS, "mainnet", &with(&b, &extra)),
            ADDR_D,
        );
    }
}

#[test]
fn search_does_not_try_your_key_in_a_slot_without_a_path() {
    let b = cosigner(&key_card(LEGAL, P0), "");
    // Your key at 7': only the pathless slot is left for it.
    let search = with(&b, &["--search-address", ADDR_OWN7]);
    let o = restore(MIXED_OWN_PATHLESS, "mainnet", &search);
    assert_ne!(o.code, 0, "{}", o.stdout);
    assert!(
        o.stderr.contains(
            "--md1 carries no path for @0, while other slots carry one; your key is not tried \
             there without --origin or --account."
        ),
        "{}",
        o.stderr
    );
    for extra in [["--account", "7"], ["--origin", "m/48'/0'/7'/2'"]] {
        assert_wallet(
            &restore(MIXED_OWN_PATHLESS, "mainnet", &with(&search, &extra)),
            ADDR_OWN7,
        );
    }
    // Your key in the slot that declares it needs no flag, by search or `@N=`.
    assert_wallet(&restore(MIXED_OWN_DECLARED, "mainnet", &search), ADDR_OWN7);
    let at1 = cosigner(&key_card(LEGAL, P0), "@1=");
    assert_wallet(&restore(MIXED_OWN_DECLARED, "mainnet", &at1), ADDR_OWN7);
}

#[test]
fn a_bare_xpub_leaves_the_declared_slot_to_the_key_that_fits_it() {
    let mut args = s(&["convert", "--from"]);
    args.push(format!("phrase={LEGAL}"));
    args.extend(s(&["--to", "xpub", "--path", P0]));
    let xpub = mn(&args)
        .stdout
        .split_whitespace()
        .nth(1)
        .unwrap()
        .to_string();
    let o = restore(
        MIXED_OWN_PATHLESS,
        "mainnet",
        &s(&[
            "--cosigner",
            &xpub,
            "--origin",
            "m/48'/0'/7'/2'",
            "--search-address",
            ADDR_OWN7,
        ]),
    );
    assert_wallet(&o, ADDR_OWN7);
}

#[test]
fn two_path_families_are_never_picked_between_in_silence() {
    let b87 = key_card(LEGAL, P87);
    let z48 = key_card(ZOO, P0);
    let mut assigned = cosigner(&b87, "@1=");
    assigned.extend(cosigner(&z48, "@2="));
    assert_refused(
        &restore(PLAIN_2OF3, "mainnet", &assigned),
        2,
        "the --cosigner key cards name different path families, so your key could be at \
         m/87'/0'/0' or m/48'/0'/0'/2'. Give --origin for your key.",
    );
    assert_wallet(
        &restore(PLAIN_2OF3, "mainnet", &with(&assigned, &["--origin", P0])),
        ADDR_FAMILIES,
    );
    // A search tries both, and the address says which.
    let mut unassigned = cosigner(&b87, "");
    unassigned.extend(cosigner(&z48, ""));
    assert_wallet(
        &restore(
            PLAIN_2OF3,
            "mainnet",
            &with(&unassigned, &["--search-address", ADDR_FAMILIES]),
        ),
        ADDR_FAMILIES,
    );
}

#[test]
fn multisig_template_restore_reads_or_refuses_every_flag() {
    let b = cosigner(&key_card(LEGAL, P0), "");
    let base = with(&b, &["--search-address", ADDR_D]);
    for (extra, code, says) in [
        (
            vec!["--expect-fingerprint", "deadbeef"],
            64,
            "--expect-fingerprint does not apply to a multisig template md1",
        ),
        (
            vec!["--expect-xpub", "xpub6"],
            64,
            "--expect-xpub is single-sig only",
        ),
        (
            vec!["--allow-mismatch"],
            64,
            "--allow-mismatch does not apply to a multisig template md1",
        ),
        (
            vec!["--format", "descriptor"],
            2,
            "--format is not supported when completing a keyless multisig template md1",
        ),
        (
            vec!["--scheme", "bip84"],
            2,
            "--md1 is a wsh-sortedmulti template, and --scheme names bip84.",
        ),
        (
            vec!["--scheme", "wsh-multi"],
            2,
            "--md1 is a wsh-sortedmulti template, and --scheme names wsh-multi.",
        ),
    ] {
        assert_refused(
            &restore(PLAIN_2OF2, "mainnet", &with(&base, &extra)),
            code,
            says,
        );
    }
    let same = with(&base, &["--scheme", "wsh-sortedmulti"]);
    assert_wallet(&restore(PLAIN_2OF2, "mainnet", &same), ADDR_D);
}

fn verify(md1: &[String], network: &str, mk1: &[Vec<String>], extra: &[String]) -> Out {
    let mut args = s(&["verify-bundle", "--network", network]);
    for c in md1 {
        args.extend(s(&["--md1", c]));
    }
    for c in mk1.concat() {
        args.extend(s(&["--mk1", &c]));
    }
    args.extend_from_slice(extra);
    mn(&args)
}

fn from_seed() -> Vec<String> {
    vec!["--from".to_string(), format!("phrase={ABANDON}")]
}

fn slot_seed() -> Vec<String> {
    vec!["--slot".to_string(), format!("@0.phrase={ABANDON}")]
}

#[test]
fn verify_bundle_reads_or_refuses_every_flag_of_a_multisig_template() {
    let cards = bundle("mainnet", &[(ABANDON, P0), (LEGAL, P0)], &[]);
    let mut base = from_seed();
    base.extend(cosigner(&cards.mk1[1], ""));
    base.extend(s(&["--search-address", ADDR_D]));
    let run = |extra: &[&str]| verify(&cards.md1, "mainnet", &cards.mk1, &with(&base, extra));
    assert_eq!(run(&[]).code, 0, "{}", run(&[]).stderr);
    let o = run(&["--scheme", "wsh-sortedmulti", "--threshold", "2"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let slot = format!("@0.phrase={ZOO}");
    for (extra, says) in [
        (
            ["--scheme", "bip84"],
            "--md1 is a wsh-sortedmulti template, and --scheme names bip84.",
        ),
        (
            ["--threshold", "1"],
            "--md1 is a 2-of-2 template, and --threshold names 1.",
        ),
        (
            ["--multisig-path-family", "bip87"],
            "--multisig-path-family does not apply to a multisig template md1",
        ),
        (
            ["--slot", &slot],
            "--slot does not apply to a multisig template md1",
        ),
    ] {
        let o = run(&extra);
        assert_ne!(o.code, 0, "{extra:?}: {}", o.stdout);
        assert!(o.stderr.contains(says), "{says}: {}", o.stderr);
    }
    // An ms1 card is checked against the completed wallet's keys.
    let o = run(&[
        "--ms1",
        "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(
        o.stderr.contains("holds the key of cosigner slot"),
        "{}",
        o.stderr
    );
    let o = run(&[
        "--ms1",
        "ms10entrsqrlllllllllllllllllllllllllsnrx3qek9l5q60",
    ]);
    assert_eq!(o.code, 1, "{} {}", o.stdout, o.stderr);
    assert!(
        o.stderr
            .contains("holds none of the wallet's cosigner keys"),
        "{}",
        o.stderr
    );
}

#[test]
fn verify_bundle_reads_or_refuses_every_flag_of_a_single_sig_template() {
    let mut args = s(&[
        "bundle",
        "--template",
        "bip84",
        "--network",
        "mainnet",
        "--account",
        "1",
        "--md1-form",
        "template",
        "--group-size",
        "0",
        "--no-engraving-card",
        "--json",
    ]);
    args.extend(slot_seed());
    let out = mn(&args);
    let j: Value = serde_json::from_str(&out.stdout).unwrap();
    let md1 = strings(&j["md1"]);
    let mk1 = vec![strings(&j["mk1"])];
    let run = |extra: &[&str]| verify(&md1, "mainnet", &mk1, &with(&slot_seed(), extra));
    // The card's path is used, as restore uses it.
    for extra in [vec![], vec!["--account", "1"], vec!["--scheme", "bip84"]] {
        let o = run(&extra);
        assert_eq!(o.code, 0, "{extra:?}: {}{}", o.stdout, o.stderr);
    }
    for extra in [["--account", "0"], ["--origin", "m/84'/0'/0'"]] {
        let o = run(&extra);
        assert_refused(&o, 2, "--md1 carries the path m/84'/0'/1', and");
    }
    let from = format!("phrase={ABANDON}");
    for (extra, says) in [
        (
            vec!["--scheme", "bip44"],
            "--md1 is a bip84 template, and --scheme names bip44.",
        ),
        (
            vec!["--cosigner", "xpub6"],
            "--cosigner does not apply to a single-sig template md1",
        ),
        (
            vec!["--from", from.as_str()],
            "--from does not apply to a single-sig template md1",
        ),
        (
            vec!["--threshold", "2"],
            "--threshold does not apply to a single-sig template md1",
        ),
        (
            vec!["--multisig-path-family", "bip87"],
            "--multisig-path-family does not apply to a single-sig template md1",
        ),
        (
            vec!["--search-cosigner-subset"],
            "--search-cosigner-subset does not apply to a single-sig template md1",
        ),
        (
            vec!["--search-chain", "change"],
            "--search-chain does not apply to a single-sig template md1",
        ),
        (
            vec!["--allow-search-time", "2h"],
            "--allow-search-time does not apply to a single-sig template md1",
        ),
    ] {
        let o = run(&extra);
        assert_ne!(o.code, 0, "{extra:?}: {}", o.stdout);
        assert!(o.stderr.contains(says), "{says}: {}", o.stderr);
    }
}

/// A declared coin type that is not the network's: both commands refuse with the
/// network rule's exit code.
#[test]
fn declared_coin_types_are_checked_by_restore_and_verify_bundle() {
    let single = |network: &str| {
        let mut args = s(&[
            "bundle",
            "--template",
            "bip84",
            "--network",
            network,
            "--md1-form",
            "template",
            "--group-size",
            "0",
            "--no-engraving-card",
            "--json",
        ]);
        args.extend(slot_seed());
        let out = mn(&args);
        let j: Value = serde_json::from_str(&out.stdout).unwrap();
        vec![strings(&j["mk1"])]
    };
    let multi = |network: &str, coin: u32| {
        let path = format!("m/48'/{coin}'/0'/2'");
        bundle(network, &[(ABANDON, &path), (LEGAL, &path)], &[]).mk1
    };
    for (card, network, mk1, seed) in [
        // 84'/1'/0' and 48'/1'/0'/2' under mainnet.
        (
            "md1pqpm6j8pqqxqqn59f2l6ztspjm",
            "mainnet",
            single("mainnet"),
            slot_seed(),
        ),
        (
            "md1pq2tvywz2sqrqsuy9nlrgx9y223ugn",
            "mainnet",
            multi("mainnet", 0),
            from_seed(),
        ),
        // 84'/0'/1' and 48'/0'/0'/2' under testnet.
        (
            "md1pqpm6jz8qqxqq3eu2e0rpt9lav",
            "testnet",
            single("testnet"),
            slot_seed(),
        ),
        (
            "md1pq2tvyyw2sqrqsuy9dh06nv4acfdkf",
            "testnet",
            multi("testnet", 1),
            from_seed(),
        ),
    ] {
        let o = restore(card, network, &[]);
        assert_refused(&o, 8, "network mismatch (coin type)");
        let o = verify(&s(&[card]), network, &mk1, &seed);
        assert_refused(&o, 8, "network mismatch (coin type)");
    }
}

#[test]
fn verify_bundle_checks_every_ms1_card_of_a_single_sig_template() {
    let mut args = s(&[
        "bundle",
        "--template",
        "bip84",
        "--network",
        "mainnet",
        "--md1-form",
        "template",
        "--json",
    ]);
    args.extend(s(&["--slot", &format!("@0.phrase={ABANDON}")]));
    let o = mn(&args);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v: serde_json::Value = serde_json::from_str(&o.stdout).unwrap();
    let mut base = slot_seed();
    for (flag, key) in [("--md1", "md1"), ("--mk1", "mk1")] {
        for c in v[key].as_array().unwrap() {
            base.extend(s(&[flag, c.as_str().unwrap()]));
        }
    }
    let right = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
    let wrong = "ms10entrsqrlllllllllllllllllllllllllsnrx3qek9l5q60";
    let run = |ms1: &[&str]| {
        let mut a = s(&["verify-bundle", "--network", "mainnet"]);
        a.extend_from_slice(&base);
        for m in ms1 {
            a.extend(s(&["--ms1", m]));
        }
        mn(&a)
    };
    assert_eq!(run(&[right]).code, 0, "{}", run(&[right]).stderr);
    for ms1 in [&[right, wrong][..], &["", wrong][..]] {
        let o = run(ms1);
        assert_eq!(o.code, 1, "{ms1:?}: {} {}", o.stdout, o.stderr);
        assert!(o.stderr.contains("ms1_entropy_match"), "{}", o.stderr);
    }
}

#[test]
fn verification_names_the_missing_master_reference() {
    let cards = bundle("mainnet", &[(ABANDON, P0), (LEGAL, P0)], &[]);
    let refs: Vec<&str> = cards.mk1[1].iter().map(String::as_str).collect();
    let key = mk_codec::decode(&refs).unwrap().xpub;
    let mut base = from_seed();
    base.extend(s(&["--cosigner", &format!("@1={key}"), "--origin", P0]));
    let o = verify(&cards.md1, "mainnet", &cards.mk1, &base);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(
        o.stderr
            .contains("master fingerprint for @1 was not checked"),
        "{}",
        o.stderr
    );
}
