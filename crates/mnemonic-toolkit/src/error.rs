//! ToolkitError + exit_code() + per-source From impls.
//!
//! Realizes SPEC §6.1 (exit-code table), §6.2 (ToolkitError enum),
//! §6.3 (exit-code mapping), §6.4.0 (routing principle).

use serde_json::json;

#[derive(Debug)]
#[non_exhaustive]
pub enum ToolkitError {
    BadInput(String),
    Bip39(bip39::Error),
    /// SPEC §4.11.b BIP-388 distinct-key violation at bundle creation. Exit 2.
    /// `i` and `j` are the colliding slot indices (i < j) under
    /// `(xpub.to_string(), path)` typed-`DerivationPath` equality per §4.11.b
    /// (`h`/`'`-notation folds; mirrors the `cmd::bundle` twin comment).
    Bip388Distinctness {
        i: u8,
        j: u8,
    },
    /// SPEC §4.11.c BIP-388 distinct-key violation at verify-bundle. Exit 4.
    /// Re-emitted from `check_key_vector_distinctness` post-binding under
    /// verify-bundle (different exit code + message vs `Bip388Distinctness`).
    Bip388VerifyDistinctness,
    Bitcoin(BitcoinErrorKind),
    /// v0.31.0 — `mnemonic import-wallet --format bsms --bsms-encryption-token <FILE|->`
    /// decrypted a BIP-129 encryption-envelope wire blob but the HMAC-SHA256
    /// MAC verify failed: either the supplied TOKEN is wrong, or the wire
    /// blob has been tampered with. Per BIP-129 §Encryption (Encrypt-and-MAC
    /// ordering), the MAC is recomputed over decrypted plaintext and
    /// compared to the received MAC (first 32 bytes of wire). Exit 2 —
    /// authentication-class refusal (typed per FOLLOWUP body recommendation).
    BsmsMacMismatch {
        token_len_hex: usize,
    },
    /// v0.27.0 — `mnemonic import-wallet --bsms-round1 <FILE>` parsed a
    /// blob that does not meet BIP-129 §Round 1 record syntax (line count
    /// != 5 after CRLF normalize, line 1 != `BSMS 1.0`, malformed line-3
    /// KEY field, malformed line-5 base64 SIG, line-4 description carries
    /// `\n` or `\r`, etc.). Exit 2 — parse-class error.
    BsmsRound1Malformed {
        reason: String,
    },
    /// v0.27.0 — BIP-129 §Round 1 BIP-322 ECDSA recoverable signature
    /// verification failed: signature recovered to a different pubkey than
    /// the one declared on the record's line 3, OR recovery itself failed.
    /// Exit 2 — explicit failure (NOT a stderr NOTICE; the user opted into
    /// verify by supplying `--bsms-round1` + `--bsms-verify-strict`).
    BsmsSignatureMismatch {
        record_index: usize,
        signer_pubkey: String,
        reason: String,
    },
    /// Import-side parity of `BsmsTaprootRefused`. v0.28.7+: refused at
    /// `BsmsParser::parse` entry. No `script_type` field — the import parser
    /// has no `WalletScriptType` in scope at parse time (see
    /// `design/cycle-3-p0-recon.md` Slug 1 lock α).
    BsmsTaprootImportRefused,
    /// v0.28.0 P8B (plan-doc §S.8) — `mnemonic export-wallet --format bsms`
    /// refused because the requested template / descriptor resolves to a
    /// taproot script-type (`P2tr` / `P2trMulti`). BIP-129 §1 prerequisites
    /// pre-date BIP-386 — there is no published canonicalization for taproot
    /// descriptors in the BSMS Round-2 wire shape. The carried `script_type`
    /// drives the per-script-type discriminator in the rendered message
    /// (P2tr → singlesig hint; P2trMulti → multisig hint). Real emit is
    /// tracked at FOLLOWUP `bsms-taproot-emit` (upstream-blocked).
    ///
    /// Exit 2 (parse / refusal class) — same routing as the prior
    /// `ToolkitError::BadInput` text this variant replaces at
    /// `wallet_export/bsms.rs:emit`.
    BsmsTaprootRefused {
        script_type: crate::wallet_export::WalletScriptType,
    },
    /// `build-descriptor` spec parse / input error (bad JSON, unknown field,
    /// unsupported schema_version, stdin/file read failure). Exit 2.
    BuildDescriptorSpec(String),
    /// SPEC §6.1 exit-4 verify-bundle mismatch variant. `card` identifies the
    /// mismatching card (e.g., "mk1", "md1", or "mk1[N]" for multisig cosigner N).
    #[allow(dead_code)]
    BundleMismatch {
        card: String,
        message: String,
    },
    /// v0.26.0 compare-cost subcommand error. SPEC §9.
    CompareCost(crate::cost::CompareCostError),
    /// SPEC_convert_v0_6.md §3 / §4 refusal — convert subcommand rejects
    /// a (from, to) pair as cryptographically unrecoverable, sibling-pivot,
    /// or otherwise invalid. Exit 2.
    ConvertRefusal(String),
    /// SPEC §6.2 v0.2 cosigner-spec parse error
    /// (`--cosigner=<xpub>:<fp>:<path>`). Exit 1.
    #[allow(dead_code)]
    CosignerSpec {
        cosigner_idx: usize,
        message: String,
    },
    /// SPEC §6.2 v0.2 cosigners-file (JSON) parse error. Exit 1.
    #[allow(dead_code)]
    CosignersFile {
        message: String,
    },
    /// v0.36.0 `mnemonic decode-address` — the supplied string is not a valid
    /// Bitcoin address (bad prefix/HRP/checksum). Exit 1. Public-data utility,
    /// no secrets.
    DecodeAddress(String),
    /// SPEC_derive_child_v0_7.md §4 / §7 — non-zero `--length` supplied to
    /// an app whose output is fixed-size (`hd-seed`, `xprv`). Exit 2.
    DeriveChildLengthNotApplicable,
    /// SPEC_derive_child_v0_7.md §7 — `--length <N>` falls outside the
    /// per-app valid range. Exit 2.
    DeriveChildLengthOutOfRange {
        app: &'static str,
        length: u32,
        valid_text: &'static str,
    },
    /// SPEC_derive_child_v0_7.md §7 — `--application rsa|rsa-gpg` deferred
    /// pending rsa-crate stability (RUSTSEC-2023-0071 unpatched as of v0.8.0).
    /// `dice` shipped in v0.8 Phase 7. Exit 2.
    DeriveChildUnsupportedApp,
    /// SPEC §6.7 descriptor parse error (lex/resolve/walk failure). Exit 2.
    /// Distinct from `ModeViolation` (SPEC §6.9, flag-combination errors):
    /// `DescriptorParse` covers descriptor *content* failures.
    DescriptorParse(String),
    /// verify-bundle descriptor mode: the completed keyed wallet failed to
    /// re-parse. Exit 4 (BundleMismatch tier).
    ///
    /// **v0.97.0: believed UNREACHABLE, retained defensively.** Descriptor
    /// INPUT errors (lex/resolve/parse, unreadable `--descriptor-file`,
    /// unsupported `--slot` subkeys) now exit 2 (`DescriptorParse`), matching
    /// `bundle`. `parse_descriptor` is deterministic in its string argument, so
    /// the post-binding re-parse cannot fail once the canonicity probe has
    /// succeeded on the identical string; a failure would indicate
    /// toolkit-internal parse non-determinism. The earlier doc scoped this to a
    /// "preserved descriptor" from an artifact — no such descriptor ever reaches
    /// these sites (`verify-bundle` has no `--from-import-json`, and
    /// `--bundle-json` never populates `descriptor`). Not presented in
    /// user-facing docs as a live exit-4 meaning.
    DescriptorReparseFailed {
        detail: String,
    },
    /// v0.26.0 wallet-import cycle — cross-cutting `@env:<VAR>` sentinel
    /// resolution failed. Either the env-var was unset (`Unset`) or the
    /// `<VAR>` token failed POSIX env-var-name validation (`InvalidName`).
    /// Exit 1 (Tier-1, user-input class) per SPEC_wallet_import_v0_26_0.md §2.3.
    /// Carries the offending `--flag` name for stderr disambiguation across
    /// the 6 secret-flag surfaces enumerated in SPEC §3.1.
    EnvVarMissing {
        flag: String,
        var: String,
        reason: EnvVarMissingReason,
    },
    /// SPEC_export_wallet_v0_7.md §7 — sparrow / specter format stub. Exit 2.
    /// v0.8.1 Phase 2 + Phase 3 promoted Sparrow + Specter to real formats;
    /// no construction site remains in the codebase. Variant retained for
    /// future per-vendor stub introductions (would otherwise be a breaking
    /// removal from a `#[non_exhaustive]` enum).
    #[allow(dead_code)]
    ExportWalletFormatStub(&'static str),
    /// SPEC_export_wallet_v0_8.md §4 — missing-info refusal. Each per-format
    /// emitter's `collect_missing` returns the set of `MissingField` entries
    /// it cannot synthesize from the supplied slots/descriptor; this variant
    /// transports them to the `user_text()` arm which routes through
    /// `crate::wallet_export::build_missing_fields_refusal` (the sole site of
    /// message construction per §4). Exit 2.
    #[allow(dead_code)] // Phase 0 adds the variant; Phase 1+ emitters return it.
    ExportWalletMissingFields {
        format: &'static str,
        missing: Vec<crate::wallet_export::MissingField>,
    },
    /// SPEC_export_wallet_v0_7.md §3 watch-only refusal — phrase / entropy /
    /// xprv / wif slot supplied to `export-wallet`. Exit 2.
    ExportWalletSecretInput,
    #[allow(dead_code)]
    /// SPEC_export_wallet_v0_7.md §4 — taproot multisig templates
    /// (`tr-multi-a`, `tr-sortedmulti-a`) are not yet supported by
    /// `mnemonic export-wallet` because constructing `tr(<internal-key>,
    /// multi_a(...))` requires picking an internal-key designation (NUMS vs
    /// key-path key); deferred to v0.8. Exit 2. The `&'static str` payload is
    /// the offending template name (`"tr-multi-a"` or `"tr-sortedmulti-a"`).
    ExportWalletTaprootMultisigUnsupported(&'static str),
    /// SPEC cycle-2 H10 — the electrum / coldcard / jade multisig file formats
    /// are BIP-67 sortedmulti-only (no field to express literal `multi(...)`
    /// key order), so exporting an UNSORTED `wsh-multi` / `sh-wsh-multi` to them
    /// would silently coerce to sortedmulti → different witnessScript/address.
    /// Refuse, pointing to a faithful format (descriptor / bitcoin-core /
    /// sparrow). Exit 2. The `format` payload is the offending format name
    /// (`"electrum"` / `"coldcard"` / `"coldcard-multisig"` / `"jade"`).
    ExportWalletUnsortedMultisigUnsupported {
        format: &'static str,
    },
    FutureFormat {
        source: &'static str,
        detail: String,
    },
    /// v0.24.0 §2.C.1 (D34/I5 fold) — a typed `--ms1` / `--mk1` / `--md1`
    /// flag was supplied a value whose HRP prefix does not match the flag's
    /// expected codec. Toolkit-internal validation (not a clap parser
    /// callback) executed at the top of `repair::run` / `inspect::run`.
    /// Distinct from `RepairError::HrpMismatch` (which reports a chunk index
    /// after entering the repair pipeline); this variant reports the
    /// offending flag name so the user sees `--ms1` vs `--mk1` in the error.
    /// Exit 2 (user-input class).
    HrpMismatch {
        flag: &'static str,
        expected: &'static str,
        got: String,
    },
    /// v0.26.0 — sniff returned 0 or ≥2 format matches; user must supply
    /// `--format`. Tier-1 (exit 1). Emitted by `cmd::import_wallet::run` via
    /// `wallet_import::sniff::sniff_format` dispatch (`SniffOutcome::Ambiguous`
    /// / `NoMatch` arms).
    #[allow(dead_code)]
    ImportWalletAmbiguousFormat(String),
    /// v0.26.0 — `--format <X>` supplied but `<X>::sniff` returned false (and
    /// some other parser's sniff matched the blob). Tier-1 (exit 1). Emitted
    /// by `cmd::import_wallet::run` when the user-supplied `--format` conflicts
    /// with the sniff outcome.
    #[allow(dead_code)]
    ImportWalletFormatMismatch {
        supplied: String,
        sniffed: String,
    },
    /// v0.34.6 — `import-wallet --network <X>` requested a network in a
    /// different coin-type class than the imported blob's coin-type-derived
    /// network. The blob's xpub prefix is coin-type-bound (coin-type-1 ↔
    /// testnet/signet/regtest; coin-type-0 ↔ mainnet), so cross-class
    /// re-binding would contradict the key material. Tier-1 (exit 1).
    ImportWalletNetworkClassMismatch {
        requested: String,
        parsed_coin_type: u32,
    },
    /// v0.26.0 wallet-import cycle — blob parse failed (BIP-380 checksum,
    /// header line, descriptor body, JSON shape, etc.). Tier-2 (exit 2) per
    /// SPEC_wallet_import_v0_26_0.md §2.3. Carries an opaque detail message
    /// constructed at the parser site; the rendered template prepends
    /// `error: import-wallet: <format>: parse error:` via `message()`.
    /// Emitted by `wallet_import::bsms::BsmsParser::parse` and
    /// `wallet_import::bitcoin_core::BitcoinCoreParser::parse`.
    #[allow(dead_code)]
    ImportWalletParse(String),
    /// v0.26.0 — `--ms1` / `--slot @N.phrase=` seed overlay supplied entropy
    /// whose derived xpub at the blob-declared origin path does not match the
    /// blob's xpub for the same cosigner. Tier-4 (exit 4); mirrors
    /// `BundleMismatch` semantics. Emitted by `wallet_import::overlay::apply_seed_overlay`.
    #[allow(dead_code)]
    ImportWalletSeedMismatch {
        cosigner_index: usize,
        derived_xpub: String,
        blob_xpub: String,
        path: String,
    },
    /// v0.26.0 — post-parse watch-only invariant violation: a parser produced
    /// a `ParsedImport` whose cosigner at index `usize` carries `Some(entropy)`.
    /// This is an internal-bug guard (every `WalletFormatParser::parse` impl
    /// constructs watch-only cosigners). Tier-2 (exit 2). Mirrors
    /// `ExportWalletSecretInput` discipline. Emitted by
    /// `wallet_import::mod::validate_watch_only_resolved`.
    #[allow(dead_code)]
    ImportWalletWatchOnlyViolation(usize),
    /// v0.26.0 — Bitcoin Core `listdescriptors` returned an xprv-bearing
    /// descriptor (called with the `true` argument). Refuse: re-run with the
    /// xpub-only variant. Tier-2 (exit 2). Emitted by
    /// `wallet_import::bitcoin_core::BitcoinCoreParser::parse`.
    #[allow(dead_code)]
    ImportWalletXprvForbidden,
    /// v0.22.0 repair feature — std::io::Error from emit_repair_report
    /// writes to stdout/stderr. Exit 1 (generic toolkit failure).
    Io(std::io::Error),
    /// An md1 `descriptor-mnemonic` CARD was passed where a raw descriptor is
    /// expected (`export-wallet`/`bundle` `--descriptor`). md1 is an engraved
    /// card, not a descriptor — decode it first. `surface` names the CLI context.
    Md1CardNotADescriptor {
        surface: &'static str,
    },
    MdCodec(md_codec::Error),
    MkCodec(mk_codec::Error),
    ModeViolation {
        // mode/flag are read by `details()` for SPEC §5.5 JSON output (wired in v0.1+ JSON path).
        #[allow(dead_code)]
        mode: &'static str,
        #[allow(dead_code)]
        flag: &'static str,
        message: &'static str,
    },
    MsCodec(ms_codec::Error),
    /// SPEC §6.2 v0.2 multisig configuration error (threshold/cosigner-count
    /// out of range, k > n, etc.). Exit 1 (user-input).
    #[allow(dead_code)]
    MultisigConfig {
        message: String,
    },
    /// A decoded key's NetworkKind (mainnet vs testnet/signet/regtest)
    /// disagrees with the asserted network (coin-type-derived, `--network`, or
    /// a WIF's own network byte). cycle-5 S-NET: fail-closed network-provenance
    /// invariant, wired at import/convert/export sites via
    /// `network::assert_network_agrees`. Exit 2 (user-input / funds-safety).
    NetworkMismatch {
        decoded_network: &'static str,
        expected_network: &'static str,
        context: &'static str,
    },
    /// A nostr key (`npub`/`nsec` NIP-19 bech32 or 64-hex) failed to decode or
    /// validate (bad bech32/HRP/length, not-on-curve x-only, out-of-range scalar).
    NostrKeyParse(String),
    /// `convert --phrase-out-dir`: an entry is already at the file's name and
    /// it is not the same bytes (a different file, a symlink, a FIFO, a
    /// directory, an oversized file). Nothing is written. Exit 1.
    PhraseFileExists {
        path: String,
        reason: String,
    },
    /// v0.75.0 `mnemonic inspect <md1>` — the canonical
    /// `md_codec::descriptor_to_template` renderer (relocated into md-codec
    /// 0.40.0) refused to render the keyless `@N` wallet-policy template for a
    /// decoded md1 `Descriptor`. A SEPARATE type from `md_codec::Error` (a
    /// text-render failure is not a wire/decode error), so it does NOT touch the
    /// exhaustive `md_codec_exit_code` match. The render `Err` arms are
    /// structural guards that never fire on a decoder-produced `Descriptor`;
    /// kept fail-closed. Display-only of PUBLIC descriptor material — no secret
    /// surface. Exit 2 (render/format-refusal class, alongside the codec
    /// decode-rejects). `details()` adds NO arm (`_ => None`).
    Render(md_codec::RenderError),
    /// v0.22.0 repair feature — user-input class (exit 2). Wraps every
    /// `RepairError` variant (EmptyInput / HrpMismatch / TooManyErrors /
    /// UnparseableInput).
    Repair(crate::repair::RepairError),
    /// v0.22.0 repair feature — auto-fire short-circuit signal (exit 5).
    /// Synthesized by `repair::try_repair_and_short_circuit` on
    /// repair-success; `?`-propagated through the helper hierarchy up to
    /// the run() boundary; main.rs special-cases this variant to suppress
    /// the Display impl from writing to stderr (per plan-doc R2 I1 — the
    /// repair report already wrote a clean stderr summary; appending the
    /// Display text would be confusing noise).
    RepairShortCircuit {
        exit_code: u8,
    },
    /// `restore` reference cross-check failed: derived material ≠ supplied
    /// `--expect-*` (or, future, cosigner slot). Exit 4 (verify/mismatch tier,
    /// alongside `BundleMismatch`/`ImportWalletSeedMismatch`). Surfaced via
    /// `message()` only (no `details()` JSON-error envelope — SPEC I3).
    RestoreMismatch {
        reference: &'static str,
        derived: String,
        expected: String,
        slot: Option<u8>,
    },
    /// v0.35.0 — `mnemonic silent-payment` BIP-352 receiver-address derivation
    /// failure: a non-seed-bearing secret (WIF/minikey), the reserved `m=0`
    /// change label, or a derivation/label-tweak error. Exit 1 (parse/usage
    /// class, like `NostrKeyParse`).
    SilentPayment(String),
    /// SPEC §6.6 row 4 (conflict) / row 8 (gap) / §6.6.b (invalid subkey set)
    /// `--slot @N.<subkey>=<value>` validation violation at bundle creation.
    /// Exit 2. Wired into `bundle_run` in Phase C.
    #[allow(dead_code)]
    SlotInputViolation {
        /// "conflict" | "gap" | "invalid-set" | "duplicate-subkey" | "language-conflict"
        /// | "path-mismatch" | "missing-origin".
        kind: &'static str,
        message: String,
    },
    /// #28 phase 1 — `bundle --md1-form=template` was requested for a
    /// descriptor shape the keyless single-sig template form does not support:
    /// either `descriptor.n > 1` (multisig) or the shape is not one of the three
    /// origin-elidable single-sig template types (`cli_template_from_tree(&tree)`
    /// is `None` — a non-canonical wrapper, a custom origin, bare wsh, or bip49
    /// nested segwit `sh(wpkh)`). The keyless template MUST be origin-elidable and
    /// single-sig to be byte-shareable. NB (md-codec 0.41.0+): bip49 `sh(wpkh)` is
    /// now `canonical_origin=Some`, so `canonical_origin` alone no longer
    /// classifies it — `cli_template_from_tree` (no `Sh` arm) is the gate that
    /// still refuses it (intentional divergence). Use `--md1-form=policy` for
    /// these shapes. Exit 2.
    TemplateFormUnsupportedShape {
        message: String,
    },
    /// v0.24.0 §2.C.1 (D34/I5 fold) — a positional `<STRING>` argument did
    /// not begin with a recognized HRP prefix (`ms1` / `mk1` / `md1`). Exit 2.
    UnknownHrp {
        got: String,
        expected_one_of: Vec<&'static str>,
    },
    /// v0.36.0 `mnemonic verify-message` — message-signature verification
    /// could not be performed (bad address, undecodable signature, or
    /// `--format legacy` on a non-P2PKH address). Exit 1. A cleanly-decoded
    /// signature that simply does NOT verify is NOT this error — that path
    /// emits a structured `valid:false` result. Public-data, no secrets.
    VerifyMessage(String),
    /// P6 `mnemonic word-card` — the Word-Card value engine (`wc-codec`)
    /// refused to encode or decode. Wraps every [`wc_codec::WcError`] variant
    /// (header-CRC / integrity-tag / RS-budget / sync / RAID refusals, unknown
    /// word, truncation-beyond-repair, invalid params). Word Cards carry PUBLIC
    /// material (xpub / descriptor) — no secrets. Exit 2: every `WcError` is a
    /// format/structural refusal in the same class as the codec decode-rejects
    /// (and the funds-safety nets — `IntegrityMismatch` / `Uncorrectable` —
    /// MUST refuse with a non-zero exit, NEVER return a wrong payload).
    WordCard(wc_codec::WcError),
    /// v0.26.0 `mnemonic xpub-search` — no match found in the searched
    /// candidate set. Exit 4 (sibling to `BundleMismatch` /
    /// `Bip388VerifyDistinctness` — search-target mismatch class).
    /// `mode` distinguishes which xpub-search mode emitted (one of
    /// `"path-of-xpub"`, `"account-of-descriptor"`, `"address-of-xpub"`,
    /// `"passphrase-of-xpub"`); `searched` reports the count of
    /// **candidate-comparisons performed** (work done), not unique
    /// child-addresses derived. Formula:
    ///   - descriptor modes: `paths × accounts × cosigners`
    ///   - address mode: `n_targets × gap_limit × chains` (per-target
    ///     scan over the shared rendered-address Vec; one comparison per
    ///     (target, address) pair)
    ///
    /// The per-target JSON envelope fields `scanned_external` /
    /// `scanned_internal` (on `AddressResultJson::NoMatch` entries inside
    /// `AddressOfXpubResult.results`) report unique child-addresses derived
    /// per-target (i.e., `gap_limit × chains`).
    XpubSearchNoMatch {
        mode: &'static str,
        searched: usize,
    },
    /// `xpub-search passphrase-of-xpub --passphrase-candidates-file`: no
    /// candidate passphrase in the file produced the target xpub. Distinct
    /// from `XpubSearchNoMatch` so the message advises "add more candidates",
    /// not "widen --max-account". `candidates_tried` = #non-blank lines tried.
    XpubSearchPassphraseCandidatesExhausted {
        candidates_tried: usize,
    },
    /// `xpub-search address-of-seed`: a refusal that needs user input (a slot
    /// without a key, more keys than slots, the same seed twice, private-key
    /// material, a second stdin reader, a count above the ceiling, ...).
    /// SPEC_xpub_search_address_of_seed §5. Also every xpub-search verb's
    /// malformed `--add-path`. Exit 2. The message starts with the verb
    /// (`address-of-seed: …`) and never carries a secret value.
    XpubSearchRefusal(String),
    /// `xpub-search address-of-seed`: a wallet was found but must be verified
    /// (`twin`, `split`, `unmatched`, `path_unrecordable`, `origin_unknown`,
    /// `cap`). The report is already on stdout. Exit 4.
    XpubSearchUnverified {
        reasons: Vec<&'static str>,
    },
}

/// v0.26.0 — reason discriminant for `ToolkitError::EnvVarMissing`. Drives the
/// two distinct stderr message templates per SPEC_wallet_import_v0_26_0.md §2.4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvVarMissingReason {
    /// The `@env:VAR` syntax was well-formed but the variable is unset.
    Unset,
    /// The variable is set but its value is not valid UTF-8 (F-687 fold 1,
    /// review N1: it used to be reported as "not set").
    NotUnicode,
    /// The `<VAR>` token failed the POSIX env-var-name regex
    /// `[A-Z_][A-Z0-9_]*` (e.g., `@env:foo bar`, `@env:1FOO`, `@env:lowercase`).
    InvalidName,
}

impl From<crate::repair::RepairError> for ToolkitError {
    fn from(e: crate::repair::RepairError) -> Self {
        ToolkitError::Repair(e)
    }
}

#[derive(Debug)]
pub enum BitcoinErrorKind {
    Bip32(bitcoin::bip32::Error),
    #[allow(dead_code)]
    XpubParse(String),
    FingerprintParse(String),
}

/// SPEC §6.4.3 routing (delegates to ms-cli's §6.1.1 dispatch table).
/// `ReservedTagNotEmittedInV01` is intercepted by `From` to `FutureFormat` (exit 3).
fn ms_codec_exit_code(e: &ms_codec::Error) -> u8 {
    match e {
        ms_codec::Error::Codex32(_)
        | ms_codec::Error::UnexpectedStringLength { .. }
        | ms_codec::Error::PayloadLengthMismatch { .. } => 1,
        ms_codec::Error::WrongHrp { .. }
        | ms_codec::Error::ThresholdNotZero { .. }
        | ms_codec::Error::ShareIndexNotSecret { .. }
        | ms_codec::Error::TagInvalidAlphabet { .. }
        | ms_codec::Error::UnknownTag { .. }
        | ms_codec::Error::ReservedPrefixViolation { .. }
        // v0.2 K-of-N (SPEC_ms_v0_2_kofn §4 R0-m3): a consume path handed a
        // share, or the secret-at-S handed to combine, is a FORMAT VIOLATION
        // (the string is well-formed codex32 but the wrong shape/kind for the
        // op) → exit 2, mirroring ms-cli's `FormatViolation`. The split-side
        // `InvalidThreshold`/`InvalidShareCount` are user-input (BadInput,
        // exit 1) and fall through to the wildcard below — matching ms-cli.
        | ms_codec::Error::IsShareNotSingleString { .. }
        | ms_codec::Error::SecretShareSuppliedToCombine
        // cycle-4 M6 (ms-codec 0.5.0): a combine over a same-id but
        // INCONSISTENT share set (shares from different splits sharing
        // hrp/id/threshold/length) — would have silently produced a WRONG
        // secret pre-0.5.0. This is a funds-safety FORMAT VIOLATION → exit 2,
        // alongside the other combine-family rejects. The enum is
        // `#[non_exhaustive]`, so this is a SILENT fallthrough (the `_ => 1`
        // wildcard would otherwise absorb it) — the arm is explicit by design.
        | ms_codec::Error::InconsistentShareSet => 2,
        // ReservedTagNotEmittedInV01 is intercepted by From → FutureFormat.
        _ => 1,
    }
}

/// SPEC §6.4.4 routing. `UnsupportedVersion` is intercepted by `From` to `FutureFormat`.
fn mk_codec_exit_code(e: &mk_codec::Error) -> u8 {
    match e {
        mk_codec::Error::InvalidStringLength(_)
        | mk_codec::Error::InvalidChar { .. }
        | mk_codec::Error::BchUncorrectable(_) => 1,
        mk_codec::Error::InvalidHrp(_)
        | mk_codec::Error::MixedCase
        | mk_codec::Error::UnsupportedCardType(_)
        | mk_codec::Error::MalformedPayloadPadding
        | mk_codec::Error::ChunkSetIdMismatch
        | mk_codec::Error::ChunkedHeaderMalformed(_)
        | mk_codec::Error::MixedHeaderTypes
        | mk_codec::Error::CrossChunkHashMismatch
        | mk_codec::Error::ReservedBitsSet
        | mk_codec::Error::InvalidPolicyIdStubCount
        | mk_codec::Error::InvalidPathIndicator(_)
        | mk_codec::Error::PathTooDeep(_)
        | mk_codec::Error::InvalidPathComponent(_)
        | mk_codec::Error::InvalidXpubVersion(_)
        | mk_codec::Error::InvalidXpubPublicKey(_)
        | mk_codec::Error::UnexpectedEnd
        | mk_codec::Error::TrailingBytes
        | mk_codec::Error::CardPayloadTooLarge { .. } => 2,
        mk_codec::Error::XpubOriginPathMismatch { .. } => 2,
        // UnsupportedVersion is intercepted by From → FutureFormat.
        _ => 1,
    }
}

/// SPEC §6.4.5 routing. md_codec::Error is NOT `#[non_exhaustive]`; match is exhaustive.
/// `WireVersionMismatch` is intercepted by `From` to `FutureFormat` (exit 3).
///
/// v0.30 wire-format clean break (md-codec) removed `ReservedHeaderBitSet`,
/// `UnsupportedVersion`, `UnknownPrimaryTag`, `UnknownExtensionTag`. v0.32
/// removed `UnsupportedDerivationShape`. Replacements: `WireVersionMismatch`
/// (semantic replacement for UnsupportedVersion; same exit-3 routing),
/// `TagOutOfRange` (replaces both Unknown*Tag variants), `MalformedHeader`,
/// `NUMSSentinelConflict`, `OperatorContextViolation`,
/// `DecodeRecursionDepthExceeded`, `AddressDerivationFailed` (replaces
/// UnsupportedDerivationShape).
fn md_codec_exit_code(e: &md_codec::Error) -> u8 {
    match e {
        md_codec::Error::Codex32DecodeError(_) | md_codec::Error::Codex32EncodeError(_) => 1,
        md_codec::Error::BitStreamTruncated { .. }
        | md_codec::Error::MalformedHeader { .. }
        | md_codec::Error::PathDepthExceeded { .. }
        | md_codec::Error::KeyCountOutOfRange { .. }
        | md_codec::Error::DivergentPathCountMismatch { .. }
        | md_codec::Error::AltCountOutOfRange { .. }
        | md_codec::Error::TagOutOfRange { .. }
        | md_codec::Error::ThresholdOutOfRange { .. }
        | md_codec::Error::ChildCountOutOfRange { .. }
        | md_codec::Error::KGreaterThanN { .. }
        | md_codec::Error::TlvOrderingViolation { .. }
        // md-codec 0.48.x: an unknown TLV tag outside the reserved range
        // 0x04..=0x1f is non-canonical wire, a decode reject like its siblings.
        | md_codec::Error::TlvUnknownTagOutOfRange { .. }
        | md_codec::Error::PlaceholderIndexOutOfRange { .. }
        | md_codec::Error::OverrideOrderViolation { .. }
        // md-codec 0.37.0 D5(a) decode canonical-form rejects: an `@0`
        // override (`@0` is the baseline, never overridable) or a redundant
        // override equal to the baseline. Both are non-canonical / adversarial
        // wire (our encoders never emit either) → decode-reject class, exit 2,
        // same routing as the sibling TLV/override decode rejects.
        | md_codec::Error::BaselineUseSiteOverride { .. }
        | md_codec::Error::RedundantUseSiteOverride { .. }
        | md_codec::Error::EmptyTlvEntry { .. }
        | md_codec::Error::TlvLengthExceedsRemaining { .. }
        | md_codec::Error::PlaceholderNotReferenced { .. }
        | md_codec::Error::PlaceholderFirstOccurrenceOutOfOrder { .. }
        | md_codec::Error::MultipathAltCountMismatch { .. }
        | md_codec::Error::ForbiddenTapTreeLeaf { .. }
        | md_codec::Error::OperatorContextViolation { .. }
        // md-codec 0.43/0.44 funds-safety refusals. All three are detectable
        // from the card alone and are refused rather than warned about, so they
        // route with the sibling validation rejects at exit 2:
        //   DuplicateKeySlots       — two @N slots carry the same key AND
        //                             use-site, so the policy is not the k-of-n
        //                             it claims.
        //   OriginKeyContradiction  — one (fingerprint, path) pair, two
        //                             different xpubs. BIP-32 is deterministic,
        //                             so that is impossible; no address check
        //                             catches it because addresses derive from
        //                             the xpubs a card CARRIES.
        //   RelativeTimelockTruncated — an `older()` above 65535 that BIP-68
        //                             silently masks to something shorter.
        | md_codec::Error::DuplicateKeySlots { .. }
        | md_codec::Error::OriginKeyContradiction { .. }
        | md_codec::Error::RelativeTimelockTruncated { .. }
        | md_codec::Error::ChunkCountOutOfRange { .. }
        | md_codec::Error::ChunkIndexOutOfRange { .. }
        | md_codec::Error::ChunkSetIdOutOfRange { .. }
        | md_codec::Error::ChunkHeaderChunkedFlagMissing
        | md_codec::Error::ChunkCountExceedsMax { .. }
        | md_codec::Error::ChunkSetEmpty
        | md_codec::Error::ChunkSetInconsistent
        | md_codec::Error::ChunkSetIncomplete { .. }
        | md_codec::Error::ChunkIndexGap { .. }
        | md_codec::Error::ChunkSetIdMismatch { .. }
        | md_codec::Error::VarintOverflow { .. }
        | md_codec::Error::MissingExplicitOrigin { .. }
        // md-codec 0.42.0 (partial-decode P0.3): a use-site override that
        // resolves to an EMPTY origin. The unconditional pre-canonical reject
        // that partial-decode's `allow_unresolved_origin` must NOT swallow (only
        // `MissingExplicitOrigin` is fatal-in-partial-suppressible) — an empty
        // override is malformed/adversarial wire our encoders never emit →
        // decode-reject class, exit 2, same routing as the sibling origin/TLV
        // rejects above. See design/SPEC_pathless_partial_decode.md (SPEC-R0 I1).
        | md_codec::Error::EmptyOriginOverride { .. }
        | md_codec::Error::InvalidPresenceByte { .. }
        | md_codec::Error::InvalidXpubBytes { .. }
        | md_codec::Error::MissingPubkey { .. }
        | md_codec::Error::ChainIndexOutOfRange { .. }
        | md_codec::Error::HardenedPublicDerivation
        | md_codec::Error::AddressDerivationFailed { .. }
        | md_codec::Error::NUMSSentinelConflict
        | md_codec::Error::DecodeRecursionDepthExceeded { .. }
        // v0.34.0 BCH-error-correction variant (Phase B.2): uncorrectable chunk
        // → exit 2 (Repair error class, matches RepairError::TooManyErrors).
        | md_codec::Error::TooManyErrors { .. }
        // md-codec 0.41.0 F-A8: the shared TLV parser now rejects a non-zero
        // trailing-pad tail (`reject_non_zero_pad`, ≤7 bits) that pre-0.41.0
        // silently accepted (`break;`). A non-zero pad is non-canonical /
        // adversarial wire (our encoders always zero-pad) → decode-reject
        // class, exit 2, same routing as the sibling structural/TLV rejects
        // (sibling precedent: mk_codec::Error::MalformedPayloadPadding → 2).
        | md_codec::Error::MalformedPayloadPadding { .. }
        // cycle-4 (md-codec 0.38.0) length-cap rejects on the codex32 regular
        // code (93-symbol bounded). H6 = encode-side over-80-data-symbol reject;
        // M4 = correcting-decode over-93-symbol chunk reject; I1 = non-correcting
        // decode over-93-symbol string reject. All three are decode/format-reject
        // class → exit 2, same routing as the sibling chunk-shape/TooManyErrors
        // rejects above.
        | md_codec::Error::PayloadTooLongForSingleString { .. }
        | md_codec::Error::ChunkSymbolCountOutOfRange { .. }
        | md_codec::Error::StringSymbolCountOutOfRange { .. }
        // md-codec 0.46.0/0.47.0 (F-449, wire-kind-1 Liana unspendable internal
        // key). The three `Unspendable*` refusals are detectable from the card
        // alone and refused rather than warned about, so they route with the
        // sibling funds-safety validation rejects (DuplicateKeySlots,
        // ForbiddenTapTreeLeaf) at exit 2. `NonMinimalWireVersion` is an
        // encode-side reject no public encoder reaches → with the other
        // encode-side reject (PayloadTooLongForSingleString) at exit 2.
        // `NetworkRequiredForUnspendable` is a render-time refusal (a
        // network-less renderer asked for a Liana tree) → with its nearest
        // render-time sibling AddressDerivationFailed at exit 2.
        | md_codec::Error::NetworkRequiredForUnspendable
        | md_codec::Error::NonMinimalWireVersion { .. }
        | md_codec::Error::UnspendableNotRootTr
        | md_codec::Error::UnspendableUseSiteNotCanonical { .. }
        | md_codec::Error::UnspendableWithSortedMultiA => 2,
        // WireVersionMismatch is intercepted by From → FutureFormat.
        md_codec::Error::WireVersionMismatch { .. } => 3,
    }
}

impl ToolkitError {
    /// SPEC §6.1 exit-code mapping; sibling-codec wrappers dispatch to per-variant
    /// helpers per SPEC §6.4.3 / §6.4.4 / §6.4.5 routing tables.
    pub fn exit_code(&self) -> u8 {
        match self {
            ToolkitError::BadInput(_) => 1,
            ToolkitError::Bip39(_) => 1,
            ToolkitError::Bip388Distinctness { .. } => 2,
            ToolkitError::Bip388VerifyDistinctness => 4,
            ToolkitError::Bitcoin(_) => 1,
            ToolkitError::BsmsMacMismatch { .. } => 2,
            ToolkitError::BsmsRound1Malformed { .. } => 2,
            ToolkitError::BsmsSignatureMismatch { .. } => 2,
            ToolkitError::BsmsTaprootImportRefused => 2,
            ToolkitError::BsmsTaprootRefused { .. } => 2,
            ToolkitError::BuildDescriptorSpec(_) => 2,
            ToolkitError::BundleMismatch { .. } => 4,
            ToolkitError::CompareCost(e) => e.exit_code(),
            ToolkitError::ConvertRefusal(_) => 2,
            ToolkitError::CosignerSpec { .. } => 1,
            ToolkitError::CosignersFile { .. } => 1,
            ToolkitError::DecodeAddress(_) => 1,
            ToolkitError::DeriveChildLengthNotApplicable => 2,
            ToolkitError::DeriveChildLengthOutOfRange { .. } => 2,
            ToolkitError::DeriveChildUnsupportedApp => 2,
            ToolkitError::DescriptorParse(_) => 2,
            ToolkitError::DescriptorReparseFailed { .. } => 4,
            ToolkitError::EnvVarMissing { .. } => 1,
            ToolkitError::ExportWalletFormatStub(_) => 2,
            ToolkitError::ExportWalletMissingFields { .. } => 2,
            ToolkitError::ExportWalletSecretInput => 2,
            ToolkitError::ExportWalletTaprootMultisigUnsupported(_) => 2,
            ToolkitError::ExportWalletUnsortedMultisigUnsupported { .. } => 2,
            ToolkitError::FutureFormat { .. } => 3,
            ToolkitError::HrpMismatch { .. } => 2,
            ToolkitError::ImportWalletAmbiguousFormat(_) => 1,
            ToolkitError::ImportWalletFormatMismatch { .. } => 1,
            ToolkitError::ImportWalletNetworkClassMismatch { .. } => 1,
            ToolkitError::ImportWalletParse(_) => 2,
            ToolkitError::ImportWalletSeedMismatch { .. } => 4,
            ToolkitError::ImportWalletWatchOnlyViolation(_) => 2,
            ToolkitError::ImportWalletXprvForbidden => 2,
            ToolkitError::Io(_) => 1,
            ToolkitError::Md1CardNotADescriptor { .. } => 2,
            ToolkitError::MdCodec(e) => md_codec_exit_code(e),
            ToolkitError::MkCodec(e) => mk_codec_exit_code(e),
            ToolkitError::ModeViolation { .. } => 2,
            ToolkitError::MsCodec(e) => ms_codec_exit_code(e),
            ToolkitError::MultisigConfig { .. } => 1,
            ToolkitError::NetworkMismatch { .. } => 2,
            ToolkitError::NostrKeyParse(_) => 1,
            ToolkitError::PhraseFileExists { .. } => 1,
            ToolkitError::Render(_) => 2,
            ToolkitError::Repair(_) => 2,
            ToolkitError::RepairShortCircuit { exit_code } => *exit_code,
            ToolkitError::RestoreMismatch { .. } => 4,
            ToolkitError::SilentPayment(_) => 1,
            ToolkitError::SlotInputViolation { .. } => 2,
            ToolkitError::TemplateFormUnsupportedShape { .. } => 2,
            ToolkitError::UnknownHrp { .. } => 2,
            ToolkitError::VerifyMessage(_) => 1,
            ToolkitError::WordCard(_) => 2,
            ToolkitError::XpubSearchNoMatch { .. } => 4,
            ToolkitError::XpubSearchPassphraseCandidatesExhausted { .. } => 4,
            ToolkitError::XpubSearchRefusal(_) => 2,
            ToolkitError::XpubSearchUnverified { .. } => 4,
        }
    }

