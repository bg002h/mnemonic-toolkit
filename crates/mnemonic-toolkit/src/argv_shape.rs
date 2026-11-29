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

use clap::Command;
use mt_cli::argv::{admitted_form, argv_carrier, split_flag_value, Carrier};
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
/// `sed` pattern (mt's `purge_surface` rule).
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

/// The history-purge block, indented, naming `surface`.
pub(crate) fn purge_block(surface: &str) -> String {
    let mut s = String::new();
    for l in mnemonic_io_lib::remedy::history_purge_block(surface).lines() {
        s.push_str("  ");
        s.push_str(l);
        s.push('\n');
    }
    s
}

/// §3.2 item 3's hint, for a value the toolkit will not print back.
pub(crate) const ELIDED_HINT: &str = "if this is an elided `mt1` chunk, it is bearer and is now in your shell \
history: purge it (recipe below) and use `mnemonic repair --mt1 < FILE`; if it is a damaged md1 or mk1 \
string whose `1` was lost or read as `l`, pass it as `--md1 -` or `--mk1 -` with `--max-indel 1`";

/// The hint line, and the purge block when `t` reads as an elided `mt1` chunk
/// (or `force_purge`). Empty when neither applies.
pub(crate) fn elided_hint(t: &str, force_purge: bool) -> String {
    let elided = matches!(argv_carrier(t), Some(Carrier::ElidedMt1));
    if !elided && !force_purge {
        return String::new();
    }
    let mut s = format!("\n  hint: {ELIDED_HINT}\n");
    s.push_str(&purge_block(&process_purge_surface()));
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
    if mt_cli::argv::dense_value(value) {
        let n = value.chars().count();
        match argv_position(value) {
            Some(i) => format!("the {flag} value (argument {i}, {n} characters)"),
            None => format!("the {flag} value ({n} characters)"),
        }
    } else {
        value.to_string()
    }
}

