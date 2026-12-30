//! GAP 1 — taproot restore contracts: faithful reconstruction (T3-partial,
//! v0.55.1) + the remaining refusal arms.
//!
//! `bundle --descriptor` emits a FAITHFUL md1 for taproot policies beyond
//! single-leaf NUMS `multi_a`/`sortedmulti_a`. Since v0.55.1, `restore --md1`
//! faithfully reconstructs the Display-safe subset — single-leaf and depth-1
//! two-leaf `tr(NUMS,…)` general policies — via the same general-policy arm as
//! wsh (`faithful_multisig_descriptor`); the md-codec NUMS `Single` internal
//! key passes through `ReconstructTranslator` strict-NUMS-only.
//!
//! Still refused (each pinned below, all `ModeViolation` exit 2, slug-citing):
//! - non-NUMS (cosigner) internal key — SUPPORTED since v0.55.3 for general
//!   policies at any depth + distinct-trunk multisig; only the `@-in-both` shape
//!   (trunk key also a leaf key) stays refused
//!   (`restore-non-nums-tr-internal-key-also-in-leaf`),
//! - `sortedmulti_a` under a `TapTree`
//!   (`md-codec-sortedmulti-a-to-miniscript-rendering-gap`).
//!
//! Depth ≥2 tap trees were refused until 2026-08-20 and now reconstruct
//! (cells 5 and 6).
//!
//! The reconstructed descriptor is asymmetric to the bundle input ON PURPOSE:
//! md-codec wallet-policy cards carry [chain_code‖pubkey] (no depth/parent), so
//! restore prints depth-0 `xpub661My…` keys + the `<0;1>/*` multipath + the
//! NUMS H-point HEX (not the literal `NUMS` token). Goldens derived once from
//! the binary, eyeballed, pinned (v0.49.1 precedent).
//!
//! FOLLOWUP `restore-general-and-multi-leaf-taproot-roundtrip` (T3-partial).

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::Value;

// The 3-cosigner trio, lifted from `cli_bundle_import_json.rs:312-314`: three
// distinct fingerprints, three distinct xpubs, all `[fp/87'/0'/0']…/<0;1>/*`
// watch-only (concrete `bundle --descriptor`, no seed).
const K0: &str = "[73c5da0a/87'/0'/0']xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM/<0;1>/*";
const K1: &str = "[b8688df1/87'/0'/0']xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9/<0;1>/*";
const K2: &str = "[28645006/87'/0'/0']xpub6DB7HNqw6CZojxN85NuFTPWZhi2FagSnexPS1rv3nYQhngkmdHgb7iebYvTFmFKKDA3ozf5yezDsCH6cXAw3WZijviSZtZC2hjHn2uazz4z/<0;1>/*";

/// BIP-341 NUMS H-point, x-only hex — the reconstructed internal key.
const NUMS_HEX: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

/// `bundle --descriptor <desc> --network mainnet --json` → (md1 chunks, emitted `.descriptor`).
fn bundle_md1(desc: &str) -> (Vec<String>, String) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "bundle",
            "--descriptor",
            desc,
            "--network",
            "mainnet",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let v: Value = serde_json::from_slice(&out).expect("bundle --json output");
    let chunks: Vec<String> = v["md1"]
        .as_array()
        .expect("md1 array")
        .iter()
        .map(|c| c.as_str().expect("md1 chunk str").to_string())
        .collect();
    let descriptor = v["descriptor"]
        .as_str()
        .expect("descriptor str")
        .to_string();
    (chunks, descriptor)
}

/// `restore --network mainnet --md1 <chunk>` per chunk (mirrors `cli_restore_multisig.rs`).
fn restore_args(md1: &[String]) -> Vec<String> {
    let mut a = vec!["restore".to_string(), "--network".into(), "mainnet".into()];
    for c in md1 {
        a.push("--md1".into());
        a.push(c.clone());
    }
    a
}

// ─── Faithful reconstruction (T3-partial, v0.55.1) ──────────────────────────

// Goldens: derive-once-then-pin from the binary (NEVER hand-constructed by
// hex-substituting the input — the keys are md-codec depth-0 reconstructions
// `xpub661My…`, NOT the bundle-input account xpubs; v0.49.1 I2 trap).
const GOLDEN_DESC_SINGLE_LEAF: &str = "descriptor: tr(50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0,and_v(v:pk([73c5da0a/87'/0'/0']xpub6BemYiVNp19a1SyyZSfGjq1cGbiBf4zSe4aPtayb3z18XpxVDc9biYKZf6x59n3ygbD2cChbh9yPZLguns3v7Jb5UByfgur7nd4rN9cAXyh/<0;1>/*),after(12000000)))#ncraj2ld";
const GOLDEN_ADDR_SINGLE_LEAF: &str =
    "first recv: bc1pq0x9jpvsdkmw3gd87xznly7yxdgt0u4mmchhuyjqv2eckhxd0znq305vxy";
const GOLDEN_DESC_TWO_LEAF: &str = "descriptor: tr(50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0,{pk([73c5da0a/87'/0'/0']xpub6BemYiVNp19a1SyyZSfGjq1cGbiBf4zSe4aPtayb3z18XpxVDc9biYKZf6x59n3ygbD2cChbh9yPZLguns3v7Jb5UByfgur7nd4rN9cAXyh/<0;1>/*),pk([b8688df1/87'/0'/0']xpub6BemYiVNp19ZzNRrxhwXbi7QAtviUfRXBNX4Bq1S1LDgWPsZuXmgMtbjiEFwTeGKnR9CZrdgCVeqDQ8WhFPwPXvWbLBZHTyrg1ZHURg94U4/<0;1>/*)})#g7g9px4c";
const GOLDEN_ADDR_TWO_LEAF: &str =
    "first recv: bc1prgf4vyj0tgqwykeg3hzxrzk5cqtc0awjqg2dh8ksts77tuz20xpqkms0ch";
const GOLDEN_DESC_MULTI_A_2LEAF: &str = "descriptor: tr(50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0,{multi_a(2,[73c5da0a/87'/0'/0']xpub6BemYiVNp19a1SyyZSfGjq1cGbiBf4zSe4aPtayb3z18XpxVDc9biYKZf6x59n3ygbD2cChbh9yPZLguns3v7Jb5UByfgur7nd4rN9cAXyh/<0;1>/*,[b8688df1/87'/0'/0']xpub6BemYiVNp19ZzNRrxhwXbi7QAtviUfRXBNX4Bq1S1LDgWPsZuXmgMtbjiEFwTeGKnR9CZrdgCVeqDQ8WhFPwPXvWbLBZHTyrg1ZHURg94U4/<0;1>/*),pk([28645006/87'/0'/0']xpub6BemYiVNp19ZzE9EkGbRXq6ngj5nAsy1eVpJKQMi2ZkRPSGVRjxxkWpCR2M8APkTJ6rM3DniPzdzDJKS8Kxo5iTj8RZAdpAUXAbsvhBmpS9/<0;1>/*)})#nznzux2d";
const GOLDEN_ADDR_MULTI_A_2LEAF: &str =
    "first recv: bc1pw49n2w6ydsnmdcufryu6r3agpw3k4hmkhkzfr9z3wqs3xuvx74as88s86m";

// Non-NUMS ("real key at the trunk") goldens — captured-once from the binary in
// Step 4 (v0.55.3). DO NOT hand-construct (md-codec depth-0 xpub661My…
// reconstructions, not the bundle-input account xpubs). The trunk MUST render
// as a REAL xpub (K2 depth-0), NOT the 50929b74… NUMS hex.
const GOLDEN_DESC_NON_NUMS_GENERAL: &str = "descriptor: tr([28645006/87'/0'/0']xpub6BemYiVNp19ZzE9EkGbRXq6ngj5nAsy1eVpJKQMi2ZkRPSGVRjxxkWpCR2M8APkTJ6rM3DniPzdzDJKS8Kxo5iTj8RZAdpAUXAbsvhBmpS9/<0;1>/*,and_v(v:pk([73c5da0a/87'/0'/0']xpub6BemYiVNp19a1SyyZSfGjq1cGbiBf4zSe4aPtayb3z18XpxVDc9biYKZf6x59n3ygbD2cChbh9yPZLguns3v7Jb5UByfgur7nd4rN9cAXyh/<0;1>/*),older(144)))#mjf06e2v";
const GOLDEN_ADDR_NON_NUMS_GENERAL: &str =
    "first recv: bc1pl6nt2ul52gjdtp5lkfgy7l34ux8yv0pc9r7tx8hkjuxrmg6x25ps0nvn6t";
