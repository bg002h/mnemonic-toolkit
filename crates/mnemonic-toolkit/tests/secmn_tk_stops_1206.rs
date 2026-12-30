//! RED rows for architect-secmn-stops-tk-1206 (secret M/N STOP rulings, group tk).

use assert_cmd::Command;

const VALID_MS1: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
const PHRASE12: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

fn mnemonic() -> Command {
    Command::cargo_bin("mnemonic").unwrap()
}

fn run(cmd: &mut Command) -> Run {
    let out = cmd.output().expect("spawn mnemonic");
    Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn run_stdin(cmd: &mut Command, input: &str) -> Run {
    let out = cmd
        .write_stdin(input.as_bytes().to_vec())
        .output()
        .expect("spawn");
    Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

// ── R1 tk-friendly-codex32-debug-one-char ──────────────────────────────────

#[test]
fn secmn_tk_codex32_mixed_case_withholds_char() {
    let mixed = format!("{}Q{}", &VALID_MS1[..12], &VALID_MS1[13..]);
    let r = run_stdin(
        mnemonic()
            .env("MNEMONIC_FORCE_TTY", "0")
            .args(["inspect", "--ms1", "-"]),
        &format!("{mixed}\n"),
    );
    assert_eq!(r.code, 2, "stderr: {}", r.stderr);
    assert_eq!(
        r.stderr,
        "error: ms1 codex32: mixed case (a codex32 string is all lower case or all upper case; input withheld)\n"
    );
}

#[test]
fn secmn_tk_codex32_invalid_char_withholds_char() {
    let bad = format!("{}b{}", &VALID_MS1[..12], &VALID_MS1[13..]);
    let r = run_stdin(
        mnemonic()
            .env("MNEMONIC_FORCE_TTY", "0")
            .args(["inspect", "--ms1", "-"]),
        &format!("{bad}\n"),
    );
    assert_eq!(r.code, 2, "stderr: {}", r.stderr);
    assert_eq!(
        r.stderr,
        "error: ms1 codex32: a character outside the codex32 alphabet (input withheld)\n"
    );
}

// ── R2 tk-bughunt-g2-x2-repair-env-sentinel (inspect half) ─────────────────

#[test]
fn secmn_tk_inspect_ms1_resolves_env_sentinel() {
    let r = run(mnemonic().env("SECMN_XCARD", VALID_MS1).args([
        "inspect",
        "--ms1",
        "@env:SECMN_XCARD",
    ]));
    assert_eq!(r.code, 0, "stderr: {}", r.stderr);
    assert!(r.stdout.contains("kind: ms1"), "stdout: {}", r.stdout);
    assert!(!r.stderr.contains("HRP"), "stderr: {}", r.stderr);
}

#[test]
fn secmn_tk_inspect_ms1_env_unset_matches_repair() {
    let r = run(mnemonic().env_remove("SECMN_UNSET_VAR").args([
        "inspect",
        "--ms1",
        "@env:SECMN_UNSET_VAR",
    ]));
    assert_eq!(r.code, 32, "stderr: {}", r.stderr);
    assert_eq!(
        r.stderr,
        "error: --ms1: env-var SECMN_UNSET_VAR referenced by sentinel is not set\n"
    );
}

// ── R3 tk-argv-guard-passphrase-remedy-stdin-taken ─────────────────────────

const PP_ENV_LINE: &str = "          --passphrase @env:VAR   (stdin is needed elsewhere on this command line; a single stdin cannot serve both)\n";

#[test]
fn secmn_tk_pp_remedy_env_when_stdin_taken() {
    let r = run(mnemonic().args([
        "convert",
        "--from",
        "phrase=-",
        "--passphrase",
        "hunter2",
        "--to",
        "fingerprint",
        "--scheme",
        "bip84",
    ]));
    assert_eq!(r.code, 8, "stderr: {}", r.stderr);
    assert!(r.stderr.contains(PP_ENV_LINE), "stderr: {}", r.stderr);
    assert!(
        !r.stderr.contains("--passphrase -   (stdin"),
        "stderr: {}",
        r.stderr
    );
    assert!(!r.stderr.contains("hunter2"));
}

#[test]
fn secmn_tk_pp_remedy_env_when_another_finding_takes_stdin() {
    let from = format!("phrase={PHRASE12}");
    let r = run(mnemonic().args([
        "convert",
        "--from",
        &from,
        "--passphrase",
        "hunter2",
        "--to",
        "fingerprint",
        "--scheme",
        "bip84",
    ]));
    assert_eq!(r.code, 8, "stderr: {}", r.stderr);
    assert!(
        r.stderr.contains("          --from phrase=-\n"),
        "stderr: {}",
        r.stderr
    );
    assert!(r.stderr.contains(PP_ENV_LINE), "stderr: {}", r.stderr);
}

#[test]
fn secmn_tk_bip38_remedy_env_when_stdin_taken() {
    let r = run(mnemonic().args([
        "convert",
        "--from",
        "bip38=-",
        "--bip38-passphrase",
        "hunter2",
        "--to",
        "wif",
    ]));
    assert_eq!(r.code, 8, "stderr: {}", r.stderr);
    assert!(
        r.stderr.contains("          --bip38-passphrase @env:VAR   (stdin is needed elsewhere on this command line; a single stdin cannot serve both)\n"),
        "stderr: {}",
        r.stderr
    );
}

#[test]
fn secmn_tk_pp_remedy_unchanged_when_stdin_free() {
    let r = run(mnemonic().args(["convert", "--from", "xpub=x", "--passphrase", "hunter2"]));
    assert_eq!(r.code, 8, "stderr: {}", r.stderr);
    assert!(
        r.stderr.contains(
            "          --passphrase -   (stdin; or --passphrase-stdin, or --passphrase @env:VAR)\n"
        ),
        "stderr: {}",
        r.stderr
    );
}

#[test]
fn secmn_tk_convert_stdin_collision_names_env_not_argv() {
    let r = run_stdin(
        mnemonic().args([
            "convert",
            "--from",
            "phrase=-",
            "--passphrase",
            "-",
            "--to",
            "fingerprint",
            "--scheme",
            "bip84",
        ]),
        &format!("{PHRASE12}\n"),
    );
    assert_eq!(r.code, 64, "stderr: {}", r.stderr);
    assert_eq!(
        r.stderr,
        "error: --passphrase - cannot coexist with --from <node>=- (a single stdin cannot serve both); use --passphrase @env:VAR instead\n"
    );
}

#[test]
fn secmn_tk_pp_env_remedy_runs_as_printed() {
    let r = run_stdin(
        mnemonic().env("SECMN_PP", "hunter2").args([
            "convert",
            "--from",
            "phrase=-",
            "--passphrase",
            "@env:SECMN_PP",
            "--to",
            "fingerprint",
            "--scheme",
            "bip84",
        ]),
        &format!("{PHRASE12}\n"),
    );
    assert_eq!(r.code, 0, "stderr: {}", r.stderr);
    assert_eq!(r.stdout, "fingerprint: ca2c62d2\n");
}

// ── R4 E6 / tk-unquoted-phrase-argv ────────────────────────────────────────

#[test]
fn secmn_tk_unquoted_phrase_window_refused() {
    let mut args = vec!["convert"];
    args.extend(PHRASE12.split(' '));
    let r = run(mnemonic().args(&args));
    assert_eq!(r.code, 8, "stderr: {}", r.stderr);
    assert!(
        r.stderr.starts_with(
            "mnemonic: arguments 2 through 13 on ARGV (unquoted) are a BIP-39 phrase. Nothing about them is printed here.\n"
        ),
        "stderr: {}",
        r.stderr
    );
    assert!(
        r.stderr.contains("          --from phrase=-\n"),
        "stderr: {}",
        r.stderr
    );
    assert!(r.stderr.contains("YOUR SHELL MAY HAVE KEPT THIS COMMAND"));
    assert!(!r.stderr.contains("abandon") && !r.stderr.contains(" about\n"));
}

#[test]
fn secmn_tk_unquoted_phrase_window_other_list() {
    let it = "abaco abaco abaco abaco abaco abaco abaco abaco abaco abaco abaco abete";
    let mut args = vec!["restore"];
    args.extend(it.split(' '));
    let r = run(mnemonic().args(&args));
    assert_eq!(r.code, 8, "stderr: {}", r.stderr);
    assert!(r
        .stderr
        .contains("arguments 2 through 13 on ARGV (unquoted) are a BIP-39 phrase"));
    assert!(!r.stderr.contains("abaco"));
}

#[test]
fn secmn_tk_eleven_words_not_a_window() {
    let mut args = vec!["convert"];
    args.extend(PHRASE12.split(' ').take(11));
    let r = run(mnemonic().args(&args));
    assert_eq!(r.code, 64, "stderr: {}", r.stderr);
    assert!(!r.stderr.contains("on ARGV"), "stderr: {}", r.stderr);
}

#[test]
fn secmn_tk_word_card_decode_words_not_a_window() {
    let mut args = vec!["word-card", "--decode"];
    args.extend(std::iter::repeat("abandon").take(16));
    let r = run(mnemonic().args(&args));
    assert_ne!(r.code, 8, "stderr: {}", r.stderr);
    assert!(!r.stderr.contains("on ARGV"), "stderr: {}", r.stderr);
}

#[test]
fn secmn_tk_window_override_admits() {
    let mut args = vec!["--allow-argv-secret", "convert"];
    args.extend(PHRASE12.split(' '));
    let r = run(mnemonic().args(&args));
    assert_eq!(r.code, 64, "stderr: {}", r.stderr);
    assert!(!r.stderr.contains("abandon"), "stderr: {}", r.stderr);
}

#[test]
fn secmn_tk_verb_word_not_in_window() {
    // `bundle` is a BIP-39 word; with 11 words after it there is no window.
    let mut args = vec!["bundle"];
    args.extend(PHRASE12.split(' ').take(11));
    let r = run(mnemonic().args(&args));
    assert_ne!(r.code, 8, "stderr: {}", r.stderr);
    assert!(!r.stderr.contains("on ARGV"), "stderr: {}", r.stderr);
}

#[test]
fn secmn_tk_verb_word_window_starts_after_verb() {
    let mut args = vec!["bundle"];
    args.extend(PHRASE12.split(' '));
    let r = run(mnemonic().args(&args));
    assert_eq!(r.code, 8, "stderr: {}", r.stderr);
    assert!(
        r.stderr.starts_with(
            "mnemonic: arguments 2 through 13 on ARGV (unquoted) are a BIP-39 phrase."
        ),
        "stderr: {}",
        r.stderr
    );
}

#[test]
fn secmn_tk_window_channel_is_slot_on_bundle_and_import_wallet() {
    for (verb, channel) in [
        ("bundle", "          --slot @N.phrase=-\n"),
        ("import-wallet", "          --slot @N.phrase=@env:VAR\n"),
    ] {
        let mut args = vec![verb];
        args.extend(PHRASE12.split(' '));
        let r = run(mnemonic().args(&args));
        assert_eq!(r.code, 8, "{verb} stderr: {}", r.stderr);
        assert!(r.stderr.contains(channel), "{verb} stderr: {}", r.stderr);
        assert!(!r.stderr.contains("none on"), "{verb} stderr: {}", r.stderr);
    }
}

#[test]
fn secmn_tk_unquoted_phrase_window_nfc_input() {
    use unicode_normalization::UnicodeNormalization;
    for lang in [
        bip39::Language::Korean,
        bip39::Language::Spanish,
        bip39::Language::French,
    ] {
        // Twelve list words whose stored (NFD) bytes differ from the NFC form
        // a holder types.
        let words: Vec<String> = lang
            .word_list()
            .iter()
            .map(|w| w.nfc().collect::<String>())
            .filter(|w| lang.find_word(w).is_none())
            .take(12)
            .collect();
        assert_eq!(words.len(), 12, "{lang:?}");
        let mut args = vec!["convert".to_string()];
        args.extend(words.iter().cloned());
        let r = run(mnemonic().args(&args));
        assert_eq!(r.code, 8, "{lang:?} stderr: {}", r.stderr);
        assert!(
            r.stderr.starts_with(
                "mnemonic: arguments 2 through 13 on ARGV (unquoted) are a BIP-39 phrase."
            ),
            "{lang:?} stderr: {}",
            r.stderr
        );
        assert!(words.iter().all(|w| !r.stderr.contains(w.as_str())));
    }
}

// ── s2 review additions ────────────────────────────────────────────────────

const IT12: &str = "abaco abaco abaco abaco abaco abaco abaco abaco abaco abaco abaco abete";

#[test]
fn secmn_tk_s2_bip38_stdin_collision_names_env_not_argv() {
    let r = run_stdin(
        mnemonic().args([
            "convert",
            "--from",
            "phrase=-",
            "--bip38-passphrase",
            "-",
            "--to",
            "wif",
        ]),
        &format!("{PHRASE12}\n"),
    );
    assert_eq!(r.code, 64, "stderr: {}", r.stderr);
    assert_eq!(
        r.stderr,
        "error: --bip38-passphrase - cannot coexist with --from <node>=- (a single stdin cannot serve both); use --bip38-passphrase @env:VAR instead\n"
    );
}

#[test]
fn secmn_tk_s2_remedy_env_when_bare_dash_takes_stdin() {
    let r = run(mnemonic().args([
        "convert",
        "--from",
        "xpub=x",
        "--passphrase",
        "-",
        "--bip38-passphrase",
        "hunter2",
    ]));
    assert_eq!(r.code, 8, "stderr: {}", r.stderr);
    assert!(
        r.stderr
            .contains("          --bip38-passphrase @env:VAR   (stdin is needed elsewhere"),
        "stderr: {}",
        r.stderr
    );
}

#[test]
fn secmn_tk_s2_remedy_env_when_stdin_flag_takes_stdin() {
    let r = run(mnemonic().args([
        "convert",
        "--from",
        "xpub=x",
        "--passphrase-stdin",
        "--bip38-passphrase",
        "hunter2",
    ]));
    assert_eq!(r.code, 8, "stderr: {}", r.stderr);
    assert!(
        r.stderr
            .contains("          --bip38-passphrase @env:VAR   (stdin is needed elsewhere"),
        "stderr: {}",
        r.stderr
    );
}

#[test]
fn secmn_tk_s2_earliest_run_wins_over_later_english_run() {
    // Italian run at argv 2..=13, a non-word, then an English run at 15..=26.
    let mut args = vec!["convert"];
    args.extend(IT12.split(' '));
    args.push("xyzzy");
    args.extend(PHRASE12.split(' '));
    let r = run(mnemonic().args(&args));
    assert_eq!(r.code, 8, "stderr: {}", r.stderr);
    assert!(
        r.stderr
            .starts_with("mnemonic: arguments 2 through 13 on ARGV (unquoted)"),
        "stderr: {}",
        r.stderr
    );
}

#[test]
fn secmn_tk_s2_earliest_run_wins_over_later_italian_run() {
    let mut args = vec!["convert"];
    args.extend(PHRASE12.split(' '));
    args.push("xyzzy");
    args.extend(IT12.split(' '));
    let r = run(mnemonic().args(&args));
    assert_eq!(r.code, 8, "stderr: {}", r.stderr);
    assert!(
        r.stderr
            .starts_with("mnemonic: arguments 2 through 13 on ARGV (unquoted)"),
        "stderr: {}",
        r.stderr
    );
}

#[test]
fn secmn_tk_s2_mixed_lists_are_not_a_window() {
    // 6 English + 6 Italian words (none shared): twelve BIP-39 words, no ONE list.
    let mut args = vec!["convert"];
    args.extend(["abandon"; 6]);
    args.extend(["abaco"; 6]);
    let r = run(mnemonic().args(&args));
    assert_ne!(r.code, 8, "stderr: {}", r.stderr);
    assert!(!r.stderr.contains("on ARGV"), "stderr: {}", r.stderr);
}

#[test]
fn secmn_tk_s2_window_normalises_case_and_padding() {
    let mut args = vec!["convert".to_string()];
    for w in PHRASE12.split(' ') {
        args.push(format!(" {} ", w.to_uppercase()));
    }
    let r = run(mnemonic().args(&args));
    assert_eq!(r.code, 8, "stderr: {}", r.stderr);
    assert!(
        r.stderr
            .contains("arguments 2 through 13 on ARGV (unquoted)"),
        "stderr: {}",
        r.stderr
    );
}
