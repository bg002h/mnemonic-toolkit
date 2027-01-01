//! Constellation uniformity spec §6j J4, the reading half: a verb that reads a
//! passphrase removes the spaces, tabs and byte-order marks at its ends and says
//! so; `--passphrase-exact` keeps them; one that holds nothing else is refused,
//! exit 8. All fixtures are public test vectors, on signet.

use assert_cmd::Command;
use serde_json::Value;
use std::process::Output;

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
/// The public phrase of the second key of the two-key wallets.
const PHRASE_2: &str =
    "legal winner thank year wave sausage worth useful legal winner thank yellow";
const PATH_2: &str = "m/48'/1'/0'/2'";
/// The SLIP-39 test vector share; with `TREZOR` it holds `bb54aac4…`.
const S1: &str = "duckling enlarge academic academic agency result length solution fridge kidney coal piece deal husband erode duke ajar critical decision keyboard";

const EDGES: [&str; 6] = [
    "TREZOR ",
    " TREZOR",
    "\tTREZOR\t",
    "\u{feff} TREZOR",
    "TREZOR\u{feff}",
    "\u{3000}\u{a0}TREZOR\u{2009}",
];

fn note(source: &str) -> String {
    format!("mnemonic: the passphrase from {source} began or ended with spaces, tabs or a byte-order mark; they were removed. If they are part of the passphrase, give --passphrase-exact; it then keeps them on every passphrase of this command.\n")
}

fn only(source: &str, remedy: &str) -> String {
    format!("error: the passphrase from {source} held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, {remedy}.")
}

const MADE: &str = "note: this passphrase begins or ends with spaces, tabs or a byte-order mark. Write that down with it. Every command that reads it needs --passphrase-exact; without that flag those characters are removed, and another wallet opens.";

const LINE_MATCHED: &str = "note: the line that matched begins or ends with spaces, tabs or a byte-order mark, and they are part of the passphrase: every other command needs --passphrase-exact with it.";

const WITHOUT_THEM: &str = "the passphrase was used here without the spaces, tabs or byte-order mark at its ends: give it to this command without them, and do not add --passphrase-exact";

fn run(args: &[&str], envs: &[(&str, &str)], stdin: &str) -> Output {
    let mut c = Command::cargo_bin("mnemonic").unwrap();
    c.args(args).env("PH", PHRASE).env("S1", S1);
    for (k, v) in envs {
        c.env(k, v);
    }
    c.write_stdin(stdin.to_owned()).output().unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn owned(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| a.to_string()).collect()
}

fn with(base: &[String], extra: &[&str]) -> Vec<String> {
    let mut v = base.to_vec();
    v.extend(extra.iter().map(|a| a.to_string()));
    v
}

fn run_v(args: &[String], envs: &[(&str, &str)], stdin: &str) -> Output {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    run(&args, envs, stdin)
}

/// A fixture run: it must succeed, with `code`.
fn made(args: &[String], stdin: &str, code: i32) -> String {
    let o = run_v(args, &[("PH2", PHRASE_2)], stdin);
    assert_eq!(o.status.code(), Some(code), "{args:?}: {}", text(&o.stderr));
    text(&o.stdout)
}

fn strings(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) if !s.is_empty() => vec![s.clone()],
        Value::Array(a) => a.iter().flat_map(strings).collect(),
        _ => Vec::new(),
    }
}

fn flags(flag: &str, values: &[String]) -> Vec<String> {
    assert!(!values.is_empty(), "no {flag} values");
    values
        .iter()
        .flat_map(|v| [flag.to_owned(), v.clone()])
        .collect()
}

/// `convert --from phrase=… --to <to>` of the public phrase with `TREZOR`
/// (or with `pass`, kept as it is).
fn converted(to: &str, pass: &str) -> String {
    let args = owned(&[
        "convert",
        "--from",
        "phrase=@env:PH",
        "--to",
        to,
        "--template",
        "bip84",
        "--network",
        "signet",
        "--passphrase-stdin",
        "--passphrase-exact",
    ]);
    let out = made(&args, &format!("{pass}\n"), 0);
    out.trim().rsplit(' ').next().unwrap().to_owned()
}

