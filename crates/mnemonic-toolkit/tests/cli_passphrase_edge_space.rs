//! arch6j-r1-s1-created-edge-space (constellation uniformity spec §6j J4,
//! ruled 2026-12-08): a verb that makes something with a passphrase refuses one
//! that begins or ends with a space, exit 8, and makes nothing;
//! `--passphrase-exact` uses it as given. One outside 1 to 100 printable ASCII
//! characters is refused with or without the flag (ruled 2026-11-23). All
//! fixtures are public test vectors, on signet.

use assert_cmd::Command;
use std::process::Output;

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const EDGE: &str = "begins or ends with spaces, tabs or a byte-order mark, so it was not used. Remove them; or, if they are part of the passphrase, give --passphrase-exact, here and every time this passphrase is read.";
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

/// A verb that makes something takes 1 to 100 printable ASCII characters (ruling
/// of 2026-11-23, spec §6j J4). What else a passphrase holds is named with its
/// place, a visible character by its place alone.
const LIMIT: &str = ", so it was not used. A command that makes something takes a passphrase of 1 to 100 printable ASCII characters: letters, digits, punctuation and spaces. ";
const STILL: &str =
    "still take it: `restore`, `verify-bundle`, `slip39 combine` and `xpub-search`. None of them gives a private key, a BIP-85 child or a silent-payment address: if you made one of those with this passphrase, the release 0.113.1 of mnemonic makes it again.";

fn over_limit(row: &str, o: &Output, source: &str, what: &str) {
    refused(row, o, source, &format!("{what}{LIMIT}"));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains(STILL), "{row}: {err}");
    // It was not used, so no line says that it is used as it is.
    assert!(!err.contains("used exactly as it is"), "{row}: {err}");
    // The flag does not lift the limit, so it is not offered.
    assert!(!err.contains("--passphrase-exact"), "{row}: {err}");
}

#[test]
fn making_verbs_refuse_what_is_not_printable_ascii() {
    let file = secret_file();
    let silent: &[&str] = &[
        "silent-payment",
        "--network",
        "signet",
        "--secret-file",
        file.path().to_str().unwrap(),
    ];
    let long = "x".repeat(101);
    for verb in [BUNDLE, SPLIT, DERIVE, silent, ADDRESSES, CONVERT_FP] {
        for (pw, what) in [
            (
                "TREZOR\u{200b}",
                "holds a zero-width space (U+200B) at character 7",
            ),
            (
                "TRE\u{ad}ZOR",
                "holds a soft hyphen (U+00AD) at character 4",
            ),
            (
                "\u{2060}TREZOR",
                "holds a word joiner (U+2060) at character 1",
            ),
            (
                "\u{200e}TREZOR",
                "holds an invisible character (U+200E) at character 1",
            ),
            (
                "\u{feff}TREZOR",
                "holds a byte-order mark (U+FEFF) at character 1",
            ),
            (
                "TREZOR\u{a0}",
                "holds a no-break space (U+00A0) at character 7",
            ),
            (
                "TREZOR\u{3000}",
                "holds a space that is not the plain one (U+3000) at character 7",
            ),
            ("\tTREZOR", "holds a tab at character 1"),
            ("TREZOR\n", "holds a line break at character 7"),
            ("TREZOR \r\n", "holds a line break at character 8"),
            (
                "TREZ\u{7}OR",
                "holds a control character (U+0007) at character 5",
            ),
            (
                "TR\u{c9}SOR",
                "holds a character that is not ASCII at character 3",
            ),
            (
                "\u{b4}TREZOR",
                "holds a character that is not ASCII at character 1",
            ),
            (&long, "is longer than 100 characters"),
        ] {
            let row = format!("{} {pw:?}", verb[0]);
            for extra in [
                &["--passphrase-stdin"][..],
                &["--passphrase-stdin", "--passphrase-exact"][..],
            ] {
                let o = run(verb, extra, "", &format!("{pw}\n"));
                over_limit(&row, &o, "stdin", what);
                let err = String::from_utf8_lossy(&o.stderr);
                assert!(!err.contains('\u{c9}') && !err.contains(&long), "{err}");
            }
            let o = run(verb, &["--passphrase", "@env:PW"], &format!("{pw}\n"), "");
            over_limit(&row, &o, "environment variable PW", what);
            let o = run(verb, &["--allow-argv-secret", "--passphrase", pw], "", "");
            over_limit(&row, &o, "the command line", what);
        }
        let most = format!("{}\n", "~".repeat(100));
        let o = run(verb, &["--passphrase-stdin"], "", &most);
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(0), "{}: {err}", verb[0]);
    }
}

