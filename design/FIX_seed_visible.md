# FIX_seed_visible: a seed typed at a terminal is shown (mnemonic-toolkit); passphrase reads unchanged

Small-fix track. Repo mnemonic-toolkit, branch `fix/seed-visible-tk-1209` from master `3484cc22` (`mnemonic`
0.111.0). Crate `mnemonic-toolkit`. No new flag, verb or exit code. This doc also carries the toolkit manual lockstep
for `ms` (`43-ms.md`), which lives in this repo.
Author: Claude Opus 5.5 (claude-opus-5-5), 2026-12-09.

Sources that bind:
- Brian 2026-12-09, verbatim: "A user must be able to see a seed they type anywhere and everywhere. Otherwise they will
  make a mistake." (coordinator `memory/seed-input-always-visible-1209.md`).
- Coordinator rulings on the recon's Q1-Q6 (same memory file): Q2 a pasted private key (xprv) counts as a seed; Q3 seed
  scrollback is accepted, and the passphrase type-ahead discard stays passphrase-only. Passphrase prompts are not
  changed: every passphrase read keeps echo off exactly as today.
- Coordinator `agent-reports/recon-seed-visible-1209.md` §A rows 5 and 6 (the two tk hide points), §C row P4, §E
  (tk sentences), §F (tk scope).

Scope boundary: the two tk hide points (`read_secret_multiline_with` and `read_stdin_raw` for `MS1`). Not here: the me
SPEC §6j J3 text (the me FIX), the ms code (the ms FIX), the GUI manual `docs/manual-gui/` (the mnemonic-gui FIX names
those texts; they land in a tk PR of their own), the landed `design/FIX_in_dash_stdin.md` (a record; its "echo off"
sentences at :13, :51, :99, :285 are superseded by this doc and stay as written).

**One STOP is open: Q-tk1 (§2, D4).** Everything else is decided below.

## 1. The defect (measured at 3484cc22)

Every `mnemonic` read of a seed or private key from a terminal switches the terminal's echo off: 29 code sites through
`passphrase_input::read_secret_multiline` / `read_seed_input` (prompt `Enter seed input (hidden); finish with EOF on a
new line.`) and one through `read_stdin_raw(&MS1, ..)` (`verify-bundle --ms1 -`, prompt `Enter ms1: `). RED rows
V01-V29 (§5): the typed seed appears on 0 lines of the terminal transcript at every site. A holder who cannot see what
they type makes mistakes (the ruling).

Two facts the recon did not record:
- F1. `read_stdin_raw` runs the type-ahead discard (`drain_pending_input`, F-687c) for `MS1` as well as for the
  passphrase flags (row D01: `note: discarded 1 line(s) typed after the ms1 (not run, not used; not shown)`), pinned by
  `tests/cli_f687_passphrase_channels.rs::verify_bundle_ms1_prompt_drains_a_paste`. The recon (§F, Q3) says the
  discard is passphrase-only and "no seed-side counterpart exists today". That is what STOP Q-tk1 is about.
- F2. `xpub-search passphrase-of-xpub --passphrase-candidates-file -` reads a list of PASSPHRASES through the same
  seed reader (`cmd/xpub_search/passphrase_search.rs:67`, prompt `Enter seed input (hidden); …`, row P09). It is a
  passphrase read, so it keeps echo off: the fix splits the reader; it does not flip it for every caller.

## 2. The rule (decided here; every point is in a RED row)

- D1. A seed read from stdin on a terminal leaves the terminal's mode alone (no `tcsetattr`, no signal handlers) and
  prints, on stderr, before the read: `Enter seed input; finish with EOF on a new line.` It reads to EOF as today. A pipe
  or file: no prompt, read to EOF, byte for byte as today. Sites: all 29 rows V01-V29 except V21. "Seed" here is every
  value these 29 sites read: a BIP-39 phrase, an ms1 card or share, entropy hex, a SeedQR digit string, a SLIP-39 or
  Seed XOR share, an nsec or 64-hex secret key (`nostr`), a silent-payment secret, a bundle JSON holding ms1 cards, and
  `--slot @N.<key>=-` values (phrase, seedqr, entropy, ms1, xprv, wif). Per Q2 a private key counts as a seed. The public
  cards that share the reader (`--mk1 -`, `--md1 -` on `inspect` and `repair`) are shown too.
