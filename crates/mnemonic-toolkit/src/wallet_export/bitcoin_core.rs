//! SPEC §5 — Bitcoin Core `importdescriptors` JSON emitter.

use super::{EmitInputs, MissingField, TimestampArg, WalletFormatEmitter};
use crate::error::ToolkitError;
use serde_json::{json, Value};

/// SPEC v0.8 §12 — `WalletFormatEmitter` impl for `--format bitcoin-core`.
/// Thin-wraps `format_bitcoin_core_importdescriptors` (a `Value` builder) with
/// `serde_json::to_string_pretty` to return the final `String`. The byte-exact
/// v0.7 fixture for `--format bitcoin-core` remains valid because
/// `to_string_pretty` is deterministic for a given `Value` input.
pub(crate) struct BitcoinCoreEmitter;

impl WalletFormatEmitter for BitcoinCoreEmitter {
    fn collect_missing(_inputs: &EmitInputs) -> Vec<MissingField> {
        // Bitcoin Core `importdescriptors` takes the canonical descriptor
        // as-is; missing fields surface as descriptor-parse errors upstream
        // rather than as §4 missing-info refusals.
        Vec::new()
    }

    fn emit(inputs: &EmitInputs) -> Result<String, ToolkitError> {
        let value = format_bitcoin_core_importdescriptors(
            &inputs.canonical_descriptor,
            inputs.range,
            inputs.core_entry,
            inputs.timestamp,
            inputs.bitcoin_core_version,
        )?;
        serde_json::to_string_pretty(&value)
            .map_err(|e| ToolkitError::Internal(format!("export-wallet json: {e}")))
    }

    fn extension(_inputs: &EmitInputs) -> &'static str {
        "json"
    }
}

/// SPEC §5: emit Bitcoin Core `importdescriptors` JSON. Multipath `<0;1>`
/// splits into 2 entries (receive `internal: false`, change `internal: true`).
pub(crate) fn format_bitcoin_core_importdescriptors(
    canonical_descriptor: &str,
    range: (u32, u32),
    source: super::CoreEntry,
    timestamp: TimestampArg,
    _bitcoin_core_version: u8,
) -> Result<Value, ToolkitError> {
    // Re-parse of an ALREADY-ADMITTED string, so it is lenient (PLAN
    // `PLAN_wallet_file_export.md` Phase 1, round-2 finding F-2: "every
    // downstream re-parse becomes a lenient parse of an already-admitted
    // string"). Admission lives in exactly one place per caller —
    // `export-wallet`'s two gate sites, and `restore`'s own strict parses
    // upstream of `emit_payload` — never here, where a refusal would carry no
    // affordance and could not honour `--allow`.
    let parsed = crate::parse_descriptor::parse_descriptor_lenient(canonical_descriptor)
        .map_err(|e| ToolkitError::DescriptorParse(format!("export-wallet re-parse: {e}")))?;

    // Core refuses a descriptor without `*` that is active or has a range.
    let ranged = parsed.has_wildcard();
    let entry = |desc: String, internal: bool| {
        let mut entry = json!({
            "desc": desc,
            "active": ranged && source.active,
            "internal": internal,
            "timestamp": timestamp.to_json(),
        });
        if ranged {
            entry["range"] = json!([range.0, range.1]);
        }
        entry
    };
    let entries: Vec<Value> = if parsed.is_multipath() {
        let parts = parsed
            .clone()
            .into_single_descriptors()
            .map_err(|e| ToolkitError::DescriptorParse(format!("multipath split: {e}")))?;
        if parts.len() != 2 {
            return Err(ToolkitError::DescriptorParse(format!(
                "expected 2 multipath splits (receive/change), got {}",
                parts.len()
            )));
        }
        parts
            .into_iter()
            .enumerate()
            .map(|(i, p)| entry(p.to_string(), i == 1))
            .collect()
    } else {
        vec![entry(parsed.to_string(), source.internal)]
    };

    Ok(Value::Array(entries))
}

/// Build an `importdescriptors` array of NON-ranged, single-key, watch-only
/// entries (one per descriptor). Unlike `format_bitcoin_core_importdescriptors`
/// (HD/ranged), each entry omits `range` and is `active:false`/`internal:false`
/// — a single watched address. Used by `mnemonic nostr --import readonly`.
pub(crate) fn import_array_single(descs: &[String], timestamp: TimestampArg) -> Value {
    Value::Array(
        descs
            .iter()
            .map(|desc| {
                json!({
                    "desc": desc,
                    "active": false,
                    "internal": false,
                    "timestamp": timestamp.to_json(),
                })
            })
            .collect(),
    )
}

#[cfg(test)]
mod import_single_tests {
    use super::*;

    #[test]
    fn single_key_array_is_nonranged_watchonly() {
        let descs = vec![
            "wpkh(027e7e9c42)#aaaaaaaa".to_string(),
            "tr(7e7e9c42)#bbbbbbbb".to_string(),
        ];
        let v = import_array_single(&descs, TimestampArg::Unix(0));
        let arr = v.as_array().expect("array");
        assert_eq!(arr.len(), 2);
        for (i, e) in arr.iter().enumerate() {
            assert_eq!(e["desc"], descs[i]);
            assert_eq!(e["active"], false);
            assert_eq!(e["internal"], false);
            assert_eq!(e["timestamp"], 0);
            assert!(e.get("range").is_none(), "single-key entry must omit range");
        }
    }
}
