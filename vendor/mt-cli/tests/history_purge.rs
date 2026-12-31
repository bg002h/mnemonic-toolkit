//! The text about a secret in the shell history, held word for word. No step of it edits the main
//! history by itself: a person takes the command out of it. The same text is that of
//! `mnemonic_io_lib::remedy::history_purge_block`, whose tests run the printed lines for bash, zsh
//! and fish. `mt` adds one line of its own after it. Published test words only.

use std::process::{Command, Stdio};

mod history_text;

const TOOL: &str = "mt";
const BIN: &str = env!("CARGO_BIN_EXE_mt");

/// The line `mt` adds: a new transaction does not undo the old one.
const NEW_TRANSACTION: &str = "For a transaction or an mt1 string, a new one alone does not help: whoever has a copy can send \
                               the old one until one of its coins is spent in another transaction.";

/// The first string of the published vector `even`.
fn mt1() -> String {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mt-codec/src/test_vectors/mt1_v1.json"
    );
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    v["vectors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["label"] == "even")
        .unwrap()["strings"][0]
        .as_str()
        .unwrap()
        .to_string()
}

/// The block as it is printed for the command `words`, two blanks in from the margin.
fn printed(words: &str) -> String {
    history_text::text(words, std::env::consts::OS)
        .iter()
        .fold(String::new(), |all, l| all + "  " + l + "\n")
}

fn stderr(args: &[&str]) -> String {
    let out = Command::new(BIN)
        .args(args)
        .env("PATH", "/nonexistent")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// The block follows the channel line, then the new-transaction line, and none of the old words
/// is printed up to there. (A call without a verb goes on to clap's help, which is not this text.)
fn holds(e: &str, words: &str) {
    let want = format!(
        "(or mt decode < FILE)\n\n{}  {NEW_TRANSACTION}\n",
        printed(words)
    );
    let at = e
        .find(&want)
        .unwrap_or_else(|| panic!("expected:\n{want}\nin:\n{e}"));
    let warning = &e[..at + want.len()];
    for gone in ["sed ", "clear-session", "history -c", "fc -", "TO PURGE"] {
        assert!(!warning.contains(gone), "{gone:?} in:\n{e}");
    }
}

#[test]
fn the_history_steps_are_the_printed_text_for_a_verb() {
    holds(&stderr(&["decode", &mt1()]), &format!("{TOOL} decode"));
}

/// A verb that is not one of the tool's is never put into the text.
#[test]
fn the_history_steps_name_the_tool_alone_without_a_verb() {
    holds(&stderr(&[&mt1()]), TOOL);
}

/// The published all-abandon `ms1` card is no transaction: the whole block is printed, and its
/// last line speaks only of a transaction or an `mt1` string.
#[test]
fn the_history_steps_after_a_value_that_is_no_transaction() {
    let card = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
    let e = stderr(&["decode", card]);
    let want = format!(
        "\n\n{}  {NEW_TRANSACTION}\n\n",
        printed(&format!("{TOOL} decode"))
    );
    assert!(e.contains(&want), "expected:\n{want}\nin:\n{e}");
    assert!(!e.contains(card), "{e}");
}