- D2. `verify-bundle --ms1 -` on a terminal (V21) prints `Enter ms1: ` as today, leaves the terminal's mode alone, and
  reads one line. The `(input will be visible) ` suffix is never printed for it (that suffix means "echo could not be
  switched off"; nothing is switched off now).
- D3. Every passphrase or password read is unchanged, byte for byte: `--passphrase -`/`--passphrase-stdin`,
  `--bip38-passphrase -`/`-stdin`, `--decrypt-password -`/`-stdin`/`--decrypt-password-file -` (prompts `Enter
  passphrase: `, `Enter BIP-38 passphrase: `, `Enter decryption password: `, echo off, the `(input will be visible) `
  suffix where echo cannot be switched off, the discard, the Ctrl-C restore), and the candidate list of
  `--passphrase-candidates-file -` (prompt `Enter seed input (hidden); finish with EOF on a new line.`, echo off, the
  `Enter seed input (input will be visible); …` form where it cannot be, the Ctrl-C restore). Rows P01-P20, D02.
- D4. **STOP Q-tk1 (safety; not decided by the ruling or the coordinator rulings).** After the `--ms1 -` line is read,
  does the type-ahead discard still run (D01)?
  - Option A, keep it (today's behaviour): lines pasted or typed after the ms1 are read for 0.1 s and discarded, never
    run by the shell; stderr prints `note: discarded <n> line(s) typed after the ms1 (not run, not used; not shown)`.
    With echo on, those lines were already shown by the terminal as they arrived, so the note's "not shown" is not true
    for this flag. Option A therefore also needs a decided note text for the ms1 (proposal, if A is chosen:
    `note: discarded <n> line(s) typed after the ms1 (not run, not used)`); the passphrase note stays as it is.
  - Option B, drop it (the literal reading of Q3 "passphrase-only"): nothing after the ms1 line is read; a multi-line
    paste's remaining lines reach the shell, which runs them and may record them in its history (a second pasted card
    would land in the history file).
  Q3 was ruled on the recon's statement that no seed-side discard exists (F1 shows one does), so this doc does not
  pick. The texts that depend on it are T1A/T1B (§M) and test SV-10 (§6). Everything else is the same under A and B.
- D5. The help text of `verify-bundle --ms1` (T6) and the manual (§M) say the typed seed is shown.

## 3. Changes

### 3.1 Code (`crates/mnemonic-toolkit/src/passphrase_input.rs` only, plus comments at the call sites)

- `read_secret_multiline` (the 29 seed callers keep calling it; no caller changes) becomes the shown read of D1: on a
  terminal it writes the D1 prompt line to stderr and reads to EOF; it never calls `EchoOff`. Its testable seam takes
  `(stdin, is_terminal, diag)` and has no echo parameter, so a seed read cannot hide by construction.
  `read_seed_input` is unchanged (it trims `read_secret_multiline`'s result).
- Today's hidden multi-line read (the `EchoOff::new` guard, `seed_prompt(hidden)` with both of today's texts) moves,
  unchanged, to a new `read_passphrase_list` (with its `_with` seam), and `passphrase_search.rs:67` calls it. It is the
  only caller.
- `SecretFlag` gains a `hides_typing: bool`: `true` for `PASSPHRASE`, `BIP38_PASSPHRASE`, `DECRYPT_PASSWORD`; `false`
  for `MS1`. `read_stdin_raw` takes the `EchoOff` guard and prints the `(input will be visible) ` suffix only when
  `hides_typing`; with it `false` it prints `f.prompt` alone and leaves the mode alone. The discard after the line:
  Option A runs it for every flag (as today); Option B only when `hides_typing`.
- Comments that say a seed read is "echo off" change to say it is shown: `cmd/repair.rs:559-560`, `:749`,
  `cmd/verify_bundle.rs:504-506`, `:540-541`, `passphrase_input.rs:79-81`, `:528-542`, `:556-558`, `:612-617`.
  Not holder-visible.

### 3.2 Help text

T6 (§M table): `verify-bundle --help`, `--ms1`: old "on a terminal it prompts `Enter ms1:` with echo off);" new "on a
terminal it prompts `Enter ms1:` and shows what you type);". No other help text names echo for a seed (grep at
3484cc22: `src/` holds no other "echo off" in a clap doc comment).

