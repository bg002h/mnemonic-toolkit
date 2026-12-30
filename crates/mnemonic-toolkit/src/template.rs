//! `--scheme` clap enum + origin paths + md1 wrapper construction.
//!
//! Realizes SPEC §2.1.3 (10 templates: 4 single-sig + 6 multisig), §4.2
//! (origin paths), §4.6.3 (per-template wrapper tag + body).

use crate::network::CliNetwork;
use crate::parse::MultisigPathFamily;
use bitcoin::bip32::DerivationPath;
use clap::ValueEnum;
use md_codec::origin_path::{OriginPath, PathComponent};
use md_codec::tag::Tag;
use md_codec::tree::{Body, Node};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliTemplate {
    #[value(name = "bip44")]
    Bip44,
    #[value(name = "bip49")]
    Bip49,
    #[value(name = "bip84")]
    Bip84,
    #[value(name = "bip86")]
    Bip86,
    /// `wsh(multi(K,@0,...,@N-1))` — segwit unsorted multisig.
    #[value(name = "wsh-multi")]
    WshMulti,
    /// `wsh(sortedmulti(K,@0,...,@N-1))` — segwit sorted multisig.
    #[value(name = "wsh-sortedmulti")]
    WshSortedMulti,
    /// `sh(wsh(multi(K,...)))` — nested-segwit unsorted multisig.
    #[value(name = "sh-wsh-multi")]
    ShWshMulti,
    /// `sh(wsh(sortedmulti(K,...)))` — nested-segwit sorted multisig.
    #[value(name = "sh-wsh-sortedmulti")]
    ShWshSortedMulti,
    /// `tr(multi_a(K,@0,...,@N-1))` — taproot unsorted multisig (script-path leaf).
    #[value(name = "tr-multi-a")]
    TrMultiA,
    /// `tr(sortedmulti_a(K,@0,...,@N-1))` — taproot sorted multisig (script-path leaf).
    #[value(name = "tr-sortedmulti-a")]
    TrSortedMultiA,
}

impl CliTemplate {
    /// True if this template is a multisig wrapper (Phase B v0.2).
    pub fn is_multisig(&self) -> bool {
        matches!(
            self,
            CliTemplate::WshMulti
                | CliTemplate::WshSortedMulti
                | CliTemplate::ShWshMulti
                | CliTemplate::ShWshSortedMulti
                | CliTemplate::TrMultiA
                | CliTemplate::TrSortedMultiA,
        )
    }

    /// BIP-32 origin path for this (template, network, account) cell — single-sig only.
    /// Multisig templates don't have a fixed single origin path; callers must use
    /// `MultisigPathFamily::default_origin_path` instead.
    pub fn origin_path_str(&self, network: CliNetwork, account: u32) -> String {
        let purpose = match self {
            CliTemplate::Bip44 => 44,
            CliTemplate::Bip49 => 49,
            CliTemplate::Bip84 => 84,
            CliTemplate::Bip86 => 86,
            // Multisig templates default to BIP-87 path m/87'/coin'/account'
            // (used only by single-sig consumers and engraving-card defaults).
            _ => 87,
        };
        format!("m/{purpose}'/{}'/{}'", network.coin_type(), account)
    }

    /// Parsed BIP-32 derivation path for use with `bitcoin::bip32`.
    pub fn derivation_path(&self, network: CliNetwork, account: u32) -> DerivationPath {
        DerivationPath::from_str(&self.origin_path_str(network, account))
            .expect("template paths are well-formed by construction")
    }

    /// md-codec OriginPath for this (template, network, account) cell.
    /// Used in PathDeclPaths::Shared(...) for synthesize.rs.
    pub fn md_origin_path(&self, network: CliNetwork, account: u32) -> OriginPath {
        let purpose: u32 = match self {
            CliTemplate::Bip44 => 44,
            CliTemplate::Bip49 => 49,
            CliTemplate::Bip84 => 84,
            CliTemplate::Bip86 => 86,
            _ => 87,
        };
        OriginPath {
            components: vec![
                PathComponent {
                    hardened: true,
                    value: purpose,
                },
                PathComponent {
                    hardened: true,
                    value: network.coin_type(),
                },
                PathComponent {
                    hardened: true,
                    value: account,
                },
            ],
        }
    }

