//! Structural policy summary — a branch-decomposition walk over an
//! already-decoded [`crate::tree::Node`].
//!
//! Ported from the fork's `md/policy_shape.go` (438 lines), which is
//! fork-native with no prior Rust counterpart — this module makes Rust
//! primary for it. `classifyPolicy` (elsewhere in the fork) returns
//! `PolicyComplex` for anything outside an enumerated shape list, and the
//! consent screen then degrades to an honest-minimal form: script family,
//! key-slot count, template-id, "cannot fully display on-device". That copy
//! is correct but tells an operator almost nothing about the policy they are
//! about to commit to steel. This walk is the cheaper, higher-value tier
//! between "nothing" and a full miniscript text render: it needs no
//! renderer, and emits no descriptor text at all, so it cannot emit a
//! malformed one.
//!
//! # The honesty contract
//!
//! [`PolicyShape::complete`] is `false` when the walk meets a node it does
//! not understand — and when it is `false`, no part of the summary may be
//! presented or keyed on. A summary that silently skipped a branch would be
//! worse than the honest-minimal screen it replaces: the operator would
//! believe they had seen the whole policy. This walk deliberately does not
//! reconstruct descriptor text — naming a fragment is a rendering, and a
//! rendering that cannot be re-parsed is the defect the wider cycle's
//! invariant exists to prevent.
//!
//! A disjunction (`andor`, `or_b`, `or_c`, `or_d`, `or_i`) inside a branch
//! that the top-level split leaves whole also makes `complete` false: listing
//! it would need a cross product of branches.
//!
//! # Three extensions over the Go original
//!
//! 1. [`Branch::slots`] retains *which* placeholder indices a branch
//!    references. The Go original (`branchOf`, `md/policy_shape.go:239-245`)
//!    builds exactly this set and then writes `br.Keys = len(keys)`,
//!    discarding it. A verbatim port would leave a later task with no
//!    source for its data (the fingerprint partition needs the slot set,
//!    not just its size).
//! 2. [`KeyPathKind`] renames the Go's third value from `Spendable` to
//!    [`KeyPathKind::Xpub`]. This walk verifies nothing about spendability —
//!    `Xpub` (`InternalKey::Slot`, `is_nums = false`) says only "a real
//!    extended key, not NUMS", and a `Slot`-encoded key that some
//!    coordinator treats as unspendable BY CONVENTION (the Nunchuk shape
//!    F-449 records) is structurally identical to a genuinely spendable one
//!    — telling those apart still needs re-deriving that coordinator's own
//!    function over the whole descriptor; see `KeyPathKind::Xpub`'s own doc.
//!    Stage 1b (F-449) adds a FOURTH value, [`KeyPathKind::LianaUnspendable`],
//!    for exactly one such convention (Liana's) that the wire now gives its
//!    own discriminant — a deliberate, documented reversal of the "not
//!    codec-observable" ruling this list used to state as a blanket rule;
//!    see [`KeyPathKind::LianaUnspendable`]'s own doc for why it applies
//!    only there and not to `Xpub` generally.
//! 3. A spendable (non-NUMS) taproot internal key is pushed as its own
//!    [`Branch`], first in [`PolicyShape::branches`], in [`policy_shape`]'s
//!    `Tag::Tr` arm. NOT ported from the Go: `policy_shape.go`'s
//!    `walkTapTree` appends one branch per taptree LEAF only and never adds
//!    one for the key path — a spendable internal key is an independently
//!    satisfiable spend path (one Schnorr signature, no script, no taptree
//!    proof) in its own right, and omitting it undercounts every
//!    spendable-internal-key taproot policy's spend paths. See the inline
//!    comment at the push site for the full rationale.
//!
//! # Type reuse: hashlocks come from `compose`, locks do not
//!
//! [`Branch::hashlocks`] is `Vec<`[`crate::compose::HashLock`]`>` — this
//! module does NOT define its own hashlock type. `compose::HashLock` keeps
//! its `digest: [u8; 32]` field private specifically because a 20-byte kind
//! (`Ripemd160`/`Hash160`) carries twelve bytes of alloc-gate padding, and
//! `compose::HashLock`'s hand-written `PartialEq`/`Eq`/`Hash`/`Ord` compare
//! only the *visible* digest (`digest()`, sliced to `HashKind::digest_len()`)
//! — deriving those traits over the raw array would make the padding
//! observable, which is exactly the documented trap at
//! `crate::compose::HashLock`'s own doc comment. An earlier draft of this
//! module defined its own `HashLock { kind, digest: [u8; 32], len: u8 }`
//! with *derived* `PartialEq`/`Eq`, reopening that trap and duplicating
//! `HashKind::digest_len()` (documented there as "the only place a digest
//! length is written") in a second `len` field. Reusing `compose`'s types
//! closes both at once.
//!
//! [`Branch::locks`] is `Vec<Lock>`, a decode-side type distinct from
//! `compose::Lock` — deliberately, not by oversight; see [`Lock`]'s doc.

use crate::compose::{HashKind, HashLock, LOCKTIME_THRESHOLD, SEQUENCE_TYPE_FLAG};
use crate::origin_path::OriginPath;
use crate::tag::Tag;
use crate::tree::{Body, InternalKey, Node};
use std::collections::BTreeSet;

/// The top-level wrapper. Six-valued, mirroring the fork's `ScriptKind`
/// (`md/md.go:1165-1179`: `Wpkh, Pkh, Sh, Wsh, Tr, ShWpkh`, in that order).
///
/// NOT [`crate::compose::Wrapper`]: that type is four-valued, is the
/// compose-side *input* model the design forbids keying decode-side summary
/// from, and cannot express a decoded singlesig `wpkh`/`pkh`/`sh(wpkh)` — all
/// of which md1 encodes. `sh(wsh)` is not a variant here either; a later
/// task's `Skeleton` carries an `inner_wsh: bool` beside a `RootKind`
/// (design §1A), the same way the fork's `ScriptShape.InnerWsh` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootKind {
    /// `wpkh` — P2WPKH singlesig.
    Wpkh,
    /// `pkh` — P2PKH singlesig.
    Pkh,
    /// `sh` — P2SH (bare `sh(...)`, or the outer wrapper of `sh(wsh(...))`).
    Sh,
    /// `wsh` — P2WSH.
    Wsh,
    /// `tr` — Taproot.
    Tr,
    /// `sh(wpkh(...))` — BIP 49 nested-segwit singlesig. Kept distinct from
    /// `Sh` because the decoder must tell a bare `sh(...)` script apart from
    /// the one shape `sh` wraps around a `wpkh` rather than a script.
    ShWpkh,
}

