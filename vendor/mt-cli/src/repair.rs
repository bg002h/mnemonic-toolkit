//! `mt repair` as a library call (mnemonic-toolkit `design/SPEC_repair_move.md`
//! §1.1): the code `mt repair` runs, for `mnemonic repair --mt1` to run in its
//! own process.
//!
//! [`run`] is `SPEC_mt_v0_1.md` decision 1f, unchanged. What the binary keeps
//! in statics (the exit bits it has noted, whether stdout has failed, the
//! first write error) is per call here, so two calls in one process share
//! nothing but the mark that a program may set with [`set_argv_warned`]. The facts the binary's pre-main probe measures arrive in
//! [`RepairIo`] as values, and the caller prints the one write-failure line,
//! under its own name, after everything else ([`RepairOutcome`]).
//!
//! The same-file and world-readable guards look at the process's own fds 0
//! and 1, as they do in `mt`: the stdin and stdout given here must be those
//! streams whenever the request reads stdin or writes stdout.

use std::io::{Read, Write};
use std::path::PathBuf;

use crate::cli::{
    content_id_guard, explain_failure, in_with_dash_guard, input_endpoint, margin_report,
    read_input_bytes_from, render, separator_guard, set_notices, transliteration_notices,
    write_out_file_to,
};
use crate::exit::Exit;
use crate::refusal::Refusal;
use crate::{blocks, read_strings, validate};
use mt_codec::string_layer::pipeline;

pub use crate::refusal::set_argv_warned;

/// The self-name `mt` itself passes.
pub const MT_REPAIR: &str = "mt repair";

/// What one `repair` run is asked to do: `mt repair`'s parsed flags, the
/// material the argv override admitted, and the name the run speaks as.
///
/// Neither `Clone` nor a derived `Debug` (L1 review r1 M2): `material` is
/// bearer strings, so [`run`] takes the request by value and moves it, and
/// `Debug` prints its length only. mt wipes no buffer (it does not use
/// `zeroize`), so the material is freed, not scrubbed, when the run ends.
#[non_exhaustive]
pub struct RepairRequest {
    /// `--in <PATH>`: read the strings from a file. `None` reads stdin.
    pub input: Option<PathBuf>,
    /// The `-` positional: stdin, named. Refused together with `--in` (64).
    pub stdin_dash: bool,
    /// `--out <PATH>`: write the corrected strings to a file created 0600,
    /// which overwrites. `None` writes stdout.
    pub out: Option<PathBuf>,
    /// `--elide-prefix`: elide every chunk but chunk 1, by chunk number.
    pub elide_prefix: bool,
    /// `--group-size <N>`.
    pub group_size: Option<usize>,
    /// `--separator <S>`: horizontal whitespace only; a tab is allowed, no
    /// control character or line break (64 otherwise). Not judged when
    /// `group_size` is `None` or `Some(0)`.
    pub separator: String,
    /// `--allow-world-readable`: proceed though stdout is a world-readable
    /// file (§8.2h).
    pub allow_world_readable: bool,
    /// What `--allow-argv-secret` admitted, already stripped from argv: the
    /// bytes `--in` would have read, one string per line.
    pub material: Option<Vec<u8>>,
    /// The name the run speaks as, `<program> repair`: [`MT_REPAIR`], or
    /// `"mnemonic repair"`. It leads the notice and heads each refusal (the
    /// program is the part before ` repair`); every other line, `mt repair`
    /// inside a refusal's explanation and "mt read", "mt verify" included,
    /// stays as `mt` prints it (`SPEC_mt_v0_1.md` 1f).
    pub self_name: &'static str,
}

/// `<N bytes>`: what a request's `Debug` shows of its material.
struct ByteCount(usize);
impl core::fmt::Debug for ByteCount {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "<{} bytes>", self.0)
    }
}

