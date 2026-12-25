//! F-688 / F-351 / F-353 — the last argv secrets are REFUSED, not warned about.
//!
//! Before this change `ms-shares combine --share`, `slip39 combine --share`,
//! `seed-xor combine --share <node>=`, `import-wallet --ms1` and
//! `verify-bundle --ms1` ran with the secret on argv and printed only a
//! warning, unlike every other argv secret in the pre-parser guard table
//! (`argv_guard`). F-351 / F-353 had parked them because the stated remedy
//! (`--share -`) reads ONE record. The existing `@env:VAR` sentinel is the
//! per-record private channel that resolves for every one of these flags, so
//! the refusal names `-` (one record) plus `@env:VAR` (each further record).
//!
//! Test names are the row names.

use assert_cmd::Command;

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// A well-formed-looking ms1 string. The refusal fires before any parse, so
/// the material never has to decode; it only has to be distinctive.
const MS1_DUMMY: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";

const EXIT_REFUSED: i32 = 8;

fn run_with(args: &[&str], stdin: &str, envs: &[(&str, &str)]) -> (String, String, i32) {
    let mut cmd = Command::cargo_bin("mnemonic").unwrap();
    cmd.args(args).write_stdin(stdin.to_string());
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let out = cmd.output().unwrap();
    (
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
        out.status.code().unwrap_or(-1),
    )
}

fn run(args: &[&str]) -> (String, String, i32) {
    run_with(args, "", &[])
}

/// Run with the global override so the test can mint real shares.
fn mint(args: &[&str]) -> Vec<String> {
    let mut v = vec!["--allow-argv-secret"];
    v.extend_from_slice(args);
    let (out, err, code) = run(&v);
    assert_eq!(code, 0, "mint {args:?} failed: {err}");
    out.lines().map(str::to_string).collect()
}

fn assert_refused(args: &[&str], material: &str, channel: &str, what: &str) {
    let (stdout, stderr, code) = run(args);
    assert_eq!(
        code, EXIT_REFUSED,
        "{what}: expected the argv refusal at exit {EXIT_REFUSED}; stderr:\n{stderr}"
    );
    assert!(stdout.is_empty(), "{what}: stdout must be empty:\n{stdout}");
    assert!(
        stderr.contains("Refused BEFORE the command line was parsed"),
        "{what}: {stderr}"
    );
    assert!(
        stderr.contains(channel),
        "{what}: refusal must name `{channel}`:\n{stderr}"
    );
    assert!(
        !stderr.contains(material),
        "{what}: the refusal echoed the secret:\n{stderr}"
    );
}

/// An ms1 value on argv is ACCEPTED with a warning (§3.2 item 4, Brian
/// 2026-11-29 Batch 5b): the verb's own exit, never 8; the warning names the
/// position and length, the channel, and echoes nothing.
fn assert_ms1_warned(args: &[&str], material: &str, channel: &str, what: &str) -> (String, i32) {
    let (stdout, stderr, code) = run(args);
    assert_ne!(
        code, EXIT_REFUSED,
        "{what}: ms1 on argv is no longer refused:\n{stderr}"
    );
    assert!(
        stderr.starts_with("warning: argument ")
            && stderr.contains("looks like a secret (an ms1 share)"),
        "{what}: {stderr}"
    );
    assert!(
        stderr.contains(channel),
        "{what}: names `{channel}`:\n{stderr}"
    );
    assert!(
        !stderr.contains(material),
        "{what}: echoed the secret:\n{stderr}"
    );
    assert!(
        !stderr.contains("Refused BEFORE the command line was parsed"),
        "{what}: {stderr}"
    );
    (stdout, code)
}

fn ms_shares() -> Vec<String> {
    mint(&[
        "ms-shares",
        "split",
        "--from",
        &format!("phrase={PHRASE}"),
        "--threshold",
        "2",
        "--shares",
        "3",
    ])
}

fn slip39_shares() -> Vec<String> {
    mint(&[
        "slip39",
        "split",
        "--from",
        &format!("phrase={PHRASE}"),
        "--group-threshold",
        "1",
        "--group",
        "3,2",
    ])
    .into_iter()
    .filter(|l| !l.is_empty())
    .collect()
}

fn xor_shares() -> Vec<String> {
    mint(&[
        "seed-xor",
        "split",
        "--from",
        &format!("phrase={PHRASE}"),
        "--shares",
        "3",
    ])
}

