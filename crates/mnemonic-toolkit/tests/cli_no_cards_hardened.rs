//! A wallet with a hardened step after a key (as in `/*h`) gets no cards
//! (SPEC_mk1_optional_wallet_tie v0.4, B4): one text, exit 2, before anything is
//! printed or written, on every way in. The cards of such a wallet that exist are
//! read as before.
//!
//! `fixtures/hardened_step/` holds what 4c18a715 made, the last toolkit that made
//! such cards: `bundle.json` by `bundle --untied`, `envelope.json` by
//! `import-wallet --json`.

#![allow(missing_docs)]

use assert_cmd::Command;
use serde_json::Value;

const NO_CARDS: &str = "error: no cards made: this wallet has a hardened step after a key (as in /*h), so its addresses cannot be worked out from the public keys that cards hold, and nobody could compare one. Keep its seeds and its descriptor text; to use cards, make a wallet whose keys end in /<0;1>/*";
const OTHERS: &str = ". The file has other wallets: --select-descriptor takes one of them alone";

const SEEDS: [&str; 3] = [
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
    "legal winner thank year wave sausage worth useful legal winner thank yellow",
    "letter advice cage absurd amount doctor acoustic avoid letter advice cage above",
];
const A: &str = "[704c7836/48'/0'/0'/2']xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX";
const B: &str = "[97139860/48'/0'/0'/2']xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6";

const BUNDLE: &str = include_str!("fixtures/hardened_step/bundle.json");
const ENVELOPE: &str = include_str!("fixtures/hardened_step/envelope.json");

/// The wallets that `md1_that_exists` has a card of.
const HARD: [&str; 3] = [
    "wsh(multi(2,@0/*h,@1/*h))",
    "wsh(multi(2,@0/<0;1>/*,@1/<2;3>/*h))",
    "tr(NUMS,multi_a(2,@0/<0;1>/*,@1/<2;3>/*h))",
];

/// The keyed `md1` that 4c18a715 made (`bundle --untied`) of one of [`HARD`] with
/// the first two of [`SEEDS`] on mainnet.
pub(crate) fn md1_that_exists(descriptor: &str) -> Vec<String> {
    let strings = match descriptor {
        "wsh(multi(2,@0/*h,@1/*h))" => {
            let b: Value = serde_json::from_str(BUNDLE).unwrap();
            return strings(&b["md1"]);
        }
        "wsh(multi(2,@0/<0;1>/*,@1/<2;3>/*h))" => [
            "md1peemapqqypfdsssj5qqcyxppgz6vpgtshs3eutks2ms6yd7y6u2gqqqqqqthgxwh3cgafycmeea",
            "md1peemapqyl9pvz58pmltjs9tjrg0g2z0agd4urfpzanhaq3lcdlz64mrqgdrha04dg0ytz89dnt0",
            "md1peemapqt0mn058ndxfl63kufyfsjwlt2vkk2nlqmlvch5n4shwf72vqqqqqq5ul2lu9scne8rpl",
            "md1peemapq09pm0wkz5duhr4fq2pwsjch4zfmsclyyxap2w2ua7583pn5tj7qeewy45wm4wa6vtsm5",
            "md1peemapqsx44yjeexeprfycsm9dhrv3waxk7qqfk9slckgyvf0xg2rc0sa57cdvhzgrmfq",
        ],
        "tr(NUMS,multi_a(2,@0/<0;1>/*,@1/<2;3>/*h))" => [
            "md1p7ljgpqqyp80tcggqpsxjqg2qknq2zu9uyw0za5zkux3r03xhzjqqqqqqzzy9ystf7ekdfvmc2g",
            "md1p7ljgpq85stvpvk3v8x4eqsdngy2jl4wddt5ac2ptv4f9xq0vr5dszqrw8aqcv0ce2de6wkzt6j",
            "md1p7ljgpqt433482pfvpgjfxlet8j7qq7fkctvh5jqzxuepccmchn8aqqqqqqqha7wasg0c5re5dx",
            "md1p7ljgpq0tmptgp5j9t7hpxhlenprnzsfl3e49pm4y695twfagxypd9xgqye0jgd63h4fsgkgekz",
            "md1p7ljgpqj6fpwukqg0fqfv6hc42kr05h84ng8whqn9uc3dm3qa03seg5qrs2xyl5qvvw2z",
        ],
        _ => panic!("no card of {descriptor}"),
    };
    strings.map(String::from).to_vec()
}

