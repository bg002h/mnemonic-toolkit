//! The shared version-rule vector file (`SPEC_versioning_v0_1`, R58 and R59).

use sha2::{Digest, Sha256};

const VECTORS: &str = include_str!("../../../testdata/version-rule.tsv");

#[test]
fn versioning_vector_file_is_the_pinned_one() {
    let digest = Sha256::digest(VECTORS.as_bytes());
    let pinned = "acae84cf7d24cb7f734db8ee235c38f9aac615fb361daae49ec44af3f9ab2b23";
    let pinned: Vec<u8> = (0..pinned.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&pinned[i..i + 2], 16).unwrap())
        .collect();
    assert_eq!(digest.as_slice(), pinned);
    for (format, rows) in [
        ("md1", 109),
        ("mr1", 105),
        ("mk1", 98),
        ("mt1", 64),
        ("ms1", 44),
    ] {
        let found = VECTORS
            .lines()
            .filter(|l| !l.starts_with('#') && l.split('\t').nth(1) == Some(format))
            .count();
        assert_eq!(found, rows, "{format}");
    }
}
