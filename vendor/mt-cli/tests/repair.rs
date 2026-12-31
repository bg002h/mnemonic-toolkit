//! `mt repair` (`SPEC_mt_v0_1.md` decision 1f; Brian's ruling 2026-11-28).
//!
//! One test per row of decision 1f's table, R0 to R10, plus the notice
//! sentences, the layout flags, the duplicate rule in both shapes, and a
//! fixed-seed round trip over the pinned corpus. Every non-printing row
//! asserts an EMPTY stdout, and every row that refuses after a correction
//! asserts 2, never 18: REPAIRED is noted only once every check has passed.

use assert_cmd::Command;
use std::io::Write;

mod common;
mod history_text;
use common::exit::{INVALID, IO, OK, REFUSED, REPAIRED, USAGE};

use mt_codec::string_layer::bch::{ALPHABET, bch_create_checksum_regular, bytes_to_5bit};
use mt_codec::string_layer::header::ChunkHeader;

/// `mt`, offline: no `bitcoin-cli` on the child's `PATH`.
fn mt() -> Command {
    let mut c = Command::cargo_bin("mt").unwrap();
    c.env("PATH", "/nonexistent");
    c
}

fn corpus() -> serde_json::Value {
    serde_json::from_str(mt_codec::VECTORS_V1_JSON).unwrap()
}

fn vector(label: &str) -> serde_json::Value {
    corpus()["vectors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["label"] == label)
        .unwrap()
        .clone()
}

fn list(label: &str, key: &str) -> Vec<String> {
    vector(label)[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

fn strings(label: &str) -> Vec<String> {
    list(label, "strings")
}

fn set_id(label: &str) -> String {
    vector(label)["set_id"].as_str().unwrap().to_string()
}

/// A file mode 0600, so §8.2g's input warning does not fire.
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

/// `mt repair <args>` with `stdin`: (code, stdout, stderr).
fn repair(args: &[&str], stdin: &str) -> (Option<i32>, String, String) {
    let o = mt()
        .arg("repair")
        .args(args)
        .write_stdin(stdin.to_string())
        .output()
        .unwrap();
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

/// Lines joined with a trailing newline: exactly what stdout carries.
fn lines(v: &[String]) -> String {
    let mut s = String::new();
    for l in v {
        s.push_str(l);
        s.push('\n');
    }
    s
}

/// Substitute the symbol at each whole-string position (0-based, at least 3,
/// so never `mt1`) with a different alphabet symbol.
fn damage_at(s: &str, positions: &[usize]) -> String {
    let mut c: Vec<char> = s.chars().collect();
    for &p in positions {
        assert!(p >= 3, "position {p} is inside `mt1`");
        let cur = ALPHABET.iter().position(|&a| a as char == c[p]).unwrap();
        c[p] = ALPHABET[(cur + 7) % 32] as char;
    }
    c.into_iter().collect()
}

/// Damaged past `t = 4`, so BCH refuses it (checked: it must not decode).
fn uncorrectable(s: &str) -> String {
    let d = damage_at(s, &[14, 20, 26, 32, 38, 44, 50, 56, 62, 68]);
    assert!(
        mt_codec::string_layer::pipeline::decode_chunk(&d, None).is_err(),
        "the fixture must be unreadable"
    );
    d
}

/// A BCH-valid `mt1` string with an arbitrary header and payload: what a
/// non-conforming encoder (or a miscorrection) could produce.
fn forge(header_symbols: &[u8], payload_symbols: &[u8]) -> String {
    let mut data = header_symbols.to_vec();
    data.extend_from_slice(payload_symbols);
    let checksum = bch_create_checksum_regular("mt", &data);
    data.extend_from_slice(&checksum);
    let mut s = String::from("mt1");
    for v in data {
        s.push(ALPHABET[v as usize] as char);
    }
    s
}

/// The data-part symbols of a clean string.
fn symbols_of(s: &str) -> Vec<u8> {
    s[3..]
        .chars()
        .map(|c| ALPHABET.iter().position(|&a| a as char == c).unwrap() as u8)
        .collect()
}

// ── R0: refused before anything is read ─────────────────────────────────────

/// `mt repair mt1…` is the md/mk habit (`md repair <STRINGS>…`); an `mt1`
/// string is bearer, so it is used as given with a warning, and the purge
/// recipe names `mt repair` (FIX_mt_argv_1130).
#[test]
fn repair_r0_argv_material_is_warned_naming_mt_repair() {
    let s = strings("even");
    let o = mt().args(["repair", &s[0]]).output().unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_ne!(o.status.code(), Some(REFUSED), "{err}");
    assert_eq!(
        o.stdout.iter().filter(|b| **b == b'\n').count(),
        1,
        "the one chunk is printed back"
    );
    assert!(
        err.starts_with("warning: argument 2 (87 characters) looks like a bearer string"),
        "{err}"
    );
    assert!(
        err.contains("mt repair --in FILE   (or mt repair < FILE)"),
        "the channel line must name `mt repair`: {err}"
    );
    let steps = history_text::text("mt repair", std::env::consts::OS)
        .iter()
        .fold(String::new(), |all, l| all + "  " + l + "\n");
    assert!(
        err.contains(&steps),
        "the history steps must name `mt repair`: {err}"
    );
    assert!(!err.contains(&s[0]), "the material was echoed");
}

#[test]
fn repair_r0_output_onto_its_own_input_is_refused() {
    let f = tmp(&lines(&strings("even")));
    let p = f.path().to_str().unwrap();
    let (code, out, err) = repair(&["--in", p, "--out", p], "");
    assert_eq!(code, Some(REFUSED), "{err}");
    assert!(out.is_empty());
    assert!(err.starts_with("mt repair: REFUSED — §8.2i"), "{err}");
    assert_eq!(
        std::fs::read_to_string(f.path()).unwrap(),
        lines(&strings("even")),
        "the typed record of the plates must survive"
    );
    // Before reading: a file that is no set is still 8, not 2.
    let g = tmp("garbage\n");
    let p = g.path().to_str().unwrap();
    let (code, out, err) = repair(&["--in", p, "--out", p], "");
    assert_eq!(code, Some(REFUSED), "8 before reading, not 2: {err}");
    assert!(out.is_empty());
    assert_eq!(std::fs::read_to_string(g.path()).unwrap(), "garbage\n");
}

#[test]
fn repair_r0_a_separator_mt_cannot_read_back_is_usage() {
    // A valid set, and input that is no set at all: 64 either way, because
    // the separator is judged before a byte is read (R8's 2 never arrives).
    for input in [lines(&strings("even")), "garbage\n".to_string()] {
        for sep in ["-", "\n"] {
            let (code, out, err) = repair(&["--group-size", "4", "--separator", sep], &input);
            assert_eq!(code, Some(USAGE), "{sep:?}: {err}");
            assert!(out.is_empty());
            assert!(err.starts_with("mt repair: REFUSED — §1.1e"), "{err}");
        }
    }
}

/// §8.2h: refused like `encode`, not warned like `decode`, because the output
/// is what gets engraved; judged before reading, so 8 alone even on a set
/// that needed correction.
#[test]
fn repair_r0_world_readable_stdout_is_refused_naming_repair() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("out.txt");
    let file = std::fs::File::create(&target).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    let mut s = strings("even");
    s[1] = damage_at(&s[1], &[40]);
    let f = tmp(&lines(&s));
    let o = std::process::Command::new(assert_cmd::cargo::cargo_bin("mt"))
        .env("PATH", "/nonexistent")
        .args(["repair", "--in"])
        .arg(f.path())
        .stdout(file)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(REFUSED), "8 alone, not 24: {err}");
    assert!(err.starts_with("mt repair: REFUSED — §8.2h"), "{err}");
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "");

    // Judged before reading: input that is no set is 8, not 2 (or 10).
    let g = tmp("garbage\n");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&target)
        .unwrap();
    let o = std::process::Command::new(assert_cmd::cargo::cargo_bin("mt"))
        .env("PATH", "/nonexistent")
        .args(["repair", "--in"])
        .arg(g.path())
        .stdout(file)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(REFUSED), "8 before reading: {err}");
    assert!(err.starts_with("mt repair: REFUSED — §8.2h"), "{err}");

    // ...and `--allow-world-readable` waives it.
    let file = std::fs::OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(&target)
        .unwrap();
    let o = std::process::Command::new(assert_cmd::cargo::cargo_bin("mt"))
        .env("PATH", "/nonexistent")
        .args(["repair", "--allow-world-readable", "--in"])
        .arg(f.path())
        .stdout(file)
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(REPAIRED));
    assert_eq!(
        std::fs::read_to_string(&target).unwrap(),
        lines(&strings("even"))
    );
}

