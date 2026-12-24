//! v0.27.0 Phase 5 — `mnemonic bundle --import-json <FILE|->`.
//!
//! Per `design/PLAN_v0_27_0_bsms_round_trip_and_wallet_import_handoff.md`
//! §3.6 + §3.6.1. Cells exercise the consumer path that decodes an
//! `import-wallet --json` envelope and synthesizes a fresh bundle.

use assert_cmd::Command;
use miniscript::descriptor::checksum::Engine as ChecksumEngine;
use std::io::Write;
use std::path::{Path, PathBuf};

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from("tests/fixtures/wallet_import").join(name)
}

/// A wallet fixture whose keys agree with the path all of them share.
fn blob_with_true_keys(fixture: &Path) -> tempfile::TempPath {
    let text = std::fs::read_to_string(fixture).unwrap();
    let text = crate::key_at_path::keys_at_their_paths(&text, "48'/0'/0'/2'");
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(text.as_bytes()).unwrap();
    file.into_temp_path()
}

/// The `import-wallet --json` envelope of the 2-of-3 wallet that
/// `envelope_v0_27_0.json` holds, with keys that agree with their paths.
fn envelope_2of3() -> tempfile::TempPath {
    let blob = blob_with_true_keys(&fixture_path("bsms-2line-multi-2of3.txt"));
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["import-wallet", "--format", "bsms", "--json", "--blob"])
        .arg(&blob)
        .assert()
        .success();
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(&out.get_output().stdout).unwrap();
    file.into_temp_path()
}

/// Compute BIP-380 checksum for a descriptor body (no trailing `#xxx`).
fn checksum(desc_without_hash: &str) -> String {
    let mut eng = ChecksumEngine::new();
    eng.input(desc_without_hash).expect("ascii-only");
    eng.checksum()
}

/// Mainnet BIP-84 account xpub (reused from `cli_import_wallet_descriptor.rs`).
const A_XPUB: &str = "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX";

/// Run `bundle --import-json <FILE> --network mainnet --json` and parse
/// stdout as JSON.
fn run_bundle_import_json_file(envelope_path: &Path) -> serde_json::Value {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--import-json",
            envelope_path.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("bundle JSON invalid: {e}\nstdout was:\n{stdout}"))
}

// ============================================================================
// Cell 1 — `bundle --import-json` synthesizes a watch-only bundle from a
// Phase-4-emitted envelope (2-of-3 BSMS source).
// ============================================================================

#[test]
fn bundle_import_json_bsms_2of3_synthesizes_watch_only_bundle() {
    let p = envelope_2of3();
    let val = run_bundle_import_json_file(&p);
    assert_eq!(val["mode"].as_str(), Some("watch-only"));
    assert_eq!(val["ms1"].as_array().unwrap().len(), 3);
    for entry in val["ms1"].as_array().unwrap() {
        assert_eq!(
            entry.as_str(),
            Some(""),
            "watch-only synthesis must preserve SPEC §5.8 empty-string sentinels"
        );
    }
    // Descriptor passthrough: envelope's bundle.descriptor matches output.
    let descriptor = val["descriptor"].as_str().unwrap();
    let envelope: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    assert!(
        descriptor.starts_with("sh(multi(2,") && envelope[0]["bundle"]["descriptor"] == descriptor,
        "envelope descriptor must round-trip verbatim through bundle --import-json; got: {descriptor}"
    );
}

// ============================================================================
// Cell 2 — multisig synthesis preserves cosigner count (N=3) and per-cosigner
// xpub identity (chain_code + public_key) via mk1 round-trip.
// ============================================================================

#[test]
fn bundle_import_json_mk1_multi_decodes_to_n_slots_in_declaration_order() {
    let p = envelope_2of3();
    let val = run_bundle_import_json_file(&p);
    let mk1_outer = val["mk1"].as_array().expect("mk1 outer array");
    assert_eq!(mk1_outer.len(), 3, "2-of-3 must emit 3 mk1 chunk arrays");
    // Decode each mk1 → confirm fingerprints in declaration order match the
    // source envelope's multisig.cosigners[].master_fingerprint.
    let expected_fps = ["b8688df1", "5436d724", "28645006"];
    for (i, chunks) in mk1_outer.iter().enumerate() {
        let strs: Vec<&str> = chunks
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap())
            .collect();
        let card = mk_codec::decode(&strs).unwrap_or_else(|e| panic!("mk1[{i}]: {e:?}"));
        let fp = format!("{}", card.origin_fingerprint.unwrap());
        assert_eq!(
            fp, expected_fps[i],
            "mk1[{i}].origin_fingerprint declaration-order mismatch"
        );
    }
}

