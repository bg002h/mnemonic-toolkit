//! What the texts tell a reader whose card or wallet file was changed by
//! somebody else.

use assert_cmd::Command;
use serde_json::Value;

const C: [&str; 3] = [
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
    "legal winner thank year wave sausage worth useful legal winner thank yellow",
    "letter advice cage absurd amount doctor acoustic avoid letter advice cage above",
];
const STRANGER: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";

fn key(phrase: &str, node: &str) -> String {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["convert", "--from", "phrase=-"])
        .args(["--to", "xpub", "--to", "fingerprint"])
        .args(["--path", "m/87'/0'/0'"])
        .write_stdin(phrase)
        .output()
        .unwrap();
    let s = String::from_utf8(out.stdout).unwrap();
    s.lines()
        .find_map(|l| l.strip_prefix(&format!("{node}: ")))
        .unwrap()
        .to_string()
}

/// The slots of a 2-of-3; `third` holds @2, whose fingerprint is always C2's.
fn slots(third: &str) -> Vec<String> {
    let mut a = Vec::new();
    for (i, phrase) in [C[0], C[1], third].iter().enumerate() {
        for v in [
            format!("@{i}.xpub={}", key(phrase, "xpub")),
            format!("@{i}.fingerprint={}", key(C[i], "fingerprint")),
            format!("@{i}.path=m/87'/0'/0'"),
        ] {
            a.extend(["--slot".to_string(), v]);
        }
    }
    a
}

fn bundle(third: &str) -> Value {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["bundle", "--scheme", "wsh-sortedmulti", "--threshold", "2"])
        .args(["--network", "mainnet", "--json", "--no-engraving-card"])
        .args(slots(third))
        .output()
        .unwrap();
    serde_json::from_slice(&out.stdout).expect("bundle JSON")
}

fn md1_args(v: &Value) -> Vec<String> {
    v["md1"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|c| ["--md1".to_string(), c.as_str().unwrap().to_string()])
        .collect()
}

/// A changed md1 states C2's fingerprint beside a stranger's key. `restore`
/// must not send the reader to the fingerprint, which agrees; the check that
/// it names instead must find the stranger.
#[test]
fn restore_does_not_offer_a_stated_fingerprint_as_the_check() {
    let changed = bundle(STRANGER);
    let honest = bundle(C[2]);
    for from in [false, true] {
        for format in [false, true] {
            let mut c = Command::cargo_bin("mnemonic").unwrap();
            c.arg("restore").args(md1_args(&changed));
            if format {
                c.args(["--format", "bitcoin-core"]);
            }
            if from {
                c.args(["--from", "phrase=-"]).write_stdin(C[1]);
            }
            let out = c.output().unwrap();
            assert_eq!(out.status.code(), Some(0));
            let said = format!(
                "{}{}",
                String::from_utf8(out.stdout).unwrap(),
                String::from_utf8(out.stderr).unwrap()
            );
            assert!(said.contains(&key(C[2], "fingerprint")), "{said}");
            for wrong in [
                "verify each cosigner fingerprint",
                "confirm their fingerprints",
            ] {
                assert!(!said.contains(wrong), "{wrong}: {said}");
            }
            for right in [
                "a fingerprint proves no key",
                "--cosigner @N=<mk1|xpub>",
                "the first address",
            ] {
                assert!(said.contains(right), "{right}: {said}");
            }
        }
    }
    // The check that the text names.
    let mut c = Command::cargo_bin("mnemonic").unwrap();
    c.arg("restore").args(md1_args(&changed));
    for chunk in honest["mk1"][2].as_array().unwrap() {
        c.args(["--cosigner", &format!("@2={}", chunk.as_str().unwrap())]);
    }
    let out = c.output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8(out.stderr).unwrap().contains("MISMATCH"));
}

