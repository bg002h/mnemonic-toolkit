//! SPEC v0.8 §7 — Sparrow Wallet wallet-import emitter.
//!
//! Format reference (canonical model used by Sparrow's wallet-import path):
//! <https://github.com/sparrowwallet/drongo/blob/master/src/main/java/com/sparrowwallet/drongo/wallet/Wallet.java>.
//!
//! Shape: a single JSON object with these fields, in this order, mirroring
//! the upstream serializer:
//! `name`, `network`, `policyType`, `scriptType`, `defaultPolicy`, `keystores`.
//!
//! - `policyType`: `"SINGLE"` (singlesig) / `"MULTI"` (multisig).
//! - `scriptType`: `P2PKH` / `P2SH_P2WPKH` / `P2WPKH` / `P2TR` (singlesig)
//!   or `P2SH` / `P2SH_P2WSH` / `P2WSH` (multisig). A taproot script path
//!   (taproot multisig or another tap-script policy) is refused: Sparrow
//!   allows P2TR only for single-signature wallets.
//! - `defaultPolicy`: `{ name: "Default", miniscript: { script: "..." } }`.
//!   Sparrow's `Policy` class has exactly two serialized fields and threshold
//!   is implicit in the miniscript `multi(K, ...)` / `sortedmulti(K, ...)`
//!   argument count (SPEC §7 / R1-I1: do NOT emit a `numSignaturesRequired`
//!   field — it's a derived getter, not JSON-serialized).
//! - `keystores`: 1 element for SINGLE, N elements for MULTI, slot-index order.
//! - `keyDerivation`: `masterFingerprint` (lowercase 8-hex), `derivationPath`.
//! - `extendedPublicKey`: BIP-32 form (NEVER SLIP-132 — Sparrow rejects).

use super::{EmitInputs, MissingField, WalletFormatEmitter, WalletScriptType};
use crate::error::ToolkitError;
use serde::Serialize;

/// SPEC v0.8 §7 — `WalletFormatEmitter` impl for `--format sparrow`.
pub(crate) struct SparrowEmitter;

impl WalletFormatEmitter for SparrowEmitter {
    fn collect_missing(inputs: &EmitInputs) -> Vec<MissingField> {
        // SPEC §7 + §13: Sparrow refuses multisig templates without explicit
        // `--threshold`. The dispatch site auto-defaults `threshold = N` for
        // emitters that accept the K=N default (BitcoinCore / BIP-388 /
        // Coldcard / Jade), but for Sparrow the K is published in the
        // `defaultPolicy.miniscript.script` `multi(K, ...)` argument and
        // silently defaulting would emit a wallet that LOOKS like K=N was
        // intentional. Use `threshold_user_supplied` (set by the dispatch
        // site to `args.threshold.is_some()`) as the discriminator —
        // `inputs.threshold` itself is always Some by this point.
        let mut out = Vec::new();
        if let Some(t) = inputs.template {
            // A taproot multisig is refused in `emit` whatever its threshold;
            // asking for `--threshold` first would send the holder round twice.
            // An unsorted multisig is refused in `emit_payload` (H10) whatever
            // its threshold.
            if t.is_multisig()
                && !inputs.threshold_user_supplied
                && inputs.script_type != WalletScriptType::P2trMulti
                && !matches!(
                    t,
                    crate::template::CliTemplate::WshMulti
                        | crate::template::CliTemplate::ShWshMulti
                )
            {
                out.push(MissingField::Threshold);
            }
        }
        out
    }

    fn emit(inputs: &EmitInputs) -> Result<String, ToolkitError> {
        emit_sparrow_wallet_json(inputs)
    }

    fn extension(_inputs: &EmitInputs) -> &'static str {
        "json"
    }
}

#[derive(Serialize)]
struct SparrowWallet<'a> {
    name: &'a str,
    network: &'static str,
    #[serde(rename = "policyType")]
    policy_type: &'static str,
    #[serde(rename = "scriptType")]
    script_type: &'static str,
    #[serde(rename = "defaultPolicy")]
    default_policy: SparrowPolicy,
    keystores: Vec<SparrowKeystore>,
}

#[derive(Serialize)]
struct SparrowPolicy {
    name: &'static str,
    miniscript: SparrowMiniscript,
}

