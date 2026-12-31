//! Smaller mends for 0.118.0: what a command says about a flag, a card or a file that it
//! did not use, did not check or could not read.

use assert_cmd::Command;
use serde_json::{json, Value};

const A: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                 abandon about";
const B: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
const FP_A: &str = "73c5da0a";
const FP_B: &str = "3f635a63";
/// `A` at m/84h/0h/0h.
const XPUB_A: &str = "xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V";

fn mnemonic(args: &[&str], stdin: &str) -> (i32, String, String) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .env("SEED_A", A)
        .env("SEED_B", B)
        .arg("--allow-argv-secret")
        .args(args)
        .write_stdin(stdin.to_string())
        .output()
        .unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    let code = out.status.code().unwrap();
    (code, text(out.stdout), text(out.stderr))
}

fn ok(args: &[&str]) -> (String, String) {
    let (code, stdout, stderr) = mnemonic(args, "");
    assert_eq!(code, 0, "{args:?}: {stderr}");
    (stdout, stderr)
}

fn bundle(args: &[&str]) -> (Value, String) {
    let args: Vec<&str> = ["bundle", "--network", "mainnet", "--json"]
        .iter()
        .chain(args)
        .copied()
        .collect();
    let (stdout, stderr) = ok(&args);
    (serde_json::from_str(&stdout).unwrap(), stderr)
}

const SINGLE: [&str; 4] = ["--scheme", "bip84", "--slot", "@0.phrase=@env:SEED_A"];
const MULTI: [&str; 10] = [
    "--scheme",
    "wsh-sortedmulti",
    "--threshold",
    "2",
    "--multisig-path-family",
    "bip48",
    "--slot",
    "@0.phrase=@env:SEED_A",
    "--slot",
    "@1.phrase=@env:SEED_B",
];

fn template(args: &[&str]) -> Value {
    bundle(&[args, &["--md1-form", "template"]].concat()).0
}

fn strings(v: &Value) -> Vec<String> {
    let list = v.as_array().unwrap().iter();
    list.map(|s| s.as_str().unwrap().to_string()).collect()
}

/// The strings of a key card for `--cosigner`, each with its slot.
fn at(slot: usize, card: &Value) -> Vec<String> {
    let card = strings(card);
    card.iter().map(|c| format!("@{slot}={c}")).collect()
}

/// `flag` before each string.
fn each(flag: &str, cards: &[String]) -> Vec<String> {
    let pairs = cards.iter().flat_map(|c| [flag.to_string(), c.clone()]);
    pairs.collect()
}

fn with<'a>(head: &[&'a str], cards: &'a [Vec<String>], tail: &[&'a str]) -> Vec<&'a str> {
    let cards = cards.iter().flatten().map(String::as_str);
    head.iter()
        .copied()
        .chain(cards)
        .chain(tail.iter().copied())
        .collect()
}

/// `card` with the character at `at` replaced by another of the alphabet.
fn spoiled(card: &str, at: usize) -> String {
    let new = if &card[at..=at] == "q" { "p" } else { "q" };
    format!("{}{new}{}", &card[..at], &card[at + 1..])
}

fn with_checksum(descriptor: &str) -> String {
    let mut sum = miniscript::descriptor::checksum::Engine::new();
    sum.input(descriptor).unwrap();
    format!("{descriptor}#{}", sum.checksum())
}

fn file(text: &str) -> tempfile::NamedTempFile {
    let f = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(f.path(), text).unwrap();
    f
}

fn import(format: &str, blob: &str) -> (i32, String, String) {
    let f = file(blob);
    let path = f.path().to_str().unwrap();
    let args = [
        "import-wallet",
        "--network",
        "mainnet",
        "--json",
        "--format",
        format,
        "--blob",
        path,
    ];
    mnemonic(&args, "")
}

// ----- restore and verify-bundle -----

const RESTORE: [&str; 4] = ["restore", "--network", "mainnet", "--json"];

#[test]
fn restore_from_a_template_says_in_json_whether_it_was_checked() {
    let status = |cards: &[Vec<String>], tail: &[&str]| {
        let (stdout, _) = ok(&with(&RESTORE, cards, tail));
        let v: Value = serde_json::from_str(&stdout).unwrap();
        v["verification"].clone()
    };
    let own = ["--from", "phrase=@env:SEED_A"];
    let md1 = [each("--md1", &strings(&template(&SINGLE)["md1"]))];
    for (more, want, fingerprint) in [
        (&[][..], "unverified", None),
        (&["--expect-fingerprint", FP_A], "verified", Some(true)),
        (
            &["--expect-fingerprint", "deadbeef", "--allow-mismatch"],
            "overridden",
            Some(false),
        ),
    ] {
        let got = status(&md1, &[&own, more].concat());
        let checks = json!({
            "master_fingerprint": fingerprint,
            "account_xpub": null,
            "wallet_id": null,
            "key_card": null,
        });
        assert_eq!(got, json!({ "status": want, "checks": checks }), "{more:?}");
    }
    // The fingerprint is the seed's: which account it is, only the card or you can say.
    let tail = [&own[..], &["--expect-fingerprint", FP_A, "--account", "5"]].concat();
    let (_, stderr) = ok(&with(&RESTORE, &md1, &tail));
    let note = "note: --expect-fingerprint is the seed's, and says nothing of the account: this \
                card states no path. Compare the first address.";
    assert!(stderr.contains(note), "{stderr}");

    let two = template(&MULTI);
    let cards = [
        each("--md1", &strings(&two["md1"])),
        each("--cosigner", &at(1, &two["mk1"][1])),
    ];
    let checks = |cards: Option<bool>| json!({"search_address": null, "wallet_id": null, "key_cards": cards});
    assert_eq!(
        status(&cards, &own),
        json!({ "status": "verified", "checks": checks(Some(true)) })
    );
    // A bare key: no card names the wallet.
    let key = two["multisig"]["cosigners"][1]["xpub"].as_str().unwrap();
    let cards = [
        each("--md1", &strings(&two["md1"])),
        vec![format!("--cosigner=@1={key}")],
    ];
    assert_eq!(
        status(&cards, &own),
        json!({ "status": "unverified", "checks": checks(None) })
    );
}

