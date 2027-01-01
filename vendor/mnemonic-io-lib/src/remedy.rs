//! The text that tells a person how to take a command, with a secret in it, out of the shell
//! history.
//!
//! **No printed step rewrites, copies, filters or clears the main history.** The scripts that did were
//! faulty in every review: they lost commands that held no secret, or left the secret without a
//! word. A person takes the line out in an editor. fish edits its own history, and asks the person
//! which entries to delete. Only the copies that Terminal on macOS keeps for each window are
//! deleted whole: `nano` on a Mac opens one file at a time, so a copy would be missed.
//!
//! **The text does not promise that the secret is gone.** It says that the safe way is a new
//! secret, gives one line for each shell, and says that copies can stay.
//!
//! Five things the steps rest on:
//!
//! - A shell writes what it holds in memory when it closes, so every other terminal is closed
//!   first.
//! - A running fish does not see what other terminals saved after it started until
//!   `history merge`. That is a line of its own: on the line of `history delete` it would be
//!   listed with the command.
//! - The steps are typed in the terminal in hand, where the command was typed. `unset HISTFILE`
//!   keeps that shell from writing its memory over the edited file when it closes, and it is closed
//!   at the end: until then the up arrow can bring the command back.
//! - In Terminal on macOS each window has a history file of its own, unless the person shares one
//!   history, so `$HISTFILE` can name an empty file there: the main file is opened by its name.
//! - The person searches for the command and never types the secret, which would record it again.

/// The form in which a caller's own pattern writes the space between its words
/// (mnemonic-toolkit). The text shows it as the space.
const CALLERS_BETWEEN: &str = "[^[:alnum:]_./-][^[:alnum:]_./-]*";

/// The block as it is printed, indented to sit inside a refusal: the first line has no
/// indentation of its own, the others six spaces.
///
/// `command` is the words of the command (`me sysw pack`). A caller that hands over a pattern
/// with [`CALLERS_BETWEEN`] between its words is shown with spaces there.
pub fn history_purge_block(command: &str) -> String {
    history_purge_block_on(command, std::env::consts::OS)
}

/// [`history_purge_block`] as it is printed on `system`, a value of [`std::env::consts::OS`].
/// The system is an argument so that every system's text is tested on every system.
pub fn history_purge_block_on(command: &str, system: &str) -> String {
    let shown = command.replace(CALLERS_BETWEEN, " ");
    let mut lines = vec![
        "YOUR SHELL MAY HAVE KEPT THIS COMMAND, WITH THE SECRET, IN ITS HISTORY. If the secret guards real money, the safe way is a new one: copies can stay behind that nobody finds.".to_string(),
        "To take the command out, close every other terminal (tmux and screen sessions too), and in this one type:".to_string(),
        "  bash or zsh:  f=$HISTFILE; unset HISTFILE; nano \"$f\"".to_string(),
        "                then delete every line of the command, and save.".to_string(),
        "  fish:         history merge".to_string(),
        format!("                history delete --contains \"{shown}\""),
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
    lines.join("\n      ")
}
