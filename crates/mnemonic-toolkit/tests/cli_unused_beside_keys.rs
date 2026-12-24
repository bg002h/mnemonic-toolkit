//! A descriptor or an envelope that holds its own keys leaves no place for a
//! `--slot`, an `--account` or a `--threshold`. They were passed over without a
//! word, and `verify-bundle` said `result: ok` beside the seed of another wallet
//! (`tk-verify-bundle-ok-with-foreign-seed`, `tk-bundle-ignores-account-and-slot`).
//! Published test words, on signet.

use assert_cmd::Command;

const SEED: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const OTHER_SEED: &str =
    "legal winner thank year wave sausage worth useful legal winner thank yellow";
/// The key of `SEED` at m/84'/1'/0'.
const ACCOUNT: &str = "tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M";

fn descriptor() -> String {
    format!("wpkh([73c5da0a/84'/1'/0']{ACCOUNT}/<0;1>/*)")
}

/// Exit code, stdout, stderr.
fn run(args: &[&str]) -> (i32, String, String) {
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .env("SEED", SEED)
        .env("OTHER", OTHER_SEED)
        .env("PP", "TREZOR")
        .output()
        .unwrap();
    (
        o.status.code().unwrap(),
        String::from_utf8(o.stdout).unwrap(),
        String::from_utf8(o.stderr).unwrap(),
    )
}

/// Refused with `code`, nothing on stdout, and every text of `wants`.
fn refused(args: &[&str], code: i32, wants: &[&str]) {
    let (got, out, err) = run(args);
    assert_eq!((got, out.as_str()), (code, ""), "{args:?}: {err}");
    for want in wants {
        assert!(err.contains(want), "{args:?}: no {want:?} in {err}");
    }
    assert!(!err.contains("winner"), "echoed: {err}");
}

fn md1_mk1(json: &str) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(json).unwrap();
    let mut args = Vec::new();
    for (flag, cards) in [("--md1", &v["md1"]), ("--mk1", &v["mk1"])] {
        for card in cards.as_array().unwrap() {
            args.push(flag.to_string());
            args.push(card.as_str().unwrap().to_string());
        }
    }
    args
}

/// The descriptor typed and in a file.
fn sources(dir: &tempfile::TempDir) -> [[String; 2]; 2] {
    let file = dir.path().join("wallet.desc");
    std::fs::write(&file, format!("{}\n", descriptor())).unwrap();
    [
        ["--descriptor".into(), descriptor()],
        [
            "--descriptor-file".into(),
            file.to_str().unwrap().to_string(),
        ],
    ]
}

const SLOT_TEXT: &str = "the descriptor holds its own keys";

#[test]
fn verify_bundle_refuses_a_seed_beside_a_descriptor_with_keys() {
    let dir = tempfile::tempdir().unwrap();
    let d = descriptor();
    let bundle = ["bundle", "--network", "signet", "--json", "--descriptor"];
    let (code, json, err) = run(&[&bundle[..], &[&d]].concat());
    assert_eq!(code, 0, "{err}");
    let cards = md1_mk1(&json);
    for source in sources(&dir) {
        let mut args = vec!["verify-bundle", "--network", "signet"];
        args.extend(source.iter().map(String::as_str));
        args.extend(cards.iter().map(String::as_str));
        let (code, out, err) = run(&args);
        assert_eq!(code, 0, "{err}");
        assert!(out.contains("result: ok"), "{out}");
        // The wallet's own seed is not used either, so it is refused too.
        for slot in ["@0.phrase=@env:OTHER", "@0.phrase=@env:SEED"] {
            refused(
                &[&args[..], &["--slot", slot]].concat(),
                2,
                &[SLOT_TEXT, "--slot @0.phrase= was not used", "Remove"],
            );
        }
    }
}