// ── R1: complete, corrected, re-derives: 16 ─────────────────────────────────

#[test]
fn repair_r1_corrected_complete_set_prints_canonical_strings_at_16() {
    let clean = strings("even");
    let mut s = clean.clone();
    s[1] = damage_at(&s[1], &[40]);
    s[4] = damage_at(&s[4], &[20, 30, 50, 70]);
    let (code, out, err) = repair(&[], &lines(&s));
    assert_eq!(code, Some(REPAIRED), "{err}");
    assert_eq!(out, lines(&clean), "stdout must be the canonical strings");
    let id = set_id("even");
    for want in [
        format!("mt repair: CORRECTED — 6 chunks, set {id}, transaction re-derives its id."),
        "  These strings are CORRECTED, not verified. BCH repaired 2 chunks. A string".into(),
        "  damaged in more than 4 places can be \"repaired\" into a different valid string:".into(),
        "  the id check finds that, all but 1 time in a million.".into(),
        "  KEEP the damaged plates. Do not discard or re-use them until this transaction".into(),
        "  has confirmed: they are the only evidence if a correction was wrong.".into(),
        "  Running mt verify on plates re-cut from these strings proves only that the".into(),
        "  re-cut matches these strings.".into(),
        "  string 2 of the input → chunk 2 of 6   (1 symbol corrected)".into(),
        "  string 5 of the input → chunk 5 of 6   (4 symbols corrected)".into(),
    ] {
        assert!(
            err.lines().any(|l| l == want),
            "missing notice line {want:?}:\n{err}"
        );
    }
    assert!(
        err.starts_with("mt repair: CORRECTED"),
        "the notice leads stderr: {err}"
    );
    // The margin report still localises (plate coordinates, as typed).
    assert!(
        err.contains("CORRECTION APPLIED. 2 chunks needed repair:"),
        "{err}"
    );
    // Circular advice must not be given (C1).
    assert!(!err.contains("mt verify <"), "{err}");
}

/// The map follows the INPUT order, not the chunk order: an operator holding
/// the typed file finds the line to replace by its place in that file.
#[test]
fn repair_r1_map_names_the_input_place_of_a_shuffled_set() {
    let clean = strings("uneven");
    let mut s = clean.clone();
    s[6] = damage_at(&s[6], &[33]);
    s.reverse(); // chunk 7 is now string 2 of the input
    let (code, out, err) = repair(&[], &lines(&s));
    assert_eq!(code, Some(REPAIRED), "{err}");
    assert_eq!(out, lines(&clean), "stdout is in chunk order");
    assert!(
        err.lines()
            .any(|l| l == "  string 2 of the input → chunk 7 of 8   (1 symbol corrected)"),
        "{err}"
    );
}

/// §1.1 / §2b item 2: a damaged copy discarded for a clean one is 16 though
/// no printed string was corrected, and the notice says so.
#[test]
fn repair_r1_damaged_duplicate_only_is_16_with_its_own_lines() {
    let clean = strings("even");
    let mut s = clean.clone();
    s.push(damage_at(&clean[2], &[45]));
    let (code, out, err) = repair(&[], &lines(&s));
    assert_eq!(code, Some(REPAIRED), "{err}");
    assert_eq!(out, lines(&clean), "identical copies print one line");
    for want in [
        "  No printed string needed correction. mt left out a damaged copy of",
        "  chunk 3 and printed the copy that needed none: re-cut the plate mt left out.",
        "  KEEP the damaged plates. Do not discard or re-use them until this transaction",
        "  Running mt verify on plates re-cut from these strings proves only that the",
    ] {
        assert!(err.lines().any(|l| l == want), "missing {want:?}:\n{err}");
    }
    assert!(!err.contains("BCH repaired 0"), "{err}");
}