#[derive(Serialize)]
struct SparrowMiniscript {
    script: String,
}

#[derive(Serialize)]
struct SparrowKeystore {
    label: String,
    source: &'static str,
    #[serde(rename = "walletModel")]
    wallet_model: &'static str,
    #[serde(rename = "keyDerivation")]
    key_derivation: SparrowKeyDerivation,
    #[serde(rename = "extendedPublicKey")]
    extended_public_key: String,
}

#[derive(Serialize)]
struct SparrowKeyDerivation {
    #[serde(rename = "masterFingerprint")]
    master_fingerprint: String,
    /// Sparrow's own field name. Up to toolkit 0.113.1 this was `derivation`,
    /// which Sparrow does not read: it refused every file ("NULL not allowed
    /// for column derivationPath").
    #[serde(rename = "derivationPath")]
    derivation_path: String,
}

/// The refusal for a taproot script path. Sparrow 2.5.7 (drongo aa75a9b8) allows
/// P2TR only for `SINGLE_HD` / `SINGLE_SP` (ScriptType.java:1217-1218), checked
/// on import by `Wallet.checkWallet` (Wallet.java:2327-2328), and its descriptor
/// import refuses taproot script paths (OutputDescriptor.java:562-565). So no
/// Sparrow file can hold taproot multisig or another tap-script policy.
pub(crate) const TAPROOT_SCRIPT_PATH_REFUSAL: &str = "--format sparrow cannot hold this wallet: Sparrow imports taproot (P2TR) only as a single-signature key-path wallet, and this wallet has a taproot script path (taproot multisig or another tap-script policy). Use --format bitcoin-core or --format descriptor for a watch-only import.";

/// True when the wallet is taproot with a script path (Sparrow cannot hold it).
/// `P2trMulti` always has one; a `P2tr` has one when its descriptor carries a
/// tap tree (a general tap-script policy), probed as `green.rs` does.
fn has_taproot_script_path(inputs: &EmitInputs) -> Result<bool, ToolkitError> {
    match inputs.script_type {
        WalletScriptType::P2trMulti => Ok(true),
        WalletScriptType::P2tr => {
            let parsed =
                crate::parse_descriptor::parse_descriptor_lenient(&inputs.canonical_descriptor)
                    .map_err(|e| {
                        ToolkitError::DescriptorParse(format!("sparrow taproot probe: {e}"))
                    })?;
            Ok(matches!(parsed, miniscript::Descriptor::Tr(ref tr) if tr.tap_tree().is_some()))
        }
        _ => Ok(false),
    }
}

/// SPEC v0.8 §7 — Sparrow wallet JSON emitter.
pub(crate) fn emit_sparrow_wallet_json(inputs: &EmitInputs) -> Result<String, ToolkitError> {
    if has_taproot_script_path(inputs)? {
        return Err(ToolkitError::BadInput(TAPROOT_SCRIPT_PATH_REFUSAL.into()));
    }
    let template = inputs.template.ok_or_else(|| {
        ToolkitError::Usage(
            "--format sparrow requires --scheme; descriptor passthrough is not supported by Sparrow's file-import surface".into(),
        )
    })?;

    if inputs.resolved_slots.is_empty() {
        return Err(ToolkitError::Usage(
            "--format sparrow: at least one --slot @N.xpub=... required".into(),
        ));
    }

    let policy_type = if template.is_multisig() {
        "MULTI"
    } else {
        "SINGLE"
    };
    let script_type_str = sparrow_script_type(inputs.script_type);
    let network = sparrow_network(inputs.network);
    let script = build_miniscript_script(inputs, template)?;

    // Keystore labels: Sparrow's own default `Keystore <n>` (1-based slot
    // order). Always unique and within drongo's 16-non-space-char cap
    // (`Keystore.MAX_LABEL_LENGTH`); a wallet name can be longer than that.
    let keystores: Vec<SparrowKeystore> = inputs
        .resolved_slots
        .iter()
        .enumerate()
        .map(|(i, s)| SparrowKeystore {
            label: format!("Keystore {}", i + 1),
            source: "SW_WATCH",
            wallet_model: "SPARROW",
            key_derivation: SparrowKeyDerivation {
                master_fingerprint: s.fingerprint.to_string().to_lowercase(),
                derivation_path: normalize_derivation(s),
            },
            extended_public_key: s.xpub.to_string(),
        })
        .collect();

    let wallet = SparrowWallet {
        name: inputs.wallet_name,
        network,
        policy_type,
        script_type: script_type_str,
        default_policy: SparrowPolicy {
            name: "Default",
            miniscript: SparrowMiniscript { script },
        },
        keystores,
    };

    serde_json::to_string_pretty(&wallet)
        .map_err(|e| ToolkitError::Internal(format!("--format sparrow: serialize: {e}")))
}

