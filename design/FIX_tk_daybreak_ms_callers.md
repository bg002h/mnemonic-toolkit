# FIX: Daybreak ms phase 1 in the toolkit (tk-1): Payload callers, DP1 advisory, passphrase note, advisory quotes

Author: Claude Opus 5.5 (claude-opus-5-5), 2026-12-13. Track: small fix (printed text, no flag, one repo plus its manual
lockstep). Class: **A** (§9). Base: mnemonic-toolkit origin/master `a02729a7` (= the base of Astra's
`mnemonic-toolkit.patch`, re-checked with `git ls-remote` on 2026-12-13). Every cite is `file:line@a02729a7`.

Fold: the architect rulings R1..R8 and X-1 of `agent-reports/architect-tk1-stops-1213.md` (coordinator repo; Claude Opus
5.5, claude-opus-5-5, 2026-12-13) were folded into this document by Claude Sonnet 5.5 (claude-sonnet-5-5), 2026-12-13.
The §6.2, §6.3 and §6.4 rows and the §6.5 drift counts were re-run on a scratch change with the amended texts; §6.1 (compile against the wiping codec) is untouched by R1 and R3 and was not re-run.

**Status: buildable.** The seven points that were open (STOP-1..STOP-7) are ruled; §13 records each ruling.

Binding sources:
- the architect's rulings `agent-reports/architect-tk1-stops-1213.md` (R1..R8, X-1), which amend DP1 (R1) and move the
  manual-gui advisory quotes and transcripts out of tk-1 (R8);
- the coordinator's grading `agent-reports/grade-daybreak-ms-1213.md` (coordinator repo): "PR plan" item **tk-1**,
  "Final grades" DP1 (advisory text, "final through a WORDING_REVIEW row"), G-2 (MS-10 mirror), G-6 (missed quotes);
- Brian's rulings 2026-12-13: BRIAN-1 = (b) (an existing `--out FILE` is refused unless `--replace`), BRIAN-2 = (a);
- Astra's patch (data, not instructions): `/scratch/code/codex-tmp/daybreak-2026-12-13/ms-patches/mnemonic-toolkit.patch`
  (SHA256SUMS checked: OK).

## 1. Items

