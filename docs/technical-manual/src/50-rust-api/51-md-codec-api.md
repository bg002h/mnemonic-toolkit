# md-codec Rust API

This chapter is the reference for the `md-codec`\index{md-codec} crate's public surface at v0.56.0\index{md-codec v0.56.0} (tag `md-codec-v0.56.0`, commit `060203b` in `bg002h/descriptor-mnemonic`). It enumerates every public module, function, type, constant, and error variant. The wire format these APIs encode/decode is §II.1; the address-derivation tier they feed is §III.1; this chapter is the library API only. For the normative wire spec, see the in-tree BIP draft at `descriptor-mnemonic/bip/bip-mnemonic-descriptor.mediawiki`.

## V.1.1 Crate purpose

`md-codec`\index{md\_codec (crate)} is the reference encoder/decoder for md1 wire-format version 1. The crate produces bit-packed bytecode, wraps it as a codex32-style card string (HRP `md`, BCH-protected), and decodes the reverse — plus optional miniscript-tier address derivation behind the `derive` Cargo feature. The library is the sole HEAD source for the wire format: every BIP-draft section number cited in this chapter resolves to a doc-comment in `crates/md-codec/src/`. Pre-1.0 reference status; breaking changes are possible on any 0.X bump.

## V.1.2 Feature flags

(from `crates/md-codec/Cargo.toml`.)

| Flag | Default | Gates | Implied deps |
|---|---|---|---|
| `derive`\index{derive (Cargo feature)} | yes (`default = ["derive"]`) | `pub mod authoring`, `pub mod descriptor_route`, `pub mod tie`, `pub mod to_miniscript`; `Descriptor::derive_address` | `dep:miniscript` (workspace pin) |

Pure-codec consumers opt out with `default-features = false`:

```toml
md-codec = { git = "https://github.com/bg002h/descriptor-mnemonic", tag = "md-codec-v0.56.0", default-features = false }
```

Subtlety: `pub mod derive` is unconditional in `lib.rs`, but the module body wraps every item in `#[cfg(feature = "derive")]`. With the feature off, `md_codec::derive` exists as an empty-public-API module while `md_codec::authoring`, `md_codec::descriptor_route`, `md_codec::tie` and `md_codec::to_miniscript` do not exist at all. Document `Descriptor::derive_address` and `to_miniscript_descriptor` as feature-gated; everything else is unconditional.

## V.1.3 Public API by module

Thirty-three public modules (twenty-nine unconditional, four feature-gated). Re-exports at the crate root pull the most commonly-used items into `md_codec::`:

```rust
pub use canonicalize::canonicalize_placeholder_indices;
pub use chunk::{
    ChunkHeader, CorrectionDetail, correct_chunks, decode_with_correction, derive_chunk_set_id,
    reassemble, reassemble_with_opts, split, split_unadmitted,
};
pub use decode::{
    DecodeOpts, decode_md1_string, decode_md1_string_with_opts, decode_payload,
    decode_payload_with_opts,
};
pub use encode::{Descriptor, encode_md1_string, encode_payload, encode_payload_unadmitted};
pub use error::Error;
pub use header::Header;
pub use identity::{
    Md1EncodingId, WalletDescriptorTemplateId, WalletPolicyId, compute_md1_encoding_id,
    compute_wallet_descriptor_template_id, compute_wallet_policy_id, validate_presence_byte,
};
pub use origin_path::{OriginPath, PathComponent, PathDecl, PathDeclPaths};
pub use phrase::Phrase;
pub use render::{RenderError, descriptor_to_template};
pub use tag::Tag;
#[cfg(feature = "derive")]
pub use tie::compute_wallet_tie;
pub use tlv::{AccountKey, TlvSection};
#[cfg(feature = "derive")]
pub use to_miniscript::{
    has_hardened_use_site, to_miniscript_descriptor, to_miniscript_descriptor_multipath,
    to_miniscript_descriptor_multipath_with_network, to_miniscript_descriptor_with_network,
};
```

(`crates/md-codec/src/lib.rs`.) No foreign types are re-exported; consumers needing `bitcoin::Address` or `miniscript::Descriptor` add those crates separately.

### V.1.3.1 `bitstream`\index{md\_codec::bitstream}

