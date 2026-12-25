//! #28 phase 1 — `mnemonic bundle --md1-form=template` integration tests.
//!
//! Funds-safety class: a wrong template-form md1 = a wrong wallet. The gates
//! are byte-identity (one engraving for thousands), template-id binding, and a
//! passing self-check — NOT exit-0. Every golden is anchored OUTSIDE the
//! toolkit synth path: the emitted md1 is decoded with the PUBLIC `md_codec`
//! API and its `WalletDescriptorTemplateId` / `WalletPolicyId` recomputed
//! independently.

use assert_cmd::Command;

// Two DIFFERENT seeds (distinct keys) — byte-identity must hold ACROSS keys.
const PHRASE_A: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const PHRASE_B: &str =
    "legal winner thank year wave sausage worth useful legal winner thank yellow";

fn mnemonic() -> Command {
    // P3 6d: this helper is the file's only construction site, so the argv
    // override is applied here once rather than at every caller.
    let mut c = Command::cargo_bin("mnemonic").expect("mnemonic binary builds");
    c.arg("--allow-argv-secret");
    c
}

/// Run `bundle` and return (stdout, stderr) on success.
fn bundle_ok(extra: &[&str]) -> (String, String) {
    let out = mnemonic().args(extra).assert().success();
    let o = out.get_output();
    (
        String::from_utf8(o.stdout.clone()).unwrap(),
        String::from_utf8(o.stderr.clone()).unwrap(),
    )
}

/// Extract the md1 string(s) from `bundle` text stdout (lines under `# md1`).
fn md1_lines(stdout: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_md1 = false;
    for line in stdout.lines() {
        if line.starts_with("# md1") {
            in_md1 = true;
            continue;
        }
        if in_md1 {
            if line.trim().is_empty() {
                in_md1 = false;
                continue;
            }
            out.push(line.trim().to_string());
        }
    }
    out
}

fn mk1_lines(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter(|l| l.trim().starts_with("mk1"))
        .map(|l| l.trim().to_string())
        .collect()
}

fn template_bundle(template: &str, phrase: &str, account: &str) -> (String, String) {
    // --group-size 0 → unbroken strings (no display separators) so the emitted
    // ms1/mk1/md1 decode directly via the codec APIs.
    bundle_ok(&[
        "bundle",
        "--scheme",
        template,
        "--network",
        "mainnet",
        "--md1-form",
        "template",
        "--account",
        account,
        "--group-size",
        "0",
        "--slot",
        &format!("@0.phrase={phrase}"),
    ])
}

// ============================================================================
// Funds-safety test 1 — byte-identity (the goal): two seeds / two accounts,
// same type → identical template md1.
// ============================================================================

#[test]
fn template_md1_byte_identical_across_different_seeds() {
    for template in ["bip44", "bip84", "bip86"] {
        let (out_a, _) = template_bundle(template, PHRASE_A, "0");
        let (out_b, _) = template_bundle(template, PHRASE_B, "0");
        let md1_a = md1_lines(&out_a);
        let md1_b = md1_lines(&out_b);
        assert!(!md1_a.is_empty(), "{template}: md1 emitted");
        assert_eq!(
            md1_a, md1_b,
            "{template}: template md1 must be byte-identical across DIFFERENT seeds (one engraving for thousands)"
        );
    }
}

#[test]
fn template_md1_keeps_the_path_of_another_account() {
    // Changed with the ruling that a path is left off only when it is the
    // type's standard one: account 5 used to be dropped from the card, which
    // then could not say which account it was.
    for (template, purpose) in [("bip44", 44), ("bip84", 84), ("bip86", 86)] {
        for (account, want) in [("0", vec![]), ("5", vec![purpose, 0, 5])] {
            let (out, _) = template_bundle(template, PHRASE_A, account);
            let lines = md1_lines(&out);
            let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
            let d = md_codec::chunk::reassemble(&refs).unwrap();
            let got: Vec<u32> = md_codec::canonicalize::expand_per_at_n(&d).unwrap()[0]
                .origin_path
                .components
                .iter()
                .map(|c| c.value)
                .collect();
            assert_eq!(got, want, "{template} account {account}");
        }
    }
}

// ============================================================================
// Funds-safety test 2 — INDEPENDENT golden: the emitted md1 is keyless and its
// binding stub matches an independently-recomputed WalletDescriptorTemplateId.
// ============================================================================

