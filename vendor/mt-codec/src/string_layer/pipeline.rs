//! Bytes ↔ `mt1` strings: the layer that joins header, chunking and BCH.
//!
//! This is the whole of `mt-codec`'s public behaviour. Everything a human reads
//! — reports, warnings, refusals, positions counted from 1 — belongs to
//! `mt-cli`; this module deals in bytes and symbols only.

use crate::consts::{
    CHECKSUM_SYMBOLS, HEADER_SYMBOLS, HRP, INVARIANT_PREFIX_SYMBOLS, MT_REGULAR_CONST, VERSION,
};
use crate::error::{Error, Result};
use crate::string_layer::bch::{
    ALPHABET, bch_create_checksum_regular, bch_verify_regular, bytes_to_5bit,
};
use crate::string_layer::chunk::{self, Chunking};
use crate::string_layer::header::ChunkHeader;

/// Top 20 bits of a wtxid **in its display form** — the content id (§10.13 c).
///
/// The display form is the byte-reversed one a user reads, and "which 20 bits,
/// from which end" is exactly where two implementations diverge silently. So
/// this takes the display string rather than raw bytes, and takes it as the
/// caller already has it.
pub fn content_id_from_wtxid_display(wtxid_hex: &str) -> Result<u32> {
    let invalid = Error::InvalidWtxid {
        len: wtxid_hex.len(),
    };
    if wtxid_hex.len() != 64 || !wtxid_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid);
    }
    u32::from_str_radix(&wtxid_hex[..5], 16).map_err(|_| invalid)
}

/// Render one chunk as an `mt1…` string.
fn encode_chunk(header: ChunkHeader, payload: &[u8]) -> String {
    let mut data = Vec::with_capacity(HEADER_SYMBOLS + 64);
    data.extend_from_slice(&header.to_symbols());
    data.extend_from_slice(&bytes_to_5bit(payload));
    let checksum = bch_create_checksum_regular(HRP, &data);
    data.extend_from_slice(&checksum);

    let mut s = String::with_capacity(HRP.len() + 1 + data.len());
    s.push_str(HRP);
    s.push('1');
    for sym in &data {
        s.push(ALPHABET[*sym as usize] as char);
    }
    s
}

/// Encode a transaction into the full `mt1` string set.
///
/// `wtxid_display` is the transaction's wtxid as a user sees it. The caller
/// supplies it rather than this crate computing it, because §10.13(c) settles
/// *which* transaction's wtxid is meant — the **extracted** one — and that is a
/// PSBT question `mt-cli` owns.
pub fn encode(payload: &[u8], wtxid_display: &str) -> Result<Vec<String>> {
    let set_id = content_id_from_wtxid_display(wtxid_display)?;
    let plan = chunk::plan(payload.len())?;
    (0..plan.count)
        .map(|index| {
            let header = ChunkHeader::new(set_id, plan.count, index)?;
            Ok(encode_chunk(header, &payload[chunk::range(plan, index)]))
        })
        .collect()
}

/// Strip `mt1`, lowercase, and return the data-part symbols.
fn to_symbols(s: &str) -> Result<Vec<u8>> {
    let lower = s.trim().to_ascii_lowercase();
    let rest = lower
        .strip_prefix(HRP)
        .and_then(|r| r.strip_prefix('1'))
        .ok_or_else(|| Error::InvalidHrp(s.to_string()))?;
    rest.chars()
        .enumerate()
        .map(|(i, c)| {
            ALPHABET
                .iter()
                .position(|&a| a as char == c)
                .map(|v| v as u8)
                .ok_or(Error::InvalidChar { ch: c, position: i })
        })
        .collect()
}

