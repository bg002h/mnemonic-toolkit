//! `KeyCard` — the in-memory representation of a decoded MK card.
//!
//! Field semantics mirror the wire-format payload from
//! `design/SPEC_mk_v0_1.md` §3.2. The bytecode-layer encode/decode
//! lives in [`crate::bytecode`] (Phase 4); the string-layer wrapper
//! (BCH + chunking) wires up the public `encode`/`decode` functions
//! below in Phase 5.

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};

use crate::error::Result;

/// In-memory representation of one decoded MK card.
///
/// Per closure Q-8, `origin_fingerprint` is `Option<Fingerprint>`:
/// a card encoded with the bytecode-header fingerprint flag unset
/// (privacy-preserving mode) reconstructs to a `KeyCard` with
/// `origin_fingerprint = None`.
///
/// `#[non_exhaustive]` so future versions can add fields without
/// breaking external constructors.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyCard {
    /// The ties of the wallets that this card names, 4 bytes each
    /// (`design/SPEC_mk_v0_1.md` §3.3). Empty: the card names no wallet.
    ///
    /// A decoded card has them in strictly ascending order. `encode` sorts
    /// them and drops a repeated one. `md_codec::compute_wallet_tie` works out
    /// the tie of a wallet; this crate only carries it.
    pub wallet_ties: Vec<[u8; 4]>,

    /// Master-key fingerprint identifying the seed from which `xpub`
    /// was derived. Verbatim from BIP 380 origin notation `[fp/...]`.
    /// Optional per closure Q-8: encoders MAY omit (set bytecode-header
    /// bit 2 = 0) for the privacy-preserving mode.
    pub origin_fingerprint: Option<Fingerprint>,

    /// Derivation path from master to `xpub`. Encoded on the wire as a
    /// 1-byte indicator of the standard table, a 1-byte short path, an
    /// indicator with an account number, or `0xFE` and the written-out path.
    pub origin_path: DerivationPath,

    /// The BIP 32 extended public key. The wire format carries a
    /// 73-byte compact form (per closure Q-7); the in-memory `Xpub`
    /// is reconstructed at decode time using the locked rule:
    ///
    /// ```text
    /// depth        := component_count(origin_path)
    /// child_number := last_component(origin_path),
    ///                 or Normal{0} when origin_path is empty (depth-0 / no-path key)
    /// ```
    pub xpub: Xpub,

    /// The origin path is in its short form on the card (SPEC §3.5, Cases C
    /// and D). decode sets it; encode writes the short form when it is true,
    /// and refuses with Error::NoShortPath a path that has none.
    pub short_path: bool,
}

impl KeyCard {
    /// Construct a `KeyCard` from its four owned fields. `short_path` is
    /// `false`; set the field to write the path in its short form.
    ///
    /// `KeyCard` is `#[non_exhaustive]` so that future versions can
    /// add fields without breaking external callers; the constructor
    /// stays stable across additions because new fields land with
    /// `Default`-compatible values or new constructors.
    ///
    /// # Field invariants enforced at encode time
    ///
    /// `KeyCard::new` is intentionally permissive — field-level
    /// validation lives in [`crate::encode`] / [`crate::bytecode::encode_bytecode`].
    /// In particular:
    ///
    /// - `wallet_ties` MUST hold at most 255 different ties; the encoder
    ///   rejects more with [`crate::Error::TooManyWalletTies`]. An empty
    ///   vector makes a card that names no wallet.
    /// - `origin_path` MUST have at most [`crate::MAX_PATH_COMPONENTS`]
    ///   = 10 components when an explicit-path encoding would be used;
    ///   exceeding that yields [`crate::Error::PathTooDeep`].
    /// - each `origin_path` component's index MUST be below 2^31 in either
    ///   form; otherwise [`crate::Error::InvalidPathComponent`]
    /// - a depth-0 key MUST have parent fingerprint 00000000 and, when
    ///   `origin_fingerprint` is present, carry its own fingerprint (an
    ///   all-zero chain code may carry 00000000 instead); see
    ///   [`KeyCard::validate`]
    /// - a depth-1 key with a present `origin_fingerprint` MUST carry its
    ///   parent fingerprint there
    ///
    /// Callers that want a fail-fast constructor should validate
    /// these invariants before calling `new`, or simply rely on the
    /// encoder's rejection.
    pub fn new(
        wallet_ties: Vec<[u8; 4]>,
        origin_fingerprint: Option<Fingerprint>,
        origin_path: DerivationPath,
        xpub: Xpub,
    ) -> Self {
        Self {
            wallet_ties,
            origin_fingerprint,
            origin_path,
            xpub,
            short_path: false,
        }
    }

