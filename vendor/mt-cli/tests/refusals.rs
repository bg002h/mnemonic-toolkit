//! §8 in full — one test per refusal, and the list they are checked against.
//!
//! **Every fixture here is CLEAN IN ALL OTHER RESPECTS**, so it trips exactly
//! one refusal. Several would otherwise trip two — an oversized transaction is
//! also value-blind, an unsigned one is also unfinalized — and a fixture
//! tripping the *wrong* refusal still passes a naive test that only checks the
//! run failed.
//!
//! The base material in `fixtures/p5_base.json` comes from a real regtest node;
//! the **defect** each refusal needs is introduced here, one field at a time, so
//! "it trips exactly one" is visible in the source rather than buried in a blob.
//!
//! **These tests being green proves nothing on its own.** A refusal test that
//! passes against code with the check deleted is testing nothing, and this
//! constellation has paid for that twice. `scripts/mutate-refusals.sh` neuters
//! each named check and asserts its test goes red; `scripts/check-refusal-coverage.sh`
//! asserts this file and `refusals.toml` are a bijection.

use assert_cmd::Command;
use bitcoin::consensus::{deserialize, serialize};
use std::io::Write;

mod common;
use common::exit::{INVALID, IO, NO, OK, REFUSED, REPAIRED, USAGE};
use common::{fixture_txids, node_stub};

/// `mt`, offline by default: no `bitcoin-cli` on the child's `PATH`, so a
/// machine with one never sends it fixture txids. A test that wants a node
/// names a stub with `--bitcoin-cli`.
fn mt() -> Command {
    let mut c = Command::cargo_bin("mt").unwrap();
    c.env("PATH", "/nonexistent");
    c
}

fn base() -> serde_json::Value {
    let p = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/p5_base.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn s(v: &serde_json::Value, k: &str) -> String {
    v[k].as_str()
        .unwrap_or_else(|| panic!("fixture {k} missing"))
        .to_string()
}

/// Write a fixture to a file **mode 0600**, so §8.2g's warning does not fire and
/// pollute every assertion in this file with output it did not ask for.
fn tmp(body: &str) -> tempfile::NamedTempFile {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(body.as_bytes()).unwrap();
    f.flush().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(f.path(), std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    f
}

fn b64_decode(s: &str) -> Vec<u8> {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut acc, mut bits, mut out) = (0u32, 0u32, Vec::new());
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace()) {
        if c == b'=' {
            break;
        }
        acc = (acc << 6) | T.iter().position(|&t| t == c).unwrap() as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xFF) as u8);
        }
    }
    out
}

fn b64_encode(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= c.len() {
                out.push(T[((n >> (18 - 6 * i)) & 0x3F) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn hex_of(bytes: &[u8]) -> String {
    use core::fmt::Write as _;
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}

/// Run `mt encode` on a fixture file, offline, and return `(stdout, stderr, rc)`.
fn encode(body: &str, extra: &[&str]) -> (String, String, Option<i32>) {
    let f = tmp(body);
    let mut c = mt();
    c.env("PATH", "/nonexistent").args(["encode", "--offline"]);
    c.args(extra);
    let out = c.arg("--in").arg(f.path()).output().unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code(),
    )
}

/// Assert a refusal fired, named its section, exited with its exit-code
/// class (mnemonic-engrave `SPEC_constellation_exit_codes.md` §3; the class is
/// also the row's `class` in `refusals.toml`), and produced NO artifact.
///
/// **The stdout clause is not incidental.** §1.1's documented pipeline pipes
/// `mt`'s stdout onward, so a refusal that still printed strings would let a
/// transaction that failed `mt`'s own checks reach the steel anyway.
fn assert_refused(stdout: &str, stderr: &str, rc: Option<i32>, class: i32, section: &str) {
    assert_eq!(
        rc,
        Some(class),
        "expected a {section} refusal, exit {class}.\n{stderr}"
    );
    assert!(
        stderr.contains(&format!("REFUSED — {section},")),
        "expected a {section} refusal, got:\n{stderr}"
    );
    assert!(
        stdout.trim().is_empty(),
        "a refusal still wrote to stdout — the pipeline would engrave it:\n{stdout}"
    );
}

// ── §8.1 — not fully finalized, by the PSBT's own vocabulary ─────────────────

#[test]
fn refuses_an_unfinalized_psbt() {
    let v = base();
    let (out, err, rc) = encode(&s(&v, "unfinalized_psbt_b64"), &[]);
    assert_refused(&out, &err, rc, INVALID, "§8.1");
    assert!(
        err.contains("PSBT_IN_FINAL_SCRIPTSIG") || err.contains("PSBT_IN_FINAL_SCRIPTWITNESS"),
        "§8.1 must refuse in the PSBT's OWN vocabulary: {err}"
    );
    // §8's closing line: every refusal names the number that caused it.
    assert!(err.contains("2 of 2 inputs"), "the count is missing: {err}");
}

/// The control that makes the one above mean something: the SAME transaction,
/// finalized, encodes cleanly. Without it, a fixture broken in some unrelated
/// way would still pass.
#[test]
fn the_same_transaction_finalized_encodes() {
    let v = base();
    let (out, err, rc) = encode(&s(&v, "finalized_psbt_b64"), &[]);
    assert_eq!(
        rc,
        Some(OK),
        "the clean base fixture does not encode: {err}"
    );
    assert!(out.lines().count() > 1, "no strings on stdout");
    assert!(out.lines().all(|l| l.starts_with("mt1")));
}

// ── §8.2b — value-blind acceptance ──────────────────────────────────────────

#[test]
fn refuses_an_absurd_fee_rate() {
    // The RAW form plus an operator-asserted value: a huge input against the
    // real outputs. Nothing else about it is wrong -- it is the same signed
    // transaction the control encodes.
    let v = base();
    let (out, err, rc) = encode(
        &s(&v, "raw_hex"),
        &["--input-value", "0:100.0", "--input-value", "1:5.0"],
    );
    assert_refused(&out, &err, rc, INVALID, "§8.2b");
    assert!(err.contains("25,000"), "the ceiling is not named: {err}");
    assert!(
        err.contains("sat/vB"),
        "§8.2b's verdict must carry the RATE that caused it: {err}"
    );
}

#[test]
fn refuses_outputs_that_exceed_inputs() {
    let v = base();
    let (out, err, rc) = encode(
        &s(&v, "raw_hex"),
        &["--input-value", "0:0.001", "--input-value", "1:0.001"],
    );
    assert_refused(&out, &err, rc, INVALID, "§8.2b");
    assert!(
        err.contains("spends more than it takes in"),
        "expected SendingTooMuch, got: {err}"
    );
}

/// Two inputs naming one outpoint. Only one can ever be spent, so the
/// transaction is dead on arrival however well-formed it looks — and every
/// other refusal in §8 passes it.
#[test]
fn refuses_a_duplicate_outpoint() {
    let v = base();
    let mut tx: bitcoin::Transaction = deserialize(&hex_to_bytes(&s(&v, "raw_hex"))).unwrap();
    tx.input[1].previous_output = tx.input[0].previous_output;
    let (out, err, rc) = encode(&hex_of(&serialize(&tx)), &[]);
    assert_refused(&out, &err, rc, INVALID, "§8.2b");
    assert!(err.contains("repeats outpoint"), "got: {err}");
}

/// An empty `vin` spends nothing. `rust-bitcoin`'s `verify_transaction` is a
/// per-input loop, so it iterates zero times and returns success.
#[test]
fn refuses_an_empty_vin() {
    let v = base();
    let mut tx: bitcoin::Transaction = deserialize(&hex_to_bytes(&s(&v, "raw_hex"))).unwrap();
    tx.input.clear();
    let (out, err, rc) = encode(&hex_of(&serialize(&tx)), &[]);
    assert_refused(&out, &err, rc, INVALID, "§8.2b");
    assert!(err.contains("0 inputs"), "got: {err}");
}

/// **No minimum fee — a WARNING below 10 sat/vB.** A refusal floor would
/// hardcode today's relay policy into an artifact meant to be broadcast in 2040,
/// the same mistake as engraving a dollar figure.
#[test]
fn a_low_fee_warns_and_does_not_refuse() {
    let v = base();
    let tx: bitcoin::Transaction = deserialize(&hex_to_bytes(&s(&v, "raw_hex"))).unwrap();
    let out_total: u64 = tx.output.iter().map(|o| o.value.to_sat()).sum();
    // A fee of ~1 sat/vB: just above the outputs.
    let vb = tx.weight().to_vbytes_ceil();
    let claimed = out_total + vb;
    // Split across BOTH inputs: §8.2b's arithmetic is over the TOTAL, and a
    // partially-supplied set leaves it unknown rather than low -- which would
    // make this test pass for the wrong reason.
    let half = sats_to_btc(claimed / 2);
    let rest = sats_to_btc(claimed - claimed / 2);
    let (_, err, rc) = encode(
        &s(&v, "raw_hex"),
        &[
            "--input-value",
            &format!("0:{half}"),
            "--input-value",
            &format!("1:{rest}"),
        ],
    );
    assert_eq!(rc, Some(OK), "a low fee must NOT refuse: {err}");
    assert!(
        err.contains("WARNING: fee rate is"),
        "no low-fee warning: {err}"
    );
    // N13-lowfee: headline carries the fee and the size; no "parent fee".
    assert!(
        err.contains(&format!(" sat/vB ({vb} sat over {vb} vB).")),
        "{err}"
    );
    assert!(!err.contains("parent fee"), "{err}");
    for text in [
        "A fee has to be high enough to motivate a miner AT THE TIME IT IS BROADCAST",
        "The rate uses the input values in the report; check any marked CLAIMED.",
        "If this transaction has not been broadcast, the signers can rebuild it at a higher fee and re-sign it before you engrave it.",
        "which needs a key for that output but none from the original signers; the fee and size above give the combined rate",
        "or out-of-band submission directly to a miner, which bypasses relay policy entirely. Neither is guaranteed.",
    ] {
        assert!(
            err.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .contains(text),
            "missing {text:?}: {err}"
        );
    }
    assert!(
        err.contains("CPFP"),
        "the warning must name the way out: {err}"
    );
    assert!(
        !err.contains("REFUSED"),
        "a low fee was refused; §8.2b rules a warning: {err}"
    );
}

// ── §8.2d — non_witness_utxo must hash to the input's txid ──────────────────

#[test]
fn refuses_a_non_witness_utxo_that_does_not_hash_to_its_input() {
    let v = base();
    let mut psbt = bitcoin::Psbt::deserialize(&b64_decode(&s(&v, "finalized_psbt_b64"))).unwrap();
    // ONE field, and one that keeps the record a well-formed transaction: bump
    // the previous transaction's locktime. Its txid changes; nothing else does.
    let prev = psbt.inputs[0]
        .non_witness_utxo
        .as_mut()
        .expect("fixture has no non_witness_utxo");
    prev.lock_time = bitcoin::absolute::LockTime::from_consensus(
        prev.lock_time.to_consensus_u32().wrapping_add(1),
    );

    let (out, err, rc) = encode(&b64_encode(&psbt.serialize()), &[]);
    assert_refused(&out, &err, rc, INVALID, "§8.2d");
    // "A mismatch is a refusal naming BOTH txids."
    let want = psbt.unsigned_tx.input[0].previous_output.txid.to_string();
    let got = psbt.inputs[0]
        .non_witness_utxo
        .as_ref()
        .unwrap()
        .compute_txid()
        .to_string();
    assert!(err.contains(&want), "the input's txid is missing: {err}");
    assert!(
        err.contains(&got),
        "the record's own hash is missing: {err}"
    );
}

/// The binding is what §8.6 leans on when it accepts legacy inputs, so the
/// UNMUTATED record must read as **verified** — not merely "not refused".
#[test]
fn a_matching_non_witness_utxo_is_reported_as_txid_bound() {
    let v = base();
    let (_, err, rc) = encode(&s(&v, "finalized_psbt_b64"), &[]);
    assert_eq!(rc, Some(OK), "{err}");
    assert!(
        err.contains("TXID-BOUND"),
        "a hash-verified value must not render as claimed: {err}"
    );
    assert!(
        !err.contains("CLAIMED — no input value verified"),
        "the FEE was marked claimed although every input is txid-bound: {err}"
    );
}

/// **The middle column.** A PSBT carrying only `witness_utxo`, air-gapped: §6a
/// cannot compare it, §8.2d cannot bind it, and nothing else looks. It must not
/// render in the verified column — R6 adversarial I-5.
#[test]
fn a_witness_utxo_alone_is_reported_as_claimed() {
    let v = base();
    let mut psbt = bitcoin::Psbt::deserialize(&b64_decode(&s(&v, "finalized_psbt_b64"))).unwrap();
    for i in &mut psbt.inputs {
        i.non_witness_utxo = None;
    }
    let (_, err, rc) = encode(&b64_encode(&psbt.serialize()), &[]);
    assert_eq!(
        rc,
        Some(OK),
        "a witness_utxo-only PSBT must still encode: {err}"
    );
    assert!(
        err.contains("PSBT-CLAIMED — unverified"),
        "an unchecked value rendered as verified: {err}"
    );
    assert!(
        err.contains("CLAIMED — no input value verified"),
        "the FEE inherits the weakest provenance of any input: {err}"
    );
}

#[test]
fn mixed_input_provenance_keeps_the_fee_claimed() {
    let mut psbt =
        bitcoin::Psbt::deserialize(&b64_decode(&s(&base(), "finalized_psbt_b64"))).unwrap();
    psbt.inputs[1].non_witness_utxo = None;
    let (_, err, rc) = encode(&b64_encode(&psbt.serialize()), &[]);
    assert_eq!(rc, Some(OK), "{err}");
    assert!(err.contains("TXID-BOUND"), "{err}");
    assert!(err.contains("PSBT-CLAIMED — unverified"), "{err}");
    assert!(
        err.lines()
            .any(|l| l
                == "FEE       0.00100000 BTC   (565.0 sat/vB over 177 vB)   (CLAIMED — at least one input value unverified)"),
        "{err}"
    );
}

#[test]
fn a_witness_script_match_is_a_claim_and_a_full_parent_takes_precedence() {
    let mut psbt =
        bitcoin::Psbt::deserialize(&b64_decode(&s(&base(), "finalized_psbt_b64"))).unwrap();
    let script = psbt.unsigned_tx.output[0].script_pubkey.clone();
    let vout = psbt.unsigned_tx.input[0].previous_output.vout as usize;
    let input = &mut psbt.inputs[0];
    assert_ne!(
        input.non_witness_utxo.as_ref().unwrap().output[vout].script_pubkey,
        script
    );
    input.witness_utxo.as_mut().unwrap().script_pubkey = script;
    let (bound, err, rc) = encode(&b64_encode(&psbt.serialize()), &[]);
    assert_eq!(rc, Some(OK), "{err}");
    assert!(!err.contains("output 0 matches input 0"), "{err}");
    psbt.inputs[0].non_witness_utxo = None;
    // The claim is false, so the script fails here; a node says that all is well.
    let node = node_stub("", &[]);
    let (claimed, err, rc) = encode_with_node(&b64_encode(&psbt.serialize()), node.path(), &[]);
    assert_eq!(rc, Some(OK), "{err}");
    assert_eq!(
        claimed, bound,
        "changing metadata must not change the plate"
    );
    assert!(
        err.contains("WARNING: output 0 matches input 0's script as claimed by the PSBT."),
        "{err}"
    );
}

// ── §8.2e — nothing matched ─────────────────────────────────────────────────

#[test]
fn refuses_unrecognised_input_naming_what_was_seen() {
    let (out, err, rc) = encode("this is not a transaction at all", &[]);
    assert_refused(&out, &err, rc, INVALID, "§8.2e");
    // "naming what was seen (empty, text or binary data, and the detected length)".
    let says = "This input is text and none of these. mt does not show it, since it could be a \
                secret.";
    let all = err.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(all.contains(says), "{err}");
    assert!(err.contains("32 bytes"), "the length is not shown: {err}");
    for byte_of_it in ["74 68 69 73", "this is not"] {
        assert!(!err.contains(byte_of_it), "{byte_of_it}: {err}");
    }
}

// ── §8.2f — a bearer artifact on the command line ───────────────────────────

/// The narrowness is load-bearing in the other direction: an ordinary label must
/// not be mistaken for a transaction, or §8.2f refuses valid invocations.
#[test]
fn an_ordinary_label_is_not_mistaken_for_a_transaction() {
    let v = base();
    let (_, err, rc) = encode(
        &s(&v, "finalized_psbt_b64"),
        &["--to-label", "cold storage, safe deposit box 12"],
    );
    assert_eq!(rc, Some(OK), "a plain label tripped §8.2f: {err}");
}

// ── §6d: `--allow-argv-secret` is a CHANNEL, not a flag ─────────────────────
//
// The override's own parse runs on RAW argv, and so does the ROUTING of what it
// admits. Wiring it as an ordinary clap flag moves the decision after clap and
// reinstates the leak §8.2f exists to stop -- and on `mt` it is worse than on
// `me`, because NO mt verb takes material positionally: `me sysw pack` has a
// `records` positional to hand the admitted token to, and mt has nothing but a
// hidden `[-]` whose value_parser rejects everything else. So an override that
// leaves the token in argv converts a clean exit-1 refusal into clap's
// `error: invalid value '<the whole transaction>' for '[-]'` at exit 2.

fn corpus_vector() -> serde_json::Value {
    serde_json::from_str::<serde_json::Value>(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../mt-codec/src/test_vectors/mt1_v1.json"
        ))
        .unwrap(),
    )
    .unwrap()["vectors"][0]
        .clone()
}

/// **The admitted material takes the `--in` path, and the proof is byte
/// equality with `--in` itself.**
///
/// §6d: *"admitted material is passed to the tool through the same internal
/// path as `--in` content, and never re-presented to clap as a positional"*.
/// Byte equality on stdout is what makes "the same path" checkable — a success
/// check would pass for an override that admitted the material and then read an
/// empty stdin.
///
/// All four verbs, because `encode` and the reading verbs reach the bytes
/// through different functions: `encode`'s own `--in` arm, and `read_input`,
/// which `decode`, `verify` and `inspect` share.
#[test]
fn the_argv_override_routes_material_through_the_private_path() {
    let v = corpus_vector();
    let raw = v["raw_hex"].as_str().unwrap().to_string();
    let strings: Vec<String> = v["strings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect();

    // `encode` takes ONE token: a raw transaction.
    // The reading verbs take SIX: the strings of a set, as separate argv words.
    let cases: Vec<(&str, Vec<String>, String)> = vec![
        ("encode", vec![raw.clone()], raw.clone()),
        ("decode", strings.clone(), strings.join("\n")),
        ("verify", strings.clone(), strings.join("\n")),
        ("inspect", strings.clone(), strings.join("\n")),
    ];

    for (verb, tokens, file_body) in cases {
        let f = tmp(&file_body);
        let offline: &[&str] = if verb == "encode" {
            &["--offline"]
        } else {
            &[]
        };
        let via_in = mt()
            .env("PATH", "/nonexistent")
            .arg(verb)
            .args(offline)
            .arg("--in")
            .arg(f.path())
            .output()
            .unwrap();
        assert!(
            via_in.status.success(),
            "{verb}: the --in control must succeed, or the comparison is \
             between two failures\n{}",
            String::from_utf8_lossy(&via_in.stderr)
        );

        let via_argv = mt()
            .env("PATH", "/nonexistent")
            .args([verb, "--allow-argv-secret"])
            .args(&tokens)
            .args(offline)
            .output()
            .unwrap();

        assert_eq!(
            via_argv.status.code(),
            Some(0),
            "`mt {verb} --allow-argv-secret …` must PROCEED\n{}",
            String::from_utf8_lossy(&via_argv.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&via_argv.stdout),
            String::from_utf8_lossy(&via_in.stdout),
            "{verb}: the admitted material did not take the --in path"
        );
    }
}

/// **The material must be GONE from the argv clap sees, not merely permitted.**
///
/// The discriminating case, and the ORDER of the tokens is the whole test: the
/// unknown flag comes AFTER the material, so an implementation that leaves the
/// admitted token in argv makes clap reach the `[-]` positional FIRST and print
/// `error: invalid value '<the whole transaction>' for '[-]'`. Put the unknown
/// flag first and clap errors on it before it ever reaches the value, so the
/// naive implementation passes too — and a test that both worlds satisfy is not
/// a test.
#[test]
fn the_argv_override_strips_the_material_from_the_argv_clap_sees() {
    let raw = corpus_vector()["raw_hex"].as_str().unwrap().to_string();
    let out = mt()
        .env("PATH", "/nonexistent")
        .args(["encode", "--allow-argv-secret"])
        .arg(&raw)
        .arg("--nosuchflag")
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        !err.contains(&raw),
        "the admitted material was handed back to clap and echoed:\n{err}"
    );
    assert!(
        err.contains("--nosuchflag"),
        "clap must name the flag it could not parse:\n{err}"
    );
}

/// **The control: the override on its own changes nothing.**
///
/// `mt encode --allow-argv-secret` with no material must behave exactly as
/// `mt encode` — both streams, and the exit code. Without this, an
/// implementation that swallowed argv wholesale would still pass the two tests
/// above.
#[test]
fn the_argv_override_alone_is_the_bare_invocation() {
    let raw = corpus_vector()["raw_hex"].as_str().unwrap().to_string();
    let plain = mt()
        .env("PATH", "/nonexistent")
        .args(["encode"])
        .write_stdin(raw.clone())
        .output()
        .unwrap();
    let flagged = mt()
        .env("PATH", "/nonexistent")
        .args(["encode", "--allow-argv-secret"])
        .write_stdin(raw)
        .output()
        .unwrap();
    assert_eq!(flagged.status.code(), plain.status.code());
    assert_eq!(
        String::from_utf8_lossy(&flagged.stdout),
        String::from_utf8_lossy(&plain.stdout)
    );
    assert_eq!(
        String::from_utf8_lossy(&flagged.stderr),
        String::from_utf8_lossy(&plain.stderr)
    );
}

/// **Two sources for one channel on `encode` is the §10.10 two-inputs refusal**
/// (FIX_mt_argv_1130, ruling S3): `encode` reads exactly one transaction, and a
/// silent or warned pick could cut a plate of the wrong one. The reading verbs
/// join the two into one set instead (`argv_accept_warn.rs`, aw_17 and aw_25).
#[test]
fn material_on_argv_beside_an_in_file_is_the_two_inputs_refusal() {
    let v = corpus_vector();
    let raw = v["raw_hex"].as_str().unwrap().to_string();
    let other = v["raw_hex"].as_str().unwrap().to_string();
    let f = tmp(&other);

    let out = mt()
        .env("PATH", "/nonexistent")
        .args(["encode", "--allow-argv-secret"])
        .arg(&raw)
        .arg("--in")
        .arg(f.path())
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(out.status.code(), Some(USAGE), "{err}");
    assert!(out.stdout.is_empty());
    assert!(
        err.contains("mt encode: REFUSED — §10.10, --in and argument 3 name two different inputs"),
        "{err}"
    );
    assert!(
        !err.contains("--in was given too"),
        "the two-source warning is deleted:\n{err}"
    );
    assert!(
        !err.contains(&raw),
        "the refusal echoed the material:\n{err}"
    );
}

/// **It is documented on every verb**, because a flag an operator cannot find
/// is one they cannot decide about. §6d makes it greppable in a script so a
/// reviewer can find it; `--help` is where the operator finds it.
#[test]
fn the_argv_override_is_documented_on_every_verb() {
    for verb in ["encode", "decode", "verify", "inspect", "repair"] {
        let out = mt().args([verb, "--help"]).output().unwrap();
        let help = String::from_utf8_lossy(&out.stdout);
        assert!(
            help.contains("--allow-argv-secret"),
            "`mt {verb} --help` does not document the override:\n{help}"
        );
    }
}

// ── §8.3 — unsigned ─────────────────────────────────────────────────────────

#[test]
fn refuses_an_unsigned_raw_transaction() {
    let v = base();
    let (out, err, rc) = encode(&s(&v, "unsigned_raw_hex"), &[]);
    assert_refused(&out, &err, rc, INVALID, "§8.3");
    assert!(
        err.contains("empty scriptSig") && err.contains("empty witness"),
        "§8.3 must refuse in the RAW transaction's own vocabulary: {err}"
    );
}

// ── §8.5 / §6a — what a node says ───────────────────────────────────────────

fn encode_with_node(
    body: &str,
    node: &std::path::Path,
    extra: &[&str],
) -> (String, String, Option<i32>) {
    let f = tmp(body);
    let mut c = mt();
    c.args(["encode", "--bitcoin-cli"]).arg(node);
    c.args(extra);
    let out = c.arg("--in").arg(f.path()).output().unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code(),
    )
}

