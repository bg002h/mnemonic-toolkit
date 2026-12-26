//! The `gui-schema` against the program itself: is every argument that takes a
//! secret marked as one, and does the parser refuse what the schema greys out?
//! Published test phrase only.

use serde_json::Value;
use std::collections::BTreeSet;

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn run(args: &[String]) -> (i32, String, String) {
    // A directory of its own: `gen-man --out probe-value` writes there.
    let dir = tempfile::tempdir().unwrap();
    let out = assert_cmd::Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .current_dir(dir.path())
        .env("S", PHRASE)
        .env("PP", "TREZOR")
        .env("MS1", "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f")
        .env(
            "WIF",
            "L3p8oAcQTtuokSCRHQ7i4MhjWc9zornvpJLfmg62sYpLRJF9woSu",
        )
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

fn args(line: &str) -> Vec<String> {
    line.split_whitespace().map(String::from).collect()
}

fn schema() -> Value {
    serde_json::from_str(&run(&args("gui-schema")).1).unwrap()
}

fn list<'a>(v: &'a Value, key: &str) -> &'a Vec<Value> {
    v[key].as_array().unwrap()
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap()
}

fn is_secret(v: &Value) -> bool {
    v.get("secret").and_then(Value::as_bool).unwrap_or(false)
}

/// `slip39-split` of the schema is `slip39 split` on the command line.
fn verb(name: &str) -> Vec<String> {
    for parent in ["ms-shares", "seed-xor", "seedqr", "slip39", "xpub-search"] {
        if let Some(sub) = name
            .strip_prefix(parent)
            .and_then(|rest| rest.strip_prefix('-'))
        {
            return vec![parent.into(), sub.into()];
        }
    }
    vec![name.into()]
}

/// The kind of secret stands in the value (`phrase=`, `@0.ms1=`), so the name
/// alone is not marked; the GUI judges the value.
const BY_VALUE: [&str; 2] = ["--from", "--slot"];

/// Every flag that takes a text or a path and is NOT a secret: public material,
/// a name, a number, or the place where a file is. A new flag stands in neither
/// this list nor `secrets::flag_is_secret`, and this test goes red until
/// somebody has said which of the two it is.
const PUBLIC: &[&str] = &[
    // public keys, cards, wallets, addresses, transactions
    "--address",
    "--blob",
    "--bundle-json",
    "--ciphertext",
    "--cosigner",
    "--decode-plate",
    "--descriptor",
    "--descriptor-file",
    "--descriptor-from",
    "--expect-fingerprint",
    "--expect-wallet-id",
    "--expect-xpub",
    "--final-key",
    "--fingerprint",
    "--from-import-json",
    "--hash",
    "--import-json",
    "--key",
    "--md1",
    "--message",
    "--message-file",
    "--miniscript",
    "--mk1",
    "--psbt",
    "--pubkey",
    "--recovery-key",
    "--search-address",
    "--signature",
    "--signed-tx",
    "--spec",
    "--target-address",
    "--target-xpub",
    "--taproot-internal-key",
    "--unsigned-psbt",
    "--xpub",
    // choices, counts, paths of keys, names
    "--add-path",
    "--address-type",
    "--allow-search-time",
    "--application",
    "--electrum-language",
    "--electrum-version",
    "--group",
    "--import",
    "--origin",
    "--origin-path",
    "--path",
    "--range",
    "--script-type",
    "--select-descriptor",
    "--separator",
    "--timestamp",
    "--wallet-name",
    "--xpub-prefix",
    // where a file is: the secret is in the file, not on the command line
    "--bsms-encryption-token",
    "--bsms-round1",
    "--decrypt-password-file",
    "--in",
    "--json-out",
    "--out",
    "--passphrase-candidates-file",
    "--phrase-out-dir",
    "--secret-file",
];

#[test]
fn every_flag_that_takes_a_value_is_marked_secret_or_named_public() {
    let schema = schema();
    let mut live = BTreeSet::new();
    for sub in list(&schema, "subcommands") {
        for flag in list(sub, "flags") {
            let name = text(flag, "name");
            if !["text", "path"].contains(&text(flag, "kind")) || BY_VALUE.contains(&name) {
                continue;
            }
            let public = PUBLIC.contains(&name);
            assert!(
                is_secret(flag) != public,
                "{} {name}: secret={}. A flag that takes a secret belongs in \
                 `secrets::flag_is_secret` (and in `argv_guard`), another one in PUBLIC here",
                text(sub, "name"),
                is_secret(flag)
            );
            if public {
                live.insert(name.to_string());
            }
        }
    }
    let known: BTreeSet<String> = PUBLIC.iter().map(|s| s.to_string()).collect();
    assert_eq!(live, known, "PUBLIC names a flag that no verb has");
}

