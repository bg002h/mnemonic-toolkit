//! `mnemonic-argv-two-ms1-no-purge`, `mnemonic-argv-ms1-inside-text-silent`: an argument that
//! holds an ms1 string, or a BIP-39 phrase, anywhere in it is warned about and gets the history
//! purge block, on every verb, whatever else the argument holds. Published test words only.

use std::process::{Command, Output, Stdio};

/// A 2-of-3 set of the published all-`abandon` entropy, and its seed card.
const S1: &str = "ms12u5fsqxke7qh7zw008cgxpyl9ysgz0qjut9cyj6jqc92lgy";
const S2: &str = "ms12u5fspfc6yq0y84zz7dufhwnew3u8zqkrvth2fmjtumqf2x";
const CARD: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
const PHRASE: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                      abandon abandon about";

/// The words that open the extra purge line of an argument with a line break.
const BROKEN: &str = "A line break was typed inside that argument";

const MS1_WARNING: &str = "looks like a secret (an ms1 share); it is now in your shell history.";
const PHRASE_WARNING: &str =
    "looks like a secret (a BIP-39 phrase); it is now in your shell history.";

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mnemonic"))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn err(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).unwrap()
}

fn shape(t: &str) -> String {
    t.replace(|c: char| c != '\n' && c != ' ', ".")
}

fn assert_no_piece(o: &Output, what: &str) {
    let all = format!("{}{}", String::from_utf8_lossy(&o.stdout), err(o));
    for s in [S1, S2, CARD] {
        for w in s.as_bytes().windows(8).skip(4) {
            let w = std::str::from_utf8(w).unwrap();
            assert!(!all.contains(w), "{what}: a piece of a string is shown");
        }
    }
    assert!(
        !all.contains("abandon abandon"),
        "{what}: the phrase is shown"
    );
}

/// `args` is warned with `warning` about the argument at `position` (`mnemonic` is 0), gets one
/// purge block naming `surface`, keeps `exit`, and prints nothing on stdout.
fn warned(
    args: &[&str],
    position: usize,
    token: &str,
    warning: &str,
    surface: &str,
    exit: i32,
) -> String {
    let o = run(args);
    let e = err(&o);
    let what = format!("{surface} {:?}", shape(token));
    let head = format!(
        "warning: argument {position} ({} characters) {warning}",
        token.chars().count()
    );
    assert!(e.contains(&head), "{what}: {e}");
    let purge = format!("sed -i '/\\b{surface}\\b/d' \"$HISTFILE\"");
    assert!(e.contains(&purge), "{what}: {e}");
    assert_eq!(e.matches("TO PURGE").count(), 1, "{what}: {e}");
    assert_eq!(
        e.matches(BROKEN).count(),
        usize::from(token.contains('\n')),
        "{what}: {e}"
    );
    assert_eq!(o.status.code(), Some(exit), "{what}: {e}");
    assert!(o.stdout.is_empty(), "{what}");
    assert_no_piece(&o, &what);
    e
}

const JOINERS: [&str; 8] = [" ", ",", "\n", "", ";", " and ", "|", "/"];

#[test]
fn two_strings_in_one_positional_are_warned_and_purged() {
    for join in JOINERS {
        for (a, b) in [(S1, S2), (CARD, CARD), (S1, CARD)] {
            let t = format!("{a}{join}{b}");
            let e = warned(&["inspect", &t], 2, &t, MS1_WARNING, "mnemonic inspect", 2);
            assert!(!e.contains("secret material on argv"), "{e}");
            warned(&["repair", &t], 2, &t, MS1_WARNING, "mnemonic repair", 2);
        }
    }
}

#[test]
fn a_phrase_or_a_label_before_an_ms1_string_is_warned() {
    for t in [
        format!("{PHRASE} {CARD}"),
        format!("share: {CARD}"),
        format!("share 1: {S1}"),
        format!("'{S1}'"),
        format!("x/{}", S1.to_uppercase()),
        format!("card\n{CARD}"),
    ] {
        warned(&["inspect", &t], 2, &t, MS1_WARNING, "mnemonic inspect", 2);
    }
}

#[test]
fn a_phrase_in_one_argument_is_warned() {
    for t in [
        PHRASE.to_string(),
        format!("phrase: {PHRASE}."),
        PHRASE.replace(' ', "\n"),
        PHRASE.replace(' ', ", ").to_uppercase(),
    ] {
        warned(
            &["inspect", &t],
            2,
            &t,
            PHRASE_WARNING,
            "mnemonic inspect",
            2,
        );
    }
    let e = warned(
        &["bundle", PHRASE],
        2,
        PHRASE,
        PHRASE_WARNING,
        "mnemonic bundle",
        64,
    );
    assert!(e.contains("        --slot @N.phrase=-\n"), "{e}");
}