// ── R2: complete, clean: 0 ──────────────────────────────────────────────────

/// I1: `main` reads `bitcoin_cli` and `offline` off every subcommand's
/// matches; a `repair` without those ids must not panic (101).
#[test]
fn repair_r2_clean_complete_set_exits_0() {
    for label in ["even", "uneven"] {
        let clean = strings(label);
        let (code, out, err) = repair(&[], &lines(&clean));
        assert_eq!(code, Some(OK), "{label}: {err}");
        assert_eq!(out, lines(&clean));
        let id = set_id(label);
        let n = clean.len();
        assert_eq!(
            err.lines().next(),
            Some(
                format!(
                    "mt repair: no correction applied — {n} chunks, set {id}, transaction \
                     re-derives its id."
                )
                .as_str()
            ),
            "{err}"
        );
    }
}

/// A clean set read through `--in` and `-` agrees with stdin, and the strings
/// may arrive in any order, grouped, in upper case.
#[test]
fn repair_r2_reads_input_as_verify_does() {
    let clean = strings("even");
    let mut shuffled = clean.clone();
    shuffled.rotate_left(2);
    let grouped: Vec<String> = shuffled
        .iter()
        .map(|x| {
            x.to_uppercase()
                .chars()
                .collect::<Vec<_>>()
                .chunks(5)
                .map(|c| c.iter().collect::<String>())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    let f = tmp(&lines(&grouped));
    for args in [vec!["--in", f.path().to_str().unwrap()], vec!["-"], vec![]] {
        let (code, out, err) = repair(&args, &lines(&grouped));
        assert_eq!(code, Some(OK), "{args:?}: {err}");
        assert_eq!(out, lines(&clean), "{args:?}");
    }
}

/// M6: a clean set whose strings were transliterated says so, and says the
/// printed strings carry what mt read.
#[test]
fn repair_r2_clean_notice_names_what_was_handled() {
    let clean = strings("even");
    let mut s = clean.clone();
    // `o` is not in the alphabet; `0` is. The first string's `0` read as `o`.
    let at = s[0].find('0').expect("a 0 to transliterate");
    s[0].replace_range(at..=at, "o");
    s.push(clean[3].clone()); // a clean duplicate
    let (code, out, err) = repair(&[], &lines(&s));
    assert_eq!(code, Some(OK), "{err}");
    assert_eq!(out, lines(&clean));
    assert!(
        err.lines().any(|l| l
            == "  mt read some characters differently (below); the printed strings carry what mt read."),
        "{err}"
    );
    assert!(
        err.lines()
            .any(|l| l == "  A duplicate copy was set aside (below)."),
        "{err}"
    );
}

// ── R3: complete set that fails a whole-set check: 2, nothing printed ───────

/// I4.4: the content id fails AFTER a correction. `verify` gives 18 here;
/// `repair` prints nothing, so it is 2 alone (exit-code spec R1).
#[test]
fn repair_r3_content_id_failure_after_correction_is_2_not_18() {
    let v = vector("even");
    let raw = common::hex_to_bytes(v["raw_hex"].as_str().unwrap());
    let wtxid = v["wtxid"].as_str().unwrap();
    // The same set id, one chunk's bytes changed: every checksum holds, and
    // the reassembled transaction is not the one the id names.
    // Byte 1 is the version's second byte: the bytes still parse.
    let mut forged = raw.clone();
    forged[1] ^= 0x01;
    let other = mt_codec::encode(&forged, wtxid).unwrap();
    let mut s = strings("even");
    assert_ne!(other[0], s[0]);
    s[0] = other[0].clone();
    s[3] = damage_at(&s[3], &[60]);
    let (code, out, err) = repair(&[], &lines(&s));
    assert_eq!(code, Some(INVALID), "2, never 18: {err}");
    assert!(out.is_empty(), "nothing printed: {out}");
    assert!(err.starts_with("mt repair: REFUSED — §1.1"), "{err}");
    assert!(
        err.contains("most suspect"),
        "verify's ranked suspect list: {err}"
    );
}

#[test]
fn repair_r3_a_complete_set_that_is_no_transaction_is_2() {
    let txid = "abcde00000000000000000000000000000000000000000000000000000000000";
    let mut s = mt_codec::encode(&[0x11u8; 70], txid).unwrap();
    s[1] = damage_at(&s[1], &[30]);
    let (code, out, err) = repair(&[], &lines(&s));
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(out.is_empty());
}

// ── R4: partial set: printed, chunk by chunk ────────────────────────────────

#[test]
fn repair_r4_clean_partial_set_leads_with_partial_and_exits_0() {
    let clean = strings("even");
    let s = vec![clean[4].clone(), clean[1].clone()];
    let (code, out, err) = repair(&[], &lines(&s));
    assert_eq!(code, Some(OK), "{err}");
    assert_eq!(out, lines(&[clean[1].clone(), clean[4].clone()]));
    let id = set_id("even");
    let want = [
        format!("mt repair: PARTIAL — chunks 2, 5 of 6, set {id}. These strings are UNCHECKED."),
        "  The transaction cannot be checked until every chunk is present. KEEP the".into(),
        "  damaged plates. When every plate is found, run mt verify on the whole set.".into(),
        // one map line per chunk printed, in the order stdout prints them
        "  string 2 of the input → chunk 2 of 6".into(),
        "  string 1 of the input → chunk 5 of 6".into(),
        "  No correction applied.".into(),
    ];
    let got: Vec<&str> = err.lines().take(want.len()).collect();
    assert_eq!(
        got,
        want.iter().map(String::as_str).collect::<Vec<_>>(),
        "{err}"
    );
}

/// I-A: a correction OUTSIDE the header still leaves the chunk number, count
/// and set id unconfirmed, because a miscorrection can keep a damaged header.
#[test]
fn repair_r4_partial_correction_outside_the_header_is_unconfirmed() {
    let clean = strings("uneven");
    let s = vec![clean[0].clone(), damage_at(&clean[3], &[50])];
    let (code, out, err) = repair(&[], &lines(&s));
    assert_eq!(code, Some(REPAIRED), "{err}");
    assert_eq!(out, lines(&[clean[0].clone(), clean[3].clone()]));
    for want in [
        "  string 2 of the input → chunk 4 of 8   (1 symbol corrected)",
        "  String 2 was corrected: its chunk number, count and set id are unconfirmed",
        "  until the set is complete.",
    ] {
        assert!(err.lines().any(|l| l == want), "missing {want:?}:\n{err}");
    }
    assert!(!err.contains("landed in its header"), "{err}");
    assert!(err.contains("These strings are UNCHECKED."), "{err}");
}

#[test]
fn repair_r4_partial_correction_in_the_header_says_so() {
    let clean = strings("uneven");
    // whole-string position 12 is data-part offset 9: inside the 11-symbol header
    let s = vec![damage_at(&clean[2], &[12])];
    let (code, out, err) = repair(&[], &lines(&s));
    assert_eq!(code, Some(REPAIRED), "{err}");
    assert_eq!(out, lines(&[clean[2].clone()]));
    assert!(
        err.lines()
            .any(|l| l == "  A correction in string 1 landed in its header."),
        "{err}"
    );
}

/// M3: a partial set of the final chunk alone is valid (decode's early
/// MissingChunk is not inherited).
#[test]
fn repair_r4_the_final_chunk_alone_is_a_partial_set() {
    let clean = strings("uneven");
    let (code, out, err) = repair(&[], &lines(&[clean[7].clone()]));
    assert_eq!(code, Some(OK), "{err}");
    assert_eq!(out, lines(&[clean[7].clone()]));
    assert!(
        err.starts_with("mt repair: PARTIAL — chunk 8 of 8,"),
        "{err}"
    );
}

/// Two damaged duplicates take the plural notice, with the singular's verb.
#[test]
fn repair_r1_two_damaged_duplicates_say_left_out() {
    let clean = strings("even");
    let mut s = clean.clone();
    s.push(damage_at(&clean[2], &[45]));
    s.push(damage_at(&clean[4], &[45]));
    let (code, _out, err) = repair(&[], &lines(&s));
    assert_eq!(code, Some(REPAIRED), "{err}");
    assert!(err.contains("mt left out damaged copies of"), "{err}");
    assert!(err.contains("re-cut the plates mt left out."), "{err}");
    assert!(!err.contains("mt discarded"), "{err}");
    assert!(!err.contains("re-cut the discarded"), "{err}");
}

/// I4.1: §1.1's duplicate rule in a partial set.
#[test]
fn repair_r4_duplicates_in_a_partial_set() {
    let clean = strings("even");
    // identical copies: one line, 0
    let (code, out, err) = repair(&[], &lines(&[clean[1].clone(), clean[1].clone()]));
    assert_eq!(code, Some(OK), "{err}");
    assert_eq!(out, lines(&[clean[1].clone()]));
    // a damaged copy discarded for a clean one: 16
    let (code, out, err) = repair(
        &[],
        &lines(&[damage_at(&clean[1], &[44]), clean[1].clone()]),
    );
    assert_eq!(code, Some(REPAIRED), "{err}");
    assert_eq!(out, lines(&[clean[1].clone()]));
    assert!(err.contains("mt left out a damaged copy of"), "{err}");
    // valid copies that differ: 2, nothing printed
    let txid = "d571700000000000000000000000000000000000000000000000000000000000";
    let raw = common::hex_to_bytes(vector("even")["raw_hex"].as_str().unwrap());
    let mut other = raw.clone();
    other[40] ^= 0xff;
    let alt = mt_codec::encode(&other, txid).unwrap();
    assert_ne!(alt[1], clean[1]);
    let (code, out, err) = repair(&[], &lines(&[clean[1].clone(), alt[1].clone()]));
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(out.is_empty());
}

/// §1.1's duplicate rule in a COMPLETE set: valid copies of one chunk that
/// differ are 2, nothing printed, even though every chunk is present.
#[test]
fn repair_r5_differing_copies_in_a_complete_set_are_2() {
    let clean = strings("even");
    let txid = "d571700000000000000000000000000000000000000000000000000000000000";
    let raw = common::hex_to_bytes(vector("even")["raw_hex"].as_str().unwrap());
    let mut other = raw.clone();
    other[40] ^= 0xff;
    let alt = mt_codec::encode(&other, txid).unwrap();
    assert_ne!(alt[1], clean[1]);
    let mut s = clean.clone();
    s.push(alt[1].clone());
    let (code, out, err) = repair(&[], &lines(&s));
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(out.is_empty(), "nothing printed on a refusal");
    // ...and with a correction elsewhere: 2, never 18.
    s[3] = damage_at(&s[3], &[30]);
    let (code, out, err) = repair(&[], &lines(&s));
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(out.is_empty());
}

// ── R5: malformed: 2, nothing printed ───────────────────────────────────────

#[test]
fn repair_r5_mixed_sets_are_2() {
    let e = strings("even");
    let u = strings("uneven");
    for (name, s) in [
        ("set ids and counts", vec![e[1].clone(), u[1].clone()]),
        (
            "set ids, corrected",
            vec![damage_at(&e[1], &[50]), u[2].clone()],
        ),
    ] {
        let (code, out, err) = repair(&[], &lines(&s));
        assert_eq!(code, Some(INVALID), "{name}: {err}");
        assert!(out.is_empty(), "{name}");
    }
}

/// M3 / M-1: chunk lengths no conforming encoder writes, in a partial set.
#[test]
fn repair_r5_partial_lengths_no_encoder_writes_are_2() {
    // count = 2: chunk 1 of 20 bytes (needs 21..=40), final of 5 (needs 20..=40)
    let h0 = ChunkHeader::new(0x12345, 2, 0).unwrap().to_symbols();
    let h1 = ChunkHeader::new(0x12345, 2, 1).unwrap().to_symbols();
    for s in [
        forge(&h0, &bytes_to_5bit(&[7u8; 20])),
        forge(&h1, &bytes_to_5bit(&[7u8; 5])),
    ] {
        let (code, out, err) = repair(&[], &lines(&[s]));
        assert_eq!(code, Some(INVALID), "{err}");
        assert!(out.is_empty());
        assert!(
            err.starts_with(
                "mt repair: REFUSED — §1.1, the strings do not form a set mt can repair"
            ),
            "{err}"
        );
    }
    // ...and the conforming ones print.
    for s in [
        forge(&h0, &bytes_to_5bit(&[7u8; 21])),
        forge(&h1, &bytes_to_5bit(&[7u8; 20])),
    ] {
        let (code, out, err) = repair(&[], &lines(&[s.clone()]));
        assert_eq!(code, Some(OK), "{err}");
        assert_eq!(out, lines(&[s]));
    }
}

/// M2 / M-3: a BCH-valid string whose padding bits are not zero. No
/// conforming encoder writes it, and after a correction it is the likeliest
/// sign the correction is wrong. `verify` accepts it at 0; `repair` refuses it
/// (2, never 18), because repair's output is what gets engraved.
#[test]
fn refuses_a_string_whose_padding_does_not_round_trip() {
    let clean = strings("even");
    let sym = symbols_of(&clean[1]);
    // 37 bytes = 296 bits in 60 symbols: the last payload symbol carries 4
    // padding bits, all zero in a canonical string.
    let payload_end = sym.len() - 13;
    let mut body = sym[11..payload_end].to_vec();
    *body.last_mut().unwrap() |= 0b0001;
    let odd = forge(&sym[..11], &body);
    assert_ne!(odd, clean[1]);

    let mut s = clean.clone();
    s[1] = odd.clone();
    let o = mt().arg("verify").write_stdin(lines(&s)).output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(OK),
        "verify accepts it: {}",
        String::from_utf8_lossy(&o.stderr)
    );

    for (name, typed) in [
        ("as typed", odd.clone()),
        ("after a correction", damage_at(&odd, &[30])),
    ] {
        let mut s = clean.clone();
        s[1] = typed;
        let (code, out, err) = repair(&[], &lines(&s));
        assert_eq!(code, Some(INVALID), "{name}: 2, never 18: {err}");
        assert!(out.is_empty(), "{name}: nothing printed");
        assert!(
            err.starts_with("mt repair: REFUSED — §1.1, string 2 of the input has padding bits"),
            "{name}: {err}"
        );
    }
    // the corrected case names the likely cause
    let mut s = clean.clone();
    s[1] = damage_at(&odd, &[30]);
    let (_, _, err) = repair(&[], &lines(&s));
    assert!(err.contains("this correction may be wrong"), "{err}");
}

// ── R6: an unreadable spare: per the set ─────────────────────────────────────

#[test]
fn repair_r6_an_unreadable_spare_keeps_the_sets_code() {
    let clean = strings("even");
    let mut s = clean.clone();
    s.insert(3, uncorrectable(&clean[2]));
    let (code, out, err) = repair(&[], &lines(&s));
    assert_eq!(
        code,
        Some(OK),
        "Brian 2026-11-26: an unreadable spare keeps 0: {err}"
    );
    assert_eq!(out, lines(&clean));
    assert!(
        err.contains("UNREADABLE STRING. string 4 of the input"),
        "{err}"
    );
    assert!(
        err.lines()
            .any(|l| l == "  All chunks were recovered. See the unreadable string below."),
        "{err}"
    );
    // M6: repair's strings are not "verified".
    assert!(!err.contains("just verified"), "{err}");
}

/// I4.2: a chunk number beyond the count is rejected by the header, so the
/// string is unreadable, not a malformed set.
#[test]
fn repair_r6_a_chunk_number_beyond_the_count_is_unreadable() {
    let clean = strings("even");
    let mut header = symbols_of(&clean[5])[..11].to_vec();
    // index field = the last symbols; chunk 6 of 6 is index 5: make it 6.
    let last = header.len() - 1;
    header[last] += 1;
    let body = &symbols_of(&clean[5])[11..symbols_of(&clean[5]).len() - 13];
    let beyond = forge(&header, body);
    assert!(mt_codec::string_layer::pipeline::decode_chunk(&beyond, None).is_err());
    let mut s = clean.clone();
    s.push(beyond);
    let (code, out, err) = repair(&[], &lines(&s));
    assert_eq!(code, Some(OK), "{err}");
    assert_eq!(out, lines(&clean));
    assert!(
        err.contains("UNREADABLE STRING. string 7 of the input"),
        "{err}"
    );
}

// ── R7: unreadable, and the rest is partial: 2 ──────────────────────────────

#[test]
fn repair_r7_an_unreadable_string_in_a_partial_set_is_2() {
    let clean = strings("even");
    let s = vec![
        clean[0].clone(),
        damage_at(&clean[1], &[40]),
        uncorrectable(&clean[3]),
    ];
    let (code, out, err) = repair(&[], &lines(&s));
    assert_eq!(code, Some(INVALID), "2, not 18: {err}");
    assert!(out.is_empty());
    assert!(err.starts_with("mt repair: REFUSED — §1.1"), "{err}");
}

// ── R8: input that is no set: 2 ─────────────────────────────────────────────

#[test]
fn repair_r8_input_that_is_no_set_is_2() {
    let elided = list("even", "strings_elided");
    let ms1 = "ms12wxvvw3vc7g9pm7f6h20pjm9pjm9pjm9pjm9pjm9pjm9p6hmun7\n";
    let txid = format!("{}\n", vector("even")["txid"].as_str().unwrap());
    for (name, body) in [
        ("empty", String::new()),
        ("garbage", "garbage\n".to_string()),
        ("a pasted txid", txid),
        ("ms1 material", ms1.to_string()),
        ("every line elided", lines(&elided[1..])),
    ] {
        let (code, out, err) = repair(&[], &body);
        assert_eq!(code, Some(INVALID), "{name}: {err}");
        assert!(out.is_empty(), "{name}");
        assert!(err.starts_with("mt repair: REFUSED"), "{name}: {err}");
    }
    let o = mt()
        .arg("repair")
        .write_stdin(vec![0xffu8, 0xfe, b'\n'])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(INVALID));
    assert!(o.stdout.is_empty());
}

