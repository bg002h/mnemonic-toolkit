//! The `mt` CLI: argv intake, clap, and the five verbs. The binary
//! (`src/main.rs`) holds only the pre-main probe and calls [`main`].
//!
//! **stdout carries the artifact; stderr carries everything a human must see.**
//! That split is a hard interface boundary, not a formatting preference: the
//! output of `mt encode` exists to be piped, and the moment a legend line, a
//! banner or a blank separator shares that stream, every downstream consumer has
//! to parse `mt`'s prose out of its own input — and the first one that forgets
//! engraves a warning label as though it were a chunk.

// `Refusal` carries four strings and two optional ones — about 144 bytes — so
// clippy flags every `Result<_, Refusal>` as having a large Err variant. The
// lint is about hot paths, where a fat Err inflates every Result threaded
// through a call chain. Nothing here is a hot path: `mt` constructs at most ONE
// refusal per run and returns immediately. Boxing would put an allocation and a
// deref between the refusal and the operator to buy nothing, and every
// `Err(Refusal::new(...))` in the crate would grow a `Box::new`. Recorded as a
// judgement rather than suppressed silently.

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use std::collections::BTreeSet;
use std::io::{Read, Write};

use crate::exit::Exit;
use crate::refusal::Refusal;
use crate::{
    blocks, exit, input, locktime, node, out, parents, read_strings, refusal, report, validate,
};
use mt_codec::string_layer::pipeline;

/// Engravable backups of signed Bitcoin transactions.
#[derive(Parser)]
#[command(name = "mt", version, about, long_about = None, after_help = exit::root_help_tail())]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Turn a signed transaction into engravable form.
    ///
    /// Default: `mt1` strings — to engrave by hand, or to pipe into
    /// `me sysw pack` as bare records for text plates.
    /// `--qr`: a `tx:` record carrying the transaction's bytes, for QR plates.
    #[command(after_help = HELP_BITS_ENCODE)]
    Encode(EncodeArgs),
    /// Read `mt1` strings back and emit BROADCASTABLE HEX on stdout.
    #[command(after_help = HELP_BITS_DECODE)]
    Decode(ReadArgs),
    /// Check a set of `mt1` strings, and its signatures if a local node is reachable.
    #[command(after_help = HELP_BITS_VERIFY)]
    Verify(ReadArgs),
    /// Report what is IN a set, a PSBT or a raw transaction. Queries a local node AUTOMATICALLY if one is reachable.
    #[command(after_help = HELP_BITS_INSPECT)]
    Inspect(ReadArgs),
    /// Deprecated: use `mnemonic repair --mt1` (it takes the same mt1 strings).
    ///
    /// Prints the corrected `mt1` strings: CORRECTED, not verified. Keep the
    /// damaged plates.
    ///
    /// Reads the strings typed back from the steel, as `verify` does, and prints
    /// one string per chunk present, in chunk order, in `mt encode`'s layout.
    /// A complete set must re-derive its id first; a partial set is printed
    /// UNCHECKED. Never asks a node.
    #[command(hide = true, after_help = HELP_BITS_REPAIR)]
    Repair(RepairArgs),
    /// Print the flag surface as one line of JSON, for mnemonic-gui.
    ///
    /// Hidden (GUI tabs spec §6): not a verb a person runs, and not in the verb
    /// list of `SPEC_mt_v0_1.md` §10 item 10.
    #[command(name = "gui-schema", hide = true)]
    GuiSchema,
}

// R11: each verb's help states only the bits that verb can set. The root help
// carries the whole legend.
const HELP_BITS_ENCODE: &str = "Exit status: 0, 64 or 101, or the sum of: 1 the node proves \
an input spent, contradicts a value or does not accept the signatures; 2 the input is invalid; 8 refused; 32 a file, device or \
helper failed.";
const HELP_BITS_DECODE: &str = "Exit status: 0, 64 or 101, or the sum of: 1 the node proves \
an input spent; 2 the input is invalid; 8 refused; 16 a correction was applied or a damaged copy \
needs re-cutting; 32 a file, device or helper failed.";
const HELP_BITS_VERIFY: &str = "Exit status: 0, 64 or 101, or the sum of: 1 --transaction \
names another transaction, or the same one with other signing data, or the node does not accept \
the signatures; 2 the input is invalid, or the \
transaction given is not signed; 8 refused; 16 a correction was applied or a damaged copy needs \
re-cutting; 32 a file, device or helper failed.";
const HELP_BITS_INSPECT: &str = "Exit status: 0, 64 or 101, or the sum of: 1 the node proves \
an input spent; 2 the input is invalid; 8 refused; 16 a correction was applied or a damaged copy \
needs re-cutting; 32 a file, device or helper failed.";
const HELP_BITS_REPAIR: &str = "Exit status: 0, 64 or 101, or the sum of: 2 the input is \
invalid; 8 refused; 16 a correction was applied or a damaged copy needs re-cutting; 32 a file or \
device failed.";

/// `--allow-argv-secret` help, on every verb (FIX_mt_argv_1130 §4, exact).
const ARGV_SECRET_HELP: &str = "Accepted for compatibility; it changes nothing. A transaction, PSBT or mt1 string given as an argument is used as given, with a warning (§8.2f).";

/// Arguments shared by the two reading verbs.
#[derive(clap::Args)]
struct ReadArgs {
    /// Read the strings from a file (`inspect` also a PSBT or a raw transaction). Defaults to stdin. `-` reads stdin; a file named `-` is `./-`.
    #[arg(long, value_name = "PATH")]
    r#in: Option<std::path::PathBuf>,

    /// Accepted alone; refused together with `--in` (T13): `-` means stdin, which
    /// is already the default.
    ///
    /// F-250 gave this to `encode` and stopped there, so `mt decode -`,
    /// `mt verify -` and `mt inspect -` still answered clap's
    /// `unexpected argument '-' found` at exit 2 — measured on all three. The
    /// habit comes from `cat`, `tar`, `curl`, `gpg` and `jq`, and the reading
    /// verbs are the RECOVERY path, which is precisely where an operator
    /// reaches for a habit instead of for the manual.
    ///
    /// **ONE field for three verbs**, because `decode`, `verify` and `inspect`
    /// share this struct. Same `value_parser` as `EncodeArgs`: it admits the
    /// literal `-` and NOTHING else, so this does not open a general
    /// positional — a mistyped argument is still an error, and bearer material
    /// is used as given with a warning before clap runs (§8.2f).
    #[arg(value_name = "-", value_parser = ["-"], hide = true)]
    stdin_dash: Vec<String>,

    /// Accepted for compatibility; it changes nothing.
    #[arg(long, help = ARGV_SECRET_HELP, long_help = ARGV_SECRET_HELP)]
    allow_argv_secret: bool,

    /// Compare against a signed transaction, by FULL txid and then byte for byte. Takes a **PATH**. `-` reads stdin; a file named `-` is `./-`.
    ///
    /// `verify` only; `decode` and `inspect` refuse it. Comparing against the
    /// 20-bit set id would report a match for any transaction sharing those
    /// bits — 1 in 1,048,576 by accident, and under a second to construct
    /// deliberately.
    ///
    /// **The value name used to read `PSBT|HEX`, and mt's own help therefore
    /// invited the §8.2f leak it refuses.** An operator following it pastes the
    /// transaction, which lands in shell history and in `ps` — and then trips
    /// the refusal, having already leaked. It has always taken a path; nothing
    /// said so.
    #[arg(long, value_name = "PATH")]
    transaction: Option<std::path::PathBuf>,

    /// Suppress the report. Warnings and refusals are never suppressed.
    #[arg(long)]
    quiet: bool,

    /// Machine-readable report.
    #[arg(long)]
    json: bool,

    /// Path to `bitcoin-cli`, for a binary not on `PATH`.
    ///
    /// Naming it, even as `--bitcoin-cli bitcoin-cli`, makes the node
    /// required: a path you name that is missing, fails or does not answer
    /// adds 32 to the exit status (the report still prints). Without this
    /// flag a `bitcoin-cli` on `PATH` is used if it answers, and is a warning
    /// if not. To run offline, pass `--offline`.
    #[arg(long, value_name = "PATH", default_value = "bitcoin-cli")]
    bitcoin_cli: std::path::PathBuf,

    /// Never ask a node: no `bitcoin-cli` is run, not even one on `PATH`.
    ///
    /// The run says what was not checked and exits as it would with no node
    /// (0 when nothing else failed). Without it, `verify` gives the node the
    /// whole signed transaction to check the signatures; the node does not
    /// broadcast it. Refused with `--bitcoin-cli` (64).
    #[arg(long)]
    offline: bool,
}

#[derive(clap::Args)]
struct EncodeArgs {
    /// Read the transaction from a file. Defaults to stdin. `-` reads stdin; a file named `-` is `./-`.
    ///
    /// A transaction given as a command-line argument is used with a warning
    /// (§8.2f), because a finalized transaction is a bearer artifact and an
    /// argument lands in shell history and in `ps` output for every user on
    /// the machine.
    #[arg(long, value_name = "PATH")]
    r#in: Option<std::path::PathBuf>,

    /// Write the artifact to a FILE, **created owner-only (0600)**, instead of
    /// stdout. `--out -` is stdout; a file named `-` is `./-`. Replacing an existing
    /// file prints `mt: replaced PATH` on stderr.
    ///
    /// §6b. It exists for F-244 and for nothing else: a shell redirect cannot
    /// create a file 0600 — `>` obeys the umask, which is 022 on a default
    /// machine — so `mt encode … > strings.txt` produces the exact destination
    /// §8.2h refuses. `--out` is mt creating the file itself, through the
    /// shared crate's `write_private`, which also tightens a target that
    /// ALREADY exists: `OpenOptions::mode()` binds on create only, and
    /// re-running a command is the case an operator actually hits.
    ///
    /// **It OVERWRITES.** Ruled by the operator 2026-08-26, and stated because
    /// an unstated behaviour is one a later reader "fixes": running the same
    /// command twice destroys the first artifact.
    ///
    /// **On `encode` and `repair` alone** (`repair`: SPEC_mt decision 1f).
    /// §6b's reasoning is entirely about the refusal mt prints, and that
    /// refusal fires from the verbs whose output is bearer strings to engrave;
    /// giving `decode` the channel would half-close a hazard while reading as
    /// a whole fix.
    #[arg(long, value_name = "PATH")]
    out: Option<std::path::PathBuf>,

    /// Wallet id or fingerprint for the legend's `FROM` line.
    #[arg(long, value_name = "ID")]
    from: Option<String>,

    /// Wallet id or fingerprint for the legend's `TO` line.
    #[arg(long, value_name = "ID")]
    to: Option<String>,

    /// Free-text destination label.
    ///
    /// A separate flag **is** the ruling (§10.4): it makes the label an act of
    /// assertion by the operator rather than something that quietly appears.
    /// Nothing can check it against the transaction.
    #[arg(long, value_name = "TEXT")]
    to_label: Option<String>,

    /// An input's value, as `<index>:<amount>`. Repeatable, one per input.
    ///
    /// Per-input because a single total has two readings that differ by a whole
    /// input — deleted from the spec as a defect.
    #[arg(long, value_name = "INDEX:AMOUNT")]
    input_value: Vec<String>,

    /// The transaction that made a coin this payment spends: a file with its raw hex.
    /// Repeatable.
    ///
    /// Its bytes hash to the id that the input names, so it proves the script and the
    /// amount of the coin without a node. Needed where the parent has not been sent
    /// yet: for a payment that spends a pay-to-anchor output, whose input is empty and
    /// needs no signature, and so that Bitcoin Core can check the other signatures.
    #[arg(long, value_name = "PATH")]
    parent: Vec<std::path::PathBuf>,

    /// Group the output every N characters, for hand engraving.
    ///
    /// Opt-in and never the default: grouping affects **stdout**, and the
    /// canonical artifact is ungrouped.
    ///
    /// Refused with `--qr`, structurally: a record is engraved VERBATIM and
    /// EPD §6.4 requires the canonical unbroken string, so a grouped record is
    /// one `me sysw pack` cannot classify.
    #[arg(long, value_name = "N", conflicts_with = "qr")]
    group_size: Option<usize>,

    /// Separator to use with `--group-size`. **Horizontal whitespace only:** a tab is
    /// allowed, no control character or line break.
    ///
    /// `read_strings` strips whitespace within a line (a newline ends a string,
    /// so it is refused), so any other separator produces an artifact `mt`'s own
    /// verbs refuse. The sequence that makes it expensive: choose `-`, engrave
    /// nine plates over several hours, type them back, and find that mt cannot
    /// read what mt produced — with the encode-time banner having said "verify
    /// the ENGRAVING, not this output".
    #[arg(long, value_name = "S", default_value = " ")]
    separator: String,

    /// Emit the set's invariant 8 characters on the first string only.
    ///
    /// The first string stays full, so the output is self-describing and
    /// `decode` needs no flag of its own.
    ///
    /// Refused with `--qr`, for the same reason as `--group-size`: an elided
    /// string is not the canonical record the container admits.
    #[arg(long, conflicts_with = "qr")]
    elide_prefix: bool,

    /// Emit the `tx:` RECORD for `me sysw pack` — the SeedHammer II path —
    /// instead of `mt1` strings to engrave by hand.
    ///
    /// Carries the transaction's BYTES, as `tx:` + lowercase hex, so the device
    /// needs no `mt1` decoder. Named for what it PRODUCES: QR plates.
    ///
    /// From a PSBT this is not a concatenation — the final transaction is
    /// assembled from the PSBT's per-input witness and scriptSig fields, and is
    /// not a substring of the PSBT. It is degenerate only when the input was
    /// already raw hex.
    ///
    /// **The `--record`/`--raw`/`--chunks` family this replaces is GONE.**
    /// `--chunks` re-emitted, byte for byte, what bare `mt encode` already
    /// gives you — a chunk set rides the container as BARE `mt1` records the
    /// way `md1`/`mk1` do, so there was never anything to wrap — which left
    /// `--record` gating a choice with one side. Neither is accepted as an
    /// alias: a stale script must fail loudly, not quietly mean something else.
    #[arg(long)]
    qr: bool,

    /// Accepted alone; refused together with `--in` (T13): `-` means stdin, which
    /// is already the default.
    ///
    /// F-250. `-` is the stdin idiom in `cat`, `tar`, `curl`, `gpg` and `jq`, so
    /// an operator carrying that habit types it on their first try — and got
    /// clap's `unexpected argument '-'` for asking politely, when the intent was
    /// already satisfied.
    ///
    /// **`value_parser` admits the literal `-` and NOTHING else**, so this does
    /// not open a general positional. A mistyped argument still fails, and any
    /// bearer material is taken out of argv BEFORE clap (§8.2f, used as given
    /// with a warning), so it is unaffected by what is declared here.
    #[arg(value_name = "-", value_parser = ["-"], hide = true)]
    stdin_dash: Vec<String>,

    /// Accepted for compatibility; it changes nothing.
    #[arg(long, help = ARGV_SECRET_HELP, long_help = ARGV_SECRET_HELP)]
    allow_argv_secret: bool,

    /// Proceed even though stdout is a world-readable file (§8.2h).
    ///
    /// `mt` refuses by default: the strings ARE the engraving, and `>` creates
    /// a file at 0644 under the usual umask.
    #[arg(long)]
    allow_world_readable: bool,

    /// Suppress the inspection report. **Warnings and refusals are never
    /// suppressed**, on any verb.
    #[arg(long)]
    quiet: bool,

    /// Machine-readable report.
    #[arg(long)]
    json: bool,

    /// Path to `bitcoin-cli`, for a binary not on `PATH`.
    ///
    /// Naming it, even as `--bitcoin-cli bitcoin-cli`, makes the node
    /// required: a path you name that is missing, fails or does not answer
    /// adds 32 to the exit status. Without this flag a `bitcoin-cli` on `PATH`
    /// is used. Where the node cannot check the signatures, no strings are
    /// made (8). To run offline, pass `--offline`.
    #[arg(long, value_name = "PATH", default_value = "bitcoin-cli")]
    bitcoin_cli: std::path::PathBuf,

    /// Never ask a node: no `bitcoin-cli` is run, not even one on `PATH`.
    ///
    /// Makes the strings though nobody checks the signatures, says so, and
    /// exits 0 when nothing else failed. You need it where no node has the
    /// coins. If they do not exist yet, because an earlier transaction has not
    /// been sent, name that transaction's file with `--parent` instead, and the
    /// node can check the signatures. Without `--offline`, the node is given
    /// the whole signed transaction to check the signatures; it does not
    /// broadcast it. Refused with `--bitcoin-cli` (64).
    #[arg(long)]
    offline: bool,
}

/// `mt repair`'s arguments (`SPEC_mt_v0_1.md` decision 1f).
///
/// **Its own struct, and no node flags.** `repair` never asks a node, so it has
/// no `--bitcoin-cli` or `--offline`; and its stdout is the strings
/// themselves, as `encode`'s is, so it has no `--json` and no `--quiet`. Each
/// is refused by clap as usage (64). The input flags are `verify`'s; the
/// output flags are `encode`'s, because the output is what gets engraved.
#[derive(clap::Args)]
struct RepairArgs {
    /// Read the strings from a file. Defaults to stdin. `-` reads stdin; a file named `-` is `./-`.
    #[arg(long, value_name = "PATH")]
    r#in: Option<std::path::PathBuf>,

    /// Accepted alone; refused together with `--in`: `-` means stdin, which is
    /// already the default. Admits the literal `-` and nothing else.
    #[arg(value_name = "-", value_parser = ["-"], hide = true)]
    stdin_dash: Vec<String>,

    /// Write the corrected strings to a FILE, **created owner-only (0600)**,
    /// instead of stdout. It OVERWRITES, as `encode --out` does, and prints
    /// `mt: replaced PATH` on stderr. `--out -` is stdout; a file named `-` is `./-`.
    ///
    /// Never the input file: the typed record of the damaged plates is the
    /// evidence if a correction was wrong, and mt refuses to write over it.
    #[arg(long, value_name = "PATH")]
    out: Option<std::path::PathBuf>,

    /// Group the output every N characters, as `mt encode --group-size` does.
    #[arg(long, value_name = "N")]
    group_size: Option<usize>,

    /// Separator to use with `--group-size`. **Horizontal whitespace only:** a
    /// tab is allowed, no control character or line break, as for `mt encode`.
    #[arg(long, value_name = "S", default_value = " ")]
    separator: String,

    /// Drop `mt1` and the set's invariant 8 characters from every chunk but
    /// chunk 1, as `mt encode --elide-prefix` does for strings 2..n.
    ///
    /// By CHUNK NUMBER, not by output line: a partial set without chunk 1
    /// prints every line elided, matching the plates in the drawer.
    #[arg(long)]
    elide_prefix: bool,

    /// Proceed even though stdout is a world-readable file (§8.2h).
    ///
    /// mt refuses by default, as for `encode`: the corrected strings ARE what
    /// gets engraved, and `>` creates a file at 0644 under the usual umask.
    #[arg(long)]
    allow_world_readable: bool,

    /// Accepted for compatibility; it changes nothing.
    #[arg(long, help = ARGV_SECRET_HELP, long_help = ARGV_SECRET_HELP)]
    allow_argv_secret: bool,
}

/// §8.2f, the L1 review r1 C1: mt's own text for a clap error that carries an
/// argument's value, or `None` for one clap may print (`--help`, `--version`,
/// and the kinds whose text names only mt's own arguments).
///
/// **Fails closed.** Every kind not listed as safe is replaced, so a kind a
/// clap upgrade adds is redacted until someone looks at it. The argument is
/// named by its position in `argv` (the raw command line, before
/// `--allow-argv-secret` strips anything, so the number is the one the
/// operator typed) and its length, with the option it was given to; a flag's
/// value is found next to its flag, so an equal argument earlier does not
/// take its number (r2 m5). When the argument is 16 or more characters the
/// text carries the purge recipe, matched on the command as
/// `argv_intake`'s is.
///
/// **What is kept** (r2 m1-m3): a missing value is named as missing; what clap
/// adds from mt's own definitions (possible values, a suggested option, verb
/// or value) stays; clap's reason stays for a value under 16 characters. An
/// unexpected argument or subcommand is named as clap names it only when it
/// is within two edits of one of mt's option or verb names, or is `--` and at
/// most 10 lowercase letters and dashes (or `-` and one letter): an unquoted
/// group or a `--`-prefixed bech32 run is named by position.
pub fn clap_error_text(e: &clap::Error, argv: &[String]) -> Option<String> {
    use clap::error::{ContextKind, ContextValue, ErrorKind};
    let ctx = |k: ContextKind| match e.get(k) {
        Some(ContextValue::String(s)) => Some(s.as_str()),
        _ => None,
    };
    if matches!(
        e.kind(),
        ErrorKind::DisplayHelp
            | ErrorKind::DisplayVersion
            | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
            | ErrorKind::MissingRequiredArgument
            | ErrorKind::MissingSubcommand
    ) {
        return None;
    }
    if e.kind() == ErrorKind::ArgumentConflict {
        // Clap names only its own options here. A duplicate option can still
        // leave a dense, unclassified value in history. Warn exactly once.
        if !refusal::argv_warned()
            && argv
                .iter()
                .skip(1)
                .any(|a| validate::dense_value(validate::split_flag_value(a).1))
        {
            let mut text = e.to_string();
            // Clap's own closing line stays last.
            let footer = text
                .rfind("\nFor more information")
                .map(|at| text.split_off(at));
            append_purge_advice(&mut text, argv);
            text.push_str(footer.as_deref().unwrap_or_default());
            return Some(text);
        }
        return None;
    }
    let names = mt_names();
    let word = |t: &str| {
        let lower_dash = |s: &str| s.chars().all(|c| c.is_ascii_lowercase() || c == '-');
        (t.len() > 2 && t.len() <= 12 && t.starts_with("--") && lower_dash(&t[2..]))
            || (t.len() == 2
                && t.starts_with('-')
                && t[1..].chars().all(|c| c.is_ascii_alphabetic()))
            || (t.len() <= 32 && names.iter().any(|n| edit_distance(n, t) <= 2))
    };
    let characters = |n: usize| format!("{n} character{}", if n == 1 { "" } else { "s" });
    let flag = ctx(ContextKind::InvalidArg);
    // The flag's own long name (`--group-size` of `--group-size <N>`).
    let long = flag
        .and_then(|f| f.split_whitespace().next())
        .filter(|f| f.starts_with("--"));
    let position = |t: &str| {
        let beside_flag = long.and_then(|l| {
            let joined = format!("{l}={t}");
            argv.iter()
                .enumerate()
                .skip(1)
                .find(|(i, a)| **a == joined || (a.as_str() == t && argv[i - 1] == l))
        });
        beside_flag
            .or_else(|| {
                argv.iter().enumerate().skip(1).find(|(_, a)| {
                    a.as_str() == t || {
                        let (flag, value) = validate::split_flag_value(a);
                        flag.is_some() && value == t
                    }
                })
            })
            .map(|(i, _)| i)
    };
    let named = |t: &str| {
        let n = characters(t.chars().count());
        match position(t) {
            Some(i) => format!("argument {i} ({n})"),
            None => format!("argument ({n})"),
        }
    };
    let (line, token) = match e.kind() {
        ErrorKind::UnknownArgument => match ctx(ContextKind::InvalidArg) {
            Some(t) if word(t) => (format!("unexpected argument '{t}' found"), Some(t)),
            Some(t) => (format!("unexpected {} found", named(t)), Some(t)),
            None => ("unexpected argument found".to_string(), None),
        },
        ErrorKind::InvalidSubcommand => match ctx(ContextKind::InvalidSubcommand) {
            Some(t) if word(t) => (format!("unrecognized subcommand '{t}'"), Some(t)),
            Some(t) => (format!("unrecognized subcommand: {}", named(t)), Some(t)),
            None => ("unrecognized subcommand".to_string(), None),
        },
        _ => match ctx(ContextKind::InvalidValue) {
            Some("") => (
                match flag {
                    Some(f) => format!("a value is required for '{f}' but none was supplied"),
                    None => "a value is required but none was supplied".to_string(),
                },
                None,
            ),
            Some(t) => {
                let mut line = match flag {
                    Some(f) => format!("{} is not a value mt accepts for '{f}'", named(t)),
                    None => format!("{} is not a value mt accepts", named(t)),
                };
                if t.chars().count() < 16 {
                    if let Some(reason) = std::error::Error::source(e) {
                        line.push_str(&format!(": {reason}"));
                    }
                }
                (line, Some(t))
            }
            None => (
                match flag {
                    Some(f) => format!("the value given for '{f}' is not one mt accepts"),
                    None => "the command line is not one mt accepts".to_string(),
                },
                None,
            ),
        },
    };
    let mut text = format!("error: {line}\n");
    // mt's own definitions, which carry nothing the operator typed.
    if let Some(ContextValue::Strings(v)) = e.get(ContextKind::ValidValue) {
        if !v.is_empty() {
            text.push_str(&format!("  [possible values: {}]\n", v.join(", ")));
        }
    }
    let mut tips: Vec<String> = Vec::new();
    match e.get(ContextKind::SuggestedArg) {
        Some(ContextValue::String(s)) => tips.push(format!("a similar argument exists: '{s}'")),
        Some(ContextValue::Strings(v)) if !v.is_empty() => {
            tips.push(format!("a similar argument exists: '{}'", v.join("', '")));
        }
        _ => {}
    }
    match e.get(ContextKind::SuggestedSubcommand) {
        Some(ContextValue::String(s)) => tips.push(format!("a similar subcommand exists: '{s}'")),
        Some(ContextValue::Strings(v)) if !v.is_empty() => {
            tips.push(format!(
                "some similar subcommands exist: '{}'",
                v.join("', '")
            ));
        }
        _ => {}
    }
    if let Some(ContextValue::String(s)) = e.get(ContextKind::SuggestedValue) {
        tips.push(format!("a similar value exists: '{s}'"));
    }
    if !tips.is_empty() {
        text.push('\n');
        for t in tips {
            text.push_str(&format!("  tip: {t}\n"));
        }
    }
    if !refusal::argv_warned() && token.is_some_and(|t| !word(t) && t.chars().count() >= 16) {
        append_purge_advice(&mut text, argv);
    }
    text.push_str("\nFor more information, try '--help'.\n");
    Some(text)
}

