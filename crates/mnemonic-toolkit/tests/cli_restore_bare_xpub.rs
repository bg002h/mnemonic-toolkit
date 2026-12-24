//! `restore` of a keyless template card from the own seed and bare xpubs.
//!
//! A bare xpub carries no path and no master fingerprint. The search used to
//! drop every candidate it could not build and answer "NO MATCH", though every
//! key and the address were right (`tk-search-bare-xpub-false-no-match`). The
//! card states the path of each slot, so the candidate can be built from it.
//!
//! The addresses are Bitcoin Core 25.0.0's (`deriveaddresses`, receive 0 to 2)
//! for the published test words "abandon ... about" and two public test keys.

#![allow(missing_docs)]

use assert_cmd::Command;
use bitcoin::bip32::{ChildNumber, DerivationPath, Xpriv, Xpub};
use serde_json::Value;
use std::str::FromStr;

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const K0: &str = "[73c5da0a/87'/0'/0']xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM/<0;1>/*";
const K1: &str = "[b8688df1/87'/0'/0']xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9/<0;1>/*";
const K2: &str = "[28645006/87'/0'/0']xpub6DB7HNqw6CZojxN85NuFTPWZhi2FagSnexPS1rv3nYQhngkmdHgb7iebYvTFmFKKDA3ozf5yezDsCH6cXAw3WZijviSZtZC2hjHn2uazz4z/<0;1>/*";

fn mnemonic(args: &[String], stdin: &str) -> (String, String, i32) {
    let a = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .write_stdin(stdin.to_string())
        .assert();
    let o = a.get_output();
    (
        String::from_utf8(o.stdout.clone()).unwrap(),
        String::from_utf8(o.stderr.clone()).unwrap(),
        o.status.code().unwrap(),
    )
}

fn strings(v: &Value) -> Vec<String> {
    let items = v.as_array().unwrap().iter();
    items.map(|c| c.as_str().unwrap().to_string()).collect()
}

/// `bundle --descriptor desc --md1-form form`: the JSON and stderr.
fn bundle(desc: &str, form: &str) -> (Value, String) {
    let args = ["bundle", "--network", "mainnet", "--json", "--md1-form"];
    let mut args: Vec<String> = args.map(String::from).to_vec();
    args.extend([form, "--descriptor", desc].map(String::from));
    let (out, err, code) = mnemonic(&args, "");
    assert_eq!(code, 0, "{err}");
    (serde_json::from_str(&out).unwrap(), err)
}

/// `restore` of the template card of `desc` with the own seed (at `origin`),
/// the `--cosigner` values `keys` and the arguments `more`.
fn restore(desc: &str, origin: &str, keys: &[String], more: &[&str]) -> (String, String, i32) {
    let mut args: Vec<String> = ["restore", "--network", "mainnet"]
        .map(String::from)
        .to_vec();
    for md1 in strings(&bundle(desc, "template").0["md1"]) {
        args.extend(["--md1".to_string(), md1]);
    }
    args.extend(["--from", "phrase=-", "--origin", origin, "--count", "3"].map(String::from));
    for key in keys {
        args.extend(["--cosigner".to_string(), key.clone()]);
    }
    args.extend(more.iter().map(|s| s.to_string()));
    mnemonic(&args, PHRASE)
}

/// The xpub alone, out of `[fingerprint/path]xpub/<0;1>/*`.
fn bare(key: &str) -> String {
    let after = key.split(']').nth(1).unwrap();
    after.split('/').next().unwrap().to_string()
}

fn shown(out: &str) -> Vec<&str> {
    let lines = out.lines();
    lines
        .filter_map(|l| l.trim().strip_prefix("first recv: "))
        .collect()
}

