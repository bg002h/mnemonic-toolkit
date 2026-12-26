//! `bundle --descriptor` and `export-wallet --descriptor` say when an
//! `after(...)` is already past: that date holds nobody back.
//! Published test phrases only.

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const LEGAL: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";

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
        let line = "warning: after(800000) is already past, by this computer's clock: it holds \
                    nobody back. Where a spend path has no other wait, its keys can spend from \
                    the first coin on. If it should wait, use a block height that is still ahead.\n";
        assert!(err.contains(line), "{args:?}: {err}");
    }
}

#[test]
fn a_date_that_is_past_is_said_and_one_ahead_is_not() {
    for (network, after, past) in [
        ("mainnet", 1_700_000_000_u32, true),
        ("mainnet", 800_000, true),
        ("mainnet", 2_147_483_000, false),
        ("mainnet", 4_000_000, false),
        ("signet", 1_700_000_000, true),
        // The heights of a test network are not those of the main one.
        ("signet", 800_000, false),
        ("signet", 2_147_483_000, false),
    ] {
        let [a, b] = keys(network);
        let policy = |a: &str, b: &str| {
            format!("wsh(or_d(pk({a}/<0;1>/*),and_v(v:pkh({b}/<0;1>/*),after({after}))))")
        };
        let concrete = policy(&a, &b);
        let slots = policy("@0", "@1");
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
            let want = format!("warning: after({after}) is already past");
            assert_eq!(
                err.matches(&want).count(),
                usize::from(past),
                "{args:?}: {err}"
            );
        }
    }
}
