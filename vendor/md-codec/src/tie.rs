//! The wallet tie of a key card: four bytes that name a wallet.
//!
//! `tie` = first 4 bytes of SHA-256 over
//! `"mk1 wallet tie" || a || len(S1) || S1 || ... || len(Sa) || Sa || n || K1 || ... || Kn`
//!
//! `S1` to `Sa` are one scriptPubKey for each alternative of the multipath, in
//! written order. In each, every key is taken at index 0, but the keys of a
//! `sortedmulti` or `sortedmulti_a` at index 1, in the ascending order they have
//! there (a multisig whose keys are all one derived key: at index 0). `K` is the
//! 65 bytes `chain code || public key` of every key in an `@N` place, each once,
//! in ascending order, without keys whose public key is the NUMS point.
//!
//! It is a name, not a proof. It does not depend on fingerprints, written key
//! paths or the network.

use std::collections::BTreeSet;
use std::str::FromStr;

use bitcoin::Network;
use bitcoin::bip32::{ChildNumber, DerivationPath, Xpub};
use bitcoin::hashes::{Hash, sha256};
use bitcoin::secp256k1::{Secp256k1, VerifyOnly};
use miniscript::ToPublicKey;
use miniscript::descriptor::{
    DescriptorPublicKey, DescriptorXKey, SinglePub, SinglePubKey, Wildcard,
};

use crate::derive::xpub_from_tlv_bytes;
use crate::encode::Descriptor;
use crate::error::Error;
use crate::nums::NUMS_H_POINT_X_ONLY_HEX;
use crate::tag::Tag;
use crate::to_miniscript::{has_hardened_use_site, node_to_descriptor};
use crate::tree::{Body, InternalKey, Node};

const DOMAIN: &[u8; 14] = b"mk1 wallet tie";

/// The tie of the wallet `d`: the same for every way of writing one wallet, and
/// another for a wallet that gives another scriptPubKey anywhere.
///
/// # Errors
///
/// - [`Error::WalletTieKeysMissing`] for the first `@N` place without a key.
///   It is reported before anything else.
/// - [`Error::WalletTieNoAddress`] when no address can be worked out from
///   public keys: a hardened step after a key, a public key that is not a
///   point, or a tree that has no script.
pub fn compute_wallet_tie(d: &Descriptor) -> Result<[u8; 4], Error> {
    let digest = sha256::Hash::hash(&preimage(d)?);
    Ok([digest[0], digest[1], digest[2], digest[3]])
}

