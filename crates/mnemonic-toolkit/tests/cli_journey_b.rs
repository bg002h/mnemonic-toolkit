//! The second GUI journey's small fixes, toolkit half: J-C1 (the verify-bundle
//! texts), J-I8 (the word position counts from 1) and the note on an md1 card
//! of an earlier release. Published test words only.

#![allow(missing_docs)]

use assert_cmd::Command;

const P: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// `mnemonic bundle` of 0.112.0, `--network testnet --scheme bip84`, from [`P`].
const OLD_MS1: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
const OLD_MK1: [&str; 2] = [
    "mk1pp5nhspqpcqum5dru3eutks2zvzrtp70pm6trteu3ssr0mjvzcsa5rf53k63zcmsnf3z6rfg8rw7dkzpn3glvvquvgpms3re96gd0lngh4st",
    "mk1pp5nhspp3c8mu0myvvm7myaups8nhpplea7jtz09ajyyw48xgqsz02yskjjw7rhm3g2wavsl90q7d",
];
const OLD_MD1: [&str; 3] = [
    "md1fkwsupqpqpm6j8pqqxqqks883w6pg25zpu3ssr0mjvzcsa5rf5sfn48qvmn2cutt",
    "md1fkwsupqtd4z93hpxnz95xjswxaumvyr8z37ccpccsrhz8ql03lv04y7x3v7nh0ze",
    "md1fkwsupq3rrxlke80qvpuacg07005jcne0v3pr4fejqyqn63y95qcngq49s9nrnck",
];
/// The same bundle as 0.112.0's `--json` envelope.
const OLD_JSON: &str = r#"{"schema_version":"4","mode":"full","network":"testnet","template":"bip84","descriptor":null,"account":0,"origin_path":"m/84'/1'/0'","origin_paths":null,"master_fingerprint":"73c5da0a","ms1":["ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f"],"mk1":["mk1pp5nhspqpcqum5dru3eutks2zvzrtp70pm6trteu3ssr0mjvzcsa5rf53k63zcmsnf3z6rfg8rw7dkzpn3glvvquvgpms3re96gd0lngh4st","mk1pp5nhspp3c8mu0myvvm7myaups8nhpplea7jtz09ajyyw48xgqsz02yskjjw7rhm3g2wavsl90q7d"],"md1":["md1fkwsupqpqpm6j8pqqxqqks883w6pg25zpu3ssr0mjvzcsa5rf5sfn48qvmn2cutt","md1fkwsupqtd4z93hpxnz95xjswxaumvyr8z37ccpccsrhz8ql03lv04y7x3v7nh0ze","md1fkwsupq3rrxlke80qvpuacg07005jcne0v3pr4fejqyqn63y95qcngq49s9nrnck"],"multisig":null,"privacy_preserving":false}"#;

const V9_ERR: &str = "error: md1 version 9 is not one this release reads (it reads 1)";
const KEEP_NOTE: &str = "note: md1 cards made by earlier releases show this version. That does not make the card bad: mnemonic 0.112.0 and md 0.24.0 read them. Keep the card, and one of those programs, until you have made a new card and checked it.";
const OTHER_NOTE: &str =
    "note: this does not mean that the card is bad: another release may read it. Keep the card.";

struct Out {
    rc: i32,
    stdout: String,
    stderr: String,
}

fn run_in(args: &[&str], stdin: &str) -> Out {
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(args)
        .write_stdin(stdin.to_string())
        .output()
        .unwrap();
    Out {
        rc: o.status.code().unwrap(),
        stdout: String::from_utf8(o.stdout).unwrap(),
        stderr: String::from_utf8(o.stderr).unwrap(),
    }
}

fn run(args: &[&str]) -> Out {
    run_in(args, "")
}

fn last(s: &str) -> &str {
    s.lines().last().unwrap_or("")
}

fn has_line(s: &str, line: &str) -> bool {
    s.lines().any(|l| l == line)
}

