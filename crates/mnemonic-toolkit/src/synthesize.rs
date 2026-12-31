//! Bundle synthesis: produce ms1 + mk1 + md1 strings from derived inputs.
//!
//! Realizes SPEC §4.4 (ms1), §4.5 (mk1), §4.6 (md1 typed-struct
//! construction with chain_code||pubkey 65-byte transform), §4.7
//! (cross-binding invariants).

use crate::error::ToolkitError;
use crate::format::{MkField, MsField};
use crate::network::CliNetwork;
#[cfg(test)]
use crate::parse::{CosignerSpec, MultisigPathFamily};
use crate::template::CliTemplate;
use crate::wallet_tie::{CardTie, Tie};
#[cfg(test)]
use bitcoin::bip32::Xpriv;
use bitcoin::bip32::{ChildNumber, DerivationPath, Fingerprint, Xpub};
#[cfg(test)]
use bitcoin::secp256k1::Secp256k1;
use md_codec::origin_path::{OriginPath, PathComponent, PathDecl, PathDeclPaths};
use md_codec::use_site_path::UseSitePath;
use md_codec::{Descriptor, TlvSection};
use mnemonic_toolkit::mlock::PinnedPageRange;
use std::rc::Rc;
#[cfg(test)]
use std::str::FromStr;

#[derive(Debug)]
pub struct Bundle {
    /// Per-slot ms1 cards. Schema-4 dense layout (SPEC §5.8): length-N invariant,
    /// `""` sentinel marks watch-only slots, non-empty marks secret-bearing.
    /// Single-sig watch-only is `[""]`; pure watch-only multisig N=3 is
    /// `["", "", ""]`; multi-source full N=3 is `["ms1...", "ms1...", "ms1..."]`.
    pub ms1: MsField,
    pub mk1: MkField,
    pub md1: Vec<String>,
}

impl Bundle {
    /// SPEC §5.8: any slot with a non-empty ms1 marks the bundle as secret-bearing.
    /// Used by `mode_str` derivation in JSON envelope serialization.
    pub fn any_secret_bearing(&self) -> bool {
        self.ms1.iter().any(|s| !s.is_empty())
    }
}

/// `bundle --md1-form <policy|template>` (#28 phase 1). Selects what the md1
/// card encodes:
///
/// - `Policy` (default, = pre-#28 behavior): the FULL wallet-policy md1 —
///   keyed (pubkeys/fingerprints present), explicit origin. Identifies THIS
///   wallet.
/// - `Template`: a KEYLESS, fingerprint-stripped template md1 — a backup of
///   the wallet *TYPE*. The path is left off only when every slot sits at the
///   shape's standard path (such cards are byte-identical across all users of
///   the type); a BIP-49 `sh(wpkh)` card always carries its path. A single-key script outside those four is
///   refused with `TemplateFormUnsupportedShape`; `cli_template_from_tree` is
///   the single-sig admissibility gate. Multisig and general policies: see
///   `template_admissible`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum, Default)]
pub enum Md1Form {
    /// Full keyed wallet-policy md1 (default; identifies this wallet).
    #[default]
    Policy,
    /// Keyless template md1 (shareable).
    Template,
    /// Keyless template md1 with the master fingerprint of each key: for one
    /// wallet, so that the card says which seed goes with which key.
    TemplateWithFingerprints,
}

impl Md1Form {
    /// `true` for the keyless template forms (the #28 mutation path).
    pub fn is_template(self) -> bool {
        matches!(self, Md1Form::Template | Md1Form::TemplateWithFingerprints)
    }
}

/// The key card (mk1) of each cosigner, in slot order, with `ties` on every one.
/// The set id of a card comes from its content (`mk_codec::encode`), so two slots
/// that hold one key at one origin get the same card.
fn key_cards(
    cosigners: &[CosignerKeyInfo],
    ties: &[Tie],
    privacy_preserving: bool,
) -> Result<MkField, ToolkitError> {
    let card = |c: &CosignerKeyInfo| -> Result<Vec<String>, ToolkitError> {
        let card = mk_codec::KeyCard::new(
            ties.to_vec(),
            (!privacy_preserving).then_some(c.fingerprint),
            mk1_origin_path(&c.xpub, &c.path),
            c.xpub,
        );
        mk_codec::encode(&card).map_err(ToolkitError::from)
    };
    match cosigners {
        [c] => Ok(MkField::Single(card(c)?)),
        _ => Ok(MkField::Multi(
            cosigners.iter().map(card).collect::<Result<_, _>>()?,
        )),
    }
}

/// FIX tk-bundle-index §3.1 — the index md1 stores for the holder's typed
/// `@i`. md-codec's encoder renumbers placeholders by first occurrence
/// (`canonicalize_placeholder_indices`); the mk1/ms1 cards and the bundle
/// header keep the typed numbers. Entry `i` of the result is md1's stored
/// index for typed `@i`. Probes a clone with per-slot fingerprint markers
/// (the TLV section cleared first), so the map depends only on the tree and
/// md-codec's own function, never on the keys. A first-occurrence spelling
/// gives the identity.
pub(crate) fn typed_to_wire(d: &Descriptor) -> Result<Vec<usize>, ToolkitError> {
    let n = d.n as usize;
    let mut probe = d.clone();
    probe.tlv = TlvSection::new_empty();
    probe.tlv.fingerprints = Some((0..d.n).map(|i| (i, [i, 0, 0, 0])).collect());
    md_codec::canonicalize_placeholder_indices(&mut probe).map_err(ToolkitError::from)?;
    let mut map: Vec<Option<usize>> = vec![None; n];
    for (new_idx, fp) in probe.tlv.fingerprints.iter().flatten() {
        let old = fp[0] as usize;
        if old < n {
            map[old] = Some(*new_idx as usize);
        }
    }
    map.into_iter()
        .map(|m| {
            m.ok_or_else(|| {
                ToolkitError::Internal(
                    "typed_to_wire: md-codec dropped a placeholder marker".into(),
                )
            })
        })
        .collect()
}

/// Convert a `bitcoin::bip32::DerivationPath` to md-codec's `OriginPath`.
/// Used by multisig synthesis where per-cosigner paths come from cosigner
/// specs (watch-only) or path-family-derived strings (full mode).
pub(crate) fn derivation_path_to_origin_path(p: &DerivationPath) -> OriginPath {
    let components = p
        .into_iter()
        .map(|cn| {
            let v: u32 = (*cn).into();
            // bitcoin's child_number `v` already encodes the hardened bit at
            // position 0x8000_0000; mask it off and record `hardened` separately.
            const HARD: u32 = 0x8000_0000;
            let hardened = v & HARD != 0;
            let value = v & !HARD;
            PathComponent { hardened, value }
        })
        .collect();
    OriginPath { components }
}

/// Derive the mk1 card's `origin_path` so it round-trips the xpub it carries.
///
/// mk-codec compact-73 reconstructs `depth := component_count(origin_path)` and
/// `child_number := last_component(origin_path)` (or `Normal{0}` empty); mk-codec
/// 0.4.0 rejects any card whose xpub depth/child disagree (`XpubOriginPathMismatch`).
/// The DESCRIPTOR origin (carried independently by md1's `path_decl`) may be deeper
/// (an account xpub paired with a BIP-48 leaf path), shallower (a leaf xpub
/// re-annotated with an account origin), or absent. We build a path of length
/// `xpub.depth` whose terminal equals `xpub.child_number`, reusing the descriptor
/// path's leading components for the (non-load-bearing, informational) intermediates.
/// `bundle` refuses a deeper or shallower path before it comes here
/// (`key_claims::check_stated_key_paths`); an absent one still does.
/// See `design/SPEC_toolkit_mk1_origin_path.md` §3.2.
pub(crate) fn mk1_origin_path(xpub: &Xpub, descriptor_path: &DerivationPath) -> DerivationPath {
    let depth = xpub.depth as usize;
    if depth == 0 {
        return DerivationPath::master(); // empty — no-path / depth-0 key (e.g. a WIF)
    }
    let comps: Vec<ChildNumber> = descriptor_path.into_iter().copied().collect();
    let mut out: Vec<ChildNumber> = Vec::with_capacity(depth);
    for i in 0..(depth - 1) {
        // Reuse the descriptor path where available; pad absent intermediates with
        // Normal{0} (honest filler — reads as obviously-synthetic in `inspect`).
        out.push(
            comps
                .get(i)
                .copied()
                .unwrap_or(ChildNumber::Normal { index: 0 }),
        );
    }
    out.push(xpub.child_number); // terminal MUST equal the xpub's child (round-trip)
    DerivationPath::from(out)
}

/// Convert a `bitcoin::bip32::Xpub` to md-codec's 65-byte form:
///   [0..32]  = chain_code
///   [32..65] = compressed pubkey
/// SPEC §4.6.1.
pub fn xpub_to_65(xpub: &Xpub) -> [u8; 65] {
    let mut out = [0u8; 65];
    out[0..32].copy_from_slice(&xpub.chain_code.to_bytes());
    out[32..65].copy_from_slice(&xpub.public_key.serialize());
    out
}

/// Can two extended keys have the same parent? An md1 card states 00000000 for a parent that was
/// not known when it was made, and so does a key printed from it (`restore --md1`): "not stated",
/// and not another parent.
pub fn same_parent(a: &Xpub, b: &Xpub) -> bool {
    let unstated = |x: &Xpub| x.parent_fingerprint == Fingerprint::default();
    a.parent_fingerprint == b.parent_fingerprint || unstated(a) || unstated(b)
}

/// The same extended key, whether or not both state the fingerprint of their parent.
pub fn same_xpub(a: &Xpub, b: &Xpub) -> bool {
    let parent_fingerprint = a.parent_fingerprint;
    same_parent(a, b)
        && *a
            == Xpub {
                parent_fingerprint,
                ..*b
            }
}

/// Build the descriptor actually exported for a single-signature template.
/// The public key is already derived at the caller's resolved origin.
fn singlesig_descriptor(
    template: CliTemplate,
    xpub: &Xpub,
    fingerprint: Fingerprint,
    origin_path: OriginPath,
) -> Descriptor {
    let fp_bytes: [u8; 4] = fingerprint.to_bytes();
    let tree = template.wrapper_node(1, 1);

    Descriptor {
        n: 1,
        path_decl: PathDecl {
            n: 1,
            paths: PathDeclPaths::Shared(origin_path),
        },
        use_site_path: UseSitePath::standard_multipath(),
        tree,
        tlv: TlvSection {
            use_site_path_overrides: None,
            fingerprints: Some(vec![(0, fp_bytes)]),
            pubkeys: Some(vec![(0, md_codec::AccountKey::from_xpub(xpub))]),
            origin_path_overrides: None,
            unknown: Vec::new(),
        },
    }
}

#[cfg(any(test, fuzzing))]
pub fn build_descriptor(
    template: CliTemplate,
    network: CliNetwork,
    xpub: &Xpub,
    fingerprint: Fingerprint,
    account: u32,
) -> Descriptor {
    singlesig_descriptor(
        template,
        xpub,
        fingerprint,
        template.md_origin_path(network, account),
    )
}

/// Hash the same account key, origin and script that the operator receives.
pub fn wallet_policy_id_for_singlesig(
    template: CliTemplate,
    slot: &ResolvedSlot,
) -> Result<md_codec::WalletPolicyId, ToolkitError> {
    md_codec::compute_wallet_policy_id(&keyed_singlesig_descriptor(template, slot))
        .map_err(ToolkitError::from)
}

/// The wallet of one key, with its key and origin.
pub(crate) fn keyed_singlesig_descriptor(template: CliTemplate, slot: &ResolvedSlot) -> Descriptor {
    singlesig_descriptor(
        template,
        &slot.xpub,
        slot.fingerprint,
        derivation_path_to_origin_path(&slot.path),
    )
}

/// #28 phase 2 (D7) — the order-sensitive `WalletPolicyId` for a completed
/// template bundle. The keyless template md1 carries the tree +
/// use-site structure (incl. #25 overrides) but no keys; re-inject the resolved
/// per-`@N` keys/fingerprints and rebuild `path_decl` from the slot origins
/// (`Shared` when all equal, else `Divergent` — exactly `synthesize_unified`'s
/// build), then compute the policy id on that fully-keyed, explicit-origin
/// descriptor. This is the completion checksum the creator records: the
/// `WalletPolicyId` is order-sensitive (`identity.rs` never sorts), so it pins
/// the exact `@N`→key assignment that reproduces this wallet.
///
/// `keyless_template` is the reassembled (mutated) template descriptor;
/// `slots[i]` supplies the key for `@i` (length must equal the template's `n`).
pub fn wallet_policy_id_for_template(
    keyless_template: &Descriptor,
    slots: &[ResolvedSlot],
) -> Result<md_codec::WalletPolicyId, ToolkitError> {
    let n = keyless_template.n as usize;
    if slots.len() != n {
        return Err(ToolkitError::DescriptorParse(format!(
            "wallet_policy_id_for_template: template n={n} but {} slots supplied",
            slots.len()
        )));
    }
    let triples: Vec<TemplateSlotKey> = slots
        .iter()
        .map(|s| TemplateSlotKey {
            key: md_codec::AccountKey::from_xpub(&s.xpub),
            fingerprint: s.fingerprint.to_bytes(),
            origin: derivation_path_to_origin_path(&s.path),
        })
        .collect();
    let keyed = build_keyed_template_descriptor(keyless_template, &triples)?;
    md_codec::compute_wallet_policy_id(&keyed).map_err(ToolkitError::from)
}

/// One slot's resolved key material for a multisig-template completion (#28
/// phase 2): the 65-byte canonical key form, the master fingerprint, and the
/// per-`@N` BUILT origin path. The completion BUILDS these fresh from the
/// supplied keys (own seed + cosigner mk1s) — the template's carried `path_decl`
/// is NEVER consumed (the C1 funds-safety invariant). Slot `i` of the slice is
/// placed at `@i` of the template.
#[derive(Clone, Debug)]
pub struct TemplateSlotKey {
    /// The key as md1 holds it.
    pub key: md_codec::AccountKey,
    /// Master-key fingerprint (BIP-380 origin `[fp/...]`).
    pub fingerprint: [u8; 4],
    /// The BUILT per-slot origin (own: `--origin`/account-substituted family;
    /// cosigner: the mk1's `origin_path`). md-codec `OriginPath` form.
    pub origin: OriginPath,
}

/// #28 phase 2 — BUILD a fresh, fully-keyed `md_codec::Descriptor` from a keyless
/// MULTISIG/general template + the per-slot resolved keys (`slots[i]` → `@i`).
/// The funds-safety core (SPEC §4.2a):
/// - the template's TREE + use-site structure (incl. #25 per-`@N` overrides) is
///   cloned verbatim (it is in the template-id);
/// - the per-`@N` `path_decl` is built FRESH from the supplied keys' origins
///   (`Shared` when all equal, else `Divergent`) — the template's CARRIED
///   `path_decl` is NEVER read here (the C1 invariant: a carried/stale origin
///   can never reach `compute_wallet_policy_id`/derivation);
/// - the keys/fingerprints are injected into the TLV.
///
/// The id (`compute_wallet_policy_id`) and the watch-only descriptor/addresses
/// (`to_miniscript_descriptor_multipath`) are then computed on the returned
/// descriptor — both reading the SAME fresh assembly.
pub fn build_keyed_template_descriptor(
    keyless_template: &Descriptor,
    slots: &[TemplateSlotKey],
) -> Result<Descriptor, ToolkitError> {
    let n = keyless_template.n as usize;
    if slots.len() != n {
        return Err(ToolkitError::DescriptorParse(format!(
            "build_keyed_template_descriptor: template n={n} but {} slots supplied",
            slots.len()
        )));
    }
    let origin_paths: Vec<OriginPath> = slots.iter().map(|s| s.origin.clone()).collect();
    let all_same = origin_paths.windows(2).all(|w| w[0] == w[1]);
    let path_decl_paths = if all_same || n == 1 {
        PathDeclPaths::Shared(origin_paths[0].clone())
    } else {
        PathDeclPaths::Divergent(origin_paths)
    };
    let fingerprints: Vec<(u8, [u8; 4])> = slots
        .iter()
        .enumerate()
        .map(|(i, s)| (i as u8, s.fingerprint))
        .collect();
    let pubkeys: Vec<(u8, md_codec::AccountKey)> = slots
        .iter()
        .enumerate()
        .map(|(i, s)| (i as u8, s.key))
        .collect();
    Ok(Descriptor {
        n: n as u8,
        path_decl: PathDecl {
            n: n as u8,
            paths: path_decl_paths,
        },
        use_site_path: keyless_template.use_site_path.clone(),
        tree: keyless_template.tree.clone(),
        tlv: TlvSection {
            use_site_path_overrides: keyless_template.tlv.use_site_path_overrides.clone(),
            fingerprints: Some(fingerprints),
            pubkeys: Some(pubkeys),
            origin_path_overrides: keyless_template.tlv.origin_path_overrides.clone(),
            unknown: keyless_template.tlv.unknown.clone(),
        },
    })
}

/// True iff `tree` is a `sortedmulti`/`sortedmulti_a` (order-INDEPENDENT) wallet
/// — any `@N`→key assignment yields the same wallet, so the loud order-dependent
/// warning is softened. Walks `wsh(...)`/`sh(...)`/`tr(IK, ...)` wrappers to the
/// inner leaf. A cosigner key as the INTERNAL key of `tr` has a place of its own:
/// another key there is another wallet (`sorted_leaf_trunk`). A `SortedMulti` in
/// a COMBINATOR (not a sole multisig leaf) is NOT order-independent overall —
/// but such a shape does not render (refused at admission), so it never reaches
/// the warning.
pub(crate) fn is_order_independent_shape(tree: &md_codec::tree::Node) -> bool {
    use md_codec::tag::Tag;
    use md_codec::tree::{Body, InternalKey};
    match (&tree.tag, &tree.body) {
        (Tag::SortedMulti, _) | (Tag::SortedMultiA, _) => true,
        (_, Body::Children(children)) if children.len() == 1 => {
            is_order_independent_shape(&children[0])
        }
        (
            Tag::Tr,
            Body::Tr {
                internal_key: InternalKey::NumsPoint | InternalKey::LianaUnspendable,
                tree: Some(t),
            },
        ) => is_order_independent_shape(t),
        _ => false,
    }
}