/// A taproot internal key. FOUR-valued as of stage 1b (F-449) — the Go
/// original (`KeyPathNone` / `KeyPathNUMS` / `KeyPathSpendable`,
/// `md/policy_shape.go:32-40`) and this type's own pre-stage-1b cardinality
/// were both three. [`KeyPathKind::LianaUnspendable`] is the new one; see its
/// own doc for the design reversal that makes it codec-observable at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyPathKind {
    /// Not a taproot policy.
    NotTaproot,
    /// Provably unspendable internal key: script paths only (BIP-341 NUMS
    /// H-point), wire kind 0 (`crate::tree::InternalKey::NumsPoint`). The
    /// wire's `is_nums` flag says "not a real key slot". When set, the
    /// following kind bit distinguishes this (kind 0) from
    /// [`KeyPathKind::LianaUnspendable`] (kind 1).
    Nums,
    /// A real extended key sits in the internal-key slot — `is_nums = false`
    /// on the wire (`crate::tree::InternalKey::Slot`). Named `Xpub`, NOT the
    /// Go's `Spendable`: this walk verifies nothing about whether the key
    /// can actually spend. An internal key can be a real xpub and still be
    /// *treated* as unspendable by convention (Nunchuk's key-path-disabled
    /// shape, F-449 records it; also today's `md decompose` behaviour for a
    /// Liana wallet the recognizer below has not been taught to match —
    /// SPEC §4a's `Slot`-with-no-origin ruling) — recognising THAT still
    /// needs re-deriving a specific coordinator's own
    /// `unspendable_internal_key`-style function over the whole descriptor,
    /// which makes it a coordinator RULE, not a codec-observable property,
    /// for any convention the wire itself has no discriminant for. A
    /// coordinator that needs a finer distinction than the wire carries
    /// computes it itself, one layer above this type — unless the wire HAS
    /// been taught the distinction, as it has for Liana's convention; see
    /// [`KeyPathKind::LianaUnspendable`] below.
    Xpub,
    /// Wire kind 1 (`crate::tree::InternalKey::LianaUnspendable`, SPEC §3d):
    /// a provably-unspendable xpub derived from the tap-tree's own leaf keys
    /// per Liana's own recipe (SPEC §2), NOT the literal NUMS H-point.
    ///
    /// **This reverses an earlier ruling, on purpose (SPEC §4b).**
    /// `KeyPathKind::Xpub`'s doc above — and, before this stage,
    /// `DESIGN_coordinator_compatibility.md` in the sibling `mnemonic-engrave`
    /// repo — said recognising Liana's unspendable-xpub convention "means
    /// re-deriving a specific coordinator's own function," so the
    /// distinction "lives in a rule, not in the key." Stage 1b gives it its
    /// OWN wire discriminant instead (the version-8 kind bit,
    /// `tree.rs`/`render.rs`/`to_miniscript.rs`), so for descriptors that
    /// actually carry that discriminant, the distinction now DOES live in
    /// the key, and this walk reports it directly rather than leaving a
    /// caller to re-derive it. The `Xpub` case above is untouched by this
    /// reversal: a `Slot`-encoded key the recognizer has not (yet, or ever)
    /// matched to a specific convention is exactly as ambiguous as before.
    LianaUnspendable,
}

/// One timelock, in wire units. Mirrors the fork's `LockKind`/`Lock`
/// (`md/compose.go:60-76`), read back off the decoded operand by
/// `lock_from_wire`.
///
/// Deliberately NOT [`crate::compose::Lock`]: that type's `OlderBlocks(u16)`/
/// `OlderUnits(u16)`/`AfterHeight(u32)`/`AfterTime(u32)` payloads are the
/// *operator's* input range for composing a policy, capped where the spec
/// caps them (16 bits for the two `older` bands); a value read back off the
/// wire by this decode-side walk is not bound by that composer-input cap and
/// must fit whatever 32-bit operand a decoded `after`/`older` node actually
/// carries. Do not "fix" this duplication by merging the two — the narrower
/// type cannot hold every value the wider one must represent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lock {
    /// Which of the four `after`/`older` bands this value denotes.
    pub kind: LockKind,
    /// The operand in the operator's unit for `kind` — blocks, 512-second
    /// units, a block height, or a Unix time.
    pub value: u32,
}

/// The operator's lock unit. The bare wire operand cannot say which of
/// these a value denotes on its own — `older`'s "units" flag lives in a bit
/// of the operand, and `after`'s height/time bands overlap on the wire
/// (`md/compose.go` §4c) — so a `Lock` always carries its kind explicitly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockKind {
    /// `after(h)` — a block height, 1..=499,999,999.
    AfterHeight,
    /// `after(t)` — a Unix time, 500,000,000..=2,147,483,647.
    AfterTime,
    /// `older(n)` — n blocks, 1..=65535.
    OlderBlocks,
    /// `older(0x400000 + u)` — u units of 512 seconds. Historical cards
    /// can carry 0, which requires no waiting time. Display
    /// [`crate::validate::zero_delay_warning`] when present.
    OlderUnits,
}

/// A `thresh(k, c_1..c_n)` with `1 <= k < n` at a path root, where every
/// child is spelled as ONE allowlisted key check or ONE allowlisted timelock
/// (see [`Branch::any_of`]). md thresh / seedhammer I-1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnyOf {
    /// How many of the conditions must be met. `1 <= k < n`.
    pub k: u8,
    /// How many conditions there are. Always `slots.len() + locks.len()` of
    /// the entry that carries it.
    pub n: u8,
}

/// One independently satisfiable spend path: a tapscript leaf, or the whole
/// script for `wsh`/`sh`. Mirrors the fork's `Branch` (`md/policy_shape.go`
/// `Branch`), with `slots` in place of the discarded key-count-only field.
///
/// **Read [`Branch::any_of`] first.** When it is `Some`, the entry is a
/// threshold over its conditions, NOT a conjunction: no listed key or lock is
/// individually required. A reader that ignores it repeats the defect it
/// fixes (a 2-of-3 shown as needing all three). `#[non_exhaustive]` so a new
/// field of this kind can never be skipped by a struct literal elsewhere.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Branch {
    /// The threshold of the ONE `multi`/`sortedmulti`/`multi_a`/
    /// `sortedmulti_a` node this branch contains, at any depth, and only
    /// when that multi accounts for EVERY key the branch references. Zero
    /// means: no threshold node, more than one, or one that does not
    /// account for the branch's keys — it does NOT mean "1-of-1", which
    /// `slots.len() == 1` already reports.
    pub k: u8,
    /// The `n` half of `k`, under the same condition as `k`.
    pub n: u8,
    /// Which placeholder indices this branch references. Ascending,
    /// deduplicated. EXTENSION over the Go original, which keeps only
    /// `len()` of this (there as `Branch.Keys`).
    pub slots: Vec<u8>,
    /// Whether the threshold reported in `k`/`n` was the sorted spelling
    /// (`sortedmulti`/`sortedmulti_a`) rather than `multi`/`multi_a`.
    /// Meaningless when `k == 0`.
    pub sorted: bool,
    /// Every timelock in this branch, in wire order. For a conjunction
    /// (`any_of == None`) each is REQUIRED; for an any-of entry they are
    /// conditions, any `k` of which (with the keys) satisfy it. Empty means
    /// no timelock anywhere in the branch.
    pub locks: Vec<Lock>,
    /// Every hashlock this branch requires, in wire order, whatever its
    /// kind. Empty means no hashlock anywhere in the branch. Always empty
    /// for an any-of entry.
    pub hashlocks: Vec<HashLock>,
    /// Taptree depth of this leaf; 0 for wsh/sh.
    pub depth: u8,
    /// `None`: every key, lock and hashlock listed is REQUIRED (a
    /// conjunction; `k`/`n` describe its one multi, if any). `Some`: `slots`
    /// and `locks` are the `n` CONDITIONS of a `thresh(k, ...)` with
    /// `1 <= k < n`, of which any `k` satisfy the entry, and `k`/`n`/`sorted`
    /// above are zero. None of the conditions is individually required.
    pub any_of: Option<AnyOf>,
}

impl Branch {
    /// For an any-of entry: the fewest keys any satisfying choice needs,
    /// `k - min(k, locks.len())`. It assumes every lock can be met, so where
    /// two locks cannot both be (a height and a time) it errs toward FEWER
    /// keys, a warning rather than an overstatement. `None` for a
    /// conjunction.
    pub fn any_of_min_keys(&self) -> Option<u8> {
        let a = self.any_of?;
        let locks = u8::try_from(self.locks.len()).unwrap_or(u8::MAX);
        Some(a.k - a.k.min(locks))
    }
}

