//! F-687 — **the one rule for the value of `--passphrase`**, on every
//! subcommand that declares it.
//!
//! | value                    | the passphrase is                          | stderr note |
//! |--------------------------|--------------------------------------------|-------------|
//! | absent                   | the empty string (BIP-39 default)          | none        |
//! | `--passphrase-stdin`     | stdin, minus ONE trailing `\n` / `\r\n`    | none        |
//! | `-`                      | stdin, byte-identical to `--passphrase-stdin` | none     |
//! | `@env:VAR`               | `$VAR` minus ONE trailing `\n` / `\r\n`; unset → error naming `VAR`; set-but-empty → the empty passphrase | none |
//! | anything else            | that literal string, verbatim              | one line    |
//!
//! Then a verb that reads goes through [`as_read`], one that makes through
//! [`refuse_unfit`].
//!
//! **One byte rule for the three private forms** ([`strip_one_newline`]).
//! Before F-687, `@env:VAR` was verbatim while stdin stripped a newline, so
//! `PP=$'TREZOR\n'` derived `48efb44f` where the same passphrase on stdin
//! derived `b4e3f5ed`.
//!
//! Before F-687 the rule was re-implemented at each site, and the copies
//! disagreed: `-` was the literal one-character passphrase everywhere, and
//! `@env:VAR` was literal on `silent-payment` while resolving elsewhere — a
//! different wallet at exit 0. Operator ruling 2026-09-25: `-` is stdin and
//! `@env:VAR` is the environment, everywhere; nothing is refused; a literal
//! argv passphrase keeps working and gets one stderr note.
//!
//! **A literal `-` passphrase is no longer expressible on argv.** It still is
//! through `--passphrase-stdin` / `--passphrase -` (pipe a lone `-`) or
//! `@env:VAR`. The same holds for a literal passphrase beginning `@env:`.
//!
//! `--passphrase -` together with `--passphrase-stdin` is refused by clap
//! (`conflicts_with`, exit 64) on every site; [`resolve`] refuses it too, as a
//! backstop, so no caller can ever read stdin twice.

//!
//! ## F-687b (operator rulings 2026-09-25, "1) yes 2) yes 3) yes")
//!
//! 1. The SAME rule governs every password- or passphrase-like secret flag,
//!    through this module (never a copy): `--passphrase`,
//!    `--bip38-passphrase` and `--decrypt-password` ([`SecretFlag`]).
//! 2. A private channel (`-`, the `*-stdin` flag, `@env:VAR`) that yields an
//!    EMPTY value prints one stderr warning ([`empty_warning`]) and proceeds.
//!    A PASSPHRASE that still holds a line break or another control character
//!    prints one stderr warning ([`control_warning`]), on argv too, and proceeds
//!    (hunt p1, `tk-bh1125-ms-parity-companion`; as `ms derive`).
//! 3. When a stdin secret is read and stdin is a terminal, a prompt goes to
//!    stderr first, echo is switched off where the terminal allows it, and one
//!    line is read (a terminal user presses Enter, not Ctrl-D).
//!
//! ## FIX_seed_visible (2026-12-09)
//!
//! A SEED typed at a terminal is always SHOWN (`read_secret_multiline`, no echo
//! change, no signal handlers; `verify-bundle --ms1 -` via [`MS1`], whose
//! [`SecretFlag::hides_typing`] is false). Every PASSPHRASE read above, and the
//! passphrase-candidate list ([`read_passphrase_list`]), keeps echo off.
//! A BIP-129 session token also uses the hidden terminal guard.

use std::io::{Read, Write};

use zeroize::Zeroizing;

use crate::error::ToolkitError;

/// A password- or passphrase-like secret flag that follows this module's rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SecretFlag {
    /// The value flag, e.g. `--passphrase`.
    pub flag: &'static str,
    /// Its boolean stdin twin, e.g. `--passphrase-stdin`.
    pub stdin_flag: &'static str,
    /// What the value is, for the empty warning.
    pub noun: &'static str,
    /// The terminal prompt (ruling 3).
    pub prompt: &'static str,
    /// Does a terminal read of this flag switch echo off? True for the passphrase-type flags;
    /// false for `MS1` (a typed seed is shown; FIX_seed_visible D2).
    pub hides_typing: bool,
}

/// `--passphrase`: BIP-39 (or, on `slip39`, SLIP-39) passphrase.
pub(crate) const PASSPHRASE: SecretFlag = SecretFlag {
    flag: "--passphrase",
    stdin_flag: "--passphrase-stdin",
    noun: "passphrase",
    prompt: "Enter passphrase: ",
    hides_typing: true,
};

/// `convert --bip38-passphrase`: the BIP-38 Scrypt passphrase.
pub(crate) const BIP38_PASSPHRASE: SecretFlag = SecretFlag {
    flag: "--bip38-passphrase",
    stdin_flag: "--bip38-passphrase-stdin",
    noun: "BIP-38 passphrase",
    prompt: "Enter BIP-38 passphrase: ",
    hides_typing: true,
};

/// `verify-bundle --ms1 -` (F-689): read through [`read_stdin_raw`] so a
/// terminal gets the same prompt and one-line read; what is typed is SHOWN
/// (`hides_typing` false; FIX_seed_visible). Not an argv/`@env:` flag of
/// this module (its empty value is refused, not warned).
pub(crate) const MS1: SecretFlag = SecretFlag {
    flag: "--ms1",
    stdin_flag: "--ms1 -",
    noun: "ms1",
    prompt: "Enter ms1: ",
    hides_typing: false,
};

/// `import-wallet` / `electrum-decrypt --decrypt-password`.
pub(crate) const DECRYPT_PASSWORD: SecretFlag = SecretFlag {
    flag: "--decrypt-password",
    stdin_flag: "--decrypt-password-stdin",
    noun: "decryption password",
    prompt: "Enter decryption password: ",
    hides_typing: true,
};

/// Where the value of `--passphrase` comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PassphraseSource {
    /// Neither `--passphrase` nor `--passphrase-stdin`.
    Absent,
    /// `--passphrase-stdin`, or `--passphrase -`.
    Stdin,
    /// `--passphrase @env:VAR`.
    Env,
    /// Any other `--passphrase` value: the passphrase itself, on argv.
    Argv,
}

/// Classify. Pure: reads nothing, resolves nothing.
pub(crate) fn source(value: Option<&str>, stdin_flag: bool) -> PassphraseSource {
    if stdin_flag {
        return PassphraseSource::Stdin;
    }
    match value {
        None => PassphraseSource::Absent,
        Some("-") => PassphraseSource::Stdin,
        Some(v) if crate::env_sentinel::is_private_ref(v) => PassphraseSource::Env,
        Some(_) => PassphraseSource::Argv,
    }
}

/// Does the passphrase consume stdin? Every single-stdin guard asks THIS,
/// never `args.passphrase_stdin` alone — otherwise `--passphrase -` beside
/// `--from phrase=-` would read stdin twice.
pub(crate) fn reads_stdin(value: Option<&str>, stdin_flag: bool) -> bool {
    source(value, stdin_flag) == PassphraseSource::Stdin
}

/// How the operator spelled the stdin passphrase channel, for single-stdin
/// refusals: `--passphrase-stdin` or `--passphrase -`. Existing messages keep
/// their `--passphrase-stdin` wording; the `-` form names itself.
pub(crate) fn stdin_spelling(stdin_flag: bool) -> &'static str {
    if stdin_flag {
        "--passphrase-stdin"
    } else {
        "--passphrase -"
    }
}

/// [`stdin_spelling`] for any [`SecretFlag`].
pub(crate) fn stdin_spelling_for(f: &SecretFlag, stdin_flag: bool) -> String {
    if stdin_flag {
        f.stdin_flag.to_string()
    } else {
        format!("{} -", f.flag)
    }
}

/// Is this input PATH really stdin? `-` (FIX_in_dash_stdin, §6j J1),
/// `/dev/stdin`, `/dev/fd/0` and `/proc/self/fd/0` by name, and on Unix anything that resolves to the same
/// file as fd 0 (same device + inode, fd 0 identified by `fstat` on fd 0
/// itself — F-687e). Opening such a path reads the SAME
/// stream as a stdin passphrase, so it counts as a second stdin reader —
/// before F-687 fold 1, `silent-payment --secret-file /dev/stdin
/// --passphrase -` let the secret read drain stdin and derived with the EMPTY
/// passphrase at exit 0 (review M1).
pub(crate) fn path_is_stdin(path: &std::path::Path) -> bool {
    if matches!(
        path.to_str(),
        Some("-" | "/dev/stdin" | "/dev/fd/0" | "/proc/self/fd/0")
    ) {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        // F-687e: identify fd 0 by fstat-ing fd 0 ITSELF (a dup of it), never
        // by stat-ing "/dev/stdin". On macOS `/dev/stdin` is a symlink into
        // the fdesc filesystem, and stat of that node does not report the
        // dev/ino of the file fd 0 is open on, so a `< seed.txt` redirect was
        // not recognised and `--secret-file seed.txt --passphrase -` derived a
        // wallet from the file's bytes as the passphrase (CI run 36188069667,
        // macos-latest). Linux's /proc-backed /dev/stdin hid it.
        use std::os::fd::AsFd;
        let fd0 = std::io::stdin()
            .as_fd()
            .try_clone_to_owned()
            .ok()
            .map(std::fs::File::from);
        if let (Ok(a), Some(Ok(b))) = (std::fs::metadata(path), fd0.map(|f| f.metadata())) {
            return a.dev() == b.dev() && a.ino() == b.ino();
        }
    }
    false
}