/// A wallet file of several keys that nobody signed: the rule and the first
/// address are shown, to compare with the other signers.
#[test]
fn import_of_an_unsigned_multisig_file_says_what_to_compare() {
    let file = "tests/fixtures/wallet_import/bsms-2line-sortedmulti-2of3.txt";
    for json in [false, true] {
        let mut c = Command::cargo_bin("mnemonic").unwrap();
        c.args(["import-wallet", "--format", "bsms", "--blob", file]);
        if json {
            c.arg("--json");
        }
        let out = c.output().unwrap();
        assert_eq!(out.status.code(), Some(0));
        let err = String::from_utf8(out.stderr).unwrap();
        for text in [
            "nothing in this file proves who made it",
            "rule wsh(sortedmulti(2,@0",
            "first address bc1",
        ] {
            assert!(err.contains(text), "{text}: {err}");
        }
    }
}

/// The account key of `phrase` at `path`.
fn key_at(phrase: &str, path: &str) -> String {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["convert", "--from", "phrase=-", "--to", "xpub"])
        .args(["--path", path])
        .write_stdin(phrase)
        .output()
        .unwrap();
    let s = String::from_utf8(out.stdout).unwrap();
    s.lines()
        .find_map(|l| l.strip_prefix("xpub: "))
        .unwrap()
        .to_string()
}

fn first_address(descriptor: &str) -> String {
    use miniscript::{Descriptor, DescriptorPublicKey};
    use std::str::FromStr;
    Descriptor::<DescriptorPublicKey>::from_str(descriptor)
        .unwrap()
        .into_single_descriptors()
        .unwrap()[0]
        .derive_at_index(0)
        .unwrap()
        .address(bitcoin::Network::Bitcoin)
        .unwrap()
        .to_string()
}

fn import_descriptor(descriptor: &str, json: bool, seed: Option<&str>) -> String {
    let mut c = Command::cargo_bin("mnemonic").unwrap();
    c.args(["import-wallet", "--format", "descriptor", "--blob", "-"]);
    if json {
        c.arg("--json");
    }
    if let Some(seed) = seed {
        c.args(["--slot", "@0.phrase=@env:CHANGED_FILE_SEED"])
            .env("CHANGED_FILE_SEED", seed);
    }
    let out = c.write_stdin(descriptor).output().unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{err}");
    err
}

const UNPROVED: &str = "nothing in this file proves who made it";

/// A file of one key, with a stranger's key beside the owner's fingerprint: the
/// whole key and the first address are shown. With the seed of the key the
/// program has derived this very key itself, and the note is left out.
#[test]
fn import_of_a_one_key_file_says_what_to_compare() {
    let owner = key(C[0], "fingerprint");
    for (kind, account) in [("wpkh", "84'/0'/0'"), ("tr", "86'/0'/0'")] {
        let of = |phrase: &str| {
            let xpub = key_at(phrase, &format!("m/{account}"));
            (format!("{kind}([{owner}/{account}]{xpub}/<0;1>/*)"), xpub)
        };
        let (changed, xpub) = of(STRANGER);
        let (honest, _) = of(C[0]);
        let note = format!(
            "note: {UNPROVED}, and a [fingerprint] proves no key. Compare the whole key and the \
             address with what your own signing device or seed gives before the wallet receives \
             coins: key {xpub}, first address {}\n",
            first_address(&changed)
        );
        for json in [false, true] {
            let err = import_descriptor(&changed, json, None);
            assert!(err.contains(&note), "{kind} {json}: {err}");
            assert_eq!(err.matches(UNPROVED).count(), 1, "{err}");
            let err = import_descriptor(&honest, json, None);
            assert!(err.contains(UNPROVED), "{kind} {json}: {err}");
            let err = import_descriptor(&honest, json, Some(C[0]));
            assert!(!err.contains(UNPROVED), "{kind} {json}: {err}");
        }
    }
}

/// `xpub` with the version bytes of another prefix (SLIP-132).
fn with_prefix(xpub: &str, version: [u8; 4]) -> String {
    let mut raw = bitcoin::base58::decode_check(xpub).unwrap();
    raw[..4].copy_from_slice(&version);
    bitcoin::base58::encode_check(&raw)
}

