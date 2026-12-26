//! Random wallets whose `@N` are typed in random order, with keys in several
//! roles and one key in two places. For each: the recipe that
//! `bundle --md1-form template` prints, followed to the letter, restores the
//! wallet that was typed, and the printed wallet-id is that of the bundle with
//! keys. The oracle for the addresses is rust-miniscript on the descriptor as
//! typed. The same cards then go through every other command that pairs a typed
//! `@N` with an md1's own numbers.
//!
//! The seed is fixed: case `i` is the same wallet in every run.
//! `TYPED_ORDER_CASES=1000` runs more of them, `TYPED_ORDER_FIRST=417` starts at
//! that case.

use assert_cmd::Command;
use bitcoin::bip32::{DerivationPath, Xpriv, Xpub};
use miniscript::{Descriptor, DescriptorPublicKey};
use std::collections::BTreeMap;
use std::str::FromStr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const SEED: u64 = 0x1225_2026;
const CASES: usize = 48;
const PHRASES: [&str; 5] = [
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
    "legal winner thank year wave sausage worth useful legal winner thank yellow",
    "letter advice cage absurd amount doctor acoustic avoid letter advice cage above",
    "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong",
    "test test test test test test test test test test test junk",
];
const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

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
    /// `lo..=hi`.
    fn range(&mut self, lo: usize, hi: usize) -> usize {
        lo + self.below(hi - lo + 1)
    }
    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
}

/// A key place in the tree: the key's typed number. `{3}` in the text.
fn hole(key: usize) -> String {
    format!("{{{key}}}")
}

fn lock(r: &mut Rng) -> String {
    if r.one_in(2) {
        format!("older({})", r.range(1, 60_000))
    } else {
        format!("after({})", r.range(1, 800_000))
    }
}

/// `multi`/`multi_a`, or `thresh` of single keys.
fn threshold(r: &mut Rng, keys: &[usize], tap: bool) -> String {
    let k = r.range(1, keys.len());
    let places: Vec<String> = keys.iter().map(|i| hole(*i)).collect();
    if r.one_in(3) {
        let first = format!("pk({})", places[0]);
        let rest = places[1..].iter().map(|p| format!("s:pk({p})"));
        let all: Vec<String> = std::iter::once(first).chain(rest).collect();
        return format!("thresh({k},{})", all.join(","));
    }
    let name = if tap { "multi_a" } else { "multi" };
    format!("{name}({k},{})", places.join(","))
}

fn single(r: &mut Rng, key: usize, tap: bool) -> String {
    let name = if !tap && r.one_in(2) { "pkh" } else { "pk" };
    format!("{name}({})", hole(key))
}

/// A fragment that can be left out: the first arm of `or_d` and `andor`.
fn leavable(r: &mut Rng, keys: &[usize], tap: bool) -> String {
    match keys {
        [key] => single(r, *key, tap),
        _ => threshold(r, keys, tap),
    }
}

/// A `V` fragment.
fn verify(r: &mut Rng, keys: &[usize], tap: bool) -> String {
    format!("v:{}", leavable(r, keys, tap))
}

/// A `B` fragment that uses `keys` in this order.
fn policy(r: &mut Rng, keys: &[usize], tap: bool) -> String {
    let n = keys.len();
    if n == 1 {
        return if r.one_in(2) {
            single(r, keys[0], tap)
        } else {
            format!("and_v(v:{},{})", single(r, keys[0], tap), lock(r))
        };
    }
    let cut = r.range(1, n - 1);
    let (a, b) = keys.split_at(cut);
    match r.below(6) {
        0 => threshold(r, keys, tap),
        1 => format!("and_v({},{})", verify(r, a, tap), policy(r, b, tap)),
        2 => format!("or_d({},{})", leavable(r, a, tap), policy(r, b, tap)),
        3 => format!("or_i({},{})", policy(r, a, tap), policy(r, b, tap)),
        _ if b.len() >= 2 => {
            let (b, c) = b.split_at(r.range(1, b.len() - 1));
            format!(
                "andor({},{},{})",
                leavable(r, a, tap),
                policy(r, b, tap),
                policy(r, c, tap)
            )
        }
        _ => format!(
            "andor({},{},{})",
            leavable(r, a, tap),
            lock(r),
            policy(r, b, tap)
        ),
    }
}

