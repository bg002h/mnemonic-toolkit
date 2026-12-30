//! Review of pull request 367, I-1 and I-2. A `sortedmulti` template whose
//! slots use different paths after the key (`/<0;1>/*` and `/<2;3>/*`) is NOT
//! order-independent: another key at a slot is another wallet. And the template
//! form's refusal of a nested `sortedmulti()` gives no advice that then fails.
//! Addresses are held against rust-miniscript's own derivation of the
//! descriptor given to `bundle`.

use assert_cmd::Command;
use bip39::Mnemonic;
use bitcoin::bip32::{DerivationPath, Xpriv, Xpub};
use bitcoin::secp256k1::Secp256k1;
use miniscript::{Descriptor, DescriptorPublicKey};
use std::str::FromStr;

const OWN: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const OTHER: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const THIRD: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
const PATH: &str = "48'/1'/0'/2'";

/// The signet key of `phrase` with its origin, as a descriptor writes it.
fn key(phrase: &str) -> String {
    let secp = Secp256k1::new();
    let seed = Mnemonic::parse(phrase).unwrap().to_seed("");
    let master = Xpriv::new_master(bitcoin::NetworkKind::Test, &seed).unwrap();
    let child = master
        .derive_priv(&secp, &DerivationPath::from_str(PATH).unwrap())
        .unwrap();
    let xpub = Xpub::from_priv(&secp, &child);
    format!("[{}/{PATH}]{xpub}", master.fingerprint(&secp))
}

fn run(args: &[String]) -> (i32, String, String) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

/// The first two receive addresses of `descriptor`.
fn receive(descriptor: &str) -> Vec<String> {
    let secp = Secp256k1::new();
    let d = Descriptor::<DescriptorPublicKey>::from_str(descriptor).unwrap();
    let chain = d.into_single_descriptors().unwrap().remove(0);
    (0..2)
        .map(|i| {
            chain
                .derive_at_index(i)
                .unwrap()
                .derived_descriptor(&secp)
                .address(bitcoin::Network::Signet)
                .unwrap()
                .to_string()
        })
        .collect()
}

/// `bundle --md1-form template`: the md1 cards, the key cards by slot, stderr.
fn template(descriptor: &str) -> (Vec<String>, Vec<Vec<String>>, String) {
    let args = [
        "bundle",
        "--network",
        "signet",
        "--md1-form",
        "template",
        "--json",
        "--descriptor",
        descriptor,
    ];
    let (code, stdout, stderr) = run(&args.map(String::from));
    assert_eq!(code, 0, "{descriptor}: {stderr}");
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let list = |v: &serde_json::Value| -> Vec<String> {
        let cards = v.as_array().unwrap().iter();
        cards.map(|c| c.as_str().unwrap().to_string()).collect()
    };
    let mk1 = v["mk1"].as_array().unwrap().iter().map(list).collect();
    (list(&v["md1"]), mk1, stderr)
}

/// `restore` of the template with the OWN seed and `extra`: exit code, the
/// addresses shown, stderr.
fn restore(md1: &[String], extra: &[String]) -> (i32, Vec<String>, String) {
    let mut args = ["restore", "--network", "signet", "--count", "2", "--json"]
        .map(String::from)
        .to_vec();
    args.extend(["--from".into(), format!("phrase={OWN}")]);
    for card in md1 {
        args.extend(["--md1".into(), card.clone()]);
    }
    args.extend_from_slice(extra);
    let (code, stdout, stderr) = run(&args);
    let shown = serde_json::from_str::<serde_json::Value>(&stdout)
        .ok()
        .and_then(|v| {
            let rows = v["wallets"][0]["first_addresses"].as_array()?.iter();
            rows.map(|a| {
                let text = a.as_str().or_else(|| a["address"].as_str());
                text.map(String::from)
            })
            .collect()
        })
        .unwrap_or_default();
    (code, shown, stderr)
}

