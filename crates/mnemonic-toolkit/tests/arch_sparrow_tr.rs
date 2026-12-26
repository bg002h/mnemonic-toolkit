//! architect-tk-sparrow-taproot-1130: `--format sparrow` refuses a taproot
//! script path (taproot multisig, NUMS or cosigner internal key, or any other
//! tap-script policy) on export-wallet and restore; single-signature taproot
//! stays allowed. Sparrow 2.5.7 / drongo aa75a9b8: ScriptType.java:1217-1218
//! (P2TR allows SINGLE_HD, SINGLE_SP only), Wallet.java:2327-2328 (checkWallet),
//! OutputDescriptor.java:562-565 (no taproot script-path descriptors).

use assert_cmd::Command;
use serde_json::Value;

const REFUSAL: &str = "error: --format sparrow cannot hold this wallet: Sparrow imports taproot (P2TR) only as a single-signature key-path wallet, and this wallet has a taproot script path (taproot multisig or another tap-script policy). Use --format bitcoin-core or --format descriptor for a watch-only import.\n";

const A: &str = "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX";
const B: &str = "xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6";
const C: &str = "xpub6Buxw9MmbkJr4iAw8SACNci2hQNuPCMwt9P7HkK62ZQAW9UcJaQ2bc6ARD892TToQQ9Rp6AHujHxBLXqAsvn5fRnLfnhKSRfz8qtaoyKUYx";
const K0: &str = "[73c5da0a/87'/0'/0']xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM/<0;1>/*";
const K1: &str = "[b8688df1/87'/0'/0']xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9/<0;1>/*";
const K2: &str = "[28645006/87'/0'/0']xpub6DB7HNqw6CZojxN85NuFTPWZhi2FagSnexPS1rv3nYQhngkmdHgb7iebYvTFmFKKDA3ozf5yezDsCH6cXAw3WZijviSZtZC2hjHn2uazz4z/<0;1>/*";
const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[String], stdin: &str) -> Out {
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .write_stdin(stdin)
        .output()
        .unwrap();
    Out {
        code: o.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&o.stdout).into(),
        stderr: String::from_utf8_lossy(&o.stderr).into(),
    }
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

fn export_tr(scheme: &str, ik: &str, fmt: &str, threshold: bool) -> Vec<String> {
    let mut a = s(&["export-wallet", "--format", fmt, "--scheme", scheme]);
    if threshold {
        a.extend(s(&["--threshold", "2"]));
    }
    a.extend(s(&[
        "--multisig-path-family",
        "bip87",
        "--network",
        "mainnet",
        "--taproot-internal-key",
        ik,
    ]));
    for (i, (x, p, f)) in [
        (A, "m/48'/0'/0'/2'", "b8688df1"),
        (B, "m/48'/0'/0'/2'", "28645006"),
        (C, "m/87'/0'/0'", "5436d724"),
    ]
    .iter()
    .enumerate()
    {
        a.extend([
            "--slot".into(),
            format!("@{i}.xpub={x}"),
            "--slot".into(),
            format!("@{i}.path={p}"),
            "--slot".into(),
            format!("@{i}.fingerprint={f}"),
        ]);
    }
    a.extend(s(&["--out", "-"]));
    a
}

fn assert_refused(label: &str, o: &Out) {
    assert_eq!(
        o.code, 2,
        "{label}: exit; stdout={} stderr={}",
        o.stdout, o.stderr
    );
    assert!(
        o.stdout.is_empty(),
        "{label}: no file on stdout: {}",
        o.stdout
    );
    assert_eq!(o.stderr, REFUSAL, "{label}: stderr");
}

fn md1_args(desc: &str) -> Vec<String> {
    let o = run(
        &s(&[
            "bundle",
            "--descriptor",
            desc,
            "--network",
            "mainnet",
            "--json",
        ]),
        "",
    );
    assert_eq!(o.code, 0, "bundle {desc}: {}", o.stderr);
    let v: Value = serde_json::from_str(&o.stdout).unwrap();
    let mut a = s(&["restore", "--network", "mainnet"]);
    for c in v["md1"].as_array().unwrap() {
        a.push("--md1".into());
        a.push(c.as_str().unwrap().into());
    }
    a
}

#[test]
fn arch_sp_export_tr_multi_a_nums_refused() {
    assert_refused(
        "nums",
        &run(&export_tr("tr-multi-a", "nums", "sparrow", true), ""),
    );
}

#[test]
fn arch_sp_export_tr_sortedmulti_a_cosigner_ik_refused() {
    assert_refused(
        "@0",
        &run(&export_tr("tr-sortedmulti-a", "@0", "sparrow", true), ""),
    );
}

#[test]
fn arch_sp_export_without_threshold_is_asked_for_it_as_in_every_format() {
    // Ruled 2026-12-25: a missing K is refused the same way in all formats.
    let o = run(&export_tr("tr-multi-a", "nums", "sparrow", false), "");
    assert_eq!((o.code, o.stdout.as_str()), (2, ""), "{}", o.stderr);
    assert_eq!(
        o.stderr,
        "error: --threshold required for multisig template 'tr-multi-a'\n"
    );
}

#[test]
fn arch_sp_export_descriptor_tr_multi_a_refused() {
    let d = format!("tr({NUMS},multi_a(2,{K0},{K1},{K2}))");
    assert_refused(
        "descriptor",
        &run(
            &s(&[
                "export-wallet",
                "--format",
                "sparrow",
                "--descriptor",
                &d,
                "--network",
                "mainnet",
                "--out",
                "-",
            ]),
            "",
        ),
    );
}

