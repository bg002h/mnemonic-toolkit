//! `tk-verify-bundle-passphrase-blames-cards`: good cards beside a wrong or left out
//! passphrase, a wrong account, scheme or seed. Every refusal and mismatch that such a
//! run can come to names that cause before it blames a card, and says to keep the
//! cards. Published BIP-39 words, signet.

#![allow(missing_docs)]

use assert_cmd::Command;
use serde_json::Value;

const A: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const B: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
const C: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const D: &str = "letter advice cage absurd amount doctor acoustic avoid letter advice cage above";

const RIGHT: &[&str] = &["--passphrase", "TREZOR"];
const WRONG: &[&str] = &["--passphrase", "TREZOB"];
const NONE: &[&str] = &[];

const SINGLE: [&str; 4] = ["bip44", "bip49", "bip84", "bip86"];
const MULTI: [&str; 4] = [
    "wsh-sortedmulti",
    "wsh-multi",
    "sh-wsh-sortedmulti",
    "tr-multi-a",
];

/// What the texts say when a passphrase was given, and when none was. `rest`:
/// the other options, as in `--account or the seed`.
fn given(rest: &str, last: &str) -> String {
    let and = if rest.contains(" or ") { "," } else { " or" };
    format!("either --passphrase{and} {rest} is not the one this wallet was made with, or {last}. Keep the cards. Rerun with the right options: what still differs then is from another wallet.")
}

fn left_out(rest: &str, last: &str) -> String {
    format!("either this wallet was made with a --passphrase and none was given, or {rest} is not the one it was made with, or {last}. Keep the cards. Rerun with the right options: what still differs then is from another wallet.")
}

const CARD: &str = "a card is from another wallet";
const CARD_OR_KEY: &str = "a card or --cosigner key is from another wallet";

struct Ran {
    code: i32,
    out: String,
    err: String,
}

impl Ran {
    fn says(&self, line: &str) -> bool {
        self.err.lines().any(|l| l == line)
    }
}

fn mnemonic(args: &[&str]) -> Ran {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir(home.path().join(".mnemonic")).unwrap();
    std::fs::write(
        home.path().join(".mnemonic/mt.conf"),
        "[search]\nthreads = 2\n",
    )
    .unwrap();
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .env("HOME", home.path())
        .arg("--allow-argv-secret")
        .args(args)
        .output()
        .unwrap();
    Ran {
        code: o.status.code().unwrap(),
        out: String::from_utf8(o.stdout).unwrap(),
        err: String::from_utf8(o.stderr).unwrap(),
    }
}

/// The cards of one bundle.
struct Cards {
    ms1: Vec<String>,
    mk1: Vec<Vec<String>>,
    md1: Vec<String>,
}

fn texts(v: &Value) -> Vec<String> {
    let all = v.as_array().unwrap().iter();
    all.map(|s| s.as_str().unwrap().to_string()).collect()
}

fn bundle(scheme: &str, form: &str, seeds: &[&str]) -> Cards {
    let slots: Vec<String> = (0..)
        .zip(seeds)
        .map(|(i, s)| format!("@{i}.phrase={s}"))
        .collect();
    let mut args = vec!["bundle", "--network", "signet", "--json"];
    args.extend(["--scheme", scheme, "--md1-form", form]);
    if seeds.len() > 1 {
        args.extend(["--threshold", "2", "--multisig-path-family", "bip87"]);
    }
    for s in &slots {
        args.extend(["--slot", s]);
    }
    args.extend(RIGHT);
    let r = mnemonic(&args);
    assert_eq!(r.code, 0, "{}", r.err);
    let j: Value = serde_json::from_str(&r.out).unwrap();
    let mk1 = match j["mk1"][0].is_array() {
        true => j["mk1"].as_array().unwrap().iter().map(texts).collect(),
        false => vec![texts(&j["mk1"])],
    };
    Cards {
        ms1: texts(&j["ms1"]),
        mk1,
        md1: texts(&j["md1"]),
    }
}

impl Cards {
    fn all(&self) -> Vec<String> {
        let mut out = Vec::new();
        for s in &self.ms1 {
            out.extend(["--ms1".to_string(), s.clone()]);
        }
        for s in self.mk1.iter().flatten() {
            out.extend(["--mk1".to_string(), s.clone()]);
        }
        out.extend(self.policy());
        out
    }

