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
const BROKEN: &str = "A line break was typed inside an argument of that command";

/// What every warning says before the purge steps (the sentence approved for ms, with this
/// tool's name), and after them.
const SEEN: &str = "While a command runs, every user of this machine can read its arguments \
                    (`ps`, /proc/$PID/cmdline), and `mnemonic` cannot prevent that. Your shell has \
                    ALREADY written the line to its history. If other people have accounts here, \
                    treat the secret as seen.";
const LOOK: &str = "Then look at your history and see that the entry is gone; do not type the \
                    secret to search for it. If it is still there, run the steps again with \
                    `mnemonic` in place of `";

/// What the printed pattern takes between `mnemonic` and the verb: no letter, digit, `_`, `.`, `/`
/// or `-`, so `mnemonic-inspect` is another command. One form for `sed` and for `sed -E`.
const BETWEEN: &str = "[^[:alnum:]_./-][^[:alnum:]_./-]*";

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
    let pattern = surface.replace(' ', BETWEEN);
    let purge = format!("sed -i '/\\b{pattern}\\b/d' \"$HISTFILE\"");
    assert!(e.contains(&purge), "{what}: {e}");
    assert_eq!(e.matches("TO PURGE").count(), 1, "{what}: {e}");
    assert_eq!(e.matches(SEEN).count(), 1, "{what}: {e}");
    let look = format!("{LOOK}{pattern}`: that removes every line that names `mnemonic`.\n");
    assert_eq!(e.matches(&look).count(), 1, "{what}: {e}");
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

/// The card in groups of four, as it is read off a plate.
fn groups(card: &str) -> Vec<&str> {
    (0..card.len())
        .step_by(4)
        .map(|i| &card[i..card.len().min(i + 4)])
        .collect()
}

/// A secret typed without quotes is spread over neighbours: the warning names the range.
#[test]
fn a_secret_typed_unquoted_is_warned_by_its_range() {
    let upper = CARD.to_uppercase();
    let phrase: Vec<&str> = PHRASE.split_whitespace().collect();
    let over = "--allow-argv-secret";
    for (head, words, range, warning, exit) in [
        (
            vec!["inspect"],
            groups(CARD),
            "2 through 14",
            MS1_WARNING,
            2,
        ),
        (
            vec!["inspect"],
            groups(&upper),
            "2 through 14",
            MS1_WARNING,
            2,
        ),
        (
            vec!["bundle"],
            groups(CARD),
            "2 through 14",
            MS1_WARNING,
            64,
        ),
        (
            vec!["inspect", over],
            groups(CARD),
            "3 through 15",
            MS1_WARNING,
            2,
        ),
        (
            vec!["inspect", over],
            phrase.clone(),
            "3 through 14",
            PHRASE_WARNING,
            2,
        ),
    ] {
        let mut args = head.clone();
        args.extend(&words);
        let o = run(&args);
        let e = err(&o);
        let want = format!(
            "warning: arguments {range} {}",
            warning.replacen("looks", "look", 1)
        );
        assert!(e.contains(&want), "{head:?} {range}: {e}");
        assert_eq!(e.matches(SEEN).count(), 1, "{e}");
        assert_eq!(e.matches("TO PURGE").count(), 1, "{e}");
        assert!(
            e.contains(&format!("sed -i '/\\bmnemonic{BETWEEN}{}\\b/d'", head[0])),
            "{e}"
        );
        assert_eq!(o.status.code(), Some(exit), "{e}");
        assert!(o.stdout.is_empty());
        for piece in ["abandon abandon", "sqqq", "SQQQ", "v34v", "V34V"] {
            assert!(!e.contains(piece), "{e}");
        }
    }
    // Without the override the unquoted phrase is refused, as before, with one purge block.
    let mut args = vec!["inspect"];
    args.extend(&phrase);
    let o = run(&args);
    let e = err(&o);
    assert_eq!(o.status.code(), Some(8), "{e}");
    assert_eq!(e.matches("TO PURGE").count(), 1, "{e}");
    assert!(!e.contains("warning: arguments"), "{e}");
    assert_eq!(e.matches(SEEN).count(), 1, "{e}");
}

#[test]
fn a_run_that_is_no_secret_stays_silent() {
    let eleven = ["abandon"; 11];
    let split_by_a_flag = [
        "about", "above", "absent", "absorb", "abstract", "absurd", "--json", "abuse", "access",
        "accident", "account", "accuse", "achieve",
    ];
    let short = groups(&CARD[..47]);
    for words in [
        &eleven[..],
        &split_by_a_flag[..],
        &short[..],
        &["ms1", "and", "ms1"][..],
        &["act", "add", "age", "all", "--json", "--help"][..],
        &["--network", "signet", "--account", "0"][..],
    ] {
        for verb in ["inspect", "bundle"] {
            let mut args = vec![verb];
            args.extend(words);
            let e = err(&run(&args));
            assert!(!e.contains("looks like a secret"), "{args:?}: {e}");
            assert!(!e.contains("look like a secret"), "{args:?}: {e}");
        }
    }
}

