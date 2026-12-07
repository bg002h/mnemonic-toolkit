//! v0.13.0 P2.2 — `secret_advisory::warn_if_world_readable` shared
//! helper lint pin (R0 Q5 fold).
//!
//! At P2.2 GREEN, `emit_world_readable_advisory` is extracted from its
//! private home at `src/cmd/seed_xor.rs:425-445` into
//! `src/secret_advisory.rs::warn_if_world_readable`, and 3 call sites
//! are updated in lockstep:
//!   - `src/cmd/seed_xor.rs` (was inline; now calls helper)
//!   - `src/cmd/final_word.rs` (was inline; now calls helper)
//!   - `src/cmd/slip39.rs` (NEW; first-time call site)
//!
//! This lint pins:
//!   1. `secret_advisory.rs` exposes `warn_if_world_readable` (post-extraction).
//!   2. All 3 call sites reference it (`warn_if_world_readable`
//!      appears in each cmd/*.rs).
//!   3. `cmd/seed_xor.rs` no longer defines its own
//!      `emit_world_readable_advisory` (the extracted-out signal —
//!      partial migration would leave both helpers existing, which
//!      this lint catches).
//!
//! All assertions FAIL at RED — the extraction happens at GREEN.

use std::fs;
use std::path::Path;

fn read_or_panic(p: &str) -> String {
    fs::read_to_string(Path::new(p)).unwrap_or_else(|e| panic!("failed to read {p}: {e}"))
}

#[test]
fn secret_advisory_has_no_world_readable_helper() {
    let src = read_or_panic("src/secret_advisory.rs");
    assert!(
        !src.contains("fn warn_if_world_readable"),
        "secret_advisory.rs must not define warn_if_world_readable: split --json-out writes a \
         new owner-only file (FIX_cc1205_tk_outputs_restore)"
    );
}

#[test]
fn cmd_seed_xor_writes_new_file_and_no_longer_warns() {
    let src = read_or_panic("src/cmd/seed_xor.rs");
    assert!(
        src.contains("write_new_file(\"--json-out\"") && !src.contains("warn_if_world_readable("),
        "src/cmd/seed_xor.rs must write --json-out via output_file::write_new_file and not warn"
    );
}

#[test]
fn cmd_final_word_writes_private_and_no_longer_warns() {
    // U6: final-word `--json-out` goes through write_private (0600), so there is
    // no permission advisory left to call.
    let src = read_or_panic("src/cmd/final_word.rs");
    assert!(
        src.contains("write_private(") && !src.contains("warn_if_world_readable("),
        "src/cmd/final_word.rs must write via write_private and not call warn_if_world_readable"
    );
}

#[test]
fn cmd_slip39_writes_new_file_and_no_longer_warns() {
    let src = read_or_panic("src/cmd/slip39.rs");
    assert!(
        src.contains("write_new_file(\"--json-out\"") && !src.contains("warn_if_world_readable("),
        "src/cmd/slip39.rs must write --json-out via output_file::write_new_file and not warn"
    );
}

#[test]
fn cmd_seed_xor_no_longer_defines_private_emit_world_readable() {
    // Partial-migration guard: after extraction, the private helper
    // definition in cmd/seed_xor.rs is deleted. Re-defining it would
    // mean two parallel helpers exist — the lint catches that.
    let src = read_or_panic("src/cmd/seed_xor.rs");
    assert!(
        !src.contains("fn emit_world_readable_advisory"),
        "src/cmd/seed_xor.rs must NOT define its own fn emit_world_readable_advisory \
         after the extraction to secret_advisory::warn_if_world_readable \
         (Q5 fold partial-migration guard); found the private definition still in place"
    );
}
