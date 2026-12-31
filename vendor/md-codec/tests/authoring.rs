//! New authoring rules are separate from historical card interpretation.

mod common;

use common::{UNTYPED_CARDS, descriptor_from_tree, keyarg, node2, test_xpubs, timelock, wrap};
use md_codec::validate::{recorded_origin, zero_delay_warning};
use md_codec::{Descriptor, Tag, decode_md1_string, encode_payload_unadmitted};

const KEYLESS: &str = "md1pqqgqpsqw3qj3kpgceney";

fn delayed(units: u32) -> Descriptor {
    descriptor_from_tree(
        wrap(
            Tag::Wsh,
            node2(
                Tag::AndV,
                wrap(Tag::Verify, keyarg(Tag::PkK, 0)),
                timelock(Tag::Older, (1 << 22) | units),
            ),
        ),
        true,
    )
}

#[test]
fn historical_cards_can_be_read_and_reprinted_with_or_without_derive() {
    for (_, text) in UNTYPED_CARDS {
        let d = decode_md1_string(text).unwrap();
        let (bytes, bits) = encode_payload_unadmitted(&d).unwrap();
        // The published fixtures use a one-piece chunk header. Preserve that
        // framing byte for byte. A bare single string encodes the same policy.
        assert_eq!(md_codec::split_unadmitted(&d).unwrap(), vec![text]);
        let bare = md_codec::codex32::wrap_payload(&bytes, bits).unwrap();
        assert_eq!(decode_md1_string(&bare).unwrap(), d);
        assert!(!md_codec::policy_shape::policy_shape(&d).complete);
    }
    let mut d = decode_md1_string(KEYLESS).unwrap();
    d.tlv.pubkeys = Some(vec![(
        0,
        md_codec::AccountKey::with_unknown_parent(test_xpubs()[0]),
    )]);
    let chunks = md_codec::split_unadmitted(&d).unwrap();
    let refs = chunks.iter().map(String::as_str).collect::<Vec<_>>();
    let back = md_codec::reassemble(&refs).unwrap();
    assert_eq!(back, d);
    assert_eq!(recorded_origin(&back, 0), None);
    assert_eq!(md_codec::split_unadmitted(&back).unwrap(), chunks);
    assert_eq!(
        md_codec::compute_wallet_policy_id(&back).unwrap(),
        md_codec::compute_wallet_policy_id(&d).unwrap()
    );
    assert_eq!(
        md_codec::compute_md1_encoding_id(&back).unwrap(),
        md_codec::compute_md1_encoding_id(&d).unwrap()
    );
}

#[test]
fn zero_units_are_explicit_on_read() {
    let (bytes, bits) = encode_payload_unadmitted(&delayed(0)).unwrap();
    let d = md_codec::decode_payload(&bytes, bits).unwrap();
    assert!(
        zero_delay_warning(&d.tree)
            .unwrap()
            .contains("no waiting time")
    );
    assert_eq!(zero_delay_warning(&delayed(1).tree), None);
}

#[cfg(feature = "derive")]
mod checked {
    use super::*;
    use bitcoin::Network;
    use bitcoin::bip32::{ChildNumber, Xpriv, Xpub};
    use bitcoin::secp256k1::{Message, PublicKey, Secp256k1};
    use common::{descriptor_of, multikeys};
    use md_codec::authoring::{self, AuthoringError};
    use md_codec::{OriginPath, PathComponent, PathDeclPaths};

    fn refusals(d: &Descriptor) -> [AuthoringError; 3] {
        [
            authoring::encode_payload(d).unwrap_err(),
            authoring::encode_md1_string(d).unwrap_err(),
            authoring::split(d).unwrap_err(),
        ]
    }

    #[test]
    fn authoring_rejects_truncated_relative_wait() {
        for err in refusals(&delayed(65537)) {
            assert!(
                matches!(
                    err,
                    AuthoringError::Codec(md_codec::Error::RelativeTimelockTruncated { .. })
                ),
                "{err}"
            );
        }
    }