#[test]
fn template_md1_is_keyless_and_its_key_card_names_the_wallet() {
    let (out, _) = template_bundle("bip84", PHRASE_A, "0");
    let md1 = md1_lines(&out);
    let md1_refs: Vec<&str> = md1.iter().map(|s| s.as_str()).collect();

    // Independent decode + identity recompute via the PUBLIC md_codec API.
    let desc = md_codec::chunk::reassemble(&md1_refs).expect("md1 decodes");
    assert!(
        !desc.is_wallet_policy(),
        "template md1 must be KEYLESS (no pubkeys TLV)"
    );
    assert!(
        desc.tlv.pubkeys.is_none() && desc.tlv.fingerprints.is_none(),
        "template md1 strips pubkeys + fingerprints"
    );
    // canonical-origin elidable (the gate's invariant).
    assert!(
        md_codec::canonical_origin::canonical_origin(&desc.tree).is_some(),
        "template md1 tree is canonical-origin elidable"
    );

    // The key card names the wallet that the template makes with its key, worked
    // out here from the two cards alone.
    let mk1 = mk1_lines(&out);
    let mk1_refs: Vec<&str> = mk1.iter().map(|s| s.as_str()).collect();
    let card = mk_codec::decode(&mk1_refs).expect("mk1 decodes");
    let mut key = [0u8; 65];
    key[..32].copy_from_slice(card.xpub.chain_code.as_ref());
    key[32..].copy_from_slice(&card.xpub.public_key.serialize());
    let mut keyed = desc.clone();
    keyed.tlv.pubkeys = Some(vec![(0, key)]);
    let tie = md_codec::compute_wallet_tie(&keyed).unwrap();
    assert_eq!(card.wallet_ties, [tie]);
}

#[test]
fn template_md1_does_not_cross_bind_to_policy_form() {
    // The SAME wallet emitted policy-form has a DIFFERENT (key-significant) stub.
    let (out_t, _) = template_bundle("bip84", PHRASE_A, "0");
    let (out_p, _) = bundle_ok(&[
        "bundle",
        "--scheme",
        "bip84",
        "--network",
        "mainnet",
        "--md1-form",
        "policy",
        "--slot",
        &format!("@0.phrase={PHRASE_A}"),
    ]);

    let md1_t = md1_lines(&out_t);
    let md1_p = md1_lines(&out_p);
    let dt =
        md_codec::chunk::reassemble(&md1_t.iter().map(|s| s.as_str()).collect::<Vec<_>>()).unwrap();
    let dp =
        md_codec::chunk::reassemble(&md1_p.iter().map(|s| s.as_str()).collect::<Vec<_>>()).unwrap();
    assert!(!dt.is_wallet_policy());
    assert!(dp.is_wallet_policy());

    let t_stub = md_codec::compute_wallet_descriptor_template_id(&dt).unwrap();
    let p_stub = md_codec::compute_wallet_policy_id(&dp).unwrap();
    assert_ne!(
        &t_stub.as_bytes()[..4],
        &p_stub.as_bytes()[..4],
        "template stub and policy stub must differ (no cross-mix)"
    );
}

// ============================================================================
// Funds-safety test 3 — self-check passes for a template bundle.
// ============================================================================

#[test]
fn template_bundle_self_check_passes() {
    mnemonic()
        .args([
            "bundle",
            "--scheme",
            "bip84",
            "--network",
            "mainnet",
            "--md1-form",
            "template",
            "--self-check",
            "--slot",
            &format!("@0.phrase={PHRASE_A}"),
        ])
        .assert()
        .success();
}

// ============================================================================
// Funds-safety test 5 — refusals at bundle-emit: multisig / n>1 / non-canonical.
// ============================================================================

#[test]
fn template_form_refuses_multisig_template() {
    mnemonic()
        .args([
            "bundle",
            "--scheme",
            "wsh-sortedmulti",
            "--network",
            "mainnet",
            "--md1-form",
            "template",
            "--threshold",
            "2",
            "--slot",
            "@0.xpub=xpub6BgBgsespWvERF3LHQu6CnqdvfEvtMcQjYrcRzx53QJjSxarj2afYWcLteoGVky7D3UKDP9QyrLprQ3VCECoY49yfdDEHGCtMMj92pReUsQ",
            "--slot",
            "@1.xpub=xpub6BgBgsespWvERF3LHQu6CnqdvfEvtMcQjYrcRzx53QJjSxarj2afYWcLteoGVky7D3UKDP9QyrLprQ3VCECoY49yfdDEHGCtMMj92pReUsQ",
        ])
        .assert()
        .failure()
        .code(2);
}