/// SPEC §7: scriptType discriminant mirrored from Sparrow's `ScriptType` enum
/// (`drongo/.../wallet/ScriptType.java`).
fn sparrow_script_type(t: WalletScriptType) -> &'static str {
    match t {
        WalletScriptType::P2pkh => "P2PKH",
        WalletScriptType::P2shP2wpkh => "P2SH_P2WPKH",
        WalletScriptType::P2wpkh => "P2WPKH",
        WalletScriptType::P2tr => "P2TR",
        WalletScriptType::P2shMulti => "P2SH",
        WalletScriptType::P2shP2wshMulti => "P2SH_P2WSH",
        WalletScriptType::P2wshMulti => "P2WSH",
        // Never emitted: `emit_sparrow_wallet_json` refuses a taproot script
        // path before this runs (Sparrow allows P2TR for single-sig only).
        WalletScriptType::P2trMulti => "P2TR",
    }
}

/// SPEC §7: network strings Sparrow accepts.
fn sparrow_network(network: crate::network::CliNetwork) -> &'static str {
    use crate::network::CliNetwork::*;
    match network {
        Mainnet => "mainnet",
        Testnet => "testnet",
        Signet => "signet",
        Regtest => "regtest",
    }
}

/// SPEC §7: `defaultPolicy.miniscript.script`: the placeholder expression with
/// `@N/**` cosigner refs. Taproot multisig is refused before this runs.
fn build_miniscript_script(
    inputs: &EmitInputs,
    template: crate::template::CliTemplate,
) -> Result<String, ToolkitError> {
    use crate::template::CliTemplate;
    let n = inputs.resolved_slots.len();
    match template {
        CliTemplate::Bip44 => Ok("pkh(@0/**)".to_string()),
        CliTemplate::Bip49 => Ok("sh(wpkh(@0/**))".to_string()),
        CliTemplate::Bip84 => Ok("wpkh(@0/**)".to_string()),
        CliTemplate::Bip86 => Ok("tr(@0/**)".to_string()),
        CliTemplate::WshMulti => Ok(format!("wsh({})", multi_arg("multi", inputs, n)?)),
        CliTemplate::WshSortedMulti => Ok(format!("wsh({})", multi_arg("sortedmulti", inputs, n)?)),
        CliTemplate::ShWshMulti => Ok(format!("sh(wsh({}))", multi_arg("multi", inputs, n)?)),
        CliTemplate::ShWshSortedMulti => {
            Ok(format!("sh(wsh({}))", multi_arg("sortedmulti", inputs, n)?))
        }
        // Never reached: `emit_sparrow_wallet_json` refuses a taproot script
        // path first. Kept as the same refusal, not a panic.
        CliTemplate::TrMultiA | CliTemplate::TrSortedMultiA => {
            Err(ToolkitError::BadInput(TAPROOT_SCRIPT_PATH_REFUSAL.into()))
        }
    }
}

fn multi_arg(kind: &str, inputs: &EmitInputs, n: usize) -> Result<String, ToolkitError> {
    let k = inputs
        .threshold
        .ok_or_else(|| ToolkitError::ExportWalletMissingFields {
            format: "sparrow",
            missing: vec![MissingField::Threshold],
        })?;
    let placeholders: Vec<String> = (0..n).map(|i| format!("@{i}/**")).collect();
    Ok(format!("{kind}({k},{})", placeholders.join(",")))
}

/// Derivation field: the slot's own origin path in `m/...` form (`m` for the
/// master node). Never the template default: a default would claim the key
/// sits where it may not, and a signer asked for that path derives another key
/// (bug hunt 2026-11-25 review r1 I3).
fn normalize_derivation(slot: &crate::synthesize::ResolvedSlot) -> String {
    slot.origin_path_m()
}
