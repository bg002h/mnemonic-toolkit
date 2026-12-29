//! `@fd:N` as the value of a secret flag: the secret is read from the open file
//! descriptor `N` of this process, to its end. It works on every input that
//! takes `@env:VAR` (`crate::env_sentinel`), and is for a program that starts
//! `mnemonic` and has a second secret to hand over: only one can come on stdin.
//! From a shell: `--passphrase @fd:3 3< <(pass show wallet)`.
//!
//! It never falls back to another reading of the text. A descriptor counts only
//! if it was open when `mnemonic` started ([`note_open`]), so a number cannot
//! meet a file that `mnemonic` opened itself. It is read once and closed. An
//! empty one is refused: a secret that got lost on the way must not become the
//! empty passphrase, which is another wallet.

use crate::error::{FdValueReason, ToolkitError};

const PREFIX: &str = "@fd:";

/// The most bytes that are read.
#[cfg(unix)]
const MOST: u64 = 1 << 20;

pub(crate) fn is_fd_ref(value: &str) -> bool {
    value.starts_with(PREFIX)
}

/// `@fd:` with a number after it. The argv guard asks this: any other text after
/// `@fd:` may be a passphrase typed on the command line.
pub(crate) fn names_a_descriptor(value: &str) -> bool {
    value.strip_prefix(PREFIX).and_then(number).is_some()
}

/// The descriptor's number: decimal, no sign, no leading zero, 3 or higher (0,
/// 1 and 2 are the standard ones; stdin is `-`).
fn number(text: &str) -> Option<i32> {
    let plain = text.bytes().all(|b| b.is_ascii_digit()) && !text.starts_with('0');
    text.parse().ok().filter(|n| plain && *n >= 3)
}

#[cfg(unix)]
#[derive(Clone, Copy, PartialEq)]
enum State {
    Open,
    Read,
}

/// The descriptors that argv names and that were open at the start.
#[cfg(unix)]
static NAMED: std::sync::Mutex<std::collections::BTreeMap<i32, State>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Record which of the descriptors named in `argv` are open. Called once, first
/// thing in `run`, before this process opens anything. They are also marked
/// close-on-exec, so that no program started from here inherits one.
#[cfg_attr(not(unix), allow(unused_variables))]
pub(crate) fn note_open(argv: &[String]) {
    #[cfg(unix)]
    for a in argv.iter().skip(1) {
        let Some(n) = a.rsplit_once(PREFIX).and_then(|(_, t)| number(t)) else {
            continue;
        };
        // SAFETY: fcntl with these two commands takes no pointer; a number that
        // is not open returns -1.
        let open = unsafe {
            let flags = libc::fcntl(n, libc::F_GETFD);
            flags != -1 && libc::fcntl(n, libc::F_SETFD, flags | libc::FD_CLOEXEC) != -1
        };
        if open {
            NAMED.lock().unwrap().insert(n, State::Open);
        }
    }
}

/// What descriptor `N` of `value` (`@fd:N`) holds, minus ONE trailing `\n` /
/// `\r\n`, as every private channel of a passphrase has it.
pub(crate) fn read(value: &str, flag: &str) -> Result<String, ToolkitError> {
    let refuse = |fd, reason| ToolkitError::FdValue {
        flag: flag.to_string(),
        fd,
        reason,
    };
    let text = value.strip_prefix(PREFIX).unwrap_or(value);
    let Some(n) = number(text) else {
        return Err(refuse(0, FdValueReason::NotANumber));
    };
    #[cfg(not(unix))]
    {
        Err(refuse(n, FdValueReason::NotOnThisSystem))
    }
    #[cfg(unix)]
    {
        use std::io::{IsTerminal, Read};
        use std::os::fd::FromRawFd;
        use zeroize::Zeroizing;
        let state = NAMED.lock().unwrap().get(&n).copied();
        match state {
            Some(State::Open) => {}
            Some(State::Read) => return Err(refuse(n, FdValueReason::ReadAlready)),
            None => return Err(refuse(n, FdValueReason::NotOpen)),
        }
        NAMED.lock().unwrap().insert(n, State::Read);
        // SAFETY: `n` was open before this process opened anything, nothing else
        // here uses it, and NAMED hands it out once: this `File` is its owner.
        let file = unsafe { std::fs::File::from_raw_fd(n) };
        if file.is_terminal() {
            return Err(refuse(n, FdValueReason::Terminal));
        }
        let mut bytes = Zeroizing::new(Vec::new());
        file.take(MOST + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| refuse(n, FdValueReason::Unreadable(e.to_string())))?;
        if bytes.len() as u64 > MOST {
            return Err(refuse(n, FdValueReason::TooLong));
        }
        let mut got = std::str::from_utf8(&bytes)
            .map_err(|_| refuse(n, FdValueReason::NotUnicode))?
            .to_string();
        crate::passphrase_input::strip_one_newline(&mut got);
        if got.is_empty() {
            return Err(refuse(n, FdValueReason::Empty));
        }
        Ok(got)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_number_from_3_names_a_descriptor() {
        for good in ["@fd:3", "@fd:10", "@fd:2147483647"] {
            assert!(names_a_descriptor(good), "{good}");
        }
        for bad in [
            "@fd:",
            "@fd:0",
            "@fd:2",
            "@fd:03",
            "@fd:+3",
            "@fd:-3",
            "@fd: 3",
            "@fd:3 ",
            "@fd:3x",
            "@fd:2147483648",
            "@fd:\u{663}",
            "fd:3",
            "@FD:3",
        ] {
            assert!(!names_a_descriptor(bad), "{bad}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn it_is_read_once_and_handed_to_no_program() {
        use std::io::Write;
        use std::os::fd::FromRawFd;
        let mut ends = [0; 2];
        // SAFETY: `ends` has room for the two numbers that `pipe` writes.
        assert_eq!(unsafe { libc::pipe(ends.as_mut_ptr()) }, 0);
        let [n, ours] = ends;
        // SAFETY: `ours` is open, and nothing else owns it.
        let mut ours = unsafe { std::fs::File::from_raw_fd(ours) };
        ours.write_all(b"secret\n").unwrap();
        drop(ours);
        let value = format!("@fd:{n}");
        note_open(&["mnemonic".into(), format!("--from=phrase={value}")]);
        // SAFETY: this command takes no pointer.
        let flags = unsafe { libc::fcntl(n, libc::F_GETFD) };
        assert_eq!(flags, libc::FD_CLOEXEC);
        assert_eq!(read(&value, "--from").unwrap(), "secret");
        let again = read(&value, "--from").unwrap_err().to_string();
        assert!(again.contains("is named twice"), "{again}");
    }

    #[cfg(unix)]
    #[test]
    fn a_descriptor_that_was_opened_later_is_not_taken() {
        use std::os::fd::IntoRawFd;
        let n = std::fs::File::open("/dev/null").unwrap().into_raw_fd();
        let e = read(&format!("@fd:{n}"), "--from").unwrap_err().to_string();
        assert!(e.contains("was not open when mnemonic started"), "{e}");
    }
}
