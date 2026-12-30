//! `derive-child --language` beside a seed that does not say which language its
//! words are in: `entropy=`, and an `ms1` card that names none. The option is
//! the child's language, and the words of the seed would change with it, so the
//! run is refused with the way for each case. The expected children were
//! computed with two other programs, embit and bip_utils.

use assert_cmd::Command;
use unicode_normalization::UnicodeNormalization;

/// The BIP-39 test vector 7f…7f.
const ENTROPY: &str = "7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f";
/// French child 0 (12 words) of the seed in English words and in French words,
/// without a passphrase and with `TREZOR`.
const OF_ENGLISH: &str =
    "biologie talonner nuptial exaucer matériel talent goudron marron bruyant ruche glorieux merle";
const OF_FRENCH: &str =
    "opprimer journal écluse acerbe lucide papyrus torse flèche boxeur tropical soleil remonter";
const OF_ENGLISH_TREZOR: &str =
    "chapitre aveugle trèfle liège joncher vaincre réserve enrichir bonheur sortir fortune sphère";
const OF_FRENCH_TREZOR: &str =
    "avide cubique occuper papyrus excuse cobalt géomètre typhon perte caneton gonfler accroche";

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

/// `input` stands in `@env:SEED` and on stdin; `@env:PP` is `TREZOR`.
fn run(args: &[&str], input: &str) -> Out {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .env("SEED", input)
        .env("PP", "TREZOR")
        .write_stdin(input)
        .output()
        .unwrap();
    Out {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8(out.stdout).unwrap(),
        stderr: String::from_utf8(out.stderr).unwrap(),
    }
}

/// The value on the first line of a run that must succeed, without its label.
fn made(args: &[&str], input: &str) -> String {
    let out = run(args, input);
    assert_eq!(out.code, 0, "{args:?}: {}", out.stderr);
    let line = out.stdout.lines().next().unwrap();
    line.split_once(": ").map_or(line, |(_, v)| v).to_string()
}