/// Whether the leaf of a multisig policy is `multi` or `multi_a`, so that the
/// order of the keys is part of the wallet.
pub(crate) fn has_unsorted_multi(tree: &md_codec::tree::Node) -> bool {
    use md_codec::tag::Tag;
    use md_codec::tree::Body;
    match (&tree.tag, &tree.body) {
        (Tag::Multi | Tag::MultiA, _) => true,
        (_, Body::Children(children)) if children.len() == 1 => has_unsorted_multi(&children[0]),
        (
            Tag::Tr,
            Body::Tr {
                tree: Some(leaf), ..
            },
        ) => has_unsorted_multi(leaf),
        _ => false,
    }
}

/// `is_order_independent_shape`, and every key at the same use-site: with
/// `sortedmulti(2,@0/<0;1>/*,@1/<2;3>/*)` another placement is another wallet.
pub(crate) fn is_order_independent(d: &Descriptor) -> bool {
    d.tlv.use_site_path_overrides.is_none() && is_order_independent_shape(&d.tree)
}

/// The slot of the internal key of `tr(@t, sortedmulti_a(…))`: the wallet is
/// fixed by WHICH key sits at `@t`, and the order of the others does not matter.
/// `None` for every other tree.
pub(crate) fn sorted_leaf_trunk(tree: &md_codec::tree::Node) -> Option<usize> {
    use md_codec::tree::{Body, InternalKey};
    match &tree.body {
        Body::Tr {
            internal_key: InternalKey::Slot(t),
            tree: Some(leaf),
        } if is_order_independent_shape(leaf) => Some(usize::from(*t)),
        _ => None,
    }
}

/// The descriptor's template text (`wpkh(@0/<0;1>/*)`), for a refusal.
pub(crate) fn script_text(d: &Descriptor) -> String {
    md_codec::descriptor_to_template(d).unwrap_or_else(|_| "this descriptor shape".to_string())
}

/// #28 phase 1 — map a canonical single-sig descriptor TREE to its
/// `CliTemplate` (the type the keyless template encodes). Returns the type only
/// for the four single-sig template shapes — `pkh(@0)` → bip44, `sh(wpkh(@0))`
/// → bip49, `wpkh(@0)` → bip84, `tr(@0)` key-path (no TapTree) → bip86 (NOT the
/// inverse of `script_type_from_template`).
///
/// `canonical_origin(&tree).is_some()` is NECESSARY-BUT-NOT-SUFFICIENT for
/// template-admissibility (it also admits multisig wrappers); THIS function is
/// the single-sig gate. Everything else (multisig, taproot-with-tree, bare wsh,
/// …) returns `None` — exactly the shapes `--md1-form=template` refuses at emit,
/// so this never has to invent a type for a non-template md1.
pub fn cli_template_from_tree(tree: &md_codec::tree::Node) -> Option<CliTemplate> {
    use md_codec::tag::Tag;
    use md_codec::tree::Body;
    match (&tree.tag, &tree.body) {
        (Tag::Pkh, Body::KeyArg { .. }) => Some(CliTemplate::Bip44),
        (Tag::Sh, Body::Children(c))
            if matches!(
                c.as_slice(),
                [md_codec::tree::Node {
                    tag: Tag::Wpkh,
                    body: Body::KeyArg { .. },
                }]
            ) =>
        {
            Some(CliTemplate::Bip49)
        }
        (Tag::Wpkh, Body::KeyArg { .. }) => Some(CliTemplate::Bip84),
        (
            Tag::Tr,
            Body::Tr {
                tree: None,
                internal_key: md_codec::tree::InternalKey::Slot(0),
            },
        ) => Some(CliTemplate::Bip86),
        _ => None,
    }
}

/// Synthesize a full-mode bundle (entropy known).
/// SPEC §4.4-§4.7. Test-only helper after v0.4.2 Phase M.
#[cfg(test)]
pub fn synthesize_full(
    entropy: &[u8],
    fingerprint: Fingerprint,
    xpub: Xpub,
    template: CliTemplate,
    network: CliNetwork,
    account: u32,
) -> Result<Bundle, ToolkitError> {
    let ms1 = ms_codec::encode(
        ms_codec::Tag::ENTR,
        &ms_codec::Payload::Entr(entropy.to_vec()),
    )
    .map_err(ToolkitError::from)?;

    let descriptor = build_descriptor(template, network, &xpub, fingerprint, account);

    let md1 = md_codec::chunk::split(&descriptor).map_err(ToolkitError::from)?;

    let path = template.derivation_path(network, account);
    let card = mk_codec::KeyCard::new(
        CardTie::Wallet.of(&descriptor)?,
        Some(fingerprint),
        mk1_origin_path(&xpub, &path),
        xpub,
    );
    let mk1 = mk_codec::encode(&card).map_err(ToolkitError::from)?;

    debug_assert!(descriptor.is_wallet_policy());

    Ok(Bundle {
        ms1: vec![ms1],
        mk1: MkField::Single(mk1),
        md1,
    })
}

/// Synthesize a watch-only bundle (no entropy known; ms1 omitted).
/// SPEC §4 watch-only path. Test-only helper after v0.4.2 Phase M.
#[cfg(test)]
pub fn synthesize_watch_only(
    fingerprint: Fingerprint,
    xpub: Xpub,
    template: CliTemplate,
    network: CliNetwork,
    account: u32,
) -> Result<Bundle, ToolkitError> {
    let descriptor = build_descriptor(template, network, &xpub, fingerprint, account);

    let md1 = md_codec::chunk::split(&descriptor).map_err(ToolkitError::from)?;

    let path = template.derivation_path(network, account);
    let card = mk_codec::KeyCard::new(
        CardTie::Wallet.of(&descriptor)?,
        Some(fingerprint),
        mk1_origin_path(&xpub, &path),
        xpub,
    );
    let mk1 = mk_codec::encode(&card).map_err(ToolkitError::from)?;

    debug_assert!(descriptor.is_wallet_policy());

    // SPEC §5.8: single-sig watch-only ms1 = [""] (length-N invariant; empty-string sentinel).
    Ok(Bundle {
        ms1: vec![String::new()],
        mk1: MkField::Single(mk1),
        md1,
    })
}

// v0.4.3 Phase N: CosignerKeyInfo retired; sole binding type is ResolvedSlot
// (defined below). Type alias retained for source-compat across the binding
// layer; new code should construct ResolvedSlot directly.
//
// Legacy descriptor-mode bindings populated
// `entropy: Some(...)` for slot @0 if --phrase supplied; `entropy: None` for
// all @1+ slots (cosigner triples are watch-only by definition).
pub type CosignerKeyInfo = ResolvedSlot;

/// A wallet with a hardened step after a key gets no cards (SPEC_mk1_optional_wallet_tie B4): the
/// addresses cannot be worked out from the public keys, so nobody could compare one. Reading a
/// card that exists does not come here.
pub(crate) fn refuse_hardened_step(d: &Descriptor) -> Result<(), ToolkitError> {
    if md_codec::to_miniscript::has_hardened_use_site(d) {
        return Err(ToolkitError::BadInput(NO_CARDS_HARDENED_STEP.into()));
    }
    Ok(())
}

/// The same for the text that `bundle` is given, before it is parsed: the parser refuses some of
/// these wallets in words of its own (`/<0h;1h>/*`, `/0/*h`), as every command that reads does. A
/// fixed hardened step after `@N` is left to it: `@0/48'/0'/0'/2'/<0;1>/*` is an origin in the
/// wrong place, not such a wallet.
pub(crate) fn refuse_hardened_step_text(descriptor: &str) -> Result<(), ToolkitError> {
    static STEP: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let step = STEP.get_or_init(|| {
        regex::Regex::new(
            r"(?x)
            @\d+ [^,(){}]* (?: <(?:\d+;)*\d+['h](?:;\d+['h]?)*> | \*['h] )
            | [a-zA-Z](?:pub|prv)[1-9A-HJ-NP-Za-km-z]+ / [0-9/<>;*'h]* [0-9*]['h]",
        )
        .expect("static regex compiles")
    });
    if step.is_match(descriptor) {
        return Err(ToolkitError::BadInput(NO_CARDS_HARDENED_STEP.into()));
    }
    Ok(())
}

pub(crate) const NO_CARDS_HARDENED_STEP: &str = "no cards made: this wallet has a hardened step \
    after a key (as in /*h), so its addresses cannot be worked out from the public keys that \
    cards hold, and nobody could compare one. Keep its seeds and its descriptor text; to use \
    cards, make a wallet whose keys end in /<0;1>/*";

/// md-codec's new-card checks (`md_codec::authoring::validate`: a key on the card with no
/// origin path, a policy that fails the miniscript type check), run on a probe copy of `d`.
/// `bundle` also backs up wallets that already hold funds, so a consensus-masked `older()`
/// (SPEC_older_timelock_advisory §2) stays advisory-only (architect-md-authoring-adopt-1215):
/// the probe rewrites it to a 1-unit lock of the same unit, which types the same, so every
/// other check still runs. The card is written from `d`, never the probe. `sortedmulti()`
/// inside a combinator was minted with an advisory too; it restores in no tool, so it is
/// refused here first, with its own text (review-md-116-s1, ruling 3).
/// md-codec's own refusals are bad input, exit 2, with md-codec's text; a wire or
/// descriptor error keeps its ordinary md-codec routing.
fn authoring_check(d: &Descriptor) -> Result<(), ToolkitError> {
    use md_codec::tag::Tag;
    use md_codec::tree::{Body, Node};
    fn probe_node(n: &mut Node) {
        if let (Tag::Older, Body::Timelock(v)) = (n.tag, &mut n.body) {
            if crate::timelock_advisory::older_consensus_masked(*v).is_some() {
                *v = (*v & 0x0040_0000) | 1;
            }
        }
        match &mut n.body {
            Body::Children(c) | Body::Variable { children: c, .. } => {
                for child in c.iter_mut() {
                    probe_node(child);
                }
            }
            Body::Tr { tree: Some(t), .. } => probe_node(t),
            _ => {}
        }
    }
    nested_sortedmulti_check(d)?;
    let mut probe = d.clone();
    probe_node(&mut probe.tree);
    md_codec::authoring::validate(&probe).map_err(|e| match e {
        md_codec::authoring::AuthoringError::Codec(e) => ToolkitError::from(e),
        other => ToolkitError::BadInput(other.to_string()),
    })
}

/// `sortedmulti()` inside another fragment, refused for a new card of either form.
fn nested_sortedmulti_check(d: &Descriptor) -> Result<(), ToolkitError> {
    if crate::unrestorable_advisory::tree_has_sortedmulti_in_combinator(&d.tree) {
        return Err(ToolkitError::BadInput(
            "sortedmulti() is valid only as the sole child of sh() or wsh() (BIP-383, BIP-388); \
             here it is inside another fragment. Bitcoin Core refuses such a descriptor, and no \
             restore command here can rebuild a wallet from a card of it, so no card was made. \
             For a new wallet, write multi() with the keys in a fixed order: that is a different \
             wallet with different addresses. If this wallet already holds coins, keep the full \
             descriptor text and every seed."
                .to_string(),
        ));
    }
    Ok(())
}

/// BIP-388: where one key is used at `<M;N>` and at `<P;Q>`, the two sets must be disjoint;
/// its invalid example is `<0;1>` with `<1;2>`. A step in both gives one public key twice, in
/// one script or in two. Where the whole use-site is the same, or one key was made from the
/// other, md-codec refuses it (`validate_no_duplicate_key_slots`).
///
/// Only paths with the same wildcard are held against each other: `/0/*` and `/0/*h` give
/// different keys. A path with no multipath has no set, and the rule says nothing of it.
fn overlapping_multipath_check(d: &Descriptor) -> Result<(), ToolkitError> {
    // A descriptor that does not expand is refused by the check that owns the reason.
    let Ok(slots) = md_codec::canonicalize::expand_per_at_n(d) else {
        return Ok(());
    };
    for (i, a) in slots.iter().enumerate() {
        for b in &slots[i + 1..] {
            let (pa, pb) = (&a.use_site_path, &b.use_site_path);
            let (Some(ma), Some(mb)) = (&pa.multipath, &pb.multipath) else {
                continue;
            };
            if a.xpub.is_none()
                || a.xpub.map(|k| k.key) != b.xpub.map(|k| k.key)
                || pa == pb
                || pa.wildcard_hardened != pb.wildcard_hardened
            {
                continue;
            }
            let shared: Vec<String> = ma
                .iter()
                .filter(|s| mb.contains(s))
                .map(|s| format!("{}{}", s.value, if s.hardened { "'" } else { "" }))
                .collect();
            if shared.is_empty() {
                continue;
            }
            return Err(ToolkitError::BadInput(format!(
                "slots @{} and @{} hold the same key and share {} {} of their multipaths, so one \
                 public key would be used twice in this wallet. BIP-388 allows a repeated key only \
                 with multipaths that have no step in common, such as <0;1> and <2;3>. Give each \
                 slot its own key.",
                a.idx,
                b.idx,
                if shared.len() == 1 { "step" } else { "steps" },
                shared.join(" and "),
            )));
        }
    }
    Ok(())
}

/// The rules between the keys of a wallet's slots, for every card form and use: md-codec's
/// refusals of two keys at one origin and of one key in two slots at one use-site, and
/// `overlapping_multipath_check`. A template card (`--md1-form template`) shows no key, so it
/// cannot show a broken rule either: run this on the keyed descriptor, before its keys go.
fn key_slot_check(d: &Descriptor) -> Result<(), ToolkitError> {
    use md_codec::validate;
    validate::validate_origin_key_consistency(d)?;
    // First the check that names the shared steps: md-codec refuses those too.
    overlapping_multipath_check(d)?;
    validate::validate_no_duplicate_key_slots(d)?;
    Ok(())
}

/// What a wallet must keep, beside `key_slot_check`, before `verify-bundle` compares cards with
/// it: md-codec's refusals of a wrong Liana unspendable shape and of a key with no origin path.
/// Cards that match a wallet that breaks one match a wallet that is not what it says, so the
/// answer is never ok.
///
/// Two rules of `authoring_check` are left out, because neither changes what the comparison
/// says: the miniscript type check and `sortedmulti()` inside a combinator. A card with such a
/// tree can be in hand, and whether it is a card of this descriptor has an answer. (Its
/// timelock rules refuse nothing: it rewrites every `older()` they would refuse.)
///
/// Run on `d` itself, so a refusal names the slots as the descriptor numbers them.
fn compare_check(d: &Descriptor) -> Result<(), ToolkitError> {
    use md_codec::validate;
    validate::validate_unspendable_shape(d)?;
    for (idx, _) in d.tlv.pubkeys.as_deref().unwrap_or_default() {
        if validate::recorded_origin(d, *idx).is_none() {
            return Err(ToolkitError::BadInput(
                md_codec::authoring::AuthoringError::MissingOrigin(*idx).to_string(),
            ));
        }
    }
    Ok(())
}

/// Produce a `Bundle` from a pre-parsed `md_codec::Descriptor` + per-`@N`
/// cosigner key info. Dispatches to single-card mk1 (n=1) or n-card mk1 (n≥2)
/// per SPEC §4.10. Annotation cross-checks + BIP-388 distinctness enforcement
/// run inside `descriptor_mode_run` (cmd/bundle.rs).
///
/// Per SPEC §5.8 emission rule (v0.21.0): `ms1[i]` is populated independently
/// from `cosigners[i].entropy` for every slot. Watch-only slots (`entropy:
/// None`) get the `""` sentinel.
pub fn synthesize_descriptor(
    descriptor: &Descriptor,
    cosigners: &[CosignerKeyInfo],
    privacy_preserving: bool,
    run_language: bip39::Language,
    md1_form: Md1Form,
    card_tie: CardTie,
) -> Result<Bundle, ToolkitError> {
    synthesize_descriptor_for(
        descriptor,
        cosigners,
        privacy_preserving,
        run_language,
        md1_form,
        card_tie,
        CardUse::Mint,
    )
}

/// [`synthesize_descriptor`] for the envelope of `import-wallet`, which states the wallet as its
/// file has it.
pub(crate) fn synthesize_descriptor_as_read(
    descriptor: &Descriptor,
    cosigners: &[CosignerKeyInfo],
) -> Result<Bundle, ToolkitError> {
    synthesize_descriptor_for(
        descriptor,
        cosigners,
        false,
        bip39::Language::English,
        Md1Form::Policy,
        CardTie::WalletIfAny,
        CardUse::Read,
    )
}

/// No new plate of `wallet_export::is_sh_miniscript`, here on the tree of the card.
fn refuse_sh_miniscript(descriptor: &Descriptor) -> Result<(), ToolkitError> {
    use md_codec::tag::Tag;
    use md_codec::tree::Body;
    let (Tag::Sh, Body::Children(inner)) = (descriptor.tree.tag, &descriptor.tree.body) else {
        return Ok(());
    };
    let read_by_core = match (inner[0].tag, &inner[0].body) {
        (Tag::Check, Body::Children(key)) => matches!(key[0].tag, Tag::PkK | Tag::PkH),
        (tag, _) => matches!(
            tag,
            Tag::Wsh | Tag::Wpkh | Tag::Multi | Tag::SortedMulti | Tag::PkK | Tag::PkH | Tag::Pkh
        ),
    };
    if read_by_core {
        return Ok(());
    }
    Err(ToolkitError::BadInput(format!(
        "{}, so no cards are made. For a new wallet use wsh() or sh(wsh()). For one that holds \
         coins keep its descriptor: `mnemonic export-wallet --format descriptor --descriptor \
         'DESCRIPTOR' --network NETWORK` writes it.",
        crate::wallet_export::SH_MINISCRIPT
    )))
}

/// What the cards are for: new ones to engrave, the wallet of a file as it reads, or the expected
/// copy of a backup that exists.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CardUse {
    Mint,
    Read,
    Compare,
}