    fn policy(&self) -> Vec<String> {
        let with_flag = |s: &String| ["--md1".to_string(), s.clone()];
        self.md1.iter().flat_map(with_flag).collect()
    }

    /// The key cards but the first, for `--cosigner`, each in its place or not.
    fn others(&self, placed: bool) -> Vec<String> {
        let mut out = Vec::new();
        for (i, card) in self.mk1.iter().enumerate().skip(1) {
            for s in card {
                let at = if placed {
                    format!("@{i}={s}")
                } else {
                    s.clone()
                };
                out.extend(["--cosigner".to_string(), at]);
            }
        }
        out
    }
}

fn run(verb: &str, words: &[&str], cards: &[String]) -> Ran {
    let mut args = vec![verb, "--network", "signet"];
    args.extend(words);
    args.extend(cards.iter().map(String::as_str));
    mnemonic(&args)
}

fn verify(scheme: &str, seeds: &[&str], more: &[&str], cards: &[String]) -> Ran {
    let slots: Vec<String> = (0..)
        .zip(seeds)
        .map(|(i, s)| format!("@{i}.phrase={s}"))
        .collect();
    let mut words = vec!["--scheme", scheme];
    if seeds.len() > 1 {
        words.extend(["--threshold", "2"]);
    }
    for s in &slots {
        words.extend(["--slot", s]);
    }
    words.extend(more);
    run("verify-bundle", &words, cards)
}

/// The last line of stderr is the note.
fn ends_with_note(r: &Ran, code: i32, note: &str) {
    assert_eq!(r.code, code, "{}{}", r.out, r.err);
    assert_eq!(
        r.err.lines().last(),
        Some(format!("note: {note}").as_str()),
        "{}{}",
        r.out,
        r.err
    );
    assert!(!r.err.contains("inconsistent"), "{}", r.err);
}

/// A refusal: the note, then the error.
fn note_then_error(r: &Ran, note: &str) {
    assert_eq!((r.code, r.out.as_str()), (1, ""), "{}", r.err);
    let lines: Vec<&str> = r.err.lines().rev().take(2).collect();
    assert!(lines[0].starts_with("error: "), "{}", r.err);
    assert_eq!(lines[1], format!("note: {note}"), "{}", r.err);
}

// ---- verify-bundle

#[test]
fn verify_bundle_names_the_passphrase_before_a_card() {
    let rest = "--account, --scheme or the seed";
    for scheme in SINGLE {
        let cards = bundle(scheme, "policy", &[A]).all();
        assert_eq!(verify(scheme, &[A], RIGHT, &cards).code, 0);
        ends_with_note(&verify(scheme, &[A], WRONG, &cards), 1, &given(rest, CARD));
        ends_with_note(
            &verify(scheme, &[A], NONE, &cards),
            1,
            &left_out(rest, CARD),
        );
        ends_with_note(&verify(scheme, &[B], RIGHT, &cards), 1, &given(rest, CARD));
    }
    let rest = "--account, --scheme or a seed";
    for scheme in MULTI {
        let cards = bundle(scheme, "policy", &[A, B, C]).all();
        let three = [A, B, C];
        assert_eq!(verify(scheme, &three, RIGHT, &cards).code, 0);
        ends_with_note(
            &verify(scheme, &three, WRONG, &cards),
            1,
            &given(rest, CARD),
        );
        ends_with_note(
            &verify(scheme, &three, NONE, &cards),
            1,
            &left_out(rest, CARD),
        );
        ends_with_note(
            &verify(scheme, &[A, B, D], RIGHT, &cards),
            1,
            &given(rest, CARD),
        );
    }
}