/// The descriptor and the first address that `restore` prints for the public
/// phrase with `TREZOR` (or with `pass`, kept as it is).
fn restored(pass: &str) -> (String, String) {
    let args = owned(&[
        "restore",
        "--network",
        "signet",
        "--from",
        "phrase=@env:PH",
        "--template",
        "bip84",
        "--passphrase-stdin",
        "--passphrase-exact",
    ]);
    let out = made(&args, &format!("{pass}\n"), 0);
    let after = |key: &str| {
        let line = out.lines().find_map(|l| l.trim().strip_prefix(key));
        line.unwrap_or_else(|| panic!("no {key} in {out}"))
            .trim()
            .to_owned()
    };
    (after("descriptor:"), after("first recv:"))
}

/// The cards of a bip84 `bundle` of the phrase with `TREZOR`.
fn single_cards(form: &str) -> Value {
    let args = owned(&[
        "bundle",
        "--network",
        "signet",
        "--template",
        "bip84",
        "--slot",
        "@0.phrase=@env:PH",
        "--md1-form",
        form,
        "--json",
        "--passphrase-stdin",
    ]);
    serde_json::from_str(&made(&args, "TREZOR\n", 0)).unwrap()
}

/// The second key: its account xpub and master fingerprint.
fn second_key() -> (String, String) {
    let ask = |to: &[&str]| {
        let args = with(
            &owned(&[
                "convert",
                "--from",
                "phrase=@env:PH2",
                "--network",
                "signet",
            ]),
            to,
        );
        let out = made(&args, "", 0);
        out.trim().rsplit(' ').next().unwrap().to_owned()
    };
    (
        ask(&["--to", "xpub", "--path", PATH_2]),
        ask(&["--to", "fingerprint", "--template", "bip84"]),
    )
}

/// The cards of a 2-of-2 template `bundle` of the phrase with `TREZOR` and the
/// second key.
fn multi_cards(xpub: &str, fp: &str) -> Value {
    let slots = [
        format!("@1.xpub={xpub}"),
        format!("@1.fingerprint={fp}"),
        format!("@1.path={PATH_2}"),
    ];
    let args = owned(&[
        "bundle",
        "--network",
        "signet",
        "--template",
        "wsh-sortedmulti",
        "--threshold",
        "2",
        "--slot",
        "@0.phrase=@env:PH",
        "--slot",
        &slots[0],
        "--slot",
        &slots[1],
        "--slot",
        &slots[2],
        "--md1-form",
        "template",
        "--json",
        "--passphrase-stdin",
    ]);
    // Exit 4: no path family given.
    serde_json::from_str(&made(&args, "TREZOR\n", 4)).unwrap()
}

/// One command line of a verb that reads.
struct Form {
    name: &'static str,
    args: Vec<String>,
    /// Compared as `address-of-seed --json`.
    search_json: bool,
    /// The remedy of the refusal on `--passphrase-stdin`.
    remedy: &'static str,
}

