//! The argv VALUE-SHAPE layer (`design/SPEC_repair_move.md` §2.1, §3.2).
//!
//! [`crate::argv_guard`] is keyed on flag NAMES: it refuses `--phrase <words>`
//! and the rest. This module is the second layer `SPEC_constellation_cli_uniformity`
//! 6d names: it looks at the VALUES, positional or not, on every verb, before
//! clap sees argv, and it is at least as strict as `mt`'s own guard.
//!
//! - An `mt1` string or a raw transaction / PSBT, as
//!   `mt_cli::argv::argv_carrier` names them, is bearer on every verb (8). No
//!   toolkit verb takes one on argv. The toolkit puts no
//!   normalisation of its own in front of that classifier, so `mnemonic` and
//!   `mt` refuse the same set (§3.2 items 1-2).
//! - An ELIDED `mt1` chunk is NOT refused (item 3): an md1 or mk1 string whose
//!   `1` was dropped or read as `l` has the same shape, and recovering it is
//!   what `--max-indel` is for. The messages that could print it (`UnknownHrp`,
//!   `HrpMismatch`, clap's own) print no character of it instead, and say what
//!   it may be ([`elided_hint`]).
//! - An `ms1` string (ms-codec's streaming `looks_like_ms1`, copied here as
//!   [`looks_like_ms1`] until T0 brings ms-codec 0.10.2) is secret (item 4).
//! - A value that HOLDS an ms1 string ([`holds_ms1`]: several in one argument, a
//!   string among other text) or a BIP-39 phrase ([`holds_phrase`]) is warned
//!   about like one. Only a value that IS a string is substituted and read as
//!   one, so what each verb accepts and refuses does not change.
//! - On the four verbs that route positionals by HRP, an `mt1` prefix is bearer
//!   at ANY length (item 8): their positionals are cards, and no card begins
//!   `mt`.
//! - `repair --mt1` is a plain switch (§2.1): `--mt1=<v>` and any positional
//!   but one bare `-` are refused (8), echoing nothing.
//! - Under `--allow-argv-secret`, the `mt1` and `ms1` tokens are STRIPPED from
//!   the argv clap sees and routed as input (item 6), as `mt`'s `argv_intake`
//!   does.
//!
//! [`scan`] finds which tokens are flag values and which are positionals
//! without parsing: it walks argv once against `Cli::command()`'s metadata
//! (§2.1 "Finding positionals before clap").

use crate::argv_guard;
use clap::Command;
use mt_cli::argv::{argv_carrier, split_flag_value, Carrier};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Mutex;
use zeroize::Zeroizing;

/// The verbs whose positionals are routed by HRP (`classify_hrp_prefix`).
pub(crate) const HRP_ROUTING_VERBS: &[&str] =
    &["repair", "inspect", "verify-bundle", "xpub-search"];

/// What one argv token is, found without parsing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// `argv[0]`.
    Program,
    /// A subcommand word.
    Subcommand,
    /// A flag. `id` is clap's arg id when the flag is known; `inline` is true
    /// for `--flag=value`.
    Flag { id: Option<String>, inline: bool },
    /// The value of the flag whose id is given.
    Value { id: String },
    /// A positional (a bare `-` included).
    Positional,
    /// `--`: every later token is a positional.
    DoubleDash,
}

/// [`scan`]'s result.
pub(crate) struct Scan {
    /// One role per argv token.
    pub roles: Vec<Role>,
    /// The first-level subcommand, as typed.
    pub verb: Option<String>,
}

impl Scan {
    /// The positions of the positionals.
    pub fn positionals(&self) -> Vec<usize> {
        (0..self.roles.len())
            .filter(|&i| self.roles[i] == Role::Positional)
            .collect()
    }

    /// Whether the flag with clap id `id` was typed.
    pub fn typed(&self, id: &str) -> bool {
        self.roles
            .iter()
            .any(|r| matches!(r, Role::Flag { id: Some(x), .. } if x == id))
    }
}

fn takes_values(a: &clap::Arg) -> bool {
    a.get_action().takes_values()
}

fn max_values(a: &clap::Arg) -> usize {
    a.get_num_args().map(|r| r.max_values()).unwrap_or(1)
}

fn min_values(a: &clap::Arg) -> usize {
    a.get_num_args().map(|r| r.min_values()).unwrap_or(1)
}

fn find_long<'a>(cmd: &'a Command, root: &'a Command, name: &str) -> Option<&'a clap::Arg> {
    let hit = |c: &'a Command| {
        c.get_arguments().find(|a| {
            a.get_long() == Some(name) || a.get_all_aliases().is_some_and(|v| v.contains(&name))
        })
    };
    hit(cmd).or_else(|| hit(root).filter(|a| a.is_global_set()))
}

fn find_short<'a>(cmd: &'a Command, root: &'a Command, c: char) -> Option<&'a clap::Arg> {
    let hit = |x: &'a Command| x.get_arguments().find(|a| a.get_short() == Some(c));
    hit(cmd).or_else(|| hit(root).filter(|a| a.is_global_set()))
}

/// Whether `t` is a token clap reads as a flag rather than a value.
fn flag_like(t: &str, cmd: &Command, root: &Command) -> bool {
    if t == "--" {
        return true;
    }
    if let Some(rest) = t.strip_prefix("--") {
        let name = rest.split('=').next().unwrap_or("");
        return find_long(cmd, root, name).is_some();
    }
    if let Some(rest) = t.strip_prefix('-') {
        return rest
            .chars()
            .next()
            .is_some_and(|c| find_short(cmd, root, c).is_some());
    }
    false
}

/// Walk argv once against the command tree's metadata, read only: nothing is
/// parsed and no clap error can be raised here (§2.1).
///
/// A value-taking flag consumes its value (the next token, or the `=` part);
/// `num_args(1..)` consumes up to the next token that names a known flag; a
/// value that may be absent (`num_args(0..=1)`) is not taken from a token that
/// names a known flag. `SetTrue`, `Count` and `--mt1` consume nothing. A bare
/// `-` is a positional; `--` is honoured.
pub(crate) fn scan(argv: &[String], root: &Command) -> Scan {
    let mut root = root.clone();
    root.build();
    let root = &root;
    let mut roles = vec![Role::Positional; argv.len()];
    if !roles.is_empty() {
        roles[0] = Role::Program;
    }
    let mut cur: &Command = root;
    let mut verb = None;
    let mut after_dd = false;
    let mut positional_seen = false;
    let mut i = 1;
    while i < argv.len() {
        let t = argv[i].as_str();
        if after_dd {
            roles[i] = Role::Positional;
            i += 1;
            continue;
        }
        if t == "--" {
            roles[i] = Role::DoubleDash;
            after_dd = true;
            i += 1;
            continue;
        }
        let arg = if let Some(rest) = t.strip_prefix("--") {
            let (name, inline) = match rest.split_once('=') {
                Some((n, _)) => (n, true),
                None => (rest, false),
            };
            find_long(cur, root, name).map(|a| (a, inline))
        } else if t.len() > 1 && t.starts_with('-') {
            let c = t[1..].chars().next().unwrap_or('-');
            find_short(cur, root, c).map(|a| (a, t[1..].chars().count() > 1))
        } else {
            None
        };
        if t.starts_with('-') && t != "-" {
            match arg {
                Some((a, inline)) => {
                    let id = a.get_id().to_string();
                    roles[i] = Role::Flag {
                        id: Some(id.clone()),
                        inline,
                    };
                    if takes_values(a) && !inline {
                        let max = max_values(a);
                        let optional = min_values(a) == 0;
                        let mut taken = 0;
                        while taken < max && i + 1 < argv.len() {
                            let next = argv[i + 1].as_str();
                            let stop = if a.is_allow_hyphen_values_set() {
                                false
                            } else if max > 1 || optional {
                                flag_like(next, cur, root)
                            } else {
                                next.starts_with("--")
                                    && next.len() > 2
                                    && flag_like(next, cur, root)
                            };
                            if stop {
                                break;
                            }
                            i += 1;
                            roles[i] = Role::Value { id: id.clone() };
                            taken += 1;
                        }
                    }
                }
                None => {
                    roles[i] = Role::Flag {
                        id: None,
                        inline: t.contains('='),
                    }
                }
            }
            i += 1;
            continue;
        }
        if t != "-" && !positional_seen && cur.has_subcommands() {
            if let Some(sc) = cur.find_subcommand(t) {
                roles[i] = Role::Subcommand;
                if verb.is_none() {
                    verb = Some(t.to_string());
                }
                cur = sc;
                i += 1;
                continue;
            }
        }
        roles[i] = Role::Positional;
        positional_seen = true;
        i += 1;
    }
    Scan { roles, verb }
}