const GOLDEN_DESC_NON_NUMS_MULTI_A: &str = "descriptor: tr([28645006/87'/0'/0']xpub6BemYiVNp19ZzE9EkGbRXq6ngj5nAsy1eVpJKQMi2ZkRPSGVRjxxkWpCR2M8APkTJ6rM3DniPzdzDJKS8Kxo5iTj8RZAdpAUXAbsvhBmpS9/<0;1>/*,multi_a(2,[73c5da0a/87'/0'/0']xpub6BemYiVNp19a1SyyZSfGjq1cGbiBf4zSe4aPtayb3z18XpxVDc9biYKZf6x59n3ygbD2cChbh9yPZLguns3v7Jb5UByfgur7nd4rN9cAXyh/<0;1>/*,[b8688df1/87'/0'/0']xpub6BemYiVNp19ZzNRrxhwXbi7QAtviUfRXBNX4Bq1S1LDgWPsZuXmgMtbjiEFwTeGKnR9CZrdgCVeqDQ8WhFPwPXvWbLBZHTyrg1ZHURg94U4/<0;1>/*))#z0pappmq";
const GOLDEN_ADDR_NON_NUMS_MULTI_A: &str =
    "first recv: bc1pzzpugq56ylc85m4q90gyyy7dsmdfdlzxdmz3dsvezq4946598s3shxp2j9";
const GOLDEN_DESC_NON_NUMS_SORTEDMULTI_A: &str = "descriptor: tr([28645006/87'/0'/0']xpub6BemYiVNp19ZzE9EkGbRXq6ngj5nAsy1eVpJKQMi2ZkRPSGVRjxxkWpCR2M8APkTJ6rM3DniPzdzDJKS8Kxo5iTj8RZAdpAUXAbsvhBmpS9/<0;1>/*,sortedmulti_a(2,[73c5da0a/87'/0'/0']xpub6BemYiVNp19a1SyyZSfGjq1cGbiBf4zSe4aPtayb3z18XpxVDc9biYKZf6x59n3ygbD2cChbh9yPZLguns3v7Jb5UByfgur7nd4rN9cAXyh/<0;1>/*,[b8688df1/87'/0'/0']xpub6BemYiVNp19ZzNRrxhwXbi7QAtviUfRXBNX4Bq1S1LDgWPsZuXmgMtbjiEFwTeGKnR9CZrdgCVeqDQ8WhFPwPXvWbLBZHTyrg1ZHURg94U4/<0;1>/*))#stl5u6c3";
// Intentionally identical to GOLDEN_ADDR_NON_NUMS_MULTI_A: sortedmulti_a(2,K0,K1)
// and multi_a(2,K0,K1) produce the same script when {K0,K1} is already in sorted
// order at index 0, so the derived first receive address matches.
const GOLDEN_ADDR_NON_NUMS_SORTEDMULTI_A: &str =
    "first recv: bc1pzzpugq56ylc85m4q90gyyy7dsmdfdlzxdmz3dsvezq4946598s3shxp2j9";

/// (1) General taproot leaf `tr(NUMS, <non-multisig miniscript>)`: bundle emits
/// a faithful card (`.descriptor` round-trips EXACTLY — the literal `NUMS`
/// token is preserved on the wire, no substitution), and restore reconstructs
/// it faithfully (golden descriptor + golden bc1p first address).
#[test]
fn general_tr_leaf_restores_faithfully() {
    let desc = format!("tr(NUMS,and_v(v:pk({K0}),after(12000000)))");
    let (md1, emitted) = bundle_md1(&desc);
    assert!(!md1.is_empty(), "card must be emitted (faithful backup)");
    assert_eq!(
        emitted, desc,
        "the emitted descriptor must round-trip EXACTLY (literal NUMS preserved)"
    );
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(restore_args(&md1))
        .assert()
        .success()
        .stdout(
            predicate::str::contains(GOLDEN_DESC_SINGLE_LEAF)
                .and(predicate::str::contains(GOLDEN_ADDR_SINGLE_LEAF)),
        );
}

/// (2) Depth-1 two-leaf taptree `tr(NUMS,{pk(K0),pk(K1)})`: bundle emits
/// faithfully (the wire round-trips), and restore reconstructs faithfully.
#[test]
fn two_leaf_taptree_restores_faithfully() {
    let desc = format!("tr(NUMS,{{pk({K0}),pk({K1})}})");
    let (md1, emitted) = bundle_md1(&desc);
    assert!(!md1.is_empty(), "multi-leaf card must be emitted");
    assert_eq!(
        emitted, desc,
        "multi-leaf descriptor must round-trip EXACTLY"
    );
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(restore_args(&md1))
        .assert()
        .success()
        .stdout(
            predicate::str::contains(GOLDEN_DESC_TWO_LEAF)
                .and(predicate::str::contains(GOLDEN_ADDR_TWO_LEAF)),
        );
}

/// (3) `multi_a` under a 2-leaf TapTree `tr(NUMS,{multi_a(2,K0,K1),pk(K2)})`
/// routes the GENERAL arm (NOT the single-leaf Template path — the root tag is
/// `TapTree`) and reconstructs faithfully; pins the k/threshold interaction
/// (`extract_multisig_threshold` walks `Body::Tr` → `Some(2)` here, benign).
#[test]
fn multi_a_in_2leaf_tr_restores_faithfully() {
    let desc = format!("tr(NUMS,{{multi_a(2,{K0},{K1}),pk({K2})}})");
    let (md1, emitted) = bundle_md1(&desc);
    assert_eq!(emitted, desc, "multi_a-bearing taptree must round-trip");
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(restore_args(&md1))
        .assert()
        .success()
        .stdout(
            predicate::str::contains(GOLDEN_DESC_MULTI_A_2LEAF)
                .and(predicate::str::contains(GOLDEN_ADDR_MULTI_A_2LEAF)),
        );
}

// ─── Non-NUMS ("real key at the trunk") faithful reconstruction (v0.55.3) ────

/// (N1) Non-NUMS GENERAL single-leaf tr(D, and_v(v:pk(B),older(N))): the trunk
/// is a real cosigner key (live key-path spend). bundle emits a faithful
/// is_nums:false card; restore reconstructs the descriptor (real trunk key) +
/// a receive address. Golden captured-once from the binary (v0.49.1 precedent).
#[test]
fn non_nums_general_tr_leaf_restores_faithfully() {
    // K2 distinct from the leaf key K0 → not @-in-both.
    let desc = format!("tr({K2},and_v(v:pk({K0}),older(144)))");
    let (md1, emitted) = bundle_md1(&desc);
    assert!(!md1.is_empty(), "non-NUMS general-tr card must be emitted");
    assert_eq!(
        emitted, desc,
        "non-NUMS general-tr must round-trip on the wire"
    );
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(restore_args(&md1))
        .assert()
        .success()
        .stdout(
            predicate::str::contains(GOLDEN_DESC_NON_NUMS_GENERAL)
                .and(predicate::str::contains(GOLDEN_ADDR_NON_NUMS_GENERAL)),
        );
}

/// (N2) Non-NUMS DISTINCT-trunk multisig tr(D, multi_a(2,B,C)): trunk D NOT a
/// leaf key. Template path + Cosigner(idx). Golden captured-once.
#[test]
fn non_nums_distinct_trunk_multi_a_restores_faithfully() {
    let desc = format!("tr({K2},multi_a(2,{K0},{K1}))");
    let (md1, emitted) = bundle_md1(&desc);
    assert!(!md1.is_empty(), "non-NUMS multisig card must be emitted");
    assert_eq!(
        emitted, desc,
        "non-NUMS multisig must round-trip on the wire"
    );
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(restore_args(&md1))
        .assert()
        .success()
        .stdout(
            predicate::str::contains(GOLDEN_DESC_NON_NUMS_MULTI_A)
                .and(predicate::str::contains(GOLDEN_ADDR_NON_NUMS_MULTI_A)),
        );
}

/// (N3) Non-NUMS DISTINCT-trunk sortedmulti_a tr(D, sortedmulti_a(2,B,C)):
/// Template path (TrSortedMultiA) routes AROUND md-codec's SortedMultiA gap.
#[test]
fn non_nums_distinct_trunk_sortedmulti_a_restores_faithfully() {
    let desc = format!("tr({K2},sortedmulti_a(2,{K0},{K1}))");
    let (md1, emitted) = bundle_md1(&desc);
    assert!(
        !md1.is_empty(),
        "non-NUMS sortedmulti_a card must be emitted"
    );
    assert_eq!(
        emitted, desc,
        "non-NUMS sortedmulti_a must round-trip on the wire"
    );
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(restore_args(&md1))
        .assert()
        .success()
        .stdout(
            predicate::str::contains(GOLDEN_DESC_NON_NUMS_SORTEDMULTI_A)
                .and(predicate::str::contains(GOLDEN_ADDR_NON_NUMS_SORTEDMULTI_A)),
        );
}

// ─── Refusal contracts (ModeViolation, exit 2, slug-citing) ─────────────────

