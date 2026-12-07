# FIX: split `--json-out` writes a new owner-only file; restore reads a compact md1; unused `--search-address` is refused; ambiguous phrases split; repair flags an invalid mk1 card; ms shares draw filler uniformly

Model: Claude Opus 5.5 (claude-opus-5-5), 2026-12-05. Small-fix track (RULES.md "Authors"). Branch
`fix/cc1205-tk-outputs-restore`, base `origin/master` `36240d65` (tk 0.110.0). This document's commit changes no
production code and adds no test file; the builder writes the code of section 4 and the rows of section 7 on the
same branch.

Binding ruling: `coordinator/agent-reports/grade-codex-constellation-1205.md` (FIX documents item 4, rulings R9, R10,
R11, the reasons for tk rows 1, 3, 4, 5, 6 and ms#1). Evidence: `coordinator/agent-reports/triage-codex-constellation-tk-1205.md`
(scratch `/scratch/cache/triage-cc1205-tk/`). Items:

| Item (FOLLOWUPS / secret-list id) | Grade | Stage |
|---|---|---|
| tk row 1 `cc1205-tk-r1-split-json-out-mode`, `cc1205-tk-r1-slip39-json-out-mode` (secret) | I | A |
| `tk-json-out-clobber` (regraded M to I) | I | A |
| tk row 3 `cc1205-tk-restore-compact-md1` | I | A |
| tk row 4 `cc1205-tk-search-address-unused` | I | A |
| tk row 6 `cc1205-tk-split-ambiguous-lang-panic` | M | A |
| `cc1205-ms1-tk-share-one-bit` (secret; ms-codec 0.7.1) | C | B |
| tk row 5 `cc1205-tk-repair-mk1-invalid-card` (mk-codec 0.6.0, R10) | I | B |

Stage A is buildable now on the current pins and is one PR. Stage B **waits for the ms-codec 0.7.1 and mk-codec 0.6.0
publishes** (Brian's alone; this document names what is published and publishes nothing) and is a second PR on a
fresh branch from the master that carries stage A.

Every holder-visible text below is the ruling's, or is marked DECIDED with its reason (section 12 lists them; each
is a proposed `design/WORDING_REVIEW.md` row, listed, not committed).

## 1. Still open at `36240d65` (each cited line re-read at that sha)

`b7496338..36240d65` touches only `design/FOLLOWUPS.md` and `docs/manual/src/40-cli-reference/46-mr-sitting.md`, so
every code line the grading cites at `b7496338` is unchanged.

- Row 1 / clobber: `crates/mnemonic-toolkit/src/cmd/seed_xor.rs:486-490@36240d65` and
  `cmd/slip39.rs:937-940@36240d65` write with `std::fs::write(path, &body)` and then call
  `warn_if_world_readable(path, stderr)`. `src/output_file.rs:35-38@36240d65` (`write_new_file`) syncs the file and
  persists it with `persist_noclobber`, with no parent-directory sync; its two refusal texts hard-code `--output`
  (`:26-31`).
- Row 3: `cmd/restore.rs:702@36240d65` (routing) and `:4882@36240d65` (`run_multisig`) call
  `md_codec::chunk::reassemble` only; `cmd/verify_bundle.rs:300-303@36240d65` and `:653-656@36240d65` dispatch
  `[single] => md_codec::decode_md1_string(single)`.
- Row 4: `--search-address` is declared at `cmd/restore.rs:201@36240d65` and `cmd/verify_bundle.rs:151@36240d65`; it is
  read only by the multisig-template completion (`cmd/restore.rs:1936`, `:2369`, `:2581`, `:2847@36240d65`).
  `reject_unused_wallet_id` (`cmd/restore.rs:646@36240d65`; called at `:739`, `:744`, `verify_bundle.rs:690@36240d65`)
  has no address twin.
- Row 6: `mnemonic.to_entropy()` / `m.to_entropy()` at `cmd/seed_xor.rs:222`, `:363`, `cmd/ms_shares.rs:231`,
  `cmd/slip39.rs:353@36240d65`. The toolkit already carries the ms-cli helper as
  `crate::derive_slot::entropy_in_language` (`src/derive_slot.rs:44@36240d65`, F-579), used by `cmd/convert.rs:1691`,
  `:1699@36240d65`.
- ms#1-tk: `crates/mnemonic-toolkit/Cargo.toml:35@36240d65` `ms-codec = "0.7"`, `Cargo.lock` and
  `vendor/ms-codec/Cargo.toml:16` at 0.7.0; `vendor/ms-codec/src/shares.rs:152-155@36240d65` draws each defining share's
  filler as bytes (`getrandom::fill`) and hands them to `Codex32String::from_seed`.
- Row 5: `crates/mnemonic-toolkit/Cargo.toml:36@36240d65` `mk-codec = "0.4.1"`; `src/repair.rs:1443`, `:1446`,
  `:1449@36240d65` are the three `Ok(_)` arms that discard the decoded card; `src/error.rs:538-566@36240d65`
  (`mk_codec_exit_code`, `_ => INTERNAL` at `:564`); `src/friendly.rs:235@36240d65` (`unhandled mk_codec::Error
  variant`); `src/word_card_adapter.rs:171@36240d65` (the one production `mk_codec::encode`); `KeyCard::new` has 18
  uses (11 in `src/`, 7 in `tests/`).

All seven items are still open (the RED rows of section 7 fail on `36240d65`).

## 2. Holder-visible behaviour after the fix (texts byte-exact; each error is printed as `error: <text>` + newline)

| # | Where | Text | Exit |
|---|---|---|---|
| T1 | `seed-xor split` / `slip39 split` `--json-out PATH`, PATH exists (regular file, live or dangling symlink, another hard-link name) | `--json-out PATH: already exists; refusing to overwrite it (name a new file, or remove the old one first)` (ruling R9) | 32 |
| T2 | the same, any other write failure (missing directory, `/dev/stdout`, a failed directory sync) | `--json-out PATH: <io error>` (DECIDED: the existing `write_new_file` shape with the flag name passed in) | 32 |
| T3 | `restore` / `verify-bundle` `--search-address` on a route that runs no address search | `--search-address requires a keyless multisig template md1` (DECIDED: the twin of `--expect-wallet-id requires a keyless template md1`) | 64 |
| T4 | removed | `warning: --json-out <PATH> inherits umask (file may be world-readable, mode 644); consider --json-out /dev/stdout or chmod 0600 the path before invoking` is never printed again (ruling R9) | - |
| T5 (stage B) | `mnemonic repair --mk1`, a card that decodes but fails `KeyCard::validate` | `repair: error: this card is invalid (<validation error>); it is read as written` (DECIDED: the triage's GREEN text, printed through the existing NotACard line `repair: error: {message}`) | adds 2 (clean 2, corrected 18) |

PATH in T1 and T2 is the argument as typed (`Path::to_string_lossy`). `restore --output` and `export-wallet --output`
keep their texts byte-for-byte (they pass the flag name `--output`).

Rules:

1. **Split `--json-out` (R9).** Both split writers call `output_file::write_new_file`. It never opens an existing
   inode: the body goes to a temporary file (mode 0600 on Unix) in the destination's directory, is synced, and is
   published with `persist_noclobber` (`renameat2(RENAME_NOREPLACE)` or `link(2)`, which do not follow the last
   component). An existing regular file, a live or dangling symlink, or another hard-link name of some file is
   refused (T1), with nothing written and the old bytes and mode untouched; no temporary file is left. A parent
   directory that is a symlink is followed as named. `/dev/stdout` and `/dev/fd/N` are refused (T2: the temporary file
   cannot be created there). The `--json-out` file is written before any share reaches stdout, so a refusal (T1) or write failure (T2) exits 32 with stdout empty; on success stdout (the shares) and the JSON body are unchanged.
2. **Durable at exit 0 (R9).** After `persist_noclobber`, `write_new_file` opens the destination directory and calls
   `sync_all` on it (Unix only; DECIDED: `std` cannot open a directory on Windows, which keeps today's behaviour). A
   failure there is T2 at exit 32, and the published file is left in place (DECIDED: it holds the complete body;
   deleting it could lose the only copy, and a re-run with the same PATH then gets T1, which names the file). This
   applies to `restore --output` and `export-wallet --output` alike.
3. **The advisory goes (R9).** `warn_if_world_readable` is removed at both split sites; it then has no caller, so the
   function and its two unit tests are deleted (DECIDED: dead code fails `clippy -D warnings`).
4. **One md1 decoder (row 3).** `restore` and `verify-bundle` decode `--md1` through one helper: one string goes to
   `md_codec::decode_md1_string` (non-chunked or chunked-of-1), several go to `md_codec::chunk::reassemble`. A compact
   (non-chunked) template md1, e.g. `md encode 'wpkh(@0/<0;1>/*)'` = `md1yqpqqxqq8xtwhw4xwn4qh`, restores with the same
   stdout and stderr as the toolkit's chunked-of-1 card for the same template. An md1 that decodes in neither form
   keeps today's `--md1 decode: <e>` (exit 2); for a single non-chunked string `<e>` now comes from the payload
   decoder instead of "wire-format version mismatch".
5. **Unused `--search-address` (row 4).** Refused (T3) on every route that does not run the multisig-template
   address search: `restore` seed-only (no `--md1`), `restore --md1` single-sig template, `restore --md1` keyed
   policy; `verify-bundle` single-sig template, and every `verify-bundle` route after a decoded or absent md1 (keyed
   policy, `--descriptor`, `--scheme`). Placement is `reject_unused_wallet_id`'s: an `--md1` that does not decode
   reports its decode error first (review tk271 s1 I-2), and `--search-address` with `--expect-wallet-id` stays the
   clap conflict. The multisig-template routes are unchanged.
6. **Ambiguous phrase (row 6).** `ms-shares split`, `slip39 split` (phrase input), `seed-xor split` and `seed-xor
   combine` read entropy with `derive_slot::entropy_in_language(&m, lang)` (the language the phrase was parsed in), so
   `abandon x23 surface` under `--language english` splits (exit 0) instead of panicking (exit 101).
7. **Stage B, ms#1-tk (R11).** The toolkit takes ms-codec 0.7.1 (`cargo update -p ms-codec`, no `Cargo.toml` change,
   no API change); every payload symbol of a distributed defining share is drawn uniformly.
8. **Stage B, row 5 (R10).** The toolkit takes mk-codec 0.6.0; `repair --mk1` validates every decoded card (T5).

## 3. Spec delta

1. `design/SPEC_seed_xor_v0_12_0.md:89` (split flags), old: `| \`--json-out <PATH>\` | no | — | Side-effect: write JSON
   envelope to PATH |` new: `| \`--json-out <PATH>\` | no | — | Side-effect: write JSON envelope to PATH, a new file,
   owner-only; an existing path is refused (exit 32) |`.
2. `design/SPEC_seed_xor_v0_12_0.md:160` (§2.6), the row `| \`--json-out\` to a world-readable path (umask 022 default;
   \`#[cfg(unix)]\` only) | Reuse v0.11.0 permission-mode advisory pattern at \`cmd/final_word.rs:175-200\` |` is
   deleted; `:180` (G5) "The 5 advisory classes (§2.6)" becomes "The 4 advisory classes (§2.6)".
3. `design/SPEC_slip39_v0_13_0.md:143` (split flags), old: `| \`--json-out <PATH>\` | no | — | Side-effect JSON envelope |`
   new: `| \`--json-out <PATH>\` | no | — | Side-effect JSON envelope, a new file, owner-only; an existing path is
   refused (exit 32) |`. (`:159` is the combine row and stays.)
4. `design/SPEC_slip39_v0_13_0.md:248` (§2.6), the row `| \`--json-out\` to a world-readable path | Reuse v0.11.0
   \`#[cfg(unix)]\` permission-mode advisory at \`cmd/final_word.rs:175-200\` |` is deleted.
5. `design/SPEC_output_type_advisory.md:114`, old: "Keep `secret_in_argv_warning` and `warn_if_world_readable`
   unchanged (different advisories)." new: "Keep `secret_in_argv_warning` unchanged (a different advisory).
   (`warn_if_world_readable` was removed by FIX_cc1205_tk_outputs_restore: split `--json-out` writes a new owner-only
   file.)"
6. `design/SPEC_bundle_md1_template_multisig_2026-06-20.md:29`, old: "- `--search-address <addr>` (new) — a known wallet
   address; triggers **address-search**." new: "- `--search-address <addr>` (new) — a known wallet address; triggers
   **address-search**. On a route that runs no address search (no md1, a keyed md1, a single-sig template md1) it is
   refused: `--search-address requires a keyless multisig template md1` (usage, exit 64)."

## 4. Code delta, stage A (run by the author as a scratch patch, section 7; the builder writes the code)

The author's scratch patch is saved at `/scratch/cache/cc1205-tk/fix-stage-a-src.diff` (not committed).

1. `src/output_file.rs`: `write_new_file(flag: &str, output: &str, body: &str)`; both texts use `{flag} {output}`
   (T1, T2); after `persist_noclobber`, `#[cfg(unix)] std::fs::File::open(dir).and_then(|d| d.sync_all()).map_err(fail)?`
   (rule 2). Module doc: "`--output <FILE>`" becomes "`--output <FILE>` or `--json-out <PATH>`", and the closing
   sentence names `seed-xor split` and `slip39 split` beside `restore` and `export-wallet`. The four unit tests pass
   `"--output"`.
2. `src/cmd/restore.rs:659` and `src/cmd/export_wallet.rs:905`, `:1255`: pass `"--output"`.
3. `src/cmd/seed_xor.rs` and `src/cmd/slip39.rs` `write_split_json`: the `std::fs::write` and
   `warn_if_world_readable` lines become `crate::output_file::write_new_file("--json-out", &path.to_string_lossy(),
   &body)?;`; the now-unused `stderr` parameter and `<E: Write>` are dropped (callers `seed_xor.rs:248`,
   `slip39.rs:627`); the import becomes `use crate::secret_advisory::secret_in_argv_warning;`. Module docs:
   `seed_xor.rs:13` "`#[cfg(unix)]` permission-mode advisory on `--json-out`" becomes "`--json-out` written as a new
   owner-only file (`output_file::write_new_file`)"; `slip39.rs:15-16` "(Q5 fold extracts the world-readable advisory
   to `crate::secret_advisory::warn_if_world_readable`)" is deleted and `:30-32` (the `warn_if_world_readable` bullet)
   becomes "- `--json-out` written as a new owner-only file (`output_file::write_new_file`)". In both `run_split`s move the `if let Some(path) = &args.json_out { write_split_json(..)?; }` block above the loop that prints the shares (`seed_xor.rs:242`, `slip39.rs:590`, after `rendered` is built).
4. `src/secret_advisory.rs`: delete `warn_if_world_readable` (`:52-78`), its unit tests
   `warn_if_world_readable_emits_for_0o644` and `warn_if_world_readable_silent_for_0o600`, the `use std::path::Path;`
   import, and module-doc item 2 (`:11-19`); "Three advisory classes live here" becomes "Two advisory classes live
   here" and item 3 is renumbered 2.
5. `src/cmd/restore.rs`, beside `reject_unused_wallet_id`: `pub(crate) fn reassemble_any_form(refs: &[&str]) ->
   Result<md_codec::Descriptor, md_codec::Error>` (rule 4; DECIDED name, the triage's) used at `:702` and `:4882`;
   `cmd/verify_bundle.rs:300-303` and `:653-656` call it instead of their inline `match`.
6. `src/cmd/restore.rs`: `pub(crate) fn reject_unused_search_address(a: Option<&str>) -> Result<(), ToolkitError>`
   returning `usage(T3)`; called (a) in `run` before `return run_singlesig_template_completion(..)`, (b) after
   `reject_unused_wallet_id` in the decoded-md1 fall-through (`:739`), (c) after `reject_unused_wallet_id` on the
   seed-only path (`:744`). `src/cmd/verify_bundle.rs`: (d) before `return verify_singlesig_template(..)`, (e) after
   `reject_unused_wallet_id` inside `if !md1_undecoded` (`:690`).
7. Row 6: `cmd/seed_xor.rs:222` `crate::derive_slot::entropy_in_language(&mnemonic, lang)`; `:363`
   `share_entropies.push(crate::derive_slot::entropy_in_language(&m, lang))`; `cmd/ms_shares.rs:231` and
   `cmd/slip39.rs:353` `Ok(crate::derive_slot::entropy_in_language(&m, lang))` (the helper returns `Zeroizing<Vec<u8>>`).
   DECIDED: reuse the toolkit's existing copy of the ms-cli helper rather than add a second copy.

## 5. Manual, GUI-manual and CHANGELOG delta (lockstep)

### 5.1 `docs/manual/src/40-cli-reference/41-mnemonic.md` (at `36240d65`)

1. `:2749` (`seed-xor split` flags), old: `| \`--json-out <PATH>\` | side-effect: write versioned JSON envelope to PATH
   (does NOT replace stdout) |` new: `| \`--json-out <PATH>\` | side-effect: write versioned JSON envelope to PATH (does
   NOT replace stdout): a new file, owner-only; an existing path is refused (exit 32, \`--json-out <PATH>: already
   exists; refusing to overwrite it (name a new file, or remove the old one first)\`), and nothing is written. |`
2. `:2847` (seed-xor advisories), the row `| \`split --json-out <PATH>\` with world-readable file (Unix) | \`warning:
   --json-out <PATH> inherits umask (file may be world-readable, mode 644); consider --json-out /dev/stdout or chmod
   0600 the path before invoking\` |` is deleted.
3. `:2909` (`slip39 split` flags), old: `| \`--json-out <PATH>\` | side-effect: write versioned JSON envelope to
   \`<PATH>\` (in addition to plain-stdout shares) |` new: `| \`--json-out <PATH>\` | side-effect: write versioned JSON
   envelope to \`<PATH>\` (in addition to plain-stdout shares): a new file, owner-only; an existing path is refused
   (exit 32, \`--json-out <PATH>: already exists; refusing to overwrite it (name a new file, or remove the old one
   first)\`), and nothing is written. |`
4. `:3172-3174`, old: "`split --json-out` to a Unix world-readable path triggers the `mode 644` / permission advisory
   on stderr (advisories table below); `combine --json-out` / writes its file owner-only (mode 0600), an existing
   file's mode included." new: "`split --json-out` writes a new file, owner-only (mode 0600 on Unix); an existing
   path is refused (exit 32). `combine --json-out` / writes its file owner-only (mode 0600), an existing file's mode
   included." (`/` marks the existing line breaks.)
5. `:3227` (slip39 advisories), the row `| \`split --json-out\` to a world-readable path (Unix) | \`warning: --json-out
   <PATH> inherits umask (file may be world-readable, mode 644); consider --json-out /dev/stdout or chmod 0600 the path
   before invoking\` |` is deleted.
6. `:1807` (`restore --search-address`): after "Not combinable with explicit `--cosigner @N=` placement (exit 64)."
   insert " On a route that runs no address search (no `--md1`, a keyed `--md1`, a single-sig template `--md1`) it is
   refused (exit 64, `--search-address requires a keyless multisig template md1`)."
7. `:1187` (`verify-bundle --search-address`): after "(full-scriptPubKey match — collision-free)" insert ". On a route
   that runs no address search (a keyed bundle, a single-sig template bundle, `--descriptor`, `--scheme`) it is
   refused (exit 64, `--search-address requires a keyless multisig template md1`)" before the closing ` |`.
8. `:1796` (`restore --md1`): after "Repeat for chunked cards." insert " A single `--md1` can be the non-chunked form
   that `md encode` prints for a short template (for example `md1yqpqqxqq8xtwhw4xwn4qh`); it restores exactly as
   the chunked card."

### 5.2 GUI manual `docs/manual-gui/src/40-mnemonic/`

1. `48-seed-xor-split.md:139-141`, old: "The GUI renders this as a Path widget. World-readable-path advisory / on Unix
   systems with default umask, same wording as / [`mnemonic final-word --json-out`](#mnemonic-final-word-json-out)."
   new: "The GUI renders this as a Path widget. The path must be new: the file is written owner-only, and an existing
   path is refused (exit 32) with nothing written."
2. `48-seed-xor-split.md:177`, the row `| \`--json-out PATH\` with world-readable file | world-readable-path advisory
   (same wording as final-word) |` is deleted.
3. `4a-slip39-split.md:202`, old: "World-readable-path advisory on Unix systems with default umask." new: "The path
   must be new: the file is written owner-only, and an existing path is refused (exit 32) with nothing written."
4. `4d-restore.md:598`: after "(full-scriptPubKey match — collision-free)." insert "On a route that runs no address
   search (no md1, a keyed md1, a single-sig template md1) it is refused (exit 64)."
5. `43-verify-bundle.md:336-337`: after "collision-free)." insert "On a route that runs no address search (a keyed or
   single-sig template bundle) it is refused (exit 64)."

The GUI schema mirror is unchanged (no flag added, removed or renamed).

### 5.3 `CHANGELOG.md`, under `## [Unreleased]`, a new first subsection (DECIDED wording)

"### Split `--json-out` never overwrites; compact md1 restores; unused `--search-address` refused

- **`seed-xor split` and `slip39 split` `--json-out` write a new owner-only file (secret).** The share set was written
  with the process umask (0644 by default), followed a symlink and truncated an existing file. It now goes through the
  `--output` writer: a new file, mode 0600 on Unix; an existing path (a file, a link, a dangling link, another
  hard-link name) is refused with exit 32 and left untouched. The world-readable advisory is gone. Every new-file
  writer (`restore --output`, `export-wallet --output`, split `--json-out`) also syncs the directory before exit 0.
- **`restore` accepts a compact (non-chunked) md1**, the form `md encode` prints for a short template, as
  `verify-bundle` already did.
- **`restore` and `verify-bundle` refuse an unused `--search-address`** (exit 64) instead of accepting it and never
  checking it.
- **`ms-shares split`, `slip39 split` and `seed-xor split`/`combine` no longer panic** on a phrase whose every word is
  in two wordlists (`--language` decides)."

Stage B adds its own subsection (section 9).

## 6. Proposed FOLLOWUPS lines (listed, not committed; direct-pushed after the stage A merge)

The grading's own lines are already being direct-pushed by the coordinator and are not repeated. New:

```
- [cc1205-tk-write-private-clobber] status=open grade=I kind=input owner=none filed=2026-12-05 src=coordinator/agent-reports/author-fix-cc1205-tk-outputs-restore.md refs=tk-json-out-clobber,io-lib-write-private-new-hoist repo=mnemonic-toolkit :: seven toolkit secret writers still use mnemonic_io_lib::write::write_private, which replaces an existing file and follows a last-component symlink (R9 rejected it for split): seed-xor combine --json-out (seed_xor.rs:506), slip39 combine --json-out (slip39.rs:962), final-word (final_word.rs:177), seedqr (seedqr.rs:309, :337), repair (repair.rs:1023), electrum-decrypt (electrum_decrypt.rs:166); the manual documents combine's replace, so moving them to write_new_file is a product ruling.
- [cc1205-tk-bundle-ambiguous-lang-panic] status=open grade=M kind=input owner=none filed=2026-12-05 src=coordinator/agent-reports/author-fix-cc1205-tk-outputs-restore.md refs=cc1205-tk-split-ambiguous-lang-panic repo=mnemonic-toolkit :: `mnemonic bundle --network signet --scheme bip84 --slot @0.phrase=<abandon x23 surface> --language english` exits 101 (bip39 lib.rs:578 AmbiguousLanguages) after FIX_cc1205_tk_outputs_restore stage A; the other bare to_entropy sites (bundle.rs:2099, :2749, verify_bundle.rs:1941, derive.rs:104, :130, wallet_import/overlay.rs:174, seedqr.rs:222 and the synthesize, restore, addresses, verify_nonce sites) move to derive_slot::entropy_in_language.
```

The first is graded I by the author (the same clobber the grading regraded to I for split; a different writer and a documented behaviour, so its own ruling); the coordinator grades both.

## 7. RED rows, stage A

Test file `crates/mnemonic-toolkit/tests/cli_cc1205_outputs_restore.rs`, registered in `tests/all.rs` as `mod
cli_cc1205_outputs_restore;` (before `mod cli_check_pkk_canonical_golden;`, alphabetical). DECIDED: one file for
both stages; each test name carries its row id (snake case of the FOLLOWUPS id). The author's file is
`/scratch/cache/cc1205-tk/cli_cc1205_outputs_restore.rs` (stage A rows) plus `/scratch/cache/cc1205-tk/stage_b_ms.rs`
(the ms#1-tk row, appended in stage B). Test data: BIP-39 vectors (`abandon ... about`, `abandon x23 surface`), the
BIP-173 example address `bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4` (not in the abandon wallet).

Command (CI form, from the worktree):
`cargo nextest run --locked -p mnemonic-toolkit --features slip39-test-rng -j 6 --no-fail-fast --test all -E 'test(/cc1205|tk_json_out_clobber/)'`

| Row (test fn) | Asserts after the fix | On `36240d65` (RED, run) |
|---|---|---|
| `cc1205_tk_r1_split_json_out_mode_seed_xor_new_file_owner_only` | umask 022, new path: exit 0, mode 0600, no `--json-out` text on stderr, body `operation: split` | `left: 420` (mode 0644) |
| `cc1205_tk_r1_slip39_json_out_mode_new_file_owner_only` | the same for slip39 | `left: 420` |
| `tk_json_out_clobber_seed_xor_existing_file_refused` | file 0640 with a marker: exit 32, stdout empty, stderr ends with T1 + newline, marker and mode 0640 kept, no temp file left | `left: Some(0)` (overwritten) |
| `tk_json_out_clobber_slip39_existing_file_refused` | the same | `left: Some(0)` |
| `tk_json_out_clobber_seed_xor_symlink_refused` | live symlink: exit 32, stdout empty, T1 naming the link, target marker kept | `left: Some(0)` |
| `tk_json_out_clobber_slip39_symlink_refused` | the same | `left: Some(0)` |
| `tk_json_out_clobber_seed_xor_dangling_symlink_refused` | dangling symlink: exit 32, stdout empty, T1, the target is not created | `left: Some(0)` |
| `tk_json_out_clobber_slip39_dangling_symlink_refused` | the same | `left: Some(0)` |
| `tk_json_out_clobber_seed_xor_hard_link_refused` | second hard-link name of a 0644 file: exit 32, stdout empty, T1, marker and mode kept | `left: Some(0)` |
| `tk_json_out_clobber_slip39_hard_link_refused` | the same | `left: Some(0)` |
| `tk_json_out_clobber_seed_xor_dev_stdout_refused` (Linux) | `--json-out /dev/stdout`: exit 32, stderr contains `error: --json-out /dev/stdout: ` | `left: Some(0)` |
| `cc1205_tk_restore_compact_md1_singlesig_matches_chunked` | bip44, bip84, bip86: compact md1 restore exits 0 with stdout and stderr byte-equal to the chunked-of-1 card's | `left: Some(2)`, `error: --md1 decode: wire-format version mismatch: got 2; accepted versions: 4, 8` |
| `cc1205_tk_search_address_unused_seed_only_restore` | exit 64, stderr ends with `error: ` T3 + newline, stdout empty | `left: Some(0)`, stdout `master fingerprint: 73c5da0a ...` |
| `cc1205_tk_search_address_unused_singlesig_template_restore` | the same | `left: Some(0)` |
| `cc1205_tk_search_address_unused_keyed_policy_restore` | the same | `left: Some(0)`, stdout `miniscript policy restore (1 cosigner)` |
| `cc1205_tk_search_address_unused_keyed_verify_bundle` | the same | `left: Some(0)`, stdout `ms1_decode: ok decoded successfully` |
| `cc1205_tk_search_address_unused_singlesig_template_verify_bundle` | the same | `left: Some(0)`, stdout `OK (single-sig template recomposed)` |
| `cc1205_tk_split_ambiguous_lang_panic_ms_shares_split` | exit 0 | `left: Some(101)`, `called Result::unwrap() on an Err value: AmbiguousLanguages(...)` |
| `cc1205_tk_split_ambiguous_lang_panic_slip39_split` | exit 0 | `left: Some(101)` |
| `cc1205_tk_split_ambiguous_lang_panic_seed_xor_split` | exit 0 | `left: Some(101)` |
| `cc1205_tk_split_ambiguous_lang_panic_seed_xor_combine` | `--share AMBIGUOUS` twice: exit 0, stdout the 24-word zero phrase (`abandon` x23 `art`) | `left: Some(101)` |

Run by the author on `36240d65` with the stage-A test file and no fix (log `/scratch/cache/cc1205-tk/red-a.log`):
`Summary [   0.051s] 21 tests run: 0 passed, 21 failed, 3635 skipped`; each row failed with the value in the table
(row 6: `thread 'main' panicked at .../bip39-2.2.2/src/lib.rs:578:65`, exit 101).

Scratch GREEN, run by the author with the patch of section 4 and the test changes of section 8 applied, the full CI
form (`cargo nextest run --locked --workspace --no-fail-fast --features slip39-test-rng`, log
`/scratch/cache/cc1205-tk/green-full2.log`): `Summary [  28.689s] 5318 tests run: 5318 passed, 32 skipped`, the 21
rows among them; `cargo clippy --locked -p mnemonic-toolkit --all-targets --features slip39-test-rng -- -D warnings`
exit 0. The scratch patch and test files were then removed from the worktree; the builder's copies are
`/scratch/cache/cc1205-tk/fix-stage-a-full.diff` (src and changed tests) and
`/scratch/cache/cc1205-tk/cli_cc1205_outputs_restore.rs` (not committed; the builder writes the code from sections 4
and 8, the files are evidence). Review r1 I1 (c): in that file's `assert_refused_kept`, after the refusal-text assert, the builder adds
`assert!(o.stdout.is_empty(), "{which}: no share may reach stdout on a refusal");` (run by the reviewer: refusals print 0 lines with the
section 4 item 3 reorder).

## 8. Tests that change, stage A

The floor is the grading's list (the four pre-creating advisory tests). The author's full run of the scratch fix
(`/scratch/cache/cc1205-tk/green-full.log`, before the rewrites: `5319 tests run: 5309 passed, 10 failed`, one of them the stage B ms row) found the nine
stage A tests that change; with the rewrites below it is `5318 passed` (section 7). DECIDED: the new test names.

| File | Test | Change |
|---|---|---|
| `tests/cli_seed_xor_advisories.rs` | `json_out_world_readable_emits_advisory` | becomes `json_out_new_file_is_owner_only_no_advisory`: a new path in a `tempfile::tempdir()`, `umask 022`, exit 0, mode 0600, no `--json-out` text on stderr (R9) |
| same | `json_out_0o600_does_not_emit_advisory` | becomes `json_out_new_file_is_owner_only_under_umask_000`: the same under `umask 000`; the unused `use tempfile::NamedTempFile;` goes |
| `tests/cli_slip39_advisories.rs` (feature `slip39-test-rng`) | `advisory_json_out_world_readable_emits_row_4` | becomes `json_out_new_file_is_owner_only_no_row_4` (as above, `slip39 split --group-threshold 1 --group 3,2`); the `// Row 4` banner reads "`--json-out` writes a new owner-only file (the advisory is removed; FIX_cc1205_tk_outputs_restore)" |
| same | `advisory_json_out_0o600_does_not_emit_row_4` | becomes `json_out_new_file_is_owner_only_under_umask_000` |
| `tests/lint_world_readable_helper.rs` | `secret_advisory_module_exports_warn_if_world_readable` | becomes `secret_advisory_has_no_world_readable_helper`: `src/secret_advisory.rs` does not contain `fn warn_if_world_readable` |
| same | `cmd_seed_xor_calls_shared_warn_if_world_readable`, `cmd_slip39_calls_shared_warn_if_world_readable` | become `cmd_seed_xor_writes_new_file_and_no_longer_warns`, `cmd_slip39_writes_new_file_and_no_longer_warns`: the source contains `write_new_file("--json-out"` and not `warn_if_world_readable(` (the shape of the existing `cmd_final_word_writes_private_and_no_longer_warns`) |
| `tests/codex_security_1203.rs` | `every_output_write_site_uses_the_no_clobber_writer` | the export-wallet pattern becomes `output_file::write_new_file("--output", &args.output` (still 2); add: `src/cmd/seed_xor.rs` and `src/cmd/slip39.rs` each contain `output_file::write_new_file("--json-out"` exactly once; doc line extended to name the split sites |
| `tests/lint_zeroize_discipline.rs` | row "ms-shares parse_secret_to_entropy returns the pre-split secret as Zeroizing<Vec<u8>>" | evidence `zeroize::Zeroizing::new(m.to_entropy())` becomes `crate::derive_slot::entropy_in_language(&m, lang)` (the helper returns `Zeroizing<Vec<u8>>`, its own row `entropy_in_language (F-579)`) |
| `src/secret_advisory.rs` (unit) | `warn_if_world_readable_emits_for_0o644`, `warn_if_world_readable_silent_for_0o600` | deleted with the function |
| `src/output_file.rs` (unit) | its four tests | pass `"--output"` as the new first argument; texts unchanged |
| `tests/all.rs` | - | `mod cli_cc1205_outputs_restore;` added |

Not changed (checked by the full run): `cli_seed_xor_json.rs` and `cli_slip39_json.rs` (their `NamedTempFile` is
dropped before the run, so the path is new), every `restore --output` and `export-wallet --output` test.

## 9. Stage B: waits for ms-codec 0.7.1 and mk-codec 0.6.0 publishes

Publishing is Brian's alone. Order (grading, FIX documents items 1 and 4): ms-codec **0.7.1** = tag
`ms-codec-v0.7.0` (`cf544b3c`) + the `encode_shares` fix from `FIX_cc1205_ms_shares_hashlock` (R11); mk-codec
**0.6.0** from tag `mk-codec-v0.6.0` (`8621b4ac`; crates.io stops at 0.5.0 per the grading). Stage B starts only when
both are on crates.io, on a fresh branch from the master that carries stage A, as one PR.

### 9.1 ms#1-tk (R11)

1. `cargo update -p ms-codec --precise 0.7.1` (no `Cargo.toml` change: `ms-codec = "0.7"`), re-vendor
   (`vendor/ms-codec`), run `ci/repro/vendor-freshness.sh`.
2. Row `cc1205_ms1_tk_share_one_bit_filler_symbols_uniform` (appended to the stage A file; DECIDED design): for K in
   2..=9 and every secret length 16, 20, 24, 28, 32 bytes, 800 calls of `ms_codec::encode_shares(Tag::ENTR, K, K,
   Entr(zeros))`; for the first distributed share (a defining CSPRNG filler share), every payload symbol position
   (data part minus threshold, id, index and the 13-symbol checksum) takes all 32 values. Chance of a false failure
   per position: 32 x (31/32)^800 < 1e-9.
3. RED on `36240d65` (ms-codec 0.7.0), run by the author: it fails with `filler symbols not uniform:`, 4 positions per K
   (32 in all) the same at every K (log `/scratch/cache/cc1205-tk/red-b.log`; per K): `len=16 symbol 27: 2 of
32 values`, `len=20 symbol 33: 8 of 32 values`, `len=28 symbol 46: 4 of 32 values`, `len=32 symbol 52: 16 of 32
values` (len 24 has no miss). GREEN needs 0.7.1 (not runnable now).
4. CHANGELOG line (DECIDED): "- **`ms-shares split` draws every share symbol uniformly (secret).** ms-codec 0.7.1:
   the last payload symbol of each random share was drawn from fewer than 32 values, so a share leaked part of a bit
   of the secret (BIP-93: shares below the threshold leak nothing)."

### 9.2 Row 5, mk-codec 0.4.1 to 0.6.0 (R10 checklist, each item a builder check with its evidence in the PR)

(a) Every mk1 string pinned in toolkit tests, vectors and the manual stays byte-identical (the toolkit mints chunked
mk1 through `encode_with_chunk_set_id`, ids from `derive_mk1_chunk_set_id_for_slot`). A moved string is a STOP, not
a golden to regenerate.
(b) `word_card_adapter.rs:171` (`mk_codec::encode`): its chunk_set_id is now derived (0.5.0) and it refuses the three
0.6.0 origin rules. Pin its new output in a test.
(c) `MasterParentFingerprintNonzero`, `MasterFingerprintMismatch`, `OriginParentFingerprintMismatch` become INVALID in
`error.rs` `mk_codec_exit_code` (now `_ => INTERNAL` at `:564`), each with a `friendly_mk_codec` arm (now
`friendly.rs:235` prints `unhandled mk_codec::Error variant: {:?}`), each driven through a public verb in a test.
(d) 0.5.1's non-ASCII refusal (`InvalidChar`) and `PathTooDeep` keep the repair and decode diagnostic tests green.
(e) No toolkit mint path (`KeyCard::new`, 18 uses) builds a card 0.6.0 refuses; the WIF cards stay valid (mk-codec
CHANGELOG 0.6.0). Run the full bundle and convert suites.
(f) `repair.rs:1443-1449`: the three `Ok(_)` arms become one `Ok(card)` arm; `card.validate()` `Err(e)` pushes
`NotACard { kind: "invalid_card", message: "this card is invalid ({e}); it is read as written" }` (T5; DECIDED kind
and text, the triage's), giving exit 2 clean and 18 corrected, as `mk repair`.
`Cargo.toml` `mk-codec = "0.6.0"`; `Cargo.lock` and `vendor/` refreshed under `--locked`.

Rows (appended to the stage A file; fixtures: the public legacy card `LEGACY_I8` from mnemonic-key
`crates/mk-cli/tests/keycard_validation.rs`, a depth-0 key with parent fingerprint `01010101`):

| Row | Asserts | On `36240d65` |
|---|---|---|
| `cc1205_tk_repair_mk1_invalid_card_clean` | `mnemonic repair --mk1 A --mk1 B`: exit 2, stderr contains `repair: error: this card is invalid (` | exit 0, stderr only the watch-only note (triage `red-row5.log`) |
| `cc1205_tk_repair_mk1_invalid_card_corrected` | chunk 2 with one flipped symbol at data position 20: exit 18, the same line | exit 16 (triage `red-row5.log`) |
| `cc1205_tk_repair_mk1_invalid_card_json` | `mnemonic repair --mk1 A --mk1 B --json`: exit 2, stdout JSON `not_a_card.kind == "invalid_card"` | exit 0, no `not_a_card` |

Run by the author on `36240d65` (rows written as in the triage; file `/scratch/cache/cc1205-tk/stage_b_rows.rs`
holds both stage B rows and the ms row; log `/scratch/cache/cc1205-tk/red-b.log`), command
`cargo nextest run --locked -p mnemonic-toolkit --features slip39-test-rng -j 6 --no-fail-fast --test all -E
'test(/cc1205_ms1|cc1205_tk_repair/)'`: `3 tests run: 0 passed, 3 failed`; clean `left: Some(0) right: Some(2)`,
corrected `left: Some(16) right: Some(18)`, stderr `note: stdout is watch-only — public keys only, cannot spend` only.
GREEN of the stage B rows needs the publishes (not runnable now); the triage's `fix-row5-with-bump.diff` showed exits
2 and 18 against a path dependency on mk-codec 0.6.0.

Manual (stage B, `41-mnemonic.md`): the repair exit-code row `2` (`:4388` at `36240d65`, "unrepairable (per-chunk
`RepairError`; ...") gains, at its end before ` |`: "; also an mk1 card that decodes but is invalid (for example a
depth-0 key with a parent fingerprint): `repair: error: this card is invalid (<reason>); it is read as written`
(18 when a correction was applied)". CHANGELOG line (DECIDED): "- **`repair --mk1` flags an invalid card** (exit 2,
or 18 when corrected), as `mk repair` does (mk-codec 0.6.0).

1. `41-mnemonic.md:4399-4401` (at `36240d65`), old: "`mk repair` exits `18` for a corrected card that fails mk-codec's validation. The toolkit does not run that check yet (its mk-codec predates it), so `mnemonic repair --mk1` exits `16` for that card." new: "`mnemonic repair --mk1` checks every decoded mk1 card against mk-codec's validation, as `mk repair` does: an invalid card exits `2`, or `18` when a correction was applied, with `repair: error: this card is invalid (<reason>); it is read as written`."

2. `41-mnemonic.md:4705-4708`, after "`WireVersionMismatch`)" insert "; or, with `kind` `invalid_card`, at exit `2` (`18` when corrected), an mk1 card that decodes but fails mk-codec's validation (`mk repair --json` reports that card as a warning, not in `not_a_card`)".

3. GUI `4i-repair.md:101` (`:100` in review r1): "exit `22`" becomes "exit `22`; kind `invalid_card` at exit `2` or `18` for an `mk1` card that fails validation"; `:181` row `2`: before the closing ` |` insert ", **or** an `mk1` card that decodes but is invalid (for example a depth-0 key with a parent fingerprint; `18` when a correction was applied)"."

WORDING_REVIEW: the 9.2 texts above (review r1 I2) fall under the proposed row CC1205-TK-W4, whose scope already names section 9.2.

## 10. Coverage (ruling sentence to rows)

| Ruling sentence | Rows |
|---|---|
| R9 "use `output_file::write_new_file`", "the refusal reads `--json-out PATH: already exists; ...` (exit 32)" | `tk_json_out_clobber_*_existing_file_refused` |
| R9 "an existing regular file, a live or dangling symlink, or another hard-link name of some file is refused, with nothing written and the old bytes and mode untouched" | `*_existing_file_refused`, `*_symlink_refused`, `*_dangling_symlink_refused`, `*_hard_link_refused` |
| R9 "`/dev/stdout` and `/dev/fd/N` are refused" | `tk_json_out_clobber_seed_xor_dev_stdout_refused` |
| R9 "remove `warn_if_world_readable` at the two split sites", flag rows "a new file, owner-only" | `cc1205_tk_r1_*_new_file_owner_only` (no advisory, 0600) |
| R9 "add a parent-directory `sync_all` after `persist_noclobber`" | none (no observable effect without fault injection; a review item: section 4 item 1) |
| Row 3 "one form-aware md1 decoder shared by restore and verify-bundle" | `cc1205_tk_restore_compact_md1_singlesig_matches_chunked`; existing `cli_verify_bundle_md1_template::verify_bundle_nonchunked_singlesig_template_ok` and `cli_verify_bundle_md1_template_multisig::verify_bundle_nonchunked_multisig_template_*` stay green |
| Row 4 "`reject_unused_search_address` beside `reject_unused_wallet_id`" | the five `cc1205_tk_search_address_unused_*` rows; the multisig-template address-search suites stay green |
| Row 6 "copy ms-cli `entropy_in_language`" | the four `cc1205_tk_split_ambiguous_lang_panic_*` rows |
| R11 "pin a share-distribution test in the toolkit too" | `cc1205_ms1_tk_share_one_bit_filler_symbols_uniform` |
| R10 (f) "exit 2/18 like `mk repair`" | `cc1205_tk_repair_mk1_invalid_card_clean`, `_corrected`; (a)-(e) are builder checks |

## 11. Review class and gate

Class **B** (the grading's floor: restore and verify-bundle claims; stage A changes what `restore` accepts and when
`verify-bundle` says OK), with class-A holder text (T1, T3, the advisory removal, manual). Stage B touches `Cargo.lock`
and `vendor/` and is B. `coordinator/scripts/review-class.sh` lists mr and rw paths only (its header), so it cannot place toolkit funds paths in B and
at most reports C and A here (it reads committed changes only: on the author's uncommitted scratch tree it printed "review-class: no changes since origin/master", so the builder runs it on its head); judgement overrides upward to B (its own rule).

Gate (the builder runs it once on the GREEN head; capture to a file and grep it):
`coordinator/scripts/build-gate.sh <worktree> origin/master --no-mutation` (section `[mnemonic-toolkit]`), which
includes `cargo nextest run --locked --workspace --no-fail-fast --features slip39-test-rng`, `cargo clippy -p
mnemonic-toolkit --all-targets --features slip39-test-rng -- -D warnings` and `cargo test --workspace --doc`; plus the
CI jobs this change touches, locally or as green CI on the head: `manual.yml` (`make -C docs/manual audit` with
`MNEMONIC_BIN` the GREEN build, and the `ci/doc-flag-lint.test.sh` mutation self-test), `manual-gui.yml`,
`changelog-check.yml`. The Windows lib job (`lib-cross-platform-windows`) covers the `#[cfg(unix)]` directory sync.

## 12. DECIDED (author; each wording is a proposed `design/WORDING_REVIEW.md` row, listed, not committed)

| # | Decided | Reason | WORDING_REVIEW row (proposed) |
|---|---|---|---|
| D1 | T2 `--json-out PATH: <io error>` (exit 32) | the existing `write_new_file` text with the flag passed in, as R9's signature implies | yes |
| D2 | T3 `--search-address requires a keyless multisig template md1` (exit 64) | twin of `--expect-wallet-id requires a keyless template md1`; address search exists only for multisig templates | yes |
| D3 | T5 `repair: error: this card is invalid (<e>); it is read as written`, kind `invalid_card` | the triage's GREEN text, through repair's existing NotACard line | yes |
| D4 | directory sync Unix-only; on failure exit 32, the published file stays | `std` cannot open a directory on Windows; the file holds the complete body and a re-run names it (T1) | no |
| D5 | delete `warn_if_world_readable` and its unit tests | no caller remains; dead code fails clippy `-D warnings` | no |
| D6 | reuse `derive_slot::entropy_in_language` (F-579) | the toolkit already carries the ms-cli helper; a second copy would drift | no |
| D7 | helper `restore::reassemble_any_form`, at the four sites only | the triage's name; keyed-only verify-bundle paths already dispatch | no |
| D8 | manual rows 5.1 items 1, 3, 4, 6, 7, 8 and GUI 5.2 wording | the ruling's "a new file, owner-only; an existing path is refused" plus the exact refusal | yes (one row for the set) |
| D9 | CHANGELOG subsections 5.3, 9.1 item 4, 9.2 | holder summary of the fixed defects | yes (one row for the set) |
| D10 | test file name `cli_cc1205_outputs_restore.rs`, one file for both stages; rewritten test names (section 8) | row ids in names; names say what they now assert | no |
| D11 | ms#1-tk row design (800 draws, K 2..9, all lengths, first share) | false-failure chance below 1e-9 per position; the first share is a CSPRNG defining share | no |
| D12 | no new refusal-table rows in the manual | the flag rows carry the exact refusal text | no |

Proposed WORDING_REVIEW rows (listed, not committed):

```
- **CC1205-TK-W1** (mnemonic seed-xor/slip39 split `--json-out` write failure, exit 32; crates/mnemonic-toolkit/src/output_file.rs write_new_file; FIX_cc1205_tk_outputs_restore D1; status: PROPOSED, author-decided, Claude Opus 5.5 claude-opus-5-5): > "--json-out PATH: <io error>"
- **CC1205-TK-W2** (mnemonic restore/verify-bundle unused `--search-address`, exit 64; src/cmd/restore.rs reject_unused_search_address; FIX D2; status: PROPOSED, author-decided): > "--search-address requires a keyless multisig template md1"
- **CC1205-TK-W3** (mnemonic repair --mk1 invalid card, exit 2/18, stage B; src/repair.rs; FIX D3, triage text; status: PROPOSED, author-decided): > "repair: error: this card is invalid (<e>); it is read as written"
- **CC1205-TK-W4** (manual 41-mnemonic.md and GUI manual rows of FIX sections 5.1, 5.2, 9.2; FIX D8; status: PROPOSED, author-decided): > "a new file, owner-only; an existing path is refused (exit 32, ...), and nothing is written."
- **CC1205-TK-W5** (CHANGELOG entries of FIX sections 5.3, 9.1, 9.2; FIX D9; status: PROPOSED, author-decided): > "Split `--json-out` never overwrites; compact md1 restores; unused `--search-address` refused"
```

## 13. Release and pin notes

Publishing and tagging are Brian's alone. Stage A needs no publish and no pin change; it ships in the next toolkit
release (a minor bump: holder-visible refusals added, an advisory removed). Stage B: ms-codec 0.7.1 (R11) and mk-codec
0.6.0 (crates.io stops at 0.5.0) must be published first; the toolkit then bumps `Cargo.lock` (ms) and `Cargo.toml` +
`Cargo.lock` (mk), re-vendors and runs `ci/repro/vendor-freshness.sh`. The md-codec git-rev pin (`e4b37cb1`) is
unchanged.