fn append_purge_advice(text: &mut String, argv: &[String]) {
    text.push_str(
        "\n  mt does not print the argument back. If it held a transaction or an\n  \
             mt1 string, it may now be in your shell history: take it out as below,\n  \
             and re-run with the material in a file or on stdin.\n\n",
    );
    for l in refusal::purge_block(&validate::purge_surface(argv)).lines() {
        text.push_str("  ");
        text.push_str(l);
        text.push('\n');
    }
}

/// Every verb name and every `--long` option name mt defines, from its own
/// clap definition: the names a mistyped token may be echoed beside.
fn mt_names() -> Vec<String> {
    let cmd = Cli::command();
    let mut names = Vec::new();
    let add_args = |c: &clap::Command, names: &mut Vec<String>| {
        for a in c.get_arguments() {
            if let Some(l) = a.get_long() {
                names.push(format!("--{l}"));
            }
        }
    };
    add_args(&cmd, &mut names);
    for sub in cmd.get_subcommands() {
        names.push(sub.get_name().to_string());
        add_args(sub, &mut names);
    }
    names.sort();
    names.dedup();
    names
}

/// Levenshtein distance, by characters.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

/// The clap command, with each verb's refused shared flags hidden: `--help` and
/// `mt gui-schema` list only what the verb takes. The flags stay parseable for
/// the verb-specific usage diagnostics.
fn command() -> clap::Command {
    Cli::command()
        .mut_subcommand("encode", |c| c.mut_arg("json", |a| a.hide(true)))
        .mut_subcommand("decode", |c| c.mut_arg("transaction", |a| a.hide(true)))
        .mut_subcommand("inspect", |c| {
            c.mut_arg("transaction", |a| a.hide(true))
                .mut_arg("quiet", |a| a.hide(true))
        })
        .mut_subcommand("verify", |c| {
            c.mut_arg("quiet", |a| a.hide(true))
                .mut_arg("json", |a| a.hide(true))
        })
}

