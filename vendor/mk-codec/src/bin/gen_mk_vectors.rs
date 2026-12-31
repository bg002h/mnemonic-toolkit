//! Generator for the canonical mk-codec vector corpus.
//!
//! The output corpus carries the family token `crate::consts::GENERATOR_FAMILY`
//! (`"mk-codec X.Y"` per closure Q-10), which rolls on minor-version
//! bumps but not patches. The on-disk filename
//! (`crates/mk-codec/src/test_vectors/v0.1.json`) is intentionally stable
//! across token rolls — see `tests/vectors.rs::VECTOR_FILE` for the
//! filename-vs-family-token convention.
//!
//! Run via:
//!
//! ```text
//! cargo run --bin gen_mk_vectors --features gen-vectors -- \
//!   --output crates/mk-codec/src/test_vectors/v0.1.json
//! ```
//!
//! The tool also writes `csid_ext_v0.1.json` in the same directory as
//! `--output`. An `--output` named `csid_ext_v0.1.json` is refused (exit 64,
//! nothing written); an `--output` that is the same file as that sibling (a
//! hard or symbolic link, or a case variant on a case-insensitive filesystem)
//! ends with exit 1 and no `wrote` line.
//!
//! Cross-implementations validate against the JSON file's pinned
//! SHA-256 (in `crates/mk-codec/tests/vectors.rs`) plus per-vector
//! round-trip equality. The output is byte-deterministic in the
//! fixture set so re-runs produce identical files; see the
//! "Canonicality discipline" block below for the rules.
//!
//! ## Canonicality discipline
//!
//! - Keys sorted alphabetically at every nesting level — `serde_json::Map`
//!   is `BTreeMap`-backed by default, which sorts on insertion.
//! - Hex literals lowercase — emitted via the `lowercase_hex` helper here
//!   (the `bitcoin::hashes` crate's hex encoders are also lowercase by
//!   default but re-implementing here keeps the dependency surface small).
//! - Byte-array fields rendered as continuous hex strings (no `0x` prefix,
//!   no separators).
//! - Indentation: 2 spaces — `serde_json::ser::PrettyFormatter::with_indent(b"  ")`.
//! - Line endings: LF; trailing newline at EOF — appended manually.
//! - Per-vector `chunk_set_id` is fixed so chunked encodings are
//!   byte-deterministic.

use std::env;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::str::FromStr;

use bitcoin::NetworkKind;
use bitcoin::bip32::{ChainCode, ChildNumber, DerivationPath, Fingerprint, Xpub};
use bitcoin::secp256k1::{PublicKey, Secp256k1, SecretKey};
use mk_codec::bytecode::{ACCOUNT_PATHS, STANDARD_PATHS, lookup_short_indicator};
use mk_codec::string_layer::bch::{bytes_to_5bit, decode_string, encode_5bit_to_string};
use mk_codec::string_layer::chunk::split_into_chunks;
use mk_codec::string_layer::header::StringLayerHeader;
use mk_codec::{
    KeyCard, WIRE_VERSION, bytecode::encode_bytecode, derive_chunk_set_id, encode_with_chunk_set_id,
};
use serde_json::{Value, json};

/// One fixture spec — abstract enough to drop a new vector by adding
/// one entry to [`fixtures`] without touching the emit code below.
struct FixtureSpec {
    /// Vector identifier (e.g., `V1_bip48_mainnet_1_tie_with_fp`, `N1_invalid_hrp_bt`).
    name: &'static str,
    /// One-line human-readable description of what the vector exercises.
    description: &'static str,
    /// What kind of vector this is — clean (round-trip succeeds) or
    /// negative (decoder must reject with a specific `Error` variant).
    kind: FixtureKind,
}

/// Per-vector input shape. v0.1.1 schema 2 supports two kinds:
///
/// - [`FixtureKind::Clean`] — full `KeyCard` input; round-trip exercises
///   `encode → strings → decode → KeyCard` against pinned bytecode + strings.
/// - [`FixtureKind::Negative`] — pre-built mk1 strings; decoder must
///   reject with the pinned `expected_error` `Display` rendering. The
///   strings are constructed bottom-up (or by mutating a clean encoding
///   at a specific layer) to bypass encoder-side validation; no
///   conforming mk-codec encoder would emit them.
enum FixtureKind {
    Clean(CleanInput),
    Negative(NegativeInput),
}

struct CleanInput {
    /// Wallet ties, 4 bytes each, in ascending order. None: the card names no
    /// wallet (bytecode-header bit 1 cleared).
    wallet_ties: Vec<[u8; 4]>,
    /// Master-key fingerprint, or `None` for the privacy-preserving mode
    /// (closure Q-8 — bytecode-header bit 2 cleared).
    origin_fingerprint: Option<[u8; 4]>,
    /// BIP 32 origin path. Must round-trip through `DerivationPath::from_str`
    /// and serialize identically via `Display`.
    origin_path: &'static str,
    /// Mainnet (`NetworkKind::Main`) vs testnet (`NetworkKind::Test`).
    /// Affects the xpub.version field in the compact-73 wire form.
    network: NetworkKind,
    /// Seed byte used to deterministically derive the synthetic
    /// secret key. Distinct seeds produce distinct xpubs across the
    /// vector set, which makes vector inspection tractable when one
    /// fails.
    seed_byte: u8,
    /// Pinned `chunk_set_id` for byte-deterministic chunked encoding.
    /// Per closure Q-5 the 20-bit field is opaque; vectors use
    /// memorable hex digits (0x12345, 0xABCDE, …) rather than zero
    /// to make hand-debugging easier.
    chunk_set_id: u32,
    /// The path is written in its short form (`KeyCard::short_path`).
    short_path: bool,
}

struct NegativeInput {
    /// The mk1 strings to feed to `mk_codec::decode`. Empty list is
    /// permitted (used by `N23_empty_input`).
    input_strings: Vec<String>,
    /// The expected `Error::Display` rendering, pinned byte-exact for this
    /// library. Another implementation matches `expected_error_name`, which is
    /// written from the error itself.
    expected_error: String,
    /// One-line rationale of what malformation the input contains.
    why: &'static str,
}

/// Helper macro to declare a clean fixture using the same flat-field
/// shape the v0.1.0 corpus generator used. Equivalent to a `FixtureSpec`
/// literal whose `kind` is `FixtureKind::Clean(CleanInput { ... })`;
/// existence keeps the V1..V21 fixture-table call sites compact.
macro_rules! clean_fixture {
    (
        name: $name:literal,
        description: $description:expr,
        wallet_ties: $ties:expr,
        origin_fingerprint: $fp:expr,
        origin_path: $path:literal,
        network: $network:expr,
        seed_byte: $seed:literal,
        chunk_set_id: $csid:literal $(,)?
    ) => {
        FixtureSpec {
            name: $name,
            description: $description,
            kind: FixtureKind::Clean(CleanInput {
                wallet_ties: $ties,
                origin_fingerprint: $fp,
                origin_path: $path,
                network: $network,
                seed_byte: $seed,
                chunk_set_id: $csid,
                short_path: false,
            }),
        }
    };
}

/// The same fixture with its path in the short form.
fn in_short_form(mut spec: FixtureSpec) -> FixtureSpec {
    if let FixtureKind::Clean(input) = &mut spec.kind {
        input.short_path = true;
    }
    spec
}