/// Structural summary of one decoded policy. Mirrors the fork's
/// `PolicyShape` (`md/policy_shape.go:94-104`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyShape {
    /// The honesty contract, ported verbatim in meaning from the Go: FALSE
    /// means the walk met a node it could not classify, and NO part of this
    /// summary may be presented or keyed on. It is also FALSE for any
    /// `thresh` whose children are not all on the allowlist, and for a
    /// `thresh` with `k != n` that is not at a path root (md thresh /
    /// seedhammer I-1), and for a path that nobody can use because it needs
    /// a `0`.
    pub complete: bool,
    /// The taproot internal key's classification; [`KeyPathKind::NotTaproot`]
    /// for every non-`tr` root.
    pub key_path: KeyPathKind,
    /// Every independently satisfiable spend path, in the order the walk
    /// visited them.
    pub branches: Vec<Branch>,
    /// The deepest leaf's taptree depth; 0 for a non-taproot policy or a
    /// key-path-only `tr`.
    pub tap_depth: u8,
}

/// Walk a decoded descriptor's tree and summarize its structure. Never
/// panics on an unrecognized shape: that is reported as `complete = false`,
/// because "I do not understand this" is a result the caller must act on,
/// not an exception to swallow. A tree that is not typed miniscript
/// ([`policy_type_checks`]) or has a branch with no visible conditions
/// or with a condition that can never be met (a `0`, also inside wrappers)
/// is also `complete = false`.
///
/// NOTE: `crate::`, never `md_codec::` — this crate does not self-alias
/// (`lib.rs` has no `extern crate self as md_codec`). Integration tests
/// under `tests/` are a separate crate and correctly say `md_codec::`.
pub fn policy_shape(d: &crate::encode::Descriptor) -> PolicyShape {
    let mut shape = shape_with_visible_conditions(d);
    // Keep the structural walk available even when typing fails.
    if !policy_type_checks(d) {
        shape.complete = false;
    }
    shape
}

/// Skeleton construction distinguishes an invalid policy from a partial walk.
/// Refuse before walking, without running the type checker again.
pub(crate) fn typed_shape(d: &crate::encode::Descriptor) -> Option<PolicyShape> {
    policy_type_checks(d).then(|| shape_with_visible_conditions(d))
}

fn shape_with_visible_conditions(d: &crate::encode::Descriptor) -> PolicyShape {
    let mut s = walk_shape(d);
    // md review r2 I-1: an untyped tree has no summary. Only `complete`
    // moves, so a port computes its walk as before and ANDs the type rule in.
    // A standalone constant 1 and a never-satisfiable 0 arm both
    // collapse to an entry with no conditions. Never present either as
    // a normal spending path. Internal l:/u: wrappers in a recognized
    // threshold contribute to a real condition and stay displayable.
    if s.branches
        .iter()
        .any(|b| b.slots.is_empty() && b.locks.is_empty() && b.hashlocks.is_empty())
    {
        s.complete = false;
    }
    s
}

/// The structural walk behind [`policy_shape`], before the type rule.
fn walk_shape(d: &crate::encode::Descriptor) -> PolicyShape {
    let tree = &d.tree;
    let mut s = PolicyShape {
        complete: true,
        key_path: KeyPathKind::NotTaproot,
        branches: Vec::new(),
        tap_depth: 0,
    };
    match tree.tag {
        Tag::Tr => {
            let Body::Tr {
                internal_key,
                tree: inner_tree,
            } = &tree.body
            else {
                return incomplete();
            };
            // G-1 gating site (task 5 of 5 named in the plan). Splitting
            // this from the pre-stage-1b `NumsPoint | LianaUnspendable =>
            // KeyPathKind::Nums` or-pattern is what makes wire kind 1
            // codec-observable here at all — see `KeyPathKind::
            // LianaUnspendable`'s own doc for the design reversal this is
            // part of.
            s.key_path = match internal_key {
                InternalKey::Slot(_) => KeyPathKind::Xpub,
                InternalKey::NumsPoint => KeyPathKind::Nums,
                InternalKey::LianaUnspendable => KeyPathKind::LianaUnspendable,
            };
            // Fix round 1, I-5 (design §1A): "a 'path' for `tr` is a
            // taptree LEAF, plus the key path as path 0 when the internal
            // key is spendable." A spendable (non-NUMS) internal key is an
            // independently satisfiable spend path in its own right — one
            // Schnorr signature against it, no script, no taptree proof —
            // and MUST be its own `Branch`, FIRST in `s.branches`, or a
            // later rule counting unlocked spend paths (or grouping
            // fingerprints per path) undercounts every spendable-internal-
            // key taproot policy. NOT ported from the Go: `policy_shape.go`'s
            // `walkTapTree` appends one branch per LEAF only and never adds
            // one for the key path — an earlier draft of this design
            // section claimed "the port inherits it," which was wrong.
            if let InternalKey::Slot(i) = internal_key {
                s.branches.push(Branch {
                    k: 0,
                    n: 0,
                    slots: vec![*i],
                    sorted: false,
                    locks: Vec::new(),
                    hashlocks: Vec::new(),
                    depth: 0,
                    any_of: None,
                });
            }
            if let Some(t) = inner_tree {
                walk_tap_tree(t, 1, &mut s);
            }
        }
        Tag::Wsh | Tag::Sh => {
            let Body::Children(children) = &tree.body else {
                return incomplete();
            };
            if children.len() != 1 {
                return incomplete();
            }
            let mut inner = &children[0];
            // sh(wsh(X)) — unwrap one more level so the branch describes the
            // script that actually runs, not the wrapper around it.
            if tree.tag == Tag::Sh && inner.tag == Tag::Wsh {
                let Body::Children(inner_children) = &inner.body else {
                    return incomplete();
                };
                if inner_children.len() != 1 {
                    return incomplete();
                }
                inner = &inner_children[0];
            }
            match split_branches(inner, 0, false) {
                Some(mut brs) => s.branches.append(&mut brs),
                None => return incomplete(),
            }
        }
        _ => {
            // wpkh/pkh and anything else: a single-key or unclassifiable root.
            match split_branches(tree, 0, false) {
                Some(mut brs) => s.branches.append(&mut brs),
                None => return incomplete(),
            }
        }
    }
    s
}