    /// Check this card against every rule `encode` enforces
    /// (`design/SPEC_mk_v0_1.md` §4), including the depth-0 and depth-1 key
    /// rules. A card that `decode` returned always passes; this is for a card
    /// put together with [`KeyCard::new`].
    pub fn validate(&self) -> Result<()> {
        crate::bytecode::encode::validate_card(self)
    }

    /// Serialize this card to its canonical pre-chunking bytecode.
    ///
    /// Deterministic pre-chunking bytecode; independent of the
    /// `chunk_set_id` framing (which lives in the string layer, and is
    /// derived FROM this payload — see `derive_chunk_set_id`). This is the
    /// same byte payload that [`crate::bytecode::encode_bytecode`] produces
    /// and that the conformance corpus pins as `canonical_bytecode_hex`; it
    /// is exposed here so a downstream consumer can obtain a stable,
    /// round-trippable identity for the card without reaching into the
    /// `bytecode` module or the random string framing.
    ///
    /// Reverse with [`KeyCard::from_canonical_payload_bytes`].
    ///
    /// # Errors
    ///
    /// A card that [`KeyCard::validate`] refuses has no canonical bytes: this
    /// returns the same error (e.g. [`crate::Error::TooManyWalletTies`],
    /// [`crate::Error::XpubOriginPathMismatch`]).
    pub fn canonical_payload_bytes(&self) -> Result<Vec<u8>> {
        crate::bytecode::encode_bytecode(self)
    }

    /// Reconstruct a `KeyCard` from its canonical pre-chunking bytecode.
    ///
    /// Inverse of [`KeyCard::canonical_payload_bytes`]; accepts exactly the
    /// byte payload that method emits (and that
    /// [`crate::bytecode::decode_bytecode`] consumes). Empty or malformed
    /// input is rejected cleanly with an [`crate::Error`] — never a panic.
    ///
    /// # Errors
    ///
    /// Surfaces the bytecode-layer validity rules of
    /// [`crate::bytecode::decode_bytecode`] (e.g.
    /// [`crate::Error::UnexpectedEnd`], [`crate::Error::TrailingBytes`],
    /// [`crate::Error::UnsupportedVersion`]).
    pub fn from_canonical_payload_bytes(bytes: &[u8]) -> Result<KeyCard> {
        crate::bytecode::decode_bytecode(bytes)
    }
}

/// Encode a `KeyCard` into one or more `mk1`-prefixed strings.
///
/// Multi-chunk encodings DERIVE the 20-bit `chunk_set_id` from the
/// payload (`top20(SHA-256(canonical_bytecode))`, MSB-first — see
/// [`crate::derive_chunk_set_id`]), so encoding the same card twice produces
/// byte-identical strings. Use [`encode_with_chunk_set_id`] to pin an
/// explicit value instead (collision fixtures, legacy re-encodings).
pub fn encode(card: &KeyCard) -> Result<Vec<String>> {
    crate::string_layer::encode(card)
}

/// Like [`encode`], with an explicit `chunk_set_id` override.
///
/// `chunk_set_id` MUST fit in 20 bits (`0..=0x000F_FFFF`); otherwise
/// returns [`crate::Error::ChunkedHeaderMalformed`]. The override is
/// only consulted on the chunked path; single-string encodings have no
/// `chunk_set_id` field.
pub fn encode_with_chunk_set_id(card: &KeyCard, chunk_set_id: u32) -> Result<Vec<String>> {
    crate::string_layer::encode_with_chunk_set_id(card, chunk_set_id)
}

/// Decode one or more `mk1`-prefixed strings into a `KeyCard`.
///
/// Up to four wrong characters in each string are corrected, and this function
/// does not say so. A caller that shows the card to a person reads the count
/// from [`crate::string_layer::decode_string`] (`corrections_applied`) for each
/// string and reports it, as `mk` does.
pub fn decode(strings: &[&str]) -> Result<KeyCard> {
    crate::string_layer::decode(strings)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sanity check: type signatures compile and the public API
    /// surface matches what the lib.rs re-exports expect. Real
    /// round-trip coverage at this layer lands in Phase 6.
    #[test]
    fn types_compile() {
        let _f: fn(&KeyCard) -> Result<Vec<String>> = encode;
        let _g: fn(&[&str]) -> Result<KeyCard> = decode;
    }
}
