# Whole-diff adversarial review: `export-wallet --format coldcard-edge`

Reviewer: Claude Opus 5.5 (independent context), 2026-11-28.
Diff: `git -C /home/user/wt-coldcard-edge diff daf7b26c..HEAD` (commits `4fee807e`, `1e13033c`, `0f793a44`).
Inputs: plan `design/PLAN_export_wallet_coldcard_edge.md` r2 (§7 binding), build report
`design/agent-reports/coldcard-edge-build.md` (treated as unverified), Edge firmware copy `ccfw-r0/ne/`
(`new_edge` @ `825ab7d`).

Verdict: **0 Critical / 1 Important / 7 Minor.**

## What I did

- Read the whole diff, the new emitter `src/wallet_export/coldcard_edge.rs` line by line, and the dispatch,
  restore and `--from-import-json` changes.
- Re-read the firmware sources the checks rest on: `shared/desc_utils.py` (KeyDerivationInfo.parse,
  ExtendedKey.parse_key / validate), `shared/descriptor.py:126-197` (validate: chain, dupes, origins, cap, my
  key), `shared/miniscript.py:815-847` (multi_a / sortedmulti_a compile), `shared/wallet.py:29,520-522,1016-1033`
  (name rule, picker, filename stem), `shared/auth.py:1585-1603` (JSON `name`/`desc`).
- Rebuilt `target/debug/mnemonic` (`cargo build --locked`, dev profile) and ran about 25 adversarial
  invocations.
- Ran two mutation rounds against `--test all export_wallet_coldcard_edge`, then restored with
  `git checkout -- crates`. `git status` was clean afterwards.

## Important

### I-1. A `--descriptor` with mixed networks (xpub + tpub), or one whose network contradicts `--network`, exits 0. Edge refuses that file.

`coldcard_edge.rs:142-232` (`check`) never compares key networks. The template path refuses a mismatch upstream
(exit 2, "network mismatch: … key encodes testnet but mainnet was asserted"). The `--descriptor` path does not.

Failing scenario (run against the built binary):

```
mnemonic export-wallet --format coldcard-edge --descriptor \
  "tr([b8688df1/48'/0'/0'/2']xpub6FQya…/<0;1>/*,sortedmulti_a(2,[28645006/48'/0'/0'/2']xpub6DnEB…/<0;1>/*,[5436d724/87'/0'/0']tpubDCHbTPBTK2GJ…/<0;1>/*))"
→ exit 0, descriptor on stdout, the four success warnings
```

