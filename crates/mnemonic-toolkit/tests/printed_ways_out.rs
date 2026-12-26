//! A refusal that prints a command must print one that works: each test takes
//! the command out of the program's own text, fills its placeholders and runs
//! it.

use assert_cmd::Command;

/// BIP-39 test vector; the seed of Electrum's own `test_electrum_seed_segwit`.
const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const ELECTRUM: &str =
    "bitter grass shiver impose acquire brush forget axis eager alone wine silver";

/// (exit code, stdout, stderr) of one run.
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

/// The first command in back quotes that begins with `mnemonic <verb>`.
fn printed_command(text: &str, verb: &str) -> Vec<String> {
    let start = text
        .find(&format!("`mnemonic {verb}"))
        .unwrap_or_else(|| panic!("no `mnemonic {verb}` command in: {text}"));
    let rest = &text[start + 1..];
    let command = &rest[..rest.find('`').unwrap()];
    command
        .split_whitespace()
        .skip(1)
        .map(str::to_string)
        .collect()
}

#[test]
fn convert_electrum_seed_to_address_prints_a_command_that_runs() {
    let (code, out, err) = run(
        &["convert", "--from", "electrum-phrase=-", "--to", "address"],
        ELECTRUM,
    );
    assert_ne!(code, 0);
    assert_eq!(out, "");
    let command = printed_command(&err, "addresses");
    let filled: Vec<&str> = command
        .iter()
        .map(|a| match a.as_str() {
            "electrum-phrase=<seed>" => "electrum-phrase=bitter grass shiver impose acquire brush forget axis eager alone wine silver",
            "<p2pkh|p2wpkh>" => "p2wpkh",
            other => other,
        })
        .collect();
    let (code, out, err) = run(&filled, ELECTRUM);
    assert_eq!(code, 0, "{filled:?}: {err}");
    // Electrum's own test: the first address of this seed.
    assert!(
        out.contains("bc1q3g5tmkmlvxryhh843v4dz026avatc0zzr6h3af"),
        "{out}"
    );
}

#[test]
fn a_card_given_as_a_descriptor_prints_a_command_that_runs() {
    card_as_descriptor("mainnet", &[]);
    card_as_descriptor("signet", &["--network", "signet"]);
}

fn card_as_descriptor(network: &str, network_args: &[&str]) {
    let (code, out, err) = run(
        &[
            "bundle",
            "--network",
            network,
            "--scheme",
            "bip84",
            "--slot",
            "@0.phrase=-",
            "--json",
        ],
        PHRASE,
    );
    assert_eq!(code, 0, "{err}");
    let bundle: serde_json::Value = serde_json::from_str(&out).unwrap();
    let card: Vec<&str> = bundle["md1"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect();
    assert!(card.len() > 1, "a default card has more than one string");

    let (code, _, err) = run(&["export-wallet", "--descriptor", card[0]], "");
    assert_eq!(code, 2);
    // The text names two commands: both are run below.
    assert_eq!(err.matches("`mnemonic ").count(), 2, "{err}");
    let search = printed_command(&err, "xpub-search");
    let command = printed_command(&err, "restore");
    assert_eq!(
        command,
        ["restore", "--md1", "<STRING>", "--md1", "<STRING>"]
    );
    let mut filled = vec!["restore"];
    for string in &card {
        filled.extend(["--md1", string]);
    }
    // The text says that a test-network card needs its --network.
    assert!(err.contains("(for a test-network card add its --network)"));
    filled.extend(network_args);
    let (code, out, err) = run(&filled, "");
    assert_eq!(code, 0, "{err}");
    let descriptor = out
        .lines()
        .find_map(|l| l.trim().strip_prefix("descriptor: "))
        .expect("restore prints the descriptor");
    let mut export = vec!["export-wallet", "--descriptor", descriptor];
    export.extend(network_args);
    let (code, _, err) = run(&export, "");
    assert_eq!(code, 0, "{err}");
    let mut filled: Vec<&str> = search
        .iter()
        .map(|a| match a.as_str() {
            "\"<DESCRIPTOR>\"" => descriptor,
            other => other,
        })
        .collect();
    assert!(filled.contains(&descriptor), "{filled:?}");
    filled.extend(network_args);
    let (code, out, err) = run(&filled, PHRASE);
    assert_eq!(code, 0, "{filled:?}: {err}");
    assert!(out.starts_with("match: cosigner @0"), "{out}");
}

/// The `sh` blocks of a manual chapter.
#[cfg(unix)]
fn sh_blocks(chapter: &str) -> Vec<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/manual/src/30-workflows")
        .join(chapter);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    let mut blocks = Vec::new();
    let mut open: Option<String> = None;
    for line in text.lines().map(str::trim) {
        match (&mut open, line) {
            (None, "```sh") => open = Some(String::new()),
            (Some(_), "```") => blocks.extend(open.take()),
            (Some(block), _) => {
                block.push_str(line);
                block.push('\n');
            }
            (None, _) => {}
        }
    }
    blocks
}

