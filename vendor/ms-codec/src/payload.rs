//! Payload type — v0.2: Entr (BIP-39 entropy) and Mnem (BIP-39 mnemonic with language).

use crate::consts::VALID_ENTR_LENGTHS;
use crate::error::{Error, Result};
use crate::tag::Tag;

/// v0.2 payload kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PayloadKind {
    /// BIP-39 entropy (16/20/24/28/32 B).
    Entr,
    /// BIP-39 mnemonic entropy with wordlist language tag (16/20/24/28/32 B entropy).
    Mnem,
    /// A hashlock preimage: exactly 32 B (SPEC_ms_hashlock §1).
    Preimage,
}

impl PayloadKind {
    /// The tag a SINGLE of this kind carries: `entr` for the two seed kinds,
    /// `hash` for a preimage. Decode CHECKS a single's tag against this; encode
    /// refuses to emit a mismatch (SPEC_ms_hashlock §1 rule 2).
    pub fn single_tag(self) -> crate::tag::Tag {
        match self {
            PayloadKind::Entr | PayloadKind::Mnem => crate::tag::Tag::ENTR,
            PayloadKind::Preimage => crate::tag::Tag::HASH,
        }
    }
}

/// v0.1 payload.
///
/// Owned bytes are scrubbed on drop (enum-level `zeroize::ZeroizeOnDrop`), and `Debug` never prints
/// them. Borrow with [`Self::as_bytes`], or transfer ownership with [`Self::into_entropy`] /
/// [`Self::into_preimage`], which hand the same allocation to a wiping owner. Callers remain
/// responsible for any copies they make; a by-value `match` that moves a field out no longer compiles.
#[derive(Clone, PartialEq, Eq, zeroize::ZeroizeOnDrop)]
#[non_exhaustive]
pub enum Payload {
    /// A hashlock preimage, exactly 32 bytes; scrubbed on drop (SPEC_ms_hashlock §3).
    Preimage(zeroize::Zeroizing<[u8; 32]>),
    /// BIP-39 entropy. Length MUST be in {16, 20, 24, 28, 32} bytes
    /// (bijective with BIP-39 word counts {12, 15, 18, 21, 24}).
    ///
    /// **Caller responsibility:** ms-codec does NOT check the statistical
    /// quality of these bytes. Callers are responsible for sourcing entropy
    /// from a vetted CSPRNG, or from a BIP-39 mnemonic the user already trusts.
    /// FIPS-style entropy-quality checks would slow encoding and provide false
    /// assurance — they cannot detect attacker-supplied "pseudo-random" seeds
    /// crafted to pass standard randomness tests. See SPEC §3.6.
    Entr(Vec<u8>),
    /// BIP-39 mnemonic entropy with wordlist language tag. On-wire payload:
    /// `[0x02][language_byte][entropy:N]` where `language_byte` indexes into
    /// `consts::MNEM_LANGUAGE_NAMES` (0 = English, 1 = Japanese, …, 9 = Portuguese).
    /// Entropy length MUST be in {16, 20, 24, 28, 32} bytes.
    Mnem {
        /// BIP-39 wordlist language index (0..=9).
        language: u8,
        /// BIP-39 entropy bytes (16/20/24/28/32 B).
        entropy: Vec<u8>,
    },
}

impl std::fmt::Debug for Payload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Payload")
            .field("kind", &self.kind())
            .field("bytes", &"[REDACTED]")
            .finish()
    }
}

impl Payload {
    /// Transfer ownership of seed entropy, keeping the allocation and its wipe-on-drop guarantee.
    /// `Some((bytes, None))` for Entr, `Some((bytes, Some(language_byte)))` for Mnem, `None` for a
    /// hashlock preimage (never seed entropy).
    pub fn into_entropy(mut self) -> Option<(zeroize::Zeroizing<Vec<u8>>, Option<u8>)> {
        match &mut self {
            Self::Entr(bytes) => Some((zeroize::Zeroizing::new(std::mem::take(bytes)), None)),
            Self::Mnem { language, entropy } => Some((
                zeroize::Zeroizing::new(std::mem::take(entropy)),
                Some(*language),
            )),
            Self::Preimage(_) => None,
        }
    }

    /// Transfer a hashlock preimage into a wiping owner; `None` for a seed payload.
    pub fn into_preimage(mut self) -> Option<zeroize::Zeroizing<[u8; 32]>> {
        match &mut self {
            Self::Preimage(x) => Some(std::mem::take(x)),
            _ => None,
        }
    }

