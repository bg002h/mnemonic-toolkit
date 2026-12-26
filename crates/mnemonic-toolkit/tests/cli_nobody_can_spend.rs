//! A wallet whose every path needs a wait in blocks and one in time (an input
//! has one sequence, a transaction one lock time: BIP 68, BIP 65) keeps its
//! coins for ever. No address and no wallet file is made for it; the cards of
//! `bundle` and the JSON of `import-wallet` come with a warning.

const X: &str = "[73c5da0a/48'/1'/0'/2']tpubDFH9dgzveyD8zTbPUFuLrGmCydNvxehyNdUXKJAQN8x4aZ4j6UZqGfnqFrD4NqyaTVGKbvEW54tsvPTK2UoSbCC1PJY8iCNiwTL3RWZEheQ/<0;1>/*";
const Y: &str = "[b8688df1/48'/1'/0'/2']tpubDEfobrrtptRTbKf4gysDhoabneABDTAcdj3Vbn4XwPsLE2pmqpizSPRG6zHsbAMuiSgWmWPsYCLHTKTPpyrGJ5rAoTpKoQNZcxodiPf2tSJ/<0;1>/*";
const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
const NOBODY: &str = "NOBODY can ever spend from this wallet: every path in it asks for something \
                      that can never be met. Coins paid to it are lost";

fn run(args: &[&str], stdin: &str) -> (i32, String, String) {
    let out = assert_cmd::Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .write_stdin(stdin)
        .output()
        .unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (
        out.status.code().unwrap(),
        text(out.stdout),
        text(out.stderr),
    )
}

fn descriptor(shape: &str) -> String {
    shape
        .replace("(X", &format!("({X}"))
        .replace("(Y", &format!("({Y}"))
        .replace("NUMS", NUMS)
}

/// Two relative waits that no one sequence meets, and two absolute ones.
const DEAD: [&str; 8] = [
    "wsh(and_v(v:pk(X),and_v(v:older(256),older(4194305))))",
    "sh(wsh(and_v(v:pk(X),and_v(v:older(256),older(4194305)))))",
    "wsh(and_v(v:pk(X),and_v(v:after(900000),after(2000000000))))",
    "wsh(thresh(4,pk(X),s:pk(Y),sln:older(256),sln:older(4194305)))",
    "wsh(or_i(and_v(v:pk(X),and_v(v:older(256),older(4194305))),and_v(v:pk(Y),and_v(v:after(900000),after(2000000000)))))",
    "wsh(andor(pk(X),and_v(v:older(256),older(4194305)),and_v(v:pk(Y),and_v(v:older(300),older(4194306)))))",
    "tr(NUMS,and_v(v:pk(X),and_v(v:older(256),older(4194305))))",
    "tr(NUMS,{and_v(v:pk(X),and_v(v:older(256),older(4194305))),and_v(v:pk(Y),and_v(v:after(900000),after(2000000000)))})",
];

/// Each has a way to spend, some beside one that has none.
const ALIVE: [&str; 6] = [
    "wsh(and_v(v:pk(X),and_v(v:older(256),after(2000000000))))",
    "wsh(and_v(v:pk(X),and_v(v:older(256),older(300))))",
    "wsh(or_d(pk(X),and_v(v:pk(Y),and_v(v:older(256),older(4194305)))))",
    "wsh(thresh(3,pk(X),s:pk(Y),sln:older(256),sln:older(4194305)))",
    "tr(X,and_v(v:pk(Y),and_v(v:older(256),older(4194305))))",
    "tr(NUMS,{pk(X),and_v(v:pk(Y),and_v(v:older(256),older(4194305)))})",
];

fn md1(shape: &str) -> (Vec<String>, String) {
    let d = descriptor(shape);
    let (code, out, err) = run(&["bundle", "--network", "signet", "--descriptor", &d], "");
    assert_eq!(code, 0, "{shape}: {err}");
    let cards: Vec<String> = out
        .lines()
        .filter(|l| l.starts_with("md1"))
        .map(String::from)
        .collect();
    assert!(!cards.is_empty(), "{shape}: {out}");
    (cards, err)
}

