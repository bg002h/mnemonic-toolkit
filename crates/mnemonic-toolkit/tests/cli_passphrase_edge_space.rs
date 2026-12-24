//! arch6j-r1-s1-created-edge-space (constellation uniformity spec §6j J4,
//! ruled 2026-12-08): a verb that makes something with a passphrase refuses one
//! that begins or ends with a space, a tab or a byte-order mark, exit 8, and
//! makes nothing; `--passphrase-exact` uses it as given. All fixtures are
//! public test vectors, on signet.

use assert_cmd::Command;
use std::process::Output;

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const EDGE: &str = "begins or ends with spaces, tabs or a byte-order mark, so it was not used. Remove them; or, if they are part of the passphrase, give --passphrase-exact.";
const ONLY: &str = "held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, leave out ";

const BUNDLE: &[&str] = &[
    "bundle",
    "--network",
    "signet",
    "--scheme",
    "bip84",
    "--slot",
    "@0.phrase=@env:PH",
];
const SPLIT: &[&str] = &[
    "slip39",
    "split",
    "--from",
    "phrase=@env:PH",
    "--group-threshold",
    "1",
    "--group",
    "2,2",
];

fn run(verb: &[&str], extra: &[&str], env: &str, stdin: &str) -> Output {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(verb)
        .args(extra)
        .env("PH", PHRASE)
        .env("PW", env)
        .write_stdin(stdin.to_owned())
        .output()
        .unwrap()
}

fn refused(row: &str, o: &Output, source: &str, tail: &str) {
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(8), "{row}: {err}");
    let want = format!("the passphrase from {source} {tail}");
    assert!(err.contains(&want), "{row}: want {want:?} in {err}");
    assert!(!err.contains("TREZOR"), "{row} echoed: {err}");
    assert!(o.stdout.is_empty(), "{row}: something was made");
}

/// Every channel, and every character the rule names.
#[test]
fn making_verbs_refuse_an_edge_space() {
    for verb in [BUNDLE, SPLIT] {
        for pw in [
            "TREZOR ",
            " TREZOR",
            "\tTREZOR",
            "TREZOR\u{a0}",
            "TREZOR\u{2003}",
            "TREZOR\u{3000}",
            "\u{feff}TREZOR",
        ] {
            let row = format!("{} {pw:?}", verb[0]);
            let o = run(verb, &["--passphrase-stdin"], "", &format!("{pw}\n"));
            refused(&row, &o, "stdin", EDGE);
        }
        let o = run(verb, &["--passphrase", "-"], "", "TREZOR \n");
        refused(verb[0], &o, "stdin", EDGE);
        let o = run(verb, &["--passphrase", "@env:PW"], "TREZOR ", "");
        refused(verb[0], &o, "environment variable PW", EDGE);
        let o = run(
            verb,
            &["--allow-argv-secret", "--passphrase", "TREZOR "],
            "",
            "",
        );
        refused(verb[0], &o, "the command line", EDGE);
    }
}

/// A second line end, or one in an argument, does not hide the space before
/// it. Line ends with no space before them are taken as before.
#[test]
fn making_verbs_refuse_an_edge_space_before_a_line_end() {
    for stdin in ["TREZOR \n\n", "TREZOR \r\n\r\n", "TREZOR\t\n\n\n"] {
        let o = run(BUNDLE, &["--passphrase-stdin"], "", stdin);
        refused(stdin, &o, "stdin", EDGE);
    }
    let o = run(
        BUNDLE,
        &["--allow-argv-secret", "--passphrase", "TREZOR \n"],
        "",
        "",
    );
    refused("argv", &o, "the command line", EDGE);
    let o = run(BUNDLE, &["--passphrase", "@env:PW"], "TREZOR \n\n", "");
    refused("env", &o, "environment variable PW", EDGE);
    let o = run(BUNDLE, &["--passphrase-stdin"], "", "TREZOR\n\n");
    assert_eq!(o.status.code(), Some(0), "{:?}", o.stderr);
}

/// "Begins or ends with ... a byte-order mark": the end counts as the start does.
#[test]
fn making_verbs_refuse_a_byte_order_mark_at_the_end() {
    for stdin in ["TREZOR\u{feff}\n", "TREZOR \u{feff}\n", "TREZOR\u{feff} \n"] {
        let o = run(BUNDLE, &["--passphrase-stdin"], "", stdin);
        refused(stdin, &o, "stdin", EDGE);
    }
    let o = run(BUNDLE, &["--passphrase-stdin"], "", "\u{feff}\u{feff}\n");
    refused(
        "only marks",
        &o,
        "stdin",
        &format!("{ONLY}--passphrase-stdin."),
    );
}

