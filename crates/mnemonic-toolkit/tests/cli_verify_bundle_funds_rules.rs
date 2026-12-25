//! `verify-bundle --descriptor` never says ok to a wallet that breaks a funds
//! rule, not even when every card matches the descriptor.
//!
//! No command makes such cards, so each row makes a good bundle and then
//! changes the md1 and mk1 cards to the broken wallet, with the codecs' own
//! writers. Keys are account keys of published test phrases.

#![allow(missing_docs)]

use assert_cmd::Command;
use serde_json::Value;

const A: &str = "xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM";
const B: &str = "xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9";

/// One slot: master fingerprint, origin path, key, use-site path.
type Slot = (&'static str, &'static str, &'static str, &'static str);

fn run(args: &[String]) -> (String, String, i32) {
    let a = Command::cargo_bin("mnemonic").unwrap().args(args).assert();
    let o = a.get_output();
    (
        String::from_utf8(o.stdout.clone()).unwrap(),
        String::from_utf8(o.stderr.clone()).unwrap(),
        o.status.code().unwrap(),
    )
}

fn descriptor(s: &[Slot; 2]) -> String {
    let key = |(fp, path, key, site): &Slot| format!("[{fp}/{path}]{key}{site}");
    format!("wsh(sortedmulti(2,{},{}))", key(&s[0]), key(&s[1]))
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_string())
        .collect()
}

fn refs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

/// The `--md1` and `--mk1` options of cards that hold exactly `want`: the cards
/// of the good wallet `from`, with `want`'s keys and fingerprints written in.
fn cards(from: &[Slot; 2], want: &[Slot; 2]) -> Vec<String> {
    let args = [
        "bundle",
        "--network",
        "mainnet",
        "--json",
        "--no-engraving-card",
    ];
    let mut args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    args.extend(["--descriptor".into(), descriptor(from)]);
    let (out, err, code) = run(&args);
    assert_eq!(code, 0, "{err}");
    let v: Value = serde_json::from_str(&out).unwrap();

    let mut md = md_codec::chunk::reassemble(&refs(&strings(&v["md1"]))).unwrap();
    let mut keys = Vec::new();
    for (slot, (fp, _, key, _)) in want.iter().enumerate() {
        let xpub: bitcoin::bip32::Xpub = key.parse().unwrap();
        let fp: bitcoin::bip32::Fingerprint = fp.parse().unwrap();
        let mut packed = [0u8; 65];
        packed[..32].copy_from_slice(xpub.chain_code.as_ref());
        packed[32..].copy_from_slice(&xpub.public_key.serialize());
        md.tlv.pubkeys.as_mut().unwrap()[slot].1 = packed;
        md.tlv.fingerprints.as_mut().unwrap()[slot].1 = fp.to_bytes();
        keys.push((xpub, fp));
    }
    let id = md_codec::compute_wallet_policy_id(&md).unwrap();
    let mut stub = [0u8; 4];
    stub.copy_from_slice(&id.as_bytes()[..4]);

    let mut opts = Vec::new();
    for c in md_codec::split_unadmitted(&md).unwrap() {
        opts.extend(["--md1".to_string(), c]);
    }
    for (card, (xpub, fp)) in v["mk1"].as_array().unwrap().iter().zip(keys) {
        let mut card = mk_codec::decode(&refs(&strings(card))).unwrap();
        card.xpub = xpub;
        card.origin_fingerprint = Some(fp);
        card.policy_id_stubs = vec![stub; card.policy_id_stubs.len()];
        for c in mk_codec::encode(&card).unwrap() {
            opts.extend(["--mk1".to_string(), c]);
        }
    }
    opts
}

fn verify(wallet: &[String], cards: &[String]) -> (String, String, i32) {
    let mut args: Vec<String> = ["verify-bundle", "--network", "mainnet"]
        .iter()
        .map(|a| a.to_string())
        .collect();
    args.extend_from_slice(wallet);
    args.extend_from_slice(cards);
    run(&args)
}

fn concrete(s: &[Slot; 2]) -> Vec<String> {
    vec!["--descriptor".into(), descriptor(s)]
}

/// The same wallet with `@N` placeholders and `--slot`.
fn placeholders(s: &[Slot; 2]) -> Vec<String> {
    let mut a = vec![
        "--descriptor".to_string(),
        format!("wsh(sortedmulti(2,@0{},@1{}))", s[0].3, s[1].3),
    ];
    for (i, (fp, path, key, _)) in s.iter().enumerate() {
        for (field, value) in [("xpub", key), ("fingerprint", fp), ("path", path)] {
            a.extend(["--slot".to_string(), format!("@{i}.{field}={value}")]);
        }
    }
    a
}

const GOOD: [Slot; 2] = [
    ("73c5da0a", "87'/0'/0'", A, "/<0;1>/*"),
    ("b8688df1", "87'/0'/0'", B, "/<0;1>/*"),
];
const TWO_PATHS: [Slot; 2] = [
    ("73c5da0a", "87'/0'/0'", A, "/<0;1>/*"),
    ("b8688df1", "48'/0'/0'", B, "/<0;1>/*"),
];

/// Control: rewritten cards of a good wallet pass, so a refusal below is
/// about the wallet and not about how the cards were made.
#[test]
fn rewritten_cards_of_a_good_wallet_verify() {
    for good in [GOOD, TWO_PATHS] {
        for wallet in [concrete(&good), placeholders(&good)] {
            let (out, err, code) = verify(&wallet, &cards(&good, &good));
            assert_eq!(code, 0, "{out}{err}");
            assert!(out.contains("result: ok"), "{out}");
        }
    }
}

