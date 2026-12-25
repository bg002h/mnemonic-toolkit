//! Public decoder. Applies SPEC §4 validity rules in order.
//!
//! v0.2.0: also hosts [`decode_with_correction`] — the BCH-error-correcting
//! decode entry point per plan §1 D22 + §2.B.2. Parse → polymod-residue →
//! (if non-zero) call [`crate::bch_decode::decode_regular_errors`] → apply
//! corrections → run the existing [`decode`] path → return
//! `(Tag, Payload, Vec<CorrectionDetail>)`. ms1 is single-chunk per codex32
//! spec, so there is no atomic-multi-chunk variant (cf. md-codec's
//! per-chunk-set version).

use crate::codex32::Codex32String;
use crate::consts::{
    TAG_ENTR, TAG_HASH, VALID_MNEM_STR_LENGTHS, VALID_PREIMAGE_STR_LENGTHS, VALID_STR_LENGTHS,
};
use crate::envelope;
use crate::error::{Error, Result};
use crate::payload::{Payload, PayloadKind};
use crate::tag::Tag;

/// Union of all emittable string lengths (entr ∪ mnem). Used as the
/// pre-dispatch gate in `decode` before kind-specific binding.
fn is_known_length(len: usize) -> bool {
    VALID_STR_LENGTHS.contains(&len) || VALID_MNEM_STR_LENGTHS.contains(&len)
}

/// Every length a card or a share of any kind can have: entr ∪ mnem ∪ hash, ascending.
pub const ALL_CARD_LENGTHS: &[usize] = &[50, 51, 56, 58, 62, 64, 69, 70, 75, 77];

/// The card lengths for the kind the string `s` (already known to start `ms1`) reads as, from
/// the string as typed (Daybreak MS1-W4): `0hash` after `ms1` is a hashlock plate; `0entr` with
/// first payload byte 0x00 (the 10th and 11th characters) is an entr card, 0x02 a mnem card;
/// anything else (a share, a prefix that does not read) is every length.
fn card_lengths(s: &str) -> &'static [usize] {
    let symbol = |i: usize| {
        s.as_bytes().get(i).and_then(|&c| {
            CODEX32_ALPHABET
                .iter()
                .position(|&a| a == c.to_ascii_lowercase())
        })
    };
    match s.get(3..8).map(str::to_ascii_lowercase).as_deref() {
        Some("0hash") => VALID_PREIMAGE_STR_LENGTHS,
        Some("0entr") => match (symbol(9), symbol(10)) {
            (Some(hi), Some(lo)) => match ((hi as u8) << 3) | ((lo as u8) >> 2) {
                0x00 => VALID_STR_LENGTHS,
                0x02 => VALID_MNEM_STR_LENGTHS,
                _ => ALL_CARD_LENGTHS,
            },
            _ => ALL_CARD_LENGTHS,
        },
        _ => ALL_CARD_LENGTHS,
    }
}

/// The error for a string the code cannot correct: `NoCardLength` when its length is no card
/// length for the kind it reads as, otherwise `TooManyErrors`. Asked only after correction
/// failed, so a prefix substitution that makes a right length look wrong still repairs.
fn uncorrectable(s: &str) -> Error {
    let allowed = card_lengths(s);
    if allowed.contains(&s.len()) {
        Error::TooManyErrors { bound: 8 }
    } else {
        Error::NoCardLength {
            got: s.len(),
            allowed,
        }
    }
}

/// Refuse a string whose letters are not all one case, naming the first character whose case
/// differs from the first cased character (BIP-93: all-lower or all-upper). The `Case` carried is
/// the one the string began in.
fn refuse_mixed_case(s: &str) -> Result<()> {
    let mut letters = s.chars().filter(char::is_ascii_alphabetic);
    if let Some(first) = letters.next() {
        let upper = first.is_ascii_uppercase();
        if let Some(c) = letters.find(|c| c.is_ascii_uppercase() != upper) {
            let began = if upper {
                crate::codex32::Case::Upper
            } else {
                crate::codex32::Case::Lower
            };
            return Err(Error::Codex32(crate::codex32::Error::InvalidCase(began, c)));
        }
    }
    Ok(())
}