fn fixtures() -> Vec<FixtureSpec> {
    vec![
        clean_fixture! {
            name: "V1_bip48_mainnet_1_tie_with_fp",
            description: "1-tie mainnet, BIP 48 segwit-v0 multisig (m/48'/0'/0'/2'), \
                 fingerprint present. Typical multisig recovery card.",
            wallet_ties: vec![[0x11, 0x22, 0x33, 0x44]],
            origin_fingerprint: Some([0xAA, 0xBB, 0xCC, 0xDD]),
            origin_path: "48'/0'/0'/2'",
            network: NetworkKind::Main,
            seed_byte: 0x01,
            chunk_set_id: 0x12345,
        },
        clean_fixture! {
            name: "V2_bip84_mainnet_1_tie_with_fp",
            description: "1-tie mainnet, BIP 84 native-segwit single-sig (m/84'/0'/0'), \
                 fingerprint present. Std-table indicator 0x03.",
            wallet_ties: vec![[0xC0, 0xFF, 0xEE, 0x00]],
            origin_fingerprint: Some([0xDE, 0xAD, 0xBE, 0xEF]),
            origin_path: "84'/0'/0'",
            network: NetworkKind::Main,
            seed_byte: 0x02,
            chunk_set_id: 0x23456,
        },
        clean_fixture! {
            name: "V3_bip48_testnet_1_tie_with_fp",
            description: "1-tie testnet, BIP 48 testnet multisig (m/48'/1'/0'/2'), \
                 fingerprint present. Std-table indicator 0x15.",
            wallet_ties: vec![[0x77, 0x88, 0x99, 0xAA]],
            origin_fingerprint: Some([0x10, 0x20, 0x30, 0x40]),
            origin_path: "48'/1'/0'/2'",
            network: NetworkKind::Test,
            seed_byte: 0x03,
            chunk_set_id: 0x34567,
        },
        clean_fixture! {
            name: "V4_bip84_mainnet_1_tie_no_fp",
            description: "1-tie mainnet, BIP 84 (m/84'/0'/0'), fingerprint omitted \
                 (privacy-preserving mode; bytecode-header bit 2 cleared).",
            wallet_ties: vec![[0xAB, 0xCD, 0xEF, 0x01]],
            origin_fingerprint: None,
            origin_path: "84'/0'/0'",
            network: NetworkKind::Main,
            seed_byte: 0x04,
            chunk_set_id: 0x45678,
        },
        clean_fixture! {
            name: "V5_explicit_path_4_components_with_fp",
            description: "1-tie mainnet, explicit-path m/9999'/1234'/56'/7' (forces \
                 the 0xFE explicit-path codec), fingerprint present.",
            wallet_ties: vec![[0x55, 0x66, 0x77, 0x88]],
            origin_fingerprint: Some([0x01, 0x02, 0x03, 0x04]),
            origin_path: "9999'/1234'/56'/7'",
            network: NetworkKind::Main,
            seed_byte: 0x05,
            chunk_set_id: 0x56789,
        },
        clean_fixture! {
            name: "V6_3_ties_mainnet_with_fp",
            description: "3-tie mainnet, BIP 48 multisig — exercises multi-tie \
                 listing that grows the bytecode by 2 × 4 bytes vs V1.",
            wallet_ties: vec![
                [0xDE, 0xAD, 0x00, 0x01],
                [0xDE, 0xAD, 0x00, 0x02],
                [0xDE, 0xAD, 0x00, 0x03],
            ],
            origin_fingerprint: Some([0xF0, 0x0D, 0xCA, 0xFE]),
            origin_path: "48'/0'/0'/2'",
            network: NetworkKind::Main,
            seed_byte: 0x06,
            chunk_set_id: 0x67890,
        },
        clean_fixture! {
            name: "V7_max_path_components_no_fp",
            description: "1-tie mainnet, explicit-path at the 10-component cap \
                 (m/0'/1'/2'/3'/4'/5'/6'/7'/8'/9'), fingerprint omitted. \
                 Boundary case for path-cap validation (closure Q-3).",
            wallet_ties: vec![[0x90, 0x91, 0x92, 0x93]],
            origin_fingerprint: None,
            origin_path: "0'/1'/2'/3'/4'/5'/6'/7'/8'/9'",
            network: NetworkKind::Main,
            seed_byte: 0x07,
            chunk_set_id: 0x78901,
        },
        clean_fixture! {
            name: "V8_bip87_mainnet_1_tie_with_fp",
            description: "1-tie mainnet, BIP 87 multisig (m/87'/0'/0'), \
                 fingerprint present. Std-table indicator 0x07 (the last \
                 mainnet entry of the closure-locked path dictionary).",
            wallet_ties: vec![[0x87, 0x65, 0x43, 0x21]],
            origin_fingerprint: Some([0xBA, 0xDD, 0xCA, 0xFE]),
            origin_path: "87'/0'/0'",
            network: NetworkKind::Main,
            seed_byte: 0x08,
            chunk_set_id: 0x89012,
        },
        // V9..V17 — added in v0.1.1 Phase 2 to close
        // `vector-corpus-dictionary-coverage`. Together with V1..V8 they
        // exercised every closure-locked path-dictionary entry except
        // 0x16 (BIP 48 testnet nested-segwit), which v0.1.x reserved
        // pending the parallel md-codec gap closure. v0.2.0 adds V18
        // for 0x16 after both md-codec v0.9.0 and mk-codec v0.2.0
        // closed their respective gaps.
        // Fingerprint state alternates per the milestone plan:
        // V9-V11/V13-V15 with fp; V12/V16/V17 without.
        clean_fixture! {
            name: "V9_bip44_mainnet_1_tie_with_fp",
            description: "1-tie mainnet, BIP 44 single-sig (m/44'/0'/0'), \
                 fingerprint present. Std-table indicator 0x01.",
            wallet_ties: vec![[0x44, 0x44, 0x44, 0x44]],
            origin_fingerprint: Some([0xC0, 0x01, 0xCA, 0xFE]),
            origin_path: "44'/0'/0'",
            network: NetworkKind::Main,
            seed_byte: 0x09,
            chunk_set_id: 0x9A012,
        },
        clean_fixture! {
            name: "V10_bip49_mainnet_1_tie_with_fp",
            description: "1-tie mainnet, BIP 49 nested-segwit single-sig \
                 (m/49'/0'/0'), fingerprint present. Std-table indicator 0x02.",
            wallet_ties: vec![[0x49, 0x49, 0x49, 0x49]],
            origin_fingerprint: Some([0xFE, 0xED, 0xBE, 0xEF]),
            origin_path: "49'/0'/0'",
            network: NetworkKind::Main,
            seed_byte: 0x0A,
            chunk_set_id: 0xAB123,
        },
        clean_fixture! {
            name: "V11_bip86_mainnet_1_tie_with_fp",
            description: "1-tie mainnet, BIP 86 taproot single-sig \
                 (m/86'/0'/0'), fingerprint present. Std-table indicator 0x04.",
            wallet_ties: vec![[0x86, 0x86, 0x86, 0x86]],
            origin_fingerprint: Some([0x86, 0x40, 0x70, 0x05]),
            origin_path: "86'/0'/0'",
            network: NetworkKind::Main,
            seed_byte: 0x0B,
            chunk_set_id: 0xBC234,
        },
        clean_fixture! {
            name: "V12_bip48_nested_segwit_mainnet_1_tie_no_fp",
            description: "1-tie mainnet, BIP 48 nested-segwit multisig \
                 (m/48'/0'/0'/1'), fingerprint omitted (privacy-preserving \
                 mode). Std-table indicator 0x06.",
            wallet_ties: vec![[0x48, 0x48, 0x00, 0x01]],
            origin_fingerprint: None,
            origin_path: "48'/0'/0'/1'",
            network: NetworkKind::Main,
            seed_byte: 0x0C,
            chunk_set_id: 0xCD345,
        },
        clean_fixture! {
            name: "V13_bip44_testnet_1_tie_with_fp",
            description: "1-tie testnet, BIP 44 single-sig (m/44'/1'/0'), \
                 fingerprint present. Std-table indicator 0x11 \
                 (testnet-bit-15 variant of 0x01).",
            wallet_ties: vec![[0x44, 0x11, 0x00, 0x00]],
            origin_fingerprint: Some([0x44, 0x11, 0xAA, 0xBB]),
            origin_path: "44'/1'/0'",
            network: NetworkKind::Test,
            seed_byte: 0x0D,
            chunk_set_id: 0xDE456,
        },
        clean_fixture! {
            name: "V14_bip49_testnet_1_tie_with_fp",
            description: "1-tie testnet, BIP 49 nested-segwit (m/49'/1'/0'), \
                 fingerprint present. Std-table indicator 0x12.",
            wallet_ties: vec![[0x49, 0x12, 0x00, 0x00]],
            origin_fingerprint: Some([0x49, 0x12, 0xCC, 0xDD]),
            origin_path: "49'/1'/0'",
            network: NetworkKind::Test,
            seed_byte: 0x0E,
            chunk_set_id: 0xEF567,
        },
        clean_fixture! {
            name: "V15_bip84_testnet_1_tie_with_fp",
            description: "1-tie testnet, BIP 84 native-segwit (m/84'/1'/0'), \
                 fingerprint present. Std-table indicator 0x13.",
            wallet_ties: vec![[0x84, 0x13, 0x00, 0x00]],
            origin_fingerprint: Some([0x84, 0x13, 0xEE, 0xFF]),
            origin_path: "84'/1'/0'",
            network: NetworkKind::Test,
            seed_byte: 0x0F,
            chunk_set_id: 0xF0678,
        },
        clean_fixture! {
            name: "V16_bip86_testnet_1_tie_no_fp",
            description: "1-tie testnet, BIP 86 taproot (m/86'/1'/0'), \
                 fingerprint omitted. Std-table indicator 0x14.",
            wallet_ties: vec![[0x86, 0x14, 0x00, 0x00]],
            origin_fingerprint: None,
            origin_path: "86'/1'/0'",
            network: NetworkKind::Test,
            seed_byte: 0x10,
            chunk_set_id: 0x01789,
        },
        clean_fixture! {
            name: "V17_bip87_testnet_1_tie_no_fp",
            description: "1-tie testnet, BIP 87 multisig (m/87'/1'/0'), \
                 fingerprint omitted. Std-table indicator 0x17 \
                 (closes the v0.1 std-table testnet coverage modulo the \
                 0x16 BIP 48 nested-segwit gap; gap closed in v0.2.0 \
                 — see V18).",
            wallet_ties: vec![[0x87, 0x17, 0x00, 0x00]],
            origin_fingerprint: None,
            origin_path: "87'/1'/0'",
            network: NetworkKind::Test,
            seed_byte: 0x11,
            chunk_set_id: 0x1289A,
        },
        clean_fixture! {
            name: "V18_bip48_nested_segwit_testnet_1_tie_with_fp",
            description: "1-tie testnet, BIP 48 nested-segwit multisig \
                 (m/48'/1'/0'/1'), fingerprint present. Std-table \
                 indicator 0x16 — added to mk1's path dictionary in \
                 v0.2.0 after md-codec v0.9.0 closed the parallel gap.",
            wallet_ties: vec![[0x48, 0x16, 0xAA, 0xBB]],
            origin_fingerprint: Some([0x48, 0x16, 0xCC, 0xDD]),
            origin_path: "48'/1'/0'/1'",
            network: NetworkKind::Test,
            seed_byte: 0x12,
            chunk_set_id: 0x239AB,
        },
        // V19 — depth-0 / no-path card (F-V-mk). Added this cycle to exercise
        // the `component_count == 0` rule (mk-codec v0.4.0+): an empty origin
        // path (a root / non-HD key, e.g. an xpub built from a raw WIF or a
        // master key) encodes via the 0xFE explicit escape with count 0 (the
        // two bytes 0xFE 0x00) and reconstructs `depth = 0`,
        // `child_number = Normal{0}`. Older decoders rejected `count == 0` as
        // PathTooDeep(0). This is the vector the BIP §"Test Vectors" references;
        // its addition rolled the family token to "mk-codec 0.4" in the same
        // regeneration (the card decodes only under v0.4.0+).
        clean_fixture! {
            name: "V19_depth0_no_path_mainnet_1_tie_with_fp",
            description: "1-tie mainnet, depth-0 / no-path root key (empty origin \
                 path, e.g. an xpub built from a raw WIF or a master key), \
                 fingerprint present. Exercises the component_count == 0 rule \
                 (mk-codec v0.4.0+): encodes via the 0xFE explicit escape with \
                 count 0 and reconstructs depth=0, child_number=Normal{0}. \
                 A valid BIP 32 master (mk-codec v0.6.0+): parent fingerprint \
                 00000000 and origin fingerprint equal to the key's own (f150c13c).",
            wallet_ties: vec![[0xD0, 0x0D, 0x00, 0x00]],
            origin_fingerprint: Some([0xF1, 0x50, 0xC1, 0x3C]),
            origin_path: "",
            network: NetworkKind::Main,
            seed_byte: 0x13,
            chunk_set_id: 0x34ABC,
        },
        // V20, V21: cards that name no wallet: no count and no ties.
        clean_fixture! {
            name: "V20_bip48_mainnet_untied_with_fp",
            description: "Mainnet, BIP 48 segwit-v0 multisig (m/48'/0'/0'/2'), \
                 fingerprint present, no wallet named (first byte 0x0c).",
            wallet_ties: vec![],
            origin_fingerprint: Some([0x20, 0x20, 0xAA, 0xBB]),
            origin_path: "48'/0'/0'/2'",
            network: NetworkKind::Main,
            seed_byte: 0x14,
            chunk_set_id: 0x45BCD,
        },
        clean_fixture! {
            name: "V21_bip84_testnet_untied_no_fp",
            description: "Testnet, BIP 84 (m/84'/1'/0'), fingerprint omitted, no \
                 wallet named (first byte 0x08). The shortest card.",
            wallet_ties: vec![],
            origin_fingerprint: None,
            origin_path: "84'/1'/0'",
            network: NetworkKind::Test,
            seed_byte: 0x15,
            chunk_set_id: 0x56CDE,
        },
        // V22..V27: the short form of the path, and one of its keys written out.
        in_short_form(clean_fixture! {
            name: "V22_bip48_taproot_testnet_short_path",
            description: "Testnet, m/48'/1'/0'/3' in the short form (18).",
            wallet_ties: vec![[0x22, 0x22, 0x33, 0x44]],
            origin_fingerprint: Some([0x22, 0x22, 0xAA, 0xBB]),
            origin_path: "48'/1'/0'/3'",
            network: NetworkKind::Test,
            seed_byte: 0x16,
            chunk_set_id: 0x67DEF,
        }),
        in_short_form(clean_fixture! {
            name: "V23_bip48_mainnet_account_1_short_path",
            description: "Mainnet, m/48'/0'/1'/2' in the short form (25 01).",
            wallet_ties: vec![[0x23, 0x23, 0x33, 0x44]],
            origin_fingerprint: Some([0x23, 0x23, 0xAA, 0xBB]),
            origin_path: "48'/0'/1'/2'",
            network: NetworkKind::Main,
            seed_byte: 0x17,
            chunk_set_id: 0x78EF0,
        }),
        in_short_form(clean_fixture! {
            name: "V24_refugium_seat_97_testnet_untied_short_path",
            description: "Testnet, m/270028'/1'/97' in the short form (39 61), no wallet named.",
            wallet_ties: vec![],
            origin_fingerprint: Some([0x24, 0x24, 0xAA, 0xBB]),
            origin_path: "270028'/1'/97'",
            network: NetworkKind::Test,
            seed_byte: 0x18,
            chunk_set_id: 0x89F01,
        }),
        in_short_form(clean_fixture! {
            name: "V25_bip84_mainnet_last_account_short_path",
            description: "Mainnet, m/84'/0'/2147483647' in the short form (23 ff ff ff ff 07), no fingerprint.",
            wallet_ties: vec![[0x25, 0x25, 0x33, 0x44]],
            origin_fingerprint: None,
            origin_path: "84'/0'/2147483647'",
            network: NetworkKind::Main,
            seed_byte: 0x19,
            chunk_set_id: 0x9A012,
        }),
        clean_fixture! {
            name: "V26_bip48_taproot_testnet_long_path",
            description: "The key of V22 with its path written out (0xFE), as every encoder wrote it before the short form. It stays readable.",
            wallet_ties: vec![[0x22, 0x22, 0x33, 0x44]],
            origin_fingerprint: Some([0x22, 0x22, 0xAA, 0xBB]),
            origin_path: "48'/1'/0'/3'",
            network: NetworkKind::Test,
            seed_byte: 0x16,
            chunk_set_id: 0xAB123,
        },
        in_short_form(clean_fixture! {
            name: "V27_refugium_seat_31_mainnet_short_path",
            description: "Mainnet, m/270028'/0'/31' in the short form (5f), the last seat with one byte.",
            wallet_ties: vec![[0x27, 0x27, 0x33, 0x44]],
            origin_fingerprint: Some([0x27, 0x27, 0xAA, 0xBB]),
            origin_path: "270028'/0'/31'",
            network: NetworkKind::Main,
            seed_byte: 0x1A,
            chunk_set_id: 0xBC234,
        }),
        // ── Negative vectors N1..N33 (closing decoder-error-variant-parity) ──
        //
        // One per `Error` variant reachable from `mk_codec::decode`'s
        // string-input path. `Error::CardPayloadTooLarge` is encoder-
        // only (fires in `split_into_chunks`, not reachable from
        // `decode`); the exhaustiveness gate in `tests/vectors.rs`
        // documents the variant exemption explicitly.
        n1_invalid_hrp(),
        n2_mixed_case(),
        n3_invalid_string_length(),
        n4_invalid_char(),
        n5_bch_uncorrectable(),
        n6_unsupported_card_type(),
        n7_malformed_payload_padding(),
        n8_chunk_set_id_mismatch(),
        n9_chunk_index_out_of_range(),
        n10_mixed_header_types(),
        n11_cross_chunk_hash_mismatch(),
        n12_unsupported_version(),
        n13_reserved_bits_set(),
        n14_wallet_tie_count_zero(),
        n15_invalid_path_indicator(),
        n16_path_too_deep(),
        n17_invalid_path_component(),
        n18_invalid_xpub_version(),
        n19_invalid_xpub_public_key(),
        n20_unexpected_end(),
        n21_trailing_bytes(),
        n23_empty_input(),
        n24_content_version_differs(),
        n25_wallet_ties_out_of_order(),
        n26_wallet_tie_twice(),
        n27_table_path_written_out(),
        n28_needless_leb128_byte(),
        n29_string_without_content(),
        n30_depth0_parent_fingerprint(),
        n31_depth0_foreign_fingerprint(),
        n32_depth1_foreign_fingerprint(),
        n33_needless_zero_symbol(),
        n34_table_path_in_short_form(),
        n35_short_path_account_out_of_range(),
        n36_short_path_needless_leb128_byte(),
        n37_reserved_indicator_after_the_short_ones(),
        n38_default_path_with_account_number(),
        n39_reserved_indicator_between_the_one_byte_ones(),
    ]
}

