//! The `tr()` internal-key kind bit and the version number
//! (SPEC_versioning v0.1: one version, 1; the kind bit is always written after
//! `is_nums = 1`). Versions 4, 8 and 12 are three unread numbers.

use md_codec::error::Error;
use md_codec::header::Header;
use md_codec::{decode_payload, encode_payload};

include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/common/vendored.rs"
));
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/common/liana.rs"
));

#[test]
fn the_decoder_accepts_1_and_refuses_everything_else() {
    for v in 0u8..32 {
        assert_eq!(Header::is_supported_version(v), v == 1, "version {v}");
    }
}

#[test]
fn every_tree_has_wire_version_1() {
    assert_eq!(
        kind1_from_vector("keyed_compose_tr_nums_three_leaves").wire_version(),
        Header::VERSION
    );
    let vectors = all_root_tr_vectors();
    assert!(!vectors.is_empty(), "no root tr vectors in the corpus");
    let (mut kind0, mut kind1) = (0usize, 0usize);
    for name in &vectors {
        let d = decode_vendored(&load_vendored_phrase(name)).unwrap();
        if matches!(
            d.tree.body,
            Body::Tr {
                internal_key: InternalKey::LianaUnspendable,
                ..
            }
        ) {
            kind1 += 1;
        } else {
            kind0 += 1;
        }
        assert_eq!(d.wire_version(), 1, "{name}");
    }
    assert!(kind0 > 0, "no kind-0 root tr vector in the corpus");
    assert!(kind1 > 0, "no kind-1 root tr vector in the corpus");
}

#[test]
fn the_mismatch_message_names_the_version_it_reads() {
    for got in [4, 8, 12] {
        assert_eq!(
            Error::WireVersionMismatch { got }.to_string(),
            format!("md1 version {got} is not one this release reads (it reads 1)")
        );
    }
}

// The kind bit itself.

#[test]
fn kind_0_and_kind_1_over_the_same_tree_encode_to_different_bytes() {
    let k0 = decode_vendored(&load_vendored_phrase("keyed_compose_tr_nums_three_leaves")).unwrap();
    let k1 = kind1_from_vector("keyed_compose_tr_nums_three_leaves");
    assert_ne!(
        encode_payload(&k0).unwrap().0,
        encode_payload(&k1).unwrap().0
    );
}

#[test]
fn a_kind_1_tree_round_trips() {
    let d = kind1_from_vector("keyed_compose_tr_nums_three_leaves");
    let (bytes, bits) = encode_payload(&d).unwrap();
    assert_eq!(decode_payload(&bytes, bits).unwrap(), d);
}

/// Fix round 1 I-2. A round-trip test CANNOT catch a polarity inversion:
/// if `write_node` and `read_node` both flip 0<->1 for the kind bit, every
/// round-trip test in this file (including `a_kind_1_tree_round_trips`
/// above) stays green, because encode and decode still agree with EACH
/// OTHER -- just not with the spec's chosen polarity (0 = NumsPoint,
/// 1 = LianaUnspendable). This was measured by mutation: inverting the bit
/// on both sides passed 1445/1445. It matters beyond elegance -- stage 3
/// ports this bit to Go, and if the two implementations disagree on
/// polarity, a plate written by one is silently misread by the other, as
/// the other kind.
///
/// So this test reads the RAW bit off the wire with a `BitReader`, never
/// through `read_node`'s `InternalKey` decode -- a symmetric inversion of
/// both `write_node` and `read_node` cannot hide from it, because it never
/// calls `read_node` at all. DO NOT "simplify" this back to a round trip.
#[test]
fn the_kind_bit_polarity_is_pinned_on_the_wire_not_just_round_tripped() {
    use md_codec::bitstream::{BitReader, BitWriter};
    use md_codec::tag::Tag;
    use md_codec::tree::{Body, Node, write_node};

    // The raw kind-bit value `write_node` puts on the wire for `internal_key`,
    // read directly off the bytes -- bypassing `read_node`
    // entirely. `key_index_width = 0` because neither NumsPoint nor
    // LianaUnspendable ever writes a key_index field.
    let raw_kind_bit = |internal_key: InternalKey| -> u64 {
        let node = Node {
            tag: Tag::Tr,
            body: Body::Tr {
                internal_key,
                tree: None,
            },
        };
        let mut w = BitWriter::new();
        write_node(&mut w, &node, 0).unwrap();
        let bytes = w.into_bytes();
        let mut r = BitReader::new(&bytes);
        Tag::read(&mut r).unwrap(); // consume the tag (6 bits, Tr = 0x01)
        let is_nums = r.read_bits(1).unwrap();
        assert_eq!(is_nums, 1, "NumsPoint/LianaUnspendable must set is_nums=1");
        r.read_bits(1).unwrap() // the kind bit itself, per SPEC §3d
    };

    assert_eq!(
        raw_kind_bit(InternalKey::NumsPoint),
        0,
        "SPEC §3d: kind 0 (NumsPoint) must be bit value 0 on the wire"
    );
    assert_eq!(
        raw_kind_bit(InternalKey::LianaUnspendable),
        1,
        "SPEC §3d: kind 1 (LianaUnspendable) must be bit value 1 on the wire"
    );

    // Golden hex, the strongest pin: `Tag::Tr` (0b000001) | is_nums(1) |
    // kind(1) | has_tree(0) = 0b000001_1_1_0 = 9 bits, MSB-aligned and
    // zero-padded to 2 bytes = [0x07, 0x00] for LianaUnspendable.
    let node = Node {
        tag: Tag::Tr,
        body: Body::Tr {
            internal_key: InternalKey::LianaUnspendable,
            tree: None,
        },
    };
    let mut w = BitWriter::new();
    write_node(&mut w, &node, 0).unwrap();
    assert_eq!(w.bit_len(), 9);
    assert_eq!(w.into_bytes(), vec![0x07, 0x00], "golden bytes for kind 1");

    // F-449 stage 3 R0 m1: pin the READ side too. A reader that always
    // yields LianaUnspendable, or that reads a kind bit for a Slot
    // key, round-trips every minimal vector and so passes every other test
    // in the suite; only reading GOLDEN bytes back separates it. The Slot
    // golden is `Tag::Tr` | is_nums 0 | key_index `01` (kiw 2) | has_tree 0
    // = 0b000001_0_01_0, 10 bits = [0x04, 0x80]: no kind bit, so a reader that consumes one mis-reads the slot index.
    use md_codec::tree::read_node;
    for (bytes, kiw, want, what) in [
        (vec![0x06, 0x00], 0u8, InternalKey::NumsPoint, "nums"),
        (vec![0x07, 0x00], 0, InternalKey::LianaUnspendable, "liana"),
        (
            vec![0x04, 0x80],
            2,
            InternalKey::Slot(1),
            "slot 1 (no kind bit)",
        ),
    ] {
        let mut r = BitReader::new(&bytes);
        let n = read_node(&mut r, kiw).unwrap_or_else(|e| panic!("{what}: {e}"));
        let expected = Node {
            tag: Tag::Tr,
            body: Body::Tr {
                internal_key: want,
                tree: None,
            },
        };
        assert_eq!(n, expected, "{what}: golden {bytes:02x?} read back wrong");
        // And the write side of the Slot golden, which the rows above lack.
        let mut w = BitWriter::new();
        write_node(&mut w, &expected, kiw).unwrap();
        assert_eq!(w.into_bytes(), bytes, "{what}: write side");
    }
}
