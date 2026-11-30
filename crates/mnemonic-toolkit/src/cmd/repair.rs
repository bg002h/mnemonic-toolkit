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

#[derive(Args, Debug)]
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
    /// Single ms1 chunk to repair. Use `-` to read one chunk from stdin.
    /// May be combined with --mk1 / --md1 (per-HRP cards can repair in
    /// the same invocation per D35).
    #[arg(long, value_name = "MS1")]
    pub ms1: Option<String>,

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

    /// v0.24.0 §2.C.1 — positional `<STRING>...` intake. Each value
    /// self-identifies by HRP prefix (`ms1` / `mk1` / `md1`) and is routed
    /// to the same internal storage as the matching typed flag. Unknown
    /// HRPs are rejected with `ToolkitError::UnknownHrp`. At least one of
    /// {--ms1, --mk1, --md1, positional} is required.
    #[arg(
        value_name = "STRING",
        num_args = 0..,
        required_unless_present_any = ["ms1", "mk1", "md1"],
    )]
    pub extra_strings: Vec<String>,
}

impl CardArgs for RepairArgs {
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
        &self.extra_strings
    }
}

pub fn run<R: Read, W: Write, E: Write>(
    args: &RepairArgs,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    // When indel search is active, relax the strict typed-flag HRP pre-gate so
    // a prefix-region indel (`--ms1 s10…` = `ms1…` minus 'm') reaches
    // `repair_card` and engages the indel trigger via `RepairError::HrpMismatch`
    // (§1.7). At `--max-indel 0` the gate stays strict — today's behavior.
    let groups = repair::resolve_groups(args, "repair", stdin, stderr, args.max_indel >= 1)?;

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
        // F-642: an md1 card at a wire version this build cannot read. BCH
        // correction is version-agnostic, so a correctable SINGLE-STRING card
        // keeps its correction. RULING 8: it is a VERIFY-ME candidate (20),
        // NOT a verified repair (16) -- nothing past the BCH checksum checks
        // it -- and the printed string does not decode here, so +2 (22,
        // exit-code spec decision 6). Everything else -- a
        // multi-string set (ruling 7), a clean card, an uncorrectable one --
        // keeps today's error, unchanged. No output-class advisory: there is
        // no decoded descriptor to classify, and the md1 kind-default
        // (Template) would be a guess.
        let result = match repair::repair_card(*kind, chunks) {
            Err(RepairError::WireVersionUnsupported { got }) if *kind == CardKind::Md1 => {
                match repair::correct_unreadable_md1(chunks, got) {
                    Some(outcome) => {
                        decided.push((*kind, Decided::Unreadable(outcome, got)));
                        continue;
                    }
                    None => Err(RepairError::WireVersionUnsupported { got }),
                }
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
                            RepairError::HrpMismatch { .. } => Err(e.into()),
                            _ => Err(ToolkitError::Repair(RepairError::IndelUnrecoverable {
                                hrp: kind.hrp(),
                                max_indel: args.max_indel as usize,
                            })),
                        };
                    }
                    other => decided.push((*kind, Decided::Indel(other))),
                }
            }
            Err(e) => return Err(e.into()),
        }
    }

    for (kind, d) in decided {
        match d {
            Decided::Unreadable(outcome, got) => {
                total_repairs += outcome.repairs.len();
                if args.json {
                    emit_repair_json(&outcome, stdout)?;
                } else {
                    emit_repair_text(&outcome, stdout)?;
                }
                for line in repair::unreadable_version_advisory(got) {
                    writeln!(stderr, "{line}").ok();
                }
                // Ruling 8: a correction with no oracle (20), and the
                // printed string does not decode here (+2, decision 6): 22.
                candidate_seen = true;
                invalid_seen = true;
            }
            Decided::Repaired(outcome) => {
                total_repairs += outcome.repairs.len();
                kinds.push(crate::secret_advisory::card_kind_class(kind));
                if args.json {
                    emit_repair_json(&outcome, stdout)?;
                } else {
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
                    repair::SetVerify::Blessed | repair::SetVerify::UnreadableVersion { .. } => {}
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
            Decided::Indel(IndelOutcome::Unique(c)) => {
                kinds.push(crate::secret_advisory::card_kind_class(kind));
                if c.subst_count >= 1 {
                    substitution_seen = true;
                }
                if args.json {
                    emit_indel_json("unique", &[&c], stdout)?;
                } else {
                    emit_indel_text(&[&c], stdout)?;
                }
                total_repairs += 1;
            }
            Decided::Indel(IndelOutcome::Ambiguous(v)) => {
                kinds.push(crate::secret_advisory::card_kind_class(kind));
                if v.iter().any(|c| c.subst_count >= 1) {
                    substitution_seen = true;
                }
                let refs: Vec<&IndelCandidate> = v.iter().collect();
                if args.json {
                    emit_indel_json("ambiguous", &refs, stdout)?;
                } else {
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
    // Supersedes D9 ms1-only gate: mk1→WatchOnly, md1→Template, ms1→PrivateKeyMaterial.
    if let Some(c) = crate::secret_advisory::worst_class_on_stdout(&kinds) {
        crate::secret_advisory::emit_output_class_advisory(c, stderr);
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
    /// F-642: corrected at a wire version this build cannot read.
    Unreadable(RepairOutcome, u8),
    Indel(IndelOutcome),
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
    corrected_chunks: &'a [SecretString],
    repairs: Vec<RepairJsonDetail<'a>>,
}

#[derive(serde::Serialize)]
struct NotACardJson<'a> {
    kind: &'a str,
    message: &'a str,
}

#[derive(serde::Serialize)]
struct ShareJson {
    threshold: u32,
    index: String,
}

#[derive(serde::Serialize)]
struct RepairJsonDetail<'a> {
    chunk_index: usize,
    original_chunk: &'a str,
    corrected_chunk: &'a str,
    corrected_positions: Vec<RepairJsonPosition>,
}

#[derive(serde::Serialize)]
struct RepairJsonPosition {
    position: usize,
    was: String,
    now: String,
}

fn emit_repair_json<W: Write>(outcome: &RepairOutcome, stdout: &mut W) -> Result<(), ToolkitError> {
    let envelope = RepairJson {
        schema_version: "1",
        kind: kind_str(outcome.kind),
        verdict: verdict_str(&outcome.set_verify),
        not_a_card: outcome.not_a_card.first().map(|n| NotACardJson {
            kind: &n.kind,
            message: &n.message,
        }),
        incomplete: outcome.incomplete,
        share: outcome.share.map(|(threshold, index)| ShareJson {
            threshold,
            index: index.to_string(),
        }),
        corrected_chunks: &outcome.corrected_chunks,
        repairs: outcome
            .repairs
            .iter()
            .map(|r| RepairJsonDetail {
                chunk_index: r.chunk_index,
                original_chunk: &r.original_chunk,
                corrected_chunk: &r.corrected_chunk,
                corrected_positions: r
                    .corrected_positions
                    .iter()
                    .map(|(p, w, n)| RepairJsonPosition {
                        position: *p,
                        was: w.to_string(),
                        now: n.to_string(),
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
        // F-642: corrected, but at a wire version this build cannot read.
        repair::SetVerify::UnreadableVersion { .. } => "unreadable_version",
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
}

#[derive(serde::Serialize)]
struct IndelCandidateJson<'a> {
    recovered: &'a str,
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

fn candidate_json(c: &IndelCandidate) -> IndelCandidateJson<'_> {
    IndelCandidateJson {
        recovered: c.recovered.as_str(),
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
    stdout: &mut W,
) -> Result<(), ToolkitError> {
    let confident = cands.iter().all(|c| c.subst_count == 0);
    let envelope = IndelJson {
        schema_version: "1",
        status,
        confident,
        candidates: cands.iter().map(|c| candidate_json(c)).collect(),
    };
    let body = serde_json::to_string(&envelope)
        .map_err(|e| ToolkitError::Internal(format!("indel JSON serialize: {e}")))?;
    writeln!(stdout, "{body}").map_err(ToolkitError::Io)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        emit_indel_json("ambiguous", &refs, &mut json).unwrap();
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