#[test]
fn making_verbs_refuse_a_passphrase_of_spaces_only() {
    for verb in [BUNDLE, SPLIT] {
        for pw in ["   \n", "\u{feff}\n"] {
            let o = run(verb, &["--passphrase-stdin"], "", pw);
            refused(verb[0], &o, "stdin", &format!("{ONLY}--passphrase-stdin."));
        }
        let o = run(verb, &["--passphrase", "@env:PW"], "  ", "");
        refused(
            verb[0],
            &o,
            "environment variable PW",
            &format!("{ONLY}--passphrase."),
        );
    }
}

/// Inner spaces, an empty passphrase and a leading U+00B4 (whose NFKD begins
/// with a space) are not edges.
#[test]
fn making_verbs_take_every_other_passphrase() {
    for pw in ["TREZOR\n", "a b\n", "\n", "\u{b4}TREZOR\n"] {
        let o = run(BUNDLE, &["--passphrase-stdin"], "", pw);
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(0), "{pw:?}: {err}");
    }
    let o = run(SPLIT, &["--passphrase-stdin"], "", "a b\n");
    assert_eq!(o.status.code(), Some(0), "{:?}", o.stderr);
}

/// The override makes the wallet the same command made before the rule.
#[test]
fn passphrase_exact_uses_the_edge_space() {
    for (pw, fp) in [("TREZOR \n", "1727e924"), ("   \n", "f7922428")] {
        let o = run(
            BUNDLE,
            &["--passphrase-stdin", "--passphrase-exact"],
            "",
            pw,
        );
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(0), "{pw:?}: {err}");
        assert!(
            err.contains(&format!("# fingerprint: {fp}")),
            "{pw:?}: {err}"
        );
    }
}

const DERIVE: &[&str] = &[
    "derive-child",
    "--from",
    "phrase=@env:PH",
    "--application",
    "bip39",
    "--length",
    "12",
    "--index",
    "0",
];

/// The public phrase in a file, for `silent-payment --secret-file`.
fn secret_file() -> tempfile::NamedTempFile {
    let f = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(f.path(), PHRASE).unwrap();
    f
}

/// `derive-child` and `silent-payment` make something too: child words, and an
/// address to be paid.
#[test]
fn derive_child_and_silent_payment_refuse_an_edge_space() {
    let file = secret_file();
    let silent: &[&str] = &[
        "silent-payment",
        "--network",
        "signet",
        "--secret-file",
        file.path().to_str().unwrap(),
    ];
    for verb in [DERIVE, silent] {
        let o = run(verb, &["--passphrase-stdin"], "", "TREZOR \n");
        refused(verb[0], &o, "stdin", EDGE);
        let o = run(verb, &["--passphrase", "-"], "", " TREZOR\n");
        refused(verb[0], &o, "stdin", EDGE);
        let o = run(verb, &["--passphrase", "@env:PW"], "TREZOR ", "");
        refused(verb[0], &o, "environment variable PW", EDGE);
        let o = run(
            verb,
            &["--allow-argv-secret", "--passphrase", "TREZOR "],
            "",
            "",
        );
        refused(verb[0], &o, "the command line", EDGE);
        let o = run(verb, &["--passphrase-stdin"], "", "  \n");
        refused(verb[0], &o, "stdin", &format!("{ONLY}--passphrase-stdin."));
    }
}

#[test]
fn derive_child_and_silent_payment_use_the_edge_space_under_passphrase_exact() {
    let file = secret_file();
    let silent: &[&str] = &[
        "silent-payment",
        "--network",
        "signet",
        "--secret-file",
        file.path().to_str().unwrap(),
    ];
    for (verb, with_space, without) in [
        (DERIVE, "option love merit", "climb typical because"),
        (
            silent,
            "tsp1qqgdlw5qn3ctwtqnxqm70rp48fwuzzrv0ld573fxlhyles0k73sfdjq6tcsgpxfdwcnkzdwysw4wqh6khlenvdaa26ccsa9hwjd6yxqsmpsl8z9qs",
            "tsp1qqdl78wd59txtfaxsmrxlkw70fte5qa37aec2awetfm8wr2845t9r5qeyuxx2ahssmga53wjtektr3tf2d0xavq8ar0nahp27gq65wuu76c5j7qkh",
        ),
    ] {
        for (extra, pw, want) in [
            (
                &["--passphrase-stdin", "--passphrase-exact"][..],
                "TREZOR \n",
                with_space,
            ),
            (&["--passphrase-stdin"][..], "TREZOR\n", without),
            (
                &["--passphrase-stdin", "--passphrase-exact"][..],
                "TREZOR\n",
                without,
            ),
        ] {
            let o = run(verb, extra, "", pw);
            let out = String::from_utf8_lossy(&o.stdout);
            let err = String::from_utf8_lossy(&o.stderr);
            assert_eq!(o.status.code(), Some(0), "{} {pw:?}: {err}", verb[0]);
            assert!(out.contains(want), "{} {pw:?}: {out}", verb[0]);
        }
    }
}

