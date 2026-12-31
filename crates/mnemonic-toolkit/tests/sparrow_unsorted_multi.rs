//! FIX_tk_sparrow_unsorted_multi: `--format sparrow` refuses an unsorted
//! multisig (export-wallet and restore); the template formats refuse a
//! non-standard `--from-import-json` use-site; `import-wallet --format sparrow`
//! reads an unsorted `multi(...)` file as `sortedmulti(...)` and warns.
//! Signet data only (BIP-39 test phrases' tpubs at m/48'/1'/0'/2').

use assert_cmd::Command;
use serde_json::Value;
use std::path::PathBuf;

const X0: &str = "tpubDFH9dgzveyD8zTbPUFuLrGmCydNvxehyNdUXKJAQN8x4aZ4j6UZqGfnqFrD4NqyaTVGKbvEW54tsvPTK2UoSbCC1PJY8iCNiwTL3RWZEheQ";
const X1: &str = "tpubDEfobrrtptRTbKf4gysDhoabneABDTAcdj3Vbn4XwPsLE2pmqpizSPRG6zHsbAMuiSgWmWPsYCLHTKTPpyrGJ5rAoTpKoQNZcxodiPf2tSJ";
const X2: &str = "tpubDEwqCvJxKwKWX9xvRe48uofWJn1Y89Jn8UeH1Efrjb1UEVjUDy3URYTiqWaVCW7WdvHrL8XrSihHEhTwv5H3VDJoakjuCHiAnr6xcF2Xm4s";
const X84: &str = "tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M";
const F: [&str; 3] = ["73c5da0a", "b8688df1", "28645006"];
const XS: [&str; 3] = [X0, X1, X2];
const NOTE: &str = "note: stdout is watch-only \u{2014} public keys only, cannot spend\n";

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

fn u1(format: &str) -> String {
    format!("error: --format {format} cannot faithfully export an UNSORTED multisig: the {format} multisig file format is BIP-67 sortedmulti-only and would silently reorder the keys, changing the witnessScript and every address. Use --format descriptor or --format bitcoin-core (which preserve literal multi(...) key order) with a wallet that keeps that order, such as Bitcoin Core; Sparrow sorts multisig keys on every import, a descriptor too. Do not change the script to sortedmulti when restoring an existing wallet.\n")
}

fn u4(format: &str) -> String {
    format!("error: --from-import-json: --format {format} derives every address at <0;1>/* (receive 0, change 1), and this envelope's descriptor uses another use-site path, so the file would watch other addresses. Use --format descriptor for a watch-only import.\n")
}

const U2: &str = "error: --format green does not support multisig \u{2014} Blockstream Green's multisig setup is server-mediated (Green Multisig Shield) and not a file-import surface (tracked by FOLLOWUPS green-native-multisig-pending-server-support). Use --format bitcoin-core or --format descriptor for unsorted multisig watch-only (Sparrow sorts multisig keys).\n";
const U3: &str = "error: --format green does not support multisig \u{2014} Blockstream Green's multisig setup is server-mediated (Green Multisig Shield) and not a file-import surface (tracked by FOLLOWUPS green-native-multisig-pending-server-support). Use --format bitcoin-core or --format descriptor for multisig watch-only.\n";
const GREEN_SORTED_TAIL: &str =
    "Use --format bitcoin-core (descriptor) or --format sparrow for multisig watch-only.\n";

fn w1(file: &str, sorted: &str) -> String {
    format!("warning: import-wallet: sparrow: the file's script is {file}, but Sparrow sorts multisig keys (BIP-67), so it is read as {sorted}, the script Sparrow watched; coins may also be on the unsorted {file} script. To check the original unsorted descriptor separately, use import-wallet --format descriptor --blob - with that descriptor, preserving key order.\n")
}

const BAD_MULTI: &str = "error: import-wallet: sparrow: parse error: expected a plain multisig matching scriptType and using every keystore exactly once. For a custom policy, use the original descriptor with --format descriptor.\n";

fn export_scheme(fmt: &str, scheme: &str, threshold: bool) -> Vec<String> {
    let mut a = s(&["export-wallet", "--format", fmt, "--scheme", scheme]);
    if threshold {
        a.extend(s(&["--threshold", "2"]));
    }
    a.extend(s(&[
        "--multisig-path-family",
        "bip48",
        "--network",
        "signet",
    ]));
    for i in 0..3 {
        a.extend([
            "--slot".into(),
            format!("@{i}.xpub={}", XS[i]),
            "--slot".into(),
            format!("@{i}.fingerprint={}", F[i]),
            "--slot".into(),
            format!("@{i}.path=m/48'/1'/0'/2'"),
        ]);
    }
    a.extend(s(&["--out", "-"]));
    a
}