fn forms() -> Vec<Form> {
    let form = |name, args: Vec<String>| Form {
        name,
        args,
        search_json: false,
        remedy: "leave out --passphrase-stdin",
    };
    let restore = owned(&["restore", "--network", "signet", "--from", "phrase=@env:PH"]);
    let single = single_cards("policy");
    let template = single_cards("template");
    let (xpub_2, fp_2) = second_key();
    let multi = multi_cards(&xpub_2, &fp_2);
    let multi_md1 = flags("--md1", &strings(&multi["md1"]));
    let own_cosigner = format!("@1={xpub_2}");
    let account = converted("xpub", "TREZOR");
    let (descriptor, address) = restored("TREZOR");

    let mut single_verify = owned(&[
        "verify-bundle",
        "--network",
        "signet",
        "--template",
        "bip84",
        "--slot",
        "@0.phrase=@env:PH",
    ]);
    for kind in ["ms1", "mk1", "md1"] {
        single_verify.extend(flags(&format!("--{kind}"), &strings(&single[kind])));
    }
    let mut multi_verify = owned(&["verify-bundle", "--network", "signet"]);
    multi_verify.extend(multi_md1.clone());
    multi_verify.extend(flags("--mk1", &strings(&multi["mk1"])));
    multi_verify.extend(owned(&[
        "--from",
        "phrase=@env:PH",
        "--cosigner",
        &own_cosigner,
    ]));

    let mut out = vec![
        form(
            "restore, single-sig",
            with(&restore, &["--template", "bip84"]),
        ),
        form(
            "restore, keyed md1",
            [restore.clone(), flags("--md1", &strings(&single["md1"]))].concat(),
        ),
        form(
            "restore, single-sig template md1",
            [restore.clone(), flags("--md1", &strings(&template["md1"]))].concat(),
        ),
        form(
            "restore, multisig template md1",
            [
                restore.clone(),
                multi_md1.clone(),
                flags("--cosigner", &strings(&multi["mk1"][1])),
            ]
            .concat(),
        ),
        form("verify-bundle, own cards", single_verify),
        form("verify-bundle, multisig template", multi_verify),
        form(
            "slip39 combine",
            owned(&["slip39", "combine", "--share", "@env:S1"]),
        ),
    ];
    for (name, verb, target) in [
        ("path-of-xpub", "path-of-xpub", ["--target-xpub", &account]),
        (
            "passphrase-of-xpub",
            "passphrase-of-xpub",
            ["--target-xpub", &account],
        ),
        (
            "account-of-descriptor",
            "account-of-descriptor",
            ["--descriptor", &descriptor],
        ),
        (
            "address-of-seed",
            "address-of-seed",
            ["--target-address", &address],
        ),
    ] {
        let mut args = owned(&[
            "xpub-search",
            verb,
            "--phrase",
            "@env:PH",
            "--network",
            "signet",
        ]);
        args.extend(owned(&target));
        let mut f = form(name, args);
        if name == "passphrase-of-xpub" {
            f.remedy = "give an empty value";
        }
        if name == "address-of-seed" {
            f.args.push("--json".into());
            f.search_json = true;
        }
        out.push(f);
    }
    out
}

/// What of stdout says which wallet was read.
fn said(f: &Form, o: &Output) -> String {
    if !f.search_json {
        return text(&o.stdout);
    }
    let mut v: Value = serde_json::from_slice(&o.stdout).unwrap();
    for w in v["wallets"].as_array_mut().unwrap() {
        let w = w.as_object_mut().unwrap();
        w.remove("redaction_note");
        w.remove("bundle_command");
    }
    v.to_string()
}

/// The run `o` gave the result of `c` and said once that it removed something.
fn assert_stripped(f: &Form, row: &str, o: &Output, c: &Output, source: &str) {
    let err = text(&o.stderr);
    assert_eq!(o.status.code(), c.status.code(), "{row}: {err}");
    assert_eq!(said(f, o), said(f, c), "{row}");
    assert_eq!(err.matches(&note(source)).count(), 1, "{row}: {err}");
    assert!(!err.contains("is used exactly as it is"), "{row}: {err}");
    assert!(!err.contains("TREZOR"), "{row} echoed: {err}");
}

#[test]
fn every_reading_verb_strips_says_so_and_takes_exact() {
    for f in forms() {
        let name = f.name;
        let stdin = with(&f.args, &["--passphrase-stdin"]);
        let exact = with(&stdin, &["--passphrase-exact"]);
        let c = run_v(&stdin, &[], "TREZOR\n");
        let err = text(&c.stderr);
        assert_eq!(c.status.code(), Some(0), "{name}: {err}");
        assert!(!err.contains("they were removed"), "{name}: {err}");

        for pw in EDGES {
            let row = format!("{name} {pw:?}");
            let o = run_v(&stdin, &[], &format!("{pw}\n"));
            assert_stripped(&f, &row, &o, &c, "stdin");
        }

        let dash = run_v(&with(&f.args, &["--passphrase", "-"]), &[], "TREZOR \n");
        assert_stripped(&f, &format!("{name} -"), &dash, &c, "stdin");
        let env = run_v(
            &with(&f.args, &["--passphrase", "@env:PW"]),
            &[("PW", "TREZOR ")],
            "",
        );
        assert_stripped(
            &f,
            &format!("{name} env"),
            &env,
            &c,
            "environment variable PW",
        );
        let argv = run_v(
            &with(&f.args, &["--allow-argv-secret", "--passphrase", "TREZOR "]),
            &[],
            "",
        );
        assert_stripped(&f, &format!("{name} argv"), &argv, &c, "the command line");
        if f.search_json {
            for (o, channel) in [
                (&env, "--passphrase @env:PW"),
                (&dash, "--passphrase -"),
                (&argv, "--passphrase -"),
            ] {
                let v: Value = serde_json::from_slice(&o.stdout).unwrap();
                let command = v["wallets"][0]["bundle_command"].as_str().unwrap();
                assert!(command.contains(channel), "{name}: {command}");
                assert!(!command.contains("--passphrase-exact"), "{name}: {command}");
            }
        }

        let kept = run_v(&exact, &[], "TREZOR \n");
        let err = text(&kept.stderr);
        assert!(!err.contains("they were removed"), "{name}: {err}");
        assert!(
            kept.status.code() != c.status.code() || said(&f, &kept) != said(&f, &c),
            "{name}: --passphrase-exact gave the wallet without the space: {err}"
        );

        let plain = run_v(&exact, &[], "TREZOR\n");
        let err = text(&plain.stderr);
        assert_eq!(plain.status.code(), Some(0), "{name}: {err}");
        assert_eq!(said(&f, &plain), said(&f, &c), "{name}");
        assert!(!err.contains("they were removed"), "{name}: {err}");

        let nothing = run_v(&stdin, &[], "   \n");
        let err = text(&nothing.stderr);
        assert_eq!(nothing.status.code(), Some(8), "{name}: {err}");
        assert!(
            nothing.stdout.is_empty(),
            "{name}: {}",
            text(&nothing.stdout)
        );
        assert!(err.contains(&only("stdin", f.remedy)), "{name}: {err}");
    }
}

