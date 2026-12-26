//! What `bundle` says before steel is cut: no fingerprint, a card that `restore`
//! does not read, and no cards of a script that Bitcoin Core does not read. Keys of
//! published test phrases, signet.

use assert_cmd::Command;

/// `abandon ... about` and `legal winner ... yellow` at m/48'/1'/0'/2'.
const A: &str = "tpubDFH9dgzveyD8zTbPUFuLrGmCydNvxehyNdUXKJAQN8x4aZ4j6UZqGfnqFrD4NqyaTVGKbvEW54tsvPTK2UoSbCC1PJY8iCNiwTL3RWZEheQ";
const B: &str = "tpubDEfobrrtptRTbKf4gysDhoabneABDTAcdj3Vbn4XwPsLE2pmqpizSPRG6zHsbAMuiSgWmWPsYCLHTKTPpyrGJ5rAoTpKoQNZcxodiPf2tSJ";
/// The first phrase at m/84'/1'/0'.
const SINGLE: &str = "tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M";

const NO_FINGERPRINT: &str = "state master fingerprint 00000000";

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

fn phrase() -> String {
    format!("{}about", "abandon ".repeat(11))
}

fn md1(cards: &str) -> Vec<String> {
    let lines = cards.lines().filter(|l| l.starts_with("md1"));
    lines.map(str::to_string).collect()
}

#[test]
fn cards_without_a_fingerprint_say_so() {
    let bundle = |args: &[&str], stdin: &str| {
        let (code, out, err) = run(&[&["bundle", "--network", "signet"], args].concat(), stdin);
        assert_eq!(code, 0, "{args:?}: {err}");
        (out, err)
    };
    let single = format!("@0.xpub={SINGLE}");
    let (a, b) = (format!("@0.xpub={A}"), format!("@1.xpub={B}"));
    let one = ["--scheme", "bip84", "--slot", &single];
    let two = [
        "--scheme",
        "wsh-sortedmulti",
        "--threshold",
        "2",
        "--slot",
        &a,
        "--slot",
        "@0.path=48'/1'/0'/2'",
        "--slot",
        &b,
        "--slot",
        "@1.path=48'/1'/0'/2'",
    ];

    let (_, err) = bundle(&one, "");
    assert_eq!(err.matches(NO_FINGERPRINT).count(), 1, "{err}");
    assert!(
        err.contains("key @0") && err.contains("--slot @0.fingerprint="),
        "{err}"
    );
    let (out, err) = bundle(&[&one[..], &["--json"]].concat(), "");
    assert!(err.contains(NO_FINGERPRINT), "{err}");
    serde_json::from_str::<serde_json::Value>(&out).unwrap();

    // Both keys, and then only the one that has none.
    let (_, err) = bundle(&two, "");
    assert_eq!(err.matches(NO_FINGERPRINT).count(), 1, "{err}");
    assert!(err.contains("keys @0, @1"), "{err}");
    let (_, err) = bundle(
        &[&two[..], &["--slot", "@0.fingerprint=73c5da0a"]].concat(),
        "",
    );
    assert!(
        err.contains("key @1") && err.contains("--slot @1.fingerprint="),
        "{err}"
    );

    // A descriptor and a file have their own place for it.
    let descriptor = format!("wpkh([00000000/84'/1'/0']{SINGLE}/<0;1>/*)");
    let (_, err) = bundle(&["--descriptor", &descriptor], "");
    assert!(
        err.contains(NO_FINGERPRINT) && err.contains("in the descriptor"),
        "{err}"
    );
    assert!(!err.contains("--slot"), "{err}");
    let (code, file, err) = run(
        &[
            "import-wallet",
            "--network",
            "signet",
            "--format",
            "descriptor",
            "--blob",
            "-",
            "--json",
        ],
        &descriptor,
    );
    assert_eq!(code, 0, "{err}");
    let (_, err) = bundle(&["--import-json", "-"], &file);
    assert!(
        err.contains(NO_FINGERPRINT) && err.contains("in the wallet file"),
        "{err}"
    );

    // Not said: a stated one, a seed's, and a run that leaves it out on purpose.
    for quiet in [
        &[&one[..], &["--slot", "@0.fingerprint=73c5da0a"]].concat(),
        &[&one[..], &["--privacy-preserving"]].concat(),
        &vec!["--scheme", "bip84", "--slot", "@0.phrase=-"],
    ] {
        let (_, err) = bundle(quiet, &phrase());
        assert!(!err.contains(NO_FINGERPRINT), "{quiet:?}: {err}");
    }
}

