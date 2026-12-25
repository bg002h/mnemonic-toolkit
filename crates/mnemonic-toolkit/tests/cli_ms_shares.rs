//! ms K-of-N v0.2 Phase 3 Task 3.2 — CLI tests for `mnemonic ms-shares`.
//!
//! Realizes `design/SPEC_ms_v0_2_kofn.md` §4 (toolkit `mnemonic ms-shares`):
//!   - `split --from phrase=/entropy= --threshold K --shares N` → N ms1 shares.
//!   - `combine --share ... --to phrase|entropy|ms1` → recovered secret.
//!   - language survives a mnem split→combine (the wire language rides the
//!     secret-at-S bytes; `--to phrase` re-renders in the card language).
//!   - the combine→bundle composition the cycle is for (`combine --to entropy`
//!     piped into `bundle --slot @0.entropy=`).
//!
//! Mirrors `cli_slip39_happy_paths.rs` at parallel shape (split-or-combine
//! split into two helpers; positional-share-free `--share` repeating grammar).

use assert_cmd::Command;

const ABANDON_12: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

const ENTROPY_16_ZEROS_HEX: &str = "00000000000000000000000000000000";
const ENTROPY_32_ZEROS_HEX: &str =
    "0000000000000000000000000000000000000000000000000000000000000000";

fn split(args: &[&str]) -> (String, String, i32) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .arg("ms-shares")
        .arg("split")
        .args(args)
        .output()
        .unwrap();
    (
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
        out.status.code().unwrap_or(-1),
    )
}

fn combine(args: &[&str]) -> (String, String, i32) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .arg("ms-shares")
        .arg("combine")
        .args(args)
        .output()
        .unwrap();
    (
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
        out.status.code().unwrap_or(-1),
    )
}

/// Parse split's stdout into Vec<String> (one share per line; trailing newline).
fn parse_shares(stdout: &str) -> Vec<String> {
    stdout.lines().map(|l| l.to_string()).collect()
}

/// P3 (SPEC_constellation_cli_uniformity 6c): split text shares are UNBROKEN by
/// default, and the `--json` shares stay unbroken too (SPEC §6 invariant). The
/// grouped→combine round-trip is covered by
/// `ms_shares_split_2_of_3_entropy_round_trip` (combine strips on intake).
///
/// **This test pinned the retired space/5 default and is rewritten, not
/// deleted.** Its `--json` half is untouched — that invariant predates P3 and
/// is unaffected by it — and an explicit `--group-size 5` leg is added so the
/// flip cannot be mistaken for the capability being removed.
#[test]
fn ms_shares_split_default_unbroken_text_json_unbroken() {
    let from_arg = format!("entropy={ENTROPY_32_ZEROS_HEX}");
    // Default text: each share line is UNBROKEN.
    let (text, _e, exit) = split(&["--from", &from_arg, "--threshold", "2", "--shares", "3"]);
    assert_eq!(exit, 0);
    let first = text.lines().next().unwrap();
    assert!(
        !first.contains(' '),
        "P3 6c: the default is unbroken; got {first:?}"
    );
    // The capability is unchanged -- only the default moved.
    let (grouped, _eg, exitg) = split(&[
        "--from",
        &from_arg,
        "--threshold",
        "2",
        "--shares",
        "3",
        "--group-size",
        "5",
    ]);
    assert_eq!(exitg, 0);
    assert_eq!(
        grouped.lines().next().unwrap().chars().nth(5),
        Some(' '),
        "--group-size 5 must still space-group"
    );
    // --json shares are UNBROKEN.
    let (json, _e2, exit2) = split(&[
        "--from",
        &from_arg,
        "--threshold",
        "2",
        "--shares",
        "3",
        "--json",
    ]);
    assert_eq!(exit2, 0);
    let v: serde_json::Value = serde_json::from_str(json.trim()).unwrap();
    for s in v["shares"].as_array().unwrap() {
        let sh = s.as_str().unwrap();
        assert!(
            !sh.contains(' ') && !sh.contains('-'),
            "--json share must be unbroken: {sh:?}"
        );
    }
}

