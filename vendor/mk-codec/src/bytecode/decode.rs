//! Top-level bytecode decoder: canonical `Vec<u8>` → `KeyCard`.
//!
//! Reverses [`crate::bytecode::encode::encode_bytecode`]; applies the
//! validity rules of `design/SPEC_mk_v0_1.md` §4.

use bitcoin::bip32::Fingerprint;

use crate::bytecode::encode::check_key_rules;
use crate::bytecode::header::BytecodeHeader;
use crate::bytecode::path::{decode_path, is_short_indicator};
use crate::bytecode::xpub_compact::{decode_xpub_compact, reconstruct_xpub};
use crate::consts::{ORIGIN_FINGERPRINT_BYTES, WALLET_TIE_BYTES};
use crate::error::{Error, Result};
use crate::key_card::KeyCard;

/// Decode canonical bytecode (pre-chunking) into a `KeyCard`.
///
/// Surfaces every SPEC §4 bytecode-layer validity rule via a unique
/// `Error` variant.
pub fn decode_bytecode(bytes: &[u8]) -> Result<KeyCard> {
    let mut cursor: &[u8] = bytes;

    let header_byte = read_u8(&mut cursor)?;
    let header = BytecodeHeader::parse(header_byte)?;

    // The flag alone decides whether the card names a wallet.
    let mut wallet_ties: Vec<[u8; WALLET_TIE_BYTES]> = Vec::new();
    if header.tie_flag {
        let count = read_u8(&mut cursor)?;
        if count == 0 {
            return Err(Error::WalletTieCountZero);
        }
        for _ in 0..count {
            wallet_ties.push(read_array(&mut cursor)?);
        }
        if wallet_ties.windows(2).any(|w| w[0] >= w[1]) {
            return Err(Error::WalletTiesNotAscending);
        }
    }

    let origin_fingerprint = if header.fingerprint_flag {
        let fp_bytes: [u8; ORIGIN_FINGERPRINT_BYTES] = read_array(&mut cursor)?;
        Some(Fingerprint::from(fp_bytes))
    } else {
        None
    };

    let short_path = cursor.first().is_some_and(|b| is_short_indicator(*b));
    let origin_path = decode_path(&mut cursor)?;
    let compact = decode_xpub_compact(&mut cursor)?;
    let xpub = reconstruct_xpub(&compact, &origin_path)?;

    if !cursor.is_empty() {
        return Err(Error::TrailingBytes);
    }

    let card = KeyCard {
        wallet_ties,
        origin_fingerprint,
        origin_path,
        xpub,
        short_path,
    };
    check_key_rules(&card)?;
    Ok(card)
}

fn read_u8(cursor: &mut &[u8]) -> Result<u8> {
    if cursor.is_empty() {
        return Err(Error::UnexpectedEnd);
    }
    let b = cursor[0];
    *cursor = &cursor[1..];
    Ok(b)
}