#[test]
fn restore_refuses_a_flag_that_a_card_with_its_keys_leaves_unread() {
    let two = bundle(&MULTI).0;
    let md1 = [each("--md1", &strings(&two["md1"]))];
    let search = "each key has its place, so nothing is searched. Compare an address that you \
                  know with those that restore shows";
    let paths = "the card states the paths";
    for (flags, why) in [
        (&["--own-account-max", "3"][..], search),
        (&["--search-cosigner-subset"], search),
        (&["--recalibrate-threads"], search),
        (&["--allow-search-time", "5"], search),
        (&["--search-chain", "change"], search),
        (&["--account", "2"], paths),
        (&["--account", "2", "--scheme", "wsh-sortedmulti"], paths),
        (&["--account", "0", "--format", "bitcoin-core"], paths),
        (&["--language", "french"], "no seed is given with --from"),
    ] {
        let (code, stdout, stderr) = mnemonic(&with(&RESTORE, &md1, flags), "");
        let want = format!(
            "{0} does not apply to an md1 card that holds its keys: {why}; drop {0}.",
            flags[0]
        );
        assert_eq!((code, stdout.as_str()), (64, ""), "{flags:?}: {stderr}");
        assert!(stderr.contains(&want), "{flags:?}: {stderr}");
    }
}