/// `mt`'s `main`. `stdout_closed_at_start` is the binary's pre-main probe:
/// fd 1 was closed at exec (`mt ... >&-`), before std plugged it.
pub fn main(stdout_closed_at_start: bool) -> std::process::ExitCode {
    out::set_stdout_closed_at_start(stdout_closed_at_start);
    // The raw argv is read as OsString and converted LOSSILY first, so the
    // §8.2f warning below sees every argument, including one that is not
    // UTF-8: a non-UTF-8 token cannot match a transaction (U+FFFD never does),
    // so lossy text is safe to inspect, and bearer material typed beside a bad
    // argument still gets its warning and purge recipe. T22 (I24)'s UTF-8
    // refusal (exit 64) is written AFTER the warning.
    let raw_argv: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let argv: Vec<String> = raw_argv
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();

    // §8.2f (FIX_mt_argv_1130; Brian, Batch 5/5b) -- A bearer string on argv is
    // USED AS GIVEN, WITH A WARNING, and the intake runs HERE, on raw argv,
    // before clap. The classified tokens mt takes as input are stripped and
    // carried to the verb as `--in` content: leaving one in argv would meet the
    // hidden `[-]`, whose `value_parser` rejects it, and a clap error that
    // carried it would echo the material. A classified token that is an
    // option's value stays and is that option's value; it is warned about and
    // not taken.
    let value_opts = argv
        .get(1)
        .filter(|v| validate::VERBS.contains(&v.as_str()))
        .map(|v| value_options(v))
        .unwrap_or_default();
    let intake = validate::argv_intake(&argv, &value_opts, mt1_prefixed);
    if !intake.warned.is_empty() {
        crate::refusal::set_argv_warned();
    }
    let print_warnings = |reading: bool| {
        let block = validate::warning_block(&intake.warned, intake.verb.as_deref(), &argv, reading);
        if !block.is_empty() {
            out::stderr_write(format_args!("{block}"));
        }
    };

    // T22 (I24): every argument must be valid UTF-8, refused by position
    // (exit 64). The warning is written first, and on the raw argv, so the
    // material is never echoed and never read from a run that is refused here.
    if let Err(refusal) = validate::utf8_argv_guard(raw_argv) {
        print_warnings(false);
        out::stderr_write(format_args!("{refusal}"));
        return std::process::ExitCode::from(refusal.class.to_exit_code());
    }

    let parsed = command()
        .try_get_matches_from(&intake.argv)
        .and_then(|m| Cli::from_arg_matches(&m).map(|cli| (cli, m)));
    let (cli, matches) = match parsed {
        Ok(p) => p,
        Err(e) => {
            // A clap error: nothing was read, so every ending is "not taken".
            print_warnings(false);
            // §8.2f (L1 review r1 C1): clap's own text for an error that
            // carries an argument's value prints the value, so it is never
            // used. What the classifier did not name (a string grouped with
            // `.`, an elided chunk with a misread in it) would otherwise be
            // echoed whole.
            if e.use_stderr() {
                if let Some(text) = clap_error_text(&e, &argv) {
                    out::stderr_write(format_args!("{text}"));
                    return std::process::ExitCode::from(out::exit_code(Exit::USAGE));
                }
            }
            // S1: `--help` and `--version` go to stdout under the same write
            // rule as the verbs; a usage error with no argument value keeps
            // clap's stderr text, and exits 64 (exit-code spec decision 2:
            // mt's clap arguments are all settings or paths, none an input
            // value).
            if e.use_stderr() || !out::read_only() {
                if let Err(w) = e.print() {
                    if !e.use_stderr() {
                        out::failed(&w);
                    }
                }
            }
            let outcome = if e.use_stderr() {
                Exit::USAGE
            } else {
                Exit::OK
            };
            return std::process::ExitCode::from(out::exit_code(outcome));
        }
    };
    // `encode` reads one transaction: argv material beside `--in` or `-` is the
    // §10.10 two-inputs refusal, before any read, so the warning is "not taken".
    let two_inputs = match &cli.command {
        Command::Encode(a) => {
            intake.material.is_some() && (a.r#in.is_some() || !a.stdin_dash.is_empty())
        }
        _ => false,
    };
    // §6j J2 (FIX_stdio_contract D3): two stdin readers are refused before any
    // read too, so the warning is "not taken" then as well. A path `--in` with
    // `-` is the older §10.10 text (and `repair`'s library keeps it).
    let j2_refused = {
        let material = intake.material.is_some();
        let (verb, in_flag, transaction, dash) = match &cli.command {
            Command::Encode(a) => ("encode", a.r#in.as_deref(), None, !a.stdin_dash.is_empty()),
            Command::Decode(a) => ("decode", a.r#in.as_deref(), None, !a.stdin_dash.is_empty()),
            Command::Verify(a) => (
                "verify",
                a.r#in.as_deref(),
                a.transaction.as_deref(),
                !a.stdin_dash.is_empty(),
            ),
            Command::Inspect(a) => ("inspect", a.r#in.as_deref(), None, !a.stdin_dash.is_empty()),
            Command::Repair(a) => ("repair", a.r#in.as_deref(), None, !a.stdin_dash.is_empty()),
            Command::GuiSchema => ("", None, None, false),
        };
        let names_path = in_flag.is_some_and(|p| p != std::path::Path::new("-"));
        !(verb.is_empty() || names_path && dash)
            && j2_places(verb, in_flag, transaction, material, &argv).len() >= 2
    };
    print_warnings(!two_inputs && !j2_refused);
    // R9: a `--bitcoin-cli` the operator NAMED is a helper they asked for, so
    // its failure, absence included, is IO (32). The default is not: its
    // absence is the offline path.
    //
    // GATED ON THE VERB: clap panics (exit 101) on `value_source` or
    // `get_flag` for an id a subcommand does not define, and `repair` defines
    // neither -- it never asks a node, and has no flag to spoof that.
    if let Some((_, m)) = matches
        .subcommand()
        .filter(|(name, _)| matches!(*name, "encode" | "decode" | "verify" | "inspect"))
    {
        if m.value_source("bitcoin_cli") == Some(clap::parser::ValueSource::CommandLine) {
            if let Some(p) = m.get_one::<std::path::PathBuf>("bitcoin_cli") {
                node::helper_named(p);
            }
        }
        // `--offline` (§2b item 1): no `bitcoin-cli` runs. Each verb refuses it
        // with `--bitcoin-cli`, and `verify` refuses it outright, before input.
        if m.get_flag("offline") {
            node::go_offline();
        }
    }
    let first_taken = intake.first_taken;
    let code = match cli.command {
        Command::Encode(args) => run(encode(args, intake.material, first_taken)),
        Command::Decode(args) => run(decode(args, intake.material)),
        Command::Verify(args) => run(verify(args, intake.material)),
        Command::Inspect(args) => run(inspect(args, intake.material)),
        Command::Repair(args) => repair(args, intake.material),
        Command::GuiSchema => {
            let line = serde_json::to_string(&crate::gui_schema::build_schema(&command()))
                .unwrap_or_default();
            out::stdout_write(&format!("{line}\n"));
            out::exit_code(Exit::OK)
        }
    };
    // Ruling S5, last of all: the reader refused (2) a call that holds a warned
    // positional and a later one that was not.
    if intake.quote_remedy && code < exit::USAGE && code & exit::INVALID != 0 {
        if let Some(verb) = &intake.verb {
            out::stderr_write(format_args!("{}", validate::quote_remedy_line(verb)));
        }
    }
    std::process::ExitCode::from(code)
}

/// The long options the typed verb defines as taking a value, read from its
/// clap definition: a classified token that follows one of these (or is the
/// `=` part of one) is that option's value (engrave I-5).
fn value_options(verb: &str) -> Vec<String> {
    let mut cmd = Cli::command();
    cmd.build();
    cmd.find_subcommand(verb)
        .map(|c| {
            c.get_arguments()
                .filter(|a| a.get_action().takes_values())
                .filter_map(|a| a.get_long().map(|l| format!("--{l}")))
                .collect()
        })
        .unwrap_or_default()
}

/// §3.2 item 8 (toolkit `argv_shape::mt1_prefixed`, copied): squashed as
/// `argv_carrier` squashes and lowercased, the token starts `mt1`, `mtl` or
/// `mti` and continues in bech32 or the reader's confusables (`1`, `b`, `i`,
/// `o`). Any length: on the reading verbs a positional is a card, and no card
/// begins `mt`. Streams; allocates nothing but the trimmed bounds.
pub(crate) fn mt1_prefixed(t: &str) -> bool {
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

/// Exit 0 means every check passed; non-zero otherwise. `mt decode`'s
/// documented pipeline depends on it. A refusal exits with its class, plus
/// every bit the run reported before it (exit-code spec R1).
fn run(r: Result<(), Refusal>) -> u8 {
    match r {
        Ok(()) => out::exit_code(Exit::OK),
        Err(refusal) => {
            out::stderr_write(format_args!("{refusal}"));
            out::exit_code(refusal.class)
        }
    }
}

/// `mt repair`: the library's [`crate::repair::run`] on the process's own
/// streams, with the probe's facts, then the write-failure line, last.
fn repair(args: RepairArgs, material: Option<Vec<u8>>) -> u8 {
    // The grouping setting first, as `encode` judges it. With no
    // `--group-size` the separator is unused and nothing is refused.
    if let Err(refusal) = separator_guard(args.group_size, &args.separator, "repair") {
        out::stderr_write(format_args!("{refusal}"));
        let _ = repair_deprecation_note();
        return out::exit_code(refusal.class);
    }
    // §6j J2 (FIX_stdio_contract D3): stdin is read once. Only when `--in` is
    // absent or exactly `-`; with `--in FILE` the library keeps its §10.10
    // two-inputs text. A refusal is printed, then the deprecation note, as for
    // every other `mt repair` ending.
    if !in_names_path(&args.r#in) {
        let places = j2_places(
            "repair",
            args.r#in.as_deref(),
            None,
            material.is_some(),
            &process_argv(),
        );
        if let Err(refusal) = stdin_once_guard("repair", &places) {
            out::stderr_write(format_args!("{refusal}"));
            let _ = repair_deprecation_note();
            return out::exit_code(refusal.class);
        }
    }
    let mut req = crate::repair::RepairRequest::new(crate::repair::MT_REPAIR);
    req.input = args.r#in;
    req.stdin_dash = !args.stdin_dash.is_empty();
    // §6j J6 (D8): `--out -` is stdout.
    req.out = args
        .out
        .filter(|p| p.as_path() != std::path::Path::new("-"));
    req.elide_prefix = args.elide_prefix;
    req.group_size = args.group_size;
    req.separator = args.separator;
    req.allow_world_readable = args.allow_world_readable;
    req.material = material;
    let mut stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut stderr = std::io::stderr();
    let is_terminal = std::io::IsTerminal::is_terminal(&stdout);
    let facts = crate::repair::StdoutFacts {
        is_terminal,
        closed_at_start: out::stdout_closed_at_start(),
        read_only: out::fd1_not_writable(),
    };
    let mut io = crate::repair::RepairIo::new(&mut stdin, &mut stdout, &mut stderr, facts);
    let outcome = crate::repair::run(req, &mut io);
    // After the run (so decision 1f's notice still leads), and before the
    // write-failure line (which stays last: out.rs S1).
    let _ = repair_deprecation_note();
    if let Some(e) = &outcome.write_error {
        out::stderr_write(format_args!("mt: cannot write the output: {e}\n"));
    }
    outcome.code
}

/// The one stderr line `mt repair` prints once it has parsed, on success and
/// refusal alike (mnemonic-toolkit `design/SPEC_repair_move.md` §6.1): the
/// verb is hidden and deprecated in favour of `mnemonic repair --mt1`. A
/// failed write of it adds nothing to the exit status. Shaped as a check so
/// `scripts/mutate-refusals.sh` can neuter it (tests/refusals.toml).
fn repair_deprecation_note() -> Result<(), Refusal> {
    out::stderr_write(format_args!("{REPAIR_DEPRECATION_NOTE}\n"));
    Ok(())
}

/// The note's text, exactly.
pub(crate) const REPAIR_DEPRECATION_NOTE: &str = "note: `mt repair` is deprecated and will be \
    removed in a later release; use `mnemonic repair --mt1`, which reads the same input and \
    exits the same way.";

/// `encode`'s `--in` arm, lifted so the two `--in` branches of the intake match
/// share one reader rather than two copies of the same refusal.
fn read_encode_file(path: &std::path::Path) -> Result<Vec<u8>, Refusal> {
    std::fs::read(path).map_err(|e| {
        Refusal::new(
            Exit::IO,
            "encode",
            "§8.2e",
            // §6j J9 (FIX_stdio_contract D16): named by its flag, never by its path.
            "cannot read the --in file",
            format!("The file could not be opened: {e}."),
        )
        .with_purge_if(validate::dense_value(&path.to_string_lossy()))
    })
}

/// Q1a: the input a verb reads is `--in <path>`; else standard input, unless
/// `--allow-argv-secret` material was admitted (then there is nothing to
/// compare).
pub fn input_endpoint(
    path: Option<&std::path::Path>,
    has_argv_material: bool,
    stdin_dash: bool,
) -> Option<mnemonic_io_lib::write::Endpoint<'_>> {
    match path {
        Some(p) => Some(mnemonic_io_lib::write::Endpoint::Path(p)),
        // `-` typed beside argv material reads stdin too (§3 item 3).
        None if has_argv_material && !stdin_dash => None,
        None => Some(mnemonic_io_lib::write::Endpoint::Stdin),
    }
}

/// §10.10 (ruling S3): `encode` reads one transaction, so argv material beside
/// `--in` or `-` is a refusal before any read. `first` is (position, characters)
/// of the first token taken as input.
fn argv_two_inputs_guard(
    has_in: bool,
    in_was_dash: bool,
    dash: bool,
    material: bool,
    first: Option<(usize, usize)>,
) -> Result<(), Refusal> {
    let (true, Some((n, l))) = (material && (has_in || dash), first) else {
        return Ok(());
    };
    let (head_s, shown, d, f) = if in_was_dash {
        (
            "`--in -`",
            "`--in -`",
            "`--in -` names standard input",
            "standard input",
        )
    } else if has_in {
        ("--in", "--in", "`--in` names a file", "the file")
    } else {
        ("`-`", "`-`", "`-` names standard input", "standard input")
    };
    Err(Refusal::new(
        Exit::USAGE,
        "encode",
        "§10.10",
        format!("{head_s} and argument {n} name two different inputs"),
        format!(
            "{d} and argument {n} ({l} characters) is a transaction typed on the command \
             line, and mt reads exactly one input. Picking either one silently could give \
             you the answer for the input you did not mean, at exit 0.\n\
             \n\
             mt refuses rather than choosing for you."
        ),
    )
    .with_remedy(format!(
        "Drop argument {n} to read {f}, or drop {shown} to read argument {n}."
    )))
}

fn encode(
    mut args: EncodeArgs,
    argv_material: Option<Vec<u8>>,
    first_taken: Option<(usize, usize)>,
) -> Result<(), Refusal> {
    let mut stderr = std::io::stderr();
    // §6j J6 (FIX_stdio_contract D8): `--out -` is "no `--out`", so it is
    // stdout, judged as stdout is (§8.2h). A file named `-` is `./-`.
    if args.out.as_deref() == Some(std::path::Path::new("-")) {
        args.out = None;
    }
    json_unsupported_guard(args.json, "encode")?;
    offline_with_bitcoin_cli_guard(args.offline, node::is_named(), "encode")?;
    // A setting, judged from the command line alone, so before any input is
    // read (exit-code spec R2).
    separator_guard(args.group_size, &args.separator, "encode")?;
    for (flag, value) in [
        ("--from", &args.from),
        ("--to", &args.to),
        ("--to-label", &args.to_label),
    ] {
        one_line_guard(flag, value.as_deref(), "encode")?;
    }
    parents::takes_a_file_guard(&args.parent)?;
    in_with_dash_guard(
        in_names_path(&args.r#in),
        !args.stdin_dash.is_empty(),
        "encode",
    )?;
    // §6j J2 (D3): before `argv_two_inputs_guard`.
    stdin_once_guard(
        "encode",
        &j2_places(
            "encode",
            args.r#in.as_deref(),
            None,
            argv_material.is_some(),
            &process_argv(),
        ),
    )?;
    // D1a: the guard learns that `--in` was `-` before D1's rewrite.
    let in_was_dash = args.r#in.as_deref() == Some(std::path::Path::new("-"));
    argv_two_inputs_guard(
        args.r#in.is_some(),
        in_was_dash,
        !args.stdin_dash.is_empty(),
        argv_material.is_some(),
        first_taken,
    )?;
    if in_dash_to_stdin(&mut args.r#in) {
        args.stdin_dash = vec!["-".into()];
    }
    // §8.2i: the output is never one of the inputs (Q1c: before any read).
    // After every command-line check: it stats files (R2).
    //
    // §6j J8 (FIX_stdio_contract D17, Q1 ruled B): on `encode`, stdin is never
    // the same file as an `--out` FILE: stdin is read to its end before the
    // write, and the write is a temp file and a rename. An `--out` that names a
    // standard stream (`/dev/stdin`, `/dev/fd/N`) is still compared. `repair`
    // keeps its comparison (decision 1f): `same_file_guard` itself is unchanged.
    let input = input_endpoint(
        args.r#in.as_deref(),
        argv_material.is_some(),
        !args.stdin_dash.is_empty(),
    );
    let input = match (args.out.as_deref(), input) {
        (Some(p), Some(mnemonic_io_lib::write::Endpoint::Stdin))
            if crate::stdio_contract::stdio_alias_of(p).is_none() =>
        {
            None
        }
        (_, i) => i,
    };
    validate::same_file_guard(
        "encode",
        match args.out.as_deref() {
            Some(p) => mnemonic_io_lib::write::Endpoint::Path(p),
            None => mnemonic_io_lib::write::Endpoint::Stdout,
        },
        input,
        "--in",
    )?;
    for parent in &args.parent {
        validate::same_file_guard(
            "encode",
            match args.out.as_deref() {
                Some(p) => mnemonic_io_lib::write::Endpoint::Path(p),
                None => mnemonic_io_lib::write::Endpoint::Stdout,
            },
            Some(mnemonic_io_lib::write::Endpoint::Path(parent)),
            "--parent",
        )?;
    }

    let raw = match (&args.r#in, argv_material) {
        // Material beside `--in` was refused above (§10.10): one input only.
        (Some(path), _) => read_encode_file(path)?,
        // §6d: admitted material reaches the tool through THE SAME INTERNAL
        // PATH as `--in` content, and is never re-presented to clap.
        (None, Some(material)) => material,
        (None, None) => {
            // The TTY welcome line. Without it, a new user's first action looks
            // like a hang — §10.10, and the operator's own confusion found it.
            if let Some(w) = blocks::welcome_if_tty() {
                let _ = writeln!(stderr, "{w}");
            }
            let mut buf = Vec::new();
            std::io::stdin().read_to_end(&mut buf).map_err(|e| {
                Refusal::new(
                    Exit::IO,
                    "encode",
                    "§8.2e",
                    "cannot read stdin",
                    format!("Reading from standard input failed: {e}."),
                )
            })?;
            buf
        }
    };
    input::utf16_guard(&raw, "encode", "mt encode")?;
    let raw = input::without_mark(raw);

    // §8.9 BEFORE §8.2e. Sniffing's step-4 refusal names what it saw — the first
    // eight bytes — so an operator can tell what mt thought it received. For an
    // `ms1` string those bytes are SECRET SEED ENTROPY, and the refusal would be
    // the second place they land. `me` learnt this the same way; the fix is
    // ordering, and nothing else.
    validate::secret_guard(&raw, "encode")?;

    // §8.2g — a WARNING, never a refusal.
    if let Some(w) = validate::file_mode_warning(args.r#in.as_deref(), "--in") {
        let _ = writeln!(stderr, "{w}");
    }

    txid_paste_guard(&raw, "encode")?;
    let sniffed = input::sniff(&raw)?;
    let asserted = parse_input_values(&args.input_value)?;
    check_input_value_indices(&asserted, &args)?;

    // Both payloads reach the same checks, each by ITS OWN VOCABULARY (§8.1).
    // The spent scripts, kept from a PSBT for §8.6; raw hex has none.
    let mut spent_scripts: Vec<Option<bitcoin::ScriptBuf>> = Vec::new();
    let mut claimed_scripts: BTreeSet<usize> = BTreeSet::new();
    let (tx, mut values, from_raw_hex, source_warnings) = match sniffed {
        input::Input::Psbt(bytes) => {
            let (psbt, used) = psbt_exact(&bytes).map_err(|e| {
                // A version 2 PSBT re-exported as it was is refused again.
                let remedy = if matches!(e, bitcoin::psbt::Error::Version(_)) {
                    "mt reads PSBT version 0. Export the PSBT as version 0, or pass the \
                     signed transaction as raw hex."
                } else {
                    "Re-export it from the wallet that built it."
                };
                Refusal::new(
                    Exit::INVALID,
                    "encode",
                    "§8.2e",
                    "input carries the PSBT magic but does not parse",
                    format!(
                        "The `psbt\\xff` magic is present, so this was meant to be a \
                         PSBT, but decoding it failed: {e}."
                    ),
                )
                .with_remedy(remedy)
            })?;
            input::psbt_end_guard(bytes.len(), used, "encode")?;

            validate::finalized_guard_psbt(&psbt)?; // §8.1
            validate::non_witness_utxo_guard(&psbt)?; // §8.2d
            validate::require_psbt_input_values(&psbt, &asserted)?; // §8.2c

            // A record beats an assertion, and WHICH record decides the column
            // the number renders in: a non_witness_utxo has just been bound to
            // the input's txid by §8.2d, while a witness_utxo is the wallet's
            // word and nothing has agreed with it. Nothing here can be None —
            // §8.2c refused that case a line ago.
            let values: Vec<Option<(u64, report::Provenance)>> = (0..psbt.inputs.len())
                .map(|n| {
                    // The LABEL comes back WITH the number, from one place. It
                    // used to be derived here from `non_witness_utxo.is_some()`
                    // while the value came from `psbt_input_value` — and a
                    // record that matched the txid but had no output at the
                    // input's vout made the two disagree, putting an unverified
                    // number under a verified heading.
                    psbt_record_value(&psbt, n).or_else(|| {
                        asserted
                            .iter()
                            .find(|(i, _)| *i as usize == n)
                            .map(|(_, v)| (*v, report::Provenance::OperatorAsserted))
                    })
                })
                .collect();
            // A supplied value that CONTRADICTS the record was discarded without
            // a word. The record wins -- correctly, it is the stronger source --
            // but silence lets an operator believe mt used their number, and the
            // number they typed is the one they will check the fee against.
            for (i, supplied) in &asserted {
                let n = *i as usize;
                if let Some((record, src)) = validate::psbt_input_value(&psbt, n) {
                    if record != *supplied {
                        let _ = writeln!(
                            stderr,
                            "{}",
                            refusal::Warning::new(
                                format!(
                                    "--input-value {n}:{} disagrees with the PSBT, and mt used the PSBT.",
                                    fmt_btc(*supplied)
                                ),
                                format!(
                                    "The PSBT's own record says {}, and mt used that: {}\n\
                                     \n\
                                     mt is not ignoring you by accident. If the PSBT is \
                                     wrong, the transaction is signed over the wrong \
                                     value and re-exporting it is the fix — changing the \
                                     number on mt's command line would only change what \
                                     mt PRINTS, not what the signature commits to.",
                                    fmt_btc(record),
                                    match src {
                                        validate::ValueSource::TxidBound =>
                                            "it is bound to the input's txid by §8.2d, so \
                                             it is the stronger of the two.",
                                        validate::ValueSource::PsbtClaimed =>
                                            "it is a witness_utxo, which nothing has \
                                             checked — so BOTH numbers are claims, and mt \
                                             prefers the one the signer saw.",
                                    }
                                ),
                            )
                        );
                    }
                }
            }
            let source_warnings = validate::source_script_warnings(&psbt);
            spent_scripts = (0..psbt.inputs.len())
                .map(|n| validate::psbt_spent_script(&psbt, n))
                .collect();
            claimed_scripts = validate::claimed_scripts(&psbt);
            (
                psbt.extract_tx_unchecked_fee_rate(),
                values,
                false,
                source_warnings,
            )
        }
        input::Input::RawHex(b) => {
            let tx = decode_tx(&b, "encode", Subject::Input)?;
            let values: Vec<Option<(u64, report::Provenance)>> = (0..tx.input.len())
                .map(|n| {
                    asserted
                        .iter()
                        .find(|(i, _)| *i as usize == n)
                        .map(|(_, v)| (*v, report::Provenance::OperatorAsserted))
                })
                .collect();
            (tx, values, true, Vec::new())
        }
    };

    input_index_range_guard(&asserted, tx.input.len())?;

    // A parent's bytes hash to the id that the input names, so what it says of the coin
    // goes before every other word, the node's included.
    let parents::Parents {
        coins: parent_coins,
        warnings,
    } = parents::of(&args.parent, &tx)?;
    for w in warnings {
        let _ = writeln!(stderr, "{w}");
    }
    spent_scripts.resize(tx.input.len(), None);
    for (n, coin) in parent_coins.iter().enumerate() {
        let Some(coin) = coin else { continue };
        let made = coin.out.value.to_sat();
        if let Some((claimed, _)) = values[n] {
            parents::amount_guard(n, claimed, made)?;
        }
        values[n] = Some((made, report::Provenance::TxidBound));
        spent_scripts[n] = Some(coin.out.script_pubkey.clone());
        claimed_scripts.remove(&n);
    }

    // §6a: the node is consulted AUTOMATICALLY. It is where an unbound value
    // becomes a bound one, so it runs BEFORE §8.2b's arithmetic.
    node::say_when_waiting();
    let node = node::Node::find(&args.bitcoin_cli);
    let mut readings = node.as_ref().map(node::Readings::new);

    // ASKED FIRST, exactly as `Report::build` asks it: has THIS transaction
    // already confirmed?
    //
    // **Every input of a confirmed transaction is spent — by itself — and every
    // parent is confirmed, which is bit-for-bit the §8.5 condition.** Without
    // this question the success case is reported as the theft case, and the
    // refusal tells an operator whose payment WENT THROUGH that it "can never be
    // broadcast" and to build a new transaction. An operator who follows that
    // pays twice.
    //
    // §6a's five states already ruled the ordering and `report.rs` already
    // implements it; this was the SECOND SITE asking the weaker question. Found
    // by running against a real node — no offline or stubbed test could see it,
    // because all three §8.5 cases share `gettxout -> null` and differ only in
    // `getrawtransaction` on a txid the stub was never asked about.
    // Index state read BEFORE the own question (architect I-1): Core answers
    // getrawtransaction from a txindex still building, so an own "not found"
    // proves nothing unless the index was synced when it was asked.
    let txindex = readings.as_mut().is_some_and(|n| n.has_txindex());
    let mut index_not_synced = false;
    let mut unknown_parent = false;
    let mut pending = false;
    let own = readings.as_mut().map(|nd| nd.is_confirmed(&txid_of(&tx)));
    let mut already_confirmed = own == Some(node::ParentState::Confirmed);
    let mut node_unanswered = own == Some(node::ParentState::Unanswered);

    // The node's word on each spent script goes before a PSBT's `witness_utxo`, which
    // is only the wallet's; raw hex names none. A script that the coin's txid proves
    // (`non_witness_utxo`, `--parent`) stays.
    if let (Some(nd), false) = (readings.as_mut(), node_unanswered) {
        for (n, inp) in tx.input.iter().enumerate() {
            let op = inp.previous_output;
            if spent_scripts[n].is_some() && !claimed_scripts.contains(&n) {
                continue;
            }
            if let Some(s) = nd.spent_script(&op.txid.to_string(), op.vout) {
                spent_scripts[n] = Some(s);
                claimed_scripts.remove(&n);
            }
        }
    }
    if from_raw_hex {
        validate::finalized_guard_raw(&tx, &spent_scripts)?; // §8.3
    }
    // §8.6 binds both payloads: an input whose satisfaction does not bind the
    // outputs is redirectable by any holder, and the legend's TO line is a lie.
    validate::satisfaction_guard(&tx, &spent_scripts)?;

    // Amounts of coins that are not in a block yet. Their transaction's id proves them;
    // they count in the sum of §8.2b and are not in the report.
    let mut waiting: Vec<Option<u64>> = vec![None; tx.input.len()];
    if let (Some(nd), false, false) = (readings.as_mut(), already_confirmed, node_unanswered) {
        for (n, inp) in tx.input.iter().enumerate() {
            let op = inp.previous_output;
            match nd.coin(&op.txid.to_string(), op.vout).0 {
                node::Utxo::Unspent(chain_sat) => {
                    match values[n] {
                        // §6a: two integers, both claiming to be this input's
                        // value. mt cannot tell which is wrong, so it refuses.
                        Some((claimed, _)) => {
                            validate::value_mismatch_guard(n, claimed, chain_sat)?;
                        }
                        None => {}
                    }
                    // The chain's answer wins the LABEL as well as the number:
                    // it is the only one anything checked.
                    values[n] = Some((chain_sat, report::Provenance::ChainFetched));
                }
                node::Utxo::Unanswered => node_unanswered = true,
                node::Utxo::Null => {
                    // §8.5 needs BOTH facts. `include_mempool` is false by
                    // ruling, so null is the EXPECTED answer for an unconfirmed
                    // parent — refusing on it alone states something untrue
                    // inside a refusal.
                    let parent = nd.is_confirmed(&op.txid.to_string());
                    if parent == node::ParentState::Unanswered {
                        node_unanswered = true;
                    }
                    waiting[n] = nd.parent_value(&op.txid.to_string(), op.vout);
                    if parent == node::ParentState::Confirmed && !txindex {
                        index_not_synced = true;
                    }
                    unknown_parent |= parent == node::ParentState::NotFound && !txindex;
                    pending |= parent == node::ParentState::InMempool
                        || parent == node::ParentState::NotFound && txindex;
                    let confirmed = parent == node::ParentState::Confirmed && txindex;
                    if confirmed {
                        match nd.recheck_own(&txid_of(&tx)) {
                            node::ParentState::Confirmed => {
                                already_confirmed = true;
                                break;
                            }
                            node::ParentState::Unanswered => {
                                node_unanswered = true;
                                break;
                            }
                            node::ParentState::NotFound | node::ParentState::InMempool => {
                                let legacy = tx.input.iter().any(|i| i.witness.is_empty());
                                validate::spent_input_guard(n, &op.to_string(), true, legacy)?;
                            }
                        }
                    }
                    // Without a synced index: the parent, or this payment, is in a block
                    // when the node says so of the parent, or has an output of either.
                    if let (Some(made), false) = (&parent_coins[n], txindex) {
                        let gone = parent == node::ParentState::Confirmed
                            || parent != node::ParentState::InMempool
                                && (nd.has_a_coin_of(&op.txid.to_string(), made.outputs)
                                    || nd.has_a_coin_of(&txid_of(&tx), tx.output.len()));
                        // Asked again: the parent may have got into a block just now.
                        let gone = gone
                            && nd.node.coin(&op.txid.to_string(), op.vout).0 == node::Utxo::Null;
                        parents::coin_gone_guard(n, &op.to_string(), gone)?;
                        // Or a coin that the parent spends is gone. Asked again, and the
                        // coin of the parent last: if the parent itself got into a block
                        // just now, its coin is there.
                        let own = (parent == node::ParentState::NotFound)
                            .then(|| nd.gone_from_a_block(&made.spends))
                            .flatten()
                            .filter(|c| {
                                nd.node.coin(&c.txid.to_string(), c.vout).0 == node::Utxo::Null
                                    && nd.node.coin(&op.txid.to_string(), op.vout).0
                                        == node::Utxo::Null
                            });
                        parents::own_coin_gone_guard(n, &op.to_string(), own)?;
                    }
                    // With it: a parent that is nowhere, and whose own coin was spent in
                    // a block by another transaction, will never come.
                    if let (Some(made), true, node::ParentState::NotFound) =
                        (&parent_coins[n], txindex, parent)
                    {
                        let dead = made.spends.iter().copied().find(|c| {
                            nd.coin(&c.txid.to_string(), c.vout).0 == node::Utxo::Null
                                && nd.is_confirmed(&c.txid.to_string())
                                    == node::ParentState::Confirmed
                        });
                        // Both asked again: either may have got into a block just now.
                        let dead = dead.filter(|c| {
                            nd.node.coin(&c.txid.to_string(), c.vout).0 == node::Utxo::Null
                                && nd.recheck_own(&op.txid.to_string())
                                    == node::ParentState::NotFound
                        });
                        parents::parent_dead_guard(n, &op.to_string(), dead)?;
                    }
                    // After §8.5: a coin that is gone is the graver fault, and a payment
                    // that is in a block is not judged.
                    if let (Some((claimed, _)), Some(made)) = (values[n], waiting[n]) {
                        validate::value_mismatch_guard(n, claimed, made)?;
                        values[n] = Some((made, report::Provenance::ChainFetched));
                    }
                }
            }
        }
    }

    // §8.7b — before chunking, so the ceiling is named rather than a codec error, and
    // before any script is walked.
    let tx_bytes = bitcoin::consensus::serialize(&tx);
    debug_assert_eq!(txid_of(&tx), tx.compute_txid().to_string());
    validate::chunk_ceiling_guard(
        tx_bytes
            .len()
            .div_ceil(mt_codec::consts::PAYLOAD_CEILING_BYTES),
    )?;

    // What §8.6 cannot tell of an input's signatures, and a script that fails with
    // what the input holds. A confirmed transaction is signed.
    if !already_confirmed {
        validate::multisig_complete_guard(&tx, &spent_scripts)?;
        validate::bare_signatures_complete_guard(&tx, &spent_scripts)?;
    }

    // §6b: only Bitcoin Core can tell a right signature from a wrong one.
    let mut not_seen = Vec::new();
    let signatures = match &node {
        None => node::Signatures::NotChecked(node::NotChecked::NoNode),
        // Only the signing data that is in the block has been judged there.
        Some(_)
            if already_confirmed
                && readings.as_mut().and_then(|r| r.wtxid(&txid_of(&tx)))
                    == Some(tx.compute_wtxid().to_string()) =>
        {
            node::Signatures::NotChecked(node::NotChecked::Confirmed)
        }
        Some(_) if node_unanswered => node::Signatures::NotChecked(node::NotChecked::NoAnswer),
        Some(n) => {
            let (said, from_parent) = n.signatures(&tx, &parent_coins);
            not_seen = from_parent;
            said
        }
    };
    if let node::Signatures::Wrong(_) = &signatures {
        // Core does not say what is wrong. Where mt sees it, that goes first.
        use validate::FindingKind::{Locked, NotSigned};
        let mut seen = validate::signature_doubts(&tx, &spent_scripts);
        seen.retain(|f| matches!(f.kind, Locked | NotSigned));
        say_findings(&seen, |_| false, &mut stderr);
    }
    signatures_guard(&signatures, "encode")?;
    if !already_confirmed {
        let mut doubts = validate::signature_doubts(&tx, &spent_scripts);
        if signatures == node::Signatures::Right {
            // Core has answered what mt could not tell, from the coins themselves.
            doubts.retain(|f| f.kind != validate::FindingKind::Doubt);
            claimed_scripts.clear();
        }
        let holds = script_holds_guard(&signatures, &claimed_scripts, &mut doubts);
        say_findings(&doubts, |_| false, &mut stderr);
        for &n in &claimed_scripts {
            let _ = writeln!(stderr, "{}", validate::claimed_script_warning(n));
        }
        holds?;
    }

    // §8.2b — the value checks rust-bitcoin's verify_transaction never made.
    let sats: Vec<Option<u64>> = values
        .iter()
        .zip(&waiting)
        .map(|(v, w)| v.map(|(s, _)| s).or(*w))
        .collect();
    validate::value_guard(&tx, &sats, node.is_some())?;

    let txid = tx.compute_txid().to_string();
    let strings = pipeline::encode(&tx_bytes, &tx.compute_wtxid().to_string()).map_err(|e| {
        Refusal::new(
            Exit::INTERNAL,
            "encode",
            "§3b",
            "transaction cannot be chunked",
            format!("{e}"),
        )
    })?;

    // §8.2c's legacy warning fires ONLY where the value is bound by NOTHING —
    // no non_witness_utxo, no chain fetch. The earlier rule fired on every
    // legacy input while asserting mt could not bind the value by txid, which
    // §8.2d now does, so on the common path it printed a false capitalised
    // block and trained the operator to skip the rare case where it is true.
    // E3: checked. `value_guard` has already refused an out-of-range output set,
    // so `None` is unreachable here; the non-panicking fallback is 0.
    let out_total: u64 = validate::checked_output_total(&tx).unwrap_or(0);
    // Checked: an overflowing total is no total (`fee_sat` None), not a wrapped one.
    let in_total: Option<u64> =
        validate::checked_in_total(&values.iter().map(|v| v.map(|(s, _)| s)).collect::<Vec<_>>())
            .ok()
            .flatten();
    let fee_sat = in_total.and_then(|i| i.checked_sub(out_total));
    for (n, inp) in tx.input.iter().enumerate() {
        // GATE ON THE PROVENANCE, not on `witness.is_empty()`. "Is this input
        // non-witness" is not the question §8.2c asks — the question is whether
        // ANYTHING has checked its value, and the code had already answered that
        // a hundred lines earlier and thrown the answer away.
        let unverified = values[n].is_none_or(|(_, p)| !p.is_verified());
        let legacy = inp.witness.is_empty();
        if legacy && unverified {
            if let Some((claimed, prov)) = values[n] {
                let _ = writeln!(
                    stderr,
                    "{}",
                    validate::legacy_unbound_warning(
                        n,
                        claimed,
                        prov == report::Provenance::OperatorAsserted,
                        out_total,
                        fee_sat,
                    )
                );
            }
        }
    }

    // Source scripts are available only from PSBT records. Dust can be
    // assessed for either input format, even when the fee is unknown.
    for warning in source_warnings
        .into_iter()
        .chain(validate::dust_warnings(&tx))
        .chain(validate::burn_warnings(&tx))
    {
        let _ = writeln!(stderr, "{warning}");
    }
    let status = if already_confirmed {
        Some(report::Status::AlreadyConfirmed)
    } else {
        (pending && !node_unanswered).then_some(report::Status::Pending)
    };
    if let Some(w) = status.and_then(|s| report::status_warning(s, &tx)) {
        let _ = writeln!(stderr, "{w}");
    }

    // §8.2b again, in its WARNING half: no minimum fee, but say the rate.
    let shown: Vec<Option<u64>> = values.iter().map(|v| v.map(|(s, _)| s)).collect();
    if let Some(w) = validate::low_fee_warning(&tx, &shown) {
        let _ = writeln!(stderr, "{w}");
    }
    // A fee that is most often a mistake, and a size that no node passes on: of no
    // use to someone whose transaction is in a block.
    if !already_confirmed {
        for w in validate::high_fee_warning(&tx, &shown)
            .into_iter()
            .chain(validate::size_warning(&tx))
        {
            let _ = writeln!(stderr, "{w}");
        }
    }

    // §8.4's negative subtraction: the lock height passed before this build's
    // reference, so there is no future date to estimate and saying "spendable
    // now" beats printing a past year.
    let mut lock = locktime::read(&tx);
    // The reference pair is mainnet's: ask the node which chain this is, for
    // the warning here and the season in the legend below.
    if matches!(lock.absolute, locktime::Lock::Height(_)) {
        lock.reference = locktime::Reference::of(readings.as_mut().map(node::Readings::chain));
    }
    if let Some(w) = lock.not_enforced_warning().filter(|_| !already_confirmed) {
        let _ = writeln!(stderr, "{w}");
    }
    if let Some(w) = lock.below_reference_warning() {
        let _ = writeln!(stderr, "{w}");
    }

    // §6a at ENCODE time. The recovery-time warning names a block explorer,
    // which is useless to someone standing at an uncut plate: their decision is
    // cut-now-or-check-first, and it is still open.
    if node::is_offline() {
        let _ = writeln!(
            stderr,
            "{}",
            blocks::encode_no_node_warning(!lock.relative.is_empty())
        );
    } else if node_unanswered {
        let _ = writeln!(stderr, "{}", blocks::encode_node_unanswered_warning());
    }
    if unknown_parent {
        let _ = writeln!(
            stderr,
            "{}",
            refusal::Warning::new(
                "input status UNKNOWN: without a synced transaction index the node could not find an input's parent.",
                "Check the parent and this transaction with a synced -txindex before engraving. Do not build a replacement transaction until you know whether this one has already confirmed.",
            )
        );
    }
    if signatures == node::Signatures::Right && !not_seen.is_empty() {
        let _ = writeln!(stderr, "{}", parents::coins_not_seen_warning(&not_seen));
    }
    if node::is_offline() {
        if let Some(w) = parents::depends_on_a_parent_warning(&parent_coins) {
            let _ = writeln!(stderr, "{w}");
        }
    }
    if index_not_synced {
        let _ = writeln!(stderr, "{}", blocks::encode_index_not_synced_warning());
    }
    // The last refusal: whatever else there is to say of the input is said first,
    // above all "do not build a replacement transaction".
    signatures_checked_guard(&signatures)?;
    if let node::Signatures::NotChecked(why) = &signatures {
        let mined = *why == node::NotChecked::Confirmed;
        let _ = writeln!(
            stderr,
            "{}",
            blocks::signatures_not_checked_warning(&signatures.line(), mined)
        );
    }

    if from_raw_hex {
        // §8.2e has TWO branches and only one was ever printed. The warning said
        // flatly that mt "cannot see any input's value and cannot check the fee"
        // -- in the same run where it had just fetched every value from the
        // chain and printed the fee. What degrades on a raw transaction is
        // narrow, and A NODE CLOSES MOST OF IT; saying otherwise while doing
        // otherwise trains the operator to skim the warning.
        // GATED ON WHERE THE VALUES CAME FROM, not on whether a fee could be
        // computed. `--input-value` also produces a fee, and this branch then
        // said "mt fetched each input's value, so the fee above is real" in the
        // same run that printed OPERATOR-ASSERTED twice.
        let all_proven = !values.is_empty()
            && values
                .iter()
                .all(|v| v.is_some_and(|(_, p)| p.is_verified()));
        // N11: a node that answered cannot be asked again; point at the PSBT.
        let remedy = if node.is_some() {
            "encode the signed PSBT instead if it carries them."
        } else {
            "re-run with a node reachable so mt can fetch them."
        };
        let body: String = if all_proven {
            "A raw transaction carries its inputs' OUTPOINTS but not their VALUES, \
             so mt cannot compute the fee from it alone.\n\
             \n\
             mt took each input's value from the node or from --parent instead, so the fee above is real. What \
             is still missing is everything a PSBT carries ABOUT the signing: \
             derivation paths, and the wallet's own record of what it meant to \
             spend. (§8.2e)"
                .to_owned()
        } else if !values.is_empty()
            && values.iter().all(Option::is_some)
            && sats
                .iter()
                .try_fold(0u64, |total, v| total.checked_add((*v)?))
                .is_some()
        {
            "THE FEE IS CLAIMED. It depends on input values you supplied. Check them against the parent transactions before relying on the fee. (§8.2e)".to_owned()
        } else {
            format!(
                "A raw transaction carries its inputs' OUTPOINTS but not their VALUES, \
                 so mt cannot compute the fee from it alone.\n\
                 \n\
                 THE FEE IS UNKNOWN. mt cannot tell you whether it is 0.0001 BTC or \
                 9 BTC. Supply the values with --input-value <index>:<amount>, or \
                 {remedy} (§8.2e)"
            )
        };
        let _ = writeln!(
            stderr,
            "{}",
            refusal::Warning::new("this is a RAW TRANSACTION, not a PSBT.", body)
        );
    }

    // WHICH ARTIFACT THIS RUN PRODUCED. The strings are built either way --
    // the pipeline is one pipeline -- but what reaches stdout is what the
    // operator will hold, and every block below that names a string, a
    // correction budget, a plate number or a way to check the engraving is
    // making a claim about THAT. See `blocks::Form`.
    let form = if args.qr {
        blocks::Form::RawRecord
    } else {
        blocks::Form::Strings
    };

    // stderr: everything the operator must see, before the artifact.
    let _ = writeln!(stderr, "{}", blocks::bearer_warning());
    // A transaction that is in a block has spent its coins itself.
    if !already_confirmed {
        let _ = writeln!(stderr, "{}", blocks::coins_warning(&tx));
    }
    // What is PRINTED, plate by plate: `--elide-prefix` drops `ELIDED_DROP`
    // characters from strings 2..n (the same constant `render` uses).
    let lengths: Vec<usize> = strings
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let n = s.chars().count();
            if args.elide_prefix && i > 0 {
                n.saturating_sub(ELIDED_DROP)
            } else {
                n
            }
        })
        .collect();
    // BCH corrects CHARACTERS IN AN mt1 STRING. A raw record is engraved as a
    // QR symbol, which carries its own Reed-Solomon and none of this budget, so
    // "mt corrects up to 4 wrong characters per string" is a promise about an
    // artifact that is not on the plate.
    if form == blocks::Form::Strings {
        let _ = writeln!(stderr, "{}", blocks::correction_coverage(&lengths));
    }
    let _ = writeln!(stderr, "{}", blocks::verify_the_steel(form));

    if !args.quiet {
        // encode CALLS the report; it does not compose its own. If it did, the
        // operator's pre-engraving view and the 2040 recoverer's view would be
        // two implementations of the same thing, free to disagree — and this
        // artifact has produced that defect twice already.
        let claimed: Vec<(u32, u64, report::Provenance)> = values
            .iter()
            .enumerate()
            .filter_map(|(n, v)| v.map(|(s, p)| (n as u32, s, p)))
            .collect();
        let r = report::Report::build_with_readings(&tx, &txid, readings.as_mut(), &claimed);
        let _ = write!(stderr, "{}", r.render());
        if signatures == node::Signatures::Right {
            let _ = writeln!(stderr, "{}", signatures.line());
        }

        // ...and APPENDS its two rows below STATUS. Anything encode needed to
        // CHANGE about a row would be a defect in the row, fixable in one place.
        //
        // CUT and PREFIX describe the SET OF STRINGS. On the raw form there is
        // no set: one record goes to one QR job, and "all 6 strings begin
        // mt1p64chqq9" beside it names an artifact the operator does not have.
        if form == blocks::Form::Strings {
            let prefix = pipeline::invariant_prefix(&strings[0]).unwrap_or_default();
            let total: usize = lengths.iter().sum();
            let _ = writeln!(
                stderr,
                "CUT       {} strings, {total} characters",
                strings.len()
            );
            let _ = writeln!(
                stderr,
                "PREFIX    all {} strings begin mt1{prefix}",
                strings.len()
            );
        } else {
            // What was produced, in the same column as CUT. Its LENGTH and
            // nothing more: whether a record fits an NFC tag is a separate
            // ruling the operator has not made (F-246), and a bare number
            // must not be mistaken for that verdict.
            let _ = writeln!(
                stderr,
                "RECORD    one tx: record, {} characters — for QR plates",
                3 + tx_bytes.len() * 2
            );
            let _ = writeln!(
                stderr,
                "          the device chooses the plate layout; mt does not"
            );
        }
        let _ = writeln!(stderr);

        // §0a / §5: the five suggested legend fields, each shown by
        // `validate::shown_label` (§8.2f, L1 review r3 I-1).
        let from = args
            .from
            .as_deref()
            .map(|v| validate::shown_label("--from", v));
        let to = args.to.as_deref().map(|v| validate::shown_label("--to", v));
        let to_label = args
            .to_label
            .as_deref()
            .map(|v| validate::shown_label("--to-label", v));
        let _ = write!(
            stderr,
            "{}",
            blocks::legend(
                &tx,
                &lock,
                from.as_deref(),
                to.as_deref(),
                to_label.as_deref(),
                strings.len(),
                form,
            )
        );
        let _ = writeln!(stderr);
    }

    // THE ARTIFACT, rendered once. Both destinations get the SAME bytes: a
    // `--out` file that differed from what the pipeline receives would put the
    // operator engraving from one artifact while a downstream tool checked
    // another.
    let rendered = if args.qr {
        vec![encode_tx_record(&tx_bytes)]
    } else {
        // encode prints the whole set in chunk order: line i is chunk i.
        let elide: Vec<bool> = (0..strings.len())
            .map(|i| args.elide_prefix && i > 0)
            .collect();
        render(&strings, &elide, args.group_size, &args.separator)
    };
    let mut body = String::new();
    for line in &rendered {
        body.push_str(line);
        body.push('\n');
    }

    // §6b — WHERE THE BYTES ARE GOING, classified by the shared crate.
    //
    // `channel::destination` is a pure function of two facts and decides
    // nothing about whether the destination is acceptable; that is each
    // binary's, and mt's differs from me's at exactly one arm:
    //
    //   Terminal  me REFUSES (F-253). **mt does not**, and P1 does not change
    //             that -- giving mt a terminal refusal is a RULING, and this
    //             phase does not make it. mt has a terminal-aware WARNING
    //             instead (`welcome_if_tty`), and the strings scroll past with
    //             no file to destroy.
    //   Stream    a pipe or a redirect: §8.2h applies, because `>` obeys the
    //             umask and mt did not choose the mode.
    //   File      mt created the file itself, owner-only, so there is no mode
    //             it did not choose and §8.2h has nothing to say.
    let destination = mnemonic_io_lib::channel::destination(
        args.out.is_some(),
        std::io::IsTerminal::is_terminal(&std::io::stdout()),
    );

    match (destination, args.out.as_deref()) {
        (mnemonic_io_lib::Destination::File, Some(path)) => {
            write_out_file(path, &body, form, blocks::Writer::Encode);
        }
        // `destination` returns File exactly when `--out` was given, so the
        // (File, None) pair cannot be constructed. It is folded in here rather
        // than panicking: a run that has passed every check must not die at the
        // last step over a case that cannot happen.
        (mnemonic_io_lib::Destination::Stream, _) | (mnemonic_io_lib::Destination::File, None) => {
            // §8.2h. Placed before a single byte of stdout is written, because a
            // refusal must leave no artifact, and before the warning, which says
            // that the strings left.
            validate::world_readable_stdout_guard(args.allow_world_readable, form, "encode")?;

            // §8.2g's other half: mt warns about the INPUT file's permissions
            // and then writes the strings to an output file it never mentions
            // again. The guard above is about who can READ the file, this is about
            // how long it LASTS (a 0600 file still outlives the session).
            let _ = writeln!(
                stderr,
                "{}",
                blocks::redirected_output_warning(form, None, blocks::Writer::Encode)
            );
            emit(&body);
        }
        (mnemonic_io_lib::Destination::Terminal, _) => emit(&body),
    }
    Ok(())
}

/// `--out`: the artifact into a file mt creates itself (`encode` and
/// `repair`, §6b).
///
/// `write_private`, never `std::fs::write` (F-244). It writes a temp file
/// beside the target at 0600 and renames it over the name (io-lib 0.1.3), so a
/// failed write leaves an existing file's bytes as they were and creates
/// nothing at a new name. It OVERWRITES (operator ruling 2026-08-26).
///
/// W3: the path is looked at BEFORE the write, and again after a failure, so
/// the line says what is on disk only when that is true.
fn write_out_file(path: &std::path::Path, body: &str, form: blocks::Form, writer: blocks::Writer) {
    let surface = match writer {
        blocks::Writer::Encode => "mt encode",
        blocks::Writer::Repair => crate::repair::MT_REPAIR,
    };
    if let Err(text) = write_out_file_to(path, body, form, writer, surface, &mut std::io::stderr())
    {
        out::failed_text(text);
    }
}

/// `write_out_file` on the given stderr. A failed write returns the text that
/// follows `mt: cannot write the output: `, for the caller to record.
///
/// A dense `--out` value (`validate::dense_name`) is named by position in
/// both the warning and the failure text, and a failure first prints the
/// purge recipe for `surface` (`mt encode`, or the caller's self-name), so the
/// failure line stays last.
pub fn write_out_file_to(
    path: &std::path::Path,
    body: &str,
    form: blocks::Form,
    writer: blocks::Writer,
    surface: &str,
    stderr: &mut dyn Write,
) -> Result<(), String> {
    let before = TargetState::look(path);
    // A standard-stream name is written through, never replaced (D11).
    let is_stream = crate::stdio_contract::stdio_alias_of(path).is_some();
    match mnemonic_io_lib::write::write_private(path, body.as_bytes()) {
        // W2: the warning names the file, so it is printed only now that the
        // write has returned Ok.
        Ok(()) => {
            // §6j J8 (FIX_stdio_contract D11-D13): an existing regular file
            // was replaced. The line comes right after the write, above the
            // `went into` warning.
            if matches!(before, TargetState::Regular(_)) && !is_stream {
                let prog = surface.split_whitespace().next().unwrap_or("mt");
                let name = if validate::dense_value(&path.to_string_lossy()) {
                    validate::shown_path("--out", path)
                } else {
                    crate::stdio_contract::shell_word(path)
                        .unwrap_or_else(|| "the --out file".to_string())
                };
                let _ = writeln!(stderr, "{prog}: replaced {name}");
            }
            let _ = writeln!(
                stderr,
                "{}",
                blocks::redirected_output_warning(form, Some(path), writer)
            );
            Ok(())
        }
        Err(e) => {
            // §6j J9: the file is named by its flag, never by its path.
            let p = "the --out file";
            if !crate::refusal::argv_warned() && validate::dense_value(&path.to_string_lossy()) {
                let mut note = String::new();
                for line in crate::refusal::wrap(crate::refusal::PURGE_LEAD, 68) {
                    note.push_str(&format!("  {line}\n"));
                }
                note.push('\n');
                for line in crate::refusal::purge_block(surface).lines() {
                    note.push_str(&format!("  {line}\n"));
                }
                let _ = writeln!(stderr, "{note}");
            }
            let state = match (&before, TargetState::look(path)) {
                (TargetState::Regular(a), TargetState::Regular(b)) if *a == b => {
                    ". The --out file is unchanged.".to_string()
                }
                (TargetState::Absent, TargetState::Absent) => ". Nothing was written.".to_string(),
                _ => String::new(),
            };
            Err(format!("{p}: {e}{state}"))
        }
    }
}

/// What `--out` named before (and again after) a write (W3). A regular file
/// keeps (dev, ino, len, mtime); `NotFound` (a dangling symlink too) is absent;
/// anything else is other.
#[derive(Debug)]
enum TargetState {
    Regular(RegularKey),
    Absent,
    Other,
}

#[derive(Debug, PartialEq, Eq)]
struct RegularKey {
    dev_ino: (u64, u64),
    len: u64,
    mtime: Option<std::time::SystemTime>,
}

impl TargetState {
    fn look(path: &std::path::Path) -> TargetState {
        match std::fs::metadata(path) {
            Ok(md) if md.is_file() => {
                #[cfg(unix)]
                let dev_ino = {
                    use std::os::unix::fs::MetadataExt;
                    (md.dev(), md.ino())
                };
                #[cfg(not(unix))]
                let dev_ino = (0, 0);
                TargetState::Regular(RegularKey {
                    dev_ino,
                    len: md.len(),
                    mtime: md.modified().ok(),
                })
            }
            Ok(_) => TargetState::Other,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => TargetState::Absent,
            Err(_) => TargetState::Other,
        }
    }
}

/// stdout: the strings, lowercase, and nothing else — or, with `--qr`, the one
/// `tx:` record instead.
fn emit(body: &str) {
    out::stdout_write(body);
}

/// The `tx:` record: the reserved prefix and the transaction's canonical
/// serialization in lowercase hex. **Concatenation, and nothing else.**
///
/// This is `me`'s `sysw::record::encode_tx` (`crates/me-cli/src/sysw/record.rs`)
/// re-stated in three lines rather than shared, because the two repos do not
/// depend on each other; `tests/tx_record.rs` pins the result against the
/// prefix and the vector's own bytes so the two cannot drift silently.
///
/// **There is no frame.** A parallel implementation put a magic, a version, a
/// form byte, a carried txid, a wtxid and a flags word in front of the body;
/// that format is retired. The txid is derived from these bytes by anyone
/// holding them, and the wtxid was superseded by the signature predicate, so a
/// frame would carry nothing that is not already here.
fn encode_tx_record(tx_bytes: &[u8]) -> String {
    use core::fmt::Write as _;
    let mut s = String::with_capacity(3 + tx_bytes.len() * 2);
    s.push_str("tx:");
    for b in tx_bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}

/// Characters `--elide-prefix` drops from strings 2..n: `mt1` plus the 8-symbol
/// invariant prefix. One definition, shared by `render` and the printed counts.
const ELIDED_DROP: usize = "mt1".len() + mt_codec::consts::INVARIANT_PREFIX_SYMBOLS;

/// Apply `--elide-prefix` and `--group-size` to what goes on stdout. ONE
/// renderer for `encode` and `repair`, so a re-cut plate matches the drawer.
/// `elide[i]` says whether line `i` drops its prefix: `encode` elides every
/// line after the first, `repair` every chunk but chunk 1 (decision 1f).
pub fn render(
    strings: &[String],
    elide: &[bool],
    group_size: Option<usize>,
    separator: &str,
) -> Vec<String> {
    let drop = ELIDED_DROP;
    strings
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let base = if elide.get(i).copied().unwrap_or(false) {
                s[drop..].to_string()
            } else {
                s.clone()
            };
            match group_size {
                Some(n) if n > 0 => base
                    .chars()
                    .collect::<Vec<_>>()
                    .chunks(n)
                    .map(|c| c.iter().collect::<String>())
                    .collect::<Vec<_>>()
                    .join(separator),
                _ => base,
            }
        })
        .collect()
}

/// The txid in its display form, from the raw transaction bytes.
///
/// **Not** the double-SHA-256 of these bytes — that is the *wtxid* for any
/// segwit transaction. The txid hashes the same transaction with marker, flag
/// and witnesses stripped, which `bitcoin`'s `compute_txid` does.
fn txid_display(bytes: &[u8], verb: &str, subject: Subject) -> Result<String, Refusal> {
    let (tx, used) = tx_partial(bytes, verb, subject)?;
    end_guard(subject, bytes.len(), used, verb)?;
    Ok(tx.compute_txid().to_string())
}

/// The transaction at the FRONT of `bytes`, and the bytes it used.
/// No end check: the caller decides when bytes left over are refused.
fn tx_partial(
    bytes: &[u8],
    verb: &str,
    subject: Subject,
) -> Result<(bitcoin::Transaction, usize), Refusal> {
    let (tx, used) = bitcoin::consensus::encode::deserialize_partial::<bitcoin::Transaction>(bytes)
        .map_err(|e| {
            // The file given to `verify --transaction`. The strings have already
            // passed every check here, so the fault is the file's, not a plate's.
            if matches!(subject, Subject::Input) {
                return Refusal::new(
                    Exit::INVALID,
                    verb,
                    "§1.1",
                    "the supplied transaction does not parse",
                    "The --transaction input is valid hex but is not a whole \
                         transaction. It may be cut short, or be a transaction \
                         ID (64 hex characters) instead of the transaction. This says \
                         nothing against the strings.",
                )
                .with_remedy(
                    "Give the signed transaction that was engraved, as raw hex or as a \
                     finalized PSBT. Without --transaction, mt verify checks the strings \
                     on their own.",
                );
            }
            Refusal::new(
                Exit::INVALID,
                verb,
                "§8.2e",
                "input is not a decodable Bitcoin transaction",
                format!(
                    "The bytes are valid hex but do not parse as a transaction: {e}. \
                 mt reads an ALREADY-SIGNED transaction; it does not build one."
                ),
            )
            .with_remedy(if verb == "encode" {
                "Check this is the output of `finalizepsbt`, not a template."
            } else {
                // On the RECOVERY path there is no PSBT to re-finalize: the operator
                // is holding steel. Encode-path advice sends them to look for a file
                // that has not existed for years.
                "Every checksum held, so this is not miscut steel — the strings are \
             more likely from two different engravings mixed together. Check that \
             every plate carries the same 8 characters after `mt1`."
            })
        })?;
    Ok((tx, used))
}

/// A PSBT input's value from its own UTXO records, with the provenance its
/// record earns. The one mapping `encode` and `inspect` share, so the two
/// cannot drift.
fn psbt_record_value(psbt: &bitcoin::Psbt, n: usize) -> Option<(u64, report::Provenance)> {
    validate::psbt_input_value(psbt, n).map(|(v, src)| {
        (
            v,
            match src {
                validate::ValueSource::TxidBound => report::Provenance::TxidBound,
                validate::ValueSource::PsbtClaimed => report::Provenance::PsbtClaimed,
            },
        )
    })
}

/// `input 0, 1`: indexes joined by `, `, as §8.1's refusal writes them.
fn index_list(v: &[usize]) -> String {
    v.iter()
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// How `inspect` says a [`validate::PsbtFinding`]: the stderr text (ends in a
/// newline) and the JSON `warnings` entry.
fn finding_texts(f: &validate::PsbtFinding) -> (String, String) {
    use validate::PsbtFinding as F;
    match f {
        F::NotFinalized {
            unfinalized,
            total,
            provisional,
        } => {
            let list = index_list(unfinalized);
            let base = format!(
                "this PSBT is not finalized ({} of {total} inputs: input {list})",
                unfinalized.len()
            );
            if provisional.is_empty() {
                let w = refusal::Warning::new(
                    format!("{base}."),
                    "Every unsigned input is native SegWit or Taproot, whose signatures are \
                     not part of the txid, so TX is the txid the signed transaction will \
                     have. mt encode refuses a PSBT that is not finalized; finalize it and \
                     keep the PSBT form, which carries the input values. With the PSBT in \
                     tx.psbt, as base64 on one line, this answers with it in the `psbt` \
                     field:\n\nawk '1;END{print \"false\"}' tx.psbt | bitcoin-cli -stdin \
                     finalizepsbt",
                );
                (w.to_string(), w.headline)
            } else {
                let w = refusal::Warning::new(
                    format!("{base}, so TX is PROVISIONAL."),
                    format!(
                        "These unsigned inputs are not native SegWit or Taproot, or carry no \
                         UTXO record that shows they are: input {}. Signing puts their \
                         signatures in their scriptSigs, which are part of the txid, so the \
                         signed transaction will have a different txid from the one shown, and \
                         no explorer or node knows the one shown. The outputs, fee, locktime and \
                         inputs above do not change when it is signed. mt encode refuses a PSBT \
                         that is not finalized; finalize it and keep the PSBT form, which \
                         carries the input values. With the PSBT in tx.psbt, as base64 on one \
                         line, this answers with it in the `psbt` field:\n\nawk \
                         '1;END{{print \"false\"}}' tx.psbt | bitcoin-cli -stdin finalizepsbt",
                        index_list(provisional)
                    ),
                );
                (w.to_string(), w.headline)
            }
        }
        F::Mismatch {
            n,
            got,
            want,
            vout,
            amount,
        } => {
            let says = match amount {
                Some(a) => format!("  The PSBT says input {n} holds {}.\n", fmt_btc(*a)),
                None => String::new(),
            };
            let text = format!(
                "WARNING: input {n}'s non_witness_utxo is NOT the transaction it spends,\n\
                 \x20        so its amount and the fee are UNVERIFIED.\n\
                 \n\
                 {says}\
                 \x20 Its record of the spent transaction hashes to\n\
                 \x20   {got}\n\
                 \x20 but input {n} spends output {vout} of\n\
                 \x20   {want}\n\
                 \x20 A buggy wallet writes this, and so does a HIDDEN-FEE ATTACK.\n\
                 \n\
                 \x20 IF INPUT {n} REALLY HOLDS MORE THAN THE PSBT SAYS, EVERY SATOSHI OF\n\
                 \x20 THE DIFFERENCE GOES TO A MINER AS FEE AND IS LOST. A signer that\n\
                 \x20 trusts this record shows you the wrong fee.\n\
                 \n\
                 \x20 Check input {n} before you sign or broadcast, either way:\n\
                 \x20   - let mt reach a bitcoind: it asks for the value with gettxout\n\
                 \x20     and shows it in INPUTS as `from node`, or\n\
                 \x20   - on a machine with a node, run\n\
                 \x20       bitcoin-cli gettxout {want} {vout}\n\
                 \x20     and compare its \"value\" with the amount your signer shows.\n\
                 \n\
                 \x20 mt encode refuses this PSBT: re-export it from the wallet that built it.\n"
            );
            let json = format!(
                "input {n}'s non_witness_utxo is NOT the transaction it spends, so its amount \
                 and the fee are UNVERIFIED. Check it before you sign or broadcast: \
                 bitcoin-cli gettxout {want} {vout}"
            );
            (text, json)
        }
        F::NoOutput {
            n,
            want,
            vout,
            outputs,
        } => {
            let w = refusal::Warning::new(
                format!(
                    "input {n} spends output {vout} of {want}, which has {outputs} output(s): \
                     that output does not exist."
                ),
                format!(
                    "The PSBT's non_witness_utxo for input {n} is the transaction it spends \
                     (its hash matches), and that transaction has no output {vout}, so this \
                     transaction can never be valid. mt encode refuses this PSBT: re-export \
                     it from the wallet that built it."
                ),
            );
            (w.to_string(), w.headline)
        }
    }
}

/// Read the strings an operator typed back, from a file or stdin.
fn read_input(
    path: &Option<std::path::PathBuf>,
    argv_material: Option<Vec<u8>>,
    stdin_dash: bool,
    verb: &str,
) -> Result<String, Refusal> {
    let bytes = read_input_bytes(path, argv_material, stdin_dash, verb)?;
    input_text(bytes, verb)
}

/// The byte reader: file / argv material / stdin, the argv-unused warning,
/// `txid_paste_guard` and `secret_guard`. `inspect` routes on these bytes
/// before any text is made from them (I5).
fn read_input_bytes(
    path: &Option<std::path::PathBuf>,
    argv_material: Option<Vec<u8>>,
    stdin_dash: bool,
    verb: &str,
) -> Result<Vec<u8>, Refusal> {
    // §6j J3 (FIX_stdio_contract D5): the strings come from stdin when there is
    // no `--in` file and either no argument material or a `-`. At a terminal,
    // one stderr line says what is read. Here and not in `read_input_bytes_from`,
    // which `repair::run` calls too (D6: `repair` gets no hint).
    if path.is_none() && (argv_material.is_none() || stdin_dash) {
        let what = if verb == "inspect" {
            "the mt1 strings, one per line, or a transaction"
        } else {
            "the mt1 strings, one per line,"
        };
        crate::stdio_contract::stdin_hint(what, "--in");
    }
    read_input_bytes_from(
        path,
        argv_material,
        stdin_dash,
        verb,
        &mut std::io::stdin(),
        &mut std::io::stderr(),
    )
}

/// `read_input_bytes` on the given streams (`repair::run` passes its own).
pub fn read_input_bytes_from(
    path: &Option<std::path::PathBuf>,
    argv_material: Option<Vec<u8>>,
    stdin_dash: bool,
    verb: &str,
    stdin: &mut dyn Read,
    _stderr: &mut dyn Write,
) -> Result<Vec<u8>, Refusal> {
    let plain = |b: Vec<u8>| {
        input::utf16_guard(&b, verb, &format!("mt {verb}")).map(|()| input::without_mark(b))
    };
    let read_file = |p: &std::path::PathBuf| -> Result<Vec<u8>, Refusal> {
        std::fs::read(p)
            .map_err(|e| {
                Refusal::new(
                    Exit::IO,
                    verb,
                    "§1.1e",
                    // §6j J9 (FIX_stdio_contract D16): named by its flag, never by its path.
                    "cannot read the --in file",
                    format!("The file could not be opened: {e}."),
                )
                .with_purge_if(validate::dense_value(&p.to_string_lossy()))
            })
            .and_then(plain)
    };
    let bytes = match (path, argv_material) {
        // `--in` with argv material: ONE set (§3 item 3), the file's lines
        // first, then the argument lines. No precedence, no warning of loss.
        (Some(p), Some(material)) => {
            let mut b = read_file(p)?;
            if !b.is_empty() && !b.ends_with(b"\n") {
                b.push(b'\n');
            }
            b.extend_from_slice(&material);
            b
        }
        (Some(p), None) => read_file(p)?,
        // §6d: the admitted material arrives here, by the `--in` path, rather
        // than going back to clap as a positional.
        // With `-` typed beside it (and no `--in`) standard input is read to
        // the end and its lines follow the argument lines; with `-` omitted
        // stdin is not read.
        (None, Some(mut material)) if stdin_dash => {
            let mut buf = Vec::new();
            stdin.read_to_end(&mut buf).map_err(|e| {
                Refusal::new(Exit::IO, verb, "§1.1e", "cannot read stdin", format!("{e}"))
            })?;
            if !material.is_empty() && !material.ends_with(b"\n") && !buf.is_empty() {
                material.push(b'\n');
            }
            material.extend_from_slice(&plain(buf)?);
            material
        }
        (None, Some(material)) => material,
        (None, None) => {
            let mut buf = Vec::new();
            stdin.read_to_end(&mut buf).map_err(|e| {
                Refusal::new(Exit::IO, verb, "§1.1e", "cannot read stdin", format!("{e}"))
            })?;
            plain(buf)?
        }
    };
    // A pasted TXID reaches the reading verbs as easily as `encode` -- more
    // easily, since `inspect` is the verb a recoverer is pointed at and a txid
    // is what an explorer shows them.
    txid_paste_guard(&bytes, verb)?;

    // §8.9 binds the READING verbs too, and this is where it has to sit: an
    // operator who reaches for the wrong tool pastes ms1 into `mt decode`, and
    // every refusal below this point quotes what it saw.
    validate::strings_secret_guard(&bytes, verb)?;
    Ok(bytes)
}

/// Exit-code spec R6 (decision 5): a verb that USED a BCH-corrected chunk
/// says so in its code (REPAIRED, 16), not only on stderr: the plate is
/// damaged. The set's content id (`content_id_guard`) re-derives from the
/// corrected transaction's wtxid, so a successful verb has confirmed every
/// byte, the signatures included, but for a chance of 1 in a million. A refusal after this point
/// keeps the bit (R1), because the margin report still names the corrections.
/// REPAIRED (16) when a chunk mt used was corrected (decision 5), and also
/// when mt left out a damaged copy of a chunk it holds clean: `set_notices`
/// tells the operator to re-cut that plate, and 16 is set whenever mt says to
/// re-engrave one (ruling 2026-11-26, exit-code spec §2b item 2). A clean
/// duplicate (0 corrections) is §1.8's advice followed and sets nothing.
fn note_corrections(set: &mt_codec::string_layer::pipeline::DecodedSet) {
    if set.chunks.iter().any(|c| c.corrected > 0)
        || set.duplicates.iter().any(|d| d.discarded_corrections > 0)
    {
        out::note(Exit::REPAIRED);
    }
}

/// A plate whose coin another transaction spent is a check that said no (1), as it is
/// for `encode`. The report is printed all the same.
fn note_dead(status: report::Status) {
    if status == report::Status::Dead {
        out::note(Exit::NO);
    }
}

/// A duplicate's `--json` warning (§10.10b). A damaged discarded copy is the
/// one plate mt says to re-cut, so its entry says so: it is why the run is 16.
fn duplicate_warning(d: &mt_codec::string_layer::pipeline::Duplicate) -> String {
    let mut w = format!(
        "chunk {} was present twice; kept the copy needing {} corrections",
        d.index + 1,
        d.kept_corrections
    );
    if d.discarded_corrections > 0 {
        use core::fmt::Write as _;
        let _ = write!(
            w,
            "; the discarded copy needed {}: re-cut it",
            d.discarded_corrections
        );
    }
    w
}

/// §8.2g for the reading verbs: the transaction they read is as bearer as `encode`'s.
/// Nothing is said of a stdin that is not read.
fn read_mode_warning(args: &ReadArgs, has_material: bool) -> Option<refusal::Warning> {
    if args.r#in.is_none() && has_material && args.stdin_dash.is_empty() {
        return None;
    }
    validate::file_mode_warning(args.r#in.as_deref(), "--in")
}

/// The UTF-8 step of `read_input`.
pub fn input_text(bytes: Vec<u8>, verb: &str) -> Result<String, Refusal> {
    String::from_utf8(bytes).map_err(|_| {
        Refusal::new(
            Exit::INVALID,
            verb,
            "§1.1e",
            "input is not text",
            "mt1 strings are bech32 characters. This input is not valid UTF-8, so \
             it cannot be a set of strings typed back from steel.",
        )
    })
}

/// The JSON form of `margin_report`'s entries (spec §10.10b): one line per
/// repaired chunk, most corrections first, ties in set order.
fn correction_warnings(chunks: &[mt_codec::DecodedChunk]) -> Vec<String> {
    let mut repaired: Vec<&mt_codec::DecodedChunk> =
        chunks.iter().filter(|c| c.corrected > 0).collect();
    repaired.sort_by(|a, b| b.corrected.cmp(&a.corrected));
    repaired
        .iter()
        .map(|c| {
            format!(
                "chunk {} needed {} of 4 corrections{}",
                c.header.index + 1,
                c.corrected,
                if c.corrected >= 4 {
                    "; NO MARGIN LEFT"
                } else {
                    ""
                }
            )
        })
        .collect()
}

/// The margin report §1.1 requires: not just a verdict, but how much of the
/// correction budget each chunk spent — and WHERE.
///
/// A chunk repaired four times passes while sitting **one scratch from
/// unrecoverable**, with zero redundancy behind it. A verdict that hides that
/// tells the operator the opposite of what they need.
pub fn margin_report(
    chunks: &[mt_codec::DecodedChunk],
    read: &read_strings::ReadStrings,
    out: &mut impl Write,
) {
    const T: usize = 4;
    let mut repaired: Vec<&mt_codec::DecodedChunk> =
        chunks.iter().filter(|c| c.corrected > 0).collect();
    if repaired.is_empty() {
        return;
    }
    // Descending: the nearest-to-limit chunk is the one to act on, and under a
    // failed re-derivation it is also the likeliest mis-correction.
    repaired.sort_by(|a, b| b.corrected.cmp(&a.corrected));

    let _ = writeln!(
        out,
        "\nCORRECTION APPLIED. {} chunk{} needed repair:",
        repaired.len(),
        if repaired.len() == 1 { "" } else { "s" }
    );
    for c in &repaired {
        // 1-based for humans; `index` is a wire field and appears in no message.
        let margin = if c.corrected >= T {
            "   <-- NO MARGIN LEFT"
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "  chunk {:>3}   {} of {T} symbols{margin}",
            c.header.index + 1,
            c.corrected
        );
        // WHAT was repaired away, not only WHERE. A bare position tells the
        // operator to go and look; a before-and-after tells them what to look
        // for — and it is the only way to distinguish a MIS-CUT plate from a
        // MIS-READ one. If the steel really says the corrected character, the
        // plate is fine and the typist slipped.
        let elided = chunk_is_elided(c, read);
        for (n, &p) in c.corrected_positions.iter().enumerate() {
            let was = c.corrected_from.get(n).copied().map_or('?', symbol_char);
            let now = c.corrected_to.get(n).copied().map_or('?', symbol_char);
            // data-part offset -> 1-based whole-string position; on an elided
            // plate, the plate position. A symbol inside the restored prefix is
            // inherited from the full plate: it prints no row here (E1).
            let pos = if !elided {
                p + 1 + 3
            } else if p < mt_codec::consts::INVARIANT_PREFIX_SYMBOLS {
                continue;
            } else {
                p + 1 + 3 - ELIDED_DROP
            };
            let _ = writeln!(
                out,
                "              pos {pos:>3}   read {was}, corrected to {now}"
            );
        }
    }
    // The inherited prefix symbol(s) of an unreadable full plate: named once,
    // under the string they were restored from (E1 (c), Brian #23 Q3).
    if let Some(place) = read.prefix_fallback {
        // A readable peer can supply the corrected prefix but lose a
        // duplicate tie to an earlier, retried plate. Preserve that evidence
        // without changing the selected chunk's cost or position rows.
        let inherited = read
            .strings
            .iter()
            .zip(&read.elided)
            .find_map(|(s, &elided)| {
                if !elided {
                    return None;
                }
                let c = pipeline::decode_chunk(s, None).ok()?;
                (c.invariant_prefix == repaired[0].invariant_prefix
                    && c.corrected_positions
                        .iter()
                        .any(|&p| p < mt_codec::consts::INVARIANT_PREFIX_SYMBOLS))
                .then_some(c)
            });
        if let Some(c) = inherited {
            let _ = writeln!(
                out,
                "  string {place} of the input   its prefix was restored onto the elided strings"
            );
            for (n, &p) in c.corrected_positions.iter().enumerate() {
                if p >= mt_codec::consts::INVARIANT_PREFIX_SYMBOLS {
                    continue;
                }
                let was = c.corrected_from.get(n).copied().map_or('?', symbol_char);
                let now = c.corrected_to.get(n).copied().map_or('?', symbol_char);
                let _ = writeln!(
                    out,
                    "              pos {:>3}   read {was}, corrected to {now}",
                    p + 1 + 3
                );
            }
        }
    }
    if let Some(worst) = repaired.first() {
        if worst.corrected >= T {
            if chunk_is_elided(worst, read)
                && worst
                    .corrected_positions
                    .iter()
                    .any(|&p| p < mt_codec::consts::INVARIANT_PREFIX_SYMBOLS)
            {
                let _ = writeln!(
                    out,
                    "\n  Chunk {} is at its correction limit. Its repair count includes a\n  restored prefix: check the full plate's prefix and this plate\n  separately.",
                    worst.header.index + 1
                );
            } else {
                let _ = writeln!(
                    out,
                    "\n  Chunk {} is at its correction limit. One more damaged symbol in\n  \
                 that string and this transaction is unrecoverable.\n  \
                 FIRST read every string marked NO MARGIN LEFT from the steel again,\n  \
                 every character, and run this once more. When 5 or more characters are\n  \
                 wrong, the correction can end at a WRONG string (about 1 time in 7,500).\n  \
                 A complete set with such a string is refused, all but 1 time in a\n  \
                 million. If the steel itself is wrong there: Re-cut it.\n  \
                 KEEP the old plate until this transaction has confirmed.",
                    worst.header.index + 1
                );
            }
        }
    }
    let _ = writeln!(out);
}

/// Was this chunk read from an elided line (one that did not begin `mt1`)?
fn chunk_is_elided(c: &mt_codec::DecodedChunk, read: &read_strings::ReadStrings) -> bool {
    read.elided
        .get(c.input_position.wrapping_sub(1))
        .copied()
        .unwrap_or(false)
}

/// A bech32 symbol value as the character an operator sees on steel.
fn symbol_char(v: u8) -> char {
    const ALPHABET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    ALPHABET
        .get(v as usize)
        .map_or('?', |&b| b.to_ascii_uppercase() as char)
}

/// What a set carried besides its bytes: duplicates resolved, strings that
/// could not be read at all.
///
/// **Both are silent successes if nobody prints them**, and both name a piece of
/// steel the operator should act on. A duplicate that `mt` quietly resolved
/// still means one of the two plates is closer to unrecoverable than the other,
/// and an unreadable string means a plate is already scrap while the set as a
/// whole is fine.
/// The `(position, typed, read-as)` rows to print, in input order (rule E1).
///
/// A note on an elided line prints the plate position (whole-string position
/// minus `ELIDED_DROP`); inside the restored prefix (whole-string position
/// `<= ELIDED_DROP`) no plate position is ever computed: the note is inherited
/// from the full plate and prints once, at its whole-string position.
fn printed_notes(read: &read_strings::ReadStrings) -> Vec<(usize, char, char)> {
    let mut out: Vec<(usize, char, char)> = Vec::new();
    for n in &read.notes {
        if !read
            .elided
            .get(n.line.wrapping_sub(1))
            .copied()
            .unwrap_or(false)
        {
            // A full line keeps its whole-string position.
            out.push((n.position, n.from, n.to));
        } else if n.position <= ELIDED_DROP {
            // Inside the restored prefix: inherited from the one full plate, so
            // it prints once, at its whole-string position there.
            let row = (n.position, n.from, n.to);
            if !out.contains(&row) {
                out.push(row);
            }
        } else {
            out.push((n.position - ELIDED_DROP, n.from, n.to));
        }
    }
    out
}

/// What `mt` replaced before the codec ever saw the strings.
///
/// **Separate from the margin report, deliberately.** BCH repairs DAMAGE and
/// spends one of four repairs doing it; this replaces a character that CANNOT
/// OCCUR in a valid string, and costs nothing. Folding them together made the
/// margin report say `read 6` about a plate where the operator typed `b`.
pub fn transliteration_notices(read: &read_strings::ReadStrings, out: &mut impl Write) {
    let notes = printed_notes(read);
    if notes.is_empty() {
        return;
    }
    let _ = writeln!(
        out,
        "\nCHARACTERS mt READ DIFFERENTLY. These are not in the mt1 alphabet at \
         all, so\nthey cannot be what was engraved — mt tried every alternative \
         and kept the one\nthat cost the checksum least:"
    );
    for (pos, from, to) in notes {
        let _ = writeln!(out, "  pos {pos:>3}   you typed {from}, mt read it as {to}");
    }
    if read.free {
        let _ = writeln!(
            out,
            "\n  This cost NONE of the 4-symbol repair budget — the reading \
             checksums\n  exactly, so it is what was engraved."
        );
    } else {
        // The honest case, and the one worth saying out loud: neither reading
        // was right, so BCH had to repair mt's choice — and repairs spent here
        // are repairs the operator's own damage no longer has.
        let _ = writeln!(
            out,
            "\n  NEITHER reading checksummed on its own, so BCH had to repair the \
             one mt\n  chose — see the corrections below. That character was \
             probably DAMAGED\n  rather than misread, and the repair came out of \
             the 4-symbol budget."
        );
    }
    let _ = writeln!(out);
}

fn unreadable_reason(read: &read_strings::ReadStrings, u: &pipeline::Unreadable) -> String {
    let i = u.input_position - 1;
    if read.elided[i] {
        if let Err(mt_codec::Error::InvalidChar { ch, position }) =
            pipeline::decode_chunk(&read.strings[i], None)
        {
            if let Some(offset) = position.checked_sub(mt_codec::consts::INVARIANT_PREFIX_SYMBOLS) {
                return format!(
                    "character {ch:?} at plate character {} is not in the bech32 alphabet",
                    offset + 1
                );
            }
        }
    }
    u.reason.clone()
}

/// `verb` chooses one sentence: under `repair` nothing was verified, so an
/// unreadable plate is re-cut from the string `repair` printed for its chunk,
/// never "from the strings mt has just verified" (decision 1f, M6).
pub fn set_notices(
    read: &read_strings::ReadStrings,
    duplicates: &[mt_codec::string_layer::pipeline::Duplicate],
    unreadable: &[mt_codec::string_layer::pipeline::Unreadable],
    verb: &str,
    out: &mut impl Write,
) {
    const T: usize = 4;
    for d in duplicates {
        let _ = writeln!(
            out,
            "\nDUPLICATE RESOLVED. chunk {} was present twice.",
            d.index + 1
        );
        let _ = writeln!(
            out,
            "  KEPT       the copy needing {} of {T} corrections",
            d.kept_corrections
        );
        let _ = writeln!(
            out,
            "  DISCARDED  the copy needing {} of {T} corrections",
            d.discarded_corrections
        );
        if d.discarded_corrections == 0 {
            // A PRISTINE PLATE IS NOT A RE-CUT CANDIDATE. Advising 21 minutes of
            // engraving on a copy that spent NONE of its budget contradicts the
            // two lines directly above it — and mt does not know why the string
            // was typed twice. Usually it is a stack, not a defect.
            let _ = writeln!(
                out,
                "  Both copies are clean and carry the same payload, so nothing is\n  \
                 wrong with either plate. You most likely typed one twice."
            );
        } else {
            let left = T.saturating_sub(d.discarded_corrections);
            let _ = writeln!(
                out,
                "  Both carry the same payload, so nothing is ambiguous. mt kept the\n  \
                 healthier copy — but the plate mt left out has {left} correction{}\n  \
                 left before it is unrecoverable, and it is the one to re-cut.",
                if left == 1 { "" } else { "s" }
            );
        }
    }
    for u in unreadable {
        let _ = writeln!(
            out,
            "\nUNREADABLE STRING. string {} of the input could not be read:",
            u.input_position
        );
        let _ = writeln!(out, "  {}", unreadable_reason(read, u));
        // WHAT mt KNOWS, AND NOTHING MORE. It could not read the string, so it
        // does not know which chunk it was, or whether it belonged to this set
        // at all -- it may be a plate from a DIFFERENT engraving that got typed
        // into the same pile, or a stray line. The previous wording told the
        // operator "that plate is scrap. Re-cut it from the strings mt has
        // verified", which DIRECTS A PHYSICAL ACTION ON STEEL mt never
        // identified: acting on it discards a plate that may be the only copy
        // of something else.
        let last: &[&str] = if verb == "repair" {
            &[
                "first, and if it is one of THESE, re-cut it from the string mt",
                "printed for its chunk.",
            ]
        } else {
            &[
                "first, and if it is one of THESE, re-cut it from the strings mt has",
                "just verified.",
            ]
        };
        for line in [
            "All chunks were recovered. A prefix may still have been used. mt",
            "cannot tell you which chunk that string was, or whether it belongs",
            "to this set at all — it could not read it. Do not discard the plate",
            "on this message alone: check whether it is from another engraving",
        ]
        .iter()
        .chain(last)
        {
            let _ = writeln!(out, "  {line}");
        }
    }
    if !duplicates.is_empty() || !unreadable.is_empty() {
        let _ = writeln!(out);
    }
}

fn decode(mut args: ReadArgs, argv_material: Option<Vec<u8>>) -> Result<(), Refusal> {
    json_quiet_guard(args.json, args.quiet, "decode")?;
    offline_with_bitcoin_cli_guard(args.offline, node::is_named(), "decode")?;
    transaction_unsupported_guard(args.transaction.as_deref(), "decode")?;
    in_with_dash_guard(
        in_names_path(&args.r#in),
        !args.stdin_dash.is_empty(),
        "decode",
    )?;
    stdin_once_guard(
        "decode",
        &read_args_places("decode", &args, argv_material.is_some()),
    )?;
    if in_dash_to_stdin(&mut args.r#in) {
        args.stdin_dash = vec!["-".into()];
    }
    let mode_warning = read_mode_warning(&args, argv_material.is_some());
    // §8.2i, after every command-line check: it stats files (R2).
    validate::same_file_guard(
        "decode",
        mnemonic_io_lib::write::Endpoint::Stdout,
        input_endpoint(
            args.r#in.as_deref(),
            argv_material.is_some(),
            !args.stdin_dash.is_empty(),
        ),
        "--in",
    )?;
    let text = read_input(
        &args.r#in,
        argv_material,
        !args.stdin_dash.is_empty(),
        "decode",
    )?;
    let read = read_strings::read(&text, "decode")?;
    let set = pipeline::decode(&read.strings).map_err(|e| explain_failure(&read, "decode", &e))?;
    note_corrections(&set);

    // §1.1's LAST CHECK, before anything reaches stdout.
    content_id_guard(&set.bytes, &set.chunks, "decode")?;

    // F-275 — MEASURED ONCE, HERE, before anything is written. `decode` writes
    // BROADCASTABLE HEX, and it wrote it into a mode-0644 stdout at exit 0 with
    // nothing said, while `mt encode` refuses that identical destination. The
    // operator ruled it a WARNING: the default umask is 022, so refusing would
    // reject `mt decode > tx.hex` on every default machine.
    let stdout_mode = mnemonic_io_lib::fd::stdout_mode();

    let mut stderr = std::io::stderr();
    let tx = decode_tx(&set.bytes, "decode", Subject::Set)?;
    let txid = tx.compute_txid().to_string();
    if !args.json {
        node::say_when_waiting();
    }
    let node = node::Node::find(&args.bitcoin_cli);
    let mut r = report::Report::build(&tx, &txid, node.as_ref(), &[]);
    r.set = Some((set.chunks.len(), set.chunks.len()));
    r.set_prefix = Some(set.chunks[0].invariant_prefix.clone());
    note_dead(r.status);
    // LIVE says that the coins are there, not that this transaction can spend
    // them. Under `--quiet` too: a warning is never suppressed.
    let mut money = validate::money_warnings(&tx);
    money.extend(report::status_warning(r.status, &tx));
    let signatures = reported_signature_findings(&tx, &r, &[], &BTreeSet::new());
    let mut hex = String::with_capacity(set.bytes.len() * 2);
    {
        use core::fmt::Write as _;
        for b in &set.bytes {
            let _ = write!(hex, "{b:02x}");
        }
    }
    hex.push('\n');

    // `--json` is honoured HERE too, and is decided BEFORE anything is
    // written. It was wired into `inspect` alone, so on this verb it parsed
    // and did nothing -- the precise defect render_json's own doc comment
    // condemns. The first fix then wrote the PROSE report and the JSON to
    // the same stream, which does not parse: a machine-readable flag whose
    // output has to be sliced before it parses is not machine-readable.
    //
    // With --json the prose becomes DATA, inside the one document.
    if args.json {
        let mut warnings: Vec<String> = money.iter().map(|w| w.headline.clone()).collect();
        warnings.extend(finding_heads(&signatures));
        warnings.extend(mode_warning.map(|w| w.headline));
        if node.is_none() {
            warnings.push(node::no_node_json_warning());
        }
        for (pos, from, to) in printed_notes(&read) {
            warnings.push(format!("pos {pos}: you typed {from}, mt read it as {to}"));
        }
        for u in &set.unreadable {
            warnings.push(format!(
                "string {} could not be read: {}",
                u.input_position,
                unreadable_reason(&read, u)
            ));
        }
        for d in &set.duplicates {
            warnings.push(duplicate_warning(d));
        }
        warnings.extend(correction_warnings(&set.chunks));
        // F-275 UNDER `--json`: the warning becomes DATA, inside the one
        // document. Printing it beside the JSON would mean a caller who
        // asked for machine-readable output has to slice prose off stderr
        // before anything parses -- which is the defect `render_json`'s own
        // doc comment condemns.
        if let Some(w) = validate::stdout_mode_warning(stdout_mode) {
            warnings.push(w.headline);
        }
        let _ = write!(stderr, "{}", report::render_json(&r, &warnings));
        out::stdout_write(&hex);
        return Ok(());
    }

    if !args.quiet {
        // decode PRINTS §1.1's REPORT — the same one, not a summary of its own.
        // It is the verb a recoverer reaches for first (`inspect` is the one
        // designed for them, and they have no way to know that), so a decode
        // that stays quiet hands a stranger sixty kilobytes of hex — a bearer
        // instrument in the most broadcastable form there is — before anything
        // has told them the destination, the amount or the locktime. The next
        // command they plausibly type is `sendrawtransaction`.
        //
        // It printed TWO HAND-COMPOSED LINES until an independent spec-first
        // review compared §1.1a against the code: a txid and a chunk count, and
        // none of the rows that decide whether to broadcast. That is also a
        // second implementation of the `mt1 SET` row, in a different format —
        // the drift the single-owner rule exists to prevent.
        let _ = write!(stderr, "{}", r.render());
    }
    // §6a's no-node warning belongs here for the same reason the report
    // does: this reader is a recoverer, and four rows just said UNKNOWN.
    if node.is_none() {
        let _ = writeln!(stderr);
        let _ = write!(
            stderr,
            "{}",
            report::no_node_warning(
                &locktime::read(&tx),
                &txid,
                tx.input.iter().any(|i| i.witness.is_empty()),
                false,
                &r.inputs,
                report::ReadFrom::Strings,
            )
        );
    }
    transliteration_notices(&read, &mut stderr);
    set_notices(
        &read,
        &set.duplicates,
        &set.unreadable,
        "decode",
        &mut stderr,
    );
    margin_report(&set.chunks, &read, &mut stderr);
    for w in money.iter().chain(&mode_warning) {
        let _ = writeln!(stderr, "{w}");
    }
    say_findings(&signatures, |_| false, &mut stderr);

    // F-275, on every path that did not already carry it as JSON data. The
    // `--json` arm above RETURNS, so reaching here means no document was
    // emitted -- and `--quiet` must not silence it, because warnings are never
    // suppressed on any verb.
    if let Some(w) = validate::stdout_mode_warning(stdout_mode) {
        let _ = writeln!(stderr, "{w}");
    }

    // stdout ONLY on success: every check above passed, so these bytes are
    // vouched for. A failure path that still printed hex would let the
    // documented pipeline broadcast a transaction that failed mt's own checks.
    out::stdout_write(&hex);
    Ok(())
}

fn verify(mut args: ReadArgs, argv_material: Option<Vec<u8>>) -> Result<(), Refusal> {
    quiet_unsupported_guard(args.quiet, "verify")?;
    json_unsupported_guard(args.json, "verify")?;
    offline_with_bitcoin_cli_guard(args.offline, node::is_named(), "verify")?;
    in_with_dash_guard(
        in_names_path(&args.r#in),
        !args.stdin_dash.is_empty(),
        "verify",
    )?;
    stdin_once_guard(
        "verify",
        &read_args_places("verify", &args, argv_material.is_some()),
    )?;
    if in_dash_to_stdin(&mut args.r#in) {
        args.stdin_dash = vec!["-".into()];
    }
    let mut mode_warnings = Vec::new();
    mode_warnings.extend(read_mode_warning(&args, argv_material.is_some()));
    let text = read_input(
        &args.r#in,
        argv_material,
        !args.stdin_dash.is_empty(),
        "verify",
    )?;
    let read = read_strings::read(&text, "verify")?;
    let set = pipeline::decode(&read.strings).map_err(|e| explain_failure(&read, "verify", &e))?;
    note_corrections(&set);

    // ...AND the reassembled transaction re-derives that id. This is the check
    // the OK line has always claimed; until it existed, the claim was a
    // sentence rather than a test.
    content_id_guard(&set.bytes, &set.chunks, "verify")?;

    let mut stderr = std::io::stderr();
    let set_id = set.chunks[0].header.chunk_set_id;
    let bytes = &set.bytes;
    // The spent scripts, where a PSBT with the strings' own transaction names them.
    let mut known_spent: Vec<Option<bitcoin::ScriptBuf>> = Vec::new();
    // Those of them that are only the PSBT's word.
    let mut claimed_scripts: BTreeSet<usize> = BTreeSet::new();
    // The inputs the comparison below warns of as unsigned.
    let mut said_unsigned: Vec<usize> = Vec::new();

    let compared: Result<bool, Refusal> = (|| {
        if let Some(path) = &args.transaction {
            // §6j J1 / FIX_in_dash_stdin D3: `--transaction -` is stdin, read
            // after the strings; any other value (`./-` included) is a path.
            let supplied = if path.as_os_str() == "-" {
                // §6j J3 (FIX_stdio_contract D5): at a terminal, say what is read.
                crate::stdio_contract::stdin_hint("the transaction", "--transaction");
                let mut buf = Vec::new();
                std::io::stdin().read_to_end(&mut buf).map_err(|e| {
                    Refusal::new(
                        Exit::IO,
                        "verify",
                        "§1.1",
                        "cannot read stdin",
                        format!("{e}"),
                    )
                })?;
                buf
            } else {
                std::fs::read(path).map_err(|e| {
                    Refusal::new(
                        Exit::IO,
                        "verify",
                        "§1.1",
                        // §6j J9 (FIX_stdio_contract D16): named by its flag.
                        "cannot read the --transaction file",
                        format!("{e}"),
                    )
                    .with_purge_if(validate::dense_value(&path.to_string_lossy()))
                })?
            };
            // §1.1 rules `--transaction <psbt|hex>`, and a supplied PSBT is compared
            // against its EXTRACTED transaction (§10.13 c) -- so the flag accepted
            // half of its own ruling and refused the other half. The PSBT is the
            // form a wallet exports; the hex is what `finalizepsbt` returns. An
            // operator checking their steel against what they built has the PSBT.
            // Same wart as `inspect`'s: sniff hard-codes the verb `encode` in every
            // refusal it builds, so `mt verify --transaction <a truncated hex file>`
            // told the operator about `mt encode`. Fixed here rather than left as
            // the surviving half of one defect.
            let source = Some(path.as_path()).filter(|p| p.as_os_str() != "-");
            mode_warnings.extend(validate::file_mode_warning(source, "--transaction"));
            input::utf16_guard(
                &supplied,
                "verify",
                "mt verify --in typed-from-steel.txt --transaction -",
            )?;
            let supplied = input::without_mark(supplied);
            // The comparison channel (file or stdin) needs the same §8.9
            // check as the primary input before a format error names any bytes.
            validate::secret_guard(&supplied, "verify")?;
            input::transaction_flag_guard(&supplied)?;
            let mut supplied_spent = Vec::new();
            let mut supplied_claims = BTreeSet::new();
            let supplied = match input::sniff(&supplied).map_err(|mut r| {
                r.verb = "verify".into();
                // sniff's remedies name `--in`, which here is the flag of the
                // strings: followed as printed, the file would replace them.
                r.remedy = r
                    .remedy
                    .map(|t| t.replace("with --in", "with --transaction"));
                r
            })? {
                input::Input::RawHex(b) => b,
                input::Input::Psbt(bytes) => {
                    let (psbt, used) = psbt_exact(&bytes).map_err(|e| {
                        Refusal::new(
                            Exit::INVALID,
                            "verify",
                            "§1.1",
                            "the supplied PSBT does not parse",
                            format!("{e}"),
                        )
                    })?;
                    input::psbt_end_guard(bytes.len(), used, "verify")?;
                    // Finalized, by §8.1's vocabulary: an unfinalized PSBT extracts
                    // to a transaction with empty witnesses, whose txid is the same
                    // but whose BYTES are not what was engraved. Comparing against
                    // it would report a match for something unbroadcastable.
                    validate::finalized_guard_psbt(&psbt).map_err(|r| {
                        Refusal::new(
                            Exit::INVALID,
                            "verify",
                            "§1.1",
                            "the supplied PSBT is not finalized",
                            format!(
                                "{} mt compares against the transaction a PSBT \
                             EXTRACTS to, and an unfinalized one extracts to \
                             something that cannot be broadcast.",
                                r.verdict
                            ),
                        )
                    })?;
                    supplied_spent = (0..psbt.inputs.len())
                        .map(|n| validate::psbt_spent_script(&psbt, n))
                        .collect();
                    supplied_claims = validate::claimed_scripts(&psbt);
                    bitcoin::consensus::serialize(&psbt.extract_tx_unchecked_fee_rate())
                }
            };
            // The FULL 32-byte txid, never the 20-bit set id: a 20-bit compare
            // reports a match for any transaction sharing those bits, and says so in
            // the words "prove identity".
            let want = txid_display(bytes, "verify", Subject::Set)?;
            let got = txid_display(&supplied, "verify", Subject::Input)?;
            if bytes.as_slice() == supplied.as_slice() {
                let tx = decode_tx(&supplied, "verify", Subject::Input)?;
                known_spent.clone_from(&supplied_spent);
                claimed_scripts = supplied_claims;
                // Equal bytes are not a signed transaction: a half-signed
                // multisig is refused here as `encode` refuses it.
                validate::multisig_complete_guard(&tx, &supplied_spent)
                    .and_then(|()| validate::bare_signatures_complete_guard(&tx, &supplied_spent))
                    .map_err(|mut r| {
                        r.verb = "verify".into();
                        r
                    })?;
                let bare = validate::inputs_without_signature(&tx, &supplied_spent);
                if !bare.is_empty() {
                    let anchor = bare.iter().any(|&n| {
                        validate::may_spend_an_anchor(
                            &tx.input[n],
                            validate::spent_at(&supplied_spent, n),
                        )
                    });
                    let _ = writeln!(
                        std::io::stderr(),
                        "{}",
                        refusal::Warning::new(
                            format!("no signature for {}.", inputs_named(&bare)),
                            format!(
                                "The strings and the file hold the same transaction, and it is not signed there. Check it in the signing wallet before relying on the steel.{}",
                                if anchor { validate::ANCHOR_NOTE } else { "" }
                            )
                        )
                    );
                    said_unsigned = bare;
                }
                return Ok(true);
            }
            supplied_signed_guard(bytes, &supplied, &supplied_spent)?;
            if want != got {
                return Err(Refusal::new(
                    Exit::NO,
                    "verify",
                    "§1.1",
                    "the supplied transaction is not the one on these strings",
                    format!(
                        "The strings reassemble to txid {want}. The supplied \
                     transaction is {got}. These differ in the FULL txid, not \
                     merely in the 20-bit set id."
                    ),
                ));
            }
            return Err(witness_differs(bytes, &supplied, &want)?);
        }
        Ok(false)
    })();
    // The strings come first: what they say of the steel needs no node. Then one
    // question, and only of a set that passed: are its signatures right?
    let mut signatures = None;
    let compared = compared.and_then(|matched| {
        node::say_when_waiting();
        let tx = decode_tx(&set.bytes, "verify", Subject::Set)?;
        let said = node::Node::find(&args.bitcoin_cli).map_or(
            node::Signatures::NotChecked(node::NotChecked::NoNode),
            |n| n.signatures(&tx, &[]).0,
        );
        signatures_guard(&said, "verify")?;
        signatures = Some(said);
        Ok(matched)
    });
    // Said last, and they change no exit code.
    let mut findings = signature_findings(bytes, &known_spent);
    if signatures == Some(node::Signatures::Right) {
        // Core has answered what mt could not tell, from the coins themselves.
        findings.retain(|f| f.kind != validate::FindingKind::Doubt);
        claimed_scripts.clear();
    }
    mode_warnings.extend(
        bitcoin::consensus::deserialize(bytes)
            .map(|tx| validate::money_warnings(&tx))
            .unwrap_or_default(),
    );
    match compared {
        Err(e) => {
            transliteration_notices(&read, &mut stderr);
            set_notices(
                &read,
                &set.duplicates,
                &set.unreadable,
                "verify",
                &mut stderr,
            );
            margin_report(&set.chunks, &read, &mut stderr);
            for w in &mode_warnings {
                let _ = writeln!(stderr, "{w}");
            }
            // A §8.1 or §8.6 refusal has already said that its input is not
            // signed. It says nothing of a hash type, or of another input.
            let not_signed = matches!(e.section.as_str(), "§8.1" | "§8.6");
            say_findings(
                &findings,
                |n| {
                    not_signed
                        && (e.verdict.starts_with(&format!("input {n} "))
                            || e.verdict.starts_with(&format!("input {n}'s ")))
                },
                &mut stderr,
            );
            return Err(e);
        }
        Ok(matched) => {
            let _ = writeln!(
                stderr,
                "mt verify: OK — {} chunks, set {set_id:#07x}, transaction re-derives.",
                set.chunks.len()
            );
            if let Ok(tx) = decode_tx(&set.bytes, "verify", Subject::Set) {
                let _ = writeln!(stderr, "  SIGNED COPY {}", report::signed_copy(&tx));
            }
            if let Some(said) = &signatures {
                let _ = writeln!(stderr, "  {}", said.line());
            }
            // Where the node lacks a coin, the coins are the first thing to doubt.
            let coins =
                if signatures == Some(node::Signatures::NotChecked(node::NotChecked::NoCoin)) {
                    "A coin may be spent already: the node does not have every one (line above)."
                } else {
                    "NOT CHECKED: whether the coins are still unspent."
                };
            let _ = writeln!(
                stderr,
                "\n  {coins}\n  \
                 A plate is worthless once one of its coins is spent in another transaction.\n  \
                 Run mt inspect on the same strings: it asks your node, or lists the coins to\n  \
                 look up.\n"
            );
            transliteration_notices(&read, &mut stderr);
            set_notices(
                &read,
                &set.duplicates,
                &set.unreadable,
                "verify",
                &mut stderr,
            );
            margin_report(&set.chunks, &read, &mut stderr);
            for w in &mode_warnings {
                let _ = writeln!(stderr, "{w}");
            }
            say_findings(&findings, |n| said_unsigned.contains(&n), &mut stderr);
            for n in claimed_scripts {
                let _ = writeln!(stderr, "{}", validate::claimed_script_warning(n));
            }
            // The last line: `encode`'s advice for a QR plate names it as such.
            if matched {
                let _ = writeln!(stderr, "  --transaction matches, on the full txid.");
            }
        }
    }
    Ok(())
}

/// §8.6 c: where no Bitcoin Core has judged the signatures, a script that fails with
/// what its input holds is refused, not warned of: no node will ever pass the
/// transaction on. `mt`'s walk is certain of this one thing (`satisfy`), if the script
/// is the coin's; Core outranks it. The finding is taken out of `doubts`, whose rest is
/// still said.
fn script_holds_guard(
    said: &node::Signatures,
    claimed: &std::collections::BTreeSet<usize>,
    doubts: &mut Vec<validate::SignatureFinding>,
) -> Result<(), Refusal> {
    let at = doubts.iter().position(|f| {
        use validate::FindingKind::{Locked, NotSigned};
        matches!(f.kind, NotSigned | Locked)
    });
    let Some(at) = at.filter(|_| *said != node::Signatures::Right) else {
        return Ok(());
    };
    let found = doubts.remove(at);
    let mend = if found.kind == validate::FindingKind::Locked {
        "Set the lock in the wallet to the one that the script asks for, sign again, then \
         encode the finalized PSBT."
    } else {
        "Finish signing in the wallet, or check the transaction there, then encode the \
         finalized PSBT."
    };
    // A PSBT that names a wrong script makes a good transaction look like a bad one.
    let (body, more) = if claimed.contains(&found.input) {
        (
            "By the script that the PSBT names for this coin, no node will accept this \
             transaction, even if each signature is good.",
            " If the PSBT names a wrong script, pass the signed transaction as raw hex.",
        )
    } else {
        (
            "No node will accept this transaction, even if each signature is good.",
            "",
        )
    };
    Err(Refusal::new(
        Exit::INVALID,
        "encode",
        "§8.6",
        found.warning.headline.trim_end_matches('.'),
        body,
    )
    .with_remedy(format!(
        "{mend} If the wallet calls it finished, run mt without --offline, where \
         bitcoin-cli reaches a node that has the coins: then Bitcoin Core judges it.{more}"
    )))
}

/// §6b: no strings for a plate whose signatures nobody has judged (ruling
/// 2026-12-27: what is engraved is valid, but for a time lock). `--offline` makes
/// them all the same, on purpose. A transaction in a block has been judged.
fn signatures_checked_guard(said: &node::Signatures) -> Result<(), Refusal> {
    let node::Signatures::NotChecked(why) = said else {
        return Ok(());
    };
    if *why == node::NotChecked::Confirmed || node::is_offline() {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::REFUSED,
        "encode",
        "§6b",
        format!("signatures not checked: {}", why.reason()),
        "mt sees that signatures are there. Only Bitcoin Core can tell a right one \
         from a wrong one, and a transaction with a wrong one can never be \
         broadcast. So mt made no strings.",
    )
    .with_remedy(
        "Run mt where bitcoin-cli reaches a node that has the coins: Bitcoin Core \
         22.0 or newer (28.0 for a pay-to-anchor input), on this transaction's \
         network. If an earlier transaction that makes one of the coins has not been \
         sent yet, name its file with --parent. To make the strings without this \
         check, add --offline.",
    ))
}

/// §6b: Bitcoin Core has every coin and does not accept the signing data.
fn signatures_guard(said: &node::Signatures, verb: &str) -> Result<(), Refusal> {
    let node::Signatures::Wrong(inputs) = said else {
        return Ok(());
    };
    let verdict = format!(
        "Bitcoin Core does not accept the signing data of {}",
        if inputs.is_empty() {
            "at least one input".to_string()
        } else {
            inputs_named(inputs)
        }
    );
    let (body, remedy) = if verb == "encode" {
        (
            "The node knows every coin this transaction spends, and a signature or another \
             part of the signing data is wrong. The node would not pass the transaction \
             on, now or after its lock has passed, so the plate would most likely be \
             scrap. Bitcoin Core judges by its rules for passing transactions on: a miner \
             could still take a rare kind of spend that it refuses.",
            "Sign the payment again in the wallet and encode the new file.",
        )
    } else {
        (
            "The strings agree with each other and with their set number, so the steel \
             very likely holds what was engraved, and the transaction was wrong before \
             that. The node knows every coin it spends and would not pass it on, now or \
             after its lock has passed. Bitcoin Core judges by its rules for passing \
             transactions on: a miner could still take a rare kind of spend that it \
             refuses.",
            "Do not rely on this plate, and do not destroy it. Sign the payment again \
             in the wallet and engrave the new transaction: mt encode checks its \
             signatures before you cut, if it can reach a node.",
        )
    };
    Err(Refusal::new(Exit::NO, verb, "§6b", verdict, body).with_remedy(remedy))
}

/// [`validate::signature_findings`] of the transaction the strings hold, for
/// `verify` and `repair`, which ask no node.
pub(crate) fn signature_findings(
    bytes: &[u8],
    spent: &[Option<bitcoin::ScriptBuf>],
) -> Vec<validate::SignatureFinding> {
    bitcoin::consensus::deserialize(bytes)
        .map(|tx| validate::signature_findings(&tx, spent))
        .unwrap_or_default()
}

/// The same for `decode` and `inspect`: `named` is what a PSBT says of the spent
/// scripts. The node's word, where it has the coin, goes before those that are only
/// `claimed`, and not before those that the coin's txid proves. A confirmed
/// transaction is signed.
fn reported_signature_findings(
    tx: &bitcoin::Transaction,
    r: &report::Report,
    named: &[Option<bitcoin::ScriptBuf>],
    claimed: &BTreeSet<usize>,
) -> Vec<validate::SignatureFinding> {
    if r.status == report::Status::AlreadyConfirmed {
        return Vec::new();
    }
    let spent: Vec<Option<bitcoin::ScriptBuf>> = (0..tx.input.len())
        .map(|n| {
            let (named, node) = (
                validate::spent_at(named, n),
                validate::spent_at(&r.spent_scripts, n),
            );
            if claimed.contains(&n) {
                node.or(named)
            } else {
                named.or(node)
            }
            .map(bitcoin::Script::to_owned)
        })
        .collect();
    validate::signature_findings(tx, &spent)
}

/// Each finding as an entry of the `warnings` of `--json`.
fn finding_heads(findings: &[validate::SignatureFinding]) -> impl Iterator<Item = String> + '_ {
    findings.iter().map(|f| f.warning.headline.clone())
}

/// Each finding as a warning in `encode`'s own words, without its refusal line.
/// `said` names an input already reported as not signed; its hash type findings
/// are printed all the same.
pub(crate) fn say_findings(
    findings: &[validate::SignatureFinding],
    said: impl Fn(usize) -> bool,
    out: &mut impl Write,
) {
    for f in findings
        .iter()
        .filter(|f| f.kind == validate::FindingKind::HashType || !said(f.input))
    {
        let _ = writeln!(out, "{}", f.warning);
    }
}

/// "input 0", or "inputs 0, 2".
fn inputs_named(n: &[usize]) -> String {
    let list: Vec<String> = n.iter().map(usize::to_string).collect();
    format!(
        "input{} {}",
        if n.len() == 1 { "" } else { "s" },
        list.join(", ")
    )
}

/// §1.1: the file given to `verify --transaction` must be a signed transaction, as a
/// PSBT given there must be finalized. An unsigned or half-signed one is a fault of
/// the file (2), and says nothing about the strings. An input that is empty in the
/// strings' own copy of the transaction too (`ours`) may spend a pay-to-anchor output,
/// and is no difference between the two.
fn supplied_signed_guard(
    ours: &[u8],
    supplied: &[u8],
    spent: &[Option<bitcoin::ScriptBuf>],
) -> Result<(), Refusal> {
    let tx = decode_tx(supplied, "verify", Subject::Input)?;
    let same: Option<bitcoin::Transaction> = bitcoin::consensus::deserialize(ours)
        .ok()
        .filter(|o: &bitcoin::Transaction| o.compute_txid() == tx.compute_txid());
    let empty_in_both = |n: usize| {
        validate::input_is_empty(&tx.input[n])
            && same
                .as_ref()
                .is_some_and(|o| validate::input_is_empty(&o.input[n]))
    };
    let mut bare = validate::inputs_without_signature(&tx, spent);
    bare.retain(|&n| !empty_in_both(n));
    let verdict = if bare.is_empty() {
        let findings = validate::signature_findings(&tx, spent);
        let Some(f) = findings
            .iter()
            .find(|f| f.kind == validate::FindingKind::NotSigned && !empty_in_both(f.input))
        else {
            return Ok(());
        };
        format!(
            "the supplied transaction is not signed: {}",
            f.warning.headline.trim_end_matches('.')
        )
    } else {
        format!(
            "the supplied transaction has no signature for {}",
            inputs_named(&bare)
        )
    };
    Err(Refusal::new(
        Exit::INVALID,
        "verify",
        "§1.1",
        verdict,
        "The strings cannot be checked against an unsigned or half-signed transaction. \
         This says nothing against the strings.",
    )
    .with_remedy(
        "Give the signed transaction that was engraved, as raw hex or as a finalized \
         PSBT. Without --transaction, mt verify checks the strings on their own.",
    ))
}

/// §1.1: one txid over two different transactions. The txid covers everything but the
/// witness, so the witness differs, and the inputs where it does are named. It need
/// not be a signature that differs: another script branch, or a wrong character in a
/// public key, changes the witness and leaves the signatures as they are.
fn witness_differs(ours: &[u8], supplied: &[u8], txid: &str) -> Result<Refusal, Refusal> {
    let ours = decode_tx(ours, "verify", Subject::Set)?;
    let supplied = decode_tx(supplied, "verify", Subject::Input)?;
    let differ: Vec<usize> = (0..ours.input.len())
        .filter(|&n| ours.input[n].witness != supplied.input[n].witness)
        .collect();
    Ok(Refusal::new(
        Exit::NO,
        "verify",
        "§1.1",
        format!(
            "the transaction id is the same, but the signing data (the witness) differs \
             at {}",
            inputs_named(&differ)
        ),
        format!(
            "The strings and the supplied transaction both have txid {txid}, which does \
             not cover the witness. mt cannot tell which of the two is right: one may be \
             only partly signed, the transaction may have been signed more than once, or \
             the strings or the file may hold an error."
        ),
    )
    .with_remedy(
        "Check every string against the steel. If they all agree, the steel does not \
         hold the transaction in the file.",
    ))
}

/// Is this text an `mt1` set `inspect` should hand to the strings reader?
///
/// **Keyed on how the text, or one of its lines, STARTS**, never on a substring
/// anywhere in it (P5 M-5: base64 PSBTs carry `mt1` by chance in about 6% of
/// 4,000-character PSBTs). True iff the text with every whitespace character
/// removed and ASCII-lowercased opens `mt1`, `mtl` or `mti`, or some line
/// (`str::lines`, the unit `read_strings` splits on) does so. So grouped
/// (`mt 1p ge`), `mtl`/`mti`-misread and elided-first-line sets are admitted,
/// while a JSON-wrapped or damaged base64 PSBT that merely contains `mt1`
/// inside a line keeps the sniffer's refusal.
fn strings_subject(text: &str) -> bool {
    let opens = |s: &str| {
        let t: String = s
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase();
        t.starts_with("mt1") || t.starts_with("mtl") || t.starts_with("mti")
    };
    // The number or dash of a list, which the strings reader passes over.
    let item = |s: &str| {
        let t = s.trim_start_matches(|c: char| c.is_whitespace() || "(#".contains(c));
        let n = t.trim_start_matches(|c: char| c.is_ascii_digit());
        let rest = n.trim_start_matches(|c: char| c.is_whitespace() || ".):-*\u{2022}".contains(c));
        rest.len() < n.len() && opens(rest)
    };
    opens(text) || text.lines().any(|l| opens(l) || item(l))
}

/// `mt inspect` over a RAW TRANSACTION (or a PSBT) rather than `mt1` strings.
///
/// **This is what the post-cut verify step actually needs.** The device tells
/// the operator to scan the engraved QR with a phone and run `mt inspect` on
/// what they get -- and what a scanner hands back is the transaction's BYTES.
/// No verb could read one, so the device was about to instruct a step no tool
/// could perform, and a plate whose verification cannot be carried out has not
/// been verified.
///
/// It reuses `report::Report` VERBATIM. Composing a second report here would
/// give the operator's pre-engraving view and the recoverer's post-cut view two
/// implementations of one thing, free to disagree -- and the two views
/// disagreeing is precisely the failure the post-cut step exists to catch.
///
/// **The SET rows are absent, and that is correct**: there are no chunks here.
/// A row reading "1 of 1" would claim a set that does not exist.
fn inspect_transaction(
    sniffed: input::Input,
    args: &ReadArgs,
    mode_warning: Option<refusal::Warning>,
) -> Result<(), Refusal> {
    // `findings` and `psbt_state` stay empty for a raw transaction: it carries
    // no UTXO record, so there is nothing to report (and no values).
    let mut findings: Vec<validate::PsbtFinding> = Vec::new();
    let mut values: Vec<Option<(u64, report::Provenance)>> = Vec::new();
    let mut provisional = false;
    let mut spent: Vec<Option<bitcoin::ScriptBuf>> = Vec::new();
    let mut claimed_scripts: BTreeSet<usize> = BTreeSet::new();
    // True where the report's txid has a legacy-malleable input (R4).
    let mut has_legacy_psbt: Option<bool> = None;
    // The inputs a PSBT finding already calls not finalized.
    let mut unfinalized: Vec<usize> = Vec::new();
    let tx = match sniffed {
        input::Input::Psbt(bytes) => {
            let (psbt, used) = psbt_exact(&bytes).map_err(|e| {
                Refusal::new(
                    Exit::INVALID,
                    "inspect",
                    "§8.2e",
                    "input carries the PSBT magic but does not parse",
                    format!("Decoding the PSBT failed: {e}."),
                )
            })?;
            input::psbt_end_guard(bytes.len(), used, "inspect")?;
            // The EXTRACTED transaction (§10.13 c), not the unsigned template:
            // a legacy or wrapped input's scriptSig is part of the txid, so the
            // template's txid is not the transaction's. An unfinalized input
            // extracts with an empty scriptSig and witness, which is the
            // template's for that input, and `inspect` demands no finalization
            // of someone asking what a file contains (Q1, Q2, Q3: it reports).
            findings = validate::psbt_findings(&psbt);
            unfinalized = validate::unfinalized_inputs(&psbt);
            values = (0..psbt.inputs.len())
                .map(|n| psbt_record_value(&psbt, n))
                .collect();
            spent = (0..psbt.inputs.len())
                .map(|n| validate::psbt_spent_script(&psbt, n))
                .collect();
            claimed_scripts = validate::claimed_scripts(&psbt);
            claimed_scripts.retain(|n| !unfinalized.contains(n));
            let prov = validate::provisional_inputs(&psbt);
            provisional = !prov.is_empty();
            let tx = psbt.clone().extract_tx_unchecked_fee_rate();
            has_legacy_psbt = Some(
                provisional || {
                    (0..psbt.inputs.len()).any(|n| {
                        validate::input_is_finalized(&psbt.inputs[n])
                            && tx.input[n].witness.is_empty()
                    })
                },
            );
            tx
        }
        input::Input::RawHex(bytes) => decode_tx(&bytes, "inspect", Subject::Input)?,
    };
    let txid = tx.compute_txid().to_string();
    if !args.json {
        node::say_when_waiting();
    }
    let node = node::Node::find(&args.bitcoin_cli);
    let claimed: Vec<(u32, u64, report::Provenance)> = values
        .iter()
        .enumerate()
        .filter_map(|(n, v)| v.map(|(sats, p)| (n as u32, sats, p)))
        .collect();
    let mut r = report::Report::build(&tx, &txid, node.as_ref(), &claimed);
    r.txid_provisional = provisional;
    note_dead(r.status);
    if !unfinalized.is_empty() {
        r.signed_copy = None;
        r.vsize = None;
    }

    let mut warnings: Vec<String> = Vec::new();
    // E4: the output-range warning is element 0 (JSON) and first on stderr (text).
    let mut money = validate::money_warnings(&tx);
    money.extend(report::status_warning(r.status, &tx));
    money.extend(mode_warning);
    warnings.extend(money.iter().map(|w| w.headline.clone()));
    // Q1/Q2/Q3, in `encode`'s guard order, before the no-node warning.
    let finding_texts: Vec<(String, String)> = findings.iter().map(finding_texts).collect();
    for (_, j) in &finding_texts {
        warnings.push(j.clone());
    }
    let mut signatures = reported_signature_findings(&tx, &r, &spent, &claimed_scripts);
    signatures.retain(|f| !unfinalized.contains(&f.input));
    if r.status != report::Status::AlreadyConfirmed {
        signatures.extend(
            claimed_scripts
                .into_iter()
                .filter(|&n| validate::spent_at(&r.spent_scripts, n).is_none())
                .map(|input| validate::SignatureFinding {
                    input,
                    kind: validate::FindingKind::Doubt,
                    warning: validate::claimed_script_warning(input),
                }),
        );
    }
    warnings.extend(finding_heads(&signatures));
    if node.is_none() {
        warnings.push(node::no_node_json_warning());
    }
    // THE LIMIT, STATED. `inspect` over scanned bytes sees the bytes and
    // nothing else: it cannot know they came off the plate they were meant to,
    // and a txid identifies a transaction without proving every byte -- it is
    // blind to the entire witness region. `SIGNED COPY` covers that.
    warnings.push(
        "this is the transaction the bytes you supplied describe. It says nothing about \
         which PLATE they came from, and the txid identifies a transaction without \
         proving every byte."
            .to_string(),
    );

    out::stdout_write(&if args.json {
        report::render_json(&r, &warnings)
    } else {
        r.render()
    });
    // With --json the prose is IN the document; emitting it again as prose
    // would put non-JSON on the stream a caller is parsing.
    if args.json {
        return Ok(());
    }
    let mut stderr = std::io::stderr();
    for w in &money {
        let _ = writeln!(stderr);
        let _ = write!(stderr, "{w}");
    }
    for (t, _) in &finding_texts {
        let _ = writeln!(stderr);
        let _ = write!(stderr, "{t}");
    }
    for f in &signatures {
        let _ = writeln!(stderr);
        let _ = write!(stderr, "{}", f.warning);
    }
    if node.is_none() {
        let _ = writeln!(stderr);
        let _ = write!(
            stderr,
            "{}",
            report::no_node_warning(
                &locktime::read(&tx),
                &txid,
                has_legacy_psbt.unwrap_or_else(|| tx.input.iter().any(|i| i.witness.is_empty())),
                r.fee.is_some(),
                &r.inputs,
                // NOT Strings: this operator supplied bytes. Telling them mt
                // "read this transaction from the strings" describes a step
                // they did not take, on the one screen a recoverer reads in a
                // panic.
                report::ReadFrom::SuppliedBytes,
            )
        );
    }
    let _ = writeln!(stderr);
    let _ = writeln!(
        stderr,
        "WARNING: this is the transaction the bytes you supplied describe."
    );
    let _ = writeln!(
        stderr,
        "         It says nothing about which PLATE they came from, and the"
    );
    let _ = writeln!(
        stderr,
        "         txid identifies a transaction without proving every byte."
    );
    Ok(())
}

fn inspect(mut args: ReadArgs, argv_material: Option<Vec<u8>>) -> Result<(), Refusal> {
    quiet_unsupported_guard(args.quiet, "inspect")?;
    offline_with_bitcoin_cli_guard(args.offline, node::is_named(), "inspect")?;
    transaction_unsupported_guard(args.transaction.as_deref(), "inspect")?;
    in_with_dash_guard(
        in_names_path(&args.r#in),
        !args.stdin_dash.is_empty(),
        "inspect",
    )?;
    stdin_once_guard(
        "inspect",
        &read_args_places("inspect", &args, argv_material.is_some()),
    )?;
    if in_dash_to_stdin(&mut args.r#in) {
        args.stdin_dash = vec!["-".into()];
    }
    let mode_warning = read_mode_warning(&args, argv_material.is_some());
    // §8.2i, after every command-line check: it stats files (R2).
    validate::same_file_guard(
        "inspect",
        mnemonic_io_lib::write::Endpoint::Stdout,
        input_endpoint(
            args.r#in.as_deref(),
            argv_material.is_some(),
            !args.stdin_dash.is_empty(),
        ),
        "--in",
    )?;
    // `inspect` reads BYTES and routes on what they ARE (I5, I6), in order:
    // empty input stays on the strings path ("no strings found in the input"
    // beats anything the sniffer would say); whatever §8.2e's sniff recognises
    // (a PSBT by magic or decoding, or raw hex -- an `mt1` set is never either:
    // it carries `m` and `t` and never decodes to `psbt\xff`) is a transaction
    // subject; otherwise UTF-8 text that opens like a set goes to the strings
    // reader; otherwise the sniffer's own refusal, naming `inspect`.
    let bytes = read_input_bytes(
        &args.r#in,
        argv_material,
        !args.stdin_dash.is_empty(),
        "inspect",
    )?;
    let text = if bytes.iter().all(|b| b.is_ascii_whitespace()) {
        input_text(bytes, "inspect")?
    } else {
        match input::sniff(&bytes) {
            Ok(sniffed) => return inspect_transaction(sniffed, &args, mode_warning),
            Err(refusal) => match String::from_utf8(bytes) {
                Ok(text) if strings_subject(&text) => text,
                // The sniffing helpers hard-code `encode` in every refusal
                // they build; an operator who typed `mt inspect` is told
                // about `inspect`.
                _ => {
                    let mut r = refusal;
                    r.verb = "inspect".into();
                    return Err(r);
                }
            },
        }
    };
    let read = read_strings::read(&text, "inspect")?;
    let set = pipeline::decode(&read.strings).map_err(|e| explain_failure(&read, "inspect", &e))?;
    note_corrections(&set);

    content_id_guard(&set.bytes, &set.chunks, "inspect")?;

    let tx = decode_tx(&set.bytes, "inspect", Subject::Set)?;
    let txid = tx.compute_txid().to_string();

    // §6a: the node is consulted AUTOMATICALLY when one is reachable. The
    // operator is asked for nothing, because bitcoin-cli already holds
    // everything needed to reach it.
    if !args.json {
        node::say_when_waiting();
    }
    let node = node::Node::find(&args.bitcoin_cli);

    let mut r = report::Report::build(&tx, &txid, node.as_ref(), &[]);
    r.set = Some((set.chunks.len(), set.chunks.len()));
    r.set_prefix = Some(set.chunks[0].invariant_prefix.clone());
    note_dead(r.status);

    let mut warnings: Vec<String> = Vec::new();
    // E4: the output-range warning is element 0 (JSON) and first on stderr (text).
    let mut money = validate::money_warnings(&tx);
    money.extend(report::status_warning(r.status, &tx));
    money.extend(mode_warning);
    warnings.extend(money.iter().map(|w| w.headline.clone()));
    let signatures = reported_signature_findings(&tx, &r, &[], &BTreeSet::new());
    warnings.extend(finding_heads(&signatures));
    if node.is_none() {
        warnings.push(node::no_node_json_warning());
    }
    for (pos, from, to) in printed_notes(&read) {
        warnings.push(format!("pos {pos}: you typed {from}, mt read it as {to}"));
    }
    for u in &set.unreadable {
        warnings.push(format!(
            "string {} could not be read: {}",
            u.input_position,
            unreadable_reason(&read, u)
        ));
    }
    for d in &set.duplicates {
        warnings.push(duplicate_warning(d));
    }
    warnings.extend(correction_warnings(&set.chunks));

    out::stdout_write(&if args.json {
        report::render_json(&r, &warnings)
    } else {
        r.render()
    });
    // With --json the prose is IN the document; emitting it again as prose
    // would put non-JSON on the same stream a caller is parsing.
    if args.json {
        return Ok(());
    }

    for w in &money {
        let mut stderr = std::io::stderr();
        let _ = writeln!(stderr);
        let _ = write!(stderr, "{w}");
    }
    for f in &signatures {
        let mut stderr = std::io::stderr();
        let _ = writeln!(stderr);
        let _ = write!(stderr, "{}", f.warning);
    }
    // The no-node warning goes to STDERR, in its recovery-time wording.
    if node.is_none() {
        let mut stderr = std::io::stderr();
        let _ = writeln!(stderr);
        let _ = write!(
            stderr,
            "{}",
            report::no_node_warning(
                &locktime::read(&tx),
                &txid,
                tx.input.iter().any(|i| i.witness.is_empty()),
                false,
                &r.inputs,
                report::ReadFrom::Strings,
            )
        );
    }
    transliteration_notices(&read, &mut std::io::stderr());
    set_notices(
        &read,
        &set.duplicates,
        &set.unreadable,
        "inspect",
        &mut std::io::stderr(),
    );
    margin_report(&set.chunks, &read, &mut std::io::stderr());
    Ok(())
}

/// Turn a codec failure into the message that actually helps.
///
/// **A dropped character reports as a MISSING PLATE once it reaches the codec.**
/// An omission shifts every symbol after it, so the string fails its checksum,
/// contributes no chunk, and the set says `chunk 3 of 6 is missing` — *an
/// accusation about the operator's steel*, sending them to hunt for a plate that
/// is sitting in front of them. §1.1e's length check exists to say the true
/// thing instead, and it is consulted HERE, on the failure path, because length
/// alone cannot tell a dropped character from a legitimately short final chunk.
pub fn explain_failure(
    read: &read_strings::ReadStrings,
    verb: &str,
    e: &mt_codec::Error,
) -> Refusal {
    // An unread version is the codec's sentence, on the verdict line (never
    // re-wrapped), with nothing after it.
    if matches!(e, mt_codec::Error::UnknownVersion { .. }) {
        return Refusal::new(Exit::INVALID, verb, "§1.1", e.to_string(), "");
    }
    let strings = &read.strings;
    // Which strings could not be read at all. Recomputed here rather than
    // threaded through the codec's error type: this runs only on the failure
    // path, where the operator is already stopped and one more pass over a
    // dozen strings costs nothing.
    let unreadable: Vec<usize> = strings
        .iter()
        .enumerate()
        .filter(|(_, s)| !read_strings::checksum_holds(s))
        .map(|(i, _)| i + 1)
        .collect();
    // A spare copy or an unreadable line cannot explain an inconsistent
    // set of readable chunks. Preserve the codec's actual diagnosis, and
    // name the plate that did not read beside it: it would otherwise be
    // met only on the next run.
    if matches!(
        e,
        mt_codec::Error::SetIdMismatch { .. }
            | mt_codec::Error::ContentIdMismatch { .. }
            | mt_codec::Error::ChunkLengthMismatch { .. }
    ) {
        return beside_set_failure(read, &unreadable, verb, e);
    }
    // A string that holds `?` for a character nobody can read has its own
    // answer below; counting its characters does not help.
    let countable: Vec<usize> = unreadable
        .iter()
        .copied()
        .filter(|&n| !holds_outside_alphabet(read, n))
        .collect();
    if let Some(r) = read_strings::length_report(read, &countable, verb) {
        return r;
    }

    // **THE SAME DOOR, THE OTHER HINGE.** §1.1e's length check closed this for a
    // MISSING or EXTRA character; a string with more than four SUBSTITUTIONS is
    // the same operator holding the same complete set, and it fell through to
    // `chunk 2 of 9 is missing` — nine plates on the table and mt naming one as
    // lost. `unreadable` is live, correct and in scope at this very line, and
    // the earlier version discarded it.
    // ONE CHUNK TWICE WHILE ANOTHER IS ABSENT is the fingerprint of the single
    // likeliest mechanical slip in the whole procedure: working from a stack,
    // typing one plate twice and skipping the next. The statement "chunk 5 is
    // missing" is TRUE, so the operator is not misdirected — merely left to find
    // the cause by counting. The hint is nearly free, because the duplicate is
    // already detected on the way through.
    let mut seen: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    for c in strings
        .iter()
        .filter_map(|s| pipeline::decode_chunk(s, None).ok())
    {
        *seen.entry(c.header.index + 1).or_default() += 1;
    }
    let doubled: Vec<usize> = seen
        .iter()
        .filter(|&(_, n)| *n > 1)
        .map(|(&i, _)| i)
        .collect();
    let stack_hint = if doubled.is_empty() || !matches!(e, mt_codec::Error::MissingChunk { .. }) {
        String::new()
    } else {
        format!(
            "\n\nChunk {} arrived TWICE. If you are working from a stack, check \
             whether you typed one plate twice and skipped another — that single \
             slip produces exactly this.",
            doubled
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        )
    };

    if !unreadable.is_empty() {
        // How many chunks the set SHOULD have, according to the strings that
        // did read. Without this mt cannot say "every plate is accounted for",
        // and that clause is the whole difference between "re-read one plate"
        // and "go and find a plate".
        let readable: Vec<_> = strings
            .iter()
            .filter_map(|s| pipeline::decode_chunk(s, None).ok())
            .collect();
        let count = readable.first().map(|c| c.header.count);
        // DISTINCT CHUNKS, not lines typed. `strings.len()` counts what the
        // operator entered, and the likeliest slip -- working from a stack,
        // typing one plate twice and skipping the next -- keeps that count at n
        // while a chunk is genuinely absent. mt then asserted "EVERY PLATE IS
        // ACCOUNTED FOR. Nothing is lost", categorically, and wrong.
        let distinct: std::collections::BTreeSet<usize> =
            readable.iter().map(|c| c.header.index).collect();

        // DISTINCT unreadable strings, by content. Two copies of one unreadable
        // plate are ONE chunk you hold, not two -- counting them twice
        // reproduced the very false "nothing is necessarily lost" this branch
        // was rewritten to eliminate, through a duplicate rather than through a
        // line count.
        let distinct_unreadable: std::collections::BTreeSet<&str> = unreadable
            .iter()
            .filter_map(|&p| strings.get(p - 1).map(String::as_str))
            .collect();
        let (outside, others) = split_outside_alphabet(read, unreadable.iter());
        let mut verdict = Vec::new();
        if !others.is_empty() {
            verdict.push(format!(
                "string {} could not be read: more than 4 characters differ \
                 from what was engraved",
                others.join(", ")
            ));
        }
        if !outside.is_empty() {
            verdict.push(outside_alphabet_verdict(&outside));
        }
        // An unreadable string could be ANY chunk, so the best case is that each
        // one is a chunk not otherwise present.
        let accounted = match count {
            Some(n) if distinct.len() + distinct_unreadable.len() >= n => format!(
                "This set has {n} chunks. {} read cleanly and {} did not, so every \
                 chunk COULD be here — nothing is necessarily lost{}.",
                distinct.len(),
                distinct_unreadable.len(),
                if others.is_empty() {
                    ""
                } else {
                    ", and one plate is damaged past what BCH can repair"
                }
            ),
            Some(n) => format!(
                "This set has {n} chunks and only {} distinct ones are present, \
                 even counting the {} unreadable string(s) as chunks you hold. SO A \
                 PLATE IS MISSING AS WELL AS DAMAGED — re-reading the damaged one \
                 will not complete the set.",
                distinct.len(),
                distinct_unreadable.len()
            ),
            None => "mt cannot tell how many chunks this set should have: no string \
                     read cleanly, and the count is written on the strings."
                .to_string(),
        };

        return Refusal::new(
            Exit::INVALID,
            verb,
            "§1.1",
            verdict.join("; "),
            format!(
                "BCH repairs up to 4 wrong characters per string. Past that it \
                 cannot tell which are wrong, so it refuses rather than guessing \
                 — a wrong guess produces a valid-looking string carrying the \
                 wrong bytes.\n\
                 \n\
                 {accounted}{stack_hint}"
            ),
        )
        .with_remedy(format!(
            "Re-read that plate from the steel, character by character. Confusable \
             pairs to check first: 0/o, 1/l/i, b/6, 2/z, 5/s, 8/b.{}",
            if outside.is_empty() {
                ""
            } else {
                "\n\nFor a character you cannot read, type any letter of the strings in \
                 its place, for example q. mt puts up to 4 wrong characters in one \
                 string right, these places among them."
            }
        ));
    }
    set_failure(verb, e, &stack_hint)
}

/// The strings among `unreadable` (1-based) holding a character that is not in
/// the alphabet, and the rest. BCH's limit of 4 says nothing about the former.
fn split_outside_alphabet<'a>(
    read: &read_strings::ReadStrings,
    unreadable: impl Iterator<Item = &'a usize>,
) -> (Vec<String>, Vec<String>) {
    let (outside, rest): (Vec<usize>, Vec<usize>) = unreadable
        .copied()
        .partition(|&n| holds_outside_alphabet(read, n));
    let text = |v: Vec<usize>| v.iter().map(usize::to_string).collect();
    (text(outside), text(rest))
}

/// Does string `n` (1-based) hold a character that is not in the alphabet?
fn holds_outside_alphabet(read: &read_strings::ReadStrings, n: usize) -> bool {
    matches!(
        pipeline::decode_chunk(&read.strings[n - 1], None),
        Err(mt_codec::Error::InvalidChar { .. })
    )
}

fn outside_alphabet_verdict(list: &[String]) -> String {
    let (s, they) = if list.len() == 1 {
        ("", "it holds")
    } else {
        ("s", "they hold")
    };
    format!(
        "string{s} {} could not be read: {they} characters that are not in the alphabet",
        list.join(", ")
    )
}

/// [`set_failure`], with the strings that did not read named after it: a
/// wrong length by the length report's own verdict and list, any other by the
/// unreadable verdict.
fn beside_set_failure(
    read: &read_strings::ReadStrings,
    unreadable: &[usize],
    verb: &str,
    e: &mt_codec::Error,
) -> Refusal {
    let length = read_strings::length_report(read, unreadable, verb);
    let listed = length
        .as_ref()
        .and_then(|r| r.verbatim.clone())
        .unwrap_or_default();
    let (outside, others) = split_outside_alphabet(
        read,
        unreadable.iter().filter(|n| {
            !listed
                .lines()
                .any(|l| l.starts_with(&format!("string {n}:")))
        }),
    );
    let mut hint = String::new();
    if !others.is_empty() {
        hint = format!(
            "\n\nstring{} {} could not be read: more than 4 characters differ from what \
             was engraved.",
            if others.len() == 1 { "" } else { "s" },
            others.join(", ")
        );
    }
    if !outside.is_empty() {
        let plates = if outside.len() == 1 {
            "that plate"
        } else {
            "those plates"
        };
        hint = format!(
            "{hint}\n\n{}. Read {plates} again.",
            outside_alphabet_verdict(&outside)
        );
    }
    if let Some(r) = &length {
        hint = format!("{hint}\n\n{}", r.verdict);
    }
    let mut refusal = set_failure(verb, e, &hint);
    if let Some(r) = length {
        refusal.remedy = r.remedy;
        refusal.verbatim = r.verbatim;
    }
    refusal
}

fn set_failure(verb: &str, e: &mt_codec::Error, stack_hint: &str) -> Refusal {
    // `repair` was not asked to verify anything: its verdict says what it
    // could not do (a partial set's lengths, mixed sets, differing copies).
    let verdict = if verb == "repair" {
        "the strings do not form a set mt can repair"
    } else {
        "the set does not verify"
    };
    Refusal::new(
        Exit::INVALID,
        verb,
        "§1.1",
        verdict,
        format!("{e}{stack_hint}"),
    )
}

/// §1.1's last check: **the reassembled transaction must re-derive the id every
/// chunk header carries.**
///
/// It was the one check in §1.1's list with no code behind it, and `verify`
/// printed *"transaction re-derives"* on every run without ever deriving it.
/// Two independent reviews found it from opposite directions — one by reading
/// the spec against the code, one by FORGING the exact state it defends
/// against: valid checksums, intact headers, wrong payload. With the check
/// absent, `verify` passed that set and `decode` emitted the wrong
/// transaction's broadcastable hex.
///
/// **This is what makes recovery decidable**, and the plan leaned on it when it
/// ruled bespoke header-corruption tests a won't-fix: past the `t = 4` budget a
/// recoverer can disregard headers entirely and search orderings, *with the
/// content id validating the result*.
///
/// **It covers every byte.** The set number is taken from the wtxid, so damage
/// inside a signature changes it too. Two limits stay: a wrong set passes about
/// once in a million (20 bits), and a right set says nothing about whether the
/// signatures were good when they were engraved (`Node::signatures` does).
pub fn content_id_guard(
    bytes: &[u8],
    chunks: &[mt_codec::DecodedChunk],
    verb: &str,
) -> Result<(), Refusal> {
    let expected = chunks[0].header.chunk_set_id;
    let (tx, used) = tx_partial(bytes, verb, Subject::Set)?;
    let derived = pipeline::content_id_from_wtxid_display(&tx.compute_wtxid().to_string())
        .map_err(|e| {
            Refusal::new(
                Exit::INTERNAL,
                verb,
                "§1.1",
                "cannot derive the content id",
                format!("{e}"),
            )
        })?;
    if derived == expected {
        // Content id first (a mismatch is the louder fault); bytes left after
        // the transaction are refused only once the id has matched (bh-mt-I1).
        return set_end_guard(bytes.len(), used, verb);
    }

    // THE MARGIN REPORT IS ALREADY THE SUSPECT LIST. Miscorrection risk rises
    // with corrections applied: a chunk that needed none is almost certainly
    // intact, and the one that spent its whole budget is the one most likely to
    // have spent more than it had. Ordering is the entire value -- "something is
    // wrong somewhere in 1,242 characters" leaves the operator with a pile of
    // steel and nowhere to start.
    let mut ranked: Vec<&mt_codec::DecodedChunk> =
        chunks.iter().filter(|c| c.corrected > 0).collect();
    ranked.sort_by(|a, b| b.corrected.cmp(&a.corrected));

    let mut list = String::new();
    {
        use core::fmt::Write as _;
        for (n, c) in ranked.iter().enumerate() {
            let tag = if n == 0 { "   <-- most suspect" } else { "" };
            let _ = writeln!(
                list,
                "  chunk {:>3}   {} of 4 symbols corrected{tag}",
                c.header.index + 1,
                c.corrected
            );
        }
        let clean = chunks.len() - ranked.len();
        if clean > 0 {
            let _ = write!(
                list,
                "The other {clean} chunk{} needed no correction and {} almost \
                 certainly right.",
                if clean == 1 { "" } else { "s" },
                if clean == 1 { "is" } else { "are" }
            );
        }
    }

    let mechanism = "These strings do not add up to the transaction they name. The set \
         number in each string covers every byte, signatures included. The likeliest \
         cause is MIS-CORRECTION: a string had more than 4 wrong characters, and mt \
         repaired it into a whole string that is not what you engraved. A string \
         cannot show this about itself.\n\
         \n\
         The rarer cause is a string from another transaction, or from another \
         signing of this one, whose set number happens to be the same (about 1 in \
         a million). mt cannot tell the two apart, and your action is the same \
         either way.";

    let ranked_block = if ranked.is_empty() {
        None
    } else {
        Some(list.clone())
    };
    let remedy = if ranked.is_empty() {
        // No chunk was corrected, so miscorrection is not the explanation and
        // there is no ranking to offer. Saying so beats an empty list.
        "No string needed a correction this time. A string may have been put right \
         into a wrong one before it was cut or typed, or the strings are from mt \
         0.6.0 or older. Read every string from the first plates again, and check \
         that they are of one engraving."
            .to_string()
    } else {
        "Most likely first — re-type these from the steel, in this order:".to_string()
    };

    let refusal = Refusal::new(
        Exit::INVALID,
        verb,
        "§1.1",
        format!(
            "{} chunks, set {expected:#07x}, every checksum holds, but the \
             transaction re-derives {derived:#07x}",
            chunks.len()
        ),
        mechanism,
    )
    .with_remedy(remedy);
    Err(match ranked_block {
        Some(b) => refusal.with_verbatim(b),
        None => refusal,
    })
}

/// §10.10: **a txid is recognisable as such, so say so.**
///
/// 64 hex characters is a transaction ID, not a transaction — and it is an easy
/// thing to reach for, because it is what a block explorer shows and what `mt`
/// itself prints in its `TX` row. Without this it fell through to "the bytes
/// are valid hex but do not parse as a transaction", which is true and sends
/// the operator to look at the wrong thing entirely.
fn txid_paste_guard(raw: &[u8], verb: &str) -> Result<(), Refusal> {
    let text: String = core::str::from_utf8(raw)
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    // The `0x` that `sniff` allows in front of hex names the same txid, and Bitcoin
    // Core refuses it there.
    let bare = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X"));
    let leave_out = if bare.is_some() {
        "Leave out the 0x in front: bitcoin-cli does not take it.\n\n"
    } else {
        ""
    };
    let text = bare.unwrap_or(&text);
    if text.len() != 64 || !text.chars().all(|c| c.is_ascii_hexdigit()) {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::INVALID,
        verb,
        "§10.10",
        "this is a transaction ID (64 hex characters), not a transaction",
        "A txid NAMES a transaction; it does not contain one. mt engraves the \
         transaction itself — the bytes a node would broadcast — because a txid \
         is useless to a recoverer holding steel and no chain.\n\
         \n\
         mt prints the txid in its own TX row, which is probably where this came \
         from.",
    )
    .with_remedy(if verb == "decode" || verb == "verify" {
        format!(
            "{leave_out}`mt {verb}` reads the mt1 strings from the plates, not a transaction. \
             To look at the transaction this txid names, fetch it with \
             `bitcoin-cli getrawtransaction <txid>` (a confirmed one needs a node with \
             -txindex, or the block hash after `false`) and pass that to `mt inspect`."
        )
    } else {
        format!(
            "{leave_out}Fetch the transaction: `bitcoin-cli getrawtransaction <txid>` (a \
             confirmed one needs a node with -txindex, or the block hash after `false`), \
             then pass that. If you have not broadcast yet, put the PSBT in tx.psbt, as \
             base64 on one line, run this instead and pass the value of its `hex` field \
             (present once it shows `\"complete\": true`):\n\n\
             bitcoin-cli -stdin finalizepsbt < tx.psbt"
        )
    }))
}

/// §10.10, R10: `--json` asks for the report as a document, `--quiet` for no
/// report. Called from `decode` only; `inspect` and `verify` refuse `--quiet`
/// first (R11).
fn json_quiet_guard(json: bool, quiet: bool, verb: &str) -> Result<(), Refusal> {
    if !(json && quiet) {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::USAGE,
        verb,
        "§10.10",
        "--json and --quiet contradict each other",
        "`--json` asks for the inspection report as a document and `--quiet` asks \
         for no report; mt refuses rather than silently ignoring one.",
    )
    .with_remedy(
        "Drop `--quiet` for the JSON report on stderr, or drop `--json` for the hex alone.",
    ))
}

/// §10.10, T12 (I11): `--transaction` compares a set of mt1 strings against a transaction,
/// and only `verify` does that. On `decode` and `inspect` the flag was accepted
/// and the file never opened; whatever the path (missing, unreadable, matching)
/// it is refused here, before any input is read.
fn transaction_unsupported_guard(
    transaction: Option<&std::path::Path>,
    verb: &str,
) -> Result<(), Refusal> {
    if transaction.is_none() {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::USAGE,
        verb,
        "§10.10",
        format!("--transaction has no meaning for `{verb}`"),
        format!(
            "`--transaction` compares a set of mt1 strings against a transaction by its full txid, \
             and only `verify` makes that comparison. `{verb}` would accept the flag \
             and never open the file, so a caller would take the transaction as checked \
             when nothing compared it.\n\
             \n\
             mt refuses rather than accepting the flag and ignoring it."
        ),
    )
    .with_remedy(
        "Run `mt verify --transaction <path> --in <set>` with the mt1 strings, or drop `--transaction`.",
    ))
}

