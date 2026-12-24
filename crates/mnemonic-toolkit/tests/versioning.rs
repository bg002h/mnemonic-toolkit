//! SPEC_versioning_v0_1, step 5: the toolkit's rows of PLAN_versioning_v0_1.
//! Strings come from the shared vector file, or are made here by the codecs.

use assert_cmd::Command;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const SYMBOLS: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn vector_file() -> String {
    std::fs::read_to_string(repo().join("testdata/version-rule.tsv"))
        .expect("testdata/version-rule.tsv")
}

/// One column of the row `id`: 3 strings, 4 sentence, 5 corrected.
fn vector(id: &str, column: usize) -> String {
    vector_file()
        .lines()
        .find(|l| l.split('\t').next() == Some(id))
        .unwrap_or_else(|| panic!("no vector {id}"))
        .split('\t')
        .nth(column)
        .unwrap_or("")
        .to_string()
}

fn strings(id: &str) -> Vec<String> {
    vector(id, 3).split(',').map(str::to_string).collect()
}

struct Run {
    stdout: String,
    stderr: String,
    code: i32,
}

fn run_with(args: &[&str], stdin: Option<&str>) -> Run {
    let mut cmd = Command::cargo_bin("mnemonic").unwrap();
    cmd.arg("--allow-argv-secret").args(args);
    cmd.env("MNEMONIC_FORCE_TTY", "0");
    if let Some(s) = stdin {
        cmd.write_stdin(s.to_string());
    }
    let out = cmd.output().unwrap();
    Run {
        stdout: String::from_utf8(out.stdout).unwrap(),
        stderr: String::from_utf8(out.stderr).unwrap(),
        code: out.status.code().unwrap(),
    }
}

fn run(args: &[&str]) -> Run {
    run_with(args, None)
}

/// `s` with the data symbol `back` places before its end replaced.
fn damage(s: &str, back: usize) -> String {
    let mut chars: Vec<char> = s.chars().collect();
    let i = chars.len() - back;
    let v = SYMBOLS.find(chars[i]).unwrap();
    chars[i] = SYMBOLS.as_bytes()[v ^ 1] as char;
    chars.iter().collect()
}

/// `flag s` for every string.
fn flagged<'a>(flag: &'a str, list: &'a [String]) -> Vec<&'a str> {
    list.iter().flat_map(|s| [flag, s.as_str()]).collect()
}

// ── The vector file and the showing callers. ────────────────────────────────

#[test]
fn versioning_vector_file_is_the_pinned_one() {
    let text = vector_file();
    assert_eq!(
        hex::encode(Sha256::digest(text.as_bytes())),
        "0830e6a6f93930ac661bfc46ba0cff49c79c06d3f3ad9f937d83aa4ca3879fed"
    );
    for (format, rows) in [
        ("md1", 122),
        ("mr1", 114),
        ("mk1", 109),
        ("mt1", 65),
        ("ms1", 57),
    ] {
        let n = text
            .lines()
            .filter(|l| l.split('\t').nth(1) == Some(format))
            .count();
        assert_eq!(n, rows, "{format}");
    }
}

fn rust_sources(dir: &Path, into: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_sources(&path, into);
        } else if path.extension().is_some_and(|e| e == "rs") {
            into.push(path);
        }
    }
}

#[test]
fn versioning_md_show_callers_are_the_listed_ones() {
    assert!(!md_codec::DecodeOpts::default().allow_unknown_fields);
    assert!(!md_codec::DecodeOpts::partial().allow_unknown_fields);
    let mut callers = Vec::new();
    for member in std::fs::read_dir(repo().join("crates")).unwrap() {
        let src = member.unwrap().path().join("src");
        if !src.is_dir() {
            continue;
        }
        let mut files = Vec::new();
        rust_sources(&src, &mut files);
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap();
            // Every mention, so that a setter of any value is counted.
            for _ in 0..text.matches("allow_unknown_fields").count() {
                callers.push(f.file_name().unwrap().to_string_lossy().into_owned());
            }
        }
    }
    assert_eq!(callers, ["inspect.rs"]);
}

// ── Repair. ─────────────────────────────────────────────────────────────────

/// Every string of `fixed` is on stdout, one T6 line on stderr, exit 22.
fn assert_corrected_but(args: &[&str], fixed: &[String], sentence: &str) {
    let out = run(args);
    assert_eq!(out.code, 22, "{args:?}\n{}{}", out.stdout, out.stderr);
    for s in fixed {
        assert!(
            out.stdout.lines().any(|l| l.ends_with(s.as_str())),
            "{args:?}: {s} not printed\n{}",
            out.stdout
        );
    }
    // `mt1` is repaired by `mt`'s own code, which names the program.
    let program = if args.contains(&"--mt1") {
        "mnemonic repair"
    } else {
        "repair"
    };
    let t6 = format!("{program}: corrected, but {sentence}");
    assert_eq!(
        out.stderr.lines().filter(|l| *l == t6).count(),
        1,
        "{args:?}\n{}",
        out.stderr
    );
    assert_eq!(
        out.stderr.matches("corrected, but").count(),
        1,
        "{}",
        out.stderr
    );
    for gone in [
        "correction UNVERIFIED",
        "is not an mk1 chunk",
        "cannot read wire version",
        "md release",
    ] {
        assert!(!out.stderr.contains(gone), "{gone}: {}", out.stderr);
    }
}

