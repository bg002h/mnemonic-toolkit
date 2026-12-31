//! Reading what the operator handed us — §8.2e's **ordered** sniffing procedure.
//!
//! The spec calls this an ordered procedure rather than a set of recognisers,
//! and the order is load-bearing at one point in particular: **binary is tested
//! before whitespace removal**, because `0x09`, `0x0a` and `0x20` are ordinary
//! bytes inside a binary PSBT and stripping them corrupts it. Everything after
//! step 2 is text.
//!
//! The steps exist because real user input falls through the obvious ones:
//! line-wrapped base64 is what many wallets and `openssl`-style exports produce,
//! a trailing newline is what every `.psbt` file and terminal paste carries, and
//! uppercase hex with an `0x` prefix is plausible from a person.

use crate::exit::Exit;
use crate::refusal::Refusal;

/// What the operator gave us, after sniffing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// A PSBT, binary or base64-decoded.
    Psbt(Vec<u8>),
    /// A raw signed transaction, from hex.
    ///
    /// **Accepted, loudly warned** (§8.2e). Bitcoin Core's `finalizepsbt`
    /// defaults `extract=true` and returns hex, so refusing this would refuse
    /// the default output of the standard tool at exactly the moment this
    /// workflow starts.
    RawHex(Vec<u8>),
}

/// The PSBT magic, `psbt\xff`.
const PSBT_MAGIC: &[u8] = b"psbt\xff";
/// Every base64 PSBT begins here: the 36 bits of `psbt\xff` that do not depend
/// on the byte after the magic (bh-mt-I20). A candidate filter only; base64 is
/// RECOGNISED by decoding (T23).
pub(crate) const PSBT_BASE64_STEM: &str = "cHNidP";

/// A file in UTF-16, which `>` makes in Windows PowerShell 5.1: named, with the way
/// on. It begins with a byte order mark, as no PSBT, hex or `mt1` string does.
/// `command` is the call that reads the converted text.
pub fn utf16_guard(raw: &[u8], verb: &str, command: &str) -> Result<(), Refusal> {
    if !raw.starts_with(&[0xff, 0xfe]) && !raw.starts_with(&[0xfe, 0xff]) {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::INVALID,
        verb,
        "§8.2e",
        "the input is UTF-16 text",
        "mt reads UTF-8. Windows PowerShell 5.1 writes UTF-16 with `>`. Convert it on \
         the way, with your file's name in place of tx.txt.",
    )
    .with_verbatim(format!(
        "iconv -f UTF-16 -t UTF-8 tx.txt | {command}\n\n\
         or in Windows PowerShell:\n\n\
         Get-Content tx.txt | {command}"
    )))
}

/// Take a UTF-8 byte order mark off the front, as some editors write it.
pub fn without_mark(mut raw: Vec<u8>) -> Vec<u8> {
    if raw.starts_with(&[0xef, 0xbb, 0xbf]) {
        raw.drain(..3);
    }
    raw
}

/// Sniff, in the order §8.2e rules.
pub fn sniff(raw: &[u8]) -> Result<Input, Refusal> {
    // 1. Trim leading/trailing whitespace including CRLF. NOT interior — see below.
    let trimmed = trim_outer(raw);

    // 2. Binary PSBT, BEFORE any interior whitespace is touched.
    if trimmed.starts_with(PSBT_MAGIC) {
        return Ok(Input::Psbt(trimmed.to_vec()));
    }

    // 3. From here it is text. Remove ALL interior whitespace, so line-wrapped
    //    exports at 64 or 76 columns are handled.
    let text: String = match core::str::from_utf8(trimmed) {
        Ok(s) => s.chars().filter(|c| !c.is_whitespace()).collect(),
        Err(_) => {
            recognised_guard(false, trimmed)?;
            unreachable!("recognised_guard(false, ..) returns Err")
        }
    };

    //    (a) base64 PSBT -- recognised by DECODING (T23), then the magic.
    if let Some(bytes) = base64_decode(&text).filter(|b| b.starts_with(PSBT_MAGIC)) {
        return Ok(Input::Psbt(bytes));
    }
    base64_psbt_guard(&text)?;

    //    (b) raw hex — optional 0x, any case, even length
    let hex_body = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(&text);
    if !hex_body.is_empty()
        && hex_body.len() % 2 == 0
        && hex_body.chars().all(|c| c.is_ascii_hexdigit())
    {
        let bytes = hex_to_bytes(hex_body);
        hex_psbt_guard(&bytes)?;
        return Ok(Input::RawHex(bytes));
    }

    //    (c) mt's OWN output, pasted back (F-248).
    //
    //    Reached by the likeliest route there is: run `mt encode`, see the
    //    strings, re-run, and paste back the last thing on screen. The generic
    //    step-4 refusal was CORRECT and useless -- it reported a byte count
    //    while mt was looking at strings of its own manufacture.
    //
    //    `1` is not in the bech32 charset (qpzry9x8gf2tvdw0s3jn54khce6mua7l),
    //    so it can only appear as the HRP separator. Interior whitespace is
    //    already stripped above, so counting `mt1` here is an EXACT count of
    //    strings, not an estimate -- which is why the refusal can quote it.
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("mt1") {
        return Err(pasted_mt1(lower.matches("mt1").count()));
    }

    //    (d) the `tx:` record, pasted back. Same defect as (c) one form over:
    //    since `--qr` exists, mt's own output is sometimes a record, and the
    //    hex check above cannot match it because of the colon.
    if lower.starts_with("tx:") {
        return Err(pasted_tx_record());
    }

    // 4. Nothing matched.
    recognised_guard(false, trimmed)?;
    unreachable!("recognised_guard(false, ..) returns Err")
}

