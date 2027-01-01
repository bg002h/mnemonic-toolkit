# ms-codec Rust API

This chapter is the reference for the `ms-codec`\index{ms-codec} crate's public surface at v0.12.1\index{ms-codec v0.12.1} (tag `ms-codec-v0.12.1`, commit `59a84cc` in `bg002h/mnemonic-secret`). It enumerates every public module, function, type, constant, and error variant. The wire format these APIs encode/decode is §II.3; this chapter is the library API only — the `ms-cli` binary lives in a sibling crate and its surface is covered in the end-user manual, not Part V. For the normative wire spec, see `mnemonic-secret/design/SPEC_ms_v0_1.md` and the in-tree BIP draft, plus `mnemonic-secret/MIGRATION.md` for the v0.1 → v0.2 K-of-N share-encoding migration contract.

## V.3.1 Crate purpose

`ms-codec`\index{ms\_codec (crate)} is the reference encoder/decoder for the ms1 secret-card format (HRP `ms`). A card carries one of three payload kinds: BIP-39 entropy (`Entr`, 16, 20, 24, 28, or 32 raw bytes, bijective with BIP-39 word counts 12, 15, 18, 21, 24), the same with its wordlist language (`Mnem`), or a 32-byte hashlock preimage (`Preimage`). It is written as a single codex32 string with HRP `ms`, threshold position `0`, and share-index `s` (BIP-93's "the unshared secret"), or split into K-of-N shares. Unlike `md-codec`\index{md-codec} and `mk-codec`\index{mk-codec} — both of which fork BIP-93's BCH primitives onto HRP-mixed target residues — `ms-codec` adopts BIP-93 codex32 **directly** via Andrew Poelstra's `rust-codex32`\index{rust-codex32} 0.1.0 (CC0), which it carries as its own module `src/codex32/`. The fork-vs-direct asymmetry is deliberate: md1↔mk1's HRP-mixing isn't upstreamable to `rust-codex32`, but ms1's wire is literal BIP-93 plus an envelope, so the upstream encoding fits unchanged.

`ms-codec` wraps this module with one crate-private module (`envelope`) plus public modules for encoding, decoding, correction, inspection, shares, and hashlock preimages. The crate is library-only — `ms-cli` is a sibling binary crate out of Part V scope. Pre-1.0 reference status; the Rust API may shift on any 0.X bump.

## V.3.2 Feature flags

**None.** The crate's `Cargo.toml` declares no `[features]` table; `grep -n '\[features\]'` on the manifest returns no match, and there are no `#[cfg(feature = ...)]` attributes anywhere under `src/`. `cargo doc --no-deps --all-features -p ms-codec` is equivalent to `cargo doc --no-deps -p ms-codec`.

The only crate-level conditional compilation is `#![cfg_attr(not(test), deny(missing_docs))]` at `crates/ms-codec/src/lib.rs` — a test-build relaxation of the missing-docs lint, not a feature gate. The empty feature surface is a deliberate choice: there is no optional-derivation tier, no optional vector-generator binary, and no optional `serde` impl. The content-byte handling lives inside the crate-private `envelope` module (§V.3.7), not behind a flag.

```toml
ms-codec = { git = "https://github.com/bg002h/mnemonic-secret", tag = "ms-codec-v0.12.1" }
```

## V.3.3 Public API by module

Twelve public modules (`bch`, `bch_decode`, `codex32`, `consts`, `decode`, `encode`, `error`, `hashlock`, `inspect`, `payload`, `shares`, `tag`) plus one crate-private module (`envelope`). Re-exports at the crate root pull the most commonly-used items into `ms_codec::`:

```rust
pub use decode::{
    correct_checksum, correct_codeword, decode, decode_with_correction, CorrectionDetail,
};
pub use encode::encode;
pub use error::{Error, Result};
pub use inspect::{inspect, InspectKind, InspectReport};
pub use payload::{Payload, PayloadKind};
pub use shares::{combine_shares, encode_shares, Threshold};
pub use tag::Tag;
```

(`crates/ms-codec/src/lib.rs`.) The crate root re-exports **no** `codex32::*` symbol; the module itself is public (`ms_codec::codex32`). In the rest of the public surface its types appear only in `Error::Codex32(codex32::Error)` plus the `From<codex32::Error> for Error` impl (§V.3.4, §V.3.7). Consumers needing `Codex32String` itself take it from `ms_codec::codex32` — but they should not need to: the crate's `inspect` + `decode` entry points cover every diagnostic and round-trip use case the wrapper is meant to expose.

The crate-private `mod envelope;` (`src/lib.rs`) is where a parsed string's wire invariants (HRP, threshold, share-index, tag, content byte) are checked and where a payload is packaged. Its items are `pub(crate)`, not part of the public surface, and are intentionally undocumented in this chapter. See §V.3.7.

### V.3.3.1 `consts`\index{ms\_codec::consts}

Crate-wide constants for the ms1 wire format (`crates/ms-codec/src/consts.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `HRP`\index{HRP (ms1)} | `pub const HRP: &str = "ms"` | ms1 HRP (BIP-93 codex32 HRP) | `consts.rs::HRP` |
| `SEPARATOR`\index{SEPARATOR (bech32)} | `pub const SEPARATOR: char = '1'` | BIP-93 separator character | `consts.rs::SEPARATOR` |
| `RESERVED_PREFIX`\index{RESERVED\_PREFIX (ms1)} | `pub const RESERVED_PREFIX: u8 = 0x00` | content byte of an `Entr` payload | `consts.rs::RESERVED_PREFIX` |
| `THRESHOLD_V01`\index{THRESHOLD\_V01} | `pub const THRESHOLD_V01: u8 = b'0'` | v0.1 emit-side threshold value (ASCII `'0'`) | `consts.rs::THRESHOLD_V01` |
| `SHARE_INDEX_V01`\index{SHARE\_INDEX\_V01} | `pub const SHARE_INDEX_V01: u8 = b's'` | v0.1 emit-side share-index value (ASCII `'s'` per BIP-93 "the unshared secret") | `consts.rs::SHARE_INDEX_V01` |
| `CHECKSUM_LEN_SHORT`\index{CHECKSUM\_LEN\_SHORT} | `pub const CHECKSUM_LEN_SHORT: usize = 13` | short codex32 checksum length in characters | `consts.rs::CHECKSUM_LEN_SHORT` |
| `VALID_ENTR_LENGTHS`\index{VALID\_ENTR\_LENGTHS} | `pub const VALID_ENTR_LENGTHS: &[usize] = &[16, 20, 24, 28, 32]` | allowed v0.1 entr entropy byte lengths (bijective with BIP-39 word counts {12,15,18,21,24}) | `consts.rs::VALID_ENTR_LENGTHS` |
| `VALID_STR_LENGTHS`\index{VALID\_STR\_LENGTHS} | `pub const VALID_STR_LENGTHS: &[usize] = &[50, 56, 62, 69, 75]` | allowed total ms1 string lengths of an `Entr` card (HRP + sep + threshold + id + share + payload + cksum) | `consts.rs::VALID_STR_LENGTHS` |
| `TAG_ENTR`\index{TAG\_ENTR} | `pub const TAG_ENTR: [u8; 4] = *b"entr"` | 4-byte type tag — v0.1 emit (also accept) | `consts.rs::TAG_ENTR` |
| `RESERVED_NOT_EMITTED_V01`\index{RESERVED\_NOT\_EMITTED\_V01} | `pub const RESERVED_NOT_EMITTED_V01: &[[u8; 4]] = &[*b"seed", *b"xprv", *b"prvk"]` | 4-byte type tags reserved and not emitted (decoder + encoder reject) | `consts.rs::RESERVED_NOT_EMITTED_V01` |
| `MNEM_PREFIX` | `pub const MNEM_PREFIX: u8 = 0x02` | v0.2 mnem-prefix byte (type discriminator for Mnem payloads). | `consts.rs::MNEM_PREFIX` |
| `PREIMAGE_PREFIX` | `pub const PREIMAGE_PREFIX: u8 = 0x03` | v0.8 preimage-prefix byte: `[0x03][X:32]`, a hashlock preimage (SPEC_ms_hashlock §1). | `consts.rs::PREIMAGE_PREFIX` |
| `VALID_PREIMAGE_STR_LENGTHS` | `pub const VALID_PREIMAGE_STR_LENGTHS: &[usize]` | The only string length a preimage single can have: 9 fixed + ceil(33*8/5)=53 payload + 13 cksum. | `consts.rs::VALID_PREIMAGE_STR_LENGTHS` |
| `TAG_HASH` | `pub const TAG_HASH: [u8; 4]` | 4-byte type tag carried by preimage SINGLES (SPEC_ms_hashlock §1, L14). | `consts.rs::TAG_HASH` |
| `VALID_MNEM_STR_LENGTHS` | `pub const VALID_MNEM_STR_LENGTHS: &[usize]` | Allowed v0.2 mnem total ms1 string lengths (byte-aligned: prefix + lang + entropy). | `consts.rs::VALID_MNEM_STR_LENGTHS` |
| `MNEM_LANGUAGE_NAMES` | `pub const MNEM_LANGUAGE_NAMES: [&str; 10]` | BIP-39 wordlist language names indexed by language byte (0 = English). | `consts.rs::MNEM_LANGUAGE_NAMES` |
| `RESERVED_ID_BLOCKLIST` | `pub const RESERVED_ID_BLOCKLIST: &[[u8; 4]]` | Anti-collision blocklist for the random 4-char `id` of a v0.2 K-of-N share-set (SPEC_ms_v0_2_kofn §2). | `consts.rs::RESERVED_ID_BLOCKLIST` |

(No functions, types, or traits in this module.)

### V.3.3.2 `decode`\index{ms\_codec::decode}

Top-level decoder (`crates/ms-codec/src/decode.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `decode`\index{decode (ms-codec)} | `fn decode(s: &str) -> Result<(Tag, Payload)>` | decode a single ms1 string into `(Tag, Payload)`: BIP-93 parse and checksum, length, HRP, threshold and share-index, tag, content byte (version and kind), payload length, and the match of tag and kind. One share of a K-of-N set is refused with `IsShareNotSingleString` | `decode.rs::decode` |
| `ALL_CARD_LENGTHS` | `pub const ALL_CARD_LENGTHS: &[usize]` | Every length a card or a share of any kind can have: entr ∪ mnem ∪ hash, ascending. | `decode.rs::ALL_CARD_LENGTHS` |
| `CorrectionDetail` | `pub struct CorrectionDetail { pub position: usize, pub was: char, pub now: char }` | Per-correction report emitted by `decode_with_correction`. | `decode.rs::CorrectionDetail` |
| `decode_with_correction` | `fn decode_with_correction(s: &str) -> Result<(Tag, Payload, Vec<CorrectionDetail>)>` | BCH-error-correcting decode for a single ms1 string. | `decode.rs::decode_with_correction` |
| `correct_checksum` | `fn correct_checksum(s: &str) -> Result<(String, Vec<CorrectionDetail>)>` | BCH-correct an ms1 string's checksum **without decoding its payload**. | `decode.rs::correct_checksum` |
| `correct_codeword` | `fn correct_codeword(s: &str) -> Result<(String, Vec<CorrectionDetail>)>` | `correct_checksum` without the length rule: the corrected codeword of any length, for a person repairing by hand. | `decode.rs::correct_codeword` |

```rust
use ms_codec::{decode, Payload, Tag};
let (tag, payload) = decode("ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f")?;
assert_eq!(tag, Tag::ENTR);
if let Payload::Entr(bytes) = &payload {
    assert_eq!(bytes.len(), 16);  // 12-word BIP-39 entropy
}
```

### V.3.3.3 `encode`\index{ms\_codec::encode}

Top-level encoder (`crates/ms-codec/src/encode.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `encode`\index{encode (ms-codec)} | `fn encode(tag: Tag, payload: &Payload) -> Result<String>` | encode a `(Tag, Payload)` as a single ms1 string: rejects reserved tags, then a tag that does not name the payload kind, then validates the payload, then delegates to `envelope::package` | `encode.rs::encode` |

```rust
use ms_codec::{encode, Payload, Tag};
let entropy = vec![0xAAu8; 16];
let s = encode(Tag::ENTR, &Payload::Entr(entropy))?;
assert_eq!(s.len(), 50);   // 12-word entr ⇒ 50-char ms1 string
```

### V.3.3.4 `error`\index{ms\_codec::error}

Error taxonomy (22 variants; full table in §V.3.4). Two public types and three trait impls:

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `Error`\index{Error (ms-codec)} | `pub enum Error { ... }` (`#[non_exhaustive]`; `Debug` is written by hand and wraps the `Display` text) | 22 variants | `error.rs::Error` |
| `Result<T>`\index{Result (ms-codec)} | `pub type Result<T> = std::result::Result<T, Error>` | crate alias | `error.rs::Result` |
| `impl fmt::Display for Error` | — | one-line message per variant | `error.rs::Error::fmt` |
| `impl std::error::Error for Error` | — | `source()` always returns `None` (see §V.3.7) | `error.rs::Error::source` |
| `impl From<codex32::Error> for Error` | `fn from(e: codex32::Error) -> Self` | produces `Error::Codex32(e)`; lets `?` lift upstream errors at every codex32 call site | `error.rs::Error::from` |

### V.3.3.5 `inspect`\index{ms\_codec::inspect}

Structural inspection — strictly less strict than `decode` (`crates/ms-codec/src/inspect.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `InspectReport`\index{InspectReport} | `pub struct InspectReport { pub hrp: String, pub threshold: u8, pub tag: Tag, pub share_index: char, pub prefix_byte: u8, pub payload_bytes: Zeroizing<Vec<u8>>, pub checksum_valid: bool, pub kind: InspectKind, pub language: Option<u8> }` (`#[derive(Clone)]`, `Debug` written by hand with the bytes redacted, `#[non_exhaustive]`) | structural dump of a parsed ms1 string | `inspect.rs::InspectReport` |
| `inspect`\index{inspect} | `fn inspect(s: &str) -> Result<InspectReport>` | inspect an ms1 string. Returns a report even for strings that would fail decoder validity rules (wrong threshold, reserved tag, unknown content byte); caller examines fields to diagnose. Still requires a valid BIP-93 parse | `inspect.rs::inspect` |
| `InspectKind` | `pub enum InspectKind { Entr, Mnem, Preimage, Unknown }` | Payload kind as decoded by `inspect()`. | `inspect.rs::InspectKind` |
| `InspectKind::as_str` | `fn as_str(self) -> &'static str` | Kebab-case name for text/JSON output. | `inspect.rs::InspectKind::as_str` |

`InspectReport` fields, all public (`inspect.rs::InspectReport`):

- `hrp: String` — expected `"ms"`.
- `threshold: u8` — `0` for a single string; stored as digit value (after `- b'0'`), not ASCII.
- `tag: Tag` — the parsed type tag (id field).
- `share_index: char` — `'s'` for a single string.
- `prefix_byte: u8` — the content byte: `0x00` entr, `0x02` mnem, `0x03` preimage.
- `payload_bytes: Zeroizing<Vec<u8>>` — payload bytes after the content byte.
- `checksum_valid: bool` — BCH verification result. `true` if the upstream codex32 parser accepted.
- `kind: InspectKind` — the kind the content byte names (`Unknown` for any other byte).
- `language: Option<u8>` — the wordlist language byte of a `Mnem` payload.

```rust
use ms_codec::inspect;
let rep = inspect(suspect_str)?;
if rep.threshold != 0 {
    eprintln!("threshold = {} (expected 0)", rep.threshold);
}
if rep.prefix_byte != 0x00 {
    eprintln!("content byte = 0x{:02x} (kind {})", rep.prefix_byte, rep.kind.as_str());
}
```

### V.3.3.6 `payload`\index{ms\_codec::payload}

`Payload` + `PayloadKind` types (`crates/ms-codec/src/payload.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `PayloadKind`\index{PayloadKind} | `pub enum PayloadKind { Entr, Mnem, Preimage }` (`#[derive(Debug, Clone, Copy, PartialEq, Eq)]`, `#[non_exhaustive]`) | payload kind | `payload.rs::PayloadKind` |
| `Payload`\index{Payload (ms-codec)} | `pub enum Payload { Preimage(Zeroizing<[u8; 32]>), Entr(Vec<u8>), Mnem { language: u8, entropy: Vec<u8> } }` (`#[derive(Clone, PartialEq, Eq, ZeroizeOnDrop)]`, `Debug` written by hand with the bytes redacted, `#[non_exhaustive]`) | payload of a card | `payload.rs::Payload` |
| `Payload::validate`\index{Payload::validate} | `fn validate(&self) -> Result<()>` | validate intrinsic structure (entropy byte length; language byte of `Mnem`). The encoder calls it before emitting, the decoder after extracting the payload bytes | `payload.rs::Payload::validate` |
| `Payload::kind`\index{Payload::kind} | `fn kind(&self) -> PayloadKind` | the `PayloadKind` discriminant | `payload.rs::Payload::kind` |
| `Payload::as_bytes`\index{Payload::as\_bytes} | `fn as_bytes(&self) -> &[u8]` | borrow the inner byte slice (the entropy, or the preimage) | `payload.rs::Payload::as_bytes` |
| `Payload::into_entropy` | `fn into_entropy(self) -> Option<(Zeroizing<Vec<u8>>, Option<u8>)>` | Transfer ownership of seed entropy, keeping the allocation and its wipe-on-drop guarantee. | `payload.rs::Payload::into_entropy` |
| `Payload::into_preimage` | `fn into_preimage(self) -> Option<Zeroizing<[u8; 32]>>` | Transfer a hashlock preimage into a wiping owner; `None` for a seed payload. | `payload.rs::Payload::into_preimage` |
| `PayloadKind::single_tag` | `fn single_tag(self) -> Tag` | The tag a SINGLE of this kind carries: `entr` for the two seed kinds, `hash` for a preimage. | `payload.rs::PayloadKind::single_tag` |

The `Entr(Vec<u8>)` variant doc-comment includes a caller-responsibility caveat (`payload.rs::Payload`): ms-codec validates byte length only; it does **not** check the statistical quality of the bytes. Callers feeding entropy from non-OS-CSPRNG sources are responsible for randomness assurance.

### V.3.3.7 `tag`\index{ms\_codec::tag}

`Tag` type — 4-byte type discriminator (`crates/ms-codec/src/tag.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `Tag`\index{Tag (ms-codec)} | `pub struct Tag([u8; 4])` (`#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]`) | 4-byte type tag. Field is private to enforce validated construction via `try_new` (alphabet-checked) or `from_raw_bytes` (tooling-only, unvalidated). Tuple field is **not** public | `tag.rs::Tag` |
| `Tag::ENTR`\index{Tag::ENTR} | `pub const ENTR: Tag = Tag(TAG_ENTR)` | the tag of `Entr` and `Mnem` cards | `tag.rs::Tag::ENTR` |
| `Tag::HASH` | `pub const HASH: Tag` | The v0.8 emit-tag for a hashlock preimage single (id `hash`). | `tag.rs::Tag::HASH` |
| `Tag::from_raw_bytes`\index{Tag::from\_raw\_bytes} | `fn from_raw_bytes(b: [u8; 4]) -> Self` | construct from raw 4 bytes **without** alphabet validation. Reserved for tooling (e.g. `inspect()`) that needs to surface whatever bytes appeared on the wire, alphabet violators included. Encoder + decoder paths MUST use `try_new` | `tag.rs::Tag::from_raw_bytes` |
| `Tag::try_new`\index{Tag::try\_new} | `fn try_new(s: &str) -> Result<Self>` | construct from a 4-character string slice. Returns `Error::TagInvalidAlphabet` if any character is outside the codex32 alphabet (`b"qpzry9x8gf2tvdw0s3jn54khce6mua7l"`, BIP-173 lowercase bech32 charset) | `tag.rs::Tag::try_new` |
| `Tag::as_bytes`\index{Tag::as\_bytes} | `fn as_bytes(&self) -> &[u8; 4]` | borrow the underlying 4 bytes | `tag.rs::Tag::as_bytes` |
| `Tag::as_str`\index{Tag::as\_str} | `fn as_str(&self) -> &str` | view the tag as a string slice. Always succeeds for `try_new`-constructed tags (codex32 alphabet is ASCII); for `from_raw_bytes`-constructed tags containing non-UTF-8 bytes, returns the literal sentinel `"\<non-utf8\>"` | `tag.rs::Tag::as_str` |

No `From`, `Display`, `AsRef`, or non-derived `Hash` impls. No `Default`, `PartialOrd`, or `Ord`.

```rust
use ms_codec::Tag;
let t = Tag::try_new("entr")?;
assert_eq!(t, Tag::ENTR);
assert_eq!(t.as_str(), "entr");
let bad = Tag::try_new("ENTR");  // upper-case violates codex32 alphabet
assert!(bad.is_err());
```

### V.3.3.8 `bch`\index{ms\_codec::bch}

BCH primitives of the regular code (`bch.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `GEN_REGULAR` | `pub const GEN_REGULAR: [u128; 5]` | BCH(93,80,8) generator polynomial coefficients (5 × 65-bit). | `bch.rs::GEN_REGULAR` |
| `MS_REGULAR_CONST` | `pub const MS_REGULAR_CONST: u128 = 0x10ce0795c2fd1e62a` | MS-domain target residue: codex32's "SECRETSHARE32" Fe-vec packed big-endian in 5-bit chunks — the value `polymod_run` (started from the codex32 initial residue `POLYMOD_INIT`) produces for ANY valid ms1 input, independent of entropy length. | `bch.rs::MS_REGULAR_CONST` |
| `polymod_run` | `fn polymod_run(values: &[u8]) -> u128` | Run the BCH polymod over `values` starting from the BIP-93 initial residue. | `bch.rs::polymod_run` |
| `hrp_expand` | `fn hrp_expand(hrp: &str) -> Vec<u8>` | BIP 173-style HRP expansion: `[c >> 5 for c in hrp] ++ [0] ++ [c & 31 for c in hrp]`. | `bch.rs::hrp_expand` |
| `bch_create_checksum_regular` | `fn bch_create_checksum_regular(hrp: &str, data: &[u8]) -> [u8; 13]` | 13-symbol regular-code BCH checksum over `hrp_expand(hrp) \|\| data \|\| [0; 13]`. | `bch.rs::bch_create_checksum_regular` |
| `bch_verify_regular` | `fn bch_verify_regular(hrp: &str, data_with_checksum: &[u8]) -> bool` | Verify a regular-code BCH checksum over the data-part-with-checksum. | `bch.rs::bch_verify_regular` |

### V.3.3.9 `bch_decode`\index{ms\_codec::bch\_decode}

BCH error location (`bch_decode.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `decode_regular_errors` | `fn decode_regular_errors(residue_xor_const: u128, data_with_checksum_len: usize) -> Option<(Vec<usize>, Vec<u8>)>` | Decode a regular-code BCH error pattern. | `src/bch_decode.rs::decode_regular_errors` |

### V.3.3.10 `codex32`\index{ms\_codec::codex32}

BIP-93 codex32, vendored from `rust-codex32` 0.1.0 (`codex32/mod.rs`). It also re-exports `ChecksumEngine` (`checksum::Engine`) and `Fe` (`field::Fe`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `Error` | `pub enum Error { Field(Error), IdNotLength4(usize), IncompleteGroup(usize), InvalidLength(usize), InvalidChar(char), InvalidCase(Case, char), InvalidChecksum { checksum: &'static str, string: String }, InvalidThreshold(char), InvalidThresholdN(usize), InvalidShareIndex(Fe), MismatchedLength(usize, usize), MismatchedHrp(String, String), MismatchedThreshold(usize, usize), MismatchedId(String, String), RepeatedIndex(Fe), ThresholdNotPassed { threshold: usize, n_shares: usize } }` | — | `codex32/mod.rs::Error` |
| `Case` | `pub enum Case { Lower, Upper }` | Lowercase or uppercase (as applied to the bech32 alphabet) | `codex32/mod.rs::Case` |
| `Codex32String` | `pub struct Codex32String(_);` | A codex32 string, containing a valid checksum | `codex32/mod.rs::Codex32String` |
| `Codex32String::from_unchecksummed_string` | `fn from_unchecksummed_string(s: String) -> Result<Self, Error>` | Construct a codex32 string from a not-yet-checksummed string | `codex32/mod.rs::Codex32String::from_unchecksummed_string` |
| `Codex32String::from_string` | `fn from_string(s: String) -> Result<Self, Error>` | Construct a codex32 string from an already-checksummed string | `codex32/mod.rs::Codex32String::from_string` |
| `Codex32String::parts` | `fn parts(&self) -> Parts<'_>` | Break the string up into its constituent parts | `codex32/mod.rs::Codex32String::parts` |
| `Codex32String::interpolate_at` | `fn interpolate_at(shares: &[Codex32String], target: Fe) -> Result<Codex32String, Error>` | Interpolate a set of shares to derive a share at a specific index. | `codex32/mod.rs::Codex32String::interpolate_at` |
| `Codex32String::from_seed` | `fn from_seed(hrp: &str, threshold: usize, id: &str, share_idx: Fe, data: &[u8]) -> Result<Codex32String, Error>` | Creates a S share from bare seed data | `codex32/mod.rs::Codex32String::from_seed` |
| `Parts` | `pub struct Parts { /* private */ }` | A codex32 string, split into its constituent partrs | `codex32/mod.rs::Parts` |
| `Parts::data` | `fn data(&self) -> Vec<u8>` | Extract the binary data from a checksummed string | `codex32/mod.rs::Parts::data` |

### V.3.3.11 `hashlock`\index{ms\_codec::hashlock}

Hashlock preimage derivation and its digests (`hashlock.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `HASHLOCK_SALT` | `pub const HASHLOCK_SALT: &[u8] = b"ms-hashlock-v1"` | The fixed salt (ASCII, copyable by hand, domain-separated from BIP-39's `"mnemonic"` and from `me`'s 16-byte random seal salt). | `hashlock.rs::HASHLOCK_SALT` |
| `HASHLOCK_ITERATIONS` | `pub const HASHLOCK_ITERATIONS: u32 = 100_000` | PBKDF2 iteration count -- the operator's cap, chosen so a signer at a tenth of the SH2's measured rate still derives in reasonable time. | `hashlock.rs::HASHLOCK_ITERATIONS` |
| `HASHLOCK_DKLEN` | `pub const HASHLOCK_DKLEN: usize = 32` | Derived-key length: a miniscript `sha256(H)` preimage is exactly 32 bytes. | `hashlock.rs::HASHLOCK_DKLEN` |
| `preimage_hardened` | `fn preimage_hardened(phrase: &[u8]) -> Zeroizing<[u8; 32]>` | X = PBKDF2-HMAC-SHA256(phrase, HASHLOCK_SALT, HASHLOCK_ITERATIONS, 32). | `hashlock.rs::preimage_hardened` |
| `preimage_sha256` | `fn preimage_sha256(phrase: &[u8]) -> Zeroizing<[u8; 32]>` | X = SHA-256(phrase). | `hashlock.rs::preimage_sha256` |
| `preimage_random` | `fn preimage_random() -> Result<Zeroizing<[u8; 32]>>` | X from the OS CSPRNG, failing closed: an error, never a zeroed buffer. | `hashlock.rs::preimage_random` |
| `HashKind` | `pub enum HashKind { Sha256, Hash256, Ripemd160, Hash160 }` | Which hash the SCRIPT commits to. | `hashlock.rs::HashKind` |
| `HashKind::ALL` | `pub const ALL: [HashKind; 4]` | Every kind, in spec §5 order. | `hashlock.rs::HashKind::ALL` |
| `HashKind::digest_len` | `fn digest_len(self) -> usize` | The digest width in BYTES: 32 for `sha256`/`hash256`, 20 for the `ripemd160`/`hash160` pair. | `hashlock.rs::HashKind::digest_len` |
| `HashKind::digest` | `fn digest(self, preimage: &[u8; 32]) -> DigestBytes` | THE ONE NAMED DISPATCH in this crate. | `hashlock.rs::HashKind::digest` |
| `HashKind::token` | `fn token(self) -> &'static str` | The lowercase miniscript fragment name. | `hashlock.rs::HashKind::token` |
| `HashKind::opcode` | `fn opcode(self) -> &'static str` | The Script opcode the spending script actually contains. | `hashlock.rs::HashKind::opcode` |
| `DigestBytes` | `pub enum DigestBytes { B32([u8; 32]), B20([u8; 20]) }` | A digest and its width. | `hashlock.rs::DigestBytes` |
| `DigestBytes::as_slice` | `fn as_slice(&self) -> &[u8]` | The digest bytes, at their kind's width. | `hashlock.rs::DigestBytes::as_slice` |
| `digest_sha256` | `fn digest_sha256(preimage: &[u8; 32]) -> [u8; 32]` | H = SHA-256(X): what a sha256 policy carries and the plate shows. | `hashlock.rs::digest_sha256` |
| `digest_hash256` | `fn digest_hash256(preimage: &[u8; 32]) -> [u8; 32]` | H = SHA-256(SHA-256(X)) -- `sha256d`. | `hashlock.rs::digest_hash256` |
| `digest_ripemd160` | `fn digest_ripemd160(preimage: &[u8; 32]) -> [u8; 20]` | H = RIPEMD-160(X) -- the BARE primitive, not hash160. | `hashlock.rs::digest_ripemd160` |
| `digest_hash160` | `fn digest_hash160(preimage: &[u8; 32]) -> [u8; 20]` | H = RIPEMD-160(SHA-256(X)) -- `hash160`. | `hashlock.rs::digest_hash160` |
| `HASHLOCK_PHRASE_MAX_CHARS` | `pub const HASHLOCK_PHRASE_MAX_CHARS: usize = 100` | The phrase cap. | `hashlock.rs::HASHLOCK_PHRASE_MAX_CHARS` |
| `PhraseRefusal` | `pub enum PhraseRefusal { Empty, NotPrintableAscii { byte: u8, at: usize }, Ms1Shaped, TooLong { chars: usize } }` | Why a phrase was refused. | `hashlock.rs::PhraseRefusal` |
| `looks_like_ms1` | `fn looks_like_ms1(raw: &str) -> bool` | `looks_like_ms1` over the NORMALISED token: trimmed, ASCII-lowercased, display separators (whitespace, `-`, `,`) stripped, then at least 48 characters, an `ms1` prefix and only bech32 characters. | `hashlock.rs::looks_like_ms1` |
| `validate_phrase` | `fn validate_phrase(bytes: &[u8]) -> Result<(), PhraseRefusal>` | The rule. | `hashlock.rs::validate_phrase` |
| `looks_like_digest` | `fn looks_like_digest(phrase: &[u8]) -> Option<usize>` | Does this phrase LOOK LIKE a digest in hex? | `hashlock.rs::looks_like_digest` |
| `qr_text` | `fn qr_text(hardened: bool, kind: HashKind, phrase: &str) -> Zeroizing<String>` | The QR text a hashlock PHRASE plate carries (SPEC_hashlock_H6 §8.6), byte for byte: three labelled lines, LF-separated, NO trailing newline, the phrase LAST. | `hashlock.rs::qr_text` |

### V.3.3.12 `shares`\index{ms\_codec::shares}

K-of-N shares (`shares.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `Threshold` | `pub struct Threshold(_);` | A codex32 share threshold. | `shares.rs::Threshold` |
| `Threshold::ZERO` | `pub const ZERO: Threshold` | The unshared single-string sentinel (threshold `0`). | `shares.rs::Threshold::ZERO` |
| `Threshold::new` | `fn new(k: u8) -> Result<Threshold>` | Construct a K-of-N share threshold. | `shares.rs::Threshold::new` |
| `Threshold::get` | `fn get(self) -> u8` | The threshold value (`0` for `ZERO`, `2..=9` for a share threshold). | `shares.rs::Threshold::get` |
| `encode_shares` | `fn encode_shares(tag: Tag, threshold: Threshold, n: usize, secret: &Payload) -> Result<Vec<String>>` | Split a secret (`entr` or `mnem`) into `n` codex32 K-of-N shares. | `shares.rs::encode_shares` |
| `combine_shares` | `fn combine_shares(shares: &[String]) -> Result<(Tag, Payload)>` | Recombine `k` (or more) distributed shares of a K-of-N share-set into the original secret `(Tag, Payload)`. | `shares.rs::combine_shares` |

## V.3.4 Error taxonomy

`pub enum Error` from `crates/ms-codec/src/error.rs` — 22 variants, `#[non_exhaustive]`. Order matches the source.

| Variant | Display | Emitted by | Source |
|---|---|---|---|
| `Codex32(codex32::Error)`\index{Error::Codex32} | `codex32 parse error: …` (an error that carries the input is named without it: `invalid {checksum} checksum (input withheld)`, `mismatched HRP across shares`, `mismatched ID across shares)` | `decode.rs::refuse_mixed_case`; `decode.rs::parse_ms1_symbols`; `shares.rs::combine_shares`; `error.rs::From` | `error.rs::Error::Codex32` |
| `MnemUnknownLanguage(u8)`\index{Error::MnemUnknownLanguage} | `unknown mnem wordlist-language code: {0}` | `payload.rs::Payload::validate` | `error.rs::Error::MnemUnknownLanguage` |
| `WrongHrp { got: String }`\index{Error::WrongHrp} | `wrong HRP: got {got:?}, expected "ms"` | `decode.rs::parse_ms1_symbols`; `envelope.rs::extract_wire_fields`; `envelope.rs::discriminate`; `shares.rs::combine_shares` | `error.rs::Error::WrongHrp` |
| `ThresholdNotZero { got: u8 }`\index{Error::ThresholdNotZero} | `threshold not 0 (got '{got}'); v0.1 is single-string only` | `envelope.rs::discriminate` | `error.rs::Error::ThresholdNotZero` |
| `ShareIndexNotSecret { got: char }`\index{Error::ShareIndexNotSecret} | `share-index not 's' (got '{got}'); BIP-93 requires 's' for threshold=0` | `envelope.rs::discriminate` | `error.rs::Error::ShareIndexNotSecret` |
| `TagInvalidAlphabet { got: [u8; 4] }`\index{Error::TagInvalidAlphabet} | `tag bytes not in codex32 alphabet: {got:?}` | `tag.rs::Tag::try_new`; `envelope.rs::discriminate` | `error.rs::Error::TagInvalidAlphabet` |
| `UnknownTag { got: [u8; 4] }`\index{Error::UnknownTag} | `unknown tag {got:?}; not a member of RESERVED_TAG_TABLE` | `decode.rs::decode`; `envelope.rs::discriminate` | `error.rs::Error::UnknownTag` |
| `ReservedTagNotEmittedInV01 { got: [u8; 4] }`\index{Error::ReservedTagNotEmittedInV01} | `tag {got:?} reserved-not-emitted in v0.1; deferred to v0.2+` | `encode.rs::encode`; `envelope.rs::discriminate` | `error.rs::Error::ReservedTagNotEmittedInV01` |
| `PreimageLengthMismatch { got: usize }`\index{Error::PreimageLengthMismatch} | `preimage payload is {got} bytes after the prefix; a hashlock preimage is exactly 32 bytes (64 hex characters)` | `envelope.rs::dispatch_payload` | `error.rs::Error::PreimageLengthMismatch` |
| `TagKindMismatch { tag: [u8; 4], prefix: u8 }`\index{Error::TagKindMismatch} | `tag {tag:?} does not name the kind the prefix byte 0x{prefix:02x} carries; refusing rather than reading one kind as another` | `decode.rs::decode`; `encode.rs::encode`; `envelope.rs::discriminate` | `error.rs::Error::TagKindMismatch` |
| `RandomnessUnavailable`\index{Error::RandomnessUnavailable} | `the OS random source is unavailable. No result was produced` | `hashlock.rs::preimage_random`; `shares.rs::encode_shares` | `error.rs::Error::RandomnessUnavailable` |
| `UnknownVersion { got: u8 }`\index{Error::UnknownVersion} | `ms1 version {got} is not one this release reads (it reads 0)` | `envelope.rs::check_header` | `error.rs::Error::UnknownVersion` |
| `UnknownKind { got: u8 }`\index{Error::UnknownKind} | `ms1 kind {got} is not one this release reads (it reads 0, 2, 3)` | `envelope.rs::check_header`; `envelope.rs::dispatch_payload` | `error.rs::Error::UnknownKind` |
| `UnexpectedStringLength { got: usize, allowed: &'static [usize] }`\index{Error::UnexpectedStringLength} | `string length {got} outside allowed lengths {allowed:?}` | `decode.rs::decode`; `envelope.rs::extract_wire_fields` | `error.rs::Error::UnexpectedStringLength` |
| `PayloadLengthMismatch { tag: [u8; 4], expected: &'static [usize], got: usize }`\index{Error::PayloadLengthMismatch} | `tag {tag:?} payload length {got} not in expected set {expected:?}` | `payload.rs::Payload::validate` | `error.rs::Error::PayloadLengthMismatch` |
| `TooManyErrors { bound: u8 }`\index{Error::TooManyErrors} | `uncorrectable: repair fixes up to 4 changed characters, or up to 8 characters marked '?' at known positions, not both` | `decode.rs::uncorrectable` | `error.rs::Error::TooManyErrors` |
| `NoCardLength { got: usize, allowed: &'static [usize] }`\index{Error::NoCardLength} | `{got} characters is not a length this card can have (…): a character is extra or missing (look for a correction mark)` | `decode.rs::uncorrectable`; `decode.rs::correct_checksum` | `error.rs::Error::NoCardLength` |
| `InvalidShareCount { k: u8, n: usize }`\index{Error::InvalidShareCount} | `invalid share count n={n} for threshold k={k}; require k <= n <= 31` | `shares.rs::encode_shares_with` | `error.rs::Error::InvalidShareCount` |
| `InvalidThreshold(u8)`\index{Error::InvalidThreshold} | `invalid threshold {0}; K-of-N shares require k in 2..=9` | `shares.rs::Threshold::new` | `error.rs::Error::InvalidThreshold` |
| `IsShareNotSingleString { threshold: char, index: char }`\index{Error::IsShareNotSingleString} | `the secret share (index 's') cannot be supplied to combine; supply only distributed shares (the secret is the recovery target)` | `envelope.rs::discriminate` | `error.rs::Error::IsShareNotSingleString` |
| `SecretShareSuppliedToCombine`\index{Error::SecretShareSuppliedToCombine} | `the secret share (index 's') cannot be supplied to combine; supply only distributed shares (the secret is the recovery target)` | `shares.rs::combine_shares` | `error.rs::Error::SecretShareSuppliedToCombine` |
| `InconsistentShareSet`\index{Error::InconsistentShareSet} | `one or more shares are not from the same split; the supplied shares do not all lie on a single Shamir polynomial` | `shares.rs::combine_shares` | `error.rs::Error::InconsistentShareSet` |

(Variant count = 22.) The `From<codex32::Error> for Error` impl at `error.rs::From<codex32::Error>` is the **only** path by which `codex32::Error` reaches this type: `Error::Codex32` carries it as a payload-by-value. See §V.3.7.

## V.3.5 Integration patterns

### V.3.5.1 Encoder pipeline

`(Tag, Payload)` → wire-invariant + payload-length validation → BIP-93 codex32 string.

- Build a `Payload` and pair it with the tag of its kind (`PayloadKind::single_tag`): `Tag::ENTR` for `Entr` and `Mnem`, `Tag::HASH` for `Preimage`.
- Call `encode(tag, &payload)`. Internally:
  1. Reject a reserved tag (`ReservedTagNotEmittedInV01`).
  2. Reject a tag that does not name the payload's kind (`TagKindMismatch`).
  3. Run `payload.validate()` (`PayloadLengthMismatch`, `MnemUnknownLanguage`).
  4. Delegate to `envelope::package` (crate-private), which puts the content byte in front of the payload and feeds the result to `codex32::Codex32String::from_seed` with HRP `"ms"`, threshold `'0'`, share-index `'s'`, and the 4-byte tag as the id field.
- No chunking layer exists — the longest emittable string is 77 characters (a `Mnem` card of 32 bytes), well inside BIP-93's short-code length bracket.

Worked invocation:

```rust
use ms_codec::{encode, Payload, Tag};
let entropy = vec![0xAAu8; 32];    // 24-word BIP-39 entropy
let s = encode(Tag::ENTR, &Payload::Entr(entropy))?;
assert_eq!(s.len(), 75);           // 24-word entr ⇒ 75-char ms1 string
println!("{}", s);
```

### V.3.5.2 Decoder pipeline

ms1 card string → BIP-93 parse + checksum → length → wire-invariant, tag and content-byte check → payload validation → `(Tag, Payload)`.

- `decode(s)` is the strict entry point (`decode_with_correction` corrects the string first). It:
  1. Parses the string and checks the BCH checksum with `codex32::Codex32String::from_string` (`Error::Codex32`), and checks the total length (`UnexpectedStringLength`).
  2. Calls `envelope::discriminate` to enforce HRP, threshold, share-index, tag, and the content byte's version and kind.
  3. Checks that the length is one of the card's kind, and that the tag names that kind (`TagKindMismatch`).
  4. Validates the payload (`PayloadLengthMismatch`, `MnemUnknownLanguage`).
- For diagnostic-only use, prefer `inspect(s)` — it returns an `InspectReport` even when `decode` would reject (it still requires a valid BIP-93 parse, but skips wire-invariant + tag + length checks).

Worked invocation:

```rust
use ms_codec::{decode, inspect, Payload, Tag};

// Strict decode:
let (tag, payload) = decode(card_str)?;
assert_eq!(tag, Tag::ENTR);
let bytes: &[u8] = match &payload { Payload::Entr(b) => b, _ => unreachable!() };

// Loose inspect (no wire-invariant or length enforcement):
let rep = inspect(suspect_str)?;
println!("tag = {}, threshold = {}, prefix = 0x{:02x}, checksum_valid = {}",
         rep.tag.as_str(), rep.threshold, rep.prefix_byte, rep.checksum_valid);
```

### V.3.5.3 No chunked reassembly

A card is one string. There is no chunk layer analogous to `mk-codec::chunk` or `md-codec::chunk`: every payload fits in BIP-93's short-code length bracket.

A secret can instead be split into K-of-N shares with codex32's own threshold and share-index fields: `encode_shares` writes `n` strings, any `k` of which `combine_shares` turns back into `(Tag, Payload)`. `decode` refuses a single share.

### V.3.5.4 The envelope module

External callers do not see the `envelope` module: it is `mod envelope;` (no `pub`) at `src/lib.rs::envelope`. It reads the wire positions of a parsed string, checks them, and packages a payload; `decode`, `encode`, `inspect`, and `shares` go through it. Cross-references: §II.3 (the prefix-byte and grouping invariants).

## V.3.6 Versioning and MSRV

- Crate version: **0.12.1** (tag `ms-codec-v0.12.1`).
- Rust edition: **2021** (inherited from workspace `Cargo.toml`). **Distinct from `md-codec` and `mk-codec`**, which both use edition 2024.
- MSRV: **1.85** (`rust-version` inherited from workspace).
- License: **MIT OR Unlicense**.
- `rust-codex32`: no longer a dependency. Its version 0.1.0 is a module of this crate (`src/codex32/`), so no update of the upstream crate can change the wire layer. The changes made to it stand at the head of `src/codex32/mod.rs`.
- Public semver promise: **none**. Pre-1.0 reference implementation; any 0.X bump may break. This release reads content version 0 and kinds 0 (entr), 2 (mnem), and 3 (preimage), and refuses the others.

## V.3.7 Notes for advanced users

- **Narrow codex32 exposure.** `codex32::Error` is the one codex32 type in the rest of the public surface, as the payload of `Error::Codex32` plus the `From<codex32::Error> for Error` impl at `error.rs::From<codex32::Error>`. There is no `pub use codex32::*` re-export at the crate root. The code is in `src/codex32/` (`ms_codec::codex32`), not in the upstream crate.
- **Shares.** K-of-N shares are `ms_codec::encode_shares` and `ms_codec::combine_shares` (`shares.rs`); `Threshold::new` takes 2 to 9.
- **`#[non_exhaustive]`.** `Error`, `Payload`, `PayloadKind`, and `InspectReport` are marked `#[non_exhaustive]`. External callers must include `_ => ...` arms when matching them, and cannot brace-initialize `InspectReport` from outside the crate. `Payload` wipes its bytes on drop, so a value cannot be moved out of it by pattern; use `into_entropy` or `into_preimage`.
- **`Error::source()` always returns `None`.** The `std::error::Error` impl at `error.rs::Error::source` explicitly stops the error chain: `codex32::Error` does not itself implement `std::error::Error` in `rust-codex32 v0.1.0`, so ms-codec cannot forward into it. Callers chaining errors should not expect a meaningful source from any ms-codec `Error`; the `Error::Codex32` payload carries the underlying `codex32::Error` directly via `Debug` (in the `Display` impl: `"codex32 parse error: {:?}"`), not via the `source()` trait method.
- **`Payload::Entr` does not check randomness quality.** The `validate()` method enforces byte length only (`payload.rs::Payload::validate`). Callers seeding `Entr` from non-OS-CSPRNG sources (dice, paper, stretched passphrases) are responsible for entropy quality. ms-codec's role is faithful wire-format round-tripping, not entropy assurance.
- **Crate-level lint posture is strict.** `#![cfg_attr(not(test), deny(missing_docs))]` (`src/lib.rs`) ensures every public item carries a doc-comment in non-test builds. Any undocumented public item would fail to compile in release builds — the API surface in this chapter is therefore exhaustively documented in-source.

## Cross-references

- §I.3 — codex32 and BCH (BIP-93 foundations directly adopted here, not forked).
- §II.3 — ms1 wire format (the prefix-byte / chunk-grouping invariants these APIs encode/decode).
- §IV.3 — future shares (the v0.1 → v0.2-shares migration locked across md1 / mk1 / ms1; ms1 ships first).
- §V.1 — md-codec (sibling: forked BCH on HRP-mixed residues; contrast with ms-codec's direct `rust-codex32` adoption).
- §V.2 — mk-codec (sibling: forked BCH; same contrast).
- Worked example: `cargo run --quiet --manifest-path docs/technical-manual/examples/Cargo.toml --example ms-codec-api-roundtrip` — source at `docs/technical-manual/examples/examples/ms-codec-api-roundtrip.rs`; transcript pair at `docs/technical-manual/transcripts/ms-codec-api-roundtrip.{cmd,out}`.

<!-- cspell-additions: (none — every new term is taken from the existing manual or harvest doc-comments; the harvest's review-cycle gate guarantees vocabulary alignment) -->
