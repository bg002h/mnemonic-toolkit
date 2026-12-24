//! `verify-bundle` compares every `--ms1` and `--mk1` it is given, on every
//! route. A wrong card is a failed row that names which one, exit 1.
//!
//! The words are public test words.

use assert_cmd::Command;
use serde_json::Value;

const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const LEGAL: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
/// The ms1 card of `zoo … wrong`, which no bundle here holds.
const FOREIGN_MS1: &str = "ms10entrsqrlllllllllllllllllllllllllsnrx3qek9l5q60";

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

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .flat_map(|x| match x.as_str() {
            Some(t) => vec![t.to_string()],
            None => strings(x),
        })
        .collect()
}

fn flags(name: &str, cards: &[String]) -> Vec<String> {
    cards
        .iter()
        .flat_map(|c| [name.to_string(), c.clone()])
        .collect()
}

struct Cards {
    md1: Vec<String>,
    mk1: Vec<String>,
    ms1: Vec<String>,
}

fn bundle(args: &[String]) -> Cards {
    let mut all = s(&[
        "bundle",
        "--network",
        "mainnet",
        "--group-size",
        "0",
        "--no-engraving-card",
        "--json",
    ]);
    all.extend_from_slice(args);
    let out = mn(&all);
    // 4: a descriptor whose origin the toolkit chose.
    assert!(matches!(out.code, 0 | 4), "{}", out.stderr);
    let j: Value = serde_json::from_str(&out.stdout).unwrap();
    Cards {
        md1: strings(&j["md1"]),
        mk1: strings(&j["mk1"]),
        ms1: strings(&j["ms1"]),
    }
}

fn slot(i: usize, phrase: &str) -> Vec<String> {
    vec!["--slot".into(), format!("@{i}.phrase={phrase}")]
}

/// `(route name, wallet arguments, cards)` of every keyed route.
fn keyed_routes() -> Vec<(&'static str, Vec<String>, Cards)> {
    let single = [s(&["--template", "bip84"]), slot(0, ABANDON)].concat();
    let descriptor = [s(&["--descriptor", "wpkh(@0/<0;1>/*)"]), slot(0, ABANDON)].concat();
    let multi = [
        s(&["--template", "wsh-sortedmulti", "--threshold", "2"]),
        slot(0, ABANDON),
        slot(1, LEGAL),
    ]
    .concat();
    [
        ("single-sig", single),
        ("descriptor", descriptor),
        ("multisig", multi),
    ]
    .into_iter()
    .map(|(name, args)| {
        let cards = bundle(&args);
        (name, args, cards)
    })
    .collect()
}

fn verify(wallet: &[String], md1: &[String], mk1: &[String], ms1: &[String]) -> Out {
    let mut args = s(&["verify-bundle", "--network", "mainnet"]);
    args.extend_from_slice(wallet);
    args.extend(flags("--md1", md1));
    args.extend(flags("--mk1", mk1));
    args.extend(flags("--ms1", ms1));
    mn(&args)
}

fn assert_failed_row(o: &Out, route: &str, row: &str, names: &str) {
    assert_eq!(o.code, 1, "{route}: {}{}", o.stdout, o.stderr);
    let text = format!("{}{}", o.stdout, o.stderr);
    let found = text.lines().any(|l| l.contains(row) && l.contains(names));
    assert!(found, "{route}: no `{row}` line naming `{names}`: {text}");
}

#[test]
fn every_ms1_card_is_compared_on_the_keyed_routes() {
    for (route, wallet, c) in keyed_routes() {
        let o = verify(&wallet, &c.md1, &c.mk1, &c.ms1);
        assert_eq!(o.code, 0, "{route}: {}{}", o.stdout, o.stderr);
        let mut extra = c.ms1.clone();
        extra.push(FOREIGN_MS1.into());
        let names = format!("--ms1 card {}", extra.len());
        let o = verify(&wallet, &c.md1, &c.mk1, &extra);
        assert_failed_row(&o, route, "ms1_entropy_match", &names);
        // The same card twice is compared twice and passes.
        let mut twice = c.ms1.clone();
        twice.push(c.ms1[0].clone());
        let o = verify(&wallet, &c.md1, &c.mk1, &twice);
        assert_eq!(o.code, 0, "{route}: {}{}", o.stdout, o.stderr);
    }
}