// ── R9: a failed write after a printed repair ───────────────────────────────

#[test]
fn repair_r9_a_failed_stdout_write_adds_io() {
    let clean = strings("even");
    let mut damaged = clean.clone();
    damaged[2] = damage_at(&damaged[2], &[33]);
    for (body, want) in [(lines(&damaged), REPAIRED | IO), (lines(&clean), IO)] {
        let full = std::fs::OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .unwrap();
        let f = tmp(&body);
        let o = std::process::Command::new(assert_cmd::cargo::cargo_bin("mt"))
            .env("PATH", "/nonexistent")
            .args(["repair", "--in"])
            .arg(f.path())
            .stdout(full)
            .output()
            .unwrap();
        assert_eq!(
            o.status.code(),
            Some(want),
            "{}",
            String::from_utf8_lossy(&o.stderr)
        );
    }
}

#[test]
fn repair_r9_a_failed_out_write_adds_io() {
    let mut s = strings("even");
    s[0] = damage_at(&s[0], &[33]);
    let (code, out, err) = repair(&["--out", "/nonexistent/dir/strings.txt"], &lines(&s));
    assert_eq!(code, Some(REPAIRED | IO), "{err}");
    assert!(out.is_empty());
    assert!(err.contains("mt: cannot write the output:"), "{err}");
}