#[test]
fn restore_checks_scheme_and_fingerprint_of_a_card_with_its_keys() {
    let two = bundle(&MULTI).0;
    let md1 = [each("--md1", &strings(&two["md1"]))];
    let run = |tail: &[&str]| mnemonic(&with(&RESTORE, &md1, tail), "");
    let status = |stdout: &str| {
        serde_json::from_str::<Value>(stdout).unwrap()["verification"]["status"].clone()
    };

    let (code, _, stderr) = run(&["--scheme", "wsh-sortedmulti"]);
    assert_eq!(code, 0, "{stderr}");
    let (code, _, stderr) = run(&["--scheme", "tr-sortedmulti-a"]);
    assert_eq!(code, 2, "{stderr}");
    assert!(
        stderr.contains("--md1 is a wsh-sortedmulti card, and --scheme names tr-sortedmulti-a"),
        "{stderr}"
    );

    let (code, stdout, stderr) = run(&["--expect-fingerprint", FP_B]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(status(&stdout), "unverified");
    assert!(
        stderr.contains(&format!(
            "note: --expect-fingerprint {FP_B} is what the card states for @1. That does not \
             check a key."
        )),
        "{stderr}"
    );
    let (code, stdout, stderr) = run(&["--expect-fingerprint", "deadbeef"]);
    assert_eq!((code, stdout.as_str()), (1, ""), "{stderr}");
    assert!(stderr.contains("MISMATCH"), "{stderr}");
    let (code, stdout, stderr) = run(&["--expect-fingerprint", "deadbeef", "--allow-mismatch"]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(status(&stdout), "overridden");
    assert!(
        stderr.contains(
            "MISMATCH (overridden): no key of this card has the master fingerprint deadbeef."
        ),
        "{stderr}"
    );
}

/// The name in a wallet file has the account of the card's paths, not always 0.
#[test]
fn a_wallet_file_of_a_card_with_its_keys_is_named_by_its_account() {
    let key = |seed: &str, account: &str, script: &str| {
        let from = format!("phrase=@env:{seed}");
        let path = format!("m/48'/0'/{account}'/{script}'");
        let args = ["convert", "--from", &from, "--to", "xpub", "--path", &path];
        let (stdout, _) = ok(&args);
        stdout.trim().rsplit(' ').next().unwrap().to_string()
    };
    for (scheme, script, accounts, name) in [
        ("wsh-sortedmulti", "2", ["3", "3"], "wsh-sortedmulti-3"),
        ("wsh-sortedmulti", "2", ["3", "4"], "wsh-sortedmulti-0"),
        // A Coldcard file keeps 20 characters of a name: the number stays whole.
        (
            "sh-wsh-sortedmulti",
            "1",
            ["12", "12"],
            "sh-wsh-sortedmult-12",
        ),
    ] {
        let slots: Vec<String> = [("SEED_A", FP_A), ("SEED_B", FP_B)]
            .iter()
            .zip(accounts)
            .enumerate()
            .flat_map(|(i, ((seed, fingerprint), account))| {
                [
                    format!("@{i}.xpub={}", key(seed, account, script)),
                    format!("@{i}.fingerprint={fingerprint}"),
                    format!("@{i}.path=m/48'/0'/{account}'/{script}'"),
                ]
            })
            .collect();
        let slots = [each("--slot", &slots)];
        let args = with(&["--scheme", scheme], &slots, &MULTI[2..6]);
        let card = bundle(&args).0;
        let md1 = [each("--md1", &strings(&card["md1"]))];
        let head = ["restore", "--network", "mainnet"];
        let (stdout, _) = ok(&with(&head, &md1, &["--format", "sparrow"]));
        let v: Value = serde_json::from_str(&stdout).unwrap();
        assert_eq!(v["name"], name, "{v}");
        let (stdout, _) = ok(&with(&head, &md1, &["--format", "coldcard"]));
        assert!(stdout.contains(&format!("Name: {name}\n")), "{stdout}");
    }
}

/// A card can state no master fingerprint for a key (00000000): then nothing is wrong, and
/// the seed that holds the key gives it.
#[test]
fn a_card_without_a_fingerprint_is_no_mismatch() {
    let slots = |more: &[&str]| {
        let key = format!("@0.xpub={XPUB_A}");
        let args = [&["--scheme", "bip84", "--slot", &key], more].concat();
        [each("--md1", &strings(&bundle(&args).0["md1"]))]
    };
    let none = slots(&[]);
    let run = |md1: &[Vec<String>], tail: &[&str]| {
        let (code, stdout, stderr) = mnemonic(&with(&RESTORE, md1, tail), "");
        let v: Value = serde_json::from_str(&stdout).unwrap_or(Value::Null);
        (code, v["verification"]["status"].clone(), stderr)
    };
    let seed = ["--from", "phrase=@env:SEED_A", "--expect-fingerprint"];
    let (code, status, stderr) = run(&none, &[&seed[..], &[FP_A]].concat());
    assert_eq!((code, status), (0, json!("verified")), "{stderr}");
    let line = format!(
        "note: --expect-fingerprint {FP_A} is the master fingerprint of the seed that you gave, \
         which holds @0."
    );
    assert!(stderr.contains(&line), "{stderr}");
    let (code, _, stderr) = run(&none, &[&seed[..], &[FP_B]].concat());
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains(FP_A), "{stderr}");
    for expected in [FP_A, "00000000"] {
        let (code, status, stderr) = run(&none, &["--expect-fingerprint", expected]);
        assert_eq!((code, status), (0, json!("unverified")), "{stderr}");
        let line = format!(
            "note: --expect-fingerprint {expected} was not checked: this card states no master \
             fingerprint for @0. To check it, give the seed of that key with --from."
        );
        assert!(stderr.contains(&line), "{stderr}");
    }
    // No key has the master fingerprint 00000000.
    let stated = slots(&["--slot", "@0.fingerprint=73c5da0a"]);
    let (code, _, stderr) = run(&stated, &["--expect-fingerprint", "00000000"]);
    assert_eq!(code, 1, "{stderr}");
}

/// Four bytes of a wallet id also fit another order of the keys: not `verified`.
#[test]
fn a_short_wallet_id_does_not_make_a_template_verified() {
    let card = template(&[&MULTI[..], &["--untied"]].concat());
    let md1 = each("--md1", &strings(&card["md1"]));
    let placed = each("--cosigner", &at(1, &card["mk1"][1]));
    let unplaced = each("--cosigner", &strings(&card["mk1"][1]));
    let run = |key: &Vec<String>, more: &[&str]| {
        let own = ["--from", "phrase=@env:SEED_A"];
        let cards = [md1.clone(), key.clone()];
        let (stdout, _) = ok(&with(&RESTORE, &cards, &[&own[..], more].concat()));
        let v: Value = serde_json::from_str(&stdout).unwrap();
        (
            v["wallet_policy_id"].clone(),
            v["verification"]["status"].clone(),
        )
    };
    let (id, status) = run(&placed, &[]);
    assert_eq!(status, "unverified");
    let id = id.as_str().unwrap();
    for (key, given, want) in [
        (&unplaced, id, "verified"),
        (&unplaced, &id[..8], "unverified"),
        (&placed, id, "verified"),
        (&placed, &id[..2], "unverified"),
    ] {
        assert_eq!(run(key, &["--expect-wallet-id", given]).1, want, "{given}");
    }
}

/// A template set is recomposed from what is given; the cards that were not given were
/// not checked, and "OK" alone does not say so.
#[test]
fn verify_bundle_of_a_template_names_the_cards_that_it_did_not_check() {
    const NO_SEED: &str = "note: no seed card was checked. Supply --ms1 to verify the seed backup.";
    const NO_KEY: &str = "note: no key card was checked as a plate. Supply every string of every \
                          key card with --mk1 to verify them.";
    let two = template(&MULTI);
    let md1 = strings(&two["md1"]);
    let mk1: Vec<String> = [strings(&two["mk1"][0]), strings(&two["mk1"][1])].concat();
    let ms1 = strings(&two["ms1"]);
    let cosigner = each("--cosigner", &at(1, &two["mk1"][1]));
    let own = ["--from", "phrase=@env:SEED_A"];
    let head = ["verify-bundle", "--network", "mainnet"];

    let cards = [each("--md1", &md1), cosigner.clone(), each("--mk1", &mk1)];
    let (_, stderr) = ok(&with(&head, &cards, &own));
    assert!(stderr.contains(NO_SEED), "{stderr}");
    assert!(!stderr.contains(NO_KEY), "{stderr}");

    let positional = [cosigner.clone(), md1.clone()];
    let (_, stderr) = ok(&with(&head, &positional, &own));
    assert!(stderr.contains(NO_SEED), "{stderr}");
    assert!(stderr.contains(NO_KEY), "{stderr}");

    let cards = [
        each("--md1", &md1),
        cosigner,
        each("--mk1", &mk1),
        each("--ms1", &ms1),
    ];
    let (_, stderr) = ok(&with(&head, &cards, &own));
    assert!(!stderr.contains("card was checked"), "{stderr}");
    assert!(!stderr.contains("seed card(s) checked"), "{stderr}");

    let cards = [each("--md1", &md1), cards[1].clone(), cards[2].clone()];
    let (_, stderr) = ok(&with(
        &head,
        &cards,
        &[&own[..], &["--ms1", &ms1[0]]].concat(),
    ));
    let note = "note: 1 seed card(s) checked, for 2 keys. A seed card that you did not give is \
                not checked.";
    assert!(stderr.contains(note), "{stderr}");
}

// ----- keys to cards -----

const DIFFERENT_SEED: &str = "derives a DIFFERENT seed and a DIFFERENT wallet";

/// The card names its language: the warning that raw entropy loses it does not wait for
/// the flag.
#[test]
fn convert_to_entropy_warns_of_the_language_that_the_card_names() {
    let japanese = "ms10entrsqgqsqqgzqvzq2ps8pqys5zcvp58q7f5xcpw96j53hz";
    for more in [&[][..], &["--language", "japanese"]] {
        let from = format!("ms1={japanese}");
        let args = [&["convert", "--from", &from, "--to", "entropy"], more].concat();
        let (stdout, stderr) = ok(&args);
        assert!(stdout.contains("000102030405060708090a0b0c0d0e0f"));
        assert!(
            stderr.contains("japanese") && stderr.contains(DIFFERENT_SEED),
            "{more:?}: {stderr}"
        );
    }
    let (_, stderr) = ok(&[
        "convert",
        "--from",
        "ms1=ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f",
        "--to",
        "entropy",
    ]);
    assert!(!stderr.contains(DIFFERENT_SEED), "{stderr}");
}

fn master(seed: &str) -> String {
    let from = format!("phrase={seed}");
    let to = ["--to", "xpub", "--path", "m", "--network", "mainnet"];
    let (stdout, _) = ok(&[&["convert", "--from", &from], &to[..]].concat());
    stdout.trim().rsplit(' ').next().unwrap().to_string()
}

#[test]
fn a_descriptor_run_uses_and_checks_the_master_key_of_a_slot() {
    let key = format!("@0.xpub={XPUB_A}");
    let run = |descriptor: &str, seed: &str| {
        let slot = format!("@0.master_xpub={}", master(seed));
        mnemonic(
            &[
                "bundle",
                "--network",
                "mainnet",
                "--json",
                "--descriptor",
                descriptor,
                "--slot",
                &key,
                "--slot",
                &slot,
            ],
            "",
        )
    };
    let (_, stdout, stderr) = run("wpkh(@0[73c5da0a/84h/0h/0h]/<0;1>/*)", A);
    assert!(stdout.contains(FP_A), "{stderr}");
    // Nothing but the master key gives the fingerprint.
    let (_, stdout, stderr) = run("wpkh(@0/<0;1>/*)", A);
    let v: Value = serde_json::from_str(&stdout).unwrap_or_else(|_| panic!("{stderr}"));
    assert!(v.to_string().contains(FP_A), "{v}");
    assert!(!stderr.contains("without the fingerprint"), "{stderr}");
    // Another wallet's master key beside the descriptor's fingerprint.
    let (code, stdout, stderr) = run("wpkh(@0[73c5da0a/84h/0h/0h]/<0;1>/*)", B);
    assert_eq!((code, stdout.as_str()), (2, ""), "{stderr}");
    assert!(
        stderr.contains(&format!(
            "the descriptor states master fingerprint {FP_A} for @0, which is not the \
             fingerprint of the key in --slot @0.master_xpub=, {FP_B}. One of the two is another \
             wallet's. Correct it, or leave one out."
        )),
        "{stderr}"
    );

    let (own, other) = (master(A), master(B));
    let typed = |key: &str| {
        let slots = [
            format!("@0.xpub={XPUB_A}"),
            "@0.path=m/84'/0'/0'".to_string(),
            format!("@0.fingerprint={FP_A}"),
            format!("@0.master_xpub={key}"),
        ];
        let head = ["bundle", "--network", "mainnet", "--json"];
        let tail = ["--descriptor", "wpkh(@0/<0;1>/*)"];
        mnemonic(&with(&head, &[each("--slot", &slots)], &tail), "").0
    };
    assert_eq!((typed(&own), typed(&other)), (0, 2));
    // verify-bundle reads it in the same way.
    let card = bundle(&SINGLE).0;
    let cards = [
        each("--md1", &strings(&card["md1"])),
        each("--mk1", &strings(&card["mk1"])),
    ];
    let verify = |master: &str| {
        let slots = [
            format!("@0.xpub={XPUB_A}"),
            format!("@0.master_xpub={master}"),
        ];
        let head = ["verify-bundle", "--network", "mainnet"];
        let tail = [
            "--descriptor",
            "wpkh(@0[73c5da0a/84h/0h/0h]/<0;1>/*)",
            "--slot",
            &slots[0],
            "--slot",
            &slots[1],
        ];
        mnemonic(&with(&head, &cards, &tail), "")
    };
    let (code, _, stderr) = verify(&own);
    assert_eq!(code, 0, "{stderr}");
    let (code, _, stderr) = verify(&other);
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("--slot @0.master_xpub="), "{stderr}");
}

