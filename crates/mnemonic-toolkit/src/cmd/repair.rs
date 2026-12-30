//! `mnemonic repair` subcommand — BCH error-correction for m-format cards.
//!
//! Realizes `design/IMPLEMENTATION_PLAN_repair_v0_22.md` §2.2. Wraps the
//! library at `crate::repair::repair_card` with:
//!   - flag-repeated input (`--ms1 <s>` / `--mk1 <s> --mk1 <s> …` /
//!     `--md1 <s> --md1 <s> …`); exactly one HRP group per invocation
//!   - special value `-` on any single flag reads chunks from stdin
//!     (one chunk per line; blank lines skipped)
//!   - text-form or JSON-form output (D14)
//!   - D9 sensitive-secret stderr warning when corrected ms1 hits stdout
//!
//! Exit codes (`SPEC_constellation_exit_codes.md` §3; D26's meanings, new numbers):
//!   - 0 — all chunks already valid and every string decodes (an incomplete
//!         md1 or mk1 set of clean chunks included)
//!   - 16 — REPAIRED: a blessed correction (mk1/md1 full-set reassembly-
//!         confirmed), a unique full-checksum indel, or a correction in an
//!         INCOMPLETE mk1 or md1 chunk set, a lone chunk included (verifiable
//!         by reassembly later; decision 7)
//!   - 20 — 16 + 4, verify before trusting: a correction with no oracle (ms1
//!         substitution-correction — Cycle F; non-chunked md1; ambiguous or
//!         substitution-bearing indel)
//!   - 22 — 20 + 2: a corrected single string printed although it does not
//!         decode as a card (decision 6): ms1, a non-chunked md1 (F-642's
//!         unreadable wire version included), a single-string mk1
//!   - 18 — 16 + 2: a corrected mk1 chunk whose header does not parse,
//!         printed (decision 6); a clean one adds only 2
//!   - non-zero ToolkitError exit per `error.rs::exit_code()` on failure,
//!         nothing printed: an uncorrectable string, a clean string or
//!         complete set that does not decode, a corrected complete set that
//!         does not reassemble

use crate::error::ToolkitError;
use crate::indel::{IndelCandidate, IndelDirection, IndelOutcome, IndelRegion};
use crate::repair::{self, CardArgs, CardKind, RepairError, RepairOutcome};
use crate::secret_string::SecretString;
use clap::{ArgGroup, Args};
use std::io::{Read, Write};

#[derive(Args, Debug, Clone)]
#[command(group(
    // v0.24.0 §2.C.1 (D35 fold) — drop cross-HRP `conflicts_with_all` on
    // the three flag args. Cards self-identify by HRP; mixed-HRP invocations
    // are valid (`mnemonic repair ms1xxx mk1yyy md1zzz`). The ArgGroup
    // continues to require at-least-one of {--ms1, --mk1, --md1}; the new
    // positional `extra_strings` carries `required_unless_present_any` of
    // the three flags so an invocation with only positionals still parses.
    ArgGroup::new("kind")
        .args(["ms1", "mk1", "md1"])
        .required(false)
        .multiple(true),
))]
pub struct RepairArgs {
    /// One ms1 string to repair. `-` reads it from stdin, `@env:VAR` from the
    /// environment, and `--ms1` with no value reads it from `--in FILE`. A
    /// card wrapped over two lines is joined when no single line is a whole
    /// ms1. A literal value is secret material on argv: it is used as
    /// given, with a warning. May be combined with --mk1 / --md1.
    #[arg(long, value_name = "MS1", num_args = 0..=1)]
    pub ms1: Option<Option<String>>,

    /// One or more mk1 chunks to repair (repeating flag). Use `-` on a
    /// single occurrence to read chunks from stdin (one per line).
    /// May be combined with --ms1 / --md1 per D35.
    #[arg(long, value_name = "MK1")]
    pub mk1: Vec<String>,

    /// One or more md1 chunks to repair (repeating flag). Use `-` on a
    /// single occurrence to read chunks from stdin (one per line).
    /// May be combined with --ms1 / --mk1 per D35.
    #[arg(long, value_name = "MD1")]
    pub md1: Vec<String>,

    /// Repair an mt1 set (a transaction's strings) with `mt`'s own repair:
    /// the same output, refusals and exit status as `mt repair`. A plain
    /// switch: the set is the positionals (a `-` reads stdin at its place),
    /// then the `--in FILE` lines. With --mt1, do not combine a bare `-` with --in
    /// (two inputs, exit 64). An mt1 string on the command line is used
    /// as given, with a warning that it is in your shell history (mt1 strings
    /// are bearer). Alone in a call: no other kind, `--json`, `--max-indel` or
    /// `--max-subst`.
    #[arg(long)]
    pub mt1: bool,

    /// Read the strings from FILE. Without --mt1: md1, mk1 and ms1 strings,
    /// one per line, routed by HRP, combinable with typed strings; with
    /// `--ms1` and no value, FILE holds that one ms1. With --mt1: the mt1 set. `-` reads stdin; a file named `-` is `./-`.
    #[arg(long = "in", value_name = "FILE")]
    pub input: Option<std::path::PathBuf>,

    /// Write the repaired ms1 (or, with --mt1, the repaired mt1 set) to FILE,
    /// created 0600. With --ms1, stdout carries no report and no repaired ms1,
    /// and --json prints only public fields (as `ms repair --out`); with --mt1,
    /// nothing goes to stdout. Only with --ms1 or --mt1. A corrected string that
    /// is not a card or share, or a candidate that is not confirmed, is not written (ms1
    /// only; with --mt1 the file is written as `mt repair` writes it).
    #[arg(long, value_name = "FILE")]
    pub out: Option<std::path::PathBuf>,

    /// With --mt1: elide every chunk but chunk 1, by chunk number (as `mt
    /// repair --elide-prefix`).
    #[arg(long)]
    pub elide_prefix: bool,

    /// With --mt1: group each printed mt1 string in groups of N characters
    /// (as `mt repair --group-size`); 0 (the default) prints it unbroken.
    #[arg(long, value_name = "N", default_value_t = 0)]
    pub group_size: usize,

    /// With --mt1: the group separator, whitespace only and never a newline:
    /// the keyword `space` (the default) or the literal whitespace.
    #[arg(long, value_name = "SEPARATOR", default_value = "space", value_parser = parse_mt_separator)]
    pub separator: String,

    /// With --mt1: proceed even though stdout is a world-readable file.
    #[arg(long)]
    pub allow_world_readable: bool,

    /// Emit a single JSON envelope on stdout instead of the text-form
    /// report (D14 — auto-fire short-circuit ALWAYS emits text-form
    /// regardless of this flag; this affects ONLY the standalone subcommand).
    #[arg(long)]
    pub json: bool,

    /// Maximum insert/delete (indel) distance to search when a chunk fails
    /// normal repair — recovers a single transcribed character that was added
    /// (too long) or dropped (too short). 0 disables (default). ms1/mk1/md1.
    #[arg(long, value_name = "N", default_value_t = 0, value_parser = clap::value_parser!(u8).range(0..=4))]
    pub max_indel: u8,

    /// Also tolerate up to E substitution (wrong-but-in-place) errors alongside the
    /// indels (default 0 = pure indel). A recovery that used a substitution is printed
    /// as a VERIFY-ME candidate (exit 20 = 16 + 4), not a confident correction. ms1/mk1/md1.
    #[arg(long, value_name = "E", default_value_t = 0, value_parser = clap::value_parser!(u8).range(0..=4))]
    pub max_subst: u8,

    /// Strings to repair, each routed by its HRP (`ms1` / `mk1` / `md1`);
    /// `-` reads them from stdin, one per line. A positional ms1 is secret
    /// material on argv: it is used as given, with a warning. An mt1 string
    /// makes the call an mt1 call, as if --mt1 were given.
    #[arg(
        value_name = "STRING",
        num_args = 0..,
        required_unless_present_any = ["ms1", "mk1", "md1", "mt1", "input"],
    )]
    pub extra_strings: Vec<String>,
}

/// `--separator` for `--mt1`: `space`, or a literal of whitespace with no
/// newline (mt's own rule, `separator_guard`). `hyphen` and `comma` are refused
/// here as on every grouping carrier (`SPEC_constellation_cli_uniformity` 6c).
fn parse_mt_separator(s: &str) -> Result<String, String> {
    if s == "space" {
        return Ok(" ".to_string());
    }
    if !s.is_empty() && s.chars().all(char::is_whitespace) && !s.contains(['\n', '\r']) {
        return Ok(s.to_string());
    }
    Err("the mt1 separator is whitespace only, never a newline -- pass `space` or the literal \" \". \
         `hyphen` and `comma` were retired (SPEC_constellation_cli_uniformity 6c): mt's decoder \
         strips whitespace and nothing else"
        .to_string())
}