#[test]
fn refuses_a_spent_input_whose_parent_confirmed() {
    let v = base();
    // gettxout null AND the parent confirmed: the output was spent or never
    // existed. BOTH facts are required.
    // The THEFT case: the parents are confirmed, and THIS transaction is NOT
    // on chain -- so the outputs were taken by somebody else.
    let (own, parents) = fixture_txids(&v);
    let conf: Vec<(&str, u32)> = parents.iter().map(|p| (&p[..16], 6u32)).collect();
    assert!(
        !conf.iter().any(|(t, _)| own.starts_with(t)),
        "the fixture spends its own output; this stub could not model theft"
    );
    let stub = node_stub("", &conf);
    let (out, err, rc) = encode_with_node(&s(&v, "raw_hex"), stub.path(), &[]);
    assert_refused(&out, &err, rc, NO, "§8.5");
    assert!(
        err.contains("not in the UTXO set"),
        "§8.5 must say what it found: {err}"
    );
}

/// **The clause that separates a true refusal from a false one.** With the
/// parent unconfirmed, `null` is the EXPECTED answer — `include_mempool` is
/// false by ruling — so refusing would state something untrue inside a refusal.
#[test]
fn an_unconfirmed_parent_is_not_a_spent_input() {
    let v = base();
    let (_own, parents) = fixture_txids(&v);
    // found, 0 confirmations: the parent is in the mempool
    let conf: Vec<(&str, u32)> = parents.iter().map(|p| (&p[..16], 0u32)).collect();
    let stub = node_stub("", &conf);
    let (_, err, rc) = encode_with_node(&s(&v, "raw_hex"), stub.path(), &[]);
    assert_eq!(
        rc,
        Some(OK),
        "a mempool-only parent was refused; §8.5 requires the parent CONFIRMED:\n{err}"
    );
    assert!(!err.contains("REFUSED"), "{err}");
}