/// md review r2 I-1 / r3: whether `d`'s tree is valid miniscript in its
/// script context. THE RULE of this summary, normative for every port: a
/// tree that fails it has NO summary (`complete == false`) and no key,
/// whatever the walk would say; `policy_shape` sets `complete = walk &&
/// typed && no_conditionless_entry` and leaves every other field intact. The walk's
/// allowlist vouches for a `thresh` node alone; this vouches for the context
/// around it (`or_b(pk, thresh(…))` spends with no signature, because the
/// `thresh` is B where `or_b` needs a W).
///
/// Exactly what Rust refuses (rust-miniscript's checks, run by
/// `to_miniscript`'s conversion over synthetic keys, plus two added there):
///
/// 1. **Types.** BIP-379's B/V/K/W base types and z/o/n/d/u properties for
///    every combinator and wrapper, including `thresh`'s first child B and
///    later children W.
/// 2. **Script roots are B.** The `wsh`, `sh(wsh)`, `sh` script and EVERY
///    tap leaf: a `v:`/`a:`/`s:`/`and_v(…,v:…)` root is refused.
/// 3. **Timelock ranges.** `older(v)` needs `1 <= v` and a valid BIP-68
///    value (`older(0)` and `older(0x80000001)` are refused); `after(v)`
///    needs `1 <= v <= 0x7fffffff`.
/// 4. **Fragment placement.** `multi`/`sortedmulti` only in `wsh`/`sh`
///    (`multi` in a tap leaf is refused), `multi_a`/`sortedmulti_a` only in
///    a tap leaf, `sortedmulti` only as the whole script, the descriptor
///    wrapper `pkh` (`Tag::Pkh`) never inside miniscript (`Tag::PkH` is the
///    fragment), and no raw `pk_h`.
/// 5. **Script limits.** The standard `wsh` witness-script size (3600 bytes),
///    the 520-byte `sh` script limit, rust-miniscript's recursion depth.
/// 6. **Satisfaction limits, per script** (`wsh`, `sh(wsh)` and `sh` have one
///    script; every tap leaf is one): the script has some satisfaction (a
///    tap leaf too, r4 I-1, checked separately because rust-miniscript's
///    `Tap` limits check does not ask); and, for `wsh`/`sh`, its WORST
///    satisfaction (the maximum over all of them, not the cheapest) executes
///    at most 201 non-push ops and needs at most 100 standard witness items
///    (`wsh`) or a 1650-byte scriptSig (`sh`); for a tap leaf, the worst
///    satisfaction stays within the 1000-element stack limit. A script with
///    one path over a limit is refused whole, though another path is fine.
///
///    "Has some satisfaction" is rust-miniscript's (13.0.0) analysis, which
///    a port reproduces exactly: `0` has none; `and_*`/`and_v` need both
///    sides, `or_*`/`andor` either alternative; and a `thresh(k, …)` of `n`
///    children has one only when at least `min(k + 1, n)` of its children
///    have one. That `k + 1` is an upstream off-by-one
///    (`miniscript/types/extra_props.rs`, the `if i <= k` in the threshold's
///    fold): a true count would need `k`. So `thresh(2,pk,s:pk,s:pk,X)` with a
///    never-satisfiable `X` (such as `s:or_i(0,0)`) passes, and
///    `thresh(2,pk,s:pk,X)` and `thresh(3,pk,s:pk,s:pk,X)` fail although
///    the latter is satisfiable; cases.json holds all three.
///
///    Only the WHOLE script is checked. A never-satisfiable alternative inside
///    a satisfiable script (`wsh(or_d(pk(@0),0))`) still passes this
///    type check. [`policy_shape`] separately refuses a summary with a
///    conditionless alternative, or with one that needs a `0`, also inside
///    wrappers. Neither check proves each path spendable.
///
/// Duplicate keys and malleability are NOT refused. A port without a
/// miniscript library implements these rules for md's fragment set;
/// `tests/fixtures/policy_shape/cases.json` records each case's answer
/// (`typed`, which means "valid miniscript" in this sense), with an
/// `untyped_*` vector for each rule. The writers of new cards refuse a tree
/// that fails it. Codec decoding, IDs, address derivation and re-emission of
/// existing cards do not consult it. The CLI commands `md address` and
/// `md descriptor` refuse a failing card unless given `--allow-invalid-miniscript`.
///
/// Without the `derive` feature md-codec has no miniscript library, so the
/// rules above cannot run and this returns `false` for every tree (Fable
/// review I-2): no policy gets a summary or a key, rather than a summary
/// earned on the walk alone (the r2 I-1 defect), and no new card is written.
/// The API is the same in both builds; [`crate::skeleton::SkeletonError::NotMiniscript`] then says why.
pub fn policy_type_checks(d: &crate::encode::Descriptor) -> bool {
    policy_type_check(d).is_ok()
}

/// [`policy_type_checks`], with the broken rule in words. The writers of new
/// cards refuse on it ([`crate::Error::NotMiniscript`]).
#[cfg(feature = "derive")]
pub(crate) fn policy_type_check(d: &crate::encode::Descriptor) -> Result<(), String> {
    crate::to_miniscript::tree_type_check(d)
}

/// See [`policy_type_checks`]: without miniscript the type rule cannot run,
/// so nothing type-checks (fail closed).
#[cfg(not(feature = "derive"))]
pub(crate) fn policy_type_check(_d: &crate::encode::Descriptor) -> Result<(), String> {
    Err("md-codec was built without its `derive` feature, so it cannot run the check".into())
}

/// The zero-value `PolicyShape`: `complete = false` and nothing else filled
/// in, matching the Go original's bare `PolicyShape{}` return on refusal.
fn incomplete() -> PolicyShape {
    PolicyShape {
        complete: false,
        key_path: KeyPathKind::NotTaproot,
        branches: Vec::new(),
        tap_depth: 0,
    }
}

/// Descend a binary taptree, appending one [`Branch`] per LEAF. Every leaf is
/// visited: a summary that stopped early would hide a spend path.
fn walk_tap_tree(n: &Node, depth: u8, s: &mut PolicyShape) {
    if n.tag == Tag::TapTree {
        let Body::Children(children) = &n.body else {
            s.complete = false;
            return;
        };
        if children.len() != 2 {
            s.complete = false;
            return;
        }
        walk_tap_tree(&children[0], depth + 1, s);
        walk_tap_tree(&children[1], depth + 1, s);
        return;
    }
    if depth - 1 > s.tap_depth {
        s.tap_depth = depth - 1;
    }
    match split_branches(n, depth - 1, false) {
        Some(mut brs) => s.branches.append(&mut brs),
        None => s.complete = false,
    }
}

/// Turn a node into one [`Branch`] per ALTERNATIVE: `or_b`/`or_c`/`or_d`/
/// `or_i` are two alternatives each (recursively), `andor(X,Y,Z)` is `(X and
/// Y) or Z`, and anything else is one branch. `thresh(k,...)` with `k < n` is
/// also a set of alternatives but a combinatorial one; at a path root with
/// every child on the allowlist it is ONE any-of entry ([`branch_of`]),
/// anywhere else it is refused. `None` propagates an unknown tag exactly as
/// the Go `branchOf` does.
///
/// `or_b_second` is true only for the second child of an `or_b`: the one
/// place the type system puts a wrapped (`a:`) `thresh` at a path root.
fn split_branches(n: &Node, depth: u8, or_b_second: bool) -> Option<Vec<Branch>> {
    match n.tag {
        // `or_i(X,0)` and `andor(X,Y,0)` are conjunctions (the `0` arm is never
        // satisfiable), exactly as `collect` reads them: one entry, not a split.
        Tag::OrI | Tag::AndOr
            if matches!(&n.body, Body::Children(c)
                if (n.tag == Tag::OrI && c.iter().any(|x| x.tag == Tag::False))
                    || (n.tag == Tag::AndOr && c.get(2).is_some_and(|x| x.tag == Tag::False))) =>
        {
            Some(vec![branch_of(n, depth, or_b_second)?])
        }
        Tag::OrB | Tag::OrC | Tag::OrD | Tag::OrI => {
            let Body::Children(children) = &n.body else {
                return None;
            };
            if children.len() != 2 {
                return None;
            }
            let mut left = split_branches(&children[0], depth, false)?;
            let mut right = split_branches(&children[1], depth, n.tag == Tag::OrB)?;
            left.append(&mut right);
            Some(left)
        }
        Tag::AndOr => {
            let Body::Children(children) = &n.body else {
                return None;
            };
            if children.len() != 3 {
                return None;
            }
            // The X-and-Y half is summarized as a conjunction; the synthetic
            // node is never emitted or encoded, only walked.
            let xy = Node {
                tag: Tag::AndV,
                body: Body::Children(vec![children[0].clone(), children[1].clone()]),
            };
            let mut left = split_branches(&xy, depth, false)?;
            let mut right = split_branches(&children[2], depth, false)?;
            left.append(&mut right);
            Some(left)
        }
        _ => {
            let br = branch_of(n, depth, or_b_second)?;
            Some(vec![br])
        }
    }
}