    /// md-codec wrapper Node for this template (SPEC §4.6.3).
    /// Single-sig variants ignore `k`/`n` (assert n==1); multisig variants
    /// construct `Body::MultiKeys { k, indices: 0..n }` per md-codec SPEC v0.30 §4.
    pub fn wrapper_node(&self, k: u8, n: usize) -> Node {
        match self {
            CliTemplate::Bip44 => {
                debug_assert_eq!(n, 1);
                debug_assert_eq!(k, 1);
                Node {
                    tag: Tag::Pkh,
                    body: Body::KeyArg { index: 0 },
                }
            }
            CliTemplate::Bip49 => {
                debug_assert_eq!(n, 1);
                debug_assert_eq!(k, 1);
                Node {
                    tag: Tag::Sh,
                    body: Body::Children(vec![Node {
                        tag: Tag::Wpkh,
                        body: Body::KeyArg { index: 0 },
                    }]),
                }
            }
            CliTemplate::Bip84 => {
                debug_assert_eq!(n, 1);
                debug_assert_eq!(k, 1);
                Node {
                    tag: Tag::Wpkh,
                    body: Body::KeyArg { index: 0 },
                }
            }
            CliTemplate::Bip86 => {
                debug_assert_eq!(n, 1);
                debug_assert_eq!(k, 1);
                Node {
                    tag: Tag::Tr,
                    body: Body::Tr {
                        // BIP-86 single-sig uses the user's real key (@0) as
                        // the internal key — never the BIP-341 NUMS H-point.
                        // (md-codec 0.46.0: `InternalKey::Slot(0)` replaces the
                        // former `is_nums: false, key_index: 0` pair.)
                        internal_key: md_codec::tree::InternalKey::Slot(0),
                        tree: None,
                    },
                }
            }
            CliTemplate::WshMulti | CliTemplate::WshSortedMulti => {
                let inner_tag = if matches!(self, CliTemplate::WshMulti) {
                    Tag::Multi
                } else {
                    Tag::SortedMulti
                };
                Node {
                    tag: Tag::Wsh,
                    body: Body::Children(vec![Node {
                        tag: inner_tag,
                        body: Body::MultiKeys {
                            k,
                            indices: (0..n as u8).collect(),
                        },
                    }]),
                }
            }
            CliTemplate::ShWshMulti | CliTemplate::ShWshSortedMulti => {
                let inner_tag = if matches!(self, CliTemplate::ShWshMulti) {
                    Tag::Multi
                } else {
                    Tag::SortedMulti
                };
                let wsh = Node {
                    tag: Tag::Wsh,
                    body: Body::Children(vec![Node {
                        tag: inner_tag,
                        body: Body::MultiKeys {
                            k,
                            indices: (0..n as u8).collect(),
                        },
                    }]),
                };
                Node {
                    tag: Tag::Sh,
                    body: Body::Children(vec![wsh]),
                }
            }
            CliTemplate::TrMultiA | CliTemplate::TrSortedMultiA => {
                let inner_tag = if matches!(self, CliTemplate::TrMultiA) {
                    Tag::MultiA
                } else {
                    Tag::SortedMultiA
                };
                Node {
                    tag: Tag::Tr,
                    body: Body::Tr {
                        // BIP-388 script-path-only multisig: the taproot
                        // key-path internal key is the provably-unspendable
                        // BIP-341 NUMS H-point (`InternalKey::NumsPoint`, wire
                        // kind 0 -- NOT md-codec 0.46.0's `LianaUnspendable`),
                        // so spends can only go through the
                        // `multi_a`/`sortedmulti_a` script leaf.
                        // (v0.48.0 — FOLLOWUP `toolkit-trmultia-nums-internal-key`
                        // resolved; before v0.48.0 this emitted is_nums:false /
                        // cosigner @0 as the internal key, a non-standard shape.)
                        internal_key: md_codec::tree::InternalKey::NumsPoint,
                        tree: Some(Box::new(Node {
                            tag: inner_tag,
                            body: Body::MultiKeys {
                                k,
                                indices: (0..n as u8).collect(),
                            },
                        })),
                    },
                }
            }
        }
    }

    #[allow(dead_code)]
    /// BIP-48 script_type component (1=sh-wsh, 2=wsh, 3=tr-multi-a). `None` for
    /// non-multisig templates. SPEC §4.1 multisig path derivation.
    pub fn bip48_script_type(&self) -> Option<u32> {
        match self {
            CliTemplate::ShWshMulti | CliTemplate::ShWshSortedMulti => Some(1),
            CliTemplate::WshMulti | CliTemplate::WshSortedMulti => Some(2),
            CliTemplate::TrMultiA | CliTemplate::TrSortedMultiA => Some(3),
            _ => None,
        }
    }

