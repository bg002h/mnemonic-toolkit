//! FIX_mkc_keycard_validation rows V1-V2: `KeyCard::validate` on decoded cards
//! (T46: decode still reads a legacy invalid-master card; validate reports it).
use mk_codec::decode;

const LEGACY_I8: [&str; 2] = [
    "mk1pp5g74pqpgqaatd7allqqpp4sl8szqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqnehen8uw85a00snv0p5tec",
    "mk1pp5g74ppl8wthtz45p3ftn58pvrs9xlumvkuu2xet8egzkcklqte3g3atwxqjkhhmks8n4h2y",
];
const LEGACY_I9: [&str; 2] = [
    "mk1ppalykpqpcqaatd7al02m0h0lcqqgdv8euqqqqqqqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqsywnv2n379zt8gp6p",
    "mk1ppalykpp0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vwljtw2gncxku9m6h3gge",
];

#[test]
fn kv_validate_reports_legacy_master_cards() {
    let c8 = decode(&LEGACY_I8).expect("legacy I8 card still decodes");
    assert_eq!(
        c8.validate()
            .expect_err("validate accepted I8 card")
            .to_string(),
        "depth-0 key has parent fingerprint 01010101; BIP 32 requires 00000000 for a master key"
    );
    let c9 = decode(&LEGACY_I9).expect("legacy I9 card still decodes");
    assert_eq!(
        c9.validate()
            .expect_err("validate accepted I9 card")
            .to_string(),
        "origin fingerprint deadbeef is not the depth-0 key's own fingerprint 751e76e8"
    );
}

#[test]
fn kv_validate_ok_on_every_corpus_vector() {
    let doc: serde_json::Value = serde_json::from_str(mk_codec::test_vectors::V0_1_JSON).unwrap();
    let mut n = 0;
    for v in doc["vectors"].as_array().unwrap() {
        let Some(strings) = v["expected"]["strings"].as_array() else {
            continue;
        };
        let refs: Vec<&str> = strings.iter().map(|s| s.as_str().unwrap()).collect();
        decode(&refs).unwrap().validate().unwrap();
        n += 1;
    }
    assert!(n > 0);
}
