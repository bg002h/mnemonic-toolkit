//! Two keys of a wallet that give one public key (`md_codec::same_key`).
//!
//! Bitcoin Core judges. `fixtures/same_key/same_key_core.tsv` holds 400 random
//! wallets of the SeedHammer fork's `scripts/gen-same-key.py` (seed 1226), each
//! with the first pair of keys that Core found to give one public key at one
//! chain and address index. The fork's own rule is held to the same file.

use bitcoin::bip32::{ChildNumber, Xpub};
use bitcoin::secp256k1::Secp256k1;
use md_codec::Error;
use md_codec::encode::Descriptor;
use md_codec::origin_path::{OriginPath, PathDecl, PathDeclPaths};
use md_codec::same_key::{KeyAtSteps, Step, same_key_slots};
use md_codec::tag::Tag;
use md_codec::tlv::TlvSection;
use md_codec::tree::{Body, Node};
use md_codec::use_site_path::{Alternative, UseSitePath};
use std::str::FromStr;

/// The rows that Bitcoin Core judged, and whether they are the file of this test:
/// SAME_KEY_CORE names another one (scripts/gen-same-key.py makes it).
fn corpus() -> (String, bool) {
    match std::env::var_os("SAME_KEY_CORE") {
        Some(path) => (std::fs::read_to_string(path).expect("SAME_KEY_CORE"), false),
        None => (
            include_str!("fixtures/same_key/same_key_core.tsv").to_string(),
            true,
        ),
    }
}

/// The account key m/48'/1'/0'/2' of the published words "abandon ... about".
const X: &str = "tpubDFH9dgzveyD8zTbPUFuLrGmCydNvxehyNdUXKJAQN8x4aZ4j6UZqGfnqFrD4NqyaTVGKbvEW54tsvPTK2UoSbCC1PJY8iCNiwTL3RWZEheQ";

struct Row {
    card: bool,
    /// The first pair that gives one key.
    pair: Option<(u8, u8)>,
    /// Each key with the steps below it, as text.
    seats: Vec<(Xpub, String)>,
}

fn rows() -> Vec<Row> {
    corpus()
        .0
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            let pair = fields[1].split_once(',').map(|(a, b)| {
                let slot = |s: &str| s.parse().expect("a slot");
                (slot(a), slot(b))
            });
            let seats = fields[3..]
                .iter()
                .map(|seat| {
                    let (key, steps) = seat.split_once('/').unwrap_or((seat, ""));
                    (Xpub::from_str(key).expect("a key"), steps.to_string())
                })
                .collect();
            Row {
                card: fields[0] == "card",
                pair,
                seats,
            }
        })
        .collect()
}

fn payload(key: &Xpub) -> [u8; 65] {
    let mut out = [0; 65];
    out[..32].copy_from_slice(key.chain_code.as_ref());
    out[32..].copy_from_slice(&key.public_key.serialize());
    out
}

fn child(text: &str) -> (u32, bool) {
    let plain = text.trim_end_matches('h');
    (plain.parse().expect("a number"), plain != text)
}

fn seat((key, steps): &(Xpub, String)) -> KeyAtSteps {
    // A seat with no steps stands for <0;1>/* in this file.
    let steps = if steps.is_empty() { "<0;1>/*" } else { steps };
    let count = match steps.split_once('<') {
        Some((_, rest)) => rest.split('>').next().unwrap().split(';').count(),
        None => 1,
    };
    let chain = |n: usize| {
        let step = |text: &str| match text {
            "*" | "*h" => Step::Wildcard {
                hardened: text == "*h",
            },
            _ => {
                let one = text.trim_matches(['<', '>']).split(';').collect::<Vec<_>>();
                let (number, hardened) = child(one[n.min(one.len() - 1)]);
                Step::Child { number, hardened }
            }
        };
        steps.split('/').map(step).collect::<Vec<_>>()
    };
    KeyAtSteps::new(payload(key), (0..count).map(chain).collect())
}

