//! `--format coldcard-edge`: taproot multisig for Coldcard's experimental
//! Edge firmware (PLAN `design/PLAN_export_wallet_coldcard_edge.md`).
//!
//! Edge imports `tr(<internal>, {sorted}multi_a(...))` as a BIP-380
//! descriptor. Every check runs here, after the shared admission gate, on the
//! parsed canonical descriptor (the emitted text), never on `ResolvedSlot`.
//! Facts cited as E1-E13 are from Coldcard/firmware `new_edge` @ `825ab7d`
//! (plan §2).

use super::{descriptor_is_general_policy, EmitInputs, MissingField, WalletFormatEmitter};
use crate::error::ToolkitError;
use bitcoin::bip32::{ChildNumber, DerivationPath, Fingerprint, Xpub};
use miniscript::descriptor::{DescriptorPublicKey, Wildcard};
use miniscript::{Descriptor as MsDescriptor, Terminal};
use serde::Serialize;

/// Edge's documented key cap, internal key included (E7: the code allows 34).
const MAX_KEYS: usize = 32;
/// Edge's wallet-name length cap (E11).
const MAX_NAME_LEN: usize = 30;

pub(crate) struct ColdcardEdgeEmitter;

impl WalletFormatEmitter for ColdcardEdgeEmitter {
    fn collect_missing(_inputs: &EmitInputs) -> Vec<MissingField> {
        Vec::new()
    }

    fn emit(inputs: &EmitInputs) -> Result<String, ToolkitError> {
        check(inputs)?;
        if inputs.wallet_name_user_supplied {
            // E4: `{"name","desc"}`; `name` overrides the file name.
            #[derive(Serialize)]
            struct Named<'a> {
                name: &'a str,
                desc: &'a str,
            }
            serde_json::to_string(&Named {
                name: inputs.wallet_name,
                desc: &inputs.canonical_descriptor,
            })
            .map_err(|e| ToolkitError::BadInput(format!("--format coldcard-edge: serialize: {e}")))
        } else {
            // The same bytes `--format descriptor` emits.
            Ok(inputs.canonical_descriptor.to_string())
        }
    }

    fn extension(inputs: &EmitInputs) -> &'static str {
        if inputs.wallet_name_user_supplied {
            "json"
        } else {
            "txt"
        }
    }
}

fn refuse(msg: impl std::fmt::Display) -> ToolkitError {
    ToolkitError::BadInput(format!("--format coldcard-edge: {msg}"))
}

fn parse(inputs: &EmitInputs) -> Result<MsDescriptor<DescriptorPublicKey>, ToolkitError> {
    crate::parse_descriptor::parse_descriptor_lenient(&inputs.canonical_descriptor)
        .map_err(|e| ToolkitError::DescriptorParse(format!("--format coldcard-edge: {e}")))
}

/// `[fp/path]` of a key, or the key itself when it has no origin.
fn origin_label(key: &DescriptorPublicKey) -> String {
    match origin_of(key) {
        Some((fp, path)) if path.is_empty() => format!("[{fp}]"),
        Some((fp, path)) => format!("[{fp}/{}]", path_str(path)),
        None => key.to_string(),
    }
}