#[test]
fn bundle_refuses_a_slot_and_an_account_beside_a_descriptor_with_keys() {
    let dir = tempfile::tempdir().unwrap();
    let xpub = format!("@0.xpub={ACCOUNT}");
    for source in sources(&dir) {
        let mut args = vec!["bundle", "--network", "signet"];
        args.extend(source.iter().map(String::as_str));
        for (slot, name) in [
            ("@0.phrase=@env:OTHER", "--slot @0.phrase="),
            (xpub.as_str(), "--slot @0.xpub="),
        ] {
            refused(
                &[&args[..], &["--slot", slot]].concat(),
                2,
                &[SLOT_TEXT, name, "Remove"],
            );
        }
        refused(
            &[&args[..], &["--account", "5"]].concat(),
            2,
            &["--account", SLOT_TEXT],
        );
        for extra in [&[][..], &["--account", "0"][..]] {
            let (code, _, err) = run(&[&args[..], extra].concat());
            assert_eq!(code, 0, "{err}");
        }
    }
}

#[test]
fn export_wallet_refuses_a_slot_and_an_account_beside_a_descriptor() {
    let d = descriptor();
    let args = [
        "export-wallet",
        "--network",
        "signet",
        "--format",
        "descriptor",
        "--descriptor",
        &d,
    ];
    let xpub = format!("@0.xpub={ACCOUNT}");
    refused(
        &[&args[..], &["--slot", &xpub]].concat(),
        2,
        &[SLOT_TEXT, "--slot @0.xpub= was not used", "Remove"],
    );
    refused(
        &[&args[..], &["--account", "5"]].concat(),
        2,
        &["--account", SLOT_TEXT],
    );
    let (code, _, err) = run(&[&args[..], &["--account", "0"]].concat());
    assert_eq!(code, 0, "{err}");
}

#[test]
fn bundle_import_json_refuses_an_account_and_a_threshold() {
    let dir = tempfile::tempdir().unwrap();
    let wallet = dir.path().join("wallet.txt");
    std::fs::write(&wallet, format!("{}\n", descriptor())).unwrap();
    let (code, json, err) = run(&[
        "import-wallet",
        "--network",
        "signet",
        "--format",
        "descriptor",
        "--blob",
        wallet.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(code, 0, "{err}");
    let envelope = dir.path().join("wallet.json");
    std::fs::write(&envelope, json).unwrap();
    let args = [
        "bundle",
        "--network",
        "signet",
        "--import-json",
        envelope.to_str().unwrap(),
    ];
    refused(
        &[&args[..], &["--account", "5"]].concat(),
        2,
        &["--account", "--import-json"],
    );
    refused(
        &[&args[..], &["--threshold", "1"]].concat(),
        64,
        &["--threshold", "--import-json"],
    );
    // A seed slot has a place here: the envelope's key is checked against it.
    for extra in [
        &[][..],
        &["--account", "0"][..],
        &["--slot", "@0.phrase=@env:SEED"][..],
    ] {
        let (code, _, err) = run(&[&args[..], extra].concat());
        assert_eq!(code, 0, "{extra:?}: {err}");
    }
    let (code, _, err) = run(&[&args[..], &["--slot", "@0.phrase=@env:OTHER"]].concat());
    assert_ne!(code, 0, "{err}");
}

/// The engraving card says "Passphrase: USED" only where a seed took part.
#[test]
fn a_watch_only_bundle_does_not_say_passphrase_used() {
    const USED: &str = "Passphrase: USED";
    let d = descriptor();
    let watch = ["bundle", "--network", "signet", "--descriptor", &d];
    let seed = [
        "bundle",
        "--network",
        "signet",
        "--scheme",
        "bip84",
        "--slot",
        "@0.phrase=@env:SEED",
    ];
    for (args, used) in [(&watch[..], false), (&seed[..], true)] {
        let (code, out, err) = run(&[args, &["--passphrase", "@env:PP"]].concat());
        assert_eq!(code, 0, "{err}");
        assert_eq!(format!("{out}{err}").contains(USED), used, "{out}{err}");
    }
}