fn use_site(steps: &str) -> UseSitePath {
    let multipath = steps.strip_prefix('<').map(|rest| {
        let alternatives = rest.split('>').next().unwrap().split(';');
        let one = |text| {
            let (value, hardened) = child(text);
            Alternative { value, hardened }
        };
        alternatives.map(one).collect()
    });
    UseSitePath {
        multipath,
        wildcard_hardened: steps.ends_with("*h"),
    }
}

/// `wsh(sortedmulti(2,...))` with these keys, as a card holds them.
fn card(seats: &[(Xpub, String)]) -> Descriptor {
    let n = seats.len() as u8;
    let mut tlv = TlvSection::new_empty();
    let keys = seats.iter().map(|(key, _)| payload(key));
    tlv.pubkeys = Some(
        (0..n)
            .zip(keys)
            .map(|(i, k)| (i, md_codec::AccountKey::with_unknown_parent(k)))
            .collect(),
    );
    let first = use_site(&seats[0].1);
    let own: Vec<(u8, UseSitePath)> = (0..n)
        .zip(seats.iter().map(|(_, steps)| use_site(steps)))
        .filter(|(_, path)| *path != first)
        .collect();
    tlv.use_site_path_overrides = (!own.is_empty()).then_some(own);
    Descriptor {
        n,
        path_decl: PathDecl {
            n,
            paths: PathDeclPaths::Shared(OriginPath { components: vec![] }),
        },
        use_site_path: first,
        tree: Node {
            tag: Tag::Wsh,
            body: Body::Children(vec![Node {
                tag: Tag::SortedMulti,
                body: Body::MultiKeys {
                    k: 2,
                    indices: (0..n).collect(),
                },
            }]),
        },
        tlv,
    }
}

#[test]
fn the_mint_check_and_bitcoin_core_agree_on_every_card() {
    let mut wrong = Vec::new();
    let mut seen = [0, 0];
    for (n, row) in rows().iter().enumerate().filter(|(_, r)| r.card) {
        let d = card(&row.seats);
        let got = match md_codec::validate::validate_no_duplicate_key_slots(&d) {
            Ok(()) => None,
            Err(Error::DuplicateKeySlots { a, b, n }) => {
                assert_eq!(usize::from(n), row.seats.len());
                Some((a, b))
            }
            Err(e) => panic!("row {n}: {e}"),
        };
        assert_eq!(same_key_slots(&d), row.pair, "row {n}");
        seen[usize::from(row.pair.is_some())] += 1;
        if got != row.pair {
            wrong.push(format!("row {n}: got {got:?}, Core says {:?}", row.pair));
        }
    }
    println!("cards without and with such a pair: {seen:?}");
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
    assert!(!corpus().1 || seen == [109, 131], "{seen:?}");
}

#[test]
fn the_rule_and_bitcoin_core_agree_on_every_wallet() {
    let mut seen = [0, 0];
    for (n, row) in rows().iter().enumerate() {
        let seats: Vec<KeyAtSteps> = row.seats.iter().map(seat).collect();
        let pair = (0..seats.len())
            .flat_map(|a| (a + 1..seats.len()).map(move |b| (a, b)))
            .find(|(a, b)| seats[*a].same_key_as(&seats[*b]))
            .map(|(a, b)| (a as u8, b as u8));
        assert_eq!(pair, row.pair, "row {n}");
        seen[usize::from(row.pair.is_some())] += 1;
        for (a, x) in seats.iter().enumerate() {
            for y in &seats[a..] {
                assert_eq!(x.same_key_as(y), y.same_key_as(x), "row {n}: no order");
            }
        }
    }
    println!("wallets without and with such a pair: {seen:?}");
    assert!(!corpus().1 || seen == [171, 229], "{seen:?}");
}

fn at(key: &Xpub, steps: &str) -> KeyAtSteps {
    seat(&(*key, steps.to_string()))
}

fn below(key: &Xpub, number: u32) -> Xpub {
    key.ckd_pub(
        &Secp256k1::verification_only(),
        ChildNumber::from_normal_idx(number).unwrap(),
    )
    .unwrap()
}

