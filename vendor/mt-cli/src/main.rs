//! The `mt` binary: the pre-main probe, then `mt_cli::mt_main`.
//!
//! **The probe stays here, in the binary, and must.** It is a `#[used]`
//! static in the executable's initializer list; in a library it would be
//! dropped or run by whatever links the library (mnemonic-toolkit
//! `design/SPEC_repair_move.md` §1.1). Everything else is in `mt_cli`.

use std::sync::atomic::{AtomicBool, Ordering};

static STDOUT_WAS_CLOSED: AtomicBool = AtomicBool::new(false);

/// A closed fd 0, 1 or 2 at exec (`mt ... >&-`). std's runtime opens
/// `/dev/null` read-write on each closed standard fd before `main`, so by
/// `main` a closed stdout looks like a writable one and its output is lost
/// at exit 0. This runs earlier, from the executable's initializer list: it
/// records a closed fd 1 and plugs each closed fd with `/dev/null` itself
/// (the lowest free fd, so it lands on that number and stays open for the
/// whole run), so no file `mt` opens later (an `--out` file) can become
/// stdout. A target without such a list keeps std's plug only.
#[cfg(any(
    target_os = "linux",
    target_os = "android",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd",
    target_os = "dragonfly",
    target_os = "macos"
))]
mod closed_fds {
    use std::sync::atomic::Ordering;

    unsafe extern "C" {
        fn fcntl(fd: i32, cmd: i32, ...) -> i32;
        fn open(path: *const std::ffi::c_char, flags: i32, ...) -> i32;
        fn close(fd: i32) -> i32;
    }

    const F_GETFD: i32 = 1;
    const O_RDWR: i32 = 2;
    const EBADF: i32 = 9;

    extern "C" fn probe() {
        for fd in 0..=2 {
            // SAFETY: fcntl(F_GETFD) and open() of a NUL-terminated literal
            // take no other pointer; a bad fd or failed open returns -1.
            unsafe {
                if fcntl(fd, F_GETFD) != -1
                    || std::io::Error::last_os_error().raw_os_error() != Some(EBADF)
                {
                    continue;
                }
                if fd == 1 {
                    super::STDOUT_WAS_CLOSED.store(true, Ordering::Relaxed);
                }
                let n = open(c"/dev/null".as_ptr(), O_RDWR);
                if n >= 0 && n != fd {
                    close(n);
                }
            }
        }
    }

    #[used]
    #[cfg_attr(not(target_os = "macos"), unsafe(link_section = ".init_array"))]
    #[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__mod_init_func"))]
    static PROBE: extern "C" fn() = probe;
}

fn main() -> std::process::ExitCode {
    mt_cli::mt_main(STDOUT_WAS_CLOSED.load(Ordering::Relaxed))
}
