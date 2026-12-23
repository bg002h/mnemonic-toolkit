//! The constellation script contract's stdio rules for mt (mnemonic-engrave
//! `SPEC_constellation_cli_uniformity.md` section 6j J2, J3, J8;
//! `design/FIX_stdio_contract.md`):
//!
//! - the D1 stdin places and ordinals (J2);
//! - `shell_word`, how the replace notice names a path (D12, section 6h);
//! - `stdio_alias_of`, the standard-stream path test, copied from
//!   mnemonic-io-lib 0.1.5 `src/write.rs` (`spelled_alias`, `stdio_alias_of`,
//!   `alias_fd`), which keeps them private;
//! - `stdin_hint`, the D5 terminal line. The terminal is not touched, so what
//!   is typed stays visible (Brian, 2026-12-09).

use std::io::IsTerminal;
use std::path::Path;

/// D1: the English ordinal. `first` to `tenth`, then the numeral with its
/// suffix (`11th`, `12th`, `13th`, `21st`, `22nd`, `23rd`, `101st`, `111th`).
pub fn ordinal(n: usize) -> String {
    const WORDS: [&str; 10] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
        "tenth",
    ];
    if (1..=10).contains(&n) {
        return WORDS[n - 1].to_string();
    }
    let suffix = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// D1: the 1-based positions, among the command's positional words, of each
/// word that is exactly `-`. `after_verb` is argv after the verb. A positional
/// word is one that is not an option and not the value of one of the verb's
/// value options (`value_opts`, `--in` and the like); a bare `--` ends the
/// options, so every word after it is positional.
pub fn positional_dash_ordinals(after_verb: &[String], value_opts: &[String]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut position = 0;
    let mut options_done = false;
    let mut words = after_verb.iter();
    while let Some(w) = words.next() {
        if !options_done {
            if w == "--" {
                options_done = true;
                continue;
            }
            if w.starts_with('-') && w != "-" {
                // `--in v0.txt`: the next word is the option's value.
                if !w.contains('=') && value_opts.iter().any(|o| o == w) {
                    words.next();
                }
                continue;
            }
        }
        position += 1;
        if w == "-" {
            found.push(position);
        }
    }
    found
}

/// D1: the stdin places of a command, in order: `--in` when its value is `-`,
/// each positional `-`, the implied input, then `--transaction` when its value
/// is `-`. Two or more places are refused (`stdin_once_guard`).
pub fn stdin_places(
    in_is_dash: bool,
    dash_ordinals: &[usize],
    implicit_input: bool,
    transaction_is_dash: bool,
) -> Vec<String> {
    let mut v = Vec::new();
    if in_is_dash {
        v.push("--in".to_string());
    }
    for n in dash_ordinals {
        v.push(format!("the {} positional", ordinal(*n)));
    }
    if implicit_input {
        v.push("the input (stdin, as none is named)".to_string());
    }
    if transaction_is_dash {
        v.push("--transaction".to_string());
    }
    v
}

/// D12 (section 6h, as me's `shell_word`): the word the replace notice shows
/// for `path`. `None` is the placeholder (`the --out file`): a path that is not
/// UTF-8, or holds an ASCII control character or a backslash. A path that
/// begins with `-` gets `./` in front; a path of only `A-Z a-z 0-9 _ . / , : @ +
/// -` is shown as it is; any other is single-quoted, each `'` written `'\''`.
pub fn shell_word(path: &Path) -> Option<String> {
    let s = path.to_str()?;
    if s.chars().any(|c| c.is_ascii_control() || c == '\\') {
        return None;
    }
    let s = if s.starts_with('-') {
        format!("./{s}")
    } else {
        s.to_string()
    };
    let plain = !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_./,:@+-".contains(c));
    if plain {
        Some(s)
    } else {
        Some(format!("'{}'", s.replace('\'', "'\\''")))
    }
}

/// D5: one stderr line before a read from a terminal's stdin, naming what is
/// read and the flag that names a file instead. Nothing is printed off a
/// terminal, the terminal is left as it is, and the line holds no input.
pub fn stdin_hint(what: &str, flag: &str) {
    if std::io::stdin().is_terminal() {
        crate::out::stderr_write(format_args!(
            "mt: reading {what} from stdin \u{2014} end with Ctrl-D. (Or give it with {flag} FILE.)\n"
        ));
    }
}

