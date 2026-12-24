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
