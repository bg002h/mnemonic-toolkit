//! A complete summary shows no path that can never be met. Judged by a second
//! reading of the tree, over every tree of a few nodes.

mod common;

use common::{descriptor_of, keyarg, node2, node3, timelock, wrap};
use md_codec::policy_shape::{policy_shape, policy_type_checks};
use md_codec::tag::Tag;
use md_codec::tree::{Body, Node};

fn zero() -> Node {
    Node {
        tag: Tag::False,
        body: Body::Empty,
    }
}

fn kids(n: &Node) -> &[Node] {
    match &n.body {
        Body::Children(c) => c,
        _ => &[],
    }
}

/// Whether some set of signatures, waits and preimages satisfies `n`.
fn met(n: &Node) -> bool {
    let c = kids(n);
    match n.tag {
        Tag::False => false,
        Tag::AndV | Tag::AndB => met(&c[0]) && met(&c[1]),
        Tag::OrB | Tag::OrC | Tag::OrD | Tag::OrI => met(&c[0]) || met(&c[1]),
        Tag::AndOr => (met(&c[0]) && met(&c[1])) || met(&c[2]),
        _ => c.iter().all(met),
    }
}

/// Whether each alternative of `n` can be met. A plain `0` arm of `or_i` and
/// `andor(X,Y,0)` is no alternative.
fn every_way_met(n: &Node) -> bool {
    let c = kids(n);
    match n.tag {
        Tag::OrI if c[0].tag == Tag::False => every_way_met(&c[1]),
        Tag::OrI if c[1].tag == Tag::False => every_way_met(&c[0]),
        Tag::OrB | Tag::OrC | Tag::OrD | Tag::OrI => every_way_met(&c[0]) && every_way_met(&c[1]),
        Tag::AndOr => met(&c[0]) && met(&c[1]) && (c[2].tag == Tag::False || every_way_met(&c[2])),
        _ => met(n),
    }
}

const WRAPPERS: [Tag; 7] = [
    Tag::Check,
    Tag::Verify,
    Tag::Swap,
    Tag::Alt,
    Tag::DupIf,
    Tag::NonZero,
    Tag::ZeroNotEqual,
];
const PAIRS: [Tag; 6] = [Tag::AndV, Tag::AndB, Tag::OrB, Tag::OrC, Tag::OrD, Tag::OrI];

/// The trees one level above `below`.
fn above(below: &[Node]) -> Vec<Node> {
    let mut out = below.to_vec();
    for x in below {
        out.extend(WRAPPERS.map(|t| wrap(t, x.clone())));
        for y in below {
            out.extend(PAIRS.map(|t| node2(t, x.clone(), y.clone())));
        }
    }
    out
}

#[test]
fn a_complete_summary_has_no_path_that_can_never_be_met() {
    let leaves = [keyarg(Tag::PkK, 0), timelock(Tag::Older, 10), zero()];
    let small = above(&leaves);
    let mut trees = above(&small);
    for x in &small {
        for y in &leaves {
            for z in &leaves {
                let (x, y, z) = (x.clone(), y.clone(), z.clone());
                trees.push(node3(Tag::AndOr, x.clone(), y.clone(), z.clone()));
                trees.push(node3(Tag::AndOr, y.clone(), x.clone(), z.clone()));
                trees.push(node3(Tag::AndOr, y, z, x));
            }
        }
    }
    let (mut complete, mut refused_dead) = (0, 0);
    for tree in trees {
        let d = descriptor_of(wrap(Tag::Wsh, tree.clone()), 1);
        let shown = policy_shape(&d).complete;
        if every_way_met(&tree) {
            complete += usize::from(shown);
        } else {
            assert!(!shown, "{tree:?}");
            refused_dead += usize::from(policy_type_checks(&d));
        }
    }
    // Both kinds are there: the test does not pass on an empty list.
    assert_eq!((complete, refused_dead), (610, 618));
}
