//! One seed in four forms: `phrase=`, `entropy=`, `ms1=` and `seedqr=` give the
//! same result to every verb that starts from a seed, on every private channel
//! (`-` and `@env:VAR`). Published test phrases only.

use assert_cmd::Command;

/// The BIP-39 test vector 7f…7f and the same entropy in Spanish words.
const ENTROPY: &str = "7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f";
const PHRASE: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const SPANISH: &str = "ligero vista talar yogur venta queso yacer trozo ligero vista talar zafiro";
const NOTE: &str = "note: these shares do not contain a BIP-39 passphrase. If you used one, back it up separately and check the recovered wallet.";

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

/// `seed` is given to `@env:SEED` and on stdin, so `=-` and `@env:` both read it.
fn run(args: &[&str], seed: &str) -> Out {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .env("SEED", seed)
        .write_stdin(seed)
        .output()
        .unwrap();
    Out {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8(out.stdout).unwrap(),
        stderr: String::from_utf8(out.stderr).unwrap(),
    }
}

/// The value that a run prints on its first line, without its label.
fn made(args: &[&str], seed: &str) -> String {
    let out = run(args, seed);
    assert_eq!(out.code, 0, "{args:?}: {}", out.stderr);
    let line = out.stdout.lines().next().unwrap();
    line.split_once(": ").map_or(line, |(_, v)| v).to_string()
}

fn card(language: &str, phrase: &str) -> String {
    let from = ["--from", "phrase=@env:SEED", "--to", "ms1"];
    let args = [&["convert", "--language", language][..], &from[..]].concat();
    made(&args, phrase)
}

