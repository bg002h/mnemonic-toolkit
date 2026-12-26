//! Seeds and files of other programs that must not be read as another wallet,
//! and advice that must run as printed. Published or made-up test seeds only.

use assert_cmd::Command;

const ZOO: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
const LEGAL: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
/// Twelve words of Electrum's pre-2.0 list whose hash also starts with `01`.
/// Electrum 4.9.0 opens it as an old seed, first address 15GTQ2A9nWmCDyDNrLw92qJN6xJWaLLRiA.
const OLD_LOOKS_STANDARD: &str =
    "torment crime further whole pop sheet rather game drove someone gas simple";

fn run(args: &[&str]) -> (String, String, i32) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(args)
        .output()
        .unwrap();
    (
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn seed_xor_combine_does_not_take_a_share_twice() {
    let (zoo, legal) = (format!("phrase={ZOO}"), format!("phrase={LEGAL}"));
    let (stdout, stderr, exit) = run(&[
        "seed-xor", "combine", "--shares", "2", "--share", &zoo, "--share", &zoo,
    ]);
    // The all-zero test phrase does split into two equal shares: warned, as Coldcard does.
    assert_eq!((stdout.trim_end(), exit), (ABANDON, 0), "{stderr}");
    assert!(
        stderr.contains("the shares cancel out to the all-zero phrase"),
        "{stderr}"
    );
    let (stdout, stderr, exit) = run(&[
        "seed-xor", "combine", "--shares", "3", "--share", &zoo, "--share", &legal, "--share",
        &legal,
    ]);
    assert_eq!((stdout.as_str(), exit), ("", 2), "{stderr}");
    assert!(
        stderr.contains("share number 2 and share number 3 are the same phrase"),
        "{stderr}"
    );
}

#[test]
fn slip39_split_of_a_phrase_says_other_wallets_restore_another_wallet() {
    let from = format!("phrase={ABANDON}");
    let split = [
        "slip39",
        "split",
        "--from",
        &from,
        "--group-threshold",
        "1",
        "--group",
        "2,2",
    ];
    let (shares, stderr, exit) = run(&split);
    assert_eq!(exit, 0, "{stderr}");
    assert!(
        stderr.contains("warning: a Trezor opens ANOTHER wallet with these shares"),
        "{stderr}"
    );
    let shares: Vec<&str> = shares.lines().collect();
    let combine = |to: &str| {
        run(&[
            "slip39", "combine", "--share", shares[0], "--share", shares[1], "--to", to,
        ])
    };
    let (phrase, stderr, exit) = combine("phrase");
    assert_eq!((phrase.trim_end(), exit), (ABANDON, 0), "{stderr}");
    assert!(
        stderr.contains("warning: this phrase is right only if")
            && stderr.contains("this phrase then opens ANOTHER wallet"),
        "{stderr}"
    );
    let (_, stderr, exit) = combine("entropy");
    assert_eq!(exit, 0);
    assert!(!stderr.contains("this phrase is right only if"), "{stderr}");
}

/// The command that the split names, run as it stands, gives the phrase back; a
/// share holds neither the language nor a sign that the passphrase is wrong.
#[test]
fn slip39_split_names_the_command_that_gives_this_phrase_back() {
    let french = "implorer visage sonnette voyage ve\u{301}loce pourpre volaille tribunal \
                  implorer visage sonnette voyelle";
    for (phrase, language, passphrase) in [
        (ABANDON, None, None),
        (french, Some("french"), None),
        (ABANDON, None, Some("TREZOR")),
        (french, Some("french"), Some("TREZOR")),
    ] {
        let from = format!("phrase={phrase}");
        let mut split = vec!["slip39", "split", "--from", &from];
        split.extend(["--group-threshold", "1", "--group", "2,2"]);
        split.extend(language.map(|l| ["--language", l]).iter().flatten());
        split.extend(passphrase.map(|p| ["--passphrase", p]).iter().flatten());
        let (shares, stderr, exit) = run(&split);
        assert_eq!(exit, 0, "{stderr}");
        let advice = stderr.split("Only `mnemonic slip39 combine` with `");
        let advice = advice.last().unwrap();
        let (flags, rest) = advice.split_once('`').unwrap();
        assert_eq!(
            rest.starts_with(" and the same `--passphrase` gives this phrase back"),
            passphrase.is_some(),
            "{stderr}"
        );
        let mut combine = vec!["slip39", "combine"];
        combine.extend(shares.lines().flat_map(|s| ["--share", s]));
        combine.extend(flags.split(' '));
        combine.extend(passphrase.map(|p| ["--passphrase", p]).iter().flatten());
        let (back, stderr, exit) = run(&combine);
        assert_eq!((back.trim_end(), exit), (phrase, 0), "{stderr}");
        let spoken = language.unwrap_or("english");
        assert!(
            stderr.contains(&format!("in this language ({spoken}) and with the same")),
            "{stderr}"
        );
    }
}

#[test]
fn an_electrum_seed_from_before_2_0_is_refused_by_name() {
    let from = format!("electrum-phrase={OLD_LOOKS_STANDARD}");
    for args in [
        &[
            "addresses",
            "--from",
            &from,
            "--address-type",
            "p2pkh",
            "--count",
            "1",
        ][..],
        &["convert", "--from", &from, "--to", "entropy"][..],
    ] {
        let (stdout, stderr, exit) = run(args);
        assert_eq!(stdout, "", "{stderr}");
        assert_ne!(exit, 0);
        assert!(
            stderr.contains("an Electrum seed from before version 2.0"),
            "{stderr}"
        );
    }
}

#[test]
fn an_entropy_whose_first_candidate_reads_as_an_old_seed_gives_the_next_one() {
    let (stdout, stderr, exit) = run(&[
        "convert",
        "--from",
        "entropy=8f1b5762cc75a8a56f236199f9e2aca3",
        "--to",
        "electrum-phrase",
        "--electrum-version",
        "segwit",
    ]);
    assert_eq!(exit, 0, "{stderr}");
    assert!(
        !stdout
            .contains("nerve melt woman book egg forward early interest flower frown misery angry"),
        "Electrum opens this one as a pre-2.0 seed: {stdout}"
    );
}

#[test]
fn the_slip132_info_line_names_a_value_the_flag_takes() {
    let phrase = format!("phrase={ABANDON}");
    let base = [
        "convert",
        "--from",
        &phrase,
        "--to",
        "xpub",
        "--network",
        "testnet",
    ];
    for (template, prefix, given) in [
        ("bip84", "zpub", "vpub"),
        ("bip49", "ypub", "upub"),
        ("bip84", "Zpub", "Vpub"),
        ("bip49", "Ypub", "Upub"),
    ] {
        let mut args = base.to_vec();
        args.extend(["--template", template, "--xpub-prefix", prefix]);
        let (stdout, stderr, exit) = run(&args);
        assert_eq!(exit, 0, "{stderr}");
        let key = stdout
            .split_whitespace()
            .find(|w| w.starts_with(given))
            .unwrap_or_else(|| panic!("no {given} in {stdout}"));
        let from = format!("xpub={key}");
        let (_, stderr, exit) = run(&[
            "convert",
            "--from",
            &from,
            "--to",
            "xpub",
            "--network",
            "testnet",
        ]);
        assert_eq!(exit, 0, "{stderr}");
        let named = stderr
            .split("Re-emit with --xpub-prefix ")
            .nth(1)
            .and_then(|rest| rest.split_whitespace().next())
            .unwrap_or_else(|| panic!("no advice in {stderr}"));
        // The advice, run as printed, gives the same key back.
        let (stdout, stderr, exit) = run(&[
            "convert",
            "--from",
            &from,
            "--to",
            "xpub",
            "--network",
            "testnet",
            "--xpub-prefix",
            named,
        ]);
        assert_eq!(exit, 0, "--xpub-prefix {named}: {stderr}");
        assert!(stdout.contains(key), "{stdout}");
    }
}

/// Such a seed is valid in both of Electrum's kinds: no address of either is
/// shown, and the refusal names both. One that only the old kind takes is named
/// as that.
#[test]
fn an_electrum_seed_that_is_valid_in_both_kinds_is_refused_with_both_names() {
    // Electrum's own test seed of the old kind.
    let only_old = "powerful random nobody notice nothing important anyway look away hidden \
                    message over";
    for (seed, both) in [(OLD_LOOKS_STANDARD, true), (only_old, false)] {
        let from = format!("electrum-phrase={seed}");
        let (stdout, stderr, exit) =
            run(&["addresses", "--from", &from, "--address-type", "p2pkh"]);
        assert_eq!((stdout.as_str(), exit), ("", 2), "{stderr}");
        assert!(stderr.contains("open it in Electrum"), "{stderr}");
        let named = stderr.contains("It is also valid as a standard seed");
        assert_eq!(named, both, "{stderr}");
    }
}

#[test]
fn a_seed_for_a_cosigner_that_the_wallet_does_not_have_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let blob = dir.path().join("wallet");
    std::fs::write(&blob, format!("wpkh([73c5da0a/84'/0'/0']{XPUB}/<0;1>/*)")).unwrap();
    let blob = blob.display().to_string();
    let import = |index: usize| {
        let slot = format!("@{index}.phrase={ABANDON}");
        run(&[
            "import-wallet",
            "--format",
            "descriptor",
            "--blob",
            &blob,
            "--slot",
            &slot,
        ])
    };
    let (_, stderr, exit) = import(0);
    assert_eq!(exit, 0, "{stderr}");
    for index in [1, 3] {
        let (stdout, stderr, exit) = import(index);
        assert_eq!((stdout.as_str(), exit), ("", 2), "{stderr}");
        assert!(
            stderr.contains(&format!("a seed is given for cosigner {index}")),
            "{stderr}"
        );
    }
}

