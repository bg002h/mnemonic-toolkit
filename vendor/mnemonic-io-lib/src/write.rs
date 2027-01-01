//! **Creating a file that a bearer artifact may be written into.**
//!
//! Use a trusted filesystem. Owner and permission checks rely on metadata
//! supplied by the mount, including its userspace server on FUSE. A hostile
//! server can report false ownership and read the data.
//!
//! Two writing functions, `write_private` (create or replace) and `write_private_new` (create only), the classifier `existing`, and `same_file`,
//! below. They are here rather than in [`super::channel`] or [`super::fd`]
//! because both of those declare narrower contracts than an effectful write:
//! `channel` is *"classification ONLY"* and says in as many words that
//! `destination` **never touches a path**, and `fd` is *"what was measured about
//! stdout"* — the read side of one file descriptor. Widening either header to
//! admit a path-writer would cost more than a seventh module does.
//!
//! ## Why `0o600` here is mechanism, when `0o044` and `0o077` are not
//!
//! [`super::fd`] refuses to publish a *disqualifying* mask because `me` rules
//! `0o044` and `mt` rules `0o077`, and the crate does not get to settle which
//! of them is right. **That is a disagreement about somebody else's file.**
//!
//! The mode a tool creates *its own* output at is not that question, and the two
//! consumers do not disagree about it: a file this crate's callers create for a
//! bearer artifact is owner-only. So `0o600` is a constant here rather than a
//! parameter. If a third consumer ever needs a different creation mode, that is
//! the moment to add one — not before, and a parameter added speculatively would
//! be the first place a caller could weaken the mode by accident.
//!
//! A FIFO it writes into by name is held to the same rule: one whose mode gives
//! group or other any bit is refused, since a reader it already let in cannot be
//! shut out.
//!
//! ## Is this output one of my inputs
//!
//! [`same_file`] answers that question for the callers that read and write in
//! one run (`--out X` with `X` also an input, or stdin or stdout redirected to
//! it). It is mechanism only: it returns the index of the first matching input
//! and the caller decides the refusal.
//!
//! ## F-244 — the half that is easy to leave out
//!
//! `OpenOptions::mode()` binds **on create only**. Open an existing file with it
//! and the mode on disk is untouched, so `me sysw pack --out stale.bin` over a
//! target already at `0644` left it at `0644` — and that is the case an operator
//! re-running a command actually hits, not an exotic one.
//!
//! The fix is the `set_permissions` call on the **open temp file**, made before
//! any byte is written, and the temp is created `0o600` and renamed over the
//! old file. A path-based `set_permissions` names the file a second time, and
//! between the two calls the name can be made to point somewhere else; a handle
//! cannot be redirected once it is open.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[cfg(test)]
use std::cell::Cell;

/// The steps a test can make fail (test builds only).
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    CreateTemp,
    Preflight,
    Chmod,
    Write,
    Sync,
    Rename,
    RenameToDirectory,
    DirSync,
    Plant,
    Link,
    LinkPlant,
    FallbackWrite,
    RemoveBeforeOpen,
    Swap,
    Metadata,
    /// Not a failure: `euid` returns another uid, so this user's FIFO is another user's.
    NotOwner,
    /// Not a failure: as `NotOwner`, and the name is replaced by a regular file right after the open.
    NotOwnerSwapped,
    /// Not a failure: a path stat of a stream alias finds a device, not the open file, as on macOS.
    AliasStatsAsDevice,
}

#[cfg(test)]
thread_local! {
    static FAULT: Cell<Option<Step>> = const { Cell::new(None) };
}

/// Return the injected error if a test asked for `step` to fail.
#[cfg(test)]
fn fault(step: Step) -> io::Result<()> {
    if FAULT.with(Cell::get) == Some(step) {
        return Err(io::Error::other(format!("injected at {step:?}")));
    }
    Ok(())
}

/// Write `bytes` to `path`, creating or replacing it owner-only.
///
/// For a regular file (or an absent path) the bytes go to a sibling temp file,
/// `<name>.<pid>.<n>.tmp`, created `0o600`, synced, and renamed over the final
/// name, so any error leaves the old file byte-identical. A hard link is
/// replaced at the given name only. Symlinks are resolved on the last
/// component and the target is replaced; the link stays a link. A rename that
/// fails (cross-device, bind mount, busy) is a refusal: there is no copy
/// fallback.
///
/// A standard-stream alias (Unix) names a descriptor N of THIS process:
/// `/dev/stdin`, `/dev/stdout`, `/dev/stderr`, `/dev/fd/N`, or
/// `/proc/{self,thread-self,<own pid>}/fd/N` (also `.../task/T/fd/N`), spelled
/// so as given, after its parent is canonicalised, or at a symlink hop. The
/// bytes go INTO that stream and nothing is truncated: `--out /dev/stdout >> f`
/// appends to `f`, and `{ a; tool --out /dev/fd/3; b; } 3> f` keeps all three
/// in order. Descriptor N is duplicated (its own offset and `O_APPEND`);
/// stdout is flushed and locked first. `0o600` is set on the handle first, unless it
/// is a FIFO or a character device (a pipe, a terminal, `/dev/null`), which keeps
/// its own mode. A failed write can leave part of `bytes` in the stream at its offset (after
/// the earlier contents when it appends). Any
/// other `/proc/` path (`/proc/self/cwd/x`, another process's `/proc/<pid>/`)
/// is a file name like any other: a regular file there is replaced ATOMIC.
///
/// A FIFO, a device, a directory or anything the library cannot classify is
/// written directly: open; a FIFO or character device is written as it is, with its own
/// mode (0.1.6: `/dev/null` is written; before, the mode change failed with `Operation not permitted`); anything else gets
/// `0o600` on the handle, which refuses the write if it fails, and is truncated if it is a regular file; then write.
/// Before any byte is written, a stream another user could read from is refused, whatever path or symlink reached
/// it (Unix; asked of the open handle): a FIFO another user owns, and a character device neither this user nor
/// root owns other than `/dev/null` (a terminal another user opened), with `Permission denied` (EACCES); this
/// user's FIFO whose mode gives group or other any bit, with `PermissionDenied` and the text "a FIFO other users
/// could have opened (mode NNN): use a new FIFO made with mkfifo -m 600".
///
/// Errors are the `std::io::Error` of the system call that failed, unmodified, except those refusals.
/// On non-Unix a warning goes to stderr because owner-only mode cannot be enforced. There is no directory sync.
pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_private_inner(path, bytes, false)
}

/// Rejected a terminal as a binary output destination before writing.
#[derive(Debug)]
pub struct TerminalOutput;
impl std::fmt::Display for TerminalOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a terminal is not a binary output destination")
    }
}
impl std::error::Error for TerminalOutput {}

/// Like [`write_private`], but reject a terminal on the opened handle,
/// including descriptor aliases. The error wraps [`TerminalOutput`].
pub fn write_private_nonterminal(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_private_inner(path, bytes, true)
}

fn check_terminal(file: &File, reject: bool) -> io::Result<()> {
    use std::io::IsTerminal;
    if reject && file.is_terminal() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, TerminalOutput));
    }
    Ok(())
}

#[cfg(not(unix))]
fn warn_no_modes() {
    let _ = writeln!(
        io::stderr().lock(),
        "Warning: owner-only file permissions cannot be enforced here. Use a private destination."
    );
}

// Path::file_name strips a final dot. A spelling requiring a directory
// must fail at open, before creating a sibling for a different name.
fn directory_spelling(path: &Path) -> bool {
    let name = path.as_os_str().as_encoded_bytes();
    name.is_empty() || name.ends_with(b"/") || name.ends_with(b"/.")
}

fn write_private_inner(path: &Path, bytes: &[u8], reject: bool) -> io::Result<()> {
    #[cfg(not(unix))]
    warn_no_modes();
    if directory_spelling(path) {
        return write_direct_checked(path, bytes, reject);
    }
    #[cfg(unix)]
    {
        if let Some(fd) = checked_alias(path)? {
            return write_alias(fd, bytes, reject);
        }
    }
    match classify(path) {
        Some((final_path, replace)) => write_atomic(&final_path, replace, bytes),
        None => write_direct_checked(path, bytes, reject),
    }
}

/// What is at an output name, for §6j J8 of the constellation CLI uniformity spec: a file the tool writes is new unless `--replace` is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Existing {
    /// Nothing at the name, not even a dangling symlink.
    Absent,
    /// A standard-stream alias of this process, a FIFO or a character device, named directly or through symlinks. It is written into (except a stream another user could read, which the writers refuse) and is never "existing".
    Stream,
    /// A directory, a socket or a symlink loop (more than 40 links), directly or through symlinks: a write to it fails, which is the caller's I/O class.
    NotWritable,
    /// Anything else: a regular file, a hard link, a block device, a symlink to one of them, or a dangling symlink.
    Exists,
}

/// Classify `path` without opening or writing it: the stdio-alias test of [`write_private`], then `symlink_metadata`, then the last component's symlink chain, at most 40 links. Other lookup errors except `NotFound` propagate (`EACCES` on a parent directory, `ENOTDIR` from a link through a file), unchanged. So does the `read_link` error of a symlink that disappears or changes type during the walk.
///
/// On non-Unix there is no stdio alias and no stream or socket class: a directory is [`Existing::NotWritable`] and any other entry [`Existing::Exists`] (std reports a device such as `NUL` as a file).
pub fn existing(path: &Path) -> io::Result<Existing> {
    #[cfg(unix)]
    if checked_alias(path)?.is_some() {
        return Ok(Existing::Stream);
    }
    let mut p = path.to_path_buf();
    let mut links = 0u32;
    loop {
        let m = match fs::symlink_metadata(&p) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Ok(if links == 0 {
                    Existing::Absent
                } else {
                    Existing::Exists
                });
            }
            Err(e) => return Err(e),
        };
        let t = m.file_type();
        if t.is_symlink() {
            links += 1;
            if links > 40 {
                return Ok(Existing::NotWritable);
            }
            let link = fs::read_link(&p)?;
            p = if link.is_absolute() {
                link
            } else {
                match p.parent() {
                    Some(d) if !d.as_os_str().is_empty() => d.join(link),
                    _ => link,
                }
            };
            continue;
        }
        if t.is_dir() {
            return Ok(Existing::NotWritable);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileTypeExt;
            if t.is_fifo() || t.is_char_device() {
                return Ok(Existing::Stream);
            }
            if t.is_socket() {
                return Ok(Existing::NotWritable);
            }
        }
        return Ok(Existing::Exists);
    }
}

/// Write `bytes` to `path` as a NEW owner-only file, or into a stream; never replace anything.
///
/// A standard-stream alias is written as [`write_private`] writes it. Otherwise `path` is classified with [`existing`]: [`Existing::Exists`] returns `ErrorKind::AlreadyExists` and touches nothing. [`Existing::Stream`] and [`Existing::NotWritable`] are opened in place without creating or truncating and written (a stream keeps its own mode; a stream another user could read is refused as [`write_private`] refuses it); a directory, socket or link loop fails at that open with its OS error, and anything else found there (a regular file or a block device: the stream was replaced after the check) returns `ErrorKind::AlreadyExists` with nothing written. [`Existing::Absent`]: the bytes go to a sibling temp `<name>.<pid>.<n>.tmp`, created `0o600` and synced, which is then hard-linked to `path`. A link never replaces, so a file that appeared at `path` meanwhile gets `ErrorKind::AlreadyExists` and is untouched. Where the filesystem has no hard links, `path` is created with `create_new` instead and removed again if the write fails. The temp is removed in every case.
///
/// A trailing `/` fails at the open (`Is a directory`) before any temp is written. Errors are the `std::io::Error` of the call that failed, unmodified, except the `AlreadyExists` of an existing name and the refusals of [`write_private`]. On non-Unix a warning goes to stderr because owner-only mode cannot be enforced. There is no directory sync.
pub fn write_private_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    #[cfg(not(unix))]
    warn_no_modes();
    if directory_spelling(path) {
        return write_direct(path, bytes);
    }
    #[cfg(unix)]
    {
        if let Some(fd) = checked_alias(path)? {
            return write_alias(fd, bytes, false);
        }
    }
    match existing(path)? {
        Existing::Exists => Err(io::Error::from(io::ErrorKind::AlreadyExists)),
        Existing::Stream | Existing::NotWritable => open_in_place(path, bytes),
        Existing::Absent => {
            if path.file_name().is_none() {
                open_in_place(path, bytes)
            } else {
                publish_new(path, bytes)
            }
        }
    }
}

/// Open `path` in place (no create, no truncate): a FIFO or character device is
/// written as it is, unless [`refuse_shared_stream`] refuses it; any other handle
/// is `AlreadyExists` with nothing written.
fn open_in_place(path: &Path, bytes: &[u8]) -> io::Result<()> {
    #[cfg(test)]
    if FAULT.with(Cell::get) == Some(Step::RemoveBeforeOpen) {
        fs::remove_file(path)?;
    }
    #[cfg(test)]
    if FAULT.with(Cell::get) == Some(Step::Swap) {
        fs::remove_file(path)?;
        fs::write(path, b"PLANTED")?;
    }
    let mut f = OpenOptions::new().write(true).open(path)?;
    #[cfg(test)]
    swap_after_open(path)?;
    let m = f.metadata()?;
    if is_stream_type(&m) {
        #[cfg(unix)]
        refuse_shared_stream(&m, euid())?;
        f.write_all(bytes)
    } else {
        Err(io::Error::from(io::ErrorKind::AlreadyExists))
    }
}

/// The `Absent` branch of [`write_private_new`]: a temp, then a link that cannot replace.
fn publish_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir: &Path = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d,
        _ => Path::new("."),
    };
    let name = path.file_name().unwrap_or_default();
    #[cfg(unix)]
    sweep_dead_temps(dir, name);
    #[cfg(test)]
    fault(Step::CreateTemp)?;
    let (temp, mut handle) = create_temp(dir, name, std::process::id())?;
    let filled = (|| -> io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            #[cfg(test)]
            fault(Step::Chmod)?;
            handle.set_permissions(fs::Permissions::from_mode(0o600))?;
        }
        #[cfg(test)]
        fault(Step::Write)?;
        handle.write_all(bytes)?;
        sync_temp(&handle)
    })();
    drop(handle);
    if let Err(e) = filled {
        let _ = fs::remove_file(&temp);
        return Err(e);
    }
    #[cfg(test)]
    let hook = FAULT.with(Cell::get);
    #[cfg(test)]
    if hook == Some(Step::Plant) {
        fs::write(path, b"PLANTED")?;
    }
    let linked = {
        #[cfg(test)]
        let injected = matches!(
            hook,
            Some(Step::Link | Step::LinkPlant | Step::FallbackWrite)
        );
        #[cfg(not(test))]
        let injected = false;
        if injected {
            Err(io::Error::other("injected at Link"))
        } else {
            fs::hard_link(&temp, path)
        }
    };
    match linked {
        Ok(()) => {
            let _ = fs::remove_file(&temp);
            #[cfg(unix)]
            sync_dir(dir);
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            let _ = fs::remove_file(&temp);
            Err(e)
        }
        Err(_) => fallback_create(path, bytes, &temp, dir),
    }
}

/// The fallback where the filesystem has no hard links: `create_new` at `path`.
fn fallback_create(path: &Path, bytes: &[u8], temp: &Path, dir: &Path) -> io::Result<()> {
    #[cfg(test)]
    if FAULT.with(Cell::get) == Some(Step::LinkPlant) {
        fs::write(path, b"PLANTED")?;
    }
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = match opts.open(path) {
        Ok(f) => f,
        Err(e) => {
            let _ = fs::remove_file(temp);
            return Err(e);
        }
    };
    let r = (|| -> io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            f.set_permissions(fs::Permissions::from_mode(0o600))?;
        }
        #[cfg(test)]
        fault(Step::FallbackWrite)?;
        f.write_all(bytes)?;
        sync_temp(&f)
    })();
    drop(f);
    if let Err(e) = r {
        let _ = fs::remove_file(path);
        let _ = fs::remove_file(temp);
        return Err(e);
    }
    let _ = fs::remove_file(temp);
    #[cfg(unix)]
    sync_dir(dir);
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

/// DIRECT: open in place, `0o600` on the handle, truncate a regular file, write.
fn write_direct(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_direct_checked(path, bytes, false)
}

fn write_direct_checked(path: &Path, bytes: &[u8], reject: bool) -> io::Result<()> {
    let mut opts = OpenOptions::new();
    opts.write(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path)?;
    check_terminal(&f, reject)?;
    #[cfg(test)]
    swap_after_open(path)?;
    #[cfg(test)]
    fault(Step::Metadata)?;
    let m = f.metadata()?;
    // A FIFO or character device keeps its own mode and is written as it is.
    if is_stream_type(&m) {
        #[cfg(unix)]
        refuse_shared_stream(&m, euid())?;
        return f.write_all(bytes);
    }
    // F-244. `opts.mode()` above did nothing if `path` already existed, so the
    // mode is set a second time on the OPEN FILE -- see the module header for
    // why the handle and not the path.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        #[cfg(test)]
        fault(Step::Chmod)?;
        f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    if m.is_file() {
        f.set_len(0)?;
    }
    f.write_all(bytes)
}

