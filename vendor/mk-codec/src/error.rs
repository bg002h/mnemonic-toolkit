//! Error type for `mk-codec`.
//!
//! Variants mirror the rejection conditions enumerated in
//! `design/SPEC_mk_v0_1.md` §4 ("Bytecode-Validity Rules") and
//! `bip/bip-mnemonic-key.mediawiki` §"Decoder validity rules". All
//! decoder-rejection paths in a future implementation MUST surface
//! one of these variants. Pre-BIP-submission, every variant is
//! required to map to at least one named negative test vector
//! (tracked as `decoder-error-variant-parity` in
//! `design/FOLLOWUPS.md`).

use bitcoin::bip32::{ChildNumber, Fingerprint};
use thiserror::Error;

/// All errors `mk-codec` can produce.
///
/// Marked `#[non_exhaustive]` so that future versions can add variants
/// without breaking external callers' exhaustive `match` arms.
#[non_exhaustive]
#[derive(Debug, Error)]
pub enum Error {
    // ── String-layer errors (codex32 plumbing, HRP, chunk-header) ───────────
    /// HRP is not `mk` or input is not a valid bech32-shaped string.
    #[error("invalid HRP: {0}")]
    InvalidHrp(String),

    /// Input string mixes ASCII upper- and lower-case in its data part.
    /// BIP 173 forbids mixed case to remove an entire class of
    /// transcription ambiguity; the rule is inherited verbatim by mk1's
    /// codex32-derived encoding.
    #[error("mixed case in input string")]
    MixedCase,

    /// A caller passed a non-five-bit symbol to the raw BCH encoder.
    #[error("invalid five-bit symbol at data-part offset {position}")]
    InvalidSymbol {
        /// Zero-based offset in the supplied symbols. Do not echo the data.
        position: usize,
    },

    /// Input string's data-part length is not a valid mk1 length:
    /// either below the regular-code minimum (14 5-bit symbols), in the
    /// reserved-invalid 94–95 gap between regular and long codes, or
    /// above the long-code maximum (108). The carried `usize` is the
    /// observed length; reported pessimistically to highlight which
    /// boundary the caller missed.
    #[error("invalid data-part length: {0}")]
    InvalidStringLength(usize),

    /// Input string's data part contains a character that is not in the
    /// 32-character bech32 alphabet (`qpzry9x8gf2tvdw0s3jn54khce6mua7l`).
    /// The offending character and its 0-indexed position within the
    /// data part are reported so a higher-level decoder report can
    /// surface a precise location for transcription-error feedback. The
    /// sentence counts from 1, and shows a character that does not print
    /// (an escape, a zero-width one) as `\u{..}`.
    #[error("invalid character {} at position {}, counted from 1 after mk1", shown(*ch), position + 1)]
    InvalidChar {
        /// The character that was not in the bech32 alphabet.
        ch: char,
        /// 0-indexed position within the data part (chars after `mk1`).
        position: usize,
    },

    /// BCH checksum could not be corrected within the per-code-variant
    /// substitution-correction capacity: 4 substitutions for both the
    /// regular and the long code (`t = 4`). The `8` is the *detection*
    /// radius (the codes' minimum distance is ≥ 9 — which is what permits
    /// t = 4 correction AND detection of up to 8 substitutions), not a
    /// correction capacity; an earlier note saying "8 for the long code"
    /// conflated detection with correction.
    #[error("BCH uncorrectable: {0}")]
    BchUncorrectable(String),

    /// Chunk-header card-type byte is not in {0x00 SingleString, 0x01 Chunked}.
    /// The 5-bit type field's reserved range 0x02..=0x1F MUST be rejected.
    #[error("mk1 type {0} is not one this release reads (it reads 0, 1)")]
    UnsupportedCardType(u8),

    /// 5-bit payload symbols, after BCH verification, do not byte-align
    /// (i.e., the trailing pad bits of the final 5-bit symbol are non-zero).
    /// Parallels md1's `MalformedPayloadPadding` rejection.
    #[error("malformed payload padding (5-bit symbols don't byte-align)")]
    MalformedPayloadPadding,

    /// For chunked input: chunks have inconsistent `chunk_set_id` values.
    /// Used at reassembly time to detect mixed-card-set inputs.
    #[error("chunk_set_id mismatch across chunks")]
    ChunkSetIdMismatch,