#[test]
fn versioning_tk_repair_unread() {
    // The vector file has no ms1 repair row: the unread ms1 string is damaged
    // here.
    let ms1 = vector("ms1-version-1", 3);
    for (flag, damaged, fixed, sentence) in [
        (
            "--ms1",
            damage(&ms1, 16),
            ms1.clone(),
            vector("ms1-version-1", 4),
        ),
        (
            "--mk1",
            vector("mk1-repair-1", 3),
            vector("mk1-repair-1", 5),
            vector("mk1-repair-1", 4),
        ),
        (
            "--md1",
            vector("md1-repair-2", 3),
            vector("md1-repair-2", 5),
            vector("md1-repair-2", 4),
        ),
    ] {
        assert_corrected_but(
            &["repair", flag, &damaged],
            std::slice::from_ref(&fixed),
            &sentence,
        );
        // A clean string that is not read: the plain refusal.
        let clean = run(&["repair", flag, &fixed]);
        assert_eq!(
            (clean.code, clean.stdout.as_str()),
            (2, ""),
            "{}",
            clean.stderr
        );
        // An md1 version refusal is followed by its note.
        let mut want = format!("error: {sentence}");
        if flag == "--md1" {
            want.push_str("\nnote: this does not mean that the card is bad: another release may read it. Keep the card.");
        }
        // The last lines, whole: not a line that only ends with `want`.
        let mut tail: Vec<&str> = clean
            .stderr
            .lines()
            .rev()
            .take(want.lines().count())
            .collect();
        tail.reverse();
        assert_eq!(tail.join("\n"), want, "{flag}: {}", clean.stderr);
    }
    // With the search for an extra or a missing character, every call that
    // ends without a candidate says why the string is not read (R28).
    let plain = |args: &[&str], sentence: &str| {
        let out = run(args);
        assert_eq!(
            (out.code, out.stdout.as_str()),
            (2, ""),
            "{args:?}\n{}",
            out.stderr
        );
        let mut want = format!("error: {sentence}");
        if sentence.starts_with("md1 version ") {
            want.push_str("\nnote: this does not mean that the card is bad: another release may read it. Keep the card.");
        }
        let mut tail: Vec<&str> = out
            .stderr
            .lines()
            .rev()
            .take(want.lines().count())
            .collect();
        tail.reverse();
        assert_eq!(tail.join("\n"), want, "{args:?}: {}", out.stderr);
    };
    let dir = tempfile::tempdir().unwrap();
    let out_file = dir.path().join("out.txt");
    let out_file = out_file.to_str().unwrap();
    for id in [
        "ms1-version-1",
        "ms1-kind-1",
        "mk1-version-1-set",
        "mk1-content-version-2",
        "md1-version-2-set",
        "md1-content-version-2",
        "md1-field-4-set",
    ] {
        let set = strings(id);
        let flag = format!("--{}", &id[..3]);
        let mut args = vec!["repair"];
        args.extend(flagged(&flag, &set));
        args.extend(["--max-indel", "1"]);
        plain(&args, &vector(id, 4));
        let mut json = args.clone();
        json.push("--json");
        plain(&json, &vector(id, 4));
        if flag == "--ms1" {
            args.extend(["--out", out_file]);
            plain(&args, &vector(id, 4));
            assert!(!Path::new(out_file).exists(), "{id}");
        }
    }
    // A string that lacks a character and is recovered with a fault T1 to T5:
    // the recovered string alone on stdout, one T6 line, exit 22. Alone, or in
    // a set where the other string is whole.
    let lacks = |s: &str| format!("{}{}", &s[..20], &s[21..]);
    for id in [
        "ms1-version-1",
        "ms1-kind-1",
        "mk1-version-1-set",
        "mk1-content-version-2",
        "mk1-content-reserved-1",
        "md1-version-2-set",
        "md1-content-version-2",
        "md1-field-4-set",
    ] {
        let flag = format!("--{}", &id[..3]);
        let sentence = vector(id, 4);
        for at in 0..strings(id).len() {
            let mut set = strings(id);
            let fixed = set[at].clone();
            set[at] = lacks(&set[at]);
            let mut args = vec!["repair"];
            args.extend(flagged(&flag, &set));
            args.extend(["--max-indel", "1"]);
            assert_corrected_but(&args, std::slice::from_ref(&fixed), &sentence);
            assert_eq!(run(&args).stdout, format!("{fixed}\n"), "{id} {at}");

            let mut json = args.clone();
            json.push("--json");
            let out = run(&json);
            assert_eq!(out.code, 22, "{id}: {}", out.stderr);
            let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
            assert_eq!(v["kind"], &id[..3], "{id}");
            let verdict = if flag == "--md1" {
                "unreadable_version"
            } else {
                "candidate"
            };
            assert_eq!(v["verdict"], verdict, "{id}");
            assert_eq!(v["not_a_card"]["message"], sentence.as_str(), "{id}");
            assert_eq!(v["corrected_chunks"], serde_json::json!([fixed]), "{id}");
            assert_eq!(v["repairs"][0]["chunk_index"], at, "{id}");
            assert_eq!(v["repairs"][0]["original_chunk"], set[at].as_str(), "{id}");

            if flag == "--ms1" {
                args.extend(["--out", out_file]);
                let out = run(&args);
                assert_eq!(out.code, 22, "{id}: {}", out.stderr);
                assert!(!Path::new(out_file).exists(), "{id}");
                let lines: Vec<&str> = out.stderr.lines().collect();
                let t6 = lines
                    .iter()
                    .position(|l| *l == format!("repair: corrected, but {sentence}"))
                    .unwrap();
                assert!(
                    lines[t6 + 1].ends_with(
                        "was not written: this release does not read the corrected card"
                    ),
                    "{}",
                    out.stderr
                );
            }
        }
    }
    // A read string that lacks a character, beside a whole unread set of its
    // kind: the fault of the other set is never said of it.
    for (flag, read, other) in [
        ("--mk1", "mk1-ok-set", "mk1-version-1-set"),
        ("--mk1", "mk1-ok-set", "mk1-content-version-2"),
        ("--md1", "md1-ok-pkh", "md1-version-2-set"),
    ] {
        let mut set = strings(read);
        set[0] = lacks(&set[0]);
        set.extend(strings(other));
        let mut args = vec!["repair"];
        args.extend(flagged(flag, &set));
        args.extend(["--max-indel", "1"]);
        plain(&args, &vector(other, 4));
    }
    // The same with the two in cards of two kinds, either one first.
    let short_ms1 = lacks(&vector("ms1-ok-entropy", 3));
    let short_mk1 = lacks(&strings("mk1-ok-set")[0]);
    let unread_mk1 = strings("mk1-version-1-set");
    let unread_ms1 = vector("ms1-version-1", 3);
    let mut args = vec!["repair", "--ms1", &short_ms1, "--max-indel", "1"];
    args.extend(flagged("--mk1", &unread_mk1));
    plain(&args, &vector("mk1-version-1-set", 4));
    plain(
        &[
            "repair",
            "--ms1",
            &unread_ms1,
            "--mk1",
            &short_mk1,
            "--max-indel",
            "1",
        ],
        &vector("ms1-version-1", 4),
    );
    // The search does not change which card is named: a corrected card that is
    // not read, before a clean one that is not read.
    let damaged_ms1 = damage(&unread_ms1, 16);
    let mut args = vec!["repair", "--ms1", &damaged_ms1];
    args.extend(flagged("--mk1", &unread_mk1));
    plain(&args, &vector("mk1-version-1-set", 4));
    args.extend(["--max-indel", "1"]);
    plain(&args, &vector("mk1-version-1-set", 4));
    // Guard: with no string that is not read, the search keeps its own text.
    let out = run(&[
        "repair",
        "--ms1",
        "ms1qqqqqqqqqqqqqqqqqqqq",
        "--max-indel",
        "1",
    ]);
    assert!(
        out.stderr
            .contains("could not be recovered within --max-indel 1"),
        "{}",
        out.stderr
    );
    // mt1: `mt`'s own repair.
    let (damaged, fixed) = (vector("mt1-repair-2", 3), vector("mt1-repair-2", 5));
    assert_corrected_but(
        &["repair", "--mt1", &damaged, "--allow-world-readable"],
        std::slice::from_ref(&fixed),
        &vector("mt1-repair-2", 4),
    );
    // A set names its first refused string; every string is printed.
    for (flag, id) in [
        ("--mk1", "mk1-version-1-set"),
        ("--md1", "md1-version-2-set"),
    ] {
        let set = strings(id);
        let mut bad = set.clone();
        bad[0] = damage(&set[0], 20);
        let mut args = vec!["repair"];
        args.extend(flagged(flag, &bad));
        assert_corrected_but(&args, &set, &vector(id, 4));
    }
    let set = strings("mt1-version-2-set");
    let mut bad = set.clone();
    bad[1] = damage(&set[1], 20);
    let mut args = vec!["repair", "--mt1", "--allow-world-readable"];
    args.extend(bad.iter().map(String::as_str));
    assert_corrected_but(&args, &set, &vector("mt1-version-2-set", 4));
}