// ============================================================================
// Cell 3 — `bundle --import-json` ↔ `--scheme` mutex.
// ============================================================================

#[test]
fn bundle_import_json_with_template_flag_errors_mutex() {
    let p = envelope_2of3();
    let assertion = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--scheme",
            "wsh-sortedmulti",
            "--import-json",
            p.to_str().unwrap(),
        ])
        .assert()
        .failure();
    let stderr = String::from_utf8(assertion.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("cannot be used with") || stderr.contains("conflict"),
        "clap mutex error expected; got: {stderr}"
    );
}

// ============================================================================
// Cell 4 — `bundle --import-json` ↔ `--descriptor` mutex.
// ============================================================================

#[test]
fn bundle_import_json_with_descriptor_flag_errors_mutex() {
    let p = envelope_2of3();
    let assertion = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--descriptor",
            "wpkh(@0[deadbeef/84'/0'/0']/<0;1>/*)",
            "--import-json",
            p.to_str().unwrap(),
        ])
        .assert()
        .failure();
    let stderr = String::from_utf8(assertion.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("cannot be used with") || stderr.contains("conflict"),
        "clap mutex error expected; got: {stderr}"
    );
}

// ============================================================================
// Cell 5 — multi-entry envelope without --import-json-index errors.
// ============================================================================

fn multi_entry_envelope_json() -> String {
    // Two-entry envelope: same bundle shape repeated. Hand-rolled to avoid
    // dragging in a Bitcoin Core fixture.
    let one_entry: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(envelope_2of3()).unwrap()).unwrap();
    let entry = &one_entry.as_array().unwrap()[0];
    serde_json::to_string(&serde_json::Value::Array(vec![
        entry.clone(),
        entry.clone(),
    ]))
    .unwrap()
}

#[test]
fn bundle_import_json_multi_entry_without_index_errors() {
    let tmpdir = tempfile::tempdir().unwrap();
    let p = tmpdir.path().join("multi.json");
    std::fs::write(&p, multi_entry_envelope_json()).unwrap();
    let assertion = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--import-json",
            p.to_str().unwrap(),
        ])
        .assert()
        .failure();
    let stderr = String::from_utf8(assertion.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("envelope array has 2 entries"),
        "expected multi-entry-without-index error; got: {stderr}"
    );
}

// ============================================================================
// Cell 6 — `--import-json-index N` picks the correct entry.
// ============================================================================

#[test]
fn bundle_import_json_index_picks_correct_descriptor() {
    let tmpdir = tempfile::tempdir().unwrap();
    let p = tmpdir.path().join("multi.json");
    std::fs::write(&p, multi_entry_envelope_json()).unwrap();
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--import-json",
            p.to_str().unwrap(),
            "--import-json-index",
            "0",
            "--json",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let val: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    // Should produce the same bundle as the single-entry case (entry 0
    // is identical to the original envelope's bundle).
    assert_eq!(val["mode"].as_str(), Some("watch-only"));
    assert_eq!(val["ms1"].as_array().unwrap().len(), 3);
}

// ============================================================================
// Cell 7 — index out of bounds.
// ============================================================================

#[test]
fn bundle_import_json_index_out_of_bounds_errors() {
    let p = envelope_2of3();
    let assertion = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--import-json",
            p.to_str().unwrap(),
            "--import-json-index",
            "5",
        ])
        .assert()
        .failure();
    let stderr = String::from_utf8(assertion.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("out of range"),
        "expected out-of-range error; got: {stderr}"
    );
}

// ============================================================================
// Cell 8 — `--import-json -` reads envelope from stdin.
// ============================================================================

#[test]
fn bundle_import_json_stdin_dash_reads_envelope() {
    let envelope_json = std::fs::read_to_string(envelope_2of3()).unwrap();
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--import-json",
            "-",
            "--json",
        ])
        .write_stdin(envelope_json)
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let val: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["mode"].as_str(), Some("watch-only"));
}

// ============================================================================
// Cell 9 — `bundle --import-json --self-check` exercises the bundle's
// internal round-trip (synthesize → re-parse → verify match).
// ============================================================================

