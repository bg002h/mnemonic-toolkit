//! Step 1 rows of the key card tie. The vectors were not made by md-codec.

use super::{compute_wallet_tie, preimage};
use crate::encode::Descriptor;
use crate::error::Error;
use crate::nums::NUMS_H_POINT_X_ONLY_HEX;
use crate::origin_path::{OriginPath, PathComponent, PathDecl, PathDeclPaths};
use crate::tag::Tag;
use crate::tlv::TlvSection;
use crate::tree::{Body, InternalKey, Node};
use crate::use_site_path::{Alternative, UseSitePath};
use bitcoin::Network;
use bitcoin::bip32::Xpub;
use bitcoin::hashes::{Hash, sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

const VECTORS: &str = include_str!("../../tests/vectors/tie-vectors-mk1-v0_4.tsv");

const WSH_SORTED: &str = "wsh(sortedmulti(2,@0/<0;1>/*,@1/<0;1>/*,@2/<0;1>/*))";
const WSH_MULTI: &str = "wsh(multi(2,@0/<0;1>/*,@1/<0;1>/*,@2/<0;1>/*))";
const ORDERS: [&str; 6] = ["ABC", "ACB", "BAC", "BCA", "CAB", "CBA"];

/// The `# key <letter> <tpub>` lines at the head of the vectors file.
fn keys() -> BTreeMap<char, String> {
    VECTORS
        .lines()
        .filter_map(|l| l.strip_prefix("# key "))
        .map(|l| {
            let (letter, xpub) = l.split_once(' ').unwrap();
            (letter.chars().next().unwrap(), xpub.to_string())
        })
        .collect()
}

fn key_bytes(xpub: &str) -> [u8; 65] {
    let x = Xpub::from_str(xpub).unwrap();
    let mut out = [0u8; 65];
    out[..32].copy_from_slice(x.chain_code.as_bytes());
    out[32..].copy_from_slice(&x.public_key.serialize());
    out
}

/// A reader for the template syntax of the vectors file.
struct Parser<'a> {
    s: &'a str,
    paths: BTreeMap<u8, UseSitePath>,
}

impl Parser<'_> {
    fn eat(&mut self, p: &str) -> bool {
        match self.s.strip_prefix(p) {
            Some(rest) => {
                self.s = rest;
                true
            }
            None => false,
        }
    }

    fn expect(&mut self, p: &str) {
        assert!(self.eat(p), "expected {p} at {}", self.s);
    }

    fn number(&mut self) -> u32 {
        let end = self.s.find(|c: char| !c.is_ascii_digit()).unwrap();
        let (n, rest) = self.s.split_at(end);
        self.s = rest;
        n.parse().unwrap()
    }

    fn key(&mut self) -> u8 {
        self.expect("@");
        let idx = self.number() as u8;
        let mut multipath = None;
        if self.eat("/<") {
            let mut alts = Vec::new();
            loop {
                let value = self.number();
                let hardened = self.eat("'");
                alts.push(Alternative { hardened, value });
                if !self.eat(";") {
                    break;
                }
            }
            self.expect(">");
            multipath = Some(alts);
        }
        self.expect("/*");
        let path = UseSitePath {
            multipath,
            wildcard_hardened: self.eat("'"),
        };
        assert_eq!(self.paths.entry(idx).or_insert_with(|| path.clone()), &path);
        idx
    }

    fn node(&mut self) -> Node {
        if self.eat("{") {
            let l = self.node();
            self.expect(",");
            let r = self.node();
            self.expect("}");
            return node(Tag::TapTree, Body::Children(vec![l, r]));
        }
        if self.eat("v:") {
            let inner = self.node();
            return node(Tag::Verify, Body::Children(vec![inner]));
        }
        let open = self.s.find('(').unwrap();
        let name = &self.s[..open];
        self.s = &self.s[open + 1..];
        let out = match name {
            "wsh" => node(Tag::Wsh, Body::Children(vec![self.node()])),
            "sh" => node(Tag::Sh, Body::Children(vec![self.node()])),
            "wpkh" => node(Tag::Wpkh, Body::KeyArg { index: self.key() }),
            "pkh" => node(Tag::PkH, Body::KeyArg { index: self.key() }),
            "pk" => node(Tag::PkK, Body::KeyArg { index: self.key() }),
            "older" => node(Tag::Older, Body::Timelock(self.number())),
            "or_d" | "and_v" => {
                let l = self.node();
                self.expect(",");
                let r = self.node();
                let tag = if name == "or_d" { Tag::OrD } else { Tag::AndV };
                node(tag, Body::Children(vec![l, r]))
            }
            "multi" | "sortedmulti" | "multi_a" | "sortedmulti_a" => {
                let tag = match name {
                    "multi" => Tag::Multi,
                    "sortedmulti" => Tag::SortedMulti,
                    "multi_a" => Tag::MultiA,
                    _ => Tag::SortedMultiA,
                };
                let k = self.number() as u8;
                let mut indices = Vec::new();
                while self.eat(",") {
                    indices.push(self.key());
                }
                node(tag, Body::MultiKeys { k, indices })
            }
            "tr" => {
                let internal_key = if self.eat(NUMS_H_POINT_X_ONLY_HEX) {
                    InternalKey::NumsPoint
                } else if self.eat("UNSPENDABLE(liana)") {
                    InternalKey::LianaUnspendable
                } else {
                    InternalKey::Slot(self.key())
                };
                let tree = self.eat(",").then(|| Box::new(self.node()));
                node(Tag::Tr, Body::Tr { internal_key, tree })
            }
            other => panic!("unknown fragment {other}"),
        };
        self.expect(")");
        out
    }
}

