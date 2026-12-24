//! What an extended key says of itself, held against what the wallet says of it.
//!
//! An xpub's header carries the depth and the last step of its path, and a
//! SLIP-0132 prefix (`ypub`, `Zpub`, …) names a script type. Where the path,
//! origin or script given beside the key says otherwise, one of the two is
//! wrong, and a card or wallet file made from them is wrong without a sign of
//! it. `bundle` refuses such a pair. A wrong prefix is refused by
//! `export-wallet` and `verify-bundle` too; for a wrong path `verify-bundle`
//! fails the cards, and `export-wallet` (`origin_warnings`) and `import-wallet`
//! warn.

use crate::error::ToolkitError;
use crate::slip0132::{neutral_for, path_implied_xpub_prefix, XpubPrefix};
use crate::synthesize::ResolvedSlot;
use crate::template::CliTemplate;
use bitcoin::bip32::{ChildNumber, DerivationPath, Fingerprint, Xpub};

/// Whether an xpub's header (depth, child number) agrees with `path`.
pub(crate) fn header_fits_path(xpub: &Xpub, path: &DerivationPath) -> bool {
    let steps = path.as_ref();
    usize::from(xpub.depth) == steps.len() && steps.last().is_none_or(|c| *c == xpub.child_number)
}

/// Whether a header is that of a master key. `mr` writes a key that no seed or
/// plate gave the same way (its card holds no header), so beside a path such a
/// header does not show that the path is wrong.
pub(crate) fn header_states_nothing(depth: u8, child: ChildNumber, parent: Fingerprint) -> bool {
    depth == 0 && child == ChildNumber::Normal { index: 0 } && parent == Fingerprint::default()
}

/// Why the header of `xpub` rules `path` out. `given` says where the path was
/// stated. `None` when they agree. An empty path states nothing here and has
/// its own rules.
pub(crate) fn header_conflict(
    who: &str,
    xpub: &Xpub,
    path: &DerivationPath,
    given: &str,
) -> Option<String> {
    if path.is_empty() || header_fits_path(xpub, path) {
        return None;
    }
    let (depth, child) = (xpub.depth, xpub.child_number);
    let lies = if depth == 0 {
        "it is a master key, whose path is m".to_string()
    } else {
        format!("its path has {depth} step(s) and ends in {child}")
    };
    Some(format!(
        "{who}: the path m/{path} {given} is not the path of this key. The key's own header says \
         depth {depth}, child number {child}: {lies}."
    ))
}

/// What to do about a [`header_conflict`].
const PATH_REMEDY: &str = "If the path is wrong, look it up where the key was exported and give \
                           that one; if the key is wrong, export the key at the path you gave.";

/// Refuse, before a card is made, a stated path that a key's own header
/// contradicts. `given(i)` says where key `@i`'s path was stated. A seed's key
/// is derived at its path, so it cannot disagree.
pub(crate) fn check_stated_key_paths(
    slots: &[ResolvedSlot],
    given: impl Fn(usize) -> &'static str,
) -> Result<(), ToolkitError> {
    for (i, s) in slots
        .iter()
        .enumerate()
        .filter(|(_, s)| s.entropy.is_none())
    {
        if let Some(c) = header_conflict(&format!("key @{i}"), &s.xpub, &s.path, given(i)) {
            return Err(ToolkitError::SlotInputViolation {
                kind: "conflict",
                message: format!("{c} Nothing was made. {PATH_REMEDY}"),
            });
        }
    }
    Ok(())
}

/// The script that holds the keys: the text a descriptor of it starts with.
pub(crate) fn template_script(template: CliTemplate) -> &'static str {
    match template {
        CliTemplate::Bip44 => "pkh",
        CliTemplate::Bip49 => "sh(wpkh)",
        CliTemplate::Bip84 => "wpkh",
        CliTemplate::Bip86 | CliTemplate::TrMultiA | CliTemplate::TrSortedMultiA => "tr",
        CliTemplate::WshMulti | CliTemplate::WshSortedMulti => "wsh",
        CliTemplate::ShWshMulti | CliTemplate::ShWshSortedMulti => "sh(wsh)",
    }
}

/// [`template_script`] for a descriptor's text.
pub(crate) fn descriptor_script(descriptor: &str) -> &'static str {
    [
        ("sh(wpkh(", "sh(wpkh)"),
        ("sh(wsh(", "sh(wsh)"),
        ("sh(", "sh"),
        ("wpkh(", "wpkh"),
        ("wsh(", "wsh"),
        ("pkh(", "pkh"),
        ("tr(", "tr"),
    ]
    .into_iter()
    .find(|(start, _)| descriptor.trim_start().starts_with(start))
    .map_or("another script", |(_, name)| name)
}

/// Refuse a key whose SLIP-0132 prefix names another script than `script`, or
/// another purpose than `path`. A plain `xpub` or `tpub` (`variant` `None`)
/// names none.
pub(crate) fn check_prefix(
    idx: u8,
    variant: Option<&'static str>,
    script: &str,
    path: &DerivationPath,
) -> Result<(), ToolkitError> {
    let Some(variant) = variant else {
        return Ok(());
    };
    let (prefix, says, purpose) = match variant {
        "ypub" | "upub" => (XpubPrefix::Ypub, "sh(wpkh)", "single-signature, BIP-49"),
        "zpub" | "vpub" => (XpubPrefix::Zpub, "wpkh", "single-signature, BIP-84"),
        "Ypub" | "Upub" => (XpubPrefix::YpubMultisig, "sh(wsh)", "multisig, BIP-48 1'"),
        _ => (XpubPrefix::ZpubMultisig, "wsh", "multisig, BIP-48 2'"),
    };
    let other = if script != says {
        format!("this wallet's script is {script}")
    } else {
        let implied = path_implied_xpub_prefix(path);
        if implied == XpubPrefix::Xpub || implied == prefix {
            return Ok(());
        }
        format!("the path m/{path} is that of another script")
    };
    let network = if neutral_for(variant) == "tpub" {
        " --network signet"
    } else {
        ""
    };
    Err(ToolkitError::SlotInputViolation {
        kind: "conflict",
        message: format!(
            "key @{idx} is a {variant}: its prefix says that it belongs to a {says} wallet \
             ({purpose}), and {other}. Nothing was made. Give the --scheme, descriptor or path \
             that fits the key, or export the key that this wallet uses. If you know that this \
             key is the right one, give it with the plain prefix, which this prints: mnemonic \
             convert --from xpub=<KEY> --to xpub{network}"
        ),
    })
}

/// One warning line for each key of another program's file whose own header
/// contradicts the path the file states for it.
pub(crate) fn path_warnings(slots: &[ResolvedSlot]) -> Vec<String> {
    let conflict = |(i, s): (usize, &ResolvedSlot)| {
        header_conflict(&format!("key @{i}"), &s.xpub, &s.path, "in this file")
    };
    let line = |c| format!("warning: import-wallet: {c} One of the two is wrong. {PATH_REMEDY}");
    slots
        .iter()
        .enumerate()
        .filter_map(conflict)
        .map(line)
        .collect()
}
