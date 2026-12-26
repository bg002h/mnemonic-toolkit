//! Multisig `--md1-form=template` cards: a path is left off only when every
//! slot's path is the shape's standard one, and `restore` reads the paths a card
//! carries (never overriding them).
//!
//! Golden addresses are md-cli 0.25.0 `md address <card> --from-mk1 <key cards>`
//! over these templates and their key cards (public test words). With MD_BIN set
//! the md run is repeated here.

use assert_cmd::Command;
use serde_json::Value;

/// (test words, path, fingerprint, account xpub at that path).
type Key = (&'static str, &'static str, &'static str, &'static str);

const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

macro_rules! key {
    ($name:ident, $who:literal, $path:literal, $fp:literal, $xpub:literal) => {
        const $name: Key = ($who, $path, $fp, $xpub);
    };
}

key!(A0, "abandon", "m/48'/0'/0'/2'", "73c5da0a", "xpub6DkFAXWQ2dHxq2vatrt9qyA3bXYU4ToWQwCHbf5XB2mSTexcHZCeKS1VZYcPoBd5X8yVcbXFHJR9R8UCVpt82VX1VhR28mCyxUFL4r6KFrf");
key!(A1, "abandon", "m/48'/0'/1'/2'", "73c5da0a", "xpub6DzhyrnFFYQ1HimDiM388xHnDiRPNdZJFBmmxge3Y1WWcHLtMJLfRuhRHqnQCPbTj3fGKTuKFLHzzwpJkp5Dtc3UtLKZKaVZe1yqMBXd6Vk");
key!(A5, "abandon", "m/48'/0'/5'/2'", "73c5da0a", "");
key!(B0, "legal", "m/48'/0'/0'/2'", "b8688df1", "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX");
key!(B7, "legal", "m/48'/0'/7'/2'", "b8688df1", "xpub6E5TLUfKhmMRz53sUHHTkf79BjmSWb81MDfS88Mn4SPFCFaFWyHyPxovSjhdQY6tSkDRopwM1qyGjPxxCJ9itV83H5UfHe5ecJxBT9tJ3LS");
key!(BT, "legal", "m/48'/1'/0'/2'", "b8688df1", "xpub6EJB5d3D7cU1KXUDEnt8VtFETX4XE4fZ66TCFE1PbV7SUkA4mbsuHwkRrxD64fQfvY9c9vt116WEm8xnS812QePsjs527siL31DDxRqA6J2");
key!(Z0, "zoo", "m/48'/0'/0'/2'", "3f635a63", "xpub6FHZCoNb3tg3o1GAJQxSwgFNF8mLRtTk2GgkF7n5rwzoxBhUEdFWa8cyZRHqytAzKZWsKz8627cQEMCCfR5GDSv6yXegqirpgDUX41Pxybr");
key!(AN0, "abandon", "m/48'/0'/0'/1'", "73c5da0a", "xpub6DkFAXWQ2dHxnMKoSBogHrw1rgNJKR4umdbnNVNTYeCGcduxWnNUHgGptqEQWPKRmeW4Zn4FHSbLMBKEWYaMDYu47Ytg6DdFnPNt8hwn5mE");
key!(AN1, "abandon", "m/48'/0'/1'/1'", "73c5da0a", "xpub6DzhyrnFFYQ1FPVG7FSe3uPjG26PgcHNx9ASgsctjPt1VVAufCtnKnMBvvHtvLTBPrdpMt3P86Lrr6NDRjoVMfw6JMocj5Jp4J99DGkmRTi");
key!(BN0, "legal", "m/48'/0'/0'/1'", "b8688df1", "xpub6FQya7zGhR92giSkXpPgPHpq85nUnqabbbNuJiae1zndR3B6Nq2QCoSWBkdLF7bkifSYSNvyTfhg4KBvKyJ94HXuEaeWZsabMnTyJiPz21N");
key!(A87, "abandon", "m/87'/0'/0'", "73c5da0a", "xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM");
key!(B87, "legal", "m/87'/0'/0'", "b8688df1", "xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9");