    /// For chunked input: malformed chunked-string header (e.g., total_chunks
    /// = 0 or > 32, chunk_index >= total_chunks, gaps or duplicates in the
    /// index sequence at reassembly).
    #[error("chunked-header malformed: {0}")]
    ChunkedHeaderMalformed(String),

    /// Decoder received a multi-string input whose `SingleString` and
    /// `Chunked` header variants disagree across the supplied list:
    /// either the first string is `SingleString` but additional strings
    /// follow (caught early in `pipeline::decode`), or the first chunk
    /// is `Chunked` but a later chunk in the list is `SingleString`
    /// (caught in `chunk::reassemble_from_chunks`). Distinct from
    /// [`Error::ChunkedHeaderMalformed`], which covers issues *within*
    /// a declared-chunked set (bad `chunk_index`, bad `total_chunks`,
    /// duplicates, gaps, etc.).
    #[error("mixed string-layer header types in input list")]
    MixedHeaderTypes,

    /// For chunked input: reassembled bytecode's trailing 4-byte
    /// `cross_chunk_hash` does not match `SHA-256(canonical_bytecode)[0..4]`.
    #[error("cross-chunk integrity hash mismatch")]
    CrossChunkHashMismatch,

    // ── Bytecode-layer errors (after string-layer reassembly) ────────────────
    /// The version is not [`crate::WIRE_VERSION`].
    #[error("mk1 version {0} is not one this release reads (it reads 1)")]
    UnsupportedVersion(u8),

    /// The reserved bit of the bytecode header (bit 0) was set.
    #[error("mk1: reserved bits are not 0")]
    ReservedBitsSet,

    /// The version on the strings and the version in their content differ.
    #[error("mk1: the strings say version {outer} and their content says version {inner}")]
    VersionDisagrees {
        /// The version in the string headers.
        outer: u8,
        /// The version in the first content byte.
        inner: u8,
    },

    /// The tie flag is set and the count of ties is 0.
    #[error("mk1: the card says that it names a wallet, and names none")]
    WalletTieCountZero,

    /// The wallet ties on the card are not strictly ascending: out of order, or
    /// one stands twice.
    #[error("mk1: the wallets on the card are not in order")]
    WalletTiesNotAscending,

    /// Encoder-side: the card names more different wallets than the count byte
    /// can hold.
    #[error("mk1: a card can name at most 255 wallets, not {0}")]
    TooManyWalletTies(usize),

    /// Origin-path indicator byte is outside the defined tables, that is, in
    /// the reserved range. (Per SPEC §3.5 the reserved indicators are 0x00,
    /// 0x09, 0x0C-0x10, 0x19, 0x1C-0x20, 0x2C-0x30, 0x3C-0x3F, 0x80-0xFD,
    /// and 0xFF. 0x16 — BIP 48 testnet nested-segwit
    /// multisig, `m/48'/1'/0'/1'` — was reserved-pending an md1 dictionary
    /// update in v0.1.x but has been ASSIGNED since v0.2.0; see
    /// `bytecode::path::STANDARD_PATHS` and FOLLOWUPS
    /// `md-path-dictionary-0x16-gap` (resolved by md-codec-v0.9.0 +
    /// mk-codec-v0.2.0).)
    #[error("invalid path indicator byte: 0x{0:02x}")]
    InvalidPathIndicator(u8),

    /// Encoder-side: `short_path` is true on a card whose origin path has no
    /// short form.
    #[error("mk1: this origin path has no short form")]
    NoShortPath,

    /// Explicit path declared `component_count > MAX_PATH_COMPONENTS`
    /// (closure Q-3 lock: max 10, was 32 in the pre-closure draft).
    #[error("path too deep: {0} components (max 10)")]
    PathTooDeep(u8),

    /// A path component's encoded value is invalid (e.g., out of BIP 32
    /// range, or hardened-bit set in an invalid position).
    #[error("invalid path component: {0}")]
    InvalidPathComponent(String),

    /// xpub `version` field doesn't match a known network's xpub prefix.
    #[error("invalid xpub version: 0x{0:08x}")]
    InvalidXpubVersion(u32),