/// Return the kind-appropriate allowed-length set for error reporting.
fn allowed_for_kind(kind: PayloadKind) -> &'static [usize] {
    match kind {
        PayloadKind::Entr => VALID_STR_LENGTHS,
        PayloadKind::Mnem => VALID_MNEM_STR_LENGTHS,
        PayloadKind::Preimage => VALID_PREIMAGE_STR_LENGTHS,
    }
}

/// Decode an ms1 string into `(Tag, Payload)`.
///
/// Rejects per SPEC §4 rules 1-10 (extended for v0.2 mnem):
///
/// - Rule 1: upstream codex32 parse failure (Codex32 variant).
/// - Rules 2-4, 8: wire-invariant violations (delegated to envelope::discriminate).
/// - Rules 5-7: tag-table membership rules (here).
/// - Rule 9: total string length not in the union {entr lengths} ∪ {mnem lengths}
///   (here, before parse); then bound to the discriminated kind post-dispatch.
/// - Rule 10: payload byte length mismatch for the tag (here, via Payload::validate()).
pub fn decode(s: &str) -> Result<(Tag, Payload)> {
    // §4 rule 9 (pre-dispatch): total string length must be in the union set.
    let wrong_length = || Error::UnexpectedStringLength {
        got: s.len(),
        allowed: ALL_CARD_LENGTHS,
    };

    // §4 rule 1: delegate parse + checksum to rust-codex32. A string whose checksum
    // does not hold is told its length first, as before.
    let c = match Codex32String::from_string(s.to_string()) {
        Ok(c) => c,
        Err(e) if is_known_length(s.len()) => return Err(e.into()),
        Err(_) => return Err(wrong_length()),
    };

    if !is_known_length(s.len()) {
        envelope::check_version_and_kind(&c)?;
        return Err(wrong_length());
    }

    // §4 rules 2, 3, 4, 8 + tag-alphabet rule 5: envelope (returns typed Payload).
    let (tag, payload) = envelope::discriminate(&c)?;

    // §4 rule 9 (post-dispatch, bind to kind): length must be in the kind-appropriate set.
    let kind_allowed = allowed_for_kind(payload.kind());
    if !kind_allowed.contains(&s.len()) {
        return Err(Error::UnexpectedStringLength {
            got: s.len(),
            allowed: kind_allowed,
        });
    }

    // §4 rule 6: tag must be in the v0.2 accept set (currently {entr}).
    // cycle-15 Lane M (slug #2): MOVE the decoded bytes straight into the
    // public `Payload` rather than cloning out of a throwaway `Zeroizing`
    // envelope. The prior code wrapped `data` in a Zeroizing envelope and then
    // deref-cloned it into the live `Payload`, which only scrubbed the
    // already-moved-from buffer while allocating an EXTRA un-scrubbed heap copy
    // — net theater. The move is strictly fewer copies and byte-identical wire
    // behavior (`Payload::Entr(Vec<u8>)` shape is unchanged — bare-by-design per
    // the deferred public-API slug; the enum wipes its owned bytes on drop, see payload.rs).
    let payload = match *tag.as_bytes() {
        // Rule 6b (SPEC_ms_hashlock §1 rule 2): a single's tag must name the
        // kind its prefix byte carries. Checked BEFORE the per-tag arms so a
        // `hash` tag over a seed payload, or `entr` over a preimage, is refused
        // rather than read as the other kind.
        x if (x == TAG_ENTR || x == TAG_HASH) && tag != payload.kind().single_tag() => {
            return Err(Error::TagKindMismatch {
                tag: x,
                prefix: crate::envelope::prefix_of(&payload),
            });
        }
        x if x == TAG_HASH => {
            // A preimage single: length is structural in the variant.
            payload
        }
        x if x == TAG_ENTR => {
            match &payload {
                // §4 rule 10: validate payload length (and the Mnem language range).
                Payload::Entr(_) | Payload::Mnem { .. } => payload.validate()?,
                // Unreachable: rule 6b above refused the mismatch. Kept as a
                // typed error, never a panic.
                other => {
                    return Err(Error::TagKindMismatch {
                        tag: x,
                        prefix: crate::envelope::prefix_of(other),
                    })
                }
            }
            payload
        }
        _ => {
            return Err(Error::UnknownTag {
                got: *tag.as_bytes(),
            });
        }
    };

    Ok((tag, payload))
}

