//! The key cards and cosigner keys of a template card. The words are public
//! test words.
use assert_cmd::Command;
use serde_json::Value;

const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const LEGAL: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const P48: &str = "m/48'/0'/0'/2'";
/// wsh(sortedmulti(2,..)) of 2, `@0` at m/87'/0'/0', `@1` at m/87'/0'/1'.
const PATHS87: &str = "md1pgfm67zqaa0prsqrqsuy9gsmtrlpuagyuw";
/// wpkh, `@0` declared with master fingerprint deadbeef.
const WPKH_DEADBEEF: &str = "md1pqqgqpsq95r02m0h0eru3t6k65azmk";

fn mn(args: &[String]) -> (i32, String) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(args)
        .output()
        .unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.code().unwrap(), String::from_utf8(text).unwrap())
}

fn s(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| a.to_string()).collect()
}

/// `(xpub, fingerprint)` of `phrase` at `path`.
fn key(phrase: &str, path: &str) -> (String, String) {
    let from = format!("phrase={phrase}");
    let (code, text) = mn(&s(&[
        "convert",
        "--from",
        &from,
        "--to",
        "xpub",
        "--to",
        "fingerprint",
        "--path",
        path,
    ]));
    assert_eq!(code, 0, "{text}");
    let get = |n: &str| {
        let line = text.lines().find_map(|l| l.strip_prefix(n)).unwrap();
        line.trim().to_string()
    };
    (get("xpub:"), get("fingerprint:"))
}

/// The key cards of the 2-of-2 template bundle, `@1` stating `path`, `fp`.
fn cards(path: &str, fp: Option<&str>) -> (String, Vec<Vec<String>>) {
    let mut args = s(&[
        "bundle",
        "--network",
        "mainnet",
        "--group-size",
        "0",
        "--json",
    ]);
    args.extend(s(&["--no-engraving-card", "--md1-form", "template"]));
    args.extend(s(&["--template", "wsh-sortedmulti", "--threshold", "2"]));
    for (i, phrase, path) in [(0, ABANDON, P48), (1, LEGAL, path)] {
        let (xpub, own) = key(phrase, P48);
        let fp = fp.filter(|_| i == 1).unwrap_or(&own);
        for sub in [
            format!("xpub={xpub}"),
            format!("fingerprint={fp}"),
            format!("path={path}"),
        ] {
            args.extend(["--slot".to_string(), format!("@{i}.{sub}")]);
        }
    }
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(&args)
        .output()
        .unwrap();
    let j: Value = serde_json::from_slice(&out.stdout).unwrap();
    let list = |v: &Value| -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap().to_string())
            .collect()
    };
    let mk1 = j["mk1"].as_array().unwrap().iter().map(list).collect();
    (list(&j["md1"]).remove(0), mk1)
}

fn verify(md1: &str, cosigner: &[String], mk1: &[String]) -> (i32, String) {
    let from = format!("phrase={ABANDON}");
    let mut args = s(&[
        "verify-bundle",
        "--network",
        "mainnet",
        "--from",
        &from,
        "--md1",
        md1,
    ]);
    for c in cosigner {
        args.extend(["--cosigner".to_string(), format!("@1={c}")]);
    }
    for c in mk1 {
        args.extend(["--mk1".to_string(), c.clone()]);
    }
    mn(&args)
}

fn assert_only_row(o: &(i32, String), row: &str) {
    assert_eq!(o.0, 1, "{}", o.1);
    assert!(o.1.contains(row), "no `{row}`: {}", o.1);
    assert!(!o.1.contains("another network"), "{}", o.1);
}

#[test]
fn each_mk1_card_of_a_multisig_template_matches_its_slot() {
    let (md1, good) = cards(P48, None);
    let all = good.concat();
    let o = verify(&md1, &good[1], &all);
    assert_eq!(o.0, 0, "{}", o.1);
    // A bare xpub for `@1`: the card is judged by what --md1 declares.
    let o = verify(&md1, &[key(LEGAL, P48).0], &all);
    assert_eq!(o.0, 0, "{}", o.1);

    let (_, path) = cards("m/48'/0'/7'/2'", None);
    assert_only_row(
        &verify(&md1, &good[1], &[good[0].clone(), path[1].clone()].concat()),
        "mk1_path_match: --mk1 card 2 states the path m/48'/0'/7'/2' for the key of cosigner \
         slot @1, which lies at m/48'/0'/0'/2'",
    );
    // The same card beside a bare xpub: a template with no path stands for the
    // script's standard path.
    let bare = [key(LEGAL, P48).0];
    assert_only_row(
        &verify(&md1, &bare, &[good[0].clone(), path[1].clone()].concat()),
        "mk1_path_match: --mk1 card 2 states the path m/48'/0'/7'/2' for the key of cosigner \
         slot @1, which lies at m/48'/0'/0'/2'",
    );
    let (_, fp) = cards(P48, Some("deadbeef"));
    assert_only_row(
        &verify(&md1, &good[1], &[good[0].clone(), fp[1].clone()].concat()),
        "mk1_fingerprint_match: --mk1 card 2 states master fingerprint deadbeef for the key of \
         cosigner slot @1, which has b8688df1",
    );
}

#[test]
fn a_key_card_given_twice_is_named_as_that() {
    let (md1, good) = cards(P48, None);
    for i in [0, 1] {
        let o = verify(&md1, &good[1], &[good.concat(), good[i].clone()].concat());
        let row = format!(
            "--mk1 card {} has a string that was given more than once: give each string of a \
             card once",
            i + 1
        );
        assert_only_row(&o, &row);
        assert!(!o.1.contains("does not decode"), "{}", o.1);
        assert!(!o.1.contains("no readable --mk1 card"), "{}", o.1);
    }
}