#[test]
fn ms_shares_split_2_of_3_entropy_round_trip() {
    let from_arg = format!("entropy={ENTROPY_32_ZEROS_HEX}");
    let (stdout, _stderr, exit) =
        split(&["--from", &from_arg, "--threshold", "2", "--shares", "3"]);
    assert_eq!(exit, 0, "split exit; stdout={stdout:?}");
    let shares = parse_shares(&stdout);
    assert_eq!(shares.len(), 3, "expected 3 shares; got {shares:?}");
    // Any 2 of 3 recombine. Default --to phrase, but entropy source → entropy
    // recovers via --to entropy.
    let (recovered, _stderr2, exit2) = combine(&[
        "--share", &shares[0], "--share", &shares[2], "--to", "entropy",
    ]);
    assert_eq!(exit2, 0, "combine exit; recovered={recovered:?}");
    assert_eq!(recovered.lines().next().unwrap(), ENTROPY_32_ZEROS_HEX);
}

#[test]
fn ms_shares_split_emits_n_shares_one_per_line_trailing_newline() {
    let from_arg = format!("entropy={ENTROPY_16_ZEROS_HEX}");
    let (stdout, _stderr, exit) =
        split(&["--from", &from_arg, "--threshold", "3", "--shares", "5"]);
    assert_eq!(exit, 0);
    assert!(
        stdout.ends_with('\n'),
        "stdout must end with newline; got {stdout:?}"
    );
    let shares = parse_shares(&stdout);
    assert_eq!(shares.len(), 5);
    assert!(
        shares.iter().all(|s| s.starts_with("ms1")),
        "all ms1: {shares:?}"
    );
}

#[test]
fn ms_shares_split_english_phrase_combine_to_phrase() {
    let from_arg = format!("phrase={ABANDON_12}");
    let (stdout, _stderr, exit) =
        split(&["--from", &from_arg, "--threshold", "2", "--shares", "3"]);
    assert_eq!(exit, 0);
    let shares = parse_shares(&stdout);
    assert_eq!(shares.len(), 3);
    // English phrase source: default --to phrase recovers the phrase.
    let (recovered, _, exit2) = combine(&["--share", &shares[0], "--share", &shares[1]]);
    assert_eq!(exit2, 0, "combine; recovered={recovered:?}");
    assert_eq!(recovered.lines().next().unwrap(), ABANDON_12);
}

#[test]
fn ms_shares_split_phrase_combine_to_entropy() {
    let from_arg = format!("phrase={ABANDON_12}");
    let (stdout, _stderr, exit) =
        split(&["--from", &from_arg, "--threshold", "2", "--shares", "2"]);
    assert_eq!(exit, 0);
    let shares = parse_shares(&stdout);
    let (recovered, _, exit2) = combine(&[
        "--share", &shares[0], "--share", &shares[1], "--to", "entropy",
    ]);
    assert_eq!(exit2, 0);
    // 12-word abandon-about = all-zero 16-byte entropy.
    assert_eq!(recovered.lines().next().unwrap(), ENTROPY_16_ZEROS_HEX);
}

#[test]
fn ms_shares_japanese_split_combine_preserves_language() {
    // Non-English mnem: the wordlist language rides the secret-at-S wire bytes
    // (Payload::Mnem). combine --to phrase must reconstruct the JA phrase, NOT
    // an English-defaulted one.
    let ja = bip39::Mnemonic::from_entropy_in(bip39::Language::Japanese, &[0u8; 16])
        .unwrap()
        .to_string();
    let from_arg = format!("phrase={ja}");
    let (stdout, _stderr, exit) = split(&[
        "--from",
        &from_arg,
        "--language",
        "japanese",
        "--threshold",
        "2",
        "--shares",
        "3",
    ]);
    assert_eq!(exit, 0, "split; stdout={stdout:?}");
    let shares = parse_shares(&stdout);
    assert_eq!(shares.len(), 3);
    // No --language on combine: the language must come from the card (mnem),
    // not the CLI default.
    let (recovered, _, exit2) = combine(&[
        "--share", &shares[0], "--share", &shares[2], "--to", "phrase",
    ]);
    assert_eq!(exit2, 0, "combine; recovered={recovered:?}");
    assert_eq!(recovered.lines().next().unwrap(), ja);
}

