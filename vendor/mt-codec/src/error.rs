//! `mt-codec`'s error type.
//!
//! Every variant carries **the value that caused it**, because §8 promises each
//! refusal names its own number and `mt-cli` cannot name what the codec did not
//! hand it.

use thiserror::Error;

/// What can go wrong reading or writing `mt1`.
#[derive(Debug, Error, PartialEq, Eq, Clone)]
pub enum Error {
    /// The transaction id must be a complete hexadecimal display string.
    #[error("expected a transaction id of 64 hexadecimal characters (received {len} bytes)")]
    InvalidTxid {
        /// Length of the supplied input, without echoing its contents.
        len: usize,
    },

    /// A symbol supplied to the BCH encoder does not fit in five bits.
    #[error("symbol {value} at data-part offset {position} is outside 0..=31")]
    InvalidSymbol {
        /// Zero-based symbol offset.
        position: usize,
        /// Supplied symbol value.
        value: u8,
    },

    /// A character outside bech32's alphabet. `1`, `b`, `i` and `o` are absent
    /// from the charset precisely because they are confusable when engraved.
    ///
    /// **`position` is a 0-based offset into the DATA PART**, which is the
    /// codec's natural coordinate. `mt-cli` converts it to the 1-based
    /// whole-string position §1.1 requires for anything a human reads — the
    /// codec does not know about `mt1` prefixes or grouping, and a report that
    /// mixed the two coordinate systems is how an operator gets sent to the
    /// wrong character.
    #[error("character {ch:?} at data-part offset {position} is not in the bech32 alphabet")]
    InvalidChar {
        /// The offending character.
        ch: char,
        /// 0-based offset into the data part.
        position: usize,
    },