#[test]
fn bundle_says_whether_the_passphrase_and_the_language_were_used() {
    const USED: &str =
        "note: a passphrase was used. It is on none of the cards: record it separately.";
    const PASSPHRASE: &str =
        "note: the passphrase was not used: this run has keys and no seed. If the seed of one of \
         these keys has a passphrase, the wallet still needs it: record it separately.";
    const LANGUAGE: &str = "note: --language was not used: this run has keys and no seed, so the \
                            cards do not depend on it.";
    let (v, stderr) = bundle(&SINGLE);
    assert_eq!(v["passphrase_used"], false);
    assert!(!stderr.contains("passphrase was"), "{stderr}");
    let (v, stderr) = bundle(&[&SINGLE[..], &["--passphrase", "x y"]].concat());
    assert_eq!(v["passphrase_used"], true);
    assert!(stderr.contains(USED), "{stderr}");

    let slot = format!("@0.xpub={XPUB_A}");
    let keys = [
        "--scheme",
        "bip84",
        "--slot",
        &slot,
        "--slot",
        "@0.fingerprint=73c5da0a",
        "--passphrase",
        "x y",
        "--language",
        "french",
    ];
    let (v, stderr) = bundle(&keys);
    // Nobody here can know it of a seed that was not given.
    assert_eq!(v.get("passphrase_used"), None);
    assert!(stderr.contains(PASSPHRASE), "{stderr}");
    assert!(stderr.contains(LANGUAGE), "{stderr}");
    let (code, stdout, stderr) = mnemonic(
        &[&["bundle", "--network", "mainnet"], &keys[..]].concat(),
        "",
    );
    assert_eq!(code, 0, "{stderr}");
    assert!(!(stdout + &stderr).contains("Language: french"));
    let quiet = ["bundle", "--network", "mainnet", "--no-engraving-card"];
    let (_, stderr) = ok(&[&quiet[..], &SINGLE, &["--passphrase", "x y"]].concat());
    assert!(stderr.contains(USED), "{stderr}");
}

/// BIP 388 has two forms of the last steps, `/**` and `/<M;N>/*`.
#[test]
fn a_bip388_policy_takes_the_form_with_two_numbers() {
    let policy = |t: &str| {
        let text = json!({
            "name": "x",
            "description_template": t,
            "keys_info": [format!("[73c5da0a/84h/0h/0h]{XPUB_A}")],
        });
        text.to_string()
    };
    let cards = |t: &str| {
        let v = bundle(&["--descriptor", &policy(t)]).0;
        (v["md1"].clone(), v["mk1"].clone())
    };
    assert_eq!(cards("wpkh(@0/<0;1>/*)"), cards("wpkh(@0/**)"));
    assert_ne!(cards("wpkh(@0/<2;3>/*)"), cards("wpkh(@0/**)"));
}

#[test]
fn ms_shares_keep_the_language_beside_entropy() {
    let hex = "11".repeat(16);
    let from = format!("entropy={hex}");
    let split = |more: &[&str]| -> Vec<String> {
        let head = ["ms-shares", "split", "--from", &from, "--threshold", "2"];
        let (stdout, _) = ok(&[&head[..], &["--shares", "2"], more].concat());
        let lines = stdout.split_whitespace().filter(|w| w.starts_with("ms1"));
        lines.map(String::from).collect()
    };
    let combine = |shares: &[String]| {
        ok(&with(
            &["ms-shares", "combine"],
            &[each("--share", shares)],
            &[],
        ))
        .0
    };
    let to = ["--to", "phrase", "--language", "japanese"];
    let (phrase, _) = ok(&[&["convert", "--from", &from], &to[..]].concat());
    let phrase = phrase.trim().trim_start_matches("phrase: ");
    let japanese = combine(&split(&["--language", "japanese"]));
    assert!(japanese.contains(phrase), "{japanese} / {phrase}");
    let english = combine(&split(&[]));
    assert!(english.contains("baby mass dust captain"), "{english}");
}