/// Summarize ONE spend path. `None` means an unrecognised tag, or a `thresh`
/// this summary refuses, which forces `complete = false` upstream.
fn branch_of(n: &Node, depth: u8, or_b_second: bool) -> Option<Branch> {
    let mut br = Branch {
        k: 0,
        n: 0,
        slots: Vec::new(),
        sorted: false,
        locks: Vec::new(),
        hashlocks: Vec::new(),
        depth,
        any_of: None,
    };
    if let Some(root) = any_of_root(n, or_b_second) {
        let Body::Variable { k, children } = &root.body else {
            return None;
        };
        if usize::from(*k) != children.len() {
            // md thresh / seedhammer I-1: `k < n` is a disjunction. One
            // any-of entry when every child is on the allowlist and the key
            // slots are distinct; otherwise refused.
            if *k == 0 || usize::from(*k) > children.len() {
                return None;
            }
            let (slots, locks) = thresh_conditions(children)?;
            let distinct: BTreeSet<u8> = slots.iter().copied().collect();
            if distinct.len() != slots.len() {
                return None;
            }
            br.slots = distinct.into_iter().collect();
            br.locks = locks;
            br.any_of = Some(AnyOf {
                k: *k,
                n: u8::try_from(children.len()).ok()?,
            });
            return Some(br);
        }
    }
    let mut keys = BTreeSet::new();
    if !collect(n, &mut br, &mut keys) {
        return None;
    }
    // THE EXTENSION: keep the set, not just its size. Ascending and
    // deduplicated falls out of `BTreeSet`'s iteration order for free.
    br.slots = keys.into_iter().collect();

    // A bare threshold-over-keys, possibly wrapped: report k-of-n and
    // whether it was the sorted spelling.
    //
    // `plain_multi` takes the SAME `nkeys == slots.len()` guard as
    // `sole_multi` below (1a final review M-1): `slots` is deduplicated, so a
    // duplicate-index multi such as `multi(2,@0,@0,@1)` has 3 indices and 2
    // distinct keys, and "2-of-3" would claim a third signer that does not
    // exist. Unguarded, one multi answered two ways depending on whether a
    // wrapper or a lock sat around it.
    if let Some((k, nkeys, sorted)) = plain_multi(n) {
        if nkeys as usize == br.slots.len() {
            br.k = k;
            br.n = nkeys;
            br.sorted = sorted;
        }
    } else if let Some((k, nkeys, sorted)) = sole_multi(n) {
        // A THRESHOLD BEHIND A LOCK OR A HASH IS STILL A THRESHOLD. Two
        // conditions: the branch must contain EXACTLY ONE multi node (two
        // thresholds in one branch have no single k-of-n), AND that multi
        // must account for EVERY key the branch references (`nkeys ==
        // br.slots.len()`) — a branch holding a multi plus other key
        // material has no single k-of-n either, and reporting the multi's
        // would claim fewer signatures are needed than the branch actually
        // requires.
        if nkeys as usize == br.slots.len() {
            br.k = k;
            br.n = nkeys;
            br.sorted = sorted;
        }
    }
    Some(br)
}

/// Report the threshold of the ONE `multi`/`sortedmulti`/`multi_a`/
/// `sortedmulti_a` node a branch contains, at any depth. `None` when the
/// branch has none or more than one.
///
/// IT IS NOT SUFFICIENT ON ITS OWN: the caller also requires the multi's key
/// count to equal the branch's distinct-placeholder count, because a branch
/// can hold one multi and other key material beside it. "The one multi" and
/// "the branch's threshold" are different questions; this function answers
/// only the first.
fn sole_multi(n: &Node) -> Option<(u8, u8, bool)> {
    let mut found: u32 = 0;
    let mut result: Option<(u8, u8, bool)> = None;
    sole_multi_walk(n, &mut found, &mut result);
    if found != 1 {
        return None;
    }
    result
}

fn sole_multi_walk(n: &Node, found: &mut u32, result: &mut Option<(u8, u8, bool)>) {
    match n.tag {
        Tag::Multi | Tag::SortedMulti | Tag::MultiA | Tag::SortedMultiA => {
            *found += 1;
            if let Body::MultiKeys { k, indices } = &n.body {
                *result = Some((
                    *k,
                    indices.len() as u8,
                    matches!(n.tag, Tag::SortedMulti | Tag::SortedMultiA),
                ));
            } else {
                // A malformed body is not a threshold this can report; count
                // it again so `found != 1` still refuses.
                *found += 1;
            }
            return;
        }
        _ => {}
    }
    match &n.body {
        Body::Children(children) => {
            for c in children {
                sole_multi_walk(c, found, result);
            }
        }
        Body::Variable { children, .. } => {
            for c in children {
                sole_multi_walk(c, found, result);
            }
        }
        _ => {}
    }
}

/// Unwrap wrappers to find a bare `multi`/`sortedmulti`/`multi_a`/
/// `sortedmulti_a`. Anything else returns `None`, so k/n stay zero rather
/// than being invented for a shape that is not a plain threshold over keys.
fn plain_multi(n: &Node) -> Option<(u8, u8, bool)> {
    let mut cur = n;
    loop {
        match cur.tag {
            Tag::Multi | Tag::SortedMulti | Tag::MultiA | Tag::SortedMultiA => {
                let Body::MultiKeys { k, indices } = &cur.body else {
                    return None;
                };
                return Some((
                    *k,
                    indices.len() as u8,
                    matches!(cur.tag, Tag::SortedMulti | Tag::SortedMultiA),
                ));
            }
            Tag::Check
            | Tag::Verify
            | Tag::Swap
            | Tag::Alt
            | Tag::DupIf
            | Tag::NonZero
            | Tag::ZeroNotEqual => {
                let Body::Children(children) = &cur.body else {
                    return None;
                };
                if children.len() != 1 {
                    return None;
                }
                cur = &children[0];
            }
            _ => return None,
        }
    }
}

