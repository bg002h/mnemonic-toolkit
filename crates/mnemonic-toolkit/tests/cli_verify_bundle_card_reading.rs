//! How `verify-bundle` reads a card and what it says about it:
//! - `tk-verify-bundle-ms1-uppercase-mismatch`: a card is compared by what it
//!   decodes to, so one engraved in capitals is the same card;
//! - `toolkit-verify-bundle-mk1-stub`: a key card names its wallet, and one of
//!   another wallet is not ok;
//! - `tk-verify-bundle-skipped-says-passed`: a check that did not run never
//!   reads as passed.

use assert_cmd::Command;
use serde_json::Value;

const SEED_A: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const SEED_B: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";

fn run(args: &[String]) -> (i32, String, String) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

fn strs(args: &[&str]) -> Vec<String> {
    args.iter().map(|s| s.to_string()).collect()
}

/// The cards of one run of `bundle`: `mk1` one list per key.
struct Cards {
    ms1: Vec<String>,
    mk1: Vec<Vec<String>>,
    md1: Vec<String>,
}

fn bundle(options: &[&str], phrases: &[&str], form: &str) -> Cards {
    let mut args = strs(&["bundle", "--network", "signet", "--md1-form", form]);
    args.extend(strs(options));
    for (i, p) in phrases.iter().enumerate() {
        args.extend(["--slot".into(), format!("@{i}.phrase={p}")]);
    }
    args.push("--json".into());
    let (code, stdout, stderr) = run(&args);
    assert_eq!(code, 0, "{stderr}");
    let v: Value = serde_json::from_str(&stdout).unwrap();
    let list = |v: &Value| -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().to_string())
            .collect()
    };
    let mk1 = if phrases.len() == 1 {
        vec![list(&v["mk1"])]
    } else {
        v["mk1"].as_array().unwrap().iter().map(list).collect()
    };
    Cards {
        ms1: list(&v["ms1"]),
        mk1,
        md1: list(&v["md1"]),
    }
}

impl Cards {
    fn upper(&self) -> Cards {
        let up = |v: &Vec<String>| v.iter().map(|s| s.to_uppercase()).collect::<Vec<_>>();
        Cards {
            ms1: up(&self.ms1),
            mk1: self.mk1.iter().map(up).collect(),
            md1: up(&self.md1),
        }
    }

    fn flags(&self) -> Vec<String> {
        let mk1 = self.mk1.iter().flatten();
        let all = (self.ms1.iter().map(|s| ("--ms1", s)))
            .chain(mk1.map(|s| ("--mk1", s)))
            .chain(self.md1.iter().map(|s| ("--md1", s)));
        all.flat_map(|(f, s)| [f.to_string(), s.clone()]).collect()
    }
}

const SINGLE: &[&str] = &["--scheme", "bip84"];
const MULTI: &[&str] = &[
    "--scheme",
    "wsh-multi",
    "--threshold",
    "2",
    "--multisig-path-family",
    "bip48",
];

fn verify(options: &[&str], phrases: &[&str], cards: &Cards) -> Vec<String> {
    let mut args = strs(&["verify-bundle", "--network", "signet"]);
    args.extend(strs(options));
    for (i, p) in phrases.iter().enumerate() {
        args.extend(["--slot".into(), format!("@{i}.phrase={p}")]);
    }
    args.extend(cards.flags());
    args
}

#[test]
fn cards_in_capitals_are_the_same_cards() {
    for (options, phrases) in [(SINGLE, &[SEED_A][..]), (MULTI, &[SEED_A, SEED_B][..])] {
        let cards = bundle(options, phrases, "policy").upper();
        let (code, stdout, stderr) = run(&verify(options, phrases, &cards));
        assert_eq!(code, 0, "{options:?}\n{stdout}\n{stderr}");
        assert!(stdout.contains("result: ok"), "{stdout}");
    }
}

#[test]
fn template_cards_in_capitals_are_the_same_cards() {
    let single = bundle(SINGLE, &[SEED_A], "template").upper();
    let (code, stdout, stderr) = run(&verify(&[], &[SEED_A], &single));
    assert_eq!(code, 0, "{stdout}\n{stderr}");

    let multi = bundle(MULTI, &[SEED_A, SEED_B], "template");
    let mut args = strs(&["verify-bundle", "--network", "signet", "--from"]);
    args.push(format!("phrase={SEED_A}"));
    for c in &multi.mk1[1] {
        args.extend(["--cosigner".into(), format!("@1={c}")]);
    }
    args.extend(strs(&["--origin", "m/48'/1'/0'/2'"]));
    args.extend(multi.upper().flags());
    let (code, stdout, stderr) = run(&args);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
}

#[test]
fn an_ms1_of_another_seed_still_fails() {
    let mut cards = bundle(SINGLE, &[SEED_A], "policy").upper();
    cards.ms1 = bundle(SINGLE, &[SEED_B], "policy").upper().ms1;
    let (code, stdout, _) = run(&verify(SINGLE, &[SEED_A], &cards));
    assert_eq!(code, 1, "{stdout}");
    assert!(stdout.contains("ms1_entropy_match: fail"), "{stdout}");
}