/// One stdin per invocation: refuse when more than one of `readers` (each a
/// `(reads_stdin, name)` pair) consumes stdin. The second reader would
/// otherwise see an empty stream — for a passphrase, silently the empty
/// passphrase, i.e. a different wallet.
pub(crate) fn refuse_second_stdin(readers: &[(bool, &str)]) -> Result<(), ToolkitError> {
    let names: Vec<&str> = readers
        .iter()
        .filter(|(r, _)| *r)
        .map(|(_, n)| *n)
        .collect();
    if names.len() > 1 {
        return Err(ToolkitError::Usage(format!(
            "{} all read stdin; only one input can come from stdin per invocation",
            names.join(" and ")
        )));
    }
    Ok(())
}

/// The note printed once for a literal argv value of `f`. Never carries the
/// value. For `--passphrase` it is byte-identical to ms's `ARGV_NOTE`.
pub(crate) fn argv_note(f: &SecretFlag) -> String {
    format!(
        "warning: secret material on argv ({flag}) \u{2014} read it privately with \
         {flag} - or {stdin} (stdin), or {flag} @env:VAR (environment variable)",
        flag = f.flag,
        stdin = f.stdin_flag
    )
}

/// Emit [`argv_note`] iff the value of `f` is literal on argv. Best-effort,
/// like every advisory: a closed stderr is not an error.
pub(crate) fn emit_argv_note_for<E: Write>(
    f: &SecretFlag,
    value: Option<&str>,
    stdin_flag: bool,
    stderr: &mut E,
) {
    if source(value, stdin_flag) == PassphraseSource::Argv {
        let _ = writeln!(stderr, "{}", argv_note(f));
        let judged = *f == PASSPHRASE && JUDGED.with(|m| m.get());
        let warning = value.and_then(|v| unseen_warning(f, "the command line", "", v, false));
        if let Some(w) = warning.filter(|_| !judged) {
            let _ = writeln!(stderr, "{w}");
        }
    }
}

/// [`emit_argv_note_for`] for `--passphrase`.
pub(crate) fn emit_argv_note<E: Write>(value: Option<&str>, stdin_flag: bool, stderr: &mut E) {
    emit_argv_note_for(&PASSPHRASE, value, stdin_flag, stderr)
}

/// Ruling 2: the one line printed when a PRIVATE channel yields an empty
/// value. `origin` is `stdin` or `environment variable VAR`. Byte-identical
/// to ms's `empty_warning`.
pub(crate) fn empty_warning(f: &SecretFlag, origin: &str) -> String {
    format!(
        "warning: {} from {origin} is empty; proceeding with the EMPTY {}",
        f.flag, f.noun
    )
}

/// Print [`empty_warning`] iff `value` is empty. Goes to the PROCESS stderr:
/// it is emitted at the one place each value is read, which is below the
/// layer that carries a `stderr` writer on some paths (`@env:` pre-passes).
fn warn_if_empty(f: &SecretFlag, origin: &str, value: &str) {
    if value.is_empty() {
        let _ = writeln!(std::io::stderr(), "{}", empty_warning(f, origin));
    }
}

/// The line for a passphrase that still holds a line break (or another control
/// character) after the one trailing line end is gone: a file with an extra empty
/// line, or with two lines. It is the passphrase (uniformity spec §6j J4, step
/// 1), and it opens another wallet than the text without it. As `ms derive` says
/// it; the value is not shown.
fn control_warning(f: &SecretFlag, origin: &str, after: &str, removed: bool) -> String {
    format!(
        "warning: {} from {origin} contains a line break or another control character{after}; {} is \
         used exactly as it is, and it opens another wallet than without it. Most wallets cannot \
         type it: check for an extra blank line or a second line",
        f.flag,
        subject(removed)
    )
}

/// What a warning calls the value it says is used: after [`as_read`] removed
/// something, only the rest of it is.
fn subject(removed: bool) -> &'static str {
    if removed {
        "what is left"
    } else {
        "it"
    }
}

