//! `export-wallet` origin warnings (every format but `coldcard-edge`):
//! `design/FIX_tk_export_1130.md` section 6 rows R1-R22 and G1-G6. Each R row
//! asserts exit 0, a stdout with no `warning:` in it, and stderr's lines equal
//! to the list the FIX document gives (watch-only note first on the stdout
//! branch, then the warnings in rule 2.2 item 7's order).
//!
//! Fixture keys are the public watch-only BIP-48/87 test xpubs of
//! `export_wallet_coldcard_edge.rs`; no seed is used.

use assert_cmd::Command;

const A: &str = "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX";
const B: &str = "xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6";
const C: &str = "xpub6Buxw9MmbkJr4iAw8SACNci2hQNuPCMwt9P7HkK62ZQAW9UcJaQ2bc6ARD892TToQQ9Rp6AHujHxBLXqAsvn5fRnLfnhKSRfz8qtaoyKUYx";
const M: &str = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";
const G: &str = "0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const GX: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
const XG: &str = "xpub661MyMwAqRbcEcVW3ed6UZE1cmFoVFxq4jLanmwzXi4WwKjMzhUQ3LLPd6wdxM5sgXS2y7LwWfHxJgfxHgXcEtXpzdetkzZVzqLM6NR7L6K";
const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

const WO: &str = "note: stdout is watch-only — public keys only, cannot spend";
const SCHEME_S: [&str; 4] = ["--multisig-path-family", "bip48", "--threshold", "2"];