    #[test]
    fn checked_writers_share_one_policy_and_keep_bytes_for_valid_templates() {
        for (_, text) in UNTYPED_CARDS {
            for err in refusals(&decode_md1_string(text).unwrap()) {
                assert!(matches!(err, AuthoringError::NotMiniscript { .. }), "{err}");
            }
        }
        let d = decode_md1_string(KEYLESS).unwrap();
        assert_eq!(authoring::encode_md1_string(&d).unwrap(), KEYLESS);
        assert_eq!(authoring::split(&d).unwrap(), md_codec::split(&d).unwrap());
        assert_eq!(
            authoring::encode_payload(&d).unwrap(),
            encode_payload_unadmitted(&d).unwrap()
        );
    }

    fn account(index: u32) -> OriginPath {
        OriginPath {
            components: [86, 0, index]
                .into_iter()
                .map(|value| PathComponent {
                    value,
                    hardened: true,
                })
                .collect(),
        }
    }

    #[test]
    fn keyed_mint_needs_public_derivation_but_templates_keep_their_wildcard() {
        let mut d = descriptor_of(
            wrap(Tag::Wsh, multikeys(Tag::SortedMulti, 2, vec![0, 1])),
            2,
        );
        d.path_decl.paths = PathDeclPaths::Divergent(vec![account(0), account(1)]);
        d.use_site_path.wildcard_hardened = true;
        authoring::validate(&d).unwrap();
        d.tlv.pubkeys = Some(vec![
            (
                0,
                md_codec::AccountKey::with_unknown_parent(test_xpubs()[0]),
            ),
            (
                1,
                md_codec::AccountKey::with_unknown_parent(test_xpubs()[1]),
            ),
        ]);
        assert!(matches!(
            md_codec::encode_payload(&d),
            Err(md_codec::Error::HardenedPublicDerivation)
        ));
        for err in refusals(&d) {
            assert!(matches!(
                err,
                AuthoringError::Codec(md_codec::Error::HardenedPublicDerivation)
            ));
        }
        d.use_site_path.wildcard_hardened = false;
        authoring::validate(&d).unwrap();
        // The same for a hardened alternative, shared or of one key only.
        let plain = d.use_site_path.clone();
        let mut hard = plain.clone();
        hard.multipath.as_mut().unwrap()[1].hardened = true;
        for (shared, own) in [(hard.clone(), None), (plain, Some(vec![(1, hard)]))] {
            d.use_site_path = shared;
            d.tlv.use_site_path_overrides = own;
            for err in refusals(&d) {
                assert!(matches!(
                    err,
                    AuthoringError::Codec(md_codec::Error::HardenedPublicDerivation)
                ));
            }
            let keys = d.tlv.pubkeys.take();
            authoring::validate(&d).unwrap();
            d.tlv.pubkeys = keys;
        }
    }

    #[test]
    fn every_included_key_needs_its_own_effective_path() {
        let mut d = descriptor_of(
            wrap(Tag::Wsh, multikeys(Tag::SortedMulti, 2, vec![0, 1])),
            2,
        );
        d.tlv.pubkeys = Some(vec![(
            0,
            md_codec::AccountKey::with_unknown_parent(test_xpubs()[0]),
        )]);
        d.tlv.origin_path_overrides = Some(vec![(0, account(0))]);
        authoring::validate(&d).unwrap(); // Slot 1 is still a placeholder.
        d.tlv.pubkeys = Some(vec![
            (
                0,
                md_codec::AccountKey::with_unknown_parent(test_xpubs()[0]),
            ),
            (
                1,
                md_codec::AccountKey::with_unknown_parent(test_xpubs()[1]),
            ),
        ]);
        for err in refusals(&d) {
            assert!(matches!(err, AuthoringError::MissingOrigin(1)), "{err}");
        }
        d.path_decl.paths = PathDeclPaths::Divergent(vec![account(1), account(1)]);
        assert_eq!(recorded_origin(&d, 0), Some(&account(0)));
        assert_eq!(recorded_origin(&d, 1), Some(&account(1)));
        let chunks = authoring::split(&d).unwrap();
        assert_eq!(chunks, md_codec::split_unadmitted(&d).unwrap());
        let refs = chunks.iter().map(String::as_str).collect::<Vec<_>>();
        let back = md_codec::reassemble(&refs).unwrap();
        assert_eq!(recorded_origin(&back, 0), Some(&account(0)));
        assert_eq!(recorded_origin(&back, 1), Some(&account(1)));
    }