const RESTORE: &[&str] = &[
    "restore",
    "--network",
    "signet",
    "--from",
    "phrase=@env:PH",
    "--template",
    "bip84",
    "--passphrase-stdin",
];
const COMBINE: &[&str] = &[
    "slip39",
    "combine",
    "--share",
    "@env:S1",
    "--passphrase-stdin",
];

#[test]
fn known_fingerprints() {
    let exact = |base: &[&str]| with(&owned(base), &["--passphrase-exact"]);
    for (args, pw, want) in [
        (owned(RESTORE), "TREZOR \n", "b4e3f5ed"),
        (exact(RESTORE), "TREZOR \n", "1727e924"),
        (exact(RESTORE), "   \n", "f7922428"),
        (owned(RESTORE), "\u{b4}TREZOR\n", "92f9c96b"),
    ] {
        let o = run_v(&args, &[], pw);
        let (out, err) = (text(&o.stdout), text(&o.stderr));
        assert_eq!(o.status.code(), Some(0), "{pw:?}: {err}");
        assert!(
            out.contains(&format!("master fingerprint: {want}")),
            "{pw:?}: {out}"
        );
        if pw.starts_with('\u{b4}') {
            assert!(!err.contains("they were removed"), "{err}");
        }
    }
    for (args, pw, want) in [
        (
            owned(COMBINE),
            "TREZOR \n",
            "bb54aac4b89dc868ba37d9cc21b2cece",
        ),
        (
            exact(COMBINE),
            "TREZOR \n",
            "973b47f132905be7baef615423fdc1a3",
        ),
        (exact(COMBINE), "   \n", "422749f917d49e55cee9d1a9d1b3bf73"),
    ] {
        let o = run_v(&args, &[], pw);
        assert_eq!(o.status.code(), Some(0), "{pw:?}: {}", text(&o.stderr));
        assert_eq!(text(&o.stdout).trim(), want, "{pw:?}");
    }
}

#[test]
fn line_ends_and_what_is_left() {
    let go = |pw: &str| {
        let o = run(RESTORE, &[], pw);
        let (out, err) = (text(&o.stdout), text(&o.stderr));
        assert_eq!(o.status.code(), Some(0), "{pw:?}: {err}");
        (out, err)
    };
    let line_break = "warning: --passphrase from stdin contains a line break or another control character (after removing one trailing line end); what is left is used exactly as it is, and it opens another wallet than without it.";
    let (out, err) = go("TREZOR \n\n");
    let at = err.find(&note("stdin")).expect(&err);
    assert!(err[at..].contains(line_break), "{err}");
    assert!(out.contains("master fingerprint: 48efb44f"), "{out}");

    let (out, err) = go("TREZOR\n\n");
    assert!(
        err.contains("(after removing one trailing line end); it is used exactly as it is,"),
        "{err}"
    );
    assert!(!err.contains("they were removed"), "{err}");
    assert!(out.contains("master fingerprint: 48efb44f"), "{out}");

    let (_, err) = go(" TRE\u{200b}ZOR\n");
    assert_eq!(err.matches(&note("stdin")).count(), 1, "{err}");
    assert!(
        err.contains("contains a zero-width space (U+200B) at character 4; what is left is used exactly as it is"),
        "{err}"
    );

    let (_, err) = go("\u{200b}TREZOR\n");
    assert!(!err.contains("they were removed"), "{err}");

    let (_, err) = go("\n");
    assert!(
        err.contains(
            "warning: --passphrase from stdin is empty; proceeding with the EMPTY passphrase"
        ),
        "{err}"
    );
    assert!(!err.contains("they were removed"), "{err}");
}