#[test]
fn refuses_a_value_that_disagrees_with_the_chain() {
    let v = base();
    // The chain says 3.0 BTC; the operator asserts 4.0. mt cannot tell which is
    // wrong, so it refuses -- naming BOTH numbers.
    let stub = node_stub(r#"{"value": 3.00000000, "scriptPubKey": {}}"#, &[]);
    let (out, err, rc) = encode_with_node(
        &s(&v, "raw_hex"),
        stub.path(),
        &["--input-value", "0:4.0", "--input-value", "1:4.0"],
    );
    assert_refused(&out, &err, rc, NO, "§6a");
    assert!(
        err.contains("4.00000000 BTC"),
        "the claim is missing: {err}"
    );
    assert!(
        err.contains("3.00000000 BTC"),
        "the chain's answer is missing: {err}"
    );
}

/// The same shape, agreeing. Without this the test above would pass against
/// code that refuses unconditionally.
#[test]
fn a_value_that_agrees_with_the_chain_is_accepted() {
    let v = base();
    let stub = node_stub(r#"{"value": 4.00000000, "scriptPubKey": {}}"#, &[]);
    let (_, err, rc) = encode_with_node(
        &s(&v, "raw_hex"),
        stub.path(),
        &["--input-value", "0:4.0", "--input-value", "1:4.0"],
    );
    assert_eq!(rc, Some(OK), "an agreeing value was refused: {err}");
}

// ── §8.6 — the satisfaction must bind the outputs ───────────────────────────

#[test]
fn refuses_a_signature_that_is_not_sighash_all() {
    let v = base();
    let (out, err, rc) = encode(&s(&v, "sighash_none_psbt_b64"), &[]);
    assert_refused(&out, &err, rc, INVALID, "§8.6");
    assert!(err.contains("0x02"), "the flag is not named: {err}");
    assert!(
        err.contains("SIGHASH_NONE"),
        "the flag is not spelled: {err}"
    );
    assert!(
        err.contains("UNBOUND"),
        "the consequence is not stated: {err}"
    );
}

#[test]
fn refuses_a_satisfaction_carrying_no_signature() {
    let v = base();
    let mut tx: bitcoin::Transaction = deserialize(&hex_to_bytes(&s(&v, "raw_hex"))).unwrap();
    // A keyless taproot leaf spent at depth 1: preimage, leaf script, control
    // block. NOTHING here commits to an output, so any holder can rewrite them
    // all and satisfy it again.
    tx.input[0].witness = bitcoin::Witness::from_slice(&[
        vec![0xab; 32],  // the preimage
        vec![0xcd; 143], // the leaf script
        control_block(1),
    ]);
    let (out, err, rc) = encode(&hex_of(&serialize(&tx)), &[]);
    assert_refused(&out, &err, rc, INVALID, "§8.6");
    assert!(
        err.contains("no signature"),
        "expected §8.6(b), got what looks like (a): {err}"
    );
}

/// **The recognizer is grindable, and this is the grind.** A BIP-341 control
/// block at depth 1 is `33 + 32` = **65 bytes**, and so is a Schnorr signature
/// carrying an explicit sighash byte — they are indistinguishable by length. A
/// length-based recognizer counts the control block as the signature it is
/// looking for, and §8.6(b) passes an input that commits to nothing.
#[test]
fn a_control_block_is_not_counted_as_a_signature() {
    assert_eq!(
        control_block(1).len(),
        65,
        "the collision this test is about"
    );
    let v = base();
    let mut tx: bitcoin::Transaction = deserialize(&hex_to_bytes(&s(&v, "raw_hex"))).unwrap();
    tx.input[0].witness =
        bitcoin::Witness::from_slice(&[vec![0xab; 32], vec![0xcd; 143], control_block(1)]);
    let (_, err, rc) = encode(&hex_of(&serialize(&tx)), &[]);
    assert_ne!(
        rc,
        Some(OK),
        "the 65-byte control block was counted as a signature:\n{err}"
    );
}

/// A BIP-341 control block: leaf version byte, 32-byte internal key, and `m`
/// 32-byte merkle branch entries.
fn control_block(m: usize) -> Vec<u8> {
    let mut v = vec![0xc0u8];
    v.extend(std::iter::repeat_n(0x11u8, 32 + 32 * m));
    v
}

// ── §8.7b — the chunk ceiling ───────────────────────────────────────────────

/// **SYNTHESISED AT TEST TIME, not committed.** Exceeding 32,768 chunks needs
/// more than 1,310,720 payload bytes, so the fixture is one signed input and
/// many outputs — built here rather than carried as a ~1.3 MB blob in git.
#[test]
fn refuses_over_the_chunk_ceiling() {
    let v = base();
    let mut tx: bitcoin::Transaction = deserialize(&hex_to_bytes(&s(&v, "raw_hex"))).unwrap();
    let out0 = tx.output[0].clone();
    tx.output = std::iter::repeat_n(out0, 45_000).collect();
    let bytes = serialize(&tx);
    assert!(
        bytes.len() > 32_768 * 40,
        "the synthesised fixture is too small to trip the ceiling: {} bytes",
        bytes.len()
    );

    let (out, err, rc) = encode(&hex_of(&bytes), &[]);
    assert_refused(&out, &err, rc, INVALID, "§8.7b");
    assert!(err.contains("32,768"), "the ceiling is not named: {err}");
    assert!(
        err.contains(&format!("{}", bytes.len().div_ceil(40)).replace_thousands()),
        "the chunk count is not named: {err}"
    );
}

/// Thousands separators, to match the refusal's own rendering.
trait Thousands {
    fn replace_thousands(&self) -> String;
}
impl Thousands for String {
    fn replace_thousands(&self) -> String {
        let mut out = String::new();
        for (i, c) in self.chars().enumerate() {
            if i > 0 && (self.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(c);
        }
        out
    }
}

// ── §8.9 — secrets ──────────────────────────────────────────────────────────

/// The `ms1` string here is a **valid-looking codex32 secret share**, because
/// the hazard is about what `mt` PRINTS, not about whether the string decodes.
const MS1: &str = "ms12wxvvw3vc7g9pm7f6h20pjm9pjm9pjm9pjm9pjm9pjm9p6hmun7";

#[test]
fn refuses_ms1_without_echoing_any_of_it() {
    for verb in ["encode", "decode", "verify", "inspect", "repair"] {
        let f = tmp(MS1);
        let out = mt().args([verb, "--in"]).arg(f.path()).output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(out.status.code(), Some(INVALID), "{verb} accepted ms1");
        assert!(
            err.contains("REFUSED — §8.9,"),
            "{verb}: expected §8.9, got:\n{err}"
        );
        // THE WHOLE POINT. §8.2e's step-4 refusal names the first eight bytes so
        // an operator can see what mt thought it received -- and for ms1 those
        // bytes are SECRET SEED ENTROPY. §8.9 must run FIRST, and its own
        // message must not echo either.
        assert!(
            !err.contains(&MS1[3..11]),
            "{verb}: the refusal echoed the secret's body:\n{err}"
        );
        assert!(
            !err.contains("6d 73 31"),
            "{verb}: §8.2e's byte-naming ran on a secret:\n{err}"
        );
        assert!(
            out.stdout.is_empty(),
            "{verb}: a secret refusal wrote to stdout"
        );
    }
}

/// The `even` corpus set (design/vectors/mt1_v1_vectors.md), a valid 6-string
/// mt1 set that `decode` and `verify` read clean.
const EVEN_MT1: &str = "\
mt1p64chqq9qqqqgqqqqqqqyqherdfykhhpey6z2cvafak8804qd7g0dl6v8ex9wr2cvky023sdu3a3jt9kk9kf
mt1p64chqq9qqphgdqqqqqqqq0mllllupyqj6vqqqqqqqqzcqpfsw7ph2rt5w54kt768636clsuspvzvuar3fcw
mt1p64chqq9qqzj8yqpnzw4vl2rwffqyqqqqqkqq282yyhc2vavd20hvk94pz39hts3u5s9a0qk4x2af8xrd8hm
mt1p64chqq9qqrqfrnq3qzyp77h37cnxzvwutegzmzy5zrrrfvrpykdfsckvk03dcq6rcjtvlsj20mpprffz3kd
mt1p64chqq9qqylgpzqmhcwhuupdvnrc82rncvzzdahpgjsdwgu52jd7vmxsve9x3w5ujeqyss872ftn0072q8k
mt1p64chqq9qq9qdcc7h75twfxyf340c4sgqzhfdq6xtgt7zhxngpwa049l0z59l6jqcqqqqqq0ynq8mcm0lj0x
";

/// Bug hunt 2026-11-25 T2: §8.9 looked only at the first 64 bytes, so an ms1
/// string after a valid mt1 set (or after a long comment line) was not refused:
/// `verify` printed `OK` and exited 0. Every verb must refuse it by §8.9,
/// wherever it sits, and echo none of it.
#[test]
fn bh1125_t2_ms1_anywhere_in_the_input_is_refused() {
    let after_set = format!("{EVEN_MT1}{MS1}\n");
    let after_comment =
        format!("# backup of my seed, written 2026-11-25, keep safe and never share!!\n{MS1}\n");
    let mid_line = format!("{EVEN_MT1}seed: {} plate 1\n", MS1.to_uppercase());
    for (label, body) in [
        ("spaced", &format!("{EVEN_MT1}ms1 {}", &MS1[3..])),
        (
            "nbsp-after-prefix",
            &format!("{EVEN_MT1}ms1\u{a0}{}", &MS1[3..]),
        ),
        ("json", &format!("{EVEN_MT1}{{\"seed\":\"{MS1}\"}}")),
        ("colon", &format!("{EVEN_MT1}seed:{MS1}")),
        ("bom", &format!("{EVEN_MT1}\u{feff}{MS1}")),
        ("nbsp", &format!("{EVEN_MT1}\u{a0}{MS1}")),
        ("group", &format!("{EVEN_MT1}{}-{}", &MS1[..6], &MS1[6..])),
        ("typo", &format!("{EVEN_MT1}ms1b{}", &MS1[4..])),
        ("after-set", &after_set),
        ("after-comment", &after_comment),
        ("mid-line", &mid_line),
    ] {
        for verb in ["encode", "decode", "verify", "inspect"] {
            let f = tmp(body);
            let out = mt().args([verb, "--in"]).arg(f.path()).output().unwrap();
            let err = String::from_utf8_lossy(&out.stderr).into_owned();
            assert_eq!(
                out.status.code(),
                Some(INVALID),
                "{label}/{verb} accepted ms1:\n{err}"
            );
            assert!(
                err.contains("REFUSED — §8.9,"),
                "{label}/{verb}: expected §8.9, got:\n{err}"
            );
            assert!(
                !err.to_ascii_lowercase().contains(&MS1[3..11]),
                "{label}/{verb}: echoed the secret:\n{err}"
            );
            assert!(out.stdout.is_empty(), "{label}/{verb} wrote to stdout");
        }
    }

    // Place a line that reads as an ms1 token inside a complete PSBT.
    let mut psbt =
        bitcoin::Psbt::deserialize(&b64_decode(&s(&base(), "finalized_psbt_b64"))).unwrap();
    let marker = "ms1qqqqq";
    let wrapped = (0..3)
        .find_map(|pad| {
            let mut value = vec![0; pad];
            value.extend(b64_decode(marker));
            psbt.unknown.insert(
                bitcoin::psbt::raw::Key {
                    type_value: 0xaa,
                    key: vec![1],
                },
                value,
            );
            let text = b64_encode(&psbt.serialize());
            text.contains(marker)
                .then(|| text.replace(marker, &format!("\n{marker}\n")))
        })
        .unwrap();
    let (_, err, rc) = encode(&wrapped, &[]);
    assert_eq!(rc, Some(OK), "{err}");
    let (_, err, _) = encode(&format!("{wrapped}!!!!"), &[]);
    assert!(err.contains("§8.9"));
    let (_, err, _) = encode(&format!("{}\n{}", "12".repeat(32), "34".repeat(32)), &[]);
    assert!(!err.contains("§8.9"));

    for note in [
        "# the ms1 card is in the safe",
        "# ms1 backup is elsewhere",
        "my ms1 share: see other plate",
        "# ms1",
    ] {
        let f = tmp(&format!("{note}\n{EVEN_MT1}"));
        mt().args(["verify", "--in"])
            .arg(f.path())
            .assert()
            .success();
    }

    // The control: the same set with no ms1 still verifies.
    let f = tmp(EVEN_MT1);
    mt().args(["verify", "--in"])
        .arg(f.path())
        .assert()
        .success();
}

/// Fold of the A1-mt-1 review: written forms of a share that a good set
/// could still carry past the §8.9 scan.
#[test]
fn a1mt1_ms1_written_forms_are_refused() {
    let body = &MS1[3..];
    let groups = |mark: &str, n: usize| {
        MS1.as_bytes()
            .chunks(n)
            .map(|c| std::str::from_utf8(c).unwrap())
            .collect::<Vec<_>>()
            .join(mark)
    };
    let two_typos = format!("ms1 {}b{}i{}", &body[..4], &body[5..11], &body[12..]);
    let mut forms = vec![
        ("two-typos", two_typos),
        ("slash", groups("/", 4)),
        ("dot", groups(".", 4)),
        ("comma", groups(",", 4)),
        ("underscore", groups("_", 4)),
        ("size-2", groups(" ", 2)),
        (
            "json-split",
            format!("{{\"hrp\":\"ms1\",\"data\":\"{body}\"}}"),
        ),
        ("json-escape", format!("{{\"note\":\"seed\\n{MS1}\"}}")),
        ("glued-label", format!("seed{MS1}")),
        ("labelled-fragment", format!("seed: {}", &MS1[..9])),
        ("long-fragment", "seed: ms1qpzryqpz".to_string()),
    ];
    forms.push((
        "prefix-marks",
        format!("m.s.1 {}", groups(" ", 4).split_off(4)),
    ));
    let mut passed = Vec::new();
    for (label, form) in forms {
        let f = tmp(&format!("{EVEN_MT1}{form}\n"));
        let out = mt()
            .args(["verify", "--in"])
            .arg(f.path())
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        if out.status.code() != Some(INVALID) || !err.contains("REFUSED — §8.9,") {
            passed.push(label);
        }
        assert!(!err.to_ascii_lowercase().contains(&body[..8]), "{label}");
    }
    assert!(passed.is_empty(), "not refused by §8.9: {passed:?}");
    // With no good set in the input, any attached fragment is refused.
    let f = tmp("seed: ms1qp\n");
    let out = mt()
        .args(["verify", "--in"])
        .arg(f.path())
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("§8.9"));
}

/// The first rule: a good set with a note that names ms1 is never refused.
#[test]
fn a1mt1_a_good_set_with_a_note_naming_ms1_is_accepted() {
    let lines: Vec<&str> = EVEN_MT1.lines().collect();
    // The same set as `--elide-prefix` writes it.
    let elided: Vec<&str> = std::iter::once(lines[0])
        .chain(lines[1..].iter().map(|l| &l[11..]))
        .collect();
    for note in [
        "# the ms1 card is in the safe",
        "# ms1 backup is elsewhere",
        "my ms1 share: see other plate",
        "# ms1 and mk1 stored apart",
        "# ms1-card: vault",
        "# see MS1 plates",
        "# ms1",
        "# ms1 is safe",
        "ms1 is kept in the other safe",
        "ms1s are stored apart from these plates",
        "# the MS1 cards are at a safe depth",
        "# ms1 plates stamped 2026-12-24, see page 2",
        "# keep ms1/md1/mk1 away from these plates",
        "# la copia ms1 está en la caja fuerte",
        "# las tarjetas ms1 se guardan aparte",
        "ms1 guardado en otra casa desde 2025",
        "# ms1: 2 de 3 partes, ver la nota",
        "# ver ms1 (sobre azul) antes de gastar",
        "ms1: 2 de 3 partes, copia 4 en casa de mi madre",
        "# 3 ms1 plates, 2 at home and 1 at the bank since 2025",
    ] {
        for (label, set) in [("full", &lines), ("elided", &elided)] {
            for at in [0, 1, set.len()] {
                let mut all = set.clone();
                all.insert(at, note);
                let f = tmp(&format!("{}\n", all.join("\n")));
                let out = mt()
                    .args(["verify", "--in"])
                    .arg(f.path())
                    .output()
                    .unwrap();
                assert!(
                    out.status.success(),
                    "{label}/{at}/{note}: {}",
                    String::from_utf8_lossy(&out.stderr)
                );
            }
        }
    }
}

/// A dense value typed as `--separator` still gets the purge recipe.
#[test]
fn a1mt1_new_separator_refusals_keep_the_purge_advice() {
    let dense = MS1.to_string();
    let cr = format!("{dense}\r");
    for args in [
        ["--group-size", "0", "--separator", dense.as_str()],
        ["--group-size", "4", "--separator", cr.as_str()],
    ] {
        let out = mt().arg("repair").args(args).output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(out.status.code(), Some(USAGE), "{err}");
        assert!(
            err.contains("YOUR SHELL MAY HAVE KEPT THIS COMMAND"),
            "{args:?}: {err}"
        );
        let folded = err.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            folded.contains("it may now be in your shell history: take it out as below"),
            "{args:?}: {err}"
        );
        assert!(!err.contains(&MS1[3..11]), "{err}");
    }
}

#[test]
fn a1mt1_separator_help_names_control_characters() {
    for verb in ["encode", "repair"] {
        let out = mt().args([verb, "--help"]).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            text.contains("no control character or line break"),
            "{verb}: {text}"
        );
    }
}

/// §8.9 covers the comparison channel too. Its format diagnostic must
/// never show even the first eight characters of the supplied share.
#[test]
fn verify_transaction_refuses_ms1_before_sniffing_it() {
    let cards = tmp(EVEN_MT1);
    let tx = tmp(MS1);
    for stdin in [false, true] {
        let mut cmd = mt();
        cmd.args(["verify", "--in"])
            .arg(cards.path())
            .arg("--transaction");
        if stdin {
            cmd.arg("-").write_stdin(MS1);
        } else {
            cmd.arg(tx.path());
        }
        let out = cmd.output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(INVALID));
        assert!(err.contains("mt verify: REFUSED — §8.9,"));
        assert!(!err.to_ascii_lowercase().contains(&MS1[..8]));
        assert!(out.stdout.is_empty());
    }
}

