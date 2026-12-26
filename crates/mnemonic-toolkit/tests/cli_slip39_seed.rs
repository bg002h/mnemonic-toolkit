//! What a SLIP-39 share holds (SPEC_slip39_seed_v0_1, part A): the entropy of the
//! phrase and not its seed, so a Trezor opens another wallet with it. `split` and
//! `combine` say so for phrase and entropy; new shares have the extendable bit.
//! Published test phrases and the published vectors only.

use assert_cmd::Command;
use mnemonic_toolkit::slip39::parse_slip39_share;

const ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const SPANISH: &str = "ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco abierto";
const CHINESE: &str = "的 的 的 的 的 的 的 的 的 的 的 在";
const ENT: &str = "00000000000000000000000000000000";
const COMMON: [&str; 4] = ["--group-threshold", "1", "--group", "3,2"];

const A3: &str = "warning: if this hex is the entropy of a BIP-39 phrase, a Trezor opens ANOTHER wallet with these shares, and so does any other SLIP-39 wallet. `mnemonic slip39 combine` with `--to phrase` gives the phrase back; if the phrase is not English, give its `--language` too, or you get the phrase of ANOTHER wallet. Keep that note with the shares. If your wallet also has a BIP-39 passphrase, the shares do not hold it: keep it too.";
const A4: &str = "note: the shares also need the SLIP-39 passphrase you gave. Without it, or with a wrong one, `mnemonic slip39 combine` gives another wallet and does not say so.";
const A5: &str = "warning: this hex is the entropy of a phrase only if the shares were made from a phrase or its entropy, as `mnemonic slip39 split` makes them. Shares made by a Trezor or another SLIP-39 wallet hold the seed itself: a phrase made from this hex then opens ANOTHER wallet, an empty one. Restore those shares in a SLIP-39 wallet.";
const A5B: &str = "warning: this phrase is right only if the shares were made from a phrase or its entropy, as `mnemonic slip39 split` makes them, and only in the language of that phrase (`--language`; English if you gave none). Shares made by a Trezor or another SLIP-39 wallet hold the seed itself: this phrase then opens ANOTHER wallet, an empty one. Restore those shares in a SLIP-39 wallet.";
const A6: &str = "split a BIP-39 phrase or its entropy into SLIP-39 K-of-N shares (a Trezor opens another wallet with them) OR combine shares back";

fn a1(language: &str) -> String {
    format!("warning: a Trezor opens ANOTHER wallet with these shares, and so does any other SLIP-39 wallet. The shares hold the phrase's entropy, not the seed that such a wallet makes its keys from; one that accepts them shows an empty wallet. `mnemonic slip39 combine` with `--to phrase{language}` gives this phrase back. If your wallet also has a BIP-39 passphrase, the shares do not hold it: keep it too.")
}

fn a2(language: &str) -> String {
    format!("note: write beside every share: SLIP-39 share of a BIP-39 phrase, not for a Trezor or another SLIP-39 wallet; get the phrase with mnemonic slip39 combine --to phrase{language}")
}

/// Exit code 0 is asserted; stdout and stderr.
fn run(args: &[&str], env: &[(&str, &str)]) -> (String, String) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .envs(env.iter().copied())
        .output()
        .unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{args:?}: {err}");
    (String::from_utf8(out.stdout).unwrap(), err)
}

/// `slip39 split` of a `phrase=` or `entropy=` value, which goes by `@env:`.
fn split(kind: &str, value: &str, more: &[&str], env: &[(&str, &str)]) -> (Vec<String>, String) {
    let from = format!("{kind}=@env:SECRET");
    let args = [&["slip39", "split", "--from", &from], &COMMON[..], more].concat();
    let (out, err) = run(&args, &[&[("SECRET", value)], env].concat());
    let shares: Vec<String> = out.lines().map(str::to_string).collect();
    assert_eq!(shares.len(), 3, "{out}");
    for share in &shares {
        assert_eq!(share.split(' ').count(), 20, "{share}");
    }
    (shares, err)
}

/// The position of a whole line of `err`.
fn at(err: &str, line: &str) -> usize {
    err.lines()
        .position(|l| l == line)
        .unwrap_or_else(|| panic!("no line `{line}` in:\n{err}"))
}

fn has(err: &str, line: &str) -> bool {
    err.lines().any(|l| l == line)
}

/// The pair of the published vector 4, 2-of-3 of 128 bits, made with `TREZOR`.
fn vector_4() -> (Vec<String>, String) {
    let file = std::fs::read_to_string("tests/fixtures/slip39_vectors.json").unwrap();
    let all: serde_json::Value = serde_json::from_str(&file).unwrap();
    let vector = &all[3];
    assert_eq!(vector[0], "4. Basic sharing 2-of-3 (128 bits)");
    let shares = vector[1].as_array().unwrap().iter();
    let shares = shares.map(|s| s.as_str().unwrap().to_string()).collect();
    (shares, vector[2].as_str().unwrap().to_string())
}

/// `slip39 combine` of [`vector_4`].
fn combine(more: &[&str]) -> (String, String) {
    let (shares, _) = vector_4();
    let env = [
        ("S0", shares[0].as_str()),
        ("S1", shares[1].as_str()),
        ("P", "TREZOR"),
    ];
    let head = ["slip39", "combine", "--share", "@env:S0", "--share"];
    let args = [&head[..], &["@env:S1", "--passphrase", "@env:P"], more].concat();
    run(&args, &env)
}