/// §10.10: `--offline` says never ask a node and a named `--bitcoin-cli`
/// says the node is required (R9). Both on one command line contradict each
/// other, judged without reading anything: usage (64).
fn offline_with_bitcoin_cli_guard(offline: bool, named: bool, verb: &str) -> Result<(), Refusal> {
    if !(offline && named) {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::USAGE,
        verb,
        "§10.10",
        "--offline and --bitcoin-cli contradict each other",
        "`--offline` tells mt never to ask a node, and naming `--bitcoin-cli` tells \
         it the node is required. mt cannot do both, and will not pick one.",
    )
    .with_remedy(
        "Drop `--bitcoin-cli` to run without a node, or drop `--offline` to ask the \
         node you named.",
    ))
}

/// FIX_stdio_contract D3: `--in` names a path, meaning it is present and not
/// exactly `-` (`--in -` is stdin, and `--in - -` is `stdin_once_guard`'s).
fn in_names_path(path: &Option<std::path::PathBuf>) -> bool {
    path.as_deref()
        .is_some_and(|p| p != std::path::Path::new("-"))
}

/// FIX_stdio_contract D1: the stdin places of a command (`--in -`, each
/// positional `-`, the implied input, `--transaction -`), judged from the
/// parsed flags and the raw `argv` (for the positional ordinals).
/// `transaction` is passed for `verify` only.
fn j2_places(
    verb: &str,
    in_flag: Option<&std::path::Path>,
    transaction: Option<&std::path::Path>,
    has_material: bool,
    argv: &[String],
) -> Vec<String> {
    let dash = std::path::Path::new("-");
    let ordinals = crate::stdio_contract::positional_dash_ordinals(
        argv.get(2..).unwrap_or_default(),
        &value_options(verb),
    );
    let transaction_dash = transaction == Some(dash);
    // The strings come from stdin by default only when nothing else names
    // them: no `--in`, no positional `-`, no argument material.
    let implicit = transaction_dash && in_flag.is_none() && ordinals.is_empty() && !has_material;
    crate::stdio_contract::stdin_places(
        in_flag == Some(dash),
        &ordinals,
        implicit,
        transaction_dash,
    )
}