/// The T2 scan must not refuse a BINARY PSBT whose bytes happen to hold
/// `\nms1…`: binary is recognised before any whitespace handling (§8.2e), and
/// no "line" of it is text. Whatever `encode` says about these bytes, it is not
/// §8.9.
#[test]
fn bh1125_t2_a_binary_psbt_is_not_scanned_for_ms1() {
    let mut bytes = b"psbt\xff\x01\x00\x0a".to_vec();
    bytes.extend_from_slice(format!("\n{}\n", &MS1).as_bytes());
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(&bytes).unwrap();
    f.flush().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(f.path(), std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    let out = mt()
        .args(["encode", "--in"])
        .arg(f.path())
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(!err.to_ascii_lowercase().contains(&MS1[..8]));
    assert!(out.stdout.is_empty());
    assert!(
        !err.contains("§8.9"),
        "a binary PSBT was read as text:\n{err}"
    );
}

// ── shared ──────────────────────────────────────────────────────────────────

fn hex_to_bytes(s: &str) -> Vec<u8> {
    s.trim()
        .as_bytes()
        .chunks(2)
        .map(|p| u8::from_str_radix(core::str::from_utf8(p).unwrap(), 16).unwrap())
        .collect()
}

fn sats_to_btc(sats: u64) -> String {
    format!("{}.{:08}", sats / 100_000_000, sats % 100_000_000)
}

/// **The success case must not be reported as the theft case.**
///
/// Every input of a confirmed transaction is spent — *by itself* — and every
/// parent is confirmed, which is bit-for-bit §8.5's condition. Without asking
/// whether THIS transaction is on chain, `encode` refused a transaction that had
/// already paid, told the operator it *"can never be broadcast"*, and advised
/// them to *"build a new transaction"* — which is advice to pay twice.
///
/// Found by running against a real regtest node. No offline or stubbed test
/// could see it: all three §8.5 situations share `gettxout -> null` and differ
/// only in what `getrawtransaction` says about a txid the old stub was never
/// asked about.
#[test]
fn an_already_confirmed_transaction_is_not_reported_as_stolen() {
    let v = base();
    let (own, parents) = fixture_txids(&v);
    // The transaction itself IS on chain, and so are its parents — exactly what
    // a node reports the moment a payment confirms.
    let mut conf: Vec<(&str, u32)> = vec![(&own[..16], 3)];
    conf.extend(parents.iter().map(|p| (&p[..16], 9u32)));
    let stub = node_stub("", &conf);

    let (out, err, rc) = encode_with_node(&s(&v, "finalized_psbt_b64"), stub.path(), &[]);
    assert_eq!(
        rc,
        Some(OK),
        "a CONFIRMED transaction was refused as though someone had stolen its inputs:\n{err}"
    );
    assert!(
        !err.contains("can never be broadcast"),
        "mt said a transaction in a block can never be broadcast:\n{err}"
    );
    assert!(
        !err.contains("Build a new transaction"),
        "mt advised rebuilding a payment that already went through — pay twice:\n{err}"
    );
    assert!(
        err.contains("ALREADY CONFIRMED"),
        "the report must SAY the transaction confirmed, not stay silent:\n{err}"
    );
    assert!(!out.trim().is_empty(), "the strings were still produced");
}

/// **Reaching a node must never make the report WORSE.**
///
/// `include_mempool` is `false` by ruling, so `gettxout -> null` is the EXPECTED
/// answer for an unconfirmed parent — a lookup that did not find the outpoint,
/// not evidence that its value is unknown. Discarding the PSBT's txid-bound
/// record there meant the same file showed its fee offline and `UNKNOWN` with a
/// node, and §1.1's row table makes `FEE` present *"when a node is reachable
/// **or** the input was a PSBT carrying values"* — an OR the code had
/// implemented as an either/or.
#[test]
fn a_node_that_cannot_find_an_outpoint_does_not_discard_the_psbt_record() {
    let v = base();
    let (_own, parents) = fixture_txids(&v);
    // Parents in the mempool: gettxout returns null, and nothing is spent.
    let conf: Vec<(&str, u32)> = parents.iter().map(|p| (&p[..16], 0u32)).collect();
    let stub = node_stub("", &conf);

    let (_, with_node, rc) = encode_with_node(&s(&v, "finalized_psbt_b64"), stub.path(), &[]);
    assert_eq!(
        rc,
        Some(OK),
        "a mempool parent must not refuse: {with_node}"
    );
    let (_, offline, _) = encode(&s(&v, "finalized_psbt_b64"), &[]);

    for (label, err) in [("offline", &offline), ("with a node", &with_node)] {
        assert!(
            err.contains("FEE       0.00100000 BTC"),
            "{label}: the fee is missing, though the PSBT carries every input value:\n{err}"
        );
        assert!(
            err.contains("TXID-BOUND"),
            "{label}: a record §8.2d verified was thrown away:\n{err}"
        );
    }
    // ...and the row a node CAN improve is the one that improved.
    assert!(
        with_node.contains("STATUS    PENDING"),
        "the node's own contribution is missing:\n{with_node}"
    );
    assert!(offline.contains("STATUS    UNKNOWN"), "{offline}");
}

// ── §8.2c's amount parsing ──────────────────────────────────────────────────

/// **Typing what a person mistypes.** `--input-value 0:inf` PANICKED, and
/// `0:1e30` panicked with it — the amount went through `f64` and then a
/// saturating cast. `-5` and `NaN` did not panic, which was worse: they produced
/// a silent nonsense value that tripped §8.2b, so the operator got a refusal
/// about their OUTPUTS when the fault was in what they had just typed.
#[test]
fn a_hostile_input_value_is_refused_by_name_and_never_panics() {
    let v = base();
    for amount in [
        "inf",
        "-5",
        "NaN",
        "1e30",
        "1.234567891",
        "21000001",
        "",
        "0x5",
    ] {
        let (out, err, rc) = encode(
            &s(&v, "raw_hex"),
            &[
                "--input-value",
                &format!("0:{amount}"),
                "--input-value",
                "1:5.0",
            ],
        );
        assert_eq!(rc, Some(INVALID), "{amount:?} was accepted");
        assert!(
            !err.contains("panicked"),
            "{amount:?} PANICKED instead of refusing:\n{err}"
        );
        assert!(
            err.contains("REFUSED — §8.2c,"),
            "{amount:?} was refused by the wrong rule — the fault is the amount, \
             not the transaction:\n{err}"
        );
        assert!(out.trim().is_empty());
    }
}

/// The control: amounts a person actually types must pass the parser and reach
/// §8.2b's arithmetic. Without this, refusing everything would pass the test
/// above.
#[test]
fn ordinary_amounts_parse() {
    let v = base();
    for amount in ["5", "5.0", "0.05000000", "3.00000001", "21000000"] {
        let (_, err, _) = encode(
            &s(&v, "raw_hex"),
            &[
                "--input-value",
                &format!("0:{amount}"),
                "--input-value",
                "1:5.0",
            ],
        );
        assert!(
            !err.contains("REFUSED — §8.2c,"),
            "{amount:?} is a legitimate amount and was refused:\n{err}"
        );
    }
}

/// **§8.2d hashes the record; it did not check the record describes THIS
/// outpoint.** A `non_witness_utxo` whose hash matches but which has no output
/// at the input's `vout` does not describe the output being spent — the value
/// then comes from `witness_utxo`, which nothing has checked, while the row said
/// `TXID-BOUND`. An unverified number under a verified heading.
#[test]
fn a_record_with_no_output_at_the_inputs_vout_is_not_txid_bound() {
    let v = base();
    let mut psbt = bitcoin::Psbt::deserialize(&b64_decode(&s(&v, "finalized_psbt_b64"))).unwrap();
    // Point the input at a vout the previous transaction does not have, and
    // rebuild the record so its hash still matches the new outpoint.
    let prev = psbt.inputs[0].non_witness_utxo.clone().expect("no record");
    let high = prev.output.len() as u32 + 7;
    psbt.unsigned_tx.input[0].previous_output = bitcoin::OutPoint {
        txid: prev.compute_txid(),
        vout: high,
    };
    // Give it a witness_utxo so a value is still available at all.
    psbt.inputs[0].witness_utxo = Some(prev.output[0].clone());

    // bughunt-1119 FIX-E (T16): the record proves the outpoint does not exist,
    // so encode now refuses outright; no row is printed under any heading.
    let (out, err, rc) = encode(&b64_encode(&psbt.serialize()), &[]);
    assert_refused(&out, &err, rc, INVALID, "§8.2d");
    assert!(
        err.contains(&format!(
            "REFUSED — §8.2d, input 0 spends output {high} of {}, which has {} output(s)",
            prev.compute_txid(),
            prev.output.len()
        )),
        "got:\n{err}"
    );
    assert!(
        !err.contains("TXID-BOUND"),
        "a value read from witness_utxo was labelled TXID-BOUND:\n{err}"
    );
}

// ── the flags that quietly did nothing ──────────────────────────────────────

/// **`--separator -` produced steel `mt`'s own verbs refuse.** `read_strings`
/// strips whitespace and nothing else, so a hyphen lands on stdout — the stream
/// the operator engraves — and the codec then sees it as a data character
/// outside the bech32 alphabet. The sequence that makes it expensive: choose it,
/// cut nine plates over several hours, type them back, and discover `mt` cannot
/// read what `mt` produced.
#[test]
fn a_non_whitespace_separator_is_refused_before_anything_is_cut() {
    let v = base();
    for sep in ["-", ".", "|", "0"] {
        let (out, err, rc) = encode(
            &s(&v, "raw_hex"),
            &["--group-size", "5", "--separator", sep],
        );
        assert_refused(&out, &err, rc, USAGE, "§1.1e");
        assert!(err.contains("is not whitespace"), "got: {err}");
    }
}

/// The control: whitespace separators must still work, and must round-trip.
#[test]
fn whitespace_separators_round_trip() {
    let v = base();
    for sep in [" ", "\t", "  "] {
        let (out, err, rc) = encode(
            &s(&v, "raw_hex"),
            &["--group-size", "5", "--separator", sep],
        );
        assert_eq!(rc, Some(OK), "separator {sep:?} was refused: {err}");
        assert!(out.contains(sep), "the separator did not reach stdout");

        // ...and mt must be able to read back what mt just produced.
        let f = tmp(&out);
        let back = mt()
            .args(["verify", "--in"])
            .arg(f.path())
            .output()
            .unwrap();
        assert!(
            back.status.success(),
            "mt refused its own output with separator {sep:?}:\n{}",
            String::from_utf8_lossy(&back.stderr)
        );
    }
}

/// An index naming no input meant the input the operator MEANT to supply still
/// had no value — so §8.2b's arithmetic silently did not run, and `mt` printed
/// `FEE UNKNOWN` while they believed they had supplied it.
#[test]
fn an_input_value_index_that_names_no_input_is_refused() {
    let v = base();
    let (out, err, rc) = encode(&s(&v, "raw_hex"), &["--input-value", "9:1.0"]);
    assert_refused(&out, &err, rc, INVALID, "§8.2c");
    assert!(
        err.contains("this transaction has 2 input(s)"),
        "got: {err}"
    );
}

#[test]
fn a_repeated_input_value_index_is_refused() {
    let v = base();
    let (out, err, rc) = encode(
        &s(&v, "raw_hex"),
        &["--input-value", "0:1.0", "--input-value", "0:2.0"],
    );
    assert_refused(&out, &err, rc, INVALID, "§8.2c");
    assert!(err.contains("more than once"), "got: {err}");
}

/// A supplied value that contradicts the PSBT was discarded **without a word**.
/// The record winning is correct; the silence is not — the number the operator
/// typed is the one they will check the fee against.
#[test]
fn a_value_contradicting_the_psbt_is_reported_not_swallowed() {
    let v = base();
    let (_, err, rc) = encode(&s(&v, "finalized_psbt_b64"), &["--input-value", "0:9.5"]);
    assert_eq!(rc, Some(OK), "{err}");
    let flat = err.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains("disagrees with the PSBT, and mt used the PSBT"),
        "the contradiction was swallowed:\n{err}"
    );
    assert!(
        flat.contains("3.00000000 BTC"),
        "the value mt actually used must be named:\n{err}"
    );
    assert!(
        flat.contains("would only change what mt PRINTS"),
        "the operator must be told why raising the number does not help:\n{err}"
    );
}

/// §1.1 rules `--transaction <psbt|hex>`; the flag accepted the hex half and
/// refused the other. A PSBT is the form a wallet exports, and it is what an
/// operator checking steel against what they built actually has.
#[test]
fn verify_transaction_accepts_a_psbt() {
    let v = base();
    let strings = {
        let f = tmp(&s(&v, "finalized_psbt_b64"));
        let out = mt()
            .env("PATH", "/nonexistent")
            .args(["encode", "--offline", "--in"])
            .arg(f.path())
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    let sf = tmp(&strings);
    let pf = tmp(&s(&v, "finalized_psbt_b64"));
    let out = mt()
        .args(["verify", "--in"])
        .arg(sf.path())
        .arg("--transaction")
        .arg(pf.path())
        .output()
        .unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(out.status.success(), "a finalized PSBT was refused: {err}");
    assert!(
        err.contains("--transaction matches, on the full txid."),
        "{err}"
    );
}

/// An UNFINALIZED PSBT extracts to a transaction with the same txid and
/// different BYTES — one that cannot be broadcast. Matching against it would
/// vouch for steel that does not carry a spendable transaction.
#[test]
fn verify_transaction_refuses_an_unfinalized_psbt() {
    let v = base();
    let strings = {
        let f = tmp(&s(&v, "finalized_psbt_b64"));
        let out = mt()
            .env("PATH", "/nonexistent")
            .args(["encode", "--offline", "--in"])
            .arg(f.path())
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    let sf = tmp(&strings);
    let pf = tmp(&s(&v, "unfinalized_psbt_b64"));
    let out = mt()
        .args(["verify", "--in"])
        .arg(sf.path())
        .arg("--transaction")
        .arg(pf.path())
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(err.contains("not finalized"), "got: {err}");
}

/// **My own §8.2f fix blocked a legitimate recovery path.** Widening the
/// recogniser to catch `mt verify mt1…` — the siblings' spelling — I tested
/// prefix and length and no CHARSET. A sensible filename is then refused as a
/// bearer leak, with a verdict stating something false about what the operator
/// did, at the moment they are trying to recover money.
///
/// **An over-correction that blocks a valid input is worse than the silence it
/// replaced.**
#[test]
fn a_filename_beginning_mt1_is_not_mistaken_for_a_bearer_string() {
    let v = base();
    let strings = {
        let f = tmp(&s(&v, "raw_hex"));
        let out = mt()
            .env("PATH", "/nonexistent")
            .args(["encode", "--offline", "--in"])
            .arg(f.path())
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    let dir = tempfile::tempdir().unwrap();
    // 40 characters, beginning `mt1` — the boundary the reviewer pinned.
    let name = "mt1-2026-08-23-cold-storage-transfer.txt";
    assert_eq!(name.len(), 40);
    let path = dir.path().join(name);
    std::fs::write(&path, &strings).unwrap();

    let out = mt()
        .args(["verify", "--in"])
        .arg(&path)
        .current_dir(dir.path())
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !err.contains("§8.2f"),
        "a FILENAME was refused as a bearer transaction:\n{err}"
    );
    assert!(out.status.success(), "{err}");

    // ...and the same with the bare relative name, which is what an operator
    // actually types.
    let out = mt()
        .args(["verify", "--in", name])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(
        !String::from_utf8_lossy(&out.stderr).contains("§8.2f"),
        "the relative filename was refused"
    );
}

/// **The legend would have engraved an amount nobody is sent.** It printed the
/// sum of ALL outputs beside the named `TO` wallet, so a transaction with change
/// showed a figure that is neither output — suggested for permanent steel. `mt`
/// cannot identify change: that needs the sending wallet's descriptor, which §6
/// rules it never sees.
#[test]
fn the_legend_prints_no_amount_when_it_cannot_know_one() {
    let corpus: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../mt-codec/src/test_vectors/mt1_v1.json"
        ))
        .unwrap(),
    )
    .unwrap();
    // The `even` vector has TWO outputs: 0.05 and 49.94998590.
    let hex = corpus["vectors"][0]["raw_hex"].as_str().unwrap();
    let (_, err, rc) = encode(hex, &["--to", "alice-cold"]);
    assert_eq!(rc, Some(OK), "{err}");

    assert!(
        err.contains("    TO alice-cold\n"),
        "the TO line must carry the wallet and NO amount:\n{err}"
    );
    for wrong in ["49.99998590", "49.94998590 BTC\n", "0.05000000 BTC   <--"] {
        assert!(
            !err.contains(&format!("TO alice-cold  {wrong}")),
            "the legend put {wrong} beside the destination:\n{err}"
        );
    }
    assert!(
        err.contains("NO AMOUNT on the TO line"),
        "mt must say WHY there is no amount, or the operator writes one in:\n{err}"
    );
    assert!(err.contains("CHANGE"), "the reason is not named:\n{err}");
}