### 3.3 Spec delta

None in this repo: no tk SPEC promises hidden seed input (`git grep -i -E "echo off|echo-off|hidden"` over
`design/SPEC*`, `design/PLAN*`, `design/IMPLEMENTATION*`, filtered to lines naming a seed, ms1 or phrase, at 3484cc22:
7 hits, none about terminal echo). The constellation rule (me SPEC §6j J3)
is amended by the me FIX.

### 3.4 CHANGELOG (`CHANGELOG.md`, `## [Unreleased]`, a new first bullet)

T7 (§M table), exact text there.

## 4. Holder-visible changes

| where | today (3484cc22) | after |
|---|---|---|
| the 29 seed reads at a terminal (V01-V29 but V21) | prompt `Enter seed input (hidden); finish with EOF on a new line.`, typing not shown; where echo cannot be switched off `Enter seed input (input will be visible); …` | prompt `Enter seed input; finish with EOF on a new line.`, typing shown; the "(input will be visible)" form is never printed for a seed |
| `verify-bundle --ms1 -` at a terminal (V21) | `Enter ms1: `, typing not shown | `Enter ms1: `, typing shown; discard per STOP Q-tk1 |
| Ctrl-C at a seed prompt | echo restored, then SIGINT | SIGINT (nothing to restore) |
| passphrase/password prompts, `--passphrase-candidates-file -` | echo off | unchanged |
| `verify-bundle --help` `--ms1` | "… prompts `Enter ms1:` with echo off);" | T6 |
| manual, quickstart, ultraquickstart, CHANGELOG | §M | §M |

## 5. RED rows

Runner: `design/FIX_seed_visible.run-rows.sh <dir of mnemonic>` reads `design/FIX_seed_visible.rows.tsv` (exact
bytes; columns id, class, site, typed, marker, command). Each row runs in a fresh empty directory under `$TMPDIR` on
a pseudo-terminal (`script -qec`), types `<typed>` then Ctrl-D twice, and counts the transcript lines holding
`<marker>`. Fixtures are made in the row's directory from public vectors only (BIP-39 `abandon ×11 about` and
`legal winner thank year wave sausage worth useful legal winner thank yellow`, the BIP-38 vector-1 WIF and passphrase,
NIP-19's nsec vector, the Electrum fixtures of `tests/fixtures/`), signet. Markers the command never prints itself: a
double space inside a typed phrase, the upper-case ms1 (rows whose output echoes no ms1), an ms1 with one substituted
character (V10, which prints the corrected card), the bundle JSON key `schema_version` (V20). C01 is the control
(`cat`): it must be VISIBLE on any binary.

Expected output, per row, on the GREEN binary (`exit=` must equal the RED `exit=` of the appendix on every row):

