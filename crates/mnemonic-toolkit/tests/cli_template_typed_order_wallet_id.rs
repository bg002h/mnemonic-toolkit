//! A template bundle of a descriptor whose `@N` are not typed in the order of
//! their first occurrence. The md1 numbers its keys by first occurrence, so the
//! printed wallet-id and the printed recipe must use the md1's numbers. The
//! oracle is rust-miniscript on the descriptor as typed: the wallet that the
//! printed recipe restores must have its first address.

use assert_cmd::Command;
use bitcoin::bip32::{DerivationPath, Xpriv, Xpub};
use miniscript::{Descriptor, DescriptorPublicKey};
use std::str::FromStr;

const SEEDS: [&str; 3] = [
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
    "legal winner thank year wave sausage worth useful legal winner thank yellow",
    "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong",
];
const PATH: &str = "48'/1'/0'/2'";

fn mnemonic(args: &[String]) -> (Option<i32>, String, String) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .env("OWN_SEED", SEEDS[0])
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

/// `[fp/path]xpub` of a test seed.
fn key(seed: &str) -> (String, String) {
    let secp = bitcoin::secp256k1::Secp256k1::new();
    let seed = bip39::Mnemonic::parse(seed).unwrap().to_seed("");
    let master = Xpriv::new_master(bitcoin::NetworkKind::Test, &seed).unwrap();
    let path = DerivationPath::from_str(PATH).unwrap();
    let account = master.derive_priv(&secp, &path).unwrap();
    (
        master.fingerprint(&secp).to_string(),
        Xpub::from_priv(&secp, &account).to_string(),
    )
}

/// The lines of the section `# <head>` of `bundle`'s text output.
fn section(stdout: &str, head: &str) -> Vec<String> {
    stdout
        .lines()
        .skip_while(|l| !l.starts_with(head))
        .skip(1)
        .take_while(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

#[test]
fn the_printed_recipe_and_wallet_id_restore_the_typed_wallet() {
    let keys: Vec<(String, String)> = SEEDS.iter().map(|s| key(s)).collect();
    for p in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let shape = |k: &dyn Fn(usize) -> String| {
            format!(
                "wsh(andor(pk({}/<0;1>/*),older(10),and_v(v:pkh({}/<0;1>/*),pk({}/<0;1>/*))))",
                k(p[0]),
                k(p[1]),
                k(p[2])
            )
        };
        let mut args: Vec<String> = [
            "bundle",
            "--network",
            "signet",
            "--md1-form",
            "template",
            "--group-size",
            "0",
        ]
        .map(String::from)
        .to_vec();
        args.extend(["--descriptor".into(), shape(&|i| format!("@{i}"))]);
        for (i, (fp, xpub)) in keys.iter().enumerate() {
            for slot in [
                format!("@{i}.xpub={xpub}"),
                format!("@{i}.fingerprint={fp}"),
                format!("@{i}.path=m/{PATH}"),
            ] {
                args.extend(["--slot".into(), slot]);
            }
        }
        let (code, stdout, stderr) = mnemonic(&args);
        assert_eq!(code, Some(0), "{stderr}");
        let id = stderr
            .lines()
            .find_map(|l| l.trim().strip_prefix("wallet-id (hex):"))
            .unwrap()
            .trim()
            .to_string();

        // The recipe, as printed: the number of each other key.
        let number = |typed: usize| -> usize {
            match stderr.split_once(&format!("mk1[{typed}] is @")) {
                Some((_, rest)) => rest[..1].parse().unwrap(),
                None => typed,
            }
        };
        let mut args: Vec<String> = ["restore", "--network", "signet", "--account", "0"]
            .map(String::from)
            .to_vec();
        args.extend(["--from".into(), "phrase=@env:OWN_SEED".into()]);
        for md1 in section(&stdout, "# md1") {
            args.extend(["--md1".into(), md1]);
        }
        for typed in 1..3 {
            for chunk in section(&stdout, &format!("# mk1[{typed}]")) {
                args.extend(["--cosigner".into(), format!("@{}={chunk}", number(typed))]);
            }
        }
        args.extend(["--expect-wallet-id".into(), id]);
        let (code, stdout, stderr) = mnemonic(&args);
        assert_eq!(code, Some(0), "typed order {p:?}: {stderr}");

        let typed = shape(&|i| format!("[{}/{PATH}]{}", keys[i].0, keys[i].1));
        let want = Descriptor::<DescriptorPublicKey>::from_str(&typed)
            .unwrap()
            .into_single_descriptors()
            .unwrap()[0]
            .derive_at_index(0)
            .unwrap()
            .address(bitcoin::Network::Signet)
            .unwrap()
            .to_string();
        assert!(
            stdout.contains(&want),
            "typed order {p:?}: the wallet restored is not the wallet typed, whose first \
             address is {want}:\n{stdout}"
        );
    }
}