#[test]
fn ms_shares_combine_to_ms1_recovers_single_string() {
    // combine --to ms1: the recovered secret re-encodes to a v0.1 single-string
    // ms1 (threshold 0). For an English phrase source it's an entr ms1.
    let from_arg = format!("phrase={ABANDON_12}");
    let (stdout, _, exit) = split(&["--from", &from_arg, "--threshold", "2", "--shares", "3"]);
    assert_eq!(exit, 0);
    let shares = parse_shares(&stdout);
    let (recovered, _, exit2) = combine(&[
        "--share",
        &shares[0],
        "--share",
        &shares[1],
        "--to",
        "ms1",
        "--group-size",
        "0",
    ]);
    assert_eq!(exit2, 0, "combine --to ms1; recovered={recovered:?}");
    let ms1 = recovered.lines().next().unwrap();
    assert!(ms1.starts_with("ms1"), "recovered ms1: {ms1:?}");
    // The recovered single-string ms1 must itself decode back to the phrase via
    // `convert --from ms1 --to phrase`.
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(["convert", "--from", &format!("ms1={ms1}"), "--to", "phrase"])
        .output()
        .unwrap();
    assert_eq!(out.status.code().unwrap_or(-1), 0, "convert exit");
    let phrase = String::from_utf8(out.stdout).unwrap();
    // `convert` emits a labeled `phrase: <mnemonic>` line.
    assert!(
        phrase.contains(ABANDON_12),
        "recovered ms1 must convert back to the phrase; got {phrase:?}"
    );
}

#[test]
fn ms_shares_combine_to_entropy_composes_into_bundle() {
    // The composition the cycle is for: split a secret, recombine via
    // `combine --to entropy`, feed the recovered entropy into `bundle` as a
    // slot source → a valid 3-card bundle. (NOTE: `bundle` has no `ms1` slot
    // subkey; the realizable seed-overlay subkeys are `entropy`/`phrase`.)
    let from_arg = format!("entropy={ENTROPY_16_ZEROS_HEX}");
    let (stdout, _, exit) = split(&["--from", &from_arg, "--threshold", "2", "--shares", "3"]);
    assert_eq!(exit, 0);
    let shares = parse_shares(&stdout);
    let (recovered, _, exit2) = combine(&[
        "--share", &shares[1], "--share", &shares[2], "--to", "entropy",
    ]);
    assert_eq!(exit2, 0);
    let entropy_hex = recovered.lines().next().unwrap();
    assert_eq!(entropy_hex, ENTROPY_16_ZEROS_HEX);

    // Feed into bundle as a seed-overlay entropy slot.
    let slot = format!("@0.entropy={entropy_hex}");
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--scheme",
            "bip84",
            "--slot",
            &slot,
        ])
        .output()
        .unwrap();
    let b_stdout = String::from_utf8(out.stdout).unwrap();
    let b_stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(
        out.status.code().unwrap_or(-1),
        0,
        "bundle exit; stdout={b_stdout:?} stderr={b_stderr:?}"
    );
    // A valid bundle emits ms1/mk1/md1 lines.
    assert!(
        b_stdout.contains("ms1"),
        "bundle stdout has ms1: {b_stdout:?}"
    );
    assert!(
        b_stdout.contains("mk1"),
        "bundle stdout has mk1: {b_stdout:?}"
    );
    assert!(
        b_stdout.contains("md1"),
        "bundle stdout has md1: {b_stdout:?}"
    );
}

