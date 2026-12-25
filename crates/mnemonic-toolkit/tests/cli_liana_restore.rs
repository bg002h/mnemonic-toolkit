//! `tk-restore-liana-kind1` (F-649): an md1 whose taproot internal key is
//! Liana's unspendable key (md-codec wire kind 1) RESTORES, to the wallet Liana
//! itself shows. That key is an xpub derived from the leaf keys; it is never
//! the BIP-341 NUMS point, which would be another wallet (F-642).
//!
//! Two routes render such a card and both are covered: the keyed card
//! (`restore --md1` alone), against the addresses Liana gave for the vendored
//! evidence `vendor/md-codec/tests/fixtures/liana/cases.json`; and the keyless
//! template, in each mode of the completion engine that `restore` and
//! `verify-bundle` share, against md-cli's address and wallet id.
//!
//! History: F-642 refused these cards (exit 2), because before it the engine
//! hit md-codec's network-less `NetworkRequiredForUnspendable`, which
//! address-search took for "not this assignment": a false "✗ NO MATCH".
//!
//! Each template case has a NUMS control: the same wallet with the BIP-341 NUMS
//! internal key, the same keys and cards, completing at exit 0.
//!
//! FIXTURES (derive-once-then-pin, minted 2026-09-23 with md-cli 0.19.0 at
//! descriptor-mnemonic `cf35d61a` and this toolkit). The keys are md-codec's
//! vendored Liana fixture `preset-kofn-recovery-tr` @0..@2 (73c5da0a /
//! 3f635a63 / 66d455ea, all at m/48'/0'/0'/3'); @0 is `abandon x11 about`.
//! - `TPL_*`: `md encode --force-chunked "tr(<IK>,{multi_a(2,@0/48'/0'/0'/3'/<0;1>/*,
//!   @1/48'/0'/0'/3'/<0;1>/*),pk(@2/48'/0'/0'/3'/<0;1>/*)})"`, with IK =
//!   `UNSPENDABLE(liana)` or the NUMS hex. `TPL_NUMS` is byte-identical to
//!   `mnemonic bundle --md1-form template`'s md1 for the same wallet.
//! - `ADDR_*` / `WPID_*`: `md address --network mainnet` / `md inspect`
//!   (`wallet-policy-id`) of the KEYED encode (the same template plus
//!   `--key @i=<xpub> --fingerprint @i=<fp>`).
//! - `COSIGNER_1` / `COSIGNER_2`: `.mk1[1]` / `.mk1[2]` of `mnemonic bundle
//!   --network mainnet --descriptor <the keyed NUMS descriptor> --json`.
//! - `STUBS`: historical NUMS template mk1 cards. The current bundle recipe
//!   above with `--md1-form template` is not a byte oracle for these cards.
//!   One extended key differs in its parent fingerprint.

#![allow(missing_docs)]

use std::process::Command as StdCommand;

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const ORIGIN: &str = "m/48'/0'/0'/3'";

const TPL_LIANA: &str = "md1pnyxdsqqyzfdsssjuqqcrc5szzy4q8nvj3685lvy7f";
const TPL_NUMS: &str = "md1p64ujsqqyzfdsssjuqqcrg5szzy4qguch5leqlcdc9";
const ADDR_LIANA: &str = "bc1pv7xd8qs3lfvvrarulyehpzleuyj0qsnrsm00xsftdv2pt2fl03xq5yy4k3";
const ADDR_NUMS: &str = "bc1p4wtccfsr47cslecug6tqu934hdt6rfrr70mmjzmld075pje86lasggy3x7";
const WPID_LIANA: &str = "468e0a1e8d1c8ce01f2eaa984eae9bdc";
const WPID_NUMS: &str = "97df92ccfe5c8a3ac7fe4a3d739733a0";