/// `K(u)`: the three keys, each followed by `/u`.
fn k(u: &str) -> String {
    (0..3)
        .map(|i| format!("[{}/48'/1'/0'/2']{}/{u}", F[i], XS[i]))
        .collect::<Vec<_>>()
        .join(",")
}

fn assert_refused(label: &str, o: &Out, code: i32, stderr: &str) {
    assert_eq!(
        o.code, code,
        "{label}: exit; stdout={} stderr={}",
        o.stdout, o.stderr
    );
    assert!(o.stdout.is_empty(), "{label}: stdout: {}", o.stdout);
    assert_eq!(o.stderr, stderr, "{label}: stderr");
}

fn md1_args(scheme: &str) -> Vec<String> {
    let phrases = [
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
        "legal winner thank year wave sausage worth useful legal winner thank yellow",
        "letter advice cage absurd amount doctor acoustic avoid letter advice cage above",
    ];
    let mut a = s(&[
        "--allow-argv-secret",
        "bundle",
        "--scheme",
        scheme,
        "--threshold",
        "2",
        "--multisig-path-family",
        "bip48",
        "--network",
        "signet",
    ]);
    for (i, p) in phrases.iter().enumerate() {
        a.extend(["--slot".into(), format!("@{i}.phrase={p}")]);
    }
    a.extend(s(&["--json", "--no-engraving-card"]));
    let o = run(&a, "");
    assert_eq!(o.code, 0, "bundle {scheme}: {}", o.stderr);
    let v: Value = serde_json::from_str(&o.stdout).unwrap();
    let mut r = s(&["restore", "--network", "signet"]);
    for c in v["md1"].as_array().unwrap() {
        r.push("--md1".into());
        r.push(c.as_str().unwrap().into());
    }
    r
}

fn restore(scheme: &str, fmt: &str, extra: &[&str], stdin: &str) -> Out {
    let mut a = md1_args(scheme);
    a.extend(s(&["--format", fmt]));
    a.extend(s(extra));
    run(&a, stdin)
}

/// Import a descriptor to an envelope file; returns the tempfile.
fn envelope(desc: &str) -> tempfile::NamedTempFile {
    let o = run(
        &s(&[
            "import-wallet",
            "--network",
            "signet",
            "--format",
            "descriptor",
            "--json",
            "--blob",
            "-",
        ]),
        desc,
    );
    assert_eq!(o.code, 0, "envelope {desc}: {}", o.stderr);
    let f = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(f.path(), &o.stdout).unwrap();
    f
}

fn from_envelope(env: &tempfile::NamedTempFile, fmt: &str) -> Out {
    run(
        &s(&[
            "export-wallet",
            "--from-import-json",
            env.path().to_str().unwrap(),
            "--network",
            "signet",
            "--format",
            fmt,
            "--out",
            "-",
        ]),
        "",
    )
}

fn desc_multi() -> String {
    format!("wsh(multi(2,{}))", k("<0;1>/*"))
}

// ---------------------------------------------------------------- export side

#[test]
fn sp_unsorted_export_wsh_multi_refused() {
    let o = run(&export_scheme("sparrow", "wsh-multi", true), "");
    assert_refused("R1", &o, 2, &u1("sparrow"));
}

#[test]
fn sp_unsorted_export_sh_wsh_multi_refused() {
    let o = run(&export_scheme("sparrow", "sh-wsh-multi", true), "");
    assert_refused("R2", &o, 2, &u1("sparrow"));
}

#[test]
fn sp_unsorted_export_descriptor_wsh_multi_refused() {
    let o = run(
        &s(&[
            "export-wallet",
            "--format",
            "sparrow",
            "--descriptor",
            &desc_multi(),
            "--network",
            "signet",
            "--out",
            "-",
        ]),
        "",
    );
    assert_refused("R3", &o, 2, &u1("sparrow"));
}

#[test]
fn sp_unsorted_export_from_import_json_refused() {
    let env = envelope(&desc_multi());
    let o = from_envelope(&env, "sparrow");
    assert_refused("R4", &o, 2, &u1("sparrow"));
}

#[test]
fn sp_unsorted_restore_wsh_multi_card_refused() {
    let o = restore("wsh-multi", "sparrow", &[], "");
    assert_refused("R5", &o, 2, &u1("sparrow"));
}

#[test]
fn sp_unsorted_restore_sh_wsh_multi_card_refused() {
    let o = restore("sh-wsh-multi", "sparrow", &[], "");
    assert_refused("R6", &o, 2, &u1("sparrow"));
}

