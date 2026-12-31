//! `mt_cli`: the `mt` command line as a library.
//!
//! Two public entry points, for `mnemonic repair --mt1` (mnemonic-toolkit
//! `design/SPEC_repair_move.md` §1):
//!
//! - [`repair::run`] runs `mt repair` (`SPEC_mt_v0_1.md` decision 1f) once,
//!   on the streams it is given, with per-call exit state;
//! - [`argv`] is `mt`'s argv classifier (§8.2f), so a caller refuses the
//!   tokens `mt` refuses.
//!
//! The `mt` binary is `src/main.rs`: its pre-main probe and a call into the
//! private `cli` module (through `mt_main`), which holds the five verbs and
//! the process-wide exit state the binary keeps. [`repair::run`] touches none
//! of that state.

// `Refusal` carries four strings and two optional ones — about 144 bytes — so
// clippy flags every `Result<_, Refusal>` as having a large Err variant. The
// lint is about hot paths, where a fat Err inflates every Result threaded
// through a call chain. Nothing here is a hot path: `mt` constructs at most ONE
// refusal per run and returns immediately. Boxing would put an allocation and a
// deref between the refusal and the operator to buy nothing, and every
// `Err(Refusal::new(...))` in the crate would grow a `Box::new`. Recorded as a
// judgement rather than suppressed silently.
#![allow(clippy::result_large_err)]

mod blocks;
mod exit;
mod gui_schema;
mod input;
mod locktime;
mod node;
mod out;
mod parents;
mod read_strings;
mod refusal;
mod report;
mod satisfy;
mod stdio_contract;
mod validate;

mod cli;

pub mod argv;
pub mod repair;

/// `mt`'s `main`, for the `mt` binary only: it runs after the binary's
/// pre-main probe, which measured `stdout_closed_at_start`.
#[doc(hidden)]
#[must_use]
pub fn mt_main(stdout_closed_at_start: bool) -> std::process::ExitCode {
    cli::main(stdout_closed_at_start)
}
