//! Taproot use-site-override classification predicates (#25/#26).
//!
//! The SINGLE source of the two predicates that partition a taproot
//! use-site-override md1 card into {faithfully-reconstructable} vs
//! {loud-refuse + engrave-advisory}. They live HERE — a tiny `md_codec`-only
//! leaf module — rather than in `cmd::restore`, so BOTH the binary's
//! `cmd::restore` (the restore guard + the classify-reroute) AND
//! `unrestorable_advisory` (the engrave advisory, which is mounted into the LIB
//! crate under `cfg(fuzzing)` where `cmd` is absent) can reach them via one
//! crate-root path. Co-locating them in `cmd::restore` previously broke
//! `cargo fuzz build` (E0433: `unrestorable_advisory` could not resolve
//! `crate::cmd::restore::…` under `cfg(fuzzing)`) — FOLLOWUP
//! `fuzz-build-broken-unrestorable-advisory-references-bin-only-cmd`.
//!
//! Both functions are PURE structural reads of the on-the-wire
//! `md_codec::Descriptor` (tree tag + body + TLV); no toolkit-internal deps.
//! Sharing one expression is load-bearing: the advisory fires IFF restore
//! refuses (`taproot_override_card && !restorable_taproot_override_card`) — a
//! single source guarantees that parity cannot drift.

/// Whether `d` is a taproot card carrying per-`@N` use-site overrides — the
/// BLANKET predicate (#25). The RESTORABLE subset of these (non-hardened
/// `tr(NUMS, multi_a)`) is carved out by `restorable_taproot_override_card`
/// (#26) and reconstructs faithfully via the per-`@N` multipath builder; the
/// REMAINDER (a `sortedmulti_a` tap leaf, a non-NUMS internal/trunk key, or a
/// hardened use-site) routes around the faithful per-`@N` path and would
/// mis-render, so it stays REFUSED (FOLLOWUP
/// `restore-md1-taproot-use-site-override-arm`). This blanket predicate is the
/// base term shared by the restore guard (P2.3) and the engrave advisory (P2.4,
/// `unrestorable_advisory.rs`), each of which subtracts `restorable_…` so the
/// advisory fires IFF restore refuses (exact parity).
pub(crate) fn taproot_override_card(d: &md_codec::Descriptor) -> bool {
    matches!(d.tree.tag, md_codec::Tag::Tr) && d.tlv.use_site_path_overrides.is_some()
}

/// The RESTORABLE subset of `taproot_override_card`: a taproot override card the
/// toolkit CAN now reconstruct faithfully per-`@N` (#26). This is the SINGLE
/// source shared VERBATIM by the restore guard (P2.3, `restore.rs`), the
/// classify-reroute (P2.2, the `Template` arm at the sole `classify_taproot_restore`
/// caller), AND the engrave advisory (P2.4, `unrestorable_advisory.rs`) — so
/// guard-admits ⟺ classify-reroutes ⟺ advisory-silent (single expression ⇒ exact
/// parity; mirrors #25's hardened/override parity). The four conjuncts:
/// 1. `taproot_override_card(d)` — `Tag::Tr` root ∧ `use_site_path_overrides`.
/// 2. NUMS internal key (D7 — a real/non-NUMS trunk key is out of scope; the
///    `@-in-both` and per-`@N` non-NUMS internal cases are not yet covered).
/// 3. the sole tap-script leaf is a PLAIN `MultiA` (NOT `SortedMultiA` — md-codec
///    0.37.0 still hard-`Err`s `SortedMultiA` as a non-root tap leaf; that leg
///    rides the `taproot-coverage-cycle-on-miniscript-gt-13-1-0` umbrella).
/// 4. NO hardened use-site anywhere (`/*h` or a hardened multipath alt) — watch-only
///    cannot derive hardened (#25 Point B, reused verbatim).
///
/// Conjuncts 2+3 are read off the wire tree using the EXACT `Body::Tr {
/// internal_key: NumsPoint, tree: Some(inner) }` destructure `classify_taproot_restore` uses, so the
/// predicate's NUMS/leaf read CANNOT diverge from classify (R0 Min-B). A
/// `tree: None` (keypath-only tr) or non-`Body::Tr` body yields `false`.
pub(crate) fn restorable_taproot_override_card(d: &md_codec::Descriptor) -> bool {
    use md_codec::tree::Body;
    if !taproot_override_card(d) {
        return false;
    }
    if md_codec::to_miniscript::has_hardened_use_site(d) {
        return false;
    }
    match &d.tree.body {
        Body::Tr {
            internal_key: md_codec::tree::InternalKey::NumsPoint,
            tree: Some(inner),
        } => inner.tag == md_codec::Tag::MultiA,
        // Non-NUMS trunk (D7 out of scope), a wire-kind-1 Liana unspendable
        // key (Liana gives a signer in two spending paths `<2;3>/*` in the
        // second, but md-codec does not write such a card), keypath-only tr
        // (`tree: None`), or a non-`Tr` body all fall through to unrestorable.
        _ => false,
    }
}