#[test]
fn sp_unsorted_restore_refuses_before_reading_the_seed() {
    let o = restore("wsh-multi", "sparrow", &["--from", "phrase=-"], "");
    assert_refused("R7", &o, 2, &u1("sparrow"));
}

#[test]
fn sp_unsorted_green_remedy_does_not_name_sparrow() {
    let o = run(&export_scheme("green", "wsh-multi", true), "");
    assert_refused("R8", &o, 2, U2);
}

#[test]
fn sp_unsorted_h10_remedy_does_not_name_sparrow() {
    for fmt in ["electrum", "coldcard-multisig", "jade"] {
        let o = run(&export_scheme(fmt, "wsh-multi", true), "");
        assert_refused(fmt, &o, 2, &u1(fmt));
    }
}

#[test]
fn sp_unsorted_export_without_threshold_is_asked_for_it() {
    // Ruled 2026-12-25: a missing K is refused the same way in all formats.
    let o = run(&export_scheme("sparrow", "wsh-multi", false), "");
    assert_refused(
        "R10",
        &o,
        2,
        "error: --threshold required for multisig template 'wsh-multi'\n",
    );
}

#[test]
fn sp_unsorted_restore_stdin_conflict_stays_usage() {
    let o = restore(
        "wsh-multi",
        "sparrow",
        &["--from", "phrase=-", "--passphrase-stdin"],
        "",
    );
    assert_refused(
        "R11",
        &o,
        64,
        "error: --passphrase-stdin cannot coexist with --from <node>=- (a single stdin cannot serve both)\n",
    );
}

#[test]
fn sp_sorted_export_still_exports() {
    for scheme in ["wsh-sortedmulti", "sh-wsh-sortedmulti"] {
        let o = run(&export_scheme("sparrow", scheme, true), "");
        assert_eq!(o.code, 0, "{scheme}: {}", o.stderr);
        assert!(
            o.stdout.contains("sortedmulti(2,@0/**,@1/**,@2/**)"),
            "{scheme}"
        );
    }
}

#[test]
fn sp_sorted_restore_still_exports() {
    let o = restore("wsh-sortedmulti", "sparrow", &[], "");
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.contains("wsh(sortedmulti(2,@0/**,@1/**,@2/**))"));
}

#[test]
fn sp_unsorted_faithful_formats_still_export() {
    for fmt in ["descriptor", "bitcoin-core"] {
        let o = run(&export_scheme(fmt, "wsh-multi", true), "");
        assert_eq!(o.code, 0, "{fmt}: {}", o.stderr);
        assert!(
            o.stdout
                .contains("wsh(multi(2,[73c5da0a/48'/1'/0'/2']tpubDFH9"),
            "{fmt}: {}",
            o.stdout
        );
    }
}

#[test]
fn sp_sorted_green_remedy_unchanged() {
    let o = run(&export_scheme("green", "wsh-sortedmulti", true), "");
    assert_eq!(o.code, 2, "{}", o.stderr);
    assert!(o.stdout.is_empty());
    assert!(o.stderr.ends_with(GREEN_SORTED_TAIL), "{}", o.stderr);
    assert!(o
        .stderr
        .starts_with("error: --format green does not support multisig"));
}

#[test]
fn sp_sorted_descriptor_sparrow_keeps_usage_refusal() {
    let o = run(
        &s(&[
            "export-wallet",
            "--format",
            "sparrow",
            "--descriptor",
            &format!("wsh(sortedmulti(2,{}))", k("<0;1>/*")),
            "--network",
            "signet",
            "--out",
            "-",
        ]),
        "",
    );
    assert_eq!(o.code, 64, "{}", o.stderr);
    assert!(o.stdout.is_empty());
    assert!(
        o.stderr.contains("requires --scheme"),
        "stderr: {}",
        o.stderr
    );
}

#[test]
fn sp_green_descriptor_sorted_remedy_does_not_name_sparrow() {
    let descs = [
        format!("wsh(sortedmulti(2,{}))", k("<0;1>/*")),
        format!("sh(sortedmulti(2,{}))", k("<0;1>/*")),
        {
            let ks: Vec<String> = (0..3)
                .map(|i| format!("[{}/48'/1'/0'/2']{}/<0;1>/*", F[i], XS[i]))
                .collect();
            format!("wsh(and_v(v:pk({}),pk({})))", ks[0], ks[1])
        },
    ];
    for d in descs {
        let o = run(
            &s(&[
                "export-wallet",
                "--format",
                "green",
                "--descriptor",
                &d,
                "--network",
                "signet",
                "--out",
                "-",
            ]),
            "",
        );
        assert_refused(&d, &o, 2, U3);
    }
}

