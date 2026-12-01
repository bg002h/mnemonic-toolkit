//! `mt`'s argv classifier (`SPEC_mt_v0_1.md` §8.2f), exported unchanged.
//!
//! [`argv_carrier`] takes a RAW argv token and does its own normalisation:
//! the value of a `--flag=value` or `name=value` token ([`split_flag_value`]),
//! every Unicode whitespace character, format character and dash removed, and
//! a leading or trailing run of quotes, brackets and `.,;:` trimmed. It then
//! names the PSBT stem; the `mt1` prefix (or `mtl`/`mti`) with 37 or more
//! symbols, each piece bech32 or the reader's confusables `1`, `b`, `i`, `o`
//! (at most 4 to a piece); an elided chunk (37 or more bech32 symbols, not
//! all hex, laid out unbroken or in groups of one length); or 100 or more hex
//! digits of either parity. A caller puts nothing in front of it, so it
//! refuses what `mt` refuses.
//!
//! What it does not name reaches `mt`'s argument parser, whose errors never
//! print an argument value (`SPEC_mt_v0_1.md` §8.2f). A caller with its own
//! parser has to give it the same rule: the classifier is not, on its own,
//! what keeps a bearer string off stderr.
//!
//! [`admitted_form`] is what `--allow-argv-secret` hands the verb for an
//! admitted token: `mt`'s `argv_intake` admits `admitted_form(carrier,
//! split_flag_value(token).1)` and keeps the flag of a `--flag=value` token
//! (not of a `name=value` one, which is no flag).
//!
//! [`dense_value`] is the rule `mt`'s own messages show a typed path or value
//! by (`SPEC_mt_v0_1.md` §8.2f): true for a value with 37 or more letters and
//! digits, which is then named by position and length, never printed.

pub use crate::validate::{Carrier, admitted_form, argv_carrier, dense_value, split_flag_value};