/// The inputs `resolve_groups` routes, after `--in`, the `-` positional,
/// `@env:VAR` and admitted argv material are read (§2.1).
struct Inputs {
    ms1: Option<String>,
    mk1: Vec<String>,
    md1: Vec<String>,
    extra: Vec<String>,
    /// ms1 strings read from stdin, `--in` or `@env:VAR`.
    private_ms1: Vec<String>,
    /// Lines that read as mt1 (§3.2 item 8), from `-` or `--in`: they make
    /// the call an mt1 call (§2.1).
    mt1_lines: Vec<String>,
    /// The first mt1 line: its number and source.
    mt1_first: Option<(usize, String)>,
    /// The first line routed as another kind: number, source, length, kind.
    other_first: Option<(usize, String, usize, &'static str)>,
}

impl CardArgs for Inputs {
    fn ms1(&self) -> Option<&String> {
        self.ms1.as_ref()
    }
    fn mk1(&self) -> &[String] {
        &self.mk1
    }
    fn md1(&self) -> &[String] {
        &self.md1
    }
    fn extra_strings(&self) -> &[String] {
        &self.extra
    }
    fn private_ms1(&self) -> &[String] {
        &self.private_ms1
    }
}

impl CardArgs for RepairArgs {
    fn ms1(&self) -> Option<&String> {
        self.ms1.as_ref().and_then(|o| o.as_ref())
    }
    fn mk1(&self) -> &[String] {
        &self.mk1
    }
    fn md1(&self) -> &[String] {
        &self.md1
    }
    fn extra_strings(&self) -> &[String] {
        &self.extra_strings
    }
}

/// The non-blank lines of `text`, trimmed.
fn text_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect()
}

/// `--in -` is stdin (FIX_in_dash_stdin D4, §6j J1): a `-` positional placed
/// after the last positional. A file named `-` is `./-`.
fn in_is_dash(args: &RepairArgs) -> bool {
    args.input.as_deref() == Some(std::path::Path::new("-"))
}

/// `--in FILE` as a file: `None` for `--in -`, which is stdin.
fn in_file(args: &RepairArgs) -> Option<&std::path::Path> {
    args.input.as_deref().filter(|_| !in_is_dash(args))
}

/// Read `--in FILE` as text. A path is named only when it is not dense
/// (§2.1's `--in` row, §3.2 item 9); a dense one is named by position, with
/// the hint and the purge block. Unreadable: 32.
fn read_in(path: &std::path::Path) -> Result<zeroize::Zeroizing<String>, ToolkitError> {
    let shown_path = path.to_string_lossy();
    std::fs::read(path)
        .map_err(|e| {
            let p = crate::argv_shape::shown("--in", &shown_path);
            if crate::argv_shape::not_to_be_shown(&shown_path) {
                // §2.1, the `--in` row: a value the call's warning already
                // named prints alone; the warning's channel lines and purge
                // block have run.
                let hint = if crate::argv_shape::in_value_warned() {
                    String::new()
                } else {
                    crate::argv_shape::elided_hint(&shown_path, true)
                };
                ToolkitError::IoFailure(format!("repair: {p} could not be opened: {e}{hint}"))
            } else {
                // §6j J9: a file is named by its flag, never by its path.
                ToolkitError::IoFailure(format!("repair: cannot read the --in file: {e}"))
            }
        })
        .and_then(|b| {
            String::from_utf8(b)
                .map(zeroize::Zeroizing::new)
                .map_err(|err| {
                    let _bytes = zeroize::Zeroizing::new(err.into_bytes());
                    ToolkitError::BadInput("repair: the --in file is not UTF-8 text".to_string())
                })
        })
        .map(|mut text| {
            drop_bom(&mut text);
            text
        })
}

/// §6j J4: one leading UTF-8 byte order mark is not part of the text. It is removed from
/// the buffer already read (no second copy); a second mark, or one at the start of a later
/// line, stays in its line.
fn drop_bom(text: &mut String) {
    if text.starts_with('\u{feff}') {
        text.drain(..3);
    }
}

/// Route the lines of `--in` or the `-` positional by HRP. A line that begins
/// `mt1` (any length, §3.2 item 8) makes the call an mt1 call: it is kept for
/// the set, with no warning (it is not in shell history). A line that cannot
/// be routed is refused by line number and length, never by its text (2).
fn route_lines(text: &str, source: &str, into: &mut Inputs) -> Result<(), ToolkitError> {
    if let Some(ms1) = repair::lone_wrapped_ms1(text) {
        if into.other_first.is_none() {
            into.other_first = Some((1, source.to_string(), ms1.chars().count(), "ms1"));
        }
        into.ms1_lines_push(&ms1);
        return Ok(());
    }
    for (n, line) in text
        .lines()
        .map(str::trim)
        .enumerate()
        .filter(|(_, line)| !line.is_empty())
    {
        let len = line.chars().count();
        if crate::argv_shape::mt1_prefixed(line) {
            if into.mt1_first.is_none() {
                into.mt1_first = Some((n + 1, source.to_string()));
            }
            into.mt1_lines.push(line.to_owned());
            continue;
        }
        let kind = match repair::classify_hrp_prefix(line) {
            Ok(CardKind::Ms1) => {
                into.ms1_lines_push(line);
                "ms1"
            }
            Ok(CardKind::Mk1) => {
                into.mk1.push(line.to_owned());
                "mk1"
            }
            Ok(CardKind::Md1) => {
                into.md1.push(line.to_owned());
                "md1"
            }
            Err(_) => {
                return Err(ToolkitError::UnknownHrp {
                    at: format!("line {} of {source}", n + 1),
                    len,
                    hint: String::new(),
                    expected_one_of: vec!["ms1", "mk1", "md1", "mt1"],
                })
            }
        };
        if into.other_first.is_none() {
            into.other_first = Some((n + 1, source.to_string(), len, kind));
        }
    }
    Ok(())
}

impl Inputs {
    fn ms1_lines_push(&mut self, line: &str) {
        // A routed ms1 line came through a private channel.
        self.private_ms1.push(line.to_string());
    }
}

/// The device and inode of a file, pipe or terminal, where the platform has them.
#[cfg(unix)]
fn file_id(m: &std::fs::Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    Some((m.dev(), m.ino()))
}

/// Whether `out` names the file, pipe or terminal stdout is already writing to.
#[cfg(unix)]
fn same_file_as_stdout(out: &std::path::Path) -> bool {
    use std::os::fd::AsFd;
    let Ok(fd) = std::io::stdout().as_fd().try_clone_to_owned() else {
        return false;
    };
    let stdout = std::fs::File::from(fd).metadata().ok();
    let out = std::fs::metadata(out).ok();
    matches!(
        (stdout.as_ref().and_then(file_id), out.as_ref().and_then(file_id)),
        (Some(a), Some(b)) if a == b
    )
}

#[cfg(not(unix))]
fn same_file_as_stdout(_out: &std::path::Path) -> bool {
    false
}

/// §2.1: `--out` may be neither stdout nor the `--in` file (8, before any
/// read). The value is shown by §3.2 item 9's rule, named by its OWN argument
/// number (the scan's, not the first equal token's: `--in P --out P`), with
/// the purge block when it is dense (T1 review r1 M1).
fn out_conflict(
    out: &std::path::Path,
    input: Option<&std::path::Path>,
    scan: &crate::argv_shape::Scan,
) -> Option<String> {
    let alias = matches!(
        out.to_str(),
        Some("-" | "/dev/stdout" | "/dev/fd/1" | "/proc/self/fd/1")
    );
    let fd = crate::stdio_alias::stdio_alias_of(out);
    let why = if alias || fd == Some(1) || same_file_as_stdout(out) {
        "is stdout, which already carries the output; the repaired strings go to \
         stdout or to a separate --out file, never to both"
    } else if fd == Some(2) {
        "is stderr, which carries the messages; the repaired strings go to stdout or \
         to a separate --out file"
    } else if input.is_some_and(|i| crate::stdio_alias::same_file(out, i)) {
        "is the --in file, which the input is read from; the repaired strings may not \
         overwrite it"
    } else {
        return None;
    };
    let raw = out.to_string_lossy();
    let mut text = format!(
        "{} {why}. Nothing was read and nothing was written.",
        crate::argv_shape::shown_at("--out", &raw, scan.value_position("out"))
    );
    if crate::argv_shape::not_to_be_shown(&raw) {
        text.push('\n');
        text.push_str(&crate::argv_shape::purge_block(
            &crate::argv_shape::process_purge_surface(),
            !raw.to_ascii_lowercase().starts_with("ms1"),
        ));
    }
    Some(text)
}

