//! The text about a secret in the shell history, word for word, for a named system. The unit test
//! in `src/argv_shape.rs` holds every system's text against it; `tests/cli_argv_accept_warn.rs` holds what
//! the binary prints.

/// The block for `words` on `system`, one line for each entry.
pub fn text(words: &str, system: &str) -> Vec<String> {
    let mut lines = vec![
        "YOUR SHELL MAY HAVE KEPT THIS COMMAND, WITH THE SECRET, IN ITS HISTORY. If the secret guards real money, the safe way is a new one: copies can stay behind that nobody finds.".to_string(),
        "To take the command out, close every other terminal (tmux and screen sessions too), open one new terminal and type:".to_string(),
        "  bash or zsh:  f=$HISTFILE; unset HISTFILE; nano \"$f\"".to_string(),
        "                then delete every line of the command, and save.".to_string(),
        format!("  fish:         history delete --contains \"{words}\""),
        "                then answer with the number of the command, typed twice with two dots, as in 1..1".to_string(),
    ];
    if system == "macos" {
        lines.push("  Terminal on macOS keeps more copies, in the files of ~/.zsh_sessions and ~/.bash_sessions: do the same in each.".to_string());
    }
    lines.extend([
        "Look for the command, never for the secret: typing the secret would put it there again.".to_string(),
        "This does not prove that the secret is gone: your editor, your shell or a backup can hold a copy.".to_string(),
        "Then delete any file you pasted the secret from.".to_string(),
    ]);
    lines
}
