//! SPEC v0.8 §10 — Blockstream Green wallet-import emitter.
//!
//! Green has no native descriptor-import file shape; the Help Center
//! documents pasting the descriptor or xpub into Green's "Import from file"
//! dialog. Reference (Zendesk-hosted, may return 403 to programmatic
//! fetchers): <https://help.blockstream.com/hc/en-us/articles/19340800530713-Set-up-watch-only-wallet>.
//!
//! Toolkit emits a thin 3-line text file:
//!
//! ```text
//! # Blockstream Green — Watch-only import (singlesig)
//! # Help: https://help.blockstream.com/hc/en-us/articles/19340800530713-Set-up-watch-only-wallet
//! <canonical-descriptor>
//! ```
//!
//! Multisig: REFUSE with pointer at Green's server-mediated multisig
//! surface (FOLLOWUPS `green-native-multisig-pending-server-support`).

use super::{EmitInputs, MissingField, WalletFormatEmitter, WalletScriptType};
use crate::error::ToolkitError;
use crate::template::CliTemplate;

/// SPEC v0.8 §10 — `WalletFormatEmitter` impl for `--format green`.
pub(crate) struct GreenEmitter;

impl WalletFormatEmitter for GreenEmitter {
    fn collect_missing(_inputs: &EmitInputs) -> Vec<MissingField> {
        Vec::new()
    }

    fn emit(inputs: &EmitInputs) -> Result<String, ToolkitError> {
        // v0.28.7 — Slug 2: refuse multisig in BOTH template-mode and
        // descriptor-mode (--from-import-json). Previously the refusal was
        // gated on `inputs.template.is_some()`, which silently passed multisig
        // descriptor-mode invocations. See FOLLOWUP
        // `green-emitter-multisig-refusal-template-only` (resolved v0.28.7).
        if inputs.script_type.is_multisig() {
            let remedy = if inputs.script_type == WalletScriptType::P2trMulti {
                "Use --format bitcoin-core or --format descriptor for taproot multisig watch-only (Sparrow cannot import taproot multisig)."
            } else if matches!(
                inputs.template,
                Some(CliTemplate::WshMulti | CliTemplate::ShWshMulti)
            ) || (inputs.canonical_descriptor.contains("multi(")
                && !inputs.canonical_descriptor.contains("sortedmulti("))
            {
                // Unsorted multisig: Sparrow sorts the keys, so it is no
                // remedy (FIX_tk_sparrow_unsorted_multi U2).
                "Use --format bitcoin-core or --format descriptor for unsorted multisig watch-only (Sparrow sorts multisig keys)."
            } else if matches!(
                inputs.template,
                Some(CliTemplate::WshSortedMulti | CliTemplate::ShWshSortedMulti)
            ) {
                "Use --format bitcoin-core (descriptor) or --format sparrow for multisig watch-only."
            } else {
                // `--descriptor` / `--from-import-json` sorted multisig, legacy
                // `sh(sortedmulti(...))`, general wsh policy: `--format sparrow`
                // refuses all of these (FIX_tk_sparrow_unsorted_multi U3).
                "Use --format bitcoin-core or --format descriptor for multisig watch-only."
            };
            return Err(ToolkitError::BadInput(format!(
                "--format green does not support multisig — Blockstream Green's multisig setup is server-mediated (Green Multisig Shield) and not a file-import surface (tracked by FOLLOWUPS green-native-multisig-pending-server-support). {remedy}"
            )));
        }
        // v0.70.1 (Wave 1) — a general taproot POLICY (tap-script tree) is
        // classified P2tr but is not a Green-importable singlesig wallet.
        // Distinguish keypath-only (BIP86, allow) from a tap-script-tree policy
        // (refuse) STRUCTURALLY — a single-leaf tree renders without `,{`, so a
        // substring probe is unsound. Mirrors the restore-side refusal
        // (restore.rs ~:2767). FOLLOWUP
        // `export-wallet-green-tr-policy-singlesig-emission`. P2trMulti is
        // already caught by `is_multisig()` above; only P2tr can reach here.
        if inputs.script_type == WalletScriptType::P2tr {
            use miniscript::Descriptor;
            // Lenient: a re-parse of an already-admitted string (PLAN
            // `PLAN_wallet_file_export.md` Phase 1, F-2). This is a taproot
            // SHAPE probe, not an admission point — the refusal below is
            // green's own singlesig-only rule, and it must fire on its own
            // terms rather than be pre-empted by a parse error.
            let parsed =
                crate::parse_descriptor::parse_descriptor_lenient(&inputs.canonical_descriptor)
                    .map_err(|e| {
                        ToolkitError::DescriptorParse(format!("green taproot probe: {e}"))
                    })?;
            if let Descriptor::Tr(tr) = parsed {
                if tr.tap_tree().is_some() {
                    return Err(ToolkitError::BadInput(
                        "--format green cannot emit a taproot policy descriptor — Green's file-import surface is singlesig-only, and this descriptor carries a tap-script-tree policy. Use --format bitcoin-core or --format descriptor for a watch-only import.".into(),
                    ));
                }
            }
        }
        Ok(format!(
            "# Blockstream Green — Watch-only import (singlesig)\n# Help: https://help.blockstream.com/hc/en-us/articles/19340800530713-Set-up-watch-only-wallet\n{}",
            inputs.canonical_descriptor,
        ))
    }

    fn extension(_inputs: &EmitInputs) -> &'static str {
        "txt"
    }
}
