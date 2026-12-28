//! Every command that makes, shows or checks a wallet says what each `after(n)`
//! of it means, and that a hash path opens only with a secret of 32 bytes.
//! Published test phrases only.

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const LEGAL: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";

/// The SHA-256 of nothing: a digest that no one has a use for.
const H32: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

const HEIGHT_800000_MAKES: &str = "warning: after(800000) is block height 800000, not a date and not 800000 blocks from now. Bitcoin mainnet has already passed it, by this computer's clock: on mainnet it holds nobody back. Where a spend path has no other wait, its keys can spend from the first coin on. If it should wait, use a block height that is still ahead. But a wallet that already holds coins keeps its number: with another number it is another wallet, with other addresses.";
const HEIGHT_800000_SHOWS: &str = "note: after(800000) is block height 800000, not a date and not 800000 blocks from now. Bitcoin mainnet has passed it, by this computer's clock: on mainnet this lock is open.";
const HEIGHT_800000_TEST: &str = "note: after(800000) is block height 800000, not a date and not 800000 blocks from now. Each test network counts its own blocks: ask a node of that network for its height (getblockcount).";
const HEIGHT_2000000: &str = "note: after(2000000) is block height 2000000, not a date and not 2000000 blocks from now. Bitcoin mainnet reaches it about May 2046.";
const HEIGHT_4000000: &str = "warning: after(4000000) is block height 4000000, not a date and not 4000000 blocks from now. Bitcoin mainnet reaches it about the year 2084. Until then nobody can use a spend path that needs it; if every path needs it, the coins are frozen. Check the number before you pay to this wallet.";
const HEIGHT_20270101: &str = "warning: after(20270101) is block height 20270101, not a date and not 20270101 blocks from now. Bitcoin mainnet reaches it about the year 2393. Until then nobody can use a spend path that needs it; if every path needs it, the coins are frozen. Check the number before you pay to this wallet.";
const TIME_1700000000_MAKES: &str = "warning: after(1700000000) is the Unix time 1700000000: 14 November 2023, 22:13 UTC. That is already past, by this computer's clock: it holds nobody back. Where a spend path has no other wait, its keys can spend from the first coin on. If it should wait, use a Unix time that is still ahead. But a wallet that already holds coins keeps its number: with another number it is another wallet, with other addresses.";
const TIME_1700000000_SHOWS: &str = "note: after(1700000000) is the Unix time 1700000000: 14 November 2023, 22:13 UTC. That is past, by this computer's clock: this lock is open, or opens within a few hours.";
const TIME_2147483000: &str =
    "note: after(2147483000) is the Unix time 2147483000: 19 January 2038, 03:03 UTC.";
const HASH_MAKES: &str = "warning: a hash path opens only with a secret of exactly 32 bytes (64 hex characters). mnemonic sees only the hash, so it cannot check that. The hash of anything else, such as the text of a passphrase or the 64 characters themselves, gives a path that nobody can ever spend. For a new wallet, `ms hashlock` makes a secret of the right length, and its hash.";
const HASH_SHOWS: &str = "note: a hash path opens only with a secret of exactly 32 bytes (64 hex characters). mnemonic sees only the hash, so it cannot check that.";