// ---------------------------------------------------------------------------
// RED rows: the argv form is refused
// ---------------------------------------------------------------------------

#[test]
fn ms_shares_combine_share_on_argv_is_accepted_with_a_warning() {
    let s = ms_shares();
    let (out, code) = assert_ms1_warned(
        &["ms-shares", "combine", "--share", &s[0], "--share", &s[1]],
        &s[0],
        "--share @env:VAR",
        "ms-shares combine --share",
    );
    assert_eq!(code, 0);
    assert!(out.contains(PHRASE), "{out}");
}

#[test]
fn slip39_combine_share_on_argv_is_refused() {
    let s = slip39_shares();
    assert_refused(
        &["slip39", "combine", "--share", &s[0], "--share", &s[1]],
        &s[0],
        "--share @env:VAR",
        "slip39 combine --share",
    );
}

#[test]
fn seed_xor_combine_share_on_argv_is_refused() {
    let s = xor_shares();
    let a = format!("phrase={}", s[0]);
    let b = format!("phrase={}", s[1]);
    let c = format!("phrase={}", s[2]);
    assert_refused(
        &[
            "seed-xor", "combine", "--shares", "3", "--share", &a, "--share", &b, "--share", &c,
        ],
        &s[0],
        "--share phrase=@env:VAR",
        "seed-xor combine --share",
    );
}

#[test]
fn import_wallet_ms1_on_argv_is_accepted_with_a_warning() {
    assert_ms1_warned(
        &[
            "import-wallet",
            "--blob",
            "-",
            "--format",
            "bsms",
            "--ms1",
            MS1_DUMMY,
        ],
        MS1_DUMMY,
        "--ms1 @env:VAR",
        "import-wallet --ms1",
    );
}

#[test]
fn verify_bundle_ms1_on_argv_is_accepted_with_a_warning() {
    assert_ms1_warned(
        &[
            "verify-bundle",
            "--network",
            "mainnet",
            "--scheme",
            "bip84",
            "--ms1",
            MS1_DUMMY,
        ],
        MS1_DUMMY,
        "--ms1 -",
        "verify-bundle --ms1",
    );
}

// ---------------------------------------------------------------------------
// GREEN controls: the channels the refusal names resolve and are not refused
// ---------------------------------------------------------------------------

#[test]
fn ms_shares_combine_env_and_stdin_channels_recover_the_phrase() {
    let s = ms_shares();
    let (out, err, code) = run_with(
        &[
            "ms-shares",
            "combine",
            "--share",
            "-",
            "--share",
            "@env:F688_S1",
        ],
        &s[0],
        &[("F688_S1", &s[1])],
    );
    assert_eq!(code, 0, "{err}");
    assert_eq!(out.lines().next(), Some(PHRASE));
    assert!(!err.contains("Refused"), "{err}");
}

#[test]
fn slip39_combine_env_and_stdin_channels_recover_the_phrase() {
    let s = slip39_shares();
    let (out, err, code) = run_with(
        &[
            "slip39",
            "combine",
            "--share",
            "-",
            "--share",
            "@env:F688_S1",
        ],
        &s[0],
        &[("F688_S1", &s[1])],
    );
    assert_eq!(code, 0, "{err}");
    // slip39 combine prints the master secret as hex; the abandon phrase's
    // 128-bit entropy is all zeros.
    assert_eq!(out.lines().next(), Some("00000000000000000000000000000000"));
}

#[test]
fn seed_xor_combine_env_and_stdin_channels_recover_the_phrase() {
    let s = xor_shares();
    let (out, err, code) = run_with(
        &[
            "seed-xor",
            "combine",
            "--shares",
            "3",
            "--share",
            "phrase=-",
            "--share",
            "phrase=@env:F688_S1",
            "--share",
            "phrase=@env:F688_S2",
        ],
        &s[0],
        &[("F688_S1", &s[1]), ("F688_S2", &s[2])],
    );
    assert_eq!(code, 0, "{err}");
    assert_eq!(out.lines().next(), Some(PHRASE));
}