fn node(tag: Tag, body: Body) -> Node {
    Node { tag, body }
}

fn origin(values: &[u32]) -> OriginPath {
    OriginPath {
        components: values
            .iter()
            .map(|&value| PathComponent {
                hardened: true,
                value,
            })
            .collect(),
    }
}

/// The policy of `template` with the lettered keys in `@0`, `@1`, ...
fn policy(template: &str, letters: &str) -> Descriptor {
    let keys = keys();
    let xpubs: Vec<&str> = letters.chars().map(|c| keys[&c].as_str()).collect();
    policy_of(template, &xpubs)
}

/// The policy of `template` with `xpubs` in `@0`, `@1`, ...
fn policy_of(template: &str, xpubs: &[&str]) -> Descriptor {
    let mut p = Parser {
        s: template,
        paths: BTreeMap::new(),
    };
    let mut tree = p.node();
    assert!(p.s.is_empty(), "left over: {}", p.s);
    // A top-level `pkh` is `Tag::Pkh`; inside a script it is `Tag::PkH`.
    if tree.tag == Tag::PkH {
        tree.tag = Tag::Pkh;
    }
    let n = u8::try_from(xpubs.len()).unwrap();
    assert_eq!(p.paths.len(), xpubs.len());
    let baseline = p.paths[&0].clone();
    let overrides: Vec<(u8, UseSitePath)> = p
        .paths
        .into_iter()
        .filter(|(_, path)| *path != baseline)
        .collect();
    let mut tlv = TlvSection::new_empty();
    tlv.pubkeys = Some(
        xpubs
            .iter()
            .enumerate()
            .map(|(i, x)| (i as u8, key_bytes(x)))
            .map(|(i, k)| (i, crate::AccountKey::with_unknown_parent(k)))
            .collect(),
    );
    tlv.use_site_path_overrides = (!overrides.is_empty()).then_some(overrides);
    Descriptor {
        n,
        path_decl: PathDecl {
            n,
            paths: PathDeclPaths::Shared(origin(&[48, 1, 0, 2])),
        },
        use_site_path: baseline,
        tree,
        tlv,
    }
}

fn tie(template: &str, letters: &str) -> String {
    hex(&compute_wallet_tie(&policy(template, letters)).unwrap())
}

fn hex(b: &[u8]) -> String {
    use bitcoin::hex::DisplayHex;
    b.to_lower_hex_string()
}

fn first_address(d: &Descriptor) -> String {
    d.derive_address(0, 0, Network::Testnet)
        .unwrap()
        .assume_checked()
        .to_string()
}