/// The warning on the parent of a key: the finding's own line.
#[test]
fn verify_bundle_depth_warning_names_the_passphrase() {
    let cards = bundle("bip84", "policy", &[A]).all();
    let warning = |r: &Ran| -> String {
        let mut lines = r.err.lines();
        let line =
            lines.find(|l| l.starts_with("warning: cosigner[0] mk1 xpub parent_fingerprint"));
        line.unwrap_or_else(|| panic!("{}", r.err)).to_string()
    };
    let said = warning(&verify("bip84", &[A], WRONG, &cards));
    assert!(
        said.ends_with("from ms1 at depth 3; either --passphrase or --language is not the one this wallet was made with, or a card is from another wallet. Keep the cards. Rerun with the right options: what still differs then is from another wallet."),
        "{said}"
    );
    let said = warning(&verify("bip84", &[A], NONE, &cards));
    assert!(
        said.ends_with("from ms1 at depth 3; either this wallet was made with a --passphrase and none was given, or --language is not the one it was made with, or a card is from another wallet. Keep the cards. Rerun with the right options: what still differs then is from another wallet."),
        "{said}"
    );
}

/// A wrong account and a wrong scheme keep the note that names the options.
#[test]
fn verify_bundle_wrong_account_or_scheme_keeps_its_note() {
    let cards = bundle("bip84", "policy", &[A]).all();
    let account: Vec<&str> = [RIGHT, &["--account", "1"]].concat();
    for (scheme, more, options) in [
        ("bip84", &account[..], "--scheme bip84, --account 1"),
        ("bip86", RIGHT, "--scheme bip86, --account 0"),
    ] {
        let r = verify(scheme, &[A], more, &cards);
        assert_eq!(r.code, 1, "{}", r.err);
        assert!(r.says(&format!("note: these rows do not by themselves mean a bad card. The cards were compared with the wallet that this run's options describe (--network signet, {options}). If the bundle was made with other options, rerun with those. Keep the cards.")), "{}", r.err);
        assert!(!r.err.contains("note: either"), "{}", r.err);
    }
}

#[test]
fn verify_bundle_template_names_the_passphrase_before_a_card() {
    // The path is on the card (a test network), so no account is in doubt.
    let rest = "the seed";
    for scheme in SINGLE {
        let cards = bundle(scheme, "template", &[A]).all();
        for (more, note) in [(WRONG, given(rest, CARD)), (NONE, left_out(rest, CARD))] {
            ends_with_note(&verify(scheme, &[A], more, &cards), 1, &note);
        }
        ends_with_note(&verify(scheme, &[B], RIGHT, &cards), 1, &given(rest, CARD));
    }
    let from = format!("phrase={A}");
    for scheme in MULTI {
        let made = bundle(scheme, "template", &[A, B, C]);
        let mut all = made.others(true);
        // Without the seed card: it holds the seed of --from, which is right here.
        all.extend(made.all().into_iter().skip(2 * made.ms1.len()));
        let own = &made.mk1[0];
        let less: Vec<String> = all
            .chunks(2)
            .filter(|two| !own.contains(&two[1]))
            .flatten()
            .cloned()
            .collect();
        for (more, note) in [
            (WRONG, given(rest, CARD_OR_KEY)),
            (NONE, left_out(rest, CARD_OR_KEY)),
        ] {
            let words = [&["--from", from.as_str()], more].concat();
            ends_with_note(&run("verify-bundle", &words, &all), 1, &note);
            // The holder's own key card left out: only the ties tell.
            ends_with_note(&run("verify-bundle", &words, &less), 1, &note);
        }
        let words = [&["--from", from.as_str()], RIGHT].concat();
        assert_eq!(run("verify-bundle", &words, &all).code, 0);
        // A card that is not there is no cause for doubt in the seed.
        let r = run("verify-bundle", &words, &less);
        assert_eq!(r.code, 1, "{}", r.err);
        assert!(!r.err.contains("note: either"), "{}", r.err);
    }
}

