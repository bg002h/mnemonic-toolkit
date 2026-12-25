//! The one writer for an `--out <FILE>` or `--json-out <PATH>` document (codex-tk-overwrite, 2026-12-03).
//!
//! A document goes to a NEW file or nowhere. No existing file is opened for writing: not a
//! regular file, not the file that supplied the seed on stdin (under any alias), not a dangling
//! link. The body is written to a temporary file in the destination directory, synced, then
//! published under the final name with a no-replace link (`persist_noclobber`), so a reader sees
//! either no file or the whole document. The published file keeps the temporary file's owner-only
//! mode (0600 on Unix).
//!
//! Adapted from Astra's `write_document` (a7e18d7b, Codex workspace), shared here so `restore`,
//! `export-wallet`, `seed-xor split` and `slip39 split` refuse the same way (`IoFailure`, exit 32).

use std::io::Write;

use crate::error::ToolkitError;

/// Write `body` to the new file `output`. Refuses (exit 32) if `output` already exists, naming the flag.
pub(crate) fn write_new_file(flag: &str, output: &str, body: &str) -> Result<(), ToolkitError> {
    let path = std::path::Path::new(output);
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| std::path::Path::new("."));
    let fail = |e: std::io::Error| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            ToolkitError::IoFailure(format!(
                "the {flag} file already exists; refusing to overwrite it (name a new file, \
                 or remove the old one first)"
            ))
        } else {
            ToolkitError::IoFailure(format!("cannot write the output ({flag}): {}", e.kind()))
        }
    };
    // Diagnose an existing target before trying to create a sibling in
    // a potentially unwritable directory. The atomic no-replace publish
    // below remains authoritative if the path changes after this check.
    match path.symlink_metadata() {
        Ok(meta) if meta.is_dir() => {
            return Err(ToolkitError::IoFailure(format!(
                "{flag} is a directory; name a new file"
            )))
        }
        Ok(meta) if meta.is_symlink() => {
            return Err(ToolkitError::IoFailure(format!(
                "{flag} is a symbolic link; choose an unused regular file name instead"
            )))
        }
        Ok(meta) if !meta.is_file() => {
            return Err(ToolkitError::IoFailure(format!(
                "{flag} already exists and is not a regular file; leave it in place and choose an unused regular file name"
            )))
        }
        Ok(_) => return Err(fail(std::io::ErrorKind::AlreadyExists.into())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(fail(e)),
    }
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(fail)?;
    tmp.write_all(body.as_bytes()).map_err(fail)?;
    tmp.as_file().sync_all().map_err(fail)?;
    tmp.persist_noclobber(path).map_err(|e| fail(e.error))?;
    #[cfg(unix)]
    std::fs::File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(|e| {
            ToolkitError::IoFailure(format!(
                "the {flag} file was written but its directory could not be synced: {e}"
            ))
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_directory_never_suggests_removal() {
        let dir = tempfile::tempdir().unwrap();
        let e = write_new_file("--out", dir.path().to_str().unwrap(), "body").unwrap_err();
        assert!(
            matches!(e,ToolkitError::IoFailure(ref m) if m.contains("is a directory") && !m.contains("remove"))
        );
    }
    #[test]
    fn writes_a_new_file_and_leaves_no_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("out.txt");
        write_new_file("--out", p.to_str().unwrap(), "body\n").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "body\n");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn refuses_an_existing_file_and_keeps_it() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("out.txt");
        std::fs::write(&p, "old").unwrap();
        let e = write_new_file("--out", p.to_str().unwrap(), "new").unwrap_err();
        assert!(matches!(e, ToolkitError::IoFailure(ref m) if m.contains("already exists")));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "old");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_missing_directory_is_an_io_failure() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("no-such-dir").join("out.txt");
        let e = write_new_file("--out", p.to_str().unwrap(), "x").unwrap_err();
        assert!(
            matches!(e, ToolkitError::IoFailure(ref text) if text.starts_with("cannot write the output (--out):") && !text.contains(".tmp"))
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_new_file_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("out.txt");
        write_new_file("--out", p.to_str().unwrap(), "x").unwrap();
        let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
}