    /// Stable discriminant for JSON `kind` field (SPEC §5.5).
    /// Reserved for the §5.5 JSON-error envelope path (covered by tests in v0.1).
    #[allow(dead_code)]
    pub fn kind(&self) -> &'static str {
        match self {
            ToolkitError::BadInput(_) => "BadInput",
            ToolkitError::Bip39(_) => "Bip39",
            ToolkitError::Bip388Distinctness { .. } => "Bip388Distinctness",
            ToolkitError::Bip388VerifyDistinctness => "Bip388VerifyDistinctness",
            ToolkitError::Bitcoin(_) => "Bitcoin",
            ToolkitError::BsmsMacMismatch { .. } => "BsmsMacMismatch",
            ToolkitError::BsmsRound1Malformed { .. } => "BsmsRound1Malformed",
            ToolkitError::BsmsSignatureMismatch { .. } => "BsmsSignatureMismatch",
            ToolkitError::BsmsTaprootImportRefused => "BsmsTaprootImportRefused",
            ToolkitError::BsmsTaprootRefused { .. } => "BsmsTaprootRefused",
            ToolkitError::BuildDescriptorSpec(_) => "BuildDescriptorSpec",
            ToolkitError::BundleMismatch { .. } => "BundleMismatch",
            ToolkitError::CompareCost(_) => "CompareCost",
            ToolkitError::ConvertRefusal(_) => "ConvertRefusal",
            ToolkitError::CosignerSpec { .. } => "CosignerSpec",
            ToolkitError::CosignersFile { .. } => "CosignersFile",
            ToolkitError::DecodeAddress(_) => "DecodeAddress",
            ToolkitError::DeriveChildLengthNotApplicable => "DeriveChildLengthNotApplicable",
            ToolkitError::DeriveChildLengthOutOfRange { .. } => "DeriveChildLengthOutOfRange",
            ToolkitError::DeriveChildUnsupportedApp => "DeriveChildUnsupportedApp",
            ToolkitError::DescriptorParse(_) => "DescriptorParse",
            ToolkitError::DescriptorReparseFailed { .. } => "DescriptorReparseFailed",
            ToolkitError::EnvVarMissing { .. } => "EnvVarMissing",
            ToolkitError::ExportWalletFormatStub(_) => "ExportWalletFormatStub",
            ToolkitError::ExportWalletMissingFields { .. } => "ExportWalletMissingFields",
            ToolkitError::ExportWalletSecretInput => "ExportWalletSecretInput",
            ToolkitError::ExportWalletTaprootMultisigUnsupported(_) => {
                "ExportWalletTaprootMultisigUnsupported"
            }
            ToolkitError::ExportWalletUnsortedMultisigUnsupported { .. } => {
                "ExportWalletUnsortedMultisigUnsupported"
            }
            ToolkitError::FutureFormat { .. } => "FutureFormat",
            ToolkitError::HrpMismatch { .. } => "HrpMismatch",
            ToolkitError::ImportWalletAmbiguousFormat(_) => "ImportWalletAmbiguousFormat",
            ToolkitError::ImportWalletFormatMismatch { .. } => "ImportWalletFormatMismatch",
            ToolkitError::ImportWalletNetworkClassMismatch { .. } => {
                "ImportWalletNetworkClassMismatch"
            }
            ToolkitError::ImportWalletParse(_) => "ImportWalletParse",
            ToolkitError::ImportWalletSeedMismatch { .. } => "ImportWalletSeedMismatch",
            ToolkitError::ImportWalletWatchOnlyViolation(_) => "ImportWalletWatchOnlyViolation",
            ToolkitError::ImportWalletXprvForbidden => "ImportWalletXprvForbidden",
            ToolkitError::Io(_) => "Io",
            ToolkitError::Md1CardNotADescriptor { .. } => "Md1CardNotADescriptor",
            ToolkitError::MdCodec(_) => "MdCodec",
            ToolkitError::MkCodec(_) => "MkCodec",
            ToolkitError::ModeViolation { .. } => "ModeViolation",
            ToolkitError::MsCodec(_) => "MsCodec",
            ToolkitError::MultisigConfig { .. } => "MultisigConfig",
            ToolkitError::NetworkMismatch { .. } => "NetworkMismatch",
            ToolkitError::NostrKeyParse(_) => "NostrKeyParse",
            ToolkitError::PhraseFileExists { .. } => "PhraseFileExists",
            ToolkitError::Render(_) => "Render",
            ToolkitError::Repair(_) => "Repair",
            ToolkitError::RepairShortCircuit { .. } => "RepairShortCircuit",
            ToolkitError::RestoreMismatch { .. } => "RestoreMismatch",
            ToolkitError::SilentPayment(_) => "SilentPayment",
            ToolkitError::SlotInputViolation { .. } => "SlotInputViolation",
            ToolkitError::TemplateFormUnsupportedShape { .. } => "TemplateFormUnsupportedShape",
            ToolkitError::UnknownHrp { .. } => "UnknownHrp",
            ToolkitError::VerifyMessage(_) => "VerifyMessage",
            ToolkitError::WordCard(_) => "WordCard",
            ToolkitError::XpubSearchNoMatch { .. } => "XpubSearchNoMatch",
            ToolkitError::XpubSearchPassphraseCandidatesExhausted { .. } => {
                "XpubSearchPassphraseCandidatesExhausted"
            }
            ToolkitError::XpubSearchRefusal(_) => "XpubSearchRefusal",
            ToolkitError::XpubSearchUnverified { .. } => "XpubSearchUnverified",
        }
    }

