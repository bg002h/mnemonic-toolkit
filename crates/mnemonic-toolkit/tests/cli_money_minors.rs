//! Lines over money that were missing: two keys with one origin in an export, one
//! `XFP:` line for several keys, a fingerprint that is not the master key's, a
//! search that looked at receive addresses alone, and the wait of the first tier
//! of a decaying multisig. Keys of published test phrases, signet.

use assert_cmd::Command;

/// `abandon ... about` and `legal winner ... yellow` at m/48'/1'/0'/2'.
const A: &str = "tpubDFH9dgzveyD8zTbPUFuLrGmCydNvxehyNdUXKJAQN8x4aZ4j6UZqGfnqFrD4NqyaTVGKbvEW54tsvPTK2UoSbCC1PJY8iCNiwTL3RWZEheQ";
const B: &str = "tpubDEfobrrtptRTbKf4gysDhoabneABDTAcdj3Vbn4XwPsLE2pmqpizSPRG6zHsbAMuiSgWmWPsYCLHTKTPpyrGJ5rAoTpKoQNZcxodiPf2tSJ";
/// The first phrase at m/84'/1'/0'.
const SINGLE: &str = "tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M";
/// The first phrase's master key; its fingerprint is 73c5da0a.
const MASTER: &str = "tpubD6NzVbkrYhZ4XYa9MoLt4BiMZ4gkt2faZ4BcmKu2a9te4LDpQmvEz2L2yDERivHxFPnxXXhqDRkUNnQCpZggCyEZLBktV7VaSmwayqMJy1s";

fn run(args: &[&str], stdin: &str) -> (i32, String, String) {
    let out = Command::cargo_bin("mnemonic")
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
}

#[test]
fn an_export_says_that_two_keys_state_one_origin() {
    const ONE_ORIGIN: &str = "state one and the same origin [73c5da0a/48'/1'/0'/2']";
    let wallet = |fp_b: &str, b: &str, path_b: &str| {
        format!(
            "wsh(sortedmulti(2,[73c5da0a/48'/1'/0'/2']{A}/<0;1>/*,[{fp_b}/{path_b}]{b}/<0;1>/*))"
        )
    };
    let export = |descriptor: &str| {
        run(
            &[
                "export-wallet",
                "--network",
                "signet",
                "--format",
                "bitcoin-core",
                "--descriptor",
                descriptor,
            ],
            "",
        )
    };
    let (code, out, err) = export(&wallet("73c5da0a", B, "48'/1'/0'/2'"));
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("wsh(sortedmulti("), "{out}");
    assert_eq!(err.matches(ONE_ORIGIN).count(), 1, "{err}");

    // The slots are named, and what to type.
    let path = "48'/1'/0'/2'";
    let (a, b) = (format!("@0.xpub={A}"), format!("@1.xpub={B}"));
    let (pa, pb) = (format!("@0.path={path}"), format!("@1.path={path}"));
    let (code, _, err) = run(
        &[
            "export-wallet",
            "--network",
            "signet",
            "--format",
            "bitcoin-core",
            "--scheme",
            "wsh-sortedmulti",
            "--threshold",
            "2",
            "--slot",
            &a,
            "--slot",
            &pa,
            "--slot",
            "@0.fingerprint=73c5da0a",
            "--slot",
            &b,
            "--slot",
            &pb,
            "--slot",
            "@1.fingerprint=73c5da0a",
        ],
        "",
    );
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        err.matches("state one and the same origin").count(),
        1,
        "{err}"
    );
    assert!(err.contains("(@0)") && err.contains("(@1)"), "{err}");

    // Not said: another master, another account, and no fingerprint at all.
    for (fp, path) in [
        ("b8688df1", "48'/1'/0'/2'"),
        ("73c5da0a", "48'/1'/1'/2'"),
        ("00000000", "48'/1'/0'/2'"),
    ] {
        let (code, _, err) = export(&wallet(fp, B, path));
        assert_eq!(code, 0, "{err}");
        assert!(
            !err.contains("state one and the same origin"),
            "{fp} {path}: {err}"
        );
    }
    let nameless = wallet("00000000", B, "48'/1'/0'/2'").replace("73c5da0a", "00000000");
    let (_, _, err) = export(&nameless);
    assert!(!err.contains("state one and the same origin"), "{err}");
}