/// The line directly after `line`.
fn line_after<'a>(s: &'a str, line: &str) -> Option<&'a str> {
    let mut it = s.lines();
    it.find(|l| *l == line)?;
    it.next()
}

// ── J-C1. ───────────────────────────────────────────────────────────────────

/// A fresh bundle's `--json` envelope, written to `dir`.
fn bundle_file(dir: &tempfile::TempDir, shape: &[&str]) -> String {
    let mut args = vec!["bundle", "--network", "testnet", "--json"];
    args.extend(shape);
    let o = run(&args);
    // 4 (UNVERIFIED) with its output when the toolkit chose the origin.
    assert!(o.rc == 0 || o.rc == 4, "{}", o.stderr);
    let path = dir.path().join("bundle.json");
    std::fs::write(&path, o.stdout).unwrap();
    path.to_str().unwrap().to_string()
}

fn verify_bip84(wallet: &[&str]) -> Out {
    let dir = tempfile::tempdir().unwrap();
    let slot = format!("@0.phrase={P}");
    let file = bundle_file(&dir, &["--scheme", "bip84", "--slot", &slot]);
    let mut args = vec!["verify-bundle", "--network", "testnet"];
    args.extend(wallet);
    args.extend(["--slot", &slot, "--bundle-json", &file]);
    run(&args)
}

fn options_note(options: &str) -> String {
    format!(
        "note: these rows do not by themselves mean a bad card. The cards were compared with the wallet that this run's options describe ({options}). If the bundle was made with other options, rerun with those. Keep the cards."
    )
}

#[test]
fn j_c1_row1_wrong_scheme() {
    let o = verify_bip84(&["--scheme", "bip44"]);
    assert_eq!(o.rc, 1, "{}", o.stderr);
    assert_eq!(
        last(&o.stderr),
        options_note("--network testnet, --scheme bip44, --account 0")
    );
    assert!(!o.stdout.contains("DIFFERENT"), "{}", o.stdout);
    assert!(
        has_line(
            &o.stdout,
            "md1_xpub_match: fail md1 is not the wallet this run's options describe: policy tree (threshold/script-type/order)"
        ),
        "{}",
        o.stdout
    );
    assert!(
        has_line(
            &o.stdout,
            "md1_origin_match: fail the card's key origin is not the one this run's options give (@0: expected \"44'/1'/0'\", card declares \"84'/1'/0'\")"
        ),
        "{}",
        o.stdout
    );
}

#[test]
fn j_c1_row2_wrong_account() {
    let o = verify_bip84(&["--scheme", "bip84", "--account", "1"]);
    assert_eq!(o.rc, 1, "{}", o.stderr);
    assert_eq!(
        last(&o.stderr),
        options_note("--network testnet, --scheme bip84, --account 1")
    );
}

#[test]
fn j_c1_row3_right_options_no_note() {
    let o = verify_bip84(&["--scheme", "bip84"]);
    assert_eq!(o.rc, 0, "{}{}", o.stdout, o.stderr);
    assert!(
        !o.stderr.lines().any(|l| l.starts_with("note: these rows")),
        "{}",
        o.stderr
    );
}

#[test]
fn j_c1_row4_another_descriptor() {
    let o = verify_bip84(&["--descriptor", "pkh(@0/<0;1>/*)"]);
    assert_eq!(o.rc, 1, "{}{}", o.stdout, o.stderr);
    assert_eq!(
        last(&o.stderr),
        options_note("--network testnet, the descriptor given")
    );
}