/// The §2.1 "another kind in an mt1 call" refusal text for an input of
/// another kind: `b` names it, `kind` is md1, mk1 or ms1, `a` says which
/// string made the call an mt1 call.
fn other_kind_text(b: &str, kind: &str, a: &str) -> String {
    format!(
        "repair: an mt1 set is repaired alone, and {b} is {kind} input ({a}); nothing was \
         repaired. Run `mnemonic repair` once for the mt1 strings and once for the others."
    )
}

/// The "{A}" of the refusals above: what made the call an mt1 call.
fn mt1_reason(call: Option<&crate::argv_shape::Mt1Call>) -> String {
    match call {
        Some(c) if !c.typed => match c.routed_by {
            Some(n) => format!("argument {n} is an mt1 string"),
            None => "--mt1 was given".to_string(),
        },
        _ => "--mt1 was given".to_string(),
    }
}

/// Print a refusal of a call that holds an mt1 input, after the warnings
/// (every ending "not taken", §3.2 item 2).
fn mt1_refusal(text: &str, code: u8) -> u8 {
    crate::argv_shape::flush_warnings(false, true);
    let _ = writeln!(std::io::stderr(), "{text}");
    code
}

/// `mnemonic repair --mt1` (`design/SPEC_repair_move.md` §1, §2.1): `mt`'s
/// own repair, `mt_cli::repair::run`, on the raw process streams with this
/// binary's probe facts. The set is the call's positionals and `--mt1=<value>`
/// tokens in argument order, then `--in` lines (`call.args`; §2.1). Returns
/// the whole exit status; prints the one write-failure line, last, under
/// `mnemonic:`.
pub fn run_mt1(
    args: &RepairArgs,
    call: Option<&crate::argv_shape::Mt1Call>,
    scan: &crate::argv_shape::Scan,
) -> u8 {
    let typed = call.is_none_or(|c| c.typed);
    let reason = mt1_reason(call);
    // mt1 is alone in a call: its stdout is the strings themselves.
    for (id, flag) in [
        ("ms1", "--ms1"),
        ("mk1", "--mk1"),
        ("md1", "--md1"),
        ("json", "--json"),
        ("max_indel", "--max-indel"),
        ("max_subst", "--max-subst"),
    ] {
        if scan.typed(id) {
            let text = if typed {
                format!(
                    "error: repair: --mt1 cannot be combined with {flag}: an mt1 set is repaired \
                     alone, and its stdout is the strings themselves (no --json, no indel search)"
                )
            } else if matches!(id, "json" | "max_indel" | "max_subst") {
                format!(
                    "repair: `{flag}` does not apply to an mt1 set, which is repaired alone \
                     ({reason}); nothing was repaired. Drop `{flag}`."
                )
            } else {
                other_kind_text(&format!("`{flag}`"), id, &reason)
            };
            return mt1_refusal(&text, crate::exit_code::USAGE);
        }
    }
    // The set in argument order: each positional is a line, and a bare `-`
    // is a place its stdin lines take (`None`).
    let mut dashes = 0usize;
    let mut items: Vec<Option<String>> = Vec::new();
    for a in call.map(|c| c.args.as_slice()).unwrap_or_default() {
        if a.value.as_str() == "-" {
            dashes += 1;
            items.push(None);
            continue;
        }
        // A positional that reads as md1, mk1 or ms1 is another kind, known
        // before any read.
        if !crate::argv_shape::mt1_prefixed(&a.value) {
            if let Ok(kind) = repair::classify_hrp_prefix(&a.value) {
                let b = format!(
                    "argument {} ({})",
                    a.position,
                    crate::argv_shape::chars(a.value.chars().count())
                );
                let kind = match kind {
                    CardKind::Ms1 => "ms1",
                    CardKind::Mk1 => "mk1",
                    CardKind::Md1 => "md1",
                };
                return mt1_refusal(&other_kind_text(&b, kind, &reason), crate::exit_code::USAGE);
            }
        }
        if !a.value.is_empty() {
            items.push(Some(a.value.to_string()));
        }
    }
    // `--in -` is a `-` after the last positional (D4).
    if in_is_dash(args) {
        dashes += 1;
        items.push(None);
    }
    if dashes > 1 {
        return mt1_refusal(
            "repair: `-` was given twice; stdin can be read once. Give `-` once.",
            crate::exit_code::USAGE,
        );
    }
    if let Some(out) = &args.out {
        if let Some(why) = out_conflict(out, in_file(args), scan) {
            return mt1_refusal(
                &format!("mnemonic repair: refused: {why}"),
                crate::exit_code::REFUSED,
            );
        }
    }
    let has_positional = items.iter().any(Option::is_some);
    // §2.1: the positionals first, in argument order, a `-` at its place, then
    // the `--in` lines. With a positional beside exactly one of `-` and
    // `--in`, the toolkit reads that input itself, so the order is the call's
    // and, without `--mt1` typed, each line is routed by its HRP (§2.1
    // "another kind in an mt1 call"). Otherwise `mt`'s reader reads it as it
    // always did (`--in` with `-` is its own refusal; an unreadable file is
    // its own 32).
    let mut input = in_file(args).map(std::path::Path::to_path_buf);
    let mut stdin_dash = dashes == 1;
    let mut material: Option<Vec<u8>> = None;
    if has_positional && (dashes == 1) != input.is_some() {
        // `None` when the file cannot be read: left to `mt`'s reader.
        let file = input.as_ref().map(std::fs::read);
        if !matches!(file, Some(Err(_))) {
            let mut body: Vec<u8> = Vec::new();
            // (source, start, end) of each read input inside `body`.
            let mut spans: Vec<(&str, usize, usize)> = Vec::new();
            for it in &items {
                match it {
                    Some(v) => {
                        body.extend_from_slice(v.as_bytes());
                        body.push(b'\n');
                    }
                    None => {
                        let start = body.len();
                        // A seed read: shown on a terminal (FIX_seed_visible): stdin may
                        // hold an ms1 card.
                        match crate::passphrase_input::read_secret_multiline(&mut std::io::stdin())
                        {
                            Ok(mut text) => {
                                drop_bom(&mut text);
                                body.extend_from_slice(text.as_bytes());
                            }
                            Err(e) => return mt1_refusal(&e.to_string(), e.exit_code()),
                        }
                        spans.push(("stdin", start, body.len()));
                        if !body.ends_with(b"\n") {
                            body.push(b'\n');
                        }
                    }
                }
            }
            if let Some(Ok(b)) = file {
                let start = body.len();
                // §6j J4: one leading byte order mark is dropped (the slice, no copy).
                body.extend_from_slice(b.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(&b));
                spans.push(("--in", start, body.len()));
                if !body.ends_with(b"\n") {
                    body.push(b'\n');
                }
            }
            if !typed {
                for (source, start, end) in spans {
                    let text = String::from_utf8_lossy(&body[start..end]);
                    for (n, line) in text
                        .lines()
                        .map(str::trim)
                        .enumerate()
                        .filter(|(_, line)| !line.is_empty())
                    {
                        if crate::argv_shape::mt1_prefixed(line) {
                            continue;
                        }
                        if let Ok(kind) = repair::classify_hrp_prefix(line) {
                            let b = format!(
                                "line {} of {source} ({})",
                                n + 1,
                                crate::argv_shape::chars(line.chars().count())
                            );
                            return mt1_refusal(
                                &other_kind_text(&b, kind_str(kind), &reason),
                                crate::exit_code::INVALID,
                            );
                        }
                    }
                }
            }
            material = Some(body);
            input = None;
            stdin_dash = false;
        }
    }
    if material.is_none() && has_positional {
        let mut b: Vec<u8> = Vec::new();
        for v in items.iter().flatten() {
            b.extend_from_slice(v.as_bytes());
            b.push(b'\n');
        }
        material = Some(b);
    }
    crate::argv_shape::flush_warnings(true, true);
    let code = mt1_read_and_repair(args, material, input, stdin_dash, false);
    // §3.3: the remedy line follows the reader's parse error, once.
    if code != 0 {
        crate::argv_shape::print_remedy_once();
    }
    code
}

/// Hand an mt1 set to `mt`'s repair. `line_routed`: the set came from `-` or
/// `--in` lines with no `--mt1` typed (§2.1).
fn mt1_read_and_repair(
    args: &RepairArgs,
    material: Option<Vec<u8>>,
    input: Option<std::path::PathBuf>,
    stdin_dash: bool,
    line_routed: bool,
) -> u8 {
    let mut req = mt_cli::repair::RepairRequest::new("mnemonic repair");
    req.input = input;
    req.stdin_dash = stdin_dash;
    req.out = args.out.clone();
    req.elide_prefix = args.elide_prefix;
    req.group_size = Some(args.group_size);
    req.separator = args.separator.clone();
    req.allow_world_readable = args.allow_world_readable;
    req.material = material;
    let mut stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut stderr = std::io::stderr();
    let facts = mt_cli::repair::StdoutFacts {
        is_terminal: std::io::IsTerminal::is_terminal(&stdout),
        closed_at_start: crate::out_sink::stdout_closed_at_start(),
        read_only: crate::out_sink::fd1_not_writable(),
    };
    let mut io = mt_cli::repair::RepairIo::new(&mut stdin, &mut stdout, &mut stderr, facts);
    // One set of history steps per run: the library prints none after ours.
    if crate::argv_shape::purge_printed() {
        mt_cli::repair::set_argv_warned();
    }
    let outcome = mt_cli::repair::run(req, &mut io);
    if let Some(e) = &outcome.write_error {
        let _ = writeln!(std::io::stderr(), "mnemonic: cannot write the output: {e}");
    }
    if line_routed && outcome.code == crate::exit_code::REFUSED {
        let _ = writeln!(
            std::io::stderr(),
            "--out and --allow-world-readable need --mt1 when the mt1 set comes from - or --in: \
             add --mt1 to the command."
        );
    }
    outcome.code
}