/// A run that gives a key and no seed: no text speaks of a passphrase or a seed.
#[test]
fn verify_bundle_of_a_key_names_no_seed() {
    let ends = |r: &Ran, options: &str| {
        let note = format!(
            "either {options} is not the one this wallet was made with, or {CARD}. Keep the cards. Rerun with the right options: what still differs then is from another wallet."
        );
        ends_with_note(r, 1, &note);
    };
    let from = format!("phrase={B}");
    let convert = ["convert", "--network", "signet", "--scheme", "bip84"];
    let r = mnemonic(&[&convert[..], &["--from", from.as_str(), "--to", "xpub"]].concat());
    let key = r.out.split_whitespace().find(|w| w.starts_with("tpub"));
    let slot = format!("@0.xpub={}", key.expect("a tpub"));
    let made = bundle("bip84", "policy", &[A]);
    let cards = made.all().split_off(2 * made.ms1.len());
    let words = ["--scheme", "bip84", "--slot", slot.as_str()];
    let r = run("verify-bundle", &words, &cards);
    ends(&r, "--account, --scheme or a --slot value");
    // A template without a path (mainnet) takes a private key: the key 1, published.
    let slot = format!("@0.phrase={A}");
    let make = [
        "bundle",
        "--network",
        "mainnet",
        "--json",
        "--scheme",
        "bip84",
    ];
    let made = mnemonic(&[&make[..], &["--md1-form", "template", "--slot", &slot]].concat());
    let j: Value = serde_json::from_str(&made.out).unwrap();
    let (mk1, md1) = (texts(&j["mk1"]), texts(&j["md1"]));
    let wif = "@0.wif=KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";
    let mut args = vec!["verify-bundle", "--network", "mainnet", "--slot", wif];
    args.extend(md1.iter().flat_map(|s| ["--md1", s.as_str()]));
    args.extend(mk1.iter().flat_map(|s| ["--mk1", s.as_str()]));
    ends(&mnemonic(&args), "a --slot value");
}

/// A descriptor is what the run gives in the place of a scheme and an account.
#[test]
fn verify_bundle_descriptor_names_the_passphrase_before_a_card() {
    let cards = bundle("bip84", "policy", &[A]).all();
    let slot = format!("@0.phrase={A}");
    let base = ["--descriptor", "wpkh(@0/<0;1>/*)", "--slot", slot.as_str()];
    let right = run("verify-bundle", &[&base[..], RIGHT].concat(), &cards);
    assert_eq!(right.code, 0, "{}{}", right.out, right.err);
    let rest = "the descriptor or the seed";
    for (more, note) in [(WRONG, given(rest, CARD)), (NONE, left_out(rest, CARD))] {
        let r = run("verify-bundle", &[&base[..], more].concat(), &cards);
        ends_with_note(&r, 1, &note);
    }
}

/// Nothing is said of a passphrase where a card alone is at fault.
#[test]
fn verify_bundle_damaged_card_is_no_passphrase() {
    let mut cards = bundle("bip84", "policy", &[A]).all();
    let at = cards.iter().position(|s| s == "--mk1").unwrap() + 1;
    let mut bad: Vec<char> = cards[at].chars().collect();
    for i in [9, 13, 17, 21, 25, 29, 33] {
        bad[i] = if bad[i] == 'q' { 'p' } else { 'q' };
    }
    cards[at] = bad.into_iter().collect();
    let r = verify("bip84", &[A], RIGHT, &cards);
    assert_eq!(r.code, 2, "{}{}", r.out, r.err);
    assert!(!r.err.contains("note: either"), "{}", r.err);
}

// ---- restore

#[test]
fn restore_template_names_the_passphrase_before_a_card() {
    let from = |s: &str| format!("phrase={s}");
    let (right, other) = (from(A), from(B));
    for scheme in SINGLE {
        let made = bundle(scheme, "template", &[A]);
        let mut cards = made.policy();
        for s in &made.mk1[0] {
            cards.extend(["--cosigner".to_string(), s.clone()]);
        }
        for (seed, more, note) in [
            (&right, WRONG, "either --passphrase or the seed is not the one this wallet was made with, or a card or --cosigner key is from another wallet. Keep the cards. Rerun with the right options: what still differs then is from another wallet."),
            (&right, NONE, "either this wallet was made with a --passphrase and none was given, or the seed is not the one it was made with, or a card or --cosigner key is from another wallet. Keep the cards. Rerun with the right options: what still differs then is from another wallet."),
            (&other, RIGHT, "either --passphrase or the seed is not the one this wallet was made with, or a card or --cosigner key is from another wallet. Keep the cards. Rerun with the right options: what still differs then is from another wallet."),
        ] {
            let words = [&["--from", seed.as_str()], more].concat();
            note_then_error(&run("restore", &words, &cards), note);
        }
    }
}

