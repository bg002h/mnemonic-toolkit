//! `mnemonic export-wallet --format coldcard-edge`: taproot multisig for
//! Coldcard's experimental Edge firmware.
//!
//! PLAN `design/PLAN_export_wallet_coldcard_edge.md` §5 rows 1-17 (row 18 is
//! `cli_gui_schema.rs`). Edge facts E1-E13 are from Coldcard/firmware
//! `new_edge` @ `825ab7d` (plan §2).
//!
//! Fixture keys: A and B are depth-4 BIP-48 xpubs (child `2'`), C is a depth-3
//! xpub (child `0'`). Every positive row gives each key a `.path=` that matches
//! its depth and child number (plan §5 row 1).

use assert_cmd::Command;
use bitcoin::bip32::{ChildNumber, DerivationPath, Fingerprint, Xpriv, Xpub};
use bitcoin::secp256k1::Secp256k1;
use std::str::FromStr;

const A_XPUB: &str = "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX";
const A_FP: &str = "b8688df1";
const A_PATH: &str = "48'/0'/0'/2'";
const B_XPUB: &str = "xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6";
const B_FP: &str = "28645006";
const B_PATH: &str = "48'/0'/0'/2'";
const C_XPUB: &str = "xpub6Buxw9MmbkJr4iAw8SACNci2hQNuPCMwt9P7HkK62ZQAW9UcJaQ2bc6ARD892TToQQ9Rp6AHujHxBLXqAsvn5fRnLfnhKSRfz8qtaoyKUYx";
const C_FP: &str = "5436d724";
const C_PATH: &str = "87'/0'/0'";
/// BIP-32 test vector 1 master xpub (depth 0; own fingerprint `3442193e`).
const MASTER_XPUB: &str = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";
const NUMS_HEX: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