    /// xpub `public_key` bytes do not parse as a valid compressed
    /// secp256k1 point. Realistically unreachable for inputs that
    /// pass BCH verification; surfaces hand-constructed inputs.
    #[error("invalid xpub public key: {0}")]
    InvalidXpubPublicKey(String),

    /// Decoder hit end-of-stream mid-field.
    #[error("unexpected end of bytecode")]
    UnexpectedEnd,

    /// Decoder finished consuming all expected fields but bytes remain.
    #[error("trailing bytes after xpub")]
    TrailingBytes,

    /// Canonical bytecode + cross-chunk hash exceeds the v0.1 capacity
    /// of `MAX_CHUNKS * CHUNKED_FRAGMENT_LONG_BYTES − CROSS_CHUNK_HASH_BYTES`
    /// (= 32 × 53 − 4 = 1692 bytes). Reachable only through pathological
    /// hand-constructed inputs; typical mk1 cards land well below this
    /// ceiling per `design/SPEC_mk_v0_1.md` §2.4.
    #[error(
        "card payload too large: bytecode_len = {bytecode_len} > max_supported = {max_supported}"
    )]
    CardPayloadTooLarge {
        /// Observed canonical-bytecode length in bytes.
        bytecode_len: usize,
        /// Maximum bytecode length the v0.1 chunking layer can carry.
        max_supported: usize,
    },

    /// Encoder-side invariant: the supplied `xpub`'s BIP-32 `depth` /
    /// `child_number` disagree with `origin_path` (`depth ≠` component
    /// count, or `child_number ≠` the terminal component). Compact-73
    /// reconstructs both fields from the path on decode, so emitting such a
    /// card would yield a different-metadata xpub. Rejected at encode to keep
    /// compact-73 genuinely lossless. The decoder cannot detect this (no
    /// on-wire depth) — see `design/SPEC_mk_v0_1.md` §4 (encoder-side
    /// invariant) and `design/SPEC_mk_depth_child_enforcement.md`.
    #[error(
        "xpub origin-path mismatch: the key was not made at this path. The key is at depth \
         {xpub_depth} and its last step is {}; the path has {}",
        step(xpub_child),
        path_end(*path_depth, path_child.as_ref())
    )]
    XpubOriginPathMismatch {
        /// `xpub.depth` as supplied.
        xpub_depth: u8,
        /// `component_count(origin_path)`.
        path_depth: u8,
        /// `xpub.child_number` as supplied.
        xpub_child: ChildNumber,
        /// Terminal component of `origin_path` (`None` for an empty path).
        path_child: Option<ChildNumber>,
    },

    /// A depth-0 key whose parent fingerprint is not 00000000 (BIP 32
    /// serializes a master key with a zero parent fingerprint). Refused at
    /// mint, at decode and by `KeyCard::validate`.
    #[error(
        "depth-0 key has parent fingerprint {parent_fingerprint}; \
         BIP 32 requires 00000000 for a master key"
    )]
    MasterParentFingerprintNonzero {
        /// `xpub.parent_fingerprint` as supplied (not 00000000).
        parent_fingerprint: Fingerprint,
    },

    /// A depth-0 card whose origin fingerprint is not the key's own. The one
    /// accepted exception is an all-zero chain code with origin fingerprint
    /// 00000000 (a key built from a raw WIF). Refused at mint, at decode and
    /// by `KeyCard::validate`.
    #[error(
        "origin fingerprint {origin_fingerprint} is not the depth-0 key's own \
         fingerprint {key_fingerprint}"
    )]
    MasterFingerprintMismatch {
        /// The card's `origin_fingerprint`.
        origin_fingerprint: Fingerprint,
        /// The key's own fingerprint (`xpub.fingerprint()`).
        key_fingerprint: Fingerprint,
    },

    /// A depth-1 card whose origin fingerprint is not the key's parent
    /// fingerprint (at depth 1 the parent is the master). Refused at mint, at
    /// decode and by `KeyCard::validate`.
    #[error(
        "origin fingerprint {origin_fingerprint} is not the depth-1 key's parent \
         fingerprint {parent_fingerprint}; at depth 1 the parent is the master"
    )]
    OriginParentFingerprintMismatch {
        /// The card's `origin_fingerprint`.
        origin_fingerprint: Fingerprint,
        /// `xpub.parent_fingerprint` as supplied.
        parent_fingerprint: Fingerprint,
    },
}

