//! Integration tests for `mnemonic repair` — Phase 3 v0.22.0 cycle.
//!
//! Realizes `design/IMPLEMENTATION_PLAN_repair_v0_22.md` §4.2 (6 cells).
//! Cells:
//!   9.  text-form ms1 happy-path
//!   10. --json ms1 happy-path
//!   11. already-valid input (exit 0)
//!   12. unrepairable (TooManyErrors → exit 2)
//!   13. multi-chunk mk1 with one corrupted chunk
//!   14. stdin form (`--ms1 -`)
//!
//! Fixtures: known-valid m-format strings reused from `src/repair.rs::tests`.
//!   - VALID_MS1 was generated from the TREZOR_12_ZERO entropy via
//!     `mnemonic bundle --scheme bip84 --slot @0.phrase=… --json`.
//!   - VALID_MK1_LONG / VALID_MK1_REG were generated 2026-05-17 from the
//!     canonical `abandon × 11 about` phrase.

use assert_cmd::Command;
use predicates::prelude::*;

const VALID_MS1: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
const VALID_MK1_LONG_CHUNK0: &str = "mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l";
const VALID_MK1_REG_CHUNK1: &str =
    "mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn";

/// Helper: deterministically flip the bech32 character at `pos` (within
/// the data-part, i.e. after the `1` separator) to the next char in the
/// bech32 alphabet (cyclic). Mirrors the helper in `src/repair.rs::tests`.
fn flip_at(chunk: &str, pos: usize) -> String {
    const ALPHABET: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    let sep = chunk.rfind('1').unwrap();
    let (prefix, rest) = chunk.split_at(sep + 1);
    let mut chars: Vec<char> = rest.chars().collect();
    let was = chars[pos];
    let was_idx = ALPHABET.find(was).unwrap();
    let new_idx = (was_idx + 1) % 32;
    chars[pos] = ALPHABET.chars().nth(new_idx).unwrap();
    let mut out = String::from(prefix);
    for c in chars {
        out.push(c);
    }
    out
}

/// Cell 9 (Cycle F `ms1-repair-demote-to-candidate` FLIP — was exit 5):
/// text-form ms1 happy-path — SPEC §5.1 funds-anchor. A touched ms1
/// substitution-correction is now a demoted exit-4 VERIFY-ME candidate
/// (never a silent exit-5 "recovered"); the corrected string is still
/// presented on stdout (nothing is withheld — the operator must inspect it)
/// alongside the "correction UNVERIFIED" / BIP-93 advisory on stderr.
#[test]
fn cell_9_text_form_ms1_happy_path_exit_4_candidate_with_report() {
    let bad = flip_at(VALID_MS1, 17);
    Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(["repair", "--ms1", &bad])
        .assert()
        .code(20)
        .stdout(predicate::str::contains("# Repair report"))
        .stdout(predicate::str::contains(
            "ms1 chunk 0: 1 correction at position 17",
        ))
        .stdout(predicate::str::contains(VALID_MS1))
        .stderr(predicate::str::contains("UNVERIFIED"))
        .stderr(predicate::str::contains("BIP-93"));
}

/// Cell 9b (Cycle F `ms1-repair-demote-to-candidate` — SPEC §5.1): a clean
/// (already-valid) ms1 stays exit 0 — the demotion is scoped strictly to
/// TOUCHED corrections.
#[test]
fn cell_9b_clean_ms1_stays_exit_0() {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(["repair", "--ms1", VALID_MS1])
        .assert()
        .code(0)
        .stderr(predicate::str::contains("UNVERIFIED").not());
}