#[test]
fn ms_shares_split_emits_private_key_material_advisory() {
    let from_arg = format!("entropy={ENTROPY_16_ZEROS_HEX}");
    let (_stdout, stderr, exit) =
        split(&["--from", &from_arg, "--threshold", "2", "--shares", "3"]);
    assert_eq!(exit, 0);
    // OutputClass::PrivateKeyMaterial advisory fires unconditionally (Cycle B P1).
    assert!(
        stderr.to_lowercase().contains("secret") || stderr.contains("private"),
        "split must emit a PrivateKeyMaterial advisory; got stderr={stderr:?}"
    );
}

#[test]
fn ms_shares_combine_emits_private_key_material_advisory() {
    let from_arg = format!("entropy={ENTROPY_16_ZEROS_HEX}");
    let (stdout, _, exit) = split(&["--from", &from_arg, "--threshold", "2", "--shares", "2"]);
    assert_eq!(exit, 0);
    let shares = parse_shares(&stdout);
    let (_recovered, stderr, exit2) = combine(&[
        "--share", &shares[0], "--share", &shares[1], "--to", "entropy",
    ]);
    assert_eq!(exit2, 0);
    assert!(
        stderr.to_lowercase().contains("secret") || stderr.contains("private"),
        "combine must emit a PrivateKeyMaterial advisory; got stderr={stderr:?}"
    );
}

#[test]
fn ms_shares_split_inline_from_emits_argv_advisory() {
    let from_arg = format!("entropy={ENTROPY_16_ZEROS_HEX}");
    let (_stdout, stderr, exit) =
        split(&["--from", &from_arg, "--threshold", "2", "--shares", "3"]);
    assert_eq!(exit, 0);
    // Inline (non-stdin) --from value emits an argv-leakage advisory.
    assert!(
        stderr.contains("argv") || stderr.contains("cmdline") || stderr.contains("--from"),
        "inline --from should warn argv-leak; got stderr={stderr:?}"
    );
}

// ── I1: language-loss advisory on `combine --to entropy` (P3-R0) ────────────

/// Helper: split a Japanese all-zero 16-byte seed into 2-of-3 mnem shares.
fn japanese_2_of_3_shares() -> Vec<String> {
    let ja = bip39::Mnemonic::from_entropy_in(bip39::Language::Japanese, &[0u8; 16])
        .unwrap()
        .to_string();
    let from_arg = format!("phrase={ja}");
    let (stdout, _stderr, exit) = split(&[
        "--from",
        &from_arg,
        "--language",
        "japanese",
        "--threshold",
        "2",
        "--shares",
        "3",
    ]);
    assert_eq!(exit, 0, "split; stdout={stdout:?}");
    parse_shares(&stdout)
}

#[test]
fn ms_shares_combine_to_entropy_japanese_emits_language_advisory() {
    // `--to entropy` drops the wordlist language carried by the mnem shares.
    // Mirror slip39: emit the non-English seed advisory keyed off the RECOVERED
    // payload's language (japanese here, NOT the --language flag default).
    let shares = japanese_2_of_3_shares();
    let (_recovered, stderr, exit) = combine(&[
        "--share", &shares[0], "--share", &shares[2], "--to", "entropy",
    ]);
    assert_eq!(exit, 0, "combine; stderr={stderr:?}");
    // The advisory names the language + warns about a DIFFERENT wallet.
    assert!(
        stderr.contains("japanese") && stderr.contains("DIFFERENT"),
        "combine --to entropy of a JA set must emit the non-English seed advisory; \
         got stderr={stderr:?}"
    );
}

#[test]
fn ms_shares_combine_to_phrase_japanese_no_language_advisory() {
    // `--to phrase` re-renders the card language → no language is lost → no advisory.
    let shares = japanese_2_of_3_shares();
    let (_recovered, stderr, exit) = combine(&[
        "--share", &shares[0], "--share", &shares[2], "--to", "phrase",
    ]);
    assert_eq!(exit, 0, "combine; stderr={stderr:?}");
    assert!(
        !stderr.contains("DIFFERENT seed"),
        "combine --to phrase preserves the language → NO language advisory; \
         got stderr={stderr:?}"
    );
}

