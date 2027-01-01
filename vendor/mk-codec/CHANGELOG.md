# Changelog — `mk-codec`

All notable changes to the `mk-codec` crate.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html)
(pre-1.0: a minor bump may break).

**This file starts at 0.5.0.** The frozen root [changelog](../../CHANGELOG.md)
covers 0.1.0 through 0.2.2, 0.4.1 and 0.4.2. For 0.3.0, 0.3.1 and 0.4.0
there is no entry. See `git tag --list` and `git log --oneline mk-codec-v0.4.2`.

## [Unreleased]

## [0.10.0] — 2026-12-31

### Changed (wire format)

- A path of BIP 44, 48, 49, 84, 86, 87 or Refugium at any account number can be written in a short form: one byte for taproot multisig at account 0, the 32 Refugium seats of round 0 and the bg002h templates at account 0, else an indicator and the account number. Every card made before reads as before. Older releases refuse a card in the short form (`InvalidPathIndicator`).
- **A path of the standard table has one form.** A path of the standard table that is written out, and a component that is not in its shortest LEB128, are refused (`Error::InvalidPathComponent`). Every card this crate writes reads as before.
- **A card that breaks a key rule at depth 0 or 1 is refused by `decode`** with the error that `encode` gives (`Error::MasterParentFingerprintNonzero`, `Error::MasterFingerprintMismatch`, `Error::OriginParentFingerprintMismatch`). No encoder of version 1 writes one.
- **A string of a chunked card that carries no content is refused** (`Error::ChunkedHeaderMalformed`). Any other division of a card into strings is read.

### Changed (public API)

- New `Error::name()`: the name of the variant, for a machine-readable output.
- `Error::InvalidChar` counts the position from 1 after `mk1` and shows a control character as its code. `Error::XpubOriginPathMismatch` says the depth and the last step of the key and of the path in words.
- `KeyCard::canonical_payload_bytes` applies every rule of `encode`.
- New `KeyCard::short_path`: `decode` sets it, `encode` writes the short form when it is true and gives the new `Error::NoShortPath` for a path that has none. `KeyCard::new` leaves it `false`.
- New in `bytecode`: `encode_short_path`, `is_short_indicator`, `lookup_short_indicator` and the table `ACCOUNT_PATHS`. `STANDARD_PATHS` keeps its 14 rows.
- `GENERATOR_FAMILY` and the token of both corpora are `mk-codec 0.10`; 0.6 to 0.8 name corpora or releases of version 0. Every vector has `expected_error_name` (null in a good one); new N27 to N33 (a table path written out, a needless LEB128 byte, a string without content, the three key rules, a needless zero symbol). New V22 to V27 (cards in the short form, and in V26 the key of V22 with its path written out) and N34 to N39 (what a reader refuses in it).

## [0.9.0] — 2026-12-26

**Breaking: `mk1` is at version 1. Cards of version 0 are refused by number and must be made again.**

### Changed (wire format)

- **A card names its wallets by wallet ties, or names none.** The content header is `[version:5][fingerprint:1][tie:1][reserved:1]`. With the tie bit set, a count byte (1 to 255) and that many 4-byte ties follow in strictly ascending order; without it, neither is there, and the card is 5 bytes shorter than one with a tie. The version-0 policy id stubs are gone.

### Changed (public API)

- `KeyCard::policy_id_stubs` is `KeyCard::wallet_ties`; an empty list makes an untied card. `encode` sorts the ties, drops a repeated one, and refuses more than 255 (`Error::TooManyWalletTies`).
- `Error::InvalidPolicyIdStubCount` is replaced by `Error::WalletTieCountZero`; new `Error::WalletTiesNotAscending`.
- New constants `WIRE_VERSION` (1) and `WALLET_TIE_BYTES` (4). `POLICY_ID_STUB_BYTES` and `string_layer::header::VERSION_V0_1` are gone.
- Test vectors: every string is made again. `_stub_` in the vector names is `_tie_`, the input field is `wallet_ties`; new V20 and V21 (untied), N25 and N26 (order of the ties); N12 is a card of version 0, N14 a tie count of 0, N24 a content version 2.

## [0.8.0] — 2026-12-23

### Changed (public API)

- **One version rule** (`SPEC_versioning_v0_1`): the version of every string is judged after the checksum and before the chunk flag and fields; the version in the content must be the version on the strings (new `Error::VersionDisagrees { outer, inner }`). The content header byte is `[version:5][fingerprint:1][reserved:2]`; a version-0 card is written byte for byte as before. New texts for `Error::UnsupportedVersion`, `Error::UnsupportedCardType` and `Error::ReservedBitsSet`.
- Test vectors: N12 is now a string header with version 1, N13 sets reserved bit 1, and N24 is a content version that differs from the strings'.

## [0.7.0] — 2026-12-14

Next release: 0.7.0 (`Cargo.toml` says 0.7.0 on this branch; no tag yet).

**SemVer-minor, breaking for callers of `bytecode::encode_path`: it now returns a `Result`. Card bytes are unchanged.**

### Changed

- **`mk_codec::bytecode::encode_path` returns `Result<Vec<u8>>`** (it returned `Vec<u8>`). It refuses a path of more than ten components with `Error::PathTooDeep` (the count is saturated at 255 in the error, so a 256-component path no longer wraps to zero) and a component index of 2^31 or more with `Error::InvalidPathComponent`, the same checks the card writer makes. Valid paths encode to the same bytes as before. No first-party caller outside this crate. Migration: `encode_path(&path)?`.
- `reassemble_from_chunks` refuses a fragment whose header version is not the supported one with `Error::UnsupportedVersion`, for every fragment (it used to read the version from the first only).
- `encode_5bit_to_string` refuses a symbol of 32 or more with the new `Error::InvalidSymbol { position }` instead of checksumming it.