/// (5) Left-heavy 3-leaf (depth-2) taptree: bundle emits faithfully, and
/// restore reconstructs it (a refusal until 2026-08-20; see below).
#[test]
fn left_heavy_3leaf_tr_restores_depth2() {
    let desc = format!("tr(NUMS,{{{{pk({K0}),pk({K1})}},pk({K2})}})");
    let (md1, emitted) = bundle_md1(&desc);
    assert_eq!(
        emitted, desc,
        "depth-2 card must still be a faithful backup"
    );
    // FLIPPED 2026-08-20 from a refusal to a reconstruction. The refusal was
    // never about md1 -- the card was always faithful, as the assert above says
    // -- it was about the PINNED miniscript printing `{{a,b},c}` as `{{a,b,c}}`,
    // which its own parser rejected. PR #953 fixes that and is in the pin now.
    //
    // Asserted STRUCTURALLY rather than against a golden string: the point is
    // that the nesting SURVIVES, and `},pk(` can only appear if the inner branch
    // closes before the last leaf. A flattened `{{a,b,c}}` has no such sequence.
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(restore_args(&md1))
        .assert()
        .success()
        .stdout(
            predicate::str::contains("descriptor: tr(")
                .and(predicate::str::contains("},pk("))
                .and(predicate::str::contains("first recv: bc1p")),
        );
}

/// (6) Right-spine 3-leaf (depth-2) taptree ALSO reconstructs — the old gate
/// was STRUCTURAL (chirality-independent), even though a right-spine Display
/// happened to work even on 95fdd1c. Never Display-luck, in either direction.
#[test]
fn right_spine_3leaf_tr_also_restores_depth2() {
    let desc = format!("tr(NUMS,{{pk({K0}),{{pk({K1}),pk({K2})}}}})");
    let (md1, emitted) = bundle_md1(&desc);
    assert_eq!(
        emitted, desc,
        "right-spine card must still be a faithful backup"
    );
    // The mirror image of the cell above, and it is kept for the reason it was
    // written: the gate was STRUCTURAL, not Display-luck. A right-spine tree
    // happened to print correctly even on the old pin, so if only the
    // left-heavy cell existed, a fix that handled one chirality would look
    // complete. `pk(` followed by `,{` is the right-spine nesting.
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(restore_args(&md1))
        .assert()
        .success()
        .stdout(
            predicate::str::contains("descriptor: tr(")
                .and(predicate::str::contains("first recv: bc1p")),
        );
}

/// F-686: `restore --help` kept saying "depth-≥2 taproot are refused" after
/// the two cells above were flipped to reconstruction. The `--md1` entry must
/// say a deeper tap tree restores, and must not list it among the refusals.
#[test]
fn restore_help_says_depth2_taproot_restores() {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["restore", "--help"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let help = String::from_utf8(out.stdout).unwrap();
    let entry: String = help
        .split("--md1 <MD1>")
        .nth(1)
        .expect("no --md1 entry in `mnemonic restore --help`")
        .split("\n      --")
        .next()
        .unwrap()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        !entry.contains("depth-≥2 taproot are refused"),
        "the lifted refusal is back in the help: {entry}"
    );
    assert!(
        entry.contains("tap tree of any depth"),
        "the help must say deeper tap trees restore: {entry}"
    );
}

/// (7) `sortedmulti_a` under a 2-leaf TapTree: refused citing the md-codec
/// rendering-gap slug (single-leaf `sortedmulti_a` still routes the Template
/// path and reconstructs — pinned elsewhere).
#[test]
fn tr_sortedmulti_a_in_2leaf_refuses() {
    let desc = format!("tr(NUMS,{{sortedmulti_a(2,{K0},{K1}),pk({K2})}})");
    let (md1, emitted) = bundle_md1(&desc);
    assert_eq!(
        emitted, desc,
        "sortedmulti_a-bearing card must still be a faithful backup"
    );
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(restore_args(&md1))
        .assert()
        .code(2)
        .stderr(predicate::str::contains(
            "md-codec-sortedmulti-a-to-miniscript-rendering-gap",
        ));
}

/// The stderr of `bundle --descriptor <desc> <more>` (exit 0).
fn bundle_stderr(desc: &str, more: &[&str]) -> String {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["bundle", "--descriptor", desc, "--network", "mainnet"])
        .args(more)
        .assert()
        .success()
        .get_output()
        .stderr
        .clone();
    String::from_utf8(out).unwrap()
}

/// `md-codec-sortedmulti-a-to-miniscript-rendering-gap`: `bundle` says, when it
/// writes the card, that `restore --md1` cannot rebuild the wallet of (7). At
/// any depth of the tree, and only for that shape.
#[test]
fn bundle_says_restore_cannot_rebuild_sortedmulti_a_in_a_tree() {
    const ADVISORY: &str = "advisory: restore --md1 cannot reconstruct this descriptor";
    for tree in [
        format!("{{sortedmulti_a(2,{K0},{K1}),pk({K2})}}"),
        format!("{{pk({K2}),{{sortedmulti_a(1,{K0}),pk({K1})}}}}"),
    ] {
        let desc = format!("tr(NUMS,{tree})");
        let err = bundle_stderr(&desc, &[]);
        let line = err
            .lines()
            .find(|l| l.starts_with(ADVISORY))
            .unwrap_or_else(|| panic!("no advisory for {desc}: {err}"));
        assert!(line.contains("sortedmulti_a"), "{line}");
        assert!(line.contains("keep the full descriptor"), "{line}");
        Command::cargo_bin("mnemonic")
            .unwrap()
            .args(restore_args(&bundle_md1(&desc).0))
            .assert()
            .code(2);
    }
    // These restore, so nothing is said.
    for restorable in [
        format!("tr(NUMS,sortedmulti_a(2,{K0},{K1}))"),
        format!("tr({K2},sortedmulti_a(2,{K0},{K1}))"),
        format!("tr(NUMS,{{multi_a(2,{K0},{K1}),pk({K2})}})"),
    ] {
        let err = bundle_stderr(&restorable, &[]);
        assert!(!err.contains(ADVISORY), "{restorable}: {err}");
    }
    // The TEMPLATE card of the refused shape completes (its keys come from the
    // mk1 cards), so the line would be untrue there; it has a line of its own
    // (`template_card_with_sortedmulti_a_in_a_tree_completes`).
    let desc = format!("tr(NUMS,{{sortedmulti_a(2,{K0},{K1}),pk({K2})}})");
    let err = bundle_stderr(&desc, &["--md1-form", "template"]);
    assert!(!err.contains(ADVISORY), "template: {err}");
}

/// `bundle --md1-form template` of `desc`, whose slot `own` is the key of the
/// all-`abandon` seed: the `restore` arguments of the completion without the
/// mode, the key cards of the other slots, and the stderr of `bundle`.
fn template_completion(desc: &str, own: usize) -> (Vec<String>, Vec<(usize, String)>, String) {
    let json = |form: &str| -> (Value, String) {
        let a = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["bundle", "--descriptor", desc, "--network", "mainnet"])
            .args(["--json", "--md1-form", form])
            .assert()
            .success();
        let o = a.get_output();
        (
            serde_json::from_slice(&o.stdout).unwrap(),
            String::from_utf8(o.stderr.clone()).unwrap(),
        )
    };
    let strings = |v: &Value| -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap().to_string())
            .collect()
    };
    let (template, stderr) = json("template");
    let mut args = restore_args(&strings(&template["md1"]));
    args.extend(
        [
            "--from",
            "phrase=-",
            "--origin",
            "m/87'/0'/0'",
            "--count",
            "3",
        ]
        .map(String::from),
    );
    let (keyed, _) = json("policy");
    let mut cards = Vec::new();
    for (n, card) in keyed["mk1"].as_array().unwrap().iter().enumerate() {
        if n != own {
            cards.extend(strings(card).into_iter().map(|c| (n, c)));
        }
    }
    (args, cards, stderr)
}

/// `restore` with `args`, the seed on stdin: (stdout, stderr, exit code).
fn complete(args: &[String]) -> (String, String, i32) {
    let a = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .write_stdin(
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
        )
        .assert();
    let o = a.get_output();
    (
        String::from_utf8(o.stdout.clone()).unwrap(),
        String::from_utf8(o.stderr.clone()).unwrap(),
        o.status.code().unwrap(),
    )
}

/// The addresses `restore` printed.
fn shown(out: &str) -> Vec<&str> {
    out.lines()
        .filter_map(|l| l.trim().strip_prefix("first recv: "))
        .collect()
}

/// `--cosigner` arguments, at their slots or for the search to place.
fn cosigner_args(cards: &[(usize, String)], at_slot: bool) -> Vec<String> {
    cards
        .iter()
        .flat_map(|(n, c)| {
            let v = if at_slot {
                format!("@{n}={c}")
            } else {
                c.clone()
            };
            ["--cosigner".to_string(), v]
        })
        .collect()
}

/// The wallet id `bundle --md1-form template` prints for the holder to record.
fn wallet_id(bundle_stderr: &str) -> String {
    bundle_stderr
        .lines()
        .find_map(|l| l.trim().strip_prefix("wallet-id (hex):"))
        .unwrap_or_else(|| panic!("no wallet-id: {bundle_stderr}"))
        .trim()
        .to_string()
}

