//! Shared helpers of the stdio contract (SPEC_constellation_cli_uniformity §6j J8;
//! design/FIX_stdio_contract.md D3-D5):
//!
//! - [`stdio_alias_of`]: which descriptor of this process a path names (`/dev/stdout`,
//!   `/dev/fd/N`, `/proc/self/fd/N`, through symlinks). Copied from mnemonic-io-lib 0.1.5
//!   `src/write.rs` (`spelled_alias`, `stdio_alias_of`, `alias_fd`), where it is private, as
//!   mnemonic-descriptor, mnemonic-key and mnemonic-transaction did.
//! - [`shell_word`]: the name of a path in the `mnemonic: replaced <name>` line (D4).
//! - [`replace_notice`]: that line (D3).
//! - [`same_file`]: whether an output path is the file an input was read from (D5.3).

use std::fs;
use std::io::Write;
use std::path::Path;

/// The descriptor `p` names: as given, or as its canonical parent joined with
/// its name (`/dev/./stdout`, or `d/1` with `d` -> `/dev/fd`).
#[cfg(unix)]
fn spelled_alias(p: &Path) -> Option<i32> {
    if let Some(n) = alias_fd(p) {
        return Some(n);
    }
    let dir = match p.parent() {
        Some(d) if !d.as_os_str().is_empty() => d,
        _ => Path::new("."),
    };
    // The name itself must exist: `/dev/fd/1/.` has file_name `1` but is
    // ENOTDIR to the kernel.
    fs::symlink_metadata(p).ok()?;
    alias_fd(&fs::canonicalize(dir).ok()?.join(p.file_name()?))
}

/// The descriptor `path` reaches: itself, or a hop of its last component's
/// symlink chain (at most 40 hops).
#[cfg(unix)]
pub(crate) fn stdio_alias_of(path: &Path) -> Option<i32> {
    let mut p = path.to_path_buf();
    for _ in 0..=40 {
        if let Some(n) = spelled_alias(&p) {
            return Some(n);
        }
        if !fs::symlink_metadata(&p).ok()?.file_type().is_symlink() {
            return None;
        }
        let link = fs::read_link(&p).ok()?;
        p = if link.is_absolute() {
            link
        } else {
            p.parent()?.join(link)
        };
    }
    None
}

/// Not unix: no stdio alias is recognised.
#[cfg(not(unix))]
pub(crate) fn stdio_alias_of(_path: &Path) -> Option<i32> {
    None
}

/// The descriptor of THIS process `p` names as spelled: 0, 1, 2 for
/// `/dev/stdin|stdout|stderr`; N for `/dev/fd/N` and `/proc/W/fd/N`, W = `self`,
/// `thread-self`, this pid, `self/task/T` or `<this pid>/task/T`. N and T are
/// digits, and the name must exist. Every other path is a file name.
#[cfg(unix)]
fn alias_fd(p: &Path) -> Option<i32> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let s = p.to_str()?;
    match s {
        "/dev/stdin" => return Some(0),
        "/dev/stdout" => return Some(1),
        "/dev/stderr" => return Some(2),
        _ => {}
    }
    let n = match s.strip_prefix("/dev/fd/") {
        Some(n) => n,
        None => {
            let (who, n) = s.strip_prefix("/proc/")?.rsplit_once("/fd/")?;
            let who = match who.split_once("/task/") {
                Some((w, t)) if digits(t) && w != "thread-self" => w,
                Some(_) => return None,
                None => who,
            };
            // This process's pid as THIS /proc numbers it: getpid() differs in a
            // pid namespace that kept its parent's /proc.
            let me = fs::read_link("/proc/self").ok()?;
            if who != "self" && who != "thread-self" && Path::new(who) != me {
                return None;
            }
            n
        }
    };
    if !digits(n) {
        return None;
    }
    let fd = n.parse().ok()?;
    fs::symlink_metadata(p).ok()?;
    Some(fd)
}

/// `(dev, ino)` of the open regular file behind descriptor `fd`, through a
/// duplicate (F-687e: on macOS `stat` of `/dev/fd/N` does not reach the file);
/// `None` when `fd` is closed or is not a regular file.
#[cfg(unix)]
fn fd_dev_ino(fd: i32) -> Option<(u64, u64)> {
    use std::os::fd::{FromRawFd, OwnedFd};
    use std::os::unix::fs::MetadataExt;
    // SAFETY: fcntl(F_DUPFD_CLOEXEC) takes no pointer; a bad fd returns -1.
    let dup = unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 0) };
    if dup < 0 {
        return None;
    }
    // SAFETY: `dup` is a fresh descriptor this function owns.
    let owned = unsafe { OwnedFd::from_raw_fd(dup) };
    let m = fs::File::from(owned).metadata().ok()?;
    m.is_file().then(|| (m.dev(), m.ino()))
}

