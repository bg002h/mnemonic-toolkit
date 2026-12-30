//! Integration tests for `mnemonic repair --max-indel` — Phase 5 of the
//! m-format incorrect-length (indel) recovery cycle.
//!
//! Realizes `design/IMPLEMENTATION_PLAN_m_format_incorrect_length_recovery.md`
//! §3 Phase 5 + §4.3 (exit 0/5/2; --max-indel 0 regression; clap range; md1
//! refusal; --json shape; multi-group no-skip aggregation).
//!
//! **Ambiguous (exit 4) has NO integration cell here:** the BCH checksum
//! (13-symbol regular / 15-symbol long) makes a 2-distinct-recovered collision
//! within --max-indel ≤ 4 cryptographically unreachable with real vectors
//! (~2⁻⁶⁵). Exit-4 mapping is covered by the `indel_exit_code` unit test
//! (`src/repair.rs`) + the Phase-3 engine `recover_indel_reports_ambiguous`
//! test; the Ambiguous *emit* path is covered by a unit test in
//! `src/cmd/repair.rs`.
//!
//! Fixtures: known-valid m-format strings reused from `src/repair.rs::tests`
//! / `tests/cli_repair.rs`. `MNEMONIC_FORCE_TTY=1` is set on each command for
//! deterministic advisory behavior (mirrors `cli_repair.rs` convention).

use assert_cmd::Command;
use predicates::prelude::*;

const VALID_MS1: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
const MK1_C0: &str = "mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l";
const MK1_C1: &str =
    "mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn";

/// Remove the data-part char at data-index `i` (full-string index `3 + i`,
/// after the 3-char `xx1` prefix), simulating a dropped (too-short) char.
fn drop_data(s: &str, i: usize) -> String {
    let mut out = String::from(s);
    out.remove(3 + i);
    out
}

/// Insert char `c` at data-index `i` (full-string index `3 + i`), simulating
/// an added (too-long) char.
fn ins_data(s: &str, i: usize, c: char) -> String {
    let mut out = String::from(s);
    out.insert(3 + i, c);
    out
}

/// Replace the data-part char at data-index `i` (full-string index `3 + i`)
/// with the next char in the bech32 alphabet (cyclic), simulating a
/// substitution (wrong-but-in-place) transcription error.
fn flip_data(s: &str, i: usize) -> String {
    const BECH32_CHARSET: &[u8] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    let mut out: Vec<u8> = s.bytes().collect();
    let full_idx = 3 + i;
    let c = out[full_idx];
    let pos = BECH32_CHARSET
        .iter()
        .position(|&b| b == c)
        .expect("char in bech32 alphabet");
    out[full_idx] = BECH32_CHARSET[(pos + 1) % BECH32_CHARSET.len()];
    String::from_utf8(out).unwrap()
}

/// Build a command with the deterministic-advisory TTY env set.
fn cmd() -> Command {
    let mut c = Command::cargo_bin("mnemonic").unwrap();
    // P3 6d: single construction site for this file, so the argv override is
    // applied here once rather than at every caller.
    c.arg("--allow-argv-secret");
    c.env("MNEMONIC_FORCE_TTY", "1");
    c
}

/// Test 1 — ms1 too-long (one inserted data char) → exit 5; recovered string on stdout.
#[test]
fn ms1_too_long_recovers_exit_5() {
    let bad = ins_data(VALID_MS1, 10, 'q');
    cmd()
        .args(["repair", "--ms1", &bad, "--max-indel", "1"])
        .assert()
        .code(16)
        .stdout(predicate::str::contains(VALID_MS1));
}

/// Test 2 — ms1 too-short (one dropped data char) → exit 5; recovered string on stdout.
#[test]
fn ms1_too_short_recovers_exit_5() {
    let bad = drop_data(VALID_MS1, 1); // drop 'e' (non-'q' → BCH solves)
    cmd()
        .args(["repair", "--ms1", &bad, "--max-indel", "1"])
        .assert()
        .code(16)
        .stdout(predicate::str::contains(VALID_MS1));
}