/// ms-codec's `hashlock::looks_like_ms1`, STREAMING form, copied from
/// mnemonic-secret `ba72a5c` (`crates/ms-codec/src/hashlock.rs:347-366`, PR
/// #49) until T0 brings ms-codec 0.10.2, which exports it (§5's fallback). Trim,
/// drop whitespace, `-` and `,`, ASCII-lowercase each character as it streams,
/// and need `ms1`, then bech32 only, and 48 or more characters (BIP-93's
/// shortest codex32 string). No checksum, deliberately: a grouped plate is what
/// an operator retypes.
///
/// It allocates nothing: it runs on every argv token, phrases included, and a
/// lowercased copy would be freed without being wiped.
pub(crate) fn looks_like_ms1(raw: &str) -> bool {
    const MIN_MS1_LEN: usize = 48;
    const BECH32_CHARSET: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    let mut n = 0usize;
    for c in raw
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != ',')
        .map(|c| c.to_ascii_lowercase())
    {
        let ok = match n {
            0 => c == 'm',
            1 => c == 's',
            2 => c == '1',
            _ => BECH32_CHARSET.contains(c),
        };
        if !ok {
            return false;
        }
        n += c.len_utf8();
    }
    n >= MIN_MS1_LEN
}

/// Does `raw` hold an ms1 string anywhere: alone, several in one argument joined
/// by anything, or among other text? ms-cli's `argv_guard::holds_ms1`
/// (mnemonic-secret `def8e470`): `ms1`, then bech32 only, 48 or more in all,
/// with whitespace, `-` and `,` dropped and in either case. It streams and
/// copies nothing: the argument is secret.
pub(crate) fn holds_ms1(raw: &str) -> bool {
    const DATA: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    // The two characters before this one, and the length of the run an `ms1`
    // opened (0: none).
    let (mut back2, mut back1, mut run) = ('\0', '\0', 0usize);
    for c in raw
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != ',')
    {
        let c = c.to_ascii_lowercase();
        if (back2, back1, c) == ('m', 's', '1') {
            run = 3;
        } else if run > 0 {
            run = if DATA.contains(c) { run + 1 } else { 0 };
        }
        if run >= 48 {
            return true;
        }
        (back2, back1) = (back1, c);
    }
    damaged_ms1(groups(raw).map(|w| (0, w))).is_some()
}

/// The first and last position of an ms1 string that was typed with up to four wrong characters:
/// it is as good as the right one to who reads it. Such a string is one word, or groups of one
/// size (the last may be shorter), of 48 or more characters in all, so prose is none.
fn damaged_ms1<'a>(pieces: impl Iterator<Item = (usize, &'a str)>) -> Option<(usize, usize)> {
    const DATA: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    const WRONG: usize = 4;
    let pieces: Vec<(usize, &str)> = pieces.collect();
    let opens = |w: &str| w.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("ms1"));
    (0..pieces.len())
        .filter(|&s| opens(pieces[s].1))
        .find_map(|s| {
            let size = pieces[s].1.chars().count();
            // The `1` after `ms` is in no data alphabet.
            let (mut total, mut wrong, mut found) = (0, 0, None);
            for (i, w) in &pieces[s..] {
                let n = w.chars().count();
                total += n;
                wrong += w
                    .chars()
                    .filter(|c| !DATA.contains(c.to_ascii_lowercase()))
                    .count();
                if n > size || wrong > WRONG + 1 {
                    break;
                }
                if total >= 48 {
                    found = Some((pieces[s].0, *i));
                }
                if n < size {
                    break;
                }
            }
            found
        })
}

/// The words of one argument between blanks and the punctuation a label or a plate puts there.
fn groups(raw: &str) -> impl Iterator<Item = &str> {
    raw.split(|c: char| c.is_whitespace() || ",;:=-_./\"'()[]{}<>".contains(c))
        .filter(|w| !w.is_empty())
}

/// The words of `raw` as a typed phrase is read.
fn phrase_pieces(raw: &str) -> impl Iterator<Item = &str> {
    raw.split(|c: char| {
        c.is_whitespace() || matches!(c, ',' | ';' | ':' | '=' | '-' | '_' | '.' | '/')
    })
    .map(|w| w.trim_matches(edge_punctuation))
    .filter(|w| !w.is_empty() && !w.bytes().all(|b| b.is_ascii_digit()))
}

/// NFKD and lowercased, as the lists are.
fn folded(w: &str) -> Zeroizing<String> {
    use unicode_normalization::UnicodeNormalization;
    let w: Zeroizing<String> = Zeroizing::new(w.nfkd().collect());
    Zeroizing::new(w.to_lowercase())
}

/// What an argument adds to a run that crosses arguments, and whether it breaks
/// the run first: a flag does, and only the value after its `=` counts.
fn run_piece(arg: &str) -> (bool, &str) {
    if arg.starts_with('-') {
        (true, arg.split_once('=').map_or("", |(_, v)| v))
    } else {
        (false, arg)
    }
}

/// The first and last position of an ms1 string typed unquoted, in groups.
fn ms1_run(argv: &[String]) -> Option<(usize, usize)> {
    const DATA: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    let separator = |c: char| c.is_whitespace() || c == '-' || c == ',';
    let (mut back2, mut back1) = (('\0', 0), ('\0', 0));
    let (mut run, mut start) = (0usize, 0usize);
    for (i, arg) in argv.iter().enumerate().skip(1) {
        let (breaks, text) = run_piece(arg);
        if breaks {
            (back2, back1, run) = (('\0', 0), ('\0', 0), 0);
        }
        for c in text.chars().filter(|&c| !separator(c)) {
            let c = c.to_ascii_lowercase();
            if (back2.0, back1.0, c) == ('m', 's', '1') {
                (run, start) = (3, back2.1);
            } else if run > 0 {
                run = if DATA.contains(c) { run + 1 } else { 0 };
            }
            if run >= 48 {
                // The groups that follow belong to the same string.
                let more = argv[i + 1..].iter().take_while(|a| {
                    !a.starts_with('-')
                        && a.chars()
                            .all(|c| separator(c) || DATA.contains(c.to_ascii_lowercase()))
                });
                return Some((start, i + more.count()));
            }
            (back2, back1) = (back1, (c, i));
        }
    }
    None
}