#[test]
fn a1_phrase_split_says_other_wallet_and_passphrase() {
    let (_, err) = split("phrase", ABOUT, &[], &[]);
    assert_eq!(at(&err, &a2("")), at(&err, &a1("")) + 1, "{err}");
    let shares = "note: each share is secret material";
    let shares = err.lines().position(|l| l.starts_with(shares)).unwrap();
    assert_eq!(at(&err, &a1("")), shares + 1, "{err}");
    assert!(!has(&err, A3) && !has(&err, A4), "{err}");
}

#[test]
fn a2_note_names_the_language() {
    for (phrase, typed, name) in [
        (SPANISH, "spanish", " --language spanish"),
        (
            CHINESE,
            "simplifiedchinese",
            " --language simplified-chinese",
        ),
    ] {
        let (_, err) = split("phrase", phrase, &["--language", typed], &[]);
        assert_eq!(at(&err, &a2(name)), at(&err, &a1(name)) + 1, "{err}");
        assert!(a2(name).ends_with(&format!("--to phrase{name}")));
    }
}

/// Not a row of the spec: the command of the warning and of the note, run with
/// the shares and the SLIP-39 passphrase, gives the phrase back.
#[test]
fn a2_the_named_command_gives_the_phrase_back() {
    let french = "implorer visage sonnette voyage ve\u{301}loce pourpre volaille tribunal \
                  implorer visage sonnette voyelle";
    for (phrase, language) in [
        (ABOUT, &[][..]),
        (ABOUT, &["--language", "english"]),
        (SPANISH, &["--language", "spanish"]),
        (french, &["--language", "french"]),
    ] {
        for passphrase in [None, Some(""), Some("cold")] {
            let secret: &[&str] = match passphrase {
                None => &[],
                Some(_) => &["--passphrase", "@env:P"],
            };
            let env = [("P", passphrase.unwrap_or_default())];
            let (shares, err) = split("phrase", phrase, &[language, secret].concat(), &env);
            // The passphrase is named when there is one, and only then.
            assert_eq!(has(&err, A4), passphrase == Some("cold"), "{err}");
            let (_, note) = err.split_once("get the phrase with mnemonic ").unwrap();
            let named = note.lines().next().unwrap();
            let (_, warned) = err.split_once("`mnemonic slip39 combine` with `").unwrap();
            let flags = warned.split('`').next().unwrap();
            assert_eq!(named, format!("slip39 combine {flags}"));
            let mut args: Vec<&str> = named.split(' ').collect();
            args.extend(["--share", "@env:S0", "--share", "@env:S2"]);
            args.extend(secret);
            let env = [
                ("S0", shares[0].as_str()),
                ("S2", shares[2].as_str()),
                ("P", passphrase.unwrap_or_default()),
            ];
            let (back, _) = run(&args, &env);
            let normal = |s: &str| {
                use unicode_normalization::UnicodeNormalization;
                s.trim().nfkd().collect::<String>()
            };
            assert_eq!(normal(&back), normal(phrase));
        }
    }
}

#[test]
fn a3_entropy_split_warns() {
    for more in [&[][..], &["--language", "spanish"]] {
        let (_, err) = split("entropy", ENT, more, &[]);
        at(&err, A3);
        assert!(!err.contains("write beside every share"), "{err}");
        assert!(!err.contains("warning: a Trezor opens ANOTHER"), "{err}");
    }
}

#[test]
fn a4_slip39_passphrase_is_named() {
    let given = ["--passphrase", "@env:P"];
    let env = [("P", "cold")];
    let (_, err) = split("phrase", ABOUT, &given, &env);
    assert_eq!(at(&err, A4), at(&err, &a2("")) + 1, "{err}");
    assert!(!err.contains("cold"), "{err}");
    let (_, err) = split("entropy", ENT, &given, &env);
    assert_eq!(at(&err, A4), at(&err, A3) + 1, "{err}");
    assert!(!err.contains("cold"), "{err}");
}

#[test]
fn a4_empty_passphrase_is_not_named() {
    let (_, err) = split("phrase", ABOUT, &["--passphrase", "@env:P"], &[("P", "")]);
    assert!(err.contains("environment variable P is empty"), "{err}");
    assert!(!has(&err, A4), "{err}");
}

#[test]
fn a5_default_entropy_warns() {
    let (shares, secret) = vector_4();
    for share in &shares {
        assert!(!parse_slip39_share(share).unwrap().extendable, "{share}");
    }
    let (out, err) = combine(&[]);
    assert_eq!(out, format!("{secret}\n"));
    assert_eq!(secret, "b43ceb7e57a0ea8766221624d01b0864");
    assert_eq!(at(&err, A5), err.lines().count() - 1, "{err}");
    assert!(!has(&err, A5B), "{err}");
    assert_eq!(combine(&["--to", "entropy"]), (out, err));
}

#[test]
fn a5_phrase_keeps_its_own_warning() {
    let (out, err) = combine(&["--to", "phrase"]);
    assert_eq!(
        out,
        "reflect trap test quantum attitude dry obtain drift cave liar search similar\n"
    );
    at(&err, A5B);
    assert!(!has(&err, A5), "{err}");
}

#[test]
fn a6_help_does_not_promise_a_trezor() {
    let (out, _) = run(&["--help"], &[]);
    let words = out.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(words.contains(A6), "{out}");
    assert!(!words.contains("Trezor-compatible"), "{out}");
}

#[test]
fn a7_new_shares_are_extendable() {
    for (kind, value) in [("phrase", ABOUT), ("entropy", ENT)] {
        for share in split(kind, value, &[], &[]).0 {
            assert!(parse_slip39_share(&share).unwrap().extendable, "{share}");
        }
    }
}