/// `true` iff `Tag::SortedMultiA` occurs anywhere in the subtree.
fn subtree_contains_sortedmulti_a(n: &md_codec::tree::Node) -> bool {
    use md_codec::tree::Body;
    if n.tag == md_codec::Tag::SortedMultiA {
        return true;
    }
    match &n.body {
        Body::Children(c) => c.iter().any(subtree_contains_sortedmulti_a),
        Body::Variable { children, .. } => children.iter().any(subtree_contains_sortedmulti_a),
        Body::Tr { tree, .. } => tree.as_deref().is_some_and(subtree_contains_sortedmulti_a),
        _ => false,
    }
}

/// `inner` is the script tree of a `tr()` card. `true` iff it holds a
/// `sortedmulti_a` that is not the tree's single leaf: the shape the restore of
/// a KEYED card refuses (`cmd::restore::classify_taproot_restore`) and `bundle`
/// warns about (`unrestorable_advisory`), from this one expression. A template
/// card of the same shape completes with `--expect-wallet-id` or with each
/// cosigner at its slot, not with `--search-address`
/// (`sorted_leaf_of_many_beside_other_leaves`).
pub(crate) fn sortedmulti_a_beside_other_leaves(inner: &md_codec::tree::Node) -> bool {
    inner.tag != md_codec::Tag::SortedMultiA && subtree_contains_sortedmulti_a(inner)
}

/// `sortedmulti_a_beside_other_leaves` with two or more keys in such a leaf.
/// Those keys give the same address in any order, so an address names two or
/// more assignments of a template card: `--search-address` says AMBIGUOUS.
pub(crate) fn sorted_leaf_of_many_beside_other_leaves(inner: &md_codec::tree::Node) -> bool {
    use md_codec::tree::Body;
    fn has(n: &md_codec::tree::Node) -> bool {
        match &n.body {
            Body::MultiKeys { indices, .. } => {
                n.tag == md_codec::Tag::SortedMultiA && indices.len() > 1
            }
            Body::Children(c) | Body::Variable { children: c, .. } => c.iter().any(has),
            _ => false,
        }
    }
    sortedmulti_a_beside_other_leaves(inner) && has(inner)
}

/// The CUSTOM (divergent per-cosigner) use-site on a NUMS-taproot card — the
/// RESTORABLE `tr(NUMS, multi_a)` override subset that #26/v0.59.1 reconstructs
/// faithfully BUT that no known wallet produces (every standard wallet uses ONE
/// uniform `<0;1>/*` suffix across all cosigners). Cycle Y (v0.73.3) fires a LOUD
/// funds-safety advisory for exactly this shape at engrave AND restore (the
/// reconstruction is UNCHANGED — proceed-and-warn, not refuse).
///
/// This is the EXACT complement of the un-restorable taproot advisory
/// (`taproot_override_card && !restorable_taproot_override_card`,
/// `unrestorable_advisory.rs`): the two are MUTUALLY EXCLUSIVE for any taproot
/// override card, and BASELINE `tr(NUMS, multi_a)` (no `use_site_path_overrides`
/// → `None` → `taproot_override_card == false`) fires NEITHER.
///
/// Single-sourced here so the engrave-surface advisory (`unrestorable_advisory`,
/// reachable under `cfg(fuzzing)`) and the restore-surface advisory
/// (`cmd::restore::run_multisig`) share ONE expression and cannot drift.
pub(crate) fn custom_use_site_nums_taproot_card(d: &md_codec::Descriptor) -> bool {
    taproot_override_card(d) && restorable_taproot_override_card(d)
}

#[cfg(test)]
mod custom_use_site_predicate_tests {
    //! Cycle Y (v0.73.3) truth table for `custom_use_site_nums_taproot_card` —
    //! the LOUD funds-safety advisory trigger. Each `Descriptor` is reassembled
    //! from a REAL md1 card (generated offline via `mnemonic bundle` over the
    //! fixed C0/C1/C2 phrases) through `md_codec::chunk`, the identical wire path
    //! `restore --md1` walks — so the predicate sees exactly the on-the-wire
    //! tree/TLV shape, not a hand-forged literal. The fixtures mirror the
    //! `restorable_taproot_override_card` truth table in `cmd::restore`.
    use super::*;

    fn desc(cards: &[&str]) -> md_codec::Descriptor {
        md_codec::chunk::reassemble(cards).expect("reassemble md1 cards")
    }

