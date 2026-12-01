# FIX: `--format sparrow` refuses an unsorted multisig (export-wallet and restore)

Model: Claude Opus 5.5 (claude-opus-5-5), 2026-12-01. Small-fix track (RULES.md "Authors"). Branch
`fix/tk-sparrow-unsorted-multi`, base `origin/master` `c718e49e` (tk 0.108.0; first written on `d2b0f309`, and
`c718e49e` changes only two lines of the technical manual that this document does not cite). This document's commit
changes no production code and adds no test file. The builder writes the code of section 4 and the rows of section 7
on the same branch.

Source: FOLLOWUPS `tk-sparrow-unsorted-multi-sorted-addresses` (filed grade C, design/FOLLOWUPS.md:7116), CONFIRMED
by `coordinator/agent-reports/triage-tk-sparrow-unsorted-1201.md` (proposed C). Found as N1 of
`coordinator/agent-reports/architect-tk-sparrow-taproot-1130.md` (lines 95-106).

Every file:line below is at `c718e49e` unless marked otherwise. Every exit code and stderr line in sections 2 and 7
was produced by running the binary built from `c718e49e` (and from `d2b0f309`, identical source under `crates/`),
and by running the same binary with the scratch patch of section 4 applied (patch kept at
`/scratch/cache/tk-sp-unsorted-red/scratch-fix.patch`, not committed; runner `/scratch/cache/tk-sp-unsorted-red/runs.sh`,
logs `master.log` and `fix.log` in the same directory).

## 1. Grade

**C (Critical). I agree with the triage's proposed C.**

The likelihood test (RULES-main.md:223-228) makes a finding Minor only when ALL of these hold: (1) the tool fails
closed, (2) no printed command fails as printed, (3) the path needs two or more unusual conditions. Here (1) fails.
`export-wallet --format sparrow --scheme wsh-multi` exits 0 with no warning (rows R1, R2, R4, R5, R6 below). It writes
a Sparrow wallet file that Sparrow reads as a different wallet. So the result is wrong, and "a wrong result ... stays
C/I however rare".

- **Why it is wrong.** Sparrow 2.5.7 (drongo pin `aa75a9b8`) builds every `MULTI_HD` address from
  `ScriptType.MULTISIG.getOutputScript(threshold, pubKeys)` (Wallet.java:734-737). That method sorts the keys
  (ScriptType.java:323, `pubKeyBytes.sort(new Utils.LexicographicByteArrayComparator())`). Only the threshold is read
  from the `"script"` text (Miniscript.java:10 `MULTI_PATTERN`). I re-checked the three lines by grep in the triage's
  saved copies, `/scratch/cache/sp/`. Sparrow says so itself in its legacy import dialog (SettingsController.java:492):
  "Sparrow supports BIP67 compatible multisig wallets only".
- **Wrong addresses, measured.** These are signet keys from the BIP-39 test phrases at m/48'/1'/0'/2' (fingerprints
  73c5da0a, b8688df1, 28645006). `export-wallet --format bitcoin-core-addresses --descriptor` gives these first
  receive addresses:
  - the real wallet, `wsh(multi(2,...))` in slot order: `tb1qalrwdku89g9efq8kr8tdkuccpqhhshr0dsmsy32tc4sxl953t95qgjlspj`
  - the wallet Sparrow builds, the same keys as `sortedmulti`: `tb1qr3az57pxl8z7q6d9q7v0fmeaphuwe3z0ghvkjr457ch4vqwmtkasmn0gme`

  This matches the triage, which also checked it with bitcoind `deriveaddresses`.
- **Why C and not I.** The output is a watch-only wallet. A holder who receives into Sparrow's addresses funds the
  sortedmulti script, not the script on their engraved md1 card. A later restore from the cards gives a wallet that
  does not see those coins. The tool also sends holders there. The H10 refusal text tells an electrum, coldcard or
  jade user to use `--format sparrow` "which preserve literal multi(...) key order" (error.rs:922), and the green
  refusal does the same (wallet_export/green.rs:40). The exposure needs one explicit choice (`wsh-multi` or
  `sh-wsh-multi`, which is uncommon) and nothing else. That one condition does not lower a wrong-address export below C.

## 2. Defect (measured at `c718e49e`)

| Path | Today | Evidence |
|---|---|---|
| `export-wallet --format sparrow --scheme wsh-multi` | exit 0, `"policyType": "MULTI"`, `"script": "wsh(multi(2,@0/**,@1/**,@2/**))"` | R1 |
| `export-wallet --format sparrow --scheme sh-wsh-multi` | exit 0, `"script": "sh(wsh(multi(2,@0/**,@1/**,@2/**)))"` | R2 |
| `export-wallet --format sparrow --from-import-json <wsh(multi) envelope>` | exit 0, the same file | R4 |
| `restore --md1 <wsh(multi) card> --format sparrow` | exit 0, the same file | R5 |
| `restore --md1 <sh(wsh(multi)) card> --format sparrow` | exit 0, the same file | R6 |
| `export-wallet --format sparrow --descriptor 'wsh(multi(...))'` | exit 64, "requires --scheme" (safe, but not the H10 text) | R3 |
| remedy text of the electrum / coldcard / coldcard-multisig / jade H10 refusal | names `--format sparrow` as faithful | R9 |
| remedy text of the green multisig refusal, unsorted input | names `--format sparrow` | R8 |

