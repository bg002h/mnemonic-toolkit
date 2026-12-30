//! The `restore with:` line that `bundle --md1-form template` prints, taken
//! apart, filled in and run: it opens the wallet that was bundled, also when the
//! seed has a passphrase.
//!
//! The oracle for the first address is rust-bitcoin and rust-miniscript from the
//! words, the passphrase and the BIP path. With `MD_BIN` set, the random wallets
//! are compared with `md address` too.
//!
//! The seed of the random wallets is fixed: case `i` is the same wallet in every
//! run. `RESTORE_LINE_CASES=1000` runs more of them.

use assert_cmd::Command;
use bitcoin::bip32::{DerivationPath, Xpriv, Xpub};
use bitcoin::Network;
use miniscript::{Descriptor, DescriptorPublicKey};
use std::str::FromStr;
use std::sync::atomic::{AtomicUsize, Ordering};

const SEED: u64 = 0x1230_2026;
const CASES: usize = 100;
const PHRASES: [&str; 5] = [
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
    "legal winner thank year wave sausage worth useful legal winner thank yellow",
    "letter advice cage absurd amount doctor acoustic avoid letter advice cage above",
    "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong",
    "test test test test test test test test test test test junk",
];
const VAR_LINE: &str = "VAR is the environment variable that holds the passphrase. \
                        Without the passphrase this is another wallet.";

/// splitmix64.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// `0..n`.
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// How a slot is given to `bundle`.
#[derive(Clone, Copy, PartialEq)]
enum Given {
    Phrase,
    Entropy,
    Xpub,
}

struct Wallet {
    template: &'static str,
    threshold: usize,
    /// (phrase number, how it is given), in the typed order.
    slots: Vec<(usize, Given)>,
    account: u32,
    network: Network,
    passphrase: String,
    /// The passphrase goes to `bundle` on stdin, else in a variable.
    on_stdin: bool,
    /// Multisig keys at BIP-48 paths, else at BIP-87 paths.
    bip48: bool,
}

impl Wallet {
    fn multisig(&self) -> bool {
        self.template.contains("multi")
    }

    /// The BIP path of the account: BIP-44, 49, 84, 86, 48 or 87.
    fn path(&self) -> String {
        let account = self.account;
        match self.template {
            "bip44" => format!("m/44'/1'/{account}'"),
            "bip49" => format!("m/49'/1'/{account}'"),
            "bip84" => format!("m/84'/1'/{account}'"),
            "bip86" => format!("m/86'/1'/{account}'"),
            _ if !self.bip48 => format!("m/87'/1'/{account}'"),
            t if t.starts_with("sh-wsh") => format!("m/48'/1'/{account}'/1'"),
            _ => format!("m/48'/1'/{account}'/2'"),
        }
    }

    /// The master fingerprint and the account xpub of a slot.
    fn key(&self, slot: usize) -> (String, Xpub) {
        let secp = bitcoin::secp256k1::Secp256k1::new();
        let words = bip39::Mnemonic::parse(PHRASES[self.slots[slot].0]).unwrap();
        let master = Xpriv::new_master(Network::Testnet, &words.to_seed(&self.passphrase)).unwrap();
        let path = DerivationPath::from_str(&self.path()).unwrap();
        let child = master.derive_priv(&secp, &path).unwrap();
        (
            master.fingerprint(&secp).to_string(),
            Xpub::from_priv(&secp, &child),
        )
    }

    /// The wallet as a descriptor: `keys(i)` is what stands for slot `i`.
    fn script(&self, keys: impl Fn(usize) -> String) -> String {
        let all: Vec<String> = (0..self.slots.len()).map(&keys).collect();
        let (one, all, k) = (&all[0], all.join(","), self.threshold);
        match self.template {
            "bip44" => format!("pkh({one})"),
            "bip49" => format!("sh(wpkh({one}))"),
            "bip84" => format!("wpkh({one})"),
            "bip86" => format!("tr({one})"),
            "wsh-multi" => format!("wsh(multi({k},{all}))"),
            "wsh-sortedmulti" => format!("wsh(sortedmulti({k},{all}))"),
            "sh-wsh-multi" => format!("sh(wsh(multi({k},{all})))"),
            "sh-wsh-sortedmulti" => format!("sh(wsh(sortedmulti({k},{all})))"),
            other => panic!("{other}"),
        }
    }