/// `--multisig-path-family` and `--threshold` are named when given.
#[test]
fn j_c1_options_name_the_family_and_threshold() {
    let dir = tempfile::tempdir().unwrap();
    let a = format!("@0.phrase={P}");
    let b = "@1.phrase=legal winner thank year wave sausage worth useful legal winner thank yellow";
    let shape = [
        "--scheme",
        "wsh-sortedmulti",
        "--threshold",
        "2",
        "--slot",
        &a,
        "--slot",
        b,
    ];
    let file = bundle_file(&dir, &shape);
    let mut args = vec![
        "verify-bundle",
        "--network",
        "testnet",
        "--multisig-path-family",
        "bip48",
        "--bundle-json",
        &file,
    ];
    args.extend(shape);
    let o = run(&args);
    assert_eq!(o.rc, 1, "{}{}", o.stdout, o.stderr);
    assert_eq!(
        last(&o.stderr),
        options_note(
            "--network testnet, --scheme wsh-sortedmulti, --account 0, --multisig-path-family bip48, --threshold 2"
        )
    );
    let mut explicit = shape.to_vec();
    explicit.extend(["--multisig-path-family", "bip48"]);
    let file = bundle_file(&dir, &explicit);
    let mut args = vec![
        "verify-bundle",
        "--network",
        "testnet",
        "--bundle-json",
        &file,
    ];
    args.extend(shape);
    let o = run(&args);
    assert_eq!(o.rc, 1, "{}", o.stderr);
    assert!(
        last(&o.stderr).contains("--multisig-path-family bip87"),
        "{}",
        o.stderr
    );
}

/// A scheme run must refuse a search range it cannot use. An explicit
/// account still verifies the bundle.
#[test]
fn j_c1_scheme_refuses_unused_search_and_takes_exact_account() {
    let dir = tempfile::tempdir().unwrap();
    let slot = format!("@0.phrase={P}");
    let wallet = ["--scheme", "bip84", "--slot", &slot];
    let mut made = wallet.to_vec();
    made.extend(["--account", "1"]);
    let file = bundle_file(&dir, &made);
    let mut args = vec!["verify-bundle", "--network", "testnet"];
    args.extend(wallet);
    args.extend(["--bundle-json", &file]);
    let mut wrong = args.clone();
    wrong.extend(["--own-account-max", "3"]);
    let o = run(&wrong);
    assert_eq!(o.rc, 64, "{}{}", o.stdout, o.stderr);
    assert!(o.stdout.is_empty());
    assert!(o.stderr.contains("--own-account-max") && o.stderr.contains("--account"));
    args.extend(["--account", "1"]);
    let o = run(&args);
    assert_eq!(o.rc, 0, "{}{}", o.stdout, o.stderr);
}

/// A descriptor file counts as a descriptor.
#[test]
fn j_c1_options_name_a_descriptor_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("desc.txt");
    std::fs::write(&path, "pkh(@0/<0;1>/*)\n").unwrap();
    let o = verify_bip84(&["--descriptor-file", path.to_str().unwrap()]);
    assert_eq!(o.rc, 1, "{}{}", o.stdout, o.stderr);
    assert_eq!(
        last(&o.stderr),
        options_note("--network testnet, the descriptor given")
    );
}

/// The multisig `md1_xpub_match` text.
#[test]
fn j_c1_multisig_md1_row_text() {
    let dir = tempfile::tempdir().unwrap();
    let a = format!("@0.phrase={P}");
    let b = "@1.phrase=legal winner thank year wave sausage worth useful legal winner thank yellow";
    let slots = ["--threshold", "2", "--slot", &a, "--slot", b];
    let mut shape = vec!["--scheme", "wsh-sortedmulti"];
    shape.extend(slots);
    let file = bundle_file(&dir, &shape);
    let mut args = vec![
        "verify-bundle",
        "--network",
        "testnet",
        "--scheme",
        "sh-wsh-sortedmulti",
        "--bundle-json",
        &file,
    ];
    args.extend(slots);
    let o = run(&args);
    assert_eq!(o.rc, 1, "{}{}", o.stdout, o.stderr);
    assert!(
        has_line(
            &o.stdout,
            "md1_xpub_match: fail md1 is not the wallet this run's options describe: policy tree (threshold/script-type/order)"
        ),
        "{}",
        o.stdout
    );
}

// ── J-I8. ───────────────────────────────────────────────────────────────────