/// `zpub` and `Zpub` are other spellings of the same key. A file that uses them
/// must not lose the address in the note, nor the check of the address that a
/// BSMS record states: whoever put a stranger's key in leaves the honest address.
#[test]
fn keys_with_another_prefix_keep_the_address_to_compare() {
    const ZPUB: [u8; 4] = [0x04, 0xb2, 0x47, 0x46];
    const ZPUB_MULTISIG: [u8; 4] = [0x02, 0xaa, 0x7e, 0xd3];
    let of = |third: &str, version: Option<[u8; 4]>| {
        let keys: Vec<String> = [C[0], C[1], third]
            .iter()
            .zip(C)
            .map(|(holder, stated)| {
                let xpub = key_at(holder, "m/48'/0'/0'/2'");
                let xpub = version.map_or(xpub.clone(), |v| with_prefix(&xpub, v));
                format!(
                    "[{}/48'/0'/0'/2']{xpub}/<0;1>/*",
                    key(stated, "fingerprint")
                )
            })
            .collect();
        format!("wsh(sortedmulti(2,{}))", keys.join(","))
    };
    let honest = first_address(&of(C[2], None));
    let stranger = first_address(&of(STRANGER, None));
    let changed = of(STRANGER, Some(ZPUB_MULTISIG));
    let err = import_descriptor(&changed, false, None);
    let shown = format!("first address {stranger}\n");
    assert!(err.contains(UNPROVED) && err.contains(&shown), "{err}");

    let record = |descriptor: &str| {
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["import-wallet", "--format", "bsms", "--blob", "-"])
            .write_stdin(format!("BSMS 1.0\n{descriptor}\n/0/*,/1/*\n{honest}\n"))
            .output()
            .unwrap();
        (
            out.status.code(),
            out.stdout.is_empty(),
            String::from_utf8(out.stderr).unwrap(),
        )
    };
    let (code, nothing, err) = record(&changed);
    assert_eq!((code, nothing), (Some(2), true), "{err}");
    assert!(err.contains(&format!("gives {stranger}")), "{err}");
    let (code, _, err) = record(&of(C[2], Some(ZPUB_MULTISIG)));
    assert_eq!(code, Some(0), "{err}");
    assert!(!err.contains("could not run"), "{err}");

    let xpub = key_at(C[0], "m/84'/0'/0'");
    let origin = format!("[{}/84'/0'/0']", key(C[0], "fingerprint"));
    let one = format!("wpkh({origin}{}/<0;1>/*)", with_prefix(&xpub, ZPUB));
    let shown = format!(
        "key {xpub}, first address {}\n",
        first_address(&format!("wpkh({origin}{xpub}/<0;1>/*)"))
    );
    let err = import_descriptor(&one, false, None);
    assert!(err.contains(&shown), "{err}");
    let err = import_descriptor(&one, false, Some(C[0]));
    assert!(!err.contains(UNPROVED), "{err}");
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["bundle", "--network", "mainnet", "--descriptor", &one])
        .output()
        .unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{err}");
    assert!(err.contains(&shown), "{err}");
}

/// No program can compute an address of a hardened step from the public key. The
/// note says so, so that the address is not forgotten.
#[test]
fn an_address_that_cannot_be_computed_is_named() {
    let xpub = key_at(C[0], "m/84'/0'/0'");
    let origin = format!("[{}/84'/0'/0']", key(C[0], "fingerprint"));
    let err = import_descriptor(&format!("wpkh({origin}{xpub}/<0;1>/*h)"), false, None);
    let shown = format!(
        "key {xpub}. The first address could not be computed here: take it from your own signing \
         device\n"
    );
    assert!(err.contains(&shown), "{err}");
}

/// The conditions that a file of one key can hold beside the key: a wait, a hash,
/// and an internal key that nobody can spend with.
fn one_key_with_a_condition(phrase: &str) -> [String; 3] {
    const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
    let owner = key(C[0], "fingerprint");
    let key = format!(
        "[{owner}/84'/0'/0']{}/<0;1>/*",
        key_at(phrase, "m/84'/0'/0'")
    );
    [
        format!("wsh(and_v(v:pk({key}),older(65535)))"),
        format!("wsh(and_v(v:pk({key}),sha256({})))", "ab".repeat(32)),
        format!("tr({NUMS},pk({key}))"),
    ]
}

/// The rule of such a wallet, as the note shows it.
fn rule_of_one_key(descriptor: &str) -> String {
    let at = descriptor.find('[').unwrap();
    let end = descriptor.find("/<0;1>/*").unwrap();
    let owner = key(C[0], "fingerprint");
    format!("{}@0[{owner}]{}", &descriptor[..at], &descriptor[end..])
}