| rows | RED (3484cc22, run) | GREEN |
|---|---|---|
| C01 | `shown=1 prompt=- VISIBLE` | same |
| V01-V20, V22-V29 | `shown=0 prompt=Enter seed input (hidden); HIDDEN` | `shown=1 prompt=Enter seed input; VISIBLE` |
| V21 | `shown=0 prompt=Enter ms1: HIDDEN` | `shown=1 prompt=Enter ms1: VISIBLE` |
| P01-P08, P10-P20 | `shown=0 prompt=Enter passphrase:` (P02 `Enter BIP-38 passphrase:`, P08 and P20 `Enter decryption password:`) `HIDDEN` | same (pin) |
| P09 | `shown=0 prompt=Enter seed input (hidden); HIDDEN` | same (pin) |
| D01 | `shown=1 prompt=Enter ms1: DRAINED` | Option A: `DRAINED` (with A's note text, marker updated in the TSV to it); Option B: `shown=0 … NOT-DRAINED` |
| D02 | `shown=1 prompt=Enter passphrase: DRAINED` | same (pin) |

Site map (row -> code site at 3484cc22; the verb is the row's command in the TSV):
V01 `slot_input.rs:238` (bundle `--slot @0.phrase=-`; the same function serves verify-bundle's slots) · V02
`cmd/addresses.rs:179` · V03 `cmd/convert.rs:1126` · V04 `cmd/derive_child.rs:163` · V05 `cmd/final_word.rs:68` ·
V06/V07 `cmd/ms_shares.rs:301/399` · V08 `cmd/nostr.rs:232` · V09 `cmd/repair.rs:561` (an mt1 positional beside `-`) ·
V10 `cmd/repair.rs:716` (`--ms1 -`; `repair -` is the same line) · V11/V12 `src/repair.rs:413/474` (`inspect -`,
`inspect --ms1 -`) · V13/V14 `cmd/seed_xor.rs:206/342` · V15/V16 `cmd/seedqr.rs:178/245` · V17
`cmd/silent_payment.rs:265` · V18/V19 `cmd/slip39.rs:476/669` · V20 `cmd/verify_bundle.rs:508` (`--bundle-json -`) ·
V21 `cmd/verify_bundle.rs:542` (`--ms1 -`, `read_stdin_raw(&MS1)`) · V22 `cmd/verify_nonce.rs:232` · V23-V26
`cmd/restore.rs:886/1337/1914/5247` (plain, single-sig template md1, multisig template md1, keyed multisig md1) · V27
`cmd/xpub_search/address_of_seed.rs:720` · V28/V29 `cmd/xpub_search/seed_intake.rs:100/108`.
P01/P02 `cmd/convert.rs:1093/1114` · P03 `cmd/bundle.rs:4134` · P04 `cmd/derive_child.rs:175` · P05
`cmd/verify_bundle.rs:2428` · P06 `cmd/restore.rs:877` · P07 `cmd/slip39.rs:330` · P08 `cmd/electrum_decrypt.rs:142` ·
P09 `cmd/xpub_search/passphrase_search.rs:67` · P10 `cmd/addresses.rs:174` · P11 `cmd/silent_payment.rs:278` · P12
`cmd/verify_nonce.rs:226` · P13-P15 `cmd/restore.rs:1329/1912/5241` · P16 `cmd/xpub_search/address_of_seed.rs:588` ·
P17 `cmd/xpub_search/path_of_xpub.rs:273` · P18 `cmd/xpub_search/passphrase_of_xpub.rs:344` · P19
`cmd/xpub_search/account_of_descriptor.rs:336` · P20 `cmd/import_wallet.rs:2569`. `cmd/verify_bundle.rs:1235` passes an
already-resolved passphrase (no read). Together: every call of `read_secret_multiline`/`read_seed_input` (29 + P09) and
every stdin-capable call of `read_stdin_raw` (through `resolve*`, `read_stdin_passphrase`, `read_stdin_secret`) at
3484cc22 has a row.

RED rows run: 52 (C01, V01-V29, P01-P20, D01-D02), as printed, on 3484cc22, all as the RED column says. Output in the
appendix. Pins already green at RED: C01, P01-P20, D02 (and D01 under Option A).

## 6. Tests (each name is its TRACE row)

| row | test (file) | change |
|---|---|---|
| SV-1 | `seed_on_stdin_terminal_is_shown_and_echo_untouched` (`tests/cli_f687_passphrase_channels.rs`; was `seed_on_stdin_terminal_is_read_hidden_and_echo_restored`) | waits for `Enter seed input; finish with EOF on a new line.`; asserts `shown` holds `abandon` for restore, convert, final-word, seedqr encode; `echo_after` still true |
| SV-2 | `repair_ms1_on_stdin_terminal_is_shown` (same file; was `repair_ms1_on_stdin_terminal_is_read_hidden_and_echo_restored`) | `shown` holds the marker; stderr holds the D1 prompt |
| SV-3 | `inspect_ms1_on_stdin_terminal_is_shown` (same file; was `inspect_ms1_on_stdin_terminal_is_read_hidden_and_echo_restored`) | `shown` holds the marker; stderr starts with the D1 prompt line; the card still never reaches stderr |
| SV-4 | `verify_bundle_ms1_dash_shows_the_typed_ms1` (same file; was `verify_bundle_ms1_dash_prompts_on_a_terminal`) | asserts `shown` holds `ms1[5..]` (was: does not) |
| SV-5 | `passphrase_candidates_on_a_terminal_stay_hidden` (same file; new) | `passphrase-of-xpub --passphrase-candidates-file -` on a pty: prompt `Enter seed input (hidden)`, typed candidate not in `shown`, `echo_after` true |
| SV-6 | `a_terminal_gets_a_prompt_and_no_echo` (same file) | unchanged pin (passphrase hidden) |
| SV-7 | `seed_read_on_a_terminal_prompts_and_never_hides` (`src/passphrase_input.rs` unit; new) | the seed seam with `is_terminal = true` writes exactly `Enter seed input; finish with EOF on a new line.\n` to `diag` and returns the input untouched |
| SV-8 | `passphrase_list_prompt_names_hidden_or_visible_input`, `passphrase_list_read_warns_and_goes_on_when_echo_cannot_be_hidden`, `passphrase_list_read_says_hidden_when_echo_is_off`, `passphrase_list_read_from_a_pipe_never_touches_echo_or_prompts` (unit; were `seed_prompt_names_hidden_or_visible_input`, `secret_read_warns_and_goes_on_when_echo_cannot_be_hidden`, `secret_read_says_hidden_when_echo_is_off`, `secret_read_from_a_pipe_never_touches_echo_or_prompts`) | same assertions, now on `read_passphrase_list`'s seam |
| SV-9 | `ms1_flag_shows_typing_and_passphrase_flags_hide_it` (unit; new) | `MS1.hides_typing == false`; `PASSPHRASE`, `BIP38_PASSPHRASE`, `DECRYPT_PASSWORD` `== true` |
| SV-10 | `verify_bundle_ms1_prompt_drains_a_paste` (cli_f687) | STOP Q-tk1: A, unchanged except the note text A decides; B, renamed `verify_bundle_ms1_prompt_does_not_drain` asserting no note and `left_for_shell == "echo pwn\n"` |
| SV-11 | `ctrl_c_at_the_seed_prompt_leaves_a_working_terminal` (cli_f687) | waits for the D1 prompt; SIGINT and `echo_after` assertions unchanged |
| SV-12 | `secret_stdin_readers_use_the_seed_reader`, `seed_reader_site_counts_are_pinned` (`tests/codex_security_1203.rs`; were `secret_stdin_readers_use_the_echo_off_reader`, `echo_off_reader_site_counts_are_pinned`) | same counts (the 29 callers keep `read_secret_multiline(`/`read_seed_input(`); add `src/cmd/xpub_search/passphrase_search.rs` pinned at 1 `read_passphrase_list(` and 0 `read_secret_multiline(` |
| SV-13 | the rows runner, GREEN column of §5 | 52 rows |

Unchanged and still passing (pins of D3, grep of the stderr/text pins at 3484cc22): `seed_input_from_a_pipe_is_unchanged_by_the_echo_fix`,
`drain_note_matches_the_shared_golden`, `pasted_and_typed_ahead_lines_are_drained_and_shown`,
`ctrl_c_during_the_drain_leaves_a_working_terminal`, `fold1_stdin_gaps_are_refused` and every other test in
`cli_f687_passphrase_channels.rs`; `tests/vectors/passphrase_channels.json` (passphrase text only). The pins grep:
`git grep -n -E "seed input|\(hidden\)|input will be visible|Enter ms1|libc::ECHO" -- crates/mnemonic-toolkit/tests`
at 3484cc22 hits `cli_f687_passphrase_channels.rs` (the rows above) and one unrelated doc comment,
`cli_verify_nonce.rs:980` ("two seed inputs").

## M. Manual and text lockstep (exact texts: `design/FIX_seed_visible.texts.tsv`)

Columns id, variant (`all`, or `A`/`B` of STOP Q-tk1), file, count, old, new; a literal `\n` is a line break. Checker:
`python3 -I design/FIX_seed_visible.check-texts.py . base` (run at 3484cc22: `OK 13`, every old text at its count)
and `... green A|B` after the edit (every new text at its count, no old text left). Rows:
- T1A / T1B `41-mnemonic.md:204`: old "`verify-bundle --ms1 -` reads its ms1 the same way (`Enter ms1:`, echo off)."
  A: "`verify-bundle --ms1 -` reads its ms1 the same way (`Enter ms1:`, one line, and the same discard of anything typed
  after it), except that what you type is shown." B: "`verify-bundle --ms1 -` prompts `Enter ms1:` and reads one line;
  what you type is shown, and nothing typed after that line is read or discarded."
- T2 `41-mnemonic.md:206-220`, the paragraph "**A seed read from stdin on a terminal is also not echoed.** … read with
  the same hidden prompt." becomes "**A seed read from stdin on a terminal is shown as you type it.** …" (full old and
  new in the TSV): the same verb list, the D1 prompt, "reads with the terminal's echo on, so you can check what you
  type", the Ctrl-C and "(input will be visible)" sentences dropped for seeds, and one new closing sentence for the
  passphrase-candidate list (D3).
- T3a-T3f, 12 occurrences in 6 files (`32-multisig-2of3.md` x2, `35-recovery-paths.md` x2, `36-migration.md` x4,
  `56-bip39-vs-bip38-pass.md` x1, quickstart `42-multisig-watch-only.md` x2, `ultraquickstart.md` x1): old
  "(`Enter seed input (hidden); finish with EOF on a new line.`): type it, press Enter, then Ctrl-D. What you type is
  not shown and does not enter your shell history." new "(`Enter seed input; finish with EOF on a new line.`): type it,
  press Enter, then Ctrl-D. What you type is shown, so you can check it; it does not enter your shell history." (The
  repeated sentence is one old text with a per-file count, not a once-only match; the checker counts it.)
