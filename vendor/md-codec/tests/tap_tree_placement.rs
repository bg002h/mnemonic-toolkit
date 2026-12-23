//! A `TapTree` branch belongs only to the script tree of a `tr()`. Under `wsh`,
//! `sh` or a miniscript operator it is not a descriptor: no program can show it
//! (`md decode`: `unsupported tag in render: TapTree`), so the reader refuses it.
//!
//! Both strings have a right checksum and came from one changed symbol of a real
//! card (stress test of 2026-12-23, lens 1). Keyless templates, no key material.

use md_codec::decode::decode_md1_string;
use md_codec::{Descriptor, Error, encode_payload_unadmitted};

const REFUSAL: &str = "operator TapTree not allowed in context Fragment";

/// `wsh(TapTree(and_v(v:pk(@0),after(1000000)),multi(2,@1,@2)))`.
const UNDER_WSH: &str = "md1pqjtvyyy4qqxpp2v62rvqq7sjqrqskvzjjteynhpvvv";
/// A second card of the same class, with key origins.
const UNDER_WSH_2: &str =
    "md1pg3l40veppq0atmxgggel40vepp9gqpsfs2r9xd99cqqqqzgyg548qqqqqjqx2z9r7cfrkzjv";
/// A branch below the script tree of a `tr()`: under `and_v` in a leaf.
const UNDER_AND_V_IN_LEAF: &str =
    "md1pgfl40veprs874anyyw8qqxq6nxnpg9xz5c2shsn6z9ddu5k7wedyychpem65vjs56";
/// A branch below the script tree of a `tr()`: under `thresh` in a leaf.
const UNDER_THRESH_IN_LEAF: &str =
    "md1pgfl40veprs874anyyw8qqxq66qqznpgv9gtcfapzkk72t08vkj4j30hsenm08wu";

fn refusal(card: &str) -> String {
    match decode_md1_string(card) {
        Ok(d) => format!("READ: root {:?}", d.tree.tag),
        Err(e) => e.to_string(),
    }
}

#[test]
fn tap_tree_under_wsh_is_refused() {
    assert_eq!(refusal(UNDER_WSH), REFUSAL);
}

#[test]
fn tap_tree_under_wsh_second_card_is_refused() {
    assert_eq!(refusal(UNDER_WSH_2), REFUSAL);
}

#[test]
fn tap_tree_under_and_v_in_a_tap_leaf_is_refused() {
    assert_eq!(refusal(UNDER_AND_V_IN_LEAF), REFUSAL);
}

#[test]
fn tap_tree_under_thresh_in_a_tap_leaf_is_refused() {
    assert_eq!(refusal(UNDER_THRESH_IN_LEAF), REFUSAL);
}

/// The writer refuses the same tree, so no new card of this class is written.
#[test]
fn writer_refuses_a_tap_tree_outside_tr() {
    use md_codec::tag::Tag;
    use md_codec::tree::{Body, Node};
    // Take a real `tr()` card with a script tree and move its branch under `wsh`.
    let tr_card = "md1pgfl40veprs874anyyw8qqxq699zv62hqqqrx4qz7z0gg44hjjmem95swp2mkj2hr43tx";
    let mut d: Descriptor = decode_md1_string(tr_card).expect("the tr() card is read");
    let branch = match &d.tree.body {
        Body::Tr { tree: Some(t), .. } => (**t).clone(),
        other => panic!("the control card is not a tr() with a script tree: {other:?}"),
    };
    assert_eq!(branch.tag, Tag::TapTree, "the control card has a branch");
    // Also one level down under `thresh`, whose children are held apart from
    // those of the other operators.
    let thresh = Node {
        tag: Tag::Thresh,
        body: Body::Variable {
            k: 1,
            children: vec![branch.clone()],
        },
    };
    let under_wsh = |child: Node| Node {
        tag: Tag::Wsh,
        body: Body::Children(vec![child]),
    };
    // And as the descriptor's root itself.
    for tree in [branch.clone(), under_wsh(branch), under_wsh(thresh)] {
        d.tree = tree;
        let got: Result<_, Error> = encode_payload_unadmitted(&d);
        assert_eq!(
            got.map(|_| ()).map_err(|e| e.to_string()),
            Err(REFUSAL.to_string())
        );
    }
}

/// Control: a `tr()` whose script tree has a branch is still read.
#[test]
fn tap_tree_inside_tr_is_still_read() {
    let d = decode_md1_string(
        "md1pgfl40veprs874anyyw8qqxq699zv62hqqqrx4qz7z0gg44hjjmem95swp2mkj2hr43tx",
    )
    .expect("a tr() with a script tree is read");
    assert_eq!(d.tree.tag, md_codec::tag::Tag::Tr);
}
