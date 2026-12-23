//! F-642 piece 3: `mnemonic repair` converges on `md repair` (md-cli 0.19.0,
//! descriptor-mnemonic `cf35d61a`, `crates/md-cli/src/cmd/repair.rs`) for an
//! md1 card whose WIRE VERSION this build cannot read.
//!
//! BCH correction is version-agnostic (`md_codec::correct_chunks`), so a
//! correction on an `md1` card or set of an unread version is kept, reported
//! and printed with one refusal line, exit 22 (SPEC_versioning R26, R29). A
//! CLEAN card at an unread version is not "already valid": exit 2, never 0.
//!
//! Before F-642 (measured at toolkit `0f92682f`) all three exited 2: the
//! correction was computed inside `decode_with_correction` and discarded.
//!
//! Fixtures are md-cli's own (`tests/cli_repair_unsupported_version.rs` at
//! `cf35d61a`), which mirror md-codec's `tests/correct_chunks.rs`.

#![allow(missing_docs)]

use std::process::Command as StdCommand;

fn mnemonic(args: &[&str]) -> (String, String, i32) {
    let out = StdCommand::new(assert_cmd::cargo::cargo_bin("mnemonic"))
        .args(args)
        .output()
        .expect("invoke mnemonic");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().expect("mnemonic exited normally"),
    )
}

/// Version 12, one correctable error at data position 0.
const V12_ONE_ERROR: &str = "md1qgjtvyyy5jmpprjjtvyy49gqpsgwzyxhdmf46v9dqfmj";
/// The same card, corrected: BCH-valid, zero errors, version 12.
const V12_CLEAN: &str = "md1vgjtvyyy5jmpprjjtvyy49gqpsgwzyxhdmf46v9dqfmj";
/// A `md-codec-v0.16.2` string (pre-v0.30, header reads as version 0),
/// BCH-clean.
const LEGACY_CLEAN: &str = "md1qppqqxzxpp29gtcfh4dhmh72l6atuttfxe3cw2xenm";
/// A chunked card whose header version reads 9 (odd, above 8), one error.
const V9_ONE_ERROR: &str = "md1qkrk7qqq9pfdsssjjtvyyw2sqrqscy9qwadk7kvmkmvsg";
const V9_CLEAN: &str = "md1fkrk7qqq9pfdsssjjtvyyw2sqrqscy9qwadk7kvmkmvsg";

/// `LEGACY_CLEAN` with one substitution at data position 7 (`x` -> `q`).
fn legacy_one_error() -> String {
    let mut s: Vec<char> = LEGACY_CLEAN.chars().collect();
    assert_eq!(s[3 + 7], 'x', "fixture moved");
    s[3 + 7] = 'q';
    s.into_iter().collect()
}

#[test]
fn a_single_string_correction_on_an_unsupported_version_is_kept_and_exits_4() {
    let (out, err, code) = mnemonic(&["repair", "--md1", V12_ONE_ERROR]);
    assert_eq!(
        code, 22,
        "VERIFY-ME (ruling 8): not the atomic-fail 2, not the verified 5: {err}"
    );
    assert!(
        out.lines().any(|l| l == V12_CLEAN),
        "the corrected card must reach stdout: {out}"
    );
    assert!(out.contains("position 0: 'q' -> 'v'"), "the report: {out}");
    assert!(
        err.contains(
            "repair: corrected, but md1 version 12 is not one this release reads (it reads 1)"
        ),
        "stderr names the version and the one read: {err}"
    );
    assert!(!err.contains("newer md"), "{err}");
    // No output-class advisory: there is no descriptor to classify.
    assert!(!err.contains("note: stdout is"), "{err}");
}

#[test]
fn the_json_report_carries_the_unreadable_version_verdict() {
    let (out, err, code) = mnemonic(&["repair", "--json", "--md1", V12_ONE_ERROR]);
    assert_eq!(code, 22, "{err}");
    let v: serde_json::Value =
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("not JSON ({e}): {out}"));
    assert_eq!(v["kind"], "md1", "{v}");
    assert_eq!(v["verdict"], "unreadable_version", "{v}");
    assert_eq!(v["corrected_chunks"][0], V12_CLEAN, "{v}");
    assert_eq!(v["repairs"].as_array().map(Vec::len), Some(1), "{v}");
}

#[test]
fn a_clean_v12_card_exits_2_with_empty_stdout() {
    // Nothing to correct, and a version this build cannot read: NOT "already
    // valid" (never the success path's `repairs ? 5 : 0`).
    let (out, err, code) = mnemonic(&["repair", "--md1", V12_CLEAN]);
    assert_eq!(code, 2, "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(
        err.contains("md1 version 12 is not one this release reads (it reads 1)"),
        "{err}"
    );
}

/// R29: a genuine multi-chunk set at an unsupported version (three chunks
/// made at version 12, one correctable error in chunk 1) gives every corrected
/// string on stdout, one refusal line, exit 22.
#[test]
fn a_multi_chunk_set_at_an_unsupported_version_exits_22() {
    // md-cli's own fixtures: `md encode` of an 8-key wsh multi with 8
    // fingerprints, three chunks, made again at version 12.
    let clean = [
        "md1vmphyssps5a9kzzz2fdss3ef9kzz2jjtvyyh9ykcgfe9ykcgfmyyf3p354x66unx",
        "md1vmphyssxedssn62fdssn72sqrqscyuznjacvccqg3zyg3y3zygs7hqvvvgg37mdl",
        "md1vmphyss2y3nxvenx6yg3zyfz42424ttxvenxdnhwamh0ug3zygsdnkjgv0a8ljf8",
    ];
    let damaged = "md1vmphyssqedssn62fdssn72sqrqscyuznjacvccqg3zyg3y3zygs7hqvvvgg37mdl";
    let (out, err, code) = mnemonic(&[
        "repair", "--md1", clean[0], "--md1", damaged, "--md1", clean[2],
    ]);
    assert_eq!(code, 22, "{err}");
    for want in clean {
        assert!(out.lines().any(|l| l == want), "{out}");
    }
    assert_eq!(err.matches("corrected, but ").count(), 1, "{err}");
    assert!(
        err.contains(
            "repair: corrected, but md1 version 12 is not one this release reads (it reads 1)"
        ),
        "{err}"
    );
    assert!(!err.contains("newer md"), "{err}");
}

#[test]
fn a_legacy_card_is_corrected_without_the_newer_md_advice() {
    let bad = legacy_one_error();
    let (out, err, code) = mnemonic(&["repair", "--md1", &bad]);
    assert_eq!(code, 22, "{err}");
    assert!(out.contains("position 7: 'q' -> 'x'"), "{out}");
    assert!(out.lines().any(|l| l == LEGACY_CLEAN), "{out}");
    assert!(
        err.contains(
            "repair: corrected, but md1 version 0 is not one this release reads (it reads 1)"
        ),
        "{err}"
    );
    assert!(!err.contains("newer md"), "{err}");
}

#[test]
fn an_odd_version_above_8_is_not_sent_to_a_newer_md() {
    let (out, err, code) = mnemonic(&["repair", "--md1", V9_ONE_ERROR]);
    assert_eq!(code, 22, "{err}");
    assert!(out.lines().any(|l| l == V9_CLEAN), "{out}");
    assert!(
        err.contains(
            "repair: corrected, but md1 version 9 is not one this release reads (it reads 1)"
        ),
        "{err}"
    );
    assert!(!err.contains("newer md"), "{err}");
}
