//! What a version 1 reader refuses although a pre-release one read it, and what
//! its refusals say: a depth-0 or depth-1 card that breaks the key rules (D2), a
//! string without content (D3), a key that was not made at the path (M8), a bad
//! character (M9, N14).

use std::str::FromStr;

use bitcoin::bip32::{ChainCode, ChildNumber, DerivationPath, Fingerprint, Xpub};
use bitcoin::secp256k1::{PublicKey, Secp256k1, SecretKey};
use mk_codec::string_layer::StringLayerHeader;
use mk_codec::string_layer::bch::{bytes_to_5bit, encode_5bit_to_string};
use mk_codec::{Error, KeyCard, decode, encode};

const ROOT: &str = "tpubD6NzVbkrYhZ4WMCcYXEgDrM1AFATSGmrFyMnA2Dgx1Y551VueaE3iemHhQW6MaZfCm67ek9JkvZboSbAjuvGk7foa2PinzkrKyRnxyLHWQ2";

/// Written by hand, `encode` refuses all three: a depth-0 key with a parent, a
/// depth-0 key under a foreign fingerprint, a depth-1 key under a foreign one.
const BAD_KEYS: [([&str; 2], &str); 3] = [
    (
        [
            "mk1pp5g74pqpgqaatd7allqqpp4sl8szqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqnehen8uw85a00snv0p5tec",
            "mk1pp5g74ppl8wthtz45p3ftn58pvrs9xlumvkuu2xet8egzkcklqte3g3atwxqjkhhmks8n4h2y",
        ],
        "depth-0 key has parent fingerprint 01010101; BIP 32 requires 00000000 for a master key",
    ),
    (
        [
            "mk1ppalykpqpcqaatd7al02m0h0lcqqgdv8euqqqqqqqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqsywnv2n379zt8gp6p",
            "mk1ppalykpp0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vwljtw2gncxku9m6h3gge",
        ],
        "origin fingerprint deadbeef is not the depth-0 key's own fingerprint 751e76e8",
    ),
    (
        [
            "mk1ppx85tpqpcqaatd7al02m0h0lcqsqpp4sl8h28nkaq2rw39uktvh6uenflm3rxqw9jllmjktc059yn75stew08xve94t28j5lwtdxfrv9s8v",
            "mk1ppx85tppqgx00lerqaq42pmr6f79l0erqcejj2g8umwpudmkpn4h093lwzzekv0gh68qj5srwxcn63f4y",
        ],
        "origin fingerprint deadbeef is not the depth-1 key's parent fingerprint 751e76e8; at depth 1 the parent is the master",
    ),
];

#[test]
fn d2_a_card_that_breaks_the_key_rules_is_refused() {
    for (strings, text) in BAD_KEYS {
        assert_eq!(decode(&strings).unwrap_err().to_string(), text);
    }
}

/// The bytes of a card and the card itself pass or fail together.
#[test]
fn d2_the_canonical_bytes_of_such_a_card_do_not_exist() {
    let mut xpub = Xpub::from_str(ROOT).unwrap();
    xpub.parent_fingerprint = Fingerprint::from([1; 4]);
    let card = KeyCard::new(vec![], None, DerivationPath::master(), xpub);
    assert!(card.validate().is_err());
    assert!(matches!(
        card.canonical_payload_bytes(),
        Err(Error::MasterParentFingerprintNonzero { .. })
    ));
}

/// Pseudo-random numbers, the same in every run (xorshift64).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn bytes<const N: usize>(&mut self) -> [u8; N] {
        std::array::from_fn(|_| (self.next() >> 32) as u8)
    }
}