/// The process's own argv, converted lossily (as `main` reads it).
fn process_argv() -> Vec<String> {
    std::env::args_os()
        .map(|a| a.to_string_lossy().into_owned())
        .collect()
}

/// `j2_places` for the three reading verbs, which share `ReadArgs`.
fn read_args_places(verb: &str, a: &ReadArgs, has_material: bool) -> Vec<String> {
    j2_places(
        verb,
        a.r#in.as_deref(),
        if verb == "verify" {
            a.transaction.as_deref()
        } else {
            None
        },
        has_material,
        &process_argv(),
    )
}

/// §10.10, §6j J2 (FIX_stdio_contract D1-D3): stdin is read once. Two or more
/// stdin places in one command are refused (64) before anything is read. The
/// first two are named; the texts hold flag names, ordinals and `-` only.
fn stdin_once_guard(verb: &str, places: &[String]) -> Result<(), Refusal> {
    let [a, b, ..] = places else {
        return Ok(());
    };
    let (mechanism, remedy) = if b == "--transaction" {
        (
            "The strings and the transaction would both come from standard input, and mt \
             reads standard input once, to its end: the second reader would find it empty.",
            "Name one of them as a file: --in FILE for the strings, with no `-` beside it, \
             or --transaction FILE for the transaction.",
        )
    } else {
        (
            "Both name standard input, and mt reads standard input once, to its end: a \
             second reader would find it empty.",
            "Give `-` once.",
        )
    };
    Err(Refusal::new(
        Exit::USAGE,
        verb,
        "§10.10",
        format!("{a} and {b} both read stdin, and stdin can be read once"),
        mechanism,
    )
    .with_remedy(remedy))
}