/// One decoded chunk, before reassembly.
///
/// `#[non_exhaustive]` since 0.3.0: it carries the corrected symbols in a
/// private field (read with [`Self::symbols`]), so it cannot be built as a
/// struct literal outside this crate.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct DecodedChunk {
    /// Its header.
    pub header: ChunkHeader,
    /// Its payload bytes, trimmed to the length the chunking rule dictates.
    pub payload: Vec<u8>,
    /// How many symbols BCH had to repair. **Zero is the ordinary case**, and
    /// anything approaching `t = 4` is what §1.1 requires `verify` to report:
    /// a chunk at its limit is one scratch from unrecoverable.
    pub corrected: usize,
    /// **Where** the repairs were, as 0-based offsets into the data part.
    ///
    /// Carried because §1.1 requires the margin report to LOCALISE corrections,
    /// not just count them: `pos 29 read v corrected to d` is a claim an operator
    /// settles against the steel in seconds, and counts alone leave them nothing
    /// to compare. `mt-cli` converts these to 1-based whole-string positions.
    pub corrected_positions: Vec<usize>,
    /// The symbol that was **read** at each corrected position, before repair,
    /// in the same order as `corrected_positions`.
    ///
    /// Without it the margin report can say *where* it repaired but not *what
    /// it repaired away* — and `pos 41 read v, corrected to d` is a claim an
    /// operator settles against the steel in seconds, while a bare position
    /// leaves them nothing to compare. **It is also the only way to tell a
    /// mis-cut from a mis-READ:** if the steel really says `d`, the plate is
    /// fine and the typist slipped.
    pub corrected_from: Vec<u8>,
    /// The symbol BCH put there instead, in the same order.
    ///
    /// Stored beside `corrected_from` rather than re-derived from the payload,
    /// so the pair is atomic: a re-derivation is a second implementation of the
    /// symbol layout, free to disagree with the first.
    pub corrected_to: Vec<u8>,
    /// The first `INVARIANT_PREFIX_SYMBOLS` (8) symbols of the data part
    /// **after** BCH correction, as lowercase charset characters, without
    /// `mt1`. Read from the same symbol array the header is built from, so it
    /// agrees with `header` by construction.
    pub invariant_prefix: String,
    /// 1-based place in the input of the string this chunk was read from (the
    /// number `Unreadable.input_position` prints). `decode_chunk` leaves it 0;
    /// `decode` sets it, and a duplicate keeps the position of the copy kept.
    pub input_position: usize,
    /// The data-part symbols AFTER correction, checksum included: what
    /// [`Self::corrected_string`] spells.
    symbols: Vec<u8>,
}

impl DecodedChunk {
    /// The data-part symbols after BCH correction, header to checksum.
    pub fn symbols(&self) -> &[u8] {
        &self.symbols
    }

    /// The string BCH corrected the input to: `mt1` and the corrected
    /// symbols, lowercase, ungrouped.
    pub fn corrected_string(&self) -> String {
        spell(&self.symbols)
    }

    /// The string a conforming encoder writes for this chunk's header and
    /// payload. It equals [`Self::corrected_string`] unless the string's
    /// padding bits are not zero, which no conforming encoder writes.
    pub fn canonical_string(&self) -> String {
        encode_chunk(self.header, &self.payload)
    }

    /// Does re-encoding give back the corrected string? `mt repair` prints
    /// only chunks that do (`SPEC_mt_v0_1.md` decision 1f).
    pub fn is_canonical(&self) -> bool {
        self.corrected_string() == self.canonical_string()
    }
}

/// A chunk the set carried **twice**, and what `mt` did about it.
///
/// §1.8's advice is to cut a second copy, so duplicates are the *expected*
/// state of a well-kept drawer rather than an anomaly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Duplicate {
    /// 0-based chunk index. `mt-cli` renders it 1-based.
    pub index: usize,
    /// Corrections the copy `mt` KEPT needed.
    pub kept_corrections: usize,
    /// Corrections the copy `mt` DISCARDED needed.
    pub discarded_corrections: usize,
}

/// A string `mt` could not read at all, and which copy saved the set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreadable {
    /// 1-based position in the input, which is what the operator can point at.
    pub input_position: usize,
    /// Why it could not be read.
    pub reason: String,
}

