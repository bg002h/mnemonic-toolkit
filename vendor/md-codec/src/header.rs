//! Single-payload header (7 bits), SPEC_versioning v0.1 section 2.
//!
//!   `[version:5][chunked=0:1][divergent-paths:1]`, MSB first.
//!
//! The first 5-bit symbol is the version number and nothing else is in it; the
//! chunked flag is the first bit after it, here and in the 38-bit chunk header
//! (`chunk.rs`). A version other than [`Header::VERSION`] is refused with
//! `Error::WireVersionMismatch`, before the flag and before any field.

use crate::bitstream::{BitReader, BitWriter};
use crate::error::Error;

/// 7-bit single-payload header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// Wire-format version (5 bits).
    pub version: u8,
    /// false = shared origin path, true = divergent per-`@N` paths.
    pub divergent_paths: bool,
}

impl Header {
    /// The one version this release writes and reads.
    pub const VERSION: u8 = 1;

    /// Versions this build decodes.
    pub fn is_supported_version(v: u8) -> bool {
        v == Self::VERSION
    }

    /// The one version check: the first 5-bit symbol of any string or payload.
    pub(crate) fn check_version(v: u8) -> Result<(), Error> {
        if !Self::is_supported_version(v) {
            return Err(Error::WireVersionMismatch { got: v });
        }
        Ok(())
    }

    /// Encode the 7-bit header into the bit stream.
    pub fn write(&self, w: &mut BitWriter) {
        w.write_bits(u64::from(self.version & 0b1_1111), 5);
        w.write_bits(0, 1); // chunked = 0
        w.write_bits(u64::from(self.divergent_paths), 1);
    }

    /// Decode the 7-bit header from the bit stream. The version is checked
    /// first, then the chunked flag.
    pub fn read(r: &mut BitReader) -> Result<Self, Error> {
        let version = r.read_bits(5)? as u8;
        Self::check_version(version)?;
        if r.read_bits(1)? != 0 {
            return Err(Error::MalformedHeader {
                detail: "a chunk where a card header belongs".into(),
            });
        }
        let divergent_paths = r.read_bits(1)? != 0;
        Ok(Self {
            version,
            divergent_paths,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(divergent_paths: bool) {
        let h = Header {
            version: Header::VERSION,
            divergent_paths,
        };
        let mut w = BitWriter::new();
        h.write(&mut w);
        assert_eq!(w.bit_len(), 7);
        let bytes = w.into_bytes();
        let mut r = BitReader::new(&bytes);
        assert_eq!(Header::read(&mut r).unwrap(), h);
    }

    #[test]
    fn header_round_trip_shared() {
        round_trip(false);
    }

    #[test]
    fn header_round_trip_divergent() {
        round_trip(true);
    }

    /// Every version but 1 is refused by name, whatever follows it.
    #[test]
    fn header_rejects_version_mismatch() {
        for v in (0u8..32).filter(|v| *v != 1) {
            for tail in [0u8, 0b111] {
                let bytes = vec![(v << 3) | tail];
                let mut r = BitReader::new(&bytes);
                assert_eq!(
                    Header::read(&mut r),
                    Err(Error::WireVersionMismatch { got: v })
                );
            }
        }
    }

    #[test]
    fn header_common_case_byte_value() {
        // version=1, chunked=0, divergent_paths=false => 0b00001_0_0_0
        let h = Header {
            version: Header::VERSION,
            divergent_paths: false,
        };
        let mut w = BitWriter::new();
        h.write(&mut w);
        assert_eq!(w.into_bytes(), vec![0x08]);
    }
}