#[test]
fn bundle_import_json_self_check_round_trip_passes() {
    let p = envelope_2of3();
    Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--import-json",
            p.to_str().unwrap(),
            "--self-check",
        ])
        .assert()
        .success();
}

// ============================================================================
// Cell 10 — seed-overlay via `--slot @N.phrase=` on a watch-only envelope.
// The envelope must be built from a real-BIP-32-derivation source so the
// xpub-at-path comparison succeeds. Uses skip_middle_3of3 fixture xpubs
// at m/87'/0'/0' (mirrors cli_import_wallet_seed_overlay).
// ============================================================================

const BIP39_TEST_1: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn bsms_2line_from_body(body: &str) -> String {
    use miniscript::descriptor::checksum::Engine as ChecksumEngine;
    let mut e = ChecksumEngine::new();
    e.input(body).expect("ascii");
    let csum = e.checksum();
    format!("BSMS 1.0\n{body}#{csum}\n")
}

fn skip_middle_3of3_envelope_json() -> String {
    let body = "wsh(sortedmulti(2,\
[73c5da0a/87'/0'/0']xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM/<0;1>/*,\
[b8688df1/87'/0'/0']xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9/<0;1>/*,\
[28645006/87'/0'/0']xpub6DB7HNqw6CZojxN85NuFTPWZhi2FagSnexPS1rv3nYQhngkmdHgb7iebYvTFmFKKDA3ozf5yezDsCH6cXAw3WZijviSZtZC2hjHn2uazz4z/<0;1>/*))";
    let blob = bsms_2line_from_body(body);
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(["import-wallet", "--blob", "-", "--format", "bsms", "--json"])
        .write_stdin(blob)
        .assert()
        .success();
    String::from_utf8(out.get_output().stdout.clone()).unwrap()
}

#[test]
fn bundle_import_json_seed_overlay_via_slot_phrase_yields_full_for_overlaid_slot() {
    let envelope_json = skip_middle_3of3_envelope_json();
    let tmpdir = tempfile::tempdir().unwrap();
    let p = tmpdir.path().join("env.json");
    std::fs::write(&p, &envelope_json).unwrap();
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--import-json",
            p.to_str().unwrap(),
            "--slot",
            &format!("@0.phrase={BIP39_TEST_1}"),
            "--json",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let val: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    // Cosigner 0 now seeded → bundle.ms1[0] is non-empty; the other two
    // remain watch-only sentinels.
    let ms1 = val["ms1"].as_array().unwrap();
    assert!(
        !ms1[0].as_str().unwrap().is_empty(),
        "ms1[0] must be non-empty after seed overlay; got: {:?}",
        ms1[0]
    );
    assert_eq!(ms1[1].as_str(), Some(""));
    assert_eq!(ms1[2].as_str(), Some(""));
    // Hybrid mode: any-secret + any-watch.
    assert_eq!(val["mode"].as_str(), Some("full"));
}

// ============================================================================
// Cell 11 — conflict: `--slot @N.phrase=` on a slot with non-empty envelope
// ms1[N] is BadInput. To exercise this we need an envelope with ms1[N] != "",
// which only happens when import-wallet's seed-overlay attached entropy at
// emit time. We build one inline via import-wallet --ms1 <ms1-card>.
// ============================================================================

#[test]
fn bundle_import_json_overlay_on_seeded_slot_errors_conflict() {
    // Start with the skip_middle envelope and emit with --ms1 attached to
    // cosigner 0 via import-wallet seed-overlay (ms1-encoded form of the
    // BIP39_TEST_1 entropy). The toolkit's ms_codec ms1-encoded entropy for
    // "abandon × 11 about" is well-known.
    const MS1_TEST_1: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
    let body = "wsh(sortedmulti(2,\
[73c5da0a/87'/0'/0']xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM/<0;1>/*,\
[b8688df1/87'/0'/0']xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9/<0;1>/*,\
[28645006/87'/0'/0']xpub6DB7HNqw6CZojxN85NuFTPWZhi2FagSnexPS1rv3nYQhngkmdHgb7iebYvTFmFKKDA3ozf5yezDsCH6cXAw3WZijviSZtZC2hjHn2uazz4z/<0;1>/*))";
    let blob = bsms_2line_from_body(body);
    let import_out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "import-wallet",
            "--blob",
            "-",
            "--format",
            "bsms",
            "--ms1",
            MS1_TEST_1,
            "--json",
        ])
        .write_stdin(blob)
        .assert()
        .success();
    let envelope_json = String::from_utf8(import_out.get_output().stdout.clone()).unwrap();

    let tmpdir = tempfile::tempdir().unwrap();
    let p = tmpdir.path().join("env.json");
    std::fs::write(&p, &envelope_json).unwrap();
    // Now try to overlay --slot @0.phrase=... on a cosigner that already has
    // entropy in the envelope. This must error with the conflict message.
    let assertion = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--import-json",
            p.to_str().unwrap(),
            "--slot",
            &format!("@0.phrase={BIP39_TEST_1}"),
        ])
        .assert()
        .failure();
    let stderr = String::from_utf8(assertion.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("envelope already carries entropy for cosigner 0"),
        "expected envelope-already-seeded conflict; got: {stderr}"
    );
}