impl core::fmt::Debug for RepairRequest {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("RepairRequest")
            .field("input", &self.input)
            .field("stdin_dash", &self.stdin_dash)
            .field("out", &self.out)
            .field("elide_prefix", &self.elide_prefix)
            .field("group_size", &self.group_size)
            .field("separator", &self.separator)
            .field("allow_world_readable", &self.allow_world_readable)
            .field(
                "material",
                &self.material.as_ref().map(|m| ByteCount(m.len())),
            )
            .field("self_name", &self.self_name)
            .finish()
    }
}

impl RepairRequest {
    /// `mt repair` with no flags (stdin, stdout, the separator `" "`), speaking
    /// as `self_name`.
    #[must_use]
    pub fn new(self_name: &'static str) -> Self {
        Self {
            input: None,
            stdin_dash: false,
            out: None,
            elide_prefix: false,
            group_size: None,
            separator: " ".to_string(),
            allow_world_readable: false,
            material: None,
            self_name,
        }
    }
}

/// What the caller measured about its stdout before anything was written.
///
/// Every field is required and there is no `Default` (L1 review r1 M3): a
/// caller that forgot the probe would get std's EBADF-as-success on a closed
/// fd 1 and lose the output at exit 0, so it has to say what it measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StdoutFacts {
    /// stdout is a terminal (no bearer warning, no world-readable check).
    pub is_terminal: bool,
    /// fd 1 was closed at exec, from the caller's own pre-main probe. Nothing
    /// is written to stdout; the first write records EBADF.
    pub closed_at_start: bool,
    /// fd 1 is open but not writable (`fcntl(F_GETFL)`, measured before any
    /// write). Treated as `closed_at_start` is.
    pub read_only: bool,
}

/// The streams one run uses, and what the caller measured about stdout
/// before anything was written.
#[non_exhaustive]
pub struct RepairIo<'a> {
    /// Read when the request names neither `--in` nor admitted material.
    pub stdin: &'a mut dyn Read,
    /// The raw process stdout. Each write is flushed and checked; after the
    /// first failure nothing more is written.
    pub stdout: &'a mut dyn Write,
    /// Notices, warnings and refusals. A failed stderr write is ignored.
    pub stderr: &'a mut dyn Write,
    /// What the caller measured about stdout.
    pub facts: StdoutFacts,
}

impl<'a> RepairIo<'a> {
    /// These streams, and what the caller measured about stdout.
    pub fn new(
        stdin: &'a mut dyn Read,
        stdout: &'a mut dyn Write,
        stderr: &'a mut dyn Write,
        facts: StdoutFacts,
    ) -> Self {
        Self {
            stdin,
            stdout,
            stderr,
            facts,
        }
    }
}

/// How a run ended.
#[derive(Debug)]
#[non_exhaustive]
pub struct RepairOutcome {
    /// The whole exit status (exit-code spec §3): the refusal's class or 0,
    /// plus REPAIRED (16) once every check passed, plus IO (32) once if a
    /// write failed. Usage (64) never combines.
    pub code: u8,
    /// The first failed stdout or `--out` write, other than a closed pipe.
    /// The caller prints `<name>: cannot write the output: <this>` as the
    /// last stderr line; [`run`] prints no such line.
    pub write_error: Option<std::io::Error>,
}