#[test]
fn an_ms1_card_on_a_watch_only_run_is_not_passed_over() {
    let full = bundle(&[s(&["--template", "bip84"]), slot(0, ABANDON)].concat());
    let convert = mn(&[
        s(&["convert", "--from"]),
        vec![format!("phrase={ABANDON}")],
        s(&["--to", "xpub", "--to", "fingerprint", "--template", "bip84"]),
    ]
    .concat());
    assert_eq!(convert.code, 0, "{}", convert.stderr);
    let mut wallet = s(&["--template", "bip84"]);
    for line in convert.stdout.lines() {
        let (name, value) = line.split_once(": ").unwrap();
        wallet.push("--slot".into());
        wallet.push(format!("@0.{name}={value}"));
    }
    let o = verify(&wallet, &full.md1, &full.mk1, &[FOREIGN_MS1.into()]);
    assert_failed_row(&o, "watch-only", "ms1_entropy_match", "--ms1 card 1");
}

#[test]
fn every_ms1_card_is_compared_on_the_template_routes() {
    let single = [s(&["--template", "bip84"]), slot(0, ABANDON)].concat();
    let c = bundle(&[single, s(&["--md1-form", "template"])].concat());
    let ms1 = [c.ms1[0].clone(), FOREIGN_MS1.to_string()];
    let o = verify(&slot(0, ABANDON), &c.md1, &c.mk1, &ms1);
    assert_failed_row(
        &o,
        "single-sig template",
        "ms1_entropy_match",
        "--ms1 card 2",
    );

    let (wallet, md1, mk1, mine) = multisig_template(0);
    let ms1 = [mine, FOREIGN_MS1.to_string()];
    let o = verify(&wallet, &md1, &mk1, &ms1);
    assert_failed_row(&o, "multisig template", "ms1_entropy_match", "--ms1 card 2");
}

/// The multisig template run of the test words, and its bundle's cards.
fn multisig_template(account: u32) -> (Vec<String>, Vec<String>, Vec<String>, String) {
    let account = account.to_string();
    let mut args = s(&[
        "--template",
        "wsh-sortedmulti",
        "--threshold",
        "2",
        "--md1-form",
        "template",
        "--multisig-path-family",
        "bip48",
        "--account",
        &account,
    ]);
    for (i, phrase) in [ABANDON, LEGAL].iter().enumerate() {
        args.extend(slot(i, phrase));
    }
    let c = bundle(&args);
    let legal_cards: Vec<String> = c.mk1[c.mk1.len() / 2..].to_vec();
    let mut wallet = s(&["--from"]);
    wallet.push(format!("phrase={ABANDON}"));
    for card in &legal_cards {
        wallet.push("--cosigner".into());
        wallet.push(format!("@1={card}"));
    }
    (wallet, c.md1, c.mk1, c.ms1[0].clone())
}

#[test]
fn every_mk1_card_is_compared_on_the_multisig_template_route() {
    let (wallet, md1, mk1, _) = multisig_template(0);
    let o = verify(&wallet, &md1, &mk1, &[]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    // The cards of the same wallet's account 1: the template id, and so the
    // stubs, are the same; the keys are not.
    let (_, _, foreign, _) = multisig_template(1);
    let o = verify(&wallet, &md1, &foreign, &[]);
    assert_failed_row(&o, "instead", "mk1_xpub_match", "--mk1 card 1");
    let both = [mk1, foreign].concat();
    let o = verify(&wallet, &md1, &both, &[]);
    assert_failed_row(&o, "beside", "mk1_", "--mk1 card");
}

#[test]
fn a_wrong_key_card_beside_a_right_one_fails_and_is_not_a_network_problem() {
    let (wallet, md1, mk1, _) = multisig_template(0);
    let (_, _, other, _) = multisig_template(1);
    // Own card right, cosigner plate from account 1 (3 strings).
    let cards = [
        mk1[..mk1.len() / 2].to_vec(),
        other[other.len() / 2..].to_vec(),
    ]
    .concat();
    let o = verify(&wallet, &md1, &cards, &[]);
    assert_failed_row(&o, "second card", "mk1_xpub_match", "--mk1 card 2");
    let text = format!("{}{}", o.stdout, o.stderr);
    assert!(!text.contains("may be for another network"), "{text}");
}

#[test]
fn every_mk1_card_is_compared_on_the_keyed_multisig_route() {
    let (_, wallet, c) = keyed_routes().pop().unwrap();
    let foreign = bundle(
        &[
            s(&[
                "--template",
                "wsh-sortedmulti",
                "--threshold",
                "2",
                "--account",
                "1",
            ]),
            slot(0, ABANDON),
            slot(1, LEGAL),
        ]
        .concat(),
    );
    let mut mk1 = c.mk1.clone();
    mk1.extend_from_slice(&foreign.mk1[..foreign.mk1.len() / 2]);
    let o = verify(&wallet, &c.md1, &mk1, &c.ms1);
    assert_failed_row(&o, "multisig", "mk1_xpub_match", "--mk1 card 3");
}