#[test]
fn a_taproot_card_of_one_key_names_the_program_that_reads_it() {
    const NOTE: &str = "`mnemonic restore --md1` does not read this md1 card";
    let bundle = |args: &[&str]| {
        let head = ["bundle", "--network", "signet"];
        let (code, out, err) = run(&[&head[..], args].concat(), &phrase());
        assert_eq!(code, 0, "{args:?}: {err}");
        (md1(&out), err)
    };
    let restores = |cards: &[String]| {
        let mut args = vec!["restore", "--network", "signet", "--from", "phrase=-"];
        for card in cards {
            args.extend(["--md1", card]);
        }
        run(&args, &phrase()).0 == 0
    };
    // The note stands beside exactly the cards that `restore` refuses.
    for (args, said) in [
        (vec!["--scheme", "bip86"], true),
        (vec!["--scheme", "bip86", "--md1-form", "template"], false),
        (
            vec!["--descriptor", "tr([73c5da0a/86'/1'/0']@0/<0;1>/*)"],
            true,
        ),
        (vec!["--scheme", "bip84"], false),
        (vec!["--scheme", "bip44"], false),
    ] {
        let (cards, err) = bundle(&[&args[..], &["--slot", "@0.phrase=-"]].concat());
        assert_eq!(err.contains(NOTE), said, "{args:?}: {err}");
        assert_eq!(restores(&cards), !said, "{args:?}");
        if said {
            let command = format!("md address --network signet {}", cards.join(" "));
            assert!(err.contains(&command), "{args:?}: {err}");
        }
    }
}

