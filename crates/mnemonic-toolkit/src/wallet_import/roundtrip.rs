//! v0.26.0 round-trip discipline helpers per SPEC §7.
//!
//! Two canonicalize helpers (one per format) + a unified-diff helper.
//! Canonicalization is **semantic, not byte-exact**: the helpers strip
//! optional whitespace, drop fields that cannot be regenerated from a
//! toolkit bundle alone (BSMS audit fields; Core `timestamp`/`next`/
//! `next_index`), and re-checksum descriptor bodies so a checksum-typo
//! variant of the same descriptor still semantic-matches its re-emitted
//! form.
//!
//! Per SPEC §7.3.1 (BSMS) + §7.3.2 (Bitcoin Core).
//!
//! **Concrete keys, no @N placeholders.** Unlike `bsms::BsmsParser::parse`
//! which substitutes `[fp/path]xpub` → `[fp/path]@N` to feed the toolkit's
//! placeholder pipeline, canonicalization operates on the raw third-party
//! descriptor (concrete `[fp/path]xpub` keys preserved). The BIP-380
//! checksum is recomputed via miniscript's `ChecksumEngine` after a
//! parse + render cycle through `Descriptor::<DescriptorPublicKey>`. This
//! normalizes any cosmetic differences in the descriptor body (whitespace,
//! checksum hash itself) while preserving key payload + origin annotation.

use crate::error::ToolkitError;
use miniscript::descriptor::checksum::Engine as ChecksumEngine;
use miniscript::{Descriptor as MsDescriptor, DescriptorPublicKey};
use serde_json::Value;
use std::collections::BTreeMap;
use std::str::FromStr;

/// SPEC §7.3.1 — canonicalize a BSMS Round-2 blob for semantic round-trip
/// comparison.
///
/// 1. CRLF → LF normalize.
/// 2. Strip trailing whitespace per line.
/// 3. Parse descriptor body via `MsDescriptor::<DescriptorPublicKey>::from_str`;
///    re-render via `to_string()`; re-checksum via miniscript's
///    `ChecksumEngine`.
/// 4. Drop audit lines (token, signature, first_address, derivation_path).
/// 5. Re-emit canonical form: `BSMS 1.0\n<re-rendered-descriptor>#<re-checksum>\n`.
pub(crate) fn canonicalize_bsms(blob: &[u8]) -> Result<String, ToolkitError> {
    let text = std::str::from_utf8(blob).map_err(|e| {
        ToolkitError::ImportWalletParse(format!("canonicalize_bsms: blob is not valid UTF-8: {e}"))
    })?;

    // Step 1: CRLF → LF.
    let normalized = text.replace("\r\n", "\n");

    // Step 2: split on LF + strip trailing whitespace per line. (Leading
    // whitespace is significant inside the descriptor; we only trim
    // trailing.)
    let lines: Vec<&str> = normalized
        .split('\n')
        .map(|l| l.trim_end_matches([' ', '\t']))
        .collect();

    // Drop trailing empty entries (a trailing `\n` yields a single empty
    // tail element). Empty lines in the middle of the blob will cause the
    // 2/6 line-count match below to fail; here we just tolerate the
    // trailing newline.
    let mut tail_idx = lines.len();
    while tail_idx > 0 && lines[tail_idx - 1].is_empty() {
        tail_idx -= 1;
    }
    let lines = &lines[..tail_idx];

    if lines.is_empty() {
        return Err(ToolkitError::ImportWalletParse(
            "canonicalize_bsms: empty blob after normalize".to_string(),
        ));
    }

    let header = lines[0];
    if header != "BSMS 1.0" {
        return Err(ToolkitError::ImportWalletParse(format!(
            "canonicalize_bsms: expected header `BSMS 1.0`, got {header:?}"
        )));
    }

    // Step 3: locate the descriptor body.
    // - 2-line shape: line 1 carries the descriptor.
    // - 4-line shape (v0.28.0; BIP-129-canonical Round-2): line 1 is the
    //   descriptor; lines 2-3 are path-restrictions + first-address (dropped
    //   per step 4 — the canonical form is always re-emitted as 2-line).
    // - 6-line shape (DEPRECATED in v0.28.0): line 2 is the descriptor;
    //   lines 1/3/4/5 (token + path + first-address + signature) are dropped.
    let descriptor_with_csum = match lines.len() {
        2 => lines[1],
        4 => lines[1],
        6 => lines[2],
        other => {
            return Err(ToolkitError::ImportWalletParse(format!(
                "canonicalize_bsms: expected 2, 4, or 6 lines, got {other}"
            )));
        }
    };

    let canonical_desc = recanonicalize_descriptor(descriptor_with_csum)?;

    // Step 5: re-emit canonical form (always 2-line shape; audit lines
    // dropped per SPEC §7.3.1 step 4).
    Ok(format!("BSMS 1.0\n{canonical_desc}\n"))
}

/// SPEC §7.3.2 — canonicalize a Bitcoin Core `listdescriptors` JSON blob
/// for semantic round-trip comparison.
///
/// 1. Parse JSON via `serde_json`.
/// 2. For each `descriptors[i]`:
///    - `desc`: re-checksum after parse + render.
///    - `active`, `internal`, `range`: preserved.
///    - `timestamp`, `next`, `next_index`: dropped from compare.
/// 3. `wallet_name`: preserved (metadata).
/// 4. Re-serialize with keys sorted alphabetically + 2-space indent +
///    trailing newline.
///
/// Implementation note: the Core export emitter (`wallet_export/bitcoin_core.rs`)
/// emits a top-level JSON array (one entry per multipath-split desc) without
/// the `wallet_name` wrapper, while the importer accepts the `listdescriptors`
/// RPC envelope `{ wallet_name, descriptors: [...] }`. Canonicalize handles
/// BOTH shapes so import-side fixtures + export-side emit can round-trip
/// against each other.
pub(crate) fn canonicalize_bitcoin_core(blob: &[u8]) -> Result<String, ToolkitError> {
    let value: Value = serde_json::from_slice(blob).map_err(|e| {
        ToolkitError::ImportWalletParse(format!("canonicalize_bitcoin_core: invalid JSON: {e}"))
    })?;

    // Normalize to a canonical envelope:
    //   { wallet_name: Option<String>, descriptors: [entry, ...] }
    // Bare-array form (export emitter shape) is hoisted; object form
    // preserves wallet_name and uses its `descriptors` field directly.
    let (wallet_name, entries): (Option<String>, Vec<Value>) = match value {
        Value::Array(arr) => (None, arr),
        Value::Object(map) => {
            let wn = map
                .get("wallet_name")
                .and_then(|v| v.as_str())
                .map(String::from);
            let entries = map
                .get("descriptors")
                .and_then(|v| v.as_array())
                .cloned()
                .ok_or_else(|| {
                    ToolkitError::ImportWalletParse(
                        "canonicalize_bitcoin_core: object form missing `descriptors` array"
                            .to_string(),
                    )
                })?;
            (wn, entries)
        }
        _ => {
            return Err(ToolkitError::ImportWalletParse(
                "canonicalize_bitcoin_core: top-level JSON must be object or array".to_string(),
            ));
        }
    };

    let mut canonical_entries: Vec<Value> = Vec::with_capacity(entries.len());
    for entry in entries {
        let obj = entry.as_object().ok_or_else(|| {
            ToolkitError::ImportWalletParse(
                "canonicalize_bitcoin_core: descriptors[i] is not an object".to_string(),
            )
        })?;

        let desc_with_csum = obj.get("desc").and_then(|v| v.as_str()).ok_or_else(|| {
            ToolkitError::ImportWalletParse(
                "canonicalize_bitcoin_core: descriptors[i].desc is missing or not a string"
                    .to_string(),
            )
        })?;
        let canonical_desc = recanonicalize_descriptor(desc_with_csum)?;

        // Build a fresh entry with only the preserved fields. We use
        // BTreeMap for alphabetic-key ordering at serialize time (BTreeMap
        // serializes its key-value pairs in key-sorted order via serde_json).
        let mut canonical: BTreeMap<String, Value> = BTreeMap::new();
        canonical.insert("desc".to_string(), Value::String(canonical_desc));
        if let Some(active) = obj.get("active") {
            canonical.insert("active".to_string(), active.clone());
        }
        if let Some(internal) = obj.get("internal") {
            canonical.insert("internal".to_string(), internal.clone());
        }
        if let Some(range) = obj.get("range") {
            canonical.insert("range".to_string(), range.clone());
        }
        // SPEC §7.3.2: timestamp, next, next_index DROPPED from compare.

        canonical_entries.push(serde_json::to_value(&canonical).map_err(|e| {
            ToolkitError::ImportWalletParse(format!(
                "canonicalize_bitcoin_core: re-serialize entry: {e}"
            ))
        })?);
    }

    // Build the canonical envelope as a BTreeMap for sorted-key ordering.
    let mut envelope: BTreeMap<String, Value> = BTreeMap::new();
    envelope.insert("descriptors".to_string(), Value::Array(canonical_entries));
    if let Some(wn) = wallet_name {
        envelope.insert("wallet_name".to_string(), Value::String(wn));
    }

    let mut text = serde_json::to_string_pretty(&envelope).map_err(|e| {
        ToolkitError::ImportWalletParse(format!("canonicalize_bitcoin_core: pretty-print: {e}"))
    })?;
    text.push('\n');
    Ok(text)
}

/// SPEC §7.4 — unified-diff (RFC standard) between two strings. Used for
/// the `roundtrip.diff` envelope field + stderr WARNING body.
///
/// Returns the empty string for byte-identical inputs (no diff to render).
/// Header is fixed to `--- input` / `+++ output`.
///
/// Both sides go through [`public_copy`] here, so that no caller can print a
/// line of a wallet file that may hold a private field.
pub(crate) fn unified_diff(old: &str, new: &str) -> String {
    similar::TextDiff::from_lines(&public_copy(old).0, &public_copy(new).0)
        .unified_diff()
        .header("input", "output")
        .to_string()
}

/// Stands for a value that is not shown.
pub(crate) const LEFT_OUT: &str = "(left out)";

/// The fields of the JSON wallet files whose contents may be shown: those the
/// readers use, all of them public. The contents of any other field are left
/// out, since a wallet file can hold a seed or a private key under any name.
#[rustfmt::skip]
const PUBLIC_FIELDS: &[&str] = &[
    // Bitcoin Core
    "wallet_name", "descriptors", "desc", "timestamp", "active", "internal", "range", "next",
    "next_index",
    // Coldcard
    "chain", "xpub", "_pub", "xfp", "account", "name", "first", "deriv", "p2pkh_deriv",
    "p2wpkh_deriv", "p2sh_p2wpkh_deriv", "p2pkh", "p2wpkh", "p2sh_p2wpkh",
    "bip44", "bip45", "bip49", "bip84", "bip86", "bip48_1", "bip48_2",
    // Electrum
    "seed_version", "wallet_type", "use_encryption", "keystore", "type", "derivation",
    "root_fingerprint", "ckcc_xfp", "label", "hw_type",
    // Jade
    "id", "multisig_name", "multisig_file",
    // Sparrow
    "network", "policyType", "scriptType", "defaultPolicy", "miniscript", "script", "keystores",
    "source", "walletModel", "keyDerivation", "masterFingerprint", "derivationPath",
    "extendedPublicKey",
    // Specter
    "blockheight", "descriptor", "devices",
];

/// A copy of a wallet file that may be shown, and whether anything was left out
/// of it. JSON is written again from its parsed form, so that not even a field
/// that is written twice comes through as it stood; a string in it that holds a
/// private key is left out. Any other text, and Jade's `multisig_file`, is a
/// multisig setup file, of which only the lines of a known form are kept.
pub(crate) fn public_copy(text: &str) -> (String, bool) {
    let mut left_out = false;
    let copy = match serde_json::from_str::<Value>(text) {
        Ok(mut value) => {
            hide_private(&mut value, &mut left_out);
            serde_json::to_string_pretty(&value).map_or_else(|_| LEFT_OUT.into(), |s| s + "\n")
        }
        Err(_) => known_setup_lines(text, &mut left_out),
    };
    (copy, left_out)
}

