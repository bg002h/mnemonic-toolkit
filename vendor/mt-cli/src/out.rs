//! The one stdout writer (FIX_bh1119_mt_output_writes S1, T6).
//!
//! Every byte `mt` writes to stdout goes through [`stdout_write`], which writes
//! and then flushes and checks both results. std's `print!` family panics on a
//! failed write and a bare `write!` to `stdout()` that ignores its result loses
//! the output at exit 0 (`> /dev/full`); here the first failure stops every
//! later stdout write of the run (S1a).
//!
//! A reader that closed the pipe (`ErrorKind::BrokenPipe`) only stops the
//! output: the exit code is the verb's own (S1b). Any other error is kept, and
//! [`exit_code`] prints `mt: cannot write the output: <error>` once, as the last
//! stderr line, and adds IO (32) to the verb's own bits (exit-code spec R8). A
//! failed stderr write is ignored and never changes the exit code (S1e).
//!
//! [`note`] records a bit a verb has reported without stopping (REPAIRED when
//! it used a corrected chunk, IO when a named helper failed); [`exit_code`]
//! sums it into the run's status.
//!
//! `encode --out` failures reach the same line through [`failed_text`] (W3).

use std::io::Write;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use crate::exit::Exit;

static NOTED: AtomicU8 = AtomicU8::new(0);
static CLOSED: AtomicBool = AtomicBool::new(false);
static WRITE_ERROR: OnceLock<String> = OnceLock::new();

/// Writes `text` to stdout; after the first failure, writes nothing.
pub(crate) fn stdout_write(text: &str) {
    if CLOSED.load(Ordering::Relaxed) || read_only() {
        return;
    }
    // Flush also protects writes without a trailing newline. Current verbs end
    // with a newline, so the line writer can report failure in write_all itself.
    let mut o = std::io::stdout().lock();
    if let Err(e) = o.write_all(text.as_bytes()).and_then(|()| o.flush()) {
        failed(&e);
    }
}

#[cfg(unix)]
unsafe extern "C" {
    fn fcntl(fd: i32, cmd: i32, ...) -> i32;
}

/// fd 1 was closed at exec (`mt ... >&-`). The binary's pre-main probe
/// (`src/main.rs`, `closed_fds`) measures it, because by `main` std has
/// plugged a closed stdout with `/dev/null` and it looks writable; `cli::main`
/// records it here before anything else runs.
static STDOUT_WAS_CLOSED: AtomicBool = AtomicBool::new(false);

/// Records the probe's fact (once, at the start of `cli::main`).
pub(crate) fn set_stdout_closed_at_start(closed: bool) {
    STDOUT_WAS_CLOSED.store(closed, Ordering::Relaxed);
}

/// The probe's fact, as recorded.
pub(crate) fn stdout_closed_at_start() -> bool {
    STDOUT_WAS_CLOSED.load(Ordering::Relaxed)
}

/// fd 1 is open but not writable (`1</dev/null`): `fcntl(F_GETFL)` says
/// neither write-only nor read-write. A failed `fcntl` says nothing.
pub(crate) fn fd1_not_writable() -> bool {
    #[cfg(unix)]
    {
        const F_GETFL: i32 = 3;
        const O_ACCMODE: i32 = 3;
        const O_WRONLY: i32 = 1;
        const O_RDWR: i32 = 2;
        // SAFETY: fcntl(F_GETFL) takes no pointer; a bad fd returns -1.
        let fl = unsafe { fcntl(1, F_GETFL) };
        fl >= 0 && !matches!(fl & O_ACCMODE, O_WRONLY | O_RDWR)
    }
    #[cfg(not(unix))]
    {
        false
    }
}

/// std's stdout reports EBADF as a successful write, so a stdout opened
/// read-only (`1</dev/null`) or closed at exec (`>&-`, the binary's probe)
/// would lose the output with exit 0 (S1d). Checked once, at the first stdout
/// write (or clap's `--help`/`--version`): then EBADF is recorded as the write
/// error. A verb that writes nothing to stdout never checks.
pub(crate) fn read_only() -> bool {
    static RO: OnceLock<bool> = OnceLock::new();
    *RO.get_or_init(|| {
        #[cfg(unix)]
        {
            let ro = stdout_closed_at_start() || fd1_not_writable();
            if ro {
                failed(&std::io::Error::from_raw_os_error(9));
            }
            ro
        }
        #[cfg(not(unix))]
        {
            false
        }
    })
}

/// Records a failed stdout write (also used for clap's `--help`/`--version`).
pub(crate) fn failed(e: &std::io::Error) {
    CLOSED.store(true, Ordering::Relaxed);
    if e.kind() != std::io::ErrorKind::BrokenPipe {
        let _ = WRITE_ERROR.set(e.to_string());
    }
}

/// Records a failed `--out` write, with the text that follows
/// `mt: cannot write the output: ` (W3).
pub(crate) fn failed_text(text: String) {
    let _ = WRITE_ERROR.set(text);
}

/// Writes to stderr, ignoring a failure.
pub(crate) fn stderr_write(args: std::fmt::Arguments<'_>) {
    let _ = std::io::stderr().lock().write_fmt(args);
}

/// Records a bit the run has reported without stopping on it (R1: the status
/// is the sum of what the reported outcome contains).
pub(crate) fn note(bit: Exit) {
    NOTED.fetch_or(bit.to_exit_code(), Ordering::Relaxed);
}

/// The process exit code: `outcome` plus every [`note`]d bit, plus IO (32) if
/// an output write failed for a reason other than a closed pipe; then the line
/// is printed, as the last stderr line. A code that never combines (usage,
/// internal) is kept as it is.
pub(crate) fn exit_code(outcome: Exit) -> u8 {
    let mut code = outcome;
    if outcome != Exit::USAGE {
        code |= noted();
    }
    if let Some(e) = WRITE_ERROR.get() {
        stderr_write(format_args!("mt: cannot write the output: {e}\n"));
        code |= Exit::IO;
    }
    code.to_exit_code()
}

fn noted() -> Exit {
    let n = NOTED.load(Ordering::Relaxed);
    [
        Exit::NO,
        Exit::INVALID,
        Exit::UNVERIFIED,
        Exit::REFUSED,
        Exit::REPAIRED,
        Exit::IO,
    ]
    .into_iter()
    .filter(|b| n & b.to_exit_code() != 0)
    .fold(Exit::OK, |a, b| a | b)
}