    /// Friendly human-readable message. Five sibling-source mappers live in
    /// `friendly.rs` (Phase 3 task 3.3) and are dispatched here.
    pub fn message(&self) -> String {
        match self {
            ToolkitError::BadInput(m) => m.clone(),
            ToolkitError::Bip39(e) => crate::friendly::friendly_bip39(e),
            ToolkitError::Bip388Distinctness { i, j } => {
                format!("BIP-388 distinct-key violation: slot @{i} and slot @{j} resolve to identical (xpub, path)")
            }
            ToolkitError::Bip388VerifyDistinctness => {
                "bundle violates BIP-388 distinct-key rule; regenerate with distinct keys".to_string()
            }
            ToolkitError::Bitcoin(e) => crate::friendly::friendly_bitcoin(e),
            ToolkitError::BsmsMacMismatch { token_len_hex } => format!(
                "import-wallet: bsms: BIP-129 MAC verification failed (token width {token_len_hex} hex chars; wrong token or tampered ciphertext)"
            ),
            ToolkitError::BsmsRound1Malformed { reason } => format!(
                "import-wallet: --bsms-round1: BIP-129 Round-1 record malformed: {reason}"
            ),
            ToolkitError::BsmsSignatureMismatch {
                record_index,
                signer_pubkey,
                reason,
            } => format!(
                "import-wallet: --bsms-round1: BIP-129 signature verification failed for \
                 record {record_index} (signer pubkey {signer_pubkey}): {reason}"
            ),
            // v0.28.7 — import-side taproot refusal parity with BsmsTaprootRefused.
            ToolkitError::BsmsTaprootImportRefused => {
                "--format bsms does not support taproot import; BIP-129 §1 prerequisites \
                 do not yet include BIP-386. Real import support is tracked at FOLLOWUP \
                 `bsms-import-taproot-refusal-parity` (resolved v0.28.7). Use \
                 --format bitcoin-core (Core-importable) or --format sparrow \
                 (Sparrow JSON, taproot-capable) for taproot watch-only setup."
                    .to_string()
            }
            // v0.28.0 P8B (plan-doc §S.8) — tightened BSMS taproot refusal.
            // Replaces the v0.27.0 `ToolkitError::BadInput("--format bsms does
            // not support taproot descriptors; ...")` text. The per-script-type
            // discriminator (P2tr / P2trMulti) lets users see which template
            // class their input resolved to; the FOLLOWUP slug pointer
            // (`bsms-taproot-emit`) lets users tracking upstream BIP-129 work
            // grep the toolkit's tracker quickly; the alternative-format
            // pointers ({bitcoin-core, sparrow}) match the prior text's hints.
            ToolkitError::BsmsTaprootRefused { script_type } => format!(
                "--format bsms does not support taproot ({}); BIP-129 §1 prerequisites \
                 do not yet include BIP-386. Real emit support is tracked at FOLLOWUP \
                 `bsms-taproot-emit` and depends on a BIP-129 spec update. Use \
                 --format bitcoin-core (Core-importable) or --format sparrow \
                 (Sparrow JSON, taproot-capable) for taproot watch-only setup.",
                crate::wallet_export::script_type_short_name(script_type)
            ),
            ToolkitError::BuildDescriptorSpec(m) => m.clone(),
            ToolkitError::BundleMismatch { card, message } => {
                format!("bundle mismatch on {}: {}; if the engraved bundle was produced at a non-zero BIP-32 account, pass --account <N> to match (default 0)",
                    card, message)
            }
            ToolkitError::CompareCost(e) => format!("{e}"),
            ToolkitError::ConvertRefusal(m) => m.clone(),
            ToolkitError::CosignerSpec {
                cosigner_idx,
                message,
            } => format!("--cosigner[{}]: {}", cosigner_idx, message),
            ToolkitError::CosignersFile { message } => {
                format!("--cosigners-file: {}", message)
            }
            ToolkitError::DecodeAddress(m) => format!("decode-address: {m}"),
            ToolkitError::DeriveChildLengthNotApplicable => {
                "--length not applicable for --application <hd-seed|xprv> (output is fixed-size)"
                    .to_string()
            }
            ToolkitError::DeriveChildLengthOutOfRange {
                app,
                length,
                valid_text,
            } => format!(
                "--length {length} out of range for --application {app} (valid: {valid_text})",
            ),
            ToolkitError::DeriveChildUnsupportedApp => {
                // SPEC_derive_child_v0_8.md §7 byte-exact stderr text. v0.8
                // lifts `dice` to in-scope; `rsa` and `rsa-gpg` remain deferred
                // per Phase 6 RSA-crate security spike (RUSTSEC-2023-0071
                // unpatched as of 2026-05-07).
                "--application <rsa|rsa-gpg> is out-of-scope: the rsa crate has unpatched \
                 timing-attack advisory RUSTSEC-2023-0071 and BIP-85 RSA / RSA-GPG demand is \
                 limited; deferred pending crate stability + user demand."
                    .to_string()
            }
            ToolkitError::DescriptorParse(m) => m.clone(),
            ToolkitError::DescriptorReparseFailed { detail } => {
                format!("descriptor re-parse failed during verify-bundle: {detail}")
            }
            ToolkitError::EnvVarMissing { flag, var, reason } => match reason {
                EnvVarMissingReason::Unset => format!(
                    "{flag}: env-var {var} referenced by sentinel is not set"
                ),
                EnvVarMissingReason::NotUnicode => format!(
                    "{flag}: env-var {var} referenced by sentinel is set but not valid UTF-8"
                ),
                EnvVarMissingReason::InvalidName => {
                    format!("{flag}: invalid env-var name `{var}`")
                }
            },
            ToolkitError::ExportWalletFormatStub(name) => crate::wallet_export::format_stub_message(name),
            ToolkitError::ExportWalletMissingFields { format, missing } => {
                crate::wallet_export::build_missing_fields_refusal(format, missing)
            }
            ToolkitError::ExportWalletSecretInput => crate::wallet_export::REFUSAL_SECRET_INPUT.to_string(),
            ToolkitError::ExportWalletTaprootMultisigUnsupported(name) => {
                crate::wallet_export::taproot_multisig_unsupported_message(name)
            }
            ToolkitError::ExportWalletUnsortedMultisigUnsupported { format } => format!(
                "--format {format} cannot faithfully export an UNSORTED multisig (wsh-multi / sh-wsh-multi): the {format} multisig file format is BIP-67 sortedmulti-only and would silently reorder the keys, changing the witnessScript and every address. Use --format descriptor, --format bitcoin-core, or --format sparrow (which preserve literal multi(...) key order), or use a sortedmulti template if BIP-67 ordering is intended."
            ),
            ToolkitError::FutureFormat { source, detail } => format!(
                "{} reserved-not-emitted: {}; deferred to v0.2+",
                source, detail,
            ),
            ToolkitError::HrpMismatch { flag, expected, got } if got.is_empty() => format!(
                "{flag} expects a value with HRP '{expected}', and this value does not start \
                 with '{expected}1' (input withheld; HRP is not BCH-protected; re-type the prefix)"
            ),
            ToolkitError::HrpMismatch { flag, expected, got } => {
                format!(
                    "{flag} expects a value with HRP '{expected}', got '{got}' \
                     (HRP is not BCH-protected; re-type the prefix)"
                )
            }
            ToolkitError::ImportWalletAmbiguousFormat(detail) => detail.clone(),
            ToolkitError::ImportWalletFormatMismatch { supplied, sniffed } => format!(
                "import-wallet: --format {supplied} supplied but blob looks like {sniffed}"
            ),
            ToolkitError::ImportWalletNetworkClassMismatch { requested, parsed_coin_type } => format!(
                "import-wallet: --network {requested} is incompatible with the imported \
                 wallet's coin-type-{parsed_coin_type} network. The blob's xpub prefix is \
                 coin-type-bound (coin-type-1 ↔ testnet/signet/regtest; coin-type-0 ↔ mainnet); \
                 omit --network to use the coin-type-derived network."
            ),
            ToolkitError::ImportWalletParse(detail) => detail.clone(),
            ToolkitError::ImportWalletSeedMismatch {
                cosigner_index,
                derived_xpub,
                blob_xpub,
                path,
            } => format!(
                "import-wallet: cosigner {cosigner_index}: supplied seed produces \
                 xpub {derived_xpub} at path {path}; blob declares {blob_xpub}"
            ),
            ToolkitError::ImportWalletWatchOnlyViolation(i) => format!(
                "import-wallet: cosigner {i} has entropy populated post-parse; \
                 watch-only invariant violated (internal bug)"
            ),
            ToolkitError::ImportWalletXprvForbidden => {
                "import-wallet: bitcoin-core: xprv-bearing descriptor refused; \
                 re-run `bitcoin-cli listdescriptors` without `true` to get \
                 xpub-only output"
                    .to_string()
            }
            ToolkitError::Io(e) => format!("I/O error: {e}"),
            ToolkitError::Md1CardNotADescriptor { surface } => format!(
                "{surface}: this is an md1 descriptor-mnemonic CARD, not a raw descriptor. \
                 md1 cards are not accepted on --descriptor. Decode the card first \
                 (`md decode <md1…>` / `mnemonic restore --md1 <md1…>`), or to search an \
                 xpub from the card use \
                 `mnemonic xpub-search account-of-descriptor --descriptor <md1…>`."
            ),
            ToolkitError::MdCodec(e) => crate::friendly::friendly_md_codec(e),
            ToolkitError::MkCodec(e) => crate::friendly::friendly_mk_codec(e),
            ToolkitError::ModeViolation { message, .. } => (*message).to_owned(),
            ToolkitError::MsCodec(e) => crate::friendly::friendly_ms_codec(e),
            ToolkitError::MultisigConfig { message } => message.clone(),
            ToolkitError::NetworkMismatch {
                decoded_network,
                expected_network,
                context,
            } => format!(
                "network mismatch: {context}: key encodes {decoded_network} but \
                 {expected_network} was asserted (xpub version bytes distinguish \
                 mainnet vs testnet/signet/regtest only)"
            ),
            ToolkitError::NostrKeyParse(msg) => format!("nostr: {msg}"),
            ToolkitError::PhraseFileExists { path, reason } => format!(
                "--phrase-out-dir: {path} already exists and is not these words ({reason}); \
                 nothing written. Move it aside or choose another directory"
            ),
            // `RenderError`'s Display already carries a structural-guard message
            // ("malformed descriptor tree: …"); surface it via the source.
            ToolkitError::Render(e) => format!("inspect: template render failed: {e}"),
            ToolkitError::Repair(e) => format!("{e}"),
            ToolkitError::RepairShortCircuit { .. } => {
                // R2 I1: main.rs special-cases this variant to skip
                // writing this message to stderr (the repair report
                // already emitted its own clean stderr summary).
                String::new()
            }
            ToolkitError::RestoreMismatch {
                reference,
                derived,
                expected,
                slot,
            } => format!(
                "restore: {reference} mismatch{} — derived {derived}, expected {expected}",
                slot.map(|s| format!(" at slot @{s}")).unwrap_or_default()
            ),
            ToolkitError::SilentPayment(msg) => format!("silent-payment: {msg}"),
            ToolkitError::SlotInputViolation { message, .. } => message.clone(),
            ToolkitError::TemplateFormUnsupportedShape { message } => message.clone(),
            ToolkitError::UnknownHrp { got, expected_one_of } => {
                // Review r1 M1: name only the prefix before the last `1`, and
                // only when `hrp_is_echoable` allows it. The positional may be
                // a secret (a phrase, a hex seed, or a card whose payload
                // follows the separator), so no payload character is shown.
                let lower = got.to_lowercase();
                let shown = match lower.rfind('1').map(|i| &lower[..i]) {
                    Some(h) if crate::repair::hrp_is_echoable(h) => {
                        format!("positional argument beginning '{h}1'")
                    }
                    _ => "positional argument (input withheld)".to_string(),
                };
                format!(
                    "{shown} does not begin with a recognized HRP prefix \
                     (expected one of: {})",
                    expected_one_of.join(", ")
                )
            }
            ToolkitError::VerifyMessage(m) => format!("verify-message: {m}"),
            // `WcError`'s own Display already carries the `word-card: …` prefix
            // and a refuse/repair-aware message; surface it verbatim.
            ToolkitError::WordCard(e) => format!("{e}"),
            ToolkitError::XpubSearchNoMatch { mode, searched } => format!(
                "no match in searched set: mode={mode}, paths searched={searched}; \
                 widen the range with --max-account / --number-of-accounts, or supply \
                 additional templates via --add-path"
            ),
            ToolkitError::XpubSearchPassphraseCandidatesExhausted { candidates_tried } => {
                if *candidates_tried == 0 {
                    "no candidates in --passphrase-candidates-file (all lines blank); \
                     supply one passphrase candidate per line"
                        .to_string()
                } else {
                    format!(
                        "no candidate in --passphrase-candidates-file produced the target \
                         xpub ({candidates_tried} candidate(s) tried); verify the seed and \
                         --target-xpub, or add more candidates"
                    )
                }
            }
            // The message starts with the verb (`address-of-seed: …`).
            ToolkitError::XpubSearchRefusal(m) => format!("xpub-search {m}"),
            ToolkitError::XpubSearchUnverified { reasons } => format!(
                "a wallet was found but must be verified ({}); see the report above",
                reasons.join(", ")
            ),
        }
    }