fn restore(cards: &[String]) -> (i32, String, String) {
    let mut args = vec!["restore", "--network", "signet"];
    for c in cards {
        args.extend(["--md1", c]);
    }
    run(&args, "")
}

/// `bundle` makes no card of a taproot leaf that mixes the two kinds of wait.
fn no_taproot_card(d: &str) {
    let (code, out, err) = run(&["bundle", "--network", "signet", "--descriptor", d], "");
    assert_eq!((code, out.as_str()), (2, ""), "{d}: {err}");
}

#[test]
fn no_address_and_no_wallet_file_for_a_wallet_that_nobody_can_spend() {
    let last = DEAD.len() - 2;
    for (i, shape) in DEAD.iter().enumerate() {
        let d = descriptor(shape);
        for format in [
            "bitcoin-core",
            "bitcoin-core-addresses",
            "bsms",
            "bip388",
            "descriptor",
            "green",
        ] {
            let args = [
                "export-wallet",
                "--network",
                "signet",
                "--format",
                format,
                "--descriptor",
                &d,
            ];
            let (code, out, err) = run(&args, "");
            assert_eq!((code, out.as_str()), (8, ""), "{shape} {format}: {err}");
            assert!(
                err.contains(&format!("{NOBODY}, so no wallet file is made.")),
                "{err}"
            );
        }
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
        let (code, envelope, err) = run(&import, &d);
        // import-wallet reads no taproot leaf of this kind at all.
        if i < last {
            assert_eq!(code, 0, "{shape}: {err}");
            assert!(
                err.contains(&format!("WARNING: {NOBODY}.")),
                "{shape}: {err}"
            );
            let args = [
                "export-wallet",
                "--network",
                "signet",
                "--format",
                "bitcoin-core-addresses",
                "--from-import-json",
                "-",
            ];
            let (code, out, err) = run(&args, &envelope);
            assert_eq!((code, out.as_str()), (8, ""), "{shape}: {err}");
            assert!(err.contains(NOBODY), "{shape}: {err}");
        } else {
            assert_eq!((code, envelope.as_str()), (2, ""), "{shape}: {err}");
            no_taproot_card(&d);
            continue;
        }
        let (cards, err) = md1(shape);
        assert!(
            err.contains(&format!("WARNING: {NOBODY}.")),
            "{shape}: {err}"
        );
        assert!(!err.contains("mixed-timelock"), "{shape}: {err}");
        let (code, out, err) = restore(&cards);
        assert_eq!((code, out.as_str()), (8, ""), "{shape}: {err}");
        assert!(err.contains(NOBODY), "{shape}: {err}");
        // The way that the refusal names reads the card.
        assert!(err.contains("`mnemonic inspect --md1 <md1>`"), "{err}");
        let mut args = vec!["inspect"];
        for c in &cards {
            args.extend(["--md1", c]);
        }
        let (code, _, err) = run(&args, "");
        assert_eq!(code, 0, "{shape}: {err}");
    }
}

#[test]
fn a_wallet_with_one_way_to_spend_is_exported_and_restored() {
    for shape in ALIVE {
        let d = descriptor(shape);
        let args = [
            "export-wallet",
            "--network",
            "signet",
            "--format",
            "bitcoin-core-addresses",
            "--descriptor",
            &d,
        ];
        let (code, out, err) = run(&args, "");
        assert_eq!(code, 0, "{shape}: {err}");
        assert!(
            out.contains("addr(tb1") && !err.contains("NOBODY"),
            "{shape}: {err}"
        );
        if shape.starts_with("tr(") {
            no_taproot_card(&d);
            continue;
        }
        let (cards, err) = md1(shape);
        assert!(!err.contains("NOBODY"), "{shape}: {err}");
        assert_eq!(
            err.contains("mixed-timelock"),
            shape.contains("4194305"),
            "{shape}: {err}"
        );
        let (code, out, err) = restore(&cards);
        assert_eq!(code, 0, "{shape}: {err}");
        assert!(out.contains("first recv: tb1"), "{shape}: {out}");
        assert!(!err.contains("NOBODY"), "{shape}: {err}");
    }
}
