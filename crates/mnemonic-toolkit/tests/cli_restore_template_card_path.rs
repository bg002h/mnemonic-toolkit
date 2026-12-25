//! `restore --md1 <keyless single-sig template>`: a card that carries a path is
//! restored at THAT path; no flag is accepted and ignored; BIP-49 templates
//! (`sh(wpkh)`) are template shapes like BIP-44/84/86.
//!
//! Golden addresses are md-cli 0.25.0 `md address <card> --from-mk1 <mk1>` over
//! the public test words. Each is also checked here against a derivation done
//! with rust-bitcoin alone (no toolkit and no md code).

use assert_cmd::Command;
use bitcoin::bip32::{DerivationPath, Xpriv, Xpub};
use bitcoin::secp256k1::Secp256k1;
use bitcoin::{Address, CompressedPublicKey, KnownHrp, NetworkKind};
use std::str::FromStr;

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// The card the SeedHammer writes for BIP-49 account 0 on mainnet.
const DEVICE_BIP49_CARD: &str = "md1pu3hssqqyq8d3sssqrqcqqu3k7nkx2qktgv";

struct Row {
    scheme: &'static str,
    net: &'static str,
    account: u32,
    /// Card that carries `m/<purpose>'/<coin>'/<account>'`.
    card: &'static str,
    /// Card that carries no path.
    plain: &'static str,
    addr: &'static str,
}

macro_rules! rows {
    ($(($s:literal, $n:literal, $a:literal, $c:literal, $p:literal, $ad:literal),)*) => {
        &[$(Row { scheme: $s, net: $n, account: $a, card: $c, plain: $p, addr: $ad }),*]
    };
}

