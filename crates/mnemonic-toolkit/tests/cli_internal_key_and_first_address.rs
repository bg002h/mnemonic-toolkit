//! A cosigner as the taproot internal key can empty the wallet alone: every verb that
//! takes or prints such a wallet says so. And a Coldcard file whose first address is not
//! the one of its key is refused. Keys of published test phrases, signet.

use assert_cmd::Command;

/// Three published test phrases at m/48'/1'/0'/2'.
const KEYS: [(&str, &str); 3] = [
    ("73c5da0a", "tpubDFH9dgzveyD8zTbPUFuLrGmCydNvxehyNdUXKJAQN8x4aZ4j6UZqGfnqFrD4NqyaTVGKbvEW54tsvPTK2UoSbCC1PJY8iCNiwTL3RWZEheQ"),
    ("b8688df1", "tpubDEfobrrtptRTbKf4gysDhoabneABDTAcdj3Vbn4XwPsLE2pmqpizSPRG6zHsbAMuiSgWmWPsYCLHTKTPpyrGJ5rAoTpKoQNZcxodiPf2tSJ"),
    ("28645006", "tpubDEwqCvJxKwKWX9xvRe48uofWJn1Y89Jn8UeH1Efrjb1UEVjUDy3URYTiqWaVCW7WdvHrL8XrSihHEhTwv5H3VDJoakjuCHiAnr6xcF2Xm4s"),
];
/// BIP-341's point without a known private key.
const NOBODY: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
const ALONE: &str = "alone can spend, whatever the threshold";

fn run(args: &[&str], stdin: &str) -> (i32, String, String) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .write_stdin(stdin)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

fn key(i: usize) -> String {
    let (fp, xpub) = KEYS[i];
    format!("[{fp}/48'/1'/0'/2']{xpub}/<0;1>/*")
}

fn ok(args: &[&str], stdin: &str) -> (String, String) {
    let (code, out, err) = run(args, stdin);
    assert_eq!(code, 0, "{args:?}: {err}");
    (out, err)
}

#[test]
fn a_cosigner_as_internal_key_is_said_by_every_verb() {
    let (a, b, c) = (key(0), key(1), key(2));
    let wallets = [
        (format!("tr({a},multi_a(2,{b},{c}))"), true),
        (format!("tr({a},sortedmulti_a(2,{b},{c}))"), true),
        (
            format!("tr({a},thresh(2,pk({b}),s:pk({c}),sln:older(144)))"),
            true,
        ),
        // The one key and its heir: no threshold to pass by.
        (format!("tr({a},and_v(v:pk({b}),older(144)))"), false),
        (format!("tr({a})"), false),
        (format!("tr({NOBODY},multi_a(2,{a},{b}))"), false),
        (format!("wsh(multi(2,{a},{b}))"), false),
    ];
    let net = ["--network", "signet"];
    for (descriptor, said) in &wallets {
        let check = |verb: &str, err: &str| {
            let times = usize::from(*said);
            assert_eq!(
                err.matches(ALONE).count(),
                times,
                "{verb} {descriptor}: {err}"
            );
            if *said {
                assert!(
                    err.contains("[73c5da0a/48'/1'/0'/2'] is the taproot"),
                    "{verb}: {err}"
                );
            }
        };
        let given = ["--descriptor", descriptor.as_str()];
        let (cards, err) = ok(&[&["bundle"], &net[..], &given].concat(), "");
        check("bundle", &err);
        let format = ["--format", "descriptor"];
        let (_, err) = ok(
            &[&["export-wallet"], &net[..], &format, &given].concat(),
            "",
        );
        check("export-wallet", &err);
        let blob = ["--blob", "-", "--json"];
        if !descriptor.contains(NOBODY) {
            let read = [&["import-wallet"], &net[..], &format, &blob].concat();
            let (file, err) = ok(&read, descriptor);
            check("import-wallet", &err);
            let read = [&["bundle"], &net[..], &["--import-json", "-"]].concat();
            let (_, err) = ok(&read, &file);
            check("bundle --import-json", &err);
        }
        // `restore` has its own word, now beside --json too.
        if *said {
            let mut args = vec!["restore", "--network", "signet", "--json"];
            for card in cards.lines().filter(|l| l.starts_with("md1")) {
                args.extend(["--md1", card]);
            }
            let (out, err) = ok(&args, "");
            serde_json::from_str::<serde_json::Value>(&out).unwrap();
            assert!(
                err.contains("is the internal key: it can spend alone"),
                "{err}"
            );
        }
    }
    // The way out as printed: the key it names in the place of the cosigner's.
    let export = |descriptor: &str| {
        let args = [
            "export-wallet",
            "--network",
            "signet",
            "--format",
            "descriptor",
        ];
        ok(&[&args[..], &["--descriptor", descriptor]].concat(), "")
    };
    let err = export(&wallets[0].0).1;
    let named = err.split_once("holds in its place: ").unwrap().1;
    let named = named.split_once(".\n").unwrap().0;
    let (_, err) = export(&wallets[0].0.replacen(&a, named, 1));
    assert!(!err.contains(ALONE), "{err}");
}

#[test]
fn a_coldcard_file_with_another_first_address_is_refused() {
    const XPUB: &str = "tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M";
    let args = [
        "export-wallet",
        "--network",
        "signet",
        "--format",
        "coldcard",
        "--scheme",
        "bip84",
    ];
    let slot = format!("@0.xpub={XPUB}");
    let (file, _) = ok(
        &[
            &args[..],
            &["--slot", &slot, "--slot", "@0.fingerprint=73c5da0a"],
        ]
        .concat(),
        "",
    );
    let file: serde_json::Value = serde_json::from_str(&file).unwrap();
    let right = file["bip84"]["first"].as_str().unwrap().to_string();
    assert!(right.starts_with("tb1q"), "{right}");
    let import = |first: serde_json::Value, network: &str| {
        let mut file = file.clone();
        file["bip84"]["first"] = first;
        let args = [
            "import-wallet",
            "--format",
            "coldcard",
            "--blob",
            "-",
            "--json",
            "--network",
        ];
        run(&[&args[..], &[network]].concat(), &file.to_string())
    };
    // The same address, also in capitals and on each test network.
    for network in ["signet", "testnet", "regtest"] {
        for first in [right.clone(), right.to_uppercase()] {
            let (code, _, err) = import(first.into(), network);
            assert_eq!(code, 0, "{network}: {err}");
        }
    }
    // The address of another key, of another script, of another network, no address.
    for wrong in [
        "tb1qw508d6qejxtdg4y5r3zarvary0c5xw7kxpjzsx",
        "mipcBbFg9gMiCh81Kj8tqqdgoZub1ZJRfn",
        "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
        "none",
    ] {
        let (code, out, err) = import(wrong.into(), "signet");
        assert_eq!((code, out.as_str()), (2, ""), "{wrong}: {err}");
        assert!(
            err.contains(wrong) && err.contains(&right),
            "{wrong}: {err}"
        );
    }
    let (code, out, err) = import(serde_json::Value::Null, "signet");
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
}
