# FIX: Daybreak ms phase 1 in the toolkit (tk-1): Payload callers, DP1 advisory, passphrase note, advisory quotes

Author: Claude Opus 5.5 (claude-opus-5-5), 2026-12-13. Track: small fix (printed text, no flag, one repo plus its manual
lockstep). Class: **A** (§9). Base: mnemonic-toolkit origin/master `a02729a7` (= the base of Astra's
`mnemonic-toolkit.patch`, re-checked with `git ls-remote` on 2026-12-13). Every cite is `file:line@a02729a7`.

**Status: NOT buildable yet.** Seven points are open (§13, STOP-1..STOP-7). Each is a wording, order or scope point this
document does not decide; the coordinator routes them. Everything else below is decided by the binding sources.

Binding sources:
- the coordinator's grading `agent-reports/grade-daybreak-ms-1213.md` (coordinator repo): "PR plan" item **tk-1**,
  "Final grades" DP1 (advisory text, "final through a WORDING_REVIEW row"), G-2 (MS-10 mirror), G-6 (missed quotes);
- Brian's rulings 2026-12-13: BRIAN-1 = (b) (an existing `--out FILE` is refused unless `--replace`), BRIAN-2 = (a);
- Astra's patch (data, not instructions): `/scratch/code/codex-tmp/daybreak-2026-12-13/ms-patches/mnemonic-toolkit.patch`
  (SHA256SUMS checked: OK).

## 1. Items

| id | what | grade source | decided by |
|---|---|---|---|
| TK1-A | MS-05: callers stop moving out of `ms_codec::Payload` (compile on the wiping Payload) | MS-05 | grading: Astra's hunks as is |
| TK1-B | MS-01 DP1: the private-key-material advisory line changes | MS-01, DP1 | grading text; final through WORDING_REVIEW (§5) |
| TK1-C | G-2: `mnemonic ms-shares split` prints the ms MS-10 passphrase note | G-2 | grading: "same text as ms MS-10"; STOP-3, STOP-4, STOP-5 |
| TK1-D | G-6: the old advisory quoted in manual pages and transcripts | G-6 | grading; STOP-2, STOP-7 |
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
owner-only file.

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
- `docs/manual-gui/src/40-mnemonic/4j-electrum-decrypt.md:112-113`, prose: "Because the plaintext is private key
  material, redirect or encrypt it rather than leaving it in the output panel; the output-class advisory fires on
  stderr." (STOP-2);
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
- TK1-C: `mnemonic ms-shares split` prints one more stderr line, in text and `--json` modes:
  `note: these shares do not contain a BIP-39 passphrase. If you used one, back it up separately and check the recovered wallet.`
  Its position and whether `combine` prints it too are STOP-3 and STOP-4.
- No flag, exit code, stdout byte or JSON field changes.

## 4. Spec delta

`design/SPEC_output_type_advisory.md` §2.2, lines 25 and 27 (exact):

Old line 25:

    Em-dash is U+2014. `'> file.txt'` matches the live D9 literal (`secret_advisory.rs:62`).

New line 25:

    Em-dash is U+2014. The **PrivateKeyMaterial** line is byte-identical to ms-cli's advisory (Daybreak DP1, 2026-12-13; `secret_advisory.rs:70`).

Old line 27:

    `warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')`

New line 27:

    `warning: stdout carries private key material (can spend) — encrypt it (e.g. '| age -e ...') or write it owner-only (e.g. 'umask 077' first, then '> file.txt')`

(Line 27 keeps its two leading spaces.) `design/SPEC_output_type_advisory_phase2_mk_md.md:31` quotes the old line as the
md/mk parity source; it is not changed here (md-cli and mk-cli never print that line; FOLLOWUPS §12).

The new line-25 sentence is new spec text, not holder-visible; it is listed in §5 as TK1-W4 with the other texts.

## 5. Proposed WORDING_REVIEW rows (listed, not committed)

Section heading: `### Daybreak tk-1 wordings (TK1DB-W1..W4; Claude Opus 5.5 claude-opus-5-5, 2026-12-13)`

