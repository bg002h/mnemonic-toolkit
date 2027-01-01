# Changelog

All notable changes to mnemonic-io-lib are documented here. Earlier versions are recorded only in mnemonic-engrave's git history.

## [0.2.0] - 2026-12-31

### Removed

- `remedy::history_purge_recipes`. No printed step rewrites, copies, filters or clears the main shell history.

### Added

- `remedy::history_purge_block_on(command, system)` gives the text as a named system prints it.

### Changed

- `remedy::history_purge_block` keeps its name and argument and prints a short text. It says that the shell may have kept
  the command and the secret; that for a secret that guards real money the safe way is a new one, since copies can stay
  behind that nobody finds; one line for bash and zsh and two for fish, to take the command out; and that this does not prove
  that the secret is gone. In fish the answer is the number of every line that shows the command, each typed twice with two
  dots, as in `1..1` or `1..1 2..2`. On macOS four more
  lines open the main history file by its name and delete the copies that Terminal keeps for each window. The words to
  search for are the command's, never the secret's. Every other terminal is closed first, and the one in hand last.
- A caller that hands over a pattern in the place of a space between the words sees it shown as the space.

## [0.1.8] - 2026-12-26

### Added

- `write::write_private_nonterminal` and `write::TerminalOutput`: `write_private` that refuses a terminal, asked of the
  open handle.
- `write::names_stdio_stream` is public.

### Changed

- On non-Unix systems the writers print a warning to stderr: owner-only permissions cannot be set there.
- An output name that ends in `/` or `/.` fails at the open, before a temp file is made.
- A standard-stream alias reached through a symlink is used only where the kernel lets this user follow that link.

### Fixed

- `same_file` asks the descriptor, not the path, what `/dev/stdin`, `/dev/stdout`, `/dev/stderr` or `/dev/fd/N` is open on. On macOS a stat of such a name finds a device, so an output spelled `/dev/stdout` and redirected onto an input was not recognised as the same file. Tested on Linux with the macOS answer simulated; not yet run on a Mac.

## [0.1.7] - 2026-12-14

### Security

- `write_private` and `write_private_new` refuse, before any byte, this user's FIFO whose mode gives group or other any bit, and a character device neither this user nor root owns other than `/dev/null` (another user's terminal); the test is on the open handle, so symlinks in the path and a swap after the open do not matter.

## [0.1.6] - 2026-12-14

### Added

- `write::existing` and `write::Existing`: what is at an output name (absent, a stream, not writable, or an existing file), for the constellation rule that a file a tool writes is new unless `--replace` is given.
- `write::write_private_new`: writes a new owner-only file and never replaces one (a temp file hard-linked into place, or `create_new` where links are unsupported), or writes into a stream.

### Fixed

- `write_private` writes into `/dev/null` and other character devices, and into FIFOs the user owns, which keep their own mode; it failed with Operation not permitted on a device the user does not own. A FIFO another user owns is refused with Permission denied, also for root (0.1.5's mode change refused it with Operation not permitted for every user but root), by `write_private` and `write_private_new` alike and in any directory: a FIFO planted at an output name would hand its owner the bytes. A descriptor named as `/dev/stdout` or `/dev/fd/N` is written whoever owns its file. A regular file whose mode cannot be set is still refused.