// ── R10: usage ──────────────────────────────────────────────────────────────

/// M1: no `--json` (stdout is the strings themselves), and nothing that asks
/// a node or compares a transaction.
#[test]
fn repair_r10_flags_repair_does_not_take_are_usage() {
    let set = lines(&strings("even"));
    for flags in [
        vec!["--json"],
        vec!["--quiet"],
        vec!["--offline"],
        vec!["--bitcoin-cli", "/nonexistent/bitcoin-cli"],
        vec!["--transaction", "/nonexistent/tx"],
        vec!["--in", "/x", "-"],
    ] {
        let (code, out, err) = repair(&flags, &set);
        assert_eq!(code, Some(USAGE), "{flags:?}: {err}");
        assert!(out.is_empty(), "{flags:?}");
    }
}

// ── --out ────────────────────────────────────────────────────────────────────

/// I2.1: encode's writer: created 0600, and it OVERWRITES (2026-08-26).
#[test]
fn repair_out_writes_0600_and_overwrites() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("repaired.txt");
    std::fs::write(&target, "an older artifact\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    let clean = strings("even");
    let mut s = clean.clone();
    s[3] = damage_at(&s[3], &[25]);
    let (code, out, err) = repair(&["--out", target.to_str().unwrap()], &lines(&s));
    assert_eq!(code, Some(REPAIRED), "{err}");
    assert!(out.is_empty(), "with --out, stdout carries nothing");
    assert_eq!(std::fs::read_to_string(&target).unwrap(), lines(&clean));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&target).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
}

