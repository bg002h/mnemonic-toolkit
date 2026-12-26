//! `export-wallet` refuses a key path that lost its hardening marks, as
//! `bundle` and `convert` do: a shell takes a `'` away when the path is not in
//! quotes, and the written file would name another account's path.
//! `--path-exact` is the way out.

use assert_cmd::Command;

/// The published phrase `abandon … about` at m/84'/0'/0' and at m/48'/0'/0'/2'.
const SINGLE: &str = "xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V";
const COSIGNER: &str = "xpub6DkFAXWQ2dHxq2vatrt9qyA3bXYU4ToWQwCHbf5XB2mSTexcHZCeKS1VZYcPoBd5X8yVcbXFHJR9R8UCVpt82VX1VhR28mCyxUFL4r6KFrf";
const OTHER: &str = "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX";

fn run(args: &[&str]) -> (i32, String, String) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

fn single(format: &str, path: &str, more: &[&str]) -> (i32, String, String) {
    let xpub = format!("@0.xpub={SINGLE}");
    let path = format!("@0.path={path}");
    let mut args = vec!["export-wallet", "--format", format, "--scheme", "bip84"];
    args.extend(["--wallet-name", "vault", "--slot", &xpub]);
    args.extend(["--slot", "@0.fingerprint=73c5da0a", "--slot", &path]);
    args.extend(more);
    run(&args)
}

/// What the message says the path probably is.
fn meant(err: &str) -> String {
    let (_, rest) = err.split_once("The path is probably ").unwrap();
    rest.split_once(": h means").unwrap().0.to_string()
}

#[test]
fn a_slot_path_without_its_marks_is_refused_in_every_format() {
    for format in [
        "bitcoin-core",
        "bitcoin-core-addresses",
        "bip388",
        "coldcard",
        "jade",
        "sparrow",
        "specter",
        "electrum",
        "green",
        "bsms",
        "descriptor",
    ] {
        let (code, out, err) = single(format, "m/84/0/0", &[]);
        assert_eq!((code, out.as_str()), (2, ""), "{format}: {err}");
        assert!(
            err.contains(
                "error: key @0: the path m/84/0/0 begins with 84 without its hardening mark, \
                 so nothing was made."
            ) && err.ends_with("If m/84/0/0 is right as it stands, add --path-exact.\n"),
            "{format}: {err}"
        );
    }
}

#[test]
fn the_refusal_is_that_of_bundle_and_what_it_prints_works() {
    let keys = [
        format!("@0.xpub={COSIGNER}"),
        "@0.fingerprint=73c5da0a".to_string(),
        "@0.path=m/48/0/0/2".to_string(),
        format!("@1.xpub={OTHER}"),
        "@1.fingerprint=b8688df1".to_string(),
        "@1.path=m/48h/0h/0h/2h".to_string(),
    ];
    let mut scheme = vec!["--scheme", "wsh-sortedmulti", "--threshold", "2"];
    for key in &keys {
        scheme.extend(["--slot", key]);
    }
    let bundle = run(&[&["bundle", "--network", "mainnet"], &scheme[..]].concat());
    let export = run(&[&["export-wallet", "--format", "descriptor"], &scheme[..]].concat());
    assert_eq!((bundle.0, export.0), (2, 2), "{} {}", bundle.2, export.2);
    assert_eq!(bundle.2, export.2);
    assert_eq!(export.1, "");

    // The path it names, put in place of the typed one, gives the wallet meant.
    let (_, _, err) = single("descriptor", "m/84/0/0", &[]);
    let path = meant(&err);
    assert_eq!(path, "m/84h/0h/0h");
    let (code, mended, err) = single("descriptor", &path, &[]);
    assert_eq!(code, 0, "{err}");
    assert!(mended.contains("[73c5da0a/84'/0'/0']"), "{mended}");

    // The flag it names takes the path as it stands.
    let (code, exact, err) = single("descriptor", "m/84/0/0", &["--path-exact"]);
    assert_eq!(code, 0, "{err}");
    assert!(exact.contains("[73c5da0a/84/0/0]"), "{exact}");
}

#[test]
fn a_descriptor_and_an_envelope_are_held_to_it_too() {
    let lost = format!("wpkh([73c5da0a/84/0/0]{SINGLE}/<0;1>/*)");
    let descriptor = ["export-wallet", "--format", "descriptor", "--descriptor"];
    let (code, out, err) = run(&[&descriptor[..], &[&lost]].concat());
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("The path is probably m/84h/0h/0h"), "{err}");
    let (code, exact, err) = run(&[&descriptor[..], &[&lost, "--path-exact"]].concat());
    assert_eq!(code, 0, "{err}");
    assert!(exact.contains("[73c5da0a/84/0/0]"), "{exact}");

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("wallet.txt");
    std::fs::write(&file, exact).unwrap();
    let import = ["import-wallet", "--format", "descriptor", "--json"];
    let (code, envelope, err) = run(&[&import[..], &["--blob", file.to_str().unwrap()]].concat());
    assert_eq!(code, 0, "{err}");
    let file = dir.path().join("envelope.json");
    std::fs::write(&file, envelope).unwrap();
    let from = [
        "export-wallet",
        "--format",
        "descriptor",
        "--from-import-json",
        file.to_str().unwrap(),
    ];
    let (code, out, err) = run(&from);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("The path is probably m/84h/0h/0h"), "{err}");
    let (code, out, err) = run(&[&from[..], &["--path-exact"]].concat());
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("[73c5da0a/84/0/0]"), "{out}");
}

/// A path with its marks, and one of a purpose with no rule, pass as before.
#[test]
fn a_path_with_its_marks_is_exported() {
    for path in ["m/84h/0h/0h", "m/84'/0'/0'"] {
        let (code, out, err) = single("descriptor", path, &[]);
        assert_eq!(code, 0, "{path}: {err}");
        assert!(out.contains("[73c5da0a/84'/0'/0']"), "{path}: {out}");
    }
}
