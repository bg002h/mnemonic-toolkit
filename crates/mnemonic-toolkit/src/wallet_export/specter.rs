//! SPEC v0.8 §8 — Specter Desktop wallet-import emitter.
//!
//! Format reference: what Specter Desktop itself reads
//! (`src/cryptoadvance/specter/util/wallet_importer.py`) and writes
//! (`wallet.py`, `account_map`); `wallet_importer.py` is the same file in
//! v2.5.0 and on master (2026-12-24).
//!
//! Shape: a single JSON object with four fields in this order:
//! `label`, `blockheight`, `descriptor`, `devices`.
//!
//! - `label`: the user-supplied `--wallet-name` (REQUIRED — SPEC §13 R1-L1
//!   hardening: Specter's UX requires a wallet label, and emitting an empty
//!   string produces a wallet that displays as blank in the Specter UI;
//!   `SpecterEmitter::collect_missing` returns `MissingField::WalletName`
//!   when `--wallet-name` was not user-supplied).
//! - `blockheight`: `0` by default; the `--blockheight <N>` flag is
//!   deferred to FOLLOWUPS.
//! - `descriptor`: the RECEIVE descriptor, every key at `/0/*`, with its own
//!   BIP-380 checksum. Specter refuses any other form ("Descriptor key has
//!   wrong derivation, only /0/* derivation is supported.") and adds the
//!   change chain `/1/*` itself (`Wallet.merge_descriptors`).
//! - `devices`: one `{"type", "label"}` object per key, in the descriptor's
//!   order; Specter reads `cosigners_types[i]["label"]` and `["type"]`. The
//!   toolkit does not know the vendors, so `type` is Specter's `other`; the
//!   labels only tell the keys apart, and Specter lets the user change them.

use super::bsms::extract_key_suffix;
use super::{EmitInputs, MissingField, WalletFormatEmitter};
use crate::error::ToolkitError;
use serde::Serialize;

/// SPEC v0.8 §8 — `WalletFormatEmitter` impl for `--format specter`.
pub(crate) struct SpecterEmitter;

impl WalletFormatEmitter for SpecterEmitter {
    fn collect_missing(inputs: &EmitInputs) -> Vec<MissingField> {
        // SPEC §13 R1-L1: Specter requires explicit `--wallet-name`.
        let mut out = Vec::new();
        if !inputs.wallet_name_is_non_default {
            out.push(MissingField::WalletName);
        }
        out
    }

    fn emit(inputs: &EmitInputs) -> Result<String, ToolkitError> {
        emit_specter_wallet_json(inputs)
    }

    fn extension(_inputs: &EmitInputs) -> &'static str {
        "json"
    }
}

#[derive(Serialize)]
struct SpecterDevice {
    r#type: &'static str,
    label: String,
}

#[derive(Serialize)]
struct SpecterWallet<'a> {
    label: &'a str,
    blockheight: u32,
    descriptor: String,
    devices: Vec<SpecterDevice>,
}

/// SPEC v0.8 §8 — Specter Desktop wallet JSON emitter.
pub(crate) fn emit_specter_wallet_json(inputs: &EmitInputs) -> Result<String, ToolkitError> {
    let (descriptor, keys) = receive_descriptor(&inputs.canonical_descriptor)?;
    let wallet = SpecterWallet {
        label: inputs.wallet_name,
        blockheight: 0,
        descriptor,
        devices: (1..=keys)
            .map(|i| SpecterDevice {
                r#type: "other",
                label: format!("{} key {i}", inputs.wallet_name),
            })
            .collect(),
    };

    serde_json::to_string_pretty(&wallet)
        .map_err(|e| ToolkitError::Internal(format!("--format specter: serialize: {e}")))
}

/// The wallet's receive descriptor and the number of its keys. Refuses a wallet
/// that Specter would not read, or would read with other change addresses.
fn receive_descriptor(canonical: &str) -> Result<(String, usize), ToolkitError> {
    let parsed = crate::parse_descriptor::parse_descriptor_lenient(canonical).map_err(|_| {
        ToolkitError::DescriptorParse(
            "--descriptor parse: invalid descriptor (input withheld)".into(),
        )
    })?;
    let keys: Vec<Option<String>> = parsed
        .iter_pk()
        .map(|k| extract_key_suffix(&k.to_string()))
        .collect();
    let all_at = |path: &str| keys.iter().all(|k| k.as_deref() == Some(path));
    let receive = if all_at("/0/*") {
        parsed
    } else if all_at("/<0;1>/*") {
        parsed
            .into_single_descriptors()
            .ok()
            .and_then(|both| both.into_iter().next())
            .ok_or_else(|| {
                ToolkitError::Internal("--format specter: no receive descriptor".into())
            })?
    } else {
        return Err(ToolkitError::BadInput(
            "--format specter: Specter reads only wallets whose every key receives at /0/* and \
             takes change at /1/* (written /<0;1>/*), and this wallet has a key at another path \
             or a key without one. Use --format descriptor or --format bitcoin-core for it."
                .into(),
        ));
    };
    Ok((receive.to_string(), keys.len()))
}