// ---------------------------------------------------------------------------
// v0.2.0: BCH-error-correcting decode (plan §1 D22 + §2.B.2).
// ---------------------------------------------------------------------------

/// Per-correction report emitted by [`decode_with_correction`]. One entry
/// per repaired character. `position` is 0-indexed into the codex32
/// data-part (i.e. the characters following the `ms1` HRP + separator);
/// `was` is the original (corrupted) char from the input; `now` is the
/// corrected char.
///
/// ms1 is single-chunk per codex32 spec, so there is no `chunk_index`
/// field (cf. md-codec's `CorrectionDetail`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectionDetail {
    /// 0-indexed position of the corrected character within the codex32
    /// data-part (post-HRP-and-separator).
    pub position: usize,
    /// The original (corrupted) character at this position.
    pub was: char,
    /// The corrected character at this position.
    pub now: char,
}

/// Local codex32 alphabet (BIP 173 lowercase). Each char = one 5-bit
/// symbol. Mirrors md-codec's `chunk.rs` local copy — kept private here so
/// this module doesn't widen the codex32 public surface.
const CODEX32_ALPHABET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";

/// BIP 173 HRP for ms1 strings (HRP + separator).
const HRP_PREFIX: &str = "ms1";

/// Parse an ms1 string into its 5-bit data-part symbol vector. Returns
/// the data-with-checksum symbols (i.e. all symbols after `ms1`). The
/// returned symbol count includes the 13-symbol BCH checksum tail.
///
/// Returns [`Error::WrongHrp`] if the string does not start with `ms1`,
/// or [`Error::Codex32`] (via a `crate::codex32::Error::InvalidChar`) if any
/// data-part character is not in the codex32 alphabet.
fn parse_ms1_symbols(s: &str) -> Result<Vec<u8>> {
    let lower = s.to_ascii_lowercase();
    if !lower.starts_with(HRP_PREFIX) {
        // Report the observed HRP (everything before the last '1' separator)
        // so the error is actionable. '1' is ASCII, so `rfind('1')` always
        // returns a char boundary — slicing there is safe regardless of any
        // multi-byte content elsewhere. When there is NO separator, the whole
        // (malformed) string is the observed HRP; never slice at `len-1`,
        // which can land inside a multi-byte char and panic (found by
        // stress-Cycle-C fuzzing on a no-`'1'` lossy-UTF8 input).
        //
        // SECRET-LEAK BOUND (ms-codec-error-display-echoes-input, 0.4.4): a
        // data-char→`'1'` mutation can stretch the "observed HRP" into a long
        // secret prefix. Cap the stored `got` to the first 4 CHARS (not bytes —
        // multibyte chars like "ñ"/"é"/"😀" would re-introduce the v0.4.3 panic
        // on a byte slice). 4 < the 8-char leak window and still carries the
        // "you typed mk1/lnbc not ms1" diagnostic. Construction-time bound so
        // downstream re-echoers (ms-cli, toolkit) inherit it for free.
        let observed = match lower.rfind('1') {
            Some(i) => &lower[..i],
            None => &lower,
        };
        let got = observed.chars().take(4).collect::<String>();
        return Err(Error::WrongHrp { got });
    }
    // Every data-part character must be in the codex32 alphabet. The first one
    // that is not is refused as `InvalidChar`, named as the caller typed it
    // (not lowercased), so `ms repair` names the same character `decode` does.
    // A non-ASCII character is never a member: it is never truncated to a
    // byte (which read U+0133 as '3'). `lower` starts with the ASCII "ms1", so
    // byte 3 of `s` is a char boundary.
    let rest = &s[HRP_PREFIX.len()..];
    let mut symbols: Vec<u8> = Vec::with_capacity(rest.len());
    for c in rest.chars() {
        // `?` marks an erased symbol (BIP-93: "Implementations interpret `?` as an erasure"). It
        // is held as symbol 0 here; `correct_checksum` solves for it and reports it as `was '?'`.
        if c == '?' {
            symbols.push(0);
            continue;
        }
        let sym = if c.is_ascii() {
            let lc = c.to_ascii_lowercase() as u8;
            CODEX32_ALPHABET.iter().position(|&b| b == lc)
        } else {
            None
        }
        .ok_or(Error::Codex32(crate::codex32::Error::InvalidChar(c)))? as u8;
        symbols.push(sym);
    }
    Ok(symbols)
}