/// The control: with ONE output there is nothing to confuse, and withholding the
/// amount would make the legend worse.
#[test]
fn the_legend_prints_the_amount_when_there_is_only_one_output() {
    let v = base();
    let (_, err, rc) = encode(&s(&v, "raw_hex"), &["--to", "alice-cold"]);
    assert_eq!(rc, Some(OK), "{err}");
    assert!(
        err.contains("TO alice-cold  7.99900000 BTC"),
        "a single-output transaction must carry its amount:\n{err}"
    );
    assert!(!err.contains("NO AMOUNT on the TO line"), "{err}");
}

#[test]
fn legend_empty_names_and_explicit_label() {
    let raw = s(&base(), "raw_hex");
    let (_, err, rc) = encode(&raw, &["--from", "", "--to", ""]);
    assert_eq!(rc, Some(OK));
    assert!(err.contains("FROM WALLET and TO are NOT SUPPLIED"));
    let (_, err, rc) = encode(&raw, &["--to", "11223344", "--to-label", "alice"]);
    assert_eq!(rc, Some(OK));
    assert!(err.contains("TO 11223344") && err.contains("alice   <-- LABEL ONLY, unverified"));
}

/// **§8.2c's ACTUAL per-input requirement**, which has had no test since it was
/// written. A fold check found that a `refusals.toml` entry I added claiming to
/// cover it named `parse_input_values` — a **different guard with a confusingly
/// similar name** ("per input, never a total"). `require_psbt_input_values` is
/// live code, called on every PSBT, and sat outside both gates.
///
/// The rule: where a UTXO record is absent **from a PSBT**, `mt` requires the
/// operator to supply that input's value, because §8.2b cannot check the
/// balance or the fee without it.
#[test]
fn refuses_a_psbt_input_with_no_utxo_record_and_no_supplied_value() {
    let v = base();
    let mut psbt = bitcoin::Psbt::deserialize(&b64_decode(&s(&v, "finalized_psbt_b64"))).unwrap();
    // Strip BOTH records from input 0, leaving its value bound by nothing.
    psbt.inputs[0].non_witness_utxo = None;
    psbt.inputs[0].witness_utxo = None;

    let (out, err, rc) = encode(&b64_encode(&psbt.serialize()), &[]);
    assert_refused(&out, &err, rc, INVALID, "§8.2c");
    assert!(
        err.contains("carries no UTXO record and no supplied value"),
        "got: {err}"
    );
    assert!(
        err.contains("--input-value"),
        "the refusal must name the way out: {err}"
    );
}

/// The control: supplying the value makes the same PSBT encode. Without it, a
/// guard that refused unconditionally would pass the test above.
#[test]
fn supplying_the_missing_value_lets_that_psbt_encode() {
    let v = base();
    let mut psbt = bitcoin::Psbt::deserialize(&b64_decode(&s(&v, "finalized_psbt_b64"))).unwrap();
    psbt.inputs[0].non_witness_utxo = None;
    psbt.inputs[0].witness_utxo = None;

    let (out, err, rc) = encode(&b64_encode(&psbt.serialize()), &["--input-value", "0:3.0"]);
    assert_eq!(rc, Some(OK), "the supplied value was not accepted: {err}");
    assert!(
        out.lines().all(|l| l.starts_with("mt1")),
        "no strings produced"
    );
    // ...and it renders as the operator's word, not as anything verified.
    assert!(err.contains("OPERATOR-ASSERTED"), "{err}");
}

/// §10.10: a pasted **txid** is a thing an operator reaches for, because it is
/// what an explorer shows and what `mt`'s own `TX` row prints. It used to fall
/// through to "valid hex but does not parse as a transaction" — true, and it
/// sends them to look at the wrong thing.
#[test]
fn refuses_a_pasted_txid_by_name() {
    let v = base();
    let tx: bitcoin::Transaction = deserialize(&hex_to_bytes(&s(&v, "raw_hex"))).unwrap();
    let txid = tx.compute_txid().to_string();
    assert_eq!(txid.len(), 64);

    let (out, err, rc) = encode(&txid, &[]);
    assert_refused(&out, &err, rc, INVALID, "§10.10");
    assert!(err.contains("transaction ID"), "got: {err}");
    assert!(
        err.contains("getrawtransaction"),
        "the refusal must name how to get the actual transaction: {err}"
    );
}

/// **`--json` was wired into `inspect` only** — the precise defect
/// `render_json`'s own doc comment condemns, one commit after that comment was
/// written. A caller who asks for machine output and gets prose with exit 0 will
/// parse *something* out of the prose.
///
/// It works where there is a report to serialise, and REFUSES where there is
/// not. Doing nothing quietly is the defect; the absent feature is not.
#[test]
fn json_works_where_there_is_a_report_and_refuses_where_there_is_not() {
    let corpus: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../mt-codec/src/test_vectors/mt1_v1.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let strings: Vec<String> = corpus["vectors"][0]["strings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect();
    let f = tmp(&strings.join("\n"));

    // decode: a report exists, so --json must produce JSON on stderr.
    //
    // **PARSE THE WHOLE STREAM, NOT A SLICE OF IT.** The first version of this
    // test found the first `{` and the last `}` and parsed between them — which
    // is what an implementation does, not what a CALLER does. It therefore
    // passed while `decode --json` was writing the PROSE report and the JSON to
    // the same stream, in the tool's core offline scenario, so the thing a
    // caller actually receives did not parse at all. A test shaped to the
    // implementation instead of to the consumer.
    let out = mt()
        .env("PATH", "/nonexistent")
        .args(["decode", "--json", "--in"])
        .arg(f.path())
        .output()
        .unwrap();
    assert!(out.status.success());
    let err = String::from_utf8(out.stderr).unwrap();
    let v: serde_json::Value = serde_json::from_str(&err)
        .unwrap_or_else(|e| panic!("decode --json's stderr is not one JSON document: {e}\n{err}"));
    // ...and the prose that used to be interleaved is now DATA inside it.
    assert!(v["warnings"].is_array(), "warnings are not carried: {err}");
    assert!(
        v["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap_or("").contains("no bitcoind reachable")),
        "the offline warning was dropped rather than carried: {err}"
    );
    // stdout stays the artifact.
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.trim().chars().all(|c| c.is_ascii_hexdigit()));

    // verify and encode: no report, so the flag must REFUSE rather than sit inert.
    for verb in ["verify", "encode"] {
        let out = mt()
            .env("PATH", "/nonexistent")
            .args([verb, "--json", "--in"])
            .arg(f.path())
            .output()
            .unwrap();
        let err = String::from_utf8(out.stderr).unwrap();
        assert_eq!(
            out.status.code(),
            Some(USAGE),
            "{verb} accepted --json silently"
        );
        assert!(err.contains("--json has no meaning"), "{verb}: {err}");
    }
}

/// A pasted txid reaches the READING verbs as easily as `encode` — more easily,
/// since `inspect` is the verb a recoverer is pointed at and a txid is what an
/// explorer shows them.
#[test]
fn a_pasted_txid_is_named_on_every_verb() {
    let v = base();
    let tx: bitcoin::Transaction = deserialize(&hex_to_bytes(&s(&v, "raw_hex"))).unwrap();
    let txid = tx.compute_txid().to_string();
    for verb in ["decode", "verify", "inspect", "repair"] {
        let f = tmp(&txid);
        let out = mt()
            .env("PATH", "/nonexistent")
            .args([verb, "--in"])
            .arg(f.path())
            .output()
            .unwrap();
        let err = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(INVALID), "{verb} accepted a txid");
        assert!(
            err.contains("REFUSED — §10.10,") && err.contains("transaction ID"),
            "{verb}: {err}"
        );
    }
}

/// **`b` has TWO in-alphabet originals and mt does not choose between them.**
/// mt's own refusal remedy lists both `b/6` and `8/b`, so a `b` on the page is a
/// misread `6` OR a misread `8` — and `b` is not in the bech32 alphabet at all,
/// so leaving it alone is not an option either: the string would not convert to
/// symbols and BCH would never see it.
///
/// mt tries every candidate and keeps **the one that costs the checksum least**,
/// then says what it did — in a notice of its own, because this is not damage
/// and must not be charged to the 4-symbol budget.
#[test]
fn b_is_resolved_by_the_checksum_not_by_a_guess() {
    let corpus: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../mt-codec/src/test_vectors/mt1_v1.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let mut strings: Vec<String> = corpus["vectors"][0]["strings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect();

    // A REALISTIC misreading: replace genuine `6`s, which is what an operator
    // writing `b` for `6` produces. (Substituting over some other character is
    // damage, not a misreading, and mt reports it as such — the branch below.)
    let mut c: Vec<char> = strings[0].chars().collect();
    let mut n = 0;
    for ch in c.iter_mut().skip(3) {
        if n == 2 {
            break;
        }
        if *ch == '6' {
            *ch = 'b';
            n += 1;
        }
    }
    assert_eq!(n, 2, "the fixture contains no `6` to misread");
    strings[0] = c.into_iter().collect();

    let f = tmp(&strings.join("\n"));
    let out = mt()
        .args(["verify", "--in"])
        .arg(f.path())
        .output()
        .unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(
        out.status.success(),
        "two misread `6`s were not resolved:\n{err}"
    );

    assert!(
        err.contains("CHARACTERS mt READ DIFFERENTLY"),
        "the transliteration was not reported:\n{err}"
    );
    assert!(
        err.contains("you typed b, mt read it as 6"),
        "the notice must name what the OPERATOR typed, not only mt's reading:\n{err}"
    );
    // It cost nothing, and mt may say so only because the reading checksums.
    assert!(
        err.contains("This cost NONE of the 4-symbol repair budget"),
        "{err}"
    );
    assert!(
        !err.contains("CORRECTION APPLIED"),
        "a correct reading should need no BCH repair at all:\n{err}"
    );
}

/// The other branch, and the one the claim used to lie about: when the character
/// was DAMAGED rather than misread, neither candidate checksums on its own, BCH
/// repairs whichever mt chose, and **those repairs come out of the operator's
/// budget**. mt must not call that free.
#[test]
fn a_damaged_character_reported_as_b_is_not_called_free() {
    let corpus: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../mt-codec/src/test_vectors/mt1_v1.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let mut strings: Vec<String> = corpus["vectors"][0]["strings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect();
    // Overwrite characters that are NOT `6` or `8`, so neither reading is right.
    let mut c: Vec<char> = strings[0].chars().collect();
    let mut n = 0;
    for ch in c.iter_mut().skip(20) {
        if n == 2 {
            break;
        }
        if *ch != '6' && *ch != '8' && *ch != 'b' {
            *ch = 'b';
            n += 1;
        }
    }
    assert_eq!(n, 2);
    strings[0] = c.into_iter().collect();

    let f = tmp(&strings.join("\n"));
    let out = mt()
        .args(["verify", "--in"])
        .arg(f.path())
        .output()
        .unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(REPAIRED), "{err}");
    assert!(
        err.contains("NEITHER reading checksummed on its own"),
        "mt did not say the repair came from the budget:\n{err}"
    );
    assert!(
        !err.contains("This cost NONE"),
        "mt claimed a reading was free while BCH was repairing it:\n{err}"
    );
}

/// **F-237: a sibling's material is named, not described as bad bech32.** The
/// operator is holding the RIGHT material for the WRONG TOOL, and `mt` knows
/// which tool — keyed on the literal prefix, so nothing is imported from the
/// sibling and the fork-per-codec ruling stands.
#[test]
fn a_sibling_format_is_named_rather_than_called_malformed() {
    for (prefix, tool, what) in [
        ("md1", "md", "descriptor material"),
        ("mk1", "mk", "key material"),
    ] {
        let body = format!(
            "{prefix}qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq\n{prefix}qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq"
        );
        let f = tmp(&body);
        let out = mt()
            .env("PATH", "/nonexistent")
            .args(["decode", "--in"])
            .arg(f.path())
            .output()
            .unwrap();
        assert!(!out.status.success());
        let err = String::from_utf8(out.stderr).unwrap();
        let flat = err.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            flat.contains(&format!("begin `{prefix}`")) && flat.contains(what),
            "{prefix}: the sibling is not named:\n{err}"
        );
        assert!(
            flat.contains(&format!("`{tool}` reads")),
            "{prefix}: the right tool is not named:\n{err}"
        );
        // ...and mt must not echo the material back, sibling or not.
        assert!(
            !err.contains("qqqqqqqqqqqqqqqqq"),
            "{prefix}: mt echoed the input:\n{err}"
        );
    }
}

// ── §8.2h — stdout is a world-readable file ──────────────────────────────────
//
// §8.2g's other half, ruled 2026-08-24 from the Goal 1 journey walk (F-244).
// `mt` warned in detail that the INPUT file was readable by others and then
// wrote the strings -- the engraving itself -- to a file it never mentioned
// again. The old warning fired on ANY redirection and never read the mode.
//
// WARN ON INPUT, REFUSE ON OUTPUT: an input's exposure has already happened, so
// refusing prevents nothing; an output's has not, so declining to create it
// badly is the whole remedy.

/// Run `mt encode` with **stdout redirected to a file of the given mode**, which
/// the shared `encode()` helper cannot do -- it pipes, and a pipe is precisely
/// the case that must NOT be refused.
#[cfg(unix)]
fn encode_to_file(body: &str, extra: &[&str], mode: u32) -> (u64, String, Option<i32>) {
    use std::os::unix::fs::PermissionsExt;
    let f = tmp(body);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("strings.txt");
    let sink = std::fs::File::create(&dest).unwrap();
    std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(mode)).unwrap();

    let mut c = std::process::Command::new(assert_cmd::cargo::cargo_bin("mt"));
    c.env("PATH", "/nonexistent").args(["encode", "--offline"]);
    c.args(extra);
    let out = c
        .arg("--in")
        .arg(f.path())
        .stdout(std::process::Stdio::from(sink))
        .stderr(std::process::Stdio::piped())
        .output()
        .unwrap();
    (
        std::fs::metadata(&dest).unwrap().len(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code(),
    )
}