#[test]
fn ms1_env_channel_is_not_refused_on_import_wallet_and_verify_bundle() {
    for args in [
        vec![
            "import-wallet",
            "--blob",
            "-",
            "--format",
            "bsms",
            "--ms1",
            "@env:F688_MS1",
        ],
        vec![
            "verify-bundle",
            "--network",
            "mainnet",
            "--scheme",
            "bip84",
            "--ms1",
            "@env:F688_MS1",
        ],
    ] {
        let (_, err, _) = run_with(&args, "", &[("F688_MS1", MS1_DUMMY)]);
        assert!(
            !err.contains("Refused"),
            "{args:?} refused its own channel: {err}"
        );
        assert!(!err.contains(MS1_DUMMY), "{args:?} echoed the card: {err}");
    }
}

#[test]
fn verify_bundle_ms1_stdin_channel_is_not_refused() {
    let (_, err, _) = run_with(
        &[
            "verify-bundle",
            "--network",
            "mainnet",
            "--scheme",
            "bip84",
            "--ms1",
            "-",
        ],
        MS1_DUMMY,
        &[],
    );
    assert!(!err.contains("Refused"), "{err}");
}

#[test]
fn the_override_still_admits_every_refused_form() {
    let s = ms_shares();
    let (out, err, code) = run(&[
        "--allow-argv-secret",
        "ms-shares",
        "combine",
        "--share",
        &s[0],
        "--share",
        &s[1],
    ]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out.lines().next(), Some(PHRASE));
}

/// The replacement the refusal names must itself be clean: `@env:VAR` and `-`
/// are private channels, so the tool must not then warn that the secret is on
/// argv (it warned before, because it judged the value after resolution).
#[test]
fn the_named_channels_do_not_warn_about_argv() {
    let s = ms_shares();
    let (_, err, code) = run_with(
        &[
            "ms-shares",
            "combine",
            "--share",
            "-",
            "--share",
            "@env:F688_S1",
        ],
        &s[0],
        &[("F688_S1", &s[1])],
    );
    assert_eq!(code, 0, "{err}");
    assert!(!err.contains("secret material on argv"), "{err}");

    let s = slip39_shares();
    let (_, err, code) = run_with(
        &[
            "slip39",
            "combine",
            "--share",
            "-",
            "--share",
            "@env:F688_S1",
        ],
        &s[0],
        &[("F688_S1", &s[1])],
    );
    assert_eq!(code, 0, "{err}");
    assert!(!err.contains("secret material on argv"), "{err}");

    let s = xor_shares();
    let (_, err, code) = run_with(
        &[
            "seed-xor",
            "combine",
            "--shares",
            "3",
            "--share",
            "phrase=-",
            "--share",
            "phrase=@env:F688_S1",
            "--share",
            "phrase=@env:F688_S2",
        ],
        &s[0],
        &[("F688_S1", &s[1]), ("F688_S2", &s[2])],
    );
    assert_eq!(code, 0, "{err}");
    assert!(!err.contains("secret material on argv"), "{err}");
}

// ---------------------------------------------------------------------------
// R-tk5: the channel a refusal prints is one the verb itself reads
// (design/FIX_tk_seedxor_argv_channel.md; architect Q-tk5b, M1)
// ---------------------------------------------------------------------------

const P11: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon";
const ARCH_P2: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
const ADDR: &str = "tb1q6rz28mcfaxtmd6v789l9rrlrusdprr9pqcpvkl";

/// Public signet values, one per `SECRET_NODE_TYPES_ARGV` token (the
/// abandon/about vector and its derivations only).
fn val(token: &str) -> &'static str {
    match token {
        "phrase" => PHRASE,
        "entropy" => "00000000000000000000000000000000",
        "ms1" => MS1_DUMMY,
        "xprv" => "tprv8ZgxMBicQKsPe5YMU9gHen4Ez3ApihUfykaqUorj9t6FDqy3nP6eoXiAo2ssvpAjoLroQxHqr3R5nE3a5dU3DHTjTgJDd7zrbniJr6nrCzd",
        "wif" => "cTGhosGriPpuGA586jemcuH9pE9spwUmneMBmYYzrQEbY92DJrbo",
        "bip38" => "6PYNKZ1EAgYgmQfmNVamxyXVWHzK5s6DGhwP4J5o44cvXdoY7sRzhtpUeo",
        "electrum-phrase" => {
            "wild father tree among universe such mobile favorite target dynamic credit identify"
        }
        "seedqr" => "000000000000000000000000000000000000000000000003",
        "minikey" => "S6c56bnXQiBjk9mqSYE7ykVQ7NzrRy",
        "xpub" => "tpubD6NzVbkrYhZ4XYa9MoLt4BiMZ4gkt2faZ4BcmKu2a9te4LDpQmvEz2L2yDERivHxFPnxXXhqDRkUNnQCpZggCyEZLBktV7VaSmwayqMJy1s",
        other => panic!("no test value for {other}"),
    }
}

