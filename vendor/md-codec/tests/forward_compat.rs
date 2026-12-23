//! Forward-compat tests: an unknown TLV tag is never written, and is refused
//! on read unless the caller allows it (SPEC_versioning v0.1).

use md_codec::bitstream::BitWriter;
use md_codec::encode::{Descriptor, encode_payload};
use md_codec::origin_path::{OriginPath, PathComponent, PathDecl, PathDeclPaths};
use md_codec::tag::Tag;
use md_codec::tlv::TlvSection;
use md_codec::tree::{Body, Node};
use md_codec::use_site_path::UseSitePath;

fn bip84_descriptor_with_unknown_tlv() -> Descriptor {
    // Synthesize an unknown-tag TLV. Tags 0x00..0x03 are now claimed
    // (UseSitePathOverrides, Fingerprints, Pubkeys, OriginPathOverrides), so
    // 0x04 is the next free tag a future spec might allocate. A v0.13
    // decoder must round-trip this opaque blob unchanged per D6.
    let mut sub = BitWriter::new();
    sub.write_bits(0x42, 8); // arbitrary payload byte
    sub.write_bits(0x99, 8);
    let payload_bit_len = sub.bit_len();
    let payload = sub.into_bytes();

    let mut tlv = TlvSection::new_empty();
    tlv.unknown.push((0x04, payload, payload_bit_len));

    Descriptor {
        n: 1,
        path_decl: PathDecl {
            n: 1,
            paths: PathDeclPaths::Shared(OriginPath {
                components: vec![
                    PathComponent {
                        hardened: true,
                        value: 84,
                    },
                    PathComponent {
                        hardened: true,
                        value: 0,
                    },
                    PathComponent {
                        hardened: true,
                        value: 0,
                    },
                ],
            }),
        },
        use_site_path: UseSitePath::standard_multipath(),
        tree: Node {
            tag: Tag::Wpkh,
            body: Body::KeyArg { index: 0 },
        },
        tlv,
    }
}

#[test]
fn unknown_tlv_is_refused_by_the_encoder() {
    let d = bip84_descriptor_with_unknown_tlv();
    assert!(matches!(
        encode_payload(&d),
        Err(md_codec::Error::UnknownTlv { tag: 0x04 })
    ));
}