/// `mt verify --transaction` given mt's own output, `mt1` strings or a `tx:`
/// record: the operator ran `verify`, so this says which flag takes what. Run
/// before [`sniff`], whose words for both are `encode`'s. Nothing is echoed.
pub fn transaction_flag_guard(raw: &[u8]) -> Result<(), Refusal> {
    let Ok(text) = core::str::from_utf8(trim_outer(raw)) else {
        return Ok(());
    };
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let lower = text.to_ascii_lowercase();
    // `--in` of `verify` takes no `tx:` record, so it is not offered for one.
    let (verdict, way_out) = if lower.starts_with("mt1") {
        (
            "These are mt1 strings, not a transaction.",
            "Give the strings with --in, and the signed transaction with --transaction.",
        )
    } else if lower.starts_with("tx:") {
        (
            "This is a tx: record, not a transaction.",
            "Give the signed transaction with --transaction.",
        )
    } else {
        return Ok(());
    };
    Err(Refusal::new(Exit::INVALID, "verify", "§8.2e", verdict, "").with_remedy(way_out))
}

/// §8.2e's genuinely ambiguous input: **valid hex AND a PSBT.**
///
/// The refusal must name the REAL problem — telling someone *"invalid
/// transaction"* sends them to look at the wrong thing entirely.
///
/// A named guard rather than an inline branch, so `refusals.toml` can declare
/// it and `mutate-refusals.sh` can neuter it. It had a test and no entry, which
/// is the exact gap the coverage gate exists to close — and the gate could not
/// see it, because it looked in one file and the test lives in another.
pub fn hex_psbt_guard(bytes: &[u8]) -> Result<(), Refusal> {
    if !bytes.starts_with(PSBT_MAGIC) {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::INVALID,
        "encode",
        "§8.2e",
        "input is a hex-encoded PSBT, not a raw transaction",
        "These bytes are valid hex, and decoding them yields the `psbt\\xff` \
         magic — so this is a PSBT that has been hex-encoded rather than a raw \
         signed transaction. mt reads PSBTs in binary or base64.",
    )
    .with_remedy("Pass the .psbt file directly with --in, or convert it to base64."))
}

/// §8.2e step 4, as a **guard** rather than an inline `return`.
///
/// The shape is deliberate: every entry in `tests/refusals.toml` names a
/// `fn … -> Result<(), Refusal>` so `scripts/mutate-refusals.sh` can locate and
/// neuter exactly one check by name. Neutered, `sniff` reaches the
/// `unreachable!` and panics rather than quietly accepting the input — which is
/// a *stronger* control than silent acceptance, not a weaker one, since a
/// panicking binary cannot print the refusal the test is looking for either.
pub fn recognised_guard(matched: bool, bytes: &[u8]) -> Result<(), Refusal> {
    if matched {
        return Ok(());
    }
    Err(unrecognised(bytes))
}

/// §8.2e step 4: name what was seen. Never a bare "invalid input" — an operator
/// who cannot tell *what* mt thought it received cannot fix it.
fn unrecognised(bytes: &[u8]) -> Refusal {
    let seen = if bytes.iter().all(u8::is_ascii_whitespace) {
        "This input is empty."
    } else if std::str::from_utf8(bytes).is_ok_and(|t| !t.contains('\0')) {
        "This input is text and none of these. mt does not show it, since it could be a secret."
    } else {
        "This input is binary data and none of these. mt does not show it, since it could be a secret."
    };
    Refusal::new(
        Exit::INVALID,
        "encode",
        "§8.2e",
        format!(
            "input is not a PSBT or a raw transaction ({} bytes)",
            bytes.len()
        ),
        format!(
            "mt accepts a binary PSBT (magic `psbt\\xff`), a base64 PSBT (beginning \
             `cHNidP`), or a raw signed transaction as hex. {seen}"
        ),
    )
    .with_remedy("Check the file is the one you meant, and pass it with --in.")
}

