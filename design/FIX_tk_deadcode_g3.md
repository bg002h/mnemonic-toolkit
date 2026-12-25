# FIX: `export-wallet --language` is hidden and ignored with a note (dead-code sweep tk-6); removal FOLLOWUPs for tk-3 and tk-7

Model: Claude Opus 5.5 (claude-opus-5-5), 2026-12-01. Small-fix track (RULES.md "Authors"). Branch
`fix/tk-deadcode-g3`, base `origin/master` `70d5e587`. This document's commit changes no production code and adds no
test file. The builder writes the code of section 4 and the tests of section 6 on the same branch.
Review r1 (`coordinator/agent-reports/rv-fix-dc-tk-1201.md`) folded by Claude Sonnet 5.5 (claude-sonnet-5-5),
2026-12-01: I1 (coordinator ruling: hide plus note now, refuse later), I2, M2, N1, N2; M1 is not folded (FOLLOWUP
`tk-export-wallet-language-arity-cases`, listed in that report).

Source: `coordinator/handoffs/dead-code-sweep-handoff-1201.md` rows tk-6 (line 64), tk-3 (line 61), tk-7 (line 65)
and the "Coordinator recommendations (12-01)" group 3 row (line 190); per-repo brief
`coordinator/briefs/author-fix-dc-tk-1201.md`. Every file:line below is at tk `70d5e587` unless marked otherwise;
mnemonic-gui citations are at gui `origin/master` `9e611a2` (pins `mnemonic-toolkit-v0.108.0`, Cargo.toml:81).
Every exit code and output line in section 7 was produced by running the binary built from `70d5e587`
(`cargo build --locked`, dev profile), and by the same tree with the prototype of sections 3.1-3.3 applied (patch
`/scratch/cache/tk-dc-g3-red/proto-note.patch`, not committed). Runner `/scratch/cache/tk-dc-g3-red/runs.sh <binary>`;
logs `master.log` and `proto-note.log` in the same directory.

## 1. Items and whether they still hold

| Item | State at `70d5e587` | Evidence | In this FIX |
|---|---|---|---|
| tk-6 `export-wallet --language` parsed and ignored | STILL OPEN | `crates/mnemonic-toolkit/src/cmd/export_wallet.rs:326-328` (`/// Ignored (watch-only); kept for slot parser symmetry.` `#[arg(long)]` `pub language: Option<CliLanguage>`); passed on at `:718` | Code fix, sections 2-6 |
| tk-3 `--accept-search-time` deprecated and ignored, no removal owner | STILL OPEN | `cmd/verify_bundle.rs:172-178`, `cmd/restore.rs:230-236`, `permutation_search.rs:53-54, :63, :83, :89`; no FOLLOWUPS line owns removal (section 9) | FOLLOWUP line only (section 9). The GUI help fix (tk-3g) is in the gui FIX. |
| tk-7 `seedqr decode --digits` deprecated since v0.31.6, no removal owner | STILL OPEN | `cmd/seedqr.rs:55-60`; `design/FOLLOWUPS.md:3887` (status of `seedqr-digits-from-input-unification`) ends "`--digits` removal tracked as a future cycle (no slug filed yet ...)" | FOLLOWUP line only (section 9) |

### 1.1 What `--language` does today (it is not quite "ignored")

The value is passed to `crate::cmd::bundle::resolve_slots` (`export_wallet.rs:713-721`). It is read there for
`phrase`/`seedqr` (`bundle.rs:839`), `entropy` (`bundle.rs:949`) and `ms1` (`bundle.rs:998`) slots. The pre-resolve
watch-only validator `validate_watch_only` (`wallet_export/mod.rs:96-110`, called at `export_wallet.rs:564`) refuses
`phrase`, `seedqr`, `entropy`, `xprv` and `wif` before that, but not `ms1`. So the one observable effect of
`--language` is on an `@N.ms1=` slot: a mnem-kind ms1 whose wire language disagrees with `--language` is refused as
`SlotInputViolation` `language-conflict` (`slot_ms1.rs:59-70`) instead of the `ExportWalletSecretInput` refusal the
post-resolve check (`wallet_export/mod.rs:119-124`) gives without the flag. Both are exit 2; nothing is written in
either case (rows R5, R6). The flag never changes an exported file (rows R1, R2). The ms1 fast-path gap is filed as a
separate FOLLOWUP (section 9, line 3); this FIX does not change it.