/// `(dev, ino)` of the regular file at `p` (symlinks followed).
#[cfg(unix)]
fn path_dev_ino(p: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let m = fs::metadata(p).ok()?;
    m.is_file().then(|| (m.dev(), m.ino()))
}

/// Whether `out` and `input` name the same existing regular file (D5.3).
///
/// - unix: `fs::metadata` of each gives the same (dev, ino); or `input` is a stdio alias
///   of descriptor n and fstat of a dup of n gives `out`'s (dev, ino);
/// - not unix: `fs::canonicalize` of both succeed and are equal (the same path or a
///   symlink; a hard link is not detected there).
///
/// An `out` that does not exist yet is never the same file.
pub(crate) fn same_file(out: &Path, input: &Path) -> bool {
    #[cfg(unix)]
    {
        let Some(o) = path_dev_ino(out) else {
            return false;
        };
        if path_dev_ino(input) == Some(o) {
            return true;
        }
        match stdio_alias_of(input) {
            Some(n) => fd_dev_ino(n) == Some(o),
            None => false,
        }
    }
    #[cfg(not(unix))]
    {
        match (fs::canonicalize(out), fs::canonicalize(input)) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        }
    }
}

/// Write `bytes` to `path` with `mnemonic_io_lib::write::write_private` (owner-only; an
/// existing file is replaced whole), except where that would lose or misplace them:
///
/// - a stdio alias of a descriptor that was closed when the process started is `EBADF`: the
///   descriptor holds `/dev/null` by now, and the write would succeed;
/// - a symbolic link to a file, or to nothing, is refused, so a secret does not replace a
///   file that the command does not name. A link to a stream (`/dev/stdout`, a FIFO) is not
///   such a link.
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    match stdio_alias_of(path) {
        #[cfg(unix)]
        Some(fd) if crate::out_sink::closed_at_start(fd) => {
            return Err(std::io::Error::from_raw_os_error(libc::EBADF));
        }
        None if fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
            && fs::metadata(path).map_or(true, |m| m.is_file()) =>
        {
            return Err(std::io::Error::other(
                "the path is a symbolic link; name the file itself",
            ));
        }
        _ => {}
    }
    mnemonic_io_lib::write::write_private(path, bytes)
}

/// `true` when `path`, before a write, is an existing regular file (a symlink is followed)
/// that is not a stdio alias: the case that prints the replace line (D3.1).
pub(crate) fn existing_regular(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file()) && stdio_alias_of(path).is_none()
}

