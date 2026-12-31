//! A path typed without quotes loses its `'` marks to the shell: `m/84'/1'/0'/0/0`
//! reaches the tool as `m/84/1/0/0/0`, a path no wallet uses, and `convert` and
//! `bundle` made keys, addresses and cards at it (hunt w-paste, find F2). A path
//! that begins with a known purpose without its mark is refused; `--path-exact`
//! takes it. Published test words, on signet.

use assert_cmd::Command;

const SEED: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// Exit code, stdout, stderr.
fn run(args: &[&str]) -> (i32, String, String) {
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .env("SEED", SEED)
        .output()
        .unwrap();
    (
        o.status.code().unwrap(),
        String::from_utf8(o.stdout).unwrap(),
        String::from_utf8(o.stderr).unwrap(),
    )
}

/// Refused (exit 2) with nothing on stdout: the message names the path read, the
/// path meant and the flag; with the flag the same command runs.
fn refused(args: &[&str], read: &str, meant: &str) {
    let (code, out, err) = run(args);
    assert_eq!((code, out.as_str()), (2, ""), "{args:?}: {err}");
    for want in [
        format!("the path {read} "),
        meant.to_string(),
        "--path-exact".to_string(),
    ] {
        assert!(err.contains(&want), "{args:?}: no {want:?} in {err}");
    }
    let (code, out, err) = run(&[args, &["--path-exact"]].concat());
    assert!(code == 0 || code == 4, "{args:?}: {err}");
    assert!(!out.is_empty(), "{args:?}");
}

fn convert<'a>(to: &'a str, path: &'a str) -> Vec<&'a str> {
    let mut args = vec!["convert", "--from", "phrase=@env:SEED", "--to", to];
    args.extend(["--network", "signet", "--path", path]);
    if to == "address" {
        args.extend(["--script-type", "p2wpkh"]);
    }
    args
}

/// The key of `SEED` at `path`.
fn xpub(path: &str) -> String {
    let (code, out, err) = run(&[&convert("xpub", path)[..], &["--path-exact"]].concat());
    assert_eq!(code, 0, "{err}");
    out.trim().strip_prefix("xpub: ").unwrap().to_string()
}

#[test]
fn convert_refuses_a_known_purpose_without_its_mark() {
    for (to, read, meant) in [
        ("xpub", "m/48/1/0/2", "m/48h/1h/0h/2h"),
        ("xprv", "m/84/1/0", "m/84h/1h/0h"),
        ("wif", "m/84/1/0/0/0", "m/84h/1h/0h/0/0"),
        ("address", "m/44/1/0/0/0", "m/44h/1h/0h/0/0"),
        ("address", "m/49/1/0/1/7", "m/49h/1h/0h/1/7"),
        ("xpub", "m/86/1/0", "m/86h/1h/0h"),
        ("xpub", "m/87/1/0", "m/87h/1h/0h"),
        ("xpub", "m/45/0/0", "m/45h/0/0"),
        ("xpub", "m/84", "m/84h"),
        ("xpub", "m/352/1/0/0", "m/352h/1h/0h/0h"),
        ("address", "m/270028/1/5/0/3", "m/270028h/1h/5h/0/3"),
        ("xpub", "m/270028/1/0/0", "m/270028h/1h/0h/0h"),
        ("xpub", "m/270028/1/0/1", "m/270028h/1h/0h/1h"),
        // A mark that got through stays as it is.
        ("xpub", "m/84/1h/0", "m/84h/1h/0h"),
    ] {
        refused(&convert(to, read), read, meant);
    }
}

#[test]
fn convert_takes_marked_and_custom_paths_as_before() {
    for path in [
        "m/84'/1'/0'",
        "m/84h/1h/0h",
        "m",
        "m/0/0",
        "m/1/84/0",
        "m/352h/1h/0h",
        "m/352h/1h/0h/1h/0",
        "m/270028h/1h/5h",
        "m/270028h/1h/5h/0h",
        "m/270028h/1h/5h/0/3",
        "m/270029/1/0",
    ] {
        let (code, _, err) = run(&convert("xpub", path));
        assert_eq!(code, 0, "{path}: {err}");
        assert!(!err.contains("--path-exact"), "{path}: {err}");
    }
}

/// Under a known purpose the steps down to the account (for 48 the script type)
/// are hardened by rule: a mark lost there is refused too, and the step named.
#[test]
fn convert_refuses_a_mark_lost_later_in_the_path() {
    for (path, read, meant, what) in [
        (
            "m/84'/1'/0/0/0",
            "m/84h/1h/0/0/0",
            "m/84h/1h/0h/0/0",
            "has 0 at step 3",
        ),
        ("m/84h/1/0h", "m/84h/1/0h", "m/84h/1h/0h", "has 1 at step 2"),
        ("m/44'/1'/5", "m/44h/1h/5", "m/44h/1h/5h", "has 5 at step 3"),
        ("m/49'/1/0'", "m/49h/1/0h", "m/49h/1h/0h", "has 1 at step 2"),
        ("m/86'/1'/0", "m/86h/1h/0", "m/86h/1h/0h", "has 0 at step 3"),
        ("m/87'/1/0", "m/87h/1/0", "m/87h/1h/0h", "has 1 at step 2"),
        (
            "m/48'/1'/0'/2",
            "m/48h/1h/0h/2",
            "m/48h/1h/0h/2h",
            "has 2 at step 4",
        ),
        (
            "m/352'/1'/0'/1/0",
            "m/352h/1h/0h/1/0",
            "m/352h/1h/0h/1h/0",
            "has 1 at step 4",
        ),
        (
            "m/270028'/1'/5",
            "m/270028h/1h/5",
            "m/270028h/1h/5h",
            "has 5 at step 3",
        ),
    ] {
        let args = convert("xpub", path);
        refused(&args, read, meant);
        let (_, _, err) = run(&args);
        let want = format!("the path {read} {what} without its hardening mark");
        assert!(err.contains(&want), "{path}: {err}");
    }
}