fn path_str(path: &DerivationPath) -> String {
    path.into_iter()
        .map(|c| match c {
            ChildNumber::Hardened { index } => format!("{index}'"),
            ChildNumber::Normal { index } => format!("{index}"),
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn origin_of(key: &DescriptorPublicKey) -> Option<&(Fingerprint, DerivationPath)> {
    match key {
        DescriptorPublicKey::Single(s) => s.origin.as_ref(),
        DescriptorPublicKey::XPub(x) => x.origin.as_ref(),
        DescriptorPublicKey::MultiXPub(x) => x.origin.as_ref(),
    }
}

fn xpub_of(key: &DescriptorPublicKey) -> Option<&Xpub> {
    match key {
        DescriptorPublicKey::Single(_) => None,
        DescriptorPublicKey::XPub(x) => Some(&x.xkey),
        DescriptorPublicKey::MultiXPub(x) => Some(&x.xkey),
    }
}

/// One key of the wallet with the name a refusal uses for it.
struct EdgeKey<'a> {
    key: &'a DescriptorPublicKey,
    /// `[fp/path]`, plus `(@N)` on the template path, where `@N` follows
    /// positionally from the template construction (R2 M-3).
    label: String,
    internal: bool,
}

/// The `@N` of each key on the template path: the internal key is
/// `--taproot-internal-key @N`; the leaf holds the other slots in order.
fn slot_indices(inputs: &EmitInputs, leaf_len: usize) -> Option<(usize, Vec<usize>)> {
    inputs.template?;
    match inputs.taproot_internal_key {
        Some(super::TaprootInternalKey::Cosigner(idx)) => {
            let idx = idx as usize;
            let leaf = (0..=leaf_len).filter(|i| *i != idx).collect();
            Some((idx, leaf))
        }
        _ => None,
    }
}

/// The shape refusal for anything that is not one `{sorted}multi_a` leaf
/// under a taproot internal key (§3.1), with a pointer to the right format.
fn shape_refusal(inputs: &EmitInputs, d: &MsDescriptor<DescriptorPublicKey>) -> ToolkitError {
    use super::WalletScriptType::*;
    let pointer = match (d, inputs.script_type) {
        (MsDescriptor::Tr(_), _) => "--format descriptor",
        (_, P2wshMulti | P2shP2wshMulti) if !descriptor_is_general_policy(d) => {
            "--format coldcard-multisig (sortedmulti) or --format descriptor"
        }
        (_, P2pkh | P2shP2wpkh | P2wpkh) => "--format coldcard",
        _ => "--format descriptor",
    };
    refuse(format!(
        "exports only taproot multisig, tr(<internal key>,multi_a(...)) or \
         tr(<internal key>,sortedmulti_a(...)) with a single leaf, which is what Coldcard \
         Edge firmware imports; use {pointer} for this wallet"
    ))
}

/// §3.1 shape admission, then §3.2 checks 1-7. Every verdict reads the parsed
/// canonical descriptor (plus `--wallet-name` for check 7).
fn check(inputs: &EmitInputs) -> Result<(), ToolkitError> {
    let d = parse(inputs)?;

    // §3.1 (and R2 M-4): structural, not substring.
    let tr = match &d {
        MsDescriptor::Tr(tr) => tr,
        _ => return Err(shape_refusal(inputs, &d)),
    };
    let leaves: Vec<_> = tr.leaves().collect();
    if leaves.len() != 1 {
        return Err(shape_refusal(inputs, &d));
    }
    let thresh = match &leaves[0].miniscript().node {
        Terminal::MultiA(t) | Terminal::SortedMultiA(t) => t,
        _ => return Err(shape_refusal(inputs, &d)),
    };

    // Check 5 (E7): the documented 32, counting the internal key.
    let total = thresh.n() + 1;
    if total > MAX_KEYS {
        return Err(refuse(format!(
            "the wallet has {total} keys (internal key included); Coldcard Edge documents at \
             most {MAX_KEYS} keys in a taproot multisig"
        )));
    }

    let slots = slot_indices(inputs, thresh.n());
    let with_slot = |label: String, slot: Option<usize>| match slot {
        Some(n) => format!("{label} (@{n})"),
        None => label,
    };
    let mut keys: Vec<EdgeKey> = Vec::with_capacity(total);
    keys.push(EdgeKey {
        key: tr.internal_key(),
        label: with_slot(origin_label(tr.internal_key()), slots.as_ref().map(|s| s.0)),
        internal: true,
    });
    for (j, k) in thresh.iter().enumerate() {
        keys.push(EdgeKey {
            key: k,
            label: with_slot(
                origin_label(k),
                slots.as_ref().and_then(|s| s.1.get(j).copied()),
            ),
            internal: false,
        });
    }

    // Check 1 (E3; the origin requirement is toolkit policy).
    check_internal_key(&keys[0])?;

    // E6: Edge refuses every key whose chain differs from the device's
    // ("wrong chain"), so a mixed file, or one contradicting --network, is
    // refused on every device mode. The template path already refuses this
    // upstream; this covers --descriptor.
    let asserted = inputs.network.network_kind();
    for k in &keys {
        if let Some(x) = xpub_of(k.key) {
            if x.network != asserted {
                return Err(refuse(format!(
                    "key {} is a {} key but --network {} was asserted; Coldcard Edge \
                     refuses a key from another chain (\"wrong chain\"), so every key must \
                     match --network",
                    k.label,
                    network_name(x.network),
                    network_name(asserted)
                )));
            }
        }
    }

    for k in &keys {
        check_key(k)?;
    }

    // Check 4 (E9, plus toolkit policy for the internal key repeated in the
    // leaf): distinct by public key over every key.
    for i in 0..keys.len() {
        for j in (i + 1)..keys.len() {
            let (a, b) = (&keys[i], &keys[j]);
            let (xa, xb) = (xpub_of(a.key), xpub_of(b.key));
            if let (Some(xa), Some(xb)) = (xa, xb) {
                if xa.public_key == xb.public_key {
                    let pair = if a.internal {
                        format!("the internal key {} and the leaf key {}", a.label, b.label)
                    } else {
                        format!("the leaf keys {} and {}", a.label, b.label)
                    };
                    return Err(refuse(format!(
                        "{pair} use the same public key; Coldcard Edge refuses a wallet with a \
                         repeated key or one key under two origins, and the toolkit refuses the \
                         internal key repeated in the leaf"
                    )));
                }
            }
        }
    }

    // Check 7 (E11), only when JSON is emitted.
    if inputs.wallet_name_user_supplied {
        let n = inputs.wallet_name;
        let len = n.chars().count();
        if !(1..=MAX_NAME_LEN).contains(&len) || !n.chars().all(|c| (' '..='~').contains(&c)) {
            return Err(refuse(format!(
                "--wallet-name must be 1-{MAX_NAME_LEN} printable ASCII characters (Coldcard \
                 Edge's wallet-name rule); got {n:?}"
            )));
        }
    }
    Ok(())
}

fn network_name(n: bitcoin::NetworkKind) -> &'static str {
    match n {
        bitcoin::NetworkKind::Main => "mainnet",
        bitcoin::NetworkKind::Test => "testnet",
    }
}

fn check_internal_key(k: &EdgeKey) -> Result<(), ToolkitError> {
    let ranged_xpub = match k.key {
        DescriptorPublicKey::Single(_) => {
            return Err(refuse(format!(
                "the internal key {} is a static (bare) public key. Current Coldcard Edge \
                 firmware refuses a static internal key (\"only extended pubkeys allowed\", \
                 since 6.3.5X), and Edge's own NUMS form is an xpub with a random chain code, \
                 which is a different wallet from this one. Designate a cosigner as the \
                 internal key with --taproot-internal-key @N",
                k.label
            )))
        }
        DescriptorPublicKey::XPub(x) => x.wildcard != Wildcard::None,
        DescriptorPublicKey::MultiXPub(x) => x.wildcard != Wildcard::None,
    };
    if !ranged_xpub {
        return Err(refuse(format!(
            "the internal key {} must be a ranged extended public key ending in /<0;1>/*",
            k.label
        )));
    }
    if origin_of(k.key).is_none() {
        return Err(refuse(format!(
            "the internal key {} has no key origin; supply it as [fingerprint/path]xpub/<0;1>/*",
            k.label
        )));
    }
    Ok(())
}

/// Checks 2, 6 and 3 on one key.
fn check_key(k: &EdgeKey) -> Result<(), ToolkitError> {
    let xpub = xpub_of(k.key).ok_or_else(|| {
        refuse(format!(
            "key {} is not an extended public key; Coldcard Edge allows only extended \
             public keys",
            k.label
        ))
    })?;

    // Check 2 (toolkit policy): origin present, fingerprint non-zero, and a
    // path unless the xpub is a depth-0 master (R2 M-1).
    let (fp, path) = origin_of(k.key).ok_or_else(|| {
        refuse(format!(
            "key {} has no key origin; supply every key as [fingerprint/path]xpub/<0;1>/*",
            k.label
        ))
    })?;
    if *fp == Fingerprint::from([0u8; 4]) {
        return Err(refuse(format!(
            "key {} has master fingerprint 00000000 (an omitted --slot @N.fingerprint= is \
             rendered as 00000000); supply each key's real master fingerprint",
            k.label
        )));
    }
    if path.is_empty() && xpub.depth > 0 {
        return Err(refuse(format!(
            "key {}'s origin has no derivation path for a depth-{} xpub; supply its path \
             ([fingerprint/path])",
            k.label, xpub.depth
        )));
    }

    // Check 6 (E1): exactly `/<0;1>/*`. Edge would rewrite `/0/*` to
    // `/<0;1>/*`, which registers a different wallet from this file.
    let multipath_ok = match k.key {
        DescriptorPublicKey::MultiXPub(x) => {
            x.wildcard == Wildcard::Unhardened
                && *x.derivation_paths.paths()
                    == vec![
                        DerivationPath::from(vec![ChildNumber::Normal { index: 0 }]),
                        DerivationPath::from(vec![ChildNumber::Normal { index: 1 }]),
                    ]
        }
        _ => false,
    };
    if !multipath_ok {
        return Err(refuse(format!(
            "key {} must end in /<0;1>/* (receive and change) directly after the xpub; \
             Coldcard Edge rewrites /0/* to /<0;1>/* and refuses other suffixes",
            k.label
        )));
    }

    // Check 3 (E8; the child-number clause is toolkit policy).
    let steps = path.len();
    let depth = xpub.depth as usize;
    if steps != depth {
        return Err(refuse(format!(
            "key {} has an origin path of {steps} steps but its xpub is at depth {depth}; \
             Coldcard Edge refuses an origin whose length differs from the xpub depth. Supply \
             the key's real path (--slot @N.path=m/...)",
            k.label
        )));
    }
    if depth == 0 {
        let own = xpub.fingerprint();
        if own != *fp {
            return Err(refuse(format!(
                "key {} is a depth-0 master xpub whose own fingerprint {own} differs from the \
                 origin's master fingerprint {fp}; Coldcard Edge refuses it (\"master xfp \
                 mismatch\")",
                k.label
            )));
        }
    } else {
        if depth == 1 && xpub.parent_fingerprint != *fp {
            return Err(refuse(format!(
                "key {} is a depth-1 xpub whose parent fingerprint {} differs from the origin's \
                 master fingerprint {fp}; Coldcard Edge refuses it",
                k.label, xpub.parent_fingerprint
            )));
        }
        let last = path.into_iter().last().copied();
        if last != Some(xpub.child_number) {
            return Err(refuse(format!(
                "key {}'s origin path ends in {} but the xpub's child number is {}; the path \
                 does not lead to this xpub",
                k.label,
                last.map(|c| path_str(&DerivationPath::from(vec![c])))
                    .unwrap_or_default(),
                path_str(&DerivationPath::from(vec![xpub.child_number]))
            )));
        }
    }
    Ok(())
}

/// The §3.4 stderr warning, printed once after a successful emit.
pub(crate) fn coldcard_edge_warnings(inputs: &EmitInputs) -> Vec<String> {
    let internal = match (inputs.template, inputs.taproot_internal_key) {
        (Some(_), Some(super::TaprootInternalKey::Cosigner(n))) => {
            format!("cosigner @{n} is the internal key")
        }
        _ => {
            let label = parse(inputs)
                .ok()
                .and_then(|d| match d {
                    MsDescriptor::Tr(tr) => Some(origin_label(tr.internal_key())),
                    _ => None,
                })
                .unwrap_or_default();
            format!("the internal key {label}")
        }
    };
    vec![
        "warning: --format coldcard-edge is for Coldcard's experimental Edge firmware \
         (Coinkite: \"DO NOT use for large Bitcoin amounts\"); mainline Coldcard firmware \
         cannot import taproot multisig."
            .to_string(),
        "warning: import it with Settings > Miniscript > Import from file; the Coldcard's own \
         key must be one of the cosigners, and a testnet export needs the device in Testnet \
         mode."
            .to_string(),
        format!(
            "warning: {internal}: it can spend alone by key path, and Coldcard prefers the key \
             path."
        ),
        "warning: before funding, check the first receive address on the Coldcard against \
         `mnemonic export-wallet --format bitcoin-core-addresses --count 1` with these same \
         inputs."
            .to_string(),
    ]
}

/// §3.3: Edge's picker lists `.txt` / `.json` files (E11), for either form;
/// a plain file also takes its wallet name from the file name up to its
/// first dot (with `--wallet-name` the JSON `name` overrides it, so `named`
/// skips that half). `None` when the file fits.
pub(crate) fn output_name_warning(output: &str, named: bool) -> Option<String> {
    let file = std::path::Path::new(output).file_name()?.to_str()?;
    let lower = file.to_ascii_lowercase();
    let mut problems = Vec::new();
    if !(lower.ends_with(".txt") || lower.ends_with(".json")) {
        problems.push("Coldcard Edge's file picker lists only .txt and .json files".to_string());
    }
    let stem = file.split('.').next().unwrap_or("");
    let stem_ok = (1..=MAX_NAME_LEN).contains(&stem.chars().count())
        && stem.chars().all(|c| (' '..='~').contains(&c));
    if !named && !stem_ok {
        problems.push(format!(
            "Coldcard Edge names a plain descriptor file's wallet after the file name up to \
             its first dot ({stem:?}), which must be 1-{MAX_NAME_LEN} printable ASCII \
             characters (or pass --wallet-name to name the wallet inside the file)"
        ));
    }
    if problems.is_empty() {
        return None;
    }
    Some(format!(
        "warning: --output {file:?}: {}.",
        problems.join("; ")
    ))
}

#[cfg(test)]
mod tests {
    use super::ColdcardEdgeEmitter;
    use crate::wallet_export::{
        CheckedDescriptor, EmitInputs, TimestampArg, WalletFormatEmitter, WalletScriptType,
    };

    fn inputs(named: bool) -> EmitInputs<'static> {
        EmitInputs {
            canonical_descriptor: CheckedDescriptor::new("tr(x,multi_a(1,y))#abcdefgh").unwrap(),
            resolved_slots: &[],
            template: None,
            script_type: WalletScriptType::P2trMulti,
            network: crate::network::CliNetwork::Mainnet,
            account: 0,
            threshold: None,
            threshold_user_supplied: false,
            master_xpub_at_0: None,
            wallet_name: "w",
            wallet_name_is_non_default: named,
            wallet_name_user_supplied: named,
            taproot_internal_key: None,
            range: (0, 0),
            timestamp: TimestampArg::Now,
            bitcoin_core_version: 25,
            bsms_form: Default::default(),
            address_count: crate::wallet_export::DEFAULT_ADDRESS_COUNT,
        }
    }

    /// Review M-1: the named form is JSON, the plain form text.
    #[test]
    fn extension_follows_the_emitted_form() {
        assert_eq!(ColdcardEdgeEmitter::extension(&inputs(false)), "txt");
        assert_eq!(ColdcardEdgeEmitter::extension(&inputs(true)), "json");
    }
}