/// The cards a policy-form backup of this wallet should hold, for `verify-bundle`. Refuses a
/// wallet that breaks a funds rule (`compare_check`). Never engrave these: the miniscript type
/// check does not run. The key cards name no wallet: `verify-bundle` compares their keys, and what
/// the holder's cards name by `wallet_tie::bundle_rows`.
pub fn expected_descriptor_bundle(
    descriptor: &Descriptor,
    cosigners: &[CosignerKeyInfo],
    privacy_preserving: bool,
    run_language: bip39::Language,
) -> Result<Bundle, ToolkitError> {
    synthesize_descriptor_for(
        descriptor,
        cosigners,
        privacy_preserving,
        run_language,
        Md1Form::Policy,
        CardTie::None,
        CardUse::Compare,
    )
}

fn synthesize_descriptor_for(
    descriptor: &Descriptor,
    cosigners: &[CosignerKeyInfo],
    privacy_preserving: bool,
    run_language: bip39::Language,
    md1_form: Md1Form,
    card_tie: CardTie,
    card_use: CardUse,
) -> Result<Bundle, ToolkitError> {
    if card_use != CardUse::Compare {
        refuse_hardened_step(descriptor)?;
    }
    let n = descriptor.n as usize;
    if cosigners.len() != n {
        return Err(ToolkitError::DescriptorParse(format!(
            "synthesize_descriptor: descriptor n={n} but {} cosigner key triples provided",
            cosigners.len()
        )));
    }
    key_slot_check(descriptor)?;
    if card_use == CardUse::Mint {
        refuse_sh_miniscript(descriptor)?;
    }
    // Every road to a card, and to the copy that `verify-bundle` compares with, passes here.
    // `import-wallet` shows what the file says and warns (`master_fingerprint::slot_fault`).
    if card_use != CardUse::Read {
        for (i, c) in cosigners.iter().enumerate() {
            crate::master_fingerprint::check_slot(i, &c.xpub, c.fingerprint, &c.path)?;
        }
    }

    // #28 phase 1 — keyless single-sig template form. The four descriptor
    // mutations (SPEC §4.2) produce a byte-shareable, account-agnostic md1; the
    // key cards name the wallet, not the template.
    if md1_form.is_template() {
        let fingerprints = md1_form == Md1Form::TemplateWithFingerprints;
        if fingerprints && privacy_preserving {
            return Err(ToolkitError::BadInput(
                "--md1-form=template-with-fingerprints writes master fingerprints on the md1 card and --privacy-preserving leaves them out: give one of the two".into(),
            ));
        }
        if fingerprints && n < 2 {
            return Err(ToolkitError::BadInput(
                "--md1-form=template-with-fingerprints is for a wallet with two or more keys; for one key use --md1-form=template".into(),
            ));
        }
        if fingerprints
            && descriptor
                .tlv
                .fingerprints
                .iter()
                .flatten()
                .all(|(_, fp)| *fp == [0; 4])
        {
            return Err(ToolkitError::BadInput(
                "--md1-form=template-with-fingerprints needs the master fingerprint of at least one key, and none was given".into(),
            ));
        }
        return synthesize_template_descriptor(
            descriptor,
            cosigners,
            privacy_preserving,
            fingerprints,
            run_language,
            card_tie,
        );
    }

    let md1 = match card_use {
        CardUse::Mint | CardUse::Read => {
            authoring_check(descriptor)?;
            md_codec::chunk::split(descriptor)
        }
        CardUse::Compare => {
            compare_check(descriptor)?;
            md_codec::chunk::split_unadmitted(descriptor)
        }
    }
    .map_err(ToolkitError::from)?;

    let mk1 = key_cards(cosigners, &card_tie.of(descriptor)?, privacy_preserving)?;

    // SPEC §5.8 emission rule: ms1[i] is populated per-slot from
    // cosigners[i].entropy. Watch-only slots → "" sentinel. Mirrors
    // synthesize_unified:710-723 — same rule across all bundle modes.
    // ms mnem Phase 3 Step 5: emit mnem for non-English slot sources.
    // slot.language: Some(lang) = import-json mnem source (wins via unwrap_or);
    //                None = descriptor-@N phrase/entropy → fall back to run_language.
    // This is symmetric with synthesize_unified's `s.language.unwrap_or(run_language)`.
    let mut ms1: MsField = Vec::with_capacity(n);
    for c in cosigners {
        match &c.entropy {
            Some(e) => {
                let emit_lang = c.language.unwrap_or(run_language);
                let payload = if emit_lang == bip39::Language::English {
                    ms_codec::Payload::Entr((**e).clone())
                } else {
                    ms_codec::Payload::Mnem {
                        language: crate::language::bip39_to_wire_code(emit_lang),
                        entropy: (**e).clone(),
                    }
                };
                ms1.push(
                    ms_codec::encode(ms_codec::Tag::ENTR, &payload).map_err(ToolkitError::from)?,
                );
            }
            None => ms1.push(String::new()),
        }
    }

    debug_assert!(descriptor.is_wallet_policy());

    Ok(Bundle { ms1, mk1, md1 })
}

/// Synthesize a watch-only multisig bundle from cosigner xpubs.
/// SPEC §4.1, §4.3, §4.5 multisig, §4.6 multisig.
#[allow(clippy::too_many_arguments)]
#[cfg(test)]
pub fn synthesize_multisig_watch_only(
    cosigners: &[CosignerSpec],
    network: CliNetwork,
    template: CliTemplate,
    threshold: u8,
    account: u32,
    path_family: MultisigPathFamily,
    privacy_preserving: bool,
) -> Result<Bundle, ToolkitError> {
    let cosigner_count = cosigners.len();

    // 1. Validate config.
    if cosigner_count == 0 || cosigner_count > 16 {
        return Err(ToolkitError::MultisigConfig {
            message: format!("cosigner_count {} out of range 1..=16", cosigner_count),
        });
    }
    if threshold == 0 || threshold as usize > cosigner_count {
        return Err(ToolkitError::MultisigConfig {
            message: format!(
                "threshold {} out of range 1..={} (cosigner_count)",
                threshold, cosigner_count
            ),
        });
    }
    if !template.is_multisig() {
        return Err(ToolkitError::MultisigConfig {
            message: format!(
                "template {} is single-sig; multisig synthesis requires a multisig template",
                template.human_name()
            ),
        });
    }

    // 2. SPEC §4.3 per-cosigner network/xpub cross-check.
    for (i, c) in cosigners.iter().enumerate() {
        // A key of the other network is a network mismatch: exit 8 (spec §3
        // test 3), as the network rule gives. The rule refuses first; this
        // is the backstop, with the text this check always had.
        if c.xpub.network != network.network_kind() {
            return Err(ToolkitError::Refused(format!(
                "--cosigner[{i}]: xpub network {:?} does not match --network {}",
                c.xpub.network,
                network.human_name()
            )));
        }
    }

    // 3. Per-cosigner path resolution (default to family).
    let script_type = template.bip48_script_type().unwrap_or(0);
    let default_path_str = path_family.default_origin_path(network, account, script_type);
    let default_path = DerivationPath::from_str(&default_path_str).map_err(|e| {
        ToolkitError::BadInput(format!("default path parse {}: {}", default_path_str, e))
    })?;

    let mut paths: Vec<DerivationPath> = Vec::with_capacity(cosigner_count);
    for c in cosigners {
        paths.push(c.path.clone().unwrap_or_else(|| default_path.clone()));
    }

    // 4. (Removed v0.37.10) The former SPEC §4.5 path/xpub depth-consistency reject
    //    is superseded by `mk1_origin_path`, which makes every mk1 card's origin_path
    //    round-trip its xpub by construction (the descriptor path and the xpub may
    //    legitimately differ in depth — account xpub + BIP-48 leaf path, etc.).
    //    md1's path_decl still carries the full descriptor origin below.

    // 5. Determine PathDeclPaths variant.
    let origin_paths: Vec<OriginPath> = paths.iter().map(derivation_path_to_origin_path).collect();
    let all_same = origin_paths.windows(2).all(|w| w[0] == w[1]);
    let path_decl_paths = if all_same {
        PathDeclPaths::Shared(origin_paths[0].clone())
    } else {
        PathDeclPaths::Divergent(origin_paths)
    };

    // 6. Build descriptor.
    let tree = template.wrapper_node(threshold, cosigner_count);
    let fingerprints: Vec<(u8, [u8; 4])> = cosigners
        .iter()
        .enumerate()
        .map(|(i, c)| (i as u8, c.master_fingerprint.to_bytes()))
        .collect();
    let pubkeys: Vec<(u8, md_codec::AccountKey)> = cosigners
        .iter()
        .enumerate()
        .map(|(i, c)| (i as u8, md_codec::AccountKey::from_xpub(&c.xpub)))
        .collect();

    let descriptor = Descriptor {
        n: cosigner_count as u8,
        path_decl: PathDecl {
            n: cosigner_count as u8,
            paths: path_decl_paths,
        },
        use_site_path: UseSitePath::standard_multipath(),
        tree,
        tlv: TlvSection {
            use_site_path_overrides: None,
            fingerprints: Some(fingerprints),
            pubkeys: Some(pubkeys),
            origin_path_overrides: None,
            unknown: Vec::new(),
        },
    };

    // 7. The wallet's tie.
    let ties = CardTie::Wallet.of(&descriptor)?;

    // 8. Per-cosigner KeyCards + mk1.
    let mut per_cosigner: Vec<Vec<String>> = Vec::with_capacity(cosigner_count);
    for (i, c) in cosigners.iter().enumerate() {
        let card = mk_codec::KeyCard::new(
            ties.clone(),
            if privacy_preserving {
                None
            } else {
                Some(c.master_fingerprint)
            },
            mk1_origin_path(&c.xpub, &paths[i]),
            c.xpub,
        );
        debug_assert!(descriptor.is_wallet_policy());
        let chunks = mk_codec::encode(&card).map_err(ToolkitError::from)?;
        per_cosigner.push(chunks);
    }

    // 9. md1.
    let md1 = md_codec::chunk::split(&descriptor).map_err(ToolkitError::from)?;

    // SPEC §5.8: pure watch-only multisig ms1 = ["", "", ...] of length N.
    let cosigner_count = cosigners.len();
    Ok(Bundle {
        ms1: vec![String::new(); cosigner_count],
        mk1: MkField::Multi(per_cosigner),
        md1,
    })
}

/// v0.4.1 Phase H.3 — per-slot post-binding shape for multi-source / hybrid
/// multisig synthesis. Carries entropy iff the slot is secret-bearing.
///
/// The origin annotation is derived on demand from the typed `fingerprint` +
/// `path` via `origin_path_bare()` / `bracketed_origin()` (v0.37.9 — the
/// formerly-stored `path_raw: String` was a denormalized, overloaded cache;
/// see `design/SPEC_path_raw_bracketed_bare_unification.md`). Distinctness
/// (SPEC §4.11.b, v0.5 reversal) compares the typed `path`.
#[derive(Debug, Clone)]
pub struct ResolvedSlot {
    pub xpub: Xpub,
    pub fingerprint: Fingerprint,
    pub path: DerivationPath,
    /// Some(entropy_bytes) for secret-bearing slots; None for watch-only.
    ///
    /// v0.10.1: migrated from `Option<Vec<u8>>` to `Option<Zeroizing<Vec<u8>>>`
    /// so the entropy buffer scrubs on Drop without a hand-rolled `impl Drop`.
    /// Field-declaration order is preserved (`entropy` BEFORE `_entropy_pin`);
    /// RFC 1857 drop order: Zeroizing fires zeroize → Vec dealloc → then the
    /// sibling `_entropy_pin` munlocks (Cycle B Phase 3a invariant).
    pub entropy: Option<zeroize::Zeroizing<Vec<u8>>>,
    /// v0.8.2 SPEC §5.1 — optional depth-0 master xpub supplied via
    /// `@N.master_xpub=<base58>`. Consumed by `--format coldcard` singlesig
    /// emitter to populate the top-level `xpub` field. `None` for every
    /// resolution arm except `{Xpub, MasterXpub, ...}` where the user
    /// supplied the subkey. Other emitters silently ignore.
    pub master_xpub: Option<Xpub>,
    /// ms mnem Phase 3 — per-card wire language for derivation.
    ///
    /// `Some(lang)` = this slot's source was a `mnem` ms1 card whose wire
    /// language OVERRIDES the run-level `--language`. `None` = defer to the
    /// run `--language` / English default.
    ///
    /// Resolution everywhere: `slot.language.unwrap_or_else(|| args.language().into())`.
    ///
    /// Populated at the `bundle --import-json` mnem-decode arm AND (v0.41.0)
    /// at the three `--slot @N.ms1=` Ms1 arms (template `resolve_slots`,
    /// `bundle_run_unified_descriptor`, `verify_bundle` descriptor loop), where
    /// a `mnem` ms1 card's wire language flows through `slot_ms1::resolve_ms1_slot`
    /// → `emit_language`. All other slot sources (foreign-wallet parsers,
    /// descriptor-concrete, hex/phrase/seedqr/entr `resolve_slots`) set
    /// `language: None`.
    pub language: Option<bip39::Language>,
    /// Cycle B Phase 3a Path B-lite — sibling pin for the `entropy` heap
    /// buffer's pages. `Some(Rc::new(pin_pages_for(&entropy[..])))` when
    /// `entropy` is `Some`; `None` for watch-only slots. Rc preserves the
    /// `derive(Clone)` semantics (cosigner-bridging clones at
    /// `cmd/bundle.rs:1062-1073` share the pin via Rc refcount; the final
    /// clone's drop fires munlock exactly once). Declared LAST so that on
    /// Drop, `entropy` field drops first: Zeroizing::drop scrubs the inner
    /// Vec then deallocs (v0.10.1 — closes the Cycle A bytes-may-persist
    /// gap), then `_entropy_pin` Rc final-drops and munlocks.
    pub _entropy_pin: Option<Rc<PinnedPageRange>>,
}

impl ResolvedSlot {
    #[allow(dead_code)] // tk-5 sweep 2026-12-01: no production reader; not in the delete list
    pub fn is_secret_bearing(&self) -> bool {
        self.entropy.is_some()
    }

    /// Bare BIP-32 derivation path in `m/...` form, or `""` for the
    /// pathless/degenerate slot (`path == DerivationPath::default()`, e.g. the
    /// `--slot @N.wif=` slot at `cmd/bundle.rs:674`).
    ///
    /// This is the single rendering chokepoint for the bare origin-path form
    /// that emit consumers need (the former bare-convention reads of the
    /// deleted `path_raw` field). The `""` return reproduces the old
    /// `path_raw.is_empty()` sentinel that the JSON/wallet-file consumers
    /// branch on (`DerivationPath::default().to_string()` is `""` in
    /// `bitcoin` 0.32, so a default path maps to the absent-path sentinel).
    /// See `design/SPEC_path_raw_bracketed_bare_unification.md` §3.
    pub fn origin_path_bare(&self) -> String {
        if self.path == DerivationPath::default() {
            String::new()
        } else {
            format!("m/{}", self.path)
        }
    }

    /// The slot's origin path in `m/...` form, `m` for the master node. This is
    /// the path the caller derived at (or typed); wallet-file emitters use it
    /// and never a template default (bug hunt 2026-11-25 review r1 I3, owner's
    /// ruling on toolkit#2).
    pub fn origin_path_m(&self) -> String {
        if self.path == DerivationPath::default() {
            "m".to_string()
        } else {
            format!("m/{}", self.path)
        }
    }

    /// BIP-380 bracketed origin annotation `[fp/comps]` (lowercase fingerprint,
    /// no `m/` inside), or `[fp]` for the pathless/degenerate slot. Rebuilt from
    /// the typed `fingerprint` + `path`; reproduces every former bracketed
    /// `path_raw` producer byte-for-byte for path-sensitive consumers
    /// (`DerivationPath` Display writes `/`-joined hardened-`'` components with
    /// no leading `m`/`/`). For descriptor-key construction.
    /// See `design/SPEC_path_raw_bracketed_bare_unification.md` §3.
    pub fn bracketed_origin(&self) -> String {
        let fp = self.fingerprint.to_string().to_lowercase();
        if self.path == DerivationPath::default() {
            format!("[{fp}]")
        } else {
            format!("[{fp}/{}]", self.path)
        }
    }
}