// ─────────────────────────────────────────────────────────────────────────────
// Negative-vector construction helpers
// ─────────────────────────────────────────────────────────────────────────────

/// Wrap arbitrary bytecode bytes in mk1 strings, bypassing encoder-side
/// validation. Negative vectors that target bytecode-layer rejection paths
/// (N12..N21) construct a malformed bytecode bottom-up, then call this
/// helper to package it in the string layer (BCH checksum + chunked-or-
/// single header). The string layer accepts anything bytes-shaped, so
/// the malformation reaches the decoder unmodified.
fn wrap_bytecode_in_mk1(bytecode: &[u8], chunk_set_id: u32) -> Vec<String> {
    use mk_codec::SINGLE_STRING_LONG_BYTES;
    if bytecode.len() <= SINGLE_STRING_LONG_BYTES {
        let header = StringLayerHeader::SingleString {
            version: WIRE_VERSION,
        };
        let mut data_5bit = header.to_5bit_symbols();
        data_5bit.extend(bytes_to_5bit(bytecode));
        vec![encode_5bit_to_string(&data_5bit).expect("encode singlestring")]
    } else {
        let chunks = split_into_chunks(bytecode, chunk_set_id).expect("split_into_chunks");
        chunks
            .into_iter()
            .map(|chunk| {
                let mut data_5bit = chunk.header.to_5bit_symbols();
                data_5bit.extend(bytes_to_5bit(&chunk.fragment));
                encode_5bit_to_string(&data_5bit).expect("encode chunk")
            })
            .collect()
    }
}

/// Build a synthetic `SingleString`-headed mk1 string from arbitrary
/// bytecode bytes (bypasses encoder validation; v0.1 encoders never emit
/// SingleString per SPEC §2.4). Used by N6, N7, N10.
fn synthetic_singlestring(bytecode: &[u8]) -> String {
    let header = StringLayerHeader::SingleString {
        version: WIRE_VERSION,
    };
    let mut data_5bit = header.to_5bit_symbols();
    data_5bit.extend(bytes_to_5bit(bytecode));
    encode_5bit_to_string(&data_5bit).expect("synthetic singlestring encode")
}

/// Build a "standard" valid bytecode (1-tie mainnet, BIP 84, fp omitted)
/// for negative vectors that need a base bytecode to mutate.
fn baseline_valid_bytecode() -> Vec<u8> {
    use bitcoin::bip32::Fingerprint;
    let path = DerivationPath::from_str("84'/0'/0'").expect("path parses");
    let xpub = synthetic_xpub(NetworkKind::Main, 0xFEu8, &path);
    let card = KeyCard::new(
        vec![[0xCAu8, 0xFEu8, 0xBAu8, 0xBEu8]],
        Some(Fingerprint::from([0xDEu8, 0xADu8, 0xBEu8, 0xEFu8])),
        path,
        xpub,
    );
    encode_bytecode(&card).expect("baseline encode")
}

/// Get a clean encoding for a baseline card (a real `encode_with_chunk_set_id`
/// output) — used for negative vectors that mutate a clean encoding at the
/// string layer (N1, N2, N4, N5, N8, N11).
fn baseline_clean_strings(chunk_set_id: u32) -> Vec<String> {
    use bitcoin::bip32::Fingerprint;
    let path = DerivationPath::from_str("84'/0'/0'").expect("path parses");
    let xpub = synthetic_xpub(NetworkKind::Main, 0xFEu8, &path);
    let card = KeyCard::new(
        vec![[0xCAu8, 0xFEu8, 0xBAu8, 0xBEu8]],
        Some(Fingerprint::from([0xDEu8, 0xADu8, 0xBEu8, 0xEFu8])),
        path,
        xpub,
    );
    encode_with_chunk_set_id(&card, chunk_set_id).expect("baseline encode_with_chunk_set_id")
}

// ─────────────────────────────────────────────────────────────────────────────
// Negative-vector specs
// ─────────────────────────────────────────────────────────────────────────────

fn n1_invalid_hrp() -> FixtureSpec {
    // Replace `mk1` HRP+separator with `bt1` on a clean encoding;
    // the rest of the data part stays valid (it's just the HRP that's
    // wrong), so decoder reaches `Error::InvalidHrp("bt")` directly.
    let baseline = baseline_clean_strings(0x12345);
    let perturbed = baseline[0].replacen("mk1", "bt1", 1);
    FixtureSpec {
        name: "N1_invalid_hrp_bt",
        description: "HRP `bt` is not the locked `mk` HRP; decoder rejects \
            before any data-part processing.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: vec![perturbed],
            expected_error: "invalid HRP: bt".to_string(),
            why: "mk1 strings MUST start with HRP `mk` per SPEC §2.1; any other HRP is rejected.",
        }),
    }
}

fn n2_mixed_case() -> FixtureSpec {
    // Capitalise one ASCII char in the data part of a clean encoding.
    let baseline = baseline_clean_strings(0x12345);
    let mut chars: Vec<char> = baseline[0].chars().collect();
    // Char at index 5 is well past `mk1`; the bech32 alphabet is all
    // lowercase, so any lower→upper substitution triggers MixedCase.
    chars[5] = chars[5].to_ascii_uppercase();
    let perturbed: String = chars.into_iter().collect();
    FixtureSpec {
        name: "N2_mixed_case",
        description: "One ASCII char in the data part is uppercase; BIP 173 forbids \
            mixed case to remove a class of transcription ambiguity.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: vec![perturbed],
            expected_error: "mixed case in input string".to_string(),
            why: "BIP 173 §3 prohibits mixed-case strings; mk-codec inherits the rule verbatim.",
        }),
    }
}

fn n3_invalid_string_length() -> FixtureSpec {
    // Construct an `mk1`-prefixed string with exactly 13 data-part chars —
    // below the BCH(93,80,8) regular-code minimum of 14. Decoder rejects
    // before any BCH verification.
    let s = "mk1qpzry9x8gf2tv".to_string(); // "mk1" + 13 valid bech32 chars
    debug_assert_eq!(s.len() - 3, 13);
    FixtureSpec {
        name: "N3_invalid_string_length_too_short",
        description: "Data-part length 13 is below the BCH regular-code minimum of 14.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: vec![s],
            expected_error: "invalid data-part length: 13".to_string(),
            why: "BIP 93 valid lengths: regular [14,93], long [96,108]; 13 is outside both ranges.",
        }),
    }
}