/// Run `mt repair` (decision 1f) once.
///
/// **REPAIRED (16) is noted only after every check has passed.** A refusal
/// after a correction is 2 alone, never 18: `repair` prints nothing then, and
/// exit-code spec R1 exempts it from "16 survives a later failure". `verify`
/// notes 16 before its content-id check; this verb must not.
///
/// Everything about the OUTPUT channel is judged before a byte of input is
/// read: the separator (64), the same file as input and output (8), and a
/// world-readable stdout file (8). The output is bearer strings to engrave, so
/// these are `encode`'s rules, not `decode`'s warnings.
pub fn run(mut req: RepairRequest, io: &mut RepairIo<'_>) -> RepairOutcome {
    let mut call = Call {
        io,
        noted: Exit::OK,
        closed: false,
        write_error: None,
    };
    // Moved, never copied: the request's only other owner is gone.
    let material = req.material.take();
    let outcome = match repair(&req, material, &mut call) {
        Ok(()) => Exit::OK,
        Err(mut refusal) => {
            // The self-name goes in BEFORE the text is wrapped, and only in
            // the header (L1 review r1 M1).
            refusal.prog = req
                .self_name
                .strip_suffix(" repair")
                .unwrap_or(req.self_name)
                .to_string();
            // A command to follow as printed is this program's own.
            if req.self_name != MT_REPAIR {
                refusal.verbatim = refusal
                    .verbatim
                    .map(|v| v.replace("| mt repair", &format!("| {} --mt1", req.self_name)));
            }
            let _ = call.io.stderr.write_all(refusal.to_string().as_bytes());
            refusal.class
        }
    };
    let mut code = outcome;
    if outcome != Exit::USAGE {
        code |= call.noted;
    }
    if call.write_error.is_some() {
        code |= Exit::IO;
    }
    RepairOutcome {
        code: code.to_exit_code(),
        write_error: call.write_error,
    }
}

/// One run's state: what `out.rs` keeps in statics for the binary.
struct Call<'r, 'a> {
    io: &'r mut RepairIo<'a>,
    noted: Exit,
    closed: bool,
    write_error: Option<std::io::Error>,
}

impl Call<'_, '_> {
    /// `out::stdout_write`, per call: write and flush, and after the first
    /// failure write nothing.
    fn stdout_write(&mut self, text: &str) {
        if self.closed {
            return;
        }
        if self.io.facts.closed_at_start || self.io.facts.read_only {
            self.failed(std::io::Error::from_raw_os_error(9));
            return;
        }
        let r = self
            .io
            .stdout
            .write_all(text.as_bytes())
            .and_then(|()| self.io.stdout.flush());
        if let Err(e) = r {
            self.failed(e);
        }
    }

    /// `out::failed`: a closed pipe only stops the output (S1b).
    fn failed(&mut self, e: std::io::Error) {
        self.closed = true;
        if e.kind() != std::io::ErrorKind::BrokenPipe && self.write_error.is_none() {
            self.write_error = Some(e);
        }
    }
}