/// `--cosigner` for each chunk of a key card, at `slot` (or at none).
fn cosigner(card: &[String], slot: Option<usize>) -> Vec<String> {
    let at = slot.map_or(String::new(), |i| format!("@{i}="));
    card.iter()
        .flat_map(|c| ["--cosigner".to_string(), format!("{at}{c}")])
        .collect()
}

const SCRIPTS: [(&str, &str); 2] = [
    ("wsh(sortedmulti(2,", "))"),
    ("sh(wsh(sortedmulti(2,", ")))"),
];

/// I-1, `bundle`: the note that any order gives the wallet is false here, and a
/// holder who followed it (`--cosigner @0=` for the key of `@1`) got another
/// wallet's addresses. Where the slots' paths agree the note still stands.
#[test]
fn a_swapped_cosigner_is_another_wallet_and_bundle_does_not_deny_it() {
    let (own, other) = (key(OWN), key(OTHER));
    for (head, tail) in SCRIPTS {
        let wallet = format!("{head}{own}/<0;1>/*,{other}/<2;3>/*{tail}");
        let swapped = format!("{head}{other}/<0;1>/*,{own}/<2;3>/*{tail}");
        let (md1, mk1, stderr) = template(&wallet);
        assert!(!stderr.contains("ORDER-INDEPENDENT"), "{head}: {stderr}");
        assert!(stderr.contains("ORDER-DEPENDENT"), "{head}: {stderr}");

        let (code, right, stderr) = restore(&md1, &cosigner(&mk1[1], Some(1)));
        assert_eq!((code, right), (0, receive(&wallet)), "{head}: {stderr}");
        // The key card names the wallet, so the swapped order is refused ...
        let mut at0 = cosigner(&mk1[1], Some(0));
        let (code, none, stderr) = restore(&md1, &at0);
        assert_eq!((code, none), (1, vec![]), "{head}: {stderr}");
        assert!(stderr.contains("no key card names it"), "{head}: {stderr}");
        // ... unless the holder takes it all the same.
        at0.push("--accept-tie-mismatch".into());
        let (code, wrong, stderr) = restore(&md1, &at0);
        assert_eq!((code, &wrong), (0, &receive(&swapped)), "{head}: {stderr}");
        assert_ne!(wrong, receive(&wallet), "{head}");
        assert!(stderr.contains("no key card names it"), "{head}: {stderr}");

        let same = format!("{head}{own}/<0;1>/*,{other}/<0;1>/*{tail}");
        let (_, _, stderr) = template(&same);
        assert!(stderr.contains("ORDER-INDEPENDENT"), "{head}: {stderr}");
    }
}