/// Bitcoin Core reads a miniscript only inside `wsh()` and `tr()`
/// (doc/descriptors.md); in `sh()` it reads `pk`, `pkh`, `multi` and `sortedmulti`.
#[test]
fn no_new_plate_and_no_wallet_file_of_a_miniscript_in_sh() {
    const WHY: &str = "Bitcoin Core does not read";
    let (a, b) = (
        format!("[73c5da0a/48'/1'/0'/2']{A}/<0;1>/*"),
        format!("[b8688df1/48'/1'/0'/2']{B}/<0;1>/*"),
    );
    let export = |descriptor: &str, format: &str| {
        let args = ["export-wallet", "--network", "signet", "--format", format];
        run(&[&args[..], &["--descriptor", descriptor]].concat(), "")
    };
    let import = |descriptor: &str| {
        let args = [
            "import-wallet",
            "--network",
            "signet",
            "--format",
            "descriptor",
        ];
        let (code, out, err) = run(
            &[&args[..], &["--blob", "-", "--json"]].concat(),
            descriptor,
        );
        assert_eq!(code, 0, "{err}");
        (out, err)
    };
    for body in [
        format!("and_v(v:pk({a}),older(144))"),
        format!("or_d(pk({a}),and_v(v:pkh({b}),older(144)))"),
        format!("thresh(2,pk({a}),s:pk({b}))"),
    ] {
        let descriptor = format!("sh({body})");
        let (code, out, err) = run(
            &["bundle", "--network", "signet", "--descriptor", &descriptor],
            "",
        );
        assert_eq!((code, out.as_str()), (2, ""), "{descriptor}: {err}");
        assert!(
            err.contains(WHY) && err.contains("--format descriptor"),
            "{err}"
        );
        for format in [
            "bitcoin-core",
            "bitcoin-core-addresses",
            "bsms",
            "bip388",
            "green",
        ] {
            let (code, out, err) = export(&descriptor, format);
            assert_eq!(
                (code, out.as_str()),
                (2, ""),
                "{format} {descriptor}: {err}"
            );
            assert!(err.contains(WHY), "{format}: {err}");
        }
        let (code, out, err) = export(&descriptor, "descriptor");
        assert_eq!(code, 0, "{err}");
        assert!(out.starts_with("sh("), "{out}");

        // A file is read, and its road to plates and files is closed too.
        let (file, err) = import(&descriptor);
        assert!(err.contains(WHY), "{err}");
        let (code, out, err) = run(
            &["bundle", "--network", "signet", "--import-json", "-"],
            &file,
        );
        assert_eq!((code, out.as_str()), (2, ""), "{err}");
        for (format, exit) in [("bitcoin-core", 2), ("descriptor", 0)] {
            let args = [
                "export-wallet",
                "--network",
                "signet",
                "--from-import-json",
                "-",
            ];
            let (code, _, err) = run(&[&args[..], &["--format", format]].concat(), &file);
            assert_eq!(code, exit, "{format}: {err}");
        }

        // A plate that exists is read for ever: the envelope holds its md1.
        let file: serde_json::Value = serde_json::from_str(&file).unwrap();
        let cards = file[0]["bundle"]["md1"].as_array().unwrap();
        let mut args = vec!["restore", "--network", "signet"];
        for card in cards {
            args.extend(["--md1", card.as_str().unwrap()]);
        }
        let (code, out, err) = run(&args, "");
        assert_eq!(code, 0, "{err}");
        assert!(out.contains("sh("), "{out}");
        let (code, out, err) = run(&[&args[..], &["--format", "bitcoin-core"]].concat(), "");
        assert_eq!((code, out.as_str()), (2, ""), "{err}");
        assert!(err.contains(WHY), "{err}");
        let (code, _, err) = run(&[&args[..], &["--format", "descriptor"]].concat(), "");
        assert_eq!(code, 0, "{err}");
    }
    // What Core reads stays.
    for descriptor in [
        format!("sh(multi(2,{a},{b}))"),
        format!("sh(sortedmulti(2,{a},{b}))"),
        format!("sh(pk({a}))"),
        format!("sh(pkh({a}))"),
        format!("sh(wsh(and_v(v:pk({a}),older(144))))"),
    ] {
        let (code, out, err) = export(&descriptor, "bitcoin-core");
        assert_eq!(code, 0, "{descriptor}: {err}");
        assert!(!out.is_empty() && !err.contains(WHY), "{err}");
        let (code, _, err) = run(
            &["bundle", "--network", "signet", "--descriptor", &descriptor],
            "",
        );
        assert_eq!(code, 0, "{descriptor}: {err}");
        assert!(!import(&descriptor).1.contains(WHY));
    }
}

/// The way out that the refusal of `bundle` prints runs as printed, with its two words filled.
#[test]
fn the_printed_line_for_a_miniscript_in_sh_runs() {
    let descriptor = format!("sh(and_v(v:pk([73c5da0a/48'/1'/0'/2']{A}/<0;1>/*),older(12)))");
    let (code, out, err) = run(
        &["bundle", "--network", "signet", "--descriptor", &descriptor],
        "",
    );
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    let (_, line) = err
        .split_once("keep its descriptor: `mnemonic ")
        .expect("no command printed");
    let (line, _) = line.split_once('`').unwrap();
    let args: Vec<&str> = line
        .split_whitespace()
        .map(|word| match word.trim_matches('\'') {
            "DESCRIPTOR" => descriptor.as_str(),
            "NETWORK" => "signet",
            word => word,
        })
        .collect();
    let (code, out, err) = run(&args, "");
    assert_eq!(code, 0, "{line}: {err}");
    assert_eq!(out.trim().split('#').next(), Some(descriptor.as_str()));
}