// ============================================================================
// Cell 12 — R0-scope round-trip per memory: bundle --import-json X | jq
// → verify-bundle --bundle-json <FILE>. The Phase-4-emitted envelope, when
// fed back through `bundle --import-json --json`, must produce a bundle
// JSON that verify-bundle then accepts as `result:"ok"`. Lossy synthesis
// surfaces as `result:"mismatch"`.
// ============================================================================

// ============================================================================
// Cell 13 — Phase 5 R0 I1 regression: tampered descriptor (valid checksum
// but for a different body) surfaces as a clean BIP-380 checksum error
// rather than a downstream confusing parse error.
// ============================================================================

#[test]
fn bundle_import_json_tampered_descriptor_emits_bip380_checksum_error() {
    // Read the v0.27.0 envelope fixture, then mutate one byte of the
    // descriptor body (changing `b8688df1` to `b8688df0`); the original
    // checksum no longer validates against the mutated body.
    let envelope_path = envelope_2of3();
    let raw = std::fs::read_to_string(&envelope_path).unwrap();
    let mutated = raw.replace("b8688df1/48'/0'/0'", "b8688df0/48'/0'/0'");
    assert_ne!(raw, mutated, "fixture must contain the source fingerprint");
    let tmpdir = tempfile::tempdir().unwrap();
    let p = tmpdir.path().join("tampered.json");
    std::fs::write(&p, mutated).unwrap();

    let assertion = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--import-json",
            p.to_str().unwrap(),
        ])
        .assert()
        .failure();
    let stderr = String::from_utf8(assertion.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("BIP-380 checksum validation failed"),
        "tampered descriptor must surface as a clean BIP-380 checksum error; got: {stderr}"
    );
}