/// Walk one branch, recording key references and the presence of time/hash
/// locks. Returns `false` on ANY tag it does not know — the whole point of
/// [`PolicyShape::complete`].
fn collect(n: &Node, br: &mut Branch, keys: &mut BTreeSet<u8>) -> bool {
    match n.tag {
        Tag::PkK | Tag::PkH | Tag::Pkh | Tag::RawPkH | Tag::Wpkh => {
            if let Body::KeyArg { index } = &n.body {
                keys.insert(*index);
            }
            // A raw key hash (`Tag::RawPkH`) carries no placeholder; it is
            // still a known shape.
            true
        }
        Tag::Multi | Tag::SortedMulti | Tag::MultiA | Tag::SortedMultiA => {
            let Body::MultiKeys { indices, .. } = &n.body else {
                return false;
            };
            keys.extend(indices.iter().copied());
            true
        }
        Tag::After | Tag::Older => {
            let Body::Timelock(v) = &n.body else {
                return false;
            };
            br.locks.push(lock_from_wire(n.tag, *v));
            true
        }
        Tag::Sha256 | Tag::Hash256 => {
            let Body::Hash256Body(h) = &n.body else {
                return false;
            };
            let kind = if n.tag == Tag::Sha256 {
                HashKind::Sha256
            } else {
                HashKind::Hash256
            };
            br.hashlocks.push(HashLock::new(kind, *h));
            true
        }
        Tag::Ripemd160 | Tag::Hash160 => {
            let Body::Hash160Body(h) = &n.body else {
                return false;
            };
            let kind = if n.tag == Tag::Ripemd160 {
                HashKind::Ripemd160
            } else {
                HashKind::Hash160
            };
            // `HashLock::new` takes the full 32-byte alloc-gate slot; the
            // trailing 12 bytes are padding that `HashLock`'s own `digest()`
            // never exposes and its `PartialEq`/`Hash`/`Ord` never compare,
            // so zero-filling here is a courtesy (predictable `Debug` output)
            // rather than a correctness requirement.
            let mut digest = [0u8; 32];
            digest[..20].copy_from_slice(h);
            br.hashlocks.push(HashLock::new(kind, digest));
            true
        }
        Tag::True | Tag::False => true,
        // md thresh / seedhammer I-1: inside a path only `k == n` is a
        // conjunction, and only when every child is on the allowlist (a child
        // outside it can feed the ADD chain a number other than 0 or 1). A
        // `k < n` `thresh` that is not a path root has no single-entry
        // summary. Children are not walked with `collect`.
        Tag::Thresh => {
            let Body::Variable { k, children } = &n.body else {
                return false;
            };
            if usize::from(*k) != children.len() {
                return false;
            }
            let Some((slots, locks)) = thresh_conditions(children) else {
                return false;
            };
            keys.extend(slots);
            br.locks.extend(locks);
            true
        }
        // `l:X` = or_i(0,X), `u:X` = or_i(X,0) and `and_n(X,Y)` =
        // andor(X,Y,0): the `0` alternative is never satisfiable, so these
        // are not disjunctions; walk them like any conjunction.
        Tag::OrI | Tag::AndOr
            if matches!(&n.body, Body::Children(c)
                if (n.tag == Tag::OrI && c.iter().any(|x| x.tag == Tag::False))
                    || (n.tag == Tag::AndOr && c.get(2).is_some_and(|x| x.tag == Tag::False))) =>
        {
            let Body::Children(children) = &n.body else {
                return false;
            };
            // `andor(X,Y,0)` needs both X and Y, as `and_v` does.
            if n.tag == Tag::AndOr && children.iter().take(2).any(never_met) {
                return false;
            }
            children.iter().all(|c| collect(c, br, keys))
        }
        // A disjunction inside a branch would need a cross product of
        // branches; the summary refuses it rather than show a wrong one.
        Tag::AndOr | Tag::OrB | Tag::OrC | Tag::OrD | Tag::OrI => false,
        Tag::AndB
        | Tag::AndV
        | Tag::Check
        | Tag::Verify
        | Tag::Swap
        | Tag::Alt
        | Tag::DupIf
        | Tag::NonZero
        | Tag::ZeroNotEqual
        | Tag::Wsh
        | Tag::Sh => {
            let Body::Children(children) = &n.body else {
                return false;
            };
            // A conjunct that can never be met makes the conjunction
            // impossible, including the synthetic X-and-Y branch of
            // andor(X,Y,Z).
            if matches!(n.tag, Tag::AndV | Tag::AndB) && children.iter().any(never_met) {
                return false;
            }
            children.iter().all(|c| collect(c, br, keys))
        }
        // tagTr and tagTapTree cannot appear inside a branch; anything else
        // is a tag this walk has not been taught. Refuse rather than guess.
        Tag::Tr | Tag::TapTree => false,
    }
}

/// Whether `n` can never be satisfied: `0`, any chain of one-child wrappers
/// over such a node, or an `or_i` with two such arms.
fn never_met(n: &Node) -> bool {
    match (n.tag, &n.body) {
        (Tag::False, _) => true,
        (
            Tag::Check
            | Tag::Verify
            | Tag::Swap
            | Tag::Alt
            | Tag::DupIf
            | Tag::NonZero
            | Tag::ZeroNotEqual
            | Tag::OrI,
            Body::Children(children),
        ) => children.iter().all(never_met),
        _ => false,
    }
}

/// The `thresh` an any-of entry is rooted at: `n` itself, or, only as the
/// second child of an `or_b`, the `thresh` under an `a:`. No other wrapper is
/// looked through.
fn any_of_root(n: &Node, or_b_second: bool) -> Option<&Node> {
    match (n.tag, &n.body) {
        (Tag::Thresh, _) => Some(n),
        (Tag::Alt, Body::Children(c)) if or_b_second && c.len() == 1 && c[0].tag == Tag::Thresh => {
            Some(&c[0])
        }
        _ => None,
    }
}

/// md thresh / seedhammer I-1: the `thresh` child ALLOWLIST (design section
/// 1). `Some((key slots in wire order, locks in wire order))` when EVERY
/// child is spelled exactly as one listed form, `None` otherwise. Each listed
/// spelling is one the miniscript type rules make leave exactly 0 or 1 on the
/// stack (BIP-379: X_1 is Bdu, others are Wdu), so "k of n" is exact. Nothing
/// that is not on the list is looked through; the list IS the type check,
/// because decoded trees are not type-checked.
///
/// - X_1: KEY, or LOCK.
/// - later: `s:` over a `pk` KEY (never `pkh`: not "o"), `a:` over any KEY,
///   `s:` or `a:` over a LOCK.
fn thresh_conditions(children: &[Node]) -> Option<(Vec<u8>, Vec<Lock>)> {
    let (first, rest) = children.split_first()?;
    let mut slots = Vec::new();
    let mut locks = Vec::new();
    let mut take = |c: &Node, allow_pkh: bool| -> Option<()> {
        if let Some((slot, is_pkh)) = key_b(c) {
            if is_pkh && !allow_pkh {
                return None;
            }
            slots.push(slot);
        } else {
            locks.push(lock_b(c)?);
        }
        Some(())
    };
    take(first, true)?;
    for c in rest {
        let inner = sole_child(c)?;
        match c.tag {
            Tag::Swap => take(inner, false)?,
            Tag::Alt => take(inner, true)?,
            _ => return None,
        }
    }
    Some((slots, locks))
}

/// The one child of a one-child node.
fn sole_child(n: &Node) -> Option<&Node> {
    match &n.body {
        Body::Children(c) if c.len() == 1 => Some(&c[0]),
        _ => None,
    }
}

/// KEY: `pk_k`/`pk_h` over a placeholder, bare (the wire's spelling of
/// `pk`/`pkh`) or under exactly one `c:`. `(slot, is pkh)`.
fn key_b(n: &Node) -> Option<(u8, bool)> {
    let k = if n.tag == Tag::Check {
        sole_child(n)?
    } else {
        n
    };
    match (k.tag, &k.body) {
        (Tag::PkK, Body::KeyArg { index }) => Some((*index, false)),
        (Tag::PkH, Body::KeyArg { index }) => Some((*index, true)),
        _ => None,
    }
}

/// T: `after`/`older` with an operand `1 <= v < 2^31` (BIP-379).
fn timelock_t(n: &Node) -> Option<Lock> {
    match (n.tag, &n.body) {
        (Tag::After | Tag::Older, Body::Timelock(v)) if (1..1u32 << 31).contains(v) => {
            Some(lock_from_wire(n.tag, *v))
        }
        _ => None,
    }
}

/// The non-`0` child of an `or_i` with exactly two children, exactly one of
/// them `0`.
fn zero_arm_other(n: &Node) -> Option<&Node> {
    match (n.tag, &n.body) {
        (Tag::OrI, Body::Children(c)) if c.len() == 2 => {
            match (c[0].tag == Tag::False, c[1].tag == Tag::False) {
                (true, false) => Some(&c[1]),
                (false, true) => Some(&c[0]),
                _ => None,
            }
        }
        _ => None,
    }
}