/// Refuse a stream opened by name whose bytes another user could read, asked
/// of the open handle (`fstat`), never of the name, so the path it was reached
/// by (a symlink in any component, planted by anyone) does not matter and a
/// swap after the open changes nothing:
/// - a FIFO another user owns: EACCES (`Permission denied`);
/// - a FIFO this user owns whose mode gives group or other any bit (`mode &
///   0o077`): anyone it let open the FIFO may still hold it open, so a later
///   chmod does not help. `PermissionDenied` with the text "a FIFO other users
///   could have opened (mode NNN): use a new FIFO made with mkfifo -m 600";
/// - a character device neither this user nor root owns, other than the device
///   `/dev/null` names: EACCES. Any user who opens `/dev/ptmx` owns the
///   terminal it gets, and can make it writable to all, so another user's
///   terminal reads back what is written; `/dev/null` is exempt because in a user
///   namespace it belongs to the overflow uid.
///
/// Written: this user's FIFO with no group or other bit, a device this user
/// or root owns, `/dev/null`, and a descriptor (`write_alias`: the shell that
/// opened it was the holder's, and nothing here is asked of it).
#[cfg(unix)]
fn refuse_shared_stream(m: &fs::Metadata, euid: u32) -> io::Result<()> {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    let t = m.file_type();
    // EACCES is 13 on Linux, Apple and the BSDs.
    if t.is_fifo() {
        if m.uid() != euid {
            return Err(io::Error::from_raw_os_error(13));
        }
        let mode = m.mode() & 0o777;
        if mode & 0o077 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "a FIFO other users could have opened (mode {mode:03o}): \
                     use a new FIFO made with mkfifo -m 600"
                ),
            ));
        }
    } else if t.is_char_device() && m.uid() != euid && m.uid() != 0 && !is_dev_null(m) {
        return Err(io::Error::from_raw_os_error(13));
    }
    Ok(())
}

/// The handle is the device `/dev/null` names (same `st_rdev`).
#[cfg(unix)]
fn is_dev_null(m: &fs::Metadata) -> bool {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    fs::metadata("/dev/null").is_ok_and(|n| n.file_type().is_char_device() && n.rdev() == m.rdev())
}

/// `NotOwnerSwapped`: the name now holds a regular file, the handle the FIFO.
#[cfg(test)]
fn swap_after_open(path: &Path) -> io::Result<()> {
    if FAULT.with(Cell::get) == Some(Step::NotOwnerSwapped) {
        fs::remove_file(path)?;
        fs::write(path, b"PLANTED")?;
    }
    Ok(())
}

/// This process's effective uid.
#[cfg(unix)]
fn euid() -> u32 {
    extern "C" {
        fn geteuid() -> u32;
    }
    // SAFETY: geteuid takes no argument and cannot fail.
    let uid = unsafe { geteuid() };
    #[cfg(test)]
    if matches!(
        FAULT.with(Cell::get),
        Some(Step::NotOwner | Step::NotOwnerSwapped)
    ) {
        return uid.wrapping_add(1);
    }
    uid
}

/// A FIFO or a character device (Unix); never on other platforms.
fn is_stream_type(m: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        let t = m.file_type();
        t.is_fifo() || t.is_char_device()
    }
    #[cfg(not(unix))]
    {
        let _ = m;
        false
    }
}