const COSIGNER_1: [&str; 3] = [
    "mk1qpjl0czqqspe0hujejtalykvjl0e9nplvddx8lsykzqgpqqgszqgpqqgszqgpqqgswqgpqqgqjyty8sqqqqqp4lqndxkymexxzlm6xws9m2q",
    "mk1qpjl0czp9ggrcvyqq3yzg54z6jkmhnk3p90x3k4segdgmdmuudds9cpv5jpagvs2adwksdmh86xacvut7xuevj0vaw666q2ttlt5crcsyl7k",
    "mk1qpjl0czzjgzp56thkxu8w2dzvumkgwpgytgs3as",
];
const COSIGNER_2: [&str; 3] = [
    "mk1qpjl0mzqqspe0hujejtalykvjl0e9nrx63274lsykzqgpqqgszqgpqqgszqgpqqgswqgpqqgqjyty8sqqqqqqg5qf9x6q9smhkhv3ugnktgh",
    "mk1qpjl0mzp5m68s648lvhmc65v2x8vgr0nr56c096r0trlvknfsl3qywvlenufc32nkmcug98y43sjevctgx3q0qyatn4sx2kh8qudccnz9u47",
    "mk1qpjl0mzzs076v4jr23dpqls7nc93yl7fa5lrrgu",
];
const STUBS: [&str; 9] = [
    "mk1qp9dd6zqqspjkka23g44h2529dd64znnchdq4lsykzqgpqqgszqgpqqgszqgpqqgswqgpqqgqjyty8su72t3vfakzhkc5emq6yn3nqtqp7du",
    "mk1qp9dd6zp7r09awfl80jfm09a65602n9z3re9d0nzhss9ls7rx8uq89332vmmdv5lrhjcesgm3gx9f8lnrphzqtlt9x79ysurdnqr9l2dfn96",
    "mk1qp9dd6zzvyy3he8envs3ylvamctt20sx8hz2ghw",
    "mk1qp9ddmzqqspjkka23g44h2529dd64z3lvddx8lsykzqgpqqgszqgpqqgszqgpqqgswqgpqqgqjyty8sqqqqqp4lqndxky3jpgcss8kne57k6",
    "mk1qp9ddmzp9ggrcvyqq3yzg54z6jkmhnk3p90x3k4segdgmdmuudds9cpv5jpagvs2adwksdmh86xacvut7xuevj0vaw666cfxw8xlf5vwheep",
    "mk1qp9ddmzzjgzp56thkxu9mdklq5jg2nk6s5skzed",
    "mk1qp9ddczqqspjkka23g44h2529dd64znx63274lsykzqgpqqgszqgpqqgszqgpqqgswqgpqqgqjyty8sqqqqqqg5qf9x6q0muevc8vv468w5d",
    "mk1qp9ddczp5m68s648lvhmc65v2x8vgr0nr56c096r0trlvknfsl3qywvlenufc32nkmcug98y43sjevctgx3q0qyatn4sxj46zc3xf08uk6jf",
    "mk1qp9ddczzs076v4jr23dxx9el8ufqlhnudzfw92q",
];

fn run(args: &[String]) -> (String, String, i32) {
    let out = StdCommand::new(assert_cmd::cargo::cargo_bin("mnemonic"))
        .args(args)
        .output()
        .expect("invoke mnemonic");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().expect("mnemonic exited normally"),
    )
}

/// `<sub> --network mainnet --md1 <tpl> --from phrase=… --origin …`
fn base(sub: &str, tpl: &str) -> Vec<String> {
    let mut a: Vec<String> = vec![
        sub.into(),
        "--network".into(),
        "mainnet".into(),
        "--md1".into(),
        tpl.into(),
        "--from".into(),
        format!("phrase={PHRASE}"),
        "--allow-argv-secret".into(),
        "--origin".into(),
        ORIGIN.into(),
    ];
    if sub == "verify-bundle" {
        for s in STUBS {
            a.push("--mk1".into());
            a.push(s.into());
        }
    }
    a
}

