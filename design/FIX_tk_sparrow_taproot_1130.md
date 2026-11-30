# FIX: `--format sparrow` refuses a taproot script path (export-wallet and restore)

Model: Claude Opus 5.5 (claude-opus-5-5), 2026-11-30. Small-fix track (RULES.md "Authors"). Branch
`fix/tk-sparrow-taproot-1130`, base `origin/master` `eae6e05a` (tk 0.107.1, after tk#240 and tk#242; first written on `bc681b96`). This document's commit
changes no production code and adds no test file; the builder writes the rows of section 6 and the code of section 3
on the same branch.

Source: FOLLOWUPS `tk-sparrow-taproot-multisig-unimportable` (grade I, CONFIRMED by
`coordinator/agent-reports/triage-tk-sparrow-taproot-1130.md`).

Binding ruling: `coordinator/agent-reports/architect-tk-sparrow-taproot-1130.md` (ruled on `7456122a`). It decides
the refusal text and remedy, the exit code, the placement, the three replacement remedies, the golden that changes,
the export-wallet and restore paths, the manual and CHANGELOG lines, and the RED rows. Every holder-visible text
below is copied from the ruling. Section 11 lists the few edits the ruling did not word (all consequential deletions or
reuse of the ruling's own phrases); a reviewer checks those first.

Principle (Brian 2026-11-29, `coordinator/memory/expressive-output-permissive-input.md`): refuse only when the output
would definitely be wrong, and give a remedy. Sparrow's `Wallet.checkWallet` rejects every `MULTI` + `P2TR` file
(Sparrow 2.5.7 / drongo `aa75a9b8`: ScriptType.java:1217-1218 allows P2TR only for `SINGLE_HD`, `SINGLE_SP`;
Wallet.java:2327-2328 throws "Script type of P2TR is not valid for a policy type of MULTI_HD";
OutputDescriptor.java:562-565 "Taproot descriptors with script path spends are not supported"). So the output is
definitely wrong, and this is a refusal, not a warning. The import side stays permissive: taproot Sparrow files that
earlier toolkits wrote are still read (fixture `sparrow-tr-multi-a-nums-2of3.json` and its import tests are unchanged).

The base moved from `7456122a` (ruling) to `bc681b96` (tk#240, export-wallet origin warnings), then to `eae6e05a` (tk#242, bundle index). The ruling's full patch
(`/scratch/cache/arch-tk-sp-1130/fix/scratch-fix.patch`, apply with `git apply -p2`) applies cleanly to `bc681b96` and to `eae6e05a`.
With it applied on `bc681b96`, `cargo nextest run --locked -p mnemonic-toolkit -j 6` gave 4937 passed, 0 failed (author's run,
`/scratch/cache/fix-tk-sp-green.log`). tk#240's warnings do not fire on any row of section 6 (their stderr is exactly
the refusal line).

## 1. Defect

`export-wallet --format sparrow --scheme tr-multi-a|tr-sortedmulti-a` and `restore --md1 <taproot multisig card>
--format sparrow` exit 0 and write `"policyType": "MULTI"` with `"scriptType": "P2TR"`, which Sparrow refuses on
import. Three printed remedies (coldcard.rs:273, jade.rs:49, electrum.rs:65) send the holder to `--format sparrow` for
taproot multisig, and so do the green and bsms refusals. A general taproot card (tap tree, not a k-of-n leaf) on
restore exits 64 with "`--format sparrow requires --scheme`", a flag restore's multisig path does not take (ruling
N2).

## 2. Holder-visible behaviour (after the fix)

### 2.1 Texts (byte-exact stderr lines; each is printed as `error: <text>` + newline)

- **T1, the refusal** (one constant `wallet_export::sparrow::TAPROOT_SCRIPT_PATH_REFUSAL`, re-exported from
  `wallet_export/mod.rs` as `SPARROW_TAPROOT_SCRIPT_PATH_REFUSAL`):
  `error: --format sparrow cannot hold this wallet: Sparrow imports taproot (P2TR) only as a single-signature key-path wallet, and this wallet has a taproot script path (taproot multisig or another tap-script policy). Use --format bitcoin-core or --format descriptor for a watch-only import.`
- **T2, coldcard** (`wallet_export/coldcard.rs:273`; `{}` is `tr-multi-a` or `tr-sortedmulti-a`):
  `error: --format coldcard does not yet support --scheme {} — Coldcard firmware does not currently ingest taproot multisig text exports (tracked by FOLLOWUPS coldcard-tr-multi-a-pending-firmware). Use --format bitcoin-core or --format descriptor for taproot multisig watch-only setup (Sparrow cannot import taproot multisig). For a Coldcard running Edge firmware, use --format coldcard-edge.`
- **T3, jade** (`wallet_export/jade.rs:49`):
  `error: --format jade does not yet support --scheme {} — Blockstream Jade firmware does not currently ingest taproot multisig wallet config (tracked by FOLLOWUPS jade-tr-multi-a-pending-firmware). Use --format bitcoin-core or --format descriptor for taproot multisig watch-only setup (Sparrow cannot import taproot multisig).`
- **T4, electrum** (`wallet_export/electrum.rs:65`):
  `error: --format electrum does not yet support --scheme {} — Electrum's wallet-db does not currently ingest taproot multisig (tracked by FOLLOWUPS electrum-tr-multi-a-pending-libsecp-taproot). Use --format bitcoin-core or --format descriptor for taproot multisig watch-only setup (Sparrow cannot import taproot multisig).`
- **T5, green, taproot multisig only** (`wallet_export/green.rs:38`; chosen when `inputs.script_type ==
  WalletScriptType::P2trMulti`):
  `error: --format green does not support multisig — Blockstream Green's multisig setup is server-mediated (Green Multisig Shield) and not a file-import surface (tracked by FOLLOWUPS green-native-multisig-pending-server-support). Use --format bitcoin-core or --format descriptor for taproot multisig watch-only (Sparrow cannot import taproot multisig).`
  Every other multisig keeps today's text, byte for byte (ending `Use --format bitcoin-core (descriptor) or --format
  sparrow for multisig watch-only.`); fixture `green_multisig_refusal.stderr` is unchanged.
- **T6, bsms import** (`error.rs:863-869`, `BsmsTaprootImportRefused`):
  `error: --format bsms does not support taproot import; BIP-129 §1 prerequisites do not yet include BIP-386. Real import support is tracked at FOLLOWUP `bsms-import-taproot-refusal-parity` (resolved v0.28.7). Use --format bitcoin-core (Core-importable) or --format descriptor for taproot watch-only setup (a Sparrow file holds single-signature taproot only).`
- **T7, bsms emit** (`error.rs:879-886`, `BsmsTaprootRefused`; `({})` is `script_type_short_name`, e.g. `P2trMulti`):
  `error: --format bsms does not support taproot ({}); BIP-129 §1 prerequisites do not yet include BIP-386. Real emit support is tracked at FOLLOWUP `bsms-taproot-emit` and depends on a BIP-129 spec update. Use --format bitcoin-core (Core-importable) or --format descriptor for taproot watch-only setup (a Sparrow file holds single-signature taproot only).`

The source text of T6/T7 is a `\`-continued Rust string; the builder writes the line breaks so the rendered text is
exactly as above (the ruling's patch does; row R7 and `bsms_taproot_refused_variant_p2tr_singlesig` check it).

Unchanged (single-sig `bip86` remedies, which Sparrow holds): coldcard.rs:121 and electrum.rs:76. Also unchanged:
restore.rs:4067-4074 (coldcard/jade master-node cosigner; reached only by non-taproot sortedmulti) and error.rs:946-947
(unsorted multisig; ruling N1, separate triage).

### 2.2 The rules

1. **Scope.** `--format sparrow` refuses with T1 when the wallet has a taproot script path: script type `P2trMulti`
   (`tr-multi-a`, `tr-sortedmulti-a`, any NUMS or cosigner internal key), or `P2tr` whose descriptor has a tap tree
   (`parse_descriptor_lenient` + `tr.tap_tree().is_some()`, the probe `green.rs:49-63` uses). Single-signature `bip86`
   (`tr(@0/**)`, no tap tree) stays allowed on export-wallet and restore (`SINGLE` / `P2TR`, exit 0).
2. **Exit 2**, `ToolkitError::BadInput` (engrave exit-code spec rev 6, ordered tests: test 1 does not apply because the
   scheme name and the card are inputs; test 5 does not apply because no flag waives it; test 6 gives 2).
3. **stdout is empty**; no `--output` file is written. stderr on export-wallet is exactly the T1 line.
4. **No missing-threshold detour.** `SparrowEmitter::collect_missing` (sparrow.rs:31-46) does not add
   `MissingField::Threshold` when `inputs.script_type == WalletScriptType::P2trMulti`, so `--scheme tr-multi-a --format
   sparrow` without `--threshold` gets T1, not the missing-fields block.
5. **Order on export-wallet.** The existing exit-64 check "`--scheme tr-multi-a requires --taproot-internal-key`" still
   comes first (a setting is checked before any input is read). `--format sparrow --descriptor <non-taproot>` keeps its
   exit-64 "requires --scheme" refusal; `--format sparrow --descriptor tr(...)` with a tap tree now gets T1 (exit 2),
   because the T1 check is the first statement of `emit_sparrow_wallet_json`, before the "requires --scheme" check.
6. **Restore refuses before any seed is read.** In `run_multisig`, right after `let k_opt` (restore.rs:4967), when
   `is_taproot` (restore.rs:4924) and `args.format == Some(CliExportFormat::Sparrow)`, return
   `ToolkitError::BadInput(SPARROW_TAPROOT_SCRIPT_PATH_REFUSAL)`. Every taproot card that reaches that point has a
   script leaf (a keypath-only `tr` card is refused earlier, "taproot tree has no script leaf"). Restore's stderr is
   exactly the T1 line: no verification block, no `note: stdout is watch-only` line. With `--from phrase=-` and any
   stdin, the seed is not read (row R6). Inside that `if`, before the `return`, keep the one argv-only flag conflict
   first. If `crate::passphrase_input::reads_stdin(args.passphrase.as_deref(), args.passphrase_stdin)` is true and
   `args.from.as_deref().and_then(|f| f.split_once('=')).map(|(_, v)| v) == Some("-")`, return
   `usage(format!("{} cannot coexist with --from <node>=- (a single stdin cannot serve both)", crate::passphrase_input::stdin_spelling(args.passphrase_stdin)))`.
   That is exit 64, the same text as restore.rs:5150-5153 (exit-code spec rev 6 R2 and test 1: a usage error exits 64
   before any input is read). Restore's stderr is T1 only when that conflict is absent.
7. **`--from-import-json`** is unchanged: `run_from_import_json` refuses every taproot envelope (`P2tr` or `P2trMulti`) for every `--format` before it builds `EmitInputs` (`export_wallet.rs:1039-1051`, "--from-import-json: taproot descriptors are not yet supported on the export-from-envelope path. ..."; exit 2). T1 is not reached on that path.
8. **The other remedies** (T2-T7) name `--format bitcoin-core` and `--format descriptor`, never `--format sparrow`, for
   a taproot multisig or bsms taproot refusal.
9. `--help`, the `gui-schema` output and the GUI are unchanged (no flag or argument changes; `mnemonic-gui`
   `git grep -i sparrow` has no taproot-specific suggestion, per the ruling).

### 2.3 Surfaces (every call site; grep of `emit_sparrow_wallet_json`, `SparrowEmitter`, `emit_payload(` and `is_taproot` at `eae6e05a`; same lines on `bc681b96`)

| Site | What it does | Change |
|---|---|---|
| `src/wallet_export/sparrow.rs:103` `emit_sparrow_wallet_json` | the emitter; the backstop every path reaches | T1 check is its first statement |
| `src/wallet_export/sparrow.rs:51` `SparrowEmitter::emit` | calls the emitter | none |
| `src/wallet_export/sparrow.rs:31` `SparrowEmitter::collect_missing` | threshold check, called from `export_wallet.rs:169` | rule 4 |
| `src/wallet_export/sparrow.rs:193-224` `build_miniscript_script` | `TrMultiA \| TrSortedMultiA` arm (:220) passes the descriptor through | arm returns the T1 `BadInput` (never reached; no panic) |
| `src/cmd/export_wallet.rs:277` `emit_payload` (`CliExportFormat::Sparrow`) | dispatch | none |
| `src/cmd/export_wallet.rs:868` (`run`: `--scheme`, `--descriptor`) | calls `emit_payload` | covered by the emitter |
| `src/cmd/export_wallet.rs:1191` (`run_from_import_json`) | calls `emit_payload` | not reached for taproot: refused earlier at :1039-1051 (rule 7) |
| `src/cmd/restore.rs:3734` (`build_import_payload`, single-sig restore, called at :1018) | calls `emit_payload` | covered by the emitter (`bip86` stays allowed) |
| `src/cmd/restore.rs:4065` (`build_multisig_import_payload`, called at :5662 from `run_multisig`) | calls `emit_payload` | covered by the emitter; reached only if rule 6 did not fire |
| `src/cmd/restore.rs:4967` (`run_multisig`, after `let k_opt`) | — | new early refusal (rule 6) |
| `src/cmd/export_wallet.rs:1300-1460` unit tests calling `emit_payload` | — | none (pass unchanged on the author's run) |

## 3. Code delta (the ruling's reference patch, run by the ruling and by the author; the builder writes the code)

1. `src/wallet_export/sparrow.rs`: add `pub(crate) const TAPROOT_SCRIPT_PATH_REFUSAL` (T1 without `error: `) with a
   doc comment citing ScriptType.java:1217-1218, Wallet.java:2327-2328 and OutputDescriptor.java:562-565; add
   `fn has_taproot_script_path(inputs: &EmitInputs) -> Result<bool, ToolkitError>` (`P2trMulti` → true; `P2tr` →
   tap-tree probe, a parse failure maps to `ToolkitError::DescriptorParse("sparrow taproot probe: {e}")`; other types →
   false); first statement of `emit_sparrow_wallet_json`: `if has_taproot_script_path(inputs)? { return
   Err(BadInput(T1)) }`; rule 4 in `collect_missing`; the `build_miniscript_script` arm returns the same `BadInput`.
   Comment and doc edits (ruling Q2.5): module doc :11-13 becomes "or `P2SH` / `P2SH_P2WSH` / `P2WSH` (multisig). A
   taproot script path (taproot multisig or another tap-script policy) is refused: Sparrow allows P2TR only for
   single-signature wallets."; the `P2trMulti => "P2TR"` comment (:171-173) becomes "Never emitted:
   `emit_sparrow_wallet_json` refuses a taproot script path before this runs (Sparrow allows P2TR for single-sig
   only)."; the `build_miniscript_script` doc (:189-192) drops "Sparrow understands the full BIP-388 form" and says
   "Taproot multisig is refused before this runs".
2. `src/wallet_export/mod.rs`: `pub(crate) use sparrow::TAPROOT_SCRIPT_PATH_REFUSAL as
   SPARROW_TAPROOT_SCRIPT_PATH_REFUSAL;`.
3. `src/cmd/restore.rs`: rule 6, with a comment citing this FIX.
4. `src/wallet_export/coldcard.rs:273`, `jade.rs:49`, `electrum.rs:65`: T2, T3, T4.
5. `src/wallet_export/green.rs:37-39`: the remedy is chosen by script type (T5 for `P2trMulti`, today's text
   otherwise).
6. `src/error.rs:863-886`: T6, T7; the comment at :878 "pointers ({bitcoin-core, sparrow})" becomes "pointers ({bitcoin-core, descriptor})". `src/wallet_export/bsms.rs:24-26` doc: "points users at `--format bitcoin-core` or
   `--format descriptor`".

## 4. Spec delta

1. `design/SPEC_export_wallet_v0_8.md` §7, line 288 (the "Taproot multisig (`tr-multi-a` / `tr-sortedmulti-a`):
   supported by Sparrow as descriptor-passthrough; ..." paragraph) is replaced by:
   "Taproot script paths (FIX_tk_sparrow_taproot_1130): `--format sparrow` refuses `tr-multi-a`, `tr-sortedmulti-a`,
   and a `--descriptor` `tr(...)` with a script tree, on export-wallet and restore, with exit 2 (`BadInput`) and the
   line ``error: <T1>`` (T1 of the FIX, byte-exact), stdout empty. Sparrow imports P2TR only as single-signature
   (drongo ScriptType.java:1217-1218, Wallet.java:2327-2328). `--threshold` is not asked for first. Single-sig `bip86`
   is unchanged."
   The comment at :457 (`P2trMulti, // tr-multi-a / tr-sortedmulti-a (Sparrow + Specter only this cycle)`) becomes
   `P2trMulti, // tr-multi-a / tr-sortedmulti-a (refused by --format sparrow: FIX_tk_sparrow_taproot_1130)`.
2. `design/SPEC_restore_multisig_format_payloads.md` §5, line 71 (the "**taproot** multisig md1 already refused
   upstream at `restore.rs:766` ..." bullet) is replaced by: "- **taproot** cards with `--format sparrow` are refused
   in `run_multisig` right after the card is classified, before any seed is read, with export-wallet's own T1 text (the argv-only stdin conflict, exit 64, is still checked first)
   (FIX_tk_sparrow_taproot_1130; exit 2). The other formats are unchanged."

## 5. Manual, GUI-manual, Examples and CHANGELOG delta (lockstep)

### 5.1 `docs/manual/src/40-cli-reference/41-mnemonic.md`

- **:1492** (the export-wallet `--format` row): "so use `bitcoin-core` or `sparrow` for taproot" becomes "so use
  `bitcoin-core` or `descriptor` for taproot multisig (`sparrow` takes `bip86` only)".
- **Notes, a new bullet right after the `--threshold` bullet (:1660):** "- **`--format sparrow` refuses a taproot script
  path** (`tr-multi-a`, `tr-sortedmulti-a`, or a `--descriptor` `tr(...)` with a script tree; exit 2): Sparrow imports
  P2TR only as single-signature. Use `--format bitcoin-core` or `--format descriptor`."
- **:2111-2112** (was :2102-2103 on `eae6e05a`; master is `f3b4585c` after tk#244) (restore "Supported for plain k-of-n cards:" list): after `sparrow`, insert "(not for a taproot card:
  refused before any seed is read, exit 2)", so the list reads "... `jade`, `sparrow` (not for a taproot card: refused
  before any seed is read, exit 2), `electrum`, `bsms`, `descriptor`".

### 5.2 `docs/manual/src/30-workflows/37-wallet-export.md:459-461`

"use `--format bitcoin-core` (descriptor) or `--format sparrow` (which supports taproot multisig via
descriptor-passthrough)." becomes "use `--format bitcoin-core` (descriptor) or `--format descriptor`; Sparrow has no
taproot multisig wallet type, so `--format sparrow` refuses it."

### 5.3 `docs/manual/src/45-foreign-formats.md`

- **:406-409**, the "Taproot MULTISIG ... *descriptor-passthrough* ..." bullet becomes: "- **Taproot multisig**: not
  emitted (exit 2), since Sparrow allows P2TR only for single-signature wallets. The import side still reads a taproot
  Sparrow file written by toolkit v0.31-v0.107."
- **:429-430**, "taproot-multisig emit is supported via `--scheme tr-multi-a` / `tr-sortedmulti-a`." becomes
  "`--scheme tr-multi-a` / `tr-sortedmulti-a` are refused."
- **:404**, see section 11 item 1.
- **:410**: drop the stale line number, so "(Bip86 per `wallet_export/sparrow.rs:195`)" reads "(Bip86)".

### 5.4 Technical manual

- `docs/technical-manual/src/50-rust-api/54-mnemonic-toolkit-api.md:608`: drop "; taproot multisig keeps `P2TR`
  because Sparrow conveys the script-path `multi_a` / `sortedmulti_a` via the `defaultPolicy.miniscript.script` field,
  not via a separate discriminant" (the sentence then ends at "`sparrow_script_type`)."); also section 11 item 2.
- `54-mnemonic-toolkit-api.md:577` (Sparrow 'Refused shapes'): prepend 'a taproot script path (`tr-multi-a`, `tr-sortedmulti-a`, or a `tr(...)` with a tap tree, on export-wallet or restore) → `BadInput` `TAPROOT_SCRIPT_PATH_REFUSAL`, exit 2, checked first (`wallet_export/sparrow.rs::emit_sparrow_wallet_json`); ', and change 'multisig templates without `--threshold`' to 'non-taproot multisig templates without `--threshold`'.
- `:610`, the "> **Note (Sparrow taproot-multisig checksum stripping).** ..." paragraph is replaced by "> **Note.**
  Taproot script paths are refused (`TAPROOT_SCRIPT_PATH_REFUSAL`)."
- `docs/technical-manual/src/60-back-matter/61-glossary.md:349`: "for `tr-multi-a` / `tr-sortedmulti-a`, the canonical
  descriptor with `#checksum` stripped (Sparrow's policy parser substring-matches on `script`)" becomes "`tr-multi-a` /
  `tr-sortedmulti-a` are refused".
- The compatibility matrix, footnote [c] and `65-troubleshooting.md:208`: section 11 items 3-4.

### 5.5 GUI manual

`docs/manual-gui/tutorial/50-j4-taproot-twin.md:216-217`: "or `--format sparrow` (Sparrow's Taproot-capable JSON)"
becomes "or `--format descriptor`", so the sentence reads "The message points you at the working paths — `--format
bitcoin-core` (Core-importable) or `--format descriptor`. BSMS simply has no Taproot encoding yet; ...". Its transcript
`docs/manual-gui/transcripts/tutorial/tut-j4-19-bsms-unsupported.stderr.txt` is byte-copied from mnemonic-gui and is
**not** edited here: it updates on the GUI's re-capture (FOLLOWUPS line in section 10). Waived until W4 (needs a
released toolkit pinned in the GUI).

### 5.6 `.examples-build/Examples.md` (the `examples` CI job)

Line 1171 (the `export-wallet --format bsms` taproot refusal) becomes the T7 line with `({})` = `(P2trMulti)`. The
builder edits that one line only. The `examples` job regenerates the whole file and diffs it: on `bc681b96` and on `eae6e05a` the
regeneration (`EXAMPLES_BIN_DIR=target/debug bash .examples-build/gen.sh`) already differs from the committed file in two
hunks unrelated to this fix (`225,231d224`, the exit-status help paragraph; `469,471d461`, the
`--multisig-path-family` warning). Those are pre-existing (same on `origin/master`), listed, not folded here. After the
fix, the regenerated file must differ from the committed one in exactly those two hunks.

### 5.7 `CHANGELOG.md`

Under `## [Unreleased]`, a new first subsection (no version bump; the release commit bumps it):

"### `--format sparrow` refuses a taproot script path

- `--format sparrow` refuses a taproot script path (tr-multi-a, tr-sortedmulti-a, and tap-tree descriptors or md1
  cards) with exit 2 and a remedy, on export-wallet and restore (restore refuses before reading a seed). Sparrow
  imports P2TR only as single-signature, so these files were unimportable. The coldcard, jade, electrum, green and bsms
  taproot remedies no longer name `--format sparrow`."

## 6. RED rows

Test file `crates/mnemonic-toolkit/tests/arch_sparrow_tr.rs`, registered in `tests/all.rs` as `mod arch_sparrow_tr;`
(first `mod` line, alphabetical). The file is the ruling's `/scratch/cache/arch-tk-sp-1130/fix/arch_sparrow_tr.rs`
(260 lines), copied verbatim, plus the fold's two changes (the new row `arch_sp_restore_stdin_conflict_is_still_usage` and the M2 assertions: exit 2, and green's byte-exact T5), as built in `/scratch/cache/rv-fix-tk-sp-runs/arch_sparrow_tr.with-i2-m2.rs`; its constant `REFUSAL` is T1 + newline. Command for every row:
`cargo nextest run --locked -p mnemonic-toolkit -j 6 --no-fail-fast --test all -E 'test(/^arch_sparrow_tr::arch_sp_/)'`.

The author ran it on `bc681b96` and again on `eae6e05a` (file copied in, not committed; logs `/scratch/cache/fix-tk-sp-red.log`, `/scratch/cache/fix-tk-sp-red2.log`, the same result; the shell rows below gave byte-identical output on both): 11 run, 4
passed (the controls), 7 failed (the ruling's 11 rows; the fold's new row below makes 12). With the ruling's patch applied (log `/scratch/cache/fix-tk-sp-green.log`): 11 passed; with the I2 fix and the new row, 12 passed.

Shell forms (the author's harness `/scratch/cache/fix-tk-sp-runs/rows.sh`; keys are the test file's `A`, `B`, `C`
(slots `@0..@2` with paths `m/48'/0'/0'/2'`, `m/48'/0'/0'/2'`, `m/87'/0'/0'` and fingerprints `b8688df1`, `28645006`,
`5436d724`), `K0..K2`, `NUMS`; public test keys, no funds). `EX(f, s, t, ik)` = `mnemonic export-wallet --format f
--scheme s [--threshold 2 if t] --multisig-path-family bip87 --network mainnet --taproot-internal-key ik <slots>
--output -`. `RS(d, ...)` = `mnemonic restore --network mainnet --md1 <each card of mnemonic bundle --descriptor d
--network mainnet --json> ...`. stdin is empty for every row.

| Row (test name) | Command | Current output on `bc681b96` and `eae6e05a` (run) | After the fix |
|---|---|---|---|
| `arch_sp_export_tr_multi_a_nums_refused` | `EX(sparrow, tr-multi-a, t, nums)` | exit 0, stdout 1790 bytes with `"policyType": "MULTI"`, `"scriptType": "P2TR"`; stderr `note: stdout is watch-only — public keys only, cannot spend` | exit 2, stdout empty, stderr exactly T1 |
| `arch_sp_export_tr_sortedmulti_a_cosigner_ik_refused` | `EX(sparrow, tr-sortedmulti-a, t, @0)` | exit 0, 1737 bytes, `MULTI` / `P2TR`; the same note | exit 2, stdout empty, T1 |
| `arch_sp_export_without_threshold_gets_the_refusal_not_missing_threshold` | `EX(sparrow, tr-multi-a, no threshold, nums)` | exit 2; stderr `error: mnemonic export-wallet --format sparrow requires the following missing fields:` / `  - threshold (multisig templates require --threshold <K>)` / `Re-invoke with all missing fields supplied.` | exit 2, T1 |
| `arch_sp_export_descriptor_tr_multi_a_refused` | `mnemonic export-wallet --format sparrow --descriptor "tr($NUMS,multi_a(2,$K0,$K1,$K2))" --network mainnet --output -` | exit 64; `error: --format sparrow requires --scheme; descriptor passthrough is not supported by Sparrow's file-import surface` | exit 2, T1 |
| `arch_sp_restore_taproot_cards_refused` (5 cards, `--format sparrow`) | `RS(tr(NUMS,multi_a(2,K0,K1,K2)))`; `RS(tr(NUMS,sortedmulti_a(2,K0,K1,K2)))`; `RS(tr(K0,sortedmulti_a(2,K1,K2)))`; `RS(tr(NUMS,{multi_a(2,K0,K1),pk(K2)}))`; `RS(tr(NUMS,{pk(K0),pk(K1)}))` | cards 1-3: exit 0, stdout 1778 / 1790 / 1725 bytes, `MULTI` / `P2TR`, stderr the "2-of-3 multisig restore" verification block and the watch-only note; cards 4-5: exit 64, `error: --format sparrow requires --scheme; descriptor passthrough is not supported by Sparrow's file-import surface` | each card: exit 2, stdout empty, stderr exactly T1 |
| `arch_sp_restore_refuses_before_reading_the_seed` | `RS(tr(NUMS,multi_a(2,K0,K1,K2)), --from phrase=- --format sparrow)` | exit 2; `error: BIP-39 word count 0 invalid (must be 12, 15, 18, 21, or 24)` | exit 2, T1 |
| `arch_sp_other_taproot_multisig_remedies_do_not_name_sparrow` | `EX(f, tr-multi-a, t, nums)` for f in coldcard, jade, electrum, green, bsms | each exit 2; each stderr names `--format sparrow` (coldcard: "...Use --format bitcoin-core (descriptor) or --format sparrow for taproot multisig watch-only setup. For a Coldcard running Edge firmware, use --format coldcard-edge."; jade, electrum the same remedy; green "...or --format sparrow for multisig watch-only."; bsms "...or --format sparrow (Sparrow JSON, taproot-capable) for taproot watch-only setup.") | each exit 2 (`assert_eq!(o.code, 2)`); for green the whole stderr is byte-exact `"error: <T5>\n"`; stderr is T2, T3, T4, T5, T7 (`P2trMulti`): none names `--format sparrow`, all name `--format descriptor` |
| `arch_sp_restore_stdin_conflict_is_still_usage` | for each of `--passphrase-stdin` and `--passphrase -`: `RS(tr(NUMS,multi_a(2,K0,K1,K2)), --from phrase=- <pp> --format sparrow)` | exit 2 with T1 (RED against the reference patch alone) | exit 64, empty stdout, stderr ends `cannot coexist with --from <node>=- (a single stdin cannot serve both)\n` |

Controls (pass before and after; the builder sees them pass on the RED commit too):
`arch_sp_export_bip86_single_sig_stays_allowed` (export `--scheme bip86 --format sparrow`: exit 0, `SINGLE` / `P2TR`),
`arch_sp_restore_bip86_single_sig_stays_allowed` (restore of the BIP-39 test mnemonic `abandon ... about` on signet
via `@env:`, `--scheme bip86 --format sparrow`: exit 0, `SINGLE` / `P2TR`), `arch_sp_remedy_formats_work_for_tr_multi_a`
and `arch_sp_restore_remedy_formats_work` (`--format bitcoin-core` and `--format descriptor`: exit 0, stdout contains
`multi_a(2,`).

The author's shell run after the fix (`/scratch/cache/fix-tk-sp-runs/green-shell.txt`): every row above exits 2 with
stdout empty and stderr exactly its "after" line (restore rows print no verification block and no note).

## 7. Coverage (ruling sentence → rows)

| Ruling | Rows |
|---|---|
| Q1 refusal text, exit 2, `tr-multi-a` NUMS / cosigner key | `arch_sp_export_tr_multi_a_nums_refused`, `arch_sp_export_tr_sortedmulti_a_cosigner_ik_refused`, cell_5 golden |
| Q1 scope: any tap-script path (N2) | `arch_sp_export_descriptor_tr_multi_a_refused`, `arch_sp_restore_taproot_cards_refused` (cards 4-5) |
| rule 6 (argv-only stdin conflict stays exit 64, rev 6 test 1) | `arch_sp_restore_stdin_conflict_is_still_usage` |
| Q1 `bip86` stays allowed | the two `bip86` controls |
| Q2.1 emitter backstop (export `--scheme` / `--descriptor`, restore both arms) | export rows, restore rows; `phase3_sparrow_refuses_this_wallet_past_the_gate_both_wrappers` (`tr` arm) |
| Q2.2 no threshold detour | `arch_sp_export_without_threshold_gets_the_refusal_not_missing_threshold` |
| Q2.3 restore refuses before the seed | `arch_sp_restore_refuses_before_reading_the_seed` |
| Q2.4 the 64 internal-key check still first | unchanged existing tests (`--scheme tr-multi-a` without `--taproot-internal-key`) |
| Q3 remedies T2-T7 | `arch_sp_other_taproot_multisig_remedies_do_not_name_sparrow`; the coldcard/jade/electrum stderr fixtures; `bsms_4line_taproot_multisig_refused_carries_full_v0_28_diagnostic`; `bsms_taproot_refused_variant_p2tr_singlesig` |
| Q3 the remedies work | `arch_sp_remedy_formats_work_for_tr_multi_a`, `arch_sp_restore_remedy_formats_work` |
| Q4 the golden | `cell_5_sparrow_tr_multi_a_nums_2of3_refused_byte_exact` |
| rule 7 | no row: the existing envelope taproot refusal, unchanged |

## 8. Tests that change

With the code alone, these 7 fail; with the edits below all pass (the ruling's run; the author's run on `bc681b96`
with the full patch: 4937 passed).

1. `crates/mnemonic-toolkit/tests/cli_export_wallet_sparrow.rs::cell_5_sparrow_tr_multi_a_nums_2of3_byte_exact`
   (:206) is renamed `cell_5_sparrow_tr_multi_a_nums_2of3_refused_byte_exact`, same argv; it asserts
   `.failure().code(2)`, empty stdout, and stderr byte-equal to the new fixture
   `tests/export_wallet/sparrow_refusal_tr_multi_a.stderr` (T1 + newline). Its doc comment cites ScriptType.java:1217-1218
   and Wallet.java:2327-2328. The constant `FIXTURE_TR_MULTI_A_NUMS_2OF3` (:28) is renamed `FIXTURE_REFUSAL_TR_MULTI_A`;
   `tests/export_wallet/sparrow_tr_multi_a_nums_2of3.json` is deleted.
2. `tests/cli_export_wallet_allow.rs::phase3_sparrow_refuses_this_wallet_past_the_gate_both_wrappers` (:1093): the
   `tr` arm expects exit 2 and stderr containing `--format sparrow cannot hold this wallet: Sparrow imports taproot
   (P2TR) only`; the `wsh` arm keeps 64 and "requires --scheme; descriptor passthrough is not supported". Both still
   require `FIRED: sigless-branch` and empty stdout.
3. `tests/cli_export_wallet_coldcard.rs::cell_6_coldcard_tr_multi_a_refuses` (:339), fixture
   `tests/export_wallet/coldcard_refusal_tr_multi_a.stderr`: T2 with `tr-multi-a`.
4. `tests/cli_export_wallet_jade.rs::cell_5_jade_tr_multi_a_refuses` (:182), fixture
   `tests/export_wallet/jade_refusal_tr_multi_a.stderr`: T3 with `tr-multi-a`.
5. `tests/cli_export_wallet_electrum.rs::cell_3_electrum_tr_multi_a_refuses_byte_exact` (:125), fixture
   `tests/export_wallet/electrum_tr_multi_a_refusal.stderr`: T4 with `tr-multi-a`.
6. `tests/cli_export_wallet_bsms.rs::bsms_4line_taproot_multisig_refused_carries_full_v0_28_diagnostic` (:320; the
   assertion at :384): `--format descriptor` in place of `--format sparrow`.
7. `src/error.rs` `tests::bsms_taproot_refused_variant_p2tr_singlesig` (:2100; the assertion at :2125): `--format
   descriptor` in place of `--format sparrow`.

Not changed: the import-side fixture `sparrow-tr-multi-a-nums-2of3.json` and its tests; `green_multisig_refusal.stderr`;
`cli_export_wallet_unsorted_multi_refusal.rs` (ruling N1 is a separate triage).

## 9. Gate (the builder runs it once on the GREEN head; capture to a file and grep it)

`coordinator/scripts/build-gate.sh <worktree> origin/master --no-mutation` (section `[mnemonic-toolkit]`; exit 3 alone
is a pass), plus the CI jobs this change touches, locally or as green CI on the head: `manual.yml` (`make -C
docs/manual audit` with `MNEMONIC_BIN` the GREEN build, and the `ci/doc-flag-lint.test.sh` mutation self-test),
`technical-manual.yml`, `manual-gui.yml`, `changelog-check.yml`, and `examples.yml` (section 5.6: only the two
pre-existing hunks may remain). Toolkit-manual transcripts that need unreleased
md/mk/ms/mt builds are waived until W4 (the builder names each). The `tut-j4-19` GUI transcript is waived until W4
(section 5.5).

## 10. FOLLOWUPS (not appended in this branch; each line is direct-pushed after the merge)

From the ruling, verbatim:

- `- [tk-sparrow-unsorted-multi-sorted-addresses] status=open grade=C kind=funds owner=none filed=2026-11-30 src=coordinator/agent-reports/architect-tk-sparrow-taproot-1130.md#n1 refs=tk-sparrow-taproot-multisig-unimportable repo=tk :: proposed C, needs triage: --format sparrow for unsorted wsh-multi/sh-wsh-multi (export-wallet and restore) exits 0, but Sparrow 2.5.7 builds every MULTI_HD address from lexicographically sorted keys (Wallet.java:734-737, ScriptType.java:323), so Sparrow shows the sortedmulti addresses (bc1qup4p... where the wallet's real first address is bc1qa8uu...); error.rs:947 and green.rs:38 recommend sparrow for it, and cli_export_wallet_unsorted_multi_refusal.rs:329-330 pins it as faithful.`
- `- [tk-restore-format-refusals-after-seed-read] status=open grade=M kind=ux owner=none filed=2026-11-30 src=coordinator/agent-reports/architect-tk-sparrow-taproot-1130.md#n3 repo=tk :: restore --md1 refuses --format coldcard/jade/electrum/green/specter for a card they cannot hold only after reading the --from seed, and the taproot ones say "does not yet support --scheme tr-..." to a holder who gave no --scheme; refuse after the step-3 classification as sparrow now does, and name the card's shape, not a flag.`
- `- [gui-tut-j4-19-recapture-bsms-remedy] status=open grade=N kind=docs owner=none filed=2026-11-30 src=coordinator/agent-reports/architect-tk-sparrow-taproot-1130.md#q3 repo=mnemonic-gui :: after the GUI pins the toolkit release carrying the sparrow taproot refusal, re-capture tut-j4-19-bsms-unsupported (stderr transcript and run screenshot; the remedy now names --format descriptor, not sparrow) and re-copy it to toolkit docs/manual-gui/transcripts/tutorial/.`
- On merge, the record closes: `- [tk-sparrow-taproot-multisig-unimportable] status=closed@<merge-sha> grade=I kind=ux owner=none filed=2026-11-30 src=coordinator/agent-reports/architect-tk-sparrow-taproot-1130.md repo=tk :: --format sparrow refuses any taproot script path (exit 2, remedy bitcoin-core/descriptor) on export-wallet and restore; taproot remedies no longer name sparrow (2026-11-30: fixed).`

## 11. Edits the ruling did not word (author; consequential only, a reviewer confirms)

Each is a deletion of a sentence the fix makes false, or a reuse of the ruling's own phrase. None is an stderr text,
an exit code or a refusal.

1. `45-foreign-formats.md:404` "Sparrow's emit side ships taproot wallets in two shapes:" becomes "Sparrow taproot
   wallet files come in two shapes (the toolkit emits only the second):". Without it, the line introduces a bullet that
   now says "not emitted".
2. `54-mnemonic-toolkit-api.md:608`, the last sentence: drop " for non-taproot-multisig templates, and the canonical
   descriptor (with `#checksum` stripped — see Note below) for `tr-multi-a` / `tr-sortedmulti-a`", so it ends "...
   (`pkh(@0/**)` / `sh(wpkh(@0/**))` / `wpkh(@0/**)` / `tr(@0/**)` / `wsh(multi(K,@0/**,...))` / etc.)." (the Note it
   cites is replaced by the ruling).
3. `54-mnemonic-toolkit-api.md:728-729` (compatibility matrix, the two taproot multisig rows): the `sparrow` cell
   `✓ [b], [c]` becomes `R:taproot [c]`. Footnote [c] (:735) becomes "- **[c]** Sparrow refuses a taproot script path
   (`TAPROOT_SCRIPT_PATH_REFUSAL`, `BadInput`, exit 2): Sparrow allows P2TR only for single-signature wallets
   (`wallet_export/sparrow.rs::emit_sparrow_wallet_json`)." The other rows' `[c]` marks are removed from the `sparrow`
   column (`✓ [c]` becomes `✓`; `✓ [b], [c]` on the two non-taproot multisig rows becomes `✓ [b]`), since [c] now
   describes only the refusal.
4. `docs/technical-manual/src/60-back-matter/65-troubleshooting.md:208`: in "(`bitcoin-core` / `bip388` / `sparrow` /
   `specter`)" drop "`sparrow` / ", giving "(`bitcoin-core` / `bip388` / `specter`)".
5. Section 4 (both spec paragraphs) and the CHANGELOG subsection heading of 5.7, which reuses the ruling's own phrase
   "`--format sparrow` refuses a taproot script path" (the 41-mnemonic.md Notes bullet).

Not edited, recorded only: `SPEC_export_wallet_v0_8.md:308` and `wallet_export/specter.rs` say Specter takes taproot
multisig "as descriptor-passthrough (same as Sparrow)". Whether Specter Desktop imports it was not checked by the ruling
or here; out of scope.