const ROWS: &[Row] = rows![
    (
        "bip44",
        "mainnet",
        0,
        "md1pczsqsqqyq8dvsssqrpqqs8d9ddggcul67",
        "md1pqqgqpssfl2l33x0yhyr7",
        "1LqBGSKuX5yYUonjxT5qGfpUsXKYYWeabA"
    ),
    (
        "bip44",
        "mainnet",
        1,
        "md1p3uy6sqqyq8dvs3cqpssqx67x0j4puadsk",
        "md1pqqgqpssfl2l33x0yhyr7",
        "15qucUWKf95Fo58FdCBhUTSAtsm22HHE2Q"
    ),
    (
        "bip44",
        "testnet",
        0,
        "md1pnvddsqqyq8dv3cgqpssqzgu0zcp0fu4eq",
        "md1pqqgqpssfl2l33x0yhyr7",
        "mkpZhYtJu2r87Js3pDiWJDmPte2NRZ8bJV"
    ),
    (
        "bip44",
        "testnet",
        1,
        "md1p36tnsqqyq8dv3cuqqcgqhwcy235ew7npq",
        "md1pqqgqpssfl2l33x0yhyr7",
        "n2VQDkgibQ3S8wPVH25Mea3TcQgVFFQqab"
    ),
    (
        "bip49",
        "mainnet",
        0,
        "md1pu3hssqqyq8d3sssqrqcqqu3k7nkx2qktgv",
        "md1pqqgqpsvqcfxah9lunmga3",
        "37VucYSaXLCAsxYyAPfbSi9eh4iEcbShgf"
    ),
    (
        "bip49",
        "mainnet",
        1,
        "md1p58mvqqqyq8d3s3cqpsvqqlxvt406n4em4y",
        "md1pqqgqpsvqcfxah9lunmga3",
        "35eszW2wmZ4hn7hfG5LGqxw5xCPjZcEJPM"
    ),
    (
        "bip49",
        "testnet",
        0,
        "md1p7fmaqqqyq8d33cgqpsvqqf00tjakwt94nz",
        "md1pqqgqpsvqcfxah9lunmga3",
        "2Mww8dCYPUpKHofjgcXcBCEGmniw9CoaiD2"
    ),
    (
        "bip49",
        "testnet",
        1,
        "md1ps2ujqqqyq8d33cuqqcxqqe5h9q4fwfq53u",
        "md1pqqgqpsvqcfxah9lunmga3",
        "2N3QbAwmmFko9xpTp9hsXiLQ8xSXNhUEoF3"
    ),
    (
        "bip84",
        "mainnet",
        0,
        "md1p7cgtsqqyq802gggqpsqqt8ksezyd38uuh",
        "md1pqqgqpsqw3qj3kpgceney",
        "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu"
    ),
    (
        "bip84",
        "mainnet",
        1,
        "md1ph5m0sqqyq802gguqqcqqdgrly5klffd7z",
        "md1pqqgqpsqw3qj3kpgceney",
        "bc1qku0qh0mc00y8tk0n65x2tqw4trlspak0fnjmfz"
    ),
    (
        "bip84",
        "testnet",
        0,
        "md1p5hguqqqyq802guyqqcqq644f6vd82fd5g",
        "md1pqqgqpsqw3qj3kpgceney",
        "tb1q6rz28mcfaxtmd6v789l9rrlrusdprr9pqcpvkl"
    ),
    (
        "bip84",
        "testnet",
        1,
        "md1pl34csqqyq802guwqqvqqn043ts3tvgjh2",
        "md1pqqgqpsqw3qj3kpgceney",
        "tb1qp7shgcwx3mpzgxjvff0d77vuhchcldzfy60x6s"
    ),
    (
        "bip86",
        "mainnet",
        0,
        "md1pslsdsqqyq80tgggqpsyqwzyvszrql65un",
        "md1pqqgqpsy3xkm3f7hlwgtk",
        "bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr"
    ),
    (
        "bip86",
        "mainnet",
        1,
        "md1pjhrnqqqyq80tgguqqczq556zmkq9prue0",
        "md1pqqgqpsy3xkm3f7hlwgtk",
        "bc1pkq6ayylfpe5hn05550ry25pkakuf72x9qkjc2sl06dfcet8sg25q9y3j3y"
    ),
    (
        "bip86",
        "testnet",
        0,
        "md1p3kacsqqyq80tguyqqczqtkqkjl54h3mlv",
        "md1pqqgqpsy3xkm3f7hlwgtk",
        "tb1p8wpt9v4frpf3tkn0srd97pksgsxc5hs52lafxwru9kgeephvs7rqlqt9zj"
    ),
    (
        "bip86",
        "testnet",
        1,
        "md1pnzhcsqqyq80tguwqqvpqx44ncxv0wekue",
        "md1pqqgqpsy3xkm3f7hlwgtk",
        "tb1p7d86ep54kqwzyke26cz6uux398tmweaf0valsqtc3aukp22wvzsqnyh456"
    ),
];

fn row(scheme: &str, net: &str, account: u32) -> &'static Row {
    ROWS.iter()
        .find(|r| r.scheme == scheme && r.net == net && r.account == account)
        .expect("row")
}

fn path_of(r: &Row) -> String {
    let purpose = &r.scheme[3..];
    let coin = u32::from(r.net != "mainnet");
    format!("m/{purpose}'/{coin}'/{}'", r.account)
}

/// rust-bitcoin only: seed -> account path -> 0/0 -> the type's address.
fn independent_address(r: &Row) -> String {
    let secp = Secp256k1::new();
    let seed = bip39::Mnemonic::parse(PHRASE).unwrap().to_seed("");
    let kind = if r.net == "mainnet" {
        NetworkKind::Main
    } else {
        NetworkKind::Test
    };
    let master = Xpriv::new_master(kind, &seed).unwrap();
    let account = master
        .derive_priv(&secp, &DerivationPath::from_str(&path_of(r)).unwrap())
        .unwrap();
    let leaf = Xpub::from_priv(&secp, &account)
        .derive_pub(&secp, &DerivationPath::from_str("m/0/0").unwrap())
        .unwrap();
    let key = CompressedPublicKey(leaf.public_key);
    let hrp = if kind == NetworkKind::Main {
        KnownHrp::Mainnet
    } else {
        KnownHrp::Testnets
    };
    match r.scheme {
        "bip44" => Address::p2pkh(key, kind).to_string(),
        "bip49" => Address::p2shwpkh(&key, kind).to_string(),
        "bip84" => Address::p2wpkh(&key, hrp).to_string(),
        _ => Address::p2tr(&secp, leaf.public_key.x_only_public_key().0, None, hrp).to_string(),
    }
}