fn strings(v: &Value) -> Vec<String> {
    let all = v.as_array().unwrap().iter();
    all.flat_map(|s| s.as_array().map_or(vec![s.clone()], Clone::clone))
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

fn run(args: &[String], stdin: &str) -> (i32, String, String) {
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(args)
        .write_stdin(stdin)
        .output()
        .unwrap();
    let err = String::from_utf8(o.stderr).unwrap();
    // The notes on seeds typed in the command are not this file's matter.
    let secret = |l: &&str| !l.starts_with("warning: secret material on argv");
    let err = err.lines().filter(secret).collect::<Vec<_>>().join("\n");
    (
        o.status.code().unwrap(),
        String::from_utf8(o.stdout).unwrap(),
        err,
    )
}

fn args(base: &[&str], more: &[&str]) -> Vec<String> {
    base.iter().chain(more).map(|s| s.to_string()).collect()
}

/// `--slot`s from seeds, or from the keys A and B.
fn slots(n: usize, seeds: bool) -> Vec<String> {
    let one = |i: usize| {
        if seeds {
            return vec![format!("@{i}.phrase={}", SEEDS[i])];
        }
        let (origin, xpub) = [A, B][i].split_once(']').unwrap();
        let (fp, path) = origin[1..].split_once('/').unwrap();
        vec![
            format!("@{i}.xpub={xpub}"),
            format!("@{i}.fingerprint={fp}"),
            format!("@{i}.path=m/{path}"),
        ]
    };
    let all = (0..n).flat_map(one);
    all.flat_map(|s| ["--slot".to_string(), s]).collect()
}

/// Every form of the run is refused with the one text and nothing else.
fn refused_in_every_form(base: &[String], stdin: &str) {
    for untied in [&[][..], &["--untied"]] {
        for form in [
            &[][..],
            &["--md1-form", "policy"],
            &["--md1-form", "template"],
        ] {
            for more in [&[][..], &["--json"], &["--self-check"]] {
                let mut a = base.to_vec();
                a.extend(args(untied, form));
                a.extend(args(more, &[]));
                assert_eq!(
                    run(&a, stdin),
                    (2, String::new(), NO_CARDS.to_string()),
                    "{a:?}"
                );
            }
        }
    }
}

#[test]
fn bundle_makes_no_cards_from_seeds_or_keys() {
    let base = ["bundle", "--network", "mainnet", "--descriptor"];
    for d in HARD {
        for seeds in [true, false] {
            let mut a = args(&base, &[d]);
            a.extend(slots(2, seeds));
            refused_in_every_form(&a, "");
        }
    }
    for d in [
        "wpkh(@0/*h)",
        "pkh(@0/<0;1>/*h)",
        "tr(@0/<0;1>/*')",
        "wpkh(@0/<0h;1h>/*)",
        "wpkh([73c5da0a/84'/0'/0']@0/<0;1'>/*)",
        "wpkh(@0[73c5da0a/84'/0'/0']/0/*h)",
    ] {
        let mut a = args(&base, &[d]);
        a.extend(slots(1, true));
        refused_in_every_form(&a, "");
    }
}

/// A whole descriptor, typed, from a file or in an envelope. Its `older` would
/// get a line of its own, which must not come before the refusal.
#[test]
fn bundle_makes_no_cards_of_a_whole_descriptor() {
    let bundle = ["bundle", "--network", "mainnet"];
    let late = format!("wsh(and_v(v:multi(2,{A}/<0;1>/*h,{B}/<0;1>/*h),older(65536)))");
    let both = format!("wsh(sortedmulti(2,{A}/*h,{B}/*h))");
    let one = format!("wsh(sortedmulti(2,{A}/<0;1>/*,{B}/<0;1>/*h))");
    let dir = tempfile::tempdir().unwrap();
    let fixed = format!("wpkh({A}/0h/*)");
    let multipath = format!("wsh(sortedmulti(2,{A}/<0;1>/*,{B}/<0';1'>/*))");
    for d in [&late, &both, &one, &fixed, &multipath] {
        refused_in_every_form(&args(&bundle, &["--descriptor", d]), "");
    }
    let file = dir.path().join("descriptor");
    std::fs::write(&file, &both).unwrap();
    let file = file.to_str().unwrap();
    refused_in_every_form(&args(&bundle, &["--descriptor-file", file]), "");
    refused_in_every_form(&args(&bundle, &["--import-json", "-"]), ENVELOPE);
    let policy = format!(
        r#"{{"name":"w","description_template":"wsh(sortedmulti(2,@0/<0;1>/*h,@1/<0;1>/*h))","keys_info":["{A}","{B}"]}}"#
    );
    refused_in_every_form(&args(&bundle, &["--descriptor", &policy]), "");
}

/// An origin written after `@N` without brackets is not such a wallet: the
/// parser says what is wrong with it.
#[test]
fn an_origin_in_the_wrong_place_keeps_its_own_refusal() {
    for d in ["wpkh(@0/84'/0'/0'/<0;1>/*)", "wpkh(@0/84h/0h/0h/*)"] {
        let mut a = args(&["bundle", "--network", "mainnet", "--descriptor"], &[d]);
        a.extend(slots(1, true));
        let (code, out, err) = run(&a, "");
        assert_eq!((code, out.as_str()), (2, ""), "{err}");
        assert!(err.contains("a fixed single step like"), "{err}");
    }
}

/// `import-wallet --json` writes a card set too. Without `--json` it shows the
/// wallet and says that no cards can be made of it.
#[test]
fn import_wallet_makes_no_cards() {
    let base = ["import-wallet", "--network", "mainnet", "--blob", "-"];
    let hard = format!("wsh(sortedmulti(2,{A}/*h,{B}/*h))#ry7qflrd");
    let nums = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
    let tap = format!("tr({nums},multi_a(2,{A}/<0;1>/*,{B}/<2;3>/*h))");
    for d in [&hard, &tap] {
        let descriptor = |more: &[&str]| {
            let mut a = args(&base, &["--format", "descriptor"]);
            a.extend(args(more, &[]));
            run(&a, d)
        };
        assert_eq!(
            descriptor(&["--json"]),
            (2, String::new(), NO_CARDS.to_string())
        );
        let (code, out, err) = descriptor(&[]);
        assert_eq!(code, 0, "{err}");
        assert!(!out.is_empty());
        assert!(
            err.contains(
                "No cards can be made of this wallet: keep its seeds and its descriptor text"
            ),
            "{err}"
        );
        assert!(!err.contains("faithful backup"), "{err}");
    }

    // Bitcoin Core lists several wallets in one file: the others can be taken.
    let soft = crate::key_at_path::key_at(A.split_once(']').unwrap().1, "84'/0'/0'");
    let soft = format!("wpkh([704c7836/84'/0'/0']{soft}/<0;1>/*)");
    let entry = |d: &str| format!(r#"{{"desc":"{d}","active":true,"internal":false}}"#);
    let sum = |d: &str| {
        use std::str::FromStr;
        miniscript::Descriptor::<miniscript::DescriptorPublicKey>::from_str(d)
            .unwrap()
            .to_string()
    };
    let core = |a: &str, b: &str, more: &[&str]| {
        let blob = format!(
            r#"{{"wallet_name":"x","descriptors":[{},{}]}}"#,
            entry(a),
            entry(b)
        );
        let mut all = args(&base, &["--format", "bitcoin-core", "--json"]);
        all.extend(args(more, &[]));
        run(&all, &blob)
    };
    let soft = sum(&soft);
    let (code, out, err) = core(&hard, &soft, &[]);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert_eq!(err, format!("{NO_CARDS}{OTHERS}"));
    let (code, _, err) = core(&hard, &soft, &["--select-descriptor", "1"]);
    assert_eq!(code, 0, "{err}");
    let (code, _, err) = core(&hard, &hard, &[]);
    assert_eq!((code, err.as_str()), (2, NO_CARDS));
}

/// Cards that exist: `verify-bundle`, `inspect`, `word-card` and `repair` read
/// them, and `restore` refuses them with its own text, as before.
#[test]
fn cards_that_exist_are_read() {
    let b: Value = serde_json::from_str(BUNDLE).unwrap();
    let flags = |flag: &str, all: &[String]| -> Vec<String> {
        let all = all.iter();
        all.flat_map(|s| [flag.to_string(), s.clone()]).collect()
    };
    let md1 = strings(&b["md1"]);
    let mut verify = args(
        &["verify-bundle", "--network", "mainnet", "--descriptor"],
        &[HARD[0]],
    );
    verify.extend(slots(2, true));
    verify.extend(flags("--ms1", &strings(&b["ms1"])));
    verify.extend(flags("--mk1", &strings(&b["mk1"])));
    verify.extend(flags("--md1", &md1));
    let (code, out, err) = run(&verify, "");
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("md1_wallet_policy: ok"), "{out}");
    assert!(
        out.contains("result: ok (wallet tie not compared for 2 key cards: they name no wallet)"),
        "{out}"
    );

    for d in HARD {
        let md1 = md1_that_exists(d);
        let with = |verb: &str, flag: &str| {
            let mut a = args(&[verb], &[]);
            a.extend(flags(flag, &md1));
            run(&a, "")
        };
        let (code, _, err) = with("inspect", "--md1");
        assert_eq!(code, 0, "{d}: {err}");
        let mut card = args(&["word-card", "--json"], &[]);
        card.extend(flags("--from", &md1));
        let (code, out, err) = run(&card, "");
        assert_eq!(code, 0, "{d}: {err}");
        let card: Value = serde_json::from_str(&out).unwrap();
        let words = strings(&card["cards"][0]["words"]).join(" ");
        let decode = args(&["word-card", "--decode", "--json", "-"], &[]);
        let (code, out, err) = run(&decode, &words);
        assert_eq!(code, 0, "{d}: {err}");
        let read: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(strings(&read["recovered"]["mstring"]), md1, "{d}");
        let mut restore = args(&["restore", "--network", "mainnet"], &[]);
        restore.extend(flags("--md1", &md1));
        let (code, out, err) = run(&restore, "");
        assert_eq!((code, out.as_str()), (2, ""), "{d}: {err}");
        assert!(err.contains("hardened use-site path"), "{d}: {err}");
    }

    // One letter changed: `repair` gives the string back.
    let mut hurt = md1.clone();
    let letter = if &hurt[0][20..21] == "q" { "p" } else { "q" };
    hurt[0].replace_range(20..21, letter);
    let mut repair = args(&["repair"], &[]);
    repair.extend(flags("--md1", &hurt));
    let (_, out, err) = run(&repair, "");
    assert!(out.contains(&md1[0]), "{out}{err}");
}