## 2. Decision (tk-6)

**DECIDED (coordinator, 2026-12-01): hide and accept with a stderr note in this release; refuse in a later release (FOLLOWUP
tk-export-wallet-language-refusal, section 9).** The rule (brief): a holder-visible flag that does nothing must not look like it does
something; prefer hide-and-accept-with-a-stderr-note if scripts may pass it, else hide-and-refuse. Searched at
`70d5e587` for `export-wallet` invocations carrying `--language` in the toolkit manual (`docs/manual/`, `docs/manual-gui/`
transcripts and tutorial), the test suite (`crates/mnemonic-toolkit/tests/`), `scripts/` and the installers
(`scripts/install.sh` and friends): none in searchable text. The tutorial PNG below shows the flag. `grep -rn -E "export-wallet[^|]*--language" .` over the whole tree
(agent reports excluded) hits one line, `design/IMPLEMENTATION_PLAN_tutorial_surfaced_fixes_batch.md:106`, a GUI
snapshot command that does not pass the flag to export-wallet; the multi-line test-argv search
(`grep -rn -A25 '"export-wallet"' crates/` piped to `grep -- --language`) hits nothing. The repo has no
`examples/` directory. But the GUI form sends `--language english` on every export-wallet run (Dropdown, no
default, first value emitted: gui `src/form/flag_defaults.rs:30-32`, `src/form/invocation.rs:111-114, :622-627`;
the tutorial argv in `tests/snapshots/tutorial/tut-j4-21-nums-export-run.png`), the GUI runs the `mnemonic` on
PATH, and the installer must pair this release with a GUI pinned below it (`install-pin-check.yml`). So scripts and
the GUI pass it, and the note branch applies until `scripts/install.sh` pins a mnemonic-gui release that has
dropped the flag (5.1).

Holder-visible behaviour after the fix:

1. `mnemonic export-wallet --help` no longer lists `--language`.
2. `mnemonic gui-schema` no longer lists `--language` under `export-wallet`.
3. `mnemonic export-wallet ... --language <ANY VALUE> ...` writes the one stderr
   line of section 3.2 first and otherwise runs exactly as without the flag (same stdout, exit code and files).
4. Every run without `--language` is byte-identical to today (rows R1, R6, R8).

DECIDED (each one line of reason):
- D1 Hidden, still parsed, then noted (not deleted from clap). Reason: deleting the arg gives clap's generic
  "unexpected argument" error and fails every caller that still passes it (the GUI form sends it on every run);
  the note keeps them running and gives the reason and the fix in one line.
- D2 The hidden arg's type becomes `Option<String>` (was `Option<CliLanguage>`). Reason: `--language klingon` and
  `--language english` must get the same note, not a clap value-enum error for one and ours for the other.
- D3 The note is a `note: ` line on stderr, exit code unchanged.
  Reason: the GUI form and copied GUI commands carry the flag until the installer pins a GUI without it (section 2).
