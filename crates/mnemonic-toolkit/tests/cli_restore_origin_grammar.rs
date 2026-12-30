//! `restore --origin`: one grammar for the flag (tk#235 merged onto #227;
//! architect-tk235-origin-1129, RED rows S1..S13, T1..T5, M1, M2, K1..K5).
//!
//! `--origin` is repeatable; each value is `m/<path>`, `m`, a bare `<path>`
//! or `@N=<one of those>`. The same path given twice is one path; every
//! refusal exits 2 (a coin type against `--network` exits 8). The md1 cards
//! below are public data (no seed): ST / MT are keyless bip84 and
//! wsh-sortedmulti templates made on signet, WP / MU the empty-origin wpkh
//! and 2-of-2 fixtures of `bughunt_1125_origin_rulings`.

use assert_cmd::Command;

const P: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

const ST: &[&str] = &["md1p65tgsqqyqpqqxqq53gxhz8hrtxe5"];
const MT: &[&str] = &["md1pk73dsqqyppqqxppcg2wvsdx779tpnzy"];
const WP: &[&str] = &[
    "md1p4ekxqsqyqpqqxqqks883w6pg652qqqqqqqjjn5z4jrwwujkrfcnsc75272n5ghtrt",
    "md1p4ekxqsxf2zcgefcpupmel75q5435j7seugaj5jr7qyur6vt76ess3hzcuglxrd2vh",
    "md1p4ekxqsfh2nd3mrsvhjph4dmspsrgteuvkdcdzmg60tuaqn2dsscchxyawn8p32",
];
const MU: &[&str] = &[
    "md1pu6rdqcqyppqqxppcg2z7z883w6ptwrg3hcnt3fqqqqqqpwaqcl9pvz58pmltjs9tjrg0g2qr0lspevqxzrj9",
    "md1pu6rdqcx0agd4urfpzanhaq3lcdlz64mrqgdrha0m7umapumfj075dhzfzvynh66n94j5lcyjv5wfl0ql6dqz",
    "md1pu6rdqc2lmx9ayav9mj0jnqqqqqq98x2rk7av9gmew82jq5zap9302ynhp37ggd6z5u4emagglnj74js94mgc",
    "md1pu6rdqcv0zr8gh9upnjugr26jfvunvs35jvgdjkm3kghwnt0qqymzc0utyzxyhny9pu8c6eycg7n7uthsz",
];

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn restore(md1: &[&str], args: &[&str]) -> Out {
    let mut c = Command::cargo_bin("mnemonic").unwrap();
    c.arg("--allow-argv-secret").arg("restore");
    for m in md1 {
        c.args(["--md1", m]);
    }
    let o = c.args(args).output().unwrap();
    Out {
        code: o.status.code().unwrap_or(-1),
        stdout: String::from_utf8(o.stdout).unwrap(),
        stderr: String::from_utf8(o.stderr).unwrap(),
    }
}

/// Single-sig restore (no `--md1`) of the BIP-39 test phrase on signet.
fn single(extra: &[&str]) -> Out {
    let from = format!("phrase={P}");
    let mut a = vec!["--from", from.as_str(), "--network", "signet"];
    a.extend_from_slice(extra);
    restore(&[], &a)
}

/// Template completion with the keyless md1 `md1` on signet.
fn tmpl(md1: &[&str], extra: &[&str]) -> Out {
    let from = format!("phrase={P}");
    let mut a = vec!["--from", from.as_str(), "--network", "signet"];
    a.extend_from_slice(extra);
    restore(md1, &a)
}

#[track_caller]
fn refused(o: &Out, code: i32, text: &str) {
    assert_eq!(o.code, code, "stderr: {}", o.stderr);
    assert!(o.stderr.contains(text), "want `{text}` in: {}", o.stderr);
}

const STEP5: &str = "84'/1'/5'";

#[test]
fn s1_single_sig_bare_origin_derives_there() {
    let o = single(&["--origin", "m/84'/1'/5'"]);
    assert_eq!(o.code, 0, "stderr: {}", o.stderr);
    assert!(o.stdout.contains(STEP5), "{}", o.stdout);
}

#[test]
fn s2_single_sig_at0_is_the_same_as_bare() {
    let s1 = single(&["--origin", "m/84'/1'/5'"]);
    let o = single(&["--origin", "@0=m/84'/1'/5'"]);
    assert_eq!(o.code, 0, "stderr: {}", o.stderr);
    assert_eq!(o.stdout, s1.stdout);
}