/// Unassigned cosigner cards (the search places them).
fn cosigners_unassigned(a: &mut Vec<String>) {
    for c in COSIGNER_1.iter().chain(COSIGNER_2.iter()) {
        a.push("--cosigner".into());
        a.push((*c).into());
    }
}

/// Explicitly assigned cosigner cards (`@1=`, `@2=`).
fn cosigners_assigned(a: &mut Vec<String>) {
    for c in COSIGNER_1 {
        a.push("--cosigner".into());
        a.push(format!("@1={c}"));
    }
    for c in COSIGNER_2 {
        a.push("--cosigner".into());
        a.push(format!("@2={c}"));
    }
}

/// The completed wallet is Liana's: its address and wallet id, a derived xpub
/// for the internal key, and nothing of the NUMS wallet.
fn assert_liana_completed(out: &str, err: &str, code: i32) {
    assert_eq!(code, 0, "{err}");
    assert!(out.contains(ADDR_LIANA), "Liana's address: {out}");
    assert!(
        out.contains("descriptor: tr(xpub661MyMwAqRbc"),
        "a derived internal key: {out}"
    );
    assert!(!out.contains(NUMS_HEX), "never the NUMS point: {out}");
    assert!(!out.contains(ADDR_NUMS), "never the NUMS wallet: {out}");
    assert!(
        err.contains(&format!("wallet-id (completed): {WPID_LIANA}"))
            || err.contains(&format!(
                "wallet-id (completed, not compared): {WPID_LIANA}"
            )),
        "{err}"
    );
}

// ---- keyed card, against Liana's own addresses ------------------------------

/// BIP-341's NUMS point, x-only.
const NUMS_HEX: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

/// The wallets of `cases.json` that Liana accepted.
fn liana_accepted_cases() -> Vec<serde_json::Value> {
    let v: serde_json::Value = serde_json::from_str(include_str!(
        "../../../vendor/md-codec/tests/fixtures/liana/cases.json"
    ))
    .expect("cases.json");
    let cases: Vec<serde_json::Value> = v
        .as_array()
        .expect("an array")
        .iter()
        .filter(|c| c["accepted"] == true)
        .cloned()
        .collect();
    assert!(cases.len() >= 2, "Liana accepted at least two shapes");
    cases
}