// ------------------------------------------------- rule 10 (use-site refusal)

#[test]
fn sp_from_import_json_nonstandard_use_site_refused() {
    let wov = format!(
        "wsh(sortedmulti(2,[{}/48'/1'/0'/2']{}/<0;1>/*,[{}/48'/1'/0'/2']{}/<2;3>/*,[{}/48'/1'/0'/2']{}/<0;1>/*))",
        F[0], X0, F[1], X1, F[2], X2
    );
    let descs = [
        format!("wsh(sortedmulti(2,{}))", k("<2;3>/*")),
        format!("sh(wsh(sortedmulti(2,{})))", k("<2;3>/*")),
        format!("wsh(sortedmulti(2,{}))", k("*")),
        wov,
        format!("wpkh([73c5da0a/84'/1'/0']{X84}/<2;3>/*)"),
        format!("wsh(sortedmulti(2,{}))", k("<0;1;2>/*")),
    ];
    for d in descs {
        let env = envelope(&d);
        let o = from_envelope(&env, "sparrow");
        assert_refused(&d, &o, 2, &u4("sparrow"));
    }
}

fn nonstandard_two(fmt: &str) {
    for u in ["<2;3>/*", "*"] {
        let env = envelope(&format!("wsh(sortedmulti(2,{}))", k(u)));
        let o = from_envelope(&env, fmt);
        assert_refused(&format!("{fmt} {u}"), &o, 2, &u4(fmt));
    }
}

#[test]
fn sp_from_import_json_nonstandard_use_site_refused_coldcard_multisig() {
    nonstandard_two("coldcard-multisig");
}

#[test]
fn sp_from_import_json_nonstandard_use_site_refused_jade() {
    nonstandard_two("jade");
}

#[test]
fn sp_from_import_json_nonstandard_use_site_refused_electrum() {
    nonstandard_two("electrum");
}

#[test]
fn sp_from_import_json_nonstandard_use_site_refused_single_sig() {
    let env = envelope(&format!("wpkh([73c5da0a/84'/1'/0']{X84}/<2;3>/*)"));
    for fmt in ["coldcard", "electrum"] {
        let o = from_envelope(&env, fmt);
        assert_refused(fmt, &o, 2, &u4(fmt));
    }
}

#[test]
fn sp_from_import_json_standard_use_site_exports() {
    let w = envelope(&format!("wsh(sortedmulti(2,{}))", k("<0;1>/*")));
    for fmt in ["sparrow", "coldcard-multisig", "jade", "electrum"] {
        let o = from_envelope(&w, fmt);
        assert_eq!(o.code, 0, "{fmt}: {}", o.stderr);
        assert!(!o.stdout.is_empty(), "{fmt}");
    }
    let p = envelope(&format!("wpkh([73c5da0a/84'/1'/0']{X84}/<0;1>/*)"));
    for fmt in ["sparrow", "coldcard"] {
        let o = from_envelope(&p, fmt);
        assert_eq!(o.code, 0, "{fmt}: {}", o.stderr);
        assert!(!o.stdout.is_empty(), "{fmt}");
    }
}

#[test]
fn sp_from_import_json_nonstandard_use_site_faithful_formats_export() {
    let w23 = envelope(&format!("wsh(sortedmulti(2,{}))", k("<2;3>/*")));
    for fmt in ["descriptor", "bitcoin-core"] {
        let o = from_envelope(&w23, fmt);
        assert_eq!(o.code, 0, "{fmt}: {}", o.stderr);
        // descriptor keeps `<2;3>`; bitcoin-core expands it to `/2/*` and `/3/*`.
        let (needle, n) = if fmt == "descriptor" {
            ("<2;3>", 3)
        } else {
            ("/2/*", 3)
        };
        assert_eq!(o.stdout.matches(needle).count(), n, "{fmt}: {}", o.stdout);
    }
    let w012 = envelope(&format!("wsh(sortedmulti(2,{}))", k("<0;1;2>/*")));
    let o = from_envelope(&w012, "descriptor");
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(o.stdout.matches("<0;1;2>").count(), 3, "{}", o.stdout);
}

// ------------------------------------------------------------ import (rule 8)

fn fixture(name: &str) -> PathBuf {
    PathBuf::from("tests/fixtures/wallet_import").join(name)
}