/// The verbs that read take every passphrase, as the refusal says. What cannot
/// be seen is named once, with its place.
#[test]
fn reading_verbs_take_it_and_name_what_cannot_be_seen() {
    let restore = &[
        "restore",
        "--network",
        "signet",
        "--from",
        "phrase=@env:PH",
        "--template",
        "bip84",
    ];
    for (pw, want) in [
        (
            "TREZOR\u{200b}",
            "contains a zero-width space (U+200B) at character 7",
        ),
        (
            "TRE\u{ad}ZOR",
            "contains a soft hyphen (U+00AD) at character 4",
        ),
    ] {
        let o = run(restore, &["--passphrase-stdin"], "", &format!("{pw}\n"));
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(0), "{pw:?}: {err}");
        assert!(
            err.contains(&format!("--passphrase from stdin {want}")),
            "{err}"
        );
        assert_eq!(err.matches("used exactly as it is").count(), 1, "{err}");
        let extra = ["--allow-argv-secret", "--passphrase", pw];
        let o = run(restore, &extra, "", "");
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains(want), "{err}");
    }
    for pw in ["TR\u{c9}SOR\n", "TREZOR\n"] {
        let o = run(restore, &["--passphrase-stdin"], "", pw);
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(0), "{pw:?}: {err}");
        assert!(!err.contains("used exactly as it is"), "{pw:?}: {err}");
    }
}

/// A list of candidates is a passphrase channel too: the lines that hold what
/// cannot be seen are named by number, and tried as they are.
#[test]
fn a_candidate_list_names_the_lines_that_hold_what_cannot_be_seen() {
    let (dir, list) = (
        tempfile::tempdir().unwrap(),
        "one\ntwo \n\nTREZOR\u{200b}\nfour\n",
    );
    let file = dir.path().join("list");
    std::fs::write(&file, list).unwrap();
    let verb = [
        "--allow-argv-secret",
        "xpub-search",
        "passphrase-of-xpub",
        "--network",
        "signet",
        "--phrase",
        PHRASE,
        "--target-xpub",
        "tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M",
        "--passphrase-candidates-file",
        file.to_str().unwrap(),
    ];
    let o = run(&verb, &[], "", "");
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(1), "{err}");
    let want = "warning: --passphrase-candidates-file: line(s) 2, 4 begin or end with a space or hold a character that cannot be seen; each was tried exactly as it is";
    assert!(err.contains(want), "{err}");
    std::fs::write(&file, "one\ntwo\n").unwrap();
    let o = run(&verb, &[], "", "");
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(!err.contains("cannot be seen"), "{err}");
}

/// Every channel, and every character the rule names.
#[test]
fn making_verbs_refuse_an_edge_space() {
    for verb in [BUNDLE, SPLIT] {
        for pw in ["TREZOR ", " TREZOR", "   TREZOR  "] {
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

#[test]
fn making_verbs_refuse_a_passphrase_of_spaces_only() {
    for verb in [BUNDLE, SPLIT] {
        let o = run(verb, &["--passphrase-stdin"], "", "   \n");
        refused(verb[0], &o, "stdin", &format!("{ONLY}--passphrase-stdin."));
        let o = run(verb, &["--passphrase", "@env:PW"], "  ", "");
        refused(
            verb[0],
            &o,
            "environment variable PW",
            &format!("{ONLY}--passphrase."),
        );
    }
}

/// Inner spaces and an empty passphrase are not edges.
#[test]
fn making_verbs_take_every_other_passphrase() {
    for pw in ["TREZOR\n", "a b\n", "\n"] {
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
        for pw in [" TREZOR\n", "TREZOR \n"] {
            let o = run(verb, &["--passphrase-stdin"], "", pw);
            refused(verb[0], &o, "stdin", EDGE);
        }
        let o = run(verb, &["--passphrase", "-"], "", "TREZOR  \n");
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