(The tpub is fixture C's xpub re-encoded with tpub version bytes.) The same happens with `--network testnet`
and all-mainnet xpubs: exit 0. Edge's `ExtendedKey.validate` asserts
`self.chain_type == chains.current_key_chain().ctype, "wrong chain"` for **every** key
(`desc_utils.py`, validate, first line). A mixed file is refused on every device mode. A `--network testnet`
file with xpubs is refused in Testnet mode.

This fails closed on the device, so no funds are at risk. It is still exactly the class plan §1 says this
format exists to remove: "several inputs exit 0 with a file Edge refuses". E6 is in the plan's own fact table,
and the template path already refuses the same input. Fix: in `check`, require every key's `xkey.network` to
be the same, and to match `inputs.network` (or the asserted `--network`, whichever `EmitInputs` carries).
Refuse with the template path's wording. Add a row with a mixed descriptor.

## Minor

### M-1. `extension()` returns `"txt"` even when JSON is emitted (`coldcard_edge.rs:49-51`).

Plan §3.3 says "Extension `json`" for the named form. `WalletFormatEmitter::extension()` has no caller anywhere
in `src/`, so this changes no behaviour today. It is a latent trap if a default-filename feature ever uses it.

### M-2. With `--wallet-name`, the `--output` extension warning is skipped (`cmd/export_wallet.rs:854`, `!inputs.wallet_name_user_supplied`).

`--wallet-name v --output vault.desc` exits 0 with no warning. Edge's picker
(`file_picker(suffix=['.txt','.json'])`, `wallet.py:1016`) does not list the file. The plan scopes the warning
to plain output, so this conforms to the plan. But the extension half of E11 applies to the JSON form too;
only the stem half is overridden by `name`. Suggest warning on the extension regardless of form.

### M-3. The warnings print before the `--output` write (`cmd/export_wallet.rs:850-859` vs `:871-873`).

If `std::fs::write` fails, the user sees the four success warnings ("import it with Settings > Miniscript…")
followed by an error and exit 1. This is not a false success, because the exit code is right. It is
misleading text. Move the warning block after the write, or after the stdout `writeln!`.

### M-4. Row 13 does not exercise a cosigner-internal md1 restore.

`restore_md1_multisig_refuses_coldcard_edge` (`tests/export_wallet_coldcard_edge.rs`) covers a NUMS `tr`
md1 (bundle default) and a wsh md1. With the restore refusal mutated away, the NUMS md1 is still refused, by
the emitter's static-key check. The test fails only because its `"restore"` needle is missing. The md1 most
likely to reach exit 0 through restore, a `tr-sortedmulti-a` card with a cosigner internal key, is not
covered. The top-of-`run` refusal (`restore.rs:319-327`) covers it by construction, so this is a test gap,
not a bug.

### M-5. The restore flag-table row (`41-mnemonic.md:1436`) does not mention that `coldcard-edge` is refused.

The prose at `:1650-1651` and manual-gui `4d-restore.md` do mention it, so this is a small gap only.

### M-6. The paired mnemonic-gui `EXPORT_FORMATS` edit is not made.

The edit is described in the build report and left to the caller. The plan allows a draft paired PR, but it
is an open lockstep item until it is opened.

### M-7. Suffix case sensitivity in `output_name_warning` (`coldcard_edge.rs:405`).

`vault.TXT` warns. Whether Edge's picker matches the suffix case-insensitively is not established, so the
warning may be spurious. It is harmless either way (a warning, not a refusal).

## Focus questions answered

1. **Exit 0 with output Edge rejects, or with a descriptor that differs from `--format descriptor`?**
   - The only input I found that exits 0 with a file Edge would reject is I-1 (mixed or contradicting network).
   - Plain output is `inputs.canonical_descriptor.to_string()`, the same expression `DescriptorEmitter` uses.
     The JSON `desc` is the same string, serialized by serde, with escaping verified on `a"b\c`.
   - These inputs are refused, exit 1, stdout empty: `<1;0>/*`, `<0h;1h>/*`, `/0/*`, an extra step before the
     multipath, an unranged internal key, a bare key or x-only leaf key, a 33-key wallet, an empty name, a
     31-character name, a non-ASCII name and a tab in the name.
   - The k>n threshold is refused by the shared gate first (exit 2).
   - On the template path the `@N` labels are correct for an internal key `@1` (checked against the
     builder's leaf order, `pipeline.rs:154-165`).
   - Edge's `sortedmulti_a` sorts the `0x20‖xonly` pushes (`miniscript.py:826-828`), the same order as
     miniscript and the test oracle.
2. **Deviation 1 (depth-0 exemption from "non-empty path") is sound.**
   - At depth 0 the only path length that can pass check 3 is 0, so the literal M-1 rule would refuse every
     depth-0 key and make the plan's own R2 M-2 row unreachable.
   - Edge skips the length check for an empty derivation and, at depth 0, asserts only
     `my_fp() == xfp` ("master xfp mismatch"), which the toolkit enforces.
   - For depth ≥ 1, an empty path (Edge's "blinded" form) is still refused. That was M-1's intent.
   - rust-bitcoin 0.32 already rejects a depth-0 xpub with a non-zero parent fingerprint or child number, so a
     fake "master" cannot reach the check.
   - No hole found.
3. **The tests kill the mutants I tried.**
   - Round 1: I reversed the `multi_a` leaf order in the shared builder (`pipeline.rs`), which moves
     `--format descriptor` as well, so the byte-equality tests cannot catch it. The independent oracle
     `…_hand_built_taproot_multi_a` failed. The sorted oracle correctly did not fail, because order does not
     matter under a sort.
   - Round 1 also killed MAX_KEYS 32→33, disabling the depth-1 parent-fp check and disabling the
     child-number check (each targeted row failed).
   - Round 2: I mapped `TrSortedMultiA` to `"multi_a"` in the builder, and the sorted oracle failed (as did
     rows 1 and 3).
   - Round 2 also killed disabling check 4, removing the `--from-import-json` refusal (both envelope rows)
     and removing the restore refusal (both restore rows).
   - The worktree was restored and is clean.
4. **Stream separation and exit codes are right.**
   - Warnings go only to stderr, and the `--output` file holds only the descriptor and a newline.
   - Every refusal I hit exits 1 (`BadInput`) with empty stdout and no success warning. The exceptions are the
     shared gate's own exit 2s, which correctly come first.
   - See M-3 for the ordering of the warnings around a write failure.
5. **Lockstep and the early refusals are in place.**
   - The CHANGELOG, the FOLLOWUPS entries (two new, two amended), manual `41`/`33`/`37`, manual-gui
     `45`/`4d` and the inventory, `cli_gui_schema` (13) and `FORMATS` (13) are all present.
   - The gaps are M-5 and M-6.
   - The `--from-import-json` refusal is the first statement of `run_from_import_json`, which `run` dispatches
     before anything else is read.
   - The restore refusal is the first statement of `restore::run`, before the md1 dispatch and before stdin is
     read.

## Not checked

- I did not re-run the full suite, fmt, clippy or the manual lint (the implementer ran them).
- I did not run a real Edge device or simulator. The firmware facts were read from source only.