#[test]
fn s3_single_sig_same_path_twice_is_one_path() {
    let s1 = single(&["--origin", "m/84'/1'/5'"]);
    let o = single(&["--origin", "m/84'/1'/5'", "--origin", "m/84h/1h/5h"]);
    assert_eq!(o.code, 0, "stderr: {}", o.stderr);
    assert_eq!(o.stdout, s1.stdout);
}

#[test]
fn s3b_single_sig_bare_and_at0_same_path_is_one_path() {
    let s1 = single(&["--origin", "m/84'/1'/5'"]);
    let o = single(&["--origin", "m/84'/1'/5'", "--origin", "@0=84'/1'/5'"]);
    assert_eq!(o.code, 0, "stderr: {}", o.stderr);
    assert_eq!(o.stdout, s1.stdout);
}

#[test]
fn s4_single_sig_two_different_paths_refused() {
    let o = single(&["--origin", "m/84'/1'/5'", "--origin", "m/84'/1'/6'"]);
    refused(&o, 2, "error: --origin `m/84'/1'/5'` and `m/84'/1'/6'` name different paths for the wallet's one key; give --origin once (run restore once per path to compare them)");
}

#[test]
fn s5_single_sig_at1_refused() {
    let o = single(&["--origin", "@1=m/84'/1'/5'"]);
    refused(&o, 2, "error: --origin `@1=m/84'/1'/5'`: a single-sig wallet has one key, @0; give --origin m/<path> (or @0=m/<path>)");
}

#[test]
fn s6_single_sig_empty_path_refused() {
    let o = single(&["--origin", "@0="]);
    refused(
        &o,
        2,
        "error: --origin `@0=`: the path is empty; state m for the master node, or m/<path>",
    );
}

#[test]
fn s7_single_sig_double_m_refused() {
    let o = single(&["--origin", "m/m/84'/1'/5'"]);
    refused(
        &o,
        2,
        "error: --origin `m/m/84'/1'/5'`: m may appear only once, at the start (m or m/<path>)",
    );
}

#[test]
fn s8_single_sig_unparseable_path_gets_its_parse_error() {
    let o = single(&["--origin", "m/84x/1'/0'"]);
    refused(&o, 2, "error: --origin `m/84x/1'/0'`:");
    assert!(
        !o.stderr.contains("names no single-sig type"),
        "{}",
        o.stderr
    );
}

#[test]
fn s9_single_sig_purpose_without_type_refused() {
    let o = single(&["--origin", "@0=m/45'/1'/0'"]);
    refused(&o, 64, "error: --origin names no single-sig type (its purpose is not 44h, 49h, 84h or 86h); add --scheme <bip44|bip49|bip84|bip86>");
}

#[test]
fn s10_single_sig_another_account_beside_origin_refused() {
    let o = single(&["--origin", "@0=m/84'/1'/5'", "--account", "4"]);
    refused(
        &o,
        64,
        "error: --origin gives the whole path, account included; drop --account or drop --origin.",
    );
}

#[test]
fn s11_single_sig_mainnet_coin_type_on_signet_exits_8() {
    let o = single(&["--origin", "@0=m/84'/0'/5'"]);
    refused(&o, 8, "given with --origin");
}

#[test]
fn s12_single_sig_bad_at_label_refused() {
    let o = single(&["--origin", "@x=m/84'/1'/5'"]);
    refused(&o, 2, "error: --origin `@x=m/84'/1'/5'`: `@x` is not @N");
}

#[test]
fn s13_single_sig_at0_without_path_refused() {
    let o = single(&["--origin", "@0"]);
    refused(&o, 2, "error: --origin `@0`: expected @N=m/... or m/...");
}

#[test]
fn t5_template_bare_origin_control() {
    let o = tmpl(ST, &["--origin", "m/84'/1'/5'"]);
    assert_eq!(o.code, 0, "stderr: {}", o.stderr);
    assert!(o.stdout.contains(STEP5), "{}", o.stdout);
}

#[test]
fn t1_template_at0_is_the_same_as_bare() {
    let t5 = tmpl(ST, &["--origin", "m/84'/1'/5'"]);
    let o = tmpl(ST, &["--origin", "@0=m/84'/1'/5'"]);
    assert_eq!(o.code, 0, "stderr: {}", o.stderr);
    assert_eq!(o.stdout, t5.stdout);
}