    /// Too short to contain a header and a checksum.
    #[error(
        "string is {len} symbols; a header ({header}) plus a checksum ({checksum}) needs at least {min}"
    )]
    TooShort {
        /// Symbols present in the data part.
        len: usize,
        /// Header width in symbols.
        header: usize,
        /// Checksum width in symbols.
        checksum: usize,
        /// The minimum that could parse.
        min: usize,
    },

    /// The BCH checksum does not hold and correction could not repair it.
    ///
    /// Carries how many symbols correction *did* fix before giving up, because
    /// §1.1 requires `verify` to report its margin rather than only a verdict:
    /// a chunk repaired four times is one scratch from unrecoverable.
    #[error("checksum invalid; correction repaired {corrected} of at most {budget} symbols")]
    ChecksumFailed {
        /// Symbols corrected before the attempt failed.
        corrected: usize,
        /// The per-chunk correction budget, `t`.
        budget: usize,
    },

    /// A wire `version` this build does not read, on a string whose checksum
    /// holds.
    #[error("mt1 version {found} is not one this release reads (it reads {known})")]
    UnknownVersion {
        /// The version read from the header.
        found: u8,
        /// The version this build writes.
        known: u8,
    },

    /// `index` is not less than `count`.
    #[error("chunk index {index} is out of range for a set of {count}")]
    IndexOutOfRange {
        /// The offending index, as it appears on the wire (0-based).
        index: usize,
        /// The set size read from the header.
        count: usize,
    },

    /// Chunks in one set disagree about which set they belong to.
    #[error("chunk set id mismatch: expected {expected:#07x}, chunk {index} carries {found:#07x}")]
    SetIdMismatch {
        /// The id the rest of the set carries.
        expected: u32,
        /// The id this chunk carries.
        found: u32,
        /// 1-based chunk number, as printed to a human.
        index: usize,
    },

    /// Chunks in one set disagree about how many chunks the set has.
    #[error("chunk set size mismatch: expected {expected} chunks, chunk {index} carries {found}")]
    CountMismatch {
        /// The count the first readable chunk carries.
        expected: usize,
        /// The count this chunk carries.
        found: usize,
        /// 1-based chunk number, as printed to a human.
        index: usize,
    },

    /// A chunk is missing from the set.
    #[error("chunk {missing} of {count} is missing")]
    MissingChunk {
        /// 1-based chunk number.
        missing: usize,
        /// The set size.
        count: usize,
    },

    /// Two chunks claim the same index and cannot be reconciled.
    ///
    /// Only raised for the genuinely ambiguous case: several candidates whose
    /// checksums all hold and whose payloads differ. A single valid candidate
    /// wins, and byte-identical duplicates are accepted silently — §1.8 tells
    /// operators to cut spare copies, so refusing them would refuse the one
    /// mitigation the spec offers.
    #[error("chunk {index} has {candidates} distinct valid candidates; cannot choose")]
    AmbiguousChunk {
        /// 1-based chunk number.
        index: usize,
        /// How many distinct valid byte strings claim it.
        candidates: usize,
    },

    /// The reassembled transaction does not re-derive the set's content id.
    ///
    /// **This identifies the transaction; it does not prove every byte.** The
    /// content id is the txid, which is blind to the witness region — so damage
    /// there re-derives the expected id and passes. Error correction is BCH's
    /// job, per chunk.
    #[error(
        "reassembled transaction does not match the set's content id {expected:#07x} (derived {derived:#07x})"
    )]
    ContentIdMismatch {
        /// The id every chunk header carries.
        expected: u32,
        /// The id derived from the reassembled bytes.
        derived: u32,
    },

    /// A payload too large for the count field to address.
    #[error("payload of {len} bytes needs {needed} chunks; the header addresses at most {max}")]
    TooManyChunks {
        /// Payload length in bytes.
        len: usize,
        /// Chunks required.
        needed: usize,
        /// The header's ceiling.
        max: usize,
    },

    /// BCH correction could not repair the string within `t = 4`.
    ///
    /// Carries the decoder's own account, because §1.1 requires `verify` to
    /// report **how much of its budget it spent**, not merely a verdict: a chunk
    /// repaired four times passes while sitting one scratch from unrecoverable.
    #[error("BCH correction failed: {0}")]
    BchUncorrectable(String),

    /// The data part is not a length any `mt1` string can have.
    #[error("data part of {0} symbols is not a valid mt1 length")]
    InvalidStringLength(usize),

    /// A complete set whose BCH-valid chunks are not §3b's balanced split of the
    /// total payload. A conforming encoder never writes such a set, so it is
    /// hand-built or from another implementation. Carries the plan so the
    /// refusal names the numbers.
    #[error(
        "chunk {index} of {count} has payload length {found}; §3b's balanced split of a {total}-byte payload gives count {planned_count}, bytes per chunk {bytes_per_chunk}, last chunk {last_chunk_bytes}"
    )]
    ChunkLengthMismatch {
        /// 1-based number of the first chunk that departs from the plan.
        index: usize,
        /// The set size from the headers.
        count: usize,
        /// That chunk's payload length in bytes.
        found: usize,
        /// The set's total payload length in bytes.
        total: usize,
        /// Chunks §3b plans for `total`.
        planned_count: usize,
        /// §3b's bytes per chunk for `total`.
        bytes_per_chunk: usize,
        /// §3b's last-chunk length for `total`.
        last_chunk_bytes: usize,
    },

    /// A PARTIAL set whose chunk lengths no conforming encoder writes for a
    /// set of `count` (`SPEC_mt_v0_1.md` decision 1f): non-final chunks of
    /// different lengths, or a length no total splitting into `count` chunks
    /// gives. Only [`crate::pipeline::decode_partial`] returns it.
    #[error(
        "chunk {index} of {count} has payload length {found}, which no balanced split of a {count}-chunk set gives beside the other chunks present"
    )]
    PartialChunkLength {
        /// 1-based number of the chunk that cannot fit.
        index: usize,
        /// The set size from the headers.
        count: usize,
        /// That chunk's payload length in bytes.
        found: usize,
    },

    /// Mixed case. Normalisation is free, so `mt` lowercases input before
    /// anything else — but a *string* mixing cases is not a string this codec
    /// will silently reinterpret.
    #[error("string mixes upper and lower case")]
    MixedCase,

    /// Missing or wrong human-readable part. Carries the string as seen.
    #[error("not an mt1 string: {0:?}")]
    InvalidHrp(String),
}

/// `mt-codec`'s result alias.
pub type Result<T> = core::result::Result<T, Error>;