/// Everything `decode` learnt, not merely the bytes.
///
/// **A tuple would have hidden the last two fields**, and they are the two an
/// operator holding steel most needs: which plate is closest to unrecoverable,
/// and which one `mt` stopped trusting.
#[derive(Debug, Clone)]
pub struct DecodedSet {
    /// The reassembled transaction bytes.
    pub bytes: Vec<u8>,
    /// The chunk `mt` used for each index, in index order.
    pub chunks: Vec<DecodedChunk>,
    /// Duplicates resolved, in index order.
    pub duplicates: Vec<Duplicate>,
    /// Strings that could not be read, whose chunks came from another copy.
    pub unreadable: Vec<Unreadable>,
}

/// One string whose checksum holds, as written or after correction. Nothing
/// past the checksum has been read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CheckedString {
    symbols: Vec<u8>,
    /// How many symbols were corrected.
    pub corrected: usize,
    corrected_positions: Vec<usize>,
    corrected_from: Vec<u8>,
    corrected_to: Vec<u8>,
}

impl CheckedString {
    /// The version: the first symbol of the data part.
    pub fn version(&self) -> u8 {
        // A verified string holds at least the checksum, so it has a symbol.
        self.symbols.first().copied().unwrap_or(0)
    }

    /// The string with the corrections applied.
    pub fn corrected_string(&self) -> String {
        spell(&self.symbols)
    }

    /// The refusal of a version this release does not read.
    pub fn unread_version(&self) -> Option<Error> {
        (self.version() != VERSION).then(|| Error::UnknownVersion {
            found: self.version(),
            known: VERSION,
        })
    }
}

fn spell(symbols: &[u8]) -> String {
    let mut s = String::with_capacity(HRP.len() + 1 + symbols.len());
    s.push_str(HRP);
    s.push('1');
    for &v in symbols {
        s.push(ALPHABET[usize::from(v)] as char);
    }
    s
}

/// Alphabet and checksum only, correcting up to `t = 4`. The header is not
/// read, so a string of any version passes.
pub fn check_string(s: &str) -> Result<CheckedString> {
    checked(to_symbols(s)?)
}

fn checked(symbols: Vec<u8>) -> Result<CheckedString> {
    // Try the string AS WRITTEN first (§1.1e): correction is a repair attempted
    // on failure, never a preprocessing pass.
    if symbols.len() > CHECKSUM_SYMBOLS && bch_verify_regular(HRP, &symbols) {
        return Ok(CheckedString {
            symbols,
            corrected: 0,
            corrected_positions: Vec::new(),
            corrected_from: Vec::new(),
            corrected_to: Vec::new(),
        });
    }
    let r = crate::string_layer::bch::bch_correct_regular(HRP, &symbols)?;
    // `corrected_positions` index into the same array that was handed in, so
    // the pre-repair symbol is read from the ORIGINAL here.
    let corrected_from: Vec<u8> = r
        .corrected_positions
        .iter()
        .filter_map(|&i| symbols.get(i).copied())
        .collect();
    let corrected_to: Vec<u8> = r
        .corrected_positions
        .iter()
        .filter_map(|&i| r.data.get(i).copied())
        .collect();
    Ok(CheckedString {
        symbols: r.data,
        corrected: r.corrections_applied,
        corrected_positions: r.corrected_positions,
        corrected_from,
        corrected_to,
    })
}