/// Run a block of the manual in `sh`, with this build first on PATH.
#[cfg(unix)]
fn run_block(block: &str, stdin: &str) -> (i32, String) {
    let bin = assert_cmd::cargo::cargo_bin("mnemonic");
    let path = format!(
        "{}:{}",
        bin.parent().unwrap().display(),
        std::env::var("PATH").unwrap()
    );
    let out = Command::new("sh")
        .args(["-c", block])
        .env("PATH", path)
        .write_stdin(stdin)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

/// The one block of the chapter that holds `mark`.
#[cfg(unix)]
fn block_with(chapter: &str, mark: &str) -> String {
    let found: Vec<String> = sh_blocks(chapter)
        .into_iter()
        .filter(|b| b.contains(mark))
        .collect();
    assert_eq!(found.len(), 1, "{chapter}: blocks with {mark:?}");
    found.into_iter().next().unwrap()
}

#[cfg(unix)]
#[test]
fn manual_migration_commands_run() {
    // Step 1: the wallet's exported descriptor, the phrase on standard input.
    let block = block_with("36-migration.md", "--descriptor");
    let (code, err) = run_block(&block, PHRASE);
    assert_eq!(code, 0, "{block}{err}");
    // Multisig: BIP-48 keys, as a hardware wallet exports them.
    let block = block_with("36-migration.md", "--multisig-path-family")
        .replace("--threshold K", "--threshold 2")
        .replace("<xpub from cosigner 0>", "xpub6DkFAXWQ2dHxq2vatrt9qyA3bXYU4ToWQwCHbf5XB2mSTexcHZCeKS1VZYcPoBd5X8yVcbXFHJR9R8UCVpt82VX1VhR28mCyxUFL4r6KFrf")
        .replace("<fingerprint of cosigner 0>", "73c5da0a")
        .replace("<xpub from cosigner 1>", "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX")
        .replace("<fingerprint of cosigner 1>", "b8688df1")
        .replace("<xpub from cosigner 2>", "xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6")
        .replace("<fingerprint of cosigner 2>", "28645006");
    assert!(!block.contains('<') && !block.contains(" K "), "{block}");
    let (code, err) = run_block(&block, "");
    assert_eq!(code, 0, "{block}{err}");
}

#[cfg(unix)]
#[test]
fn manual_descriptor_to_cards_command_gives_the_exit_it_names() {
    // The page: "`bundle` warns, prints the command that states it, and exits 4".
    let block = block_with("37-wallet-export.md", "wsh(sortedmulti(2,@0/*,@1/*))");
    let (code, err) = run_block(&block, "");
    assert_eq!(code, 4, "{block}{err}");
    assert!(err.contains("to state this path explicitly, run:"), "{err}");
}