fn repair(
    req: &RepairRequest,
    material: Option<Vec<u8>>,
    call: &mut Call<'_, '_>,
) -> Result<(), Refusal> {
    const VERB: &str = "repair";
    // `Some(0)` is this library's "no grouping" (`render`): `mnemonic repair
    // --mt1` passes its `--group-size` default of 0 through. `mt`'s own flag
    // refuses 0 in `cli.rs`.
    separator_guard(req.group_size.filter(|&n| n != 0), &req.separator, VERB)?;
    in_with_dash_guard(req.input.is_some(), req.stdin_dash, VERB)?;
    // §6j J1 / FIX_in_dash_stdin D1: `--in -` is the `-` form from here on.
    let mut input = req.input.clone();
    let stdin_dash = crate::cli::in_dash_to_stdin(&mut input) || req.stdin_dash;
    // §8.2i: writing over the typed strings would destroy the record of the
    // damaged plates, which is the evidence if a correction was wrong.
    validate::same_file_guard(
        VERB,
        match req.out.as_deref() {
            Some(p) => mnemonic_io_lib::write::Endpoint::Path(p),
            None => mnemonic_io_lib::write::Endpoint::Stdout,
        },
        input_endpoint(input.as_deref(), material.is_some(), stdin_dash),
        "--in",
    )?;
    // §8.2h where `encode` judges it (stdout redirected), but BEFORE reading,
    // so it is 8 alone.
    let destination =
        mnemonic_io_lib::channel::destination(req.out.is_some(), call.io.facts.is_terminal);
    if destination == mnemonic_io_lib::Destination::Stream {
        validate::world_readable_stdout_guard(
            req.allow_world_readable,
            blocks::Form::Strings,
            VERB,
        )?;
    }

    let bytes = read_input_bytes_from(
        &input,
        material,
        stdin_dash,
        VERB,
        &mut *call.io.stdin,
        &mut *call.io.stderr,
    )?;
    let text = crate::cli::input_text(bytes, VERB)?;
    let read = read_strings::read(&text, VERB)?;
    if let Some(corrected) = corrected_unread(&read, VERB)? {
        let mut notices: Vec<u8> = Vec::new();
        transliteration_notices(&read, &mut notices);
        if !notices.is_empty() && !notices.ends_with(b"\n\n") {
            notices.push(b'\n');
        }
        let _ = call.io.stderr.write_all(&notices);
        // R26: the report. No header is read, so a string is named by its
        // place in the input.
        for (place, k) in &corrected.changed {
            let plural = if *k == 1 { "" } else { "s" };
            let _ = writeln!(
                call.io.stderr,
                "  String {place} of the input was corrected ({k} symbol{plural})."
            );
        }
        let _ = writeln!(
            call.io.stderr,
            "{}: corrected, but {}",
            req.self_name, corrected.refusal
        );
        // No header is read, so no string is known to be the set's first:
        // every one is printed in full.
        if req.elide_prefix {
            let _ = writeln!(
                call.io.stderr,
                "{}: repair: --elide-prefix was not applied; every string is printed in full",
                req.self_name
                    .strip_suffix(" repair")
                    .unwrap_or(req.self_name)
            );
        }
        let elide = vec![false; corrected.strings.len()];
        write_strings(req, call, destination, &corrected.strings, &elide);
        call.noted |= Exit::REPAIRED | Exit::UNVERIFIED | Exit::INVALID;
        return Ok(());
    }
    let set =
        pipeline::decode_partial(&read.strings).map_err(|e| explain_failure(&read, VERB, &e))?;
    partial_unreadable_guard(&set, &read, VERB)?;
    padding_guard(&set.chunks, VERB)?;
    let mut findings = Vec::new();
    // Of the whole transaction, where no string is missing.
    let mut signed_copy = None;
    let mut money = Vec::new();
    if let Some(bytes) = set.bytes() {
        content_id_guard(&bytes, &set.chunks, VERB)?;
        findings = crate::cli::signature_findings(&bytes, &[]);
        if let Ok(tx) = bitcoin::consensus::deserialize::<bitcoin::Transaction>(&bytes) {
            signed_copy = Some(crate::report::signed_copy(&tx));
            money = crate::validate::money_warnings(&tx);
        }
    }

    // Every check passed: only now is the bit noted.
    if set.chunks.iter().any(|c| c.corrected > 0)
        || set.duplicates.iter().any(|d| d.discarded_corrections > 0)
    {
        call.noted |= Exit::REPAIRED;
    }

    // Buffered, so the bearer warning that follows can be set off by a blank
    // line whichever notice came last (a clean partial set ends on
    // `No correction applied.` with none).
    let mut notices: Vec<u8> = Vec::new();
    let _ = write!(notices, "{}", repair_notice(&set, &read, req.self_name));
    transliteration_notices(&read, &mut notices);
    set_notices(&read, &set.duplicates, &set.unreadable, VERB, &mut notices);
    margin_report(&set.chunks, &read, &mut notices);
    if !notices.is_empty() && !notices.ends_with(b"\n\n") {
        notices.push(b'\n');
    }
    // The set number passes a wrong correction 1 time in a million, and a part of a
    // set has no such check. This number shows it, to one who has the plate's.
    if let Some(n) = signed_copy {
        let _ = writeln!(
            notices,
            "SIGNED COPY {n}\n  Compare it with that line on the plate, if there is one. If it differs,\n  \
             these strings are not from that plate, or a string is wrong.\n"
        );
    }
    // Each ends with its own newline; one more sets it off from what follows.
    for w in &money {
        let _ = writeln!(notices, "{w}");
    }
    crate::cli::say_findings(&findings, |_| false, &mut notices);
    let _ = call.io.stderr.write_all(&notices);

    // The canonical strings (each one `is_canonical`, by `padding_guard`), in
    // chunk order, in `encode`'s layout; elided by chunk number.
    let canonical: Vec<String> = set.chunks.iter().map(|c| c.canonical_string()).collect();
    let elide: Vec<bool> = set
        .chunks
        .iter()
        .map(|c| req.elide_prefix && c.header.index > 0)
        .collect();
    write_strings(req, call, destination, &canonical, &elide);
    Ok(())
}

