//! No writer of a new card accepts a tree that could not be turned back into
//! a descriptor (FOLLOWUPS `md-encode-typecheck-gate`). The rule is the one
//! `policy_type_checks` already applies on the reading side. Reading, hashing
//! and re-emitting a card that already exists stay as they were.
#![cfg(feature = "derive")]

mod common;

use common::{
    UNTYPED_CARDS, canon, descriptor_from_tree, descriptor_with_pubkeys, keyarg, multikeys, node2,
    taptree2, timelock, tr_node, typed_descriptor_strategy, untyped_trees,
    wire_descriptor_strategy, wrap,
};
use md_codec::authoring::{self, AuthoringError};
use md_codec::policy_shape::policy_type_checks;
use md_codec::to_miniscript::to_miniscript_descriptor_multipath;
use md_codec::tree::{Body, Node};
use md_codec::{DecodeOpts, Descriptor, Error, Tag};
use miniscript::DescriptorPublicKey;
use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest::test_runner::TestRunner;
use std::str::FromStr;

/// A writer and what it said: `Ok`, or the reason its type refusal names.
type Said = (&'static str, Result<(), String>);

/// What the low-level writers of a new card say to `d`. Any refusal but the
/// type check is a test failure.
fn low_level(d: &Descriptor) -> Vec<Said> {
    fn said<T>(r: Result<T, Error>) -> Result<(), String> {
        match r {
            Ok(_) => Ok(()),
            Err(Error::NotMiniscript { reason }) => Err(reason),
            // The one-string form has a length cap, checked after the tree.
            Err(Error::PayloadTooLongForSingleString { .. }) => Ok(()),
            Err(e) => panic!("another refusal: {e:?}"),
        }
    }
    vec![
        ("encode_payload", said(md_codec::encode_payload(d))),
        ("encode_md1_string", said(md_codec::encode_md1_string(d))),
        ("split", said(md_codec::split(d))),
        ("canonical_payload_bytes", said(d.canonical_payload_bytes())),
    ]
}

/// Every public writer of a new card: the low-level ones and `authoring`'s.
fn writers(d: &Descriptor) -> Vec<Said> {
    fn said<T>(r: Result<T, AuthoringError>) -> Result<(), String> {
        match r {
            Ok(_) => Ok(()),
            Err(AuthoringError::NotMiniscript { reason }) => Err(reason),
            Err(AuthoringError::Codec(Error::PayloadTooLongForSingleString { .. })) => Ok(()),
            Err(e) => panic!("another refusal: {e:?}"),
        }
    }
    let mut all = low_level(d);
    all.extend([
        (
            "authoring::encode_payload",
            said(authoring::encode_payload(d)),
        ),
        (
            "authoring::encode_md1_string",
            said(authoring::encode_md1_string(d)),
        ),
        ("authoring::split", said(authoring::split(d))),
        ("authoring::validate", said(authoring::validate(d))),
    ]);
    all
}

/// Kinds of broken tree with the words each reason must hold.
fn named_kinds() -> Vec<(&'static str, Node, &'static str)> {
    let pk = |i| keyarg(Tag::PkK, i);
    let wsh = |x| wrap(Tag::Wsh, x);
    vec![
        (
            "and_v_over_two_pk",
            wsh(node2(Tag::AndV, pk(0), pk(1))),
            "and_v",
        ),
        (
            "wrong_wrapper_c_over_or_i",
            wsh(wrap(Tag::Check, node2(Tag::OrI, pk(0), pk(1)))),
            "type B",
        ),
        (
            "wrong_wrapper_d_over_pk",
            wsh(node2(Tag::OrI, pk(0), wrap(Tag::DupIf, pk(1)))),
            "type B",
        ),
        (
            "top_v_wsh",
            wsh(wrap(Tag::Verify, pk(0))),
            "must be of type B",
        ),
        (
            "top_v_sh_wsh",
            wrap(Tag::Sh, wsh(wrap(Tag::Verify, pk(0)))),
            "must be of type B",
        ),
        (
            "top_v_sh",
            wrap(Tag::Sh, wrap(Tag::Verify, pk(0))),
            "must be of type B",
        ),
        (
            "top_v_tap_leaf",
            tr_node(true, 0, Some(wrap(Tag::Verify, pk(0)))),
            "must be of type B",
        ),
        (
            "nested_sortedmulti",
            wsh(node2(
                Tag::OrD,
                multikeys(Tag::SortedMulti, 1, vec![0, 1]),
                pk(2),
            )),
            "SortedMulti must be the sole child",
        ),
        (
            "tap_leaf_never_satisfied",
            tr_node(
                false,
                0,
                Some(Node {
                    tag: Tag::False,
                    body: Body::Empty,
                }),
            ),
            "never be satisfied",
        ),
    ]
}

#[test]
fn every_writer_refuses_a_tree_that_does_not_type_check() {
    let mut accepted = Vec::new();
    let mut by_an_older_rule = Vec::new();
    let named = named_kinds().into_iter().map(|(n, t, _)| (n, t));
    for (name, tree) in named.chain(untyped_trees()) {
        let first = md_codec::encode_payload(&descriptor_from_tree(tree.clone(), true));
        if first.is_err() && !matches!(first, Err(Error::NotMiniscript { .. })) {
            by_an_older_rule.push(name);
            continue;
        }
        let keyless = descriptor_from_tree(tree.clone(), true);
        let keyed = descriptor_with_pubkeys(tree);
        for (form, d) in [("keyless", keyless), ("keyed", keyed)] {
            for (writer, got) in writers(&d) {
                match got {
                    Ok(()) => accepted.push(format!("{name} ({form}) by {writer}")),
                    Err(reason) => {
                        assert!(!reason.is_empty(), "{name} {writer}: no reason");
                        // The check runs over made-up keys: none may be shown.
                        assert!(
                            !reason.to_lowercase().contains("xpub"),
                            "{name} {writer}: {reason}"
                        );
                    }
                }
            }
        }
    }
    assert!(accepted.is_empty(), "accepted: {accepted:#?}");
    // A wire rule refused these before this check existed, with its own error.
    assert_eq!(by_an_older_rule, ["multi_in_tap_leaf"]);
}

#[test]
fn the_refusal_names_the_reason() {
    for (name, tree, words) in named_kinds() {
        let d = descriptor_from_tree(tree, true);
        for (writer, got) in writers(&d) {
            let reason = got.expect_err(name);
            assert!(reason.contains(words), "{name} {writer}: {reason}");
        }
        let text = md_codec::encode_payload(&d).unwrap_err().to_string();
        assert!(
            text.starts_with("the policy fails the miniscript type check: "),
            "{text}"
        );
    }
}

/// A card that already exists still decodes, keeps its ids and prints again.
#[test]
fn an_existing_untyped_card_still_reads_and_reprints() {
    for (name, card) in UNTYPED_CARDS {
        let d = md_codec::decode_md1_string(card).expect(name);
        for (writer, got) in writers(&d) {
            assert!(got.is_err(), "{name}: {writer} mints it");
        }
        assert_eq!(md_codec::split_unadmitted(&d).unwrap(), vec![card]);
        md_codec::compute_md1_encoding_id(&d).unwrap();
        md_codec::compute_wallet_policy_id(&d).unwrap();
        assert!(md_codec::descriptor_to_template(&d).is_ok(), "{name}");
    }
}

/// `sortedmulti_a` as a tap leaf, alone or beside another leaf, is written by
/// every writer and rebuilt as a descriptor.
#[test]
fn a_sortedmulti_a_tap_leaf_is_written_and_restored() {
    let sorted = |a, b| multikeys(Tag::SortedMultiA, 2, vec![a, b]);
    for tree in [
        tr_node(true, 0, Some(sorted(0, 1))),
        tr_node(true, 0, Some(taptree2(sorted(0, 1), keyarg(Tag::PkK, 2)))),
        tr_node(false, 0, Some(taptree2(keyarg(Tag::PkK, 1), sorted(2, 3)))),
    ] {
        let d = descriptor_with_pubkeys(tree);
        for (writer, got) in writers(&d) {
            assert_eq!(got, Ok(()), "{writer}");
        }
        let text = to_miniscript_descriptor_multipath(&d).unwrap().to_string();
        assert!(text.contains("sortedmulti_a(2,"), "{text}");
        miniscript::Descriptor::<DescriptorPublicKey>::from_str(&text).expect("reparses");
    }
}

/// The rule does not cover malleability or a branch that needs no signature,
/// and the low-level writers keep `older` values that lock for no time.
#[test]
fn the_rule_stops_where_policy_type_checks_stops() {
    let pk = |i| keyarg(Tag::PkK, i);
    for (name, tree) in [
        (
            "a branch with no signature",
            node2(Tag::OrI, pk(0), timelock(Tag::Older, 10)),
        ),
        (
            "a masked older",
            node2(
                Tag::AndV,
                wrap(Tag::Verify, pk(0)),
                timelock(Tag::Older, 0x0040_0000),
            ),
        ),
    ] {
        let d = descriptor_from_tree(wrap(Tag::Wsh, tree), true);
        assert!(policy_type_checks(&d), "{name}");
        for (writer, got) in low_level(&d) {
            assert_eq!(got, Ok(()), "{name}: {writer}");
        }
    }
}

/// `d` was accepted by a writer: it decodes to itself, rebuilds as a
/// descriptor, and that text parses back to the same descriptor.
fn assert_restores(d: &Descriptor) {
    let c = canon(d);
    let (bytes, bits) = md_codec::encode_payload(d).unwrap();
    let back = md_codec::decode_payload_with_opts(&bytes, bits, DecodeOpts::partial()).unwrap();
    assert_eq!(back, c);
    let built = to_miniscript_descriptor_multipath(&back)
        .unwrap_or_else(|e| panic!("written but not restorable: {e}\n{c:?}"));
    match miniscript::Descriptor::<DescriptorPublicKey>::from_str(&built.to_string()) {
        Ok(parsed) => assert_eq!(parsed, built),
        // For `tr` only, rust-miniscript's text parser also runs its sanity
        // analysis (signature-less, malleable, repeated keys, mixed locks),
        // which md's rule leaves out.
        Err(miniscript::Error::AnalysisError(_)) if d.tree.tag == Tag::Tr => {}
        Err(e) => panic!("written but does not parse: {e}\n{built}"),
    }
}

/// The nodes of a tree in pre-order; `f` edits number `at`.
fn edit(n: &mut Node, at: &mut usize, f: &dyn Fn(&mut Node)) {
    if *at == 0 {
        *at = usize::MAX;
        return f(n);
    }
    *at -= 1;
    match &mut n.body {
        Body::Children(c) | Body::Variable { children: c, .. } => {
            for x in c {
                if *at == usize::MAX {
                    return;
                }
                edit(x, at, f);
            }
        }
        Body::Tr { tree: Some(t), .. } => edit(t, at, f),
        _ => {}
    }
}

/// A typed tree with one inner node wrapped or unwrapped: near the line
/// between typed and untyped, where a wrong rule would show.
fn near_typed() -> BoxedStrategy<Node> {
    let wrapper = prop::sample::select(vec![
        Tag::Verify,
        Tag::Swap,
        Tag::Alt,
        Tag::DupIf,
        Tag::NonZero,
        Tag::ZeroNotEqual,
    ]);
    (
        typed_descriptor_strategy(),
        1usize..8,
        wrapper,
        any::<bool>(),
    )
        .prop_map(|(d, at, tag, strip)| {
            let mut tree = d.tree;
            edit(&mut tree, &mut at.clone(), &|n: &mut Node| {
                let inner = match &mut n.body {
                    Body::Children(c) if strip && c.len() == 1 => c.pop(),
                    _ => None,
                };
                *n = match inner {
                    Some(x) => x,
                    None if n.tag == Tag::TapTree => n.clone(),
                    None => wrap(tag, n.clone()),
                };
            });
            tree
        })
        .boxed()
}

fn any_tree() -> BoxedStrategy<Node> {
    prop_oneof![
        typed_descriptor_strategy().prop_map(|d| d.tree),
        wire_descriptor_strategy().prop_map(|d| d.tree),
        near_typed(),
    ]
    .boxed()
}

/// Whatever a writer accepts, decode and restore accept; what it refuses for
/// its type is what `policy_type_checks` refuses. Fixed seed, so the counts
/// that keep the row from being empty cannot flake.
#[test]
fn whatever_a_writer_accepts_decodes_and_restores() {
    let mut runner = TestRunner::deterministic();
    let strategy = any_tree();
    let (mut written, mut refused) = (0, 0);
    for _ in 0..3000 {
        let tree = strategy.new_tree(&mut runner).expect("generates").current();
        let d = descriptor_with_pubkeys(tree);
        match md_codec::encode_payload(&d) {
            Ok(_) => {
                assert!(policy_type_checks(&d));
                assert_restores(&d);
                written += 1;
            }
            Err(Error::NotMiniscript { reason }) => {
                assert!(!policy_type_checks(&d));
                assert!(!reason.is_empty() && !reason.contains("xpub"), "{reason}");
                refused += 1;
            }
            // The older wire rules (a wrapper tag where a script belongs).
            Err(_) => {}
        }
    }
    assert!(written > 800, "only {written} written");
    assert!(refused > 800, "only {refused} refused");
}