fn n4_invalid_char() -> FixtureSpec {
    // Substitute one `b` (excluded from the bech32 alphabet) into a clean
    // encoding's data part.
    let baseline = baseline_clean_strings(0x12345);
    let mut chars: Vec<char> = baseline[0].chars().collect();
    chars[5] = 'b';
    let perturbed: String = chars.into_iter().collect();
    FixtureSpec {
        name: "N4_invalid_char_b",
        description: "Data part contains `b`, which is not in the bech32 alphabet.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: vec![perturbed],
            expected_error: "invalid character b at position 3, counted from 1 after mk1"
                .to_string(),
            why: "Bech32 alphabet is `qpzry9x8gf2tvdw0s3jn54khce6mua7l`; 'b' is not in it.",
        }),
    }
}

fn n5_bch_uncorrectable() -> FixtureSpec {
    // Substitute 5 chars in chunk[0]'s data part with values guaranteed to
    // exceed BCH t=4. Position the burst past the chunked header to keep
    // the rejection in BCH territory rather than header-decode.
    let baseline = baseline_clean_strings(0x12345);
    let mut chars: Vec<char> = baseline[0].chars().collect();
    // Indices 11..16: past `mk1` (3 chars) and past 8-symbol chunked
    // header. Substitute each with a different bech32 char to ensure
    // a non-zero 5-bit XOR per position.
    for c in chars.iter_mut().take(16).skip(11) {
        *c = if *c == 'q' { 'p' } else { 'q' };
    }
    let perturbed: String = chars.into_iter().collect();
    FixtureSpec {
        name: "N5_bch_uncorrectable_5_substitutions",
        description: "5-symbol burst exceeds BCH `t=4` correction radius for both \
            BCH(93,80,8) and BCH(108,93,8).",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: vec![perturbed, baseline[1].clone()],
            expected_error: "BCH uncorrectable: long code: more than 4 substitutions \
                or pathological pattern"
                .to_string(),
            why: "BCH `t=4` covers up to 4 substitutions exactly; 5+ exceeds the \
                correction radius and the decoder must surface BchUncorrectable.",
        }),
    }
}

fn n6_unsupported_card_type() -> FixtureSpec {
    // Build a SingleString-shaped string whose `type` byte is 0x02
    // (reserved range 0x02..=0x1F). Header position 1 = type byte.
    // Build the symbol stream manually since `to_5bit_symbols` validates
    // the type field.
    let mut data_5bit = vec![WIRE_VERSION, 0x02u8]; // type=0x02 (reserved)
    data_5bit.extend(bytes_to_5bit(&[0u8; 8])); // arbitrary payload
    let s = encode_5bit_to_string(&data_5bit).expect("encode");
    FixtureSpec {
        name: "N6_unsupported_card_type_0x02",
        description: "String-layer header `type` byte 0x02 is in the reserved range \
            0x02..=0x1F; decoders MUST reject (SPEC §2.5).",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: vec![s],
            expected_error: "mk1 type 2 is not one this release reads (it reads 0, 1)".to_string(),
            why: "Only types 0x00 (SingleString) and 0x01 (Chunked) are defined in v0.1; \
                0x02..=0x1F are reserved for future format extensions.",
        }),
    }
}

fn n7_malformed_payload_padding() -> FixtureSpec {
    // SingleString header + payload symbols whose trailing pad bits are
    // non-zero. The existing pipeline.rs unit test pattern (header + 3
    // symbols with the last symbol's low bits set) reliably triggers
    // `MalformedPayloadPadding`.
    let header = StringLayerHeader::SingleString {
        version: WIRE_VERSION,
    };
    let mut data_5bit = header.to_5bit_symbols();
    data_5bit.extend([0u8, 0u8, 0b00011u8]); // last symbol's low 2 bits are non-zero pad
    let s = encode_5bit_to_string(&data_5bit).expect("encode");
    FixtureSpec {
        name: "N7_malformed_payload_padding",
        description: "5-bit payload symbols don't byte-align — trailing pad bits \
            of the final symbol are non-zero.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: vec![s],
            expected_error: "malformed payload padding (5-bit symbols don't byte-align)"
                .to_string(),
            why: "Conforming encoders zero-pad the final 5-bit symbol; a non-zero pad \
                cannot have been produced by `bytes_to_5bit`.",
        }),
    }
}

fn n8_chunk_set_id_mismatch() -> FixtureSpec {
    // Two clean encodings with different chunk_set_id values; splice
    // chunk[0] from one and chunk[1] from the other.
    let a = baseline_clean_strings(0x12345);
    let b = baseline_clean_strings(0x67890);
    FixtureSpec {
        name: "N8_chunk_set_id_mismatch",
        description: "Two-chunk input where chunk[0]'s chunk_set_id differs from \
            chunk[1]'s; decoder rejects at reassembly.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: vec![a[0].clone(), b[1].clone()],
            expected_error: "chunk_set_id mismatch across chunks".to_string(),
            why: "All chunks of one card share `chunk_set_id` (SPEC §2.5); cross-set \
                splicing is detected by the reassembler.",
        }),
    }
}

fn n9_chunk_index_out_of_range() -> FixtureSpec {
    // Build a chunked header with chunk_index = total_chunks (out of range).
    // `to_5bit_symbols` would catch this if we used the public API, so
    // build the symbol stream manually with the off-by-one wire encoding.
    // type=1, csid=0x12345 packed big-endian, total_chunks=2 → wire=1,
    // chunk_index=2 (>= total_chunks).
    let csid: u32 = 0x12345;
    let total_chunks_wire: u8 = 2 - 1; // 2 - 1 = 1
    let chunk_index: u8 = 2; // out of range
    let mut data_5bit = vec![
        WIRE_VERSION,
        0x01u8, // type = Chunked
        ((csid >> 15) & 0x1F) as u8,
        ((csid >> 10) & 0x1F) as u8,
        ((csid >> 5) & 0x1F) as u8,
        (csid & 0x1F) as u8,
        total_chunks_wire,
        chunk_index,
    ];
    // Append a small fragment so the data-part length is BCH-valid.
    data_5bit.extend(bytes_to_5bit(&[0u8; 53]));
    let s = encode_5bit_to_string(&data_5bit).expect("encode");
    FixtureSpec {
        name: "N9_chunk_index_out_of_range",
        description: "Chunked header declares `chunk_index = total_chunks` (out of \
            range; valid range is `0..total_chunks`).",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: vec![s],
            expected_error: "chunked-header malformed: chunk_index = 2 >= total_chunks = 2"
                .to_string(),
            why: "Per SPEC §4 rule 12, chunk_index MUST satisfy 0 ≤ chunk_index < total_chunks.",
        }),
    }
}

fn n10_mixed_header_types() -> FixtureSpec {
    // Forward direction: SingleString first, Chunked second. The reverse-
    // direction case lands in chunk.rs:reassemble; we cover it via
    // pipeline::tests::decode_rejects_chunked_then_singlestring and
    // skip it here to avoid two N10 vectors.
    let single = synthetic_singlestring(&[0x42u8; 8]);
    let chunked = baseline_clean_strings(0x12345);
    FixtureSpec {
        name: "N10_mixed_header_types_singlestring_then_chunked",
        description: "First string is SingleString-headed, second is Chunked; \
            decoder rejects header-types-disagree.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: vec![single, chunked[0].clone()],
            expected_error: "mixed string-layer header types in input list".to_string(),
            why: "v0.1.1 introduced `Error::MixedHeaderTypes` to disambiguate \
                header-types-disagree from chunked-internal malformations.",
        }),
    }
}

fn n11_cross_chunk_hash_mismatch() -> FixtureSpec {
    // Recompute clean chunks; perturb a fragment byte in the cross-chunk
    // hash region (last 4 bytes of the stream); re-encode that chunk
    // (recomputes BCH checksum on the perturbed payload, so the BCH
    // layer passes cleanly and the rejection lands at the SHA-256
    // verification step).
    let bytecode = baseline_valid_bytecode();
    let chunks = split_into_chunks(&bytecode, 0x12345).expect("split");
    let mut perturbed_chunks = chunks.clone();
    let last = perturbed_chunks.last_mut().expect("≥1 chunks");
    // The cross-chunk hash bytes occupy the last 4 bytes of the stream,
    // which for the typical 84-byte bytecode → 88-byte stream lands at
    // chunk[1].fragment positions 31..35 (35-byte fragment).
    let hash_byte_idx = last.fragment.len() - 1;
    last.fragment[hash_byte_idx] ^= 0xFFu8;
    let strings: Vec<String> = perturbed_chunks
        .into_iter()
        .map(|chunk| {
            let mut data_5bit = chunk.header.to_5bit_symbols();
            data_5bit.extend(bytes_to_5bit(&chunk.fragment));
            encode_5bit_to_string(&data_5bit).expect("encode")
        })
        .collect();
    FixtureSpec {
        name: "N11_cross_chunk_hash_mismatch",
        description: "Last byte of the 4-byte cross-chunk hash is flipped; \
            recomputed SHA-256 over reassembled bytecode disagrees with the \
            recovered tail.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: strings,
            expected_error: "cross-chunk integrity hash mismatch".to_string(),
            why: "SPEC §2.6 — `cross_chunk_hash = SHA-256(bytecode)[0..4]` is recomputed \
                at reassembly and compared byte-for-byte against the stream's tail.",
        }),
    }
}

fn n12_unsupported_version() -> FixtureSpec {
    // The strings of a valid card with version 0 in every string header.
    let strings = wrap_bytecode_in_mk1(&baseline_valid_bytecode(), 0x12345)
        .iter()
        .map(|s| {
            let mut data_5bit = decode_string(s).expect("decode").data().to_vec();
            data_5bit[0] = 0;
            encode_5bit_to_string(&data_5bit).expect("encode")
        })
        .collect();
    FixtureSpec {
        name: "N12_unsupported_version_v0",
        description: "String-layer header has version=0, the one of cards made before the wallet tie.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: strings,
            expected_error: "mk1 version 0 is not one this release reads (it reads 1)".to_string(),
            why: "SPEC §2.5 — decoders MUST reject every version but 1.",
        }),
    }
}

fn n13_reserved_bits_set() -> FixtureSpec {
    // Bytecode header with the reserved bit (bit 0) set beside both flags.
    let mut bytecode = baseline_valid_bytecode();
    bytecode[0] |= 0x01u8;
    FixtureSpec {
        name: "N13_reserved_bit_set",
        description: "Bytecode header has bit 0 (reserved) set (header byte 0x0f).",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode, 0x12345),
            expected_error: "mk1: reserved bits are not 0".to_string(),
            why: "SPEC §3.1 — bit 0 is reserved and MUST be 0.",
        }),
    }
}