- D4 Merged into D3 by review r1 (the note text is section 3.2); D5 to D8 keep their numbers.
- D5 `mnemonic gui-schema` skips hidden subcommand-local args (`arg.is_hide_set()`), as mk-cli does
  (`mnemonic-key` `crates/mk-cli/src/cmd/gui_schema.rs:82-86`@`e46c208`: "A hidden arg is not part of the CLI's
  surface, and the schema is the GUI's mirror of that surface (same rule as ms-cli's)"). Reason: without it the hidden
  flag stays in the gui-schema JSON, `schema_mirror` forces the GUI to keep it, and the GUI would offer a flag its
  CLI ignores. The toolkit has no other hidden arg at `70d5e587` (`grep -rn 'hide' crates/mnemonic-toolkit/src`:
  no `hide = true`), so the JSON changes only by this one flag (row R4). Subcommand filtering is unchanged (the
  comment at `tests/cli_gui_schema.rs:81-83` about subcommands stays true).
- D6 `resolve_slots` gets `None` for its language argument at `export_wallet.rs:718`. Reason: the flag is ignored,
  so its value must not reach `resolve_slots` (the ms1 `language-conflict` refusal of section 1.1 goes with it: row R5
  then gives R6's error); passing the literal keeps the call site honest.
- D7 The historical cycle spec `design/SPEC_export_wallet_v0_8.md:24` (Status DRAFT, v0.8 grammar, still says
  `--template`) is not edited. Reason: cycle specs record their cycle; this FIX is the spec delta of record.
- D8 Release class: the toolkit release carrying this is a MINOR. Reason: hiding the flag from --help and gui-schema changes the GUI-facing surface; the
  refusal, the breaking step, is its own later MINOR.

## 3. Spec and holder-visible text delta (tk-6)

### 3.1 Help text (`crates/mnemonic-toolkit/src/cmd/export_wallet.rs:326-328`)

Old:

    /// Ignored (watch-only); kept for slot parser symmetry.
    #[arg(long)]
    pub language: Option<CliLanguage>,

New (doc comment is not shown in `--help` because the arg is hidden; it is kept for readers of the code):

    /// Hidden and ignored with a note (dead-code sweep tk-6): export-wallet
    /// reads only public keys, so no wordlist applies. Parsed only so `run`
    /// can write the note; any value is accepted (a later release refuses it).
    #[arg(long, hide = true, value_name = "LANGUAGE")]
    pub language: Option<String>,

The `use crate::language::CliLanguage;` at `export_wallet.rs:42` goes if nothing else in the file uses it
(`grep -c CliLanguage` = 2 at `70d5e587`: the `use` and this field, so it goes).

### 3.2 The note (new; `run`, first statement after the opening comment at `export_wallet.rs:549-550`)

When `args.language` is set (any value), `run` writes this one line to stderr with `writeln!` and goes on:

    note: export-wallet ignores --language: it reads only public keys, so no wordlist applies. Drop --language; a later release refuses it.

### 3.3 gui-schema (`crates/mnemonic-toolkit/src/cmd/gui_schema.rs:1077`)

In `for arg in sub.get_arguments() {`, a hidden subcommand-local arg is skipped before the positional/flag split
(D5), in the emit loop only. The `local_ids` set at `:1068-1074` is left as is (not filtered by `is_hide_set()`), so
the global/local disjointness guard still sees hidden local args. The global-args pass (`:1112-1114`) is not
filtered; no global is hidden today.

### 3.4 Manual ch. 41 (`docs/manual/src/40-cli-reference/41-mnemonic.md:1531`, carried by the tk build PR)

Old row (deleted, no replacement row; the manual lint's reverse direction refuses a row for a flag absent from
`--help`, `docs/manual/tests/lint.sh:102-107`):

    | `--language <LANGUAGE>` | ignored (watch-only); accepted for slot-parser symmetry |

New paragraph, added after the flag table (the table ends at `:1547`; insert at the blank line `:1548`, with a blank line
on each side), before the heading `### Reviewed sanity opt-out (\`--allow\`)` at `:1549`:

    `--language` is ignored and no longer listed: export-wallet reads only public
    keys, so no wordlist applies. A run that passes it prints a note; a later release refuses it, so drop it.

### 3.5 CHANGELOG (builder, next MINOR entry)

    - **`export-wallet --language` is hidden and ignored with a note.** export-wallet reads
      only public keys, so no wordlist applies. `--help` and `gui-schema` no longer list it; a run that passes it prints
      `note: export-wallet ignores --language: ...`. A later release refuses it. (dead-code sweep tk-6)
    - **`gui-schema` omits hidden subcommand-local args**, as mk-cli and ms-cli do.

## 4. Build steps (builder, in this order)

1. Write the tests of section 6 (new file); run them on the unchanged tree; see T1-T5 and T8 fail for the reasons in
   section 7 and T6, T7 pass.
2. `export_wallet.rs`: the field of 3.1, the note of 3.2, D6, drop the unused `use` (3.1).
3. `gui_schema.rs`: 3.3 (skip hidden args in the emit loop only; leave `local_ids` unfiltered).
4. Manual ch. 41: 3.4. CHANGELOG: 3.5.
5. Run section 6 green; run the gate (section 8).

## 5. Lockstep (other repos; exact old/new)

### 5.1 GUI schema mirror (mnemonic-gui `src/schema/mnemonic.rs:1798-1806`@`9e611a2`)

Old (deleted whole, no replacement):

        FlagSchema {
            name: "--language",
            kind: FlagKind::Dropdown(LANGUAGES),
            required: false,
            repeating: false,
            help: "Ignored (watch-only); kept for slot-parser symmetry.",
            secret: false,
            default_value: None,
            global: false,
        },

When: in the first GUI repin to a toolkit release at or after the one carrying this FIX, in the same commit as
the pin bump (the GUI's `schema_mirror` test fails on the repin otherwise; before it, the GUI keeps sending the flag
and the toolkit of this FIX accepts it with the note of 3.2). Not in the in-progress v0.109.0 repin (v0.109.0 does
not carry this FIX). The GUI form snapshot `tests/snapshots/forms/mnemonic-export-wallet.png` and the 18
tutorial snapshots of the nine export-wallet steps (`tests/tutorial/manifest.rs` :237, :240, :292, :295, :315, :318,
:331, :334, :353; each step's `-form.png` and `-run.png` under `tests/snapshots/tutorial/`) lose the row (and the
`--language english` argv token) and are re-pinned in that PR.

### 5.2 GUI manual (mnemonic-toolkit `docs/manual-gui/src/40-mnemonic/45-export-wallet.md`@`70d5e587`)

Deleted: the outline line `:28`

    - [`--language`](#mnemonic-export-wallet-language) — BIP-39 wordlist (ignored; kept for slot-parser symmetry)

and the whole section `:201-262` (from `## \`--language\` {#mnemonic-export-wallet-language}` through the
`### \`spanish\`` subsection and its "See ..." line, up to but not including `## \`--account\``). No replacement: the GUI no longer shows the flag. In
the same PR: delete the line ``[`--language`](#mnemonic-export-wallet-language) ·`` at
`src/90-appendices/92-flag-index.md:78`; in `src/90-appendices/93-dropdown-reference.md:56` the line
`` `export-wallet` / `derive-child` / `final-word` / `` becomes `` `derive-child` / `final-word` / ``; regenerate `transcripts/gui/mnemonic-export-wallet.gui` and
`tests/expected_gui_schema_inventory.json` from the pinned GUI; byte-copy `figures/gui/mnemonic-export-wallet.png`
and the 18 tutorial PNGs of 5.1 into `figures/gui/` and `figures/tutorial/`. When: the manual-gui repin to the
mnemonic-gui release of 5.1 (manual-gui keeps anchor parity with the GUI schema at its `pinned-upstream.toml` tag),
carried in that repin's toolkit PR.

## 6. Tests that change

New file `crates/mnemonic-toolkit/tests/cli_export_wallet_language_ignored_with_note.rs` (signet data only; the tpub,
fingerprint and ms1 of section 7):

| Test | Asserts |
|---|---|
| T1 `export_wallet_language_ignored_with_note_exit0` | row R2's command: exit 0, stdout == R1's stdout, stderr == the 3.2 line + "\n" + R1's stderr |
| T2 `export_wallet_language_any_value_ignored_with_note` | row R3's command (`--language klingon`): same as T1 |
| T3 `export_wallet_language_ignored_with_note_before_from_import_json` | row R9's command: exit 32, stderr == the 3.2 line + "\n" + R9's error line + "\n" |
| T4 `export_wallet_help_omits_language` | `export-wallet --help` stdout does not contain `--language` (row R10) |
| T5 `gui_schema_export_wallet_omits_language` | `gui-schema` JSON: no flag named `--language` under subcommand `export-wallet` (row R4); `bundle` still has `--language` |
| T6 `export_wallet_without_language_unchanged` | row R1's command: exit 0, stdout == R1's pasted stdout |
| T7 `export_wallet_ms1_mnem_slot_refused_secret_input` | row R6's command: exit 2, stdout empty, the only stderr line starting `error: ` is R6's (pins today's refusal; unchanged). The argv-secret warning block before it is not pinned here. |
| T8 `export_wallet_ms1_mnem_slot_with_language_refused_exit64` | row R5's command: exit 2, stdout empty, the only stderr line starting `error: ` is R6's (D6: the flag no longer reaches `resolve_slots`; before the fix: `language-conflict`) |

RED before the fix: T1-T5 and T8 (reasons in section 7). Green before and after: T6, T7.

Existing tests: none change. No test passes `--language` to export-wallet (searched `crates/mnemonic-toolkit/tests/`,
section 2). `src/secrets.rs:122` lists `--language` as a non-secret flag name generally; unchanged.
`tests/cli_gui_schema.rs` asserts subcommand names only; unchanged.

## 7. RED rows (run on `origin/master` `70d5e587`)

Data (signet only): `abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about`,
fingerprint `73c5da0a`, its `m/84'/1'/0'` tpub (from `mnemonic convert --from phrase=- --to xpub --to fingerprint
--network signet --scheme bip84` on the same binary):
`tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M`.
The mnem-kind (Japanese) ms1 `ms10entrsqgqszqgpqyqszqgpqyqszqgpqyqsz8ecw5r9pj3pk3` is test entropy `01` x 16, from
`ms encode --phrase - --language japanese` (and identical to the card `mnemonic bundle --language japanese` emits).

`BASE` = `mnemonic export-wallet --scheme bip84 --network signet --format descriptor --slot @0.xpub=<tpub> --slot
@0.fingerprint=73c5da0a --slot "@0.path=m/84'/1'/0'"`.

| Row | Command | Today (`70d5e587`) | After the fix (prototype) | Role |
|---|---|---|---|---|
| R1 | `BASE` | exit 0, the descriptor below, stderr `note: ...` | identical | stays green (T6) |
| R2 | `BASE --language japanese` | exit 0, same stdout and stderr as R1 (the flag does nothing) | exit 0, stdout == R1's, stderr = the 3.2 line, then R1's stderr line | RED (T1): fails today because stderr lacks the 3.2 line |
| R3 | `BASE --language klingon` | exit 64, clap value-enum error (4 lines below) | exit 0, same as R2 | RED (T2): fails today on exit 64 and the stderr text |
| R4 | `mnemonic gui-schema`, export-wallet and bundle flag names | `bundle True`, `export-wallet True` | `bundle True`, `export-wallet False`; and the whole JSON equals today's minus that one flag object (checked by script) | RED (T5): fails today because export-wallet lists it |
| R5 | export-wallet bip84 signet descriptor, `--slot "@0.ms1=<ms1>" --language english` | exit 2, `error: slot @0.ms1= carries wordlist language Japanese but --language English was supplied; ...` | exit 2, only `error:` line = R6's (D6) | RED (T8): fails today on the `error:` line text (`language-conflict`) |
| R6 | the R5 command without `--language` | exit 2, `error: mnemonic export-wallet is watch-only by definition; ...` | identical | stays green (T7) |
| R8 | `BASE --taproot-internal-key nums` | exit 64, `error: --taproot-internal-key applies only to --scheme tr-multi-a / tr-sortedmulti-a` | identical | control: an existing `Usage` refusal, unchanged |
| R9 | `mnemonic export-wallet --from-import-json /nonexistent-tk-dc-g3/envelope.json --network signet --language english` | exit 32, `error: --from-import-json: read ...: No such file or directory (os error 2)` | exit 32, stderr = the 3.2 line, then R9's error line | RED (T3): fails today because stderr lacks the 3.2 line |
| R10 | `mnemonic export-wallet --help \| grep -c -- --language` | `1` | `0` | RED (T4) |

R5 and R6 put the ms1 on argv: export-wallet has no stdin channel for it (`@0.ms1=-` is read as an empty value:
`error: ms1 string length 0 not in v0.1 set [50, 56, 62, 69, 75]`). The argv-secret warning block those runs print
before the `error:` line is the same today and after; the runner prints only the `error:` lines for them.

`master.log` (today), verbatim:

```text
== R1
exit=0
stdout:
wpkh([73c5da0a/84'/1'/0']tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M/<0;1>/*)#gwycrcrh
stderr:
note: stdout is watch-only — public keys only, cannot spend
== R2
exit=0
stdout:
wpkh([73c5da0a/84'/1'/0']tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M/<0;1>/*)#gwycrcrh
stderr:
note: stdout is watch-only — public keys only, cannot spend
== R3
exit=64
stdout:
stderr:
error: argument 15 (7 characters) is not a value mnemonic accepts for '--language <LANGUAGE>'
  [possible values: english, simplifiedchinese, traditionalchinese, czech, french, italian, japanese, korean, portuguese, spanish]

For more information, try '--help'.
== R4
bundle True
export-wallet True
== R5
exit=2
stdout bytes: 0
stderr error lines:
error: slot @0.ms1= carries wordlist language Japanese but --language English was supplied; omit --language or set it to Japanese
== R6
exit=2
stdout bytes: 0
stderr error lines:
error: mnemonic export-wallet is watch-only by definition; supply only xpub/fingerprint/path slots. To produce an artifact that includes secret material, use 'mnemonic bundle'.
== R8
exit=64
stdout:
stderr:
error: --taproot-internal-key applies only to --scheme tr-multi-a / tr-sortedmulti-a
== R9
exit=32
stdout:
stderr:
error: --from-import-json: read /nonexistent-tk-dc-g3/envelope.json: No such file or directory (os error 2)
== R10
1
grep-exit=0
```

`diff master.log proto-note.log` (the prototype changes exactly the rows above and nothing else):

```text
11a12
> note: export-wallet ignores --language: it reads only public keys, so no wordlist applies. Drop --language; a later release refuses it.
14c15
< exit=64
---
> exit=0
15a17
> wpkh([73c5da0a/84'/1'/0']tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M/<0;1>/*)#gwycrcrh
17,20c19,20
< error: argument 15 (7 characters) is not a value mnemonic accepts for '--language <LANGUAGE>'
<   [possible values: english, simplifiedchinese, traditionalchinese, czech, french, italian, japanese, korean, portuguese, spanish]
< 
< For more information, try '--help'.
---
> note: export-wallet ignores --language: it reads only public keys, so no wordlist applies. Drop --language; a later release refuses it.
> note: stdout is watch-only — public keys only, cannot spend
23c23
< export-wallet True
---
> export-wallet False
28c28
< error: slot @0.ms1= carries wordlist language Japanese but --language English was supplied; omit --language or set it to Japanese
---
> error: mnemonic export-wallet is watch-only by definition; supply only xpub/fingerprint/path slots. To produce an artifact that includes secret material, use 'mnemonic bundle'.
42a43
> note: export-wallet ignores --language: it reads only public keys, so no wordlist applies. Drop --language; a later release refuses it.
45,46c46,47
< 1
< grep-exit=0
---
> 0
> grep-exit=1
```

Prototype check beyond the rows: the prototype builds with 0 warnings; the `gui-schema` JSON of the prototype equals
today's minus the one export-wallet `--language` flag object (checked by script; the `local_ids` set is unfiltered, M2); the full `cargo nextest run --locked -p
mnemonic-toolkit` result on it is in section 7.1.

### 7.1 Existing tests on the prototype

`cargo nextest run --locked --build-jobs 6 -j 6 -p mnemonic-toolkit --no-fail-fast` on `70d5e587` plus the
prototype (log `/scratch/cache/tk-dc-g3-red/nextest-proto-note.log`): `Summary [  48.497s] 5084 tests run: 5084 passed,
31 skipped`, exit 0. So no existing toolkit test depends on the flag or on gui-schema emitting a hidden arg (section 6
"Existing tests: none change" is measured, not assumed).

Not covered by this run: the manual lint (`make -C docs/manual lint`, needs the four binaries; it would fail on the
prototype until the 3.4 row deletion, by design), the mutation self-tests, and every mnemonic-gui and manual-gui test.
The builder's gate (section 8) covers them for the toolkit; section 5's PRs cover the rest.

## 8. Gate

Full toolkit CI on the final head (RULES.md "Builds and tests"): every job of `.github/workflows/` including the
manual job (`make -C docs/manual lint` with the four binaries) and the mutation self-tests. The builder records the
`gate-receipt.sh check` exit on the head. The GUI and manual-gui changes of section 5 ride their own repin PRs and
their own gates.

## 9. Proposed FOLLOWUPS lines (listed, not committed; dedup done)

Dedup: `grep -n -i "accept-search-time\|--digits\|SEARCH_CEILING\|MAX_SEARCH_THREADS\|export-wallet.*language"
design/FOLLOWUPS.md` at `70d5e587`. Found: `tk-allow-prefix-override-flags` (`:7142`, plans to RENAME
`--accept-search-time` to the `--allow-` prefix); `passphrase-search-has-no-candidate-generator` (`:5106`, `:5125`)
and `no-passphrase-search-against-an-address` (`:5134`, `:5157`), which plan to reuse "the ceiling +
`--accept-search-time`" (the ceiling was retired in v0.99.0); `seedqr-digits-from-input-unification` (`:3881-3887`,
resolved, leaves `--digits` removal unowned). None owns either removal.

Each line is one record (`coordinator/docs/followups-format.md`); the coordinator direct-pushes them. The fourth line is
the two-step's second step (review r1 I1, coordinator ruling 2026-12-01).

    - [tk-accept-search-time-removal] status=open grade=M kind=ux owner=none filed=2026-12-01 src=coordinator/handoffs/dead-code-sweep-handoff-1201.md#tk-3 refs=tk-allow-prefix-override-flags,passphrase-search-has-no-candidate-generator,no-passphrase-search-against-an-address repo=tk :: Remove --accept-search-time from verify-bundle (cmd/verify_bundle.rs:172-178@70d5e587) and restore (cmd/restore.rs:230-236, :1634-1636, :1974, :2833, :2902, :3056-3080, :3135, :3159@70d5e587), DEPRECATED and IGNORED since v0.99.0 (it still parses its duration when a search runs), with its dead items: SEARCH_CEILING (permutation_search.rs:63), SearchError::SearchTimeExceedsCeiling (:83) and ::AcceptSearchTimeTooLow (:89) with their Display arms (:114-123) and the restore.rs:3111 arm, the ignored cap_decision parameter (:457, :486), deprecated MAX_SEARCH_THREADS (:53-54) and the tests that use them (:2133, :2204-2209). The same release updates manual ch. 41 (docs/manual/src/40-cli-reference/41-mnemonic.md), the GUI mirror (mnemonic-gui src/schema/mnemonic.rs, in the repin to that release) and manual-gui. Supersedes the rename of this flag in tk-allow-prefix-override-flags; the two passphrase-search lines that plan to reuse the ceiling must drop that plan.
    - [tk-seedqr-decode-digits-removal] status=open grade=M kind=ux owner=none filed=2026-12-01 src=coordinator/handoffs/dead-code-sweep-handoff-1201.md#tk-7 refs=seedqr-digits-from-input-unification repo=tk :: Remove seedqr decode --digits (cmd/seedqr.rs:55-60, its branch and notice at :141-160, and the :147 error text that names it, @70d5e587), deprecated since v0.31.6 in favour of --from seedqr= (stderr deprecation notice; design/FOLLOWUPS.md:3887 left removal to a future cycle with no slug): delete the arg, its notice, the --digits half of the :147 message and its tests; the same release updates manual ch. 41, the GUI mirror (mnemonic-gui src/schema/mnemonic.rs SEEDQR_DECODE_FLAGS, in the repin to that release) and manual-gui.
    - [tk-export-wallet-ms1-slot-fast-path] status=open grade=N kind=secret owner=none filed=2026-12-01 src=design/FIX_tk_deadcode_g3.md#1-1 repo=tk :: export-wallet's pre-resolve watch-only validator (wallet_export/mod.rs:96-110@70d5e587) refuses phrase, seedqr, entropy, xprv and wif slots but not ms1, so an @N.ms1= secret is decoded (slot_ms1.rs:37) and held in a Zeroizing buffer before the post-resolve check refuses it (same ExportWalletSecretInput, exit 2, nothing printed); the argv warning for that run says "It was not taken as ms1 input" though it was decoded. Add SlotSubkey::Ms1 to the fast path, and ms1 to manual ch. 41's export-wallet subkey list (41-mnemonic.md:1533 omits it).
    - [tk-export-wallet-language-refusal] status=open grade=M kind=ux owner=none filed=2026-12-01 src=coordinator/agent-reports/rv-fix-dc-tk-1201.md#i1 repo=tk :: Turn export-wallet's hidden --language note (FIX_tk_deadcode_g3 3.2) into a refusal (ToolkitError::Usage, exit 64: "export-wallet does not take --language: it reads only public keys, so no wordlist applies. Remove --language and run again."), in the first toolkit release whose scripts/install.sh pins a mnemonic-gui release that has dropped the export-wallet --language row; update manual ch. 41's paragraph and CHANGELOG in the same release.

The third line (the ms1 fast path) is `kind=secret`: per the format, it also needs a row in `coordinator/status/secret-criticals.md`
(the coordinator writes it).


## 10. Review class

Build PR: **A** (holder-facing text). It adds a printed note and changes `--help`, the gui-schema JSON and manual ch. 41.
`coordinator/scripts/review-class.sh` path lists are mr/rw paths; for this tk diff they place `docs/manual/` in A and
`crates/mnemonic-toolkit/src/cmd/*.rs` in C; the highest is A. No funds path: no exported file changes (rows R1, R6).
Measured: `review-class.sh` on a throwaway commit of the prototype plus the 3.4 row deletion (branch deleted after)
printed `A holder-facing text (1 files): docs/manual/src/40-cli-reference/41-mnemonic.md`, `C other production (2
files): crates/mnemonic-toolkit/src/cmd/export_wallet.rs, crates/mnemonic-toolkit/src/cmd/gui_schema.rs` and `REVIEW:
s1 Opus executed advice review (real signet kits, every card type the text reaches, run every printed command); s2
Sonnet tests-can-fail against mutation-gate survivors.` This document's own commit is D (docs only; the script prints
`D tests/docs/evidence (1 files)`).

## 11. STOPs

None.
