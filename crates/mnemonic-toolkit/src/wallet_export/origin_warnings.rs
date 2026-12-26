//! Origin warnings for `export-wallet` (every format but `coldcard-edge`):
//! `design/FIX_tk_export_1130.md` sections 2 and 3. After the wallet is
//! written, one stderr `warning:` line per key with master fingerprint
//! `00000000`, per key whose origin path length or last step differs from its
//! xpub's depth or child number (Brian 2026-11-29: warn only), and per pair of
//! keys that share a public key and at least one derived path.
//! The exit code and the wallet bytes are unchanged.

use super::{EmitInputs, TaprootInternalKey};
use bitcoin::bip32::{ChildNumber, DerivationPath, Fingerprint, Xpub};
use miniscript::descriptor::{DescriptorPublicKey, SinglePubKey, Wildcard};
use miniscript::{Descriptor as MsDescriptor, ForEachKey};

/// `[fp/path]` of a key, or the key itself when it has no origin.
pub(crate) fn origin_label(key: &DescriptorPublicKey) -> String {
    match origin_of(key) {
        Some((fp, path)) if path.is_empty() => format!("[{fp}]"),
        Some((fp, path)) => format!("[{fp}/{}]", path_str(path)),
        None => key.to_string(),
    }
}

pub(super) fn path_str(path: &DerivationPath) -> String {
    path.into_iter()
        .map(|c| match c {
            ChildNumber::Hardened { index } => format!("{index}'"),
            ChildNumber::Normal { index } => format!("{index}"),
        })
        .collect::<Vec<_>>()
        .join("/")
}

pub(super) fn origin_of(key: &DescriptorPublicKey) -> Option<&(Fingerprint, DerivationPath)> {
    match key {
        DescriptorPublicKey::Single(s) => s.origin.as_ref(),
        DescriptorPublicKey::XPub(x) => x.origin.as_ref(),
        DescriptorPublicKey::MultiXPub(x) => x.origin.as_ref(),
    }
}

pub(super) fn xpub_of(key: &DescriptorPublicKey) -> Option<&Xpub> {
    match key {
        DescriptorPublicKey::Single(_) => None,
        DescriptorPublicKey::XPub(x) => Some(&x.xkey),
        DescriptorPublicKey::MultiXPub(x) => Some(&x.xkey),
    }
}

/// Which `export-wallet` arm emitted the wallet; it picks the remedy sentence,
/// and only `Scheme` names keys by slot (`(@N)`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum OriginArm {
    /// `--scheme` with `--slot` (`args.descriptor.is_none()` on `run`).
    Scheme,
    /// `--descriptor`.
    Descriptor,
    /// `--from-import-json`.
    ImportJson,
}

/// The key's own public key before any derivation: x-only bytes and whether
/// the point is the odd one (an x-only key is lifted to the even point).
fn public_id(key: &DescriptorPublicKey) -> ([u8; 32], bool) {
    match key {
        DescriptorPublicKey::Single(s) => match s.key {
            SinglePubKey::FullKey(pk) => {
                let (x, parity) = pk.inner.x_only_public_key();
                (x.serialize(), parity == bitcoin::secp256k1::Parity::Odd)
            }
            SinglePubKey::XOnly(x) => (x.serialize(), false),
        },
        DescriptorPublicKey::XPub(x) => xpub_id(&x.xkey),
        DescriptorPublicKey::MultiXPub(x) => xpub_id(&x.xkey),
    }
}

fn xpub_id(x: &Xpub) -> ([u8; 32], bool) {
    let (xo, parity) = x.public_key.x_only_public_key();
    (xo.serialize(), parity == bitcoin::secp256k1::Parity::Odd)
}

/// The concrete paths an extended key derives, each with its wildcard
/// (`<a;b>` expanded to one path per alternative); a single key has the empty
/// path with no wildcard.
fn derivations(key: &DescriptorPublicKey) -> Vec<(DerivationPath, Wildcard)> {
    match key {
        DescriptorPublicKey::Single(_) => vec![(DerivationPath::master(), Wildcard::None)],
        DescriptorPublicKey::XPub(x) => vec![(x.derivation_path.clone(), x.wildcard)],
        DescriptorPublicKey::MultiXPub(x) => x
            .derivation_paths
            .paths()
            .iter()
            .map(|p| (p.clone(), x.wildcard))
            .collect(),
    }
}

