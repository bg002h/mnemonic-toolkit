//! Commands the user manual prints are run as printed: the `sh` block is cut
//! out of the chapter and given to `sh`, with this build's `mnemonic` first in
//! PATH. A block that refuses is a manual defect (`manual-xpub-search-argv-phrase`,
//! `manual-37-user-descriptor-example-broken`).
//!
//! Only blocks that state every value but a named shell variable are covered;
//! a synopsis (`{--phrase <BIP39> | …}`) is not a command. The words and keys
//! are the published BIP-39 / BIP-84 test vector.
#![cfg(unix)]

use std::path::Path;
use std::process::Output;

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
/// BIP-84's test vector, account 0.
const ZPUB: &str = "zpub6rFR7y4Q2AijBEqTUquhVz398htDFrtymD9xYYfG1m4wAcvPhXNfE3EfH1r1ADqtfSdVCToUG868RvUUkgDKf31mGDtKsAYz2oz2AGutZYs";

fn chapter(rel: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/manual/src")
        .join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// The ```sh blocks of `text`, in order.
fn sh_blocks(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut open: Option<String> = None;
    for line in text.lines() {
        match (&mut open, line) {
            (None, "```sh") => open = Some(String::new()),
            (Some(_), "```") => out.extend(open.take()),
            (Some(b), l) => {
                b.push_str(l);
                b.push('\n');
            }
            (None, _) => {}
        }
    }
    out
}

/// What a person types when the block asks: the passphrase at the prompt of
/// `read`, or the lines of the list that `cat` takes.
fn typed(block: &str) -> &'static str {
    if block.contains("cat > \"$dir/candidates.txt\"") {
        "hunter2\nsatoshi\ncorrect horse battery staple\n"
    } else {
        "satoshi\n"
    }
}

/// Run a printed block in a new folder, with `PHRASE` and `ZPUB` set.
fn run_printed(block: &str, zpub: &str) -> Output {
    let bin = assert_cmd::cargo::cargo_bin("mnemonic");
    let path = format!(
        "{}:{}",
        bin.parent().unwrap().display(),
        std::env::var("PATH").unwrap()
    );
    let d = tempfile::tempdir().unwrap();
    // `read -rs` is of Bash and Zsh, as the manual says; `/dev/shm` of Linux.
    let shell = if block.contains("read -rs") {
        "bash"
    } else {
        "sh"
    };
    let block = if cfg!(target_os = "linux") {
        block.to_string()
    } else {
        block.replace("mktemp -d -p /dev/shm", "mktemp -d")
    };
    assert_cmd::Command::new(shell)
        .args(["-c", &block])
        .current_dir(d.path())
        .env("PATH", path)
        .env("PHRASE", PHRASE)
        .env("ZPUB", zpub)
        .write_stdin(typed(&block))
        .output()
        .unwrap()
}

/// The account-0 BIP-84 xpub of `PHRASE` with the passphrase the manual uses.
fn xpub_with_passphrase_satoshi() -> String {
    let o = assert_cmd::Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["convert", "--from", "phrase=-", "--to", "xpub"])
        .args(["--scheme", "bip84", "--passphrase", "@env:PASS"])
        .env("PASS", "satoshi")
        .write_stdin(PHRASE)
        .output()
        .unwrap();
    assert!(o.status.success());
    String::from_utf8(o.stdout)
        .unwrap()
        .trim()
        .strip_prefix("xpub: ")
        .unwrap()
        .to_string()
}

#[test]
fn printed_xpub_search_examples_run() {
    let text = chapter("40-cli-reference/41-mnemonic.md");
    let with_passphrase = xpub_with_passphrase_satoshi();
    let blocks: Vec<String> = sh_blocks(&text)
        .into_iter()
        .filter(|b| b.contains("mnemonic xpub-search") && b.contains("$PHRASE"))
        .collect();
    assert_eq!(blocks.len(), 3, "the examples on $PHRASE: {blocks:#?}");
    for b in &blocks {
        let target = if b.contains("passphrase-of-xpub") {
            with_passphrase.as_str()
        } else {
            ZPUB
        };
        let o = run_printed(b, target);
        let (out, err) = (
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr),
        );
        assert_eq!(o.status.code(), Some(0), "{b}\n{err}");
        assert!(out.starts_with("match: "), "{b}\n{out}");
        // The printed result: its `match:` and `searched:` lines.
        for l in out
            .lines()
            .filter(|l| l.starts_with("match:") || l.starts_with("searched:"))
        {
            assert!(text.lines().any(|m| m == l), "not printed: {l}\n{b}");
        }
    }
}

#[test]
fn printed_user_descriptor_export_runs() {
    let text = chapter("30-workflows/37-wallet-export.md");
    let section = text
        .split_once("\n## From a user-supplied descriptor\n")
        .expect("the section")
        .1
        .split("\n## ")
        .next()
        .unwrap();
    let blocks = sh_blocks(section);
    assert_eq!(blocks.len(), 1, "{blocks:#?}");
    let o = run_printed(&blocks[0], ZPUB);
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(0), "{}\n{err}", blocks[0]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).expect("a BIP-388 policy");
    let template = v["description_template"].as_str().unwrap();
    assert!(section.contains(template), "the manual shows: {template}");
}
