//! What a person gives to compare with must be compared as what it is: a zpub is
//! the xpub it encodes, a wordlist makes another seed from the same entropy, and
//! the origin of a key is its master fingerprint and its path.

use assert_cmd::Command;

const SEED: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
/// BIP-84 "Test vectors": Account 0, `xpub` of the seed above.
const BIP84_ZPUB: &str = "zpub6rFR7y4Q2AijBEqTUquhVz398htDFrtymD9xYYfG1m4wAcvPhXNfE3EfH1r1ADqtfSdVCToUG868RvUUkgDKf31mGDtKsAYz2oz2AGutZYs";
const X0: &str = "tpubDDuXvjq5jan2D61HJDa31HeizPJdArvkNnax3csWXAmrggizBTFT5opWe81xufQv33vJUbzYaCEtPA3qJQY9hvQrMFckTU7zKvB3wHAnLHe";
const X1: &str = "tpubDDuXvjq5jan2ETxCozkpMQJ356YTAWA9cwom3XpZ5eNYhPbTUCiDjVTbpPZSKkoHXVy8jSDKHQhbcpg9fKo3sq62vNxYheTNr99mh3rfrjH";

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .env("SEED", SEED)
        .env("OTHER", "x")
        .env("ENTROPY", "00000000000000000000000000000000")
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn expect_xpub_takes_the_zpub_that_bip84_publishes() {
    let common = [
        "restore",
        "--from",
        "phrase=@env:SEED",
        "--network",
        "mainnet",
    ];
    let given = ["--scheme", "bip84", "--expect-xpub", BIP84_ZPUB];
    let (code, _, err) = run(&[&common[..], &given].concat());
    assert_eq!(code, Some(0), "{err}");
    // Another account's key is still a mismatch, shown as it was typed.
    let (code, _, err) = run(&[&common[..], &given, &["--account", "1"]].concat());
    assert_eq!(code, Some(1), "{err}");
    assert!(err.contains(&format!("expected {BIP84_ZPUB}")), "{err}");
}

#[test]
fn restore_does_not_drop_the_language_of_an_entropy_backup() {
    let (code, out, err) = run(&[
        "restore",
        "--from",
        "entropy=@env:ENTROPY",
        "--language",
        "french",
        "--scheme",
        "bip84",
        "--network",
        "mainnet",
    ]);
    assert_eq!(code, Some(64), "{out}{err}");
    assert!(out.is_empty(), "{out}");
    assert!(
        err.contains("mnemonic convert --from entropy=- --to phrase --language french"),
        "{err}"
    );
}

/// The slot's fingerprint beside a seed is a check of that seed (and of the
/// passphrase): `bundle` and `verify-bundle` refuse one that is another seed's.
#[test]
fn a_fingerprint_beside_a_seed_must_be_that_seeds() {
    let build = |fingerprint: &str, extra: &[&str]| {
        let stated = format!("@0.fingerprint={fingerprint}");
        let mut args = vec![
            "bundle",
            "--network",
            "signet",
            "--descriptor",
            "wsh(and_v(v:pk(@0/<0;1>/*),older(10)))",
            "--slot",
            "@0.phrase=@env:SEED",
            "--slot",
            &stated,
            "--slot",
            "@0.path=m/48'/1'/0'/2'",
        ];
        args.extend(extra);
        run(&args)
    };
    let (code, good, err) = build("73c5da0a", &[]);
    assert_eq!(code, Some(0), "{err}");
    for (fingerprint, extra) in [
        ("deadbeef", vec![]),
        ("73c5da0a", vec!["--passphrase", "@env:OTHER"]),
    ] {
        let (code, out, err) = build(fingerprint, &extra);
        assert_eq!(code, Some(2), "{err}");
        assert!(out.is_empty(), "{out}");
        assert!(
            err.contains(&format!("@0.fingerprint specifies {fingerprint}")),
            "{err}"
        );
    }
    let mut args = vec![
        "verify-bundle",
        "--network",
        "signet",
        "--descriptor",
        "wsh(and_v(v:pk(@0/<0;1>/*),older(10)))",
        "--slot",
        "@0.phrase=@env:SEED",
        "--slot",
        "@0.fingerprint=deadbeef",
        "--slot",
        "@0.path=m/48'/1'/0'/2'",
    ];
    for card in good.lines() {
        match card.get(..3) {
            Some("md1") => args.extend(["--md1", card]),
            Some("mk1") => args.extend(["--mk1", card]),
            _ => {}
        }
    }
    let (code, out, err) = run(&args);
    assert_eq!(code, Some(2), "{out}{err}");
    assert!(err.contains("@0.fingerprint specifies deadbeef"), "{err}");
}