#[test]
fn bundle_import_json_to_verify_bundle_round_trip_yields_ok() {
    let envelope_json = skip_middle_3of3_envelope_json();
    let tmpdir = tempfile::tempdir().unwrap();
    let env_p = tmpdir.path().join("env.json");
    std::fs::write(&env_p, &envelope_json).unwrap();

    // Synthesize via bundle --import-json --json.
    let bundle_out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--import-json",
            env_p.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success();
    let bundle_stdout = String::from_utf8(bundle_out.get_output().stdout.clone()).unwrap();
    let bundle_val: serde_json::Value = serde_json::from_str(&bundle_stdout).unwrap();
    let bundle_path = tmpdir.path().join("bundle.json");
    let mut f = std::fs::File::create(&bundle_path).unwrap();
    f.write_all(
        serde_json::to_string_pretty(&bundle_val)
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    drop(f);

    // Verify-bundle round-trip via --bundle-json.
    let env_val: serde_json::Value = serde_json::from_str(&envelope_json).unwrap();
    let cosigners = env_val.as_array().unwrap()[0]["bundle"]["multisig"]["cosigners"]
        .as_array()
        .unwrap();
    let mut args: Vec<String> = vec![
        "verify-bundle".into(),
        "--network".into(),
        "mainnet".into(),
        "--scheme".into(),
        "wsh-sortedmulti".into(),
        "--multisig-path-family".into(),
        "bip87".into(),
        "--threshold".into(),
        "2".into(),
        "--bundle-json".into(),
        bundle_path.to_str().unwrap().to_string(),
        "--json".into(),
    ];
    for (i, c) in cosigners.iter().enumerate() {
        args.push("--slot".into());
        args.push(format!("@{i}.xpub={}", c["xpub"].as_str().unwrap()));
        args.push("--slot".into());
        args.push(format!(
            "@{i}.fingerprint={}",
            c["master_fingerprint"].as_str().unwrap()
        ));
    }
    let verify_out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(&args)
        .assert()
        .success();
    let verify_stdout = String::from_utf8(verify_out.get_output().stdout.clone()).unwrap();
    let verify_val: serde_json::Value = serde_json::from_str(&verify_stdout).unwrap();
    assert_eq!(
        verify_val["result"].as_str(),
        Some("ok"),
        "round-trip verify-bundle must yield result=ok; got: {verify_val}"
    );
}

// ============================================================================
// Regression — human-readable cosigner-summary stderr emits K (not N) on the
// descriptor-mode --import-json path.
//
// Pre-fix bug: `build_unified_card` set `threshold` to `args.threshold.or(N)`,
// where args.threshold is None on --import-json — so a 2-of-3 wallet rendered
// `# Threshold: 3 of 3`. The descriptor's true K=2 is encoded in the md1 body
// (verifiable via the existing JSON-output cells) but was masked at the
// stderr-display layer. Fix: extract K from the reassembled descriptor's
// multi-family node and prefer it over the N fallback.
// ============================================================================

#[test]
fn bundle_import_json_stderr_threshold_uses_descriptor_k_not_cosigner_count() {
    let p = envelope_2of3();
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--import-json",
            p.to_str().unwrap(),
        ])
        .assert()
        .success();
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("# Threshold: 2 of 3"),
        "stderr cosigner-summary must show descriptor K=2 (not cosigner N=3) for a 2-of-3 wallet on --import-json; got stderr:\n{stderr}"
    );
    assert!(
        !stderr.contains("# Threshold: 3 of 3"),
        "stderr must NOT report K=N for a 2-of-3 wallet (pre-fix bug); got stderr:\n{stderr}"
    );
}

// ============================================================================
// Per-format regression coverage for `# Threshold: K of N` stderr display.
//
// The pre-fix bug at build_unified_card masked K with N on any descriptor-mode
// --import-json path; the fix extracts K from the reassembled descriptor's
// multi-family node so every foreign format that flows through this code path
// is covered uniformly. One cell per parser × the canonical 2-of-3 fixture +
// one K≠N robustness cell (3-of-5) so future regressions in any single parser
// or in the descriptor-K extractor itself surface immediately.
// ============================================================================

/// Run `import-wallet --format <fmt> --blob <blob> --json` and capture the
/// envelope to a tempdir file. Then run `bundle --import-json --network
/// mainnet` against the captured envelope and return its stderr.
fn import_then_bundle_stderr(format: &str, fixture: &Path) -> String {
    let blob_path = blob_with_true_keys(fixture);
    let tmpdir = tempfile::tempdir().unwrap();
    let envelope_path = tmpdir.path().join("envelope.json");
    // The Coldcard and Jade fixtures state each key's own fingerprint, which
    // `bundle` refuses as an origin; a real file states the master's.
    let mut blob = std::fs::read_to_string(blob_path).unwrap();
    for (own, master) in [
        ("34A3A4F1", "B8688DF1"),
        ("FF9DFBCF", "28645006"),
        ("B7F7DFEA", "5436D724"),
        ("D880D7D8", "11111111"),
        ("A7BEA80D", "22222222"),
    ] {
        blob = blob.replace(own, master);
    }
    let blob_copy = tmpdir.path().join("blob");
    std::fs::write(&blob_copy, blob).unwrap();
    let envelope_bytes = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "import-wallet",
            "--format",
            format,
            "--blob",
            blob_copy.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    std::fs::write(&envelope_path, &envelope_bytes).unwrap();
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--import-json",
            envelope_path.to_str().unwrap(),
        ])
        .assert()
        .success();
    String::from_utf8(out.get_output().stderr.clone()).unwrap()
}

fn assert_threshold_stderr(stderr: &str, k: u8, n: u8) {
    let expected = format!("# Threshold: {k} of {n}");
    assert!(
        stderr.contains(&expected),
        "expected stderr to contain '{expected}'; got stderr:\n{stderr}"
    );
}