    #[test]
    fn public_vector_matches_and_signs_from_the_recorded_path() {
        // Only the published zero-entropy BIP39 vector used by common::test_xpubs.
        let secp = Secp256k1::new();
        let seed = bip39::Mnemonic::from_entropy(&[0; 16]).unwrap().to_seed("");
        let master = Xpriv::new_master(Network::Bitcoin, &seed).unwrap();
        let mut d = descriptor_of(common::tr_node(false, 0, None), 1);
        d.path_decl.paths = PathDeclPaths::Shared(account(0));
        d.tlv.pubkeys = Some(vec![(
            0,
            md_codec::AccountKey::with_unknown_parent(test_xpubs()[0]),
        )]);
        let chunks = authoring::split(&d).unwrap();
        let refs = chunks.iter().map(String::as_str).collect::<Vec<_>>();
        let back = md_codec::reassemble(&refs).unwrap();
        let path = recorded_origin(&back, 0)
            .unwrap()
            .components
            .iter()
            .map(|c| {
                assert!(c.hardened);
                ChildNumber::from_hardened_idx(c.value).unwrap()
            })
            .collect::<Vec<_>>();
        let private = master.derive_priv(&secp, &path).unwrap();
        let xpub = Xpub::from_priv(&secp, &private);
        let pack = |x: &Xpub, net| authoring::pack_account_key(&back, 0, x, net);
        let key = pack(&xpub, Network::Bitcoin).unwrap();
        assert_eq!(key.key, back.tlv.pubkeys.as_ref().unwrap()[0].1.key);
        let msg = Message::from_digest([7; 32]);
        let sig = secp.sign_ecdsa(&msg, &private.private_key);
        secp.verify_ecdsa(&msg, &sig, &PublicKey::from_slice(&key.key[32..]).unwrap())
            .unwrap();
        assert!(pack(&xpub, Network::Testnet).is_err());
        let mut wrong = xpub;
        wrong.depth -= 1;
        assert!(pack(&wrong, Network::Bitcoin).is_err());
        wrong = xpub;
        wrong.child_number = ChildNumber::from_normal_idx(0).unwrap();
        assert!(pack(&wrong, Network::Bitcoin).is_err());
    }

    #[test]
    fn a_new_backup_cannot_claim_a_zero_duration_wait() {
        for err in refusals(&delayed(0)) {
            assert!(matches!(err, AuthoringError::ZeroDelay(_)), "{err}");
        }
        authoring::encode_md1_string(&delayed(1)).unwrap();
        authoring::split(&delayed(1)).unwrap();
    }
}

#[test]
fn zero_wait_in_tap_leaf_and_threshold_child() {
    let wait = || timelock(Tag::Older, 1 << 22);
    let leaf = node2(Tag::AndV, wrap(Tag::Verify, keyarg(Tag::PkK, 0)), wait());
    let tap = common::tr_node(true, 0, Some(leaf));
    let threshold = common::thresh_node(1, vec![keyarg(Tag::PkK, 0), wrap(Tag::Alt, wait())]);
    for tree in [tap, threshold] {
        assert!(zero_delay_warning(&tree).is_some());
    }
}