/// The mark and the refusal of a secret on the command line go together.
#[test]
fn a_flag_is_marked_secret_exactly_where_its_value_is_refused_on_argv() {
    let mut marked = 0;
    for sub in list(&schema(), "subcommands") {
        for flag in list(sub, "flags") {
            let name = text(flag, "name");
            if !["text", "path"].contains(&text(flag, "kind")) {
                continue;
            }
            let mut a = verb(text(sub, "name"));
            a.extend([name.to_string(), "probe-value".to_string()]);
            let refused = run(&a).0 == 8;
            // word-card's --from is a public card.
            let by_value = BY_VALUE.contains(&name) && a[0] != "word-card";
            assert_eq!(refused, is_secret(flag) || by_value, "{a:?}");
            marked += usize::from(is_secret(flag));
        }
    }
    assert!(marked >= 25, "{marked}");
}

#[test]
fn a_positional_that_takes_a_card_or_a_phrase_is_marked_secret() {
    let mut live = Vec::new();
    for sub in list(&schema(), "subcommands") {
        for p in list(sub, "positionals") {
            live.push((text(sub, "name").to_string(), is_secret(p)));
        }
    }
    // A new positional: say here whether it takes a secret.
    let want = [
        ("decode-address", false),
        ("inspect", true),
        ("repair", true),
        ("verify-bundle", true),
        // Word Cards hold public cards.
        ("word-card", false),
        ("xpub-search-account-of-descriptor", true),
        ("xpub-search-address-of-seed", true),
        ("xpub-search-passphrase-of-xpub", true),
        ("xpub-search-path-of-xpub", true),
    ];
    let want: Vec<_> = want.map(|(n, s)| (n.to_string(), s)).to_vec();
    assert_eq!(live, want);
}

