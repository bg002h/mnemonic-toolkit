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
    "md1pevq0ssqyq8dssssqrq3g95zux3r03x4zsqqqqqq80cpxatjnpdtxh602pd7qnd725y",
    "md1pevq0ssxfsn3huwkd4sa6anxjqc8sx880kvh3hyq80gzsq2eh8ezpmrdcvvf6ecc5yc",
    "md1pevq0sst8qnq9r0r4xntrmz6ghlsn4pmyt7uy23ste63a3jtf0lsqycajymxty4hq0",
];
const MULTI_MD1_ORIGIN: &[&str] = &[
    "md1pchzrpqqyp80tcggqpsxjgg2z7zts6yd7x2ry2qrrt3fqqqqqqq9lwhkzksrg9xzawyhqnt37r",
    "md1pchzrpqyj9t7hpxhlenprnzsfl3e49pm4y695twfagxypd9xgqye0jgkjgthqg6c5yhysn7q2s",
    "md1pchzrpq2cppayp9n2lz42cd7ju7kdqa6uzvhnz9hwyr47xr9zcqqqqqqzv4pgssqd28mlh3x9a",
    "md1pchzrpqdfeevxsd3mta6k0mpf2dw678vsdfa3pu0hswnvwhxsh98mjs97y7gs7v7e2fcemgc8m",
    "md1pchzrpqj77fntzt0qr0j9gl5j8mfdrnm3fvsl8a908rvzyr8m4xl7gsqzzkdvu58wfu3z",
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
