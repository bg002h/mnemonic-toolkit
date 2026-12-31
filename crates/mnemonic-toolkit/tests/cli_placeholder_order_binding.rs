//! FIX tk-bundle-index (design/FIX_tk_bundle-index_1130.md): `bundle --self-check`
//! and `verify-bundle` bind the holder's typed `@N` to md1's stored index (md1
//! numbers placeholders by first occurrence). The cards and the bundle header
//! keep the typed numbers, byte for byte. Signet only; BIP-39 public vectors,
//! passed through `@env:` (never argv).

use assert_cmd::Command;
use serde_json::Value;

const SEEDS: [&str; 5] = [
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
    "legal winner thank year wave sausage worth useful legal winner thank yellow",
    "letter advice cage absurd amount doctor acoustic avoid letter advice cage above",
    "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong",
    "jelly better achieve collect unaware mountain thought cargo oxygen act hood bridge",
];
const P: &str = "m/87'/1'/0'";
const TR_AT2: &str = "tr(@2/<0;1>/*,sortedmulti_a(2,@0/<0;1>/*,@1/<0;1>/*))";
const TR_AT0: &str = "tr(@0/<0;1>/*,sortedmulti_a(2,@1/<0;1>/*,@2/<0;1>/*))";
const WSH_AT1: &str = "wsh(sortedmulti(2,@1/<0;1>/*,@0/<0;1>/*,@2/<0;1>/*))";
const LEAF: &str = "tr(@4/*,{multi_a(2,@0/*,@1/*,@2/*),and_v(v:older(52596),pk(@3/*))})";
const TR_AT3: &str = "tr(@3/<0;1>/*,sortedmulti_a(2,@0/<0;1>/*,@1/<0;1>/*,@2/<0;1>/*))";

/// `jq -c '{md1,mk1,ms1}'` of TR_AT2's `--json` cards, captured at 3deff36b;
/// the md1 strings again when the card took field 0x06 (mk1 and ms1 as before).
const C2_PIN: &str = r#"{"md1":["md1pszvp3gqyz80tcuyqqczyjzzc97vzsezsqew0za5z4wrg3hcntelper6sep7zk0lnv0wuvvu59enkcdwfmg2a","md1pszvp3g95glmhm8wlshej4he62l8uc6w3kup6tnmwasfjasx8l2x7c2ygyxg4duyz8d7q5ksmgcm3jadcgkjv","md1pszvp3g2m9geklwngfyxzzl2v3ek5ha9sm4gc9wvaf5dxxvd5nulu0wmuqswqfxhp60gu78gu4cx6rz4u9gj2","md1pszvp3gwrszqekjqawuq8w9cmactmqf86vzzzlepl63mzj9cr4f5ewj3ryt5rtumudtx57g5nn8cwphlpk82m","md1pszvp3gj5k9f0z5pehq8ehuzu8ccng5mj8g6pm384s85paf9akf3rzemcp82254arxhefurcew4rnqxun57kr","md1pszvp3g5dtxcqsgcsnt2mpk2sqzvfnlxl3u5qgjdtykmg0zcuzgx6nk57mcmjf4jqq6xa43e0xa30vr"],"mk1":[["mk1ppxtlgpqpcqkjzyqrpeutks2zuzrtp70rq4en4x35ce3kj0nl3am0szpcpy6u8farncagwqgrx6gr4msqachr0hp0vpy7e77pzrdehpadade","mk1ppxtlgpp5cyy9ljrl4rk9yts82nfja9zxghgxhehc6kdfu3dfv2j79grnve0aqln5ywvlulkp7uce"],["mk1ppxh36pqpcqkjzyqrzux3r03zuzrtp70q0n0c9c033x3fhyw35rhz0tq0gr6jtmvnzx9nhszw54ft6xd0jnc8s6kdspqsz0g7uwdzxt4ttxk","mk1ppxh36ppcsnt2mpk2sqzvfnlxl3u5qgjdtykmg0zcuzgx6nk57mcmjf4jq678gqd4txl95dt9tvwx"],["mk1ppsvqypqpcqkjzyqrq5xg5qxzuzrtp70wg75xg0s4nlumrmhrr8dz87a7emhu97v4d7wjhelxxn5dhqwju7mhvzvhvp370sau0lqhkegv82c","mk1ppsvqyppagmmpg3qsez4hssgahczj6tv4rxma6dpyscgtafj8x6jl5krwkpsqj2j02yekex05j942"]],"ms1":["ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f","ms10entrsqplh7lml0alh7lml0alh7lml0als5cclar2zmksh6","ms10entrsqzqgpqyqszqgpqyqszqgpqyqszqqlfm7mep84hunu"]}"#;