- T4 `43-ms.md:42`: old "When `ms` reads a secret (a phrase, an ms1 string, or a hashlock phrase) from a terminal and
  cannot turn the terminal's echo off, it prints" new "A phrase, an ms1 string or a hashlock phrase that `ms` reads
  from a terminal is shown as it is typed. When `ms` reads a passphrase from a terminal and cannot turn the terminal's
  echo off, it prints".
- T5 `43-ms.md:44`: old "(Or give it with --in FILE.) (typing is hidden)`" new "(Or give it with --in FILE.)`".
  T4 and T5 describe `ms`'s printed behaviour after the ms FIX; if the ms FIX doc's `43-ms.md` texts differ, the ms FIX
  doc's win (ms prints them) and this row follows it.
- T6 `cmd/verify_bundle.rs:191` (help, §3.2). T7 `CHANGELOG.md` (§3.4).

The flag-coverage lint (`docs/manual/tests/lint.sh`) checks flag names only; no flag changes. GUI manual: no tk CLI text
here appears in `docs/manual-gui` (`git grep -i -E "seed input|echo off|typing is hidden"` at 3484cc22: 2 hits,
`42-bundle.md:4` and `91-glossary.md:58`, both the noun "seed input", neither a prompt or echo text).

## 7. Records

WORDING_REVIEW (to log; prefix SEEDVIS):
- SEEDVIS-W1 (mnemonic stderr prompt, a seed read from stdin at a terminal; replaces TKCX-W3 for seeds; status: PROPOSED,
  author-decided, by the brief's ms analogue "keep the hint, drop the hidden marker"): > "Enter seed input; finish with
  EOF on a new line."
- SEEDVIS-W2 (recipe note, 12 sites; replaces TKSR-W5): > "The command asks for the phrase (`Enter seed input; finish
  with EOF on a new line.`): type it, press Enter, then Ctrl-D. What you type is shown, so you can check it; it does not
  enter your shell history." (noun `ms1 string` at `ultraquickstart.md:99`)
- SEEDVIS-W3 (41-mnemonic.md paragraph, T2): > "**A seed read from stdin on a terminal is shown as you type it.**" and
  its closing sentence on `--passphrase-candidates-file -`.
- SEEDVIS-W4 (`verify-bundle --ms1` help, T6): > "on a terminal it prompts `Enter ms1:` and shows what you type"
- SEEDVIS-W5 (43-ms.md, T4): > "A phrase, an ms1 string or a hashlock phrase that `ms` reads from a terminal is shown
  as it is typed."
- SEEDVIS-W6 (T1A or T1B, after STOP Q-tk1).
- TKCX-W3 and TKCX-W4 stay in use for the passphrase-candidate list only.

FOLLOWUPS (proposed; direct-pushed after the PR merges):

    - [tk-verify-bundle-ms1-uppercase-mismatch] status=open grade=M kind=input owner=none filed=2026-12-09 src=coordinator/agent-reports/author-fix-seed-visible-tk-1209.md#f3 repo=mnemonic-toolkit :: `verify-bundle --ms1 -` with an all-upper-case ms1 (valid per BIP-93) prints `ms1_entropy_match: fail expected ms1 bytes differ from supplied` and `result: mismatch`, exit 1, on a matching bundle (piped, at 3484cc22).
    - [tk-passphrase-list-seed-prompt-noun] status=open grade=N kind=ux owner=none filed=2026-12-09 src=coordinator/agent-reports/author-fix-seed-visible-tk-1209.md#f2 refs=tk-seed-prompt-noun repo=mnemonic-toolkit :: after FIX_seed_visible the only hidden `Enter seed input (hidden)` prompt is the passphrase-candidate list of `--passphrase-candidates-file -`; its noun says seed (wording).

Secret rows superseded by the ruling (for the coordinator's secret-criticals table; all already closed as "fixed"):
`codex-tk-echo`, `tk-repair-ms1-stdin-echo`, `tk271-s2-echo-1`, `deep-l4-inspect-ms1-stdin-echo`,
`tk-in-dash-bundle-json-echo`. This fix reverts their seed-side effect on purpose.

SECRET: none. The change makes typed seeds visible by ruling (not a finding). Passphrase reads keep echo off (P01-P20,
D02 pins). STOP Q-tk1 is the one secret-adjacent open point (Option B lets a pasted second line reach shell history).

## 8. Gate

The coordinator gate `scripts/build-gate.sh` section `[mnemonic-toolkit]` on the GREEN head (every CI job, including the
`manual` job and the doc-flag-lint mutation test); the 52 rows re-run on the GREEN binary (§5 GREEN column);
`check-texts.py . green <A|B>` printing `OK`.

## Appendix: RED run at 3484cc22 (verbatim runner output; `target/debug/mnemonic` 0.111.0 built at 3484cc22, dev profile)

```
C01	ctl	control: cat (a terminal read with echo on)	exit=0	shown=1	prompt=-	VISIBLE
V01	seed	src/slot_input.rs:238	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V02	seed	src/cmd/addresses.rs:179	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V03	seed	src/cmd/convert.rs:1126	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V04	seed	src/cmd/derive_child.rs:163	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V05	seed	src/cmd/final_word.rs:68	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V06	seed	src/cmd/ms_shares.rs:301	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V07	seed	src/cmd/ms_shares.rs:399	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V08	seed	src/cmd/nostr.rs:232	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V09	seed	src/cmd/repair.rs:561	exit=2	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V10	seed	src/cmd/repair.rs:716	exit=20	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V11	seed	src/repair.rs:413	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V12	seed	src/repair.rs:474	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V13	seed	src/cmd/seed_xor.rs:206	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V14	seed	src/cmd/seed_xor.rs:342	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V15	seed	src/cmd/seedqr.rs:178	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V16	seed	src/cmd/seedqr.rs:245	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V17	seed	src/cmd/silent_payment.rs:265	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V18	seed	src/cmd/slip39.rs:476	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V19	seed	src/cmd/slip39.rs:669	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V20	seed	src/cmd/verify_bundle.rs:508	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V21	seed	src/cmd/verify_bundle.rs:542	exit=0	shown=0	prompt=Enter ms1:	HIDDEN
V22	seed	src/cmd/verify_nonce.rs:232	exit=32	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V23	seed	src/cmd/restore.rs:886	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V24	seed	src/cmd/restore.rs:1337	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V25	seed	src/cmd/restore.rs:1914	exit=2	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V26	seed	src/cmd/restore.rs:5247	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V27	seed	src/cmd/xpub_search/address_of_seed.rs:720	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V28	seed	src/cmd/xpub_search/seed_intake.rs:100	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
V29	seed	src/cmd/xpub_search/seed_intake.rs:108	exit=0	shown=0	prompt=Enter seed input (hidden);	HIDDEN
P01	pass	src/cmd/convert.rs:1093 (PASSPHRASE)	exit=0	shown=0	prompt=Enter passphrase:	HIDDEN
P02	pass	src/cmd/convert.rs:1114 (BIP38_PASSPHRASE)	exit=0	shown=0	prompt=Enter BIP-38 passphrase:	HIDDEN
P03	pass	src/cmd/bundle.rs:4134 (PASSPHRASE)	exit=0	shown=0	prompt=Enter passphrase:	HIDDEN
P04	pass	src/cmd/derive_child.rs:175 (PASSPHRASE)	exit=0	shown=0	prompt=Enter passphrase:	HIDDEN
P05	pass	src/cmd/verify_bundle.rs:2428 (PASSPHRASE)	exit=1	shown=0	prompt=Enter passphrase:	HIDDEN
P06	pass	src/cmd/restore.rs:877 (PASSPHRASE)	exit=0	shown=0	prompt=Enter passphrase:	HIDDEN
P07	pass	src/cmd/slip39.rs:330 (PASSPHRASE)	exit=0	shown=0	prompt=Enter passphrase:	HIDDEN
P08	pass	src/cmd/electrum_decrypt.rs:142 (DECRYPT_PASSWORD)	exit=0	shown=0	prompt=Enter decryption password:	HIDDEN
P09	pass	src/cmd/xpub_search/passphrase_search.rs:67 (candidate list)	exit=1	shown=0	prompt=Enter seed input (hidden);	HIDDEN
P10	pass	src/cmd/addresses.rs:174 (PASSPHRASE)	exit=0	shown=0	prompt=Enter passphrase:	HIDDEN
P11	pass	src/cmd/silent_payment.rs:278 (PASSPHRASE)	exit=0	shown=0	prompt=Enter passphrase:	HIDDEN
P12	pass	src/cmd/verify_nonce.rs:226 (PASSPHRASE)	exit=32	shown=0	prompt=Enter passphrase:	HIDDEN
P13	pass	src/cmd/restore.rs:1329 (PASSPHRASE)	exit=0	shown=0	prompt=Enter passphrase:	HIDDEN
P14	pass	src/cmd/restore.rs:1912 (PASSPHRASE)	exit=2	shown=0	prompt=Enter passphrase:	HIDDEN
P15	pass	src/cmd/restore.rs:5241 (PASSPHRASE)	exit=1	shown=0	prompt=Enter passphrase:	HIDDEN
P16	pass	src/cmd/xpub_search/address_of_seed.rs:588 (PASSPHRASE)	exit=1	shown=0	prompt=Enter passphrase:	HIDDEN
P17	pass	src/cmd/xpub_search/path_of_xpub.rs:273 (PASSPHRASE)	exit=1	shown=0	prompt=Enter passphrase:	HIDDEN
P18	pass	src/cmd/xpub_search/passphrase_of_xpub.rs:344 (PASSPHRASE)	exit=1	shown=0	prompt=Enter passphrase:	HIDDEN
P19	pass	src/cmd/xpub_search/account_of_descriptor.rs:336 (PASSPHRASE)	exit=1	shown=0	prompt=Enter passphrase:	HIDDEN
P20	pass	src/cmd/import_wallet.rs:2569 (DECRYPT_PASSWORD)	exit=0	shown=0	prompt=Enter decryption password:	HIDDEN
D01	drain	src/passphrase_input.rs:645 (MS1)	exit=0	shown=1	prompt=Enter ms1:	DRAINED
D02	drain	src/passphrase_input.rs:645 (PASSPHRASE)	exit=0	shown=1	prompt=Enter passphrase:	DRAINED
```