/// Every import of several keys ends with the note on what to compare
/// (`changed_file_advice`); these tests are of the other lines.
fn without_compare_note(mut o: Out) -> Out {
    let kept: Vec<&str> = o
        .stderr
        .split_inclusive('\n')
        .filter(|l| !l.starts_with("note: nothing in this file proves"))
        .collect();
    o.stderr = kept.concat();
    o
}

fn import_text(text: &str) -> Out {
    without_compare_note(run(
        &s(&[
            "import-wallet",
            "--network",
            "signet",
            "--format",
            "sparrow",
            "--json",
            "--blob",
            "-",
        ]),
        text,
    ))
}

fn import_fixture(name: &str, json: bool) -> Out {
    let text = std::fs::read_to_string(fixture(name)).unwrap();
    let mut a = s(&[
        "import-wallet",
        "--network",
        "signet",
        "--format",
        "sparrow",
    ]);
    if json {
        a.push("--json".into());
    }
    a.extend(s(&["--blob", "-"]));
    without_compare_note(run(&a, &text))
}

fn bundle_of(o: &Out) -> Value {
    let v: Value = serde_json::from_str(&o.stdout).unwrap();
    v[0]["bundle"].clone()
}

fn q(t: &str) -> String {
    format!("{t:?}")
}

#[test]
fn sp_import_unsorted_wsh_multi_reads_as_sorted_with_warning() {
    let want = format!(
        "{}{NOTE}",
        w1(
            &q("wsh(multi(2,@0/**,@1/**,@2/**))"),
            &q("wsh(sortedmulti(2,@0/**,@1/**,@2/**))")
        )
    );
    let name = "sparrow-signet-2of3-wsh-multi.json";
    let o = import_fixture(name, true);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(o.stderr, want);
    let b = bundle_of(&o);
    assert!(b["descriptor"]
        .as_str()
        .unwrap()
        .starts_with("wsh(sortedmulti(2,[73c5da0a/48'/1'/0'/2']"));
    let c = bundle_of(&import_fixture(
        "sparrow-signet-2of3-wsh-sortedmulti.json",
        true,
    ));
    assert_eq!(b, c, "the complete recovered bundles must agree");
    let h = import_fixture(name, false);
    assert_eq!(h.code, 0, "{}", h.stderr);
    assert_eq!(h.stderr, want);
}

#[test]
fn sp_import_unsorted_sh_wsh_multi_reads_as_sorted_with_warning() {
    let o = import_fixture("sparrow-signet-2of3-sh-wsh-multi.json", true);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(
        o.stderr,
        format!(
            "{}{NOTE}",
            w1(
                &q("sh(wsh(multi(2,@0/**,@1/**,@2/**)))"),
                &q("sh(wsh(sortedmulti(2,@0/**,@1/**,@2/**)))")
            )
        )
    );
    assert!(bundle_of(&o)["descriptor"]
        .as_str()
        .unwrap()
        .starts_with("sh(wsh(sortedmulti(2,[73c5da0a"));
}

#[test]
fn sp_import_unsorted_legacy_sh_multi_reads_as_sorted_with_warning() {
    let o = import_fixture("sparrow-signet-2of3-sh-multi.json", true);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(
        o.stderr,
        format!(
            "{}{NOTE}",
            w1(
                &q("sh(multi(2,@0/**,@1/**,@2/**))"),
                &q("sh(sortedmulti(2,@0/**,@1/**,@2/**))")
            )
        )
    );
    assert!(bundle_of(&o)["descriptor"]
        .as_str()
        .unwrap()
        .starts_with("sh(sortedmulti(2,[73c5da0a"));
}

#[test]
fn sp_import_unsorted_multi_in_sorted_order_still_warns() {
    let o = import_fixture("sparrow-signet-2of3-wsh-multi-keys-021.json", true);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(
        o.stderr,
        format!(
            "{}{NOTE}",
            w1(
                &q("wsh(multi(2,@0/**,@1/**,@2/**))"),
                &q("wsh(sortedmulti(2,@0/**,@1/**,@2/**))")
            )
        )
    );
    let d = bundle_of(&o)["descriptor"].as_str().unwrap().to_string();
    assert!(d.starts_with("wsh(sortedmulti(2,"), "{d}");
    let p0 = d.find("73c5da0a").unwrap();
    let p1 = d.find("28645006").unwrap();
    let p2 = d.find("b8688df1").unwrap();
    assert!(
        p0 < p1 && p1 < p2,
        "file order 73c5da0a, 28645006, b8688df1: {d}"
    );
}

#[test]
fn sp_import_sorted_file_unchanged_no_warning() {
    let o = import_fixture("sparrow-signet-2of3-wsh-sortedmulti.json", true);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(o.stderr, NOTE);
    assert!(bundle_of(&o)["descriptor"]
        .as_str()
        .unwrap()
        .starts_with("wsh(sortedmulti(2,[73c5da0a/48'/1'/0'/2']"));
}