/// Exit 8, empty stdout, `want` is a whole stderr line (trimmed), the OLD
/// channel is NOT a stderr line (the hint text itself contains `--from t=-`,
/// so the whole line is compared), and the value is not echoed.
fn assert_channel_row(args: &[&str], material: &str, want: &str, old: &str, envs: &[(&str, &str)]) {
    let (stdout, stderr, code) = run_with(args, "", envs);
    assert_eq!(code, EXIT_REFUSED, "{args:?}: stderr:\n{stderr}");
    assert!(stdout.is_empty(), "{args:?}: stdout:\n{stdout}");
    assert!(
        stderr.lines().any(|l| l.trim() == want),
        "{args:?}: no stderr line equals `{want}`:\n{stderr}"
    );
    assert!(
        !stderr.lines().any(|l| l.trim() == old),
        "{args:?}: the old channel `{old}` is still printed:\n{stderr}"
    );
    assert!(
        !stderr.contains(material),
        "{args:?}: echoed the value:\n{stderr}"
    );
}

/// A `--share <t>=<value>` row on `seed-xor combine`.
fn share_row(token: &str, want: &str) {
    let v = val(token);
    let arg = format!("{token}={v}");
    let old = format!(
        "--share {token}=-   (stdin, one share; or --share {token}=@env:VAR, once per share)"
    );
    assert_channel_row(
        &[
            "seed-xor", "combine", "--share", &arg, "--share", "phrase=-", "--shares", "2",
        ],
        v,
        want,
        &old,
        &[],
    );
}

/// A `--from <t>=<value>` row: `prefix` is the verb and its own flags.
fn from_row(prefix: &[&str], token: &str, want: &str, envs: &[(&str, &str)]) {
    let v = val(token);
    let arg = format!("{token}={v}");
    let mut a = prefix.to_vec();
    a.extend_from_slice(&["--from", &arg]);
    assert_channel_row(&a, v, want, &format!("--from {token}=-"), envs);
}

#[test]
fn rtk5_seed_xor_entropy_share_channel_says_phrase() {
    share_row(
        "entropy",
        "--share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not entropy=; mnemonic convert --from entropy=- --to phrase prints one)",
    );
}

/// R-tk4 (Batch 5b): an ms1 share on `seed-xor combine --share ms1=` is
/// warned about, not refused: seed-xor reads phrase= only, so its own 64
/// answers and the warning's ending is "not taken".
#[test]
fn rtk5_seed_xor_ms1_share_channel_says_phrase() {
    let arg = format!("ms1={MS1_DUMMY}");
    let (_, code) = assert_ms1_warned(
        &[
            "seed-xor", "combine", "--share", &arg, "--share", "phrase=-", "--shares", "2",
        ],
        MS1_DUMMY,
        "none on `mnemonic seed-xor`",
        "seed-xor combine --share ms1=",
    );
    assert_eq!(code, 64);
}

/// tk#239 whole-diff review s1 M-4 (SECRET): an ms1 share already warned about
/// gets no second advisory naming `--share phrase=`, a flag not typed (Q5).
#[test]
fn rtk5_seed_xor_ms1_share_gets_no_second_advisory() {
    let arg = format!("ms1={MS1_DUMMY}");
    let (_, stderr, code) = run(&[
        "seed-xor", "combine", "--share", &arg, "--share", "phrase=-", "--shares", "2",
    ]);
    assert_eq!(code, 64, "{stderr}");
    assert!(
        !stderr.contains("secret material on argv"),
        "a second advisory names an untyped flag:\n{stderr}"
    );
}

#[test]
fn rtk5_seed_xor_xprv_share_channel_says_phrase() {
    share_row(
        "xprv",
        "--share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not xprv=)",
    );
}

#[test]
fn rtk5f_seed_xor_split_entropy() {
    from_row(
        &["seed-xor", "split", "--shares", "2"],
        "entropy",
        "--from phrase=-   (seed-xor split reads phrase= only, not entropy=; mnemonic convert --from entropy=- --to phrase prints one)",
        &[],
    );
}

