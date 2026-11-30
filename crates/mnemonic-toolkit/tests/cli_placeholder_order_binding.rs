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

/// `jq -c '{md1,mk1,ms1}'` of TR_AT2's `--json` cards, captured at 3deff36b.
const C2_PIN: &str = r#"{"md1":["md1fq8szzspq3m678pqqxq3ysskp0nq5xg5qxtnchdq4ts6yd7y27rc7zk0lnv0wuvva5gls90exp4l09lgch","md1fq8szzsdmanh0ctue2mua90n7vd8gmwqa9eahwcyewcrrl4r0v9zyzry2k7zprklq2tfqx68jmkprgmkrc","md1fq8szzske2xdhm56zfpssh6nywd49lfvxat5dxxvd5nulu0wmuqswqfxhp60gu782rszqzcnj5wdjd7ngm","md1fq8szzscvmfqwhwqrhzud7u9asynaxppp0uslaga3fzup656vhfg3j96p47d7x4n20ytqs84j7q4zwy92w","md1fq8szz39932tc4qwdc8ccng5mj8g6pm384s85paf9akf3rzemcp82254arxhefurcdtxss2efuuyzykx2s","md1fq8szz3vqgyvgf44dsm9gqpxyeln0c72qyfx4jtd583vwpyrdfm20dudey6eqqd56f82a8zpr5t"],"mk1":[["mk1qpf2cgpqqsp54vyfre9tpzg7f2cgj8nnchdq59cyxkru7xptn82drf3nrdyl8lrmklqyrszf4cwn68836suqsxd5s8thqvmaf5q8d3t8ydj8","mk1qpf2cgppqachr0hp0vpylfsggtly8l28v2ghqw4xn962yv3wsd0n034v6nez6jc49u2s8x6qp3eczm4zx9w7tch97h"],["mk1qpf2cfpqqsp54vyfre9tpzg7f2cgj84cdzxlz9cyxkru7qlxlstslrzdznwgarg8wy7kq7s84yhkexyvt80qyaf2jh5v6f8nd9z6n0eqj789","mk1qpf2cfpp0jnc8s6kdspq33pxk4krv4qqycn87dlregq3y6kfdks793cysd48dfah3hyntyxgefk7ua2fhedxplfjgu"],["mk1qpf2c2pqqsp54vyfre9tpzg7f2cgj83gv3gqv9cyxkru7u3agvslpt8lek8hwxxw6y0amanh0ctue2mua90n7vd8gmwquqm3uqcdpt2j2t3x","mk1qpf2c2ppju7mhvzvhvp3l63hkz3zppj9t0pq3m0s995ke2xdhm56zfpssh6nywd49lfvxa2mg7665xtd4hndya4fey"]],"ms1":["ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f","ms10entrsqplh7lml0alh7lml0alh7lml0als5cclar2zmksh6","ms10entrsqzqgpqyqszqgpqyqszqgpqyqszqqlfm7mep84hunu"]}"#;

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
        "mk1qpf2cgpqqsp54vyfre9tpzg7f2cgj8nnchdq59cyxkru7xptn82drf3nrdyl8lrmklqyrszf4cwn68836suqsxd5s8thqvmaf5q8d3t8ydj8"
    );
    assert_eq!(
        v["md1"][0],
        "md1fq8szzspq3m678pqqxq3ysskp0nq5xg5qxtnchdq4ts6yd7y27rc7zk0lnv0wuvva5gls90exp4l09lgch"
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
