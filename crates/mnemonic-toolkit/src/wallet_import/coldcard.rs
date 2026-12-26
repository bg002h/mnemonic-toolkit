//! v0.28.0 Phase P3 — Coldcard single-sig wallet.json parser.
//!
//! Per `design/SPEC_wallet_import_v0_28_0.md` §11.3.
//!
//! Coldcard's generic-wallet-export JSON shape (canonical authority:
//! `coldcard/firmware/shared/generic_wallet_export.py` +
//! `coldcard/firmware/docs/generic-wallet-export.md` at upstream master) is
//! a single JSON object with these top-level fields:
//!
//! ```json
//! {
//!   "chain": "BTC"   // or "XTN", "XRT"
//!   "xfp": "<8-hex-uppercase-master-fingerprint>",
//!   "xpub": "<optional-master-xpub>",
//!   "account": <u32 account number>,
//!   "bip44": { "name": "p2pkh",        "deriv": "m/44'/<coin>'/<acct>'", "xfp": "<hex>", "xpub": "<account-xpub>", "first": "<addr>" },
//!   "bip49": { "name": "p2wpkh-p2sh",  "deriv": "m/49'/<coin>'/<acct>'", "xfp": "<hex>", "xpub": "<account-xpub>", "_pub": "<ypub>", "first": "<addr>" },
//!   "bip84": { "name": "p2wpkh",       "deriv": "m/84'/<coin>'/<acct>'", "xfp": "<hex>", "xpub": "<account-xpub>", "_pub": "<zpub>", "first": "<addr>" },
//!   "bip86": { "name": "p2tr",         "deriv": "m/86'/<coin>'/<acct>'", "xfp": "<hex>", "xpub": "<account-xpub>", "first": "<addr>" },
//!   "bip48_1": { ... },   // BIP-48 multisig hint (P2SH-P2WSH); IGNORED by single-sig parser
//!   "bip48_2": { ... }    // BIP-48 multisig hint (P2WSH); IGNORED by single-sig parser
//! }
//! ```
//!
//! Firmware-variance handling (SPEC §11.3 firmware-variance table):
//! - Mk1/Mk2 pre-2022: `xpub` top-level only (single BIP-44 wallet).
//! - Mk3+: per-bipNN sub-objects (`bip44`/`bip49`/`bip84`).
//! - Mk4+: adds `bip86` (taproot).
//! - Q (2024+): adds `bip48_1`/`bip48_2` multisig hints.
//!
//! Sniff signature (SPEC §11.3 Q3 lock, R0 I8 relaxed): top-level JSON
//! object with `chain ∈ {BTC, XTN, XRT}` + `xfp` + at-least-one-of
//! `{xpub, bip44, bip49, bip84, bip86, bip48_1, bip48_2}`.
//!
//! Parse contract:
//! 1. JSON-parse + top-level object check.
//! 2. Extract `chain`, a stated network (BTC mainnet; XTN and XRT a test
//!    network) that the network rule checks against the keys and the run.
//! 3. Extract `xfp` → master fingerprint.
//! 4. Dominant-BIP selection per SPEC §11.3.1: bip86 > bip84 > bip49 > bip44
//!    (with top-level `xpub` legacy-firmware fallback inferring BIP from
//!    SLIP-132 prefix).
//! 5. Build synthetic descriptor: `<wrapper>([xfp/deriv_no_m]xpub/<0;1>/*)#<csum>`
//!    where wrapper ∈ {pkh, sh(wpkh), wpkh, tr} per dominant BIP.
//! 6. Feed through `concrete_keys_to_placeholders` → `parse_descriptor`.
//! 7. Build single ResolvedSlot.
//! 8. Wrap in `ParsedImport` with `ImportProvenance::Coldcard(...)`.
//!
//! Phase P3A scope: parser skeleton + sniff impl + provenance metadata
//! struct decls + sniff unit tests. `parse()` returns
//! `Err(BadInput("P3B: parse not yet wired"))` — Phase P3B installs the
//! real body; Phase P3C flips the `cmd/import_wallet.rs` dispatch sites.

use super::{
    pipeline::concrete_keys_to_placeholders, validate_watch_only_resolved, ImportProvenance,
    ParsedImport, WalletFormatParser,
};
use crate::error::ToolkitError;
use crate::parse_descriptor;
use crate::synthesize::{xpub_to_65, ResolvedSlot};
use bitcoin::bip32::{ChildNumber, DerivationPath, Fingerprint, Xpub};
use serde_json::Value;
use std::io::Write;

/// SPEC §11.3 — Coldcard single-sig wallet.json parser.
pub(crate) struct ColdcardParser;

/// SPEC §11.3 — `chain` field discriminator. `BTC` → mainnet, `XTN` → testnet,
/// `XRT` → regtest (a stated network at class grain, Spec A N1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ColdcardChain {
    Btc,
    Xtn,
    Xrt,
}

impl ColdcardChain {
    /// Map to `bitcoin::Network`.
    pub(crate) fn to_network(self) -> bitcoin::Network {
        match self {
            ColdcardChain::Btc => bitcoin::Network::Bitcoin,
            ColdcardChain::Xtn => bitcoin::Network::Testnet,
            ColdcardChain::Xrt => bitcoin::Network::Regtest,
        }
    }
}

/// The address types of a Coldcard export: one wallet each. The holder chooses
/// where a file holds several; bip48_* multisig hints are explicitly excluded (multisig case is `--format coldcard-multisig`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ColdcardBip {
    Bip44,
    Bip49,
    Bip84,
    Bip86,
}

impl ColdcardBip {
    const ALL: [ColdcardBip; 4] = [
        ColdcardBip::Bip44,
        ColdcardBip::Bip49,
        ColdcardBip::Bip84,
        ColdcardBip::Bip86,
    ];

    /// The choice `--select-descriptor <name>`: the name of the block.
    pub(crate) fn from_name(name: &str) -> Option<ColdcardBip> {
        Self::ALL.into_iter().find(|b| b.as_json_key() == name)
    }

    /// JSON sub-object key for this BIP (e.g., `"bip44"`).
    pub(crate) fn as_json_key(self) -> &'static str {
        match self {
            ColdcardBip::Bip44 => "bip44",
            ColdcardBip::Bip49 => "bip49",
            ColdcardBip::Bip84 => "bip84",
            ColdcardBip::Bip86 => "bip86",
        }
    }
}

/// SPEC §11.3 — per-blob provenance metadata for a Coldcard single-sig parse.
/// Carried on `ImportProvenance::Coldcard(...)`; preserved for `--json`
/// envelope `coldcard_source_metadata` emit (P3C wiring).
#[derive(Debug, Clone)]
pub(crate) struct ColdcardSourceMetadata {
    /// Top-level `chain` (BTC | XTN).
    pub(crate) chain: ColdcardChain,
    /// Top-level `xfp` decoded to 4-byte master fingerprint.
    pub(crate) xfp: [u8; 4],
    /// The block that was imported.
    pub(crate) bip_derivation: ColdcardBip,
    /// Top-level `account` field (u32). Default 0 if absent (legacy firmware).
    pub(crate) raw_account: u32,
    /// Top-level fields encountered in the blob but not preserved on the
    /// import-side provenance, the wallets left out among them (mirrors `CoreSourceMetadata.dropped_fields`).
    pub(crate) dropped_fields: Vec<String>,
}