/// One key in two slots is refused, whichever origins the slots claim.
#[test]
fn one_key_in_two_slots_is_never_ok() {
    let same_origin = [GOOD[0], GOOD[0]];
    let two_masters = [GOOD[0], ("b8688df1", "87'/0'/0'", A, "/<0;1>/*")];
    let two_origins = [GOOD[0], ("b8688df1", "48'/0'/0'", A, "/<0;1>/*")];
    for (from, bad, says) in [
        (GOOD, same_origin, "BIP-388 distinct-key rule"),
        (GOOD, two_masters, "BIP-388 distinct-key rule"),
        (
            TWO_PATHS,
            two_origins,
            "md1 slots @0 and @1 carry the SAME key",
        ),
    ] {
        let cards = cards(&from, &bad);
        for wallet in [concrete(&bad), placeholders(&bad)] {
            let (out, err, code) = verify(&wallet, &cards);
            assert!(!out.contains("result: ok"), "{bad:?}\n{out}");
            assert_eq!(code, 2, "{out}{err}");
            assert!(err.contains(says), "{err}");
        }
    }
}

/// Two keys that claim one origin are refused: no signer can hold both.
#[test]
fn two_keys_at_one_origin_are_never_ok() {
    let bad = [GOOD[0], ("73c5da0a", "87'/0'/0'", B, "/<0;1>/*")];
    let cards = cards(&GOOD, &bad);
    for wallet in [concrete(&bad), placeholders(&bad)] {
        let (out, err, code) = verify(&wallet, &cards);
        assert!(!out.contains("result: ok"), "{out}");
        assert_eq!(code, 2, "{out}{err}");
        assert!(err.contains("md1 slots @0 and @1 both declare"), "{err}");
    }
}

fn bundle(wallet: &[String]) -> (String, String, i32) {
    let args = ["bundle", "--network", "mainnet", "--no-engraving-card"];
    let mut args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    args.extend_from_slice(wallet);
    run(&args)
}

/// The same bundle with a keyless wallet card.
fn template_bundle(wallet: &[String]) -> (String, String, i32) {
    let mut args = wallet.to_vec();
    args.extend(["--md1-form".to_string(), "template".to_string()]);
    bundle(&args)
}

/// `bundle` makes no card of such a wallet in either form: the template card
/// holds no keys, so nothing on it would show the fault later.
#[test]
fn neither_form_makes_cards_of_one_key_in_two_slots() {
    let two_origins = [GOOD[0], ("b8688df1", "48'/0'/0'", A, "/<0;1>/*")];
    let two_keys = [GOOD[0], ("73c5da0a", "87'/0'/0'", B, "/<0;1>/*")];
    for (bad, says) in [
        (two_origins, "md1 slots @0 and @1 carry the SAME key"),
        (two_keys, "md1 slots @0 and @1 both declare"),
    ] {
        for wallet in [concrete(&bad), placeholders(&bad)] {
            for (form, (out, err, code)) in [
                ("policy", bundle(&wallet)),
                ("template", template_bundle(&wallet)),
            ] {
                assert_eq!(code, 2, "{form}\n{out}{err}");
                assert!(out.is_empty(), "{form}\n{out}");
                assert!(err.contains(says), "{form}\n{err}");
            }
        }
    }
}

/// BIP-388: the multipath steps of a repeated key must be disjoint. Its own
/// invalid example is `<0;1>` with `<1;2>`, so a step shared in another
/// position counts too. `bundle` makes no card and `verify-bundle` never says
/// ok; both name the slots and the step.
#[test]
fn one_key_with_overlapping_multipaths_is_refused() {
    for (site, steps) in [
        ("/<0;2>/*", "step 0"),
        ("/<1;2>/*", "step 1"),
        ("/<1;0>/*", "steps 0 and 1"),
    ] {
        let from = [TWO_PATHS[0], ("b8688df1", "48'/0'/0'", B, site)];
        let bad = [TWO_PATHS[0], ("b8688df1", "48'/0'/0'", A, site)];
        let cards = cards(&from, &bad);
        for wallet in [concrete(&bad), placeholders(&bad)] {
            for (verb, (out, err, code)) in [
                ("bundle", bundle(&wallet)),
                ("bundle template", template_bundle(&wallet)),
                ("verify-bundle", verify(&wallet, &cards)),
            ] {
                assert!(!out.contains("result: ok"), "{verb} {site}\n{out}");
                assert_eq!(code, 2, "{verb} {site}\n{out}{err}");
                assert!(out.is_empty(), "{verb} {site}\n{out}");
                let says = format!("slots @0 and @1 hold the same key and share {steps}");
                assert!(err.contains(&says), "{verb} {site}\n{err}");
            }
        }
    }
}

/// Controls: one key at disjoint steps, under two origins, gives different
/// keys everywhere, and two keys may use the same steps. Both are accepted.
#[test]
fn one_key_at_two_use_sites_is_compared() {
    for site in ["/<2;3>/*", "/<0;2>/*"] {
        let from = [TWO_PATHS[0], ("b8688df1", "48'/0'/0'", B, site)];
        let same_key = [TWO_PATHS[0], ("b8688df1", "48'/0'/0'", A, site)];
        let good = if site == "/<2;3>/*" { same_key } else { from };
        let cards = cards(&from, &good);
        for wallet in [concrete(&good), placeholders(&good)] {
            let (_, err, code) = bundle(&wallet);
            assert_eq!(code, 0, "{site}\n{err}");
            let (_, err, code) = template_bundle(&wallet);
            assert_eq!(code, 0, "{site}\n{err}");
            let (out, err, code) = verify(&wallet, &cards);
            assert_eq!(code, 0, "{site}\n{out}{err}");
            assert!(out.contains("result: ok"), "{site}\n{out}");
        }
    }
}