#[test]
fn passphrase_of_xpub_remedies() {
    let target = converted("xpub", "TREZOR");
    let base = owned(&[
        "xpub-search",
        "passphrase-of-xpub",
        "--network",
        "signet",
        "--phrase",
        "@env:PH",
        "--target-xpub",
        &target,
    ]);
    let ends = |o: &Output, want: &str| {
        let err = text(&o.stderr);
        assert_eq!(o.status.code(), Some(8), "{err}");
        assert!(o.stdout.is_empty(), "{err}");
        assert!(err.trim_end().ends_with(want), "want {want:?}: {err}");
    };
    let env = with(&base, &["--passphrase", "@env:PW"]);
    ends(
        &run_v(&env, &[("PW", "   ")], ""),
        "for no passphrase, give an empty value.",
    );
    let argv = with(&base, &["--allow-argv-secret", "--passphrase", "   "]);
    ends(
        &run_v(&argv, &[], ""),
        "for no passphrase, give --passphrase \"\".",
    );
    // Each remedy, followed as written, is a command line that is taken.
    let empty_env = run_v(&env, &[("PW", "")], "");
    let empty_argv = with(&base, &["--allow-argv-secret", "--passphrase", ""]);
    for o in [empty_env, run_v(&empty_argv, &[], "")] {
        assert_ne!(o.status.code(), Some(64), "{}", text(&o.stderr));
    }
    // A descriptor that holds an empty value is refused as one that gave
    // nothing, so the remedy is the command line's.
    #[cfg(unix)]
    {
        let o = Command::new("/bin/sh")
            .args(["-c", r#"exec "$0" "$@" 3<&0"#])
            .arg(assert_cmd::cargo::cargo_bin("mnemonic"))
            .args(with(&base, &["--passphrase", "@fd:3"]))
            .env("PH", PHRASE)
            .write_stdin("   \n")
            .output()
            .unwrap();
        ends(&o, "for no passphrase, give --passphrase \"\".");
        // As printed, without `--allow-argv-secret`: the search runs and
        // finds nothing, since the target holds `TREZOR`.
        let printed = run_v(&with(&base, &["--passphrase", ""]), &[], "");
        assert_eq!(printed.status.code(), Some(1), "{}", text(&printed.stderr));
    }
}

#[test]
fn a_candidate_list_stays_exact() {
    let dir = tempfile::tempdir().unwrap();
    let list = dir.path().join("list");
    let search = |target: &str, lines: &str| {
        std::fs::write(&list, lines).unwrap();
        let o = run(
            &[
                "xpub-search",
                "passphrase-of-xpub",
                "--network",
                "signet",
                "--phrase",
                "@env:PH",
                "--target-xpub",
                target,
                "--passphrase-candidates-file",
                list.to_str().unwrap(),
            ],
            &[],
            "",
        );
        let (out, err) = (text(&o.stdout), text(&o.stderr));
        assert_eq!(o.status.code(), Some(0), "{err}");
        assert!(out.contains("line 2"), "{out}");
        err
    };
    let err = search(&converted("xpub", "TREZOR "), "one\nTREZOR \n");
    assert_eq!(err.matches(LINE_MATCHED).count(), 1, "{err}");
    let err = search(&converted("xpub", "TREZOR"), "one\nTREZOR\n");
    assert!(!err.contains(LINE_MATCHED), "{err}");
}

#[test]
fn address_of_seed_prints_a_command_that_makes_the_same_wallet() {
    let search = |address: &str, pw: &str, extra: &[&str]| {
        let mut args = vec![
            "xpub-search",
            "address-of-seed",
            "--network",
            "signet",
            "--phrase",
            "@env:PH",
            "--target-address",
            address,
            "--passphrase",
            "@env:PW",
        ];
        args.extend(extra);
        let o = run(&args, &[("PW", pw)], "");
        let (out, err) = (text(&o.stdout), text(&o.stderr));
        assert_eq!(o.status.code(), Some(0), "{pw:?}: {err}");
        (out, err)
    };
    // The line after "to mint this wallet, run:", run as printed by a shell.
    let printed = |out: &str| {
        let mut lines = out
            .lines()
            .skip_while(|l| *l != "to mint this wallet, run:");
        lines.nth(1).expect(out).trim().to_owned()
    };
    let as_printed = |command: &str, pw: &str| {
        let bin = assert_cmd::cargo::cargo_bin("mnemonic");
        let rest = command.strip_prefix("mnemonic ").expect(command);
        std::process::Command::new("sh")
            .arg("-c")
            .arg(format!("\"{}\" {rest}", bin.display()))
            .env("PH", PHRASE)
            .env("PW", pw)
            .output()
            .unwrap()
    };

    let (_, clean) = restored("TREZOR");
    let (out, err) = search(&clean, "TREZOR ", &[]);
    let command = printed(&out);
    assert!(!command.contains("--passphrase-exact"), "{command}");
    assert!(err.contains(&format!("note: {WITHOUT_THEM}\n")), "{err}");
    let o = as_printed(&command, "TREZOR");
    let err = text(&o.stderr);
    assert_eq!(o.status.code(), Some(0), "{err}");
    assert!(err.contains("# fingerprint: b4e3f5ed"), "{err}");
    let o = as_printed(&command, "TREZOR ");
    assert_eq!(o.status.code(), Some(8), "{}", text(&o.stderr));

    let (out, _) = search(&clean, "TREZOR ", &["--json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    let words = v["wallets"][0]["redaction_note"].as_str().unwrap();
    assert!(words.contains(WITHOUT_THEM), "{words}");

    let (_, spaced) = restored("TREZOR ");
    let (out, err) = search(&spaced, "TREZOR ", &["--passphrase-exact"]);
    let command = printed(&out);
    assert!(command.contains("--passphrase-exact"), "{command}");
    assert!(!err.contains(WITHOUT_THEM), "{err}");
    let o = as_printed(&command, "TREZOR ");
    let err = text(&o.stderr);
    assert_eq!(o.status.code(), Some(0), "{err}");
    assert!(err.contains("# fingerprint: 1727e924"), "{err}");

    let odd = "TREZOR\u{a0}";
    let (_, address) = restored(odd);
    let (out, _) = search(&address, odd, &["--passphrase-exact"]);
    assert!(
        out.contains(
            "`restore` opens the wallet with the seed, this passphrase and --passphrase-exact"
        ),
        "{out}"
    );
    let mut restore = owned(RESTORE);
    restore.pop();
    restore.extend(owned(&["--passphrase", "@env:PW", "--passphrase-exact"]));
    let o = run_v(&restore, &[("PW", odd)], "");
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(text(&o.stdout).contains(&address), "{}", text(&o.stdout));
}

/// Where a cosigner's origin is unknown the command holds a placeholder; it
/// too would be given the passphrase, so its note is printed all the same.
#[test]
fn address_of_seed_says_it_after_a_command_with_a_placeholder() {
    // A two-key wallet whose second key is given bare, at a depth that is not
    // the canonical one of this shape.
    let origin = "m/84'/1'/0'";
    let key = |phrase: &str, path: &str| {
        let args = owned(&[
            "convert",
            "--from",
            phrase,
            "--to",
            "xpub",
            "--path",
            path,
            "--network",
            "signet",
            "--passphrase-stdin",
        ]);
        let pass = if phrase.ends_with("PH") {
            "TREZOR\n"
        } else {
            "\n"
        };
        let out = made(&args, pass, 0);
        out.trim().rsplit(' ').next().unwrap().to_owned()
    };
    let own = key("phrase=@env:PH", PATH_2);
    let cosigner = key("phrase=@env:PH2", origin);
    let address = {
        use miniscript::{Descriptor, DescriptorPublicKey};
        use std::str::FromStr;
        let d = format!("wsh(sortedmulti(2,{own}/0/*,{cosigner}/0/*))");
        let d = Descriptor::<DescriptorPublicKey>::from_str(&d).unwrap();
        let at = d.derive_at_index(0).unwrap();
        at.address(bitcoin::Network::Signet).unwrap().to_string()
    };
    let search = |extra: &[&str]| {
        let mut args = vec![
            "xpub-search",
            "address-of-seed",
            "--network",
            "signet",
            "--phrase",
            "@env:PH",
            "--descriptor",
            "wsh(sortedmulti(2,@0/<0;1>/*,@1/<0;1>/*))",
            "--cosigner",
            &cosigner,
            "--target-address",
            &address,
            "--passphrase",
            "@env:PW",
        ];
        args.extend(extra);
        let o = run(&args, &[("PW", "TREZOR ")], "");
        let (out, err) = (text(&o.stdout), text(&o.stderr));
        assert_eq!(o.status.code(), Some(4), "{out}\n{err}");
        (out, err)
    };

    let (out, err) = search(&[]);
    let commands = out.matches("<origin of this xpub>").count();
    assert!(commands > 0, "{out}");
    let said = format!("note: {WITHOUT_THEM}\n");
    assert_eq!(err.matches(&said).count(), commands, "{err}");

    let (out, _) = search(&["--json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    let wallets = v["wallets"].as_array().unwrap();
    assert!(!wallets.is_empty(), "{out}");
    for w in wallets {
        assert!(w["bundle_command"].is_null(), "{w}");
        assert!(w["redaction_note"].is_null(), "{w}");
    }
}

#[test]
fn making_verbs_say_what_exact_costs() {
    let bundle: &[&str] = &[
        "bundle",
        "--network",
        "signet",
        "--template",
        "bip84",
        "--slot",
        "@0.phrase=@env:PH",
    ];
    let split: &[&str] = &[
        "slip39",
        "split",
        "--from",
        "phrase=@env:PH",
        "--group-threshold",
        "1",
        "--group",
        "2,2",
    ];
    let derive: &[&str] = &[
        "derive-child",
        "--from",
        "phrase=@env:PH",
        "--application",
        "bip39",
        "--length",
        "12",
        "--index",
        "0",
    ];
    let addresses: &[&str] = &[
        "addresses",
        "--network",
        "signet",
        "--from",
        "phrase=@env:PH",
        "--address-type",
        "p2wpkh",
        "--count",
        "1",
    ];
    let convert: &[&str] = &[
        "convert",
        "--from",
        "phrase=@env:PH",
        "--to",
        "fingerprint",
        "--template",
        "bip84",
    ];
    let secret = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(secret.path(), PHRASE).unwrap();
    let silent: &[&str] = &[
        "silent-payment",
        "--network",
        "signet",
        "--secret-file",
        secret.path().to_str().unwrap(),
    ];
    for (verb, says) in [
        (bundle, 1),
        (split, 1),
        (derive, 0),
        (addresses, 0),
        (convert, 0),
        (silent, 0),
    ] {
        let args = with(&owned(verb), &["--passphrase-stdin", "--passphrase-exact"]);
        for (pw, want) in [("TREZOR \n", says), ("TREZOR\n", 0)] {
            let o = run_v(&args, &[], pw);
            let err = text(&o.stderr);
            assert_eq!(o.status.code(), Some(0), "{} {pw:?}: {err}", verb[0]);
            assert_eq!(err.matches(MADE).count(), want, "{} {pw:?}: {err}", verb[0]);
        }
    }
}

#[test]
fn exact_with_nothing_to_keep() {
    let exact = with(&owned(RESTORE), &["--passphrase-exact"]);
    let a = run(RESTORE, &[], "\n");
    let b = run_v(&exact, &[], "\n");
    assert_eq!(b.status.code(), Some(0), "{}", text(&b.stderr));
    assert!(
        text(&b.stderr).contains("is empty; proceeding with the EMPTY passphrase"),
        "{}",
        text(&b.stderr)
    );
    assert_eq!(
        (a.status.code(), text(&a.stdout), text(&a.stderr)),
        (b.status.code(), text(&b.stdout), text(&b.stderr))
    );

    let mut bare = owned(RESTORE);
    bare.pop();
    let a = run_v(&bare, &[], "");
    let b = run_v(&with(&bare, &["--passphrase-exact"]), &[], "");
    assert_eq!(
        (a.status.code(), text(&a.stdout), text(&a.stderr)),
        (b.status.code(), text(&b.stdout), text(&b.stderr))
    );
}