/// Top-level keys preserved on the Coldcard envelope by the toolkit's parse.
/// Any other top-level field surfaces in `ColdcardSourceMetadata.dropped_fields`
/// and drives a stderr NOTICE per SPEC §2.4. Mirrors
/// `SPECTER_PRESERVED_TOP_LEVEL_KEYS`.
pub(crate) const COLDCARD_PRESERVED_TOP_LEVEL_KEYS: &[&str] = &[
    "chain", "xfp", "xpub", "account", "bip44", "bip49", "bip84", "bip86", "bip48_1", "bip48_2",
];

impl WalletFormatParser for ColdcardParser {
    /// SPEC §11.3 (Q3 lock) sniff: top-level JSON object containing ALL of:
    /// (1) `chain ∈ {"BTC", "XTN", "XRT"}` as a string,
    /// (2) `xfp` as a string,
    /// (3) at-least-one-of `{xpub, bip44, bip49, bip84, bip86, bip48_1, bip48_2}`.
    ///
    /// The disjunction in (3) absorbs Coldcard firmware variance — different
    /// firmware versions emit different combinations of per-BIP derivation
    /// blocks.
    fn sniff(blob: &[u8]) -> bool {
        let trimmed = trim_leading_ws(blob);
        if !trimmed.starts_with(b"{") {
            return false;
        }
        let value: Value = match serde_json::from_slice(blob) {
            Ok(v) => v,
            Err(_) => return false,
        };
        let obj = match value.as_object() {
            Some(o) => o,
            None => return false,
        };
        // (1) chain: must be string "BTC", "XTN" or "XRT".
        let chain_ok = obj
            .get("chain")
            .and_then(|v| v.as_str())
            .map(|s| s == "BTC" || s == "XTN" || s == "XRT")
            .unwrap_or(false);
        if !chain_ok {
            return false;
        }
        // (2) xfp: must be string.
        if obj.get("xfp").and_then(|v| v.as_str()).is_none() {
            return false;
        }
        // (3) at-least-one-of: xpub | bip44 | bip49 | bip84 | bip86 | bip48_1 | bip48_2.
        let has_derivation_marker = [
            "xpub", "bip44", "bip49", "bip84", "bip86", "bip48_1", "bip48_2",
        ]
        .iter()
        .any(|k| obj.contains_key(*k));
        if !has_derivation_marker {
            return false;
        }
        true
    }

    /// SPEC §11.3 — parse a Coldcard single-sig wallet JSON blob.
    ///
    /// Steps:
    /// 1. JSON-parse + top-level object check.
    /// 2. Extract `chain` (BTC, XTN or XRT; the network rule checks it).
    /// 3. Decode `xfp` → 4-byte master fingerprint.
    /// 4. Extract optional `account` (default 0).
    /// 5. The one bip44/49/84/86 block, else the legacy top-level xpub
    ///    (SLIP-132 infer). Several blocks are several wallets: see
    ///    [`ColdcardParser::parse_choice`].
    /// 6. Build synthetic descriptor with `[xfp/deriv_no_m]xpub/<0;1>/*` shape,
    ///    wrapper per BIP (`pkh`, `sh(wpkh(...))`, `wpkh`, `tr`).
    /// 7. Feed through `concrete_keys_to_placeholders` → `parse_descriptor`.
    /// 8. Build single ResolvedSlot (single-sig: exactly one cosigner).
    /// 9. Emit stderr NOTICE per SPEC §2.4 listing dropped envelope fields.
    /// 10. Wrap in `ParsedImport` with `ImportProvenance::Coldcard(...)`.
    fn parse(blob: &[u8], stderr: &mut dyn Write) -> Result<Vec<ParsedImport>, ToolkitError> {
        Self::parse_choice(blob, None, stderr)
    }
}

impl ColdcardParser {
    /// Parse the wallet of the address type `choice`. A file with several wallets
    /// and no choice is refused, and each wallet is named: to take one of them
    /// would hide the others, and coins may lie in any.
    pub(crate) fn parse_choice(
        blob: &[u8],
        choice: Option<ColdcardBip>,
        stderr: &mut dyn Write,
    ) -> Result<Vec<ParsedImport>, ToolkitError> {
        if let Some(refusal) = Self::choice_refusal(blob, choice) {
            return Err(refusal);
        }
        let (value, held) = Self::held(blob);
        let Some(taken) = choice
            .or(held.first().copied())
            .filter(|b| held.contains(b))
        else {
            return Self::parse_one(blob, stderr);
        };
        let mut parsed = Self::parse_one(&Self::only(&value, taken), stderr)?;
        let left_out: Vec<&str> = held
            .iter()
            .filter(|b| **b != taken)
            .map(|b| b.as_json_key())
            .collect();
        if !left_out.is_empty() {
            writeln!(
                stderr,
                "notice: import-wallet: coldcard: took the {} wallet; left out {} (import each with \
                 its own --select-descriptor)",
                taken.as_json_key(),
                left_out.join(", ")
            )
            .map_err(ToolkitError::Io)?;
        }
        for p in &mut parsed {
            if let ImportProvenance::Coldcard(m) = &mut p.provenance {
                m.dropped_fields
                    .extend(left_out.iter().map(|b| b.to_string()));
            }
        }
        Ok(parsed)
    }

    /// The wallets of the file. A file that is no JSON object has none;
    /// `parse_one` says what is wrong with it.
    fn held(blob: &[u8]) -> (Value, Vec<ColdcardBip>) {
        let value: Value = serde_json::from_slice(blob).unwrap_or(Value::Null);
        let held = ColdcardBip::ALL
            .into_iter()
            .filter(|b| value.get(b.as_json_key()).is_some_and(Value::is_object))
            .collect();
        (value, held)
    }

    /// The refusal of a file that holds several wallets and no choice was made,
    /// or that does not hold the wallet chosen.
    pub(crate) fn choice_refusal(blob: &[u8], choice: Option<ColdcardBip>) -> Option<ToolkitError> {
        let (value, held) = Self::held(blob);
        let what = match choice {
            Some(bip) if !held.is_empty() && !held.contains(&bip) => {
                format!("no {} wallet. It holds:", bip.as_json_key())
            }
            None if held.len() > 1 => format!(
                "{} wallets, one for each address type. Choose the one to import (compare the \
                 first address with your wallet; coins may lie in more than one):",
                held.len()
            ),
            _ => return None,
        };
        Some(ToolkitError::BadInput(format!(
            "import-wallet: coldcard: this Coldcard file holds {what}\n{}",
            Self::list(&value, &held)
        )))
    }

    /// Any one wallet of the file: enough to check the file's networks before
    /// [`ColdcardParser::choice_refusal`] is given.
    pub(crate) fn parse_any(blob: &[u8]) -> Result<Vec<ParsedImport>, ToolkitError> {
        let (value, held) = Self::held(blob);
        let one = held.first().map(|b| Self::only(&value, *b));
        Self::parse_one(one.as_deref().unwrap_or(blob), &mut std::io::sink())
    }

    /// The export with `taken` as its only single-signature wallet.
    fn only(value: &Value, taken: ColdcardBip) -> Vec<u8> {
        let mut one = value.clone();
        if let Some(obj) = one.as_object_mut() {
            obj.retain(|k, _| ColdcardBip::from_name(k).is_none_or(|b| b == taken));
        }
        one.to_string().into_bytes()
    }

    /// One line for each wallet: the words that choose it, its path and its
    /// first address, computed from the key.
    fn list(value: &Value, held: &[ColdcardBip]) -> String {
        let line = |bip: &ColdcardBip| {
            let what = Self::first_address(&Self::only(value, *bip))
                .unwrap_or_else(|e| format!("cannot be read: {}", e.message()));
            format!("  --select-descriptor {}   {what}", bip.as_json_key())
        };
        held.iter().map(line).collect::<Vec<_>>().join("\n")
    }