const TEMPLATE_ADVISORY: &str = "advisory: this template has a sortedmulti_a leaf beside other \
     leaves: restore --search-address cannot complete it. Record the wallet-id and restore with \
     --expect-wallet-id.";

/// The TEMPLATE card of the shape of (7) completes with `--expect-wallet-id`
/// and with each cosigner at its slot, to the wallet Bitcoin Core 31.1 derives
/// from the descriptor (`deriveaddresses`, three indexes: at index 0 alone it
/// equals the `multi_a` wallet). `--search-address` cannot, and `bundle` says
/// so when it writes the card.
#[test]
fn template_card_with_sortedmulti_a_in_a_tree_completes() {
    const CORE: [&str; 3] = [
        "bc1pw49n2w6ydsnmdcufryu6r3agpw3k4hmkhkzfr9z3wqs3xuvx74as88s86m",
        "bc1ph7yqdepdyhvdw2vhukql568mez274g4uphuvux0u8wc6c6ruvttq5630ha",
        "bc1plsmffwvfxukvsgqpk7qq8pw2j72pfjwkskdsk95xhdrykjnp42zqmedz96",
    ];
    let desc = format!("tr(NUMS,{{sortedmulti_a(2,{K0},{K1}),pk({K2})}})");
    let (base, cards, bundled) = template_completion(&desc, 0);
    assert!(
        bundled.lines().any(|l| l == TEMPLATE_ADVISORY),
        "bundle names the road that works: {bundled}"
    );

    let mut by_id = base.clone();
    by_id.extend(cosigner_args(&cards, false));
    by_id.extend(["--expect-wallet-id".to_string(), wallet_id(&bundled)]);
    let mut by_slot = base.clone();
    by_slot.extend(cosigner_args(&cards, true));
    for (road, args) in [("--expect-wallet-id", by_id), ("@N=", by_slot)] {
        let (out, err, code) = complete(&args);
        assert_eq!(code, 0, "{road}: {err}");
        assert!(out.contains(",{sortedmulti_a(2,["), "{road}: {out}");
        assert_eq!(shown(&out), CORE, "{road}");
    }

    let mut by_address = base;
    by_address.extend(cosigner_args(&cards, false));
    by_address.extend(["--search-address", CORE[0]].map(String::from));
    let (out, err, code) = complete(&by_address);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("AMBIGUOUS"), "{err}");
    assert!(!out.contains("descriptor:"), "{out}");
}

/// The line is for a leaf whose keys can change places. A `sortedmulti_a` leaf
/// of ONE key has a single order, and its template completes by address.
#[test]
fn template_card_with_a_one_key_sorted_leaf_completes_by_address() {
    let desc = format!("tr(NUMS,{{pk({K2}),{{sortedmulti_a(1,{K0}),pk({K1})}}}})");
    let (base, cards, bundled) = template_completion(&desc, 1);
    assert!(!bundled.contains("advisory: this template"), "{bundled}");
    let mut by_slot = base.clone();
    by_slot.extend(cosigner_args(&cards, true));
    let (out, err, code) = complete(&by_slot);
    assert_eq!(code, 0, "{err}");
    let addresses = shown(&out);
    let mut by_address = base;
    by_address.extend(cosigner_args(&cards, false));
    by_address.extend(["--search-address".to_string(), addresses[0].to_string()]);
    let (found, err, code) = complete(&by_address);
    assert_eq!(code, 0, "{err}");
    assert_eq!(shown(&found), addresses);
}

// ─── --search-address with a cosigner key at the trunk ──────────────────────
//
// `tk-search-address-sorted-trunk-no-match`: `tr(<cosigner>,sortedmulti_a(…))`
// is order-independent in its leaf only. Every wallet below is Bitcoin Core
// 31.1's (`deriveaddresses`, receive then change, indexes 0 to 2).

/// The own seed's key at account 1.
const OWN1: &str = "[73c5da0a/87'/0'/1']xpub6DBjiYnc4ewKwoHeHhV9KkQ98119CHFgX7nZjf5K2WS8Xi97s7kcremjvb4mQk8KqHwXodzFAxaZxUFx2unqEb77oww1FAH7XqtJLwFvENy/<0;1>/*";
const TRUNK_K0: [[&str; 3]; 2] = [
    [
        "bc1punal7ukdgugndywkx5untd5mugvcfewz2jlcvhhgaw67cfuz9nvstzv7kt",
        "bc1pry3exm2sgjavueg524c6m92svyntr8ht6qfl3tm75rxv92kh2rpqgdhw3y",
        "bc1p9hkltdennnpv79neneru2zptjsjjr0u58x2xg4xy0f0zxmpzsapqeex23y",
    ],
    [
        "bc1ph3tzr4gsw5snsa6kq9eervhyq9aehtaa0rszhva87xe6d7y3fk8smjg2r5",
        "bc1p0xvf49crrtqjq70rr5l9wgjfnyg7nmj8h0njtcqds9evvf4m6hmsl0pw2j",
        "bc1p23tycvn0pe4c8tm6wkvsppc2pj7cx4vdv3um3c4ep58r0d4lmj9s722smz",
    ],
];
const TRUNK_K1: [[&str; 3]; 2] = [
    [
        "bc1pyy3uw2pfse8dncxv9jmsauhy4llq2f60pdg2p606ayr5846a2ezsrwxvhj",
        "bc1pl26ulqp9hp7tg3883zfe27t5hqtvqyv7xkpe8h2h4myh0ra9580q0wflmv",
        "bc1pzlkr3cxl5cyc8afskqt4engn8cdufafnhaukv29jd5nq32fu8mpsy2pmsm",
    ],
    [
        "bc1pptst3dmet3sj5z894slf59c0n9pexk8e53u65l7nn8j5z0krsees2dyrfc",
        "bc1pxqpk6xmcw59clxfw8wjfrm09vxc6waa6e6a8tedm0txj9syvlkuqysd8kc",
        "bc1pldef9w88ktkf6znqttandndzfysu2rkttewpuz0d5n480kk6dqdswyh4j0",
    ],
];
const TRUNK_K2: [[&str; 3]; 2] = [
    [
        "bc1pzzpugq56ylc85m4q90gyyy7dsmdfdlzxdmz3dsvezq4946598s3shxp2j9",
        "bc1prvnaw5840d7whxl5mugu074ce3vqt6xj6x4ldwk5f9m6nf270cpsz26stu",
        "bc1p077xptsy4u70vql0pkp886rhdjydk4h00udq084jk3y345k7m9nq095sj5",
    ],
    [
        "bc1pgk5u3jmwkupccpax3ett7gnfqpunz7fnf56rr8eqmskfj7h0x8eqn8nzqe",
        "bc1pvyltnc0tw6e892k6p5vv292u2laa0q6jxh4u7uf3jg96atr64a8sghj570",
        "bc1p7svynvtpwjcugekvmdt754gv77yz80xw5kzeg0e54zjufva4lreqeggt70",
    ],
];

/// The fingerprint of a key of the trio, `[<fp>`.
fn fp(key: &str) -> &str {
    key.split('/').next().unwrap()
}

/// `restore --search-address <address>` of the template of `desc`, the key
/// cards given in the order `order` (indexes into the other slots' cards).
fn search(
    desc: &str,
    own: usize,
    reverse: bool,
    address: &str,
    more: &[&str],
) -> (String, String, i32) {
    let (mut args, cards, _) = template_completion(desc, own);
    let mut slots: Vec<usize> = cards.iter().map(|(n, _)| *n).collect();
    slots.dedup();
    if reverse {
        slots.reverse();
    }
    for slot in slots {
        let card: Vec<(usize, String)> =
            cards.iter().filter(|(n, _)| *n == slot).cloned().collect();
        args.extend(cosigner_args(&card, false));
    }
    args.extend(["--search-address", address].map(String::from));
    args.extend(more.iter().map(|s| s.to_string()));
    complete(&args)
}

/// (a) Whichever key is the trunk, and in whatever order the key cards are
/// given, any address of the wallet completes it, to that wallet.
#[test]
fn search_address_completes_a_sorted_leaf_under_each_trunk() {
    for (trunk, a, b, own, core) in [
        (K0, K1, K2, 0, TRUNK_K0),
        (K1, K0, K2, 1, TRUNK_K1),
        (K1, K2, K0, 2, TRUNK_K1),
        (K2, K0, K1, 1, TRUNK_K2),
        (K2, K1, K0, 2, TRUNK_K2),
    ] {
        let desc = format!("tr({trunk},sortedmulti_a(2,{a},{b}))");
        for (address, reverse) in [(core[0][0], false), (core[0][2], true), (core[1][1], false)] {
            let (out, err, code) =
                search(&desc, own, reverse, address, &["--search-chain", "both"]);
            assert_eq!(code, 0, "{desc} by {address}: {err}");
            assert_eq!(shown(&out), core[0], "{desc} by {address}");
            assert!(
                out.contains(&format!("descriptor: tr({}/", fp(trunk))),
                "{desc} by {address}: {out}"
            );
        }
    }
}