/// Test 2b (ms-codec 0.2.1 regression, --max-indel half of architect scope D):
/// the `Ms1IndelOracle` also delegates to `ms_codec::decode_with_correction`, so
/// `repair --max-indel` was silently broken for 20/24/28/32-byte seeds pre-0.2.1
/// (every length-restored candidate's decode returned `TooManyErrors` →
/// `Unrecoverable` → exit 2, even for a recoverable single drop). One dropped
/// payload char at each length must now recover (exit 5). Fixtures via
/// `ms_codec::encode`. Companion to `cli_repair.rs::cell_12b` (substitution path).
#[test]
fn ms1_max_indel_recovers_all_entropy_lengths() {
    use ms_codec::{encode, Payload, Tag};
    for len in [20usize, 24, 28, 32] {
        let entropy: Vec<u8> = (0..len as u8).collect();
        let valid = encode(Tag::ENTR, &Payload::Entr(entropy)).expect("encode ms1");
        let bad = drop_data(&valid, 10); // drop one payload char → too-short
        cmd()
            .args(["repair", "--ms1", &bad, "--max-indel", "1"])
            .assert()
            .code(16)
            .stdout(predicate::str::contains(valid.as_str()));
    }
}

/// Test 3 — ms1 PREFIX dropped-'m' → exit 5 (proves the HrpMismatch trigger
/// amendment, §1.7). "s10entrs…" = VALID_MS1 with the leading 'm' gone.
#[test]
fn ms1_prefix_dropped_m_recovers_exit_5() {
    let bad = VALID_MS1.strip_prefix('m').unwrap(); // "s10entrs…"
    cmd()
        .args(["repair", "--ms1", bad, "--max-indel", "1"])
        .assert()
        .code(16)
        .stdout(predicate::str::contains(VALID_MS1));
}

/// Test 4 — mk1 multi-chunk, one corrupted (too-long) chunk → exit 5;
/// recovered chunk on stdout.
#[test]
fn mk1_multichunk_one_corrupted_recovers_exit_5() {
    let bad_c1 = ins_data(MK1_C1, 12, 'q');
    cmd()
        .args([
            "repair",
            "--mk1",
            MK1_C0,
            "--mk1",
            &bad_c1,
            "--max-indel",
            "1",
        ])
        .assert()
        .code(16)
        .stdout(predicate::str::contains(MK1_C1));
}

/// Test 5 — already-valid ms1 + --max-indel 1 → exit 0 (no indel needed; the
/// normal repair_card Ok path with zero corrections).
#[test]
fn ms1_already_valid_with_max_indel_exit_0() {
    cmd()
        .args(["repair", "--ms1", VALID_MS1, "--max-indel", "1"])
        .assert()
        .code(0)
        .stdout(predicate::str::contains(VALID_MS1));
}

/// Test 6 — unrecoverable: 3 inserted chars but --max-indel 1 → exit 2; stderr
/// cites the indel-unrecoverable message ("within --max-indel").
#[test]
fn ms1_unrecoverable_within_budget_exit_2() {
    // Three inserted chars (remove from high index first so the indices stay
    // valid as we splice). Use ins_data left-to-right at spread indices.
    let mut bad = ins_data(VALID_MS1, 10, 'q');
    bad = ins_data(&bad, 20, 'p');
    bad = ins_data(&bad, 30, 'z');
    cmd()
        .args(["repair", "--ms1", &bad, "--max-indel", "1"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("within --max-indel"));
}

/// Test 7 — --max-indel 0 regression: a too-long ms1 with the flag at 0 must
/// NOT enter indel mode — identical to today's behavior (exit 2, a repair
/// error, NOT an indel message). The key default-path-untouched guard.
#[test]
fn max_indel_0_is_unchanged_no_indel_mode() {
    let bad = ins_data(VALID_MS1, 10, 'q');
    cmd()
        .args(["repair", "--ms1", &bad, "--max-indel", "0"])
        .assert()
        .code(2)
        .stdout("")
        // A normal repair-error path (NOT indel): the codec names the wrong
        // length, and nothing says it was decoded after a correction.
        .stderr(predicate::str::contains(
            "repair: chunk 0: 51 characters is not a length this card can have \
             (50, 56, 62, 69 or 75): a character is extra or missing (look for a correction mark)",
        ))
        .stderr(predicate::str::contains("post-correction decode failed").not())
        .stderr(predicate::str::contains("--max-indel").not());
}

/// `ms1` + `data` + its checksum: a valid codeword of any length.
fn ms1_with_checksum(data: &str) -> String {
    const ALPHABET: &[u8] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    let mut input = ms_codec::bch::hrp_expand("ms");
    input.extend(
        data.bytes()
            .map(|c| ALPHABET.iter().position(|&a| a == c).unwrap() as u8),
    );
    input.extend([0u8; 13]);
    let check = ms_codec::bch::polymod_run(&input) ^ ms_codec::bch::MS_REGULAR_CONST;
    let tail: String = (0..13)
        .map(|i| ALPHABET[(check >> (5 * (12 - i))) as usize & 31] as char)
        .collect();
    format!("ms1{data}{tail}")
}

/// The codec's other length sentence: a string whose checksum holds, at a
/// length no card has.
#[test]
fn repair_wrong_length_with_a_good_checksum_prints_the_length_sentence() {
    let q28 = "q".repeat(28);
    assert_eq!(ms1_with_checksum(&format!("0entrs{q28}")), VALID_MS1);
    // 53: a length no kind of card has (51 is a mnem length).
    let bad = ms1_with_checksum(&format!("0entrs{q28}qqq"));
    cmd()
        .args(["repair", "--ms1", &bad])
        .assert()
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains(
            "repair: chunk 0: string length 53 outside allowed lengths \
             [50, 51, 56, 58, 62, 64, 69, 70, 75, 77]",
        ))
        .stderr(predicate::str::contains("post-correction decode failed").not());
}