/// The bytes that the tie is the hash of.
fn preimage(d: &Descriptor) -> Result<Vec<u8>, Error> {
    let keys = account_keys(d)?;
    if has_hardened_use_site(d) {
        return Err(Error::WalletTieNoAddress);
    }
    let xpubs = keys
        .iter()
        .enumerate()
        .map(|(i, bytes)| xpub_from_tlv_bytes(i as u8, bytes))
        .collect::<Result<Vec<_>, _>>()
        .map_err(no_address)?;

    // Each key's own multipath: its override, else the shared one.
    let paths: Vec<_> = (0..d.n)
        .map(|idx| {
            d.tlv
                .use_site_path_overrides
                .iter()
                .flatten()
                .find(|(i, _)| *i == idx)
                .map_or(&d.use_site_path, |(_, p)| p)
                .multipath
                .as_deref()
        })
        .collect();
    let alternatives = paths
        .iter()
        .map(|p| p.map_or(1, <[_]>::len))
        .max()
        .unwrap_or(1);

    let secp = Secp256k1::verification_only();
    let mut out = DOMAIN.to_vec();
    out.push(u8::try_from(alternatives).map_err(no_address)?);
    for alt in 0..alternatives {
        // Each key's path in this alternative; a key without a multipath is
        // the same in all of them.
        let steps = paths
            .iter()
            .map(|p| match p {
                None => Ok(Vec::new()),
                Some(alts) => alts
                    .get(alt)
                    .and_then(|a| ChildNumber::from_normal_idx(a.value).ok())
                    .map(|step| vec![step])
                    .ok_or(Error::WalletTieNoAddress),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let spk = script_pubkey(d, &secp, &xpubs, &steps, alt as u32)?;
        out.push(u8::try_from(spk.len()).map_err(no_address)?);
        out.extend_from_slice(&spk);
    }

    let nums = nums_public_key();
    let set: BTreeSet<&[u8; 65]> = keys.iter().filter(|k| k[32..] != nums).collect();
    out.push(u8::try_from(set.len()).map_err(no_address)?);
    for k in set {
        out.extend_from_slice(k);
    }
    Ok(out)
}

/// The key of every `@N` place, or the first place without one.
fn account_keys(d: &Descriptor) -> Result<Vec<[u8; 65]>, Error> {
    (0..d.n)
        .map(|idx| {
            d.tlv
                .pubkeys
                .iter()
                .flatten()
                .find(|(i, _)| *i == idx)
                .map(|(_, k)| k.key)
                .ok_or(Error::WalletTieKeysMissing { idx })
        })
        .collect()
}

/// `S` of one alternative.
fn script_pubkey(
    d: &Descriptor,
    secp: &Secp256k1<VerifyOnly>,
    xpubs: &[Xpub],
    steps: &[Vec<ChildNumber>],
    alt: u32,
) -> Result<Vec<u8>, Error> {
    // The wallet as it is, built by the converter that derives its addresses.
    // It refuses a tree that has no script (a `sortedmulti` below another
    // fragment would pass once rewritten), and it makes Liana's internal key
    // from the written leaf keys.
    let as_written: Vec<DescriptorPublicKey> = xpubs
        .iter()
        .zip(steps)
        .map(|(&xkey, step)| {
            DescriptorPublicKey::XPub(DescriptorXKey {
                origin: None,
                xkey,
                derivation_path: DerivationPath::from(step.clone()),
                wildcard: Wildcard::Unhardened,
            })
        })
        .collect();
    let written = node_to_descriptor(&d.tree, &as_written, Network::Bitcoin, Some(alt))
        .map_err(no_address)?
        .derive_at_index(0)
        .map_err(no_address)?;

    // The keys after this alternative's step, then at index 0 and at index 1.
    let child = |key: &Xpub, path: &[ChildNumber]| key.derive_pub(secp, &path).map_err(no_address);
    let stepped = xpubs
        .iter()
        .zip(steps)
        .map(|(x, step)| child(x, step))
        .collect::<Result<Vec<_>, _>>()?;
    let mut table = Vec::with_capacity(2 * stepped.len() + 1);
    for index in [0, 1] {
        for key in &stepped {
            let at = child(key, &[ChildNumber::Normal { index }])?;
            table.push(single(at.public_key));
        }
    }

    let mut tree = d.tree.clone();
    sort_at_index_one(&mut tree, &stepped, &table)?;
    if let Body::Tr { internal_key, .. } = &mut tree.body {
        if *internal_key == InternalKey::LianaUnspendable {
            let miniscript::Descriptor::Tr(tr) = &written else {
                return Err(Error::WalletTieNoAddress);
            };
            *internal_key = InternalKey::Slot(u8::try_from(table.len()).map_err(no_address)?);
            table.push(single(tr.internal_key().to_public_key().inner));
        }
    }

    Ok(
        node_to_descriptor(&tree, &table, Network::Bitcoin, Some(alt))
            .map_err(no_address)?
            .into_definite()
            .map_err(no_address)?
            .script_pubkey()
            .into_bytes(),
    )
}

/// Write each sorted multisig as an unsorted one whose places name the keys of
/// index 1 (`table[n..2n]`) in the order they have in the script.
fn sort_at_index_one(
    node: &mut Node,
    stepped: &[Xpub],
    table: &[DescriptorPublicKey],
) -> Result<(), Error> {
    let tap = node.tag == Tag::SortedMultiA;
    if tap || node.tag == Tag::SortedMulti {
        node.tag = if tap { Tag::MultiA } else { Tag::Multi };
        let Body::MultiKeys { indices, .. } = &mut node.body else {
            return Err(Error::WalletTieNoAddress);
        };
        let n = stepped.len();
        let mut derived = Vec::with_capacity(indices.len());
        for &i in indices.iter() {
            let key = stepped
                .get(usize::from(i))
                .ok_or(Error::WalletTieNoAddress)?;
            derived.push((key.chain_code, key.public_key));
        }
        // All one derived key: the order says nothing, so index 0 stays.
        if derived.windows(2).all(|w| w[0] == w[1]) {
            return Ok(());
        }
        for i in indices.iter_mut() {
            *i = u8::try_from(n + usize::from(*i)).map_err(no_address)?;
        }
        // The bytes the script holds: x-only in a tap leaf, else compressed.
        indices.sort_by_cached_key(|&i| {
            let DescriptorPublicKey::Single(SinglePub {
                key: SinglePubKey::FullKey(pk),
                ..
            }) = &table[usize::from(i)]
            else {
                unreachable!("the table holds only full single keys")
            };
            let bytes = pk.inner.serialize();
            bytes[usize::from(tap)..].to_vec()
        });
        return Ok(());
    }
    match &mut node.body {
        Body::Children(children) | Body::Variable { children, .. } => {
            for c in children {
                sort_at_index_one(c, stepped, table)?;
            }
        }
        Body::Tr { tree: Some(t), .. } => sort_at_index_one(t, stepped, table)?,
        _ => {}
    }
    Ok(())
}

fn single(key: bitcoin::secp256k1::PublicKey) -> DescriptorPublicKey {
    DescriptorPublicKey::Single(SinglePub {
        origin: None,
        key: SinglePubKey::FullKey(bitcoin::PublicKey::new(key)),
    })
}

/// The NUMS point as a compressed public key (even parity).
fn nums_public_key() -> [u8; 33] {
    let mut out = [2u8; 33];
    let x = bitcoin::secp256k1::XOnlyPublicKey::from_str(NUMS_H_POINT_X_ONLY_HEX)
        .expect("the NUMS constant is a point");
    out[1..].copy_from_slice(&x.serialize());
    out
}

/// Whatever stops the derivation, the tie has one name for it.
fn no_address<E>(_: E) -> Error {
    Error::WalletTieNoAddress
}

#[cfg(test)]
mod tests;