// ── layout ───────────────────────────────────────────────────────────────────

/// `mt encode --offline` on the vector's transaction, with `flags`.
fn encode_with(label: &str, flags: &[&str]) -> String {
    let f = tmp(vector(label)["raw_hex"].as_str().unwrap());
    let o = mt()
        .args(["encode", "--offline", "--quiet", "--in"])
        .arg(f.path())
        .args(flags)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}

/// I6: the layout flags reproduce `mt encode`'s output with the same flags.
#[test]
fn repair_layout_flags_match_mt_encode() {
    for label in ["even", "uneven"] {
        let mut s = strings(label);
        s[1] = damage_at(&s[1], &[41]);
        for flags in [
            vec![],
            vec!["--elide-prefix"],
            vec!["--group-size", "4"],
            vec!["--group-size", "5", "--separator", "\t"],
            vec!["--elide-prefix", "--group-size", "6", "--separator", "  "],
        ] {
            let (code, out, err) = repair(&flags, &lines(&s));
            assert_eq!(code, Some(REPAIRED), "{label} {flags:?}: {err}");
            assert_eq!(out, encode_with(label, &flags), "{label} {flags:?}");
        }
        let (_, out, _) = repair(&["--elide-prefix"], &lines(&s));
        assert_eq!(out, lines(&list(label, "strings_elided")), "{label}");
    }
}

/// An elided drawer typed back is repaired too, and printed in its layout.
#[test]
fn repair_reads_an_elided_drawer_and_prints_it_elided() {
    let elided = list("uneven", "strings_elided");
    let mut typed = elided.clone();
    typed[3] = damage_at(&typed[3], &[30]);
    let (code, out, err) = repair(&["--elide-prefix"], &lines(&typed));
    assert_eq!(code, Some(REPAIRED), "{err}");
    assert_eq!(out, lines(&elided));
}

/// I-B: under repair elision is by CHUNK NUMBER, so a partial set without
/// chunk 1 prints every line elided, matching the drawer's plates.
#[test]
fn repair_partial_set_without_chunk_1_elides_every_line() {
    let full = strings("even");
    let elided = list("even", "strings_elided");
    let s = vec![full[1].clone(), damage_at(&full[4], &[50])];
    let (code, out, err) = repair(&["--elide-prefix"], &lines(&s));
    assert_eq!(code, Some(REPAIRED), "{err}");
    assert_eq!(out, lines(&[elided[1].clone(), elided[4].clone()]));
    // and with chunk 1 present, chunk 1 alone is full
    let s = vec![full[0].clone(), full[4].clone()];
    let (_, out, _) = repair(&["--elide-prefix"], &lines(&s));
    assert_eq!(out, lines(&[elided[0].clone(), elided[4].clone()]));
}

// ── round trip ───────────────────────────────────────────────────────────────

/// xorshift64*, fixed seed: deterministic, no dependency.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// M5: up to 4 substitutions per string, at whole-string positions >= 3 (any
/// data-part symbol), each changing the symbol; repair returns the canonical
/// strings byte for byte.
#[test]
fn repair_round_trips_every_vector_under_up_to_4_substitutions() {
    let mut rng = Rng(0x6d74_7265_7061_6972); // "mtrepair"
    for label in ["even", "uneven"] {
        let clean = strings(label);
        for trial in 0..12 {
            let mut any = false;
            let damaged: Vec<String> = clean
                .iter()
                .map(|s| {
                    let n = rng.below(5);
                    let mut pos: Vec<usize> = Vec::new();
                    while pos.len() < n {
                        let p = 3 + rng.below(s.len() - 3);
                        if !pos.contains(&p) {
                            pos.push(p);
                        }
                    }
                    any |= n > 0;
                    damage_at(s, &pos)
                })
                .collect();
            let (code, out, err) = repair(&[], &lines(&damaged));
            let want = if any { REPAIRED } else { OK };
            assert_eq!(code, Some(want), "{label} trial {trial}: {err}");
            assert_eq!(out, lines(&clean), "{label} trial {trial}");
        }
    }
}