/// Parse and checksum-verify one `mt1` string, correcting up to `t = 4`.
///
/// The order is: alphabet and checksum, then the version, then the header.
pub fn decode_chunk(s: &str, plan: Option<Chunking>) -> Result<DecodedChunk> {
    let symbols = to_symbols(s)?;
    if symbols.len() < HEADER_SYMBOLS + CHECKSUM_SYMBOLS {
        // Too short for a header. The version still comes first, where the
        // checksum holds.
        let too_short = Error::TooShort {
            len: symbols.len(),
            header: HEADER_SYMBOLS,
            checksum: CHECKSUM_SYMBOLS,
            min: HEADER_SYMBOLS + CHECKSUM_SYMBOLS,
        };
        return Err(checked(symbols)
            .ok()
            .and_then(|c| c.unread_version())
            .unwrap_or(too_short));
    }
    let checked = checked(symbols)?;
    if let Some(e) = checked.unread_version() {
        return Err(e);
    }
    let CheckedString {
        symbols,
        corrected,
        corrected_positions,
        corrected_from,
        corrected_to,
    } = checked;

    let header = ChunkHeader::from_symbols(&symbols)?;
    let body = &symbols[HEADER_SYMBOLS..symbols.len() - CHECKSUM_SYMBOLS];
    // An integral byte payload may leave up to four bits in the final
    // symbol. A whole unused symbol is not padding, even if it is zero.
    if body.len() * 5 % 8 > 4 {
        return Err(Error::InvalidStringLength(symbols.len()));
    }

    // The payload's byte length is known from the chunking rule, never inferred
    // from the symbol count — inferring it over-reads the final chunk's padding.
    let want = match plan {
        Some(p) if header.index == header.count - 1 => p.last_chunk_bytes,
        Some(p) => p.bytes_per_chunk,
        None => body.len() * 5 / 8,
    };
    let mut payload = Vec::with_capacity(want);
    let (mut acc, mut nbits) = (0u32, 0u32);
    for &sym in body {
        acc = (acc << 5) | u32::from(sym);
        nbits += 5;
        while nbits >= 8 {
            nbits -= 8;
            payload.push(((acc >> nbits) & 0xFF) as u8);
        }
    }
    payload.truncate(want);
    let invariant_prefix: String = symbols[..INVARIANT_PREFIX_SYMBOLS]
        .iter()
        .map(|&v| ALPHABET[usize::from(v)] as char)
        .collect();
    Ok(DecodedChunk {
        header,
        payload,
        corrected,
        corrected_positions,
        corrected_from,
        corrected_to,
        invariant_prefix,
        input_position: 0,
        symbols,
    })
}

/// Read every string, keeping the failures rather than propagating the first.
///
/// **A miscut plate must not kill a set that has a good copy of that chunk.**
/// §1.8's advice is to cut a second copy, and journey C is precisely the
/// drawer that followed it: one string damaged past t = 4, one clean, both
/// typed back. Failing on the first unreadable string would refuse a set that
/// is completely recoverable — and would do it while holding the good copy.
fn read_all(strings: &[String]) -> (Vec<DecodedChunk>, Vec<Unreadable>, Option<Error>) {
    let mut read: Vec<DecodedChunk> = Vec::new();
    let mut unreadable: Vec<Unreadable> = Vec::new();
    let mut first_error: Option<Error> = None;
    for (n, s) in strings.iter().enumerate() {
        match decode_chunk(s, None) {
            Ok(mut c) => {
                c.input_position = n + 1;
                read.push(c);
            }
            Err(e) => {
                if first_error.is_none() {
                    first_error = Some(e.clone());
                }
                unreadable.push(Unreadable {
                    input_position: n + 1,
                    reason: e.to_string(),
                });
            }
        }
    }
    (read, unreadable, first_error)
}

/// The version of every string, in the order given, comes before any field and
/// before the set: the first string of an unread version refuses the whole
/// input, whatever else would read.
fn unread_version_guard(strings: &[String]) -> Result<()> {
    for s in strings {
        if let Err(e @ Error::UnknownVersion { .. }) = decode_chunk(s, None) {
            return Err(e);
        }
    }
    Ok(())
}