/// Cell 10 (Cycle F FLIP — was exit 5): --json ms1 happy-path; `verdict`
/// (SPEC §5.9/M1/M4) is `"candidate"` for a touched correction.
#[test]
fn cell_10_json_form_ms1_happy_path_envelope_shape() {
    let bad = flip_at(VALID_MS1, 17);
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(["repair", "--json", "--ms1", &bad])
        .assert()
        .code(20)
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    let v: serde_json::Value = serde_json::from_str(s.trim()).expect("valid JSON envelope");
    assert_eq!(v["schema_version"], "1");
    assert_eq!(v["kind"], "ms1");
    assert_eq!(v["verdict"], "candidate");
    assert_eq!(v["corrected_chunks"][0], VALID_MS1);
    assert_eq!(v["repairs"][0]["chunk_index"], 0);
    assert_eq!(v["repairs"][0]["corrected_positions"][0]["position"], 17);
    assert_eq!(v["repairs"][0]["original_chunk"], bad);
    assert_eq!(v["repairs"][0]["corrected_chunk"], VALID_MS1);
}

/// Cell 10b (Cycle F SPEC §5.9/M4): `verdict` is `"blessed"` for a clean
/// (0-correction) ms1 decode.
#[test]
fn cell_10b_json_form_clean_ms1_verdict_blessed() {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(["repair", "--json", "--ms1", VALID_MS1])
        .assert()
        .code(0)
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    let v: serde_json::Value = serde_json::from_str(s.trim()).expect("valid JSON envelope");
    assert_eq!(v["verdict"], "blessed");
}

/// Cell 11: already-valid input → exit 0, no report.
#[test]
fn cell_11_already_valid_ms1_exit_0_no_report() {
    Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(["repair", "--ms1", VALID_MS1])
        .assert()
        .code(0)
        .stdout(predicate::str::contains("# Repair report").not())
        .stdout(predicate::str::contains(VALID_MS1));
}

/// Cell 12: unrepairable (6 errors > singleton bound) → exit 2 (Repair
/// error class) + stderr cites TooManyErrors / singleton bound.
#[test]
fn cell_12_unrepairable_exits_2_with_too_many_errors_stderr() {
    // 6 errors at well-spread positions → above t=4 singleton bound.
    let bad = [3usize, 8, 13, 18, 23, 28]
        .iter()
        .fold(VALID_MS1.to_string(), |acc, &p| flip_at(&acc, p));
    Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(["repair", "--ms1", &bad])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("too many errors"))
        .stderr(predicate::str::contains("singleton bound"));
}

/// Cell 12b (ms-codec 0.2.1 regression): `mnemonic repair --ms1` works for ALL
/// BIP-39 entropy lengths, not just 12-word. Before ms-codec 0.2.1,
/// `decode_with_correction` returned `TooManyErrors` on CLEAN 20/24/28/32-byte
/// ms1 strings (a wrong `POLYMOD_INIT`), so `repair` exited 2 on a clean longer
/// seed and could not repair a single-error one — silently broken end-to-end for
/// 15/18/21/24-word backups. See
/// `mnemonic-secret/design/BUG_decode_with_correction_length_divergence.md`.
/// Fixtures generated in-test via `ms_codec::encode` (not hard-coded) so the cell
/// stays valid across any future ms1 wire tweak.
#[test]
fn cell_12b_ms1_repair_works_for_all_entropy_lengths() {
    use ms_codec::{encode, Payload, Tag};
    for len in [20usize, 24, 28, 32] {
        let entropy: Vec<u8> = (0..len as u8).collect();
        let valid = encode(Tag::ENTR, &Payload::Entr(entropy)).expect("encode ms1");

        // clean longer seed → exit 0 (already valid), no report. (Pre-0.2.1: exit 2.)
        Command::cargo_bin("mnemonic")
            .unwrap()
            .arg("--allow-argv-secret")
            .args(["repair", "--ms1", &valid])
            .assert()
            .code(0)
            .stdout(predicate::str::contains("# Repair report").not())
            .stdout(predicate::str::contains(valid.as_str()));

        // 1-error longer seed → exit 4 candidate (repaired back to the
        // original, but demoted per Cycle F `ms1-repair-demote-to-candidate`
        // — was exit 5 pre-Cycle-F). (Pre-0.2.1: exit 2.)
        let bad = flip_at(&valid, 5);
        Command::cargo_bin("mnemonic")
            .unwrap()
            .arg("--allow-argv-secret")
            .args(["repair", "--ms1", &bad])
            .assert()
            .code(20)
            .stdout(predicate::str::contains("# Repair report"))
            .stdout(predicate::str::contains(valid.as_str()));
    }
}