/// The strings `repair` prints, in `encode`'s layout, to stdout or `--out`.
fn write_strings(
    req: &RepairRequest,
    call: &mut Call<'_, '_>,
    destination: mnemonic_io_lib::Destination,
    strings: &[String],
    elide: &[bool],
) {
    let mut body = String::new();
    for line in render(strings, elide, req.group_size, &req.separator) {
        body.push_str(&line);
        body.push('\n');
    }
    match (destination, req.out.as_deref()) {
        (mnemonic_io_lib::Destination::File, Some(path)) => {
            if let Err(text) = write_out_file_to(
                path,
                &body,
                blocks::Form::Strings,
                blocks::Writer::Repair,
                req.self_name,
                &mut *call.io.stderr,
            ) {
                if call.write_error.is_none() {
                    call.write_error = Some(std::io::Error::other(text));
                }
            }
        }
        (mnemonic_io_lib::Destination::Stream, _) | (mnemonic_io_lib::Destination::File, None) => {
            let _ = writeln!(
                call.io.stderr,
                "{}",
                blocks::redirected_output_warning(
                    blocks::Form::Strings,
                    None,
                    blocks::Writer::Repair
                )
            );
            call.stdout_write(&body);
        }
        (mnemonic_io_lib::Destination::Terminal, _) => call.stdout_write(&body),
    }
}

/// What is left of a run that corrected a string of a version this release
/// does not read (`SPEC_versioning_v0_1` R26, R29).
struct CorrectedUnread {
    /// Every string as its own checksum corrected it, in input order.
    strings: Vec<String>,
    /// The refusal of the first unread string.
    refusal: mt_codec::Error,
    /// (place in the input from 1, symbols corrected) of every changed string.
    changed: Vec<(usize, usize)>,
}

/// `None` when every string's version is read, or when nothing was corrected:
/// both take the ordinary path, which refuses an unread version plainly (R28).
/// A string that its checksum cannot correct is refused as ever.
fn corrected_unread(
    read: &read_strings::ReadStrings,
    verb: &str,
) -> Result<Option<CorrectedUnread>, Refusal> {
    let checked: Vec<_> = read
        .strings
        .iter()
        .map(|s| pipeline::check_string(s))
        .collect();
    let Some(refusal) = checked
        .iter()
        .filter_map(|c| c.as_ref().ok())
        .find_map(pipeline::CheckedString::unread_version)
    else {
        return Ok(None);
    };
    if checked.iter().flatten().all(|c| c.corrected == 0) {
        return Ok(None);
    }
    let strings: Result<Vec<String>, _> = checked
        .iter()
        .map(|c| c.as_ref().map(pipeline::CheckedString::corrected_string))
        .collect();
    // R29: a complete set among the read strings is still put together, and
    // refused as today when it does not fit.
    let (places, read_only): (Vec<usize>, Vec<String>) = read
        .strings
        .iter()
        .zip(&checked)
        .enumerate()
        .filter(|(_, (_, c))| c.as_ref().is_ok_and(|c| c.unread_version().is_none()))
        .map(|(i, (s, _))| (i + 1, s.clone()))
        .unzip();
    if !read_only.is_empty() {
        let mut set =
            pipeline::decode_partial(&read_only).map_err(|e| explain_failure(read, verb, &e))?;
        // A refusal names a string by its place in the whole input.
        for c in &mut set.chunks {
            c.input_position = places[c.input_position - 1];
        }
        partial_unreadable_guard(&set, read, verb)?;
        padding_guard(&set.chunks, verb)?;
        if let Some(bytes) = set.bytes() {
            content_id_guard(&bytes, &set.chunks, verb)?;
        }
    }
    match strings {
        Ok(strings) => {
            let changed = checked
                .iter()
                .enumerate()
                .filter_map(|(i, c)| {
                    c.as_ref()
                        .ok()
                        .filter(|c| c.corrected > 0)
                        .map(|c| (i + 1, c.corrected))
                })
                .collect();
            Ok(Some(CorrectedUnread {
                strings,
                refusal,
                changed,
            }))
        }
        Err(_) => Err(explain_failure(
            read,
            verb,
            &mt_codec::Error::MissingChunk {
                missing: 1,
                count: 0,
            },
        )),
    }
}