thread_local! {
    /// Set by a verb whose `--passphrase` is judged after it is read
    /// ([`refuse_unfit`], [`as_read`]), so no line says before it that the value
    /// is used as it is.
    static JUDGED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Set when this run read its `--passphrase` at a terminal prompt.
    static TYPED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether this run's `--passphrase` was typed at the prompt, which asks once.
pub(crate) fn typed_at_a_prompt() -> bool {
    TYPED.with(std::cell::Cell::get)
}

/// Say that the running verb makes something with its `--passphrase` ([`JUDGED`]).
pub(crate) fn making_verb() {
    JUDGED.with(|m| m.set(true));
}

/// Say that the running verb reads its `--passphrase` through [`as_read`].
pub(crate) fn reading_verb() {
    JUDGED.with(|m| m.set(true));
}

/// The warning for a value that holds what cannot be seen: [`control_warning`]
/// for a control character, else the character by name and place. Passphrases
/// only: a wrong decryption password opens nothing.
fn unseen_warning(
    f: &SecretFlag,
    origin: &str,
    after: &str,
    value: &str,
    removed: bool,
) -> Option<String> {
    if *f == DECRYPT_PASSWORD {
        return None;
    }
    if value.chars().any(char::is_control) {
        return Some(control_warning(f, origin, after, removed));
    }
    let what = first_unseen(value)?;
    Some(format!(
        "warning: {} from {origin} contains {what}; {} is used exactly as it is, and it opens \
         another wallet than without that character",
        f.flag,
        subject(removed)
    ))
}

/// Print [`unseen_warning`] if it applies. To the PROCESS stderr, like
/// [`warn_if_empty`].
fn warn_if_unseen(f: &SecretFlag, origin: &str, value: &str) {
    if *f == PASSPHRASE && JUDGED.with(|m| m.get()) {
        return;
    }
    let after = " (after removing one trailing line end)";
    if let Some(w) = unseen_warning(f, origin, after, value, false) {
        let _ = writeln!(std::io::stderr(), "{w}");
    }
}

/// The same line for a `--passphrase` that a making verb takes as a BIP-38
/// password, which [`refuse_unfit`] does not judge.
pub(crate) fn warn_unseen<E: Write>(
    origin: Option<&PassphraseOrigin>,
    value: &str,
    stderr: &mut E,
) {
    if let Some(w) = origin.and_then(|o| unseen_warning(&PASSPHRASE, &o.from, "", value, false)) {
        let _ = writeln!(stderr, "{w}");
    }
}

/// Remove exactly ONE trailing `\n` (and a `\r` before it), nothing else.
/// The one byte rule for every private passphrase channel — stdin
/// (`--passphrase-stdin`, `--passphrase -`) and `@env:VAR` — because shells,
/// editors and `echo` add that newline and it is never meant. A second
/// newline, interior newlines and all other whitespace are kept: a passphrase
/// differing by one byte is a different wallet.
pub(crate) fn strip_one_newline(s: &mut String) {
    if s.ends_with('\n') {
        s.pop();
        if s.ends_with('\r') {
            s.pop();
        }
    }
}

/// Where a `--passphrase` came from and how to give none there, for
/// [`refuse_unfit`]. Taken from the flags AS WRITTEN, before `@env:` or
/// stdin is resolved.
pub(crate) struct PassphraseOrigin {
    from: String,
    none: &'static str,
}

/// [`PassphraseOrigin`] of the flags as written; `None` when no passphrase is given.
pub(crate) fn origin(value: Option<&str>, stdin_flag: bool) -> Option<PassphraseOrigin> {
    let flag = if stdin_flag {
        "leave out --passphrase-stdin"
    } else {
        "leave out --passphrase"
    };
    let (from, none) = match source(value, stdin_flag) {
        PassphraseSource::Absent => return None,
        PassphraseSource::Stdin if stdin_is_terminal() => {
            ("the prompt".to_owned(), "answer with an empty line")
        }
        PassphraseSource::Stdin => ("stdin".to_owned(), flag),
        PassphraseSource::Env => (ref_origin(value.unwrap_or("")), flag),
        PassphraseSource::Argv => ("the command line".to_owned(), flag),
    };
    Some(PassphraseOrigin { from, none })
}

/// The name of a character that a reader of the paper or the screen cannot see,
/// or cannot tell from a plain space; `None` for every other one. By hand: the
/// control characters, the format characters and the other characters without a
/// shape of their own (Unicode's Default_Ignorable_Code_Point), and the spaces.
fn unseen(c: char) -> Option<String> {
    let name = match c {
        '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}' => return Some("a line break".into()),
        '\t' => return Some("a tab".into()),
        c if c.is_control() => "a control character",
        '\u{a0}' => "a no-break space",
        '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}' => {
            "a space that is not the plain one"
        }
        '\u{ad}' => "a soft hyphen",
        '\u{200b}' => "a zero-width space",
        '\u{2060}' => "a word joiner",
        '\u{feff}' => "a byte-order mark",
        '\u{34f}'
        | '\u{61c}'
        | '\u{115f}'
        | '\u{1160}'
        | '\u{17b4}'
        | '\u{17b5}'
        | '\u{180b}'..='\u{180f}'
        | '\u{200c}'..='\u{200f}'
        | '\u{202a}'..='\u{202e}'
        | '\u{2061}'..='\u{206f}'
        | '\u{3164}'
        | '\u{fe00}'..='\u{fe0f}'
        | '\u{ffa0}'
        | '\u{fff9}'..='\u{fffb}'
        | '\u{e0000}'..='\u{e0fff}' => "an invisible character",
        _ => return None,
    };
    Some(format!("{name} (U+{:04X})", u32::from(c)))
}

/// The first character of `value` that [`unseen`] names: "NAME at character N".
fn first_unseen(value: &str) -> Option<String> {
    (1..)
        .zip(value.chars())
        .find_map(|(n, c)| Some(format!("{} at character {n}", unseen(c)?)))
}

/// Whether a line of a candidate list holds what its reader cannot see: a space
/// at an end, or a character that [`unseen`] names.
pub(crate) fn line_holds_unseen(line: &str) -> bool {
    line.starts_with(' ') || line.ends_with(' ') || first_unseen(line).is_some()
}

/// The most characters a passphrase has that something is made with.
const MOST: usize = 100;

/// What takes `pass` out of the 1 to [`MOST`] printable ASCII characters. The
/// character is not shown (it is part of the secret), only its place.
pub(crate) fn over_limit(pass: &str) -> Option<String> {
    let bad = (1..)
        .zip(pass.chars())
        .find(|(_, c)| !matches!(c, ' '..='~'));
    match bad {
        Some((n, c)) => Some(format!(
            "holds {} at character {n}",
            unseen(c).unwrap_or_else(|| "a character that is not ASCII".into())
        )),
        None if pass.len() > MOST => Some(format!("is longer than {MOST} characters")),
        None => None,
    }
}

/// `pass` without the line ends at its end, and that without the spaces, tabs
/// and byte-order marks at both ends (uniformity spec §6j J4). A space is U+0009
/// or a character whose NFKD form is exactly U+0020, judged before NFKD, so a
/// leading U+00B4 is not one.
fn ends(pass: &str) -> (&str, &str) {
    // Judged without any line end at the end: the channel took one off, and a
    // second one (or one in an argument) must not hide the space before it.
    let mut line = pass;
    while let Some(s) = line.strip_suffix('\n') {
        line = s.strip_suffix('\r').unwrap_or(s);
    }
    let kept = line.trim_matches(|c| {
        matches!(
            c,
            '\t' | ' ' | '\u{a0}' | '\u{2000}'
                ..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
        )
    });
    (line, kept)
}

/// Whether `pass` begins or ends with a character that [`as_read`] removes.
pub(crate) fn has_edge(pass: &str) -> bool {
    let (line, kept) = ends(pass);
    kept.len() != line.len()
}

/// The refusal of a passphrase that holds only spaces, tabs or a byte-order mark.
fn only_text(o: &PassphraseOrigin) -> String {
    format!(
        "the passphrase from {} held only spaces, tabs or a byte-order mark. To use them as the \
         passphrase, give --passphrase-exact; for no passphrase, {}.",
        o.from, o.none
    )
}

/// A verb that READS a passphrase (uniformity spec §6j J4): the spaces, tabs
/// and byte-order marks at its ends are removed, with a note, unless `exact`;
/// one that holds nothing else is refused. The line ends left at its end stay.
/// Then the warning for what cannot be seen, on what is left. Returns the
/// passphrase to use and whether something was removed.
pub(crate) fn as_read<E: Write>(
    origin: Option<&PassphraseOrigin>,
    exact: bool,
    pass: Zeroizing<String>,
    stderr: &mut E,
) -> Result<(Zeroizing<String>, bool), ToolkitError> {
    let Some(o) = origin else {
        return Ok((pass, false));
    };
    let removed = !exact && has_edge(&pass);
    let pass = if removed {
        let (line, kept) = ends(&pass);
        if kept.is_empty() {
            return Err(ToolkitError::Refused(only_text(o)));
        }
        // One allocation of the final size: no copy is left behind unwiped.
        let mut left = Zeroizing::new(String::with_capacity(pass.len()));
        left.push_str(kept);
        left.push_str(&pass[line.len()..]);
        let _ = writeln!(
            stderr,
            "mnemonic: the passphrase from {} began or ended with spaces, tabs or a byte-order \
             mark; they were removed. If they are part of the passphrase, give --passphrase-exact; \
             it then keeps them on every passphrase of this command.",
            o.from
        );
        left
    } else {
        pass
    };
    let from = if o.from == "the prompt" {
        "stdin"
    } else {
        &o.from
    };
    let after = if o.from == "the command line" {
        ""
    } else {
        " (after removing one trailing line end)"
    };
    if let Some(w) = unseen_warning(&PASSPHRASE, from, after, &pass, removed) {
        let _ = writeln!(stderr, "{w}");
    }
    Ok((pass, removed))
}

/// [`resolve_or_empty`] for a verb that reads: [`as_read`] on the result, with
/// the origin taken from the flags as written.
pub(crate) fn resolve_for_reading<R: Read + ?Sized, E: Write>(
    value: Option<&str>,
    stdin_flag: bool,
    exact: bool,
    stdin: &mut R,
    stderr: &mut E,
) -> Result<(Zeroizing<String>, bool), ToolkitError> {
    let from = origin(value, stdin_flag);
    let pass = resolve_or_empty(value, stdin_flag, stdin)?;
    as_read(from.as_ref(), exact, pass, stderr)
}

/// [`origin`] for a verb where one passphrase source is mandatory, so "leave the
/// flag out" is no remedy.
pub(crate) fn origin_of_mandatory(
    value: Option<&str>,
    stdin_flag: bool,
) -> Option<PassphraseOrigin> {
    let mut o = origin(value, stdin_flag)?;
    o.none = match o.from.as_str() {
        "the prompt" => o.none,
        // Stdin and `@env:VAR` can hold an empty value. A descriptor that
        // holds one is refused as holding nothing, so it gets the command
        // line's remedy.
        from if from == "the command line" || from.starts_with("descriptor ") => {
            "give --passphrase \"\""
        }
        _ => "give an empty value",
    };
    Some(o)
}

/// The note of a verb that made something a later reading command needs
/// `--passphrase-exact` for.
pub(crate) fn say_edge_made<E: Write>(pass: &str, stderr: &mut E) {
    if has_edge(pass) {
        let _ = writeln!(
            stderr,
            "note: this passphrase begins or ends with spaces, tabs or a byte-order mark. Write \
             that down with it. Every command that reads it needs --passphrase-exact; without that \
             flag those characters are removed, and another wallet opens."
        );
    }
}

/// A verb that MAKES something with a passphrase refuses (exit 8, constellation
/// uniformity spec §6j J4):
/// - one outside 1 to 100 printable ASCII characters (ruling of 2026-11-23): it
///   cannot be stamped or typed everywhere, and a character that nobody sees
///   opens another wallet. No flag lifts this. An empty one is no passphrase;
/// - one that begins or ends with a space, or holds nothing else, unless `exact`
///   (`--passphrase-exact`): nobody can see that space.
///
/// The verbs that READ a passphrase read it through [`as_read`] and do not call
/// this. No text shows the passphrase.
pub(crate) fn refuse_unfit(
    origin: Option<&PassphraseOrigin>,
    exact: bool,
    pass: &str,
) -> Result<(), ToolkitError> {
    let Some(o) = origin else {
        return Ok(());
    };
    if let Some(fault) = over_limit(pass) {
        return Err(ToolkitError::Refused(format!(
            "the passphrase from {} {fault}, so it was not used. A command that makes something \
             takes a passphrase of 1 to {MOST} printable ASCII characters: letters, digits, \
             punctuation and spaces. The commands that read what was made with another one still \
             take it: `restore`, `verify-bundle`, `slip39 combine` and `xpub-search`. None of \
             them gives a private key, a BIP-85 child or a silent-payment address: if you made one \
             of those with this passphrase, the release 0.113.1 of mnemonic makes it again.",
            o.from
        )));
    }
    refuse_edge_space(Some(o), exact, pass)
}

/// The second half of [`refuse_unfit`], alone for the one source whose wallet no
/// reading verb opens (an Electrum seed, `addresses`): only edge spaces, tabs and
/// byte-order marks are refused there ([`ends`]).
pub(crate) fn refuse_edge_space(
    origin: Option<&PassphraseOrigin>,
    exact: bool,
    pass: &str,
) -> Result<(), ToolkitError> {
    let Some(o) = origin.filter(|_| !exact) else {
        return Ok(());
    };
    let (line, kept) = ends(pass);
    if kept.len() == line.len() {
        return Ok(());
    }
    Err(ToolkitError::Refused(if kept.is_empty() {
        only_text(o)
    } else {
        format!(
            "the passphrase from {} begins or ends with spaces, tabs or a byte-order mark, so it \
             was not used. Remove them; or, if they are part of the passphrase, give \
             --passphrase-exact, here and every time this passphrase is read.",
            o.from
        )
    }))
}

/// Resolve `--passphrase @env:VAR`: the variable's value under the stdin
/// byte rule ([`strip_one_newline`]). Unset / invalid name → the toolkit's
/// `EnvVarMissing` error naming `VAR`. Every subcommand's `@env:` pre-pass
/// calls THIS for `--passphrase` — never `resolve_env_var_sentinel` directly,
/// which is verbatim and serves the other secret flags.
pub(crate) fn resolve_env(value: &str) -> Result<String, ToolkitError> {
    resolve_env_for(&PASSPHRASE, value)
}

/// [`resolve_env`] for any [`SecretFlag`]; warns once if the value is empty.
pub(crate) fn resolve_env_for(f: &SecretFlag, value: &str) -> Result<String, ToolkitError> {
    let mut v = crate::env_sentinel::resolve_env_var_sentinel(value, f.flag)?;
    if !crate::fd_ref::is_fd_ref(value) {
        // `@fd:N` has lost its one line end already.
        strip_one_newline(&mut v);
    }
    let origin = ref_origin(value);
    warn_if_empty(f, &origin, &v);
    warn_if_unseen(f, &origin, &v);
    Ok(v)
}

/// Where an `@env:VAR` or `@fd:N` value comes from, for the lines that name it.
fn ref_origin(value: &str) -> String {
    match value.strip_prefix("@fd:") {
        Some(n) => format!("descriptor {n}"),
        None => format!(
            "environment variable {}",
            value.strip_prefix("@env:").unwrap_or(value)
        ),
    }
}

/// Is the PROCESS stdin a terminal? Never in unit tests (`cfg(test)`), whose
/// readers are in-memory cursors even when `cargo test` runs on a terminal.
fn stdin_is_terminal() -> bool {
    use std::io::IsTerminal;
    !cfg!(test) && std::io::stdin().is_terminal()
}

/// A terminal-mode guard on fd 0 for the life of the guard (Unix). It always saves the mode
/// and arms the signal handlers; echo goes off only when asked to hide (`hide`), with `ECHONL`
/// keeping the Enter visible so the cursor moves on without showing the secret. The saved mode
/// is restored on drop (including on an error return) AND, while the guard is live, by a
/// handler for SIGINT/SIGTERM/SIGHUP/SIGQUIT that restores the mode, resets the signal to its
/// default and re-raises it, so Ctrl-C at the prompt (or during the type-ahead drain) exits
/// with the conventional signal status and a working terminal. A signal the process inherited
/// as IGNORED stays ignored.
struct TermGuard {
    #[cfg(unix)]
    saved: Option<libc::termios>,
    #[cfg(unix)]
    old_actions: Option<[libc::sigaction; 4]>,
}

#[cfg(unix)]
mod echo_signal {
    use std::sync::atomic::{AtomicBool, Ordering};

    /// The mode to restore from the handler. Written BEFORE `ACTIVE` is set
    /// and read only while it is set.
    static mut SAVED: std::mem::MaybeUninit<libc::termios> = std::mem::MaybeUninit::uninit();
    static ACTIVE: AtomicBool = AtomicBool::new(false);
    pub(super) const SIGNALS: [libc::c_int; 4] =
        [libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGQUIT];

    /// Async-signal-safe: tcsetattr, signal and raise only.
    extern "C" fn restore_and_reraise(sig: libc::c_int) {
        if ACTIVE.swap(false, Ordering::SeqCst) {
            // SAFETY: SAVED was fully written before ACTIVE was set.
            unsafe {
                libc::tcsetattr(0, libc::TCSANOW, (*std::ptr::addr_of!(SAVED)).as_ptr());
            }
        }
        // SAFETY: default disposition, then deliver the same signal again.
        unsafe {
            libc::signal(sig, libc::SIG_DFL);
            libc::raise(sig);
        }
    }

    /// Install the handlers; returns the previous actions.
    ///
    /// # Safety
    /// Single-threaded use around one prompt at a time.
    pub(super) unsafe fn arm(saved: &libc::termios) -> [libc::sigaction; 4] {
        (*std::ptr::addr_of_mut!(SAVED)).write(*saved);
        ACTIVE.store(true, Ordering::SeqCst);
        let mut old: [libc::sigaction; 4] = std::mem::zeroed();
        for (i, s) in SIGNALS.iter().enumerate() {
            libc::sigaction(*s, std::ptr::null(), &mut old[i]);
            if old[i].sa_sigaction == libc::SIG_IGN {
                continue;
            }
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = restore_and_reraise as extern "C" fn(libc::c_int) as usize;
            libc::sigemptyset(&mut sa.sa_mask);
            libc::sigaction(*s, &sa, std::ptr::null_mut());
        }
        old
    }

    /// Put the previous actions back.
    ///
    /// # Safety
    /// `old` is what [`arm`] returned.
    pub(super) unsafe fn disarm(old: &[libc::sigaction; 4]) {
        ACTIVE.store(false, Ordering::SeqCst);
        for (i, s) in SIGNALS.iter().enumerate() {
            libc::sigaction(*s, &old[i], std::ptr::null_mut());
        }
    }
}

impl TermGuard {
    /// `(guard, echo_disabled)`. `hide` false saves the mode and arms the handlers only
    /// (echo_disabled is then false: nothing was switched off).
    fn new(hide: bool) -> (Self, bool) {
        #[cfg(unix)]
        {
            // SAFETY: tcgetattr/tcsetattr on fd 0 with a zeroed, then
            // kernel-filled, termios; the handlers are armed before echo goes
            // off, so no window exists with echo off and no handler.
            unsafe {
                let mut t: libc::termios = std::mem::zeroed();
                if libc::tcgetattr(0, &mut t) == 0 {
                    let saved = t;
                    let old = echo_signal::arm(&saved);
                    if !hide {
                        return (
                            Self {
                                saved: Some(saved),
                                old_actions: Some(old),
                            },
                            false,
                        );
                    }
                    t.c_lflag &= !libc::ECHO;
                    t.c_lflag |= libc::ECHONL;
                    if libc::tcsetattr(0, libc::TCSANOW, &t) == 0 {
                        return (
                            Self {
                                saved: Some(saved),
                                old_actions: Some(old),
                            },
                            true,
                        );
                    }
                    echo_signal::disarm(&old);
                }
            }
            (
                Self {
                    saved: None,
                    old_actions: None,
                },
                false,
            )
        }
        #[cfg(not(unix))]
        {
            let _ = hide;
            (Self {}, false)
        }
    }
}

impl Drop for TermGuard {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            if let Some(t) = self.saved.take() {
                // SAFETY: restores the attributes read in `new`. Restore
                // FIRST, then disarm: a signal in between restores again.
                unsafe {
                    libc::tcsetattr(0, libc::TCSANOW, &t);
                }
            }
            if let Some(old) = self.old_actions.take() {
                // SAFETY: `old` came from `arm`.
                unsafe { echo_signal::disarm(&old) };
            }
        }
    }
}