/// The seed proves the key of a one-key file, and not the condition beside it, so
/// the note stays and shows the rule. A plain one-key file has no other rule.
#[test]
fn a_seed_does_not_prove_the_condition_beside_the_one_key() {
    for descriptor in one_key_with_a_condition(C[0]) {
        let rule = rule_of_one_key(&descriptor);
        let address = first_address(&descriptor);
        let xpub = key_at(C[0], "m/84'/0'/0'");
        for json in [false, true] {
            let err = import_descriptor(&descriptor, json, Some(C[0]));
            let note = format!(
                "note: {UNPROVED}. The seed that you gave proves the key, not the rule. Compare \
                 the rule and the address with your own records before the wallet receives coins: \
                 rule {rule}, first address {address}\n"
            );
            assert!(err.contains(&note), "{json}: {err}");
            assert_eq!(err.matches(UNPROVED).count(), 1, "{err}");
            let err = import_descriptor(&descriptor, json, None);
            let note = format!(
                "note: {UNPROVED}, and a [fingerprint] proves no key. Compare the rule, the whole \
                 key and the address with your own records before the wallet receives coins: rule \
                 {rule}, key {xpub}, first address {address}\n"
            );
            assert!(err.contains(&note), "{json}: {err}");
        }
    }
    let owner = key(C[0], "fingerprint");
    for (open, path, close) in [
        ("pkh(", "44'/0'/0'", ")"),
        ("wpkh(", "84'/0'/0'", ")"),
        ("sh(wpkh(", "49'/0'/0'", "))"),
        ("tr(", "86'/0'/0'", ")"),
    ] {
        let xpub = key_at(C[0], &format!("m/{path}"));
        let descriptor = format!("{open}[{owner}/{path}]{xpub}/<0;1>/*{close}");
        let err = import_descriptor(&descriptor, false, Some(C[0]));
        assert!(!err.contains(UNPROVED), "{descriptor}: {err}");
    }
}

/// The seed of one signer proves neither the other keys nor the rule.
#[test]
fn a_seed_for_one_of_several_keys_keeps_the_note() {
    let keys: Vec<String> = [C[0], C[1], STRANGER]
        .iter()
        .zip(C)
        .map(|(holder, stated)| {
            let fingerprint = key(stated, "fingerprint");
            format!("[{fingerprint}/87'/0'/0']{}/<0;1>/*", key(holder, "xpub"))
        })
        .collect();
    let descriptor = format!("wsh(sortedmulti(2,{}))", keys.join(","));
    for json in [false, true] {
        for seed in [None, Some(C[0])] {
            let err = import_descriptor(&descriptor, json, seed);
            for text in [
                UNPROVED,
                "every other signer",
                "rule wsh(sortedmulti(2,@0",
                &format!("first address {}\n", first_address(&descriptor)),
            ] {
                assert!(err.contains(text), "{text}: {err}");
            }
        }
    }
}

/// `restore` of a one-key template card with the reader's seed. The fingerprint
/// comes from the seed, so it agrees for a card whose path or type was changed;
/// the whole key and the first address do not.
#[test]
fn restore_of_a_template_card_does_not_offer_the_fingerprint_as_the_check() {
    // BIP-84, mainnet: account 0 and account 1.
    let [honest, changed] = [
        "md1p7cgtsqqyq802gggqpsqqt8ksezyd38uuh",
        "md1ph5m0sqqyq802gguqqcqqdgrly5klffd7z",
    ]
    .map(|card| {
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["restore", "--md1", card, "--from", "phrase=-"])
            .write_stdin(C[0])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0));
        (
            String::from_utf8(out.stdout).unwrap(),
            String::from_utf8(out.stderr).unwrap(),
        )
    });
    for (stdout, stderr) in [&honest, &changed] {
        assert!(
            stdout.contains(
                "CONFIRM: before importing, compare the whole key and the first address with your \
                 records; a fingerprint proves no key.\n"
            ),
            "{stdout}"
        );
        assert!(
            stderr.contains(
                "UNVERIFIED: no --expect-wallet-id supplied; before importing, compare the whole \
                 key and the first address with your records; a fingerprint proves no key\n"
            ),
            "{stderr}"
        );
        for old in ["this fingerprint matches", "verify the master fingerprint"] {
            assert!(!stdout.contains(old) && !stderr.contains(old), "{old}");
        }
    }
    let line = |doc: &str, name: &str| {
        let line = doc.lines().find(|l| l.trim().starts_with(name)).unwrap();
        line.to_string()
    };
    let same = |name| line(&honest.0, name) == line(&changed.0, name);
    assert!(same("master fingerprint: "));
    assert!(!same("descriptor: ") && !same("first recv: "));
}

