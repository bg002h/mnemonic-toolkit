# Changelog

All notable changes to mnemonic-io-lib are documented here. Earlier versions are recorded only in mnemonic-engrave's git history.

## [0.1.7] - 2026-12-14

### Security

- `write_private` and `write_private_new` refuse, before any byte, this user's FIFO whose mode gives group or other any bit, and a character device neither this user nor root owns other than `/dev/null` (another user's terminal); the test is on the open handle, so symlinks in the path and a swap after the open do not matter.

## [0.1.6] - 2026-12-14

### Added

- `write::existing` and `write::Existing`: what is at an output name (absent, a stream, not writable, or an existing file), for the constellation rule that a file a tool writes is new unless `--replace` is given.
- `write::write_private_new`: writes a new owner-only file and never replaces one (a temp file hard-linked into place, or `create_new` where links are unsupported), or writes into a stream.

### Fixed

- `write_private` writes into `/dev/null` and other character devices, and into FIFOs the user owns, which keep their own mode; it failed with Operation not permitted on a device the user does not own. A FIFO another user owns is refused with Permission denied, also for root (0.1.5's mode change refused it with Operation not permitted for every user but root), by `write_private` and `write_private_new` alike and in any directory: a FIFO planted at an output name would hand its owner the bytes. A descriptor named as `/dev/stdout` or `/dev/fd/N` is written whoever owns its file. A regular file whose mode cannot be set is still refused.