#[test]
fn a_joined_or_numbered_phrase_is_warned() {
    for join in ["-", "_", ".", "/"] {
        let t = PHRASE.replace(' ', join);
        warned(
            &["inspect", &t],
            2,
            &t,
            PHRASE_WARNING,
            "mnemonic inspect",
            2,
        );
    }
    let t = PHRASE
        .split_whitespace()
        .enumerate()
        .map(|(i, w)| format!("{} {w}", i + 1))
        .collect::<Vec<_>>()
        .join(" ");
    warned(
        &["inspect", &t],
        2,
        &t,
        PHRASE_WARNING,
        "mnemonic inspect",
        2,
    );
    for t in [
        "/home/user/wallets/family/vault/2026/12/25/backup-card.txt",
        "2026-12-25 2027-01-01 2028-02-02 2029-03-03 2030-04-04 2031-05-05",
        "1. 2. 3. 4. 5. 6. 7. 8. 9. 10. 11. 12. 13.",
        "abandon-abandon-abandon-abandon-abandon-abandon-abandon-abandon-abandon-abandon-about",
    ] {
        let e = err(&run(&["inspect", t]));
        assert!(!e.contains("looks like a secret"), "{t:?}: {e}");
    }
}

/// The printed pattern, run by `sed` over the ways the command can stand in a history file.
#[cfg(unix)]
#[test]
fn the_pattern_reaches_other_spellings() {
    let e = err(&run(&["inspect", &format!("{S1} {S2}")]));
    let from = e.find("sed -i '").unwrap() + "sed -i '".len();
    let pattern = &e[from..from + e[from..].find('\'').unwrap()];
    let gone = "mnemonic inspect X\nmnemonic  inspect X\nmnemonic\tinspect X\n\
                \"mnemonic\" 'inspect' X\n/usr/bin/mnemonic   inspect X\n";
    let kept = format!(
        "mnemonic decode X\nmnemonic-inspect X\nmnemonic_inspect X\ncat mnemonic/inspect.txt\n\
         grep inspect notes.txt\nsed -i '{pattern}' \"$HISTFILE\"\n"
    );
    // The recipes of mnemonic-io-lib 0.1.7 call `sed`, those of 0.1.9 `sed -E`.
    for dialect in [&[][..], &["-E"][..]] {
        let mut sed = Command::new("sed")
            .args(dialect)
            .arg(pattern)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = format!("{gone}{kept}");
        std::io::Write::write_all(&mut sed.stdin.take().unwrap(), input.as_bytes()).unwrap();
        let out = sed.wait_with_output().unwrap();
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            kept,
            "{dialect:?} {pattern}"
        );
    }
}

/// A string cut where it suits the person, not in groups of one size.
#[test]
fn uneven_pieces_of_a_string_are_warned() {
    let e = err(&run(&["inspect", &CARD[..4], &CARD[4..15], &CARD[15..]]));
    assert!(
        e.contains("warning: arguments 2 through 4 look like a secret (an ms1 share)"),
        "{e}"
    );
    assert_eq!(e.matches("TO PURGE").count(), 1, "{e}");
}

/// One wrong character does not make a card public.
#[test]
fn a_damaged_string_is_warned() {
    for (at, wrong) in [(20, 'b'), (30, 'o'), (12, '?'), (47, 'i')] {
        let mut t = CARD.to_string();
        t.replace_range(at..at + 1, &wrong.to_string());
        for t in [
            t.clone(),
            t.to_uppercase(),
            format!("card: {t}"),
            groups(&t).join(" "),
        ] {
            let o = run(&["inspect", &t]);
            let e = err(&o);
            let head = format!("({} characters) {MS1_WARNING}", t.chars().count());
            assert!(e.contains(&head), "{e}");
            assert_eq!(e.matches("TO PURGE").count(), 1, "{e}");
            assert_no_piece(&o, "damaged");
        }
        let mut args = vec!["inspect"];
        args.extend(groups(&t));
        let e = err(&run(&args));
        assert!(
            e.contains("warning: arguments 2 through 14 look like a secret (an ms1 share)"),
            "{e}"
        );
        assert_eq!(e.matches("TO PURGE").count(), 1, "{e}");
    }
    let long_name = format!("ms1-{}", "notes-about-the-old-wallet-".repeat(3));
    let five_wrong = CARD.replace("qqqqq", "bqqqq");
    for t in [long_name.as_str(), five_wrong.as_str(), &CARD[..47]] {
        let e = err(&run(&["inspect", t]));
        assert!(!e.contains("warning: argument"), "{t:?}: {e}");
    }
}
