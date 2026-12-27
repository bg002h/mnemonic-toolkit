# FIX_stdio_contract: tk (`mnemonic`) stdio contract (§6j J4, J8, J9, J12; Q1 rename; slip39 combine passphrase)

Author: Claude Opus 5.5 (claude-opus-5-5), 2026-12-10. Small-fix track. Brief: coordinator
`briefs/author-fix-stdio-contract-tk-1210.md` (architect-stdio-contract-1208 §D item 6).
Base: mnemonic-toolkit origin/master 883b4376 (`mnemonic 0.111.0`). Rows file `design/FIX_stdio_contract.rows.tsv`
(79 rows: 57 R, 7 O, 15 P), runner `design/FIX_stdio_contract.run-rows.sh`, fixture `design/FIX_stdio_contract.v0.txt`
(the six mt1 v1 vector-0 strings).

The rule is mnemonic-engrave `design/SPEC_constellation_cli_uniformity.md` §6j ("### 6j", line 1444 at me master
1be78b8f; the §6j text last changed at 506fdbdb; me master is now 086411c2, which adds only mt's J8 exception
sentence). Below, "§6j Jn" means that section.

## 1. The defect (measured at 883b4376; every line here is a row in §5 and in the appendix)

- **J4, the BOM (architect row 23).** One leading UTF-8 byte order mark (EF BB BF) breaks every `repair` read that
  tk does itself:
  - `repair -`, `repair --in F` and `repair --in -` refuse an ms1 card with exit 2:
    `error: line 1 of stdin (51 characters) does not begin with a recognized HRP prefix ...` (R1, R3, R4).
  - `repair --ms1 -` and `repair --ms1 --in F` refuse with exit 2: `... has a character outside ASCII at position 1`
    (R2, R5).
  - An mt1 set read through `-` sets the first string aside as `UNREADABLE STRING ... character '\u{feff}'` (R6, R7).
- **J9, file names (architect rows 40 and 41).**
  - `repair --in` prints the path: `error: repair: cannot read --in /nonexistent/abc.txt: No such file or directory
    (os error 2)` (R11, R12, R14) and `error: repair: --in bad.txt: the input is not UTF-8 text` (R13).
  - `nostr --secret-file` and `silent-payment --secret-file` name no flag at all: `error: I/O error: No such file or
    directory (os error 2)` and `error: the input is not UTF-8 text` (R15-R19).
- **J8, replace and same file (architect row 35).**
  - The seven replacing writers (`write_private`) replace an existing file silently (R21-R27d, R31-R35).
  - `electrum-decrypt --decrypt-password-file F --json-out F` reads the password and then replaces the password
    file with the envelope, rc 0. The same happens through a symlink or a hard link (R37-R39), and through
  `/dev/fd/3`, `/dev/stdin` and `/proc/self/fd/3` opened on the password file (R39b-R39d). The same test is also
  what `repair --in F --out F` uses, so the same platform holes apply there (D5.3).
- **Q1 (architect row 36; Brian: rename, no alias).** `restore` and `export-wallet` take `--output`; every other tk
  writer and the constellation use `--out` (R42-R49).
- **slip39 combine (Brian 2026-12-08, "Accept with a warning").** A passphrase outside printable ASCII is used as
  given, with no word to the holder (R50, R52, R55). SLIP-0039, Passphrase section, checked against the source text
  (satoshilabs/slips `slip-0039.md`): "the passphrase MUST be a string containing only printable ASCII characters
  (code points 32-126)".
- **J12 (6A lockstep).** The manual's exit-code appendix has no line for a prompt with no terminal. §6j J12 makes it
  exit 32 (a missing device). The brief's "64" is stale; §6j J12 says 32 (the J12 heading is at 1be78b8f line 1795,
  the exit code on the next line).

**Dropped: architect row 7 (`inspect -`), already fixed at 883b4376.** It is kept as pin P0. Measured:

```
$ mnemonic inspect - < ms1.txt
exit=0
--- stdout
kind: ms1
tag: entr
payload_kind: Entr
byte_length: 16
bit_strength: 128
entropy_hex: <suppressed; pass --reveal-secret to print>
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
```