#[test]
fn arch_sp_export_bip86_single_sig_stays_allowed() {
    let o = run(&s(&["export-wallet", "--format", "sparrow", "--scheme", "bip86", "--network", "mainnet", "--slot", "@0.xpub=xpub6CAYwo2AfKJy1cdFGBAgLvCrZULhEkZ9C9s4GGXwXzHvNPguMWBcVrGEDjP2ZJdX92gVWLeLrNVVmipTrKqrwMy2eT282xKEyHMbPDrcD9e", "--slot", "@0.fingerprint=5436d724", "--out", "-"]), "");
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v: Value = serde_json::from_str(&o.stdout).unwrap();
    assert_eq!(
        (v["policyType"].as_str(), v["scriptType"].as_str()),
        (Some("SINGLE"), Some("P2TR"))
    );
}

#[test]
fn arch_sp_remedy_formats_work_for_tr_multi_a() {
    for f in ["bitcoin-core", "descriptor"] {
        let o = run(&export_tr("tr-multi-a", "nums", f, true), "");
        assert_eq!(o.code, 0, "{f}: {}", o.stderr);
        assert!(o.stdout.contains("multi_a(2,"), "{f}: {}", o.stdout);
    }
}

#[test]
fn arch_sp_restore_taproot_cards_refused() {
    for (label, d) in [
        (
            "nums multi_a",
            format!("tr({NUMS},multi_a(2,{K0},{K1},{K2}))"),
        ),
        (
            "nums sortedmulti_a",
            format!("tr({NUMS},sortedmulti_a(2,{K0},{K1},{K2}))"),
        ),
        (
            "cosigner ik",
            format!("tr({K0},sortedmulti_a(2,{K1},{K2}))"),
        ),
        (
            "general multi_a leaf",
            format!("tr({NUMS},{{multi_a(2,{K0},{K1}),pk({K2})}})"),
        ),
        (
            "general pk leaves",
            format!("tr({NUMS},{{pk({K0}),pk({K1})}})"),
        ),
    ] {
        let mut a = md1_args(&d);
        a.extend(s(&["--format", "sparrow"]));
        assert_refused(label, &run(&a, ""));
    }
}

#[test]
fn arch_sp_restore_refuses_before_reading_the_seed() {
    let mut a = md1_args(&format!("tr({NUMS},multi_a(2,{K0},{K1},{K2}))"));
    a.extend(s(&["--from", "phrase=-", "--format", "sparrow"]));
    assert_refused("seed on stdin, empty", &run(&a, ""));
}

#[test]
fn arch_sp_restore_remedy_formats_work() {
    for f in ["bitcoin-core", "descriptor"] {
        let mut a = md1_args(&format!("tr({NUMS},multi_a(2,{K0},{K1},{K2}))"));
        a.extend(s(&["--format", f]));
        let o = run(&a, "");
        assert_eq!(o.code, 0, "{f}: {}", o.stderr);
        assert!(o.stdout.contains("multi_a(2,"), "{f}: {}", o.stdout);
    }
}

#[test]
fn arch_sp_restore_bip86_single_sig_stays_allowed() {
    let o = Command::cargo_bin("mnemonic").unwrap()
        .env("ARCH_SP_SEED", "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about")
        .args(["restore", "--from", "phrase=@env:ARCH_SP_SEED", "--scheme", "bip86", "--format", "sparrow", "--network", "signet"])
        .output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(
        (v["policyType"].as_str(), v["scriptType"].as_str()),
        (Some("SINGLE"), Some("P2TR"))
    );
}

#[test]
fn arch_sp_other_taproot_multisig_remedies_do_not_name_sparrow() {
    for f in ["coldcard", "jade", "electrum", "green", "bsms"] {
        let o = run(&export_tr("tr-multi-a", "nums", f, true), "");
        assert_eq!(o.code, 2, "{f} refuses tr-multi-a");
        if f == "green" {
            assert_eq!(o.stderr, "error: --format green does not support multisig — Blockstream Green's multisig setup is server-mediated (Green Multisig Shield) and not a file-import surface (tracked by FOLLOWUPS green-native-multisig-pending-server-support). Use --format bitcoin-core or --format descriptor for taproot multisig watch-only (Sparrow cannot import taproot multisig).\n");
        }
        assert!(!o.stderr.contains("--format sparrow"), "{f}: {}", o.stderr);
        assert!(
            o.stderr.contains("--format descriptor"),
            "{f}: {}",
            o.stderr
        );
    }
}

#[test]
fn arch_sp_restore_stdin_conflict_is_still_usage() {
    for pp in [&["--passphrase-stdin"][..], &["--passphrase", "-"][..]] {
        let mut a = md1_args(&format!("tr({NUMS},multi_a(2,{K0},{K1},{K2}))"));
        a.extend(s(&["--from", "phrase=-"]));
        a.extend(s(pp));
        a.extend(s(&["--format", "sparrow"]));
        let o = run(&a, "");
        assert_eq!(o.code, 64, "{pp:?}: {}", o.stderr);
        assert!(o.stdout.is_empty());
        assert!(
            o.stderr.ends_with(
                "cannot coexist with --from <node>=- (a single stdin cannot serve both)\n"
            ),
            "{pp:?}: {}",
            o.stderr
        );
    }
}
