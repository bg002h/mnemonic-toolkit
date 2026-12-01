# FIX: `--format sparrow` refuses an unsorted multisig (export-wallet and restore); template formats refuse a non-standard envelope use-site; sparrow import reads an unsorted file as sorted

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

**Round 1 fold** (Claude Opus 5.5, claude-opus-5-5, 2026-12-01). Folds review r1
(`coordinator/agent-reports/rv-fix-tk-sparrow-unsorted-1201.md`, 1C/2I/4M/2N) and Brian's 12-01 ruling on the import
side (section 12). New in this round: rule 10 (C1), the U1 remedy wording (I1), the green fourth arm U3 (I2), rule 8
rewritten for the ruling, rows R12-R21 and C6-C8, and M1, M2, N1, N2. Every row was re-run on `origin/master`
`a7fecb7b` (`c718e49e` plus one commit that changes only `docs/manual/src/40-cli-reference/42-md.md`; no file this FIX
cites) and on a prototype: `a7fecb7b` plus the reviewer's run patch
(`/scratch/cache/rv-tksp-unsorted/reviewer-fix-texts.patch`: the section 4 scratch patch, rule 10, the I1 U1 text and
U3) plus the import change of section 4 item 6. Prototype patch `/scratch/cache/tksp-fold/proto.patch`; runners
`/scratch/cache/tksp-fold/runs2.sh` (rows R1-R11, C1-C5), `rows.sh` (R12-R17, C6, C7) and `imp.sh` (R18-R21, C8); logs
`runs2-master.log`, `runs2-proto.log`, `rows-master.log`, `rows-proto.log`, `imp-master.log`, `imp-proto.log` in the same
directory. Line numbers at `c718e49e` hold at `a7fecb7b` for every crate file.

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
- **Rule 10 (r1 C1) is C for the same reason.** `export-wallet --from-import-json <env> --format sparrow` writes a
  `<0;1>/*` file for an envelope whose descriptor is at `<2;3>/*`, exit 0 (R12). The file is byte-identical to the one
  for the `<0;1>/*` wallet (measured with `cmp`). Its first receive address is
  `tb1qr3az57pxl8z7q6d9q7v0fmeaphuwe3z0ghvkjr457ch4vqwmtkasmn0gme`; the envelope wallet's is
  `tb1que9nch2eg2ak3m8zc0yp8nzp3ckph9qw506meh48c4gwgzwhzjus55lhqv` (the reviewer's measurement). coldcard,
  coldcard-multisig, jade and electrum do the same (R13-R16).
- **The import side (rule 8, Brian 12-01)** is not graded separately. It ships with this fix because the files it reads
  are the ones this fix stops writing.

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
| remedy text of the green multisig refusal, `--descriptor` sorted or general multisig | names `--format sparrow`, which refuses that input (exit 64) | R17 |
| `export-wallet --from-import-json <env at <2;3>/*, bare /*, or a per-key use-site> --format sparrow / coldcard / coldcard-multisig / jade / electrum` | exit 0; the file is the `<0;1>/*` wallet's, byte for byte | R12-R16 |
| `import-wallet --format sparrow` of an unsorted `multi(...)` file (written by toolkit 0.108.0 and earlier) | exit 0, no warning; `bundle.descriptor` is `wsh(multi(...))`, a wallet Sparrow did not watch | R18-R21 |

The sorted file and the unsorted file differ only in `"name"` and `"script"`, and the keystores are identical (the
triage's diff). So in Sparrow they are the same sortedmulti wallet.

## 3. Holder-visible behaviour after the fix

### 3.1 Texts (byte-exact stderr lines; each prints as `error: <text>` and a newline)

**U1, the unsorted-multisig refusal** (`ToolkitError::ExportWalletUnsortedMultisigUnsupported { format }`,
error.rs:921-923; one text shared by electrum, coldcard, coldcard-multisig, jade and now sparrow; `{format}` is the
format name).

Old:
`error: --format {format} cannot faithfully export an UNSORTED multisig (wsh-multi / sh-wsh-multi): the {format} multisig file format is BIP-67 sortedmulti-only and would silently reorder the keys, changing the witnessScript and every address. Use --format descriptor, --format bitcoin-core, or --format sparrow (which preserve literal multi(...) key order), or use a sortedmulti template if BIP-67 ordering is intended.`

New (r1 I1: it says that Sparrow sorts on every import, so the remedy does not lead back to a Sparrow wallet):
`error: --format {format} cannot faithfully export an UNSORTED multisig (wsh-multi / sh-wsh-multi): the {format} multisig file format is BIP-67 sortedmulti-only and would silently reorder the keys, changing the witnessScript and every address. Use --format descriptor or --format bitcoin-core (which preserve literal multi(...) key order) with a wallet that keeps that order, such as Bitcoin Core; Sparrow sorts multisig keys on every import, a descriptor too. Or use a sortedmulti scheme if BIP-67 ordering is intended.`

Rendered for sparrow (measured on the prototype, rows R1-R7 and R10; R5, R7 and R10 stderr are byte-equal to R1's):
`error: --format sparrow cannot faithfully export an UNSORTED multisig (wsh-multi / sh-wsh-multi): the sparrow multisig file format is BIP-67 sortedmulti-only and would silently reorder the keys, changing the witnessScript and every address. Use --format descriptor or --format bitcoin-core (which preserve literal multi(...) key order) with a wallet that keeps that order, such as Bitcoin Core; Sparrow sorts multisig keys on every import, a descriptor too. Or use a sortedmulti scheme if BIP-67 ordering is intended.`

**U2, green, unsorted multisig only** (wallet_export/green.rs:37-41). This text is chosen when the input is an
unsorted multisig: `inputs.template` is `WshMulti` or `ShWshMulti`, or `inputs.canonical_descriptor` contains
`multi(` and not `sortedmulti(`. The `P2trMulti` arm is tested first and is unchanged.

New:
`error: --format green does not support multisig — Blockstream Green's multisig setup is server-mediated (Green Multisig Shield) and not a file-import surface (tracked by FOLLOWUPS green-native-multisig-pending-server-support). Use --format bitcoin-core or --format descriptor for unsorted multisig watch-only (Sparrow sorts multisig keys).`

**Green, sorted template.** When `inputs.template` is `WshSortedMulti` or `ShWshSortedMulti`, the text stays today's
byte for byte. It ends `Use --format bitcoin-core (descriptor) or --format sparrow for multisig watch-only.` (row C4;
`--format sparrow --scheme wsh-sortedmulti` exits 0, so that remedy runs). The fixture `green_multisig_refusal.stderr`
is `wsh-sortedmulti` with `--scheme` and does not change.

**U3, green, any other non-taproot multisig** (r1 I2; the default arm: a `--descriptor` or `--from-import-json`
sorted multisig, a legacy `sh(sortedmulti(...))`, or a general wsh policy). `--format sparrow` refuses all of these
(exit 64, "requires --scheme"), so the remedy no longer names it.

New:
`error: --format green does not support multisig — Blockstream Green's multisig setup is server-mediated (Green Multisig Shield) and not a file-import surface (tracked by FOLLOWUPS green-native-multisig-pending-server-support). Use --format bitcoin-core or --format descriptor for multisig watch-only.`

The order of green's arms is: `P2trMulti` (unchanged), U2, sorted template (unchanged), U3.

**U4, the non-standard envelope use-site refusal** (rule 10; `ToolkitError::BadInput`, exit 2; `{format}` is the
format name, as in the general-policy refusal beside it at export_wallet.rs:1133-1146). DECIDED: the reviewer's run
text, in the style of that refusal (`--from-import-json: --format {format} ...`, one sentence of reason, one of
remedy).

New:
`error: --from-import-json: --format {format} derives every address at <0;1>/* (receive 0, change 1), and this envelope's descriptor uses another use-site path, so the file would watch other addresses. Use --format descriptor or --format bitcoin-core for a watch-only import.`

**W1, the import warning** (rule 8; one stderr line, exit 0; `{file}` is the file's `defaultPolicy.miniscript.script`
text as read, `{sorted}` is that text with every `multi(` replaced by `sortedmulti(`).

New:
`warning: import-wallet: sparrow: the file's script is {file}, but Sparrow sorts multisig keys (BIP-67), so it is read as {sorted}, the script Sparrow watched; coins may also be on the unsorted {file} script.`

Rendered for the R1 file (measured on the prototype, row R18):
`warning: import-wallet: sparrow: the file's script is wsh(multi(2,@0/**,@1/**,@2/**)), but Sparrow sorts multisig keys (BIP-67), so it is read as wsh(sortedmulti(2,@0/**,@1/**,@2/**)), the script Sparrow watched; coins may also be on the unsorted wsh(multi(2,@0/**,@1/**,@2/**)) script.`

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
   --scheme" (C5).
   DECIDED: Sparrow takes the same two arms as the three formats it joins. Electrum gets U1 for that general policy
   today, so this is the existing H10 shape (the brief: "the same H10 guard shape"). Both outcomes refuse, so funds are
   not at stake. The text names `wsh-multi / sh-wsh-multi` for a general policy for all four formats; that is filed
   as a Minor FOLLOWUPS line (section 11).
7. **Remedies.** No refusal or note sends an unsorted-multisig holder to `--format sparrow` (U1, U2), and U1 says that
   Sparrow sorts an imported descriptor too (r1 I1). Green names `--format sparrow` only for a sorted `--scheme`
   template, the one green input that `--format sparrow` exports; every other multisig gets U3 (r1 I2; R17, C4).
   - Unchanged: restore.rs:4067-4074, the coldcard/jade master-node cosigner remedy that names sparrow. The H10 guard
     runs before `ColdcardEmitter::emit` in `emit_payload`, so an unsorted wallet never reaches it.
   - Unchanged: the bip86 remedies, coldcard.rs:121 and electrum.rs:76.
8. **Import reads an unsorted Sparrow file as sorted, and warns** (Brian 12-01). `import-wallet --format sparrow`
   (or a sniffed Sparrow blob) of a file whose `policyType` is `MULTI`, whose `defaultPolicy.miniscript.script` does not
   contain `tr(`, contains `multi(` and does not contain `sortedmulti(`:
   - **Reads it as sorted.** Every `multi(` in the script text becomes `sortedmulti(` before the `@N/**` substitution
     (wallet_import/sparrow.rs Step 5, :353). So `bundle.descriptor`, the md1 card and every later step (`bundle
     --import-json`, `export-wallet --from-import-json`) are the sortedmulti wallet, the one Sparrow watched. Keystore
     order is kept: the envelope equals the one for the same keystores written as `sortedmulti` (R18: descriptor and
     `md1` equal C8's, measured).
   - **Warns.** One stderr line, W1, before any other line the parse prints (the dropped-fields notice, then the
     watch-only note follow as today). In `--json` mode too: the warning is on stderr only.
   - **Exit 0.** The import succeeds; stdout is the same shape as today.
   - **No new JSON field.** DECIDED: the `--json` envelope gains no field. `bundle.descriptor` already shows
     `sortedmulti`, `sparrow_source_metadata` keeps its four fields, and `roundtrip.diff` already shows the
     `"script"` change (R18, `byte_exact` false, as it already is for every toolkit-written Sparrow file).
   - **Shapes.** `wsh(multi(...))` (R18), `sh(wsh(multi(...)))` (R19) and legacy `sh(multi(...))` with `scriptType`
     `P2SH` (R20) all warn: Sparrow builds every `MULTI` address from sorted keys whatever the script type. A
     `SINGLE` file, a taproot file (`tr(` present, including `multi_a`) and any file that already says `sortedmulti(`
     are unchanged (C8 for a sorted file; the existing `cli_import_wallet_sparrow.rs` and unit tests for single-sig
     and taproot, which pass on the prototype).
   - **Key order already sorted.** DECIDED: a file whose keystores happen to be in BIP-67 order still warns and is
     still read as `sortedmulti` (R21). BIP-67 sorts the derived child keys at each address index, so a key order can
     be sorted at one index and not at another. Measured: of the six orders of the three signet keys, none gives the
     sortedmulti addresses at all 40 of receive and change 0..19; the order that is sorted at receive 0 (keys 0, 2, 1)
     matches 6 of 40 (`/scratch/cache/tksp-fold/perm.sh`). The tool cannot prove the two scripts equal, so it warns.
9. `--help`, `gui-schema` and the GUI form schema do not change, because no flag or value changes.
10. **Template formats refuse a non-standard envelope use-site** (r1 C1). On `export-wallet --from-import-json`, when
    `format_requires_template(args.format)` is true (`sparrow`, `coldcard`, `coldcard-multisig`, `jade`, `electrum`;
    export_wallet.rs:101-113), the export refuses with U4, exit 2, empty stdout, no `--output` file, when the
    envelope's md1 descriptor does not use the standard use-site, that is when NOT
    (`md_desc.use_site_path == UseSitePath::standard_multipath()` AND `md_desc.tlv.use_site_path_overrides` is `None`).
    - **Covered:** `<2;3>/*` (R12, R13, R14, R15), `sh(wsh(...<2;3>/*))` (R12), a bare `/*` (R12, R13, R14, R15), one key
      at `<2;3>/*` and the others at `<0;1>/*` (per-key overrides; R12), and single-sig `wpkh(.../<2;3>/*)` (R12,
      R16 for `coldcard` and `electrum`).
    - **Order.** The general-policy refusal (export_wallet.rs:1133-1146) is checked first and keeps its text; rule 10 runs
      next, before `template_from_descriptor` (:1147). Taproot is refused earlier, unchanged.
    - **Unchanged:** a `<0;1>/*` envelope exports byte for byte as today for all five formats (C6). The remedy runs:
      `--format descriptor` and `--format bitcoin-core` on the `<2;3>/*` envelope exit 0 and keep `<2;3>/*` and `/2/*`
      (C7). `--scheme` always builds `<0;1>/*`, and restore sends a non-standard card to its faithful arm (template
      None, which every template format refuses), so neither needs rule 10.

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
| `src/cmd/export_wallet.rs:1090-1119` (threshold block of `run_from_import_json`) and `:1132-1147` | envelope template derivation | rule 10, U4 |
| `src/wallet_import/sparrow.rs:347-353` (`is_descriptor_passthrough`, then Step 5) | Sparrow import | rule 8, W1 |
| `design/SPEC_wallet_import_v0_28_0.md:300` §11.1 parse contract | Sparrow import spec | section 5 |

## 4. Code delta (the builder writes it; the scratch patch below was run)

The scratch patch (`/scratch/cache/tk-sp-unsorted-red/scratch-fix.patch`, 38 insertions and 2 deletions over 5 files)
implements rules 1, 4 and 5, U1 and U2. With it applied on `d2b0f309`,
`cargo nextest run --locked -p mnemonic-toolkit --build-jobs 6 -j 6 --no-fail-fast` gave "4968 tests run: 4963
passed, 5 failed, 31 skipped". The 5 failures are exactly the tests of section 8 (log
`/scratch/cache/tk-sp-unsorted-red/nextest-fix.log`).

Round 1: the prototype (`/scratch/cache/tksp-fold/proto.patch`, on `a7fecb7b`: the scratch patch, rule 10, U1 as
reworded, U3 and item 6) gave the same "4968 tests run: 4963 passed, 5 failed, 31 skipped", with the same 5 failures
(`/scratch/cache/tksp-fold/nextest-proto.log`). Rule 10, U3 and the import change fail no existing test.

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
3. `src/wallet_export/green.rs:37-41`: four arms in this order: `P2trMulti` (unchanged); U2 when `inputs.template` is
   `Some(WshMulti | ShWshMulti)` or `inputs.canonical_descriptor` contains `multi(` and not `sortedmulti(`; today's
   text when `inputs.template` is `Some(WshSortedMulti | ShWshSortedMulti)`; U3 otherwise.
4. `src/wallet_export/sparrow.rs` `collect_missing`: rule 4, with the comment "An unsorted multisig is refused in
   `emit_payload` (H10) whatever its threshold".
5. `src/cmd/restore.rs` `run_multisig`: rule 5. The tree predicate is a private helper named `unsorted_multi_tree`
   (DECIDED, r1 N2; the scratch patch's `scratch_unsorted_multi_tree` renamed). The comment block above the `if` adds
   "or an unsorted multisig card (Sparrow sorts multisig keys; FIX_tk_sparrow_unsorted_multi rule 5)".
6. `src/wallet_import/sparrow.rs` `parse`, between `is_descriptor_passthrough` (:351) and the Step 5 comment (:353):
   rule 8. When `policy_type == SparrowPolicyType::Multi`, `!has_tr`, `script_template.contains("multi(")` and
   `!script_template.contains("sortedmulti(")`, write W1 to the `stderr` the fn takes (`writeln!`, mapping the error
   with `ToolkitError::Io` as Step 9 does) and rebind `script_template` to
   `script_template.replace("multi(", "sortedmulti(")`. Steps 5-9 then run unchanged on the rebound text, so
   `original_descriptor` (:485) and the threshold read the sorted script. Comment: "An unsorted `multi(...)` MULTI file
   (toolkit 0.108.0 and earlier wrote these) is read as `sortedmulti`, the wallet Sparrow watched: Sparrow builds every
   multisig address from BIP-67 sorted keys (drongo ScriptType.java:323). Brian 2026-12-01;
   FIX_tk_sparrow_unsorted_multi rule 8."
7. `src/cmd/export_wallet.rs` `run_from_import_json`: rule 10. The threshold block (:1090-1119) returns
   `(threshold, envelope_use_site_is_standard)`; the second value is `md_desc.use_site_path ==
   md_codec::use_site_path::UseSitePath::standard_multipath() && md_desc.tlv.use_site_path_overrides.is_none()`. In
   the `format_requires_template(args.format)` branch, after the general-policy refusal and before
   `template_from_descriptor` (:1147), return `ToolkitError::BadInput` with U4 when it is false. `{format}` is computed
   as the general-policy refusal computes it (`to_possible_value().get_name()`). Comment: "Every template format writes
   `<0;1>/*` (`@N/**`), so an envelope at another use-site would watch other addresses
   (FIX_tk_sparrow_unsorted_multi rule 10)."

## 5. Spec delta

No SPEC file states that sparrow preserves unsorted key order. The basis of the old pin is
`design/BRAINSTORM_cycle2_funds_loss_fixes.md`:168,381 (a brainstorm, not a spec). DECIDED: it is left unedited,
because brainstorms are records. The FIX document is the spec of record for the export side and rule 10.

**Import (rule 8).** `design/SPEC_wallet_import_v0_28_0.md` §11.1 states the Sparrow parse contract (:300). Insert one
paragraph immediately after that line (a blank line before it):

New: "**Unsorted multisig (FIX_tk_sparrow_unsorted_multi rule 8, Brian 2026-12-01).** Sparrow builds every `MULTI` address from BIP-67 sorted keys, whatever its `multi(...)` text says (drongo `ScriptType.java:323`). So a non-taproot `MULTI` file whose script contains `multi(` and not `sortedmulti(` (mnemonic-toolkit 0.108.0 and earlier wrote these) is read as `sortedmulti(...)`: every `multi(` becomes `sortedmulti(` before the `@N/**` substitution. The parser prints one stderr warning naming both scripts, `warning: import-wallet: sparrow: the file's script is <file>, but Sparrow sorts multisig keys (BIP-67), so it is read as <sorted>, the script Sparrow watched; coins may also be on the unsorted <file> script.`, and the import exits 0. The `--json` envelope gains no field."

## 6. Manual, technical-manual, GUI and CHANGELOG delta (lockstep, same PR in mnemonic-toolkit)

Searched with `git grep -n -i -E 'unsorted|literal multi|key order'` and `git grep -n -i sparrow` over `docs/` and
`CHANGELOG.md`. No manual page offers sparrow for unsorted multisig in words. The pages below either state what
sparrow accepts or list restore's formats, so they gain the refusal. A text that does not appear here is unchanged.

**6.1 `docs/manual/src/40-cli-reference/41-mnemonic.md:1661`** (export-wallet Notes). After the bullet "`--format
sparrow` refuses a taproot script path ...", add one bullet:

New: `- **`--format sparrow` refuses an unsorted multisig** (`wsh-multi`, `sh-wsh-multi`, or a `--descriptor` / `--from-import-json` `wsh(multi(...))` / `sh(wsh(multi(...)))`; exit 2): Sparrow builds every multisig address from BIP-67 sorted keys, whatever the key order in the file, so it would watch other addresses. Use `--format descriptor` or `--format bitcoin-core`. Sparrow cannot watch an unsorted multisig in any form: it sorts the keys of an imported descriptor or BIP-388 policy too. `--format electrum`, `coldcard`, `coldcard-multisig` and `jade` refuse it the same way.`

**6.2 `docs/manual/src/40-cli-reference/41-mnemonic.md:2112-2114`** (restore, supported formats). The Old text spans a
line break in the file (r1 N1): line 2113 ends "`jade`, `sparrow` (not for a taproot card:" and line 2114 begins
"refused before any seed is read, exit 2), `electrum`,". Match it with the newline.

Old: "`jade`, `sparrow` (not for a taproot card:⏎refused before any seed is read, exit 2), `electrum`,"

New: "`jade`, `sparrow` (not for a taproot card or an unsorted `multi` card:⏎refused before any seed is read, exit 2), `electrum`,"

(⏎ is the file's newline.)

**6.3 `docs/manual/src/30-workflows/37-wallet-export.md`** (the Sparrow section that starts at :88). Add one paragraph
immediately before the paragraph "Like every `export-wallet` format the payload is **watch-only** ..." (:123):

New: "For multisig, `--format sparrow` takes the sorted schemes only (`wsh-sortedmulti`, `sh-wsh-sortedmulti`). Sparrow builds every multisig address from BIP-67 sorted keys, so it refuses `wsh-multi` and `sh-wsh-multi` (exit 2); use `--format descriptor` or `--format bitcoin-core` for those. Sparrow cannot watch an unsorted multisig in any form: it sorts the keys of an imported descriptor or BIP-388 policy too."

**6.4 `docs/manual/src/45-foreign-formats.md:427-428`.** The Old text spans a line break (r1 N1): line 427 ends
"requires a recognized `--scheme` (no" and line 428 begins "descriptor-passthrough);". The rest of line 428 (from
" **On the `--from-import-json`") is unchanged.

Old: "The direct export-wallet path requires a recognized `--scheme` (no⏎descriptor-passthrough); `--scheme tr-multi-a` / `tr-sortedmulti-a` are refused."

New: "The direct export-wallet path requires a recognized `--scheme` (no⏎descriptor-passthrough); `--scheme tr-multi-a` / `tr-sortedmulti-a` are refused, and so are `wsh-multi` / `sh-wsh-multi` and an unsorted `multi(...)` descriptor on any path (exit 2): Sparrow builds every multisig address from BIP-67 sorted keys. Sparrow cannot watch an unsorted multisig in any form: it sorts the keys of an imported descriptor or BIP-388 policy too."

**6.4a `docs/manual/src/45-foreign-formats.md:353-354`** (Sparrow import, rule 8). After the sentence ending "the
descriptor wraps `sortedmulti(2,...)`." add a new paragraph (a blank line before it):

New: "A Sparrow multisig file whose script says `multi(...)` (mnemonic-toolkit 0.108.0 and earlier wrote these) is read as `sortedmulti(...)`, because Sparrow builds every multisig address from BIP-67 sorted keys whatever the file says. The import exits 0 and prints one warning naming both scripts: coins received in Sparrow are on the sorted script, but coins may also be on the unsorted one."

**6.4b `docs/manual/src/40-cli-reference/41-mnemonic.md:2303`** (import-wallet, Stderr templates). After the row
"`warning: import-wallet: roundtrip not byte-exact; ...`" add the row:

New: "| WARNING (exit 0) | `warning: import-wallet: sparrow: the file's script is <file>, but Sparrow sorts multisig keys (BIP-67), so it is read as <sorted>, the script Sparrow watched; coins may also be on the unsorted <file> script.` (a Sparrow `MULTI` file whose script says `multi(...)`; `bundle.descriptor` is the `sortedmulti` one) |"

**6.4c `docs/manual/src/40-cli-reference/41-mnemonic.md:1501`** (export-wallet, the `--from-import-json` row; rule 10).

Old: "you still cannot pass `--scheme` explicitly here (it remains mutually exclusive) **An inconsistent envelope is refused.**"

New: "you still cannot pass `--scheme` explicitly here (it remains mutually exclusive). These formats write every address at `<0;1>/*`, so an envelope whose descriptor uses another use-site path (`<2;3>/*`, a bare `/*`, or a different path for one key) is refused (exit 2); use `--format descriptor` or `--format bitcoin-core`. **An inconsistent envelope is refused.**"

**6.4d `docs/manual/src/30-workflows/37-wallet-export.md:56-57`** (BIP-388 section; r1 I1).

Old: "Bitcoin Core 24+, Sparrow, Specter, Coldcard, and most modern⏎wallets accept BIP-388 wallet policies:"

New: "Bitcoin Core 24+, Sparrow, Specter, Coldcard, and most modern⏎wallets accept BIP-388 wallet policies (Sparrow only for sorted multisig: it sorts the keys of an imported policy):"

**6.5 Technical manual, `docs/technical-manual/src/50-rust-api/54-mnemonic-toolkit-api.md`.**
- :572, Accepted shapes. Old: "every template (bip44 / bip49 / bip84 / bip86 / wsh-multi / wsh-sortedmulti /
  sh-wsh-multi / sh-wsh-sortedmulti / tr-multi-a / tr-sortedmulti-a)". New: "single-sig (bip44 / bip49 / bip84 /
  bip86) and sorted multisig (wsh-sortedmulti / sh-wsh-sortedmulti)".
- :573, Refused shapes. After the taproot clause ("... checked first (`wallet_export/sparrow.rs::emit_sparrow_wallet_json`);")
  insert: "an unsorted multisig (`wsh-multi` / `sh-wsh-multi`, or a `wsh(multi(...))` / `sh(wsh(multi(...)))`
  descriptor or md1 card) → `ExportWalletUnsortedMultisigUnsupported { format: "sparrow" }`, exit 2, at the H10 guard
  (`cmd/export_wallet.rs::emit_payload`; restore refuses it before any seed is read, `cmd/restore.rs::run_multisig`);
  on `--from-import-json`, an envelope descriptor at a use-site other than `<0;1>/*` → `BadInput`, exit 2, for every
  template format (`cmd/export_wallet.rs::run_from_import_json`);".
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
- Round 1: the new texts (U3, U4, W1) are in no GUI transcript either: `git grep -l -E "warning: import-wallet:
  sparrow|derives every address|for multisig watch-only|Sparrow sorts"` over `docs/manual-gui`, `docs/quickstart` and
  `docs/technical-manual` finds nothing, and over mnemonic-gui `origin/master` `ad48009` finds nothing.
- No GUI re-capture is owed.

**6.8 `CHANGELOG.md`.** Under `## [Unreleased]`, after the existing installer bullet, add a new subsection (no version
bump; the release commit bumps it):

New:
"### Fixed: `--format sparrow` refuses an unsorted multisig; template formats refuse a non-standard envelope use-site; Sparrow import reads an unsorted file as sorted

- `--format sparrow` refuses an unsorted multisig (`wsh-multi`, `sh-wsh-multi`, and unsorted `multi(...)` descriptors
  or md1 cards) with exit 2, on export-wallet and restore (restore refuses before reading a seed). Sparrow builds
  every multisig address from BIP-67 sorted keys, so these files made Sparrow watch addresses that are not the
  wallet's. The unsorted-multisig refusal of electrum, coldcard, coldcard-multisig and jade, and the green multisig
  refusal, no longer name `--format sparrow` except for a sorted `--scheme`, and say that Sparrow sorts an imported
  descriptor too.
- `export-wallet --from-import-json` with `--format sparrow`, `coldcard`, `coldcard-multisig`, `jade` or `electrum`
  refuses (exit 2) an envelope whose descriptor uses a use-site path other than `<0;1>/*`. These formats write every
  address at `<0;1>/*`, so the file watched other addresses.
- `import-wallet --format sparrow` reads a multisig file whose script says `multi(...)` (0.108.0 and earlier wrote
  these) as `sortedmulti(...)`, the wallet Sparrow watched, and warns that coins may also be on the unsorted script."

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

Round 1: every row was run again on a binary built from `origin/master` `a7fecb7b` (master column) and on the
prototype (fixed column), with `/scratch/cache/tksp-fold/runs2.sh` (R1-R11, C1-C5; the runner labels are this table's),
`rows.sh` (R12-R17, C6, C7) and `imp.sh` (R18-R21, C8). Every master column below is what that run printed; R1-R11 and
C1-C5 give the same exit codes and texts as on `c718e49e`, except that the fixed U1 is the round-1 text. Every fixed
`R` row prints an empty stdout (checked). "U4(f)" is U4 with `{format}` = f; "W1(s)" is W1 for script s.

New signet fixtures for R18-R21 and C8, under `tests/fixtures/wallet_import/` (DECIDED: committed files, because
after this fix the toolkit no longer writes an unsorted Sparrow file). Each is the exact stdout of the `a7fecb7b`
binary for `export-wallet --format sparrow --scheme <scheme> --threshold 2 --multisig-path-family bip48 --network
signet --output -` with the R1 slots, copied from `/scratch/cache/tksp-fold/fx/`:
- `sparrow-signet-2of3-wsh-multi.json`: `wsh-multi`, slots 0, 1, 2 (`fx/wsh_multi.json`).
- `sparrow-signet-2of3-sh-wsh-multi.json`: `sh-wsh-multi`, slots 0, 1, 2 (`fx/shwsh_multi.json`).
- `sparrow-signet-2of3-wsh-multi-keys-021.json`: `wsh-multi` with the keys of slots 0, 2, 1 as @0, @1, @2, the order
  that is BIP-67 sorted at receive index 0 (`fx/wsh_multi_021.json`).
- `sparrow-signet-2of3-wsh-sortedmulti.json`: `wsh-sortedmulti`, slots 0, 1, 2 (`fx/wsh_sorted.json`).
- `sparrow-signet-2of3-sh-multi.json`: `fx/wsh_multi.json` with `"scriptType": "P2SH"` and `"script":
  "sh(multi(2,@0/**,@1/**,@2/**))"`, written with Python `json.dump(..., indent=2)` (`fx/sh_multi.json`). No
  toolkit version writes it; it stands for a hand-made or other-tool legacy file.

The rule-10 envelopes (R12-R16, C6, C7) are made in the test the way R4's is: `import-wallet --network signet --format
descriptor --json --blob -` of a descriptor with the three R1 keys at m/48'/1'/0'/2' (`K(u)` below: each key followed by
`/u`), or of `wpkh([73c5da0a/84'/1'/0']tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M/u)`
(the first BIP-39 test phrase at m/84'/1'/0', from `convert --to xpub --network signet`). Then
`export-wallet --from-import-json <env> --network signet --format <f> --output -`.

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
| R9 `sp_unsorted_h10_remedy_does_not_name_sparrow` (electrum, coldcard-multisig, jade) | the R1 argv (3 slots) with each format (r1 M2) | exit 2 for all three; remedy `Use --format descriptor, --format bitcoin-core, or --format sparrow (which preserve literal multi(...) key order), or use a sortedmulti template if BIP-67 ordering is intended.` | exit 2 for all three; stderr exactly U1 with `{format}` = electrum, coldcard-multisig, jade (each equals U1(sparrow) with the format name swapped, checked by md5) |
| R10 `sp_unsorted_export_without_threshold_gets_the_refusal` | as R1 without `--threshold` | exit 2; `error: mnemonic export-wallet --format sparrow requires the following missing fields:` / `  - threshold (multisig templates require --threshold <K>)` / `Re-invoke with all missing fields supplied.` | exit 2; U1(sparrow) |
| R11 `sp_unsorted_restore_stdin_conflict_stays_usage` (control) | as R5 plus `--from phrase=- --passphrase-stdin` | exit 64; `error: --passphrase-stdin cannot coexist with --from <node>=- (a single stdin cannot serve both)` | exit 64; the same line |
| C1 `sp_sorted_export_still_exports` | as R1 and R2 with `wsh-sortedmulti`, `sh-wsh-sortedmulti` | exit 0 | exit 0, stdout byte-identical to master (cmp) |
| C2 `sp_sorted_restore_still_exports` | as R5 with a `wsh-sortedmulti` card | exit 0 | exit 0, byte-identical (cmp) |
| C3 `sp_unsorted_faithful_formats_still_export` | as R1 with `--format descriptor` and `--format bitcoin-core` | exit 0; descriptor stdout starts `wsh(multi(2,[73c5da0a/48'/1'/0'/2']tpubDFH9...` | exit 0, unchanged |
| C4 `sp_sorted_green_remedy_unchanged` | as R1 with `--format green --scheme wsh-sortedmulti` | exit 2; today's text, ending `or --format sparrow for multisig watch-only.` | exit 2; the same |
| C5 `sp_sorted_descriptor_sparrow_keeps_usage_refusal` | as R3 with `wsh(sortedmulti(...))` | exit 64; "requires --scheme" | exit 64; the same |
| R12 `sp_from_import_json_nonstandard_use_site_refused` | `--format sparrow` with five envelopes: `wsh(sortedmulti(2,K(<2;3>/*)))`, `sh(wsh(sortedmulti(2,K(<2;3>/*))))`, `wsh(sortedmulti(2,K(*)))`, `wsh(sortedmulti(2,...))` with keys 0 and 2 at `<0;1>/*` and key 1 at `<2;3>/*`, and `wpkh(.../<2;3>/*)` | exit 0 for all five; a Sparrow JSON (1332, 1341, 1332, 1332, 591 bytes); the `<2;3>` and `wpkh <2;3>` files are byte-equal (`cmp`) to C6's `<0;1>` files | exit 2 for all five; stdout empty; stderr exactly U4(sparrow) |
| R13 `sp_from_import_json_nonstandard_use_site_refused_coldcard_multisig` | `--format coldcard-multisig`, envelopes `K(<2;3>/*)` and `K(*)` (wsh sortedmulti) | exit 0 (448 bytes each) | exit 2; exactly U4(coldcard-multisig) |
| R14 `sp_from_import_json_nonstandard_use_site_refused_jade` | as R13 with `--format jade` | exit 0 (448 bytes each) | exit 2; exactly U4(jade) |
| R15 `sp_from_import_json_nonstandard_use_site_refused_electrum` | as R13 with `--format electrum` | exit 0 (896 bytes each) | exit 2; exactly U4(electrum) |
| R16 `sp_from_import_json_nonstandard_use_site_refused_single_sig` | envelope `wpkh(.../<2;3>/*)` with `--format coldcard` and `--format electrum` | exit 0 (461 and 354 bytes) | exit 2; exactly U4(coldcard), U4(electrum) |
| C6 `sp_from_import_json_standard_use_site_exports` (control) | envelopes `wsh(sortedmulti(2,K(<0;1>/*)))` with sparrow, coldcard-multisig, jade, electrum, and `wpkh(.../<0;1>/*)` with sparrow and coldcard | exit 0 (1332, 448, 448, 896, 591, 461 bytes) | exit 0; stdout byte-identical to master (`cmp`) |
| C7 `sp_from_import_json_nonstandard_use_site_faithful_formats_export` (control) | the `<2;3>` envelope with `--format descriptor` and `--format bitcoin-core` | exit 0; stdout holds `<2;3>` (3 times) and `/2/*` (3 times) | exit 0; byte-identical (`cmp`) |
| R17 `sp_green_descriptor_sorted_remedy_does_not_name_sparrow` | `export-wallet --format green --network signet --output -` with `--descriptor` `wsh(sortedmulti(2,K(<0;1>/*)))`, `sh(sortedmulti(2,K(<0;1>/*)))` and `wsh(and_v(v:pk(key0/<0;1>/*),pk(key1/<0;1>/*)))` | exit 2 for all three; remedy `Use --format bitcoin-core (descriptor) or --format sparrow for multisig watch-only.` | exit 2 for all three; stdout empty; stderr exactly U3 |
| R18 `sp_import_unsorted_wsh_multi_reads_as_sorted_with_warning` | `import-wallet --network signet --format sparrow --json --blob -` < `sparrow-signet-2of3-wsh-multi.json`; also without `--json` | exit 0; `bundle.descriptor` starts `wsh(multi(2,[73c5da0a/48'/1'/0'/2']`; stderr exactly `note: stdout is watch-only — public keys only, cannot spend` (both modes) | exit 0; `bundle.descriptor` starts `wsh(sortedmulti(2,[73c5da0a/48'/1'/0'/2']`, and it and `bundle.md1` equal C8's; stderr exactly W1(`wsh(multi(2,@0/**,@1/**,@2/**))`) then the note line (both modes) |
| R19 `sp_import_unsorted_sh_wsh_multi_reads_as_sorted_with_warning` | as R18 (`--json`) with `sparrow-signet-2of3-sh-wsh-multi.json` | exit 0; `sh(wsh(multi(2,...`; the note only | exit 0; `sh(wsh(sortedmulti(2,[73c5da0a...`; W1(`sh(wsh(multi(2,@0/**,@1/**,@2/**)))`) then the note |
| R20 `sp_import_unsorted_legacy_sh_multi_reads_as_sorted_with_warning` | as R18 (`--json`) with `sparrow-signet-2of3-sh-multi.json` | exit 0; `sh(multi(2,...`; the note only | exit 0; `sh(sortedmulti(2,[73c5da0a...`; W1(`sh(multi(2,@0/**,@1/**,@2/**))`) then the note |
| R21 `sp_import_unsorted_multi_in_sorted_order_still_warns` | as R18 (`--json`) with `sparrow-signet-2of3-wsh-multi-keys-021.json` | exit 0; `wsh(multi(2,...`; the note only | exit 0; `wsh(sortedmulti(2,...` with fingerprints in file order 73c5da0a, 28645006, b8688df1; W1(`wsh(multi(2,@0/**,@1/**,@2/**))`) then the note |
| C8 `sp_import_sorted_file_unchanged_no_warning` (control) | as R18 (`--json`) with `sparrow-signet-2of3-wsh-sortedmulti.json` | exit 0; `wsh(sortedmulti(2,...`; the note only | exit 0; stdout and stderr byte-identical to master (`cmp`) |

RED on master: R1-R10 and R12-R21 fail (R1, R2, R4, R5, R6 and R12-R16 by exit 0; R3 by exit 64; R7 and R10 by the
wrong stderr; R8, R9 and R17 by the old remedy; R18-R21 by the `multi(` descriptor and the missing warning). R11 and
C1-C8 pass on both. The tpubs are
`tpubDFH9dgzveyD8zTbPUFuLrGmCydNvxehyNdUXKJAQN8x4aZ4j6UZqGfnqFrD4NqyaTVGKbvEW54tsvPTK2UoSbCC1PJY8iCNiwTL3RWZEheQ`
(73c5da0a), `tpubDEfobrrtptRTbKf4gysDhoabneABDTAcdj3Vbn4XwPsLE2pmqpizSPRG6zHsbAMuiSgWmWPsYCLHTKTPpyrGJ5rAoTpKoQNZcxodiPf2tSJ`
(b8688df1) and `tpubDEwqCvJxKwKWX9xvRe48uofWJn1Y89Jn8UeH1Efrjb1UEVjUDy3URYTiqWaVCW7WdvHrL8XrSihHEhTwv5H3VDJoakjuCHiAnr6xcF2Xm4s`
(28645006), from `convert --from phrase=<phrase> --to xpub --network signet --path "m/48'/1'/0'/2'"`.

The builder runs the test file on the unmodified base first (RED: 20 FAIL, 9 PASS), then GREEN.

**Build order.**
1. Add the five fixtures and `tests/sparrow_unsorted_multi.rs` (all 29 rows), register it, run the row command on the
   unmodified base: 20 FAIL, 9 PASS. Commit (RED).
2. Export side: section 4 items 1-5 (H10 arms, U1, U2/U3, `collect_missing`, restore guard `unsorted_multi_tree`),
   and section 8 tests 1-5.
3. Rule 10: section 4 item 7.
4. Import: section 4 item 6, and section 8 tests 6 and 7.
5. Row command: 29 PASS. Full `cargo nextest run --locked -p mnemonic-toolkit`: no failure. Commit (GREEN).
6. Docs in one commit: section 6 (manual, technical manual, CHANGELOG) and the SPEC paragraph of section 5.
7. The gate of section 10, once, on the head.

## 8. Tests that change (the 5 that failed under the scratch patch and the prototype; each was run, plus 2 that stay green)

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

6. `src/wallet_import/sparrow.rs` unit test `fixture_multisig_2of3_multi_ordered_parses_clean` (:1084). It stays
   green under the prototype but does not check that `multi(` survives, so it would not see rule 8 (r1). Use
   `parse_capturing_stderr`; also assert that `parsed[0].original_descriptor` starts with `wsh(sortedmulti(2,` and that
   stderr is exactly W1(`wsh(multi(2,@0/**,@1/**,@2/**))`) and a newline. The fixture
   `sparrow-multisig-2of3-p2wsh-multi-ordered.json` (mainnet, existing) is unchanged. Measured with the prototype
   binary on that fixture: exit 0, descriptor `wsh(sortedmulti(2,[b8688df1...`, stderr W1 then the note line.
7. `tests/cli_import_wallet_sparrow.rs::sparrow_multisig_2of3_multi_ordered_parses_clean` (:65). The same: it asserts
   only `cosigners=3` and `threshold=2`. Add: stderr contains W1(`wsh(multi(2,@0/**,@1/**,@2/**))`) as a whole line.

No golden file changes. Five new fixture files (section 7).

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
| 7 green: sorted template keeps sparrow, every other multisig gets U3 | R17, C4 |
| 8 import reads unsorted as sorted, W1, exit 0, both modes | R18 (and without `--json`), R19, R20; section 8 tests 6, 7 |
| 8 key order already sorted still warns | R21 |
| 8 sorted file, single-sig and taproot unchanged | C8; existing `cli_import_wallet_sparrow` tests |
| 8 no new JSON field | C8 (stdout byte-identical), R18 (its `bundle.descriptor` and `bundle.md1` equal C8's) |
| 10 non-standard envelope use-site refused, U4, all five template formats | R12, R13, R14, R15, R16 |
| 10 standard envelopes unchanged; the remedy runs | C6, C7 |

## 10. Review class and gate

**Class B (funds path: wallet export and wallet import).** The change decides which watch-only wallet files the tool
emits for a multisig, which use-site an envelope export may carry (rule 10), and which script a Sparrow import reads
(rule 8). `coordinator/scripts/review-class.sh` keys on mnemonic-refugium paths. On this change's file set it would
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
  `- [tk-sparrow-unsorted-multi-sorted-addresses] status=closed@<merge-sha> grade=C kind=funds owner=none filed=2026-11-30 src=coordinator/agent-reports/architect-tk-sparrow-taproot-1130.md#n1 refs=tk-sparrow-taproot-multisig-unimportable repo=tk :: --format sparrow refuses an unsorted multisig (wsh-multi, sh-wsh-multi, unsorted descriptors and md1 cards; exit 2, U1) on export-wallet and restore (before any seed is read); the H10 and green remedies no longer name sparrow; --from-import-json template formats refuse a non-standard envelope use-site (rule 10); import-wallet --format sparrow reads an unsorted multi file as sortedmulti and warns (rule 8, Brian 2026-12-01) (2026-12-01: fixed).`
- New, Minor (docs drift, not this fix's text):
  `- [tk-h10-docs-coldcard-jade-electrum-accept-unsorted] status=open grade=M kind=docs owner=none filed=2026-12-01 src=design/FIX_tk_sparrow_unsorted_multi.md#6 repo=tk :: the technical manual (54-mnemonic-toolkit-api.md:512,:557 accepted shapes; the compatibility matrix coldcard/jade/electrum cells for wsh(multi) and sh(wsh(multi))) and manual 37-wallet-export.md:415-419 ("for the unsorted variants cosigners appear in slot-index order") still say coldcard, jade and electrum emit an unsorted multisig; since H10 they refuse it with exit 2.`
- New, Minor (text precision):
  `- [tk-h10-text-names-wsh-multi-for-general-policy] status=open grade=M kind=ux owner=none filed=2026-12-01 src=design/FIX_tk_sparrow_unsorted_multi.md#3.2 repo=tk :: the H10 refusal says "cannot faithfully export an UNSORTED multisig (wsh-multi / sh-wsh-multi)" for a general wsh miniscript that only contains an unsorted multi( (e.g. tests/fixtures/export_wallet_allow/rcw_wsh_descriptor.txt with --format electrum, and sparrow after this fix); it refuses correctly but names a scheme the holder did not use.`
- New, from r1 M3 (no exact text in the review; not folded):
  `- [tk-h10-sortedmulti-remedy-on-restore] status=open grade=M kind=ux owner=none filed=2026-11-30 src=coordinator/agent-reports/rv-fix-tk-sparrow-unsorted-1201.md#M3 repo=tk :: the H10 refusal's "or use a sortedmulti scheme" cannot be followed on restore --md1 (the card fixes the scheme); fails closed.`
- New, from r1 M4 (stale docs outside this fix's pages; no exact text in the review; not folded):
  `- [tk-docs-stale-sparrow-troubleshooting] status=open grade=M kind=docs owner=none filed=2026-11-30 src=coordinator/agent-reports/rv-fix-tk-sparrow-unsorted-1201.md#M4 repo=tk :: quickstart 52-troubleshooting.md:59,61 and manual 67-troubleshooting.md:45 call --format sparrow a reserved value / deferral stub and send Sparrow users to --format bip388, which Sparrow imports sorted.`
- r1 C1, M1, M2, N1 and N2 are folded (rule 10, section 7 labels, R9, sections 6.2 and 6.4, section 4 item 5), so
  their proposed lines are not filed. The round-0 open question `tk-sparrow-import-unsorted-multi-reads-as-multi` is
  answered by the ruling (rule 8) and is not filed.

## 12. Import ruling (was the round-0 STOP; Brian 2026-12-01)

**The question.** `import-wallet --format sparrow` of an unsorted `multi(...)` file (toolkit 0.108.0 and earlier wrote
these) gave `wsh(multi(...))`, exit 0, no warning (R18 master column). Sparrow watched the sortedmulti addresses for
that same file (section 1). Reading the file as `multi` matches the holder's cards; reading it as `sortedmulti`
matches the coins Sparrow received.

**The ruling** (`coordinator/memory/brian-pr-rulings-1129.md`, 12-01): read it AS SORTED, the way Sparrow used it, and
WARN that the file says `multi(...)` but Sparrow sorts keys, so coins may also be on the unsorted script. Rule 8,
W1, section 4 item 6, section 5 (SPEC) and rows R18-R21, C8 implement it. The decisions the ruling leaves open are
in section 14 (items 10-14).

## 13. Interaction with open work

- **Round 1 re-check.** tk#239's head is now `a1583b8c`. `git diff --stat origin/master...origin/claude/repair-move-t1`
  over the files this round adds (`wallet_import/sparrow.rs`, `wallet_export/green.rs`,
  `tests/cli_import_wallet_sparrow.rs`, `design/SPEC_wallet_import_v0_28_0.md`, `37-wallet-export.md`,
  `45-foreign-formats.md`) is empty. Its `export_wallet.rs` hunks start at :663 and :962, far from rule 10's
  :1090-1147. Hunk positions only; no merge was simulated this round.
- **tk#239** (draft, `claude/repair-move-t1`, round-0 head `1da04d2f`). It does touch these files. `git diff --stat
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

Round 1 (fold of r1 and the 12-01 ruling):

10. Rule 8 fires on `policyType` `MULTI`, no `tr(`, `multi(` present and `sortedmulti(` absent. A `SINGLE` file and
    any taproot file (including `multi_a`) are not touched: the ruling is about Sparrow's MULTI wallets, and Sparrow's
    sorting is the `MULTI` address path (section 1).
11. W1 is one `warning:` line in the existing `warning: import-wallet: <format>:` style (the bsms warnings), naming the
    file's script and the sorted one as Sparrow's `@N/**` text. It is printed in `--json` mode too, and the exit stays 0.
12. No new `--json` field (rule 8): `bundle.descriptor` already shows the sorted script, and a schema change would
    reach every envelope consumer for a one-line notice.
13. A file whose keys are already in BIP-67 order still warns (R21): BIP-67 order is per derived index, so the tool
    cannot show the two scripts equal (measured, rule 8).
14. Legacy `sh(multi(...))` (`P2SH`) is read as sorted and warns too (R20). Sparrow sorts every `MULTI` wallet, and a
    narrower rule would leave one shape reading as a wallet Sparrow never watched.
15. U4 is the reviewer's run text, `BadInput`, exit 2, the style of the general-policy refusal beside it. It runs after
    that refusal and covers all five `format_requires_template` formats, including `coldcard` single-sig (R16), which
    the review did not list: the check sits in the shared branch, and `coldcard` wrote the `<0;1>` file the same way.
16. U3 and green's arm order are the reviewer's run text. Green keeps naming sparrow only for a sorted `--scheme`
    template, the one input `--format sparrow` exports.
17. U1 takes the reviewer's I1 text. The I1 sentence goes into 6.1, 6.3 and 6.4, and 37-wallet-export.md:56-57 is
    edited in this PR (6.4d) rather than left to a FOLLOWUPS line, because it is the same trap.
18. The R18-R21 and C8 inputs are committed fixtures, because the fixed toolkit no longer writes an unsorted Sparrow
    file. The `sh(multi)` fixture is hand-edited and says so (section 7).
19. The restore predicate helper is named `unsorted_multi_tree` (r1 N2).
20. The import rule goes into `SPEC_wallet_import_v0_28_0.md` §11.1 (section 5). That file is the spec of the Sparrow
    parse contract, unlike the brainstorm of item 9.