/// Without a card: the reference that was typed is the other cause.
#[test]
fn restore_reference_names_the_passphrase() {
    let from = format!("phrase={A}");
    let base = ["--scheme", "bip84", "--from", from.as_str()];
    let r = run("restore", &[&base[..], RIGHT, &["--json"]].concat(), &[]);
    let j: Value = serde_json::from_str(&r.out).unwrap();
    let fp = j["master_fingerprint"].as_str().unwrap();
    let expect = ["--expect-fingerprint", fp];
    note_then_error(
        &run("restore", &[&base[..], WRONG, &expect].concat(), &[]),
        "either --passphrase or the seed is not the one this wallet was made with, or --expect-fingerprint is another wallet's. Keep the cards. Rerun with the right options: what still differs then is from another wallet.",
    );
    note_then_error(
        &run("restore", &[&base[..], &expect].concat(), &[]),
        "either this wallet was made with a --passphrase and none was given, or the seed is not the one it was made with, or --expect-fingerprint is another wallet's. Keep the cards. Rerun with the right options: what still differs then is from another wallet.",
    );
}

#[test]
fn restore_search_names_the_passphrase_before_a_card() {
    let from = format!("phrase={A}");
    for scheme in MULTI {
        let made = bundle(scheme, "template", &[A, B, C]);
        let cards = [made.policy(), made.others(false)].concat();
        let right = [&["--from", from.as_str(), "--json"], RIGHT].concat();
        let r = run("restore", &right, &cards);
        assert_eq!(r.code, 0, "{}", r.err);
        let j: Value = serde_json::from_str(&r.out).unwrap();
        let first = j["wallets"][0]["first_addresses"][0].as_str().unwrap();
        let last = format!(
            "--search-address is not one of its addresses in the range searched (only receive addresses were searched: for a change address add --search-chain both), or {CARD_OR_KEY}"
        );
        // verify-bundle wants the key cards of the bundle beside them.
        let bundled = [
            cards.clone(),
            made.all()[2 * made.ms1.len()..2 * (made.ms1.len() + made.mk1.concat().len())].to_vec(),
        ]
        .concat();
        for (verb, cards) in [("restore", &cards), ("verify-bundle", &bundled)] {
            for (more, note) in [
                (WRONG, given("the seed", &last)),
                (NONE, left_out("the seed", &last)),
            ] {
                let words = [&["--from", from.as_str(), "--search-address", first], more].concat();
                note_then_error(&run(verb, &words, cards), &note);
            }
        }
        // A wallet id, the keys placed by hand.
        let id = j["wallet_policy_id"].as_str().unwrap();
        let cards = [made.policy(), made.others(true)].concat();
        let words = [&["--from", from.as_str(), "--expect-wallet-id", id], WRONG].concat();
        note_then_error(
            &run("restore", &words, &cards),
            &given("the seed", &format!("--expect-wallet-id is another wallet's, or --cosigner @N= puts a key in the wrong place, or {CARD_OR_KEY}")),
        );
    }
}

/// A card without a path leaves the account to the holder: then it is named too.
#[test]
fn restore_names_the_account_where_the_card_leaves_it_open() {
    let slot = format!("@0.phrase={A}");
    let from = format!("phrase={A}");
    let make = [
        "bundle",
        "--network",
        "mainnet",
        "--json",
        "--scheme",
        "bip84",
    ];
    let made = mnemonic(
        &[
            &make[..],
            &["--md1-form", "template", "--slot", &slot],
            RIGHT,
        ]
        .concat(),
    );
    assert_eq!(made.code, 0, "{}", made.err);
    let j: Value = serde_json::from_str(&made.out).unwrap();
    let (mk1, md1) = (texts(&j["mk1"]), texts(&j["md1"]));
    let mut args = vec!["restore", "--network", "mainnet", "--from", &from];
    args.extend(md1.iter().flat_map(|s| ["--md1", s.as_str()]));
    args.extend(mk1.iter().flat_map(|s| ["--cosigner", s.as_str()]));
    let right = mnemonic(&[&args[..], RIGHT].concat());
    assert_eq!(right.code, 0, "{}", right.err);
    let rest = "--account or the seed";
    note_then_error(
        &mnemonic(&[&args[..], RIGHT, &["--account", "1"]].concat()),
        &given(rest, CARD_OR_KEY),
    );
    note_then_error(&mnemonic(&args), &left_out(rest, CARD_OR_KEY));
    // verify-bundle, the same.
    let mut args = vec!["verify-bundle", "--network", "mainnet", "--slot", &slot];
    args.extend(md1.iter().flat_map(|s| ["--md1", s.as_str()]));
    args.extend(mk1.iter().flat_map(|s| ["--mk1", s.as_str()]));
    let r = mnemonic(&[&args[..], WRONG].concat());
    ends_with_note(&r, 1, &given(rest, CARD));
}