/// F-687c (operator ruling 2026-09-25: "Yes to the paste question but print
/// what was dropped on stderr"). On the TERMINAL path only, after the
/// prompted line is read and while the prompt's mode (echo off for a passphrase, signal
/// handlers armed) is still in force: read whatever input is already
/// pending, so a multi-line paste or type-ahead is not left for the shell to
/// run (and record in its history). What is read is printed on stderr under a
/// clear label, then the input queue is flushed. Nothing pending → no output.
///
/// The queue is read in non-canonical mode (`VMIN = 0`, `VTIME = 1`: each
/// read waits at most 0.1 s), so a partial last line and input still arriving
/// from a paste are both caught, and the read ends 0.1 s after input stops.
/// `ISIG` stays on, so Ctrl-C during the drain is still handled by the armed
/// handler, which restores the ORIGINAL mode. The prompt's mode is restored
/// before returning; `TermGuard`'s drop then restores the original.
#[cfg(unix)]
fn drain_pending_input(noun: &str, hides_typing: bool) {
    use std::io::Write as _;
    // SAFETY: tcgetattr/tcsetattr/read/tcflush on fd 0 with buffers we own.
    unsafe {
        let mut prompt_mode: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(0, &mut prompt_mode) != 0 {
            return;
        }
        let mut raw = prompt_mode;
        raw.c_lflag &= !libc::ICANON;
        raw.c_cc[libc::VMIN] = 0;
        raw.c_cc[libc::VTIME] = 1;
        if libc::tcsetattr(0, libc::TCSANOW, &raw) != 0 {
            return;
        }
        let mut got: Zeroizing<Vec<u8>> = Zeroizing::new(Vec::new());
        let mut chunk = [0u8; 256];
        loop {
            let n = libc::read(0, chunk.as_mut_ptr().cast(), chunk.len());
            if n > 0 {
                got.extend_from_slice(&chunk[..n as usize]);
                if got.len() < 1 << 20 {
                    continue;
                }
            } else if n < 0
                && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted
            {
                continue;
            }
            break;
        }
        // Belt and braces: nothing is left for the shell.
        libc::tcflush(0, libc::TCIFLUSH);
        chunk.iter_mut().for_each(|b| *b = 0);
        libc::tcsetattr(0, libc::TCSANOW, &prompt_mode);
        if got.is_empty() {
            return;
        }
        // F-687d: a MASKED preview per line, never the full text.
        let _ = write!(
            std::io::stderr(),
            "{}",
            drain_note(noun, hides_typing, &got)
        );
    }
}