#[test]
fn one_key_under_two_card_ids_leaves_a_slot_without_a_card() {
    let (md1, good) = cards(P48, None);
    let (zero, one) = (good[0].clone(), good[1].clone());
    let card = mk_codec::decode(&zero.iter().map(String::as_str).collect::<Vec<_>>()).unwrap();
    // The chunk-set id `bundle` gives the card of slot 1 of this template.
    let twice = mk_codec::encode_with_chunk_set_id(&card, 0xaad0f).unwrap();
    let o = verify(&md1, &one, &[zero, twice].concat());
    assert_only_row(
        &o,
        "no readable --mk1 card holds the key of cosigner slot @1",
    );
}

#[test]
fn an_unknown_key_fingerprint_is_never_called_a_match() {
    let mut args = s(&[
        "verify-bundle",
        "--network",
        "mainnet",
        "--md1",
        WPKH_DEADBEEF,
    ]);
    args.extend(s(&[
        "--slot",
        "@0.wif=KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn",
    ]));
    for c in &cards(P48, None).1[0] {
        args.extend(["--mk1".to_string(), c.clone()]);
    }
    let (_, text) = mn(&args);
    assert!(
        !text.contains("the key has the master fingerprint"),
        "{text}"
    );
    let row =
        "card_fingerprint_match: not checked: --md1 declares master fingerprint deadbeef for \
               @0, and the --slot key states none, so it could not be checked";
    assert!(text.contains(row), "{text}");
}

#[test]
fn a_bare_xpub_that_is_not_at_the_declared_path_is_refused() {
    let from = format!("phrase={ABANDON}");
    let run = |xpub: &str| {
        let at = format!("@1={xpub}");
        mn(&s(&[
            "restore",
            "--network",
            "mainnet",
            "--from",
            &from,
            "--md1",
            PATHS87,
            "--cosigner",
            &at,
        ]))
    };
    let o = run(&key(LEGAL, "m/87'/0'/1'").0);
    assert_eq!(o.0, 0, "{}", o.1);
    for (path, says) in [
        ("m/87'/0'/0'", "states depth 3, child number 0'"),
        (P48, "states depth 4, child number 2'"),
    ] {
        let o = run(&key(LEGAL, path).0);
        assert_eq!(o.0, 2, "{path}: {}", o.1);
        assert!(
            o.1.contains("--md1 carries the path m/87'/0'/1' for @1"),
            "{}",
            o.1
        );
        assert!(o.1.contains(says), "{}", o.1);
    }
}

#[test]
fn the_md_address_line_prints_a_grouped_card_without_its_spaces() {
    let o = mn(&s(&[
        "restore",
        "--md1",
        "md1p6 5tgsq qyqpq qxqq5 3gxhz 8hrtx e5",
    ]));
    assert!(
        o.1.contains("md address md1p65tgsqqyqpqqxqq53gxhz8hrtxe5 --from-mk1"),
        "{}",
        o.1
    );
}

/// The `--md1`, `--ms1` and per-cosigner `--mk1` arguments of a bundle.
fn bundle_args(account: &str, form: &str) -> (Vec<String>, Vec<Vec<String>>) {
    let mut args = s(&[
        "bundle",
        "--network",
        "mainnet",
        "--group-size",
        "0",
        "--json",
    ]);
    args.extend(s(&[
        "--no-engraving-card",
        "--md1-form",
        form,
        "--account",
        account,
    ]));
    args.extend(wallet());
    args.insert(0, "--allow-argv-secret".into());
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(&args)
        .output()
        .unwrap();
    let j: Value = serde_json::from_slice(&out.stdout).unwrap();
    let flags = |flag: &str, v: &Value| -> Vec<String> {
        let cards = v.as_array().unwrap().iter();
        cards
            .flat_map(|c| s(&[flag, c.as_str().unwrap()]))
            .collect()
    };
    let mk1 = j["mk1"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| flags("--mk1", c))
        .collect();
    (
        [flags("--md1", &j["md1"]), flags("--ms1", &j["ms1"])].concat(),
        mk1,
    )
}

#[test]
fn another_wallets_key_card_is_not_blamed_on_the_network() {
    // Template route: account 1's cards instead of the wallet's.
    let (md1, good) = cards(P48, None);
    let mut foreign = bundle_args("1", "template").1.concat();
    foreign.retain(|c| c != "--mk1");
    let o = verify(&md1, &good[1], &foreign);
    assert_only_row(&o, "--mk1 card 1 holds none of the wallet's cosigner keys");
    // Keyed route: a card of account 1 beside the wallet's.
    let mut args = s(&["verify-bundle", "--network", "mainnet"]);
    args.extend(wallet());
    let (own, mk1) = bundle_args("0", "policy");
    args.extend([own, mk1.concat()].concat());
    let o = mn(&args);
    assert_eq!(o.0, 0, "{}", o.1);
    args.extend(bundle_args("1", "policy").1.remove(0));
    assert_only_row(
        &mn(&args),
        "--mk1 card 3 matches no cosigner of this bundle",
    );
}

fn wallet() -> Vec<String> {
    let mut args = s(&["--template", "wsh-sortedmulti", "--threshold", "2"]);
    args.extend(s(&["--multisig-path-family", "bip48"]));
    for (i, phrase) in [ABANDON, LEGAL].iter().enumerate() {
        args.extend(["--slot".to_string(), format!("@{i}.phrase={phrase}")]);
    }
    args
}