fn ka() -> String {
    format!("[b8688df1/48'/0'/0'/2']{A}/<0;1>/*")
}
fn kb() -> String {
    format!("[28645006/48'/0'/0'/2']{B}/<0;1>/*")
}
fn kc() -> String {
    format!("[5436d724/87'/0'/0']{C}/<0;1>/*")
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Out {
    /// Without the word over a taproot internal key and the note over a
    /// descriptor that nobody signed, which have their own tests.
    fn lines(&self) -> Vec<&str> {
        let own = |l: &&str| {
            !l.contains("alone can spend, whatever the threshold")
                && !l.starts_with("note: nothing in this descriptor proves who made it")
        };
        self.stderr.lines().filter(own).collect()
    }
}

fn run(args: &[&str]) -> Out {
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .output()
        .expect("spawn mnemonic");
    Out {
        code: o.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

fn export(format: &str, rest: &[&str]) -> Out {
    let mut a = vec!["export-wallet", "--format", format];
    a.extend_from_slice(rest);
    run(&a)
}

fn desc(format: &str, d: &str) -> Out {
    export(format, &["--descriptor", d])
}

fn assert_warns(o: &Out, warnings: &[String]) {
    assert_eq!(o.code, 0, "stderr: {}", o.stderr);
    assert!(!o.stdout.is_empty());
    assert!(!o.stdout.contains("warning:"), "stdout: {}", o.stdout);
    let mut want: Vec<&str> = vec![WO];
    want.extend(warnings.iter().map(String::as_str));
    assert_eq!(o.lines(), want, "stderr: {}", o.stderr);
}

fn assert_clean(o: &Out) {
    assert_warns(o, &[]);
}

// --- the texts of FIX 2.1 -------------------------------------------------

const ZERO_HEAD: &str = "has master fingerprint 00000000; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real master fingerprint";
const ZERO_TAIL: &str = "(the signer holding the key shows it as its master fingerprint or XFP).";

fn w_zero_scheme(label: &str, n: usize) -> String {
    format!("warning: key {label} {ZERO_HEAD} with `--slot @{n}.fingerprint=` {ZERO_TAIL}")
}
fn w_zero_desc(label: &str) -> String {
    format!(
        "warning: key {label} {ZERO_HEAD} in its [fingerprint/path] in the descriptor {ZERO_TAIL}"
    )
}
fn w_zero_import(label: &str) -> String {
    format!(
        "warning: key {label} {ZERO_HEAD} in its [fingerprint/path] in the imported wallet {ZERO_TAIL}"
    )
}
fn w_depth_head(label: &str, steps: usize, depth: usize) -> String {
    let unit = if steps == 1 { "step" } else { "steps" };
    format!("warning: key {label} has an origin path of {steps} {unit} but its xpub is at depth {depth}; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real path ({depth} {} ", if depth == 1 { "step)" } else { "steps)" })
}
fn w_depth_scheme(label: &str, steps: usize, depth: usize, n: usize) -> String {
    format!(
        "{}with `--slot @{n}.path=m/...`.",
        w_depth_head(label, steps, depth)
    )
}
fn w_depth_desc(label: &str, steps: usize, depth: usize) -> String {
    format!(
        "{}in its [fingerprint/path] in the descriptor.",
        w_depth_head(label, steps, depth)
    )
}
fn w_dup(a: &str, b: &str) -> String {
    format!("warning: the keys {a} and {b} use the same public key, so whoever holds it fills both places (if both positions are in one multisig they count toward that threshold), and a signer may refuse this wallet. Give each cosigner its own key.")
}
fn w_dup_internal(a: &str, b: &str) -> String {
    format!("warning: the internal key {a} and the leaf key {b} use the same public key; a signer may refuse this wallet. Give each cosigner its own key.")
}

// --- scheme call builders -------------------------------------------------

/// R1's slots: @0 = A (fp, m/48'/0'/0'/2'), @1 = B (no fingerprint), @2 = C (fp, m/87'/0'/0').
fn r1_slots() -> Vec<String> {
    [
        format!("@0.xpub={A}"),
        "@0.fingerprint=b8688df1".into(),
        "@0.path=m/48'/0'/0'/2'".into(),
        format!("@1.xpub={B}"),
        "@1.path=m/48'/0'/0'/2'".into(),
        format!("@2.xpub={C}"),
        "@2.fingerprint=5436d724".into(),
        "@2.path=m/87'/0'/0'".into(),
    ]
    .to_vec()
}

fn scheme_call(format: &str, scheme: &str, slots: &[String], extra: &[&str]) -> Out {
    let mut a: Vec<&str> = vec!["export-wallet", "--format", format, "--scheme", scheme];
    a.extend_from_slice(&SCHEME_S);
    a.extend_from_slice(extra);
    for s in slots {
        a.push("--slot");
        a.push(s);
    }
    run(&a)
}

fn r10_call(format: &str) -> Out {
    let xs = format!("@0.xpub={C}");
    run(&[
        "export-wallet",
        "--format",
        format,
        "--scheme",
        "bip84",
        "--slot",
        &xs,
        "--slot",
        "@0.path=m/84'/0'/0'",
    ])
}

fn r2_descriptor() -> String {
    format!(
        "wsh(sortedmulti(2,{},[00000000/48'/0'/0'/2']{B}/<0;1>/*,{}))",
        ka(),
        kc()
    )
}

/// R3: `import-wallet --format descriptor --blob r3.desc --json` of R2's descriptor.
fn r3_json(dir: &std::path::Path) -> String {
    let d = desc("descriptor", &r2_descriptor());
    assert_eq!(d.code, 0);
    let blob = dir.join("r3.desc");
    std::fs::write(&blob, &d.stdout).unwrap();
    let imp = run(&[
        "import-wallet",
        "--format",
        "descriptor",
        "--blob",
        blob.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(imp.code, 0, "{}", imp.stderr);
    let json = dir.join("r3.json");
    std::fs::write(&json, &imp.stdout).unwrap();
    json.to_str().unwrap().to_string()
}

// --- R rows ---------------------------------------------------------------

#[test]
fn origin_warn_zero_fp_scheme_descriptor() {
    let o = scheme_call("descriptor", "wsh-sortedmulti", &r1_slots(), &[]);
    assert_warns(&o, &[w_zero_scheme("[00000000/48'/0'/0'/2'] (@1)", 1)]);
}

#[test]
fn origin_warn_zero_fp_descriptor_bitcoin_core() {
    let o = desc("bitcoin-core", &r2_descriptor());
    assert_warns(&o, &[w_zero_desc("[00000000/48'/0'/0'/2']")]);
}

#[test]
fn origin_warn_zero_fp_from_import_json() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let json = r3_json(dir);
    let o = export("bitcoin-core", &["--from-import-json", &json]);
    assert_warns(&o, &[w_zero_import("[00000000/48'/0'/0'/2']")]);
}

#[test]
fn origin_warn_depth_scheme_coldcard_multisig() {
    let mut slots = r1_slots();
    slots[2] = "@0.path=m/87'/0'/0'".into();
    slots.insert(3, "@1.fingerprint=28645006".into());
    let o = scheme_call("coldcard-multisig", "wsh-sortedmulti", &slots, &[]);
    assert_warns(&o, &[w_depth_scheme("[b8688df1/87'/0'/0'] (@0)", 3, 4, 0)]);
}

#[test]
fn origin_warn_depth_empty_path() {
    let d = format!(
        "wsh(sortedmulti(2,{},{},[5436d724]{C}/<0;1>/*))",
        ka(),
        kb()
    );
    let o = desc("descriptor", &d);
    assert_warns(&o, &[w_depth_desc("[5436d724]", 0, 3)]);
}

#[test]
fn origin_warn_depth_long_path_bsms() {
    let d = format!(
        "wsh(sortedmulti(2,{},{},[5436d724/87'/0'/0'/0']{C}/<0;1>/*))",
        ka(),
        kb()
    );
    let o = desc("bsms", &d);
    assert_warns(&o, &[w_depth_desc("[5436d724/87'/0'/0'/0']", 4, 3)]);
}

#[test]
fn origin_warn_dup_two_fingerprints() {
    let d = format!(
        "wsh(sortedmulti(2,{},{},[11111111/48'/0'/0'/2']{B}/<0;1>/*))",
        ka(),
        kb()
    );
    let o = desc("bitcoin-core", &d);
    assert_warns(
        &o,
        &[w_dup("[28645006/48'/0'/0'/2']", "[11111111/48'/0'/0'/2']")],
    );
}

#[test]
fn origin_warn_dup_scheme_jade() {
    let slots: Vec<String> = [
        format!("@0.xpub={A}"),
        "@0.fingerprint=b8688df1".into(),
        "@0.path=m/48'/0'/0'/2'".into(),
        format!("@1.xpub={B}"),
        "@1.fingerprint=28645006".into(),
        "@1.path=m/48'/0'/0'/2'".into(),
        format!("@2.xpub={B}"),
        "@2.fingerprint=11111111".into(),
        "@2.path=m/48'/0'/0'/2'".into(),
    ]
    .to_vec();
    let o = scheme_call("jade", "wsh-sortedmulti", &slots, &[]);
    assert_warns(
        &o,
        &[w_dup(
            "[28645006/48'/0'/0'/2'] (@1)",
            "[11111111/48'/0'/0'/2'] (@2)",
        )],
    );
}

fn r9_descriptor() -> String {
    format!("tr({},sortedmulti_a(1,{},{}))", ka(), ka(), kb())
}

#[test]
fn origin_warn_dup_internal_key_in_leaf() {
    let o = desc("descriptor", &r9_descriptor());
    assert_warns(
        &o,
        &[w_dup_internal(
            "[b8688df1/48'/0'/0'/2']",
            "[b8688df1/48'/0'/0'/2']",
        )],
    );
}

#[test]
fn origin_warn_zero_fp_single_sig_sparrow() {
    let o = r10_call("sparrow");
    assert_warns(&o, &[w_zero_scheme("[00000000/84'/0'/0'] (@0)", 0)]);
}

#[test]
fn origin_warn_order_depth_zero_dup() {
    let d = format!(
        "wsh(sortedmulti(2,[b8688df1/87'/0'/0']{A}/<0;1>/*,[00000000/48'/0'/0'/2']{B}/<0;1>/*,[11111111/48'/0'/0'/2']{B}/<0;1>/*))"
    );
    let o = desc("descriptor", &d);
    assert_warns(
        &o,
        &[
            w_depth_desc("[b8688df1/87'/0'/0']", 3, 4),
            w_zero_desc("[00000000/48'/0'/0'/2']"),
            w_dup("[00000000/48'/0'/0'/2']", "[11111111/48'/0'/0'/2']"),
        ],
    );
}

#[test]
fn origin_warn_output_file() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let file = dir.join("r12.txt");
    let d = r2_descriptor();
    let o = export(
        "descriptor",
        &["--descriptor", &d, "--out", file.to_str().unwrap()],
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.is_empty());
    assert_eq!(o.lines(), vec![w_zero_desc("[00000000/48'/0'/0'/2']")]);
    let r2 = desc("descriptor", &d);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), r2.stdout);
}

#[test]
fn origin_warn_one_step_singular() {
    let d = format!(
        "wsh(sortedmulti(2,{},[28645006/48']{B}/<0;1>/*,{}))",
        ka(),
        kc()
    );
    let o = desc("descriptor", &d);
    assert_warns(&o, &[w_depth_desc("[28645006/48']", 1, 4)]);
}

#[test]
fn origin_warn_every_format_but_edge() {
    let zero_prefix = "warning: key [00000000/48'";
    let want = w_zero_scheme("[00000000/48'/0'/0'/2'] (@1)", 1);
    for f in [
        "descriptor",
        "bitcoin-core",
        "bitcoin-core-addresses",
        "bip388",
        "coldcard",
        "coldcard-multisig",
        "jade",
        "sparrow",
        "electrum",
        "bsms",
        "specter",
    ] {
        let extra: &[&str] = if f == "specter" {
            &["--wallet-name", "w"]
        } else {
            &[]
        };
        let o = scheme_call(f, "wsh-sortedmulti", &r1_slots(), extra);
        assert_eq!(o.code, 0, "{f}: {}", o.stderr);
        let n = o
            .lines()
            .iter()
            .filter(|l| l.starts_with(zero_prefix))
            .count();
        assert_eq!(n, 1, "{f}: {}", o.stderr);
        assert!(o.lines().contains(&want.as_str()), "{f}: {}", o.stderr);
        assert_eq!(o.lines().len(), 2, "{f}: {}", o.stderr);
    }
    // green refuses multisig: R10's single-sig call.
    let o = r10_call("green");
    assert_eq!(o.code, 0, "green: {}", o.stderr);
    let want = w_zero_scheme("[00000000/84'/0'/0'] (@0)", 0);
    assert_eq!(
        o.lines().iter().filter(|l| **l == want).count(),
        1,
        "green: {}",
        o.stderr
    );
}

#[test]
fn origin_warn_dup_overlapping_multipath() {
    let d = format!(
        "wsh(or_d(pk({}),and_v(v:pk([b8688df1/48'/0'/0'/2']{A}/<1;2>/*),older(1000))))",
        ka()
    );
    let o = desc("descriptor", &d);
    assert_warns(
        &o,
        &[w_dup("[b8688df1/48'/0'/0'/2']", "[b8688df1/48'/0'/0'/2']")],
    );
}

#[test]
fn origin_warn_dup_single_hex_keys() {
    let d = format!("wsh(sortedmulti(2,{G},{G},{}))", kb());
    let o = desc("descriptor", &d);
    assert_warns(&o, &[w_dup(G, G)]);
}

#[test]
fn origin_warn_zero_fp_single_key_descriptor() {
    let d = format!(
        "wsh(sortedmulti(2,[00000000/48'/0'/0'/2'/0/0]{G},{},{}))",
        ka(),
        kb()
    );
    let o = desc("descriptor", &d);
    assert_warns(&o, &[w_zero_desc("[00000000/48'/0'/0'/2'/0/0]")]);
}

#[test]
fn origin_warn_zero_fp_import_arm_remedy() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let json = r3_json(dir);
    let o = export("bitcoin-core", &["--from-import-json", &json]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let l = o.lines();
    assert_eq!(l.len(), 2, "{}", o.stderr);
    assert!(
        l[1].ends_with("Supply the key's real master fingerprint in its [fingerprint/path] in the imported wallet (the signer holding the key shows it as its master fingerprint or XFP)."),
        "{}",
        l[1]
    );
}

#[test]
fn origin_warn_dup_internal_key_text() {
    let o = desc("descriptor", &r9_descriptor());
    assert_eq!(o.code, 0);
    assert_eq!(
        o.lines()[1],
        "warning: the internal key [b8688df1/48'/0'/0'/2'] and the leaf key [b8688df1/48'/0'/0'/2'] use the same public key; a signer may refuse this wallet. Give each cosigner its own key."
    );
}

#[test]
fn origin_warn_dup_hex_and_bare_xpub() {
    let d = format!("wsh(sortedmulti(2,{G},{XG},{}))", kb());
    let o = desc("descriptor", &d);
    assert_warns(&o, &[w_dup(G, XG)]);
}

#[test]
fn origin_warn_dup_tr_two_spellings() {
    let d = format!("tr({NUMS},multi_a(2,{G},{GX},{}))", kb());
    let o = desc("descriptor", &d);
    assert_warns(&o, &[w_dup(G, GX)]);
}

// --- guards (pass before and after) ---------------------------------------

#[test]
fn origin_warn_guard_clean() {
    let d = format!("wsh(sortedmulti(2,{},{},{}))", ka(), kb(), kc());
    assert_clean(&desc("descriptor", &d));
}

#[test]
fn origin_warn_guard_coldcard_edge_refuses() {
    let d = format!(
        "tr({},sortedmulti_a(2,[00000000/48'/0'/0'/2']{B}/<0;1>/*,{}))",
        ka(),
        kc()
    );
    let o = desc("coldcard-edge", &d);
    assert_eq!(o.code, 2, "{}", o.stderr);
    assert!(o.stdout.is_empty());
    assert_eq!(
        o.lines(),
        vec!["error: --format coldcard-edge: key [00000000/48'/0'/0'/2'] has master fingerprint 00000000 (an omitted --slot @N.fingerprint= is rendered as 00000000); supply each key's real master fingerprint"]
    );
}

#[test]
fn origin_warn_guard_bip388_dup_refuses() {
    let d = format!(
        "wsh(sortedmulti(2,{},{},[11111111/48'/0'/0'/2']{B}/<0;1>/*))",
        ka(),
        kb()
    );
    let o = desc("bip388", &d);
    assert_eq!(o.code, 2, "{}", o.stderr);
    assert!(o.stdout.is_empty());
    assert_eq!(
        o.lines(),
        vec![format!("error: --format bip388 cannot express a wallet that uses one public key more than once (keys_info @1 and @2: {B}): a BIP-388 wallet policy requires pairwise distinct keys; use --format descriptor or --format bitcoin-core for this wallet")]
    );
}

#[test]
fn origin_warn_guard_depth0_master() {
    let d = format!("wsh(sortedmulti(1,[3442193e]{M}/<0;1>/*,{}))", kb());
    assert_clean(&desc("descriptor", &d));
}

#[test]
fn origin_warn_guard_two_suffixes() {
    let d = format!(
        "wsh(or_d(pk({}),and_v(v:pk([b8688df1/48'/0'/0'/2']{A}/<2;3>/*),older(1000))))",
        ka()
    );
    assert_clean(&desc("descriptor", &d));
}

#[test]
fn origin_warn_guard_hex_and_derived_xpub() {
    let d = format!("wsh(sortedmulti(2,{G},{XG}/0/*,{}))", kb());
    assert_clean(&desc("descriptor", &d));
}

#[test]
fn origin_warn_parent_child_same_wildcard() {
    use bitcoin::bip32::{ChildNumber, Xpub};
    let parent = A.parse::<Xpub>().unwrap();
    let child = parent
        .derive_pub(
            &bitcoin::secp256k1::Secp256k1::verification_only(),
            &[ChildNumber::from_normal_idx(0).unwrap()],
        )
        .unwrap();
    let d = format!(
        "wsh(sortedmulti(2,[11111111/48'/0'/0'/2']{A}/0/*,[22222222/48'/0'/0'/2'/0]{child}/*))"
    );
    assert_warns(
        &desc("descriptor", &d),
        &[w_dup(
            "[11111111/48'/0'/0'/2']",
            "[22222222/48'/0'/0'/2'/0]",
        )],
    );
}

#[test]
fn origin_warn_zero_fp_policy_json() {
    let policy = |second: &str| {
        format!(
            r#"{{"name":"test-vault","description_template":"wsh(sortedmulti(2,@0/**,@1/**))","keys_info":["[00000000/48'/0'/0'/2']{A}","[11111111/48'/0'/0'/2']{second}"]}}"#
        )
    };
    let zero = "[00000000/48'/0'/0'/2']";
    assert_warns(&desc("descriptor", &policy(B)), &[w_zero_desc(zero)]);
    assert_warns(
        &desc("descriptor", &policy(A)),
        &[w_zero_desc(zero), w_dup(zero, "[11111111/48'/0'/0'/2']")],
    );
}

#[test]
fn origin_warn_dup_tr_odd_key_and_xonly() {
    let odd = format!("03{GX}");
    let d = format!("tr({NUMS},multi_a(2,{odd},{GX},{}))", kb());
    assert_warns(&desc("descriptor", &d), &[w_dup(&odd, GX)]);
}

#[test]
fn origin_warn_dup_across_leaves_does_not_claim_one_threshold() {
    let d = format!(
        "tr({NUMS},{{multi_a(2,{},{}),pk([11111111/48'/0'/0'/2']{B}/<0;1>/*)}})",
        ka(),
        kb()
    );
    let o = desc("bitcoin-core", &d);
    assert_warns(
        &o,
        &[w_dup("[28645006/48'/0'/0'/2']", "[11111111/48'/0'/0'/2']")],
    );
}
