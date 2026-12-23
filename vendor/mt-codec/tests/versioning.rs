//! The shared version-rule vector file (`SPEC_versioning_v0_1`, R58 and R59).

use sha2::{Digest, Sha256};

const VECTORS: &str = include_str!("../../../testdata/version-rule.tsv");

#[test]
fn versioning_vector_file_is_the_pinned_one() {
    let digest = Sha256::digest(VECTORS.as_bytes());
    let pinned = "0830e6a6f93930ac661bfc46ba0cff49c79c06d3f3ad9f937d83aa4ca3879fed";
    let pinned: Vec<u8> = (0..pinned.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&pinned[i..i + 2], 16).unwrap())
        .collect();
    assert_eq!(digest.as_slice(), pinned);
    for (format, rows) in [
        ("md1", 122),
        ("mr1", 114),
        ("mk1", 109),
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