/// The same two keys in the other order are another `wsh(multi)` wallet. Its
/// key cards hold the right keys and paths; only the wallet they name differs.
#[test]
fn key_cards_of_another_wallet_fail() {
    let ab = bundle(MULTI, &[SEED_A, SEED_B], "policy");
    let ba = bundle(MULTI, &[SEED_B, SEED_A], "policy");
    let mixed = Cards {
        ms1: ab.ms1.clone(),
        mk1: vec![ba.mk1[1].clone(), ba.mk1[0].clone()],
        md1: ab.md1.clone(),
    };
    let (code, stdout, stderr) = run(&verify(MULTI, &[SEED_A, SEED_B], &mixed));
    assert_eq!(code, 1, "{stdout}\n{stderr}");
    assert!(stdout.contains("result: mismatch"), "{stdout}");
    for i in 0..2 {
        assert!(
            stdout.contains(&format!("mk1_wallet_tie[{i}]: fail")),
            "{stdout}"
        );
    }

    // Single-sig: the same key and path, for another wallet.
    let mut mixed = bundle(SINGLE, &[SEED_A], "policy");
    let refs: Vec<&str> = mixed.mk1[0].iter().map(String::as_str).collect();
    let mut card = mk_codec::decode(&refs).unwrap();
    card.wallet_ties = vec![[0xde, 0xad, 0xbe, 0xef]];
    mixed.mk1 = vec![mk_codec::encode(&card).unwrap()];
    let (code, stdout, stderr) = run(&verify(SINGLE, &[SEED_A], &mixed));
    assert_eq!(code, 1, "{stdout}\n{stderr}");
    assert!(stdout.contains("mk1_wallet_tie: fail"), "{stdout}");
}

/// Key cards made with the wallet's template card name the same wallet: they are
/// the same cards as those of its policy card.
#[test]
fn key_cards_of_this_wallets_template_pass() {
    let policy = bundle(MULTI, &[SEED_A, SEED_B], "policy");
    let template = bundle(MULTI, &[SEED_A, SEED_B], "template");
    assert_eq!(template.mk1, policy.mk1);
    let mixed = Cards {
        ms1: policy.ms1.clone(),
        mk1: template.mk1.clone(),
        md1: policy.md1.clone(),
    };
    let (code, stdout, stderr) = run(&verify(MULTI, &[SEED_A, SEED_B], &mixed));
    assert_eq!(code, 0, "{stdout}\n{stderr}");
}

/// Every row whose check did not run: `passed` is null in the JSON, and the
/// text says "not checked", never "ok".
#[test]
fn a_check_that_did_not_run_does_not_say_passed() {
    // A damaged ms1 (auto-repair off): the seed comparison cannot run.
    let mut damaged = bundle(SINGLE, &[SEED_A], "policy");
    let last = damaged.ms1[0].pop().unwrap();
    damaged.ms1[0].push(if last == 'q' { 'p' } else { 'q' });
    // A string of the mk1 is missing: its comparisons cannot run.
    damaged.mk1[0].pop().unwrap();
    let mut args = strs(&["--no-auto-repair"]);
    args.extend(verify(SINGLE, &[SEED_A], &damaged));
    let (code, stdout, stderr) = run(&args);
    assert_eq!(code, 2, "{stdout}\n{stderr}");
    let skipped = [
        "ms1_entropy_match",
        "mk1_xpub_match",
        "mk1_fingerprint_match",
        "mk1_path_match",
        "mk1_wallet_tie",
    ];
    for name in skipped {
        let row = stdout
            .lines()
            .find(|l| l.starts_with(&format!("{name}:")))
            .unwrap_or_else(|| panic!("no {name} row: {stdout}"));
        assert!(row.starts_with(&format!("{name}: not checked")), "{row}");
    }

    args.push("--json".into());
    let (_, stdout, stderr) = run(&args);
    let v: Value = serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("{e}: {stderr}"));
    for name in skipped {
        let row = v["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name)
            .unwrap();
        assert_eq!(row["passed"], Value::Null, "{row}");
        assert_eq!(row["status"], "not checked", "{row}");
    }
    for row in v["checks"].as_array().unwrap() {
        let want = match &row["passed"] {
            Value::Bool(true) => "ok",
            Value::Bool(false) => "fail",
            _ => "not checked",
        };
        assert_eq!(row["status"], want, "{row}");
    }
}

/// The rows a watch-only seat leaves unchecked say so too, and the run as a
/// whole is still ok.
#[test]
fn a_watch_only_seat_says_not_checked() {
    let cards = bundle(SINGLE, &[SEED_A], "policy");
    let refs: Vec<&str> = cards.mk1[0].iter().map(String::as_str).collect();
    let card = mk_codec::decode(&refs).unwrap();
    let watch = Cards {
        ms1: vec![],
        ..cards
    };
    let mut args = strs(&["verify-bundle", "--network", "signet", "--scheme", "bip84"]);
    args.extend([
        "--slot".into(),
        format!("@0.xpub={}", card.xpub),
        "--slot".into(),
        "@0.fingerprint=73c5da0a".into(),
    ]);
    args.extend(watch.flags());
    let (code, stdout, stderr) = run(&args);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert!(stdout.contains("ms1_decode: not checked"), "{stdout}");
    assert!(
        stdout.contains("ms1_entropy_match: not checked"),
        "{stdout}"
    );
    assert!(stdout.contains("result: ok"), "{stdout}");
}

#[test]
fn omitted_expected_slot_names_the_flag() {
    let cards = bundle(SINGLE, &[SEED_A], "policy");
    let (code, _, err) = run(&verify(SINGLE, &[], &cards));
    assert_ne!(code, 0);
    assert!(err.contains("--slot"), "{err}");
}

#[test]
fn multisig_bad_descriptor_keeps_origin_row() {
    let mut cards = bundle(MULTI, &[SEED_A, SEED_B], "policy");
    cards.md1.pop();
    let mut args = strs(&["--no-auto-repair"]);
    args.extend(verify(MULTI, &[SEED_A, SEED_B], &cards));
    args.push("--json".into());
    let (code, out, err) = run(&args);
    assert_ne!(code, 0);
    let v: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {err}"));
    let row = v["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "md1_origin_match")
        .expect("origin row");
    assert_eq!(row["status"], "not checked");
    assert_eq!(row["passed"], Value::Null);
}
