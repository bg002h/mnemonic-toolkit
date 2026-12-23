//! SPEC_versioning v0.1 section 5: an unknown field is refused unless the
//! caller only shows the card, and no encoder writes one.

use md_codec::chunk::split;
use md_codec::encode::{encode_md1_string, encode_payload};
use md_codec::{DecodeOpts, decode_md1_string, decode_md1_string_with_opts};
use proptest::prelude::*;

/// Vector `md1-field-4-single` of testdata/version-rule.tsv.
fn vector(id: &str) -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/version-rule.tsv"
    );
    let text = std::fs::read_to_string(path).unwrap();
    let line = text.lines().find(|l| l.split('\t').next() == Some(id));
    line.unwrap().split('\t').nth(3).unwrap().to_string()
}

const T3: &str = "md1 field 0x04 is not one this release reads";

#[test]
fn versioning_md_partial_does_not_allow_unknown() {
    let got = decode_md1_string_with_opts(&vector("md1-field-4-single"), DecodeOpts::partial());
    assert_eq!(
        got.map(|_| ()).map_err(|e| e.to_string()),
        Err(T3.to_string())
    );
}

#[test]
fn versioning_md_encoder_refuses_unknown_field() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/vectors/pkh_basic.phrase.txt"
    );
    let card = std::fs::read_to_string(path).unwrap();
    let card = card.lines().find(|l| l.starts_with("md1")).unwrap();
    let mut d = decode_md1_string(card).unwrap();
    d.tlv.unknown = vec![(4, vec![0x42, 0x99], 16)];
    let refused = |r: Result<(), md_codec::Error>| r.map_err(|e| e.to_string());
    assert_eq!(refused(encode_payload(&d).map(|_| ())), Err(T3.to_string()));
    assert_eq!(
        refused(encode_md1_string(&d).map(|_| ())),
        Err(T3.to_string())
    );
    assert_eq!(refused(split(&d).map(|_| ())), Err(T3.to_string()));
    // The re-emitting writers skip the admission checks, not this one.
    assert_eq!(
        refused(md_codec::encode_payload_unadmitted(&d).map(|_| ())),
        Err(T3.to_string())
    );
    assert_eq!(
        refused(md_codec::chunk::split_unadmitted(&d).map(|_| ())),
        Err(T3.to_string())
    );
}

proptest! {
    /// Any header writes and reads back.
    #[test]
    fn versioning_md_header_reads_back(divergent_paths: bool, csid in 0u32..1 << 20, count in 1u8..=64, i in 0u8..64) {
        use md_codec::bitstream::{BitReader, BitWriter};
        use md_codec::chunk::ChunkHeader;
        use md_codec::header::Header;
        let h = Header { version: Header::VERSION, divergent_paths };
        let mut w = BitWriter::new();
        h.write(&mut w);
        let bytes = w.into_bytes();
        prop_assert_eq!(Header::read(&mut BitReader::new(&bytes)).unwrap(), h);
        let c = ChunkHeader { version: Header::VERSION, chunk_set_id: csid, count, index: i % count };
        let mut w = BitWriter::new();
        c.write(&mut w).unwrap();
        prop_assert_eq!(w.bit_len(), 38);
        let bytes = w.into_bytes();
        prop_assert_eq!(ChunkHeader::read(&mut BitReader::new(&bytes)).unwrap(), c);
    }

    /// One flipped bit in the version is T1 behind a right checksum, and a
    /// failed checksum without one.
    #[test]
    fn versioning_md_flipped_version_bit_is_refused(bit in 0u8..5) {
        use md_codec::codex32::{unwrap_string, wrap_payload};
        const SYMBOLS: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
        let card = vector("md1-ok-pkh");
        let (mut bytes, bits) = unwrap_string(&card).unwrap();
        bytes[0] ^= 1 << (3 + bit);
        let remade = wrap_payload(&bytes, bits).unwrap();
        let got = decode_md1_string(&remade).map(|_| ()).map_err(|e| e.to_string());
        let want = format!(
            "md1 version {} is not one this release reads (it reads 1)",
            1u8 ^ (1 << bit)
        );
        prop_assert_eq!(got, Err(want), "{}", remade);

        let mut chars: Vec<char> = card.chars().collect();
        let v = SYMBOLS.find(chars[3]).unwrap();
        chars[3] = SYMBOLS.as_bytes()[v ^ (1 << bit)] as char;
        let flipped: String = chars.iter().collect();
        prop_assert!(decode_md1_string(&flipped).is_err(), "{}", flipped);
    }
}