/// A card that `encode` takes: any key, a standard or a chosen path of 0 to 10
/// steps, 0 to 5 wallets, with and without a fingerprint.
fn random_card(r: &mut Rng) -> KeyCard {
    let steps = r.below(11);
    let path: DerivationPath = if r.below(3) == 0 {
        let table = mk_codec::bytecode::STANDARD_PATHS;
        DerivationPath::from_str(table[r.below(table.len())].1).unwrap()
    } else {
        (0..steps)
            .map(|_| {
                let index = (r.next() as u32 >> r.below(32)) & 0x7fff_ffff;
                if r.below(2) == 0 {
                    ChildNumber::Normal { index }
                } else {
                    ChildNumber::Hardened { index }
                }
            })
            .collect()
    };
    let depth = path.len() as u8;
    let secret = loop {
        if let Ok(k) = SecretKey::from_slice(&r.bytes::<32>()) {
            break k;
        }
    };
    let mut xpub = Xpub::from_str(ROOT).unwrap();
    if r.below(2) == 0 {
        xpub.network = bitcoin::NetworkKind::Main;
    }
    xpub.depth = depth;
    xpub.child_number = path
        .into_iter()
        .last()
        .copied()
        .unwrap_or(ChildNumber::Normal { index: 0 });
    xpub.parent_fingerprint = Fingerprint::from(if depth == 0 { [0; 4] } else { r.bytes() });
    xpub.chain_code = ChainCode::from(r.bytes::<32>());
    xpub.public_key = PublicKey::from_secret_key(&Secp256k1::new(), &secret);
    let fingerprint = (r.below(4) != 0).then(|| match depth {
        0 => xpub.fingerprint(),
        1 => xpub.parent_fingerprint,
        _ => Fingerprint::from(r.bytes()),
    });
    let mut ties: Vec<[u8; 4]> = (0..r.below(6)).map(|_| r.bytes()).collect();
    ties.sort();
    ties.dedup();
    KeyCard::new(ties, fingerprint, path, xpub)
}

/// One string of a set, with a set id of its own choosing.
fn string(total: u8, index: u8, fragment: &[u8]) -> String {
    let header = StringLayerHeader::Chunked {
        version: 1,
        chunk_set_id: 7,
        total_chunks: total,
        chunk_index: index,
    };
    let mut symbols = header.to_5bit_symbols();
    symbols.extend(bytes_to_5bit(fragment));
    encode_5bit_to_string(&symbols).unwrap()
}

/// The content of a card and its 4-byte hash, cut at `cuts`.
fn divided(card: &KeyCard, cuts: &[usize]) -> Vec<String> {
    use bitcoin::hashes::{Hash, sha256};
    let mut stream = card.canonical_payload_bytes().unwrap();
    let hash = sha256::Hash::hash(&stream).to_byte_array();
    stream.extend_from_slice(&hash[..4]);
    let mut ends = cuts.to_vec();
    ends.push(stream.len());
    let mut from = 0;
    let total = ends.len() as u8;
    ends.iter()
        .enumerate()
        .map(|(i, &end)| {
            let s = string(total, i as u8, &stream[from..end]);
            from = end;
            s
        })
        .collect()
}

fn read(strings: &[String]) -> Result<KeyCard, Error> {
    decode(&strings.iter().map(String::as_str).collect::<Vec<_>>())
}

/// Every card that the encoder writes reads back as it was, also when its
/// content is divided into strings in another way.
#[test]
fn d1_d2_d3_what_the_encoder_writes_reads_back() {
    let mut r = Rng(0x6d6b_3131_3232_3543);
    let (mut roots, mut table, mut own) = (0, 0, 0);
    for i in 0..2000 {
        let card = random_card(&mut r);
        assert_eq!(read(&encode(&card).unwrap()).unwrap(), card, "card {i}");
        match card.origin_path.len() {
            0 => roots += 1,
            _ if mk_codec::bytecode::STANDARD_PATHS
                .iter()
                .any(|(_, p)| DerivationPath::from_str(p).unwrap() == card.origin_path) =>
            {
                table += 1
            }
            _ => own += 1,
        }
        // 1 to 53 bytes in each string, at most 32 strings.
        let len = card.canonical_payload_bytes().unwrap().len() + 4;
        let mut cuts = Vec::new();
        let mut at = 0;
        while len - at > 53 {
            at += 12 + r.below(42);
            cuts.push(at);
        }
        assert_eq!(
            read(&divided(&card, &cuts)).unwrap(),
            card,
            "card {i}: {cuts:?}"
        );
    }
    assert!(
        roots > 50 && table > 300 && own > 500,
        "{roots} {table} {own}"
    );
}

