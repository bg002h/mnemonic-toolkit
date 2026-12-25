//! The version rule for `mt1` as `mt` shows it (`SPEC_versioning_v0_1`, R16,
//! R26-R31, R59). Every string comes from the shared vector file.

use assert_cmd::Command;
use mt_codec::string_layer::pipeline;

mod common;
use common::exit::{INVALID, REPAIRED, UNVERIFIED};

const VECTORS: &str = include_str!("../../../testdata/version-rule.tsv");

const DAMAGED: &str = "could not be read: more than 4 characters differ from what was engraved";

struct Row {
    id: &'static str,
    result: &'static str,
    strings: Vec<String>,
    sentence: &'static str,
    corrected: &'static str,
}

fn rows() -> Vec<Row> {
    VECTORS
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let mut f = l.split('\t');
            let id = f.next()?;
            if f.next()? != "mt1" {
                return None;
            }
            Some(Row {
                id,
                result: f.next()?,
                strings: f.next()?.split(',').map(str::to_string).collect(),
                sentence: f.next().unwrap_or(""),
                corrected: f.next().unwrap_or(""),
            })
        })
        .collect()
}

fn row(id: &str) -> Row {
    rows().into_iter().find(|r| r.id == id).unwrap()
}

/// `mt <verb>`, offline, with the strings on stdin: (code, stdout, stderr).
fn mt(verb: &str, strings: &[String]) -> (Option<i32>, String, String) {
    let o = Command::cargo_bin("mt")
        .unwrap()
        .env("PATH", "/nonexistent")
        .arg(verb)
        .write_stdin(strings.join("\n") + "\n")
        .output()
        .unwrap();
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

/// One character of the data part changed, at whole-string position `at`.
fn damage(s: &str, at: &[usize]) -> String {
    const ALPHABET: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    let mut c: Vec<char> = s.chars().collect();
    for &p in at {
        let cur = ALPHABET.find(c[p]).unwrap();
        c[p] = ALPHABET.as_bytes()[(cur + 7) % 32] as char;
    }
    c.into_iter().collect()
}

/// The refusal's header line must END with the sentence: the program's usual
/// beginning and nothing after it (R22).
fn refused(verb: &str, strings: &[String], sentence: &str) -> Result<(), String> {
    let (code, out, err) = mt(verb, strings);
    if code == Some(INVALID)
        && out.is_empty()
        && err
            .lines()
            .any(|l| l.starts_with("mt ") && l.ends_with(sentence))
    {
        Ok(())
    } else {
        Err(format!("mt {verb}: {code:?}: {}", err.trim()))
    }
}

fn check(r: &Row) -> Result<(), String> {
    match r.result {
        "ok" => {
            pipeline::decode(&r.strings).map_err(|e| e.to_string())?;
            let (code, _, err) = mt("decode", &r.strings);
            (code == Some(0)).then_some(()).ok_or(err)
        }
        "version" => {
            let text = pipeline::decode(&r.strings)
                .err()
                .map(|e| e.to_string())
                .unwrap_or_default();
            if text != r.sentence {
                return Err(format!("codec: {text}"));
            }
            refused("decode", &r.strings, r.sentence)
        }
        "repair" => {
            refused("decode", &r.strings, r.sentence)?;
            let (code, out, err) = mt("repair", &r.strings);
            let line = format!("mt repair: corrected, but {}", r.sentence);
            if code != Some(REPAIRED | UNVERIFIED | INVALID)
                || out != format!("{}\n", r.corrected)
                || err.lines().filter(|l| *l == line).count() != 1
            {
                return Err(format!("mt repair: {code:?}: {out}{}", err.trim()));
            }
            refused("decode", &[r.corrected.to_string()], r.sentence)
        }
        other => Err(format!("unknown result {other}")),
    }
}

#[test]
fn versioning_mt_vectors() {
    let rows = rows();
    assert_eq!(rows.len(), 65);
    let wrong: Vec<String> = rows
        .iter()
        .filter_map(|r| check(r).err().map(|e| format!("{}: {e}", r.id)))
        .collect();
    assert!(
        wrong.is_empty(),
        "{} wrong\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn versioning_mt_true_damage_text_stays() {
    // Five wrong characters: no checksum can be made to hold, whatever the
    // version on the string.
    for id in ["mt1-ok-set", "mt1-version-2-set"] {
        let first = row(id).strings[0].clone();
        let damaged = damage(&first, &[20, 30, 40, 50, 60]);
        for verb in ["decode", "repair"] {
            let (code, out, err) = mt(verb, std::slice::from_ref(&damaged));
            assert_eq!(code, Some(INVALID), "{id} {verb}: {err}");
            assert!(out.is_empty(), "{id} {verb}");
            assert!(
                err.contains(&format!("string 1 {DAMAGED}")),
                "{id} {verb}: {err}"
            );
        }
    }
}

#[test]
fn versioning_repair_unread_set() {
    let r = row("mt1-version-2-set");
    let mut damaged = r.strings.clone();
    damaged[0] = damage(&damaged[0], &[40]);
    damaged[2] = damage(&damaged[2], &[40, 50]);
    let (code, out, err) = mt("repair", &damaged);
    // R29: no header is read, so a string is named by its place in the input.
    let report: Vec<&str> = err
        .lines()
        .filter(|l| l.contains("of the input was corrected"))
        .collect();
    assert_eq!(
        report,
        [
            "  String 1 of the input was corrected (1 symbol).",
            "  String 3 of the input was corrected (2 symbols).",
        ],
        "{err}"
    );
    assert_eq!(code, Some(REPAIRED | UNVERIFIED | INVALID), "{err}");
    assert_eq!(out, r.strings.join("\n") + "\n");
    let t6: Vec<&str> = err
        .lines()
        .filter(|l| l.contains("corrected, but"))
        .collect();
    assert_eq!(
        t6,
        ["mt repair: corrected, but mt1 version 2 is not one this release reads (it reads 1)"],
        "{err}"
    );
}

const BECH32: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";

/// One payload symbol changed and the checksum made again: what a wrong
/// correction leaves behind.
fn miscorrected(s: &str, symbol: usize) -> String {
    let mut data: Vec<u8> = s[3..s.len() - 13]
        .chars()
        .map(|c| BECH32.find(c).unwrap() as u8)
        .collect();
    data[symbol] ^= 1;
    mt_codec::string_layer::bch::encode_5bit_to_string(&data).unwrap()
}

/// R29: one unread string in the batch does not turn off the check of the
/// read set beside it.
#[test]
fn versioning_repair_complete_group_still_checked() {
    let good = row("mt1-ok-set").strings;
    let unread = row("mt1-version-2-set").strings[0].clone();
    let damaged_unread = damage(&unread, &[40]);
    let refused_code = Some(INVALID);

    let mut bad = good.clone();
    bad[1] = damage(&miscorrected(&good[1], 40), &[60]);
    let (code, out, alone) = mt("repair", &bad);
    assert_eq!((code, out.as_str()), (refused_code, ""), "{alone}");
    bad.push(damaged_unread.clone());
    let (code, out, err) = mt("repair", &bad);
    assert_eq!((code, out.as_str()), (refused_code, ""), "{err}");
    assert_eq!(err, alone);

    let mut typed = good.clone();
    typed[1] = damage(&good[1], &[60]);
    typed.push(damaged_unread);
    let (code, out, err) = mt("repair", &typed);
    assert_eq!(code, Some(REPAIRED | UNVERIFIED | INVALID), "{err}");
    let mut corrected = good.clone();
    corrected.push(unread);
    assert_eq!(out, corrected.join("\n") + "\n");
    assert_eq!(
        err.lines().filter(|l| l.contains("corrected, but")).count(),
        1,
        "{err}"
    );
}

/// A refusal of the read set names a string by its place in the whole input,
/// also when an unread string comes before it.
#[test]
fn mt_repair_names_the_input_place_after_an_unread_string() {
    let good = row("mt1-ok-set").strings;
    let unread = damage(&row("mt1-version-2-set").strings[0], &[40]);
    // The last symbol before the checksum of the last chunk holds padding bits.
    let mut set = good.clone();
    let last = set.len() - 1;
    set[last] = miscorrected(&good[last], good[last].len() - 3 - 13 - 1);
    let mut batch = vec![unread];
    batch.extend(set);
    let (code, out, err) = mt("repair", &batch);
    assert_eq!((code, out.as_str()), (Some(INVALID), ""), "{err}");
    assert!(err.contains("padding"), "{err}");
    assert!(err.contains(&format!("string {}", batch.len())), "{err}");
}

/// R31: a mistyped character that no string holds is put right before the
/// version is read, so the version is named.
#[test]
fn mt_names_the_version_of_a_mistyped_unread_string() {
    let s = row("mt1-version-2-set").strings[0].clone();
    let (at, typed) = s
        .char_indices()
        .skip(4)
        .find_map(|(i, c)| match c {
            '0' => Some((i, "o")),
            'l' => Some((i, "1")),
            '6' | '8' => Some((i, "b")),
            _ => None,
        })
        .unwrap();
    let mut mistyped = s.clone();
    mistyped.replace_range(at..=at, typed);
    refused(
        "decode",
        &[mistyped],
        "mt1 version 2 is not one this release reads (it reads 1)",
    )
    .unwrap();
}

/// R22: nothing comes after the sentence, on any line.
#[test]
fn mt_unread_version_refusal_has_nothing_after_it() {
    let r = row("mt1-version-2-set");
    let (code, out, err) = mt("decode", &r.strings);
    assert_eq!((code, out.as_str()), (Some(INVALID), ""), "{err}");
    assert!(
        err.trim_end()
            .ends_with("mt1 version 2 is not one this release reads (it reads 1)"),
        "{err}"
    );
}

/// A string that needed no correction: the plain refusal (R28). No plan row.
#[test]
fn mt_repair_of_a_clean_unread_set_is_a_plain_refusal() {
    let r = row("mt1-version-2-set");
    refused(
        "repair",
        &r.strings,
        "mt1 version 2 is not one this release reads (it reads 1)",
    )
    .unwrap();
}

/// R29: a wrong correction can change a chunk's own header so that it no
/// longer reads as a chunk, or leave a short set; beside an unread string the
/// read strings end as they do alone.
#[test]
fn mt_repair_checks_a_read_set_as_it_does_alone() {
    let good = row("mt1-ok-set").strings;
    let unread = damage(&row("mt1-version-2-set").strings[0], &[40]);
    let change = |s: &str, symbol: usize, bits: u8| {
        let mut data: Vec<u8> = s[3..s.len() - 13]
            .chars()
            .map(|c| BECH32.find(c).unwrap() as u8)
            .collect();
        data[symbol] ^= bits;
        mt_codec::string_layer::bch::encode_5bit_to_string(&data).unwrap()
    };
    // An index at or beyond the count: no chunk header reads.
    let mut beyond = good.clone();
    beyond[1] = damage(&change(&good[1], 7, 5), &[60]);
    // A set short of one chunk whose last string has non-zero padding bits.
    let mut short = good.clone();
    let last = short.len() - 1;
    short[last] = change(&good[last], good[last].len() - 3 - 13 - 1, 1);
    short.remove(0);
    for set in [beyond, short] {
        let (code, out, alone) = mt("repair", &set);
        assert_eq!((code, out.as_str()), (Some(INVALID), ""), "{alone}");
        let mut batch = set.clone();
        batch.push(unread.clone());
        let (code, out, err) = mt("repair", &batch);
        assert_eq!((code, out.as_str()), (Some(INVALID), ""), "{err}");
    }
}

#[test]
fn unread_version_reports_elision_skipped() {
    let r = row("mt1-version-2-set");
    let mut damaged = r.strings.clone();
    damaged[0] = damage(&damaged[0], &[40]);
    let o = Command::cargo_bin("mt")
        .unwrap()
        .args(["repair", "--elide-prefix"])
        .write_stdin(damaged.join("\n") + "\n")
        .output()
        .unwrap();
    assert_eq!(o.stdout, (r.strings.join("\n") + "\n").as_bytes());
    let err = String::from_utf8(o.stderr).unwrap();
    assert!(
        err.contains("mt: repair: --elide-prefix was not applied; every string is printed in full"),
        "{err}"
    );
}