#[test]
fn ms_shares_combine_to_ms1_japanese_no_language_advisory() {
    // `--to ms1` re-encodes the mnem card (payload_kind Mnem + language) → the
    // wire bytes keep the language → no advisory.
    let shares = japanese_2_of_3_shares();
    let (_recovered, stderr, exit) =
        combine(&["--share", &shares[0], "--share", &shares[2], "--to", "ms1"]);
    assert_eq!(exit, 0, "combine; stderr={stderr:?}");
    assert!(
        !stderr.contains("DIFFERENT seed"),
        "combine --to ms1 preserves the language → NO language advisory; \
         got stderr={stderr:?}"
    );
}

#[test]
fn ms_shares_combine_to_entropy_english_no_language_advisory() {
    // An English / entr share-set has no wordlist language to lose → no advisory.
    let from_arg = format!("entropy={ENTROPY_16_ZEROS_HEX}");
    let (stdout, _, exit) = split(&["--from", &from_arg, "--threshold", "2", "--shares", "3"]);
    assert_eq!(exit, 0);
    let shares = parse_shares(&stdout);
    let (_recovered, stderr, exit2) = combine(&[
        "--share", &shares[0], "--share", &shares[1], "--to", "entropy",
    ]);
    assert_eq!(exit2, 0);
    assert!(
        !stderr.contains("DIFFERENT seed"),
        "English/entr combine --to entropy must NOT emit a language advisory; \
         got stderr={stderr:?}"
    );
}

// ── I2: friendly prose for codex32 share errors (P3-R0) ─────────────────────

#[test]
fn ms_shares_combine_too_few_shares_renders_prose_not_debug() {
    // 1 share of a 2-of-3 set → codex32 ThresholdNotPassed. Must render prose
    // ("not enough shares: have 1, need 2"), NOT the Debug dump
    // `ThresholdNotPassed { threshold: 2, n_shares: 1 }`.
    let from_arg = format!("entropy={ENTROPY_16_ZEROS_HEX}");
    let (stdout, _, exit) = split(&["--from", &from_arg, "--threshold", "2", "--shares", "3"]);
    assert_eq!(exit, 0);
    let shares = parse_shares(&stdout);
    let (_recovered, stderr, exit2) = combine(&["--share", &shares[0], "--to", "entropy"]);
    assert_ne!(
        exit2, 0,
        "too-few shares must be an error; stderr={stderr:?}"
    );
    assert!(
        stderr.contains("not enough shares"),
        "too-few shares must render prose; got stderr={stderr:?}"
    );
    assert!(
        !stderr.contains("ThresholdNotPassed") && !stderr.contains('{'),
        "must NOT Debug-dump the variant; got stderr={stderr:?}"
    );
}

#[test]
fn ms_shares_combine_duplicate_share_renders_prose_not_debug() {
    // The same share twice → codex32 RepeatedIndex(Fe(..)). Must render prose
    // ("repeated"), NOT `RepeatedIndex(Fe(0))`.
    let from_arg = format!("entropy={ENTROPY_16_ZEROS_HEX}");
    let (stdout, _, exit) = split(&["--from", &from_arg, "--threshold", "2", "--shares", "3"]);
    assert_eq!(exit, 0);
    let shares = parse_shares(&stdout);
    let (_recovered, stderr, exit2) = combine(&[
        "--share", &shares[0], "--share", &shares[0], "--to", "entropy",
    ]);
    assert_ne!(
        exit2, 0,
        "duplicate share must be an error; stderr={stderr:?}"
    );
    assert!(
        stderr.contains("repeated"),
        "duplicate share must render 'repeated'-class prose; got stderr={stderr:?}"
    );
    assert!(
        !stderr.contains("RepeatedIndex") && !stderr.contains("Fe("),
        "must NOT Debug-dump RepeatedIndex(Fe(..)); got stderr={stderr:?}"
    );
}

#[test]
fn ms_shares_split_rejects_bad_threshold() {
    // --threshold 1 is outside 2..=9 → InvalidThreshold → BadInput exit 1.
    let from_arg = format!("entropy={ENTROPY_16_ZEROS_HEX}");
    let (_stdout, _stderr, exit) =
        split(&["--from", &from_arg, "--threshold", "1", "--shares", "3"]);
    assert_ne!(exit, 0, "threshold=1 must be rejected");
}