/// The same over all arguments. A flag stands between two groups as an empty word.
fn damaged_run(argv: &[String]) -> Option<(usize, usize)> {
    damaged_ms1(argv.iter().enumerate().skip(1).flat_map(|(i, arg)| {
        let (breaks, text) = run_piece(arg);
        breaks
            .then_some((i, ""))
            .into_iter()
            .chain(groups(text).map(move |w| (i, w)))
    }))
}

/// The first and last position of a phrase typed unquoted, from position `from`
/// on. The positions in `judged` (the flag-keyed guard's) break the run.
fn phrase_run(argv: &[String], from: usize, judged: &[usize]) -> Option<(usize, usize)> {
    bip39::Language::ALL.iter().find_map(|lang| {
        let (mut run, mut start, mut end) = (0usize, 0usize, 0usize);
        for (i, arg) in argv.iter().enumerate().skip(from) {
            let (breaks, text) = run_piece(arg);
            if breaks || judged.contains(&i) {
                if run >= argv_guard::PHRASE_RUN {
                    break;
                }
                run = 0;
                if judged.contains(&i) {
                    continue;
                }
            }
            for word in phrase_pieces(text) {
                if lang.find_word(&folded(word)).is_some() {
                    if run == 0 {
                        start = i;
                    }
                    (run, end) = (run + 1, i);
                } else if run >= argv_guard::PHRASE_RUN {
                    return Some((start, end));
                } else {
                    run = 0;
                }
            }
        }
        (run >= argv_guard::PHRASE_RUN).then_some((start, end))
    })
}

/// Does one argument hold a BIP-39 phrase: [`argv_guard::PHRASE_RUN`] or more
/// words of one shipped list in a row, anywhere in it? Words are split at
/// whitespace and `, ; : = - _ . /`, trimmed of punctuation, NFKD and lowercased;
/// a plain number (a numbered list) does not end the run.
pub(crate) fn holds_phrase(raw: &str) -> bool {
    if phrase_pieces(raw).count() < argv_guard::PHRASE_RUN {
        return false;
    }
    let words: Vec<Zeroizing<String>> = phrase_pieces(raw).map(folded).collect();
    bip39::Language::ALL.iter().any(|lang| {
        let mut run = 0;
        words.iter().any(|w| {
            run = if lang.find_word(w).is_some() {
                run + 1
            } else {
                0
            };
            run >= argv_guard::PHRASE_RUN
        })
    })
}

/// What `argv_carrier` names in the token, and the part it named: the token
/// itself (its `--flag=value` / `name=value` value, as `argv_carrier` splits
/// it), else the first `=`-split part it names (§3.2 "Which tokens": a table
/// value such as `--from=xpub=<mt1>` holds the material one `=` further in;
/// T1 review r1 I1). The class is mt's, with `0X` stripped as `0x` is
/// ([`upper_0x`]; T1 re-review r3 R3-I1).
fn carrier_of(t: &str) -> Option<(Carrier, &str)> {
    let of = |v: &str| argv_carrier(v).or_else(|| upper_0x(split_flag_value(v).1));
    if let Some(c) = of(t) {
        return Some((c, split_flag_value(t).1));
    }
    t.split('=').skip(1).find_map(|p| of(p).map(|c| (c, p)))
}

/// mt strips only a lowercase `0x` before its 100-hex-digit test; `0X` plus
/// a transaction is the same transaction (T1 re-review r3 R3-I1).
fn upper_0x(value: &str) -> Option<Carrier> {
    let i = value.find("0X")?;
    let mut s = Zeroizing::new(value.to_string());
    s.replace_range(i..i + 2, "0x");
    (argv_carrier(&s) == Some(Carrier::Transaction)).then_some(Carrier::Transaction)
}

/// The one flag whose legitimate input may be 100+ hex digits, so the hex
/// rule does not judge it (T1 re-review r3 R3-I1): `verify-message
/// --message` (a message may be any text). A PSBT there is still refused;
/// the verb's errors never print the message.
fn long_hex_exempt(verb: Option<&str>, role: &Role) -> bool {
    verb == Some("verify-message")
        && match role {
            Role::Value { id } => id == "message",
            Role::Flag {
                id: Some(id),
                inline: true,
            } => id == "message",
            _ => false,
        }
}

/// A base64 (`cHNidP`) or hex (`70736274ff`) PSBT, as `argv_carrier` reads
/// one: squashed of everything but letters, digits, `+`, `/` and `=`.
fn psbt_shaped(value: &str) -> bool {
    let s: Zeroizing<String> = Zeroizing::new(
        value
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='))
            .collect(),
    );
    let s = s.trim_start_matches('=');
    let hex = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    s.starts_with("cHNidP") || (hex.len() >= 10 && hex[..10].eq_ignore_ascii_case("70736274ff"))
}

/// The token, or any `=`-split part of it, is ms1-shaped (ms's `argv_candidates`
/// rule).
fn ms1_shaped(t: &str) -> bool {
    looks_like_ms1(t) || t.split('=').any(looks_like_ms1)
}

/// Every character `argv_carrier`'s squash removes: whitespace, format
/// characters and the dash family.
fn squashed_out(c: char) -> bool {
    c.is_whitespace()
        || matches!(c, '\u{00AD}' | '\u{061C}' | '\u{180E}' | '\u{FEFF}')
        || ('\u{200B}'..='\u{200F}').contains(&c)
        || ('\u{202A}'..='\u{202E}').contains(&c)
        || ('\u{2060}'..='\u{2064}').contains(&c)
        || ('\u{2066}'..='\u{206F}').contains(&c)
        || matches!(c, '-' | '\u{2212}' | '\u{FE63}' | '\u{FF0D}')
        || ('\u{2010}'..='\u{2015}').contains(&c)
}

fn edge_punctuation(c: char) -> bool {
    "'\"`\u{2018}\u{2019}\u{201C}\u{201D}()[]<>.,;:".contains(c)
}

/// §3.2 item 8: squashed as `argv_carrier` squashes and lowercased, the token
/// starts `mt1`, `mtl` or `mti` and continues in bech32 or the reader's
/// confusables (`1`, `b`, `i`, `o`). Any length: on the HRP-routing verbs a
/// positional is a card, and no card begins `mt`. Streams; allocates nothing
/// but the trimmed bounds.
pub(crate) fn mt1_prefixed(t: &str) -> bool {
    let t = t.trim_matches(|c: char| squashed_out(c) || edge_punctuation(c));
    let mut n = 0usize;
    for c in t
        .chars()
        .filter(|c| !squashed_out(*c))
        .map(|c| c.to_ascii_lowercase())
    {
        let ok = match n {
            0 => c == 'm',
            1 => c == 't',
            2 => matches!(c, '1' | 'l' | 'i'),
            _ => "qpzry9x8gf2tvdw0s3jn54khce6mua7l1bio".contains(c),
        };
        if !ok {
            return false;
        }
        n += 1;
    }
    n >= 4
}

/// The purge surface: `mnemonic <verb>` when `argv[1]` is a known verb (the
/// history line then begins with it), else bare `mnemonic`. Taken from the
/// command tree, never from the typed token, so no material can reach the
/// history block (mt's `purge_surface` rule).
pub(crate) fn purge_surface(argv: &[String], root: &Command) -> String {
    match argv.get(1) {
        Some(v) if root.get_subcommands().any(|s| s.get_name() == v) => format!("mnemonic {v}"),
        _ => "mnemonic".to_string(),
    }
}

/// The purge surface for the running process (for messages built after clap).
pub(crate) fn process_purge_surface() -> String {
    let argv: Vec<String> = std::env::args_os()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    match argv.get(1) {
        Some(v) if crate::cli::verb_names().iter().any(|n| n == v) => {
            format!("mnemonic {v}")
        }
        _ => "mnemonic".to_string(),
    }
}