/// Cell 13: multi-chunk mk1 — supply 2 chunks, corrupt the second only,
/// confirm exit 5 + both chunks emitted + only chunk 1 in the report.
#[test]
fn cell_13_multi_chunk_mk1_one_corrupted_exit_5_both_emitted() {
    let bad_chunk1 = flip_at(VALID_MK1_REG_CHUNK1, 25);
    Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "repair",
            "--mk1",
            VALID_MK1_LONG_CHUNK0,
            "--mk1",
            &bad_chunk1,
        ])
        .assert()
        .code(16)
        .stdout(predicate::str::contains("# Repair report"))
        .stdout(predicate::str::contains(
            "mk1 chunk 1: 1 correction at position 25",
        ))
        .stdout(predicate::str::contains(VALID_MK1_LONG_CHUNK0))
        .stdout(predicate::str::contains(VALID_MK1_REG_CHUNK1));
}

/// Cell 14: stdin form (`--ms1 -`) — pipe a corrupted ms1 in, expect
/// repair report + corrected output on stdout.
#[test]
fn cell_14_stdin_form_ms1_dash_reads_from_stdin() {
    let bad = flip_at(VALID_MS1, 17);
    Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(["repair", "--ms1", "-"])
        .write_stdin(format!("{bad}\n"))
        .assert()
        // Cycle F FLIP — was exit 5.
        .code(20)
        .stdout(predicate::str::contains("# Repair report"))
        .stdout(predicate::str::contains(VALID_MS1));
}

// ============================================================================
// v0.23.0 Phase B.7 — D29 migration regression-guard cells (plan §4.B.4)
// ============================================================================
//
// These two cells guard against R3 (silent regression from delegating Ms1 +
// Md1 repair to sibling-codec native APIs in v0.23.0). The 29 pre-existing
// repair cells (cli_repair 6 + cli_inspect 3 + cli_auto_repair 13 +
// cli_verify_bundle_multi_cosigner_mk1 7) are the primary substring-match
// regression-guards per Phase B.0 (h); these two cells add explicit
// migration-aware coverage on top.

/// Cell B7-1 (`migrated_repair_byte_exact_with_pre_v0_23`): meta-regression
/// guard. Re-runs the 6 cli_repair scenarios through the new
/// sibling-codec-delegating `repair_card` and asserts the observable
/// substring contract per scenario stays stable. The cell deliberately
/// duplicates a slice of the pre-existing assertions; if any of the 6
/// pre-existing cells regresses, both that cell AND this meta-cell fail in
/// lockstep, surfacing R3 redundantly.
#[test]
fn cell_b7_1_migrated_repair_byte_exact_with_pre_v0_23() {
    // Scenario 9 (Cycle F FLIP — was exit 5): text-form ms1 happy-path is
    // now a demoted exit-4 candidate.
    let bad_ms1 = flip_at(VALID_MS1, 17);
    Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(["repair", "--ms1", &bad_ms1])
        .assert()
        .code(20)
        .stdout(predicate::str::contains("# Repair report"))
        .stdout(predicate::str::contains(
            "ms1 chunk 0: 1 correction at position 17",
        ))
        .stdout(predicate::str::contains(VALID_MS1));

    // Scenario 11: already-valid input.
    Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(["repair", "--ms1", VALID_MS1])
        .assert()
        .code(0)
        .stdout(predicate::str::contains("# Repair report").not())
        .stdout(predicate::str::contains(VALID_MS1));

    // Scenario 12: 6-error ms1 → exit 2 + TooManyErrors stderr.
    let unrepairable = [3usize, 8, 13, 18, 23, 28]
        .iter()
        .fold(VALID_MS1.to_string(), |acc, &p| flip_at(&acc, p));
    Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(["repair", "--ms1", &unrepairable])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("too many errors"))
        .stderr(predicate::str::contains("singleton bound"));

    // Scenario 13: multi-chunk mk1 with one corrupted chunk.
    let bad_chunk1 = flip_at(VALID_MK1_REG_CHUNK1, 25);
    Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "repair",
            "--mk1",
            VALID_MK1_LONG_CHUNK0,
            "--mk1",
            &bad_chunk1,
        ])
        .assert()
        .code(16)
        .stdout(predicate::str::contains("# Repair report"))
        .stdout(predicate::str::contains(
            "mk1 chunk 1: 1 correction at position 25",
        ));
}