/// BIP-84 "Test vectors": the account key of `ABANDON`, in both spellings, and
/// its first receive address.
const XPUB: &str = "xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V";
const ZPUB: &str = "zpub6rFR7y4Q2AijBEqTUquhVz398htDFrtymD9xYYfG1m4wAcvPhXNfE3EfH1r1ADqtfSdVCToUG868RvUUkgDKf31mGDtKsAYz2oz2AGutZYs";
const BIP84_FIRST: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";

#[test]
fn a_zpub_gives_the_addresses_of_its_own_script_and_no_other() {
    let from = format!("xpub={ZPUB}");
    let addresses = |kind: &str| {
        let count = ["--address-type", kind, "--count", "1"];
        run(&[&["addresses", "--from", &from][..], &count].concat())
    };
    let convert = |kind: &str| {
        let how = ["--to", "address", "--path", "m/0/0", "--script-type", kind];
        run(&[&["convert", "--from", &from][..], &how].concat())
    };
    for (stdout, stderr, exit) in [addresses("p2wpkh"), convert("p2wpkh")] {
        assert_eq!(exit, 0, "{stderr}");
        assert!(stdout.contains(BIP84_FIRST), "{stdout}");
    }
    for kind in ["p2pkh", "p2sh-p2wpkh", "p2tr"] {
        for (stdout, stderr, exit) in [addresses(kind), convert(kind)] {
            assert_eq!((stdout.as_str(), exit), ("", 2), "{kind}: {stderr}");
            assert!(stderr.contains("the key is a zpub"), "{kind}: {stderr}");
        }
    }
}

