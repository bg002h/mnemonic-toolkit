//! A key card that names its wallet, or not: the step 4 rows of
//! SPEC_mk1_optional_wallet_tie v0.4 (4.2, 5.1, 5.4, 5.5), each under its row's name.
//!
//! The cards of `fixtures/wallet_tie/cards.txt` come from a second program: neither
//! `mnemonic` nor `mk` made them. Wallet one is a 2-of-3 `sortedmulti` of the keys
//! A, B, C (tie 7cb27ebf), wallet two has A, B, D (4bb3aabd); the mix A, C, D would
//! make 4ecb83de. A name with `0` is the untied card of the key.

#![allow(missing_docs)]

use assert_cmd::Command;
use serde_json::Value;
use std::str::FromStr;

const CARDS: &str = include_str!("fixtures/wallet_tie/cards.txt");

const SEED_A: &str = "phrase=abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const SEED_B: &str =
    "phrase=legal winner thank year wave sausage worth useful legal winner thank yellow";

const FIRST_ONE: &str = "tb1qr3az57pxl8z7q6d9q7v0fmeaphuwe3z0ghvkjr457ch4vqwmtkasmn0gme";
const FIRST_TWO: &str = "tb1qmv9kucx4tjtyfwddc3698p2flxqvts89n8kllr0hvdv7qs4z476s70nuf5";
const FIRST_MIX: &str = "tb1q40az9rmmjkv5hx08f7eup75ujt5tumjqyx8u6f33nszv4ka5j3asqkez95";
const SECOND_ONE: &str = "tb1qfd7fatk9l5q75yqft27jsn4uehtkl4eyhalgusnccwtcha362ywskv2che";
const SECOND_TWO: &str = "tb1q80kfzwjz9cu95wgvpd9qr8pmkasr8en00ldsy4f9fqryhug4swns0eek2a";
const SECOND_MIX: &str = "tb1q6g86mt2c4zm4ufph3jpy4vgwzjzht8h0u0sqaa8yr66nu8xuc3rqnz04fd";

const V3: &str = "warning: no key card names its wallet, so nothing shows that these keys belong together. Compare the first two addresses with ones you know before you trust it.";
const V2_END: &str = "Either this wallet was made with a --passphrase and none was given, or the seed is not the one it was made with, or a card or --cosigner key is from another wallet. Keep the cards. If you know that these keys belong together, add --accept-tie-mismatch, and compare the first two addresses before you trust it.";
const V2_END_ONE_KEY: &str = "A card of another wallet may be among them. If you know that these keys belong together, add --accept-tie-mismatch, and compare the first two addresses before you trust it.";
const V2_ORDERS_END: &str = "Either this wallet was made with a --passphrase and none was given, or the seed is not the one it was made with, or a card or --cosigner key is from another wallet, or a card is in the wrong place. Keep the cards. If you know which place each card has, say it with --cosigner @N=; if the wallet they then make is still named by no card, --accept-tie-mismatch goes with it. Compare the first two addresses before you trust it.";
const V2_END_PLACED: &str = "Either this wallet was made with a --passphrase and none was given, or the seed is not the one it was made with, or a card or --cosigner key is from another wallet, or --cosigner @N= puts a card in the wrong place: leave every @N= out, and restore takes the order that a key card names, if there is one. Keep the cards. If you know that these keys belong together and that each card is in its place, add --accept-tie-mismatch, and compare the first two addresses before you trust it.";
const BY_ADDRESS: &str = "Accepted, because this wallet has the address given with --search-address. Another wallet of these keys can share that address: compare a second one with one you know before you trust it.";
const NO_TARGET: &str = "supply a recorded --expect-wallet-id, a --search-address, or explicit --cosigner @N= assignments";

struct Ran {
    code: i32,
    out: String,
    err: String,
}

impl Ran {
    /// stderr has this whole line.
    fn says(&self, line: &str) -> bool {
        self.err.lines().any(|l| l == line)
    }