// ----- wallet files -----

/// A wallet that anyone can spend from after a wait: `bundle` says so, and the other two
/// commands that show it say the same.
#[test]
fn import_and_restore_warn_of_a_branch_without_a_signature() {
    const WARNING: &str = "WARNING: sigless-branch: this wallet has a spend path that needs no \
                           signature — anyone who learns the descriptor can move the funds.";
    let descriptor = format!("wsh(or_i(dv:older(10),pk([73c5da0a/84h/0h/0h]{XPUB_A}/<0;1>/*)))");
    let (code, _, stderr) = import("descriptor", &with_checksum(&descriptor));
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stderr.matches(WARNING).count(), 1, "{stderr}");
    let (v, _) = bundle(&["--descriptor", &descriptor]);
    let md1 = [each("--md1", &strings(&v["md1"]))];
    let (_, stderr) = ok(&with(&RESTORE, &md1, &[]));
    assert_eq!(stderr.matches(WARNING).count(), 1, "{stderr}");

    let two = |other: &str| {
        let key = format!("[73c5da0a/84h/0h/0h]{XPUB_A}");
        with_checksum(&format!(
            "wsh(or_i(pk({key}/<0;1>/*),and_v(v:pk({key}/{other}/*),and_v(v:after(1000),after(1700000000)))))"
        ))
    };
    let (code, _, stderr) = import("descriptor", &two("<2;3>"));
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stderr.matches("WARNING: mixed-timelock").count(),
        1,
        "{stderr}"
    );
    let (code, _, stderr) = import("descriptor", &two("<0;1>"));
    assert_eq!(code, 2, "{stderr}");
    assert_eq!(
        stderr.matches("WARNING: repeated-keys").count(),
        1,
        "{stderr}"
    );

    let plain = format!("wsh(pk([73c5da0a/84h/0h/0h]{XPUB_A}/<0;1>/*))");
    let (_, _, stderr) = import("descriptor", &with_checksum(&plain));
    assert!(!stderr.contains("sigless"), "{stderr}");
}

/// The bytes of an extended key: 4 of version, depth, 4 of parent, 4 of child, chain code, key.
fn raw(xpub: &str) -> Vec<u8> {
    bitcoin::base58::decode_check(xpub).unwrap()
}

/// Two copies of one key are one key, whatever depth and parent the copies state.
#[test]
fn build_descriptor_knows_a_key_that_states_another_depth() {
    let mut copy = raw(XPUB_A);
    copy[4..13].fill(0);
    let copy = bitcoin::base58::encode_check(&copy);
    let run = |second: &str| {
        let spec = json!({
            "schema_version": 1,
            "wrapper": "wsh",
            "root": { "multi": { "k": 2, "keys": [
                format!("[73c5da0a/48h/0h/0h/2h]{XPUB_A}"),
                format!("[3f635a63/48h/0h/0h/2h]{second}"),
            ]}},
        });
        let f = file(&spec.to_string());
        mnemonic(
            &["build-descriptor", "--spec", f.path().to_str().unwrap()],
            "",
        )
    };
    let (_, same, same_err) = run(XPUB_A);
    let (_, zeroed, zeroed_err) = run(&copy);
    assert_eq!((same.as_str(), zeroed.as_str()), ("", ""));
    assert!(same_err.contains("more than once"), "{same_err}");
    assert!(zeroed_err.contains("more than once"), "{zeroed_err}");
}

fn sparrow(prefix: [u8; 4], branch: &str) -> String {
    let keys: Vec<Value> = [("SEED_A", FP_A), ("SEED_B", FP_B)]
        .iter()
        .map(|(seed, fp)| {
            let from = format!("phrase=@env:{seed}");
            let path = format!("m/48h/0h/0h/{branch}h");
            let (out, _) = ok(&[
                "convert",
                "--from",
                &from,
                "--to",
                "xpub",
                "--path",
                &path,
                "--network",
                "mainnet",
            ]);
            let mut key = raw(out.trim().rsplit(' ').next().unwrap());
            key[..4].copy_from_slice(&prefix);
            json!({
                "label": fp, "source": "SW_WATCH", "walletModel": "SPARROW",
                "keyDerivation": {
                    "masterFingerprint": fp,
                    "derivationPath": path.replace('h', "'"),
                },
                "extendedPublicKey": bitcoin::base58::encode_check(&key),
            })
        })
        .collect();
    json!({
        "name": "t", "policyType": "MULTI", "scriptType": "P2WSH",
        "defaultPolicy": {
            "name": "Default",
            "miniscript": { "script": "wsh(sortedmulti(2,@0/**,@1/**))" },
        },
        "keystores": keys,
    })
    .to_string()
}

#[test]
fn a_sparrow_file_with_a_multisig_prefix_gives_a_plain_descriptor() {
    let (code, stdout, stderr) = import("sparrow", &sparrow([0x02, 0xaa, 0x7e, 0xd3], "2"));
    assert_eq!(code, 0, "{stderr}");
    let v: Value = serde_json::from_str(&stdout).unwrap();
    let descriptor = v[0]["bundle"]["descriptor"].as_str().unwrap();
    assert!(!descriptor.contains("Zpub"), "{descriptor}");
    // A file cannot say whether a passphrase was used.
    assert_eq!(v[0]["bundle"].get("passphrase_used"), None);
    assert_eq!(descriptor.matches("]xpub").count(), 2, "{descriptor}");
    // The prefix of a sh(wsh()) key in a wsh() wallet.
    let (code, stdout, stderr) = import("sparrow", &sparrow([0x02, 0x95, 0xb4, 0x3f], "1"));
    assert_eq!((code, stdout.as_str()), (2, ""), "{stderr}");
    assert!(stderr.contains("Ypub"), "{stderr}");
    assert!(stderr.contains("correct them in Sparrow"), "{stderr}");
    assert!(!stderr.contains("--scheme"), "{stderr}");
}