#[test]
fn one_xfp_line_for_several_keys_is_said() {
    const ALL: &str = "gives 11223344 to 2 keys";
    let file = |lines: String| format!("Name: x\nPolicy: 2 of 2\nFormat: P2WSH\n{lines}");
    let import = |text: &str| {
        run(
            &[
                "import-wallet",
                "--network",
                "signet",
                "--format",
                "coldcard-multisig",
                "--blob",
                "-",
            ],
            text,
        )
    };
    let (d0, d1) = ("Derivation: m/48'/1'/0'/2'", "Derivation: m/48'/1'/1'/2'");
    let (code, _, err) = import(&file(format!("XFP: 11223344\n{d0}\n{A}\n{d1}\n{B}\n")));
    assert_eq!(code, 0, "{err}");
    assert_eq!(err.matches(ALL).count(), 1, "{err}");
    for quiet in [
        format!("XFP: 11223344\n{d0}\n{A}\n{d1}\n55667788: {B}\n"),
        format!("{d0}\n11223344: {A}\n{d1}\n55667788: {B}\n"),
    ] {
        let (code, _, err) = import(&file(quiet));
        assert_eq!(code, 0, "{err}");
        assert!(!err.contains("gives 11223344 to"), "{err}");
    }
}

#[test]
fn a_fingerprint_that_is_not_the_master_keys_is_refused() {
    let xpub = format!("@0.xpub={SINGLE}");
    let master = format!("@0.master_xpub={MASTER}");
    for verb in [
        &["bundle"][..],
        &["export-wallet", "--format", "coldcard"],
        &["export-wallet", "--format", "bitcoin-core"],
    ] {
        let with = |master: &str, fingerprint: &[&str]| {
            let mut args = verb.to_vec();
            args.extend(["--network", "signet", "--scheme", "bip84", "--slot", &xpub]);
            args.extend(["--slot", master]);
            args.extend(fingerprint);
            run(&args, "")
        };
        let (code, out, err) = with(&master, &["--slot", "@0.fingerprint=deadbeef"]);
        assert_eq!((code, out.as_str()), (2, ""), "{verb:?}: {err}");
        assert!(
            err.contains("deadbeef") && err.contains("73c5da0a"),
            "{verb:?}: {err}"
        );
        // The master key gives the number that was not typed.
        for typed in [&[][..], &["--slot", "@0.fingerprint=73c5da0a"]] {
            let (code, out, err) = with(&master, typed);
            assert_eq!(code, 0, "{verb:?}: {err}");
            assert!(
                !format!("{out}{err}").contains("00000000"),
                "{verb:?}: {out}{err}"
            );
        }
        // An account key is no master key.
        let (code, out, err) = with(&format!("@0.master_xpub={SINGLE}"), &[]);
        assert_eq!((code, out.as_str()), (2, ""), "{verb:?}: {err}");
        assert!(err.contains("is not a master key"), "{verb:?}: {err}");
    }
    // In a descriptor: `[fingerprint]` before the master key itself.
    for (fingerprint, exit) in [("deadbeef", 2), ("73c5da0a", 0)] {
        let descriptor = format!("wpkh([{fingerprint}]{MASTER}/<0;1>/*)");
        let (code, _, err) = run(
            &[
                "export-wallet",
                "--network",
                "signet",
                "--format",
                "bitcoin-core",
                "--descriptor",
                &descriptor,
            ],
            "",
        );
        assert_eq!(code, exit, "{fingerprint}: {err}");
    }
}

