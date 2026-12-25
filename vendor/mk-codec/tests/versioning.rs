//! The one version rule for `mk1` (`SPEC_versioning_v0_1`): the pinned vector
//! file, the strings that do not change, and the BIP draft's two sentences.
//! The vector rows themselves run in `mk-cli/tests/versioning.rs`, which also
//! sees `mk repair`.

use serde_json::Value;
use sha2::{Digest, Sha256};

const VECTORS: &str = include_str!("../../../testdata/version-rule.tsv");
const CORPUS: &str = include_str!("../src/test_vectors/v0.1.json");
const BIP: &str = include_str!("../../../bip/bip-mnemonic-key.mediawiki");

#[test]
fn versioning_vector_file_is_the_pinned_one() {
    let digest = Sha256::digest(VECTORS.as_bytes());
    assert_eq!(
        digest.as_slice(),
        hex::decode("c57066b2784f7f5e2d212a0816de55df3f4da6f681c06b0cf67db6ca0f58e34f").unwrap()
    );
    for (format, rows) in [
        ("md1", 122),
        ("mr1", 114),
        ("mk1", 120),
        ("mt1", 65),
        ("ms1", 57),
    ] {
        let found = VECTORS
            .lines()
            .filter(|l| !l.starts_with('#') && l.split('\t').nth(1) == Some(format))
            .count();
        assert_eq!(found, rows, "{format}");
    }
}

/// The strings of a card, decoded and written again with the set id they
/// carry, are the same strings (R12).
fn written_again(strings: &[&str]) -> Vec<String> {
    let card = mk_codec::decode(strings).unwrap();
    let first = mk_codec::string_layer::decode_string(strings[0]).unwrap();
    let (header, _) =
        mk_codec::string_layer::StringLayerHeader::from_5bit_symbols(first.data()).unwrap();
    match header {
        mk_codec::string_layer::StringLayerHeader::Chunked { chunk_set_id, .. } => {
            mk_codec::encode_with_chunk_set_id(&card, chunk_set_id).unwrap()
        }
        _ => mk_codec::encode(&card).unwrap(),
    }
}

#[test]
fn versioning_mk_strings_unchanged() {
    let corpus: Value = serde_json::from_str(CORPUS).unwrap();
    let mut sets: Vec<Vec<String>> = corpus["vectors"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v["expected_error"].is_null())
        .map(|v| {
            v["expected"]["strings"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| s.as_str().unwrap().to_string())
                .collect()
        })
        .collect();
    assert!(!sets.is_empty());
    let shared = VECTORS
        .lines()
        .find(|l| l.starts_with("mk1-ok-set\t"))
        .unwrap();
    sets.push(
        shared
            .split('\t')
            .nth(3)
            .unwrap()
            .split(',')
            .map(str::to_string)
            .collect(),
    );
    for set in sets {
        let refs: Vec<&str> = set.iter().map(String::as_str).collect();
        assert_eq!(written_again(&refs), set);
    }
}

#[test]
fn versioning_mk_bip_text() {
    for sentence in [
        "The version in the string header and the version in the content MUST be the same number.",
        "<code>[version:5][fingerprint:1][tie:1][reserved:1]</code>",
        "A reader MUST refuse reserved bits that are not 0.",
    ] {
        assert!(BIP.contains(sentence), "{sentence}");
    }
}

/// R16: every string's version is read before any string's other fields.
#[test]
fn versioning_mk_every_version_before_any_field() {
    use mk_codec::string_layer::bch::{bytes_to_5bit, encode_5bit_to_string};
    // Version 1, string type 2: a bad field in the first string.
    let mut data = vec![1u8, 2];
    data.extend(bytes_to_5bit(&[0u8; 8]));
    let bad_type = encode_5bit_to_string(&data).unwrap();
    let unread = VECTORS
        .lines()
        .find(|l| l.starts_with("mk1-version-2-set\t"))
        .and_then(|l| l.split('\t').nth(3))
        .and_then(|s| s.split(',').next())
        .unwrap();
    let err = mk_codec::decode(&[&bad_type, unread]).unwrap_err();
    assert_eq!(
        err.to_string(),
        "mk1 version 2 is not one this release reads (it reads 1)"
    );
}
