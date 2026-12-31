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

/// One key is one key, whether or not an xpub knows its parent fingerprint: the
/// chain code and the public key are compared, the header is not.
pub(crate) fn same_key(a: &Xpub, b: &Xpub) -> bool {
    (a.chain_code, a.public_key) == (b.chain_code, b.public_key)
}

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

/// A path under a known purpose with a mark lost: among the steps that are
/// hardened by rule (the purpose, the coin type, the account, for 48 the script
/// type, and for 352 the step after the account; for 45 the purpose alone; for
/// 270028, Refugium's, the seat stands in the account's place, and a path of
/// four steps has all four hardened) one has none.
/// Gives the first such step (from 0), its number, and the path meant (`m/84/1/0/0/0` gives
/// `m/84h/1h/0h/0/0`); `None` for every other path. A shell takes the `'` marks
/// out of a path that is typed without quotes, and what is left reads as a good
/// path of keys that no wallet watches.
pub(crate) fn mark_lost(path: &DerivationPath) -> Option<(usize, u32, String)> {
    let steps = path.as_ref();
    let (ChildNumber::Normal { index: purpose } | ChildNumber::Hardened { index: purpose }) =
        steps.first()?;
    let hardened = match purpose {
        45 => 1,
        48 | 352 => 4,
        44 | 49 | 84 | 86 | 87 => 3,
        // A seat has three steps; the keys of `ms derive --origin-path bg002h-tr` and
        // `bg002h-wsh` four: m/270028'/coin'/account'/0' or 1'.
        270028 if steps.len() == 4 => 4,
        270028 => 3,
        _ => return None,
    };
    let (step, index) =
        steps
            .iter()
            .take(hardened)
            .enumerate()
            .find_map(|(i, step)| match step {
                ChildNumber::Normal { index } => Some((i, *index)),
                ChildNumber::Hardened { .. } => None,
            })?;
    Some((step, index, h_path(steps, hardened)))
}

/// `m/84h/1h/0`: a path in the spelling a shell leaves alone, its first
/// `hardened` steps marked whether they are or not.
fn h_path(steps: &[ChildNumber], hardened: usize) -> String {
    let mut text = "m".to_string();
    for (i, step) in steps.iter().enumerate() {
        text += &match step {
            ChildNumber::Normal { index } if i >= hardened => format!("/{index}"),
            ChildNumber::Normal { index } | ChildNumber::Hardened { index } => {
                format!("/{index}h")
            }
        };
    }
    text
}

/// Refuse a path with a mark lost ([`mark_lost`]), before a key, an address or
/// a card is made at it. `exact` is `--path-exact`; `of` says whose path it is
/// (empty for `convert --path`); `from_xpub`: the source is an xpub, from which
/// the path meant cannot be derived.
pub(crate) fn check_purpose_mark(
    path: &DerivationPath,
    exact: bool,
    of: &str,
    from_xpub: bool,
) -> Result<(), ToolkitError> {
    let Some((step, index, meant)) = mark_lost(path).filter(|_| !exact) else {
        return Ok(());
    };
    let what = if step == 0 {
        format!("begins with {index}")
    } else {
        format!("has {index} at step {}", step + 1)
    };
    let read = h_path(path.as_ref(), 0);
    let start = if from_xpub {
        " An xpub has no hardened steps below it: start from the seed, or from the xpub at the \
         last step marked h."
    } else {
        ""
    };
    // An xpub reaches no path with a hardened step, with the flag or without.
    let flag = if from_xpub && path.into_iter().any(ChildNumber::is_hardened) {
        String::new()
    } else {
        format!(" If {read} is right as it stands, add --path-exact.")
    };
    Err(ToolkitError::BadInput(format!(
        "{of}the path {read} {what} without its hardening mark, so nothing was \
         made. A shell takes a ' away when the path is not in quotes. The path is probably \
         {meant}: h means the same as ' and needs no quotes.{start}{flag}"
    )))
}

/// Refuse, before a card is made, a stated path that lost a mark
/// ([`check_purpose_mark`]), and one that a key's own header contradicts.
/// `given(i)` says where key `@i`'s path was stated. A seed's key is derived at
/// its path, so its header cannot disagree.
pub(crate) fn check_stated_key_paths(
    slots: &[ResolvedSlot],
    exact: bool,
    given: impl Fn(usize) -> &'static str,
) -> Result<(), ToolkitError> {
    for (i, s) in slots.iter().enumerate() {
        check_purpose_mark(&s.path, exact, &format!("key @{i}: "), false)?;
    }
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

/// The `remedy` of [`check_prefix`] where the script and the path were typed.
pub(crate) const PREFIX_REMEDY: &str = "Give the --scheme, descriptor or path that fits the key, \
                                        or export the key that this wallet uses.";

/// Refuse a key whose SLIP-0132 prefix names another script than `script`, or
/// another purpose than `path`. A plain `xpub` or `tpub` (`variant` `None`)
/// names none.
pub(crate) fn check_prefix(
    idx: u8,
    variant: Option<&'static str>,
    script: &str,
    path: &DerivationPath,
    remedy: &str,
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
             ({purpose}), and {other}. Nothing was made. {remedy} If you know that this \
             key is the right one, use it with the plain prefix, which this prints: mnemonic \
             convert --from xpub=<KEY> --to xpub{network}"
        ),
    })
}

/// Refuse the addresses of another script than the key's SLIP-0132 prefix names.
/// `address_type` is the spelling of the flag (`p2wpkh`).
pub(crate) fn check_address_type(
    variant: Option<&'static str>,
    address_type: &str,
) -> Result<(), ToolkitError> {
    let Some(variant) = variant else {
        return Ok(());
    };
    let says = match variant {
        "ypub" | "upub" => "p2sh-p2wpkh",
        "zpub" | "vpub" => "p2wpkh",
        _ => "multisig",
    };
    if says == address_type {
        return Ok(());
    }
    let network = if neutral_for(variant) == "tpub" {
        " --network signet"
    } else {
        ""
    };
    Err(ToolkitError::SlotInputViolation {
        kind: "conflict",
        message: format!(
            "the key is a {variant}: its prefix says that its addresses are {says}, and this run \
             asks for {address_type}. Nothing was made. If you know that this key is the right \
             one, give it with the plain prefix, which this prints: mnemonic convert --from \
             xpub=<KEY> --to xpub{network}"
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