/// R7 of decision 1f: a string `mt` could not read, where the strings that
/// did read are a PARTIAL set. The unreadable string may be one of the
/// missing chunks, so nothing is printed: 2, in `explain_failure`'s words.
fn partial_unreadable_guard(
    set: &mt_codec::string_layer::pipeline::PartialSet,
    read: &read_strings::ReadStrings,
    verb: &str,
) -> Result<(), Refusal> {
    if set.is_complete() || set.unreadable.is_empty() {
        return Ok(());
    }
    let missing = set.missing().first().map_or(1, |i| i + 1);
    Err(explain_failure(
        read,
        verb,
        &mt_codec::Error::MissingChunk {
            missing,
            count: set.count,
        },
    ))
}

/// Decision 1f's padding rule: `repair` prints only strings that re-encode to
/// themselves. A BCH-valid string whose padding bits are not zero is one no
/// conforming encoder writes; `verify` accepts it (0), `repair` refuses it
/// (2), because its output is what gets engraved. After a correction it is
/// the likeliest sign the correction is wrong.
fn padding_guard(chunks: &[mt_codec::DecodedChunk], verb: &str) -> Result<(), Refusal> {
    let Some(c) = chunks.iter().find(|c| !c.is_canonical()) else {
        return Ok(());
    };
    let n = c.input_position;
    let (tail, why) = if c.corrected > 0 {
        (
            " — this correction may be wrong",
            "BCH corrected this string into one whose padding bits (the bits after \
             its last payload byte) are not zero. No conforming encoder writes such \
             a string, so the likeliest cause is that it took more than 4 damaged \
             symbols and BCH \"repaired\" it into a different valid string.",
        )
    } else {
        (
            "",
            "Its checksum holds, but the bits after its last payload byte are not \
             zero, and no conforming encoder writes such a string. mt repair prints \
             only strings that re-encode to themselves, because its output is what \
             gets engraved.",
        )
    };
    Err(Refusal::new(
        Exit::INVALID,
        verb,
        "§1.1",
        format!("string {n} of the input has padding bits that are not zero{tail}"),
        why,
    )
    .with_remedy(
        "Re-read that plate from the steel, character by character, and compare \
         it with what was typed. Keep the plate.",
    ))
}

/// `chunk 7` / `chunks 2, 7`, 1-based.
fn chunk_list(indices: &[usize]) -> String {
    let nums: Vec<String> = indices.iter().map(|i| (i + 1).to_string()).collect();
    format!(
        "chunk{} {}",
        if nums.len() == 1 { "" } else { "s" },
        nums.join(", ")
    )
}