#[test]
fn bundle_import_json_stderr_threshold_bitcoin_core_2of3() {
    let p = fixture_path("core-multisig-2of3.json");
    let stderr = import_then_bundle_stderr("bitcoin-core", &p);
    assert_threshold_stderr(&stderr, 2, 3);
}

#[test]
fn bundle_import_json_stderr_threshold_coldcard_multisig_2of3() {
    let p = fixture_path("coldcard-ms-2of3-p2wsh-with-xfp.txt");
    let stderr = import_then_bundle_stderr("coldcard-multisig", &p);
    assert_threshold_stderr(&stderr, 2, 3);
}

#[test]
fn bundle_import_json_stderr_threshold_electrum_2of3() {
    let p = fixture_path("electrum-multisig-2of3-wsh.json");
    let stderr = import_then_bundle_stderr("electrum", &p);
    assert_threshold_stderr(&stderr, 2, 3);
}

#[test]
fn bundle_import_json_stderr_threshold_jade_2of3() {
    let p = fixture_path("jade-multisig-2of3-p2wsh.json");
    let stderr = import_then_bundle_stderr("jade", &p);
    assert_threshold_stderr(&stderr, 2, 3);
}

#[test]
fn bundle_import_json_stderr_threshold_sparrow_2of3() {
    let p = fixture_path("sparrow-multisig-2of3-p2wsh-sortedmulti.json");
    let stderr = import_then_bundle_stderr("sparrow", &p);
    assert_threshold_stderr(&stderr, 2, 3);
}

#[test]
fn bundle_import_json_stderr_threshold_specter_2of3() {
    let p = fixture_path("specter-multisig-2of3-p2wsh-sortedmulti.json");
    let stderr = import_then_bundle_stderr("specter", &p);
    assert_threshold_stderr(&stderr, 2, 3);
}

/// K-not-equal-to-N robustness: 3-of-5 stresses the descriptor-K extractor
/// against a case where neither K nor N could be confused with cosigner-count
/// or with each other.
#[test]
fn bundle_import_json_stderr_threshold_coldcard_multisig_3of5() {
    let p = fixture_path("coldcard-ms-3of5-p2wsh.txt");
    let stderr = import_then_bundle_stderr("coldcard-multisig", &p);
    assert_threshold_stderr(&stderr, 3, 5);
}

// ============================================================================
// T1/T2 (SPEC_path_raw_bracketed_bare_unification.md §8) — `bundle --import-json`
// must emit BARE origin paths, not the bracketed `m/[fp/path]` pollution.
// Regression guards for the §1.1 cosmetic bug (path_raw deletion cycle).
// ============================================================================

// T1 — multisig cosigner JSON `origin_path` is bare `m/48'/0'/0'/2'`, not
// the bracketed `m/[fp/48'/0'/0'/2']` that the overloaded path_raw produced.
#[test]
fn bundle_import_json_cosigner_origin_path_is_bare_not_bracketed() {
    let p = envelope_2of3();
    let val = run_bundle_import_json_file(&p);
    let cosigners = val["multisig"]["cosigners"]
        .as_array()
        .expect("multisig.cosigners array");
    assert_eq!(cosigners.len(), 3, "2-of-3 fixture has 3 cosigners");
    for c in cosigners {
        let op = c["origin_path"].as_str().expect("origin_path string");
        assert_eq!(
            op, "m/48'/0'/0'/2'",
            "cosigner origin_path must be bare m/path (was the bracketed m/[fp/path]); got {op}"
        );
        assert!(
            !op.contains('['),
            "origin_path must not carry a bracket; got {op}"
        );
    }
}

// T2 — the engraving-card text (no --json) shows the bare origin, not the
// fingerprint-duplicated bracket `(fp @ [fp/path])`.
#[test]
fn bundle_import_json_engraving_card_origin_is_bare() {
    let p = envelope_2of3();
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--import-json",
            p.to_str().unwrap(),
        ])
        .assert()
        .success();
    // The per-slot engraving-card summary (`@N: … (fp @ origin)`) is on stderr.
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("b8688df1 @ m/48'/0'/0'/2'"),
        "engraving card must show bare `fp @ m/path`; got stderr:\n{stderr}"
    );
    assert!(
        !stderr.contains("@ [b8688df1"),
        "engraving card must NOT show the bracketed fingerprint-duplicated origin; got stderr:\n{stderr}"
    );
}