#[test]
fn rtk5f_seed_xor_split_xprv() {
    from_row(
        &["seed-xor", "split", "--shares", "2"],
        "xprv",
        "--from phrase=-   (seed-xor split reads phrase= only, not xprv=)",
        &[],
    );
}

#[test]
fn rtk5f_final_word_entropy() {
    from_row(
        &["final-word"],
        "entropy",
        "--from phrase=-   (final-word reads phrase= only, not entropy=)",
        &[],
    );
}

#[test]
fn rtk5f_seedqr_encode_entropy() {
    from_row(
        &["seedqr", "encode"],
        "entropy",
        "--from phrase=-   (seedqr encode reads phrase= only, not entropy=; mnemonic convert --from entropy=- --to phrase prints one)",
        &[],
    );
}

#[test]
fn rtk5f_ms_shares_split_ms1() {
    let arg = format!("ms1={MS1_DUMMY}");
    let (_, code) = assert_ms1_warned(
        &[
            "ms-shares",
            "split",
            "--threshold",
            "2",
            "--shares",
            "3",
            "--from",
            &arg,
        ],
        MS1_DUMMY,
        "none on `mnemonic ms-shares`",
        "ms-shares split --from ms1=",
    );
    assert_eq!(code, 64);
}

#[test]
fn rtk5f_slip39_split_xprv() {
    from_row(
        &[
            "slip39",
            "split",
            "--group-threshold",
            "1",
            "--group",
            "3,2",
        ],
        "xprv",
        "--from phrase=-   (slip39 split reads phrase= or entropy=, not xprv=)",
        &[],
    );
}

#[test]
fn rtk5f_seedqr_decode_phrase() {
    from_row(
        &["seedqr", "decode"],
        "phrase",
        "--from seedqr=-   (seedqr decode reads seedqr= only, not phrase=)",
        &[],
    );
}

#[test]
fn rtk5f_derive_child_entropy() {
    from_row(
        &[
            "derive-child", "--application", "bip39", "--length", "12", "--index", "0",
            "--network", "signet",
        ],
        "entropy",
        "--from phrase=-   (derive-child reads phrase= or xprv=, not entropy=; mnemonic convert --from entropy=- --to phrase prints one)",
        &[],
    );
}

#[test]
fn rtk5f_addresses_ms1() {
    let arg = format!("ms1={MS1_DUMMY}");
    let (_, code) = assert_ms1_warned(
        &[
            "addresses",
            "--address-type",
            "p2wpkh",
            "--network",
            "signet",
            "--count",
            "1",
            "--from",
            &arg,
        ],
        MS1_DUMMY,
        "none on `mnemonic addresses`",
        "addresses --from ms1=",
    );
    assert_eq!(code, 64);
}

#[test]
fn rtk5f_restore_xprv() {
    from_row(
        &["restore", "--network", "signet"],
        "xprv",
        "--from phrase=-   (restore reads phrase=, entropy=, ms1= or seedqr=, not xprv=)",
        &[],
    );
}

#[test]
fn rtk5f_verify_bundle_xprv() {
    from_row(
        &["verify-bundle", "--network", "signet"],
        "xprv",
        "--from phrase=-   (verify-bundle reads phrase=, entropy=, ms1= or seedqr=, not xprv=)",
        &[],
    );
}

#[test]
fn rtk5f_verify_nonce_xprv() {
    from_row(
        &["verify-nonce", "--psbt", "arch-no-such.psbt"],
        "xprv",
        "--from phrase=-   (verify-nonce reads phrase=, entropy=, ms1= or seedqr=, not xprv=)",
        &[],
    );
}

#[test]
fn rtk5f_xpub_search_address_of_seed_xprv() {
    from_row(
        &[
            "xpub-search", "address-of-seed", "--target-address", ADDR, "--network", "signet",
            "--from", "phrase=@env:ARCH_P2",
        ],
        "xprv",
        "--from phrase=-   (xpub-search address-of-seed reads phrase=, entropy=, ms1= or seedqr=, not xprv=)",
        &[("ARCH_P2", ARCH_P2)],
    );
}

#[test]
fn rtk5f_word_card_phrase() {
    from_row(
        &["word-card"],
        "phrase",
        "none on `mnemonic word-card`; see `mnemonic word-card --help`",
        &[],
    );
}

#[test]
fn rtk5f_bundle_phrase() {
    from_row(
        &["bundle", "--network", "signet"],
        "phrase",
        "none on `mnemonic bundle`; see `mnemonic bundle --help`",
        &[],
    );
}