/// True when `path` as given names a descriptor of this process (Unix only).
fn is_stdio_alias(path: &Path) -> bool {
    #[cfg(unix)]
    {
        alias_fd(path).is_some()
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}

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

/// Return a process descriptor named by this path, including permitted
/// symlink chains. This is a classification hint, not authority to write.
pub fn names_stdio_stream(path: &Path) -> Option<i32> {
    #[cfg(unix)]
    {
        checked_alias(path).ok().flatten()
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

// read_link does not enforce the kernel's protected-symlink follow policy.
// Check the original spelling before substituting the process descriptor.
#[cfg(unix)]
fn checked_alias(path: &Path) -> io::Result<Option<i32>> {
    let alias = stdio_alias_of(path);
    if alias.is_some() && spelled_alias(path).is_none() {
        if let Err(e) = fs::metadata(path) {
            // A closed descriptor still needs the ordinary EBADF diagnosis.
            if e.kind() != io::ErrorKind::NotFound {
                return Err(e);
            }
        }
    }
    Ok(alias)
}

/// The descriptor `path` reaches: itself, or a hop of its last component's
/// symlink chain (the walk of `resolve_final`, at most 40 hops).
#[cfg(unix)]
fn stdio_alias_of(path: &Path) -> Option<i32> {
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

/// The descriptor of THIS process `p` names as spelled (spec section 3a): 0,
/// 1, 2 for `/dev/stdin|stdout|stderr`; N for `/dev/fd/N` and `/proc/W/fd/N`,
/// W = `self`, `thread-self`, this pid, `self/task/T` or `<this pid>/task/T`
/// (`thread-self` canonicalises to `<pid>/task/<tid>`). N and T are digits,
/// and the name must exist, so a closed N, another process's thread T or
/// `/dev/fd/01` is `None`. So is every other path: `/proc/self/cwd/x` and
/// `/proc/<another pid>/fd/N` are file names.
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
                // Defence in depth for task paths even when procfs normalizes the alias.
                Some((w, t)) if digits(t) && w != "thread-self" => w,
                Some(_) => return None,
                None => who,
            };
            // This process's pid as THIS /proc numbers it: getpid() differs in a
            // pid namespace that kept its parent's /proc.
            let me = fs::read_link("/proc/self").ok()?;
            // Keep literal self aliases covered independently of canonical PID paths.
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

/// A duplicate of descriptor `fd`, which `stdio_alias_of` returned.
#[cfg(unix)]
fn dup_alias(fd: i32) -> io::Result<std::os::fd::OwnedFd> {
    use std::os::fd::{AsFd, BorrowedFd};
    match fd {
        0 => io::stdin().as_fd().try_clone_to_owned(),
        1 => io::stdout().as_fd().try_clone_to_owned(),
        2 => io::stderr().as_fd().try_clone_to_owned(),
        // SAFETY: `alias_fd` saw `fd`'s name exist, so it was open; the borrow
        // lives for this one fcntl(F_DUPFD_CLOEXEC), which closes nothing. If
        // another thread closed `fd` since, the dup fails with EBADF, or, if the
        // number was reused, duplicates the new file (as std's own stdio would).
        n => unsafe { BorrowedFd::borrow_raw(n) }.try_clone_to_owned(),
    }
}

/// ALIAS: into the stream, never truncated (spec section 3a). Descriptor `fd`
/// is duplicated, so the write lands at the stream's own offset and keeps its
/// `O_APPEND`, whatever `fd` is.
#[cfg(unix)]
fn write_alias(fd: i32, bytes: &[u8], reject: bool) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::io::AsFd;
    // Held across the write: nothing else here prints to stdout in between.
    let mut out = io::stdout().lock();
    if fd != 1 {
        // N may share stdout's file (`>f 3>&1`): what the caller already
        // printed lands first. A broken stdout is the caller's own print's
        // error to report, not this write's.
        let _ = out.flush();
    }
    let owned = if fd == 1 {
        // What the caller already printed lands before the bytes.
        out.flush()?;
        out.as_fd().try_clone_to_owned()?
    } else {
        dup_alias(fd)?
    };
    let mut f = File::from(owned);
    check_terminal(&f, reject)?;
    // A descriptor not open for writing (an input, `/dev/stdin < f`) is
    // refused before its file's mode is touched.
    if !open_for_writing(&f)? {
        return Err(io::Error::from_raw_os_error(9)); // EBADF, as write(2) says
    }
    #[cfg(test)]
    fault(Step::Metadata)?;
    if !is_stream_type(&f.metadata()?) {
        #[cfg(test)]
        fault(Step::Chmod)?;
        f.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    f.write_all(bytes)
}

/// `fcntl(F_GETFL)` access mode is `O_WRONLY` or `O_RDWR`. Declared against
/// the C library std already links (no dependency; spec section 2 item 4).
/// `F_GETFL` = 3, `O_ACCMODE` = 3, `O_RDONLY` = 0 on Linux and Apple.
#[cfg(unix)]
fn open_for_writing(f: &File) -> io::Result<bool> {
    use std::os::raw::c_int;
    use std::os::unix::io::AsRawFd;
    extern "C" {
        fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    }
    // SAFETY: the descriptor belongs to `f`, which outlives the call; F_GETFL
    // takes no third argument and only reads the descriptor's flags.
    let fl = unsafe { fcntl(f.as_raw_fd(), 3) };
    if fl < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(fl & 3 != 0)
}

#[cfg(unix)]
fn dev_ino(m: &fs::Metadata) -> (u64, u64) {
    use std::os::unix::fs::MetadataExt;
    (m.dev(), m.ino())
}

/// Walk the last component's symlink chain (spec section 3 step 2). `None`
/// means DIRECT. `NotFound` ends the walk (an absent path or a dangling link's
/// target), which is the final name.
fn resolve_final(path: &Path) -> Option<PathBuf> {
    let mut p = path.to_path_buf();
    let mut hops = 0u32;
    loop {
        match fs::symlink_metadata(&p) {
            Ok(m) if m.file_type().is_symlink() => {
                hops += 1;
                if hops > 40 {
                    return None;
                }
                let link = fs::read_link(&p).ok()?;
                p = if link.is_absolute() {
                    link
                } else {
                    p.parent()?.join(link)
                };
                // Defence in depth: a later hop can name a stream even if the first did not.
                if is_stdio_alias(&p) {
                    return None;
                }
            }
            Ok(_) => break,
            Err(e) if e.kind() == io::ErrorKind::NotFound => break,
            Err(_) => return None,
        }
    }
    p.file_name()?;
    Some(p)
}

/// Steps 1 to 3. `Some((final name, replace))` is ATOMIC; `None` is DIRECT.
fn classify(path: &Path) -> Option<(PathBuf, bool)> {
    // Keep streams out of atomic replacement even for callers bypassing write_private.
    if is_stdio_alias(path) {
        return None;
    }
    // A trailing slash names a directory, never a file: DIRECT, so the open
    // fails `Is a directory` before any secret byte is written or synced
    // (iolib-trailing-slash-secret-fsync).
    if directory_spelling(path) {
        return None;
    }
    #[cfg(unix)]
    let mut ident = None;
    let replace = match fs::metadata(path) {
        Ok(m) if m.is_file() => {
            #[cfg(unix)]
            {
                ident = Some(dev_ino(&m));
            }
            true
        }
        Ok(_) => return None,
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(_) => return None,
    };
    let fin = resolve_final(path)?;
    if directory_spelling(&fin) {
        return None;
    }
    if replace {
        let m = fs::metadata(&fin).ok()?;
        if !m.is_file() {
            return None;
        }
        #[cfg(unix)]
        if Some(dev_ino(&m)) != ident {
            return None;
        }
    } else {
        match fs::symlink_metadata(&fin) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            _ => return None,
        }
    }
    Some((fin, replace))
}

/// The temp name: `<name>.<pid>.<n>.tmp`, or `mnemonic-io-lib.<pid>.<n>.tmp`
/// when `name` is over 200 bytes (a suffixed name would exceed NAME_MAX).
fn temp_name(name: &OsStr, pid: u32, n: u32) -> OsString {
    let base: &OsStr = if name.as_encoded_bytes().len() <= 200 {
        name
    } else {
        OsStr::new("mnemonic-io-lib")
    };
    let mut out = base.to_os_string();
    out.push(format!(".{pid}.{n}.tmp"));
    out
}

/// Step 3b (architect E7 as refined by architect-secmn-stops-me-gui-1206): a run
/// killed mid-write leaves its 0600 temp beside the target (W2). Before this
/// write creates its own temp, remove each sibling `<base>.<pid>.<n>.tmp` (the
/// base this write's temp uses, both numbers decimal digits) whose pid is not
/// this process's and no longer exists (`kill(pid, 0)` fails with ESRCH), when
/// it is a regular file (not followed) owned by this user. A live pid, a pid
/// that cannot be checked, anything else in the directory: left alone. Errors
/// are ignored and print nothing; the sweep never fails a write.
#[cfg(unix)]
fn sweep_dead_temps(dir: &Path, name: &OsStr) {
    use std::os::raw::c_int;
    use std::os::unix::fs::MetadataExt;
    extern "C" {
        fn kill(pid: c_int, sig: c_int) -> c_int;
        fn geteuid() -> u32;
    }
    // ESRCH is 3 on Linux and Apple.
    const ESRCH: i32 = 3;
    let probe = temp_name(name, 0, 0);
    let probe = probe.as_encoded_bytes();
    let base = &probe[..probe.len() - ".0.0.tmp".len()];
    let own = std::process::id();
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    // SAFETY: geteuid takes no argument and cannot fail.
    let uid = unsafe { geteuid() };
    for e in entries.flatten() {
        let f = e.file_name();
        let Some(pid) = leftover_pid(f.as_encoded_bytes(), base) else {
            continue;
        };
        // Exclude ourselves and process-group selectors before converting to signed pid_t.
        if pid == own || pid == 0 || pid > i32::MAX as u32 {
            continue;
        }
        // SAFETY: signal 0 sends nothing; it only asks whether `pid` exists.
        if unsafe { kill(pid as c_int, 0) } == 0 {
            continue;
        }
        if io::Error::last_os_error().raw_os_error() != Some(ESRCH) {
            continue;
        }
        let p = e.path();
        if let Ok(m) = fs::symlink_metadata(&p) {
            if m.file_type().is_file() && m.uid() == uid {
                let _ = fs::remove_file(&p);
            }
        }
    }
}

/// The pid of `<base>.<pid>.<n>.tmp`, both numbers decimal digits; else None.
#[cfg(unix)]
fn leftover_pid(f: &[u8], base: &[u8]) -> Option<u32> {
    let rest = f
        .strip_prefix(base)?
        .strip_prefix(b".")?
        .strip_suffix(b".tmp")?;
    let dot = rest.iter().position(|&b| b == b'.')?;
    let (pid, n) = (&rest[..dot], &rest[dot + 1..]);
    let digits = |s: &[u8]| !s.is_empty() && s.len() <= 10 && s.iter().all(u8::is_ascii_digit);
    if !digits(pid) || !digits(n) {
        return None;
    }
    std::str::from_utf8(pid).ok()?.parse().ok()
}

/// ATOMIC (spec section 3 steps 4 to 11).
fn write_atomic(fin: &Path, replace: bool, bytes: &[u8]) -> io::Result<()> {
    let dir: &Path = match fin.parent() {
        Some(d) if !d.as_os_str().is_empty() => d,
        _ => Path::new("."),
    };
    let name = fin.file_name().unwrap_or_default();
    let pid = std::process::id();

    // Step 3b: remove a dead writer's leftover temp for this name.
    #[cfg(unix)]
    sweep_dead_temps(dir, name);

    // Step 4: create the temp.
    #[cfg(test)]
    fault(Step::CreateTemp)?;
    let (temp, mut handle) = create_temp(dir, name, pid)?;

    // Steps 5 to 8; any error removes the temp (step 9).
    let r = fill_and_rename(fin, replace, bytes, &temp, &mut handle);
    drop(handle);
    if let Err(e) = r {
        let _ = fs::remove_file(&temp);
        return Err(e);
    }

    // Step 10: the directory sync, whose error is ignored.
    #[cfg(unix)]
    sync_dir(dir);
    Ok(())
}

/// Create the temp `<name>.<pid>.<n>.tmp` (`n` up to 99) with `create_new`, mode `0o600`.
fn create_temp(dir: &Path, name: &OsStr, pid: u32) -> io::Result<(PathBuf, File)> {
    let mut n = 0u32;
    loop {
        let t = dir.join(temp_name(name, pid, n));
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        match opts.open(&t) {
            Ok(f) => return Ok((t, f)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && n < 99 => n += 1,
            Err(e) => return Err(e),
        }
    }
}

/// The directory sync, whose error is ignored.
#[cfg(unix)]
fn sync_dir(dir: &Path) {
    let _ = (|| -> io::Result<()> {
        #[cfg(test)]
        fault(Step::DirSync)?;
        File::open(dir)?.sync_all()
    })();
}

fn fill_and_rename(
    fin: &Path,
    replace: bool,
    bytes: &[u8],
    temp: &Path,
    handle: &mut File,
) -> io::Result<()> {
    // Step 5: preflight (REPLACE only).
    if replace {
        #[cfg(test)]
        fault(Step::Preflight)?;
        let f = OpenOptions::new().write(true).open(fin)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            f.set_permissions(fs::Permissions::from_mode(0o600))?;
        }
        drop(f);
    }
    // Step 6: owner-only on the temp handle.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        #[cfg(test)]
        fault(Step::Chmod)?;
        handle.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    // Step 7: write, sync.
    #[cfg(test)]
    fault(Step::Write)?;
    handle.write_all(bytes)?;
    sync_temp(handle)?;
    // Step 8: rename over the final name; no copy fallback.
    #[cfg(test)]
    fault(Step::Rename)?;
    #[cfg(test)]
    if FAULT.with(Cell::get) == Some(Step::RenameToDirectory) {
        fs::create_dir(fin)?;
    }
    fs::rename(temp, fin)
}

/// Step 7's sync. On Apple targets std's `sync_all` is `fcntl(F_FULLFSYNC)`
/// with no fallback, and SMB and some FUSE volumes refuse it with ENOTSUP
/// (45); there a plain `fsync(2)` runs instead and its result stands, as Go
/// (go#64215) and SQLite do. Any other error is returned unchanged.
fn sync_temp(handle: &File) -> io::Result<()> {
    #[cfg(test)]
    fault(Step::Sync)?;
    full_sync_or_plain(cfg!(target_vendor = "apple"), handle.sync_all(), || {
        plain_fsync(handle)
    })
}

/// The fallback rule of `sync_temp`, separated so every platform can test it.
fn full_sync_or_plain(
    apple: bool,
    full: io::Result<()>,
    plain: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    match full {
        Err(e) if apple && e.raw_os_error() == Some(45) => plain(),
        r => r,
    }
}

/// `fsync(2)` itself: std exposes no plain fsync on Apple targets, and the
/// crate takes no dependency (spec section 2 item 4), so it is declared here
/// against libSystem, which std already links.
#[cfg(target_vendor = "apple")]
fn plain_fsync(handle: &File) -> io::Result<()> {
    use std::os::raw::c_int;
    use std::os::unix::io::AsRawFd;
    extern "C" {
        fn fsync(fd: c_int) -> c_int;
    }
    loop {
        // SAFETY: the descriptor belongs to `handle`, which outlives the call.
        if unsafe { fsync(handle.as_raw_fd()) } == 0 {
            return Ok(());
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

/// Off Apple targets `sync_all` is already the plain sync (never reached:
/// `full_sync_or_plain` falls back only on Apple).
#[cfg(not(target_vendor = "apple"))]
fn plain_fsync(handle: &File) -> io::Result<()> {
    handle.sync_all()
}

/// One side of a "same file" question.
#[derive(Debug, Clone, Copy)]
pub enum Endpoint<'a> {
    /// A path (symlinks followed; an absent path is compared by where it
    /// would be created).
    Path(&'a Path),
    /// This process's standard input.
    Stdin,
    /// This process's standard output.
    Stdout,
}

/// What an endpoint reduces to.
enum Identity {
    #[cfg(unix)]
    Id(u64, u64),
    #[cfg(not(unix))]
    Canon(PathBuf),
    Planned(PathBuf),
    NonRegular,
    Unknown,
}

fn identity_matches(a: &Identity, b: &Identity) -> bool {
    match (a, b) {
        #[cfg(unix)]
        (Identity::Id(d1, i1), Identity::Id(d2, i2)) => d1 == d2 && i1 == i2,
        #[cfg(not(unix))]
        (Identity::Canon(x), Identity::Canon(y)) => x == y,
        // Byte-equal, not component-equal: `Path` equality would fold `a/./x` into `a/x`.
        (Identity::Planned(x), Identity::Planned(y)) => x.as_os_str() == y.as_os_str(),
        _ => false,
    }
}

/// `fs::metadata`, which a test can make answer for a stream alias as macOS does.
fn stat_path(p: &Path) -> io::Result<fs::Metadata> {
    #[cfg(all(test, unix))]
    if FAULT.with(Cell::get) == Some(Step::AliasStatsAsDevice) && stdio_alias_of(p).is_some() {
        return fs::metadata("/dev/null");
    }
    fs::metadata(p)
}

fn path_identity(p: &Path) -> Identity {
    // A stream alias is the file its descriptor is open on. Asked of the
    // descriptor, because on macOS a stat of `/dev/fd/N` finds a device.
    #[cfg(unix)]
    if let Some(fd) = stdio_alias_of(p) {
        return fd_identity(dup_alias(fd));
    }
    match stat_path(p) {
        Ok(m) if m.is_file() => {
            #[cfg(unix)]
            {
                let (d, i) = dev_ino(&m);
                Identity::Id(d, i)
            }
            #[cfg(not(unix))]
            {
                match fs::canonicalize(p) {
                    Ok(c) => Identity::Canon(c),
                    Err(_) => Identity::Unknown,
                }
            }
        }
        Ok(_) => Identity::NonRegular,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let Some(fin) = resolve_final(p) else {
                return Identity::Unknown;
            };
            let Some(name) = fin.file_name() else {
                return Identity::Unknown;
            };
            let dir: &Path = match fin.parent() {
                Some(d) if !d.as_os_str().is_empty() => d,
                _ => Path::new("."),
            };
            match fs::canonicalize(dir) {
                Ok(c) => Identity::Planned(c.join(name)),
                Err(_) => Identity::Unknown,
            }
        }
        Err(_) => Identity::Unknown,
    }
}

#[cfg(unix)]
fn fd_identity(owned: io::Result<std::os::fd::OwnedFd>) -> Identity {
    match owned.map(File::from).and_then(|f| f.metadata()) {
        Ok(m) if m.is_file() => {
            let (d, i) = dev_ino(&m);
            Identity::Id(d, i)
        }
        Ok(_) => Identity::NonRegular,
        Err(_) => Identity::Unknown,
    }
}

fn endpoint_identity(e: Endpoint<'_>) -> Identity {
    match e {
        Endpoint::Path(p) => path_identity(p),
        #[cfg(unix)]
        Endpoint::Stdin => {
            use std::os::fd::AsFd;
            fd_identity(io::stdin().as_fd().try_clone_to_owned())
        }
        #[cfg(unix)]
        Endpoint::Stdout => {
            use std::os::fd::AsFd;
            fd_identity(io::stdout().as_fd().try_clone_to_owned())
        }
        #[cfg(not(unix))]
        Endpoint::Stdin | Endpoint::Stdout => Identity::Unknown,
    }
}

/// The index of the FIRST entry of `inputs` that is the same file as `out`, or
/// `None`. Never an error: a lookup that fails matches nothing, because the
/// write or read that follows reports it.
///
/// A regular file is identified by `(dev, ino)` on Unix and by its canonical
/// path on Windows; an absent path by its canonical directory plus its final
/// name. A path that names a descriptor of this process (`/dev/stdout`,
/// `/dev/fd/N`; Unix) is the file that descriptor is open on. A pipe, tty or
/// device (`NonRegular`) and a failed lookup (`Unknown`) never match anything,
/// so a terminal shared by stdin and stdout is never "the same file". Limits:
/// two absent paths that differ only in letter case on a case-insensitive
/// filesystem do not match; on Windows a hard link and a
/// redirected stdin or stdout are not detected (std exposes no stable file id).
pub fn same_file(out: Endpoint<'_>, inputs: &[Endpoint<'_>]) -> Option<usize> {
    let o = endpoint_identity(out);
    if matches!(o, Identity::NonRegular | Identity::Unknown) {
        return None;
    }
    inputs
        .iter()
        .position(|i| identity_matches(&o, &endpoint_identity(*i)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output, Stdio};

    #[cfg(unix)]
    fn mode_of(p: &std::path::Path) -> u32 {
        std::fs::metadata(p).unwrap().permissions().mode() & 0o777
    }

    /// Sorted entry names of `d`.
    fn names(d: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(d)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        v.sort();
        v
    }

    /// The child harness: the test binary re-executes itself with
    /// `--exact write::tests::child --nocapture`. `ulimit` is `None` (no `sh`),
    /// `Some(true)` (`sh`, SIGXFSZ ignored, `ulimit -f 1`) or `Some(false)`
    /// (`sh`, `ulimit -f 1`, signal left at its default).
    fn run_child(row: &str, target: &Path, stdout: Stdio, ulimit: Option<bool>) -> Output {
        let exe = std::env::current_exe().unwrap();
        let mut cmd = match ulimit {
            None => Command::new(&exe),
            Some(trap) => {
                let mut c = Command::new("sh");
                let script = if trap {
                    "trap '' XFSZ; ulimit -f 1; exec \"$0\" \"$@\""
                } else {
                    "ulimit -f 1; exec \"$0\" \"$@\""
                };
                c.arg("-c").arg(script).arg(&exe);
                c
            }
        };
        cmd.args(["--exact", "write::tests::child", "--nocapture"])
            .env("MNEMONIC_IO_LIB_CHILD", row)
            .env("MNEMONIC_IO_LIB_TARGET", target)
            .stdin(Stdio::piped())
            .stdout(stdout)
            .stderr(Stdio::piped());
        cmd.output().unwrap()
    }

    fn show(r: Option<usize>) -> String {
        match r {
            Some(i) => format!("Some({i})"),
            None => "None".to_string(),
        }
    }

    /// Not a row: the body of the child processes the rows above start. It
    /// returns at once when `MNEMONIC_IO_LIB_CHILD` is unset.
    #[test]
    fn child() {
        let Ok(row) = std::env::var("MNEMONIC_IO_LIB_CHILD") else {
            return;
        };
        let target = PathBuf::from(std::env::var_os("MNEMONIC_IO_LIB_TARGET").unwrap_or_default());
        let r: std::io::Result<String> = match row.as_str() {
            "W1" | "W2" => write_private(&target, &[b'N'; 4096]).map(|()| "Ok".to_string()),
            "W10" => write_private(Path::new("/dev/stdout"), b"via-dev-stdout")
                .map(|()| "Ok".to_string()),
            "W17" => write_private(Path::new("/dev/stdout"), b"via").map(|()| "Ok".to_string()),
            "W19" => write_private(Path::new("/dev/fd/1"), b"via").map(|()| "Ok".to_string()),
            "W20" => write_private(Path::new("/dev/stdout"), b"NEW\n").map(|()| "Ok".to_string()),
            "W21" => write_private(Path::new("/dev/fd/1"), b"NEW\n").map(|()| "Ok".to_string()),
            "W22" => {
                print!("before-the-write|");
                let r = write_private(Path::new("/dev/stdout"), b"via-dev-stdout\n");
                println!("after-the-write");
                r.map(|()| "Ok".to_string())
            }
            "W23" | "W24" | "W29" => write_private(&target, b"NEW\n").map(|()| "Ok".to_string()),
            "W25" => {
                std::env::set_current_dir(target.parent().unwrap()).unwrap();
                write_private(
                    &Path::new("/proc/self/cwd").join(target.file_name().unwrap()),
                    b"NEW\n",
                )
                .map(|()| "Ok".to_string())
            }
            "W28" => write_private(Path::new("/dev/fd/3"), b"NEW\n").map(|()| "Ok".to_string()),
            "W30" => write_private(Path::new("/dev/fd/01"), b"NEW\n").map(|()| "Ok".to_string()),
            "W31" => write_private(Path::new("/dev/fd/3"), b"NEW\n").map(|()| "Ok".to_string()),
            "W32" => write_private(&target, b"NEW\n").map(|()| "Ok".to_string()),
            "W33" => {
                print!("before-the-write|");
                let r = write_private(Path::new("/dev/fd/3"), b"NEW\n");
                println!("after-the-write");
                r.map(|()| "Ok".to_string())
            }
            "W34" => write_private(Path::new("/dev/fd/1/."), b"NEW\n").map(|()| "Ok".to_string()),
            "D2" => write_private(Path::new("/dev/stdout"), b"NEW\n").map(|()| "Ok".to_string()),
            "D3" => {
                FAULT.with(|c| c.set(Some(Step::Chmod)));
                write_private(Path::new("/dev/stdout"), b"NEW\n").map(|()| "Ok".to_string())
            }
            "D7" => {
                FAULT.with(|c| c.set(Some(Step::Metadata)));
                write_private(Path::new("/dev/stdout"), b"NEW\n").map(|()| "Ok".to_string())
            }
            "N12" => (|| -> std::io::Result<String> {
                write_private_new(&target.join("a"), b"A")?;
                FAULT.with(|c| c.set(Some(Step::Link)));
                let r = write_private_new(&target.join("b"), b"B");
                FAULT.with(|c| c.set(None));
                r?;
                File::create(target.join("c"))?;
                Ok("Ok".to_string())
            })(),
            "N21" => write_private_new(Path::new("bare"), b"created").map(|()| "Ok".to_string()),
            "N17" => write_private_new(Path::new("/dev/stdout"), b"via-dev-stdout")
                .map(|()| "Ok".to_string()),
            "S7" => Ok(show(same_file(
                Endpoint::Path(&target),
                &[Endpoint::Stdout],
            ))),
            "S8" => Ok(show(same_file(Endpoint::Stdout, &[Endpoint::Stdin]))),
            "S11" => Ok(show(same_file(Endpoint::Path(&target), &[Endpoint::Stdin]))),
            "S13" => {
                FAULT.with(|c| c.set(Some(Step::AliasStatsAsDevice)));
                Ok(show(same_file(
                    Endpoint::Path(Path::new("/dev/stdout")),
                    &[Endpoint::Path(&target)],
                )))
            }
            "F1" | "F2" => write_private_new(&target, b"SECRET-BYTES").map(|()| "Ok".to_string()),
            "F3" => write_private(&target, b"SECRET-BYTES").map(|()| "Ok".to_string()),
            "F5" => write_private_new(Path::new("/dev/null"), b"NEW\n")
                .and_then(|()| write_private(Path::new("/dev/null"), b"NEW\n"))
                .map(|()| "Ok".to_string()),
            "F6" => {
                write_private(Path::new("/dev/fd/3"), b"SECRET-BYTES").map(|()| "Ok".to_string())
            }
            "G7R" => write_private(Path::new("/dev/zero"), b"NEW\n").map(|()| "Ok".to_string()),
            "G7" => write_private_new(Path::new("/dev/zero"), b"NEW\n").map(|()| "Ok".to_string()),
            other => panic!("unknown child row {other}"),
        };
        match r {
            Ok(v) => eprintln!("child-result: {v}"),
            Err(e) => {
                match e.raw_os_error() {
                    Some(n) => eprintln!("child-result: Err raw_os_error={n}"),
                    None => eprintln!("child-result: Err raw_os_error=none msg={e}"),
                }
                std::process::exit(3);
            }
        }
    }

    const OLD_CARD: &[u8] = b"OLD-VALID-CARD\n";

    /// W1: ENOSPC-class failure (EFBIG via `ulimit -f 1`) keeps the old file.
    #[cfg(unix)]
    #[test]
    fn a_failed_write_leaves_the_old_file_byte_identical() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("card.txt");
        std::fs::write(&t, OLD_CARD).unwrap();
        let out = run_child("W1", &t, Stdio::piped(), Some(true));
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(
            err.contains("child-result: Err raw_os_error=27"),
            "child stderr: {err}"
        );
        assert_eq!(out.status.code(), Some(3), "child stderr: {err}");
        assert_eq!(
            std::fs::read(&t).unwrap(),
            OLD_CARD,
            "the old file must be byte-identical"
        );
        assert_eq!(names(d.path()), vec!["card.txt".to_string()]);
    }

    /// W2: a run killed mid-write (SIGXFSZ) keeps the old file and leaves one
    /// named owner-only temp.
    #[cfg(unix)]
    #[test]
    fn a_killed_run_leaves_the_old_file_and_a_named_owner_only_leftover() {
        use std::os::unix::process::ExitStatusExt;
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("card.txt");
        std::fs::write(&t, OLD_CARD).unwrap();
        let out = run_child("W2", &t, Stdio::piped(), Some(false));
        assert_eq!(out.status.signal(), Some(25), "status: {:?}", out.status);
        assert_eq!(std::fs::read(&t).unwrap(), OLD_CARD);
        let others: Vec<String> = names(d.path())
            .into_iter()
            .filter(|n| n != "card.txt")
            .collect();
        // macOS does not always leave the temp file: the killed writer can still
        // get to remove it. The old file is intact either way.
        if cfg!(target_os = "macos") && others.is_empty() {
            return;
        }
        assert_eq!(others.len(), 1, "entries: {others:?}");
        let n = &others[0];
        let mid = n
            .strip_prefix("card.txt.")
            .and_then(|r| r.strip_suffix(".tmp"))
            .unwrap_or_else(|| panic!("leftover name {n}"));
        let parts: Vec<&str> = mid.split('.').collect();
        assert!(
            parts.len() == 2
                && parts
                    .iter()
                    .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())),
            "leftover name {n}"
        );
        let lp = d.path().join(n);
        assert_eq!(mode_of(&lp), 0o600);
        let body = std::fs::read(&lp).unwrap();
        // macOS's sh counts `ulimit -f 1` as 1024 bytes where Linux's counts 512.
        assert_eq!(
            body.len(),
            if cfg!(target_os = "macos") { 1024 } else { 512 }
        );
        assert!(body.iter().all(|b| *b == b'N'));
    }

    /// W3: a hard-linked target is replaced at the given name only.
    #[cfg(unix)]
    #[test]
    fn a_hard_linked_target_is_replaced_at_that_name_only() {
        use std::os::unix::fs::MetadataExt;
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a");
        let b = d.path().join("b");
        std::fs::write(&a, b"old").unwrap();
        std::fs::hard_link(&a, &b).unwrap();
        write_private(&a, b"new").unwrap();
        assert_eq!(std::fs::read(&a).unwrap(), b"new");
        assert_eq!(std::fs::read(&b).unwrap(), b"old");
        assert_eq!(std::fs::metadata(&a).unwrap().nlink(), 1);
        assert_eq!(std::fs::metadata(&b).unwrap().nlink(), 1);
    }

    /// W4: an unwritable directory fails closed before the old file is touched.
    #[cfg(unix)]
    #[test]
    fn an_unwritable_directory_fails_closed_before_the_old_file_is_touched() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("card.txt");
        std::fs::write(&t, b"old").unwrap();
        std::fs::set_permissions(&t, std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o500)).unwrap();
        let probe = d.path().join("probe");
        if std::fs::File::create(&probe).is_ok() {
            std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
            panic!("precondition: the directory is still writable (running as root?)");
        }
        let before = names(d.path());
        let r = write_private(&t, b"new");
        let after = names(d.path());
        let mode = mode_of(&t);
        let bytes = std::fs::read(&t).unwrap();
        std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        let e = r.expect_err("a directory the holder cannot write must refuse");
        assert_eq!(e.raw_os_error(), Some(13));
        assert_eq!(bytes, b"old");
        assert_eq!(mode, 0o644);
        assert_eq!(before, after);
    }

    /// W5: an absent target is created owner-only with no leftover.
    #[test]
    fn an_absent_target_is_created_owner_only_with_no_leftover() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("card.txt");
        write_private(&t, b"bytes").unwrap();
        assert_eq!(std::fs::read(&t).unwrap(), b"bytes");
        #[cfg(unix)]
        assert_eq!(mode_of(&t), 0o600);
        assert_eq!(names(d.path()), vec!["card.txt".to_string()]);
    }

    /// W6: a read-only target is refused and kept.
    #[cfg(unix)]
    #[test]
    fn a_read_only_target_is_refused_and_kept() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("card.txt");
        std::fs::write(&t, b"old").unwrap();
        std::fs::set_permissions(&t, std::fs::Permissions::from_mode(0o400)).unwrap();
        let e = write_private(&t, b"new").expect_err("a read-only target must refuse");
        assert_eq!(e.raw_os_error(), Some(13));
        assert_eq!(std::fs::read(&t).unwrap(), b"old");
        assert_eq!(names(d.path()), vec!["card.txt".to_string()]);
    }

    /// W7: a symlink is written through and stays a link.
    #[cfg(unix)]
    #[test]
    fn a_symlink_is_written_through_and_stays_a_link() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("A");
        let b = d.path().join("B");
        std::fs::create_dir(&a).unwrap();
        std::fs::create_dir(&b).unwrap();
        std::fs::write(b.join("real"), b"old").unwrap();
        let link = a.join("link");
        std::os::unix::fs::symlink("../B/real", &link).unwrap();
        write_private(&link, b"new").unwrap();
        assert_eq!(std::fs::read(b.join("real")).unwrap(), b"new");
        assert_eq!(mode_of(&b.join("real")), 0o600);
        assert!(std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(
            std::fs::read_link(&link).unwrap(),
            PathBuf::from("../B/real")
        );
        assert_eq!(names(&a), vec!["link".to_string()]);
        assert_eq!(names(&b), vec!["real".to_string()]);
    }

    /// W8: a dangling symlink creates its target owner-only.
    #[cfg(unix)]
    #[test]
    fn a_dangling_symlink_creates_its_target_owner_only() {
        let d = tempfile::tempdir().unwrap();
        let link = d.path().join("link");
        std::os::unix::fs::symlink("missing", &link).unwrap();
        write_private(&link, b"bytes").unwrap();
        let m = d.path().join("missing");
        assert_eq!(std::fs::read(&m).unwrap(), b"bytes");
        assert_eq!(mode_of(&m), 0o600);
        assert!(std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(
            names(d.path()),
            vec!["link".to_string(), "missing".to_string()]
        );
    }

    /// W9: a FIFO target is written directly (run under `timeout 60`: a wrong
    /// classification can hang here).
    #[cfg(unix)]
    #[test]
    fn a_fifo_target_is_written_directly() {
        use std::io::Read;
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("pipe");
        let st = Command::new("mkfifo")
            .args(["-m", "600"])
            .arg(&t)
            .status()
            .unwrap();
        assert!(st.success(), "mkfifo failed");
        let rp = t.clone();
        let reader = std::thread::spawn(move || {
            let mut v = Vec::new();
            std::fs::File::open(rp)
                .unwrap()
                .read_to_end(&mut v)
                .unwrap();
            v
        });
        write_private(&t, b"fifo-bytes").unwrap();
        assert_eq!(reader.join().unwrap(), b"fifo-bytes");
        assert_eq!(names(d.path()), vec!["pipe".to_string()]);
    }

    /// W10: `/dev/stdout` on a pipe is written directly.
    #[cfg(unix)]
    #[test]
    fn dev_stdout_on_a_pipe_is_written_directly() {
        let d = tempfile::tempdir().unwrap();
        let out = run_child("W10", d.path(), Stdio::piped(), None);
        let so = String::from_utf8_lossy(&out.stdout).to_string();
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(so.contains("via-dev-stdout"), "child stdout: {so}");
        assert!(se.contains("child-result: Ok"), "child stderr: {se}");
    }

    /// W11: a 250-byte file name is written.
    #[test]
    fn a_250_byte_file_name_is_written() {
        let d = tempfile::tempdir().unwrap();
        let name = "a".repeat(250);
        let t = d.path().join(&name);
        write_private(&t, b"bytes").unwrap();
        assert_eq!(std::fs::read(&t).unwrap(), b"bytes");
        assert_eq!(names(d.path()), vec![name]);
    }

    /// W17: `/dev/stdout` on a regular file is written into the open stream (same inode, 0600; since 0.1.3 never truncated, so libtest's own lines may come first).
    #[cfg(unix)]
    #[test]
    fn dev_stdout_on_a_regular_file_is_written_directly() {
        use std::os::unix::fs::MetadataExt;
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        std::fs::write(&f, b"OLD").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
        let ino = std::fs::metadata(&f).unwrap().ino();
        let sf = std::fs::OpenOptions::new().write(true).open(&f).unwrap();
        let out = run_child("W17", &f, Stdio::from(sf), None);
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(se.contains("child-result: Ok"), "child stderr: {se}");
        assert_eq!(std::fs::metadata(&f).unwrap().ino(), ino);
        assert!(String::from_utf8_lossy(&std::fs::read(&f).unwrap()).contains("via"));
        assert_eq!(mode_of(&f), 0o600);
        assert_eq!(names(d.path()), vec!["f".to_string()]);
    }

    /// W19: `/dev/fd/1` on a regular file is written into the open stream (same inode; never truncated).
    #[cfg(unix)]
    #[test]
    fn dev_fd_1_on_a_regular_file_is_written_directly() {
        use std::os::unix::fs::MetadataExt;
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        std::fs::write(&f, b"OLD").unwrap();
        let ino = std::fs::metadata(&f).unwrap().ino();
        let sf = std::fs::OpenOptions::new().write(true).open(&f).unwrap();
        let out = run_child("W19", &f, Stdio::from(sf), None);
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(se.contains("child-result: Ok"), "child stderr: {se}");
        assert_eq!(
            std::fs::metadata(&f).unwrap().ino(),
            ino,
            "inode replaced via /dev/fd/1"
        );
        assert!(String::from_utf8_lossy(&std::fs::read(&f).unwrap()).contains("via"));
    }

    /// W20-W24 helper: `row` with stdout = `f` opened for APPEND (the shell's
    /// `>>`), `f` holding `EARLIER\n` at 0644; returns `f`'s text.
    #[cfg(unix)]
    fn appended_run(row: &str, target: &Path, f: &Path) -> String {
        std::fs::write(f, b"EARLIER\n").unwrap();
        std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o644)).unwrap();
        let sf = std::fs::OpenOptions::new().append(true).open(f).unwrap();
        let out = run_child(row, target, Stdio::from(sf), None);
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(se.contains("child-result: Ok"), "child stderr: {se}");
        String::from_utf8_lossy(&std::fs::read(f).unwrap()).to_string()
    }

    /// W20: `--out /dev/stdout >> f` keeps f's earlier lines (triage-io-lib-dev-stdout-append).
    #[cfg(unix)]
    #[test]
    fn dev_stdout_appended_to_a_file_keeps_its_earlier_lines() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        let s = appended_run("W20", &f, &f);
        assert!(s.starts_with("EARLIER\n"), "earlier lines lost: {s:?}");
        assert!(s.contains("NEW\n"), "{s:?}");
        assert_eq!(mode_of(&f), 0o600);
        assert_eq!(names(d.path()), vec!["f".to_string()]);
    }

    /// W21: the same through `/dev/fd/1`.
    #[cfg(unix)]
    #[test]
    fn dev_fd_1_appended_to_a_file_keeps_its_earlier_lines() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        let s = appended_run("W21", &f, &f);
        assert!(s.starts_with("EARLIER\n"), "earlier lines lost: {s:?}");
        assert!(s.contains("NEW\n"), "{s:?}");
        assert_eq!(names(d.path()), vec!["f".to_string()]);
    }

    /// W22: `{ printf before; tool --out /dev/stdout; echo after; } > f` keeps all three, in order.
    #[cfg(unix)]
    #[test]
    fn dev_stdout_keeps_the_stream_order_in_a_redirected_file() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        let sf = std::fs::File::create(&f).unwrap();
        let out = run_child("W22", &f, Stdio::from(sf), None);
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(se.contains("child-result: Ok"), "child stderr: {se}");
        let s = String::from_utf8_lossy(&std::fs::read(&f).unwrap()).to_string();
        let at = |m: &str| {
            s.find(m)
                .unwrap_or_else(|| panic!("{m:?} missing from {s:?}"))
        };
        assert!(at("before-the-write|") < at("via-dev-stdout\n"), "{s:?}");
        assert!(at("via-dev-stdout\n") < at("after-the-write\n"), "{s:?}");
    }

    /// W23: a symlink to `/dev/stdout` is the alias, not a file to truncate.
    #[cfg(unix)]
    #[test]
    fn a_link_to_dev_stdout_appended_to_a_file_keeps_its_earlier_lines() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        let l = d.path().join("l");
        std::os::unix::fs::symlink("/dev/stdout", &l).unwrap();
        let s = appended_run("W23", &l, &f);
        assert!(s.starts_with("EARLIER\n"), "earlier lines lost: {s:?}");
        assert!(s.contains("NEW\n"), "{s:?}");
        assert!(std::fs::symlink_metadata(&l)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(names(d.path()), vec!["f".to_string(), "l".to_string()]);
    }

    /// W24: `d/1` with `d` -> `/dev/fd` is the alias it spells, not ATOMIC over stdout's file.
    #[cfg(unix)]
    #[test]
    fn a_name_under_a_link_to_dev_fd_appended_to_a_file_keeps_its_earlier_lines() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        let fd = d.path().join("fd");
        std::os::unix::fs::symlink("/dev/fd", &fd).unwrap();
        let s = appended_run("W24", &fd.join("1"), &f);
        assert!(s.starts_with("EARLIER\n"), "earlier lines lost: {s:?}");
        assert!(s.contains("NEW\n"), "{s:?}");
        assert_eq!(names(d.path()), vec!["f".to_string(), "fd".to_string()]);
    }

    /// W25-W27 helper: `f` holds `OLD_CARD` at 0644; returns its inode.
    #[cfg(target_os = "linux")]
    fn old_card(f: &Path) -> u64 {
        use std::os::unix::fs::MetadataExt;
        std::fs::write(f, OLD_CARD).unwrap();
        std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::metadata(f).unwrap().ino()
    }

    /// W25-W27 helper: `f` is exactly the new bytes, 0600, and a new inode (temp+rename).
    #[cfg(target_os = "linux")]
    fn assert_replaced(f: &Path, ino: u64) {
        use std::os::unix::fs::MetadataExt;
        assert_eq!(
            String::from_utf8_lossy(&std::fs::read(f).unwrap()),
            "NEW\n",
            "not replaced by exactly the new bytes"
        );
        assert_eq!(mode_of(f), 0o600);
        assert_ne!(
            std::fs::metadata(f).unwrap().ino(),
            ino,
            "written in place, not temp+rename"
        );
    }

    /// W25: a `/proc/self/cwd/...` path is a file name, not an alias: ATOMIC.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_proc_self_cwd_path_onto_a_file_is_replaced_atomically() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        let ino = old_card(&f);
        let out = run_child("W25", &f, Stdio::null(), None);
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(se.contains("child-result: Ok"), "child stderr: {se}");
        assert_replaced(&f, ino);
        assert_eq!(names(d.path()), vec!["f".to_string()]);
    }

    /// W26: a `/proc/self/root/...` path is a file name, not an alias: ATOMIC.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_proc_self_root_path_onto_a_file_is_replaced_atomically() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        let ino = old_card(&f);
        write_private(
            &Path::new("/proc/self/root").join(f.strip_prefix("/").unwrap()),
            b"NEW\n",
        )
        .unwrap();
        assert_replaced(&f, ino);
        assert_eq!(names(d.path()), vec!["f".to_string()]);
    }

    /// W27: a link to a `/proc/self/root/...` path is walked to the real file, which is replaced.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_link_to_a_proc_self_root_path_is_written_through_and_stays_a_link() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        let l = d.path().join("l");
        let ino = old_card(&f);
        std::os::unix::fs::symlink(
            Path::new("/proc/self/root").join(f.strip_prefix("/").unwrap()),
            &l,
        )
        .unwrap();
        write_private(&l, b"NEW\n").unwrap();
        assert_replaced(&f, ino);
        assert!(std::fs::symlink_metadata(&l)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(names(d.path()), vec!["f".to_string(), "l".to_string()]);
    }

    /// W28: `{ echo a >&3; tool --out /dev/fd/3; echo b >&3; } 3> f` keeps all three, in order.
    #[cfg(unix)]
    #[test]
    fn dev_fd_3_keeps_the_stream_order_in_a_redirected_file() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        std::fs::write(&f, b"EARLIER\n").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
        let out = Command::new("sh")
            .arg("-c")
            .arg("{ echo a >&3; \"$0\" --exact write::tests::child --nocapture; echo b >&3; } 3>\"$1\"")
            .arg(std::env::current_exe().unwrap())
            .arg(&f)
            .env("MNEMONIC_IO_LIB_CHILD", "W28")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(se.contains("child-result: Ok"), "child stderr: {se}");
        assert_eq!(
            String::from_utf8_lossy(&std::fs::read(&f).unwrap()),
            "a\nNEW\nb\n"
        );
        assert_eq!(mode_of(&f), 0o600);
    }

    /// W29: `d/1` with `d` -> `/proc/thread-self/fd` is the alias it spells (guard).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_name_under_a_link_to_proc_thread_self_fd_appended_to_a_file_keeps_its_earlier_lines() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        let fd = d.path().join("fd");
        std::os::unix::fs::symlink("/proc/thread-self/fd", &fd).unwrap();
        let s = appended_run("W29", &fd.join("1"), &f);
        assert!(s.starts_with("EARLIER\n"), "earlier lines lost: {s:?}");
        assert!(s.contains("NEW\n"), "{s:?}");
        assert_eq!(names(d.path()), vec!["f".to_string(), "fd".to_string()]);
    }

    /// W30: a descriptor name the kernel lacks (`/dev/fd/01`) is not an alias: the normal path's ENOENT.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_descriptor_name_the_kernel_lacks_is_refused() {
        let out = run_child("W30", Path::new(""), Stdio::piped(), None);
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(
            se.contains("child-result: Err raw_os_error=2"),
            "child stderr: {se}"
        );
        assert!(!String::from_utf8_lossy(&out.stdout).contains("NEW"));
    }

    /// W31: a descriptor open read-only (`3< f`) is refused before its file's mode changes.
    #[cfg(unix)]
    #[test]
    fn a_read_only_descriptor_is_refused_before_its_mode_changes() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        std::fs::write(&f, OLD_CARD).unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
        let out = Command::new("sh")
            .arg("-c")
            .arg("\"$0\" --exact write::tests::child --nocapture 3<\"$1\"")
            .arg(std::env::current_exe().unwrap())
            .arg(&f)
            .env("MNEMONIC_IO_LIB_CHILD", "W31")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(
            se.contains("child-result: Err raw_os_error=9"),
            "child stderr: {se}"
        );
        assert_eq!(std::fs::read(&f).unwrap(), OLD_CARD);
        assert_eq!(mode_of(&f), 0o644, "an input's mode was changed");
    }

    /// W32: in a pid namespace that kept its parent's `/proc` (getpid() is 1,
    /// `/proc/self` is the outer pid), `d/1` with `d` -> `/dev/fd` is still the
    /// alias. Needs unprivileged user namespaces; says SKIP when they are off.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_name_under_a_link_to_dev_fd_in_a_pid_namespace_keeps_its_earlier_lines() {
        let ok = Command::new("unshare")
            .args(["-Urpf", "--kill-child", "true"])
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            eprintln!("W32 SKIP: unshare -Urpf unavailable");
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        let fd = d.path().join("fd");
        std::os::unix::fs::symlink("/dev/fd", &fd).unwrap();
        std::fs::write(&f, b"EARLIER\n").unwrap();
        let out = Command::new("unshare")
            .args(["-Urpf", "--kill-child", "sh", "-c"])
            .arg("\"$0\" --exact write::tests::child --nocapture >>\"$1\"")
            .arg(std::env::current_exe().unwrap())
            .arg(&f)
            .env("MNEMONIC_IO_LIB_CHILD", "W32")
            .env("MNEMONIC_IO_LIB_TARGET", fd.join("1"))
            .stdin(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(se.contains("child-result: Ok"), "child stderr: {se}");
        let s = String::from_utf8_lossy(&std::fs::read(&f).unwrap()).to_string();
        assert!(s.starts_with("EARLIER\n"), "earlier lines lost: {s:?}");
        assert!(s.contains("NEW\n"), "{s:?}");
    }

    /// W33: `tool --out /dev/fd/3 >f 3>&1` keeps the stream order: stdout is flushed for every N.
    #[cfg(unix)]
    #[test]
    fn dev_fd_3_onto_stdouts_file_keeps_the_stream_order() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        let out = Command::new("sh")
            .arg("-c")
            .arg("\"$0\" --exact write::tests::child --nocapture >\"$1\" 3>&1")
            .arg(std::env::current_exe().unwrap())
            .arg(&f)
            .env("MNEMONIC_IO_LIB_CHILD", "W33")
            .stdin(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(se.contains("child-result: Ok"), "child stderr: {se}");
        let s = String::from_utf8_lossy(&std::fs::read(&f).unwrap()).to_string();
        assert!(
            s.contains("before-the-write|NEW\nafter-the-write"),
            "order lost: {s:?}"
        );
    }

    /// W34: `/dev/fd/1/.`, a name the kernel lacks (ENOTDIR), is not an alias.
    #[cfg(unix)]
    #[test]
    fn a_descriptor_name_with_a_trailing_dot_is_refused() {
        let out = run_child("W34", Path::new(""), Stdio::piped(), None);
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        // macOS answers this name with ENOENT (2) where Linux answers ENOTDIR (20).
        let refused = se.contains("child-result: Err raw_os_error=20")
            || (cfg!(target_os = "macos") && se.contains("child-result: Err raw_os_error=2\n"));
        assert!(refused, "child stderr: {se}");
        assert!(!String::from_utf8_lossy(&out.stdout).contains("NEW"));
    }

    /// W35: another process's `/proc/<pid>/fd/N` is a file name, never this process's descriptor N.
    #[cfg(target_os = "linux")]
    #[test]
    fn another_processs_descriptor_path_is_not_an_alias() {
        use std::io::{BufRead, BufReader};
        use std::os::unix::io::AsRawFd;
        let d = tempfile::tempdir().unwrap();
        let (f, g) = (d.path().join("f"), d.path().join("g"));
        std::fs::write(&f, OLD_CARD).unwrap();
        let h = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&g)
            .unwrap();
        let n = h.as_raw_fd();
        assert!(n <= 9, "sh redirects only 0-9, got {n}");
        let mut c = Command::new("sh")
            .arg("-c")
            .arg(format!("exec {n}>>\"$0\"; echo ready >&2; read x"))
            .arg(&f)
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(c.stderr.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        assert_eq!(line, "ready\n");
        let r = write_private(Path::new(&format!("/proc/{}/fd/{n}", c.id())), b"NEW\n");
        let _ = c.kill();
        let _ = c.wait();
        assert!(r.is_ok(), "{r:?}");
        assert_eq!(
            std::fs::read(&g).unwrap(),
            b"",
            "this process's fd {n} was written"
        );
        assert_eq!(
            std::fs::read(&f).unwrap(),
            b"NEW\n",
            "the file behind the name was not replaced"
        );
    }

    /// W36: write_private through `/dev/fd/N` leaves the caller's descriptor open (a dup, never a close).
    #[cfg(unix)]
    #[test]
    fn an_alias_write_leaves_the_callers_descriptor_open() {
        use std::os::unix::io::AsRawFd;
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        let h = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&f)
            .unwrap();
        let n = h.as_raw_fd();
        #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
        let mut spellings = vec![format!("/dev/fd/{n}")];
        #[cfg(target_os = "linux")]
        {
            let pid = std::process::id();
            let ts = std::fs::read_link("/proc/thread-self").unwrap();
            spellings.extend([
                format!("/proc/self/fd/{n}"),
                format!("/proc/thread-self/fd/{n}"),
                format!("/proc/{pid}/fd/{n}"),
                format!(
                    "/proc/self/task/{}/fd/{n}",
                    ts.file_name().unwrap().to_str().unwrap()
                ),
                format!("/proc/{}/fd/{n}", ts.display()),
            ]);
        }
        let mut want = Vec::new();
        for p in spellings {
            write_private(Path::new(&p), p.as_bytes()).unwrap();
            want.extend_from_slice(p.as_bytes());
            assert!(
                h.metadata().is_ok(),
                "descriptor closed by write_private via {p}"
            );
            assert_eq!(std::fs::read(&f).unwrap(), want, "{p}");
        }
    }

    /// **THE GATE, and the pre-existing target is the whole of it.**
    ///
    /// The fresh-file half passes under any implementation that sets a mode at
    /// all, so on its own it proves nothing. The `0644` half is what fails
    /// against `OpenOptions::mode()` alone — measured: without the
    /// `set_permissions` call this assertion reports `0o644` — which makes it a
    /// gate on F-244 rather than a restatement of the doc comment.
    ///
    /// It also pins the CONTENTS, because a function that tightened the mode and
    /// wrote nothing would satisfy a permissions-only test.
    #[cfg(unix)]
    #[test]
    fn an_existing_world_readable_target_is_tightened_not_inherited() {
        let d = tempfile::tempdir().unwrap();

        let fresh = d.path().join("fresh.bin");
        write_private(&fresh, b"new bytes").unwrap();
        assert_eq!(
            mode_of(&fresh),
            0o600,
            "a file this function creates is owner-only"
        );

        let stale = d.path().join("stale.bin");
        std::fs::write(&stale, b"old").unwrap();
        std::fs::set_permissions(&stale, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(
            mode_of(&stale),
            0o644,
            "the control: the target really is 0644 before the call"
        );

        write_private(&stale, b"new bytes").unwrap();
        assert_eq!(
            mode_of(&stale),
            0o600,
            "F-244: `0o600` binds on CREATE, so an implementation that only passes \
             it to OpenOptions leaves this at 0644 and reports success"
        );
        assert_eq!(
            std::fs::read(&stale).unwrap(),
            b"new bytes",
            "the new contents must be there -- tightening a file this function \
             failed to write would pass a mode-only assertion"
        );
    }

    /// A **shrinking** overwrite leaves no tail of the previous file.
    ///
    /// Dropping the `set_len(0)` is the tidy-up that looks harmless: the mode
    /// assertions above all still pass, and a smaller JSON manifest written over
    /// a larger one silently acquires trailing bytes after its closing brace.
    #[cfg(unix)]
    #[test]
    fn a_shrinking_overwrite_leaves_no_stale_tail() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("manifest.json");
        write_private(&p, b"{\"a\":1,\"padding\":\"xxxxxxxxxxxxxxxxxxxx\"}").unwrap();
        write_private(&p, b"{\"a\":1}").unwrap();
        assert_eq!(
            std::fs::read(&p).unwrap(),
            b"{\"a\":1}",
            "without set_len(0) the tail of the longer write survives"
        );
    }

    /// W12: the temp name is the target name or the fallback.
    #[test]
    fn the_temp_name_is_the_target_name_or_the_fallback() {
        let n200 = "a".repeat(200);
        let n201 = "a".repeat(201);
        assert_eq!(
            temp_name(std::ffi::OsStr::new(&n200), 7, 3),
            std::ffi::OsString::from(format!("{n200}.7.3.tmp"))
        );
        assert_eq!(
            temp_name(std::ffi::OsStr::new(&n201), 7, 3),
            std::ffi::OsString::from("mnemonic-io-lib.7.3.tmp")
        );
    }

    /// W13: a failure at each step removes the temp and keeps the old file.
    #[test]
    fn a_failure_at_each_step_removes_the_temp_and_keeps_the_old_file() {
        #[cfg(unix)]
        let steps = [
            Step::CreateTemp,
            Step::Preflight,
            Step::Chmod,
            Step::Write,
            Step::Sync,
            Step::Rename,
        ];
        #[cfg(not(unix))]
        let steps = [
            Step::CreateTemp,
            Step::Preflight,
            Step::Write,
            Step::Sync,
            Step::Rename,
        ];
        for step in steps {
            let d = tempfile::tempdir().unwrap();
            let t = d.path().join("card.txt");
            std::fs::write(&t, b"old").unwrap();
            FAULT.with(|c| c.set(Some(step)));
            let r = write_private(&t, b"new");
            FAULT.with(|c| c.set(None));
            let e = r.expect_err("the injected step must fail");
            assert_eq!(e.to_string(), format!("injected at {step:?}"));
            assert_eq!(std::fs::read(&t).unwrap(), b"old", "{step:?}");
            assert_eq!(names(d.path()), vec!["card.txt".to_string()], "{step:?}");
        }
    }

    /// W14: a directory-sync failure after the rename is not reported.
    #[cfg(unix)]
    #[test]
    fn a_directory_sync_failure_after_the_rename_is_not_reported() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("card.txt");
        std::fs::write(&t, b"old").unwrap();
        FAULT.with(|c| c.set(Some(Step::DirSync)));
        let r = write_private(&t, b"new");
        FAULT.with(|c| c.set(None));
        r.unwrap();
        assert_eq!(std::fs::read(&t).unwrap(), b"new");
        assert_eq!(names(d.path()), vec!["card.txt".to_string()]);
    }

    /// W18: ENOTSUP from the full sync falls back to a plain fsync on Apple
    /// targets only; every other error, and every error elsewhere, stands.
    #[test]
    fn enotsup_from_the_full_sync_falls_back_to_fsync_on_apple_only() {
        let os = |n| Err(std::io::Error::from_raw_os_error(n));
        let called = Cell::new(0);
        let plain = |r: std::io::Result<()>| {
            let c = &called;
            move || {
                c.set(c.get() + 1);
                r
            }
        };
        let code = |r: std::io::Result<()>| r.err().and_then(|e| e.raw_os_error());
        // Apple, ENOTSUP: the plain fsync runs and its result stands.
        assert!(full_sync_or_plain(true, os(45), plain(Ok(()))).is_ok());
        assert_eq!(
            code(full_sync_or_plain(true, os(45), plain(os(5)))),
            Some(5)
        );
        assert_eq!(called.get(), 2);
        // Apple, any other error or success: no fallback.
        assert_eq!(
            code(full_sync_or_plain(true, os(5), plain(Ok(())))),
            Some(5)
        );
        assert_eq!(
            code(full_sync_or_plain(true, os(22), plain(Ok(())))),
            Some(22)
        );
        assert!(full_sync_or_plain(true, Ok(()), plain(os(5))).is_ok());
        // Elsewhere, ENOTSUP is an error like any other.
        assert_eq!(
            code(full_sync_or_plain(false, os(45), plain(Ok(())))),
            Some(45)
        );
        assert_eq!(called.get(), 2);
        // The real sync on this platform succeeds on a local file.
        let d = tempfile::tempdir().unwrap();
        let f = File::create(d.path().join("t")).unwrap();
        sync_temp(&f).unwrap();
    }

    /// A pid that WAS a process and is not one now: a child that has exited
    /// and been reaped.
    #[cfg(unix)]
    fn a_dead_pid() -> u32 {
        let mut c = std::process::Command::new("true").spawn().unwrap();
        let pid = c.id();
        c.wait().unwrap();
        pid
    }

    /// W36: a leftover of a writer that is gone is removed before the write.
    #[cfg(unix)]
    #[test]
    fn a_dead_writers_leftover_is_removed_before_the_write() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("card.txt");
        std::fs::write(&t, b"old").unwrap();
        let left = d.path().join(format!("card.txt.{}.0.tmp", a_dead_pid()));
        std::fs::write(&left, b"partial secret").unwrap();
        write_private(&t, b"new").unwrap();
        assert_eq!(std::fs::read(&t).unwrap(), b"new");
        assert!(!left.exists(), "the dead writer's leftover is still there");
    }

    /// W37: a live process's temp is left alone.
    #[cfg(unix)]
    #[test]
    fn a_live_writers_temp_is_left_alone() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("card.txt");
        let mut live = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let theirs = d.path().join(format!("card.txt.{}.0.tmp", live.id()));
        std::fs::write(&theirs, b"in flight").unwrap();
        let r = write_private(&t, b"new");
        live.kill().unwrap();
        live.wait().unwrap();
        r.unwrap();
        assert_eq!(std::fs::read(&theirs).unwrap(), b"in flight");
    }

    /// W38: a dead writer's leftover for ANOTHER name, a symlink shaped like a
    /// leftover, and a name that is not the exact shape are left alone.
    #[cfg(unix)]
    #[test]
    fn only_this_names_regular_leftovers_are_removed() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("card.txt");
        let dead = a_dead_pid();
        let other = d.path().join(format!("other.txt.{dead}.0.tmp"));
        std::fs::write(&other, b"other").unwrap();
        let outside = d.path().join("outside");
        std::fs::write(&outside, b"keep").unwrap();
        let link = d.path().join(format!("card.txt.{dead}.1.tmp"));
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        let odd = d.path().join(format!("card.txt.{dead}.x.tmp"));
        std::fs::write(&odd, b"odd").unwrap();
        write_private(&t, b"new").unwrap();
        assert_eq!(std::fs::read(&other).unwrap(), b"other");
        assert!(std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(std::fs::read(&outside).unwrap(), b"keep");
        assert_eq!(std::fs::read(&odd).unwrap(), b"odd");
    }

    /// W15: a stale leftover is skipped and left alone.
    #[cfg(unix)]
    #[test]
    fn a_stale_leftover_is_skipped_and_left_alone() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("card.txt");
        std::fs::write(&t, b"old").unwrap();
        let stale = d
            .path()
            .join(format!("card.txt.{}.0.tmp", std::process::id()));
        std::fs::write(&stale, b"stale").unwrap();
        write_private(&t, b"new").unwrap();
        assert_eq!(std::fs::read(&t).unwrap(), b"new");
        assert_eq!(std::fs::read(&stale).unwrap(), b"stale");
    }

    /// W16: the temp-name search stops after 100 taken names.
    #[cfg(unix)]
    #[test]
    fn the_temp_name_search_stops_after_100_taken_names() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("card.txt");
        std::fs::write(&t, b"old").unwrap();
        let pid = std::process::id();
        for n in 0..100 {
            std::fs::write(d.path().join(format!("card.txt.{pid}.{n}.tmp")), b"taken").unwrap();
        }
        let e = write_private(&t, b"new").expect_err("100 taken names must refuse");
        assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&t).unwrap(), b"old");
        for n in 0..100 {
            let f = d.path().join(format!("card.txt.{pid}.{n}.tmp"));
            assert_eq!(std::fs::read(&f).unwrap(), b"taken");
        }
        assert_eq!(names(d.path()).len(), 101);
    }

    /// S1: the same path twice is the same file.
    #[test]
    fn the_same_path_twice_is_the_same_file() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("f");
        std::fs::write(&p, b"x").unwrap();
        assert_eq!(
            same_file(Endpoint::Path(&p), &[Endpoint::Path(&p)]),
            Some(0)
        );
    }

    /// S2: a hard link is the same file.
    #[cfg(unix)]
    #[test]
    fn a_hard_link_is_the_same_file() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a");
        let b = d.path().join("b");
        std::fs::write(&a, b"x").unwrap();
        std::fs::hard_link(&a, &b).unwrap();
        assert_eq!(
            same_file(Endpoint::Path(&a), &[Endpoint::Path(&b)]),
            Some(0)
        );
    }

    /// S3: a symlink is the same file as its target.
    #[test]
    fn a_symlink_is_the_same_file() {
        let d = tempfile::tempdir().unwrap();
        let real = d.path().join("real");
        std::fs::write(&real, b"x").unwrap();
        #[cfg(unix)]
        {
            let link = d.path().join("link");
            std::os::unix::fs::symlink("real", &link).unwrap();
            assert_eq!(
                same_file(Endpoint::Path(&link), &[Endpoint::Path(&real)]),
                Some(0)
            );
        }
    }

    /// S4: two files with equal bytes are not the same file.
    #[test]
    fn two_files_with_equal_bytes_are_not_the_same() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a");
        let b = d.path().join("b");
        std::fs::write(&a, b"same").unwrap();
        std::fs::write(&b, b"same").unwrap();
        assert_eq!(same_file(Endpoint::Path(&a), &[Endpoint::Path(&b)]), None);
    }

    /// S5: an absent output matches an absent input at the same resolved path.
    #[test]
    fn an_absent_output_matches_an_absent_input_at_the_same_resolved_path() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("dir");
        std::fs::create_dir(&dir).unwrap();
        let out = dir.join(".").join("x");
        let y = dir.join("y");
        let x = dir.join("x");
        assert_eq!(
            same_file(
                Endpoint::Path(&out),
                &[Endpoint::Path(&y), Endpoint::Path(&x)]
            ),
            Some(1)
        );
        assert_eq!(same_file(Endpoint::Path(&out), &[Endpoint::Path(&y)]), None);
    }

    /// S6: the first matching input is reported.
    #[test]
    fn the_first_matching_input_is_reported() {
        let d = tempfile::tempdir().unwrap();
        let out = d.path().join("out");
        let other = d.path().join("other");
        std::fs::write(&out, b"x").unwrap();
        std::fs::write(&other, b"y").unwrap();
        assert_eq!(
            same_file(
                Endpoint::Path(&out),
                &[
                    Endpoint::Path(&other),
                    Endpoint::Path(&out),
                    Endpoint::Path(&out)
                ]
            ),
            Some(1)
        );
    }

    /// S7: stdout redirected to the output file is the same file.
    #[cfg(unix)]
    #[test]
    fn stdout_redirected_to_the_output_file_is_the_same_file() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        std::fs::write(&f, b"x").unwrap();
        let sf = std::fs::OpenOptions::new().write(true).open(&f).unwrap();
        let out = run_child("S7", &f, Stdio::from(sf), None);
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(se.contains("child-result: Some(0)"), "child stderr: {se}");
    }

    /// S8: stdin and stdout on pipes never match.
    #[cfg(unix)]
    #[test]
    fn stdin_and_stdout_on_pipes_never_match() {
        let d = tempfile::tempdir().unwrap();
        let out = run_child("S8", d.path(), Stdio::piped(), None);
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(se.contains("child-result: None"), "child stderr: {se}");
    }

    /// S11: stdin redirected from the output file is the same file.
    #[cfg(unix)]
    #[test]
    fn stdin_redirected_from_the_output_file_is_the_same_file() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        std::fs::write(&f, b"x").unwrap();
        let sf = std::fs::File::open(&f).unwrap();
        let exe = std::env::current_exe().unwrap();
        let out = Command::new(exe)
            .args(["--exact", "write::tests::child", "--nocapture"])
            .env("MNEMONIC_IO_LIB_CHILD", "S11")
            .env("MNEMONIC_IO_LIB_TARGET", &f)
            .stdin(Stdio::from(sf))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(se.contains("child-result: Some(0)"), "child stderr: {se}");
    }

    /// S12: a descriptor named as a path is the file it is open on, also where
    /// a stat of that name finds a device (macOS; simulated here, so Linux
    /// shows the rule). Either side may be the alias, and a symlink to one counts.
    #[cfg(unix)]
    #[test]
    fn a_stream_alias_is_the_file_its_descriptor_is_open_on() {
        use std::os::fd::AsRawFd;
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        let other = d.path().join("other");
        std::fs::write(&f, b"x").unwrap();
        std::fs::write(&other, b"x").unwrap();
        let open = std::fs::OpenOptions::new().append(true).open(&f).unwrap();
        let alias = PathBuf::from(format!("/dev/fd/{}", open.as_raw_fd()));
        let link = d.path().join("link");
        std::os::unix::fs::symlink(&alias, &link).unwrap();
        for step in [None, Some(Step::AliasStatsAsDevice)] {
            FAULT.with(|c| c.set(step));
            let got = [
                same_file(Endpoint::Path(&alias), &[Endpoint::Path(&f)]),
                same_file(Endpoint::Path(&f), &[Endpoint::Path(&alias)]),
                same_file(Endpoint::Path(&link), &[Endpoint::Path(&f)]),
                same_file(Endpoint::Path(&alias), &[Endpoint::Path(&other)]),
            ];
            FAULT.with(|c| c.set(None));
            assert_eq!(got, [Some(0), Some(0), Some(0), None], "{step:?}");
        }
    }

    /// S13: `/dev/stdout` is the file stdout is redirected to, where a stat of
    /// that name finds a device.
    #[cfg(unix)]
    #[test]
    fn dev_stdout_is_the_file_stdout_is_redirected_to() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        std::fs::write(&f, b"x").unwrap();
        let sf = std::fs::OpenOptions::new().append(true).open(&f).unwrap();
        let out = run_child("S13", &f, Stdio::from(sf), None);
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(se.contains("child-result: Some(0)"), "child stderr: {se}");
    }

    /// S9: a non-regular path never matches (metadata only, never written).
    #[cfg(unix)]
    #[test]
    fn a_non_regular_path_never_matches() {
        let n = Path::new("/dev/null");
        assert_eq!(same_file(Endpoint::Path(n), &[Endpoint::Path(n)]), None);
    }

    /// S10: an unreadable lookup never matches.
    #[cfg(unix)]
    #[test]
    fn an_unreadable_lookup_never_matches() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        let x = dir.join("x");
        std::fs::write(&x, b"x").unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::metadata(&x).is_ok() {
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
            panic!("precondition: the directory is still readable (running as root?)");
        }
        let r = same_file(Endpoint::Path(&x), &[Endpoint::Path(&x)]);
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(r, None);
    }

    /// iolib-trailing-slash-secret-fsync: an absent `x/` is refused before any
    /// temp is created, so no secret byte is written or synced; the OS error is
    /// today's `Is a directory (os error 21)`, not the rename's ENOTDIR (20).
    #[cfg(unix)]
    #[test]
    fn a_trailing_slash_target_is_refused_before_any_temp_is_written() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("x/");
        assert!(classify(&t).is_none(), "a trailing slash must be DIRECT");
        let e = write_private(&t, b"SECRET").unwrap_err();
        // macOS answers this name with ENOENT (2) where Linux answers EISDIR (21).
        let errno = if cfg!(target_os = "macos") { 2 } else { 21 };
        assert_eq!(e.raw_os_error(), Some(errno), "got {e}");
        assert!(names(d.path()).is_empty());
    }
    /// Root skip (FIX_io_lib_0_1_6 §4): a temp file is created and, when its uid is 0,
    /// `<id> SKIP (root)` is printed and the row returns (a root user may chmod a device).
    #[cfg(unix)]
    fn root_skip(id: &str) -> bool {
        use std::os::unix::fs::MetadataExt;
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("probe");
        std::fs::write(&t, b"x").unwrap();
        if std::fs::metadata(&t).unwrap().uid() == 0 {
            eprintln!("{id} SKIP (root)");
            return true;
        }
        false
    }

    /// D1: a character device is written into; its mode is not changed.
    #[cfg(unix)]
    #[test]
    fn stream_write_private_into_dev_null_succeeds() {
        if root_skip("D1") {
            return;
        }
        write_private(Path::new("/dev/null"), b"NEW\n").unwrap();
    }

    /// D2: an alias whose descriptor 1 is `/dev/null` is written.
    #[cfg(unix)]
    #[test]
    fn stream_an_alias_with_fd_1_on_dev_null_is_written() {
        if root_skip("D2") {
            return;
        }
        let null = std::fs::OpenOptions::new()
            .write(true)
            .open("/dev/null")
            .unwrap();
        let out = run_child("D2", Path::new(""), Stdio::from(null), None);
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(err.contains("child-result: Ok"), "child stderr: {err}");
        assert_eq!(out.status.code(), Some(0), "child stderr: {err}");
    }

    /// D3: an alias on a regular file whose chmod fails is refused.
    #[cfg(unix)]
    #[test]
    fn stream_an_alias_on_a_regular_file_whose_chmod_fails_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        std::fs::write(&f, b"OLD\n").unwrap();
        let w = std::fs::OpenOptions::new().write(true).open(&f).unwrap();
        let out = run_child("D3", Path::new(""), Stdio::from(w), None);
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(
            err.contains("child-result: Err raw_os_error=none"),
            "child stderr: {err}"
        );
        assert_eq!(out.status.code(), Some(3), "child stderr: {err}");
        let got = std::fs::read(&f).unwrap();
        assert!(
            !String::from_utf8_lossy(&got).contains("NEW\n"),
            "the refused write reached the file: {got:?}"
        );
    }

    /// D4: a FIFO keeps its own mode.
    #[cfg(unix)]
    #[test]
    fn stream_a_fifo_keeps_its_own_mode() {
        use std::io::Read;
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("pipe");
        let st = Command::new("mkfifo")
            .args(["-m", "700"])
            .arg(&t)
            .status()
            .unwrap();
        assert!(st.success(), "mkfifo failed");
        let rp = t.clone();
        let reader = std::thread::spawn(move || {
            let mut v = Vec::new();
            std::fs::File::open(rp)
                .unwrap()
                .read_to_end(&mut v)
                .unwrap();
            v
        });
        write_private(&t, b"fifo-bytes").unwrap();
        assert_eq!(reader.join().unwrap(), b"fifo-bytes");
        assert_eq!(mode_of(&t), 0o700);
    }

    /// D5: a direct write to a regular file whose chmod fails is refused and
    /// leaves the file as it was.
    #[cfg(unix)]
    #[test]
    fn stream_a_direct_write_to_a_regular_file_whose_chmod_fails_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        std::fs::write(&f, b"old").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
        FAULT.with(|c| c.set(Some(Step::Chmod)));
        let r = write_direct(&f, b"new");
        FAULT.with(|c| c.set(None));
        let e = r.expect_err("the injected chmod must refuse");
        assert_eq!(e.to_string(), "injected at Chmod");
        assert_eq!(std::fs::read(&f).unwrap(), b"old");
        assert_eq!(mode_of(&f), 0o644);
    }

    /// D6: a direct write whose metadata call fails is refused.
    #[cfg(unix)]
    #[test]
    fn stream_a_direct_write_whose_metadata_fails_is_refused() {
        if root_skip("D6") {
            return;
        }
        FAULT.with(|c| c.set(Some(Step::Metadata)));
        let r = write_direct(Path::new("/dev/null"), b"new");
        FAULT.with(|c| c.set(None));
        let e = r.expect_err("the injected metadata failure must refuse");
        assert_eq!(e.to_string(), "injected at Metadata");
    }

    /// D7: an alias whose metadata call fails is refused.
    #[cfg(unix)]
    #[test]
    fn stream_an_alias_whose_metadata_fails_is_refused() {
        if root_skip("D7") {
            return;
        }
        let null = std::fs::OpenOptions::new()
            .write(true)
            .open("/dev/null")
            .unwrap();
        let out = run_child("D7", Path::new(""), Stdio::from(null), None);
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(
            err.contains("child-result: Err raw_os_error=none"),
            "child stderr: {err}"
        );
        assert_eq!(out.status.code(), Some(3), "child stderr: {err}");
    }
    /// `run_child` run under `umask 0` (N12): `sh -c 'umask 0; exec "$0" "$@"'`, same
    /// env, stdin piped, stdout and stderr piped.
    #[cfg(unix)]
    fn run_child_umask0(row: &str, target: &Path) -> Output {
        let exe = std::env::current_exe().unwrap();
        Command::new("sh")
            .arg("-c")
            .arg("umask 0; exec \"$0\" \"$@\"")
            .arg(&exe)
            .args(["--exact", "write::tests::child", "--nocapture"])
            .env("MNEMONIC_IO_LIB_CHILD", row)
            .env("MNEMONIC_IO_LIB_TARGET", target)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .unwrap()
    }

    fn set_fault(s: Option<Step>) {
        FAULT.with(|c| c.set(s));
    }

    #[cfg(unix)]
    fn mkfifo(p: &Path) {
        let st = Command::new("mkfifo").arg(p).status().unwrap();
        assert!(st.success(), "mkfifo failed");
    }

    /// A thread that reads the FIFO `p` to its end.
    #[cfg(unix)]
    fn fifo_reader(p: &Path) -> std::thread::JoinHandle<Vec<u8>> {
        use std::io::Read;
        let rp = p.to_path_buf();
        std::thread::spawn(move || {
            let mut v = Vec::new();
            std::fs::File::open(rp)
                .unwrap()
                .read_to_end(&mut v)
                .unwrap();
            v
        })
    }

    /// N1: a regular file is refused and left untouched.
    #[test]
    fn new_refuses_a_regular_file_and_leaves_it_untouched() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("t");
        std::fs::write(&t, b"old").unwrap();
        #[cfg(unix)]
        std::fs::set_permissions(&t, std::fs::Permissions::from_mode(0o644)).unwrap();
        let e = write_private_new(&t, b"new").unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(e.raw_os_error(), None);
        assert_eq!(std::fs::read(&t).unwrap(), b"old");
        #[cfg(unix)]
        assert_eq!(mode_of(&t), 0o644);
        assert_eq!(names(d.path()), vec!["t".to_string()]);
    }

    /// N2: a symlink is refused; the link and its target are untouched.
    #[cfg(unix)]
    #[test]
    fn new_refuses_a_symlink_and_leaves_the_link_and_its_target_untouched() {
        let d = tempfile::tempdir().unwrap();
        let real = d.path().join("real");
        let link = d.path().join("link");
        std::fs::write(&real, b"old").unwrap();
        std::os::unix::fs::symlink("real", &link).unwrap();
        let e = write_private_new(&link, b"new").unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&real).unwrap(), b"old");
        assert!(std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(std::fs::read_link(&link).unwrap(), Path::new("real"));
        assert_eq!(
            names(d.path()),
            vec!["link".to_string(), "real".to_string()]
        );
    }

    /// N3: a dangling symlink is refused and its target is not created.
    #[cfg(unix)]
    #[test]
    fn new_refuses_a_dangling_symlink_and_creates_no_target() {
        let d = tempfile::tempdir().unwrap();
        let link = d.path().join("link");
        std::os::unix::fs::symlink("missing", &link).unwrap();
        let e = write_private_new(&link, b"new").unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(names(d.path()), vec!["link".to_string()]);
    }

    /// N4: a hard link is refused and both names are untouched.
    #[cfg(unix)]
    #[test]
    fn new_refuses_a_hard_link_and_leaves_both_names_untouched() {
        use std::os::unix::fs::MetadataExt;
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a");
        let b = d.path().join("b");
        std::fs::write(&a, b"old").unwrap();
        std::fs::hard_link(&a, &b).unwrap();
        let e = write_private_new(&b, b"new").unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&a).unwrap(), b"old");
        assert_eq!(std::fs::read(&b).unwrap(), b"old");
        let (ma, mb) = (
            std::fs::metadata(&a).unwrap(),
            std::fs::metadata(&b).unwrap(),
        );
        assert_eq!(ma.ino(), mb.ino());
        assert_eq!(ma.nlink(), 2);
    }

    /// N5: a FIFO is written into.
    #[cfg(unix)]
    #[test]
    fn new_writes_into_a_fifo() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("pipe");
        mkfifo_mode(&t, "600");
        let reader = fifo_reader(&t);
        write_private_new(&t, b"fifo-bytes").unwrap();
        assert_eq!(reader.join().unwrap(), b"fifo-bytes");
        assert_eq!(names(d.path()), vec!["pipe".to_string()]);
    }

    /// N6: `/dev/null` is written into.
    #[cfg(unix)]
    #[test]
    fn new_writes_into_dev_null() {
        if root_skip("N6") {
            return;
        }
        write_private_new(Path::new("/dev/null"), b"NEW\n").unwrap();
    }

    /// Runs `script` with `sh -c` as root of a new user namespace, in which uid
    /// 1 is another user: `$0` is this test binary, `$1` is `d` (made 0755 so
    /// uid 1 can reach it), then `args`. `None`, after a SKIP line, where there
    /// is no unprivileged user namespace with a second uid, or no `setpriv`.
    #[cfg(target_os = "linux")]
    fn in_userns(id: &str, row: &str, d: &Path, script: &str, args: &[&str]) -> Option<Output> {
        let ns = ["--map-auto", "--map-root-user"];
        let ok = Command::new("unshare")
            .args(ns)
            .args([
                "setpriv",
                "--reuid=1",
                "--regid=1",
                "--clear-groups",
                "true",
            ])
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            assert!(
                std::env::var_os("MNEMONIC_IO_LIB_REQUIRE_USERNS").is_none(),
                "{id}: no user namespace with a second uid, and MNEMONIC_IO_LIB_REQUIRE_USERNS is set"
            );
            eprintln!("{id} SKIP: no user namespace with a second uid");
            return None;
        }
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o755)).unwrap();
        let out = Command::new("unshare")
            .args(ns)
            .args(["sh", "-c", script])
            .arg(std::env::current_exe().unwrap())
            .arg(d)
            .args(args)
            .env("MNEMONIC_IO_LIB_CHILD", row)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        Some(out)
    }

    /// The plant, for `in_userns`: `$1/d` at mode `$2`, holding a 0666 FIFO
    /// `card.bin` owned by uid 1, whose reader (uid 1) copies what arrives to
    /// `$1/got`. Then the child row writes it: by name, or (`$3` = `alias`)
    /// through descriptor 3, which the shell opened on it.
    #[cfg(target_os = "linux")]
    const PLANT: &str = "set -u; d=\"$1/d\"; \
        mkdir \"$d\" && chmod \"$2\" \"$d\" && mkfifo -m 666 \"$d/card.bin\" \
        && chown 1:1 \"$d/card.bin\" || exit 9; \
        setpriv --reuid=1 --regid=1 --clear-groups timeout 5 cat \"$d/card.bin\" >\"$1/got\" & \
        if [ \"$3\" = alias ]; then \
        timeout 10 \"$0\" --exact write::tests::child --nocapture 3>\"$d/card.bin\"; \
        else MNEMONIC_IO_LIB_TARGET=\"$d/card.bin\" \
        timeout 10 \"$0\" --exact write::tests::child --nocapture; fi; wait";

    /// The child's stderr and what the FIFO's owner received, for row `row`.
    #[cfg(target_os = "linux")]
    fn foreign_fifo(row: &str, dir_mode: &str, how: &str) -> Option<(String, Vec<u8>)> {
        let d = tempfile::tempdir().unwrap();
        let out = in_userns(row, row, d.path(), PLANT, &[dir_mode, how])?;
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        let got = std::fs::read(d.path().join("got")).unwrap_or_default();
        Some((se, got))
    }

    /// Nothing reached the FIFO's owner, and the write failed with EACCES.
    #[cfg(target_os = "linux")]
    fn refused(se: &str, got: &[u8]) {
        assert_eq!(
            String::from_utf8_lossy(got),
            "",
            "the FIFO's owner got the bytes"
        );
        assert!(
            se.contains("child-result: Err raw_os_error=13"),
            "child stderr: {se}"
        );
    }

    /// F1 (me#108 S1): a FIFO another user planted in a sticky world-writable
    /// directory (`/tmp`) is refused EACCES, and its reader gets nothing. The
    /// kernel's `protected_fifos` does not apply: the open has no O_CREAT.
    #[cfg(target_os = "linux")]
    #[test]
    fn new_refuses_a_fifo_another_user_owns_in_a_sticky_dir() {
        let Some((se, got)) = foreign_fifo("F1", "1777", "name") else {
            return;
        };
        refused(&se, &got);
    }

    /// F2: the same in a world-writable directory without the sticky bit,
    /// where the kernel protects nothing (and macOS and FreeBSD everywhere).
    #[cfg(target_os = "linux")]
    #[test]
    fn new_refuses_a_fifo_another_user_owns_in_a_plain_dir() {
        let Some((se, got)) = foreign_fifo("F2", "0777", "name") else {
            return;
        };
        refused(&se, &got);
    }

    /// F3: `write_private` refuses it too; its O_CREAT open is refused by the
    /// kernel only in a sticky directory.
    #[cfg(target_os = "linux")]
    #[test]
    fn replace_refuses_a_fifo_another_user_owns_in_a_plain_dir() {
        let Some((se, got)) = foreign_fifo("F3", "0777", "name") else {
            return;
        };
        refused(&se, &got);
    }

    /// F5: `/dev/null` is written whoever owns it: in a user namespace it
    /// belongs to the overflow uid, not to root (G7: `/dev/zero` is refused there).
    #[cfg(target_os = "linux")]
    #[test]
    fn dev_null_is_written_whoever_owns_it() {
        let d = tempfile::tempdir().unwrap();
        let script = "stat -c 'devnull-uid=%u' /dev/null >&2; \
            timeout 10 \"$0\" --exact write::tests::child --nocapture";
        let Some(out) = in_userns("F5", "F5", d.path(), script, &[]) else {
            return;
        };
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(
            !se.contains("devnull-uid=0\n"),
            "/dev/null is root's here: {se}"
        );
        assert!(se.contains("child-result: Ok"), "child stderr: {se}");
    }

    /// F6: a descriptor is written into whoever owns its file: the shell
    /// opened it (`3> fifo`), and the library opens nothing.
    #[cfg(target_os = "linux")]
    #[test]
    fn an_alias_on_a_fifo_another_user_owns_is_written() {
        let Some((se, got)) = foreign_fifo("F6", "0777", "alias") else {
            return;
        };
        assert!(se.contains("child-result: Ok"), "child stderr: {se}");
        assert_eq!(String::from_utf8_lossy(&got), "SECRET-BYTES");
    }

    /// F7: the decision itself, on every Unix (F1-F6 and G3-G7 need a user
    /// namespace): a FIFO passes only for its owner and only with no group or
    /// other bit; `/dev/null` and a regular file pass for anyone; a device
    /// root owns passes for any user.
    #[cfg(unix)]
    #[test]
    fn only_a_stream_another_user_could_read_is_refused() {
        use std::os::unix::fs::MetadataExt;
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("pipe");
        mkfifo_mode(&p, "600");
        let q = d.path().join("shared");
        mkfifo_mode(&q, "604");
        let f = d.path().join("f");
        std::fs::write(&f, b"x").unwrap();
        let fifo = std::fs::metadata(&p).unwrap();
        assert!(refuse_shared_stream(&fifo, fifo.uid()).is_ok());
        let e = refuse_shared_stream(&fifo, fifo.uid().wrapping_add(1)).unwrap_err();
        assert_eq!(e.raw_os_error(), Some(13), "got {e}");
        let shared = std::fs::metadata(&q).unwrap();
        let e = refuse_shared_stream(&shared, shared.uid()).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(e.to_string(), shared_fifo_text(0o604));
        for m in [
            std::fs::metadata("/dev/null").unwrap(),
            std::fs::metadata(&f).unwrap(),
        ] {
            assert!(refuse_shared_stream(&m, m.uid().wrapping_add(1)).is_ok());
        }
        let zero = std::fs::metadata("/dev/zero").unwrap();
        if zero.uid() == 0 {
            assert!(refuse_shared_stream(&zero, 4242).is_ok());
        } else {
            assert!(
                std::env::var_os("MNEMONIC_IO_LIB_REQUIRE_USERNS").is_none(),
                "F7 requires root-owned /dev/zero"
            );
        }
    }

    /// F8: `write_private_new` asks who owns a FIFO it opens by name (`NotOwner`
    /// makes this user's FIFO another user's): EACCES, and the reader gets nothing.
    #[cfg(unix)]
    #[test]
    fn new_asks_who_owns_a_fifo() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("pipe");
        mkfifo(&t);
        let reader = fifo_reader(&t);
        set_fault(Some(Step::NotOwner));
        let r = write_private_new(&t, b"fifo-bytes");
        set_fault(None);
        assert_eq!(r.unwrap_err().raw_os_error(), Some(13));
        assert_eq!(reader.join().unwrap(), b"");
    }

    /// F9: `write_private` asks it too.
    #[cfg(unix)]
    #[test]
    fn replace_asks_who_owns_a_fifo() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("pipe");
        mkfifo(&t);
        let reader = fifo_reader(&t);
        set_fault(Some(Step::NotOwner));
        let r = write_private(&t, b"fifo-bytes");
        set_fault(None);
        assert_eq!(r.unwrap_err().raw_os_error(), Some(13));
        assert_eq!(reader.join().unwrap(), b"");
    }

    /// F10: `write_private_new` asks the handle, not the name: right after the
    /// open the name holds a regular file, and the FIFO is still refused.
    #[cfg(unix)]
    #[test]
    fn new_asks_the_handle_who_owns_a_fifo() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("pipe");
        mkfifo(&t);
        let reader = fifo_reader(&t);
        set_fault(Some(Step::NotOwnerSwapped));
        let r = write_private_new(&t, b"fifo-bytes");
        set_fault(None);
        assert_eq!(r.unwrap_err().raw_os_error(), Some(13));
        assert_eq!(reader.join().unwrap(), b"");
    }

    /// F11: `write_private` asks the handle too.
    #[cfg(unix)]
    #[test]
    fn replace_asks_the_handle_who_owns_a_fifo() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("pipe");
        mkfifo(&t);
        let reader = fifo_reader(&t);
        set_fault(Some(Step::NotOwnerSwapped));
        let r = write_private(&t, b"fifo-bytes");
        set_fault(None);
        assert_eq!(r.unwrap_err().raw_os_error(), Some(13));
        assert_eq!(reader.join().unwrap(), b"");
    }

    /// N7: an absent name is created owner-only and no temp is left.
    #[test]
    fn new_creates_an_absent_name_owner_only_with_no_temp_left() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("t");
        write_private_new(&t, b"fresh").unwrap();
        assert_eq!(std::fs::read(&t).unwrap(), b"fresh");
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            assert_eq!(mode_of(&t), 0o600);
            assert_eq!(std::fs::metadata(&t).unwrap().nlink(), 1);
        }
        assert_eq!(names(d.path()), vec!["t".to_string()]);
    }

    /// N8: a file planted before the link gets `AlreadyExists` and is unchanged.
    #[test]
    fn new_a_file_planted_before_the_link_gets_already_exists_and_is_unchanged() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("t");
        set_fault(Some(Step::Plant));
        let r = write_private_new(&t, b"new");
        set_fault(None);
        let e = r.unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&t).unwrap(), b"PLANTED");
        assert_eq!(names(d.path()), vec!["t".to_string()]);
    }

    /// N9: the fallback creates the file when the link fails.
    #[test]
    fn new_falls_back_to_create_new_when_the_link_fails() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("t");
        set_fault(Some(Step::Link));
        let r = write_private_new(&t, b"fresh");
        set_fault(None);
        r.unwrap();
        assert_eq!(std::fs::read(&t).unwrap(), b"fresh");
        #[cfg(unix)]
        assert_eq!(mode_of(&t), 0o600);
        assert_eq!(names(d.path()), vec!["t".to_string()]);
    }

    /// N10: the fallback refuses a file planted before its create.
    #[test]
    fn new_the_fallback_refuses_a_file_planted_before_its_create() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("t");
        set_fault(Some(Step::LinkPlant));
        let r = write_private_new(&t, b"new");
        set_fault(None);
        let e = r.unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&t).unwrap(), b"PLANTED");
        assert_eq!(names(d.path()), vec!["t".to_string()]);
    }

    /// N11: a fallback failure after its create removes the name.
    #[test]
    fn new_a_fallback_failure_after_its_create_removes_the_name() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("t");
        set_fault(Some(Step::FallbackWrite));
        let r = write_private_new(&t, b"new");
        set_fault(None);
        let e = r.unwrap_err();
        assert_eq!(e.to_string(), "injected at FallbackWrite");
        assert!(names(d.path()).is_empty());
    }

    /// N12: owner-only under `umask 0`, for the link path and the fallback.
    #[cfg(unix)]
    #[test]
    fn new_is_owner_only_under_umask_0() {
        let d = tempfile::tempdir().unwrap();
        let out = run_child_umask0("N12", d.path());
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(err.contains("child-result: Ok"), "child stderr: {err}");
        assert_eq!(mode_of(&d.path().join("a")), 0o600);
        assert_eq!(mode_of(&d.path().join("b")), 0o600);
        assert_eq!(
            mode_of(&d.path().join("c")),
            0o666,
            "the control: umask 0 did not take effect"
        );
    }

    /// N13: a dead writer's temp is swept and no temp is left.
    #[cfg(unix)]
    #[test]
    fn new_sweeps_a_dead_writers_temp_and_leaves_no_temp() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("card.txt");
        let left = d.path().join(format!("card.txt.{}.0.tmp", a_dead_pid()));
        std::fs::write(&left, b"partial secret").unwrap();
        write_private_new(&t, b"new").unwrap();
        assert_eq!(names(d.path()), vec!["card.txt".to_string()]);
    }

    /// N14: a failure at each step leaves nothing at the name.
    #[test]
    fn new_a_failure_at_each_step_leaves_nothing_at_the_name() {
        let mut steps = vec![Step::CreateTemp];
        #[cfg(unix)]
        steps.push(Step::Chmod);
        steps.push(Step::Write);
        steps.push(Step::Sync);
        for step in steps {
            let d = tempfile::tempdir().unwrap();
            let t = d.path().join("t");
            set_fault(Some(step));
            let r = write_private_new(&t, b"new");
            set_fault(None);
            let e = r.unwrap_err();
            assert_eq!(e.to_string(), format!("injected at {step:?}"));
            assert!(
                names(d.path()).is_empty(),
                "{step:?} left {:?}",
                names(d.path())
            );
        }
    }

    /// N15: a directory sync failure is not reported.
    #[cfg(unix)]
    #[test]
    fn new_a_directory_sync_failure_is_not_reported() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("t");
        set_fault(Some(Step::DirSync));
        let r = write_private_new(&t, b"fresh");
        set_fault(None);
        r.unwrap();
        assert_eq!(std::fs::read(&t).unwrap(), b"fresh");
        assert_eq!(names(d.path()), vec!["t".to_string()]);
    }

    /// N16: a trailing-slash name fails before any temp is written.
    #[cfg(unix)]
    #[test]
    fn new_a_trailing_slash_name_fails_before_any_temp() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("x/");
        let e = write_private_new(&t, b"SECRET").unwrap_err();
        // macOS answers this name with ENOENT (2) where Linux answers EISDIR (21).
        let errno = if cfg!(target_os = "macos") { 2 } else { 21 };
        assert_eq!(e.raw_os_error(), Some(errno), "got {e}");
        assert!(names(d.path()).is_empty());
    }

    /// N17: `/dev/stdout` is written as an alias.
    #[cfg(unix)]
    #[test]
    fn new_writes_into_dev_stdout_as_an_alias() {
        let out = run_child("N17", Path::new(""), Stdio::piped(), None);
        let so = String::from_utf8_lossy(&out.stdout).to_string();
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(so.contains("via-dev-stdout"), "child stdout: {so}");
        assert!(se.contains("child-result: Ok"), "child stderr: {se}");
    }

    /// N18: a directory, a socket and a link loop fail with the open's error.
    #[cfg(target_os = "linux")]
    #[test]
    fn new_a_directory_a_socket_and_a_link_loop_fail_with_the_open_error() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        let s = d.path().join("s");
        let _listener = std::os::unix::net::UnixListener::bind(&s).unwrap();
        let lp = d.path().join("loop");
        std::os::unix::fs::symlink("loop", &lp).unwrap();
        let x = d.path().join("x");
        std::os::unix::fs::symlink("d", &x).unwrap();
        for (p, raw) in [(&dir, 21), (&x, 21), (&s, 6), (&lp, 40)] {
            let e = write_private_new(p, b"new").unwrap_err();
            assert_eq!(e.raw_os_error(), Some(raw), "{p:?}: {e}");
        }
        assert_eq!(
            names(d.path()),
            vec![
                "d".to_string(),
                "loop".to_string(),
                "s".to_string(),
                "x".to_string()
            ]
        );
        assert!(std::fs::metadata(&dir).unwrap().is_dir());
    }

    /// N19: a stream replaced by a file after the check is refused.
    #[cfg(unix)]
    #[test]
    fn new_a_stream_replaced_by_a_file_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("pipe");
        mkfifo(&t);
        set_fault(Some(Step::Swap));
        let r = write_private_new(&t, b"new");
        set_fault(None);
        let e = r.unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(e.raw_os_error(), None);
        assert!(std::fs::metadata(&t).unwrap().is_file());
        assert_eq!(std::fs::read(&t).unwrap(), b"PLANTED");
    }

    /// E1: an absent name is absent.
    #[test]
    fn existing_an_absent_name_is_absent() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(existing(&d.path().join("t")).unwrap(), Existing::Absent);
    }

    /// E2: a regular file exists.
    #[test]
    fn existing_a_regular_file_exists() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("t");
        std::fs::write(&t, b"x").unwrap();
        assert_eq!(existing(&t).unwrap(), Existing::Exists);
        assert_eq!(std::fs::read(&t).unwrap(), b"x");
    }

    /// E3: a hard link exists.
    #[cfg(unix)]
    #[test]
    fn existing_a_hard_link_exists() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a");
        let b = d.path().join("b");
        std::fs::write(&a, b"x").unwrap();
        std::fs::hard_link(&a, &b).unwrap();
        assert_eq!(existing(&a).unwrap(), Existing::Exists);
        assert_eq!(existing(&b).unwrap(), Existing::Exists);
    }

    /// E4: a symlink to a file exists.
    #[cfg(unix)]
    #[test]
    fn existing_a_symlink_to_a_file_exists() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("t");
        let l = d.path().join("l");
        std::fs::write(&t, b"x").unwrap();
        std::os::unix::fs::symlink("t", &l).unwrap();
        assert_eq!(existing(&l).unwrap(), Existing::Exists);
    }

    /// E5: a dangling symlink exists and its target is not created.
    #[cfg(unix)]
    #[test]
    fn existing_a_dangling_symlink_exists() {
        let d = tempfile::tempdir().unwrap();
        let l = d.path().join("l");
        std::os::unix::fs::symlink("missing", &l).unwrap();
        assert_eq!(existing(&l).unwrap(), Existing::Exists);
        assert!(!d.path().join("missing").exists());
    }

    /// E6: a block device exists.
    #[cfg(target_os = "linux")]
    #[test]
    fn existing_a_block_device_exists() {
        use std::os::unix::fs::FileTypeExt;
        let dev = std::fs::read_dir("/dev")
            .unwrap()
            .flatten()
            .find(|e| e.file_type().is_ok_and(|t| t.is_block_device()));
        let Some(dev) = dev else {
            eprintln!("E6 SKIP (no block device)");
            return;
        };
        assert!(!is_stream_type(&dev.metadata().unwrap()));
        assert_eq!(existing(&dev.path()).unwrap(), Existing::Exists);
    }

    /// E7: a FIFO is a stream, and the call does not block.
    #[cfg(unix)]
    #[test]
    fn existing_a_fifo_is_a_stream() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("pipe");
        mkfifo(&t);
        assert_eq!(existing(&t).unwrap(), Existing::Stream);
    }

    /// E8: `/dev/null` is a stream.
    #[cfg(unix)]
    #[test]
    fn existing_dev_null_is_a_stream() {
        assert_eq!(existing(Path::new("/dev/null")).unwrap(), Existing::Stream);
    }

    /// E9: a standard-stream alias is a stream.
    #[cfg(unix)]
    #[test]
    fn existing_a_stdio_alias_is_a_stream() {
        let d = tempfile::tempdir().unwrap();
        let l = d.path().join("l");
        std::os::unix::fs::symlink("/dev/stdout", &l).unwrap();
        let mut paths = vec![
            PathBuf::from("/dev/stdout"),
            PathBuf::from("/dev/stderr"),
            PathBuf::from("/dev/fd/1"),
            l,
        ];
        #[cfg(target_os = "linux")]
        paths.push(PathBuf::from("/proc/self/fd/1"));
        for p in paths {
            assert_eq!(existing(&p).unwrap(), Existing::Stream, "{p:?}");
        }
    }

    /// E10: a link chain to a stream is a stream.
    #[cfg(unix)]
    #[test]
    fn existing_a_link_chain_to_a_stream_is_a_stream() {
        let d = tempfile::tempdir().unwrap();
        let l1 = d.path().join("l1");
        let l2 = d.path().join("l2");
        let m = d.path().join("m");
        let pipe = d.path().join("pipe");
        std::os::unix::fs::symlink("l2", &l1).unwrap();
        std::os::unix::fs::symlink("/dev/null", &l2).unwrap();
        mkfifo(&pipe);
        std::os::unix::fs::symlink("pipe", &m).unwrap();
        assert_eq!(existing(&l1).unwrap(), Existing::Stream);
        assert_eq!(existing(&m).unwrap(), Existing::Stream);
    }

    /// E11: a directory is not writable.
    #[test]
    fn existing_a_directory_is_not_writable() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(existing(d.path()).unwrap(), Existing::NotWritable);
    }

    /// E12: a link to a directory is not writable.
    #[cfg(unix)]
    #[test]
    fn existing_a_link_to_a_directory_is_not_writable() {
        let d = tempfile::tempdir().unwrap();
        let l = d.path().join("l");
        std::os::unix::fs::symlink(d.path(), &l).unwrap();
        assert_eq!(existing(&l).unwrap(), Existing::NotWritable);
    }

    /// E13: a socket is not writable.
    #[cfg(unix)]
    #[test]
    fn existing_a_socket_is_not_writable() {
        let d = tempfile::tempdir().unwrap();
        let s = d.path().join("s");
        let _listener = std::os::unix::net::UnixListener::bind(&s).unwrap();
        assert_eq!(existing(&s).unwrap(), Existing::NotWritable);
    }

    /// E14: a link loop is not writable.
    #[cfg(unix)]
    #[test]
    fn existing_a_link_loop_is_not_writable() {
        let d = tempfile::tempdir().unwrap();
        let lp = d.path().join("loop");
        let a = d.path().join("a");
        let b = d.path().join("b");
        std::os::unix::fs::symlink("loop", &lp).unwrap();
        std::os::unix::fs::symlink("b", &a).unwrap();
        std::os::unix::fs::symlink("a", &b).unwrap();
        assert_eq!(existing(&lp).unwrap(), Existing::NotWritable);
        assert_eq!(existing(&a).unwrap(), Existing::NotWritable);
    }

    /// E15: an unreadable parent is an error, unchanged.
    #[cfg(unix)]
    #[test]
    fn existing_an_unreadable_parent_is_an_error() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        let x = dir.join("x");
        std::fs::write(&x, b"x").unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::metadata(&x).is_ok() {
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
            panic!("precondition: the directory is still readable (running as root?)");
        }
        let r = existing(&x);
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(r.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    }

    /// E16: a link through a regular file is an error (ENOTDIR), unchanged.
    #[cfg(unix)]
    #[test]
    fn existing_a_link_through_a_regular_file_is_an_error() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        let l = d.path().join("l");
        std::fs::write(&f, b"x").unwrap();
        std::os::unix::fs::symlink("f/x", &l).unwrap();
        let e = existing(&l).unwrap_err();
        assert_eq!(e.raw_os_error(), Some(20), "got {e}");
    }

    // ---- architect-iolib-017-1214: rows G1-G9 ----

    /// The refusal text of this user's own FIFO that others could open.
    #[cfg(unix)]
    fn shared_fifo_text(mode: u32) -> String {
        format!(
            "a FIFO other users could have opened (mode {mode:03o}): \
             use a new FIFO made with mkfifo -m 600"
        )
    }

    #[cfg(unix)]
    fn mkfifo_mode(p: &Path, mode: &str) {
        let st = Command::new("mkfifo")
            .args(["-m", mode])
            .arg(p)
            .status()
            .unwrap();
        assert!(st.success(), "mkfifo failed");
    }

    /// Nothing reached the reader, and the child's write failed.
    #[cfg(target_os = "linux")]
    fn refused_any(se: &str, got: &[u8]) {
        assert_eq!(
            String::from_utf8_lossy(got),
            "",
            "a reader got the bytes: {se}"
        );
        assert!(se.contains("child-result: Err"), "child stderr: {se}");
    }

    /// G1: `write_private_new` refuses this user's own FIFO at 0644: PermissionDenied, the text, nothing read.
    #[cfg(unix)]
    #[test]
    fn g1_new_refuses_its_own_fifo_that_others_could_open() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("pipe");
        mkfifo_mode(&t, "644");
        let reader = fifo_reader(&t);
        let r = write_private_new(&t, b"fifo-bytes");
        let got = reader.join().unwrap();
        assert_eq!(String::from_utf8_lossy(&got), "", "a reader got the bytes");
        let e = r.unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(e.raw_os_error(), None);
        assert_eq!(e.to_string(), shared_fifo_text(0o644));
    }

    /// G2: `write_private` refuses it too, at 0620 (a group bit that is not read).
    #[cfg(unix)]
    #[test]
    fn g2_replace_refuses_its_own_fifo_that_others_could_open() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("pipe");
        mkfifo_mode(&t, "620");
        let reader = fifo_reader(&t);
        let r = write_private(&t, b"fifo-bytes");
        let got = reader.join().unwrap();
        assert_eq!(String::from_utf8_lossy(&got), "", "a reader got the bytes");
        let e = r.unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(e.to_string(), shared_fifo_text(0o620));
    }

    /// G0: this user's own FIFO at 0700 is written, in both writers, and keeps its mode.
    #[cfg(unix)]
    #[test]
    fn g0_its_own_owner_only_fifo_is_written() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("pipe");
        mkfifo_mode(&t, "700");
        let reader = fifo_reader(&t);
        write_private_new(&t, b"fifo-bytes").unwrap();
        assert_eq!(reader.join().unwrap(), b"fifo-bytes");
        let reader = fifo_reader(&t);
        write_private(&t, b"fifo-bytes").unwrap();
        assert_eq!(reader.join().unwrap(), b"fifo-bytes");
        assert_eq!(mode_of(&t), 0o700);
    }

    /// TRIAGE T1 (G3a/G3b): the holder owns a 0644 FIFO; uid 1 plants a symlink
    /// to it at the output name in directory mode `$2`; uid 1 reads the FIFO.
    #[cfg(target_os = "linux")]
    const PLANT_LINK: &str = "set -u; d=\"$1/d\"; \
        mkdir \"$d\" && chmod \"$2\" \"$d\" && mkfifo -m 644 \"$1/holder\" || exit 9; \
        setpriv --reuid=1 --regid=1 --clear-groups ln -s \"$1/holder\" \"$d/card.bin\" || exit 8; \
        setpriv --reuid=1 --regid=1 --clear-groups timeout 5 cat \"$1/holder\" >\"$1/got\" & \
        MNEMONIC_IO_LIB_TARGET=\"$d/card.bin\" \
        timeout 10 \"$0\" --exact write::tests::child --nocapture; wait";

    /// G4: uid 1 plants a DIRECTORY link `d/sub` to the holder's directory `h`,
    /// which holds the holder's 0644 FIFO `card.bin`; the holder writes
    /// `d/sub/card.bin` (the link is an intermediate component); uid 1 reads.
    #[cfg(target_os = "linux")]
    const PLANT_DIRLINK: &str = "set -u; d=\"$1/d\"; h=\"$1/h\"; \
        mkdir \"$d\" \"$h\" && chmod \"$2\" \"$d\" && chmod 755 \"$h\" \
        && mkfifo -m 644 \"$h/card.bin\" || exit 9; \
        setpriv --reuid=1 --regid=1 --clear-groups ln -s \"$h\" \"$d/sub\" || exit 8; \
        setpriv --reuid=1 --regid=1 --clear-groups timeout 5 cat \"$h/card.bin\" >\"$1/got\" & \
        MNEMONIC_IO_LIB_TARGET=\"$d/sub/card.bin\" \
        timeout 10 \"$0\" --exact write::tests::child --nocapture; wait";

    #[cfg(target_os = "linux")]
    fn run_plant(row: &str, script: &str, dir_mode: &str) -> Option<(String, Vec<u8>)> {
        let d = tempfile::tempdir().unwrap();
        let out = in_userns(row, row, d.path(), script, &[dir_mode])?;
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        let got = std::fs::read(d.path().join("got")).unwrap_or_default();
        Some((se, got))
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn g3a_new_refuses_a_planted_link_to_the_holders_own_fifo() {
        let Some((se, got)) = run_plant("F2", PLANT_LINK, "0777") else {
            return;
        };
        refused_any(&se, &got);
        assert!(se.contains(&shared_fifo_text(0o644)), "child stderr: {se}");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn g3b_replace_refuses_a_planted_link_to_the_holders_own_fifo() {
        let Some((se, got)) = run_plant("F3", PLANT_LINK, "0777") else {
            return;
        };
        refused_any(&se, &got);
        assert!(se.contains(&shared_fifo_text(0o644)), "child stderr: {se}");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn g4a_new_refuses_a_planted_directory_link_to_the_holders_own_fifo() {
        let Some((se, got)) = run_plant("F2", PLANT_DIRLINK, "0777") else {
            return;
        };
        refused_any(&se, &got);
        assert!(se.contains(&shared_fifo_text(0o644)), "child stderr: {se}");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn g4b_replace_refuses_a_planted_directory_link_to_the_holders_own_fifo() {
        let Some((se, got)) = run_plant("F3", PLANT_DIRLINK, "0777") else {
            return;
        };
        refused_any(&se, &got);
        assert!(se.contains(&shared_fifo_text(0o644)), "child stderr: {se}");
    }

    /// TRIAGE T2 (G5) and G6: uid 1 owns a pty, makes it 0666, and reads the
    /// master. `$3` = `link`: the output name is a symlink uid 1 planted to the
    /// slave; `$3` = `direct`: the holder names the slave itself.
    #[cfg(target_os = "linux")]
    const PLANT_TTY: &str = "set -u; d=\"$1/d\"; \
        mkdir \"$d\" && chmod \"$2\" \"$d\" || exit 9; \
        setpriv --reuid=1 --regid=1 --clear-groups python3 -I \"$1/pty.py\" \"$d\" & \
        i=0; while [ ! -e \"$d/ready\" ] && [ $i -lt 100 ]; do sleep 0.1; i=$((i+1)); done; \
        [ -e \"$d/ready\" ] || exit 8; \
        if [ \"$3\" = link ]; then t=\"$d/card.bin\"; \
        elif [ \"$3\" = ownlink ]; then t=\"$1/own.bin\"; ln -s \"$(cat \"$d/name\")\" \"$t\" || exit 7; \
        else t=$(cat \"$d/name\"); fi; \
        stat -L -c 'tty-uid=%u mode=%a' \"$t\" >&2; \
        MNEMONIC_IO_LIB_TARGET=\"$t\" \
        timeout 10 \"$0\" --exact write::tests::child --nocapture; wait; \
        cp \"$d/got\" \"$1/got\"";

    #[cfg(target_os = "linux")]
    const PTY_PY: &str = "import os,pty,sys,select\n\
d=sys.argv[1]\n\
m,s=pty.openpty()\n\
n=os.ttyname(s)\n\
os.chmod(n,0o666)\n\
os.symlink(n,d+'/card.bin')\n\
open(d+'/name','w').write(n)\n\
open(d+'/ready','w').close()\n\
r,_,_=select.select([m],[],[],8)\n\
data=os.read(m,100) if r else b''\n\
open(d+'/got','wb').write(data)\n";

    #[cfg(target_os = "linux")]
    fn planted_tty(row: &str, how: &str) -> Option<(String, Vec<u8>)> {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("pty.py"), PTY_PY).unwrap();
        std::fs::set_permissions(
            d.path().join("pty.py"),
            std::fs::Permissions::from_mode(0o644),
        )
        .unwrap();
        let out = in_userns(row, row, d.path(), PLANT_TTY, &["0777", how])?;
        let se = String::from_utf8_lossy(&out.stderr).to_string();
        let got = std::fs::read(d.path().join("got")).unwrap_or_default();
        Some((se, got))
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn g5a_new_refuses_a_planted_link_to_another_users_tty() {
        let Some((se, got)) = planted_tty("F2", "link") else {
            return;
        };
        assert!(se.contains("tty-uid=1 "), "plant did not run: {se}");
        refused_any(&se, &got);
        assert!(
            se.contains("child-result: Err raw_os_error=13"),
            "child stderr: {se}"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn g5b_replace_refuses_a_planted_link_to_another_users_tty() {
        let Some((se, got)) = planted_tty("F3", "link") else {
            return;
        };
        assert!(se.contains("tty-uid=1 "), "plant did not run: {se}");
        refused_any(&se, &got);
        assert!(
            se.contains("child-result: Err raw_os_error=13"),
            "child stderr: {se}"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn g6_another_users_tty_named_directly_is_refused() {
        let Some((se, got)) = planted_tty("F3", "direct") else {
            return;
        };
        assert!(se.contains("tty-uid=1 "), "plant did not run: {se}");
        refused_any(&se, &got);
        assert!(
            se.contains("child-result: Err raw_os_error=13"),
            "child stderr: {se}"
        );
    }

    /// G5c: the holder's own link to another user's tty is refused too: the
    /// handle is asked, not the link (a link-owner test writes it).
    #[cfg(target_os = "linux")]
    #[test]
    fn g5c_another_users_tty_through_the_holders_own_link_is_refused() {
        let Some((se, got)) = planted_tty("F2", "ownlink") else {
            return;
        };
        assert!(se.contains("tty-uid=1 "), "plant did not run: {se}");
        refused_any(&se, &got);
        assert!(
            se.contains("child-result: Err raw_os_error=13"),
            "child stderr: {se}"
        );
    }

    /// G10: `/dev/null` reached through a link, in a user namespace (the
    /// overflow uid's), is written by both writers: exempt by device, not name.
    #[cfg(target_os = "linux")]
    #[test]
    fn g10_dev_null_through_a_link_is_written_whoever_owns_it() {
        for row in ["F2", "F3"] {
            let d = tempfile::tempdir().unwrap();
            let script = "ln -s /dev/null \"$1/n\" || exit 9; \
                stat -L -c 'devnull-uid=%u' \"$1/n\" >&2; \
                MNEMONIC_IO_LIB_TARGET=\"$1/n\" \
                timeout 10 \"$0\" --exact write::tests::child --nocapture";
            let Some(out) = in_userns("G10", row, d.path(), script, &[]) else {
                return;
            };
            let se = String::from_utf8_lossy(&out.stderr).to_string();
            assert!(
                !se.contains("devnull-uid=0\n"),
                "/dev/null is root's here: {se}"
            );
            assert!(se.contains("child-result: Ok"), "{row}: child stderr: {se}");
        }
    }

    /// G7: in a user namespace `/dev/zero` is the overflow uid's, not root's and
    /// not `/dev/null`: a device another user owns, refused EACCES.
    #[cfg(target_os = "linux")]
    #[test]
    fn g7_a_device_another_user_owns_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let script = "stat -c 'devzero-uid=%u' /dev/zero >&2; \
            timeout 10 \"$0\" --exact write::tests::child --nocapture";
        for row in ["G7", "G7R"] {
            let Some(out) = in_userns(row, row, d.path(), script, &[]) else {
                return;
            };
            let se = String::from_utf8_lossy(&out.stderr).to_string();
            assert!(
                !se.contains("devzero-uid=0\n"),
                "/dev/zero is root's here: {se}"
            );
            assert!(
                se.contains("child-result: Err raw_os_error=13"),
                "child stderr: {se}"
            );
        }
    }

    /// G8: a device root owns (`/dev/zero`, outside a namespace) is written by both writers.
    #[cfg(unix)]
    #[test]
    fn g8_a_device_root_owns_is_written() {
        if root_skip("G8") {
            return;
        }
        use std::os::unix::fs::MetadataExt;
        if !std::fs::metadata("/dev/zero").is_ok_and(|m| m.uid() == 0) {
            assert!(
                std::env::var_os("MNEMONIC_IO_LIB_REQUIRE_USERNS").is_none(),
                "G8 requires root-owned /dev/zero"
            );
            eprintln!("G8 SKIP: /dev/zero is not root's");
            return;
        }
        write_private_new(Path::new("/dev/zero"), b"NEW\n").unwrap();
        write_private(Path::new("/dev/zero"), b"NEW\n").unwrap();
    }

    /// G9: this user's own pty, named directly, is written (no namespace).
    #[cfg(target_os = "linux")]
    #[test]
    fn g9_its_own_tty_is_written() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("pty.py"), PTY_PY).unwrap();
        let mut py = Command::new("python3")
            .arg("-I")
            .arg(d.path().join("pty.py"))
            .arg(d.path())
            .spawn()
            .unwrap();
        let ready = d.path().join("ready");
        for _ in 0..100 {
            if ready.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let name = std::fs::read_to_string(d.path().join("name")).unwrap();
        write_private_new(Path::new(&name), b"PTY-BYTES").unwrap();
        py.wait().unwrap();
        assert_eq!(std::fs::read(d.path().join("got")).unwrap(), b"PTY-BYTES");
    }

    #[cfg(unix)]
    #[test]
    fn g11_each_group_or_other_bit_alone_refuses_a_fifo() {
        use std::os::unix::fs::MetadataExt;
        let d = tempfile::tempdir().unwrap();
        for bit in [0o040, 0o020, 0o010, 0o004, 0o002, 0o001] {
            let mode = 0o600 | bit;
            let name = format!("{mode:o}");
            let path = d.path().join(&name);
            mkfifo_mode(&path, &name);
            let m = fs::metadata(&path).unwrap();
            let e = refuse_shared_stream(&m, m.uid()).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::PermissionDenied);
            assert_eq!(e.to_string(), shared_fifo_text(mode));
        }
    }

    #[cfg(unix)]
    #[test]
    fn boundaries_alias_and_existing_at_forty_links() {
        use std::os::unix::fs::symlink;
        let d = tempfile::tempdir().unwrap();
        let mut file = d.path().join("file");
        fs::write(&file, b"x").unwrap();
        let mut alias = PathBuf::from("/dev/stdout");
        for n in 1..=41 {
            let f = d.path().join(format!("file{n}"));
            let a = d.path().join(format!("alias{n}"));
            symlink(file, &f).unwrap();
            symlink(alias, &a).unwrap();
            file = f;
            alias = a;
            if n >= 40 {
                assert_eq!(stdio_alias_of(&alias), (n == 40).then_some(1));
                assert_eq!(
                    existing(&file).unwrap(),
                    if n == 40 {
                        Existing::Exists
                    } else {
                        Existing::NotWritable
                    }
                );
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn boundaries_stdio_descriptor_numbers() {
        for (name, n) in [("/dev/stdin", 0), ("/dev/stdout", 1), ("/dev/stderr", 2)] {
            assert_eq!(stdio_alias_of(Path::new(name)), Some(n), "{name}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn boundaries_last_available_temp_name_succeeds() {
        let d = tempfile::tempdir().unwrap();
        let pid = std::process::id();
        for n in 0..99 {
            fs::write(d.path().join(format!("card.{pid}.{n}.tmp")), b"taken").unwrap();
        }
        let file = d.path().join("card");
        write_private(&file, b"new").unwrap();
        assert_eq!(fs::read(file).unwrap(), b"new");
        assert_eq!(names(d.path()).len(), 100);
    }

    #[cfg(unix)]
    #[test]
    fn boundaries_direct_regular_file_is_shortened_and_private() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("regular");
        fs::write(&file, b"long initial bytes").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        write_direct(&file, b"x").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"x");
        assert_eq!(mode_of(&file), 0o600);
    }

    #[cfg(unix)]
    #[test]
    fn new_a_stream_removed_before_the_open_is_not_created() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("fifo");
        mkfifo(&path);
        set_fault(Some(Step::RemoveBeforeOpen));
        let result = write_private_new(&path, b"new");
        set_fault(None);
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotFound);
        assert!(!path.try_exists().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn new_dev_stdout_on_a_regular_file_appends() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("out");
        fs::write(&path, b"original").unwrap();
        let file = fs::OpenOptions::new().append(true).open(&path).unwrap();
        let out = run_child("N17", &path, file.into(), None);
        assert!(String::from_utf8_lossy(&out.stderr).contains("child-result: Ok"));
        let bytes = fs::read(path).unwrap();
        assert!(bytes.starts_with(b"original"));
        assert!(String::from_utf8_lossy(&bytes).contains("via-dev-stdout"));
    }

    #[cfg(unix)]
    #[test]
    fn new_a_bare_relative_name_is_created_in_the_current_directory() {
        let d = tempfile::tempdir().unwrap();
        let out = Command::new(std::env::current_exe().unwrap())
            .current_dir(d.path())
            .args(["--exact", "write::tests::child", "--nocapture"])
            .env("MNEMONIC_IO_LIB_CHILD", "N21")
            .output()
            .unwrap();
        assert!(out.status.success());
        assert_eq!(fs::read(d.path().join("bare")).unwrap(), b"created");
    }

    #[cfg(unix)]
    #[test]
    // Path::file_name strips a final dot. A spelling requiring a directory
    // must fail at open, before creating a sibling for a different name.
    fn directory_spellings_never_attempt_temp() {
        let d = tempfile::tempdir().unwrap();
        for t in [
            d.path().join("missing/."),
            d.path().join("missing/"),
            PathBuf::new(),
        ] {
            for writer in [write_private, write_private_new] {
                set_fault(Some(Step::CreateTemp));
                let e = writer(&t, b"test").unwrap_err();
                set_fault(None);
                assert!(!e.to_string().contains("CreateTemp"), "{t:?}: {e}");
                assert!(names(d.path()).is_empty());
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn preflight_protects_the_old_inode_before_later_errors() {
        for step in [Step::Chmod, Step::Write, Step::Sync, Step::Rename] {
            let d = tempfile::tempdir().unwrap();
            let path = d.path().join("old");
            fs::write(&path, b"old").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
            set_fault(Some(step));
            let r = write_private(&path, b"test");
            set_fault(None);
            assert!(r.is_err());
            assert_eq!(mode_of(&path), 0o600);
            assert_eq!(fs::read(path).unwrap(), b"old");
        }
    }

    #[cfg(unix)]
    #[test]
    fn character_device_name_changed_after_open() {
        for writer in [write_private, write_private_new] {
            let d = tempfile::tempdir().unwrap();
            let path = d.path().join("device");
            std::os::unix::fs::symlink("/dev/null", &path).unwrap();
            set_fault(Some(Step::NotOwnerSwapped));
            let r = writer(&path, b"test");
            set_fault(None);
            r.unwrap();
            assert_eq!(fs::read(path).unwrap(), b"PLANTED");
        }
    }

    #[test]
    fn failed_rename_does_not_fall_back_to_a_copy() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("result");
        FAULT.with(|c| c.set(Some(Step::RenameToDirectory)));
        let e = write_private(&t, b"test").unwrap_err();
        FAULT.with(|c| c.set(None));
        assert!(e.raw_os_error().is_some());
        assert!(t.is_dir());
        assert!(names(&t).is_empty());
        assert_eq!(names(d.path()), ["result"]);
    }

    #[cfg(unix)]
    #[test]
    fn stdio_names_include_permitted_links_only() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("link");
        std::os::unix::fs::symlink("/dev/stdout", &p).unwrap();
        assert_eq!(names_stdio_stream(&p), Some(1));
        assert_eq!(names_stdio_stream(Path::new("/dev/null")), None);
        assert_eq!(names_stdio_stream(Path::new("/dev/stdout/.")), None);
    }
}