#[test]
fn ms_shares_split_rejects_shares_below_threshold() {
    // --shares 2 < --threshold 3 → InvalidShareCount.
    let from_arg = format!("entropy={ENTROPY_16_ZEROS_HEX}");
    let (_stdout, _stderr, exit) =
        split(&["--from", &from_arg, "--threshold", "3", "--shares", "2"]);
    assert_ne!(exit, 0, "shares < threshold must be rejected");
}

/// A 2-of-2 pair of the all-zero 12-word test phrase.
const SHARE_1: &str = "ms127zjfqgdf25hm4uqs4uc7rdgmja69mtgctc0uf6h5sem3k7";
const SHARE_2: &str = "ms127zjfpu9tml0agrq3grdys9uak52eavudva88s5lhq5uk72";

/// ms parity (bug hunt 2026-11-25 ms#1): a set that does not combine names the
/// share whose checksum fails, by its number, before the unchanged error.
#[test]
fn combine_names_the_share_that_does_not_pass() {
    let cases = [
        // One symbol wrong.
        (
            "ms127zjfpu9tml0agrq3grdys9uak52eavudva88s5lhq5uk7q",
            "does not pass its checksum; `mnemonic repair --in FILE` (that share alone, in \
             FILE) can propose a correction, as an unverified candidate",
        ),
        // Ten symbols wrong.
        (
            "ms127zjfpu9tml0agrq3qqqqqqqqqq2eavudva88s5lhq5uk72",
            "does not pass its checksum, with more errors than `mnemonic repair` can correct",
        ),
        (
            "ms127zjfpu9tml0agrq3grdys9uak52eavudva88s5lhq5uk7b",
            "holds a character that is not in the codex32 alphabet (b, i, o or 1 among them), \
             which `mnemonic repair` does not correct; check that character against the share",
        ),
        ("hello", "is not an ms1 share string"),
    ];
    for (bad, what) in cases {
        let (stdout, stderr, exit) = combine(&["--share", SHARE_1, "--share", bad]);
        assert_eq!(exit, 2, "{bad}: {stderr}");
        assert_eq!(stdout, "", "{bad}");
        let lines: Vec<&str> = stderr.lines().collect();
        let note = format!("note: share 2 of 2 {what}");
        let at = lines.iter().position(|l| *l == note);
        let error = lines.iter().position(|l| l.starts_with("error: "));
        assert!(at.is_some() && at < error, "{bad}: {stderr}");
        assert_eq!(
            lines
                .iter()
                .filter(|l| l.starts_with("note: share "))
                .count(),
            1,
            "{bad}: the sound share gets no note: {stderr}"
        );
        // The argv warnings count characters; no line may quote a share.
        assert!(!stderr.contains(bad), "{bad}: {stderr}");
        assert!(!stderr.contains(SHARE_1), "{stderr}");
    }
}

/// The number is the place among the `--share` values given: an empty one
/// still counts, or the note names the neighbour of the damaged share.
#[test]
fn combine_share_note_counts_an_empty_value() {
    let bad = format!("{}q", &SHARE_2[..SHARE_2.len() - 1]);
    let (_, stderr, exit) = combine(&["--share", "", "--share", SHARE_1, "--share", &bad]);
    assert_eq!(exit, 2, "{stderr}");
    let notes: Vec<&str> = stderr
        .lines()
        .filter(|l| l.starts_with("note: share "))
        .collect();
    assert_eq!(notes.len(), 1, "{stderr}");
    assert!(
        notes[0].starts_with("note: share 3 of 3 does not pass"),
        "{stderr}"
    );
}

/// `--share -` reads ONE share. Two sound shares on stdin join into one string:
/// the error stands, and no note calls a share damaged.
#[test]
fn combine_share_note_is_silent_on_two_shares_in_one_value() {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["ms-shares", "combine", "--share", "-"])
        .write_stdin(format!("{SHARE_1}\n{SHARE_2}\n"))
        .output()
        .unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.lines().any(|l| l.starts_with("error: ")), "{stderr}");
    assert!(!stderr.contains("note: share "), "{stderr}");
}