/// LOCK: `ln:T` / `un:T` (`or_i` with `0`, over `n:T`) or `nl:T` / `nu:T`
/// (`n:` over `or_i` with `0`, over T).
fn lock_b(n: &Node) -> Option<Lock> {
    match n.tag {
        Tag::OrI => {
            let other = zero_arm_other(n)?;
            if other.tag != Tag::ZeroNotEqual {
                return None;
            }
            timelock_t(sole_child(other)?)
        }
        Tag::ZeroNotEqual => timelock_t(zero_arm_other(sole_child(n)?)?),
        _ => None,
    }
}

/// `operand`'s inverse: the kind and operator-unit value a decoded
/// `older`/`after` node denotes. `older` carries bit 22 for 512-second
/// units; `after` is a time at or above 500,000,000 and a height below it
/// (BIP-68 / BIP-65, the same split §4c's bands are built on).
///
/// `pub(crate)`: `crate::render`'s abstract-mode template renderer needs
/// the same kind/value split to classify `older`/`after` operands into
/// equality classes. THE ONE DEFINITION of the bit-22-flag / 500,000,000
/// threshold split — `SEQUENCE_TYPE_FLAG`/`LOCKTIME_THRESHOLD` are imported
/// from `crate::compose` rather than redeclared, so there is exactly one
/// place either constant is written and exactly one place this split is
/// computed. An earlier draft had three: `compose`'s constants (unused
/// here), a local copy of both constants in this function, and a third
/// copy of the whole if/else in `render.rs`. A mutation of any single
/// threshold went undetected by the full crate suite under that shape;
/// collapsing to one call site each is what makes a mutation of
/// `LOCKTIME_THRESHOLD` observable at all.
pub(crate) fn lock_from_wire(tag: Tag, operand: u32) -> Lock {
    if tag == Tag::Older {
        if operand & SEQUENCE_TYPE_FLAG != 0 {
            return Lock {
                kind: LockKind::OlderUnits,
                value: operand & !SEQUENCE_TYPE_FLAG,
            };
        }
        return Lock {
            kind: LockKind::OlderBlocks,
            value: operand,
        };
    }
    if operand >= LOCKTIME_THRESHOLD {
        return Lock {
            kind: LockKind::AfterTime,
            value: operand,
        };
    }
    Lock {
        kind: LockKind::AfterHeight,
        value: operand,
    }
}

// ─────────────────────────────────────────────────────────────────────────
// Task 3: the two partitions over key identity.
//
// Two DIFFERENT relations, kept as two DIFFERENT functions (design §1A):
//
// - [`fp_partition`] is PER SPEND PATH: which slots within one `Branch`
//   share a master fingerprint. It exists for Liana's
//   `DuplicateOriginSamePath`.
// - [`key_partition`] is WHOLE-POLICY: which slots anywhere in the
//   descriptor share `(xpub bytes, origin path)`. It exists for Liana's
//   `DuplicateKey`.
//
// Collapsing them into one function/one output would make one of the two
// refusals uncomputable: `DuplicateOriginSamePath` needs the per-path
// scoping (two slots that share a fingerprint but sit in DIFFERENT spend
// paths are not what it is about), and `DuplicateKey` needs to see across
// branches (the `seated_same_key` fixture in `tests/common/mod.rs` puts its
// two same-key slots in DIFFERENT branches on purpose, to pin exactly this).
//
// Both, however, group by the SAME MECHANISM: walk slots in ascending
// order, cluster equal keys together, EXCEPT that a key equal to its
// type's ABSENT sentinel never joins another occurrence of itself — each
// absent-keyed slot is its own singleton, because an unmeasured absence is
// not a measured identity. That mechanism is `group_ascending`, the ONE
// implementation both partitions call; only the per-slot key extractor and
// its ABSENT test differ between them.
// ─────────────────────────────────────────────────────────────────────────

/// The ABSENT-fingerprint sentinel: `crate::validate::validate_origin_key_consistency`
/// already establishes (and `tests/zero_fingerprint_is_absent.rs` pins) that
/// an all-zero master fingerprint is what a producer writes when there is no
/// master to name, not a claim about one. That constant is private to its
/// call site there, so this is a SEPARATE definition of the same documented
/// value, not a shared one — see the module-level note in the Task 3 report
/// for why centralizing it was left out of this task's scope (only
/// `policy_shape.rs` is in this task's file list).
const ABSENT_FINGERPRINT: [u8; 4] = [0u8; 4];

/// The ABSENT-xpub sentinel, by the same argument the brief gives for
/// fingerprints: an all-zero 65-byte xpub slot names no key, so two slots
/// carrying it are two absences, not one shared identity.
const ABSENT_XPUB: [u8; 65] = [0u8; 65];

/// Cluster `slots` (visited in ascending order) into equal-key groups,
/// EXCLUDING any slot for which `key_of` returns `None` (no data recorded
/// at all — not even "known absent") and SPLITTING every slot whose key
/// satisfies `is_absent` into its own singleton group, regardless of
/// whether an earlier or later slot carries the identical absent value.
///
/// Because `slots` is visited ascending and each group's members are
/// appended in that same order, groups come out already ascending
/// internally, and in first-occurrence order — which for a strictly
/// ascending input is exactly "ordered by each group's lowest slot".
///
/// Linear `Vec` + `find`, not a `HashMap`: slot counts are bounded by `n`
/// (`u8`, so ≤ 256, and every concrete caller caps it far lower — see
/// `descriptor_with_pubkeys`'s `n ≤ 32`), so a scan is simpler and no
/// slower than hashing for this size, and it needs no `Hash` bound on `K`
/// (`OriginPath`, part of `key_partition`'s key, does not derive `Hash`).
fn group_ascending<K, S, F, A>(slots: S, key_of: F, is_absent: A) -> Vec<Vec<u8>>
where
    K: PartialEq,
    S: IntoIterator<Item = u8>,
    F: Fn(u8) -> Option<K>,
    A: Fn(&K) -> bool,
{
    let mut groups: Vec<(K, Vec<u8>)> = Vec::new();
    for slot in slots {
        let Some(key) = key_of(slot) else { continue };
        if is_absent(&key) {
            // Never search: an absent value must not merge with another
            // absent value, even though the two are byte-identical.
            groups.push((key, vec![slot]));
            continue;
        }
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, members)) => members.push(slot),
            None => groups.push((key, vec![slot])),
        }
    }
    groups.into_iter().map(|(_, members)| members).collect()
}