fn n24_content_version_differs() -> FixtureSpec {
    // Content version 2 (header byte 0x16) in strings of version 1.
    let mut bytecode = baseline_valid_bytecode();
    bytecode[0] = 0x16u8;
    FixtureSpec {
        name: "N24_content_version_differs",
        description: "Content version 2 in strings of version 1.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode, 0x12345),
            expected_error: "mk1: the strings say version 1 and their content says version 2"
                .to_string(),
            why: "SPEC §3.1 — the content version MUST be the version on the strings.",
        }),
    }
}

/// The baseline content with `ties` in place of its one tie.
fn bytecode_with_ties(count: u8, ties: &[[u8; 4]]) -> Vec<u8> {
    let baseline = baseline_valid_bytecode();
    let mut bytecode = vec![baseline[0], count];
    bytecode.extend(ties.concat());
    bytecode.extend_from_slice(&baseline[6..]);
    bytecode
}

fn n14_wallet_tie_count_zero() -> FixtureSpec {
    FixtureSpec {
        name: "N14_wallet_tie_count_zero",
        description: "The tie flag is set and the count of ties is 0; SPEC §4 rule 3 requires ≥ 1.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode_with_ties(0, &[]), 0x12345),
            expected_error: "mk1: the card says that it names a wallet, and names none".to_string(),
            why: "A card without a wallet has the tie flag clear and no count; a reader never \
                infers it from a value.",
        }),
    }
}

fn n25_wallet_ties_out_of_order() -> FixtureSpec {
    let bytecode = bytecode_with_ties(2, &[[0x7c, 0xb2, 0x7e, 0xbf], [0x4b, 0xb3, 0xaa, 0xbd]]);
    FixtureSpec {
        name: "N25_wallet_ties_out_of_order",
        description: "Two ties in descending order (7cb27ebf, 4bb3aabd).",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode, 0x12345),
            expected_error: "mk1: the wallets on the card are not in order".to_string(),
            why: "SPEC §4 rule 3 — ties stand in strictly ascending byte order, so one card has \
                one form.",
        }),
    }
}

fn n26_wallet_tie_twice() -> FixtureSpec {
    let bytecode = bytecode_with_ties(2, &[[0x7c, 0xb2, 0x7e, 0xbf]; 2]);
    FixtureSpec {
        name: "N26_wallet_tie_twice",
        description: "One tie twice (7cb27ebf, 7cb27ebf).",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode, 0x12345),
            expected_error: "mk1: the wallets on the card are not in order".to_string(),
            why: "SPEC §4 rule 3 — strictly ascending: a tie stands once.",
        }),
    }
}

fn n15_invalid_path_indicator() -> FixtureSpec {
    // Path indicator 0x00 is reserved; valid std-table is 0x01..=0x07
    // (mainnet) and 0x11..=0x17 (testnet); 0xFE is the explicit-path
    // escape; everything else is rejected.
    let mut bytecode = vec![0x0au8, 0x01u8]; // tied, no fingerprint; 1 tie
    bytecode.extend_from_slice(&[0xCAu8, 0xFEu8, 0xBAu8, 0xBEu8]);
    bytecode.push(0x00u8); // INVALID path indicator
    let baseline = baseline_valid_bytecode();
    bytecode.extend_from_slice(&baseline[baseline.len() - 73..]);
    FixtureSpec {
        name: "N15_invalid_path_indicator_0x00",
        description: "Bytecode declares path indicator 0x00 (reserved); \
            valid std-table indicators are 0x01..=0x07 mainnet, 0x11..=0x17 \
            testnet, plus 0xFE explicit-path escape.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode, 0x12345),
            expected_error: "invalid path indicator byte: 0x00".to_string(),
            why: "SPEC §3.5 reserved indicators include 0x00 and 0xFF.",
        }),
    }
}

fn n16_path_too_deep() -> FixtureSpec {
    // Explicit path with count=11 (cap is 10 per closure Q-3).
    let mut bytecode = vec![0x0au8, 0x01u8];
    bytecode.extend_from_slice(&[0xCAu8, 0xFEu8, 0xBAu8, 0xBEu8]);
    bytecode.push(0xFEu8); // explicit-path indicator
    bytecode.push(0x0Bu8); // count = 11 (one above the cap)
    // 11 LEB128-encoded components (each just one byte for simplicity):
    for i in 0..11u8 {
        bytecode.push(i);
    }
    let baseline = baseline_valid_bytecode();
    bytecode.extend_from_slice(&baseline[baseline.len() - 73..]);
    FixtureSpec {
        name: "N16_path_too_deep_11_components",
        description: "Explicit-path count=11 exceeds the 10-component cap (closure Q-3).",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode, 0x12345),
            expected_error: "path too deep: 11 components (max 10)".to_string(),
            why: "Closure Q-3 capped explicit-path component count at 10 to bound \
                bytecode size; encoders MUST reject any deeper path.",
        }),
    }
}

fn n17_invalid_path_component() -> FixtureSpec {
    // LEB128 overflow: 6 consecutive bytes with the continuation bit set
    // exceed the u32 range (5 × 7 = 35 bits with each byte contributing 7,
    // so the 6th byte's shift is at 35 — overflow). The decoder's LEB128
    // routine surfaces this as `Error::InvalidPathComponent("LEB128 overflow at shift 35")`
    // (or similar message, matched byte-exact by the harness against the
    // pinned `expected_error`).
    let baseline = baseline_valid_bytecode();
    let xpub_tail = &baseline[baseline.len() - 73..];
    let mut bytecode = vec![0x0au8, 0x01u8];
    bytecode.extend_from_slice(&[0xCAu8, 0xFEu8, 0xBAu8, 0xBEu8]);
    bytecode.push(0xFEu8); // explicit-path indicator
    bytecode.push(0x01u8); // count = 1
    // 6 × 0x80 — every byte sets the continuation bit, so the LEB128
    // decoder consumes all 6 and overflows past u32 capacity at shift=35.
    bytecode.extend_from_slice(&[0x80u8; 6]);
    bytecode.extend_from_slice(xpub_tail);
    FixtureSpec {
        name: "N17_invalid_path_component_leb128_overflow",
        description: "Explicit path's LEB128 component overflows u32 \
            (6 × 0x80 — every byte sets the continuation bit, exceeding \
            the 5-byte BIP 32 child-number representation).",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode, 0x12345),
            expected_error: "invalid path component: LEB128 overflow at shift 35".to_string(),
            why: "BIP 32 child numbers are 32-bit unsigned; a 6-byte LEB128 \
                stream exceeds u32 capacity and decoders MUST reject with \
                `InvalidPathComponent` per SPEC §4 rule 6.",
        }),
    }
}

fn n18_invalid_xpub_version() -> FixtureSpec {
    // Replace xpub_compact's 4-byte version prefix with 0xDEADBEEF.
    let mut bytecode = baseline_valid_bytecode();
    let xpub_offset = bytecode.len() - 73;
    bytecode[xpub_offset..xpub_offset + 4].copy_from_slice(&[0xDEu8, 0xADu8, 0xBEu8, 0xEFu8]);
    FixtureSpec {
        name: "N18_invalid_xpub_version_0xdeadbeef",
        description: "xpub_compact's version prefix is 0xDEADBEEF, not a known \
            mainnet/testnet xpub version.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode, 0x12345),
            expected_error: "invalid xpub version: 0xdeadbeef".to_string(),
            why: "Compact-73 xpub form (closure Q-7) carries the BIP 32 version \
                bytes verbatim; decoders validate against {xpub, tpub} prefixes.",
        }),
    }
}

fn n19_invalid_xpub_public_key() -> FixtureSpec {
    // Replace xpub_compact's 33-byte public_key suffix with all-zeros (not
    // a valid compressed secp256k1 point).
    let mut bytecode = baseline_valid_bytecode();
    let bc_len = bytecode.len();
    bytecode[bc_len - 33..].copy_from_slice(&[0u8; 33]);
    FixtureSpec {
        name: "N19_invalid_xpub_public_key_all_zeros",
        description: "xpub_compact's public_key bytes are all zeros — not a valid \
            compressed secp256k1 point.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode, 0x12345),
            expected_error: "invalid xpub public key: malformed public key".to_string(),
            why: "secp256k1 compressed point validation rejects 33 zero bytes.",
        }),
    }
}

fn n20_unexpected_end() -> FixtureSpec {
    // Truncate the bytecode mid-xpub.
    let mut bytecode = baseline_valid_bytecode();
    bytecode.truncate(bytecode.len() - 5); // drop last 5 xpub bytes
    FixtureSpec {
        name: "N20_unexpected_end_truncated_xpub",
        description: "Bytecode truncated mid-xpub_compact; decoder hits \
            end-of-stream before the 73 xpub bytes are consumed.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode, 0x12345),
            expected_error: "unexpected end of bytecode".to_string(),
            why: "Decoder reads fields greedily; truncation at any point produces \
                `UnexpectedEnd`.",
        }),
    }
}

fn n21_trailing_bytes() -> FixtureSpec {
    // Append one extra byte after the xpub.
    let mut bytecode = baseline_valid_bytecode();
    bytecode.push(0xFFu8);
    FixtureSpec {
        name: "N21_trailing_bytes_one_extra",
        description: "One extra byte (0xFF) follows the xpub_compact tail; \
            decoder rejects after consuming the expected fields.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode, 0x12345),
            expected_error: "trailing bytes after xpub".to_string(),
            why: "Conforming bytecode terminates exactly at the xpub_compact's \
                73-byte boundary; any tail content is rejected.",
        }),
    }
}

fn n23_empty_input() -> FixtureSpec {
    FixtureSpec {
        name: "N23_empty_input",
        description: "Empty input string list; decoder rejects with \
            ChunkedHeaderMalformed (covers the second call-site of that \
            variant beyond N9's chunk-index-OOB form).",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: vec![],
            expected_error: "chunked-header malformed: empty input string list".to_string(),
            why: "An empty `&[]` to `decode` has no chunks to process; this is the \
                no-input-at-all case, distinct from header-types-disagree.",
        }),
    }
}

/// The baseline content with `path` (its bytes on the wire) in place of its
/// path indicator.
fn bytecode_with_path(path: &[u8]) -> Vec<u8> {
    let baseline = baseline_valid_bytecode();
    let at = baseline.len() - 73 - 1;
    [&baseline[..at], path, &baseline[at + 1..]].concat()
}

fn n27_table_path_written_out() -> FixtureSpec {
    // m/84'/0'/0' is 0x03 in the table; here it is written with 0xFE.
    let mut path = vec![0xFEu8, 3];
    path.extend([0xd4, 0x80, 0x80, 0x80, 0x08]);
    path.extend([0x80, 0x80, 0x80, 0x80, 0x08].repeat(2));
    FixtureSpec {
        name: "N27_table_path_written_out",
        description: "The path m/84'/0'/0' is written out with 0xFE although the standard \
            table has it as 0x03.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode_with_path(&path), 0x12345),
            expected_error: "invalid path component: the path is written out, but the table has \
                it as 0x03"
                .to_string(),
            why: "SPEC §4 rule 6 — each origin path has one form on the wire.",
        }),
    }
}