/// v0.4.1 Phase H.3+H.4 — synthesize a multi-source or hybrid multisig bundle.
/// Each slot may be secret-bearing (with entropy) OR watch-only (no entropy).
/// Per SPEC §5.8 the resulting `Bundle.ms1` is dense Vec of length N with
/// empty-string sentinels for watch-only slots.
///
/// Used by `bundle_run_unified` for `BundleMode::MultisigMultiSource` and
/// `BundleMode::MultisigHybrid` dispatch arms. Also handles single-sig under
/// the unified path (N=1; SingleSigFull and SingleSigWatchOnly modes route
/// through the same code path with N=1).
/// ms mnem Phase 3 Step 5: `run_language` is the per-run `--language` /
/// English default used to resolve the emit language for slots whose source
/// is a phrase/entropy (no per-card wire language). Slots whose source was a
/// `mnem` ms1 card carry `slot.language = Some(wire_lang)` which wins over
/// `run_language`. English `run_language` always emits `Entr` (byte-identical
/// to v0.38.4).
#[allow(clippy::too_many_arguments)]
pub fn synthesize_unified(
    slots: &[ResolvedSlot],
    template: CliTemplate,
    threshold: u8,
    network: CliNetwork,
    privacy_preserving: bool,
    run_language: bip39::Language,
    md1_form: Md1Form,
    card_tie: CardTie,
) -> Result<Bundle, ToolkitError> {
    let n = slots.len();
    if n == 0 || n > 16 {
        return Err(ToolkitError::MultisigConfig {
            message: format!("slot count {n} out of range 1..=16"),
        });
    }
    if threshold == 0 || (threshold as usize) > n {
        return Err(ToolkitError::MultisigConfig {
            message: format!("threshold {threshold} out of range 1..={n}"),
        });
    }
    // SPEC §4.3 per-slot network/xpub cross-check.
    for (i, s) in slots.iter().enumerate() {
        // A key of the other network is a network mismatch: exit 8 (spec §3
        // test 3), as the network rule gives. The rule refuses first; this
        // is the backstop, with the text this check always had.
        if s.xpub.network != network.network_kind() {
            return Err(ToolkitError::Refused(format!(
                "--cosigner[{i}]: xpub network {:?} does not match --network {}",
                s.xpub.network,
                network.human_name()
            )));
        }
    }

    // Path family check (single-sig N=1: use template default; multisig: use
    // each slot's path).
    let origin_paths: Vec<OriginPath> = slots
        .iter()
        .map(|s| derivation_path_to_origin_path(&s.path))
        .collect();
    let all_same = origin_paths.windows(2).all(|w| w[0] == w[1]);
    let path_decl_paths = if all_same || n == 1 {
        PathDeclPaths::Shared(origin_paths[0].clone())
    } else {
        PathDeclPaths::Divergent(origin_paths)
    };

    // Build descriptor.
    let tree = template.wrapper_node(threshold, n);
    let fingerprints: Vec<(u8, [u8; 4])> = slots
        .iter()
        .enumerate()
        .map(|(i, s)| (i as u8, s.fingerprint.to_bytes()))
        .collect();
    let pubkeys: Vec<(u8, md_codec::AccountKey)> = slots
        .iter()
        .enumerate()
        .map(|(i, s)| (i as u8, md_codec::AccountKey::from_xpub(&s.xpub)))
        .collect();

    let descriptor = Descriptor {
        n: n as u8,
        path_decl: PathDecl {
            n: n as u8,
            paths: path_decl_paths,
        },
        use_site_path: UseSitePath::standard_multipath(),
        tree,
        tlv: TlvSection {
            use_site_path_overrides: None,
            fingerprints: Some(fingerprints),
            pubkeys: Some(pubkeys),
            origin_path_overrides: None,
            unknown: Vec::new(),
        },
    };

    // The card-emission back-half (policy_id → ms1 → mk1 → md1 → Bundle) is
    // byte-identical to `synthesize_descriptor`, and `slots: &[ResolvedSlot]`
    // IS `&[CosignerKeyInfo]` (`type CosignerKeyInfo = ResolvedSlot`), so
    // delegate — FOLLOWUP `synthesize-descriptor-deduplicate-with-unified`.
    // (`synthesize_descriptor` re-derives policy_id/stub from `descriptor` and
    // its leading `cosigners.len() == descriptor.n` check holds since this fn
    // built `descriptor.n = slots.len()`.)
    synthesize_descriptor(
        &descriptor,
        slots,
        privacy_preserving,
        run_language,
        md1_form,
        card_tie,
    )
}

/// True iff `descriptor` is admissible as a `--md1-form=template` shape. The
/// gate is split by arity so phase-2's broadening does NOT reverse phase-1's
/// deliberate single-sig refusals (the R0 I1 nested-multi-1of1 / bip49 pins):
///
/// A hardened use-site does not come here: `refuse_hardened_step` refused it.
///
///   - **n >= 2 (multisig / general policy, the phase-2 surface):** admit
///     "exactly what `restore` can later reconstruct from xpubs": the shape
///     RENDERS via `to_miniscript_descriptor` (single-path, chain 0). That
///     admits non-taproot multisig/general (`multi`/`sortedmulti`/`thresh`/
///     timelocks/hashlocks/`or_i` branches) and `tr(NUMS, ...)` leaves, and
///     refuses `sortedmulti`-in-a-combinator.
///   - **n == 1 (single-sig):** admit ONLY the four template types —
///     `cli_template_from_tree(tree).is_some()` (pkh/bip44, sh(wpkh)/bip49,
///     wpkh/bip84, tr-keypath/bip86). A degenerate nested-multi/sortedmulti
///     1-of-1 (R0 I1) stays REFUSED and routes to `--md1-form=policy`.
///
/// Refusals → `TemplateFormUnsupportedShape`.
///
/// Note: this runs on the KEYED input `descriptor` (it still carries pubkeys);
/// `to_miniscript_descriptor` expands `@N` over `tlv.pubkeys`, so it must NOT be
/// called on the post-mutation keyless template.
fn template_admissible(descriptor: &Descriptor) -> bool {
    if descriptor.n == 1 {
        // FIX #11 / 11b: a single-sig template completes only at `/<0;1>/*`
        // (restore hard-codes it); any other use-site is refused.
        if descriptor.use_site_path != md_codec::use_site_path::UseSitePath::standard_multipath()
            || descriptor.tlv.use_site_path_overrides.is_some()
        {
            return false;
        }
        // Phase-1 single-sig gate, verbatim: only the canonical-elidable types.
        return cli_template_from_tree(&descriptor.tree).is_some();
    }
    md_codec::to_miniscript::to_miniscript_descriptor(descriptor, 0).is_ok()
}