/// Per spend-path fingerprint partition (design §1A) — which of a
/// `Branch`'s slots are known to share a signer, WITHIN that one branch.
/// Exists for Liana's `DuplicateOriginSamePath`.
///
/// One entry per `s.branches[i]`, in the same order; each entry is that
/// branch's slots grouped by master fingerprint, per `group_ascending`'s
/// absence rule: two slots whose fingerprint is the ABSENT `[0u8; 4]`
/// sentinel are NOT known to share a signer and never join each other, and
/// a slot with no fingerprint recorded at all does not appear in any group.
///
/// `d` and `s` must describe the same descriptor (`s = policy_shape(d)` at
/// the call site, as every test here does) — this function does not
/// re-derive the shape, since [`policy_shape`] already is the one place
/// that walk is implemented.
///
/// # When `expand_per_at_n` fails: empty, but NOT proof there is no data
///
/// If `crate::canonicalize::expand_per_at_n(d)` fails (typically
/// `Error::MissingExplicitOrigin` — some `@N`'s origin path neither has an
/// explicit `path_decl`/override nor a canonical default for `d`'s
/// wrapper), every branch's group list comes back empty rather than
/// propagating the error.
///
/// **A prior version of this comment claimed that case meant "there is no
/// fingerprint data to group, by construction." That is false in general —
/// fix round 1, I-3 — and the failure is reachable with real data present:**
/// `expand_per_at_n`'s origin check is all-or-nothing **per descriptor**,
/// not per-slot (it returns on the *first* `@N` whose origin cannot
/// resolve), so ONE unresolved slot collapses every OTHER slot's real
/// `fingerprints`/`pubkeys` TLV entries to "unknown" here too. This is not a
/// hand-built edge case: `crate::decode::DecodeOpts::partial()` — an
/// already-shipped, documented "dead-card" decode mode used by `md decode`/
/// `md inspect` — deliberately swallows exactly that error so a card with an
/// unresolved origin still decodes, real key TLVs intact. Measured: a
/// `kofn_recovery`-shaped descriptor built with a real `fingerprints` entry
/// on slot 0 but no resolvable origin produces `fp_partition` output
/// (`[[], []]`) byte-identical to the genuinely template-only card this
/// function's test suite exercises.
///
/// So: **a caller cannot distinguish "no key data" from "key data present
/// but this descriptor's origin never resolved" by looking at this
/// function's return value.** The design (`DESIGN_coordinator_compatibility.md`
/// §1A, clause (a3)) names the unresolved-origin case its OWN verdict —
/// `Unproven { reason: NoEvidence }` — deliberately distinct from (a2)
/// template-only's `Unproven { reason: KeysAbsent }`. A caller that must
/// keep that distinction (the coordinator-compat `Skeleton` builder is the
/// motivating one) MUST check `expand_per_at_n`'s success independently —
/// or equivalently, `Descriptor::unresolved_origin_indices()` — rather than
/// inferring it from whether this function's output is empty, and MUST
/// derive "keys are present" from the raw TLV, never from partition
/// emptiness. **Corrected, fix round 1 (Task 4, I-1):** the shipped rule is
/// `Descriptor::is_wallet_policy()` — the `Pubkeys` TLV present and
/// non-empty — not `d.tlv.fingerprints.is_some() ||
/// d.tlv.pubkeys.is_some()` as an earlier draft of this comment claimed. A
/// `Fingerprints`-only card (no `Pubkeys`) is not "wallet-policy mode" by
/// that predicate's own definition, even though its `fp_partition` can be
/// non-empty; `crate::skeleton::skeleton`'s own test suite pins this
/// (`keys_present_is_read_from_tlv_presence_not_partition_emptiness`).
pub fn fp_partition(d: &crate::encode::Descriptor, s: &PolicyShape) -> Vec<Vec<Vec<u8>>> {
    let Ok(expanded) = crate::canonicalize::expand_per_at_n(d) else {
        return s.branches.iter().map(|_| Vec::new()).collect();
    };
    s.branches
        .iter()
        .map(|br| {
            group_ascending(
                br.slots.iter().copied(),
                |slot| expanded.get(slot as usize).and_then(|e| e.fingerprint),
                |fp| *fp == ABSENT_FINGERPRINT,
            )
        })
        .collect()
}

/// Whole-policy key partition (design §1A) — which slots ANYWHERE in the
/// descriptor, across every spend path, are known to be the same key.
/// Exists for Liana's `DuplicateKey`.
///
/// Groups every slot `0..d.n` by `(xpub bytes, origin path)` — "derivation"
/// in the design's clause means the origin path, the only derivation a
/// decoded md1 carries; there is no BIP-32 chain-code/depth data to derive
/// with. Per `group_ascending`'s absence rule: a slot whose xpub is the
/// ABSENT `[0u8; 65]` sentinel is its own singleton by the same argument as
/// the fingerprint rule (an unmeasured absence asserts no identity), and a
/// slot with no xpub recorded at all does not appear in any group.
///
/// Unlike [`fp_partition`], this is not scoped to one branch: two slots in
/// different spend paths that share a key both land in the same group here,
/// which is the whole reason this is a second function rather than a
/// per-branch view of the first.
///
/// # When `expand_per_at_n` fails: empty, but NOT proof there is no data
///
/// Same collapse as [`fp_partition`]'s, and the same correction applies
/// (fix round 1, I-3): an `expand_per_at_n` failure returns `Vec::new()`
/// here too, and that is reachable with real `pubkeys` TLV data present —
/// see `fp_partition`'s doc comment for the mechanism
/// (`DecodeOpts::partial()`'s dead-card mode, and the all-or-nothing-per-
/// descriptor shape of the origin check) and the measured counterexample.
/// The same constraint on callers holds: this function's emptiness does
/// NOT mean "no keys were recorded," and a caller needing that distinction
/// must check `expand_per_at_n` (or `Descriptor::unresolved_origin_indices()`)
/// directly rather than inferring it from this return value, and must
/// derive `keys_present` from the raw TLV rather than partition emptiness.
pub fn key_partition(d: &crate::encode::Descriptor) -> Vec<Vec<u8>> {
    let Ok(expanded) = crate::canonicalize::expand_per_at_n(d) else {
        return Vec::new();
    };
    group_ascending(
        0..d.n,
        |slot| {
            expanded
                .get(slot as usize)
                .and_then(|e| e.xpub.map(|xpub| (xpub.key, e.origin_path.clone())))
        },
        |(xpub, _origin): &([u8; 65], OriginPath)| *xpub == ABSENT_XPUB,
    )
}

#[cfg(test)]
mod derive_feature_tests {
    //! Fable review I-2: the type rule needs `miniscript`, which only the
    //! `derive` feature brings. Run with and without it:
    //! `cargo test -p md-codec --lib derive_feature_tests` and the same with
    //! `--no-default-features`.

    /// `wsh(multi(2,@0/<0;1>/*,@1/<0;1>/*))` at `--path bip48`: valid
    /// miniscript with a complete walk.
    const MULTI_2_OF_2: &str = "md1pq2tvyyy4qqxppsg2l3zya7xsu4njw";

    #[test]
    fn a_typed_card_is_summarised_only_when_the_type_rule_can_run() {
        let d = crate::decode::decode_md1_string(MULTI_2_OF_2).expect("decodes");
        let shape = super::policy_shape(&d);
        let key = crate::skeleton::skeleton(&d);
        if cfg!(feature = "derive") {
            assert!(super::policy_type_checks(&d));
            assert!(shape.complete);
            assert!(key.is_ok(), "{key:?}");
        } else {
            assert!(!super::policy_type_checks(&d));
            assert!(!shape.complete, "no summary on the walk alone");
            let e = key.expect_err("no key without the type rule");
            assert_eq!(e, crate::skeleton::SkeletonError::NotMiniscript);
            assert!(
                e.to_string().contains("without its `derive` feature"),
                "{e}"
            );
        }
    }

    /// No new card is written unchecked; one that exists still prints.
    #[test]
    fn a_new_card_is_written_only_when_the_type_rule_can_run() {
        let d = crate::decode::decode_md1_string(MULTI_2_OF_2).expect("decodes");
        assert!(crate::split_unadmitted(&d).is_ok());
        for got in [
            crate::encode_payload(&d).map(|_| ()),
            crate::encode_md1_string(&d).map(|_| ()),
            crate::split(&d).map(|_| ()),
            d.canonical_payload_bytes().map(|_| ()),
        ] {
            if cfg!(feature = "derive") {
                assert_eq!(got, Ok(()));
            } else {
                assert_eq!(
                    got.unwrap_err().to_string(),
                    "the policy fails the miniscript type check: md-codec was built without its \
                     `derive` feature, so it cannot run the check"
                );
            }
        }
    }
}