// ── help ─────────────────────────────────────────────────────────────────────

#[test]
fn repair_help_says_corrected_not_verified() {
    let o = mt().args(["repair", "--help"]).output().unwrap();
    assert_eq!(o.status.code(), Some(OK));
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("CORRECTED, not verified"), "{out}");
    for flag in [
        "--in",
        "--out",
        "--elide-prefix",
        "--group-size",
        "--separator",
        "--allow-world-readable",
        "--allow-argv-secret",
    ] {
        assert!(out.contains(flag), "{flag} missing from help:\n{out}");
    }
    // Hidden (SPEC_repair_move §6.1): the verb runs and its help prints,
    // but the root help no longer lists it, and its help leads with the
    // pointer.
    assert!(
        out.starts_with(
            "Deprecated: use `mnemonic repair --mt1` (it takes the same mt1 strings).\n"
        ),
        "{out}"
    );
    let root = mt().arg("--help").output().unwrap();
    assert!(!String::from_utf8_lossy(&root.stdout).contains("repair"));
}

// ── the bearer warning under repair (review I1) ─────────────────────────────

/// Decision 1f: `repair` never tells the operator to verify the re-cut, and the
/// output file is kept with the damaged plates until the transaction has
/// confirmed. `encode`'s bearer warning says to destroy the file "once the
/// plates are cut and verified"; repair's must not, on any channel or shape.
#[test]
fn repair_bearer_warning_never_says_cut_and_verified() {
    let clean = strings("even");
    let mut corrected = clean.clone();
    corrected[2] = damage_at(&corrected[2], &[33]);
    let partial = vec![clean[1].clone(), clean[2].clone()];
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("repaired.txt");
    let flat = |e: &str| e.split_whitespace().collect::<Vec<_>>().join(" ");
    for (name, input) in [
        ("clean", lines(&clean)),
        ("corrected", lines(&corrected)),
        ("partial", lines(&partial)),
    ] {
        for out_flag in [false, true] {
            let args: Vec<&str> = if out_flag {
                vec!["--out", target.to_str().unwrap()]
            } else {
                vec![]
            };
            let (code, _, err) = repair(&args, &input);
            assert!(
                code == Some(OK) || code == Some(REPAIRED),
                "{name} {out_flag}: {err}"
            );
            let e = flat(&err);
            assert!(
                e.contains("WARNING:"),
                "{name} {out_flag}: the bearer warning: {err}"
            );
            assert!(!e.contains("cut and verified"), "{name} {out_flag}: {err}");
            assert!(!e.contains("verified:"), "{name} {out_flag}: {err}");
            assert!(
                e.contains("keep it with the damaged plates"),
                "{name} {out_flag}: {err}"
            );
            assert!(
                e.contains("re-cut and this transaction has confirmed"),
                "{name} {out_flag}: {err}"
            );
        }
    }
}

/// `encode`'s bearer warning is unchanged by the fold: it still says to
/// destroy the file once the plates are cut and verified.
#[test]
fn encode_bearer_warning_still_says_cut_and_verified() {
    let f = tmp(vector("even")["raw_hex"].as_str().unwrap());
    let o = mt()
        .args(["encode", "--offline", "--quiet", "--in"])
        .arg(f.path())
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    let e = err.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(e.contains("once the plates are cut and verified"), "{err}");
}

/// Review M9(c): the notice is set off from the bearer warning by a blank
/// line, whichever notice came last (a clean partial set ends on
/// `No correction applied.`).
#[test]
fn repair_notice_and_bearer_warning_are_separated_by_a_blank_line() {
    let clean = strings("even");
    let mut corrected = clean.clone();
    corrected[2] = damage_at(&corrected[2], &[33]);
    for input in [
        lines(&clean),
        lines(&corrected),
        lines(&[clean[1].clone(), clean[2].clone()]),
    ] {
        let (_, _, err) = repair(&[], &input);
        let at = err.find("WARNING:").expect("the bearer warning");
        assert!(err[..at].ends_with("\n\n"), "{err}");
        assert!(!err[..at].ends_with("\n\n\n"), "one blank line: {err}");
    }
}

// ── H-mt: hidden and deprecated (mnemonic-toolkit SPEC_repair_move §6.1) ────

const NOTE: &str = common::repair_note::NOTE;

/// The verb still runs; the note is the last stderr line, and never the
/// first, so decision 1f's notice still leads.
#[test]
fn repair_hidden_note_is_last_and_never_first() {
    let mut s = strings("even");
    s[1] = damage_at(&s[1], &[40]);
    let (code, out, err) = repair(&["--allow-world-readable"], &lines(&s));
    assert_eq!(code, Some(REPAIRED), "{err}");
    assert_eq!(out, lines(&strings("even")));
    assert!(err.starts_with("mt repair: CORRECTED"), "{err}");
    assert_eq!(err.trim_end().lines().last(), Some(NOTE), "{err}");
    common::repair_note::strip(&err);
}

/// On a refusal the note follows the refusal: the exit status is the
/// refusal's alone (the note adds nothing).
#[test]
fn repair_hidden_note_follows_a_refusal() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("out.txt");
    let file = std::fs::File::create(&target).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    let f = tmp(&lines(&strings("even")));
    let o = std::process::Command::new(assert_cmd::cargo::cargo_bin("mt"))
        .env("PATH", "/nonexistent")
        .args(["repair", "--in"])
        .arg(f.path())
        .stdout(file)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert_eq!(o.status.code(), Some(REFUSED), "{err}");
    assert!(err.starts_with("mt repair: REFUSED — §8.2h"), "{err}");
    assert_eq!(err.trim_end().lines().last(), Some(NOTE), "{err}");
    common::repair_note::strip(&err);
}