**DECIDE, the mt pin: tk's mt-cli pin stays at 480bf3a3 (mt-cli 0.3.0); it does not move to 11e13050.**
- mt origin/main (ef3ee319, with the mt#50 merge 11e13050) is 40 commits and two releases (0.4.0, 0.4.1) ahead of the
  pin, with 999 inserted lines in `mt-cli/src`.
- mt#50 itself is untagged.
- A bump would bring library changes into `repair --mt1` that this FIX neither measures nor reviews. It would also
  change texts that tk's tests pin.
- So the mt-owned reads stay as they are in this FIX: `--mt1 -` (P10) and `--mt1 --in F`, the `--mt1` write
  failure, and `cannot read` under `--mt1`. They move with a later tagged bump (FOLLOWUPS
  `mt-stdio-tk-pin-bump-inherits`, already proposed by mt#50).

## 2. The rule (decided here; every point is in a RED row)

### D1. J4: one leading BOM on tk's own repair reads

D1.1 Where. The strip happens at every read that tk's `repair` does itself (line numbers at 883b4376), and nowhere else:
- `cmd/repair.rs` `gather`, the `read_stdin` closure (716): this covers `-`, `--ms1 -` and `--in -`.
- `read_in` (258): this covers `--in F`, also with `--ms1`.
- `run_mt1`'s own stdin read (561), the `-` beside a typed mt1 string (R7).
- `run_mt1`'s own file read (546, the bytes `b` added at 572).

D1.2 How. If the text read starts with U+FEFF, those three bytes are removed from the same buffer, and nothing else
changes:
- `String::drain(..3)` on the `Zeroizing<String>` or the `String`;
- for `run_mt1`'s bytes, the slice from offset 3 is what is appended to `body`.

No second copy of the read text is made (brief ruling 4).

D1.3 Only one. A second BOM (R8: the count becomes 51 characters, still exit 2) or a BOM at the start of a later line
(P9, unchanged) is part of the line, as today.

D1.4 mt's own reads are unchanged. `--mt1 -` with no positional and `--mt1 --in F` are read by mt-cli's library
reader (`stdin_dash`, `input`), which this FIX does not touch (P10 pins it). They move with the pin bump (§1).

D1.5 No new text, no exit code change, and no change to how a terminal read looks (brief ruling 3).

### D2. J9: a file named by its flag

D2.1 `repair --in F`, the non-dense branch of `read_in`:
- `error: repair: cannot read the --in file: <os error>`, exit 32 (R11, R12, R14);
- `error: repair: the --in file is not UTF-8 text`, exit 2 (R13).

The dense branch (`repair: the --in value (argument N, L characters) could not be opened: ...` with its hint and
purge block) is unchanged: it already names the value by position, not by its text.

D2.2 `nostr --secret-file F` and `silent-payment --secret-file F` (nostr.rs 220, silent_payment.rs 253):
- `error: nostr: cannot read the --secret-file file: <os error>`, exit 32 (R15, R17);
- `error: nostr: the --secret-file file is not UTF-8 text`, exit 2 (R16);
- the same two texts with `silent-payment:` in place of `nostr:` (R18, R19).

The file is read with `std::fs::read` into `Zeroizing<Vec<u8>>`. It is then checked as UTF-8 in place
(`std::str::from_utf8`), and the trimmed slice is copied once into the `Zeroizing<String>` the verb already holds.
That removes today's unzeroized `String` (SECRET line, §8). A good file reads as today (P20).

D2.3 `<os error>` is `std::io::Error`'s Display, as today. The path is printed nowhere in these lines.

### D3. J8: the replace line

D3.1 The seven `write_private` sites (§3.1) print one stderr line, `mnemonic: replaced <name>`, when all three hold:
- before the write, the target was an existing regular file (`std::fs::metadata`, which follows a symlink:
  `is_file()`);
- `stdio_alias_of(path)` is `None` (brief ruling 5). This is mnemonic-io-lib 0.1.5 `src/write.rs`'s private test
  (`spelled_alias` 160, `stdio_alias_of` 177, `alias_fd` 204), copied into tk as `src/stdio_alias.rs`, as md, mk
  and mt did. On a target that is not unix it is `None`;
- `write_private` returns `Ok`. A write that fails over an existing regular file prints no line and keeps the old
  file (P61: a read-only directory).

D3.2 The replacement notice follows the successful write. In final-word and seed-xor combine, JSON output can precede advisory lines, so the replacement notice need not be last. A failed write prints no replacement notice and keeps the old file
(`write_private`). The exit code is unchanged (0).

D3.3 Not printed for:
- a new file (P28);
- a stdio alias such as `/dev/stdout` (P29);
- a directory (P30, today's error unchanged: `error: --json-out write dd: Is a directory (os error 21)`, 32);
- `/dev/null` or any other non-regular target (today's errors unchanged);
- a failed write over an existing file (P61: rc 32, no `replaced` line, the old file kept).

### D4. `<name>`

D4.1 The first rule that applies wins:
1. A dense value (`mt_cli::argv::dense_value`) is named as tk's messages name it (`argv_shape::shown`):
   `the <flag> value (argument N, L characters)`. The argument number is the scan's (`shown_at` with
   `scan.value_position`) where the verb has the scan (repair), else `shown` (R27d:
   `mnemonic: replaced the --out value (argument 5, 50 characters)`).
2. A path that is not UTF-8, or holds an ASCII control character or a backslash, gets the placeholder
   `the <flag> file` (R34: `mnemonic: replaced the --json-out file`).
3. A path that begins with `-` gets `./` in front, and the result then goes to rule 4 or 5 (R33:
   `mnemonic: replaced ./-o.txt`; R33b: `-o ld.txt` -> `mnemonic: replaced './-o ld.txt'`).
4. A path made only of `A-Z a-z 0-9 _ . / , : @ + -` is printed as it is (R21-R27).
5. Any other path is single-quoted, each `'` written as `'\''` (R32: `mnemonic: replaced 'o ld.txt'`; R35:
   `mnemonic: replaced 'it'\''s.txt'`).

This is a new `shell_word` in `src/stdio_alias.rs`, following me's rule (`crates/me-cli/src/main.rs:2104` at me 086411c2); an empty path is single-quoted (`''`). A symlink is
named as given (R31: `mnemonic: replaced l.txt`, and `l.txt` is still a link).
**Changed 2026-12-25:** the replacing writers refuse a symlink to a file or to nothing (exit 32: `the path is a
symbolic link; name the file itself`), so R31 is `rc=32`, `link`. A link to a stream (`/dev/stdout`, a FIFO) is
written into as before.

D4.2 The no-clobber writers keep refusing (`output_file::write_new_file`, codex-tk-overwrite RULED 2026-12-03,
coordinator `agent-reports/grade-codex-register-1203.md:61`). These are:
- `restore --out`, `export-wallet --out`;
- `slip39 split --json-out`, `seed-xor split --json-out`.

An existing path, the same file as stdin included, is refused with exit 32, and no `replaced` line is ever printed
(R59, R60, R62, R63). This is a third exception to §6j J8, after `ms hashlock --random` and `mt repair`. It is
recorded in me's §6j by the §3.3 delta S5, which is a me change.

An existing symbolic link is reported as `<flag> is a symbolic link; choose an unused regular file name instead`. Devices and other special files are left in place.

The refusal names the flag and never the path (§6j J9: the path appears only in a success line; a dense value such as an
ms1 typed as the file name was echoed whole). `write_new_file`'s "already exists" text becomes, for existing regular files:

`error: the <flag> file already exists; refusing to overwrite it (name a new file, or remove the old one first)`

(R46: `error: the --out file already exists; ...`; R59 and R63: `error: the --json-out file already exists; ...`.) The
other `write_new_file` failure text (`<flag> <path>: <os error>`) is unchanged here (FOLLOWUPS `tk-stdio-j9-sweep`).

### D5. J8: an output that is an input

D5.1 `electrum-decrypt` is the only replacing writer that also reads a named file (`--decrypt-password-file`).
final-word, seedqr, seed-xor combine and slip39 combine read only argv, `@env:` and stdin.

D5.2 When `--json-out` and `--decrypt-password-file` (not `-`) are the same file (the same path, a symlink to it, or a
hard link: device and inode), the run is refused with exit 8 before the password file is read and before anything is
written:

`error: electrum-decrypt: the --json-out file and the --decrypt-password-file file are the same file (the same path, a symlink or a hard link), and mnemonic does not write into a file it reads its input from. Write to a new name.`

(R37-R39, R39b-R39d: the password file still holds `test-password`. R39e: the refusal comes before the password file
is read, so a password file with mode 000 is refused 8, not 32.)

D5.3 How. `stdio_alias::same_file(out, input)` (in `src/stdio_alias.rs`, `pub(crate)`; it replaces repair's `same_file`,
repair.rs 370) is true when both name the same existing regular file:
- (unix) `fs::metadata` of each gives the same (dev, ino);
- (unix) or `stdio_alias_of(input) == Some(n)` and fstat of a dup of descriptor n gives `out`'s (dev, ino) (F-687e: on
  macOS `stat` of `/dev/fd/N` does not reach the file, passphrase_input.rs 183-189);
- (not unix) `fs::canonicalize` of both succeed and are equal (the same path or a symlink; a hard link is not detected
  there).

repair's call sites (`--in` and `--out`) use the same function. A `--json-out` that does not exist yet is never the same
file. On Linux the (dev, ino) test alone refuses `/dev/fd/N`, `/dev/stdin` and `/proc/self/fd/N` (R39b-R39d); the
macOS descriptor fallback and non-Unix canonicalization are not exercised by the Linux rows, and the macOS case has a `#[cfg(unix)]` test (§6).

D5.4 `-` is never the same file as an output (§6j J8):
- `--decrypt-password-file - --json-out pw.txt < pw.txt` replaces `pw.txt` and prints `mnemonic: replaced pw.txt`
  (R40);
- likewise `slip39 combine --share - --json-out s.txt < s.txt` (P36 becomes `1`; see §5).

D5.5 `repair`'s own `--out` same-file refusal (exit 8, §2.1 of SPEC_repair_move) is unchanged (P41).

### D6. Q1: `--output` becomes `--out`, with no alias

D6.1 The flag. `restore` (restore.rs 287) and `export-wallet` (export_wallet.rs 370) take
`#[arg(long = "out", value_name = "FILE", default_value = "-")]`. The Rust field keeps its name `output`.
- `--output` is then a clap error, exit 64:
  `error: unexpected argument '--output' found` / `tip: a similar argument exists: '--out'` (R43, R45; measured on a
  prototype build, §5).
- Help shows `--out <FILE>` (R48, R49).
- `--out -` is stdout, as `--output -` was (R47).

D6.2 Texts that name the flag change with it:
- `write_new_file`'s flag argument becomes `"--out"`, at restore.rs 680 and export_wallet.rs 905 and 1255. The
  refusal reads `error: the --out file already exists; refusing to overwrite it (name a new file, or remove the old
  one first)`, exit 32 (R46, R62; the text is D4.2's, which names the flag and not the path).
- coldcard_edge.rs 421: `warning: --output {file:?}: ...` becomes `warning: --out {file:?}: ...`.

D6.3 The GUI (mnemonic-gui `src/schema/mnemonic.rs` 810 and 1876 at gui origin/master c7943f1, saved-form values in
`persistence.rs`) and tk's `docs/manual-gui` move with mnemonic-gui's tk pin bump, in a paired PR (FOLLOWUPS
`tk-out-rename-gui`). The GUI manual's CI reads mnemonic-gui's schema, not tk's binary, so this PR does not turn it
red.

The tk release that carries the rename ships only with or after the paired mnemonic-gui release. The GUI starts the
`mnemonic` on PATH and refuses only a tk older than its `pinned_version`, so a GUI without the rename, run against a tk
with it, sends `--output FILE` for `restore` or `export-wallet` and gets exit 64 (only when the user picks a file: the
GUI omits a flag left at its default `-`). It fails closed.

### D7. slip39 combine: a passphrase outside printable ASCII

D7.1 After `slip39_combine` returns `Ok` (slip39.rs 709), if any character of the passphrase is outside U+0020-U+007E,
one stderr line is printed before any other line of the success path:

`warning: slip39 combine: the passphrase has a character outside printable ASCII, which SLIP-39 does not allow (only characters 32 to 126); it was used all the same, so a wallet that follows SLIP-39 may refuse it.`

D7.2 What the warning changes, and what it does not:
- The passphrase is used as given but for the spaces at its ends (J4), so the recovered secret is unchanged (R50:
  `48773706920cdb53302ecedecbafa676`).
- The exit code is unchanged (0).
- It covers a tab (R52) and DEL (R55).
- It does not fire for space and tilde (P54), for `TREZOR` given on stdin with its one newline stripped (P53), or
  with no passphrase (P56).

D7.3 A combine that fails prints no warning (R57: unchanged). `slip39 split` is unchanged (P58). Its refusal is owed
by the convention unit (FOLLOWUPS `tk-slip39-split-passphrase-limit`, proposed by
architect-me-stdio-6j-slip39-1208), not here.

### D8. J12 in the manual only

tk has no verb whose only input channel is a prompt, so no code changes. The 6A appendix gains the rule (§7).

## 3. Changes

### 3.1 Code (`crates/mnemonic-toolkit/src`, lines at 883b4376)

- New `src/stdio_alias.rs` (declared in `main.rs`/`lib.rs` beside `output_file`). It holds:
  - `stdio_alias_of` (copied from io-lib 0.1.5, see D3.1);
  - `shell_word(path, flag) -> String` (D4);
  - `same_file(out, input)` (D5.3, with the fd-based and the non-unix forms; it replaces repair.rs 370);
  - `replace_notice(stderr, flag, path, existed, position)`, which prints D3's line.

  Each site takes `existed = fs::metadata(path).is_ok_and(|m| m.is_file()) && stdio_alias_of(path).is_none()`
  before its `write_private`, and calls `replace_notice` after the `Ok`. The sites are:
  - repair.rs 1049, flag `--out`, position `scan.value_position("out")`;
  - final_word.rs 177;
  - electrum_decrypt.rs 173;
  - seedqr.rs 309 and 337;
  - seed_xor.rs 509;
  - slip39.rs 960.

  The last six use flag `--json-out` and position `None`.
- repair.rs:
  - D1 at the four reads in D1.1;
  - D2.1's texts at 274 and 280;
  - `same_file` is used from `stdio_alias` (D5.3), for `--in`/`--out` too.
- output_file.rs 26-30: the "already exists" text names the flag and not the path (D4.2).
- nostr.rs 220-226 and silent_payment.rs 253-258: D2.2.
- electrum_decrypt.rs: D5's check before the read at 131. The error variant is `ToolkitError::Refused`, which is exit 8.
- restore.rs 287 and 680, export_wallet.rs 370, 905 and 1255, wallet_export/coldcard_edge.rs 421: D6.
- slip39.rs, after 709: D7.

### 3.2 Help text

- `restore --help` and `export-wallet --help`: `--output <OUTPUT>` becomes `--out <FILE>`, and the help sentence is
  unchanged.
- No other help text changes. The `--json-out` help lines do not mention the replace line; the manual does (§7).

### 3.3 Spec delta (each old text matches once, checked with `grep -c -F`; a quoted text that wraps in this document wraps at a single space, and the indent of a continuation line is not part of it)

- S1, tk `design/SPEC_repair_move.md` (line 262):
  - old: "A path that cannot be opened is named only when `mt_cli::argv::dense_value` is false for it"
  - new: "A path that cannot be read is never printed (SPEC_constellation_cli_uniformity §6j J9): *\"repair: cannot
    read the --in file: <os error>\"* (32) or *\"repair: the --in file is not UTF-8 text\"* (2) when
    `mt_cli::argv::dense_value` is false for it"
- S2, tk `design/SPEC_repair_move.md` (line 262):
  - old: "a line that cannot be routed is refused by line number and length, never by its text."
  - new: "a line that cannot be routed is refused by line number and length, never by its text. One leading UTF-8
    byte order mark on stdin or on the `--in` file is dropped before the lines are split (§6j J4); a second one, or
    one at the start of a later line, is part of that line. Under `--mt1` with no positional, mt's reader reads
    stdin and the file, and drops no mark."
- S3, tk `design/SPEC_slip39_v0_13_0.md` (line 156):
  - old: "| `--passphrase <P>` | no | `\"\"` | SLIP-39 passphrase used at split time |"
  - new: "| `--passphrase <P>` | no | `\"\"` | SLIP-39 passphrase used at split time; one with a character outside
    printable ASCII (32-126) is used as given, with one stderr warning after a successful combine (Brian
    2026-12-08) |"
- S4, tk `design/SPEC_mnemonic_restore.md` (line 44):
  - old: "`--output <FILE>`"
  - new: "`--out <FILE>` (renamed from `--output`, no alias; FIX_stdio_contract D6)"
- S4b, tk `design/SPEC_export_wallet_v0_8.md` (line 26):
  - old: "[--output <path|->]"
  - new: "[--out <path|->]   "

  The new text keeps the column; the spaces are three.
- S5, mnemonic-engrave `design/SPEC_constellation_cli_uniformity.md` §6j J8 (a me change, matched once at me master
  086411c2):
  - old: "evidence if a correction was wrong. Tests:"
  - new: "evidence if a correction was wrong. Exception: `mnemonic restore --out`, `mnemonic export-wallet --out` and
    the `--json-out` of `mnemonic slip39 split` and `mnemonic seed-xor split` refuse any existing path with exit 32,
    the same file as stdin included (codex-tk-overwrite, 2026-12-03): a wallet document or a share set is never
    replaced. Tests:"

- S6, the same me file and §6j J8 (matched once at me master 086411c2; the two old texts do not overlap):
  - old: "quoted as §6h quotes a path), and exits 0. A failure leaves the old file untouched."
  - new: "quoted as §6h quotes a path), and exits 0. Exception: `mnemonic` and `mt` print it at write time,
    which can precede later advisories (FIX_stdio_contract D3.2). A failure leaves the old file untouched."

  S5 and S6 land as one me spec-copy PR after tk merges, as mt#50's did (me#99).

### 3.4 CHANGELOG (`CHANGELOG.md`, `## [Unreleased]`, a new first item)

`- **stdio contract (§6j J4, J8, J9; Q1).** **Breaking:** \`restore\` and \`export-wallet\` \`--output\` is now \`--out\` (no alias; \`--output\` exits 64). \`repair\` drops one leading byte order mark on stdin and \`--in\`. \`repair --in\`, \`nostr --secret-file\` and \`silent-payment --secret-file\` name the file by its flag (\`cannot read the --in file: ...\`), never by its path. The seven \`--json-out\`/\`repair --out\` writers that replace a file print \`mnemonic: replaced <path>\`. \`electrum-decrypt\` refuses a \`--json-out\` that is its \`--decrypt-password-file\` (exit 8). The no-clobber refusal of \`restore\`, \`export-wallet\` and the two \`split\` verbs names the flag, not the path (\`the --out file already exists; ...\`). \`slip39 combine\` warns when the passphrase has a character outside printable ASCII and uses it as given.`

## 4. Holder-visible changes

| Run | Today (883b4376) | After |
|---|---|---|
| `repair -`, `--in F`, `--in -` with a BOM before an ms1 | exit 2, `line 1 of ... (51 characters) does not begin with a recognized HRP prefix ...` | as without the BOM (exit 0) |
| `repair --ms1 -`, `--ms1 --in F` with a BOM | exit 2, `... character outside ASCII at position 1 ...` | as without the BOM |
| `repair -` (mt1 set, BOM) | string 1 set aside, `UNREADABLE STRING` | as without the BOM |
| `repair - ` with two BOMs | `(52 characters)` | `(51 characters)`, exit 2 |
| `repair --in` unreadable | `error: repair: cannot read --in <path>: <os error>` (32) | `error: repair: cannot read the --in file: <os error>` (32) |
| `repair --in` not UTF-8 | `error: repair: --in <path>: the input is not UTF-8 text` (2) | `error: repair: the --in file is not UTF-8 text` (2) |
| `nostr`/`silent-payment --secret-file` unreadable | `error: I/O error: <os error>` (32) | `error: <verb>: cannot read the --secret-file file: <os error>` (32) |
| `nostr`/`silent-payment --secret-file` not UTF-8 | `error: the input is not UTF-8 text` (2) | `error: <verb>: the --secret-file file is not UTF-8 text` (2) |
| a replacing writer over an existing file | silent | stderr `mnemonic: replaced <name>` (D3, D4) |
| `electrum-decrypt --decrypt-password-file F --json-out F` (also via a link, `/dev/fd/N`, `/dev/stdin`, `/proc/self/fd/N`) | exit 0, `F` replaced by the envelope | exit 8, D5's text, `F` unchanged |
| the same with `F` at mode 000 | exit 32, `cannot read F: Permission denied` | exit 8, D5's text (refused before the read) |
| a replace that fails over an existing file (read-only directory) | exit 32, no `replaced` line | unchanged (P61) |
| `restore`/`export-wallet --output F` | writes `F` | exit 64, clap `unexpected argument '--output' found` / `tip: a similar argument exists: '--out'` |
| `restore`/`export-wallet --out F` | exit 64, `unexpected argument '--out'` | writes `F` (a new file) |
| `restore --output F`, `export-wallet --output F`, `F` exists | `error: --output F: already exists; ...` (32), the path printed | `--output` is refused, exit 64 |
| `restore --out F`, `export-wallet --out F`, `F` exists | (`--out` is unknown, 64) | `error: the --out file already exists; refusing to overwrite it (name a new file, or remove the old one first)` (32), no path |
| `seed-xor split --json-out F`, `slip39 split --json-out F`, `F` exists | `error: --json-out F: already exists; ...` (32), the path printed | `error: the --json-out file already exists; ...` (32), no path |
| `restore`/`export-wallet` with `--output` given no value (clap) | `error: a value is required for '--output <OUTPUT>' but none was supplied` (64) | with `--out`: `error: a value is required for '--out <FILE>' but none was supplied` (64); `--output` is `unexpected argument` (R64) |
| `export-wallet --format coldcard-edge --out F`, name warning | `warning: --output "F": ...` | `warning: --out "F": ...` |
| `slip39 combine`, passphrase outside 32-126, success | no warning | D7's warning before any other success-path line; secret and exit unchanged |

## 5. RED rows

Run with `ROWTMP=/scratch/cache/tmp/<dir>/rows bash design/FIX_stdio_contract.run-rows.sh
design/FIX_stdio_contract.rows.tsv <BIN_DIR> <OUT> [ids]`.

Where the rows run:
- Linux only: bash, `/dev/stdout`, os error texts, symlinks, hard links and file modes. A macOS or Windows run is not
  covered.
- No row needs a terminal.
- The rows run as a non-root user: P61 (`chmod 555`) and R39e (`chmod 000`) do not hold as root.
- ROWTMP must be on a disk, not `/tmp`. The rows use `/scratch/cache/tmp/fix-stdio-tk-1210/rows`.

How the rows assert:
- A row that prints `rc=` asserts the exit code itself, and its runner `exit=` is that of its last command (often
  `grep`).
- The RED column is the output pasted in the appendix, on a binary built from 883b4376.
- An O row is the oracle its R row must equal after the fix, byte for byte, in stdout and stderr.

R39c checks a named `/dev/stdin` for file aliasing. R40 consumes stdin through `-` without naming an input file and reports replacement.

| Row | What | RED (883b4376) | GREEN |
|---|---|---|---|
| P0 | `inspect -` (dropped row 7) | exit 0, `kind: ms1` | unchanged |
| R1 | `repair - < bom.txt` | exit 2, `error: line 1 of stdin (51 characters) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1); the value is not shown` | = O1 (exit 0, the ms1 on stdout) |
| R2 | `repair --ms1 - < bom.txt` | exit 2, `error: repair: ms1 string 1 has a character outside ASCII at position 1; ...` | = O2 |
| R3 | `repair --in bom.txt` | exit 2, `error: line 1 of --in (51 characters) ...` | = O3 |
| R4 | `repair --in - < bom.txt` | exit 2, `error: line 1 of stdin (51 characters) ...` | = O4 |
| R5 | `repair --ms1 --in bom.txt` | exit 2, `... character outside ASCII at position 1 ...` | = O5 |
| R6 | `repair - < bomv0.txt` (mt1) | rc=0, `A string mt could not read was set aside`, `UNREADABLE STRING ... '\u{feff}'` | = O6 |
| R7 | typed mt1 + `-` with a BOM | `UNREADABLE STRING. string 2 ...` | = O7 |
| R8 | two BOMs | exit 2, `line 1 of stdin (52 characters) ...` | exit 2, `line 1 of stdin (51 characters) ...` |
| P9 | BOM on line 2 | exit 2, `line 2 of stdin (51 characters) ...` | unchanged |
| P10 | `repair --mt1 - < bomv0.txt` (mt's reader) | `UNREADABLE STRING`, rc=0, `6` | unchanged (pin bump) |
| R11 | `repair --in /nonexistent/abc.txt` | 32, `error: repair: cannot read --in /nonexistent/abc.txt: No such file or directory (os error 2)` | 32, `error: repair: cannot read the --in file: No such file or directory (os error 2)` |
| R12 | `repair --in dd` | 32, `error: repair: cannot read --in dd: Is a directory (os error 21)` | 32, `error: repair: cannot read the --in file: Is a directory (os error 21)` |
| R13 | `repair --in bad.txt` | 2, `error: repair: --in bad.txt: the input is not UTF-8 text` | 2, `error: repair: the --in file is not UTF-8 text` |
| R14 | `repair --ms1 --in /nonexistent/abc.txt` | as R11 RED | as R11 GREEN |
| R15 | `nostr --network signet --secret-file /nonexistent/s.txt` | 32, `error: I/O error: No such file or directory (os error 2)` | 32, `error: nostr: cannot read the --secret-file file: No such file or directory (os error 2)` |
| R16 | `nostr ... --secret-file bad.txt` | 2, `error: the input is not UTF-8 text` | 2, `error: nostr: the --secret-file file is not UTF-8 text` |
| R17 | `nostr ... --secret-file dd` | 32, `error: I/O error: Is a directory (os error 21)` | 32, `error: nostr: cannot read the --secret-file file: Is a directory (os error 21)` |
| R18 | `silent-payment ... /nonexistent/s.txt` | 32, `error: I/O error: No such file or directory (os error 2)` | 32, `error: silent-payment: cannot read the --secret-file file: No such file or directory (os error 2)` |
| R19 | `silent-payment ... bad.txt` | 2, `error: the input is not UTF-8 text` | 2, `error: silent-payment: the --secret-file file is not UTF-8 text` |
| P20 | `nostr --network signet --secret-file sk.txt` | exit 0, `tb1pvvym...0mcp46` | unchanged |
| R21 | final-word `--json-out old.txt` | `rc=0`, `0`, `-rw-------` | `rc=0`, `1`, `-rw-------` |
| R22 | seedqr encode | `rc=0`, `0` | `rc=0`, `1` |
| R23 | seedqr decode | `rc=0`, `0` | `rc=0`, `1` |
| R24 | seed-xor combine | the phrase, `rc=0`, `0` | the phrase, `rc=0`, `1` |
| R25 | slip39 combine | the secret, `rc=0`, `0` | the secret, `rc=0`, `1` |
| R26 | electrum-decrypt | `rc=0`, `0` | `rc=0`, `1` |
| R27 | repair `--ms1 - --out old.txt` | the ms1, `rc=0`, `0`, the ms1 | the ms1, `rc=0`, `1`, the ms1 |
| R27d | repair `--out "$MS1"` (dense name) | the ms1, `rc=0`, `0`, no replace line | the ms1, `rc=0`, `0`, `mnemonic: replaced the --out value (argument 5, 50 characters)` |
| P28 | new file | `rc=0`, `0`, `new.json` | unchanged |
| P29 | `--json-out /dev/stdout > f.txt` | `rc=0`, `0`, `129` | unchanged |
| P30 | `--json-out dd` | 32, `error: --json-out write dd: Is a directory (os error 21)` | unchanged |
| R31 | symlink `l.txt` | `rc=0`, `link` | `rc=0`, `mnemonic: replaced l.txt`, `link` |
| R32 | `'o ld.txt'` | `rc=0` | `rc=0`, `mnemonic: replaced 'o ld.txt'` |
| R33 | `--json-out=-o.txt` | `rc=0` | `rc=0`, `mnemonic: replaced ./-o.txt` |
| R33b | `--json-out='-o ld.txt'` (a dash and a space), count of stderr lines, the replace line | `rc=0`, `2`, no replace line (exit 1) | `rc=0`, `3`, `mnemonic: replaced './-o ld.txt'` |
| R34 | a tab in the name | `rc=0` | `rc=0`, `mnemonic: replaced the --json-out file` |
| R35 | `it's.txt` | `rc=0` | `rc=0`, `mnemonic: replaced 'it'\''s.txt'` |
| P36 | slip39 combine `--share -` from `s.txt`, `--json-out s.txt` | the secret, `rc=0`, `0` | the secret, `rc=0`, `1` (D5.4; this P row's count changes, and it pins that `-` is not refused) |
| R37 | `--decrypt-password-file pw.txt --json-out pw.txt` | `rc=0`, pw.txt holds the envelope | exit 8 with D5's text on stderr, `rc=8`, `test-password` |
| R38 | the same through a symlink | as R37 | as R37 |
| R39 | the same through a hard link | as R37 | as R37 |
| R39b | `--decrypt-password-file /dev/fd/3 --json-out pw.txt 3< pw.txt` | `rc=0`, pw.txt holds the envelope | `rc=8`, `test-password` |
| R39c | `--decrypt-password-file /dev/stdin --json-out pw.txt < pw.txt` | as R39b | as R39b |
| R39d | `--decrypt-password-file /proc/self/fd/3 --json-out "$PWD/pw.txt" 3< pw.txt` | as R39b | as R39b |
| R39e | `chmod 000 pw.txt`, then the R37 command, then `chmod 600` and `cat` | `rc=32`, `error: --decrypt-password-file: cannot read pw.txt: Permission denied (os error 13)`, `test-password` | `rc=8`, D5's text, `test-password` |
| R40 | `--decrypt-password-file - --json-out pw.txt < pw.txt` | `rc=0`, `0` | `rc=0`, `1` |
| P41 | `repair --ms1 --in ms1.txt --out ms1.txt` | 8, `error: repair: --out ms1.txt is the --in file, ...` | unchanged |
| R42 | `restore ... --out r.txt` | `rc=64`, `0`, clap `unexpected argument '--out' found` | `rc=0`, `0`, `master fingerprint: 73c5da0a  (passphrase: none)` |
| R43 | `restore ... --output r.txt` | exit 0 | exit 64, `error: unexpected argument '--output' found` / `tip: a similar argument exists: '--out'` |
| R44 | `export-wallet ... --out e.json` | `rc=64` | `rc=0`, `-rw-------` |
| R45 | `export-wallet ... --output e.json` | exit 0 | exit 64, as R43 |
| R46 | `restore --out old.txt` | `rc=64`, `old` | `rc=32`, `old`, `error: the --out file already exists; refusing to overwrite it (name a new file, or remove the old one first)` |
| R47 | `--out -` equals stdout | `rc=64`, cmp fails | `rc=0`, `same` |
| R48 | `restore --help` | `      --output <OUTPUT>` | `      --out <FILE>` |
| R49 | `export-wallet --help` | `      --output <OUTPUT>` | `      --out <FILE>` |
| R50 | combine, `TRÉZOR` | `48773706920cdb53302ecedecbafa676`, no warning | the same secret, D7's warning as stderr line 1 |
| P51 | combine, `TREZOR` | `bb54aac4b89dc868ba37d9cc21b2cece` | unchanged |
| R52 | combine, `TRE<tab>ZOR` on stdin | `02cfcbdf9db13ea611610e2e73fe8472` | the same, D7's warning first |
| P53 | combine, `TREZOR\n` on stdin | `bb54...` | unchanged |
| P54 | combine, `T ~Z` | `862b33cef1d4b88eb43a817052370725` | unchanged |
| R55 | combine, DEL | `299702ee1b7552ceb2d94f4acfbaa2fd` | the same, D7's warning first |
| P56 | combine, no passphrase | `3972a9318cf16a33ee9b0564c5a0bd0b` | unchanged |
| R57 | a bad share and `TRÉZOR` | 2, `... word at index 19 not in SLIP-39 wordlist` | unchanged (no warning on failure) |
| R57b | a combine that fails after share parsing (one share of a 2-of-2 group) and `TRÉZOR` | `rc=2`, `error: slip39 combine: insufficient shares for group 0: need 2, got 1` | unchanged (no warning on a failing combine; pins D7.3 for a failure after share parsing) |
| P58 | split with `TRÉZOR` | `rc=0`, `2` | unchanged |
| R59 | seed-xor split `--json-out old.txt` | `rc=32`, `old`, `error: --json-out old.txt: already exists; refusing to overwrite it (name a new file, or remove the old one first)` | `rc=32`, `old`, `error: the --json-out file already exists; refusing to overwrite it (name a new file, or remove the old one first)` |
| R60 | `restore --out old.txt`, exit code, count `replaced`, the file | `rc=64`, `0`, `old` (`--out` is unknown) | `rc=32`, `0`, `old` |
| P61 | a read-only directory over an existing file (`ro/f.txt`, `chmod 555 ro`), `final-word --json-out ro/f.txt`, counts of `replaced` and of `Permission denied` in stderr | `rc=32`, `0` (no `replaced` line), `1`, `old` | unchanged (pins D3.1's third gate: no line before a failed write) |
| R62 | `export-wallet ... --out old.txt` | `rc=64`, `old`, clap `unexpected argument '--out' found` | `rc=32`, `old`, `error: the --out file already exists; refusing to overwrite it (name a new file, or remove the old one first)` |
| R63 | `slip39 split ... --json-out old.txt` | `rc=32`, `old`, `error: --json-out old.txt: already exists; refusing to overwrite it (name a new file, or remove the old one first)` | `rc=32`, `old`, `error: the --json-out file already exists; refusing to overwrite it (name a new file, or remove the old one first)` |
| R64 | `restore ... --out` with no value | `rc=64`, clap `unexpected argument '--out' found` | `rc=64`, `error: a value is required for '--out <FILE>' but none was supplied` (RED of the old flag: `error: a value is required for '--output <OUTPUT>' but none was supplied`, run on `--output`) |

R43 and R45 GREEN, and R42 and R44-R49 GREEN, were measured on a prototype: 883b4376 with only D6.1's two attribute
lines changed. It was built at /scratch/cache/fix-stdio-tk-1210/proto, and the edit was reverted, so nothing of it is
in this branch. On the prototype, R46 printed `error: --output old.txt: already exists ...`, which is what D6.2 fixes.

Coverage map (rule sentence -> rows):

| Rule | Rows |
|---|---|
| D1.1 | R1-R7 |
| D1.3 | R8, P9 |
| D1.4 | P10 |
| D2.1 | R11-R14 |
| D2.2 | R15-R19, P20 |
| D3.1 | R21-R27 |
| D3.1 (third gate) | P61 |
| D3.3 | P28, P29, P30, P61 |
| D4.1 | R27d, R31-R35, R33b |
| D4.2 | R59, R60, R62, R63 |
| D5 | R37-R40, R39b-R39e, P36, P41 |
| D6 | R42-R49, R64 |
| D7 | R50-R58 |
| dropped row 7 | P0 |
| coldcard-edge warning text (D6.2) | no row: the only fixtures are mainnet keys (tests/export_wallet_coldcard_edge.rs), and rows are signet-only; it is covered by the test change in §6 |

## 6. Tests

### Tests that change (grep at 883b4376: `git grep -n -e '--output' -- tests`, the stderr pins of each changed text)

T1. `--output` becomes `--out` in 26 test files (129 occurrences, 95 of them the `"--output"` argument literal):

> arch_sparrow_tr.rs 3, bughunt_1125_r1.rs 2, bughunt_s1.rs 18, bughunt_s2.rs 1, bughunt_s3.rs 4,
> cli_argv_accept_warn.rs 4, cli_bip388_validity.rs 5, cli_export_wallet_bsms.rs 1, cli_export_wallet_coldcard.rs 9,
> cli_export_wallet_descriptor.rs 4, cli_export_wallet_electrum.rs 3, cli_export_wallet_green.rs 5,
> cli_export_wallet_jade.rs 2, cli_export_wallet_sparrow.rs 4, cli_export_wallet_specter.rs 3,
> cli_export_wallet_unsorted_multi_refusal.rs 4, cli_network_fail_open.rs 11, cli_network_rule_export_wallet.rs 2,
> cli_non_utf8_input.rs 1, cli_restore_multisig_format.rs 4, cli_restore.rs 8, codex_security_1203.rs 15,
> export_wallet_coldcard_edge.rs 8, export_wallet_origin_warnings.rs 1, sparrow_unsorted_multi.rs 6,
> stdout_write_errors.rs 1

Notes on these:
- Only `restore` and `export-wallet` take `--output`; clap refuses it on every other verb, so every argument
  occurrence is one of theirs.
- Doc comments and assertion messages that name the flag change the same way.

T2. `codex_security_1203.rs` 1245, the source-grep guard: the pattern
`"output_file::write_new_file(\"--output\", &args.output"` becomes `"output_file::write_new_file(\"--out\", &args.output"`.
Its count stays 2. The restore pattern `write_document(&args.output` is unchanged (count 5), because the field keeps
its name.

T3. `src/output_file.rs` unit tests 53, 63, 73 and 83 pass `"--output"` as the flag label. They become `"--out"`; the
assertions only check `contains("already exists")`.

T3b. `tests/cli_cc1205_outputs_restore.rs` 91-94 (`assert_refused_kept`, used by the seed-xor split and slip39 split
rows at 126, 153 and 204) pins the whole refusal text with the path:
`"error: --json-out {}: already exists; refusing to overwrite it (name a new file, or remove the old one first)\n"`
(with `named.display()`). It becomes
`"error: the --json-out file already exists; refusing to overwrite it (name a new file, or remove the old one first)\n"`,
with no argument. Line 176 (`contains("already exists; refusing to overwrite it")`) still holds. The grep for
`already exists` in `tests` shows no other exact pin (the others use `contains("already exists")`).

T4. None of these needs to change, which the grep shows:
- No test pins `cannot read --in`, `--in <path>: the input is not UTF-8 text`, or an `I/O error` from `--secret-file`.
- `cli_non_utf8_input.rs` has no row for `repair --in` or `--secret-file`.
- No test asserts an exact or empty stderr after a `--json-out`/`--out` write over an existing file. The candidates
  were read: `cli_seedqr_json_out_replace.rs` asserts the exit code, the file and the last line only on failures;
  `cli_seedqr_json_out_mode.rs` 236 is the `/dev/null` failure; `cli_cc1205_outputs_restore.rs` 320 compares two
  stdout runs.
- No test pins a combine passphrase outside ASCII.

  The build runs the full suite. Any further test that fails only because of the new `mnemonic: replaced` line, or
  D7's line, is a missed pin: the builder lists it in its report, and the fix is that line added to the expectation.

### New tests (`tests/cli_stdio_contract.rs`; one test per row, named for its row: `stdio_r1` ... `stdio_r64`, `stdio_p0` ..., `stdio_r33b`, `stdio_r39b` ...)

- Each new test runs the row's command through `bash -c` in a tempdir, with the runner's fixtures (a shared
  `setup()`). It asserts the GREEN column exactly. For R1-R7 that means equality with the O row's output.
- The tests are `#[cfg(target_os = "linux")]`, except `stdio_r39b`, which is `#[cfg(unix)]` (not linux-only), so that
  the nightly macOS lane runs D5.3's descriptor case.
- P61 and R39e hold only for a non-root user (§5, "Where the rows run").
- Unit tests in `src/stdio_alias.rs`:
  - `shell_word` on `a.txt`, `o ld.txt`, `-o.txt`, `-o ld.txt` (giving `'./-o ld.txt'`, the case that tells rule 3
    from rule 5), `o\tld.txt`, `it's.txt`, `a\\b` and a non-UTF-8 path (this one `#[cfg(unix)]`, as it needs
    `OsStrExt::from_bytes`), each giving D4's form;
  - `replace_notice` printing nothing when `existed` is false.

## 7. Manual lockstep (`docs/manual/`; every old text matches once unless a count is given, checked with `grep -c -F`; wrapped quotes as in §3.3)

M1. `src/40-cli-reference/41-mnemonic.md` 1605 (export-wallet):
- old: "| `--output <OUTPUT>` | output path (`-` = stdout, default). The path must be NEW: a path that already exists (a
  file, the file that supplied `--from-import-json -` on stdin, a link, `/dev/null`) is refused with exit 32
  (`--output <PATH>: already exists;"
- new: "| `--out <FILE>` | output path (`-` = stdout, default; renamed from `--output`, which is now refused, exit 64).
  The path must be NEW: a path that already exists (a file, the file that supplied `--from-import-json -` on stdin, a
  link, `/dev/null`) is refused with exit 32 (`the --out file already exists;"

M2. 41-mnemonic.md 1861 (restore):
- old: "| `--output <OUTPUT>` | write the stdout content to a NEW `<FILE>`"
- new: "| `--out <FILE>` | (renamed from `--output`, which is now refused, exit 64) write the stdout content to a NEW
  `<FILE>`"

In the same line:
- old: "the file that supplied the seed on stdin, a link, `/dev/null`) is refused with exit 32 (`--output <PATH>: already
  exists;"
- new: "the file that supplied the seed on stdin, a link, `/dev/null`) is refused with exit 32 (`the --out file already
  exists;"

M2b. 41-mnemonic.md 2790 (seed-xor split) and 2949 (slip39 split), each (count 2 -> 2):
- old: "an existing path is refused (exit 32, `--json-out <PATH>: already exists; refusing"
- new: "an existing path is refused (exit 32, `the --json-out file already exists; refusing"

M3. 41-mnemonic.md 1703:
- old: "An `--output` file that does not end in"
- new: "An `--out` file that does not end in"

M4. 41-mnemonic.md 2125:
- old: "| stdout / `--output` |"
- new: "| stdout / `--out` |"

M5. 41-mnemonic.md 496 (bundle; bundle has no such flag, the text is stale): unchanged. FOLLOWUPS
`tk-manual-bundle-output-stale`.

M6. The `--json-out` rows each gain one sentence at the end. The old texts here match once each:
- 2648 (electrum-decrypt):
  - old: "no password echo) instead of plain text on stdout. On Unix the file is written owner-only (mode 0600), an
    existing file's mode included. |"
  - new: "no password echo) instead of plain text on stdout. On Unix the file is written owner-only (mode 0600), an
    existing file's mode included. Replacing an existing file prints `mnemonic: replaced <PATH>` (the path as a shell
    word) on stderr. A PATH that is the `--decrypt-password-file` file (the same path, a symlink or a hard link) is
    refused with exit 8 before anything is read or written (on Windows: the same path or a symlink). |"
- 2704 (final-word):
  - old: "in addition to the plain candidate list on stdout. On Unix the file is written owner-only (mode 0600), an
    existing file's mode included. |"
  - new: "in addition to the plain candidate list on stdout. On Unix the file is written owner-only (mode 0600), an
    existing file's mode included. Replacing an existing file prints `mnemonic: replaced <PATH>` (the path as a shell word) on stderr. |"
- 2800 (seed-xor combine):
  - old: "| `--json-out <PATH>` | side-effect: write versioned JSON envelope. On Unix the file is written owner-only (mode
    0600), an existing file's mode included. |"
  - new: "| `--json-out <PATH>` | side-effect: write versioned JSON envelope. On Unix the file is written owner-only (mode
    0600), an existing file's mode included. Replacing an existing file prints `mnemonic: replaced <PATH>` (the path as a shell word) on stderr. |"
- 2961 (slip39 combine):
  - old: "(in addition to plain-stdout secret). On Unix the file is written owner-only (mode 0600), an existing file's
    mode included. |"
  - new: "(in addition to plain-stdout secret). On Unix the file is written owner-only (mode 0600), an existing file's
    mode included. Replacing an existing file prints `mnemonic: replaced <PATH>` (the path as a shell word) on stderr. |"
- 3214:
  - old: "writes its file owner-only (mode 0600), an existing file's mode included."
  - new: "writes its file owner-only (mode 0600), an existing file's mode included, and prints `mnemonic: replaced
    <PATH>` (the path as a shell word) when it replaces one."
- 3513 and 3521 (seedqr decode and encode). "If the write fails, an existing file keeps its contents (its mode may
  already be 0600) and no new file is made." matches twice. Both occurrences become "If the write fails, an existing
  file keeps its contents (its mode may already be 0600) and no new file is made; replacing an existing file prints
  `mnemonic: replaced <PATH>` (the path as a shell word) on stderr." (count 2 -> 2).

M7. 41-mnemonic.md 4380 (repair `--out`):
- old: "FILE may be neither stdout nor the `--in` file"
- new: "replacing an existing FILE prints `mnemonic: replaced <FILE>` (the path as a shell word) on stderr (with `--ms1`; under `--mt1` the write is
  mt's); FILE may be neither stdout nor the `--in` file"

M8. 41-mnemonic.md 4379 (repair `--in`):
- old: "A file that cannot be read is `32`."
- new: "A file that cannot be read is `32` (`repair: cannot read the --in file: <reason>`); one that is not UTF-8 is
  `2` (`repair: the --in file is not UTF-8 text`). One leading byte order mark is dropped, except under `--mt1` with
  no positional."

M9. 41-mnemonic.md 3700 (nostr) and 3888 (silent-payment), each:
- old: "(avoids argv exposure). `-` reads stdin; a file named `-` is `./-`. |" (this matches twice)
- new: "(avoids argv exposure). `-` reads stdin; a file named `-` is `./-`. A file that cannot be read is `32`
  (`<verb>: cannot read the --secret-file file: <reason>`), one that is not UTF-8 `2`. |"

Here `<verb>` is written out: `nostr` on 3700 and `silent-payment` on 3888.

M10. 41-mnemonic.md 2957 (slip39 combine):
- old: "| SLIP-39 passphrase used at split time; `-` reads stdin, `@env:VAR` the environment |"
- new: "| SLIP-39 passphrase used at split time; `-` reads stdin, `@env:VAR` the environment. One with a character
  outside printable ASCII (32-126), which SLIP-39 does not allow, is used as given, with a warning on stderr after a
  successful combine |"

M11. 41-mnemonic.md 6452:
- old: "input is not UTF-8 text` on stderr. Any other read failure (a missing"
- new: "input is not UTF-8 text` on stderr (`repair --in` and `--secret-file` say `the --in file is not UTF-8 text` and
  `the --secret-file file is not UTF-8 text`). Any other read failure (a missing"

M12. `src/30-workflows/37-wallet-export.md`: each of the 6 `--output` at lines 115, 127, 211, 229, 375 and 408 becomes
`--out`; nothing else on those lines changes. `transcripts/37-wallet-export-sparrow.cmd` 17 and
`transcripts/37-wallet-export-coldcard-multisig.cmd` 17: `--output` becomes `--out`.

M13. `src/60-appendices/6A-exit-codes.md`, J12:
- old: "- **The code does not depend on whether stdout is a terminal.**"
- new: "- **A prompt with no terminal is 32.** A verb that would ask at a prompt and has no terminal stops at once with
  `32`, a missing device, and names the forms that replace the prompt: `<tool>: <prompt> needs a terminal; give
  --<x>-file FILE or --<x>-stdin.` It never waits.
- **The code does not depend on whether stdout is a terminal.**"

M14. Stale `--output` in the technical manual and in source comments (lines at 883b4376; grep `git grep -n -e
'--output'` outside `tests/`, `design/`, `CHANGELOG.md` and the pandoc `--output $@` of the Makefiles and
`filter-smoke.sh`, which are not tk's flag). Each `--output` on these lines becomes `--out`; nothing else on them
changes:
- `docs/technical-manual/src/50-rust-api/54-mnemonic-toolkit-api.md` 435 (3 occurrences: "file extension hint for
  `--output`", "The `--output <path>` flag", "enforced against the `--output` path"; the review counted 2);
- `docs/technical-manual/src/60-back-matter/61-glossary.md` 421 (1);
- source comments: `cmd/restore.rs` 675, 1106, 1199 and 5800; `main.rs` 21; `output_file.rs` 1 (the module doc) and 17 (the doc comment "Refuses (exit 32) if `output` already exists, naming it."; "naming it" becomes "naming the flag");
  `wallet_export/mod.rs` 406 and 408.

The code sites at `restore.rs` 680, `export_wallet.rs` 905 and 1255, `coldcard_edge.rs` 421 and the four unit tests of
`output_file.rs` are D6.2 and T3. `docs/manual-gui` (many `--output` lines, the schema inventory and the two `.gui`
transcripts) moves with the paired GUI PR (D6.3); `CLI-Consistency-2026-11-25.md` and the other dated records keep
their text.

The GUI manual (`docs/manual-gui`: `tests/expected_gui_schema_inventory.json` 2019 and 2689,
`transcripts/gui/mnemonic-restore.gui`, `transcripts/gui/mnemonic-export-wallet.gui`) is not edited here (D6.3).

## 8. Records

WORDING_REVIEW, to log (all tk):
- W1: D2's verdicts:
  - `repair: cannot read the --in file: <os error>`;
  - `repair: the --in file is not UTF-8 text`;
  - `<verb>: cannot read the --secret-file file: <os error>` and `<verb>: the --secret-file file is not UTF-8 text`
    (the "the --secret-file file" doubling follows §6j J9's `the --keys file` form).
- W2: D3/D4's `mnemonic: replaced <name>`, the placeholder `the --json-out file` / `the --out file`, and the dense
  form `the --out value (argument N, L characters)`.
- W3: D3.2's placement. The line comes right after the write, which may precede some advisories, while §6j
  J8 says "before the verb's own success lines" (mt's W5 made the same choice); the me spec records it by delta S6.
- W4: D5's refusal text, me's same-file text with `mnemonic` and the two flags.
- W5: D7's warning text and its placement (only after a successful combine, before any other line of the success path).
- W6: the D6 help placeholder `<FILE>`, and the manual's "renamed from `--output`, which is now refused, exit 64".
- W7: the §7 manual texts M1-M14 and the §3.4 CHANGELOG item.
- W8: D4.2's no-clobber refusal, `the <flag> file already exists; refusing to overwrite it (name a new file, or remove
  the old one first)` (names the flag, never the path, §6j J9).

FOLLOWUPS lines, for direct push to tk `design/FOLLOWUPS.md` after merge (none in this PR):
- `- [tk-stdio-bom-repair] status=closed@<GREEN sha> grade=M kind=input owner=none filed=2026-12-10 src=design/FIX_stdio_contract.md repo=tk :: repair -, --ms1 -, --in F and --in - refused an ms1 or set aside an mt1 string led by a UTF-8 byte order mark; one leading mark is dropped (§6j J4) (2026-12-10: fixed).`
- `- [tk-stdio-j9-repair-nostr] status=closed@<GREEN sha> grade=M kind=ux owner=none filed=2026-12-10 src=design/FIX_stdio_contract.md repo=tk :: repair --in printed the path, and nostr/silent-payment --secret-file named no file (I/O error); they now say the --in file / the --secret-file file (§6j J9) (2026-12-10: fixed).`
- `- [tk-stdio-replace-notice] status=closed@<GREEN sha> grade=M kind=ux owner=none filed=2026-12-10 src=design/FIX_stdio_contract.md repo=tk :: the seven --json-out / repair --out writers replaced a file silently; they print mnemonic: replaced <path> (§6j J8) (2026-12-10: fixed).`
- `- [tk-electrum-decrypt-json-out-is-input] status=closed@<GREEN sha> grade=M kind=input owner=none filed=2026-12-10 src=design/FIX_stdio_contract.md repo=tk :: electrum-decrypt --json-out F with --decrypt-password-file F (or a link to it) replaced the password file with the envelope; refused with exit 8 (§6j J8) (2026-12-10: fixed).`
- `- [tk-out-rename] status=closed@<GREEN sha> grade=M kind=ux owner=none filed=2026-12-10 src=design/FIX_stdio_contract.md repo=tk :: restore and export-wallet --output is --out, no alias (Brian Q1) (2026-12-10: fixed).`
- `- [tk-slip39-combine-passphrase-ascii-warn] status=closed@<GREEN sha> grade=M kind=input owner=none filed=2026-12-10 src=design/FIX_stdio_contract.md repo=tk :: slip39 combine used a passphrase outside printable ASCII silently; it is used as given with a warning (Brian 2026-12-08) (2026-12-10: fixed).`
- `- [tk-out-rename-gui] status=open grade=M kind=ux owner=none filed=2026-12-10 src=design/FIX_stdio_contract.md#d6 repo=gui :: mnemonic-gui passes --output to restore and export-wallet (schema/mnemonic.rs 810, 1876 at gui c7943f1; saved forms keyed --output in persistence.rs); its tk pin bump past FIX_stdio_contract renames them to --out with a saved-form migration, and tk docs/manual-gui (schema inventory 2019, 2689; restore and export-wallet .gui transcripts) move in the paired PR; the tk release that carries the rename ships only with or after the paired GUI release (D6.3).`
- `- [tk-out-rename-release-order] status=open grade=M kind=ux owner=none filed=2026-12-10 src=agent-reports/review-fixdoc-tk-stdio-1210.md#m-5 repo=gui :: the shipped GUI runs the newest mnemonic on PATH (cli_version refuses only older), so a tk release with --out before the GUI's paired release makes restore/export-wallet with a chosen file exit 64; ship them together; GUI lines are 810/1876 at c7943f1.`
- `- [tk-stdio-j9-sweep] status=open grade=M kind=ux owner=none filed=2026-12-10 src=design/FIX_stdio_contract.md repo=tk :: §6j J9 is still unmet outside repair --in and --secret-file: verify-bundle --bundle-json, electrum-decrypt --decrypt-password-file (cannot read <path>), verify-message --message-file, import-wallet --bsms-round1 (I/O error), the json-out write failures ({path:?}), output_file::write_new_file's other failure text (<flag> <path>: <os error>) and the coldcard-edge name warning print the path.`
- `- [tk-repair-in-read-unzeroized] status=open grade=M kind=secret owner=none filed=2026-12-10 src=design/FIX_stdio_contract.md repo=tk :: repair's read_in returns a plain String of the --in file, which may hold an ms1 card; it is dropped without zeroizing.`
- `- [tk-manual-bundle-output-stale] status=open grade=N kind=docs owner=none filed=2026-12-10 src=design/FIX_stdio_contract.md repo=tk :: 41-mnemonic.md 496 (bundle exit status) names an --output file; bundle has no such flag.`
- `- [me-6j-j8-noclobber-exception] status=open grade=M kind=docs owner=none filed=2026-12-10 src=design/FIX_stdio_contract.md#d4 repo=me :: §6j J8 lists only ms hashlock --random and mt repair as exceptions; tk's no-clobber writers (restore/export-wallet --out, split --json-out; codex-tk-overwrite) are a third; delta S5 lands it in a me spec-copy PR.`

SECRET lines:
- `SECRET id=tk-secret-file-unzeroized grade=M repo=tk at=crates/mnemonic-toolkit/src/cmd/nostr.rs:220@883b4376 :: nostr and silent-payment (silent_payment.rs:253) read --secret-file with read_to_string into a plain String that is trimmed and dropped unzeroized; fixed here by D2.2 (Zeroizing read, in-place UTF-8 check).`
- `SECRET id=tk-repair-in-read-unzeroized grade=M repo=tk at=crates/mnemonic-toolkit/src/cmd/repair.rs:258@883b4376 :: read_in returns the --in file (possibly an ms1 card) as a plain String; not fixed here (FOLLOWUPS tk-repair-in-read-unzeroized); D1's strip adds no copy.`
- `SECRET id=tk-write-new-file-echoes-dense grade=M repo=tk at=crates/mnemonic-toolkit/src/output_file.rs:26@883b4376 :: write_new_file's "already exists" refusal printed the --output/--json-out value whole on stderr, so a dense value (an ms1 typed as the file name) was echoed; closed here by D4.2 (the text names the flag, never the path).`

Review round 1 (review-fixdoc-tk-stdio-1210.md) proposed FOLLOWUPS lines `tk-fixdoc-stdio-p60-refusal-pass`,
`tk-fixdoc-stdio-d5-before-read-row`, `tk-write-new-file-j9-dense`, `tk-out-rename-techmanual-comments`,
`tk-out-rename-clap-texts`, `me-6j-j8-replace-after-success`, `tk-fixdoc-stdio-noclobber-rows`,
`tk-fixdoc-stdio-d42-third-exception`, `tk-fixdoc-stdio-w5-first-line`, `tk-fixdoc-stdio-m6-path-form`,
`tk-fixdoc-stdio-unit-cfg-unix`, `tk-fixdoc-stdio-j12-line`. All are closed by the fold of this document (rows R60,
R39e, R62, R63, R64; D4.2; M14; S6; the N fixes), so none is filed. `tk-out-rename-release-order` stays open (above).

There is no other change to secret handling:
- D1 strips in place, on the buffer already read.
- No new discard of terminal input is made (brief ruling 3).
- D4 prints a typed path only on a success line (§6j J9), and a dense value by position.
- D7 prints no passphrase character.

## 9. Gate

The repo's full gate on the GREEN head is coordinator `scripts/build-gate.sh` for `[mnemonic-toolkit]`, run under the
brief's cargo env (`cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
`cargo nextest run --locked`, and the section's extras, the manual and examples jobs included). A
`gate-receipt.sh check` exit 0 on that head also counts.

Then re-run the 79 rows on the GREEN binary:

`ROWTMP=/scratch/cache/tmp/<your dir>/rows bash design/FIX_stdio_contract.run-rows.sh design/FIX_stdio_contract.rows.tsv "$PWD/target/debug" <OUT>`

Each row must give its GREEN column:
- R1-R7 must equal O1-O7 byte for byte in stdout and stderr;
- every P row is unchanged except P36, whose count becomes `1` (P61 is unchanged and runs as a non-root user).

What this gate does not cover:
- macOS and Windows;
- a terminal on stdin;
- mnemonic-gui (D6.3).

## Appendix: RED run at 883b4376 (verbatim runner output; each stream capped at 12 lines)

```
### P0
$ mnemonic inspect - < ms1.txt
exit=0
--- stdout
kind: ms1
tag: entr
payload_kind: Entr
byte_length: 16
bit_strength: 128
entropy_hex: <suppressed; pass --reveal-secret to print>
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
### R1
$ mnemonic repair - < bom.txt
exit=2
--- stdout
--- stderr
error: line 1 of stdin (51 characters) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1); the value is not shown
### O1
$ mnemonic repair - < ms1.txt
exit=0
--- stdout
ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
### R2
$ mnemonic repair --ms1 - < bom.txt
exit=2
--- stdout
--- stderr
error: repair: ms1 string 1 has a character outside ASCII at position 1; a card string is ASCII only, so it is refused before decoding (re-type that character)
### O2
$ mnemonic repair --ms1 - < ms1.txt
exit=0
--- stdout
ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
### R3
$ mnemonic repair --in bom.txt
exit=2
--- stdout
--- stderr
error: line 1 of --in (51 characters) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1); the value is not shown
### O3
$ mnemonic repair --in ms1.txt
exit=0
--- stdout
ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
### R4
$ mnemonic repair --in - < bom.txt
exit=2
--- stdout
--- stderr
error: line 1 of stdin (51 characters) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1); the value is not shown
### O4
$ mnemonic repair --in - < ms1.txt
exit=0
--- stdout
ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
### R5
$ mnemonic repair --ms1 --in bom.txt
exit=2
--- stdout
--- stderr
error: repair: ms1 string 1 has a character outside ASCII at position 1; a card string is ASCII only, so it is refused before decoding (re-type that character)
### O5
$ mnemonic repair --ms1 --in ms1.txt
exit=0
--- stdout
ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
### R6
$ umask 077; mnemonic repair - < bomv0.txt > o.txt; echo "rc=$?"; cat o.txt
exit=0
--- stdout
rc=0
mt1p9h8jqq9qqqqgqqqqqqqyqherdfykhhpey6z2cvafak8804qd7g0dl6v8ex9wr2cvky023skwkeud2229sax
mt1p9h8jqq9qqphgdqqqqqqqq0mllllupyqj6vqqqqqqqqzcqpfsw7ph2rt5w54kt768636cls8zxg0najlzunp
mt1p9h8jqq9qqzj8yqpnzw4vl2rwffqyqqqqqkqq282yyhc2vavd20hvk94pz39hts3u5s9a0qd8pwskxfl7ju5
mt1p9h8jqq9qqrqfrnq3qzyp77h37cnxzvwutegzmzy5zrrrfvrpykdfsckvk03dcq6rcjtvlsfcglv7zx43yaz
mt1p9h8jqq9qqylgpzqmhcwhuupdvnrc82rncvzzdahpgjsdwgu52jd7vmxsve9x3w5ujeqyssuvddxvwqze4ve
mt1p9h8jqq9qq9qdcc7h75twfxyf340c4sgqzhfdq6xtgt7zhxngpwa049l0z59l6jqcqqqqqq5k5y2ye5nv8yf
--- stderr
mnemonic repair: no correction applied — 6 chunks, set 0x2dcf2, transaction re-derives its id.
  A string mt could not read was set aside (below); the set is complete without it.

UNREADABLE STRING. string 1 of the input could not be read:
  character '\u{feff}' at data-part offset 8 is not in the bech32 alphabet
  This set is complete WITHOUT it, so nothing here is missing. mt
  cannot tell you which chunk that string was, or whether it belongs
  to this set at all — it could not read it. Do not discard the plate
  on this message alone: check whether it is from another engraving
  first, and if it is one of THESE, re-cut it from the string mt
  printed for its chunk.

### O6
$ umask 077; mnemonic repair - < v0.txt > o.txt; echo "rc=$?"; cat o.txt
exit=0
--- stdout
rc=0
mt1p9h8jqq9qqqqgqqqqqqqyqherdfykhhpey6z2cvafak8804qd7g0dl6v8ex9wr2cvky023skwkeud2229sax
mt1p9h8jqq9qqphgdqqqqqqqq0mllllupyqj6vqqqqqqqqzcqpfsw7ph2rt5w54kt768636cls8zxg0najlzunp
mt1p9h8jqq9qqzj8yqpnzw4vl2rwffqyqqqqqkqq282yyhc2vavd20hvk94pz39hts3u5s9a0qd8pwskxfl7ju5
mt1p9h8jqq9qqrqfrnq3qzyp77h37cnxzvwutegzmzy5zrrrfvrpykdfsckvk03dcq6rcjtvlsfcglv7zx43yaz
mt1p9h8jqq9qqylgpzqmhcwhuupdvnrc82rncvzzdahpgjsdwgu52jd7vmxsve9x3w5ujeqyssuvddxvwqze4ve
mt1p9h8jqq9qq9qdcc7h75twfxyf340c4sgqzhfdq6xtgt7zhxngpwa049l0z59l6jqcqqqqqq5k5y2ye5nv8yf
--- stderr
mnemonic repair: no correction applied — 6 chunks, set 0x2dcf2, transaction re-derives its id.

WARNING: the strings just left this terminal — and they are BEARER, exactly like the plate.

  stdout is not a terminal, so the strings went somewhere that keeps
  them — a file, a pipe, or another program. mt did not choose that
  file's mode; `--out <FILE>` is the channel where it does. Wherever
  that is, anyone who reads it can broadcast this transaction: it is
  the engraving, in a form that copies itself.
  
  If it landed in a FILE, keep it with the damaged plates: it is the
  record of what mt corrected. Destroy it only once the plates are
### R7
$ { printf '\357\273\277'; sed 1d v0.txt; } > b26.txt; umask 077; mnemonic repair "$(sed -n 1p v0.txt)" - < b26.txt > o.txt 2> e.txt; echo "rc=$?"; cat o.txt; grep -v '^ ' e.txt
exit=0
--- stdout
rc=0
mt1p9h8jqq9qqqqgqqqqqqqyqherdfykhhpey6z2cvafak8804qd7g0dl6v8ex9wr2cvky023skwkeud2229sax
mt1p9h8jqq9qqphgdqqqqqqqq0mllllupyqj6vqqqqqqqqzcqpfsw7ph2rt5w54kt768636cls8zxg0najlzunp
mt1p9h8jqq9qqzj8yqpnzw4vl2rwffqyqqqqqkqq282yyhc2vavd20hvk94pz39hts3u5s9a0qd8pwskxfl7ju5
mt1p9h8jqq9qqrqfrnq3qzyp77h37cnxzvwutegzmzy5zrrrfvrpykdfsckvk03dcq6rcjtvlsfcglv7zx43yaz
mt1p9h8jqq9qqylgpzqmhcwhuupdvnrc82rncvzzdahpgjsdwgu52jd7vmxsve9x3w5ujeqyssuvddxvwqze4ve
mt1p9h8jqq9qq9qdcc7h75twfxyf340c4sgqzhfdq6xtgt7zhxngpwa049l0z59l6jqcqqqqqq5k5y2ye5nv8yf
warning: argument 2 (87 characters) looks like a bearer string (a signed transaction, a PSBT or an mt1 string); it is now in your shell history. It was taken as mt1 input.

mnemonic repair: no correction applied — 6 chunks, set 0x2dcf2, transaction re-derives its id.

UNREADABLE STRING. string 2 of the input could not be read:
--- stderr
### O7
$ sed 1d v0.txt > b26.txt; umask 077; mnemonic repair "$(sed -n 1p v0.txt)" - < b26.txt > o.txt 2> e.txt; echo "rc=$?"; cat o.txt; grep -v '^ ' e.txt
exit=0
--- stdout
rc=0
mt1p9h8jqq9qqqqgqqqqqqqyqherdfykhhpey6z2cvafak8804qd7g0dl6v8ex9wr2cvky023skwkeud2229sax
mt1p9h8jqq9qqphgdqqqqqqqq0mllllupyqj6vqqqqqqqqzcqpfsw7ph2rt5w54kt768636cls8zxg0najlzunp
mt1p9h8jqq9qqzj8yqpnzw4vl2rwffqyqqqqqkqq282yyhc2vavd20hvk94pz39hts3u5s9a0qd8pwskxfl7ju5
mt1p9h8jqq9qqrqfrnq3qzyp77h37cnxzvwutegzmzy5zrrrfvrpykdfsckvk03dcq6rcjtvlsfcglv7zx43yaz
mt1p9h8jqq9qqylgpzqmhcwhuupdvnrc82rncvzzdahpgjsdwgu52jd7vmxsve9x3w5ujeqyssuvddxvwqze4ve
mt1p9h8jqq9qq9qdcc7h75twfxyf340c4sgqzhfdq6xtgt7zhxngpwa049l0z59l6jqcqqqqqq5k5y2ye5nv8yf
warning: argument 2 (87 characters) looks like a bearer string (a signed transaction, a PSBT or an mt1 string); it is now in your shell history. It was taken as mt1 input.

mnemonic repair: no correction applied — 6 chunks, set 0x2dcf2, transaction re-derives its id.

WARNING: the strings just left this terminal — and they are BEARER, exactly like the plate.
--- stderr
### R8
$ mnemonic repair - < bom2.txt
exit=2
--- stdout
--- stderr
error: line 1 of stdin (52 characters) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1); the value is not shown
### P9
$ mnemonic repair - < bomline2.txt
exit=2
--- stdout
--- stderr
error: line 2 of stdin (51 characters) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1); the value is not shown
### P10
$ umask 077; mnemonic repair --mt1 - < bomv0.txt > o.txt; echo "rc=$?"; grep -c '' o.txt
exit=0
--- stdout
rc=0
6
--- stderr
mnemonic repair: no correction applied — 6 chunks, set 0x2dcf2, transaction re-derives its id.
  A string mt could not read was set aside (below); the set is complete without it.

UNREADABLE STRING. string 1 of the input could not be read:
  character '\u{feff}' at data-part offset 8 is not in the bech32 alphabet
  This set is complete WITHOUT it, so nothing here is missing. mt
  cannot tell you which chunk that string was, or whether it belongs
  to this set at all — it could not read it. Do not discard the plate
  on this message alone: check whether it is from another engraving
  first, and if it is one of THESE, re-cut it from the string mt
  printed for its chunk.

### R11
$ mnemonic repair --in /nonexistent/abc.txt
exit=32
--- stdout
--- stderr
error: repair: cannot read --in /nonexistent/abc.txt: No such file or directory (os error 2)
### R12
$ mnemonic repair --in dd
exit=32
--- stdout
--- stderr
error: repair: cannot read --in dd: Is a directory (os error 21)
### R13
$ mnemonic repair --in bad.txt
exit=2
--- stdout
--- stderr
error: repair: --in bad.txt: the input is not UTF-8 text
### R14
$ mnemonic repair --ms1 --in /nonexistent/abc.txt
exit=32
--- stdout
--- stderr
error: repair: cannot read --in /nonexistent/abc.txt: No such file or directory (os error 2)
### R15
$ mnemonic nostr --network signet --secret-file /nonexistent/s.txt
exit=32
--- stdout
--- stderr
error: I/O error: No such file or directory (os error 2)
### R16
$ mnemonic nostr --network signet --secret-file bad.txt
exit=2
--- stdout
--- stderr
error: the input is not UTF-8 text
### R17
$ mnemonic nostr --network signet --secret-file dd
exit=32
--- stdout
--- stderr
error: I/O error: Is a directory (os error 21)
### R18
$ mnemonic silent-payment --network signet --secret-file /nonexistent/s.txt
exit=32
--- stdout
--- stderr
error: I/O error: No such file or directory (os error 2)
### R19
$ mnemonic silent-payment --network signet --secret-file bad.txt
exit=2
--- stdout
--- stderr
error: the input is not UTF-8 text
### P20
$ printf '%s\n' 67dea2ed018072d675f5415ecfaed7d2597555e202d85b3d65ea4e58d2d92ffa > sk.txt; mnemonic nostr --network signet --secret-file sk.txt
exit=0
--- stdout
nostr key (secret)
  x-only:      7e7e9c42a91bfef19fa929e5fda1b72e0ebc1a4c1141673e2794234d86addf4e
  script-type: p2tr
  descriptor:  tr(7e7e9c42a91bfef19fa929e5fda1b72e0ebc1a4c1141673e2794234d86addf4e)#548pk2gr
  address:     tb1pvvymzaajnverlq90cqupmtwep2txzarvvwqfs4p8jfvkepqaws5s0mcp46
  wif:         cR4cNh2syzx3XJsY1hzD3J3X4MMsRjgkmuDRWWdqdmK9Kg1Swr61
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
warning: this run is on signet, a test network, because --network says so; this key names no network. A wallet holding real bitcoin is read with --network mainnet.
### R21
$ mnemonic final-word --from phrase=- --json-out old.txt < p11.txt > /dev/null 2> e.txt; echo "rc=$?"; grep -c '^mnemonic: replaced old.txt$' e.txt; ls -l old.txt | cut -c1-10
exit=0
--- stdout
rc=0
0
-rw-------
--- stderr
### R22
$ mnemonic seedqr encode --from phrase=- --json-out old.txt < phrase.txt 2> e.txt; echo "rc=$?"; grep -c '^mnemonic: replaced old.txt$' e.txt
exit=1
--- stdout
rc=0
0
--- stderr
### R23
$ mnemonic seedqr decode --from seedqr=- --json-out old.txt < qr.txt 2> e.txt; echo "rc=$?"; grep -c '^mnemonic: replaced old.txt$' e.txt
exit=1
--- stdout
rc=0
0
--- stderr
### R24
$ mnemonic seed-xor combine --share phrase=@env:X1 --share phrase=@env:X2 --shares 2 --json-out old.txt 2> e.txt; echo "rc=$?"; grep -c '^mnemonic: replaced old.txt$' e.txt
exit=1
--- stdout
abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about
rc=0
0
--- stderr
### R25
$ P1=TREZOR mnemonic slip39 combine --share @env:S1 --passphrase @env:P1 --json-out old.txt 2> e.txt; echo "rc=$?"; grep -c '^mnemonic: replaced old.txt$' e.txt
exit=1
--- stdout
bb54aac4b89dc868ba37d9cc21b2cece
rc=0
0
--- stderr
### R26
$ mnemonic electrum-decrypt --ciphertext "$CT" --decrypt-password-file pw.txt --json-out old.txt 2> e.txt; echo "rc=$?"; grep -c '^mnemonic: replaced old.txt$' e.txt
exit=1
--- stdout
rc=0
0
--- stderr
### R27
$ mnemonic repair --ms1 - --out old.txt < ms1.txt 2> e.txt; echo "rc=$?"; grep -c '^mnemonic: replaced old.txt$' e.txt; cat old.txt
exit=0
--- stdout
ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
rc=0
0
ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
--- stderr
### R27d
$ printf 'old\n' > "$MS1"; mnemonic repair --ms1 - --out "$MS1" < ms1.txt 2> e.txt; echo "rc=$?"; grep -c -F "$MS1" e.txt; grep '^mnemonic: replaced' e.txt
exit=1
--- stdout
ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
rc=0
0
--- stderr
### P28
$ mnemonic final-word --from phrase=- --json-out new.json < p11.txt > /dev/null 2> e.txt; echo "rc=$?"; grep -c 'replaced' e.txt; ls new.json
exit=0
--- stdout
rc=0
0
new.json
--- stderr
### P29
$ printf 'old\n' > f.txt; mnemonic final-word --from phrase=- --json-out /dev/stdout < p11.txt > f.txt 2> e.txt; echo "rc=$?"; grep -c 'replaced' e.txt; grep -c '' f.txt
exit=0
--- stdout
rc=0
0
129
--- stderr
### P30
$ mnemonic final-word --from phrase=- --json-out dd < p11.txt > /dev/null
exit=32
--- stdout
--- stderr
error: --json-out write dd: Is a directory (os error 21)
### R31
$ ln -s old.txt l.txt; mnemonic final-word --from phrase=- --json-out l.txt < p11.txt > /dev/null 2> e.txt; echo "rc=$?"; grep '^mnemonic: replaced' e.txt; test -L l.txt && echo link
exit=0
--- stdout
rc=0
link
--- stderr
### R32
$ printf 'old\n' > 'o ld.txt'; mnemonic final-word --from phrase=- --json-out 'o ld.txt' < p11.txt > /dev/null 2> e.txt; echo "rc=$?"; grep '^mnemonic: replaced' e.txt
exit=1
--- stdout
rc=0
--- stderr
### R33
$ printf 'old\n' > ./-o.txt; mnemonic final-word --from phrase=- --json-out=-o.txt < p11.txt > /dev/null 2> e.txt; echo "rc=$?"; grep '^mnemonic: replaced' e.txt
exit=1
--- stdout
rc=0
--- stderr
### R33b
$ printf 'old\n' > './-o ld.txt'; mnemonic final-word --from phrase=- --json-out='-o ld.txt' < p11.txt > /dev/null 2> e.txt; echo "rc=$?"; grep -c '' e.txt; grep '^mnemonic: replaced' e.txt
exit=1
--- stdout
rc=0
2
--- stderr
### R34
$ printf 'old\n' > "$(printf 'o\tld.txt')"; mnemonic final-word --from phrase=- --json-out "$(printf 'o\tld.txt')" < p11.txt > /dev/null 2> e.txt; echo "rc=$?"; grep '^mnemonic: replaced' e.txt
exit=1
--- stdout
rc=0
--- stderr
### R35
$ printf 'old\n' > 'it'\''s.txt'; mnemonic final-word --from phrase=- --json-out "it's.txt" < p11.txt > /dev/null 2> e.txt; echo "rc=$?"; grep '^mnemonic: replaced' e.txt
exit=1
--- stdout
rc=0
--- stderr
### P36
$ P1=TREZOR mnemonic slip39 combine --share - --passphrase @env:P1 --json-out s.txt < s.txt 2> e.txt; echo "rc=$?"; grep -c '^mnemonic: replaced s.txt$' e.txt
exit=1
--- stdout
bb54aac4b89dc868ba37d9cc21b2cece
rc=0
0
--- stderr
### R37
$ mnemonic electrum-decrypt --ciphertext "$CT" --decrypt-password-file pw.txt --json-out pw.txt; echo "rc=$?"; cat pw.txt
exit=0
--- stdout
rc=0
{
  "schema_version": "1",
  "operation": "electrum-decrypt",
  "plaintext": "hello world"
}--- stderr
### R38
$ ln -s pw.txt lp.txt; mnemonic electrum-decrypt --ciphertext "$CT" --decrypt-password-file lp.txt --json-out pw.txt; echo "rc=$?"; cat pw.txt
exit=0
--- stdout
rc=0
{
  "schema_version": "1",
  "operation": "electrum-decrypt",
  "plaintext": "hello world"
}--- stderr
### R39
$ ln pw.txt hp.txt; mnemonic electrum-decrypt --ciphertext "$CT" --decrypt-password-file hp.txt --json-out pw.txt; echo "rc=$?"; cat pw.txt
exit=0
--- stdout
rc=0
{
  "schema_version": "1",
  "operation": "electrum-decrypt",
  "plaintext": "hello world"
}--- stderr
### R39b
$ mnemonic electrum-decrypt --ciphertext "$CT" --decrypt-password-file /dev/fd/3 --json-out pw.txt 3< pw.txt; echo "rc=$?"; cat pw.txt
exit=0
--- stdout
rc=0
{
  "schema_version": "1",
  "operation": "electrum-decrypt",
  "plaintext": "hello world"
}--- stderr
### R39c
$ mnemonic electrum-decrypt --ciphertext "$CT" --decrypt-password-file /dev/stdin --json-out pw.txt < pw.txt; echo "rc=$?"; cat pw.txt
exit=0
--- stdout
rc=0
{
  "schema_version": "1",
  "operation": "electrum-decrypt",
  "plaintext": "hello world"
}--- stderr
### R39d
$ mnemonic electrum-decrypt --ciphertext "$CT" --decrypt-password-file /proc/self/fd/3 --json-out "$PWD/pw.txt" 3< pw.txt; echo "rc=$?"; cat pw.txt
exit=0
--- stdout
rc=0
{
  "schema_version": "1",
  "operation": "electrum-decrypt",
  "plaintext": "hello world"
}--- stderr
### R39e
$ chmod 000 pw.txt; mnemonic electrum-decrypt --ciphertext "$CT" --decrypt-password-file pw.txt --json-out pw.txt; echo "rc=$?"; chmod 600 pw.txt; cat pw.txt
exit=0
--- stdout
rc=32
test-password
--- stderr
error: --decrypt-password-file: cannot read pw.txt: Permission denied (os error 13)
### R40
$ mnemonic electrum-decrypt --ciphertext "$CT" --decrypt-password-file - --json-out pw.txt < pw.txt 2> e.txt; echo "rc=$?"; grep -c '^mnemonic: replaced pw.txt$' e.txt
exit=1
--- stdout
rc=0
0
--- stderr
### P41
$ mnemonic repair --ms1 --in ms1.txt --out ms1.txt
exit=8
--- stdout
--- stderr
error: repair: --out ms1.txt is the --in file, which the input is read from; the repaired strings may not overwrite it. Nothing was read and nothing was written.
### R42
$ mnemonic restore --from phrase=- --scheme bip84 --network signet --out r.txt < phrase.txt > o.txt; echo "rc=$?"; grep -c '' o.txt; grep -m1 'fingerprint' r.txt
exit=2
--- stdout
rc=64
0
--- stderr
error: unexpected argument '--out' found

  tip: a similar argument exists: '--output'

For more information, try '--help'.
grep: r.txt: No such file or directory
### R43
$ mnemonic restore --from phrase=- --scheme bip84 --network signet --output r.txt < phrase.txt
exit=0
--- stdout
--- stderr
UNVERIFIED: no --expect-fingerprint/--expect-xpub supplied; verify the master fingerprint above (73c5da0a) against your records before importing
note: stdout is watch-only — public keys only, cannot spend
### R44
$ mnemonic export-wallet --format sparrow --scheme bip84 --network signet --slot @0.xpub=tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M --slot @0.fingerprint=73c5da0a --out e.json; echo "rc=$?"; ls -l e.json | cut -c1-10
exit=0
--- stdout
rc=64
--- stderr
error: unexpected argument '--out' found

  tip: a similar argument exists: '--output'

For more information, try '--help'.
ls: cannot access 'e.json': No such file or directory
### R45
$ mnemonic export-wallet --format sparrow --scheme bip84 --network signet --slot @0.xpub=tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M --slot @0.fingerprint=73c5da0a --output e.json
exit=0
--- stdout
--- stderr
### R46
$ mnemonic restore --from phrase=- --scheme bip84 --network signet --out old.txt < phrase.txt; echo "rc=$?"; cat old.txt
exit=0
--- stdout
rc=64
old
--- stderr
error: unexpected argument '--out' found

  tip: a similar argument exists: '--output'

For more information, try '--help'.
### R47
$ mnemonic restore --from phrase=- --scheme bip84 --network signet --out - < phrase.txt > a.txt; echo "rc=$?"; mnemonic restore --from phrase=- --scheme bip84 --network signet < phrase.txt > b.txt; cmp a.txt b.txt && echo same
exit=1
--- stdout
rc=64
--- stderr
error: unexpected argument '--out' found

  tip: a similar argument exists: '--output'

For more information, try '--help'.
UNVERIFIED: no --expect-fingerprint/--expect-xpub supplied; verify the master fingerprint above (73c5da0a) against your records before importing
note: stdout is watch-only — public keys only, cannot spend
cmp: EOF on ‘a.txt’ which is empty
### R48
$ mnemonic restore --help | grep -e '--out' -e '--output'
exit=0
--- stdout
      --output <OUTPUT>
--- stderr
### R49
$ mnemonic export-wallet --help | grep -e '--out' -e '--output'
exit=0
--- stdout
      --output <OUTPUT>
--- stderr
### R50
$ P2='TRÉZOR' mnemonic slip39 combine --share @env:S1 --passphrase @env:P2
exit=0
--- stdout
48773706920cdb53302ecedecbafa676
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
note: verify the recovered wallet's expected derived address before trusting
### P51
$ P1=TREZOR mnemonic slip39 combine --share @env:S1 --passphrase @env:P1
exit=0
--- stdout
bb54aac4b89dc868ba37d9cc21b2cece
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
note: verify the recovered wallet's expected derived address before trusting
### R52
$ printf 'TRE\tZOR\n' | mnemonic slip39 combine --share @env:S1 --passphrase-stdin
exit=0
--- stdout
02cfcbdf9db13ea611610e2e73fe8472
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
note: verify the recovered wallet's expected derived address before trusting
### P53
$ printf 'TREZOR\n' | mnemonic slip39 combine --share @env:S1 --passphrase-stdin
exit=0
--- stdout
bb54aac4b89dc868ba37d9cc21b2cece
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
note: verify the recovered wallet's expected derived address before trusting
### P54
$ P4='T ~Z' mnemonic slip39 combine --share @env:S1 --passphrase @env:P4
exit=0
--- stdout
862b33cef1d4b88eb43a817052370725
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
note: verify the recovered wallet's expected derived address before trusting
### R55
$ P5=$'TR\x7fZOR' mnemonic slip39 combine --share @env:S1 --passphrase @env:P5
exit=0
--- stdout
299702ee1b7552ceb2d94f4acfbaa2fd
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
note: verify the recovered wallet's expected derived address before trusting
### P56
$ mnemonic slip39 combine --share @env:S1
exit=0
--- stdout
3972a9318cf16a33ee9b0564c5a0bd0b
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
note: verify the recovered wallet's expected derived address before trusting
### R57
$ P2='TRÉZOR' B='duckling enlarge academic academic agency result length solution fridge kidney coal piece deal husband erode duke ajar critical decision zoo' mnemonic slip39 combine --share @env:B --passphrase @env:P2
exit=2
--- stdout
--- stderr
error: slip39 combine: share at position 0: word at index 19 not in SLIP-39 wordlist
### R57b
$ P2='TRÉZOR' mnemonic slip39 split --from phrase=@env:PH --group-threshold 1 --group 2,2 --passphrase @env:P2 > o.txt 2>/dev/null; A1=$(sed -n 1p o.txt) P2='TRÉZOR' mnemonic slip39 combine --share @env:A1 --passphrase @env:P2; echo "rc=$?"
exit=0
--- stdout
rc=2
--- stderr
error: slip39 combine: insufficient shares for group 0: need 2, got 1
### P58
$ P2='TRÉZOR' mnemonic slip39 split --from phrase=@env:PH --group-threshold 1 --group 2,2 --passphrase @env:P2 > o.txt; echo "rc=$?"; grep -c '' o.txt
exit=0
--- stdout
rc=0
2
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
note: each share is secret material — distribute across separate locations; SLIP-39 shares have no authentication tag
### R59
$ mnemonic seed-xor split --from phrase=- --shares 2 --json-out old.txt < phrase.txt > /dev/null; echo "rc=$?"; cat old.txt
exit=0
--- stdout
rc=32
old
--- stderr
error: --json-out old.txt: already exists; refusing to overwrite it (name a new file, or remove the old one first)
### R60
$ mnemonic restore --from phrase=- --scheme bip84 --network signet --out old.txt < phrase.txt 2> e.txt > /dev/null; echo "rc=$?"; grep -c replaced e.txt; cat old.txt
exit=0
--- stdout
rc=64
0
old
--- stderr
### P61
$ mkdir ro; printf 'old\n' > ro/f.txt; chmod 555 ro; mnemonic final-word --from phrase=- --json-out ro/f.txt < p11.txt > out.txt 2> e.txt; echo "rc=$?"; grep -c 'replaced' e.txt; grep -c 'Permission denied' e.txt; cat ro/f.txt; chmod 755 ro
exit=0
--- stdout
rc=32
0
1
old
--- stderr
### R62
$ mnemonic export-wallet --format sparrow --scheme bip84 --network signet --slot @0.xpub=tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M --slot @0.fingerprint=73c5da0a --out old.txt; echo "rc=$?"; cat old.txt
exit=0
--- stdout
rc=64
old
--- stderr
error: unexpected argument '--out' found

  tip: a similar argument exists: '--output'

For more information, try '--help'.
### R63
$ mnemonic slip39 split --from phrase=@env:PH --group-threshold 1 --group 2,2 --json-out old.txt > /dev/null; echo "rc=$?"; cat old.txt
exit=0
--- stdout
rc=32
old
--- stderr
error: --json-out old.txt: already exists; refusing to overwrite it (name a new file, or remove the old one first)
### R64
$ mnemonic restore --from phrase=- --scheme bip84 --network signet --out < phrase.txt; echo "rc=$?"
exit=0
--- stdout
rc=64
--- stderr
error: unexpected argument '--out' found

  tip: a similar argument exists: '--output'

For more information, try '--help'.
```