/// I-1, `restore`: the wallet's own address finds it in every order of the
/// keys, with two slots at two paths, and with three of which two share one.
#[test]
fn an_address_search_finds_the_wallet_in_every_key_order() {
    let keys = [OWN, OTHER, THIRD].map(|p| (p, key(p)));
    let two = [[0, 1], [1, 0]].map(|o| (o.to_vec(), vec!["<0;1>", "<2;3>"]));
    let three = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ]
    .map(|o| (o.to_vec(), vec!["<0;1>", "<0;1>", "<2;3>"]));
    let mut missed = Vec::new();
    for (order, sites) in two.into_iter().chain(three) {
        for (head, tail) in SCRIPTS {
            let seats: Vec<String> = order
                .iter()
                .zip(&sites)
                .map(|(k, site)| format!("{}/{site}/*", keys[*k].1))
                .collect();
            let wallet = format!("{head}{}{tail}", seats.join(","));
            let (md1, mk1, _) = template(&wallet);
            let mut extra: Vec<String> = order
                .iter()
                .zip(&mk1)
                .filter(|(k, _)| keys[**k].0 != OWN)
                .flat_map(|(_, card)| cosigner(card, None))
                .collect();
            let addresses = receive(&wallet);
            extra.extend(["--search-address".into(), addresses[0].clone()]);
            let (code, shown, stderr) = restore(&md1, &extra);
            if (code, &shown) != (0, &addresses) {
                missed.push(format!(
                    "{head} {order:?}: exit {code}, {shown:?}: {stderr}"
                ));
            }
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}

/// I-2: both forms refuse a nested `sortedmulti()` with one text, and a form
/// that a refusal names is one that makes the cards.
#[test]
fn a_nested_sortedmulti_refusal_names_no_form_that_refuses_too() {
    let (own, other, third) = (key(OWN), key(OTHER), key(THIRD));
    let descriptor = format!(
        "wsh(or_i(sortedmulti(2,{own}/<0;1>/*,{other}/<0;1>/*),\
         and_v(v:pkh({third}/<0;1>/*),older(1000))))"
    );
    let form = |form: &str| {
        let args = [
            "bundle",
            "--network",
            "signet",
            "--md1-form",
            form,
            "--descriptor",
            &descriptor,
        ];
        run(&args.map(String::from))
    };
    let (code, stdout, refusal) = form("template");
    assert_eq!((code, stdout.as_str()), (2, ""), "{refusal}");
    if let Some((_, advice)) = refusal.rsplit_once("--md1-form=") {
        let named = advice.split_whitespace().next().unwrap();
        let (code, _, stderr) = form(named);
        assert_eq!(code, 0, "the refusal names {named}, which says: {stderr}");
    }
    let (code, stdout, policy) = form("policy");
    assert_eq!((code, stdout.as_str()), (2, ""), "{policy}");
    let said = |text: &str| -> Vec<String> {
        let lines = text.lines().filter(|l| l.starts_with("error:"));
        lines.map(String::from).collect()
    };
    assert_eq!(said(&refusal), said(&policy));
    assert!(refusal.contains("every seed"), "{refusal}");
}

/// Two orders are too few to measure how many threads a search should have, however many
/// addresses are asked for: nothing is recorded for later searches.
#[test]
fn a_search_of_two_orders_records_no_thread_count() {
    let wallet = format!("wsh(multi(2,{}/<0;1>/*,{}/<0;1>/*))", key(OTHER), key(OWN));
    let (md1, _, _) = template(&wallet);
    let home = tempfile::tempdir().unwrap();
    let address = receive(&wallet)[1].clone();
    for recalibrate in [false, true] {
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .env("HOME", home.path())
            .env("SEED", OWN)
            .args([
                "restore",
                "--network",
                "signet",
                "--from",
                "phrase=@env:SEED",
            ])
            .args(md1.iter().flat_map(|c| ["--md1", c.as_str()]))
            .args(["--cosigner", key(OTHER).split_once(']').unwrap().1])
            .args(["--search-address", &address, "--search-addr-max", "6000"])
            .args(recalibrate.then_some("--recalibrate-threads"))
            .output()
            .unwrap();
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(0), "{stderr}");
        assert!(!stderr.contains("measuring search threads"), "{stderr}");
        assert!(!home.path().join(".mnemonic").exists(), "{stderr}");
        let note =
            "note: --recalibrate-threads measured nothing: this search has fewer than 10000 \
                orders of the keys. It uses all cores, and a recorded number stays.";
        assert_eq!(stderr.contains(note), recalibrate, "{stderr}");
    }
}