/// The descriptor a standard-stream path names (`/dev/stdin`, `/dev/fd/N`,
/// `/proc/self/fd/N`, and a symlink chain that reaches one), or `None`. Not
/// unix: always `None`.
pub fn stdio_alias_of(path: &Path) -> Option<i32> {
    #[cfg(unix)]
    {
        alias::stdio_alias_of(path)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

/// Copied from mnemonic-io-lib 0.1.5 `src/write.rs` (lines 160-237), where
/// the helpers are private.
#[cfg(unix)]
mod alias {
    use std::fs;
    use std::path::Path;

    /// The descriptor `p` names: as given, or as its canonical parent joined with
    /// its name (`/dev/./stdout`, or `d/1` with `d` -> `/dev/fd`).
    fn spelled_alias(p: &Path) -> Option<i32> {
        if let Some(n) = alias_fd(p) {
            return Some(n);
        }
        let dir = match p.parent() {
            Some(d) if !d.as_os_str().is_empty() => d,
            _ => Path::new("."),
        };
        // The name itself must exist: `/dev/fd/1/.` has file_name `1` but is
        // ENOTDIR to the kernel.
        fs::symlink_metadata(p).ok()?;
        alias_fd(&fs::canonicalize(dir).ok()?.join(p.file_name()?))
    }

    /// The descriptor `path` reaches: itself, or a hop of its last component's
    /// symlink chain (at most 40 hops).
    pub(super) fn stdio_alias_of(path: &Path) -> Option<i32> {
        let mut p = path.to_path_buf();
        for _ in 0..=40 {
            if let Some(n) = spelled_alias(&p) {
                return Some(n);
            }
            if !fs::symlink_metadata(&p).ok()?.file_type().is_symlink() {
                return None;
            }
            let link = fs::read_link(&p).ok()?;
            p = if link.is_absolute() {
                link
            } else {
                p.parent()?.join(link)
            };
        }
        None
    }

    /// The descriptor of THIS process `p` names as spelled: 0, 1, 2 for
    /// `/dev/stdin|stdout|stderr`; N for `/dev/fd/N` and `/proc/W/fd/N`, W =
    /// `self`, `thread-self`, this pid, `self/task/T` or `<this pid>/task/T`.
    /// N and T are digits, and the name must exist, so a closed N, another
    /// process's thread T or `/dev/fd/01` is `None`. So is every other path.
    fn alias_fd(p: &Path) -> Option<i32> {
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        let s = p.to_str()?;
        match s {
            "/dev/stdin" => return Some(0),
            "/dev/stdout" => return Some(1),
            "/dev/stderr" => return Some(2),
            _ => {}
        }
        let n = match s.strip_prefix("/dev/fd/") {
            Some(n) => n,
            None => {
                let (who, n) = s.strip_prefix("/proc/")?.rsplit_once("/fd/")?;
                let who = match who.split_once("/task/") {
                    Some((w, t)) if digits(t) && w != "thread-self" => w,
                    Some(_) => return None,
                    None => who,
                };
                // This process's pid as THIS /proc numbers it: getpid() differs in a
                // pid namespace that kept its parent's /proc.
                let me = fs::read_link("/proc/self").ok()?;
                if who != "self" && who != "thread-self" && Path::new(who) != me {
                    return None;
                }
                n
            }
        };
        if !digits(n) {
            return None;
        }
        let fd = n.parse().ok()?;
        fs::symlink_metadata(p).ok()?;
        Some(fd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn shell_word_quotes_and_prefixes() {
        assert_eq!(shell_word(Path::new("r.txt")).as_deref(), Some("r.txt"));
        assert_eq!(shell_word(Path::new("-r.txt")).as_deref(), Some("./-r.txt"));
        assert_eq!(
            shell_word(Path::new("a b.txt")).as_deref(),
            Some("'a b.txt'")
        );
        assert_eq!(shell_word(Path::new("it's")).as_deref(), Some("'it'\\''s'"));
    }

    #[test]
    fn shell_word_placeholder_for_unprintable_paths() {
        for bad in ["a\tb", "a\nb", "a\u{1b}b", "a\u{7f}b", "a\\b"] {
            assert_eq!(shell_word(Path::new(bad)), None, "{bad:?}");
        }
    }

    #[test]
    fn bare_double_dash_ends_option_parsing_for_ordinals() {
        let words = ["--in", "-", "-", "--", "--in", "-"].map(String::from);
        assert_eq!(positional_dash_ordinals(&words, &["--in".into()]), [1, 3]);
    }

    #[test]
    fn stdin_ordinals() {
        let want = [
            (1, "first"),
            (10, "tenth"),
            (11, "11th"),
            (12, "12th"),
            (13, "13th"),
            (21, "21st"),
            (22, "22nd"),
            (23, "23rd"),
            (101, "101st"),
            (111, "111th"),
        ];
        for (n, s) in want {
            assert_eq!(ordinal(n), s);
        }
    }

    #[cfg(unix)]
    #[test]
    fn stdio_alias_matches_io_lib() {
        assert!(stdio_alias_of(Path::new("/dev/stdin")).is_some());
        assert!(stdio_alias_of(Path::new("/dev/fd/0")).is_some());
        #[cfg(target_os = "linux")]
        assert!(stdio_alias_of(Path::new("/proc/self/fd/1")).is_some());
        assert!(stdio_alias_of(Path::new("/dev/stdout")).is_some());
        assert!(stdio_alias_of(Path::new("/dev/shm/x")).is_none());
        assert!(stdio_alias_of(Path::new("r.txt")).is_none());
    }
}