/// The two sources: kind, value, exit code of the refusal.
fn sources() -> [(&'static str, String, i32); 2] {
    let card = made(&["convert", "--from", "entropy=-", "--to", "ms1"], ENTROPY);
    [("entropy", ENTROPY.to_string(), 64), ("ms1", card, 2)]
}

const BIP39: [&str; 7] = [
    "derive-child",
    "--application",
    "bip39",
    "--length",
    "12",
    "--index",
    "0",
];

/// The whole refusal for `language`; `net` is empty or ` --network <name>`.
fn text(kind: &str, language: &str, bip39: bool, net: &str) -> String {
    let source = if kind == "entropy" {
        "--from entropy="
    } else {
        "this ms1 card"
    };
    let english = match (bip39, kind) {
        (false, _) => "drop --language".to_string(),
        (true, "entropy") => format!(
            "make its master key with `mnemonic convert --from entropy=- --to xprv --path m{net}` \
             (with its --passphrase, if it has one), and use --from xprv=- --language {language}"
        ),
        (true, _) => format!(
            "make the phrase with `mnemonic convert --from ms1=- --to phrase`, then its master key \
             with `mnemonic convert --from phrase=- --to xprv --path m{net}` (with its \
             --passphrase, if it has one), and use --from xprv=- --language {language}"
        ),
    };
    format!(
        "error: derive-child: {source} does not say which language its words are in, and another \
         language gives another seed. If its words are in english, {english}. If its words are in \
         {language}, make the phrase with `mnemonic convert --from {kind}=- --to phrase \
         --language {language}`, and use --from phrase=- --language {language} (with its \
         --passphrase, if it has one).\n"
    )
}

#[test]
fn another_language_beside_a_seed_without_one_is_refused_for_every_application() {
    let applications: [(&[&str], bool); 7] = [
        (&["bip39", "--length", "12"], true),
        (&["hd-seed", "--length", "0"], false),
        (&["xprv", "--length", "0"], false),
        (&["hex", "--length", "32"], false),
        (&["password-base64", "--length", "32"], false),
        (&["password-base85", "--length", "32"], false),
        (&["dice", "--length", "10", "--dice-sides", "6"], false),
    ];
    for (kind, value, code) in sources() {
        for (application, bip39) in applications {
            for channel in ["-", "@env:SEED"] {
                let from = format!("{kind}={channel}");
                let args = [
                    &["derive-child", "--index", "0", "--from", &from][..],
                    &["--language", "french", "--application"],
                    application,
                ]
                .concat();
                let out = run(&args, &value);
                assert_eq!((out.code, out.stdout.as_str()), (code, ""), "{args:?}");
                assert_eq!(out.stderr, text(kind, "french", bip39, ""), "{args:?}");
            }
        }
    }
}

/// `entropy=` is judged with the other settings, before the value is read.
#[test]
fn entropy_is_refused_before_its_value_is_read() {
    let args = [&BIP39[..], &["--from", "entropy=-", "--language", "french"]].concat();
    let out = run(&args, "no hex digits");
    assert_eq!((out.code, out.stdout.as_str()), (64, ""));
    assert_eq!(out.stderr, text("entropy", "french", true, ""));
}

/// Runs the commands that the refusal prints, one after the other, and then
/// `derive-child` as it says; `english` chooses the way. The words come back
/// composed (NFC), as they stand in the constants.
fn follow(stderr: &str, seed: &str, english: bool, passphrase: bool, net: &[&str]) -> String {
    let printed: Vec<&str> = stderr.split('`').skip(1).step_by(2).collect();
    let (last, first) = printed.split_last().unwrap();
    let commands = if english {
        first
    } else {
        std::slice::from_ref(last)
    };
    let mut value = seed.to_string();
    for command in commands {
        let mut words: Vec<&str> = command.split(' ').collect();
        assert_eq!(words.remove(0), "mnemonic");
        if passphrase && words.contains(&"xprv") {
            words.extend(["--passphrase", "@env:PP"]);
        }
        value = made(&words, &value);
    }
    let from = if english { "xprv=-" } else { "phrase=-" };
    let mut args = [&BIP39[..], &["--from", from, "--language", "french"], net].concat();
    if passphrase && !english {
        args.extend(["--passphrase", "@env:PP"]);
    }
    let out = run(&args, &value);
    assert_eq!(out.code, 0, "{args:?}: {}", out.stderr);
    out.stdout.trim_end().nfc().collect()
}

#[test]
fn both_printed_ways_run_and_give_the_child() {
    for (kind, value, _) in sources() {
        for net in [&[][..], &["--network", "signet"][..]] {
            let from = format!("{kind}=-");
            let args = [&BIP39[..], &["--from", &from, "--language", "french"], net].concat();
            let refusal = run(&args, &value).stderr;
            let shown = if net.is_empty() {
                ""
            } else {
                " --network signet"
            };
            assert_eq!(refusal, text(kind, "french", true, shown));
            for (english, passphrase, child) in [
                (true, false, OF_ENGLISH),
                (false, false, OF_FRENCH),
                (true, true, OF_ENGLISH_TREZOR),
                (false, true, OF_FRENCH_TREZOR),
            ] {
                assert_eq!(
                    follow(&refusal, &value, english, passphrase, net),
                    child,
                    "{kind} {net:?} english: {english} passphrase: {passphrase}"
                );
            }
        }
    }
}

/// The name in the refusal is one that `--language` takes.
#[test]
fn a_language_of_two_words_is_named_as_it_is_typed() {
    for (kind, value, code) in sources() {
        let from = format!("{kind}=-");
        let args = [
            &BIP39[..],
            &["--from", &from, "--language", "simplifiedchinese"],
        ]
        .concat();
        let out = run(&args, &value);
        assert_eq!(out.code, code);
        assert_eq!(out.stderr, text(kind, "simplified-chinese", true, ""));
        let phrase = made(
            &[
                "convert",
                "--from",
                &from,
                "--to",
                "phrase",
                "--language",
                "simplified-chinese",
            ],
            &value,
        );
        assert_eq!(phrase.split_whitespace().count(), 12);
    }
}

#[test]
fn english_typed_is_the_same_as_no_language() {
    for (kind, value, _) in sources() {
        let from = format!("{kind}=-");
        let plain = run(&[&BIP39[..], &["--from", &from]].concat(), &value);
        assert_eq!(plain.code, 0, "{}", plain.stderr);
        let args = [&BIP39[..], &["--from", &from, "--language", "english"]].concat();
        let typed = run(&args, &value);
        assert_eq!((typed.code, typed.stdout), (0, plain.stdout), "{kind}");
    }
}