/// Re-encode a 5-bit data-part symbol vector as a complete ms1 string.
fn encode_ms1_string(data_with_checksum: &[u8]) -> String {
    let mut out = String::with_capacity(HRP_PREFIX.len() + data_with_checksum.len());
    out.push_str(HRP_PREFIX);
    for &v in data_with_checksum {
        out.push(CODEX32_ALPHABET[(v & 0x1F) as usize] as char);
    }
    out
}

/// BCH-error-correcting decode for a single ms1 string.
///
/// Per plan §1 Q1 lock — full-decode semantics: this is the single entry
/// point that callers needing both "did anything get repaired?" AND "the
/// fully-decoded `(Tag, Payload)`" should use.
///
/// Algorithm:
/// 1. Parse the input as ms1 (`ms1` HRP + codex32 data-part) into a
///    5-bit symbol vector.
/// 2. Compute the BCH polymod residue
///    (`hrp_expand("ms") || data_with_checksum`) XOR'd against
///    [`crate::bch::MS_REGULAR_CONST`].
/// 3. Residue `== 0` ⇒ clean codeword; pass through to the existing
///    [`decode`] entry point unchanged.
/// 4. Residue `!= 0` ⇒ invoke
///    [`crate::bch_decode::decode_regular_errors`]. If `None`, return
///    `Err(Error::TooManyErrors { bound: 8 })` per plan §2.B.4 D29
///    error-mapping table.
/// 5. Apply corrections to the symbol vector, re-verify via polymod (a
///    defensive catch for pathological 5+-error patterns that fool BM
///    into returning a degree-≤4 locator with 4 valid roots), and record
///    one [`CorrectionDetail`] per repaired character.
/// 6. Re-encode the corrected symbol vector as an ms1 string and forward
///    it to the existing [`decode`] entry point.
///
/// Per Q1 lock + D29 error-mapping table, any §4-rule error from the
/// full decode (orphan variants like `ThresholdNotZero`,
/// `ReservedTagNotEmittedInV01`, etc.) surfaces directly; toolkit-side
/// `repair_via_ms_codec` (B.7) absorbs these into
/// `RepairError::PostCorrectionDecodeFailed`.
///
/// Returns `(Tag, Payload, Vec<CorrectionDetail>)` on success. The
/// correction-detail vector is in ascending `position` order; an empty
/// vector means the input was already a valid codeword.
pub fn decode_with_correction(s: &str) -> Result<(Tag, Payload, Vec<CorrectionDetail>)> {
    let (corrected_str, details) = correct_codeword(s)?;
    if details.is_empty() {
        // Already a valid codeword; pass the ORIGINAL through to the existing
        // decoder (so its case rules see what the caller typed).
        let (tag, payload) = decode(s)?;
        return Ok((tag, payload, Vec::new()));
    }
    // Hand the corrected string to the existing decoder. Any §4-rule
    // error surfaces directly per Q1 lock; toolkit helper at B.7 absorbs.
    let (tag, payload) = decode(&corrected_str)?;
    Ok((tag, payload, details))
}