/// A string that carries nothing is refused, first, last or between.
#[test]
fn d3_a_string_without_content_is_refused() {
    let card = random_card(&mut Rng(7));
    let len = card.canonical_payload_bytes().unwrap().len() + 4;
    assert_eq!(read(&divided(&card, &[40, 80])).unwrap(), card);
    for cuts in [[0, 50, 80], [50, 50, 80], [40, 80, len]] {
        let e = read(&divided(&card, &cuts)).unwrap_err();
        assert!(
            matches!(e, Error::ChunkedHeaderMalformed(_)),
            "{cuts:?}: {e}"
        );
        assert!(
            e.to_string().contains("carries no content"),
            "{cuts:?}: {e}"
        );
    }
}

#[test]
fn a_bad_character_is_shown_safely_and_counted_from_1() {
    for (e, text) in [
        (
            Error::InvalidChar {
                ch: 'b',
                position: 2,
            },
            "invalid character b at position 3, counted from 1 after mk1",
        ),
        (
            Error::InvalidChar {
                ch: '\u{1b}',
                position: 26,
            },
            "invalid character \\u{1b} at position 27, counted from 1 after mk1",
        ),
    ] {
        assert_eq!(e.to_string(), text);
    }
}

#[test]
fn a_key_that_was_not_made_at_the_path_is_said_so() {
    let mut xpub = Xpub::from_str(ROOT).unwrap();
    xpub.depth = 3;
    xpub.child_number = ChildNumber::Hardened { index: 0 };
    let refused = |path: &str| {
        let path = DerivationPath::from_str(path).unwrap();
        encode(&KeyCard::new(vec![], None, path, xpub))
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        refused("m/84/1/0"),
        "xpub origin-path mismatch: the key was not made at this path. The key is at depth 3 and \
         its last step is 0h; the path has depth 3 and its last step is 0"
    );
    assert_eq!(
        refused("m"),
        "xpub origin-path mismatch: the key was not made at this path. The key is at depth 3 and \
         its last step is 0h; the path has no steps"
    );
}

/// Another program matches the name of an error, not the English sentence.
#[test]
fn m6_every_negative_vector_names_its_error() {
    let doc: serde_json::Value = serde_json::from_str(mk_codec::test_vectors::V0_1_JSON).unwrap();
    let mut names = std::collections::BTreeSet::new();
    for v in doc["vectors"].as_array().unwrap() {
        let name = &v["expected_error_name"];
        let Some(strings) = v["input"]["strings"].as_array() else {
            assert!(name.is_null(), "{}", v["name"]);
            continue;
        };
        let refs: Vec<&str> = strings.iter().map(|s| s.as_str().unwrap()).collect();
        assert_eq!(decode(&refs).unwrap_err().name(), name, "{}", v["name"]);
        names.insert(v["name"].as_str().unwrap());
    }
    for new in [
        "N27_table_path_written_out",
        "N28_needless_leb128_byte",
        "N29_string_without_content",
        "N30_depth0_parent_fingerprint",
        "N31_depth0_foreign_fingerprint",
        "N32_depth1_foreign_fingerprint",
        "N33_needless_zero_symbol",
    ] {
        assert!(names.contains(new), "{new}");
    }
}

/// A reader that leaves out one rule must read the vector of that rule, or the
/// vector proves nothing: without its needless byte N28 is a card.
#[test]
fn n28_breaks_no_other_rule() {
    use mk_codec::string_layer::{bch, decode_string};
    let doc: serde_json::Value = serde_json::from_str(mk_codec::test_vectors::V0_1_JSON).unwrap();
    let vectors = doc["vectors"].as_array().unwrap();
    let n28 = vectors
        .iter()
        .find(|v| v["name"] == "N28_needless_leb128_byte")
        .unwrap();
    let mut content = Vec::new();
    for s in n28["input"]["strings"].as_array().unwrap() {
        let d = decode_string(s.as_str().unwrap()).unwrap();
        let (_, used) = StringLayerHeader::from_5bit_symbols(d.data()).unwrap();
        content.extend(bch::five_bit_to_bytes(&d.data()[used..]).unwrap());
    }
    content.truncate(content.len() - 4); // the hash over the whole card
    // fe, the number of steps, then 0 in two bytes.
    let written = |w: &[u8]| w[0] == 0xfe && w[2..] == [0x80, 0x00];
    let path = content.windows(4).position(written).unwrap();
    content.remove(path + 2);
    mk_codec::bytecode::decode_bytecode(&content).unwrap();
}