fn hide_private(value: &mut Value, left_out: &mut bool) {
    match value {
        Value::Object(fields) => {
            // A field's own name can be anything too.
            for name in fields.keys().cloned().collect::<Vec<_>>() {
                if reads_as_secret(&name) {
                    fields.remove(&name);
                    fields.insert(LEFT_OUT.into(), Value::String(LEFT_OUT.into()));
                    *left_out = true;
                }
            }
            for (name, v) in fields.iter_mut() {
                if let ("multisig_file", Value::String(s)) = (name.as_str(), &mut *v) {
                    *s = known_setup_lines(s, left_out);
                } else if PUBLIC_FIELDS.contains(&name.as_str()) || is_cosigner_name(name) {
                    hide_private(v, left_out);
                } else if !matches!(v, Value::Null | Value::Bool(_)) {
                    *v = Value::String(LEFT_OUT.into());
                    *left_out = true;
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| hide_private(v, left_out)),
        Value::String(s) if reads_as_secret(s) => {
            *s = LEFT_OUT.into();
            *left_out = true;
        }
        _ => {}
    }
}

/// Electrum's cosigner fields, `x1/` or `x1`.
fn is_cosigner_name(name: &str) -> bool {
    crate::wallet_import::electrum::is_multisig_cosigner_key(name, usize::MAX)
}

/// A name, a label or another free text of a wallet file as the `--json`
/// envelope holds it: itself, or [`LEFT_OUT`] when it reads as a private key or
/// a seed phrase. JSON escapes by its own rules; for text that a terminal shows
/// use [`printed_text`].
pub(crate) fn shown_text(text: &str) -> &str {
    if reads_as_secret(text) {
        LEFT_OUT
    } else {
        text
    }
}

/// Text of a wallet file or a card, or a library's error about it, as a terminal
/// may show it: [`shown_text`], with every character escaped that could move the
/// cursor, end the line or hide or reorder what stands beside it. Every message
/// and every text report uses this, or [`printed_quoted`] for a value in quotes.
pub(crate) fn printed_text(text: impl std::fmt::Display) -> String {
    let text = zeroize::Zeroizing::new(text.to_string());
    escape_controls(shown_text(&text))
}

/// [`printed_text`] as a quoted value. It sets the quote marks itself and
/// escapes `"` and `\` in the text, so the text cannot end the value and go on
/// as another field of the line.
pub(crate) fn printed_quoted(text: impl std::fmt::Display) -> String {
    format!("\"{}\"", escape_quotes(text))
}

/// The inside of [`printed_quoted`].
fn escape_quotes(text: impl std::fmt::Display) -> String {
    let text = zeroize::Zeroizing::new(text.to_string());
    // Before the controls are escaped: their own backslashes stay single.
    let marked = shown_text(&text).replace('\\', "\\\\").replace('"', "\\\"");
    escape_controls(&marked)
}

/// `text` with control and invisible format characters as `\r` or `\u{1b}`.
pub(crate) fn escape_controls(text: &str) -> String {
    let unseen = |c: char| {
        c.is_control()
            || matches!(c, '\u{ad}' | '\u{61c}' | '\u{feff}')
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}')
            || matches!(c, '\u{2060}'..='\u{206f}' | '\u{fff9}'..='\u{fffb}')
            || matches!(c, '\u{e0000}'..='\u{e007f}')
    };
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if unseen(c) {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out
}

/// [`unified_diff`] as a terminal may show it. The secrets are out of it
/// already; its own line ends stay.
pub(crate) fn printed_diff(diff: &str) -> String {
    diff.split_inclusive('\n')
        .map(|line| match line.strip_suffix('\n') {
            Some(body) => escape_controls(body) + "\n",
            None => escape_controls(line),
        })
        .collect()
}

/// A list of field names in a notice, each escaped as in [`printed_quoted`].
pub(crate) fn shown_names(names: &[String]) -> String {
    let shown: Vec<String> = names.iter().map(escape_quotes).collect();
    shown.join(", ")
}

/// [`shown_text`] for every string of a JSON value.
pub(crate) fn show_strings(value: &mut Value) {
    match value {
        Value::String(s) => *s = shown_text(s).to_string(),
        Value::Array(items) => items.iter_mut().for_each(show_strings),
        Value::Object(fields) => fields.values_mut().for_each(show_strings),
        _ => {}
    }
}

/// An extended private or WIF key; 64 hex digits or an ms1 string, also in
/// groups or quotes; a BIP-39 or Electrum phrase whose checksum holds, among
/// any other text; an Electrum seed from before version 2.0, which has no
/// checksum: 12 words of its own list, or 32 hex digits that stand alone; or 20
/// words and more (a SLIP-39 share). An MD5 or a UUID looks like that hex form and
/// is left out with it. A sentence of
/// dictionary words has no valid checksum and is no secret.
///
/// Also any long base58 text that is no extended public key: the private keys of
/// other coins, and a private key that is glued to a public one.
///
/// The text is read in one Unicode form (NFKD), and once more with its escapes
/// read back: an error message writes a line break as `\n`.
pub(crate) fn reads_as_secret(text: &str) -> bool {
    holds_secret(text) || (text.contains('\\') && holds_secret(&unescaped(text)))
}

/// `text` with each escape of JSON or of `{:?}` read back, `\n` and its like as
/// blanks.
fn unescaped(text: &str) -> zeroize::Zeroizing<String> {
    // No escape is shorter than what it stands for.
    let mut out = zeroize::Zeroizing::new(String::with_capacity(text.len()));
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n' | 'r' | 't' | 'b' | 'f') => out.push(' '),
            // `\u00e9` or `\u{e9}`.
            Some('u') => {
                let rest = chars.as_str();
                let (digits, used) = match rest.strip_prefix('{') {
                    Some(braced) => braced
                        .find('}')
                        .map_or(("", 0), |end| (&braced[..end], end + 2)),
                    None => (rest.get(..4).unwrap_or(""), 4),
                };
                match u32::from_str_radix(digits, 16)
                    .ok()
                    .and_then(char::from_u32)
                {
                    Some(c) => {
                        out.push(c);
                        chars = rest[used..].chars();
                    }
                    None => out.push('u'),
                }
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

/// [`reads_as_secret`] for the text as it stands.
fn holds_secret(text: &str) -> bool {
    use unicode_normalization::UnicodeNormalization;
    use zeroize::Zeroizing;
    let bytes = text.nfkd().map(char::len_utf8).sum();
    let mut plain = Zeroizing::new(String::with_capacity(bytes));
    plain.extend(text.nfkd());
    let text = plain.as_str();
    if crate::cmd::xpub_search::address_of_seed::holds_private_key(text) {
        return true;
    }
    let (rest, unknown_key) = without_public_keys(text);
    if unknown_key {
        return true;
    }
    let text = rest.as_str();
    // The text may be a secret: every working copy of it is wiped.
    let mut joined = Zeroizing::new(String::with_capacity(2 * text.len()));
    joined.extend(
        text.chars()
            .filter(|c| !c.is_whitespace() && !"-,\"'`".contains(*c))
            .flat_map(char::to_lowercase),
    );
    let run_of = |s: &str, set: &str| s.chars().take_while(|c| set.contains(*c)).count();
    let hex_run = joined
        .split(|c: char| !c.is_ascii_hexdigit())
        .any(|run| run.len() >= 64);
    // BIP-93: a 128-bit seed makes 48 characters, 45 of them after `ms1`.
    // Any other mark can part a card too.
    let mut letters = Zeroizing::new(String::with_capacity(joined.len()));
    letters.extend(joined.chars().filter(|c| c.is_alphanumeric()));
    let ms1 = letters
        .match_indices("ms1")
        .any(|(i, m)| run_of(&letters[i + m.len()..], "qpzry9x8gf2tvdw0s3jn54khce6mua7l") >= 45);
    if hex_run || ms1 || hex_digits_stand_alone(text, 32) || hex_parted_or_glued(text) {
        return true;
    }
    // The accents of the word lists, apart from their letters in NFKD.
    let accent = |c: char| matches!(c, '\u{300}'..='\u{36f}' | '\u{3099}' | '\u{309a}');
    let words: Vec<Zeroizing<String>> = text
        .split(|c: char| !c.is_alphabetic() && !accent(c))
        .map(|w| w.trim_start_matches(accent))
        .filter(|w| !w.is_empty())
        .map(|w| Zeroizing::new(w.chars().flat_map(char::to_lowercase).collect()))
        .collect();
    let characters = each_chinese_character(&words);
    // Asked by itself: 765 of the 1626 words of the old list are not BIP-39 words.
    let old = crate::wordlists::electrum_old_words();
    let old_seed = [12, 24].iter().any(|&n| {
        words
            .windows(n)
            .any(|phrase| phrase.iter().all(|w| old.contains(w.as_str())))
    });
    old_seed
        || words.len() >= 20
        || holds_checked_phrase(&words, lists_of)
        || holds_checked_phrase(&characters, lists_of)
}

/// Chinese is written without blanks: there each character is a word. None when
/// `words` hold no Chinese.
fn each_chinese_character(words: &[zeroize::Zeroizing<String>]) -> Vec<zeroize::Zeroizing<String>> {
    use zeroize::Zeroizing;
    let chinese = |c: char| matches!(c, '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}');
    let mut characters: Vec<Zeroizing<String>> = Vec::new();
    if words.iter().any(|w| w.contains(chinese)) {
        for word in words {
            let mut rest = word.as_str();
            while let Some(c) = rest.chars().next() {
                // One Chinese character, or the run of other letters up to the next.
                let len = match chinese(c) {
                    true => c.len_utf8(),
                    false => rest.find(chinese).unwrap_or(rest.len()),
                };
                let (one, after) = rest.split_at(len);
                let mut character = Zeroizing::new(String::with_capacity(len));
                character.push_str(one);
                characters.push(character);
                rest = after;
            }
        }
    }
    characters
}

/// The BIP-39 lists that hold `word`, as bits in the order of `Language::ALL`.
fn lists_of(word: &str) -> u16 {
    use std::collections::HashMap;
    static LISTS: std::sync::OnceLock<HashMap<&'static str, u16>> = std::sync::OnceLock::new();
    let lists = LISTS.get_or_init(|| {
        let mut lists = HashMap::new();
        for (i, lang) in bip39::Language::ALL.iter().enumerate() {
            for &word in lang.word_list() {
                *lists.entry(word).or_insert(0) |= 1 << i;
            }
        }
        lists
    });
    lists.get(word).copied().unwrap_or(0)
}

/// Whether 12 to 24 words in a row are a phrase of one list whose checksum
/// holds. `lists_of` is [`lists_of`].
fn holds_checked_phrase(
    words: &[zeroize::Zeroizing<String>],
    mut lists_of: impl FnMut(&str) -> u16,
) -> bool {
    let valid = |lang: bip39::Language, phrase: &[zeroize::Zeroizing<String>]| {
        let mut text = zeroize::Zeroizing::new(String::with_capacity(512));
        for word in phrase {
            text.push_str(word);
            text.push(' ');
        }
        let phrase = text.trim_end();
        bip39::Mnemonic::parse_in(lang, phrase).is_ok()
            || crate::electrum::validate_seed_version(phrase).is_ok()
    };
    let held: Vec<u16> = words.iter().map(|word| lists_of(word)).collect();
    [12, 13, 15, 18, 21, 24].iter().any(|&n| {
        words.windows(n).zip(held.windows(n)).any(|(phrase, held)| {
            let shared = held.iter().fold(u16::MAX, |shared, lists| shared & lists);
            bip39::Language::ALL
                .iter()
                .enumerate()
                .any(|(i, &lang)| shared & (1 << i) != 0 && valid(lang, phrase))
        })
    })
}

/// `text` with a `/` for each extended public key, and whether it holds another
/// base58 run as long as a key: 50 characters and more, in capitals and small
/// letters. An address of one case or a card string is no such run.
fn without_public_keys(text: &str) -> (zeroize::Zeroizing<String>, bool) {
    let base58 = |c: char| c.is_ascii_alphanumeric() && !"0OIl".contains(c);
    let mut rest = zeroize::Zeroizing::new(String::with_capacity(text.len()));
    let mut unknown_key = false;
    let mut left = text;
    while !left.is_empty() {
        let end = left.find(|c| !base58(c)).unwrap_or(left.len());
        let (run, after) = left.split_at(end);
        let public = run.len() > 100
            && crate::slip0132::normalize_xpub_prefix(run)
                .is_ok_and(|(neutral, _)| neutral.parse::<bitcoin::bip32::Xpub>().is_ok());
        if public {
            rest.push('/');
        } else {
            unknown_key |= run.len() >= 50
                && run.contains(|c: char| c.is_ascii_uppercase())
                && run.contains(|c: char| c.is_ascii_lowercase());
            rest.push_str(run);
        }
        let next = after.chars().next().map_or(0, char::len_utf8);
        rest.push_str(&after[..next]);
        left = &after[next..];
    }
    (rest, unknown_key)
}

/// Whether `text` has exactly `n` hex digits that belong to no longer word or
/// number, in one piece or in groups. It makes no copy of the text.
fn hex_digits_stand_alone(text: &str, n: usize) -> bool {
    let between_groups = |c: char| c.is_whitespace() || "-,\"'`".contains(c);
    text.split(|c: char| !c.is_alphanumeric() && !between_groups(c))
        .any(|part| {
            let groups: Vec<&str> = part
                .split(between_groups)
                .filter(|g| !g.is_empty())
                .map(|g| g.strip_prefix("0x").or(g.strip_prefix("0X")).unwrap_or(g))
                .collect();
            (0..groups.len()).any(|first| {
                let mut digits = 0;
                groups[first..]
                    .iter()
                    .take_while(|g| g.chars().all(|c| c.is_ascii_hexdigit()))
                    .any(|g| {
                        digits += g.len();
                        digits == n
                    })
            })
        })
}

/// 32 hex digits of an old Electrum seed, or 64 of a raw key, in groups of two
/// and more parted by any marks (`ac:b7:…`), or 32 and more glued to a word
/// (`seedacb7…`). It makes no copy of the text.
fn hex_parted_or_glued(text: &str) -> bool {
    // The digits before each group of the run of hex groups.
    let mut sums = vec![0];
    let mut total = 0;
    for word in text.split(|c: char| !c.is_alphanumeric()) {
        if word.is_empty() {
            continue;
        }
        let digits = word
            .strip_prefix("0x")
            .or_else(|| word.strip_prefix("0X"))
            .unwrap_or(word);
        if digits.len() >= 2 && digits.chars().all(|c| c.is_ascii_hexdigit()) {
            total += digits.len();
            if total >= 64 || (total >= 32 && sums.binary_search(&(total - 32)).is_ok()) {
                return true;
            }
            sums.push(total);
        } else {
            if word
                .split(|c: char| !c.is_ascii_hexdigit())
                .any(|run| run.len() >= 32)
            {
                return true;
            }
            sums = vec![0];
            total = 0;
        }
    }
    false
}

/// The lines of a setup file that the reader knows, and blank ones; a comment or
/// any other line is left out, since a person can have written anything there.
fn known_setup_lines(text: &str, left_out: &mut bool) -> String {
    use crate::wallet_import::coldcard_multisig::is_known_setup_line;
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        if line.trim().is_empty() || is_known_setup_line(line) {
            out.push_str(line);
            continue;
        }
        *left_out = true;
        out.push_str(LEFT_OUT);
        if line.ends_with('\n') {
            out.push('\n');
        }
    }
    out
}

/// Strip an optional trailing `#<checksum>` from a descriptor, parse via
/// `MsDescriptor::<DescriptorPublicKey>::from_str`, render via `to_string()`,
/// and append the freshly computed BIP-380 checksum.
///
/// This is the per-descriptor heart of both canonicalize helpers. By
/// round-tripping through `Display`, we normalize any cosmetic differences
/// (whitespace, capitalization within hex, etc.) and emit a deterministic
/// `<body>#<checksum>` form.
///
/// On error (parse / re-checksum), returns `ImportWalletParse`.
fn recanonicalize_descriptor(desc_with_csum: &str) -> Result<String, ToolkitError> {
    // Strip any existing checksum suffix BEFORE parsing — miniscript's
    // `from_str` accepts both forms (with or without `#<csum>`), but we
    // want to ensure the re-rendered form carries a freshly computed
    // checksum unconditionally.
    let body_no_csum = match desc_with_csum.rsplit_once('#') {
        Some((body, _)) => body,
        None => desc_with_csum,
    };

    // SPEC bip388-double-star-shorthand-support §0 item 4 — this single
    // helper backs BOTH `canonicalize_bsms` (BSMS `--json` roundtrip; a
    // literal `/**` here previously soft-failed the canonical envelope field
    // with a bogus "canonicalize: parse failed", even though the main parse
    // succeeded) and `canonicalize_bitcoin_core` (harmless no-op — Core never
    // emits `/**`).
    let body_no_csum = crate::parse_descriptor::expand_literal_double_star(body_no_csum);
    let parsed =
        MsDescriptor::<DescriptorPublicKey>::from_str(body_no_csum.as_ref()).map_err(|e| {
            ToolkitError::ImportWalletParse(format!("canonicalize: descriptor parse failed: {e}"))
        })?;

    let rendered = parsed.to_string();
    // miniscript's `Display` impl for `Descriptor` already includes a
    // `#<csum>` suffix; strip it and re-compute via `ChecksumEngine` so
    // the result is deterministic across miniscript versions that might
    // emit subtly different `Display` output for the same descriptor.
    let body_after_display = match rendered.rsplit_once('#') {
        Some((b, _)) => b,
        None => rendered.as_str(),
    };

    let mut eng = ChecksumEngine::new();
    eng.input(body_after_display).map_err(|e| {
        ToolkitError::ImportWalletParse(format!(
            "canonicalize: checksum engine input rejected (descriptor body non-ASCII?): {}",
            crate::wallet_import::roundtrip::printed_text(e)
        ))
    })?;
    let csum = eng.checksum();
    Ok(format!("{body_after_display}#{csum}"))
}

// =============================================================================
// v0.28.0 Phase P0C — canonicalize skeletons for the 6 new wallet-import formats.
//
// Per plan-doc P0C row (R0 I2 + R1-M5 fold): each new parser's B-sub-phase
// scope includes its `canonicalize_<format>` helper. The bodies here are
// `Err(ToolkitError::BadInput("not yet implemented; <format> ingest lands
// in Phase P{N}B".into()))` stubs that satisfy the import dispatch surface
// at `cmd/import_wallet.rs:432-435` (Site 6 in plan-doc §B.2 #6). Per-parser
// P{N}B sub-phases replace the body with a real semantic-canonicalize per
// SPEC §11.x; this signature does not change.
//
// At P0C the skeletons are unreachable in practice (Site 2 + Site 4 panic
// earlier on `--format <new>`, and auto-sniff can't yield a new-format
// verdict until per-parser P{N}A wires the SniffOutcome variant). Returning
// `Err(BadInput)` is the defensive shape — should anything reach a skeleton
// in violation of that contract, it surfaces as a typed BadInput rather
// than a silent empty-string roundtrip.
//
// Per-parser P{N}B → P{N}C ordering: P{N}B installs the real body here;
// P{N}C flips the corresponding Site 2 + Site 4 dispatch arms to invoke
// the format's parser. The Site 6 dispatch already routes via these symbols
// (alphabetical import block at `cmd/import_wallet.rs:50-65`), so P{N}B's
// body-swap is structurally complete the moment the new body lands.
// =============================================================================

/// SPEC §11.3 — canonicalize a Coldcard single-sig generic-JSON blob for
/// semantic round-trip comparison.
///
/// Strategy:
/// 1. JSON-parse.
/// 2. Drop fields the toolkit doesn't preserve on the bundle (any top-level
///    key not in `COLDCARD_PRESERVED_TOP_LEVEL_KEYS`).
/// 3. Re-emit in alphabetical top-level key order via `BTreeMap`. Mirrors
///    `canonicalize_specter` / `canonicalize_sparrow` shape.
///
/// The canonicalization is **semantic, not byte-exact**: two blobs that
/// differ only in top-level key order / dropped extra fields canonicalize
/// to the same string. Per-bipN sub-objects are preserved verbatim (their
/// internal key order is wire-determined by Coldcard firmware emit; we do
/// not reorder them).
pub(crate) fn canonicalize_coldcard(blob: &[u8]) -> Result<String, ToolkitError> {
    use crate::wallet_import::coldcard::COLDCARD_PRESERVED_TOP_LEVEL_KEYS;

    let value: Value = serde_json::from_slice(blob).map_err(|e| {
        ToolkitError::ImportWalletParse(format!("canonicalize_coldcard: invalid JSON: {e}"))
    })?;
    let obj = value.as_object().ok_or_else(|| {
        ToolkitError::ImportWalletParse(
            "canonicalize_coldcard: top-level JSON value is not an object".to_string(),
        )
    })?;

    // Required fields: chain + xfp.
    if obj.get("chain").and_then(|v| v.as_str()).is_none() {
        return Err(ToolkitError::ImportWalletParse(
            "canonicalize_coldcard: missing top-level `chain`".to_string(),
        ));
    }
    if obj.get("xfp").and_then(|v| v.as_str()).is_none() {
        return Err(ToolkitError::ImportWalletParse(
            "canonicalize_coldcard: missing top-level `xfp`".to_string(),
        ));
    }

    let mut canonical: BTreeMap<String, Value> = BTreeMap::new();
    for (k, v) in obj.iter() {
        if COLDCARD_PRESERVED_TOP_LEVEL_KEYS.contains(&k.as_str()) {
            canonical.insert(k.clone(), v.clone());
        }
    }

    let mut text = serde_json::to_string_pretty(&canonical).map_err(|e| {
        ToolkitError::ImportWalletParse(format!("canonicalize_coldcard: pretty-print: {e}"))
    })?;
    text.push('\n');
    Ok(text)
}

/// SPEC §11.4 — canonicalize a Coldcard multisig text blob for semantic
/// round-trip comparison.
///
/// Strategy:
/// 1. CRLF → LF normalize + strip trailing whitespace per line + drop
///    comment lines (`# …`) + drop blank lines for diffing purposes.
/// 2. Parse via `coldcard_multisig::parse_text` to recover the typed
///    header fields + cosigner list (with effective per-cosigner XFPs
///    via the SPEC §11.4.1 truth table).
/// 3. Re-emit in a deterministic canonical form: cosigners sorted lex by the
///    formatted `<XFP>: <xpub>` line (mirrors the toolkit's emit at
///    `wallet_export/coldcard.rs` sortedmulti rule), top-level XFP header
///    DROPPED (redundant with per-cosigner `<XFP>: <xpub>` lines). When all
///    cosigner origin paths agree → a single shared `Derivation:` line; when
///    they DIVERGE → a per-cosigner `Derivation: <path>` line before each
///    cosigner line, each path read from the SAME sorted slot as its xpub
///    (cycle-13a H11-f, so H11's divergent exports survive round-trip-verify
///    instead of being re-collapsed onto cosigner-0's path).
///
/// The canonicalization is **semantic, not byte-exact**: two blobs that
/// parse to the same wallet (regardless of cosigner ordering, comment
/// lines, CRLF vs LF, XFP-header presence, dash vs space in `Policy:`)
/// canonicalize to the same string.
pub(crate) fn canonicalize_coldcard_multisig(blob: &[u8]) -> Result<String, ToolkitError> {
    use crate::wallet_import::coldcard_multisig::{parse_text, ColdcardMsFormat};

    // Re-parse via the dedicated parser; stderr WARNING (xfp divergence)
    // is swallowed for canonicalization — it does not affect the canonical
    // form (effective XFP per truth-table is what's emitted).
    let mut sink: Vec<u8> = Vec::new();
    let parsed = parse_text(blob, &mut sink)?;

    let meta = match &parsed.provenance {
        crate::wallet_import::ImportProvenance::ColdcardMultisig(m) => m,
        _ => {
            return Err(ToolkitError::ImportWalletParse(
                "canonicalize_coldcard_multisig: parser returned non-ColdcardMultisig provenance"
                    .to_string(),
            ));
        }
    };

    // Effective per-cosigner XFP + path from parsed.cosigners (already applied
    // the truth table). cycle-13a H11-f (I-1): keep each cosigner's `<XFP>:
    // <xpub>` line PAIRED with its OWN `m/...` derivation path through the sort,
    // so divergent per-cosigner paths (which H11's divergent export now emits)
    // survive canonicalization instead of being collapsed onto cosigner-0's
    // path. Sort by the formatted cosigner line (mirrors the prior
    // `cosigner_lines.sort()` xpub-lex convention); the per-cosigner path rides
    // along in the SAME tuple so path↔xpub never scramble.
    let mut paired: Vec<(String, String)> = parsed
        .cosigners
        .iter()
        .map(|c| {
            let cosigner_line = format!(
                "{xfp}: {xpub}",
                xfp = c.fingerprint.to_string().to_uppercase(),
                xpub = c.xpub
            );
            let path = format!("m{}", path_components_for_canonical(&c.path));
            (cosigner_line, path)
        })
        .collect();
    // An unsorted wallet's key order is part of the wallet: kept as written.
    if meta.sorted {
        paired.sort_by(|a, b| a.0.cmp(&b.0));
    }

    // Homogeneous derivation → single shared `Derivation:` line (the common
    // case, byte-identical to the pre-cycle-13a canonical form). Heterogeneous
    // → emit a per-cosigner `Derivation: <path>` line before each cosigner
    // line. `windows(2).all(...)` on an empty/1-element slice is vacuously true
    // (single shared form), matching the homogeneous branch.
    let homogeneous = paired.windows(2).all(|w| w[0].1 == w[1].1);

    let format_str = match meta.script_format {
        ColdcardMsFormat::P2wsh => "P2WSH",
        ColdcardMsFormat::P2shP2wsh => "P2SH-P2WSH",
        ColdcardMsFormat::P2sh => "P2SH",
    };

    let mut out = String::new();
    out.push_str(&format!("Name: {}\n", meta.name));
    out.push_str(&format!("Policy: {} of {}\n", meta.policy.k, meta.policy.n));
    if homogeneous {
        // Shared `Derivation:` from the (sorted) cosigners' common path. Use
        // `paired[0].1` (all equal under the homogeneous branch); falls back to
        // cosigner-0's typed path when there are no cosigners (unreachable —
        // policy.n >= 1 is enforced upstream).
        let shared = paired.first().map(|p| p.1.clone()).unwrap_or_else(|| {
            format!(
                "m{}",
                path_components_for_canonical(&parsed.cosigners[0].path)
            )
        });
        out.push_str(&format!("Derivation: {shared}\n"));
    }
    out.push_str(&format!("Format: {}\n", format_str));
    if !meta.sorted {
        out.push_str("Sorted: False\n");
    }
    out.push('\n');
    for (cosigner_line, path) in &paired {
        if !homogeneous {
            // Per-cosigner `Derivation:` immediately before this cosigner's
            // `<XFP>: <xpub>` line — both read from the SAME sorted tuple.
            out.push_str(&format!("Derivation: {path}\n"));
        }
        out.push_str(cosigner_line);
        out.push('\n');
    }
    Ok(out)
}

/// Render a DerivationPath as `/N'/N'/...` components (the form used in
/// the `Derivation:` header value, minus the leading `m`). Mirrors the
/// path-string conversion at `wallet_import/coldcard_multisig.rs`'s
/// `derivation_path_components` but operates on the typed
/// `bitcoin::bip32::DerivationPath`.
fn path_components_for_canonical(path: &bitcoin::bip32::DerivationPath) -> String {
    use bitcoin::bip32::ChildNumber;
    let mut s = String::new();
    for comp in path.into_iter() {
        match comp {
            ChildNumber::Hardened { index } => s.push_str(&format!("/{}'", index)),
            ChildNumber::Normal { index } => s.push_str(&format!("/{}", index)),
        }
    }
    s
}

/// SPEC §11.6 — canonicalize an Electrum 4.x wallet JSON blob for semantic
/// round-trip comparison.
///
/// Strategy:
/// 1. JSON-parse + top-level object check.
/// 2. Preserve `ELECTRUM_PRESERVED_TOP_LEVEL_KEYS` (seed_version, wallet_type,
///    use_encryption, keystore) + dynamic `xN/` per-cosigner keys (matched
///    via the same predicate the parser uses).
/// 3. Re-emit via BTreeMap (alphabetical key ordering) + JSON pretty-print.
///
/// The canonicalization is **semantic, not byte-exact**: two blobs that
/// differ only in top-level key order / dropped extra fields canonicalize
/// to the same string. Of the `keystore` / `xN/` sub-objects only the public
/// fields are kept ([`public_keystore`]): Electrum stores the seed beside them.
pub(crate) fn canonicalize_electrum(blob: &[u8]) -> Result<String, ToolkitError> {
    use crate::wallet_import::electrum::{
        classify_wallet_type, is_multisig_cosigner_key, ElectrumWalletType,
        ELECTRUM_PRESERVED_TOP_LEVEL_KEYS,
    };

    let value: Value = serde_json::from_slice(blob).map_err(|e| {
        ToolkitError::ImportWalletParse(format!("canonicalize_electrum: invalid JSON: {e}"))
    })?;
    let obj = value.as_object().ok_or_else(|| {
        ToolkitError::ImportWalletParse(
            "canonicalize_electrum: top-level JSON value is not an object".to_string(),
        )
    })?;

    // Required fields: seed_version + wallet_type.
    if obj.get("seed_version").and_then(|v| v.as_u64()).is_none() {
        return Err(ToolkitError::ImportWalletParse(
            "canonicalize_electrum: missing or non-integer top-level `seed_version`".to_string(),
        ));
    }
    let wt_str = obj
        .get("wallet_type")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            ToolkitError::ImportWalletParse(
                "canonicalize_electrum: missing or non-string top-level `wallet_type`".to_string(),
            )
        })?;

    // For multisig blobs, derive cosigner count `n` from wallet_type so we
    // know which `xN/` keys to preserve. For non-multisig (standard / 2fa /
    // imported / unknown), n=0 → no `xN/` keys preserved.
    let n: usize = match classify_wallet_type(wt_str) {
        Some(ElectrumWalletType::Multisig { n, .. }) => n as usize,
        _ => 0,
    };

    let mut canonical: BTreeMap<String, Value> = BTreeMap::new();
    for (k, v) in obj.iter() {
        if ELECTRUM_PRESERVED_TOP_LEVEL_KEYS.contains(&k.as_str()) {
            canonical.insert(k.clone(), public_keystore(v));
            continue;
        }
        // Preserve `xN/` cosigner sub-objects for the matched n.
        if is_multisig_cosigner_key(k, n) {
            canonical.insert(k.clone(), public_keystore(v));
        }
    }

    let mut text = serde_json::to_string_pretty(&canonical).map_err(|e| {
        ToolkitError::ImportWalletParse(format!("canonicalize_electrum: pretty-print: {e}"))
    })?;
    text.push('\n');
    Ok(text)
}

/// The public fields of an Electrum keystore; `seed`, `xprv`, `passphrase`,
/// `keypairs` and any other field are dropped. Any other value is kept as it is.
fn public_keystore(value: &Value) -> Value {
    const PUBLIC: &[&str] = &[
        "type",
        "xpub",
        "derivation",
        "root_fingerprint",
        "ckcc_xfp",
        "label",
        "hw_type",
    ];
    match value {
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .filter(|(k, _)| PUBLIC.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// SPEC §11.5 — canonicalize a Blockstream Jade `get_registered_multisig`
/// reply JSON for semantic round-trip comparison.
///
/// Strategy:
/// 1. JSON-parse + top-level object check.
/// 2. Extract `multisig_file` (required) + `multisig_name` (optional,
///    canonical-shape field).
/// 3. Run the inner `multisig_file` text through
///    `canonicalize_coldcard_multisig` (SPEC §11.4 canonical form).
/// 4. Re-emit as BTreeMap (alphabetical key ordering) with:
///    - `multisig_file` → the canonicalized Coldcard-multisig text.
///    - `multisig_name` → preserved verbatim if present.
///    - `id` field is DROPPED (Jade-side request-id, ephemeral; not
///      load-bearing for the wallet identity per SPEC §11.5).
///
/// The canonicalization is **semantic, not byte-exact**: two Jade blobs
/// that wrap the same multisig wallet (regardless of `id` differences,
/// JSON key ordering, or inner Coldcard-multisig firmware-variance) shall
/// canonicalize to the same string.
pub(crate) fn canonicalize_jade(blob: &[u8]) -> Result<String, ToolkitError> {
    let value: Value = serde_json::from_slice(blob).map_err(|e| {
        ToolkitError::ImportWalletParse(format!("canonicalize_jade: invalid JSON: {e}"))
    })?;
    let obj = value.as_object().ok_or_else(|| {
        ToolkitError::ImportWalletParse(
            "canonicalize_jade: top-level JSON value is not an object".to_string(),
        )
    })?;

    let multisig_file = obj
        .get("multisig_file")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            ToolkitError::ImportWalletParse(
                "canonicalize_jade: missing or non-string top-level `multisig_file`".to_string(),
            )
        })?;

    // Inner Coldcard-multisig text → canonical Coldcard-multisig form.
    let inner_canonical = canonicalize_coldcard_multisig(multisig_file.as_bytes())?;

    let mut canonical: BTreeMap<String, Value> = BTreeMap::new();
    canonical.insert("multisig_file".to_string(), Value::String(inner_canonical));
    // Preserve `multisig_name` verbatim if present (canonical-shape field
    // per SPEC §11.5). Drop `id` (request-id, ephemeral).
    if let Some(name) = obj.get("multisig_name") {
        canonical.insert("multisig_name".to_string(), name.clone());
    }

    let mut text = serde_json::to_string_pretty(&canonical).map_err(|e| {
        ToolkitError::ImportWalletParse(format!("canonicalize_jade: pretty-print: {e}"))
    })?;
    text.push('\n');
    Ok(text)
}

/// SPEC §11.1 — canonicalize a Sparrow wallet JSON blob for semantic
/// round-trip comparison.
///
/// Strategy:
/// 1. JSON-parse + top-level object check.
/// 2. Project to a canonical alphabetical-key form (BTreeMap → serialize):
///    - Top-level keys preserved: `name`, `network`, `policyType`,
///      `scriptType`, `defaultPolicy`, `keystores` (the preserved-fields set
///      mirrors `sparrow::SPARROW_PRESERVED_TOP_LEVEL_KEYS`).
///    - All other top-level keys (Sparrow's private metadata: `birthDate`,
///      `gapLimit`, `mixConfig`, etc.) DROPPED.
///    - `defaultPolicy` rebuilt with default `name: "Default"` if absent;
///      `miniscript` rebuilt with only the `script` field preserved.
///    - Each `keystores[i]` rebuilt with only `label`, `source`,
///      `walletModel`, `keyDerivation` (which preserves only
///      `masterFingerprint` + `derivation`), and `extendedPublicKey`.
///    - `extendedPublicKey` passed through the SLIP-132 normalizer for
///      canonical neutral-prefix form.
///
/// Dropped fields (analogous to Core's `timestamp`/`next`/`next_index`):
/// any top-level key NOT in the preserved set is dropped (e.g.,
/// Sparrow's `birthDate`, `gapLimit`, `mixConfig`).
pub(crate) fn canonicalize_sparrow(blob: &[u8]) -> Result<String, ToolkitError> {
    let value: Value = serde_json::from_slice(blob).map_err(|e| {
        ToolkitError::ImportWalletParse(format!("canonicalize_sparrow: invalid JSON: {e}"))
    })?;
    let obj = value.as_object().ok_or_else(|| {
        ToolkitError::ImportWalletParse(
            "canonicalize_sparrow: top-level JSON value is not an object".to_string(),
        )
    })?;

    // BTreeMap → deterministic alphabetical key ordering at serialize time.
    let mut canonical: BTreeMap<String, Value> = BTreeMap::new();

    if let Some(name) = obj.get("name") {
        canonical.insert("name".to_string(), name.clone());
    }
    if let Some(network) = obj.get("network") {
        canonical.insert("network".to_string(), network.clone());
    }
    let policy_type = obj.get("policyType").ok_or_else(|| {
        ToolkitError::ImportWalletParse(
            "canonicalize_sparrow: missing top-level `policyType`".to_string(),
        )
    })?;
    canonical.insert("policyType".to_string(), policy_type.clone());

    let script_type = obj.get("scriptType").ok_or_else(|| {
        ToolkitError::ImportWalletParse(
            "canonicalize_sparrow: missing top-level `scriptType`".to_string(),
        )
    })?;
    canonical.insert("scriptType".to_string(), script_type.clone());

    // defaultPolicy: rebuild as canonical (alphabetical) BTreeMap nesting.
    let default_policy_obj = obj
        .get("defaultPolicy")
        .and_then(|v| v.as_object())
        .ok_or_else(|| {
            ToolkitError::ImportWalletParse(
                "canonicalize_sparrow: missing or non-object `defaultPolicy`".to_string(),
            )
        })?;
    let miniscript_obj = default_policy_obj
        .get("miniscript")
        .and_then(|v| v.as_object())
        .ok_or_else(|| {
            ToolkitError::ImportWalletParse(
                "canonicalize_sparrow: missing or non-object `defaultPolicy.miniscript`"
                    .to_string(),
            )
        })?;
    let script_str = miniscript_obj
        .get("script")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            ToolkitError::ImportWalletParse(
                "canonicalize_sparrow: missing or non-string `defaultPolicy.miniscript.script`"
                    .to_string(),
            )
        })?
        .to_string();
    let mut canonical_miniscript: BTreeMap<String, Value> = BTreeMap::new();
    canonical_miniscript.insert("script".to_string(), Value::String(script_str));
    let mut canonical_default_policy: BTreeMap<String, Value> = BTreeMap::new();
    let policy_name = default_policy_obj
        .get("name")
        .cloned()
        .unwrap_or_else(|| Value::String("Default".to_string()));
    canonical_default_policy.insert("name".to_string(), policy_name);
    canonical_default_policy.insert(
        "miniscript".to_string(),
        serde_json::to_value(&canonical_miniscript).map_err(|e| {
            ToolkitError::ImportWalletParse(format!(
                "canonicalize_sparrow: serialize miniscript: {e}"
            ))
        })?,
    );
    canonical.insert(
        "defaultPolicy".to_string(),
        serde_json::to_value(&canonical_default_policy).map_err(|e| {
            ToolkitError::ImportWalletParse(format!(
                "canonicalize_sparrow: serialize defaultPolicy: {e}"
            ))
        })?,
    );

    // keystores: rebuild each entry as canonical BTreeMap. Drop any
    // non-preserved keystore field (e.g., `passphrase`).
    let keystores = obj
        .get("keystores")
        .and_then(|v| v.as_array())
        .ok_or_else(|| {
            ToolkitError::ImportWalletParse(
                "canonicalize_sparrow: missing or non-array `keystores`".to_string(),
            )
        })?;
    let mut canonical_keystores: Vec<Value> = Vec::with_capacity(keystores.len());
    for (i, ks) in keystores.iter().enumerate() {
        let kobj = ks.as_object().ok_or_else(|| {
            ToolkitError::ImportWalletParse(format!(
                "canonicalize_sparrow: keystores[{i}] is not an object"
            ))
        })?;
        let mut ck: BTreeMap<String, Value> = BTreeMap::new();
        if let Some(v) = kobj.get("label") {
            ck.insert("label".to_string(), v.clone());
        }
        if let Some(v) = kobj.get("source") {
            ck.insert("source".to_string(), v.clone());
        }
        if let Some(v) = kobj.get("walletModel") {
            ck.insert("walletModel".to_string(), v.clone());
        }
        let key_derivation = kobj
            .get("keyDerivation")
            .and_then(|v| v.as_object())
            .ok_or_else(|| {
                ToolkitError::ImportWalletParse(format!(
                    "canonicalize_sparrow: keystores[{i}].keyDerivation missing or not object"
                ))
            })?;
        let mut ckd: BTreeMap<String, Value> = BTreeMap::new();
        if let Some(fp) = key_derivation.get("masterFingerprint") {
            ckd.insert("masterFingerprint".to_string(), fp.clone());
        }
        // `derivation` is what the toolkit wrote up to 0.113.1.
        if let Some(d) = key_derivation
            .get("derivationPath")
            .or_else(|| key_derivation.get("derivation"))
        {
            ckd.insert("derivationPath".to_string(), d.clone());
        }
        ck.insert(
            "keyDerivation".to_string(),
            serde_json::to_value(&ckd).map_err(|e| {
                ToolkitError::ImportWalletParse(format!(
                    "canonicalize_sparrow: serialize keystores[{i}].keyDerivation: {e}"
                ))
            })?,
        );
        // Pass xpub through SLIP-132 normalizer for canonical neutral form.
        // Failure to normalize → preserve verbatim (canonicalize is best-
        // effort; the parse layer surfaces invalid xpubs separately).
        if let Some(xpub_str) = kobj.get("extendedPublicKey").and_then(|v| v.as_str()) {
            let neutral = match crate::slip0132::normalize_xpub_prefix(xpub_str) {
                Ok((n, _)) => n,
                Err(_) => xpub_str.to_string(),
            };
            ck.insert("extendedPublicKey".to_string(), Value::String(neutral));
        }
        canonical_keystores.push(serde_json::to_value(&ck).map_err(|e| {
            ToolkitError::ImportWalletParse(format!(
                "canonicalize_sparrow: serialize keystores[{i}]: {e}"
            ))
        })?);
    }
    canonical.insert("keystores".to_string(), Value::Array(canonical_keystores));

    let mut text = serde_json::to_string_pretty(&canonical).map_err(|e| {
        ToolkitError::ImportWalletParse(format!("canonicalize_sparrow: pretty-print: {e}"))
    })?;
    text.push('\n');
    Ok(text)
}

