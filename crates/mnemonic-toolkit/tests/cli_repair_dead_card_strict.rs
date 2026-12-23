//! P2.4 (pathless/dead-card partial-decode) — `repair` STAYS STRICT.
//!
//! Per `design/IMPLEMENTATION_PLAN_pathless_partial_decode.md` §P2.4 +
//! `design/SPEC_pathless_partial_decode.md` (per-command table): `repair` does
//! NOT opt into partial-decode. A `canonical_origin == None` md1 card whose
//! origin is elided-and-unresolvable (a "dead card") is UN-repairable — its
//! strict `decode_with_correction` oracle rejects the post-correction decode →
//! exit 2 (fail-closed, UNCHANGED). Partial-repair of a corrupted pathless card
//! is the explicit FOLLOWUP `repair-corrupted-pathless-card-partial`, NOT built
//! here.

#![allow(missing_docs)]

use assert_cmd::Command;
use md_codec::origin_path::{OriginPath, PathDeclPaths};

/// FROZEN keyed cards WITH origin (from `mnemonic bundle`), elided in-crate to
/// dead cards. Single-sig `wsh(pk)` (`m/48'/0'/0'`) + multisig
/// `tr(sortedmulti_a)` (`m/87'/0'/0'`).
const SS_MD1_ORIGIN: &[&str] = &[
    "md1pnj5qqsqyq8dssssqrq3g95zux3r03z4qsalqym4w2v94v67fsn3s2hdsj6ktpeutw",
    "md1pnj5qqs878tx6cwawenfqvrcrrnhmxtcmjqrh5pgq9vmnu3qauuzgz2pz0k8gevpd6",
    "md1pnj5qqs2q2x782dxk8k9530lp82rkghacg4rqhn4rmrykjllqqf0tcsj2hjz5cd",
];
const MULTI_MD1_ORIGIN: &[&str] = &[
    "md1pawlyqcqyp80tcggqpsxjgg2z7zts6yd7x2ry2qrptsfqha67c26qdy32l4cf4l7vcguc5d0hr0pzj9n7sg",
    "md1pawlyqcyfl3e49pm4y695twfagxypd9xgqye0jgkjgth9szr6gztx47924sma9eav6pm4cjzesj0w9qjxn5",
    "md1pawlyqcgn9uc3dm3qa03segkzv4p2nnjcdqmrkhm4vlkzj56a4uweq6nmzrcl0qaxcawdp0ds05qkagcjze",
    "md1pawlyqcdef7u5p038j900ye439hsphez506fra5k3eac5kg0n7jhn3kpzpna6n0lygqjezzhl6uteff5",
];

fn dead(md1_with_origin: &[&str]) -> Vec<String> {
    let mut d = md_codec::chunk::reassemble(md1_with_origin).expect("decode keyed card");
    d.path_decl.paths = PathDeclPaths::Shared(OriginPath { components: vec![] });
    md_codec::chunk::split(&d).expect("split dead card")
}

fn repair_exit(dead_chunks: &[String]) -> Option<i32> {
    let mut args = vec!["repair".to_string()];
    for c in dead_chunks {
        args.push("--md1".into());
        args.push(c.clone());
    }
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(&args)
        .output()
        .unwrap()
        .status
        .code()
}

#[test]
fn repair_untouched_singlesig_dead_card_exits_2() {
    assert_eq!(
        repair_exit(&dead(SS_MD1_ORIGIN)),
        Some(2),
        "an untouched single-sig dead card is UN-repairable → exit 2 (strict, unchanged)"
    );
}

#[test]
fn repair_untouched_multisig_dead_card_exits_2() {
    assert_eq!(
        repair_exit(&dead(MULTI_MD1_ORIGIN)),
        Some(2),
        "an untouched multisig dead card is UN-repairable → exit 2 (strict, unchanged)"
    );
}