/// Gather `repair`'s inputs (§2.1): `--in`, the `-` positional, `--ms1 -`,
/// `--ms1 @env:VAR`, `--ms1` read from `--in`, and admitted argv material.
fn gather<R: Read>(args: &RepairArgs, stdin: &mut R) -> Result<Inputs, ToolkitError> {
    let usage = |m: String| Err(ToolkitError::Usage(m));
    // `--in -` is a `-` positional after the last positional (D4).
    let dash_positionals =
        args.extra_strings.iter().filter(|s| *s == "-").count() + usize::from(in_is_dash(args));
    let ms1_dash = matches!(&args.ms1, Some(Some(v)) if v == "-");
    let readers = dash_positionals
        + usize::from(ms1_dash)
        + repair::count_dashes(&Inputs {
            ms1: None,
            mk1: args.mk1.clone(),
            md1: args.md1.clone(),
            extra: Vec::new(),
            private_ms1: Vec::new(),
            mt1_lines: Vec::new(),
            mt1_first: None,
            other_first: None,
        });
    if dash_positionals > 1 {
        return usage("repair: `-` was given twice; stdin can be read once. Give `-` once.".into());
    }
    if readers > 1 {
        return usage(
            "repair: at most one stdin reader per call (`-`, --ms1 -, --mk1 -, --md1 -)".into(),
        );
    }
    let ms1_from_in = matches!(args.ms1, Some(None));
    if ms1_from_in && args.input.is_none() {
        return usage(
            "repair: --ms1 with no value reads the ms1 from --in FILE; give --in FILE, \
             --ms1 - (stdin) or --ms1 @env:VAR"
                .into(),
        );
    }
    #[cfg(unix)]
    if readers == 1
        && args.out.as_deref().is_some_and(|out| {
            crate::stdio_alias::same_file(out, std::path::Path::new("/dev/stdin"))
        })
    {
        return Err(ToolkitError::Refused(
            "repair: --out names the file read on stdin. Choose a separate output file.".into(),
        ));
    }
    let mut inputs = Inputs {
        ms1: None,
        mk1: args.mk1.clone(),
        md1: args.md1.clone(),
        extra: Vec::new(),
        private_ms1: Vec::new(),
        mt1_lines: Vec::new(),
        mt1_first: None,
        other_first: None,
    };
    // Positionals: admitted argv material is put back in place of its
    // placeholder; the `-` reads stdin.
    // The `-` and `--ms1 -` reads show what is typed on a terminal (FIX_seed_visible):
    // an ms1 card is a seed.
    let read_stdin = |stdin: &mut R| -> Result<zeroize::Zeroizing<String>, ToolkitError> {
        let mut text = crate::passphrase_input::read_secret_multiline(stdin)?;
        drop_bom(&mut text);
        Ok(text)
    };
    for s in &args.extra_strings {
        if s == "-" {
            let text = read_stdin(stdin)?;
            route_lines(&text, "stdin", &mut inputs)?;
        } else {
            inputs
                .extra
                .push(crate::argv_shape::resolve_admitted(s).to_string());
        }
    }
    // A literal `--ms1 <value>` stays in `--ms1`'s place (its argv advisory
    // and flag-HRP check run); every other ms1 came through a private channel.
    let mut ms1_strings: Vec<String> = Vec::new();
    match &args.ms1 {
        None => {}
        Some(None) => {}
        Some(Some(v)) if v == "-" => {
            let text = read_stdin(stdin)?;
            ms1_strings = repair::join_wrapped_ms1(text_lines(&text));
            if ms1_strings.is_empty() {
                return Err(ToolkitError::BadInput(
                    "repair: stdin (`-`) yielded no non-blank chunks".into(),
                ));
            }
        }
        Some(Some(v)) if crate::env_sentinel::is_private_ref(v) => {
            ms1_strings.push(crate::env_sentinel::resolve_env_var_sentinel(v, "--ms1")?);
        }
        Some(Some(v)) => inputs.ms1 = Some(v.trim().to_owned()),
    }
    if in_is_dash(args) {
        // `--in -`: stdin, as the `-` positional reads it (shown at a terminal).
        let text = read_stdin(stdin)?;
        if ms1_from_in {
            ms1_strings.extend(repair::join_wrapped_ms1(text_lines(&text)));
        } else {
            route_lines(&text, "stdin", &mut inputs)?;
        }
    } else if let Some(path) = &args.input {
        let text = read_in(path)?;
        if ms1_from_in {
            ms1_strings.extend(repair::join_wrapped_ms1(text_lines(&text)));
        } else {
            route_lines(&text, "--in", &mut inputs)?;
        }
    }
    inputs.private_ms1.extend(ms1_strings);
    if inputs.ms1.is_none()
        && inputs.private_ms1.is_empty()
        && inputs.mk1.is_empty()
        && inputs.md1.is_empty()
        && inputs.extra.is_empty()
        && inputs.mt1_lines.is_empty()
    {
        return Err(ToolkitError::BadInput(
            "repair: no strings were read (the input held no non-blank line)".into(),
        ));
    }
    Ok(inputs)
}

/// Mk-3 (`design/SPEC_repair_move.md` §4.2): after separator stripping, a
/// character outside ASCII in an md1, mk1 or ms1 string is refused before
/// decoding, as `mk` and `ms` refuse it (U+212A KELVIN SIGN would otherwise
/// lowercase to `k`). Named by string and position, never shown.
fn refuse_non_ascii(groups: &[(CardKind, Vec<String>)]) -> Result<(), ToolkitError> {
    for (kind, chunks) in groups {
        for (n, c) in chunks.iter().enumerate() {
            if let Some(p) = c.chars().position(|ch| !ch.is_ascii()) {
                return Err(ToolkitError::BadInput(format!(
                    "repair: {} string {} has a character outside ASCII at position {}, \
                     counted from 1 with the prefix (character {} of group {} in groups of five); a card \
                     string is ASCII only, so it is refused before decoding (re-type that character)",
                    kind_str(*kind),
                    n + 1,
                    p + 1,
                    p % 5 + 1,
                    p / 5 + 1
                )));
            }
        }
    }
    Ok(())
}

