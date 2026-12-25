//! SPEC_versioning v0.1, the md rows of the plan that are read from files: the
//! shared vector file, the vendored test wallets and the old cards.

use bitcoin::hashes::{Hash, sha256};
use md_codec::chunk::{correct_chunks, decode_with_correction, reassemble, split};
use md_codec::encode::{Descriptor, encode_md1_string};
use md_codec::{compute_wallet_descriptor_template_id, decode_md1_string};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

/// SPEC_versioning v0.1 section 9.
const VECTORS_SHA256: &str = "0830e6a6f93930ac661bfc46ba0cff49c79c06d3f3ad9f937d83aa4ca3879fed";

fn path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel)
}

fn read(rel: &str) -> String {
    fs::read_to_string(path(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn read_card(strings: &[&str]) -> Result<Descriptor, md_codec::Error> {
    match strings {
        [one] => decode_md1_string(one),
        set => reassemble(set),
    }
}

/// The test wallets: name and card strings of every vendored vector.
fn wallets() -> Vec<(String, Vec<String>)> {
    let mut out: Vec<_> = fs::read_dir(path("tests/vectors"))
        .unwrap()
        .filter_map(|e| {
            let name = e.unwrap().file_name().into_string().unwrap();
            let stem = name.strip_suffix(".phrase.txt")?.to_string();
            let strings = read(&format!("tests/vectors/{name}"))
                .lines()
                .filter(|l| l.starts_with("md1"))
                .map(str::to_string)
                .collect();
            Some((stem, strings))
        })
        .collect();
    out.sort();
    out
}

fn descriptor_of(name: &str, strings: &[String]) -> Descriptor {
    let refs: Vec<&str> = strings.iter().map(String::as_str).collect();
    read_card(&refs).unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[test]
fn versioning_vector_file_is_the_pinned_one() {
    let text = read("../../testdata/version-rule.tsv");
    let digest = sha256::Hash::hash(text.as_bytes()).to_string();
    assert_eq!(digest, VECTORS_SHA256);
    let mut counts = BTreeMap::new();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        if let Some(format) = line.split('\t').nth(1) {
            *counts.entry(format).or_insert(0) += 1;
        }
    }
    let want = BTreeMap::from([
        ("md1", 122),
        ("mr1", 114),
        ("mk1", 109),
        ("mt1", 65),
        ("ms1", 57),
    ]);
    assert_eq!(counts, want);
}

#[test]
fn versioning_md_vectors() {
    let text = read("../../testdata/version-rule.tsv");
    let mut rows = 0;
    let mut wrong = Vec::new();
    for line in text.lines() {
        let c: Vec<&str> = line.split('\t').collect();
        if c.len() < 4 || c[1] != "md1" {
            continue;
        }
        rows += 1;
        let (id, result, sentence) = (c[0], c[2], c.get(4).copied().unwrap_or(""));
        let strings: Vec<&str> = c[3].split(',').collect();
        let got = read_card(&strings).map(|_| ()).map_err(|e| e.to_string());
        let ok = match result {
            "ok" => got.is_ok(),
            "version" | "mismatch" | "field" | "kind" | "reserved" => {
                got == Err(sentence.to_string())
            }
            "repair" => {
                let fixed = correct_chunks(&strings).map(|(s, _)| s);
                let refused = decode_with_correction(&strings)
                    .map(|_| ())
                    .map_err(|e| e.to_string());
                got.is_err()
                    && fixed.as_ref().ok().map(|s| s.join(",")) == Some(c[5].to_string())
                    && refused == Err(sentence.to_string())
            }
            "any" => got.is_err(),
            other => panic!("{id}: unknown result {other}"),
        };
        if !ok {
            wrong.push(format!("{id}: {got:?}"));
        }
    }
    assert_eq!(rows, 122);
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn versioning_md_first_character_is_the_version() {
    let mut wrong = Vec::new();
    let all = wallets();
    assert_eq!(all.len(), 68);
    for (name, strings) in &all {
        let d = descriptor_of(name, strings);
        let mut made = vec![encode_md1_string(&d).ok()];
        made.extend(split(&d).unwrap().into_iter().map(Some));
        // A card too long for one string has only its chunked form.
        for s in made.into_iter().flatten() {
            if !s.starts_with("md1p") {
                wrong.push(format!("{name}: {}", &s[..6]));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn versioning_md_template_ids_change_for_unspendable_only() {
    let old: BTreeMap<String, String> = read("tests/golden/template_ids_before_version_1.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let (name, id) = l.split_once(' ').unwrap();
            (name.to_string(), id.to_string())
        })
        .collect();
    let (mut equal, mut differ) = (0, Vec::new());
    for (name, strings) in wallets() {
        let d = descriptor_of(&name, &strings);
        let id = compute_wallet_descriptor_template_id(&d).unwrap();
        let id = id.as_bytes().iter().fold(String::new(), |mut s, b| {
            use std::fmt::Write;
            write!(s, "{b:02x}").unwrap();
            s
        });
        if old[&name] == id {
            equal += 1;
        } else {
            differ.push(name);
        }
    }
    assert_eq!((equal, differ.len()), (58, 10), "differ: {differ:?}");
    for name in &differ {
        let template = read(&format!("tests/vectors/{name}.template"));
        assert!(template.starts_with("tr("), "{name}: {template}");
    }
}

#[test]
fn versioning_md_old_cards_refused() {
    let text = read("../../testdata/old-md1.txt");
    let lines: Vec<Vec<&str>> = text.lines().map(|l| l.split(' ').collect()).collect();
    assert_eq!(lines.len(), 64);
    assert_eq!(lines.iter().map(Vec::len).sum::<usize>(), 328);
    for (i, set) in lines.iter().enumerate() {
        let symbol = set[0].as_bytes()[3];
        let expected = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l"
            .iter()
            .position(|&s| s == symbol)
            .unwrap() as u8;
        assert!(
            matches!(read_card(set), Err(md_codec::Error::WireVersionMismatch { got }) if got == expected),
            "fixture line {} must be refused for its version {expected}",
            i + 1
        );
    }
}