const ADDRESSES: &[&str] = &[
    "addresses",
    "--network",
    "signet",
    "--from",
    "phrase=@env:PH",
    "--address-type",
    "p2wpkh",
    "--count",
    "1",
];
/// First signet p2wpkh address of the public phrase with `TREZOR`, and with
/// `TREZOR` and one space.
const ADDR_CLEAN: &str = "tb1qfwxzlmn42rh6wu6gt4f0yrfpe4gf0jtwgxagrr";
const ADDR_SPACE: &str = "tb1qqwxh32mfdvewyfylae0qngvhglw4vj9d32sjf4";

const CONVERT_FP: &[&str] = &[
    "convert",
    "--from",
    "phrase=@env:PH",
    "--to",
    "fingerprint",
    "--template",
    "bip84",
];

/// `addresses` prints addresses to be paid, and what `convert` derives from a
/// passphrase is built on: both refuse, on every way in.
#[test]
fn addresses_and_convert_refuse_an_edge_space() {
    for verb in [ADDRESSES, CONVERT_FP] {
        for pw in [" TREZOR\n", "TREZOR \n", "TREZOR\t\n", "\u{feff}TREZOR\n"] {
            let o = run(verb, &["--passphrase-stdin"], "", pw);
            refused(verb[0], &o, "stdin", EDGE);
        }
        let o = run(verb, &["--passphrase", "-"], "", "TREZOR\u{feff}\n");
        refused(verb[0], &o, "stdin", EDGE);
        let o = run(verb, &["--passphrase", "@env:PW"], "TREZOR ", "");
        refused(verb[0], &o, "environment variable PW", EDGE);
        let o = run(
            verb,
            &["--allow-argv-secret", "--passphrase", "TREZOR "],
            "",
            "",
        );
        refused(verb[0], &o, "the command line", EDGE);
        let o = run(verb, &["--passphrase-stdin"], "", "  \n");
        refused(verb[0], &o, "stdin", &format!("{ONLY}--passphrase-stdin."));
    }
}

#[test]
fn addresses_and_convert_keep_every_other_passphrase_and_passphrase_exact() {
    for (verb, clean, spaced) in [
        (ADDRESSES, ADDR_CLEAN, ADDR_SPACE),
        (CONVERT_FP, "b4e3f5ed", "1727e924"),
    ] {
        for (extra, pw, want) in [
            (&["--passphrase-stdin"][..], "TREZOR\n", clean),
            (
                &["--passphrase-stdin", "--passphrase-exact"][..],
                "TREZOR\n",
                clean,
            ),
            (
                &["--passphrase-stdin", "--passphrase-exact"][..],
                "TREZOR \n",
                spaced,
            ),
        ] {
            let o = run(verb, extra, "", pw);
            let out = String::from_utf8_lossy(&o.stdout);
            let err = String::from_utf8_lossy(&o.stderr);
            assert_eq!(o.status.code(), Some(0), "{} {pw:?}: {err}", verb[0]);
            assert!(out.contains(want), "{} {pw:?}: {out}", verb[0]);
        }
        for pw in ["a b\n", "\n"] {
            let o = run(verb, &["--passphrase-stdin"], "", pw);
            assert_eq!(o.status.code(), Some(0), "{pw:?}: {:?}", o.stderr);
        }
    }
}