fn n28_needless_leb128_byte() -> FixtureSpec {
    // Two steps: at depth 1 the baseline's fingerprint would break a key rule too.
    FixtureSpec {
        name: "N28_needless_leb128_byte",
        description: "The path m/0/0 is written fe 02 80 00 00; its one form is fe 02 00 00.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(
                &bytecode_with_path(&[0xFE, 0x02, 0x80, 0x00, 0x00]),
                0x12345,
            ),
            expected_error: "invalid path component: LEB128 number with a needless zero byte"
                .to_string(),
            why: "SPEC §4 rule 6 — a LEB128 number is written with as few bytes as it needs.",
        }),
    }
}

fn n29_string_without_content() -> FixtureSpec {
    // The content of the baseline card, divided 53 + 0 + rest.
    let mut stream = baseline_valid_bytecode();
    let hash = <bitcoin::hashes::sha256::Hash as bitcoin::hashes::Hash>::hash(&stream);
    stream.extend_from_slice(&bitcoin::hashes::Hash::to_byte_array(hash)[..4]);
    let parts = [&stream[..53], &[], &stream[53..]];
    let input_strings = parts
        .iter()
        .enumerate()
        .map(|(i, fragment)| {
            let header = StringLayerHeader::Chunked {
                version: WIRE_VERSION,
                chunk_set_id: 0x12345,
                total_chunks: 3,
                chunk_index: i as u8,
            };
            let mut data_5bit = header.to_5bit_symbols();
            data_5bit.extend(bytes_to_5bit(fragment));
            encode_5bit_to_string(&data_5bit).expect("encode")
        })
        .collect();
    FixtureSpec {
        name: "N29_string_without_content",
        description: "Three strings of one card; the second has its header and no content. \
            Without it the other two would make the card.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings,
            expected_error: "chunked-header malformed: the string with chunk_index 1 carries no \
                content"
                .to_string(),
            why: "SPEC §4 rule 16 — any division into strings is read, but each string carries \
                at least one byte.",
        }),
    }
}

/// A key of `depth` 0 or 1 (`m`, `m/0`) under `origin_fingerprint`, its content
/// written by hand: the encoder refuses it.
fn bytecode_of_a_bad_key(
    depth: u8,
    parent: [u8; 4],
    origin_fingerprint: Option<[u8; 4]>,
) -> Vec<u8> {
    let mut xpub = synthetic_xpub(NetworkKind::Main, 0xFDu8, &DerivationPath::master());
    xpub.parent_fingerprint = Fingerprint::from(parent);
    let mut bytecode = vec![if origin_fingerprint.is_some() {
        0x0c
    } else {
        0x08
    }];
    bytecode.extend(origin_fingerprint.iter().flatten());
    bytecode.extend([0xFE, depth]);
    bytecode.extend(vec![0; depth as usize]);
    let compact = mk_codec::bytecode::XpubCompact::from_xpub(&xpub);
    mk_codec::bytecode::encode_xpub_compact(&compact, &mut bytecode);
    bytecode
}

fn n30_depth0_parent_fingerprint() -> FixtureSpec {
    let bytecode = bytecode_of_a_bad_key(0, [1; 4], None);
    FixtureSpec {
        name: "N30_depth0_parent_fingerprint",
        description: "A key without a path (depth 0) whose parent fingerprint is 01010101.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode, 0x12345),
            expected_error: "depth-0 key has parent fingerprint 01010101; BIP 32 requires \
                00000000 for a master key"
                .to_string(),
            why: "SPEC §4 rule 15 — a master key has no parent.",
        }),
    }
}

fn n31_depth0_foreign_fingerprint() -> FixtureSpec {
    let own = synthetic_xpub(NetworkKind::Main, 0xFDu8, &DerivationPath::master()).fingerprint();
    let bytecode = bytecode_of_a_bad_key(0, [0; 4], Some([0xDE, 0xAD, 0xBE, 0xEF]));
    FixtureSpec {
        name: "N31_depth0_foreign_fingerprint",
        description: "A key without a path (depth 0) whose origin fingerprint is not its own.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode, 0x12345),
            expected_error: format!(
                "origin fingerprint deadbeef is not the depth-0 key's own fingerprint {own}"
            ),
            why: "SPEC §4 rule 15 — a master key is its own origin.",
        }),
    }
}

fn n32_depth1_foreign_fingerprint() -> FixtureSpec {
    let bytecode =
        bytecode_of_a_bad_key(1, [0x75, 0x1E, 0x76, 0xE8], Some([0xDE, 0xAD, 0xBE, 0xEF]));
    FixtureSpec {
        name: "N32_depth1_foreign_fingerprint",
        description: "A key at m/0 (depth 1) whose origin fingerprint is not its parent's.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode, 0x12345),
            expected_error: "origin fingerprint deadbeef is not the depth-1 key's parent \
                fingerprint 751e76e8; at depth 1 the parent is the master"
                .to_string(),
            why: "SPEC §4 rule 15 — the parent of a depth-1 key is the master.",
        }),
    }
}

fn n33_needless_zero_symbol() -> FixtureSpec {
    // The last string of the baseline card with one more symbol of zeros
    // before its checksum: 56 content symbols carry 35 bytes exactly.
    let mut input_strings = baseline_clean_strings(0x12345);
    let last = input_strings.pop().expect("a card has strings");
    let mut data_5bit = decode_string(&last).expect("decode").data().to_vec();
    data_5bit.push(0);
    input_strings.push(encode_5bit_to_string(&data_5bit).expect("encode"));
    FixtureSpec {
        name: "N33_needless_zero_symbol",
        description: "The last string of a card has one symbol of zeros more than its content \
            needs.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings,
            expected_error: "malformed payload padding (5-bit symbols don't byte-align)"
                .to_string(),
            why: "SPEC §4 rule 14 — fewer than 5 bits are left over, and they are 0.",
        }),
    }
}

fn n34_table_path_in_short_form() -> FixtureSpec {
    FixtureSpec {
        name: "N34_table_path_in_short_form",
        description: "The path m/84'/0'/0' is written 23 00 although the standard table has it as 0x03.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode_with_path(&[0x23, 0x00]), 0x12345),
            expected_error: "invalid path component: the path is written with an account number, but the table has it as 0x03"
                .to_string(),
            why: "SPEC §4 rule 6 — a path of the standard table is written by its indicator only.",
        }),
    }
}

fn n35_short_path_account_out_of_range() -> FixtureSpec {
    FixtureSpec {
        name: "N35_short_path_account_out_of_range",
        description: "The account number of a short path is 2147483648.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode_with_path(&[0x23, 0x80, 0x80, 0x80, 0x80, 0x08]), 0x12345),
            expected_error: "invalid path component: account number 2147483648 is out of the BIP 32 range 0..2^31"
                .to_string(),
            why: "SPEC §4 rule 6 — an account number is below 2^31.",
        }),
    }
}

fn n36_short_path_needless_leb128_byte() -> FixtureSpec {
    FixtureSpec {
        name: "N36_short_path_needless_leb128_byte",
        description: "The account number 1 of a short path is written 81 00; its one form is 01.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode_with_path(&[0x23, 0x81, 0x00]), 0x12345),
            expected_error: "invalid path component: LEB128 number with a needless zero byte"
                .to_string(),
            why: "SPEC §4 rule 6 — a LEB128 number is written with as few bytes as it needs.",
        }),
    }
}

fn n37_reserved_indicator_after_the_short_ones() -> FixtureSpec {
    FixtureSpec {
        name: "N37_reserved_indicator_after_the_short_ones",
        description: "The path indicator is 0x2c, the first one after the mainnet rows of the short form.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode_with_path(&[0x2C, 0x01]), 0x12345),
            expected_error: "invalid path indicator byte: 0x2c".to_string(),
            why: "SPEC §4 rule 4 — the indicator is reserved.",
        }),
    }
}

fn n38_default_path_with_account_number() -> FixtureSpec {
    FixtureSpec {
        name: "N38_default_path_with_account_number",
        description: "The path m/48'/0'/0'/3' is written 28 00 although it has the one byte 0x08.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode_with_path(&[0x28, 0x00]), 0x12345),
            expected_error: "invalid path component: the path is written with an account number, but the table has it as 0x08"
                .to_string(),
            why: "SPEC §4 rule 6 — a path with a one-byte short form is not written with an account number.",
        }),
    }
}

fn n39_reserved_indicator_between_the_one_byte_ones() -> FixtureSpec {
    FixtureSpec {
        name: "N39_reserved_indicator_between_the_one_byte_ones",
        description: "The path indicator is 0x09, which names no path.",
        kind: FixtureKind::Negative(NegativeInput {
            input_strings: wrap_bytecode_in_mk1(&bytecode_with_path(&[0x09]), 0x12345),
            expected_error: "invalid path indicator byte: 0x09".to_string(),
            why: "SPEC §4 rule 4 — the indicator is reserved.",
        }),
    }
}

/// Build a deterministic synthetic xpub for a fixture.
///
/// The resulting xpub is a valid BIP 32 extended public key (real
/// secp256k1 point on the curve), but the parent_fingerprint and
/// chain_code are fixed test values rather than derived from a
/// chain-of-trust. Decoders will accept the xpub at the wire level;
/// real-world recovery would re-verify against an external Wallet
/// Instance ID anchor (per SPEC §5).
fn synthetic_xpub(network: NetworkKind, seed_byte: u8, path: &DerivationPath) -> Xpub {
    let secp = Secp256k1::new();
    let secret_bytes = [seed_byte; 32];
    let sk =
        SecretKey::from_slice(&secret_bytes).expect("non-zero seed must be a valid secret key");
    let pk = PublicKey::from_secret_key(&secp, &sk);
    let components: Vec<ChildNumber> = path.into_iter().copied().collect();
    let depth = components.len() as u8;
    let child_number = components
        .last()
        .copied()
        .unwrap_or(ChildNumber::Normal { index: 0 });
    Xpub {
        network,
        depth,
        // Distinct from seed_byte so an attacker can't trivially derive
        // it from public knowledge of the fixture's secret. Vectors
        // exist for testing wire-format conformance, not security.
        parent_fingerprint: if depth == 0 {
            Fingerprint::from([0u8; 4])
        } else {
            Fingerprint::from([0x10, 0x20, 0x30, seed_byte])
        },
        child_number,
        public_key: pk,
        chain_code: ChainCode::from([seed_byte ^ 0xAA; 32]),
    }
}

fn lowercase_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        // `format_args!` would allocate; build the string manually for
        // determinism + lowercase-hex enforcement.
        const HEX: &[u8; 16] = b"0123456789abcdef";
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0F) as usize] as char);
    }
    s
}

fn fixture_to_value(spec: &FixtureSpec) -> Value {
    match &spec.kind {
        FixtureKind::Clean(input) => clean_fixture_to_value(spec.name, spec.description, input),
        FixtureKind::Negative(input) => {
            negative_fixture_to_value(spec.name, spec.description, input)
        }
    }
}

