//! A line break inside a passphrase is used, and said, by a verb that reads; a
//! verb that makes something refuses it (`cli_passphrase_edge_space`).
//!
//! One trailing line end is taken off every private channel (uniformity spec
//! 6j J4); what is left is the passphrase. A file with an extra empty line
//! therefore opens another wallet, and that used to pass without a word
//! (`tk-bh1125-ms-parity-companion`). `ms derive` warns.
//!
//! Published test words; the fingerprints are those of the BIP-39 vectors with
//! the passphrases "TREZOR" and "TREZOR\n" (independent BIP-32 code, hunt p1).

#![allow(missing_docs)]

use assert_cmd::Command;

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const PLAIN: &str = "b4e3f5ed";
const WITH_LINE_END: &str = "48efb44f";
const WARNING: &str = "contains a line break or another control character";

/// Run with the seed in `PH`, the passphrase in `PP` and `stdin`.
fn run(args: &[&str], stdin: &str, pp: &str) -> (String, String, i32) {
    let a = Command::cargo_bin("mnemonic")
        .unwrap()
        .env("PH", PHRASE)
        .env("PP", pp)
        .args(args)
        .write_stdin(stdin.to_string())
        .assert();
    let o = a.get_output();
    (
        String::from_utf8(o.stdout.clone()).unwrap(),
        String::from_utf8(o.stderr.clone()).unwrap(),
        o.status.code().unwrap(),
    )
}

const RESTORE: [&str; 7] = [
    "restore",
    "--from",
    "phrase=@env:PH",
    "--scheme",
    "bip84",
    "--network",
    "signet",
];

/// The fingerprint `restore` prints on its first line.
fn fingerprint(out: &str) -> &str {
    let rest = out.strip_prefix("master fingerprint: ").unwrap();
    rest.split_whitespace().next().unwrap()
}

#[test]
fn an_extra_line_end_is_said_on_every_channel() {
    for (text, fp, warned) in [
        ("TREZOR", PLAIN, false),
        ("TREZOR\n", PLAIN, false),
        ("TREZOR\r\n", PLAIN, false),
        ("TREZOR\n\n", WITH_LINE_END, true),
    ] {
        for (channel, from) in [
            (&["--passphrase-stdin"][..], "stdin"),
            (&["--passphrase", "-"][..], "stdin"),
            (&["--passphrase", "@env:PP"][..], "environment variable PP"),
        ] {
            let (out, err, code) = run(&[&RESTORE[..], channel].concat(), text, text);
            assert_eq!(code, 0, "{err}");
            assert_eq!(fingerprint(&out), fp, "{text:?} {channel:?}");
            assert_eq!(err.contains(WARNING), warned, "{text:?} {channel:?}: {err}");
            assert_eq!(
                err.contains(&format!("warning: --passphrase from {from} contains")),
                warned,
                "{err}"
            );
            assert!(!err.contains("TREZOR"), "{err}");
        }
    }
    // On the command line nothing is taken off.
    let (out, err, code) = run(
        &[
            &RESTORE[..],
            &["--allow-argv-secret", "--passphrase", "TREZOR\n"],
        ]
        .concat(),
        "",
        "",
    );
    assert_eq!(code, 0, "{err}");
    assert_eq!(fingerprint(&out), WITH_LINE_END);
    assert!(err.contains(WARNING), "{err}");
}

/// Each verb that takes a passphrase says it: they share one reader.
#[test]
fn every_verb_with_a_passphrase_says_it() {
    let signet = ["--network", "signet"];
    let slot = ["--slot", "@0.phrase=@env:PH", "--scheme", "bip84"];
    let from = ["--from", "phrase=@env:PH"];
    let xpub = "tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M";
    let rows: [(&str, Vec<&str>); 6] = [
        ("bundle", [&["bundle"][..], &signet, &slot].concat()),
        ("restore", [&["restore"][..], &signet, &from].concat()),
        (
            "addresses",
            [
                &["addresses"][..],
                &signet,
                &from,
                &["--address-type", "p2wpkh"],
            ]
            .concat(),
        ),
        (
            "derive-child",
            [
                &["derive-child"][..],
                &from,
                &["--application", "bip39", "--length", "12", "--index", "0"],
            ]
            .concat(),
        ),
        (
            "slip39 split",
            [
                &["slip39", "split"][..],
                &from,
                &["--group-threshold", "1", "--group", "3,2"],
            ]
            .concat(),
        ),
        (
            "xpub-search",
            [
                &["xpub-search", "path-of-xpub"][..],
                &signet,
                &[
                    "--allow-argv-secret",
                    "--phrase",
                    PHRASE,
                    "--target-xpub",
                    xpub,
                ],
            ]
            .concat(),
        ),
    ];
    for (verb, args) in rows {
        for (text, warned) in [("TREZOR\n", false), ("TREZOR\n\n", true)] {
            let (_, err, code) = run(&[&args[..], &["--passphrase-stdin"]].concat(), text, "");
            assert_ne!(code, 64, "{verb}: {err}");
            let text = if ["restore", "xpub-search"].contains(&verb) {
                WARNING
            } else {
                "holds a line break at character 7, so it was not used"
            };
            assert_eq!(
                err.matches(text).count(),
                usize::from(warned),
                "{verb}: {err}"
            );
        }
    }
}