/// One name for `path` inside the replace line (D4.1, the first rule that applies wins):
/// 1. a dense value is named as tk's messages name it (`the <flag> value (argument N, L
///    characters)`);
/// 2. a path that is not UTF-8, or holds an ASCII control character or a backslash, is
///    `the <flag> file`;
/// 3. a path that begins with `-` gets `./` in front, and goes to rule 4 or 5;
/// 4. a path made only of `A-Z a-z 0-9 _ . / , : @ + -` is printed as it is;
/// 5. any other path (the empty one included) is single-quoted, each `'` written `'\''`.
pub(crate) fn shell_word(path: &Path, flag: &str) -> String {
    let lossy = path.to_string_lossy();
    if crate::argv_shape::not_to_be_shown(&lossy) {
        return crate::argv_shape::shown(flag, &lossy);
    }
    let placeholder = || format!("the {flag} file");
    let Some(s) = path.to_str() else {
        return placeholder();
    };
    if s.chars().any(|c| c.is_ascii_control() || c == '\\') {
        return placeholder();
    }
    let s = if s.starts_with('-') {
        format!("./{s}")
    } else {
        s.to_string()
    };
    let plain = |c: char| c.is_ascii_alphanumeric() || "_./,:@+-".contains(c);
    if !s.is_empty() && s.chars().all(plain) {
        s
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// Print `mnemonic: replaced <name>` on `stderr` when `existed` (D3.1: the target was an
/// existing regular file and not a stdio alias, taken before the write). Call it after the
/// write returned `Ok`. `position` is the argument number the scan found for a dense
/// `flag` value (repair), else `None`.
pub(crate) fn replace_notice<W: Write>(
    stderr: &mut W,
    flag: &str,
    path: &Path,
    existed: bool,
    position: Option<usize>,
) {
    if !existed {
        return;
    }
    let lossy = path.to_string_lossy();
    let name = if position.is_some() && crate::argv_shape::not_to_be_shown(&lossy) {
        crate::argv_shape::shown_at(flag, &lossy, position)
    } else {
        shell_word(path, flag)
    };
    let _ = writeln!(stderr, "mnemonic: replaced {name}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn same_file_can_use_the_open_descriptor_when_stat_fails() {
        use std::os::{fd::AsRawFd, unix::fs::symlink};
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("original");
        let file = fs::File::create(&original).unwrap();
        // The kernel follows 40 links. The last /proc magic link would
        // be number 41, but the alias walker can read its fd directly.
        let mut input = std::path::PathBuf::from(format!("/proc/self/fd/{}", file.as_raw_fd()));
        for n in 0..40 {
            let link = dir.path().join(n.to_string());
            symlink(input, &link).unwrap();
            input = link;
        }
        assert_eq!(
            fs::metadata(&input).unwrap_err().raw_os_error(),
            Some(libc::ELOOP)
        );
        assert!(same_file(&original, &input));
        let other = dir.path().join("other");
        fs::File::create(&other).unwrap();
        assert!(!same_file(&other, &input));
    }

    #[test]
    fn shell_word_forms() {
        let w = |s: &str| shell_word(Path::new(s), "--json-out");
        assert_eq!(w("a.txt"), "a.txt");
        assert_eq!(w("d/a_b,c:d@e+f-g.txt"), "d/a_b,c:d@e+f-g.txt");
        assert_eq!(w("o ld.txt"), "'o ld.txt'");
        assert_eq!(w("-o.txt"), "./-o.txt");
        // Rule 3 then rule 5 (the case that tells them apart).
        assert_eq!(w("-o ld.txt"), "'./-o ld.txt'");
        assert_eq!(w("o\tld.txt"), "the --json-out file");
        assert_eq!(w("it's.txt"), "'it'\\''s.txt'");
        assert_eq!(w("a\\b"), "the --json-out file");
        // M1: an empty path is quoted, so it stays one word.
        assert_eq!(w(""), "''");
    }

    #[cfg(unix)]
    #[test]
    fn shell_word_non_utf8_path() {
        use std::os::unix::ffi::OsStrExt;
        let p = Path::new(std::ffi::OsStr::from_bytes(b"x\xffy.txt"));
        assert_eq!(shell_word(p, "--out"), "the --out file");
    }

    #[test]
    fn replace_notice_prints_nothing_when_not_existed() {
        let mut buf: Vec<u8> = Vec::new();
        replace_notice(&mut buf, "--json-out", Path::new("a.txt"), false, None);
        assert!(buf.is_empty());
        replace_notice(&mut buf, "--json-out", Path::new("a.txt"), true, None);
        assert_eq!(
            String::from_utf8(buf).unwrap(),
            "mnemonic: replaced a.txt\n"
        );
    }

    #[test]
    fn existing_regular_is_false_for_new_files_and_dirs() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f.txt");
        assert!(!existing_regular(&f));
        std::fs::write(&f, "x").unwrap();
        assert!(existing_regular(&f));
        assert!(!existing_regular(d.path()));
    }

    #[test]
    fn same_file_path_link_and_different() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.txt");
        let b = d.path().join("b.txt");
        std::fs::write(&a, "x").unwrap();
        std::fs::write(&b, "x").unwrap();
        assert!(same_file(&a, &a));
        assert!(!same_file(&a, &b));
        // An out that does not exist yet is never the same file.
        assert!(!same_file(&d.path().join("new.txt"), &a));
        #[cfg(unix)]
        {
            let l = d.path().join("l.txt");
            std::os::unix::fs::symlink(&a, &l).unwrap();
            assert!(same_file(&a, &l));
            let h = d.path().join("h.txt");
            std::fs::hard_link(&a, &h).unwrap();
            assert!(same_file(&a, &h));
        }
    }

    /// The descriptor case: `input` is `/dev/fd/N` of an open file (on macOS `stat` of that
    /// name does not reach the file, so the fstat branch decides).
    #[cfg(unix)]
    #[test]
    fn same_file_through_a_descriptor_alias() {
        use std::os::fd::AsRawFd;
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.txt");
        std::fs::write(&a, "x").unwrap();
        let f = std::fs::File::open(&a).unwrap();
        let alias = std::path::PathBuf::from(format!("/dev/fd/{}", f.as_raw_fd()));
        assert!(same_file(&a, &alias));
        let other = d.path().join("o.txt");
        std::fs::write(&other, "x").unwrap();
        assert!(!same_file(&other, &alias));
    }
}