/// Every flag that the schema greys out is one that the parser refuses there.
#[test]
fn a_flag_that_the_schema_disables_is_refused_by_the_parser() {
    let out = run(&args(
        "convert --from phrase=@env:S --to xpub --path m/84h/0h/0h",
    ));
    let xpub = out.1.trim().trim_start_matches("xpub: ").to_string();
    let descriptor = format!("wpkh([73c5da0a/84h/0h/0h]{xpub}/<0;1>/*)");
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("d.txt");
    std::fs::write(&file, &descriptor).unwrap();
    let file = file.to_str().unwrap();
    let json = dir.path().join("b.json");
    let bundle = "bundle --network mainnet --no-engraving-card";
    let made = run(&args(&format!(
        "{bundle} --scheme bip84 --slot @0.phrase=@env:S --json"
    )));
    std::fs::write(&json, &made.1).unwrap();
    let cards: Value = serde_json::from_str(&made.1).unwrap();
    let card = |kind: &str| {
        let strings = cards[kind].to_string();
        let words = strings.split('"').filter(|w| w.starts_with(kind));
        words.fold(String::new(), |all, w| all + " --" + kind + " " + w)
    };
    let json = json.to_str().unwrap();
    let bundle_wpkh = format!("{bundle} --descriptor {descriptor}");
    let bundle_file = format!("{bundle} --descriptor-file {file}");
    let bundle_84 = format!("{bundle} --scheme bip84 --slot @0.phrase=@env:S");
    let verify = "verify-bundle --network mainnet";
    let verify_84 = format!("{verify} --scheme bip84 --slot @0.phrase=@env:S --bundle-json {json}");
    let verify_wpkh = format!(
        "{verify} --descriptor {descriptor}{}{}",
        card("mk1"),
        card("md1")
    );
    let verify_file = format!(
        "{verify} --descriptor-file {file}{}{}",
        card("mk1"),
        card("md1")
    );
    let convert = "convert --from phrase=@env:S --to xpub --scheme bip84";
    let bip38 = "convert --from wif=@env:WIF --to bip38";
    let child =
        "derive-child --from phrase=@env:S --application bip39 --length 12 --index 0".to_string();
    let export = "export-wallet --network mainnet";
    let export_84 =
        format!("{export} --scheme bip84 --slot @0.xpub={xpub} --slot @0.fingerprint=73c5da0a");
    let export_wpkh = format!("{export} --descriptor {descriptor}");
    let (pass, stdin) = ("--passphrase @env:PP", "--passphrase-stdin");
    let (b38, b38_stdin) = ("--bip38-passphrase @env:PP", "--bip38-passphrase-stdin");
    let (d, f) = (
        format!("--descriptor {descriptor}"),
        format!("--descriptor-file {file}"),
    );

    // Verb, the flag that the rule looks at, a run that passes, the disabled flag.
    let cases: Vec<(&str, &str, String, String)> = vec![
        ("bundle", "--descriptor", bundle_wpkh.clone(), f.clone()),
        ("bundle", "--descriptor-file", bundle_file, d.clone()),
        (
            "bundle",
            "--passphrase",
            format!("{bundle_84} {pass}"),
            stdin.into(),
        ),
        (
            "bundle",
            "--passphrase-stdin",
            format!("{bundle_84} {stdin}"),
            pass.into(),
        ),
        (
            "bundle",
            "--descriptor",
            bundle_wpkh.clone(),
            "--scheme bip84".into(),
        ),
        (
            "bundle",
            "--descriptor",
            bundle_wpkh.clone(),
            "--threshold 1".into(),
        ),
        (
            "bundle",
            "--scheme",
            bundle_84.clone(),
            "--threshold 1".into(),
        ),
        (
            "bundle",
            "--descriptor",
            bundle_wpkh,
            "--multisig-path-family bip87".into(),
        ),
        (
            "bundle",
            "--scheme",
            bundle_84,
            "--multisig-path-family bip87".into(),
        ),
        (
            "compare-cost",
            "--miniscript",
            "compare-cost --miniscript pk(K1)".into(),
            "--descriptor wsh(pk(K1))".into(),
        ),
        (
            "compare-cost",
            "--descriptor",
            "compare-cost --descriptor wsh(pk(02c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5))".into(),
            "--miniscript pk(K1)".into(),
        ),
        (
            "convert",
            "--passphrase",
            format!("{convert} {pass}"),
            stdin.into(),
        ),
        (
            "convert",
            "--passphrase-stdin",
            format!("{convert} {stdin}"),
            pass.into(),
        ),
        (
            "convert",
            "--bip38-passphrase",
            format!("{bip38} {b38}"),
            b38_stdin.into(),
        ),
        (
            "convert",
            "--bip38-passphrase-stdin",
            format!("{bip38} {b38_stdin}"),
            b38.into(),
        ),
        (
            "derive-child",
            "--passphrase",
            format!("{child} {pass}"),
            stdin.into(),
        ),
        (
            "derive-child",
            "--passphrase-stdin",
            format!("{child} {stdin}"),
            pass.into(),
        ),
        (
            "derive-child",
            "--application",
            child,
            "--dice-sides 6".into(),
        ),
        ("export-wallet", "--scheme", export_84.clone(), d.clone()),
        (
            "export-wallet",
            "--descriptor",
            export_wpkh,
            "--scheme bip84".into(),
        ),
        (
            "export-wallet",
            "--scheme",
            export_84.clone(),
            "--taproot-internal-key nums".into(),
        ),
        (
            "export-wallet",
            "--scheme",
            export_84.clone(),
            "--threshold 1".into(),
        ),
        (
            "export-wallet",
            "--scheme",
            export_84,
            "--multisig-path-family bip87".into(),
        ),
        ("verify-bundle", "--descriptor", verify_wpkh.clone(), f),
        ("verify-bundle", "--descriptor-file", verify_file, d),
        (
            "verify-bundle",
            "--bundle-json",
            verify_84.clone(),
            "--ms1 @env:MS1".into(),
        ),
        (
            "verify-bundle",
            "--bundle-json",
            verify_84.clone(),
            card("mk1"),
        ),
        (
            "verify-bundle",
            "--bundle-json",
            verify_84.clone(),
            card("md1"),
        ),
        (
            "verify-bundle",
            "--passphrase",
            format!("{verify_84} {pass}"),
            stdin.into(),
        ),
        (
            "verify-bundle",
            "--passphrase-stdin",
            format!("{verify_84} {stdin}"),
            pass.into(),
        ),
        (
            "verify-bundle",
            "--scheme",
            verify_84,
            "--threshold 1".into(),
        ),
        (
            "verify-bundle",
            "--descriptor",
            verify_wpkh,
            "--scheme bip84".into(),
        ),
    ];

    let mut tried = BTreeSet::new();
    for (verb, when, plain, extra) in &cases {
        let flag = extra.split_whitespace().next().unwrap();
        let (code, _, err) = run(&args(plain));
        // A passphrase of another wallet than the cards' is a mismatch (1).
        let ok = code == 0 || (*verb == "verify-bundle" && code == 1);
        assert!(ok, "{plain}: exit {code}: {err}");
        let (code, stdout, err) = run(&args(&format!("{plain} {extra}")));
        assert_eq!((code, stdout.as_str()), (64, ""), "{plain} {extra}: {err}");
        assert!(err.contains(flag), "{flag}: {err}");
        tried.insert((verb.to_string(), when.to_string(), flag.to_string()));
    }

    fn flag_of(p: &Value) -> &str {
        match p.get("predicate") {
            Some(inner) => flag_of(inner),
            None => text(p, "flag"),
        }
    }
    let mut rules = BTreeSet::new();
    for sub in list(&schema(), "subcommands") {
        for rule in list(sub, "conditional_rules") {
            if rule["effect"]["visibility"] == "disabled" {
                rules.insert((
                    text(sub, "name").to_string(),
                    flag_of(&rule["when"]).to_string(),
                    text(&rule["effect"], "flag").to_string(),
                ));
            }
        }
    }
    assert_eq!(rules, tried, "a rule without a trial here, or the reverse");
}