    /// Validate the payload's intrinsic structure (byte length for Entr/Mnem;
    /// language code range for Mnem).
    /// Encoder MUST call this before emitting; decoder calls it after extracting
    /// the payload bytes following the prefix byte.
    pub fn validate(&self) -> Result<()> {
        match self {
            // A preimage's length is structural in the variant (SPEC_ms_hashlock §3).
            Payload::Preimage(_) => Ok(()),
            Payload::Entr(data) => {
                if !VALID_ENTR_LENGTHS.contains(&data.len()) {
                    return Err(Error::PayloadLengthMismatch {
                        tag: *Tag::ENTR.as_bytes(),
                        expected: VALID_ENTR_LENGTHS,
                        got: data.len(),
                    });
                }
                Ok(())
            }
            Payload::Mnem { language, entropy } => {
                // The length of the kind before the fields of the kind (R69).
                if !VALID_ENTR_LENGTHS.contains(&entropy.len()) {
                    return Err(Error::PayloadLengthMismatch {
                        tag: *Tag::ENTR.as_bytes(),
                        expected: VALID_ENTR_LENGTHS,
                        got: entropy.len(),
                    });
                }
                if *language >= 10 {
                    return Err(Error::MnemUnknownLanguage(*language));
                }
                Ok(())
            }
        }
    }

    /// The PayloadKind discriminant.
    pub fn kind(&self) -> PayloadKind {
        match self {
            Payload::Entr(_) => PayloadKind::Entr,
            Payload::Mnem { .. } => PayloadKind::Mnem,
            Payload::Preimage(_) => PayloadKind::Preimage,
        }
    }

    /// Borrow the inner entropy byte slice.
    /// For `Payload::Mnem`, returns the entropy bytes only (without prefix or language byte).
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Payload::Entr(data) => data,
            Payload::Mnem { entropy, .. } => entropy,
            Payload::Preimage(x) => &x[..],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- Mnem failing tests (written before impl per TDD) ---

    #[test]
    fn mnem_valid_language_and_entropy_accepts() {
        let p = Payload::Mnem {
            language: 1,
            entropy: vec![0u8; 16],
        };
        assert!(matches!(p.validate(), Ok(())));
    }

    #[test]
    fn mnem_language_10_rejects() {
        let p = Payload::Mnem {
            language: 10,
            entropy: vec![0u8; 16],
        };
        assert!(matches!(p.validate(), Err(Error::MnemUnknownLanguage(10))));
    }

    #[test]
    fn mnem_language_0x10_rejects() {
        let p = Payload::Mnem {
            language: 0x10,
            entropy: vec![0u8; 16],
        };
        assert!(matches!(
            p.validate(),
            Err(Error::MnemUnknownLanguage(0x10))
        ));
    }

    #[test]
    fn mnem_bad_entropy_length_rejects() {
        let p = Payload::Mnem {
            language: 0,
            entropy: vec![0u8; 17],
        };
        assert!(matches!(
            p.validate(),
            Err(Error::PayloadLengthMismatch { .. })
        ));
    }

    #[test]
    fn mnem_kind_returns_mnem() {
        let p = Payload::Mnem {
            language: 0,
            entropy: vec![0u8; 16],
        };
        assert_eq!(p.kind(), PayloadKind::Mnem);
    }

    // --- Entr tests (pre-existing) ---

    #[test]
    fn entr_accepts_all_bip39_lengths() {
        for len in [16usize, 20, 24, 28, 32] {
            let p = Payload::Entr(vec![0u8; len]);
            p.validate()
                .unwrap_or_else(|e| panic!("expected ok for len {}, got {:?}", len, e));
        }
    }

    #[test]
    fn entr_rejects_off_by_one_lengths() {
        for len in [15usize, 17, 19, 21, 23, 25, 31, 33] {
            let p = Payload::Entr(vec![0u8; len]);
            assert!(
                matches!(p.validate(), Err(Error::PayloadLengthMismatch { .. })),
                "expected reject for len {}",
                len
            );
        }
    }

    #[test]
    fn entr_rejects_zero_length() {
        let p = Payload::Entr(vec![]);
        assert!(matches!(
            p.validate(),
            Err(Error::PayloadLengthMismatch { .. })
        ));
    }

    #[test]
    fn kind_returns_entr() {
        assert_eq!(Payload::Entr(vec![0u8; 16]).kind(), PayloadKind::Entr);
    }
}