#[test]
fn a_file_of_core_or_specter_without_a_checksum_is_noted() {
    let note = |format: &str, program: &str| {
        format!(
            "note: import-wallet: {format}: a descriptor in this file has no #checksum, and \
             {program} writes one, so it is not as {program} wrote it: a wrong character is not \
             noticed here. Compare the first addresses with those that {program} shows."
        )
    };
    let body = format!("wpkh([73c5da0a/84h/0h/0h]{XPUB_A}/<0;1>/*)");
    let receive = format!("wpkh([73c5da0a/84h/0h/0h]{XPUB_A}/0/*)");
    let core = |d: &str| {
        json!({ "wallet_name": "w", "descriptors": [{
            "desc": d, "active": true, "internal": false, "range": [0, 999], "next": 0,
            "timestamp": 0,
        }]})
        .to_string()
    };
    let specter = |d: &str| {
        json!({ "label": "w", "blockheight": 0, "descriptor": d,
                "devices": [{ "type": "other", "label": "a" }] })
        .to_string()
    };
    for (format, program, bare, full) in [
        (
            "bitcoin-core",
            "Bitcoin Core",
            core(&body),
            core(&with_checksum(&body)),
        ),
        (
            "specter",
            "Specter",
            specter(&receive),
            specter(&with_checksum(&receive)),
        ),
    ] {
        let want = note(format, program);
        let (code, _, stderr) = import(format, &bare);
        assert_eq!(code, 0, "{format}: {stderr}");
        assert!(stderr.contains(&want), "{format}: {stderr}");
        let (code, _, stderr) = import(format, &full);
        assert_eq!(code, 0, "{format}: {stderr}");
        assert!(!stderr.contains("#checksum"), "{format}: {stderr}");
    }
}

/// Liana writes the internal key that nobody holds as an extended key without an origin.
#[test]
fn a_liana_taproot_wallet_is_refused_with_the_way_out() {
    use bitcoin::hashes::{sha256, Hash};
    let nobody = |chain_code: [u8; 32]| {
        let mut key = raw(XPUB_A);
        key[4..13].fill(0);
        key[13..45].copy_from_slice(&chain_code);
        let point = "0250929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
        key[45..].copy_from_slice(&hex::decode(point).unwrap());
        bitcoin::base58::encode_check(&key)
    };
    let wallet = |internal: &str, steps: &str| {
        with_checksum(&format!(
            "tr({internal}{steps},and_v(v:pk([73c5da0a/84h/0h/0h]{XPUB_A}/<0;1>/*),older(10)))"
        ))
    };
    const WAY_OUT: &str = "write UNSPENDABLE(liana) in the place of that key and of the /<0;1>/* \
                           after it, and compare the first address of the card (`md address`) \
                           with the wallet's.";
    const NO_CARD: &str = "No card can hold this wallet: keep the descriptor itself.";
    // Liana's chain code is the hash of the keys in the leaves.
    let recipe = sha256::Hash::hash(&raw(XPUB_A)[45..]).to_byte_array();
    for (internal, steps, says, not) in [
        (nobody(recipe), "/<0;1>/*", WAY_OUT, NO_CARD),
        // A card always has <0;1> after that key: with other steps the change addresses differ.
        (nobody(recipe), "/<0;2>/*", NO_CARD, "UNSPENDABLE"),
        (nobody([7; 32]), "/<0;1>/*", NO_CARD, "UNSPENDABLE"),
        (
            master(B),
            "/<0;1>/*",
            "needs its own [fingerprint/path] origin",
            "UNSPENDABLE",
        ),
    ] {
        let (code, _, stderr) = import("descriptor", &wallet(&internal, steps));
        assert_eq!(code, 2, "{stderr}");
        assert!(stderr.contains(says) && !stderr.contains(not), "{stderr}");
    }
    // The same point as a leaf key is no internal key.
    let leaf = with_checksum(&format!(
        "tr([73c5da0a/86h/0h/0h]{XPUB_A}/<0;1>/*,pk({}/<0;1>/*))",
        nobody(recipe)
    ));
    let (code, _, stderr) = import("descriptor", &leaf);
    assert_eq!(code, 2, "{stderr}");
    assert!(!stderr.contains("internal key of this wallet"), "{stderr}");
}

/// A mail program breaks the one line of an encrypted wallet file.
#[test]
fn an_electrum_file_with_line_breaks_is_read() {
    let one_line = include_str!("fixtures/wallet_import/electrum-bie1-storage-bip84.txt").trim();
    let broken = format!("{}\r\n{}\n", &one_line[..64], &one_line[64..]);
    let read = |text: &str| {
        let f = file(text);
        let path = f.path().to_str().unwrap();
        ok(&[
            "import-wallet",
            "--network",
            "mainnet",
            "--blob",
            path,
            "--decrypt-password",
            "satoshi",
        ])
        .0
    };
    assert_eq!(read(&broken), read(one_line));
}

// ----- secrets -----

const WIF: &str = "KyZpNDKnfs94vbrwhJneDi77V6jF64PWPF8x5cdJb8ifgg2DUc9d";
const MINI: &str = "S6c56bnXQiBjk9mqSYE7ykVQ7NzrRy";

#[test]
fn compare_cost_does_not_print_a_private_key_that_stands_for_a_name() {
    let xprv = {
        let mut k = raw(XPUB_A);
        k[..4].copy_from_slice(&[0x04, 0x88, 0xad, 0xe4]);
        k[45] = 0;
        bitcoin::base58::encode_check(&k)
    };
    let nsec = "nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5";
    let ms1 = strings(&bundle(&SINGLE).0["ms1"]).remove(0);
    for (word, what) in [
        (nsec, "a Nostr private key"),
        (ms1.as_str(), "an ms1 card"),
        (WIF, "a WIF private key"),
        (MINI, "a Casascius mini private key"),
        (xprv.as_str(), "an extended private key"),
    ] {
        let policy = format!("pk({word})");
        for (args, stdin) in [
            (&["compare-cost"][..], policy.as_str()),
            (&["compare-cost", "--miniscript", &policy], ""),
        ] {
            let (code, stdout, stderr) = mnemonic(args, stdin);
            assert_eq!((code, stdout.as_str()), (2, ""), "{what}: {stderr}");
            assert!(!stderr.contains(word), "{stderr}");
            assert!(
                stderr.contains(&format!(
                    "compare-cost: a key in the policy looks like {what}. It is not printed here."
                )),
                "{what}: {stderr}"
            );
        }
    }
    ok(&[
        "compare-cost",
        "--miniscript",
        "multi(2,A,B,SomeLongerKeyName)",
    ]);
}

