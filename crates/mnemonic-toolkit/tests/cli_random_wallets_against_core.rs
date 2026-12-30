//! 64 random wallets of every scheme, and some given by their descriptor, whose
//! first addresses Bitcoin Core 31.1 has told: every format of `export-wallet`,
//! `import-wallet` of each file, and `bundle` with `restore` still give them, or
//! are refused with a reason as they were. What `restore` reads from the cards
//! names each signer's own extended key. The fixture is written by
//! `scripts/random-wallets-against-core.py`, which runs any number of them
//! against a node. Published test phrases only.

use miniscript::{Descriptor, DescriptorPublicKey};
use serde_json::Value;
use std::collections::BTreeSet;
use std::str::FromStr;

const WALLETS: &str = include_str!("fixtures/random-wallets-core.json");
const PHRASES: [&str; 6] = [
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
    "legal winner thank year wave sausage worth useful legal winner thank yellow",
    "letter advice cage absurd amount doctor acoustic avoid letter advice cage above",
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art",
    "legal winner thank year wave sausage worth useful legal winner thank year wave sausage worth useful legal winner thank year wave sausage worth title",
    "letter advice cage absurd amount doctor acoustic avoid letter advice cage absurd amount doctor acoustic avoid letter advice cage absurd amount doctor acoustic bless",
];
const FORMATS: [&str; 13] = [
    "bip388",
    "bitcoin-core",
    "bitcoin-core-addresses",
    "bsms",
    "coldcard",
    "coldcard-edge",
    "coldcard-multisig",
    "descriptor",
    "electrum",
    "green",
    "jade",
    "sparrow",
    "specter",
];

fn run(args: &[&str], envs: &[(String, &str)], stdin: &str) -> (i32, String, String) {
    let out = assert_cmd::Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .envs(envs.iter().map(|(k, v)| (k, v)))
        .write_stdin(stdin)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

fn strings(v: &Value) -> Vec<&str> {
    let items = v.as_array().unwrap().iter();
    items.map(|s| s.as_str().unwrap()).collect()
}

fn slots<'a>(out: &mut Vec<&'a str>, values: Vec<&'a str>) {
    for value in values {
        out.extend(["--slot", value]);
    }
}

/// The first addresses of both chains, by rust-miniscript.
fn addresses(descriptor: &str, network: bitcoin::Network) -> Vec<Vec<String>> {
    let d = Descriptor::<DescriptorPublicKey>::from_str(descriptor).unwrap();
    let chains = d.into_single_descriptors().unwrap();
    assert_eq!(chains.len(), 2, "{descriptor}");
    let one = |d: &Descriptor<DescriptorPublicKey>, i| {
        let definite = d.derive_at_index(i).unwrap();
        definite.address(network).unwrap().to_string()
    };
    let three = |d| (0..3).map(|i| one(d, i)).collect();
    chains.iter().map(three).collect()
}

/// The extended keys that a descriptor names. Their text holds the parent
/// fingerprint, so an equal list says that each key kept its parent.
fn xpubs(descriptor: &str) -> Vec<&str> {
    let words = descriptor.split(|c: char| !c.is_ascii_alphanumeric());
    let mut keys: Vec<&str> = words
        .filter(|w| w.starts_with("xpub") || w.starts_with("tpub"))
        .collect();
    keys.sort_unstable();
    keys
}

/// What a file that states its descriptor says, or its addresses themselves.
fn read_file(format: &str, file: &str, network: bitcoin::Network) -> Option<Vec<Vec<String>>> {
    let json = || serde_json::from_str::<Value>(file).unwrap();
    match format {
        "bitcoin-core" | "bitcoin-core-addresses" => {
            let list = json();
            let chain = |internal: bool| -> Vec<String> {
                let descs = list.as_array().unwrap().iter();
                let mut descs = descs
                    .filter(|e| e["internal"] == internal)
                    .map(|e| e["desc"].as_str().unwrap());
                if format == "bitcoin-core-addresses" {
                    let bare = |d: &str| d[5..].split(')').next().unwrap().to_string();
                    return descs.take(3).map(bare).collect();
                }
                let d = descs.next().unwrap();
                let d = Descriptor::<DescriptorPublicKey>::from_str(d).unwrap();
                (0..3)
                    .map(|i| d.derive_at_index(i).unwrap())
                    .map(|d| d.address(network).unwrap().to_string())
                    .collect()
            };
            Some(vec![chain(false), chain(true)])
        }
        "bip388" => {
            let policy = json();
            let mut d = policy["desc_template"].as_str().unwrap().to_string();
            for (i, key) in strings(&policy["keys_info"]).iter().enumerate().rev() {
                d = d.replace(&format!("@{i}/"), &format!("{key}/"));
            }
            Some(addresses(&d.replace("/**", "/<0;1>/*"), network))
        }
        "bsms" => {
            let lines: Vec<&str> = file.lines().collect();
            let read = addresses(lines[1], network);
            assert_eq!(read[0][0], lines[3]);
            Some(read)
        }
        "descriptor" | "green" => Some(addresses(file.trim().lines().last().unwrap(), network)),
        // The other files state keys and a policy: `import-wallet` reads them.
        _ => None,
    }
}