/// F-248 — the operator pasted `mt encode`'s own output back into it.
///
/// **Never echo the strings.** `mt1` strings are BEARER, exactly like the
/// transaction they carry (§8.2f), so this reports the COUNT and the shape and
/// prints none of them.
fn pasted_mt1(n: usize) -> Refusal {
    Refusal::new(
        Exit::INVALID,
        "encode",
        "§8.2e",
        format!(
            "input is {n} `mt1` string{} — that is mt encode's OUTPUT, not its input",
            if n == 1 { "" } else { "s" }
        ),
        "`mt encode` turns a signed transaction INTO `mt1` strings. It was handed \
         the strings themselves, which is what the last run printed.",
    )
    .with_remedy("Depending on what you meant:")
    // FLUSH-LEFT ON PURPOSE. `Display` prefixes each verbatim line with two
    // spaces and preserves the rest, so any indentation written here is ADDED
    // to that -- and a `\`-continuation carries its source indentation into
    // the string. Columns below are load-bearing; `remedy` would reflow them,
    // which is why this is a verbatim block and not more remedy text.
    .with_verbatim(
        "mt decode    turn these strings back into broadcastable hex
mt verify    check the set is complete and correct, offline
mt inspect   report what is IN the set

To engrave, re-run `mt encode` with the TRANSACTION -- the PSBT or the
raw hex you started from, not what it produced.",
    )
}

/// F-248, second form — the operator pasted `mt encode --qr`'s record back in.
///
/// **Never echo the body.** It is the raw transaction, so printing it into the
/// refusal would put bearer material in a second place — the defect §8.2f
/// exists to prevent.
fn pasted_tx_record() -> Refusal {
    Refusal::new(
        Exit::INVALID,
        "encode",
        "§8.2e",
        "input is a `tx:` record — that is mt encode --qr's OUTPUT, not its input",
        "`mt encode --qr` wraps a signed transaction as `tx:` + hex for \
         `me sysw pack`. It was handed the record it produced.",
    )
    .with_remedy("Depending on what you meant:")
    // Flush-left: see the note in `pasted_mt1`.
    .with_verbatim(
        "me sysw pack   build the payload this record is FOR

To engrave, re-run `mt encode` with the TRANSACTION -- the PSBT or the
raw hex you started from. The record's body is that hex with `tx:` in
front; mt will not strip it for you, because silently accepting a
wrapper it did not ask for is how a mislabelled artifact reaches steel.",
    )
}

/// bh-mt-I2/I20: text that begins like a base64 PSBT but is not one clean
/// base64 text decoding to the magic.
pub fn base64_psbt_guard(text: &str) -> Result<(), Refusal> {
    if !text.starts_with(PSBT_BASE64_STEM) {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::INVALID,
        "encode",
        "§8.2e",
        "input looks like a base64 PSBT but does not decode",
        "The text begins `cHNidP`, as every base64-encoded PSBT does, but it is \
         not one clean base64 text that decodes to the `psbt\\xff` magic: it holds \
         a character outside the base64 alphabet, a `=` before its end, text after \
         its padding, the wrong amount of padding, one character left over at its \
         end, or a last character whose spare bits are not zero; or it decodes \
         cleanly to bytes that do not begin with the magic. It is probably \
         truncated, joined to something else, or has had characters altered in \
         transit.",
    )
    .with_remedy("Re-export the PSBT and pass the file with --in."))
}

fn plural_bytes(n: usize) -> String {
    format!("{n} byte{}", if n == 1 { "" } else { "s" })
}

/// bh-mt-I2: a PSBT parsed from the front of the input must END the input.
pub fn psbt_end_guard(total: usize, used: usize, verb: &str) -> Result<(), Refusal> {
    if used == total {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::INVALID,
        verb,
        "§8.2e",
        format!(
            "the input continues for {} after the end of the PSBT",
            plural_bytes(total - used)
        ),
        format!(
            "The input parses as one complete PSBT ({}) and does not stop there. \
             mt reads exactly one PSBT per input. It will not use the first one \
             and drop the rest, because the rest may be the PSBT you meant.",
            plural_bytes(used)
        ),
    )
    .with_remedy("Pass a file that holds exactly one PSBT."))
}

/// bh-mt-I1: a transaction parsed from the front of the input must END it.
pub fn tx_end_guard(total: usize, used: usize, verb: &str) -> Result<(), Refusal> {
    if used == total {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::INVALID,
        verb,
        "§8.2e",
        format!(
            "the input continues for {} after the end of the transaction",
            plural_bytes(total - used)
        ),
        format!(
            "The hex parses as one complete transaction ({}) and does not stop \
             there. mt reads exactly one transaction per input. It will not use \
             the first one and drop the rest, because the rest may be the \
             transaction you meant.",
            plural_bytes(used)
        ),
    )
    .with_remedy("Pass a file that holds exactly one transaction."))
}