/// A character of the input as a message shows it: one that does not print is
/// written as `\u{..}`, so that none reaches a terminal raw.
fn shown(ch: char) -> String {
    match ch {
        '\'' | '"' | '\\' => ch.to_string(),
        _ => ch.escape_debug().to_string(),
    }
}

/// A path step, `0` or `0h`.
fn step(step: &ChildNumber) -> String {
    match step {
        ChildNumber::Normal { index } => format!("{index}"),
        ChildNumber::Hardened { index } => format!("{index}h"),
    }
}

/// The depth and the last step of an origin path.
fn path_end(depth: u8, last: Option<&ChildNumber>) -> String {
    match last {
        Some(last) => format!("depth {depth} and its last step is {}", step(last)),
        None => "no steps".to_string(),
    }
}

impl Error {
    /// The name of the variant, as the BIP's §"Decoder validity rules" and the
    /// conformance corpus (`expected_error_name`) write it. The name is fixed;
    /// the sentence that `Display` gives may change.
    pub fn name(&self) -> &'static str {
        match self {
            Error::InvalidHrp(_) => "InvalidHrp",
            Error::MixedCase => "MixedCase",
            Error::InvalidSymbol { .. } => "InvalidSymbol",
            Error::InvalidStringLength(_) => "InvalidStringLength",
            Error::InvalidChar { .. } => "InvalidChar",
            Error::BchUncorrectable(_) => "BchUncorrectable",
            Error::UnsupportedCardType(_) => "UnsupportedCardType",
            Error::MalformedPayloadPadding => "MalformedPayloadPadding",
            Error::ChunkSetIdMismatch => "ChunkSetIdMismatch",
            Error::ChunkedHeaderMalformed(_) => "ChunkedHeaderMalformed",
            Error::MixedHeaderTypes => "MixedHeaderTypes",
            Error::CrossChunkHashMismatch => "CrossChunkHashMismatch",
            Error::UnsupportedVersion(_) => "UnsupportedVersion",
            Error::ReservedBitsSet => "ReservedBitsSet",
            Error::VersionDisagrees { .. } => "VersionDisagrees",
            Error::WalletTieCountZero => "WalletTieCountZero",
            Error::WalletTiesNotAscending => "WalletTiesNotAscending",
            Error::TooManyWalletTies(_) => "TooManyWalletTies",
            Error::InvalidPathIndicator(_) => "InvalidPathIndicator",
            Error::NoShortPath => "NoShortPath",
            Error::PathTooDeep(_) => "PathTooDeep",
            Error::InvalidPathComponent(_) => "InvalidPathComponent",
            Error::InvalidXpubVersion(_) => "InvalidXpubVersion",
            Error::InvalidXpubPublicKey(_) => "InvalidXpubPublicKey",
            Error::UnexpectedEnd => "UnexpectedEnd",
            Error::TrailingBytes => "TrailingBytes",
            Error::CardPayloadTooLarge { .. } => "CardPayloadTooLarge",
            Error::XpubOriginPathMismatch { .. } => "XpubOriginPathMismatch",
            Error::MasterParentFingerprintNonzero { .. } => "MasterParentFingerprintNonzero",
            Error::MasterFingerprintMismatch { .. } => "MasterFingerprintMismatch",
            Error::OriginParentFingerprintMismatch { .. } => "OriginParentFingerprintMismatch",
        }
    }
}