/// #28 phase 1+2 — emit a keyless TEMPLATE bundle (single-sig, multisig, or
/// general policy).
///
/// Gate (SPEC §3.1): `template_admissible(&descriptor)` — the shape must render
/// (refusing `sortedmulti`-in-combinator). Refusals →
/// `TemplateFormUnsupportedShape`.
///
/// `tr(sortedmulti_a)` used to be named here as refused. It renders since the
/// `ff4732e` miniscript pin, so the gate admits it now; the gate itself did not
/// change, only what `to_miniscript_descriptor` can express.
///
/// Mutations on a `descriptor.clone()` (SPEC §3.2):
///   1. `tlv.pubkeys = None`
///   2. `tlv.fingerprints = None`
///   3. **C1-conditional origin (the load-bearing emit decision):**
///      - `canonical_origin(&tree).is_some()` AND every slot's path equals it
///        → ELIDE to `Shared(empty)` — byte-identical-shareable. EXCEPT bip49
///        `sh(wpkh)`, which keeps its path. Any other path (another account, a
///        test network, BIP-87) stays on the card.
///      - `canonical_origin(&tree).is_none()` (general policy — `wsh(or_i(...))`,
///        `thresh`, timelocks; e.g. degrade2) → KEEP the source per-`@N` origins
///        (`Divergent` when accounts differ). Eliding to empty here makes
///        `md decode` REJECT the wire (`validate_explicit_origin_required` →
///        `MissingExplicitOrigin`) — the C1 regression. The carried origin is
///        decode+display ONLY (origins are re-supplied at completion; the
///        template-id is origin-invariant, so binding is unchanged either way).
///   4. the `is_wallet_policy()` assert that guards the keyed path is NOT
///      asserted (the template is keyless by construction).
///
/// The per-`@N` use-site structure (incl. #25 overrides) is preserved (it is in
/// the template-id). Threshold k / sorted shape / N slots ride along unmutated
/// in `descriptor.tree`.
///
/// The key cards are those of the policy form: one per cosigner, and what they
/// name does not depend on the md1's form (SPEC_mk1_optional_wallet_tie B1). ms1
/// is unchanged (plain codex32 entropy per slot, no id field).
fn synthesize_template_descriptor(
    descriptor: &Descriptor,
    cosigners: &[CosignerKeyInfo],
    privacy_preserving: bool,
    fingerprints: bool,
    run_language: bip39::Language,
    card_tie: CardTie,
) -> Result<Bundle, ToolkitError> {
    // --- Shape-admission gate (SPEC §3.1) -----------------------------------
    // Admit single-sig, non-taproot multisig/general, and `tr(NUMS, ...)`; refuse
    // `sortedmulti`-in-combinator. `template_admissible` runs on the KEYED input
    // (it must render via `to_miniscript_descriptor`, which needs pubkeys) — so
    // it is called BEFORE the keyless mutations below.
    nested_sortedmulti_check(descriptor)?;
    if !template_admissible(descriptor) {
        // A single-key script with no template type is named: the general text
        // below is about shapes it is not.
        if descriptor.n == 1 && cli_template_from_tree(&descriptor.tree).is_none() {
            return Err(ToolkitError::TemplateFormUnsupportedShape {
                message: format!(
                    "--md1-form=template cannot template {}: of single-key scripts it templates \
                     only pkh, wpkh, sh(wpkh) and tr key-path; use --md1-form=policy for a \
                     faithful keyed backup",
                    script_text(descriptor)
                ),
            });
        }
        return Err(ToolkitError::TemplateFormUnsupportedShape {
            message: "--md1-form=template cannot template this descriptor shape: it either \
                 does not render, or it is single-sig with a use-site other than /<0;1>/* (a \
                 single-sig template completes only at /<0;1>/*); use --md1-form=policy for \
                 a faithful keyed backup"
                .into(),
        });
    }

    // --- The mutations (SPEC §3.2) on a clone -------------------------------
    let mut template = descriptor.clone();
    template.tlv.pubkeys = None; // mutation 1

    // mutation 2: left out unless asked for; 00000000 is "not known".
    template.tlv.fingerprints = descriptor
        .tlv
        .fingerprints
        .clone()
        .filter(|_| fingerprints)
        .map(|v| {
            v.into_iter()
                .filter(|(_, fp)| *fp != [0; 4])
                .collect::<Vec<_>>()
        })
        .filter(|v| !v.is_empty());

    // mutation 3 — C1-CONDITIONAL origin handling. The canonical_origin verdict
    // is a whole-tree property (the wrapper shape), so it governs all `@N` at
    // once. A canonical wrapper re-derives the elided origin on decode; a
    // non-canonical wrapper (general policy) needs the explicit origins on the
    // wire or `validate_explicit_origin_required` rejects with
    // `MissingExplicitOrigin` (the C1 regression). When non-canonical we KEEP the
    // source `descriptor.path_decl.paths` verbatim — `parse_descriptor` /
    // `synthesize_unified` already built it (`Shared`/`Divergent`) from the
    // source per-`@N` origins. Origins are re-supplied at completion and the
    // template-id is origin-invariant, so binding is unchanged either way.
    // A canonical wrapper may leave the path off, but only as follows.
    // A path is left off only when EVERY slot's path is the shape's standard
    // one. BIP-49 always keeps it: its card is, byte for byte, the one the
    // SeedHammer writes.
    if let Some(standard) = md_codec::canonical_origin::canonical_origin(&descriptor.tree) {
        let all_standard = md_codec::canonicalize::expand_per_at_n(descriptor)
            .map_err(ToolkitError::from)?
            .iter()
            .all(|slot| slot.origin_path == standard);
        if all_standard && cli_template_from_tree(&descriptor.tree) != Some(CliTemplate::Bip49) {
            template.path_decl.paths = PathDeclPaths::Shared(OriginPath { components: vec![] });
        }
    }
    // else: leave `template.path_decl.paths` as the cloned source origins.

    // mutation 4 — the `is_wallet_policy()` assert that guards the keyed path is
    // intentionally NOT asserted here (the template is keyless by construction).

    // md1 string = the keyless template.
    authoring_check(&template)?;
    let md1 = md_codec::chunk::split(&template).map_err(ToolkitError::from)?;

    // The key cards name the wallet that the keyed descriptor makes: the template
    // holds no key, so it has no tie of its own.
    let mk1 = key_cards(cosigners, &card_tie.of(descriptor)?, privacy_preserving)?;

    // ms1 strings — UNCHANGED by form (plain codex32 entropy/mnem; no id field).
    // One per slot; watch-only slots → "" sentinel (SPEC §5.8 length-N rule).
    // cycle-2 H8: thread the run-level `--language` so a non-English seed
    // re-emits in its real wordlist (`Mnem`), not silently English (`Entr`).
    // Slot language wins via `unwrap_or`; `None` (descriptor-@N phrase/entropy)
    // falls back to `run_language` — byte-identical to the keyed path `:547`.
    let mut ms1: MsField = Vec::with_capacity(cosigners.len());
    for c in cosigners {
        match &c.entropy {
            Some(e) => {
                let emit_lang = c.language.unwrap_or(run_language);
                let payload = if emit_lang == bip39::Language::English {
                    ms_codec::Payload::Entr((**e).clone())
                } else {
                    ms_codec::Payload::Mnem {
                        language: crate::language::bip39_to_wire_code(emit_lang),
                        entropy: (**e).clone(),
                    }
                };
                ms1.push(
                    ms_codec::encode(ms_codec::Tag::ENTR, &payload).map_err(ToolkitError::from)?,
                );
            }
            None => ms1.push(String::new()),
        }
    }

    Ok(Bundle { ms1, mk1, md1 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::derive::derive_full;
    use crate::language::CliLanguage;

    #[test]
    fn mk1_origin_path_round_trips_every_class() {
        use bitcoin::bip32::{DerivationPath, Xpriv, Xpub};
        use bitcoin::secp256k1::Secp256k1;
        use std::str::FromStr;
        let secp = Secp256k1::new();
        let seed = [7u8; 32];
        let master = Xpriv::new_master(bitcoin::NetworkKind::Main, &seed).unwrap();
        let xpub_at = |p: &str| {
            let path = DerivationPath::from_str(p).unwrap();
            Xpub::from_priv(&secp, &master.derive_priv(&secp, &path).unwrap())
        };
        // (xpub, descriptor_path) for each census class.
        let cases: &[(Xpub, &str)] = &[
            (xpub_at("m/84'/0'/0'"), "m/84'/0'/0'"), // consistent 3→3 (no-op)
            (xpub_at("m/48'/0'/0'"), "m/48'/0'/0'/2'"), // 3→4 truncate
            (xpub_at("m/48'/0'/0'/2'"), "m/87'/0'/0'"), // 4→3 extend
            (xpub_at("m/84'/0'/0'"), "m"),           // 3→0 pad
            (xpub_at("m/0'"), "m/0'"),               // depth-1
        ];
        for (xpub, dpath) in cases {
            let out = mk1_origin_path(xpub, &DerivationPath::from_str(dpath).unwrap());
            let comps: Vec<_> = out.into_iter().copied().collect();
            assert_eq!(comps.len(), xpub.depth as usize, "len==depth for {dpath}");
            assert_eq!(
                *comps.last().unwrap(),
                xpub.child_number,
                "last==child for {dpath}"
            );
            // The card must now ENCODE (no XpubOriginPathMismatch).
            let card = mk_codec::KeyCard::new(vec![[0xAAu8; 4]], None, out, *xpub);
            assert!(
                mk_codec::encode_with_chunk_set_id(&card, 0).is_ok(),
                "encodes for {dpath}"
            );
        }
    }

    #[test]
    fn mk1_origin_path_depth0_is_empty() {
        // A WIF-style depth-0 xpub → empty path.
        let secp = bitcoin::secp256k1::Secp256k1::new();
        let sk =
            bitcoin::PrivateKey::from_wif("KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn")
                .unwrap();
        let xpub = bitcoin::bip32::Xpub {
            network: bitcoin::NetworkKind::Main,
            depth: 0,
            parent_fingerprint: Default::default(),
            child_number: bitcoin::bip32::ChildNumber::Normal { index: 0 },
            public_key: sk.public_key(&secp).inner,
            chain_code: bitcoin::bip32::ChainCode::from([0u8; 32]),
        };
        let out = mk1_origin_path(&xpub, &bitcoin::bip32::DerivationPath::master());
        assert_eq!(out.into_iter().count(), 0);
    }

    const TREZOR_24: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art";

    // SPEC §5.8 emission-rule regression-test constants (v0.21.0 cycle).
    // Mirror of cli_verify_bundle_multi_cosigner_mk1.rs:21-26; declared
    // locally here because the integration-test crate's `const` block is
    // not importable into the library's internal `mod tests` (separate
    // compilation units).
    const TREZOR_12_ZERO: &str =
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    const BIP39_TEST_2: &str =
        "legal winner thank year wave sausage worth useful legal winner thank yellow";
    const BIP39_TEST_3: &str =
        "letter advice cage absurd amount doctor acoustic avoid letter advice cage above";

    fn fixture_full(template: CliTemplate, network: CliNetwork) -> (Vec<u8>, Fingerprint, Xpub) {
        let acc = derive_full(TREZOR_24, "", CliLanguage::English, network, template, 0).unwrap();
        // v0.10.1: `into_parts` returns bare Vec<u8> per caller-wrap
        // contract (Zeroizing-drives-scrub semantics live on the field).
        let (entropy, master_fingerprint, account_xpub, _path) = acc.into_parts();
        (entropy, master_fingerprint, account_xpub)
    }

    #[test]
    fn xpub_to_65_layout() {
        let (_, _, xpub) = fixture_full(CliTemplate::Bip84, CliNetwork::Mainnet);
        let bytes = xpub_to_65(&xpub);
        assert_eq!(&bytes[0..32], xpub.chain_code.to_bytes().as_slice());
        assert_eq!(&bytes[32..65], xpub.public_key.serialize().as_slice());
    }

    // T5 (SPEC_path_raw_bracketed_bare_unification.md §8) — `origin_path_bare()`
    // / `bracketed_origin()` render correctness + the pillar-3 default-path
    // sentinel invariant.
    #[test]
    fn origin_render_methods_bare_and_bracketed() {
        let (_, _, xpub) = fixture_full(CliTemplate::Bip84, CliNetwork::Mainnet);
        let fp = Fingerprint::from_str("deadbeef").unwrap();
        let mk_slot = |path: DerivationPath| ResolvedSlot {
            xpub,
            fingerprint: fp,
            path,
            entropy: None,
            master_xpub: None,
            language: None,
            _entropy_pin: None,
        };
        // (a) normal slot — bare `m/...`, bracketed `[fp/...]`
        let s = mk_slot(DerivationPath::from_str("48'/0'/0'/2'").unwrap());
        assert_eq!(s.origin_path_bare(), "m/48'/0'/0'/2'");
        assert_eq!(s.bracketed_origin(), "[deadbeef/48'/0'/0'/2']");
        // (b) default-path slot — empty sentinel + bare `[fp]`
        let d = mk_slot(DerivationPath::default());
        assert_eq!(d.origin_path_bare(), "");
        assert_eq!(d.bracketed_origin(), "[deadbeef]");
        // (c) no double-bracket, single fingerprint
        assert_eq!(s.bracketed_origin().matches('[').count(), 1);
        assert_eq!(s.bracketed_origin().matches("deadbeef").count(), 1);
        // (d) pillar-3 invariant: DerivationPath::default() renders to ""
        assert_eq!(DerivationPath::default().to_string(), "");
        // bonus: fingerprint casing is normalized to lowercase (M-1)
        let up = ResolvedSlot {
            fingerprint: Fingerprint::from_str("ABCD1234").unwrap(),
            language: None,
            ..mk_slot(DerivationPath::from_str("84'/0'/0'").unwrap())
        };
        assert_eq!(up.bracketed_origin(), "[abcd1234/84'/0'/0']");
    }

    #[test]
    fn full_bundle_emits_three_cards() {
        let (entropy, fp, xpub) = fixture_full(CliTemplate::Bip84, CliNetwork::Mainnet);
        let bundle = synthesize_full(
            &entropy,
            fp,
            xpub,
            CliTemplate::Bip84,
            CliNetwork::Mainnet,
            0,
        )
        .unwrap();
        assert!(bundle.any_secret_bearing());
        let ms1 = &bundle.ms1[0];
        assert!(ms1.starts_with("ms1"));
        // ms1 must round-trip to the INPUT entropy — correctness, not just the
        // "starts_with ms1" smoke (a syntactically-valid but wrong card would
        // pass the presence check). mk1→xpub + md1→policy correctness are
        // covered by `cross_binding_holds_round_trip`. The English `fixture_full`
        // entropy emits a `Payload::Entr` card.
        let (_, payload) = ms_codec::decode(ms1).unwrap();
        match &payload {
            ms_codec::Payload::Entr(b) => {
                assert_eq!(b, &entropy, "ms1 must decode back to the input entropy")
            }
            other => panic!("expected an Entr ms1 payload (English fixture), got {other:?}"),
        }
        let mk1 = bundle.mk1.as_single().unwrap();
        assert!(!mk1.is_empty());
        assert!(mk1.iter().all(|s| s.starts_with("mk1")));
        assert!(!bundle.md1.is_empty());
        assert!(bundle.md1.iter().all(|s| s.starts_with("md1")));
    }

    #[test]
    fn watch_only_bundle_omits_ms1() {
        let (_, fp, xpub) = fixture_full(CliTemplate::Bip84, CliNetwork::Mainnet);
        let bundle =
            synthesize_watch_only(fp, xpub, CliTemplate::Bip84, CliNetwork::Mainnet, 0).unwrap();
        assert!(!bundle.any_secret_bearing());
        let mk1 = bundle.mk1.as_single().unwrap();
        assert!(!mk1.is_empty());
        assert!(mk1.iter().all(|s| s.starts_with("mk1")));
        assert!(!bundle.md1.is_empty());
        assert!(bundle.md1.iter().all(|s| s.starts_with("md1")));
    }

    #[test]
    fn mk1_chunk_set_id_is_deterministic_across_runs() {
        let (entropy, fp, xpub) = fixture_full(CliTemplate::Bip84, CliNetwork::Mainnet);
        let a = synthesize_full(
            &entropy,
            fp,
            xpub,
            CliTemplate::Bip84,
            CliNetwork::Mainnet,
            0,
        )
        .unwrap();
        let b = synthesize_full(
            &entropy,
            fp,
            xpub,
            CliTemplate::Bip84,
            CliNetwork::Mainnet,
            0,
        )
        .unwrap();
        assert_eq!(
            a.mk1.as_single().unwrap(),
            b.mk1.as_single().unwrap(),
            "mk1 must be byte-deterministic across runs"
        );
        assert_eq!(a.md1, b.md1, "md1 must be byte-deterministic across runs");
        assert_eq!(a.ms1, b.ms1, "ms1 must be byte-deterministic across runs");
    }

    #[test]
    fn cross_binding_holds_round_trip() {
        let (entropy, fp, xpub) = fixture_full(CliTemplate::Bip84, CliNetwork::Mainnet);
        let bundle = synthesize_full(
            &entropy,
            fp,
            xpub,
            CliTemplate::Bip84,
            CliNetwork::Mainnet,
            0,
        )
        .unwrap();

        let mk1_v = bundle.mk1.as_single().unwrap();
        let mk1_strs: Vec<&str> = mk1_v.iter().map(|s| s.as_str()).collect();
        let decoded_mk1 = mk_codec::decode(&mk1_strs).unwrap();
        let md1_strs: Vec<&str> = bundle.md1.iter().map(|s| s.as_str()).collect();
        let decoded_md1 = md_codec::chunk::reassemble(&md1_strs).unwrap();

        let tie = md_codec::compute_wallet_tie(&decoded_md1).unwrap();
        assert_eq!(decoded_mk1.wallet_ties, [tie]);

        assert!(decoded_md1.is_wallet_policy());

        assert_eq!(decoded_mk1.xpub, xpub);
        assert_eq!(decoded_mk1.origin_fingerprint, Some(fp));
    }

    /// AUDIT I10: `verify-bundle` puts the strings of a card together by its set
    /// id, so the cards of a bundle have different ones. The id comes from the
    /// content of the card, tied or not.
    #[test]
    fn set_ids_differ_between_the_cards_of_a_bundle() {
        let slots = [
            distinct_slot(TREZOR_12_ZERO, 0),
            distinct_slot(BIP39_TEST_2, 1),
        ];
        for tie in [CardTie::Wallet, CardTie::None] {
            let bundle = synthesize_unified(
                &slots,
                CliTemplate::WshSortedMulti,
                2,
                CliNetwork::Mainnet,
                false,
                bip39::Language::English,
                Md1Form::Policy,
                tie,
            )
            .unwrap();
            let ids: Vec<u32> = bundle
                .mk1
                .as_multi()
                .unwrap()
                .iter()
                .map(|card| crate::format::chunk_set_id_extract(&card[0]).unwrap())
                .collect();
            assert_ne!(ids[0], ids[1]);
        }
    }

    /// Phase 3 pin (md-codec catchup v0.16.1 → v0.33.1): a 2-of-3
    /// `WshSortedMulti` bundle round-trips through `chunk::split` +
    /// `chunk::reassemble` and the reassembled inner `Tag::SortedMulti`
    /// node carries `Body::MultiKeys { k, indices: [0, 1, 2] }` — the v0.30
    /// Phase-C wire shape — NOT the pre-v0.30 `Body::Variable` shape.
    /// Guards against regression to the old per-leaf `Tag::PkK` emission
    /// that produces v0.30-incompatible bytes.
    #[test]
    fn multisig_wsh_sortedmulti_2_of_3_round_trips_v0_30_body_multikeys() {
        use bip39::Mnemonic;
        use md_codec::tag::Tag;
        use md_codec::tree::{Body, Node};

        let _m = Mnemonic::parse_in(bip39::Language::English, TREZOR_24).unwrap();
        let bundle = watch_only_multisig_from_one_seed(2, 3, false);

        let md1_strs: Vec<&str> = bundle.md1.iter().map(|s| s.as_str()).collect();
        let desc = md_codec::chunk::reassemble(&md1_strs).unwrap();
        assert!(
            desc.is_wallet_policy(),
            "wallet-policy expected post-roundtrip"
        );
        assert!(matches!(desc.tree.tag, Tag::Wsh), "root must be Wsh");

        let inner: &Node = match &desc.tree.body {
            Body::Children(kids) => &kids[0],
            other => panic!("Wsh body must be Children, got {other:?}"),
        };
        assert!(matches!(inner.tag, Tag::SortedMulti));
        match &inner.body {
            Body::MultiKeys { k, indices } => {
                assert_eq!(*k, 2, "2-of-3 threshold");
                assert_eq!(indices, &vec![0u8, 1, 2], "indices must round-trip as 0..n");
            }
            other => panic!("v0.30 SPEC §4 requires SortedMulti → Body::MultiKeys, got {other:?}"),
        }

        // Cross-binding still holds.
        let pid = md_codec::compute_wallet_policy_id(&desc).unwrap();
        assert!(!pid.as_bytes().is_empty());
    }

    #[test]
    fn multisig_watch_only_distinct_xpubs_emits_distinct_card_sets() {
        // Build 2 cosigners from 2 different seeds (different fp/xpub).
        let m1 = bip39::Mnemonic::parse_in(bip39::Language::English, TREZOR_24).unwrap();
        let m2 = bip39::Mnemonic::parse_in(
            bip39::Language::English,
            "legal winner thank year wave sausage worth useful legal winner thank yellow",
        )
        .unwrap();
        let secp = Secp256k1::new();

        let derive = |m: &bip39::Mnemonic, path_str: &str| -> CosignerSpec {
            let seed = m.to_seed("");
            let master = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &seed).unwrap();
            let fp = master.fingerprint(&secp);
            let path = DerivationPath::from_str(path_str).unwrap();
            let xpriv = master.derive_priv(&secp, &path).unwrap();
            let xpub = Xpub::from_priv(&secp, &xpriv);
            CosignerSpec {
                xpub,
                master_fingerprint: fp,
                path: Some(path),
            }
        };

        let path_str = "m/87'/0'/0'";
        let cosigners = vec![derive(&m1, path_str), derive(&m2, path_str)];

        let bundle = synthesize_multisig_watch_only(
            &cosigners,
            CliNetwork::Mainnet,
            CliTemplate::WshSortedMulti,
            2,
            0,
            MultisigPathFamily::Bip87,
            false,
        )
        .unwrap();
        let multi = bundle.mk1.as_multi().unwrap();
        assert_eq!(multi.len(), 2);
        assert_ne!(multi[0], multi[1], "distinct cosigners → distinct cards");

        // Round-trip both.
        for chunks in multi {
            let strs: Vec<&str> = chunks.iter().map(|s| s.as_str()).collect();
            let decoded = mk_codec::decode(&strs).unwrap();
            assert_eq!(decoded.wallet_ties.len(), 1);
        }
    }

    /// N cosigners from ONE seed at accounts `0..n`, then
    /// `synthesize_multisig_watch_only`.
    ///
    /// Replaces `synthesize_multisig_full` as the multisig fixture. That helper
    /// was deleted: it was `pub`, called from nothing outside `#[cfg(test)]`,
    /// and it replicated a single xpub across every slot -- a degenerate
    /// `multi(k, K, …, K)` one signer satisfies k times. One seed at distinct
    /// accounts is the shape the operator ruling of 2026-09-19 permits, and it
    /// is what the deleted helper had been corrected to do anyway.
    ///
    /// Watch-only rather than full: the ms1 half is exercised by the
    /// descriptor-route cells, and nothing here asserts on it.
    fn watch_only_multisig_from_one_seed(k: u8, n: u32, privacy: bool) -> Bundle {
        let m = bip39::Mnemonic::parse_in(bip39::Language::English, TREZOR_24).unwrap();
        let secp = Secp256k1::new();
        let master = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &m.to_seed("")).unwrap();
        let cosigners: Vec<CosignerSpec> = (0..n)
            .map(|acct| {
                let path = DerivationPath::from_str(&format!("m/87'/0'/{acct}'")).unwrap();
                CosignerSpec {
                    xpub: Xpub::from_priv(&secp, &master.derive_priv(&secp, &path).unwrap()),
                    master_fingerprint: master.fingerprint(&secp),
                    path: Some(path),
                }
            })
            .collect();
        synthesize_multisig_watch_only(
            &cosigners,
            CliNetwork::Mainnet,
            CliTemplate::WshSortedMulti,
            k,
            0,
            MultisigPathFamily::Bip87,
            privacy,
        )
        .unwrap()
    }

    #[test]
    fn multisig_threshold_validation() {
        // Re-pinned onto `synthesize_multisig_watch_only` when
        // `synthesize_multisig_full` was deleted: BOTH carried the same two
        // `MultisigConfig` guards, and the surviving one takes explicit
        // cosigners so it cannot mint the degenerate wallet the deleted helper
        // could. The guards are what this cell is about, not the wrapper.
        let m = bip39::Mnemonic::parse_in(bip39::Language::English, TREZOR_24).unwrap();
        let secp = Secp256k1::new();
        let master = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &m.to_seed("")).unwrap();
        let cosigner = |acct: u32| -> CosignerSpec {
            let path = DerivationPath::from_str(&format!("m/87'/0'/{acct}'")).unwrap();
            CosignerSpec {
                xpub: Xpub::from_priv(&secp, &master.derive_priv(&secp, &path).unwrap()),
                master_fingerprint: master.fingerprint(&secp),
                path: Some(path),
            }
        };
        let cosigners = vec![cosigner(0), cosigner(1), cosigner(2)];
        let call = |k: u8| {
            synthesize_multisig_watch_only(
                &cosigners,
                CliNetwork::Mainnet,
                CliTemplate::WshSortedMulti,
                k,
                0,
                MultisigPathFamily::Bip87,
                false,
            )
        };
        // K = 0 rejected.
        assert!(matches!(
            call(0).unwrap_err(),
            ToolkitError::MultisigConfig { .. }
        ));
        // K > N rejected.
        assert!(matches!(
            call(5).unwrap_err(),
            ToolkitError::MultisigConfig { .. }
        ));
        // Control: a legal threshold is accepted, so the two above are not
        // passing because the function rejects everything.
        assert!(call(2).is_ok(), "2-of-3 must be accepted");
    }

    #[test]
    fn multisig_privacy_preserving_omits_fingerprints_in_mk1() {
        let _m = bip39::Mnemonic::parse_in(bip39::Language::English, TREZOR_24).unwrap();
        let bundle = watch_only_multisig_from_one_seed(2, 3, true);
        let multi = bundle.mk1.as_multi().unwrap();
        for chunks in multi {
            let strs: Vec<&str> = chunks.iter().map(|s| s.as_str()).collect();
            let decoded = mk_codec::decode(&strs).unwrap();
            assert!(
                decoded.origin_fingerprint.is_none(),
                "privacy-preserving mode should omit origin_fingerprint"
            );
        }
    }

    // ---- C.1: synthesize_descriptor (4 shape tests) ----

    /// Build a `Descriptor` + `CosignerKeyInfo` array for testing. Uses the
    /// TREZOR_24 fixture to derive the @0 xpub at a real BIP-32 path; for
    /// multisig tests, derives N xpubs at successive child indices.
    fn descriptor_fixture(
        descriptor_str: &str,
        ctx: crate::parse_descriptor::ScriptCtx,
        n: u8,
    ) -> (Descriptor, Vec<CosignerKeyInfo>, Vec<u8>) {
        use crate::parse_descriptor::{parse_descriptor, ParsedFingerprint, ParsedKey};

        let mnemonic = bip39::Mnemonic::parse_in(bip39::Language::English, TREZOR_24).unwrap();
        let entropy = mnemonic.to_entropy();
        let seed = mnemonic.to_seed("");
        let secp = Secp256k1::new();
        let master = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &seed).unwrap();
        let master_fp = master.fingerprint(&secp);
        let _ = ctx;

        // Derive N xpubs at distinct paths (m/48'/0'/0'/2', then bumping account index).
        let base = "48'/0'/0'/2'";
        let mut cosigners = Vec::with_capacity(n as usize);
        let mut keys = Vec::with_capacity(n as usize);
        let mut fps = Vec::with_capacity(n as usize);
        for i in 0..n {
            let path_str = if i == 0 {
                base.to_string()
            } else {
                format!("48'/0'/{}/2'", i)
            };
            let path = DerivationPath::from_str(&path_str).unwrap();
            let xpriv = master.derive_priv(&secp, &path).unwrap();
            let xpub = Xpub::from_priv(&secp, &xpriv);
            cosigners.push(CosignerKeyInfo {
                xpub,
                fingerprint: master_fp,
                path: path.clone(),
                entropy: None,
                master_xpub: None,
                language: None,
                _entropy_pin: None,
            });

            let mut payload = [0u8; 65];
            payload[0..32].copy_from_slice(&xpub.chain_code.to_bytes());
            payload[32..65].copy_from_slice(&xpub.public_key.serialize());
            keys.push(ParsedKey {
                i,
                payload,
                parent_fingerprint: xpub.parent_fingerprint.to_bytes(),
            });
            fps.push(ParsedFingerprint {
                i,
                fp: master_fp.to_bytes(),
            });
        }

        let descriptor = parse_descriptor(descriptor_str, &keys, &fps).unwrap();
        (descriptor, cosigners, entropy)
    }

    /// `descriptor_fixture`, plus the per-`@N` origins bound into `path_decl`.
    ///
    /// The plain fixture leaves an empty Shared origin, because the descriptor
    /// text carries none. That is right for the TEMPLATE tests, which assert a
    /// canonical shape ELIDES its origins -- but wrong for the keyed multisig
    /// tests: the fixture derives each `@N` at its own account, so an empty
    /// shared origin makes every slot declare `[<master fp>/m]` while carrying
    /// a different xpub, which md-codec 0.43 refuses as an impossible wallet
    /// (one `(fingerprint, path)` names exactly one key).
    ///
    /// `bundle` binds these in `bind_descriptor_mode_paths`; this mirrors it,
    /// so a keyed fixture describes a card the CLI would actually emit. It is
    /// opt-in rather than folded into `descriptor_fixture` precisely so the
    /// elision tests keep testing elision.
    fn descriptor_fixture_with_bound_origins(
        descriptor_str: &str,
        ctx: crate::parse_descriptor::ScriptCtx,
        n: u8,
    ) -> (Descriptor, Vec<CosignerKeyInfo>, Vec<u8>) {
        let (mut descriptor, cosigners, entropy) = descriptor_fixture(descriptor_str, ctx, n);
        descriptor.path_decl.paths = md_codec::origin_path::PathDeclPaths::Divergent(
            cosigners
                .iter()
                .map(|c| derivation_path_to_origin_path(&c.path))
                .collect(),
        );
        (descriptor, cosigners, entropy)
    }

    /// Turn the `and_v` under `wsh` into `and_b`: the parser types the text, so this builds the
    /// ill-typed tree (B and B children) that only the md-codec writer check still sees.
    fn ill_type(d: &mut Descriptor) {
        let md_codec::tree::Body::Children(top) = &mut d.tree.body else {
            panic!("wsh body");
        };
        assert_eq!(top[0].tag, md_codec::tag::Tag::AndV);
        top[0].tag = md_codec::tag::Tag::AndB;
    }

    /// MD-02 (tk-A): a keyed policy card with no recorded origin for a key is refused at
    /// write time, as the md-codec authoring writer does, not minted at exit 0.
    #[test]
    fn md_authoring_keyed_card_without_origin_is_refused() {
        let (descriptor, cosigners, _entropy) = descriptor_fixture(
            "wpkh(@0/<0;1>/*)",
            crate::parse_descriptor::ScriptCtx::SingleSig,
            1,
        );
        let err = synthesize_descriptor(
            &descriptor,
            &cosigners,
            false,
            bip39::Language::English,
            Md1Form::Policy,
            CardTie::Wallet,
        )
        .unwrap_err();
        assert!(
            err.message().contains("needs an explicit origin path"),
            "{}",
            err.message()
        );
        assert_eq!(err.exit_code(), 2);
    }

    /// MD-01 (tk-A), keyed arm: a policy that fails the miniscript type check is refused.
    #[test]
    fn md_authoring_non_miniscript_policy_is_refused_keyed() {
        let (mut descriptor, cosigners, _entropy) = descriptor_fixture_with_bound_origins(
            "wsh(and_v(v:pk(@0/<0;1>/*),pk(@1/<0;1>/*)))",
            crate::parse_descriptor::ScriptCtx::MultiSig,
            2,
        );
        ill_type(&mut descriptor);
        let err = synthesize_descriptor(
            &descriptor,
            &cosigners,
            false,
            bip39::Language::English,
            Md1Form::Policy,
            CardTie::Wallet,
        )
        .unwrap_err();
        assert!(
            err.message().contains("miniscript type check"),
            "{}",
            err.message()
        );
        assert_eq!(err.exit_code(), 2);
    }

    /// tk-A ruling: a consensus-masked `older()` still mints (a deployed wallet keeps its
    /// backup), so the md-codec writer check must not refuse it here. `sortedmulti()` in a
    /// combinator minted too until md-codec 0.52.0: it restores in no tool.
    #[test]
    fn md_authoring_advisory_shapes_still_mint() {
        for (text, n) in [
            (
                "wsh(and_v(v:multi(2,@0/<0;1>/*,@1/<0;1>/*),older(65536)))",
                2,
            ),
            (
                "wsh(and_v(v:multi(2,@0/<0;1>/*,@1/<0;1>/*),older(4194304)))",
                2,
            ),
        ] {
            let (descriptor, cosigners, _entropy) = descriptor_fixture_with_bound_origins(
                text,
                crate::parse_descriptor::ScriptCtx::MultiSig,
                n,
            );
            let got = synthesize_descriptor(
                &descriptor,
                &cosigners,
                false,
                bip39::Language::English,
                Md1Form::Policy,
                CardTie::Wallet,
            );
            assert!(got.is_ok(), "{text}: {}", got.err().unwrap().message());
        }
    }

    /// tk-A ruling: the advisory carve-out does not switch the other writer checks off. A
    /// masked `older()` in a policy that fails the miniscript type check is still refused
    /// for the type check (MD-01). A combinator `sortedmulti()` is refused first, with
    /// the text that says what to do.
    #[test]
    fn md_authoring_advisory_shapes_keep_the_type_check() {
        for (text, n, says) in [
            (
                "wsh(and_v(v:multi(2,@0/<0;1>/*,@1/<0;1>/*),older(65536)))",
                2,
                "miniscript type check",
            ),
            (
                "wsh(and_v(v:pk(@0/<0;1>/*),sortedmulti(2,@1/<0;1>/*,@2/<0;1>/*)))",
                3,
                "sortedmulti() is valid only as the sole child of sh() or wsh()",
            ),
        ] {
            let (mut descriptor, cosigners, _entropy) = descriptor_fixture_with_bound_origins(
                text,
                crate::parse_descriptor::ScriptCtx::MultiSig,
                n,
            );
            ill_type(&mut descriptor);
            let err = synthesize_descriptor(
                &descriptor,
                &cosigners,
                false,
                bip39::Language::English,
                Md1Form::Policy,
                CardTie::Wallet,
            )
            .unwrap_err();
            assert!(err.message().contains(says), "{text}: {}", err.message());
            assert_eq!(err.exit_code(), 2);
        }
    }

    /// `verify-bundle` compares with no card of a wrong Liana unspendable shape. No text
    /// `--descriptor` takes names Liana's key, so the tree is changed here.
    #[test]
    fn expected_bundle_refuses_a_wrong_unspendable_shape() {
        use md_codec::tree::{Body, InternalKey};
        const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
        let expected = |leaf: &str, liana: bool| {
            let (mut d, cosigners, _entropy) = descriptor_fixture_with_bound_origins(
                &format!("tr({NUMS},{leaf})"),
                crate::parse_descriptor::ScriptCtx::MultiSig,
                2,
            );
            if liana {
                let Body::Tr { internal_key, .. } = &mut d.tree.body else {
                    panic!("not a tr()");
                };
                *internal_key = InternalKey::LianaUnspendable;
            }
            expected_descriptor_bundle(&d, &cosigners, false, bip39::Language::English)
        };
        let good = "multi_a(2,@0/<0;1>/*,@1/<0;1>/*)";
        let sorted = "sortedmulti_a(2,@0/<0;1>/*,@1/<0;1>/*)";
        let other_path = "multi_a(2,@0/<0;1>/*,@1/<2;3>/*)";
        // Controls: the same leaves under the NUMS point, and Liana's own shape.
        for (leaf, liana) in [
            (good, false),
            (sorted, false),
            (other_path, false),
            (good, true),
        ] {
            let got = expected(leaf, liana);
            assert!(got.is_ok(), "{leaf}: {}", got.err().unwrap().message());
        }
        for (leaf, says) in [(sorted, "sortedmulti_a"), (other_path, "@1")] {
            let err = expected(leaf, true).expect_err(leaf);
            assert_eq!(err.exit_code(), 2, "{leaf}");
            assert!(err.message().contains(says), "{leaf}: {}", err.message());
        }
    }

    #[test]
    fn synthesize_descriptor_full_singlesig_shape() {
        let (descriptor, mut cosigners, entropy) = descriptor_fixture_with_bound_origins(
            "wpkh(@0/<0;1>/*)",
            crate::parse_descriptor::ScriptCtx::SingleSig,
            1,
        );
        cosigners[0].entropy = Some(zeroize::Zeroizing::new(entropy.clone()));
        let bundle = synthesize_descriptor(
            &descriptor,
            &cosigners,
            false,
            bip39::Language::English,
            Md1Form::Policy,
            CardTie::Wallet,
        )
        .unwrap();
        assert!(bundle.any_secret_bearing(), "full mode emits ms1");
        let mk1 = bundle.mk1.as_single().expect("n=1 → MkField::Single");
        assert!(!mk1.is_empty());
        assert!(mk1.iter().all(|s| s.starts_with("mk1")));
        assert!(!bundle.md1.is_empty());
    }

    #[test]
    fn synthesize_descriptor_watch_only_singlesig_shape() {
        let (descriptor, cosigners, _entropy) = descriptor_fixture_with_bound_origins(
            "wpkh(@0/<0;1>/*)",
            crate::parse_descriptor::ScriptCtx::SingleSig,
            1,
        );
        let bundle = synthesize_descriptor(
            &descriptor,
            &cosigners,
            false,
            bip39::Language::English,
            Md1Form::Policy,
            CardTie::Wallet,
        )
        .unwrap();
        assert!(!bundle.any_secret_bearing(), "watch-only mode omits ms1");
        let mk1 = bundle.mk1.as_single().expect("n=1 → MkField::Single");
        assert!(!mk1.is_empty());
    }

    #[test]
    fn synthesize_descriptor_full_multisig_shape() {
        let (descriptor, mut cosigners, entropy) = descriptor_fixture_with_bound_origins(
            "wsh(sortedmulti(2,@0/<0;1>/*,@1/<0;1>/*))",
            crate::parse_descriptor::ScriptCtx::MultiSig,
            2,
        );
        cosigners[0].entropy = Some(zeroize::Zeroizing::new(entropy.clone()));
        let bundle = synthesize_descriptor(
            &descriptor,
            &cosigners,
            false,
            bip39::Language::English,
            Md1Form::Policy,
            CardTie::Wallet,
        )
        .unwrap();
        assert!(bundle.any_secret_bearing());
        let multi = bundle.mk1.as_multi().expect("n=2 → MkField::Multi");
        assert_eq!(multi.len(), 2, "multisig n=2 emits 2 mk1 cards");
    }

    #[test]
    fn synthesize_descriptor_watch_only_multisig_shape() {
        let (descriptor, cosigners, _) = descriptor_fixture_with_bound_origins(
            "wsh(sortedmulti(2,@0/<0;1>/*,@1/<0;1>/*))",
            crate::parse_descriptor::ScriptCtx::MultiSig,
            2,
        );
        let bundle = synthesize_descriptor(
            &descriptor,
            &cosigners,
            false,
            bip39::Language::English,
            Md1Form::Policy,
            CardTie::Wallet,
        )
        .unwrap();
        assert!(!bundle.any_secret_bearing());
        let multi = bundle.mk1.as_multi().unwrap();
        assert_eq!(multi.len(), 2);
    }

    #[test]
    fn synthesize_descriptor_validates_cosigner_count() {
        let (descriptor, cosigners, _) = descriptor_fixture(
            "wsh(sortedmulti(2,@0/<0;1>/*,@1/<0;1>/*))",
            crate::parse_descriptor::ScriptCtx::MultiSig,
            2,
        );
        // descriptor has n=2 but we only pass 1 cosigner → error
        let one = vec![cosigners[0].clone()];
        let err = synthesize_descriptor(
            &descriptor,
            &one,
            false,
            bip39::Language::English,
            Md1Form::Policy,
            CardTie::Wallet,
        )
        .unwrap_err();
        assert!(matches!(err, ToolkitError::DescriptorParse(_)));
    }

    /// SPEC §5.8 emission rule (v0.21.0): a descriptor-mode multi-cosigner
    /// bundle emits one populated `ms1` string per phrase-bearing slot, and
    /// the empty-string sentinel only for watch-only slots. Regression guard
    /// against the legacy "v0.3 descriptor-mode contract" that pinned ms1
    /// emission to slot @0. Hybrid arm exercises the per-slot sentinel rule.
    #[test]
    fn synthesize_descriptor_emits_per_slot_ms1_for_phrase_bearing_slots() {
        use crate::parse_descriptor::{parse_descriptor, ParsedFingerprint, ParsedKey};

        // Build a 3-cosigner fixture from 3 DISTINCT BIP-39 mnemonics — cannot
        // use `descriptor_fixture` here (it shares one TREZOR_24 seed across
        // slots and would violate BIP-388 §4.11.b distinctness for the
        // descriptor's pkh(@0..2) leaves).
        let phrases = [TREZOR_12_ZERO, BIP39_TEST_2, BIP39_TEST_3];
        let secp = Secp256k1::new();
        let path = DerivationPath::from_str("48'/0'/0'/2'").unwrap();
        let mut cosigners: Vec<CosignerKeyInfo> = Vec::with_capacity(3);
        let mut keys: Vec<ParsedKey> = Vec::with_capacity(3);
        let mut fps: Vec<ParsedFingerprint> = Vec::with_capacity(3);
        for (i, phrase) in phrases.iter().enumerate() {
            let mnemonic = bip39::Mnemonic::parse_in(bip39::Language::English, *phrase).unwrap();
            let entropy = mnemonic.to_entropy();
            let seed = mnemonic.to_seed("");
            let master = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &seed).unwrap();
            let master_fp = master.fingerprint(&secp);
            let xpriv = master.derive_priv(&secp, &path).unwrap();
            let xpub = Xpub::from_priv(&secp, &xpriv);

            cosigners.push(CosignerKeyInfo {
                xpub,
                fingerprint: master_fp,
                path: path.clone(),
                entropy: Some(zeroize::Zeroizing::new(entropy)),
                master_xpub: None,
                language: None,
                _entropy_pin: None,
            });

            let mut payload = [0u8; 65];
            payload[0..32].copy_from_slice(&xpub.chain_code.to_bytes());
            payload[32..65].copy_from_slice(&xpub.public_key.serialize());
            keys.push(ParsedKey {
                i: i as u8,
                payload,
                parent_fingerprint: xpub.parent_fingerprint.to_bytes(),
            });
            fps.push(ParsedFingerprint {
                i: i as u8,
                fp: master_fp.to_bytes(),
            });
        }

        let mut descriptor = parse_descriptor(
            "wsh(sortedmulti(2,@0/<0;1>/*,@1/<0;1>/*,@2/<0;1>/*))",
            &keys,
            &fps,
        )
        .unwrap();
        // Bind each slot's origin as `bundle` does (bind_descriptor_mode_paths).
        descriptor.path_decl.paths = md_codec::origin_path::PathDeclPaths::Divergent(
            cosigners
                .iter()
                .map(|c| derivation_path_to_origin_path(&c.path))
                .collect(),
        );
        let bundle = synthesize_descriptor(
            &descriptor,
            &cosigners,
            false,
            bip39::Language::English,
            Md1Form::Policy,
            CardTie::Wallet,
        )
        .unwrap();
        assert_eq!(bundle.ms1.len(), 3, "ms1 dense vec len == n");
        assert!(
            bundle.ms1[0].starts_with("ms1"),
            "ms1[0] populated; got {:?}",
            bundle.ms1[0]
        );
        assert!(
            bundle.ms1[1].starts_with("ms1"),
            "ms1[1] populated; got {:?}",
            bundle.ms1[1]
        );
        assert!(
            bundle.ms1[2].starts_with("ms1"),
            "ms1[2] populated; got {:?}",
            bundle.ms1[2]
        );
        // All 3 must be DISTINCT (each ms1 carries that slot's own entropy bytes).
        assert_ne!(bundle.ms1[0], bundle.ms1[1]);
        assert_ne!(bundle.ms1[1], bundle.ms1[2]);
        assert_ne!(bundle.ms1[0], bundle.ms1[2]);

        // Hybrid arm — slot 0 phrase, slots 1-2 watch-only (entropy: None)
        // → ms1 = [populated, "", ""] per SPEC §5.8 example at line 141.
        let mut cosigners_hybrid = cosigners.clone();
        cosigners_hybrid[1].entropy = None;
        cosigners_hybrid[2].entropy = None;
        let bundle_hybrid = synthesize_descriptor(
            &descriptor,
            &cosigners_hybrid,
            false,
            bip39::Language::English,
            Md1Form::Policy,
            CardTie::Wallet,
        )
        .unwrap();
        assert_eq!(bundle_hybrid.ms1.len(), 3);
        assert!(bundle_hybrid.ms1[0].starts_with("ms1"));
        assert_eq!(bundle_hybrid.ms1[1], "");
        assert_eq!(bundle_hybrid.ms1[2], "");
    }

    #[test]
    fn cross_binding_holds_all_4_templates_x_4_networks() {
        let templates = [
            CliTemplate::Bip44,
            CliTemplate::Bip49,
            CliTemplate::Bip84,
            CliTemplate::Bip86,
        ];
        let networks = [
            CliNetwork::Mainnet,
            CliNetwork::Testnet,
            CliNetwork::Signet,
            CliNetwork::Regtest,
        ];
        for &t in &templates {
            for &n in &networks {
                let (entropy, fp, xpub) = fixture_full(t, n);
                let bundle = synthesize_full(&entropy, fp, xpub, t, n, 0).unwrap();
                let mk1_v = bundle.mk1.as_single().unwrap();
                let mk1_strs: Vec<&str> = mk1_v.iter().map(|s| s.as_str()).collect();
                let decoded_mk1 = mk_codec::decode(&mk1_strs).unwrap();
                let md1_strs: Vec<&str> = bundle.md1.iter().map(|s| s.as_str()).collect();
                let decoded_md1 = md_codec::chunk::reassemble(&md1_strs).unwrap();
                let tie = md_codec::compute_wallet_tie(&decoded_md1).unwrap();
                assert_eq!(decoded_mk1.wallet_ties, [tie], "{t:?} on {n:?}");
                assert!(decoded_md1.is_wallet_policy(), "{t:?} on {n:?}");
                assert_eq!(decoded_mk1.xpub, xpub, "{t:?} on {n:?}");
                assert_eq!(decoded_mk1.origin_fingerprint, Some(fp), "{t:?} on {n:?}");
            }
        }
    }

    // ---- v0.4.1 Phase H r1 review I-2 — synthesize_unified shape tests ----

    /// Build N ResolvedSlots from TREZOR_24 at distinct child paths. The
    /// `entropy_indices` set marks which slots are secret-bearing; all others
    /// are watch-only (entropy = None).
    fn unified_fixture(n: usize, entropy_indices: &[usize]) -> Vec<ResolvedSlot> {
        let mnemonic = bip39::Mnemonic::parse_in(bip39::Language::English, TREZOR_24).unwrap();
        let entropy = mnemonic.to_entropy();
        let seed = mnemonic.to_seed("");
        let secp = Secp256k1::new();
        let master = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &seed).unwrap();
        let master_fp = master.fingerprint(&secp);

        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let path_str = format!("48'/0'/{}'/2'", i);
            let path = DerivationPath::from_str(&path_str).unwrap();
            let xpriv = master.derive_priv(&secp, &path).unwrap();
            let xpub = Xpub::from_priv(&secp, &xpriv);
            // v0.10.1: ResolvedSlot.entropy is Option<Zeroizing<Vec<u8>>>;
            // wrap at construction.
            let entropy_field = if entropy_indices.contains(&i) {
                Some(zeroize::Zeroizing::new(entropy.clone()))
            } else {
                None
            };
            let entropy_pin = entropy_field
                .as_ref()
                .map(|e| Rc::new(mnemonic_toolkit::mlock::pin_pages_for(&e[..])));
            out.push(ResolvedSlot {
                xpub,
                fingerprint: master_fp,
                path: path.clone(),
                entropy: entropy_field,
                master_xpub: None,
                language: None,
                _entropy_pin: entropy_pin,
            });
        }
        out
    }

    /// Distinct-cosigner slot from a specific phrase (distinct entropy →
    /// distinct fingerprint/xpub → distinct mk1 csi). Path `48'/0'/<idx>'/2'`.
    fn distinct_slot(phrase: &str, idx: usize) -> ResolvedSlot {
        let mnemonic = bip39::Mnemonic::parse_in(bip39::Language::English, phrase).unwrap();
        let entropy = mnemonic.to_entropy();
        let seed = mnemonic.to_seed("");
        let secp = Secp256k1::new();
        let master = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &seed).unwrap();
        let master_fp = master.fingerprint(&secp);
        let path = DerivationPath::from_str(&format!("48'/0'/{idx}'/2'")).unwrap();
        let xpriv = master.derive_priv(&secp, &path).unwrap();
        let xpub = Xpub::from_priv(&secp, &xpriv);
        ResolvedSlot {
            xpub,
            fingerprint: master_fp,
            path,
            entropy: Some(zeroize::Zeroizing::new(entropy)),
            master_xpub: None,
            language: None,
            _entropy_pin: None,
        }
    }

    #[test]
    fn synthesize_unified_multisig_distinct_cosigners_byte_exact() {
        // R0 I1 characterization guard for the dedup `synthesize_unified` →
        // `synthesize_descriptor` delegation (FOLLOWUP
        // `synthesize-descriptor-deduplicate-with-unified`). Pins the n>1
        // `MkField::Multi` branch's full Bundle byte-shape with TWO DISTINCT
        // cosigners (distinct fingerprints → distinct per-cosigner mk1 csi →
        // mk1[0] != mk1[1]). FROZEN literals captured from the pre-delegation
        // binary (R0 M2: NOT an assert_eq!(unified, descriptor) compare, which
        // is vacuous once both are the same fn). Any csi / per-cosigner
        // ordering / stub / ms1 / md1 drift in the delegated path goes RED.
        let slots = vec![
            distinct_slot(TREZOR_12_ZERO, 0),
            distinct_slot(BIP39_TEST_2, 1),
        ];
        let bundle = synthesize_unified(
            &slots,
            CliTemplate::WshSortedMulti,
            2,
            CliNetwork::Mainnet,
            false,
            bip39::Language::English,
            Md1Form::Policy,
            CardTie::Wallet,
        )
        .unwrap();
        assert_eq!(
            bundle.ms1,
            vec![
                "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f".to_string(),
                "ms10entrsqplh7lml0alh7lml0alh7lml0als5cclar2zmksh6".to_string(),
            ]
        );
        let mk = bundle.mk1.as_multi().expect("n>1 → Multi");
        // The set id of each card comes from its content, so the two differ.
        assert_eq!(
            mk[0],
            vec![
                "mk1ppe099pqpcqlleuav4eutks2q5zg3vs7rnefw94m5rru59s2su80aw2q4wgdpapgfl4pkhsdyytkwl5z8lphut2hvvpp5f6lgjn5mushwsyk".to_string(),
                "mk1ppe099pp806lhaeh6reknylagmwyjycf8044xtt9flsdlkvt6f6cthyl989u5kj624l7q7jc4lqtc".to_string(),
            ]
        );
        assert_eq!(
            mk[1],
            vec![
                "mk1ppr28kzqpcqlleuavkux3r03lcztpqyqsqygpqyqsqygrqyqsqyg9qyqsqyqfz9jre2hecfftal3ejgrtc20z98khcfckt6mn0fhwke7ta02".to_string(),
                "mk1ppr28kzpa0kav5cewq405s2gtjexshv8pd6dpvcr2p3wpgqzc7rjy286xe7dz4s054ug5dte8esaem8ax3a6whx8nu9p5nm28qf23v7rqxpt".to_string(),
                "mk1ppr28kzz3ahkx7cprr3w5luwr0".to_string(),
            ]
        );
        assert_eq!(
            bundle.md1,
            vec![
                "md1ps60spqq9pfdsssjjtvyyw2sqrqsuy9p0prnchdq4hp5gmuf4c5sw099ckhwsvgmhcdmq5rqrpf"
                    .to_string(),
                "md1ps60spq972zc9gwrh7h9q2hyxs7s5yl6smtcxjz9m806prlsm794tkxqs6806lzusfku6d7lnfr"
                    .to_string(),
                "md1ps60spq2lhxlg0x6vnl4rdcjgnpya7k5edv487ph7e30f8tpwunu5640nsjjhmpgtauxg3kwxtj"
                    .to_string(),
                "md1ps60spq0uwvjq67znc3fa47zw97hmwk2vvhq2h6g9y9evngtkrskaxskvp4qchxc9c8jexykgdc"
                    .to_string(),
                "md1ps60spqszsq93u8yg505dnu69tqlftc3g6hj0npmnk06drm5awv08c2qh0p4ajju0l5h3"
                    .to_string(),
            ]
        );
    }

    #[test]
    fn synthesize_unified_single_sig_full_ms1_one_non_empty() {
        // SingleSigFull (n=1, secret-bearing): ms1 = ["ms1..."] length-1.
        let slots = unified_fixture(1, &[0]);
        let bundle = synthesize_unified(
            &slots,
            CliTemplate::Bip84,
            1,
            CliNetwork::Mainnet,
            false,
            bip39::Language::English,
            Md1Form::Policy,
            CardTie::Wallet,
        )
        .unwrap();
        assert_eq!(bundle.ms1.len(), 1);
        assert!(bundle.ms1[0].starts_with("ms1"));
        assert!(bundle.any_secret_bearing());
    }

    #[test]
    fn synthesize_unified_single_sig_watch_only_ms1_empty_sentinel() {
        // SingleSigWatchOnly (n=1, no entropy): ms1 = [""] length-1 with sentinel.
        let slots = unified_fixture(1, &[]);
        let bundle = synthesize_unified(
            &slots,
            CliTemplate::Bip84,
            1,
            CliNetwork::Mainnet,
            false,
            bip39::Language::English,
            Md1Form::Policy,
            CardTie::Wallet,
        )
        .unwrap();
        assert_eq!(bundle.ms1.len(), 1);
        assert_eq!(bundle.ms1[0], "");
        assert!(!bundle.any_secret_bearing());
    }

    #[test]
    fn synthesize_unified_multisig_multisource_ms1_all_non_empty() {
        // MultisigMultiSource N=3: every slot secret-bearing.
        // Note: TREZOR_24 produces the same entropy across slots; in practice
        // multi-source uses N distinct phrases, but the synthesis contract
        // operates on per-slot entropy regardless of provenance.
        let slots = unified_fixture(3, &[0, 1, 2]);
        let bundle = synthesize_unified(
            &slots,
            CliTemplate::WshSortedMulti,
            2,
            CliNetwork::Mainnet,
            false,
            bip39::Language::English,
            Md1Form::Policy,
            CardTie::Wallet,
        )
        .unwrap();
        assert_eq!(bundle.ms1.len(), 3);
        assert!(bundle.ms1.iter().all(|s| s.starts_with("ms1")));
        assert!(bundle.any_secret_bearing());
    }

    #[test]
    fn synthesize_unified_multisig_watch_only_ms1_all_sentinel() {
        // MultisigWatchOnly N=3: every slot watch-only.
        let slots = unified_fixture(3, &[]);
        let bundle = synthesize_unified(
            &slots,
            CliTemplate::WshSortedMulti,
            2,
            CliNetwork::Mainnet,
            false,
            bip39::Language::English,
            Md1Form::Policy,
            CardTie::Wallet,
        )
        .unwrap();
        assert_eq!(bundle.ms1.len(), 3);
        assert!(bundle.ms1.iter().all(|s| s.is_empty()));
        assert!(!bundle.any_secret_bearing());
    }

    #[test]
    fn synthesize_unified_multisig_hybrid_ms1_dense_with_sentinels() {
        // MultisigHybrid N=3: slot 0 secret, slots 1+2 watch-only.
        let slots = unified_fixture(3, &[0]);
        let bundle = synthesize_unified(
            &slots,
            CliTemplate::WshSortedMulti,
            2,
            CliNetwork::Mainnet,
            false,
            bip39::Language::English,
            Md1Form::Policy,
            CardTie::Wallet,
        )
        .unwrap();
        assert_eq!(bundle.ms1.len(), 3);
        assert!(bundle.ms1[0].starts_with("ms1"), "slot 0 secret-bearing");
        assert_eq!(bundle.ms1[1], "", "slot 1 watch-only sentinel");
        assert_eq!(bundle.ms1[2], "", "slot 2 watch-only sentinel");
        assert!(
            bundle.any_secret_bearing(),
            "hybrid is secret-bearing for any-non-empty"
        );
    }

    #[test]
    fn synthesize_unified_threshold_out_of_range_rejected() {
        let slots = unified_fixture(2, &[0, 1]);
        let err = synthesize_unified(
            &slots,
            CliTemplate::WshSortedMulti,
            3, // threshold > N
            CliNetwork::Mainnet,
            false,
            bip39::Language::English,
            Md1Form::Policy,
            CardTie::Wallet,
        )
        .unwrap_err();
        match err {
            ToolkitError::MultisigConfig { message } => {
                assert!(message.contains("threshold 3 out of range 1..=2"));
            }
            other => panic!("unexpected variant {other:?}"),
        }
    }

    #[test]
    fn bundle_json_schema_version_pinned_to_4() {
        // Direct pin: BundleJson.schema_version must be the &'static str "4".
        // (BundleJson construction sites use the literal "4" per Phase H.1.)
        // This test pins the format-module's commitment and prevents accidental
        // downgrade during refactoring.
        use crate::format::{BundleJson, MkField};
        let json = BundleJson {
            schema_version: "4",
            mode: "full",
            network: "mainnet",
            template: Some("wpkh"),
            descriptor: None,
            account: 0,
            origin_path: None,
            origin_paths: None,
            master_fingerprint: None,
            ms1: vec!["ms1stub".into()],
            mk1: MkField::Single(vec![]),
            md1: vec![],
            multisig: None,
            privacy_preserving: false,
            passphrase_used: None,
        };
        assert_eq!(json.schema_version, "4");
    }

    // ========================================================================
    // Path B-lite Site 2 — ResolvedSlot struct-sibling pin coverage.
    // (See bip85.rs path_b_lite_pin_tests preamble for the attempts-counter
    // observation rationale.)
    // ========================================================================

    /// Site 2 — `unified_fixture(1, &[0])` constructs one secret-bearing
    /// `ResolvedSlot`. After GREEN, the construction populates
    /// `_entropy_pin: Some(Arc::new(pin_pages_for(&entropy[..])))` which
    /// invokes `pin_pages_for`. Asserts `attempts_for_test()` incremented.
    #[test]
    fn site_2_resolvedslot_construction_invokes_pin() {
        let baseline = mnemonic_toolkit::mlock::attempts_for_test();
        let _slots = unified_fixture(1, &[0]);
        assert!(
            mnemonic_toolkit::mlock::attempts_for_test() > baseline,
            "unified_fixture(1, &[0]) constructs a secret-bearing ResolvedSlot whose \
             _entropy_pin populates via pin_pages_for; attempts counter did not increment",
        );
    }

    // ========================================================================
    // #28 phase 2 (P2) — multisig/general template EMIT (Slice 1) unit pins.
    // ========================================================================

    use md_codec::tag::Tag;
    use md_codec::tree::{Body, Node};

    /// Build a keyed NON-CANONICAL general-policy descriptor:
    /// `wsh(or_d(pk_k(@0), pk_k(@1)))` with explicit BIP-84 Divergent origins.
    /// `canonical_origin` returns `None` for this wrapper, so it exercises the
    /// C1-conditional carried-origin path. Returns `(descriptor, cosigners)`.
    fn general_policy_fixture() -> (Descriptor, Vec<CosignerKeyInfo>) {
        let slots = vec![
            distinct_slot(TREZOR_12_ZERO, 0),
            distinct_slot(BIP39_TEST_2, 1),
        ];
        // BIP-84 origins (NON-canonical for a wsh(or_d) wrapper) — distinct
        // accounts so the path_decl is Divergent.
        let origin_paths = vec![
            derivation_path_to_origin_path(&DerivationPath::from_str("84'/0'/0'").unwrap()),
            derivation_path_to_origin_path(&DerivationPath::from_str("84'/0'/1'").unwrap()),
        ];
        let tree = Node {
            tag: Tag::Wsh,
            body: Body::Children(vec![Node {
                tag: Tag::OrD,
                body: Body::Children(vec![
                    Node {
                        tag: Tag::PkK,
                        body: Body::KeyArg { index: 0 },
                    },
                    Node {
                        tag: Tag::PkH,
                        body: Body::KeyArg { index: 1 },
                    },
                ]),
            }]),
        };
        let fingerprints: Vec<(u8, [u8; 4])> = slots
            .iter()
            .enumerate()
            .map(|(i, s)| (i as u8, s.fingerprint.to_bytes()))
            .collect();
        let pubkeys: Vec<(u8, md_codec::AccountKey)> = slots
            .iter()
            .enumerate()
            .map(|(i, s)| (i as u8, md_codec::AccountKey::from_xpub(&s.xpub)))
            .collect();
        let descriptor = Descriptor {
            n: 2,
            path_decl: PathDecl {
                n: 2,
                paths: PathDeclPaths::Divergent(origin_paths),
            },
            use_site_path: UseSitePath::standard_multipath(),
            tree,
            tlv: TlvSection {
                use_site_path_overrides: None,
                fingerprints: Some(fingerprints),
                pubkeys: Some(pubkeys),
                origin_path_overrides: None,
                unknown: Vec::new(),
            },
        };
        (descriptor, slots)
    }

    /// C1 PIN (the load-bearing emit decision). A general-policy template
    /// (non-canonical wrapper) emitted with the CARRIED per-@N origins DECODES;
    /// the SAME template with origins forced to EMPTY fails md-decode's
    /// `validate_explicit_origin_required` (`MissingExplicitOrigin`). The
    /// conditional carry is what makes the wire valid — eliding to empty (the
    /// single-sig behaviour) would be the C1 regression.
    #[test]
    fn c1_general_policy_template_carries_origins_empty_fails_decode() {
        let (descriptor, cosigners) = general_policy_fixture();
        assert!(
            md_codec::canonical_origin::canonical_origin(&descriptor.tree).is_none(),
            "fixture must be a non-canonical wrapper to exercise C1"
        );

        let bundle = synthesize_template_descriptor(
            &descriptor,
            &cosigners,
            false,
            false,
            bip39::Language::English,
            CardTie::Wallet,
        )
        .expect("general-policy template emits");

        // The emitted template md1 DECODES (carried origins).
        let md1_refs: Vec<&str> = bundle.md1.iter().map(|s| s.as_str()).collect();
        let decoded = md_codec::chunk::reassemble(&md1_refs)
            .expect("C1: general-policy template md1 must decode with carried origins");
        assert!(!decoded.is_wallet_policy(), "template is keyless");
        md_codec::validate::validate_explicit_origin_required(&decoded)
            .expect("C1: carried origins satisfy validate_explicit_origin_required");

        // The C1 NEGATIVE: force origins empty → md-decode rejects.
        let mut elided = decoded.clone();
        elided.path_decl.paths = PathDeclPaths::Shared(OriginPath { components: vec![] });
        let err = md_codec::validate::validate_explicit_origin_required(&elided)
            .expect_err("C1: empty origins on a non-canonical wrapper MUST be rejected");
        assert!(
            matches!(err, md_codec::error::Error::MissingExplicitOrigin { .. }),
            "C1: empty-origin rejection must be MissingExplicitOrigin, got {err:?}"
        );
    }

    /// A CANONICAL multisig template elides origins to `Shared(empty)` and still
    /// decodes (the wrapper re-derives the canonical origin) — distinguishing
    /// the canonical arm of the C1 conditional from the general-policy arm.
    #[test]
    fn canonical_multisig_template_elides_origins() {
        let (descriptor, cosigners, _entropy) = descriptor_fixture(
            "wsh(sortedmulti(2,@0/<0;1>/*,@1/<0;1>/*))",
            crate::parse_descriptor::ScriptCtx::MultiSig,
            2,
        );
        assert!(
            md_codec::canonical_origin::canonical_origin(&descriptor.tree).is_some(),
            "wsh(sortedmulti) is a canonical wrapper"
        );
        let bundle = synthesize_template_descriptor(
            &descriptor,
            &cosigners,
            false,
            false,
            bip39::Language::English,
            CardTie::Wallet,
        )
        .unwrap();
        let md1_refs: Vec<&str> = bundle.md1.iter().map(|s| s.as_str()).collect();
        let decoded = md_codec::chunk::reassemble(&md1_refs).unwrap();
        // Origins elided to empty (Shared empty), yet decode succeeds.
        match &decoded.path_decl.paths {
            PathDeclPaths::Shared(p) => assert!(
                p.components.is_empty(),
                "canonical template elides origins to empty Shared"
            ),
            PathDeclPaths::Divergent(_) => {
                panic!("canonical template must elide to Shared(empty), not Divergent")
            }
        }
        md_codec::validate::validate_explicit_origin_required(&decoded).unwrap();
        // n=2 → two mk1 cards.
        assert_eq!(bundle.mk1.as_multi().unwrap().len(), 2);
    }

    /// The admission gate refuses `tr(sortedmulti_a)` (render gap) but admits
    /// `tr(NUMS, multi_a)` and non-taproot multisig/general.
    #[test]
    fn template_admissible_gate() {
        // tr-sortedmulti-a 2-of-2 — RENDERS since the ff4732e miniscript pin, so
        // it is admitted. This asserted the opposite, citing the "render gap":
        // `template_admissible` ends in `to_miniscript_descriptor(..).is_ok()`,
        // a pure renderability check and not a policy refusal, so the moment
        // md-codec learned to convert `Terminal::SortedMultiA` for a sole
        // tap-leaf root child the shape became admissible. Keeping the old
        // assertion would pin a gap that no longer exists.
        let (sma, _, _) = descriptor_fixture_taproot(CliTemplate::TrSortedMultiA);
        assert!(
            template_admissible(&sma),
            "tr(sortedmulti_a) renders now, so the template gate must admit it"
        );
        // tr-multi-a 2-of-2 (NUMS) — renders → admitted.
        let (ma, _, _) = descriptor_fixture_taproot(CliTemplate::TrMultiA);
        assert!(
            template_admissible(&ma),
            "tr(NUMS, multi_a) must be admitted"
        );
        // Canonical multisig — admitted.
        let (wsm, _, _) = descriptor_fixture(
            "wsh(sortedmulti(2,@0/<0;1>/*,@1/<0;1>/*))",
            crate::parse_descriptor::ScriptCtx::MultiSig,
            2,
        );
        assert!(template_admissible(&wsm), "wsh(sortedmulti) admitted");
        // General policy — admitted.
        let (gp, _) = general_policy_fixture();
        assert!(
            template_admissible(&gp),
            "wsh(or_d(...)) general policy admitted"
        );
    }

    /// Build a keyed taproot multisig descriptor for `template` (TrMultiA /
    /// TrSortedMultiA) from TREZOR_24 at two distinct BIP-48 type-3 accounts.
    fn descriptor_fixture_taproot(
        template: CliTemplate,
    ) -> (Descriptor, Vec<CosignerKeyInfo>, Vec<u8>) {
        let mnemonic = bip39::Mnemonic::parse_in(bip39::Language::English, TREZOR_24).unwrap();
        let entropy = mnemonic.to_entropy();
        let seed = mnemonic.to_seed("");
        let secp = Secp256k1::new();
        let master = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &seed).unwrap();
        let master_fp = master.fingerprint(&secp);
        let mut cosigners = Vec::with_capacity(2);
        let mut origin_paths = Vec::with_capacity(2);
        let mut pubkeys = Vec::with_capacity(2);
        let mut fps = Vec::with_capacity(2);
        for i in 0..2u8 {
            let path = DerivationPath::from_str(&format!("48'/0'/{i}'/3'")).unwrap();
            let xpriv = master.derive_priv(&secp, &path).unwrap();
            let xpub = Xpub::from_priv(&secp, &xpriv);
            cosigners.push(CosignerKeyInfo {
                xpub,
                fingerprint: master_fp,
                path: path.clone(),
                entropy: None,
                master_xpub: None,
                language: None,
                _entropy_pin: None,
            });
            origin_paths.push(derivation_path_to_origin_path(&path));
            pubkeys.push((i, md_codec::AccountKey::from_xpub(&xpub)));
            fps.push((i, master_fp.to_bytes()));
        }
        let descriptor = Descriptor {
            n: 2,
            path_decl: PathDecl {
                n: 2,
                paths: PathDeclPaths::Divergent(origin_paths),
            },
            use_site_path: UseSitePath::standard_multipath(),
            tree: template.wrapper_node(2, 2),
            tlv: TlvSection {
                use_site_path_overrides: None,
                fingerprints: Some(fps),
                pubkeys: Some(pubkeys),
                origin_path_overrides: None,
                unknown: Vec::new(),
            },
        };
        (descriptor, cosigners, entropy)
    }

    #[test]
    fn bip86_requires_a_spendable_internal_slot() {
        use md_codec::tree::InternalKey;
        let shape = |internal_key| Node {
            tag: Tag::Tr,
            body: Body::Tr {
                internal_key,
                tree: None,
            },
        };
        assert!(matches!(
            cli_template_from_tree(&shape(InternalKey::Slot(0))),
            Some(CliTemplate::Bip86)
        ));
        for key in [InternalKey::NumsPoint, InternalKey::LianaUnspendable] {
            assert!(cli_template_from_tree(&shape(key)).is_none());
        }
    }

    /// `is_order_independent_shape` distinguishes sortedmulti* (true) from
    /// multi/general (false), walking wsh/sh/tr wrappers.
    #[test]
    fn order_independent_shape_classifier() {
        let wsh = |inner: Node| Node {
            tag: Tag::Wsh,
            body: Body::Children(vec![inner]),
        };
        let leaf = |tag: Tag| Node {
            tag,
            body: Body::MultiKeys {
                k: 2,
                indices: vec![0, 1],
            },
        };
        assert!(is_order_independent_shape(&wsh(leaf(Tag::SortedMulti))));
        assert!(!is_order_independent_shape(&wsh(leaf(Tag::Multi))));
        // tr(NUMS, sortedmulti_a) → order-independent.
        let tr_sma = Node {
            tag: Tag::Tr,
            body: Body::Tr {
                internal_key: md_codec::tree::InternalKey::NumsPoint,
                tree: Some(Box::new(leaf(Tag::SortedMultiA))),
            },
        };
        assert!(is_order_independent_shape(&tr_sma));
        assert_eq!(sorted_leaf_trunk(&tr_sma), None);
        // tr(@2, sortedmulti_a) → only the leaf is; tr(@2, multi_a) → nothing is.
        let under_slot = |tag: Tag| Node {
            tag: Tag::Tr,
            body: Body::Tr {
                internal_key: md_codec::tree::InternalKey::Slot(2),
                tree: Some(Box::new(leaf(tag))),
            },
        };
        assert!(!is_order_independent_shape(&under_slot(Tag::SortedMultiA)));
        assert_eq!(sorted_leaf_trunk(&under_slot(Tag::SortedMultiA)), Some(2));
        assert_eq!(sorted_leaf_trunk(&under_slot(Tag::MultiA)), None);
        let tr_ma = Node {
            tag: Tag::Tr,
            body: Body::Tr {
                internal_key: md_codec::tree::InternalKey::NumsPoint,
                tree: Some(Box::new(leaf(Tag::MultiA))),
            },
        };
        assert!(!is_order_independent_shape(&tr_ma));
        // general policy → false.
        let or_d = wsh(Node {
            tag: Tag::OrD,
            body: Body::Children(vec![leaf(Tag::PkK), leaf(Tag::Multi)]),
        });
        assert!(!is_order_independent_shape(&or_d));
    }

    /// `wallet_policy_id_for_template` recomputes the order-sensitive id from
    /// the keyless template + resolved slots, and it is ORDER-SENSITIVE for a
    /// (non-sorted) multi: swapping the two slot keys changes the id.
    #[test]
    fn wallet_policy_id_for_template_is_order_sensitive() {
        let (descriptor, cosigners, _entropy) = descriptor_fixture(
            "wsh(multi(2,@0/<0;1>/*,@1/<0;1>/*))",
            crate::parse_descriptor::ScriptCtx::MultiSig,
            2,
        );
        let bundle = synthesize_template_descriptor(
            &descriptor,
            &cosigners,
            false,
            false,
            bip39::Language::English,
            CardTie::Wallet,
        )
        .unwrap();
        let md1_refs: Vec<&str> = bundle.md1.iter().map(|s| s.as_str()).collect();
        let template = md_codec::chunk::reassemble(&md1_refs).unwrap();

        let id_forward = wallet_policy_id_for_template(&template, &cosigners).unwrap();
        let swapped: Vec<ResolvedSlot> = vec![cosigners[1].clone(), cosigners[0].clone()];
        let id_swapped = wallet_policy_id_for_template(&template, &swapped).unwrap();
        assert_ne!(
            id_forward.as_bytes(),
            id_swapped.as_bytes(),
            "multi (order-dependent) — swapping slot keys must change the WalletPolicyId"
        );
    }

    // ------------------------------------------------------------------------
    // cycle-2 WS-A / H8 — S-TEMPLATE: the `--md1-form=template` ms1 emit loop
    // must thread the run-level `--language` (`run_language`) so a NON-English
    // seed re-emits in its real wordlist (`Payload::Mnem`), not silently as
    // English (`Payload::Entr`). Re-emitting a non-English seed's entropy as
    // English carries only the entropy, not the wordlist — English-defaulted
    // recovery then derives a DIFFERENT 512-bit BIP-39 seed → WRONG master
    // seed → unrecoverable card. The keyed path (`synthesize_descriptor`,
    // `:547`) already threads `run_language`; this pins the template twin.
    // ------------------------------------------------------------------------

    /// The funds-safety anchor (single-sig). A `language = None` slot under a
    /// non-English `run_language` (Spanish, wire code 3) emitted via
    /// `--md1-form=template` must decode to `Payload::Mnem { language: 3, .. }`
    /// — NOT `Payload::Entr` (the silent-English bug) and NOT English.
    #[test]
    fn template_singlesig_non_english_run_language_emits_mnem() {
        let (descriptor, mut cosigners, entropy) = descriptor_fixture(
            "wpkh(@0/<0;1>/*)",
            crate::parse_descriptor::ScriptCtx::SingleSig,
            1,
        );
        // Slot language UNSET → run-level `--language` is the sole carrier.
        assert!(
            cosigners[0].language.is_none(),
            "anchor: slot language unset"
        );
        cosigners[0].entropy = Some(zeroize::Zeroizing::new(entropy.clone()));

        let bundle = synthesize_template_descriptor(
            &descriptor,
            &cosigners,
            false,
            false,
            bip39::Language::Spanish,
            CardTie::Wallet,
        )
        .expect("template single-sig emits");

        let (_, payload) = ms_codec::decode(&bundle.ms1[0]).unwrap();
        match &payload {
            ms_codec::Payload::Mnem {
                language,
                entropy: e,
            } => {
                assert_eq!(
                    *language, 3,
                    "Spanish run_language must emit wire code 3 (got {language})"
                );
                assert_eq!(e, &entropy, "mnem payload carries the input entropy");
            }
            ms_codec::Payload::Entr(_) => {
                panic!("H8 BUG: template path silently re-emitted a Spanish seed as English Entr")
            }
            other => panic!("expected a Mnem ms1 payload, got {other:?}"),
        }
    }

    /// The funds-safety anchor (multisig). The SAME shared ms1 loop serves the
    /// `n >= 2` template form — pin it too so a future divergence between the
    /// single-sig and multisig template emit re-RED's. Slot 0 carries Spanish
    /// entropy; its ms1 must decode `Payload::Mnem { language: 3 }`.
    #[test]
    fn template_multisig_non_english_run_language_emits_mnem() {
        let (descriptor, mut cosigners, entropy) = descriptor_fixture(
            "wsh(sortedmulti(2,@0/<0;1>/*,@1/<0;1>/*))",
            crate::parse_descriptor::ScriptCtx::MultiSig,
            2,
        );
        assert!(
            cosigners[0].language.is_none(),
            "anchor: slot language unset"
        );
        cosigners[0].entropy = Some(zeroize::Zeroizing::new(entropy.clone()));

        let bundle = synthesize_template_descriptor(
            &descriptor,
            &cosigners,
            false,
            false,
            bip39::Language::Spanish,
            CardTie::Wallet,
        )
        .expect("template multisig emits");

        let (_, payload) = ms_codec::decode(&bundle.ms1[0]).unwrap();
        match &payload {
            ms_codec::Payload::Mnem {
                language,
                entropy: e,
            } => {
                assert_eq!(
                    *language, 3,
                    "multisig slot 0: Spanish wire code 3 (got {language})"
                );
                assert_eq!(e, &entropy);
            }
            ms_codec::Payload::Entr(_) => {
                panic!("H8 BUG: multisig template silently re-emitted Spanish as English Entr")
            }
            other => panic!("expected a Mnem ms1 payload, got {other:?}"),
        }
        // Watch-only slot 1 (entropy None) is still the "" sentinel.
        assert_eq!(
            bundle.ms1[1], "",
            "watch-only slot keeps the empty sentinel"
        );
    }

    /// COMPUTE-don't-hardcode master-fingerprint divergence (spec §1.3 / R0-M3).
    /// The `1b6aef92`(Spanish)/`73c5da0a`(English) oracle from the bughunt report
    /// is DOCUMENTATION-ONLY below — never the assertion RHS. The RED property is
    /// the DIVERGENCE: the SAME entropy through the Spanish vs English wordlist
    /// yields DIFFERENT 512-bit seeds → different master fingerprints; and the
    /// template path's reconstructed fingerprint must equal the test-COMPUTED
    /// Spanish one (proving the emitted card carries the real wordlist, so an
    /// English-defaulted recovery would NOT reproduce these keys).
    #[test]
    fn template_non_english_master_fp_diverges_from_english() {
        let (descriptor, mut cosigners, entropy) = descriptor_fixture(
            "wpkh(@0/<0;1>/*)",
            crate::parse_descriptor::ScriptCtx::SingleSig,
            1,
        );
        cosigners[0].entropy = Some(zeroize::Zeroizing::new(entropy.clone()));

        let secp = Secp256k1::new();
        // Derive both master fingerprints IN-TEST from the same entropy through
        // the two wordlists (documentation-only oracle: Spanish ~ 1b6aef92,
        // English ~ 73c5da0a — NOT used as an assertion literal).
        let fp_for = |lang: bip39::Language| {
            let m = bip39::Mnemonic::from_entropy_in(lang, &entropy).unwrap();
            let seed = m.to_seed("");
            let master = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &seed).unwrap();
            master.fingerprint(&secp)
        };
        let spanish_master_fp = fp_for(bip39::Language::Spanish);
        let english_master_fp = fp_for(bip39::Language::English);
        assert_ne!(
            spanish_master_fp, english_master_fp,
            "BIP-39 seed = PBKDF2 over the wordlist string → Spanish and English \
             entropy diverge into different master seeds"
        );

        // The template path under Spanish run_language emits a mnem card; its
        // wire language reconstructs the Spanish mnemonic, whose master fp MUST
        // equal the test-computed Spanish fp (not the English one).
        let bundle = synthesize_template_descriptor(
            &descriptor,
            &cosigners,
            false,
            false,
            bip39::Language::Spanish,
            CardTie::Wallet,
        )
        .expect("template single-sig emits");
        let (_, payload) = ms_codec::decode(&bundle.ms1[0]).unwrap();
        let (wire_lang, decoded_entropy) = match &payload {
            ms_codec::Payload::Mnem {
                language,
                entropy: e,
            } => (*language, e),
            other => panic!("H8: expected a Mnem payload for a Spanish seed, got {other:?}"),
        };
        let recovered_lang = crate::language::wire_code_to_bip39(wire_lang).unwrap();
        let recovered = bip39::Mnemonic::from_entropy_in(recovered_lang, decoded_entropy).unwrap();
        let seed = recovered.to_seed("");
        let recovered_fp = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &seed)
            .unwrap()
            .fingerprint(&secp);
        assert_eq!(
            recovered_fp, spanish_master_fp,
            "template card reconstructs the SPANISH master seed (not English)"
        );
        assert_ne!(
            recovered_fp, english_master_fp,
            "the reconstructed seed must NOT be the English one — that is the funds-loss bug"
        );
    }

    /// English regression guard — an English `run_language` slot STILL emits
    /// `Payload::Entr` (the `emit_lang == English` branch), byte-identical to
    /// today. The fix must not turn English seeds into mnem cards.
    #[test]
    fn template_english_run_language_still_emits_entr() {
        let (descriptor, mut cosigners, entropy) = descriptor_fixture(
            "wpkh(@0/<0;1>/*)",
            crate::parse_descriptor::ScriptCtx::SingleSig,
            1,
        );
        cosigners[0].entropy = Some(zeroize::Zeroizing::new(entropy.clone()));

        let bundle = synthesize_template_descriptor(
            &descriptor,
            &cosigners,
            false,
            false,
            bip39::Language::English,
            CardTie::Wallet,
        )
        .expect("template single-sig emits");

        let (_, payload) = ms_codec::decode(&bundle.ms1[0]).unwrap();
        match &payload {
            ms_codec::Payload::Entr(b) => assert_eq!(b, &entropy, "English → Entr round-trips"),
            other => panic!("English run_language must stay Entr, got {other:?}"),
        }
    }

    /// Keyed↔template parity (anti-drift) — for the SAME `(entropy,
    /// run_language)` input the template path and the keyed path produce a
    /// BYTE-IDENTICAL ms1, structurally pinning the keyed↔template symmetry so a
    /// future divergence re-RED's. Run for both English (Entr) and Spanish (Mnem).
    #[test]
    fn template_keyed_ms1_parity_across_languages() {
        for lang in [bip39::Language::English, bip39::Language::Spanish] {
            let (descriptor, mut cosigners, entropy) = descriptor_fixture_with_bound_origins(
                "wpkh(@0/<0;1>/*)",
                crate::parse_descriptor::ScriptCtx::SingleSig,
                1,
            );
            cosigners[0].entropy = Some(zeroize::Zeroizing::new(entropy.clone()));

            let keyed = synthesize_descriptor(
                &descriptor,
                &cosigners,
                false,
                lang,
                Md1Form::Policy,
                CardTie::Wallet,
            )
            .expect("keyed path emits");
            let templated = synthesize_template_descriptor(
                &descriptor,
                &cosigners,
                false,
                false,
                lang,
                CardTie::Wallet,
            )
            .expect("template path emits");

            assert_eq!(
                keyed.ms1, templated.ms1,
                "keyed and template ms1 must be byte-identical for run_language={lang:?}"
            );
        }
    }
}
