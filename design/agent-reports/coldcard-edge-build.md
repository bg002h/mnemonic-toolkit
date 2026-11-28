# Build report: `export-wallet --format coldcard-edge`

Implementer: Claude Opus 5.5, 2026-11-28. Worktree `/home/user/wt-coldcard-edge`, branch `wt/coldcard-edge`
(base `daf7b26c`). Plan: `design/PLAN_export_wallet_coldcard_edge.md` r2 (GREEN), §7 Minors applied.

## Commits

- `4fee807e` test(export-wallet): RED rows for --format coldcard-edge
- `1e13033c` feat(export-wallet): --format coldcard-edge, taproot multisig for Coldcard Edge
- (this report) docs(agent-reports): coldcard-edge build report

RED was confirmed before GREEN: every new row failed with `invalid value 'coldcard-edge' for '--format'`, and the
fixture, count and FORMATS rows failed on the missing pointer and value.

## Gates

- `cargo test --locked --workspace` (captured once, `/home/user/wt-coldcard-edge-logs/full-test.log`): **4527 passed,
  0 failed, 34 ignored**. `export_wallet_coldcard_edge`: 33/33 ok. `cli_gui_schema` (13 choices),
  `every_format_meets_the_same_gate_before_its_own_verdict` (13 FORMATS), `cell_6_coldcard_tr_multi_a_refuses`
  (updated fixture) and `partition_is_exact` all pass.
- `cargo fmt --check`: pass. `cargo clippy --locked --all-targets -- -D warnings`: pass.
- `make -C docs/manual lint` with mnemonic, md, ms and mk binaries: **OK**. Skipped by the script: markdownlint-cli2,
  cspell and lychee (not installed), and the `mr` lines (MR_BIN unset). md and mk were built with
  `--target-dir` outside their checkouts, so nothing was written into those checkouts.
- Manual-gui: `check_outline_coverage.py` was run against a scratch copy of mnemonic-gui with the edit below. The
  export-wallet and restore format outlines match there (13 entries each). Against the unpatched checkout they
  mismatch (12 vs 13), as expected until the paired PR lands. The `mk-*` mismatches were already there and have
  nothing to do with this change: the local checkout is not at the pinned tag. `gui-schema-coverage` was not run,
  because it needs the built HTML manual.

## Deviations

1. Check 2's "non-empty path" rule does not apply to depth-0 xpubs. Otherwise the R2 M-2 row
   (`[wrongfp]<master>/<0;1>/*`) could never reach the master-fingerprint rule.
2. The mermaid flowchart in `37-wallet-export.md` was not extended. Changing it orphans the figure cache, and no
   renderer is available here. The prose was updated instead.
3. The taproot envelope fixture is `sparrow-tr-multi-a-nums-2of3.json`, because `import-wallet` refuses the bsms
   taproot fixture.
4. Rows added beyond §5: origin without a path, child-number mismatch, depth-1 parent-fingerprint mismatch, the
   32-key boundary, the 30-character name boundary, and the §3.3 output-name warning.
5. Drifted citation: the format row in `41-mnemonic.md` is at line 1199, not 1396. The inventory JSON was already
   stale (it lacks `bitcoin-core-addresses`), so only `coldcard-edge` was appended to it.

## Paired mnemonic-gui edit (left to the caller)

In `src/schema/mnemonic.rs`, add `"coldcard-edge",` after `"descriptor",` in `EXPORT_FORMATS` (line 199). Change
the RESTORE_FLAGS comment "EXPORT_FORMATS, 12 values since F-679" (line 583) to 13 values.