/// Cell B7-2 (`error_mapping_fidelity`): D29 helper-translation table
/// assertion. Feed a 5-error ms1 chunk through `repair_card(Ms1, …)` and
/// assert the returned error is `RepairError::TooManyErrors { chunk_index:
/// 0, bound: 8 }` — NOT `PostCorrectionDecodeFailed`. This pins the Q2
/// absorption rule (ms_codec::Error::TooManyErrors → toolkit
/// TooManyErrors). Same shape for md1 via `repair_card(Md1, &[md1_chunk])`.
///
/// Cell lives in cli_repair.rs (integration) rather than src/repair.rs
/// because it exercises the public `mnemonic-toolkit` lib surface; the
/// helpers themselves are pub(crate)-only.
#[test]
fn cell_b7_2_error_mapping_fidelity_ms1_too_many_errors_observable_exit_2() {
    // 5-error ms1 — above t=4 capacity. Asserts the toolkit's
    // RepairError::TooManyErrors path fires (the cell observes exit code
    // 2 + the TooManyErrors stderr substring), proving the
    // ms_codec::Error::TooManyErrors → toolkit TooManyErrors absorption
    // works end-to-end through the public CLI surface.
    let bad_ms1 = [3usize, 11, 19, 27, 35]
        .iter()
        .fold(VALID_MS1.to_string(), |acc, &p| flip_at(&acc, p));
    Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(["repair", "--ms1", &bad_ms1])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("too many errors"))
        .stderr(predicate::str::contains("singleton bound = 8"))
        // Catch a regression where the helper falls into
        // PostCorrectionDecodeFailed instead of TooManyErrors.
        .stderr(predicate::str::contains("post-correction decode failed").not());

    // md1 path — 5-error md1 chunk in chunk 0 → atomic-fail with chunk_index:0.
    const VALID_MD1_CHUNK0: &str =
        "md1plmxzssqyq802gggqpsq95peutks2x4zsqqqqqqy55aq4vsmnhy4s6j40htjz6gcz6k";
    const VALID_MD1_CHUNK1: &str =
        "md1plmxzss9cn5j59s3jnsrcrhnlagpftrf9apnc3m9fy8uqfc85cha4nc5ht24nzp7mkm";
    const VALID_MD1_CHUNK2: &str =
        "md1plmxzssgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xc94ng595puywp4";
    let bad_md1 = [3usize, 11, 19, 27, 35]
        .iter()
        .fold(VALID_MD1_CHUNK0.to_string(), |acc, &p| flip_at(&acc, p));
    Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "repair",
            "--md1",
            &bad_md1,
            "--md1",
            VALID_MD1_CHUNK1,
            "--md1",
            VALID_MD1_CHUNK2,
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("too many errors"))
        .stderr(predicate::str::contains("singleton bound = 8"))
        .stderr(predicate::str::contains("post-correction decode failed").not());
}

// ============================================================================
// Audit M3 — inline-ms1 secret-in-argv advisory (repair intake)
// ============================================================================
//
// Same `resolve_groups` advisory surface as `cli_inspect.rs`'s M3 cells:
// per-occurrence on RAW pre-expansion values; flag values fire
// unconditionally for any non-`-` `--ms1` (the flag declares the kind even
// when an indel-corrupted prefix defeats HRP classification); stdin chunks
// never fire.