pub fn run<R: Read, W: Write, E: Write>(
    args: &RepairArgs,
    scan: &crate::argv_shape::Scan,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    // §2.1, judged before any read.
    if args.elide_prefix
        || scan.typed("group_size")
        || scan.typed("separator")
        || args.allow_world_readable
    {
        return Err(ToolkitError::Usage(
            "repair: --elide-prefix, --group-size, --separator and --allow-world-readable describe mt1 output only; they need --mt1"
                .into(),
        ));
    }
    if args.out.is_some() && args.ms1.is_none() {
        return Err(ToolkitError::Usage(
            "repair: --out writes only a repaired secret or bearer string: give --ms1 (or --mt1)"
                .into(),
        ));
    }
    if let Some(out) = &args.out {
        if let Some(why) = out_conflict(out, in_file(args), scan) {
            return Err(ToolkitError::Refused(format!("repair: {why}")));
        }
    }
    // The warnings print before any read; an error above printed them "not
    // taken" through `cli`'s error path.
    crate::argv_shape::flush_warnings(true, true);
    let inputs = gather(args, stdin)?;

    // §2.1: a `-` or `--in` line that begins `mt1` makes the call an mt1 call,
    // silently (a line is not in shell history). Its set is every such line;
    // another kind in the call is refused, nothing repaired.
    if let Some((k, source)) = &inputs.mt1_first {
        let a = format!("line {k} of {source} is an mt1 string");
        let other: Option<(String, &str, u8)> = if args.ms1.is_some() {
            Some(("`--ms1`".to_string(), "ms1", crate::exit_code::USAGE))
        } else if !args.mk1.is_empty() {
            Some(("`--mk1`".to_string(), "mk1", crate::exit_code::USAGE))
        } else if !args.md1.is_empty() {
            Some(("`--md1`".to_string(), "md1", crate::exit_code::USAGE))
        } else if args.json || scan.typed("max_indel") || scan.typed("max_subst") {
            None
        } else if let Some(s) = args.extra_strings.iter().find(|s| *s != "-") {
            let pos = crate::argv_shape::argv_position(s);
            let kind = repair::classify_hrp_prefix(s)
                .map(kind_str)
                .unwrap_or("unknown");
            Some((
                match pos {
                    Some(i) => format!(
                        "argument {i} ({})",
                        crate::argv_shape::chars(s.chars().count())
                    ),
                    None => format!(
                        "an argument ({})",
                        crate::argv_shape::chars(s.chars().count())
                    ),
                },
                kind,
                crate::exit_code::USAGE,
            ))
        } else {
            inputs.other_first.as_ref().map(|(n, src, len, kind)| {
                (
                    format!("line {n} of {src} ({})", crate::argv_shape::chars(*len)),
                    *kind,
                    crate::exit_code::INVALID,
                )
            })
        };
        for flag in ["json", "max_indel", "max_subst"] {
            if flag == "json" && !args.json || flag != "json" && !scan.typed(flag) {
                continue;
            }
            let f = format!("--{}", flag.replace('_', "-"));
            let _ = writeln!(
                std::io::stderr(),
                "repair: `{f}` does not apply to an mt1 set, which is repaired alone ({a}); \
                 nothing was repaired. Drop `{f}`."
            );
            return Ok(crate::exit_code::USAGE);
        }
        if let Some((b, kind, code)) = other {
            let _ = writeln!(std::io::stderr(), "{}", other_kind_text(&b, kind, &a));
            return Ok(code);
        }
        let mut material = inputs.mt1_lines.join("\n").into_bytes();
        material.push(b'\n');
        return Ok(mt1_read_and_repair(args, Some(material), None, false, true));
    }

    // When indel search is active, relax the strict typed-flag HRP pre-gate so
    // a prefix-region indel (`--ms1 s10…` = `ms1…` minus 'm') reaches
    // `repair_card` and engages the indel trigger via `RepairError::HrpMismatch`
    // (§1.7). At `--max-indel 0` the gate stays strict — today's behavior.
    // Unlike inspect and verify-bundle, repair can route an mt1 positional.
    let groups = repair::resolve_groups(&inputs, "repair", stdin, stderr, args.max_indel >= 1)
        .map_err(|mut e| {
            if let ToolkitError::UnknownHrp {
                expected_one_of, ..
            } = &mut e
            {
                expected_one_of.push("mt1");
            }
            e
        })?;
    refuse_non_ascii(&groups)?;

    let mut total_repairs = 0usize;
    let mut kinds: Vec<crate::secret_advisory::OutputClass> = Vec::new();
    let mut ambiguous_seen = false;
    let mut substitution_seen = false;
    // Cycle E (`mk1-repair-set-level-reverify`) + Cycle F
    // (`ms1-repair-demote-to-candidate`) — set to true when ANY group's
    // `repair_card` outcome is `SetVerify::Unverified`: (Cycle F) ANY touched
    // ms1 substitution-correction (ms1 has no chunk-set at all — every
    // correction is Unverified) or a non-chunked md1 correction. An incomplete
    // mk1 group is `IncompleteSet` since the exit-code spec (16, decision 7).
    // Folded into the 20 VERIFY-ME mapping alongside `ambiguous_seen`
    // (SPEC §2 rule 3 / §3).
    let mut candidate_seen = false;
    // Exit-code spec decision 6: a corrected string printed although it does
    // not decode (F-642's unreadable wire version) adds 2 (INVALID).
    let mut invalid_seen = false;

    // No-op notice: --max-subst only takes effect when --max-indel >= 1.
    if args.max_subst >= 1 && args.max_indel == 0 {
        writeln!(
            stderr,
            "notice: --max-subst has no effect without --max-indel \u{2265} 1"
        )
        .ok();
    }

    // Runtime notice for the slower search budgets (combinatorial blow-up at
    // j ≥ 3 over a long-code data-part).
    if args.max_indel >= 3 {
        writeln!(
            stderr,
            "repair: searching up to {} indels; this may take a few seconds",
            args.max_indel
        )
        .ok();
    }

    // Final review M1: decide every group before anything is printed, so a
    // group that fails atomically fails the whole call with nothing on
    // stdout, whatever the order of the groups (R1). Groups are decided in
    // fixed (ms1, mk1, md1) order for deterministic output; the indel branch
    // does not stop on its non-fatal outcomes (R0 I1).
    let mut decided: Vec<(CardKind, Decided)> = Vec::with_capacity(groups.len());
    for (kind, chunks) in &groups {
        // SPEC_versioning R26-R30: corrected strings the version rule
        // refuses are printed, with one line (T6), at 22 (16 + 4 + 2). An
        // md1 card gets no output-class advisory: there is no decoded
        // descriptor to classify.
        let result = match repair::repair_card(*kind, chunks) {
            Err(RepairError::NotRead {
                sentence,
                outcome: Some(outcome),
            }) => {
                decided.push((*kind, Decided::Unreadable(*outcome, sentence)));
                continue;
            }
            // Decisions 6 and 7 (review I1, I2): an incomplete md1 set is
            // corrected chunk by chunk and printed (16, or 0 if clean), and a
            // corrected non-chunked string that does not decode is printed
            // (22), as `md repair` does. Anything else keeps its error.
            Err(e) if *kind == CardKind::Md1 => match repair::md1_printed_despite_failure(chunks) {
                Some(r) => r,
                None => Err(e),
            },
            // Decision 6 (review I2): a corrected ms1 that is not a card is
            // printed (22), as `ms repair` does.
            Err(e) if *kind == CardKind::Ms1 => match repair::ms1_printed_despite_failure(chunks) {
                Some(o) => Ok(o),
                None => Err(e),
            },
            other => other,
        };
        match result {
            Ok(outcome) => decided.push((*kind, Decided::Repaired(outcome))),
            Err(e) if args.max_indel >= 1 && repair::is_indel_trigger(&e) => {
                // The search takes one ms1 card: several are never a set, and the
                // others would be left out of the output without a word.
                if *kind == CardKind::Ms1 && chunks.len() > 1 {
                    return Err(match e {
                        RepairError::NotRead { .. } => e.into(),
                        _ => ToolkitError::BadInput(repair::one_ms1_at_a_time(chunks)),
                    });
                }
                match repair::recover_indel_card(
                    *kind,
                    chunks,
                    args.max_indel as usize,
                    args.max_subst as usize,
                )? {
                    IndelOutcome::Unrecoverable => {
                        return match e {
                            // Phase 4: a genuine wrong-HRP value entered indel
                            // search (because `is_indel_trigger` includes
                            // `HrpMismatch`), failed to recover, and deserves
                            // its original "did you mean" suggestion rather than
                            // the generic "could not be recovered within
                            // --max-indel" message.
                            RepairError::HrpMismatch { .. } | RepairError::NotRead { .. } => {
                                Err(e.into())
                            }
                            // SPEC_versioning R28: a string of this call that
                            // the version rule refuses is named, not the
                            // search that found nothing.
                            _ => Err(ToolkitError::Repair(
                                match groups
                                    .iter()
                                    .find_map(|(k, c)| repair::version_refusal(*k, c))
                                {
                                    Some(sentence) => RepairError::NotRead {
                                        sentence,
                                        outcome: None,
                                    },
                                    None => RepairError::IndelUnrecoverable {
                                        hrp: kind.hrp(),
                                        max_indel: args.max_indel as usize,
                                    },
                                },
                            )),
                        };
                    }
                    IndelOutcome::Unique(c) => {
                        // A recovered card the version rule refuses is
                        // reported as a corrected one is (R29).
                        match repair::indel_candidate_fault(*kind, chunks, &c.recovered) {
                            Some(fault) => {
                                let original = SecretString::new(chunks[fault.index].clone());
                                decided.push((*kind, Decided::IndelUnread(c, original, fault)));
                            }
                            None => decided.push((*kind, Decided::Indel(IndelOutcome::Unique(c)))),
                        }
                    }
                    other => decided.push((*kind, Decided::Indel(other))),
                }
            }
            Err(e) => return Err(e.into()),
        }
    }

    // R27: for a corrected card this release does not read, the `--out` line
    // is printed after T6.
    let mut out_not_written: Option<String> = None;
    // `--out` (ms-1): the repaired ms1 line alone goes to the file, created
    // 0600, and nothing secret goes to stdout (DP2, DP3), written or not. A
    // corrected string that is not a card is never filed (exit-code spec
    // decision 6), as `ms repair` does.
    if let Some(out) = &args.out {
        let shown_out = crate::argv_shape::shown("--out", &out.to_string_lossy());
        let ms1 = decided
            .iter()
            .find(|(k, _)| *k == CardKind::Ms1)
            .map(|(_, d)| d);
        let artifact: Result<String, &str> = match ms1 {
            Some(Decided::Repaired(o)) if o.not_a_card.is_empty() => {
                // Sized once, so no reallocation leaves a stray copy behind.
                let len = o.corrected_chunks.iter().map(|c| c.len() + 1).sum();
                let mut body = String::with_capacity(len);
                for c in &o.corrected_chunks {
                    body.push_str(c);
                    body.push('\n');
                }
                Ok(body)
            }
            Some(Decided::Repaired(_)) => Err("the corrected string is not a card"),
            Some(Decided::Unreadable(..) | Decided::IndelUnread(..)) => {
                Err("this release does not read the corrected card")
            }
            // §4.2 ms-1 (T1 review r1 M11): a candidate that needed a
            // substitution is a VERIFY-ME candidate, and a file would hold it
            // without its warning. It stays on stdout only.
            Some(Decided::Indel(IndelOutcome::Unique(c))) if c.subst_count >= 1 => Err(
                "the recovered string is a candidate that needed a substitution (--max-subst), \
                 not a confirmed correction: run again without --out to see it, verify it, then \
                 save it yourself",
            ),
            Some(Decided::Indel(IndelOutcome::Unique(c))) => Ok(format!("{}\n", *c.recovered)),
            Some(Decided::Indel(_)) => Err(
                "more than one candidate was found: run again without --out to see them, then \
                 choose one by hand",
            ),
            None => Err("there is no repaired ms1"),
        };
        match artifact {
            Ok(body) => {
                let body = zeroize::Zeroizing::new(body);
                let existed = crate::stdio_alias::existing_regular(out);
                crate::stdio_alias::write_private(out, body.as_bytes()).map_err(|e| {
                    ToolkitError::IoFailure(format!("repair: cannot write --out {shown_out}: {e}"))
                })?;
                crate::stdio_alias::replace_notice(
                    stderr,
                    "--out",
                    out,
                    existed,
                    scan.value_position("out"),
                );
                // Corrected positions; for an indel recovery, the characters
                // put back or taken out.
                let n: usize = match ms1 {
                    Some(Decided::Repaired(o)) => {
                        o.repairs.iter().map(|r| r.corrected_positions.len()).sum()
                    }
                    Some(Decided::Indel(IndelOutcome::Unique(c))) => c.indel_count,
                    _ => 0,
                };
                writeln!(
                    stderr,
                    "repair: wrote the private file. Corrected symbols: {n}"
                )
                .ok();
            }
            Err(why) => {
                let line = format!("repair: --out {shown_out} was not written: {why}");
                if matches!(
                    ms1,
                    Some(Decided::Unreadable(..) | Decided::IndelUnread(..))
                ) {
                    out_not_written = Some(line);
                } else {
                    writeln!(stderr, "{line}").ok();
                }
            }
        }
    }

    // The advisory offers `--out FILE` only where the same call would write it:
    // `--out` needs `--ms1`, and files only what the match above files.
    let offers_out = args.ms1.is_some()
        && decided.iter().any(|(k, d)| {
            *k == CardKind::Ms1
                && match d {
                    Decided::Repaired(o) => o.not_a_card.is_empty(),
                    Decided::Indel(IndelOutcome::Unique(c)) => c.subst_count == 0,
                    _ => false,
                }
        });

    for (kind, d) in decided {
        // Under `--out` the ms1 group prints nothing secret.
        let to_file = args.out.is_some() && kind == CardKind::Ms1;
        match d {
            Decided::Unreadable(outcome, sentence) => {
                total_repairs += outcome.repairs.len();
                if kind != CardKind::Md1 {
                    kinds.push(crate::secret_advisory::card_class(kind, &[]));
                }
                if args.json {
                    emit_repair_json(&outcome, to_file, stdout)?;
                } else if !to_file {
                    emit_repair_text(&outcome, stdout)?;
                }
                writeln!(stderr, "repair: corrected, but {sentence}").ok();
                let count = outcome.corrected_chunks.len();
                if count > 1 && kind != CardKind::Md1 {
                    let unread = outcome.unread_positions();
                    let label = if kind == CardKind::Ms1 { "ms1" } else { "mk1" };
                    for pos in &unread {
                        writeln!(stderr, "repair: unread {label} string {pos} of {count}").ok();
                    }
                    if unread.len() < count {
                        writeln!(stderr,"repair: UNVERIFIED mixed result. Check each corrected string against an independent backup before use.").ok();
                    }
                }
                if let Some(note) = repair::md1_version_note(&sentence) {
                    writeln!(stderr, "note: {note}").ok();
                }
                // The first entry is the refused one; the rest of the group.
                for n in outcome.not_a_card.iter().skip(1) {
                    writeln!(stderr, "repair: error: {}", n.message).ok();
                }
                if kind == CardKind::Ms1 {
                    if let Some(line) = out_not_written.take() {
                        writeln!(stderr, "{line}").ok();
                    }
                }
                // Ruling 8: a correction with no oracle (20), and the
                // printed string does not decode here (+2, decision 6): 22.
                candidate_seen = true;
                invalid_seen = true;
            }
            Decided::Repaired(outcome) => {
                total_repairs += outcome.repairs.len();
                let shown = outcome.shown();
                kinds.push(crate::secret_advisory::card_class(kind, &shown));
                if args.json {
                    emit_repair_json(&outcome, to_file, stdout)?;
                } else if !to_file {
                    emit_repair_text(&outcome, stdout)?;
                }
                // Cycle E (mk1 incomplete chunk_set_id group — a partial-
                // plate repair) + Cycle F (ms1 — every touched substitution-
                // correction) preserve the candidate but mark it UNVERIFIED;
                // loud advisory + fold into the 20 VERIFY-ME mapping
                // below (PM-r2-3: the 20 mapping is a `mnemonic repair`
                // CALLER concern, not baked into the shared engine).
                match &outcome.set_verify {
                    repair::SetVerify::Unverified { reason } => {
                        candidate_seen = true;
                        writeln!(stderr, "repair: {reason}").ok();
                    }
                    // Decision 7: an incomplete set is REPAIRED (16),
                    // verifiable by reassembly later; it still warns.
                    repair::SetVerify::IncompleteSet { reason } => {
                        writeln!(stderr, "repair: {reason}").ok();
                    }
                    repair::SetVerify::Blessed | repair::SetVerify::UnreadableVersion => {}
                }
                if kind == CardKind::Mk1
                    && outcome.incomplete
                    && !matches!(outcome.set_verify, repair::SetVerify::IncompleteSet { .. })
                {
                    let from = match repair::mk1_cards_among(&outcome.corrected_chunks) {
                        0 | 1 => String::new(),
                        n => format!(" These strings are from {n} different key cards."),
                    };
                    writeln!(stderr,"repair: INCOMPLETE mk1 chunk set.{from} Supply the remaining strings to check the whole card.").ok();
                }
                // Final-review ruling (b): a distributed share is named.
                if let Some((threshold, index)) = outcome.share {
                    writeln!(
                        stderr,
                        "repair: this is share '{index}' of a {threshold}-of-N set, not a single \
                         card; recover the secret with `mnemonic ms-shares combine` and \
                         {threshold} shares"
                    )
                    .ok();
                }
                // Decision 6: a printed string that does not decode as a
                // card adds 2 (INVALID).
                for n in &outcome.not_a_card {
                    writeln!(stderr, "repair: error: {}", n.message).ok();
                    invalid_seen = true;
                }
            }
            Decided::IndelUnread(c, original, fault) => {
                total_repairs += 1;
                if kind != CardKind::Md1 {
                    kinds.push(crate::secret_advisory::card_class(kind, &[]));
                }
                if c.subst_count >= 1 {
                    substitution_seen = true;
                }
                if args.json {
                    let outcome = unread_indel_outcome(kind, &c, original, &fault);
                    emit_repair_json(&outcome, to_file, stdout)?;
                } else if !to_file {
                    emit_indel_text(&[&c], stdout)?;
                }
                writeln!(stderr, "repair: corrected, but {}", fault.sentence).ok();
                if let Some(note) = repair::md1_version_note(&fault.sentence) {
                    writeln!(stderr, "note: {note}").ok();
                }
                if kind == CardKind::Ms1 {
                    if let Some(line) = out_not_written.take() {
                        writeln!(stderr, "{line}").ok();
                    }
                }
                candidate_seen = true;
                invalid_seen = true;
            }
            Decided::Indel(IndelOutcome::Unique(c)) => {
                let shown = [c.recovered.as_str()];
                kinds.push(crate::secret_advisory::card_class(kind, &shown));
                if c.subst_count >= 1 {
                    substitution_seen = true;
                }
                let strings = groups.iter().find(|(k, _)| *k == kind).map(|(_, c)| c);
                let others: Vec<OtherStringWrong> = match (kind, strings) {
                    (CardKind::Mk1, Some(strings)) => repair::mk1_strings_also_wrong(strings)
                        .into_iter()
                        .map(|(string, wrong_characters)| OtherStringWrong {
                            string,
                            wrong_characters,
                        })
                        .collect(),
                    _ => vec![],
                };
                if args.json {
                    emit_indel_json("unique", &[&c], to_file, &others, stdout)?;
                } else if !to_file {
                    emit_indel_text(&[&c], stdout)?;
                }
                for o in &others {
                    let (s, k) = match o.wrong_characters {
                        1 => ("", "it"),
                        _ => ("s", "them"),
                    };
                    writeln!(
                        stderr,
                        "repair: string {} of the mk1 card also has {} wrong character{s}, and \
                         this output does not correct {k}. Put the recovered string in the place \
                         of the damaged one, and run the command again without --max-indel: it \
                         prints every string of the card corrected.",
                        o.string, o.wrong_characters
                    )
                    .ok();
                }
                total_repairs += 1;
            }
            Decided::Indel(IndelOutcome::Ambiguous(v)) => {
                for c in &v {
                    let shown = [c.recovered.as_str()];
                    kinds.push(crate::secret_advisory::card_class(kind, &shown));
                }
                if v.iter().any(|c| c.subst_count >= 1) {
                    substitution_seen = true;
                }
                let refs: Vec<&IndelCandidate> = v.iter().collect();
                if args.json {
                    emit_indel_json("ambiguous", &refs, to_file, &[], stdout)?;
                } else if !to_file {
                    emit_indel_text(&refs, stdout)?;
                }
                writeln!(
                    stderr,
                    "repair: ambiguous — {} candidates within --max-indel {}; choose manually",
                    v.len(),
                    args.max_indel
                )
                .ok();
                ambiguous_seen = true;
            }
            Decided::Indel(IndelOutcome::Unrecoverable) => {
                unreachable!("an unrecoverable indel returns before printing")
            }
        }
    }

    // Output-class advisory: worst class over all card kinds written to stdout.
    // Supersedes D9 ms1-only gate: mk1→WatchOnly, md1→by its content, ms1→PrivateKeyMaterial.
    // Under `--out` the ms1 (the only private class) is not on stdout.
    if args.out.is_some() {
        kinds.retain(|c| *c != crate::secret_advisory::OutputClass::PrivateKeyMaterial);
    }
    if let Some(c) = crate::secret_advisory::worst_class_on_stdout(&kinds) {
        if offers_out {
            crate::secret_advisory::emit_output_class_advisory_offering_out(c, stderr);
        } else {
            crate::secret_advisory::emit_output_class_advisory(c, stderr);
        }
    }

    // Substitution-bearing recovery advisory: candidates used a substitution
    // and are NOT confirmed corrections; the user must verify independently.
    if substitution_seen {
        writeln!(stderr, "repair: WARNING \u{2014} candidate(s) required a substitution and are NOT confirmed corrections; derive an address from each and verify it controls your funds before trusting any (some may be false positives)").ok();
    }

    // An Unverified group — a partial-set mk1 (Cycle E) or ANY touched ms1
    // substitution-correction (Cycle F) — folds into the same 20 (16 + 4)
    // VERIFY-ME precedence tier as an ambiguous indel recovery (SPEC §2
    // rule 3 / §3); `indel_exit_code` itself is unchanged.
    let code = repair::indel_exit_code(
        ambiguous_seen || candidate_seen,
        substitution_seen,
        total_repairs,
    );
    Ok(if invalid_seen {
        code | crate::exit_code::INVALID
    } else {
        code
    })
}

