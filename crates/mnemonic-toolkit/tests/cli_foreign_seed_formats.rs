//! Seeds and files of other programs that must not be read as another wallet,
//! and advice that must run as printed. Published or made-up test seeds only.

use assert_cmd::Command;

const ZOO: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
const LEGAL: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
fn run(args: &[&str]) -> (String, String, i32) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(args)
        .output()
        .unwrap();
    (
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn seed_xor_combine_does_not_take_a_share_twice() {
    let (zoo, legal) = (format!("phrase={ZOO}"), format!("phrase={LEGAL}"));
    let (stdout, stderr, exit) = run(&[
        "seed-xor", "combine", "--shares", "2", "--share", &zoo, "--share", &zoo,
    ]);
    // The all-zero test phrase does split into two equal shares: warned, as Coldcard does.
    assert_eq!((stdout.trim_end(), exit), (ABANDON, 0), "{stderr}");
    assert!(
        stderr.contains("the shares cancel out to the all-zero phrase"),
        "{stderr}"
    );
    let (stdout, stderr, exit) = run(&[
        "seed-xor", "combine", "--shares", "3", "--share", &zoo, "--share", &legal, "--share",
        &legal,
    ]);
    assert_eq!((stdout.as_str(), exit), ("", 2), "{stderr}");
    assert!(
        stderr.contains("share number 2 and share number 3 are the same phrase"),
        "{stderr}"
    );
}

#[test]
fn slip39_split_of_a_phrase_says_other_wallets_restore_another_wallet() {
    let from = format!("phrase={ABANDON}");
    let split = [
        "slip39",
        "split",
        "--from",
        &from,
        "--group-threshold",
        "1",
        "--group",
        "2,2",
    ];
    let (shares, stderr, exit) = run(&split);
    assert_eq!(exit, 0, "{stderr}");
    assert!(
        stderr.contains("warning: a Trezor opens ANOTHER wallet with these shares"),
        "{stderr}"
    );
    let shares: Vec<&str> = shares.lines().collect();
    let combine = |to: &str| {
        run(&[
            "slip39", "combine", "--share", shares[0], "--share", shares[1], "--to", to,
        ])
    };
    let (phrase, stderr, exit) = combine("phrase");
    assert_eq!((phrase.trim_end(), exit), (ABANDON, 0), "{stderr}");
    assert!(
        stderr.contains("warning: this phrase is right only if")
            && stderr.contains("this phrase then opens ANOTHER wallet"),
        "{stderr}"
    );
    let (_, stderr, exit) = combine("entropy");
    assert_eq!(exit, 0);
    assert!(!stderr.contains("this phrase is right only if"), "{stderr}");
}