/// Group the readable chunks into one slot per index, under §1.1's duplicate
/// rule. The set id and count are the first readable chunk's; any chunk that
/// disagrees refuses the set. Shared by [`decode`] and [`decode_partial`], so
/// the two refuse a malformed set in the same words.
fn group(
    read: Vec<DecodedChunk>,
    count: usize,
    set_id: u32,
) -> Result<(Vec<Option<DecodedChunk>>, Vec<Duplicate>)> {
    let mut slots: Vec<Option<DecodedChunk>> = vec![None; count];
    let mut duplicates: Vec<Duplicate> = Vec::new();
    for c in read {
        let (idx, cid) = (c.header.index, c.header.chunk_set_id);
        if cid != set_id {
            return Err(Error::SetIdMismatch {
                expected: set_id,
                found: cid,
                index: idx + 1,
            });
        }
        if c.header.count != count {
            return Err(Error::CountMismatch {
                expected: count,
                found: c.header.count,
                index: idx + 1,
            });
        }
        if idx >= count {
            return Err(Error::MissingChunk {
                missing: count,
                count,
            });
        }
        match slots[idx].take() {
            None => slots[idx] = Some(c),
            Some(existing) => {
                // §1.1's duplicate rule: byte-identical copies are §1.8's own
                // advice being followed, so accept. Distinct valid payloads are
                // the only ambiguous case.
                if existing.payload != c.payload {
                    return Err(Error::AmbiguousChunk {
                        index: idx + 1,
                        candidates: 2,
                    });
                }
                // KEEP THE HEALTHIER COPY, and say which one was dropped. Two
                // copies of one chunk agree on the payload but not on how much
                // of the t = 4 budget each spent getting there, and "first one
                // wins" would report the margin of whichever the operator
                // happened to type first. The point of a second plate is that
                // the better one is used.
                let (keep, drop) = if c.corrected < existing.corrected {
                    (c, existing)
                } else {
                    (existing, c)
                };
                duplicates.push(Duplicate {
                    index: idx,
                    kept_corrections: keep.corrected,
                    discarded_corrections: drop.corrected,
                });
                slots[idx] = Some(keep);
            }
        }
    }
    duplicates.sort_by_key(|d| d.index);
    Ok((slots, duplicates))
}

/// §3b's size rule, applied to a complete set: every chunk must be the
/// balanced split's range for the set's total length, so a set no conforming
/// encoder wrote is refused rather than reassembled order-dependently.
fn complete_length_check(chunks: &[DecodedChunk]) -> Result<()> {
    let count = chunks.len();
    let total: usize = chunks.iter().map(|c| c.payload.len()).sum();
    let plan = chunk::plan(total)?;
    for (i, c) in chunks.iter().enumerate() {
        if i >= plan.count || c.payload.len() != chunk::range(plan, i).len() {
            return Err(Error::ChunkLengthMismatch {
                index: i + 1,
                count,
                found: c.payload.len(),
                total,
                planned_count: plan.count,
                bytes_per_chunk: plan.bytes_per_chunk,
                last_chunk_bytes: plan.last_chunk_bytes,
            });
        }
    }
    Ok(())
}

/// The chunk lengths of a PARTIAL set, checked as far as a partial set allows
/// (`SPEC_mt_v0_1.md` decision 1f). Every non-final chunk present must share
/// one length `b`, and some total `L` must exist that a conforming encoder
/// splits into `count` chunks consistent with what is present: (a) with the
/// final chunk's length `last` too, `plan(L) == (count, b, last)`; (b) with
/// non-final chunks only, `plan(L).count == count` and `bytes_per_chunk == b`;
/// (c) with the final chunk only, `plan(L).count == count` and
/// `last_chunk_bytes == last`.
fn partial_length_check(count: usize, present: &[&DecodedChunk]) -> Result<()> {
    let refuse = |c: &DecodedChunk| Error::PartialChunkLength {
        index: c.header.index + 1,
        count,
        found: c.payload.len(),
    };
    let mut b: Option<usize> = None;
    let mut last: Option<&DecodedChunk> = None;
    let mut first_non_final: Option<&DecodedChunk> = None;
    for &c in present {
        if c.header.index == count - 1 {
            last = Some(c);
            continue;
        }
        match b {
            None => {
                b = Some(c.payload.len());
                first_non_final = Some(c);
            }
            Some(len) if len != c.payload.len() => return Err(refuse(c)),
            Some(_) => {}
        }
    }
    // `count = ceil(L / ceiling)`, so only these totals can plan to `count`.
    let ceiling = crate::consts::PAYLOAD_CEILING_BYTES;
    let lo = (count - 1) * ceiling + 1;
    let hi = count * ceiling;
    let fits = |want_b: Option<usize>, want_last: Option<usize>| {
        (lo..=hi).any(|total| match chunk::plan(total) {
            Ok(p) => {
                p.count == count
                    && want_b.is_none_or(|b| p.bytes_per_chunk == b)
                    && want_last.is_none_or(|l| p.last_chunk_bytes == l)
            }
            Err(_) => false,
        })
    };
    if fits(b, last.map(|c| c.payload.len())) {
        return Ok(());
    }
    // Name the chunk the plan cannot hold: the final one when it is the only
    // length given, or when the non-final length plans on its own.
    let culprit = match (first_non_final, last) {
        (Some(nf), Some(l)) => {
            if fits(b, None) {
                l
            } else {
                nf
            }
        }
        (Some(nf), None) => nf,
        (None, Some(l)) => l,
        (None, None) => return Ok(()),
    };
    Err(refuse(culprit))
}