    fn unverified(&self) -> bool {
        self.err.contains("WITHOUT verifying")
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

/// The strings of a row of the fixture.
fn strings(name: &str) -> Vec<&'static str> {
    CARDS
        .lines()
        .find(|l| l.split('\t').next() == Some(name))
        .unwrap_or_else(|| panic!("no card {name}"))
        .split('\t')
        .nth(3)
        .unwrap()
        .split(' ')
        .collect()
}

/// `restore` of a policy card with seed A; a name `@1=C` places card C.
fn restore(policy: &str, cards: &[&str], more: &[&str]) -> Ran {
    restore_with(Some(SEED_A), policy, cards, more)
}

fn restore_with(seed: Option<&str>, policy: &str, cards: &[&str], more: &[&str]) -> Ran {
    let mut args: Vec<String> = ["restore", "--network", "signet"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    if let Some(s) = seed {
        args.extend(["--from".into(), s.into()]);
    }
    for s in strings(policy) {
        args.extend(["--md1".into(), s.into()]);
    }
    for c in cards {
        let (at, name) = match c.split_once('=') {
            Some((at, name)) => (format!("{at}="), name),
            None => (String::new(), *c),
        };
        for s in strings(name) {
            args.extend(["--cosigner".into(), format!("{at}{s}")]);
        }
    }
    args.extend(more.iter().map(|s| s.to_string()));
    mnemonic(&args.iter().map(String::as_str).collect::<Vec<_>>())
}

const P48: &str = "48'/1'/0'/2'";
const FPS: [(&str, &str); 4] = [
    ("A", "73c5da0a"),
    ("B", "b8688df1"),
    ("C", "28645006"),
    ("D", "3f635a63"),
];

fn descriptor_one() -> String {
    let key = |n: usize| {
        let (name, fp) = FPS[n];
        format!(
            "[{fp}/{P48}]{}/<0;1>/*",
            strings(&format!("tpub_{name}"))[0]
        )
    };
    format!("wsh(sortedmulti(2,{},{},{}))", key(0), key(1), key(2))
}

fn bundle_one(more: &[&str]) -> Ran {
    let d = descriptor_one();
    let mut args = vec!["bundle", "--network", "signet", "--descriptor", &d];
    args.extend(more);
    mnemonic(&args)
}

fn json(r: &Ran) -> Value {
    serde_json::from_str(&r.out).unwrap_or_else(|e| panic!("{e}: {}\n{}", r.out, r.err))
}

/// `verify-bundle` of wallet one with the given cards; keyed: by its descriptor and
/// the policy card that holds the keys, else by the template, seed A and the keys.
fn verify_one(keyed: bool, cards: &[&str], more: &[&str]) -> Ran {
    let d = descriptor_one();
    let xpub = |n: &str| strings(&format!("tpub_{n}"))[0];
    let mut args = vec!["verify-bundle", "--network", "signet"];
    let policy = if keyed {
        args.extend(["--descriptor", &d]);
        "keyed"
    } else {
        args.extend(["--from", SEED_A, "--search-address", FIRST_ONE]);
        args.extend(["--cosigner", xpub("B"), "--cosigner", xpub("C")]);
        "template"
    };
    for s in strings(policy) {
        args.extend(["--md1", s]);
    }
    for c in cards {
        for s in strings(c) {
            args.extend(["--mk1", s]);
        }
    }
    args.extend(more);
    mnemonic(&args)
}

fn rows(r: &Ran, keyed: bool) -> Vec<&str> {
    // The keyed form prints its rows on stdout, a template's on stderr.
    let text = if keyed { &r.out } else { &r.err };
    text.lines()
        .filter(|l| l.contains("mk1_wallet_tie"))
        .collect()
}

// ---- 4.2: bundle

#[test]
fn bundle_default_is_tied() {
    for form in ["policy", "template"] {
        let r = bundle_one(&["--md1-form", form, "--self-check"]);
        assert_eq!(r.code, 0, "{form}: {}", r.err);
        let made: Vec<&str> = r.out.lines().filter(|l| l.starts_with("mk1")).collect();
        let want: Vec<&str> = ["A", "B", "C"].iter().flat_map(|c| strings(c)).collect();
        assert_eq!(made, want, "{form}");
        assert!(
            r.says("note: the 3 key cards name wallet 7cb27ebf"),
            "{}",
            r.err
        );
        let card: Vec<&str> = r.err.lines().filter(|l| l.starts_with('#')).collect();
        let md1 = card.iter().position(|l| l.starts_with("# md1: ")).unwrap();
        assert_eq!(card[md1 + 1], "# wallet tie: 7cb27ebf", "{form}");
        for (i, id) in ["75d4f", "8a9e0", "bddd0"].iter().enumerate() {
            let place = format!("#   @{i}: (no ms1; watch-only),mk1:{id} (");
            assert!(
                card.iter().any(|l| l.starts_with(&place)),
                "{place}\n{}",
                r.err
            );
        }
    }
}

#[test]
fn bundle_untied() {
    for form in ["policy", "template"] {
        let r = bundle_one(&["--md1-form", form, "--untied", "--self-check"]);
        assert_eq!(r.code, 0, "{form}: {}", r.err);
        let made: Vec<&str> = r.out.lines().filter(|l| l.starts_with("mk1")).collect();
        let want: Vec<&str> = ["A0", "B0", "C0"].iter().flat_map(|c| strings(c)).collect();
        assert_eq!(made, want, "{form}");
        assert!(r.says("note: the 3 key cards name no wallet. Nothing on them will show if one is mixed up with a card of another wallet of the same kind."), "{}", r.err);
        assert!(r.says("# wallet tie: none"), "{}", r.err);
        for (i, id) in ["e336c", "3538b", "af232"].iter().enumerate() {
            assert!(r
                .err
                .contains(&format!("@{i}: (no ms1; watch-only),mk1:{id} (")));
        }
        assert!(!r.err.contains("7cb27ebf"), "{}", r.err);
    }
}

/// M8 and M9 stand for one card; the ms1 id of a place is its key card's.
#[test]
fn bundle_of_one_key() {
    let slot = format!("@0.{SEED_A}");
    let args = [
        "bundle",
        "--network",
        "signet",
        "--scheme",
        "bip84",
        "--slot",
        &slot,
    ];
    let r = mnemonic(&args);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(r.says("note: the card names wallet cdd1a3e4"), "{}", r.err);
    for line in ["# ms1: a4ef0", "# mk1: a4ef0", "# wallet tie: cdd1a3e4"] {
        assert!(r.says(line), "{line}\n{}", r.err);
    }
    for s in strings("A84") {
        assert!(r.out.lines().any(|l| l == s), "{}", r.out);
    }
    let r = mnemonic(&[&args[..], &["--untied"]].concat());
    assert!(r.says("note: the card names no wallet. Nothing on it will show if it is mixed up with a card of another wallet of the same kind."), "{}", r.err);
    for line in ["# ms1: 24f0f", "# mk1: 24f0f", "# wallet tie: none"] {
        assert!(r.says(line), "{line}\n{}", r.err);
    }
}

// ---- 5.5: verify-bundle

#[test]
fn verify_bundle_untied_is_skipped() {
    let why = "the card names no wallet";
    for keyed in [true, false] {
        for (cards, untied, last) in [
            (
                ["A0", "B0", "C0"],
                &[0, 1, 2][..],
                "(wallet tie not compared for 3 key cards: they name no wallet)",
            ),
            (
                ["A", "B0", "C"],
                &[1],
                "(wallet tie not compared for 1 key card: it names no wallet)",
            ),
        ] {
            let r = verify_one(keyed, &cards, &[]);
            assert_eq!(r.code, 0, "{}{}", r.out, r.err);
            for i in untied {
                let line = format!("mk1_wallet_tie[{i}]: not checked: {why}");
                let line = if keyed { line } else { format!("- {line}") };
                assert!(
                    rows(&r, keyed).contains(&line.as_str()),
                    "{:?}",
                    rows(&r, keyed)
                );
            }
            if keyed {
                assert_eq!(
                    r.out.lines().last(),
                    Some(format!("result: ok {last}").as_str())
                );
            } else {
                assert_eq!(
                    r.out.lines().next(),
                    Some(format!("OK (multisig template recomposed) {last}").as_str())
                );
            }
            let r = verify_one(keyed, &cards, &["--json"]);
            assert_eq!(r.code, 0);
            let v = json(&r);
            for i in untied {
                let name = format!("mk1_wallet_tie[{i}]");
                let row = v["checks"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|c| c["name"] == name.as_str())
                    .unwrap();
                assert_eq!(row["passed"], serde_json::Value::Null);
                assert_eq!(row["status"], "not checked");
                assert_eq!(row["decode_error"], format!("skipped: {why}"));
            }
        }
    }
}

#[test]
fn verify_bundle_foreign_card() {
    for keyed in [true, false] {
        let mark = |ok: bool, i: usize, text: &str| match (keyed, ok) {
            (true, true) => format!("mk1_wallet_tie[{i}]: ok {text}"),
            (true, false) => format!("mk1_wallet_tie[{i}]: fail {text}"),
            (false, true) => format!("✓ mk1_wallet_tie[{i}]: {text}"),
            (false, false) => format!("✗ mk1_wallet_tie[{i}]: {text}"),
        };
        let right = verify_one(keyed, &["A", "B", "C"], &[]);
        assert_eq!(right.code, 0, "{}{}", right.out, right.err);
        assert_eq!(
            rows(&right, keyed),
            [0, 1, 2].map(|i| mark(true, i, "the card names this wallet (7cb27ebf)"))
        );
        assert!(!right.out.contains("not compared"));

        // All three cards name wallet two.
        let r = verify_one(keyed, &["A_two", "B_two", "C_two"], &[]);
        assert_eq!(r.code, 1, "{}{}", r.out, r.err);
        assert_eq!(
            rows(&r, keyed),
            [0, 1, 2].map(|i| mark(false, i, "the card names 4bb3aabd; this wallet is 7cb27ebf"))
        );

        // Only C's does.
        let r = verify_one(keyed, &["A", "B", "C_two"], &[]);
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        assert_eq!(rows(&r, keyed)[2], mark(true, 2, "the card names 4bb3aabd; another card names this wallet (7cb27ebf). That is right only if its key is also used in 7cb27ebf"));

        // One names wallet two and the others none: no card names this one.
        let r = verify_one(keyed, &["A0", "B0", "C_two"], &[]);
        assert_eq!(r.code, 1);
        assert_eq!(
            rows(&r, keyed)[2],
            mark(false, 2, "the card names 4bb3aabd; this wallet is 7cb27ebf")
        );

        // The card of another key fails whatever it names, or does not name.
        for foreign in ["D", "D0"] {
            let r = verify_one(keyed, &["A", "B", foreign], &[]);
            assert_ne!(r.code, 0, "{foreign}: {}{}", r.out, r.err);
        }
    }
}

/// The template of one key: the key of the card is still compared, tied or not.
#[test]
fn verify_bundle_one_key_template() {
    let slot = format!("@0.{SEED_A}");
    let run = |card: &str, more: &[&str]| {
        let mut args = vec!["verify-bundle", "--network", "signet", "--slot", &slot];
        for s in strings("template_wpkh") {
            args.extend(["--md1", s]);
        }
        for s in strings(card) {
            args.extend(["--mk1", s]);
        }
        args.extend(more);
        mnemonic(&args)
    };
    let r = run("A84", &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(
        r.says("✓ mk1_wallet_tie: the card names this wallet (cdd1a3e4)"),
        "{}",
        r.err
    );
    assert_eq!(
        r.out.lines().next(),
        Some("OK (single-sig template recomposed)")
    );
    let r = run("A84_0", &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(
        r.says("- mk1_wallet_tie: not checked: the card names no wallet"),
        "{}",
        r.err
    );
    assert_eq!(
        r.out.lines().next(),
        Some("OK (single-sig template recomposed) (wallet tie not compared for 1 key card: it names no wallet)")
    );
    let r = run("A84_other", &[]);
    assert_eq!((r.code, r.out.trim()), (1, "mismatch"));
    assert!(
        r.says("✗ mk1_wallet_tie: the card names 072d124e; this wallet is cdd1a3e4"),
        "{}",
        r.err
    );
    for foreign in ["B84_0", "A0", "A"] {
        let r = run(foreign, &[]);
        assert_eq!(
            (r.code, r.out.trim()),
            (1, "mismatch"),
            "{foreign}: {}",
            r.err
        );
    }
}

// ---- 5.5: restore

#[test]
fn restore_tied_is_a_reference() {
    for cards in [["B", "C"], ["C", "B"], ["@1=B", "@2=C"], ["@2=B", "@1=C"]] {
        let r = restore("template", &cards, &[]);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(
            r.out.contains(&format!("first recv: {FIRST_ONE}")),
            "{}",
            r.out
        );
        assert!(
            r.says(
                "note: the keys make wallet 7cb27ebf, and 2 of 2 key cards name it: 8a9e0, bddd0"
            ),
            "{}",
            r.err
        );
        assert!(r.err.contains("✓ wallet-id (completed): "), "{}", r.err);
        assert!(
            !r.err.contains("UNVERIFIED") && !r.unverified(),
            "{}",
            r.err
        );
    }
    // One tied card vouches for the other.
    let r = restore("template", &["B", "C0"], &[]);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(r.says("note: the keys make wallet 7cb27ebf, and 1 of 2 key cards name it: 8a9e0"));
    assert!(r.says("note: key card af232 names no wallet; its key is one of this wallet's"));
    assert!(r.err.contains("✓ wallet-id (completed): ") && !r.unverified());
}

#[test]
fn restore_untied_is_not() {
    let r = restore("template", &["B0", "C0"], &[]);
    assert_eq!((r.code, r.out.as_str()), (2, ""), "{}", r.err);
    let sentence = r.err.find(V3).expect("V3's sentence");
    assert!(r.err.find(NO_TARGET).expect("today's refusal") > sentence);

    let r = restore("template", &["@1=B0", "@2=C0"], &[]);
    assert_eq!(r.code, 0, "{}", r.err);
    let sentence = r.err.find(V3).expect("V3's sentence");
    assert!(r.err.find("WITHOUT verifying").expect("today's warning") > sentence);
    assert!(
        r.err.contains("wallet-id (completed, not compared): "),
        "{}",
        r.err
    );
    assert!(!r.err.contains('✓'), "{}", r.err);
    assert!(r.out.contains(FIRST_ONE));
}

/// A placement that was compared with a wallet id is not called unverified, and
/// restore says whether the whole id was compared or its first bytes only.
#[test]
fn restore_with_an_id_says_how_much_of_it_was_compared() {
    let placed = ["@1=B0", "@2=C0"];
    let r = restore("template", &placed, &[]);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(r.unverified(), "nothing was compared: {}", r.err);
    let id = r
        .err
        .lines()
        .find_map(|l| l.strip_prefix("wallet-id (completed, not compared): "))
        .expect("the id")
        .to_string();
    assert_eq!(id.len(), 32);

    let whole = "note: the whole wallet id given with --expect-wallet-id is this wallet's.";
    for bytes in [16, 15, 4, 1] {
        let given = &id[..2 * bytes];
        let r = restore("template", &placed, &["--expect-wallet-id", given]);
        assert_eq!(r.code, 0, "{bytes}: {}", r.err);
        assert!(!r.unverified(), "{bytes}: {}", r.err);
        assert!(r.out.contains(FIRST_ONE), "{bytes}: {}", r.out);
        let part = format!(
            "note: --expect-wallet-id gave {bytes} of the 16 bytes of a wallet id, and this wallet's id begins with them. Another wallet's can too. The whole id is {id}: compare it with your record."
        );
        assert_eq!(r.says(whole), bytes == 16, "{bytes}: {}", r.err);
        assert_eq!(r.says(&part), bytes != 16, "{bytes}: {}", r.err);
    }

    // Another id: no wallet, and no word that it was compared well.
    let other = format!(
        "{}{}",
        if id.starts_with('0') { "1" } else { "0" },
        &id[1..]
    );
    let r = restore("template", &placed, &["--expect-wallet-id", &other]);
    assert_eq!((r.code, r.out.as_str()), (1, ""), "{}", r.err);
    assert!(r.err.contains("NO MATCH"), "{}", r.err);
    assert!(!r.err.contains("note: the whole wallet id"), "{}", r.err);
    assert!(!r.unverified(), "{}", r.err);
}

/// The two addresses that V3 speaks of are shown, whatever `--count` is.
#[test]
fn restore_untied_shows_two_addresses() {
    let cards = ["@1=C0", "@2=D0"];
    let r = restore("template", &cards, &[]);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(r.out.contains(FIRST_MIX) && !r.out.contains(SECOND_MIX));
    assert!(
        r.says(&shown(1, SECOND_MIX)) && !r.says(&shown(0, FIRST_MIX)),
        "{}",
        r.err
    );
    let r = restore("template", &cards, &["--count", "2"]);
    assert!(r.out.contains(FIRST_MIX) && r.out.contains(SECOND_MIX));
    assert!(!r.err.contains("note: address "), "{}", r.err);
}

#[test]
fn restore_finds_untied_set() {
    let search = ["--search-cosigner-subset", "--search-address", FIRST_ONE];
    let six = ["B0", "C0", "D0", "E0", "F0", "G0"];
    let r = restore("template", &six, &search);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(r.out.contains(&format!("first recv: {FIRST_ONE}")));
    assert!(r.err.contains("✓ wallet-id (completed): "), "{}", r.err);
    let r = restore("template", &[&six[..], &["B0"]].concat(), &search);
    assert_eq!((r.code, r.out.as_str()), (2, ""), "{}", r.err);
    assert!(r.err.contains("duplicate cosigner keys"), "{}", r.err);
}

fn names_another(id: &str, tie: &str, wallet: &str) -> String {
    format!("warning: key card {id} names another wallet ({tie}), not the one that these keys make. That is right only if its key is also used in wallet {wallet}. Compare the first two addresses with ones you know before you trust it.")
}

/// The line on an address that `--count` leaves out.
fn shown(i: u32, address: &str) -> String {
    format!("note: address {i} (chain 0, index {i}) is {address} — compare against your wallet software before trusting.")
}

#[test]
fn restore_card_of_another_wallet_is_no_reference() {
    for cards in [["B", "D"], ["@1=B", "@2=D"]] {
        let r = restore("template", &cards, &[]);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(r.out.contains(FIRST_TWO), "{}", r.out);
        assert!(
            r.says("note: the keys make wallet 4bb3aabd, and 1 of 2 key cards name it: 1c2f4"),
            "{}",
            r.err
        );
        assert!(
            r.says(&names_another("8a9e0", "7cb27ebf", "4bb3aabd")),
            "{}",
            r.err
        );
        // The two addresses that the warning speaks of are shown.
        assert!(r.says(&shown(1, SECOND_TWO)), "{}", r.err);
        let two = restore("template", &cards, &["--count", "2"]);
        assert!(two.out.contains(SECOND_TWO) && !two.err.contains("note: address "));
        assert!(r.unverified() && !r.err.contains('✓'), "{}", r.err);
        assert!(
            r.err.contains("wallet-id (completed, not compared): "),
            "{}",
            r.err
        );
    }
}

#[test]
fn restore_foreign_card_is_refused() {
    let facts = "error: the keys make wallet 4ecb83de, and no key card names it: 1c2f4 names 4bb3aabd; bddd0 names 7cb27ebf.";
    let r = restore("template", &["@1=C", "@2=D"], &[]);
    assert_eq!((r.code, r.out.as_str()), (1, ""), "{}", r.err);
    assert!(r.says(&format!("{facts} {V2_END_PLACED}")), "{}", r.err);
    let r = restore("template", &["C", "D"], &[]);
    assert_eq!((r.code, r.out.as_str()), (1, ""), "{}", r.err);
    assert!(r.says(&format!("{facts} {V2_END}")), "{}", r.err);
    // One of the two is untied: still no card names the wallet.
    let r = restore("template", &["@1=C", "@2=D0"], &["--json"]);
    assert_eq!((r.code, r.out.as_str()), (1, ""), "{}", r.err);
}

#[test]
fn restore_accept_flag() {
    let accepted = "warning: the keys make wallet 4ecb83de, and no key card names it: 1c2f4 names 4bb3aabd; bddd0 names 7cb27ebf. Accepted by --accept-tie-mismatch. Compare the first two addresses with ones you know before you trust it.";
    for cards in [["@1=C", "@2=D"], ["C", "D"]] {
        let r = restore("template", &cards, &["--accept-tie-mismatch"]);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(r.out.contains(FIRST_MIX) && r.says(accepted), "{}", r.err);
        assert!(r.unverified() && !r.err.contains('✓'), "{}", r.err);
    }
    // It does nothing in V1 and in V3 (V6).
    for cards in [["B", "C"], ["B0", "C0"], ["@1=B0", "@2=C0"]] {
        let (with, without) = (
            restore("template", &cards, &["--accept-tie-mismatch"]),
            restore("template", &cards, &[]),
        );
        assert_eq!(
            (with.code, with.out, with.err),
            (without.code, without.out, without.err)
        );
    }
}

/// A known address or a recorded id decides: V2 is then a warning, and the JSON says so too.
#[test]
fn restore_target_decides_over_ties() {
    let r = restore(
        "template",
        &["C", "D"],
        &["--json", "--search-address", FIRST_MIX],
    );
    let v: serde_json::Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!(
        v["verification"]["checks"],
        serde_json::json!({"search_address": true, "wallet_id": null, "key_cards": false})
    );
    let facts = "warning: the keys make wallet 4ecb83de, and no key card names it: 1c2f4 names 4bb3aabd; bddd0 names 7cb27ebf.";
    let r = restore("template", &["C", "D"], &["--search-address", FIRST_MIX]);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(r.says(&format!("{facts} {BY_ADDRESS}")), "{}", r.err);
    assert!(
        r.err.contains("✓ wallet-id (completed): ") && !r.unverified(),
        "{}",
        r.err
    );
    let id = r
        .err
        .lines()
        .find_map(|l| l.strip_prefix("✓ wallet-id (completed): "))
        .unwrap()
        .to_string();
    for cards in [["C", "D"], ["@1=C", "@2=D"]] {
        let r = restore("template", &cards, &["--expect-wallet-id", &id]);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(
            r.says(&format!(
                "{facts} Accepted, because this wallet has the id given with --expect-wallet-id."
            )),
            "{}",
            r.err
        );
        assert!(r.err.contains("✓ wallet-id (completed): "), "{}", r.err);
    }
    // A target that does not match is refused as before, whatever the cards name.
    let r = restore("template", &["B", "C"], &["--search-address", FIRST_TWO]);
    assert_eq!((r.code, r.out.as_str()), (1, ""), "{}", r.err);
}

/// `multi` of A, C, B and the wallet that the cards name, `sortedmulti` of A, B,
/// C, have one first address: a policy card of the wrong kind passes a look at
/// one address, so every line that goes on beside a V2 asks for two.
#[test]
fn restore_one_address_is_not_enough_after_a_mismatch() {
    let facts = "warning: the keys make wallet c1571a22, and no key card names it: 8a9e0 names 7cb27ebf; bddd0 names 7cb27ebf.";
    let second = "note: address 1 (chain 0, index 1) is tb1qhleqfp0a4yspzedy69avpe5cfwdgjv33h64qw69940pjzuqvswcsfdz9qc";
    let r = restore(
        "template_multi",
        &["B", "C"],
        &["--search-address", FIRST_ONE],
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(r.says(&format!("{facts} {BY_ADDRESS}")), "{}", r.err);
    assert!(r.err.contains(second), "{}", r.err);
    let args = ["--accept-tie-mismatch"];
    let r = restore("template_multi", &["@2=B", "@1=C"], &args);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(r.out.contains(FIRST_ONE), "{}", r.out);
    assert!(
        r.says(&format!("{facts} Accepted by --accept-tie-mismatch. Compare the first two addresses with ones you know before you trust it.")),
        "{}",
        r.err
    );
    assert!(r.err.contains(second), "{}", r.err);
    // The wallet that the cards name has the same first address and another second one.
    let right = restore("template", &["B", "C"], &["--count", "2"]);
    assert!(
        right.out.contains(FIRST_ONE)
            && !right
                .out
                .contains("tb1qhleqfp0a4yspzedy69avpe5cfwdgjv33h64qw69940pjzuqvswcsfdz9qc"),
        "{}",
        right.out
    );
}

/// Right cards beside a wrong passphrase: the refusal names it as a cause.
#[test]
fn restore_wrong_passphrase_is_a_cause() {
    let cause = "Either --passphrase or the seed is not the one this wallet was made with, or a card or --cosigner key is from another wallet";
    for (policy, cards) in [
        ("template", ["B", "C"]),
        ("template", ["@1=B", "@2=C"]),
        ("template_multi", ["B", "C"]),
    ] {
        let r = restore(policy, &cards, &["--passphrase", "wrong"]);
        assert_eq!((r.code, r.out.as_str()), (1, ""), "{}", r.err);
        assert!(r.err.contains(cause), "{}", r.err);
    }
}

#[test]
fn keyed_policy_untied_card() {
    let note = "note: key card af232 names no wallet; its key is one of this wallet's";
    for seed in [None, Some(SEED_A)] {
        let r = restore_with(seed, "keyed", &["@2=C0"], &[]);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(r.says(note), "{}", r.err);
        assert!(!r.err.contains("no key card names its wallet") && r.out.contains(FIRST_ONE));
        let r = restore_with(seed, "keyed", &["@2=D0"], &[]);
        assert_eq!((r.code, r.out.as_str()), (1, ""), "{}", r.err);
        assert!(r.err.contains("cosigner-key"), "{}", r.err);
        // V7: a card that names others is said, none is refused; if all name it, one line says so.
        let r = restore_with(seed, "keyed", &["@2=C_two"], &[]);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(
            r.says(&names_another("a4b5d", "4bb3aabd", "7cb27ebf")),
            "{}",
            r.err
        );
        assert!(
            r.out.contains(FIRST_ONE) && r.says(&shown(1, SECOND_ONE)),
            "{}",
            r.err
        );
        let r = restore_with(seed, "keyed", &["@2=C"], &[]);
        assert!(
            r.code == 0 && !r.err.contains("warning: key card"),
            "{}",
            r.err
        );
        assert!(!r.err.contains("note: address "), "{}", r.err);
    }
}

/// A document that goes to a file shows no address on the screen: both stand on
/// stderr, whatever `--count` and `--json` are, and each once.
#[test]
fn restore_to_a_file_shows_both_addresses() {
    let dir = tempfile::tempdir().unwrap();
    let mut n = 0;
    let mut to_file = |policy: &str, cards: &[&str], more: &[&str]| {
        n += 1;
        let file = dir.path().join(format!("doc{n}"));
        let out = ["--out", file.to_str().unwrap()];
        let r = restore(policy, cards, &[more, &out].concat());
        assert_eq!((r.code, r.out.as_str()), (0, ""), "{}", r.err);
        assert!(std::fs::metadata(&file).unwrap().len() > 0);
        r
    };
    let counts: [&[&str]; 3] = [&[], &["--count", "0"], &["--count", "2"]];
    for count in counts {
        for json in [&[][..], &["--json"]] {
            let more = [count, json].concat();
            for (policy, cards, first, second) in [
                ("template", &["@1=C0", "@2=D0"][..], FIRST_MIX, SECOND_MIX),
                ("keyed", &["@2=C_two"], FIRST_ONE, SECOND_ONE),
            ] {
                let r = to_file(policy, cards, &more);
                assert!(r.says(&shown(0, first)), "{more:?}: {}", r.err);
                assert!(r.says(&shown(1, second)), "{more:?}: {}", r.err);
                assert_eq!(r.err.matches("note: address ").count(), 2, "{}", r.err);
            }
            let r = to_file("template_wpkh", &["A84_0"], &more);
            assert_eq!(r.err.matches("note: address ").count(), 2, "{}", r.err);
        }
    }
    // `--format` puts the document on stderr beside the file; with `--json` it does not.
    let format = ["--format", "bitcoin-core"];
    let r = to_file("keyed", &["@2=C_two"], &format);
    assert!(
        r.err.contains(&format!("first recv: {FIRST_ONE}")) && !r.says(&shown(0, FIRST_ONE)),
        "{}",
        r.err
    );
    assert!(r.says(&shown(1, SECOND_ONE)), "{}", r.err);
    let r = to_file("keyed", &["@2=C_two"], &[&format[..], &["--json"]].concat());
    assert!(
        r.says(&shown(0, FIRST_ONE)) && r.says(&shown(1, SECOND_ONE)),
        "{}",
        r.err
    );
    // No warning, no address: the file holds what was asked for.
    let r = to_file("template", &["B", "C"], &[]);
    assert!(!r.err.contains("note: address "), "{}", r.err);
}

/// A policy card with every key: a line says that the key cards were compared.
#[test]
fn keyed_policy_says_that_the_cards_name_it() {
    let line = |n: usize, ids: &str| {
        format!("note: the md1 card makes wallet 7cb27ebf, and {n} of {n} key cards name it: {ids}")
    };
    for seed in [None, Some(SEED_A)] {
        let r = restore_with(seed, "keyed", &["@2=C"], &[]);
        assert!(r.code == 0 && r.says(&line(1, "bddd0")), "{}", r.err);
        let r = restore_with(seed, "keyed", &["@1=B", "@2=C"], &["--json"]);
        assert!(r.code == 0 && r.says(&line(2, "8a9e0, bddd0")), "{}", r.err);
        // Only when all do, and when nothing else differs.
        for cards in [&["@1=B", "@2=C0"][..], &["@1=B", "@2=C_two"], &[]] {
            let r = restore_with(seed, "keyed", cards, &[]);
            assert!(r.code == 0 && !r.err.contains("name it"), "{}", r.err);
        }
        let r = restore_with(seed, "keyed", &["@1=B", "@2=D"], &["--allow-mismatch"]);
        assert!(r.code == 0 && !r.err.contains("name it"), "{}", r.err);
    }
}

#[test]
fn restore_order_found_by_tie() {
    // A `multi` wallet with the keys in the order A, C, B; the template says nothing of the order.
    let r = restore("template_multi", &["B_acb", "C_acb"], &[]);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(
        r.says("note: the keys make wallet c1571a22, and 2 of 2 key cards name it: 135e1, 8e52b"),
        "{}",
        r.err
    );
    let at = |fp: &str| r.out.find(fp).unwrap();
    assert!(
        at("73c5da0a") < at("28645006") && at("28645006") < at("b8688df1"),
        "{}",
        r.out
    );
    // Placed by hand in the other order: refused, and the advice of the refusal works.
    let wrong = restore("template_multi", &["@1=B_acb", "@2=C_acb"], &[]);
    assert_eq!((wrong.code, wrong.out.as_str()), (1, ""), "{}", wrong.err);
    assert!(wrong.err.contains(V2_END_PLACED), "{}", wrong.err);
    let right = restore("template_multi", &["@2=B_acb", "@1=C_acb"], &[]);
    assert_eq!((right.code, &right.out), (0, &r.out), "{}", right.err);
}

#[test]
fn restore_several_orders_and_none_is_named() {
    let r = restore("template_multi", &["B", "C0"], &[]);
    assert_eq!((r.code, r.out.as_str()), (1, ""), "{}", r.err);
    assert!(r.says(&format!("error: in none of the 6 orders in which they fit do the keys make a wallet that a key card names: 8a9e0 names 7cb27ebf; af232 names no wallet. {V2_ORDERS_END}")), "{}", r.err);
    // The flag alone chooses no order; with the places it works.
    let r = restore("template_multi", &["B", "C0"], &["--accept-tie-mismatch"]);
    assert_eq!((r.code, r.out.as_str()), (2, ""), "{}", r.err);
    assert!(r.err.contains(NO_TARGET), "{}", r.err);
    let r = restore(
        "template_multi",
        &["@1=B", "@2=C0"],
        &["--accept-tie-mismatch"],
    );
    assert_eq!(r.code, 0, "{}", r.err);
}

#[test]
fn restore_too_many_cards() {
    // The seed takes one of the three places.
    let r = restore("template", &["B", "C", "D"], &[]);
    assert_eq!((r.code, r.out.as_str()), (2, ""), "{}", r.err);
    assert!(r.says("error: 3 key cards for 2 places. By the wallet they name: 4bb3aabd: 1c2f4; 7cb27ebf: 8a9e0, bddd0. Give the cards of one wallet. A wallet made after its cards were cut can need cards from another group: if a group has fewer than 2 cards, try it with cards of the others."), "{}", r.err);
    // The advice, followed.
    assert_eq!(restore("template", &["B", "C"], &[]).code, 0);
    let r = restore("template", &["C0", "D0", "B0"], &[]);
    assert_eq!((r.code, r.out.as_str()), (2, ""), "{}", r.err);
    assert!(r.says("error: 3 key cards for 2 places. By the wallet they name: none: af232, bac70, 3538b. None names its wallet, so restore cannot tell which belong together. If you know an address of the wallet, give each key card once and add --search-cosigner-subset and --search-address. Without one, try 2 cards at a time, each with its place (--cosigner @N=), and compare the first two addresses with ones you know."), "{}", r.err);
    // The whole set of the wallet, the seed's own card among it: that one is to be left out.
    let r = restore("template", &["A", "B", "C"], &[]);
    assert_eq!((r.code, r.out.as_str()), (2, ""), "{}", r.err);
    assert!(r.says("error: key card 75d4f (names 7cb27ebf) holds the key that your seed gives, and one key fills one place: leave this card out."), "{}", r.err);
    // One key on two cards of one wallet, and one origin with two keys, come first.
    let r = restore("template", &["B", "B0", "C"], &[]);
    assert!(r.err.contains("3 key cards for 2 places"), "{}", r.err);
    let r = restore("template", &["B", "B", "C"], &[]);
    assert!(
        r.says("error: key card 8a9e0 (names 7cb27ebf) was given twice: give each key card once."),
        "{}",
        r.err
    );
    let r = restore("template", &["B", "B_two", "A_both", "C"], &[]);
    assert!(
        r.err.contains("holds the key that your seed gives"),
        "{}",
        r.err
    );
    let r = restore("template", &["A_other_key", "D", "A"], &[]);
    assert_eq!((r.code, r.out.as_str()), (2, ""), "{}", r.err);
    let r = restore("template", &["D", "C", "B", "A_other_key"], &[]);
    assert!(r.err.contains("4 key cards for 2 places"), "{}", r.err);
}

#[test]
fn restore_missing_card_two_wallets() {
    let r = restore("template_4", &["C", "D"], &[]);
    assert_eq!((r.code, r.out.as_str()), (2, ""), "{}", r.err);
    let note = r
        .err
        .find("note: key cards 1c2f4 and bddd0 name different wallets")
        .expect("N1");
    assert!(r.err.find("not enough keys").expect("today's refusal") > note);
    for cards in [["B", "C"], ["B", "D0"], ["A_both", "D"]] {
        let r = restore("template_4", &cards, &[]);
        assert!(
            r.code != 0 && !r.err.contains("name different wallets"),
            "{}",
            r.err
        );
    }
}

#[test]
fn restore_one_card_one_place() {
    let r = restore("template_wpkh", &["A84"], &[]);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(
        r.says("note: the key makes wallet cdd1a3e4, and the key card names it: a4ef0"),
        "{}",
        r.err
    );
    let r = restore("template_wpkh", &["A84_0"], &[]);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(r.says("warning: the key card names no wallet, so nothing shows that it belongs to this policy. Compare the first two addresses with ones you know before you trust it."), "{}", r.err);
    assert!(
        r.err.contains(
            "note: address 1 (chain 0, index 1) is tb1qd7spv5q28348xl4myc8zmh983w5jx32cjhkn97"
        ),
        "{}",
        r.err
    );
    let r = restore("template_wpkh", &["A84_other"], &[]);
    assert_eq!((r.code, r.out.as_str()), (1, ""), "{}", r.err);
    assert!(r.says(&format!("error: the keys make wallet cdd1a3e4, and no key card names it: 0e7e0 names 072d124e. {V2_END_ONE_KEY}")), "{}", r.err);
    let r = restore(
        "template_wpkh",
        &["A84_other"],
        &["--accept-tie-mismatch", "--json"],
    );
    let v: serde_json::Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!(v["verification"]["status"], "unverified", "{}", r.err);
    assert_eq!(v["verification"]["checks"]["key_card"], false);
    let r = restore("template_wpkh", &["A84_other"], &["--accept-tie-mismatch"]);
    assert_eq!(r.code, 0, "{}", r.err);
}

// ---- no word that says more than was compared

#[test]
fn no_checked_word_for_untied() {
    let mut said = Vec::new();
    for r in [
        restore("template", &["B0", "C0"], &[]),
        restore("template", &["@1=B0", "@2=C0"], &[]),
        restore("template_wpkh", &["A84_0"], &[]),
        verify_one(true, &["A0", "B0", "C0"], &[]),
        verify_one(false, &["A0", "B0", "C0"], &[]),
        bundle_one(&["--untied"]),
    ] {
        let lines: Vec<String> = format!("{}{}", r.out, r.err)
            .lines()
            .filter(|l| {
                ["key card", "wallet_tie", "wallet tie", "not compared"]
                    .iter()
                    .any(|w| l.contains(w))
            })
            .map(str::to_string)
            .collect();
        assert!(!lines.is_empty(), "{}{}", r.out, r.err);
        said.extend(lines);
    }
    for line in said {
        // T2's own text for one card: "nothing shows that it belongs to this policy".
        let line = line.replace("nothing shows that it belongs to this policy", "");
        // The row of a check that did not run.
        let line = line.replacen(": not checked: ", ": ", 1);
        for word in [
            "checked",
            "confirmed",
            "matches",
            "verified",
            "belongs to this",
            "✓",
        ] {
            assert!(!line.contains(word), "{word}: {line}");
        }
    }
}

// ---- the other readers

#[test]
fn inspect_and_word_card_count_the_ties() {
    for (card, n) in [("A", 1), ("A0", 0), ("A_both", 2)] {
        let s = strings(card);
        let mut args = vec!["inspect"];
        for x in &s {
            args.extend(["--mk1", x]);
        }
        let r = mnemonic(&args);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(
            r.out.lines().any(|l| l == format!("wallet_tie_count: {n}")),
            "{}",
            r.out
        );
        args.push("--json");
        assert_eq!(json(&mnemonic(&args))["wallet_tie_count"], n);
    }
}

/// F5 and T1: what a key card may not say, by name.
#[test]
fn restore_refuses_a_card_of_version_0() {
    let old = [
        "mk1qpn5m7pqqsq4kj90x4eutks2z5zrtp70htq5swgaf7ltmkt8uxhhznqfjlfclnm8pdwwn5cpcpzqh0xrk63qadmjrsp4v6dmqrrm2fy672lc",
        "mk1qpn5m7pp36slxcz3j9hdrd5scw0p9288qcpm9q9axr8972ql9yv225mr42wn06dwa4caqlq4hpw7y",
    ];
    let mut args = vec!["restore", "--network", "signet", "--from", SEED_A];
    args.extend(["--md1", strings("template")[0]]);
    for s in old {
        args.extend(["--cosigner", s]);
    }
    let r = mnemonic(&args);
    assert_eq!((r.code, r.out.as_str()), (2, ""), "{}", r.err);
    assert!(
        r.err
            .contains("mk1 version 0 is not one this release reads (it reads 1)"),
        "{}",
        r.err
    );
}

#[test]
fn convert_to_mk1_names_the_commands_that_make_cards() {
    let from = format!("xpub={}", strings("tpub_A")[0]);
    let r = mnemonic(&[
        "convert",
        "--from",
        &from,
        "--to",
        "mk1",
        "--network",
        "signet",
    ]);
    assert_eq!((r.code, r.out.as_str()), (2, ""), "{}", r.err);
    assert!(r.err.contains("--to mk1 is not offered: make a key card with mk encode, or all cards of a wallet with mnemonic bundle"), "{}", r.err);
}

/// Random sets of key cards (missing, swapped, doubled, one too many, untied, tied
/// to other wallets, of a second wallet of the same shape): the exit code, every
/// line on ties and the first two addresses, against a second program, which wrote
/// `sets.txt` (`scripts/wallet-tie-oracle.py`; its `run` compares any number).
#[test]
fn wallet_tie_random_sets() {
    let file = include_str!("fixtures/wallet_tie/sets.txt");
    let sets: Vec<&str> = file.split("\n\n").filter(|s| s.contains("set ")).collect();
    assert_eq!(sets.len(), 300);
    let bad: Vec<String> = std::thread::scope(|scope| {
        let runs: Vec<_> = sets
            .chunks(sets.len().div_ceil(8))
            .map(|some| scope.spawn(move || some.iter().filter_map(|s| differs(s)).collect()))
            .collect();
        let found = runs.into_iter().map(|t| t.join().unwrap());
        found.collect::<Vec<Vec<String>>>().concat()
    });
    assert!(bad.is_empty(), "{} differ\n{}", bad.len(), bad.join("\n"));
}

/// The run of one set of `sets.txt`, if it differs from what the set says.
fn differs(set: &str) -> Option<String> {
    let of = |tag: &str| -> Vec<&str> {
        let lines = set.lines();
        lines.filter_map(|l| l.strip_prefix(tag)).collect()
    };
    let args = of("arg ");
    let r = mnemonic(&args);
    let said: Vec<String> = match args[0] {
        "bundle" if r.code != 0 => {
            let out = (!r.out.is_empty()).then(|| "stdout".to_string());
            out.into_iter()
                .chain(r.err.lines().map(String::from))
                .collect()
        }
        "bundle" => {
            let cards = json(&r)["mk1"].as_array().unwrap().clone();
            let card = |c: &Value| {
                let strings: Vec<&str> = c
                    .as_array()
                    .unwrap()
                    .iter()
                    .flat_map(Value::as_str)
                    .collect();
                strings.join(" ")
            };
            cards.iter().map(card).collect()
        }
        "verify-bundle" => {
            let (mut rows, mut end) = (Vec::new(), Vec::new());
            for l in r.out.lines() {
                if l.starts_with("mk1_wallet_tie") {
                    rows.push(l.split_once(": ").unwrap().1.to_string());
                } else if l.starts_with("result: ") {
                    end.push(l.to_string());
                }
            }
            rows.sort();
            [rows, end].concat()
        }
        _ => {
            const SAID: [&str; 10] = [
                "note: the keys make wallet",
                "note: the md1 card makes wallet",
                "note: key card",
                "note: address ",
                "warning: key card ",
                "warning: no key card ",
                "warning: the keys make ",
                "warning: explicit ",
                "warning: restore builds ",
                "error: ",
            ];
            let lines = r.err.lines();
            let on_ties = lines.filter(|l| SAID.iter().any(|s| l.starts_with(s)));
            on_ties.map(String::from).collect()
        }
    };
    let want = of("line ");
    let lines_agree = if set.contains("\nany") {
        !said.is_empty()
    } else if want == ["not ok"] {
        !said.iter().any(|l| l.starts_with("result: ok"))
    } else {
        // `~` stands for text that is as before.
        let like = |have: &String, want: &str| match want.split_once('~') {
            Some((a, b)) => {
                have.len() >= a.len() + b.len() && have.starts_with(a) && have.ends_with(b)
            }
            None => have == want,
        };
        said.len() == want.len() && said.iter().zip(&want).all(|(h, w)| like(h, w))
    };
    let code_agrees = match of("exit ")[0] {
        "refused" => (1..=4).contains(&r.code),
        code => r.code.to_string() == code,
    };
    let addresses: Vec<String> = match args[0] {
        "restore" if r.code == 0 => {
            let first = json(&r)["wallets"][0]["first_addresses"].clone();
            let text = |a: &Value| a.as_str().unwrap().to_string();
            first.as_array().unwrap().iter().map(text).collect()
        }
        _ => vec![],
    };
    let agrees = lines_agree && code_agrees && addresses == of("address ");
    (!agrees).then(|| {
        let said = said.join("\n");
        format!(
            "{set}\nGOT exit {} {addresses:?}\n{said}\n{}",
            r.code, r.err
        )
    })
}

/// A `multi` policy card beside cards that name no wallet, or bare keys: the
/// wallet has the address given, and a `sortedmulti` wallet of the same keys can
/// share it. `restore` says so and shows the second address.
#[test]
fn restore_multi_by_one_address_asks_for_a_second() {
    let warning = format!("warning: {BY_ADDRESS}");
    let second = shown(
        1,
        "tb1qhleqfp0a4yspzedy69avpe5cfwdgjv33h64qw69940pjzuqvswcsfdz9qc",
    );
    let target = ["--search-address", FIRST_ONE];
    for cards in [["B0", "C0"], ["tpub_B", "tpub_C"]] {
        let r = restore("template_multi", &cards, &target);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(r.says(&warning) && r.says(&second), "{}", r.err);
        // Four addresses on stdout: the note says which of them to compare.
        let r = restore(
            "template_multi",
            &cards,
            &[&target[..], &["--count", "4"]].concat(),
        );
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(r.says(&warning) && r.says(&second), "{}", r.err);
        let r = restore(
            "template_multi",
            &cards,
            &[&target[..], &["--json"]].concat(),
        );
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(r.says(&warning) && r.says(&second), "{}", r.err);
        // A sorted policy: the `multi` wallet of one order has the address too.
        let r = restore("template", &cards, &target);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(r.says(&warning), "{}", r.err);
        assert_eq!(r.err.matches("note: address ").count(), 1, "{}", r.err);
    }
    // Cards that name the wallet: no second address is asked for.
    let r = restore("template_multi", &["B_acb", "C_acb"], &[]);
    assert_eq!(r.code, 0, "{}", r.err);
    let first = r
        .out
        .lines()
        .find_map(|l| l.trim().strip_prefix("first recv: "))
        .unwrap()
        .to_string();
    let r = restore(
        "template_multi",
        &["B_acb", "C_acb"],
        &["--search-address", &first],
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(!r.err.contains(BY_ADDRESS), "{}", r.err);
    assert!(!r.err.contains("note: address "), "{}", r.err);
}

/// Two keys, D before B: in the `multi` and in the `sortedmulti` wallet addresses
/// 0 and 1 are the same. `restore` shows address 2, the first that they do not
/// share, for either policy card and whatever `--count` prints.
#[test]
fn restore_by_address_shows_one_that_tells_multi_from_sortedmulti() {
    use bitcoin::bip32::Xpub;
    let tpub = |name: &str| strings(&format!("tpub_{name}"))[0].parse::<Xpub>().unwrap();
    let wallet = |sorted: bool, index: u32| two_keys(sorted, [tpub("D"), tpub("B")], index);
    let first = wallet(true, 0);
    assert_eq!(
        (&first, wallet(true, 1)),
        (&wallet(false, 0), wallet(false, 1))
    );
    assert_ne!(wallet(true, 2), wallet(false, 2));
    for sorted in [false, true] {
        let policy = two_key_policy(sorted);
        for count in ["1", "2", "4"] {
            let mut args = vec!["restore", "--network", "signet", "--from", SEED_B];
            args.extend(["--search-address", &first, "--count", count]);
            policy.iter().for_each(|c| args.extend(["--md1", c]));
            strings("D0")
                .iter()
                .for_each(|c| args.extend(["--cosigner", c]));
            let r = mnemonic(&args);
            assert_eq!(r.code, 0, "{}", r.err);
            assert!(r.says(&format!("warning: {BY_ADDRESS}")), "{}", r.err);
            let note = format!(
                "note: address 2 (chain 0, index 2) is {} — compare this one against your wallet \
                 software before trusting: the addresses before it do not tell the two wallets apart.",
                wallet(sorted, 2)
            );
            assert!(r.says(&note), "{note}\n{}", r.err);
        }
        // `verify-bundle` with the same cards says the same.
        let mut args = vec!["verify-bundle", "--network", "signet", "--from", SEED_B];
        args.extend(["--search-address", &first]);
        policy.iter().for_each(|c| args.extend(["--md1", c]));
        strings("D0")
            .iter()
            .for_each(|c| args.extend(["--cosigner", c]));
        for card in ["B0", "D0"] {
            strings(card).iter().for_each(|c| args.extend(["--mk1", c]));
        }
        let r = mnemonic(&args);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(r.says(&format!("warning: {BY_ADDRESS}")), "{}", r.err);
        let note = format!(
            "note: address 2 (chain 0, index 2) is {} ",
            wallet(sorted, 2)
        );
        assert!(r.err.contains(&note), "{note}\n{}", r.err);
    }
}

/// The multisig as one of two leaves in taproot: `sortedmulti_a` can stand there
/// too, so the same is asked.
#[test]
fn restore_by_address_asks_for_a_multisig_in_a_tree_of_two_leaves() {
    use bitcoin::bip32::{ChildNumber, Xpub};
    use miniscript::{DefiniteDescriptorKey, Descriptor};
    const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
    let secp = bitcoin::secp256k1::Secp256k1::verification_only();
    let names = ["B", "A", "C"];
    // The leaves of `multi_a(2,B,A)` or `sortedmulti_a(2,B,A)`, and `pk(C)`.
    let wallet = |sorted: bool, index: u32| {
        let path = [0, index].map(|i| ChildNumber::from_normal_idx(i).unwrap());
        let mut keys = names.map(|n| {
            let key: Xpub = strings(&format!("tpub_{n}"))[0].parse().unwrap();
            let child = key.derive_pub(&secp, &path).unwrap().public_key;
            child.x_only_public_key().0.to_string()
        });
        if sorted {
            keys[..2].sort();
        }
        let [a, b, c] = keys;
        Descriptor::<DefiniteDescriptorKey>::from_str(&format!(
            "tr({NUMS},{{multi_a(2,{a},{b}),pk({c})}})"
        ))
        .unwrap()
        .address(bitcoin::Network::Signet)
        .unwrap()
        .to_string()
    };
    let key = |n: &str| {
        let (_, fp) = FPS.iter().find(|(name, _)| *name == n).unwrap();
        format!("[{fp}/{P48}]{}/<0;1>/*", strings(&format!("tpub_{n}"))[0])
    };
    let [b, a, c] = names.map(key);
    let card = format!("tr({NUMS},{{multi_a(2,{b},{a}),pk({c})}})");
    let bundled = ["bundle", "--network", "signet", "--descriptor", &card];
    let r = mnemonic(&[&bundled[..], &["--md1-form", "template"]].concat());
    assert_eq!(r.code, 0, "{}", r.err);
    // The first address that the two wallets do not share, and one they do.
    let apart = (0..)
        .find(|i| wallet(false, *i) != wallet(true, *i))
        .unwrap();
    let shared = (0..20)
        .find(|i| wallet(false, *i) == wallet(true, *i))
        .unwrap();
    let target = wallet(true, shared);
    let mut args = vec!["restore", "--network", "signet", "--from", SEED_A];
    args.extend(["--search-address", &target]);
    for md1 in r.out.lines().filter(|l| l.starts_with("md1")) {
        args.extend(["--md1", md1]);
    }
    for name in ["B0", "C0"] {
        strings(name)
            .iter()
            .for_each(|c| args.extend(["--cosigner", c]));
    }
    let r = mnemonic(&args);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(r.says(&format!("warning: {BY_ADDRESS}")), "{}", r.err);
    let note = format!(
        "note: address {apart} (chain 0, index {apart}) is {} ",
        wallet(false, apart)
    );
    assert!(r.err.contains(&note), "{note}\n{}", r.err);
}

/// A leaf `multi_a(1,B)` beside the multisig: of one key both kinds are the same
/// script, so that leaf must not keep the other one from being told apart.
#[test]
fn restore_by_address_asks_for_a_multisig_beside_a_leaf_of_one_key() {
    use miniscript::{Descriptor, DescriptorPublicKey};
    const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
    let key = |n: &str| {
        let (_, fp) = FPS.iter().find(|(name, _)| *name == n).unwrap();
        format!("[{fp}/{P48}]{}/<0;1>/*", strings(&format!("tpub_{n}"))[0])
    };
    let [b, a, c] = ["B", "A", "C"].map(key);
    let policy = |kind: &str| format!("tr({NUMS},{{multi_a(1,{b}),{kind}(2,{a},{c})}})");
    let wallet = |kind: &str, index: u32| {
        let both = Descriptor::<DescriptorPublicKey>::from_str(&policy(kind)).unwrap();
        let receive = both.into_single_descriptors().unwrap().remove(0);
        let one = receive.derive_at_index(index).unwrap();
        one.address(bitcoin::Network::Signet).unwrap().to_string()
    };
    let (card, real) = ("multi_a", "sortedmulti_a");
    let apart = (0..)
        .find(|i| wallet(card, *i) != wallet(real, *i))
        .unwrap();
    let shared = (0..20)
        .find(|i| wallet(card, *i) == wallet(real, *i))
        .unwrap();
    let target = wallet(real, shared);
    let policy = policy(card);
    let bundled = ["bundle", "--network", "signet", "--descriptor", &policy];
    let bundled = mnemonic(&[&bundled[..], &["--md1-form", "template"]].concat());
    assert_eq!(bundled.code, 0, "{}", bundled.err);
    let mut args = vec!["--network", "signet", "--from", SEED_A];
    args.extend(["--search-address", &target]);
    for md1 in bundled.out.lines().filter(|l| l.starts_with("md1")) {
        args.extend(["--md1", md1]);
    }
    let (b0, c0) = (strings("B0"), strings("C0"));
    for card in b0.iter().chain(&c0) {
        args.extend(["--cosigner", card]);
    }
    let a0 = strings("A0");
    let plates = [&a0, &b0, &c0].into_iter().flatten();
    let plates: Vec<&str> = plates.flat_map(|card| ["--mk1", card]).collect();
    for r in [
        mnemonic(&[&["restore"], &args[..]].concat()),
        mnemonic(&[&["verify-bundle"], &args[..], &plates[..]].concat()),
    ] {
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(r.says(&format!("warning: {BY_ADDRESS}")), "{}", r.err);
        let note = format!(
            "note: address {apart} (chain 0, index {apart}) is {} ",
            wallet(card, apart)
        );
        assert!(r.err.contains(&note), "{note}\n{}", r.err);
    }
}

/// Keys that end in a bare `/*` make no change addresses. `--search-chain both`,
/// which the NO MATCH note names, finds the receive address all the same.
#[test]
fn restore_by_address_of_a_wallet_without_change_addresses() {
    use miniscript::{Descriptor, DescriptorPublicKey};
    let key = |n: &str| {
        let (_, fp) = FPS.iter().find(|(name, _)| *name == n).unwrap();
        format!("[{fp}/{P48}]{}/*", strings(&format!("tpub_{n}"))[0])
    };
    let policy = format!("wsh(sortedmulti(2,{},{}))", key("A"), key("B"));
    let wallet = Descriptor::<DescriptorPublicKey>::from_str(&policy).unwrap();
    let address = |index: u32| {
        let one = wallet.derive_at_index(index).unwrap();
        one.address(bitcoin::Network::Signet).unwrap().to_string()
    };
    let bundled = ["bundle", "--network", "signet", "--descriptor", &policy];
    let bundled = mnemonic(&[&bundled[..], &["--md1-form", "template"]].concat());
    assert_eq!(bundled.code, 0, "{}", bundled.err);
    let (a0, b0) = (strings("A0"), strings("B0"));
    for index in 0..4 {
        let target = address(index);
        let mut args = vec!["--network", "signet", "--from", SEED_A];
        args.extend(["--search-address", &target, "--search-chain", "both"]);
        for md1 in bundled.out.lines().filter(|l| l.starts_with("md1")) {
            args.extend(["--md1", md1]);
        }
        b0.iter().for_each(|c| args.extend(["--cosigner", c]));
        let plates = a0.iter().chain(&b0).flat_map(|c| ["--mk1", c]);
        let plates: Vec<&str> = plates.collect();
        for r in [
            mnemonic(&[&["restore"], &args[..]].concat()),
            mnemonic(&[&["verify-bundle"], &args[..], &plates[..]].concat()),
        ] {
            assert_eq!(r.code, 0, "address {index}: {}", r.err);
            assert!(r.out.contains(&address(0)), "{}", r.out);
        }
    }
}

/// The receive address at `index` of the 2-of-2 `wsh` wallet of `keys` in this
/// order, by rust-bitcoin alone.
fn two_keys(sorted: bool, keys: [bitcoin::bip32::Xpub; 2], index: u32) -> String {
    use bitcoin::bip32::ChildNumber;
    let secp = bitcoin::secp256k1::Secp256k1::verification_only();
    let path = [0, index].map(|i| ChildNumber::from_normal_idx(i).unwrap());
    let mut keys = keys.map(|k| k.derive_pub(&secp, &path).unwrap().public_key.serialize());
    if sorted {
        keys.sort();
    }
    let script = bitcoin::script::Builder::new()
        .push_int(2)
        .push_slice(keys[0])
        .push_slice(keys[1])
        .push_int(2)
        .push_opcode(bitcoin::opcodes::all::OP_CHECKMULTISIG)
        .into_script();
    bitcoin::Address::p2wsh(&script, bitcoin::Network::Signet).to_string()
}

/// The 2-of-2 policy card of keys B and D, as `bundle` makes it.
fn two_key_policy(sorted: bool) -> Vec<String> {
    let template = if sorted {
        "wsh-sortedmulti"
    } else {
        "wsh-multi"
    };
    let mut args: Vec<String> = ["bundle", "--network", "signet", "--threshold", "2"]
        .into_iter()
        .chain(["--md1-form", "template", "--template", template])
        .map(String::from)
        .collect();
    for (slot, name) in ["B", "D"].iter().enumerate() {
        let (_, fp) = FPS.iter().find(|(n, _)| n == name).unwrap();
        for field in [
            format!("xpub={}", strings(&format!("tpub_{name}"))[0]),
            format!("fingerprint={fp}"),
            format!("path=m/{P48}"),
        ] {
            args.extend(["--slot".to_string(), format!("@{slot}.{field}")]);
        }
    }
    let r = mnemonic(&args.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(r.code, 0, "{}", r.err);
    r.out
        .lines()
        .filter(|l| l.starts_with("md1"))
        .map(String::from)
        .collect()
}

/// The address at `/<chain>/<index>` of the 2-of-3 wallet of `keys` in this
/// order, by rust-bitcoin and miniscript and not by the toolkit.
fn oracle(script: &str, sorted: bool, keys: &[&str], chain: u32, index: u32) -> String {
    use bitcoin::bip32::{ChildNumber, Xpub};
    use miniscript::{DefiniteDescriptorKey, Descriptor};
    let secp = bitcoin::secp256k1::Secp256k1::verification_only();
    let path = [chain, index].map(|i| ChildNumber::from_normal_idx(i).unwrap());
    let mut children: Vec<bitcoin::secp256k1::PublicKey> = keys
        .iter()
        .map(|k| {
            let key: Xpub = k.parse().unwrap();
            key.derive_pub(&secp, &path).unwrap().public_key
        })
        .collect();
    let text = if script == "tr" {
        // `sortedmulti_a` sorts the x-only keys at each address.
        if sorted {
            children.sort_by_key(|k| k.x_only_public_key().0.serialize());
        }
        let hex: Vec<String> = children
            .iter()
            .map(|k| k.x_only_public_key().0.to_string())
            .collect();
        format!(
            "tr(50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0,multi_a(2,{}))",
            hex.join(",")
        )
    } else {
        let hex: Vec<String> = children.iter().map(ToString::to_string).collect();
        let multi = if sorted { "sortedmulti" } else { "multi" };
        let inner = format!("wsh({multi}(2,{}))", hex.join(","));
        if script == "sh-wsh" {
            format!("sh({inner})")
        } else {
            inner
        }
    };
    Descriptor::<DefiniteDescriptorKey>::from_str(&text)
        .unwrap()
        .address(bitcoin::Network::Signet)
        .unwrap()
        .to_string()
}

/// Random `restore --search-address` runs: every script, `multi` and sorted,
/// the real wallet of either kind, keys as cards or bare. Each result, and each
/// ask for a second address, is set against [`oracle`]. The start is fixed and
/// printed.
#[test]
fn random_restores_by_address_agree_with_miniscript() {
    use rand::seq::SliceRandom;
    use rand::{Rng, SeedableRng};
    const START: u64 = 20261231;
    println!("random restores, start {START}");
    let mut rng = rand::rngs::StdRng::seed_from_u64(START);
    let tpub = |name: &str| strings(&format!("tpub_{name}"))[0];

    // The policy card of each script and kind, as `bundle` makes it.
    let mut policies = std::collections::HashMap::new();
    for script in ["wsh", "sh-wsh", "tr"] {
        for sorted in [false, true] {
            let multi = if sorted { "sortedmulti" } else { "multi" };
            let template = match script {
                "tr" => format!("tr-{multi}-a"),
                _ => format!("{script}-{multi}"),
            };
            let mut args: Vec<String> = [
                "bundle",
                "--network",
                "signet",
                "--threshold",
                "2",
                "--md1-form",
                "template",
                "--template",
                &template,
            ]
            .map(String::from)
            .to_vec();
            for (slot, (name, fp)) in FPS.iter().take(3).enumerate() {
                for field in [
                    format!("xpub={}", tpub(name)),
                    format!("fingerprint={fp}"),
                    format!("path=m/{P48}"),
                ] {
                    args.extend(["--slot".to_string(), format!("@{slot}.{field}")]);
                }
            }
            let r = mnemonic(&args.iter().map(String::as_str).collect::<Vec<_>>());
            assert_eq!(r.code, 0, "{template}: {}", r.err);
            let md1: Vec<String> = r
                .out
                .lines()
                .filter(|l| l.starts_with("md1"))
                .map(String::from)
                .collect();
            assert!(!md1.is_empty(), "{template}: {}", r.out);
            policies.insert((script, sorted), md1);
        }
    }

    // [asked for a second address, not asked, refused].
    let mut seen = [0usize; 3];
    for case in 0..240 {
        let script = ["wsh", "sh-wsh", "tr"][rng.gen_range(0..3)];
        let (given_sorted, real_sorted) = (rng.gen_bool(0.3), rng.gen_bool(0.5));
        let mut others = ["B", "C", "D"];
        others.shuffle(&mut rng);
        let others = [others[0], others[1]];
        let mut real = ["A", others[0], others[1]].map(tpub);
        real.shuffle(&mut rng);
        let (chain, index) = (rng.gen_range(0..2), rng.gen_range(0..4));
        let target = oracle(script, real_sorted, &real, chain, index);

        // Untied cards, bare keys, or (for B and C) the cards that name wallet one.
        let tied_at_hand = !others.contains(&"D");
        let kind = rng.gen_range(0..if tied_at_hand { 3 } else { 2 });
        let mut args: Vec<String> = [
            "restore",
            "--network",
            "signet",
            "--from",
            SEED_A,
            "--search-chain",
            "both",
            "--search-address",
            &target,
        ]
        .map(String::from)
        .to_vec();
        for card in &policies[&(script, given_sorted)] {
            args.extend(["--md1".to_string(), card.clone()]);
        }
        for name in others {
            let row = match kind {
                0 => format!("{name}0"),
                1 => format!("tpub_{name}"),
                _ => name.to_string(),
            };
            for value in strings(&row) {
                args.extend(["--cosigner".to_string(), value.to_string()]);
            }
        }
        let r = mnemonic(&args.iter().map(String::as_str).collect::<Vec<_>>());
        let what = format!(
            "case {case}: {script}, policy sorted {given_sorted}, real sorted {real_sorted}, \
             {others:?} kind {kind}, {chain}/{index}: {}",
            r.err
        );

        // Every order of the three keys that the policy card puts at the address.
        let keys = ["A", others[0], others[1]].map(tpub);
        const ORDERS: [[usize; 3]; 6] = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let matches: Vec<[&str; 3]> = ORDERS
            .iter()
            .map(|order| order.map(|i| keys[i]))
            .filter(|order| oracle(script, given_sorted, order, chain, index) == target)
            .collect();
        if matches.is_empty() {
            assert_ne!(r.code, 0, "{what}");
            assert!(!r.out.contains("descriptor:"), "{what}");
            seen[2] += 1;
            continue;
        }
        assert_eq!(r.code, 0, "{what}");
        let line = |start: &str| {
            r.out
                .lines()
                .find_map(|l| l.trim().strip_prefix(start))
                .unwrap_or_else(|| panic!("no {start}: {what}"))
        };
        let restored: Vec<&str> = line("descriptor: ")
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| w.starts_with("tpub"))
            .collect();
        let order = matches
            .iter()
            .find(|order| order.as_slice() == restored)
            .unwrap_or_else(|| panic!("{restored:?} is not at the address: {what}"));
        assert_eq!(
            line("first recv: "),
            oracle(script, given_sorted, order, 0, 0),
            "{what}"
        );
        // Cards that name wallet one vouch for that wallet alone.
        let named = kind == 2 && script == "wsh" && given_sorted;
        // The wallet of the other kind that has the address too, if there is one,
        // and the first receive address that the two do not share.
        let twin = ORDERS
            .iter()
            .map(|order| order.map(|i| keys[i]))
            .find(|order| oracle(script, !given_sorted, order, chain, index) == target);
        let apart = twin.map(|twin| {
            (0..)
                .map(|i| (i, oracle(script, given_sorted, order, 0, i)))
                .find(|(i, address)| *address != oracle(script, !given_sorted, &twin, 0, *i))
                .unwrap()
        });
        let asks = match kind {
            2 => !named,
            _ => twin.is_some(),
        };
        assert_eq!(r.err.contains(BY_ADDRESS), asks, "{what}");
        if let (true, Some((i, address))) = (asks, apart) {
            let note = format!("note: address {i} (chain 0, index {i}) is {address} ");
            assert!(r.err.contains(&note), "{note}: {what}");
        }
        seen[usize::from(!asks)] += 1;
    }
    println!("asked, not asked, refused: {seen:?}");
    assert!(seen.iter().all(|n| *n >= 15), "{seen:?}");
}

/// The `(receive, change)` descriptors of one wallet: `script` with a multisig of
/// `keys` in this order, sorted or not. `trtree` is a taproot tree of two leaves,
/// the multisig of all but the last key and `pk()` of the last.
fn wallet_of(
    script: &str,
    threshold: usize,
    sorted: bool,
    keys: &[&str],
) -> (
    String,
    [miniscript::Descriptor<miniscript::DescriptorPublicKey>; 2],
) {
    const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
    let multi = if sorted { "sortedmulti" } else { "multi" };
    let all = keys.join(",");
    let text = match script {
        "wsh" => format!("wsh({multi}({threshold},{all}))"),
        "sh-wsh" => format!("sh(wsh({multi}({threshold},{all})))"),
        "sh" => format!("sh({multi}({threshold},{all}))"),
        _ => {
            let (last, rest) = keys.split_last().unwrap();
            let rest = rest.join(",");
            format!("tr({NUMS},{{{multi}_a({threshold},{rest}),pk({last})}})")
        }
    };
    let parsed = miniscript::Descriptor::<miniscript::DescriptorPublicKey>::from_str(&text)
        .unwrap_or_else(|e| panic!("{text}: {e}"));
    let single = parsed.into_single_descriptors().unwrap();
    (text, single.try_into().unwrap())
}

fn address_of(
    wallet: &[miniscript::Descriptor<miniscript::DescriptorPublicKey>; 2],
    chain: usize,
    index: u32,
) -> String {
    wallet[chain]
        .derive_at_index(index)
        .unwrap()
        .address(bitcoin::Network::Signet)
        .unwrap()
        .to_string()
}

/// Every order of `0..n`.
fn orders(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return vec![vec![]];
    }
    let mut out = vec![];
    for rest in orders(n - 1) {
        for at in 0..n {
            let mut order = rest.clone();
            order.insert(at, n - 1);
            out.push(order);
        }
    }
    out
}

/// The published BIP-39 test phrases of the keys A to D.
const TWIN_WORDS: [&str; 4] = [
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
    "legal winner thank year wave sausage worth useful legal winner thank yellow",
    "letter advice cage absurd amount doctor acoustic avoid letter advice cage above",
    "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong",
];

/// One case of the test below, from its own seed: what the two commands showed
/// (address 2 or later, address 0 or 1, none, refused) and, when they completed
/// a wallet, its script.
fn twin_case(
    case: usize,
    seed: u64,
    masters: &[bitcoin::bip32::Xpriv; 4],
) -> (usize, Option<&'static str>) {
    use bitcoin::bip32::{DerivationPath, Xpub};
    use rand::seq::SliceRandom;
    use rand::{Rng, SeedableRng};
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
    let secp = bitcoin::secp256k1::Secp256k1::new();
    let script = ["wsh", "sh-wsh", "sh", "trtree"][case % 4];
    let n = rng.gen_range(2..=4);
    let m = if script == "trtree" { n - 1 } else { n };
    let threshold = rng.gen_range(1..=m);
    // A sorted leaf in a tree of two leaves cannot be found by an address
    // (two orders of its keys are one wallet): the policy there is `multi_a`.
    let card_sorted = script != "trtree" && rng.gen_bool(0.5);
    let real_sorted = rng.gen_bool(0.5);

    // One path for all keys: a policy card states the path of each place, so
    // only then is every order of the keys a candidate.
    let account = rng.gen_range(0..100u32);
    let path = format!("48'/1'/{account}'/2'");
    let at: DerivationPath = format!("m/{path}").parse().unwrap();
    let mut who = vec![1, 2, 3];
    who.shuffle(&mut rng);
    who.truncate(n - 1);
    who.insert(0, 0);
    let keys: Vec<String> = who
        .iter()
        .map(|&seed| {
            let xpub = Xpub::from_priv(&secp, &masters[seed].derive_priv(&secp, &at).unwrap());
            format!(
                "[{}/{path}]{xpub}/<0;1>/*",
                masters[seed].fingerprint(&secp)
            )
        })
        .collect();
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let in_order = |order: &[usize]| order.iter().map(|&i| keys[i]).collect::<Vec<_>>();
    let orders = orders(n);

    let chain = rng.gen_range(0..2usize);
    // Below the `--search-addr-max` given further down.
    let index = rng.gen_range(0..8u32);
    let real = orders.choose(&mut rng).unwrap();
    let target = address_of(
        &wallet_of(script, threshold, real_sorted, &in_order(real)).1,
        chain,
        index,
    );
    // The first wallet of a kind, over every order of the keys, that has the
    // address given.
    let fits = |sorted: bool| {
        orders
            .iter()
            .map(|o| wallet_of(script, threshold, sorted, &in_order(o)).1)
            .find(|w| address_of(w, chain, index) == target)
    };
    let found = fits(card_sorted);
    // The wallet of the other kind that has it too, and the first receive
    // address that the two do not share. A multisig of one key has none.
    let apart = found.as_ref().and_then(|w| {
        let twin = fits(!card_sorted)?;
        (0..64)
            .map(|i| (i, address_of(w, 0, i)))
            .find(|(i, address)| *address != address_of(&twin, 0, *i))
    });

    let policy = wallet_of(script, threshold, card_sorted, &keys).0;
    let bundled = mnemonic(&[
        "bundle",
        "--network",
        "signet",
        "--descriptor",
        &policy,
        "--md1-form",
        "template",
        "--untied",
        "--json",
    ]);
    assert_eq!(bundled.code, 0, "{policy}: {}", bundled.err);
    let cards: Value = serde_json::from_str(&bundled.out).unwrap();
    let strings_of = |v: &Value| -> Vec<String> {
        let list = v.as_array().unwrap().iter();
        list.map(|s| s.as_str().unwrap().to_string()).collect()
    };
    let md1 = strings_of(&cards["md1"]);
    let mk1: Vec<Vec<String>> = cards["mk1"]
        .as_array()
        .unwrap()
        .iter()
        .map(strings_of)
        .collect();
    let mut others: Vec<usize> = (1..n).collect();
    others.shuffle(&mut rng);
    let both = rng.gen_bool(0.3);
    let search_chain = match (both, chain) {
        (true, _) => "both",
        (false, 0) => "receive",
        (false, _) => "change",
    };
    let count = ["1", "2", "4"].choose(&mut rng).unwrap();
    let from = format!("phrase={}", TWIN_WORDS[0]);
    let account = account.to_string();
    let mut common = vec!["--network", "signet", "--from", &from];
    common.extend(["--account", &account, "--search-address", &target]);
    common.extend(["--search-chain", search_chain, "--search-addr-max", "8"]);
    md1.iter().for_each(|s| common.extend(["--md1", s]));
    for &i in &others {
        mk1[i].iter().for_each(|s| common.extend(["--cosigner", s]));
    }
    let restore = mnemonic(&[&["restore", "--count", count], &common[..]].concat());
    let mut args = [&["verify-bundle"], &common[..]].concat();
    for card in &mk1 {
        card.iter().for_each(|s| args.extend(["--mk1", s]));
    }
    let verify = mnemonic(&args);

    let what = format!(
        "case {case}: {script} {threshold}/{n}, policy sorted {card_sorted}, real sorted \
         {real_sorted}, {chain}/{index}, --search-chain {search_chain} --count {count}\n\
         restore: {}\nverify-bundle: {}",
        restore.err, verify.err
    );
    let Some(wallet) = found else {
        assert_ne!(restore.code, 0, "{what}");
        assert!(!restore.out.contains("descriptor:"), "{what}");
        assert_ne!(verify.code, 0, "{what}");
        assert!(!verify.out.contains("OK ("), "{what}");
        return (3, None);
    };
    assert_eq!(restore.code, 0, "{what}");
    assert_eq!(verify.code, 0, "{what}");
    assert!(
        verify.out.starts_with("OK (multisig template recomposed)"),
        "{}\n{what}",
        verify.out
    );
    let first = address_of(&wallet, 0, 0);
    assert!(
        restore.out.contains(&format!("first recv: {first}")),
        "{what}"
    );
    assert!(
        verify.out.contains(&format!("first recv:  {first}")),
        "{what}"
    );
    let notes = |ran: &Ran| -> Vec<String> {
        let lines = ran.err.lines().filter(|l| l.starts_with("note: address "));
        lines.map(String::from).collect()
    };
    for ran in [&restore, &verify] {
        match &apart {
            Some((i, address)) => {
                let ask = if *i < 2 {
                    "compare against your wallet software before trusting."
                } else {
                    "compare this one against your wallet software before trusting: the \
                     addresses before it do not tell the two wallets apart."
                };
                let note = format!("note: address {i} (chain 0, index {i}) is {address} — {ask}");
                assert!(ran.says(&format!("warning: {BY_ADDRESS}")), "{what}");
                assert_eq!(notes(ran), [note], "{what}");
            }
            None => {
                assert!(!ran.err.contains(BY_ADDRESS), "{what}");
                assert!(notes(ran).is_empty(), "{what}");
            }
        }
    }
    let shown = match apart {
        Some((i, _)) if i >= 2 => 0,
        Some(_) => 1,
        None => 2,
    };
    (shown, Some(script))
}

/// Random `restore` and `verify-bundle --search-address` runs with untied key
/// cards: 2 to 4 keys of the published phrases at a random account, the address on
/// receive or change. Each case works out from `multi` and `sortedmulti`
/// descriptors alone whether a wallet of each kind has the address, and the first
/// receive address where they differ: both commands must warn and show that one
/// exactly then. The start is fixed and printed.
#[test]
fn random_restores_show_the_first_address_that_tells_multi_from_sortedmulti() {
    use bitcoin::bip32::Xpriv;
    const START: u64 = 20261232;
    const CASES: usize = 120;
    const THREADS: usize = 6;
    println!("random twin restores, start {START}, cases {CASES}");
    let masters = TWIN_WORDS.map(|words| {
        let seed = bip39::Mnemonic::parse(words).unwrap().to_seed("");
        Xpriv::new_master(bitcoin::Network::Signet, &seed).unwrap()
    });
    let ran: Vec<(usize, Option<&str>)> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..THREADS)
            .map(|first| {
                let masters = &masters;
                scope.spawn(move || {
                    (first..CASES)
                        .step_by(THREADS)
                        .map(|case| twin_case(case, START + case as u64, masters))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        threads
            .into_iter()
            .flat_map(|t| t.join().unwrap())
            .collect()
    });
    // Shown at address 2 or later, shown at 0 or 1, silent, refused.
    let mut seen = [0usize; 4];
    let mut completed = std::collections::BTreeMap::new();
    for (shown, script) in ran {
        seen[shown] += 1;
        if let Some(script) = script {
            *completed.entry(script).or_insert(0) += 1;
        }
    }
    println!("shown late, shown early, silent, refused: {seen:?}; completed: {completed:?}");
    assert!(seen.iter().all(|&s| s > 0), "{seen:?}");
    assert_eq!(completed.len(), 4, "{completed:?}");
}