#[test]
#[cfg(unix)]
fn refuses_a_world_readable_stdout() {
    let v = base();
    let (written, err, rc) = encode_to_file(&s(&v, "finalized_psbt_b64"), &[], 0o644);
    assert_refused("", &err, rc, REFUSED, "§8.2h");
    assert_eq!(
        written, 0,
        "a refusal must produce NO artifact -- the strings are the engraving"
    );
    assert!(
        err.contains("--allow-world-readable"),
        "the refusal must name the override: {err}"
    );
}

/// The override, so the refusal is a guard and not a wall.
#[test]
#[cfg(unix)]
fn the_override_permits_a_world_readable_stdout() {
    let v = base();
    let (written, err, rc) = encode_to_file(
        &s(&v, "finalized_psbt_b64"),
        &["--allow-world-readable"],
        0o644,
    );
    assert_eq!(rc, Some(OK), "the override must permit the write: {err}");
    assert!(written > 0, "the strings must actually be written");
}

// ── The NEAR MISSES. Both MUST pass. ─────────────────────────────────────────
// Every guard added during the `mt` cycle broke on the input that merely
// RESEMBLES the one the finding named. A finding hands you a hostile X and never
// the legitimate near-X.

/// `mt encode … > private.txt` with a tight umask is already safe.
#[test]
#[cfg(unix)]
fn does_not_refuse_an_owner_only_stdout() {
    let v = base();
    let (written, err, rc) = encode_to_file(&s(&v, "finalized_psbt_b64"), &[], 0o600);
    assert_eq!(
        rc,
        Some(OK),
        "an owner-only file is exactly what we want: {err}"
    );
    assert!(written > 0, "the strings must actually be written");
}

/// `mt encode … | anything` has no file mode that matters -- `S_ISFIFO`, not
/// `S_ISREG`, and no name to open. Refusing here would break every pipeline `mt` exists to serve,
/// including the `stdout is the artifact` contract itself.
#[test]
fn does_not_refuse_a_pipe() {
    let v = base();
    let (out, err, rc) = encode(&s(&v, "finalized_psbt_b64"), &[]);
    assert_eq!(rc, Some(OK), "a pipe is not a world-readable file: {err}");
    assert!(
        out.contains("mt1"),
        "the strings must still reach the pipe: {out}"
    );
}

// ── R0 round 0, finding I3 ───────────────────────────────────────────────────
// The first §8.2h guard keyed on `is_file()`, and §8.2h's own text claimed a
// FIFO "is not a file whose mode means anything". MEASURED FALSE: a NAMED fifo
// carries a mode (0666 from mkfifo) and a third party reading it really does
// receive the bytes. The ANONYMOUS pipe behind `|` has no name: 0600 on Linux,
// 0660 with st_nlink 0 on macOS (exempt, see does_not_refuse_an_unnamed_fifo).

#[cfg(unix)]
fn encode_to_sink(body: &str, extra: &[&str], sink: std::fs::File) -> (String, Option<i32>) {
    let f = tmp(body);
    let mut c = std::process::Command::new(assert_cmd::cargo::cargo_bin("mt"));
    c.env("PATH", "/nonexistent").args(["encode", "--offline"]);
    c.args(extra);
    let out = c
        .arg("--in")
        .arg(f.path())
        .stdout(std::process::Stdio::from(sink))
        .stderr(std::process::Stdio::piped())
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code(),
    )
}

#[test]
#[cfg(unix)]
fn refuses_a_world_readable_named_fifo() {
    use std::os::unix::fs::PermissionsExt;
    let v = base();
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("leak");
    std::process::Command::new("mkfifo")
        .arg(&p)
        .status()
        .unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o666)).unwrap();
    // O_RDWR: opening a FIFO write-only blocks until a reader arrives.
    let sink = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&p)
        .unwrap();

    let (err, rc) = encode_to_sink(&s(&v, "finalized_psbt_b64"), &[], sink);
    assert_eq!(
        rc,
        Some(REFUSED),
        "a 0666 named FIFO is readable by others and really leaks: {err}"
    );
}

/// A FIFO with no name has no path a third party can open: every anonymous
/// pipe on macOS (st_nlink 0, mode 0660; the 2026-12-04 toolkit nightly) and a
/// named fifo unlinked after it was opened, which is how Linux makes one here.
#[test]
#[cfg(unix)]
fn does_not_refuse_an_unnamed_fifo() {
    use std::os::unix::fs::PermissionsExt;
    let v = base();
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("gone");
    std::process::Command::new("mkfifo")
        .arg(&p)
        .status()
        .unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o666)).unwrap();
    let sink = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&p)
        .unwrap();
    std::fs::remove_file(&p).unwrap();

    let (err, rc) = encode_to_sink(&s(&v, "finalized_psbt_b64"), &[], sink);
    assert_eq!(
        rc,
        Some(OK),
        "a fifo nobody can open by name cannot leak: {err}"
    );
}

/// NEAR MISS, and the sharpest of them: `/dev/null` is mode **0666**. A guard
/// reading only permission bits refuses `mt encode … > /dev/null`. Character
/// devices persist nothing, so they are exempt.
#[test]
#[cfg(unix)]
fn does_not_refuse_dev_null() {
    let v = base();
    let sink = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/null")
        .unwrap();
    let (err, rc) = encode_to_sink(&s(&v, "finalized_psbt_b64"), &[], sink);
    assert_eq!(
        rc,
        Some(OK),
        "/dev/null is 0666 but persists nothing: {err}"
    );
}

// ── P1 row 9 — the fd adoption ───────────────────────────────────────────────
//
// Both mode sites now ask `mnemonic_io_lib::fd` what was MEASURED, and keep the
// `0o077` mask at mt's own call sites -- exactly as `me` keeps its `0o044` at
// `crates/me-cli/src/main.rs:1093`. The crate publishes no disqualifying mask,
// because `me` rules `0o044` and `mt` rules `0o077` and a shared dependency does
// not get to settle which of them is right.
//
// The tests below are the two halves of that: what must NOT change, and the one
// thing that must.

/// **WHAT MUST NOT CHANGE, as a differential with a live control — and the 0620
/// row is the whole of it.**
///
/// `0o620 & 0o044 == 0`: a group-WRITABLE destination with no read bit outside
/// the owner is invisible to `me`'s mask and refused by `mt`'s, because someone
/// who can WRITE the file can alter the strings before they are cut into metal.
/// So this test goes RED the moment adoption quietly brings the weaker mask
/// across with the mechanism — which is the one way this row could do harm, on
/// the path where the artifact ends up in steel.
///
/// The 0600 row is the control, and it pins the BYTE COUNT rather than
/// `written > 0`: a run that exits 0 having written nothing would satisfy the
/// weaker assertion, and then the two refusing rows would be measuring an
/// encode that produces no artifact at all. **796 bytes, measured 2026-08-27**
/// against `fixtures/p5_base.json`'s `finalized_psbt_b64`. If the fixture or the
/// default rendering changes, RE-MEASURE and put the new number here; do not
/// relax it to a comparison.
#[test]
#[cfg(unix)]
fn refuses_a_group_writable_stdout_no_read_mask_can_see() {
    let v = base();
    let body = s(&v, "finalized_psbt_b64");

    let (written, err, rc) = encode_to_file(&body, &[], 0o600);
    assert_eq!(
        rc,
        Some(OK),
        "the CONTROL: an owner-only stdout is permitted: {err}"
    );
    assert_eq!(
        written, 796,
        "the control must produce the artifact, or the two rows below are \
         measuring an encode that writes nothing"
    );

    let (written, err, rc) = encode_to_file(&body, &[], 0o620);
    assert_eq!(
        rc,
        Some(REFUSED),
        "0620 is GROUP-WRITABLE. mt refuses it and me permits it, and `0o620 & \
         0o044 == 0` is why -- if this ever passes, mt has adopted me's mask \
         along with the crate's mechanism: {err}"
    );
    assert_eq!(written, 0, "a refusal must leave no artifact");
    assert!(
        err.contains("0620"),
        "the refusal must name the mode it measured: {err}"
    );

    let (written, err, rc) = encode_to_file(&body, &[], 0o644);
    assert_eq!(rc, Some(REFUSED), "0644 is readable by everyone: {err}");
    assert_eq!(written, 0, "a refusal must leave no artifact");
}

// ── §8.2g — the INPUT warning, and the case its keying exempted ──────────────

/// Run `mt encode --in <a named fifo>` and return `(stderr, success)`.
///
/// A fifo has no bytes until somebody writes them, and opening one for WRITING
/// blocks until a reader arrives — so the writer is spawned first and unblocks
/// when `mt` opens the fifo to read. `mt` reads the input to EOF long before it
/// looks at the mode, so there is no ordering hazard between the two.
#[cfg(unix)]
fn encode_from_fifo(body: &str, mode: u32) -> (String, Option<i32>) {
    use std::io::Write as _;
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("tx.fifo");
    let st = std::process::Command::new("mkfifo")
        .arg(&p)
        .status()
        .unwrap();
    assert!(
        st.success(),
        "mkfifo failed; nothing below can be concluded"
    );
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).unwrap();

    let writer_path = p.clone();
    let payload = body.to_string();
    let writer = std::thread::spawn(move || {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .open(&writer_path)
            .unwrap();
        f.write_all(payload.as_bytes()).unwrap();
    });

    let out = std::process::Command::new(assert_cmd::cargo::cargo_bin("mt"))
        .env("PATH", "/nonexistent")
        .args(["encode", "--offline"])
        .arg("--in")
        .arg(&p)
        .output()
        .unwrap();
    writer.join().unwrap();
    (
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code(),
    )
}

/// **THE ONE THING THAT CHANGES — and mt's own source already called the old
/// keying false.**
///
/// The §8.2g warning asked `is_file()`, and skipped anything that was not a
/// regular file on the stated grounds that "a FIFO or a TTY is not a file whose
/// mode means anything here". §8.2h's own comment, twelve lines further down in
/// the same file, records that as **measured false**: a NAMED fifo carries a
/// mode (`mkfifo` gives 0666) and a third party reading it really does receive
/// the bytes. The correction was applied to the refusal at R0 round 0 and never
/// to the warning that shares its mask.
///
/// `fd::mode_of` returns `None` for a character device and the raw mode for
/// everything else, so adopting it applies mt's own ruling to the site it was
/// never applied to.
///
/// **It stays a WARNING.** mt warns about damage already done and refuses damage
/// it is about to do, and an input file's exposure has already happened.
#[test]
#[cfg(unix)]
fn a_world_readable_named_fifo_as_input_warns_and_does_not_refuse() {
    let v = base();
    let (err, rc) = encode_from_fifo(&s(&v, "finalized_psbt_b64"), 0o666);
    assert_eq!(
        rc,
        Some(OK),
        "§8.2g WARNS about the input and never refuses it -- refusing an already \
         exposed file prevents nothing and blocks the operator's work: {err}"
    );
    assert!(
        !err.contains("REFUSED"),
        "warn on input, refuse on output. This must not have become a refusal: {err}"
    );
    assert!(
        err.contains("0666"),
        "the warning must name the mode it measured on the fifo: {err}"
    );
}

/// The CONTROL for the row above, and the reason it is not vacuous: a fifo at
/// **0600** must stay silent. A warning keyed on "is it a fifo" rather than on
/// the mode would fire here too, and would pass the test above while telling
/// every `mt encode < <(...)` operator their input was exposed.
#[test]
#[cfg(unix)]
fn an_owner_only_named_fifo_as_input_says_nothing() {
    let v = base();
    let (err, rc) = encode_from_fifo(&s(&v, "finalized_psbt_b64"), 0o600);
    assert_eq!(rc, Some(OK), "an owner-only fifo is not an exposure: {err}");
    assert!(
        !err.contains("0600"),
        "nothing about the input's mode should be said when no group or other \
         bit is set: {err}"
    );
}

/// The site's ORDINARY case, which had no test at all before this row: a plain
/// world-readable regular file as `--in`.
///
/// It passes both before and after the adoption, and that is the point — it is
/// the backstop that catches an adoption which fixed the fifo by breaking the
/// case the warning already handled.
#[test]
#[cfg(unix)]
fn a_world_readable_input_file_warns() {
    use std::os::unix::fs::PermissionsExt;
    let v = base();
    let f = tmp(&s(&v, "finalized_psbt_b64"));
    std::fs::set_permissions(f.path(), std::fs::Permissions::from_mode(0o644)).unwrap();

    let out = std::process::Command::new(assert_cmd::cargo::cargo_bin("mt"))
        .env("PATH", "/nonexistent")
        .args(["encode", "--offline"])
        .arg("--in")
        .arg(f.path())
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        out.status.success(),
        "§8.2g warns; it does not refuse: {err}"
    );
    assert!(
        err.contains("0644"),
        "the warning must name the mode it measured: {err}"
    );
}

// ── P1 row 11 — F-260: the wording is DERIVED FROM THE MODE ──────────────────
//
// Both messages were hard-coded to the RULE'S NAME rather than to what was
// measured, and mt's mask is `0o077` while the sentence describes `0o044`:
//
//   refusal, stdout 0620   "its permissions grant read to group or others"
//   warning, input  0620   "its permissions grant read to group and others"
//
// `0620 & 0o044 == 0`. No read bit is set outside the owner, and the second
// spelling is false twice over -- it names both classes for a mode that grants
// nothing to `other` at all. mt is right to refuse 0620, and its reason is a
// different one: someone who can WRITE the file can alter the strings before
// they are cut into metal, which is exactly why mt's mask is wider than me's.
//
// A message computed from the observation cannot make either mistake. The
// vocabulary for it is NOT in the shared crate -- `observation.rs` shipped
// F-259's half (a payload-kind type) and not F-260's -- so it is written here,
// and hoisting it is F-276.

/// **THE REFUSAL, at the mode no read mask can see.**
#[test]
#[cfg(unix)]
fn the_stdout_refusal_says_what_the_mode_grants_not_what_the_rule_is_called() {
    let v = base();
    let body = s(&v, "finalized_psbt_b64");

    let (_, err, rc) = encode_to_file(&body, &[], 0o620);
    assert_ne!(rc, Some(OK), "0620 is refused: {err}");
    assert!(err.contains("0620"), "the mode it measured is named: {err}");
    assert!(
        !err.contains("grant read"),
        "0620 grants NO read outside the owner -- `0620 & 0o044 == 0`. Saying it \
         does is a false statement of fact inside a refusal: {err}"
    );
    assert!(
        !err.contains("can read that file"),
        "and the hazard sentence must not claim it either -- at 0620 nobody \
         outside the owner can read the file, they can CHANGE it: {err}"
    );
    assert!(
        err.contains("write"),
        "it must say what IS granted, which is what makes mt's 0o077 wider than \
         me's 0o044: {err}"
    );

    // THE CONTROL, and it is the half that stops this becoming "never mention
    // reading": at 0644 the original sentence is TRUE and must survive.
    let (_, err, rc) = encode_to_file(&body, &[], 0o644);
    assert_ne!(rc, Some(OK), "0644 is refused: {err}");
    assert!(
        err.contains("read"),
        "0644 really does grant read to group and others: {err}"
    );
    assert!(
        err.contains("group and others"),
        "and to BOTH classes, which 0620 does not: {err}"
    );

    // ...and at 0600 there is no message at all, so a wording that always fires
    // cannot pass either half above.
    let (written, err, rc) = encode_to_file(&body, &[], 0o600);
    assert_eq!(rc, Some(OK), "0600 must not fire: {err}");
    assert!(written > 0);
    assert!(!err.contains("8.2h"), "{err}");
}