    /// Advisory when this (template, family) combo will derive at a BIP-48
    /// script-type component that BIP-48 does not standardize.
    ///
    /// BIP-48 defines only `1'` (sh-wsh) and `2'` (wsh). The toolkit also
    /// supports taproot multisig, which `bip48_script_type` maps to `3'` —
    /// a toolkit convention, NOT part of BIP-48. We honor an explicit
    /// `--multisig-path-family bip48` for taproot (deriving at
    /// `m/48'/<coin>'/<account>'/3'`) rather than refusing it, but emit this
    /// stderr advisory so the user knows the `3'` path is non-standard
    /// (resolves FOLLOWUP `multisig-tr-bip48-script-type-3-policy`: bless +
    /// warn). Returns `Some(message)` only for taproot multisig under the
    /// `bip48` family; `None` for every standardized combo (1'/2'), for the
    /// `bip87` family, and for single-sig.
    pub fn bip48_nonstandard_script_type_warning(
        &self,
        family: MultisigPathFamily,
    ) -> Option<&'static str> {
        if family == MultisigPathFamily::Bip48 && self.bip48_script_type() == Some(3) {
            Some(
                "warning: taproot multisig under --multisig-path-family bip48 derives at \
                 m/48'/<coin>'/<account>'/3'; BIP-48 standardizes only script-type 1' (sh-wsh) \
                 and 2' (wsh), so the 3' (taproot) component is a toolkit convention, not part of \
                 BIP-48. Use --multisig-path-family bip87 (m/87'/<coin>'/<account>') for a \
                 standardized taproot multisig path.",
            )
        } else {
            None
        }
    }

    pub fn human_name(&self) -> &'static str {
        match self {
            CliTemplate::Bip44 => "bip44",
            CliTemplate::Bip49 => "bip49",
            CliTemplate::Bip84 => "bip84",
            CliTemplate::Bip86 => "bip86",
            CliTemplate::WshMulti => "wsh-multi",
            CliTemplate::WshSortedMulti => "wsh-sortedmulti",
            CliTemplate::ShWshMulti => "sh-wsh-multi",
            CliTemplate::ShWshSortedMulti => "sh-wsh-sortedmulti",
            CliTemplate::TrMultiA => "tr-multi-a",
            CliTemplate::TrSortedMultiA => "tr-sortedmulti-a",
        }
    }
}

/// Default origin for an `@N` that a NON-canonical descriptor leaves without
/// one (`bundle --descriptor`, `verify-bundle --descriptor`, `xpub-search`).
/// Brian's ruling of 2026-11-25 (BIP defaults): BIP-48 only where BIP-48
/// names the script type, BIP-87 for everything else.
///
/// - BIP-48 (§Script): "Currently the only script types covered by this BIP
///   are Native Segwit (p2wsh) and Nested Segwit (p2sh-p2wsh)", with
///   "`1'`: Nested Segwit (p2sh-p2wsh)" and "`2'`: Native Segwit (p2wsh)".
///   So `sh(wsh(...))` takes `m/48'/c'/a'/1'` and `wsh(...)` `m/48'/c'/a'/2'`.
/// - BIP-87 (Backwards Compatibility): "Any script that is supported by
///   descriptors (and the specific wallet implementation) is compatible with
///   this BIP." Path `m/87'/c'/a'`, with "Coin type `0` for mainnet and `1`
///   for testnets (testnet, regtest, and signet)". It covers what BIP-48 does
///   not: legacy bare P2SH (`sh(multi)`, `sh(sortedmulti)`, other `sh(...)`
///   that is not `sh(wsh)`) and taproot multisig. BIP-48 defines no `3'`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultOriginFamily {
    /// `m/48'/<coin>'/<account>'/<script_type>'`.
    Bip48 { script_type: u32 },
    /// `m/87'/<coin>'/<account>'`.
    Bip87,
}

impl DefaultOriginFamily {
    /// The family for an md-codec descriptor tree (root tag and, for `sh`, its
    /// single child).
    pub fn for_md_tree(tree: &Node) -> Self {
        match (&tree.tag, &tree.body) {
            (Tag::Sh, Body::Children(c)) if c.len() == 1 && c[0].tag == Tag::Wsh => {
                Self::Bip48 { script_type: 1 }
            }
            (Tag::Sh, _) | (Tag::Tr, _) => Self::Bip87,
            _ => Self::Bip48 { script_type: 2 },
        }
    }

    /// The default origin as an md-codec [`OriginPath`].
    pub fn origin_path(&self, network: CliNetwork, account: u32) -> OriginPath {
        let h = |value: u32| PathComponent {
            hardened: true,
            value,
        };
        let components = match self {
            Self::Bip48 { script_type } => {
                vec![h(48), h(network.coin_type()), h(account), h(*script_type)]
            }
            Self::Bip87 => vec![h(87), h(network.coin_type()), h(account)],
        };
        OriginPath { components }
    }

    /// The default origin as `m/...`.
    pub fn path_string(&self, network: CliNetwork, account: u32) -> String {
        match self {
            Self::Bip48 { script_type } => {
                MultisigPathFamily::Bip48.default_origin_path(network, account, *script_type)
            }
            Self::Bip87 => MultisigPathFamily::Bip87.default_origin_path(network, account, 0),
        }
    }