const C0: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const C1: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const C2: &str = "letter advice cage absurd amount doctor acoustic avoid letter advice cage above";

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str]) -> Out {
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(args)
        .output()
        .expect("spawn mnemonic");
    Out {
        code: o.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

fn run_owned(args: &[String]) -> Out {
    let v: Vec<&str> = args.iter().map(String::as_str).collect();
    run(&v)
}

fn key(fp: &str, path: &str, xpub: &str) -> String {
    format!("[{fp}/{path}]{xpub}/<0;1>/*")
}

fn ka() -> String {
    key(A_FP, A_PATH, A_XPUB)
}
fn kb() -> String {
    key(B_FP, B_PATH, B_XPUB)
}
fn kc() -> String {
    key(C_FP, C_PATH, C_XPUB)
}

/// A template invocation over `slots` = (xpub, Some(fp), Some(path)).
fn template_args(
    template: &str,
    format: &str,
    internal: &str,
    threshold: &str,
    slots: &[(&str, Option<&str>, Option<&str>)],
) -> Vec<String> {
    let mut a: Vec<String> = [
        "export-wallet",
        "--format",
        format,
        "--scheme",
        template,
        "--taproot-internal-key",
        internal,
        "--threshold",
        threshold,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for (i, (xpub, fp, path)) in slots.iter().enumerate() {
        a.push("--slot".into());
        a.push(format!("@{i}.xpub={xpub}"));
        if let Some(fp) = fp {
            a.push("--slot".into());
            a.push(format!("@{i}.fingerprint={fp}"));
        }
        if let Some(path) = path {
            a.push("--slot".into());
            a.push(format!("@{i}.path={path}"));
        }
    }
    a
}

/// The row-1 slot set: `@0` = A (internal), `@1` = B, `@2` = C.
fn abc() -> Vec<(&'static str, Option<&'static str>, Option<&'static str>)> {
    vec![
        (A_XPUB, Some(A_FP), Some("m/48'/0'/0'/2'")),
        (B_XPUB, Some(B_FP), Some("m/48'/0'/0'/2'")),
        (C_XPUB, Some(C_FP), Some("m/87'/0'/0'")),
    ]
}

fn edge_descriptor(desc: &str, extra: &[&str]) -> Out {
    let mut a = vec![
        "export-wallet",
        "--format",
        "coldcard-edge",
        "--descriptor",
        desc,
    ];
    a.extend_from_slice(extra);
    run(&a)
}

/// The four §3.4 warning facts.
fn assert_four_warnings(stderr: &str, internal_phrase: &str) {
    for needle in [
        "experimental Edge firmware",
        "DO NOT use for large Bitcoin amounts",
        "mainline Coldcard firmware cannot import taproot multisig",
        "Settings > Miniscript > Import from file",
        "the Coldcard's own key must be one of the cosigners",
        "Testnet mode",
        internal_phrase,
        "can spend alone by key path",
        "Coldcard prefers the key path",
        "mnemonic export-wallet --format bitcoin-core-addresses --count 1",
    ] {
        assert!(
            stderr.contains(needle),
            "stderr must carry {needle:?}; got:\n{stderr}"
        );
    }
    assert_eq!(
        stderr.matches("experimental Edge firmware").count(),
        1,
        "the warning prints once: {stderr}"
    );
}

/// A refusal: exit 1, nothing on stdout, `needle` in stderr.
fn assert_refused(o: &Out, needles: &[&str]) {
    assert_exit(o, 2, needles);
}

fn assert_exit(o: &Out, code: i32, needles: &[&str]) {
    assert_eq!(o.code, code, "stderr:\n{}", o.stderr);
    assert!(
        o.stdout.is_empty(),
        "a refusal writes nothing to stdout: {}",
        o.stdout
    );
    for n in needles {
        assert!(
            o.stderr.contains(n),
            "stderr must carry {n:?}; got:\n{}",
            o.stderr
        );
    }
    assert!(
        !o.stderr.contains("experimental Edge firmware"),
        "no success warning on a refusal: {}",
        o.stderr
    );
}

/// The network rule (Spec A): exit 8, nothing on stdout, `needles` in stderr.
fn assert_network_rule(o: &Out, needles: &[&str]) {
    assert_eq!(o.code, 8, "exit 8 expected; stderr:\n{}", o.stderr);
    assert!(
        o.stdout.is_empty(),
        "a refusal writes nothing to stdout: {}",
        o.stdout
    );
    for n in needles {
        assert!(
            o.stderr.contains(n),
            "stderr must carry {n:?}; got:\n{}",
            o.stderr
        );
    }
}

// ─── rows 1-3: the positive template path ───────────────────────────────────

#[test]
fn coldcard_edge_tr_sortedmulti_a_cosigner_internal_matches_descriptor_format() {
    let edge = run_owned(&template_args(
        "tr-sortedmulti-a",
        "coldcard-edge",
        "@0",
        "2",
        &abc(),
    ));
    let desc = run_owned(&template_args(
        "tr-sortedmulti-a",
        "descriptor",
        "@0",
        "2",
        &abc(),
    ));
    assert_eq!(desc.code, 0, "{}", desc.stderr);
    assert_eq!(edge.code, 0, "{}", edge.stderr);
    assert_eq!(
        edge.stdout, desc.stdout,
        "same bytes as --format descriptor"
    );
    assert!(edge
        .stdout
        .starts_with(&format!("tr({},sortedmulti_a(2,{},{}))#", ka(), kb(), kc())));
    assert_eq!(edge.stdout.lines().count(), 1);
    assert_four_warnings(&edge.stderr, "cosigner @0 is the internal key");
}

#[test]
fn coldcard_edge_tr_multi_a_cosigner_internal_key() {
    let edge = run_owned(&template_args(
        "tr-multi-a",
        "coldcard-edge",
        "@0",
        "2",
        &abc(),
    ));
    let desc = run_owned(&template_args(
        "tr-multi-a",
        "descriptor",
        "@0",
        "2",
        &abc(),
    ));
    assert_eq!(edge.code, 0, "{}", edge.stderr);
    assert_eq!(edge.stdout, desc.stdout);
    assert!(edge
        .stdout
        .starts_with(&format!("tr({},multi_a(2,{},{}))#", ka(), kb(), kc())));
    assert_four_warnings(&edge.stderr, "cosigner @0 is the internal key");
}

#[test]
fn coldcard_edge_wallet_name_emits_named_json() {
    let plain = run_owned(&template_args(
        "tr-sortedmulti-a",
        "coldcard-edge",
        "@0",
        "2",
        &abc(),
    ));
    let mut a = template_args("tr-sortedmulti-a", "coldcard-edge", "@0", "2", &abc());
    a.extend(["--wallet-name".to_string(), "Edge vault".to_string()]);
    let named = run_owned(&a);
    assert_eq!(named.code, 0, "{}", named.stderr);
    let v: serde_json::Value = serde_json::from_str(&named.stdout).expect("JSON");
    let obj = v.as_object().unwrap();
    assert_eq!(obj.len(), 2, "exactly name + desc: {v}");
    assert_eq!(v["name"], "Edge vault");
    assert_eq!(v["desc"].as_str().unwrap(), plain.stdout.trim_end());
    assert!(
        named.stdout.trim_start().starts_with("{\"name\""),
        "name precedes desc: {}",
        named.stdout
    );
    assert_four_warnings(&named.stderr, "cosigner @0 is the internal key");

    // A name lifted from a BIP-388 policy is not an explicit --wallet-name:
    // it does not select JSON (plan §3.3).
    let policy = serde_json::json!({
        "name": "Lifted name",
        "description_template": "tr(@0/**,sortedmulti_a(2,@1/**,@2/**))",
        "keys_info": [
            format!("[{A_FP}/{A_PATH}]{A_XPUB}"),
            format!("[{B_FP}/{B_PATH}]{B_XPUB}"),
            format!("[{C_FP}/{C_PATH}]{C_XPUB}"),
        ],
    })
    .to_string();
    let lifted = edge_descriptor(&policy, &[]);
    assert_eq!(lifted.code, 0, "{}", lifted.stderr);
    assert_eq!(lifted.stdout, plain.stdout, "lifted name keeps plain text");
}

// ─── rows 4-5: the internal key ─────────────────────────────────────────────

#[test]
fn coldcard_edge_refuses_nums_internal_key() {
    let o = run_owned(&template_args(
        "tr-sortedmulti-a",
        "coldcard-edge",
        "nums",
        "2",
        &abc(),
    ));
    // `@N` is another wallet: who has a NUMS wallet must not take it for a way
    // to put that one on the device.
    let another = ["NEW wallet", "other addresses", "can spend alone"];
    assert_refused(&o, &["static", "NUMS", "--taproot-internal-key @N"]);
    assert_refused(&o, &another);
}

#[test]
fn coldcard_edge_refuses_bare_hex_internal_key_descriptor() {
    let d = format!("tr({NUMS_HEX},sortedmulti_a(2,{},{}))", kb(), kc());
    let o = edge_descriptor(&d, &[]);
    assert_refused(&o, &["static", "only extended pubkeys allowed"]);
}

// ─── row 6: origins ─────────────────────────────────────────────────────────

#[test]
fn coldcard_edge_refuses_missing_fingerprint() {
    let mut slots = abc();
    slots[1].1 = None;
    let o = run_owned(&template_args(
        "tr-sortedmulti-a",
        "coldcard-edge",
        "@0",
        "2",
        &slots,
    ));
    assert_refused(&o, &["00000000", "@1", "fingerprint"]);
}

#[test]
fn coldcard_edge_refuses_zero_fingerprint() {
    let d = format!(
        "tr({},sortedmulti_a(2,{},{}))",
        ka(),
        key("00000000", B_PATH, B_XPUB),
        kc()
    );
    let o = edge_descriptor(&d, &[]);
    assert_refused(&o, &["00000000", "fingerprint"]);
}

#[test]
fn coldcard_edge_refuses_origin_without_path() {
    // R2 M-1: an origin with a fingerprint but no path is toolkit policy.
    let d = format!(
        "tr({},sortedmulti_a(2,[{B_FP}]{B_XPUB}/<0;1>/*,{}))",
        ka(),
        kc()
    );
    let o = edge_descriptor(&d, &[]);
    assert_refused(&o, &["no derivation path"]);
}

// ─── row 7: path against xpub ───────────────────────────────────────────────

#[test]
fn coldcard_edge_refuses_path_depth_mismatch() {
    // No `.path=`: the depth-4 A would get the default 3-component 87'/0'/0'.
    // With toolkit#4/#5 (#227) the slot resolver refuses that first (exit 2,
    // kind "conflict"), before any coldcard-edge check runs.
    let slots = vec![
        (A_XPUB, Some(A_FP), None),
        (B_XPUB, Some(B_FP), None),
        (C_XPUB, Some(C_FP), None),
    ];
    let o = run_owned(&template_args(
        "tr-sortedmulti-a",
        "coldcard-edge",
        "@0",
        "2",
        &slots,
    ));
    assert_eq!(o.code, 2, "exit 2 expected; stderr:\n{}", o.stderr);
    assert!(o.stdout.is_empty(), "a refusal writes nothing to stdout");
    for n in ["slot @0", "no `@0.path=` was given", "depth 4"] {
        assert!(
            o.stderr.contains(n),
            "stderr must carry {n:?}; got:\n{}",
            o.stderr
        );
    }
    assert!(
        !o.stderr.contains("experimental Edge firmware"),
        "no success warning on a refusal: {}",
        o.stderr
    );

    // Sibling case that still reaches the coldcard-edge check: a typed
    // 3-step `@0.path=` on the depth-4 A is not checked by the resolver, so
    // coldcard-edge's own length rule (E8) refuses it.
    let mut slots = abc();
    slots[0].2 = Some("m/87'/0'/0'");
    let o = run_owned(&template_args(
        "tr-sortedmulti-a",
        "coldcard-edge",
        "@0",
        "2",
        &slots,
    ));
    assert_refused(&o, &["depth 4", "3 steps", "@0"]);
}

#[test]
fn coldcard_edge_refuses_slot_path_m_on_deep_xpub() {
    // A typed `m` is honoured (not defaulted): a 0-step origin on a depth-4
    // xpub is refused by coldcard-edge's no-derivation-path rule.
    let mut slots = abc();
    slots[0].2 = Some("m");
    let o = run_owned(&template_args(
        "tr-sortedmulti-a",
        "coldcard-edge",
        "@0",
        "2",
        &slots,
    ));
    assert_refused(&o, &["no derivation path", "depth-4", "@0"]);

    // Sibling case: a typed 3-step path on the same depth-4 xpub reaches the
    // length rule (E8).
    let mut slots = abc();
    slots[0].2 = Some("m/87'/0'/0'");
    let o = run_owned(&template_args(
        "tr-sortedmulti-a",
        "coldcard-edge",
        "@0",
        "2",
        &slots,
    ));
    assert_refused(&o, &["depth 4", "3 steps"]);
}

#[test]
fn coldcard_edge_refuses_depth0_fingerprint_mismatch() {
    // R2 M-2: --descriptor, empty path, so the length rule passes.
    let d = format!(
        "tr({},sortedmulti_a(1,[deadbeef]{MASTER_XPUB}/<0;1>/*,{}))",
        ka(),
        kb()
    );
    let o = edge_descriptor(&d, &[]);
    assert_refused(&o, &["master fingerprint", "3442193e", "deadbeef"]);
}

#[test]
fn coldcard_edge_refuses_child_number_mismatch() {
    // C is `0'` at depth 3; an origin ending in 1' contradicts it.
    let d = format!(
        "tr({},sortedmulti_a(2,{},{}))",
        ka(),
        kb(),
        key(C_FP, "87'/0'/1'", C_XPUB)
    );
    let o = edge_descriptor(&d, &[]);
    assert_refused(&o, &["child number"]);
}

#[test]
fn coldcard_edge_refuses_depth1_parent_fingerprint_mismatch() {
    let secp = Secp256k1::new();
    let master = Xpriv::new_master(bitcoin::Network::Bitcoin, &[7u8; 32]).unwrap();
    let child = master
        .derive_priv(&secp, &[ChildNumber::from_hardened_idx(5).unwrap()])
        .unwrap();
    let xpub = Xpub::from_priv(&secp, &child);
    let d = format!(
        "tr({},sortedmulti_a(1,[deadbeef/5']{xpub}/<0;1>/*,{}))",
        ka(),
        kb()
    );
    let o = edge_descriptor(&d, &[]);
    assert_refused(&o, &["parent fingerprint"]);
}

// ─── row 8: distinct keys ───────────────────────────────────────────────────

#[test]
fn coldcard_edge_refuses_same_xpub_two_fingerprints() {
    let d = format!(
        "tr({},sortedmulti_a(2,{},{}))",
        ka(),
        kb(),
        key("11111111", B_PATH, B_XPUB)
    );
    let o = edge_descriptor(&d, &[]);
    assert_refused(
        &o,
        &[
            "same public key",
            "[28645006/48'/0'/0'/2']",
            "[11111111/48'/0'/0'/2']",
        ],
    );
}

#[test]
fn coldcard_edge_refuses_internal_key_repeated_in_leaf() {
    let d = format!("tr({},sortedmulti_a(1,{},{}))", ka(), ka(), kb());
    let o = edge_descriptor(&d, &[]);
    assert_refused(&o, &["same public key", "internal key"]);
}

// ─── row 9: key cap ─────────────────────────────────────────────────────────

/// `n` distinct depth-3 keys `[fp/87'/0'/i']xpub/<0;1>/*` under one master.
fn many_keys(n: u32) -> Vec<String> {
    let secp = Secp256k1::new();
    let master = Xpriv::new_master(bitcoin::Network::Bitcoin, &[9u8; 32]).unwrap();
    let fp = master.fingerprint(&secp);
    (0..n)
        .map(|i| {
            let p = DerivationPath::from_str(&format!("m/87'/0'/{i}'")).unwrap();
            let x = Xpub::from_priv(&secp, &master.derive_priv(&secp, &p).unwrap());
            format!("[{fp}/87'/0'/{i}']{x}/<0;1>/*")
        })
        .collect()
}

#[test]
fn coldcard_edge_refuses_over_32_keys() {
    let k = many_keys(33);
    let over = format!("tr({},sortedmulti_a(2,{}))", k[0], k[1..].join(","));
    let o = edge_descriptor(&over, &[]);
    assert_refused(&o, &["33 keys", "32"]);

    // Boundary: 32 keys including the internal key is admitted.
    let at = format!("tr({},sortedmulti_a(2,{}))", k[0], k[1..32].join(","));
    let ok = edge_descriptor(&at, &[]);
    assert_eq!(ok.code, 0, "32 keys must pass: {}", ok.stderr);
}

// ─── row 10: wallet name ────────────────────────────────────────────────────

#[test]
fn coldcard_edge_refuses_bad_wallet_name() {
    for bad in ["a".repeat(31), "Café".to_string(), "tab\tname".to_string()] {
        let mut a = template_args("tr-sortedmulti-a", "coldcard-edge", "@0", "2", &abc());
        a.extend(["--wallet-name".to_string(), bad.clone()]);
        let o = run_owned(&a);
        assert_refused(&o, &["--wallet-name", "1-30 printable ASCII"]);
    }
    let mut a = template_args("tr-sortedmulti-a", "coldcard-edge", "@0", "2", &abc());
    a.extend(["--wallet-name".to_string(), "b".repeat(30)]);
    let o = run_owned(&a);
    assert_eq!(o.code, 0, "30 characters is the limit: {}", o.stderr);
}

// ─── row 11: suffix ─────────────────────────────────────────────────────────

#[test]
fn coldcard_edge_refuses_non_multipath_suffix() {
    let d = format!(
        "tr({},sortedmulti_a(2,{},[{C_FP}/{C_PATH}]{C_XPUB}/0/*))",
        ka(),
        kb()
    );
    let o = edge_descriptor(&d, &[]);
    assert_refused(&o, &["/<0;1>/*", "[5436d724/87'/0'/0']"]);
}

// ─── row 12: --descriptor shapes ────────────────────────────────────────────

#[test]
fn coldcard_edge_descriptor_input_admitted() {
    let d = format!("tr({},sortedmulti_a(2,{},{}))", ka(), kb(), kc());
    let o = edge_descriptor(&d, &[]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let plain = run_owned(&template_args(
        "tr-sortedmulti-a",
        "coldcard-edge",
        "@0",
        "2",
        &abc(),
    ));
    assert_eq!(o.stdout, plain.stdout);
    assert_four_warnings(&o.stderr, "the internal key [b8688df1/48'/0'/0'/2']");
}

#[test]
fn coldcard_edge_refuses_multi_leaf() {
    let d = format!(
        "tr({},{{sortedmulti_a(1,{},{}),pk({})}})",
        ka(),
        kb(),
        kc(),
        key(B_FP, B_PATH, B_XPUB).replace("/<0;1>/*", "/<2;3>/*")
    );
    let o = edge_descriptor(&d, &[]);
    assert_refused(&o, &["single leaf", "--format descriptor"]);
}

#[test]
fn coldcard_edge_refuses_and_v_leaf() {
    let d = format!(
        "tr({},and_v(v:multi_a(1,{},{}),older(144)))",
        ka(),
        kb(),
        kc()
    );
    let o = edge_descriptor(&d, &[]);
    assert_refused(&o, &["single leaf", "--format descriptor"]);
}

// ─── row 13: from-import-json and restore ───────────────────────────────────

fn envelope(fixture: &str, format: &str) -> String {
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "import-wallet",
            "--blob",
            &format!("tests/fixtures/wallet_import/{fixture}"),
            "--format",
            format,
            "--json",
        ])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}

fn export_from_envelope(env: &str) -> Out {
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "export-wallet",
            "--from-import-json",
            "-",
            "--format",
            "coldcard-edge",
        ])
        .write_stdin(env.to_string())
        .output()
        .unwrap();
    Out {
        code: o.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

#[test]
fn coldcard_edge_refuses_from_import_json_wsh_envelope() {
    let env = envelope("coldcard-ms-2of3-p2wsh-with-xfp.txt", "coldcard-multisig");
    assert!(env.contains("wsh("), "fixture is a wsh envelope: {env}");
    let o = export_from_envelope(&env);
    assert_exit(&o, 64, &["--from-import-json", "coldcard-edge"]);
}

#[test]
fn coldcard_edge_refuses_from_import_json_taproot_envelope() {
    let env = envelope("sparrow-tr-multi-a-nums-2of3.json", "sparrow");
    assert!(env.contains("tr("), "fixture is a taproot envelope: {env}");
    let o = export_from_envelope(&env);
    assert_exit(&o, 64, &["--from-import-json", "coldcard-edge"]);
    assert!(
        !o.stderr.contains("wallet-import-taproot-internal-key"),
        "the coldcard-edge refusal comes first: {}",
        o.stderr
    );
}

#[test]
fn restore_single_sig_refuses_coldcard_edge() {
    let o = run(&[
        "restore",
        "--from",
        &format!("phrase={C0}"),
        "--scheme",
        "bip86",
        "--format",
        "coldcard-edge",
    ]);
    assert_exit(&o, 64, &["restore", "export-wallet --format coldcard-edge"]);
}

fn bundle_md1(template: &str) -> Vec<String> {
    let o = run(&[
        "bundle",
        "--network",
        "mainnet",
        "--scheme",
        template,
        "--threshold",
        "2",
        "--slot",
        &format!("@0.phrase={C0}"),
        "--slot",
        &format!("@1.phrase={C1}"),
        "--slot",
        &format!("@2.phrase={C2}"),
        "--json",
        "--no-engraving-card",
        // c8f1a387: a defaulted origin exits 4; state the family.
        "--multisig-path-family",
        "bip87",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v: serde_json::Value = serde_json::from_str(&o.stdout).unwrap();
    v["md1"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn restore_md1_multisig_refuses_coldcard_edge() {
    for template in ["tr-sortedmulti-a", "wsh-sortedmulti"] {
        let md1 = bundle_md1(template);
        let mut a: Vec<String> = vec!["restore".into(), "--network".into(), "mainnet".into()];
        for c in &md1 {
            a.push("--md1".into());
            a.push(c.clone());
        }
        a.extend(["--format".into(), "coldcard-edge".into()]);
        let o = run_owned(&a);
        assert_exit(&o, 64, &["restore", "export-wallet --format coldcard-edge"]);
    }
}

// ─── row 14: other shapes point elsewhere ───────────────────────────────────

#[test]
fn coldcard_edge_refuses_wsh_multisig_with_pointer() {
    let a: Vec<String> = [
        "export-wallet",
        "--format",
        "coldcard-edge",
        "--scheme",
        "wsh-sortedmulti",
        "--threshold",
        "2",
        "--slot",
        &format!("@0.xpub={A_XPUB}"),
        "--slot",
        &format!("@0.fingerprint={A_FP}"),
        // #227: a deep xpub needs its typed origin, or the slot resolver
        // refuses before the coldcard-edge shape check.
        "--slot",
        &format!("@0.path=m/{A_PATH}"),
        "--slot",
        &format!("@1.xpub={B_XPUB}"),
        "--slot",
        &format!("@1.fingerprint={B_FP}"),
        "--slot",
        &format!("@1.path=m/{B_PATH}"),
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let o = run_owned(&a);
    assert_refused(&o, &["--format coldcard-multisig"]);
}

#[test]
fn coldcard_edge_refuses_single_sig_with_pointer() {
    let o = run(&[
        "export-wallet",
        "--format",
        "coldcard-edge",
        "--scheme",
        "bip84",
        "--slot",
        &format!("@0.xpub={C_XPUB}"),
        "--slot",
        &format!("@0.fingerprint={C_FP}"),
    ]);
    assert_refused(&o, &["--format coldcard"]);
    let o = run(&[
        "export-wallet",
        "--format",
        "coldcard-edge",
        "--scheme",
        "bip86",
        "--slot",
        &format!("@0.xpub={C_XPUB}"),
        "--slot",
        &format!("@0.fingerprint={C_FP}"),
    ]);
    assert_refused(&o, &["--format descriptor"]);
}

// ─── row 15: testnet ────────────────────────────────────────────────────────

#[test]
fn coldcard_edge_testnet_tpub() {
    let secp = Secp256k1::new();
    let path = DerivationPath::from_str("m/48'/1'/0'/2'").unwrap();
    let keys: Vec<(String, String)> = (1u8..=3)
        .map(|s| {
            let m = Xpriv::new_master(bitcoin::Network::Testnet, &[s; 32]).unwrap();
            let x = Xpub::from_priv(&secp, &m.derive_priv(&secp, &path).unwrap());
            (x.to_string(), m.fingerprint(&secp).to_string())
        })
        .collect();
    let slots: Vec<(&str, Option<&str>, Option<&str>)> = keys
        .iter()
        .map(|(x, f)| (x.as_str(), Some(f.as_str()), Some("m/48'/1'/0'/2'")))
        .collect();
    let mut edge = template_args("tr-sortedmulti-a", "coldcard-edge", "@0", "2", &slots);
    edge.extend(["--network".into(), "testnet".into()]);
    let mut desc = template_args("tr-sortedmulti-a", "descriptor", "@0", "2", &slots);
    desc.extend(["--network".into(), "testnet".into()]);
    let e = run_owned(&edge);
    let d = run_owned(&desc);
    assert_eq!(e.code, 0, "{}", e.stderr);
    assert_eq!(e.stdout, d.stdout);
    assert!(e.stdout.contains("tpub"), "{}", e.stdout);
    assert_four_warnings(&e.stderr, "cosigner @0 is the internal key");
}

// ─── row 16: the coldcard refusal points here ───────────────────────────────

#[test]
fn coldcard_taproot_refusal_points_to_edge() {
    for format in ["coldcard", "coldcard-multisig"] {
        let o = run_owned(&template_args(
            "tr-sortedmulti-a",
            format,
            "@0",
            "2",
            &abc(),
        ));
        assert_eq!(o.code, 2, "{}", o.stderr);
        assert!(
            o.stderr
                .contains("For a Coldcard running Edge firmware, use --format coldcard-edge."),
            "--format {format}: {}",
            o.stderr
        );
    }
}

// ─── §3.3: the output file name ─────────────────────────────────────────────

#[test]
fn coldcard_edge_output_file_name_warns() {
    let dir = tempfile::tempdir().unwrap();
    let long = dir
        .path()
        .join("a-very-long-wallet-file-name-over-thirty.v1.txt");
    let mut a = template_args("tr-sortedmulti-a", "coldcard-edge", "@0", "2", &abc());
    a.extend(["--out".into(), long.to_str().unwrap().into()]);
    let o = run_owned(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stderr.contains("first dot"), "{}", o.stderr);
    assert!(std::fs::read_to_string(&long).unwrap().starts_with("tr("));

    let ok = dir.path().join("vault.txt");
    let mut a = template_args("tr-sortedmulti-a", "coldcard-edge", "@0", "2", &abc());
    a.extend(["--out".into(), ok.to_str().unwrap().into()]);
    let o = run_owned(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(!o.stderr.contains("first dot"), "{}", o.stderr);

    let bad_ext = dir.path().join("vault.desc");
    let mut a = template_args("tr-sortedmulti-a", "coldcard-edge", "@0", "2", &abc());
    a.extend(["--out".into(), bad_ext.to_str().unwrap().into()]);
    let o = run_owned(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stderr.contains(".txt"), "{}", o.stderr);
}

// ─── row 17: independent address oracle ────────────────────────────────────

/// BIP-340 tagged hash, from `sha256` alone.
fn tagged(tag: &str, msg: &[u8]) -> [u8; 32] {
    use bitcoin::hashes::{sha256, Hash, HashEngine};
    let t = sha256::Hash::hash(tag.as_bytes());
    let mut e = sha256::Hash::engine();
    e.input(t.as_byte_array());
    e.input(t.as_byte_array());
    e.input(msg);
    sha256::Hash::from_engine(e).to_byte_array()
}

/// The `/0/0` child x-only key of `xpub`.
fn x00(xpub: &str) -> [u8; 32] {
    let secp = Secp256k1::verification_only();
    let x = Xpub::from_str(xpub).unwrap();
    let c = x
        .derive_pub(
            &secp,
            &[
                ChildNumber::from_normal_idx(0).unwrap(),
                ChildNumber::from_normal_idx(0).unwrap(),
            ],
        )
        .unwrap();
    c.public_key.x_only_public_key().0.serialize()
}

/// Hand-built P2TR address for `tr(internal, {sorted}multi_a(k, leaf...))`.
fn hand_built_address(internal: &str, leaf: &[&str], k: u8, sorted: bool) -> String {
    use bitcoin::key::TweakedPublicKey;
    use bitcoin::secp256k1::{Parity, PublicKey, Scalar, XOnlyPublicKey};
    let mut xs: Vec<[u8; 32]> = leaf.iter().map(|x| x00(x)).collect();
    if sorted {
        xs.sort();
    }
    let mut script: Vec<u8> = Vec::new();
    for (i, x) in xs.iter().enumerate() {
        script.push(0x20);
        script.extend_from_slice(x);
        script.push(if i == 0 { 0xac } else { 0xba }); // CHECKSIG / CHECKSIGADD
    }
    assert!((1..=16).contains(&k));
    script.push(0x50 + k); // OP_k
    script.push(0x9c); // OP_NUMEQUAL
    assert!(script.len() < 0xfd);
    let mut leaf_msg = vec![0xc0, script.len() as u8];
    leaf_msg.extend_from_slice(&script);
    let root = tagged("TapLeaf", &leaf_msg);

    let secp = Secp256k1::new();
    let p = XOnlyPublicKey::from_slice(&x00(internal)).unwrap();
    let mut tweak_msg = p.serialize().to_vec();
    tweak_msg.extend_from_slice(&root);
    let t = Scalar::from_be_bytes(tagged("TapTweak", &tweak_msg)).unwrap();
    let q = PublicKey::from_x_only_public_key(p, Parity::Even)
        .add_exp_tweak(&secp, &t)
        .unwrap();
    let qx = q.x_only_public_key().0;
    bitcoin::Address::p2tr_tweaked(
        TweakedPublicKey::dangerous_assume_tweaked(qx),
        bitcoin::KnownHrp::Mainnet,
    )
    .to_string()
}

/// First receive address of an emitted descriptor line.
fn first_receive(line: &str) -> String {
    use miniscript::{Descriptor, DescriptorPublicKey};
    let d = Descriptor::<DescriptorPublicKey>::from_str(line.trim()).unwrap();
    let recv = d.into_single_descriptors().unwrap().remove(0);
    recv.derive_at_index(0)
        .unwrap()
        .address(bitcoin::Network::Bitcoin)
        .unwrap()
        .to_string()
}

/// Slots `@0` = A (internal), `@1` = C, `@2` = B: the `/0/0` x-only order of
/// the leaf differs from slot order, so `sortedmulti_a` really sorts.
fn acb() -> Vec<(&'static str, Option<&'static str>, Option<&'static str>)> {
    vec![
        (A_XPUB, Some(A_FP), Some("m/48'/0'/0'/2'")),
        (C_XPUB, Some(C_FP), Some("m/87'/0'/0'")),
        (B_XPUB, Some(B_FP), Some("m/48'/0'/0'/2'")),
    ]
}

#[test]
fn coldcard_edge_first_address_matches_hand_built_taproot() {
    assert!(
        x00(C_XPUB) > x00(B_XPUB),
        "fixture must put the leaf out of sorted order"
    );
    let o = run_owned(&template_args(
        "tr-sortedmulti-a",
        "coldcard-edge",
        "@0",
        "2",
        &acb(),
    ));
    assert_eq!(o.code, 0, "{}", o.stderr);
    let expected = hand_built_address(A_XPUB, &[C_XPUB, B_XPUB], 2, true);
    assert_eq!(first_receive(&o.stdout), expected);
    // Not sorting would give a different address (the sort is exercised).
    assert_ne!(
        expected,
        hand_built_address(A_XPUB, &[C_XPUB, B_XPUB], 2, false)
    );
}

#[test]
fn coldcard_edge_first_address_matches_hand_built_taproot_multi_a() {
    let o = run_owned(&template_args(
        "tr-multi-a",
        "coldcard-edge",
        "@0",
        "2",
        &acb(),
    ));
    assert_eq!(o.code, 0, "{}", o.stderr);
    let expected = hand_built_address(A_XPUB, &[C_XPUB, B_XPUB], 2, false);
    assert_eq!(first_receive(&o.stdout), expected);
}

// keep `Fingerprint` in use for the depth-0 constant's own fingerprint.
#[test]
fn coldcard_edge_master_fixture_fingerprint() {
    let x = Xpub::from_str(MASTER_XPUB).unwrap();
    assert_eq!(x.depth, 0);
    assert_eq!(x.fingerprint(), Fingerprint::from_str("3442193e").unwrap());
}

// ─── whole-diff review fold (I-1, M-2, M-3, M-7) ────────────────────────────

/// Fixture C re-encoded with testnet version bytes.
fn c_as_tpub() -> String {
    let mut x = Xpub::from_str(C_XPUB).unwrap();
    x.network = bitcoin::NetworkKind::Test;
    x.to_string()
}

#[test]
fn coldcard_edge_refuses_mixed_networks() {
    let d = format!(
        "tr({},sortedmulti_a(2,{},{}))",
        ka(),
        kb(),
        key(C_FP, C_PATH, &c_as_tpub())
    );
    let o = edge_descriptor(&d, &[]);
    // The network rule (exit 8): one wallet, two networks.
    assert_network_rule(
        &o,
        &[
            "error: network mismatch: key @0 is a mainnet key (xpub), but key @1 is a test-network key (tpub). Nothing was written.",
            "m/87h/0h/0h",
        ],
    );
}

#[test]
fn coldcard_edge_refuses_network_contradicting_keys() {
    let d = format!("tr({},sortedmulti_a(2,{},{}))", ka(), kb(), kc());
    let o = edge_descriptor(&d, &["--network", "testnet"]);
    assert_network_rule(
        &o,
        &["error: network mismatch: keys @0, @1 and @2 are mainnet keys (xpub), but --network is testnet. Nothing was written."],
    );
}

#[test]
fn coldcard_edge_json_output_extension_warns() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("vault.desc");
    let mut a = template_args("tr-sortedmulti-a", "coldcard-edge", "@0", "2", &abc());
    a.extend([
        "--wallet-name".into(),
        "Edge vault".into(),
        "--out".into(),
        p.to_str().unwrap().into(),
    ]);
    let o = run_owned(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stderr.contains(".txt and .json"), "{}", o.stderr);
    // The name comes from --wallet-name, so a long stem does not matter.
    let p = dir
        .path()
        .join("a-very-long-wallet-file-name-over-thirty.json");
    let mut a = template_args("tr-sortedmulti-a", "coldcard-edge", "@0", "2", &abc());
    a.extend([
        "--wallet-name".into(),
        "Edge vault".into(),
        "--out".into(),
        p.to_str().unwrap().into(),
    ]);
    let o = run_owned(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(!o.stderr.contains(".txt and .json"), "{}", o.stderr);
    assert!(!o.stderr.contains("first dot"), "{}", o.stderr);
}

#[test]
fn coldcard_edge_output_suffix_is_case_insensitive() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("vault.TXT");
    let mut a = template_args("tr-sortedmulti-a", "coldcard-edge", "@0", "2", &abc());
    a.extend(["--out".into(), p.to_str().unwrap().into()]);
    let o = run_owned(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(!o.stderr.contains(".txt and .json"), "{}", o.stderr);
}

#[test]
fn coldcard_edge_failed_write_prints_no_success_warning() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("missing-dir").join("vault.txt");
    let mut a = template_args("tr-sortedmulti-a", "coldcard-edge", "@0", "2", &abc());
    a.extend(["--out".into(), p.to_str().unwrap().into()]);
    let o = run_owned(&a);
    assert_ne!(o.code, 0);
    assert!(o.stderr.contains("--out"), "{}", o.stderr);
    assert!(
        !o.stderr.contains("experimental Edge firmware"),
        "no success warning after a failed write: {}",
        o.stderr
    );
}