/// A chunk set from md-codec's own tests (two chunks of one keyed wallet).
const KEYED: [&str; 2] = [
    "md1pud2ksgqyq802guyqqcq92pq7gcgphaexpvgw6p56gmdg3vdcf5c3dp55r3h0xmpqec5g8jav59yw0j75d",
    "md1pud2ksg8mrq8rzqwugura78ajxxdldjw7qcremsslu7lf938j7ezz82nnyqgp84zgtgadc45le7u6uxr",
];
/// `KEYED[1]` with one data symbol changed and its checksum made again.
const KEYED_WRONG: &str =
    "md1pud2ksg8mrq8rzqwugura78ajxxdld3w7qcremsslu7lf938j7ezz82nnyqgp84zgtg36ez8unkm9juu";

fn refusal(stderr: &str) -> Vec<&str> {
    stderr
        .lines()
        .filter(|l| !l.starts_with("warning: "))
        .collect()
}

/// With the search for an extra or a missing character, a clean unread `ms1` is not handed back
/// as its own recovery: exit 2, nothing on stdout (SPEC_versioning R28).
#[test]
fn versioning_repair_indel_does_not_print_the_input() {
    for id in ["ms1-version-1", "ms1-kind-1", "ms1-id-hash-kind-5"] {
        let card = vector(id, 3);
        for budget in ["1", "2", "3"] {
            let out = run(&["repair", "--ms1", &card, "--max-indel", budget]);
            assert_eq!(
                (out.code, out.stdout.as_str()),
                (2, ""),
                "{id} {budget}\n{}",
                out.stderr
            );
            assert_eq!(
                out.stderr.lines().last(),
                Some(format!("error: {}", vector(id, 4)).as_str()),
                "{id} {budget}"
            );
        }
    }
}

/// An `ms1` that mixes capitals and small letters is refused before any correction, as `ms repair`
/// refuses it: nothing of it is printed.
#[test]
fn versioning_repair_mixed_case_is_refused() {
    let card = vector("ms1-repair-1", 3);
    let mixed = format!("{}{}", &card[..9], card[9..].to_ascii_uppercase());
    let dir = tempfile::tempdir().unwrap();
    let out_file = dir.path().join("out.txt");
    let out_path = out_file.to_str().unwrap();
    for extra in [vec![], vec!["--json"], vec!["--out", out_path]] {
        let mut args = vec!["repair", "--ms1", &mixed];
        args.extend(extra);
        let out = run(&args);
        assert_eq!(
            (out.code, out.stdout.as_str()),
            (2, ""),
            "{args:?}\n{}",
            out.stderr
        );
        assert!(
            !out.stderr.contains(&vector("ms1-repair-1", 5)),
            "{}",
            out.stderr
        );
    }
    assert!(!out_file.exists());
}

#[test]
fn versioning_repair_complete_group_still_checked() {
    let mk = strings("mk1-ok-set");
    // What a wrong correction leaves: one symbol changed, checksum made again.
    let wrong_mk = {
        let decoded = mk_codec::string_layer::decode_string(&mk[1]).unwrap();
        let mut data = decoded.data().to_vec();
        data[40] ^= 1;
        mk_codec::string_layer::bch::encode_5bit_to_string(&data).unwrap()
    };
    let md: Vec<String> = KEYED.iter().map(|s| s.to_string()).collect();
    for (flag, good, wrong, unread_id) in [
        ("--mk1", &mk, wrong_mk.as_str(), "mk1-repair-1"),
        ("--md1", &md, KEYED_WRONG, "md1-repair-6"),
    ] {
        let (unread, fixed) = (vector(unread_id, 3), vector(unread_id, 5));
        let misfit = vec![damage(&good[0], 16), damage(wrong, 20)];
        let mut args = vec!["repair"];
        args.extend(flagged(flag, &misfit));
        let alone = run(&args);
        assert_eq!(alone.code, 2, "{flag}: {}{}", alone.stdout, alone.stderr);
        assert_eq!(alone.stdout, "", "{flag}");
        let mut beside_strings = misfit.clone();
        beside_strings.push(unread.clone());
        let mut args = vec!["repair"];
        args.extend(flagged(flag, &beside_strings));
        let beside = run(&args);
        assert_eq!(beside.code, 2, "{flag}: {}{}", beside.stdout, beside.stderr);
        assert_eq!(beside.stdout, "", "{flag}");
        assert_eq!(beside.stderr, alone.stderr, "{flag}");

        let bad = vec![unread.clone(), damage(&good[0], 16), good[1].clone()];
        let mut args = vec!["repair"];
        args.extend(flagged(flag, &bad));
        assert_corrected_but(
            &args,
            &[fixed, good[0].clone(), good[1].clone()],
            &vector(unread_id, 4),
        );
    }
    // mt1: the same pair, the strings positional.
    let good = strings("mt1-ok-set");
    let wrong = {
        let s = &good[1];
        let mut data: Vec<u8> = s[3..s.len() - 13]
            .chars()
            .map(|c| SYMBOLS.find(c).unwrap() as u8)
            .collect();
        data[40] ^= 1;
        mt_codec::string_layer::bch::encode_5bit_to_string(&data).unwrap()
    };
    let unread = vector("mt1-repair-2", 3);
    let mut args = vec!["repair", "--mt1", "--allow-world-readable"];
    let mut misfit = good.clone();
    misfit[1] = damage(&wrong, 20);
    args.extend(misfit.iter().map(String::as_str));
    let alone = run(&args);
    assert_eq!(alone.code, 2, "{}{}", alone.stdout, alone.stderr);
    assert_eq!(alone.stdout, "");
    args.push(&unread);
    let beside = run(&args);
    assert_eq!(beside.code, 2, "{}{}", beside.stdout, beside.stderr);
    assert_eq!(beside.stdout, "");
    // The argv warnings count the arguments; the refusal does not.
    assert_eq!(refusal(&beside.stderr), refusal(&alone.stderr));
    let mut bad = good.clone();
    bad[1] = damage(&good[1], 20);
    bad.push(unread);
    let mut fixed = good.clone();
    fixed.push(vector("mt1-repair-2", 5));
    let mut args = vec!["repair", "--mt1", "--allow-world-readable"];
    args.extend(bad.iter().map(String::as_str));
    assert_corrected_but(&args, &fixed, &vector("mt1-repair-2", 4));
}

