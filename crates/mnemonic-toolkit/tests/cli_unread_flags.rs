//! A flag that a run does not read is never taken without a word: a person who
//! types a passphrase believes that it was used. Published test phrase only.

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str]) -> Out {
    let out = assert_cmd::Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .env("S", PHRASE)
        .env("PP", "TREZOR")
        .output()
        .unwrap();
    Out {
        code: out.status.code().unwrap(),
        stdout: String::from_utf8(out.stdout).unwrap(),
        stderr: String::from_utf8(out.stderr).unwrap(),
    }
}

/// Run without and with the flags: the first passes, the second is refused by
/// name before it prints anything.
fn refused(args: &[&str], flags: &[&str]) {
    let plain = run(args);
    assert_eq!(plain.code, 0, "{args:?}: {}", plain.stderr);
    let o = run(&[args, flags].concat());
    assert_eq!(
        (o.code, o.stdout.as_str()),
        (64, ""),
        "{flags:?}: {}",
        o.stderr
    );
    assert!(o.stderr.contains(flags[0]), "{flags:?}: {}", o.stderr);
}

#[test]
fn restore_refuses_a_passphrase_without_a_seed() {
    let bundle = run(&[
        "bundle",
        "--network",
        "signet",
        "--scheme",
        "bip84",
        "--slot",
        "@0.phrase=@env:S",
        "--json",
    ]);
    let v: serde_json::Value = serde_json::from_str(&bundle.stdout).unwrap();
    let mut args = vec!["restore", "--network", "signet"];
    for card in v["md1"].as_array().unwrap() {
        args.extend(["--md1", card.as_str().unwrap()]);
    }
    refused(&args, &["--passphrase", "@env:PP"]);
    refused(&args, &["--passphrase-stdin"]);
    // With the seed it is read: this wallet has none, so the seed does not fit.
    args.extend(["--from", "phrase=@env:S"]);
    assert_eq!(run(&args).code, 0);
    let o = run(&[&args[..], &["--passphrase", "@env:PP"]].concat());
    assert_ne!(o.code, 0, "{}", o.stderr);
    assert_ne!(o.code, 64, "{}", o.stderr);
}

#[test]
fn restore_without_a_card_refuses_the_search_flags() {
    let args = [
        "restore",
        "--network",
        "signet",
        "--from",
        "phrase=@env:S",
        "--scheme",
        "bip84",
    ];
    refused(&args, &["--own-account-max", "3"]);
    refused(&args, &["--search-cosigner-subset"]);
    refused(&args, &["--accept-tie-mismatch"]);
}

#[test]
fn derive_child_refuses_dice_sides_of_another_application() {
    let args = [
        "derive-child",
        "--from",
        "phrase=@env:S",
        "--application",
        "hex",
        "--length",
        "32",
        "--index",
        "0",
    ];
    refused(&args, &["--dice-sides", "6"]);
}

#[test]
fn addresses_of_an_xpub_refuse_a_language() {
    let xpub = "xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V";
    let from = format!("xpub={xpub}");
    let args = ["addresses", "--from", &from, "--address-type", "p2wpkh"];
    refused(&args, &["--language", "japanese"]);
    // English is the default: typed, it changes nothing.
    let plain = run(&args);
    let english = run(&[&args[..], &["--language", "english"]].concat());
    assert_eq!((plain.code, english.code), (0, 0), "{}", english.stderr);
    assert_eq!(english.stdout, plain.stdout);
}

/// `convert` says it, as it does for `--passphrase`, and gives the same output.
#[test]
fn convert_says_which_flags_it_did_not_use() {
    let args = ["convert", "--from", "phrase=@env:S", "--to", "entropy"];
    let plain = run(&args);
    assert_eq!(plain.code, 0, "{}", plain.stderr);
    for flags in [
        ["--electrum-version", "segwit"],
        ["--electrum-language", "spanish"],
        ["--fingerprint", "73c5da0a"],
        ["--script-type", "p2tr"],
        ["--group-size", "5"],
    ] {
        let o = run(&[&args[..], &flags].concat());
        assert_eq!((o.code, &o.stdout), (0, &plain.stdout), "{}", o.stderr);
        let want = format!("warning: {} is not used by this conversion", flags[0]);
        assert!(o.stderr.contains(&want), "{flags:?}: {}", o.stderr);
        assert!(!plain.stderr.contains(&want));
    }
    // Where they are read there is no such line.
    for (to, flags) in [
        ("ms1", &["--group-size", "5"][..]),
        (
            "electrum-phrase",
            &[
                "--electrum-version",
                "segwit",
                "--electrum-language",
                "spanish",
            ],
        ),
    ] {
        let from = "entropy=@env:E";
        let out = assert_cmd::Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["convert", "--from", from, "--to", to])
            .args(flags)
            .env("E", "7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f")
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !err.contains("is not used by this conversion"),
            "{to}: {err}"
        );
    }
    let address = [&args[..4], &["address", "--path", "m/84h/0h/0h/0/0"]].concat();
    let o = run(&[&address[..], &["--script-type", "p2wpkh"]].concat());
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(!o.stderr.contains("is not used"), "{}", o.stderr);
}

/// The overridden mismatch names a passphrase only when one was given.
#[test]
fn an_overridden_mismatch_names_the_passphrase_that_was_given() {
    let args = [
        "restore",
        "--network",
        "signet",
        "--from",
        "phrase=@env:S",
        "--scheme",
        "bip84",
        "--expect-fingerprint",
        "deadbeef",
        "--allow-mismatch",
    ];
    for (pp, want) in [
        (&[][..], "of the seed as given, without a passphrase,"),
        (
            &["--passphrase", "@env:PP"],
            "of the seed with the passphrase you gave,",
        ),
    ] {
        let o = run(&[&args[..], pp].concat());
        assert!(o.stderr.contains("MISMATCH (overridden)"), "{}", o.stderr);
        assert!(o.stderr.contains(want), "{pp:?}: {}", o.stderr);
    }
}