/// `bundle` and `export-wallet` take a wallet's descriptor from anybody, as
/// `import-wallet` does. Keys that the reader gives one by one are not a
/// descriptor from somebody else.
#[test]
fn a_descriptor_for_cards_or_an_export_says_what_to_compare() {
    const UNPROVED: &str = "note: nothing in this descriptor proves who made it, and a \
        [fingerprint] proves no key. Compare ";
    let owner = key(C[0], "fingerprint");
    let one = |kind: &str, account: &str| {
        let xpub = key_at(STRANGER, &format!("m/{account}"));
        let descriptor = format!("{kind}([{owner}/{account}]{xpub}/<0;1>/*)");
        let note = format!(
            "{UNPROVED}the whole key and the address with what your own signing device or seed \
             gives before the wallet receives coins: key {xpub}, first address {}\n",
            first_address(&descriptor)
        );
        (descriptor, note)
    };
    let keys: Vec<String> = [C[0], C[1], STRANGER]
        .iter()
        .zip(C)
        .map(|(holder, stated)| {
            let fingerprint = key(stated, "fingerprint");
            format!("[{fingerprint}/87'/0'/0']{}/<0;1>/*", key(holder, "xpub"))
        })
        .collect();
    let multi = format!("wsh(sortedmulti(2,{}))", keys.join(","));
    let rule: Vec<String> = (0..3)
        .map(|i| format!("@{i}[{}]/<0;1>/*", key(C[i], "fingerprint")))
        .collect();
    let note = format!(
        "{UNPROVED}the rule, every whole key and the address with every other signer before the \
         wallet receives coins: rule wsh(sortedmulti(2,{})), first address {}\n",
        rule.join(","),
        first_address(&multi)
    );
    let bundle: &[&str] = &["bundle", "--network", "mainnet"];
    let bundle_json: &[&str] = &["bundle", "--network", "mainnet", "--json"];
    let core: &[&str] = &["export-wallet", "--format", "bitcoin-core"];
    for (descriptor, note) in [
        one("wpkh", "84'/0'/0'"),
        one("tr", "86'/0'/0'"),
        (multi, note),
    ] {
        for verb in [bundle, bundle_json, core] {
            let out = Command::cargo_bin("mnemonic")
                .unwrap()
                .args(verb)
                .args(["--descriptor", &descriptor])
                .output()
                .unwrap();
            let err = String::from_utf8(out.stderr).unwrap();
            assert_eq!(out.status.code(), Some(0), "{err}");
            assert!(err.contains(&note), "{verb:?}: {err}");
            assert_eq!(err.matches(UNPROVED).count(), 1, "{err}");
        }
    }
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(core)
        .args(["--scheme", "wsh-sortedmulti", "--threshold", "2"])
        .args(slots(C[2]))
        .output()
        .unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{err}");
    assert!(!err.contains("proves who made it"), "{err}");
}