/// The spelling a refusal tells the reader to use is one the parser takes.
#[test]
fn the_language_a_refusal_names_is_accepted() {
    let bundle = |slot: &str, language: &str, ms1: &str| {
        Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["bundle", "--network", "signet", "--scheme", "bip84"])
            .args(["--slot", slot, "--language", language])
            .env("ENTROPY", "00000000000000000000000000000000")
            .env("MS1", ms1)
            .output()
            .unwrap()
    };
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    for language in ["simplifiedchinese", "traditionalchinese", "czech"] {
        let made = bundle("@0.entropy=@env:ENTROPY", language, "");
        let made = text(made.stdout);
        let ms1 = made.lines().find(|l| l.starts_with("ms1")).unwrap();
        let refused = bundle("@0.ms1=@env:MS1", "english", ms1);
        assert_eq!(refused.status.code(), Some(2));
        let err = text(refused.stderr);
        let told = err.split("use --language ").nth(1).unwrap();
        let told = told.split_whitespace().next().unwrap();
        let again = bundle("@0.ms1=@env:MS1", told, ms1);
        assert_eq!(again.status.code(), Some(0), "{told}");
        assert_eq!(text(again.stdout), made);
    }
}

/// The md1 strings of a 2-of-2 whose `@1` states `fingerprint`, with the mk1
/// strings of both keys.
fn cards(fingerprint: &str) -> (Vec<String>, Vec<String>) {
    let fp1 = format!("@1.fingerprint={fingerprint}");
    let (x0, x1) = (format!("@0.xpub={X0}"), format!("@1.xpub={X1}"));
    let mut args = vec!["bundle"];
    args.extend(slots(&x0, &x1, &fp1));
    let (code, out, err) = run(&args);
    assert_eq!(code, Some(0), "{err}");
    let strings = |hrp: &str| -> Vec<String> {
        out.lines()
            .filter(|l| l.starts_with(hrp))
            .map(String::from)
            .collect()
    };
    (strings("md1"), strings("mk1"))
}

fn slots<'a>(x0: &'a str, x1: &'a str, fp1: &'a str) -> Vec<&'a str> {
    vec![
        "--network",
        "signet",
        "--scheme",
        "wsh-sortedmulti",
        "--threshold",
        "2",
        "--slot",
        x0,
        "--slot",
        "@0.fingerprint=73c5da0a",
        "--slot",
        "@0.path=m/48'/1'/0'/2'",
        "--slot",
        x1,
        "--slot",
        fp1,
        "--slot",
        "@1.path=m/48'/1'/0'/2'",
    ]
}

#[test]
fn verify_bundle_compares_the_master_fingerprints_of_the_md1() {
    let (good_md1, mk1) = cards("b8688df1");
    let (bad_md1, _) = cards("deadbeef");
    let verify = |md1: &[String]| {
        let (x0, x1) = (format!("@0.xpub={X0}"), format!("@1.xpub={X1}"));
        let mut args = vec!["verify-bundle"];
        args.extend(slots(&x0, &x1, "@1.fingerprint=b8688df1"));
        for s in md1 {
            args.extend(["--md1", s]);
        }
        for s in &mk1 {
            args.extend(["--mk1", s]);
        }
        run(&args)
    };
    let (code, out, _) = verify(&good_md1);
    assert_eq!(code, Some(0), "{out}");
    let (code, out, _) = verify(&bad_md1);
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("md1_origin_match: fail") && out.contains("deadbeef"),
        "{out}"
    );
}

/// The strings of one kind of card in `bundle`'s text output.
fn strings(out: &str, hrp: &str) -> Vec<String> {
    let of_kind = |l: &&str| l.starts_with(hrp);
    out.lines().filter(of_kind).map(String::from).collect()
}

const SIGLESS: &str = "WARNING: sigless-branch: this wallet has a spend path that needs no \
                       signature — anyone who learns the descriptor can move the funds.";
const REPEATED: &str = "WARNING: repeated-keys: this wallet uses a key more than once.";
const MIXED: &str = "WARNING: mixed-timelock: this wallet has an unspendable path that mixes \
                     height and time timelocks.";

const NOBODY: &str = "WARNING: NOBODY can ever spend from this wallet: every path in it asks for \
                      something that can never be met. Coins paid to it are lost.";