    fn first_address(one: &[u8]) -> Result<String, ToolkitError> {
        use std::str::FromStr;
        let parsed = Self::parse_one(one, &mut std::io::sink())?;
        let wallet = parsed
            .first()
            .ok_or_else(|| ToolkitError::Internal("coldcard: no wallet parsed".into()))?;
        let descriptor = miniscript::Descriptor::from_str(&wallet.original_descriptor)
            .map_err(|e| ToolkitError::BadInput(e.to_string()))?;
        let first =
            crate::derive_address::derive_receive_addresses(&descriptor, 1, wallet.network)?;
        Ok(format!(
            "m/{}   first address {}",
            wallet.cosigners[0].path,
            first.concat()
        ))
    }

    /// Parse a file with at most one single-signature block.
    fn parse_one(blob: &[u8], stderr: &mut dyn Write) -> Result<Vec<ParsedImport>, ToolkitError> {
        // Step 1: JSON parse.
        let value: Value = serde_json::from_slice(blob).map_err(|e| {
            ToolkitError::ImportWalletParse(format!(
                "import-wallet: coldcard: parse error: invalid JSON: {e}"
            ))
        })?;
        let obj = value.as_object().ok_or_else(|| {
            ToolkitError::ImportWalletParse(
                "import-wallet: coldcard: parse error: top-level JSON value is not an object"
                    .to_string(),
            )
        })?;

        // Step 2: chain → network.
        let chain_str = obj.get("chain").and_then(|v| v.as_str()).ok_or_else(|| {
            ToolkitError::ImportWalletParse(
                "import-wallet: coldcard: parse error: missing or non-string top-level `chain`"
                    .to_string(),
            )
        })?;
        let chain = match chain_str {
            "BTC" => ColdcardChain::Btc,
            "XTN" => ColdcardChain::Xtn,
            "XRT" => ColdcardChain::Xrt,
            _ => {
                return Err(ToolkitError::ImportWalletParse(
                    "import-wallet: coldcard: parse error: `chain` must be \"BTC\", \"XTN\" or \"XRT\""
                        .to_string(),
                ));
            }
        };
        let network = chain.to_network();

        // Step 3: decode xfp.
        let xfp_str = obj.get("xfp").and_then(|v| v.as_str()).ok_or_else(|| {
            ToolkitError::ImportWalletParse(
                "import-wallet: coldcard: parse error: missing or non-string top-level `xfp`"
                    .to_string(),
            )
        })?;
        let xfp = parse_xfp_hex(xfp_str)?;

        // Step 4: optional account (default 0).
        //
        // cycle-5 S-NET L3 ride-along (firewalled from the network helper): the
        // legacy top-level-xpub fallback below (`deriv_path_str_opt == None`
        // arm) interpolates `raw_account` into the origin path. A `>u32::MAX`
        // JSON account value previously truncated via `as u32`, silently
        // rewriting the user's account index in the baked origin annotation. A
        // backup tool must NEVER silently rewrite an index — reject on
        // out-of-range (ImportWalletParse, exit 2) instead of saturating.
        if let Some(v) = obj.get("account") {
            if v.as_u64().is_none() {
                return Err(ToolkitError::ImportWalletParse(format!(
                    "import-wallet: coldcard: parse error: `account` must be a non-negative integer, got {}",
                    super::roundtrip::printed_text(v)
                )));
            }
        }
        let raw_account: u32 = match obj.get("account").and_then(|v| v.as_u64()) {
            Some(n) => u32::try_from(n).map_err(|_| {
                ToolkitError::ImportWalletParse(format!(
                    "import-wallet: coldcard: parse error: `account` value {n} exceeds u32 range \
                     (max {}); a BIP-32 account index must fit in a hardened child number",
                    u32::MAX
                ))
            })?,
            None => 0,
        };

        // Step 5: the one block (`parse_choice` left one).
        let (bip_derivation, account_xpub_str, deriv_path_str_opt) =
            select_dominant_bip(obj, network)?;

        // Step 6: build synthetic descriptor.
        //
        // For per-bipN sub-objects: the sub-object's `deriv` field carries the
        // canonical BIP-44/49/84/86 origin path (`m/<purpose>'/<coin>'/<acct>'`).
        // For legacy top-level-xpub fallback: deriv is inferred from BIP purpose
        // + chain coin-type + account.
        let deriv_str = match deriv_path_str_opt {
            Some(s) => s,
            None => {
                let coin_type = match chain {
                    ColdcardChain::Btc => 0,
                    ColdcardChain::Xtn | ColdcardChain::Xrt => 1,
                };
                let purpose = match bip_derivation {
                    ColdcardBip::Bip44 => 44,
                    ColdcardBip::Bip49 => 49,
                    ColdcardBip::Bip84 => 84,
                    ColdcardBip::Bip86 => 86,
                };
                format!("m/{purpose}'/{coin_type}'/{raw_account}'")
            }
        };
        // Strip leading `m/` for bracket form.
        let deriv_no_m = deriv_str
            .strip_prefix("m/")
            .unwrap_or(deriv_str.strip_prefix('m').unwrap_or(&deriv_str));

        // Normalize the account xpub (handles ypub/zpub/upub/vpub SLIP-132
        // variants by mapping to neutral xpub/tpub form). Coldcard's per-bipN
        // sub-object's `xpub` field IS already the neutral xpub/tpub form per
        // upstream sample (see `wallet_export/coldcard.rs:203` — toolkit's own
        // emitter does this); the legacy top-level `xpub` fallback may carry
        // a SLIP-132 variant prefix.
        let (neutral_xpub_str, _slip132_variant) =
            crate::slip0132::normalize_xpub_prefix(&account_xpub_str).map_err(|e| {
                ToolkitError::ImportWalletParse(format!(
                    "import-wallet: coldcard: parse error: xpub normalize: {}",
                    e.message()
                ))
            })?;

        // Build bracketed descriptor: `<wrapper>([xfp/deriv_no_m]xpub/<0;1>/*)`.
        let xfp_hex_lower = format!("{:02x}{:02x}{:02x}{:02x}", xfp[0], xfp[1], xfp[2], xfp[3]);
        let bracketed = format!("[{xfp_hex_lower}/{deriv_no_m}]{neutral_xpub_str}/<0;1>/*");
        let wrapped = match bip_derivation {
            ColdcardBip::Bip44 => format!("pkh({bracketed})"),
            ColdcardBip::Bip49 => format!("sh(wpkh({bracketed}))"),
            ColdcardBip::Bip84 => format!("wpkh({bracketed})"),
            ColdcardBip::Bip86 => format!("tr({bracketed})"),
        };

        // Step 7: feed through the existing pipeline.
        let (placeholder_form, parsed_keys, parsed_fingerprints) =
            concrete_keys_to_placeholders(&wrapped).map_err(|e| {
                ToolkitError::ImportWalletParse(e.message().replacen(
                    "import-wallet: bsms:",
                    "import-wallet: coldcard:",
                    1,
                ))
            })?;

        let descriptor = parse_descriptor::parse_descriptor(
            &placeholder_form,
            &parsed_keys,
            &parsed_fingerprints,
        )
        .map_err(|e| {
            ToolkitError::ImportWalletParse(format!(
                "import-wallet: coldcard: parse error: {}",
                e.message()
            ))
        })?;

        // Step 8: single ResolvedSlot.
        let (xpub, fp, path) = build_slot_fields(&wrapped)?;
        debug_assert_eq!(xpub_to_65(&xpub), parsed_keys[0].payload);
        let cosigners: Vec<ResolvedSlot> = vec![ResolvedSlot {
            xpub,
            fingerprint: fp,
            path,
            entropy: None,
            master_xpub: None,
            language: None,
            _entropy_pin: None,
        }];
        validate_watch_only_resolved(&cosigners)?;

        // Single-sig: threshold is None.
        let threshold: Option<u8> = None;

        // Step 9: dropped-field detection + stderr NOTICE.
        let mut dropped_fields: Vec<String> = Vec::new();
        for (k, _) in obj.iter() {
            if !COLDCARD_PRESERVED_TOP_LEVEL_KEYS.contains(&k.as_str()) {
                dropped_fields.push(k.clone());
            }
        }
        if !dropped_fields.is_empty() {
            writeln!(
                stderr,
                "notice: import-wallet: coldcard: dropped envelope fields {}: not preserved in bundle output (key-state only)",
                super::roundtrip::shown_names(&dropped_fields)
            )
            .map_err(ToolkitError::Io)?;
        }

        let source_metadata = ColdcardSourceMetadata {
            chain,
            xfp,
            bip_derivation,
            raw_account,
            dropped_fields,
        };

        // Step 10: reconstruct original_descriptor with a freshly-computed
        // BIP-380 checksum. On checksum-engine failure (non-ASCII), fall back
        // to verbatim. Mirrors `wallet_import/specter.rs:301` discipline.
        let original_descriptor = match recompute_descriptor_checksum(&wrapped) {
            Ok(s) => s,
            Err(_) => wrapped.clone(),
        };

        Ok(vec![ParsedImport {
            descriptor,
            original_descriptor,
            cosigners,
            network,
            threshold,
            provenance: ImportProvenance::Coldcard(source_metadata),
        }])
    }
}

