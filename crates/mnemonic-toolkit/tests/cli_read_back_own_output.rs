//! What the program made must be read again by the program: the descriptor that
//! `restore --md1` prints against the plates and the seed it came from, and the
//! envelope of `import-wallet --json` in `export-wallet`.

use assert_cmd::Command;
use bitcoin::bip32::Xpub;
use serde_json::Value;
use std::str::FromStr;

const SEED_A: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const SEED_B: &str =
    "letter advice cage absurd amount doctor acoustic avoid letter advice cage above";
const SEED_C: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";

/// Exit code, stdout, stderr.
fn run(args: &[&str], stdin: &str) -> (i32, String, String) {
    let out = Command::cargo_bin("mnemonic")
        .expect("mnemonic binary builds")
        .arg("--allow-argv-secret")
        .args(args)
        .write_stdin(stdin)
        .output()
        .expect("spawn mnemonic");
    (
        out.status.code().expect("exit code"),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}: {text}"))
}

/// The scheme flags and `--slot` values of a wallet of one key or 2 of 2.
fn wallet(multisig: bool) -> (Vec<String>, Vec<String>) {
    let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    if multisig {
        (
            own(&[
                "--scheme",
                "wsh-sortedmulti",
                "--threshold",
                "2",
                "--multisig-path-family",
                "bip48",
            ]),
            own(&[
                "--slot",
                &format!("@0.phrase={SEED_A}"),
                "--slot",
                &format!("@1.phrase={SEED_B}"),
            ]),
        )
    } else {
        (
            own(&["--scheme", "bip84"]),
            own(&["--slot", &format!("@0.phrase={SEED_A}")]),
        )
    }
}

fn refs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