/// The four forms of the one seed.
fn forms() -> [(&'static str, String); 4] {
    [
        ("phrase", PHRASE.to_string()),
        ("entropy", ENTROPY.to_string()),
        ("ms1", card("english", PHRASE)),
        (
            "seedqr",
            made(&["seedqr", "encode", "--from", "phrase=-"], PHRASE),
        ),
    ]
}

/// The verbs whose output is the same at each run.
const FIXED: [&[&str]; 4] = [
    &[
        "seed-xor",
        "split",
        "--shares",
        "3",
        "--deterministic-from-master",
    ],
    &["seedqr", "encode"],
    &[
        "derive-child",
        "--application",
        "bip39",
        "--length",
        "12",
        "--index",
        "0",
    ],
    &[
        "derive-child",
        "--application",
        "hex",
        "--length",
        "32",
        "--index",
        "7",
    ],
];

#[test]
fn four_forms_of_a_seed_give_one_result() {
    for verb in FIXED {
        let reference = run(&[verb, &["--from", "phrase=-"]].concat(), PHRASE);
        assert_eq!(reference.code, 0, "{verb:?}: {}", reference.stderr);
        for (form, value) in forms() {
            for channel in ["-", "@env:SEED"] {
                let from = format!("{form}={channel}");
                let out = run(&[verb, &["--from", &from]].concat(), &value);
                assert_eq!(out.code, 0, "{verb:?} {from}: {}", out.stderr);
                assert_eq!(out.stdout, reference.stdout, "{verb:?} {from}");
                assert!(
                    !out.stderr.contains("command line") && !out.stderr.contains("argv"),
                    "{verb:?} {from}: {}",
                    out.stderr
                );
            }
        }
    }
}

/// Shares made at random: they are put together again.
#[test]
fn shares_of_each_form_give_the_seed_back() {
    for (form, value) in forms() {
        let from = format!("{form}=@env:SEED");
        let out = run(
            &[
                "ms-shares",
                "split",
                "--threshold",
                "2",
                "--shares",
                "2",
                "--from",
                &from,
            ],
            &value,
        );
        assert_eq!(out.code, 0, "{from}: {}", out.stderr);
        assert_eq!(combined("ms-shares", &out.stdout), PHRASE, "{from}");

        let out = run(
            &[
                "slip39",
                "split",
                "--group-threshold",
                "1",
                "--group",
                "2,2",
                "--from",
                &from,
            ],
            &value,
        );
        assert_eq!(out.code, 0, "{from}: {}", out.stderr);
        assert_eq!(combined("slip39", &out.stdout), PHRASE, "{from}");
    }
}

fn combined(verb: &str, shares: &str) -> String {
    let shares: Vec<&str> = shares.lines().filter(|l| !l.trim().is_empty()).collect();
    let shares: Vec<&str> = shares
        .into_iter()
        .filter(|l| l.starts_with("ms1") || l.split_whitespace().count() > 10)
        .collect();
    assert_eq!(shares.len(), 2, "{shares:?}");
    let mut cmd = Command::cargo_bin("mnemonic").unwrap();
    cmd.args([verb, "combine", "--share", "@env:A", "--share", "@env:B"])
        .env("A", shares[0])
        .env("B", shares[1]);
    if verb == "slip39" {
        cmd.args(["--to", "phrase"]);
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    text.lines().next().unwrap().to_string()
}

/// An ms1 card carries the language of its words, and that language is used:
/// the English words of the same entropy open another wallet.
#[test]
fn a_card_in_another_language_keeps_it() {
    let card = card("spanish", SPANISH);
    for verb in FIXED {
        if verb[0] == "seedqr" {
            continue;
        }
        let spanish = ["--language", "spanish"];
        let phrase = [verb, &["--from", "phrase=-"], &spanish].concat();
        let reference = run(&phrase, SPANISH);
        assert_eq!(reference.code, 0, "{verb:?}: {}", reference.stderr);
        let out = run(&[verb, &["--from", "ms1=-"], &spanish].concat(), &card);
        assert_eq!(out.code, 0, "{verb:?}: {}", out.stderr);
        assert_eq!(out.stdout, reference.stdout, "{verb:?}");
        // A language that is not the card's is refused.
        let other = [verb, &["--from", "ms1=-", "--language", "french"]].concat();
        let out = run(&other, &card);
        assert_eq!((out.code, out.stdout.as_str()), (2, ""), "{verb:?}");
        assert!(out.stderr.contains("spanish"), "{}", out.stderr);
        // Without the option the card decides; but the language of a child is
        // another choice than that of its master, and is asked for.
        let out = run(&[verb, &["--from", "ms1=-"]].concat(), &card);
        if verb.contains(&"bip39") {
            assert_eq!((out.code, out.stdout.as_str()), (2, ""), "{}", out.stderr);
            assert!(out.stderr.contains("--language spanish"), "{}", out.stderr);
        } else {
            assert_eq!(out.code, 0, "{verb:?}: {}", out.stderr);
            assert_eq!(out.stdout, reference.stdout, "{verb:?}");
        }
    }
    let out = run(
        &[
            "ms-shares",
            "split",
            "--threshold",
            "2",
            "--shares",
            "2",
            "--from",
            "ms1=-",
        ],
        &card,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(combined("ms-shares", &out.stdout), SPANISH);
    // SLIP-39 shares hold no language: the same warning as for the words.
    let out = run(
        &[
            "slip39",
            "split",
            "--group-threshold",
            "1",
            "--group",
            "2,2",
            "--from",
            "ms1=-",
        ],
        &card,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stderr.contains("Record \"spanish\""), "{}", out.stderr);
    // A SeedQR holds English words only.
    let out = run(&["seedqr", "encode", "--from", "ms1=-"], &card);
    assert_eq!((out.code, out.stdout.as_str()), (2, ""), "{}", out.stderr);
    assert!(
        out.stderr
            .contains("the English words of the same entropy open another wallet"),
        "{}",
        out.stderr
    );
}

/// A SeedQR is English, so another `--language` beside it is a contradiction.
#[test]
fn a_seedqr_beside_another_language_is_refused() {
    let digits = made(&["seedqr", "encode", "--from", "phrase=-"], PHRASE);
    let args = [
        FIXED[0],
        &["--from", "seedqr=-", "--language", "spanish"][..],
    ]
    .concat();
    let out = run(&args, &digits);
    assert_eq!((out.code, out.stdout.as_str()), (64, ""), "{}", out.stderr);
    assert!(
        out.stderr.contains("seedqr= requires --language english"),
        "{}",
        out.stderr
    );
}

/// What holds no seed is refused as before, and a damaged value names its kind.
#[test]
fn other_kinds_and_damaged_values_are_refused() {
    for verb in FIXED {
        let out = run(&[verb, &["--from", "wif=-"]].concat(), "x");
        assert_eq!((out.code, out.stdout.as_str()), (64, ""), "{}", out.stderr);
        for (form, bad) in [
            ("entropy", "7f7f"),
            ("entropy", "zz"),
            ("ms1", "ms10entrsqqqq"),
            ("seedqr", "123"),
        ] {
            let from = format!("{form}=-");
            let out = run(&[verb, &["--from", &from]].concat(), bad);
            assert_eq!(
                (out.code, out.stdout.as_str()),
                (2, ""),
                "{verb:?} {from}: {}",
                out.stderr
            );
        }
    }
}

/// Four verbs that took `@env:VAR` for the secret itself read the variable.
#[test]
fn four_verbs_read_the_variable() {
    // NIP-19 test vector.
    const NSEC: &str = "nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5";
    let partial = PHRASE.rsplit_once(' ').unwrap().0;
    let cases: [(&[&str], &str, &str, &str, &str); 4] = [
        (
            &["silent-payment"],
            "--secret",
            "@env:SEED",
            "--secret-stdin",
            PHRASE,
        ),
        (&["nostr"], "--secret", "@env:SEED", "--secret-stdin", NSEC),
        (
            &["final-word"],
            "--from",
            "phrase=@env:SEED",
            "--from=phrase=-",
            partial,
        ),
        (
            &["seedqr", "encode"],
            "--from",
            "phrase=@env:SEED",
            "--from=phrase=-",
            PHRASE,
        ),
    ];
    for (verb, flag, env, stdin, secret) in cases {
        let reference = run(&[verb, &[stdin]].concat(), secret);
        assert_eq!(reference.code, 0, "{verb:?}: {}", reference.stderr);
        let out = run(&[verb, &[flag, env]].concat(), secret);
        assert_eq!(out.code, 0, "{verb:?}: {}", out.stderr);
        assert_eq!(out.stdout, reference.stdout, "{verb:?}");
        assert_eq!(out.stderr, reference.stderr, "{verb:?}");
        // A variable that is not set is named, and nothing is read as a secret.
        let unset = env.replace("SEED", "NOT_SET_ANYWHERE");
        let out = run(&[verb, &[flag, &unset]].concat(), secret);
        assert_eq!((out.code, out.stdout.as_str()), (32, ""), "{}", out.stderr);
        assert!(out.stderr.contains("NOT_SET_ANYWHERE"), "{}", out.stderr);
        // A variable that holds `-` is that text, not stdin.
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(verb)
            .args([flag, env])
            .env("SEED", "-")
            .write_stdin(secret)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{verb:?} read stdin");
        assert!(out.stdout.is_empty(), "{verb:?}");
    }
}

/// The shares of `seed-xor` hold no passphrase: both directions say so in the
/// words of `ms-shares`, last.
#[test]
fn seed_xor_prints_the_passphrase_note() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("shares.json");
    let file = file.to_str().unwrap();
    let split = [FIXED[0], &["--from", "phrase=-"]].concat();
    let shares = run(&split, PHRASE);
    assert_eq!(shares.stderr.lines().last(), Some(NOTE));
    let json = run(&[&split[..], &["--json-out", file]].concat(), PHRASE);
    assert_eq!(json.stderr.lines().last(), Some(NOTE));

    let lines: Vec<&str> = shares.stdout.lines().collect();
    for more in [&[][..], &["--json-out", file][..]] {
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["seed-xor", "combine", "--shares", "3"])
            .args(["--share", "phrase=@env:A", "--share", "phrase=@env:B"])
            .args(["--share", "phrase=@env:C"])
            .args(more)
            .env("A", lines[0])
            .env("B", lines[1])
            .env("C", lines[2])
            .output()
            .unwrap();
        let err = String::from_utf8(out.stderr).unwrap();
        assert!(out.status.success(), "{err}");
        assert_eq!(err.lines().last(), Some(NOTE), "{err}");
    }
}

/// An ms1 as it is copied from a plate or a page: in groups of five, over two
/// lines, in capitals. Every verb that reads one from stdin reads all of them.
#[test]
fn an_ms1_from_stdin_is_read_in_every_written_form() {
    let run = |args: &[&str], stdin: &str| {
        let out = assert_cmd::Command::cargo_bin("mnemonic")
            .unwrap()
            .args(args)
            .write_stdin(stdin)
            .output()
            .unwrap();
        (
            out.status.code().unwrap(),
            String::from_utf8(out.stdout).unwrap(),
            String::from_utf8(out.stderr).unwrap(),
        )
    };
    let ms1 = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
    let letters: Vec<char> = ms1.chars().collect();
    let groups = |n: usize| -> Vec<String> {
        let groups = letters.chunks(n).map(|g| g.iter().collect());
        groups.collect()
    };
    let grouped = groups(5).join(" ");
    let forms = [
        grouped.clone(),
        groups(25).join("\n"),
        grouped.replacen(' ', "\n", 1),
        format!("\n{}\r\n\r\n{}\n", groups(25)[0], groups(25)[1]),
        ms1.to_uppercase(),
    ];
    for args in [
        &["convert", "--from", "ms1=-", "--to", "entropy"][..],
        &["restore", "--from", "ms1=-"],
        &[
            "bundle",
            "--network",
            "signet",
            "--scheme",
            "bip84",
            "--slot",
            "@0.ms1=-",
        ],
        &["seedqr", "encode", "--from", "ms1=-"],
        &["silent-payment", "--secret-stdin"],
        &["silent-payment", "--secret-file", "-"],
        &["inspect", "-"],
        &["inspect", "--ms1", "-"],
        &["repair", "-"],
        &["repair", "--ms1", "-"],
    ] {
        let (code, want, err) = run(args, ms1);
        assert_eq!(code, 0, "{args:?}: {err}");
        for form in &forms {
            let (code, out, err) = run(args, form);
            assert_eq!(code, 0, "{args:?} {form:?}: {err}");
            // Two verbs show the string itself, as it was typed.
            let same = |s: &str| s.to_lowercase().replace([' ', '\n'], "");
            assert_eq!(same(&out), same(&want), "{args:?} {form:?}");
        }
        // Two cards are never one: a second card, or a line of something else.
        if ["inspect", "repair"].contains(&args[0]) {
            for text in [
                format!("{ms1}\n{}", groups(25)[1]),
                format!("{}\nxyz", groups(25)[0]),
            ] {
                let (code, _, err) = run(args, &text);
                assert_ne!(code, 0, "{args:?} {text:?}: {err}");
            }
        }
    }
}