/// The cards are made, and stderr says what is wrong with the wallet, on each of
/// the three ways to give `bundle` a descriptor. A descriptor with its keys written
/// out is refused where a key is written twice.
#[test]
fn bundle_warns_of_a_wallet_that_is_not_safe_to_use() {
    for (shape, warnings) in [
        ("wsh(or_d(pk(KEY),older(10)))", vec![SIGLESS]),
        ("sh(wsh(or_d(pk(KEY),older(10))))", vec![SIGLESS]),
        (
            "wsh(or_d(pk(KEY),and_v(v:pkh(KEY),older(10))))",
            vec![REPEATED],
        ),
        (
            "wsh(and_v(v:pk(KEY),and_v(v:after(1000),after(1700000000))))",
            vec![NOBODY],
        ),
        (
            "wsh(or_i(and_v(v:pk(KEY),and_v(v:after(1000),after(1700000000))),pkh(KEY)))",
            vec![REPEATED, MIXED],
        ),
        (
            "wsh(or_i(older(10),or_i(pk(KEY),pkh(KEY))))",
            vec![SIGLESS, REPEATED],
        ),
        ("wsh(and_v(v:pk(KEY),older(10)))", vec![]),
        ("tr(KEY,and_v(v:pk(KEY),older(10)))", vec![]),
    ] {
        let typed = shape.replace("KEY", "@0/<0;1>/*");
        let key = format!("[73c5da0a/48'/1'/0'/2']{X0}/<0;1>/*");
        let concrete = shape.replace("KEY", &key);
        let x0 = format!("@0.xpub={X0}");
        let with_slots = [
            "--descriptor",
            &typed,
            "--slot",
            &x0,
            "--slot",
            "@0.fingerprint=73c5da0a",
            "--slot",
            "@0.path=m/48'/1'/0'/2'",
        ];
        let dir = tempfile::tempdir().unwrap();
        let blob = dir.path().join("blob");
        std::fs::write(&blob, &concrete).unwrap();
        let blob = blob.display().to_string();
        let import = ["import-wallet", "--network", "signet", "--json"];
        let (code, envelope, err) =
            run(&[&import[..], &["--format", "descriptor", "--blob", &blob]].concat());
        let once = shape.matches("KEY").count() == 1;
        assert_eq!(code == Some(0), once, "{shape}: {err}");
        let file = dir.path().join("envelope");
        std::fs::write(&file, envelope).unwrap();
        let file = file.display().to_string();

        let given = [
            &with_slots[..],
            &["--descriptor", &concrete],
            &["--import-json", &file],
        ];
        let ways = if once { given.len() } else { 1 };
        for given in &given[..ways] {
            for json in [&[][..], &["--json"]] {
                let args = [&["bundle", "--network", "signet"], *given, json].concat();
                let (code, out, err) = run(&args);
                assert_eq!(code, Some(0), "{shape}: {err}");
                assert!(out.contains("md1"), "{shape}: {out}");
                let said: Vec<&str> = err.lines().filter(|l| l.starts_with("WARNING")).collect();
                assert_eq!(said, warnings, "{shape}, {given:?}");
            }
        }
    }
}

/// The command that the refusal of a descriptor without keys prints is one that
/// works as printed, in both of its forms.
#[test]
fn the_command_for_a_keyless_descriptor_runs_as_printed() {
    let descriptor = "wsh(older(10))";
    let (code, out, err) = run(&["bundle", "--network", "signet", "--descriptor", descriptor]);
    assert_eq!(code, Some(2), "{err}");
    assert!(out.is_empty(), "{out}");
    let quoted: Vec<&str> = err.split('`').skip(1).step_by(2).collect();
    let [command, other] = quoted[..] else {
        panic!("{err}")
    };
    for command in [
        command.to_string(),
        command.replace("--format descriptor", other),
    ] {
        let command = command.replace("'<descriptor>'", descriptor);
        let args: Vec<&str> = command.split_whitespace().collect();
        let (code, out, err) = run(&args);
        assert_eq!(code, Some(0), "{command}: {err}");
        assert!(out.contains(descriptor), "{command}: {out}");
    }
}