    /// JSON `details` field (SPEC §5.5).
    /// Reserved for the §5.5 JSON-error envelope path.
    #[allow(dead_code)]
    pub fn details(&self) -> Option<serde_json::Value> {
        match self {
            ToolkitError::Bip388Distinctness { i, j } => Some(json!({ "i": i, "j": j })),
            ToolkitError::BundleMismatch { card, .. } => Some(json!({ "card": card })),
            ToolkitError::CosignerSpec { cosigner_idx, .. } => Some(json!({
                "cosigner_idx": cosigner_idx,
            })),
            ToolkitError::FutureFormat { source, detail } => Some(json!({
                "source": source,
                "detail": detail,
            })),
            ToolkitError::ModeViolation { mode, flag, .. } => Some(json!({
                "mode": mode,
                "flag": flag,
            })),
            ToolkitError::NetworkMismatch {
                decoded_network,
                expected_network,
                context,
            } => Some(json!({
                "decoded_network": decoded_network,
                "expected_network": expected_network,
                "context": context,
            })),
            ToolkitError::SlotInputViolation { kind, .. } => Some(json!({ "kind": kind })),
            _ => None,
        }
    }
}

impl std::fmt::Display for ToolkitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "error: {}", self.message())
    }
}

impl std::error::Error for ToolkitError {}