struct Wallet {
    /// The descriptor with a `{typed}` at each key place.
    shape: String,
    n: usize,
    /// The keys' use-sites, by typed number.
    sites: Vec<&'static str>,
    /// The keys' paths, by typed number.
    paths: Vec<String>,
    /// The seed of each key, by typed number.
    seeds: Vec<usize>,
    /// Whose seed is at the table.
    own: usize,
    /// The keys are given as `[fp/path]@N` and seeds.
    inline: bool,
    wrapper: &'static str,
    repeats: bool,
}

fn shuffled(r: &mut Rng, n: usize) -> Vec<usize> {
    let mut all: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() {
        all.swap(i, r.below(i + 1));
    }
    all
}

fn wallet(index: usize) -> Wallet {
    let mut r = Rng(SEED ^ (index as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let n = r.range(2, 5);
    // `order[role]` is the typed number of the key with that role.
    let order = shuffled(&mut r, n);
    let wrapper = ["wsh", "wsh", "wsh", "sh(wsh", "sh", "tr", "tr", "tr"][r.below(8)];
    let tap = wrapper == "tr";
    let mut repeats = r.one_in(3);
    let inner = if tap {
        // The internal key, if it is one of the wallet's.
        let trunk = r.one_in(2);
        let (head, leaf_keys) = if trunk {
            (hole(order[0]), &order[1..])
        } else {
            ("NUMS".to_string(), &order[..])
        };
        let mut leaves = if leaf_keys.len() >= 2 && r.one_in(2) {
            let (a, b) = leaf_keys.split_at(r.range(1, leaf_keys.len() - 1));
            vec![policy(&mut r, a, tap), policy(&mut r, b, tap)]
        } else {
            vec![policy(&mut r, leaf_keys, tap)]
        };
        repeats &= leaves.len() == 1;
        if repeats {
            let again = order[r.below(n)];
            let leaf = format!("and_v(v:pk({}),{})", hole(again), lock(&mut r));
            leaves.insert(r.below(2), leaf);
        }
        match &leaves[..] {
            [a] => format!("{head},{a}"),
            all => format!("{head},{{{}}}", all.join(",")),
        }
    } else if r.one_in(6) {
        repeats = false;
        let places: Vec<String> = order.iter().map(|i| hole(*i)).collect();
        format!("sortedmulti({},{})", r.range(1, n), places.join(","))
    } else {
        let tree = policy(&mut r, &order, tap);
        if repeats {
            let again = hole(order[r.below(n)]);
            let lock = lock(&mut r);
            if r.one_in(2) {
                format!("or_i(and_v(v:pk({again}),{lock}),{tree})")
            } else {
                format!("or_i({tree},and_v(v:pkh({again}),{lock}))")
            }
        } else {
            tree
        }
    };
    // No plate is made of a miniscript in `sh()`: Bitcoin Core does not read one there.
    let wrapper = match wrapper {
        "sh" if !inner.starts_with("sortedmulti(") => "sh(wsh",
        other => other,
    };
    let close = if wrapper == "sh(wsh" { "))" } else { ")" };
    let shape = format!("{wrapper}({inner}{close}");

    let account = r.below(4);
    let path = match r.below(4) {
        0 => format!("87'/1'/{account}'"),
        1 => format!("77'/{account}"),
        _ => format!("48'/1'/{account}'/2'"),
    };
    // Keys at different paths get no recipe line, only the wallet-id.
    let apart = r.one_in(8);
    let paths = (0..n)
        .map(|i| match apart {
            true => format!("48'/1'/{i}'/2'"),
            false => path.clone(),
        })
        .collect();
    let own_sites = !tap && r.one_in(4);
    let sites = (0..n)
        .map(|_| {
            if own_sites {
                ["<0;1>", "<2;3>", "<7;4>"][r.below(3)]
            } else {
                "<0;1>"
            }
        })
        .collect();
    Wallet {
        shape,
        n,
        sites,
        paths,
        seeds: shuffled(&mut r, PHRASES.len())[..n].to_vec(),
        own: r.below(n),
        inline: r.one_in(3),
        wrapper,
        repeats,
    }
}

impl Wallet {
    /// The descriptor with `key(typed)` and its use-site at each key place.
    fn text(&self, key: impl Fn(usize) -> String) -> String {
        (0..self.n).fold(self.shape.clone(), |text, i| {
            text.replace(&hole(i), &format!("{}/{}/*", key(i), self.sites[i]))
        })
    }
    /// `[fp/path]` of typed key `i`.
    fn origin(&self, i: usize) -> String {
        format!("[{}/{}]", self.key(i).0, self.paths[i])
    }
    /// The master fingerprint and the account key of typed key `i`.
    fn key(&self, i: usize) -> (String, String) {
        static KEYS: Mutex<BTreeMap<(usize, String), (String, String)>> =
            Mutex::new(BTreeMap::new());
        let at = (self.seeds[i], self.paths[i].clone());
        if let Some(key) = KEYS.lock().unwrap().get(&at) {
            return key.clone();
        }
        let secp = bitcoin::secp256k1::Secp256k1::new();
        let seed = bip39::Mnemonic::parse(PHRASES[at.0]).unwrap().to_seed("");
        let master = Xpriv::new_master(bitcoin::NetworkKind::Test, &seed).unwrap();
        let path = DerivationPath::from_str(&at.1).unwrap();
        let account = master.derive_priv(&secp, &path).unwrap();
        let key = (
            master.fingerprint(&secp).to_string(),
            Xpub::from_priv(&secp, &account).to_string(),
        );
        KEYS.lock().unwrap().insert(at, key.clone());
        key
    }
    /// The descriptor as a person types it, and the slots of its keys.
    fn typed(&self) -> Vec<String> {
        let place = |i: usize| match self.inline {
            true => format!("{}@{i}", self.origin(i)),
            false => format!("@{i}"),
        };
        let mut args = words("--network signet --descriptor");
        args.push(self.text(place));
        for i in 0..self.n {
            let (fp, xpub) = self.key(i);
            let slots = match self.inline {
                true => vec![format!("@{i}.phrase=@env:PHRASE{}", self.seeds[i])],
                false => vec![
                    format!("@{i}.xpub={xpub}"),
                    format!("@{i}.fingerprint={fp}"),
                    format!("@{i}.path=m/{}", self.paths[i]),
                ],
            };
            for slot in slots {
                args.extend(["--slot".into(), slot]);
            }
        }
        args
    }
    /// The descriptor with its keys written out.
    fn concrete(&self) -> String {
        self.text(|i| format!("{}{}", self.origin(i), self.key(i).1))
    }
    /// rust-miniscript's first two addresses of the wallet as typed.
    fn addresses(&self) -> [String; 2] {
        first_two(&self.concrete().replace("NUMS", NUMS))
    }
}

fn first_two(descriptor: &str) -> [String; 2] {
    let parsed = Descriptor::<DescriptorPublicKey>::from_str(descriptor).unwrap();
    let receive = &parsed.into_single_descriptors().unwrap()[0];
    [0, 1].map(|index| {
        receive
            .derive_at_index(index)
            .unwrap()
            .address(bitcoin::Network::Signet)
            .unwrap()
            .to_string()
    })
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(String::from).collect()
}

struct Done {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn mnemonic(args: &[String], stdin: &str) -> Done {
    static HOME: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    let home = HOME.get_or_init(|| tempfile::tempdir().unwrap()).path();
    let mut command = Command::cargo_bin("mnemonic").unwrap();
    command.args(args).write_stdin(stdin);
    for (i, phrase) in PHRASES.iter().enumerate() {
        command.env(format!("PHRASE{i}"), phrase);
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

/// Run it; anything but `exit 0` is this case's failure.
fn good(what: &str, args: &[String], stdin: &str) -> Result<Done, String> {
    let done = mnemonic(args, stdin);
    if done.code == Some(0) {
        return Ok(done);
    }
    Err(format!(
        "{what}: exit {:?}\n  mnemonic {}\n{}{}",
        done.code,
        args.join(" "),
        done.stdout,
        done.stderr
    ))
}

fn same<T: PartialEq + std::fmt::Debug>(what: &str, got: T, want: T) -> Result<(), String> {
    if got == want {
        return Ok(());
    }
    Err(format!("{what}: got {got:?}, want {want:?}"))
}

/// The strings under `# <head>` of `bundle`'s text output.
fn section(stdout: &str, head: &str) -> Vec<String> {
    stdout
        .lines()
        .skip_while(|l| !l.starts_with(head))
        .skip(1)
        .take_while(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

fn each(flag: &str, values: &[String]) -> Vec<String> {
    let pair = |v: &String| [flag.to_string(), v.clone()];
    values.iter().flat_map(pair).collect()
}

/// The number that the recipe tells to put for `mk1[card]`.
fn told_number(stderr: &str, card: usize) -> usize {
    if stderr.contains("Replace N with that key's original slot number.") {
        return card;
    }
    let (_, rest) = stderr.split_once(&format!("mk1[{card}] is @")).unwrap();
    rest[..1].parse().unwrap()
}

/// The printed `restore with:` line as arguments, with `<template>`, `@N=<mk1>`
/// and the brackets filled in as the lines around it say. `None`: no recipe.
fn recipe(made: &Done, n: usize, own: usize) -> Option<Vec<String>> {
    let line = made
        .stderr
        .lines()
        .find_map(|l| l.trim().strip_prefix("restore with: "))?;
    let mut args = Vec::new();
    for word in line.split_whitespace() {
        match word {
            "--md1" => args.extend(each("--md1", &section(&made.stdout, "# md1"))),
            "--cosigner" => {
                for card in (0..n).filter(|card| *card != own) {
                    let at = told_number(&made.stderr, card);
                    let chunks = section(&made.stdout, &format!("# mk1[{card}]"));
                    let named: Vec<String> = chunks.iter().map(|c| format!("@{at}={c}")).collect();
                    args.extend(each("--cosigner", &named));
                }
            }
            "<template>" | "@N=<mk1>" => {}
            _ => args.push(word.trim_matches(['[', ']']).into()),
        }
    }
    Some(args)
}

/// The receive addresses that `restore` shows.
fn shown(stdout: &str) -> Vec<String> {
    stdout
        .split_whitespace()
        .filter(|w| ["tb1", "2", "m", "n"].iter().any(|p| w.starts_with(p)))
        .filter(|w| w.parse::<bitcoin::Address<_>>().is_ok())
        .map(String::from)
        .collect()
}

fn made_from(form: &str, wallet: &Wallet) -> Result<Done, String> {
    let mut args = words("bundle --group-size 0 --self-check --md1-form");
    args.push(form.into());
    args.extend(wallet.typed());
    good(&format!("bundle, {form}"), &args, "")
}

fn wallet_id(md1: &[String]) -> String {
    let strings: Vec<&str> = md1.iter().map(String::as_str).collect();
    let card = md_codec::chunk::reassemble(&strings).unwrap();
    let id = md_codec::compute_wallet_policy_id(&card).unwrap();
    hex::encode(id.as_bytes())
}

fn printed_id(stderr: &str) -> &str {
    let id = |l: &'static str| stderr.lines().find_map(|x| x.trim().strip_prefix(l));
    id("wallet-id (hex):").unwrap().trim()
}

/// The template bundle: its id, and the wallet that its recipe restores.
/// `true`: there was a recipe.
fn template_restores_the_typed_wallet(wallet: &Wallet) -> Result<bool, String> {
    let made = made_from("template", wallet)?;
    let with_keys = made_from("policy", wallet)?;
    let id = printed_id(&made.stderr);
    same(
        "the printed wallet-id",
        id.to_string(),
        wallet_id(&section(&with_keys.stdout, "# md1")),
    )?;
    let Some(mut args) = recipe(&made, wallet.n, wallet.own) else {
        return Ok(false);
    };
    let phrase = PHRASES[wallet.seeds[wallet.own]];
    let mut verify = args.clone();
    args.extend(words("--count 2"));
    let restored = good("the printed recipe", &args, phrase)?;
    let want = wallet.addresses();
    same(
        "the wallet restored",
        shown(&restored.stdout),
        want.to_vec(),
    )?;

    // The twin in verify-bundle: the same numbers, the same id.
    verify[0] = "verify-bundle".into();
    for card in 0..wallet.n {
        let chunks = section(&made.stdout, &format!("# mk1[{card}]"));
        verify.extend(each("--mk1", &chunks));
    }
    let verified = good("verify-bundle of the template", &verify, phrase)?;
    same("its address", shown(&verified.stdout), want[..1].to_vec())?;
    Ok(true)
}

/// Every other command that pairs a typed `@N` with the md1's own numbers.
fn cards_with_keys_are_the_typed_wallet(wallet: &Wallet) -> Result<(), String> {
    let want = wallet.addresses().to_vec();
    let made = made_from("policy", wallet)?;
    let md1 = each("--md1", &section(&made.stdout, "# md1"));
    let mut mk1 = Vec::new();
    for card in 0..wallet.n {
        mk1.extend(each(
            "--mk1",
            &section(&made.stdout, &format!("# mk1[{card}]")),
        ));
    }
    let mut ms1 = Vec::new();
    for card in (0..wallet.n).filter(|_| wallet.inline) {
        ms1.extend(each(
            "--ms1",
            &section(&made.stdout, &format!("# ms1[{card}]")),
        ));
    }

    let mut args = words("restore --network signet --count 2");
    args.extend(md1.clone());
    let restored = good("restore of the card with keys", &args, "")?;
    same("the card with keys", shown(&restored.stdout), want.clone())?;

    let mut args = words("verify-bundle");
    args.extend(wallet.typed());
    args.extend([md1, mk1, ms1].concat());
    let verified = good("verify-bundle with the typed slots", &args, "")?;
    same("its rows", verified.stdout.contains(": fail"), false)?;

    // The JSON envelopes.
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str| dir.path().join(name).display().to_string();
    let mut args = words("bundle --json");
    args.extend(wallet.typed());
    let json = good("bundle --json", &args, "")?.stdout;
    std::fs::write(file("bundle"), json).unwrap();
    let mut args = words("verify-bundle --bundle-json");
    args.push(file("bundle"));
    args.extend(wallet.typed());
    good("verify-bundle --bundle-json", &args, "")?;

    // `import-wallet` refuses a key that is written in two places.
    if wallet.repeats {
        return Ok(());
    }
    std::fs::write(file("wallet"), wallet.concrete().replace("NUMS", NUMS)).unwrap();
    let mut args = words("import-wallet --network signet --format descriptor --json --blob");
    args.push(file("wallet"));
    let envelope = good("import-wallet", &args, "")?.stdout;
    std::fs::write(file("envelope"), envelope).unwrap();
    let mut args = words("export-wallet --network signet --format descriptor --from-import-json");
    args.push(file("envelope"));
    // `export-wallet` refuses a taproot envelope.
    if wallet.wrapper != "tr" {
        let exported = good("export-wallet --from-import-json", &args, "")?.stdout;
        let got = first_two(exported.trim()).to_vec();
        same("the export", got, want.clone())?;
    }

    // An imported wallet numbers its keys by first occurrence.
    let mut args = words("bundle --network signet --group-size 0 --self-check --md1-form template");
    args.extend(["--import-json".into(), file("envelope")]);
    let made = good("bundle --import-json", &args, "")?;
    let own = wallet.first_uses().iter().position(|i| *i == wallet.own);
    if let Some(mut args) = recipe(&made, wallet.n, own.unwrap()) {
        args.extend(words("--count 2"));
        let phrase = PHRASES[wallet.seeds[wallet.own]];
        let restored = good("the recipe of the imported wallet", &args, phrase)?;
        same("the imported wallet", shown(&restored.stdout), want)?;
    }
    Ok(())
}

impl Wallet {
    /// The typed numbers in the order of their first use.
    fn first_uses(&self) -> Vec<usize> {
        let mut all: Vec<usize> = (0..self.n).collect();
        all.sort_by_key(|i| self.shape.find(&hole(*i)).unwrap());
        all
    }
    fn renumbered(&self) -> bool {
        !self.first_uses().is_sorted()
    }
}

/// Run `check` on the cases, on several threads, and fail with the first few.
fn on_every_case(check: fn(&Wallet) -> Result<bool, String>) {
    let from_env = |name: &str| {
        std::env::var(name)
            .ok()
            .map(|v| v.parse::<usize>().unwrap())
    };
    let first = from_env("TYPED_ORDER_FIRST").unwrap_or(0);
    let cases = from_env("TYPED_ORDER_CASES").unwrap_or(CASES);
    let next = AtomicUsize::new(first);
    let failed: Mutex<BTreeMap<usize, String>> = Mutex::new(BTreeMap::new());
    let counts: Mutex<BTreeMap<String, usize>> = Mutex::new(BTreeMap::new());
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                if index >= first + cases {
                    return;
                }
                let wallet = wallet(index);
                let result = check(&wallet);
                let mut counts = counts.lock().unwrap();
                let mut count = |what: &str| *counts.entry(what.into()).or_default() += 1;
                count(wallet.wrapper.trim_end_matches('('));
                count(&format!("{} keys", wallet.n));
                let traits = [
                    ("renumbered", wallet.renumbered()),
                    ("one key in two places", wallet.repeats),
                    ("own use-sites", wallet.sites.iter().any(|s| *s != "<0;1>")),
                    ("seeds, inline origins", wallet.inline),
                    ("recipe followed", result == Ok(true)),
                ];
                traits.iter().filter(|t| t.1).for_each(|t| count(t.0));
                if let Err(why) = result {
                    let typed = wallet.text(|i| format!("@{i}"));
                    let why = format!("case {index}, {typed}\n{why}");
                    failed.lock().unwrap().insert(index, why);
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap();
    let counts = counts.into_inner().unwrap();
    eprintln!(
        "{cases} cases from {first}, {} failed: {counts:?}",
        failed.len()
    );
    assert!(counts["renumbered"] * 2 > cases, "{counts:?}");
    let some: Vec<&str> = failed.values().take(3).map(String::as_str).collect();
    assert!(
        failed.is_empty(),
        "{} of {cases} cases failed: {:?}\n{}",
        failed.len(),
        failed.keys().collect::<Vec<_>>(),
        some.join("\n\n")
    );
}

#[test]
fn a_template_bundle_restores_the_wallet_that_was_typed() {
    on_every_case(template_restores_the_typed_wallet);
}

#[test]
fn every_other_command_reads_the_cards_as_the_wallet_that_was_typed() {
    on_every_case(|wallet| cards_with_keys_are_the_typed_wallet(wallet).map(|()| false));
}