#[test]
fn rtk5f_inspect_phrase() {
    from_row(
        &["inspect"],
        "phrase",
        "none on `mnemonic inspect`; see `mnemonic inspect --help`",
        &[],
    );
}

#[test]
fn rtk5f_xpub_search_path_of_xpub_phrase() {
    from_row(
        &["xpub-search", "path-of-xpub"],
        "phrase",
        "none on `mnemonic xpub-search path-of-xpub`; see `mnemonic xpub-search path-of-xpub --help`",
        &[],
    );
}

#[test]
fn rtk5f_no_verb_entropy() {
    from_row(
        &[],
        "entropy",
        "none on `mnemonic`; see `mnemonic --help`",
        &[],
    );
}

#[test]
fn rtk5f_bundle_shapeless_from() {
    assert_channel_row(
        &["bundle", "--network", "signet", "--from", PHRASE],
        PHRASE,
        "none on `mnemonic bundle`; see `mnemonic bundle --help`",
        "--from phrase=-",
        &[],
    );
}

#[test]
fn rtk5f_no_verb_shapeless_from() {
    assert_channel_row(
        &["--from", PHRASE],
        PHRASE,
        "none on `mnemonic`; see `mnemonic --help`",
        "--from phrase=-",
        &[],
    );
}

#[test]
fn rtk5f_convert_unchanged() {
    // Guard: `convert` reads every form, so its channel is the typed token.
    let v = val("xprv");
    let arg = format!("xprv={v}");
    assert_refused(
        &[
            "convert",
            "--to",
            "fingerprint",
            "--scheme",
            "bip84",
            "--network",
            "signet",
            "--from",
            &arg,
        ],
        v,
        "--from xprv=-",
        "convert --from xprv=",
    );
}

/// The refusal's own printed channel line, from a run of `args`.
fn printed_channel(args: &[&str], envs: &[(&str, &str)]) -> String {
    let (_, stderr, code) = run_with(args, "", envs);
    assert_eq!(code, EXIT_REFUSED, "{args:?}:\n{stderr}");
    stderr
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("--from ") || l.starts_with("none on "))
        .unwrap_or_else(|| panic!("{args:?}: no channel line:\n{stderr}"))
        .to_string()
}

/// `accepted` = exit is not 64 and no stderr line is a form rejection.
fn accepted(code: i32, stderr: &str) -> bool {
    let rej = regex::Regex::new(
        "recognized HRP prefix|only accepts|accepts only|not a seed|not supported by|must be xprv=|unexpected argument|word count|got [0-9]+ words",
    )
    .unwrap();
    code != 64 && !stderr.lines().any(|l| rej.is_match(l))
}