fn read_array<const N: usize>(cursor: &mut &[u8]) -> Result<[u8; N]> {
    if cursor.len() < N {
        return Err(Error::UnexpectedEnd);
    }
    let mut buf = [0u8; N];
    buf.copy_from_slice(&cursor[..N]);
    *cursor = &cursor[N..];
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytecode::encode::encode_bytecode;
    use crate::bytecode::test_helpers::synthetic_xpub;
    use bitcoin::bip32::DerivationPath;
    use std::str::FromStr;

    fn fixture_card_tied_with_fp() -> KeyCard {
        let path = DerivationPath::from_str("m/48'/0'/0'/2'").unwrap();
        KeyCard {
            wallet_ties: vec![[0xAA; 4]],
            origin_fingerprint: Some(Fingerprint::from([0xD3, 0x4D, 0xB3, 0x3F])),
            xpub: synthetic_xpub(&path),
            origin_path: path,
            short_path: false,
        }
    }

    fn fixture_card_3_ties_no_fp() -> KeyCard {
        let path = DerivationPath::from_str("m/48'/0'/0'/2'").unwrap();
        KeyCard {
            wallet_ties: vec![[0xAA; 4], [0xBB; 4], [0xCC; 4]],
            origin_fingerprint: None,
            xpub: synthetic_xpub(&path),
            origin_path: path,
            short_path: false,
        }
    }

    fn fixture_card_explicit_path() -> KeyCard {
        let path = DerivationPath::from_str("m/9999'/1234'/56'/7'").unwrap();
        KeyCard {
            wallet_ties: vec![[0x11, 0x22, 0x33, 0x44]],
            origin_fingerprint: Some(Fingerprint::from([0xAB, 0xCD, 0xEF, 0x01])),
            xpub: synthetic_xpub(&path),
            origin_path: path,
            short_path: false,
        }
    }

    #[test]
    fn round_trip_tied_with_fp() {
        let card = fixture_card_tied_with_fp();
        let wire = encode_bytecode(&card).unwrap();
        let decoded = decode_bytecode(&wire).unwrap();
        assert_eq!(decoded, card);
    }

    #[test]
    fn round_trip_3_ties_no_fp() {
        let card = fixture_card_3_ties_no_fp();
        let wire = encode_bytecode(&card).unwrap();
        let decoded = decode_bytecode(&wire).unwrap();
        assert_eq!(decoded, card);
    }

    #[test]
    fn round_trip_explicit_path() {
        let card = fixture_card_explicit_path();
        let wire = encode_bytecode(&card).unwrap();
        let decoded = decode_bytecode(&wire).unwrap();
        assert_eq!(decoded, card);
    }

    #[test]
    fn rejects_unsupported_version() {
        let card = fixture_card_tied_with_fp();
        let mut wire = encode_bytecode(&card).unwrap();
        wire[0] = 0x04; // version=0
        assert!(matches!(
            decode_bytecode(&wire),
            Err(Error::UnsupportedVersion(0)),
        ));
    }

    #[test]
    fn rejects_reserved_bits_set() {
        let card = fixture_card_tied_with_fp();
        let mut wire = encode_bytecode(&card).unwrap();
        wire[0] |= 0b0000_0001; // bit 0 = reserved
        assert!(matches!(
            decode_bytecode(&wire),
            Err(Error::ReservedBitsSet),
        ));
    }

    #[test]
    fn rejects_zero_tie_count() {
        let card = fixture_card_tied_with_fp();
        let mut wire = encode_bytecode(&card).unwrap();
        wire[1] = 0; // tie count = 0
        assert!(matches!(
            decode_bytecode(&wire),
            Err(Error::WalletTieCountZero),
        ));
    }

    #[test]
    fn untied_card_round_trips() {
        for mut card in [fixture_card_tied_with_fp(), fixture_card_3_ties_no_fp()] {
            card.wallet_ties.clear();
            let wire = encode_bytecode(&card).unwrap();
            assert_eq!(decode_bytecode(&wire).unwrap(), card);
        }
    }

    #[test]
    fn rejects_ties_not_ascending() {
        let wire = encode_bytecode(&fixture_card_3_ties_no_fp()).unwrap();
        for (from, to) in [(2, 6), (6, 2), (10, 6)] {
            let mut bad = wire.clone();
            bad.copy_within(from..from + 4, to);
            assert!(matches!(
                decode_bytecode(&bad),
                Err(Error::WalletTiesNotAscending),
            ));
        }
    }

    #[test]
    fn rejects_invalid_path_indicator() {
        let card = fixture_card_tied_with_fp();
        let mut wire = encode_bytecode(&card).unwrap();
        // path indicator is at offset 1+1+4+4 = 10. Use 0x19, the smallest
        // reserved testnet-range indicator.
        wire[10] = 0x19;
        assert!(matches!(
            decode_bytecode(&wire),
            Err(Error::InvalidPathIndicator(0x19)),
        ));
    }

    #[test]
    fn rejects_invalid_xpub_version() {
        let card = fixture_card_tied_with_fp();
        let mut wire = encode_bytecode(&card).unwrap();
        // xpub_compact version is at offset 1+1+4+4+1 = 11
        wire[11] = 0xDE;
        wire[12] = 0xAD;
        wire[13] = 0xBE;
        wire[14] = 0xEF;
        assert!(matches!(
            decode_bytecode(&wire),
            Err(Error::InvalidXpubVersion(0xDEADBEEF)),
        ));
    }

    #[test]
    fn rejects_trailing_bytes() {
        let card = fixture_card_tied_with_fp();
        let mut wire = encode_bytecode(&card).unwrap();
        wire.push(0xFF); // extra byte after xpub
        assert!(matches!(decode_bytecode(&wire), Err(Error::TrailingBytes),));
    }

    #[test]
    fn rejects_truncated_mid_tie() {
        let card = fixture_card_tied_with_fp();
        let wire = encode_bytecode(&card).unwrap();
        let truncated = &wire[..4]; // header + count + 2/4 tie bytes
        assert!(matches!(
            decode_bytecode(truncated),
            Err(Error::UnexpectedEnd),
        ));
    }

    #[test]
    fn rejects_path_too_deep_at_top_level() {
        // Construct a card with a hand-crafted bytecode where the path
        // is an explicit-path with count = 11 (one over the cap).
        let card = fixture_card_tied_with_fp();
        let wire = encode_bytecode(&card).unwrap();
        // path indicator at offset 1+1+4+4 = 10. Replace the std-table
        // indicator + xpub_compact tail with explicit-path +
        // 11 single-byte LEB128 components + xpub_compact.
        let header_and_pre_path = &wire[..10]; // header + count + ties + fp
        let xpub_compact_tail = &wire[11..]; // skip the 1-byte std-table indicator
        let mut new_wire: Vec<u8> = header_and_pre_path.to_vec();
        new_wire.push(0xFE); // explicit-path indicator
        new_wire.push(11); // count = 11 (one over cap)
        for i in 0..11 {
            new_wire.push(i); // single-byte LEB128 component
        }
        new_wire.extend_from_slice(xpub_compact_tail);
        assert!(matches!(
            decode_bytecode(&new_wire),
            Err(Error::PathTooDeep(11)),
        ));
    }

    #[test]
    fn rejects_invalid_path_component_at_top_level() {
        // Construct a card with a hand-crafted bytecode where the
        // explicit-path LEB128 has a 6-byte continuation (overflow).
        let card = fixture_card_tied_with_fp();
        let wire = encode_bytecode(&card).unwrap();
        let header_and_pre_path = &wire[..10];
        let xpub_compact_tail = &wire[11..];
        let mut new_wire: Vec<u8> = header_and_pre_path.to_vec();
        new_wire.push(0xFE); // explicit-path indicator
        new_wire.push(1); // count = 1
        // 6-byte LEB128 with all continuation bits set: triggers overflow check
        new_wire.extend_from_slice(&[0x80, 0x80, 0x80, 0x80, 0x80, 0x80]);
        new_wire.extend_from_slice(xpub_compact_tail);
        assert!(matches!(
            decode_bytecode(&new_wire),
            Err(Error::InvalidPathComponent(_)),
        ));
    }

    #[test]
    fn rejects_invalid_xpub_public_key() {
        // Perturb the public_key bytes (offset 40 within xpub_compact)
        // to a value that doesn't parse as a compressed secp256k1 point.
        let card = fixture_card_tied_with_fp();
        let mut wire = encode_bytecode(&card).unwrap();
        // xpub_compact starts at offset 1+1+4+4+1 = 11; public_key
        // within xpub_compact starts at +40 (= 51).
        let pub_key_offset = 11 + 40;
        // 0x05 is not a valid compressed-point prefix (must be 0x02 or 0x03).
        wire[pub_key_offset] = 0x05;
        // Fill the rest with garbage that's almost certainly not on the curve.
        for i in 1..33 {
            wire[pub_key_offset + i] = 0xFF;
        }
        assert!(matches!(
            decode_bytecode(&wire),
            Err(Error::InvalidXpubPublicKey(_)),
        ));
    }
}