fn trim_outer(raw: &[u8]) -> &[u8] {
    let start = raw
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(raw.len());
    let end = raw
        .iter()
        .rposition(|b| !b.is_ascii_whitespace())
        .map_or(start, |i| i + 1);
    &raw[start..end]
}

fn hex_to_bytes(s: &str) -> Vec<u8> {
    s.as_bytes()
        .chunks(2)
        .map(|p| {
            let hi = (p[0] as char).to_digit(16).unwrap() as u8;
            let lo = (p[1] as char).to_digit(16).unwrap() as u8;
            (hi << 4) | lo
        })
        .collect()
}

/// Canonical base64 (RFC 4648 section 4 alphabet): `Some` iff `s` is exactly the
/// encoding of the returned bytes -- padded when `s` holds any `=`, unpadded
/// when it holds none. Anything a lenient decoder would drop is refused.
fn base64_decode(s: &str) -> Option<Vec<u8>> {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let body = s.trim_end_matches('=');
    let pad = s.len() - body.len();
    if pad > 2 || (pad > 0 && s.len() % 4 != 0) || body.len() % 4 == 1 {
        return None;
    }
    if pad > 0 && (body.len() + pad) % 4 != 0 {
        return None;
    }
    if pad > 0 && (4 - body.len() % 4) % 4 != pad {
        return None;
    }
    let mut out = Vec::with_capacity(body.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in body.bytes() {
        let v = TABLE.iter().position(|&t| t == c)? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xFF) as u8);
        }
    }
    if acc & ((1 << bits) - 1) != 0 {
        return None;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn psbt_bytes() -> Vec<u8> {
        let mut v = PSBT_MAGIC.to_vec();
        v.extend_from_slice(&[0x01, 0x00, 0x00]);
        v
    }

    #[test]
    fn binary_psbt_is_recognised_before_whitespace_is_touched() {
        // A binary PSBT whose body contains 0x0a and 0x20 — ordinary bytes that
        // stripping would destroy. This is why step 2 precedes step 3.
        let mut v = PSBT_MAGIC.to_vec();
        v.extend_from_slice(&[0x0a, 0x20, 0x09, 0x00]);
        match sniff(&v).unwrap() {
            Input::Psbt(b) => assert_eq!(b, v, "interior whitespace bytes were stripped"),
            other => panic!("binary PSBT sniffed as {other:?}"),
        }
    }

    #[test]
    fn line_wrapped_base64_is_accepted() {
        let b64 = base64_encode(&psbt_bytes());
        let mut wrapped = String::new();
        for c in b64.as_bytes().chunks(4) {
            wrapped.push_str(core::str::from_utf8(c).unwrap());
            wrapped.push('\n');
        }
        assert!(matches!(sniff(wrapped.as_bytes()).unwrap(), Input::Psbt(_)));
    }

    #[test]
    fn hex_is_accepted_in_any_case_with_or_without_0x() {
        for s in ["deadbeef", "DEADBEEF", "0xdeadbeef", "  deadbeef\r\n"] {
            assert!(
                matches!(sniff(s.as_bytes()).unwrap(), Input::RawHex(b) if b == vec![0xde,0xad,0xbe,0xef]),
                "hex form {s:?} not accepted"
            );
        }
    }

    /// The one genuinely ambiguous input. It is valid hex AND a PSBT, and the
    /// refusal must name the real problem.
    #[test]
    fn hex_encoded_psbt_is_refused_by_name() {
        use core::fmt::Write as _;
        let mut hex = String::new();
        for b in psbt_bytes() {
            let _ = write!(hex, "{b:02x}");
        }
        let r = sniff(hex.as_bytes()).unwrap_err();
        assert!(
            r.verdict.contains("hex-encoded PSBT"),
            "refusal does not name the real problem: {}",
            r.verdict
        );
    }

    #[test]
    fn unrecognised_input_names_what_was_seen() {
        for (bytes, seen) in [
            (&b"\x01\x02\x00not-anything"[..], "binary data"),
            (b"not-anything", "text"),
            (b" \n", "This input is empty."),
        ] {
            let r = sniff(bytes).unwrap_err();
            assert!(r.mechanism.contains(seen), "{}", r.mechanism);
            assert!(!r.mechanism.contains("01 02"), "{}", r.mechanism);
        }
    }

    fn base64_encode(bytes: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for c in bytes.chunks(3) {
            let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
            let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
            for i in 0..4 {
                if i <= c.len() {
                    out.push(TABLE[((n >> (18 - 6 * i)) & 0x3F) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }
}