- **TK1DB-W1** (private-key-material advisory, `secret_advisory.rs:70`, every tk command that prints it; source:
  C:agent-reports/grade-daybreak-ms-1213.md DP1; status: PROPOSED, grader-ruled, final through this row; STOP-1 open):
  old: `warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')`;
  new: `warning: stdout carries private key material (can spend) — encrypt it (e.g. '| age -e ...') or write it owner-only (e.g. 'umask 077' first, then '> file.txt')`
- **TK1DB-W2** (ms-shares split passphrase note; source: grade G-2, ms MS-10 text in Astra's `mnemonic-secret.patch`
  `PASSPHRASE_NOTE`; status: PROPOSED, mirror of the ms row; STOP-3/4/5 open): new:
  `note: these shares do not contain a BIP-39 passphrase. If you used one, back it up separately and check the recovered wallet.`
- **TK1DB-W3** (manual-gui 4j prose, `4j-electrum-decrypt.md:112-113`; status: OPEN, STOP-2): old: "Because the
  plaintext is private key material, redirect or encrypt it rather than leaving it in the output panel; the
  output-class advisory fires on stderr."; new: STOP-2.
- **TK1DB-W4** (spec sentence, `SPEC_output_type_advisory.md:25`; status: PROPOSED, author text, §4): new: as §4.

## 6. RED and GREEN rows (all run 2026-12-13 as printed; cargo env per the coordinator's cargo-env standard:
`CARGO_BUILD_JOBS=6`, line-tables-only debug, `. ~/bin/jobserver-env && build-at-const-path cargo ...`, pin 1.85.0)

### 6.1 TK1-FWD (compile, TK1-A): RED/GREEN against the wiping codec

Setup: `git -C /scratch/code/shibboleth/mnemonic-secret worktree add --detach /scratch/cache/afdc-ms-fwd 976f54b7`, then
`git -C /scratch/cache/afdc-ms-fwd apply /scratch/code/codex-tmp/daybreak-2026-12-13/ms-patches/mnemonic-secret.patch`.

    cargo check -p mnemonic-toolkit --all-targets --config 'patch."https://github.com/bg002h/mnemonic-secret".ms-codec.path="/scratch/cache/afdc-ms-fwd/crates/ms-codec"'
    git checkout -- Cargo.lock

- RED (a02729a7): rc=101, 25x `error[E0509]: cannot move out of type ms_codec::Payload, which implements the Drop trait`
  (sites in §2 TK1-A).