/// (a) The searches over more keys than slots try each trunk too: own accounts
/// 0 and 1 with the own key at the trunk or in the leaf, and a key card of
/// another wallet.
#[test]
fn search_address_subset_searches_try_each_trunk() {
    const OWN1_TRUNK: [&str; 3] = [
        "bc1pk20ezsdzv72wzmn5tqtfpqfy9v29zvgvxk9v8vaq6z8cng54kkgq9zq037",
        "bc1px2cwyk2ljt8pqf6xlyu7jjmqunh49w0ph5y63twhsrv8pskdk0sqwcj38h",
        "bc1psh4yd48y0qsgaf8ks3lumy73yrtz7mfh67pavcrhtv6t77drvzvql9pqse",
    ];
    const OWN1_LEAF: [&str; 3] = [
        "bc1pzny4stle4w0mkmxqavu90k3a0j0z3hanclh37dee7m02xmx4kzks6azq4y",
        "bc1ppvfcarsxude0kt5wjstx960t7n0k9n93xkp8dql5dpzphvzsxjqs24jglp",
        "bc1pn8a29j76g8qqhqcrpj7xdg4jz2lwfl29rwgwh4ytm0kce7nej3as7y0edk",
    ];
    let without_origin = |args: Vec<String>| -> Vec<String> {
        let at = args.iter().position(|a| a == "--origin").unwrap();
        let mut args = args;
        args.drain(at..at + 2);
        args
    };
    for (desc, own, core) in [
        (
            format!("tr({OWN1},sortedmulti_a(2,{K1},{K2}))"),
            0,
            OWN1_TRUNK,
        ),
        (
            format!("tr({K2},sortedmulti_a(2,{OWN1},{K1}))"),
            1,
            OWN1_LEAF,
        ),
    ] {
        let (args, cards, _) = template_completion(&desc, own);
        let mut args = without_origin(args);
        args.extend(cosigner_args(&cards, false));
        args.extend(["--own-account-max", "2", "--search-address", core[0]].map(String::from));
        let (out, err, code) = complete(&args);
        assert_eq!(code, 0, "{desc}: {err}");
        assert_eq!(shown(&out), core, "{desc}");
    }

    // One card too many: the key of the `zoo … wrong` seed is not in the wallet.
    const OTHER: &str = "[3f635a63/87'/0'/0']xpub6DVvJu3xFotP7byMCoCa9B5EmDcCo9Yznz7kuEogMemnYTMumxxCnXhk1pfJZHPuoX79HbjaeAgnUVvf4kdrsRCyCeWEaA1ScWhHa75ENr8/<0;1>/*";
    let (_, other, _) = template_completion(&format!("tr({OTHER},sortedmulti_a(2,{K0},{K1}))"), 1);
    let other: Vec<_> = other.into_iter().filter(|(n, _)| *n == 0).collect();
    let (mut args, cards, _) =
        template_completion(&format!("tr({K2},sortedmulti_a(2,{K0},{K1}))"), 1);
    args.extend(cosigner_args(&other, false));
    args.extend(cosigner_args(&cards, false));
    args.extend(
        [
            "--search-cosigner-subset",
            "--search-address",
            TRUNK_K2[0][0],
        ]
        .map(String::from),
    );
    let (out, err, code) = complete(&args);
    assert_eq!(code, 0, "{err}");
    assert_eq!(shown(&out), TRUNK_K2[0]);
}

/// (a) A template that declares master fingerprints (`md` writes them, `bundle`
/// does not) seats the trunk by them; with `--allow-mismatch` they are set
/// aside, and the search still tries every key there.
#[test]
fn search_address_with_a_trunk_key_reads_declared_fingerprints() {
    let desc = format!("tr({K2},sortedmulti_a(2,{K0},{K1}))");
    let (args, cards, _) = template_completion(&desc, 1);
    let md1: Vec<String> = args
        .iter()
        .zip(args.iter().skip(1))
        .filter(|(flag, _)| *flag == "--md1")
        .map(|(_, c)| c.clone())
        .collect();
    let rest = args[args.iter().rposition(|a| a == "--md1").unwrap() + 2..].to_vec();
    const RIGHT: [[u8; 4]; 3] = [
        [0x28, 0x64, 0x50, 0x06],
        [0x73, 0xc5, 0xda, 0x0a],
        [0xb8, 0x68, 0x8d, 0xf1],
    ];
    let mut wrong = RIGHT;
    wrong[0] = [1, 2, 3, 4];
    for (fingerprints, more) in [(RIGHT, None), (wrong, Some("--allow-mismatch"))] {
        let refs: Vec<&str> = md1.iter().map(String::as_str).collect();
        let mut d = md_codec::chunk::reassemble(&refs).unwrap();
        d.tlv.fingerprints = Some((0u8..).zip(fingerprints).collect());
        let mut a = restore_args(&md_codec::chunk::split(&d).unwrap());
        a.extend(rest.clone());
        a.extend(cosigner_args(&cards, false));
        a.extend(["--search-address", TRUNK_K2[0][1]].map(String::from));
        a.extend(more.map(String::from));
        let (out, err, code) = complete(&a);
        assert_eq!(code, 0, "{more:?}: {err}");
        assert_eq!(shown(&out), TRUNK_K2[0], "{more:?}");
    }
}

/// (b) An address of another wallet of the same keys is NO MATCH, with nothing
/// shown: another trunk order beyond the range, and the unsorted leaf.
#[test]
fn search_address_with_a_trunk_key_never_completes_another_wallet() {
    let desc = format!("tr({K2},sortedmulti_a(2,{K0},{K1}))");
    for (what, address) in [
        (
            "tr(K2,multi_a(2,K0,K1)) at 1",
            "bc1pplq6gpam99c3xzrmzv6cjra7r7plc7ehn7datelu6de53tfqqrkschsamw",
        ),
        (
            "tr(NUMS,sortedmulti_a(2,K0,K1,K2)) at 0",
            "bc1p550zvnachy40z6hh8llka93mkm0c3635samp264ck6rfd0dcdc8s00n8c8",
        ),
        ("its own change address, receive searched", TRUNK_K2[1][0]),
    ] {
        let (out, err, code) = search(&desc, 1, false, address, &[]);
        assert_eq!(code, 1, "{what}: {err}");
        assert!(err.contains("NO MATCH"), "{what}: {err}");
        assert!(!out.contains("descriptor:"), "{what}: {out}");
    }
}

/// (c) The shapes without a sorted leaf under a trunk key are searched as
/// before: `multi_a` under a trunk key, a NUMS trunk, and `wsh(sortedmulti)`.
#[test]
fn search_address_controls_complete_as_before() {
    for (desc, own, core) in [
        (
            format!("tr({K2},multi_a(2,{K1},{K0}))"),
            2,
            [
                "bc1ph43ym820zhwxgpkrq4302k64d6clv85qy9jly9cm9u69rhzj4ezqv6c8ef",
                "bc1prvnaw5840d7whxl5mugu074ce3vqt6xj6x4ldwk5f9m6nf270cpsz26stu",
                "bc1pmhs22dg2ethtw96pu294kzv3q3sqwr4v9h22sh32xd0krlqtv35q7z09xf",
            ],
        ),
        (
            format!("tr(NUMS,sortedmulti_a(2,{K1},{K0},{K2}))"),
            1,
            [
                "bc1p550zvnachy40z6hh8llka93mkm0c3635samp264ck6rfd0dcdc8s00n8c8",
                "bc1p2a8vl07tz7geggcyxprmnyqvayktpzekvy95m2rpmve2x6xgdk2sy5k3er",
                "bc1pgs7vqesj9amxpcy6dhjgv55yqkrzw45tyh72jdy5atajn79j0umsn4mqs4",
            ],
        ),
        (
            format!("wsh(sortedmulti(2,{K2},{K0},{K1}))"),
            1,
            [
                "bc1qkssenl2m6t3aynza394sr9m86vt6md2v76kj52jun2xlwrdeaa4q84qtpl",
                "bc1qqhrkv7gzcprqd4zrd87h2cnfhrtzc0yntzz775p7n39lpf7j9rwsy06qmj",
                "bc1q2hq6tna53acjetl4v7jkywrd4zryv6epqk4sg25ez3tdvj6l90rqzrgtms",
            ],
        ),
    ] {
        let (out, err, code) = search(&desc, own, true, core[0], &[]);
        assert_eq!(code, 0, "{desc}: {err}");
        assert_eq!(shown(&out), core, "{desc}");
        let (_, err, code) = search(
            &desc,
            own,
            false,
            TRUNK_K2[0][1],
            &["--search-addr-max", "1"],
        );
        assert_eq!(code, 1, "{desc}: {err}");
        assert!(err.contains("NO MATCH"), "{desc}: {err}");
    }
}