#[test]
fn a_search_of_receive_addresses_alone_says_so() {
    let (a, b) = (format!("@0.xpub={A}"), format!("@1.xpub={B}"));
    let (code, cards, err) = run(
        &[
            "bundle",
            "--network",
            "signet",
            "--scheme",
            "wsh-sortedmulti",
            "--threshold",
            "2",
            "--md1-form",
            "template",
            "--slot",
            &a,
            "--slot",
            "@0.path=48'/1'/0'/2'",
            "--slot",
            "@0.fingerprint=73c5da0a",
            "--slot",
            &b,
            "--slot",
            "@1.path=48'/1'/0'/2'",
            "--slot",
            "@1.fingerprint=b8688df1",
        ],
        "",
    );
    assert_eq!(code, 0, "{err}");
    let descriptor = format!(
        "wsh(sortedmulti(2,[73c5da0a/48'/1'/0'/2']{A}/<0;1>/*,[b8688df1/48'/1'/0'/2']{B}/<0;1>/*))"
    );
    let (code, list, err) = run(
        &[
            "export-wallet",
            "--network",
            "signet",
            "--format",
            "bitcoin-core-addresses",
            "--count",
            "1",
            "--descriptor",
            &descriptor,
        ],
        "",
    );
    assert_eq!(code, 0, "{err}");
    let list: serde_json::Value = serde_json::from_str(&list).unwrap();
    let change = list[1]["desc"].as_str().unwrap();
    let change = change[5..].split(')').next().unwrap();
    let md1: Vec<&str> = cards
        .lines()
        .map(|l| l.trim_start_matches("md1:").trim())
        .filter(|l| l.starts_with("md1"))
        .collect();
    assert!(!md1.is_empty(), "{cards}");
    let restore = |more: &[&str]| {
        let mut args = vec!["restore", "--network", "signet", "--search-address", change];
        for card in &md1 {
            args.extend(["--md1", card]);
        }
        args.extend(["--from", "phrase=-", "--cosigner", B]);
        args.extend(more);
        run(&args, &format!("{}about", "abandon ".repeat(11)))
    };
    let (code, _, err) = restore(&["--search-chain", "both"]);
    assert_eq!(code, 0, "{err}");
    let (code, _, err) = restore(&["--search-chain", "change"]);
    assert_eq!(code, 0, "{err}");
    let (code, _, err) = restore(&[]);
    assert_ne!(code, 0, "{err}");
    assert!(err.contains("--search-chain both"), "{err}");
}

#[test]
fn the_wait_of_the_first_tier_is_said() {
    let (code, help, _) = run(&["build-descriptor", "--help"], "");
    assert_eq!(code, 0);
    let help = help.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        help.contains(
            "the first quorum waits too: it can spend a coin only this many blocks after the coin \
             came in"
        ),
        "{help}"
    );
    let (code, schemes, err) = run(&["build-descriptor", "--spec-schema"], "");
    assert_eq!(code, 0, "{err}");
    assert!(
        schemes.contains("it can spend a coin only --older blocks after the coin came in"),
        "{schemes}"
    );
}

/// One way to spend: the keys that sign and the waits.
#[derive(Clone, Default)]
struct Path {
    keys: Vec<String>,
    older: bool,
    after: bool,
}

/// Every smallest way to spend a lifted policy.
fn paths(policy: &miniscript::policy::Semantic<miniscript::DescriptorPublicKey>) -> Vec<Path> {
    use miniscript::policy::Semantic;
    match policy {
        Semantic::Key(key) => vec![Path {
            keys: vec![key.to_string()],
            ..Path::default()
        }],
        Semantic::Older(_) => vec![Path {
            older: true,
            ..Path::default()
        }],
        Semantic::After(_) => vec![Path {
            after: true,
            ..Path::default()
        }],
        Semantic::Thresh(thresh) => {
            // `ways[n]`: the ways to meet n of the parts seen so far.
            let mut ways = vec![vec![Path::default()]];
            for part in thresh.iter() {
                let part = paths(part);
                ways.push(Vec::new());
                for n in (0..ways.len() - 1).rev() {
                    let mut more = Vec::new();
                    for have in &ways[n] {
                        for add in &part {
                            let mut both = have.clone();
                            both.keys.extend(add.keys.clone());
                            both.older |= add.older;
                            both.after |= add.after;
                            more.push(both);
                        }
                    }
                    ways[n + 1].extend(more);
                }
            }
            ways.swap_remove(thresh.k())
        }
        other => panic!("not in this wallet: {other}"),
    }
}