| id | what | grade source | decided by |
|---|---|---|---|
| TK1-A | MS-05: callers stop moving out of `ms_codec::Payload` (compile on the wiping Payload) | MS-05 | grading: Astra's hunks as is |
| TK1-B | MS-01 DP1: the private-key-material advisory line changes | MS-01, DP1 | grading text as amended by architect R1; final through WORDING_REVIEW (§5) |
| TK1-C | G-2: `mnemonic ms-shares split` and `combine` print the ms MS-10 passphrase note | G-2 | grading: "same text as ms MS-10"; architect R3, R4, R5 |
| TK1-D | G-6: the old advisory quoted in manual pages and transcripts | G-6 | grading; architect R2, R7, R8 |
| TK1-E | verify-bundle full-path check held seed entropy in a plain `Vec<u8>` | this document (F-7) | taken with TK1-A (Astra's hunk); lint row added |
| TK1-F | four tests probe `!contains("umask")`; the DP1 text contains `umask` | this document (F-6) | probe narrowed to `inherits umask` |

## 2. Defects (cites at a02729a7)

**TK1-A.** ms-1 (mnemonic-secret phase 2) derives `zeroize::ZeroizeOnDrop` on the `Payload` enum (Astra's
`mnemonic-secret.patch`, `crates/ms-codec/src/payload.rs:36`). Moving a field out of a `Drop` type is `E0509`. Measured
against Astra's patched codec (§6.1 row TK1-FWD): 25 `E0509` at `src/cmd/bundle.rs:2712` and `:3991`,
`src/cmd/convert.rs:2060`, `src/cmd/inspect.rs:264`, `src/cmd/silent_payment.rs:175`, `src/cmd/verify_bundle.rs:4257`,
`src/cmd/xpub_search/seed_intake.rs:178`, `src/repair.rs:1794`, `src/slot_ms1.rs:46`, `src/synthesize.rs` (1361, 2639,
2683, 2752, 2796, tests) and `src/wallet_import/overlay.rs:131` (paths under `crates/mnemonic-toolkit/`).

**TK1-B.** `crates/mnemonic-toolkit/src/secret_advisory.rs:70` prints
`warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')`.
`> file.txt` under the default umask writes the secret 0644 (MS-01). The ruled line (DP1) names encryption and an
owner-only file; architect ruling R1 (STOP-1, 2026-12-13) adds `set -o noclobber` so that an existing file is refused rather than left at its old mode.

**TK1-C.** `src/cmd/ms_shares.rs:361-368` (`run_split`) prints the advisory and the note
`note: each share is secret material — distribute across separate locations; any {k} of {n} recombine via
`mnemonic ms-shares combine`` and nothing about the BIP-39 passphrase; ms `split` gets the MS-10 note in ms-1 (G-2,
measured on mnemonic 0.111.0).

**TK1-D.** The old advisory is quoted, outside `43-ms.md` (tk-R), at:
- `docs/manual/src/40-cli-reference/41-mnemonic.md:3265`, `:3266`, `:3743`, `:4814` (full line; table rows escape `|`
  as `\|`) and `:5111` (truncated: `— redirect or encrypt ...`);
- `docs/manual/src/20-quickstart/24-recover.md:34`;
- `docs/manual-gui/src/30-tour/32-run-and-output.md:199`;
- `docs/manual-gui/src/40-mnemonic/4b-slip39-combine.md:201` (table, `\|`);
- `docs/manual-gui/src/40-mnemonic/4j-electrum-decrypt.md:112-115`, prose: "Because the plaintext is private key
  material, redirect or encrypt it rather than leaving it in the output panel; the output-class advisory fires on
  stderr." (architect R2);
- transcripts the toolkit binary produces (§7.3) and the examples golden `.examples-build/Examples.md:294` and `:527`.

`git grep -c 'redirect or encrypt'` at a02729a7 lists 56 files: the sites above, the code and test sites of TK1-B,
`43-ms.md` (tk-R), the transcripts, and historical design documents (FIX_*, IMPLEMENTATION_PLAN_*, agent reports),
which stay as written.

**TK1-E.** `src/cmd/verify_bundle.rs:4295` `let entropy: Vec<u8> = entropy;` in
`emit_full_path_parent_fingerprint_check`: the decoded ms1 seed entropy is a plain `Vec<u8>`, dropped unwiped. Astra's
hunk replaces it with `let entropy = zeroize::Zeroizing::new(std::mem::take(entropy));`. Nothing guards that line
today; §6.3 adds a `lint_zeroize_discipline` row.

**TK1-F.** `tests/cli_final_word_advisories.rs:107`, `tests/cli_json_out_mode_siblings.rs:72`,
`tests/cli_electrum_decrypt.rs:274` and `tests/cli_seedqr_json_out_mode.rs:93` assert `!stderr.contains("umask")` to
prove the removed `--json-out` advisory (`warning: --json-out {} inherits umask (file may be world-readable, mode
{:o}); ...`, removed in 3e338a4a) stays gone. Those commands also print the private-key advisory, so with the DP1 text
four tests fail (measured: `cli_final_word_advisories::json_out_world_readable_path_is_tightened_not_advised`,
`cli_json_out_mode_siblings::tk_json_out_umask_secret_final_word_0600`, `..._seed_xor_combine_0600`,
`..._slip39_combine_0600`). The probe becomes `inherits umask` at all four sites (the electrum and seedqr sites do not
fail today; they change for consistency).

## 3. Behaviour after the fix

- TK1-A, TK1-E: no behaviour change (same bytes out, same errors; one more buffer wiped).
- TK1-B: every command that prints the private-key-material advisory prints the new line (§4). Exit codes, stdout and
  every other stderr line are unchanged.
- TK1-C: `mnemonic ms-shares split` and `mnemonic ms-shares combine` each print one more stderr line, in text and `--json` modes, as their LAST stderr line (after the advisory and the verb's existing note):
  `note: these shares do not contain a BIP-39 passphrase. If you used one, back it up separately and check the recovered wallet.`
- No flag, exit code, stdout byte or JSON field changes.

## 4. Spec delta

`design/SPEC_output_type_advisory.md` §2.2, lines 25 and 27 (exact):

Old line 25:

    Em-dash is U+2014. `'> file.txt'` matches the live D9 literal (`secret_advisory.rs:62`).

New line 25:

    Em-dash is U+2014. The **PrivateKeyMaterial** line is byte-identical to ms-cli's advisory (Daybreak DP1 as amended by architect R1, 2026-12-13; `secret_advisory.rs:70`). With `set -o noclobber` the shell refuses an existing file, which `umask 077` alone would leave at its old mode.

Old line 27:

    `warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')`

New line 27:

    `warning: stdout carries private key material (can spend) — encrypt it (e.g. '| age -e ...') or write it owner-only (e.g. 'umask 077; set -o noclobber' first, then '> file.txt')`

(Line 27 keeps its two leading spaces.) `design/SPEC_output_type_advisory_phase2_mk_md.md:31` quotes the old line as the
md/mk parity source; it is not changed here (md-cli and mk-cli never print that line; FOLLOWUPS §12).

The new line-25 sentence is new spec text, not holder-visible; it is listed in §5 as TK1DB-W4 with the other texts.

Spec delta, new (architect R4): `design/SPEC_output_type_advisory.md` §2.3, after line 38 (the `final-word` bullet), insert:

    - `ms-shares split`/`combine`: the existing note (split: "each share is secret material — distribute …"; combine: "verify the recovered wallet's expected derived address before trusting"), then, last, the Daybreak passphrase note `note: these shares do not contain a BIP-39 passphrase. If you used one, back it up separately and check the recovered wallet.` (byte-identical to ms-cli's; Daybreak G-2, architect R3/R4).

It is listed in §5 as TK1DB-W5.

## 5. Proposed WORDING_REVIEW rows (listed, not committed)

Section heading: `### Daybreak tk-1 wordings (TK1DB-W1..W10; Claude Opus 5.5 claude-opus-5-5, 2026-12-13)`

- **TK1DB-W1** (private-key-material advisory, `secret_advisory.rs:70`, every tk command that prints it; source:
  C:agent-reports/grade-daybreak-ms-1213.md DP1; status: PROPOSED, grader-ruled DP1 amended by architect R1 (STOP-1: `set -o noclobber` refuses an existing file; measured bash/sh/zsh), final through this row):
  old: `warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')`;
  new: `warning: stdout carries private key material (can spend) — encrypt it (e.g. '| age -e ...') or write it owner-only (e.g. 'umask 077; set -o noclobber' first, then '> file.txt')`
- **TK1DB-W2** (ms-shares split and combine passphrase note, last stderr line, text and `--json`; source: grade G-2, ms
  MS-10 text in Astra's `mnemonic-secret.patch` `PASSPHRASE_NOTE`; status: PROPOSED, mirror of the ms row; architect
  R3/R4): new:
  `note: these shares do not contain a BIP-39 passphrase. If you used one, back it up separately and check the recovered wallet.`
- **TK1DB-W3** (manual-gui 4j prose, `4j-electrum-decrypt.md:112-115`; status: PROPOSED, architect R2): old: "Because the
  plaintext is private key material, redirect or encrypt it rather than leaving it in the output panel; the
  output-class advisory fires on stderr."; new (one paragraph):
  "The output panel renders the recovered plaintext on stdout, masked until you tick **reveal**. It is private key
  material: to keep it, set [`--json-out`](#mnemonic-electrum-decrypt-json-out), which writes it to an owner-only file
  (mode 0600), rather than copying it out of the panel. Without `--json-out` the output-class advisory fires on
  stderr."
- **TK1DB-W4** (spec sentence, `SPEC_output_type_advisory.md:25`; status: PROPOSED, author text, §4): new: as §4
  (architect R1: "... Daybreak DP1 as amended by architect R1 ... With `set -o noclobber` the shell refuses an existing
  file, which `umask 077` alone would leave at its old mode.").
- **TK1DB-W5** (`SPEC_output_type_advisory.md` §2.3, new ms-shares bullet after line 38; status: PROPOSED, architect R4):
  new: as §4.
- **TK1DB-W6** (`41-mnemonic.md` ms-shares "### Output class", two sentences; status: PROPOSED, architect R5): new: as §8.1.
- **TK1DB-W7** (manual-gui `4f-ms-shares-split.md:202-203` and `4g-ms-shares-combine.md:188-190` sentences; status:
  PROPOSED, architect R5; lands with the manual-gui pin move, R8, not in tk-1).
- **TK1DB-W8** (`41-mnemonic.md:5111` truncation; status: PROPOSED, architect R7): old: `warning: stdout carries private
  key material (can spend) — redirect or encrypt ...`; new: `warning: stdout carries private key material (can spend) …`
  (U+2026).
- **TK1DB-W9** (`CHANGELOG.md` `## [Unreleased]`, three bullets, and the two manual-gui CHANGELOG paragraphs; status:
  PROPOSED, architect R6; the pin-move paragraph lands with the manual-gui pin move, R8).
- **TK1DB-W10** (manual-gui `4j-electrum-decrypt.md:73-78` `--json-out` sentence; status: PROPOSED, architect X-1): new:
  "The file is written owner-only (mode 0600). It holds private key material — keep it only on encrypted,
  access-controlled storage." (replaces the world-readable-advisory sentence; no sentence about an existing file, which
  the BRIAN-4 workstream changes).

## 6. RED and GREEN rows (all run 2026-12-13 as printed, §6.2 to §6.5 re-run after the architect rulings on a scratch change with the amended texts (R1 advisory, R3/R4 note on split and combine as the last stderr line), tree restored afterwards; cargo env per the coordinator's cargo-env standard:
`CARGO_BUILD_JOBS=6`, line-tables-only debug, `. ~/bin/jobserver-env && build-at-const-path cargo ...`, pin 1.85.0)

### 6.1 TK1-FWD (compile, TK1-A): RED/GREEN against the wiping codec

Setup:

    git -C /scratch/code/shibboleth/mnemonic-secret worktree add --detach /scratch/cache/tk1-build-ms-fwd 976f54b7
    git -C /scratch/cache/tk1-build-ms-fwd apply /scratch/code/codex-tmp/daybreak-2026-12-13/ms-patches/mnemonic-secret.patch

    cargo check -p mnemonic-toolkit --all-targets --config 'patch."https://github.com/bg002h/mnemonic-secret".ms-codec.path="/scratch/cache/tk1-build-ms-fwd/crates/ms-codec"'
    git checkout -- Cargo.lock
    git -C /scratch/cache/tk1-build-ms-fwd apply -R /scratch/code/codex-tmp/daybreak-2026-12-13/ms-patches/mnemonic-secret.patch
    git -C /scratch/code/shibboleth/mnemonic-secret worktree remove /scratch/cache/tk1-build-ms-fwd

- RED (a02729a7): rc=101, 25x `error[E0509]: cannot move out of type ms_codec::Payload, which implements the Drop trait`
  (sites in §2 TK1-A).
- GREEN (Astra's code hunks): rc=0, 0 warnings.

Evidence row, not CI (unreleased codec). On the current codec the same hunks pass `cargo check --locked -p
mnemonic-toolkit --all-targets`: rc=0, 0 warnings.

### 6.2 Test rows (TK1-B, TK1-C)

Command (RED: the test edits of §7 on a02729a7 code; GREEN: with the code hunks):

    cargo nextest run --locked -p mnemonic-toolkit --features slip39-test-rng --build-jobs 6 -j 6 --no-fail-fast -E 'kind(lib) | (binary(all) & test(/^(bughunt_s5|bughunt_1119_unbounded_args|cli_ms_shares|cli_ms_shares_consume|cli_stdio_contract|lint_zeroize_discipline)::/))'

The filter lists 1661 tests (`cargo nextest list` on the scratch tree: 1532 lib tests plus 129 `all` tests matching the
regex).

- RED: `Summary ... 1661 tests run: 1645 passed, 16 failed`. The 16 FAILs:
  `secret_advisory::tests::output_class_lattice_and_lines`;
  `cli_ms_shares::daybreak_tk1_ms_shares_split_passphrase_note` (message `[]: the passphrase note once on stderr; got:
  warning: secret material on argv (--from entropy=) — ...`);
  `cli_ms_shares::daybreak_tk1_ms_shares_combine_passphrase_note` (same shape, on combine's stderr);
  `bughunt_s5::bughunt_tk_x3_repair_corrects_one_substitution_in_kofn_share`;
  `cli_ms_shares_consume::bh_tk_ms_s_index_repair`;
  `cli_stdio_contract::linux_rows::stdio_p0`, `stdio_p20`, `stdio_p51`, `stdio_p53`, `stdio_p54`, `stdio_p56`,
  `stdio_p58`, `stdio_r50`, `stdio_r52`, `stdio_r55`;
  `bughunt_1119_unbounded_args::bh_tk_mn7_dice_long_child_streams_byte_identical`.
- GREEN: `Summary ... 1661 tests run: 1661 passed`.

### 6.3 Lint row (TK1-A, TK1-E)

    cargo nextest run --locked -p mnemonic-toolkit --features slip39-test-rng --build-jobs 6 -j 6 --no-fail-fast -E 'binary(all) & test(/^lint_zeroize_discipline::/)'

- RED (test edits of §7 on a02729a7 code): `6 tests run: 5 passed, 1 failed`; FAIL
  `lint_zeroize_discipline::every_canonical_zeroize_row_has_evidence_anchor`, with four rows reporting `no evidence
  anchor`: xpub-search seed intake (`seed_intake.rs`), repair husk scrub (`repair.rs`), convert Ms1 arm (`convert.rs`)
  and the new verify-bundle row (`verify_bundle.rs`, expected `let entropy = zeroize::Zeroizing::new(std::mem::take(entropy));`).
- GREEN: `6 tests run: 6 passed`.

### 6.4 Whole suite, scratch GREEN

`cargo nextest run --locked --workspace --no-fail-fast --features slip39-test-rng --build-jobs 6 -j 6` with all code and
test changes: `5496 tests run: 5496 passed, 32 skipped` (after TK1-F; before it, the four TK1-F tests failed). On the
same scratch tree `cargo check --locked -p mnemonic-toolkit --all-targets`: rc=0, 0 warnings. Count note: the base
tree (a02729a7, no changes) lists 5494 tests with this command's feature set; the scratch adds the two note tests
(split, combine) = 5496. An earlier run of this row on the pre-ruling scratch printed 5471; that figure is superseded,
and the 24-test difference beyond the added combine test is the `slip39-test-rng` tests (`cli_slip39_advisories`,
`cli_slip39_json`, `cli_slip39_refusals`), which this run lists and the earlier run's log does not (the cause is not
established; nothing in R1 or R3 touches them).

### 6.5 Transcripts and golden (TK1-D)

    make -C docs/manual verify-examples MNEMONIC_BIN=$PWD/target/debug/mnemonic MD_BIN=md MS_BIN=ms MK_BIN=mk
    make -C docs/technical-manual verify-examples MNEMONIC_BIN=$PWD/target/debug/mnemonic MD_BIN=md MS_BIN=ms MK_BIN=mk EXAMPLES_DIR=$PWD/docs/technical-manual/examples

(ms 0.24.0, md, mk from
`~/.cargo/bin`) with the scratch GREEN binary, before re-capture: manual 16 drifted of 62, manual-gui 5 of 17,
technical-manual 1 of 18; each drifted line is the advisory line, and the new line in each is the R1 text (`'umask
077; set -o noclobber' first`). No transcript runs `ms-shares`, so the combine note drifts none. The examples golden
regen (`EXAMPLES_BIN_DIR=$PWD/target/debug bash .examples-build/gen.sh > .examples-build/Examples.md`, as examples.yml) rc=0, diff = lines 294 and 527 only.
manual-gui is not re-captured in tk-1 (architect R8: CI verifies it against the GUI-pinned toolkit v0.111.0, and the
five re-captured transcripts fail there). After the re-capture the manual and technical-manual pass.

## 7. The tests that change

- `crates/mnemonic-toolkit/src/secret_advisory.rs:117` (`tests::output_class_lattice_and_lines`): expected line = TK1DB-W1 as amended (R1).
- The four advisory constants (Astra's hunks, DP1 text instead of hers): `tests/bughunt_1119_unbounded_args.rs:28`,
  `tests/bughunt_s5.rs:72`, `tests/cli_ms_shares_consume.rs:112`, `tests/cli_stdio_contract.rs:129` (covers the ten
  `stdio_*` rows above).
- New: `tests/cli_ms_shares.rs` `daybreak_tk1_ms_shares_split_passphrase_note`, appended at the end of the file (after
  `ms_shares_split_rejects_shares_below_threshold`, :497): for `[]` and `["--json"]`, `split(&["--from",
  "entropy=<ENTROPY_16_ZEROS_HEX>", "--threshold", "2", "--shares", "3", ..extra])` exits 0 and exactly one stderr line
  equals TK1DB-W2. The note is the LAST stderr line and occurs exactly once (pins R4). Sibling
  `daybreak_tk1_ms_shares_combine_passphrase_note`: for `[]` and `["--json"]`, split as above, then combine two of the shares the way `ms_shares_combine_emits_private_key_material_advisory` (:320) does, plus `..extra`; exit 0; the last stderr line equals TK1DB-W2 and it occurs exactly once; for `--json`, read the shares from the split envelope's `shares` array.
- `tests/lint_zeroize_discipline.rs`: Astra's three evidence strings (seed_intake, repair, convert, now the
  `std::mem::take` forms), plus one new `ZeroizeRow` after the "verify-bundle Entropy arm" row: label
  `verify-bundle full-path parent-fingerprint check moves ms1 entropy into Zeroizing (Daybreak tk-1)`, source_file
  `src/cmd/verify_bundle.rs`, evidence `["let entropy = zeroize::Zeroizing::new(std::mem::take(entropy));"]`.
- TK1-F probes: the four sites in §2, `"umask"` -> `"inherits umask"`.
- `src/synthesize.rs` test module: Astra's hunks (compile only).

## 8. Hunks of this PR

Taken from Astra's patch, as is: bundle.rs, convert.rs, inspect.rs, silent_payment.rs, verify_bundle.rs,
xpub_search/seed_intake.rs, repair.rs, slot_ms1.rs, synthesize.rs, wallet_import/overlay.rs,
tests/lint_zeroize_discipline.rs.

Taken with the DP1 text (as amended by architect R1) instead of Astra's: secret_advisory.rs (:70, :117) and the four test
constants.

Added by this document: `ms_shares.rs` note on split and combine (TK1-C, last stderr line); the lint row (TK1-E); the
TK1-F probes; the spec delta (§4); manual quotes (TK1-D: `41-mnemonic.md` x5 (:5111 truncated to `(can spend) …`,
architect R7), `24-recover.md`) and manual-gui 4j (R2, X-1) only; the manual sentence for the note (`41-mnemonic.md`
"### Output class" of ms-shares, R5); CHANGELOG entries (`CHANGELOG.md`, three bullets; `docs/manual-gui/CHANGELOG.md`,
the 4j paragraph only, both under `## [Unreleased]`, R6, R8); the re-captured transcripts:
- manual (16): 22-first-bundle, 24-recover, 41-bundle-inheritance-cards, 41-bundle-inheritance-json, 41-inheritance,
  41-inspect-ms1, 41-inspect-ms1-json, 41-nostr-evenY-stderr, 41-nostr-nsec-stderr, 41-repair-ms1, 41-repair-ms1-json,
  41-seedqr-decode, 41-seedqr-encode-24, 41-seedqr-encode, qs-23-bundle, qs-26-recover-phrase;
- technical-manual (1): mnemonic-bundle-bip84-abandon;
- `.examples-build/Examples.md` (examples.yml golden; lines 294, 527).

The `ms_shares.rs` hunk (architect R3):

    // Daybreak G-2, mirror of ms MS-10: byte-identical to ms-cli `split.rs` PASSPHRASE_NOTE.
    const PASSPHRASE_NOTE: &str = "note: these shares do not contain a BIP-39 passphrase. If you used one, back it up separately and check the recovered wallet.";

The hunk also adds `let _ = writeln!(stderr, "{PASSPHRASE_NOTE}");` immediately before `Ok(0)` in `run_split` (after the
`note: each share is secret material …` writeln, :363-368) and in `run_combine` (after the `note: verify the recovered
wallet's …` writeln, :534-537).

Not in this PR:
- manual-gui advisory quotes (30-tour/32:199, 40-mnemonic/4b:201), the 4f/4g note sentences (R5) and the five manual-gui transcripts (42-bundle-singlesig-bip84, 44-convert-phrase-to-ms1, 46-derive-child-bip39, 49-seed-xor-roundtrip, 4b-slip39-roundtrip): manual-gui CI verifies against the GUI-pinned toolkit (manual-gui.yml:240-249, v0.111.0), so they move with the manual-gui pin to the first toolkit tag carrying tk-1 (architect R8);
- every `docs/manual/src/40-cli-reference/43-ms.md` and `docs/manual-gui/src/60-ms/*` hunk (tk-R; they describe ms
  0.25.0);
- transcripts the `ms` binary produces: manual `43-ms-repair-text.err` and technical-manual
  `ms1-*-12word-abandon*.out` are verified with a pinned ms-cli (`manual.yml:180`, `technical-manual.yml:186`,
  ms-cli-v0.24.0), so they move with tk-R's repin; manual-gui `62-ms-inspect.err`, `63-ms-encode-hex.err`,
  `63-ms-encode-phrase.err` and `64-ms-decode.err` are verified with the GUI-pinned ms-cli (`manual-gui.yml:235`,
  ms-cli-v0.24.0), so they move with the manual-gui pin move (gui-R; coordinator ruling X-3), not with tk-R;
- `docs/manual-gui/tutorial/*.stderr.txt` and figures (synced from mnemonic-gui; gui-R);
- `docs/Examples.pdf` (by precedent refreshed only from the examples-v* CI build, 1d719af1);
- `design/SPEC_output_type_advisory_phase2_mk_md.md` and historical design documents.

**tk-R `--replace` text (BRIAN-1 = (b); named here, NOT written into tk-1).** tk-R's 43-ms.md and 60-ms hunks carry
Astra's `--replace` text: the flag-table rows for encode and repair `| `--replace` | permit replacement of a previously
saved file |` and for hashlock the same row ending `(prohibited with `--random`)`; the manual-gui `## --replace`
sections "Permit replacing the selected file, including a symlink target. Back up the original first." (hashlock adds
"Prohibited with `--random`."); and the outline bullets "— allow replacement of a previous file". tk-R also drops the
`--also-print-secret` rows (DP2). Those texts get their own WORDING_REVIEW rows in tk-R.

**BRIAN-4 (2026-12-13): an existing output file is refused unless `--replace`, for every constellation tool.** A
separate workstream carries that for tk's own output flags; tk-1 adds no `--replace` and changes no overwrite
behaviour. Tests this PR touches that assert a tool overwrites an existing output file (they keep passing here and are
that workstream's to change): `tests/cli_final_word_advisories.rs:86` `json_out_world_readable_path_is_tightened_not_advised`
(pre-existing 0644 `--json-out` target replaced, mode 0600); `tests/cli_json_out_mode_siblings.rs:61` `check` (runs each
verb on a fresh and a pre-existing 0644 path, both exit 0), used by `tk_json_out_umask_secret_final_word_0600`,
`..._electrum_decrypt_0600`, `..._slip39_combine_0600`, `..._seed_xor_combine_0600`;
`tests/cli_electrum_decrypt.rs:255-279` (pre-existing 0644 `--json-out` target, success, mode 0600); and in
`tests/cli_seedqr_json_out_mode.rs` (probe at :93) `seedqr_decode_json_out_existing_0644_tightened` (:118),
`seedqr_encode_json_out_existing_0644_tightened` (:129). The DP1 line's `'> file.txt'` is a shell redirect, not a tool
output flag.

### 8.1 Texts of the manual and CHANGELOG hunks (architect R2, R5, R6, R7, X-1)

Each text is the architect's fix text, quoted verbatim. Rows TK1DB-W3, W6 to W10 point here.

**R2, TK1DB-W3** (lands in tk-1; no advisory bytes quoted, true under the GUI-pinned toolkit: measured on mnemonic
0.111.0, `--json-out` gives mode 0600 on a new file and on an existing 0644 file).
`docs/manual-gui/src/40-mnemonic/4j-electrum-decrypt.md:112-115`:

    old:
    The output panel renders the recovered plaintext on stdout. Because the
    plaintext is private key material, redirect or encrypt it rather than
    leaving it in the output panel; the output-class advisory fires on
    stderr.
    new:
    The output panel renders the recovered plaintext on stdout, masked until
    you tick **reveal**. It is private key material: to keep it, set
    [`--json-out`](#mnemonic-electrum-decrypt-json-out), which writes it to an
    owner-only file (mode 0600), rather than copying it out of the panel.
    Without `--json-out` the output-class advisory fires on stderr.

**X-1, TK1DB-W10** (lands in tk-1). `docs/manual-gui/src/40-mnemonic/4j-electrum-decrypt.md:73-78`:

    old:
    Path widget. When set, the toolkit writes a JSON envelope
    (`{schema_version, operation, plaintext}`; no password echo) to the
    given path instead of emitting plaintext on stdout. Emits a
    world-readable-permissions advisory if the target file is group- or
    other-readable. The written file holds private key material — emit it
    only to encrypted, access-controlled storage.
    new:
    Path widget. When set, the toolkit writes a JSON envelope
    (`{schema_version, operation, plaintext}`; no password echo) to the
    given path instead of emitting plaintext on stdout. The file is
    written owner-only (mode 0600). It holds private key material — keep
    it only on encrypted, access-controlled storage.

(No sentence about an existing file: BRIAN-4's workstream will change that behaviour. The advisory this sentence used to
describe was removed in 3e338a4a, in v0.111.0 and not in v0.110.0.)

**R5, TK1DB-W6** (lands in tk-1). `docs/manual/src/40-cli-reference/41-mnemonic.md` "### Output class" of
`mnemonic ms-shares` (:3466-3474). Insert after "…`warning: stdout carries private key material (can spend) …` stderr
advisory." and before "Entropy intermediates…":

    old:
    advisory. Entropy intermediates are held in zeroizing buffers. Engrave
    new:
    advisory. The last stderr line of both, in text and `--json` modes, is
    `note: these shares do not contain a BIP-39 passphrase. If you used one, back it up separately and check the recovered wallet.`
    The shares carry the seed only: back up a BIP-39 passphrase separately,
    because the recovered phrase without it derives a different wallet.
    Entropy intermediates are held in zeroizing buffers. Engrave

**R7, TK1DB-W8** (lands in tk-1). `docs/manual/src/40-cli-reference/41-mnemonic.md:5111` (### Advisories table of
`mnemonic inspect`); the prefix has no `|`, so it needs no `\|` escape:

    old: | Any `ms1` inspection (regardless of `--reveal-secret`) | `warning: stdout carries private key material (can spend) — redirect or encrypt ...` |
    new: | Any `ms1` inspection (regardless of `--reveal-secret`) | `warning: stdout carries private key material (can spend) …` |

**R6, TK1DB-W9** (lands in tk-1, except the last paragraph). `CHANGELOG.md` `## [Unreleased]`, append these bullets after
the last existing bullet:

    - **The private-key advisory names an owner-only file (Daybreak DP1, MS-01).** Every command whose stdout carries private key material now prints `warning: stdout carries private key material (can spend) — encrypt it (e.g. '| age -e ...') or write it owner-only (e.g. 'umask 077; set -o noclobber' first, then '> file.txt')`. It used to suggest `'> file.txt'`, which under the usual umask 022 writes a file other accounts can read. `set -o noclobber` makes the shell refuse an existing file, which `umask 077` alone would leave at its old mode. `ms` prints the same line.
    - **`ms-shares split` and `combine` say the shares hold no passphrase (Daybreak G-2, the mirror of ms MS-10).** Both print, as their last stderr line in text and `--json` modes, `note: these shares do not contain a BIP-39 passphrase. If you used one, back it up separately and check the recovered wallet.`
    - **Seed buffers (Daybreak MS-05).** The toolkit no longer moves seed bytes out of `ms_codec::Payload` (ready for the wiping payload of ms-codec 0.11.0), and `verify-bundle`'s full-path parent-fingerprint check now wipes the decoded ms1 entropy after use. No output changes.

`docs/manual-gui/CHANGELOG.md` `## [Unreleased]`, the tk-1 part (4j only, R8), a new paragraph first under the heading:

    **`mnemonic electrum-decrypt`: keeping the plaintext.** The page no longer says to redirect or encrypt the plaintext, since the output panel has no shell. It now says to set `--json-out`, which writes an owner-only file (mode 0600). The `--json-out` section no longer describes a world-readable-file advisory, which the toolkit stopped printing in 0.111.0.

**Carried to the manual-gui pin move (R8; NOT in tk-1).** Kept here so the texts are not lost. `<tag>` = the first toolkit
tag carrying tk-1.

TK1DB-W7, `docs/manual-gui/src/40-mnemonic/4f-ms-shares-split.md:202-203`:

    old:
    A `warning: stdout carries private key material (can spend) …` advisory
    fires on stderr — the whole share SET is secret-equivalent.
    new:
    A `warning: stdout carries private key material (can spend) …` advisory
    fires on stderr — the whole share SET is secret-equivalent. The last
    stderr line is
    `note: these shares do not contain a BIP-39 passphrase. If you used one, back it up separately and check the recovered wallet.`
    The shares carry the seed only: back up a BIP-39 passphrase separately.

TK1DB-W7, `docs/manual-gui/src/40-mnemonic/4g-ms-shares-combine.md:188-190`:

    old:
    `--to ms1` for a single recovered `ms1` to feed back into `bundle`. A
    `warning: stdout carries private key material (can spend) …` advisory
    fires on stderr.
    new:
    `--to ms1` for a single recovered `ms1` to feed back into `bundle`. A
    `warning: stdout carries private key material (can spend) …` advisory
    fires on stderr, and the last stderr line is
    `note: these shares do not contain a BIP-39 passphrase. If you used one, back it up separately and check the recovered wallet.`
    If the wallet also used a BIP-39 passphrase, the recovered phrase
    without it derives a different wallet.

TK1DB-W9, `docs/manual-gui/CHANGELOG.md`, the pin-move PR's paragraph:

    **The private-key advisory and the `ms-shares` passphrase note follow `mnemonic-toolkit-<tag>`.** The quoted advisory (Run and output tour, `slip39 combine`) now reads `… — encrypt it (e.g. '| age -e ...') or write it owner-only (e.g. 'umask 077; set -o noclobber' first, then '> file.txt')`. The `ms-shares split` and `combine` pages document their new last stderr line, `note: these shares do not contain a BIP-39 passphrase. …`. Five transcripts are re-captured.

## 9. Review class

`review-class.sh <worktree> origin/master` on the scratch change (temp commit, then reset): **C** (12 production files
under `src/`) and **D** (10 test files); REVIEW line "one Sonnet slice". Raised by judgement to **A**: the PR changes a
holder-visible warning that every secret-emitting command prints and adds a funds-relevant note (G-2 kind=funds), and
TK1-A/TK1-E touch seed-reading paths (verify-bundle, xpub-search seed intake, repair). Lenses: s1 Opus (advice lens on
TK1DB-W1/W2 with executed probes, e.g. R1's existing-file case; secret-residue read of every `std::mem::take`
site), s2 Sonnet tests-can-fail.

## 10. Build gate

`C/scripts/build-gate.sh <worktree> origin/master --rows '(package(mnemonic-toolkit) & kind(lib)) | (binary(all) & test(/^(bughunt_s5|bughunt_1119_unbounded_args|cli_ms_shares|cli_ms_shares_consume|cli_stdio_contract|lint_zeroize_discipline)::/))' --rows-expect 1661` with the
`[mnemonic-toolkit]` section of `build-gate.conf` (fmt with `+1.95.0`, clippy, nextest with `slip39-test-rng`, the
extras including `examples-golden`, `manual-lint`, `manual-gui-lint`, `tm-lint`, `gui-cli-pins`, `shared-ci`), plus the
two `verify-examples` runs of §6.5, run from the worktree root after `cargo build --locked --bin mnemonic`, with `ms` 0.24.0, `md` 0.23.0 and `mk` 0.19.0 on PATH (the CI pins), for the manual and the technical manual (not in the conf; their workflows run them).
The gate runs `--rows` under the conf's `--workspace` nextest_cmd, so the filter names the package; a bare `kind(lib)` also matches wc-codec's 6 lib tests.
manual-gui's `verify-examples` is not run against the head binary in tk-1 (architect R8: its CI verifies against the
GUI-pinned toolkit v0.111.0, and its transcripts are not re-captured here).
Not covered by this document's runs: fmt, clippy, the conf extras other than the examples regen.

## 11. Build order

Phase 1 of the Daybreak ms plan: tk-1, me-1 and mr-1 are independent and land in any order, all before ms-1. The
grading's later toolkit PR tk-R (repin to ms-cli 0.25.0, 43-ms.md, 60-ms, ms transcripts) follows ms-1. tk-1's
TK1DB-W1 and ms-1's advisory.rs line must be byte-identical (the grading: "byte-identical"); if the WORDING_REVIEW
outcome changes the line, both PRs take the same bytes. Architect R1 (STOP-1) already amended it; the ms-1 spec takes
the same bytes (§1.1 DP1 and §11 row W1).

## 12. Proposed FOLLOWUPS lines (listed, not committed; direct-pushed after the PR merges; linted with
`followups-lint.py`, `<sha>` = the merge commit)

toolkit:

    - [tk-ms-shares-split-no-passphrase-note] status=closed@<sha> grade=M kind=funds owner=daybreak-tk-1 filed=2026-12-13 src=coordinator/agent-reports/grade-daybreak-ms-1213.md#g-2 repo=mnemonic-toolkit :: mnemonic ms-shares split printed no reminder that shares exclude the BIP-39 passphrase (measured on 0.111.0); mirror of ms MS-10; combine prints it too (architect R3) (2026-12-13: fixed in tk-1)
    - [tk-verify-bundle-full-path-entropy-unwiped] status=closed@<sha> grade=M kind=secret owner=daybreak-tk-1 filed=2026-12-13 src=coordinator/agent-reports/author-fix-daybreak-ms-callers-1213.md#f-7 repo=mnemonic-toolkit :: verify-bundle full-path parent-fingerprint check held decoded ms1 seed entropy in a plain Vec<u8> dropped unwiped (verify_bundle.rs:4295@a02729a7); tk-1 moves it into Zeroizing and adds a lint_zeroize_discipline row (2026-12-13: fixed in tk-1) (SECRET id tk1-verify-bundle-entropy-unwiped)
    - [tk-manual-gui-daybreak-advisory-pin-move] status=open grade=N kind=docs owner=daybreak-gui-r filed=2026-12-13 src=coordinator/agent-reports/architect-tk1-stops-1213.md#r8 repo=mnemonic-toolkit :: manual-gui 32:199 and 4b:201 quote the pre-Daybreak advisory, and 4f/4g lack the passphrase note, until manual-gui pins a toolkit tag carrying tk-1; take architect R5/R6 texts and re-capture 42/44/46/49/4b with that pin
    - [tk-manual-shell-redirect-secret-advice] status=open grade=M kind=secret owner=none filed=2026-12-13 src=coordinator/agent-reports/review-fixdoc-tk1-daybreak-1213.md#secret-1 repo=mnemonic-toolkit :: manual 22-first-bundle.md:84 says 'redirect the output to a file or pipe to age -e' and 31-singlesig-steel.md:59/72, 32-multisig-2of3.md:87 run 'mnemonic bundle ... > bundle.txt' with no umask 077/noclobber; under umask 022 the seed lands 0644, contradicting the Daybreak DP1/R1 advisory; reword to the R1 remedy or --out where one exists
    - [tk-manual-gui-ms-transcripts-follow-gui-pin] status=open grade=N kind=docs owner=daybreak-gui-r filed=2026-12-13 src=coordinator/agent-reports/architect-tk1-stops-1213.md#extra-fix-texts repo=mnemonic-toolkit :: manual-gui 62-ms-inspect.err, 63-ms-encode-hex.err, 63-ms-encode-phrase.err, 64-ms-decode.err quote the pre-Daybreak ms advisory and are verified with the GUI-pinned ms-cli v0.24.0 (manual-gui.yml:235); re-capture them with the manual-gui pin move that takes ms-cli 0.25.0 (coordinator ruling X-3), not in tk-R
    - [tk-manual-gui-60ms-pages-follow-gui-pin] status=open grade=M kind=docs owner=daybreak-gui-r filed=2026-12-13 src=coordinator/agent-reports/review-fixdoc-tk1-daybreak-1213.md#m-4 repo=mnemonic-toolkit :: FIX_tk_daybreak_ms_callers §8 and §11 route every docs/manual-gui/src/60-ms/* page hunk to tk-R, but manual-gui documents the GUI-pinned ms-cli (v0.24.0), so under ruling X-3 those hunks move with the manual-gui pin move that takes ms-cli 0.25.0; settle the routing at tk-R plan time

descriptor-mnemonic and mnemonic-key (parity copies, not printed by those CLIs):

    - [md-advisory-private-line-parity-daybreak] status=open grade=N kind=ux owner=none filed=2026-12-13 src=coordinator/agent-reports/author-fix-daybreak-ms-callers-1213.md#f-3 repo=descriptor-mnemonic :: md-cli output_advisory.rs:30 PrivateKeyMaterial line (never constructed) and tests/cli_output_class.rs byte_parity_advisory_lines keep the pre-Daybreak text after tk-1 and ms-1 change it; re-sync the copy
    - [mk-advisory-private-line-parity-daybreak] status=open grade=N kind=ux owner=none filed=2026-12-13 src=coordinator/agent-reports/author-fix-daybreak-ms-callers-1213.md#f-3 repo=mnemonic-key :: mk-cli output_advisory.rs:30 PrivateKeyMaterial line (never constructed) and tests/cli_output_class.rs byte_parity_advisory_lines keep the pre-Daybreak text after tk-1 and ms-1 change it; re-sync the copy

## 13. Rulings on the former open points (architect `agent-reports/architect-tk1-stops-1213.md`, 2026-12-13)

- **STOP-1: ruled (architect R1, 2026-12-13): (c), `'umask 077; set -o noclobber' first`.** Same bytes in ms-1 (its spec
  §1.1 DP1 and §11 row W1 take them).
- **STOP-2: ruled (architect R2):** 4j names `--json-out`, which writes owner-only, and the masked panel (§8.1).
- **STOP-3: ruled (architect R3: yes):** `combine` prints the note too.
- **STOP-4: ruled (architect R4: last line):** the note is the last stderr line of both verbs, after the existing note.
- **STOP-5: ruled (architect R5):** the `41-mnemonic.md` sentences are in §8.1; the 4f and 4g sentences move with the
  manual-gui pin move (R8).
- **STOP-6: ruled (architect R6):** the CHANGELOG bullets are in §8.1; the manual-gui pin-move paragraph moves with the
  pin (R8).
- **STOP-7: ruled (architect R7):** `41-mnemonic.md:5111` is truncated at `(can spend) …`.

## 14. Closing rows

- G-2 (`tk-ms-shares-split-no-passphrase-note`, grading's proposed line): closed by tk-1's GREEN (§12 closed form).
- G-6: closed by tk-1 for the CLI manual, technical manual and Examples golden; the manual-gui quotes and transcripts close with the manual-gui pin move (R8); ms-produced transcripts: the manual and technical-manual ones with tk-R, the manual-gui ones (62/63/64) with the manual-gui pin move (gui-R, X-3).
- MS-01 (advisory half, toolkit side): tk-1 carries the toolkit line; MS-01 closes when ms-1 also lands.
- mnemonic-engrave FOLLOWUPS F-304 (`design/FOLLOWUPS.md:13268@b137cb62`, "ms encode's standing stdout advisory
  recommends a redirect that lands at 0644"): closes when ms-1 and tk-1 have both merged (the ms-1 or me-R PR records
  it).
- MS-05 (`ms-codec-payload-zeroize-public-api`): tk-1 is a precondition; ms-1 records the close.