/// Guard: the right length with too many errors keeps "too many errors".
#[test]
fn repair_right_length_too_many_errors_keeps_its_text() {
    let bad = [3usize, 11, 19, 27, 35]
        .iter()
        .fold(VALID_MS1.to_string(), |s, &i| flip_data(&s, i));
    assert_eq!(bad.len(), VALID_MS1.len());
    cmd()
        .args(["repair", "--ms1", &bad])
        .assert()
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains(
            "repair: chunk 0 has too many errors to correct uniquely",
        ))
        .stderr(predicate::str::contains("is not a length").not());
}

/// Test 8 — --max-indel 5 → clap usage error (exit 2); stderr mentions the 0..=4 range.
#[test]
fn max_indel_5_is_clap_usage_error() {
    cmd()
        .args(["repair", "--ms1", VALID_MS1, "--max-indel", "5"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("0..=4"));
}

/// Test 9 — md1 multi-chunk indel recovery (v0.37.2; md1 un-refused). Corrupt
/// ONE chunk of a real 3-chunk md1 card; recover_indel locates + restores it.
#[test]
fn md1_multichunk_one_corrupted_recovers_exit_5() {
    const MD1_C0: &str = "md1plmxzssqyq802gggqpsq95peutks2x4zsqqqqqqy55aq4vsmnhy4s6j40htjz6gcz6k";
    const MD1_C1: &str = "md1plmxzss9cn5j59s3jnsrcrhnlagpftrf9apnc3m9fy8uqfc85cha4nc5ht24nzp7mkm";
    const MD1_C2: &str = "md1plmxzssgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xc94ng595puywp4";
    let bad_c1 = ins_data(MD1_C1, 12, 'q'); // one inserted data char
    cmd()
        .args([
            "repair",
            "--md1",
            MD1_C0,
            "--md1",
            &bad_c1,
            "--md1",
            MD1_C2,
            "--max-indel",
            "1",
        ])
        .assert()
        .code(16)
        .stdout(predicate::str::contains(MD1_C1));
}

/// Test 10 — --json unique shape: status "unique" + candidates[0].recovered == VALID_MS1.
#[test]
fn json_unique_envelope_shape() {
    let bad = ins_data(VALID_MS1, 10, 'q');
    let out = cmd()
        .args(["repair", "--ms1", &bad, "--max-indel", "1", "--json"])
        .assert()
        .code(16)
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    let v: serde_json::Value = serde_json::from_str(s.trim()).expect("valid JSON envelope");
    assert_eq!(v["schema_version"], "1");
    assert_eq!(v["status"], "unique");
    assert_eq!(v["candidates"][0]["recovered"], VALID_MS1);
}

/// Test 12 — ms1 successful indel recovery fires the secret-material stderr advisory.
/// Folds Phase-5 review Minor m-adv: the advisory was asserted to fire by code
/// inspection (`any_ms1 = true` → `secret_on_stdout_warning`) but had no
/// integration assertion. MNEMONIC_FORCE_TTY=1 ensures deterministic TTY-positive
/// advisory emission (mirrors cli_bundle_slip0132_info.rs convention).
#[test]
fn ms1_indel_recovery_fires_secret_advisory() {
    const ADVISORY: &str = "warning: stdout carries private key material (can spend)";
    let bad = ins_data(VALID_MS1, 10, 'q');
    cmd()
        .args(["repair", "--ms1", &bad, "--max-indel", "1"])
        .assert()
        .code(16)
        .stdout(predicate::str::contains(VALID_MS1))
        .stderr(predicate::str::contains(ADVISORY));
}

/// Test 11 — multi-group both emit → exit 5; stdout contains BOTH the recovered
/// VALID_MS1 (indel path) AND the valid passthrough mk1 chunks (normal path).
/// Guards R0 I1 — no group is skipped by the indel branch's control flow.
#[test]
fn multi_group_both_emit_exit_5() {
    let bad_ms1 = ins_data(VALID_MS1, 10, 'q');
    cmd()
        .args([
            "repair",
            "--ms1",
            &bad_ms1,
            "--mk1",
            MK1_C0,
            "--mk1",
            MK1_C1,
            "--max-indel",
            "1",
        ])
        .assert()
        .code(16)
        .stdout(predicate::str::contains(VALID_MS1))
        .stdout(predicate::str::contains(MK1_C0))
        .stdout(predicate::str::contains(MK1_C1));
}

// ============================================================================
// Phase 3 — --max-subst CLI surface tests
// ============================================================================

/// Phase 3 Test A — ms1 with one dropped data char PLUS one substituted data
/// char, recovered under --max-indel 1 --max-subst 1 → Unique, subst_count=1,
/// exit 4 + verify WARNING on stderr.
///
/// Construction: drop data-index 1 ('e') to make it too short by 1, then flip
/// data-index 5 (in the corrupted string) to introduce a substitution.
/// With --max-subst 1, the engine tolerates the substitution beyond the
/// placeholder, yielding a subst_count=1 candidate → exit 4 + WARNING.
#[test]
fn ms1_indel_plus_subst_exit_4_with_verify_warning() {
    // Step 1: drop data index 1 → too short by 1
    let dropped = drop_data(VALID_MS1, 1);
    // Step 2: flip data index 5 in the already-dropped string → substitution
    let bad = flip_data(&dropped, 5);
    cmd()
        .args([
            "repair",
            "--ms1",
            &bad,
            "--max-indel",
            "1",
            "--max-subst",
            "1",
        ])
        .assert()
        .code(20)
        .stderr(predicate::str::contains("verify it controls your funds"));
}

/// Phase 3 Test B — no-op notice: --max-subst 1 without --max-indel (default 0)
/// emits the "no effect without --max-indel" notice on stderr, and exits 0
/// (the string is valid — only the notice is asserted here).
#[test]
fn ms1_max_subst_without_indel_is_noop_notice() {
    cmd()
        .args(["repair", "--ms1", VALID_MS1, "--max-subst", "1"])
        .assert()
        .stderr(predicate::str::contains("no effect without --max-indel"));
}

/// Phase 3 Test C — --max-subst 0 regression: a pure-indel recovery under the
/// default --max-subst 0 still exits 5 (byte-identical to v0.37.2 behavior).
#[test]
fn ms1_max_subst_0_regression_pure_indel_exit_5() {
    let bad = ins_data(VALID_MS1, 10, 'q'); // too long by 1
    cmd()
        .args(["repair", "--ms1", &bad, "--max-indel", "1"]) // --max-subst defaults 0
        .assert()
        .code(16);
}

/// Phase 3 Test D — --max-subst 5 is rejected by clap (range 0..=4).
#[test]
fn max_subst_5_rejected_by_clap() {
    cmd()
        .args([
            "repair",
            "--ms1",
            VALID_MS1,
            "--max-indel",
            "1",
            "--max-subst",
            "5",
        ])
        .assert()
        .failure();
}

/// Phase 3 Test E — --json with a subst-bearing recovery: confident == false,
/// candidates[0].subst_count == 1.
#[test]
fn ms1_indel_plus_subst_json_confident_false() {
    let dropped = drop_data(VALID_MS1, 1);
    let bad = flip_data(&dropped, 5);
    let out = cmd()
        .args([
            "repair",
            "--ms1",
            &bad,
            "--max-indel",
            "1",
            "--max-subst",
            "1",
            "--json",
        ])
        .assert()
        .code(20)
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    let v: serde_json::Value = serde_json::from_str(s.trim()).expect("valid JSON envelope");
    assert_eq!(
        v["confident"], false,
        "confident should be false for subst-bearing recovery"
    );
    assert_eq!(
        v["candidates"][0]["subst_count"], 1,
        "subst_count should be 1"
    );
}

// ============================================================================
// Phase 4 — HrpMismatch suggestion-fallback
// ============================================================================

/// Phase 4 Test A — genuine wrong-HRP value passed to --ms1 with --max-indel 1:
/// indel search fails (it's a real mk1 string passed to --ms1, not an ms1
/// indel) and the original HrpMismatch message is surfaced instead of the
/// generic "could not be recovered within --max-indel" message.
///
/// `mk1pppv6epqpcqjfn...` is a valid mk1 chunk passed to `--ms1`. With
/// --max-indel 1 the strict HRP pre-gate is relaxed, `repair_card` surfaces
/// `RepairError::HrpMismatch { found: "mk" }`, `is_indel_trigger` fires, but
/// `recover_indel_card` returns `Unrecoverable` (genuine HRP typo, not an
/// ms1 indel). Phase 4 falls back to the original HrpMismatch Display which
/// contains "HRP mismatch" (the stable substring always present in the
/// Display; "did you mean" only fires when found-HRP is Levenshtein-1 from
/// exactly one known HRP — "mk" is equidistant from both "ms" and "md" so no
/// suggestion appears here, but the HRP-mismatch message itself is restored).
#[test]
fn genuine_wrong_hrp_falls_back_to_suggestion_not_indel_unrecoverable() {
    cmd()
        .args(["repair", "--ms1", MK1_C0, "--max-indel", "1"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("HRP mismatch"))
        .stderr(predicate::str::contains("could not be recovered within --max-indel").not());
}

/// Phase 4 Test B (regression) — a recoverable prefix-drop (dropping the
/// leading 'm' from a valid ms1 string) still recovers with exit 5 when
/// --max-indel 1 is set. This confirms the HrpMismatch fallback ONLY fires
/// on genuine indel-Unrecoverable cases, not on the prefix-drop case where
/// the indel engine succeeds.
#[test]
fn prefix_drop_still_recovers_under_phase4() {
    let bad = VALID_MS1.strip_prefix('m').unwrap(); // "s10entrs…"
    cmd()
        .args(["repair", "--ms1", bad, "--max-indel", "1"])
        .assert()
        .code(16)
        .stdout(predicate::str::contains(VALID_MS1));
}

// ============================================================================
// End-of-cycle I1 — "all three at once" integration cell
// ============================================================================

/// End-of-cycle I1: prefix-drop + data-drop + data-substitution combined.
///
/// Mirrors the engine unit test `indel_ms1_all_three_cross_region_plus_substitution`
/// at the CLI level.  Corruption recipe (same indices as the engine test):
///   1. Substitute data[4] (full[7]) 'r' → 'p'  (non-'q' — BCH must solve).
///   2. Drop     data[1] (full[4]) 'e'            (drop-idx < subst-idx, shift-safe).
///   3. Strip    leading 'm'                       (prefix indel).
///
/// With `--max-indel 2 --max-subst 1` the engine recovers VALID_MS1.  Because
/// the result bears a substitution, the CLI emits exit 4 + the "verify it
/// controls your funds" WARNING on stderr + VALID_MS1 on stdout.
/// (Exit 4 is acceptable for the integration cell — exit-code semantics for
/// subst-bearing recoveries are a CLI policy, independent of whether the
/// engine result is Unique or Ambiguous; the precise Unique/cross-region/subst
/// proof is the engine unit test above.)
#[test]
fn ms1_all_three_cross_region_plus_substitution_exit_4() {
    // Step 1: substitute data[4]='r' → 'p'.
    let mut chars: Vec<char> = VALID_MS1.chars().collect();
    chars[3 + 4] = 'p'; // 'r' → 'p'
                        // Step 2: drop data[1]='e'.
    let mut s: String = chars.into_iter().collect();
    s.remove(3 + 1);
    // Step 3: strip leading 'm'.
    let bad = s.strip_prefix('m').unwrap().to_string();
    cmd()
        .args([
            "repair",
            "--ms1",
            &bad,
            "--max-indel",
            "2",
            "--max-subst",
            "1",
        ])
        .assert()
        .code(20)
        .stdout(predicate::str::contains(VALID_MS1))
        .stderr(predicate::str::contains("verify it controls your funds"));
}

#[test]
fn two_short_chunks_explain_single_chunk_search_limit() {
    cmd()
        .args([
            "repair",
            "--mk1",
            &drop_data(MK1_C0, 12),
            "--mk1",
            &drop_data(MK1_C1, 12),
            "--max-indel",
            "1",
        ])
        .assert()
        .code(2)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("only one damaged string"));
}

/// The search takes one ms1 card. With several, the others were left out of the
/// output and the run still said "confident": now nothing is repaired and the
/// damaged cards are named by their place, whatever the order.
#[test]
fn several_ms1_cards_are_refused_not_dropped() {
    let other = "ms10entrsqzqgpqyqszqgpqyqszqgpqyqszqqlfm7mep84hunu";
    let short = drop_data(VALID_MS1, 5);
    for (cards, named) in [
        ([short.as_str(), other], "card 1 needs"),
        ([other, short.as_str()], "card 2 needs"),
        ([short.as_str(), short.as_str()], "cards 1, 2 need"),
    ] {
        for json in [&[][..], &["--json"]] {
            cmd()
                .args(["repair", cards[0], cards[1]])
                .args(["--max-indel", "1"])
                .args(json)
                .assert()
                .code(2)
                .stdout("")
                .stderr(predicate::str::contains(format!(
                    "error: repair: 2 ms1 cards were given and {named} the --max-indel search, \
                     which takes one ms1 card at a time. Nothing was repaired. Run the command \
                     once for each card.\n"
                )));
        }
    }
    // Cards that need no search are printed, every one.
    cmd()
        .args(["repair", VALID_MS1, other])
        .args(["--max-indel", "1"])
        .assert()
        .code(0)
        .stdout(format!("{VALID_MS1}\n{other}\n"));
}

/// The search corrects a wrong character in the other string of an mk1 card for
/// its own check and prints only the recovered string: the other one is named.
#[test]
fn a_wrong_character_in_the_other_mk1_string_is_named() {
    let wrong = flip_data(MK1_C0, 20);
    let short = drop_data(MK1_C1, 12);
    let repair = |more: &[&str]| {
        cmd()
            .args(["repair", "--mk1", &wrong])
            .args(more)
            .assert()
            .code(16)
    };
    let said = "repair: string 1 of the mk1 card also has 1 wrong character, and this output does \
                not correct it. Put the recovered string in the place of the damaged one, and run \
                the command again without --max-indel: it prints every string of the card \
                corrected.\n";
    repair(&["--mk1", &short, "--max-indel", "1"])
        .stdout(predicate::str::contains(MK1_C1).and(predicate::str::contains(MK1_C0).not()))
        .stderr(predicate::str::contains(said));
    let out = repair(&["--mk1", &short, "--max-indel", "1", "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    assert_eq!(
        v["other_strings_wrong"],
        serde_json::json!([{"string": 1, "wrong_characters": 1}])
    );
    // What the line says to do prints the whole card.
    repair(&["--mk1", MK1_C1])
        .stdout(predicate::str::contains(MK1_C0).and(predicate::str::contains(MK1_C1)));
    // Nothing is wrong with the other string: nothing is said.
    let out = cmd()
        .args(["repair", "--mk1", MK1_C0, "--mk1", &short])
        .args(["--max-indel", "1", "--json"])
        .assert()
        .code(16)
        .stderr(predicate::str::contains("also has").not());
    let v: serde_json::Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    assert!(v.get("other_strings_wrong").is_none(), "{v}");
}