fn clean_fixture_to_value(name: &str, description: &str, input: &CleanInput) -> Value {
    let path: DerivationPath =
        DerivationPath::from_str(input.origin_path).expect("fixture origin_path must parse");
    let xpub = synthetic_xpub(input.network, input.seed_byte, &path);

    let mut card = KeyCard::new(
        input.wallet_ties.clone(),
        input.origin_fingerprint.map(Fingerprint::from),
        path.clone(),
        xpub,
    );
    card.short_path = input.short_path;

    let bytecode = encode_bytecode(&card).expect("encode_bytecode succeeds for valid fixture");
    let strings = encode_with_chunk_set_id(&card, input.chunk_set_id)
        .expect("encode_with_chunk_set_id succeeds for valid fixture");

    let ties_json: Vec<Value> = input
        .wallet_ties
        .iter()
        .map(|s| Value::String(lowercase_hex(s)))
        .collect();
    let fp_json = match input.origin_fingerprint {
        Some(fp) => Value::String(lowercase_hex(&fp)),
        None => Value::Null,
    };

    json!({
        "name": name,
        "description": description,
        "expected_error": Value::Null,
        "expected_error_name": Value::Null,
        "input": {
            "chunk_set_id": input.chunk_set_id,
            "network": match input.network {
                NetworkKind::Main => "mainnet",
                NetworkKind::Test => "testnet",
            },
            "origin_fingerprint": fp_json,
            "origin_path": format!("m/{}", path),
            "short_path": input.short_path,
            "wallet_ties": ties_json,
            "xpub": xpub.to_string(),
        },
        "expected": {
            "canonical_bytecode_hex": lowercase_hex(&bytecode),
            "decoder_correction": "clean",
            "strings": strings,
            "total_chunks": strings.len(),
        },
    })
}

fn negative_fixture_to_value(name: &str, description: &str, input: &NegativeInput) -> Value {
    // The name is what another program matches; the sentence is this library's.
    let strings: Vec<&str> = input.input_strings.iter().map(String::as_str).collect();
    let error = mk_codec::decode(&strings).expect_err("a negative vector is refused");
    assert_eq!(error.to_string(), input.expected_error, "[{name}]");
    json!({
        "name": name,
        "description": description,
        "expected_error": input.expected_error,
        "expected_error_name": error.name(),
        "input": {
            "strings": input.input_strings,
            "why": input.why,
        },
    })
}

// ─────────────────────────────────────────────────────────────────────────────
// chunk_set_id extension corpus (`csid_ext_v0.1.json`) — Phase P0 of
// `design/IMPLEMENTATION_PLAN_chunk_set_id_verification.md`.
//
// The legacy corpus above (`v0.1.json`) is UNTOUCHED by this section: all 21
// of its chunked vectors carry pre-0.5 pinned ids that mismatch their
// content-derived id by construction (declared != derived), and it stays the
// pinned-by-design MISMATCH half (spec "Vectors (R4)"). This section adds a
// SEPARATE file supplying the CLEAN half plus warning content, per row:
// `canonical_bytecode_hex`, the mk1 string set (`strings`), `declared_csid`,
// `derived_csid`, `expect_mismatch_warning`, `warning_text`.
// ─────────────────────────────────────────────────────────────────────────────

/// The contract-2 warning draft (`design/SPEC_chunk_set_id_verification.md`
/// §"Behavior contracts" item 2), with the row's real (declared, derived)
/// pair substituted for the spec draft's example values (`12345`, `ef12f`).
/// This is the ONLY place this wording is generated from — vectors carry the
/// normative content, not prose (R4).
fn contract2_warning_text(declared_hex: &str, derived_hex: &str) -> String {
    format!(
        "warning: this key card's stamped chunk-set id ({declared_hex}) was not derived \
         from its content, which computes {derived_hex}. The card decodes fine, but \
         diagnostics that name plates by id will call it {declared_hex}. To fix it, \
         re-mint: run mk encode again without --chunk-set-id and the id is derived from \
         the key data automatically."
    )
}

/// Build one csid_ext row. `declared` and `derived` are both already-known
/// `u32` ids (the caller either derived them naturally from `card`, or is
/// deliberately forcing `declared` to differ — the pinned-mismatch seed row).
/// `expect_mismatch_warning` and `warning_text` are computed here, never
/// passed in, so a row can't declare a mismatch flag inconsistent with its
/// own (declared, derived) pair.
fn csid_row(name: &str, description: String, card: &KeyCard, declared: u32, derived: u32) -> Value {
    let bytecode = encode_bytecode(card).expect("csid_ext row: encode_bytecode");
    // Sanity: the caller's `derived` must actually be this card's derivation
    // — never hand-picked. Every row's ground truth is the real function.
    debug_assert_eq!(
        derive_chunk_set_id(&bytecode),
        derived,
        "[{name}] caller-supplied `derived` disagrees with derive_chunk_set_id(encode_bytecode(card))"
    );
    let strings =
        encode_with_chunk_set_id(card, declared).expect("csid_ext row: encode_with_chunk_set_id");
    let mismatch = declared != derived;
    let declared_hex = format!("{declared:05x}");
    let derived_hex = format!("{derived:05x}");
    let warning_text = if mismatch {
        contract2_warning_text(&declared_hex, &derived_hex)
    } else {
        String::new()
    };
    json!({
        "canonical_bytecode_hex": lowercase_hex(&bytecode),
        "declared_csid": declared_hex,
        "derived_csid": derived_hex,
        "description": description,
        "expect_mismatch_warning": mismatch,
        "name": name,
        "strings": strings,
        "warning_text": warning_text,
    })
}

/// Brute-force search over `wallet_ties[0]` (as a big-endian `u32`
/// nonce, tried in order `0, 1, 2, ...`) for a card whose derived
/// `chunk_set_id` satisfies `target`. All other fields are held fixed.
/// Deterministic — re-running the generator reproduces the same card,
/// matching the corpus's byte-determinism discipline. `derive_chunk_set_id`
/// takes the top 20 bits of a SHA-256 digest, so an exact-value target is
/// expected to resolve within roughly 2^20 tries; the budget below gives an
/// exact-target failure probability of ~1e-8.
fn search_card(
    origin_fingerprint: Option<[u8; 4]>,
    origin_path: &str,
    network: NetworkKind,
    seed_byte: u8,
    target: impl Fn(u32) -> bool,
) -> (KeyCard, u32) {
    let path = DerivationPath::from_str(origin_path).expect("search_card: path parses");
    let xpub = synthetic_xpub(network, seed_byte, &path);
    const BUDGET: u32 = 20_000_000;
    for nonce in 0..BUDGET {
        let tie = nonce.to_be_bytes();
        let card = KeyCard::new(
            vec![tie],
            origin_fingerprint.map(Fingerprint::from),
            path.clone(),
            xpub,
        );
        let bytecode = encode_bytecode(&card).expect("search_card: encode_bytecode");
        let derived = derive_chunk_set_id(&bytecode);
        if target(derived) {
            return (card, derived);
        }
    }
    panic!("search_card: no matching nonce found within {BUDGET} tries");
}

/// One `legacy_twin_rows` fixture spec: `(name, description, ties,
/// origin_fingerprint, origin_path, network, seed_byte)`.
type LegacyTwinSpec = (
    &'static str,
    &'static str,
    [[u8; 4]; 1],
    Option<[u8; 4]>,
    &'static str,
    NetworkKind,
    u8,
);

/// Clean twins of three legacy shapes (V1/V2/V3): same `KeyCard` content as
/// their `fixtures()` counterparts, minted via the auto-derive `encode`
/// entry point (the production default-mint path) instead of a pinned
/// `chunk_set_id`, so `declared_csid == derived_csid` by construction.
fn legacy_twin_rows() -> Vec<Value> {
    let specs: [LegacyTwinSpec; 3] = [
        (
            "CT1_twin_of_V1_bip48_mainnet_1_tie_with_fp",
            "Clean twin of V1 (1-tie mainnet, BIP 48 segwit-v0 multisig): same \
             shape, declared_csid == derived_csid instead of a pinned legacy id.",
            [[0x11, 0x22, 0x33, 0x44]],
            Some([0xAA, 0xBB, 0xCC, 0xDD]),
            "48'/0'/0'/2'",
            NetworkKind::Main,
            0x01,
        ),
        (
            "CT2_twin_of_V2_bip84_mainnet_1_tie_with_fp",
            "Clean twin of V2 (1-tie mainnet, BIP 84 native-segwit single-sig): \
             same shape, declared_csid == derived_csid instead of a pinned legacy id.",
            [[0xC0, 0xFF, 0xEE, 0x00]],
            Some([0xDE, 0xAD, 0xBE, 0xEF]),
            "84'/0'/0'",
            NetworkKind::Main,
            0x02,
        ),
        (
            "CT3_twin_of_V3_bip48_testnet_1_tie_with_fp",
            "Clean twin of V3 (1-tie testnet, BIP 48 testnet multisig): same \
             shape, declared_csid == derived_csid instead of a pinned legacy id.",
            [[0x77, 0x88, 0x99, 0xAA]],
            Some([0x10, 0x20, 0x30, 0x40]),
            "48'/1'/0'/2'",
            NetworkKind::Test,
            0x03,
        ),
    ];
    specs
        .into_iter()
        .map(
            |(name, description, ties, fp, path_str, network, seed_byte)| {
                let path = DerivationPath::from_str(path_str).expect("legacy twin path parses");
                let xpub = synthetic_xpub(network, seed_byte, &path);
                let card = KeyCard::new(ties.to_vec(), fp.map(Fingerprint::from), path, xpub);
                let bytecode = encode_bytecode(&card).expect("legacy twin: encode_bytecode");
                let derived = derive_chunk_set_id(&bytecode);
                csid_row(name, description.to_string(), &card, derived, derived)
            },
        )
        .collect()
}