/// Compare only after the CLI has accepted the network and block selection. A file whose
/// first address is not the one of its key is refused, as a BSMS record is.
pub(crate) fn first_address_audit(wallet: &ParsedImport, blob: &[u8]) -> Result<(), ToolkitError> {
    let ImportProvenance::Coldcard(meta) = &wallet.provenance else {
        return Ok(());
    };
    let obj: Value =
        serde_json::from_slice(blob).map_err(|e| ToolkitError::BadInput(e.to_string()))?;
    let bip_derivation = meta.bip_derivation;
    let wrapped = &wallet.original_descriptor;
    let network = wallet.network;
    if let Some(first) = obj
        .get(bip_derivation.as_json_key())
        .and_then(|block| block.get("first"))
    {
        let public = wrapped
            .parse::<miniscript::Descriptor<miniscript::DescriptorPublicKey>>()
            .map_err(|e| ToolkitError::BadInput(e.to_string()))?;
        let computed =
            crate::derive_address::derive_receive_addresses(&public, 1, network)?.remove(0);
        // The same script and both real bitcoin or both not: a file of testnet is read
        // on signet and regtest too, and BIP-173 allows capitals.
        let read = |text: &str| text.trim().parse::<bitcoin::Address<_>>().ok();
        let same = first.as_str().and_then(read).is_some_and(|stated| {
            let real = stated.is_valid_for_network(bitcoin::Network::Bitcoin);
            real == (network == bitcoin::Network::Bitcoin)
                && read(&computed).is_some_and(|c| {
                    c.assume_checked().script_pubkey() == stated.assume_checked().script_pubkey()
                })
        });
        if !same {
            return Err(ToolkitError::ImportWalletParse(format!(
                "import-wallet: coldcard: the file says the wallet's first address is {}, but its \
                 key gives {computed}. One of the two was changed or damaged, so nothing was made. \
                 Export the file from the Coldcard again, and compare its first address with what \
                 the device shows",
                super::roundtrip::printed_text(first)
            )));
        }
    }

    Ok(())
}

/// Decode an 8-hex-uppercase (or lowercase; we tolerate both) xfp string into
/// a 4-byte fingerprint array. Coldcard upstream emits uppercase per
/// `wallet_export/coldcard.rs:155`'s `to_uppercase()` step; users hand-editing
/// blobs might lowercase it — both forms accepted.
fn parse_xfp_hex(s: &str) -> Result<[u8; 4], ToolkitError> {
    if s.len() != 8 {
        return Err(ToolkitError::ImportWalletParse(format!(
            "import-wallet: coldcard: parse error: `xfp` must be 8 hex characters, got {} characters",
            s.len()
        )));
    }
    if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ToolkitError::ImportWalletParse(
            "import-wallet: coldcard: parse error: `xfp` must contain only hex digits".to_string(),
        ));
    }
    let mut out = [0u8; 4];
    for i in 0..4 {
        out[i] = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).map_err(|e| {
            ToolkitError::ImportWalletParse(format!(
                "import-wallet: coldcard: parse error: `xfp` hex decode: {e}"
            ))
        })?;
    }
    Ok(out)
}

/// The one block of a file, or its legacy top-level xpub. Returns `(bip, account_xpub_string,
/// derivation_path_string_or_none)`.
///
/// `parse_choice` leaves at most one of bip44/49/84/86. bip48_*
/// blocks are ignored (multisig case is `--format coldcard-multisig`).
///
/// For per-bipN sub-objects: extracts `xpub` + `deriv` fields. Legacy fallback
/// infers BIP from the top-level xpub's SLIP-132 prefix (zpub → BIP-84,
/// ypub → BIP-49, xpub → BIP-44; tpub/upub/vpub on XTN map similarly).
fn select_dominant_bip(
    obj: &serde_json::Map<String, Value>,
    network: bitcoin::Network,
) -> Result<(ColdcardBip, String, Option<String>), ToolkitError> {
    for bip in ColdcardBip::ALL {
        let key = bip.as_json_key();
        if let Some(sub) = obj.get(key).and_then(|v| v.as_object()) {
            let xpub = sub
                .get("xpub")
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    ToolkitError::ImportWalletParse(format!(
                        "import-wallet: coldcard: parse error: `{key}.xpub` missing or not a string"
                    ))
                })?
                .to_string();
            let deriv = sub
                .get("deriv")
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    ToolkitError::ImportWalletParse(format!(
                        "import-wallet: coldcard: parse error: `{key}.deriv` missing or not a string"
                    ))
                })?
                .to_string();
            return Ok((bip, xpub, Some(deriv)));
        }
    }
    // Fallback: legacy top-level xpub (Mk1/Mk2 firmware). Infer BIP from
    // SLIP-132 prefix.
    if let Some(xpub_str) = obj.get("xpub").and_then(|v| v.as_str()) {
        // A depth-0 top-level `xpub` is the MASTER xpub
        // (Coldcard generic-wallet-export.md), never an account xpub.
        if let Ok((neutral, _)) = crate::slip0132::normalize_xpub_prefix(xpub_str) {
            use std::str::FromStr;
            if let Ok(x) = Xpub::from_str(&neutral) {
                if x.depth == 0 {
                    return Err(ToolkitError::ImportWalletParse(
                        "import-wallet: coldcard: parse error: top-level `xpub` is a depth-0 master xpub, not an account xpub; no bip44/bip49/bip84/bip86 block to import"
                            .to_string(),
                    ));
                }
            }
        }
        let bip = infer_bip_from_xpub_prefix(xpub_str, network)?;
        return Ok((bip, xpub_str.to_string(), None));
    }
    Err(ToolkitError::ImportWalletParse(
        "import-wallet: coldcard: parse error: no dominant derivation block found; \
         expected one of {bip86, bip84, bip49, bip44, xpub (legacy)} at top level"
            .to_string(),
    ))
}