/// BCH-correct an ms1 string's checksum **without decoding its payload**.
///
/// Returns the corrected string (lowercase, `ms1` + data part) and one
/// [`CorrectionDetail`] per changed character, in ascending `position`
/// order; an empty vector means the input was already a valid codeword (the
/// returned string is then the input, lowercased).
///
/// This is the correction step of [`decode_with_correction`] on its own, for
/// strings that [`decode`] refuses by design but whose checksum is the same
/// BIP-93 short code: chiefly one share of a K-of-N set (threshold `2`..`9`),
/// which `decode` routes to [`Error::IsShareNotSingleString`]. It checks only
/// the HRP, the alphabet, the checksum and that the string has a card length
/// ([`ALL_CARD_LENGTHS`]): it does not check the threshold, share index or
/// payload. A valid codeword of any other length is refused, because no ms1
/// secret has that length.
///
/// **A corrected string is an unverified candidate.** A bounded-distance
/// substitution correction can land on a DIFFERENT valid codeword (BIP-93:
/// do not proceed with a corrected codex32 string without user
/// confirmation), and a share carries nothing that could tell. The returned
/// string is secret material: callers hold it in `Zeroizing`.
///
/// Errors: [`Error::WrongHrp`], [`Error::Codex32`] (`InvalidChar`, or `InvalidCase` for a
/// mixed-case string), [`Error::TooManyErrors`] when the errors exceed what the code corrects, or
/// [`Error::NoCardLength`] instead when the string's length is no card length for its kind.
pub fn correct_checksum(s: &str) -> Result<(String, Vec<CorrectionDetail>)> {
    let (corrected, details) = correct_codeword(s)?;
    if !ALL_CARD_LENGTHS.contains(&corrected.len()) {
        return Err(Error::NoCardLength {
            got: s.len(),
            allowed: ALL_CARD_LENGTHS,
        });
    }
    Ok((corrected, details))
}

/// [`correct_checksum`] without the length rule: the corrected codeword of any length, for a
/// person repairing by hand. `Ok` does not mean that the string is an ms1 secret or share: a
/// BIP-93 string of another length (a 48-character codex32 share) is corrected too.
/// [`decode_with_correction`] uses it, and its `decode` step then applies the length rule.
///
/// # Errors
/// As [`correct_checksum`], except that a corrected string of another length is `Ok`.
pub fn correct_codeword(s: &str) -> Result<(String, Vec<CorrectionDetail>)> {
    // BIP-93 case rule, before anything is corrected: a mixed-case string is refused.
    refuse_mixed_case(s)?;
    // Parse data-part symbols. Length checks live in `decode` proper
    // (rule 9 is enforced there after we've potentially corrected, since
    // BCH correction does not change the string length).
    let symbols = parse_ms1_symbols(s)?;

    // `?` marks an erased symbol: solve for the erasures. Erasures and substitutions are not
    // combined (a string with `?` and any other error is uncorrectable).
    if s.contains('?') {
        return fill_erasures(s, symbols);
    }

    // Polymod residue against ms1's target constant.
    let mut input = crate::bch::hrp_expand("ms");
    input.extend_from_slice(&symbols);
    let residue = crate::bch::polymod_run(&input) ^ crate::bch::MS_REGULAR_CONST;

    if residue == 0 {
        return Ok((encode_ms1_string(&symbols), Vec::new()));
    }

    // Attempt BCH correction.
    let (positions, magnitudes) = crate::bch_decode::decode_regular_errors(residue, symbols.len())
        .ok_or_else(|| uncorrectable(s))?;

    // Apply corrections; record (was, now) chars per position.
    let mut corrected = symbols.clone();
    let mut details: Vec<CorrectionDetail> = Vec::with_capacity(positions.len());
    for (&pos, &mag) in positions.iter().zip(&magnitudes) {
        if pos >= corrected.len() {
            // Defensive: chien_search bounded pos to [0, L); but a
            // pathological 5+-error pattern could in principle skirt
            // that.
            return Err(uncorrectable(s));
        }
        let was_byte = corrected[pos];
        let now_byte = was_byte ^ mag;
        let was = CODEX32_ALPHABET[(was_byte & 0x1F) as usize] as char;
        let now = CODEX32_ALPHABET[(now_byte & 0x1F) as usize] as char;
        details.push(CorrectionDetail {
            position: pos,
            was,
            now,
        });
        corrected[pos] = now_byte;
    }

    // Defensive re-verify (catches pathological 5+-error patterns that
    // happen to produce a degree-≤4 locator with 4 valid roots).
    let mut verify_input = crate::bch::hrp_expand("ms");
    verify_input.extend_from_slice(&corrected);
    let verify_residue = crate::bch::polymod_run(&verify_input) ^ crate::bch::MS_REGULAR_CONST;
    if verify_residue != 0 {
        return Err(uncorrectable(s));
    }

    Ok((encode_ms1_string(&corrected), details))
}