/// The steps below the account are unhardened by rule, and purpose 45 has no
/// hardened step but its own.
#[test]
fn convert_takes_the_unhardened_steps_below_the_account() {
    for path in [
        "m/84'/1'/0'/0/0",
        "m/44h/1h/0h/1/7",
        "m/48h/1h/0h/2h/0/0",
        "m/45h/0/0",
        "m/84h/1h",
    ] {
        let (code, _, err) = run(&convert("xpub", path));
        assert_eq!(code, 0, "{path}: {err}");
        assert!(!err.contains("--path-exact"), "{path}: {err}");
    }
}

#[test]
fn bundle_refuses_a_descriptor_account_without_its_mark() {
    let key = xpub("m/84h/1h/0");
    let d = format!("wpkh([73c5da0a/84h/1h/0]{key}/<0;1>/*)");
    let mut args = vec!["bundle", "--network", "signet", "--no-engraving-card"];
    args.extend(["--descriptor", &d]);
    refused(&args, "m/84h/1h/0", "m/84h/1h/0h");
    let key = xpub("m/270028h/1h/3");
    let d = format!("wpkh([73c5da0a/270028h/1h/3]{key}/<0;1>/*)");
    for verb in ["bundle", "export-wallet"] {
        let args = [verb, "--network", "signet", "--descriptor", &d];
        refused(&args, "m/270028h/1h/3", "m/270028h/1h/3h");
    }
}

/// From an xpub the path meant cannot be derived, so the advice is another one.
#[test]
fn convert_from_an_xpub_says_where_to_start() {
    let key = format!("xpub={}", xpub("m"));
    let mut args = vec!["convert", "--from", &key, "--to", "address"];
    args.extend(["--network", "signet", "--script-type", "p2wpkh"]);
    args.extend(["--path", "m/84/1/0/0/0"]);
    refused(&args, "m/84/1/0/0/0", "m/84h/1h/0h/0/0");
    let (_, _, err) = run(&args);
    assert!(err.contains("start from the seed"), "{err}");
}

/// No xpub reaches a path with a step marked h, with `--path-exact` or without,
/// so the flag is not advised there.
#[test]
fn convert_from_an_xpub_does_not_advise_a_flag_that_cannot_help() {
    let key = format!("xpub={}", xpub("m/84h/1h/0h"));
    let mut args = vec!["convert", "--from", &key, "--to", "address"];
    args.extend(["--network", "signet", "--script-type", "p2wpkh"]);
    args.extend(["--path", "m/84h/1h/0/0/0"]);
    let (code, out, err) = run(&args);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("start from the seed"), "{err}");
    assert!(!err.contains("--path-exact"), "{err}");
    let (code, _, err) = run(&[&args[..], &["--path-exact"]].concat());
    assert_ne!(code, 0, "{err}");
}

/// `m/45h/0/0` is taken without the flag, and the help says so.
#[test]
fn the_help_says_that_45_has_one_marked_step() {
    for verb in ["bundle", "convert"] {
        let (_, out, _) = run(&[verb, "--help"]);
        let help = out.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(help.contains("under 45 only the purpose counts"), "{verb}");
    }
}

#[test]
fn bundle_refuses_a_slot_path_without_its_mark() {
    let mut base = vec!["bundle", "--network", "signet", "--no-engraving-card"];
    base.push("--descriptor");
    // A key given with its path.
    let key = format!("@0.xpub={}", xpub("m/48/1/0/2"));
    let mut args = base.clone();
    args.extend(["wsh(pk(@0/<0;1>/*))", "--slot", &key]);
    args.extend(["--slot", "@0.fingerprint=73c5da0a"]);
    args.extend(["--slot", "@0.path=m/48/1/0/2"]);
    refused(&args, "m/48/1/0/2", "m/48h/1h/0h/2h");
    // A seed with its path.
    let mut args = base.clone();
    args.extend(["wsh(and_v(v:pk(@0/<0;1>/*),older(144)))"]);
    args.extend(["--slot", "@0.phrase=@env:SEED"]);
    args.extend(["--slot", "@0.path=m/48/1/0/2"]);
    refused(&args, "m/48/1/0/2", "m/48h/1h/0h/2h");
}

/// The path in a descriptor loses its marks in the same way.
#[test]
fn bundle_refuses_a_descriptor_path_without_its_mark() {
    let key = xpub("m/84/1/0");
    let d = format!("wpkh([73c5da0a/84/1/0]{key}/<0;1>/*)");
    let mut args = vec!["bundle", "--network", "signet", "--no-engraving-card"];
    args.extend(["--descriptor", &d]);
    refused(&args, "m/84/1/0", "m/84h/1h/0h");
    // The lost mark is named, not the key's header, which rules the path out too.
    let real = xpub("m/84h/1h/0h");
    let d = format!("wpkh([73c5da0a/84/1/0]{real}/<0;1>/*)");
    let mut args = vec!["bundle", "--network", "signet", "--no-engraving-card"];
    args.extend(["--descriptor", &d]);
    let (code, _, err) = run(&args);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("m/84h/1h/0h"), "{err}");
}