/// Reassemble a full set into the original bytes.
///
/// Ordering comes from each chunk's **header index**, never from the order the
/// strings arrived in — §1.1a takes them "in any order", and sorting them
/// lexicographically almost works, which is the worst kind of nearly-right.
///
/// A complete set whose chunk sizes are not §3b's balanced split is refused
/// with [`Error::ChunkLengthMismatch`], so the result never depends on the
/// order the strings arrived in.
pub fn decode(strings: &[String]) -> Result<DecodedSet> {
    unread_version_guard(strings)?;
    let (read, unreadable, first_error) = read_all(strings);

    // Nothing readable at all: the FIRST error is the honest answer. Reporting
    // "missing chunk 1 of 0" for a file of garbage would send the operator
    // looking for a plate rather than at what they typed.
    let Some(first) = read.first() else {
        return Err(first_error.unwrap_or(Error::MissingChunk {
            missing: 1,
            count: 0,
        }));
    };
    let count = first.header.count;
    let set_id = first.header.chunk_set_id;

    // No chunk size is taken from any one chunk: sizes are judged against §3b's
    // plan once the set is complete (below), so the result cannot depend on the
    // order the strings arrived in. A set with no non-final chunk read is still
    // a missing chunk, not a size question. This runs BEFORE the shared
    // grouping, so its place in decode's refusal order does not move.
    if count > 1 && !read.iter().any(|c| c.header.index < count - 1) {
        return Err(Error::MissingChunk { missing: 1, count });
    }

    let (slots, duplicates) = group(read, count, set_id)?;
    let mut chunks = Vec::with_capacity(count);
    for (i, slot) in slots.into_iter().enumerate() {
        let c = slot.ok_or(Error::MissingChunk {
            missing: i + 1,
            count,
        })?;
        chunks.push(c);
    }
    complete_length_check(&chunks)?;
    let bytes = reassemble(&chunks);
    Ok(DecodedSet {
        bytes,
        chunks,
        duplicates,
        unreadable,
    })
}

fn reassemble(chunks: &[DecodedChunk]) -> Vec<u8> {
    let total: usize = chunks.iter().map(|c| c.payload.len()).sum();
    let mut bytes = Vec::with_capacity(total);
    for c in chunks {
        bytes.extend_from_slice(&c.payload);
    }
    bytes
}

/// What [`decode_partial`] learnt: the chunks present, which may be all of
/// them.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct PartialSet {
    /// The set's chunk count, from its headers.
    pub count: usize,
    /// The set's id, from its headers.
    pub chunk_set_id: u32,
    /// The chunk `mt` used for each index PRESENT, in index order.
    pub chunks: Vec<DecodedChunk>,
    /// Duplicates resolved, in index order.
    pub duplicates: Vec<Duplicate>,
    /// Strings that could not be read. In a complete set they are spares; in
    /// a partial one the caller decides (`mt repair` refuses).
    pub unreadable: Vec<Unreadable>,
}

impl PartialSet {
    /// Is every chunk `0..count` present?
    pub fn is_complete(&self) -> bool {
        self.chunks.len() == self.count
    }

    /// The 0-based indices not present, ascending.
    pub fn missing(&self) -> Vec<usize> {
        let have: Vec<usize> = self.chunks.iter().map(|c| c.header.index).collect();
        (0..self.count).filter(|i| !have.contains(i)).collect()
    }