// ============================================================================
// G-A (FOLLOWUP self-check-ms1-iteration, R0 C1a) — a SEEDED import-json
// envelope (ms1[0] != "" from import-wallet --ms1, NO --slot arg) must PASS
// `bundle --import-json --self-check`. The corrected self-check oracle keys off
// resolved_slots[i].entropy (set from the envelope at synthesis) so the
// populated ms1[0] round-trips; the pre-fix `args.slot` oracle (empty here)
// would have false-rejected this valid bundle.
// ============================================================================
#[test]
fn bundle_import_json_seeded_ms1_self_check_passes() {
    const MS1_TEST_1: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
    let body = "wsh(sortedmulti(2,\
[73c5da0a/87'/0'/0']xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM/<0;1>/*,\
[b8688df1/87'/0'/0']xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9/<0;1>/*,\
[28645006/87'/0'/0']xpub6DB7HNqw6CZojxN85NuFTPWZhi2FagSnexPS1rv3nYQhngkmdHgb7iebYvTFmFKKDA3ozf5yezDsCH6cXAw3WZijviSZtZC2hjHn2uazz4z/<0;1>/*))";
    let blob = bsms_2line_from_body(body);
    let import_out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "import-wallet",
            "--blob",
            "-",
            "--format",
            "bsms",
            "--ms1",
            MS1_TEST_1,
            "--json",
        ])
        .write_stdin(blob)
        .assert()
        .success();
    let envelope_json = String::from_utf8(import_out.get_output().stdout.clone()).unwrap();

    let tmpdir = tempfile::tempdir().unwrap();
    let p = tmpdir.path().join("seeded-env.json");
    std::fs::write(&p, &envelope_json).unwrap();

    // bundle --import-json <seeded> --self-check → must succeed (exit 0).
    Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--import-json",
            p.to_str().unwrap(),
            "--self-check",
            "--no-engraving-card",
        ])
        .assert()
        .success();
}

// ============================================================================
// Consensus-masked older() advisory on `bundle --import-json`
// (SPEC_older_timelock_advisory, Task 5 — Adapter-A hook, Site 2).
//
// Builds an envelope whose `bundle.descriptor` carries an `older()` operand by
// rewrapping the canonical 2-of-3 fixture's cosigner keys in
// `wsh(and_v(v:multi(2,...),older(N)))` and running import-wallet on it. The import-json
// site re-parses this descriptor into an MdDescriptor before emitting, so the
// Site-2 hook must surface the consensus-masked advisory on stderr (exit 0).
// ============================================================================

/// Read the canonical 2-of-3 envelope fixture and build, through
/// `import-wallet`, the envelope of a `wsh(and_v(v:multi(2, <fixture cosigner
/// keys>), older(<operand>)))` descriptor. The 3 cosigner keys are lifted
/// verbatim from the fixture.
fn masked_older_envelope_json(operand: u32) -> String {
    let raw = std::fs::read_to_string(envelope_2of3()).unwrap();
    let env: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let orig = env[0]["bundle"]["descriptor"].as_str().unwrap().to_string();
    // Extract `2,<k1>,<k2>,<k3>` from `sh(multi(2,...))#csum`.
    let inner = orig
        .strip_prefix("sh(multi(")
        .expect("fixture descriptor is sh(multi(...))");
    let inner = inner.rsplit_once(")#").map(|(a, _)| a).unwrap_or(inner);
    let inner = inner.strip_suffix(')').unwrap_or(inner);
    let body = format!("wsh(and_v(v:multi({inner}),older({operand})))");
    // Build the envelope through import-wallet (not by editing a field of an
    // honest one): FIX-V7 2.5 refuses an envelope whose parts disagree.
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "import-wallet",
            "--format",
            "descriptor",
            "--blob",
            "-",
            "--json",
        ])
        .write_stdin(format!("{body}\n"))
        .assert()
        .success();
    String::from_utf8(out.get_output().stdout.clone()).unwrap()
}

#[test]
fn bundle_import_json_masked_older_emits_advisory() {
    let envelope_json = masked_older_envelope_json(65536);
    let tmpdir = tempfile::tempdir().unwrap();
    let p = tmpdir.path().join("masked-older.json");
    std::fs::write(&p, &envelope_json).unwrap();
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--import-json",
            p.to_str().unwrap(),
            "--no-engraving-card",
        ])
        .assert()
        .success();
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("advisory: older(65536) is consensus-masked"),
        "import-json masked older() must emit the consensus-masked advisory; got stderr:\n{stderr}"
    );
}