/// The commands that put their own beginning before the `bip39` text.
#[test]
fn j_i8_seedqr_and_silent_payment_count_from_1() {
    let bad = P.replacen("abandon abandon", "abandon abandn", 1);
    let why = "mnemonic contains an unknown word (word number 2, counted from 1)";
    let seedqr = format!("error: seedqr: encode: BIP-39 checksum failure: {why}");
    for (args, line) in [
        (
            vec!["seedqr", "encode", "--from", "phrase=-"],
            seedqr.clone(),
        ),
        (
            vec![
                "seedqr",
                "encode",
                "--variant",
                "compact",
                "--from",
                "phrase=-",
            ],
            seedqr,
        ),
        (
            vec!["silent-payment", "--network", "signet", "--secret-stdin"],
            format!("error: silent-payment: BIP-39 phrase: {why}"),
        ),
    ] {
        let o = run_in(&args, &bad);
        assert_eq!(o.rc, 2, "{args:?} {}", o.stderr);
        assert!(has_line(&o.stderr, &line), "{args:?} {}", o.stderr);
    }
}

/// `--slot @0.phrase=` with a wrong second word, after `args`.
fn slot_phrase_counts_from_1(args: &[&str], prefix: &str) {
    let slot = format!(
        "@0.phrase={}",
        P.replacen("abandon abandon", "abandon abandn", 1)
    );
    let mut args = args.to_vec();
    args.extend(["--slot", &slot]);
    let o = run(&args);
    let line = format!(
        "error: {prefix}--slot @0.phrase=: BIP-39 parse error: mnemonic contains an unknown word (word number 2, counted from 1)"
    );
    assert_eq!(o.rc, 2, "{}", o.stderr);
    assert!(has_line(&o.stderr, &line), "{}", o.stderr);
}

#[test]
fn j_i8_import_wallet_slot_phrase_counts_from_1() {
    let blob = "tests/fixtures/wallet_import/bsms-2line-sortedmulti-2of2.txt";
    slot_phrase_counts_from_1(
        &["import-wallet", "--blob", blob, "--format", "bsms"],
        "import-wallet: ",
    );
}

#[test]
fn j_i8_bundle_import_json_slot_phrase_counts_from_1() {
    let envelope = "tests/fixtures/wallet_import/envelope_v0_27_0.json";
    slot_phrase_counts_from_1(
        &["bundle", "--network", "mainnet", "--import-json", envelope],
        "",
    );
}

fn unknown_word(n: usize) -> String {
    format!(
        "unknown BIP-39 word: word number {n} is not in the selected wordlist (counted from 1; check spelling, case, stray punctuation, invisible characters and the wordlist language)"
    )
}

#[test]
fn j_i8_row3_convert_counts_from_1() {
    let bad = P.replace(" about", " abuot");
    let o = run_in(&["convert", "--from", "phrase=-", "--to", "entropy"], &bad);
    assert_eq!(o.rc, 2, "{}", o.stderr);
    assert!(
        has_line(&o.stderr, &format!("error: {}", unknown_word(12))),
        "{}",
        o.stderr
    );
    assert!(!o.stderr.contains("abuot"), "{}", o.stderr);
}

#[test]
fn j_i8_row4_final_word_counts_from_1() {
    let eleven =
        "abandn abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon";
    let o = run_in(&["final-word", "--from", "phrase=-"], eleven);
    assert_eq!(o.rc, 2, "{}", o.stderr);
    assert!(
        has_line(
            &o.stderr,
            &format!("error: final-word: {}", unknown_word(1))
        ),
        "{}",
        o.stderr
    );
}

#[test]
fn j_i8_row5_seed_xor_counts_share_and_word_from_1() {
    let first = format!("phrase={P}");
    let second = format!(
        "phrase={}",
        P.replacen("abandon abandon abandon", "abandon abandon abandn", 1)
    );
    let o = run(&[
        "seed-xor", "combine", "--shares", "2", "--share", &first, "--share", &second,
    ]);
    assert_eq!(o.rc, 2, "{}", o.stderr);
    assert!(
        has_line(
            &o.stderr,
            &format!(
                "error: seed-xor combine: share number 2: {}",
                unknown_word(3)
            )
        ),
        "{}",
        o.stderr
    );
}