fn wallets() -> [(String, [&'static str; 3]); 6] {
    [
        (
            format!("tr(NUMS,multi_a(2,{K0},{K1},{K2}))"),
            [
                "bc1p6fy2e76ele2vwrhdpsu6l9cu3ayc9h6me6wgkeu78qkc5r6rpzas8e5cak",
                "bc1pgwvle89u4e6y5h6qn4ty4x796ng4sf253prtdc6axtwxvmcd4q4shracq8",
                "bc1phg2wkh2uhv7l46nx55jpqwxg8s8dxxvpter9cjnv9uvzh3q6hwssyqheu9",
            ],
        ),
        (
            format!("tr(NUMS,sortedmulti_a(2,{K0},{K1},{K2}))"),
            [
                "bc1p550zvnachy40z6hh8llka93mkm0c3635samp264ck6rfd0dcdc8s00n8c8",
                "bc1p2a8vl07tz7geggcyxprmnyqvayktpzekvy95m2rpmve2x6xgdk2sy5k3er",
                "bc1pgs7vqesj9amxpcy6dhjgv55yqkrzw45tyh72jdy5atajn79j0umsn4mqs4",
            ],
        ),
        (
            format!("wsh(or_d(multi(2,{K0},{K1}),and_v(v:pk({K2}),older(1000))))"),
            [
                "bc1q7e0e5sapeku72k7h3a69374k3cq23dlys7g492rqg7uzzp5r96cqn7fxh2",
                "bc1qfx79rgq6apsumf4d0utaxzqg8w85x5pqdnrk45e5qqwf3zmlg4jq6ydtnk",
                "bc1qz3quj292d4g0fedavwfy0jxnwgccljcpnf22qnturm4kllln6x2snmd5wd",
            ],
        ),
        (
            format!("wsh(multi(2,{K0},{K1},{K2}))"),
            [
                "bc1qqrqhmmuptks46eg9h7g9lncw580hs4t2p2fkmdqu7qq5n50dj98q07vrtr",
                "bc1qqhrkv7gzcprqd4zrd87h2cnfhrtzc0yntzz775p7n39lpf7j9rwsy06qmj",
                "bc1qtf4fldctnfvq9pcd63dnnqktl8k8kukkyqrkpnwe9c3clhkfdwqsw4n92y",
            ],
        ),
        (
            format!("wsh(sortedmulti(2,{K0},{K1},{K2}))"),
            [
                "bc1qkssenl2m6t3aynza394sr9m86vt6md2v76kj52jun2xlwrdeaa4q84qtpl",
                "bc1qqhrkv7gzcprqd4zrd87h2cnfhrtzc0yntzz775p7n39lpf7j9rwsy06qmj",
                "bc1q2hq6tna53acjetl4v7jkywrd4zryv6epqk4sg25ez3tdvj6l90rqzrgtms",
            ],
        ),
        (
            format!("sh(wsh(multi(2,{K0},{K1},{K2})))"),
            [
                "3QibtVDrgQyj6jVdwCPFNShxm4PYsUbhWr",
                "3QX7jj5poGCNGBYoCkbdJkQufZi5AsS7F6",
                "3FMWkCqcHAfXtm3aTu99AJa7PfG3gjN5XW",
            ],
        ),
    ]
}

/// Bare xpubs, in either order, complete each scheme by any of its addresses,
/// and the wallet states the path the card gives for every key.
#[test]
fn search_address_with_bare_xpubs_completes_every_scheme() {
    for (desc, core) in wallets() {
        for (keys, address) in [([K1, K2], core[0]), ([K2, K1], core[2])] {
            let keys = keys.map(bare);
            let (out, err, code) =
                restore(&desc, "m/87'/0'/0'", &keys, &["--search-address", address]);
            assert_eq!(code, 0, "{desc} by {address}: {err}");
            assert_eq!(shown(&out), core, "{desc}");
            assert_eq!(out.matches("/87'/0'/0']xpub").count(), 3, "{desc}: {out}");
        }
    }
}

/// An address of another wallet stays NO MATCH, and so does a set of keys that
/// was compared in full.
#[test]
fn search_address_of_another_wallet_is_still_no_match() {
    let keys = [K1, K2].map(bare);
    for (desc, _) in wallets() {
        let other = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";
        let (out, err, code) = restore(&desc, "m/87'/0'/0'", &keys, &["--search-address", other]);
        assert_eq!((out.as_str(), code), ("", 1), "{desc}: {err}");
        assert!(err.contains("NO MATCH"), "{desc}: {err}");
    }
}

/// A key that cannot sit at any path of the card gives no candidate. That is
/// not "no match": the answer names what is wrong.
#[test]
fn candidates_that_cannot_be_built_are_not_no_match() {
    let secp = bitcoin::secp256k1::Secp256k1::new();
    let deeper = Xpub::from_str(&bare(K1))
        .unwrap()
        .derive_pub(&secp, &[ChildNumber::Normal { index: 0 }])
        .unwrap();
    let keys = [deeper.to_string(), bare(K2)];
    for (desc, core) in &wallets()[..3] {
        let (out, err, code) = restore(desc, "m/87'/0'/0'", &keys, &["--search-address", core[0]]);
        assert_eq!((out.as_str(), code), ("", 2), "{desc}: {err}");
        assert!(!err.contains("NO MATCH"), "{desc}: {err}");
        assert!(err.contains("the address was not checked"), "{desc}: {err}");
        assert!(err.contains("mk1"), "it must say what to give: {err}");
    }
}

/// The wallet id covers each key's master fingerprint, which a bare xpub does
/// not carry. A right id then finds nothing, and that is not "no match".
#[test]
fn wallet_id_with_bare_xpubs_says_what_is_missing() {
    let desc = &wallets()[4].0;
    let stderr = bundle(desc, "template").1;
    let id = stderr
        .lines()
        .find_map(|l| l.trim().strip_prefix("wallet-id (hex):"))
        .unwrap()
        .trim();
    let keys = [K1, K2].map(bare);
    let (out, err, code) = restore(desc, "m/87'/0'/0'", &keys, &["--expect-wallet-id", id]);
    assert_eq!((out.as_str(), code), ("", 2), "{err}");
    assert!(!err.contains("NO MATCH"), "{err}");
    assert!(err.contains("master fingerprint"), "{err}");
    assert!(err.contains("mk1"), "it must say what to give: {err}");

    // The mk1 cards carry it: the right id completes, a wrong one is NO MATCH.
    let cards: Vec<String> = bundle(desc, "policy").0["mk1"].as_array().unwrap()[1..]
        .iter()
        .flat_map(strings)
        .collect();
    let (_, err, code) = restore(desc, "m/87'/0'/0'", &cards, &["--expect-wallet-id", id]);
    assert_eq!(code, 0, "{err}");
    let wrong = "0".repeat(32);
    let (_, err, code) = restore(desc, "m/87'/0'/0'", &cards, &["--expect-wallet-id", &wrong]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("NO MATCH"), "{err}");
}

/// The placed form reads the card's path the same way.
#[test]
fn placed_bare_xpubs_take_the_path_of_the_card() {
    let (desc, core) = &wallets()[0];
    let keys = [format!("@1={}", bare(K1)), format!("@2={}", bare(K2))];
    let (out, err, code) = restore(desc, "m/87'/0'/0'", &keys, &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(shown(&out), core);
    assert_eq!(out.matches("/87'/0'/0']xpub").count(), 3, "{out}");
}

/// The published test words `phrase` at `path`: (origin and xpub, bare xpub).
fn key_at(phrase: &str, path: &str) -> (String, String) {
    let secp = bitcoin::secp256k1::Secp256k1::new();
    let seed = bip39::Mnemonic::parse(phrase).unwrap().to_seed("");
    let master = Xpriv::new_master(bitcoin::NetworkKind::Main, &seed).unwrap();
    let path = DerivationPath::from_str(path).unwrap();
    let xpub = Xpub::from_priv(&secp, &master.derive_priv(&secp, &path).unwrap());
    let fp = master.fingerprint(&secp);
    (format!("[{fp}/{path}]{xpub}/<0;1>/*"), xpub.to_string())
}

/// In a sorted wallet an address does not tell which key lies at which path.
/// Where the xpubs tell it (their depth and last step), it is stated; where
/// they do not, no path is stated rather than perhaps the other key's.
#[test]
fn sorted_wallet_states_a_path_only_where_it_is_certain() {
    const B: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
    const C: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
    for (own, path_b, path_c, certain) in [
        ("m/87'/0'/0'", "m/87'/0'/5'", "m/87'/0'/7'", true),
        ("m/48'/0'/0'/2'", "m/48'/0'/5'/2'", "m/48'/0'/7'/2'", false),
    ] {
        let (a, _) = key_at(PHRASE, own);
        let (b, bare_b) = key_at(B, path_b);
        let (c, bare_c) = key_at(C, path_c);
        let desc = format!("wsh(sortedmulti(2,{a},{b},{c}))");
        let policy = strings(&bundle(&desc, "policy").0["md1"]);
        let mut args: Vec<String> = ["restore", "--network", "mainnet"]
            .map(String::from)
            .to_vec();
        for md1 in policy {
            args.extend(["--md1".to_string(), md1]);
        }
        let (keyed, err, code) = mnemonic(&args, "");
        assert_eq!(code, 0, "{err}");
        let address = shown(&keyed)[0];
        for keys in [[bare_b.clone(), bare_c.clone()], [bare_c, bare_b]] {
            let (out, err, code) = restore(&desc, own, &keys, &["--search-address", address]);
            assert_eq!(code, 0, "{err}");
            // The keys as the keyed card shows them, with the paths they have.
            for path in [path_b, path_c] {
                let path = path.trim_start_matches('m');
                let shown_key = |text: &str| -> Option<String> {
                    let at = text.find(&format!("{path}]"))?;
                    Some(text[at..].chars().take(path.len() + 112).collect())
                };
                let want = shown_key(&keyed).unwrap();
                assert_eq!(shown_key(&out), certain.then_some(want), "{keys:?}: {out}");
            }
        }
    }
}