    // `tr(NUMS,multi_a(2,@0/<0;1>/*,@1/<2;3>/*))` — divergent override, NUMS
    // internal, plain MultiA leaf, non-hardened → CUSTOM-restorable → TRUE.
    const NUMS_MULTI_A_OVERRIDE: &[&str] = &[
        "md1pn2jg3qqypfdsssjuqqcrfqy9qtfs9pvz7z883w6ptwrg3hcnt3fqqqqqqqfakymkgtrr03nck0",
        "md1pn2jg3qy27mzhsme0tj0emujwme0w4xn65eg5g7fttuc4uyp0u8se3lqpevv2n6vyc83f6ymxku",
        "md1pn2jg3qgmmdv5lrhjcesgm3gx9f8lnrphzqtlt9x79ycgfr0j0nxepsqqqqqpeml5wg0nuwmga2",
        "md1pn2jg3q068fd0e4qk35608ypmu5jukla2d3n3a0rjn8vtdkmaf5ely06zgzes3yfpn7kyva20e8",
        "md1pn2jg3qjyq8gqn55sa4xm6pve4c8f78rzhtg8cjktw7aryhcgeak4fvgqqzf5myw26eexcx",
    ];
    // `tr(NUMS,multi_a(2,@0/<0;1>/*,@1/<0;1>/*))` — UNIFORM suffix across all
    // cosigners → `use_site_path_overrides` is `None` → `taproot_override_card`
    // false → CUSTOM predicate FALSE (the load-bearing baseline-silence cell).
    const NUMS_MULTI_A_BASELINE_UNIFORM: &[&str] = &[
        "md1p7vt8pqqypfdsssjuqqcrfqy9p0prnchdq4hp5gmuf4c5sqqqqqqy7mptmv2c9jruytjunaq6x",
        "md1p7vt8pq8phj7hylnheyahj7a2d84fj3g3ujkhe3tcgzlc0pnr7qrjcc4xdaksmavxyq24wptlj",
        "md1p7vt8pqt98caukxvzxu2p32fluccdcszl6efh3fxzzgmunuekgvqqqqqqw05gfy8f75d4kkv46",
        "md1p7vt8pq0fd0e4qk35608ypmu5jukla2d3n3a0rjn8vtdkmaf5ely06zgzes3sz7jhua3qweymr",
        "md1p7vt8pqssqaqzwjjrk5m0g9nxhqa8cuv2adqlz2edmm5vjlpr8k6493qu4t0zch6dv9cs",
    ];
    // `tr(NUMS,sortedmulti_a(...))` override — md-codec render gap → un-restorable
    // → CUSTOM predicate FALSE (fires the CALM advisory, not the loud one).
    const NUMS_SORTEDMULTI_A_OVERRIDE: &[&str] = &[
        "md1pu3zepqqypfdsssj5qqcrfyy9qtfs9pvz7z883w6ptwrg3hcnt3fqqqqqqpwaq8qjvmhjuh7yyu",
        "md1pu3zepq8ru59s2su80aw2q4wgdpapgfl4pkhsdyytkwl5z8lphut2hvvpp5wl4ngxgce5r0r9rt",
        "md1pu3zepqtalwd7s7d5e8l2xm3y3xzfmadfj6e20ur0anz7jwkzae8efsqqqqqznuxjwm7tzwqysd",
        "md1pu3zepqwv58da6c23hjuw4ypg96ztz75f8wrrussm59fetnh6s7yxw3wtcr89cfwragvls4dwxg",
        "md1pu3zepqjq6k5jt8ymyydynzrv4kudj9m56mcqpxckrlzeq339uepg0p7qqwwkwugurnakxf",
    ];
    // `tr(@0,multi_a(...))` override — real (non-NUMS) trunk key (D7) → CUSTOM
    // predicate FALSE.
    const NON_NUMS_MULTI_A_OVERRIDE: &[&str] = &[
        "md1pmsyd3sqyzfdsssjspzgppvq6wcqp4q2zc97v883w6pfhp5gmuv2ry2qrrtelqqqrkqw5ge3fj4ft",
        "md1pmsyd3syqqqqhwsv0jskp2rsal4egz4ep5859p875x67p5s3wem7sgluxl3d2a3sx34q9ycyg2lhh",
        "md1pmsyd3sgyx3m7halwd7s7d5e8l2xm3y3xzfmadfj6e20ur0anz7jwkzae8efgqqqxuntpqh4ypqu0",
        "md1pmsyd3svqqpfejsahhtp2x7t365s9qhgfvt63yacv0jzrws489wwl2rcse69e0qvu27lhesut5zs0",
        "md1pmsyd3ssuhzq6k5jt8ymyydynzrv4kudj9m56mcqpxckrlzeq339uepg0plqqqqqex7ds8xn8zdfp",
        "md1pmsyd3s5qqgjshlaruhytwx696ej6trer6486ajnxplvwf3eqy7pewnjclmrwq6se6h5ja7rxr772",
        "md1pmsyd3se09hdq9zxg25mzsetnyhhc2j7yvnr37vchl8xc05vf2pnnz46fgquyplc66tdpe8y",
    ];
    // `tr(NUMS,multi_a(...,@1/<2;3>/*h))` — hardened alt → un-restorable → CUSTOM
    // predicate FALSE.
    const NUMS_MULTI_A_HARDENED_OVERRIDE: &[&str] = &[
        "md1p3rcmpqqypfdsssj5qqcrfqy9qtfs9pwz7z883w6ptwrg3hcnt3fqqqqqqpwaq3gqd3w9y485m2",
        "md1p3rcmpq8ru59s2su80aw2q4wgdpapgfl4pkhsdyytkwl5z8lphut2hvvpp5wl4p5njkhznp87jg",
        "md1p3rcmpqtalwd7s7d5e8l2xm3y3xzfmadfj6e20ur0anz7jwkzae8efsqqqqqznw6854sajqylpw",
        "md1p3rcmpqwv58da6c23hjuw4ypg96ztz75f8wrrussm59fetnh6s7yxw3wtcr89cmjk8xzfqmf4ht",
        "md1p3rcmpqjq6k5jt8ymyydynzrv4kudj9m56mcqpxckrlzeq339uepg0p7qqlu0f2nw65zxt2",
    ];