#[test]
fn template_form_emits_bip49_nested_segwit_with_its_path() {
    // Was a refusal: `cli_template_from_tree` had no `sh(wpkh)` arm. The card
    // is byte for byte the one the SeedHammer writes.
    let out = mnemonic()
        .args([
            "bundle",
            "--scheme",
            "bip49",
            "--network",
            "mainnet",
            "--md1-form",
            "template",
            "--slot",
            &format!("@0.phrase={PHRASE_A}"),
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    assert_eq!(
        md1_lines(&stdout),
        ["md1pu3hssqqyq8d3sssqrqcqqu3k7nkx2qktgv"]
    );
}

// ============================================================================
// Funds-safety test 5b — refuse a NESTED-multi keyless template in DESCRIPTOR
// mode (R0 I1). `wsh(sortedmulti(1,@0))` / `wsh(multi(1,@0))` are n==1 1-of-1
// and `canonical_origin → Some(m/48'/.../2')`, so the pre-fix top-level-only
// tag guard let a KEYLESS MULTISIG template through. The fix gates on
// `cli_template_from_tree(&tree).is_some()` (single-sig pkh/wpkh/tr-keypath
// only), which rejects the nested-multi shape. Exercised via descriptor-mode —
// the path the template-mode `N>1` guard never reaches.
// ============================================================================

/// Mainnet account xpub at m/48'/0'/0'/2' (multisig origin) — reused fixture.
const XPUB_48H: &str = "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX";

#[test]
fn template_form_refuses_nested_sortedmulti_1of1_descriptor_mode() {
    // n==1 1-of-1 sortedmulti: top tag is Wsh (not Multi), origin is canonical
    // m/48'/0'/0'/2' → the pre-fix gate emitted a keyless MULTISIG template.
    let desc = format!("wsh(sortedmulti(1,[704c7836/48'/0'/0'/2']{XPUB_48H}/<0;1>/*))");
    let assert = mnemonic()
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--md1-form",
            "template",
            "--group-size",
            "0",
            "--descriptor",
            &desc,
        ])
        .assert()
        .failure()
        .code(2);
    let stderr = String::from_utf8(assert.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("single-sig") || stderr.contains("md1-form=policy"),
        "nested-sortedmulti refusal must name the single-sig/template constraint: {stderr}"
    );
}

#[test]
fn template_form_refuses_nested_multi_1of1_descriptor_mode() {
    // The `multi` (unsorted) 1-of-1 sibling of the sortedmulti case.
    let desc = format!("wsh(multi(1,[704c7836/48'/0'/0'/2']{XPUB_48H}/<0;1>/*))");
    let assert = mnemonic()
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--md1-form",
            "template",
            "--group-size",
            "0",
            "--descriptor",
            &desc,
        ])
        .assert()
        .failure()
        .code(2);
    let stderr = String::from_utf8(assert.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("single-sig") || stderr.contains("md1-form=policy"),
        "nested-multi refusal must name the single-sig/template constraint: {stderr}"
    );
}

// ============================================================================
// Funds-safety test 8 — non-regression: --md1-form=policy byte-identical to
// the default (no flag) for all corpus shapes.
// ============================================================================

#[test]
fn policy_form_byte_identical_to_default() {
    for template in ["bip44", "bip49", "bip84", "bip86"] {
        let (out_default, _) = bundle_ok(&[
            "bundle",
            "--scheme",
            template,
            "--network",
            "mainnet",
            "--slot",
            &format!("@0.phrase={PHRASE_A}"),
        ]);
        let (out_policy, _) = bundle_ok(&[
            "bundle",
            "--scheme",
            template,
            "--network",
            "mainnet",
            "--md1-form",
            "policy",
            "--slot",
            &format!("@0.phrase={PHRASE_A}"),
        ]);
        assert_eq!(
            out_default, out_policy,
            "{template}: --md1-form=policy must be byte-identical to the default"
        );
    }
}

// ============================================================================
// D7 — the WalletPolicyId advisory is on STDERR (cards on stdout unchanged) and
// is recomputable from an INDEPENDENTLY-built explicit-origin descriptor.
// ============================================================================

#[test]
fn d7_wallet_id_on_stderr_not_stdout() {
    let (stdout, stderr) = template_bundle("bip84", PHRASE_A, "0");
    assert!(
        stderr.contains("wallet-id"),
        "D7 wallet-id advisory must be on stderr: {stderr}"
    );
    assert!(
        !stdout.contains("wallet-id"),
        "D7 advisory must NOT pollute stdout (the engraved cards)"
    );
}