// ── An md1 card of an earlier release. ──────────────────────────────────────

fn verify_old(cards: &[&str]) -> Out {
    let slot = format!("@0.phrase={P}");
    let mut args = vec![
        "verify-bundle",
        "--network",
        "testnet",
        "--scheme",
        "bip84",
        "--slot",
        &slot,
    ];
    args.extend(cards);
    run(&args)
}

fn refused_before_rows(o: &Out) {
    assert_eq!(o.rc, 2, "{}{}", o.stdout, o.stderr);
    assert_eq!(o.stdout, "");
    assert_eq!(
        line_after(&o.stderr, V9_ERR),
        Some(KEEP_NOTE),
        "{}",
        o.stderr
    );
    assert!(!o.stderr.contains("mismatch"), "{}", o.stderr);
}

#[test]
fn old_card_row1_verify_bundle_stops_before_the_rows() {
    let mut cards = vec!["--ms1", OLD_MS1];
    cards.extend(OLD_MK1.iter().flat_map(|s| ["--mk1", s]));
    cards.extend(OLD_MD1.iter().flat_map(|s| ["--md1", s]));
    refused_before_rows(&verify_old(&cards));
}

#[test]
fn old_card_row2_verify_bundle_json_stops_before_the_rows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.json");
    std::fs::write(&path, OLD_JSON).unwrap();
    refused_before_rows(&verify_old(&["--bundle-json", path.to_str().unwrap()]));
}

#[test]
fn old_card_row3_repair_undamaged() {
    let mut args = vec!["repair"];
    args.extend(OLD_MD1.iter().flat_map(|s| ["--md1", s]));
    let o = run(&args);
    assert_eq!(o.rc, 2, "{}{}", o.stdout, o.stderr);
    assert_eq!(o.stdout, "");
    assert_eq!(
        line_after(&o.stderr, V9_ERR),
        Some(KEEP_NOTE),
        "{}",
        o.stderr
    );
}

/// `--restore` and `inspect` refuse with the same note.
#[test]
fn old_card_restore_and_inspect_carry_the_note() {
    let mut args = vec!["restore", "--network", "testnet"];
    args.extend(OLD_MD1.iter().flat_map(|s| ["--md1", s]));
    let o = run(&args);
    assert_eq!(o.rc, 2, "{}", o.stderr);
    let line = "error: --md1 decode: md1 version 9 is not one this release reads (it reads 1)";
    assert_eq!(line_after(&o.stderr, line), Some(KEEP_NOTE), "{}", o.stderr);

    let mut args = vec!["inspect"];
    args.extend(OLD_MD1);
    let o = run(&args);
    assert_eq!(o.rc, 2, "{}", o.stderr);
    assert_eq!(
        line_after(&o.stderr, V9_ERR),
        Some(KEEP_NOTE),
        "{}",
        o.stderr
    );
}

/// The first md1 string with one wrong data symbol.
fn damaged_old() -> [String; 3] {
    let mut first: Vec<char> = OLD_MD1[0].chars().collect();
    assert_eq!(first[20], 'x', "fixture moved");
    first[20] = 'q';
    [
        first.into_iter().collect(),
        OLD_MD1[1].to_string(),
        OLD_MD1[2].to_string(),
    ]
}