/// Decision 1f's notice, NORMATIVE wording. It leads stderr.
fn repair_notice(
    set: &mt_codec::string_layer::pipeline::PartialSet,
    read: &read_strings::ReadStrings,
    self_name: &str,
) -> String {
    use core::fmt::Write as _;
    let n = set.count;
    let id = set.chunk_set_id;
    let corrected: Vec<&mt_codec::DecodedChunk> =
        set.chunks.iter().filter(|c| c.corrected > 0).collect();
    let damaged_dups: Vec<usize> = set
        .duplicates
        .iter()
        .filter(|d| d.discarded_corrections > 0)
        .map(|d| d.index)
        .collect();
    let symbols = |k: usize| format!("{k} symbol{}", if k == 1 { "" } else { "s" });
    let dup_lines = |out: &mut String| {
        if damaged_dups.len() == 1 {
            let _ = writeln!(
                out,
                "  No printed string needed correction. mt left out a damaged copy of\n  \
                 {} and printed the copy that needed none: re-cut the plate mt left out.",
                chunk_list(&damaged_dups)
            );
        } else {
            let _ = writeln!(
                out,
                "  No printed string needed correction. mt left out damaged copies of\n  \
                 {} and printed the copies that needed none: re-cut the plates mt left out.",
                chunk_list(&damaged_dups)
            );
        }
    };
    let handled = |out: &mut String| {
        if !read.notes.is_empty() {
            let _ = writeln!(
                out,
                "  mt read some characters differently (below); the printed strings carry \
                 what mt read."
            );
        }
        if !set.duplicates.is_empty() {
            let _ = writeln!(out, "  A duplicate copy was set aside (below).");
        }
        if !set.unreadable.is_empty() {
            let _ = writeln!(
                out,
                "  All chunks were recovered. See the unreadable string below."
            );
        }
    };
    let mut out = String::new();

    if !set.is_complete() {
        let present: Vec<usize> = set.chunks.iter().map(|c| c.header.index).collect();
        let _ = writeln!(
            out,
            "{self_name}: PARTIAL — {} of {n}, set {id:#07x}. These strings are UNCHECKED.",
            chunk_list(&present)
        );
        let _ = writeln!(
            out,
            "  The transaction cannot be checked until every chunk is present. KEEP the\n  \
             damaged plates. When every plate is found, run mt verify on the whole set."
        );
        for c in &set.chunks {
            let _ = write!(
                out,
                "  string {} of the input → chunk {} of {n}",
                c.input_position,
                c.header.index + 1
            );
            if c.corrected > 0 {
                let _ = write!(out, "   ({} corrected)", symbols(c.corrected));
            }
            out.push('\n');
        }
        // I-A: EVERY corrected string, wherever the correction landed: a
        // miscorrection can keep a damaged header while repairing elsewhere.
        for c in &corrected {
            let p = c.input_position;
            let _ = writeln!(
                out,
                "  String {p} was corrected: its chunk number, count and set id are unconfirmed\n  \
                 until the set is complete."
            );
            if c.corrected_positions
                .iter()
                .any(|&q| q < mt_codec::consts::HEADER_SYMBOLS)
            {
                let _ = writeln!(out, "  A correction in string {p} landed in its header.");
            }
        }
        if corrected.is_empty() {
            if damaged_dups.is_empty() {
                let _ = writeln!(out, "  No correction applied.");
                handled(&mut out);
            } else {
                dup_lines(&mut out);
            }
        }
        return out;
    }

    if corrected.is_empty() && damaged_dups.is_empty() {
        let _ = writeln!(
            out,
            "{self_name}: no correction applied — {n} chunks, set {id:#07x}, transaction \
             re-derives its id."
        );
        handled(&mut out);
        return out;
    }

    let _ = writeln!(
        out,
        "{self_name}: CORRECTED — {n} chunks, set {id:#07x}, transaction re-derives its id."
    );
    if corrected.is_empty() {
        dup_lines(&mut out);
    } else {
        let k = corrected.len();
        let _ = writeln!(
            out,
            "  These strings are CORRECTED, not verified. BCH repaired {k} chunk{}. A string\n  \
             damaged in more than 4 places can be \"repaired\" into a different valid string:\n  \
             the id check finds that, all but 1 time in a million.",
            if k == 1 { "" } else { "s" }
        );
    }
    let _ = writeln!(
        out,
        "  KEEP the damaged plates. Do not discard or re-use them until this transaction\n  \
         has confirmed: they are the only evidence if a correction was wrong.\n  \
         Running mt verify on plates re-cut from these strings proves only that the\n  \
         re-cut matches these strings."
    );
    if !corrected.is_empty() {
        out.push('\n');
        for c in &corrected {
            let _ = writeln!(
                out,
                "  string {} of the input → chunk {} of {n}   ({} corrected)",
                c.input_position,
                c.header.index + 1,
                symbols(c.corrected)
            );
        }
    }
    out
}
