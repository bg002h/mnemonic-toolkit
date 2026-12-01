//! `pipeline::decode_partial` and the canonical-string accessors that `mt
//! repair` is built on (`SPEC_mt_v0_1.md` decision 1f).
//!
//! `decode_partial` shares `decode`'s reading and grouping, so its refusals
//! for a malformed set are `decode`'s; it differs only where a partial set
//! must: it does not require completeness, it does not inherit `decode`'s
//! early "no non-final chunk" refusal, and it checks a partial set's chunk
//! lengths as far as a partial set allows. `decode`'s own refusals and their
//! order are pinned here too, so sharing the code cannot move them.

use mt_codec::Error;
use mt_codec::string_layer::bch::{ALPHABET, bch_create_checksum_regular, bytes_to_5bit};
use mt_codec::string_layer::header::ChunkHeader;
use mt_codec::string_layer::pipeline;

fn corpus() -> serde_json::Value {
    serde_json::from_str(mt_codec::VECTORS_V1_JSON).unwrap()
}

fn strings(label: &str) -> Vec<String> {
    corpus()["vectors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["label"] == label)
        .unwrap()["strings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

/// A BCH-valid string for any header and payload, conforming or not.
fn forge(set_id: u32, count: usize, index: usize, payload: &[u8]) -> String {
    let mut data = ChunkHeader::new(set_id, count, index)
        .unwrap()
        .to_symbols()
        .to_vec();
    data.extend_from_slice(&bytes_to_5bit(payload));
    let checksum = bch_create_checksum_regular("mt", &data);
    data.extend_from_slice(&checksum);
    let mut s = String::from("mt1");
    for v in data {
        s.push(ALPHABET[v as usize] as char);
    }
    s
}

fn damage(s: &str, at: usize) -> String {
    let mut c: Vec<char> = s.chars().collect();
    let cur = ALPHABET.iter().position(|&a| a as char == c[at]).unwrap();
    c[at] = ALPHABET[(cur + 7) % 32] as char;
    c.into_iter().collect()
}

const ID: u32 = 0x12345;

// ── the three partial length cases (M-1), count = 2 ─────────────────────────

#[test]
fn partial_count_2_with_only_chunk_1() {
    // (b) non-final only: plan(L).count == 2 needs b in 21..=40
    for b in [21usize, 30, 40] {
        let p = pipeline::decode_partial(&[forge(ID, 2, 0, &vec![1u8; b])]).unwrap();
        assert_eq!((p.count, p.chunks.len(), p.is_complete()), (2, 1, false));
        assert_eq!(p.missing(), vec![1]);
        assert!(p.bytes().is_none());
    }
    let e = pipeline::decode_partial(&[forge(ID, 2, 0, &[1u8; 20])]).unwrap_err();
    assert!(
        matches!(
            e,
            Error::PartialChunkLength {
                index: 1,
                count: 2,
                found: 20
            }
        ),
        "{e:?}"
    );
}

#[test]
fn partial_count_2_with_only_chunk_2() {
    // (c) final only: plan(L).count == 2 needs last in 20..=40. `decode`'s
    // early MissingChunk for "no non-final chunk" is NOT inherited.
    for last in [20usize, 33, 40] {
        let p = pipeline::decode_partial(&[forge(ID, 2, 1, &vec![1u8; last])]).unwrap();
        assert_eq!(p.missing(), vec![0]);
        assert_eq!(p.chunks[0].header.index, 1);
    }
    let e = pipeline::decode_partial(&[forge(ID, 2, 1, &[1u8; 5])]).unwrap_err();
    assert!(
        matches!(
            e,
            Error::PartialChunkLength {
                index: 2,
                count: 2,
                found: 5
            }
        ),
        "{e:?}"
    );
}

#[test]
fn partial_with_non_final_and_final_chunks() {
    // (a) both present: L = (count-1)*b + last must plan to (count, b, last).
    let ok = [forge(ID, 3, 0, &[1u8; 37]), forge(ID, 3, 2, &[1u8; 36])];
    assert!(pipeline::decode_partial(&ok).is_ok());
    // b = 37 with last = 37 is not a 3-chunk plan's split of 111 (37/37/37 is),
    // but last = 38 > b never is.
    let bad = [forge(ID, 3, 0, &[1u8; 37]), forge(ID, 3, 2, &[1u8; 38])];
    assert!(matches!(
        pipeline::decode_partial(&bad).unwrap_err(),
        Error::PartialChunkLength { .. }
    ));
}

#[test]
fn partial_non_final_chunks_must_agree_on_their_length() {
    let s = [forge(ID, 4, 0, &[1u8; 36]), forge(ID, 4, 1, &[1u8; 37])];
    assert!(matches!(
        pipeline::decode_partial(&s).unwrap_err(),
        Error::PartialChunkLength { .. }
    ));
}

// ── the shared grouping ──────────────────────────────────────────────────────

#[test]
fn partial_keeps_decodes_duplicate_rule() {
    let s = strings("even");
    // identical copies collapse
    let p = pipeline::decode_partial(&[s[1].clone(), s[1].clone()]).unwrap();
    assert_eq!(p.chunks.len(), 1);
    assert_eq!(p.duplicates.len(), 1);
    // the healthier copy is kept, the damaged one recorded
    let p = pipeline::decode_partial(&[damage(&s[1], 40), s[1].clone()]).unwrap();
    assert_eq!(p.chunks[0].corrected, 0);
    assert_eq!(p.duplicates[0].discarded_corrections, 1);
    // valid copies that differ are ambiguous
    let a = forge(ID, 4, 1, &[1u8; 36]);
    let b = forge(ID, 4, 1, &[2u8; 36]);
    assert!(matches!(
        pipeline::decode_partial(&[a, b]).unwrap_err(),
        Error::AmbiguousChunk { .. }
    ));
}

#[test]
fn partial_refuses_mixed_sets_as_decode_does() {
    let e = strings("even");
    let u = strings("uneven");
    assert!(matches!(
        pipeline::decode_partial(&[e[1].clone(), u[1].clone()]).unwrap_err(),
        Error::SetIdMismatch { .. }
    ));
    let a = forge(ID, 3, 0, &[1u8; 37]);
    let b = forge(ID, 4, 1, &[1u8; 37]);
    assert!(matches!(
        pipeline::decode_partial(&[a, b]).unwrap_err(),
        Error::CountMismatch { .. }
    ));
}

#[test]
fn partial_keeps_unreadable_strings_for_the_caller() {
    let s = strings("even");
    let mut junk = s[2].clone();
    for at in [14, 20, 26, 32, 38, 44, 50, 56, 62, 68] {
        junk = damage(&junk, at);
    }
    let p = pipeline::decode_partial(&[s[0].clone(), junk, s[4].clone()]).unwrap();
    assert_eq!(p.unreadable.len(), 1);
    assert_eq!(p.unreadable[0].input_position, 2);
    assert_eq!(p.missing(), vec![1, 2, 3, 5]);
}

/// A complete set through `decode_partial` is `decode`'s set: the same bytes,
/// and the same refusal for lengths no encoder writes.
#[test]
fn partial_on_a_complete_set_is_decode() {
    for label in ["even", "uneven"] {
        let s = strings(label);
        let full = pipeline::decode(&s).unwrap();
        let p = pipeline::decode_partial(&s).unwrap();
        assert!(p.is_complete());
        assert_eq!(p.bytes().unwrap(), full.bytes);
    }
    // two chunks of 30 and 30 plan to 60 = 30/30: conforming...
    let ok = [forge(ID, 2, 0, &[1u8; 30]), forge(ID, 2, 1, &[1u8; 30])];
    assert!(pipeline::decode_partial(&ok).is_ok());
    // ...21 and 40 sum to 61, which plans to 31/30: decode's refusal.
    let bad = [forge(ID, 2, 0, &[1u8; 21]), forge(ID, 2, 1, &[1u8; 40])];
    assert!(matches!(
        pipeline::decode(&bad).unwrap_err(),
        Error::ChunkLengthMismatch { .. }
    ));
    assert!(matches!(
        pipeline::decode_partial(&bad).unwrap_err(),
        Error::ChunkLengthMismatch { .. }
    ));
}

/// M-2: `decode`'s refusal ORDER is unchanged by the shared grouping. Its
/// early MissingChunk (no non-final chunk read) still runs before the set-id
/// check, and a complete non-conforming set is still `ChunkLengthMismatch`.
#[test]
fn decode_keeps_its_refusal_order() {
    let finals = [forge(ID, 3, 2, &[1u8; 30]), forge(ID ^ 1, 3, 2, &[1u8; 30])];
    assert!(matches!(
        pipeline::decode(&finals).unwrap_err(),
        Error::MissingChunk {
            missing: 1,
            count: 3
        }
    ));
    let partial = [forge(ID, 3, 0, &[1u8; 37])];
    assert!(matches!(
        pipeline::decode(&partial).unwrap_err(),
        Error::MissingChunk { .. }
    ));
}

// ── canonical strings (M2, M4) ───────────────────────────────────────────────

#[test]
fn a_clean_strings_corrected_and_canonical_forms_are_itself() {
    for label in ["even", "uneven"] {
        for s in strings(label) {
            let c = pipeline::decode_chunk(&s, None).unwrap();
            assert_eq!(c.corrected_string(), s);
            assert_eq!(c.canonical_string(), s);
            assert!(c.is_canonical());
            assert_eq!(c.symbols().len(), s.len() - 3);
        }
    }
}

#[test]
fn a_corrected_string_is_the_original() {
    let s = strings("uneven");
    let c = pipeline::decode_chunk(&damage(&s[3], 44), None).unwrap();
    assert_eq!(c.corrected, 1);
    assert_eq!(c.corrected_string(), s[3]);
    assert!(c.is_canonical());
}

#[test]
fn non_zero_padding_is_not_canonical() {
    let s = strings("even");
    let mut sym: Vec<u8> = s[1][3..]
        .chars()
        .map(|c| ALPHABET.iter().position(|&a| a as char == c).unwrap() as u8)
        .collect();
    let end = sym.len() - 13;
    sym.truncate(end);
    *sym.last_mut().unwrap() |= 1; // 37 bytes leave 4 padding bits
    let checksum = bch_create_checksum_regular("mt", &sym);
    sym.extend_from_slice(&checksum);
    let odd: String = std::iter::once("mt1".to_string())
        .chain(
            sym.iter()
                .map(|&v| (ALPHABET[v as usize] as char).to_string()),
        )
        .collect();
    let c = pipeline::decode_chunk(&odd, None).unwrap();
    assert_eq!(c.corrected_string(), odd);
    assert_eq!(c.canonical_string(), s[1], "the payload is the same");
    assert!(!c.is_canonical());
}