/// `bundle` does not say of a trunk key that any slot will do for it.
#[test]
fn a_trunk_key_is_not_called_order_independent() {
    const NOTE: &str = "ORDER-INDEPENDENT";
    for (desc, said) in [
        (format!("tr({K2},sortedmulti_a(2,{K0},{K1}))"), false),
        (format!("tr(NUMS,sortedmulti_a(2,{K0},{K1}))"), true),
    ] {
        let err = bundle_stderr(&desc, &["--md1-form", "template"]);
        assert_eq!(err.contains(NOTE), said, "{desc}: {err}");
    }
}

// ─── @-in-both structural guard (funds-safety crux, v0.55.3) ────────────────

/// Build a `tr(@trunk, multi_a(k, <indices>))` wallet-policy `Descriptor`
/// DIRECTLY via md-codec's public tree types — the `@-in-both` family where the
/// non-NUMS trunk key index is ALSO one of the leaf indices.
///
/// This shape CANNOT go through `bundle --descriptor`: intake rejects it at the
/// BIP-388 distinct-key gate ("slot @i and slot @j resolve to identical (xpub,
/// path)"). So the md1 is constructed by hand. Mirrors the direct-construction
/// precedent in `template.rs` (`tr_sortedmulti_a_2_of_2_round_trips_via_md_codec`):
/// the canonical 65-byte synthetic xpub filler (chain_code `[0x42;32]` ‖ SEC1
/// compressed secp256k1 generator G — passes md-codec's `validate_xpub_bytes`),
/// a shared `48'/0'/0'/2'` origin, and `UseSitePath::standard_multipath()`.
///
/// `tlv.pubkeys` is populated with one entry PER slot (`n` total, all the same
/// filler content — the chain_code prefix is unvalidated so distinct slots are
/// allowed) so `is_wallet_policy()` returns true. The card MUST clear the step-2
/// wallet-policy gate (`restore.rs:1163`) and reach `classify_taproot_restore`,
/// else it would trip the WRONG "template-only" refusal and the test would pass
/// for the wrong reason (R0-r3 m1).
///
/// The payload encodes cleanly: `validate_placeholder_usage` registers the trunk
/// index from the `Tr` body first, then the leaf indices (skipping the already-
/// seen trunk), so the `first_occurrences` are canonical and validation passes
/// for `indices = [0..n]` with `trunk = 0` (R0-confirmed).
fn build_at_in_both_descriptor(
    n: u8,
    k: u8,
    leaf_indices: Vec<u8>,
    tag: md_codec::Tag,
) -> md_codec::Descriptor {
    build_tr_leaf_descriptor(
        md_codec::tree::InternalKey::Slot(0),
        n,
        k,
        leaf_indices,
        tag,
    )
}

/// `tr(<internal_key>, <tag>(k, <leaf_indices>))`, built directly. The
/// `@-in-both` builder above passes `InternalKey::Slot(0)`; the F-642 Liana
/// refusal test passes `InternalKey::LianaUnspendable` (md-codec 0.46.0 wire
/// kind 1, which `chunk::split` encodes at wire version 1).
fn build_tr_leaf_descriptor(
    internal_key: md_codec::tree::InternalKey,
    n: u8,
    k: u8,
    leaf_indices: Vec<u8>,
    tag: md_codec::Tag,
) -> md_codec::Descriptor {
    use md_codec::origin_path::{OriginPath, PathComponent, PathDecl, PathDeclPaths};
    use md_codec::tree::{Body, Node};
    use md_codec::use_site_path::UseSitePath;
    use md_codec::{Descriptor, Tag, TlvSection};

    // Canonical 65-byte synthetic xpub filler: chain_code = [0x42;32], pubkey =
    // SEC1 compressed secp256k1 generator G (the precedent in `template.rs`).
    let mut xpub_bytes = [0u8; 65];
    xpub_bytes[0..32].copy_from_slice(&[0x42; 32]);
    xpub_bytes[32] = 0x02;
    xpub_bytes[33..].copy_from_slice(&[
        0x79, 0xBE, 0x66, 0x7E, 0xF9, 0xDC, 0xBB, 0xAC, 0x55, 0xA0, 0x62, 0x95, 0xCE, 0x87, 0x0B,
        0x07, 0x02, 0x9B, 0xFC, 0xDB, 0x2D, 0xCE, 0x28, 0xD9, 0x59, 0xF2, 0x81, 0x5B, 0x16, 0xF8,
        0x17, 0x98,
    ]);

    // For the @-in-both shape the trunk @0 (a real key, `InternalKey::Slot(0)`)
    // is ALSO a leaf index.
    let tree = Node {
        tag: Tag::Tr,
        body: Body::Tr {
            internal_key,
            tree: Some(Box::new(Node {
                tag,
                body: Body::MultiKeys {
                    k,
                    indices: leaf_indices,
                },
            })),
        },
    };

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

    // One filler fingerprint + pubkey per slot (synthetic, distinct fingerprints).
    let fingerprints: Vec<(u8, [u8; 4])> = (0..n).map(|i| (i, [i, 0xBB, 0xCC, 0xDD])).collect();
    // ONE VALID POINT PER SLOT, not one filler repeated.
    //
    // This used to hand every slot the same 65 bytes. That was incidental --
    // the `@`-in-both shape under test lives in the TREE (index 0 appears as
    // the trunk AND as a leaf index), never in the keys -- but md-codec 0.43
    // added `DuplicateKeySlots`, which refuses to ENCODE a policy whose slots
    // repeat a key, so `chunk::split` below stopped being able to mint this
    // adversarial card at all and the structural guard lost its RED input.
    //
    // The guard is still load-bearing and must NOT be deleted as redundant:
    // `validate_no_duplicate_key_slots` is called only from `encode.rs`, so a
    // hostile card carrying duplicate slots still DECODES, and the restore-side
    // structural refusal is the only thing between it and a silent-wrong
    // reconstruction.
    //
    // Distinct keys keep the fixture mintable and change nothing it tests: the
    // trunk index is still a leaf index, which is the whole point.
    let secp = bitcoin::secp256k1::Secp256k1::new();
    let pubkeys: Vec<(u8, md_codec::AccountKey)> = (0..n)
        .map(|i| {
            let mut sk_bytes = [0u8; 32];
            sk_bytes[31] = i + 1; // 1, 2, 3, ... — valid, distinct, deterministic
            let sk = bitcoin::secp256k1::SecretKey::from_slice(&sk_bytes)
                .expect("a small non-zero scalar is a valid secret key");
            let pk = bitcoin::secp256k1::PublicKey::from_secret_key(&secp, &sk);
            let mut b = xpub_bytes;
            b[32..].copy_from_slice(&pk.serialize());
            (i, md_codec::AccountKey::with_unknown_parent(b))
        })
        .collect();

    Descriptor {
        n,
        path_decl: PathDecl {
            n,
            paths: PathDeclPaths::Shared(path),
        },
        use_site_path: UseSitePath::standard_multipath(),
        tree,
        tlv: TlvSection {
            use_site_path_overrides: None,
            fingerprints: Some(fingerprints),
            // Non-empty → is_wallet_policy() == true (clears the step-2 gate).
            pubkeys: Some(pubkeys),
            origin_path_overrides: None,
            unknown: Vec::new(),
        },
    }
}

/// (N4) @-in-both refusal — the FUNDS-SAFETY RED-proof: `tr(@0, multi_a(2, @0,
/// @1, @2))`, where the non-NUMS trunk key index `@0` is ALSO a leaf index. The
/// Template `Cosigner(idx)` shortcut reconstructs the leaf as `{all cosigners
/// EXCEPT idx}` WITHOUT lowering `k`, so without the guard it emits
/// `multi_a(2, @1, @2)` — dropping the trunk key. For an `n ≥ 3` leaf this is a
/// VALID 2-of-2 (k ≤ n): the reconstruction SUCCEEDS (exit 0) and prints a
/// DIFFERENT, silently-wrong multisig at a DIFFERENT address. The Display-
/// fidelity guard CANNOT catch this — the Template path's output is its own
/// re-print (parse→print of the rendered string), so a wrong-but-self-consistent
/// leaf passes. The protection MUST therefore be a STRUCTURAL classify-time
/// precondition. (RED-proven: with the guard removed, this card exits 0 with the
/// trunk-dropped `multi_a(2, @1, @2)`; the plan's 2-of-2 shape is NOT a valid
/// RED — dropping @0 there yields a 2-of-1 that k>n rejects downstream, see the
/// `_2of2` cell below.)
///
/// `bundle --descriptor` rejects this shape at intake (BIP-388 distinct-key
/// gate), so the md1 is built directly via md_codec (`build_at_in_both_descriptor`).
#[test]
fn at_in_both_tr_refuses_structurally() {
    // n=3, 2-of-3: dropping the trunk @0 leaves a VALID 2-of-2 → the dangerous
    // exit-0 silent-wrong reconstruction the structural guard must prevent.
    let d = build_at_in_both_descriptor(3, 2, vec![0, 1, 2], md_codec::Tag::MultiA);
    let chunks = md_codec::chunk::split(&d).expect("split @-in-both md1");
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(restore_args(&chunks))
        .assert()
        .code(2)
        .stderr(
            predicate::str::contains("restore-non-nums-tr-internal-key-also-in-leaf")
                .and(predicate::str::contains("also a leaf key")),
        );
}