/// §6j J1 / FIX_in_dash_stdin D1: `--in -` (exactly `-`) is the standard-input
/// channel, so it is rewritten to "no `--in`, `-` given" and every rule of the
/// `-` form applies. Any other value, `./-` included, is a path. Runs right
/// after `in_with_dash_guard` and `stdin_once_guard` (FIX_stdio_contract D3:
/// `--in - -` is two stdin readers, the latter's refusal, not the former's).
/// Returns true when it rewrote.
pub fn in_dash_to_stdin(path: &mut Option<std::path::PathBuf>) -> bool {
    if path.as_deref() == Some(std::path::Path::new("-")) {
        *path = None;
        true
    } else {
        false
    }
}

/// §10.10, T13 (I12): `--in <path>` together with the positional `-` names two
/// inputs; the file used to win and stdin was silently ignored.
pub fn in_with_dash_guard(has_in: bool, dash: bool, verb: &str) -> Result<(), Refusal> {
    if !(has_in && dash) {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::USAGE,
        verb,
        "§10.10",
        "--in and `-` name two different inputs",
        "`--in` names a file and `-` names standard input, and mt reads exactly one \
         input. Picking either one silently could give you the answer for the input \
         you did not mean, at exit 0.\n\
         \n\
         mt refuses rather than choosing for you.",
    )
    .with_remedy("Drop every `-` to read the file, or remove `--in FILE` and keep one `-` for standard input."))
}