#[test]
fn tie_vectors() {
    assert_eq!(tie(WSH_SORTED, "ABC"), "7cb27ebf");
    assert_eq!(tie(WSH_SORTED, "ABD"), "4bb3aabd");
    assert_eq!(tie(WSH_SORTED, "ACD"), "4ecb83de");
}

#[test]
fn tie_same_in_any_key_order() {
    for order in ORDERS {
        assert_eq!(tie(WSH_SORTED, order), "7cb27ebf", "{order}");
    }
}

#[test]
fn tie_differs_by_order_in_multi() {
    let ties: BTreeSet<String> = ORDERS.iter().map(|o| tie(WSH_MULTI, o)).collect();
    assert_eq!(ties.len(), 6, "{ties:?}");
    assert!(!ties.contains("7cb27ebf"), "{ties:?}");
}

#[test]
fn tie_ignores_fingerprint_path_text_and_network() {
    let plain = policy(WSH_SORTED, "ABC");
    let expect = |d: &Descriptor, what: &str| {
        assert_eq!(hex(&compute_wallet_tie(d).unwrap()), "7cb27ebf", "{what}");
    };
    expect(&plain, "without fingerprints");

    let mut d = plain.clone();
    d.tlv.fingerprints = Some(vec![(0, [1; 4]), (1, [2; 4]), (2, [3; 4])]);
    expect(&d, "with fingerprints");

    let mut d = plain.clone();
    d.path_decl.paths = PathDeclPaths::Divergent(vec![
        origin(&[48, 1, 0, 2]),
        origin(&[84, 0, 7]),
        origin(&[45]),
    ]);
    d.tlv.origin_path_overrides = Some(vec![(1, origin(&[87, 1, 3]))]);
    expect(&d, "with explicit paths");

    let mut d = plain.clone();
    d.path_decl.paths = PathDeclPaths::Shared(origin(&[]));
    expect(&d, "without a written path");

    // The same keys as mainnet `xpub` text.
    let mut d = plain;
    let keys = keys();
    d.tlv.pubkeys = Some(
        "ABC"
            .chars()
            .enumerate()
            .map(|(i, c)| {
                let mut x = Xpub::from_str(&keys[&c]).unwrap();
                x.network = bitcoin::NetworkKind::Main;
                let text = x.to_string();
                assert!(text.starts_with("xpub"), "{text}");
                (i as u8, key_bytes(&text))
            })
            .map(|(i, k)| (i, crate::AccountKey::with_unknown_parent(k)))
            .collect(),
    );
    expect(&d, "as xpub");
}

#[test]
fn tie_other_scripts() {
    for (template, letters, expected) in [
        ("wpkh(@0/<0;1>/*)", "A", "d0a4532c"),
        ("sh(wpkh(@0/<0;1>/*))", "A", "8772a65f"),
        ("pkh(@0/<0;1>/*)", "A", "3cf5525d"),
        ("tr(@0/<0;1>/*)", "A", "4e6676a8"),
        (
            "tr(@0/<0;1>/*,{pk(@1/<0;1>/*),sortedmulti_a(2,@2/<0;1>/*,@3/<0;1>/*)})",
            "ABCD",
            "486a71b4",
        ),
        (
            "sh(wsh(sortedmulti(2,@0/<0;1>/*,@1/<0;1>/*,@2/<0;1>/*)))",
            "ABC",
            "33fb07ce",
        ),
    ] {
        assert_eq!(tie(template, letters), expected, "{template}");
    }
}

#[test]
fn tie_sorted_is_not_multi() {
    let multi = policy(WSH_MULTI, "ACB");
    let sorted = policy(WSH_SORTED, "ABC");
    assert_eq!(first_address(&multi), first_address(&sorted));
    assert_eq!(tie(WSH_MULTI, "ACB"), "c1571a22");
    assert_eq!(tie(WSH_SORTED, "ABC"), "7cb27ebf");
}