/// The sentence approved for ms, with this tool's name: `PR_SET_DUMPABLE` does
/// not hide `/proc/PID/cmdline`.
pub(crate) const SEEN: &str = "While a command runs, every user of this machine can read its arguments \
(`ps`, /proc/$PID/cmdline), and `mnemonic` cannot prevent that. Your shell has ALREADY written the line to \
its history. If other people have accounts here, treat the secret as seen.";

/// The extra line for an argument with a line break (ms's words).
pub(crate) const LINE_BREAK: &str =
    "A line break was typed inside an argument of that command, so bash and zsh keep it on \
more than one line: delete every one of them.";

/// Whether an argument of this call holds a line break.
pub(crate) fn line_broken() -> bool {
    std::env::args_os()
        .skip(1)
        .any(|a| a.to_string_lossy().contains('\n'))
}

/// What a person is told about a secret in the shell history, as it is printed on `system` (a
/// value of `std::env::consts::OS`). It does not promise that the secret is gone. The text is that
/// of the history block of the library mnemonic-io-lib, word for word; `tests/history_text` holds
/// it.
pub(crate) fn history_block(words: &str, system: &str) -> Vec<String> {
    let mut lines = vec![
        "YOUR SHELL MAY HAVE KEPT THIS COMMAND, WITH THE SECRET, IN ITS HISTORY. If the secret guards real money, the safe way is a new one: copies can stay behind that nobody finds.".to_string(),
        "To take the command out, close every other terminal (tmux and screen sessions too), and in this one type:".to_string(),
        r#"  bash or zsh:  f=$HISTFILE; unset HISTFILE; nano "$f""#.to_string(),
        "                then delete every line of the command, and save.".to_string(),
        "                If your zsh history file is or ever was a symbolic link: zsh can replace the link with a separate file, and the old file keeps the line. Open the file that the link pointed to as well, and delete the line there. If you cannot find it, assume a copy remains.".to_string(),
        "  fish:         history merge".to_string(),
        format!(r#"                history delete --contains "{words}""#),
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

/// The line that ends a history block where what was typed may be a
/// transaction or an mt1 string. It says what it is about, since the program
/// cannot always tell.
pub(crate) const BEARER_LINE: &str =
    "For a transaction or an mt1 string, a new one alone does not help: \
whoever has a copy can send the old one until one of its coins is spent in another transaction.";

/// The history block, indented, naming `surface`, after the sentence on who
/// else can have seen the secret. `bearer`: what was typed may be a
/// transaction or an mt1 string, which a new one does not replace.
pub(crate) fn purge_block(surface: &str, bearer: bool) -> String {
    let mut s = String::new();
    s.push_str(&format!("  {SEEN}\n"));
    if line_broken() {
        s.push_str(&format!("  {LINE_BREAK}\n"));
    }
    for l in history_block(surface, std::env::consts::OS) {
        s.push_str(&format!("  {l}\n"));
    }
    if bearer {
        s.push_str(&format!("  {BEARER_LINE}\n"));
    }
    s
}

/// §3.2 item 3's hint, for a value the toolkit will not print back.
pub(crate) const ELIDED_HINT: &str = "if this is an elided `mt1` chunk, it is bearer and may now be in your shell \
history: take it out (below) and use `mnemonic repair --mt1 < FILE`; if it is a damaged md1 or mk1 \
string whose `1` was lost or read as `l`, pass the whole set as `--md1 -` or `--mk1 -` with `--max-indel 1`";

/// The hint line, and the purge block when `t` reads as an elided `mt1` chunk
/// (or `force_purge`). Empty when neither applies.
pub(crate) fn elided_hint(t: &str, force_purge: bool) -> String {
    let elided = matches!(argv_carrier(t), Some(Carrier::ElidedMt1));
    if !elided && !force_purge {
        return String::new();
    }
    let mut s = format!("\n  hint: {ELIDED_HINT}\n");
    s.push_str(&purge_block(&process_purge_surface(), true));
    s
}

/// The 1-based position of `value` in the process's argv (`argv[0]` is 0), as
/// typed or as the value of a `--flag=value` token; `None` when it is not
/// there (stdin, a file line, a value built in a test).
pub(crate) fn argv_position(value: &str) -> Option<usize> {
    let argv: Vec<String> = std::env::args_os()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    argv.iter()
        .enumerate()
        .skip(1)
        .find(|(_, a)| {
            a.as_str() == value
                || a.split_once('=')
                    .is_some_and(|(f, v)| f.starts_with('-') && v == value)
        })
        .map(|(i, _)| i)
}

/// A typed path or value as a message shows it (§3.2 item 9): as typed, unless
/// `mt_cli::argv::dense_value` is true for it, then `the <flag> value
/// (argument N, L characters)`.
pub(crate) fn shown(flag: &str, value: &str) -> String {
    if not_to_be_shown(value) {
        let n = value.chars().count();
        match argv_position(value) {
            Some(i) => format!("the {flag} value (argument {i}, {n} characters)"),
            None => format!("the {flag} value ({n} characters)"),
        }
    } else {
        value.to_string()
    }
}

/// Whether a message names `value` by its length only.
pub(crate) fn not_to_be_shown(value: &str) -> bool {
    mt_cli::argv::dense_value(value) || is_mini_key(value)
}

/// The shape of a Casascius mini private key: `S`, then 21, 25 or 29 letters and digits. The
/// `0`, `O`, `I` and `l` that base58 does not have are what a person types for others.
fn is_mini_key(value: &str) -> bool {
    matches!(value.len(), 22 | 26 | 30)
        && value.starts_with('S')
        && value.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// What private key a word of a policy looks like, by its shape alone: a key with a wrong
/// character is still nearly the whole key.
pub(crate) fn private_key_word(word: &str) -> Option<&'static str> {
    let lower = word.to_ascii_lowercase();
    if is_mini_key(word) {
        Some("a Casascius mini private key")
    } else if matches!(word.len(), 50..=53)
        && word.bytes().all(|b| b.is_ascii_alphanumeric())
        && word.starts_with(['5', 'K', 'L', '9', 'c'])
    {
        Some("a WIF private key")
    } else if word.len() > 50 && word.get(1..4) == Some("prv") {
        Some("an extended private key")
    } else if lower.starts_with("nsec1") && word.len() > 50 {
        Some("a Nostr private key")
    } else if looks_like_ms1(word)
        // With a character that codex32 does not have, or cut short, it is still the card.
        || lower.starts_with("ms1")
            && word.len() >= 40
            && word.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        Some("an ms1 card")
    } else {
        None
    }
}

/// `text` without the private keys and ms1 cards that stand in the program's
/// arguments, whole or after an `=`: an error names each by its place and length.
/// The last guard before an error is printed, for a key typed where a file name or
/// a path belongs.
pub(crate) fn without_typed_private_keys(text: &str) -> String {
    let argv = std::env::args_os().map(|a| Zeroizing::new(a.to_string_lossy().into_owned()));
    let mut out = text.to_string();
    for (i, arg) in argv.enumerate().skip(1) {
        for word in arg.split(|c: char| !c.is_ascii_alphanumeric()) {
            if private_key_word(word).is_some() && out.contains(word) {
                let n = word.chars().count();
                out = out.replace(word, &format!("(argument {i}, {n} characters)"));
            }
        }
    }
    out
}

/// [`shown`] with the argument number the scan found (rather than the first
/// argv token equal to the value, which may be another flag's value: `--in P
/// --out P`; T1 review r1 M1).
pub(crate) fn shown_at(flag: &str, value: &str, position: Option<usize>) -> String {
    if not_to_be_shown(value) {
        let n = value.chars().count();
        match position.or_else(|| argv_position(value)) {
            Some(i) => format!("the {flag} value (argument {i}, {n} characters)"),
            None => format!("the {flag} value ({n} characters)"),
        }
    } else {
        format!("{flag} {value}")
    }
}

/// A parser's error `detail` about a typed `value` as a message shows it
/// (T1 re-review r3 item 2): unchanged when the value is not
/// `mt_cli::argv::dense_value`; else the value named by [`shown`], with the
/// detail only when it quotes none of the value (no 16 of its letters and
/// digits in a row). Material the classifier does not name (hex with a
/// typo, a PSBT missing its first character) is never printed back.
pub(crate) fn parse_detail(flag: &str, value: &str, detail: &str) -> String {
    if !not_to_be_shown(value) {
        return detail.to_string();
    }
    let norm = |s: &str| -> Zeroizing<Vec<u8>> {
        Zeroizing::new(
            s.bytes()
                .filter(u8::is_ascii_alphanumeric)
                .map(|b| b.to_ascii_lowercase())
                .collect(),
        )
    };
    let (v, d) = (norm(value), norm(detail));
    let quotes = v.windows(16).any(|w| d.windows(16).any(|x| x == w));
    let named = shown(flag, value);
    if quotes {
        format!("{named} does not parse (the parser's message quotes it, so it is not shown)")
    } else {
        format!("{named}: {detail}")
    }
}

impl Scan {
    /// The argv position of the value of the flag with clap id `id`: the
    /// token after `--flag`, or the `--flag=value` token itself.
    pub fn value_position(&self, id: &str) -> Option<usize> {
        self.roles.iter().position(|r| match r {
            Role::Value { id: x } => x == id,
            Role::Flag {
                id: Some(x),
                inline: true,
            } => x == id,
            _ => false,
        })
    }
}

/// Positional `ms1` material admitted under `--allow-argv-secret`, stripped
/// from the argv clap sees and replaced there by `@argv:<N>` (§3.2 item 6).
static ADMITTED_MS1: Mutex<Vec<(usize, Zeroizing<String>)>> = Mutex::new(Vec::new());

/// The placeholder clap sees for an admitted positional.
const PLACEHOLDER: &str = "@argv:";

/// The admitted material a placeholder stands for, or the value unchanged.
/// The copy is `Zeroizing` (T1 review r1 M10): a caller that does not keep
/// it wipes it on drop. Four callers copy it into the plain `String` buckets
/// every card string travels in (FOLLOWUP `toolkit-admitted-values-plain-copies`).
pub(crate) fn resolve_admitted(s: &str) -> Zeroizing<String> {
    if let Some(n) = admitted_index(s) {
        if let Ok(v) = ADMITTED_MS1.lock() {
            if let Some((_, m)) = v.iter().find(|(i, _)| *i == n) {
                return Zeroizing::new(String::clone(m));
            }
        }
    }
    Zeroizing::new(s.to_string())
}

/// The argv position an admitted placeholder (`@argv:<N>`) stands for.
pub(crate) fn admitted_index(s: &str) -> Option<usize> {
    s.strip_prefix(PLACEHOLDER)
        .and_then(|n| n.parse::<usize>().ok())
}

/// One mt1 argument of a call that holds an mt1 input (§2.1): its argv
/// position and value. `-` stays in the list (stdin, at its place).
pub(crate) struct Mt1Arg {
    pub position: usize,
    pub value: Zeroizing<String>,
}

/// An mt1 call on `repair`: `--mt1` typed, or a positional that §3.2 item 8
/// routes. Its positionals and `--mt1=<value>` tokens are the set; they never
/// reach clap (item 6).
pub(crate) struct Mt1Call {
    /// `--mt1` was typed.
    pub typed: bool,
    /// The set's arguments in argument order (positionals and `--mt1=` values).
    pub args: Vec<Mt1Arg>,
    /// The first argument item 8 routed, when `--mt1` was not typed.
    pub routed_by: Option<usize>,
}

/// What the layer hands on. It never refuses: an ms1, mt1 or transaction
/// value on argv is accepted with a warning (§3.2 items 2 and 4).
pub(crate) struct Intake {
    /// The argv clap parses: material taken as input stripped.
    pub argv: Vec<String>,
    /// The mt1 call, on `repair`.
    pub mt1: Option<Mt1Call>,
    /// The scan of the raw argv.
    pub scan: Scan,
}

/// One value-shape finding.
struct Hit {
    position: usize,
    kind: HitKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HitKind {
    /// `argv_carrier` says `Mt1` (or a variant this build does not know).
    Mt1,
    /// `argv_carrier` says `Transaction` (raw hex or a PSBT).
    Transaction,
    /// `argv_carrier` says `ElidedMt1` on a call with `--mt1`.
    ElidedWithMt1,
    /// Holds an ms1 string ([`holds_ms1`]).
    Ms1,
    /// Holds a BIP-39 phrase ([`holds_phrase`]) and no ms1 string.
    Phrase,
    /// An `mt1` prefix on an HRP-routing verb (item 8), shorter than `Mt1`.
    Mt1Prefix,
}

pub(crate) fn chars(n: usize) -> String {
    format!("{n} character{}", if n == 1 { "" } else { "s" })
}

/// The kind a warning names, which picks its channel line.
#[derive(Clone, Copy, PartialEq, Eq)]
enum WarnKind {
    Mt1,
    Transaction,
    Ms1,
    Phrase,
}

/// One warning, ready to print once the call's reader is known.
struct Warning {
    position: usize,
    /// The last position, of a secret typed unquoted over several arguments;
    /// otherwise `position`.
    end: usize,
    length: usize,
    kind: WarnKind,
    /// The token is handed to the reader of its kind.
    taken: bool,
}

/// The call's warnings, held from the layer until the first output.
struct Pending {
    warnings: Vec<Warning>,
    verb: Option<String>,
    /// The verb's own subcommand word, as typed (`ms-shares combine`).
    sub: Option<String>,
    surface: String,
    /// The channel line for a warned phrase.
    phrase_channel: String,
}

static PENDING: Mutex<Option<Pending>> = Mutex::new(None);
static PURGE_PRINTED: AtomicBool = AtomicBool::new(false);
static SECRET_WARNED: AtomicBool = AtomicBool::new(false);
static IN_VALUE_WARNED: AtomicBool = AtomicBool::new(false);
/// §3.3's remedy line, set when the call holds a warned `mt1` group and a
/// later positional that may be a continuation group.
static REMEDY: AtomicU8 = AtomicU8::new(0);

/// Print §3.3's remedy line, once, after the verb's own error (the reader's
/// parse error on `repair`, `UnknownHrp` on the other routing verbs). No
/// value is echoed; the angle-bracket words and the `…` are literal. Every
/// verb that reads an mt1 string is `mnemonic repair`.
pub(crate) fn print_remedy_once() {
    let route = match REMEDY.swap(0, Ordering::Relaxed) {
        0 => return,
        2 => " --mt1",
        _ => "",
    };
    let _ = writeln!(
        std::io::stderr(),
        "if these are groups of one string, quote them as one argument: mnemonic repair{route} \
             '<group> <group> \u{2026}'"
    );
}

/// Item 4 warned an ms1 argument: the old `secret material on argv` advisory
/// for an ms1 value stays silent (Q5).
pub(crate) fn secret_warned() -> bool {
    SECRET_WARNED.load(Ordering::Relaxed)
}

/// The `--in` value itself was warned about: the read error prints alone
/// (§2.1, the `--in` row), since the warning's channel lines and purge block
/// have run.
pub(crate) fn in_value_warned() -> bool {
    IN_VALUE_WARNED.load(Ordering::Relaxed)
}

/// Whether the call's purge block has printed (one per call).
pub(crate) fn purge_printed() -> bool {
    PURGE_PRINTED.load(Ordering::Relaxed)
}

/// Print the pending warnings, once. `taken` is the call's verdict: false
/// forces every ending to the "not taken" one (a clap error or a refusal
/// before any read); true keeps each warning's own. `with_purge` prints the
/// channel lines' blank line and the purge block; the guard's refusal (8)
/// carries the call's one purge block itself.
pub(crate) fn flush_warnings(taken: bool, with_purge: bool) {
    let Some(p) = PENDING.lock().ok().and_then(|mut g| g.take()) else {
        return;
    };
    if p.warnings.is_empty() {
        return;
    }
    let mut s = String::new();
    let mut lines: Vec<String> = Vec::new();
    for w in &p.warnings {
        let taken = taken && w.taken;
        let bearer = "a bearer string (a signed transaction, a PSBT or an mt1 string)";
        let (what, reader) = match w.kind {
            WarnKind::Ms1 => ("a secret (an ms1 share)", "ms1 input"),
            WarnKind::Mt1 => (bearer, "mt1 input"),
            WarnKind::Transaction if taken => (bearer, "mt1 input"),
            WarnKind::Transaction => (bearer, "a transaction or PSBT"),
            WarnKind::Phrase => ("a secret (a BIP-39 phrase)", "phrase input"),
        };
        let ending = if taken {
            format!("It was taken as {reader}.")
        } else {
            format!("It was not taken as {reader}; the channel below names what reads it.")
        };
        let subject = if w.end > w.position {
            format!("arguments {} through {} look", w.position, w.end)
        } else {
            format!("argument {} ({}) looks", w.position, chars(w.length))
        };
        s.push_str(&format!(
            "warning: {subject} like {what}; it is now in your shell history. {ending}\n"
        ));
        lines.push(match w.kind {
            WarnKind::Mt1 => "mnemonic repair --mt1 < FILE   (or --mt1 --in FILE)".to_string(),
            WarnKind::Transaction => format!(
                "none on `{}`; `mt encode --in FILE` (or `mt encode < FILE`) reads a signed raw \
                 transaction or a finalized PSBT",
                p.surface
            ),
            WarnKind::Ms1 => ms1_channel(p.verb.as_deref(), p.sub.as_deref()),
            WarnKind::Phrase => p.phrase_channel.clone(),
        });
    }
    lines.sort_unstable();
    lines.dedup();
    s.push_str("  Use a private channel next time:\n");
    for l in lines {
        s.push_str(&format!("        {l}\n"));
    }
    s.push('\n');
    if with_purge {
        let bearer = p
            .warnings
            .iter()
            .any(|w| matches!(w.kind, WarnKind::Mt1 | WarnKind::Transaction));
        s.push_str(&purge_block(&p.surface, bearer));
        PURGE_PRINTED.store(true, Ordering::Relaxed);
    }
    let _ = std::io::stderr().write_all(s.as_bytes());
}

/// The ms1 channel that exists on this verb, or, on a verb that takes no
/// ms1, the verbs that read one (a remedy never names a channel the verb
/// does not have, uniformity §6h).
fn ms1_channel(verb: Option<&str>, sub: Option<&str>) -> String {
    match verb {
        Some("xpub-search") => "--ms1-stdin".into(),
        Some("import-wallet") => "--ms1 @env:VAR".into(),
        Some("bundle") => "--slot @N.ms1=-".into(),
        Some("convert") => "--from ms1=-".into(),
        Some("restore" | "verify-nonce") => "--from ms1=-   (stdin; or --from ms1=@env:VAR)".into(),
        Some("verify-bundle") => "--ms1 -   (stdin, one card; or --ms1 @env:VAR)".into(),
        Some("inspect") => "--ms1 -   (stdin)".into(),
        Some("repair") => "--ms1 -   (stdin; or --ms1 @env:VAR, or --ms1 --in FILE)".into(),
        Some("ms-shares" | "seed-xor" | "slip39") if sub == Some("split") => {
            "--from ms1=-   (stdin; or --from ms1=@env:VAR)".into()
        }
        Some("seedqr") if sub == Some("encode") => {
            "--from ms1=-   (stdin; or --from ms1=@env:VAR)".into()
        }
        Some("derive-child") => "--from ms1=-   (stdin; or --from ms1=@env:VAR)".into(),
        Some("ms-shares") if sub == Some("combine") => {
            "mnemonic ms-shares combine --share -   (stdin, one share; or \
                              --share @env:VAR, once per share)"
                .into()
        }
        Some(v) => {
            // The other half of these verbs takes one, so the half is named.
            let half = match (v, sub) {
                ("seed-xor" | "slip39" | "seedqr", Some(half)) => format!(" {half}"),
                _ => String::new(),
            };
            format!(
                "none on `mnemonic {v}{half}`, which takes no ms1 card; `mnemonic inspect --ms1 -` \
                 and `mnemonic repair --ms1 -` read one from stdin"
            )
        }
        None => "`mnemonic inspect --ms1 -` or `mnemonic repair --ms1 -` (stdin)".into(),
    }
}

/// Whether the verb reads an ms1 value at this token's role (the "taken"
/// ending of item 4): the verbs `ms1_channel` names a real channel for, and
/// never an `--in` or `--out` value.
fn reads_ms1(verb: Option<&str>, role: &Role) -> bool {
    let id = match role {
        Role::Value { id } => Some(id.as_str()),
        Role::Flag {
            id: Some(id),
            inline: true,
        } => Some(id.as_str()),
        _ => None,
    };
    if matches!(id, Some("input" | "out" | "mk1" | "md1")) {
        return false;
    }
    // `ms-shares` reads an ms1 as `combine --share` and as `split --from ms1=`.
    if verb == Some("ms-shares") {
        return matches!(id, Some("share" | "from"));
    }
    // These read an ms1 only as `--from ms1=`.
    if matches!(
        verb,
        Some("restore" | "verify-nonce" | "seed-xor" | "slip39" | "seedqr" | "derive-child")
    ) {
        return id == Some("from");
    }
    // `convert` reads `--from ms1=`; `bundle`, `verify-bundle` and
    // `import-wallet` read `--slot @N.ms1=` and `--ms1`.
    matches!(
        verb,
        Some(
            "xpub-search"
                | "import-wallet"
                | "bundle"
                | "convert"
                | "verify-bundle"
                | "inspect"
                | "repair"
        )
    )
}

/// Run the layer over the raw argv. `flag_values` are the positions the
/// flag-keyed guard judged SECRET (`argv_guard::value_positions`): they keep
/// that guard's verdict and are not judged again, except that one holding an
/// ms1 string under the override (`admitted`) is warned about as a single
/// string is. Every other token after
/// `argv[0]` is judged (§3.2 "Which tokens"): positionals, flag values (a
/// table value that guard judged public included), `--flag=value` tokens, and
/// dash-led tokens that name no flag, which `argv_carrier` reads without
/// their dashes. Nothing is refused: a hit is warned about (item 2, item 4),
/// the warning held until the call's reader is known (`flush_warnings`).
pub(crate) fn inspect(
    argv: &[String],
    root: &Command,
    flag_values: &[usize],
    admitted: bool,
    refused: bool,
) -> Intake {
    let scan = scan(argv, root);
    let verb = scan.verb.clone();
    let verb_s = verb.as_deref();
    let is_repair = verb_s == Some("repair");
    let routing = verb_s.is_some_and(|v| HRP_ROUTING_VERBS.contains(&v));
    let typed_mt1 = is_repair && scan.typed("mt1");
    let surface = purge_surface(argv, root);

    // An mt1 call (§2.1): `--mt1` typed, or a positional item 8 routes.
    let routed_by = (is_repair && !typed_mt1)
        .then(|| {
            scan.positionals()
                .into_iter()
                .find(|&i| mt1_prefixed(&argv[i]))
        })
        .flatten();
    let mt1_call = typed_mt1 || routed_by.is_some();

    let mut hits: Vec<Hit> = Vec::new();
    for (i, arg) in argv.iter().enumerate().skip(1) {
        let t = arg.as_str();
        if flag_values.contains(&i) {
            if admitted && holds_ms1(t) {
                hits.push(Hit {
                    position: i,
                    kind: HitKind::Ms1,
                });
            }
            continue;
        }
        let judged = !matches!(
            &scan.roles[i],
            Role::Program | Role::Subcommand | Role::DoubleDash
        );
        if !judged {
            continue;
        }
        match carrier_of(t).map(|(c, _)| c) {
            Some(Carrier::Mt1) => {
                hits.push(Hit {
                    position: i,
                    kind: HitKind::Mt1,
                });
                continue;
            }
            Some(Carrier::ElidedMt1) => {
                if mt1_call {
                    hits.push(Hit {
                        position: i,
                        kind: HitKind::ElidedWithMt1,
                    });
                }
                continue;
            }
            // §1.2, §3.2 item 2 (T1 review r1 I2): a signed raw transaction
            // or a finalized PSBT is as bearer as its mt1 form, as in `mt`,
            // except long hex on the one flag that may take it (r3 R3-I1).
            Some(Carrier::Transaction)
                if long_hex_exempt(verb_s, &scan.roles[i])
                    && !carrier_of(t).is_some_and(|(_, v)| psbt_shaped(v)) => {}
            Some(Carrier::Transaction) => {
                hits.push(Hit {
                    position: i,
                    kind: HitKind::Transaction,
                });
                continue;
            }
            None => {}
            // `Carrier` is `#[non_exhaustive]`: a kind this build does not
            // know is bearer.
            Some(_) => {
                hits.push(Hit {
                    position: i,
                    kind: HitKind::Mt1,
                });
                continue;
            }
        }
        if holds_ms1(t) {
            hits.push(Hit {
                position: i,
                kind: HitKind::Ms1,
            });
            continue;
        }
        if routing && scan.roles[i] == Role::Positional && mt1_prefixed(t) {
            hits.push(Hit {
                position: i,
                kind: HitKind::Mt1Prefix,
            });
        } else if verb_s != Some("word-card") && holds_phrase(t) {
            // Word-Card words are BIP-39 words that carry public material.
            hits.push(Hit {
                position: i,
                kind: HitKind::Phrase,
            });
        }
    }

    // The mt1 set (item 6): on an mt1 call every positional and every
    // `--mt1=<value>` token is input, in argument order, and never reaches
    // clap. A routed call gets `--mt1` in clap's argv, as if it were typed.
    let mut clap_argv = argv.to_vec();
    let mut drop: Vec<usize> = Vec::new();
    let mut call: Option<Mt1Call> = None;
    if mt1_call {
        let mut args: Vec<Mt1Arg> = Vec::new();
        for (i, t) in argv.iter().enumerate().skip(1) {
            match &scan.roles[i] {
                Role::Positional => {
                    args.push(Mt1Arg {
                        position: i,
                        value: Zeroizing::new(t.clone()),
                    });
                    drop.push(i);
                }
                Role::Flag {
                    id: Some(id),
                    inline: true,
                } if id == "mt1" => {
                    let v = t.split_once('=').map_or("", |(_, v)| v);
                    args.push(Mt1Arg {
                        position: i,
                        value: Zeroizing::new(v.to_string()),
                    });
                    clap_argv[i] = "--mt1".to_string();
                }
                _ => {}
            }
        }
        call = Some(Mt1Call {
            typed: typed_mt1,
            args,
            routed_by,
        });
    }

    // Warnings, in argument order. An ms1 positional on a verb that reads one
    // is replaced by a placeholder (item 6); everything else stays in argv.
    let in_call = |i: usize| {
        call.as_ref()
            .is_some_and(|c| c.args.iter().any(|a| a.position == i))
    };
    let mut warnings: Vec<Warning> = Vec::new();
    let mut admitted_ms1: Vec<(usize, Zeroizing<String>)> = Vec::new();
    for h in &hits {
        let t = &argv[h.position];
        let role = &scan.roles[h.position];
        let (kind, taken) = match h.kind {
            HitKind::Mt1 | HitKind::ElidedWithMt1 | HitKind::Mt1Prefix => {
                (WarnKind::Mt1, is_repair && in_call(h.position))
            }
            HitKind::Transaction => (WarnKind::Transaction, false),
            HitKind::Phrase => (WarnKind::Phrase, false),
            HitKind::Ms1 => {
                // A guard-judged value is read as ms1 only where it is given
                // as ms1: `--ms1`, `--share`, or an `ms1=` key.
                let as_ms1 = !flag_values.contains(&h.position)
                    || matches!(role, Role::Value { id } if id == "ms1" || id == "share")
                    || matches!(role, Role::Flag { id: Some(id), inline: true } if id == "ms1" || id == "share")
                    || t.contains("ms1=");
                let taken = !mt1_call && as_ms1 && reads_ms1(verb_s, role);
                if taken && routing && *role == Role::Positional && ms1_shaped(t) {
                    admitted_ms1.push((h.position, Zeroizing::new(t.clone())));
                    clap_argv[h.position] = format!("{PLACEHOLDER}{}", h.position);
                }
                (WarnKind::Ms1, taken)
            }
        };
        // A Transaction token in an mt1 call is handed to the mt1 reader.
        let taken = taken || (kind == WarnKind::Transaction && is_repair && in_call(h.position));
        if matches!(role, Role::Value { id } if id == "input")
            || matches!(role, Role::Flag { id: Some(id), inline: true } if id == "input")
        {
            IN_VALUE_WARNED.store(true, Ordering::Relaxed);
        }
        warnings.push(Warning {
            position: h.position,
            end: h.position,
            length: if matches!(role, Role::Flag { id: Some(id), inline: true } if id == "input") {
                t.split_once('=')
                    .map_or(t.as_str(), |(_, value)| value)
                    .chars()
                    .count()
            } else {
                t.chars().count()
            },
            kind,
            taken,
        });
    }
    // Nothing in one argument: a secret typed unquoted is spread over
    // neighbours. A refused call keeps the guard's own message.
    if hits.is_empty() && !refused {
        // The verb may be a word of a list (`address`): the run starts after it.
        let from = if verb.is_some() { 2 } else { 1 };
        let ms1 = ms1_run(argv).or_else(|| damaged_run(argv));
        let run = ms1.map(|r| (r, WarnKind::Ms1)).or_else(|| {
            (verb_s != Some("word-card"))
                .then(|| phrase_run(argv, from, flag_values))
                .flatten()
                .map(|r| (r, WarnKind::Phrase))
        });
        if let Some(((position, end), kind)) = run {
            if end > position {
                warnings.push(Warning {
                    position,
                    end,
                    length: 0,
                    kind,
                    taken: false,
                });
            }
        }
    }
    // §3.3: a warned `mt1` group followed by a positional that reads as no
    // card (no md1, mk1, ms1 or mt1 prefix) may be a continuation group.
    let warned_mt1_positional = hits.iter().any(|h| {
        !matches!(h.kind, HitKind::Ms1 | HitKind::Phrase)
            && scan.roles[h.position] == Role::Positional
    });
    let continuation = scan.positionals().into_iter().any(|i| {
        let t = argv[i].as_str();
        t != "-"
            && !mt1_prefixed(t)
            && !hits.iter().any(|h| h.position == i)
            && crate::repair::classify_hrp_prefix(t).is_err()
    });
    REMEDY.store(
        if !routing || !warned_mt1_positional || !continuation {
            0
        } else if typed_mt1 && hits.iter().any(|h| h.kind == HitKind::ElidedWithMt1) {
            2
        } else {
            1
        },
        Ordering::Relaxed,
    );
    SECRET_WARNED.store(
        warnings.iter().any(|w| w.kind == WarnKind::Ms1),
        Ordering::Relaxed,
    );
    if let Ok(mut v) = ADMITTED_MS1.lock() {
        v.extend(admitted_ms1);
    }
    if let Ok(mut g) = PENDING.lock() {
        let sub = scan
            .roles
            .iter()
            .enumerate()
            .filter(|(_, r)| **r == Role::Subcommand)
            .nth(1)
            .map(|(i, _)| argv[i].clone());
        *g = Some(Pending {
            warnings,
            verb: verb.clone(),
            sub,
            surface,
            phrase_channel: argv_guard::window_channel(argv),
        });
    }

    let mut out: Vec<String> = Vec::with_capacity(clap_argv.len() + 1);
    for (i, t) in clap_argv.into_iter().enumerate() {
        if drop.contains(&i) {
            continue;
        }
        out.push(t);
        if routed_by.is_some()
            && i == scan
                .roles
                .iter()
                .position(|r| *r == Role::Subcommand)
                .unwrap_or(1)
        {
            out.push("--mt1".to_string());
        }
    }
    Intake {
        argv: out,
        mt1: call,
        scan,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The streaming predicate is ms's, on ms's own rows (mnemonic-secret
    /// `ba72a5c` `looks_like_ms1_tests`), against ms's allocating oracle.
    #[test]
    fn looks_like_ms1_matches_ms_codec_on_its_own_rows() {
        fn old(raw: &str) -> bool {
            let t: String = raw
                .trim()
                .to_ascii_lowercase()
                .chars()
                .filter(|c| !c.is_whitespace() && *c != '-' && *c != ',')
                .collect();
            t.len() >= 48
                && t.starts_with("ms1")
                && t[3..]
                    .chars()
                    .all(|c| "qpzry9x8gf2tvdw0s3jn54khce6mua7l".contains(c))
        }
        let body = "0entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq";
        let cases = [
            String::new(),
            "ms1".into(),
            format!("ms1{body}"),
            format!("MS1{}", body.to_uppercase()),
            format!("  ms1{body}  "),
            format!("ms1{}-{}", &body[..10], &body[10..]),
            format!("ms1 {} , {}", &body[..10], &body[10..]),
            format!("ms1{}", &body[..44]),
            format!("ms1{}", &body[..45]),
            format!("ms1{}b", &body[..44]),
            format!("ms1{}é", &body[..44]),
            format!("mx1{body}"),
            format!("1ms{body}"),
            "ms1-2026-08-23-backup.txt".into(),
            "correct horse battery staple".into(),
            format!("m s 1{body}"),
        ];
        for c in &cases {
            assert_eq!(looks_like_ms1(c), old(c), "{c:?}");
        }
        assert!(looks_like_ms1(&format!("ms1{body}")));
        assert!(!looks_like_ms1("ms1x"));
    }

    /// A global allocator for this unit-test binary that counts the
    /// allocations made on the CURRENT thread (nextest runs each test in its
    /// own process; the count is per thread, so a parallel `cargo test` run
    /// is not confused by other tests).
    mod counting {
        use std::alloc::{GlobalAlloc, Layout, System};
        use std::cell::Cell;

        thread_local! {
            pub static COUNT: Cell<usize> = const { Cell::new(0) };
        }

        pub struct Counting;

        fn bump() {
            let _ = COUNT.try_with(|c| c.set(c.get() + 1));
        }

        // SAFETY: every call is forwarded unchanged to `System`; the only
        // addition is a thread-local counter that itself never allocates.
        unsafe impl GlobalAlloc for Counting {
            unsafe fn alloc(&self, l: Layout) -> *mut u8 {
                bump();
                unsafe { System.alloc(l) }
            }
            unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
                bump();
                unsafe { System.alloc_zeroed(l) }
            }
            unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
                bump();
                unsafe { System.realloc(p, l, n) }
            }
            unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
                unsafe { System.dealloc(p, l) }
            }
        }

        pub fn allocations_in(f: impl FnOnce()) -> usize {
            let before = COUNT.with(Cell::get);
            f();
            COUNT.with(Cell::get) - before
        }
    }

    #[global_allocator]
    static COUNTING: counting::Counting = counting::Counting;

    /// design/SPEC_repair_move.md §5 (T1 review r1 M4): the `looks_like_ms1`
    /// copy allocates nothing, on matching and non-matching tokens alike,
    /// grouped and uppercase ones included (it runs on every argv token,
    /// phrases among them). `mt1_prefixed` streams the same way.
    #[test]
    fn looks_like_ms1_allocates_nothing() {
        let body = "0entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq";
        let tokens = [
            format!("ms1{body}"),
            format!("  MS1{}  ", body.to_uppercase()),
            format!("ms1 {} , {}", &body[..10], &body[10..]),
            format!("ms1{}é", &body[..44]),
            "abandon abandon abandon abandon abandon about".to_string(),
            "ms1-2026-08-23-backup.txt".to_string(),
        ];
        let mut hits = 0usize;
        let n = counting::allocations_in(|| {
            for t in &tokens {
                hits += usize::from(looks_like_ms1(t));
                hits += usize::from(mt1_prefixed(t));
            }
        });
        assert_eq!(n, 0, "looks_like_ms1 / mt1_prefixed allocated {n} times");
        assert_eq!(hits, 3, "the three ms1 rows match");
        // The counter counts: a deliberate allocation is seen.
        let n = counting::allocations_in(|| {
            std::hint::black_box(String::from("x").repeat(4));
        });
        assert!(n >= 1, "the counting allocator counts");
    }

    #[test]
    fn mt1_prefix_any_length_and_confusables() {
        assert!(mt1_prefixed("mt1p"));
        assert!(mt1_prefixed("MTLp9h8"));
        assert!(mt1_prefixed("mti-p9h8"));
        assert!(mt1_prefixed("mt1o0b1"));
        assert!(!mt1_prefixed("mt1"));
        assert!(!mt1_prefixed("md1qq"));
        assert!(!mt1_prefixed("mt1-backup.txt"));
    }
}

#[cfg(test)]
#[path = "../tests/history_text/mod.rs"]
mod history_text;

#[cfg(test)]
mod history_text_tests {
    use super::{history_block, history_text};

    #[test]
    fn the_history_text_is_word_for_word_on_every_system() {
        for system in ["linux", "macos", "windows"] {
            assert_eq!(
                history_block("tool verb", system).join("\n"),
                history_text::text("tool verb", system).join("\n"),
                "{system}"
            );
        }
    }
}