/// SPEC §11.2 — canonicalize a Specter-DIY wallet JSON blob.
///
/// Re-emit in alphabetical top-level key order via `BTreeMap`. Preserves the
/// four load-bearing fields (`label`, `blockheight`, `descriptor`, `devices`);
/// drops any other top-level key (parser-side `SPECTER_PRESERVED_TOP_LEVEL_KEYS`
/// surfaces dropped fields in `SpecterSourceMetadata.dropped_fields` for
/// the `--json` envelope). Mirrors `canonicalize_sparrow` shape +
/// `canonicalize_bitcoin_core` shape (top-level alphabetical, nested
/// preserved-key projection).
pub(crate) fn canonicalize_specter(blob: &[u8]) -> Result<String, ToolkitError> {
    let value: Value = serde_json::from_slice(blob).map_err(|e| {
        ToolkitError::ImportWalletParse(format!("canonicalize_specter: invalid JSON: {e}"))
    })?;
    let obj = value.as_object().ok_or_else(|| {
        ToolkitError::ImportWalletParse(
            "canonicalize_specter: top-level JSON value is not an object".to_string(),
        )
    })?;

    let mut canonical: BTreeMap<String, Value> = BTreeMap::new();

    let label = obj.get("label").ok_or_else(|| {
        ToolkitError::ImportWalletParse(
            "canonicalize_specter: missing top-level `label`".to_string(),
        )
    })?;
    canonical.insert("label".to_string(), label.clone());

    let blockheight = obj.get("blockheight").ok_or_else(|| {
        ToolkitError::ImportWalletParse(
            "canonicalize_specter: missing top-level `blockheight`".to_string(),
        )
    })?;
    canonical.insert("blockheight".to_string(), blockheight.clone());

    let descriptor = obj.get("descriptor").ok_or_else(|| {
        ToolkitError::ImportWalletParse(
            "canonicalize_specter: missing top-level `descriptor`".to_string(),
        )
    })?;
    canonical.insert("descriptor".to_string(), descriptor.clone());

    let devices = obj.get("devices").ok_or_else(|| {
        ToolkitError::ImportWalletParse(
            "canonicalize_specter: missing top-level `devices`".to_string(),
        )
    })?;
    // Preserve devices verbatim (both legacy string-form + modern object-form
    // are intrinsic to the blob shape; the parser normalizes them, but
    // canonicalize re-emits the on-disk shape).
    canonical.insert("devices".to_string(), devices.clone());

    let mut text = serde_json::to_string_pretty(&canonical).map_err(|e| {
        ToolkitError::ImportWalletParse(format!("canonicalize_specter: pretty-print: {e}"))
    })?;
    text.push('\n');
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A long text has six windows for every word, and several word lists are
    /// searched end to end: each word is asked once which lists hold it.
    #[test]
    fn a_long_text_asks_the_word_lists_once_for_each_word() {
        // Words of no list, and one word of the Chinese lists over and over.
        for word in ["\u{9fa0}", "\u{7684}"] {
            let words = vec![zeroize::Zeroizing::new(word.to_string()); 1000];
            let mut asked = 0;
            holds_checked_phrase(&words, |word| {
                asked += 1;
                lists_of(word)
            });
            assert!(asked <= words.len(), "{word}: {asked}");
        }
    }

    #[test]
    fn the_lists_of_a_word_are_those_that_find_it() {
        let all = bip39::Language::ALL;
        let found = |word: &str| {
            let bit = |(i, lang): (usize, &bip39::Language)| {
                u16::from(lang.find_word(word).is_some()) << i
            };
            all.iter().enumerate().map(bit).sum::<u16>()
        };
        for lang in all {
            let list = lang.word_list();
            for word in [list[0], list[1023], list[2047]] {
                assert_eq!(lists_of(word), found(word), "{word}");
                assert_ne!(lists_of(word), 0, "{word}");
            }
        }
        for word in ["", "mnemonic", "\u{9fa0}"] {
            assert_eq!(lists_of(word), found(word), "{word}");
        }
    }

    /// Every word gets the room it takes and no more. More costs time: each
    /// word is wiped whole, so a room of the whole run for each character of
    /// Chinese is work in the square of its length. Less would move a growing
    /// word and leave a copy that is not wiped.
    #[test]
    fn chinese_characters_take_no_more_room_than_their_text() {
        let words: Vec<zeroize::Zeroizing<String>> = [
            &"\u{7684}".repeat(5000),
            "abc\u{4e00}defgh\u{5728}\u{662f}ij",
            "savings",
        ]
        .into_iter()
        .map(|w| zeroize::Zeroizing::new(w.to_string()))
        .collect();
        let characters = each_chinese_character(&words);
        // 5000, then abc, one, defgh, two and ij, then the run of letters.
        assert_eq!(characters.len(), 5000 + 6 + 1);
        let split: Vec<&str> = characters[5000..].iter().map(|w| w.as_str()).collect();
        assert_eq!(
            split,
            ["abc", "\u{4e00}", "defgh", "\u{5728}", "\u{662f}", "ij", "savings"]
        );
        for word in &characters {
            assert_eq!(word.capacity(), word.len(), "{}", word.as_str());
        }
        let latin = [zeroize::Zeroizing::new("savings".to_string())];
        assert!(each_chinese_character(&latin).is_empty());
    }

    #[test]
    fn a_private_key_beside_a_public_one_is_not_shown() {
        for (text, key) in crate::cmd::xpub_search::address_of_seed::private_beside_public() {
            let shown = shown_text(&text);
            if key.is_empty() {
                assert_eq!(shown, text);
            } else {
                assert!(!shown.contains(key), "{text}");
            }
        }
    }

    #[test]
    fn a_long_base58_text_is_shown_only_when_it_is_a_public_key() {
        // Private keys of other coins (the key 1), and one with other letters around.
        for secret in [
            "T33ydQRKp4FCW5LCLLUB7deioUMoveiwekdwUwyfRDeGZm76aUjV",
            "6u823ozcyt2rjPH8Z2ErsSXJB5PPQwK7VVTwwN4mxLBFrao69XQ",
            "abcKwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWnxyz",
        ] {
            for text in [
                secret.to_string(),
                format!("my wallet {secret}"),
                format!("({XPUB_A}{secret})"),
                format!("{XPUB_A}/{secret}/*"),
                format!("\"{secret}\""),
            ] {
                assert_eq!(shown_text(&text), LEFT_OUT, "{text}");
            }
        }
        for public in [
            XPUB_A.to_string(),
            format!("wsh(multi(2,[{FP_A}/48'/0'/0'/2']{XPUB_A}/<0;1>/*,{XPUB_B}/<0;1>/*))"),
            "bc1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3qccfmv3".to_string(),
            "BC1QRP33G0Q5C5TXSP9ARYSRX4K6ZDKFS4NCE4XJ0GDCCCEFVPYSXF3QCCFMV3".to_string(),
            "Savings of 2026, 3FZbgi29cpjq2GjdwV8eyHuJJnkLtktZc5".to_string(),
        ] {
            assert_eq!(shown_text(&public), public);
        }
    }

    // Canonical xpubs reused from the rest of the test suite. Kept inline
    // (no fixture lookups) for unit-test simplicity.
    const FP_A: &str = "b8688df1";
    const XPUB_A: &str = "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX";
    const FP_B: &str = "28645006";
    const XPUB_B: &str = "xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6";

    fn dummy_csum(body: &str) -> String {
        let mut e = ChecksumEngine::new();
        e.input(body).unwrap();
        e.checksum()
    }

    /// Build a 2-line BSMS blob with a freshly computed checksum.
    fn bsms_2line(desc: &str) -> String {
        let cs = dummy_csum(desc);
        format!("BSMS 1.0\n{desc}#{cs}\n")
    }

    /// Build a 6-line BSMS blob with a freshly computed checksum + arbitrary
    /// audit fields.
    fn bsms_6line(desc: &str) -> String {
        let cs = dummy_csum(desc);
        format!("BSMS 1.0\n00112233aabbccdd\n{desc}#{cs}\nm/48'/0'/0'/2'\nbc1qexample\nH/sig=\n")
    }

    #[test]
    fn canonicalize_bsms_drops_audit_lines() {
        let desc =
            format!("wsh(sortedmulti(2,[{FP_A}/48'/0'/0'/2']{XPUB_A}/<0;1>/*,[{FP_B}/48'/0'/0'/2']{XPUB_B}/<0;1>/*))");
        let blob_2 = bsms_2line(&desc);
        let blob_6 = bsms_6line(&desc);
        let c2 = canonicalize_bsms(blob_2.as_bytes()).unwrap();
        let c6 = canonicalize_bsms(blob_6.as_bytes()).unwrap();
        // Audit lines must be dropped: 6-line canonicalizes to the same
        // form as 2-line.
        assert_eq!(c2, c6);
    }

    #[test]
    fn canonicalize_bsms_normalizes_crlf() {
        let desc = format!("wpkh([{FP_A}/84'/0'/0']{XPUB_A}/<0;1>/*)");
        let blob = bsms_2line(&desc);
        let blob_crlf = blob.replace('\n', "\r\n");
        let a = canonicalize_bsms(blob.as_bytes()).unwrap();
        let b = canonicalize_bsms(blob_crlf.as_bytes()).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn canonicalize_bsms_strips_trailing_whitespace() {
        let desc = format!("wpkh([{FP_A}/84'/0'/0']{XPUB_A}/<0;1>/*)");
        let blob = bsms_2line(&desc);
        // Append trailing whitespace on each line. `canonicalize_bsms`
        // strips both ` ` and `\t` from the end of every line per
        // SPEC §7.3.1 step 2.
        let blob_ws = blob.replace('\n', "  \t\n");
        let a = canonicalize_bsms(blob.as_bytes()).unwrap();
        let b = canonicalize_bsms(blob_ws.as_bytes()).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn canonicalize_bsms_recomputes_checksum() {
        // Feed a blob with a deliberately-incorrect checksum suffix; the
        // canonicalize step must produce the same output as the correctly-
        // checksummed blob (because the body is re-checksummed via
        // ChecksumEngine).
        let desc = format!("wpkh([{FP_A}/84'/0'/0']{XPUB_A}/<0;1>/*)");
        let cs = dummy_csum(&desc);
        let good = format!("BSMS 1.0\n{desc}#{cs}\n");
        let bad = format!("BSMS 1.0\n{desc}#xxxxxxxx\n");
        let a = canonicalize_bsms(good.as_bytes()).unwrap();
        let b = canonicalize_bsms(bad.as_bytes()).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn canonicalize_bsms_rejects_missing_header() {
        let bad = b"NOT BSMS\nwhatever\n";
        assert!(canonicalize_bsms(bad).is_err());
    }

    #[test]
    fn canonicalize_bsms_rejects_wrong_line_count() {
        let bad = b"BSMS 1.0\nfoo\nbar\nbaz\n"; // 4 non-empty lines, neither 2 nor 6.
        assert!(canonicalize_bsms(bad).is_err());
    }

    #[test]
    fn canonicalize_core_object_form_drops_dropped_fields() {
        let desc = format!("wpkh([{FP_A}/84'/0'/0']{XPUB_A}/0/*)");
        let cs = dummy_csum(&desc);
        let with_extras = format!(
            "{{\n  \"wallet_name\": \"a\",\n  \"descriptors\": [\n    {{\n      \"desc\": \"{desc}#{cs}\",\n      \"active\": true,\n      \"internal\": false,\n      \"range\": [0, 1000],\n      \"timestamp\": \"now\",\n      \"next\": 5,\n      \"next_index\": 5\n    }}\n  ]\n}}\n"
        );
        let without_extras = format!(
            "{{\n  \"wallet_name\": \"a\",\n  \"descriptors\": [\n    {{\n      \"desc\": \"{desc}#{cs}\",\n      \"active\": true,\n      \"internal\": false,\n      \"range\": [0, 1000]\n    }}\n  ]\n}}\n"
        );
        let a = canonicalize_bitcoin_core(with_extras.as_bytes()).unwrap();
        let b = canonicalize_bitcoin_core(without_extras.as_bytes()).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn canonicalize_core_object_and_array_match_when_no_wallet_name() {
        // Array-form blob (export emitter shape) vs object-form with the
        // same descriptors. They differ on wallet_name, so we test the
        // bare-array case against an object-form WITHOUT wallet_name.
        let desc = format!("wpkh([{FP_A}/84'/0'/0']{XPUB_A}/0/*)");
        let cs = dummy_csum(&desc);
        let array_form = format!(
            "[\n  {{\n    \"desc\": \"{desc}#{cs}\",\n    \"active\": true,\n    \"internal\": false,\n    \"range\": [0, 1000]\n  }}\n]\n"
        );
        let object_form_no_wn = format!(
            "{{\n  \"descriptors\": [\n    {{\n      \"desc\": \"{desc}#{cs}\",\n      \"active\": true,\n      \"internal\": false,\n      \"range\": [0, 1000]\n    }}\n  ]\n}}\n"
        );
        let a = canonicalize_bitcoin_core(array_form.as_bytes()).unwrap();
        let b = canonicalize_bitcoin_core(object_form_no_wn.as_bytes()).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn canonicalize_core_keys_sorted_alphabetically() {
        let desc = format!("wpkh([{FP_A}/84'/0'/0']{XPUB_A}/0/*)");
        let cs = dummy_csum(&desc);
        let blob = format!(
            "{{\n  \"descriptors\": [\n    {{\n      \"range\": [0, 1000],\n      \"internal\": false,\n      \"desc\": \"{desc}#{cs}\",\n      \"active\": true\n    }}\n  ]\n}}\n"
        );
        let canonical = canonicalize_bitcoin_core(blob.as_bytes()).unwrap();
        // Verify entry-level keys appear in alphabetic order: active, desc,
        // internal, range.
        let active_idx = canonical.find("\"active\"").unwrap();
        let desc_idx = canonical.find("\"desc\"").unwrap();
        let internal_idx = canonical.find("\"internal\"").unwrap();
        let range_idx = canonical.find("\"range\"").unwrap();
        assert!(active_idx < desc_idx);
        assert!(desc_idx < internal_idx);
        assert!(internal_idx < range_idx);
    }

    #[test]
    fn canonicalize_core_recomputes_checksum() {
        let desc = format!("wpkh([{FP_A}/84'/0'/0']{XPUB_A}/0/*)");
        let cs = dummy_csum(&desc);
        let good = format!(
            "{{\n  \"descriptors\": [\n    {{\n      \"desc\": \"{desc}#{cs}\"\n    }}\n  ]\n}}\n"
        );
        let bad = format!(
            "{{\n  \"descriptors\": [\n    {{\n      \"desc\": \"{desc}#xxxxxxxx\"\n    }}\n  ]\n}}\n"
        );
        let a = canonicalize_bitcoin_core(good.as_bytes()).unwrap();
        let b = canonicalize_bitcoin_core(bad.as_bytes()).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn canonicalize_core_rejects_invalid_json() {
        assert!(canonicalize_bitcoin_core(b"not json").is_err());
    }

    #[test]
    fn unified_diff_empty_on_identical_input() {
        assert_eq!(unified_diff("foo\nbar\n", "foo\nbar\n"), "");
    }

    #[test]
    fn unified_diff_nonempty_on_difference() {
        // Lines of a known form; any other line is left out.
        let d = unified_diff(
            "Name: a\nPolicy: 1 of 2\nfoo\n",
            "Name: a\nPolicy: 2 of 2\n",
        );
        assert!(d.contains("--- input"));
        assert!(d.contains("+++ output"));
        assert!(d.contains("-Policy: 1 of 2"));
        assert!(d.contains("+Policy: 2 of 2"));
        assert!(d.contains("-(left out)") && !d.contains("foo"));
    }

    // ========================================================================
    // Fixture-based semantic round-trip cells per SPEC §7.2 + §7.3.
    //
    // These tests read the static fixture files vendored at
    // `crates/mnemonic-toolkit/tests/fixtures/wallet_import/` and exercise
    // the canonicalize helpers against semantic-equivalent variants of each
    // fixture. Pattern per cell:
    //   1. Read fixture bytes.
    //   2. Build a semantically-equivalent variant (CRLF flip, audit-line
    //      injection, key reordering, etc.).
    //   3. Assert `canonicalize(fixture) == canonicalize(variant)`.
    //
    // The crate's integration-test layout uses `tests/fixtures/<path>`
    // relative to the package root; from inside `src/`, the same files
    // resolve via `env!("CARGO_MANIFEST_DIR")`.
    // ========================================================================

    fn read_fixture(name: &str) -> Vec<u8> {
        let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("tests");
        path.push("fixtures");
        path.push("wallet_import");
        path.push(name);
        std::fs::read(&path).unwrap_or_else(|e| panic!("read fixture {}: {e}", path.display()))
    }

    #[test]
    fn fixture_bsms_2line_sortedmulti_2of2_canonicalize_stable() {
        // Sanity: canonicalize is idempotent on a clean fixture.
        let blob = read_fixture("bsms-2line-sortedmulti-2of2.txt");
        let c1 = canonicalize_bsms(&blob).unwrap();
        let c2 = canonicalize_bsms(c1.as_bytes()).unwrap();
        assert_eq!(c1, c2, "canonicalize must be idempotent");
        assert!(c1.starts_with("BSMS 1.0\n"));
        assert!(c1.contains("wsh(sortedmulti(2,"));
    }

    #[test]
    fn fixture_bsms_2line_sortedmulti_2of3_canonicalize_stable() {
        let blob = read_fixture("bsms-2line-sortedmulti-2of3.txt");
        let c = canonicalize_bsms(&blob).unwrap();
        assert!(c.contains("wsh(sortedmulti(2,"));
        // 3 cosigners → 3 origin annotations present.
        let origin_count = c.matches('[').count();
        assert_eq!(origin_count, 3, "expected 3 origin annotations; got: {c}");
    }

    #[test]
    fn fixture_bsms_2line_multi_2of2_canonicalize_stable() {
        // Bare `multi(...)` (declaration-order, not sortedmulti).
        let blob = read_fixture("bsms-2line-multi-2of2.txt");
        let c = canonicalize_bsms(&blob).unwrap();
        assert!(c.contains("sh(multi(2,"));
    }

    #[test]
    fn fixture_bsms_2line_multi_2of3_canonicalize_preserves_declaration_order() {
        // R0 M3 gap-fill: bare `multi(...)` 2-of-3 with cosigners declared
        // in NON-lex order. The canonicalize helper must preserve the
        // declaration order (re-rendering via miniscript's `Display`
        // emits keys in their parsed order for bare `multi(...)`; only
        // `sortedmulti` lex-sorts).
        //
        // Declared xpub-string order in the fixture:
        //   xpub6F... (b8688df1), xpub6B... (5436d724), xpub6D... (28645006)
        // Lex order on xpub byte-strings would be:
        //   xpub6B... < xpub6D... < xpub6F...
        // i.e. lex order = 5436d724, 28645006, b8688df1. The fixture's
        // declaration order differs from lex order in every position;
        // canonicalize must NOT sort.
        let blob = read_fixture("bsms-2line-multi-2of3.txt");
        let c = canonicalize_bsms(&blob).unwrap();

        // Locate each xpub byte-string in the canonical output; assert
        // they appear in DECLARATION order (NOT lex order).
        let pos_xpub_f = c
            .find("xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX")
            .unwrap_or_else(|| panic!("expected xpub6F... in canonical output; got: {c}"));
        let pos_xpub_b = c
            .find("xpub6Buxw9MmbkJr4iAw8SACNci2hQNuPCMwt9P7HkK62ZQAW9UcJaQ2bc6ARD892TToQQ9Rp6AHujHxBLXqAsvn5fRnLfnhKSRfz8qtaoyKUYx")
            .unwrap_or_else(|| panic!("expected xpub6B... in canonical output; got: {c}"));
        let pos_xpub_d = c
            .find("xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6")
            .unwrap_or_else(|| panic!("expected xpub6D... in canonical output; got: {c}"));

        // Declaration order: F < B < D (positionally in the canonical
        // string). Lex order would have been B < D < F.
        assert!(
            pos_xpub_f < pos_xpub_b && pos_xpub_b < pos_xpub_d,
            "canonicalize must preserve declaration order for bare multi(); got positions F={pos_xpub_f}, B={pos_xpub_b}, D={pos_xpub_d}"
        );

        // Idempotency: canon(canon(x)) == canon(x).
        let c2 = canonicalize_bsms(c.as_bytes()).unwrap();
        assert_eq!(c, c2, "canonicalize must be idempotent");

        // 3 cosigner origin annotations present.
        assert_eq!(
            c.matches('[').count(),
            3,
            "expected 3 origin annotations; got: {c}"
        );
    }

    #[test]
    fn fixture_bsms_2line_decay_144_canonicalize_drops_audit() {
        // Decaying-multisig shape. Build a 6-line variant by injecting
        // audit lines; assert it canonicalizes to the same form as the
        // 2-line vendored fixture.
        let blob_2 = read_fixture("bsms-2line-decay-144.txt");
        let c2 = canonicalize_bsms(&blob_2).unwrap();
        // The decay-144 fixture's descriptor body is line index 1.
        let txt = std::str::from_utf8(&blob_2).unwrap();
        let lines: Vec<&str> = txt.split('\n').collect();
        let desc = lines[1];
        let blob_6 =
            format!("BSMS 1.0\n00112233aabbccdd\n{desc}\nm/48'/1'/3'/2'\nbc1qexample\nH/sig=\n");
        let c6 = canonicalize_bsms(blob_6.as_bytes()).unwrap();
        assert_eq!(c2, c6, "audit lines must be dropped");
    }

    #[test]
    fn fixture_bsms_1of1_singlesig_canonicalize_stable() {
        let blob = read_fixture("bsms-1of1-singlesig.txt");
        let c = canonicalize_bsms(&blob).unwrap();
        assert!(c.contains("wpkh(["));
        // Single cosigner → 1 origin annotation.
        assert_eq!(c.matches('[').count(), 1);
    }

    #[test]
    fn fixture_bsms_shwsh_2of3_canonicalize_stable() {
        let blob = read_fixture("bsms-shwsh-2of3.txt");
        let c = canonicalize_bsms(&blob).unwrap();
        assert!(c.contains("sh(wsh(sortedmulti(2,"));
    }

    #[test]
    fn fixture_bsms_testnet_2of2_canonicalize_preserves_tpub() {
        let blob = read_fixture("bsms-testnet-2of2.txt");
        let c = canonicalize_bsms(&blob).unwrap();
        // tpub keys must be preserved through canonicalize (testnet
        // identifier survives the parse → render cycle).
        assert!(c.contains("tpubD"), "testnet tpub must survive: {c}");
    }

    #[test]
    fn fixture_bsms_2line_decaying_multisig_32768_canonicalize_stable() {
        // Pre-existing Phase 2 fixture; ensure it still canonicalizes.
        let blob = read_fixture("bsms_2line_decaying_multisig_32768.txt");
        let c = canonicalize_bsms(&blob).unwrap();
        assert!(c.contains("sln:older(32768)"));
    }

    #[test]
    fn fixture_bsms_crlf_variant_matches_lf_variant() {
        // Read 2-line fixture, transform to CRLF, assert canonicalize
        // produces the same output as the original LF form.
        let blob = read_fixture("bsms-2line-sortedmulti-2of2.txt");
        let lf = std::str::from_utf8(&blob).unwrap();
        let crlf = lf.replace('\n', "\r\n");
        let a = canonicalize_bsms(&blob).unwrap();
        let b = canonicalize_bsms(crlf.as_bytes()).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn fixture_bsms_extra_trailing_newlines_match() {
        // Append a few extra trailing newlines; canonicalize must produce
        // the same output (strip_trailing_empty rule).
        let blob = read_fixture("bsms-2line-sortedmulti-2of2.txt");
        let with_extra = {
            let mut v = blob.clone();
            v.extend_from_slice(b"\n\n\n");
            v
        };
        let a = canonicalize_bsms(&blob).unwrap();
        let b = canonicalize_bsms(&with_extra).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn fixture_core_bip84_mainnet_canonicalize_drops_timestamp() {
        let with_ts = read_fixture("core-bip84-mainnet.json");
        let txt = std::str::from_utf8(&with_ts).unwrap();
        // Strip the timestamp field manually + the trailing comma on
        // `range` so the JSON is still valid.
        let stripped = txt
            .replace(",\n      \"timestamp\": \"now\"\n", "\n")
            .replace("\"range\": [0, 1000],\n", "\"range\": [0, 1000]\n");
        let a = canonicalize_bitcoin_core(&with_ts).unwrap();
        let b = canonicalize_bitcoin_core(stripped.as_bytes()).unwrap();
        assert_eq!(a, b, "timestamp must be dropped from canonical form");
    }

    #[test]
    fn fixture_core_bip49_mainnet_canonicalize_stable() {
        // BIP-49 fixture has 2 entries (receive + change); both must
        // appear in the canonical output.
        let blob = read_fixture("core-bip49-mainnet.json");
        let c = canonicalize_bitcoin_core(&blob).unwrap();
        // 2 entries → 2 `desc:` occurrences.
        assert_eq!(c.matches("\"desc\":").count(), 2);
        assert!(c.contains("sh(wpkh("));
    }

    #[test]
    fn fixture_core_multisig_2of3_canonicalize_preserves_keys() {
        let blob = read_fixture("core-multisig-2of3.json");
        let c = canonicalize_bitcoin_core(&blob).unwrap();
        // 3 cosigner fingerprints all preserved.
        assert!(c.contains("b8688df1"));
        assert!(c.contains("28645006"));
        assert!(c.contains("5436d724"));
    }

    #[test]
    fn fixture_core_testnet_bip84_canonicalize_preserves_tpub() {
        let blob = read_fixture("core-testnet-bip84.json");
        let c = canonicalize_bitcoin_core(&blob).unwrap();
        assert!(c.contains("tpubD"), "testnet tpub must survive: {c}");
    }

    #[test]
    fn fixture_core_multi_bip84_canonicalize_drops_wallet_state() {
        // Existing Phase 3 fixture with no `timestamp`/`next`/`next_index`
        // but with 4 entries; canonicalize must preserve all 4 + drop
        // nothing (nothing to drop).
        let blob = read_fixture("core-multi-bip84.json");
        let c = canonicalize_bitcoin_core(&blob).unwrap();
        assert_eq!(c.matches("\"desc\":").count(), 4);
    }

    #[test]
    fn fixture_core_key_reordering_irrelevant() {
        // Read a Core fixture, manually re-order ENTRY-level keys
        // (active/desc/internal/range/timestamp scrambled), then
        // canonicalize. Output must be byte-identical because
        // canonicalize sorts alphabetically.
        let blob = read_fixture("core-bip84-mainnet.json");
        let original = canonicalize_bitcoin_core(&blob).unwrap();

        // Hand-build a scrambled-key variant of the same data.
        let scrambled = r#"{
  "wallet_name": "bip84_mainnet",
  "descriptors": [
    {
      "timestamp": "now",
      "range": [0, 1000],
      "internal": false,
      "active": true,
      "desc": "wpkh([b8688df1/84'/0'/0']xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX/<0;1>/*)#5ql5mvwg"
    }
  ]
}
"#;
        let scrambled_canonical = canonicalize_bitcoin_core(scrambled.as_bytes()).unwrap();
        assert_eq!(
            original, scrambled_canonical,
            "alphabetic key sort must normalize entry-level key order"
        );
    }

    #[test]
    fn unified_diff_byte_exact_branch_short_circuits() {
        // SPEC §7.4: `diff` is `Some(...)` iff `byte_exact == false`.
        // The helper itself does not gate on byte_exact (the caller does),
        // but for identical inputs it must produce the empty string so
        // the caller can decide cheaply.
        let blob = read_fixture("bsms-2line-sortedmulti-2of2.txt");
        let s = std::str::from_utf8(&blob).unwrap();
        assert_eq!(unified_diff(s, s), "");
    }

    // =========================================================================
    // v0.28.0 Phase P0C — skeleton-canonicalize cells.
    //
    // Each new format's `canonicalize_<format>` helper returns
    // `Err(ToolkitError::BadInput("not yet implemented; <format> ingest lands
    // in Phase P{N}B"))` per plan-doc P0C row. Per-parser P{N}B replaces the
    // body with the real semantic-canonicalize implementation; these cells
    // become regression guards for the skeleton-shape contract and will be
    // REPLACED (not augmented) at P{N}B with format-specific happy-path
    // canonicalize cells.
    //
    // Pinning the error template here defends against accidental
    // "early-flip" of a skeleton body without the matching SPEC §11.x parse
    // contract landing first.
    // =========================================================================

    // =========================================================================
    // canonicalize_coldcard cells (Phase P3B)
    // =========================================================================

    /// SPEC §11.3 — canonicalize_coldcard on a bip84 fixture produces a JSON
    /// object with alphabetically-sorted top-level keys + trailing newline.
    /// Preserved-field set: chain, xfp, xpub, account, bip44, bip49, bip84,
    /// bip86, bip48_1, bip48_2.
    #[test]
    fn canonicalize_coldcard_preserves_required_fields() {
        let blob =
            std::fs::read("tests/fixtures/wallet_import/coldcard-singlesig-bip84-mainnet.json")
                .expect("bip84 fixture readable");
        let canonical = canonicalize_coldcard(&blob).unwrap();
        assert!(canonical.contains("\"chain\":"));
        assert!(canonical.contains("\"xfp\":"));
        assert!(canonical.contains("\"bip84\":"));
        assert!(canonical.contains("\"account\":"));
        assert!(canonical.ends_with('\n'), "trailing newline required");
    }

    /// canonicalize_coldcard is idempotent — re-canonicalize equals canonicalize.
    #[test]
    fn canonicalize_coldcard_idempotent() {
        let blob =
            std::fs::read("tests/fixtures/wallet_import/coldcard-singlesig-bip84-mainnet.json")
                .expect("fixture readable");
        let once = canonicalize_coldcard(&blob).unwrap();
        let twice = canonicalize_coldcard(once.as_bytes()).unwrap();
        assert_eq!(once, twice, "canonicalize_coldcard must be idempotent");
    }

    /// canonicalize_coldcard drops non-preserved top-level fields.
    #[test]
    fn canonicalize_coldcard_drops_non_preserved_top_level_fields() {
        let blob = br#"{
            "chain":"BTC","xfp":"B8688DF1","account":0,
            "bip84":{"name":"p2wpkh","deriv":"m/84'/0'/0'","xfp":"B8688DF1","xpub":"xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX"},
            "this_field_dropped":"x",
            "and_this_too":42
        }"#;
        let canonical = canonicalize_coldcard(blob).unwrap();
        assert!(!canonical.contains("this_field_dropped"));
        assert!(!canonical.contains("and_this_too"));
        assert!(canonical.contains("\"chain\":"));
    }

    /// canonicalize_coldcard reorders top-level keys alphabetically. The
    /// preserved key set is {account, bip44, bip49, bip48_1, bip48_2, bip84,
    /// bip86, chain, xfp, xpub} → alphabetical order moves `chain` after
    /// `bip86` etc. Two blobs with the same content but different on-disk
    /// key ordering canonicalize identically.
    #[test]
    fn canonicalize_coldcard_alphabetizes_keys_across_orderings() {
        let blob_order_a = br#"{
            "chain":"BTC","xfp":"B8688DF1","account":0,
            "bip84":{"name":"p2wpkh","deriv":"m/84'/0'/0'","xfp":"B8688DF1","xpub":"xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX"}
        }"#;
        // Same fields, different on-disk top-level order.
        let blob_order_b = br#"{
            "bip84":{"name":"p2wpkh","deriv":"m/84'/0'/0'","xfp":"B8688DF1","xpub":"xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX"},
            "account":0,"xfp":"B8688DF1","chain":"BTC"
        }"#;
        let canon_a = canonicalize_coldcard(blob_order_a).unwrap();
        let canon_b = canonicalize_coldcard(blob_order_b).unwrap();
        assert_eq!(
            canon_a, canon_b,
            "ordering-only differences must canonicalize identically"
        );
    }

    /// canonicalize_coldcard refuses invalid JSON with parse-class error.
    #[test]
    fn canonicalize_coldcard_invalid_json_returns_parse_error() {
        let err = canonicalize_coldcard(b"{not json").unwrap_err();
        match err {
            ToolkitError::ImportWalletParse(_) => {}
            other => panic!("expected ImportWalletParse, got: {other:?}"),
        }
    }

    /// canonicalize_coldcard refuses missing-chain with parse-class error.
    #[test]
    fn canonicalize_coldcard_missing_chain_refused() {
        let blob = br#"{"xfp":"B8688DF1","bip84":{"name":"p2wpkh","xpub":"xpub..."}}"#;
        let err = canonicalize_coldcard(blob).unwrap_err();
        match err {
            ToolkitError::ImportWalletParse(msg) => {
                assert!(msg.contains("chain"), "msg must cite chain; got: {msg}");
            }
            other => panic!("expected ImportWalletParse, got: {other:?}"),
        }
    }

    /// P4B canonicalize: round-trip a fixture and verify the canonical form
    /// is stable (canonicalize-of-canonicalize == canonicalize). The skeleton
    /// regression cell that previously sat here is replaced — the body is
    /// no longer a stub.
    #[test]
    fn canonicalize_coldcard_multisig_idempotent() {
        let blob =
            std::fs::read("tests/fixtures/wallet_import/coldcard-ms-2of3-p2wsh-with-xfp.txt")
                .expect("fixture file readable");
        let c1 = canonicalize_coldcard_multisig(&blob).unwrap();
        let c2 = canonicalize_coldcard_multisig(c1.as_bytes()).unwrap();
        assert_eq!(c1, c2, "canonicalize_coldcard_multisig must be idempotent");
    }

    /// P4B canonicalize: with-XFP-header fixture and without-XFP-header
    /// fixture canonicalize to the same string (header dropped; same
    /// per-cosigner XFPs + same cosigners + same headers otherwise).
    #[test]
    fn canonicalize_coldcard_multisig_with_and_without_xfp_header_match() {
        let with_blob =
            std::fs::read("tests/fixtures/wallet_import/coldcard-ms-2of3-p2wsh-with-xfp.txt")
                .expect("with-xfp fixture readable");
        let without_blob =
            std::fs::read("tests/fixtures/wallet_import/coldcard-ms-2of3-p2wsh-no-xfp.txt")
                .expect("no-xfp fixture readable");
        let c_with = canonicalize_coldcard_multisig(&with_blob).unwrap();
        let c_without = canonicalize_coldcard_multisig(&without_blob).unwrap();
        assert_eq!(
            c_with, c_without,
            "with-XFP-header and without-XFP-header fixtures must canonicalize identically"
        );
    }

    /// P4B canonicalize: 3-of-5 fixture canonicalizes to a stable form
    /// containing all 5 cosigners (sorted lex by xpub).
    #[test]
    fn canonicalize_coldcard_multisig_3of5_stable() {
        let blob = std::fs::read("tests/fixtures/wallet_import/coldcard-ms-3of5-p2wsh.txt")
            .expect("3of5 fixture readable");
        let c = canonicalize_coldcard_multisig(&blob).unwrap();
        assert!(c.starts_with("Name: TestMs3of5\n"));
        assert!(c.contains("Policy: 3 of 5\n"));
        assert!(c.contains("Format: P2WSH\n"));
        assert!(c.contains("Derivation: m/48'/0'/0'/2'\n"));
        // Counts of XFP-prefixed cosigner lines == 5.
        let cosigner_line_count = c.lines().filter(|l| l.contains(": xpub")).count();
        assert_eq!(cosigner_line_count, 5, "got:\n{c}");
    }

    /// P4B canonicalize: comment lines + CRLF + dash-form Policy are all
    /// stripped/normalized — three variants of the same underlying wallet
    /// canonicalize identically.
    #[test]
    fn canonicalize_coldcard_multisig_cosmetic_variants_match() {
        let xpub_a = "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX";
        let xpub_b = "xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6";
        let xpub_c = "xpub6Buxw9MmbkJr4iAw8SACNci2hQNuPCMwt9P7HkK62ZQAW9UcJaQ2bc6ARD892TToQQ9Rp6AHujHxBLXqAsvn5fRnLfnhKSRfz8qtaoyKUYx";

        let plain = format!(
            "Name: T\n\
Policy: 2 of 3\n\
Derivation: m/48'/0'/0'/2'\n\
Format: P2WSH\n\
\n\
34A3A4F1: {xpub_a}\n\
FF9DFBCF: {xpub_b}\n\
B7F7DFEA: {xpub_c}\n"
        );
        let with_comments = format!(
            "# exported from Coldcard\n\
# wallet xfp = 34A3A4F1\n\
Name: T\n\
Policy: 2-of-3\n\
Derivation: m/48'/0'/0'/2'\n\
Format: P2WSH\n\
\n\
34A3A4F1: {xpub_a}\n\
FF9DFBCF: {xpub_b}\n\
B7F7DFEA: {xpub_c}\n"
        );
        let crlf = plain.replace('\n', "\r\n");

        let c_plain = canonicalize_coldcard_multisig(plain.as_bytes()).unwrap();
        let c_comments = canonicalize_coldcard_multisig(with_comments.as_bytes()).unwrap();
        let c_crlf = canonicalize_coldcard_multisig(crlf.as_bytes()).unwrap();
        assert_eq!(c_plain, c_comments);
        assert_eq!(c_plain, c_crlf);
    }

    /// P4B canonicalize: invalid blob surfaces as `ImportWalletParse` (NOT
    /// the prior P0C-stub `BadInput`); the helper signature contract per
    /// SPEC §7-style helpers (canonicalize errors are parse-class).
    #[test]
    fn canonicalize_coldcard_multisig_invalid_blob_returns_parse_error() {
        let err = canonicalize_coldcard_multisig(b"not a coldcard ms file").unwrap_err();
        match err {
            ToolkitError::ImportWalletParse(_) => {}
            other => panic!("expected ImportWalletParse, got: {other:?}"),
        }
    }

    // ===========================================================================
    // cycle-13a P4 (H11-f / I-1) — canonicalizer preserves per-cosigner paths.
    //
    // Two genuine DEPTH-0 master xpubs (so the re-parse via parse_text does NOT
    // refuse — no supplied XFP needed at depth 0; M-1) carried under DIVERGENT
    // per-cosigner `Derivation:` lines. The canonicalizer must emit per-cosigner
    // `Derivation:` lines rather than stamping cosigner-0's path on all.
    // ===========================================================================

    // Depth-0 master xpubs (pinned in coldcard_multisig::tests; both depth 0).
    const D0_X: &str = "xpub661MyMwAqRbcGQ5dEWgzwBWpcFA5Uc2TKjZy6gqBoHgMGBKn91Q7ooXXCk2cdjU6nh1GW5tF7ttjKiYg2RJ5ybBZscgMqLE7RevfHn4J1jS";
    const D0_Y: &str = "xpub661MyMwAqRbcF4AYTpoZvFuiLUyBtTmtVhoUVutzfJzeCFvNFjRcdtLLaWgDb7gwHmLBTV6gZf4T9rqSnxcu8hcmLigphSiFioYqVFcRSEZ";

    /// #15 — divergent per-cosigner paths are PRESERVED through canonicalization
    /// (per-cosigner `Derivation:` lines emitted, NOT cosigner-0's path on all),
    /// and the canonical form is idempotent. RED before P4 (re-emits the shared
    /// form from `cosigners[0].path`).
    #[test]
    fn canonicalize_coldcard_multisig_divergent_paths_preserves_per_cosigner() {
        // Two depth-0 masters under DISTINCT paths (same coin-type 0).
        let blob = format!(
            "Name: T\n\
Policy: 1 of 2\n\
Format: P2WSH\n\
Derivation: m/48'/0'/0'/2'\n\
{D0_X}\n\
Derivation: m/48'/0'/1'/2'\n\
{D0_Y}\n"
        );
        let canon = canonicalize_coldcard_multisig(blob.as_bytes()).unwrap();
        // BOTH divergent paths must survive (not collapsed to one shared path).
        assert!(
            canon.contains("Derivation: m/48'/0'/0'/2'"),
            "canonical form must preserve cosigner path m/48'/0'/0'/2'; got:\n{canon}"
        );
        assert!(
            canon.contains("Derivation: m/48'/0'/1'/2'"),
            "canonical form must preserve the DISTINCT cosigner path m/48'/0'/1'/2'; got:\n{canon}"
        );
        // Idempotent: canon(canon(blob)) == canon(blob).
        let canon2 = canonicalize_coldcard_multisig(canon.as_bytes()).unwrap();
        assert_eq!(
            canon, canon2,
            "divergent canonicalization must be idempotent"
        );
    }

    /// #15 (companion) — the HOMOGENEOUS case is unchanged: a single shared
    /// `Derivation:` line (the existing `_idempotent` baseline guards this too,
    /// but assert it explicitly against a hand-built homogeneous blob).
    #[test]
    fn canonicalize_coldcard_multisig_homogeneous_stays_single_shared() {
        let blob = format!(
            "Name: T\n\
Policy: 1 of 2\n\
Format: P2WSH\n\
Derivation: m/48'/0'/0'/2'\n\
{D0_X}\n\
Derivation: m/48'/0'/0'/2'\n\
{D0_Y}\n"
        );
        let canon = canonicalize_coldcard_multisig(blob.as_bytes()).unwrap();
        let derivation_lines = canon
            .lines()
            .filter(|l| l.starts_with("Derivation:"))
            .count();
        assert_eq!(
            derivation_lines, 1,
            "homogeneous blob must canonicalize to ONE shared Derivation line; got:\n{canon}"
        );
    }

    // ===========================================================================
    // canonicalize_sparrow cells (Phase P1B)
    // ===========================================================================

    /// SPEC §11.1 — canonicalize_sparrow on a minimal SINGLE wallet produces
    /// a JSON object with alphabetically-sorted top-level keys. Verifies the
    /// preserved-field set: name, network, policyType, scriptType,
    /// defaultPolicy, keystores.
    #[test]
    fn canonicalize_sparrow_single_preserves_required_fields() {
        let blob = br#"{
            "name":"bip84-0","network":"mainnet","policyType":"SINGLE","scriptType":"P2WPKH",
            "defaultPolicy":{"name":"Default","miniscript":{"script":"wpkh(@0/**)"}},
            "keystores":[{
                "label":"bip84-0","source":"SW_WATCH","walletModel":"SPARROW",
                "keyDerivation":{"masterFingerprint":"5436d724","derivation":"m/84'/0'/0'"},
                "extendedPublicKey":"xpub6Bner3L3tdQW367NmmMsWKtMfP7hbu4JxdtbSGdWWjSzLkSUEnT7G9h5GFWUXtifeRhHiUXJuek1qeaTJqnXkveWpiHp8rmt53E8HTMshg9"
            }]
        }"#;
        let canonical = canonicalize_sparrow(blob).unwrap();
        // All required top-level keys present.
        for key in [
            "name",
            "network",
            "policyType",
            "scriptType",
            "defaultPolicy",
            "keystores",
        ] {
            assert!(
                canonical.contains(&format!("\"{key}\"")),
                "missing key {key}: {canonical}"
            );
        }
        // Round-trip via serde_json to verify the canonical form is itself
        // valid JSON with the required top-level keys in a serde_json::Map
        // (which preserves insertion order from BTreeMap → alphabetical).
        let parsed: serde_json::Value =
            serde_json::from_str(&canonical).expect("canonical output must be valid JSON");
        let obj = parsed.as_object().expect("top-level must be object");
        let top_level_keys: Vec<&str> = obj.keys().map(|s| s.as_str()).collect();
        assert_eq!(
            top_level_keys,
            vec![
                "defaultPolicy",
                "keystores",
                "name",
                "network",
                "policyType",
                "scriptType"
            ],
            "top-level keys must be alphabetically ordered in canonical form"
        );
    }

    /// SPEC §11.1 — canonicalize_sparrow is idempotent (re-canonicalize
    /// produces byte-identical output).
    #[test]
    fn canonicalize_sparrow_idempotent() {
        let blob = br#"{
            "name":"bip84-0","network":"mainnet","policyType":"SINGLE","scriptType":"P2WPKH",
            "defaultPolicy":{"name":"Default","miniscript":{"script":"wpkh(@0/**)"}},
            "keystores":[{
                "label":"bip84-0","source":"SW_WATCH","walletModel":"SPARROW",
                "keyDerivation":{"masterFingerprint":"5436d724","derivation":"m/84'/0'/0'"},
                "extendedPublicKey":"xpub6Bner3L3tdQW367NmmMsWKtMfP7hbu4JxdtbSGdWWjSzLkSUEnT7G9h5GFWUXtifeRhHiUXJuek1qeaTJqnXkveWpiHp8rmt53E8HTMshg9"
            }]
        }"#;
        let once = canonicalize_sparrow(blob).unwrap();
        let twice = canonicalize_sparrow(once.as_bytes()).unwrap();
        assert_eq!(once, twice, "canonicalize_sparrow must be idempotent");
    }

    /// SPEC §11.1 — extra top-level fields (Sparrow's `birthDate`,
    /// `gapLimit`) are DROPPED from the canonical form.
    #[test]
    fn canonicalize_sparrow_drops_non_preserved_top_level_fields() {
        let blob = br#"{
            "name":"x","network":"mainnet","policyType":"SINGLE","scriptType":"P2WPKH",
            "defaultPolicy":{"name":"Default","miniscript":{"script":"wpkh(@0/**)"}},
            "keystores":[{
                "label":"x","source":"SW_WATCH","walletModel":"SPARROW",
                "keyDerivation":{"masterFingerprint":"5436d724","derivation":"m/84'/0'/0'"},
                "extendedPublicKey":"xpub6Bner3L3tdQW367NmmMsWKtMfP7hbu4JxdtbSGdWWjSzLkSUEnT7G9h5GFWUXtifeRhHiUXJuek1qeaTJqnXkveWpiHp8rmt53E8HTMshg9"
            }],
            "birthDate":1717000000,
            "gapLimit":20,
            "mixConfig":{"mixers":[]}
        }"#;
        let canonical = canonicalize_sparrow(blob).unwrap();
        assert!(
            !canonical.contains("birthDate"),
            "birthDate must be dropped: {canonical}"
        );
        assert!(
            !canonical.contains("gapLimit"),
            "gapLimit must be dropped: {canonical}"
        );
        assert!(
            !canonical.contains("mixConfig"),
            "mixConfig must be dropped: {canonical}"
        );
    }

    /// SPEC §11.1 — multisig canonicalize preserves all keystores entries in
    /// declaration order with alphabetical sub-key ordering.
    #[test]
    fn canonicalize_sparrow_multi_preserves_keystore_ordering() {
        let blob = br#"{
            "name":"wsh-sortedmulti-0","network":"mainnet","policyType":"MULTI","scriptType":"P2WSH",
            "defaultPolicy":{"name":"Default","miniscript":{"script":"wsh(sortedmulti(2,@0/**,@1/**,@2/**))"}},
            "keystores":[
                {"label":"k1","source":"SW_WATCH","walletModel":"SPARROW",
                 "keyDerivation":{"masterFingerprint":"b8688df1","derivation":"m/48'/0'/0'/2'"},
                 "extendedPublicKey":"xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX"},
                {"label":"k2","source":"SW_WATCH","walletModel":"SPARROW",
                 "keyDerivation":{"masterFingerprint":"28645006","derivation":"m/48'/0'/0'/2'"},
                 "extendedPublicKey":"xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6"},
                {"label":"k3","source":"SW_WATCH","walletModel":"SPARROW",
                 "keyDerivation":{"masterFingerprint":"5436d724","derivation":"m/48'/0'/0'/2'"},
                 "extendedPublicKey":"xpub6Buxw9MmbkJr4iAw8SACNci2hQNuPCMwt9P7HkK62ZQAW9UcJaQ2bc6ARD892TToQQ9Rp6AHujHxBLXqAsvn5fRnLfnhKSRfz8qtaoyKUYx"}
            ]
        }"#;
        let canonical = canonicalize_sparrow(blob).unwrap();
        // All 3 fingerprints present in declaration order.
        let p1 = canonical.find("b8688df1").expect("k1 fp");
        let p2 = canonical.find("28645006").expect("k2 fp");
        let p3 = canonical.find("5436d724").expect("k3 fp");
        assert!(
            p1 < p2 && p2 < p3,
            "keystore ordering must be preserved: {canonical}"
        );
    }

    /// SPEC §11.1 — malformed JSON returns ImportWalletParse.
    #[test]
    fn canonicalize_sparrow_malformed_json_typed_error() {
        let err = canonicalize_sparrow(b"not json").unwrap_err();
        assert!(
            matches!(err, ToolkitError::ImportWalletParse(ref m) if m.contains("invalid JSON"))
        );
    }

    /// SPEC §11.1 — bare-array top-level returns ImportWalletParse.
    #[test]
    fn canonicalize_sparrow_bare_array_typed_error() {
        let err = canonicalize_sparrow(b"[]").unwrap_err();
        assert!(
            matches!(err, ToolkitError::ImportWalletParse(ref m) if m.contains("top-level JSON value is not an object"))
        );
    }

    // ========================================================================
    // canonicalize_electrum (P6B): real body cells. The pre-P6B skeleton-shape
    // test (`canonicalize_electrum_skeleton_returns_not_yet_implemented`) is
    // replaced by the cells below — the body now mirrors `canonicalize_coldcard`
    // (BTreeMap-backed alphabetical key reorder + 4 preserved top-level fields
    // + dynamic `xN/` cosigner keys for multisig).
    // ========================================================================

    #[test]
    fn canonicalize_electrum_standard_reorders_alphabetically() {
        let src = br#"{
            "wallet_type": "standard",
            "seed_version": 17,
            "use_encryption": false,
            "keystore": {"type": "bip32", "xpub": "zpub6qTBTNftBzVTjgVcSUw7vW5N1KQbV93Jnrw314RHGkCkSx4vk6nEWH1MJfReXi2WThvuDRiRpyT7cDoakEcZMQ1iZPgfJgQrcVMR4aJWh6S", "derivation": "m/84'/0'/0'", "root_fingerprint": "5436d724", "label": "Daily"}
        }"#;
        let canon = canonicalize_electrum(src).unwrap();
        // Alphabetical: keystore, seed_version, use_encryption, wallet_type.
        let keystore_idx = canon.find("\"keystore\"").unwrap();
        let seedv_idx = canon.find("\"seed_version\"").unwrap();
        let useenc_idx = canon.find("\"use_encryption\"").unwrap();
        let wtype_idx = canon.find("\"wallet_type\"").unwrap();
        assert!(keystore_idx < seedv_idx);
        assert!(seedv_idx < useenc_idx);
        assert!(useenc_idx < wtype_idx);
    }

    #[test]
    fn canonicalize_electrum_drops_extra_top_level_fields() {
        let src = br#"{
            "seed_version": 17,
            "wallet_type": "standard",
            "use_encryption": false,
            "keystore": {"type": "bip32", "xpub": "zpub...", "derivation": "m/84'/0'/0'", "root_fingerprint": "5436d724"},
            "addresses": {"receiving": ["bc1q..."]},
            "labels": {"tx1": "label"}
        }"#;
        let canon = canonicalize_electrum(src).unwrap();
        assert!(
            !canon.contains("addresses") && !canon.contains("labels"),
            "extra top-level fields must be dropped; got: {canon}"
        );
    }

    #[test]
    fn canonicalize_electrum_multisig_preserves_xn_keys() {
        let src = br#"{
            "seed_version": 17,
            "wallet_type": "2of3",
            "use_encryption": false,
            "x1/": {"xpub": "Zpub1", "derivation": "m/48'/0'/0'/2'"},
            "x2/": {"xpub": "Zpub2", "derivation": "m/48'/0'/0'/2'"},
            "x3/": {"xpub": "Zpub3", "derivation": "m/48'/0'/0'/2'"}
        }"#;
        let canon = canonicalize_electrum(src).unwrap();
        assert!(
            canon.contains("\"x1/\""),
            "x1/ must be preserved; got: {canon}"
        );
        assert!(
            canon.contains("\"x2/\""),
            "x2/ must be preserved; got: {canon}"
        );
        assert!(
            canon.contains("\"x3/\""),
            "x3/ must be preserved; got: {canon}"
        );
    }

    #[test]
    fn canonicalize_electrum_multisig_drops_xn_keys_above_n() {
        // wallet_type "2of3" → preserve x1/, x2/, x3/ only. An out-of-band x4/
        // (e.g., user added a phantom cosigner manually) is dropped.
        let src = br#"{
            "seed_version": 17,
            "wallet_type": "2of3",
            "use_encryption": false,
            "x1/": {"xpub": "Zpub1"},
            "x2/": {"xpub": "Zpub2"},
            "x3/": {"xpub": "Zpub3"},
            "x4/": {"xpub": "Zpub4-phantom"}
        }"#;
        let canon = canonicalize_electrum(src).unwrap();
        assert!(canon.contains("\"x3/\""));
        assert!(
            !canon.contains("\"x4/\""),
            "phantom x4/ must be dropped; got: {canon}"
        );
    }

    #[test]
    fn canonicalize_electrum_invalid_json_returns_parse_error() {
        let err = canonicalize_electrum(b"{not json").unwrap_err();
        match err {
            ToolkitError::ImportWalletParse(msg) => {
                assert!(
                    msg.contains("invalid JSON"),
                    "msg must cite invalid JSON; got: {msg}"
                );
            }
            other => panic!("expected ImportWalletParse, got: {other:?}"),
        }
    }

    #[test]
    fn canonicalize_electrum_missing_seed_version_returns_parse_error() {
        let src = br#"{"wallet_type": "standard"}"#;
        let err = canonicalize_electrum(src).unwrap_err();
        match err {
            ToolkitError::ImportWalletParse(msg) => {
                assert!(
                    msg.contains("seed_version"),
                    "msg must cite seed_version; got: {msg}"
                );
            }
            other => panic!("expected ImportWalletParse, got: {other:?}"),
        }
    }

    #[test]
    fn canonicalize_electrum_ends_with_trailing_newline() {
        let src =
            br#"{"seed_version":17,"wallet_type":"standard","use_encryption":false,"keystore":{}}"#;
        let canon = canonicalize_electrum(src).unwrap();
        assert!(
            canon.ends_with('\n'),
            "canonical form must end with trailing newline"
        );
    }

    // ========================================================================
    // canonicalize_jade (P5B): real body cells. The pre-P5B skeleton-shape
    // test (`canonicalize_jade_skeleton_returns_not_yet_implemented`) is
    // replaced by the cells below — the body now (a) extracts `multisig_file`,
    // (b) runs the inner Coldcard-multisig text through
    // `canonicalize_coldcard_multisig`, (c) re-emits as alphabetical-key
    // BTreeMap-backed JSON with `id` dropped (ephemeral request-id per SPEC
    // §11.5) + `multisig_name` preserved.
    // ========================================================================

    #[test]
    fn canonicalize_jade_invalid_json_returns_parse_error() {
        let err = canonicalize_jade(b"{not json").unwrap_err();
        match err {
            ToolkitError::ImportWalletParse(msg) => {
                assert!(msg.contains("jade"), "msg must cite format; got: {msg}");
                assert!(
                    msg.contains("invalid JSON"),
                    "msg must cite JSON shape; got: {msg}"
                );
            }
            other => panic!("expected ImportWalletParse, got: {other:?}"),
        }
    }

    #[test]
    fn canonicalize_jade_missing_multisig_file_returns_parse_error() {
        let src = br#"{"id":"x","multisig_name":"y"}"#;
        let err = canonicalize_jade(src).unwrap_err();
        match err {
            ToolkitError::ImportWalletParse(msg) => {
                assert!(
                    msg.contains("multisig_file"),
                    "msg must cite missing field; got: {msg}"
                );
            }
            other => panic!("expected ImportWalletParse, got: {other:?}"),
        }
    }

    #[test]
    fn canonicalize_jade_drops_id_preserves_multisig_name() {
        let inner = "\
Name: TestMs2of3
Policy: 2 of 3
Derivation: m/48'/0'/0'/2'
Format: P2WSH
XFP: 34A3A4F1

34A3A4F1: xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX
FF9DFBCF: xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6
B7F7DFEA: xpub6Buxw9MmbkJr4iAw8SACNci2hQNuPCMwt9P7HkK62ZQAW9UcJaQ2bc6ARD892TToQQ9Rp6AHujHxBLXqAsvn5fRnLfnhKSRfz8qtaoyKUYx
";
        let src = serde_json::to_string(&serde_json::json!({
            "id": "ephemeral-request-id",
            "multisig_name": "TestMs2of3",
            "multisig_file": inner,
        }))
        .unwrap();
        let canon = canonicalize_jade(src.as_bytes()).unwrap();
        // `id` MUST be dropped (ephemeral per SPEC §11.5).
        assert!(
            !canon.contains("ephemeral-request-id"),
            "canonical form must drop id; got: {canon}"
        );
        // `multisig_name` MUST be preserved (canonical-shape field).
        assert!(
            canon.contains("TestMs2of3"),
            "canonical form must preserve multisig_name; got: {canon}"
        );
        // Trailing newline.
        assert!(canon.ends_with('\n'));
    }

    #[test]
    fn canonicalize_jade_ends_with_trailing_newline() {
        // Minimal valid blob.
        let inner = "\
Name: Min
Policy: 2 of 2
Derivation: m/48'/0'/0'/2'
Format: P2WSH

34A3A4F1: xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX
FF9DFBCF: xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6
";
        let src = serde_json::to_string(&serde_json::json!({
            "multisig_file": inner,
        }))
        .unwrap();
        let canon = canonicalize_jade(src.as_bytes()).unwrap();
        assert!(canon.ends_with('\n'));
    }

    // ========================================================================
    // canonicalize_specter (P2B): real body cells. The pre-P2B skeleton-shape
    // test (`canonicalize_specter_skeleton_returns_not_yet_implemented`) is
    // replaced by the cells below — the body now mirrors `canonicalize_sparrow`
    // (BTreeMap-backed alphabetical key reorder + 4 preserved top-level fields).
    // ========================================================================

    #[test]
    fn canonicalize_specter_reorders_top_level_keys_alphabetically() {
        // Source order: label, blockheight, descriptor, devices (already
        // alphabetical — but Specter Desktop's wire shape often differs).
        // BTreeMap pretty-print emits keys in alphabetical order regardless
        // of source-blob order.
        let src = br#"{
  "descriptor": "wpkh([5436d724/84'/0'/0']xpub6Bner3L3tdQW367NmmMsWKtMfP7hbu4JxdtbSGdWWjSzLkSUEnT7G9h5GFWUXtifeRhHiUXJuek1qeaTJqnXkveWpiHp8rmt53E8HTMshg9/<0;1>/*)#00lx6ere",
  "label": "Daily",
  "blockheight": 800000,
  "devices": ["unknown"]
}"#;
        let canon = canonicalize_specter(src).unwrap();
        // First key in canonical form is alphabetical-first: "blockheight".
        let bh_idx = canon.find("\"blockheight\"").unwrap();
        let descriptor_idx = canon.find("\"descriptor\"").unwrap();
        let devices_idx = canon.find("\"devices\"").unwrap();
        let label_idx = canon.find("\"label\"").unwrap();
        assert!(bh_idx < descriptor_idx);
        assert!(descriptor_idx < devices_idx);
        assert!(devices_idx < label_idx);
    }

    #[test]
    fn canonicalize_specter_drops_extra_top_level_fields() {
        let src = br#"{
            "label":"x","blockheight":0,
            "descriptor":"wpkh([5436d724/84'/0'/0']xpub6Bner3L3tdQW367NmmMsWKtMfP7hbu4JxdtbSGdWWjSzLkSUEnT7G9h5GFWUXtifeRhHiUXJuek1qeaTJqnXkveWpiHp8rmt53E8HTMshg9/<0;1>/*)#00lx6ere",
            "devices":["unknown"],
            "extra_metadata":"this should be dropped"
        }"#;
        let canon = canonicalize_specter(src).unwrap();
        assert!(
            !canon.contains("extra_metadata"),
            "extra_metadata must be dropped from canonical form; got: {canon}"
        );
    }

    #[test]
    fn canonicalize_specter_invalid_json_returns_parse_error() {
        let err = canonicalize_specter(b"{not json").unwrap_err();
        match err {
            ToolkitError::ImportWalletParse(msg) => {
                assert!(msg.contains("specter"), "msg must cite format; got: {msg}");
                assert!(
                    msg.contains("invalid JSON"),
                    "msg must cite JSON shape; got: {msg}"
                );
            }
            other => panic!("expected ImportWalletParse, got: {other:?}"),
        }
    }

    #[test]
    fn canonicalize_specter_missing_descriptor_returns_parse_error() {
        let src = br#"{"label":"x","blockheight":0,"devices":[]}"#;
        let err = canonicalize_specter(src).unwrap_err();
        match err {
            ToolkitError::ImportWalletParse(msg) => {
                assert!(
                    msg.contains("descriptor"),
                    "msg must cite missing descriptor; got: {msg}"
                );
            }
            other => panic!("expected ImportWalletParse, got: {other:?}"),
        }
    }

    #[test]
    fn canonicalize_specter_ends_with_trailing_newline() {
        let src = br#"{"label":"x","blockheight":0,"descriptor":"wpkh([5436d724/84'/0'/0']xpub6Bner3L3tdQW367NmmMsWKtMfP7hbu4JxdtbSGdWWjSzLkSUEnT7G9h5GFWUXtifeRhHiUXJuek1qeaTJqnXkveWpiHp8rmt53E8HTMshg9/<0;1>/*)#00lx6ere","devices":[]}"#;
        let canon = canonicalize_specter(src).unwrap();
        assert!(
            canon.ends_with('\n'),
            "canonical form must end with trailing newline; got tail: {:?}",
            &canon[canon.len().saturating_sub(5)..]
        );
    }

    #[test]
    fn empty_blob_canonicalize_helpers_return_parse_error() {
        // v0.28.0 Phase P5B: with `canonicalize_jade` now real (the LAST
        // skeleton in the family), ALL 8 canonicalize helpers carry real
        // bodies. The empty-blob contract is now uniform: every helper
        // returns `Err(ToolkitError::ImportWalletParse(...))` (NOT
        // `BadInput("not yet implemented")`), since empty input is
        // semantically a parse error in every format. This cell pins the
        // post-P5B contract — the pre-P5B `skeleton_canonicalize_helpers_
        // accept_empty_blob` skeleton-shape test is replaced.
        for (name, result) in [
            ("bsms", canonicalize_bsms(b"")),
            ("bitcoin-core", canonicalize_bitcoin_core(b"")),
            ("coldcard", canonicalize_coldcard(b"")),
            ("coldcard-multisig", canonicalize_coldcard_multisig(b"")),
            ("electrum", canonicalize_electrum(b"")),
            ("jade", canonicalize_jade(b"")),
            ("sparrow", canonicalize_sparrow(b"")),
            ("specter", canonicalize_specter(b"")),
        ] {
            assert!(
                result.is_err(),
                "{name} canonicalize must error on empty blob; got: {result:?}"
            );
        }
    }

    #[test]
    fn unified_diff_renders_descriptor_diff() {
        // Two semantically-different Bitcoin Core files (BSMS prints no diff);
        // diff must contain both `-` and `+` markers.
        let blob_2of2 = read_fixture("core-bip84-mainnet.json");
        let blob_2of3 = read_fixture("core-bip86-mainnet.json");
        let a = std::str::from_utf8(&blob_2of2).unwrap();
        let b = std::str::from_utf8(&blob_2of3).unwrap();
        let d = unified_diff(a, b);
        assert!(d.contains("--- input"));
        assert!(d.contains("+++ output"));
        // The two fixtures differ in their descriptors → diff must contain
        // change markers.
        assert!(d
            .lines()
            .any(|l| l.starts_with('-') && !l.starts_with("---")));
        assert!(d
            .lines()
            .any(|l| l.starts_with('+') && !l.starts_with("+++")));
    }

    /// Electrum's own test seed from before version 2.0, in its two forms
    /// (`tests/test_wallet_vertical.py`). Five of its words are not in the BIP-39 list.
    const OLD_SEED: &str =
        "powerful random nobody notice nothing important anyway look away hidden message over";
    const OLD_SEED_HEX: &str = "acb740e454c3134901d7c8f16497cc1c";

    #[test]
    fn a_quoted_value_cannot_end_itself() {
        for (text, printed) in [
            ("plain", r#""plain""#),
            (r#"a" b="c"#, r#""a\" b=\"c""#),
            (r#"a\" b"#, r#""a\\\" b""#),
            (r"\u{1b}", r#""\\u{1b}""#),
            ("\u{1b}[2K\r\n\t", r#""\u{1b}[2K\r\n\t""#),
            ("\u{202e}\u{200b}\u{85}", r#""\u{202e}\u{200b}\u{85}""#),
            (
                "caf\u{e9} \u{2713} e\u{301}",
                "\"caf\u{e9} \u{2713} e\u{301}\"",
            ),
            (OLD_SEED, r#""(left out)""#),
        ] {
            assert_eq!(printed_quoted(text), printed);
        }
        assert_eq!(printed_text("a\"\u{1b}"), "a\"\\u{1b}");
        assert_eq!(
            shown_names(&["x\"".into(), "y\u{8}".into()]),
            r#"x\", y\u{8}"#
        );
    }

    /// `text` as `shown_text` gives it, and as a label in `public_copy`.
    fn shown_both_ways(text: &str) -> [bool; 2] {
        let file = serde_json::json!({ "keystore": { "label": text } }).to_string();
        let (copy, left_out) = public_copy(&file);
        assert_eq!(copy.contains(LEFT_OUT), left_out, "{text}: {copy}");
        [shown_text(text) == text, !left_out]
    }

    #[test]
    fn an_old_electrum_seed_is_not_shown_in_words_or_in_hex() {
        let grouped: Vec<&str> = (0..8).map(|i| &OLD_SEED_HEX[i * 4..i * 4 + 4]).collect();
        let numbered: Vec<String> = (1..)
            .zip(OLD_SEED.split(' '))
            .map(|(i, w)| format!("{i}. {w}"))
            .collect();
        for text in [
            OLD_SEED.to_string(),
            OLD_SEED.to_uppercase(),
            format!("{OLD_SEED} {OLD_SEED}"),
            format!("my old Electrum seed: {OLD_SEED} (2012)"),
            numbered.join(" "),
            OLD_SEED_HEX.to_string(),
            OLD_SEED_HEX.to_uppercase(),
            format!("seed {OLD_SEED_HEX}"),
            format!("seed={OLD_SEED_HEX}, made in 2012"),
            format!("0x{OLD_SEED_HEX}"),
            grouped.join(" "),
            grouped.join("-"),
            format!("{OLD_SEED_HEX}{OLD_SEED_HEX}"),
        ] {
            assert_eq!(shown_both_ways(&text), [false, false], "{text}");
        }
    }

    #[test]
    fn public_hex_and_names_are_shown() {
        for text in [
            "Family vault 2 of 3",
            "73c5da0a",
            "73c5da0a, b8688df1 and 28645006",
            // HASH160 and RIPEMD-160 have 40 digits; 31 and 33 are no seed.
            "bc1 6f1b349e7ad3a7e0fd4c9a4a9f9ec4a6f1d0c5b2",
            &OLD_SEED_HEX[1..],
            &format!("{OLD_SEED_HEX}a"),
            // Eleven words of the old list.
            &OLD_SEED[..OLD_SEED.rfind(' ').unwrap()],
        ] {
            assert_eq!(shown_both_ways(text), [true, true], "{text}");
        }
        // The hashes of a descriptor, of 40 and 64 digits, and its fingerprints and paths.
        for desc in [
            "wsh(and_v(v:hash160(6f1b349e7ad3a7e0fd4c9a4a9f9ec4a6f1d0c5b2),older(10)))",
            "wsh(sha256(4743d7c47df21d29e3ed3dfec5d0c0a884ccc2708637dddf771c36d214056954))",
            "wsh(multi(2,[73c5da0a/48'/1'/0'/2']A/<0;1>/*,[b8688df1/48'/1'/0'/2']B/<0;1>/*))",
        ] {
            assert!(!hex_digits_stand_alone(desc, 32), "{desc}");
        }
    }

    #[test]
    fn a_phrase_in_another_unicode_form_is_not_shown() {
        use bip39::Language::{English, TraditionalChinese};
        use bip39::Language::{French, Japanese, Korean, SimplifiedChinese, Spanish};
        use unicode_normalization::UnicodeNormalization;
        let phrase = |lang| {
            let m = bip39::Mnemonic::from_entropy_in(lang, &[0x5a; 16]).unwrap();
            m.words().collect::<Vec<_>>()
        };
        let mut secret = Vec::new();
        for lang in [French, Japanese, Korean, Spanish] {
            let text = phrase(lang).join(" ");
            secret.push(text.nfc().collect::<String>());
            secret.push(text.nfd().collect());
        }
        for lang in [SimplifiedChinese, TraditionalChinese] {
            let compact = phrase(lang).concat();
            secret.push(compact.clone());
            secret.push(format!("my wallet {compact} (2026)"));
            secret.push(format!("\u{94b1}\u{5305}:{compact}"));
        }
        // Full-width letters and digits, and the ideographic space.
        let wide = |text: &str| -> String {
            text.chars()
                .map(|c| match c {
                    ' ' => '\u{3000}',
                    '!'..='~' => char::from_u32(c as u32 + 0xfee0).unwrap(),
                    c => c,
                })
                .collect()
        };
        secret.push(wide(&phrase(English).join(" ")));
        secret.push(wide(OLD_SEED_HEX));
        for text in secret {
            assert_eq!(shown_both_ways(&text), [false, false], "{text}");
        }
        // Names in ordinary letters stay, composed or not.
        for name in [
            "\u{5bb6}\u{5ead}\u{50a8}\u{84c4}\u{94b1}\u{5305}",
            "\u{c9}pargne familiale",
            "E\u{301}pargne familiale",
            "Ahorros de la ni\u{f1}a, 2 de 3",
            "\u{30d5}\u{30a1}\u{30df}\u{30ea}\u{30fc}\u{8ca1}\u{5e03}",
        ] {
            assert_eq!(shown_both_ways(name), [true, true], "{name}");
        }
    }

    #[test]
    fn an_old_hex_seed_parted_or_glued_is_not_shown() {
        let groups = |n: usize, by: &str| {
            let groups: Vec<&str> = (0..32 / n)
                .map(|i| &OLD_SEED_HEX[i * n..(i + 1) * n])
                .collect();
            groups.join(by)
        };
        for text in [
            groups(2, ":"),
            groups(4, ":"),
            groups(8, "."),
            groups(4, "/"),
            groups(2, "_"),
            groups(4, " | "),
            format!("seed {}:{}", &OLD_SEED_HEX[..16], &OLD_SEED_HEX[16..]),
            format!("seed{OLD_SEED_HEX}"),
            format!("{OLD_SEED_HEX}seed"),
            format!("my{}", OLD_SEED_HEX.to_uppercase()),
            // 64 digits, the form of a raw private key.
            format!("{}:{}", groups(4, ":"), groups(4, ":")),
        ] {
            assert_eq!(shown_both_ways(&text), [false, false], "{text}");
        }
        for text in [
            "Vault 2.0, made 2026-12-31 at 10:15",
            "192.168.100.200 / 10.0.0.1",
            "de:ad:be:ef",
            "hash160:6f1b349e7ad3a7e0fd4c9a4a9f9ec4a6f1d0c5b2",
            "wsh(multi(2,[73c5da0a/48'/1'/0'/2']A/<0;1>/*,[b8688df1/48'/1'/0'/2']B/<0;1>/*))",
        ] {
            assert_eq!(shown_both_ways(text), [true, true], "{text}");
        }
    }

    #[test]
    fn a_secret_written_with_escapes_is_not_shown() {
        let ms1 = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
        let words = OLD_SEED.replace(' ', "\n");
        for secret in [
            format!("{}\n{}", &ms1[..20], &ms1[20..]),
            format!("{}\n{}", &OLD_SEED_HEX[..16], &OLD_SEED_HEX[16..]),
            format!("{}\r\n\t{}", &OLD_SEED_HEX[..9], &OLD_SEED_HEX[9..]),
            words,
        ] {
            // As an error writes a value of a JSON file, and as `{:?}` does.
            for text in [
                serde_json::Value::String(secret.clone()).to_string(),
                format!("{secret:?}"),
            ] {
                assert_eq!(printed_text(&text), LEFT_OUT, "{text}");
            }
        }
        for name in [
            r"C:\wallets\new\family",
            r#"the \"big\" one"#,
            r"a\nb\u00e9",
        ] {
            assert_eq!(shown_both_ways(name), [true, true], "{name}");
        }
    }

    #[test]
    fn a_key_with_text_around_it_is_not_shown() {
        use bitcoin::hex::DisplayHex;
        let key = bitcoin::bip32::Xpriv::new_master(bitcoin::Network::Testnet, &[7u8; 32]).unwrap();
        let hex = key.private_key.secret_bytes().to_lower_hex_string();
        let ms1 = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
        for secret in [
            key.to_string(),
            key.to_priv().to_wif(),
            hex,
            ms1.to_string(),
        ] {
            for after in [
                "",
                " x",
                "x",
                "X",
                "1",
                "l",
                "O",
                "0",
                "_a",
                ".",
                ":",
                "/0/*",
                ")",
                "#abcdefgh",
                "?",
                "\u{200b}",
                "\u{e9}",
                "\u{6f22}",
                "\\n",
                "%",
                "=",
                ";",
                "@",
                "+",
            ] {
                for before in ["", "a", "1", "my_", "\u{e9}", "K", "/", "="] {
                    let text = format!("{before}{secret}{after}");
                    assert_eq!(shown_text(&text), LEFT_OUT, "{text}");
                }
            }
        }
    }

    #[test]
    fn an_ms1_card_parted_by_marks_is_not_shown() {
        let ms1 = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
        for by in [":", ".", "/", "_", " | ", "\u{200b}", "\u{ad}"] {
            for text in [
                format!("{}{by}{}", &ms1[..20], &ms1[20..]),
                format!("m{by}{}", &ms1[1..]).to_uppercase(),
            ] {
                assert_eq!(shown_both_ways(&text), [false, false], "{text}");
            }
        }
        for name in [
            "items1: the second, third and fourth vaults",
            "Forms1.2 / backup of 2026",
        ] {
            assert_eq!(shown_both_ways(name), [true, true], "{name}");
        }
    }
}