    #[test]
    fn custom_nums_multi_a_override_is_true() {
        let d = desc(NUMS_MULTI_A_OVERRIDE);
        assert!(taproot_override_card(&d), "must be a taproot override card");
        assert!(
            custom_use_site_nums_taproot_card(&d),
            "non-hardened tr(NUMS,multi_a) divergent override is the CUSTOM-restorable case"
        );
    }

    #[test]
    fn baseline_uniform_nums_multi_a_is_false() {
        let d = desc(NUMS_MULTI_A_BASELINE_UNIFORM);
        assert!(
            !taproot_override_card(&d),
            "uniform <0;1>/* across all cosigners → no use-site overrides → not a card"
        );
        assert!(
            !custom_use_site_nums_taproot_card(&d),
            "BASELINE (uniform) tr(NUMS,multi_a) must NOT fire the loud advisory"
        );
    }

    #[test]
    fn sortedmulti_a_override_is_false() {
        let d = desc(NUMS_SORTEDMULTI_A_OVERRIDE);
        assert!(taproot_override_card(&d), "must be a taproot override card");
        assert!(
            !custom_use_site_nums_taproot_card(&d),
            "sortedmulti_a leaf is un-restorable → loud advisory must NOT fire"
        );
    }

    #[test]
    fn non_nums_trunk_override_is_false() {
        let d = desc(NON_NUMS_MULTI_A_OVERRIDE);
        assert!(taproot_override_card(&d), "must be a taproot override card");
        assert!(
            !custom_use_site_nums_taproot_card(&d),
            "non-NUMS real-trunk internal key is D7 out of scope → loud advisory must NOT fire"
        );
    }

    #[test]
    fn hardened_override_is_false() {
        let d = desc(NUMS_MULTI_A_HARDENED_OVERRIDE);
        assert!(taproot_override_card(&d), "must be a taproot override card");
        assert!(
            !custom_use_site_nums_taproot_card(&d),
            "a hardened use-site override is un-restorable → loud advisory must NOT fire"
        );
    }

    #[test]
    fn mutually_exclusive_with_unrestorable_taproot_advisory() {
        // For ANY taproot override card, the CUSTOM (loud) trigger and the
        // un-restorable (calm) trigger are MUTUALLY EXCLUSIVE; BASELINE fires
        // neither. This is the single-source parity invariant.
        for cards in [
            NUMS_MULTI_A_OVERRIDE,
            NUMS_SORTEDMULTI_A_OVERRIDE,
            NON_NUMS_MULTI_A_OVERRIDE,
            NUMS_MULTI_A_HARDENED_OVERRIDE,
        ] {
            let d = desc(cards);
            let loud = custom_use_site_nums_taproot_card(&d);
            let calm = taproot_override_card(&d) && !restorable_taproot_override_card(&d);
            assert!(
                loud ^ calm,
                "exactly one of {{loud, calm}} must fire for a taproot override card"
            );
        }
        // BASELINE (uniform) fires NEITHER.
        let d = desc(NUMS_MULTI_A_BASELINE_UNIFORM);
        let loud = custom_use_site_nums_taproot_card(&d);
        let calm = taproot_override_card(&d) && !restorable_taproot_override_card(&d);
        assert!(!loud, "baseline: not loud");
        assert!(!calm, "baseline: not calm (not an override card at all)");
    }
}