#[test]
fn tie_change_path() {
    assert_eq!(tie(WSH_SORTED, "ABC"), "7cb27ebf");
    assert_eq!(
        tie(&WSH_SORTED.replace("<0;1>", "<0;2>"), "ABC"),
        "ab4426ec"
    );
}

#[test]
fn tie_one_key_sorted_or_not() {
    assert_eq!(tie("wsh(sortedmulti(1,@0/<0;1>/*))", "A"), "21cbaa43");
    assert_eq!(tie("wsh(multi(1,@0/<0;1>/*))", "A"), "21cbaa43");
}

#[test]
fn tie_twins_exchanged() {
    let tr = |first: &str, second: &str| {
        format!(
            "tr({NUMS_H_POINT_X_ONLY_HEX},{{{{{first}(2,@0/<0;1>/*,@1/<0;1>/*),\
             pk(@2/<0;1>/*)}},{second}(2,@0/<0;1>/*,@1/<0;1>/*)}})"
        )
    };
    assert_eq!(tie(&tr("sortedmulti_a", "multi_a"), "ABC"), "8e5ea073");
    assert_eq!(tie(&tr("multi_a", "sortedmulti_a"), "ABC"), "eff3a1d7");
}

#[test]
fn tie_liana_key_follows_leaf_order() {
    let t = "tr(UNSPENDABLE(liana),{pk(@0/<0;1>/*),pk(@1/<0;1>/*)})";
    assert_eq!(tie(t, "AB"), "7a399b78");
    assert_eq!(tie(t, "BA"), "585e977b");
}

#[test]
fn tie_liana_key_in_a_place() {
    let mark = "tr(UNSPENDABLE(liana),multi_a(2,@0/<0;1>/*,@1/<0;1>/*,@2/<0;1>/*))";
    let place = "tr(@0/<0;1>/*,multi_a(2,@1/<0;1>/*,@2/<0;1>/*,@3/<0;1>/*))";
    assert_eq!(tie(mark, "ABC"), "2b32a5ea");
    assert_eq!(tie(place, "LABC"), "2b32a5ea");
}

#[test]
fn tie_liana_key_in_a_place_leaves_exchanged() {
    let leaves = "tr(@0/<0;1>/*,{pk(@1/<0;1>/*),pk(@2/<0;1>/*)})";
    assert_eq!(tie(leaves, "MAB"), "7a399b78");
    assert_eq!(tie(leaves, "MBA"), "7a399b78");
    let sorted = "tr(@0/<0;1>/*,sortedmulti_a(2,@1/<0;1>/*,@2/<0;1>/*,@3/<0;1>/*))";
    assert_eq!(tie(sorted, "LABC"), "5969f28b");
    assert_eq!(tie(sorted, "LCBA"), "5969f28b");
    // The NUMS point as public key, under another chain code than Liana's.
    assert_eq!(tie(leaves, "NAB"), "7168d417");
}

#[test]
fn tie_vector_file() {
    let mut rows = 0;
    let mut wallets = BTreeMap::new();
    let mut hashed = BTreeSet::new();
    let mut ties = BTreeSet::new();
    for line in VECTORS.lines().filter(|l| !l.starts_with('#')).skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        let [wallet, template, letters, expected, bytes] = f[..] else {
            panic!("columns: {line}");
        };
        let d = policy(template, letters);
        assert_eq!(hex(&preimage(&d).unwrap()), bytes, "{line}");
        assert_eq!(hex(&compute_wallet_tie(&d).unwrap()), expected, "{line}");
        let digest = sha256::Hash::hash(&preimage(&d).unwrap());
        assert_eq!(hex(&digest[..4]), expected, "{line}");
        assert_eq!(*wallets.entry(wallet).or_insert(expected), expected);
        hashed.insert(bytes);
        ties.insert(expected);
        rows += 1;
    }
    assert_eq!(rows, 40);
    assert_eq!((wallets.len(), hashed.len(), ties.len()), (33, 33, 33));
}