/// Legacy-fallback BIP inference from top-level xpub's SLIP-132 prefix.
/// zpub/vpub → BIP-84, ypub/upub → BIP-49, xpub/tpub → BIP-44.
/// (BIP-86 has no SLIP-132 prefix variant; legacy firmware never emitted bip86.)
fn infer_bip_from_xpub_prefix(
    xpub_str: &str,
    _network: bitcoin::Network,
) -> Result<ColdcardBip, ToolkitError> {
    let prefix_4 = xpub_str
        .get(..4)
        .ok_or_else(|| {
            ToolkitError::ImportWalletParse(
                "import-wallet: coldcard: parse error: legacy top-level `xpub` is too short to identify SLIP-132 variant"
                    .to_string(),
            )
        })?;
    match prefix_4 {
        "xpub" | "tpub" => Ok(ColdcardBip::Bip44),
        "ypub" | "upub" => Ok(ColdcardBip::Bip49),
        "zpub" | "vpub" => Ok(ColdcardBip::Bip84),
        other => Err(ToolkitError::ImportWalletParse(format!(
            "import-wallet: coldcard: parse error: legacy top-level `xpub` has unrecognized SLIP-132 prefix {other:?}; expected one of xpub/tpub/ypub/upub/zpub/vpub"
        ))),
    }
}

/// Build the typed slot fields (xpub, fingerprint, path) from the synthesized
/// descriptor body. Mirrors `wallet_import/specter.rs` `build_slot_fields` —
/// coldcard descriptors carry exactly one origin annotation (single-sig:
/// exactly one slot). The bracketed origin is rebuilt on demand from
/// fingerprint+path via `ResolvedSlot::bracketed_origin()`.
fn build_slot_fields(
    descriptor_body: &str,
) -> Result<(Xpub, Fingerprint, DerivationPath), ToolkitError> {
    let origins =
        crate::wallet_import::pipeline::extract_origin_components(descriptor_body, "coldcard")?;
    let (fp, path, xpub_str) = origins
        .into_iter()
        .next()
        .expect("extract_origin_components guarantees non-empty");
    crate::wallet_import::pipeline::finalize_slot_fields(fp, path, &xpub_str, "coldcard")
}

/// Recompute the BIP-380 checksum for the descriptor body. Mirrors
/// `wallet_import/specter.rs:484`'s `recompute_descriptor_checksum` shape.
fn recompute_descriptor_checksum(body: &str) -> Result<String, ToolkitError> {
    use miniscript::descriptor::checksum::Engine as ChecksumEngine;
    let body_no_csum = match body.rsplit_once('#') {
        Some((b, _)) => b,
        None => body,
    };
    let mut eng = ChecksumEngine::new();
    eng.input(body_no_csum).map_err(|e| {
        ToolkitError::ImportWalletParse(format!(
            "import-wallet: coldcard: checksum engine input rejected: {}",
            crate::wallet_import::roundtrip::printed_text(e)
        ))
    })?;
    let csum = eng.checksum();
    Ok(format!("{body_no_csum}#{csum}"))
}

/// Reference the `ChildNumber` import to suppress unused-warning when the
/// pattern is consumed via `DerivationPath::from_str` (full-path-string
/// roundtrip).
#[allow(dead_code)]
const _CHILD_NUMBER_USED: fn(ChildNumber) = |_| {};

/// Strip ASCII leading whitespace before checking for `{` prefix. Mirrors
/// the helper in `wallet_import/specter.rs:503` (`trim_leading_ws`).
fn trim_leading_ws(blob: &[u8]) -> &[u8] {
    let mut i = 0;
    while i < blob.len()
        && (blob[i] == b' ' || blob[i] == b'\t' || blob[i] == b'\n' || blob[i] == b'\r')
    {
        i += 1;
    }
    &blob[i..]
}

#[cfg(test)]
mod tests {
    use super::*;

    // -------------------------------------------------------------------------
    // Sniff: positive cases (SPEC §11.3 Q3 lock — chain + xfp + ≥1 derivation marker)
    // -------------------------------------------------------------------------