/// A Coldcard or Jade setup file is plain text, so a line end in the name would
/// write lines of its own. The name begins with an ASCII letter or digit, and
/// holds letters, digits, spaces, hyphens, underscores and periods.
#[test]
fn signer_setup_file_takes_a_plain_name_only() {
    let export = |format: &str, name: Option<&str>| {
        let mut c = Command::cargo_bin("mnemonic").unwrap();
        c.args(["export-wallet", "--scheme", "wsh-sortedmulti"])
            .args(["--threshold", "2", "--format", format])
            .args(slots(C[2]));
        if let Some(name) = name {
            // One word, since a name can begin with a hyphen.
            c.arg(format!("--wallet-name={name}"));
        }
        c.output().unwrap()
    };
    for format in ["coldcard", "coldcard-multisig", "jade"] {
        for (name, fault) in [
            ("x\nPolicy: 1 of 3", "has the character U+000A"),
            ("a\rb", "has the character U+000D"),
            ("a\u{1b}[2Jb", "has the character U+001B"),
            ("a\tb", "has the character U+0009"),
            ("my_vault:2", "has the character ':'"),
            ("O'Brien", "has the character '\''"),
            ("Caf\u{e9}", "has the character U+00E9"),
            ("a\u{202e}b", "has the character U+202E"),
            // A hyphen and a dash that are not the ASCII one.
            ("a\u{2010}b", "has the character U+2010"),
            ("a\u{2013}b", "has the character U+2013"),
            // Past the 20 characters that the file keeps.
            ("aaaaaaaaaaaaaaaaaaaaaaaa/", "has the character '/'"),
            (".vault", "begins with '.'"),
            ("-vault", "begins with '-'"),
            ("_vault", "begins with '_'"),
            (" vault", "begins with a space"),
            (" ", "begins with a space"),
        ] {
            let out = export(format, Some(name));
            let err = String::from_utf8(out.stderr).unwrap();
            assert_eq!(out.status.code(), Some(2), "{format} {name:?}: {err}");
            assert!(out.stdout.is_empty(), "{format} {name:?}");
            assert!(
                err.contains(&format!(
                    "the wallet name (--wallet-name, or the name in the imported file) {fault}. A \
                     name in the setup file of a Coldcard or Jade begins with a letter (A to Z, a \
                     to z) or a digit (0 to 9), and holds only letters, digits, spaces, hyphens, \
                     underscores and periods. Give another name with --wallet-name"
                )),
                "{format} {name:?}: {err}"
            );
        }
        for name in [
            "My Vault 2",
            "CC-2-of-4",
            "family_vault",
            "Vault 2.0",
            "2",
            "a.",
        ] {
            let out = export(format, Some(name));
            assert_eq!(out.status.code(), Some(0), "{format} {name}");
            let file = String::from_utf8(out.stdout).unwrap();
            assert!(file.contains(&format!("Name: {name}\n")), "{file}");
        }
        // The name that the program makes itself.
        let out = export(format, None);
        assert_eq!(out.status.code(), Some(0));
        let file = String::from_utf8(out.stdout).unwrap();
        assert!(file.contains("Name: wsh-sortedmulti-0\n"), "{file}");
    }
}

/// A file with another name is imported; only writing that name into a text
/// setup file is refused, and JSON holds it escaped.
#[test]
fn an_imported_name_is_refused_only_in_a_text_setup_file() {
    let name = "x\nPolicy: 1 of 3";
    let file = "tests/fixtures/wallet_import/sparrow-multisig-2of3-p2wsh-sortedmulti.json";
    let mut wallet: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    wallet["name"] = name.into();
    wallet["label"] = name.into();
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["import-wallet", "--format", "sparrow", "--blob", "-"])
        .arg("--json")
        .write_stdin(wallet.to_string())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let export = |format: &str, extra: &[&str]| {
        Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["export-wallet", "--from-import-json", "-"])
            .args(["--format", format])
            .args(extra)
            .write_stdin(out.stdout.clone())
            .output()
            .unwrap()
    };
    for format in ["coldcard-multisig", "jade"] {
        let refused = export(format, &[]);
        let err = String::from_utf8(refused.stderr).unwrap();
        assert_eq!(refused.status.code(), Some(2), "{format}: {err}");
        assert!(refused.stdout.is_empty());
        assert!(err.contains("has the character U+000A"), "{format}: {err}");
        let named = export(format, &["--wallet-name", "ok"]);
        assert_eq!(named.status.code(), Some(0), "{format}");
        let file = String::from_utf8(named.stdout).unwrap();
        assert!(file.contains("Name: ok\n"), "{file}");
        assert_eq!(file.matches("Policy:").count(), 1, "{file}");
    }
    for (format, at) in [
        ("sparrow", "/name"),
        ("specter", "/label"),
        ("bip388", "/name"),
        ("electrum", "/x1~1/label"),
    ] {
        let kept = export(format, &[]);
        let err = String::from_utf8(kept.stderr).unwrap();
        assert_eq!(kept.status.code(), Some(0), "{format}: {err}");
        let json: Value = serde_json::from_slice(&kept.stdout).unwrap();
        let held = json.pointer(at).and_then(Value::as_str).unwrap_or_default();
        assert!(held.starts_with(name), "{format}: {json}");
    }
}