/// F-687d, as changed by pp-s2-4 (architect-secret-mn-decisions-1124 T6) and
/// FIX_seed_visible D6: the one-line note for input discarded after a terminal
/// prompt. It states how many lines were discarded and shows none of their
/// text: not a masked head, not a word or character count. It ends
/// `; not shown` only for a noun read hidden (every noun but `ms1`, whose read
/// shows the typing). Pinned by `drain_preview.json` (the same golden
/// `mnemonic-secret` carries).
pub(crate) fn drain_note(noun: &str, hides_typing: bool, got: &[u8]) -> String {
    let text = String::from_utf8_lossy(got);
    let body = text.strip_suffix('\n').unwrap_or(&text);
    let n = body.split('\n').count();
    let shown = if hides_typing { "; not shown" } else { "" };
    format!("note: discarded {n} line(s) typed after the {noun} (not run, not used{shown})\n")
}

/// pp-s2-1: wipe a passphrase held in a plain `Option<String>` (a clap field
/// or the resolved copy in a cloned args struct). Called from the `Drop` impls
/// of the four args structs that carry one.
pub(crate) fn scrub_passphrase(slot: &mut Option<String>) {
    use zeroize::Zeroize;
    if let Some(p) = slot.as_mut() {
        p.zeroize();
    }
}