/// A group decided before anything is printed (final review M1).
enum Decided {
    Repaired(RepairOutcome),
    /// Corrected, and refused by the version rule with this sentence.
    Unreadable(RepairOutcome, String),
    Indel(IndelOutcome),
    /// Recovered by the indel search and refused by the version rule, with the
    /// string as given.
    IndelUnread(IndelCandidate, SecretString, repair::IndelFault),
}

/// The `--json` report of an unread indel recovery, in the shape of the other
/// unread repairs. A missing or extra character has no corrected position.
fn unread_indel_outcome(
    kind: CardKind,
    c: &IndelCandidate,
    original: SecretString,
    fault: &repair::IndelFault,
) -> RepairOutcome {
    let recovered = SecretString::new(c.recovered.to_string());
    RepairOutcome {
        kind,
        corrected_chunks: vec![recovered.clone()],
        repairs: vec![repair::RepairDetail {
            chunk_index: fault.index,
            original_chunk: original,
            corrected_chunk: recovered,
            corrected_positions: Vec::new(),
        }],
        set_verify: match kind {
            CardKind::Md1 => repair::SetVerify::UnreadableVersion,
            _ => repair::SetVerify::Unverified {
                reason: String::new(),
            },
        },
        not_a_card: vec![repair::NotACard {
            kind: fault.error_name.clone(),
            message: fault.sentence.clone(),
        }],
        incomplete: false,
        share: None,
    }
}