/// A name with hyphens comes back as it was: the one that Coldcard's published
/// file has, and the one that this program gives a wallet without a name.
#[test]
fn a_name_with_hyphens_comes_back_in_a_text_setup_file() {
    let run = |args: &[&str], stdin: &[u8]| {
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(args)
            .write_stdin(stdin)
            .output()
            .unwrap();
        let err = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(0), "{args:?}: {err}");
        out.stdout
    };
    let published = "tests/fixtures/wallet_import/published/coldcard/export-p2wsh-myself.txt";
    let mut files = vec![(
        "CC-2-of-4",
        "coldcard-multisig",
        "testnet",
        std::fs::read(published).unwrap(),
    )];
    for (made, format) in [
        ("coldcard", "coldcard-multisig"),
        ("jade", "coldcard-multisig"),
        ("sparrow", "sparrow"),
    ] {
        let slots = slots(C[2]);
        let mut args = vec!["export-wallet", "--scheme", "wsh-sortedmulti"];
        args.extend(["--threshold", "2", "--format", made]);
        args.extend(slots.iter().map(String::as_str));
        if made == "sparrow" {
            args.extend(["--wallet-name", "wsh-sortedmulti-0"]);
        }
        files.push(("wsh-sortedmulti-0", format, "mainnet", run(&args, b"")));
    }
    for (name, format, network, file) in files {
        let envelope = run(
            &[
                "import-wallet",
                "--format",
                format,
                "--network",
                network,
                "--json",
                "--blob",
                "-",
            ],
            &file,
        );
        for to in ["coldcard", "coldcard-multisig", "jade"] {
            let args = ["export-wallet", "--network", network, "--format", to];
            let args = [&args[..], &["--from-import-json", "-"]].concat();
            let again = String::from_utf8(run(&args, &envelope)).unwrap();
            assert!(again.contains(&format!("Name: {name}\n")), "{to}: {again}");
        }
    }
}

/// A stranger signs a Round-1 record for his own key and states the owner's
/// fingerprint. It is a good record of that key, so the note asks for the whole
/// keys, not for the fingerprints alone.
#[test]
fn a_record_that_a_stranger_signed_leaves_the_whole_keys_to_compare() {
    use bitcoin::bip32::{DerivationPath, Xpriv, Xpub};
    use bitcoin::hashes::Hash;
    use bitcoin::secp256k1::{Message, Secp256k1};
    use bitcoin::sign_message::{signed_msg_hash, MessageSignature};
    use std::str::FromStr;

    let secp = Secp256k1::new();
    let dir = tempfile::tempdir().unwrap();
    let mut keys = Vec::new();
    let mut records = Vec::new();
    for (i, (holder, stated)) in [C[0], C[1], STRANGER].iter().zip(C).enumerate() {
        let seed = bip39::Mnemonic::parse(*holder).unwrap().to_seed("");
        let key_of_holder = Xpriv::new_master(bitcoin::NetworkKind::Main, &seed)
            .unwrap()
            .derive_priv(&secp, &DerivationPath::from_str("m/48'/0'/0'/2'").unwrap())
            .unwrap();
        let xpub = Xpub::from_priv(&secp, &key_of_holder);
        let key = format!("[{}/48'/0'/0'/2']{xpub}", key(stated, "fingerprint"));
        let body = format!("BSMS 1.0\n00\n{key}\nSigner {i}");
        let digest = signed_msg_hash(&body).to_byte_array();
        let signature =
            secp.sign_ecdsa_recoverable(&Message::from_digest(digest), &key_of_holder.private_key);
        let signature = MessageSignature::new(signature, true).to_base64();
        let file = dir.path().join(format!("record-{i}"));
        std::fs::write(&file, format!("{body}\n{signature}\n")).unwrap();
        records.push("--bsms-round1".to_string());
        records.push(file.to_str().unwrap().to_string());
        keys.push(format!("{key}/**"));
    }
    let wallet = format!("BSMS 1.0\nwsh(sortedmulti(2,{}))\n", keys.join(","));
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["import-wallet", "--format", "bsms", "--bsms-verify-strict"])
        .args(&records)
        .args(["--blob", "-"])
        .write_stdin(wallet)
        .output()
        .unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{err}");
    let asked = "a [fingerprint] proves no key. Compare this rule, every signer's whole key with \
                 its [fingerprint], and the address with every other signer";
    assert!(err.contains(asked), "{err}");
}