/// The walk's three seed cards (`design/WALK_chunk_set_id_2026-08-31.md`,
/// `design/SPEC_chunk_set_id_verification.md` "Vectors (R4)"): plate A
/// (`1b1ba`/`1b1ba`, clean), plate B (`ef12f`/`ef12f`, clean), and the
/// pinned crux card — the SAME content as plate B, re-minted with
/// `--chunk-set-id 0x12345` (`12345`/`ef12f`, mismatch) — the exact scenario
/// the walk measured seating SILENTLY on the happy path.
fn seed_card_rows() -> Vec<Value> {
    let (plate_a_card, plate_a_derived) = search_card(
        Some([0xA1, 0xA1, 0xA1, 0xA1]),
        "48'/0'/0'/2'",
        NetworkKind::Main,
        0x14,
        |id| id == 0x1B1BA,
    );
    let (plate_b_card, plate_b_derived) = search_card(
        Some([0xB2, 0xB2, 0xB2, 0xB2]),
        "48'/0'/0'/2'",
        NetworkKind::Main,
        0x15,
        |id| id == 0xEF12F,
    );

    let plate_a_row = csid_row(
        "SEED_plate_a_1b1ba",
        "Walk seed card 'plate A' — clean, content naturally derives 1b1ba.".to_string(),
        &plate_a_card,
        plate_a_derived,
        plate_a_derived,
    );
    let plate_b_row = csid_row(
        "SEED_plate_b_ef12f",
        "Walk seed card 'plate B' — clean, content naturally derives ef12f.".to_string(),
        &plate_b_card,
        plate_b_derived,
        plate_b_derived,
    );
    // The crux: plate B's IDENTICAL content, re-minted with an explicit
    // --chunk-set-id override that does not match its own derivation —
    // measured in the walk to seat SILENTLY on the happy path.
    let pinned_row = csid_row(
        "SEED_pinned_12345_ef12f",
        "Walk seed card 'pinned' — plate B's identical content, re-minted \
         with --chunk-set-id 0x12345 (mismatch; content still derives ef12f). \
         This is THE CRUX case the R2 warning exists for."
            .to_string(),
        &plate_b_card,
        0x12345,
        plate_b_derived,
    );

    vec![plate_a_row, plate_b_row, pinned_row]
}

/// One row per entry of `mk_codec::bytecode::STANDARD_PATHS` (currently 14:
/// 7 mainnet + 7 testnet), named `SP##_std_path_0x..` so
/// `tests/csid_ext_vectors.rs::standard_paths_table_fully_covered` can
/// assert 1:1 coverage against the live table length — a future 15th entry
/// trips THAT test rather than going silently uncovered (spec r4 L1-I1).
/// Each row is clean (declared_csid == derived_csid); the point is
/// coverage, not a mismatch story.
fn standard_path_rows() -> Vec<Value> {
    STANDARD_PATHS
        .iter()
        .enumerate()
        .map(|(i, (indicator, path_str))| {
            let path = DerivationPath::from_str(path_str).expect("STANDARD_PATHS entry parses");
            let network = if i < 7 {
                NetworkKind::Main
            } else {
                NetworkKind::Test
            };
            let seed_byte = 0x40u8.wrapping_add(i as u8);
            let xpub = synthetic_xpub(network, seed_byte, &path);
            let tie = [0x53, 0x50, i as u8, *indicator];
            let card = KeyCard::new(
                vec![tie],
                Some(Fingerprint::from([0x50, 0x50, i as u8, *indicator])),
                path,
                xpub,
            );
            let bytecode = encode_bytecode(&card).expect("standard-path row: encode_bytecode");
            let derived = derive_chunk_set_id(&bytecode);
            let name = format!("SP{:02}_std_path_0x{indicator:02x}", i + 1);
            let description = format!(
                "STANDARD_PATHS coverage row {} of {} — indicator 0x{indicator:02x} -> {path_str}. \
                 Clean (declared_csid == derived_csid); exists so a future table entry trips \
                 standard_paths_table_fully_covered.",
                i + 1,
                STANDARD_PATHS.len()
            );
            csid_row(&name, description, &card, derived, derived)
        })
        .collect()
}

/// Ten rows for one-byte indicators of the short form (`SB##`), network by the
/// coin type. Each row is clean (declared_csid == derived_csid).
fn one_byte_short_path_rows() -> Vec<Value> {
    [0x08u8, 0x0a, 0x0b, 0x18, 0x1a, 0x1b, 0x40, 0x5f, 0x60, 0x7f]
        .into_iter()
        .enumerate()
        .map(|(i, indicator)| {
            let path = lookup_short_indicator(indicator).expect("a one-byte indicator");
            let network = match path.into_iter().nth(1) {
                Some(ChildNumber::Hardened { index: 0 }) => NetworkKind::Main,
                _ => NetworkKind::Test,
            };
            let name = format!("SB{:02}_one_byte_path_0x{indicator:02x}", i + 1);
            let description =
                format!("One-byte short path row: indicator 0x{indicator:02x}, m/{path}. Clean.");
            short_path_row(
                &name,
                description,
                [0x53, 0x42, i as u8, indicator],
                [0x52, 0x52, i as u8, indicator],
                path,
                network,
                0x80 + i as u8,
            )
        })
        .collect()
}

/// One row for each row of `ACCOUNT_PATHS` (`SH##`), at account 1; `0x29` and
/// `0x39` at 32, the first seat that needs a number.
fn account_short_path_rows() -> Vec<Value> {
    ACCOUNT_PATHS
        .iter()
        .enumerate()
        .map(|(i, &(indicator, purpose, coin, last))| {
            let account = if matches!(indicator, 0x29 | 0x39) {
                32
            } else {
                1
            };
            let mut text = format!("{purpose}'/{coin}'/{account}'");
            if let Some(last) = last {
                text.push_str(&format!("/{last}'"));
            }
            let path = DerivationPath::from_str(&text).expect("ACCOUNT_PATHS path parses");
            let network = if coin == 0 {
                NetworkKind::Main
            } else {
                NetworkKind::Test
            };
            let name = format!("SH{:02}_account_path_0x{indicator:02x}", i + 1);
            let description = format!(
                "ACCOUNT_PATHS coverage row: indicator 0x{indicator:02x}, m/{path}. Clean."
            );
            short_path_row(
                &name,
                description,
                [0x53, 0x48, i as u8, indicator],
                [0x51, 0x51, i as u8, indicator],
                path,
                network,
                0x60 + i as u8,
            )
        })
        .collect()
}

/// A clean csid_ext row of a card with its path in the short form.
fn short_path_row(
    name: &str,
    description: String,
    tie: [u8; 4],
    origin_fingerprint: [u8; 4],
    path: DerivationPath,
    network: NetworkKind,
    seed_byte: u8,
) -> Value {
    let xpub = synthetic_xpub(network, seed_byte, &path);
    let mut card = KeyCard::new(
        vec![tie],
        Some(Fingerprint::from(origin_fingerprint)),
        path,
        xpub,
    );
    card.short_path = true;
    let bytecode = encode_bytecode(&card).expect("short-path row: encode_bytecode");
    let derived = derive_chunk_set_id(&bytecode);
    csid_row(name, description, &card, derived, derived)
}

/// At least one row whose derived id is `< 0x10000` (r4 L1-I2), so
/// `{:05x}`'s leading-zero rendering is exercised — none of the named seed
/// cards (`1b1ba`/`ef12f`/`12345`) has a leading zero digit.
fn leading_zero_row() -> Value {
    let (card, derived) = search_card(
        Some([0x70, 0x71, 0x72, 0x73]),
        "86'/0'/0'",
        NetworkKind::Main,
        0x22,
        |id| id < 0x10000,
    );
    csid_row(
        "LZ1_derived_below_0x10000",
        format!(
            "Clean row whose derived id ({derived:05x}) is below 0x10000, exercising the \
             {{:05x}} leading-zero rendering path (r4 L1-I2)."
        ),
        &card,
        derived,
        derived,
    )
}

fn csid_ext_document() -> Value {
    let mut rows: Vec<Value> = Vec::new();
    rows.extend(legacy_twin_rows());
    rows.extend(seed_card_rows());
    rows.extend(standard_path_rows());
    rows.extend(one_byte_short_path_rows());
    rows.extend(account_short_path_rows());
    rows.push(leading_zero_row());
    json!({
        "family_token": mk_codec::GENERATOR_FAMILY,
        "rows": rows,
        "schema": 1,
    })
}

/// Serialize a pre-built `Value` document with the corpus's canonicality
/// discipline (2-space indent, lowercase hex already enforced upstream,
/// LF line endings, trailing newline) and write it to `path`. Returns the
/// bytes written.
fn write_json_document(document: &Value, path: &PathBuf) -> Vec<u8> {
    let mut buf: Vec<u8> = Vec::new();
    serde_json::to_writer_pretty(&mut buf, document)
        .expect("serializing pre-built Value cannot fail");
    buf.push(b'\n');
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create vector output directory");
    }
    let mut out = fs::File::create(path).expect("create output file");
    out.write_all(&buf).expect("write vector JSON");
    out.flush().expect("flush vector JSON");
    buf
}

/// File name of the csid_ext corpus, always written beside the primary output.
const CSID_EXT_FILE_NAME: &str = "csid_ext_v0.1.json";

fn main() {
    // Resolve --output (default: crates/mk-codec/src/test_vectors/v0.1.json
    // relative to the workspace root, which is the cwd when run via cargo).
    let mut args = env::args().skip(1);
    let mut output_path: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--output" | "-o" => {
                output_path = Some(PathBuf::from(
                    args.next().expect("--output requires a path"),
                ));
            }
            other => panic!("unrecognised argument: {other}"),
        }
    }
    let output_path =
        output_path.unwrap_or_else(|| PathBuf::from("crates/mk-codec/src/test_vectors/v0.1.json"));

    // Rule A: refuse an --output that is itself the csid_ext sibling, before
    // anything is built, created or written.
    if output_path.file_name() == Some(std::ffi::OsStr::new(CSID_EXT_FILE_NAME)) {
        eprintln!(
            "gen_mk_vectors: refused: --output {} is named {CSID_EXT_FILE_NAME}, the csid_ext file this tool writes beside it; nothing was written",
            output_path.display()
        );
        std::process::exit(64);
    }

    let vectors_json: Vec<Value> = fixtures().iter().map(fixture_to_value).collect();
    let document = json!({
        "schema": 2,
        "family_token": mk_codec::GENERATOR_FAMILY,
        "vectors": vectors_json,
    });
    let vector_count = vectors_json.len();
    let v01_bytes = write_json_document(&document, &output_path);

    // csid_ext_v0.1.json is always written beside the primary output file,
    // whatever --output says. An --output with that name is refused above
    // (exit 64); an --output that is the same file under another name is
    // caught by the read-back below (exit 1).
    let csid_ext_path = output_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join(CSID_EXT_FILE_NAME);
    let csid_ext_doc = csid_ext_document();
    let csid_ext_row_count = csid_ext_doc["rows"]
        .as_array()
        .expect("csid_ext rows is array")
        .len();
    let csid_ext_bytes = write_json_document(&csid_ext_doc, &csid_ext_path);

    // Rule B: the vectors file must still hold what was written to it.
    let read_back = fs::read(&output_path).expect("read back vector output");
    if read_back != v01_bytes {
        eprintln!(
            "gen_mk_vectors: error: {} no longer holds the {vector_count} vectors after {} was written; it is the same file as {} or was changed meanwhile",
            output_path.display(),
            csid_ext_path.display(),
            csid_ext_path.display()
        );
        std::process::exit(1);
    }

    eprintln!(
        "wrote {vector_count} vectors to {} ({} bytes)",
        output_path.display(),
        v01_bytes.len()
    );
    eprintln!(
        "wrote {csid_ext_row_count} csid_ext rows to {} ({} bytes)",
        csid_ext_path.display(),
        csid_ext_bytes.len()
    );
}