/// **THE WARNING, at the same mode — and F-260's entry does not name this site.**
///
/// It is worse here than in the refusal: the warning says *"grant read to group
/// **and** others"*, which at 0620 is false about the permission AND false about
/// which classes hold it.
#[test]
#[cfg(unix)]
fn the_input_warning_says_what_the_mode_grants_not_what_the_rule_is_called() {
    use std::os::unix::fs::PermissionsExt;
    let v = base();

    let warn_at = |mode: u32| -> (String, Option<i32>) {
        let f = tmp(&s(&v, "finalized_psbt_b64"));
        std::fs::set_permissions(f.path(), std::fs::Permissions::from_mode(mode)).unwrap();
        let out = std::process::Command::new(assert_cmd::cargo::cargo_bin("mt"))
            .env("PATH", "/nonexistent")
            .args(["encode", "--offline"])
            .arg("--in")
            .arg(f.path())
            .output()
            .unwrap();
        (
            String::from_utf8_lossy(&out.stderr).into_owned(),
            out.status.code(),
        )
    };

    let (err, rc) = warn_at(0o620);
    assert_eq!(rc, Some(OK), "§8.2g warns and never refuses: {err}");
    assert!(err.contains("0620"), "the mode it measured is named: {err}");
    assert!(
        !err.contains("grant read"),
        "0620 grants no read outside the owner: {err}"
    );
    assert!(
        !err.contains("can read this file"),
        "the body must not claim read access either: {err}"
    );
    assert!(
        !err.contains("group and others"),
        "0620 grants NOTHING to `other`, so naming both classes is false twice \
         over -- which is the shape F-260's entry does not mention at this \
         site: {err}"
    );
    assert!(
        err.contains("write"),
        "it must say what IS granted -- and for an INPUT file that is the \
         sharper hazard, because the transaction could have been changed before \
         mt read it: {err}"
    );

    // THE CONTROL: at 0644 the original sentence is true and must survive.
    let (err, rc) = warn_at(0o644);
    assert_eq!(rc, Some(OK), "{err}");
    assert!(err.contains("0644"), "{err}");
    assert!(err.contains("read"), "{err}");
    assert!(err.contains("group and others"), "{err}");

    // ...and 0600 is silent.
    let (err, rc) = warn_at(0o600);
    assert_eq!(rc, Some(OK), "{err}");
    assert!(
        !err.contains("0600"),
        "an owner-only input says nothing: {err}"
    );
}

// ── §8.2f, C2 (2026-11-28): GROUPED and ELIDED mt1 strings on argv ──────────
//
// The recogniser required `mt1` followed by 37+ bech32 symbols after ONE outer
// trim. `mt encode --group-size` prints strings with internal separators, and
// `--elide-prefix` prints strings 2..n with no `mt1` at all, so neither shape
// matched: each fell through to clap, whose "invalid value '<the whole string>'
// for '[-]'" echoed the bearer material at exit 64, and `--allow-argv-secret`
// could not admit it. Review: repair-move review-plan-r1-opus.md C2.

use common::argv_spellings::leaks;

/// `s` grouped every `n` characters with `sep`, as `encode --group-size` does.
fn grouped(s: &str, n: usize, sep: &str) -> String {
    s.chars()
        .collect::<Vec<_>>()
        .chunks(n)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(sep)
}

/// **`--allow-argv-secret` admits the grouped and elided spellings exactly as
/// it admits a plain mt1 string**: the same bytes `--in` would read, so stdout
/// equals the `--in` control's, byte for byte, and nothing is echoed.
///
/// The set as `mt encode --group-size 4 --elide-prefix` prints it: string 1
/// grouped, strings 2..n elided and grouped, one argv token per string.
#[test]
fn the_argv_override_admits_grouped_and_elided_strings() {
    let v = corpus_vector();
    let tokens: Vec<String> = v["strings_elided"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| grouped(s.as_str().unwrap(), 4, " "))
        .collect();
    for verb in ["decode", "verify", "inspect", "repair"] {
        let f = tmp(&tokens.join("\n"));
        let via_in = mt().args([verb, "--in"]).arg(f.path()).output().unwrap();
        assert!(
            via_in.status.success(),
            "{verb}: the --in control must succeed\n{}",
            String::from_utf8_lossy(&via_in.stderr)
        );
        let via_argv = mt()
            .args([verb, "--allow-argv-secret"])
            .args(&tokens)
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&via_argv.stderr).into_owned();
        assert_eq!(
            via_argv.status.code(),
            via_in.status.code(),
            "`mt {verb} --allow-argv-secret <grouped/elided>` must proceed\n{err}"
        );
        assert_eq!(
            String::from_utf8_lossy(&via_argv.stdout),
            String::from_utf8_lossy(&via_in.stdout),
            "{verb}: the admitted material did not take the --in path"
        );
        for t in &tokens {
            assert!(!leaks(t, &err), "{verb}: admitted material echoed\n{err}");
        }
    }
    // A clap error AFTER the material must not echo it either.
    let out = mt()
        .args(["decode", "--allow-argv-secret"])
        .args(&tokens)
        .arg("--nosuchflag")
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(err.contains("--nosuchflag"), "{err}");
    for t in &tokens {
        assert!(!leaks(t, &err), "clap echoed admitted material\n{err}");
    }
}

/// **The control for the elided arm: flag values that are not a chunk.**
///
/// The elided rule refuses a bare run of bech32 symbols, so it is checked
/// against the values mt's flags really take: a whitespace `--separator`, a
/// 64-hex txid with no `1` or `b` (all-hex, so §10.10's business and not
/// §8.2f's), a hyphenated filename, prose in `--to-label`, and a 36-symbol run
/// one short of the threshold. None may be called a bearer string.
#[test]
fn values_that_are_not_an_mt1_chunk_are_not_refused_as_one() {
    let txid = "ca5e".repeat(16);
    assert_eq!(txid.len(), 64);
    let short = "qpzry9x8gf2tvdw0s3jn54khce6mua7lqpzr";
    assert_eq!(short.len(), 36);
    let tx = corpus_vector()["raw_hex"].as_str().unwrap().to_string();
    // (args, a transaction on stdin, the exit, text stderr must show). Each
    // row fails or succeeds for its own reason (L1 review r3 m-1): a label is
    // printed in the legend as typed, a missing file is 32, a positional is
    // clap's 64.
    let label = |l: &'static str| {
        (
            vec!["encode", "--offline", "--to-label", l],
            true,
            OK,
            Some(l),
        )
    };
    let cases: Vec<(Vec<&str>, bool, i32, Option<&str>)> = vec![
        (
            vec![
                "encode",
                "--offline",
                "--group-size",
                "4",
                "--separator",
                "   ",
            ],
            true,
            OK,
            None,
        ),
        (
            vec!["inspect", &txid],
            false,
            USAGE,
            Some("argument 2 (64 characters)"),
        ),
        (
            vec![
                "verify",
                "--in",
                "plate-set-seventeen-copy-for-the-safe-deposit-box",
            ],
            false,
            IO,
            Some("cannot read the --in file"),
        ),
        label("the rest goes to the cold wallet at the bank"),
        // L1 review r1 I2: 44 letters with no `b`, `i`, `o` or `1`, which the
        // elided arm refused before it required a chunk's layout, and ragged
        // spellings of it.
        label("the rent and the tax payment due next week sent at dawn"),
        label("the-rent-and-the-tax-payment-due-next-week-sent-at-dawn"),
        (
            vec![
                "encode",
                "--offline",
                "--to-label=the rent and the tax payment due next week sent at dawn",
            ],
            true,
            OK,
            Some("the rent and the tax payment due next week sent at dawn"),
        ),
        (
            vec!["verify", short],
            false,
            USAGE,
            Some("argument 2 (36 characters)"),
        ),
        (
            vec!["verify", "--in", short],
            false,
            IO,
            Some("cannot read the --in file"),
        ),
        // L1 review r2 I-2: `mt1-`/`mtl-` names and labels, on `--in`,
        // `--out` and `--to-label`.
        (
            vec![
                "verify",
                "--in",
                "mt1-plates-scanned-twenty-third-august-at-the-bank",
            ],
            false,
            IO,
            Some("cannot read the --in file"),
        ),
        (
            vec![
                "encode",
                "--offline",
                "--out",
                "mtl-transfer-to-the-cold-wallet-at-the-safe-deposit",
            ],
            true,
            OK,
            Some("went into the --out value (argument 4, 51 characters)"),
        ),
        label("MTL quarterly payment and the rent due next week sent at dawn"),
        label("mt1 quarterly payment and the rent due next week sent at dawn"),
        label("m t 1 quarterly payment and the rent due next week sent at dawn"),
    ];
    for (args, with_tx, code, shows) in cases {
        let dir = tempfile::tempdir().unwrap();
        let stdin = if with_tx { tx.clone() } else { String::new() };
        let out = mt()
            .current_dir(dir.path())
            .args(&args)
            .write_stdin(stdin)
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !err.contains("§8.2f"),
            "{args:?} was refused as a bearer string:\n{err}"
        );
        assert_eq!(out.status.code(), Some(code), "{args:?}\n{err}");
        if let Some(t) = shows {
            assert!(err.contains(t), "{args:?}: stderr must show {t:?}\n{err}");
        }
    }
}

// ── §8.2f, the L1 review r1 C1 (2026-11-29): what the reader reads ─────────
//
// `read_strings` autocorrects `1`/`i` to `l`, `o` to `0` and `b` to `6`/`8`,
// and an operator pastes strings wrapped in quotes, with trailing punctuation,
// zero-width characters or typographic dashes. The C2 classifier took none of
// these, so each reached clap and was echoed whole at exit 64, and
// `--allow-argv-secret` could not admit them. Two grids, from one table
// (`common::argv_spellings`): what the classifier now names is WARNED about and
// used (the first grid moved to `argv_accept_warn.rs`, aw_22; FIX_mt_argv_1130);
// what it still does not reaches clap, whose error must not carry it.

use common::argv_spellings;

const VERBS: [&str; 5] = ["encode", "decode", "verify", "inspect", "repair"];

/// **What the classifier does not name reaches clap, and clap's error does
/// not carry it**: exit 64, the argument named by position and length, the
/// purge recipe, on every verb, with and without the override.
///
/// 7 spellings x 5 verbs x {plain, with the override}, less one: `five
/// confusables` is `mt1`-prefixed, so on decode, verify, inspect and repair it
/// is warned about and read (S4) and leaves this grid for those four verbs
/// (7x1 + 6x4 rows, each with and without the override).
#[test]
fn unclassified_bearer_spellings_reach_clap_and_are_never_echoed() {
    let mut rows = 0;
    for sp in argv_spellings::bearer()
        .into_iter()
        .filter(|s| !s.classified)
    {
        for verb in VERBS {
            if sp.name == "five confusables" && verb != "encode" {
                continue;
            }
            for allow in [false, true] {
                rows += 1;
                let mut c = mt();
                c.arg(verb);
                if allow {
                    c.arg("--allow-argv-secret");
                }
                let out = c.arg(&sp.token).output().unwrap();
                let err = String::from_utf8_lossy(&out.stderr).into_owned();
                let where_ = format!("{verb} / {} / override {allow}", sp.name);
                assert!(
                    !leaks(&sp.token, &err),
                    "{where_}: the bearer material reached stderr\n{err}"
                );
                assert_eq!(out.status.code(), Some(USAGE), "{where_}\n{err}");
                assert!(
                    !err.contains("§8.2f"),
                    "{where_}: not a carrier the classifier names\n{err}"
                );
                let n = if allow { 3 } else { 2 };
                let len = sp.token.chars().count();
                assert!(
                    err.starts_with("error: ")
                        && err.contains(&format!("argument {n} ({len} characters)")),
                    "{where_}: the argument is named by position and length\n{err}"
                );
                assert!(
                    err.contains("YOUR SHELL MAY HAVE KEPT THIS COMMAND"),
                    "{where_}: a long argument carries the history steps\n{err}"
                );
                assert!(out.stdout.is_empty(), "{where_}: printed on stdout");
            }
        }
    }
    assert_eq!(rows, (7 + 6 * 4) * 2, "the grid is 7x1 + 6x4, each x 2");
}

/// **clap's errors carry no argument value, and keep their meaning.** A flag
/// value, a second positional and a subcommand are each named by position
/// and length; a mistyped option is still named, since it is not material;
/// `--help` and `--version` are clap's own.
#[test]
fn clap_never_prints_an_argv_value() {
    let run = |args: &[&str]| {
        let o = mt().args(args).output().unwrap();
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).into_owned(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    };
    // A flag's value: position, length and the flag; never the value.
    let (code, _, err) = run(&["encode", "--group-size", "zzzzzz"]);
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(
        err.starts_with(
            "error: argument 3 (6 characters) is not a value mt accepts for '--group-size"
        ) && !err.contains("zzzzzz"),
        "{err}"
    );
    assert!(
        !err.contains("YOUR SHELL MAY HAVE KEPT"),
        "a short value carries no recipe: {err}"
    );
    let (code, _, err) = run(&["encode", "--group-size=zzzzzz"]);
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(
        err.contains("argument 2 (") && !err.contains("zzzzzz"),
        "{err}"
    );
    // A second positional, long: named by position and length, with the recipe.
    let long = "xyzzo".repeat(8);
    let (code, _, err) = run(&["verify", "-", &long]);
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(
        err.starts_with("error: argument 3 (40 characters) is not a value mt accepts for '[-]...'")
            && !err.contains("xyzzo")
            && err.contains("YOUR SHELL MAY HAVE KEPT THIS COMMAND")
            && err.contains("mt verify"),
        "{err}"
    );
    // The lines that lead to the history steps, in full.
    assert!(
        err.contains(
            "\n  mt does not print the argument back. If it held a transaction or an\n  \
             mt1 string, it may now be in your shell history: take it out as below,\n  \
             and re-run with the material in a file or on stdin.\n\n"
        ),
        "{err}"
    );
    // A subcommand that is not one: by position, unless it is a short word.
    let (code, _, err) = run(&[&long]);
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(
        err.starts_with("error: unrecognized subcommand: argument 1 (40 characters)")
            && !err.contains("xyzzo"),
        "{err}"
    );
    let (code, _, err) = run(&["verfy"]);
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(err.contains("unrecognized subcommand 'verfy'"), "{err}");
    // A mistyped option is named, as clap names it.
    let (code, _, err) = run(&["decode", "--nosuchflag"]);
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(
        err.contains("unexpected argument '--nosuchflag' found"),
        "{err}"
    );
    // An option-shaped token that is not a word is not.
    let (code, _, err) = run(&["decode", "--mt1p64chqq9qqqqgqqqqqqqy"]);
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(!err.contains("qqqqgqqq"), "{err}");
    // Every message ends on clap's pointer to help.
    assert!(
        err.trim_end()
            .ends_with("For more information, try '--help'."),
        "{err}"
    );
    // --help and --version are untouched.
    let (code, out, _) = run(&["--help"]);
    assert_eq!(code, Some(OK));
    assert!(out.contains("Usage:"), "{out}");
    let (code, out, _) = run(&["--version"]);
    assert_eq!(code, Some(OK));
    assert!(out.starts_with("mt "), "{out}");
}