/// A private key typed where a file name or a path belongs: whichever flag it is, neither
/// output holds it.
#[test]
fn a_private_key_in_the_place_of_a_value_is_not_printed() {
    let md1 = strings(&bundle(&SINGLE).0["md1"]).join(" ");
    // A `0` or an `l` that is not base58 is a slip of the pen: the rest is still the key.
    let (mini, wif) = (MINI.replacen('b', "l", 1), WIF.replacen('P', "0", 1));
    for key in [MINI, WIF, &mini, &wif] {
        let origin = format!("@0={key}");
        let (pasted, with_origin) = (format!("{key} "), format!("[73c5da0a/84h/0h/0h]{key}"));
        for args in [
            &["build-descriptor", "--spec", key][..],
            &["build-descriptor", "--spec", &pasted],
            &["bundle", "--network", "mainnet", "--descriptor-file", key],
            &[
                "bundle",
                "--network",
                "mainnet",
                "--descriptor-file",
                &pasted,
            ],
            &["bundle", "--network", "mainnet", "--import-json", &pasted],
            &[
                "restore",
                "--network",
                "mainnet",
                "--md1",
                &md1,
                "--origin",
                &with_origin,
            ],
            &["bundle", "--network", "mainnet", "--import-json", key],
            &["import-wallet", "--network", "mainnet", "--blob", key],
            &[
                "restore",
                "--network",
                "mainnet",
                "--md1",
                &md1,
                "--origin",
                key,
            ],
            &[
                "restore",
                "--network",
                "mainnet",
                "--md1",
                &md1,
                "--origin",
                &origin,
            ],
        ] {
            let (code, stdout, stderr) = mnemonic(args, "");
            assert_ne!(code, 0, "{args:?}");
            assert!(!(stdout + &stderr).contains(key), "{args:?}: {stderr}");
        }
    }
    // A seed where the name of a variable belongs: an ms1 card, also with a letter that
    // codex32 does not have or cut short, and raw entropy.
    let ms1 = strings(&bundle(&SINGLE).0["ms1"])[0].clone();
    let hex = "0c1e24e5917779d297e14d45f14e1a1a".repeat(2);
    for secret in [
        ms1.clone(),
        ms1.replacen('q', "b", 1),
        ms1[..46].to_string(),
        hex,
    ] {
        let from = format!("phrase=@env:{secret}");
        let (code, stdout, stderr) = mnemonic(&["convert", "--from", &from, "--to", "xpub"], "");
        assert_ne!(code, 0);
        assert!(!(stdout + &stderr).contains(&secret), "{stderr}");
    }
}

#[test]
fn seed_xor_says_what_a_missing_share_does() {
    let from = format!("phrase={A}");
    let (stdout, stderr) = ok(&["seed-xor", "split", "--from", &from, "--shares", "3"]);
    let note = "note: mark each share with its number and the count (\"1 of 3\"), and keep the \
                wallet's master fingerprint or first address beside them. If a share is missing, \
                the others still combine to a valid phrase, but of another wallet, and no program \
                can notice it.";
    assert!(stderr.contains(note), "{stderr}");
    let shares: Vec<String> = stdout
        .lines()
        .filter_map(|l| {
            let words: Vec<&str> = l.split(' ').collect();
            let words = &words[words.len().saturating_sub(12)..];
            let whole =
                words.len() == 12 && words.iter().all(|w| w.chars().all(char::is_alphabetic));
            whole.then(|| format!("phrase={}", words.join(" ")))
        })
        .collect();
    assert_eq!(shares.len(), 3, "{stdout}");
    let two = [each("--share", &shares[..2])];
    let (_, stderr) = ok(&with(&["seed-xor", "combine", "--shares", "2"], &two, &[]));
    assert!(
        stderr.contains("if a share is missing, or was substituted"),
        "{stderr}"
    );
}

// ----- damaged cards -----

#[test]
fn a_wrong_word_is_not_called_the_last_word() {
    let from = format!("phrase={}", [&A[..A.len() - 5], "abandon"].concat());
    let (code, _, stderr) = mnemonic(&["convert", "--from", &from, "--to", "entropy"], "");
    assert_ne!(code, 0);
    assert!(
        stderr.contains(
            "BIP-39 checksum failure: one or more words are wrong or out of order. Any word may \
             be the wrong one: do not replace the last word to make the phrase fit"
        ),
        "{stderr}"
    );
}

/// The verbs that read a card and do not repair it name the one that does.
#[test]
fn a_refused_damaged_card_names_repair() {
    let note = |how: &str| {
        format!(
            "note: a card has a wrong, missing or added character. {how} corrects up to 4 wrong \
             ones in each string, and with --max-indel 1 also one that is missing or added."
        )
    };
    let all = note("`mnemonic repair` with all strings of the card");
    let one = bundle(&SINGLE).0;
    let two = bundle(&MULTI).0;

    let from = format!("ms1={}", spoiled(one["ms1"][0].as_str().unwrap(), 20));
    let (code, _, stderr) = mnemonic(&["convert", "--from", &from, "--to", "phrase"], "");
    assert_ne!(code, 0);
    assert!(
        stderr.contains(&note("`mnemonic repair --ms1 -`")),
        "{stderr}"
    );

    let mut md1 = strings(&two["md1"]);
    md1[0] = spoiled(&md1[0], 30);
    let (code, _, stderr) = mnemonic(&with(&RESTORE, &[each("--md1", &md1)], &[]), "");
    assert_ne!(code, 0);
    assert!(stderr.contains(&all), "{stderr}");

    let (code, _, stderr) = mnemonic(&with(&["inspect"], &[md1], &[]), "");
    assert_ne!(code, 0);
    assert!(stderr.contains(&all), "{stderr}");
    let ms1 = one["ms1"][0].as_str().unwrap();
    let from = format!("ms1={}{}", &ms1[..20], &ms1[21..]);
    let (code, _, stderr) = mnemonic(&["convert", "--from", &from, "--to", "phrase"], "");
    assert_ne!(code, 0);
    assert!(
        stderr.contains(&note("`mnemonic repair --ms1 -`")),
        "{stderr}"
    );

    // `ms-shares split` reads a card, `combine` has its own advice for each share.
    let from = format!("ms1={}", spoiled(ms1, 20));
    let args = ["ms-shares", "split", "--from", &from, "--threshold", "2"];
    let (code, _, stderr) = mnemonic(&with(&args, &[], &["--shares", "2"]), "");
    assert_ne!(code, 0);
    assert!(
        stderr.contains(&note("`mnemonic repair --ms1 -`")),
        "{stderr}"
    );
    let from = format!("ms1={ms1}");
    let split = ["ms-shares", "split", "--from", &from];
    let (shares, _) = ok(&with(&split, &[], &["--threshold", "2", "--shares", "2"]));
    let mut shares: Vec<String> = shares.lines().map(String::from).collect();
    shares[1] = spoiled(&shares[1], 30);
    let (code, _, stderr) = mnemonic(
        &with(&["ms-shares", "combine"], &[each("--share", &shares)], &[]),
        "",
    );
    assert_ne!(code, 0);
    assert_eq!(stderr.matches("mnemonic repair").count(), 1, "{stderr}");

    let line = "note: more than 4 characters of one mk1 string are wrong, or some are missing or \
                added. Compare the string with the plate. For one that is missing or added: \
                `mnemonic repair --max-indel 1` with all strings of the card (2 for two, up to \
                4).";
    let mut mk1 = strings(&one["mk1"]);
    let whole = mk1[0].clone();
    mk1[0].insert(20, 'q');
    let (code, _, stderr) = mnemonic(&with(&["inspect"], &[mk1.clone()], &[]), "");
    assert_ne!(code, 0);
    assert!(stderr.contains(line), "{stderr}");
    mk1[0] = whole;
    for at in [20, 30, 40, 50, 60, 70] {
        mk1[0] = spoiled(&mk1[0], at);
    }
    let (code, _, stderr) = mnemonic(&with(&["inspect"], &[mk1], &[]), "");
    assert_ne!(code, 0);
    assert!(stderr.contains(line), "{stderr}");
}