const XPUBS: [(&str, &str); 3] = [
    ("tpubDCChhoz5Qdrkn7Z7KXawq6Ad6r3A4MUkCoVTqeWxfTkA6bHNJ3CHUEtALQdkNeixNz4446PcAmw4WKcj3mV2vb29H7sg9EPzbyCU1y2merw", "73c5da0a"),
    ("tpubDC44ZFebbFm5ZXnG5Xt8k9PpdSZXUQ4HyuU8e8u5zfutYuu8EW4MLKS54EFTfGYgeqt7P2jEEd1iCF5kSPi7Xrj6EZcsStCcAjPy97DSiLb", "b8688df1"),
    ("tpubDCs6kWyAq2CsViTz5YR3tKpCQ4kq2xwDmERmF5cGet45CsHAqR8wbQGRin6fzLJgCdrKfYts4ddyTJ7Zo4ocmG1zHK3vw71mh32wj25WmsT", "28645006"),
];

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[String]) -> Out {
    let mut c = Command::cargo_bin("mnemonic").unwrap();
    for (i, s) in SEEDS.iter().enumerate() {
        c.env(format!("SEED_{i}"), s);
    }
    let o = c.args(args).output().unwrap();
    Out {
        code: o.status.code().unwrap(),
        stdout: String::from_utf8(o.stdout).unwrap(),
        stderr: String::from_utf8(o.stderr).unwrap(),
    }
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

/// `--slot @i.phrase=@env:SEED_i` (and `@i.path=P` when `with_path`) for 0..n.
fn seed_slots(n: usize, with_path: bool) -> Vec<String> {
    let mut v = Vec::new();
    for i in 0..n {
        v.push("--slot".into());
        v.push(format!("@{i}.phrase=@env:SEED_{i}"));
        if with_path {
            v.push("--slot".into());
            v.push(format!("@{i}.path={P}"));
        }
    }
    v
}

fn bundle(desc: &str, slots: &[String], extra: &[&str]) -> Out {
    let mut a = s(&["bundle", "--network", "signet", "--descriptor", desc]);
    a.extend_from_slice(slots);
    a.extend(s(extra));
    run(&a)
}

fn verify(desc: &str, slots: &[String], json: &std::path::Path) -> Out {
    let mut a = s(&["verify-bundle", "--network", "signet", "--descriptor", desc]);
    a.extend_from_slice(slots);
    a.push("--bundle-json".into());
    a.push(json.to_str().unwrap().into());
    run(&a)
}

fn write_json(dir: &tempfile::TempDir, name: &str, o: &Out) -> std::path::PathBuf {
    let p = dir.path().join(name);
    std::fs::write(&p, &o.stdout).unwrap();
    p
}

#[test]
fn self_check_passes_when_the_internal_key_is_typed_at_2() {
    let o = bundle(TR_AT2, &seed_slots(3, true), &["--self-check"]);
    assert_eq!(o.code, 0, "stderr: {}", o.stderr);
    assert!(!o.stderr.contains("bundle mismatch"), "{}", o.stderr);
}

#[test]
fn self_check_passes_for_the_at0_spelling_control() {
    let o = bundle(TR_AT0, &seed_slots(3, true), &["--self-check"]);
    assert_eq!(o.code, 0, "stderr: {}", o.stderr);
}

#[test]
fn self_check_passes_for_an_out_of_order_wsh() {
    let o = bundle(WSH_AT1, &seed_slots(3, false), &["--self-check"]);
    assert_eq!(o.code, 4, "stderr: {}", o.stderr);
    assert!(!o.stderr.contains("bundle mismatch"), "{}", o.stderr);
}

#[test]
fn self_check_passes_for_the_manuals_multi_leaf_example() {
    let o = bundle(LEAF, &seed_slots(5, true), &["--self-check"]);
    assert_eq!(o.code, 0, "stderr: {}", o.stderr);
}

#[test]
fn cards_keep_the_typed_order_and_their_bytes() {
    let o = bundle(TR_AT2, &seed_slots(3, true), &["--json"]);
    assert_eq!(o.code, 0, "stderr: {}", o.stderr);
    let v: Value = serde_json::from_str(&o.stdout).unwrap();
    assert_eq!(
        v["mk1"][0][0],
        "mk1ppxtlgpqpcqkjzyqrpeutks2zuzrtp70rq4en4x35ce3kj0nl3am0szpcpy6u8farncagwqgrx6gr4msqachr0hp0vpy7e77pzrdehpadade"
    );
    assert_eq!(
        v["md1"][0],
        "md1pszvp3gqyz80tcuyqqczyjzzc97vzsezsqew0za5z4wrg3hcntelper6sep7zk0lnv0wuvvu59enkcdwfmg2a"
    );
    assert_eq!(
        v["multisig"]["cosigners"][0]["master_fingerprint"],
        "73c5da0a"
    );
    let whole = serde_json::json!({"md1": v["md1"], "mk1": v["mk1"], "ms1": v["ms1"]});
    assert_eq!(serde_json::to_string(&whole).unwrap(), C2_PIN);
}

#[test]
fn verify_bundle_ok_when_the_internal_key_is_typed_at_2() {
    let d = tempfile::tempdir().unwrap();
    let slots = seed_slots(3, true);
    let b = bundle(TR_AT2, &slots, &["--json"]);
    assert_eq!(b.code, 0, "stderr: {}", b.stderr);
    let j = write_json(&d, "b.json", &b);
    let o = verify(TR_AT2, &slots, &j);
    assert_eq!(o.code, 0, "stdout: {}", o.stdout);
    assert!(o.stdout.contains("result: ok"), "{}", o.stdout);
    assert!(!o.stdout.contains(": fail"), "{}", o.stdout);
}

#[test]
fn verify_bundle_ok_for_an_out_of_order_wsh() {
    let d = tempfile::tempdir().unwrap();
    let slots = seed_slots(3, false);
    let b = bundle(WSH_AT1, &slots, &["--json"]);
    assert_eq!(b.code, 4, "stderr: {}", b.stderr);
    let j = write_json(&d, "b.json", &b);
    let o = verify(WSH_AT1, &slots, &j);
    assert_eq!(o.code, 0, "stdout: {}", o.stdout);
    assert!(o.stdout.contains("result: ok"), "{}", o.stdout);
}

#[test]
fn verify_bundle_still_names_swapped_typed_slots() {
    let d = tempfile::tempdir().unwrap();
    let wo = |order: [usize; 3]| -> Vec<String> {
        let mut v = Vec::new();
        for (i, c) in order.iter().enumerate() {
            let (xp, fp) = XPUBS[*c];
            for kv in [
                format!("@{i}.xpub={xp}"),
                format!("@{i}.fingerprint={fp}"),
                format!("@{i}.path={P}"),
            ] {
                v.push("--slot".into());
                v.push(kv);
            }
        }
        v
    };
    let b = bundle(TR_AT2, &wo([0, 1, 2]), &["--json"]);
    assert_eq!(b.code, 0, "stderr: {}", b.stderr);
    let j = write_json(&d, "wo.json", &b);
    let o = verify(TR_AT2, &wo([1, 0, 2]), &j);
    assert_eq!(o.code, 1, "stdout: {}", o.stdout);
    assert!(o.stdout.contains("mk1_xpub_match[0]: fail"), "{}", o.stdout);
    assert!(o.stdout.contains("mk1_xpub_match[1]: fail"), "{}", o.stdout);
    assert!(o.stdout.contains("mk1_xpub_match[2]: ok"), "{}", o.stdout);
}

#[test]
fn verify_bundle_mismatch_when_the_md1_has_more_keys_than_the_descriptor() {
    let d = tempfile::tempdir().unwrap();
    let b = bundle(TR_AT3, &seed_slots(4, true), &["--json"]);
    assert_eq!(b.code, 0, "stderr: {}", b.stderr);
    let j = write_json(&d, "four.json", &b);
    let o = verify(TR_AT2, &seed_slots(3, true), &j);
    assert_eq!(o.code, 1, "stdout: {}", o.stdout);
    assert!(o.stdout.contains("result: mismatch"), "{}", o.stdout);
    assert!(!o.stderr.contains("panicked"), "{}", o.stderr);
}