#[test]
fn one_person_with_several_keys_is_never_refused() {
    let x = Xpub::from_str(X).unwrap();
    for (a, b) in [
        ("<0;1>/*", "<2;3>/*"),
        ("0/*", "1/*"),
        // Each address holds both keys, but never one key twice.
        ("<0;1>/*", "<1;0>/*"),
    ] {
        assert!(!at(&x, a).same_key_as(&at(&x, b)), "{a} {b}");
    }
    assert!(!at(&x, "<0;1>/*").same_key_as(&at(&below(&x, 7), "<0;1>/*")));
    let of_x7 = at(&below(&x, 7), "*");
    assert!(!at(&x, "<0;1>/*").same_key_as(&of_x7));
    // The same key behind another chain code gives other children.
    let mut other = x;
    other.chain_code = below(&x, 7).chain_code;
    assert!(!at(&x, "<0;1>/*").same_key_as(&at(&other, "<0;1>/*")));
    assert!(!at(&below(&x, 5), "*").same_key_as(&{
        let mut upper = x;
        upper.chain_code = other.chain_code;
        at(&upper, "5/*")
    }));
}

/// Hardened steps are read as written: nobody can derive them from an xpub.
#[test]
fn a_hardened_step_is_compared_as_written() {
    let x = Xpub::from_str(X).unwrap();
    for (a, b, same) in [
        ("0h/*", "0h/*", true),
        ("0h/*", "0/*", false),
        ("*h", "*h", true),
        ("*h", "*", false),
        ("0h", "*h", true),
        ("0h", "*", false),
        // 2^31 and more is a hardened step in another spelling.
        ("2147483648/*", "0h/*", true),
        ("2147483648/*", "0/*", false),
        ("2147483648", "*", false),
    ] {
        assert_eq!(at(&x, a).same_key_as(&at(&x, b)), same, "{a} {b}");
        assert_eq!(at(&x, b).same_key_as(&at(&x, a)), same, "{b} {a}");
    }
    // From above, the hardened step says nothing: two keys.
    assert!(!at(&x, "5h/*").same_key_as(&at(&below(&x, 5), "*")));
}

/// One index must serve every step at which a wildcard meets a number.
#[test]
fn a_wildcard_meets_a_number_at_one_index_only() {
    let x = Xpub::from_str(X).unwrap();
    assert!(at(&x, "<0;1>").same_key_as(&at(&x, "*")));
    assert!(at(&x, "3/7").same_key_as(&at(&x, "<2;3>/*")));
    assert!(at(&x, "5/9").same_key_as(&at(&below(&x, 5), "*")));
    assert!(!at(&x, "4/9").same_key_as(&at(&below(&x, 5), "*")));
}

/// A key with no step at all is one of `X/*` at the index that its own header
/// names. Without that number nobody says so.
#[test]
fn a_key_without_steps_is_told_by_its_own_number() {
    let x = Xpub::from_str(X).unwrap();
    let bare = KeyAtSteps::new(payload(&below(&x, 5)), vec![vec![]]);
    let all = at(&x, "*");
    assert!(!all.same_key_as(&bare));
    assert!(all.same_key_as(&bare.clone().with_own_number(5)));
    assert!(bare.clone().with_own_number(5).same_key_as(&all));
    assert!(!all.same_key_as(&bare.clone().with_own_number(6)));
    assert!(!all.same_key_as(&bare.clone().with_own_number(5 + (1 << 31))));
    assert!(at(&x, "<4;5>").same_key_as(&bare));
}

/// A card that records no origin is judged too: `md decode` shows such a card.
#[test]
fn a_card_without_origins_is_judged() {
    let x = Xpub::from_str(X).unwrap();
    let mut d = card(&[(x, "<0;5>/*".into()), (below(&x, 5), "*".into())]);
    d.tree.tag = Tag::Sh; // no standard path: its origins are missing
    assert!(md_codec::canonicalize::expand_per_at_n(&d).is_err());
    assert_eq!(same_key_slots(&d), Some((0, 1)));
    d.tlv.pubkeys = None;
    assert_eq!(same_key_slots(&d), None);
}