/// §10.10, R11: `inspect` and `verify` have no report to suppress; their
/// output is their report.
fn quiet_unsupported_guard(quiet: bool, verb: &str) -> Result<(), Refusal> {
    if !quiet {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::USAGE,
        verb,
        "§10.10",
        format!("--quiet has no meaning for `{verb}`"),
        format!("{verb}'s output is its report; mt refuses rather than print it anyway."),
    )
    .with_remedy("Drop `--quiet`."))
}

/// A legend field is one line of the plate. A line break in it forges a second
/// legend line, and another control character can rewrite what the terminal
/// shows. The value is not printed back.
fn one_line_guard(flag: &str, value: Option<&str>, verb: &str) -> Result<(), Refusal> {
    let Some(v) = value else { return Ok(()) };
    if !v
        .chars()
        .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
    {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::USAGE,
        verb,
        "§10.10",
        format!("{flag} must be one line; it holds a line break or another control character."),
        "",
    )
    .with_purge_if(validate::dense_value(v)))
}

/// A flag that cannot work must REFUSE, not sit there inert.
///
/// `--json` is meaningful on the two verbs that PRINT A REPORT (`inspect` and
/// `decode`). On `encode` and `verify` there is no report to serialise —
/// `encode`'s stdout is the strings and `verify`'s output is a verdict — so the
/// flag has nothing to do.
///
/// **Doing nothing quietly is the defect, not the absence of the feature.** A
/// caller who asks for machine output and receives prose with exit 0 will parse
/// *something* out of it. Refusing tells them at once, in the only place they
/// are looking.
fn json_unsupported_guard(json: bool, verb: &str) -> Result<(), Refusal> {
    if !json {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::USAGE,
        verb,
        "§10.10",
        format!("--json has no meaning for `{verb}`"),
        "`--json` serialises the inspection REPORT, and this verb does not print \
         one: `encode`'s stdout is the mt1 strings themselves, and `verify` \
         answers with a verdict and a margin report.\n\
         \n\
         mt refuses rather than accepting the flag and ignoring it — a caller who \
         asks for machine output and gets prose with exit 0 will parse something \
         out of the prose.",
    )
    .with_remedy("Use `mt inspect --json` or `mt decode --json` for the report."))
}

