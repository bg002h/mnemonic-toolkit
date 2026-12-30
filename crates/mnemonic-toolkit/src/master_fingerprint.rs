//! The master fingerprint, and the number that is mistaken for it.
//!
//! An origin `[fingerprint/path]` names the MASTER key by its fingerprint
//! (BIP-380). Every extended key has a fingerprint of its own (BIP-32: the
//! first four bytes of the hash160 of its public key), and only the master's
//! own number is the master's. An account key's own number in an origin gives
//! right addresses and a card that no signer recognizes.

use crate::error::ToolkitError;
use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};
use miniscript::descriptor::DescriptorPublicKey;
use miniscript::ForEachKey;

/// How to get the master fingerprint.
const TAKE_IT_FROM: &str = "Take the master fingerprint from the signer, or from the seed: \
    mnemonic convert --from phrase=- --to fingerprint --scheme bip84 (for a wallet with a BIP-39 \
    passphrase add --passphrase @env:VAR: without it the number is another wallet's)";

/// The master fingerprint that `key` can prove: its own, if it is the master
/// key. Any key below the master is refused; the text says what the key's own
/// number is and that it is no origin.
pub(crate) fn of_master_key(key: &Xpub) -> Result<Fingerprint, ToolkitError> {
    let own = key.fingerprint();
    if key.depth == 0 {
        return Ok(own);
    }
    // At depth 1 the parent that BIP-32 records in the key is the master.
    // 00000000 there is "not stated".
    let find = if key.depth == 1 && key.parent_fingerprint != Fingerprint::default() {
        format!(
            "The master fingerprint is {}: at depth 1 the key records it as its parent's.",
            key.parent_fingerprint
        )
    } else {
        TAKE_IT_FROM.to_string()
    };
    Err(ToolkitError::BadInput(format!(
        "--to fingerprint gives the master fingerprint, and this key is not the master key (its \
         depth is {depth}). {own} is this key's own fingerprint. Do not use it as an origin, in \
         @N.fingerprint= or on a card: no signer finds its key by it. {find}",
        depth = key.depth,
    )))
}

/// What is wrong with the origin `[fingerprint/path]` of the key at slot `slot`: it states a path
/// below the master and gives the key's own fingerprint as the master's. A key whose header says
/// depth 0 is left out: its own fingerprint is a master's as far as the key shows.
pub(crate) fn slot_fault(
    slot: usize,
    key: &Xpub,
    fingerprint: Fingerprint,
    path: &DerivationPath,
) -> Option<String> {
    origin_fault(&format!("key @{slot}: "), key, fingerprint, path)
}

/// `--slot @N.master_xpub=` holds a master key, and a fingerprint typed beside it is that key's.
/// 00000000 is "not stated".
pub(crate) fn check_master_key(
    slot: u8,
    master: &Xpub,
    stated: Fingerprint,
) -> Result<(), ToolkitError> {
    let own = master.fingerprint();
    if master.depth != 0 {
        return Err(ToolkitError::BadInput(format!(
            "--slot @{slot}.master_xpub= is not a master key: its depth is {}, and a master key's \
             is 0. Give the signer's master key, or leave the flag out.",
            master.depth
        )));
    }
    if stated != Fingerprint::default() && stated != own {
        return Err(ToolkitError::BadInput(format!(
            "--slot @{slot}.fingerprint={stated} is not the fingerprint of the key in \
             --slot @{slot}.master_xpub=, which is {own}. One of the two is another wallet's. \
             Correct it, or leave one out."
        )));
    }
    Ok(())
}