/// The last path of `decaying-multisig` has no `older()`: from `--after` on the
/// final key alone spends a coin that came in a moment ago. The help and the
/// summary of the scheme say so.
#[test]
fn from_after_on_the_final_key_alone_does_not_wait() {
    use miniscript::policy::Liftable;
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/descriptor_builder/decaying-multisig.json"
    ))
    .unwrap();
    let first = &fixture["root"]["andor"];
    let second = &first[2]["andor"];
    let final_key = second[2]["and_v"][0]["wrap"]["sub"]["pk"].as_str().unwrap();
    let mut args = vec![
        "build-descriptor",
        "--scheme",
        "decaying-multisig",
        "--threshold",
        "2",
        "--recovery-threshold",
        "2",
        "--older",
        "1000",
        "--recovery-older",
        "2000",
        "--after",
        "4000000",
        "--final-key",
        final_key,
    ];
    for (flag, keys) in [
        ("--key", &first[0]["multi"]["keys"]),
        ("--recovery-key", &second[0]["multi"]["keys"]),
    ] {
        for key in keys.as_array().unwrap() {
            args.extend([flag, key.as_str().unwrap()]);
        }
    }
    let (code, out, err) = run(&args, "");
    assert_eq!(code, 0, "{err}");
    let descriptor = out
        .split_whitespace()
        .find(|w| w.starts_with("wsh("))
        .unwrap_or_else(|| panic!("no descriptor: {out}"));
    let descriptor: miniscript::Descriptor<miniscript::DescriptorPublicKey> =
        descriptor.parse().unwrap();
    let ways = paths(&descriptor.lift().unwrap());
    // Two of two, two of two, the final key.
    assert_eq!(ways.len(), 3);
    for way in ways {
        if way.keys.len() == 1 {
            assert!(way.keys[0].starts_with("[55555555/"), "{}", way.keys[0]);
            assert!(way.after && !way.older);
        } else {
            assert!(way.older && !way.after);
        }
    }

    const SAID: &str = "From --after on, the final key alone can spend every coin at once, \
                        without waiting";
    for args in [["--help"], ["--spec-schema"]] {
        let (code, out, err) = run(&["build-descriptor", args[0]], "");
        assert_eq!(code, 0, "{err}");
        let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(out.contains(SAID), "{out}");
    }
}

#[test]
fn an_export_says_which_path_it_chose_for_a_key() {
    const WORD: &str =
        "warning: --multisig-path-family was not given, so m/87'/1'/0' (BIP-87) is written as the path of ";
    // An account key of a single-key wallet has the depth of a BIP-87 key.
    let a = format!("@0.xpub={SINGLE}");
    let b = "@1.xpub=tpubDDA3frU31t8hSUKpX7UmhvJuDGG1r7UNzx85fQ49Xa15ax6Yby2sLQYCwCDWgdXQeb4iK8EZGKwRHDdKZTgvpHNi5WeUQn5ZBpEFSnM8FkE";
    let export = |more: &[&str]| {
        let mut args = vec![
            "export-wallet",
            "--network",
            "signet",
            "--format",
            "descriptor",
            "--scheme",
            "wsh-sortedmulti",
            "--threshold",
            "2",
            "--slot",
            &a,
            "--slot",
            "@0.fingerprint=73c5da0a",
            "--slot",
            b,
            "--slot",
            "@1.fingerprint=b8688df1",
        ];
        args.extend(more);
        run(&args, "")
    };
    let (code, out, err) = export(&[]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("[73c5da0a/87'/1'/0']"), "{out}");
    assert!(err.contains(&format!("{WORD}@0,@1. ")), "{err}");

    // One path is typed: the other key alone is named.
    let (code, out, err) = export(&["--slot", "@0.path=84'/1'/0'"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("[73c5da0a/84'/1'/0']"), "{out}");
    assert!(err.contains(&format!("{WORD}@1. ")), "{err}");

    // Nothing was chosen: no word.
    for more in [
        &["--multisig-path-family", "bip87"][..],
        &["--slot", "@0.path=84'/1'/0'", "--slot", "@1.path=84'/1'/0'"][..],
    ] {
        let (code, _, err) = export(more);
        assert_eq!(code, 0, "{err}");
        assert!(
            !err.contains("--multisig-path-family was not given"),
            "{err}"
        );
    }
}

#[test]
fn a_control_character_in_a_key_is_escaped() {
    let file = include_str!("fixtures/wallet_import/sparrow-multisig-2of3-p2wsh-sortedmulti.json");
    let mut wallet: serde_json::Value = serde_json::from_str(file).unwrap();
    wallet["keystores"][0]["extendedPublicKey"] = "\u{1b}]0;x".into();
    let (code, _, err) = run(
        &["import-wallet", "--format", "sparrow", "--blob", "-"],
        &wallet.to_string(),
    );
    assert_eq!(code, 2, "{err}");
    assert!(
        err.contains(r"\u{1b}") && !err.contains('\u{1b}'),
        "{err:?}"
    );
}