    /// The default origin as a [`DerivationPath`].
    pub fn derivation_path(&self, network: CliNetwork, account: u32) -> DerivationPath {
        DerivationPath::from_str(&self.path_string(network, account))
            .expect("default origin paths are well-formed")
    }

    /// Short name for notices.
    pub fn label(&self) -> &'static str {
        match self {
            Self::Bip48 { .. } => "BIP-48 cosigner path",
            Self::Bip87 => "BIP-87",
        }
    }
}

/// Whether `tree` references two or more distinct keys (distinct `@N`
/// placeholders: a key slot, a multi-family index list or a taproot internal
/// key; the NUMS point and Liana's derived unspendable key are not keys).
///
/// This is the toolkit's test for "multisig" when it chooses a default origin.
/// The BIP-87 default (Brian's ruling of 2026-11-26,
/// `tk-bh1125-tr-tree-bip87-scope`; BIP-87: "it is best to restrict this
/// script-agnostic hierarchy to multisignature wallets only") and the BIP-48
/// default (`tk-bh1125-rr1-m3-bip48-thresh-scope`) apply only to such trees.
/// Brian, 2026-11-26 17:27Z: the fragments do not decide it, the keys do:
/// `thresh(2,pk(A),pk(B),after(..))` and `tr(NUMS,{pk(A),pk(B)})` are
/// multisig, `thresh(1,pk(A),after(..),older(..))` is not.
pub fn tree_has_multiple_keys(tree: &Node) -> bool {
    let mut keys = std::collections::BTreeSet::new();
    collect_key_indices(tree, &mut keys);
    keys.len() >= 2
}

fn collect_key_indices(tree: &Node, keys: &mut std::collections::BTreeSet<u8>) {
    match &tree.body {
        Body::KeyArg { index } => {
            keys.insert(*index);
        }
        Body::MultiKeys { indices, .. } => keys.extend(indices.iter().copied()),
        Body::Children(c) | Body::Variable { children: c, .. } => {
            for child in c {
                collect_key_indices(child, keys);
            }
        }
        Body::Tr { internal_key, tree } => {
            if let md_codec::tree::InternalKey::Slot(i) = internal_key {
                keys.insert(*i);
            }
            if let Some(t) = tree {
                collect_key_indices(t, keys);
            }
        }
        Body::Hash256Body(_) | Body::Hash160Body(_) | Body::Timelock(_) | Body::Empty => {}
    }
}

#[cfg(test)]
mod tests {

    /// A second valid secp256k1 point for a fixture that needs two DISTINCT
    /// slot keys. Keeps the chain code, swaps the point: only the key has to
    /// differ for `DuplicateKeySlots`, and reusing the chain code keeps the
    /// fixture's shape otherwise identical to what it was.
    fn second_slot_key(first: &[u8; 65]) -> [u8; 65] {
        let secp = bitcoin::secp256k1::Secp256k1::new();
        let mut sk_bytes = [0u8; 32];
        sk_bytes[31] = 2;
        let sk = bitcoin::secp256k1::SecretKey::from_slice(&sk_bytes)
            .expect("a small non-zero scalar is a valid secret key");
        let pk = bitcoin::secp256k1::PublicKey::from_secret_key(&secp, &sk);
        let mut out = *first;
        out[32..].copy_from_slice(&pk.serialize());
        out
    }
    use super::*;

    #[test]
    fn bip48_nonstandard_warning_only_for_taproot_under_bip48() {
        // Taproot multisig + bip48 → warns (derives at the non-standard 3').
        assert!(CliTemplate::TrMultiA
            .bip48_nonstandard_script_type_warning(MultisigPathFamily::Bip48)
            .is_some());
        assert!(CliTemplate::TrSortedMultiA
            .bip48_nonstandard_script_type_warning(MultisigPathFamily::Bip48)
            .is_some());
        // Taproot under the default bip87 family → no warning (m/87' path).
        assert!(CliTemplate::TrSortedMultiA
            .bip48_nonstandard_script_type_warning(MultisigPathFamily::Bip87)
            .is_none());
        // Standardized bip48 script-types (1' sh-wsh, 2' wsh) → no warning.
        assert!(CliTemplate::WshSortedMulti
            .bip48_nonstandard_script_type_warning(MultisigPathFamily::Bip48)
            .is_none());
        assert!(CliTemplate::ShWshSortedMulti
            .bip48_nonstandard_script_type_warning(MultisigPathFamily::Bip48)
            .is_none());
        // Single-sig → no warning under any family.
        assert!(CliTemplate::Bip86
            .bip48_nonstandard_script_type_warning(MultisigPathFamily::Bip48)
            .is_none());
    }