/// The fingerprint of the master key in `--slot @N.master_xpub=` of a run with a descriptor,
/// checked against the one typed beside it and the one in the descriptor.
pub(crate) fn of_master_slot(
    slot: u8,
    inputs: &[&crate::slot_input::SlotInput],
    typed: Option<Fingerprint>,
    in_descriptor: Option<Fingerprint>,
) -> Result<Option<Fingerprint>, ToolkitError> {
    let Some(input) = inputs
        .iter()
        .find(|s| s.subkey == crate::slot_input::SlotSubkey::MasterXpub)
    else {
        return Ok(None);
    };
    let (key, _) = crate::slip0132::normalize_xpub_prefix(&input.value)?;
    let master = <Xpub as std::str::FromStr>::from_str(&key)
        .map_err(|e| ToolkitError::Bitcoin(crate::error::BitcoinErrorKind::Bip32(e)))?;
    check_master_key(slot, &master, typed.unwrap_or_default())?;
    let own = master.fingerprint();
    match in_descriptor {
        Some(stated) if stated != Fingerprint::default() && stated != own => {
            Err(ToolkitError::BadInput(format!(
                "the descriptor states master fingerprint {stated} for @{slot}, which is not the \
                 fingerprint of the key in --slot @{slot}.master_xpub=, {own}. One of the two is \
                 another wallet's. Correct it, or leave one out."
            )))
        }
        _ => Ok(Some(own)),
    }
}

/// Refuse a [`slot_fault`].
pub(crate) fn check_slot(
    slot: usize,
    key: &Xpub,
    fingerprint: Fingerprint,
    path: &DerivationPath,
) -> Result<(), ToolkitError> {
    refuse(slot_fault(slot, key, fingerprint, path))
}

/// Refuse a concrete descriptor that holds a key with such an origin.
pub(crate) fn check_descriptor(descriptor: &str) -> Result<(), ToolkitError> {
    refuse(descriptor_fault(descriptor))
}

/// Say it of a wallet that came from a file, which is passed on as it is.
pub(crate) fn warn_descriptor<E: std::io::Write>(
    descriptor: &str,
    stderr: &mut E,
) -> Result<(), ToolkitError> {
    match descriptor_fault(descriptor) {
        Some(fault) => warn(&fault, stderr),
        None => Ok(()),
    }
}

pub(crate) fn warn<E: std::io::Write>(fault: &str, stderr: &mut E) -> Result<(), ToolkitError> {
    writeln!(stderr, "warning: {fault}").map_err(ToolkitError::Io)
}

fn refuse(fault: Option<String>) -> Result<(), ToolkitError> {
    fault.map_or(Ok(()), |f| Err(ToolkitError::BadInput(f)))
}

fn descriptor_fault(descriptor: &str) -> Option<String> {
    // The export has parsed this string already; a string that does not parse
    // is refused by the check that owns the reason.
    let d = crate::parse_descriptor::parse_descriptor_lenient(descriptor).ok()?;
    let mut fault = None;
    d.for_each_key(|k| {
        let (xpub, origin) = match k {
            DescriptorPublicKey::Single(_) => return true,
            DescriptorPublicKey::XPub(x) => (&x.xkey, &x.origin),
            DescriptorPublicKey::MultiXPub(x) => (&x.xkey, &x.origin),
        };
        if let Some((fingerprint, path)) = origin {
            fault = origin_fault("", xpub, *fingerprint, path);
        }
        fault.is_none()
    });
    fault
}

fn origin_fault(
    who: &str,
    key: &Xpub,
    fingerprint: Fingerprint,
    path: &DerivationPath,
) -> Option<String> {
    if key.depth == 0 && path.is_empty() {
        let own = key.fingerprint();
        let other = fingerprint != own && fingerprint != Fingerprint::default();
        return other.then(|| {
            format!(
                "{who}the origin [{fingerprint}] stands before a master key, whose fingerprint is \
                 {own}. No signer finds its key by {fingerprint}. If this is the master key, write \
                 [{own}]; if not, write the path from the master to it after the fingerprint."
            )
        });
    }
    let mistaken = key.depth > 0 && !path.is_empty() && key.fingerprint() == fingerprint;
    mistaken.then(|| {
        format!(
            "{who}the origin [{fingerprint}/{path}] must begin with the master fingerprint, but \
             {fingerprint} is this key's own fingerprint: no signer finds its key by it. \
             {TAKE_IT_FROM}"
        )
    })
}