/// `mnemonic repair` does not fill a `?` (`ms repair` does), so the note must
/// not send a `?` share to it.
#[test]
fn combine_share_note_does_not_offer_repair_for_a_question_mark() {
    let bad = format!("{}?", &SHARE_2[..SHARE_2.len() - 1]);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("share.txt");
    std::fs::write(&file, format!("{bad}\n")).unwrap();
    let repair = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["repair", "--in", file.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(repair.status.code(), Some(2), "repair refuses a `?`");

    let (_, stderr, exit) = combine(&["--share", SHARE_1, "--share", &bad]);
    assert_eq!(exit, 2, "{stderr}");
    let note = "note: share 2 of 2 holds a character that is not in the codex32 alphabet (b, i, o \
                or 1 among them), which `mnemonic repair` does not correct; check that character \
                against the share";
    assert!(stderr.lines().any(|l| l == note), "{stderr}");
}

/// The command the note prints proposes the right share.
#[test]
fn combine_share_note_command_runs() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("share.txt");
    std::fs::write(&file, format!("{}q\n", &SHARE_2[..SHARE_2.len() - 1])).unwrap();
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["repair", "--in", file.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(20));
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.lines().any(|l| l == SHARE_2), "{stdout}");
}

/// Daybreak G-2 (TK1DB-W2): byte-identical to ms-cli's passphrase note.
const DAYBREAK_PASSPHRASE_NOTE: &str = "note: these shares do not contain a BIP-39 passphrase. If you used one, back it up separately and check the recovered wallet.";

#[test]
fn daybreak_tk1_ms_shares_split_passphrase_note() {
    let from_arg = format!("entropy={ENTROPY_16_ZEROS_HEX}");
    for extra in [&[][..], &["--json"][..]] {
        let mut args = vec!["--from", &from_arg, "--threshold", "2", "--shares", "3"];
        args.extend_from_slice(extra);
        let (_stdout, stderr, exit) = split(&args);
        assert_eq!(exit, 0, "{extra:?}: split exits 0; stderr={stderr:?}");
        let n = stderr
            .lines()
            .filter(|l| *l == DAYBREAK_PASSPHRASE_NOTE)
            .count();
        assert_eq!(
            n, 1,
            "{extra:?}: the passphrase note once on stderr; got: {stderr}"
        );
        assert_eq!(
            stderr.lines().last().unwrap(),
            DAYBREAK_PASSPHRASE_NOTE,
            "{extra:?}: the note is the LAST stderr line; got: {stderr}"
        );
    }
}

#[test]
fn daybreak_tk1_ms_shares_combine_passphrase_note() {
    let from_arg = format!("entropy={ENTROPY_16_ZEROS_HEX}");
    for extra in [&[][..], &["--json"][..]] {
        let (stdout, _, exit) = split(&[
            "--from",
            &from_arg,
            "--threshold",
            "2",
            "--shares",
            "2",
            "--json",
        ]);
        assert_eq!(exit, 0);
        let v: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
        let shares: Vec<String> = v["shares"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().to_string())
            .collect();
        let mut args = vec![
            "--share", &shares[0], "--share", &shares[1], "--to", "entropy",
        ];
        args.extend_from_slice(extra);
        let (_out, stderr, exit2) = combine(&args);
        assert_eq!(exit2, 0, "{extra:?}: combine exits 0; stderr={stderr:?}");
        let n = stderr
            .lines()
            .filter(|l| *l == DAYBREAK_PASSPHRASE_NOTE)
            .count();
        assert_eq!(
            n, 1,
            "{extra:?}: the passphrase note once on stderr; got: {stderr}"
        );
        assert_eq!(
            stderr.lines().last().unwrap(),
            DAYBREAK_PASSPHRASE_NOTE,
            "{extra:?}: the note is the LAST stderr line; got: {stderr}"
        );
    }
}