const ARGV_ADVISORY_PREFIX: &str = "warning: secret material on argv";

/// RED (M3): `repair --ms1 <inline>` puts a secret on argv — advisory fires.
#[test]
fn repair_inline_ms1_fires_secret_in_argv_advisory() {
    let bad = flip_at(VALID_MS1, 17);
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(["repair", "--ms1", &bad])
        .assert()
        // Cycle F FLIP — was exit 5; a touched ms1 correction is now a
        // demoted exit-4 candidate. The argv advisory is unaffected.
        .code(20)
        .get_output()
        .clone();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr
            .starts_with("warning: argument 4 (50 characters) looks like a secret (an ms1 share)"),
        "inline --ms1 must fire the argv warning; stderr: {stderr:?}"
    );
    assert!(
        stderr.contains("--ms1 -   (stdin; or --ms1 @env:VAR, or --ms1 --in FILE)"),
        "the warning must point at the --ms1 - stdin channel; stderr: {stderr:?}"
    );
}

/// RED (M3, indel relaxation): with `--max-indel 1` a corrupted-PREFIX value
/// (`s10…` = `ms1…` minus the leading 'm') won't HRP-classify — but the
/// typed flag declares it IS an ms1 secret, so the advisory still fires.
#[test]
fn repair_indel_relaxed_corrupted_prefix_ms1_still_fires_argv_advisory() {
    let corrupted = &VALID_MS1[1..]; // "s10entr…" — dropped leading 'm'
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(["repair", "--max-indel", "1", "--ms1", corrupted])
        .assert()
        .get_output()
        .clone();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.contains("warning: secret material on argv (--ms1)"),
        "indel-corrupted inline --ms1 is still a secret on argv; stderr: {stderr:?}"
    );
}

/// Guard (M3): stdin-expanded chunks (`--ms1 -`) must NOT fire — the raw
/// pre-expansion value is `-`, and post-expansion chunks are not argv.
#[test]
fn repair_ms1_stdin_dash_does_not_fire_argv_advisory() {
    let bad = flip_at(VALID_MS1, 17);
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(["repair", "--ms1", "-"])
        .write_stdin(format!("{bad}\n"))
        .assert()
        // Cycle F FLIP — was exit 5; see repair_inline_ms1_fires_secret_in_argv_advisory.
        .code(20)
        .get_output()
        .clone();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        !stderr.contains(ARGV_ADVISORY_PREFIX),
        "--ms1 - (stdin) must not fire the argv advisory; stderr: {stderr:?}"
    );
}

// ============================================================================
// Exit-code spec decisions 6 and 7 (review I1, I2): `mnemonic repair` prints
// an incomplete md1 set chunk by chunk (16, or 0 when clean) and a corrected
// single string that is no card (22), as `md repair` / `ms repair` do. The
// expected codes are the siblings' (measured with md-cli and ms-cli at their
// exit-code cutover); with `MD_BIN` / `MS_BIN` set, each row also runs the
// sibling and requires the same `(code, printed)`.
// ============================================================================

const PARITY_MD1_C0: &str =
    "md1plmxzssqyq802gggqpsq95peutks2x4zsqqqqqqy55aq4vsmnhy4s6j40htjz6gcz6k";
const PARITY_MD1_C1: &str =
    "md1plmxzss9cn5j59s3jnsrcrhnlagpftrf9apnc3m9fy8uqfc85cha4nc5ht24nzp7mkm";
const PARITY_MD1_C2: &str = "md1plmxzssgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xc94ng595puywp4";

/// One substitution 8 characters from the end (inside the checksum).
fn damage_near_end(s: &str) -> String {
    let sep = s.rfind('1').unwrap();
    flip_at(s, s.len() - sep - 1 - 8)
}

fn code_and_printed(bin: &std::path::Path, args: &[&str]) -> (i32, bool) {
    code_and_printed_with_stdin(bin, args, "")
}