    #[test]
    fn origin_path_strings() {
        assert_eq!(
            CliTemplate::Bip44.origin_path_str(CliNetwork::Mainnet, 0),
            "m/44'/0'/0'"
        );
        assert_eq!(
            CliTemplate::Bip49.origin_path_str(CliNetwork::Testnet, 0),
            "m/49'/1'/0'"
        );
        assert_eq!(
            CliTemplate::Bip84.origin_path_str(CliNetwork::Signet, 0),
            "m/84'/1'/0'"
        );
        assert_eq!(
            CliTemplate::Bip86.origin_path_str(CliNetwork::Regtest, 0),
            "m/86'/1'/0'"
        );
    }

    #[test]
    fn md_origin_path_components() {
        let op = CliTemplate::Bip84.md_origin_path(CliNetwork::Mainnet, 0);
        assert_eq!(op.components.len(), 3);
        assert_eq!(op.components[0].value, 84);
        assert!(op.components[0].hardened);
        assert_eq!(op.components[1].value, 0); // mainnet coin
        assert_eq!(op.components[2].value, 0); // account
    }

    #[test]
    fn origin_path_with_nonzero_account() {
        assert_eq!(
            CliTemplate::Bip84.origin_path_str(CliNetwork::Mainnet, 5),
            "m/84'/0'/5'"
        );
        let op = CliTemplate::Bip84.md_origin_path(CliNetwork::Mainnet, 5);
        assert_eq!(op.components[2].value, 5);
        assert!(op.components[2].hardened);
    }

    #[test]
    fn wrapper_nodes_per_template() {
        assert!(matches!(
            CliTemplate::Bip44.wrapper_node(1, 1).tag,
            Tag::Pkh
        ));
        assert!(matches!(CliTemplate::Bip49.wrapper_node(1, 1).tag, Tag::Sh));
        assert!(matches!(
            CliTemplate::Bip84.wrapper_node(1, 1).tag,
            Tag::Wpkh
        ));
        assert!(matches!(CliTemplate::Bip86.wrapper_node(1, 1).tag, Tag::Tr));
    }

    #[test]
    fn bip49_nests_wpkh_under_sh() {
        let n = CliTemplate::Bip49.wrapper_node(1, 1);
        if let Body::Children(children) = &n.body {
            assert_eq!(children.len(), 1);
            assert!(matches!(children[0].tag, Tag::Wpkh));
            assert!(matches!(children[0].body, Body::KeyArg { index: 0 }));
        } else {
            panic!("bip49 should nest wpkh under sh via Body::Children");
        }
    }

    #[test]
    fn bip86_uses_body_tr_keypath_only() {
        let n = CliTemplate::Bip86.wrapper_node(1, 1);
        assert!(matches!(
            n.body,
            Body::Tr {
                internal_key: md_codec::tree::InternalKey::Slot(0),
                tree: None
            }
        ));
    }

    #[test]
    fn multisig_predicate_correct() {
        assert!(!CliTemplate::Bip44.is_multisig());
        assert!(!CliTemplate::Bip86.is_multisig());
        assert!(CliTemplate::WshMulti.is_multisig());
        assert!(CliTemplate::WshSortedMulti.is_multisig());
        assert!(CliTemplate::ShWshMulti.is_multisig());
        assert!(CliTemplate::ShWshSortedMulti.is_multisig());
        assert!(CliTemplate::TrMultiA.is_multisig());
        assert!(CliTemplate::TrSortedMultiA.is_multisig());
    }

    #[test]
    fn wsh_sortedmulti_2_of_3_shape() {
        let n = CliTemplate::WshSortedMulti.wrapper_node(2, 3);
        assert!(matches!(n.tag, Tag::Wsh));
        let Body::Children(ref children) = n.body else {
            panic!("wsh body must be Children");
        };
        assert_eq!(children.len(), 1);
        assert!(matches!(children[0].tag, Tag::SortedMulti));
        let Body::MultiKeys { k, ref indices } = children[0].body else {
            panic!("inner sortedmulti body must be MultiKeys");
        };
        assert_eq!(k, 2);
        assert_eq!(indices.len(), 3);
        for (i, idx) in indices.iter().enumerate() {
            assert_eq!(*idx as usize, i);
        }
    }

    #[test]
    fn sh_wsh_sortedmulti_2_of_2_shape() {
        let n = CliTemplate::ShWshSortedMulti.wrapper_node(2, 2);
        assert!(matches!(n.tag, Tag::Sh));
        let Body::Children(ref sh_children) = n.body else {
            panic!("sh body must be Children");
        };
        assert_eq!(sh_children.len(), 1);
        assert!(matches!(sh_children[0].tag, Tag::Wsh));
    }

    #[test]
    fn tr_multi_a_2_of_2_shape() {
        let n = CliTemplate::TrMultiA.wrapper_node(2, 2);
        assert!(matches!(n.tag, Tag::Tr));
        let Body::Tr {
            internal_key,
            ref tree,
        } = n.body
        else {
            panic!("tr body must be Tr");
        };
        assert_eq!(
            internal_key,
            md_codec::tree::InternalKey::NumsPoint,
            "TrMultiA wrapper emits the NUMS internal key (BIP-388 script-path-only)"
        );
        let leaf = tree.as_deref().expect("tr-multi-a must have tree");
        assert!(matches!(leaf.tag, Tag::MultiA));
    }