fn check(id: usize, wallet: &Value) {
    let name = wallet["network"].as_str().unwrap();
    let network = match name {
        "mainnet" => bitcoin::Network::Bitcoin,
        "regtest" => bitcoin::Network::Regtest,
        _ => bitcoin::Network::Signet,
    };
    let core: Vec<Vec<String>> = serde_json::from_value(wallet["addresses"].clone()).unwrap();
    let good: BTreeSet<&str> = strings(&wallet["good"]).into_iter().collect();
    let descriptor = wallet["descriptor"].as_str().unwrap();
    let scheme = wallet.get("scheme").map(strings);
    // A refusal says why and prints no wallet; it was one when Core was asked.
    let refused = |what: &str, (code, out, err): (i32, String, String)| {
        assert!(!good.contains(what), "{id} {what}: exit {code}: {err}");
        assert_eq!(out, "", "{id} {what}");
        assert!(err.contains("error: "), "{id} {what}: {err}");
    };
    let is_good = |what: &str| assert!(good.contains(what), "{id} {what}: was refused before");

    for format in FORMATS {
        let what = format!("export {format}");
        let mut args = vec!["export-wallet", "--network", name, "--format", format];
        args.extend(["--wallet-name", "w"]);
        match &scheme {
            Some(scheme) => {
                args.extend(scheme);
                slots(&mut args, strings(&wallet["slots"]));
            }
            None => args.extend(["--descriptor", descriptor]),
        }
        let made = run(&args, &[], "");
        if ![0, 4].contains(&made.0) {
            refused(&what, made);
            continue;
        }
        is_good(&what);
        let file = made.1;
        if let Some(read) = read_file(format, &file, network) {
            assert_eq!(read, core, "{id} {what}: {file}");
        }

        let what = format!("import {format}");
        let by = match format {
            "bitcoin-core-addresses" | "bip388" | "coldcard-edge" => continue,
            "coldcard" if !file.starts_with('{') => "coldcard-multisig",
            "green" => "descriptor",
            other => other,
        };
        let import = ["import-wallet", "--network", name, "--json", "--blob", "-"];
        let read = run(&[&import[..], &["--format", by]].concat(), &[], &file);
        if ![0, 4].contains(&read.0) {
            refused(&what, read);
            continue;
        }
        is_good(&what);
        let envelope: Value = serde_json::from_str(&read.1).unwrap();
        assert_eq!(envelope.as_array().unwrap().len(), 1, "{id} {what}");
        let back = envelope[0]["bundle"]["descriptor"].as_str().unwrap();
        assert_eq!(addresses(back, network), core, "{id} {what}: {file}");
    }

    // The plates of the seeds, or of the descriptor, and what they give back.
    let mut seeds = Vec::new();
    let mut args = vec!["bundle", "--network", name, "--json", "--no-engraving-card"];
    let mut envs = Vec::new();
    if let Some(phrases) = wallet.get("phrases").and_then(Value::as_array) {
        for (i, phrase) in phrases.iter().enumerate() {
            let phrase = PHRASES[phrase.as_u64().unwrap() as usize];
            envs.push((format!("S{i}"), phrase));
            seeds.push(format!("@{i}.phrase=@env:S{i}"));
        }
        let scheme = scheme.as_ref().unwrap().iter();
        let of_bundle = |a: &&&str| !["--taproot-internal-key", "nums"].contains(*a);
        args.extend(scheme.filter(of_bundle));
        slots(&mut args, seeds.iter().map(String::as_str).collect());
        let passphrase = wallet["passphrase"].as_str().unwrap();
        if !passphrase.is_empty() {
            envs.push(("PP".to_string(), passphrase));
            args.extend(["--passphrase", "@env:PP"]);
        }
    } else {
        args.extend(["--descriptor", descriptor]);
    }
    let what = "bundle + restore";
    let made = run(&args, &envs, "");
    if ![0, 4].contains(&made.0) {
        return refused(what, made);
    }
    let cards: Value = serde_json::from_str(&made.1).unwrap();
    let md1 = strings(&cards["md1"]).join("\n");
    let restore = ["restore", "--network", name, "--json", "--md1", "-"];
    let read = run(&restore, &[], &md1);
    if ![0, 4].contains(&read.0) {
        return refused(what, read);
    }
    is_good(what);
    let restored: Value = serde_json::from_str(&read.1).unwrap();
    let restored = &restored["wallets"][0];
    let back = restored["descriptor"].as_str().unwrap();
    assert_eq!(addresses(back, network), core, "{id} {what}");
    assert_eq!(xpubs(back), xpubs(descriptor), "{id} {what}");
    let first = match restored.get("first_addresses") {
        Some(list) => &list[0],
        None => &restored["first_address"],
    };
    assert_eq!(first, &Value::from(core[0][0].as_str()), "{id} {what}");
}

#[test]
fn random_wallets_agree_with_core() {
    let wallets: Vec<Value> = serde_json::from_str(WALLETS).unwrap();
    assert_eq!(wallets.len(), 64);
    // Every format, and every scheme, is among those that agree.
    for format in FORMATS {
        let what = Value::from(format!("export {format}"));
        let is_there = |w: &Value| w["good"].as_array().unwrap().contains(&what);
        assert!(wallets.iter().any(is_there), "{what}");
    }
    let schemes: BTreeSet<&str> = wallets
        .iter()
        .filter_map(|w| w["scheme"][1].as_str())
        .collect();
    assert_eq!(schemes.len(), 10, "{schemes:?}");
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(wallet) = wallets.get(i) else { break };
                check(i, wallet);
            });
        }
    });
}
