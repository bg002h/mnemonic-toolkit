//! SPEC §10.2 forward-compat smoke tests: the first content byte is version:5,
//! kind:3. Version 0 kinds 0, 2 and 3 are read; another kind is
//! Error::UnknownKind and another version Error::UnknownVersion.

use ms_codec::codex32::{Codex32String, Fe};
use ms_codec::{decode, encode, Error, Payload, PayloadKind, Tag};

#[test]
fn flipping_prefix_byte_to_0x01_rejects_with_unknown_kind() {
    // Encode a real v0.1 string.
    let entropy = vec![0xAAu8; 16];
    let _s_v01 = encode(Tag::ENTR, &Payload::Entr(entropy.clone())).unwrap();

    // Hand-build the same wire shape but with prefix byte = 0x01 (undefined).
    // Decoder MUST reject with UnknownKind.
    let mut data = vec![0x01u8];
    data.extend_from_slice(&entropy);
    let c = Codex32String::from_seed("ms", 0, "entr", Fe::S, &data).unwrap();
    let s = c.to_string();

    assert_eq!(s.len(), 50);
    assert!(matches!(decode(&s), Err(Error::UnknownKind { got: 1 })));
}

#[test]
fn prefix_0x02_with_valid_mnem_payload_is_accepted() {
    // 0x02 is the v0.2 mnem-prefix; decoder must accept it and return Payload::Mnem.
    let entropy = vec![0xAAu8; 16];
    let p = Payload::Mnem {
        language: 0,
        entropy: entropy.clone(),
    };
    let s = encode(Tag::ENTR, &p).unwrap();
    assert_eq!(s.len(), 51, "mnem 16-byte → 51-char ms1");
    let (tag, recovered) = decode(&s).unwrap();
    assert_eq!(tag, Tag::ENTR);
    assert_eq!(recovered.kind(), PayloadKind::Mnem);
}

#[test]
fn all_undefined_prefix_bytes_rejected() {
    // Defense-in-depth: every prefix value that is neither 0x00 (Entr) nor
    // 0x02 (Mnem) must be rejected: kinds below 8 by kind, the rest by version.
    let entropy = [0xAAu8; 16];
    for prefix in 1u8..=255 {
        // 0x03 is the preimage kind now (SPEC_ms_hashlock §1): a 17-byte 0x03
        // payload is refused by LENGTH, not by prefix -- hashlock_kind.rs's
        // `preimage_prefix_is_refused_by_length_not_prefix` pins what it does.
        if prefix == 0x02 || prefix == 0x03 {
            // 0x02 is now the mnem prefix — not a reserved violation.
            continue;
        }
        let mut data = vec![prefix];
        data.extend_from_slice(&entropy);
        let c = Codex32String::from_seed("ms", 0, "entr", Fe::S, &data).unwrap();
        let err = decode(&c.to_string()).unwrap_err();
        assert!(
            match err {
                Error::UnknownKind { got } => prefix < 8 && got == prefix,
                Error::UnknownVersion { got } => prefix >= 8 && got == prefix >> 3,
                _ => false,
            },
            "prefix 0x{:02x}: expected UnknownKind or UnknownVersion, got {:?}",
            prefix,
            err
        );
    }
}