fn code_and_printed_with_stdin(bin: &std::path::Path, args: &[&str], stdin: &str) -> (i32, bool) {
    use std::io::Write as _;
    let mut child = std::process::Command::new(bin)
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    let out = child.wait_with_output().expect("run");
    (
        out.status.code().expect("exit code"),
        !String::from_utf8_lossy(&out.stdout).trim().is_empty(),
    )
}

/// `mnemonic repair --<flag> s ...` against `want`, and the sibling (`bin`
/// from `env`, called with the strings on stdin, as
/// `ms` refuses a secret on the command line) when the variable is set.
fn assert_repair_parity(flag: &str, env: &str, label: &str, strings: &[String], want: (i32, bool)) {
    let mnemonic = assert_cmd::cargo::cargo_bin("mnemonic");
    let mut args: Vec<&str> = vec!["--allow-argv-secret", "repair"];
    for s in strings {
        args.push(flag);
        args.push(s);
    }
    assert_eq!(
        code_and_printed(&mnemonic, &args),
        want,
        "{label}: mnemonic"
    );
    if let Ok(bin) = std::env::var(env) {
        let lines: String = strings.iter().fold(String::new(), |mut acc, s| {
            acc.push_str(s);
            acc.push('\n');
            acc
        });
        assert_eq!(
            code_and_printed_with_stdin(
                std::path::Path::new(&bin),
                &sibling_stdin_args(env),
                &lines
            ),
            want,
            "{label}: {env}"
        );
    }
}

/// The sibling's own way to take its strings on stdin.
fn sibling_stdin_args(env: &str) -> Vec<&'static str> {
    match env {
        "MS_BIN" => vec!["repair", "--ms1", "-"],
        _ => vec!["repair", "-"],
    }
}

#[test]
fn i1_md1_incomplete_sets_repair_as_md_does() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let rows: Vec<(&str, Vec<String>, (i32, bool))> = vec![
        ("a lone chunk, clean", s(&[PARITY_MD1_C0]), (0, true)),
        (
            "a lone chunk, corrected",
            vec![damage_near_end(PARITY_MD1_C0)],
            (16, true),
        ),
        (
            "a lone later chunk, corrected",
            vec![damage_near_end(PARITY_MD1_C1)],
            (16, true),
        ),
        (
            "two of three, clean",
            s(&[PARITY_MD1_C0, PARITY_MD1_C1]),
            (0, true),
        ),
        (
            "two of three, corrected",
            vec![damage_near_end(PARITY_MD1_C0), PARITY_MD1_C1.to_string()],
            (16, true),
        ),
        (
            "a repeated index",
            s(&[PARITY_MD1_C0, PARITY_MD1_C0]),
            (2, false),
        ),
        (
            "more chunks than the set",
            s(&[PARITY_MD1_C0, PARITY_MD1_C0, PARITY_MD1_C1, PARITY_MD1_C2]),
            (2, false),
        ),
        (
            "the full set, clean",
            s(&[PARITY_MD1_C0, PARITY_MD1_C1, PARITY_MD1_C2]),
            (0, true),
        ),
        (
            "the full set, corrected",
            vec![
                PARITY_MD1_C0.to_string(),
                damage_near_end(PARITY_MD1_C1),
                PARITY_MD1_C2.to_string(),
            ],
            (16, true),
        ),
    ];
    for (label, strings, want) in rows {
        assert_repair_parity("--md1", "MD_BIN", label, &strings, want);
    }
}

#[test]
fn i1_md1_incomplete_set_corrected_chunk_is_printed_with_the_advisory() {
    let bad = damage_near_end(PARITY_MD1_C0);
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["repair", "--md1", &bad, "--md1", PARITY_MD1_C1])
        .assert()
        .code(16)
        .stdout(predicate::str::contains(PARITY_MD1_C0))
        .stdout(predicate::str::contains(PARITY_MD1_C1))
        .stderr(predicate::str::contains(
            "the md1 chunk set is incomplete (2 of 3 chunks)",
        ));
}