    fn first_address(&self) -> String {
        let text = self.script(|i| {
            let (fingerprint, xpub) = self.key(i);
            format!("[{fingerprint}/{}]{xpub}/0/*", &self.path()[2..])
        });
        Descriptor::<DescriptorPublicKey>::from_str(&text)
            .unwrap()
            .derive_at_index(0)
            .unwrap()
            .address(self.network)
            .unwrap()
            .to_string()
    }

    fn network_name(&self) -> &'static str {
        match self.network {
            Network::Regtest => "regtest",
            _ => "signet",
        }
    }

    /// The first address that `md address` gives.
    fn md_first_address(&self, md: &str) -> String {
        let template = self.script(|i| format!("@{i}/<0;1>/*"));
        let mut command = std::process::Command::new(md);
        command.args(["address", "--network", self.network_name()]);
        command.args(["--template", &template]);
        for i in 0..self.slots.len() {
            let (fingerprint, xpub) = self.key(i);
            let key = format!("@{i}=[{fingerprint}/{}]{xpub}", &self.path()[2..]);
            command.args(["--key", &key]);
        }
        let out = command.output().unwrap();
        assert!(
            out.status.success(),
            "md address {template}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    fn bundle(&self) -> Done {
        let mut args: Vec<String> = [
            "bundle",
            "--group-size",
            "0",
            "--md1-form",
            "template",
            "--network",
            self.network_name(),
            "--template",
            self.template,
        ]
        .map(String::from)
        .to_vec();
        if self.multisig() {
            args.extend(["--threshold".into(), self.threshold.to_string()]);
            let family = if self.bip48 { "bip48" } else { "bip87" };
            args.extend(["--multisig-path-family".into(), family.into()]);
        }
        let mut entropy = Vec::new();
        args.extend(["--account".into(), self.account.to_string()]);
        for (i, (phrase, given)) in self.slots.iter().enumerate() {
            let mut slot = |subkey: &str, value: String| {
                args.extend(["--slot".into(), format!("@{i}.{subkey}={value}")]);
            };
            match given {
                Given::Phrase => slot("phrase", format!("@env:PHRASE{phrase}")),
                Given::Entropy => {
                    let words = bip39::Mnemonic::parse(PHRASES[*phrase]).unwrap();
                    entropy.push((format!("ENTROPY{i}"), hex::encode(words.to_entropy())));
                    slot("entropy", format!("@env:ENTROPY{i}"));
                }
                Given::Xpub => {
                    let (fingerprint, xpub) = self.key(i);
                    slot("xpub", xpub.to_string());
                    slot("fingerprint", fingerprint);
                    slot("path", self.path());
                }
            }
        }
        let mut stdin = String::new();
        if !self.passphrase.is_empty() {
            if self.on_stdin {
                args.push("--passphrase-stdin".into());
                stdin = format!("{}\n", self.passphrase);
            } else {
                args.extend(["--passphrase".into(), "@env:PP".into()]);
            }
        }
        let mut env = vec![("PP", self.passphrase.as_str())];
        env.extend(entropy.iter().map(|(n, v)| (n.as_str(), v.as_str())));
        let done = mnemonic(&args, &stdin, &env);
        assert_eq!(done.code, Some(0), "{args:?}\n{}", done.stderr);
        done
    }
}

struct Done {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn mnemonic(args: &[String], stdin: &str, env: &[(&str, &str)]) -> Done {
    static HOME: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    let home = HOME.get_or_init(|| tempfile::tempdir().unwrap()).path();
    let mut command = Command::cargo_bin("mnemonic").unwrap();
    command.args(args).write_stdin(stdin);
    for (i, phrase) in PHRASES.iter().enumerate() {
        command.env(format!("PHRASE{i}"), phrase);
    }
    for (name, value) in env {
        command.env(name, value);
    }
    let out = command
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home)
        .env("XDG_DATA_HOME", home)
        .env("HISTFILE", home.join("history"))
        .output()
        .unwrap();
    Done {
        code: out.status.code(),
        stdout: String::from_utf8(out.stdout).unwrap(),
        stderr: String::from_utf8(out.stderr).unwrap(),
    }
}