/// A transaction's txid in display form.
///
/// Named rather than inlined because §8.5's guard and the report must ask about
/// **the same** txid — and the one thing that must never be used here is the
/// double-SHA of the engraved bytes, which is the *wtxid* for any segwit
/// transaction.
fn txid_of(tx: &bitcoin::Transaction) -> String {
    tx.compute_txid().to_string()
}

/// Parse one PSBT from the front of `bytes`; returns it and the bytes it used.
fn psbt_exact(bytes: &[u8]) -> Result<(bitcoin::Psbt, usize), bitcoin::psbt::Error> {
    let mut cur = bytes;
    let psbt = bitcoin::Psbt::deserialize_from_reader(&mut cur)?;
    Ok((psbt, bytes.len() - cur.len()))
}

/// Whose bytes a transaction parse reads: the holder's input, or a set's.
#[derive(Clone, Copy)]
enum Subject {
    Input,
    Set,
}

/// bh-mt-I1, recovery half: the reassembled bytes must END with the transaction.
fn set_end_guard(total: usize, used: usize, verb: &str) -> Result<(), Refusal> {
    if used == total {
        return Ok(());
    }
    let n = total - used;
    Err(Refusal::new(
        Exit::INVALID,
        verb,
        "§1.1",
        format!(
            "the reassembled bytes continue for {n} byte{} after the end of the transaction",
            if n == 1 { "" } else { "s" }
        ),
        format!(
            "Every checksum held and the strings reassemble, but the bytes are one \
             complete transaction ({used} byte{}) followed by {n} more. mt encode \
             never writes bytes after the transaction, so these strings were not \
             made by mt encode from one transaction. mt will not print or vouch \
             for a transaction while bytes it cannot account for ride along.",
            if used == 1 { "" } else { "s" }
        ),
    )
    .with_remedy(
        "Find out which tool made these strings before trusting anything \
         recovered from them.",
    ))
}

fn end_guard(subject: Subject, total: usize, used: usize, verb: &str) -> Result<(), Refusal> {
    match subject {
        Subject::Input => input::tx_end_guard(total, used, verb),
        Subject::Set => set_end_guard(total, used, verb),
    }
}

/// Decode raw bytes into a transaction, with a refusal that names the problem.
fn decode_tx(bytes: &[u8], verb: &str, subject: Subject) -> Result<bitcoin::Transaction, Refusal> {
    let (tx, used) = bitcoin::consensus::encode::deserialize_partial::<bitcoin::Transaction>(bytes)
        .map_err(|e| {
            // Raw hex given to `encode` or `inspect`: no string was read, so the
            // fault is the input's, as in `txid_partial`.
            if matches!(subject, Subject::Input) {
                return Refusal::new(
                    Exit::INVALID,
                    verb,
                    "§1.1",
                    "the supplied transaction does not parse",
                    "The input is valid hex but is not a whole transaction. It may be cut short.",
                )
                .with_remedy("Give the signed transaction, as raw hex or as a finalized PSBT.");
            }
            Refusal::new(
                Exit::INVALID,
                verb,
                "§8.2e",
                "the reassembled bytes are not a Bitcoin transaction",
                format!(
                    "The strings reassembled cleanly, but the result does not parse: \
                 {e}. Every checksum held, so this is not miscut steel — it is \
                 more likely a chunk from a different set."
                ),
            )
        })?;
    end_guard(subject, bytes.len(), used, verb)?;
    Ok(tx)
}

/// Parse `--input-value <index>:<amount>`.
///
/// **Per input, never a total.** A supplied total has two readings — "this IS
/// the input sum" and "this is ADDED to the bound inputs" — that differ by a
/// whole input, and which one an implementer picked would decide whether §8.2b's
/// refusals fire at all.
///
/// **The amount is parsed as a DECIMAL STRING into satoshis, never through
/// `f64`.** The previous version did `s.parse::<f64>()` then
/// `(btc * 100_000_000.0).round() as u64`, and an adversarial review found the
/// hole by typing what a person mistypes: `--input-value 0:inf` **panicked**,
/// and `0:1e30` panicked with it. `-5` and `NaN` did not panic — worse, they
/// produced a silent nonsense value that tripped §8.2b for the wrong reason, so
/// the operator got a refusal about their outputs when the fault was their
/// input.
///
/// Parsing the string also gives the honest refusal for `0:1.234567891`: nine
/// decimal places is not a satoshi amount, and rounding it silently is how a
/// wrong number gets engraved.
fn parse_input_values(raw: &[String]) -> Result<Vec<(u32, u64)>, Refusal> {
    raw.iter()
        .map(|s| {
            // §8.2f (L1 review r3 I-1): no index and amount hold 37 letters
            // and digits (`4294967295:21000000.00000000` is 26), so a dense
            // value is refused whole, named by position, before any part of
            // it is printed.
            if let Some(named) = validate::dense_name("--input-value", s) {
                return Err(Refusal::new(
                    Exit::INVALID,
                    "encode",
                    "§8.2c",
                    format!("{named} is not <index>:<amount>"),
                    "Values are supplied PER INPUT, as `--input-value 0:0.05`. A \
                     single total is not accepted: it has two readings that differ \
                     by a whole input.",
                )
                .with_purge_if(true));
            }
            let (i, v) = s.split_once(':').ok_or_else(|| {
                Refusal::new(
                    Exit::INVALID,
                    "encode",
                    "§8.2c",
                    format!("--input-value {s:?} is not <index>:<amount>"),
                    "Values are supplied PER INPUT, as `--input-value 0:0.05`. A \
                     single total is not accepted: it has two readings that differ \
                     by a whole input.",
                )
            })?;
            let idx: u32 = i.parse().map_err(|_| {
                Refusal::new(
                    Exit::INVALID,
                    "encode",
                    "§8.2c",
                    format!("--input-value index {i:?} is not a number"),
                    "The index is the input's position, counting from 0.",
                )
            })?;
            Ok((idx, parse_btc(v)?))
        })
        .collect()
}

/// §1.1e: the separator must be something the READING side strips.
///
/// `read_strings` strips whitespace within a line (never a newline, which ends
/// a string; one shared predicate, `is_grouping_whitespace`), so a separator of
/// any other kind lands on **stdout** — the stream the operator engraves — and mt's
/// own verbs then refuse the result. The sequence that makes it expensive:
/// choose `-`, cut nine plates over several hours, type them back, and find
/// that mt cannot read what mt produced — having been told, by mt, to "verify
/// the ENGRAVING, not this output".
///
/// `encode` and `repair` both print strings to engrave, so both run it, before
/// any input is read.
pub fn separator_guard(size: Option<usize>, sep: &str, verb: &str) -> Result<(), Refusal> {
    let Some(size) = size else { return Ok(()) };
    if size == 0 {
        return Err(Refusal::new(
            Exit::USAGE,
            verb,
            "§1.1e",
            "--group-size must be positive",
            "Omit --group-size for ungrouped output.",
        )
        .with_purge_if(validate::dense_value(sep)));
    }
    if !sep.contains('\n')
        && sep
            .chars()
            .any(|c| c != '\t' && (c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')))
    {
        return Err(Refusal::new(
            Exit::USAGE,
            verb,
            "§1.1e",
            "unsafe control or line break in --separator",
            "Use a space or tab to keep the whole string visible on one line.",
        )
        .with_purge_if(validate::dense_value(sep)));
    }
    if sep.chars().all(read_strings::is_grouping_whitespace) {
        return Ok(());
    }
    // (a) A non-whitespace character gives the existing refusal; (b) a
    // whitespace separator holding a newline gives N1.
    if sep.chars().all(char::is_whitespace) {
        return Err(Refusal::new(
            Exit::USAGE,
            verb,
            "§1.1e",
            validate::dense_name("--separator", sep).map_or_else(
                || format!("--separator {sep:?} contains a newline"),
                |n| format!("{n} contains a newline"),
            ),
            "mt reads strings back one per line: a newline ends a string. A \
             separator containing one cuts every string into pieces on stdout — the \
             stream you engrave — and mt's own verbs then refuse the result.\n\
             \n\
             mt refuses this now rather than after the plates are cut.",
        )
        .with_remedy("Use a space, a tab, or omit --separator (a space is the default).")
        .with_purge_if(validate::dense_value(sep)));
    }
    Err(Refusal::new(
        Exit::USAGE,
        verb,
        "§1.1e",
        validate::dense_name("--separator", sep).map_or_else(
            || format!("--separator {sep:?} is not whitespace"),
            |n| format!("{n} is not whitespace"),
        ),
        "mt strips WHITESPACE when it reads strings back, and nothing else. A \
         separator of any other kind lands on stdout — the stream you engrave — \
         and mt's own verbs then refuse the result: the codec sees it as a data \
         character outside the bech32 alphabet.\n\
         \n\
         mt refuses this now rather than after nine plates are cut.",
    )
    .with_remedy("Use a space, a tab, or omit --separator (a space is the default).")
    .with_purge_if(validate::dense_value(sep)))
}

/// §8.2c: an index naming an input the transaction does not have.
///
/// **Silently ignored**, and the consequence is not cosmetic: a mistyped index
/// means the input the operator MEANT to supply still has no value, so §8.2b's
/// arithmetic silently does not run — no fee check, no inputs-cover-outputs
/// check — and mt prints `FEE UNKNOWN` while they believe they supplied it.
fn input_index_range_guard(asserted: &[(u32, u64)], inputs: usize) -> Result<(), Refusal> {
    let Some((i, _)) = asserted.iter().find(|(i, _)| *i as usize >= inputs) else {
        return Ok(());
    };
    Err(Refusal::new(
        Exit::INVALID,
        "encode",
        "§8.2c",
        format!("--input-value names input {i}, but this transaction has {inputs} input(s)"),
        "Indices count from 0. A value supplied for an input that does not exist \
         is silently no value at all for the input you meant — and §8.2b's fee \
         and balance checks then do not run, while mt prints FEE UNKNOWN as \
         though you had supplied nothing.",
    ))
}

/// §8.2c: an index that names one input twice.
///
/// **Both were silently ignored**, and the consequence is not cosmetic: a
/// mistyped index means the input the operator MEANT to supply still has no
/// value, so §8.2b's arithmetic silently does not run — no fee check, no
/// inputs-cover-outputs check — and `mt` prints `FEE UNKNOWN` while the operator
/// believes they supplied it.
///
/// Checked against the transaction's real input count, which is why it runs
/// after sniffing rather than inside the parser.
fn check_input_value_indices(asserted: &[(u32, u64)], _args: &EncodeArgs) -> Result<(), Refusal> {
    let mut seen = std::collections::BTreeSet::new();
    for (i, _) in asserted {
        if !seen.insert(*i) {
            return Err(Refusal::new(
                Exit::INVALID,
                "encode",
                "§8.2c",
                format!("--input-value names input {i} more than once"),
                "Two values for one input have no defined meaning, and taking \
                 either silently would decide the fee. mt does not choose.",
            ));
        }
    }
    Ok(())
}

/// Satoshis as BTC, for messages composed here.
fn fmt_btc(sats: u64) -> String {
    format!("{}.{:08} BTC", sats / 100_000_000, sats % 100_000_000)
}

/// A BTC amount as a decimal string, in satoshis.
///
/// Accepts `<digits>` or `<digits>.<1..=8 digits>`, and nothing else — no sign,
/// no exponent, no `inf`, no `NaN`, no ninth decimal place.
fn parse_btc(v: &str) -> Result<u64, Refusal> {
    let bad = |why: &str| {
        Refusal::new(
            Exit::INVALID,
            "encode",
            "§8.2c",
            format!("--input-value amount {v:?} is not a BTC amount"),
            format!(
                "{why} An amount is plain decimal BTC with at most 8 places — \
                 `0.05000000`, `1`, `21000000`. mt does not accept a sign, an \
                 exponent, or a value it would have to round: the fee absorbs \
                 every error in an input value, in full."
            ),
        )
    };
    let (whole, frac) = match v.split_once('.') {
        Some((w, f)) => (w, f),
        None => (v, ""),
    };
    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad("That is not a decimal number."));
    }
    if !frac.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad("The fractional part is not digits."));
    }
    if frac.len() > 8 {
        return Err(bad(&format!(
            "It has {} decimal places; a satoshi is the eighth.",
            frac.len()
        )));
    }
    let whole: u64 = whole
        .parse()
        .map_err(|_| bad("The whole part is too large."))?;
    let mut sats = whole
        .checked_mul(100_000_000)
        .ok_or_else(|| bad("The whole part is too large."))?;
    if !frac.is_empty() {
        let scale = 10u64.pow((8 - frac.len()) as u32);
        let f: u64 = frac
            .parse()
            .map_err(|_| bad("The fractional part is not a number."))?;
        sats = sats
            .checked_add(f * scale)
            .ok_or_else(|| bad("The amount is too large."))?;
    }
    // 21,000,000 BTC is every satoshi that will ever exist. A larger value is
    // not a mistake mt should carry into a fee calculation.
    const MAX_SATS: u64 = 21_000_000 * 100_000_000;
    if sats > MAX_SATS {
        return Err(bad("It exceeds 21,000,000 BTC, the entire supply."));
    }
    Ok(sats)
}

#[cfg(test)]
mod tests {
    use super::{blocks, mt1_prefixed, strings_subject, write_out_file_to};

    /// FIX_stdio_contract D11: the replace line's program name is the first
    /// word of the surface. Only the prefixes are asserted: under a long TMPDIR
    /// an absolute tempdir path is a dense value, which D12 names by position.
    #[test]
    fn replaced_line_prefix_follows_surface() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("r.txt");
        std::fs::write(&p, "old").unwrap();
        let mut err = Vec::new();
        write_out_file_to(
            &p,
            "x\n",
            blocks::Form::Strings,
            blocks::Writer::Encode,
            "mt encode",
            &mut err,
        )
        .unwrap();
        let s = String::from_utf8(err).unwrap();
        assert!(s.starts_with("mt: replaced "), "{s}");
        let mut err = Vec::new();
        write_out_file_to(
            &p,
            "x\n",
            blocks::Form::Strings,
            blocks::Writer::Repair,
            "mnemonic repair",
            &mut err,
        )
        .unwrap();
        let s = String::from_utf8(err).unwrap();
        assert!(s.starts_with("mnemonic: replaced "), "{s}");
        let q = d.path().join("new.txt");
        let mut err = Vec::new();
        write_out_file_to(
            &q,
            "x\n",
            blocks::Form::Strings,
            blocks::Writer::Encode,
            "mt encode",
            &mut err,
        )
        .unwrap();
        let s = String::from_utf8(err).unwrap();
        assert!(!s.contains(": replaced "), "{s}");
    }

    /// §3.2 item 8: the copied toolkit predicate, its seven rows.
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

    /// P5 M-5 and review r1 I1 -- the inspect routing predicate, pinned
    /// directly. A unit test rather than a CLI one on purpose: constructing a
    /// base64 PSBT that is BOTH valid and contains "mt1" is fixture gymnastics,
    /// and the defect is entirely in this predicate.
    #[test]
    fn strings_subject_admits_recoverable_sets_only() {
        assert!(strings_subject("mt1qqqqq"));
        assert!(
            strings_subject("  \n mt1qqqqq"),
            "operators paste with leading whitespace"
        );
        assert!(strings_subject("MT1QQQQQ"), "case-folded");
        assert!(strings_subject("mt 1q qq"), "grouped");
        assert!(
            strings_subject("qqqq\nmt1qq"),
            "elided first line, via its second line"
        );
        assert!(strings_subject("mtlqqqq"));
        assert!(strings_subject("mtiqqqq"));

        // THE DEFECT: base64's alphabet contains m, M, t, T and 1, so a PSBT
        // body turns up the substring by chance. `mt1` inside a line is not a
        // set.
        assert!(!strings_subject("cHNidP8BAHsCAAAAmt1AAAAA"));
        assert!(!strings_subject(
            "{\n \"psbt\": \"cHNidP8BAHUCAAAAmt1AAAAA\"\n}"
        ));
        assert!(!strings_subject("HNidP8BAHUCAAAAmt1AAAAA"));
        assert!(!strings_subject("hello"));
        assert!(!strings_subject("abababa"));
        assert!(!strings_subject(""), "empty stays on the strings path");
    }
}
