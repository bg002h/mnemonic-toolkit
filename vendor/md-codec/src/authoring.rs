//! Checked writers for new wallet backups. Requires the `derive` feature.
//!
//! Use [`pack_account_key`] while the full xpub header is available, then
//! [`encode_md1_string`] or [`split`]. A caller with only the stored 65 bytes
//! can check origin presence but cannot reconstruct or verify that header.
//! Only matching a key derived from the backup can confirm the entire path.
//! These checks do not certify spendability, threshold safety or key custody.
//! Existing cards use the ordinary reader and identity APIs.

use crate::use_site_path::Alternative;
use crate::validate::{recorded_origin, validate_relative_timelocks, zero_delay_value};
use crate::{AccountKey, DecodeOpts, Descriptor, Error};
use bitcoin::bip32::{ChildNumber, Xpub};
use bitcoin::{Network, NetworkKind};

/// Reasons a new backup cannot be written.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum AuthoringError {
    /// The ordinary wire, descriptor or relative-lock checks failed.
    #[error(transparent)]
    Codec(#[from] Error),
    /// The script failed the same context-dependent check used for display.
    #[error("the policy fails the miniscript type check: {reason}")]
    NotMiniscript {
        /// As in [`Error::NotMiniscript`].
        reason: String,
    },
    /// The card would claim a relative lock with no required waiting time.
    #[error(
        "older({0}) is not what consensus enforces: BIP-68 reads only the low 16 bits (and bit 22 for units), and they are 0 here, so this lock requires no waiting time. Set the low 16 bits to the delay you want (512-second units when bit 22 is set)."
    )]
    ZeroDelay(u32),
    /// The card cannot tell the signer which account key to derive.
    #[error("the key in slot @{0} needs an explicit origin path")]
    MissingOrigin(u8),
    /// A full xpub disagrees with the supplied network or recorded origin.
    #[error("the xpub network, depth or last child does not match slot @{0}")]
    HeaderMismatch(u8),
    /// One `<...>` names a branch twice, which BIP 389 forbids. Such a card is
    /// still read; no new one is written.
    #[error(
        "the branch number {0} stands twice in one `<...>` of the template. BIP 389 does not allow that: two branches, such as receive and change, would have the same addresses. The usual form is `<0;1>`."
    )]
    RepeatedBranch(u32),
}

/// The first branch number that a `<...>` of the card holds twice.
fn repeated_branch(d: &Descriptor) -> Option<u32> {
    let overrides = d.tlv.use_site_path_overrides.as_deref().unwrap_or_default();
    std::iter::once(&d.use_site_path)
        .chain(overrides.iter().map(|(_, path)| path))
        .filter_map(|path| path.multipath.as_deref())
        .find_map(|branches| {
            let twice = |(i, b): &(usize, &Alternative)| branches[..*i].contains(b);
            branches.iter().enumerate().find(twice)
        })
        .map(|(_, b)| b.value)
}

/// Check the information that will be lost when a full xpub is packed.
/// Call before populating the `Pubkeys` TLV, after assigning the slot's path.
/// The caller should keep the path and slot fixed through the checked write.
/// Test networks share one xpub version. Its network class is all we can check.
pub fn pack_account_key(
    d: &Descriptor,
    idx: u8,
    xpub: &Xpub,
    network: Network,
) -> Result<AccountKey, AuthoringError> {
    let path = recorded_origin(d, idx).ok_or(AuthoringError::MissingOrigin(idx))?;
    let last = path
        .components
        .last()
        .ok_or(AuthoringError::MissingOrigin(idx))?;
    let child = if last.hardened {
        ChildNumber::from_hardened_idx(last.value)
    } else {
        ChildNumber::from_normal_idx(last.value)
    };
    if xpub.network != NetworkKind::from(network)
        || usize::from(xpub.depth) != path.components.len()
        || child.ok() != Some(xpub.child_number)
    {
        return Err(AuthoringError::HeaderMismatch(idx));
    }
    Ok(AccountKey::from_xpub(xpub))
}

/// Check the exact canonical payload, including any placeholder renumbering.
/// Keyless templates retain their existing path rules. An omitted path is
/// never inferred from a familiar wrapper for a key actually on the card.
pub fn encode_payload(d: &Descriptor) -> Result<(Vec<u8>, usize), AuthoringError> {
    // Includes the miniscript type check.
    let (bytes, bits) = crate::encode_payload(d).map_err(|e| match e {
        Error::NotMiniscript { reason } => AuthoringError::NotMiniscript { reason },
        other => AuthoringError::Codec(other),
    })?;
    let card = crate::decode_payload_with_opts(&bytes, bits, DecodeOpts::partial())?;
    validate_relative_timelocks(&card.tree)?;
    if let Some(value) = zero_delay_value(&card.tree) {
        return Err(AuthoringError::ZeroDelay(value));
    }
    for (idx, _) in card.tlv.pubkeys.as_deref().unwrap_or_default() {
        if recorded_origin(&card, *idx).is_none() {
            return Err(AuthoringError::MissingOrigin(*idx));
        }
    }
    if let Some(value) = repeated_branch(&card) {
        return Err(AuthoringError::RepeatedBranch(value));
    }
    Ok((bytes, bits))
}

/// Check the policy and payload without selecting a single or chunked format.
/// Output size limits are checked separately by the selected writer.
pub fn validate(d: &Descriptor) -> Result<(), AuthoringError> {
    encode_payload(d).map(|_| ())
}

/// Write a new single-string backup after all authoring checks.
pub fn encode_md1_string(d: &Descriptor) -> Result<String, AuthoringError> {
    let (bytes, bits) = encode_payload(d)?;
    Ok(crate::codex32::wrap_payload(&bytes, bits)?)
}

/// Write a new chunk set after the same checks as a single-string backup.
pub fn split(d: &Descriptor) -> Result<Vec<String>, AuthoringError> {
    validate(d)?;
    Ok(crate::split(d)?)
}