/// The lines under the heading that starts with `head`, up to the empty line.
fn section(stdout: &str, head: &str) -> Vec<String> {
    stdout
        .lines()
        .skip_while(|l| !l.starts_with(head))
        .skip(1)
        .take_while(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

fn restore_line(stderr: &str) -> &str {
    stderr
        .lines()
        .find_map(|l| l.trim().strip_prefix("restore with: "))
        .unwrap_or_else(|| panic!("no `restore with:` line:\n{stderr}"))
}

/// The number that the lines around the recipe tell to put for `mk1[card]`.
fn told_number(stderr: &str, card: usize) -> usize {
    if stderr.contains("Replace N with that key's original slot number.") {
        return card;
    }
    let (_, rest) = stderr.split_once(&format!("mk1[{card}] is @")).unwrap();
    rest[..1].parse().unwrap()
}

/// The printed line filled in, for the holder of slot 0: `<template>` with the
/// md1 strings, `@N=<mk1>` with the other keys' cards, `VAR` with the name of a
/// variable, the id in brackets kept or left out.
fn filled(made: &Done, wallet: &Wallet, with_id: bool) -> Vec<String> {
    let mut args = Vec::new();
    let line = restore_line(&made.stderr);
    let (line, id) = line.split_once(" [").unwrap();
    let id = id.strip_suffix(']').unwrap();
    let mut words = line.split_whitespace();
    while let Some(word) = words.next() {
        match word {
            "--md1" => {
                assert_eq!(words.next(), Some("<template>"), "{line}");
                for chunk in section(&made.stdout, "# md1") {
                    args.extend(["--md1".into(), chunk]);
                }
            }
            "--cosigner" => {
                assert_eq!(words.next(), Some("@N=<mk1>"), "{line}");
                for card in 1..wallet.slots.len() {
                    let at = told_number(&made.stderr, card);
                    for chunk in section(&made.stdout, &format!("# mk1[{card}]")) {
                        args.extend(["--cosigner".into(), format!("@{at}={chunk}")]);
                    }
                }
            }
            _ => args.push(word.into()),
        }
    }
    if with_id {
        args.extend(id.split_whitespace().map(String::from));
    }
    args
}

/// Run the printed line, with and without the id: both show the wallet's first
/// address. The line names a passphrase exactly when one was used.
fn the_line_opens(wallet: &Wallet) -> String {
    let made = wallet.bundle();
    let line = restore_line(&made.stderr);
    let used = !wallet.passphrase.is_empty();
    assert_eq!(line.contains(" --passphrase @env:VAR "), used, "{line}");
    assert_eq!(line.contains("--passphrase"), used, "{line}");
    assert_eq!(made.stderr.contains(VAR_LINE), used, "{}", made.stderr);
    let expected = wallet.first_address();
    for with_id in [true, false] {
        let args = filled(&made, wallet, with_id);
        let done = mnemonic(
            &args,
            PHRASES[wallet.slots[0].0],
            &[("VAR", &wallet.passphrase)],
        );
        assert_eq!(done.code, Some(0), "{args:?}\n{}", done.stderr);
        let shown = done
            .stdout
            .split_whitespace()
            .find(|w| w.parse::<bitcoin::Address<_>>().is_ok());
        assert_eq!(shown, Some(expected.as_str()), "{args:?}\n{}", done.stdout);
    }
    expected
}

fn fixed(template: &'static str, slots: &[(usize, Given)], passphrase: &str) -> Wallet {
    Wallet {
        template,
        threshold: slots.len(),
        slots: slots.to_vec(),
        account: 0,
        network: Network::Signet,
        passphrase: passphrase.into(),
        on_stdin: false,
        bip48: true,
    }
}

#[test]
fn bundle_restore_line_with_a_passphrase_opens_one_key() {
    let with = the_line_opens(&fixed("bip84", &[(0, Given::Phrase)], "TREZOR"));
    let without = the_line_opens(&fixed("bip84", &[(0, Given::Phrase)], ""));
    assert_ne!(with, without);
}

#[test]
fn bundle_restore_line_with_a_passphrase_opens_two_of_two() {
    let slots = [(0, Given::Phrase), (1, Given::Phrase)];
    let with = the_line_opens(&fixed("wsh-sortedmulti", &slots, "TREZOR"));
    let without = the_line_opens(&fixed("wsh-sortedmulti", &slots, ""));
    assert_ne!(with, without);
}

#[test]
fn bundle_restore_line_with_keys_alone_has_no_passphrase_option() {
    let one = [(0, Given::Xpub)];
    let two = [(0, Given::Xpub), (1, Given::Xpub)];
    for (template, slots) in [("bip84", &one[..]), ("wsh-sortedmulti", &two[..])] {
        let made = fixed(template, slots, "TREZOR").bundle();
        let line = restore_line(&made.stderr);
        assert!(!line.contains("--passphrase"), "{line}");
        assert!(!made.stderr.contains(VAR_LINE), "{}", made.stderr);
    }
}

/// A seed whose words are not English: the line names the word list, else
/// `restore` refuses the words.
#[test]
fn bundle_restore_line_names_the_language_of_the_words() {
    for (language, name) in [
        (bip39::Language::French, "french"),
        (bip39::Language::SimplifiedChinese, "simplified-chinese"),
    ] {
        let words = bip39::Mnemonic::from_entropy_in(language, &[7; 16]).unwrap();
        let phrase = words.to_string();
        let args = "bundle --group-size 0 --md1-form template --network signet --template bip84 \
                    --slot @0.phrase=@env:WORDS --language";
        let mut args: Vec<String> = args.split_whitespace().map(String::from).collect();
        args.push(name.into());
        let made = mnemonic(&args, "", &[("WORDS", &phrase)]);
        assert_eq!(made.code, Some(0), "{}", made.stderr);
        let line = restore_line(&made.stderr);
        assert!(line.contains(&format!(" --language {name} ")), "{line}");
        let md1 = section(&made.stdout, "# md1").join("");
        let line = line.replace("<template>", &md1).replace(['[', ']'], "");
        let args: Vec<String> = line.split_whitespace().map(String::from).collect();
        let done = mnemonic(&args, &phrase, &[]);
        assert_eq!(done.code, Some(0), "{args:?}\n{}", done.stderr);
        let secp = bitcoin::secp256k1::Secp256k1::new();
        let master = Xpriv::new_master(Network::Testnet, &words.to_seed("")).unwrap();
        let path = DerivationPath::from_str("m/84'/1'/0'/0/0").unwrap();
        let key = Xpub::from_priv(&secp, &master.derive_priv(&secp, &path).unwrap());
        let address = bitcoin::Address::p2wpkh(&key.to_pub(), Network::Signet).to_string();
        assert!(done.stdout.contains(&address), "{address}\n{}", done.stdout);
    }
}

fn random(case: usize) -> Wallet {
    let mut r = Rng(SEED.wrapping_add(case as u64 * 0x1_0000_0001));
    let templates = [
        "bip44",
        "bip49",
        "bip84",
        "bip86",
        "wsh-multi",
        "wsh-sortedmulti",
        "sh-wsh-multi",
        "sh-wsh-sortedmulti",
    ];
    // Half of the cases are one key, half multisig.
    let template = templates[(case % 2) * 4 + r.below(4)];
    let mut phrases: Vec<usize> = (0..PHRASES.len()).collect();
    let n = if template.contains("multi") {
        2 + r.below(2)
    } else {
        1
    };
    let slots: Vec<(usize, Given)> = (0..n)
        .map(|i| {
            let phrase = phrases.remove(r.below(phrases.len()));
            // Slot 0 is the holder's seed; the others may be keys alone.
            let kinds = [Given::Phrase, Given::Entropy, Given::Xpub];
            (phrase, kinds[r.below(if i == 0 { 2 } else { 3 })])
        })
        .collect();
    // 1 to 40 printable ASCII characters with no space at an end. One case in
    // five has none.
    let mut passphrase = String::new();
    if r.below(5) != 0 {
        for _ in 0..1 + r.below(40) {
            passphrase.push((b' ' + r.below(95) as u8) as char);
        }
        passphrase = passphrase.trim().to_string();
        if passphrase.is_empty() {
            passphrase = "a b".into();
        }
    }
    Wallet {
        template,
        threshold: 1 + r.below(n),
        slots,
        account: r.below(20) as u32,
        network: [Network::Signet, Network::Regtest][r.below(2)],
        passphrase,
        on_stdin: r.below(2) == 0,
        bip48: r.below(2) == 0,
    }
}

#[test]
fn bundle_restore_line_opens_random_wallets() {
    let cases = std::env::var("RESTORE_LINE_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(CASES);
    let md = std::env::var("MD_BIN").ok();
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| loop {
                let case = next.fetch_add(1, Ordering::Relaxed);
                if case >= cases {
                    break;
                }
                let wallet = random(case);
                let address = the_line_opens(&wallet);
                if let Some(md) = &md {
                    assert_eq!(wallet.md_first_address(md), address, "case {case}");
                }
            });
        }
    });
}