/// From where the positions of a report count, and each of them in the groups of
/// five that a card is printed and stamped in.
fn where_it_counts_from(kind: &str, repair: &repair::RepairDetail) -> String {
    let places: Vec<String> = repair
        .corrected_positions
        .iter()
        .map(|(pos, _, _)| {
            let at = pos + kind.len();
            format!("{pos} is character {} of group {}", at % 5 + 1, at / 5 + 1)
        })
        .collect();
    format!(
        "(positions count from 0 after the prefix {kind}; in groups of five, position {})",
        places.join(", ")
    )
}

fn emit_repair_text<W: Write>(outcome: &RepairOutcome, stdout: &mut W) -> Result<(), ToolkitError> {
    if !outcome.repairs.is_empty() {
        writeln!(stdout, "# Repair report").map_err(ToolkitError::Io)?;
        let kind_str = kind_str(outcome.kind);
        for repair in &outcome.repairs {
            let n = repair.corrected_positions.len();
            let plural = if n == 1 { "correction" } else { "corrections" };
            write!(
                stdout,
                "#   {} chunk {}: {} {} at ",
                kind_str, repair.chunk_index, n, plural
            )
            .map_err(ToolkitError::Io)?;
            for (i, (pos, was, now)) in repair.corrected_positions.iter().enumerate() {
                if i > 0 {
                    write!(stdout, ", ").map_err(ToolkitError::Io)?;
                }
                write!(stdout, "position {pos}: '{was}' -> '{now}'").map_err(ToolkitError::Io)?;
            }
            writeln!(stdout).map_err(ToolkitError::Io)?;
            if n > 0 {
                writeln!(stdout, "#     {}", where_it_counts_from(kind_str, repair))
                    .map_err(ToolkitError::Io)?;
            }
        }
    }
    for chunk in &outcome.corrected_chunks {
        writeln!(stdout, "{chunk}").map_err(ToolkitError::Io)?;
    }
    Ok(())
}

#[derive(serde::Serialize)]
struct RepairJson<'a> {
    schema_version: &'static str,
    kind: &'static str,
    /// Cycle F (`ms1-repair-demote-to-candidate`) M1/M4 — `"blessed"` for a
    /// clean (or confidently-recovered) card, `"candidate"` for a
    /// touched-but-unverified correction (currently only reachable for ms1
    /// substitution-corrections;
    /// see [`crate::repair::SetVerify`]), `"unreadable_version"` for a
    /// single-string md1 correction at a wire version this build cannot read
    /// (F-642; exit 22, ruling 8). `"incomplete_set"` is a correction in an
    /// incomplete mk1 chunk set (exit 16, exit-code spec decision 7). Fixed position right after `kind`
    /// — ms-cli's `RepairJson` (Phase P1) must byte-match this field order
    /// (D27/D9).
    verdict: &'static str,
    /// Present only at exit 22 (decision 6): why a printed string is not a
    /// card, named and shaped as `ms`, `md` and `mk` name it.
    #[serde(skip_serializing_if = "Option::is_none")]
    not_a_card: Option<NotACardJson<'a>>,
    /// `true` only for a short chunk set or a lone chunk (decision 7), as
    /// `md repair --json` and `mk repair --json`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    incomplete: bool,
    /// A distributed K-of-N ms1 share, as `ms repair --json`.
    #[serde(skip_serializing_if = "Option::is_none")]
    share: Option<ShareJson>,
    /// Absent under `--out`: the file holds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    corrected_chunks: Option<&'a [SecretString]>,
    repairs: Vec<RepairJsonDetail<'a>>,
}

#[derive(serde::Serialize)]
struct NotACardJson<'a> {
    kind: &'a str,
    message: &'a str,
    /// The stderr note of an md1 wire-version refusal, without `note: `.
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<&'static str>,
}

#[derive(serde::Serialize)]
struct ShareJson {
    threshold: u32,
    index: String,
}