The sorted file and the unsorted file differ only in `"name"` and `"script"`, and the keystores are identical (the
triage's diff). So in Sparrow they are the same sortedmulti wallet.

## 3. Holder-visible behaviour after the fix

### 3.1 Texts (byte-exact stderr lines; each prints as `error: <text>` and a newline)

**U1, the unsorted-multisig refusal** (`ToolkitError::ExportWalletUnsortedMultisigUnsupported { format }`,
error.rs:921-923; one text shared by electrum, coldcard, coldcard-multisig, jade and now sparrow; `{format}` is the
format name).

Old:
`error: --format {format} cannot faithfully export an UNSORTED multisig (wsh-multi / sh-wsh-multi): the {format} multisig file format is BIP-67 sortedmulti-only and would silently reorder the keys, changing the witnessScript and every address. Use --format descriptor, --format bitcoin-core, or --format sparrow (which preserve literal multi(...) key order), or use a sortedmulti template if BIP-67 ordering is intended.`

New:
`error: --format {format} cannot faithfully export an UNSORTED multisig (wsh-multi / sh-wsh-multi): the {format} multisig file format is BIP-67 sortedmulti-only and would silently reorder the keys, changing the witnessScript and every address. Use --format descriptor or --format bitcoin-core (which preserve literal multi(...) key order), or use a sortedmulti scheme if BIP-67 ordering is intended.`

Rendered for sparrow (measured with the scratch patch, rows R1-R7 and R10):
`error: --format sparrow cannot faithfully export an UNSORTED multisig (wsh-multi / sh-wsh-multi): the sparrow multisig file format is BIP-67 sortedmulti-only and would silently reorder the keys, changing the witnessScript and every address. Use --format descriptor or --format bitcoin-core (which preserve literal multi(...) key order), or use a sortedmulti scheme if BIP-67 ordering is intended.`

**U2, green, unsorted multisig only** (wallet_export/green.rs:37-41). This text is chosen when the input is an
unsorted multisig: `inputs.template` is `WshMulti` or `ShWshMulti`, or `inputs.canonical_descriptor` contains
`multi(` and not `sortedmulti(`. The `P2trMulti` arm is tested first and is unchanged.

New:
`error: --format green does not support multisig — Blockstream Green's multisig setup is server-mediated (Green Multisig Shield) and not a file-import surface (tracked by FOLLOWUPS green-native-multisig-pending-server-support). Use --format bitcoin-core or --format descriptor for unsorted multisig watch-only (Sparrow sorts multisig keys).`

Every other non-taproot multisig (sorted) keeps today's text byte for byte. It ends `Use --format bitcoin-core
(descriptor) or --format sparrow for multisig watch-only.` (row C6). The fixture `green_multisig_refusal.stderr` is
`wsh-sortedmulti` and does not change.

### 3.2 The rules

1. **Scope.** `--format sparrow` refuses with U1 (format `sparrow`) whenever the H10 guard of `emit_payload` refuses
   the field-less formats. `Sparrow` joins both arms:
   - the resolved-template arm (export_wallet.rs:204-217; `inputs.template` is `WshMulti` or `ShWshMulti`). It covers
     `--scheme`, `--from-import-json` (its template is derived from the envelope) and restore of a plain card.
   - the direct-descriptor arm (export_wallet.rs:228-247; `template == None`, `script_type` is `P2wshMulti` or
     `P2shP2wshMulti`, the descriptor contains `multi(` and not `sortedmulti(`). It covers `--descriptor` and
     restore's faithful arm (override cards, non-standard use-site, general wsh policies; read from
     restore.rs:3999-4040, not run for those cards).

   Sorted multisig, single-sig and legacy `sh(multi(...))` (`P2shMulti`) are unchanged.
2. **Exit 2**, `ExportWalletUnsortedMultisigUnsupported` (error.rs:676 maps it to `INVALID`). This is the existing
   variant and its existing exit code. No new variant or kind is added.
3. **stdout is empty.** No `--output` file is written. On export-wallet, stderr is exactly the U1 line (R1-R4).
4. **No missing-threshold detour.** `SparrowEmitter::collect_missing` (wallet_export/sparrow.rs:32-55) does not add
   `MissingField::Threshold` when the template is `WshMulti` or `ShWshMulti`. So `--scheme wsh-multi --format sparrow`
   without `--threshold` gets U1, not the missing-fields block (R10). Today it gets the missing-fields block (exit 2),
   then U1 on the rerun. DECIDED: the same as rule 4 of FIX_tk_sparrow_taproot_1130, so one answer costs one step.
5. **Restore refuses before any seed is read.** `run_multisig` (restore.rs:4967-4991) already refuses a taproot card
   for sparrow there. The same `if` also fires for an unsorted multisig card:
   - **The predicate.** The card is not taproot, its tree root is `Wsh` or `Sh` with a single `Wsh` child, and below
     that it holds a `Tag::Multi` node and no `Tag::SortedMulti` node. Walk `Body::Children` and
     `Body::Variable { children }`.
   - **Why it is the guard's predicate.** For a `wsh` or `sh(wsh)` card it is exactly the set that the two H10 arms
     refuse later in `emit_payload`. The reconstructed descriptor contains `multi(` iff the tree holds a `Multi` or
     `SortedMulti` node, and contains `sortedmulti(` iff it holds a `SortedMulti` node.
   - **Order.** The argv-only usage conflict (`--passphrase-stdin` with `--from <node>=-`, exit 64, the existing text)
     is checked first, as for taproot (R11). Then the code returns
     `ToolkitError::ExportWalletUnsortedMultisigUnsupported { format: "sparrow" }`.
   - **Output.** Restore's stderr is exactly the U1 line: no verification block and no `note: stdout is watch-only`
     line (R5, R6). With `--from phrase=-` and an empty stdin, the seed is not read (R7).
   - **Backstop.** The `emit_payload` arms stay, so any card this predicate misses is still refused after the seed is
     read.
6. **The `--descriptor` path changes class.** `export-wallet --format sparrow --descriptor <unsorted wsh or sh(wsh)>`
   moves from exit 64 ("requires --scheme") to exit 2 with U1 (R3). This includes a general miniscript policy that
   holds an unsorted `multi(` (the `rcw_wsh` fixture). `--descriptor wsh(sortedmulti(...))` keeps exit 64, "requires
   --scheme" (C7).
   DECIDED: Sparrow takes the same two arms as the three formats it joins. Electrum gets U1 for that general policy
   today, so this is the existing H10 shape (the brief: "the same H10 guard shape"). Both outcomes refuse, so funds are
   not at stake. The text names `wsh-multi / sh-wsh-multi` for a general policy for all four formats; that is filed
   as a Minor FOLLOWUPS line (section 11).
7. **Remedies.** No refusal or note sends an unsorted-multisig holder to `--format sparrow` (U1, U2).
   - Unchanged: restore.rs:4067-4074, the coldcard/jade master-node cosigner remedy that names sparrow. The H10 guard
     runs before `ColdcardEmitter::emit` in `emit_payload`, so an unsorted wallet never reaches it.
   - Unchanged: the bip86 remedies, coldcard.rs:121 and electrum.rs:76.
8. **Import is unchanged by this fix.** `import-wallet --format sparrow` of a file whose `"script"` is
   `wsh(multi(...))` still yields `wsh(multi(...))` (exit 0, measured on the R1 file). Whether it should is an open
   funds question (section 12, STOP). It is not decided here.
9. `--help`, `gui-schema` and the GUI form schema do not change, because no flag or value changes.

### 3.3 Surfaces (grep of `emit_payload(`, `ExportWalletUnsortedMultisigUnsupported` and `is_taproot && args.format` at `c718e49e`)

| Site | What it does | Change |
|---|---|---|
| `src/cmd/export_wallet.rs:189-217` H10 arm 1 and comment | template arm | add `CliExportFormat::Sparrow`; the comment (below) |
| `src/cmd/export_wallet.rs:219-247` H10 arm 2 | descriptor arm | add `CliExportFormat::Sparrow` |
| `src/cmd/export_wallet.rs:868` (`run`) and `:1191` (`run_from_import_json`) | call `emit_payload` | none (covered) |
| `src/cmd/restore.rs:4065` (`build_multisig_import_payload`) | calls `emit_payload` | none (backstop) |
| `src/cmd/restore.rs:4967-4991` (`run_multisig`) | early sparrow refusal | rule 5 |
| `src/cmd/restore.rs:3734` (`build_import_payload`, single-sig) | calls `emit_payload` | none (single-sig is never multisig) |
| `src/error.rs:169-175` variant doc, `:921-923` text | U1 | doc and text |
| `src/wallet_export/green.rs:37-41` | green remedy | U2 |
| `src/wallet_export/sparrow.rs:32-55` `collect_missing` | threshold check | rule 4 |

## 4. Code delta (the builder writes it; the scratch patch below was run)

The scratch patch (`/scratch/cache/tk-sp-unsorted-red/scratch-fix.patch`, 38 insertions and 2 deletions over 5 files)
implements rules 1, 4 and 5, U1 and U2. With it applied on `d2b0f309`,
`cargo nextest run --locked -p mnemonic-toolkit --build-jobs 6 -j 6 --no-fail-fast` gave "4968 tests run: 4963
passed, 5 failed, 31 skipped". The 5 failures are exactly the tests of section 8 (log
`/scratch/cache/tk-sp-unsorted-red/nextest-fix.log`).

1. `src/cmd/export_wallet.rs`: add `| CliExportFormat::Sparrow` to both `matches!(format, ...)` lists (:208-213 and
   :235-240).
   - The comment at :189-203: "electrum / coldcard(-multisig) / jade vendors" becomes "electrum / coldcard(-multisig)
     / jade / sparrow". After "no field to express literal `multi(...)` key order" add "; Sparrow carries the
     `multi(...)` text but builds every multisig address from BIP-67 sorted keys (drongo Wallet.java:734-737,
     ScriptType.java:323)". "the faithful formats (descriptor / sparrow / bitcoin-core)" becomes "the faithful
     formats (descriptor / bitcoin-core)". "covers `restore --md1 --format electrum/coldcard/jade`" becomes "covers
     `restore --md1 --format electrum/coldcard/jade/sparrow` (sparrow is also refused earlier, before any seed is
     read: `run_multisig`)".
   - The test-module doc at :1249-1255: "electrum / coldcard(-multisig) / jade vendors (which are BIP-67
     sortedmulti-only" becomes "electrum / coldcard(-multisig) / jade / sparrow formats (which are BIP-67
     sortedmulti-only".
2. `src/error.rs:921-923`: U1. The variant doc at :169-175 names sparrow among the refused formats and drops it from
   the faithful list. The new doc: "SPEC cycle-2 H10: the electrum / coldcard / jade multisig file formats are BIP-67
   sortedmulti-only (no field to express literal `multi(...)` key order), and Sparrow builds every multisig address
   from BIP-67 sorted keys whatever its `multi(...)` text says, so exporting an UNSORTED `wsh-multi` / `sh-wsh-multi`
   to them would silently coerce to sortedmulti → different witnessScript/address. Refuse, pointing to a faithful
   format (descriptor / bitcoin-core). Exit 2. The `format` payload is the offending format name (`"electrum"` /
   `"coldcard"` / `"coldcard-multisig"` / `"jade"` / `"sparrow"`)."
3. `src/wallet_export/green.rs:37-41`: a third remedy arm, U2, between the `P2trMulti` arm and the default arm.
4. `src/wallet_export/sparrow.rs` `collect_missing`: rule 4, with the comment "An unsorted multisig is refused in
   `emit_payload` (H10) whatever its threshold".
5. `src/cmd/restore.rs` `run_multisig`: rule 5. The builder writes the tree predicate as a named helper (the scratch
   patch calls it `scratch_unsorted_multi_tree`; the name is the builder's). The comment block above the `if` adds
   "or an unsorted multisig card (Sparrow sorts multisig keys; FIX_tk_sparrow_unsorted_multi rule 5)".

## 5. Spec delta

No SPEC file states that sparrow preserves unsorted key order. The basis of the old pin is
`design/BRAINSTORM_cycle2_funds_loss_fixes.md`:168,381 (a brainstorm, not a spec). DECIDED: it is left unedited,
because brainstorms are records. The FIX document is the spec of record for this change.

## 6. Manual, technical-manual, GUI and CHANGELOG delta (lockstep, same PR in mnemonic-toolkit)

Searched with `git grep -n -i -E 'unsorted|literal multi|key order'` and `git grep -n -i sparrow` over `docs/` and
`CHANGELOG.md`. No manual page offers sparrow for unsorted multisig in words. The pages below either state what
sparrow accepts or list restore's formats, so they gain the refusal. A text that does not appear here is unchanged.

**6.1 `docs/manual/src/40-cli-reference/41-mnemonic.md:1661`** (export-wallet Notes). After the bullet "`--format
sparrow` refuses a taproot script path ...", add one bullet:

New: `- **`--format sparrow` refuses an unsorted multisig** (`wsh-multi`, `sh-wsh-multi`, or a `--descriptor` / `--from-import-json` `wsh(multi(...))` / `sh(wsh(multi(...)))`; exit 2): Sparrow builds every multisig address from BIP-67 sorted keys, whatever the key order in the file, so it would watch other addresses. Use `--format descriptor` or `--format bitcoin-core`. `--format electrum`, `coldcard`, `coldcard-multisig` and `jade` refuse it the same way.`

**6.2 `docs/manual/src/40-cli-reference/41-mnemonic.md:2112-2114`** (restore, supported formats).

Old: "`jade`, `sparrow` (not for a taproot card: refused before any seed is read, exit 2), `electrum`,"

New: "`jade`, `sparrow` (not for a taproot card or an unsorted `multi` card: refused before any seed is read, exit 2), `electrum`,"

**6.3 `docs/manual/src/30-workflows/37-wallet-export.md`** (the Sparrow section that starts at :88). Add one paragraph
immediately before the paragraph "Like every `export-wallet` format the payload is **watch-only** ..." (:123):

New: "For multisig, `--format sparrow` takes the sorted schemes only (`wsh-sortedmulti`, `sh-wsh-sortedmulti`). Sparrow builds every multisig address from BIP-67 sorted keys, so it refuses `wsh-multi` and `sh-wsh-multi` (exit 2); use `--format descriptor` or `--format bitcoin-core` for those."

**6.4 `docs/manual/src/45-foreign-formats.md:427-428`.**

Old: "The direct export-wallet path requires a recognized `--scheme` (no descriptor-passthrough); `--scheme tr-multi-a` / `tr-sortedmulti-a` are refused."

New: "The direct export-wallet path requires a recognized `--scheme` (no descriptor-passthrough); `--scheme tr-multi-a` / `tr-sortedmulti-a` are refused, and so are `wsh-multi` / `sh-wsh-multi` and an unsorted `multi(...)` descriptor on any path (exit 2): Sparrow builds every multisig address from BIP-67 sorted keys."

**6.5 Technical manual, `docs/technical-manual/src/50-rust-api/54-mnemonic-toolkit-api.md`.**
- :572, Accepted shapes. Old: "every template (bip44 / bip49 / bip84 / bip86 / wsh-multi / wsh-sortedmulti /
  sh-wsh-multi / sh-wsh-sortedmulti / tr-multi-a / tr-sortedmulti-a)". New: "single-sig (bip44 / bip49 / bip84 /
  bip86) and sorted multisig (wsh-sortedmulti / sh-wsh-sortedmulti)".
- :573, Refused shapes. After the taproot clause ("... checked first (`wallet_export/sparrow.rs::emit_sparrow_wallet_json`);")
  insert: "an unsorted multisig (`wsh-multi` / `sh-wsh-multi`, or a `wsh(multi(...))` / `sh(wsh(multi(...)))`
  descriptor or md1 card) → `ExportWalletUnsortedMultisigUnsupported { format: "sparrow" }`, exit 2, at the H10 guard
  (`cmd/export_wallet.rs::emit_payload`; restore refuses it before any seed is read, `cmd/restore.rs::run_multisig`);".
- :722 and :723, the `sparrow` cell of the rows `wsh(sortedmulti)` / `wsh(multi)` and `sh(wsh(sortedmulti))` /
  `sh(wsh(multi))`. Old: "✓ [b]". New: "✓ [b] sorted; R:unsorted [h]".
- After :735 (footnote [g]) add: "- **[h]** Sparrow builds every multisig address from BIP-67 sorted keys (drongo
  `Wallet.java`, `ScriptType.MULTISIG.getOutputScript`), so an unsorted `multi(...)` is refused
  (`ExportWalletUnsortedMultisigUnsupported`, exit 2; `cmd/export_wallet.rs::emit_payload`)."
- DECIDED: the coldcard, jade and electrum cells of the same rows, and their "Accepted shapes" rows at :512 and
  :557, also omit the H10 refusal. That is older drift and is not this fix's text. It goes to a FOLLOWUPS line
  (section 11), so this PR does not half-correct three other formats.

**6.6 `docs/technical-manual/src/60-back-matter/61-glossary.md:349`.**

Old: "— `tr-multi-a` / `tr-sortedmulti-a` are refused."

New: "— `tr-multi-a` / `tr-sortedmulti-a` and the unsorted `wsh-multi` / `sh-wsh-multi` are refused."

**6.7 GUI manual (`docs/manual-gui/`) and the mnemonic-gui schema.** No change.
- `45-export-wallet.md:371-379` and `4d-restore.md:166-169` say nothing about unsorted multisig.
- No GUI transcript holds U1 or the green remedy: `git grep -l -E "cannot faithfully|or --format sparrow for
  multisig|preserve literal"` over `docs/` outside `docs/manual/src` finds nothing, and over mnemonic-gui
  `origin/master` also finds nothing.
- No GUI re-capture is owed.

**6.8 `CHANGELOG.md`.** Under `## [Unreleased]`, after the existing installer bullet, add a new subsection (no version
bump; the release commit bumps it):

New:
"### Fixed: `--format sparrow` refuses an unsorted multisig

- `--format sparrow` refuses an unsorted multisig (`wsh-multi`, `sh-wsh-multi`, and unsorted `multi(...)` descriptors
  or md1 cards) with exit 2, on export-wallet and restore (restore refuses before reading a seed). Sparrow builds
  every multisig address from BIP-67 sorted keys, so these files made Sparrow watch addresses that are not the
  wallet's. The unsorted-multisig refusal of electrum, coldcard, coldcard-multisig and jade, and the green multisig
  refusal for an unsorted wallet, no longer name `--format sparrow`."

## 7. RED rows

New test file `crates/mnemonic-toolkit/tests/sparrow_unsorted_multi.rs`, registered in `tests/all.rs` as
`mod sparrow_unsorted_multi;` (alphabetical position). It uses signet data only: the three BIP-39 test phrases, their
tpubs at m/48'/1'/0'/2', and `bundle --network signet` md1 cards. These are the exact inputs of `runs.sh`. Each `R`
row asserts the stated exit code, empty stdout, and stderr byte-equal to the stated text. Each control asserts what
is stated. Command for every row:
`cargo nextest run --locked -p mnemonic-toolkit --build-jobs 6 -j 6 --no-fail-fast --test all -E 'test(/^sparrow_unsorted_multi::/)'`.

The shell form of each row was run on `c718e49e` code (master column) and with the scratch patch (fixed column).
The output is pasted from `/scratch/cache/tk-sp-unsorted-red/master.log` and `fix.log`. "U1(sparrow)" is the
rendered line of 3.1.

| Row (test fn) | Command (signet) | master | fixed |
|---|---|---|---|
| R1 `sp_unsorted_export_wsh_multi_refused` | `export-wallet --format sparrow --scheme wsh-multi --threshold 2 --multisig-path-family bip48 --network signet` + 3 tpub slots, `--output -` | exit 0; stdout a Sparrow JSON with `"policyType": "MULTI"`, `"script": "wsh(multi(2,@0/**,@1/**,@2/**))"`; stderr `note: stdout is watch-only — public keys only, cannot spend` | exit 2; stdout empty; stderr U1(sparrow) |
| R2 `sp_unsorted_export_sh_wsh_multi_refused` | as R1 with `--scheme sh-wsh-multi` | exit 0; `"script": "sh(wsh(multi(2,@0/**,@1/**,@2/**)))"` | exit 2; U1(sparrow) |
| R3 `sp_unsorted_export_descriptor_wsh_multi_refused` | `export-wallet --format sparrow --descriptor 'wsh(multi(2,<3 keys>/<0;1>/*))' --network signet --output -` | exit 64; `error: --format sparrow requires --scheme; descriptor passthrough is not supported by Sparrow's file-import surface` | exit 2; U1(sparrow) |
| R4 `sp_unsorted_export_from_import_json_refused` | `import-wallet --network signet --format descriptor --json --blob -` of R3's descriptor, then `export-wallet --from-import-json <env> --network signet --format sparrow --output -` | exit 0; `"name": "imported-descriptor"`, `"script": "wsh(multi(2,@0/**,@1/**,@2/**))"` | exit 2; U1(sparrow) |
| R5 `sp_unsorted_restore_wsh_multi_card_refused` | `restore --network signet --md1 <bundle --scheme wsh-multi card> --format sparrow` | exit 0; stdout a Sparrow JSON with `"script": "wsh(multi(2,@0/**,@1/**,@2/**))"`; stderr `2-of-3 multisig restore` ... `note: stdout is watch-only — public keys only, cannot spend` | exit 2; stdout empty; stderr exactly U1(sparrow) |
| R6 `sp_unsorted_restore_sh_wsh_multi_card_refused` | as R5 with a `sh-wsh-multi` card | exit 0; `"script": "sh(wsh(multi(2,@0/**,@1/**,@2/**)))"` | exit 2; exactly U1(sparrow) |
| R7 `sp_unsorted_restore_refuses_before_reading_the_seed` | as R5 plus `--from phrase=-`, empty stdin | exit 2; `error: BIP-39 word count 0 invalid (must be 12, 15, 18, 21, or 24)` | exit 2; exactly U1(sparrow) |
| R8 `sp_unsorted_green_remedy_does_not_name_sparrow` | as R1 with `--format green` | exit 2; `... Use --format bitcoin-core (descriptor) or --format sparrow for multisig watch-only.` | exit 2; U2 |
| R9 `sp_unsorted_h10_remedy_does_not_name_sparrow` (electrum, coldcard-multisig, jade) | as R1 with each format (coldcard-multisig and jade run with 2 slots) | exit 2 for all three; remedy `Use --format descriptor, --format bitcoin-core, or --format sparrow (which preserve literal multi(...) key order), or use a sortedmulti template if BIP-67 ordering is intended.` | exit 2 for all three; remedy `Use --format descriptor or --format bitcoin-core (which preserve literal multi(...) key order), or use a sortedmulti scheme if BIP-67 ordering is intended.` |
| R10 `sp_unsorted_export_without_threshold_gets_the_refusal` | as R1 without `--threshold` | exit 2; `error: mnemonic export-wallet --format sparrow requires the following missing fields:` / `  - threshold (multisig templates require --threshold <K>)` / `Re-invoke with all missing fields supplied.` | exit 2; U1(sparrow) |
| R11 `sp_unsorted_restore_stdin_conflict_stays_usage` (control) | as R5 plus `--from phrase=- --passphrase-stdin` | exit 64; `error: --passphrase-stdin cannot coexist with --from <node>=- (a single stdin cannot serve both)` | exit 64; the same line |
| C1 `sp_sorted_export_still_exports` | as R1 and R2 with `wsh-sortedmulti`, `sh-wsh-sortedmulti` | exit 0 | exit 0, stdout byte-identical to master (cmp) |
| C2 `sp_sorted_restore_still_exports` | as R5 with a `wsh-sortedmulti` card | exit 0 | exit 0, byte-identical (cmp) |
| C3 `sp_unsorted_faithful_formats_still_export` | as R1 with `--format descriptor` and `--format bitcoin-core` | exit 0; descriptor stdout starts `wsh(multi(2,[73c5da0a/48'/1'/0'/2']tpubDFH9...` | exit 0, unchanged |
| C4 `sp_sorted_green_remedy_unchanged` | as R1 with `--format green --scheme wsh-sortedmulti` | exit 2; today's text, ending `or --format sparrow for multisig watch-only.` | exit 2; the same |
| C5 `sp_sorted_descriptor_sparrow_keeps_usage_refusal` | as R3 with `wsh(sortedmulti(...))` | exit 64; "requires --scheme" | exit 64; the same |

RED on master: R1-R10 fail (R1, R2, R4, R5, R6 by exit 0; R3 by exit 64; R7 and R10 by the wrong stderr; R8 and R9 by
the old remedy). R11 and C1-C5 pass on both. The tpubs are
`tpubDFH9dgzveyD8zTbPUFuLrGmCydNvxehyNdUXKJAQN8x4aZ4j6UZqGfnqFrD4NqyaTVGKbvEW54tsvPTK2UoSbCC1PJY8iCNiwTL3RWZEheQ`
(73c5da0a), `tpubDEfobrrtptRTbKf4gysDhoabneABDTAcdj3Vbn4XwPsLE2pmqpizSPRG6zHsbAMuiSgWmWPsYCLHTKTPpyrGJ5rAoTpKoQNZcxodiPf2tSJ`
(b8688df1) and `tpubDEwqCvJxKwKWX9xvRe48uofWJn1Y89Jn8UeH1Efrjb1UEVjUDy3URYTiqWaVCW7WdvHrL8XrSihHEhTwv5H3VDJoakjuCHiAnr6xcF2Xm4s`
(28645006), from `convert --from phrase=<phrase> --to xpub --network signet --path "m/48'/1'/0'/2'"`.

The builder runs the test file on the unmodified base first (RED: 10 FAIL, 6 PASS), then GREEN.

## 8. Tests that change (the 5 that failed under the scratch patch; each was run)

1. `src/cmd/export_wallet.rs` `h10_unsorted_multi_refusal_tests::faithful_formats_not_refused_for_unsorted_multi`
   (:1398-1417). Drop `CliExportFormat::Sparrow` from the list, and drop "sparrow" from the doc at :1398. Add the
   unit test `sparrow_unsorted_multi_hits_h10_guard`: `emit_payload` with `Some(WshMulti)`, with `Some(ShWshMulti)`,
   and with the `template == None` unsorted fixture of `template_none_hits_typed_h10_error`, each with
   `CliExportFormat::Sparrow`, gives `kind() == "ExportWalletUnsortedMultisigUnsupported"` and exit 2. The module's
   `FIELDLESS` constant stays as it is; DECIDED, because Sparrow's file has a script field, so the name stays true.
2. `tests/cli_export_wallet_unsorted_multi_refusal.rs::faithful_formats_still_export_unsorted_multi` (:321-332).
   Flip the false pin at :329-330: the comment becomes "sparrow is NOT faithful: Sparrow builds every multisig address
   from BIP-67 sorted keys (refused, exit 2)", and the line becomes `export_template("sparrow",
   "wsh-multi").failure().code(2);`.
   - Also in this file, :196-198: drop `|| stderr.contains("sparrow")` from the faithful-format pointer check.
   - The header doc (:1-16) says the guard also refuses sparrow.
   - This test failed under the patch; the other edits are text.
3. `tests/cli_export_wallet_allow.rs::phase3_sparrow_refuses_this_wallet_past_the_gate_both_wrappers` (:1093-1138).
   The `wsh` arm moves from 64 to 2 and its needle from "requires --scheme; descriptor passthrough is not supported"
   to "cannot faithfully export an UNSORTED multisig". The comment at :1104-1106 says so (rule 6). The tripwire still
   holds: the run refuses, writes no file, passes the gate, and the refusal is sparrow's.
4. `tests/cli_export_wallet_allow.rs::with_the_flag_each_format_falls_through_to_its_own_verdict` (:984-1022). The
   `sparrow` needle "requires --scheme; descriptor passthrough is not supported" becomes "cannot faithfully export an
   UNSORTED multisig".
5. `tests/cli_wallet_cross_format_convergence.rs::c4_unsorted_multi_order_preservation` (:438-512).
   - `order_preserving` becomes `["bsms", "specter"]`. The toolkit round trip kept sparrow's order, but Sparrow
     itself does not.
   - Add a sparrow probe beside the coldcard-multisig probe, the same argv with `--format sparrow`. It asserts failure
     and that stderr contains "UNSORTED multisig".
   - The C4 header comment (:430-436) names sparrow as refused.

No golden or fixture file changes.

## 9. Coverage (rule → rows)

| Rule / text | Rows |
|---|---|
| 1 template arm (scheme, from-import-json, plain card) | R1, R2, R4, R5, R6, unit `sparrow_unsorted_multi_hits_h10_guard` |
| 1 descriptor arm | R3, unit test (template None), test 3 and 4 of section 8 |
| 1 sorted, single-sig and P2shMulti unchanged | C1, C2, C5; existing `sorted_multi_*` tests |
| 2, 3 exit 2, empty stdout, U1 | R1-R7, R10 |
| 4 no threshold detour | R10 |
| 5 restore before the seed; stdin conflict first; stderr only U1 | R5, R6, R7, R11 |
| 7 remedies (U1 new text, U2) | R8, R9; C4 (sorted green unchanged) |
| faithful formats still export | C3 |

## 10. Review class and gate

**Class B (funds path: wallet export).** The change decides which watch-only wallet files the tool emits for a
multisig. `coordinator/scripts/review-class.sh` keys on mnemonic-refugium paths. On this change's file set it would
print A (`docs/manual/`) and C (`crates/mnemonic-toolkit/src/`). By its own rule ("Override upward by judgement, never
downward") the class is raised to **B, with A**, so the review is "s1 Opus executed advice + design (follow every
changed text on real signet kits, run every printed command, executed funds-path probes); s2 Sonnet tests-can-fail
against mutation-gate survivors."

Gate (the builder runs it once on the GREEN head, captured to a file and grepped):
- `coordinator/scripts/build-gate.sh <worktree> origin/master --no-mutation` (section `[mnemonic-toolkit]`; exit 3
  alone is a pass).
- The CI jobs this change touches, locally or as green CI on the head:
  - `manual.yml`: `make -C docs/manual audit` with `MNEMONIC_BIN` the GREEN build, and the `ci/doc-flag-lint.test.sh`
    mutation self-test.
  - `technical-manual.yml`, including the technical-manual lint that build-gate.conf now runs.
  - `changelog-check.yml`.
- `manual-gui.yml` is not touched (section 6.7).

## 11. FOLLOWUPS (not appended in this branch; each line is direct-pushed after the merge)

- On merge, the record closes:
  `- [tk-sparrow-unsorted-multi-sorted-addresses] status=closed@<merge-sha> grade=C kind=funds owner=none filed=2026-11-30 src=coordinator/agent-reports/architect-tk-sparrow-taproot-1130.md#n1 refs=tk-sparrow-taproot-multisig-unimportable repo=tk :: --format sparrow refuses an unsorted multisig (wsh-multi, sh-wsh-multi, unsorted descriptors and md1 cards; exit 2, U1) on export-wallet and restore (before any seed is read); the H10 and green remedies no longer name sparrow (2026-12-01: fixed).`
- New, Minor (docs drift, not this fix's text):
  `- [tk-h10-docs-coldcard-jade-electrum-accept-unsorted] status=open grade=M kind=docs owner=none filed=2026-12-01 src=design/FIX_tk_sparrow_unsorted_multi.md#6 repo=tk :: the technical manual (54-mnemonic-toolkit-api.md:512,:557 accepted shapes; the compatibility matrix coldcard/jade/electrum cells for wsh(multi) and sh(wsh(multi))) and manual 37-wallet-export.md:415-419 ("for the unsorted variants cosigners appear in slot-index order") still say coldcard, jade and electrum emit an unsorted multisig; since H10 they refuse it with exit 2.`
- New, Minor (text precision):
  `- [tk-h10-text-names-wsh-multi-for-general-policy] status=open grade=M kind=ux owner=none filed=2026-12-01 src=design/FIX_tk_sparrow_unsorted_multi.md#3.2 repo=tk :: the H10 refusal says "cannot faithfully export an UNSORTED multisig (wsh-multi / sh-wsh-multi)" for a general wsh miniscript that only contains an unsorted multi( (e.g. tests/fixtures/export_wallet_allow/rcw_wsh_descriptor.txt with --format electrum, and sparrow after this fix); it refuses correctly but names a scheme the holder did not use.`
- Open funds question (section 12), filed only if the coordinator wants it on the record before the ruling:
  `- [tk-sparrow-import-unsorted-multi-reads-as-multi] status=open grade=I kind=funds owner=none filed=2026-12-01 src=design/FIX_tk_sparrow_unsorted_multi.md#12 refs=tk-sparrow-unsorted-multi-sorted-addresses repo=tk :: import-wallet --format sparrow of a file whose "script" is wsh(multi(...)) (which toolkit <=0.108 export-wallet/restore wrote) yields wsh(multi(...)) with exit 0 and no warning, but Sparrow watched the sortedmulti addresses for that same file; the holder's coins may sit on the sortedmulti script. Needs a ruling (warn, refuse, or read as Sparrow does).`

## 12. STOP: one funds question this fix does not decide

**Import of an unsorted Sparrow file.** `import-wallet --format sparrow --blob <R1's file>` exits 0. Its envelope's
descriptor is `wsh(multi(2,[73c5da0a/48'/1'/0'/2']tpubD...` (measured, `/scratch/cache/tk-sp-unsorted-red/imp_r1.json`),
and it prints no warning. Sparrow itself watched the sortedmulti addresses for that same file (section 1).

Such files exist: toolkit export-wallet and restore wrote them up to 0.108.0. A holder who received coins in Sparrow
from such a file holds them on the sortedmulti script. If they import that file into the toolkit (and onward to a
descriptor, bitcoin-core or md1 card), they get the unsorted script, which does not see those coins. Neither choice
is safe by default. Reading the file as `multi` matches the holder's cards. Reading it as `sortedmulti` matches the
coins Sparrow received. So the import side needs a ruling: warn, refuse, or read as Sparrow does.

This fix changes only the emit side. It leaves import as it is (rule 8) and does not choose. The question goes to the
coordinator for Brian. It does not block this emit-side refusal, which is right under every answer.

## 13. Interaction with open work

- **tk#239** (draft, `claude/repair-move-t1`, head `1da04d2f`). It does touch these files. `git diff --stat
  origin/master...origin/claude/repair-move-t1` lists 12 of them, including `src/cmd/export_wallet.rs` (45 lines),
  `src/cmd/restore.rs` (1117), `src/error.rs` (1134), `wallet_export/sparrow.rs` (37), both allow and unsorted test
  files, `41-mnemonic.md` and `CHANGELOG.md`. It does not touch `wallet_export/green.rs`. (git reports two merge bases
  and used `1c66dc59`.) So I measured with `git merge-tree --write-tree`:
  - **Result.** It finds no new conflict. tk#239 already conflicts with master today in 13 files (error.rs 2 hunks,
    41-mnemonic.md 5, CHANGELOG.md 1, and others). The scratch patch committed onto master (throwaway commit
    `dda2d123`, not pushed) gives the same 13 files and the same hunk counts.
  - **Code.** The merged `export_wallet.rs` holds both `| CliExportFormat::Sparrow` lines. U1's line in `error.rs`
    sits outside the conflict hunks.
  - **Docs.** This fix's anchors in 41-mnemonic.md (merged lines 1672 and 2124) sit outside the five conflict hunks
    (386, 4687, 4986, 5036, 5402). The CHANGELOG `[Unreleased]` entry lands inside the existing `[Unreleased]`
    conflict (merged lines 11-153). It adds text to that conflict but no new conflict.
  - tk#239's hunks in 45-foreign-formats.md (:1021) and 54-mnemonic-toolkit-api.md (:1-24) are far from :427 and
    :572-735.
  - The docs edits were not in the simulated commit. The doc claims rest on hunk positions only.
  - Whichever PR lands second resolves `[Unreleased]` by hand. tk#239's error-class changes (`BadInput` →
    `Usage`/`IoFailure`/`Internal` on other paths) do not touch `ExportWalletUnsortedMultisigUnsupported` or its exit
    code.
- **tk#248** (`fix/tk-docgate-guard-1130`): over the touched source, tests, docs and CHANGELOG it changes only two test
  files this fix does not touch (`cli_argv_secrets_f688.rs`, `fixtures/rtk5f_from_channels.txt`). **tk#233**
  (`claude/project-thread-ddw4xm`): an empty diff over the same paths. Neither conflicts.
- **The sparrow taproot refusal** (`tk-sparrow-taproot-multisig-unimportable`, FIX_tk_sparrow_taproot_1130, merged in
  tk#245 `8ccdb258`, built in `85b22aa6`). It is on the base, so there is no conflict. This fix extends its restore
  `if` (restore.rs:4974) and its `collect_missing` exemption (sparrow.rs:48), and it reuses rule 6's stdin-conflict
  order. The taproot arm keeps T1. The unsorted predicate requires `!is_taproot`, so the two never both fire.

## 14. DECIDED (author; one line of reason each)

1. U1 keeps its middle clause "the sparrow multisig file format is BIP-67 sortedmulti-only" for sparrow. In effect
   this is true: Sparrow treats every `MULTI` file as BIP-67, in its own words "supports BIP67 compatible multisig
   wallets only". Keeping it leaves the electrum, coldcard and jade texts unchanged except for the remedy, and leaves
   the `sortedmulti-only` pin in `cli_wallet_cross_format_convergence.rs:509` alone.
2. U1's remedy says "a sortedmulti scheme", not "a sortedmulti template". The flag was renamed to `--scheme` on
   2026-11-26, and this sentence is being rewritten anyway.
3. U2 is a third green arm, so sorted multisig keeps its byte-exact text and fixture. Sparrow is a correct remedy
   there.
4. Sparrow joins both H10 arms (rule 6), including the general-policy descriptor case. This is the brief's "same H10
   guard shape", and it is what electrum does today.
5. No missing-threshold detour (rule 4). This follows the taproot fix's rule 4.
6. The early restore refusal covers sparrow only. The other four formats' after-the-seed refusals are the existing
   Minor `tk-restore-format-refusals-after-seed-read`.
7. The technical manual fixes only the sparrow cells. The coldcard, jade and electrum H10 drift goes to FOLLOWUPS
   (section 11).
8. New rows go in a new file `tests/sparrow_unsorted_multi.rs`, and the `FIELDLESS` constants are not renamed.
9. The brainstorm `BRAINSTORM_cycle2_funds_loss_fixes.md`:168,381 is not edited, because it is a record.