#[test]
fn sp_import_mixed_multi_and_sortedmulti_refused_before_warning() {
    for json in [false, true] {
        let o = import_fixture("sparrow-signet-mixed-multi-sortedmulti.json", json);
        assert_refused("mixed multi and sortedmulti", &o, 2, BAD_MULTI);
    }
}

#[test]
fn sp_import_multi_requires_plain_policy_for_declared_script_type() {
    for script in [
        "wsh(andor(multi(1,@0/**,@1/**),older(10),pk(@2/**)))",
        "sh(multi(2,@0/**,@1/**,@2/**))",
        "sh(wsh(sortedmulti(2,@0/**,@1/**,@2/**)))",
        "wsh(multi(2,@0/**,@1/**,@1/**))",
        "wsh(sortedmulti(2,@0/**,@2/**))",
        "wsh(sortedmulti(4,@0/**,@1/**,@2/**))",
        "wsh(sortedmulti(0,@0/**,@1/**,@2/**))",
    ] {
        let o = import_text(&with_script(script));
        assert_refused("ambiguous MULTI", &o, 2, BAD_MULTI);
    }
    let permuted = import_text(&with_script("wsh(multi(2,@2/**,@0/**,@1/**))"));
    assert_eq!(permuted.code, 0, "{}", permuted.stderr);
    assert!(bundle_of(&permuted)["descriptor"]
        .as_str()
        .unwrap()
        .starts_with("wsh(sortedmulti(2,"));
}

fn with_script(script: &str) -> String {
    let text = std::fs::read_to_string(fixture("sparrow-signet-2of3-wsh-multi.json")).unwrap();
    let mut v: Value = serde_json::from_str(&text).unwrap();
    v["defaultPolicy"]["miniscript"]["script"] = Value::String(script.into());
    serde_json::to_string_pretty(&v).unwrap()
}

fn with_tr_script(script: &str) -> String {
    let mut v: Value = serde_json::from_str(&with_script(script)).unwrap();
    v["scriptType"] = Value::String("P2TR".into());
    serde_json::to_string_pretty(&v).unwrap()
}