#[test]
fn versioning_tk_repair_chunk_flag() {
    // A single card has nothing to check a correction with (22 is decode
    // refusal; 20 is a candidate); a chunk set does.
    let single = vector("md1-ok-pkh", 3);
    assert!(single.starts_with("md1p"));
    let out = run(&["repair", "--md1", &damage(&single, 8)]);
    assert_eq!(out.code, 20, "{}{}", out.stdout, out.stderr);
    let out = run(&["repair", "--md1", KEYED[0], "--md1", &damage(KEYED[1], 16)]);
    assert_eq!(out.code, 16, "{}{}", out.stdout, out.stderr);
}

// ── inspect. ────────────────────────────────────────────────────────────────

#[test]
fn versioning_tk_inspect_unknown_field() {
    for id in ["md1-field-4-single", "md1-field-4-set"] {
        let set = strings(id);
        let t3 = format!("error: {}", vector(id, 4));
        let mut args = vec!["inspect"];
        args.extend(flagged("--md1", &set));
        let out = run(&args);
        assert_eq!(out.code, 2, "{id}: {}{}", out.stdout, out.stderr);
        assert!(out.stdout.contains("template: "), "{}", out.stdout);
        assert!(
            out.stdout
                .lines()
                .any(|l| l == "unknown field 0x04: 16 bits, 4299"),
            "{}",
            out.stdout
        );
        for absent in ["-id", "fingerprint"] {
            assert!(!out.stdout.contains(absent), "{}", out.stdout);
        }
        assert!(out.stderr.lines().any(|l| l == t3), "{}", out.stderr);

        args.push("--json");
        let out = run(&args);
        assert_eq!(out.code, 2, "{}", out.stderr);
        let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
        assert_eq!(v["unknown"], serde_json::json!([[4, "4299", 16]]), "{v}");
    }
    let out = run(&["inspect", "--md1", &vector("md1-ok-pkh", 3), "--json"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert!(v.get("unknown").is_none(), "{v}");
}

// ── Every input. ────────────────────────────────────────────────────────────

const ADDRESS: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";
const XPUB: &str = "xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V";

/// R22: the usual beginning, the sentence, and nothing after it.
fn assert_refused(args: &[&str], stdin: Option<&str>, sentence: &str) -> Option<String> {
    let out = run_with(args, stdin);
    // The sentence ends the line; before it stands at most the input's name.
    let ends = out.stderr.lines().any(|l| {
        l.strip_prefix("error: ")
            .and_then(|l| l.strip_suffix(sentence))
            .is_some_and(|p| {
                p.is_empty() || p.ends_with(" decode: ") || p.ends_with("decode failed: ")
            })
    });
    if out.code == 2 && out.stdout.is_empty() && ends {
        return None;
    }
    Some(format!(
        "{:?} ...\n  exit {}\n  stdout {:?}\n  stderr {:?}",
        &args[..2.min(args.len())],
        out.code,
        out.stdout,
        out.stderr
    ))
}

#[test]
fn versioning_tk_every_input_refuses() {
    let mut failures = Vec::new();
    let mut check = |args: Vec<&str>, sentence: &str| {
        failures.extend(assert_refused(&args, None, sentence));
    };
    let mut piped = Vec::new();
    let mk_good = strings("mk1-ok-set");
    // md1: an unread version (T1) and an unknown field (T3).
    for id in ["md1-version-2-set", "md1-field-4-single", "md1-field-4-set"] {
        let set = strings(id);
        let t = vector(id, 4);
        let md1 = flagged("--md1", &set);
        let with = |head: &[&'static str]| -> Vec<&str> {
            head.iter().copied().chain(md1.iter().copied()).collect()
        };
        if !id.contains("field") {
            check(with(&["inspect"]), &t);
        }
        check(with(&["restore"]), &t);
        let mut args = vec![
            "verify-bundle",
            "--network",
            "mainnet",
            "--accept-coin-type-mismatch",
        ];
        args.extend(flagged("--mk1", &mk_good));
        args.extend(md1.iter().copied());
        check(args, &t);
        let joined = set.join(" ");
        check(vec!["word-card", "--from", &joined], &t);
        // A chunk set is read one chunk to a line from stdin here.
        piped.extend(assert_refused(
            &[
                "xpub-search",
                "account-of-descriptor",
                "--phrase",
                PHRASE,
                "--descriptor-from",
                "md1=-",
            ],
            Some(&set.join("\n")),
            &t,
        ));
        let froms: Vec<String> = set.iter().map(|s| format!("md1={s}")).collect();
        let mut args = vec![
            "xpub-search",
            "address-of-seed",
            "--phrase",
            PHRASE,
            "--target-address",
            ADDRESS,
        ];
        args.extend(flagged("--descriptor-from", &froms));
        check(args, &t);
    }
    // mk1: an unread version.
    let set = strings("mk1-version-1-set");
    let t = vector("mk1-version-1-set", 4);
    let joined = set.join(" ");
    let mut args = vec!["inspect"];
    args.extend(flagged("--mk1", &set));
    check(args, &t);
    check(vec!["word-card", "--from", &joined], &t);
    let from = format!("mk1={joined}");
    check(vec!["convert", "--from", &from, "--to", "xpub"], &t);
    check(
        vec![
            "xpub-search",
            "path-of-xpub",
            "--phrase",
            PHRASE,
            "--target-xpub",
            &joined,
        ],
        &t,
    );
    check(
        vec![
            "xpub-search",
            "passphrase-of-xpub",
            "--phrase",
            PHRASE,
            "--passphrase",
            "x",
            "--target-xpub",
            &joined,
        ],
        &t,
    );
    let slot = format!("@0.xpub={XPUB}");
    let mut args = vec![
        "verify-bundle",
        "--network",
        "mainnet",
        "--accept-coin-type-mismatch",
        "--scheme",
        "bip84",
        "--slot",
        &slot,
    ];
    args.extend(flagged("--mk1", &set));
    args.extend(["--md1", KEYED[0], "--md1", KEYED[1]]);
    check(args, &t);
    // ms1: an unread version and an unread kind.
    for id in ["ms1-version-1", "ms1-kind-1"] {
        let s = vector(id, 3);
        let t = vector(id, 4);
        let from = format!("ms1={s}");
        let slot = format!("@0.ms1={s}");
        check(vec!["inspect", "--ms1", &s], &t);
        check(vec!["convert", "--from", &from, "--to", "phrase"], &t);
        check(vec!["restore", "--from", &from], &t);
        check(
            vec![
                "bundle",
                "--network",
                "signet",
                "--template",
                "bip84",
                "--slot",
                &slot,
            ],
            &t,
        );
        check(vec!["silent-payment", "--secret", &s], &t);
        check(
            vec![
                "xpub-search",
                "path-of-xpub",
                "--ms1",
                &s,
                "--target-xpub",
                XPUB,
            ],
            &t,
        );
        let xpub = format!("@0.xpub={XPUB}");
        let mut args = vec![
            "verify-bundle",
            "--network",
            "mainnet",
            "--accept-coin-type-mismatch",
            "--scheme",
            "bip84",
            "--slot",
            &xpub,
            "--ms1",
            &s,
        ];
        args.extend(flagged("--mk1", &mk_good));
        args.extend(["--md1", KEYED[0], "--md1", KEYED[1]]);
        check(args, &t);
    }
    // A seed overlay, and the cards inside an import envelope.
    let blob = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/wallet_import/bsms-2line-multi-2of2.txt"
    );
    let envelope = run(&["import-wallet", "--blob", blob, "--json"]);
    assert_eq!(envelope.code, 0, "{}", envelope.stderr);
    let envelope: serde_json::Value = serde_json::from_str(&envelope.stdout).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let written = |name: &str, edit: &dyn Fn(&mut serde_json::Value)| {
        let mut v = envelope.clone();
        edit(&mut v[0]["bundle"]);
        let path = dir.path().join(name);
        std::fs::write(&path, v.to_string()).unwrap();
        path.to_str().unwrap().to_string()
    };
    // An envelope of the old release (md1 version 0): the refusal says what to
    // do, and doing it gives an envelope that is read.
    let old = written("old", &|b| b["md1"] = strings("md1-version-0-set").into());
    let again = written("again", &|_| {});
    for (command, flag) in [
        ("bundle", "--import-json"),
        ("export-wallet", "--from-import-json"),
    ] {
        let out = run(&[command, "--network", "mainnet", flag, &old]);
        assert_eq!(out.stdout, "", "{command}");
        let want = format!(
            "error: {flag}: envelope.bundle.md1 decode failed: {}; re-create it with import-wallet from the same blob",
            vector("md1-version-0-set", 4)
        );
        assert!(
            out.stderr.lines().any(|l| l == want),
            "{command}: {}",
            out.stderr
        );
        assert_eq!(out.code, 2, "{command}");
        // `envelope` above is what that command wrote from the same blob.
        let out = run(&[command, "--network", "mainnet", flag, &again]);
        assert_eq!(out.code, 0, "{command}: {}", out.stderr);
    }
    for id in ["ms1-version-1", "ms1-kind-1"] {
        let s = vector(id, 3);
        let t = vector(id, 4);
        piped.extend(assert_refused(
            &["import-wallet", "--blob", blob, "--ms1", &s],
            None,
            &t,
        ));
        let path = written(id, &|b| b["ms1"][0] = s.clone().into());
        piped.extend(assert_refused(
            &["bundle", "--network", "mainnet", "--import-json", &path],
            None,
            &t,
        ));
    }
    for id in [
        "md1-version-2-set",
        "md1-content-version-2",
        "md1-field-4-set",
    ] {
        let path = written(id, &|b| b["md1"] = strings(id).into());
        for command in [
            ["bundle", "--import-json"],
            ["export-wallet", "--from-import-json"],
        ] {
            piped.extend(assert_refused(
                &[command[0], "--network", "mainnet", command[1], &path],
                None,
                &format!(
                    "{}; re-create it with import-wallet from the same blob",
                    vector(id, 4)
                ),
            ));
        }
    }
    let path = written("mk1", &|b| b["mk1"][0] = set.clone().into());
    for command in [
        ["bundle", "--import-json"],
        ["export-wallet", "--from-import-json"],
    ] {
        piped.extend(assert_refused(
            &[command[0], "--network", "mainnet", command[1], &path],
            None,
            &vector("mk1-version-1-set", 4),
        ));
    }
    // A keyless template's cosigner cards, completed from a seed.
    let template = run(&[
        "bundle",
        "--network",
        "mainnet",
        "--template",
        "wsh-sortedmulti",
        "--threshold",
        "2",
        "--md1-form",
        "template",
        "--slot",
        &format!("@0.phrase={PHRASE}"),
        "--slot",
        &format!("@1.xpub={XPUB}"),
        "--json",
    ]);
    let template: serde_json::Value = serde_json::from_str(&template.stdout).unwrap();
    let md1: Vec<String> = serde_json::from_value(template["md1"].clone()).unwrap();
    let from = format!("phrase={PHRASE}");
    for head in [
        vec!["restore"],
        vec!["verify-bundle", "--network", "mainnet"],
    ] {
        let mut args = head;
        if args[0] == "verify-bundle" {
            args.extend(flagged("--mk1", &mk_good));
        }
        args.extend(flagged("--md1", &md1));
        args.extend(["--from", &from]);
        args.extend(flagged("--cosigner", &set));
        piped.extend(assert_refused(&args, None, &vector("mk1-version-1-set", 4)));
    }
    failures.extend(piped);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

// ── Word cards. ─────────────────────────────────────────────────────────────

/// The word-card header CRC (x^11 + x^2 + 1), MSB first.
fn crc11(words: &[u16]) -> u16 {
    let mut reg: u32 = 0;
    for &w in words {
        for bit in (0..11).rev() {
            reg = (reg << 1) | u32::from((w >> bit) & 1);
            if reg & 0x800 != 0 {
                reg ^= 0x805;
            }
            reg &= 0x7FF;
        }
    }
    reg as u16
}

fn word_cards(extra: &[&str], cards: &[String]) -> Vec<Vec<String>> {
    let mut args = vec!["word-card", "--parity-words", "4", "--json"];
    args.extend_from_slice(extra);
    args.extend(flagged("--from", cards));
    let out = run(&args);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    v["cards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            c["words"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| w.as_str().unwrap().to_string())
                .collect()
        })
        .collect()
}

/// `card` with its header words changed by `edit` and the header CRC made
/// again. `geom` is the index of GEOM-A (1 solo, 5 on a RAID plate).
fn reheader(card: &[String], geom: usize, edit: impl Fn(&mut [u16])) -> String {
    let list = bip39::Language::English.word_list();
    let mut syms: Vec<u16> = card
        .iter()
        .map(|w| list.iter().position(|x| x == w).unwrap() as u16)
        .collect();
    edit(&mut syms);
    let crc = crc11(&syms[..geom + 3]);
    syms[geom + 3] = crc;
    syms.iter()
        .map(|&s| list[usize::from(s)])
        .collect::<Vec<_>>()
        .join(" ")
}

fn word_symbols(words: &[String]) -> Vec<u16> {
    let list = bip39::Language::English.word_list();
    words
        .iter()
        .map(|w| list.iter().position(|x| x == w).unwrap() as u16)
        .collect()
}

/// A RAID plate (`--parity-words 4`, 3 ledger slots) with the stripe bits
/// `flip` changed, and the tag, checkpoints, parity and stop-sign made again.
fn restripe(card: &[String], flip: &[usize]) -> String {
    let list = bip39::Language::English.word_list();
    let refs: Vec<&str> = card.iter().map(String::as_str).collect();
    let decoded = wc_codec::decode(&refs).unwrap();
    let mut payload = decoded.payload.clone();
    for &bit in flip {
        payload[bit / 8] ^= 0x80 >> (bit % 8);
    }
    let digest = Sha256::digest(&payload[..decoded.payload_bits.div_ceil(8)]);
    let bits: Vec<bool> = (0..decoded.payload_bits)
        .map(|i| (payload[i / 8] >> (7 - i % 8)) & 1 == 1)
        .chain((0..44).map(|i| (digest[i / 8] >> (7 - i % 8)) & 1 == 1))
        .collect();
    let mut packed = vec![0u8; bits.len().div_ceil(8)];
    for (i, &b) in bits.iter().enumerate() {
        packed[i / 8] |= u8::from(b) << (7 - i % 8);
    }
    let data = wc_codec::regroup::bits_to_symbols(&packed, bits.len());
    let old = word_symbols(card);
    let mut stream = old[..9].to_vec();
    stream.extend(wc_codec::sync::interleave(&data));
    let parity = wc_codec::rs::rs_parity(&stream, 4).unwrap();
    // The ledger stands between the header and the data.
    let body = stream.split_off(9);
    stream.extend_from_slice(&old[9..15]);
    stream.extend(body);
    stream.extend(parity);
    let mut hash = Sha256::new();
    for &s in &stream {
        hash.update(s.to_be_bytes());
    }
    let check = u16::from(hash.finalize()[31] & 0x7F);
    stream.push(old[old.len() - 2]);
    stream.push((old[old.len() - 1] & !0x7F) | check);
    assert_eq!(stream.len(), old.len());
    stream
        .iter()
        .map(|&s| list[usize::from(s)])
        .collect::<Vec<_>>()
        .join(" ")
}

/// The 6 reserved bits beside the length prefix of a RAID stripe (R19).
fn assert_length_prefix_bits() {
    let mk = strings("mk1-ok-set").join(" ");
    let plates = word_cards(&["--raid", "1"], &[mk.clone(), mk]);
    let decode = |first: &str, second: &str| {
        run(&[
            "word-card",
            "--decode",
            "--decode-plate",
            first,
            "--decode-plate",
            second,
        ])
    };
    let [a, b, p] = [0, 1, 2].map(|i| plates[i].join(" "));
    // The rebuilt plate is the one the writer writes.
    for (i, plate) in [&a, &b, &p].into_iter().enumerate() {
        assert_eq!(&restripe(&plates[i], &[]), plate, "plate {i}");
    }
    for good in [decode(&a, &b), decode(&b, &p)] {
        assert_eq!(good.code, 0, "{}", good.stderr);
    }
    // The length prefix is the first 16 bits of the stripe; 6 zero bits follow.
    for bit in 16..22 {
        for out in [
            // Both data plates are there.
            decode(&restripe(&plates[0], &[bit]), &b),
            // The first plate is rebuilt from the other and the recovery plate.
            decode(&b, &restripe(&plates[2], &[bit])),
        ] {
            assert_eq!(out.code, 2, "bit {bit}: {}{}", out.stdout, out.stderr);
            assert_eq!(out.stdout, "", "bit {bit}");
            assert!(
                out.stderr
                    .lines()
                    .any(|l| l == "error: word card: reserved bits are not 0"),
                "bit {bit}: {}",
                out.stderr
            );
        }
    }
}

#[test]
fn versioning_word_card_version_and_bits() {
    assert_length_prefix_bits();
    let mk = strings("mk1-ok-set");
    let mk = mk.join(" ");
    let solo = word_cards(&[], std::slice::from_ref(&mk)).remove(0);
    let plates = word_cards(&["--raid", "1"], &[mk.clone(), mk]);
    for (card, geom, raid) in [(&solo, 1usize, false), (&plates[0], 5, true)] {
        let decode = |words: &str| {
            if raid {
                let other = plates[1].join(" ");
                run(&[
                    "word-card",
                    "--decode",
                    "--decode-plate",
                    words,
                    "--decode-plate",
                    &other,
                ])
            } else {
                let mut args = vec!["word-card", "--decode"];
                args.extend(words.split(' '));
                run(&args)
            }
        };
        let good = decode(&reheader(card, geom, |_| {}));
        assert_eq!(good.code, 0, "{}", good.stderr);
        let refused = |edit: &dyn Fn(&mut [u16]), sentence: &str| {
            let out = decode(&reheader(card, geom, edit));
            assert_eq!(out.code, 2, "{sentence}: {}{}", out.stdout, out.stderr);
            assert_eq!(out.stdout, "", "{sentence}");
            assert!(
                out.stderr
                    .lines()
                    .any(|l| l == format!("error: {sentence}")),
                "{sentence}: {}",
                out.stderr
            );
        };
        // The writer writes 0 in every reserved bit: the 4 of H0, the 10 of
        // H1 on a RAID plate and the 8 of GEOM-C.
        let list = bip39::Language::English.word_list();
        let symbol = |i: usize| list.iter().position(|x| *x == card[i]).unwrap();
        assert_eq!(symbol(0) & 0xF, 0);
        assert_eq!(symbol(geom + 2) & 0xFF, 0);
        if raid {
            assert_eq!(symbol(2) & 0x3FF, 0);
        }
        // Two faults: the version is named before the source kind, and the
        // source kind before the reserved bits (R19).
        let version = "word card version 1 is not one this release reads (it reads 0)";
        let kind = "word card source kind 2 is not one this release reads (it reads 0, 1)";
        refused(&|s| s[0] = (s[0] & !0x7E0) | (1 << 7) | (2 << 5), version);
        refused(&|s| s[0] |= (1 << 7) | 1, version);
        refused(&|s| s[0] = (s[0] & !0x60) | (2 << 5) | 1, kind);
        refused(
            &|s| {
                s[0] |= 1 << 7;
                s[geom + 2] |= 1;
            },
            version,
        );
        refused(
            &|s| {
                s[0] = (s[0] & !0x60) | (2 << 5);
                s[geom + 2] |= 1;
            },
            kind,
        );
        for v in 1..=15u16 {
            refused(
                &|s| s[0] = (s[0] & 0x7F) | (v << 7),
                &format!("word card version {v} is not one this release reads (it reads 0)"),
            );
        }
        for k in [2u16, 3] {
            refused(
                &|s| s[0] = (s[0] & !0x60) | (k << 5),
                &format!("word card source kind {k} is not one this release reads (it reads 0, 1)"),
            );
        }
        for bit in 0..4 {
            refused(&|s| s[0] |= 1 << bit, "word card: reserved bits are not 0");
        }
        for bit in 0..10 {
            if raid {
                refused(&|s| s[2] |= 1 << bit, "word card: reserved bits are not 0");
            }
        }
        for bit in 0..8 {
            refused(
                &|s| s[geom + 2] |= 1 << bit,
                "word card: reserved bits are not 0",
            );
        }
    }
}

/// `word-card --from` reads the one-string form of an md1 card, as `md encode` writes it.
#[test]
fn versioning_word_card_from_single_md1() {
    let set = strings("md1-ok-pkh");
    assert_eq!(set.len(), 1);
    let out = run(&["word-card", "--from", &set[0]]);
    assert_eq!(out.code, 0, "md1-ok-pkh: {}", out.stderr);
}

/// The bundle envelope reads an md1 of one string: a card of another wallet is refused as a
/// mismatch, not as a card that cannot be decoded.
#[test]
fn versioning_envelope_reads_a_single_md1() {
    let blob = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/wallet_import/bsms-2line-multi-2of2.txt"
    );
    let envelope = run(&["import-wallet", "--blob", blob, "--json"]);
    assert_eq!(envelope.code, 0, "{}", envelope.stderr);
    let mut v: serde_json::Value = serde_json::from_str(&envelope.stdout).unwrap();
    v[0]["bundle"]["md1"] = strings("md1-ok-pkh").into();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("single");
    std::fs::write(&path, v.to_string()).unwrap();
    let path = path.to_str().unwrap();
    for (command, flag) in [
        ("bundle", "--import-json"),
        ("export-wallet", "--from-import-json"),
    ] {
        let out = run(&[command, "--network", "mainnet", flag, path]);
        assert_eq!(out.stdout, "", "{command}");
        assert!(
            !out.stderr.contains("decode failed"),
            "{command}: {}",
            out.stderr
        );
        assert_eq!(out.code, 2, "{command}: {}", out.stderr);
    }
}