    /// Phase B.1 mini-spike (resolves L-2 from PLAN r1 review):
    /// a TrSortedMultiA 2-of-2 wrapper round-trips through md-codec's
    /// chunk::split + chunk::reassemble and yields `is_wallet_policy() == true`.
    #[test]
    fn tr_sortedmulti_a_2_of_2_round_trips_via_md_codec() {
        use md_codec::origin_path::{PathDecl, PathDeclPaths};
        use md_codec::use_site_path::UseSitePath;
        use md_codec::{Descriptor, TlvSection};

        // Canonical 65-byte synthetic xpub filler from md-codec's
        // one_test_xpub_bytes() — chain_code = [0x42; 32], pubkey = SEC1
        // compressed secp256k1 generator G (passes validate_xpub_bytes).
        let mut xpub_bytes = [0u8; 65];
        xpub_bytes[0..32].copy_from_slice(&[0x42; 32]);
        xpub_bytes[32] = 0x02;
        xpub_bytes[33..].copy_from_slice(&[
            0x79, 0xBE, 0x66, 0x7E, 0xF9, 0xDC, 0xBB, 0xAC, 0x55, 0xA0, 0x62, 0x95, 0xCE, 0x87,
            0x0B, 0x07, 0x02, 0x9B, 0xFC, 0xDB, 0x2D, 0xCE, 0x28, 0xD9, 0x59, 0xF2, 0x81, 0x5B,
            0x16, 0xF8, 0x17, 0x98,
        ]);

        // 2-of-2 tr-sortedmulti-a wrapper.
        let tree = CliTemplate::TrSortedMultiA.wrapper_node(2, 2);

        // Build descriptor with 2 xpubs (both copies of the same valid 65-byte
        // filler — chain_code prefix is unvalidated, so distinct entries are
        // allowed even at the same content).
        let path = OriginPath {
            components: vec![
                PathComponent {
                    hardened: true,
                    value: 48,
                },
                PathComponent {
                    hardened: true,
                    value: 0,
                },
                PathComponent {
                    hardened: true,
                    value: 0,
                },
                PathComponent {
                    hardened: true,
                    value: 2,
                },
            ],
        };

        let descriptor = Descriptor {
            n: 2,
            path_decl: PathDecl {
                n: 2,
                paths: PathDeclPaths::Shared(path),
            },
            use_site_path: UseSitePath::standard_multipath(),
            tree,
            tlv: TlvSection {
                use_site_path_overrides: None,
                fingerprints: Some(vec![
                    (0, [0xAA, 0xBB, 0xCC, 0xDD]),
                    (1, [0x11, 0x22, 0x33, 0x44]),
                ]),
                // DISTINCT points per slot. The same filler used to sit in
                // both, which md-codec 0.43's `DuplicateKeySlots` now refuses
                // to encode -- rightly: identical keys at an identical
                // use-site make the script `multi(k, K, K)`, satisfiable k
                // times by one signer. Nothing here tests key repetition, so
                // the fixture just needed two keys.
                pubkeys: Some(vec![
                    (0, md_codec::AccountKey::with_unknown_parent(xpub_bytes)),
                    (
                        1,
                        md_codec::AccountKey::with_unknown_parent(second_slot_key(&xpub_bytes)),
                    ),
                ]),
                origin_path_overrides: None,
                unknown: Vec::new(),
            },
        };

        let strings = md_codec::chunk::split(&descriptor)
            .expect("chunk::split must accept tr-sortedmulti-a 2-of-2");
        let strs: Vec<&str> = strings.iter().map(|s| s.as_str()).collect();
        let recovered = md_codec::chunk::reassemble(&strs)
            .expect("chunk::reassemble must accept tr-sortedmulti-a 2-of-2");
        assert!(
            recovered.is_wallet_policy(),
            "tr-sortedmulti-a 2-of-2 round-trip must be wallet-policy"
        );

        // v0.48.0 (`toolkit-trmultia-nums-internal-key`): the NUMS internal-key
        // flag must SURVIVE the md1 wire round-trip (encode→split→reassemble).
        let Body::Tr { internal_key, .. } = recovered.tree.body else {
            panic!("recovered tr body must be Tr");
        };
        assert_eq!(
            internal_key,
            md_codec::tree::InternalKey::NumsPoint,
            "the wire round-trip must preserve the BIP-388 NUMS internal key"
        );

        // THE GAP THIS USED TO PIN HAS CLOSED, and the pin is what said so.
        //
        // It asserted that tr-sortedmulti-a "still cannot render to a
        // descriptor — rust-miniscript v13 has no `Terminal::SortedMultiA`
        // fragment". That was true when written. The workspace's
        // `[patch.crates-io]` miniscript rev `ff4732e` carries the fragment,
        // and md-codec converts it for a sole tap-leaf root child
        // (`to_miniscript.rs`: "Writable at all only since the ff4732e pin").
        // So the shape renders now, and asserting it still fails would pin a
        // limitation that no longer exists — which is how a stale pin starts
        // hiding the next defect.
        //
        // Inverted rather than deleted: the rendered form is still worth
        // pinning, because what it renders TO is the thing a coordinator reads.
        let rendered = md_codec::to_miniscript::to_miniscript_descriptor(&recovered, 0)
            .expect("tr-sortedmulti-a renders since the ff4732e miniscript pin");
        let text = rendered.to_string();
        assert!(
            text.contains("sortedmulti_a("),
            "rendered tr-sortedmulti-a must keep the sortedmulti_a leaf, got {text}"
        );
    }

