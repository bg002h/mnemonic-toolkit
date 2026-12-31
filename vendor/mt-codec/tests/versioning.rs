//! The shared version-rule vector file (`SPEC_versioning_v0_1`, R58 and R59).

use sha2::{Digest, Sha256};

const VECTORS: &str = include_str!("../../../testdata/version-rule.tsv");

#[test]
fn versioning_vector_file_is_the_pinned_one() {
    let digest = Sha256::digest(VECTORS.as_bytes());
    let pinned = "ab877659162df91fbe45bff4b5eea9fbe99ceb47568d317cd6328190d2ca514c";
    let pinned: Vec<u8> = (0..pinned.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&pinned[i..i + 2], 16).unwrap())
        .collect();
    assert_eq!(digest.as_slice(), pinned);
    for (format, rows) in [
        ("md1", 122),
        ("mr1", 114),
        ("mk1", 120),
        ("mt1", 65),
        ("ms1", 57),
    ] {
        let found = VECTORS
            .lines()
            .filter(|l| !l.starts_with('#') && l.split('\t').nth(1) == Some(format))
            .count();
        assert_eq!(found, rows, "{format}");
    }
}

/// R16: an earlier damaged string must not mask a later unsupported version.
#[test]
fn versioning_mt_every_version_before_other_faults() {
    let row = VECTORS
        .lines()
        .find(|s| s.starts_with("mt1-version-2-set\t"))
        .unwrap();
    let chunk = row.split('\t').nth(3).unwrap().split(',').next().unwrap();
    let input = vec![String::from("not-a-chunk"), chunk.to_owned()];
    assert!(matches!(
        mt_codec::decode(&input),
        Err(mt_codec::Error::UnknownVersion { found: 2, .. })
    ));
    assert!(matches!(
        mt_codec::string_layer::decode_partial(&input),
        Err(mt_codec::Error::UnknownVersion { found: 2, .. })
    ));
}