/// The keyed card of a case. `bundle` does not spell Liana's key, so it makes
/// the card of the same leaves under NUMS and the internal key is swapped here.
fn liana_card(case: &serde_json::Value) -> md_codec::Descriptor {
    let desc = case["descriptor_with_checksum"].as_str().unwrap();
    let body = desc.split_once('#').unwrap().0;
    let leaves = body.split_once("/<0;1>/*,").unwrap().1;
    let (out, err, code) = run(&[
        "bundle".into(),
        "--network".into(),
        "mainnet".into(),
        "--json".into(),
        "--descriptor".into(),
        format!("tr(NUMS,{leaves}"),
    ]);
    assert_eq!(code, 0, "{err}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let nums: Vec<&str> = v["md1"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap())
        .collect();
    let mut d = md_codec::chunk::reassemble(&nums).unwrap();
    match &mut d.tree.body {
        md_codec::tree::Body::Tr { internal_key, .. } => {
            *internal_key = md_codec::tree::InternalKey::LianaUnspendable;
        }
        other => panic!("not a tr() card: {other:?}"),
    }
    d
}

/// Liana's key in a form md1 cards do not hold: md-codec does not write such a
/// card but reads one. Liana never makes the `sortedmulti_a` leaf; it does make
/// `/<2;3>/*`, for a signer in two spending paths (Liana v15.0,
/// `descriptors/mod.rs:952`). Refused (exit 2) keyed and as a template, with
/// nothing shown; the `<2;3>` texts name the descriptor Liana shows.
#[test]
fn restore_refuses_liana_key_in_a_form_md1_cards_do_not_hold() {
    use md_codec::tree::{Body, Node};
    use md_codec::use_site_path::{Alternative, UseSitePath};
    fn sort_leaves(n: &mut Node) {
        if n.tag == md_codec::Tag::MultiA {
            n.tag = md_codec::Tag::SortedMultiA;
        }
        match &mut n.body {
            Body::Children(c) => c.iter_mut().for_each(sort_leaves),
            Body::Tr { tree: Some(t), .. } => sort_leaves(t),
            _ => {}
        }
    }
    let good = liana_card(&liana_accepted_cases()[0]);
    let mut sorted = good.clone();
    sort_leaves(&mut sorted.tree);
    assert_ne!(sorted.tree, good.tree);
    let mut other_path = good.clone();
    let mut use_site = UseSitePath::standard_multipath();
    use_site.multipath = Some(
        [2, 3]
            .map(|value| Alternative {
                hardened: false,
                value,
            })
            .to_vec(),
    );
    other_path.use_site_path = use_site.clone();
    let mut one_key_other_path = good.clone();
    one_key_other_path.tlv.use_site_path_overrides = Some(vec![(1, use_site)]);
    const NOT_REBUILT: &str = "; this version does not rebuild a Liana wallet with another path; \
         use the descriptor Liana shows";
    for (what, card, says) in [
        ("sortedmulti_a", sorted, "sortedmulti_a leaf is refused"),
        ("<2;3>", other_path, NOT_REBUILT),
        ("@1 <2;3>", one_key_other_path, NOT_REBUILT),
    ] {
        let mut template = card.clone();
        template.tlv.pubkeys = None;
        template.tlv.fingerprints = None;
        for (form, d) in [("keyed", &card), ("template", &template)] {
            let mut a: Vec<String> = ["restore", "--network", "mainnet"]
                .map(String::from)
                .to_vec();
            for c in md_codec::chunk::split_unadmitted(d).unwrap() {
                a.extend(["--md1".into(), c]);
            }
            if form == "template" {
                a.extend(["--from".into(), format!("phrase={PHRASE}")]);
                a.push("--allow-argv-secret".into());
                a.extend(["--search-address".into(), ADDR_LIANA.into()]);
                cosigners_unassigned(&mut a);
            }
            let (out, err, code) = run(&a);
            assert_eq!(code, 2, "{what} {form}: {out}\n{err}");
            assert!(err.contains(says), "{what} {form}: {err}");
            assert!(!out.contains("descriptor:"), "{what} {form}: {out}");
        }
    }
}

#[test]
fn restore_liana_keyed_card_shows_the_wallet_liana_shows() {
    for case in liana_accepted_cases() {
        let name = case["name"].as_str().unwrap();
        let mut a: Vec<String> = vec![
            "restore".into(),
            "--network".into(),
            "mainnet".into(),
            "--count".into(),
            "3".into(),
        ];
        for c in md_codec::chunk::split(&liana_card(&case)).unwrap() {
            a.push("--md1".into());
            a.push(c);
        }
        let (out, err, code) = run(&a);
        assert_eq!(code, 0, "{name}: {err}");
        let internal = case["expected_xpub"].as_str().unwrap();
        assert!(
            out.contains(&format!("descriptor: tr({internal}/<0;1>/*,")),
            "{name}: Liana's internal key: {out}"
        );
        assert!(!out.contains(NUMS_HEX), "{name}: {out}");
        let shown: Vec<&str> = out
            .lines()
            .filter_map(|l| l.trim().strip_prefix("first recv: "))
            .collect();
        let liana: Vec<&str> = case["liana_receive"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap())
            .collect();
        assert_eq!(shown, liana, "{name}: Liana's receive addresses");
    }
}

// ---- restore a template, three modes ----------------------------------------

#[test]
fn restore_liana_template_search_address_completes() {
    let mut a = base("restore", TPL_LIANA);
    cosigners_unassigned(&mut a);
    a.push("--search-address".into());
    a.push(ADDR_LIANA.into());
    let (out, err, code) = run(&a);
    assert_liana_completed(&out, &err, code);
}

#[test]
fn restore_liana_template_explicit_cosigners_completes() {
    let mut a = base("restore", TPL_LIANA);
    cosigners_assigned(&mut a);
    // The key cards name the NUMS wallet of the same keys.
    let (out, err, code) = run(&a);
    assert_eq!((code, out.as_str()), (1, ""), "{err}");
    assert!(err.contains("no key card names it"), "{err}");
    a.push("--accept-tie-mismatch".into());
    let (out, err, code) = run(&a);
    assert_liana_completed(&out, &err, code);
}

#[test]
fn restore_liana_template_expect_wallet_id_completes() {
    let mut a = base("restore", TPL_LIANA);
    cosigners_unassigned(&mut a);
    a.push("--expect-wallet-id".into());
    a.push(WPID_LIANA.into());
    let (out, err, code) = run(&a);
    assert_liana_completed(&out, &err, code);
}

/// The other wallet's address is a true NO MATCH: a Liana template is not
/// completed to the NUMS wallet of the same keys.
#[test]
fn restore_liana_template_does_not_match_the_nums_address() {
    let mut a = base("restore", TPL_LIANA);
    cosigners_unassigned(&mut a);
    a.push("--search-address".into());
    a.push(ADDR_NUMS.into());
    let (out, err, code) = run(&a);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("NO MATCH"), "{err}");
    assert!(!out.contains("descriptor:"), "nothing shown: {out}");
}