/// Read ONE line (up to and including the first `\n`, or EOF) byte by byte,
/// so nothing past the line is consumed.
fn read_line<R: Read + ?Sized>(stdin: &mut R, buf: &mut Vec<u8>) -> std::io::Result<()> {
    let mut b = [0u8; 1];
    loop {
        match stdin.read(&mut b) {
            Ok(0) => return Ok(()),
            Ok(_) => {
                buf.push(b[0]);
                if b[0] == b'\n' {
                    return Ok(());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
}

/// The prompt for the passphrase-candidate list read from a terminal. When echo cannot be hidden
/// the run goes on and says so, like the passphrase prompts do ("(input will be visible)"); it
/// never refuses.
fn passphrase_list_prompt(hidden: bool) -> &'static str {
    if hidden {
        "Enter passphrase candidates (hidden); finish with EOF on a new line."
    } else {
        "Enter passphrase candidates (input will be visible); finish with EOF on a new line."
    }
}

/// The prompt for a seed read from a terminal (FIX_seed_visible D1): no "hidden", no "(input will
/// be visible)"; the typing is shown and the terminal's mode is never touched.
const SEED_PROMPT: &str = "Enter seed input; finish with EOF on a new line.";

/// Keep every allocation under a wipe guard, including buffers retired on growth.
/// Read directly into guarded scratch space instead of a growing String.
pub(crate) fn read_secret_to_end<R: Read + ?Sized>(
    stdin: &mut R,
) -> std::io::Result<Zeroizing<String>> {
    use std::io::{Error, ErrorKind};

    let mut scratch = Zeroizing::new([0u8; 4096]);
    let mut bytes = Zeroizing::new(Vec::new());
    loop {
        let n = match stdin.read(&mut scratch[..]) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        if bytes.capacity() - bytes.len() < n {
            // Allocate before copying. Growing the existing Vec could free its
            // previous allocation before Zeroizing gets a chance to wipe it.
            let mut next = Zeroizing::new(Vec::new());
            let needed = bytes.len().saturating_add(n);
            next.try_reserve_exact(needed.max(bytes.capacity().saturating_mul(2)))
                .map_err(|_| Error::from(ErrorKind::OutOfMemory))?;
            next.extend_from_slice(&bytes);
            bytes = next;
        }
        bytes.extend_from_slice(&scratch[..n]);
    }
    String::from_utf8(std::mem::take(&mut *bytes))
        .map(Zeroizing::new)
        .map_err(|e| {
            let _scrub = Zeroizing::new(e.into_bytes());
            Error::new(ErrorKind::InvalidData, "stream did not contain valid UTF-8")
        })
}

/// A seed (or other secret that may span lines) read from stdin to EOF. On a TERMINAL the D1
/// prompt goes to stderr and the typing is SHOWN: the terminal's mode is left alone (no echo
/// change, no signal handlers). A pipe or file is read to EOF as before. The bytes are returned
/// untouched; callers trim. (FIX_seed_visible 2026-12-09; before it, codex-tk-echo, 2026-12-03,
/// hid the typing.)
pub(crate) fn read_secret_multiline<R: Read + ?Sized>(
    stdin: &mut R,
) -> Result<Zeroizing<String>, ToolkitError> {
    read_secret_multiline_with(
        stdin,
        stdin_is_terminal(),
        &mut std::io::stderr(),
        SEED_PROMPT,
    )
}

pub(crate) fn read_nostr_key<R: Read + ?Sized>(
    stdin: &mut R,
) -> Result<Zeroizing<String>, ToolkitError> {
    let raw = read_secret_multiline_with(
        stdin,
        stdin_is_terminal(),
        &mut std::io::stderr(),
        "Enter Nostr secret key (typing is visible); finish with EOF on a new line.",
    )?;
    Ok(Zeroizing::new(raw.trim().to_owned()))
}

const CARD_PROMPT: &str = "Enter card strings, one per line; finish with EOF on a new line.";

pub(crate) fn read_card_lines<R: Read + ?Sized>(
    stdin: &mut R,
) -> Result<Zeroizing<String>, ToolkitError> {
    read_secret_multiline_with(
        stdin,
        stdin_is_terminal(),
        &mut std::io::stderr(),
        CARD_PROMPT,
    )
}

/// [`read_secret_multiline`] with its two environment inputs passed in, so a test can pin the
/// terminal branch. It has no echo parameter, so a seed read cannot hide by construction.
/// `diag` receives the prompt.
fn read_secret_multiline_with<R, W>(
    stdin: &mut R,
    is_terminal: bool,
    diag: &mut W,
    prompt: &str,
) -> Result<Zeroizing<String>, ToolkitError>
where
    R: Read + ?Sized,
    W: std::io::Write + ?Sized,
{
    if is_terminal {
        let _ = writeln!(diag, "{prompt}");
    }
    read_secret_to_end(stdin).map_err(|e| crate::error::read_error("stdin read", e))
}

/// A list of PASSPHRASES (`xpub-search passphrase-of-xpub --passphrase-candidates-file -`) read
/// from stdin to EOF. This is today's hidden multi-line read, unchanged (FIX_seed_visible D3):
/// on a TERMINAL, echo is switched off before the prompt is shown and stays off for the whole
/// read (the guard also restores it on Ctrl-C and on an error return); if echo cannot be hidden
/// the prompt says "(input will be visible)" and the read goes on. A pipe or file is read to EOF
/// as before.
pub(crate) fn read_passphrase_list<R: Read + ?Sized>(
    stdin: &mut R,
) -> Result<Zeroizing<String>, ToolkitError> {
    read_passphrase_list_with(
        stdin,
        stdin_is_terminal(),
        || TermGuard::new(true),
        &mut std::io::stderr(),
    )
}

/// [`read_passphrase_list`] with its three environment inputs passed in, so a test can pin the
/// branch a terminal that refuses `tcsetattr` takes: `echo_off` returns `(guard, hidden)`; when
/// `hidden` is false the prompt says "(input will be visible)" and the read goes on (warn, never
/// refuse; Brian's grade ruling for codex-tk-echo). `diag` receives the prompt.
fn read_passphrase_list_with<R, G, W>(
    stdin: &mut R,
    is_terminal: bool,
    echo_off: impl FnOnce() -> (G, bool),
    diag: &mut W,
) -> Result<Zeroizing<String>, ToolkitError>
where
    R: Read + ?Sized,
    W: std::io::Write + ?Sized,
{
    let _echo = if is_terminal {
        let (guard, hidden) = echo_off();
        let _ = writeln!(diag, "{}", passphrase_list_prompt(hidden));
        Some(guard)
    } else {
        None
    };
    read_secret_to_end(stdin).map_err(|e| crate::error::read_error("stdin read", e))
}

/// The prompt for a BIP-129 session token read from a terminal: same house style as
/// [`passphrase_list_prompt`]. A terminal that cannot hide input warns and the run goes on.
fn bsms_token_prompt(hidden: bool) -> &'static str {
    if hidden {
        "Enter BSMS token (hidden); finish with EOF on a new line."
    } else {
        "Enter BSMS token (input will be visible); finish with EOF on a new line."
    }
}

/// A BIP-129 session token is a decryption secret. Keep the existing EOF
/// convention for both terminals and pipes, with the guard held through EOF.
pub(crate) fn read_bsms_token_stdin<R: Read + ?Sized>(
    stdin: &mut R,
) -> Result<Zeroizing<String>, ToolkitError> {
    let _echo = if stdin_is_terminal() {
        let (guard, hidden) = TermGuard::new(true);
        let _ = writeln!(std::io::stderr(), "{}", bsms_token_prompt(hidden));
        Some(guard)
    } else {
        None
    };
    read_secret_to_end(stdin).map_err(ToolkitError::Io)
}

/// [`read_secret_multiline`], trimmed of surrounding whitespace: the seed as the verbs use it.
pub(crate) fn read_seed_input<R: Read + ?Sized>(
    stdin: &mut R,
) -> Result<Zeroizing<String>, ToolkitError> {
    let raw = read_secret_multiline(stdin)?;
    Ok(Zeroizing::new(raw.trim().to_owned()))
}

/// Read a passphrase from stdin, preserving every byte except ONE trailing
/// `\n` (and a `\r` before it). This is the byte rule `--passphrase-stdin` has
/// always had; `--passphrase -` shares it by calling the same function.
pub(crate) fn read_stdin_passphrase<R: Read + ?Sized>(
    stdin: &mut R,
) -> Result<String, ToolkitError> {
    let typed = read_stdin_secret(&PASSPHRASE, stdin)?;
    TYPED.with(|t| t.set(stdin_is_terminal()));
    Ok(typed)
}

/// [`read_stdin_passphrase`] for any [`SecretFlag`]. On a terminal (ruling
/// 3): prompt on stderr, echo off where possible, read one line. Otherwise
/// read to EOF, no prompt. Warns once if the result is empty (ruling 2).
pub(crate) fn read_stdin_secret<R: Read + ?Sized>(
    f: &SecretFlag,
    stdin: &mut R,
) -> Result<String, ToolkitError> {
    let buf = read_stdin_raw(f, stdin)?;
    warn_if_empty(f, "stdin", &buf);
    warn_if_unseen(f, "stdin", &buf);
    Ok(buf.to_string())
}

/// The reading half of [`read_stdin_secret`], without the empty warning, for
/// a stdin secret whose EMPTY value is refused rather than proceeded with
/// (`verify-bundle --ms1 -`). Terminal: prompt, echo off for a flag that
/// `hides_typing` (the passphrase-type flags; `MS1` shows what is typed), one
/// line; the cursor is moved to a fresh line if the input did not end in one
/// (Ctrl-D at the prompt), so any following message starts on its own line.
/// Pipe: read to EOF. Either way ONE trailing `\n` / `\r\n` is stripped.
pub(crate) fn read_stdin_raw<R: Read + ?Sized>(
    f: &SecretFlag,
    stdin: &mut R,
) -> Result<Zeroizing<String>, ToolkitError> {
    let err = |e: std::io::Error| crate::error::read_error("stdin read", e);
    // wave2 T4: scrub the SCRATCH buffer (passphrase material).
    let mut buf = Zeroizing::new(String::new());
    if stdin_is_terminal() {
        // Always the guard (saves the mode, arms the Ctrl-C restore for the drain); echo goes
        // off only for a flag that hides its typing.
        let (_echo, hidden) = TermGuard::new(f.hides_typing);
        let mut e = std::io::stderr();
        let _ = write!(
            e,
            "{}{}",
            f.prompt,
            if !f.hides_typing || hidden {
                ""
            } else {
                "(input will be visible) "
            }
        );
        let _ = e.flush();
        let mut bytes = Zeroizing::new(Vec::new());
        read_line(stdin, &mut bytes).map_err(err)?;
        if bytes.last() != Some(&b'\n') {
            let _ = writeln!(e);
        }
        #[cfg(unix)]
        drain_pending_input(f.noun, f.hides_typing);
        *buf = String::from_utf8(bytes.to_vec())
            .map_err(|_| ToolkitError::BadInput(format!("{}: stdin is not valid UTF-8", f.flag)))?;
    } else {
        buf = read_secret_to_end(stdin).map_err(err)?;
    }
    strip_one_newline(&mut buf);
    Ok(buf)
}

/// A `--passphrase` handed to a shared helper: either still AS WRITTEN (the
/// helper applies the rule and emits the note), or already RESOLVED by a
/// caller that substituted stdin / expanded `@env:` and emitted the note
/// itself. The resolved form must never go through [`resolve`] again: its
/// value would be re-read as written — `-` as stdin, a second argv note —
/// and, before F-687, `verify-bundle`'s template path re-read an
/// already-drained stdin and derived with the EMPTY passphrase (exit 4, a
/// false NO MATCH, on a matching bundle).
#[derive(Debug, Clone, Copy)]
pub(crate) enum PassphraseArg<'a> {
    AsWritten {
        value: Option<&'a str>,
        stdin_flag: bool,
        /// `--passphrase-exact`.
        exact: bool,
    },
    Resolved {
        value: Option<&'a str>,
        /// The resolution consumed stdin (for the single-stdin guard).
        consumed_stdin: bool,
    },
}

impl PassphraseArg<'_> {
    /// Does (or did) this passphrase consume stdin?
    pub(crate) fn reads_stdin(&self) -> bool {
        match *self {
            PassphraseArg::AsWritten {
                value, stdin_flag, ..
            } => reads_stdin(value, stdin_flag),
            PassphraseArg::Resolved { consumed_stdin, .. } => consumed_stdin,
        }
    }

    /// The spelling to name in a single-stdin refusal.
    pub(crate) fn stdin_spelling(&self) -> &'static str {
        match *self {
            PassphraseArg::AsWritten { stdin_flag, .. } => stdin_spelling(stdin_flag),
            PassphraseArg::Resolved { .. } => "--passphrase-stdin / --passphrase -",
        }
    }

    /// Emit the argv note — only for an AS-WRITTEN literal.
    pub(crate) fn emit_argv_note<E: Write>(&self, stderr: &mut E) {
        if let PassphraseArg::AsWritten {
            value, stdin_flag, ..
        } = *self
        {
            emit_argv_note(value, stdin_flag, stderr);
        }
    }

    /// The passphrase (absent = empty). As written, it is read by a verb that
    /// reads ([`as_read`]); resolved, it is judged already.
    pub(crate) fn resolve_or_empty<R: Read + ?Sized, E: Write>(
        &self,
        stdin: &mut R,
        stderr: &mut E,
    ) -> Result<Zeroizing<String>, ToolkitError> {
        match *self {
            PassphraseArg::AsWritten {
                value,
                stdin_flag,
                exact,
            } => Ok(resolve_for_reading(value, stdin_flag, exact, stdin, stderr)?.0),
            PassphraseArg::Resolved { value, .. } => {
                Ok(Zeroizing::new(value.unwrap_or("").to_string()))
            }
        }
    }
}