/// Every `convert` output that uses the BIP-39 passphrase, from every source
/// that has one.
#[test]
fn every_convert_output_that_uses_the_passphrase_refuses_an_edge_space() {
    let zeros = "0".repeat(32);
    let seedqr = format!("{}0003", "0000".repeat(11));
    let dir = tempfile::tempdir().unwrap();
    let out_dir = dir.path().to_str().unwrap();
    let entropy = format!("entropy={zeros}");
    let seedqr = format!("seedqr={seedqr}");
    let rows: &[&[&str]] = &[
        &[
            "--from",
            "phrase=@env:PH",
            "--to",
            "xpub",
            "--template",
            "bip84",
        ],
        &[
            "--from",
            "phrase=@env:PH",
            "--to",
            "xprv",
            "--template",
            "bip84",
        ],
        &[
            "--from",
            "phrase=@env:PH",
            "--to",
            "wif",
            "--path",
            "m/84'/1'/0'/0/0",
        ],
        &[
            "--from",
            "phrase=@env:PH",
            "--to",
            "address",
            "--script-type",
            "p2wpkh",
            "--path",
            "m/84'/1'/0'/0/0",
        ],
        &[
            "--from",
            "phrase=@env:PH",
            "--to",
            "bip38",
            "--path",
            "m/84'/0'/0'/0/0",
            "--bip38-passphrase",
            "@env:PW",
        ],
        &[
            "--from",
            "phrase=@env:PH",
            "--to",
            "entropy,fingerprint",
            "--template",
            "bip84",
        ],
        &[
            "--allow-argv-secret",
            "--from",
            &entropy,
            "--to",
            "fingerprint",
            "--template",
            "bip84",
        ],
        &[
            "--allow-argv-secret",
            "--from",
            &seedqr,
            "--to",
            "xpub",
            "--template",
            "bip84",
        ],
        &[
            "--from",
            "phrase=@env:PH",
            "--to",
            "phrase",
            "--phrase-out-dir",
            out_dir,
            "--name-with-passphrase-fp",
        ],
    ];
    for row in rows {
        let mut verb = vec!["convert"];
        verb.extend_from_slice(row);
        let o = run(&verb, &["--passphrase-stdin"], "x", "TREZOR \n");
        refused(&row.join(" "), &o, "stdin", EDGE);
    }
    assert_eq!(
        std::fs::read_dir(out_dir).unwrap().count(),
        0,
        "a file was written"
    );
}

/// The passphrase plays no part, or the space is in a BIP-38 passphrase (which
/// keeps its bytes, spec §6j J4): nothing new is refused.
#[test]
fn convert_takes_an_edge_space_where_no_bip39_passphrase_is_used() {
    for to in ["entropy", "ms1"] {
        let verb = ["convert", "--from", "phrase=@env:PH", "--to", to];
        let o = run(&verb, &["--passphrase-stdin"], "", "TREZOR \n");
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(0), "{to}: {err}");
        assert!(err.contains("--passphrase ignored"), "{to}: {err}");
    }
    let verb = [
        "convert",
        "--from",
        "phrase=@env:PH",
        "--to",
        "bip38",
        "--path",
        "m/84'/0'/0'/0/0",
        "--bip38-passphrase",
        "@env:PW",
    ];
    let o = run(&verb, &[], "x ", "");
    assert_eq!(o.status.code(), Some(0), "{:?}", o.stderr);
}

/// `addresses` also derives from an Electrum seed and passphrase, and prints
/// addresses to be paid; a `--from` that takes no passphrase keeps its own
/// refusal.
#[test]
fn addresses_refuses_an_edge_space_on_an_electrum_seed() {
    let verb = [
        "addresses",
        "--from",
        "electrum-phrase=@env:PW",
        "--address-type",
        "p2wpkh",
    ];
    let electrum =
        "wild father tree among universe such mobile favorite target dynamic credit identify";
    let o = run(&verb, &["--passphrase-stdin"], electrum, "TREZOR \n");
    refused("electrum", &o, "stdin", EDGE);
    let verb = [
        "addresses",
        "--from",
        "xpub=@env:PW",
        "--address-type",
        "p2wpkh",
    ];
    let o = run(&verb, &["--passphrase-stdin"], "x", "TREZOR \n");
    assert_eq!(o.status.code(), Some(64), "{:?}", o.stderr);
}

/// An xprv is the master already: the passphrase is ignored with a warning, as
/// before, so there is nothing to refuse.
#[test]
fn derive_child_and_silent_payment_still_ignore_a_passphrase_on_an_xprv() {
    let file = tempfile::NamedTempFile::new().unwrap();
    // BIP-32 test vector 1, master.
    let xprv = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
    std::fs::write(file.path(), xprv).unwrap();
    let silent: &[&str] = &[
        "silent-payment",
        "--secret-file",
        file.path().to_str().unwrap(),
    ];
    let derive: &[&str] = &[
        "derive-child",
        "--from",
        "xprv=@env:PH",
        "--application",
        "bip39",
        "--length",
        "12",
        "--index",
        "0",
    ];
    for verb in [derive, silent] {
        let o = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(verb)
            .arg("--passphrase-stdin")
            .env("PH", xprv)
            .write_stdin("TREZOR \n")
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(0), "{}: {err}", verb[0]);
        assert!(err.contains("ignored"), "{}: {err}", verb[0]);
    }
}