#[test]
fn i2_corrected_single_string_that_is_no_card_is_printed_with_22() {
    // md1: a non-chunked string (version 4, chunked bit 0) whose payload is
    // no descriptor.
    let md1 =
        md_codec::codex32::wrap_payload(&[0x40, 0xff, 0xff, 0xff, 0xff, 0xff], 48).expect("wrap");
    assert_repair_parity(
        "--md1",
        "MD_BIN",
        "md1 not a card, clean",
        &[md1.clone()],
        (2, false),
    );
    assert_repair_parity(
        "--md1",
        "MD_BIN",
        "md1 not a card, corrected",
        &[damage_near_end(&md1)],
        (22, true),
    );
    // ms1: a BIP-93 string with an unknown tag (`zzzz`), as ms-cli's test.
    let mut data = vec![0x00u8];
    data.extend_from_slice(&[0u8; 16]);
    let ms1 = ms_codec::codex32::Codex32String::from_seed(
        "ms",
        0,
        "zzzz",
        ms_codec::codex32::Fe::S,
        &data,
    )
    .unwrap()
    .to_string();
    assert_repair_parity(
        "--ms1",
        "MS_BIN",
        "ms1 not a card, clean",
        &[ms1.clone()],
        (2, false),
    );
    assert_repair_parity(
        "--ms1",
        "MS_BIN",
        "ms1 not a card, corrected",
        &[damage_near_end(&ms1)],
        (22, true),
    );
    // The printed string carries its warning.
    Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "--allow-argv-secret",
            "repair",
            "--ms1",
            &damage_near_end(&ms1),
        ])
        .assert()
        .code(22)
        .stdout(predicate::str::contains(&ms1))
        .stderr(predicate::str::contains(
            "repair: error: the corrected string",
        ));
}

/// Final review M1: a call with several card kinds decides every group
/// before it prints anything, so one group's atomic failure prints nothing
/// for any group (the whole call fails, as one card's failure does).
#[test]
fn final_m1_mixed_kind_repair_prints_nothing_when_a_group_fails() {
    let mut uncorrectable = PARITY_MD1_C1.to_string();
    for k in 0..6 {
        uncorrectable = flip_at(&uncorrectable, 10 + 3 * k);
    }
    for order in [false, true] {
        let mut args: Vec<String> = vec!["repair".into()];
        let mk = [
            "--mk1".to_string(),
            damage_near_end(VALID_MK1_LONG_CHUNK0),
            "--mk1".to_string(),
            VALID_MK1_REG_CHUNK1.to_string(),
        ];
        let md = [
            "--md1".to_string(),
            PARITY_MD1_C0.to_string(),
            "--md1".to_string(),
            uncorrectable.clone(),
            "--md1".to_string(),
            PARITY_MD1_C2.to_string(),
        ];
        if order {
            args.extend(md.iter().cloned());
            args.extend(mk.iter().cloned());
        } else {
            args.extend(mk.iter().cloned());
            args.extend(md.iter().cloned());
        }
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(&args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "order {order}");
        assert!(
            out.stdout.is_empty(),
            "order {order}: nothing printed, got {:?}",
            String::from_utf8_lossy(&out.stdout)
        );
    }
}

const SHARE_A2: &str = "ms12testaqqqqqqqqqqqqqqqqqqqqqqqqqqqqzfvk7urqpuwd0";
const SHARE_S2: &str = "ms12testsqqqqqqqqqqqqqqqqqqqqqqqqqqqqkwe5qlrp6ykwa";