struct Case {
    name: &'static str,
    scheme: &'static str,
    keys: &'static [Key],
    md1: &'static str,
    wallet_id: &'static str,
    addr: &'static str,
}

macro_rules! case {
    ($n:ident, $s:literal, $k:expr, $m:literal, $w:literal, $a:literal) => {
        const $n: Case = Case {
            name: stringify!($n),
            scheme: $s,
            keys: &$k,
            md1: $m,
            wallet_id: $w,
            addr: $a,
        };
    };
}

// Own accounts 0 and 1 in one policy.
case!(
    CASE_A,
    "wsh-sortedmulti",
    [A0, A1, B0],
    "md1p3e62sqq9zfdsssjjtvyyw2fdsssj5qqcy8pzrqqhxpu9gqpprm9e",
    "27d68729",
    "bc1qqg8facv9udnn67whsm7apg40k0tzvlqtpavld80f290w88yfhurqnvm0px"
);
// A cosigner at account 7'.
case!(
    CASE_C,
    "wsh-sortedmulti",
    [A0, B7],
    "md1plelqqqq9pfdsssjjtvyylj5qqcy8ppg0mqj4mfj08y9h",
    "b09d32d7",
    "bc1q7gzsdlf0g4hhemmnc88m36gkmvpg2w7vh0ndelv0ay0ud4lfncssxx6p4s"
);
// The standard 2-of-2 and 2-of-3: no path on the card.
case!(
    CASE_D,
    "wsh-sortedmulti",
    [A0, B0],
    "md1pk73dsqqyppqqxppcg2wvsdx779tpnzy",
    "f0e43ed2",
    "bc1qsks3qr92vdnr80q6y9vv6h4qwlzza9w8ts2pjp74wjj6ahvud5dsc3vhxe"
);
case!(
    CASE_E,
    "wsh-sortedmulti",
    [A0, B0, Z0],
    "md1pkzhtqqqyzpqqxppcgscqugqed5xu27qj2",
    "7a323984",
    "bc1qea2gkgeszr7wm66x2ejkgdxm9nhg9462sszn75zmkhazev0t02vs70kkll"
);
// Case A in sh(wsh).
case!(
    CASE_F,
    "sh-wsh-sortedmulti",
    [AN0, AN1, BN0],
    "md1pl6y3sqq9zfdsss35kcggud9kzzz8qqxpssuygvqq3z8lgws7kcs9",
    "58b540eb",
    "33P6eWHyGrbpQ9AS1UAKKN5D1Ky8KN46SN"
);
case!(
    CASE_BIP87,
    "wsh-sortedmulti",
    [A87, B87],
    "md1p69eqsqqyp80tcggqpsgwzzs0q28r27s2v6wr",
    "dd6fdc18",
    "bc1q7cty630wwazpl882zg2p65laer5rrlrfr6wf5g3588x5rj72wxlq2k805e"
);
// Unsorted: the order of the keys is part of the script.
case!(
    CASE_UNSORTED,
    "wsh-multi",
    [B7, A1, A0],
    "md1pe22dsqq9zfdssn72fdss3ef9kzzz2sqrqscygvqjk3tn42608klg",
    "f186bc0b",
    "bc1qxujl4hzctf90n45ym6waph25hxawgdaz6lpfne94gn6t2ee559tsrqxcfm"
);

const RESTORABLE: &[&Case] = &[
    &CASE_A,
    &CASE_C,
    &CASE_D,
    &CASE_E,
    &CASE_F,
    &CASE_BIP87,
    &CASE_UNSORTED,
];

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn mn(args: &[String]) -> Out {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(args)
        .output()
        .unwrap();
    Out {
        code: out.status.code().unwrap(),
        stdout: String::from_utf8(out.stdout).unwrap(),
        stderr: String::from_utf8(out.stderr).unwrap(),
    }
}

fn s(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| a.to_string()).collect()
}