/// `Result` alias used throughout `mk-codec`.
pub type Result<T> = core::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    /// Each variant carries enough information for its rendered Display
    /// to be diagnostic. Sanity-check the format strings render
    /// correctly for every parameterized variant.
    #[test]
    fn parameterized_variants_render() {
        let cases: Vec<(Error, &str)> = vec![
            (Error::InvalidHrp("mq".into()), "invalid HRP: mq"),
            (
                Error::BchUncorrectable(
                    "5 substitutions exceed long-code 4-correction limit".into(),
                ),
                "BCH uncorrectable: 5 substitutions exceed long-code 4-correction limit",
            ),
            (
                Error::UnsupportedCardType(0x05),
                "mk1 type 5 is not one this release reads (it reads 0, 1)",
            ),
            (
                Error::ChunkedHeaderMalformed("total_chunks = 0".into()),
                "chunked-header malformed: total_chunks = 0",
            ),
            (
                Error::InvalidXpubPublicKey("malformed compressed point".into()),
                "invalid xpub public key: malformed compressed point",
            ),
            (
                Error::UnsupportedVersion(0),
                "mk1 version 0 is not one this release reads (it reads 1)",
            ),
            (
                Error::InvalidPathIndicator(0x16),
                "invalid path indicator byte: 0x16",
            ),
            (
                Error::PathTooDeep(11),
                "path too deep: 11 components (max 10)",
            ),
            (
                Error::InvalidPathComponent("LEB128 overflow at component 3".into()),
                "invalid path component: LEB128 overflow at component 3",
            ),
            (
                Error::InvalidXpubVersion(0xDEADBEEF),
                "invalid xpub version: 0xdeadbeef",
            ),
            (
                Error::MasterParentFingerprintNonzero {
                    parent_fingerprint: Fingerprint::from([1, 1, 1, 1]),
                },
                "depth-0 key has parent fingerprint 01010101; BIP 32 requires 00000000 for a master key",
            ),
            (
                Error::MasterFingerprintMismatch {
                    origin_fingerprint: Fingerprint::from([0xde, 0xad, 0xbe, 0xef]),
                    key_fingerprint: Fingerprint::from([0x75, 0x1e, 0x76, 0xe8]),
                },
                "origin fingerprint deadbeef is not the depth-0 key's own fingerprint 751e76e8",
            ),
            (
                Error::OriginParentFingerprintMismatch {
                    origin_fingerprint: Fingerprint::from([0xde, 0xad, 0xbe, 0xef]),
                    parent_fingerprint: Fingerprint::from([0x75, 0x1e, 0x76, 0xe8]),
                },
                "origin fingerprint deadbeef is not the depth-1 key's parent fingerprint 751e76e8; at depth 1 the parent is the master",
            ),
        ];
        for (err, expected) in cases {
            assert_eq!(format!("{err}"), expected);
        }
    }

    // ── String-layer rejection coverage (per plan §3.2.4) ──────────────
    //
    // Phase 5 landed the string-layer code paths that produce
    // `CrossChunkHashMismatch`, `MalformedPayloadPadding`,
    // `ChunkSetIdMismatch`, and `ChunkedHeaderMalformed`. The detailed
    // reject scenarios live in `crate::string_layer::pipeline::tests`
    // and `crate::string_layer::chunk::tests`; the smoke checks here
    // assert that each variant is reachable through the public
    // `crate::decode` API rather than just the lower-level layer
    // helpers (the scaffolds documented in the plan §3.2.4 forward-
    // reference these tests).
    //
    // (Phase 4 retired the proposed `FingerprintFlagMismatch` variant:
    // structurally undetectable in the decoder under the closure-locked
    // wire format, since no length prefix lets the decoder distinguish
    // "flag set, fp present" from "flag unset, fp omitted." SPEC §4
    // rule 3 was reframed as an encoder-side invariant; see commit
    // log for Phase 4 review fixup.)

    /// Unparameterized variants render their static message verbatim.
    #[test]
    fn static_variants_render() {
        assert_eq!(
            format!("{}", Error::ReservedBitsSet),
            "mk1: reserved bits are not 0",
        );
        assert_eq!(
            format!("{}", Error::CrossChunkHashMismatch),
            "cross-chunk integrity hash mismatch",
        );
        assert_eq!(
            format!("{}", Error::ChunkSetIdMismatch),
            "chunk_set_id mismatch across chunks",
        );
        assert_eq!(
            format!("{}", Error::MixedHeaderTypes),
            "mixed string-layer header types in input list",
        );
        assert_eq!(
            format!("{}", Error::MalformedPayloadPadding),
            "malformed payload padding (5-bit symbols don't byte-align)",
        );
        assert_eq!(
            format!("{}", Error::WalletTieCountZero),
            "mk1: the card says that it names a wallet, and names none",
        );
        assert_eq!(
            format!("{}", Error::WalletTiesNotAscending),
            "mk1: the wallets on the card are not in order",
        );
        assert_eq!(
            format!("{}", Error::UnexpectedEnd),
            "unexpected end of bytecode",
        );
        assert_eq!(
            format!("{}", Error::TrailingBytes),
            "trailing bytes after xpub",
        );
    }
}