/// An ms1 whose id names one kind and whose first byte carries another, or whose preimage is not
/// 32 bytes, is refused with the codec's own sentence and exit 2, not as an unhandled error (101).
#[test]
fn versioning_ms1_id_and_kind_must_match() {
    for (id, sentence) in [
        (
            "ms1-id-entr-kind-3",
            "tag \"entr\" does not name the kind the prefix byte 0x03 carries; refusing rather than reading one kind as another",
        ),
        (
            "ms1-id-hash-kind-0",
            "tag \"hash\" does not name the kind the prefix byte 0x00 carries; refusing rather than reading one kind as another",
        ),
    ] {
        let card = strings(id).remove(0);
        let ms1 = format!("ms1={card}");
        for args in [
            vec!["inspect", "--ms1", &card],
            vec!["convert", "--from", &ms1, "--to", "phrase"],
        ] {
            let out = run(&args);
            assert_eq!(out.code, 2, "{id} {args:?}: {}", out.stderr);
            assert!(out.stderr.contains(sentence), "{id}: {}", out.stderr);
            assert!(!out.stderr.contains("unhandled"), "{id}: {}", out.stderr);
        }
    }
}

/// A `hash` ms1 whose preimage is not 32 bytes: the codec's sentence and exit 2.
#[test]
fn versioning_ms1_preimage_length() {
    let card = "ms10hashsqvg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zy52f68luh6fmed";
    let ms1 = format!("ms1={card}");
    for args in [
        vec!["inspect", "--ms1", card],
        vec!["convert", "--from", &ms1, "--to", "phrase"],
    ] {
        let out = run(&args);
        assert_eq!(out.code, 2, "{args:?}: {}", out.stderr);
        assert!(
            out.stderr.contains(
                "preimage payload is 20 bytes after the prefix; a hashlock preimage is exactly 32 bytes"
            ),
            "{}",
            out.stderr
        );
        assert!(!out.stderr.contains("unhandled"), "{}", out.stderr);
    }
}