fn slot_args(scheme: &str, keys: &[Key]) -> Vec<String> {
    let mut args = s(&[
        "--network",
        "mainnet",
        "--scheme",
        scheme,
        "--threshold",
        "2",
    ]);
    for (i, (_, path, fp, xpub)) in keys.iter().enumerate() {
        args.push("--slot".into());
        args.push(format!("@{i}.xpub={xpub}"));
        args.push("--slot".into());
        args.push(format!("@{i}.path={path}"));
        args.push("--slot".into());
        args.push(format!("@{i}.fingerprint={fp}"));
    }
    args
}

struct Cards {
    md1: Vec<String>,
    /// One key card (its chunks) per slot.
    mk1: Vec<Vec<String>>,
    json: String,
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

fn bundle_keys(scheme: &str, keys: &[Key]) -> Cards {
    let mut args = s(&["bundle"]);
    args.extend(slot_args(scheme, keys));
    args.extend(s(&[
        "--md1-form",
        "template",
        "--group-size",
        "0",
        "--no-engraving-card",
        "--json",
    ]));
    let out = mn(&args);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let j: Value = serde_json::from_str(&out.stdout).unwrap();
    Cards {
        md1: strings(&j["md1"]),
        mk1: j["mk1"].as_array().unwrap().iter().map(strings).collect(),
        json: out.stdout,
    }
}

fn bundle(case: &Case) -> Cards {
    bundle_keys(case.scheme, case.keys)
}

/// `restore` from the abandon seed, with the key cards of every other holder.
fn restore(case: &Case, cards: &Cards, extra: &[&str]) -> Out {
    let mut args = s(&["restore", "--network", "mainnet", "--from"]);
    args.push(format!("phrase={ABANDON}"));
    for c in &cards.md1 {
        args.extend(s(&["--md1", c]));
    }
    for (key, card) in case.keys.iter().zip(&cards.mk1) {
        if key.0 != "abandon" {
            for c in card {
                args.extend(s(&["--cosigner", c]));
            }
        }
    }
    args.extend(s(extra));
    mn(&args)
}

#[test]
fn template_card_keeps_every_path_that_is_not_the_standard_one() {
    for case in RESTORABLE {
        assert_eq!(bundle(case).md1, [case.md1], "{}", case.name);
    }
}

#[test]
fn md_reads_the_toolkit_template_with_its_key_cards() {
    let Ok(md) = std::env::var("MD_BIN") else {
        eprintln!("SKIP: MD_BIN unset (md-cli is not built in this workspace)");
        return;
    };
    for case in RESTORABLE {
        let cards = bundle(case);
        let out = std::process::Command::new(&md)
            .arg("address")
            .args(&cards.md1)
            .arg("--from-mk1")
            .args(cards.mk1.concat())
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            case.addr,
            "{}: {}",
            case.name,
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn restore_of_a_template_with_paths_by_known_address() {
    for case in RESTORABLE {
        let out = restore(case, &bundle(case), &["--search-address", case.addr]);
        assert_eq!(out.code, 0, "{}: {}", case.name, out.stderr);
        assert!(
            out.stdout.contains(case.addr),
            "{}: {}",
            case.name,
            out.stdout
        );
        for (_, path, fp, _) in case.keys {
            let origin = format!("[{fp}/{}]", &path[2..]);
            assert!(out.stdout.contains(&origin), "{}: {origin}", case.name);
        }
    }
}

#[test]
fn restore_of_a_template_with_paths_by_wallet_id() {
    for case in RESTORABLE {
        let cards = bundle(case);
        let out = restore(case, &cards, &["--expect-wallet-id", case.wallet_id]);
        assert_eq!(out.code, 0, "{}: {}", case.name, out.stderr);
        assert!(
            out.stdout.contains(case.addr),
            "{}: {}",
            case.name,
            out.stdout
        );

        let wrong = restore(case, &cards, &["--expect-wallet-id", "00000000"]);
        assert_ne!(wrong.code, 0, "{}: {}", case.name, wrong.stdout);
        assert!(!wrong.stdout.contains("first recv"), "{}", case.name);
    }
}

#[test]
fn flags_that_agree_with_the_card_paths_are_accepted() {
    for (case, extra) in [
        (&CASE_A, ["--account", "0,1"]),
        (&CASE_A, ["--own-account-max", "2"]),
        (&CASE_C, ["--account", "0"]),
        (&CASE_C, ["--origin", "m/48'/0'/0'/2'"]),
        (&CASE_D, ["--account", "0"]),
        (&CASE_D, ["--own-account-max", "3"]),
    ] {
        let out = restore(
            case,
            &bundle(case),
            &[extra[0], extra[1], "--search-address", case.addr],
        );
        assert_eq!(out.code, 0, "{} {extra:?}: {}", case.name, out.stderr);
        assert!(out.stdout.contains(case.addr), "{} {extra:?}", case.name);
    }
}

#[test]
fn flags_that_contradict_the_card_paths_are_refused_with_both_named() {
    const I: Case = Case {
        name: "I",
        scheme: "wsh-sortedmulti",
        keys: &[],
        md1: "md1pcj0rsqq9pfdssnk2fdssn72sqrqsuy9qqjtfd9csycklzy",
        wallet_id: "c4a1a83b",
        addr: "bc1qq3gcxntwfjhhz36tz0ready8a5tl66df7m5wkw5d0wrvzces06kqe5k6ev",
    };
    let cosigner = bundle(&CASE_C).mk1[1].clone();
    let run = |md1: &str, extra: &[&str]| {
        let mut args = s(&["restore", "--network", "mainnet", "--from"]);
        args.push(format!("phrase={ABANDON}"));
        args.extend(s(&["--md1", md1, "--search-address", CASE_C.addr]));
        args.extend(s(extra));
        mn(&args)
    };
    let cos: Vec<&str> = cosigner
        .iter()
        .flat_map(|c| ["--cosigner", c.as_str()])
        .collect();
    let with = |extra: &[&str]| {
        let mut v = cos.clone();
        v.extend_from_slice(extra);
        v.iter().map(|x| x.to_string()).collect::<Vec<_>>()
    };
    let refused = |md1: &str, extra: &[String], says: &str| {
        let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
        let out = run(md1, &extra);
        let out = if extra.iter().any(|a| a.starts_with("@0=")) {
            // `@N=` does not combine with an address search.
            let mut args = s(&["restore", "--network", "mainnet", "--from"]);
            args.push(format!("phrase={ABANDON}"));
            args.extend(s(&["--md1", md1]));
            args.extend(s(&extra));
            mn(&args)
        } else {
            out
        };
        assert_eq!(out.code, 2, "{says}: {}{}", out.stdout, out.stderr);
        assert!(out.stderr.contains(says), "{says}: {}", out.stderr);
        assert!(out.stdout.is_empty(), "{}", out.stdout);
    };
    refused(
        CASE_C.md1,
        &with(&["--account", "5"]),
        "--md1 carries the paths m/48'/0'/0'/2', m/48'/0'/7'/2', and --account 5 names m/48'/0'/5'/2'.",
    );
    refused(
        CASE_C.md1,
        &with(&["--origin", "m/48'/0'/5'/2'"]),
        "--md1 carries the paths m/48'/0'/0'/2', m/48'/0'/7'/2', and --origin names m/48'/0'/5'/2'.",
    );
    refused(
        I.md1,
        &with(&["--own-account-max", "3"]),
        "--md1 carries the paths m/48'/0'/5'/2', m/48'/0'/7'/2', and --own-account-max 3 reaches only up to m/48'/0'/2'/2'.",
    );
    // A key card at 7' against a card that declares account 1 and 0 only.
    refused(
        CASE_A.md1,
        &with(&[]),
        "--md1 carries the paths m/48'/0'/0'/2', m/48'/0'/1'/2', and a --cosigner key card names m/48'/0'/7'/2'.",
    );
    // Assigned to a slot that declares another path.
    let assigned: Vec<String> = cosigner
        .iter()
        .flat_map(|c| ["--cosigner".to_string(), format!("@0={c}")])
        .collect();
    refused(
        CASE_C.md1,
        &assigned,
        "--md1 carries the path m/48'/0'/0'/2' for @0, and the --cosigner @0 key card names m/48'/0'/7'/2'.",
    );
    let _ = (I.name, I.scheme, I.keys, I.wallet_id, I.addr, A5);
}

#[test]
fn assigned_slots_sit_at_the_declared_paths() {
    let cards = bundle(&CASE_C);
    let mut args = s(&["restore", "--network", "mainnet", "--from"]);
    args.push(format!("phrase={ABANDON}"));
    args.extend(s(&["--md1", CASE_C.md1]));
    for c in &cards.mk1[1] {
        args.extend(["--cosigner".to_string(), format!("@1={c}")]);
    }
    let out = mn(&args);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains(CASE_C.addr), "{}", out.stdout);
}

#[test]
fn testnet_cosigner_in_a_mainnet_wallet_stays_refused() {
    const MD1: &str = "md1pnfp6qqq9pfdsssjjtvywz2sqrqsuy9qj37da6cp8q47u";
    let mut args = s(&["bundle"]);
    args.extend(slot_args("wsh-sortedmulti", &[A0, BT]));
    args.extend(s(&[
        "--allow-coin-type-mismatch",
        "--md1-form",
        "template",
        "--group-size",
        "0",
        "--no-engraving-card",
        "--json",
    ]));
    let out = mn(&args);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let j: Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(strings(&j["md1"]), [MD1]);

    let mut args = s(&["restore", "--network", "mainnet", "--from"]);
    args.push(format!("phrase={ABANDON}"));
    args.extend(s(&["--md1", MD1]));
    for c in strings(&j["mk1"][1]) {
        args.extend(s(&["--cosigner", &c]));
    }
    args.extend(s(&["--search-address", CASE_D.addr]));
    let out = mn(&args);
    assert_eq!(out.code, 8, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stderr.contains("network mismatch (coin type)"),
        "{}",
        out.stderr
    );
}

/// B's key card at m/48'/0'/0'/2'.
const SEAT_MK1_B: &[&str] = &[
    "mk1pp9d3ppqpcq3ydzk0zux3r03q5zg3vs7llvu2xd8x2rk7av9gmew82jq5zap9302ynhp37ggd6z5u4emag0zr8gh9upnje492nnxgfgsja8v",
    "mk1pp9d3pppwyp4dfykwfkgg6fxyxetdcmythf4hsqzd3v879jprztejzs7ru4ky9j4kvj4gld3u2z7d",
];

/// The wallet at `addr` is not one the card allows: no key may sit at a slot
/// whose path or master fingerprint says otherwise.
fn assert_no_seating(md1: &str, addr: &str) {
    let mut args = s(&["restore", "--network", "mainnet", "--from"]);
    args.push(format!("phrase={ABANDON}"));
    args.extend(s(&["--md1", md1, "--search-address", addr]));
    for c in SEAT_MK1_B {
        args.extend(s(&["--cosigner", c]));
    }
    let out = mn(&args);
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    assert!(out.stderr.contains("search mismatch"), "{}", out.stderr);
}

#[test]
fn a_key_never_sits_at_a_slot_with_another_fingerprint() {
    // multi(2,A,B) with both fingerprints declared; the address is multi(2,B,A).
    assert_no_seating(
        "md1pq2tvyyy4qqxppsg2z7z883w6ptwrg3hcscnvmdt405dnw5",
        "bc1qsks3qr92vdnr80q6y9vv6h4qwlzza9w8ts2pjp74wjj6ahvud5dsc3vhxe",
    );
}

#[test]
fn a_key_never_sits_at_a_slot_with_another_path() {
    // @1 declares 48'/0'/1'/2'; B's card is its 48'/0'/0'/2' key.
    assert_no_seating(
        "md1pg2tvyyy5jmpprj5qqcyxppgudhh4e2u6kzf7",
        "bc1qfh8mp50mzvchjc5yuc06sexj3f2rxx32dfrshsys9ryvdqxxvyhqhzu5vj",
    );
}

#[test]
fn verify_bundle_accepts_the_template_cards_with_paths() {
    for case in [&CASE_A, &CASE_C, &CASE_D] {
        let cards = bundle(case);
        // The bundle's `--slot` set is not read here (the seed is `--from`),
        // so it is not given.
        let mut args = s(&[
            "verify-bundle",
            "--network",
            "mainnet",
            "--scheme",
            case.scheme,
            "--threshold",
            "2",
        ]);
        for c in &cards.md1 {
            args.extend(s(&["--md1", c]));
        }
        for c in cards.mk1.concat() {
            args.extend(s(&["--mk1", &c]));
        }
        args.extend(["--from".to_string(), format!("phrase={ABANDON}")]);
        for (key, card) in case.keys.iter().zip(&cards.mk1) {
            if key.0 != "abandon" {
                for c in card {
                    args.extend(s(&["--cosigner", c]));
                }
            }
        }
        args.extend(s(&["--search-address", case.addr]));
        let out = mn(&args);
        assert_eq!(out.code, 0, "{}: {}{}", case.name, out.stdout, out.stderr);
        assert!(!cards.json.is_empty());
    }
}

#[test]
fn restore_one_account_cannot_silently_use_both_declared_accounts() {
    let cards = bundle(&CASE_A);
    for only in ["0", "1"] {
        let out = restore(
            &CASE_A,
            &cards,
            &["--account", only, "--search-address", CASE_A.addr],
        );
        assert_ne!(out.code, 0, "{}", out.stdout);
        assert!(!out.stdout.contains(CASE_A.addr));
    }
}

#[test]
fn second_cosigners_seed_card_is_found_on_both_verification_routes() {
    // BIP39 English vector 2 ("legal winner ... yellow"), holder B7.
    let ms1 = ms_codec::encode(
        ms_codec::Tag::ENTR,
        &ms_codec::Payload::Entr(vec![0x7f; 16]),
    )
    .unwrap();
    let case = &CASE_C;
    for template in [true, false] {
        let cards = if template {
            bundle(case)
        } else {
            let mut argv = s(&["bundle"]);
            argv.extend(slot_args(case.scheme, case.keys));
            argv.extend(s(&["--group-size", "0", "--no-engraving-card", "--json"]));
            let out = mn(&argv);
            assert_eq!(out.code, 0, "{}", out.stderr);
            let j: Value = serde_json::from_str(&out.stdout).unwrap();
            Cards {
                md1: strings(&j["md1"]),
                mk1: j["mk1"].as_array().unwrap().iter().map(strings).collect(),
                json: out.stdout,
            }
        };
        let mut args = s(&["verify-bundle", "--json", "--ms1", &ms1]);
        if template {
            args.extend(s(&[
                "--network",
                "mainnet",
                "--scheme",
                case.scheme,
                "--threshold",
                "2",
                "--search-address",
                case.addr,
            ]));
            args.extend(["--from".into(), format!("phrase={ABANDON}")]);
            for chunk in &cards.mk1[1] {
                args.extend(s(&["--cosigner", chunk]));
            }
        } else {
            args.extend(slot_args(case.scheme, case.keys));
        }
        for chunk in &cards.md1 {
            args.extend(s(&["--md1", chunk]));
        }
        for chunk in cards.mk1.concat() {
            args.extend(s(&["--mk1", &chunk]));
        }
        let out = mn(&args);
        assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
        let message = if template {
            "holds the key of cosigner slot @1"
        } else {
            "holds a key of this wallet"
        };
        assert!(out.stdout.contains(message), "{}", out.stdout);
    }
}

#[test]
fn declared_master_is_not_evidence_from_a_bare_key() {
    let mut args = s(&["restore", "--network", "mainnet", "--from"]);
    args.push(format!("phrase={ABANDON}"));
    args.extend(s(&[
        "--md1",
        "md1pq2tvyyy4qqxppsg2z7z883w6ptwrg3hcscnvmdt405dnw5",
        "--origin",
        "m/48'/0'/0'/2'",
        "--cosigner",
    ]));
    args.push(format!("@1={}", B0.3));
    let out = mn(&args);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr
            .contains("master fingerprint for @1 was not checked"),
        "{}",
        out.stderr
    );
}