/// F-642: a Liana unspendable internal key (md-codec 0.46.0 wire kind 1) is
/// never mapped to the BIP-341 NUMS point. `tr(<Liana>, multi_a(2, @0, @1))` is
/// otherwise exactly a Template-arm shape: had the classifier folded
/// `LianaUnspendable` into `TaprootInternalKey::Nums`, the Template arm would
/// print `tr(NUMS, multi_a(...))` -- a DIFFERENT wallet at DIFFERENT addresses,
/// since Liana's key is derived from the leaves. It restores with that derived
/// key (F-649; Liana's own addresses are checked in `cli_liana_restore`).
#[test]
fn liana_unspendable_internal_key_restores_not_nums() {
    let d = build_tr_leaf_descriptor(
        md_codec::tree::InternalKey::LianaUnspendable,
        2,
        2,
        vec![0, 1],
        md_codec::Tag::MultiA,
    );
    assert_eq!(
        d.wire_version(),
        1,
        "a Liana tree must encode at wire version 1"
    );
    let chunks = md_codec::chunk::split(&d).expect("split Liana md1");
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(restore_args(&chunks))
        .assert()
        .success()
        .stdout(
            predicate::str::contains("descriptor: tr(xpub661MyMwAqRbc")
                .and(predicate::str::contains("/<0;1>/*,multi_a(2,["))
                .and(predicate::str::contains(NUMS_HEX).not()),
        );
}

/// (N4b) @-in-both refusal — the degenerate 2-of-2 shape `tr(@0, multi_a(2, @0,
/// @1))`. Also `@-in-both`, so the guard refuses it identically (slug + "also a
/// leaf key"). NOTE: without the guard this shape does NOT exit 0 — dropping @0
/// from a 2-key leaf yields `multi_a(2, @1)` (2-of-1), which miniscript rejects
/// downstream as k>n (exit 2, a DIFFERENT message). So it is not a funds-safety
/// RED on its own (the genuine RED is the `n ≥ 3` cell above); this cell pins
/// that the STRUCTURAL guard catches the shape at classify time regardless, with
/// the correct slug — never relying on the coincidental downstream k>n catch.
#[test]
fn at_in_both_tr_2of2_refuses_structurally() {
    let d = build_at_in_both_descriptor(2, 2, vec![0, 1], md_codec::Tag::MultiA);
    let chunks = md_codec::chunk::split(&d).expect("split @-in-both 2-of-2 md1");
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(restore_args(&chunks))
        .assert()
        .code(2)
        .stderr(
            predicate::str::contains("restore-non-nums-tr-internal-key-also-in-leaf")
                .and(predicate::str::contains("also a leaf key")),
        );
}

/// (N4c) Same @-in-both shape but with a SortedMultiA leaf — proves the guard
/// covers BOTH Template arms (catches a one-arm regression).
#[test]
fn at_in_both_sortedmulti_a_refuses_structurally() {
    let d = build_at_in_both_descriptor(3, 2, vec![0, 1, 2], md_codec::Tag::SortedMultiA);
    let chunks = md_codec::chunk::split(&d).expect("split @-in-both sortedmulti_a md1");
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(restore_args(&chunks))
        .assert()
        .code(2)
        .stderr(
            predicate::str::contains("restore-non-nums-tr-internal-key-also-in-leaf")
                .and(predicate::str::contains("also a leaf key")),
        );
}

// ─── --format matrix for the general-tr arm (R0 I1) ─────────────────────────

/// (8) `--format green` on a reconstructed general-tr policy: REFUSED exit 1.
/// Without the explicit refusal, `script_type_from_descriptor` classifies a
/// general tr (no `multi_a(` substring) as `P2tr` — taproot SINGLESIG — and
/// green would emit a "singlesig" payload for a script-tree policy.
#[test]
fn general_tr_format_green_refused() {
    let desc = format!("tr(NUMS,{{pk({K0}),pk({K1})}})");
    let (md1, _emitted) = bundle_md1(&desc);
    let mut a = restore_args(&md1);
    a.push("--format".into());
    a.push("green".into());
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(&a)
        .assert()
        .code(2)
        .stderr(predicate::str::contains("singlesig-only"));
}

/// (8b) The `multi_a`-bearing shape classifies `P2trMulti` instead and is
/// caught by green's EXISTING `is_multisig` refusal (a DIFFERENT message) —
/// pins the P2trMulti side of the matrix (R0-r2 m3).
#[test]
fn multi_a_2leaf_tr_format_green_refused_as_multisig() {
    let desc = format!("tr(NUMS,{{multi_a(2,{K0},{K1}),pk({K2})}})");
    let (md1, _emitted) = bundle_md1(&desc);
    let mut a = restore_args(&md1);
    a.push("--format".into());
    a.push("green".into());
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(&a)
        .assert()
        .code(2)
        .stderr(predicate::str::contains("does not support multisig"));
}

/// (9) `--format bip388` on a reconstructed general-tr policy: refused loudly.
/// Since v0.55.3 the refusal is the EXPLICIT taproot route-around guard in the
/// `None` (general) arm of `build_multisig_import_payload` — a tap-script-tree
/// reconstructed via the route-around has no named-template form, so it cannot
/// be expressed as a BIP-388 wallet policy. (Previously this was an INCIDENTAL
/// failure: the NUMS internal key is a bare x-only `Single` with no `/<0;1>/*`
/// suffix; that incidental mechanism does NOT catch a non-NUMS multipath trunk,
/// which is the hole the unified explicit guard closes.) Exit 1 (BadInput).
#[test]
fn general_tr_format_bip388_refused() {
    let desc = format!("tr(NUMS,{{pk({K0}),pk({K1})}})");
    let (md1, _emitted) = bundle_md1(&desc);
    let mut a = restore_args(&md1);
    a.push("--format".into());
    a.push("bip388".into());
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(&a)
        .assert()
        .code(2)
        .stderr(predicate::str::contains("BIP-388 wallet policy"));
}

/// Sweep unit export-wallet-bip388-validity: the general-tr bip388 refusal
/// names only a NON-NUMS distinct-trunk card as the bip388-capable shape (a
/// NUMS tr-multisig card now refuses bip388 too). Exact stderr.
#[test]
fn bip388v_restore_general_tr_text_names_non_nums() {
    let desc = format!("tr(NUMS,{{pk({K0}),pk({K1})}})");
    let (md1, _emitted) = bundle_md1(&desc);
    let mut a = restore_args(&md1);
    a.push("--format".into());
    a.push("bip388".into());
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(&a)
        .assert()
        .code(2)
        .stdout("")
        .stderr(
            "error: --format bip388 cannot express this taproot policy as a BIP-388 wallet policy \u{2014} a tap-script-tree reconstructed via the general route-around has no named-template form. Use --format descriptor or --format bitcoin-core for a watch-only import. (A non-NUMS distinct-trunk tr-multisig md1 DOES export bip388 via its template path.)\n",
        );
}

/// (10) Descriptor-driven formats emit the faithful reconstruction.
#[test]
fn general_tr_format_descriptor_and_bitcoin_core_emit() {
    let desc = format!("tr(NUMS,{{pk({K0}),pk({K1})}})");
    let (md1, _emitted) = bundle_md1(&desc);
    for fmt in ["descriptor", "bitcoin-core"] {
        let mut a = restore_args(&md1);
        a.push("--format".into());
        a.push(fmt.into());
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(&a)
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let payload = String::from_utf8(out).expect("utf8 payload");
        assert!(
            payload.contains(NUMS_HEX),
            "--format {fmt} payload must carry the NUMS H-point hex: {payload}"
        );
        assert!(
            !payload.contains("xprv"),
            "--format {fmt} payload must be watch-only"
        );
    }
}

// ─── Non-NUMS taproot `--format` matrix (v0.55.3) ───────────────────────────

/// (N5) Non-NUMS general-tr `--format bip388` → refused (the general
/// route-around arm cannot express a tap-script tree as a BIP-388 wallet
/// policy). Exit 1 (BadInput). This closes the non-NUMS multipath-trunk hole:
/// the trunk is a real multipath xpub, so the incidental no-multipath refusal
/// (which catches the NUMS x-only Single) does NOT fire here.
#[test]
fn non_nums_general_tr_format_bip388_refused() {
    let desc = format!("tr({K2},and_v(v:pk({K0}),older(144)))");
    let (md1, _e) = bundle_md1(&desc);
    let mut a = restore_args(&md1);
    a.push("--format".into());
    a.push("bip388".into());
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(&a)
        .assert()
        .code(2)
        .stderr(predicate::str::contains("BIP-388 wallet policy"));
}

