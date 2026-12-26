//! 1-byte bytecode header: version, fingerprint flag, tie flag, reserved.
//!
//! ```text
//! bit 7-3: version (5 bits)        — 1, the number on the strings
//! bit 2:   fingerprint flag        — 1 if origin_fingerprint is present
//! bit 1:   tie flag                — 1 if a count and wallet ties follow
//! bit 0:   reserved                — MUST be 0
//! ```
//!
//! Valid header bytes: `0x08`, `0x0a`, `0x0c` and `0x0e`.

use crate::consts::WIRE_VERSION;
use crate::error::{Error, Result};

/// Version field position: the top five bits.
const VERSION_SHIFT: u8 = 3;

/// Bit-2 fingerprint flag mask.
const FINGERPRINT_FLAG_MASK: u8 = 0b0000_0100;

/// Bit-1 tie flag mask.
const TIE_FLAG_MASK: u8 = 0b0000_0010;

/// Reserved-bit mask: bit 0.
const RESERVED_MASK: u8 = 0b0000_0001;

/// The version in a content byte.
pub(crate) fn content_version(byte: u8) -> u8 {
    byte >> VERSION_SHIFT
}

/// Parsed mk1 bytecode header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BytecodeHeader {
    /// Version field, range 0..=31.
    pub version: u8,
    /// Bit 2: when `true`, `origin_fingerprint` is present in the payload.
    pub fingerprint_flag: bool,
    /// Bit 1: when `true`, a count and that many wallet ties are present in
    /// the payload; when `false`, neither is there.
    pub tie_flag: bool,
}

impl BytecodeHeader {
    /// Parse a single byte into a `BytecodeHeader`. Rejects any
    /// version but [`WIRE_VERSION`] and the reserved bit set.
    pub fn parse(byte: u8) -> Result<Self> {
        let version = content_version(byte);
        if version != WIRE_VERSION {
            return Err(Error::UnsupportedVersion(version));
        }
        if byte & RESERVED_MASK != 0 {
            return Err(Error::ReservedBitsSet);
        }
        Ok(BytecodeHeader {
            version,
            fingerprint_flag: byte & FINGERPRINT_FLAG_MASK != 0,
            tie_flag: byte & TIE_FLAG_MASK != 0,
        })
    }

    /// Serialize the header to its single-byte wire form.
    pub fn to_byte(self) -> u8 {
        let mut byte = (self.version & 0x1F) << VERSION_SHIFT;
        if self.fingerprint_flag {
            byte |= FINGERPRINT_FLAG_MASK;
        }
        if self.tie_flag {
            byte |= TIE_FLAG_MASK;
        }
        byte
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_first_bytes() {
        for (byte, fingerprint_flag, tie_flag) in [
            (0x08, false, false),
            (0x0a, false, true),
            (0x0c, true, false),
            (0x0e, true, true),
        ] {
            let h = BytecodeHeader::parse(byte).unwrap();
            assert_eq!(h.version, 1);
            assert_eq!(
                (h.fingerprint_flag, h.tie_flag),
                (fingerprint_flag, tie_flag)
            );
            assert_eq!(h.to_byte(), byte);
        }
    }

    /// Every other byte is refused: by its version, else by the reserved bit.
    #[test]
    fn every_other_byte_is_refused() {
        for byte in 0..=0xffu8 {
            match BytecodeHeader::parse(byte) {
                Ok(_) => assert!([0x08, 0x0a, 0x0c, 0x0e].contains(&byte), "{byte:#x}"),
                Err(Error::UnsupportedVersion(v)) => assert!(v == byte >> 3 && v != 1),
                Err(Error::ReservedBitsSet) => assert!(byte >> 3 == 1 && byte & 1 == 1),
                Err(e) => panic!("{byte:#x}: {e}"),
            }
        }
    }
}
