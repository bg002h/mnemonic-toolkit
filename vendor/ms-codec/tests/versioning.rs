//! SPEC_versioning_v0_1: the version of an `ms1` card (R2, R13, R69).

use ms_codec::{correct_checksum, decode, encode, Error, Payload, Tag};
use sha2::{Digest, Sha256};

const VECTORS: &str = include_str!("../../../testdata/version-rule.tsv");

struct Row {
    id: &'static str,
    format: &'static str,
    result: &'static str,
    strings: &'static str,
    sentence: &'static str,
    corrected: &'static str,
}

fn rows() -> Vec<Row> {
    VECTORS
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let mut f = l.split('\t');
            let mut next = || f.next().unwrap_or("");
            Row {
                id: next(),
                format: next(),
                result: next(),
                strings: next(),
                sentence: next(),
                corrected: next(),
            }
        })
        .collect()
}

#[test]
fn versioning_vector_file_is_the_pinned_one() {
    // The pinned digest of the shared file (R58).
    assert_eq!(
        Sha256::digest(VECTORS.as_bytes()).as_slice(),
        unhex("0830e6a6f93930ac661bfc46ba0cff49c79c06d3f3ad9f937d83aa4ca3879fed")
    );
    for (format, count) in [
        ("md1", 122),
        ("mr1", 114),
        ("mk1", 109),
        ("mt1", 65),
        ("ms1", 57),
    ] {
        let n = rows().iter().filter(|r| r.format == format).count();
        assert_eq!(n, count, "{format}");
    }
}

#[test]
fn versioning_ms_vectors() {
    let mut ran = 0;
    let mut wrong = Vec::new();
    for r in rows().iter().filter(|r| r.format == "ms1") {
        ran += 1;
        let got = decode(r.strings);
        let right = match r.result {
            "ok" => got.is_ok(),
            "version" | "kind" => {
                matches!(&got, Err(e) if e.to_string() == r.sentence)
            }
            // Corrected first, then refused (T6 is the program's).
            "repair" => {
                got.is_err()
                    && matches!(correct_checksum(r.strings), Ok((s, _)) if s == r.corrected)
                    && matches!(decode(r.corrected), Err(e) if e.to_string() == r.sentence)
            }
            "any" => got.is_err(),
            other => panic!("{}: unhandled result {other}", r.id),
        };
        if !right {
            wrong.push(format!("{}: {:?}", r.id, got.map(|_| "decoded")));
        }
    }
    assert_eq!(ran, 57);
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// Every `ms1` vector of the repository is written byte for byte as before (guard).
#[test]
fn versioning_ms_strings_unchanged() {
    let v01: serde_json::Value = serde_json::from_str(include_str!("vectors/v0.1.json")).unwrap();
    let v01 = v01.as_array().unwrap();
    assert!(!v01.is_empty());
    for v in v01 {
        let entropy = unhex(v["entropy_hex"].as_str().unwrap());
        let s = encode(Tag::ENTR, &Payload::Entr(entropy)).unwrap();
        assert_eq!(s, v["ms1"].as_str().unwrap());
    }
    let hashlock: serde_json::Value =
        serde_json::from_str(include_str!("vectors/hashlock-v0.8.json")).unwrap();
    let kinds = hashlock["kind"].as_array().unwrap();
    assert!(!kinds.is_empty());
    let mut preimages = 0;
    for v in kinds {
        let (Some(x), Some(ms1)) = (v["preimage_hex"].as_str(), v["ms1"].as_str()) else {
            continue;
        };
        let x: [u8; 32] = unhex(x).try_into().unwrap();
        let s = encode(Tag::HASH, &Payload::Preimage(zeroize::Zeroizing::new(x))).unwrap();
        assert_eq!(s, ms1);
        preimages += 1;
    }
    assert!(preimages > 0);
    // The three `ok` rows of the shared file, decoded and written again.
    let ok: Vec<_> = rows()
        .into_iter()
        .filter(|r| r.format == "ms1" && r.result == "ok")
        .collect();
    assert_eq!(ok.len(), 3);
    for r in ok {
        let (tag, payload) = decode(r.strings).map_err(|e: Error| e).unwrap();
        assert_eq!(encode(tag, &payload).unwrap(), r.strings, "{}", r.id);
    }
}