impl From<bip39::Error> for ToolkitError {
    fn from(e: bip39::Error) -> Self {
        ToolkitError::Bip39(e)
    }
}

impl From<bitcoin::bip32::Error> for ToolkitError {
    fn from(e: bitcoin::bip32::Error) -> Self {
        ToolkitError::Bitcoin(BitcoinErrorKind::Bip32(e))
    }
}

impl From<ms_codec::Error> for ToolkitError {
    fn from(e: ms_codec::Error) -> Self {
        match e {
            ms_codec::Error::ReservedTagNotEmittedInV01 { got } => ToolkitError::FutureFormat {
                source: "ms_codec",
                detail: format!(
                    "reserved tag {:?}",
                    std::str::from_utf8(&got).unwrap_or("<non-utf8>")
                ),
            },
            other => ToolkitError::MsCodec(other),
        }
    }
}

impl From<mk_codec::Error> for ToolkitError {
    fn from(e: mk_codec::Error) -> Self {
        match e {
            mk_codec::Error::UnsupportedVersion(v) => ToolkitError::FutureFormat {
                source: "mk_codec",
                detail: format!("unsupported version {}", v),
            },
            other => ToolkitError::MkCodec(other),
        }
    }
}

impl From<md_codec::Error> for ToolkitError {
    fn from(e: md_codec::Error) -> Self {
        match e {
            // v0.30 renamed UnsupportedVersion -> WireVersionMismatch.
            // Same exit-3 routing; user-facing detail message kept as
            // "unsupported version N" for CLI message stability.
            md_codec::Error::WireVersionMismatch { got } => ToolkitError::FutureFormat {
                source: "md_codec",
                detail: format!("unsupported version {}", got),
            },
            other => ToolkitError::MdCodec(other),
        }
    }
}