/// `--json` says of an ms1 card that does not match what the text form says, and
/// shows neither the card nor the one that was expected.
#[test]
fn a_failed_ms1_row_in_json_shows_no_card() {
    const OTHER: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
    let phrase = |i: usize, phrase: &str| format!("@{i}.phrase={phrase}");
    let one = ["--network", "signet", "--scheme", "bip84"];
    let two = [
        "--network",
        "signet",
        "--scheme",
        "wsh-sortedmulti",
        "--threshold",
        "2",
        "--multisig-path-family",
        "bip87",
    ];
    let legal = "legal winner thank year wave sausage worth useful legal winner thank yellow";
    for (wallet, seeds, row) in [
        (&one[..], vec![SEED], "ms1_entropy_match"),
        (&two[..], vec![SEED, legal], "ms1_entropy_match[1]"),
    ] {
        let bundle = |seeds: &[&str]| {
            let slots: Vec<String> = (0..).zip(seeds).map(|(i, s)| phrase(i, s)).collect();
            let mut args = [&["bundle", "--allow-argv-secret"], wallet].concat();
            slots.iter().for_each(|s| args.extend(["--slot", s]));
            let (code, out, err) = run(&args);
            assert_eq!(code, Some(0), "{err}");
            out
        };
        let right = bundle(&seeds);
        let mut wrong_seeds = seeds.clone();
        *wrong_seeds.last_mut().unwrap() = OTHER;
        let mut given = strings(&right, "ms1");
        let expected = given.pop().unwrap();
        given.push(strings(&bundle(&wrong_seeds), "ms1").pop().unwrap());

        let slots: Vec<String> = (0..).zip(&seeds).map(|(i, s)| phrase(i, s)).collect();
        let (mk1, md1) = (strings(&right, "mk1"), strings(&right, "md1"));
        let mut args = [&["verify-bundle", "--allow-argv-secret"], wallet].concat();
        slots.iter().for_each(|s| args.extend(["--slot", s]));
        given.iter().for_each(|s| args.extend(["--ms1", s]));
        mk1.iter().for_each(|s| args.extend(["--mk1", s]));
        md1.iter().for_each(|s| args.extend(["--md1", s]));
        let (code, text, _) = run(&args);
        assert_eq!(code, Some(1), "{text}");
        args.push("--json");
        let (code, json, err) = run(&args);
        assert_eq!(code, Some(1), "{err}");
        for card in [&expected, given.last().unwrap()] {
            for said in [&text, &json, &err] {
                assert!(!said.contains(card.as_str()), "{row}: a card is shown");
            }
        }
        let json: serde_json::Value = serde_json::from_str(&json).unwrap();
        let rows = json["checks"].as_array().unwrap();
        let failed = rows.iter().find(|c| c["name"] == row).unwrap();
        assert_eq!(failed["passed"], false);
        let mut fields: Vec<&str> = failed.as_object().unwrap().keys().map(|k| &**k).collect();
        fields.sort_unstable();
        assert_eq!(fields, ["detail", "name", "passed", "status"]);
        let detail = failed["detail"].as_str().unwrap();
        assert!(text.contains(&format!("{row}: fail {detail}")), "{text}");
    }
}

/// The md1 numbers its keys by first use; the row speaks of the key by the number
/// that its slot has on the command line.
#[test]
fn the_origin_row_names_a_key_by_its_typed_number() {
    let (x0, x1) = (format!("@0.xpub={X0}"), format!("@1.xpub={X1}"));
    let args = |verb: &'static str, fingerprint: &'static str, path: &'static str| {
        let mut args = vec![verb, "--network", "signet", "--descriptor"];
        args.push("wsh(or_d(pk(@1/<0;1>/*),and_v(v:pkh(@0/<0;1>/*),older(100))))");
        for slot in [&x0, "@0.fingerprint=73c5da0a", "@0.path=m/48'/1'/0'/2'"] {
            args.extend(["--slot", slot]);
        }
        for slot in [&x1, fingerprint, path] {
            args.extend(["--slot", slot]);
        }
        args.into_iter().map(String::from).collect::<Vec<_>>()
    };
    let good = ("@1.fingerprint=b8688df1", "@1.path=m/48'/1'/0'/2'");
    for (fingerprint, path, said) in [
        (
            good.0,
            "@1.path=m/48'/1'/7'/2'",
            "@1: expected \"48'/1'/0'/2'\", card declares \"48'/1'/7'/2'\"",
        ),
        (
            "@1.fingerprint=deadbeef",
            good.1,
            "@1: expected master fingerprint b8688df1, card declares deadbeef",
        ),
    ] {
        let call = |args: &[String]| run(&args.iter().map(String::as_str).collect::<Vec<_>>());
        let (code, made, err) = call(&args("bundle", fingerprint, path));
        assert_eq!(code, Some(0), "{err}");
        let mut verify = args("verify-bundle", good.0, good.1);
        for hrp in ["mk1", "md1"] {
            for s in strings(&made, hrp) {
                verify.extend([format!("--{hrp}"), s]);
            }
        }
        let (code, out, err) = call(&verify);
        assert_eq!(code, Some(1), "{out}{err}");
        let row = out
            .lines()
            .find(|l| l.starts_with("md1_origin_match: fail"));
        assert!(row.is_some_and(|r| r.contains(said)), "{said}\n{out}");
    }
}