#[test]
fn bundle_import_json_clean_older_emits_no_advisory() {
    // older(2016) is a valid 16-bit relative timelock → NO advisory. Guards
    // against the Site-2 hook firing on clean operands.
    let envelope_json = masked_older_envelope_json(2016);
    let tmpdir = tempfile::tempdir().unwrap();
    let p = tmpdir.path().join("clean-older.json");
    std::fs::write(&p, &envelope_json).unwrap();
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--import-json",
            p.to_str().unwrap(),
            "--no-engraving-card",
        ])
        .assert()
        .success();
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(
        !stderr.contains("advisory: older"),
        "clean older(2016) must NOT emit an older() advisory; got stderr:\n{stderr}"
    );
}

// ============================================================================
// Cycle A residue-reject floor — old `--json` replay of a fixed-step envelope
// (M-1 item 4)
// ============================================================================

/// A `bundle --import-json` replay of an envelope whose `bundle.descriptor`
/// carries a FIXED use-site step (`/0/*`) — the shape a PRE-FIX toolkit
/// version would have emitted after silently collapsing the step — must now
/// HARD-REJECT rather than re-synthesize the wrong (collapsed) card
/// (SPEC_cycleA_descriptor_use_site_collapse.md §1/§6). The replay re-parses
/// the descriptor through `concrete_keys_to_placeholders` → `parse_descriptor`
/// (bundle.rs `bundle_run_from_import_json`), so the shared residue-reject
/// floor fires → `DescriptorParse` / exit 2 / "re-parse failed" + multipath
/// remedy. Born-green.
///
/// Construction: generate a genuine `<0;1>/*` envelope via
/// `import-wallet --format descriptor --json`, then rewrite ONLY its
/// `bundle.descriptor` use-site to `/0/*` (recomputing the BIP-380 checksum so
/// the reject fires at the residue floor, not the envelope checksum
/// validator). The mk1/ms1 cards are left intact — the reject fires on the
/// descriptor re-parse before any card cross-check, exactly as an old-envelope
/// replay would hit it.
#[test]
fn bundle_import_json_fixed_step_descriptor_replay_rejects() {
    // 1. Generate a real single-sig `<0;1>/*` envelope.
    let good_desc = format!("wpkh([704c7836/84'/0'/0']{A_XPUB}/<0;1>/*)");
    let imp = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "import-wallet",
            "--format",
            "descriptor",
            "--blob",
            "-",
            "--json",
        ])
        .write_stdin(format!("{good_desc}\n"))
        .assert()
        .success();
    let envelope_json = String::from_utf8(imp.get_output().stdout.clone()).unwrap();
    let mut envelope: serde_json::Value =
        serde_json::from_str(&envelope_json).expect("import --json is valid JSON");

    // 2. Rewrite the envelope descriptor use-site `/<0;1>/*` → `/0/*`, with a
    //    freshly-recomputed BIP-380 checksum.
    let fixed_body = format!("wpkh([704c7836/84'/0'/0']{A_XPUB}/0/*)");
    let fixed_with_csum = format!("{fixed_body}#{}", checksum(&fixed_body));
    envelope[0]["bundle"]["descriptor"] = serde_json::Value::String(fixed_with_csum);
    let mutated = serde_json::to_string(&envelope).unwrap();

    // 3. Replay via `bundle --import-json -` → must reject.
    let assertion = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args([
            "bundle",
            "--network",
            "mainnet",
            "--import-json",
            "-",
            "--no-engraving-card",
        ])
        .write_stdin(mutated)
        .assert()
        .failure();
    let stderr = String::from_utf8(assertion.get_output().stderr.clone()).unwrap();
    let code = assertion.get_output().status.code().unwrap_or(-1);
    assert_eq!(
        code, 2,
        "fixed-step envelope replay must reject exit 2; stderr: {stderr}"
    );
    assert!(
        stderr.contains("import-json"),
        "reject must be scoped to the --import-json replay; stderr: {stderr}"
    );
    assert!(
        stderr.contains("multipath") && stderr.contains("<a;b>"),
        "expected the multipath `/<a;b>/*` remedy pointer; stderr: {stderr}"
    );
    assert!(
        stderr.contains("/0/*"),
        "reject must name the offending fixed-step residue; stderr: {stderr}"
    );
}