/// A `P2TR` MULTI file imports only in the shape toolkit 0.107.1 and earlier
/// wrote: `tr(<NUMS or one keystore>,multi_a|sortedmulti_a(k,<the others>))`,
/// every keystore exactly once (as `@N/**` or as its own key). Sparrow holds no
/// taproot multisig (drongo `ScriptType.java:1217`), so any other shape is a
/// wallet the file's keystores do not describe.
#[test]
fn sp_import_p2tr_multi_requires_the_tr_multi_a_shape() {
    const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
    const FOREIGN: &str = "[deadbeef/48'/1'/0'/2']tpubDEgS9fUEpucKatmvKAv21v8nViHxR6rsV7ohMWK4YjsWd4EWT3w8YzMgMEvNrDfsUANbid74WRFpr3Gym8UHBSLnqg6b1Lzvibw87cLSctC/<0;1>/*";
    let key = |i: usize| format!("[{}/48'/1'/0'/2']{}/<0;1>/*", F[i], XS[i]);
    let mut wrong = Vec::new();
    for script in [
        "tr(@0/**,pk(@1/**))".to_string(),
        format!("tr({NUMS},sortedmulti_a(2,@0/**,@2/**))"),
        "tr(@0/**)".to_string(),
        format!("tr({NUMS},pk(@0/**))"),
        format!("tr({NUMS},multi_a(1,@1/**,@1/**,@2/**))"),
        format!("tr({NUMS},multi_a(1,{},{}))", key(0), key(1)),
        format!("tr({NUMS},multi_a(2,{},{},{FOREIGN}))", key(0), key(1)),
        format!(
            "tr({NUMS},multi_a(2,{},{},[deadbeef/48'/1'/0'/2']{}/<0;1>/*))",
            key(0),
            key(1),
            XS[2]
        ),
        format!("tr({NUMS},multi_a(4,@0/**,@1/**,@2/**))"),
        format!("tr({NUMS},multi_a(0,@0/**,@1/**,@2/**))"),
        format!("tr({NUMS},multi_a(2,@0/**,@1/**,@2/**,@1/**))"),
        format!("tr({FOREIGN},multi_a(2,@0/**,@1/**,@2/**))"),
    ] {
        let o = import_text(&with_tr_script(&script));
        if (o.code, o.stdout.is_empty(), o.stderr.as_str()) != (2, true, BAD_MULTI) {
            wrong.push(format!(
                "admitted or misrefused {script}: exit {} stderr {}",
                o.code, o.stderr
            ));
        }
    }
    for script in [
        format!("tr({NUMS},multi_a(2,{},{},{}))", key(0), key(1), key(2)),
        format!("tr({},sortedmulti_a(2,{},{}))", key(0), key(1), key(2)),
        format!("tr({NUMS},sortedmulti_a(2,@2/**,@0/**,@1/**))"),
        "tr(@1/**,multi_a(1,@0/**,@2/**))".to_string(),
    ] {
        let o = import_text(&with_tr_script(&script));
        let mut want = script.clone();
        for i in 0..3 {
            want = want.replace(&format!("@{i}/**"), &key(i));
        }
        if o.code != 0
            || !bundle_of(&o)["descriptor"]
                .as_str()
                .unwrap()
                .starts_with(&format!("{want}#"))
        {
            wrong.push(format!(
                "refused or rewrote {script}: exit {} stderr {}",
                o.code, o.stderr
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn with_type(script_type: &str, script: &str) -> String {
    let mut v: Value = serde_json::from_str(&with_script(script)).unwrap();
    v["scriptType"] = Value::String(script_type.into());
    serde_json::to_string_pretty(&v).unwrap()
}

/// The script's wrapper must be the one `scriptType` declares, in every direction.
#[test]
fn sp_import_multi_wrapper_must_equal_declared_script_type() {
    let wrap = |t: &str| match t {
        "P2SH" => "sh(sortedmulti(2,@0/**,@1/**,@2/**))",
        "P2WSH" => "wsh(sortedmulti(2,@0/**,@1/**,@2/**))",
        _ => "sh(wsh(sortedmulti(2,@0/**,@1/**,@2/**)))",
    };
    let types = ["P2SH", "P2WSH", "P2SH_P2WSH"];
    // a scriptType that is no multisig wrapper admits none of them
    for t in ["P2WPKH", "P2PKH"] {
        for u in types {
            let o = import_text(&with_type(t, wrap(u)));
            assert_refused(&format!("{t} file, {u} script"), &o, 2, BAD_MULTI);
        }
    }
    for t in types {
        for u in types {
            let o = import_text(&with_type(t, wrap(u)));
            if t == u {
                assert_eq!(o.code, 0, "{t} with its own wrapper: {}", o.stderr);
            } else {
                assert_refused(&format!("{t} file, {u} script"), &o, 2, BAD_MULTI);
            }
        }
    }
}

/// Thresholds 1 and n import (2-of-2 and 3-of-3 are the common cases); the slot set
/// must be exact, whatever the count of repeated or foreign slots.
#[test]
fn sp_import_multi_threshold_and_slot_edges() {
    for script in [
        "wsh(sortedmulti(1,@0/**,@1/**,@2/**))",
        "wsh(sortedmulti(3,@0/**,@1/**,@2/**))",
        "wsh(multi(3,@0/**,@1/**,@2/**))",
    ] {
        let o = import_text(&with_script(script));
        assert_eq!(o.code, 0, "{script}: {}", o.stderr);
    }
    let mut v: Value =
        serde_json::from_str(&with_script("wsh(sortedmulti(2,@0/**,@1/**))")).unwrap();
    v["keystores"].as_array_mut().unwrap().truncate(2);
    let o = import_text(&serde_json::to_string_pretty(&v).unwrap());
    assert_eq!(o.code, 0, "2-of-2: {}", o.stderr);
    for script in [
        "wsh(multi(2,@0/**,@1/**,@2/**,@2/**))",
        "wsh(sortedmulti(2,@0/**,@1/**,@2/**,@2/**))",
        "wsh(sortedmulti(2,@0/**,@1/**,@2/**,@9/**))",
    ] {
        let o = import_text(&with_script(script));
        assert_refused(script, &o, 2, BAD_MULTI);
    }
}

/// A taproot leaf key must be the keystore's own key (fingerprint AND xpub), the
/// fingerprint compares case-insensitively, and k is bounded by the leaf keys, not
/// by the keystore count.
#[test]
fn sp_import_p2tr_multi_key_identity_and_leaf_bound() {
    const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
    let key = |i: usize| format!("[{}/48'/1'/0'/2']{}/<0;1>/*", F[i], XS[i]);
    for script in [
        // keystore 0's fingerprint over an xpub that belongs to no keystore
        format!(
            "tr({NUMS},multi_a(2,[{}/48'/1'/0'/2']{}/<0;1>/*,{},{}))",
            F[0],
            X84,
            key(1),
            key(2)
        ),
        // internal key is keystore 1, two leaf keys, k = 3
        "tr(@1/**,multi_a(3,@0/**,@2/**))".to_string(),
    ] {
        let o = import_text(&with_tr_script(&script));
        assert_refused(&script, &o, 2, BAD_MULTI);
    }
    let upper = format!(
        "tr({NUMS},multi_a(2,[{}/48'/1'/0'/2']{}/<0;1>/*,{},{}))",
        F[0].to_uppercase(),
        XS[0],
        key(1),
        key(2)
    );
    let o = import_text(&with_tr_script(&upper));
    assert_eq!(o.code, 0, "uppercase fingerprint: {}", o.stderr);
}

#[test]
fn sp_import_w1_hides_a_script_with_a_private_key() {
    let tprv = "tprv8ib7VGxgWbXU6zZbacEkSs76QbrzoKX4oKsk2n86ws9fk4oxU5kF6BAy5iKYC2XM3X9GZApZM9B14B7JTXd77DXwmmNfh5cEWiw21CfyfPx";
    let wif = "cTGhosGriPpuGA586jemcuH9pE9spwUmneMBmYYzrQEbY92DJrbo";
    let cases = [
        (format!("wsh(multi(2,{tprv}/<0;1>/*,@1/**,@2/**))"), tprv),
        (format!("wsh(multi(2,{wif},@1/**,@2/**))"), wif),
    ];
    for (script, key) in cases {
        let o = import_text(&with_script(&script));
        assert_refused("inline key", &o, 2, BAD_MULTI);
        assert!(!o.stderr.contains(key));
    }
}

#[test]
fn sp_import_w1_escapes_the_script() {
    let o = import_text(&with_script("wsh(multi(2,@0/**,@1/**,@2/**))\u{1b}[31m"));
    assert_refused("unexpected suffix", &o, 2, BAD_MULTI);
}

#[test]
fn sp_green_descriptor_unsorted_remedy_does_not_name_sparrow() {
    for d in [desc_multi(), format!("sh(wsh(multi(2,{})))", k("<0;1>/*"))] {
        let o = run(
            &s(&[
                "export-wallet",
                "--format",
                "green",
                "--descriptor",
                &d,
                "--network",
                "signet",
                "--out",
                "-",
            ]),
            "",
        );
        assert_refused(&d, &o, 2, U2);
    }
    let o = from_envelope(&envelope(&desc_multi()), "green");
    assert_refused("envelope", &o, 2, U2);
}

#[test]
fn sp_unsorted_restore_sh_wsh_refuses_before_reading_the_seed() {
    let o = restore("sh-wsh-multi", "sparrow", &["--from", "phrase=-"], "");
    assert_refused("R7b", &o, 2, &u1("sparrow"));
}

#[test]
fn incompatible_card_formats_refuse_before_reading_the_seed() {
    for (shape, formats) in [
        (
            "tr-multi-a",
            &[
                "coldcard",
                "coldcard-multisig",
                "jade",
                "electrum",
                "green",
                "specter",
            ][..],
        ),
        (
            "wsh-multi",
            &[
                "coldcard",
                "coldcard-multisig",
                "jade",
                "electrum",
                "green",
                "specter",
            ][..],
        ),
    ] {
        let card = md1_args(shape);
        for fmt in formats {
            let mut a = card.clone();
            a.extend(s(&["--format", fmt]));
            let plain = run(&a, "");
            assert_ne!(plain.code, 0, "{shape} {fmt}");
            a.extend(s(&["--from", "phrase=-"]));
            let early = run(&a, "");
            assert_eq!(early.code, plain.code, "{shape} {fmt}: {}", early.stderr);
            assert_eq!(early.stderr, plain.stderr, "{shape} {fmt}");
            assert!(!early.stderr.contains("--scheme"), "{}", early.stderr);
        }
    }
}

#[test]
fn w1_points_to_literal_policy_import_without_logging_keys() {
    let o = import_fixture("sparrow-signet-2of3-wsh-multi.json", true);
    assert!(
        o.stderr
            .contains("import-wallet --format descriptor --blob -"),
        "{}",
        o.stderr
    );
    assert!(!o.stderr.contains("tpub"));
    let literal = desc_multi();
    let o = run(
        &s(&[
            "import-wallet",
            "--format",
            "descriptor",
            "--blob",
            "-",
            "--network",
            "signet",
            "--json",
        ]),
        &literal,
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(bundle_of(&o)["descriptor"]
        .as_str()
        .unwrap()
        .starts_with("wsh(multi(2,"));
}