fn mnemonic() -> Command {
    let mut c = Command::cargo_bin("mnemonic").expect("mnemonic binary builds");
    c.arg("--allow-argv-secret");
    c
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str]) -> Out {
    let o = mnemonic().args(args).output().unwrap();
    Out {
        code: o.status.code().unwrap(),
        stdout: String::from_utf8(o.stdout).unwrap(),
        stderr: String::from_utf8(o.stderr).unwrap(),
    }
}

/// `restore --md1 <card> --from phrase=… --network <net> <extra>`.
fn restore(card: &str, net: &str, extra: &[&str]) -> Out {
    let from = format!("phrase={PHRASE}");
    let mut args = vec!["restore", "--md1", card, "--from", &from, "--network", net];
    args.extend_from_slice(extra);
    run(&args)
}

fn first_recv(o: &Out) -> &str {
    o.stdout
        .lines()
        .find_map(|l| l.trim().strip_prefix("first recv: "))
        .unwrap_or_else(|| panic!("no address (exit {}): {}", o.code, o.stderr))
}

fn lines_of<'a>(s: &'a str, prefix: &str) -> Vec<&'a str> {
    s.lines()
        .map(str::trim)
        .filter(|l| l.starts_with(prefix))
        .collect()
}

struct Bundled {
    md1: Vec<String>,
    mk1: Vec<String>,
    stderr: String,
}