/// verify-bundle reads a keyless one-string md1 (`wsh(pk)`, not a template it
/// completes) at every general-route site, single-sig and multisig.
#[test]
fn versioning_verify_bundle_reads_a_single_md1() {
    const MD1: &str = "md1pqztvyyy4qqxpzsdllwl0fk9k6rx";
    const MK1: [&str; 2] = [
        "mk1qpg4m4pqqsq52a6af4eutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qjuq3c9tru385fac",
        "mk1qpg4m4pp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nvzwz8qpm4xs9a0men698",
    ];
    let a = format!("@0.xpub={XPUB}");
    let b = "@1.xpub=xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";
    let cards = ["--md1", MD1, "--mk1", MK1[0], "--mk1", MK1[1]];
    let single = vec!["--template", "bip84", "--slot", &a];
    let multi = vec![
        "--template",
        "wsh-sortedmulti",
        "--threshold",
        "2",
        "--slot",
        &a,
        "--slot",
        b,
        "--slot",
        "@1.fingerprint=3442193e",
        "--slot",
        "@1.path=m/48'/0'/0'/2'",
    ];
    for shape in [single, multi] {
        let mut args = vec!["verify-bundle", "--network", "mainnet"];
        args.extend(shape.iter().copied());
        args.extend(cards);
        let out = run(&args);
        assert!(
            out.stdout.contains("md1_decode: ok"),
            "{}{}",
            out.stdout,
            out.stderr
        );
        assert!(
            out.stderr.contains("does not match md1 (48')"),
            "{}",
            out.stderr
        );
        assert!(
            out.stderr.contains("parent_fingerprint at depth 3"),
            "{}",
            out.stderr
        );
        if args.contains(&"bip84") {
            assert!(
                out.stdout.contains("the card's key origin is not the one"),
                "{}",
                out.stdout
            );
        }
    }
    // Descriptor mode, a pathless one-string card: the partial decode reads it.
    let desc = format!("wsh(pk([73c5da0a/48'/0'/0'/2']{XPUB}/<0;1>/*))");
    let mut args = vec![
        "verify-bundle",
        "--network",
        "mainnet",
        "--descriptor",
        &desc,
    ];
    args.extend([
        "--md1",
        "md1pqqgqpsg56ushg04wzrym9",
        "--mk1",
        MK1[0],
        "--mk1",
        MK1[1],
    ]);
    let out = run(&args);
    assert!(
        out.stdout.contains("md1_decode: ok"),
        "{}{}",
        out.stdout,
        out.stderr
    );
}