/// `--ms1`, `--mk1` and `--md1` with every card of a `bundle --json`.
fn cards(bundle: &Value) -> Vec<String> {
    fn add(flag: &str, v: &Value, out: &mut Vec<String>) {
        match v {
            Value::String(s) if !s.is_empty() => out.extend([flag.to_string(), s.clone()]),
            Value::Array(a) => a.iter().for_each(|x| add(flag, x, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for flag in ["ms1", "mk1", "md1"] {
        add(&format!("--{flag}"), &bundle[flag], &mut out);
    }
    out
}

fn only(cards: &[String], flags: &[&str]) -> Vec<String> {
    cards
        .chunks(2)
        .filter(|c| flags.contains(&c[0].as_str()))
        .flatten()
        .cloned()
        .collect()
}

fn bundle(args: &[&str]) -> Value {
    let (code, out, err) = run(
        &[&["bundle", "--network", "signet", "--json"], args].concat(),
        "",
    );
    assert!(code == 0 || code == 4, "bundle: exit {code}\n{err}");
    json(&out)
}

/// The plates of a wallet and the descriptor `restore --md1` makes of them.
fn plates_and_restored(multisig: bool) -> (Vec<String>, String) {
    let (scheme, slots) = wallet(multisig);
    let plates = cards(&bundle(&refs(&[scheme, slots].concat())));
    let md1 = only(&plates, &["--md1"]);
    let mut args = vec!["restore", "--network", "signet", "--format", "descriptor"];
    args.extend(refs(&md1));
    let (code, out, err) = run(&args, "");
    assert_eq!(code, 0, "restore: {err}");
    (plates, out.trim().to_string())
}

fn verify(args: &[&str]) -> (i32, Value) {
    let (code, out, _err) = run(
        &[&["verify-bundle", "--network", "signet", "--json"], args].concat(),
        "",
    );
    (code, json(&out))
}

/// The row of the key of `mk1_xpub_match`, one per key card.
fn key_rows(result: &Value) -> Vec<bool> {
    result["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["name"].as_str().unwrap().starts_with("mk1_xpub_match"))
        .map(|c| c["passed"].as_bool().unwrap())
        .collect()
}

#[test]
fn the_restored_descriptor_fits_the_plates_it_came_from() {
    for multisig in [false, true] {
        let (plates, restored) = plates_and_restored(multisig);
        let held = only(&plates, &["--mk1", "--md1"]);
        let mut args = vec!["--descriptor", restored.as_str()];
        args.extend(refs(&held));
        let (code, result) = verify(&args);
        assert_eq!(result["result"], "ok", "multisig {multisig}: {result:#}");
        assert_eq!(code, 0);
    }
}

#[test]
fn plates_made_of_the_restored_descriptor_fit_the_seeds() {
    for multisig in [false, true] {
        let (plates, restored) = plates_and_restored(multisig);
        let mut new = cards(&bundle(&["--descriptor", &restored]));
        new.extend(only(&plates, &["--ms1"]));
        let (scheme, slots) = wallet(multisig);
        let args = [scheme, slots, new].concat();
        let (code, result) = verify(&refs(&args));
        assert_eq!(result["result"], "ok", "multisig {multisig}: {result:#}");
        assert_eq!(code, 0);
    }
}

#[test]
fn the_seed_fits_the_restored_descriptor() {
    for multisig in [false, true] {
        let (_plates, restored) = plates_and_restored(multisig);
        let import = [
            "import-wallet",
            "--blob",
            "-",
            "--format",
            "descriptor",
            "--network",
            "signet",
            "--json",
        ];
        let seed = format!("@0.phrase={SEED_A}");
        let (code, out, err) = run(&[&import[..], &["--slot", &seed]].concat(), &restored);
        assert_eq!(code, 0, "import-wallet, multisig {multisig}: {err}");
        assert!(json(&out)[0]["bundle"]["ms1"][0]
            .as_str()
            .unwrap()
            .starts_with("ms1"));

        let (code, envelope, err) = run(&import, &restored);
        assert_eq!(code, 0, "{err}");
        let take = [
            "bundle",
            "--import-json",
            "-",
            "--network",
            "signet",
            "--slot",
        ];
        let (code, _out, err) = run(&[&take[..], &[seed.as_str()]].concat(), &envelope);
        assert!(
            code == 0 || code == 4,
            "bundle, multisig {multisig}: exit {code}\n{err}"
        );

        // Another seed is still refused, by both.
        let other = format!("@0.phrase={SEED_C}");
        let (code, _out, err) = run(&[&import[..], &["--slot", &other]].concat(), &restored);
        assert_eq!(code, 1, "{err}");
        let (code, _out, err) = run(&[&take[..], &[other.as_str()]].concat(), &envelope);
        assert_eq!(code, 1, "{err}");
    }
}

/// No warning calls such plates inconsistent either: 00000000 is not another
/// parent. A parent that is stated and wrong still gets the warning.
#[test]
fn a_parent_fingerprint_that_is_not_stated_gets_no_warning() {
    let stated = |text: &str, parent: [u8; 4]| {
        let from = text.find("tpub").unwrap();
        let to = from + text[from..].find('/').unwrap();
        let mut key = Xpub::from_str(&text[from..to]).unwrap();
        key.parent_fingerprint = parent.into();
        format!("{}{key}{}", &text[..from], &text[to..])
    };
    let (plates, restored) = plates_and_restored(false);
    let restored = restored.split('#').next().unwrap();
    let mut seed = wallet(false).1;
    seed.extend(only(&plates, &["--ms1"]));
    // New plates of the restored descriptor, against the seed.
    let said = |parent| {
        let held = cards(&bundle(&["--descriptor", &stated(restored, parent)]));
        let head = ["verify-bundle", "--network", "signet", "--scheme", "bip84"];
        let (code, _out, err) = run(&[&head[..], &refs(&seed), &refs(&held)].concat(), "");
        (code, err)
    };
    let (code, err) = said([0; 4]);
    assert_eq!(code, 0, "{err}");
    assert!(!err.contains("does not match"), "{err}");
    let (code, err) = said([1, 2, 3, 4]);
    assert_eq!(code, 1, "{err}");
    let another = "parent_fingerprint (01020304) does not match";
    assert!(err.contains(another), "{err}");

    // Nor is it given as the master fingerprint of a key at depth 1, whose
    // parent is the master.
    let from = format!("phrase={SEED_A}");
    let convert = ["convert", "--from", &from, "--network", "signet"];
    let to = ["--to", "xpub", "--path", "m/0h", "--scheme", "bip84"];
    let (code, out, err) = run(&[&convert[..], &to].concat(), "");
    assert_eq!(code, 0, "{err}");
    let key = out.split_whitespace().find(|w| w.starts_with("tpub"));
    let key = format!("{}/", key.unwrap());
    let bare = |parent| {
        let from = format!("xpub={}", stated(&key, parent).trim_end_matches('/'));
        let to = ["--network", "signet", "--to", "fingerprint"];
        run(&[&["convert", "--from", &from], &to[..]].concat(), "")
    };
    let (code, _out, err) = bare([0; 4]);
    assert_eq!(code, 2, "{err}");
    assert!(!err.contains("00000000"), "{err}");
    let (code, _out, err) = bare([0xb8, 0x68, 0x8d, 0xf1]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("The master fingerprint is b8688df1"), "{err}");
}

/// Only an xpub that states no parent fingerprint is let through: another
/// stated one, and another chain code, stay a mismatch.
#[test]
fn another_xpub_is_still_a_mismatch() {
    let (plates, restored) = plates_and_restored(false);
    let held = only(&plates, &["--mk1", "--md1"]);
    let from = restored.find("tpub").unwrap();
    let to = from + restored[from..].find('/').unwrap();
    let right = Xpub::from_str(&restored[from..to]).unwrap();
    assert_eq!(right.parent_fingerprint, [0x99, 0xfd, 0xe4, 0x13].into());
    let mut parent = right;
    parent.parent_fingerprint = [1, 2, 3, 4].into();
    let mut chain = right;
    chain.chain_code = [7; 32].into();
    for wrong in [parent, chain] {
        let text = format!("{}{wrong}{}", &restored[..from], &restored[to..]);
        let text = text.split('#').next().unwrap();
        let mut args = vec!["--descriptor", text];
        args.extend(refs(&held));
        let (code, result) = verify(&args);
        assert_eq!(code, 1, "{result:#}");
        assert_eq!(key_rows(&result), [false], "{result:#}");
    }
}

/// `m/48'/1'/0'/2'` of the three seeds.
const KEYS: [&str; 3] = [
    "[b8688df1/48'/1'/0'/2']tpubDEfobrrtptRTbKf4gysDhoabneABDTAcdj3Vbn4XwPsLE2pmqpizSPRG6zHsbAMuiSgWmWPsYCLHTKTPpyrGJ5rAoTpKoQNZcxodiPf2tSJ",
    "[28645006/48'/1'/0'/2']tpubDEwqCvJxKwKWX9xvRe48uofWJn1Y89Jn8UeH1Efrjb1UEVjUDy3URYTiqWaVCW7WdvHrL8XrSihHEhTwv5H3VDJoakjuCHiAnr6xcF2Xm4s",
    "[3f635a63/48'/1'/0'/2']tpubDFPtPArj4GzBEFHohegg1Xatrc1Fi9oSox5LzuSRX91miwQxuUrEpBxpvDRsmZYJKYFhgdK3UStsjC8JKXfUbMinjFqiEM4uNwzVaCaHpys",
];

/// `[fingerprint/path]`, and the key, of one of `KEYS`.
fn key(i: usize) -> (&'static str, &'static str) {
    let (origin, xpub) = KEYS[i].split_once(']').unwrap();
    (&origin[1..9], xpub)
}

/// Plates made of keys alone state no master fingerprint. The seed that has
/// the key is then the right one; another one is not.
#[test]
fn the_right_seed_is_taken_by_plates_that_state_no_fingerprint() {
    let path = "m/48'/1'/0'/2'";
    for multisig in [false, true] {
        let mut args: Vec<String> = Vec::new();
        let count = if multisig { 2 } else { 1 };
        for i in 0..count {
            args.extend(["--slot".to_string(), format!("@{i}.xpub={}", key(i).1)]);
            args.extend(["--slot".to_string(), format!("@{i}.path={path}")]);
        }
        let scheme: &[&str] = if multisig {
            &["--scheme", "wsh-sortedmulti", "--threshold", "2"]
        } else {
            &["--descriptor", "wsh(pk(@0/<0;1>/*))"]
        };
        let plates = cards(&bundle(&[scheme, &refs(&args)].concat()));
        let md1 = only(&plates, &["--md1"]);
        let restore = |from: &[&str]| {
            let head = ["restore", "--network", "signet", "--format", "descriptor"];
            run(&[&head[..], &refs(&md1), from].concat(), "")
        };
        let (code, without_seed, err) = restore(&[]);
        assert_eq!(code, 0, "{err}");
        for seed in &[SEED_A, SEED_B][..count] {
            let (code, out, err) = restore(&["--from", &format!("phrase={seed}")]);
            assert_eq!(code, 0, "multisig {multisig}: {err}");
            assert_eq!(out, without_seed);
        }
        let (code, _out, err) = restore(&["--from", &format!("phrase={SEED_C}")]);
        assert_eq!(code, 1, "{err}");
    }
}

/// A seed given with a wallet file has the master fingerprint: plates with
/// another one would be called wrong by `restore --md1` with that very seed.
#[test]
fn no_plates_with_a_fingerprint_that_the_seed_denies() {
    let wallet = |stated: &str| {
        let (a, b) = (KEYS[0], key(1).1);
        format!("wsh(sortedmulti(2,{a}/<0;1>/*,[{stated}/48'/1'/0'/2']{b}/<0;1>/*))")
    };
    let import = [
        "import-wallet",
        "--blob",
        "-",
        "--format",
        "descriptor",
        "--network",
        "signet",
        "--json",
    ];
    let seed = format!("@1.phrase={SEED_B}");
    let with_seed = ["--slot", seed.as_str()];
    let take = ["bundle", "--import-json", "-", "--network", "signet"];
    let right = key(1).0;
    for (stated, want) in [("deadbeef", 2), ("00000000", 0), (right, 0)] {
        let (code, _out, err) = run(&[&import[..], &with_seed].concat(), &wallet(stated));
        assert_eq!(code, want, "import-wallet, {stated}: {err}");
        if want == 2 {
            assert!(err.contains(stated) && err.contains(right), "{err}");
        }
        let (code, envelope, err) = run(&import, &wallet(stated));
        assert_eq!(code, 0, "{err}");
        let (code, _out, err) = run(&[&take[..], &with_seed].concat(), &envelope);
        assert_eq!(code, want, "bundle, {stated}: {err}");
        if want == 2 {
            assert!(err.contains(stated) && err.contains(right), "{err}");
        }
    }
}

/// `import-wallet` with a multisig setup file of the first two keys, `a` and
/// `b` written before them.
fn setup_file(a: &str, b: &str) -> (i32, String, String) {
    let mut file = "Name: T\nPolicy: 2 of 2\nFormat: P2WSH\n".to_string();
    for (before, i) in [(a, 0), (b, 1)] {
        file += &format!("Derivation: m/48'/1'/0'/2'\n{before}{}\n", key(i).1);
    }
    run(
        &[
            "import-wallet",
            "--blob",
            "-",
            "--format",
            "coldcard-multisig",
            "--network",
            "signet",
            "--json",
        ],
        &file,
    )
}

/// One `XFP:` line stands for every key without its own: advised to the holder
/// of two devices, it gives the second key the fingerprint of the first.
#[test]
fn a_setup_file_without_fingerprints_is_told_to_name_each() {
    let (code, _out, err) = setup_file("", "");
    assert_eq!(code, 2, "{err}");
    assert!(
        err.contains("one `<XFP>: <xpub>` line for each cosigner"),
        "{err}"
    );
    let own = |i: usize| format!("{}: ", key(i).0);
    let (code, out, err) = setup_file(&own(0), &own(1));
    assert_eq!(code, 0, "{err}");
    assert!(out.contains(KEYS[0]) && out.contains(KEYS[1]), "{out}");
}

/// `import-wallet` has no `--slot @N.path=`.
#[test]
fn two_keys_with_one_origin_get_a_remedy_that_works() {
    let same = format!("{}: ", key(0).0);
    let (code, _out, err) = setup_file(&same, &same);
    assert_eq!(code, 2, "{err}");
    assert!(
        err.contains("in a wallet file") && err.contains("00000000"),
        "{err}"
    );
    let (code, _out, err) = setup_file("00000000: ", "00000000: ");
    assert_eq!(code, 0, "{err}");
}

/// `restore` has no `--wallet-name`.
#[test]
fn restore_for_specter_gives_a_remedy_that_works() {
    let from = format!("phrase={SEED_A}");
    let restore = ["restore", "--network", "signet", "--scheme", "bip84"];
    let restore = [&restore[..], &["--from", &from, "--format"]].concat();
    let (code, _out, err) = run(&[&restore[..], &["specter"]].concat(), "");
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("--format descriptor"), "{err}");
    let (code, descriptor, err) = run(&[&restore[..], &["descriptor"]].concat(), "");
    assert_eq!(code, 0, "{err}");
    let export = ["export-wallet", "--network", "signet", "--format"];
    let named = ["specter", "--wallet-name", "T", "--descriptor"];
    let (code, _out, err) = run(&[&export[..], &named, &[descriptor.trim()]].concat(), "");
    assert_eq!(code, 0, "{err}");
}

/// Bitcoin Core reads `sortedmulti()` only as the whole of `sh()` or `wsh()`
/// ("A function is needed within P2WSH"): no new wallet with one deeper down.
#[test]
fn no_new_wallet_with_a_nested_sorted_multisig() {
    let spec = |multi: &str| {
        let sorted = serde_json::json!({ multi: {"k": 2, "keys": &KEYS[..2]} });
        let late = serde_json::json!({"and_v": [
            {"wrap": {"w": "v", "sub": {"pk": KEYS[2]}}}, {"older": 100}]});
        serde_json::json!({"schema_version": 1, "wrapper": "wsh", "root": {"or_d": [sorted, late]}})
            .to_string()
    };
    let build = ["build-descriptor", "--spec", "-", "--network", "signet"];
    let (code, _out, err) = run(&build, &spec("multi"));
    assert_eq!(code, 0, "{err}");
    let (code, out, err) = run(&build, &spec("sortedmulti"));
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(
        err.contains("root.or_d[0]") && err.contains("Bitcoin Core"),
        "{err}"
    );
}

/// The same for the files made for other programs, and `sortedmulti_a()` only
/// as a whole leaf.
#[test]
fn no_file_for_a_nested_sorted_multisig() {
    let all: Vec<String> = KEYS.iter().map(|k| format!("{k}/<0;1>/*")).collect();
    let (a, b, c) = (&all[0], &all[1], &all[2]);
    let nums = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
    let late = format!("and_v(v:pk({c}),older(100))");
    let export = |descriptor: &str, format: &str| {
        let head = ["export-wallet", "--network", "signet", "--wallet-name"];
        run(
            &[
                &head[..],
                &["ab", "--descriptor", descriptor, "--format", format],
            ]
            .concat(),
            "",
        )
    };
    for nested in [
        format!("wsh(or_d(sortedmulti(2,{a},{b}),{late}))"),
        format!("sh(wsh(or_d(sortedmulti(2,{a},{b}),{late})))"),
        format!("tr({nums},and_v(v:sortedmulti_a(2,{a},{b}),older(100)))"),
    ] {
        for format in ["bitcoin-core", "bsms", "bip388"] {
            let (code, out, err) = export(&nested, format);
            assert_eq!((code, out.as_str()), (2, ""), "{format} {nested}: {err}");
            assert!(err.contains("Bitcoin Core"), "{format} {nested}: {err}");
        }
        // The text itself is still given, for who has such a wallet.
        assert_eq!(export(&nested, "descriptor").0, 0, "{nested}");
    }
    for whole in [
        format!("wsh(sortedmulti(2,{a},{b}))"),
        format!("sh(wsh(sortedmulti(2,{a},{b})))"),
        format!("sh(sortedmulti(2,{a},{b}))"),
        format!("wsh(or_d(multi(2,{a},{b}),{late}))"),
        format!("tr({c},sortedmulti_a(2,{a},{b}))"),
        format!("tr({nums},{{sortedmulti_a(2,{a},{b}),pk({c})}})"),
    ] {
        let (code, _out, err) = export(&whole, "bitcoin-core");
        assert_eq!(code, 0, "{whole}: {err}");
    }
}

/// Sparrow, Nunchuk and Coldcard write `/**` in a BSMS file. Its envelope must
/// give every format the same wallet as the descriptor with `/<0;1>/*`.
#[test]
fn an_envelope_with_double_star_is_exported() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/wallet_import/published/sparrow/bsms-multisig-1.bsms"
    );
    let (code, envelope, err) = run(&["import-wallet", "--blob", file, "--json"], "");
    assert_eq!(code, 0, "{err}");
    let written = json(&envelope)[0]["bundle"]["descriptor"]
        .as_str()
        .unwrap()
        .to_string();
    let wide = written
        .split('#')
        .next()
        .unwrap()
        .replace("/**", "/<0;1>/*");
    let import = ["import-wallet", "--blob", "-", "--format", "descriptor"];
    let (code, wide_envelope, err) = run(&[&import[..], &["--json"]].concat(), &wide);
    assert_eq!(code, 0, "{err}");
    for format in [
        "descriptor",
        "bitcoin-core",
        "bip388",
        "bsms",
        "sparrow",
        "electrum",
        "specter",
        "coldcard-multisig",
        "jade",
    ] {
        let export = |envelope: &str| {
            let (code, out, err) = run(
                &[
                    "export-wallet",
                    "--from-import-json",
                    "-",
                    "--wallet-name",
                    "ab",
                    "--format",
                    format,
                ],
                envelope,
            );
            assert_eq!(code, 0, "{format}: {err}");
            out
        };
        let (a, b) = (export(&envelope), export(&wide_envelope));
        if format == "bitcoin-core" {
            // The time stamp aside.
            let descs = |t: &str| json(t).as_array().map(|a| a.len());
            assert_eq!(descs(&a), descs(&b));
            assert!(a.contains("/0/*") && a.contains("/1/*"), "{a}");
        } else {
            assert_eq!(a, b, "{format}");
        }
    }
}

/// Every file of `export-wallet` that `import-wallet` has a reader for is read
/// back, with its `--format` and (but for the bare descriptor) without, as the
/// wallet it was made from.
#[test]
fn import_wallet_reads_every_file_that_export_wallet_writes() {
    let dir = tempfile::tempdir().unwrap();
    let both = [
        "bitcoin-core",
        "bsms",
        "descriptor",
        "electrum",
        "sparrow",
        "specter",
    ];
    for multisig in [false, true] {
        let (scheme, slots) = wallet(multisig);
        let made = bundle(&[&refs(&scheme)[..], &refs(&slots)].concat());
        let md1 = only(&cards(&made), &["--md1"]);
        let args = [
            &["restore", "--network", "signet", "--format", "descriptor"][..],
            &refs(&md1),
        ]
        .concat();
        let (code, descriptor, err) = run(&args, "");
        assert_eq!(code, 0, "{err}");
        let descriptor = descriptor.trim();
        // The keys of the wallet as watch-only slots: some formats need --scheme.
        let mut watch = scheme.clone();
        for (n, key) in descriptor.split('[').skip(1).enumerate() {
            let (origin, key) = key.split_once(']').unwrap();
            let (fingerprint, path) = origin.split_once('/').unwrap();
            let xpub = key.split('/').next().unwrap();
            for (name, value) in [
                ("fingerprint", fingerprint),
                ("path", &format!("m/{path}")),
                ("xpub", xpub),
            ] {
                watch.extend(["--slot".into(), format!("@{n}.{name}={value}")]);
            }
        }
        let own: &[&str] = if multisig {
            &["coldcard-multisig", "jade"]
        } else {
            &["coldcard"]
        };
        for format in both.iter().chain(own) {
            let file = dir.path().join(format!("{format}-{multisig}"));
            let path = file.to_str().unwrap();
            let args = [
                "export-wallet",
                "--network",
                "signet",
                "--format",
                format,
                "--wallet-name",
                "w",
                "--out",
                path,
            ];
            let args = [&args[..], &refs(&watch)].concat();
            let (code, _, err) = run(&args, "");
            assert_eq!(code, 0, "{format}: {err}");
            for flag in [&["--format", format][..], &[]] {
                if *format == "descriptor" && flag.is_empty() {
                    continue;
                }
                let args = [
                    &[
                        "import-wallet",
                        "--network",
                        "signet",
                        "--json",
                        "--blob",
                        path,
                    ][..],
                    flag,
                ]
                .concat();
                let (code, envelope, err) = run(&args, "");
                assert_eq!(code, 0, "{format} {flag:?}: {err}");
                let back = dir.path().join("envelope.json");
                std::fs::write(&back, envelope).unwrap();
                let args = [
                    "export-wallet",
                    "--network",
                    "signet",
                    "--format",
                    "descriptor",
                    "--from-import-json",
                    back.to_str().unwrap(),
                ];
                let (code, again, err) = run(&args, "");
                assert_eq!(code, 0, "{format} {flag:?}: {err}");
                assert_eq!(again.trim(), descriptor, "{format} {flag:?}");
            }
        }
    }
}

/// `restore --md1 -` reads the strings of the card from stdin, one on a line,
/// as `repair --md1 -` and `inspect --md1 -` do.
#[test]
fn restore_reads_the_card_from_stdin() {
    for multisig in [false, true] {
        let (scheme, slots) = wallet(multisig);
        let made = bundle(&[&refs(&scheme)[..], &refs(&slots)].concat());
        let flags = only(&cards(&made), &["--md1"]);
        let args = [&["restore", "--network", "signet"][..], &refs(&flags)].concat();
        let (code, want, err) = run(&args, "");
        assert_eq!(code, 0, "{err}");
        let strings: Vec<&str> = refs(&flags).into_iter().skip(1).step_by(2).collect();
        assert!(strings.len() > 1, "{strings:?}");
        let grouped: Vec<String> = strings
            .iter()
            .map(|s| {
                let letters: Vec<char> = s.chars().collect();
                let groups = letters.chunks(5).map(|g| g.iter().collect::<String>());
                groups.collect::<Vec<_>>().join(" ")
            })
            .collect();
        let dash = ["restore", "--network", "signet", "--md1", "-"];
        for text in [
            strings.join("\n"),
            format!("\n{}\n\n", grouped.join("\r\n")),
        ] {
            let (code, out, err) = run(&dash, &text);
            assert_eq!(code, 0, "{err}");
            assert_eq!(out, want);
        }
        let (code, out, err) = run(&dash, "\n");
        assert_eq!((code, out.as_str()), (2, ""), "{err}");
        // One stdin, one reader; and the card is given in one way.
        for more in [
            &["--from", "phrase=-"][..],
            &["--from", "phrase=@env:X", "--passphrase", "-"],
            &["--from", "phrase=@env:X", "--passphrase-stdin"],
            &["--md1", "-"],
            &["--md1", strings[0]],
        ] {
            let (code, out, err) = run(&[&dash[..], more].concat(), strings[0]);
            assert_eq!((code, out.as_str()), (64, ""), "{more:?}: {err}");
        }
    }
}

/// The base58 text of a public key can hold `uprv` and the like by chance. Such
/// a key is no private key; a private one is still refused, wherever it stands.
#[test]
fn a_public_key_with_prv_in_its_text_is_no_private_key() {
    // m/48h/1h/2714h/2h of the published phrase "abandon ... about".
    const KEY: &str = "tpubDERQYtN8Cd6FGTT2hsS3FzHFDexxvfMbtvKkKR2ky2PyvR6WdmksCTP6WWGL6WWKBuprvTHPttTEeifbKqLjQScegALDmrpnPrd2S4AcavT";
    let ours = "--slot @0.fingerprint=73c5da0a --slot @0.path=m/48h/1h/2714h/2h --slot";
    let other = "--network signet --path m/48h/1h/2714h/2h --to xpub --from phrase=-";
    let other: Vec<&str> = "convert".split(' ').chain(other.split(' ')).collect();
    let other = run(&other, SEED_A).1;
    let other = format!("@1.xpub={}", other.trim().trim_start_matches("xpub: "));
    let mut args: Vec<&str> =
        "export-wallet --network signet --scheme wsh-sortedmulti --threshold 2"
            .split(' ')
            .chain(ours.split(' '))
            .collect();
    let slot = format!("@0.xpub={KEY}");
    args.extend([
        &slot,
        "--slot",
        &other,
        "--slot",
        "@1.path=m/48h/1h/2714h/2h",
    ]);
    args.extend(["--slot", "@1.fingerprint=b8688df1"]);
    for format in ["bitcoin-core", "coldcard-multisig", "sparrow", "descriptor"] {
        let (code, file, err) = run(&[&args[..], &["--format", format]].concat(), "");
        assert_eq!(code, 0, "{format}: {err}");
        let import = ["import-wallet", "--network", "signet", "--blob", "-"];
        let import = [&import[..], &["--format", format]].concat();
        let (code, _, err) = run(&import, &file);
        assert_eq!(code, 0, "{format}: {err}");
        assert!(!err.contains("private key"), "{format}: {err}");
        // The published test vector 1 of BIP-32, in the place of the public key.
        const PRIVATE: &str = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
        for text in [PRIVATE.to_string(), format!("{KEY}{PRIVATE}")] {
            let (code, out, err) = run(&import, &file.replace(KEY, &text));
            assert_eq!((code, out.as_str()), (2, ""), "{format}: {err}");
            assert!(!err.contains(&PRIVATE[..12]), "{format}: {err}");
        }
    }
    let search = "xpub-search address-of-seed --network signet --from phrase=-";
    let target = "--target-address tb1q6rz28mcfaxtmd6v789l9rrlrusdprr9pqcpvkl";
    let search = format!("{search} {target} --cosigner {KEY}");
    let (_, _, err) = run(&search.split(' ').collect::<Vec<_>>(), SEED_A);
    assert!(!err.contains("private-key material"), "{err}");
}

/// A private key that stands beside a public one is refused by name, and not
/// repeated, by every reader that looks for one.
#[test]
fn a_private_key_beside_a_public_one_is_refused_and_not_repeated() {
    // BIP-32 test vector 1, and the private key 1 as a WIF of both networks.
    const PUBLIC: &str = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";
    const PRIVATE: [&str; 4] = [
        "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn",
        "5HpHagT65TZzG1PH3CSu63k8DbpvD8s5ip4nEB3kEsreAnchuDf",
        "cMahea7zqjxrtgAbB7LSGbcQUr1uX1ojuat9jZodMN87JcbXMTcA",
        "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi",
    ];
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("d.txt");
    let path = path.to_str().unwrap();
    let mut wrong = Vec::new();
    for key in PRIVATE {
        for text in [
            format!("{PUBLIC} {key}"),
            format!("{PUBLIC},{key}"),
            format!("multi(1,{PUBLIC},{key})"),
        ] {
            std::fs::write(path, format!("wsh({text})")).unwrap();
            let wsh = format!("wsh({text})");
            let setup = format!("Name: w\nPolicy: 1 of 2\nFormat: P2WSH\n\n73C5DA0A: {text}\n");
            let core = serde_json::json!([{"desc": wsh, "active": true, "internal": false, "timestamp": 0}]);
            let core = serde_json::json!({"wallet_name": "w", "descriptors": core}).to_string();
            let search = [
                "xpub-search",
                "address-of-seed",
                "--from",
                "phrase=-",
                "--target-address",
                "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu",
            ];
            let import = ["import-wallet", "--blob", "-", "--format"];
            for (args, stdin, named) in [
                ([&search[..], &["--cosigner", &text]].concat(), SEED_A, true),
                (
                    [&search[..], &["--descriptor", &wsh]].concat(),
                    SEED_A,
                    true,
                ),
                (
                    [&search[..], &["--descriptor-file", path]].concat(),
                    SEED_A,
                    true,
                ),
                ([&import[..], &["coldcard-multisig"]].concat(), &setup, true),
                // It names an xprv only; a WIF is refused as no key of a wallet.
                ([&import[..], &["bitcoin-core"]].concat(), &core, false),
            ] {
                let (code, out, err) = run(&args, stdin);
                let lower = err.to_lowercase();
                let says = lower.contains("private key") || lower.contains("private-key");
                if code == 0 || !out.is_empty() || err.contains(key) || (named && !says) {
                    wrong.push(format!("{:?} {text}: exit {code}: {err}", &args[..2]));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