/// Most erasures (`?`) the code fills: the BCH code has minimum distance 9, so up to 8 symbols at
/// known positions are determined by the rest.
const MAX_ERASURES: usize = 8;

/// Solve for the `?` symbols of `s` (`symbols` holds each as 0): the checksum is linear over GF(2),
/// so each erased symbol's five bits are unknowns of one linear system, and the string is a codeword
/// exactly when the residue equals [`crate::bch::MS_REGULAR_CONST`]. A unique solution is required,
/// then a full recheck of the residue. Every failure (more than 8 erasures, no solution because a
/// known symbol is wrong too, a non-unique solution) is [`uncorrectable`]: erasures and
/// substitutions are not combined.
fn fill_erasures(s: &str, symbols: Vec<u8>) -> Result<(String, Vec<CorrectionDetail>)> {
    let symbols = zeroize::Zeroizing::new(symbols);
    let erased: Vec<usize> = s[HRP_PREFIX.len()..]
        .chars()
        .enumerate()
        .filter(|&(_, c)| c == '?')
        .map(|(i, _)| i)
        .collect();
    if erased.len() > MAX_ERASURES {
        return Err(uncorrectable(s));
    }

    let mut input = zeroize::Zeroizing::new(crate::bch::hrp_expand("ms"));
    let offset = input.len();
    input.extend_from_slice(&symbols);
    // The residue the string must reach, offset by its value with every erasure at 0.
    let base = crate::bch::polymod_run(&input);
    let target = base ^ crate::bch::MS_REGULAR_CONST;

    // One column per erased bit: the residue change when that bit is set (the polymod is affine,
    // so a difference of two evaluations is linear). Reduced into an echelon basis keyed by the
    // leading bit, each row remembering which columns it combines.
    let mut basis: [(u128, u64); 128] = [(0, 0); 128];
    for (k, &pos) in erased.iter().enumerate() {
        for bit in 0..5 {
            let col = k * 5 + bit;
            input[offset + pos] = 1 << bit;
            let mut row = (crate::bch::polymod_run(&input) ^ base, 1u64 << col);
            input[offset + pos] = 0;
            loop {
                if row.0 == 0 {
                    // A dependent column: the solution is not unique.
                    return Err(uncorrectable(s));
                }
                let lead = 127 - row.0.leading_zeros() as usize;
                if basis[lead].0 == 0 {
                    basis[lead] = row;
                    break;
                }
                row = (row.0 ^ basis[lead].0, row.1 ^ basis[lead].1);
            }
        }
    }
    // Reduce the target through the basis; what is left must vanish.
    let mut rest = target;
    let mut chosen = 0u64;
    while rest != 0 {
        let lead = 127 - rest.leading_zeros() as usize;
        if basis[lead].0 == 0 {
            return Err(uncorrectable(s));
        }
        rest ^= basis[lead].0;
        chosen ^= basis[lead].1;
    }

    let mut details: Vec<CorrectionDetail> = Vec::with_capacity(erased.len());
    for (k, &pos) in erased.iter().enumerate() {
        let sym = ((chosen >> (k * 5)) & 0x1F) as u8;
        input[offset + pos] = sym;
        details.push(CorrectionDetail {
            position: pos,
            was: '?',
            now: CODEX32_ALPHABET[sym as usize] as char,
        });
    }
    // Full recheck of the filled string.
    if crate::bch::polymod_run(&input) != crate::bch::MS_REGULAR_CONST {
        return Err(uncorrectable(s));
    }
    Ok((encode_ms1_string(&input[offset..]), details))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode;

    #[test]
    fn round_trip_entr_all_lengths() {
        for len in [16usize, 20, 24, 28, 32] {
            let entropy = (0..len as u8)
                .map(|i| i.wrapping_mul(7))
                .collect::<Vec<_>>();
            let p = Payload::Entr(entropy.clone());
            let s = encode::encode(Tag::ENTR, &p).unwrap();
            let (tag, recovered) = decode(&s).unwrap();
            assert_eq!(tag, Tag::ENTR);
            assert_eq!(recovered, p);
        }
    }

    #[test]
    fn decode_rejects_unexpected_length() {
        // 52 chars is outside both the entr set [50,56,62,69,75]
        // and the mnem set [51,58,64,70,77].
        let s = "ms10entrsxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";
        assert_eq!(s.len(), 52, "test string must be 52 chars");
        assert!(matches!(
            decode(s),
            Err(Error::UnexpectedStringLength { allowed, .. }) if allowed == ALL_CARD_LENGTHS
        ));
    }

    #[test]
    fn decode_routes_share_to_is_share_not_single_string() {
        // A distributed share of an entr-16 secret is a 50-char string (same
        // length as a v0.1 entr-16 single — disambiguated by the threshold char,
        // not length). It passes the length gate, parses, then discriminate must
        // route it → IsShareNotSingleString (NOT ThresholdNotZero).
        use crate::shares::{encode_shares, Threshold};
        let p = Payload::Entr(vec![0xAAu8; 16]);
        let shares = encode_shares(Tag::ENTR, Threshold::new(2).unwrap(), 3, &p).unwrap();
        let s = &shares[0];
        assert_eq!(s.len(), 50, "threshold=2 entr-16 share must be 50 chars");
        match decode(s) {
            Err(Error::IsShareNotSingleString { threshold, .. }) => {
                assert_eq!(threshold, '2');
            }
            other => panic!("expected IsShareNotSingleString, got {other:?}"),
        }
    }

    #[test]
    fn decode_v01_single_strings_still_ok() {
        // v0.1 entr single + v0.2 mnem single both decode unchanged.
        let entr = encode::encode(Tag::ENTR, &Payload::Entr(vec![0x11u8; 16])).unwrap();
        assert!(decode(&entr).is_ok(), "v0.1 entr single must still decode");
        let mnem = encode::encode(
            Tag::ENTR,
            &Payload::Mnem {
                language: 1,
                entropy: vec![0x22u8; 16],
            },
        )
        .unwrap();
        assert!(decode(&mnem).is_ok(), "mnem single must still decode");
    }

    #[test]
    fn decode_rejects_short_seed_string_with_reserved_tag() {
        // Hand-build a 50-char string with id="seed" — 16-B entropy worth.
        // The string-length check passes; tag-rule 7 fails.
        let mut data = vec![0x00u8];
        data.extend_from_slice(&[0xAAu8; 16]);
        let c = Codex32String::from_seed("ms", 0, "seed", crate::codex32::Fe::S, &data).unwrap();
        let s = c.to_string();
        assert_eq!(s.len(), 50, "expected str.len 50 for 16-B + prefix");
        assert!(matches!(
            decode(&s),
            Err(Error::ReservedTagNotEmittedInV01 { .. })
        ));
    }

    // Regression: `decode_with_correction` must NOT panic on a non-`ms1`
    // input with no `'1'` separator. Found by stress-Cycle-C fuzzing
    // (`ms1_decode`): `parse_ms1_symbols` sliced `lower[..len-1]`, which lands
    // inside a multi-byte char when there is no separator → char-boundary
    // panic. The minimized reproducer is a single `0xaa` byte, which
    // `String::from_utf8_lossy` turns into the 3-byte U+FFFD.
    #[test]
    fn decode_with_correction_no_separator_multibyte_does_not_panic() {
        // Each input has no `'1'`, and `len-1` lands inside a multi-byte
        // char at a different offset (1-, 2-, 3-, 4-byte chars + a long run).
        let cases = [
            String::from_utf8_lossy(&[0xaa]).into_owned(), // U+FFFD, 3 bytes — the fuzz reproducer
            "é".to_string(),                               // 2-byte
            "añ".to_string(),                              // ascii + 2-byte
            "€".to_string(),                               // 3-byte
            "😀".to_string(),                              // 4-byte
            "é".repeat(25),                                // 50-byte multi-byte run
            "İ".to_string(),                               // dotted-capital-I (case-fold edge)
        ];
        for s in &cases {
            // Must return cleanly, never panic. No `'1'` ⇒ WrongHrp, with the
            // observed HRP CAPPED to the first 4 chars (the 0.4.4
            // secret-leak bound; char-counted so multibyte cases don't panic).
            match decode_with_correction(s) {
                Err(Error::WrongHrp { got }) => {
                    assert_eq!(
                        got,
                        s.chars().take(4).collect::<String>().to_ascii_lowercase(),
                        "got is the first 4 chars of the no-separator input (capped)"
                    );
                }
                other => panic!("expected WrongHrp for {s:?}, got {other:?}"),
            }
        }
    }

    // Preservation: an input WITH a `'1'` but a wrong HRP still reports the
    // pre-separator part as `got` (byte-identical to pre-fix behavior).
    #[test]
    fn decode_with_correction_wrong_hrp_with_separator_unchanged() {
        match decode_with_correction("xy1qqq") {
            Err(Error::WrongHrp { got }) => assert_eq!(got, "xy"),
            other => panic!("expected WrongHrp {{ got: \"xy\" }}, got {other:?}"),
        }
        // A `'1'` deep in a multi-byte string still slices at the (ASCII) '1'
        // boundary, never inside the preceding char.
        match decode_with_correction("ñ1zzz") {
            Err(Error::WrongHrp { got }) => assert_eq!(got, "ñ"),
            other => panic!("expected WrongHrp {{ got: \"ñ\" }}, got {other:?}"),
        }
    }

    /// Bug hunt 2026-11-25 ms#1: `correct_checksum` corrects one share of a
    /// K-of-N set, which `decode_with_correction` refuses by design.
    #[test]
    fn correct_checksum_repairs_a_k_of_n_share() {
        use crate::shares::{encode_shares, Threshold};
        let p = Payload::Entr((0u8..16).collect());
        let shares = encode_shares(Tag::ENTR, Threshold::new(2).unwrap(), 3, &p).unwrap();
        let good = &shares[1];
        // decode_with_correction refuses the share, damaged or not.
        let mut chars: Vec<char> = good.chars().collect();
        let pos = 20; // data-part position 17
        chars[pos] = if chars[pos] == 'q' { 'p' } else { 'q' };
        let bad: String = chars.into_iter().collect();
        assert!(matches!(
            decode_with_correction(&bad),
            Err(Error::IsShareNotSingleString { .. })
        ));
        let (fixed, details) = correct_checksum(&bad).unwrap();
        assert_eq!(&fixed, good);
        assert_eq!(details.len(), 1);
        assert_eq!(details[0].position, pos - 3);
        assert_eq!(details[0].now, good.as_bytes()[pos] as char);
        // The corrected share combines with another to the original secret.
        let (_, back) = crate::shares::combine_shares(&[fixed, shares[2].clone()]).unwrap();
        assert_eq!(back, p);
    }

    #[test]
    fn correct_checksum_valid_input_is_unchanged_and_lowercased() {
        let s = encode::encode(Tag::ENTR, &Payload::Entr(vec![0x11u8; 16])).unwrap();
        let (out, details) = correct_checksum(&s).unwrap();
        assert_eq!(out, s);
        assert!(details.is_empty());
        let (out, details) = correct_checksum(&s.to_ascii_uppercase()).unwrap();
        assert_eq!(out, s);
        assert!(details.is_empty());
    }

    #[test]
    fn correct_checksum_refuses_too_many_errors_and_bad_input() {
        let s = encode::encode(Tag::ENTR, &Payload::Entr(vec![0x11u8; 16])).unwrap();
        // Overwrite ten data characters: well past t=4.
        let mut chars: Vec<char> = s.chars().collect();
        for c in chars.iter_mut().skip(10).take(10) {
            *c = if *c == 'q' { 'p' } else { 'q' };
        }
        let bad: String = chars.into_iter().collect();
        assert!(correct_checksum(&bad).is_err());
        assert!(matches!(
            correct_checksum("mk1qqqq"),
            Err(Error::WrongHrp { .. })
        ));
        assert!(matches!(
            correct_checksum("ms10entrsbqqq"),
            Err(Error::Codex32(_))
        ));
    }
}