#[test]
fn t2_template_same_path_twice_is_one_path() {
    let t5 = tmpl(ST, &["--origin", "m/84'/1'/5'"]);
    let o = tmpl(ST, &["--origin", "m/84'/1'/5'", "--origin", "84h/1h/5h"]);
    assert_eq!(o.code, 0, "stderr: {}", o.stderr);
    assert_eq!(o.stdout, t5.stdout);
}

#[test]
fn t3_template_at1_refused() {
    let o = tmpl(ST, &["--origin", "@1=m/84'/1'/5'"]);
    refused(&o, 2, "error: --origin `@1=m/84'/1'/5'`: a single-sig wallet has one key, @0; give --origin m/<path> (or @0=m/<path>)");
}

#[test]
fn t4_template_two_different_paths_refused() {
    let o = tmpl(ST, &["--origin", "m/84'/1'/5'", "--origin", "m/84'/1'/6'"]);
    refused(&o, 2, "error: --origin `m/84'/1'/5'` and `m/84'/1'/6'` name different paths for the wallet's one key; give --origin once (run restore once per path to compare them)");
}

#[test]
fn m1_multisig_template_refuses_at_n() {
    let o = tmpl(MT, &["--origin", "@0=m/48'/1'/0'/2'"]);
    refused(&o, 2, "error: --origin `@0=m/48'/1'/0'/2'`: a keyless multisig template md1 takes your key's path without @N= (the search places your key); give --origin m/<path>");
}

#[test]
fn m2_multisig_template_two_different_paths_refused() {
    let o = tmpl(
        MT,
        &["--origin", "m/48'/1'/0'/2'", "--origin", "m/48'/1'/1'/2'"],
    );
    refused(&o, 2, "error: --origin `m/48'/1'/0'/2'` and `m/48'/1'/1'/2'` name different paths for your key; give --origin once (run restore once per path to compare them)");
}

#[test]
fn k1_keyed_same_path_twice_is_one_path_exit_4() {
    let o = restore(
        WP,
        &[
            "--network",
            "mainnet",
            "--origin",
            "m/84'/0'/0'",
            "--origin",
            "@0=m/84'/0'/0'",
        ],
    );
    refused(&o, 4, "asserted by you, not on the card");
}

#[test]
fn k2_keyed_different_paths_for_one_key_refused() {
    let o = restore(
        WP,
        &[
            "--network",
            "mainnet",
            "--origin",
            "@0=m/84'/0'/0'",
            "--origin",
            "@0=m/84'/0'/1'",
        ],
    );
    refused(&o, 2, "error: --origin @0 is given more than once, with different paths (m/84'/0'/0' and m/84'/0'/1'); give it once, with the path the key was made at");
}

#[test]
fn k3_keyed_mainnet_origin_on_signet_exits_8() {
    let o = restore(
        MU,
        &[
            "--network",
            "signet",
            "--origin",
            "@0=m/48'/0'/0'/2'",
            "--origin",
            "@1=m/48'/0'/0'/2'",
        ],
    );
    refused(&o, 8, "given with --origin @0");
}

#[test]
fn k4_keyed_mainnet_origins_on_mainnet_exit_4() {
    let o = restore(
        MU,
        &[
            "--network",
            "mainnet",
            "--origin",
            "@0=m/48'/0'/0'/2'",
            "--origin",
            "@1=m/48'/0'/0'/2'",
        ],
    );
    refused(&o, 4, "asserted by you");
}

#[test]
fn k5_cosigner_without_equals_withholds_the_value() {
    let o = restore(MU, &["--network", "mainnet", "--cosigner", "SECRETVALUE"]);
    refused(
        &o,
        2,
        "error: --cosigner expects @N=<mk1|xpub>; the value has no `=` (input withheld)",
    );
    assert!(!o.stderr.contains("SECRETVALUE"), "{}", o.stderr);
}

#[test]
fn reject_dropped_single_account() {
    refused(&single(&["--account", "3,5"]), 64, "one account");
}
#[test]
fn reject_dropped_multi_account() {
    refused(
        &tmpl(MT, &["--origin", "m/48'/1'/0'/2'", "--account", "7"]),
        64,
        "--account",
    );
}