/// (N6) Non-NUMS DISTINCT-trunk multisig `--format bip388` → SUCCEEDS (Template
/// path + `bip388.rs` `Cosigner(idx)` arm emits `tr(@idx/**,multi_a(k,…))`).
/// The Some(t) Template branch never reaches the route-around guard.
#[test]
fn non_nums_distinct_trunk_multi_a_format_bip388_succeeds() {
    let desc = format!("tr({K2},multi_a(2,{K0},{K1}))");
    let (md1, _e) = bundle_md1(&desc);
    let mut a = restore_args(&md1);
    a.push("--format".into());
    a.push("bip388".into());
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(&a)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    // The trunk cosigner is at @-some-index; the emitted policy is a tr(@i/**,…).
    assert!(
        s.contains("tr(@") && s.contains("multi_a("),
        "bip388 wallet policy must carry tr(@idx/**,multi_a(…)): {s}"
    );
}

/// (N7) Non-NUMS `--format descriptor` / `bitcoin-core` → emit faithfully (both
/// the general route-around AND the distinct-trunk Template arm).
#[test]
fn non_nums_format_descriptor_and_bitcoin_core_emit() {
    for desc in [
        format!("tr({K2},and_v(v:pk({K0}),older(144)))"),
        format!("tr({K2},multi_a(2,{K0},{K1}))"),
    ] {
        let (md1, _e) = bundle_md1(&desc);
        for fmt in ["descriptor", "bitcoin-core"] {
            let mut a = restore_args(&md1);
            a.push("--format".into());
            a.push(fmt.into());
            Command::cargo_bin("mnemonic")
                .unwrap()
                .args(&a)
                .assert()
                .success();
        }
    }
}

/// (N8) Non-NUMS general-tr `--format green` → refused (existing P2tr green
/// gate in the `None` branch). Asserts the exact exit code + slug, matching the
/// NUMS green-refusal counterpart `general_tr_format_green_refused` (same code
/// path) so the two stay consistent (R0 I1).
#[test]
fn non_nums_general_tr_format_green_refused() {
    let desc = format!("tr({K2},and_v(v:pk({K0}),older(144)))");
    let (md1, _e) = bundle_md1(&desc);
    let mut a = restore_args(&md1);
    a.push("--format".into());
    a.push("green".into());
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(&a)
        .assert()
        .code(2)
        .stderr(predicate::str::contains("singlesig-only"));
}

/// (N9) Non-NUMS general-tr: all template-requiring / non-descriptor formats
/// refuse (route-around taproot has no named-template form). Pins the
/// should-refuse matrix so a future emitter change that dropped a template
/// guard would be caught (funds-safety: no silent wrong-wallet import).
#[test]
fn non_nums_general_tr_template_formats_all_refuse() {
    let desc = format!("tr({K2},and_v(v:pk({K0}),older(144)))");
    let (md1, _e) = bundle_md1(&desc);
    for fmt in ["bsms", "coldcard", "jade", "electrum", "sparrow", "specter"] {
        let mut a = restore_args(&md1);
        a.push("--format".into());
        a.push(fmt.into());
        Command::cargo_bin("mnemonic")
            .unwrap()
            .args(&a)
            .assert()
            .failure();
    }
}

// ─── Designated-cosigner labels (architect-tk-restore-label-1130) ───────────

const DC_NOTE: &str = "note: cosigner @0 is the internal key: it can spend alone by key path (general policy, not k-of-n).";

/// Run `restore` for `desc` (mainnet) with `extra` args; return (stdout, stderr).
fn dc_restore(desc: &str, extra: &[&str]) -> (String, String) {
    let (md1, _e) = bundle_md1(desc);
    let mut a = restore_args(&md1);
    a.extend(extra.iter().map(|s| s.to_string()));
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(&a)
        .assert()
        .code(0)
        .get_output()
        .clone();
    (
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

/// Row 1: designated-cosigner `tr(K0,sortedmulti_a)` text header is the general
/// policy header, followed by the key-path note.
#[test]
fn designated_cosigner_sortedmulti_a_header_is_general() {
    let (out, _err) = dc_restore(&format!("tr({K0},sortedmulti_a(2,{K1},{K2}))"), &[]);
    let mut lines = out.lines();
    assert_eq!(
        lines.next(),
        Some("miniscript policy restore (3 cosigners)")
    );
    assert_eq!(lines.next(), Some(DC_NOTE));
    assert!(
        out.lines()
            .any(|l| l.starts_with("  cosigner @0: 73c5da0a ")),
        "{out}"
    );
}

/// Row 2: `--json` threshold null, wallet_type miniscript-policy, the note on stderr.
#[test]
fn designated_cosigner_json_threshold_null() {
    let (out, err) = dc_restore(&format!("tr({K0},sortedmulti_a(2,{K1},{K2}))"), &["--json"]);
    let v: Value = serde_json::from_str(&out).expect("json");
    assert!(v["threshold"].is_null(), "{v}");
    assert_eq!(v["wallets"][0]["wallet_type"], "miniscript-policy");
    assert_eq!(v["cosigners"], 3);
    assert!(!out.contains("internal key"), "note must not be in json");
    assert_eq!(err.lines().filter(|l| *l == DC_NOTE).count(), 1, "{err}");
}

/// Row 3: `tr(K2,multi_a(2,K0,K1))`: the note index equals the table index.
#[test]
fn designated_cosigner_multi_a_note_names_table_index() {
    let (out, _err) = dc_restore(&format!("tr({K2},multi_a(2,{K0},{K1}))"), &[]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "miniscript policy restore (3 cosigners)");
    let rest = lines[1]
        .strip_prefix("note: cosigner @")
        .unwrap_or_else(|| panic!("line 2 is not the note: {}", lines[1]));
    let (i, tail) = rest.split_once(' ').expect("index then text");
    assert_eq!(
        tail,
        "is the internal key: it can spend alone by key path (general policy, not k-of-n)."
    );
    assert!(i.chars().all(|c| c.is_ascii_digit()), "index {i}");
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with(&format!("  cosigner @{i}: 28645006 "))),
        "{out}"
    );
}

/// Row 4: `--format descriptor`: header and note on stderr, payload on stdout.
#[test]
fn designated_cosigner_format_stderr_header_is_general() {
    let (_out, err) = dc_restore(
        &format!("tr({K0},sortedmulti_a(2,{K1},{K2}))"),
        &["--format", "descriptor"],
    );
    let mut lines = err.lines();
    assert_eq!(
        lines.next(),
        Some("miniscript policy restore (3 cosigners)")
    );
    assert_eq!(lines.next(), Some(DC_NOTE));
}

/// Row 5: a general leaf with a cosigner trunk gets the note.
#[test]
fn non_nums_general_leaf_gets_key_path_note() {
    let (out, _err) = dc_restore(&format!("tr({K2},and_v(v:pk({K0}),older(144)))"), &[]);
    let mut lines = out.lines();
    assert_eq!(
        lines.next(),
        Some("miniscript policy restore (2 cosigners)")
    );
    let l2 = lines.next().unwrap();
    assert!(
        l2.starts_with("note: cosigner @") && l2.ends_with(" is the internal key: it can spend alone by key path (general policy, not k-of-n)."),
        "{l2}"
    );
}

/// Row 6: a non-standard use-site multisig (template None) still gets the note.
#[test]
fn designated_cosigner_nonstandard_use_site_gets_note() {
    let desc = format!("tr({K0},sortedmulti_a(2,{K1},{K2}))").replace("<0;1>/*", "<2;3>/*");
    let (out, _err) = dc_restore(&desc, &[]);
    let mut lines = out.lines();
    assert_eq!(
        lines.next(),
        Some("miniscript policy restore (3 cosigners)")
    );
    assert_eq!(lines.next(), Some(DC_NOTE));
}

/// C1: NUMS sortedmulti_a stays k-of-n, no note.
#[test]
fn nums_sortedmulti_a_keeps_k_of_n_label() {
    let desc = format!("tr({NUMS_HEX},sortedmulti_a(2,{K0},{K1},{K2}))");
    let (out, _err) = dc_restore(&desc, &[]);
    let mut lines = out.lines();
    assert_eq!(lines.next(), Some("2-of-3 multisig restore"));
    assert!(lines.next().unwrap().starts_with("CONFIRM: "));
    let (j, _e) = dc_restore(&desc, &["--json"]);
    let v: Value = serde_json::from_str(&j).expect("json");
    assert_eq!(v["threshold"], 2);
    assert_eq!(v["wallets"][0]["wallet_type"], "2-of-3 multisig");
}