/// Every verb goes through the one check: a positional or an inline value, wherever it sits.
#[test]
fn every_verb_warns_a_positional_or_an_inline_value() {
    let two = format!("{CARD} {CARD}");
    let labelled = format!("share: {CARD}");
    for t in [two.as_str(), labelled.as_str(), PHRASE] {
        let warning = if t == PHRASE {
            PHRASE_WARNING
        } else {
            MS1_WARNING
        };
        for verb in [
            "bundle",
            "convert",
            "addresses",
            "decode-address",
            "restore",
            "verify-bundle",
            "import-wallet",
            "export-wallet",
            "derive-child",
            "xpub-search",
        ] {
            let o = run(&[verb, t]);
            let e = err(&o);
            assert!(e.contains(warning), "{verb} {:?}: {e}", shape(t));
            assert_eq!(e.matches("TO PURGE").count(), 1, "{verb}: {e}");
            assert!(o.status.code() != Some(0), "{verb}");
            assert_no_piece(&o, verb);
        }
        let inline = format!("--label={t}");
        let o = run(&["bundle", &inline]);
        let e = err(&o);
        assert!(e.contains(warning), "{:?}: {e}", shape(&inline));
        assert_eq!(e.matches("TO PURGE").count(), 1, "{e}");
        assert_no_piece(&o, "inline");
    }
    // A public table value that holds one.
    let t = format!("xpub={two}");
    let o = run(&["restore", "--from", &t]);
    assert!(err(&o).contains(MS1_WARNING), "{}", err(&o));
    assert!(err(&o).contains("TO PURGE"), "{}", err(&o));
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
}

/// Under `--allow-argv-secret` two strings are warned as one string is.
#[test]
fn the_override_is_warned_as_for_a_single_string() {
    let t = format!("{CARD} {CARD}");
    warned(
        &["inspect", "--allow-argv-secret", "--ms1", &t],
        4,
        &t,
        MS1_WARNING,
        "mnemonic inspect",
        2,
    );
}

/// A refusal stays a refusal (exit 8), with the line-break sentence only when a line was broken.
#[test]
fn a_refusal_with_a_line_break_says_what_the_sed_cannot_reach() {
    for (join, broken) in [("\n", 1), (" ", 0)] {
        let t = format!("{CARD}{join}{CARD}");
        let phrase = PHRASE.replacen(' ', join, 1);
        for args in [
            ["inspect", "--ms1", t.as_str()],
            ["bundle", "--passphrase", t.as_str()],
            ["bundle", "--passphrase", phrase.as_str()],
        ] {
            let o = run(&args);
            let e = err(&o);
            assert_eq!(o.status.code(), Some(8), "{e}");
            assert_eq!(e.matches("TO PURGE").count(), 1, "{e}");
            assert_eq!(e.matches(BROKEN).count(), broken, "{e}");
            assert_no_piece(&o, args[1]);
        }
    }
}

/// Public strings, descriptors, addresses, file names and labels bring no secret warning.
#[test]
fn public_values_are_not_warned() {
    let xpub = "xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V";
    let descriptor = format!("wsh(sortedmulti(2,[73c5da0a/48'/0'/0'/2']{xpub}/<0;1>/*,{xpub}/*))");
    for t in [
        "mk1qpzpg69pqqsq3gsgqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq",
        "md1yqpqqxqq8xtwhw4xwn4qh md1yqpqqxqq8xtwhw4xwn4qh",
        "mt1qpzpg69pqqsq3gsgqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq",
        "mr1qpzpg69pqqsq3gsgqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq",
        descriptor.as_str(),
        "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu",
        "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2",
        "ms1-2026-08-23-backup.txt",
        "/home/user/wallets/ms1/abandon-about.json",
        "Family vault, second card of the abandon set, kept at the bank",
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
        "ms1 and ms1",
        &S1[..47],
    ] {
        for args in [["inspect", t], ["bundle", t]] {
            let e = err(&run(&args));
            assert!(!e.contains("looks like a secret"), "{:?}: {e}", t);
            assert!(!e.contains(BROKEN), "{e}");
        }
    }
    // Word-Card words are BIP-39 words that carry public material.
    let e = err(&run(&["word-card", "--decode", PHRASE]));
    assert!(!e.contains("looks like a secret"), "{e}");
}