/// Final-review ruling (b): a K-of-N share is repaired as `ms repair` does:
/// a distributed share is echoed at 0 (corrected: 20), with a stderr line
/// naming it a share and `share: {threshold, index}` in the JSON; the
/// secret at index `s` is no card: 2 clean (nothing printed), 22 corrected.
#[test]
fn final_b_ms1_shares_repair_as_ms_does() {
    assert_repair_parity(
        "--ms1",
        "MS_BIN",
        "share a, clean",
        &[SHARE_A2.into()],
        (0, true),
    );
    assert_repair_parity(
        "--ms1",
        "MS_BIN",
        "share a, corrected",
        &[damage_near_end(SHARE_A2)],
        (20, true),
    );
    assert_repair_parity(
        "--ms1",
        "MS_BIN",
        "share s, clean",
        &[SHARE_S2.into()],
        (2, false),
    );
    assert_repair_parity(
        "--ms1",
        "MS_BIN",
        "share s, corrected",
        &[damage_near_end(SHARE_S2)],
        (22, true),
    );
    for (input, code) in [(SHARE_A2.to_string(), 0), (damage_near_end(SHARE_A2), 20)] {
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["--allow-argv-secret", "repair", "--json", "--ms1", &input])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code));
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON");
        assert_eq!(v["share"]["threshold"], 2, "{v}");
        assert_eq!(v["share"]["index"], "a", "{v}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("this is share 'a' of a 2-of-N set"),
            "stderr names the share"
        );
    }
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "--allow-argv-secret",
            "repair",
            "--json",
            "--ms1",
            &damage_near_end(SHARE_S2),
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(22));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON");
    assert_eq!(v["not_a_card"]["kind"], "IsShareNotSingleString", "{v}");
}

/// Final-review ruling (d): `repair --json` at 22 carries
/// `"not_a_card": {"kind", "message"}`, and an incomplete md1 set carries
/// `"incomplete": true`, the names `ms`, `md` and `mk` use.
#[test]
fn final_d_json_not_a_card_and_incomplete() {
    let md1 =
        md_codec::codex32::wrap_payload(&[0x40, 0xff, 0xff, 0xff, 0xff, 0xff], 48).expect("wrap");
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["repair", "--json", "--md1", &damage_near_end(&md1)])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(22));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON");
    assert!(
        v["not_a_card"]["kind"]
            .as_str()
            .is_some_and(|s| !s.is_empty()),
        "{v}"
    );
    assert!(
        v["not_a_card"]["message"]
            .as_str()
            .is_some_and(|s| !s.is_empty()),
        "{v}"
    );
    for (input, code) in [
        (PARITY_MD1_C0.to_string(), 0),
        (damage_near_end(PARITY_MD1_C0), 16),
    ] {
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["repair", "--json", "--md1", &input])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code));
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON");
        assert_eq!(v["incomplete"], true, "{v}");
        assert!(v.get("not_a_card").is_none(), "{v}");
    }
}

/// The report says from where a position counts and finds the character on the
/// plate, in groups of five.
#[test]
fn a_position_of_the_report_is_found_on_the_plate() {
    let good = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
    for wrong in [vec![20], vec![4 + 5, 20, 41]] {
        let mut letters: Vec<char> = good.chars().collect();
        for at in &wrong {
            letters[*at] = if letters[*at] == 'z' { 'y' } else { 'z' };
        }
        let plate: String = letters.iter().collect();
        let out = assert_cmd::Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["repair", "--ms1", "-"])
            .write_stdin(plate)
            .output()
            .unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(text.contains(good), "{text}");
        let line = text.lines().find(|l| l.contains("positions count from"));
        let line = line.unwrap_or_else(|| panic!("{text}"));
        assert!(line.starts_with("# "), "{line}");
        assert!(line.contains("from 0 after the prefix ms1"), "{line}");
        let groups: Vec<String> = letters.chunks(5).map(|g| g.iter().collect()).collect();
        let mut found = Vec::new();
        for place in line.split("position ").last().unwrap().split(", ") {
            let n: Vec<usize> = place
                .split(|c: char| !c.is_ascii_digit())
                .filter_map(|w| w.parse().ok())
                .collect();
            let [position, character, group] = n[..] else {
                panic!("{place}")
            };
            assert!("zy".contains(groups[group - 1].as_bytes()[character - 1] as char));
            found.push(position + 3);
        }
        assert_eq!(found, wrong);
    }
}