MSB-first bit packer + reader (BIP draft §"Bit ordering"; `crates/md-codec/src/bitstream.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `BitWriter`\index{BitWriter} | `pub struct BitWriter` (impls `Default`) | MSB-first bit packer | `bitstream.rs::BitWriter` |
| `BitWriter::new` | `fn new() -> Self` | empty writer | `bitstream.rs::BitWriter::new` |
| `BitWriter::write_bits` | `fn write_bits(&mut self, value: u64, count: usize)` | append `count` bits from LSB-aligned `value` MSB-first | `bitstream.rs::BitWriter::write_bits` |
| `BitWriter::bit_len` | `fn bit_len(&self) -> usize` | total bits written | `bitstream.rs::BitWriter::bit_len` |
| `BitWriter::into_bytes` | `fn into_bytes(self) -> Vec<u8>` | consume; final byte zero-padded | `bitstream.rs::BitWriter::into_bytes` |
| `BitReader<'a>`\index{BitReader} | `pub struct BitReader<'a>` | MSB-first bit unpacker over borrowed bytes | `bitstream.rs::BitReader` |
| `BitReader::new` | `fn new(bytes: &'a [u8]) -> Self` | bit_limit = `bytes.len() * 8` | `bitstream.rs::BitReader::new` |
| `BitReader::with_bit_limit` | `fn with_bit_limit(bytes: &'a [u8], bit_limit: usize) -> Self` | explicit bit cap | `bitstream.rs::BitReader::with_bit_limit` |
| `BitReader::read_bits` | `fn read_bits(&mut self, count: usize) -> Result<u64, Error>` | LSB-aligned result | `bitstream.rs::BitReader::read_bits` |
| `BitReader::remaining_bits` | `fn remaining_bits(&self) -> usize` | bits left until limit | `bitstream.rs::BitReader::remaining_bits` |
| `BitReader::is_exhausted` | `fn is_exhausted(&self) -> bool` | `remaining_bits() == 0` | `bitstream.rs::BitReader::is_exhausted` |
| `BitReader::save_position` | `fn save_position(&self) -> usize` | snapshot for rollback | `bitstream.rs::BitReader::save_position` |
| `BitReader::restore_position` | `fn restore_position(&mut self, saved: usize)` | restore snapshot | `bitstream.rs::BitReader::restore_position` |
| `re_emit_bits`\index{re\_emit\_bits} | `fn re_emit_bits(dst: &mut BitWriter, src_bytes: &[u8], bit_len: usize) -> Result<(), Error>` | read `bit_len` MSB-first bits from `src_bytes`, append to `dst` (TLV re-encoder) | `bitstream.rs::re_emit_bits` |

### V.1.3.2 `canonical_origin`\index{md\_codec::canonical\_origin}

Maps wrapper shape → canonical BIP origin path (v0.13 wallet-policy layer; `canonical_origin.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `canonical_origin`\index{canonical\_origin} | `fn canonical_origin(tree: &Node) -> Option<OriginPath>` | canonical BIP path for the wrapper shape; `None` ⇒ explicit override required | `canonical_origin.rs::canonical_origin` |

Wrapper → path table (load-bearing):

| Wrapper | Canonical origin |
|---|---|
| `pkh(@N)` | `m/44'/0'/0'` |
| `wpkh(@N)` | `m/84'/0'/0'` |
| `sh(wpkh(@N))` | `m/49'/0'/0'` |
| `tr(@N)` keypath-only | `m/86'/0'/0'` |
| `wsh(multi\|sortedmulti)` | `m/48'/0'/0'/2'` |
| `sh(wsh(multi\|sortedmulti))` | `m/48'/0'/0'/1'` |
| anything else (`tr(@N, TapTree)`, `sh(sortedmulti)`, bare `wsh(@N)`, miniscript leaves, etc.) | `None` |

`None` triggers `validate_explicit_origin_required` (see §V.1.3.19).

### V.1.3.3 `canonicalize`\index{md\_codec::canonicalize}

BIP-388 placeholder-ordering canonicalisation + per-`@N` expansion (SPEC v0.13 §6.1, §5.3 / §6.3; `canonicalize.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `canonicalize_placeholder_indices` | `fn canonicalize_placeholder_indices(d: &mut Descriptor) -> Result<(), Error>` | permute placeholder indices in place so first-occurrence sequence is `[0..n-1]`. Idempotent. Atomic across tree / divergent path decl / per-`@N` TLV maps | `canonicalize.rs::canonicalize_placeholder_indices` |
| `expand_per_at_n`\index{expand\_per\_at\_n} | `fn expand_per_at_n(d: &Descriptor) -> Result<Vec<ExpandedKey>, Error>` | resolve each `@N` into a fully-populated `ExpandedKey` by overlaying per-`@N` TLV overrides on descriptor-level baselines. **Precondition:** caller has canonicalized indices (or `d` came from decoder) | `canonicalize.rs::expand_per_at_n` |
| `ExpandedKey`\index{ExpandedKey} | `pub struct ExpandedKey { pub idx: u8, pub origin_path: OriginPath, pub use_site_path: UseSitePath, pub fingerprint: Option<[u8; 4]>, pub xpub: Option<AccountKey> }` | resolved per-`@N` view | `canonicalize.rs::ExpandedKey` |

```rust
use md_codec::{canonicalize_placeholder_indices, decode_md1_string};
use md_codec::canonicalize::expand_per_at_n;
let mut d = decode_md1_string(card_str)?;
canonicalize_placeholder_indices(&mut d)?;
let keys = expand_per_at_n(&d)?;
for k in &keys {
    println!("@{} origin={:?} xpub={:?}", k.idx, k.origin_path, k.xpub.is_some());
}
```

### V.1.3.4 `chunk`\index{md\_codec::chunk}

Chunked-card framing (`chunk.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `ChunkHeader`\index{ChunkHeader} | `pub struct ChunkHeader { pub version: u8, pub chunk_set_id: u32, pub count: u8, pub index: u8 }` | 38-bit chunked wire header | `chunk.rs::ChunkHeader` |
| `ChunkHeader::write` | `fn write(&self, w: &mut BitWriter) -> Result<(), Error>` | emit 38 bits | `chunk.rs::ChunkHeader::write` |
| `ChunkHeader::read` | `fn read(r: &mut BitReader) -> Result<Self, Error>` | parse 38-bit chunk header | `chunk.rs::ChunkHeader::read` |
| `derive_chunk_set_id` | `fn derive_chunk_set_id(id: &Md1EncodingId) -> u32` | top 20 bits of the 16-byte id, MSB-first | `chunk.rs::derive_chunk_set_id` |
| `split` | `fn split(d: &Descriptor) -> Result<Vec<String>, Error>` | split a `Descriptor` into N codex32 md1 strings; one per chunk | `chunk.rs::split` |
| `reassemble` | `fn reassemble(strings: &[&str]) -> Result<Descriptor, Error>` | inverse of `split`; validates consistency, sorts by index, decodes joined payload | `chunk.rs::reassemble` |
| `SINGLE_STRING_PAYLOAD_BIT_LIMIT`\index{SINGLE\_STRING\_PAYLOAD\_BIT\_LIMIT} | `pub const SINGLE_STRING_PAYLOAD_BIT_LIMIT: usize = 64 * 5;` | payload bits per chunk (320); a payload of up to 400 bits is still one string | `chunk.rs::SINGLE_STRING_PAYLOAD_BIT_LIMIT` |
| `split_unadmitted` | `fn split_unadmitted(d: &Descriptor) -> Result<Vec<String>, Error>` | Split a `Descriptor` into md1 chunk strings applying NO mint-time admission policy -- for RE-EMITTING a card that already exists, never for minting a new one. | `chunk.rs::split_unadmitted` |
| `reassemble_with_opts` | `fn reassemble_with_opts(strings: &[&str], opts: DecodeOpts) -> Result<Descriptor, Error>` | Reassemble a `Descriptor` from N md1 codex32 strings, honoring `opts` (P0 partial-decode; see `crate::decode::DecodeOpts` for the contract). | `chunk.rs::reassemble_with_opts` |
| `CorrectionDetail` | `pub struct CorrectionDetail { pub chunk_index: usize, pub position: usize, pub was: char, pub now: char }` | Per-correction report emitted by `decode_with_correction`. | `chunk.rs::CorrectionDetail` |
| `correct_chunks` | `fn correct_chunks(strings: &[&str]) -> Result<(Vec<String>, Vec<CorrectionDetail>), Error>` | BCH error correction for a chunk-set of md1 strings, and NOTHING else: no header is read and no payload is decoded (F-449 stage 2 Task 2c). | `chunk.rs::correct_chunks` |
| `decode_with_correction` | `fn decode_with_correction(strings: &[&str]) -> Result<(Descriptor, Vec<CorrectionDetail>), Error>` | BCH-error-correcting decode for a chunk-set of md1 strings. | `chunk.rs::decode_with_correction` |

```rust
use md_codec::{split, reassemble, Descriptor};
let cards: Vec<String> = split(&d)?;
let card_refs: Vec<&str> = cards.iter().map(String::as_str).collect();
let round_tripped: Descriptor = reassemble(&card_refs)?;
```

### V.1.3.5 `codex32`\index{md\_codec::codex32}

v0.11-aligned BCH-protected envelope (SPEC §3.1 / D7; `codex32.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `wrap_payload`\index{wrap\_payload} | `fn wrap_payload(payload_bytes: &[u8], bit_count: usize) -> Result<String, Error>` | wrap a byte-padded payload bit stream into a complete codex32 md1 card (HRP `md` + payload + 13-symbol BCH checksum, symbol-aligned). Refuses more than 80 data symbols (`PayloadTooLongForSingleString`) | `codex32.rs::wrap_payload` |
| `unwrap_string`\index{unwrap\_string} | `fn unwrap_string(s: &str) -> Result<(Vec<u8>, usize), Error>` | returns `(byte-padded payload bytes, symbol_aligned_bit_count)`. Tolerates whitespace + `-` separators; refuses mixed case and more than 93 symbols | `codex32.rs::unwrap_string` |

```rust
use md_codec::codex32::{wrap_payload, unwrap_string};
let card = wrap_payload(&bytes, bit_count)?;
let (got_bytes, got_bits) = unwrap_string(&card)?;
```

### V.1.3.6 `decode`\index{md\_codec::decode}

Top-level decoder (SPEC §13.2; `decode.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `decode_payload`\index{decode\_payload} | `fn decode_payload(bytes: &[u8], total_bits: usize) -> Result<Descriptor, Error>` | decode `Descriptor` from canonical payload bit stream. Validates header, path-decl, use-site-path, tree (capped at `MAX_DECODE_DEPTH=128`), TLVs. Top-level wrapper allow-list `{Sh, Wsh, Wpkh, Pkh, Tr}` enforced (else `OperatorContextViolation { context: TopLevel }`). Refuses unknown TLVs and runs the `validate::*` checks of §V.1.5.2 | `decode.rs::decode_payload` |
| `decode_md1_string`\index{decode\_md1\_string} | `fn decode_md1_string(s: &str) -> Result<Descriptor, Error>` | `unwrap_string` + `decode_payload`; a lone chunk string goes through `reassemble` | `decode.rs::decode_md1_string` |
| `DecodeOpts` | `#[non_exhaustive] pub struct DecodeOpts { pub allow_unresolved_origin: bool, pub allow_unknown_fields: bool }` | Options controlling decode-time validation strictness (P0 pathless/ dead-card partial-decode). | `decode.rs::DecodeOpts` |
| `DecodeOpts::partial` | `fn partial() -> Self` | Partial-allowing decode options (`allow_unresolved_origin: true`), all other (future) options at their `Default`. | `decode.rs::DecodeOpts::partial` |
| `decode_payload_with_opts` | `fn decode_payload_with_opts(bytes: &[u8], total_bits: usize, opts: DecodeOpts) -> Result<Descriptor, Error>` | Decode a Descriptor from the canonical payload bit stream, honoring `opts` (P0 partial-decode; see `DecodeOpts` for the contract). | `decode.rs::decode_payload_with_opts` |
| `decode_md1_string_with_opts` | `fn decode_md1_string_with_opts(s: &str, opts: DecodeOpts) -> Result<Descriptor, Error>` | Decode a Descriptor from a complete codex32 md1 string, honoring `opts` (P0 partial-decode; see `DecodeOpts`). | `decode.rs::decode_md1_string_with_opts` |

```rust
use md_codec::decode_md1_string;
let d = decode_md1_string("md1pqpm6jzzqqvqlqvrt6fr6t3wd")?;
assert_eq!(d.n, 1);
```

### V.1.3.7 `derive`\index{md\_codec::derive} — feature `derive`

Address derivation (AST-driven converter; `derive.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `Descriptor::derive_address`\index{Descriptor::derive\_address} | `fn derive_address(&self, chain: u32, index: u32, network: bitcoin::Network) -> Result<bitcoin::Address<bitcoin::address::NetworkUnchecked>, Error>` | derive address at `(chain, index)`. `chain` selects the multipath alt (e.g. `0`=receive, `1`=change for `<0;1>/*`); `index` is the wildcard child number. Returns `NetworkUnchecked` — caller must `.assume_checked()` or `.require_network(network)` | `descriptor-mnemonic/crates/md-codec/src/derive.rs::Descriptor::derive_address` |

Pre-flight rejections (before invoking the converter): `HardenedPublicDerivation`, `ChainIndexOutOfRange`. The converter can then return `MissingPubkey`, `MissingExplicitOrigin`, `InvalidXpubBytes`, `AddressDerivationFailed`. See §III.1 for the three-tier derivation walk and §III.2 for shape coverage.

```rust
use bitcoin::Network;
use md_codec::decode_md1_string;
let d = decode_md1_string(card)?;
let addr_unchecked = d.derive_address(0, 0, Network::Bitcoin)?;
let addr = addr_unchecked.assume_checked();
```

### V.1.3.8 `encode`\index{md\_codec::encode}

Top-level encoder + `Descriptor` struct (SPEC §13.3; `encode.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `Descriptor`\index{Descriptor (md-codec)} | `pub struct Descriptor { pub n: u8, pub path_decl: PathDecl, pub use_site_path: UseSitePath, pub tree: Node, pub tlv: TlvSection }` | top-level descriptor parsed/built from a wire payload | `encode.rs::Descriptor` |
| `Descriptor::key_index_width`\index{Descriptor::key\_index\_width} | `fn key_index_width(&self) -> u8` | `⌈log₂(n)⌉`; clamped to 0 at n∈{0,1} | `encode.rs::Descriptor::key_index_width` |
| `Descriptor::is_wallet_policy`\index{Descriptor::is\_wallet\_policy} | `fn is_wallet_policy(&self) -> bool` | `true` iff `tlv.pubkeys.is_some()` with non-empty vec | `encode.rs::Descriptor::is_wallet_policy` |
| `encode_payload`\index{encode\_payload} | `fn encode_payload(d: &Descriptor) -> Result<(Vec<u8>, usize), Error>` | encode descriptor → (bytes, total_bit_count). Self-canonicalises internally; refuses unknown TLVs and what §V.1.5.1 lists | `encode.rs::encode_payload` |
| `render_grouped`\index{render\_grouped} | `fn render_grouped(s: &str, group_size: usize, separator: char) -> String` | insert `separator` after every `group_size` characters, single line; `group_size = 0` returns input unchanged. Display grouping is whitespace-only, so pass `' '` | `encode.rs::render_grouped` |
| `render_codex32_grouped`\index{render\_codex32\_grouped} | `fn render_codex32_grouped(s: &str, group_size: usize) -> String` | **deprecated**: hyphen-grouped rendering, a form no tool prints; use `render_grouped(s, group_size, ' ')` | `encode.rs::render_codex32_grouped` |
| `encode_md1_string`\index{encode\_md1\_string} | `fn encode_md1_string(d: &Descriptor) -> Result<String, Error>` | `encode_payload` + `codex32::wrap_payload` | `encode.rs::encode_md1_string` |
| `Descriptor::wire_version` | `fn wire_version(&self) -> u8` | The wire version of this descriptor's card: `Header::VERSION`. | `encode.rs::Descriptor::wire_version` |
| `Descriptor::canonical_payload_bytes` | `fn canonical_payload_bytes(&self) -> Result<(Vec<u8>, usize), Error>` | Return the deterministic pre-chunking **canonical packed payload** of this descriptor as a bit-precise `(bytes, total_bits)` pair, for a downstream consumer that needs the raw, round-trippable byte payload (without the codex32/`md1` string wrapper or chunk framing). | `encode.rs::Descriptor::canonical_payload_bytes` |
| `Descriptor::from_canonical_payload_bytes` | `fn from_canonical_payload_bytes(bytes: &[u8], total_bits: usize) -> Result<Descriptor, Error>` | Reconstruct a `Descriptor` from a bit-precise canonical packed payload previously produced by `Descriptor::canonical_payload_bytes`. | `encode.rs::Descriptor::from_canonical_payload_bytes` |
| `Descriptor::unresolved_origin_indices` | `fn unresolved_origin_indices(&self) -> Vec<u8>` | The ascending `@N` indices whose origin cannot be resolved: a pure query mirroring `validate_explicit_origin_required`'s SEMANTICS (P0.1, pathless/dead-card partial-decode). | `validate.rs::Descriptor::unresolved_origin_indices` |
| `encode_payload_unadmitted` | `fn encode_payload_unadmitted(d: &Descriptor) -> Result<(Vec<u8>, usize), Error>` | Serialise a card applying NO admission policy -- for COMPARISON, HASHING and RE-EMITTING of cards that already exist, **never for minting**. | `encode.rs::encode_payload_unadmitted` |
| `is_display_separator` | `fn is_display_separator(c: char) -> bool` | True for any character treated as a display separator on intake: ALL Unicode whitespace plus `-` and `,`. | `encode.rs::is_display_separator` |
| `strip_display_separators` | `fn strip_display_separators(s: &str) -> String` | Strip every display separator (SPEC §3.2) — used on intake before decode. | `encode.rs::strip_display_separators` |

```rust
use md_codec::{Descriptor, encode_md1_string};
use md_codec::encode::render_grouped;
let card: String = encode_md1_string(&d)?;
let grouped = render_grouped(&card, 4, ' '); // "md1p qpm6 jzzq qvql qvrt 6fr6 t3wd"
```

### V.1.3.9 `error`\index{md\_codec::error}

Error taxonomy (65 variants; full table in §V.1.4). Two public types:

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `ContextKind`\index{ContextKind} | `pub enum ContextKind { TopLevel, TapLeaf, MultiBody, Fragment }` | where in the descriptor tree an operator appears | `descriptor-mnemonic/crates/md-codec/src/error.rs::ContextKind` |
| `Error`\index{Error (md-codec)} | `pub enum Error { ... }` (`thiserror::Error`; derives `Debug, Error, PartialEq, Eq`) | 65 variants | `error.rs::Error` |

### V.1.3.10 `header`\index{md\_codec::header}

7-bit single-payload header: 5-bit version, chunked flag, divergent-paths flag (`header.rs`). Chunked-header is in §V.1.3.4.

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `Header`\index{Header (md-codec)} | `pub struct Header { pub version: u8, pub divergent_paths: bool }` | version + divergent-paths flag | `header.rs::Header` |
| `Header::VERSION`\index{Header::VERSION} | `pub const VERSION: u8 = 1;` | the one version this release writes and reads | `header.rs::Header::VERSION` |
| `Header::is_supported_version` | `fn is_supported_version(v: u8) -> bool` | Versions this build decodes. | `header.rs::Header::is_supported_version` |
| `Header::write` | `fn write(&self, w: &mut BitWriter)` | emit 7 bits | `header.rs::Header::write` |
| `Header::read` | `fn read(r: &mut BitReader) -> Result<Self, Error>` | parse 7 bits; rejects `version != 1` with `WireVersionMismatch`, then a set chunked flag with `MalformedHeader` | `header.rs::Header::read` |

### V.1.3.11 `identity`\index{md\_codec::identity}

Identity computations (SPEC §8; `identity.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `Md1EncodingId`\index{Md1EncodingId} | `pub struct Md1EncodingId([u8; 16]);` | 128-bit canonical identifier (SHA-256 of canonical bytecode bytes, truncated to 16) | `identity.rs::Md1EncodingId` |
| `Md1EncodingId::new` / `as_bytes` / `fingerprint` | `fn new(bytes: [u8; 16]) -> Self` / `fn as_bytes(&self) -> &[u8; 16]` / `fn fingerprint(&self) -> [u8; 4]` | construction; raw access; first 4 bytes | `identity.rs::Md1EncodingId::new, identity.rs::Md1EncodingId::as_bytes, identity.rs::Md1EncodingId::fingerprint` |
| `WalletDescriptorTemplateId`\index{WalletDescriptorTemplateId} | `pub struct WalletDescriptorTemplateId([u8; 16]);` | 128-bit BIP-388 template id (γ-flavor; hashes template content) | `identity.rs::WalletDescriptorTemplateId` |
| `WalletDescriptorTemplateId::new` / `as_bytes` | as for `Md1EncodingId` | — | `identity.rs::WalletDescriptorTemplateId::new`, `identity.rs::WalletDescriptorTemplateId::as_bytes` |
| `WalletPolicyId`\index{WalletPolicyId} | `pub struct WalletPolicyId([u8; 16]);` | 128-bit canonical wallet-policy id (SPEC v0.13 §5.3) | `identity.rs::WalletPolicyId` |
| `WalletPolicyId::new` / `as_bytes` | as above | — | `identity.rs::WalletPolicyId::new, identity.rs::WalletPolicyId::as_bytes` |
| `WalletPolicyId::to_phrase`\index{WalletPolicyId::to\_phrase} | `fn to_phrase(&self) -> Result<Phrase, Error>` | render id as 12-word BIP-39 phrase (SPEC §8.4) | `identity.rs::WalletPolicyId::to_phrase` |
| `compute_md1_encoding_id`\index{compute\_md1\_encoding\_id} | `fn compute_md1_encoding_id(d: &Descriptor) -> Result<Md1EncodingId, Error>` | SHA-256 over canonical bit-packed payload bytes (truncated 16) | `identity.rs::compute_md1_encoding_id` |
| `compute_wallet_descriptor_template_id`\index{compute\_wallet\_descriptor\_template\_id} | `fn compute_wallet_descriptor_template_id(d: &Descriptor) -> Result<WalletDescriptorTemplateId, Error>` | SHA-256 over use-site-path bits ‖ tree bits ‖ optional `UseSitePathOverrides` (truncated 16) | `identity.rs::compute_wallet_descriptor_template_id` |
| `compute_wallet_policy_id`\index{compute\_wallet\_policy\_id} | `fn compute_wallet_policy_id(d: &Descriptor) -> Result<WalletPolicyId, Error>` | SHA-256 over canonical template ‖ per-`@N` records. Self-canonicalises + runs `expand_per_at_n` internally | `identity.rs::compute_wallet_policy_id` |
| `validate_presence_byte`\index{validate\_presence\_byte} | `fn validate_presence_byte(byte: u8) -> Result<(), Error>` | reject reserved bits 2..7 nonzero; returns `InvalidPresenceByte` | `identity.rs::validate_presence_byte` |

```rust
use md_codec::{compute_wallet_policy_id, decode_md1_string};
let d = decode_md1_string(card)?;
let id = compute_wallet_policy_id(&d)?;
let phrase = id.to_phrase()?;
println!("policy_id = {}", phrase);  // 12 BIP-39 words
```

### V.1.3.12 `origin_path`\index{md\_codec::origin\_path}

Origin-path-decl block (SPEC §3.4; `origin_path.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `PathComponent`\index{PathComponent} | `pub struct PathComponent { pub hardened: bool, pub value: u32 }` | one BIP-32 component (e.g. `84'`). `value` is u31 (LP4-ext) | `origin_path.rs::PathComponent` |
| `PathComponent::write` / `read` | `fn write(&self, w: &mut BitWriter) -> Result<(), Error>` / `fn read(r: &mut BitReader) -> Result<Self, Error>` | 1 hardened bit + LP4-ext varint | `origin_path.rs::PathComponent::write`, `origin_path.rs::PathComponent::read` |
| `OriginPath`\index{OriginPath} | `pub struct OriginPath { pub components: Vec<PathComponent> }` | sequence root→leaf | `origin_path.rs::OriginPath` |
| `OriginPath::write` / `read` | as for `PathComponent` | 4-bit depth + components | `origin_path.rs::OriginPath::write, origin_path.rs::OriginPath::read` |
| `PathDecl`\index{PathDecl} | `pub struct PathDecl { pub n: u8, pub paths: PathDeclPaths }` | path declaration (key count + paths variant) | `origin_path.rs::PathDecl` |
| `PathDeclPaths`\index{PathDeclPaths} | `pub enum PathDeclPaths { Shared(OriginPath), Divergent(Vec<OriginPath>) }` | the header's divergent-paths flag selects the variant | `origin_path.rs::PathDeclPaths` |
| `PathDecl::write` | `fn write(&self, w: &mut BitWriter) -> Result<(), Error>` | caller responsible for the header's divergent-paths flag | `origin_path.rs::PathDecl::write` |
| `PathDecl::read` | `fn read(r: &mut BitReader, divergent_mode: bool) -> Result<Self, Error>` | — | `origin_path.rs::PathDecl::read` |
| `MAX_PATH_COMPONENTS`\index{MAX\_PATH\_COMPONENTS} | `pub const MAX_PATH_COMPONENTS: usize = 15;` | 4-bit depth field max | `origin_path.rs::MAX_PATH_COMPONENTS` |

### V.1.3.13 `phrase`\index{md\_codec::phrase}

BIP-39 phrase rendering (SPEC §8.4; `phrase.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `Phrase`\index{Phrase} | `pub struct Phrase(pub [String; 12]);` | tuple-struct holding 12 BIP-39 words | `phrase.rs::Phrase` |
| `Phrase::from_id_bytes`\index{Phrase::from\_id\_bytes} | `fn from_id_bytes(id: &[u8; 16]) -> Result<Self, Error>` | render 128 bits as 12 BIP-39 words. **Infallible in practice** — inner `.expect()` cannot fire on 128-bit entropy; `Result` is API-uniform shape | `phrase.rs::Phrase::from_id_bytes` |
| `impl Display for Phrase` | — | joins words with single space | `phrase.rs` |

### V.1.3.14 `tag`\index{md\_codec::tag}

Tag enum (`tag.rs`). 36 variants in the 6-bit primary space `0x00..=0x23`; primary `0x24..=0x3E` reserved; primary `0x3F` is the extension prefix with the 4-bit subspace `0x00..=0x0F` fully reserved.

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `Tag`\index{Tag (md-codec)} | `pub enum Tag { Wpkh, Tr, Wsh, Sh, Pkh, TapTree, Multi, SortedMulti, MultiA, SortedMultiA, PkK, PkH, Check, Verify, Swap, Alt, DupIf, NonZero, ZeroNotEqual, AndV, AndB, AndOr, OrB, OrC, OrD, OrI, Thresh, After, Older, Sha256, Hash160, Hash256, Ripemd160, RawPkH, False, True }` | 36 operator tags | `tag.rs::Tag` |
| `Tag::write` | `fn write(&self, w: &mut BitWriter)` | 6 bits (+4 if extension; never reached by any current tag) | `tag.rs::Tag::write` |
| `Tag::read` | `fn read(r: &mut BitReader) -> Result<Self, Error>` | parse; reserved/extension → `TagOutOfRange { primary }` | `tag.rs::Tag::read` |

The full tag-code table is reproduced in §II.1 §"Tag table (v0.30)" — that table is the authoritative narrative; this chapter does not reprint it.

### V.1.3.15 `tlv`\index{md\_codec::tlv}

TLV section (SPEC §3.7 + v0.13 §3.2; `tlv.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `TLV_USE_SITE_PATH_OVERRIDES`\index{TLV\_USE\_SITE\_PATH\_OVERRIDES} | `pub const TLV_USE_SITE_PATH_OVERRIDES: u8 = 0x00;` | tag-code constant | `tlv.rs::TLV_USE_SITE_PATH_OVERRIDES` |
| `TLV_FINGERPRINTS`\index{TLV\_FINGERPRINTS} | `pub const TLV_FINGERPRINTS: u8 = 0x01;` | tag-code constant | `tlv.rs::TLV_FINGERPRINTS` |
| `TLV_PUBKEYS`\index{TLV\_PUBKEYS} | `pub const TLV_PUBKEYS: u8 = 0x06;` | tag-code constant (0x02 is retired) | `tlv.rs::TLV_PUBKEYS` |
| `TLV_ORIGIN_PATH_OVERRIDES`\index{TLV\_ORIGIN\_PATH\_OVERRIDES} | `pub const TLV_ORIGIN_PATH_OVERRIDES: u8 = 0x03;` | tag-code constant | `tlv.rs::TLV_ORIGIN_PATH_OVERRIDES` |
| `AccountKey`\index{AccountKey} | `pub struct AccountKey { pub parent_fingerprint: [u8; 4], pub key: [u8; 65] }` | one entry of the `Pubkeys` TLV. `key` is chain code, then public key; a parent fingerprint `00000000` says that it is not known. Compare keys by `.key`. Made with `AccountKey::from_xpub(&Xpub)` or `AccountKey::with_unknown_parent([u8; 65])` | `tlv.rs::AccountKey` |
| `TlvSection`\index{TlvSection} | `pub struct TlvSection { pub use_site_path_overrides: Option<Vec<(u8, UseSitePath)>>, pub fingerprints: Option<Vec<(u8, [u8; 4])>>, pub pubkeys: Option<Vec<(u8, AccountKey)>>, pub origin_path_overrides: Option<Vec<(u8, OriginPath)>>, pub unknown: Vec<(u8, Vec<u8>, usize)> }` | decoded TLV section. `unknown` is filled only when the caller sets `DecodeOpts::allow_unknown_fields`; the public encoders refuse to write it | `tlv.rs::TlvSection` |
| `TlvSection::new_empty` | `fn new_empty() -> Self` | empty section (all `None`; `unknown = []`) | `tlv.rs::TlvSection::new_empty` |
| `TlvSection::is_empty` | `fn is_empty(&self) -> bool` | true iff every field is `None`/empty | `tlv.rs::TlvSection::is_empty` |
| `TlvSection::write` | `fn write(&self, w: &mut BitWriter, key_index_width: u8) -> Result<(), Error>` | ascending-tag emission | `tlv.rs::TlvSection::write` |
| `TlvSection::read` | `fn read(r: &mut BitReader, key_index_width: u8, n: u8) -> Result<Self, Error>` | consumes all remaining bits (with ≤7-bit codex32 padding tolerance via rollback) | `tlv.rs::TlvSection::read` |

### V.1.3.16 `to_miniscript`\index{md\_codec::to\_miniscript} — feature `derive`

AST → rust-miniscript converter (`to_miniscript.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `to_miniscript_descriptor`\index{to\_miniscript\_descriptor} | `fn to_miniscript_descriptor(d: &Descriptor, chain: u32) -> Result<miniscript::Descriptor<miniscript::descriptor::DescriptorPublicKey>, Error>` | convert md1 AST → rust-miniscript `Descriptor` for the given chain. Trailing `/*` wildcard left for `derive_at_index` to resolve. Refuses a Liana unspendable internal key (`NetworkRequiredForUnspendable`) | `to_miniscript.rs::to_miniscript_descriptor` |
| `to_miniscript_descriptor_with_network` | `fn to_miniscript_descriptor_with_network(d: &Descriptor, chain: u32, network: Network) -> Result<Descriptor<DescriptorPublicKey>, Error>` | Same as `to_miniscript_descriptor`, but renders EVERY extended key under `network`'s BIP-32 version bytes (mainnet → `xpub`, anything else → `tpub`): each `@N` key, and a wire-kind-1 (Liana unspendable) internal key's derived xpub (SPEC §2 step 5). | `to_miniscript.rs::to_miniscript_descriptor_with_network` |
| `has_hardened_use_site` | `fn has_hardened_use_site(d: &Descriptor) -> bool` | Returns `true` if ANY use-site path on `d` requires a hardened public derivation step — the descriptor-level baseline (`d.use_site_path`) OR any per-`@N` entry in `d.tlv.use_site_path_overrides`. | `to_miniscript.rs::has_hardened_use_site` |
| `to_miniscript_descriptor_multipath` | `fn to_miniscript_descriptor_multipath(d: &Descriptor) -> Result<Descriptor<DescriptorPublicKey>, Error>` | Convert an md1 `Descriptor` AST to a *multipath* `miniscript::Descriptor<DescriptorPublicKey>` — one key per `@N` carrying its FULL resolved use-site multipath group (`<…;…>`), not the single-chain collapse of `to_miniscript_descriptor`. | `to_miniscript.rs::to_miniscript_descriptor_multipath` |
| `to_miniscript_descriptor_multipath_with_network` | `fn to_miniscript_descriptor_multipath_with_network(d: &Descriptor, network: Network) -> Result<Descriptor<DescriptorPublicKey>, Error>` | Same as `to_miniscript_descriptor_multipath`, but threads `network` through to a wire-kind-1 internal key's derived xpub. | `to_miniscript.rs::to_miniscript_descriptor_multipath_with_network` |

```rust
use md_codec::to_miniscript::to_miniscript_descriptor;
let ms_desc = to_miniscript_descriptor(&d, 0)?;
let key_at = ms_desc.derive_at_index(7)?;
let addr = key_at.address(bitcoin::Network::Bitcoin)?;
```

### V.1.3.17 `tree`\index{md\_codec::tree}

Operator AST (`tree.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `Node`\index{Node (md-codec)} | `pub struct Node { pub tag: Tag, pub body: Body }` | operator AST node | `tree.rs::Node` |
| `Body`\index{Body (md-codec)} | `pub enum Body { Children(Vec<Node>), Variable { k: u8, children: Vec<Node> }, MultiKeys { k: u8, indices: Vec<u8> }, Tr { internal_key: InternalKey, tree: Option<Box<Node>> }, KeyArg { index: u8 }, Hash256Body([u8; 32]), Hash160Body([u8; 20]), Timelock(u32), Empty }` | body shape determined by `tag` (see below) | `tree.rs::Body` |
| `InternalKey` | `pub enum InternalKey { Slot(u8), NumsPoint, LianaUnspendable }` | The taproot internal key. | `tree.rs::InternalKey` |
| `write_node`\index{write\_node} | `fn write_node(w: &mut BitWriter, node: &Node, key_index_width: u8) -> Result<(), Error>` | encode node to bit stream | `tree.rs::write_node` |
| `read_node`\index{read\_node} | `fn read_node(r: &mut BitReader, key_index_width: u8) -> Result<Node, Error>` | decode node; threads internal depth counter capped at `MAX_DECODE_DEPTH` | `tree.rs::read_node` |
| `MAX_DECODE_DEPTH`\index{MAX\_DECODE\_DEPTH} | `pub const MAX_DECODE_DEPTH: u8 = 128;` | recursion cap (anti-DoS hardening; numerical coincidence with BIP-341 `TAPROOT_CONTROL_MAX_NODE_COUNT` is incidental — generic across all recursive tags) | `tree.rs::MAX_DECODE_DEPTH` |

`Body` variants in detail (load-bearing for any AST walker):

- `Children(Vec<Node>)` — fixed-arity `N` child nodes (most operators).
- `Variable { k, children }` — `Tag::Thresh` only (`thresh(k, ...)`). Full child Nodes.
- `MultiKeys { k, indices }` — multi-family (`Multi`, `SortedMulti`, `MultiA`, `SortedMultiA`) carries raw `Vec<u8>` key indices, **not** `Vec<Node>`. Easy to misread. See §II.1 §"Body shapes" for the wire layout.
- `Tr { internal_key, tree }` — Taproot. `InternalKey::Slot(i)` is the key of slot `@i` (`i ∈ 0..n`). `InternalKey::NumsPoint` is the BIP-341 NUMS H-point (`50929b74…803ac0`) and `InternalKey::LianaUnspendable` is Liana's unspendable key; neither writes a key index on the wire.
- `KeyArg { index }` — single-key bodies (Pkh, Wpkh, PkK, PkH, plus the indices inside multi-family bodies are flattened to repeated `KeyArg` at AST time per the converter).
- `Hash256Body([u8; 32])` — 256-bit hash literal (Sha256, Hash256).
- `Hash160Body([u8; 20])` — 160-bit hash literal (Hash160, Ripemd160, RawPkH).
- `Timelock(u32)` — u32 timelock (After, Older).
- `Empty` — `False`, `True`.

### V.1.3.18 `use_site_path`\index{md\_codec::use\_site\_path}

Use-site-path-decl block (`use_site_path.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `Alternative`\index{Alternative (use-site)} | `pub struct Alternative { pub hardened: bool, pub value: u32 }` | one multipath alternative | `use_site_path.rs::Alternative` |
| `Alternative::write` / `read` | — | bit-level read/write | `use_site_path.rs::Alternative` |
| `UseSitePath`\index{UseSitePath} | `pub struct UseSitePath { pub multipath: Option<Vec<Alternative>>, pub wildcard_hardened: bool }` | use-site declaration | `use_site_path.rs::UseSitePath` |
| `UseSitePath::standard_multipath` | `fn standard_multipath() -> Self` | the dominant `<0;1>/*` shape | `use_site_path.rs::UseSitePath::standard_multipath` |
| `UseSitePath::write` | `fn write(&self, w: &mut BitWriter) -> Result<(), Error>` | rejects alt-count ∉ `2..=9` with `AltCountOutOfRange` | `use_site_path.rs::UseSitePath::write` |
| `UseSitePath::read` | `fn read(r: &mut BitReader) -> Result<Self, Error>` | — | `use_site_path.rs::UseSitePath::read` |
| `MIN_ALT_COUNT`\index{MIN\_ALT\_COUNT} | `pub const MIN_ALT_COUNT: usize = 2;` | minimum multipath alt count | `use_site_path.rs::MIN_ALT_COUNT` |
| `MAX_ALT_COUNT`\index{MAX\_ALT\_COUNT} | `pub const MAX_ALT_COUNT: usize = 9;` | maximum (3-bit field encoded as count − 2) | `use_site_path.rs::MAX_ALT_COUNT` |

### V.1.3.19 `validate`\index{md\_codec::validate}

Decoder-side validations (SPEC §7; `validate.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `validate_placeholder_usage`\index{validate\_placeholder\_usage} | `fn validate_placeholder_usage(root: &Node, n: u8) -> Result<(), Error>` | every `@i ∈ 0..n` referenced; first occurrences ascending | `validate.rs::validate_placeholder_usage` |
| `validate_multipath_consistency`\index{validate\_multipath\_consistency} | `fn validate_multipath_consistency(shared: &UseSitePath, overrides: &[(u8, UseSitePath)]) -> Result<(), Error>` | all multipath groups share alt-count | `validate.rs::validate_multipath_consistency` |
| `validate_tap_script_tree`\index{validate\_tap\_script\_tree} | `fn validate_tap_script_tree(node: &Node) -> Result<(), Error>` | tap-tree leaves restricted (no `Wpkh\|Tr\|Wsh\|Sh\|Pkh\|Multi\|SortedMulti`) | `validate.rs::validate_tap_script_tree` |
| `validate_explicit_origin_required`\index{validate\_explicit\_origin\_required} | `fn validate_explicit_origin_required(d: &Descriptor) -> Result<(), Error>` | when `canonical_origin(&d.tree).is_none()`, every `@N` needs an explicit non-empty origin | `validate.rs::validate_explicit_origin_required` |
| `validate_xpub_bytes`\index{validate\_xpub\_bytes} | `fn validate_xpub_bytes(d: &Descriptor) -> Result<(), Error>` | every `Pubkeys` entry's 33-byte compressed pubkey field parses as a valid secp256k1 point | `validate.rs::validate_xpub_bytes` |
| `validate_use_site_overrides_canonical` | `fn validate_use_site_overrides_canonical(baseline: &UseSitePath, overrides: &[(u8, UseSitePath)]) -> Result<(), Error>` | D5(a) decode canonical-form check for `use_site_path_overrides`. | `validate.rs::validate_use_site_overrides_canonical` |
| `validate_relative_timelocks` | `fn validate_relative_timelocks(root: &Node) -> Result<(), Error>` | Refuse an `older()` whose written value is not the delay consensus enforces. | `validate.rs::validate_relative_timelocks` |
| `validate_tap_tree_placement` | `fn validate_tap_tree_placement(root: &Node) -> Result<(), Error>` | Refuse a `TapTree` branch anywhere but in the script tree of a `tr()`: under `sh`, `wsh` or a miniscript operator it is not a descriptor and no renderer can show it. | `validate.rs::validate_tap_tree_placement` |
| `validate_no_duplicate_key_slots` | `fn validate_no_duplicate_key_slots(d: &Descriptor) -> Result<(), Error>` | Validate that no two `@N` slots give one public key at the same address (F-218; the rule is `crate::same_key`). | `validate.rs::validate_no_duplicate_key_slots` |
| `validate_origin_key_consistency` | `fn validate_origin_key_consistency(d: &Descriptor) -> Result<(), Error>` | Validate that no two `@N` slots claim the SAME key origin while carrying DIFFERENT keys (F-217). | `validate.rs::validate_origin_key_consistency` |
| `validate_no_empty_origin_overrides` | `fn validate_no_empty_origin_overrides(d: &Descriptor) -> Result<(), Error>` | Validate that no `OriginPathOverrides[idx]` entry is present-but-empty (zero path components). | `validate.rs::validate_no_empty_origin_overrides` |
| `validate_unspendable_shape` | `fn validate_unspendable_shape(d: &Descriptor) -> Result<(), Error>` | SPEC §6 rows 1, 2 and 4: the three ENCODE-SIDE structural refusals for a wire-kind-1 (Liana unspendable) taproot internal key that are decidable from the tree and use-site alone. | `validate.rs::validate_unspendable_shape` |
| `validate_multisig_key_count` | `fn validate_multisig_key_count(root: &Node) -> Result<(), Error>` | Refuse a card nobody can spend because of a `multi` / `sortedmulti` with too many keys. | `validate.rs::validate_multisig_key_count` |

§V.1.5.1 and §V.1.5.2 say which of these `encode_payload` and `decode_payload` run.

Two further items serve readers and the new-backup writers of V.1.3.21:

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `recorded_origin`\index{recorded\_origin} | `fn recorded_origin(d: &Descriptor, idx: u8) -> Option<&OriginPath>` | the nonempty origin actually present for slot `idx` (a per-slot override first, then the shared or divergent declaration); no canonical path is inferred; `None` when none is recorded | `validate.rs::recorded_origin` |
| `zero_delay_warning`\index{zero\_delay\_warning} | `fn zero_delay_warning(node: &Node) -> Option<&'static str>` | `Some("Zero delay. This relative timelock requires no waiting time.")` when an `older` node's low 16 bits are 0 (first in pre-order); readers print it, `authoring` refuses it | `validate.rs::zero_delay_warning` |

### V.1.3.20 `varint`\index{md\_codec::varint}

LP4-ext varint (SPEC §4.1; `varint.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `write_varint`\index{write\_varint} | `fn write_varint(writer: &mut BitWriter, value: u32) -> Result<(), Error>` | `[L: 4][payload: L]`; `L=15` triggers the extension `[L: 4][L_high: 4][payload_low: 14][payload_high: L_high]`. Single-extension max `2^29 − 1` | `varint.rs::write_varint` |
| `read_varint`\index{read\_varint} | `fn read_varint(reader: &mut BitReader) -> Result<u32, Error>` | — | `varint.rs::read_varint` |

### V.1.3.21 `authoring`\index{md\_codec::authoring} — feature `derive`

Checked writers for **new** backups (`authoring.rs`). They apply the wire checks of `encode_payload`, then refuse what a new card must not carry. Readers, hashing and re-emission of existing cards keep using the ordinary API, which does not apply these refusals. The checks do not certify spendability, threshold safety or key custody.

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `AuthoringError`\index{AuthoringError} | `#[non_exhaustive] pub enum AuthoringError { Codec(Error), NotMiniscript { reason: String }, ZeroDelay(u32), MissingOrigin(u8), HeaderMismatch(u8), RepeatedBranch(u32) }` | `Codec` wraps the ordinary wire, descriptor and relative-lock errors; `NotMiniscript` fails the context-dependent miniscript type check; `ZeroDelay(v)` carries the first `older(v)` whose low 16 bits are 0; `MissingOrigin(i)` is a key in slot `@i` without an origin path; `HeaderMismatch(i)` is a full xpub that disagrees with the network or recorded origin; `RepeatedBranch(v)` is a branch number that stands twice in one `<...>` | `src/authoring.rs::AuthoringError` |
| `validate`\index{authoring::validate} | `fn validate(d: &Descriptor) -> Result<(), AuthoringError>` | all checks, without choosing single or chunked output | `src/authoring.rs::validate` |
| `encode_payload`\index{authoring::encode\_payload} | `fn encode_payload(d: &Descriptor) -> Result<(Vec<u8>, usize), AuthoringError>` | checked canonical payload (bytes, bit count) | `src/authoring.rs::encode_payload` |
| `encode_md1_string`\index{authoring::encode\_md1\_string} | `fn encode_md1_string(d: &Descriptor) -> Result<String, AuthoringError>` | checked single-string card | `src/authoring.rs::encode_md1_string` |
| `split`\index{authoring::split} | `fn split(d: &Descriptor) -> Result<Vec<String>, AuthoringError>` | checked chunk set | `src/authoring.rs::split` |
| `pack_account_key`\index{pack\_account\_key} | `fn pack_account_key(d: &Descriptor, idx: u8, xpub: &Xpub, network: Network) -> Result<AccountKey, AuthoringError>` | the entry (parent fingerprint, chain code, public key) for the `Pubkeys` TLV, after checking the xpub's network class, depth and last child against the recorded origin of slot `idx` (test networks share one xpub version, so only the class is checked) | `src/authoring.rs::pack_account_key` |

### V.1.3.22 `bch`\index{md\_codec::bch}

BCH primitives of the md1 checksum (`bch.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `GEN_REGULAR` | `pub const GEN_REGULAR: [u128; 5]` | BCH(93,80,8) generator polynomial coefficients (5 × 65-bit). | `bch.rs::GEN_REGULAR` |
| `MD_REGULAR_CONST` | `pub const MD_REGULAR_CONST: u128 = 0x0815c07747a3392e7` | MD-domain target residue (NUMS-style, top 65 bits of `SHA-256("shibbolethnums")`). | `bch.rs::MD_REGULAR_CONST` |
| `polymod_run` | `fn polymod_run(values: &[u8]) -> u128` | Run the BCH polymod over `values` starting from `POLYMOD_INIT`. | `bch.rs::polymod_run` |
| `hrp_expand` | `fn hrp_expand(hrp: &str) -> Vec<u8>` | BIP 173-style HRP expansion: `[c >> 5 for c in hrp] ++ [0] ++ [c & 31 for c in hrp]`. | `bch.rs::hrp_expand` |
| `bch_create_checksum_regular` | `fn bch_create_checksum_regular(hrp: &str, data: &[u8]) -> [u8; 13]` | 13-symbol regular-code BCH checksum over `hrp_expand(hrp) \|\| data \|\| [0; 13]`. | `bch.rs::bch_create_checksum_regular` |
| `bch_verify_regular` | `fn bch_verify_regular(hrp: &str, data_with_checksum: &[u8]) -> bool` | Verify a regular-code BCH checksum over the data-part-with-checksum. | `bch.rs::bch_verify_regular` |

### V.1.3.23 `bch_decode`\index{md\_codec::bch\_decode}

BCH error location and correction (`bch_decode.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `decode_regular_errors` | `fn decode_regular_errors(residue_xor_const: u128, data_with_checksum_len: usize) -> Option<(Vec<usize>, Vec<u8>)>` | Decode a regular-code BCH error pattern. | `src/bch_decode.rs::decode_regular_errors` |

### V.1.3.24 `compose`\index{md\_codec::compose}

Builds a descriptor from a list of spend paths (`compose/mod.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `MAX_PATHS` | `pub const MAX_PATHS: usize = 8` | Spec §4: at most eight spend paths. | `compose/mod.rs::MAX_PATHS` |
| `MAX_KEYS_PER_PATH` | `pub const MAX_KEYS_PER_PATH: u8 = 9` | Spec §4b: at most nine keys in one path. | `compose/mod.rs::MAX_KEYS_PER_PATH` |
| `MAX_SLOTS` | `pub const MAX_SLOTS: u8 = 32` | Spec §4b: the wire's 5-bit `path_decl.n` caps a policy at 32 slots. | `compose/mod.rs::MAX_SLOTS` |
| `SEQUENCE_TYPE_FLAG` | `pub const SEQUENCE_TYPE_FLAG: u32` | BIP-68: bit 22 selects 512-second units. | `compose/mod.rs::SEQUENCE_TYPE_FLAG` |
| `LOCKTIME_THRESHOLD` | `pub const LOCKTIME_THRESHOLD: u32 = 500_000_000` | BIP-65: operands at or above this are Unix times, below are heights. | `compose/mod.rs::LOCKTIME_THRESHOLD` |
| `MAX_ABSOLUTE_LOCKTIME` | `pub const MAX_ABSOLUTE_LOCKTIME: u32 = 0x7fff_ffff` | BIP-379: miniscript admits absolute locktimes up to 2^31 - 1. | `compose/mod.rs::MAX_ABSOLUTE_LOCKTIME` |
| `Wrapper` | `pub enum Wrapper { Tr, Wsh, ShWsh, Sh }` | The script wrapper (spec §4a). | `compose/mod.rs::Wrapper` |
| `Wrapper::script_type` | `fn script_type(self) -> u32` | BIP-48 script-type component for a seed-derived slot (spec §4f). | `compose/mod.rs::Wrapper::script_type` |
| `Lock` | `pub enum Lock { OlderBlocks(u16), OlderUnits(u16), AfterHeight(u32), AfterTime(u32) }` | One timelock, in the operator's units (spec §4c). | `compose/mod.rs::Lock` |
| `Lock::operand` | `fn operand(self) -> Result<(Tag, u32), &'static str>` | The tag and the consensus operand this lock encodes to, or the out-of-range reason. | `compose/mod.rs::Lock::operand` |
| `KeySet` | `pub struct KeySet { pub k: u8, pub n: u8, pub sorted: bool }` | k-of-n over FRESH slots (spec §4b, C5). | `compose/mod.rs::KeySet` |
| `HashKind` | `pub enum HashKind { Sha256, Hash256, Ripemd160, Hash160 }` | Which hash the SCRIPT commits to (SPEC_hashlock_kinds §5). | `compose/mod.rs::HashKind` |
| `HashKind::digest_len` | `const fn digest_len(self) -> usize` | **THE ONLY PLACE A DIGEST LENGTH IS WRITTEN** (spec §5). | `compose/mod.rs::HashKind::digest_len` |
| `HashKind::tag` | `fn tag(self) -> Tag` | The wire tag. | `compose/mod.rs::HashKind::tag` |
| `HashKind::token` | `fn token(self) -> &'static str` | The lowercase miniscript fragment name, which is also `md compose`'s option name (`ripemd160=<hex>`). | `compose/mod.rs::HashKind::token` |
| `HashLock` | `pub struct HashLock { /* private */ }` | A hashlock: which hash, and the digest it commits to (spec §5). | `compose/mod.rs::HashLock` |
| `HashLock::new` | `const fn new(kind: HashKind, digest: [u8; 32]) -> Self` | Build one. | `compose/mod.rs::HashLock::new` |
| `HashLock::kind` | `const fn kind(&self) -> HashKind` | Which hash the script commits to. | `compose/mod.rs::HashLock::kind` |
| `HashLock::digest` | `fn digest(&self) -> &[u8]` | The digest AT ITS KIND'S WIDTH — 20 bytes or 32, never the padding. | `compose/mod.rs::HashLock::digest` |
| `SpendPath` | `pub struct SpendPath { pub keys: Option<KeySet>, pub hash: Option<HashLock>, pub lock: Option<Lock> }` | One spend path: keys, optional hash, optional lock (spec §4b). | `compose/mod.rs::SpendPath` |
| `PathList` | `pub struct PathList { pub wrapper: Wrapper, pub paths: Vec<SpendPath> }` | The operator's ordered list under one wrapper (spec §4). | `compose/mod.rs::PathList` |
| `SlotOrigin` | `pub struct SlotOrigin { pub origin: OriginPath, pub fingerprint: Option<[u8; 4]> }` | A slot's declared origin and, when known, its master fingerprint (spec §4f). | `compose/mod.rs::SlotOrigin` |
| `Slot` | `pub struct Slot { pub index: u8, pub path: usize, pub ordinal: u8 }` | Where an emitted slot came from. | `compose/mod.rs::Slot` |
| `Experimental` | `pub enum Experimental { KeylessPath(usize), UnsortedKeys(usize) }` | The EXPERIMENTAL conditions a list triggered (spec §4b, §5; C16). | `compose/mod.rs::Experimental` |
| `UnspendableKind` | `pub enum UnspendableKind { Nums, Liana }` | Which unspendable taproot internal key a `tr` composition should use when no path supplies a real one. | `compose/mod.rs::UnspendableKind` |
| `Composed` | `pub struct Composed { pub descriptor: Descriptor, pub slots: Vec<Slot>, pub internal_key_path: Option<usize>, pub experimental: Vec<Experimental>, pub unspendable_request_unmet: bool }` | A lowered policy. | `compose/mod.rs::Composed` |
| `ComposeError` | `pub enum ComposeError { NoPaths, TooManyPaths { got: usize }, NoKeyedPath, LockOnlyPath { path: usize }, KeylessUnderTr { path: usize }, TooManyKeylessPaths { first: usize, second: usize }, BadThreshold { path: usize, k: u8, n: u8 }, TooManySlots { got: usize, max: u8 }, LegacyWrapperShape, LockOutOfRange { path: usize, why: &'static str }, WrongSlotCount { got: usize, want: usize }, IndistinguishableSlots { a: u8, b: u8 }, PresetShape { why: &'static str } }` | Why a list cannot be lowered (spec §4e, §4c, §4f). | `compose/mod.rs::ComposeError` |
| `validate` | `fn validate(list: &PathList) -> Result<usize, ComposeError>` | Structural validation of a list (spec §4e), before any lowering. | `compose/mod.rs::validate` |
| `default_origin` | `fn default_origin(wrapper: Wrapper, account: u32) -> OriginPath` | The §4f default origin for a slot: `m/48'/0'/account'/T'`. | `compose/mod.rs::default_origin` |
| `compose` | `fn compose(list: &PathList, unspendable: UnspendableKind) -> Result<Composed, ComposeError>` | Lower a list with every slot UNSEATED: each slot takes the §4f default origin at the lowest account not yet declared (so slot `i` gets account `i`), and no fingerprint. | `compose/mod.rs::compose` |
| `compose_with` | `fn compose_with(list: &PathList, declared: &[Option<SlotOrigin>], unspendable: UnspendableKind) -> Result<Composed, ComposeError>` | Lower a list with per-slot declarations, indexed by EMITTED slot index (call `compose` first to learn the slot map). | `compose/mod.rs::compose_with` |
| `template_with_origins` | `fn template_with_origins(c: &Composed) -> Result<String, RenderError>` | The rendered template with each slot's origin written inline (`@0/48'/0'/0'/2'/<0;1>/*`): the form `md encode` reads back to the same card, the form `md compose` prints, and the form the vector corpus stores. | `compose/mod.rs::template_with_origins` |

### V.1.3.25 `compose::presets`\index{md\_codec::compose::presets}

Ready spend-path lists (`compose/presets.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `plain_multisig` | `fn plain_multisig(wrapper: Wrapper, k: u8, n: u8) -> Result<PathList, ComposeError>` | One unlocked k-of-n path: the Multisig Build shape C7 migrates. | `compose/presets.rs::plain_multisig` |
| `simple_timelocked_inheritance` | `fn simple_timelocked_inheritance(wrapper: Wrapper, older_blocks: u32) -> Result<PathList, ComposeError>` | Primary key now; heir after `older_blocks`. | `compose/presets.rs::simple_timelocked_inheritance` |
| `kofn_recovery` | `fn kofn_recovery(wrapper: Wrapper, k: u8, n: u8, older_blocks: u32) -> Result<PathList, ComposeError>` | k-of-n now; one recovery key after `older_blocks`. | `compose/presets.rs::kofn_recovery` |
| `tiered_recovery` | `fn tiered_recovery(wrapper: Wrapper, k1: u8, n1: u8, k2: u8, n2: u8, older_blocks: u32) -> Result<PathList, ComposeError>` | k1-of-n1 now; k2-of-n2 (distinct keys) after `older_blocks`. | `compose/presets.rs::tiered_recovery` |
| `hashlock_gated` | `fn hashlock_gated(wrapper: Wrapper, hash: HashLock, older_blocks: u32) -> Result<PathList, ComposeError>` | A key plus a hash now; a second key after `older_blocks`. | `compose/presets.rs::hashlock_gated` |
| `decaying_multisig` | `fn decaying_multisig(wrapper: Wrapper, k1: u8, n1: u8, k2: u8, n2: u8, older1: u32, older2: u32, after_height: u32) -> Result<PathList, ComposeError>` | k1-of-n1 after `older1`; a recovery quorum k2-of-n2 (distinct keys) that is NO HARDER to satisfy than the primary (`k2 <= k1`; `n2` is free, since more keys at the same threshold only widen the ways to spend) after `older2 > older1`; one final key after `after_height`. | `compose/presets.rs::decaying_multisig` |

### V.1.3.26 `coordinator`\index{md\_codec::coordinator}

What wallet coordinators do with a policy, from measured evidence (`coordinator/mod.rs`). The root of the module also re-exports `REGISTRY`, the list of coordinators.

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `CoordinatorId` | `pub struct CoordinatorId(pub &'static str);` | A coordinator's stable identifier (`"liana"`, `"nunchuk"`, `"core"`). | `coordinator/mod.rs::CoordinatorId` |
| `Version` | `pub struct Version(pub &'static str);` | A coordinator version as its APPLICATION displays it (design §3). | `coordinator/mod.rs::Version` |
| `Span` | `pub struct Span { pub since: Version, pub until: Version }` | A closed run of VERIFIED versions (design §1 (e)). | `coordinator/mod.rs::Span` |
| `Form` | `pub enum Form { Multipath, Chain0, Chain1 }` | Which spelling of a descriptor a measurement was taken on. | `coordinator/mod.rs::Form` |
| `Form::as_str` | `fn as_str(self) -> &'static str` | The spelling used in notices and in the vendored evidence. | `coordinator/mod.rs::Form::as_str` |
| `RendererId` | `pub struct RendererId { pub tool: &'static str, pub version: &'static str, pub form: Form }` | Which tool rendered the descriptor a measurement was taken on (design §1 (d)): provenance on every MEASURED verdict. | `coordinator/mod.rs::RendererId` |
| `MeasuredAt` | `pub struct MeasuredAt(pub &'static str);` | ISO 8601 date a measurement was recorded. | `coordinator/mod.rs::MeasuredAt` |
| `Reason` | `pub struct Reason { pub class: &'static str, pub cite: &'static str }` | A refusal class: the coordinator's own order-of-refusal name, plus the source that establishes it. | `coordinator/mod.rs::Reason` |
| `Description` | `pub struct Description { pub wallet_kind: &'static str, pub threshold: Option<(u8, u8)> }` | The coordinator's OWN reading of an imported policy, as its harness recorded it — never hand-authored (design §2). | `coordinator/mod.rs::Description` |
| `UnprovenReason` | `pub enum UnprovenReason { NoEvidence, KeysAbsent, OutsideEveryVerifiedSpan }` | Why a verdict is silent. | `coordinator/mod.rs::UnprovenReason` |
| `Verdict` | `pub enum Verdict { Refuses { reason: Reason, span: Span, renderer: Option<RendererId>, measured_at: Option<MeasuredAt> }, ImportsAltered { as_read: Description, span: Span, renderer: RendererId, measured_at: MeasuredAt }, Imports { span: Span, renderer: RendererId, measured_at: MeasuredAt }, Unproven { reason: UnprovenReason, span: Option<Span> } }` | One coordinator's answer over one span of verified versions. | `coordinator/mod.rs::Verdict` |
| `ReadSet` | `pub struct ReadSet(_);` | Which `Skeleton` fields a clause reads (design §1, `ReadSet`). | `coordinator/mod.rs::ReadSet` |
| `ReadSet::STRUCTURE` | `pub const STRUCTURE: ReadSet` | Root, template, branch structure. | `coordinator/mod.rs::ReadSet::STRUCTURE` |
| `ReadSet::KEY_IDENTITY` | `pub const KEY_IDENTITY: ReadSet` | The partitions, or key material such as `leaf_keys_ascending`. | `coordinator/mod.rs::ReadSet::KEY_IDENTITY` |
| `ReadSet::LOCK_VALUES` | `pub const LOCK_VALUES: ReadSet` | Lock values. | `coordinator/mod.rs::ReadSet::LOCK_VALUES` |
| `ReadSet::DIGESTS` | `pub const DIGESTS: ReadSet` | Hashlock digests. | `coordinator/mod.rs::ReadSet::DIGESTS` |
| `ReadSet::with` | `const fn with(self, other: ReadSet) -> ReadSet` | The union of two sets. | `coordinator/mod.rs::ReadSet::with` |
| `ReadSet::contains` | `const fn contains(self, other: ReadSet) -> bool` | Whether `other` is a subset of `self`. | `coordinator/mod.rs::ReadSet::contains` |
| `Clause` | `pub struct Clause { pub reason: Reason, pub reads: ReadSet, pub fires: fn(&Skeleton) -> bool }` | One refusal clause of a `RuleSet`. | `coordinator/mod.rs::Clause` |
| `FormRefusal` | `pub struct FormRefusal { pub form: Form, pub reason: Reason }` | A refusal that depends on the SPELLING, not the policy. | `coordinator/mod.rs::FormRefusal` |
| `RuleSet` | `pub struct RuleSet { pub span: Span, pub source_verified_at: &'static [&'static str], pub clauses: &'static [Clause], pub form_refusals: &'static [FormRefusal], pub measured_refusals_admitted: bool }` | A coordinator's rules over one span of verified versions. | `coordinator/mod.rs::RuleSet` |
| `Coordinator` | `pub struct Coordinator { pub id: CoordinatorId, pub name: &'static str, pub verified: &'static [&'static str], pub rules: &'static [RuleSet], pub reads_as_built: fn(&Skeleton, &Description) -> bool, pub class_of_message: fn(&str) -> Option<&'static str> }` | One wallet coordinator. | `coordinator/mod.rs::Coordinator` |
| `Coordinator::position` | `fn position(&self, v: &str) -> Option<usize>` | Position of `v` in `Coordinator::verified`. | `coordinator/mod.rs::Coordinator::position` |
| `Coordinator::rule_set_at` | `fn rule_set_at(&self, v: &str) -> Option<&RuleSet>` | The rule set whose span holds verified version `v`. | `coordinator/mod.rs::Coordinator::rule_set_at` |
| `Cell` | `pub struct Cell { pub key: &'static str, pub coordinator: &'static str, pub version: &'static str, pub form: Form, pub outcome: CellOutcome, pub renderer_tool: &'static str, pub renderer_version: &'static str, pub measured_at: &'static str, pub source: &'static str }` | One measured cell of the generated table. | `coordinator/mod.rs::Cell` |
| `CellOutcome` | `pub enum CellOutcome { Imported, ImportedAltered(Description), Refused(&'static str) }` | A measured outcome, as stored. | `coordinator/mod.rs::CellOutcome` |
| `cells` | `fn cells() -> &'static [Cell]` | The measured cells, generated by the `build` module. | `coordinator/mod.rs::cells` |
| `CoordinatorVerdict` | `pub struct CoordinatorVerdict { pub coordinator: &'static Coordinator, pub verdict: Verdict }` | A verdict about one coordinator. | `coordinator/mod.rs::CoordinatorVerdict` |
| `first_refusal` | `fn first_refusal(rs: &RuleSet, s: &Skeleton) -> Option<Reason>` | The first clause of `rs` that fires on `s`. | `coordinator/mod.rs::first_refusal` |
| `verdicts` | `fn verdicts(s: &Skeleton, form: Option<Form>) -> Vec<CoordinatorVerdict>` | Every coordinator's verdict for `s`, one entry per RUN of consecutive verified versions with the same answer. | `coordinator/mod.rs::verdicts` |
| `none_imports` | `fn none_imports(vs: &[CoordinatorVerdict]) -> bool` | Ruling 2's "none" case: every coordinator refuses at every verified version. | `coordinator/mod.rs::none_imports` |
| `describe` | `fn describe(v: &CoordinatorVerdict) -> String` | One line per verdict, version-qualified and dated where measured (design §3 mechanism 1). | `coordinator/mod.rs::describe` |

### V.1.3.27 `coordinator::build`\index{md\_codec::coordinator::build}

Builds the cell table from evidence rows (`coordinator/build.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `EvidenceRow` | `pub struct EvidenceRow { pub id: String, pub coordinator: String, pub version: String, pub library_rev: String, pub renderer_tool: String, pub renderer_version: String, pub form: Form, pub measured_at: String, pub descriptor: String, pub outcome: MeasuredOutcome, pub unkeyable: Option<String> }` | One vendored evidence row, as the harness recorded it. | `coordinator/build.rs::EvidenceRow` |
| `MeasuredOutcome` | `pub enum MeasuredOutcome { Imported(Option<OwnedDescription>), Refused(String) }` | What a harness recorded. | `coordinator/build.rs::MeasuredOutcome` |
| `OwnedDescription` | `pub struct OwnedDescription { pub wallet_kind: String, pub threshold: Option<(u8, u8)> }` | An owned `super::Description`. | `coordinator/build.rs::OwnedDescription` |
| `BuiltOutcome` | `pub enum BuiltOutcome { Imported, ImportedAltered { wallet_kind: String, threshold: Option<(u8, u8)> }, Refused(String) }` | A stored outcome, owned. | `coordinator/build.rs::BuiltOutcome` |
| `BuiltCell` | `pub struct BuiltCell { pub key: String, pub coordinator: String, pub version: String, pub form: Form, pub outcome: BuiltOutcome, pub renderer_tool: String, pub renderer_version: String, pub measured_at: String, pub source: String }` | One cell of the table, owned; `render_table` turns a list of these into `table.rs`. | `coordinator/build.rs::BuiltCell` |
| `Disagreement` | `pub enum Disagreement { D1FalseRefusal { row: String, class: &'static str }, D2MissedRefusal { row: String, message: String }, D3ReasonDrift { row: String, rule: &'static str, evidence: &'static str }, D4Orphan { row: String }, D5EvidenceConflict { rows: (String, String) }, Keying { row: String, detail: String } }` | Why the build failed on one row. | `coordinator/build.rs::Disagreement` |
| `Built` | `pub struct Built { pub cells: Vec<BuiltCell>, pub unkeyable: usize, pub agreed_refusals: usize }` | The build's result: the stored cells, or every disagreement. | `coordinator/build.rs::Built` |
| `build` | `fn build(rows: &[EvidenceRow]) -> Result<Built, Vec<Disagreement>>` | Build the table from `rows`, or report every disagreement. | `coordinator/build.rs::build` |
| `render_table` | `fn render_table(cells: &[BuiltCell], evidence_path: &str) -> String` | Render `cells` as the Rust source of `coordinator/table.rs`. | `coordinator/build.rs::render_table` |

### V.1.3.28 `descriptor_route`\index{md\_codec::descriptor\_route}

Feature `derive`. Rebuilds a `Descriptor` from descriptor text (`descriptor_route.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `RouteError` | `pub enum RouteError { Parse(String), NotMultipath, NotTwoChains(usize), Unsupported(String), KeyWithoutOrigin(u8), NotAnXpub(u8), TooManyKeys, RoundTrip { chain: u32, got: String, want: String }, Canonicalize(String), Skeleton(String) }` | Why descriptor text could not be turned into a `Descriptor` or a key. | `descriptor_route.rs::RouteError` |
| `descriptor_from_text` | `fn descriptor_from_text(text: &str) -> Result<Descriptor, RouteError>` | Parse a MULTIPATH (`/<0;1>/*`) descriptor into a canonical md1 `Descriptor`: split it into its two chains and hand both to `descriptor_from_chains`. | `descriptor_route.rs::descriptor_from_text` |
| `skeleton_key_of_text` | `fn skeleton_key_of_text(text: &str) -> Result<SkeletonKey, RouteError>` | The `SkeletonKey` of a multipath descriptor's text — the one function both the verdict table's generator and `md shape-key --descriptor` call. | `descriptor_route.rs::skeleton_key_of_text` |
| `descriptor_from_chains` | `fn descriptor_from_chains(chain0: &str, chain1: &str) -> Result<Descriptor, RouteError>` | Reconstruct the md1 `Descriptor` from a descriptor's chain-0 and chain-1 texts, self-checking the reconstruction against BOTH before returning, then canonicalizing its placeholder numbering. | `descriptor_route.rs::descriptor_from_chains` |

### V.1.3.29 `nums`\index{md\_codec::nums}

The unspendable internal keys (`nums.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `LIANA_UNSPENDABLE_MARKER` | `pub const LIANA_UNSPENDABLE_MARKER: &str = "UNSPENDABLE(liana)"` | The `@N`-template substitution text for a wire-kind-1 (Liana unspendable) taproot internal key — what a rendered `SkeletonKey` shows in place of an xpub, so an operator reading a plate sees "UNSPENDABLE(liana)" rather than a meaningless key (SPEC §4). | `nums.rs::LIANA_UNSPENDABLE_MARKER` |
| `liana_unspendable_xpub` | `fn liana_unspendable_xpub(leaf_pubkeys: &[[u8; 33]], network: Network) -> Xpub` | Liana's unspendable internal-key xpub (SPEC §2), reproduced from Liana's `src/descriptors/analysis.rs`. | `nums.rs::liana_unspendable_xpub` |

### V.1.3.30 `policy_shape`\index{md\_codec::policy\_shape}

The spend branches of a policy (`policy_shape.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `RootKind` | `pub enum RootKind { Wpkh, Pkh, Sh, Wsh, Tr, ShWpkh }` | The top-level wrapper. | `src/policy_shape.rs::RootKind` |
| `KeyPathKind` | `pub enum KeyPathKind { NotTaproot, Nums, Xpub, LianaUnspendable }` | A taproot internal key. | `src/policy_shape.rs::KeyPathKind` |
| `Lock` | `pub struct Lock { pub kind: LockKind, pub value: u32 }` | One timelock, in wire units. | `src/policy_shape.rs::Lock` |
| `LockKind` | `pub enum LockKind { AfterHeight, AfterTime, OlderBlocks, OlderUnits }` | The operator's lock unit. | `src/policy_shape.rs::LockKind` |
| `AnyOf` | `pub struct AnyOf { pub k: u8, pub n: u8 }` | A `thresh(k, c_1..c_n)` with `1 <= k < n` at a path root, where every child is spelled as ONE allowlisted key check or ONE allowlisted timelock (see `Branch::any_of`). | `src/policy_shape.rs::AnyOf` |
| `Branch` | `#[non_exhaustive] pub struct Branch { pub k: u8, pub n: u8, pub slots: Vec<u8>, pub sorted: bool, pub locks: Vec<Lock>, pub hashlocks: Vec<HashLock>, pub depth: u8, pub any_of: Option<AnyOf> }` | One independently satisfiable spend path: a tapscript leaf, or the whole script for `wsh`/`sh`. | `src/policy_shape.rs::Branch` |
| `Branch::any_of_min_keys` | `fn any_of_min_keys(&self) -> Option<u8>` | For an any-of entry: the fewest keys any satisfying choice needs, `k - min(k, locks.len())`. | `src/policy_shape.rs::Branch::any_of_min_keys` |
| `PolicyShape` | `pub struct PolicyShape { pub complete: bool, pub key_path: KeyPathKind, pub branches: Vec<Branch>, pub tap_depth: u8 }` | Structural summary of one decoded policy. | `src/policy_shape.rs::PolicyShape` |
| `policy_shape` | `fn policy_shape(d: &Descriptor) -> PolicyShape` | Walk a decoded descriptor's tree and summarize its structure. | `src/policy_shape.rs::policy_shape` |
| `policy_type_checks` | `fn policy_type_checks(d: &Descriptor) -> bool` | Whether `d`'s tree is valid miniscript in its script context. | `src/policy_shape.rs::policy_type_checks` |
| `fp_partition` | `fn fp_partition(d: &Descriptor, s: &PolicyShape) -> Vec<Vec<Vec<u8>>>` | Per spend-path fingerprint partition (design §1A) — which of a `Branch`'s slots are known to share a signer, WITHIN that one branch. | `src/policy_shape.rs::fp_partition` |
| `key_partition` | `fn key_partition(d: &Descriptor) -> Vec<Vec<u8>>` | Whole-policy key partition (design §1A) — which slots ANYWHERE in the descriptor, across every spend path, are known to be the same key. | `src/policy_shape.rs::key_partition` |

### V.1.3.31 `render`\index{md\_codec::render}

BIP-388 template text of a descriptor (`render.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `RenderError` | `pub enum RenderError { MalformedTree(String) }` | Error returned by the `descriptor_to_template` renderer. | `render.rs::RenderError` |
| `descriptor_to_template` | `fn descriptor_to_template(d: &Descriptor) -> Result<String, RenderError>` | Render a `Descriptor` back to a BIP 388 template string with `@i` placeholders. | `render.rs::descriptor_to_template` |
| `descriptor_to_abstract_template` | `fn descriptor_to_abstract_template(d: &Descriptor) -> Result<String, RenderError>` | Render with lock values and digests replaced by `kind#class`. | `render.rs::descriptor_to_abstract_template` |

### V.1.3.32 `same_key`\index{md\_codec::same\_key}

Finds two slots that give one key at one address (`same_key.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `Step` | `pub enum Step { Child { number: u32, hardened: bool }, Wildcard { hardened: bool } }` | One derivation step below an extended public key. | `src/same_key.rs::Step` |
| `KeyAtSteps` | `pub struct KeyAtSteps { /* private */ }` | An extended public key and the steps below it. | `src/same_key.rs::KeyAtSteps` |
| `KeyAtSteps::new` | `fn new(payload: [u8; 65], chains: Vec<Vec<Step>>) -> Self` | A key by its chain code and compressed public key (32 and 33 bytes, as an md1 card holds them) and its steps, one list for each chain: `<0;1>/*` is `[[0, *], [1, *]]`. | `src/same_key.rs::KeyAtSteps::new` |
| `KeyAtSteps::on_card` | `fn on_card(payload: [u8; 65], path: &UseSitePath) -> Self` | A key at the steps that a card gives it. | `src/same_key.rs::KeyAtSteps::on_card` |
| `KeyAtSteps::with_own_number` | `fn with_own_number(self, number: u32) -> Self` | Adds the child number that the extended key's own header names. | `src/same_key.rs::KeyAtSteps::with_own_number` |
| `KeyAtSteps::same_key_as` | `fn same_key_as(&self, other: &Self) -> bool` | Whether this key and `other` give one public key at the same chain and the same address index. | `src/same_key.rs::KeyAtSteps::same_key_as` |
| `keys_on_card` | `fn keys_on_card(d: &Descriptor) -> Vec<(u8, KeyAtSteps)>` | The keys of a card by their slots, each at its steps; none for a template. | `src/same_key.rs::keys_on_card` |
| `same_key_slots` | `fn same_key_slots(d: &Descriptor) -> Option<(u8, u8)>` | The first pair of a card's slots that give one public key at the same chain and address index. | `src/same_key.rs::same_key_slots` |

### V.1.3.33 `skeleton`\index{md\_codec::skeleton}

The coordinator-compatibility key of a policy (`skeleton.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `Skeleton` | `pub struct Skeleton { pub root: RootKind, pub inner_wsh: bool, pub template: String, pub shape: PolicyShape, pub fp_partition: Vec<Vec<Vec<u8>>>, pub key_partition: Vec<Vec<u8>>, pub keys_present: bool, pub leaf_keys_ascending: Option<bool> }` | Everything a coordinator-compatibility rule may read about one decoded policy. | `skeleton.rs::Skeleton` |
| `SkeletonError` | `pub enum SkeletonError { IncompleteShape, NotMiniscript, KeysDoNotExpand(Error), Render(RenderError), UnrecognizedRoot(Tag) }` | Why `skeleton` refused to build a `Skeleton`. | `skeleton.rs::SkeletonError` |
| `SkeletonKey` | `pub struct SkeletonKey(_);` | The one canonical serialization of a `Skeleton` — a `String` newtype so a caller cannot accidentally compare it to an unrelated `String` or reconstruct one by hand. | `skeleton.rs::SkeletonKey` |
| `SkeletonKey::as_str` | `fn as_str(&self) -> &str` | Borrow the underlying serialized string. | `skeleton.rs::SkeletonKey::as_str` |
| `skeleton` | `fn skeleton(d: &Descriptor) -> Result<Skeleton, SkeletonError>` | Build the `Skeleton` for a decoded `d`, or refuse. | `skeleton.rs::skeleton` |
| `skeleton_key` | `fn skeleton_key(s: &Skeleton) -> SkeletonKey` | Compute the one canonical `SkeletonKey` serialization for `s`. | `skeleton.rs::skeleton_key` |

### V.1.3.34 `test_vectors`\index{md\_codec::test\_vectors}

The test-vector manifest (`test_vectors.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `Vector` | `#[non_exhaustive] pub struct Vector { pub name: &'static str, pub template: &'static str, pub keys: &'static [(u8, &'static str)], pub fingerprints: &'static [(u8, [u8; 4])], pub force_chunked: bool, pub path: Option<&'static str> }` | One entry of the canonical test-vector corpus. | `test_vectors.rs::Vector` |
| `MANIFEST` | `pub const MANIFEST: &[Vector]` | The canonical 15-entry corpus. | `test_vectors.rs::MANIFEST` |

### V.1.3.35 `tie`\index{md\_codec::tie}

Feature `derive`. The wallet tie that a key card carries (`tie.rs`).

| Item | Signature | Semantics | Source |
|---|---|---|---|
| `compute_wallet_tie` | `fn compute_wallet_tie(d: &Descriptor) -> Result<[u8; 4], Error>` | The tie of the wallet `d`: the same for every way of writing one wallet, and another for a wallet that gives another scriptPubKey anywhere. | `tie.rs::compute_wallet_tie` |

## V.1.4 Error taxonomy

`pub enum Error` from `src/error.rs` — 65 variants, `#[derive(Debug, Error, PartialEq, Eq)]`. Grouped by emit-site cluster.

### Bitstream, header, varint

| Variant | Display | Emitted by | Source |
|---|---|---|---|
| `BitStreamTruncated { requested, available }`\index{Error::BitStreamTruncated} | requested N bits with only M available | `bitstream::BitReader::checked_limit`, `read_bits` | `bitstream.rs::BitReader::read_bits`, `bitstream.rs::BitReader::checked_limit` |
| `WireVersionMismatch { got }`\index{Error::WireVersionMismatch} | wire version field ≠ 1 | `header::Header::read`, `chunk::ChunkHeader::read`, through `header::Header::check_version` | `header.rs::Header::check_version` |
| `MalformedHeader { detail }`\index{Error::MalformedHeader} | header malformed (non-version): a chunk where a card header belongs | `header::Header::read` | `header.rs::Header::read` |
| `VersionDisagrees { outer, inner }`\index{Error::VersionDisagrees} | md1: the strings say version {outer} and their content says version {inner} | `chunk::reassemble_with_opts` | `chunk.rs::reassemble_with_opts` |
| `MalformedPayloadPadding { bits }`\index{Error::MalformedPayloadPadding} | malformed payload padding: {bits} trailing pad bit(s) were not all zero | `tlv::reject_non_zero_pad` | `tlv.rs::reject_non_zero_pad` |
| `VarintOverflow { value }`\index{Error::VarintOverflow} | LP4-ext value > `2^29 − 1` | `varint::write_varint`, `to_miniscript::assemble_origin_and_xkey` | `varint.rs::write_varint`, `to_miniscript.rs::assemble_origin_and_xkey` |

### Path-decl + use-site

| Variant | Display | Emitted by | Source |
|---|---|---|---|
| `PathDepthExceeded { got, max }`\index{Error::PathDepthExceeded} | path depth > `MAX_PATH_COMPONENTS = 15` | `origin_path::OriginPath::write`, `to_miniscript::assemble_origin_and_xkey` | `origin_path.rs::OriginPath::write`, `to_miniscript.rs::assemble_origin_and_xkey` |
| `KeyCountOutOfRange { n }`\index{Error::KeyCountOutOfRange} | `n` outside `1..=32` | `origin_path::PathDecl::write` | `origin_path.rs::PathDecl::write` |
| `DivergentPathCountMismatch { n, got }`\index{Error::DivergentPathCountMismatch} | divergent path count ≠ key count | `origin_path::PathDecl::write`, `canonicalize::expand_per_at_n`, `canonicalize::canonicalize_placeholder_indices` | `origin_path.rs::PathDecl::write`, `canonicalize.rs::expand_per_at_n`, `canonicalize.rs::canonicalize_placeholder_indices` |
| `AltCountOutOfRange { got }`\index{Error::AltCountOutOfRange} | multipath alt count ∉ `2..=9` | `use_site_path::UseSitePath::write` | `use_site_path.rs::UseSitePath::write` |
| `EmptyOriginOverride { idx }`\index{Error::EmptyOriginOverride} | origin-path override for @{idx} is present but empty (zero components) | `canonicalize::expand_per_at_n`, `validate::validate_no_empty_origin_overrides` | `canonicalize.rs::expand_per_at_n`, `validate.rs::validate_no_empty_origin_overrides` |
| `MultisigKeyCount { keys, max }`\index{Error::MultisigKeyCount} | a multisig of {keys} keys is too many for this script (at most {max}): money sent to it can never be spent | `validate::validate_multisig_key_count` | `validate.rs::validate_multisig_key_count` |
| `RelativeTimelockTruncated { written, enforced, units }`\index{Error::RelativeTimelockTruncated} | older({written}) is not what consensus enforces: BIP-68 reads only the low 16 bits (and bit 22 for units), so this locks for {enforced} {units}, not {written} | `validate::walk_older` | `validate.rs::walk_older` |

### Tag + tree

| Variant | Display | Emitted by | Source |
|---|---|---|---|
| `TagOutOfRange { primary }`\index{Error::TagOutOfRange} | reserved/extension tag (`0x24..=0x3E`, or `0x3F + sub`) | `tag::Tag::read` | `tag.rs::Tag::read` |
| `ThresholdOutOfRange { k }`\index{Error::ThresholdOutOfRange} | threshold `k` outside `1..=32` | `tree::write_node` | `tree.rs::write_node` |
| `ChildCountOutOfRange { count }`\index{Error::ChildCountOutOfRange} | child count outside `1..=32` | `tree::write_node` | `tree.rs::write_node` |
| `KGreaterThanN { k, n }`\index{Error::KGreaterThanN} | `k > n` in k-of-n | `tree::write_node` and the decode path | `tree.rs::write_node`, `tree.rs::read_node_with_depth` |
| `DecodeRecursionDepthExceeded { depth, max }`\index{Error::DecodeRecursionDepthExceeded} | `read_node` recursion > `MAX_DECODE_DEPTH = 128` | `tree::read_node_with_depth` | `tree.rs::read_node_with_depth` |
| `NotMiniscript { reason }`\index{Error::NotMiniscript} | the policy fails the miniscript type check: {reason} | `authoring::encode_payload`, `encode::encode_payload_inner`, `skeleton::skeleton` | `src/authoring.rs::encode_payload`, `encode.rs::encode_payload_inner`, `skeleton.rs::skeleton` |
| `UnspendableWithSortedMultiA`\index{Error::UnspendableWithSortedMultiA} | wire kind 1 (Liana unspendable internal key) with a sortedmulti_a leaf is refused: a correct implementation hashes the leaves' unsorted, wire-order pubkeys (SPEC §2), and a sortedmulti_a leaf is exactly the shape a sorting port error would silently diverge on | `validate::validate_unspendable_shape` | `validate.rs::validate_unspendable_shape` |
| `UnspendableUseSiteNotCanonical { idx }`\index{Error::UnspendableUseSiteNotCanonical} | wire kind 1 (Liana unspendable internal key) requires the canonical <0;1>/* use-site path; Liana pairs multipath alternatives positionally, so any other use-site derives a different wallet than the one this card's addresses would show | `validate::validate_unspendable_shape` | `validate.rs::validate_unspendable_shape` |
| `UnspendableNotRootTr`\index{Error::UnspendableNotRootTr} | wire kind 1 (Liana unspendable internal key) is only meaningful on the descriptor's root tr(); found nested under an outer wrapper, where it has no meaning | `validate::reject_nested_unspendable` | `validate.rs::reject_nested_unspendable` |

### TLV section

| Variant | Display | Emitted by | Source |
|---|---|---|---|
| `TlvOrderingViolation { prev, current }`\index{Error::TlvOrderingViolation} | TLV tag not ascending | `tlv::TlvSection::write`, `tlv::TlvSection::read` | `tlv.rs::TlvSection::write`, `tlv.rs::TlvSection::read_fields` |
| `PlaceholderIndexOutOfRange { idx, n }`\index{Error::PlaceholderIndexOutOfRange} | TLV placeholder idx ≥ n | `tlv` reads, `canonicalize`, `validate` | `tlv.rs::read_sparse_tlv_idx`, `canonicalize.rs::check_placeholder_bounds`, `validate.rs::walk_for_placeholders` |
| `OverrideOrderViolation { prev, current }`\index{Error::OverrideOrderViolation} | per-`@N` overrides not strictly ascending | `tlv::write`, `tlv::read`, `canonicalize` | `tlv.rs::TlvSection::write`, `tlv.rs::read_sparse_tlv_idx`, `canonicalize.rs::canonicalize_placeholder_indices` |
| `EmptyTlvEntry { tag }`\index{Error::EmptyTlvEntry} | TLV entry has zero entries (encoder must omit) | `tlv::write`, `tlv::read` | `tlv.rs::TlvSection::write`, `tlv.rs::TlvSection::read_fields` |
| `TlvLengthExceedsRemaining { length, remaining }`\index{Error::TlvLengthExceedsRemaining} | declared length > bits available | `tlv::read` | `tlv.rs::TlvSection::read_fields` |
| `UnknownTlv { tag }`\index{Error::UnknownTlv} | md1 field 0x{tag} is not one this release reads | `decode::decode_payload_with_opts`, `encode::refuse_unknown_field` | `decode.rs::decode_payload_with_opts`, `encode.rs::refuse_unknown_field` |
| `TlvUnknownTagOutOfRange { tag }`\index{Error::TlvUnknownTagOutOfRange} | TLV tag 0x{tag} can not stand for an unknown field: this release reads it, or it is above 0x1f | `tlv::write` | `tlv.rs::write` |

### Canonicality + placeholder usage

| Variant | Display | Emitted by | Source |
|---|---|---|---|
| `PlaceholderNotReferenced { idx, n }`\index{Error::PlaceholderNotReferenced} | placeholder `@i` not referenced | `canonicalize`, `validate::validate_placeholder_usage` | `canonicalize.rs::canonicalize_placeholder_indices`, `validate.rs::validate_placeholder_usage` |
| `PlaceholderFirstOccurrenceOutOfOrder { expected_first, got_first }`\index{Error::PlaceholderFirstOccurrenceOutOfOrder} | first-occurrence ordering broken | `validate::validate_placeholder_usage` | `validate.rs::validate_placeholder_usage` |
| `MultipathAltCountMismatch { expected, got }`\index{Error::MultipathAltCountMismatch} | multipath alt-count disagreement | `validate::validate_multipath_consistency` | `validate.rs::validate_multipath_consistency` |
| `ForbiddenTapTreeLeaf { tag }`\index{Error::ForbiddenTapTreeLeaf} | forbidden tag at tap-script-tree leaf | `validate::walk_tap_tree_leaves` | `validate.rs::walk_tap_tree_leaves` |
| `OperatorContextViolation { tag, context }`\index{Error::OperatorContextViolation} | operator in forbidden context | `decode::decode_payload` (top-level allow-list), `validate::validate_tap_tree_placement` | `decode.rs::decode_payload_with_opts`, `validate.rs::walk_tap_tree_placement` |
| `NUMSSentinelConflict`\index{Error::NUMSSentinelConflict} | `is_nums=false` with `key_index` out of range | `validate::walk_for_placeholders`, `canonicalize::check_placeholder_bounds` | `validate.rs::walk_for_placeholders`, `canonicalize.rs::check_placeholder_bounds` |
| `MissingExplicitOrigin { idx }`\index{Error::MissingExplicitOrigin} | non-canonical wrapper without explicit origin for `@idx` | `canonicalize::expand_per_at_n`, `validate::validate_explicit_origin_required` | `canonicalize.rs::expand_per_at_n`, `validate.rs::validate_explicit_origin_required` |
| `InvalidPresenceByte { reserved_bits }`\index{Error::InvalidPresenceByte} | `WalletPolicyId` presence byte has non-zero reserved bits 2..7 | `identity::validate_presence_byte` | `identity.rs::validate_presence_byte` |
| `InvalidXpubBytes { idx }`\index{Error::InvalidXpubBytes} | Pubkeys TLV's 33-byte pubkey is not a valid secp256k1 point | `validate::validate_xpub_bytes`, `derive::xpub_from_tlv_bytes` | `validate.rs::validate_xpub_bytes`, `derive.rs::xpub_from_tlv_bytes` |
| `BaselineUseSiteOverride { idx }`\index{Error::BaselineUseSiteOverride} | use-site override keyed on baseline @{idx}; @0 cannot be overridden | `validate::validate_use_site_overrides_canonical` | `validate.rs::validate_use_site_overrides_canonical` |
| `RedundantUseSiteOverride { idx }`\index{Error::RedundantUseSiteOverride} | redundant use-site override for @{idx}; equals the baseline use-site path | `validate::validate_use_site_overrides_canonical` | `validate.rs::validate_use_site_overrides_canonical` |
| `DuplicateKeySlots { a, b, n }`\index{Error::DuplicateKeySlots} | @{a} and @{b} give the same key at the same address: this policy names {n} cosigners but one of them holds two of the seats | `validate::validate_no_duplicate_key_slots` | `validate.rs::validate_no_duplicate_key_slots` |
| `OriginKeyContradiction { a, b, fingerprint, path }`\index{Error::OriginKeyContradiction} | @{a} and @{b} declare the same key origin ([{fingerprint}/{path}]) but different xpubs; one origin identifies exactly one key, so this card describes a wallet that cannot exist | `validate::validate_origin_key_consistency` | `validate.rs::validate_origin_key_consistency` |

### Chunking

| Variant | Display | Emitted by | Source |
|---|---|---|---|
| `ChunkCountOutOfRange { count }`\index{Error::ChunkCountOutOfRange} | chunk count ∉ `1..=64` | `chunk::ChunkHeader::write` | `chunk.rs::ChunkHeader::write` |
| `ChunkIndexOutOfRange { index, count }`\index{Error::ChunkIndexOutOfRange} | chunk index ≥ count | `chunk::ChunkHeader::write` | `chunk.rs::ChunkHeader::write` |
| `ChunkSetIdOutOfRange { id }`\index{Error::ChunkSetIdOutOfRange} | chunk-set-id > 20 bits | `chunk::ChunkHeader::write` | `chunk.rs::ChunkHeader::write` |
| `ChunkHeaderChunkedFlagMissing`\index{Error::ChunkHeaderChunkedFlagMissing} | chunked-flag bit not set | `chunk::ChunkHeader::read` | `chunk.rs::ChunkHeader::read` |
| `ChunkCountExceedsMax { needed }`\index{Error::ChunkCountExceedsMax} | encoding needs > 64 chunks | `chunk::split` | `chunk.rs::split_with` |
| `ChunkSetEmpty`\index{Error::ChunkSetEmpty} | no strings provided to reassemble | `chunk::reassemble`, `correct_chunks`, `decode_with_correction` | `chunk.rs::reassemble_with_opts` |
| `ChunkSetInconsistent`\index{Error::ChunkSetInconsistent} | chunks disagree on version / chunk-set-id / count | `chunk::reassemble` | `chunk.rs::reassemble_with_opts` |
| `ChunkSetIncomplete { got, expected }`\index{Error::ChunkSetIncomplete} | fewer chunks than expected | `chunk::reassemble` | `chunk.rs::reassemble_with_opts` |
| `ChunkIndexGap { expected, got }`\index{Error::ChunkIndexGap} | gap in chunk index sequence | `chunk::reassemble` | `chunk.rs::reassemble_with_opts` |
| `ChunkSetIdMismatch { expected, derived }`\index{Error::ChunkSetIdMismatch} | reassembled-then-derived id ≠ headers' id | `chunk::reassemble` | `chunk.rs::reassemble_with_opts` |
| `TooManyErrors { chunk_index, bound }`\index{Error::TooManyErrors} | chunk {chunk_index} exceeds the BCH correction capacity of t=4 substitution errors; uncorrectable | `chunk::correct_chunks` | `chunk.rs::correct_chunks` |
| `ChunkSymbolCountOutOfRange { chunk_index, symbols, max }`\index{Error::ChunkSymbolCountOutOfRange} | chunk {chunk_index} has {symbols} symbols; the codex32 regular code caps a string at {max} | `chunk::correct_chunks` | `chunk.rs::correct_chunks` |

### Codex32 envelope

| Variant | Display | Emitted by | Source |
|---|---|---|---|
| `Codex32DecodeError(String)`\index{Error::Codex32DecodeError} | codex32 decode failure (HRP, alphabet, BCH) | `codex32::unwrap_string`, `chunk::correct_chunks` | `codex32.rs::unwrap_string`, `chunk.rs::parse_chunk_symbols` |
| `Codex32EncodeError(String)`\index{Error::Codex32EncodeError} | codex32 encode failure | **declared but never constructed** — see §V.1.7 | `error.rs::Error::Codex32EncodeError` |
| `PayloadTooLongForSingleString { data_symbols, max }`\index{Error::PayloadTooLongForSingleString} | payload is {data_symbols} data symbols; the codex32 regular code caps single strings at {max} (use chunked encoding / --force-chunked) | `codex32::wrap_payload` | `codex32.rs::wrap_payload` |
| `StringSymbolCountOutOfRange { symbols, max }`\index{Error::StringSymbolCountOutOfRange} | string has {symbols} symbols; the codex32 regular code caps a string at {max} | `codex32::unwrap_string` | `codex32.rs::unwrap_string` |

### Address derivation (feature `derive`)

| Variant | Display | Emitted by | Source |
|---|---|---|---|
| `MissingPubkey { idx }`\index{Error::MissingPubkey} | derivation lacks xpub for `@idx` | `to_miniscript::assemble_origin_and_xkey` | `to_miniscript.rs::assemble_origin_and_xkey` |
| `ChainIndexOutOfRange { chain, alt_count }`\index{Error::ChainIndexOutOfRange} | `chain` param out of multipath range | `derive::derive_address`, `to_miniscript::check_chain_in_range` | `to_miniscript.rs::check_chain_in_range` |
| `HardenedPublicDerivation`\index{Error::HardenedPublicDerivation} | use-site path requires hardened derivation (BIP-32 forbids) | `derive::derive_address`, `encode::encode_payload`, `to_miniscript::use_site_to_derivation_path` | `derive.rs::Descriptor::derive_address`, `encode.rs::encode_payload_inner`, `to_miniscript.rs::use_site_to_derivation_path` |
| `AddressDerivationFailed { detail }`\index{Error::AddressDerivationFailed} | miniscript-layer failure or converter mismatch | `derive::derive_address`, `to_miniscript::failed` helper | `descriptor-mnemonic/crates/md-codec/src/derive.rs::Descriptor::derive_address`, `to_miniscript.rs::failed` |
| `WalletTieKeysMissing { idx }`\index{Error::WalletTieKeysMissing} | no key for @{idx}, so the wallet has no name yet: it needs every key | `tie::account_keys` | `tie.rs::account_keys` |
| `WalletTieNoAddress`\index{Error::WalletTieNoAddress} | this wallet's first address cannot be worked out from public keys, so no card can name it | `tie::preimage`, `tie::script_pubkey`, `tie::sort_at_index_one`, `tie::no_address` | `tie.rs::preimage`, `tie.rs::script_pubkey`, `tie.rs::sort_at_index_one`, `tie.rs::no_address` |
| `NetworkRequiredForUnspendable`\index{Error::NetworkRequiredForUnspendable} | a wire-kind-1 (Liana unspendable) internal key needs a network to render its derived xpub prefix; call the _with_network entry point instead of guessing mainnet | `to_miniscript::to_miniscript_descriptor`, `to_miniscript::to_miniscript_descriptor_multipath` | `to_miniscript.rs::to_miniscript_descriptor`, `to_miniscript.rs::to_miniscript_descriptor_multipath` |

(Variant count = 65.)

## V.1.5 Integration patterns

### V.1.5.1 Encoder pipeline

Policy → AST → bytecode → wrapped card string. Caller assembles a `Descriptor`, hands it to `encode_md1_string`:

- Build `Descriptor { n, path_decl, use_site_path, tree, tlv }` (or obtain one from a higher layer such as `mnemonic-toolkit`).
- Call `encode_md1_string(&d)`. Internally:
  1. `encode_payload(&d)` refuses unknown TLVs, clones `d`, runs `canonicalize_placeholder_indices`, then runs `validate_placeholder_usage`, `validate_multipath_consistency`, `validate_tap_script_tree`, `validate_tap_tree_placement`, `validate_origin_key_consistency`, `validate_no_duplicate_key_slots` and `validate_unspendable_shape`.
  2. Bit-packs header, path-decl, use-site-path, tree, TLVs via the `bitstream::BitWriter`.
     It then decodes the result again, checks that the policy passes the miniscript type check, and refuses a hardened use-site path in a wallet policy.
  3. Calls `codex32::wrap_payload(bytes, total_bits)` to attach HRP `md`, separator `1`, and the 13-symbol BCH checksum.
- For a payload that does not fit one string (more than 400 bits, `PayloadTooLongForSingleString`), use `split(&d)` instead — it produces N chunked-card strings, each with a 38-bit `ChunkHeader` and at most `SINGLE_STRING_PAYLOAD_BIT_LIMIT = 320` payload bits.

Worked invocation:

```rust
use md_codec::{Descriptor, Error, encode_md1_string, split};
match encode_md1_string(&d) {
    Ok(card) => println!("{}", card),
    // Chunk when needed:
    Err(Error::PayloadTooLongForSingleString { .. }) => {
        let cards = split(&d)?;
        for (i, c) in cards.iter().enumerate() { println!("chunk {}: {}", i, c); }
    }
    Err(e) => return Err(e.into()),
}
```

### V.1.5.2 Decoder pipeline

Card string → bytes → AST → optional address.

- `decode_md1_string(s)` is the one-shot entry point: it calls `unwrap_string` then `decode_payload`.
- `decode_payload` refuses unknown TLVs and runs the top-level wrapper allow-list `{Sh, Wsh, Wpkh, Pkh, Tr}` (`OperatorContextViolation { context: TopLevel }`), then `validate_placeholder_usage`, `validate_multipath_consistency`, `validate_use_site_overrides_canonical`, `validate_tap_script_tree`, `validate_tap_tree_placement`, `validate_multisig_key_count`, `validate_no_empty_origin_overrides`, `validate_explicit_origin_required` and `validate_xpub_bytes`.
- For chunked input, collect N card strings and call `reassemble(&[&str])`. Reassembly re-runs `decode_payload` after concatenating per-chunk fragment bits, and re-derives `Md1EncodingId` to verify the wire-carried `chunk_set_id` agrees.
- For address derivation, call `d.derive_address(chain, index, network)` (feature `derive`). The returned `Address<NetworkUnchecked>` must be `.assume_checked()`-ed or `.require_network(...)`-ed before use.

Worked invocation:

```rust
use bitcoin::Network;
use md_codec::{decode_md1_string, reassemble};

// Single string:
let d = decode_md1_string(card_str)?;

// Chunked:
let d = reassemble(&[chunk0, chunk1, chunk2])?;

// Address (feature `derive`):
let addr = d.derive_address(0, 7, Network::Bitcoin)?.assume_checked();
```

### V.1.5.3 Chunked reassembly

`split` produces a deterministic per-`Descriptor` set of chunk strings. Each chunk carries its own BCH checksum, so per-chunk damage is locally detectable. The `chunk_set_id` shared across chunks binds them to one parent `Md1EncodingId`:

- `derive_chunk_set_id(&id) -> u32` returns the top 20 bits (MSB-first) of the 128-bit id.
- `reassemble` rejects mixed-bundle inputs via `ChunkSetInconsistent` (header fields disagree) or `ChunkSetIdMismatch` (header id ≠ derived id from reassembled bytecode).

```rust
use md_codec::{derive_chunk_set_id, compute_md1_encoding_id};
let id = compute_md1_encoding_id(&d)?;
let stub = derive_chunk_set_id(&id);
// stub will appear in every chunk header for this encoding
```

## V.1.6 Versioning and MSRV

- Crate version: **0.56.0** (tag `md-codec-v0.56.0`).
- Rust edition: **2024** (inherited from workspace `Cargo.toml`).
- MSRV: **1.85** (`rust-version` inherited from workspace).
- License: MIT OR Unlicense.
- Public semver promise: **none**. Pre-1.0 reference implementation; any 0.X bump may break. Future bumps may rename / drop variants or types as the wire format evolves. The toolkit takes the crate by git revision, with the workspace's `miniscript` pin.

## V.1.7 Notes for advanced users

- **One declared-but-unconstructed error variant.** `Error::Codex32EncodeError` (`error.rs::Error::Codex32EncodeError`) has no construction site in `crates/md-codec/src/`. Callers should not write `match` arms that assume it is emitted in practice.
- **`Body::MultiKeys` carries `Vec<u8>` (NOT `Vec<Node>`).** Distinct from `Body::Variable` and `Body::Children`. Walkers that recurse on every body indiscriminately will mis-walk multi-family. See §II.1 §"Body shapes".
- **`Phrase::from_id_bytes` cannot fail.** Internal `bip39::Mnemonic::from_entropy(id).expect(...)` cannot panic on 128-bit entropy; the `Result<Self, Error>` signature is API-uniform shape only. Treat it as effectively infallible.
- **`Descriptor::derive_address` returns `Address<NetworkUnchecked>`.** Callers must `.assume_checked()` or `.require_network(network)` before publishing or comparing. This is the rust-bitcoin 0.32 idiom for separating untrusted parsing from trusted use.
- **`encode_payload` self-canonicalises; `expand_per_at_n` does not.** Encoders never need to canonicalise their input first; `expand_per_at_n` callers do (or must consume a decoder output, which is canonical by construction).
- **`compute_wallet_policy_id` also self-canonicalises** (`identity.rs::compute_wallet_policy_id`). Same convention as `encode_payload`.
- **`MAX_DECODE_DEPTH = 128`** is anti-DoS hardening, not spec-mandated. Numerical coincidence with BIP-341 `TAPROOT_CONTROL_MAX_NODE_COUNT` is incidental; the cap applies generically across all recursive tags.
- **Unknown TLVs are refused.** `decode_payload` returns `Error::UnknownTlv` unless `DecodeOpts::allow_unknown_fields` is set, and the public encoders refuse to write `TlvSection::unknown`.
- **No foreign-type re-exports.** Public signatures reference `bitcoin::*` and `miniscript::*` directly. Consumers add those crates to their own `Cargo.toml`.

## Cross-references

- §II.1 — md1 wire format (the bit-level layout these APIs encode).
- §III.1 — descriptor → miniscript → address (the three-tier derivation walk that `derive_address` performs).
- §III.2 — shape coverage (every BIP-388-parseable shape via the AST converter).
- §IV.1 — bundle anatomy (where `md-codec`'s output sits in a three-card bundle).
- Worked example: `cargo run --quiet --manifest-path docs/technical-manual/examples/Cargo.toml --example md-codec-api-roundtrip` — source at `docs/technical-manual/examples/examples/md-codec-api-roundtrip.rs`; transcript pair at `docs/technical-manual/transcripts/md-codec-api-roundtrip.{cmd,out}`.

<!-- cspell-additions: (none — every new term is taken from the existing manual or harvest doc-comments; the harvest's review-cycle gate guarantees vocabulary alignment) -->