#[test]
fn tie_needs_every_key() {
    let mut d = policy(WSH_SORTED, "ABC");
    d.tlv.pubkeys.as_mut().unwrap().remove(2);
    assert_eq!(
        compute_wallet_tie(&d),
        Err(Error::WalletTieKeysMissing { idx: 2 })
    );
    // A missing key is reported before a wallet without an address.
    d.use_site_path.wildcard_hardened = true;
    assert_eq!(
        compute_wallet_tie(&d),
        Err(Error::WalletTieKeysMissing { idx: 2 })
    );
    d.tlv.pubkeys = None;
    assert_eq!(
        compute_wallet_tie(&d),
        Err(Error::WalletTieKeysMissing { idx: 0 })
    );
}

#[test]
fn tie_no_first_address() {
    for template in [
        "wpkh(@0/<0;1>/*')",
        "wpkh(@0/<0';1'>/*)",
        "wpkh(@0/<0;1'>/*)",
    ] {
        assert_eq!(
            compute_wallet_tie(&policy(template, "A")),
            Err(Error::WalletTieNoAddress),
            "{template}"
        );
    }
    // A tree with no script: `sortedmulti` below another fragment. Sorting it
    // out for the hash must not make it one that has a script.
    let nested = "wsh(or_d(sortedmulti(1,@0/<0;1>/*,@1/<0;1>/*),pk(@2/<0;1>/*)))";
    assert_eq!(
        compute_wallet_tie(&policy(nested, "ABC")),
        Err(Error::WalletTieNoAddress)
    );
}

/// Bare `sh` takes 15 keys at most (one push of 520 bytes). A hand-built
/// policy with more has no address, and gets an error, not a panic.
#[test]
fn tie_too_many_keys_under_sh() {
    use bitcoin::bip32::ChildNumber;
    let a = Xpub::from_str(&keys()[&'A']).unwrap();
    let secp = bitcoin::secp256k1::Secp256k1::verification_only();
    let xpubs: Vec<String> = (0..20)
        .map(|index| {
            let step = [ChildNumber::Normal { index }];
            a.derive_pub(&secp, &step).unwrap().to_string()
        })
        .collect();
    let policy_with = |n: usize| {
        let places: Vec<String> = (0..n).map(|i| format!("@{i}/<0;1>/*")).collect();
        let xpubs: Vec<&str> = xpubs[..n].iter().map(String::as_str).collect();
        policy_of(&format!("sh(sortedmulti(2,{}))", places.join(",")), &xpubs)
    };
    assert!(compute_wallet_tie(&policy_with(15)).is_ok());
    for n in 16..=20 {
        let d = policy_with(n);
        assert_eq!(compute_wallet_tie(&d), Err(Error::WalletTieNoAddress));
        assert!(matches!(
            d.derive_address(0, 0, Network::Bitcoin),
            Err(Error::AddressDerivationFailed { .. })
        ));
    }
}

/// The rule "all keys are one derived key" holds for each alternative alone.
/// `A/<0;1>` and `A/<0;2>` are one key in the first and two in the second.
#[test]
fn tie_one_derived_key_in_one_alternative() {
    let two = |name: &str| format!("wsh({name}(2,@0/<0;1>/*,@1/<0;2>/*))");
    let hashed = |name: &str| preimage(&policy(&two(name), "AA")).unwrap();
    let (sorted, multi) = (hashed("sortedmulti"), hashed("multi"));
    // 14 + 1, then a length byte and 34 bytes of script for each alternative.
    assert_eq!(sorted[..50], multi[..50], "receive: one key, index 0");
    assert_ne!(sorted[50..85], multi[50..85], "change: two keys, index 1");
}

/// Only the NUMS point itself is left out of `K`. The key with the same x and
/// the other parity is another public key.
#[test]
fn tie_hashes_a_key_of_the_other_parity() {
    let leaves = "tr(@0/<0;1>/*,{pk(@1/<0;1>/*),pk(@2/<0;1>/*)})";
    let mut d = policy(leaves, "NAB");
    let count = |d: &Descriptor| preimage(d).unwrap()[85];
    assert_eq!(count(&d), 2);
    d.tlv.pubkeys.as_mut().unwrap()[0].1.key[32] = 3;
    assert_eq!(count(&d), 3);
}