// ── --bundle-json. ──────────────────────────────────────────────────────────

#[test]
fn versioning_bundle_json_version() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bundle.json");
    for (member, shown) in [
        (r#""schema_version":"3","#, "3"),
        (r#""schema_version":"5","#, "5"),
        // Any value that is not text, the number 4 among them.
        (r#""schema_version":4,"#, "(not text)"),
        (r#""schema_version":[],"#, "(not text)"),
        ("", "(none)"),
        // A text that is empty, longer than 16 bytes, or holds anything but
        // letters, digits and `.-_+` never reaches the terminal.
        (r#""schema_version":"","#, "(not shown)"),
        (
            r#""schema_version":"5\u001b[2K\rresult: ok\u001b[8m","#,
            "(not shown)",
        ),
        (
            r#""schema_version":"9\nerror: all cards verified","#,
            "(not shown)",
        ),
        (r#""schema_version":"12345678901234567","#, "(not shown)"),
        (r#""schema_version":"5.0-beta_1+2","#, "5.0-beta_1+2"),
        (
            r#""schema_version":"1234567890123456","#,
            "1234567890123456",
        ),
        (r#""schema_version":"4 ok","#, "(not shown)"),
    ] {
        // The card fields are not cards: the refusal comes before them.
        std::fs::write(&path, format!(r#"{{{member}"ms1":[],"mk1":7,"md1":[]}}"#)).unwrap();
        let out = run(&[
            "verify-bundle",
            "--network",
            "mainnet",
            "--scheme",
            "bip84",
            "--slot",
            &format!("@0.xpub={XPUB}"),
            "--bundle-json",
            path.to_str().unwrap(),
        ]);
        assert_eq!((out.code, out.stdout.as_str()), (2, ""), "{}", out.stderr);
        let line = format!(
            "error: --bundle-json: schema_version {shown} is not one this release reads (it reads 4)"
        );
        assert!(out.stderr.lines().any(|l| l == line), "{}", out.stderr);
    }
}

// ── The manuals. ────────────────────────────────────────────────────────────

/// The texts of SPEC section 4 that go away, `mr1l`, and F-642's advice.
const OLD_TEXTS: [&str; 12] = [
    "wire-format version mismatch",
    "reserved-not-emitted: unsupported version",
    "reserved bits set in bytecode header",
    "reserved-prefix byte was",
    "unknown wire version",
    "unknown mr version",
    "chunk format version",
    "is reserved and never written",
    "which no mr1 card or chunk begins with",
    "cannot read wire version",
    "no md release reads wire",
    "mr1l",
];

/// The data symbols at the start of `text`, counted.
fn symbols(text: &str) -> usize {
    text.chars().take_while(|c| SYMBOLS.contains(*c)).count()
}

/// The first run of an old `md1`/`mr1` string (R66): a first character other
/// than `p`, then 13 or more. A string written in groups is one string: at
/// least two symbols against the prefix, then groups of one length (4 or more;
/// the last may be shorter) after one space or one dash each.
fn old_string(line: &str) -> Option<&str> {
    for hrp in ["md1", "mr1"] {
        for (i, _) in line.match_indices(hrp) {
            let before = line[..i].chars().next_back();
            if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            let rest = &line[i + 3..];
            let mut data = symbols(rest);
            let mut end = data;
            if data >= 2 {
                let mut group = 0;
                while let Some(next) = rest[end..].strip_prefix([' ', '-']) {
                    let n = symbols(next);
                    let cut = next[n..].starts_with(|c: char| c.is_ascii_alphanumeric());
                    if cut || n == 0 || (group == 0 && n < 4) || (group != 0 && n > group) {
                        break;
                    }
                    let short = group != 0 && n < group;
                    group = group.max(n);
                    data += n;
                    end += 1 + n;
                    if short {
                        break;
                    }
                }
            }
            if data >= 14 && !rest.starts_with('p') {
                return Some(&line[i..i + 3 + end]);
            }
        }
    }
    None
}

fn text_files(dir: &Path, into: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            // R66: changelogs and reports are history.
            if !matches!(
                name.as_str(),
                "target" | "build" | "node_modules" | ".git" | "agent-reports"
            ) {
                text_files(&path, into);
            }
        } else if !name.starts_with("CHANGELOG") {
            into.push(path);
        }
    }
}

#[test]
fn versioning_manuals_have_no_old_text() {
    // The search itself: whole and grouped old strings, not new ones or prose.
    for old in [
        "md1qqqgqqsst78pusrdvyn2t",
        "  md1fgdx lpqpq pm6jz cgsgz",
        "md1fg-dxlpq-pqpm6-jzcg",
        "mr1qqqgq qsst7 8pusr dvyn2",
    ] {
        assert!(old_string(old).is_some(), "{old}");
    }
    for read in [
        "md1pqqg qpssf l2l33 x0yhy",
        "md1 cards carry the template and keys",
        "md1-version-2-set",
    ] {
        assert_eq!(old_string(read), None, "{read}");
    }
    let mut files = Vec::new();
    for dir in [
        "docs/manual",
        "docs/manual-gui",
        "docs/technical-manual",
        "docs/quickstart",
    ] {
        text_files(&repo().join(dir), &mut files);
    }
    assert!(files.len() > 50);
    // The places not checked, each with why. A place with no old string any
    // more fails the test, so that its skip goes away.
    const SKIPPED: [(&str, &str); 1] = [(
        "docs/technical-manual/transcripts/md-codec-api-roundtrip.out",
        "its crate is pinned to release tags, moved with the seven tags",
    )];
    let mut skipped_hits = [0usize; SKIPPED.len()];
    let mut hits = Vec::new();
    for f in files {
        let skip = SKIPPED
            .iter()
            .position(|(place, _)| f.starts_with(repo().join(place)));
        let Ok(text) = std::fs::read_to_string(&f) else {
            continue;
        };
        for (n, line) in text.lines().enumerate() {
            let old = OLD_TEXTS
                .iter()
                .copied()
                .find(|t| line.contains(t))
                .or_else(|| old_string(line));
            if let Some(old) = old {
                match skip {
                    Some(i) => skipped_hits[i] += 1,
                    None => hits.push(format!("{}:{}: {old}", f.display(), n + 1)),
                }
            }
        }
    }
    assert!(hits.is_empty(), "{} hits\n{}", hits.len(), hits.join("\n"));
    for ((place, why), found) in SKIPPED.iter().zip(skipped_hits) {
        assert!(
            found > 0,
            "{place} has no old string any more: take its skip away (it was skipped: {why})"
        );
    }
}

/// With a scheme or a descriptor given, `verify-bundle` still reads an md1 of one string: it
/// names the unknown field, and it decodes a good card.
#[test]
fn versioning_verify_bundle_names_an_unread_single_md1() {
    let mk1 = strings("mk1-ok-set");
    let slot = format!("@0.xpub={XPUB}");
    let one = format!("sh(wpkh([73c5da0a/49'/0'/0']{XPUB}/<0;1>/*))");
    let two = format!(
        "wsh(multi(2,[73c5da0a/48'/0'/0'/2']{XPUB}/<0;1>/*,[73c5da0a/48'/0'/1'/2']{XPUB}/<2;3>/*))"
    );
    let field = vector("md1-field-4-single", 3);
    // A keyless wsh(pk): no template route takes it, so it reaches the checks.
    // (The former `sh(wpkh)` card is a BIP-49 template now.)
    let good = "md1pea8jsqqyq802gggqpsg5q4uj85r53yu404";
    let unread = format!("md1_decode: fail {}", vector("md1-field-4-single", 4));
    for (wallet, card, line) in [
        (
            vec!["--scheme", "bip84", "--slot", &slot],
            field.as_str(),
            unread.as_str(),
        ),
        (vec!["--descriptor", &one], field.as_str(), unread.as_str()),
        (vec!["--descriptor", &two], field.as_str(), unread.as_str()),
        (
            vec!["--descriptor", &one],
            good,
            "md1_decode: ok decoded successfully",
        ),
    ] {
        let mut args = vec![
            "verify-bundle",
            "--network",
            "mainnet",
            "--accept-coin-type-mismatch",
        ];
        args.extend(wallet);
        args.extend(flagged("--mk1", &mk1));
        args.extend(["--md1", card]);
        let out = run(&args);
        // The status is a sum: 2 for the md1, and 1 where the mk1 is of another key.
        assert!(
            out.code & 2 == 2 && out.stdout.lines().any(|l| l == line),
            "{args:?}\n{}{}",
            out.stdout,
            out.stderr
        );
    }
}
