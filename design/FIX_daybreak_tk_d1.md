# FIX tk-D1: Daybreak TK-03, TK-04, TK-05 (Sparrow general-policy import refused; md1 display guard after origin recovery; stale Sparrow and Specter docs)

Author: Claude Opus 5.5 (claude-opus-5-5), 2026-12-14. Base: mnemonic-toolkit `origin/master` 20a2e9ad (measured); build on origin/master 61f84f5c or later (tk#339-#341 and the 0.112.0 release commit 61f84f5c touch only CHANGELOG.md of this FIX's files).
Source of every ruling: coordinator `agent-reports/grade-daybreak-tk-1214.md` (the grade; TK-03 ruling, rows TK-03/04/05,
named changes T3a, T3b, T5a, PR plan row tk-D1). The patch: Daybreak `/scratch/code/codex-tmp/daybreak-2026-12-13/integration-2026-12-14/delivery/review-only/evidence/tk/fixes.patch`
(sha256 `8b21e69d9c50c0cb8b0cd195f231a677a63becaa75652d3914ac79b5c34a815c`), only the hunks named in section 2.

**STATUS: all points ruled (section 0).** The base content was run on a scratch commit (section 8); the Q1 fold (the P2TR
code and row) was run by the architect on a scratch copy (section 6).

## 0. Rulings (all five points ruled; none open)

- **Q1 ruled (architect-tk-d1-q1-1214): option (b).** Under `scriptType` `P2TR` a `MULTI` file imports only as `tr(<NUMS or one keystore>,multi_a|sortedmulti_a(k,<the other keystores>))`, every keystore exactly once (the two shapes mnemonic-toolkit 0.107.1 and earlier wrote); any other P2TR `MULTI` script gets the TK-03 refusal. T3a and T3b stay general, with the P2TR sentence in section 4. Code: `taproot_multisig_matches` (section 2, added by this FIX). Row: `sparrow_unsorted_multi::sp_import_p2tr_multi_requires_the_tr_multi_a_shape` (section 6). The section 5 manual texts are unchanged; their "non-Taproot" sentences stay true.
- **Q2 (T3b placement), ruled by the coordinator 12-14.** T3b is the last bullet of `CHANGELOG.md` `## [Unreleased]` at build time (re-ruled by the coordinator 12-14: the 0.112.0 release commit 61f84f5c moved the earlier Unreleased bullets, MS-05 and tk#339's `scripts/install.sh` bullet included, into `## mnemonic-toolkit [0.112.0]`; on 61f84f5c `## [Unreleased]` is empty, so T3b is its only bullet), with the bold lead `**Sparrow import refuses a custom multisig policy (Daybreak TK-03).**` (section 4).
- **Q3 (T3a anchor), ruled by the coordinator 12-14.** T3a is appended at the end of the `design/SPEC_wallet_import_v0_28_0.md:302` paragraph, after "The `--json` envelope gains no field." (section 4).
- **Q4 (T5a markup), ruled by the coordinator 12-14.** Lines 103-106 of `57-coredesc-vs-bip388.md` (the whole parenthetical) are replaced with the T5a sentence, flags in backticks, no parentheses (section 5).
- **Q5 (closing 7190), ruled by the coordinator 12-14.** The released `## mnemonic-toolkit [0.110.0]` CHANGELOG section stays as released; the closing line for `tk-sparrow-docs-legacy-sh-multi-card-refusal` says so (section 11).

## 1. Ids, grades and what changes

| Id | Grade | Change | Why |
|---|---|---|---|
| TK-03 | I | `import-wallet --format sparrow` refuses (exit 2) a `MULTI` file whose script is not a plain `multi`/`sortedmulti` under the wrapper of its `scriptType` with each `@N/**` keystore placeholder exactly once (any order), or, for `P2TR`, not `tr(<NUMS or one keystore>,multi_a|sortedmulti_a(...))` with every keystore exactly once, before the W1 warning and before any rewrite. | Master exits 0 with a rewritten descriptor (`andor(multi(..))` becomes `andor(sortedmulti(..))`) and W1 calls it "the script Sparrow watched"; Sparrow only watches a plain sorted k-of-n (grade TK-03 ruling). A P2TR MULTI file could import with a keystore dropped, as a single-key wallet, or with a key-path key outside the keystores (architect-tk-d1-q1-1214). |
| TK-04 | M | `restore --md1` multisig: one helper `checked_md1_descriptor` (parse, then require `to_string()` equal to the text) is used at the address-derivation parse (old :5155-5169) and on the final rebuilt descriptor (old :5688-5690); the intermediate rebuild at old :5372 is removed and the final rebuild also runs when an own key was found by the seed search. | Closes 6997: the rebuilt descriptor after origin recovery was never re-checked. Hardening; no failing case exists. |
| TK-05 | M | Stale Sparrow/Specter docs: manual 41-mnemonic.md (restore formats list), 45-foreign-formats.md (export refusal sentence), 67-troubleshooting.md (row), 57-coredesc-vs-bip388.md (T5a); manual-gui 45-export-wallet.md (Sparrow threshold text). | The docs call working exports stubs, and say every unsorted card is refused before any seed is read (a legacy `sh(multi)` card exits 64 after the seed read, measured in section 8). |

No flag, no exit-code class and no `--json` field changes. No GUI schema pin changes.

## 2. Hunks taken from fixes.patch (by file, old start line, and fixes.patch line range)

Code (7):
- `crates/mnemonic-toolkit/src/wallet_import/sparrow.rs` @140 (fixes.patch 384-426): adds `multisig_script_matches`.
- `crates/mnemonic-toolkit/src/wallet_import/sparrow.rs` @350 (427-443): the refusal before the W1 rewrite.
- `crates/mnemonic-toolkit/src/cmd/restore.rs` @4877 (86-106): adds `checked_md1_descriptor`.
- `crates/mnemonic-toolkit/src/cmd/restore.rs` @5152 (107-130): the inline guard becomes the helper call.
- `crates/mnemonic-toolkit/src/cmd/restore.rs` @5369 (131-138): removes the intermediate `descriptor = build_desc(&slots, &d)?;`.
- `crates/mnemonic-toolkit/src/cmd/restore.rs` @5685 (139-151): final rebuild also on `!found_by_seed.is_empty()`, then the helper.
- `crates/mnemonic-toolkit/src/cmd/restore.rs` @6049 (152-178): unit module `restored_display_tests`.

Tests (6):
- `crates/mnemonic-toolkit/tests/bughunt_1125.rs` @560 and @569 (448-478): b5 also checks the published descriptor and its first address.
- `crates/mnemonic-toolkit/tests/sparrow_unsorted_multi.rs` @57, @622, @654, @683 (745-858).

Docs (7): manual-gui `45-export-wallet.md` @311 (863-876); manual-gui `4c-import-wallet.md` @134 (881-892);
`41-mnemonic.md` @2237 (928-940) and @2428 (950-959); `45-foreign-formats.md` @353 (986-1000) and @427 (1001-1009);
`67-troubleshooting.md` @43 (1014-1022).

Added by this FIX (not in fixes.patch): one test row, section 9a. Reason: plant P4 (dropping the patch's new
`|| !found_by_seed.is_empty()` condition) survived every patch row, because b5 passes `--origin @1=...`, which makes
`any_asserted` true and rebuilds the descriptor anyway. The new row resolves @0 by the seed search alone.

Added by this FIX (architect Q1): `sparrow.rs` `taproot_multisig_matches` and the `keystores` argument of
`multisig_script_matches` (fix.diff `/scratch/cache/arch-tk-d1-q1/fix.diff`, sha256 `6c7a02583605a4b8176392fa86b2abe67f92954eb3732f53798180a1f81d2c41`, applied on the patch's `sparrow.rs` hunks), and
the row in `tests/sparrow_unsorted_multi.rs` (`red-row.diff`, section 6).

Not taken (other PRs): `restore.rs` @753 (TK-13) and @1507 (TK-14); `4c-import-wallet.md` @246 and `41-mnemonic.md`
@559, @2355 (tk-D2); `45-mr.md` @2963, @4670 (tk-Mmr, MR-05); every other file (tk-D2).

Extraction (run; reproduces the scratch commit's patch content), from an empty directory:
`P=/scratch/code/codex-tmp/daybreak-2026-12-13/integration-2026-12-14/delivery/review-only/evidence/tk/fixes.patch; W=/scratch/cache/fix-tk-d1-1214/work`
`for s in code tests docs; do python3 -I $W/pick-hunks.py $P $W/spec-$s.txt > $s.patch; done` (writes code.patch, tests.patch, docs.patch in the current directory); outputs `code.patch` (sha256 `292657906dd7f009...`),
`tests.patch` (`61e9588f9a35ad6c...`), `docs.patch` (`9ff87849c00eb7dd...`); `git apply` of each on 20a2e9ad: rc 0.

## 3. Holder-visible texts

- TK-03 refusal (stderr, exit 2, stdout empty, the same with `--json`):
  `error: import-wallet: sparrow: parse error: expected a plain multisig matching scriptType and using every keystore exactly once. For a custom policy, use the original descriptor with --format descriptor.`
- TK-04 refusal text is unchanged (moved into the helper verbatim):
  `--md1 internal error: the reconstructed descriptor does not survive a parse→print round-trip (miniscript Display infidelity); refusing rather than print a possibly-unfaithful descriptor. The engraved card remains a faithful backup.`
- W1 is unchanged; it now prints only for a plain `multi(...)` file that passed the check.

## 4. Spec and CHANGELOG (T3a, T3b; the grade's texts with the Q1 architect additions, placement per Q2 and Q3)

**T3a**, `design/SPEC_wallet_import_v0_28_0.md:302` (anchor per Q3):
> A `MULTI` file whose script is not a plain `multi`/`sortedmulti` over every keystore exactly once, under the declared `scriptType`, is refused (exit 2) with: `import-wallet: sparrow: parse error: expected a plain multisig matching scriptType and using every keystore exactly once. For a custom policy, use the original descriptor with --format descriptor.` For `scriptType` `P2TR` the plain shape is the one mnemonic-toolkit 0.107.1 and earlier wrote: `tr(<internal>,multi_a(k,...))` or `tr(<internal>,sortedmulti_a(k,...))`, whose internal key is the BIP-341 NUMS point or one keystore, with every keystore exactly once across the internal key and the leaf, each written as `@N/**` or as that keystore's own `[<fingerprint>/...]<xpub>/<0;1>/*` key, and `k` from 1 to the leaf's key count; it is read as written, with no warning.

And in `design/FIX_tk_sparrow_unsorted_multi.md`, as a new last line of the "**Mixed file** (r2 I1)" bullet (:232-235),
indented five spaces like the bullet's continuation lines:
> Superseded 2026-12-14 (grade-daybreak-tk-1214): a mixed or general-policy MULTI file is refused.

**T3b**, `CHANGELOG.md` `## [Unreleased]` (placement per Q2):
> **Sparrow import refuses a custom multisig policy (Daybreak TK-03).** `import-wallet --format sparrow` now refuses (exit 2) a MULTI file whose script is not a plain multisig over every keystore under its scriptType; it could previously import such a file with exit 0, rewriting a non-Taproot one. For P2TR, only the `tr(NUMS or one keystore, multi_a or sortedmulti_a)` shape that mnemonic-toolkit 0.107.1 and earlier wrote still imports. Use `--format descriptor` with the original descriptor for a custom policy.

## 5. Manual and manual-gui edits (verbatim; anchors are the hunk headers)

The seven docs hunks, exactly as in `docs.patch`:

```diff
--- a/docs/manual-gui/src/40-mnemonic/45-export-wallet.md
+++ b/docs/manual-gui/src/40-mnemonic/45-export-wallet.md
@@ -311,9 +311,10 @@ Sparrow's wallet JSON. **`--threshold` is required for multisig
 templates** under this format (Bitcoin Core / BIP-388 / Coldcard
 / Jade auto-default `K = N`; Sparrow refuses with a missing-info
 error per `docs/manual/src/40-cli-reference/41-mnemonic.md:172`).
-Sparrow publishes the threshold in
-`defaultPolicy.miniscript.script` as `multi(K, ...)` /
-`sortedmulti(K, ...)`.
+The toolkit writes the threshold as `sortedmulti(K, ...)` in
+`defaultPolicy.miniscript.script`. For unsorted multisig, export the
+descriptor to a wallet that preserves key order. Sparrow sorts the keys
+and would derive different addresses.
 
 ### `specter` {#mnemonic-export-wallet-format-specter}
--- a/docs/manual-gui/src/40-mnemonic/4c-import-wallet.md
+++ b/docs/manual-gui/src/40-mnemonic/4c-import-wallet.md
@@ -134,7 +134,10 @@ Blockstream Jade export. Watch-only.
 
 ### `sparrow` {#mnemonic-import-wallet-format-sparrow}
 
-Sparrow wallet JSON. Watch-only.
+Sparrow wallet JSON. Watch-only. For non-Taproot multisig the script
+must match the wallet type and use every keystore exactly once. Plain
+`multi` imports as `sortedmulti` with a warning. If the policy is more
+complex, use the original descriptor in the descriptor format.
 
 ### `specter` {#mnemonic-import-wallet-format-specter}
--- a/docs/manual/src/40-cli-reference/41-mnemonic.md
+++ b/docs/manual/src/40-cli-reference/41-mnemonic.md
@@ -2237,8 +2237,10 @@ mnemonic restore --md1 md1f5przzs... --format bitcoin-core > import.json
 ```
 
 Supported for plain k-of-n cards: `bitcoin-core`, `bip388`, `coldcard`,
-`coldcard-multisig`, `jade`, `sparrow` (not for a taproot card or an unsorted `multi` card:
-refused before any seed is read, exit 2), `electrum`, `bsms`, `descriptor`
+`coldcard-multisig`, `jade`, `sparrow` (Taproot script paths and unsorted
+`wsh(multi(...))` and `sh(wsh(multi(...)))` cards are refused before
+reading a seed with exit 2. Legacy `sh(multi(...))` cards can reach a
+later format refusal with exit 64 after seed entry), `electrum`, `bsms`, `descriptor`
 (`coldcard-edge` is refused by every `restore` route, exit 2: restore with
 `descriptor`, then run `export-wallet --format coldcard-edge --descriptor`)
 (general-policy cards narrow this — descriptor-driven formats emit, k-of-n
@@ -2428,7 +2430,8 @@ With the environment variable `MNEMONIC_NETWORK_JSON=1`, every `mnemonic` run th
```

The @2428 hunk of `41-mnemonic.md` replaces the W1 row of the import-wallet stderr table (the line beginning
`| WARNING (exit 0) | \`warning: import-wallet: sparrow: the file's script is`) and adds one row after it. The replaced
row's parenthetical becomes `(a supported plain multisig file whose script says `multi(...)`. The bundle uses
`sortedmulti`.)`; the added row is:

`| ERROR (exit 2) | \`error: import-wallet: sparrow: parse error: expected a plain multisig matching scriptType and using every keystore exactly once. For a custom policy, use the original descriptor with --format descriptor.\` |`

`45-foreign-formats.md` @353: before the paragraph "A Sparrow multisig file whose script says `multi(...)` ...", add the
paragraph

> For a non-Taproot `MULTI` wallet, the file must contain a plain `multi` or
> `sortedmulti` policy. Its wrapper must match `scriptType` and its `@N/**`
> placeholders must reference every keystore exactly once. A mismatch or a
> custom policy stops the import with exit 2. For a custom policy, obtain
> the original descriptor and use `import-wallet --format descriptor`.

and that paragraph's first words "A Sparrow multisig file" become "A supported Sparrow multisig file".

`45-foreign-formats.md` @427: in "... and so are `wsh-multi` / `sh-wsh-multi` and an unsorted `multi(...)` descriptor on
any path (exit 2): ...", the words "an unsorted `multi(...)` descriptor on any path" become "unsorted `wsh(multi(...))`
and `sh(wsh(multi(...)))` descriptors".

`67-troubleshooting.md` @43: the row `| Sparrow/Specter rejects the file | ... deferral stub | ... |` becomes
`| Sparrow or Specter rejects the file | Wrong format or unsupported policy | Use `--format sparrow` for supported single-sig and sorted multisig, or `--format specter --wallet-name <NAME>` for Specter. For unsorted multisig, use `--format bitcoin-core` with Bitcoin Core. Sparrow sorts the keys even on a descriptor import. |`

**T5a**, `docs/manual/src/50-comparing/57-coredesc-vs-bip388.md` (grade text; span and markup as ruled in Q4):
- :98 `| Sparrow | \`--format bip388\` (sparrow-native export deferred) |` becomes `| Sparrow | \`--format sparrow\` |`.
- :99 `| Specter | \`--format bip388\` (specter-native export deferred) |` becomes `| Specter | \`--format specter --wallet-name <NAME>\` |`.
- :103-106 (the parenthetical) become:
  > Both are implemented. Sparrow sorts multisig keys, even on a descriptor
  > import, so it cannot watch an unsorted `multi()` wallet and `--format sparrow`
  > refuses one. Use `--format bitcoin-core` with Bitcoin Core for it.

The quickstart `52-troubleshooting.md` is already
correct (grade); no edit.

## 6. RED rows (run on 20a2e9ad with only the six test hunks applied)

Command (from the worktree, cargo env per the coordinator standard):
`cargo nextest run --locked -p mnemonic-toolkit --no-fail-fast --test all -E 'test(/^sparrow_unsorted_multi::/) | test(/^bughunt_1125::/)'`
Result: rc=100; 55 run, 51 passed, 4 failed:

| Row (file `tests/sparrow_unsorted_multi.rs`) | Expected failure on 20a2e9ad (measured) |
|---|---|
| `sp_import_mixed_multi_and_sortedmulti_refused_before_warning` | `assertion left == right failed: mixed multi and sortedmulti: exit` left 0, right 2 (:96) |
| `sp_import_multi_requires_plain_policy_for_declared_script_type` | `assertion left == right failed: ambiguous MULTI: exit` left 0, right 2 (:96) |
| `sp_import_w1_escapes_the_script` | `unexpected suffix: stderr`: left starts `warning: import-wallet: sparrow: the file's script is "wsh(multi(2,@0/**,@1/**,@2/**))\u{1b}[31m"`, right is the refusal line (:102) |
| `sp_import_w1_hides_a_script_with_a_private_key` | `inline key: stderr`: left starts `warning: import-wallet: sparrow: the file's script is <script contains a private key; not shown>`, right is the refusal line (:102) |

Added RED row (architect Q1; the P2TR shape), in `tests/sparrow_unsorted_multi.rs` right after `with_script`
(`with_tr_script` helper plus the test; `/scratch/cache/arch-tk-d1-q1/red-row.diff`, sha256 `8794ab890ff37a2984b922639b8a5923960e6f7b8bf0e1ff1ec5a5e53b8eeb36`):
11 scripts must be refused with BAD_MULTI (exit 2, stdout empty) and 4 must import with `bundle.descriptor` = the stated script + `#`;
it collects every mismatch before asserting. Command: `cargo nextest run --locked -p mnemonic-toolkit --no-fail-fast --test all -E 'test(=sparrow_unsorted_multi::sp_import_p2tr_multi_requires_the_tr_multi_a_shape)'`.

| Row | Expected result |
|---|---|
| `sparrow_unsorted_multi::sp_import_p2tr_multi_requires_the_tr_multi_a_shape` | RED (the patch without `taproot_multisig_matches`, measured by the architect): rc=100, `1 test run: 0 passed, 1 failed, 3798 skipped`; 11 `admitted or misrefused` lines (8 exit 0, 3 exit 2 with another text), 0 `refused or rewrote` lines. GREEN (with fix.diff): rc=0, `1 test run: 1 passed, 3798 skipped` |

Filtered GREEN with fix.diff (architect, an earlier, smaller version of the row): rc=0, 304/304 over the sparrow-related files.

TK-04 has no RED row (grade): `bughunt_1125::b5_bip45_purpose_key_is_found_by_the_empty_origin_search` passes on
20a2e9ad with its new asserts, and `cmd::restore::restored_display_tests::md1_rebuilt_descriptor_requires_a_stable_display`
needs the new helper. The added row `bughunt_1125::b5_seed_found_origin_alone_reaches_the_published_descriptor`
(section 9a) also passes on 20a2e9ad's src (measured: rc=0, 2 run, 2 passed with the b5 pair): it guards the removal of
the intermediate rebuild. Their power is shown by plants P3 and P4 (section 7). TK-05 is docs only (no row).

GREEN (scratch commit): the same filter plus `--lib` and `test(=cmd::restore::restored_display_tests::md1_rebuilt_descriptor_requires_a_stable_display)`: rc=0, 56 run, 56 passed before the added rows; 57 with the TK-04 row; 58 with the P2TR row too (gate rows step).

## 7. Plants (each applied alone on the scratch commit, the GREEN filter run, then reverted)

Script: `/scratch/cache/fix-tk-d1-1214/work/run-plants.sh` (plants defined in `plant.py` beside it).

| Plant | Edit | Rows that must fail (measured) |
|---|---|---|
| P1 | sparrow.rs: drop `&& remaining.is_empty()` | `sp_import_multi_requires_plain_policy_for_declared_script_type` (rc=100, 1 failed) |
| P2 | sparrow.rs: the refusal condition becomes `if false && ...` | the four RED rows (rc=100, 4 failed) |
| P3 | restore.rs: `if false && parsed.to_string() != descriptor` in the helper (anchor: the line after `--md1 descriptor parse: {e}`; the same `if` also occurs at :3593) | `cmd::restore::restored_display_tests::md1_rebuilt_descriptor_requires_a_stable_display` (rc=100, 1 failed) |
| P4 | restore.rs: drop `\|\| !found_by_seed.is_empty()` from the final rebuild | with the patch rows only: none (rc=0, 56 passed; survivor). With the added row: `bughunt_1125::b5_seed_found_origin_alone_reaches_the_published_descriptor` fails at its `[73c5da0a/45']` assert (rc=100, 1 failed; `newrow-check.sh`) |

Plants Pa-Pe (architect Q1; fix.diff plus one plant each; `scripts/plants.py`, `scripts/run-rows.sh` in `/scratch/cache/arch-tk-d1-q1`), all rc=100 (killed) by `sp_import_p2tr_multi_requires_the_tr_multi_a_shape`:

| Plant | Edit | Failing lines |
|---|---|---|
| Pa | unused keystore allowed | 2 |
| Pb | fingerprint unchecked | 1 |
| Pc | `k` bound dropped | 1 |
| Pd | duplicate allowed | 1 |
| Pe | unknown internal key allowed | 1 |

(Pd and Pe survived an earlier, smaller version of the row; it was widened with `tr(NUMS,multi_a(2,@0/**,@1/**,@2/**,@1/**))` and the p15 script, then everything was rerun.)

## 8. Run on the scratch commit (TK-03 refusal and its remedy; TK-05 claim)

Probe files written by `/scratch/cache/fix-tk-d1-1214/work/mkprobe.py <fixtures> <out>` from
`tests/fixtures/wallet_import/sparrow-signet-2of3-wsh-multi.json` (signet; the grade's fixture: script set to
`wsh(andor(multi(1,@0/**,@1/**),older(10),pk(@2/**)))`; `andor.txt` is the same policy with the three keystores'
`[fp/48'/1'/0'/2']tpub.../<0;1>/*` keys).

- `mnemonic import-wallet --format sparrow --blob andor-sparrow.json --network signet`: rc=2, stderr exactly the TK-03
  refusal line.
- The printed remedy, `mnemonic import-wallet --format descriptor --blob andor.txt --network signet --json`: rc=0, bundle
  descriptor begins `wsh(andor(multi(1,[73c5da0a/48'/1'/0'/2']tpubDFH9dgzveyD8...` (policy kept, not sorted).
- Q1 probe (before the architect's fold; now refused by `taproot_multisig_matches`): `MULTI`/`P2TR` file, script `tr(@0/**,pk(@1/**))`: rc=0, descriptor `tr([73c5da0a/48'/1'/0'/2']tpub.../<0;1>/*,pk([b8688df1/...`.
- TK-05 @2237 claim (`shmulti-probe.sh`): a legacy `sh(multi(2,...))` signet card, `restore --format sparrow`: no
  `--from`: rc=64 `error: --format sparrow requires --scheme; descriptor passthrough is not supported by Sparrow's
  file-import surface`; `--from phrase=-` with a valid seed: rc=64, same line; with the seed `notaword`: rc=2 `error:
  BIP-39 word count 1 invalid ...`, so the seed is read before the 64 refusal. The new text holds.

## 9. Tests that change

- `sparrow_unsorted_multi.rs`: `HIDDEN` const replaced by `BAD_MULTI`; R22
  `sp_import_mixed_multi_and_sortedmulti_reads_as_sorted_with_warning` replaced by
  `sp_import_mixed_multi_and_sortedmulti_refused_before_warning`; new
  `sp_import_multi_requires_plain_policy_for_declared_script_type`; `sp_import_w1_hides_a_script_with_a_private_key`
  and `sp_import_w1_escapes_the_script` now expect the refusal (their scripts hold an inline key or a trailing escape,
  so they are no longer plain multisig and never reach W1); each still asserts the key is not echoed.
- `bughunt_1125.rs`: `b5_bip45_purpose_key_is_found_by_the_empty_origin_search` gains `--json` and asserts the published
  descriptor round-trips and its first address matches.
- New unit test `cmd::restore::restored_display_tests::md1_rebuilt_descriptor_requires_a_stable_display`.
- `sparrow_unsorted_multi.rs`: new `sp_import_p2tr_multi_requires_the_tr_multi_a_shape` (with the `with_tr_script` helper; architect Q1).
- tests/sparrow_unsorted_multi.rs: `sp_import_multi_requires_plain_policy_for_declared_script_type` also refuses `"wsh(sortedmulti(4,@0/**,@1/**,@2/**))"` and `"wsh(sortedmulti(0,@0/**,@1/**,@2/**))"` (after `"wsh(sortedmulti(2,@0/**,@2/**))"`), and the P2TR row's refused list gains `format!("tr({NUMS},multi_a(0,@0/**,@1/**,@2/**))")` after the `multi_a(4,...)` case (review M1: pins the threshold bounds B3n, B6, B5).
- Not tested, reviewed: plant B8 (dropping the final `checked_md1_descriptor(&descriptor)?;` after the last rebuild) survives every row; no input reaches it without a miniscript Display infidelity (grade: hardening), so the call site is reviewed, not tested.

### 9a. Added row (author; insert in `tests/bughunt_1125.rs` right after `b5_bip45_purpose_key_is_found_by_the_empty_origin_search`, before the `toolkit#4` banner)

Signet (the grade's seed rule); `A` is the file's `abandon ... about` constant (fingerprint 73c5da0a), `B` its
`legal winner ...` constant. Exit 0 is measured (no `--origin`, so no assertion warning; b5's exit 4 comes from it).
Formatted with `cargo fmt` (1.85 and 1.95.0 `--check` rc 0).

```rust
/// tk-D1 (TK-04): the seed search alone resolves an origin (no `--origin`, no
/// mk1, no master key); the published descriptor carries the found origin.
#[test]
fn b5_seed_found_origin_alone_reaches_the_published_descriptor() {
    use md_codec::origin_path::{OriginPath, PathDeclPaths};
    let x = xpub_at(A, "m/45'", "signet");
    let o = run(&[
        "bundle",
        "--network",
        "signet",
        "--descriptor",
        "wsh(sortedmulti(2,@0/**,@1/**))",
        "--slot",
        &format!("@0.xpub={x}"),
        "--slot",
        &format!("@0.fingerprint={FP_A}"),
        "--slot",
        "@0.path=m/45'",
        "--slot",
        &format!("@1.phrase={B}"),
        "--json",
    ]);
    assert_eq!(o.code, 4, "{}", o.stderr);
    let md1 = md1_of(&o.stdout);
    let refs: Vec<&str> = md1.iter().map(|s| s.as_str()).collect();
    let mut d = md_codec::chunk::reassemble(&refs).expect("md1 decodes");
    let PathDeclPaths::Divergent(paths) = &mut d.path_decl.paths else {
        panic!("expected per-key origins");
    };
    paths[0] = OriginPath {
        components: Vec::new(),
    };
    let md1 = md_codec::chunk::split(&d).expect("re-split");
    let r = restore(
        &md1,
        &[
            "--json",
            "--network",
            "signet",
            "--from",
            &format!("phrase={A}"),
        ],
    );
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(r.stderr.contains("at m/45'."), "{}", r.stderr);
    let report: Value = serde_json::from_str(&r.stdout).unwrap();
    let wallet = &report["wallets"][0];
    let published = wallet["descriptor"].as_str().unwrap();
    assert!(published.contains(&format!("[{FP_A}/45']")), "{published}");
    let checked = published
        .parse::<miniscript::Descriptor<miniscript::DescriptorPublicKey>>()
        .unwrap();
    assert_eq!(checked.to_string(), published);
    let first = checked
        .into_single_descriptors()
        .unwrap()
        .remove(0)
        .derive_at_index(0)
        .unwrap()
        .address(bitcoin::Network::Signet)
        .unwrap();
    assert_eq!(wallet["first_addresses"][0], first.to_string());
}
```

Coverage: TK-03 refusal -> the four RED rows + P1, P2; TK-03 permuted plain file still imports -> the permuted assert in
`sp_import_multi_requires_plain_policy_for_declared_script_type`; TK-04 helper -> unit test + P3; TK-04 final rebuild
after a seed-found origin -> the added row (9a) + P4; the published text round-trips -> b5; TK-05 -> gate rows manual-lint, manual-gui-lint, manual audit and doc-flag-lint.

## 10. Build gate and review class

Gate (coordinator): `C/scripts/build-gate.sh <wt> origin/master --rows 'test(/^sparrow_unsorted_multi::/) | test(/^bughunt_1125::/) | test(=cmd::restore::restored_display_tests::md1_rebuilt_descriptor_requires_a_stable_display)' --rows-expect 61` (56 patch rows + the two added rows: 9a and the P2TR row of section 6 + the three rows of review s2: `sp_import_multi_wrapper_must_equal_declared_script_type`, `sp_import_multi_threshold_and_slot_edges`, `sp_import_p2tr_multi_key_identity_and_leaf_bound`).
The conf's `[mnemonic-toolkit]` section does NOT contain the toolkit `manual` job (`make audit`) or the doc-flag-lint
mutation self-test; they are run beside it:
`make -C docs/manual audit MNEMONIC_BIN=$PWD/target/debug/mnemonic MD_BIN=md MS_BIN=ms MK_BIN=mk FIXTURES_DIR=$PWD/crates/mnemonic-toolkit/tests/fixtures/wallet_import`
and `MNEMONIC_BIN=$PWD/target/debug/mnemonic MD_BIN=$(command -v md) MS_BIN=$(command -v ms) MK_BIN=$(command -v mk) bash ci/doc-flag-lint.test.sh`
(md 0.24.0, ms 0.24.0, mk 0.20.0 = the manual.yml pins on origin/master 0e4f7771; measured with the local md 0.23.0, mk 0.19.0: both rc 0).

Results on the scratch commit f62c572a (before the Q1 fold: no P2TR code or row, so 57 rows; 20 hunks + T3a/T3b/T5a as proposed in Q2-Q4 + the added row; dropped
afterwards, saved as `/scratch/cache/fix-tk-d1-1214/work/scratch-f62c572a.patch`): build-gate rc=0, out
`/scratch/cache/fix-tk-d1-1214/gate`: PASS toolchain 1.85.0, fmt, clippy, nextest (5499 run, 5499 passed, 32 skipped),
rows (57 matched), and all 25 extras (metadata-locked through residue-test, including tm-lint, examples-golden,
manual-lint, manual-gui-lint, gui-cli-pins); SKIP mutation (paused until 2099-12-31, Brian 2026-12-04: not incomplete);
receipt: none (conf has no `receipt = full`). Manual audit (`make audit`): rc=0, verify-examples 62 transcripts pass,
anchor-check 9 danglers = baseline. `ci/doc-flag-lint.test.sh`: rc=0, 16 passed, 0 failed.

`review-class.sh <wt> 20a2e9ad`: A (41-mnemonic.md, 45-foreign-formats.md, 57-coredesc-vs-bip388.md,
67-troubleshooting.md), C (restore.rs, sparrow.rs), D (CHANGELOG, two tests, two design files, two manual-gui pages).
Raised by the grade's override to **B** (+A refusal text in sparrow.rs; +B the import descriptor and the restore
descriptor): s1 Opus executed advice and design review that runs the refusal and its remedy (section 8), then s2 Sonnet
tests-can-fail.

## 11. FOLLOWUPS (listed only; direct-pushed after the merge)

The grade's tk-D1 line (append now or at merge, per the coordinator):

    - [tk-sparrow-import-general-policy-multi-misread] status=open grade=I kind=funds owner=daybreak-tk-d1 filed=2026-12-01 src=coordinator/agent-reports/grade-daybreak-tk-1214.md#tk-03 refs=tk-sparrow-unsorted-multi-sorted-addresses repo=tk :: import-wallet --format sparrow reads a MULTI file whose script is a general policy, or whose scriptType disagrees with its script, as a rewritten descriptor with exit 0; Sparrow watches only a plain sorted k-of-n under scriptType. (2026-12-14: regraded I; exit 0 with a descriptor Sparrow never watched fails likelihood clause (1); drongo Wallet.java:787-797 at 6f17dbf8.)

Closing lines after the merge (`<sha>` = the merge commit): `tk-sparrow-import-general-policy-multi-misread`,
`tk-bh1125-r1-m5-rebuilt-descriptor-roundtrip`, `tk-docs-stale-sparrow-troubleshooting`,
`tk-sparrow-docs-legacy-sh-multi-card-refusal` (the released 0.110.0 CHANGELOG section stays as released, Q5), `tk-manual-gui-45-export-wallet-sparrow-sorted`, each a new
line with `status=closed@<sha>` and the other keys carried over.

Proposed new line (architect Q1 observation, out of scope for tk-D1; not graded; direct-pushed after the merge):

    - [tk-bundle-p2tr-internal-multisig-threshold-null] status=open grade=M kind=input owner=none filed=2026-12-14 src=coordinator/agent-reports/architect-tk-d1-q1-1214.md refs=tk-sparrow-import-general-policy-multi-misread repo=tk :: The import bundle's multisig.threshold is null for P2TR one-keystore-internal imports (architect probes p02 and p13) while the descriptor carries k=2; measured only, needs its own triage.