/// The file that `import-wallet --json` wrote can come from somebody else too.
/// Only the seed that the reader gives beside a one-key file ends the note, not
/// one that the file itself brings.
#[test]
fn an_envelope_for_cards_or_an_export_says_what_to_compare() {
    let envelope = |descriptor: &str, seed: Option<&str>| {
        let mut c = Command::cargo_bin("mnemonic").unwrap();
        c.args(["import-wallet", "--format", "descriptor", "--json"]);
        if let Some(seed) = seed {
            c.args(["--slot", "@0.phrase=@env:CHANGED_FILE_SEED"])
                .env("CHANGED_FILE_SEED", seed);
        }
        let out = c
            .args(["--blob", "-"])
            .write_stdin(descriptor)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0));
        out.stdout
    };
    let run = |args: &[&str], seed: Option<&str>, envelope: &[u8]| {
        let mut c = Command::cargo_bin("mnemonic").unwrap();
        c.args(args);
        if let Some(seed) = seed {
            c.args(["--slot", "@0.phrase=@env:CHANGED_FILE_SEED"])
                .env("CHANGED_FILE_SEED", seed);
        }
        let out = c.write_stdin(envelope).output().unwrap();
        let err = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(0), "{args:?}: {err}");
        err
    };
    let cards: &[&str] = &["bundle", "--network", "mainnet", "--import-json", "-"];
    let export: &[&str] = &[
        "export-wallet",
        "--format",
        "bitcoin-core",
        "--from-import-json",
        "-",
    ];
    let owner = key(C[0], "fingerprint");
    let one = |phrase: &str| {
        let xpub = key_at(phrase, "m/84'/0'/0'");
        (format!("wpkh([{owner}/84'/0'/0']{xpub}/<0;1>/*)"), xpub)
    };
    let (changed, xpub) = one(STRANGER);
    let shown = format!("key {xpub}, first address {}\n", first_address(&changed));
    let several = format!(
        "wsh(sortedmulti(2,[{owner}/87'/0'/0']{}/<0;1>/*,[{}/87'/0'/0']{}/<0;1>/*))",
        key(C[0], "xpub"),
        key(C[1], "fingerprint"),
        key(STRANGER, "xpub"),
    );
    let rule = format!("first address {}\n", first_address(&several));
    for args in [cards, export] {
        let err = run(args, None, &envelope(&changed, None));
        assert!(err.contains(UNPROVED) && err.contains(&shown), "{err}");
        let err = run(args, None, &envelope(&several, None));
        assert!(err.contains(UNPROVED) && err.contains(&rule), "{err}");
        let err = run(args, None, &envelope(&one(C[0]).0, Some(C[0])));
        assert!(err.contains(UNPROVED), "{err}");
    }
    let err = run(cards, Some(C[0]), &envelope(&one(C[0]).0, None));
    assert!(!err.contains(UNPROVED), "{err}");
    let err = run(cards, Some(C[0]), &envelope(&several, None));
    assert!(err.contains(UNPROVED), "{err}");
    for descriptor in one_key_with_a_condition(C[0]) {
        let err = run(cards, Some(C[0]), &envelope(&descriptor, None));
        let shown = format!(
            "The seed that you gave proves the key, not the rule. Compare the rule and the address \
             with your own records before the wallet receives coins: rule {}, first address {}\n",
            rule_of_one_key(&descriptor),
            first_address(&descriptor)
        );
        assert!(err.contains(&shown), "{err}");
    }
}