fn bundle(scheme: &str, net: &str, account: u32, form: &str) -> Bundled {
    let account = account.to_string();
    let slot = format!("@0.phrase={PHRASE}");
    let o = run(&[
        "bundle",
        "--scheme",
        scheme,
        "--network",
        net,
        "--account",
        &account,
        "--md1-form",
        form,
        "--group-size",
        "0",
        "--no-engraving-card",
        "--slot",
        &slot,
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let pick = |p: &str| {
        lines_of(&o.stdout, p)
            .iter()
            .map(|s| s.to_string())
            .collect()
    };
    Bundled {
        md1: pick("md1"),
        mk1: pick("mk1"),
        stderr: o.stderr,
    }
}

#[test]
fn golden_rows_agree_with_an_independent_derivation() {
    for r in ROWS {
        assert_eq!(
            independent_address(r),
            r.addr,
            "{} {} {}",
            r.scheme,
            r.net,
            r.account
        );
    }
}

#[test]
fn card_path_is_restored_for_every_type_account_and_network() {
    let mut bad = Vec::new();
    for r in ROWS {
        let o = restore(r.card, r.net, &[]);
        let want = format!("path: {} (from the card)", path_of(r));
        let key = format!("[73c5da0a/{}]", &path_of(r)[2..]);
        if o.code != 0
            || first_recv(&o) != r.addr
            || lines_of(&o.stdout, "path: ") != [want.as_str()]
            || !o.stdout.contains(&key)
        {
            bad.push(format!(
                "{} {} {}: exit {} {} {}",
                r.scheme, r.net, r.account, o.code, o.stdout, o.stderr
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn pathless_card_restores_as_before() {
    for r in ROWS {
        let account = r.account.to_string();
        let path = path_of(r);
        for extra in [["--account", &account], ["--origin", &path]] {
            let o = restore(r.plain, r.net, &extra);
            assert_eq!(o.code, 0, "{} {extra:?}: {}", r.scheme, o.stderr);
            assert_eq!(first_recv(&o), r.addr, "{} {extra:?}", r.scheme);
            assert!(!o.stdout.contains("from the card"), "{}", o.stdout);
        }
        if r.account == 0 {
            let o = restore(r.plain, r.net, &[]);
            assert_eq!(first_recv(&o), r.addr, "{} default", r.scheme);
        }
    }
}

#[test]
fn flags_that_name_the_card_path_are_accepted() {
    for r in ROWS {
        let account = r.account.to_string();
        let path = path_of(r);
        let twice = format!("{account},{account}");
        for extra in [
            vec!["--account", &account],
            vec!["--account", &twice],
            vec!["--origin", &path],
            vec!["--origin", &path, "--account", &account],
        ] {
            let o = restore(r.card, r.net, &extra);
            assert_eq!(o.code, 0, "{} {extra:?}: {}", r.scheme, o.stderr);
            assert_eq!(first_recv(&o), r.addr, "{} {extra:?}", r.scheme);
        }
    }
}

fn assert_refused(o: &Out, code: i32, text: &str) {
    assert_eq!(o.code, code, "stdout: {}\nstderr: {}", o.stdout, o.stderr);
    assert_eq!(o.stdout, "", "a refusal prints no wallet");
    assert!(o.stderr.contains(text), "want `{text}` in: {}", o.stderr);
}

fn mix(card: &str, flag: &str, typed: &str) -> String {
    format!(
        "--md1 carries the path {card}, and {flag} names {typed}. Restore does not mix them: \
         drop {flag} to restore the card's path, or check that this is the right card."
    )
}

#[test]
fn account_that_contradicts_the_card_path_is_refused() {
    for r in ROWS {
        let other = 1 - r.account;
        let typed = path_of(row(r.scheme, r.net, other));
        for value in [other.to_string(), format!("{},{other}", r.account)] {
            let o = restore(r.card, r.net, &["--account", &value]);
            assert_refused(&o, 2, &mix(&path_of(r), "--account", &typed));
        }
    }
}

#[test]
fn origin_that_contradicts_the_card_path_is_refused() {
    for r in ROWS {
        let typed = path_of(row(r.scheme, r.net, 1 - r.account));
        let o = restore(r.card, r.net, &["--origin", &typed]);
        assert_refused(&o, 2, &mix(&path_of(r), "--origin", &typed));
    }
}

#[test]
fn pathless_card_origin_and_a_contradicting_account_are_refused() {
    let r = row("bip84", "mainnet", 0);
    let o = restore(
        r.plain,
        "mainnet",
        &["--origin", "m/84'/0'/0'", "--account", "1"],
    );
    assert_refused(
        &o,
        64,
        "--origin gives the whole path, account included; drop --account or drop --origin.",
    );
}

#[test]
fn card_coin_type_against_the_network_is_refused() {
    for r in ROWS.iter().filter(|r| r.account == 1) {
        let other = if r.net == "mainnet" {
            "testnet"
        } else {
            "mainnet"
        };
        let o = restore(r.card, other, &[]);
        assert_refused(&o, 8, "key @0's path");
    }
    // No --network at all: the run is mainnet.
    let r = row("bip49", "testnet", 0);
    let from = format!("phrase={PHRASE}");
    let o = run(&["restore", "--md1", r.card, "--from", &from]);
    assert_refused(&o, 8, "no --network given");
    let o = restore(r.card, "mainnet", &["--allow-coin-type-mismatch"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.contains("[73c5da0a/49'/1'/0']"), "{}", o.stdout);
}

#[test]
fn expect_wallet_id_right_and_wrong() {
    for r in ROWS {
        let stderr = bundle(r.scheme, r.net, r.account, "template").stderr;
        let id = stderr
            .lines()
            .find_map(|l| l.split("wallet-id (prefix):").nth(1))
            .and_then(|l| l.split_whitespace().next())
            .unwrap_or_else(|| panic!("{} no wallet-id: {stderr}", r.scheme))
            .to_string();
        let o = restore(r.card, r.net, &["--expect-wallet-id", &id]);
        assert_eq!(o.code, 0, "{}: {}", r.scheme, o.stderr);
        assert_eq!(first_recv(&o), r.addr);
        assert!(o.stderr.contains("wallet-id verified"), "{}", o.stderr);
        let account = r.account.to_string();
        let o = restore(
            r.plain,
            r.net,
            &["--account", &account, "--expect-wallet-id", &id],
        );
        assert_eq!(o.code, 0, "{} pathless: {}", r.scheme, o.stderr);
        let o = restore(r.card, r.net, &["--expect-wallet-id", "00000000"]);
        assert_refused(&o, 1, "WALLET-ID MISMATCH");
    }
}

#[test]
fn json_carries_the_path_and_its_source() {
    for r in ROWS {
        let account = r.account.to_string();
        let path = path_of(r);
        let default_path = path_of(row(r.scheme, r.net, 0));
        let cases: [(&str, Vec<&str>, &str, &str); 4] = [
            (r.card, vec![], &path, "card"),
            (r.plain, vec!["--origin", &path], &path, "--origin"),
            (r.plain, vec!["--account", &account], &path, "--account"),
            (r.plain, vec![], &default_path, "default"),
        ];
        for (card, mut extra, want_path, source) in cases {
            extra.push("--json");
            let o = restore(card, r.net, &extra);
            assert_eq!(o.code, 0, "{}", o.stderr);
            let v: serde_json::Value = serde_json::from_str(&o.stdout).unwrap();
            let w = &v["wallets"][0];
            assert_eq!(w["origin"], want_path[2..], "{} {extra:?}: {v}", r.scheme);
            assert_eq!(w["origin_source"], source, "{} {extra:?}: {v}", r.scheme);
        }
    }
}

#[test]
fn scheme_must_match_the_card() {
    let schemes = ["bip44", "bip49", "bip84", "bip86"];
    for r in ROWS.iter().filter(|r| r.net == "mainnet" && r.account == 1) {
        for card in [r.card, r.plain] {
            for s in schemes {
                let o = restore(card, r.net, &["--scheme", s]);
                if s == r.scheme {
                    assert_eq!(o.code, 0, "{}", o.stderr);
                } else {
                    assert_refused(
                        &o,
                        2,
                        &format!(
                            "--md1 is a {} template, and --scheme names {s}. Restore does not mix \
                             them: drop --scheme to restore the card's type, or check that this is \
                             the right card.",
                            r.scheme
                        ),
                    );
                }
            }
        }
    }
}

#[test]
fn cosigner_must_be_the_restored_key() {
    for r in ROWS.iter().filter(|r| r.account == 1) {
        let right = bundle(r.scheme, r.net, 1, "template").mk1;
        let wrong = bundle(r.scheme, r.net, 0, "template").mk1;
        let xpub = mk_codec::decode(&right.iter().map(String::as_str).collect::<Vec<_>>())
            .unwrap()
            .xpub
            .to_string();
        let at0 = |v: &[String]| -> Vec<String> {
            v.iter()
                .flat_map(|c| ["--cosigner".to_string(), format!("@0={c}")])
                .collect()
        };
        let bare: Vec<String> = right
            .iter()
            .flat_map(|c| ["--cosigner".to_string(), c.clone()])
            .collect();
        for extra in [at0(&right), bare, at0(std::slice::from_ref(&xpub))] {
            let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
            let o = restore(r.card, r.net, &extra);
            assert_eq!(o.code, 0, "{} {extra:?}: {}", r.scheme, o.stderr);
            assert_eq!(first_recv(&o), r.addr);
        }
        let wrong = at0(&wrong);
        let mut extra: Vec<&str> = wrong.iter().map(String::as_str).collect();
        let o = restore(r.card, r.net, &extra);
        assert_refused(&o, 1, "cosigner-key mismatch at slot @0");
        extra.push("--allow-mismatch");
        let o = restore(r.card, r.net, &extra);
        assert_eq!(o.code, 0, "{}", o.stderr);
        assert!(o.stderr.contains("MISMATCH (overridden)"), "{}", o.stderr);
        let at1 = format!("@1={xpub}");
        let o = restore(r.card, r.net, &["--cosigner", &at1]);
        assert_refused(&o, 2, "--cosigner @1: this card has one key, @0");
    }
}

#[test]
fn flags_that_do_not_apply_are_refused() {
    let r = row("bip49", "mainnet", 0);
    for (flag, value) in [
        ("--own-account-max", Some("3")),
        ("--search-cosigner-subset", None),
        ("--recalibrate-threads", None),
        ("--search-addr-min", Some("0")),
        ("--search-addr-max", Some("20")),
        ("--search-chain", Some("receive")),
        ("--allow-search-time", Some("2h")),
    ] {
        let mut extra = vec![flag];
        extra.extend(value);
        for card in [r.card, r.plain] {
            let o = restore(card, "mainnet", &extra);
            assert_refused(
                &o,
                64,
                &format!(
                    "{flag} does not apply to a single-sig template md1: this restore has one key \
                     and runs no search; drop {flag}."
                ),
            );
        }
    }
    let o = restore(r.card, "mainnet", &["--search-address", r.addr]);
    assert_refused(
        &o,
        64,
        "--search-address requires a keyless multisig template md1",
    );
    let o = restore(r.card, "mainnet", &["--format", "descriptor"]);
    assert_refused(&o, 2, "--scheme <bip44|bip49|bip84|bip86>");
    let o = restore(r.plain, "mainnet", &["--account", "0,1"]);
    assert_refused(
        &o,
        64,
        "--account takes one account here: a single-sig template restores one account. Run \
         restore once per account.",
    );
    let entropy = "entropy=00000000000000000000000000000000";
    let o = run(&[
        "restore",
        "--md1",
        r.card,
        "--from",
        entropy,
        "--language",
        "french",
    ]);
    assert_refused(
        &o,
        64,
        "mnemonic convert --from entropy=- --to phrase --language french; then use \
         --from phrase=- --language french. Otherwise drop --language.",
    );
}

#[test]
fn key_card_without_a_seed_names_md_address() {
    for r in ROWS.iter().filter(|r| r.account == 1) {
        let mk1 = bundle(r.scheme, r.net, 1, "template").mk1;
        let mut args = vec!["restore", "--md1", r.card, "--network", r.net];
        let values: Vec<String> = mk1.iter().map(|c| format!("@0={c}")).collect();
        for v in &values {
            args.extend(["--cosigner", v]);
        }
        let o = run(&args);
        assert_refused(&o, 2, "requires --from <seed>");
        let mut want = format!("md address {} --from-mk1 {}", r.card, mk1.join(" "));
        if r.net != "mainnet" {
            want.push_str(&format!(" --network {}", r.net));
        }
        let printed = o
            .stderr
            .lines()
            .find_map(|l| l.find("md address ").map(|i| l[i..].to_string()))
            .unwrap_or_else(|| panic!("no command printed: {}", o.stderr));
        assert_eq!(printed, want);
        let grouped: Vec<_> = mk1
            .iter()
            .map(|c| format!("@0={} {}", &c[..8], &c[8..]))
            .collect();
        let mut inputs = vec!["restore", "--md1", r.card, "--network", r.net];
        for v in &grouped {
            inputs.extend(["--cosigner", v]);
        }
        assert_refused(&run(&inputs), 2, &want);
        // Run what was printed (MD_BIN: md-cli is not built in this workspace).
        let Ok(md) = std::env::var("MD_BIN") else {
            eprintln!("SKIP running the printed command: MD_BIN unset");
            continue;
        };
        let out = std::process::Command::new(md)
            .args(printed.split_whitespace().skip(1))
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            r.addr,
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    // With no key card the command keeps the placeholder.
    let r = row("bip49", "mainnet", 0);
    let o = run(&["restore", "--md1", r.card]);
    assert_refused(&o, 2, &format!("md address {} --from-mk1 <mk1>", r.card));
}

#[test]
fn bundle_bip49_template_writes_the_card_with_its_path() {
    assert_eq!(
        bundle("bip49", "mainnet", 0, "template").md1,
        [DEVICE_BIP49_CARD]
    );
    for r in ROWS.iter().filter(|r| r.scheme == "bip49") {
        let b = bundle("bip49", r.net, r.account, "template");
        assert_eq!(b.md1, [r.card], "{} {}", r.net, r.account);
        let recipe = format!("--network {} --account {}", r.net, r.account);
        assert!(b.stderr.contains(&recipe), "{}", b.stderr);
    }
}

/// Account 0 on mainnet is the standard path: the card master writes, with no
/// path. Another account or a test network keeps its path.
#[test]
fn bundle_template_cards_of_the_other_types_keep_only_a_non_standard_path() {
    for (scheme, standard) in [
        ("bip44", "md1pacdqsqqyqpqqxzqg8ss909wsafx7"),
        ("bip84", "md1p65tgsqqyqpqqxqq53gxhz8hrtxe5"),
        ("bip86", "md1pcdqaqqqyqpqqxqstu53thaa6mh9a"),
    ] {
        assert_eq!(bundle(scheme, "mainnet", 0, "template").md1, [standard]);
        for (net, account) in [("mainnet", 1), ("testnet", 0), ("testnet", 1)] {
            let want = row(scheme, net, account).card;
            assert_eq!(
                bundle(scheme, net, account, "template").md1,
                [want],
                "{scheme} {net} {account}"
            );
        }
    }
}

#[test]
fn verify_bundle_accepts_bip49_template_cards() {
    for account in [0u32, 1] {
        let b = bundle("bip49", "mainnet", account, "template");
        let r = row("bip49", "mainnet", account);
        for md1 in [r.card, r.plain] {
            let slot = format!("@0.phrase={PHRASE}");
            let account = account.to_string();
            let mut args = vec![
                "verify-bundle",
                "--network",
                "mainnet",
                "--md1",
                md1,
                "--slot",
                &slot,
                "--account",
                &account,
            ];
            for c in &b.mk1 {
                args.extend(["--mk1", c]);
            }
            let o = run(&args);
            assert_eq!(o.code, 0, "{md1}: {} {}", o.stdout, o.stderr);
        }
    }
    // A card at account 1 checked with the account-0 key card does not pass.
    let b = bundle("bip49", "mainnet", 0, "template");
    let slot = format!("@0.phrase={PHRASE}");
    let card = row("bip49", "mainnet", 1).card;
    let mut args = vec![
        "verify-bundle",
        "--network",
        "mainnet",
        "--md1",
        card,
        "--slot",
        &slot,
    ];
    for c in &b.mk1 {
        args.extend(["--mk1", c]);
    }
    let o = run(&args);
    assert_eq!(o.code, 1, "{} {}", o.stdout, o.stderr);
    assert!(o.stdout.contains("mismatch"), "{}", o.stdout);
}

/// A single-key script restore cannot complete is named, and nothing calls it
/// multisig.
#[test]
fn unsupported_single_key_script_is_named() {
    let card = "md1pea8jsqqyq802gggqpsg5q4uj85r53yu404";
    for extra in [vec![], vec!["--account", "0"]] {
        let o = restore(card, "mainnet", &extra);
        assert_refused(&o, 2, "--md1 is a keyless template of wsh(pk(@0/<0;1>/*))");
        assert!(!o.stderr.contains("multisig"), "{}", o.stderr);
    }
    let slot = format!("@0.phrase={PHRASE}");
    let o = run(&[
        "bundle",
        "--network",
        "mainnet",
        "--descriptor",
        "wsh(pk(@0/<0;1>/*))",
        "--md1-form",
        "template",
        "--slot",
        &slot,
        "--slot",
        "@0.path=m/84'/0'/0'",
    ]);
    assert_eq!(o.code, 2, "{}", o.stderr);
    assert!(
        o.stderr
            .contains("--md1-form=template cannot template wsh(pk(@0/<0;1>/*))"),
        "{}",
        o.stderr
    );
    assert!(!o.stderr.contains("multisig"), "{}", o.stderr);
}

#[test]
fn reject_dropped_verify_account() {
    let r = row("bip84", "mainnet", 0);
    let slot = format!("@0.phrase={PHRASE}");
    let b = bundle("bip84", "mainnet", 0, "template");
    let mut a = vec![
        "verify-bundle",
        "--network",
        "mainnet",
        "--md1",
        r.plain,
        "--slot",
        &slot,
        "--origin",
        "m/84'/0'/0'",
        "--account",
        "1",
    ];
    for c in &b.mk1 {
        a.extend(["--mk1", c]);
    }
    assert_refused(&run(&a), 64, "--account");
    let i = a.iter().position(|flag| *flag == "--account").unwrap();
    a[i + 1] = "0";
    let control = run(&a);
    assert_eq!(control.code, 0, "{}", control.stderr);
}