#[test]
fn restore_nums_control_search_address_completes() {
    let mut a = base("restore", TPL_NUMS);
    cosigners_unassigned(&mut a);
    a.push("--search-address".into());
    a.push(ADDR_NUMS.into());
    let (out, err, code) = run(&a);
    assert_eq!(code, 0, "{err}");
    assert!(
        err.contains(&format!("wallet-id (completed): {WPID_NUMS}")),
        "{err}"
    );
    assert!(out.contains(ADDR_NUMS), "{out}");
}

#[test]
fn restore_nums_control_explicit_cosigners_completes() {
    let mut a = base("restore", TPL_NUMS);
    cosigners_assigned(&mut a);
    let (out, err, code) = run(&a);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains(ADDR_NUMS), "{out}");
}

#[test]
fn restore_nums_control_expect_wallet_id_completes() {
    let mut a = base("restore", TPL_NUMS);
    cosigners_unassigned(&mut a);
    a.push("--expect-wallet-id".into());
    a.push(WPID_NUMS.into());
    let (out, err, code) = run(&a);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains(ADDR_NUMS), "{out}");
}

// ---- verify-bundle (the same engine) ----------------------------------------

/// `STUBS` name the NUMS wallet, not the Liana one, so the md1 and the wallet
/// verify and the key cards are named as another wallet's.
#[test]
fn verify_bundle_liana_template_recomposes() {
    let mut a = base("verify-bundle", TPL_LIANA);
    cosigners_unassigned(&mut a);
    a.push("--search-address".into());
    a.push(ADDR_LIANA.into());
    let (out, err, code) = run(&a);
    assert_eq!(code, 1, "the cards name the NUMS wallet: {out}\n{err}");
    let out = out + &err;
    assert!(out.contains("✓ md1_template_match"), "{out}");
    assert!(out.contains("✗ mk1_wallet_tie[0]"), "{out}");
    assert!(out.contains(WPID_LIANA), "{out}");
    assert!(out.contains(ADDR_LIANA), "{out}");
    assert!(!out.contains("NO MATCH"), "{out}");
}

#[test]
fn verify_bundle_nums_control_verifies() {
    let mut a = base("verify-bundle", TPL_NUMS);
    cosigners_unassigned(&mut a);
    a.push("--search-address".into());
    a.push(ADDR_NUMS.into());
    let (out, err, code) = run(&a);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("OK (multisig template recomposed)"), "{out}");
    assert!(out.contains(WPID_NUMS), "{out}");
}