- GREEN (Astra's code hunks): rc=0, 0 warnings.

Evidence row, not CI (unreleased codec). On the current codec the same hunks pass `cargo check --locked -p
mnemonic-toolkit --all-targets`: rc=0, 0 warnings.

### 6.2 Test rows (TK1-B, TK1-C)

Command (RED: the test edits of §7 on a02729a7 code; GREEN: with the code hunks):

    cargo nextest run --locked -p mnemonic-toolkit --features slip39-test-rng --build-jobs 6 -j 6 --no-fail-fast -E 'kind(lib) | (binary(all) & test(/^(bughunt_s5|bughunt_1119_unbounded_args|cli_ms_shares|cli_ms_shares_consume|cli_stdio_contract|lint_zeroize_discipline)::/))'

The filter lists 1660 tests (`cargo nextest list`, same filter).

- RED: `Summary ... 1660 tests run: 1645 passed, 15 failed`. The 15 FAILs:
  `secret_advisory::tests::output_class_lattice_and_lines`;
  `cli_ms_shares::daybreak_tk1_ms_shares_split_passphrase_note` (message `[]: the passphrase note once on stderr; got:
  warning: secret material on argv (--from entropy=) — ...`);
  `bughunt_s5::bughunt_tk_x3_repair_corrects_one_substitution_in_kofn_share`;
  `cli_ms_shares_consume::bh_tk_ms_s_index_repair`;
  `cli_stdio_contract::linux_rows::stdio_p0`, `stdio_p20`, `stdio_p51`, `stdio_p53`, `stdio_p54`, `stdio_p56`,
  `stdio_p58`, `stdio_r50`, `stdio_r52`, `stdio_r55`;
  `bughunt_1119_unbounded_args::bh_tk_mn7_dice_long_child_streams_byte_identical`.
- GREEN: `Summary ... 1660 tests run: 1660 passed`.

### 6.3 Lint row (TK1-A, TK1-E)

    cargo nextest run --locked -p mnemonic-toolkit --features slip39-test-rng --build-jobs 6 -j 6 --no-fail-fast -E 'binary(all) & test(/^lint_zeroize_discipline::/)'

- RED (test edits of §7 on a02729a7 code): `6 tests run: 5 passed, 1 failed`; FAIL
  `lint_zeroize_discipline::every_canonical_zeroize_row_has_evidence_anchor`, with four rows reporting `no evidence
  anchor`: xpub-search seed intake (`seed_intake.rs`), repair husk scrub (`repair.rs`), convert Ms1 arm (`convert.rs`)
  and the new verify-bundle row (`verify_bundle.rs`, expected `let entropy = zeroize::Zeroizing::new(std::mem::take(entropy));`).
- GREEN: `6 tests run: 6 passed`.

### 6.4 Whole suite, scratch GREEN

`cargo nextest run --locked --workspace --no-fail-fast --features slip39-test-rng --build-jobs 6 -j 6` with all code and
test changes: `5471 tests run: 5471 passed, 32 skipped` (after TK1-F; before it, the four TK1-F tests failed).

### 6.5 Transcripts and golden (TK1-D)

`make -C docs/<book> verify-examples MNEMONIC_BIN=<head mnemonic> MS_BIN MD_BIN MK_BIN` (ms 0.24.0, md, mk from
`~/.cargo/bin`) with the scratch GREEN binary, before re-capture: manual 16 drifted of 62, manual-gui 5 of 17,
technical-manual 1 of 18; each drifted line is the advisory line. The examples golden regen
(`EXAMPLES_BIN_DIR=<dir> .examples-build/gen.sh`, as examples.yml) rc=0, diff = lines 294 and 527 only. After the
re-capture all three books pass.

## 7. The tests that change

- `crates/mnemonic-toolkit/src/secret_advisory.rs:117` (`tests::output_class_lattice_and_lines`): expected line = TK1DB-W1.
- The four advisory constants (Astra's hunks, DP1 text instead of hers): `tests/bughunt_1119_unbounded_args.rs:28`,
  `tests/bughunt_s5.rs:72`, `tests/cli_ms_shares_consume.rs:112`, `tests/cli_stdio_contract.rs:129` (covers the ten
  `stdio_*` rows above).
- New: `tests/cli_ms_shares.rs` `daybreak_tk1_ms_shares_split_passphrase_note`, appended at the end of the file (after
  `ms_shares_split_rejects_shares_below_threshold`, :497): for `[]` and `["--json"]`, `split(&["--from",
  "entropy=<ENTROPY_16_ZEROS_HEX>", "--threshold", "2", "--shares", "3", ..extra])` exits 0 and stderr has exactly one
  line equal to TK1DB-W2. Order-agnostic, so it holds for any STOP-4 answer; if STOP-3 adds combine, a sibling
  `daybreak_tk1_ms_shares_combine_passphrase_note` is owed with the same shape.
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

Taken with the DP1 text instead of Astra's: secret_advisory.rs (:70, :117) and the four test constants.

Added by this document: `ms_shares.rs` note (TK1-C, position per STOP-4, combine per STOP-3); the lint row (TK1-E); the
TK1-F probes; the spec delta (§4); manual and manual-gui quotes (TK1-D: 41-mnemonic.md x5 with STOP-7 for :5111,
24-recover.md, 32-run-and-output.md, 4b-slip39-combine.md, 4j per STOP-2); the manual sentence for the note (STOP-5:
`41-mnemonic.md` "### Output class" of ms-shares, `manual-gui 40-mnemonic/4f-ms-shares-split.md:202-203`); CHANGELOG
entries (STOP-6: `CHANGELOG.md` and `docs/manual-gui/CHANGELOG.md`, both under `## [Unreleased]`); the re-captured
transcripts:
- manual (16): 22-first-bundle, 24-recover, 41-bundle-inheritance-cards, 41-bundle-inheritance-json, 41-inheritance,
  41-inspect-ms1, 41-inspect-ms1-json, 41-nostr-evenY-stderr, 41-nostr-nsec-stderr, 41-repair-ms1, 41-repair-ms1-json,
  41-seedqr-decode, 41-seedqr-encode-24, 41-seedqr-encode, qs-23-bundle, qs-26-recover-phrase;
- manual-gui (5): 42-bundle-singlesig-bip84, 44-convert-phrase-to-ms1, 46-derive-child-bip39, 49-seed-xor-roundtrip,
  4b-slip39-roundtrip;
- technical-manual (1): mnemonic-bundle-bip84-abandon;
- `.examples-build/Examples.md` (examples.yml golden; lines 294, 527).

Not in this PR:
- every `docs/manual/src/40-cli-reference/43-ms.md` and `docs/manual-gui/src/60-ms/*` hunk (tk-R; they describe ms
  0.25.0);
- transcripts the `ms` binary produces (manual `43-ms-repair-text.err`, manual-gui `62/63/64-ms-*.err`,
  technical-manual `ms1-*-12word-abandon*.out`): CI installs a pinned ms-cli tag (`manual.yml:175`, v0.21.0), so they
  move with tk-R's repin;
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

## 9. Review class

`review-class.sh <worktree> origin/master` on the scratch change (temp commit, then reset): **C** (12 production files
under `src/`) and **D** (10 test files); REVIEW line "one Sonnet slice". Raised by judgement to **A**: the PR changes a
holder-visible warning that every secret-emitting command prints and adds a funds-relevant note (G-2 kind=funds), and
TK1-A/TK1-E touch seed-reading paths (verify-bundle, xpub-search seed intake, repair). Lenses: s1 Opus (advice lens on
TK1DB-W1/W2 with executed probes, e.g. STOP-1's existing-file case; secret-residue read of every `std::mem::take`
site), s2 Sonnet tests-can-fail.

## 10. Build gate

`C/scripts/build-gate.sh <worktree> origin/master --rows '<§6.2 filter>' --rows-expect 1660` with the
`[mnemonic-toolkit]` section of `build-gate.conf` (fmt with `+1.95.0`, clippy, nextest with `slip39-test-rng`, the
extras including `examples-golden`, `manual-lint`, `manual-gui-lint`, `tm-lint`, `gui-cli-pins`, `shared-ci`), plus the
three `verify-examples` runs of §6.5 (not in the conf; the manual, manual-gui and technical-manual workflows run them).
Not covered by this document's runs: fmt, clippy, the conf extras other than the examples regen.

## 11. Build order

Phase 1 of the Daybreak ms plan: tk-1, me-1 and mr-1 are independent and land in any order, all before ms-1. The
grading's later toolkit PR tk-R (repin to ms-cli 0.25.0, 43-ms.md, 60-ms, ms transcripts) follows ms-1. tk-1's
TK1DB-W1 and ms-1's advisory.rs line must be byte-identical (the grading: "byte-identical"); if the WORDING_REVIEW
outcome or STOP-1 changes the line, both PRs take the same bytes.

## 12. Proposed FOLLOWUPS lines (listed, not committed; direct-pushed after the PR merges; linted with
`followups-lint.py`, `<sha>` = the merge commit)

toolkit:

    - [tk-ms-shares-split-no-passphrase-note] status=closed@<sha> grade=M kind=funds owner=daybreak-tk-1 filed=2026-12-13 src=coordinator/agent-reports/grade-daybreak-ms-1213.md#g-2 repo=mnemonic-toolkit :: mnemonic ms-shares split printed no reminder that shares exclude the BIP-39 passphrase (measured on 0.111.0); mirror of ms MS-10 (2026-12-13: fixed in tk-1)
    - [tk-verify-bundle-full-path-entropy-unwiped] status=closed@<sha> grade=M kind=secret owner=daybreak-tk-1 filed=2026-12-13 src=coordinator/agent-reports/author-fix-daybreak-ms-callers-1213.md#f-7 repo=mnemonic-toolkit :: verify-bundle full-path parent-fingerprint check held decoded ms1 seed entropy in a plain Vec<u8> dropped unwiped (verify_bundle.rs:4295@a02729a7); tk-1 moves it into Zeroizing and adds a lint_zeroize_discipline row (2026-12-13: fixed in tk-1)

descriptor-mnemonic and mnemonic-key (parity copies, not printed by those CLIs):

    - [md-advisory-private-line-parity-daybreak] status=open grade=N kind=ux owner=none filed=2026-12-13 src=coordinator/agent-reports/author-fix-daybreak-ms-callers-1213.md#f-3 repo=descriptor-mnemonic :: md-cli output_advisory.rs:30 PrivateKeyMaterial line (never constructed) and tests/cli_output_class.rs byte_parity_advisory_lines keep the pre-Daybreak text after tk-1 and ms-1 change it; re-sync the copy
    - [mk-advisory-private-line-parity-daybreak] status=open grade=N kind=ux owner=none filed=2026-12-13 src=coordinator/agent-reports/author-fix-daybreak-ms-callers-1213.md#f-3 repo=mnemonic-key :: mk-cli output_advisory.rs:30 PrivateKeyMaterial line (never constructed) and tests/cli_output_class.rs byte_parity_advisory_lines keep the pre-Daybreak text after tk-1 and ms-1 change it; re-sync the copy

## 13. Open points (STOP; not decided here)

- **STOP-1 (TK1DB-W1, existing file).** `umask 077` then `> file.txt` does not tighten a file that already exists:
  measured 2026-12-13, an existing 0644 file stays 0644 after `umask 077; echo x > f`; a new file is 0600. The ruled
  line therefore misleads a holder who overwrites an earlier output. Options: (a) keep the line as ruled; (b) say a new
  file (e.g. `'umask 077' first, then '> new-file.txt'`); (c) other text. Same bytes in ms-1.
- **STOP-2 (4j prose).** The new sentence for `4j-electrum-decrypt.md:112-113` (the GUI output panel, not a shell).
- **STOP-3 (combine).** ms prints the MS-10 note on `combine` too (kind != preimage). The grading's tk-1 item names only
  `split`. Does `mnemonic ms-shares combine` print it?
- **STOP-4 (order).** Where the note goes in `run_split`'s stderr: ms prints it before the advisory; tk's split already
  prints the advisory and then `note: each share is secret material — ...`. Before the advisory (ms order), between,
  or after the existing note?
- **STOP-5 (manual sentence).** The sentence that documents the note in `41-mnemonic.md` "### Output class"
  (ms-shares) and `4f-ms-shares-split.md:202-203` (and 4g if STOP-3 is yes).
- **STOP-6 (CHANGELOG).** The `## [Unreleased]` bullets in `CHANGELOG.md` and `docs/manual-gui/CHANGELOG.md`.
- **STOP-7 (41-mnemonic.md:5111).** The row quotes a truncated advisory (`— redirect or encrypt ...`). Full new line, or
  a truncation, and which?

## 14. Closing rows

- G-2 (`tk-ms-shares-split-no-passphrase-note`, grading's proposed line): closed by tk-1's GREEN (§12 closed form).
- G-6: closed by tk-1 (§8 quotes and transcripts), except the ms-produced transcripts, which tk-R carries.
- MS-01 (advisory half, toolkit side): tk-1 carries the toolkit line; MS-01 closes when ms-1 also lands.
- mnemonic-engrave FOLLOWUPS F-304 (`design/FOLLOWUPS.md:13268@b137cb62`, "ms encode's standing stdout advisory
  recommends a redirect that lands at 0644"): closes when ms-1 and tk-1 have both merged (the ms-1 or me-R PR records
  it).
- MS-05 (`ms-codec-payload-zeroize-public-api`): tk-1 is a precondition; ms-1 records the close.