/// Two orders of a sorted wallet with `/<0;1>/*` beside `/<0;2>/*` have every
/// receive address in common and differ in the change. A receive address does not
/// say which it is, with a subset flag either; a change address does.
#[test]
fn an_address_that_two_orders_share_does_not_choose_between_them() {
    let wallet = format!(
        "wsh(sortedmulti(2,{}/<0;1>/*,{}/<0;2>/*))",
        key(OTHER),
        key(OWN)
    );
    let (md1, mk1, _) = template(&wallet);
    let secp = Secp256k1::new();
    let change = Descriptor::<DescriptorPublicKey>::from_str(&wallet)
        .unwrap()
        .into_single_descriptors()
        .unwrap()
        .remove(1)
        .derive_at_index(0)
        .unwrap()
        .derived_descriptor(&secp)
        .address(bitcoin::Network::Signet)
        .unwrap()
        .to_string();
    let bare = |k: String| k.split_once(']').unwrap().1.to_string();
    let base = ["--cosigner".to_string(), bare(key(OTHER))];
    for flags in [
        &[][..],
        &["--own-account-max", "2"],
        &["--search-cosigner-subset"],
    ] {
        let with = |more: &[&str]| -> Vec<String> {
            let more = flags.iter().chain(more).map(|s| s.to_string());
            base.iter().cloned().chain(more).collect()
        };
        let address = receive(&wallet)[0].clone();
        let (code, _, stderr) = restore(&md1, &with(&["--search-address", &address]));
        assert_eq!(code, 2, "{flags:?}: {stderr}");
        assert!(
            stderr.contains(
                "have this address and may differ in their other addresses, so the wallet is not \
                 uniquely determined. Search with an address of the other chain (for a change \
                 address add --search-chain change)"
            ),
            "{flags:?}: {stderr}"
        );
        let (code, shown, stderr) = restore(
            &md1,
            &with(&["--search-address", &change, "--search-chain", "change"]),
        );
        assert_eq!((code, shown), (0, receive(&wallet)), "{flags:?}: {stderr}");
    }
    // The whole key card names the wallet: the way out that the refusal then gives.
    let card = cosigner(&mk1[0], None);
    let address = receive(&wallet)[0].clone();
    let both = [
        card.clone(),
        vec!["--search-address".to_string(), address.clone()],
    ]
    .concat();
    let (code, _, stderr) = restore(&md1, &both);
    assert_eq!(code, 2, "{stderr}");
    assert!(
        stderr.contains("You gave whole key cards (mk1): leave --search-address out"),
        "{stderr}"
    );
    let (code, shown, stderr) = restore(&md1, &card);
    assert_eq!((code, shown), (0, receive(&wallet)), "{stderr}");
    // An untied card names no wallet.
    let args = ["bundle", "--network", "signet", "--untied", "--json"].map(String::from);
    let descriptor = ["--descriptor".to_string(), wallet];
    let (_, stdout, _) = run(&[&args[..], &descriptor].concat());
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let untied = v["mk1"][0].as_array().unwrap().iter();
    let untied: Vec<String> = untied.map(|c| c.as_str().unwrap().to_string()).collect();
    let mut both = cosigner(&untied, None);
    both.extend(["--search-address".to_string(), address]);
    let (code, _, stderr) = restore(&md1, &both);
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("✗ AMBIGUOUS"), "{stderr}");
    assert!(!stderr.contains("leave --search-address out"), "{stderr}");
}

/// Every order of a sorted wallet's keys is the same wallet, so an address search
/// tries one of them and not all: with 12 keys that was half an hour.
#[test]
fn an_address_search_of_twelve_sorted_keys_tries_one_order() {
    let mut keys = vec![key(OWN)];
    keys.extend((1..12u8).map(|n| key(&Mnemonic::from_entropy(&[n; 16]).unwrap().to_string())));
    let seats: Vec<String> = keys.iter().map(|k| format!("{k}/<0;1>/*")).collect();
    let wallet = format!("wsh(sortedmulti(2,{}))", seats.join(","));
    let (md1, _, _) = template(&wallet);
    let mut extra: Vec<String> = keys[1..]
        .iter()
        .rev()
        .flat_map(|k| {
            let bare = k.split_once(']').unwrap().1;
            ["--cosigner".to_string(), bare.to_string()]
        })
        .collect();
    extra.extend(["--search-address".into(), receive(&wallet)[0].clone()]);
    let (code, shown, stderr) = restore(&md1, &extra);
    assert_eq!((code, shown), (0, receive(&wallet)), "{stderr}");
    assert!(!stderr.contains("estimated"), "{stderr}");
}