/// Resolve `--passphrase` / `--passphrase-stdin` to the passphrase, or `None`
/// when neither was given. Does NOT emit the argv note — callers emit it with
/// [`emit_argv_note`] at the point their other advisories go out, so the
/// stderr order of each subcommand is unchanged.
pub(crate) fn resolve<R: Read + ?Sized>(
    value: Option<&str>,
    stdin_flag: bool,
    stdin: &mut R,
) -> Result<Option<Zeroizing<String>>, ToolkitError> {
    resolve_for(&PASSPHRASE, value, stdin_flag, stdin)
}

/// [`resolve`] for any [`SecretFlag`].
pub(crate) fn resolve_for<R: Read + ?Sized>(
    f: &SecretFlag,
    value: Option<&str>,
    stdin_flag: bool,
    stdin: &mut R,
) -> Result<Option<Zeroizing<String>>, ToolkitError> {
    if stdin_flag && value.is_some() {
        return Err(ToolkitError::Usage(format!(
            "{} and {} cannot both be given (one value, one stdin)",
            f.flag, f.stdin_flag
        )));
    }
    Ok(match source(value, stdin_flag) {
        PassphraseSource::Absent => None,
        PassphraseSource::Stdin => Some(Zeroizing::new(read_stdin_secret(f, stdin)?)),
        PassphraseSource::Env => Some(Zeroizing::new(resolve_env_for(f, value.unwrap_or(""))?)),
        PassphraseSource::Argv => Some(Zeroizing::new(value.unwrap_or("").to_string())),
    })
}

/// [`resolve`], with absent meaning the empty passphrase.
pub(crate) fn resolve_or_empty<R: Read + ?Sized>(
    value: Option<&str>,
    stdin_flag: bool,
    stdin: &mut R,
) -> Result<Zeroizing<String>, ToolkitError> {
    Ok(resolve(value, stdin_flag, stdin)?.unwrap_or_else(|| Zeroizing::new(String::new())))
}

#[cfg(test)]
mod tests {

    /// F-687d: the masked drain note, against the golden file that
    /// mnemonic-toolkit and mnemonic-secret carry byte-identically.
    #[test]
    fn drain_note_matches_the_shared_golden() {
        assert!(super::drain_note("ms1", true, b"a").contains("not shown"));
        assert!(!super::drain_note("other", false, b"a").contains("not shown"));
        let v: serde_json::Value =
            serde_json::from_str(include_str!("../tests/vectors/drain_preview.json")).unwrap();
        let cases = v["cases"].as_array().unwrap();
        assert!(cases.len() >= 15, "golden lost cases");
        for c in cases {
            let got = super::drain_note(
                c["noun"].as_str().unwrap(),
                c["noun"] != "ms1",
                c["input"].as_str().unwrap().as_bytes(),
            );
            assert_eq!(got, c["note"].as_str().unwrap(), "{}", c["why"]);
        }
    }

    use super::*;

    /// pp-s2-1: the scrub empties the string and wipes the buffer it used.
    #[test]
    fn pp_s2_1_scrub_passphrase_wipes_the_buffer() {
        let mut slot = Some(String::from("hunter2-hunter2"));
        let ptr = slot.as_ref().unwrap().as_ptr();
        scrub_passphrase(&mut slot);
        assert_eq!(slot.as_deref(), Some(""));
        // The buffer is still owned by `slot` (capacity kept), so reading it is sound.
        let bytes = unsafe { std::slice::from_raw_parts(ptr, 15) };
        assert!(bytes.iter().all(|&b| b == 0), "buffer not wiped: {bytes:?}");
        scrub_passphrase(&mut None);
    }

    /// Every row of the vectors for a passphrase that is read: the result, or
    /// `None` for the refusal, and whether something was removed.
    #[test]
    fn ends_vectors() {
        let rows: &[(&str, Option<(&str, bool)>)] = &[
            ("TREZOR", Some(("TREZOR", false))),
            ("TREZOR ", Some(("TREZOR", true))),
            (" TREZOR", Some(("TREZOR", true))),
            ("\tTREZOR\t", Some(("TREZOR", true))),
            ("\u{feff} TREZOR", Some(("TREZOR", true))),
            ("TREZOR \u{feff}", Some(("TREZOR", true))),
            (" \u{3000}\u{a0}TREZOR\u{2009} ", Some(("TREZOR", true))),
            ("a b", Some(("a b", false))),
            (" a  b ", Some(("a  b", true))),
            ("\u{b4}TREZOR", Some(("\u{b4}TREZOR", false))),
            ("\u{200b}TREZOR", Some(("\u{200b}TREZOR", false))),
            ("TREZOR\n", Some(("TREZOR\n", false))),
            ("TREZOR \n", Some(("TREZOR\n", true))),
            ("TREZOR \r\n", Some(("TREZOR\r\n", true))),
            ("TREZOR \r", Some(("TREZOR \r", false))),
            ("", Some(("", false))),
            ("\n", Some(("\n", false))),
            ("   ", None),
            (" \n", None),
            ("\u{feff}", None),
        ];
        let from = PassphraseOrigin {
            from: "stdin".to_owned(),
            none: "leave out --passphrase-stdin",
        };
        for &(pass, want) in rows {
            let mut err = Vec::new();
            let given = Zeroizing::new(pass.to_owned());
            match as_read(Some(&from), false, given, &mut err) {
                Ok((got, removed)) => {
                    assert_eq!(Some((got.as_str(), removed)), want, "{pass:?}");
                    let said = String::from_utf8(err).unwrap();
                    assert_eq!(said.contains("they were removed"), removed, "{pass:?}");
                }
                Err(e) => {
                    assert!(want.is_none(), "{pass:?}: {e:?}");
                    assert!(format!("{e:?}").contains("held only spaces"), "{e:?}");
                }
            }
            assert_eq!(has_edge(pass), want.is_none_or(|(_, r)| r), "{pass:?}");
            // With the flag the value is used as it is.
            let given = Zeroizing::new(pass.to_owned());
            let (got, removed) = as_read(Some(&from), true, given, &mut Vec::new()).unwrap();
            assert_eq!((got.as_str(), removed), (pass, false), "{pass:?}");
        }
    }

    fn r(value: Option<&str>, stdin_flag: bool, input: &[u8]) -> Result<Option<String>, String> {
        let mut cur = std::io::Cursor::new(input.to_vec());
        resolve(value, stdin_flag, &mut cur)
            .map(|o| o.map(|z| z.to_string()))
            .map_err(|e| format!("{e:?}"))
    }

    #[test]
    fn dash_is_stdin_and_matches_the_stdin_flag_byte_for_byte() {
        for input in [
            &b"TREZOR"[..],
            b"TREZOR\n",
            b"TREZOR\r\n",
            b"TREZOR\n\n",
            b" pw \n",
            b"",
            b"-",
        ] {
            assert_eq!(
                r(Some("-"), false, input),
                r(None, true, input),
                "{input:?}"
            );
        }
        assert_eq!(r(Some("-"), false, b"TREZOR\n"), Ok(Some("TREZOR".into())));
        // Only ONE newline is stripped: a second is part of the passphrase.
        assert_eq!(
            r(Some("-"), false, b"TREZOR\n\n"),
            Ok(Some("TREZOR\n".into()))
        );
    }

    #[test]
    fn env_resolves_and_unset_names_the_variable() {
        let var = "MNEMONIC_F687_UNIT_SET";
        std::env::set_var(var, "TREZOR");
        assert_eq!(
            r(Some(&format!("@env:{var}")), false, b"ignored"),
            Ok(Some("TREZOR".into()))
        );
        std::env::remove_var(var);
        let err = r(Some("@env:MNEMONIC_F687_UNIT_NEVER_SET"), false, b"").unwrap_err();
        assert!(err.contains("MNEMONIC_F687_UNIT_NEVER_SET"), "{err}");
    }

    #[test]
    fn env_strips_exactly_one_trailing_newline_like_stdin() {
        let var = "MNEMONIC_F687_UNIT_NL";
        for (val, want) in [
            ("TREZOR\n", "TREZOR"),
            ("TREZOR\r\n", "TREZOR"),
            ("TREZOR\n\n", "TREZOR\n"),
            ("TRE\nZOR", "TRE\nZOR"),
            (" TREZOR ", " TREZOR "),
        ] {
            std::env::set_var(var, val);
            let env = r(Some(&format!("@env:{var}")), false, b"");
            let stdin = r(Some("-"), false, val.as_bytes());
            assert_eq!(env, Ok(Some(want.to_string())), "{val:?}");
            assert_eq!(env, stdin, "{val:?}");
        }
        std::env::remove_var(var);
    }