/// Compare the keys at the wildcard boundary too. For example, an account
/// followed by /0/* and its external branch followed by /* have the same children.
/// Precompute once per descriptor key, outside the pairwise loop.
fn branches(
    key: &DescriptorPublicKey,
    secp: &bitcoin::secp256k1::Secp256k1<bitcoin::secp256k1::VerifyOnly>,
) -> Vec<(Xpub, Wildcard)> {
    let Some(x) = xpub_of(key) else {
        return Vec::new();
    };
    derivations(key)
        .into_iter()
        .filter_map(|(path, wildcard)| x.derive_pub(secp, &path).ok().map(|k| (k, wildcard)))
        .collect()
}

fn duplicate(a: &DescriptorPublicKey, b: &DescriptorPublicKey, in_tr: bool) -> bool {
    let (ia, ib) = (public_id(a), public_id(b));
    let same_key = if in_tr { ia.0 == ib.0 } else { ia == ib };
    if !same_key {
        return false;
    }
    let db = derivations(b);
    derivations(a).iter().any(|p| db.contains(p))
}
/// The warning lines for the wallet in `inputs` (empty when none apply, or
/// when the canonical descriptor does not parse: the emitter has already
/// parsed it).
pub(crate) fn origin_warnings(inputs: &EmitInputs, arm: OriginArm) -> Vec<String> {
    let Ok(d) = crate::parse_descriptor::parse_descriptor_lenient(&inputs.canonical_descriptor)
    else {
        return Vec::new();
    };
    // Key order (2.2 item 4); the flag marks the taproot internal key.
    let mut keys: Vec<(DescriptorPublicKey, bool)> = Vec::new();
    let in_tr = matches!(d, MsDescriptor::Tr(_));
    if let MsDescriptor::Tr(tr) = &d {
        keys.push((tr.internal_key().clone(), true));
        for leaf in tr.leaves() {
            leaf.miniscript().for_each_key(|k| {
                keys.push((k.clone(), false));
                true
            });
        }
    } else {
        d.for_each_key(|k| {
            keys.push((k.clone(), false));
            true
        });
    }

    // Slot numbers (2.2 item 6): only on the `--scheme` arm.
    let slot_of: Vec<Option<usize>> = if arm == OriginArm::Scheme && inputs.template.is_some() {
        match (in_tr, inputs.taproot_internal_key) {
            (true, Some(TaprootInternalKey::Cosigner(k))) => {
                let k = k as usize;
                let mut leaf = (0..keys.len()).filter(|i| *i != k);
                keys.iter()
                    .map(|(_, internal)| if *internal { Some(k) } else { leaf.next() })
                    .collect()
            }
            (true, _) => {
                let mut n = 0usize;
                keys.iter()
                    .map(|(_, internal)| {
                        if *internal {
                            None
                        } else {
                            n += 1;
                            Some(n - 1)
                        }
                    })
                    .collect()
            }
            _ => (0..keys.len()).map(Some).collect(),
        }
    } else {
        vec![None; keys.len()]
    };
    let label = |i: usize| match slot_of[i] {
        Some(n) => format!("{} (@{n})", origin_label(&keys[i].0)),
        None => origin_label(&keys[i].0),
    };

    let mut out = Vec::new();
    for (i, (k, _)) in keys.iter().enumerate() {
        let Some((fp, path)) = origin_of(k) else {
            continue;
        };
        if *fp == Fingerprint::from([0u8; 4]) {
            let remedy = match (arm, slot_of[i]) {
                (OriginArm::Scheme, Some(n)) => format!("with `--slot @{n}.fingerprint=`"),
                (OriginArm::ImportJson, _) => {
                    "in its [fingerprint/path] in the imported wallet".to_string()
                }
                _ => "in its [fingerprint/path] in the descriptor".to_string(),
            };
            out.push(format!(
                "warning: key {} has master fingerprint 00000000; a signer that checks key \
                 origins may refuse this wallet or fail to sign. Supply the key's real master \
                 fingerprint {remedy} (the signer holding the key shows it as its master \
                 fingerprint or XFP).",
                label(i)
            ));
        }
        let Some(xpub) = xpub_of(k) else {
            continue;
        };
        let (steps, depth) = (path.len(), xpub.depth as usize);
        let remedy = match (arm, slot_of[i]) {
            (OriginArm::Scheme, Some(n)) => format!("with `--slot @{n}.path=m/...`"),
            (OriginArm::ImportJson, _) => {
                "in its [fingerprint/path] in the imported wallet".to_string()
            }
            _ => "in its [fingerprint/path] in the descriptor".to_string(),
        };
        if steps == depth && !crate::key_claims::header_fits_path(xpub, path) {
            out.push(format!(
                "warning: key {} has an origin path whose last step is not its xpub's own ({}); a \
                 signer that checks key origins may refuse this wallet or fail to sign. Supply \
                 the key's real path {remedy}.",
                label(i),
                xpub.child_number
            ));
        }
        if steps != depth {
            let unit = if steps == 1 { "step" } else { "steps" };
            let dunit = if depth == 1 { "step" } else { "steps" };
            out.push(format!(
                "warning: key {} has an origin path of {steps} {unit} but its xpub is at depth \
                 {depth}; a signer that checks key origins may refuse this wallet or fail to \
                 sign. Supply the key's real path ({depth} {dunit}) {remedy}.",
                label(i)
            ));
        }
    }
    // One master and one path are one key (BIP-32): two different keys there, and one of the
    // origins is wrong. `bundle` and `import-wallet` refuse the same two.
    let mut said = Vec::new();
    for i in 0..keys.len() {
        for j in (i + 1)..keys.len() {
            let (Some(a), Some(b)) = (origin_of(&keys[i].0), origin_of(&keys[j].0)) else {
                continue;
            };
            if a != b
                || a.0 == Fingerprint::from([0u8; 4])
                || public_id(&keys[i].0) == public_id(&keys[j].0)
                || said.contains(&(label(i), label(j)))
            {
                continue;
            }
            said.push((label(i), label(j)));
            let places = match (slot_of[i], slot_of[j]) {
                (Some(x), Some(y)) => format!("The keys (@{x}) and (@{y})"),
                _ => "Two different keys".to_string(),
            };
            out.push(format!(
                "warning: {places} state one and the same origin {}, and one origin is one key: at \
                 least one of them is wrong. A signer that looks for its key by the origin does not \
                 find it. Give each key its own fingerprint and path.",
                origin_label(&keys[i].0)
            ));
        }
    }
    let secp = bitcoin::secp256k1::Secp256k1::verification_only();
    let derived: Vec<_> = keys.iter().map(|(k, _)| branches(k, &secp)).collect();
    for i in 0..keys.len() {
        for j in (i + 1)..keys.len() {
            if !duplicate(&keys[i].0, &keys[j].0, in_tr)
                && !derived[i].iter().any(|(a, wa)| {
                    derived[j].iter().any(|(b, wb)| {
                        wa == wb
                            && a.public_key == b.public_key
                            && (*wa == Wildcard::None || a.chain_code == b.chain_code)
                    })
                })
            {
                continue;
            }
            if keys[i].1 {
                out.push(format!(
                    "warning: the internal key {} and the leaf key {} use the same public key; \
                     a signer may refuse this wallet. Give each cosigner its own key.",
                    label(i),
                    label(j)
                ));
            } else {
                out.push(format!(
                    "warning: the keys {} and {} use the same public key, so whoever holds it \
                     fills both places (if both positions are in one multisig they count toward that threshold), and a \
                     signer may refuse this wallet. Give each cosigner its own key.",
                    label(i),
                    label(j)
                ));
            }
        }
    }
    out
}

#[test]
fn odd_parity_and_xonly_collide_only_in_taproot() {
    // The generator's x coordinate, as in the export-wallet descriptor fixtures.
    let x = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let odd = format!("03{x}").parse().unwrap();
    let xonly = x.parse().unwrap();
    assert!(duplicate(&odd, &xonly, true));
    assert!(!duplicate(&odd, &xonly, false));
}