    /// The reassembled bytes of a complete set; `None` for a partial one.
    pub fn bytes(&self) -> Option<Vec<u8>> {
        self.is_complete().then(|| reassemble(&self.chunks))
    }
}

/// Read a set that may be INCOMPLETE (`SPEC_mt_v0_1.md` decision 1f, for
/// `mt repair`).
///
/// It reads and groups exactly as [`decode`] does, so a malformed set is
/// refused in `decode`'s words: chunks that disagree on the set id or the
/// count, and valid copies of one index that differ. It does not require
/// completeness, and it does not inherit `decode`'s early refusal of a set
/// with no non-final chunk: the final chunk alone is a valid partial set. A
/// complete set's lengths are checked by `decode`'s rule
/// ([`Error::ChunkLengthMismatch`]); a partial set's by the partial rule
/// ([`Error::PartialChunkLength`]). Unreadable strings are returned, not
/// refused.
pub fn decode_partial(strings: &[String]) -> Result<PartialSet> {
    unread_version_guard(strings)?;
    let (read, unreadable, first_error) = read_all(strings);
    let Some(first) = read.first() else {
        return Err(first_error.unwrap_or(Error::MissingChunk {
            missing: 1,
            count: 0,
        }));
    };
    let count = first.header.count;
    let set_id = first.header.chunk_set_id;
    let (slots, duplicates) = group(read, count, set_id)?;
    let chunks: Vec<DecodedChunk> = slots.into_iter().flatten().collect();
    if chunks.len() == count {
        complete_length_check(&chunks)?;
    } else {
        partial_length_check(count, &chunks.iter().collect::<Vec<_>>())?;
    }
    Ok(PartialSet {
        count,
        chunk_set_id: set_id,
        chunks,
        duplicates,
        unreadable,
    })
}

/// The 8 characters every string of a set shares, after `mt1`.
///
/// What `--elide-prefix` drops and what `mt encode` prints as its `PREFIX` row,
/// so an operator can group engravings **by eye, without decoding**.
pub fn invariant_prefix(s: &str) -> Result<String> {
    let symbols = to_symbols(s)?;
    let min = HEADER_SYMBOLS + CHECKSUM_SYMBOLS;
    if symbols.len() < min {
        return Err(Error::TooShort {
            len: symbols.len(),
            header: HEADER_SYMBOLS,
            checksum: CHECKSUM_SYMBOLS,
            min,
        });
    }
    Ok(symbols[..INVARIANT_PREFIX_SYMBOLS]
        .iter()
        .map(|&v| ALPHABET[v as usize] as char)
        .collect())
}

/// The target residue this build checksums against. Exposed so a test can
/// assert it is `mt1`'s and not a sibling's.
pub const fn target_const() -> u128 {
    MT_REGULAR_CONST
}

#[cfg(test)]
mod tests {
    use super::*;

    /// String 1 of the `even` corpus vector.
    fn even_string_1() -> String {
        let v: serde_json::Value =
            serde_json::from_str(include_str!("../test_vectors/mt1_v1.json")).unwrap();
        v["vectors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["label"] == "even")
            .unwrap()["strings"][0]
            .as_str()
            .unwrap()
            .to_string()
    }

    /// bughunt-1119 row 23 (P0): the chunk's prefix is the one AFTER BCH.
    #[test]
    fn decoded_chunk_invariant_prefix_is_the_corrected_one() {
        let clean = even_string_1();
        // Offset 7 of the whole string is the `h` of `mt1p64chqq9`; read it as `x`.
        let at = 7;
        assert_eq!(&clean[at..=at], "h");
        let mut damaged = clean.clone();
        damaged.replace_range(at..=at, "x");
        let c = decode_chunk(&damaged, None).unwrap();
        assert_eq!(c.invariant_prefix, "p64chqq9");
        let c = decode_chunk(&clean, None).unwrap();
        assert_eq!(c.invariant_prefix, invariant_prefix(&clean).unwrap());
    }
}