/// Port of the architect's `tkfrom-matrix2.sh` (R-tk5): for every V x token
/// except `verify-bundle`, `--from t=-` with a valid value on stdin is
/// accepted iff t is in FORMS(V); then each printed channel and hint is run
/// the same way and must be accepted. `verify-bundle` is excluded from the run
/// half (no template cards here); the unit test
/// `rtk5f_verify_bundle_forms_match_restore_nodes` pins its form set.
#[test]
fn rtk5f_from_matrix_accept_iff_in_forms() {
    const TOKENS: [&str; 9] = [
        "phrase",
        "entropy",
        "ms1",
        "xprv",
        "wif",
        "bip38",
        "electrum-phrase",
        "seedqr",
        "minikey",
    ];
    let all = &TOKENS[..];
    let rd = &["phrase", "entropy", "ms1", "seedqr"][..];
    let xp = &["phrase", "entropy", "seedqr", "electrum-phrase", "xpub"][..];
    let ph = &["phrase"][..];
    let phe = &["phrase", "entropy"][..];
    let none: &[&str] = &[];
    // (V args, accepted forms)
    let rows: Vec<(Vec<&str>, &[&str])> = vec![
        (vec!["seed-xor", "split", "--shares", "2"], ph),
        (vec!["final-word"], ph),
        (vec!["seedqr", "encode"], ph),
        (vec!["seedqr", "decode"], &["seedqr"][..]),
        (
            vec!["ms-shares", "split", "--threshold", "2", "--shares", "3"],
            phe,
        ),
        (
            vec![
                "slip39",
                "split",
                "--group-threshold",
                "1",
                "--group",
                "3,2",
            ],
            phe,
        ),
        (
            vec![
                "derive-child",
                "--application",
                "bip39",
                "--length",
                "12",
                "--index",
                "0",
                "--network",
                "signet",
            ],
            &["phrase", "xprv"][..],
        ),
        (
            vec![
                "addresses",
                "--address-type",
                "p2wpkh",
                "--network",
                "signet",
                "--count",
                "1",
            ],
            xp,
        ),
        (
            vec![
                "convert",
                "--to",
                "fingerprint",
                "--scheme",
                "bip84",
                "--network",
                "signet",
            ],
            all,
        ),
        (vec!["restore", "--network", "signet"], rd),
        (vec!["verify-nonce", "--psbt", "arch-no-such.psbt"], rd),
        (
            vec![
                "xpub-search",
                "address-of-seed",
                "--target-address",
                ADDR,
                "--network",
                "signet",
                "--from",
                "phrase=@env:ARCH_P2",
            ],
            rd,
        ),
        (vec!["word-card"], none),
        (vec!["bundle", "--network", "signet"], none),
        (vec!["inspect"], none),
        (vec!["seed-xor", "combine", "--shares", "2"], none),
        (vec!["xpub-search", "path-of-xpub"], none),
        (vec![], none),
    ];
    let envs = [("ARCH_P2", ARCH_P2)];
    let stdin_for = |v: &[&str], t: &str| -> String {
        let s = if v == ["final-word"] && t == "phrase" {
            P11
        } else {
            val(t)
        };
        format!("{s}\n")
    };
    let mut cells = 0;
    for (v, forms) in &rows {
        for t in TOKENS {
            // The typed form, with the value on stdin.
            let mut a = v.clone();
            let from = format!("{t}=-");
            a.extend_from_slice(&["--from", &from]);
            let (_, err, code) = run_with(&a, &stdin_for(v, t), &envs);
            assert_eq!(
                accepted(code, &err),
                forms.contains(&t),
                "{v:?} --from {t}=-: rc {code}\n{err}"
            );
            // An ms1 value on argv is warned about, not refused (Batch 5b).
            if t == "ms1" {
                let arg = format!("ms1={}", val(t));
                let mut r = v.clone();
                r.extend_from_slice(&["--from", &arg]);
                let (_, warning, rc) = run_with(&r, "", &envs);
                assert!(
                    warning.starts_with("warning: argument ")
                        && warning.contains("looks like a secret (an ms1 share)"),
                    "{v:?}: {warning}"
                );
                assert_eq!(rc, code, "{v:?}: argv and stdin disagree: {warning}");
                cells += 1;
                continue;
            }
            // The refusal for a value on argv; run what it prints.
            let arg = format!("{t}={}", val(t));
            let mut r = v.clone();
            r.extend_from_slice(&["--from", &arg]);
            let ch = printed_channel(&r, &envs);
            if let Some(rest) = ch.strip_prefix("none on ") {
                // `none on `mnemonic V`; see `mnemonic V --help``
                let help = rest.rsplit('`').nth(1).unwrap();
                let words: Vec<&str> = help.split(' ').skip(1).collect();
                let (_, e, c) = run_with(&words, "", &[]);
                assert_eq!(c, 0, "{ch}: {e}");
            } else {
                let form = ch.split_whitespace().nth(1).unwrap().to_string();
                let ft = form.trim_end_matches("=-");
                let mut a = v.clone();
                a.extend_from_slice(&["--from", &form]);
                let stdin = {
                    let s = if v.as_slice() == ["final-word"] && ft == "phrase" {
                        P11
                    } else {
                        val(ft)
                    };
                    format!("{s}\n")
                };
                let (_, e, c) = run_with(&a, &stdin, &envs);
                assert!(accepted(c, &e), "{v:?} printed `{ch}`: rc {c}\n{e}");
                if let Some(h) = ch.split("; mnemonic convert ").nth(1) {
                    let h = h.trim_end_matches(')').trim_end_matches(" prints one");
                    let mut words: Vec<&str> = vec!["convert"];
                    words.extend(h.split(' '));
                    let (o, e, c) = run_with(&words, &format!("{}\n", val(t)), &[]);
                    assert!(c == 0 && o.contains("phrase: "), "hint `{h}`: rc {c}\n{e}");
                }
            }
            cells += 1;
        }
    }
    assert_eq!(cells, 18 * 9);
}