#[test]
fn old_card_row4_repair_one_wrong_character() {
    let cards = damaged_old();
    let mut args = vec!["repair"];
    args.extend(cards.iter().flat_map(|s| ["--md1", s.as_str()]));
    let corrected =
        "repair: corrected, but md1 version 9 is not one this release reads (it reads 1)";

    let o = run(&args);
    assert_eq!(o.rc, 22, "{}{}", o.stdout, o.stderr);
    assert!(has_line(&o.stdout, OLD_MD1[0]), "{}", o.stdout);
    assert_eq!(
        line_after(&o.stderr, corrected),
        Some(KEEP_NOTE),
        "{}",
        o.stderr
    );

    args.push("--json");
    let o = run(&args);
    assert_eq!(o.rc, 22, "{}{}", o.stdout, o.stderr);
    assert_eq!(
        line_after(&o.stderr, corrected),
        Some(KEEP_NOTE),
        "{}",
        o.stderr
    );
    let v: serde_json::Value = serde_json::from_str(&o.stdout).unwrap();
    assert_eq!(v["not_a_card"]["kind"], "WireVersionMismatch", "{v}");
    assert_eq!(
        v["not_a_card"]["note"],
        KEEP_NOTE.strip_prefix("note: ").unwrap(),
        "{v}"
    );
}

#[test]
fn old_card_row5_version_2_gets_the_other_note() {
    // A v0.x chunked card reads as version 2 today.
    let v2 = md_codec::codex32::wrap_payload(&[0x10, 0, 0, 0, 0], 40).unwrap();
    let o = run(&["inspect", &v2]);
    assert_eq!(o.rc, 2, "{}", o.stderr);
    let line = "error: md1 version 2 is not one this release reads (it reads 1)";
    assert_eq!(
        line_after(&o.stderr, line),
        Some(OTHER_NOTE),
        "{}",
        o.stderr
    );
}

/// Every version number of the first note.
#[test]
fn old_card_every_listed_version_gets_the_keep_note() {
    for version in [4u8, 8, 9, 17, 20, 24] {
        let card = md_codec::codex32::wrap_payload(&[version << 3, 0, 0, 0, 0], 40).unwrap();
        let o = run(&["inspect", &card]);
        assert_eq!(o.rc, 2, "{version}: {}", o.stderr);
        let line =
            format!("error: md1 version {version} is not one this release reads (it reads 1)");
        assert_eq!(
            line_after(&o.stderr, &line),
            Some(KEEP_NOTE),
            "{version}: {}",
            o.stderr
        );
    }
}

/// A card with a dropped character: the note follows the second
/// `repair: corrected, but` line too.
#[test]
fn old_card_repair_one_dropped_character() {
    let short = &OLD_MD1[0][..OLD_MD1[0].len() - 1];
    let o = run(&[
        "repair",
        "--max-indel",
        "1",
        "--md1",
        short,
        "--md1",
        OLD_MD1[1],
        "--md1",
        OLD_MD1[2],
    ]);
    assert_eq!(o.rc, 22, "{}{}", o.stdout, o.stderr);
    assert!(has_line(&o.stdout, OLD_MD1[0]), "{}", o.stdout);
    let corrected =
        "repair: corrected, but md1 version 9 is not one this release reads (it reads 1)";
    assert_eq!(
        line_after(&o.stderr, corrected),
        Some(KEEP_NOTE),
        "{}",
        o.stderr
    );
}

#[test]
fn old_card_row6_ms1_and_mk1_refusals_have_no_note() {
    let tsv = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/version-rule.tsv"),
    )
    .unwrap();
    for format in ["ms1", "mk1"] {
        let row = tsv
            .lines()
            .find(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                c.len() > 4 && c[1] == format && c[2] == "version"
            })
            .expect("a version row");
        let strings: Vec<&str> = row.split('\t').nth(3).unwrap().split(',').collect();
        let flag = format!("--{format}");
        let mut args = vec!["repair"];
        args.extend(strings.iter().flat_map(|s| [flag.as_str(), *s]));
        let o = run(&args);
        assert_eq!(o.rc, 2, "{}{}", o.stdout, o.stderr);
        assert!(
            o.stderr.contains("is not one this release reads"),
            "{}",
            o.stderr
        );
        assert!(!o.stderr.contains("Keep the card"), "{}", o.stderr);
    }
}