/// Bitcoin Core refuses `active` and `range` for a descriptor without `*`
/// (`importdescriptors`, "Active descriptors must be ranged").
#[test]
fn a_descriptor_without_a_wildcard_is_exported_for_core_as_one_address() {
    let export = |descriptor: &str| {
        let (stdout, stderr, exit) = run(&[
            "export-wallet",
            "--format",
            "bitcoin-core",
            "--descriptor",
            descriptor,
        ]);
        assert_eq!(exit, 0, "{stderr}");
        let entries: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        entries[0].clone()
    };
    let one = export(&format!("wpkh([73c5da0a/84'/0'/0']{XPUB}/0/5)"));
    assert_eq!(one["active"], false, "{one}");
    assert!(one.get("range").is_none(), "{one}");
    let ranged = export(&format!("wpkh([73c5da0a/84'/0'/0']{XPUB}/0/*)"));
    assert_eq!(ranged["active"], true, "{ranged}");
    assert!(ranged.get("range").is_some(), "{ranged}");
}

/// BIP-38 has no form for a test-network key, so no `--network` is advised.
#[test]
fn a_test_network_wif_is_refused_for_bip38_at_once() {
    let secret = bitcoin::secp256k1::SecretKey::from_slice(&[1; 32]).unwrap();
    let wif = bitcoin::PrivateKey::new(secret, bitcoin::NetworkKind::Test).to_wif();
    let from = format!("wif={wif}");
    for network in [&[][..], &["--network", "testnet"]] {
        let base = ["convert", "--from", &from, "--to", "bip38"];
        let args = [&base[..], &["--bip38-passphrase", "x"], network].concat();
        let (stdout, stderr, exit) = run(&args);
        assert_eq!((stdout.as_str(), exit), ("", 2), "{stderr}");
        assert!(
            stderr.contains("BIP-38 has no form for a test-network key"),
            "{stderr}"
        );
        assert!(!stderr.contains("rerun with --network"), "{stderr}");
    }
}