    /// v0.48.0 (`toolkit-trmultia-nums-internal-key`) — the GATING wire pin:
    /// a tr-multi-a bundle's md1 round-trips AND renders `tr(NUMS, multi_a(…))`
    /// with the BIP-341 NUMS H-point as the internal key (NOT cosigner @0).
    /// Mirrors the empirical before/after in SPEC_trmultia_nums_internal_key.md.
    #[test]
    fn tr_multi_a_2_of_2_renders_nums_internal_key() {
        use md_codec::origin_path::{PathDecl, PathDeclPaths};
        use md_codec::use_site_path::UseSitePath;
        use md_codec::{Descriptor, TlvSection};

        // Same canonical 65-byte synthetic xpub filler as the round-trip test.
        let mut xpub_bytes = [0u8; 65];
        xpub_bytes[0..32].copy_from_slice(&[0x42; 32]);
        xpub_bytes[32] = 0x02;
        xpub_bytes[33..].copy_from_slice(&[
            0x79, 0xBE, 0x66, 0x7E, 0xF9, 0xDC, 0xBB, 0xAC, 0x55, 0xA0, 0x62, 0x95, 0xCE, 0x87,
            0x0B, 0x07, 0x02, 0x9B, 0xFC, 0xDB, 0x2D, 0xCE, 0x28, 0xD9, 0x59, 0xF2, 0x81, 0x5B,
            0x16, 0xF8, 0x17, 0x98,
        ]);

        let tree = CliTemplate::TrMultiA.wrapper_node(2, 2);
        // Source-level: the wrapper emits the NUMS internal key.
        let Body::Tr { internal_key, .. } = tree.body else {
            panic!("tr-multi-a body must be Tr");
        };
        assert_eq!(
            internal_key,
            md_codec::tree::InternalKey::NumsPoint,
            "tr-multi-a wrapper_node must emit the NUMS internal key"
        );

        let path = OriginPath {
            components: vec![
                PathComponent {
                    hardened: true,
                    value: 48,
                },
                PathComponent {
                    hardened: true,
                    value: 0,
                },
                PathComponent {
                    hardened: true,
                    value: 0,
                },
                PathComponent {
                    hardened: true,
                    value: 2,
                },
            ],
        };
        let descriptor = Descriptor {
            n: 2,
            path_decl: PathDecl {
                n: 2,
                paths: PathDeclPaths::Shared(path),
            },
            use_site_path: UseSitePath::standard_multipath(),
            tree: CliTemplate::TrMultiA.wrapper_node(2, 2),
            tlv: TlvSection {
                use_site_path_overrides: None,
                fingerprints: Some(vec![
                    (0, [0xAA, 0xBB, 0xCC, 0xDD]),
                    (1, [0x11, 0x22, 0x33, 0x44]),
                ]),
                // DISTINCT points per slot. The same filler used to sit in
                // both, which md-codec 0.43's `DuplicateKeySlots` now refuses
                // to encode -- rightly: identical keys at an identical
                // use-site make the script `multi(k, K, K)`, satisfiable k
                // times by one signer. Nothing here tests key repetition, so
                // the fixture just needed two keys.
                pubkeys: Some(vec![
                    (0, md_codec::AccountKey::with_unknown_parent(xpub_bytes)),
                    (
                        1,
                        md_codec::AccountKey::with_unknown_parent(second_slot_key(&xpub_bytes)),
                    ),
                ]),
                origin_path_overrides: None,
                unknown: Vec::new(),
            },
        };

        // Wire round-trip preserves NUMS.
        let strings = md_codec::chunk::split(&descriptor).expect("split tr-multi-a");
        let strs: Vec<&str> = strings.iter().map(|s| s.as_str()).collect();
        let recovered = md_codec::chunk::reassemble(&strs).expect("reassemble tr-multi-a");
        let Body::Tr { internal_key, .. } = recovered.tree.body else {
            panic!("recovered tr body must be Tr");
        };
        assert_eq!(
            internal_key,
            md_codec::tree::InternalKey::NumsPoint,
            "wire round-trip must preserve the NUMS internal key"
        );

        // Rendering pin: tr-multi-a renders `tr(NUMS, multi_a(…))` — the internal
        // key is the BIP-341 NUMS H-point, NOT cosigner @0.
        let desc = md_codec::to_miniscript::to_miniscript_descriptor(&recovered, 0)
            .expect("tr-multi-a must render (MultiA is supported)");
        let s = desc.to_string();
        assert!(
            s.contains("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0"),
            "internal key must be the NUMS H-point; got: {s}"
        );
        assert!(s.contains("multi_a("), "leaf must be multi_a; got: {s}");
    }