    #[test]
    fn sniff_true_on_modern_bip84_blob() {
        let blob = br#"{
            "chain": "BTC",
            "xfp": "B8688DF1",
            "account": 0,
            "bip84": {
                "name": "p2wpkh",
                "deriv": "m/84'/0'/0'",
                "xfp": "B8688DF1",
                "xpub": "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX",
                "_pub": "zpubDFXrR8dxAH7gFqHkw9JvNXqVkPiTMfb4P4n2RvBT3PSnD3iJWHsodaR7g2ND2VPiR1iCqXcLqCCdKM7ZN3Hh3hQrFqdjsLkhBwYHbLAQt2T",
                "first": "bc1qjyf0xzn0eyl9d0glujytdq2t5kdq0u4lcj6xtg"
            }
        }"#;
        assert!(ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_true_on_legacy_xpub_only_blob() {
        // SPEC §11.3 firmware-variance table: Mk1/Mk2 firmware emitted only
        // a top-level `xpub` (no per-bipN blocks). Sniff still accepts via
        // the at-least-one-of disjunction.
        let blob = br#"{
            "chain": "BTC",
            "xfp": "B8688DF1",
            "xpub": "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX"
        }"#;
        assert!(ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_true_on_multi_bip_blob() {
        // Modern Coldcard firmware emits BOTH bip44, bip49, bip84 in one
        // envelope (and optionally bip86 / bip48_*). Sniff is shape-only —
        // dominant-BIP selection happens at parse time per SPEC §11.3.1.
        let blob = br#"{
            "chain": "BTC",
            "xfp": "B8688DF1",
            "account": 0,
            "bip44": {"name":"p2pkh","deriv":"m/44'/0'/0'","xfp":"B8688DF1","xpub":"xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX","first":"1FRBR4iY3XQhytKwgZmnjJyCSGsXHm9gBL"},
            "bip49": {"name":"p2wpkh-p2sh","deriv":"m/49'/0'/0'","xfp":"B8688DF1","xpub":"xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX","_pub":"ypubDExampleYpub","first":"3FZ..."},
            "bip84": {"name":"p2wpkh","deriv":"m/84'/0'/0'","xfp":"B8688DF1","xpub":"xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX","_pub":"zpubDExampleZpub","first":"bc1q..."}
        }"#;
        assert!(ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_true_on_bip86_taproot_blob() {
        // Mk4+ firmware adds bip86 (taproot).
        let blob = br#"{
            "chain": "BTC",
            "xfp": "B8688DF1",
            "account": 0,
            "bip86": {"name":"p2tr","deriv":"m/86'/0'/0'","xfp":"B8688DF1","xpub":"xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX","first":"bc1p..."}
        }"#;
        assert!(ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_true_on_testnet_xtn_blob() {
        let blob = br#"{
            "chain": "XTN",
            "xfp": "704C7836",
            "account": 0,
            "bip84": {"name":"p2wpkh","deriv":"m/84'/1'/0'","xfp":"704C7836","xpub":"tpubDEgS9fUEpucKatmvKAv21v8nViHxR6rsV7ohMWK4YjsWd4EWT3w8YzMgMEvNrDfsUANbid74WRFpr3Gym8UHBSLnqg6b1Lzvibw87cLSctC","_pub":"vpubDExampleVpub","first":"tb1q..."}
        }"#;
        assert!(ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_true_on_bip48_only_blob() {
        // Q firmware adds bip48_1/bip48_2 multisig hints. They are sniff-positive
        // markers but the single-sig parser ignores them at parse time (multisig
        // case is `--format coldcard-multisig`). Sniff is shape-only — at-least-
        // one-of disjunction means bip48_* alone satisfies sniff.
        let blob = br#"{
            "chain": "BTC",
            "xfp": "B8688DF1",
            "account": 0,
            "bip48_2": {"name":"p2wsh","deriv":"m/48'/0'/0'/2'","xfp":"B8688DF1","xpub":"xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX"}
        }"#;
        assert!(ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_tolerates_leading_whitespace() {
        let blob = br#"
        {
            "chain": "BTC",
            "xfp": "B8688DF1",
            "xpub": "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX"
        }"#;
        assert!(ColdcardParser::sniff(blob));
    }

    // -------------------------------------------------------------------------
    // Sniff: negative cases
    // -------------------------------------------------------------------------

    #[test]
    fn sniff_false_on_missing_chain() {
        let blob = br#"{"xfp":"B8688DF1","xpub":"xpub..."}"#;
        assert!(!ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_false_on_chain_main_not_btc() {
        // Bitcoin Core uses `"chain": "main"` — Coldcard uses `"BTC"`. The
        // sniff must reject `main` to keep the format-disambiguation strict.
        let blob = br#"{"chain":"main","xfp":"B8688DF1","xpub":"xpub..."}"#;
        assert!(!ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_false_on_chain_test_not_xtn() {
        let blob = br#"{"chain":"test","xfp":"704C7836","xpub":"tpub..."}"#;
        assert!(!ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_false_on_missing_xfp() {
        let blob = br#"{"chain":"BTC","xpub":"xpub..."}"#;
        assert!(!ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_false_on_xfp_not_string() {
        // `xfp` is conventionally an uppercase hex string, NOT an integer.
        // Coldcard firmware emits it as a string; the sniff must reject the
        // wrong-type form to keep format disambiguation strict.
        let blob = br#"{"chain":"BTC","xfp":3094905841,"xpub":"xpub..."}"#;
        assert!(!ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_false_on_chain_only_no_derivation_marker() {
        // chain + xfp alone is not enough — need at least one of the
        // derivation markers per the Q3 disjunction.
        let blob = br#"{"chain":"BTC","xfp":"B8688DF1","account":0}"#;
        assert!(!ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_false_on_invalid_json() {
        let blob = br#"{"chain":"BTC","xfp":"B8688DF1","xpub":"xpub..."#;
        assert!(!ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_false_on_top_level_array() {
        let blob = br#"[{"chain":"BTC","xfp":"B8688DF1","xpub":"xpub..."}]"#;
        assert!(!ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_false_on_empty_blob() {
        assert!(!ColdcardParser::sniff(b""));
    }

    #[test]
    fn sniff_false_on_random_text() {
        assert!(!ColdcardParser::sniff(b"some random text\n"));
    }

    // -------------------------------------------------------------------------
    // Sniff: cross-format negative — must NOT match other vendor blobs
    // -------------------------------------------------------------------------

    #[test]
    fn sniff_false_on_bsms_blob() {
        let blob = b"BSMS 1.0\nwpkh([deadbeef/84'/0'/0']xpub.../0/*)#abcdefgh\n";
        assert!(!ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_false_on_bitcoin_core_listdescriptors() {
        // Bitcoin Core `listdescriptors` lacks `chain` and `xfp` keys; the
        // sniff must reject.
        let blob =
            br#"{"wallet_name":"a","descriptors":[{"desc":"wpkh(xpub.../<0;1>/*)#abcdefgh"}]}"#;
        assert!(!ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_false_on_specter_blob() {
        // Specter carries `label`+`blockheight`+`descriptor`+`devices`; lacks
        // Coldcard's `chain`+`xfp`.
        let blob = br#"{
            "label":"Daily","blockheight":800000,
            "descriptor":"wpkh([5436d724/84'/0'/0']xpub.../<0;1>/*)#abcdefgh",
            "devices":[{"type":"coldcard","label":"primary"}]
        }"#;
        assert!(!ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_false_on_sparrow_blob() {
        // Sparrow lacks `chain`+`xfp` at top level.
        let blob = br#"{
            "policyType":"SINGLE","scriptType":"P2WPKH",
            "defaultPolicy":{"miniscript":{"script":"wpkh(@0/**)"}},
            "keystores":[{"keyDerivation":{"masterFingerprint":"5436d724","derivation":"m/84'/0'/0'"},
                "extendedPublicKey":"xpub..."}]
        }"#;
        assert!(!ColdcardParser::sniff(blob));
    }

    #[test]
    fn sniff_false_on_coldcard_multisig_text() {
        // Coldcard multisig is text-shape (not JSON) — leads with `Name:`.
        let blob = b"Name: ms-2of3\nPolicy: 2 of 3\nDerivation: m/48'/0'/0'/2'\nFormat: P2WSH\n";
        assert!(!ColdcardParser::sniff(blob));
    }

    // ========================================================================
    // P3B PARSE cells — dominant-BIP selection + slot construction
    // ========================================================================

    fn parse(blob: &[u8]) -> Result<Vec<ParsedImport>, ToolkitError> {
        let mut stderr = Vec::new();
        ColdcardParser::parse(blob, &mut stderr)
    }

    fn parse_capturing_stderr(blob: &[u8]) -> (Result<Vec<ParsedImport>, ToolkitError>, String) {
        let mut stderr = Vec::new();
        let r = ColdcardParser::parse(blob, &mut stderr);
        (r, String::from_utf8(stderr).unwrap_or_default())
    }

    // Reusable test xpubs from `core-bip84-mainnet.json` / `core-bip49-mainnet.json`.
    const XPUB_84: &str = "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX";
    const XPUB_49: &str = "xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6";
    const TPUB_84_TESTNET: &str = "tpubDEgS9fUEpucKatmvKAv21v8nViHxR6rsV7ohMWK4YjsWd4EWT3w8YzMgMEvNrDfsUANbid74WRFpr3Gym8UHBSLnqg6b1Lzvibw87cLSctC";

    #[test]
    fn parse_bip84_mainnet_happy_path() {
        let blob = format!(
            r#"{{
                "chain":"BTC","xfp":"B8688DF1","account":0,
                "bip84": {{"name":"p2wpkh","deriv":"m/84'/0'/0'","xfp":"B8688DF1","xpub":"{XPUB_84}","first":"bc1q..."}}
            }}"#,
        );
        let parsed = parse(blob.as_bytes()).unwrap();
        assert_eq!(parsed.len(), 1);
        let p = &parsed[0];
        assert_eq!(p.cosigners.len(), 1);
        assert_eq!(p.network, bitcoin::Network::Bitcoin);
        assert_eq!(p.threshold, None);
        assert_eq!(p.cosigners[0].fingerprint.to_string(), "b8688df1");
        // Origin path components must match BIP-84 m/84'/0'/0'.
        let path_str = format!("{}", p.cosigners[0].path);
        assert!(
            path_str == "84'/0'/0'" || path_str == "m/84'/0'/0'",
            "expected BIP-84 path; got: {path_str:?}"
        );
        match &p.provenance {
            ImportProvenance::Coldcard(m) => {
                assert_eq!(m.chain, ColdcardChain::Btc);
                assert_eq!(m.bip_derivation, ColdcardBip::Bip84);
                assert_eq!(m.raw_account, 0);
                assert_eq!(m.xfp, [0xB8, 0x68, 0x8D, 0xF1]);
            }
            other => panic!("expected Coldcard provenance, got: {other:?}"),
        }
        // wpkh wrapper.
        assert!(
            p.original_descriptor.starts_with("wpkh("),
            "BIP-84 must emit wpkh(...); got: {}",
            p.original_descriptor
        );
    }

    #[test]
    fn parse_bip44_mainnet_happy_path() {
        let blob = format!(
            r#"{{
                "chain":"BTC","xfp":"B8688DF1","account":0,
                "bip44": {{"name":"p2pkh","deriv":"m/44'/0'/0'","xfp":"B8688DF1","xpub":"{XPUB_84}","first":"1..."}}
            }}"#,
        );
        let parsed = parse(blob.as_bytes()).unwrap();
        assert_eq!(parsed.len(), 1);
        let p = &parsed[0];
        assert_eq!(p.network, bitcoin::Network::Bitcoin);
        assert!(p.original_descriptor.starts_with("pkh("));
        match &p.provenance {
            ImportProvenance::Coldcard(m) => {
                assert_eq!(m.bip_derivation, ColdcardBip::Bip44);
            }
            _ => panic!("provenance"),
        }
    }

    #[test]
    fn parse_bip49_mainnet_happy_path() {
        let blob = format!(
            r#"{{
                "chain":"BTC","xfp":"28645006","account":0,
                "bip49": {{"name":"p2wpkh-p2sh","deriv":"m/49'/0'/0'","xfp":"28645006","xpub":"{XPUB_49}","_pub":"ypub...","first":"3..."}}
            }}"#,
        );
        let parsed = parse(blob.as_bytes()).unwrap();
        assert_eq!(parsed.len(), 1);
        let p = &parsed[0];
        assert!(
            p.original_descriptor.starts_with("sh(wpkh("),
            "BIP-49 must emit sh(wpkh(...)); got: {}",
            p.original_descriptor
        );
        match &p.provenance {
            ImportProvenance::Coldcard(m) => {
                assert_eq!(m.bip_derivation, ColdcardBip::Bip49);
                assert_eq!(m.xfp, [0x28, 0x64, 0x50, 0x06]);
            }
            _ => panic!("provenance"),
        }
    }

    #[test]
    fn parse_bip86_taproot_mainnet_happy_path() {
        let blob = format!(
            r#"{{
                "chain":"BTC","xfp":"B8688DF1","account":0,
                "bip86": {{"name":"p2tr","deriv":"m/86'/0'/0'","xfp":"B8688DF1","xpub":"{XPUB_84}","first":"bc1p..."}}
            }}"#,
        );
        let parsed = parse(blob.as_bytes()).unwrap();
        assert_eq!(parsed.len(), 1);
        let p = &parsed[0];
        assert!(
            p.original_descriptor.starts_with("tr("),
            "BIP-86 must emit tr(...); got: {}",
            p.original_descriptor
        );
        match &p.provenance {
            ImportProvenance::Coldcard(m) => {
                assert_eq!(m.bip_derivation, ColdcardBip::Bip86);
            }
            _ => panic!("provenance"),
        }
    }

    #[test]
    fn parse_xtn_testnet_inferred_network() {
        let blob = format!(
            r#"{{
                "chain":"XTN","xfp":"704C7836","account":0,
                "bip84": {{"name":"p2wpkh","deriv":"m/84'/1'/0'","xfp":"704C7836","xpub":"{TPUB_84_TESTNET}","_pub":"vpub...","first":"tb1q..."}}
            }}"#,
        );
        let parsed = parse(blob.as_bytes()).unwrap();
        assert_eq!(parsed[0].network, bitcoin::Network::Testnet);
        match &parsed[0].provenance {
            ImportProvenance::Coldcard(m) => assert_eq!(m.chain, ColdcardChain::Xtn),
            _ => panic!("provenance"),
        }
    }

    /// A file of several wallets: none is taken without a choice, and the choice
    /// is the one parsed.
    #[test]
    fn parse_several_blocks_needs_a_choice() {
        let blob = format!(
            r#"{{
                "chain":"BTC","xfp":"B8688DF1","account":0,
                "bip49": {{"name":"p2wpkh-p2sh","deriv":"m/49'/0'/0'","xfp":"B8688DF1","xpub":"{XPUB_49}","_pub":"ypub...","first":"3..."}},
                "bip84": {{"name":"p2wpkh","deriv":"m/84'/0'/0'","xfp":"B8688DF1","xpub":"{XPUB_84}","_pub":"zpub...","first":"bc1q..."}},
                "bip86": {{"name":"p2tr","deriv":"m/86'/0'/0'","xfp":"B8688DF1","xpub":"{XPUB_84}","first":"bc1p..."}}
            }}"#,
        );
        let refused = parse(blob.as_bytes()).unwrap_err().message();
        assert!(refused.contains("holds 3 wallets"), "{refused}");
        for (bip, wrapper) in [
            (ColdcardBip::Bip49, "sh(wpkh("),
            (ColdcardBip::Bip84, "wpkh("),
            (ColdcardBip::Bip86, "tr("),
        ] {
            let mut said = Vec::new();
            let parsed =
                ColdcardParser::parse_choice(blob.as_bytes(), Some(bip), &mut said).unwrap();
            match &parsed[0].provenance {
                ImportProvenance::Coldcard(m) => assert_eq!(m.bip_derivation, bip),
                _ => panic!("provenance"),
            }
            assert!(parsed[0].original_descriptor.starts_with(wrapper));
        }
    }

    #[test]
    fn parse_legacy_top_level_xpub_only_infers_bip44_from_xpub_prefix() {
        // Mk1/Mk2 firmware: only `xpub` at top level (no bipNN sub-objects).
        let blob = format!(r#"{{"chain":"BTC","xfp":"B8688DF1","xpub":"{XPUB_84}"}}"#,);
        let parsed = parse(blob.as_bytes()).unwrap();
        assert_eq!(parsed.len(), 1);
        match &parsed[0].provenance {
            ImportProvenance::Coldcard(m) => {
                // Top-level xpub starts with "xpub" → BIP-44 by SLIP-132 inference.
                assert_eq!(m.bip_derivation, ColdcardBip::Bip44);
                assert_eq!(m.raw_account, 0);
            }
            _ => panic!("provenance"),
        }
        // Legacy fallback synthesizes deriv path m/44'/0'/0' for BTC + account 0.
        assert!(parsed[0].original_descriptor.contains("44'/0'/0'"));
    }

    #[test]
    fn parse_bip48_only_blob_refused_no_dominant_singlesig_block() {
        // bip48_* keys satisfy sniff (Q3 disjunction includes them) but the
        // single-sig parser must refuse — bip48_* are multisig hints; the
        // multisig case is `--format coldcard-multisig` (SPEC §11.3.1 rule 6).
        let blob = format!(
            r#"{{
                "chain":"BTC","xfp":"B8688DF1","account":0,
                "bip48_2": {{"name":"p2wsh","deriv":"m/48'/0'/0'/2'","xfp":"B8688DF1","xpub":"{XPUB_84}"}}
            }}"#,
        );
        let err = parse(blob.as_bytes()).unwrap_err();
        let msg = format!("{err:?}");
        assert!(
            msg.contains("coldcard") && msg.contains("no dominant derivation block"),
            "expected coldcard 'no dominant block' refusal; got: {msg}"
        );
    }

    #[test]
    fn parse_emits_notice_for_dropped_fields() {
        let blob = format!(
            r#"{{
                "chain":"BTC","xfp":"B8688DF1","account":0,
                "bip84": {{"name":"p2wpkh","deriv":"m/84'/0'/0'","xfp":"B8688DF1","xpub":"{XPUB_84}","_pub":"zpub...","first":"bc1q..."}},
                "extra_field":"this should be in dropped_fields",
                "another":"too"
            }}"#,
        );
        let (res, stderr) = parse_capturing_stderr(blob.as_bytes());
        let parsed = res.unwrap();
        assert!(
            stderr.contains("notice: import-wallet: coldcard: dropped envelope fields")
                && stderr.contains("extra_field")
                && stderr.contains("another"),
            "expected NOTICE listing both dropped fields; got: {stderr}"
        );
        match &parsed[0].provenance {
            ImportProvenance::Coldcard(m) => {
                assert!(m.dropped_fields.iter().any(|f| f == "extra_field"));
                assert!(m.dropped_fields.iter().any(|f| f == "another"));
            }
            _ => panic!("provenance"),
        }
    }

    #[test]
    fn parse_malformed_json_refused() {
        let err = parse(b"{not json").unwrap_err();
        let msg = format!("{err:?}");
        assert!(
            msg.contains("coldcard") && msg.contains("invalid JSON"),
            "expected coldcard invalid-JSON error; got: {msg}"
        );
    }

    #[test]
    fn parse_missing_chain_refused() {
        let blob = format!(
            r#"{{"xfp":"B8688DF1","bip84":{{"name":"p2wpkh","deriv":"m/84'/0'/0'","xfp":"B8688DF1","xpub":"{XPUB_84}","first":"bc1q..."}}}}"#,
        );
        let err = parse(blob.as_bytes()).unwrap_err();
        let msg = format!("{err:?}");
        assert!(
            msg.contains("coldcard") && msg.contains("`chain`"),
            "expected coldcard missing-chain error; got: {msg}"
        );
    }

    #[test]
    fn parse_unrecognized_chain_value_refused() {
        let blob = format!(
            r#"{{"chain":"main","xfp":"B8688DF1","bip84":{{"name":"p2wpkh","deriv":"m/84'/0'/0'","xfp":"B8688DF1","xpub":"{XPUB_84}","first":"bc1q..."}}}}"#,
        );
        let err = parse(blob.as_bytes()).unwrap_err();
        let msg = format!("{err:?}");
        assert!(
            msg.contains("coldcard") && msg.contains("`chain`"),
            "expected coldcard chain-not-BTC-or-XTN error; got: {msg}"
        );
    }

    #[test]
    fn parse_bad_xfp_length_refused() {
        let blob = format!(
            r#"{{"chain":"BTC","xfp":"DEAD","bip84":{{"name":"p2wpkh","deriv":"m/84'/0'/0'","xfp":"DEAD","xpub":"{XPUB_84}","first":"bc1q..."}}}}"#,
        );
        let err = parse(blob.as_bytes()).unwrap_err();
        let msg = format!("{err:?}");
        assert!(
            msg.contains("coldcard") && msg.contains("`xfp`") && msg.contains("8 hex"),
            "expected coldcard xfp-length error; got: {msg}"
        );
    }

    #[test]
    fn parse_bip84_sub_missing_xpub_refused() {
        let blob = r#"{"chain":"BTC","xfp":"B8688DF1","bip84":{"name":"p2wpkh","deriv":"m/84'/0'/0'","xfp":"B8688DF1"}}"#;
        let err = parse(blob.as_bytes()).unwrap_err();
        let msg = format!("{err:?}");
        assert!(
            msg.contains("coldcard") && msg.contains("`bip84.xpub`"),
            "expected coldcard bip84.xpub missing error; got: {msg}"
        );
    }

    #[test]
    fn parse_lowercase_xfp_tolerated() {
        // Coldcard upstream emits uppercase but lowercase is tolerated.
        let blob = format!(
            r#"{{"chain":"BTC","xfp":"b8688df1","bip84":{{"name":"p2wpkh","deriv":"m/84'/0'/0'","xfp":"b8688df1","xpub":"{XPUB_84}","first":"bc1q..."}}}}"#,
        );
        let parsed = parse(blob.as_bytes()).unwrap();
        match &parsed[0].provenance {
            ImportProvenance::Coldcard(m) => assert_eq!(m.xfp, [0xB8, 0x68, 0x8D, 0xF1]),
            _ => panic!("provenance"),
        }
    }

    // ========================================================================
    // Fixture-driven cells (load tests/fixtures/wallet_import/coldcard-*.json)
    // ========================================================================

    fn load_fixture(name: &str) -> Vec<u8> {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/wallet_import")
            .join(name);
        std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
    }

    #[test]
    fn coldcard_first_checked_against_key() {
        let fixture = load_fixture("coldcard-singlesig-bip84-mainnet.json");
        let mut v: Value = serde_json::from_slice(&fixture).unwrap();
        // Same published account as bsms-4line-singlesig-wpkh.txt.
        for (first, refused) in [
            ("bc1qgq7933ydtlwfgcq48zapuu2kfn8cwpcds2gr63", false),
            ("wrong", true),
        ] {
            v["bip84"]["first"] = Value::String(first.into());
            let mut err = Vec::new();
            let blob = serde_json::to_vec(&v).unwrap();
            let wallets = ColdcardParser::parse(&blob, &mut err).unwrap();
            let audit = first_address_audit(&wallets[0], &blob);
            assert_eq!(audit.is_err(), refused, "{first}: {audit:?}");
        }
    }

    #[test]
    fn fixture_singlesig_bip84_mainnet_parses_clean() {
        let blob = load_fixture("coldcard-singlesig-bip84-mainnet.json");
        let parsed = parse(&blob).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].cosigners.len(), 1);
        assert_eq!(parsed[0].network, bitcoin::Network::Bitcoin);
        match &parsed[0].provenance {
            ImportProvenance::Coldcard(m) => assert_eq!(m.bip_derivation, ColdcardBip::Bip84),
            _ => panic!("provenance"),
        }
    }

    #[test]
    fn fixture_singlesig_bip49_mainnet_parses_clean() {
        let blob = load_fixture("coldcard-singlesig-bip49-mainnet.json");
        let parsed = parse(&blob).unwrap();
        assert_eq!(parsed.len(), 1);
        match &parsed[0].provenance {
            ImportProvenance::Coldcard(m) => assert_eq!(m.bip_derivation, ColdcardBip::Bip49),
            _ => panic!("provenance"),
        }
    }

    #[test]
    fn fixture_singlesig_bip44_mainnet_parses_clean() {
        let blob = load_fixture("coldcard-singlesig-bip44-mainnet.json");
        let parsed = parse(&blob).unwrap();
        assert_eq!(parsed.len(), 1);
        match &parsed[0].provenance {
            ImportProvenance::Coldcard(m) => assert_eq!(m.bip_derivation, ColdcardBip::Bip44),
            _ => panic!("provenance"),
        }
    }

    #[test]
    fn fixture_singlesig_bip84_xtn_testnet_parses_clean() {
        let blob = load_fixture("coldcard-singlesig-bip84-xtn-testnet.json");
        let parsed = parse(&blob).unwrap();
        assert_eq!(parsed[0].network, bitcoin::Network::Testnet);
        match &parsed[0].provenance {
            ImportProvenance::Coldcard(m) => {
                assert_eq!(m.bip_derivation, ColdcardBip::Bip84);
                assert_eq!(m.chain, ColdcardChain::Xtn);
            }
            _ => panic!("provenance"),
        }
    }

    #[test]
    fn fixture_singlesig_bip86_taproot_mainnet_parses_clean() {
        let blob = load_fixture("coldcard-singlesig-bip86-mainnet.json");
        let parsed = parse(&blob).unwrap();
        assert_eq!(parsed.len(), 1);
        match &parsed[0].provenance {
            ImportProvenance::Coldcard(m) => assert_eq!(m.bip_derivation, ColdcardBip::Bip86),
            _ => panic!("provenance"),
        }
        assert!(parsed[0].original_descriptor.starts_with("tr("));
    }
}