fn run(args: &[&str]) -> (i32, String, String) {
    let out = assert_cmd::Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .env("S", PHRASE)
        .env("T", LEGAL)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

/// The lines of `err` about an `after()` or a hash path.
fn notes(err: &str) -> Vec<&str> {
    err.lines()
        .filter(|l| {
            ["note: ", "warning: "].iter().any(|p| {
                l.strip_prefix(p)
                    .is_some_and(|r| r.starts_with("after(") || r.starts_with("a hash path "))
            })
        })
        .collect()
}

/// Run `args`; it exits `code`, prints `want` and no other line of these, and
/// puts none of them on stdout. Returns stdout.
#[track_caller]
fn says(args: &[&str], code: i32, want: &[&str]) -> String {
    let (got, out, err) = run(args);
    assert_eq!(got, code, "{args:?}: {err}");
    assert!(!out.is_empty(), "{args:?}: {err}");
    assert_eq!(notes(&err), want, "{args:?}: {err}");
    assert_eq!(notes(&out), Vec::<&str>::new(), "{args:?}: {out}");
    out
}

/// The account keys of the two phrases on `network`, with their origins.
fn keys(network: &str) -> [String; 2] {
    let coin = if network == "mainnet" { "0h" } else { "1h" };
    let path = format!("m/84h/{coin}/0h");
    ["S", "T"].map(|var| {
        let from = format!("phrase=@env:{var}");
        let args = ["convert", "--from", &from, "--network", network];
        let to = ["--to", "fingerprint", "--to", "xpub", "--path", &path];
        let (code, out, err) = run(&[&args[..], &to].concat());
        assert_eq!(code, 0, "{err}");
        let word = |name: &str| {
            let line = out.lines().find_map(|l| l.strip_prefix(name));
            line.unwrap().trim().to_string()
        };
        format!(
            "[{}/84h/{coin}/0h]{}",
            word("fingerprint: "),
            word("xpub: ")
        )
    })
}

/// A third key: the first phrase's account 1.
fn key_of_account_one() -> String {
    let args = ["convert", "--from", "phrase=@env:S", "--to", "fingerprint"];
    let to = ["--to", "xpub", "--path", "m/84h/0h/1h"];
    let (code, out, err) = run(&[&args[..], &to].concat());
    assert_eq!(code, 0, "{err}");
    let word = |name: &str| {
        let line = out.lines().find_map(|l| l.strip_prefix(name));
        line.unwrap().trim().to_string()
    };
    format!("[{}/84h/0h/1h]{}", word("fingerprint: "), word("xpub: "))
}

/// Key A, or key B and what `rest` asks for.
fn or_b(a: &str, b: &str, rest: &str) -> String {
    format!("wsh(or_d(pk({a}/<0;1>/*),and_v(v:pkh({b}/<0;1>/*),{rest})))")
}

/// An `older()` in the same path still waits, so the line may not say that the
/// path is open.
#[test]
fn the_word_on_a_past_date_is_true_beside_another_wait() {
    let [a, _] = keys("mainnet");
    let d = format!("wsh(and_v(v:pk({a}/<0;1>/*),and_v(v:older(144),after(800000))))");
    for args in [
        &["bundle", "--descriptor", &d][..],
        &[
            "export-wallet",
            "--format",
            "descriptor",
            "--descriptor",
            &d,
        ],
    ] {
        let (code, _, err) = run(&[args, &["--network", "mainnet"]].concat());
        assert!(matches!(code, 0 | 4), "{err}");
        assert_eq!(notes(&err), [HEIGHT_800000_MAKES], "{args:?}: {err}");
    }
}

/// Each lock of `bundle` and `export-wallet` has its line, past or ahead.
#[test]
fn a_new_wallet_says_what_each_lock_means() {
    for (network, after, want) in [
        ("mainnet", 1_700_000_000_u32, TIME_1700000000_MAKES),
        ("mainnet", 800_000, HEIGHT_800000_MAKES),
        ("mainnet", 2_147_483_000, TIME_2147483000),
        ("mainnet", 2_000_000, HEIGHT_2000000),
        ("mainnet", 4_000_000, HEIGHT_4000000),
        ("mainnet", 20_270_101, HEIGHT_20270101),
        ("signet", 1_700_000_000, TIME_1700000000_MAKES),
        // The heights of a test network are not those of the main one.
        ("signet", 800_000, HEIGHT_800000_TEST),
        ("signet", 2_147_483_000, TIME_2147483000),
    ] {
        let [a, b] = keys(network);
        let lock = format!("after({after})");
        let concrete = or_b(&a, &b, &lock);
        let slots = or_b("@0", "@1", &lock);
        for args in [
            &["bundle", "--descriptor", &concrete][..],
            &[
                "bundle",
                "--descriptor",
                &slots,
                "--slot",
                "@0.phrase=@env:S",
                "--slot",
                "@1.phrase=@env:T",
            ],
            &[
                "export-wallet",
                "--format",
                "descriptor",
                "--descriptor",
                &concrete,
            ],
            &[
                "export-wallet",
                "--format",
                "bitcoin-core",
                "--descriptor",
                &concrete,
            ],
        ] {
            let (code, out, err) = run(&[args, &["--network", network]].concat());
            assert!(matches!(code, 0 | 4) && !out.is_empty(), "{args:?}: {err}");
            assert_eq!(notes(&err), [want], "{args:?}: {err}");
        }
    }
}

/// Two locks come smallest first, the same one once, the hash line after them.
#[test]
fn the_locks_come_in_order_and_the_hash_after_them() {
    let [a, b] = keys("mainnet");
    let d = format!(
        "wsh(andor(pk({a}/<0;1>/*),after(2000000),and_v(v:pk({b}/<0;1>/*),and_v(v:sha256({H32}),and_v(v:after(800000),after(800000))))))"
    );
    let want = [HEIGHT_800000_MAKES, HEIGHT_2000000, HASH_MAKES];
    for args in [
        &["bundle", "--network", "mainnet", "--descriptor", &d][..],
        &[
            "export-wallet",
            "--format",
            "descriptor",
            "--descriptor",
            &d,
        ],
    ] {
        says(args, 0, &want);
    }
}

/// The same in the leaves of a taproot tree, and inside `sh(wsh())`.
#[test]
fn a_taproot_tree_and_a_wrapped_script_are_walked() {
    let [a, b] = keys("mainnet");
    let c = key_of_account_one();
    let tree = format!(
        "tr({a}/<0;1>/*,{{and_v(v:pk({b}/<0;1>/*),after(800000)),and_v(v:pk({c}/<0;1>/*),and_v(v:sha256({H32}),after(2000000)))}})"
    );
    let wrapped = format!("sh(wsh(and_v(v:pk({a}/<0;1>/*),after(800000))))");
    for (d, want) in [
        (tree, &[HEIGHT_800000_MAKES, HEIGHT_2000000, HASH_MAKES][..]),
        (wrapped, &[HEIGHT_800000_MAKES][..]),
    ] {
        says(
            &["bundle", "--network", "mainnet", "--descriptor", &d],
            0,
            want,
        );
        says(
            &[
                "export-wallet",
                "--format",
                "descriptor",
                "--descriptor",
                &d,
            ],
            0,
            want,
        );
    }
}

/// A file with two wallets says each wallet's lines.
#[test]
fn each_wallet_of_a_core_file_has_its_lines() {
    let [a, b] = keys("mainnet");
    let mut descriptors = Vec::new();
    for rest in [
        "after(800000)".to_string(),
        format!("and_v(v:sha256({H32}),after(800000))"),
    ] {
        let d = or_b(&a, &b, &rest);
        let args = ["export-wallet", "--format", "descriptor", "--descriptor"];
        let (code, out, err) = run(&[&args[..], &[&d]].concat());
        assert_eq!(code, 0, "{err}");
        descriptors.push(serde_json::json!({"desc": out.trim(), "active": false}));
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("core.json");
    let file = serde_json::json!({"wallet_name": "two", "descriptors": descriptors});
    std::fs::write(&path, file.to_string()).unwrap();
    let args = ["import-wallet", "--format", "bitcoin-core", "--blob"];
    says(
        &[&args[..], &[path.to_str().unwrap()]].concat(),
        0,
        &[HEIGHT_800000_SHOWS, HEIGHT_800000_SHOWS, HASH_SHOWS],
    );
}

/// Each kind of hash is a hash path, in the card and in the file.
#[test]
fn every_kind_of_hash_is_a_hash_path() {
    let [a, b] = keys("mainnet");
    let h20 = &H32[..40];
    for hash in [
        format!("sha256({H32})"),
        format!("hash256({H32})"),
        format!("ripemd160({h20})"),
        format!("hash160({h20})"),
    ] {
        let d = or_b(&a, &b, &hash);
        says(
            &["bundle", "--network", "mainnet", "--descriptor", &d],
            0,
            &[HASH_MAKES],
        );
        says(
            &[
                "export-wallet",
                "--format",
                "descriptor",
                "--descriptor",
                &d,
            ],
            0,
            &[HASH_MAKES],
        );
    }
}

/// A wallet without a lock or a hash has none of the lines.
#[test]
fn a_wallet_without_them_has_no_line() {
    let [a, b] = keys("mainnet");
    let d = or_b(&a, &b, "older(144)");
    says(
        &["bundle", "--network", "mainnet", "--descriptor", &d],
        0,
        &[],
    );
    says(
        &[
            "export-wallet",
            "--format",
            "descriptor",
            "--descriptor",
            &d,
        ],
        0,
        &[],
    );
    // A public key hash is not a hash path.
    let pkh = format!("pkh({a}/<0;1>/*)");
    says(
        &[
            "export-wallet",
            "--format",
            "descriptor",
            "--descriptor",
            &pkh,
        ],
        0,
        &[],
    );
}

/// The commands that show, check or restore a wallet: `import-wallet` (and the
/// two that read its envelope), `restore` and `verify-bundle`.
#[test]
fn a_wallet_that_is_there_says_what_its_locks_mean() {
    for (network, after, shows, makes) in [
        ("mainnet", 800_000, HEIGHT_800000_SHOWS, HEIGHT_800000_MAKES),
        (
            "mainnet",
            1_700_000_000,
            TIME_1700000000_SHOWS,
            TIME_1700000000_MAKES,
        ),
        ("mainnet", 2_000_000, HEIGHT_2000000, HEIGHT_2000000),
        ("signet", 800_000, HEIGHT_800000_TEST, HEIGHT_800000_TEST),
    ] {
        let [a, b] = keys(network);
        let d = or_b(&a, &b, &format!("and_v(v:sha256({H32}),after({after}))"));
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str, body: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, body).unwrap();
            path.to_str().unwrap().to_string()
        };
        let net = ["--network", network];
        let made = [makes, HASH_MAKES];
        let shown = [shows, HASH_SHOWS];

        let blob = file("wallet.txt", &d);
        let import = ["import-wallet", "--format", "descriptor", "--json"];
        let envelope = says(&[&import[..], &["--blob", &blob], &net].concat(), 0, &shown);
        let envelope = file("envelope.json", &envelope);
        let args = ["bundle", "--import-json", &envelope];
        says(&[&args[..], &net].concat(), 0, &made);
        let args = ["export-wallet", "--format", "descriptor"];
        let from = ["--from-import-json", &envelope];
        says(&[&args[..], &from, &net].concat(), 0, &made);

        let args = ["bundle", "--descriptor", &d, "--json"];
        let bundle = says(&[&args[..], &net].concat(), 0, &made);
        let cards: serde_json::Value = serde_json::from_str(&bundle).unwrap();
        let mut restore = vec!["restore".to_string()];
        for card in cards["md1"].as_array().unwrap() {
            restore.push("--md1".into());
            restore.push(card.as_str().unwrap().into());
        }
        let restore: Vec<&str> = restore.iter().map(String::as_str).collect();
        says(&[&restore[..], &net].concat(), 0, &shown);

        let bundle = file("bundle.json", &bundle);
        let args = ["verify-bundle", "--descriptor", &d, "--bundle-json"];
        says(&[&args[..], &[&bundle], &net].concat(), 0, &shown);

        // Template cards: the keys come from the seed and the other key card.
        let args = ["bundle", "--md1-form", "template", "--json"];
        let template = says(&[&args[..], &["--descriptor", &d], &net].concat(), 0, &made);
        let cards: serde_json::Value = serde_json::from_str(&template).unwrap();
        let strings = |v: &serde_json::Value| -> Vec<String> {
            let v = v.as_array().unwrap().iter();
            v.map(|s| s.as_str().unwrap().to_string()).collect()
        };
        let mut given: Vec<String> = vec!["--from".into(), "phrase=@env:S".into()];
        for card in strings(&cards["md1"]) {
            given.extend(["--md1".into(), card]);
        }
        for chunk in strings(&cards["mk1"][1]) {
            given.extend(["--cosigner".into(), chunk]);
        }
        let given: Vec<&str> = given.iter().map(String::as_str).collect();
        let restore = [&["restore"][..], &given, &net].concat();
        says(&restore, 0, &shown);
        let json = says(&[&restore[..], &["--json"]].concat(), 0, &shown);
        let json: serde_json::Value = serde_json::from_str(&json).unwrap();
        let id = json["wallet_policy_id"].as_str().unwrap();

        let mut verify = [&["verify-bundle"][..], &given, &net].concat();
        verify.extend(["--expect-wallet-id", id]);
        let key_cards: Vec<String> = cards["mk1"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(strings)
            .collect();
        for card in &key_cards {
            verify.extend(["--mk1", card]);
        }
        says(&verify, 0, &shown);
    }
}

/// `build-descriptor` says it for a `--spec` tree and for a `--scheme`, with
/// `--emit-spec` too. Only a network that was named is a test network.
#[test]
fn a_built_descriptor_says_what_its_locks_and_hashes_mean() {
    let [a, b] = keys("mainnet");
    let [ta, tb] = keys("signet");
    let scheme = |a: &str, b: &str| {
        [
            "build-descriptor",
            "--scheme",
            "hashlock-gated",
            "--key",
            a,
            "--hash",
            H32,
            "--recovery-key",
            b,
            "--older",
            "144",
        ]
        .map(str::to_string)
    };
    let main = scheme(&a, &b);
    let main: Vec<&str> = main.iter().map(String::as_str).collect();
    says(&main, 0, &[HASH_MAKES]);
    says(&[&main[..], &["--emit-spec"]].concat(), 0, &[HASH_MAKES]);
    let signet = scheme(&ta, &tb);
    let signet: Vec<&str> = signet.iter().map(String::as_str).collect();
    says(
        &[&signet[..], &["--network", "signet"]].concat(),
        0,
        &[HASH_MAKES],
    );

    let dir = tempfile::tempdir().unwrap();
    for (network, a, b, after, want) in [
        (None, &a, &b, 800_000_u32, HEIGHT_800000_MAKES),
        (None, &a, &b, 2_000_000, HEIGHT_2000000),
        (Some("mainnet"), &a, &b, 800_000, HEIGHT_800000_MAKES),
        (Some("signet"), &ta, &tb, 800_000, HEIGHT_800000_TEST),
    ] {
        let spec = serde_json::json!({
            "schema_version": 1,
            "wrapper": "wsh",
            "root": {"or_d": [
                {"pk": a},
                {"and_v": [
                    {"wrap": {"w": "v", "sub": {"pkh": b}}},
                    {"after": after},
                ]},
            ]},
        });
        let path = dir.path().join("spec.json");
        std::fs::write(&path, spec.to_string()).unwrap();
        let mut args = vec!["build-descriptor", "--spec", path.to_str().unwrap()];
        if let Some(n) = network {
            args.extend(["--network", n]);
        }
        says(&args, 0, &[want]);
    }

    // The tier with the date: ahead, since a past one is refused.
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/descriptor_builder/decaying-multisig.json"
    ))
    .unwrap();
    let first = &fixture["root"]["andor"];
    let second = &first[2]["andor"];
    let mut args: Vec<String> = [
        "build-descriptor",
        "--scheme",
        "decaying-multisig",
        "--threshold",
        "2",
        "--recovery-threshold",
        "2",
        "--older",
        "1000",
        "--recovery-older",
        "2000",
        "--after",
        "2000000",
        "--final-key",
    ]
    .map(str::to_string)
    .into();
    args.push(
        second[2]["and_v"][0]["wrap"]["sub"]["pk"]
            .as_str()
            .unwrap()
            .to_string(),
    );
    for (flag, keys) in [
        ("--key", &first[0]["multi"]["keys"]),
        ("--recovery-key", &second[0]["multi"]["keys"]),
    ] {
        for key in keys.as_array().unwrap() {
            args.extend([flag.to_string(), key.as_str().unwrap().to_string()]);
        }
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    says(&args, 0, &[HEIGHT_2000000]);
}