/// [`shown`] with the argument number the scan found (rather than the first
/// argv token equal to the value, which may be another flag's value: `--in P
/// --out P`; T1 review r1 M1).
pub(crate) fn shown_at(flag: &str, value: &str, position: Option<usize>) -> String {
    if mt_cli::argv::dense_value(value) {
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
    if !mt_cli::argv::dense_value(value) {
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

/// What the layer hands on when it does not refuse.
pub(crate) struct Intake {
    /// The argv clap parses: admitted material stripped.
    pub argv: Vec<String>,
    /// `mt1` material admitted under the override, one string per line.
    pub mt1_material: Option<Vec<u8>>,
    /// The scan of the raw argv.
    pub scan: Scan,
}

/// The layer's verdict.
pub(crate) enum Outcome {
    /// Nothing refused.
    Proceed(Intake),
    /// Refused before clap: the exit code and the whole text for stderr.
    Refuse { code: u8, text: String },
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
    /// ms1-shaped.
    Ms1,
    /// An `mt1` prefix on an HRP-routing verb (item 8), shorter than `Mt1`.
    Mt1Prefix,
}

fn chars(n: usize) -> String {
    format!("{n} character{}", if n == 1 { "" } else { "s" })
}

/// The ms1 channel that exists on this verb, or, on a verb that takes no
/// ms1, the verbs that read one (a remedy never names a channel the verb
/// does not have, uniformity §6h).
fn ms1_channel(verb: Option<&str>) -> String {
    match verb {
        Some("xpub-search") => "--ms1-stdin".into(),
        Some("import-wallet") => "--ms1 @env:VAR".into(),
        Some("bundle") => "--slot @N.ms1=-".into(),
        Some("convert") => "--from ms1=-".into(),
        Some("verify-bundle") => "--ms1 -   (stdin, one card; or --ms1 @env:VAR)".into(),
        Some("inspect") => "--ms1 -   (stdin)".into(),
        Some("repair") => "--ms1 -   (stdin; or --ms1 @env:VAR, or --ms1 --in FILE)".into(),
        Some(v) => format!(
            "none on `mnemonic {v}`, which takes no ms1 card; `mnemonic inspect --ms1 -` and \
             `mnemonic repair --ms1 -` read one from stdin"
        ),
        None => "`mnemonic inspect --ms1 -` or `mnemonic repair --ms1 -` (stdin)".into(),
    }
}

/// Run the layer over the raw argv. `flag_values` are the positions the
/// flag-keyed guard judged SECRET (`argv_guard::value_positions`: refused
/// there, or admitted there under the override): they keep that guard's
/// verdict and are not judged again. Every other token after `argv[0]` is
/// judged (§3.2 "Which tokens"): positionals, flag values (a table value that
/// guard judged public included), `--flag=value` tokens, and dash-led tokens
/// that name no flag, which `argv_carrier` reads without their dashes.
pub(crate) fn inspect(argv: &[String], root: &Command, flag_values: &[usize]) -> Outcome {
    let scan = scan(argv, root);
    let verb = scan.verb.clone();
    let verb_s = verb.as_deref();
    let is_repair = verb_s == Some("repair");
    let routing = verb_s.is_some_and(|v| HRP_ROUTING_VERBS.contains(&v));
    let mt1_switch = is_repair && scan.typed("mt1");
    let overridden = scan.typed("allow_argv_secret");
    let surface = purge_surface(argv, root);

    // `--mt1=<anything>` (§2.1): a switch with a value is refused, whatever
    // the value, before anything else is said about it.
    if is_repair {
        for (i, t) in argv.iter().enumerate().skip(1) {
            if matches!(scan.roles[i], Role::Flag { .. }) {
                if let Some(v) = t.strip_prefix("--mt1=") {
                    let classified = argv_carrier(t).is_some() || mt1_prefixed(v);
                    let mut text = format!(
                        "mnemonic repair: refused: `--mt1` takes no value, and argument {i} gave it one \
                         ({} after `=`). The value is not shown.\n  \
                         `--mt1` reads the set only from a file or stdin: `mnemonic repair --mt1 < FILE` \
                         or `mnemonic repair --mt1 --in FILE`.\n  Nothing was read and nothing was written.\n",
                        chars(v.chars().count())
                    );
                    if classified {
                        text.push_str(BEARER_SENTENCE);
                        text.push_str(&purge_block(&surface));
                    }
                    return Outcome::Refuse {
                        code: crate::exit_code::REFUSED,
                        text,
                    };
                }
            }
        }
    }

    let mut hits: Vec<Hit> = Vec::new();
    for (i, arg) in argv.iter().enumerate().skip(1) {
        let t = arg.as_str();
        if flag_values.contains(&i) {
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
                if mt1_switch {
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
        if ms1_shaped(t) {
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
        }
    }

    // Under the override, the mt1 and ms1 tokens are admitted and stripped
    // (item 6). An item-8 prefix is never admitted (`argv_carrier` does not
    // name it), so it stays a refusal.
    let mut clap_argv = argv.to_vec();
    let mut mt1_lines: Vec<String> = Vec::new();
    let mut admitted_ms1: Vec<(usize, Zeroizing<String>)> = Vec::new();
    let mut strip: Vec<usize> = Vec::new();
    let mut refused: Vec<&Hit> = Vec::new();
    for h in &hits {
        let admit = overridden && h.kind != HitKind::Mt1Prefix;
        if !admit {
            refused.push(h);
            continue;
        }
        let t = &argv[h.position];
        match h.kind {
            HitKind::Mt1 | HitKind::ElidedWithMt1 | HitKind::Transaction => {
                let (carrier, value) = carrier_of(t).unwrap_or((Carrier::Mt1, t.as_str()));
                mt1_lines.push(admitted_form(carrier, value));
                match (&scan.roles[h.position], split_flag_value(t).0) {
                    (Role::Flag { inline: true, .. }, Some(flag)) if flag.starts_with("--") => {
                        clap_argv[h.position] = flag.to_string();
                    }
                    _ => strip.push(h.position),
                }
            }
            HitKind::Ms1 => {
                admitted_ms1.push((h.position, Zeroizing::new(t.clone())));
                clap_argv[h.position] = format!("{PLACEHOLDER}{}", h.position);
            }
            HitKind::Mt1Prefix => unreachable!("never admitted"),
        }
    }

    if !refused.is_empty() {
        return Outcome::Refuse {
            code: crate::exit_code::REFUSED,
            text: shape_refusal(argv, &refused, verb_s, &surface),
        };
    }

    // `--mt1` with a positional other than one bare `-` (§2.1): refused
    // whatever its shape or length. What the override admitted is no longer a
    // positional.
    if mt1_switch {
        let left: Vec<usize> = scan
            .positionals()
            .into_iter()
            .filter(|i| !strip.contains(i))
            .collect();
        let dashes = left.iter().filter(|&&i| argv[i] == "-").count();
        let bad: Vec<usize> = left.iter().copied().filter(|&i| argv[i] != "-").collect();
        if !bad.is_empty() || dashes > 1 {
            let i = bad.first().copied().unwrap_or_else(|| left[1]);
            let t = &argv[i];
            let mut text = format!(
                "mnemonic repair: refused: a value was given on the command line with `--mt1` \
                 (argument {i}, {}); `--mt1` reads only `--in FILE` or stdin.\n  \
                 The value is not shown. Nothing was read and nothing was written.\n",
                chars(t.chars().count())
            );
            if argv_carrier(t).is_some() || mt1_prefixed(t) {
                text.push_str(BEARER_SENTENCE);
                text.push_str(&purge_block(&surface));
            }
            return Outcome::Refuse {
                code: crate::exit_code::REFUSED,
                text,
            };
        }
    }

    if !mt1_lines.is_empty() && !mt1_switch {
        return Outcome::Refuse {
            code: crate::exit_code::USAGE,
            text: "mnemonic: mt1 or transaction material was admitted by --allow-argv-secret, but \
                   `--mt1` was not given: only `mnemonic repair --mt1` reads mt1 strings, and no \
                   mnemonic verb takes a transaction. Nothing was read.\n"
                .to_string(),
        };
    }

    if let Ok(mut v) = ADMITTED_MS1.lock() {
        v.extend(admitted_ms1);
    }
    let clap_argv: Vec<String> = clap_argv
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !strip.contains(i))
        .map(|(_, t)| t)
        .collect();
    let mt1_material = (!mt1_lines.is_empty()).then(|| {
        let mut b = mt1_lines.join("\n").into_bytes();
        b.push(b'\n');
        b
    });
    Outcome::Proceed(Intake {
        argv: clap_argv,
        mt1_material,
        scan,
    })
}

const BEARER_SENTENCE: &str =
    "  It reads as an mt1 string, which is BEARER: anyone who reads it can broadcast \
the transaction. It is now in your shell history; purge it:\n\n";

fn shape_refusal(argv: &[String], hits: &[&Hit], verb: Option<&str>, surface: &str) -> String {
    let mut s = String::from("mnemonic: refused:\n");
    let mut channels: Vec<String> = Vec::new();
    for h in hits {
        let t = &argv[h.position];
        let what = match h.kind {
            HitKind::Mt1 | HitKind::ElidedWithMt1 | HitKind::Mt1Prefix => {
                channels.push("mnemonic repair --mt1 < FILE   (or --mt1 --in FILE)".into());
                "an mt1 string -- BEARER: anyone who reads it can broadcast the transaction"
            }
            HitKind::Transaction => {
                channels.push(
                    "none: no mnemonic verb takes a transaction. Keep it in a FILE and hand \
                     the file (or stdin) to the tool that reads it"
                        .into(),
                );
                "a raw transaction or PSBT -- BEARER: anyone who reads it can broadcast it"
            }
            HitKind::Ms1 => {
                channels.push(ms1_channel(verb));
                "a codex32 (ms1) card -- seed-equivalent"
            }
        };
        s.push_str(&format!(
            "  argument {} on ARGV reads as {what} -- {}. Nothing about it is printed here.\n",
            h.position,
            chars(t.chars().count())
        ));
    }
    channels.sort_unstable();
    channels.dedup();
    s.push_str(
        "  Refused BEFORE the command line was parsed; nothing was read and nothing was written.\n  \
         argv is public: /proc, `ps` and your shell history all keep a copy.\n  \
         Use a private channel instead:\n",
    );
    for c in channels {
        s.push_str(&format!("        {c}\n"));
    }
    s.push('\n');
    s.push_str(&purge_block(surface));
    s.push_str(
        "\n  If argv is safe where you are -- a single-user air-gapped box, an amnesic Tails \
         session -- `--allow-argv-secret` proceeds (an mt1 string then needs `repair --mt1`).\n",
    );
    s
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