/// Two strings of a card in one value: the value does start with `mk1`.
#[test]
fn two_key_strings_in_one_value_are_not_said_to_start_wrongly() {
    let two = template(&MULTI);
    let card = strings(&two["mk1"][1]).join(" ");
    let cosigner = format!("@1={card}");
    let md1 = [each("--md1", &strings(&two["md1"]))];
    let tail = ["--from", "phrase=@env:SEED_A", "--cosigner", &cosigner];
    let (code, _, stderr) = mnemonic(&with(&RESTORE, &md1, &tail), "");
    assert_ne!(code, 0);
    assert!(!stderr.contains("does not start with"), "{stderr}");
    assert!(
        stderr.contains("the value is not one mk1 string (input withheld)"),
        "{stderr}"
    );
}

/// The search for a dropped character checks one card: the strings of another card that
/// is whole do not stand in its way.
#[test]
fn repair_finds_a_dropped_character_beside_a_whole_card() {
    let two = bundle(&MULTI).0;
    let (first, second) = (strings(&two["mk1"][0]), strings(&two["mk1"][1]));
    let short = format!("{}{}", &second[0][..40], &second[0][41..]);
    let run = |cards: &[&str]| {
        let args = [&["repair"], cards, &["--max-indel", "1"]].concat();
        mnemonic(&args, "")
    };
    let (code, stdout, stderr) = run(&[&first[0], &first[1], &short, &second[1]]);
    assert_eq!(code, 16, "{stderr}");
    assert!(stdout.contains(&second[0]), "{stdout}");
    // One string of another card is not a whole card.
    let (code, _, stderr) = run(&[&first[0], &short, &second[1]]);
    assert_eq!(code, 2, "{stderr}");
    assert!(
        stderr.contains("only one damaged string, and the strings of one card"),
        "{stderr}"
    );
}

#[test]
fn repair_says_that_the_strings_are_from_two_key_cards() {
    let two = bundle(&MULTI).0;
    let (first, second) = (strings(&two["mk1"][0]), strings(&two["mk1"][1]));
    let (_, stderr) = ok(&["repair", &first[0], &second[0]]);
    assert!(
        stderr.contains(
            "repair: INCOMPLETE mk1 chunk set. These strings are from 2 different key cards. \
             Supply the remaining strings to check the whole card."
        ),
        "{stderr}"
    );
    let (_, stderr) = ok(&["repair", &first[0]]);
    assert!(
        stderr.contains("repair: INCOMPLETE mk1 chunk set. Supply the remaining strings"),
        "{stderr}"
    );
}

/// One seed card given more than once is one card that was checked, however it
/// is written.
#[test]
fn verify_bundle_template_counts_each_seed_card_once() {
    const C: &str = "@2.phrase=legal winner thank year wave sausage worth useful legal winner \
                     thank yellow";
    let bundled = ["bundle", "--network", "signet", "--json"];
    let as_template = ["--slot", C, "--md1-form", "template"];
    let (stdout, _) = ok(&[&bundled[..], &MULTI[..], &as_template[..]].concat());
    let three: Value = serde_json::from_str(&stdout).unwrap();
    let cards = [
        each("--md1", &strings(&three["md1"])),
        each("--cosigner", &at(1, &three["mk1"][1])),
        each("--cosigner", &at(2, &three["mk1"][2])),
        each(
            "--mk1",
            &(0..3)
                .flat_map(|i| strings(&three["mk1"][i]))
                .collect::<Vec<_>>(),
        ),
    ];
    let ms1 = strings(&three["ms1"]);
    assert_eq!(ms1.len(), 3);
    let head = ["verify-bundle", "--network", "signet"];
    let verify = |given: &[String]| {
        let given = each("--ms1", given);
        let mut tail = vec!["--from", "phrase=@env:SEED_A"];
        tail.extend(given.iter().map(String::as_str));
        ok(&with(&head, &cards, &tail)).1
    };
    let note = |n: u8| {
        format!(
            "note: {n} seed card(s) checked, for 3 keys. A seed card that you did not give is \
             not checked."
        )
    };
    let fives: Vec<String> = ms1[0]
        .chars()
        .collect::<Vec<_>>()
        .chunks(5)
        .map(|c| c.iter().collect())
        .collect();
    let (spaced, hyphened) = (fives.join(" "), fives.join("-"));
    for (given, n) in [
        (vec![ms1[0].clone()], 1),
        (vec![ms1[0].clone(), ms1[0].clone(), ms1[0].clone()], 1),
        (vec![ms1[0].clone(), ms1[0].to_uppercase()], 1),
        (vec![ms1[0].clone(), spaced, hyphened], 1),
        (vec![ms1[1].clone(), ms1[0].clone(), ms1[1].clone()], 2),
    ] {
        let stderr = verify(&given);
        assert!(stderr.lines().any(|l| l == note(n)), "{given:?}: {stderr}");
    }
    let stderr = verify(&ms1);
    assert!(!stderr.contains("seed card(s) checked"), "{stderr}");
}
