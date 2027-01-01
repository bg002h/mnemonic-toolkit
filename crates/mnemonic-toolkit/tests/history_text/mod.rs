//! The text about a secret in the shell history, word for word, for a named system. The unit test
//! in `src/argv_shape.rs` holds every system's text against it; `tests/cli_argv_accept_warn.rs` holds what
//! the binary prints.

/// The block for `words` on `system`, one line for each entry.
pub fn text(words: &str, system: &str) -> Vec<String> {
    let mut lines = vec![
        "YOUR SHELL MAY HAVE KEPT THIS COMMAND, WITH THE SECRET, IN ITS HISTORY. If the secret guards real money, the safe way is a new one: copies can stay behind that nobody finds.".to_string(),
        "To take the command out, close every other terminal (tmux and screen sessions too), and in this one type:".to_string(),
        "  bash or zsh:  f=$HISTFILE; unset HISTFILE; nano \"$f\"".to_string(),
        "                then delete every line of the command, and save.".to_string(),
        "                If your zsh history file is or ever was a symbolic link: zsh can replace the link with a separate file, and the old file keeps the line. Open the file that the link pointed to as well, and delete the line there. If you cannot find it, assume a copy remains.".to_string(),
        "  fish:         history merge".to_string(),
        format!("                history delete --contains \"{words}\""),
        "                then answer with the number of every line that shows the command, each typed twice with two dots, as in 1..1 or 1..1 2..2".to_string(),
    ];
    if system == "macos" {
        lines.extend([
            "  macOS, also:  nano ~/.zsh_history".to_string(),
            "                then delete every line of the command there too, and save. Then type:".to_string(),
            "                (cd ~/.zsh_sessions && rm ./*.history*)".to_string(),
            "                This deletes the copies that Terminal keeps for each window (if you typed it exactly so, with the parentheses, an error means that there are none). For bash, type bash in the place of zsh in both lines. In Terminal the bash or zsh line above can open an empty file: these two are needed all the same. If you typed the command in fish, leave both lines out.".to_string(),
        ]);
    }
    lines.extend([
        "Look for the command, never for the secret: typing the secret would put it there again.".to_string(),
        "This does not prove that the secret is gone: your editor, your shell or a backup can hold a copy.".to_string(),
        "Then delete any file you pasted the secret from.".to_string(),
        "Last, close this terminal too: until then the up arrow can bring the command back.".to_string(),
    ]);
    lines
}