    // Review rulings2-r1 N-2: `tree_has_multiple_keys` counts DISTINCT `@N`
    // across every body that carries keys.
    mod tree_has_multiple_keys {
        use super::super::tree_has_multiple_keys;
        use md_codec::tag::Tag;
        use md_codec::tree::{Body, InternalKey, Node};

        fn pk(i: u8) -> Node {
            Node {
                tag: Tag::PkK,
                body: Body::KeyArg { index: i },
            }
        }
        fn node(tag: Tag, children: Vec<Node>) -> Node {
            Node {
                tag,
                body: Body::Children(children),
            }
        }
        fn multi(tag: Tag, k: u8, indices: Vec<u8>) -> Node {
            Node {
                tag,
                body: Body::MultiKeys { k, indices },
            }
        }
        fn tr(internal_key: InternalKey, tree: Option<Node>) -> Node {
            Node {
                tag: Tag::Tr,
                body: Body::Tr {
                    internal_key,
                    tree: tree.map(Box::new),
                },
            }
        }
        fn older() -> Node {
            Node {
                tag: Tag::Older,
                body: Body::Timelock(144),
            }
        }

        #[test]
        fn repeated_index_counts_once() {
            let t = node(
                Tag::Wsh,
                vec![node(
                    Tag::OrD,
                    vec![pk(0), node(Tag::AndV, vec![pk(0), older()])],
                )],
            );
            assert!(!tree_has_multiple_keys(&t));
            let t = node(
                Tag::Wsh,
                vec![node(
                    Tag::OrD,
                    vec![pk(0), node(Tag::AndV, vec![pk(1), older()])],
                )],
            );
            assert!(tree_has_multiple_keys(&t));
        }

        #[test]
        fn multi_lists_count_distinct_indices() {
            for tag in [Tag::Multi, Tag::SortedMulti, Tag::MultiA, Tag::SortedMultiA] {
                assert!(!tree_has_multiple_keys(&node(
                    Tag::Wsh,
                    vec![multi(tag, 1, vec![0])]
                )));
                assert!(!tree_has_multiple_keys(&node(
                    Tag::Wsh,
                    vec![multi(tag, 1, vec![0, 0])]
                )));
                assert!(tree_has_multiple_keys(&node(
                    Tag::Wsh,
                    vec![multi(tag, 1, vec![0, 1])]
                )));
            }
        }

        #[test]
        fn unspendable_internal_keys_are_not_keys() {
            for ik in [InternalKey::NumsPoint, InternalKey::LianaUnspendable] {
                assert!(!tree_has_multiple_keys(&tr(ik, Some(pk(0)))));
                assert!(!tree_has_multiple_keys(&tr(
                    ik,
                    Some(multi(Tag::MultiA, 1, vec![0]))
                )));
                assert!(tree_has_multiple_keys(&tr(
                    ik,
                    Some(node(Tag::TapTree, vec![pk(0), pk(1)]))
                )));
            }
        }

        #[test]
        fn slot_internal_key_counts_and_a_same_index_leaf_does_not_add() {
            assert!(!tree_has_multiple_keys(&tr(InternalKey::Slot(0), None)));
            assert!(!tree_has_multiple_keys(&tr(
                InternalKey::Slot(0),
                Some(pk(0))
            )));
            assert!(tree_has_multiple_keys(&tr(
                InternalKey::Slot(0),
                Some(pk(1))
            )));
        }

        #[test]
        fn thresh_counts_keys_not_fragments() {
            let thresh = |k: u8, children: Vec<Node>| Node {
                tag: Tag::Thresh,
                body: Body::Variable { k, children },
            };
            assert!(!tree_has_multiple_keys(&node(
                Tag::Wsh,
                vec![thresh(2, vec![pk(0), older(), older()])]
            )));
            assert!(tree_has_multiple_keys(&node(
                Tag::Wsh,
                vec![thresh(1, vec![pk(0), pk(1)])]
            )));
        }
    }
}