/// The write-failure line stays last (out.rs S1); the note comes just
/// before it.
#[test]
fn repair_hidden_note_precedes_the_write_failure_line() {
    let mut s = strings("even");
    s[0] = damage_at(&s[0], &[33]);
    let (code, _, err) = repair(&["--out", "/nonexistent/dir/strings.txt"], &lines(&s));
    assert_eq!(code, Some(REPAIRED | IO), "{err}");
    let last: Vec<&str> = err.trim_end().lines().rev().take(2).collect();
    assert!(last[0].starts_with("mt: cannot write the output:"), "{err}");
    assert_eq!(last[1], NOTE, "{err}");
    common::repair_note::strip(&err);
}

/// A usage error prints clap's error alone.
#[test]
fn repair_hidden_usage_error_prints_no_note() {
    let (code, _, err) = repair(&["--no-such-flag"], "");
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(!err.contains("deprecated"), "{err}");
}

#[test]
fn differing_set_ids_do_not_suggest_skipped_plate() {
    let s = strings("even");
    let mut inputs = vec![s[0].clone(), s[0].clone()];
    let h = ChunkHeader::new(0x12345, 2, 1).unwrap().to_symbols();
    inputs.push(forge(&h, &bytes_to_5bit(&[7u8; 20])));
    let (_, _, err) = repair(&[], &lines(&inputs));
    assert!(err.contains("REFUSED"), "{err}");
    assert!(!err.contains("arrived TWICE"), "{err}");
}

/// mt-set-mismatch-hides-unreadable-string: with a foreign plate and an
/// unreadable one, the refusal names both. A string of the wrong length is
/// named too.
#[test]
fn mt_set_mismatch_hides_unreadable_string() {
    let mut mine = strings("even");
    let foreign = strings("uneven")[0].clone();
    let n = mine.len() + 1;
    mine[1] = uncorrectable(&mine[1]);
    mine.push(foreign);
    let input = lines(&mine);
    for verb in ["decode", "verify", "inspect", "repair"] {
        let o = mt().arg(verb).write_stdin(input.clone()).output().unwrap();
        let err = String::from_utf8_lossy(&o.stderr)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(o.status.code(), Some(INVALID), "{verb}: {err}");
        assert!(err.contains("set id"), "{verb} of {n}: {err}");
        assert!(
            err.contains(
                "string 2 could not be read: more than 4 characters differ from what was engraved."
            ),
            "{verb}: {err}"
        );
    }
    let mut short = strings("even");
    short[1].remove(20);
    short.push(strings("uneven")[0].clone());
    let (code, _, err) = repair(&[], &lines(&short));
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(err.contains("wrong length for this set"), "{err}");
    assert!(err.contains("string 2:"), "{err}");
}

/// mt-unreadable-beside-foreign-false-count: a string holding characters that
/// are not in the alphabet is said to, not to differ in more than 4, with a
/// foreign plate beside it and without.
#[test]
fn mt_unreadable_beside_foreign_false_count() {
    fn outside(s: &str) -> String {
        let mut c: Vec<char> = s.chars().collect();
        c[20] = '!';
        c[25] = '!';
        c.into_iter().collect()
    }
    let foreign = strings("uneven")[0].clone();
    let run = |verb: &str, input: &[String]| {
        let o = mt().arg(verb).write_stdin(lines(input)).output().unwrap();
        let err = String::from_utf8_lossy(&o.stderr)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(o.status.code(), Some(INVALID), "{verb}: {err}");
        err
    };
    for verb in ["decode", "verify", "inspect", "repair"] {
        let mut one = strings("even");
        one[1] = outside(&one[1]);
        let mut two = one.clone();
        two[0] = outside(&two[0]);
        let mut mixed = one.clone();
        mixed[0] = uncorrectable(&mixed[0]);
        // Without a foreign plate.
        let err = run(verb, &two);
        assert!(
            err.contains(
                "strings 1, 2 could not be read: they hold characters that are not in the alphabet"
            ),
            "{verb}: {err}"
        );
        assert!(
            !err.contains("more than 4 characters differ"),
            "{verb}: {err}"
        );
        assert!(err.contains("Re-read that plate"), "{verb}: {err}");
        // Beside one.
        one.push(foreign.clone());
        let err = run(verb, &one);
        assert!(err.contains("set id"), "{verb}: {err}");
        assert!(
            err.contains("string 2 could not be read: it holds characters that are not in the alphabet. Read that plate again."),
            "{verb}: {err}"
        );
        assert!(
            !err.contains("more than 4 characters differ"),
            "{verb}: {err}"
        );
        two.push(foreign.clone());
        let err = run(verb, &two);
        assert!(
            err.contains("strings 1, 2 could not be read: they hold characters that are not in the alphabet. Read those plates again."),
            "{verb}: {err}"
        );
        // Each string is named under its own reason.
        mixed.push(foreign.clone());
        let err = run(verb, &mixed);
        assert!(
            err.contains(
                "string 1 could not be read: more than 4 characters differ from what was engraved."
            ),
            "{verb}: {err}"
        );
        assert!(
            err.contains(
                "string 2 could not be read: it holds characters that are not in the alphabet."
            ),
            "{verb}: {err}"
        );
    }
}

/// mt-repair-j2-before-separator: the separator setting is judged before
/// stdin is claimed twice, as on the other verbs.
#[test]
fn mt_repair_j2_before_separator() {
    for (args, says) in [
        (
            ["--group-size", "4", "--separator", ".", "-", "-"],
            "--separator",
        ),
        (
            ["--group-size", "0", "--separator", " ", "-", "-"],
            "--group-size must be positive",
        ),
    ] {
        let (code, out, err) = repair(&args, "");
        assert_eq!(code, Some(64), "{err}");
        assert_eq!(out, "");
        assert!(err.contains(says), "{err}");
        assert!(!err.contains("stdin can be read once"), "{err}");
    }
    // Grouping off: the separator is not used, so J2 still answers.
    let (code, _, err) = repair(&["--separator", ".", "-", "-"], "");
    assert_eq!(code, Some(64), "{err}");
    assert!(err.contains("stdin can be read once"), "{err}");
}
