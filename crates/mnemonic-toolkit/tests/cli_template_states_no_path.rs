//! `f220-keyless-card-records-no-origin` (Brian 2026-12-24): a keyless
//! template card that states no key path is made as before, with a note naming
//! the standard path of its script type. The words are `md encode`'s.

use assert_cmd::Command;

const SEED_A: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const SEED_B: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";

fn bundle(network: &str, options: &[&str], phrases: &[&str]) -> (String, String) {
    let slots: Vec<String> = phrases
        .iter()
        .enumerate()
        .flat_map(|(i, p)| ["--slot".to_string(), format!("@{i}.phrase={p}")])
        .collect();
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["--allow-argv-secret", "bundle", "--network", network])
        .args(options)
        .args(&slots)
        .output()
        .unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    (String::from_utf8(out.stdout).unwrap(), stderr)
}

const TEMPLATE: &str = "--md1-form=template";

#[test]
fn a_card_that_states_no_path_names_the_standard_one() {
    let (stdout, stderr) = bundle("mainnet", &["--scheme", "bip84", TEMPLATE], &[SEED_A]);
    assert!(
        stderr.contains(
            "note: this card has no keys and states no path for @0. The standard path of this \
             script type is m/84'/0'/0' (on a test network m/84'/1'/0')."
        ),
        "{stderr}"
    );
    // The card itself is the one `md encode 'wpkh(@0/<0;1>/*)'` prints.
    assert!(stdout.contains("md1"), "{stdout}");

    let multi = &[
        "--scheme",
        "wsh-sortedmulti",
        "--threshold",
        "2",
        "--multisig-path-family",
        "bip48",
        TEMPLATE,
    ];
    let (_, stderr) = bundle("mainnet", multi, &[SEED_A, SEED_B]);
    assert!(
        stderr.contains(
            "states no path for @0, @1. The standard path of this script type is \
             m/48'/0'/0'/2' (on a test network m/48'/1'/0'/2')."
        ),
        "{stderr}"
    );
}

#[test]
fn a_card_that_states_its_path_or_its_keys_draws_no_note() {
    for (network, options) in [
        // A path that is not the standard one stays on the card.
        (
            "mainnet",
            &["--scheme", "bip84", "--account", "5", TEMPLATE][..],
        ),
        ("signet", &["--scheme", "bip84", TEMPLATE]),
        // BIP-49 always keeps its path.
        ("mainnet", &["--scheme", "bip49", TEMPLATE]),
        // A card with keys.
        ("mainnet", &["--scheme", "bip84"]),
    ] {
        let (_, stderr) = bundle(network, options, &[SEED_A]);
        assert!(!stderr.contains("states no path"), "{options:?}: {stderr}");
    }
}