/// The policy card holds the keys: the seed's is none of them.
#[test]
fn restore_keyed_policy_names_the_passphrase_before_a_card() {
    let from = format!("phrase={A}");
    for scheme in MULTI {
        let cards = bundle(scheme, "policy", &[A, B, C]).policy();
        for (more, note) in [
            (WRONG, "either --passphrase or the seed is not the one this wallet was made with, or a card is from another wallet. Keep the cards. Rerun with the right options: what still differs then is from another wallet."),
            (NONE, "either this wallet was made with a --passphrase and none was given, or the seed is not the one it was made with, or a card is from another wallet. Keep the cards. Rerun with the right options: what still differs then is from another wallet."),
        ] {
            let words = [&["--from", from.as_str()], more].concat();
            note_then_error(&run("restore", &words, &cards), note);
        }
    }
}

/// An account or a scheme that is not the card's.
#[test]
fn card_conflicts_say_to_keep_the_cards() {
    let from = format!("phrase={A}");
    let right = [&["--from", from.as_str()], RIGHT].concat();
    let single = bundle("bip84", "template", &[A]);
    let multi = bundle("wsh-sortedmulti", "template", &[A, B, C]);
    let cards = [multi.policy(), multi.others(false)].concat();
    let account = [&right[..], &["--account", "1"]].concat();
    for r in [
        run("restore", &account, &single.policy()),
        run(
            "restore",
            &[&right[..], &["--scheme", "bip86"]].concat(),
            &single.policy(),
        ),
        verify("bip86", &[A], RIGHT, &single.all()),
        run("restore", &account, &cards),
        run(
            "restore",
            &[&right[..], &["--scheme", "wsh-multi"]].concat(),
            &cards,
        ),
    ] {
        assert_eq!((r.code, r.out.as_str()), (2, ""), "{}", r.err);
        assert!(
            r.err
                .ends_with(", or check that this is the right card. Keep the cards.\n"),
            "{}",
            r.err
        );
    }
}

/// `bundle --import-json` and `import-wallet`: a seed beside a wallet file.
#[test]
fn seed_overlay_names_the_passphrase() {
    let dir = tempfile::tempdir().unwrap();
    let from = format!("phrase={A}");
    let words = [
        &[
            "--scheme",
            "bip84",
            "--from",
            from.as_str(),
            "--format",
            "descriptor",
        ],
        RIGHT,
    ]
    .concat();
    let r = run("restore", &words, &[]);
    assert_eq!(r.code, 0, "{}", r.err);
    let file = dir.path().join("wallet.txt");
    std::fs::write(&file, r.out).unwrap();
    let file = file.to_str().unwrap();
    let import = ["--format", "descriptor", "--blob", file];
    let r = run("import-wallet", &[&import[..], &["--json"]].concat(), &[]);
    assert_eq!(r.code, 0, "{}", r.err);
    let envelope = dir.path().join("wallet.json");
    std::fs::write(&envelope, r.out).unwrap();
    let slot = format!("@0.phrase={A}");
    let base = [
        "--import-json",
        envelope.to_str().unwrap(),
        "--slot",
        slot.as_str(),
    ];
    let end = "Either the wallet was made with another BIP-39 passphrase than this run used (import-wallet uses none), or the seed is not this cosigner's. Keep the cards.";
    for r in [
        run("bundle", &[&base[..], WRONG].concat(), &[]),
        run("bundle", &base, &[]),
        run(
            "import-wallet",
            &[&import[..], &["--slot", &slot]].concat(),
            &[],
        ),
    ] {
        assert_eq!((r.code, r.out.as_str()), (1, ""), "{}", r.err);
        assert!(r.err.lines().last().unwrap().ends_with(end), "{}", r.err);
    }
    assert_eq!(run("bundle", &[&base[..], RIGHT].concat(), &[]).code, 0);
}