/// **mt's own messages never print an unclassified bearer value** (L1 review
/// r2 I-1). The C1 spellings the classifier does not name, as the value of
/// `--in`, `--in=`, `--separator`, `--out`, `--transaction` and
/// `--bitcoin-cli`: `cannot read`, the separator refusal, the `--out` write
/// failure or its bearer warning, and the helper line each showed the value
/// whole. Run in an empty directory, so an `--out` that succeeds writes there.
#[test]
fn unclassified_bearer_flag_values_are_never_echoed() {
    use argv_spellings::Stdin;
    let v = corpus_vector();
    let mut set = String::new();
    for s in v["strings"].as_array().unwrap() {
        set.push_str(s.as_str().unwrap());
        set.push('\n');
    }
    let tx = v["raw_hex"].as_str().unwrap().to_string();
    let set_file = tmp(&set);
    let mut rows = 0;
    for sp in argv_spellings::bearer()
        .into_iter()
        .filter(|s| !s.classified)
    {
        for pl in argv_spellings::flag_placements() {
            rows += 1;
            let value = format!("{}{}", pl.prefix, sp.token);
            let dir = tempfile::tempdir().unwrap();
            let mut c = mt();
            c.current_dir(dir.path()).arg(pl.verb).args(pl.before);
            if pl.joined {
                c.arg(format!("{}={value}", pl.flag));
            } else {
                c.args([pl.flag, &value]);
            }
            if pl.with_in {
                c.arg("--in").arg(set_file.path());
            }
            let stdin = match pl.stdin {
                Stdin::Set => set.clone(),
                Stdin::Tx => tx.clone(),
            };
            if pl.verb == "encode" && pl.flag != "--bitcoin-cli" {
                c.arg("--offline");
            }
            let out = c.write_stdin(stdin).output().unwrap();
            let err = String::from_utf8_lossy(&out.stderr).into_owned();
            let where_ = format!(
                "{} {} / {} / joined {}",
                pl.verb, pl.flag, sp.name, pl.joined
            );
            assert!(
                !leaks(&sp.token, &err),
                "{where_}: the bearer value reached stderr\n{err}"
            );
            assert!(
                !err.contains("§8.2f"),
                "{where_}: not a carrier the classifier names\n{err}"
            );
            // L1 review r3 m-1: each row ends for its own reason, and names
            // the value by its position and length.
            let want = match pl.flag {
                "--in" | "--transaction" | "--bitcoin-cli" => IO,
                "--separator" => USAGE,
                "--out" if sp.token.contains('/') => IO,
                "--input-value" => INVALID,
                _ => OK,
            };
            assert_eq!(out.status.code(), Some(want), "{where_}\n{err}");
            let n = 2 + pl.before.len() + usize::from(!pl.joined);
            // FIX_stdio_contract D16 (§6j J9): an unreadable `--in` or
            // `--transaction` file is named by its flag, never by position or
            // path; the purge block above still says mt did not print it. The
            // `--out` write failure names it by its flag too.
            let phrase = match pl.flag {
                "--in" | "--transaction" => format!("cannot read the {} file", pl.flag),
                "--out" if want == IO => "cannot write the output: the --out file".to_string(),
                _ => format!(
                    "the {} value (argument {n}, {} characters)",
                    pl.flag,
                    value.chars().count()
                ),
            };
            assert!(err.contains(&phrase), "{where_}: wants {phrase:?}\n{err}");
        }
    }
    assert_eq!(rows, 7 * 16, "the cross-product is 7 x 16");
}

/// L1 review r2 m1-m3, m5: what clap's replaced text keeps and names.
#[test]
fn clap_text_keeps_what_mt_defines_and_names_nothing_typed() {
    let run = |args: &[&str]| {
        let o = mt().args(args).output().unwrap();
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    };
    // m1: a missing value is missing, not a 0-character value.
    let (code, err) = run(&["encode", "--in"]);
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(
        err.starts_with("error: a value is required for '--in <PATH>' but none was supplied"),
        "{err}"
    );
    // m2: clap's reason for a short value, `1 character`, the possible
    // values and a suggested option are mt's own words, so they stay.
    let (code, err) = run(&["encode", "--group-size", "z"]);
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(
        err.contains("(1 character)") && !err.contains("1 characters"),
        "{err}"
    );
    assert!(err.contains("invalid digit found in string"), "{err}");
    let (code, err) = run(&["verify", "zzzz"]);
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(
        err.contains("[possible values: -]") && !err.contains("'zzzz'"),
        "{err}"
    );
    let (code, err) = run(&["encode", "--group-sise", "4"]);
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(
        err.contains("unexpected argument '--group-sise' found")
            && err.contains("a similar argument exists: '--group-size'"),
        "{err}"
    );
    // m3: a bech32 fragment shaped like an option or a word is not echoed.
    let (code, err) = run(&["verify", "-", "hcnewzkd"]);
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(
        !err.contains("hcnewzkd") && err.contains("argument 3 (8 characters)"),
        "{err}"
    );
    let (code, err) = run(&["decode", "--qqpzrygfvdwsjnkhcemualqqpzryg"]);
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(!err.contains("qqpzrygfvdw"), "{err}");
    let (code, err) = run(&["decode", "--nosuchflag"]);
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(
        err.contains("unexpected argument '--nosuchflag' found"),
        "{err}"
    );
    let (code, err) = run(&["repair", "--out"]);
    assert_eq!(code, Some(USAGE));
    assert!(!err.contains("[possible values: ]"));
    let (code, err) = run(&["verfy"]);
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(err.contains("unrecognized subcommand 'verfy'"), "{err}");
    // m5: the position is the flag's value, not an earlier equal argument.
    let (code, err) = run(&["encode", "--to-label", "zzzzzz", "--group-size", "zzzzzz"]);
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(err.starts_with("error: argument 5 (6 characters)"), "{err}");
}

/// MT-12 (plants mt12-outputzero, mt12-claimedoverrides): the warning names the
/// OUTPUT that matches and the input with the BOUND record, even when a later
/// input claims the same script.
#[test]
fn a_source_script_match_names_the_matching_output_and_prefers_the_bound_input() {
    let mut psbt =
        bitcoin::Psbt::deserialize(&b64_decode(&s(&base(), "finalized_psbt_b64"))).unwrap();
    let vout = psbt.unsigned_tx.input[0].previous_output.vout as usize;
    let script = psbt.inputs[0].non_witness_utxo.as_ref().unwrap().output[vout]
        .script_pubkey
        .clone();
    // Input 1 only claims the same script.
    psbt.inputs[1].non_witness_utxo = None;
    psbt.inputs[1].witness_utxo.as_mut().unwrap().script_pubkey = script.clone();
    // The SECOND output pays that script; output 0 keeps its own.
    // Move 5,000 sat from output 0 to the new output so the totals still balance.
    let mut second = psbt.unsigned_tx.output[0].clone();
    psbt.unsigned_tx.output[0].value -= bitcoin::Amount::from_sat(5_000);
    second.script_pubkey = script;
    second.value = bitcoin::Amount::from_sat(5_000);
    psbt.unsigned_tx.output.push(second);
    psbt.outputs.push(Default::default());
    // Its script fails there, so a node says that all is well.
    let node = node_stub("", &[]);
    let (_, err, rc) = encode_with_node(&b64_encode(&psbt.serialize()), node.path(), &[]);
    assert_eq!(rc, Some(OK), "{err}");
    assert!(
        err.contains("WARNING: output 1 matches input 0's script in its previous transaction."),
        "{err}"
    );
    assert!(!err.contains("output 0 matches"), "{err}");
}

/// N13-lowfee (plants n13-low-gt, n13-low-swapfeevb, n13-low-rate0): the fee and
/// the size are different numbers, the rate prints one decimal, and exactly
/// 10 sat/vB is not low.
#[test]
fn the_low_fee_warning_prints_fee_then_size_and_stops_at_ten() {
    let v = base();
    let tx: bitcoin::Transaction = deserialize(&hex_to_bytes(&s(&v, "raw_hex"))).unwrap();
    let out_total: u64 = tx.output.iter().map(|o| o.value.to_sat()).sum();
    let vb = tx.weight().to_vbytes_ceil();
    for (fee, want) in [
        (
            5 * vb,
            Some(format!(
                "WARNING: fee rate is 5.0 sat/vB ({} sat over {vb} vB).",
                5 * vb
            )),
        ),
        (
            10 * vb - 1,
            Some(format!("({} sat over {vb} vB).", 10 * vb - 1)),
        ),
        (10 * vb, None),
    ] {
        let claimed = out_total + fee;
        let (_, err, rc) = encode(
            &s(&v, "raw_hex"),
            &[
                "--input-value",
                &format!("0:{}", sats_to_btc(claimed / 2)),
                "--input-value",
                &format!("1:{}", sats_to_btc(claimed - claimed / 2)),
            ],
        );
        assert_eq!(rc, Some(OK), "{err}");
        match want {
            Some(w) => assert!(err.contains(&w), "fee {fee}: {err}"),
            None => assert!(!err.contains("WARNING: fee rate is"), "fee {fee}: {err}"),
        }
    }
}

#[test]
fn sighash_explanation_distinguishes_input_and_output_scope() {
    for (flag, phrase) in [
        (0x81, "all outputs"),
        (0x03, "corresponding output"),
        (0x42, "This sighash flag is unsupported"),
    ] {
        let mut tx: bitcoin::Transaction =
            deserialize(&hex_to_bytes(&s(&base(), "raw_hex"))).unwrap();
        let mut sig = vec![1; 64];
        sig.push(flag);
        tx.input[0].witness = bitcoin::Witness::from_slice(&[sig]);
        let (out, err, rc) = encode(&hex_of(&serialize(&tx)), &[]);
        assert_refused(&out, &err, rc, INVALID, "§8.6");
        assert!(err.contains(phrase) && !err.contains("UNBOUND"), "{err}");
    }
}

/// mt-half-signed-multisig-accepted: a multisig with fewer signatures than its
/// exact CHECKMULTISIG template needs is refused, in P2WSH and in P2SH, from a
/// PSBT and from raw hex.
#[test]
fn mt_half_signed_multisig_accepted() {
    let der = {
        let mut s = vec![0x30, 68, 2, 32];
        s.extend([0x11u8; 32]);
        s.extend([2, 32]);
        s.extend([0x22u8; 32]);
        s.push(1);
        s
    };
    let mut script = vec![0x52u8];
    for i in 1..=3u8 {
        script.extend([33, 2]);
        script.extend([i; 32]);
    }
    script.extend([0x53, 0xae]);
    let script_sig = |items: &[&[u8]]| {
        let mut b = bitcoin::script::Builder::new();
        for i in items {
            b = b.push_slice(<&bitcoin::script::PushBytes>::try_from(*i).unwrap());
        }
        b.into_script()
    };
    let spend = |witness: bitcoin::Witness, script_sig: bitcoin::ScriptBuf| {
        bitcoin::consensus::encode::serialize_hex(&bitcoin::Transaction {
            version: bitcoin::transaction::Version::TWO,
            lock_time: bitcoin::absolute::LockTime::ZERO,
            input: vec![bitcoin::TxIn {
                previous_output: bitcoin::OutPoint {
                    txid: "11".repeat(32).parse().unwrap(),
                    vout: 0,
                },
                script_sig,
                sequence: bitcoin::Sequence(0xFFFF_FFFD),
                witness,
            }],
            output: vec![bitcoin::TxOut {
                value: bitcoin::Amount::from_sat(999_000),
                script_pubkey: bitcoin::ScriptBuf::from(vec![0x6a]),
            }],
        })
    };
    for raw in [
        spend(
            bitcoin::Witness::from_slice(&[vec![], der.clone(), vec![], script.clone()]),
            bitcoin::ScriptBuf::new(),
        ),
        spend(
            bitcoin::Witness::new(),
            script_sig(&[&[], &der, &[], &script]),
        ),
    ] {
        let (out, err, rc) = encode(&raw, &[]);
        assert_refused(&out, &err, rc, INVALID, "§8.1");
        assert!(
            err.contains(
                "REFUSED — §8.1, input 0 is half-signed: 1 of 2 required signatures present"
            ),
            "{err}"
        );
        let flat = err.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            flat.contains(
                "Its multisig script needs every one of them, so no node will accept this \
                 transaction. Finish signing in the wallet, then encode the finalized PSBT."
            ),
            "{err}"
        );
    }
}

/// mt-half-signed-multisig-accepted, review-astra-a1-mt-5 M2: the
/// byte-identical fast path of `verify` does not say OK to a half-signed
/// multisig.
#[test]
fn mt_half_signed_multisig_verify_fast_path() {
    let der = {
        let mut s = vec![0x30, 68, 2, 32];
        s.extend([0x11u8; 32]);
        s.extend([2, 32]);
        s.extend([0x22u8; 32]);
        s.push(1);
        s
    };
    let mut script = vec![0x52u8];
    for i in 1..=3u8 {
        script.extend([33, 2]);
        script.extend([i; 32]);
    }
    script.extend([0x53, 0xae]);
    let spend = |witness: bitcoin::Witness, script_sig: bitcoin::ScriptBuf| {
        bitcoin::consensus::encode::serialize_hex(&bitcoin::Transaction {
            version: bitcoin::transaction::Version::TWO,
            lock_time: bitcoin::absolute::LockTime::ZERO,
            input: vec![bitcoin::TxIn {
                previous_output: bitcoin::OutPoint {
                    txid: "11".repeat(32).parse().unwrap(),
                    vout: 0,
                },
                script_sig,
                sequence: bitcoin::Sequence(0xFFFF_FFFD),
                witness,
            }],
            output: vec![bitcoin::TxOut {
                value: bitcoin::Amount::from_sat(999_000),
                script_pubkey: bitcoin::ScriptBuf::from(vec![0x6a]),
            }],
        })
    };
    let raw = spend(
        bitcoin::Witness::from_slice(&[vec![], der.clone(), vec![], script.clone()]),
        bitcoin::ScriptBuf::new(),
    );
    let bytes = (0..raw.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&raw[i..i + 2], 16).unwrap())
        .collect::<Vec<u8>>();
    let tx: bitcoin::Transaction = bitcoin::consensus::deserialize(&bytes).unwrap();
    let strings =
        mt_codec::string_layer::pipeline::encode(&bytes, &tx.compute_wtxid().to_string()).unwrap();
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), &raw).unwrap();
    let o = mt()
        .args(["verify", "--transaction"])
        .arg(file.path())
        .write_stdin(strings.join("\n"))
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(2), "{err}");
    assert!(
        err.contains(
            "mt verify: REFUSED — §8.1, input 0 is half-signed: 1 of 2 required signatures present"
        ),
        "{err}"
    );
    assert!(!err.contains("mt verify: OK"), "{err}");
}