    #[test]
    fn env_set_but_empty_is_the_empty_passphrase() {
        let var = "MNEMONIC_F687_UNIT_EMPTY";
        std::env::set_var(var, "");
        assert_eq!(
            r(Some(&format!("@env:{var}")), false, b""),
            Ok(Some(String::new()))
        );
        std::env::remove_var(var);
    }

    #[test]
    fn a_literal_is_itself_and_only_it_gets_the_note() {
        assert_eq!(r(Some("TREZOR"), false, b"x"), Ok(Some("TREZOR".into())));
        assert_eq!(r(None, false, b"x"), Ok(None));
        for (v, flag, noted) in [
            (Some("TREZOR"), false, true),
            (Some("-x"), false, true),
            (Some(""), false, true),
            (Some("-"), false, false),
            (Some("@env:PP"), false, false),
            (None, true, false),
            (None, false, false),
        ] {
            let mut e = Vec::new();
            emit_argv_note(v, flag, &mut e);
            let s = String::from_utf8(e).unwrap();
            assert_eq!(s.lines().count(), usize::from(noted), "{v:?} {flag}");
            if let Some(v) = v.filter(|v| !v.is_empty()) {
                assert!(
                    !s.contains(v) || v == "-",
                    "the note must not echo the value"
                );
            }
        }
    }

    #[test]
    fn notes_and_warnings_per_flag() {
        assert_eq!(
            argv_note(&PASSPHRASE),
            "warning: secret material on argv (--passphrase) \u{2014} read it privately with \
             --passphrase - or --passphrase-stdin (stdin), or --passphrase @env:VAR \
             (environment variable)"
        );
        assert!(argv_note(&BIP38_PASSPHRASE).contains("--bip38-passphrase-stdin (stdin)"));
        assert!(argv_note(&DECRYPT_PASSWORD).contains("--decrypt-password @env:VAR"));
        assert_eq!(
            empty_warning(&PASSPHRASE, "stdin"),
            "warning: --passphrase from stdin is empty; proceeding with the EMPTY passphrase"
        );
        assert_eq!(
            stdin_spelling_for(&BIP38_PASSPHRASE, false),
            "--bip38-passphrase -"
        );
    }

    #[test]
    fn bsms_token_prompt_names_hidden_or_visible_input() {
        assert_eq!(
            bsms_token_prompt(true),
            "Enter BSMS token (hidden); finish with EOF on a new line."
        );
        assert_eq!(
            bsms_token_prompt(false),
            "Enter BSMS token (input will be visible); finish with EOF on a new line."
        );
    }

    #[test]
    fn growing_secret_reader_preserves_multibyte_text_and_rejects_bad_utf8() {
        // Split one code point across reads, then force several buffer replacements.
        let text = format!("{}é\r\n{}", "a".repeat(4095), "x".repeat(17000));
        let got = read_secret_to_end(&mut text.as_bytes()).unwrap();
        assert_eq!(got.as_str(), text);
        let mut invalid = text.into_bytes();
        invalid.push(0xff);
        let err = read_secret_to_end(&mut &invalid[..]).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    }

    #[test]
    fn read_line_stops_at_the_first_newline() {
        let mut cur = std::io::Cursor::new(b"TREZOR\nrest".to_vec());
        let mut v = Vec::new();
        read_line(&mut cur, &mut v).unwrap();
        assert_eq!(v, b"TREZOR\n");
        let mut rest = String::new();
        cur.read_to_string(&mut rest).unwrap();
        assert_eq!(rest, "rest");
    }

    #[test]
    fn both_stdin_forms_together_are_refused() {
        assert!(r(Some("-"), true, b"TREZOR").is_err());
        assert!(reads_stdin(Some("-"), false));
        assert!(reads_stdin(None, true));
        assert!(!reads_stdin(Some("@env:PP"), false));
        assert!(!reads_stdin(Some("TREZOR"), false));
    }

    /// codex-tk-echo, as moved by FIX_seed_visible: the PASSPHRASE-LIST prompt says whether the input
    /// is hidden; when echo cannot be hidden it warns "(input will be visible)" and the run goes on.
    #[test]
    fn passphrase_list_prompt_names_hidden_or_visible_input() {
        assert_eq!(
            passphrase_list_prompt(true),
            "Enter passphrase candidates (hidden); finish with EOF on a new line."
        );
        assert_eq!(
            passphrase_list_prompt(false),
            "Enter passphrase candidates (input will be visible); finish with EOF on a new line."
        );
    }

    /// codex-tk-echo (review tk271 s2 I-3): on a terminal whose echo cannot be hidden the list read
    /// WARNS and goes on: the typed list is returned, the prompt says "(input will be visible)",
    /// no error. A refusal on this branch fails here.
    #[test]
    fn passphrase_list_read_warns_and_goes_on_when_echo_cannot_be_hidden() {
        let mut input = std::io::Cursor::new(b"abandon about\n".to_vec());
        let mut shown: Vec<u8> = Vec::new();
        let got = read_passphrase_list_with(&mut input, true, || ((), false), &mut shown)
            .expect("echo that cannot be hidden must warn, never refuse");
        assert_eq!(&**got, "abandon about\n");
        let shown = String::from_utf8(shown).unwrap();
        assert!(shown.contains("input will be visible"), "{shown}");
        assert!(!shown.contains("(hidden)"), "{shown}");
    }

    /// The hidden branch of the same seam: prompt says hidden, the guard is held for the read.
    #[test]
    fn passphrase_list_read_says_hidden_when_echo_is_off() {
        let mut input = std::io::Cursor::new(b"x\n".to_vec());
        let mut shown: Vec<u8> = Vec::new();
        let got = read_passphrase_list_with(&mut input, true, || ((), true), &mut shown).unwrap();
        assert_eq!(&**got, "x\n");
        assert!(String::from_utf8(shown).unwrap().contains("(hidden)"));
    }

    /// Not a terminal: no echo call, no prompt.
    #[test]
    fn passphrase_list_read_from_a_pipe_never_touches_echo_or_prompts() {
        let mut input = std::io::Cursor::new(b"x\n".to_vec());
        let mut shown: Vec<u8> = Vec::new();
        let got = read_passphrase_list_with(
            &mut input,
            false,
            || -> ((), bool) { panic!("echo_off must not run for a pipe") },
            &mut shown,
        )
        .unwrap();
        assert_eq!(&**got, "x\n");
        assert!(shown.is_empty());
    }

    /// FIX_seed_visible D1 / SV-7: the seed seam on a terminal writes exactly the D1 prompt line to
    /// `diag` and returns the input untouched. It takes no echo parameter, so it cannot hide.
    #[test]
    fn seed_read_on_a_terminal_prompts_and_never_hides() {
        let mut input = std::io::Cursor::new(b"abandon about\n".to_vec());
        let mut shown: Vec<u8> = Vec::new();
        let got = read_secret_multiline_with(&mut input, true, &mut shown, SEED_PROMPT).unwrap();
        assert_eq!(&**got, "abandon about\n");
        assert_eq!(
            String::from_utf8(shown).unwrap(),
            "Enter seed input; finish with EOF on a new line.\n"
        );
    }

    #[test]
    fn public_card_prompt_preserves_lines() {
        let mut diag = vec![];
        let mut lines = &b"first\nsecond\n"[..];
        let got = read_secret_multiline_with(&mut lines, true, &mut diag, CARD_PROMPT).unwrap();
        assert_eq!(&**got, "first\nsecond\n");
        assert_eq!(
            diag,
            b"Enter card strings, one per line; finish with EOF on a new line.\n"
        );
    }

    /// FIX_seed_visible D2 / SV-9: only the ms1 flag shows what is typed.
    #[test]
    fn ms1_flag_shows_typing_and_passphrase_flags_hide_it() {
        for (f, hides) in [
            (&MS1, false),
            (&PASSPHRASE, true),
            (&BIP38_PASSPHRASE, true),
            (&DECRYPT_PASSWORD, true),
        ] {
            assert_eq!(f.hides_typing, hides, "{}", f.flag);
        }
    }

    /// codex-tk-echo: a pipe or file is read to EOF, every line, byte for byte; `read_seed_input`
    /// then trims the surrounding whitespace exactly as `read_stdin_to_string` did.
    #[test]
    fn seed_input_from_a_pipe_is_unchanged_by_the_echo_fix() {
        let raw = "  abandon abandon\r\nabout \n\n";
        let got = read_secret_multiline(&mut raw.as_bytes()).unwrap();
        assert_eq!(&*got, raw);
        let seed = read_seed_input(&mut raw.as_bytes()).unwrap();
        assert_eq!(&*seed, "abandon abandon\r\nabout");
        assert_eq!(&*seed, raw.trim());
    }
}