### Added

- `Error::InvalidSymbol { position }` (the position only; the data is never echoed).

## [0.6.0] — 2026-11-30

`Cargo.toml` already says 0.6.0 for these changes; no `mk-codec-v0.6.0` tag
exists yet (the newest is `mk-codec-v0.5.1`).

**SemVer-minor: `encode` refuses cards it used to mint (BIP 32 invalid depth-0 keys, a depth-1 origin fingerprint that is not the parent fingerprint, out-of-range path indices). Wire layout unchanged; decoding unchanged.**

### Added

- `KeyCard::validate`
- `Error::MasterParentFingerprintNonzero`
- `Error::MasterFingerprintMismatch`
- `Error::OriginParentFingerprintMismatch`

### Changed

- **`encode` refuses an origin-path component whose index is 2^31 or more**, in either form, with `Error::InvalidPathComponent` (`component <n> index <i> is out of the BIP 32 range 0..2^31`). Before, it wrote the index with bit 31 set and the card decoded to a different path.
- **`encode` refuses a depth-0 key whose parent fingerprint is not 00000000** with `Error::MasterParentFingerprintNonzero` (BIP 32 test vector 5).
- **`encode` refuses a depth-0 card whose origin fingerprint is not the key's own** with `Error::MasterFingerprintMismatch`. A key with an all-zero chain code may carry 00000000 instead.
- **`encode` refuses a depth-1 card whose origin fingerprint is not the xpub's parent fingerprint** with `Error::OriginParentFingerprintMismatch`.
- `canonical_payload_bytes` keeps accepting a decoded legacy card.
- `GENERATOR_FAMILY` is `mk-codec 0.6`; V19 is regenerated as a valid master; both corpus SHAs are re-pinned.

### Fixed

- **`gen_mk_vectors` (maintainer tool, feature `gen-vectors`) no longer overwrites its own output and reports it as written.** An `--output` named `csid_ext_v0.1.json` is refused before anything is written (exit 64); an `--output` that is the same file as the `csid_ext_v0.1.json` beside it (a hard or symbolic link) now ends with an error and exit 1 instead of exit 0. Both `wrote` lines print only after both files are written and the vectors file reads back as written (bh-mk-I16).

### Compatibility

- Decoders: unaffected. A card minted before 0.6.0 that breaks one of the three
  key-origin rules still decodes, and \`KeyCard::validate\` reports it.
- "`mnemonic-toolkit`: its WIF cards (all-zero chain code, origin fingerprint 00000000) stay valid."

## [0.5.1] — 2026-11-04

### Added

- **`mk_codec::test_vectors::csid_ext`**, with `pub const CSID_EXT_JSON`: the
  `chunk_set_id` extension vector corpus (`csid_ext_v0.1.json`), a file distinct
  from `v0.1.json` (which is byte-unchanged). Purely additive; regenerated by
  `gen_mk_vectors`, with its own pinned SHA-256 in `tests/csid_ext_vectors.rs`.

### Fixed

- **The encoder now refuses an origin path deeper than `MAX_PATH_COMPONENTS`
  with `Error::PathTooDeep`.** Before, `encode_bytecode` wrote the component
  count unchecked and could mint a card that this crate's own decoder refuses.
  The reported count saturates at 255 rather than wrapping.
- **`decode_string` lowercases ASCII only and refuses a non-ASCII data part**
  (mk bug-hunt, `design/FIX_bughunt_mk.md`) with `Error::InvalidChar`, instead of applying Unicode
  lowercasing to the input.
- Doc fix: the `encode()` documentation now says the multi-chunk
  `chunk_set_id` is derived from the payload (as of 0.5.0), not drawn from the
  CSPRNG.

## [0.5.0] — 2026-08-19

### Changed — BREAKING

- **`chunk_set_id` is now DERIVED from the payload, not drawn from entropy.**
  It is the top 20 bits of `SHA-256(canonical_bytecode)`, MSB-first — the hash
  the chunk layer already computes for its cross-chunk integrity suffix, so the
  derivation costs nothing.

  `encode()` previously drew a fresh 20-bit id from the OS CSPRNG on every
  call, so **encoding the same card twice emitted two different cards on the
  wire** (measured 2026-08-14: three `mk encode` runs on identical inputs, three
  different strings).

  SPEC §2.5 already forbade this — it required an encoder to "reuse the same
  value for all subsequent re-encodings of the same card", and a *stateless*
  encoder cannot honour that by drawing entropy per call, having nowhere to keep
  the value chosen at first encoding. **So this is a conformance fix rather than
  a wire-format change:** the format always meant this; the reference
  implementation did not do it.

  Mirrors the sibling format — `md-codec`'s `derive_chunk_set_id` takes the top
  20 bits of its payload hash by the same MSB-first expression.

  **Impact on callers:** a chunked card re-encoded from identical inputs now
  reproduces byte-for-byte. Any fixture, golden vector or transcript that
  recorded a *previous* random `chunk_set_id` will show a different value and
  must be regenerated. Consumers pinning `mk-codec = "0.4"` are unaffected until
  they move the pin.

### Added

- `chunk_set_id` determinism tests (`tests/chunk_set_id_determinism.rs`).
- T4 external oracles: BIP-84/86 addresses and BIP-32 compact-form vectors.
- T2-c `bch_correct ⇒ valid` proptest, mined KATs, and a third fuzz target.