impl From<md_codec::RenderError> for ToolkitError {
    fn from(e: md_codec::RenderError) -> Self {
        ToolkitError::Render(e)
    }
}

impl From<wc_codec::WcError> for ToolkitError {
    fn from(e: wc_codec::WcError) -> Self {
        ToolkitError::WordCard(e)
    }
}

/// Convenience alias; exported for downstream-crate use.
#[allow(dead_code)]
pub type Result<T> = std::result::Result<T, ToolkitError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_code_table_per_variant() {
        assert_eq!(ToolkitError::BadInput("x".into()).exit_code(), 1);
        assert_eq!(
            ToolkitError::DescriptorParse("descriptor parse failed: ...".into()).exit_code(),
            2,
        );
        assert_eq!(
            ToolkitError::Md1CardNotADescriptor {
                surface: "export-wallet --descriptor"
            }
            .exit_code(),
            2,
        );
        assert_eq!(
            ToolkitError::ModeViolation {
                mode: "watch-only",
                flag: "--passphrase",
                message: "x",
            }
            .exit_code(),
            2,
        );
        assert_eq!(
            ToolkitError::NetworkMismatch {
                decoded_network: "mainnet",
                expected_network: "testnet",
                context: "test"
            }
            .exit_code(),
            2,
        );
        assert_eq!(
            ToolkitError::FutureFormat {
                source: "ms_codec",
                detail: "x".into()
            }
            .exit_code(),
            3,
        );
        assert_eq!(
            ToolkitError::PhraseFileExists {
                path: "d/seed.txt".into(),
                reason: "x".into()
            }
            .exit_code(),
            1,
        );
        assert_eq!(
            ToolkitError::BundleMismatch {
                card: "mk1".into(),
                message: "x".into()
            }
            .exit_code(),
            4,
        );
    }

    #[test]
    fn ms_codec_inner_variant_routing() {
        // Exit-2 (format-violation) variants per SPEC §6.4.3.
        assert_eq!(
            ToolkitError::MsCodec(ms_codec::Error::WrongHrp { got: "mq".into() }).exit_code(),
            2,
        );
        assert_eq!(
            ToolkitError::MsCodec(ms_codec::Error::ReservedPrefixViolation { got: 0x01 })
                .exit_code(),
            2,
        );
        // Exit-1 (user-input) variants.
        assert_eq!(
            ToolkitError::MsCodec(ms_codec::Error::UnexpectedStringLength {
                got: 51,
                allowed: &[],
            })
            .exit_code(),
            1,
        );
        // v0.2 K-of-N: a share handed to a single-string consume path, or the
        // secret-at-S handed to combine, is a format violation (exit 2).
        assert_eq!(
            ToolkitError::MsCodec(ms_codec::Error::IsShareNotSingleString {
                threshold: '2',
                index: 'a',
            })
            .exit_code(),
            2,
        );
        assert_eq!(
            ToolkitError::MsCodec(ms_codec::Error::SecretShareSuppliedToCombine).exit_code(),
            2,
        );
        // Split-side bad-input variants stay exit-1 (BadInput).
        assert_eq!(
            ToolkitError::MsCodec(ms_codec::Error::InvalidThreshold(1)).exit_code(),
            1,
        );
        assert_eq!(
            ToolkitError::MsCodec(ms_codec::Error::InvalidShareCount { k: 3, n: 2 }).exit_code(),
            1,
        );
    }

    #[test]
    fn mk_codec_inner_variant_routing() {
        // Exit-2 (format-violation) variants per SPEC §6.4.4.
        assert_eq!(
            ToolkitError::MkCodec(mk_codec::Error::InvalidHrp("foo".into())).exit_code(),
            2,
        );
        assert_eq!(
            ToolkitError::MkCodec(mk_codec::Error::ReservedBitsSet).exit_code(),
            2,
        );
        assert_eq!(
            ToolkitError::MkCodec(mk_codec::Error::MalformedPayloadPadding).exit_code(),
            2,
        );
        // Exit-1 (user-input) variants.
        assert_eq!(
            ToolkitError::MkCodec(mk_codec::Error::InvalidStringLength(50)).exit_code(),
            1,
        );
        assert_eq!(
            ToolkitError::MkCodec(mk_codec::Error::BchUncorrectable("foo".into())).exit_code(),
            1,
        );
    }

    #[test]
    fn md_codec_inner_variant_routing() {
        // Exit-2 (format-violation) variants per SPEC §6.4.5.
        // Note: ReservedHeaderBitSet was removed in md-codec v0.30; the
        // semantic replacement for malformed-header conditions is
        // `MalformedHeader { detail }`.
        assert_eq!(
            ToolkitError::MdCodec(md_codec::Error::MalformedHeader {
                detail: "test".into()
            })
            .exit_code(),
            2,
        );
        assert_eq!(
            ToolkitError::MdCodec(md_codec::Error::ChunkSetEmpty).exit_code(),
            2,
        );
        assert_eq!(
            ToolkitError::MdCodec(md_codec::Error::HardenedPublicDerivation).exit_code(),
            2,
        );
        // Exit-1 (user-input) variants.
        assert_eq!(
            ToolkitError::MdCodec(md_codec::Error::Codex32DecodeError("foo".into())).exit_code(),
            1,
        );
        assert_eq!(
            ToolkitError::MdCodec(md_codec::Error::Codex32EncodeError("bar".into())).exit_code(),
            1,
        );
    }

    /// v0.30/v0.31/v0.32 added 7 new md-codec variants. This cell pins
    /// the exit-code routing for each — 1 routes via From → FutureFormat
    /// (exit 3); the other 6 route to MdCodec → exit 2 per SPEC §6.4.5.
    #[test]
    fn md_codec_v0_30_new_variant_routing() {
        // exit-3: WireVersionMismatch is the v0.30 semantic replacement
        // for the v0.x UnsupportedVersion variant; both route via From →
        // FutureFormat.
        let tk: ToolkitError = md_codec::Error::WireVersionMismatch { got: 99 }.into();
        assert_eq!(tk.exit_code(), 3);
        assert_eq!(tk.kind(), "FutureFormat");

        // exit-2: the six remaining new variants must route to MdCodec.
        assert_eq!(
            ToolkitError::MdCodec(md_codec::Error::MalformedHeader {
                detail: "test".into()
            })
            .exit_code(),
            2,
        );
        assert_eq!(
            ToolkitError::MdCodec(md_codec::Error::TagOutOfRange { primary: 0xAB }).exit_code(),
            2,
        );
        assert_eq!(
            ToolkitError::MdCodec(md_codec::Error::NUMSSentinelConflict).exit_code(),
            2,
        );
        assert_eq!(
            ToolkitError::MdCodec(md_codec::Error::DecodeRecursionDepthExceeded {
                depth: 33,
                max: 32
            })
            .exit_code(),
            2,
        );
        assert_eq!(
            ToolkitError::MdCodec(md_codec::Error::AddressDerivationFailed {
                detail: "test".into()
            })
            .exit_code(),
            2,
        );
        assert_eq!(
            ToolkitError::MdCodec(md_codec::Error::OperatorContextViolation {
                tag: md_codec::tag::Tag::Multi,
                context: md_codec::error::ContextKind::TopLevel,
            })
            .exit_code(),
            2,
        );
    }

    /// md-codec 0.41.0 (F-A8) added ONE new `Error` variant —
    /// `MalformedPayloadPadding { bits }`, the non-zero trailing-pad decode
    /// reject fired by the shared TLV parser (`reject_non_zero_pad`). Pin its
    /// routing: it is a decode-reject-class error → MdCodec → exit 2 +
    /// kind() == "MdCodec" (NOT the exit-3 FutureFormat interception, which is
    /// reserved for WireVersionMismatch). Mirrors
    /// `md_codec_v0_30_new_variant_routing`.
    #[test]
    fn md_codec_v0_41_new_variant_routing() {
        // Direct MdCodec wrap → exit 2 + "MdCodec".
        let e = ToolkitError::MdCodec(md_codec::Error::MalformedPayloadPadding { bits: 3 });
        assert_eq!(e.exit_code(), 2);
        assert_eq!(e.kind(), "MdCodec");

        // Via `From` (the production path): a non-WireVersionMismatch variant
        // routes to MdCodec, NOT FutureFormat — so still exit 2 / "MdCodec".
        let tk: ToolkitError = md_codec::Error::MalformedPayloadPadding { bits: 7 }.into();
        assert_eq!(tk.exit_code(), 2);
        assert_eq!(tk.kind(), "MdCodec");
    }

    /// md-codec 0.42.0 (partial-decode P0.3) added ONE new `Error` variant —
    /// `EmptyOriginOverride { idx }`, the unconditional pre-canonical reject of a
    /// use-site override that resolves to an empty origin. Pin its routing: it is
    /// a decode-reject-class error → MdCodec → exit 2 + kind() == "MdCodec" (NOT
    /// the exit-3 FutureFormat interception). It is deliberately NOT swallowed by
    /// partial-decode's `allow_unresolved_origin` (only `MissingExplicitOrigin`
    /// is fatal-in-partial-suppressible). Mirrors `md_codec_v0_41_new_variant_routing`.
    #[test]
    fn md_codec_v0_42_new_variant_routing() {
        // Direct MdCodec wrap → exit 2 + "MdCodec".
        let e = ToolkitError::MdCodec(md_codec::Error::EmptyOriginOverride { idx: 1 });
        assert_eq!(e.exit_code(), 2);
        assert_eq!(e.kind(), "MdCodec");

        // Via `From` (the production path): a non-WireVersionMismatch variant
        // routes to MdCodec, NOT FutureFormat — so still exit 2 / "MdCodec".
        let tk: ToolkitError = md_codec::Error::EmptyOriginOverride { idx: 3 }.into();
        assert_eq!(tk.exit_code(), 2);
        assert_eq!(tk.kind(), "MdCodec");
    }

    #[test]
    fn v0_2_multisig_variants_exit_code_kind() {
        let e = ToolkitError::MultisigConfig {
            message: "k > n".into(),
        };
        assert_eq!(e.exit_code(), 1);
        assert_eq!(e.kind(), "MultisigConfig");

        let e = ToolkitError::CosignerSpec {
            cosigner_idx: 2,
            message: "fingerprint required".into(),
        };
        assert_eq!(e.exit_code(), 1);
        assert_eq!(e.kind(), "CosignerSpec");
        let det = e.details().unwrap();
        assert_eq!(det["cosigner_idx"], 2);

        let e = ToolkitError::CosignersFile {
            message: "json parse error".into(),
        };
        assert_eq!(e.exit_code(), 1);
        assert_eq!(e.kind(), "CosignersFile");
    }

    #[test]
    fn bip388_variants_exit_code_kind_message() {
        let e = ToolkitError::Bip388Distinctness { i: 0, j: 1 };
        assert_eq!(e.exit_code(), 2);
        assert_eq!(e.kind(), "Bip388Distinctness");
        assert_eq!(
            e.message(),
            "BIP-388 distinct-key violation: slot @0 and slot @1 resolve to identical (xpub, path)"
        );
        let det = e.details().unwrap();
        assert_eq!(det["i"], 0);
        assert_eq!(det["j"], 1);

        let v = ToolkitError::Bip388VerifyDistinctness;
        assert_eq!(v.exit_code(), 4);
        assert_eq!(v.kind(), "Bip388VerifyDistinctness");
        assert_eq!(
            v.message(),
            "bundle violates BIP-388 distinct-key rule; regenerate with distinct keys"
        );
        assert!(v.details().is_none());
    }

    /// v0.28.0 P8B (plan-doc §S.8) — pin `BsmsTaprootRefused`'s tri-arm
    /// behavior: exit_code = 2 (parse/refusal class — same as the
    /// `BadInput` text it replaces); kind = `"BsmsTaprootRefused"`; message
    /// carries the per-script-type discriminator + BIP-386 status note +
    /// FOLLOWUP slug pointer + alternative-format pointers.
    ///
    /// Two cells (P2tr + P2trMulti) verify the message format-arg
    /// substitution distinguishes singlesig (`bip86`/`tr(K)`) from multisig
    /// (`tr-multi-a` / `tr-sortedmulti-a`).
    #[test]
    fn bsms_taproot_refused_variant_p2tr_singlesig() {
        let e = ToolkitError::BsmsTaprootRefused {
            script_type: crate::wallet_export::WalletScriptType::P2tr,
        };
        assert_eq!(e.exit_code(), 2);
        assert_eq!(e.kind(), "BsmsTaprootRefused");
        assert!(e.details().is_none());
        let msg = e.message();
        assert!(
            msg.contains("--format bsms does not support taproot (P2tr)"),
            "P2tr message must include the P2tr discriminator; got:\n{msg}"
        );
        assert!(
            !msg.contains("P2trMulti"),
            "P2tr message must NOT include the multisig discriminator; got:\n{msg}"
        );
        assert!(
            msg.contains("BIP-129 §1 prerequisites do not yet include BIP-386"),
            "message must cite BIP-386 prerequisite gap; got:\n{msg}"
        );
        assert!(
            msg.contains("`bsms-taproot-emit`"),
            "message must point at FOLLOWUP slug; got:\n{msg}"
        );
        assert!(
            msg.contains("--format bitcoin-core") && msg.contains("--format sparrow"),
            "message must list both alternative formats; got:\n{msg}"
        );
    }

    #[test]
    fn bsms_taproot_refused_variant_p2tr_multisig() {
        let e = ToolkitError::BsmsTaprootRefused {
            script_type: crate::wallet_export::WalletScriptType::P2trMulti,
        };
        assert_eq!(e.exit_code(), 2);
        assert_eq!(e.kind(), "BsmsTaprootRefused");
        let msg = e.message();
        assert!(
            msg.contains("--format bsms does not support taproot (P2trMulti)"),
            "P2trMulti message must include the P2trMulti discriminator; got:\n{msg}"
        );
        // Substring discipline: `(P2tr)` alone would falsely match
        // `(P2trMulti)` — assert the non-multisig token does NOT appear by
        // bracketing the suffix character to disambiguate from the prefix.
        assert!(
            !msg.contains("(P2tr)"),
            "P2trMulti message must NOT include the bare-P2tr token; got:\n{msg}"
        );
    }

    #[test]
    fn kind_strings_stable() {
        assert_eq!(ToolkitError::BadInput("x".into()).kind(), "BadInput");
        assert_eq!(
            ToolkitError::Md1CardNotADescriptor { surface: "x" }.kind(),
            "Md1CardNotADescriptor",
        );
        assert_eq!(
            ToolkitError::BundleMismatch {
                card: "ms1".into(),
                message: "".into()
            }
            .kind(),
            "BundleMismatch",
        );
        assert_eq!(
            ToolkitError::FutureFormat {
                source: "ms_codec",
                detail: "".into()
            }
            .kind(),
            "FutureFormat",
        );
        assert_eq!(
            ToolkitError::PhraseFileExists {
                path: "".into(),
                reason: "".into()
            }
            .kind(),
            "PhraseFileExists",
        );
    }
}