#[derive(serde::Serialize)]
struct RepairJsonDetail<'a> {
    chunk_index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    original_chunk: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    corrected_chunk: Option<&'a str>,
    corrected_positions: Vec<RepairJsonPosition>,
}

#[derive(serde::Serialize)]
struct RepairJsonPosition {
    position: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    was: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    now: Option<String>,
}

/// `public_only` (DP2, `--out`): positions only; no chunk, `was` or `now`.
fn emit_repair_json<W: Write>(
    outcome: &RepairOutcome,
    public_only: bool,
    stdout: &mut W,
) -> Result<(), ToolkitError> {
    let envelope = RepairJson {
        schema_version: "1",
        kind: kind_str(outcome.kind),
        verdict: verdict_str(&outcome.set_verify),
        not_a_card: outcome.not_a_card.first().map(|n| NotACardJson {
            kind: &n.kind,
            message: &n.message,
            note: repair::md1_version_note(&n.message),
        }),
        incomplete: outcome.incomplete,
        share: outcome.share.map(|(threshold, index)| ShareJson {
            threshold,
            index: index.to_string(),
        }),
        corrected_chunks: (!public_only).then_some(&outcome.corrected_chunks[..]),
        repairs: outcome
            .repairs
            .iter()
            .map(|r| RepairJsonDetail {
                chunk_index: r.chunk_index,
                original_chunk: (!public_only).then(|| &*r.original_chunk),
                corrected_chunk: (!public_only).then(|| &*r.corrected_chunk),
                corrected_positions: r
                    .corrected_positions
                    .iter()
                    .map(|(p, w, n)| RepairJsonPosition {
                        position: *p,
                        was: (!public_only).then(|| w.to_string()),
                        now: (!public_only).then(|| n.to_string()),
                    })
                    .collect(),
            })
            .collect(),
    };
    let body = serde_json::to_string(&envelope)
        .map_err(|e| ToolkitError::Internal(format!("repair JSON serialize: {e}")))?;
    writeln!(stdout, "{body}").map_err(ToolkitError::Io)?;
    Ok(())
}

fn kind_str(kind: CardKind) -> &'static str {
    match kind {
        CardKind::Ms1 => "ms1",
        CardKind::Mk1 => "mk1",
        CardKind::Md1 => "md1",
    }
}

/// Cycle F M1/M4 — `RepairJson.verdict` wire value from the engine's
/// tri-state re-verify discriminant (`repair::SetVerify`).
fn verdict_str(set_verify: &repair::SetVerify) -> &'static str {
    match set_verify {
        repair::SetVerify::Blessed => "blessed",
        repair::SetVerify::Unverified { .. } => "candidate",
        // Decision 7: corrected; the rest of the chunk set verifies it.
        repair::SetVerify::IncompleteSet { .. } => "incomplete_set",
        // Corrected, but refused by the version rule.
        repair::SetVerify::UnreadableVersion => "unreadable_version",
    }
}

// ============================================================================
// Phase 5 — indel (`--max-indel`) recovery output.
// ============================================================================

/// JSON envelope for an indel recovery emission. `status` is one of
/// `"unique"` / `"ambiguous"`; the `Unrecoverable` outcome surfaces via the
/// `Err`/exit-2 path and emits NO JSON (so `status` has no
/// `"unrecoverable"` value). `confident` is `true` iff all candidates have
/// `subst_count == 0` (pure-indel recovery). Wire-shape is NOT
/// schema_mirror-gated — GUI consumers self-update per the paired-PR rule.
#[derive(serde::Serialize)]
struct IndelJson<'a> {
    schema_version: &'static str,
    status: &'static str,
    confident: bool,
    candidates: Vec<IndelCandidateJson<'a>>,
    /// The other strings of an mk1 card that hold wrong characters; absent when
    /// there is none.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    other_strings_wrong: &'a [OtherStringWrong],
}

/// A string beside the recovered one, by its place from 1 among those given.
#[derive(serde::Serialize)]
struct OtherStringWrong {
    string: usize,
    wrong_characters: usize,
}

#[derive(serde::Serialize)]
struct IndelCandidateJson<'a> {
    /// Absent under `--out`: the file holds it, or nothing does.
    #[serde(skip_serializing_if = "Option::is_none")]
    recovered: Option<&'a str>,
    indel_count: usize,
    region: &'static str,
    direction: &'static str,
    subst_count: usize,
}

fn region_str(r: IndelRegion) -> &'static str {
    match r {
        IndelRegion::Prefix => "prefix",
        IndelRegion::DataPart => "data-part",
        IndelRegion::CrossRegion => "cross-region",
    }
}

fn direction_str(d: IndelDirection) -> &'static str {
    match d {
        IndelDirection::Inserted => "inserted",
        IndelDirection::Deleted => "deleted",
    }
}

fn candidate_json(c: &IndelCandidate, public_only: bool) -> IndelCandidateJson<'_> {
    IndelCandidateJson {
        recovered: (!public_only).then(|| c.recovered.as_str()),
        indel_count: c.indel_count,
        region: region_str(c.region),
        direction: direction_str(c.direction),
        subst_count: c.subst_count,
    }
}

/// Text-form indel emission — each recovered string on its own line (mirrors
/// the corrected-chunks tail of `emit_repair_text`).
fn emit_indel_text<W: Write>(
    cands: &[&IndelCandidate],
    stdout: &mut W,
) -> Result<(), ToolkitError> {
    for c in cands {
        writeln!(stdout, "{}", c.recovered.as_str()).map_err(ToolkitError::Io)?;
    }
    Ok(())
}

/// JSON-form indel emission — single `IndelJson` envelope on stdout.
fn emit_indel_json<W: Write>(
    status: &'static str,
    cands: &[&IndelCandidate],
    public_only: bool,
    other_strings_wrong: &[OtherStringWrong],
    stdout: &mut W,
) -> Result<(), ToolkitError> {
    let confident = cands.iter().all(|c| c.subst_count == 0);
    let envelope = IndelJson {
        schema_version: "1",
        status,
        confident,
        candidates: cands
            .iter()
            .map(|c| candidate_json(c, public_only))
            .collect(),
        other_strings_wrong,
    };
    let body = serde_json::to_string(&envelope)
        .map_err(|e| ToolkitError::Internal(format!("indel JSON serialize: {e}")))?;
    writeln!(stdout, "{body}").map_err(ToolkitError::Io)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_whole_ms1_lengths_stay_separate() {
        // A combined length of 125 is also valid. Length alone must not join them.
        let cards = vec!["a".repeat(62), "b".repeat(63)];
        assert_eq!(repair::join_wrapped_ms1(cards.clone()), cards);
        assert_eq!(
            repair::join_wrapped_ms1(vec!["a".repeat(31), "a".repeat(31)]),
            ["a".repeat(62)]
        );
    }

    /// The Ambiguous CLI exit path is cryptographically unreachable with real
    /// vectors (~2⁻⁶⁵ checksum collision), so this unit test is the canonical
    /// coverage for the multi-candidate emit helpers. Hand-build a 2-candidate
    /// Vec (one Prefix/Inserted, one DataPart/Deleted) and assert both the
    /// text-form (one recovered per line) and the JSON envelope shape.
    #[test]
    fn emit_indel_two_candidate_text_and_json() {
        let a = IndelCandidate {
            recovered: "ms1aaa".to_string().into(),
            indel_count: 1,
            region: IndelRegion::Prefix,
            direction: IndelDirection::Inserted,
            subst_count: 0,
        };
        let b = IndelCandidate {
            recovered: "ms1bbb".to_string().into(),
            indel_count: 1,
            region: IndelRegion::DataPart,
            direction: IndelDirection::Deleted,
            subst_count: 0,
        };
        let refs = vec![&a, &b];

        let mut text = Vec::new();
        emit_indel_text(&refs, &mut text).unwrap();
        assert_eq!(String::from_utf8(text).unwrap(), "ms1aaa\nms1bbb\n");

        let mut json = Vec::new();
        emit_indel_json("ambiguous", &refs, false, &[], &mut json).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&json).expect("valid JSON envelope");
        assert_eq!(v["schema_version"], "1");
        assert_eq!(v["status"], "ambiguous");
        assert_eq!(v["confident"], true); // both have subst_count=0
        assert_eq!(v["candidates"][0]["recovered"], "ms1aaa");
        assert_eq!(v["candidates"][0]["region"], "prefix");
        assert_eq!(v["candidates"][0]["direction"], "inserted");
        assert_eq!(v["candidates"][0]["subst_count"], 0);
        assert_eq!(v["candidates"][1]["recovered"], "ms1bbb");
        assert_eq!(v["candidates"][1]["region"], "data-part");
        assert_eq!(v["candidates"][1]["direction"], "deleted");
        assert_eq!(v["candidates"][1]["subst_count"], 0);
    }
}
