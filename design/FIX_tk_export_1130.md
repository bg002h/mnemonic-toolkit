# FIX: `export-wallet` warns on a zero fingerprint, an origin that does not fit the xpub, or a repeated key (every format but `coldcard-edge`)

Model: Claude Opus 5.5 (claude-opus-5-5) (draft); folded with the architect's rulings by Claude Sonnet 5.5
(claude-sonnet-5-5), 2026-11-30 (`coordinator/agent-reports/architect-tk-export-1130.md`, section 11 below).
Small-fix track (RULES.md "Authors"). Branch
`fix/tk-export-1130`, base `origin/master` `3deff36b` (tk 0.107.1; it differs from `6295452d`, where the author ran the first rows and suites, only by 18 appended FOLLOWUPS lines; the fold re-ran every row on `3deff36b`). This document's commit changes no production
code and adds no test file; the builder writes the rows in section 6 on the same branch.

Source: FOLLOWUPS `export-wallet-zero-fingerprint-path-depth-duplicate-keys` (`design/FOLLOWUPS.md` L2502, filed by
tk#236, "deciding the rule for the other formats (refuse, or warn) needs its own plan"), and the md#77 manual line.

Rulings this document builds on:

- **tk#236 follow-up (Brian 2026-11-29 ~22:10; `coordinator/memory/brian-pr-rulings-1129.md` L39):** "export-wallet
  formats other than coldcard-edge, on a zero cosigner fingerprint, an origin length != key depth, or a duplicate
  key: WARN ONLY (keep exit 0, one stderr warning per case). coldcard-edge keeps refusing. Small-fix track after W3."
- **Principle (Brian 2026-11-29; `coordinator/memory/expressive-output-permissive-input.md`):** refuse only when the
  output would definitely be wrong, with a remedy; otherwise accept and warn on stderr.
- **Warning style:** the lower-case `warning: ` prefix and "the value is named, the remedy is the last sentence" form
  of `design/SPEC_repair_move.md` §3.2 (the brief's "§32") and of the existing `--format coldcard-edge` warnings
  (`wallet_export/coldcard_edge.rs:394`). §3.2's own sentences are about bearer strings on argv and do not apply
  here; the six texts of 2.1 are the architect's (S1, section 11).
- **`--format bip388` duplicate refusal (FIX `design/FIX_export_wallet_bip388_validity.md` §11 S3, ruled
  2026-11-24):** BIP-388 L193 requires pairwise distinct keys. This document keeps that refusal (S2, section 11).

**Status: no STOP is open.** S1-S6 and the CHANGELOG exit-code nit are ruled by the architect (section 11); every
point is decided here.

## 1. Summary

Today every format but `coldcard-edge` writes a wallet at exit 0, with no word on stderr, when a key has master
fingerprint `00000000` (an omitted `--slot @N.fingerprint=`), when a key's origin path length is not its xpub
depth, or when two keys share a public key (section 6, "current" column: every RED row prints only the watch-only
note). A "repeated key" is two keys with the same public key and at least one derived path in common (2.2 item 5). After the fix the same calls write the same bytes at the same exit code (0) and print one `warning: ` line
per offending key (or key pair) on stderr, after the wallet is written. `--format coldcard-edge` is unchanged: it
still refuses each of these (exit 2). `--format bip388` still refuses a repeated public key (exit 2), since that
output would definitely be an invalid BIP-388 policy (S2); it warns on the other two cases (rows R14, G3).

The md#77 half needs no change in this repo (section 5.5).

## 2. Holder-visible behaviour (after the fix)

### 2.1 Texts (byte-exact stderr lines, each ending in a newline; ruled S1)

`{label}` is the key's origin as `[fp/path]` (`[fp]` when the origin path is empty); a key with no origin is named by
its own text (a hex key by its hex, row R16), with ` (@N)` appended on the `--scheme` / `--slot` arm (rule 2.2 item
6). `{unit}` is `step` when `{steps}` is 1, else `steps`. `{n}` is the slot number of the key (rule 2.2 item 6).
`{depth}` is the xpub's depth byte; `{dunit}` is `step` when `{depth}` is 1, else `steps`. `{where}` is
`in its [fingerprint/path] in the descriptor` on the `--descriptor` arm and `in its [fingerprint/path] in the imported
wallet` on the `--from-import-json` arm. The backticks below are literal (they match the existing `--scheme` refusal
"Supply the key's real origin with `--slot @0.path=m/...`."). `[fingerprint/path]` is literal text.

- **W-ZERO, `--scheme` arm:**
  `` warning: key {label} has master fingerprint 00000000; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real master fingerprint with `--slot @{n}.fingerprint=` (the signer holding the key shows it as its master fingerprint or XFP). ``
- **W-ZERO, other arms:**
  `warning: key {label} has master fingerprint 00000000; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real master fingerprint {where} (the signer holding the key shows it as its master fingerprint or XFP).`
- **W-DEPTH, `--scheme` arm:**
  `` warning: key {label} has an origin path of {steps} {unit} but its xpub is at depth {depth}; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real path ({depth} {dunit}) with `--slot @{n}.path=m/...`. ``
- **W-DEPTH, other arms:**
  `warning: key {label} has an origin path of {steps} {unit} but its xpub is at depth {depth}; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real path ({depth} {dunit}) {where}.`
- **W-DUP (two keys, neither the taproot internal key):**
  `warning: the keys {label_a} and {label_b} use the same public key, so whoever holds it fills both places (if both positions are in one multisig they count toward that threshold), and a signer may refuse this wallet. Give each cosigner its own key.`
- **W-DUP (the first key of the pair is the taproot internal key):**
  `warning: the internal key {label_a} and the leaf key {label_b} use the same public key; a signer may refuse this wallet. Give each cosigner its own key.`
  (The threshold clause is omitted: the internal key is not in the leaf threshold.)

No `convert` command is printed: `mnemonic convert --from phrase=- --to fingerprint` exits 64 without `--scheme`, so
the way to learn the fingerprint is the signer's own display, as the text says.

### 2.2 The rules

1. **Formats.** The warnings run for every `--format` value except `coldcard-edge`: `bitcoin-core`,
   `bitcoin-core-addresses`, `bip388`, `coldcard`, `coldcard-multisig`, `jade`, `sparrow`, `specter`, `electrum`,
   `green`, `bsms`, `descriptor` (12 values).
2. **Arms.** Both `export-wallet` arms: `run` (`--descriptor`, and `--scheme` with `--slot`) and
   `run_from_import_json` (`--from-import-json`, which passes the import arm: the remedy says `in the imported
   wallet`). `restore --format` applies these warnings to a successfully generated payload before returning it. Warnings use the descriptor remedies and go only to stderr.
3. **When.** Only after the wallet is written: after the stdout line and its watch-only note, or after the
   `--output FILE` write. A call that refuses (any exit other than 0) prints none of them. The exit code is
   unchanged (0). Stdout and the `--output` file are byte-identical to today.
4. **Which keys.** The keys of the canonical descriptor (the text the format emits from), in this order: for `tr`,
   the internal key, then every leaf's keys in leaf order; otherwise every key in descriptor order (miniscript
   `for_each_key`). Each occurrence of a key expression is one key. Keys with or without an origin are enumerated.
   W-ZERO applies to every key that has an origin, extended or single (hex or x-only public key). W-DEPTH applies
   only to extended keys (xpub/tpub, single or multipath) that have an origin (it needs the depth byte). W-DUP
   applies to every key, with or without an origin, extended or single. A key with no origin gives neither W-ZERO
   nor W-DEPTH. Single-sig wallets are covered (S3).
5. **Conditions.**
   - W-ZERO: the origin fingerprint is `00000000`.
   - W-DEPTH: the number of steps in the origin path differs from the xpub's depth byte (an empty path counts as 0
     steps). A depth-0 master key written `[fp]xpub` is 0 = 0 and gives no warning. The child-number,
     depth-0 own-fingerprint and depth-1 parent-fingerprint checks of `coldcard-edge` are not part of this rule.
   - W-DUP also compares public branches after deriving each fixed suffix. Matching public points with the same wildcard and chain code warn even if one descriptor starts at the other key’s child. With no wildcard the derived point suffices.
   - W-DUP (S4, I-1): two keys (i < j) are a duplicate when they have the same public key (the key's
     own public key before any derivation: the single key itself, or the xpub's public key; inside `tr()` keys are
     compared by their x-only form, so the 66-hex and the 64-hex spelling of one key are the same key; elsewhere as
     points) AND at least one derived path in common. The derived
     paths of an extended key are the concrete paths after the xpub, after expanding `<a;b>` into one path per
     alternative, each path together with its wildcard (`*` and `*'` are distinct); a single key has one, the empty path with no wildcard. Origins
     do not matter (one key under two fingerprints or two origin paths warns, R7). So `A/<0;1>/*` with `A/<1;2>/*`
     is a duplicate (both derive `A/1/i`, R15), `A/0/*` with `A/0/*` is a duplicate, and `A/<0;1>/*` with
     `A/<2;3>/*` is not (BIP-388 L195 allows it, G5). Two identical single (hex) keys are a duplicate (R16), and so are a single key and an xpub with that public key and no derivation suffix (R21), or the two spellings of one key inside `tr()` (R22); the same xpub with `/0/*` is not (G6).
6. **Labels.** `{label}` gets ` (@N)` only on the `run` arm with `--scheme` (no `--descriptor`): for a `tr-*`
   scheme with `--taproot-internal-key @K` the internal key is `@K` and the leaf keys are the other slots in
   ascending order; with `--taproot-internal-key nums` the internal key is not an extended key (no warning) and
   the leaf keys are `@0`, `@1`, ...; for every other scheme key j is `@j`. `--descriptor` and
   `--from-import-json` labels have no ` (@N)`, and those arms print no `--slot` remedy.
7. **Count and order.** One line per (key, condition) and one line per offending pair. Per key in key order:
   W-ZERO, then W-DEPTH. After the last key, the W-DUP lines in (i, j) order. No line is printed twice; no
   summary line follows.
8. **Unchanged.** `--format coldcard-edge` (its refusals, texts, exit 2, and its four success warnings);
   `--format bip388`'s repeated-key refusal (exit 2, S2) and every other refusal of every format, including the
   `--scheme` refusal for a slot with no `@N.path=` whose default origin does not fit the xpub (exit 2: ``error: slot
   @0: no `@0.path=` was given, and the default origin m/84'/0'/0' does not match the xpub's own header (depth 4,
   child number 2') ...``; case (b) of the source FOLLOWUPS entry was already refused, so it is not a warning);
   the watch-only note; the `--allow` notes; the network warnings; `restore`; `bundle`; `build-descriptor`.

### 2.3 Surfaces (every call site; grep of `emit_payload(`, `coldcard_edge_warnings`, `check_key` at `6295452d`)

| site | path:line | change |
| --- | --- | --- |
| `run` emit | `crates/mnemonic-toolkit/src/cmd/export_wallet.rs:868` | after the write block (L870-883), before the `coldcard-edge` warning block (L889): `if args.format != CliExportFormat::ColdcardEdge`, print `origin_warnings(&inputs, arm)` with `arm = if args.descriptor.is_none() { OriginArm::Scheme } else { OriginArm::Descriptor }`, each line `writeln!(stderr, ..).map_err(ToolkitError::Io)?` |
| `run_from_import_json` emit | `crates/mnemonic-toolkit/src/cmd/export_wallet.rs:1181` | after the write block (L1183-1197): print `origin_warnings(&inputs, OriginArm::ImportJson)` (this arm already refuses `coldcard-edge` at L923) |
| Edge predicates (unchanged texts) | `crates/mnemonic-toolkit/src/wallet_export/coldcard_edge.rs:314` (zero fp), `:320` (empty path), `:352` (length), `:222-240` (distinct) | none; the refusals keep their bytes and order |
| `restore` emit | `crates/mnemonic-toolkit/src/cmd/restore.rs:3734`, `:4065` | none (S5) |
| unit-test emit calls | `crates/mnemonic-toolkit/src/cmd/export_wallet.rs:1290-1437` | none (they call `emit_payload`, which does not print) |

## 3. Code delta (the architect's reference, run by the architect; the builder writes the code)

The architect built the author's reference patch plus the S1 texts and the S4 rule in a scratch tree and ran section
6's rows on it; the "after" column of section 6 is its output (`/scratch/cache/arch-tk-export-1130/run/rows-fix4.txt`,
module `/scratch/cache/arch-tk-export-1130/fix/crates/mnemonic-toolkit/src/wallet_export/origin_warnings.rs`;
reference only, not committed).

1. New module `crates/mnemonic-toolkit/src/wallet_export/origin_warnings.rs`, declared in
   `wallet_export/mod.rs` next to `mod coldcard_edge;` and re-exported as
   `pub(crate) use origin_warnings::origin_warnings;`. It holds
   `pub(crate) fn origin_warnings(inputs: &EmitInputs, arm: OriginArm) -> Vec<String>` with
   `pub(crate) enum OriginArm { Scheme, Descriptor, ImportJson }` (`Scheme` is `args.descriptor.is_none()` on `run`;
   `Descriptor` is the other `run` case; `ImportJson` is `run_from_import_json`; the arm picks the remedy sentence of
   2.1, and only `Scheme` gives slot labels): parse
   `inputs.canonical_descriptor` with `crate::parse_descriptor::parse_descriptor_lenient` (a parse error returns an
   empty list: the emitter has already parsed it); collect the keys per 2.2 item 4 (`tr.internal_key()`, then
   `tr.leaves()` / `leaf.miniscript().for_each_key`; else `Descriptor::for_each_key`); compute labels per item 6
   (`arm == OriginArm::Scheme && inputs.template.is_some()`, `inputs.taproot_internal_key`); emit per items 5 and 7.
2. The key helpers (`origin_of`, `xpub_of`, `path_str`, `origin_label`) are moved from `coldcard_edge.rs` into the
   new module as `pub(super)` and `coldcard_edge.rs` imports them, so both files read one definition. The
   W-DUP comparison uses a `derivations()` helper that returns the key's concrete paths, each with its wildcard:
   `derivation_path` + `wildcard` for `XPub`, one entry per alternative of `derivation_paths` + `wildcard` for
   `MultiXPub`, the empty path with
   `Wildcard::None` for a single key; two keys are a duplicate when their public keys (a `Single`'s key, x-only keys
   lifted to the even point; an xpub's `public_key`; compared by x-only form inside `tr()`) are equal and the two lists
   share an entry (2.2 item 5).
3. The two call sites of section 2.3.

No new `ToolkitError` variant, no new flag, no GUI schema change (no flag or value changes), no `gui-schema`
count change.

## 4. Spec delta

`design/SPEC_export_wallet_v0_8.md` gains one subsection after its refusal contract, "Origin warnings (every format
but coldcard-edge)", whose body is section 2.1 and 2.2 of this document, verbatim. This PR adds and closes no
FOLLOWUPS line (RULES: only an `owed-to-build` line closes inside a PR); the close of the FOLLOWUPS entry
`export-wallet-zero-fingerprint-path-depth-duplicate-keys` is a direct push after the merge (section 12).

## 5. Manual, GUI-manual and CHANGELOG delta (lockstep)

### 5.1 `docs/manual/src/40-cli-reference/41-mnemonic.md`

- L1599-1600, "Edge 6.4.0X and later also import a BIP-388 policy (`--format bip388`); that route skips the checks
  above." becomes "Edge 6.4.0X and later also import a BIP-388 policy (`--format bip388`); that route skips the
  checks above and prints the warnings below instead (and refuses a repeated public key, as BIP-388 requires)."
- New subsection inserted before L1601 (`### Watching a wallet Core will not describe ...`):

  `### Origin warnings (every format but coldcard-edge)`

  "Every other `--format` writes the wallet as given and exits 0, then prints one `warning:` line on stderr for
  each key whose master fingerprint is `00000000` (an omitted `--slot @N.fingerprint=`), each key whose origin path
  has a different number of steps from its xpub's depth, and each pair of keys that share a public key and
  derive at least one path in common (one key under two origins, or a cosigner repeated as the taproot internal key). A signer that
  checks key origins may refuse such a wallet or fail to sign; supply the real fingerprint and path. The keys are
  named by their `[fingerprint/path]`, plus `(@N)` with `--scheme`. `--format coldcard-edge` refuses each of
  these instead, and `--format bip388` refuses a repeated public key."

### 5.2 `docs/manual/src/30-workflows/37-wallet-export.md`

L288-290, "without it the origin defaults to the all-zeros `[00000000/…]` placeholder (derive the master
fingerprint once with `convert`, exactly as in the four-types recipe above):" becomes "without it the origin
defaults to the all-zeros `[00000000/…]` placeholder and `export-wallet` prints a warning naming that key (derive
the master fingerprint once with `convert`, exactly as in the four-types recipe above):".

Two more lines change here, with the two rendered transcripts of 8 (S6): L385-386, "The 2-of-3 wsh-sortedmulti export
below uses three Trezor-style test xpubs at the BIP-48 wsh path `m/48'/0'/0'/2'`:" becomes "The 2-of-3 wsh-sortedmulti
export below uses three test xpubs at the BIP-48 wsh path `m/48'/0'/0'/2'` (the third is the all-zeros BIP-39 test
seed's, master fingerprint `73c5da0a`):"; and in the `coldcard-multisig` command block L402-403 become
`--slot @2.xpub=xpub6DkFAXWQ2dHxq2vatrt9qyA3bXYU4ToWQwCHbf5XB2mSTexcHZCeKS1VZYcPoBd5X8yVcbXFHJR9R8UCVpt82VX1VhR28mCyxUFL4r6KFrf \`
and `--slot @2.fingerprint=73c5da0a \`.

### 5.3 `docs/manual-gui/src/40-mnemonic/45-export-wallet.md`

After L285 ("The output format. Default `bitcoin-core`. Thirteen allowed values covering the major spending-wallet
ecosystems."), a new paragraph (no heading, so the anchor set is unchanged):

"Every format but `coldcard-edge` writes the wallet and exits 0 but prints a warning for each key with master
fingerprint `00000000`, each key whose origin path does not fit its xpub's depth, and each pair of keys that share a
public key and derive at least one path in common; `coldcard-edge` refuses these, and `bip388` refuses a repeated key."

### 5.4 `CHANGELOG.md`

Under `## [Unreleased]`, a new first subsection:

"### `export-wallet` warns on a zero fingerprint, an origin that does not fit the xpub, or a repeated key

- **`export-wallet`** (every `--format` but `coldcard-edge`, with `--descriptor`, `--scheme` or
  `--from-import-json`): after the wallet is written, one `warning:` line on stderr per key with master
  fingerprint `00000000`, per key whose origin path length differs from its xpub depth, and per pair of keys with
  the same public key and at least one derived path in common. Output and exit code (0) are unchanged.
  `--format coldcard-edge` still refuses each case; `--format bip388` still refuses a repeated public key."

The same commit corrects two existing `[Unreleased]` lines (Nit; the binary exits 2, run: row G2, and engrave
`SPEC_constellation_exit_codes.md` rev 6 section 3 test 6 gives 2 for an input whose parts disagree, with no flag that
waives it): L96 "It refuses (exit 1) what Edge refuses or would register differently" becomes "It refuses (exit 2)
what Edge refuses or would register differently"; L105 "`export-wallet --from-import-json` and `restore` refuse
`--format coldcard-edge` (exit 1)." becomes "... (exit 2)." (run: that combination exits 2 and refuses before it
reads the file; section 3 test 1 would give 64, which is the separate FOLLOWUP of section 12).

### 5.5 md#77 (`--allow-invalid-miniscript` refusal now exits 8)

No change. The only toolkit line that states that refusal's exit code,
`docs/manual/src/40-cli-reference/42-md.md:184` ("Without it such a card is refused, exit 8, with nothing on
stdout"), already says 8 (since `1991f3e9`, 2026-11-26); L187 states no code. `grep -rn "allow-invalid-miniscript"`
over `docs/ README.md CHANGELOG.md` finds only 42-md.md (L184, L187, L222). descriptor-mnemonic `8e3b18f4` (in
`77aa30bc`) changed `CliError::Unsupported` (2) to `CliError::Refused` (8) and kept the printed line. The
`(unreleased: md-cli after 0.21.0: ...)` marker on L184 stays until the CI md pin moves (FOLLOWUPS
`tk-md-address-allow-invalid-miniscript-manual`, `tk228-transcripts-sibling-pins`).

## 6. RED rows

Fixture (public BIP-48/87 watch-only test xpubs, the constants of `tests/export_wallet_coldcard_edge.rs` L17-27;
no seed is used):

- `A` = `xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX` (fp `b8688df1`, depth 4)
- `B` = `xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6` (fp `28645006`, depth 4)
- `C` = `xpub6Buxw9MmbkJr4iAw8SACNci2hQNuPCMwt9P7HkK62ZQAW9UcJaQ2bc6ARD892TToQQ9Rp6AHujHxBLXqAsvn5fRnLfnhKSRfz8qtaoyKUYx` (fp `5436d724`, depth 3)
- `M` = `xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8` (master, fp `3442193e`, depth 0)
- `ka` = `[b8688df1/48'/0'/0'/2']$A/<0;1>/*`, `kb` = `[28645006/48'/0'/0'/2']$B/<0;1>/*`,
  `kc` = `[5436d724/87'/0'/0']$C/<0;1>/*`; `S` = `--multisig-path-family bip48 --threshold 2`.

`WO` below is the existing stdout note `note: stdout is watch-only — public keys only, cannot spend`. Every row was
run on `origin/master` `3deff36b` (the "current" column; the fold agent re-ran every row on that binary on
2026-11-30 and every R row printed WO only) and on the architect's reference build (the "after" column, texts of 2.1),
stdout to a file, stderr captured whole. All rows exit 0 before and after except G2 and G3 (exit 2 both times);
stdout bytes are identical before and after on every row. In the "after" column `W-ZERO`, `W-DEPTH` and `W-DUP`
are the texts of 2.1 with the labels and numbers given; the byte-exact lines are in the block below the table.

| id | command (`mnemonic export-wallet ...`) | current stderr | after stderr (WO first where shown) |
| --- | --- | --- | --- |
| R1 | `--format descriptor --scheme wsh-sortedmulti $S --slot @0.xpub=$A --slot @0.fingerprint=b8688df1 --slot "@0.path=m/48'/0'/0'/2'" --slot @1.xpub=$B --slot "@1.path=m/48'/0'/0'/2'" --slot @2.xpub=$C --slot @2.fingerprint=5436d724 --slot "@2.path=m/87'/0'/0'"` | WO | WO; W-ZERO, `--scheme` text, label `[00000000/48'/0'/0'/2'] (@1)`, remedy `--slot @1.fingerprint=` |
| R2 | `--format bitcoin-core --descriptor "wsh(sortedmulti(2,$ka,[00000000/48'/0'/0'/2']$B/<0;1>/*,$kc))"` | WO | WO; W-ZERO, descriptor text, `[00000000/48'/0'/0'/2']` |
| R3 | `--format bitcoin-core --from-import-json r3.json`, where `r3.json` is `import-wallet --format descriptor --blob r3.desc --json` of R2's descriptor written by `--format descriptor` | WO | WO; W-ZERO, imported-wallet text, `[00000000/48'/0'/0'/2']` (same call as R18) |
| R4 | `--format coldcard-multisig --scheme wsh-sortedmulti $S` with R1's slots but `@0.path=m/87'/0'/0'` and `@1.fingerprint=28645006` | WO | WO; W-DEPTH, `--scheme` text, `[b8688df1/87'/0'/0'] (@0)`, 3 steps, depth 4, remedy ``(4 steps) with `--slot @0.path=m/...` `` |
| R5 | `--format descriptor --descriptor "wsh(sortedmulti(2,$ka,$kb,[5436d724]$C/<0;1>/*))"` | WO | WO; W-DEPTH, descriptor text, `[5436d724]`, 0 steps, depth 3 |
| R6 | `--format bsms --descriptor "wsh(sortedmulti(2,$ka,$kb,[5436d724/87'/0'/0'/0']$C/<0;1>/*))"` | WO | WO; W-DEPTH, descriptor text, `[5436d724/87'/0'/0'/0']`, 4 steps, depth 3 |
| R7 | `--format bitcoin-core --descriptor "wsh(sortedmulti(2,$ka,$kb,[11111111/48'/0'/0'/2']$B/<0;1>/*))"` | WO | WO; W-DUP (`the keys` text) `[28645006/48'/0'/0'/2']` and `[11111111/48'/0'/0'/2']` |
| R8 | `--format jade --scheme wsh-sortedmulti $S`, slots `@0` = A (b8688df1, m/48'/0'/0'/2'), `@1` = B (28645006, m/48'/0'/0'/2'), `@2` = B (11111111, m/48'/0'/0'/2') | WO | WO; W-DUP (`the keys` text) `[28645006/48'/0'/0'/2'] (@1)` and `[11111111/48'/0'/0'/2'] (@2)` |
| R9 | `--format descriptor --descriptor "tr($ka,sortedmulti_a(1,$ka,$kb))"` | WO | WO; W-DUP (internal-key text) `the internal key [b8688df1/48'/0'/0'/2'] and the leaf key [b8688df1/48'/0'/0'/2']` (same call as R19) |
| R10 | `--format sparrow --scheme bip84 --slot @0.xpub=$C --slot "@0.path=m/84'/0'/0'"` | WO | WO; W-ZERO, `--scheme` text, `[00000000/84'/0'/0'] (@0)`, remedy `--slot @0.fingerprint=` (S3) |
| R11 | `--format descriptor --descriptor "wsh(sortedmulti(2,[b8688df1/87'/0'/0']$A/<0;1>/*,[00000000/48'/0'/0'/2']$B/<0;1>/*,[11111111/48'/0'/0'/2']$B/<0;1>/*))"` | WO | WO; then exactly three lines in this order: W-DEPTH, descriptor text, `[b8688df1/87'/0'/0']` 3 steps depth 4 (remedy `(4 steps)`); W-ZERO, descriptor text, `[00000000/48'/0'/0'/2']`; W-DUP (`the keys` text) `[00000000/48'/0'/0'/2']` and `[11111111/48'/0'/0'/2']` |
| R12 | R2 with `--format descriptor --output r12.txt` | (empty) | W-ZERO, descriptor text, `[00000000/48'/0'/0'/2']` only (no WO on the file branch); `r12.txt` is 455 bytes before and after |
| G1 | `--format descriptor --descriptor "wsh(sortedmulti(2,$ka,$kb,$kc))"` | WO | WO (guard: no warning) |
| G2 | `--format coldcard-edge --descriptor "tr($ka,sortedmulti_a(2,[00000000/48'/0'/0'/2']$B/<0;1>/*,$kc))"` | exit 2, `error: --format coldcard-edge: key [00000000/48'/0'/0'/2'] has master fingerprint 00000000 (an omitted --slot @N.fingerprint= is rendered as 00000000); supply each key's real master fingerprint` | the same (guard) |
| G3 | `--format bip388` with R7's descriptor | exit 2, `error: --format bip388 cannot express a wallet that uses one public key more than once (keys_info @1 and @2: $B): a BIP-388 wallet policy requires pairwise distinct keys; use --format descriptor or --format bitcoin-core for this wallet` | the same (guard; S2) |
| G4 | `--format descriptor --descriptor "wsh(sortedmulti(1,[3442193e]$M/<0;1>/*,$kb))"` | WO | WO (guard: depth 0, 0 steps) |
| G5 | `--format descriptor --descriptor "wsh(or_d(pk($ka),and_v(v:pk([b8688df1/48'/0'/0'/2']$A/<2;3>/*),older(1000))))"` | WO | WO (guard; S4) |
| R15 | `--format descriptor --descriptor "wsh(or_d(pk($ka),and_v(v:pk([b8688df1/48'/0'/0'/2']$A/<1;2>/*),older(1000))))"` (S4: `A/<0;1>/*` and `A/<1;2>/*` both derive `A/1/i`) | WO | WO; W-DUP (`the keys` text) `[b8688df1/48'/0'/0'/2']` and `[b8688df1/48'/0'/0'/2']` |
| R16 | `--format descriptor --descriptor "wsh(sortedmulti(2,$G,$G,$kb))"`, `G=0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798` | WO | WO; W-DUP (`the keys` text) with labels `$G` and `$G` (the full hex twice) |
| R17 | `--format descriptor --descriptor "wsh(sortedmulti(2,[00000000/48'/0'/0'/2'/0/0]$G,$ka,$kb))"` | WO | WO; W-ZERO, descriptor text, `[00000000/48'/0'/0'/2'/0/0]` (a single key with an origin) |
| R18 | R3 (`--format bitcoin-core --from-import-json r3.json`) | WO | WO; W-ZERO, imported-wallet text: ends `Supply the key's real master fingerprint in its [fingerprint/path] in the imported wallet (the signer holding the key shows it as its master fingerprint or XFP).` |
| R19 | R9 | WO | WO; `warning: the internal key [b8688df1/48'/0'/0'/2'] and the leaf key [b8688df1/48'/0'/0'/2'] use the same public key; a signer may refuse this wallet. Give each cosigner its own key.` |
| R21 | `--format descriptor --descriptor "wsh(sortedmulti(2,$G,$XG,$kb))"`, `G` as R16, `XG=xpub661MyMwAqRbcEcVW3ed6UZE1cmFoVFxq4jLanmwzXi4WwKjMzhUQ3LLPd6wdxM5sgXS2y7LwWfHxJgfxHgXcEtXpzdetkzZVzqLM6NR7L6K` (public key `$G`, depth 0, no derivation suffix) | WO | WO; W-DUP (`the keys` text) with labels `$G` and `$XG` (the full hex, then the xpub text) |
| R22 | `--format descriptor --descriptor "tr($NUMS,multi_a(2,$G,$GX,$kb))"`, `GX=79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798`, `NUMS=50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0` | WO | WO; W-DUP (`the keys` text) with labels `$G` and `$GX` (the 66-hex and the 64-hex spelling of one key) |
| G6 | `--format descriptor --descriptor "wsh(sortedmulti(2,$G,$XG/0/*,$kb))"` | WO | WO (guard: the same xpub with `/0/*` is not the key itself; S4) |
| R20 | `make -C docs/manual verify-examples` with `MNEMONIC_BIN` the GREEN build, S6 change applied (section 8) | with the old `@2` key and the GREEN build: `37-wallet-export-coldcard-multisig` and `37-wallet-export-sparrow` each drift by one W-DEPTH line; with the new `@2` key and the nine `.err` regenerated, on the base build: the nine regenerated `.err` fail (the base prints no warning) | both 37 transcripts pass with no `warning:` line; all nine regenerated `.err` pass; only the 4 pre-existing failures remain |

Byte-exact "after" output of the architect's reference build (`rows-fix4.txt`; `E:` is one stderr line, the
`warning:` lines are the full text, backticks literal). R18 is R3's call and R19 is R9's call (same output as the R3
and R9 blocks); R14 is below the block; R20 is a command row.

```text
[R1] exit=0 stdout_bytes=455
  E: note: stdout is watch-only — public keys only, cannot spend
  E: warning: key [00000000/48'/0'/0'/2'] (@1) has master fingerprint 00000000; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real master fingerprint with `--slot @1.fingerprint=` (the signer holding the key shows it as its master fingerprint or XFP).
[R2] exit=0 stdout_bytes=1142
  E: note: stdout is watch-only — public keys only, cannot spend
  E: warning: key [00000000/48'/0'/0'/2'] has master fingerprint 00000000; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real master fingerprint in its [fingerprint/path] in the descriptor (the signer holding the key shows it as its master fingerprint or XFP).
[R3] exit=0 stdout_bytes=1142
  E: note: stdout is watch-only — public keys only, cannot spend
  E: warning: key [00000000/48'/0'/0'/2'] has master fingerprint 00000000; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real master fingerprint in its [fingerprint/path] in the imported wallet (the signer holding the key shows it as its master fingerprint or XFP).
[R4] exit=0 stdout_bytes=494
  E: note: stdout is watch-only — public keys only, cannot spend
  E: warning: key [b8688df1/87'/0'/0'] (@0) has an origin path of 3 steps but its xpub is at depth 4; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real path (4 steps) with `--slot @0.path=m/...`.
[R5] exit=0 stdout_bytes=445
  E: note: stdout is watch-only — public keys only, cannot spend
  E: warning: key [5436d724] has an origin path of 0 steps but its xpub is at depth 3; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real path (3 steps) in its [fingerprint/path] in the descriptor.
[R6] exit=0 stdout_bytes=540
  E: note: stdout is watch-only — public keys only, cannot spend
  E: warning: key [5436d724/87'/0'/0'/0'] has an origin path of 4 steps but its xpub is at depth 3; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real path (3 steps) in its [fingerprint/path] in the descriptor.
[R7] exit=0 stdout_bytes=1148
  E: note: stdout is watch-only — public keys only, cannot spend
  E: warning: the keys [28645006/48'/0'/0'/2'] and [11111111/48'/0'/0'/2'] use the same public key, so whoever holds it fills both places (if both positions are in one multisig they count toward that threshold), and a signer may refuse this wallet. Give each cosigner its own key.
[R8] exit=0 stdout_bytes=446
  E: note: stdout is watch-only — public keys only, cannot spend
  E: warning: the keys [28645006/48'/0'/0'/2'] (@1) and [11111111/48'/0'/0'/2'] (@2) use the same public key, so whoever holds it fills both places (if both positions are in one multisig they count toward that threshold), and a signer may refuse this wallet. Give each cosigner its own key.
[R9] exit=0 stdout_bytes=459
  E: note: stdout is watch-only — public keys only, cannot spend
  E: warning: the internal key [b8688df1/48'/0'/0'/2'] and the leaf key [b8688df1/48'/0'/0'/2'] use the same public key; a signer may refuse this wallet. Give each cosigner its own key.
[R10] exit=0 stdout_bytes=580
  E: note: stdout is watch-only — public keys only, cannot spend
  E: warning: key [00000000/84'/0'/0'] (@0) has master fingerprint 00000000; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real master fingerprint with `--slot @0.fingerprint=` (the signer holding the key shows it as its master fingerprint or XFP).
[R11] exit=0 stdout_bytes=455
  E: note: stdout is watch-only — public keys only, cannot spend
  E: warning: key [b8688df1/87'/0'/0'] has an origin path of 3 steps but its xpub is at depth 4; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real path (4 steps) in its [fingerprint/path] in the descriptor.
  E: warning: key [00000000/48'/0'/0'/2'] has master fingerprint 00000000; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real master fingerprint in its [fingerprint/path] in the descriptor (the signer holding the key shows it as its master fingerprint or XFP).
  E: warning: the keys [00000000/48'/0'/0'/2'] and [11111111/48'/0'/0'/2'] use the same public key, so whoever holds it fills both places (if both positions are in one multisig they count toward that threshold), and a signer may refuse this wallet. Give each cosigner its own key.
[R12] exit=0 stdout_bytes=0
  E: warning: key [00000000/48'/0'/0'/2'] has master fingerprint 00000000; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real master fingerprint in its [fingerprint/path] in the descriptor (the signer holding the key shows it as its master fingerprint or XFP).
  r12.txt bytes=455
[R13] exit=0 stdout_bytes=446
  E: note: stdout is watch-only — public keys only, cannot spend
  E: warning: key [28645006/48'] has an origin path of 1 step but its xpub is at depth 4; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real path (4 steps) in its [fingerprint/path] in the descriptor.
[R15] exit=0 stdout_bytes=335
  E: note: stdout is watch-only — public keys only, cannot spend
  E: warning: the keys [b8688df1/48'/0'/0'/2'] and [b8688df1/48'/0'/0'/2'] use the same public key, so whoever holds it fills both places (if both positions are in one multisig they count toward that threshold), and a signer may refuse this wallet. Give each cosigner its own key.
[R16] exit=0 stdout_bytes=306
  E: note: stdout is watch-only — public keys only, cannot spend
  E: warning: the keys 0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798 and 0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798 use the same public key, so whoever holds it fills both places (if both positions are in one multisig they count toward that threshold), and a signer may refuse this wallet. Give each cosigner its own key.
[R17] exit=0 stdout_bytes=409
  E: note: stdout is watch-only — public keys only, cannot spend
  E: warning: key [00000000/48'/0'/0'/2'/0/0] has master fingerprint 00000000; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real master fingerprint in its [fingerprint/path] in the descriptor (the signer holding the key shows it as its master fingerprint or XFP).
[R21] exit=0 stdout_bytes=351
  E: note: stdout is watch-only — public keys only, cannot spend
  E: warning: the keys 0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798 and xpub661MyMwAqRbcEcVW3ed6UZE1cmFoVFxq4jLanmwzXi4WwKjMzhUQ3LLPd6wdxM5sgXS2y7LwWfHxJgfxHgXcEtXpzdetkzZVzqLM6NR7L6K use the same public key, so whoever holds it fills both places (if both positions are in one multisig they count toward that threshold), and a signer may refuse this wallet. Give each cosigner its own key.
[R22] exit=0 stdout_bytes=364
  E: note: stdout is watch-only — public keys only, cannot spend
  E: warning: the keys 0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798 and 79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798 use the same public key, so whoever holds it fills both places (if both positions are in one multisig they count toward that threshold), and a signer may refuse this wallet. Give each cosigner its own key.
[G6] exit=0 stdout_bytes=355
  E: note: stdout is watch-only — public keys only, cannot spend
```

### 6.1 Current output (origin/master `3deff36b`, run by the fold agent on 2026-11-30)

Every row of 6 on the base build (`cargo build --locked -p mnemonic-toolkit`, cargo 1.85.0), stdout to a file, stderr
captured whole (`E:` is one stderr line). Each R row prints only the watch-only note, which is the RED: the
`warning:` lines of the "after" column are absent. G2 and G3 exit 2 on the base as they do after.

```text
[R1] exit=0 stdout_bytes=455
  E: note: stdout is watch-only — public keys only, cannot spend
[R2] exit=0 stdout_bytes=1142
  E: note: stdout is watch-only — public keys only, cannot spend
[R3] exit=0 stdout_bytes=1142
  E: note: stdout is watch-only — public keys only, cannot spend
[R4] exit=0 stdout_bytes=494
  E: note: stdout is watch-only — public keys only, cannot spend
[R5] exit=0 stdout_bytes=445
  E: note: stdout is watch-only — public keys only, cannot spend
[R6] exit=0 stdout_bytes=540
  E: note: stdout is watch-only — public keys only, cannot spend
[R7] exit=0 stdout_bytes=1148
  E: note: stdout is watch-only — public keys only, cannot spend
[R8] exit=0 stdout_bytes=446
  E: note: stdout is watch-only — public keys only, cannot spend
[R9] exit=0 stdout_bytes=459
  E: note: stdout is watch-only — public keys only, cannot spend
[R10] exit=0 stdout_bytes=580
  E: note: stdout is watch-only — public keys only, cannot spend
[R11] exit=0 stdout_bytes=455
  E: note: stdout is watch-only — public keys only, cannot spend
[R12] exit=0 stdout_bytes=0
  r12.txt bytes=455
[R13] exit=0 stdout_bytes=446
  E: note: stdout is watch-only — public keys only, cannot spend
[R15] exit=0 stdout_bytes=335
  E: note: stdout is watch-only — public keys only, cannot spend
[R16] exit=0 stdout_bytes=306
  E: note: stdout is watch-only — public keys only, cannot spend
[R17] exit=0 stdout_bytes=409
  E: note: stdout is watch-only — public keys only, cannot spend
[G1] exit=0 stdout_bytes=455
  E: note: stdout is watch-only — public keys only, cannot spend
[G2] exit=2 stdout_bytes=0
  E: error: --format coldcard-edge: key [00000000/48'/0'/0'/2'] has master fingerprint 00000000 (an omitted --slot @N.fingerprint= is rendered as 00000000); supply each key's real master fingerprint
[G3] exit=2 stdout_bytes=0
  E: error: --format bip388 cannot express a wallet that uses one public key more than once (keys_info @1 and @2: xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6): a BIP-388 wallet policy requires pairwise distinct keys; use --format descriptor or --format bitcoin-core for this wallet
[G4] exit=0 stdout_bytes=302
  E: note: stdout is watch-only — public keys only, cannot spend
[G5] exit=0 stdout_bytes=335
  E: note: stdout is watch-only — public keys only, cannot spend
[R18] exit=0 stdout_bytes=1142
  E: note: stdout is watch-only — public keys only, cannot spend
[R19] exit=0 stdout_bytes=459
  E: note: stdout is watch-only — public keys only, cannot spend
[R21] exit=0 stdout_bytes=351
  E: note: stdout is watch-only — public keys only, cannot spend
[R22] exit=0 stdout_bytes=364
  E: note: stdout is watch-only — public keys only, cannot spend
[G6] exit=0 stdout_bytes=355
  E: note: stdout is watch-only — public keys only, cannot spend
```

R14 (`r14.sh`: R1's call under each format, W-ZERO `--scheme` lines counted by `grep -c '^warning: key \[00000000/48'`;
`wzero=1` and `lines=2` after the fix) on the base:

```text
descriptor exit=0 wzero=0 lines=1
bitcoin-core exit=0 wzero=0 lines=1
bitcoin-core-addresses exit=0 wzero=0 lines=1
bip388 exit=0 wzero=0 lines=1
coldcard exit=0 wzero=0 lines=1
coldcard-multisig exit=0 wzero=0 lines=1
jade exit=0 wzero=0 lines=1
sparrow exit=0 wzero=0 lines=1
electrum exit=0 wzero=0 lines=1
bsms exit=0 wzero=0 lines=1
specter exit=0 wzero=0 lines=1
green exit=0 wzero=0 lines=1
coldcard-edge exit=2 warning: taproot multisig under --multisig-path-family bip48 derives at m/48'/<coin>'/<ac
```

and on the architect's build (after):

```text
descriptor exit=0 wzero=1 lines=2
bitcoin-core exit=0 wzero=1 lines=2
bitcoin-core-addresses exit=0 wzero=1 lines=2
bip388 exit=0 wzero=1 lines=2
coldcard exit=0 wzero=1 lines=2
coldcard-multisig exit=0 wzero=1 lines=2
jade exit=0 wzero=1 lines=2
sparrow exit=0 wzero=1 lines=2
electrum exit=0 wzero=1 lines=2
bsms exit=0 wzero=1 lines=2
specter exit=0 wzero=1 lines=2
green exit=0 wzero=1 lines=2
coldcard-edge exit=2 warning: taproot multisig under --multisig-path-family bip48 derives at m/48'/<coin>'/<ac
```

R20 (`verify-examples` over all 62 transcripts, `MD_BIN`/`MS_BIN`/`MK_BIN` the installed `~/.cargo/bin` builds):

| build | transcripts | result |
| --- | --- | --- |
| base, as committed | `3deff36b` | 4 failures: `42-md-repair-text` STDERR, `44-mk-repair-json` STDOUT and STDERR, `44-mk-repair-text` STDERR |
| architect's build, as committed (old `@2` key) | `3deff36b` | those 4, plus `37-wallet-export-coldcard-multisig` and `37-wallet-export-sparrow` (one W-DEPTH line each) and the nine `.err` of 8 (STDERR drift, one W-DEPTH line each) |
| base, S6 applied (new `@2` key; `.out` and nine `.err` regenerated from the architect's build) | RED | those 4, plus the nine regenerated `.err` (STDERR drift: the base prints no warning); both 37 transcripts pass |
| architect's build, S6 applied | GREEN | only those 4 fail; both 37 transcripts and all nine `.err` pass |

The regenerated files changed by exactly one added `warning:` line in each of the nine `.err`; the two 37 `.out` differ
from the committed ones only in the third key (`5436D724: xpub6Buxw9...` -> `73C5DA0A: xpub6DkFAXWQ2dHxq2vatrt9...`,
`"masterFingerprint": "5436d724"` -> `"73c5da0a"` and the `extendedPublicKey` line) and carry no `warning:` line.

**Test rows the builder writes** (new file `crates/mnemonic-toolkit/tests/export_wallet_origin_warnings.rs`; each R row
asserts exit 0, stdout non-empty with no `warning:` in it, and stderr's lines equal exactly the list in the table
above (WO first on the stdout branch, then the warnings in rule 2.2 item 7's order); R12 also asserts the
`--output` file equals R2's stdout under `--format descriptor`. RED on `3deff36b` because the warning lines are
absent):

| row | test name | covers |
| --- | --- | --- |
| R1 | `origin_warn_zero_fp_scheme_descriptor` | W-ZERO, `(@N)` label |
| R2 | `origin_warn_zero_fp_descriptor_bitcoin_core` | W-ZERO, `--descriptor` arm |
| R3 | `origin_warn_zero_fp_from_import_json` | `run_from_import_json` site |
| R4 | `origin_warn_depth_scheme_coldcard_multisig` | W-DEPTH, `(@N)` |
| R5 | `origin_warn_depth_empty_path` | 0 steps |
| R6 | `origin_warn_depth_long_path_bsms` | steps > depth |
| R7 | `origin_warn_dup_two_fingerprints` | W-DUP `the keys` |
| R8 | `origin_warn_dup_scheme_jade` | W-DUP `(@N)` |
| R9 | `origin_warn_dup_internal_key_in_leaf` | W-DUP `the internal key` |
| R10 | `origin_warn_zero_fp_single_sig_sparrow` | single-sig (S3) |
| R11 | `origin_warn_order_depth_zero_dup` | order rule 2.2 item 7 |
| R12 | `origin_warn_output_file` | `--output` branch |
| R13 | `origin_warn_one_step_singular` | `--format descriptor --descriptor "wsh(sortedmulti(2,$ka,[28645006/48']$B/<0;1>/*,$kc))"`: stderr is WO then exactly `warning: key [28645006/48'] has an origin path of 1 step but its xpub is at depth 4; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real path (4 steps) in its [fingerprint/path] in the descriptor.` (the architect's build; the block above) |
| R14 | `origin_warn_every_format_but_edge` | R1's call under each of `descriptor`, `bitcoin-core`, `bitcoin-core-addresses`, `bip388`, `coldcard`, `coldcard-multisig`, `jade`, `sparrow`, `electrum`, `bsms` (10 formats), plus `specter` with `--wallet-name w` added, plus `green` on R10's single-sig call (green refuses multisig): each exits 0 and its stderr carries the W-ZERO line (`--scheme` text) exactly once (run on the architect's build for all 12, below) |
| R15 | `origin_warn_dup_overlapping_multipath` | S4 / I-1: same xpub under `<0;1>` and `<1;2>` |
| R16 | `origin_warn_dup_single_hex_keys` | two identical single (hex) keys; the label is the hex |
| R17 | `origin_warn_zero_fp_single_key_descriptor` | W-ZERO on a single key with an origin |
| R18 | `origin_warn_zero_fp_import_arm_remedy` | R3's call: the import-arm remedy sentence |
| R19 | `origin_warn_dup_internal_key_text` | R9's call: the internal-key text (no threshold clause) |
| R21 | `origin_warn_dup_hex_and_bare_xpub` | a single key and an xpub with that public key and no suffix (I-1 of the FIX review) |
| R22 | `origin_warn_dup_tr_two_spellings` | the 66-hex and the 64-hex spelling of one key inside `tr()` |
| R20 | (no Rust test; the `docs/manual` `verify-examples` target in the gate) | S6: the two rendered transcripts carry no warning |
| G6 | `origin_warn_guard_hex_and_derived_xpub` | pass before and after: the same xpub with `/0/*` is not the key itself |
| G1-G5 | `origin_warn_guard_clean`, `origin_warn_guard_coldcard_edge_refuses`, `origin_warn_guard_bip388_dup_refuses`, `origin_warn_guard_depth0_master`, `origin_warn_guard_two_suffixes` | pass before and after |

R1-R19, R21, R22 (and R20 at its stage) are seen to fail on `3deff36b` before the code lands (RED), then pass (GREEN); G1-G5
and G6 pass before and after. The test names are the TRACE row names, exactly as in the table (R15-R19 take the architect's
scratch test names `arch_dup_overlapping_multipath`, `arch_dup_single_hex_keys`, `arch_zero_fp_single_key`,
`arch_zero_fp_import_arm_remedy`, `arch_internal_key_dup_text` with the `origin_warn_` prefix of the other rows; R15
and R16 and R17 are the architect's extra rows X1, X7, X8).

## 7. Coverage (ruling sentence → rows)

| ruling text | rows |
| --- | --- |
| "formats other than coldcard-edge" | R14 (all 12), G2 |
| "a zero cosigner fingerprint" | R1, R2, R3, R10, R12, R17, R18 |
| "an origin length != key depth" | R4, R5, R6, R13, G4 |
| "a duplicate key" | R7, R8, R9, R15, R16, R19, R21, R22, G3 (bip388, S2), G5 (S4), G6 (S4) |
| "WARN ONLY (keep exit 0 ...)" | every R row asserts exit 0 and unchanged stdout |
| "one stderr warning per case" | R11 (three cases, three lines, fixed order) |
| "coldcard-edge keeps refusing" | G2 and the existing `tests/export_wallet_coldcard_edge.rs` rows |

## 8. Tests that change

Measured by the author and re-measured by the architect (each suite once to a file): `cargo nextest run --locked -p
mnemonic-toolkit -j 6 --no-fail-fast` on the base and on the final scratch build, and `make -C docs/manual
verify-examples` with `MNEMONIC_BIN` set to each binary (`MD_BIN`/`MS_BIN`/`MK_BIN` the installed `~/.cargo/bin`
builds).

- **Rust tests: none of the existing ones change.** Base: `4899 tests run: 4899 passed, 31 skipped`. Architect's
  final scratch build (S1 texts + S4 + the 7 architect rows): `4906 run, 4906 passed, 31 skipped` (4899 + 7). The
  same 7 rows on the base: 6 fail for the missing warning, the guard passes. Plant (W-DUP on the public key alone):
  the guard `arch_dup_disjoint_multipath_guard` fails, the other 6 pass. No existing test asserts the whole stderr
  of an export-wallet call that hits one of the three conditions. The new file is
  `crates/mnemonic-toolkit/tests/export_wallet_origin_warnings.rs` (section 6).
- **Manual transcripts, split by S6 (11 would drift; the base run's 4 failures are pre-existing, below).** Only two
  of the eleven reach a reader (`include=` at `37-wallet-export.md` L120 sparrow, L410 coldcard-multisig; no
  `include=` of any `cross-format-recipes/` or `foreign-formats/` transcript). The two rendered examples put a depth-3
  BIP-87 xpub under `m/48'/0'/0'/2'`, so the manual's own prose is false today and the rendered output would show a
  warning the holder copying the command with real keys never sees.
  1. **Two rendered transcripts, fixture replaced.** In `docs/manual/transcripts/37-wallet-export-sparrow.cmd` and
     `37-wallet-export-coldcard-multisig.cmd` slot `@2` becomes the BIP-39 all-zeros test seed's key at
     `m/48'/0'/0'/2'`: `--slot @2.xpub=xpub6DkFAXWQ2dHxq2vatrt9qyA3bXYU4ToWQwCHbf5XB2mSTexcHZCeKS1VZYcPoBd5X8yVcbXFHJR9R8UCVpt82VX1VhR28mCyxUFL4r6KFrf`
     and `--slot @2.fingerprint=73c5da0a` (`mnemonic convert --from phrase=- --to xpub --path "m/48'/0'/0'/2'"`;
     pinned as `XPUB4_0` in `tests/cli_cross_tool_differential.rs:56`; the manual already uses that seed on mainnet at
     `37-wallet-export.md` L313; it is not one of the signet-only partition seeds). Their `.out` are regenerated from
     the binary (not hand-edited), and `37-wallet-export.md` L385-386 and L402-403 change as in 5.2. Run: both
     examples print 0 warnings on the base and on the fix; the original keys printed one W-DEPTH line each on the fix.
     Their slots are inline in the `.cmd` (no shared fixture), so the fix is local.
  2. **Nine verify-only transcripts, `.err` regenerated.** They read shared fixtures (key `C` is in 63 files under
     `crates/` and `docs/`); replacing the fixtures re-pins many Rust tests and is its own PR (section 12). Each
     `.err` is regenerated by running its `.cmd` with the GREEN binary and gains one W-DEPTH line (all nine go
     through `--from-import-json`, so each carries the imported-wallet text of 2.1; run: section 6.1); the builder
     checks the diff is that one warning line per file and does not hand-edit:

  | `cross-format-recipes/recipe-1-bsms-to-bitcoin-core.cmd` | `.err` | one W-DEPTH line: `[5436d724/48'/0'/0'/1']`, 4 steps, depth 3 |
  | `cross-format-recipes/recipe-3-bsms-to-bip388.cmd` | `.err` | one W-DEPTH line: `[5436d724/48'/0'/0'/2']`, 4 steps, depth 3 |
  | `cross-format-recipes/recipe-4-sparrow-to-bsms.cmd` | `.err` | one W-DEPTH line: `[5436d724/48'/0'/0'/2']`, 4 steps, depth 3 |
  | `cross-format-recipes/recipe-6-coldcard-singlesig-to-bip388.cmd` | `.err` | one W-DEPTH line: `[b8688df1/84'/0'/0']`, 3 steps, depth 4 |
  | `cross-format-recipes/recipe-7-jade-to-bsms.cmd` | `.err` | one W-DEPTH line: `[b7f7dfea/48'/0'/0'/2']`, 4 steps, depth 3 |
  | `cross-format-recipes/recipe-8-electrum-multisig-to-bsms.cmd` | `.err` | one W-DEPTH line: `[5436d724/48'/0'/0'/2']`, 4 steps, depth 3 |
  | `foreign-formats/roundtrip-coldcard-multisig.cmd` | `.err` | one W-DEPTH line: `[b7f7dfea/48'/0'/0'/2']`, 4 steps, depth 3 |
  | `foreign-formats/roundtrip-coldcard-singlesig.cmd` | `.err` | one W-DEPTH line: `[b8688df1/84'/0'/0']`, 3 steps, depth 4 |
  | `foreign-formats/roundtrip-jade-multisig.cmd` | `.err` | one W-DEPTH line: `[b7f7dfea/48'/0'/0'/2']`, 4 steps, depth 3 |

- **Pre-existing manual failures (same on the base, not blocking, waived until W4):** `42-md-repair-text.cmd`
  STDERR, `44-mk-repair-json.cmd` STDERR and STDOUT, `44-mk-repair-text.cmd` STDERR (they need unreleased md and
  mk builds; FOLLOWUPS `tk228-transcripts-sibling-pins`). After S6 only these 4 remain (R20).
- **mnemonic-gui:** no schema change. Any GUI test that pins export-wallet stderr for one of these inputs moves at
  the next toolkit pin bump (not run here).

## 9. Gate (the builder runs it once on the GREEN head; capture to a file and grep it)

`coordinator/scripts/build-gate.sh <worktree> origin/master --no-mutation` (section `[mnemonic-toolkit]`; exit 3
alone is a pass), plus the manual CI jobs (`docs/manual` markdownlint, cspell, the `mr`-line lint, and the GUI
manual anchor-parity check), and `make -C docs/manual audit` with `MNEMONIC_BIN` the GREEN build: exactly the
4 pre-existing failures (three transcripts) of section 8 remain. The new heading in 41-mnemonic.md is a user-manual heading only; the GUI manual gains
no heading.

## 10. WORDING_REVIEW proposals

mnemonic-toolkit has no `design/WORDING_REVIEW.md`; the three texts of section 2.1 and the manual and CHANGELOG
sentences of section 5 are the proposals; the texts of 2.1 are ruled (S1).

## 11. Rulings (the prior STOP list, each decided by `coordinator/agent-reports/architect-tk-export-1130.md`)

- **S1 (texts) closed by ruling S1:** the six texts of 2.1 (per-arm remedy, the real slot number `{n}`, the
  repeated-key text without the "sign for a wallet that does not match the backup" clause, the internal-key text
  without the threshold clause). Why: the draft W-ZERO parenthetical "(an omitted --slot @N.fingerprint= is rendered
  as 00000000)" is false on the `--descriptor` and `--from-import-json` arms and on a slot given
  `fingerprint=00000000`; a remedy names the exact channel; the real effect of a repeated key is that its holder
  fills two places (`sortedmulti(2,K,K,B)`: K alone signs twice). No `convert` command is printed (it exits 64
  without `--scheme`). Hex (single) keys are covered by W-ZERO and W-DUP (R16, R17).
- **S2 (`--format bip388` + repeated key) closed by ruling S2:** the refusal is KEPT (exit 2, text unchanged; G3).
  BIP-388 L193 requires pairwise distinct keys and L308 lists `sh(multi(1,@0/**,@0/**))` as invalid, so emitting it
  is a wrong result; the refusal already names its remedy; Brian's "keep exit 0" presupposes exit 0 today, which is
  not so for bip388 + repeated key (exit 2 since the 2026-11-24 FIX S3). bip388 still warns on W-ZERO and W-DEPTH
  (R14).
- **S3 (single-sig) closed by ruling S3:** covered (R10, R17).
- **S4 (what is a duplicate) closed by ruling S4 (I-1):** the same public key AND at least one derived path in common
  after expanding `<a;b>` (2.2 item 5). Neither draft option: equal suffix misses `A/<0;1>/*` + `A/<1;2>/*` (R15, a
  real repeated key BIP-388 L195/L308 call invalid), and the public key alone warns on the legitimate
  `A/<0;1>/*` + `A/<2;3>/*` (G5; BIP-388 L195 allows it).
- **S5 (`restore --format`) closed by ruling S5:** NOT in this PR; restore gets the same warnings in its own small fix
  after this PR (section 12; recon first, because restore already checks `@N=m/...` against the xpub, exit 4).
- **S6 (manual fixtures) closed by ruling S6:** neither draft option; the two rendered transcripts get a coherent
  fixture now and the nine verify-only `.err` are regenerated (section 8); the fixtures of the nine are a follow-up
  PR (section 12).
- **CHANGELOG exit code (Nit) closed by the ruling:** `[Unreleased]` L96 and L105 "exit 1" become "exit 2"
  (5.4); the draft's proposed `tk-changelog-coldcard-edge-exit-code` FOLLOWUPS line is dropped.
- **E1 (Minor):** the in-PR FOLLOWUPS close is dropped (section 4). **E2 (Nit):** case (b) of the source entry is
  stale and stays a refusal (2.2 item 8). **E3 (Minor):** the 64-versus-2 combination refusals are a FOLLOWUP
  (section 12).

Sole remaining items the builder meets that the texts above do not spell out (none changes a holder-visible
line): a hex key or an xpub with no origin is named in a W-DUP line by its own text (R16).

## 12. FOLLOWUPS (not appended in this branch: RULES forbid FOLLOWUPS appends inside a PR; each line is pushed directly after the merge)

Close line for the source entry (builder fills `GREENSHA` with the merge commit):

- [export-wallet-zero-fingerprint-path-depth-duplicate-keys] status=closed@GREENSHA grade=I kind=funds owner=none filed=2026-11-28 src=design/FIX_tk_export_1130.md :: Every export-wallet format but coldcard-edge now warns (exit 0) on a 00000000 fingerprint, an origin path whose length is not the xpub depth, and a repeated key; bip388 keeps refusing a repeated key (BIP-388 L193). Case (b) (no .path= on a depth-4 xpub) was already refused, exit 2. (2026-11-30: closed by FIX_tk_export_1130.)

New lines:

- [export-wallet-manual-fixtures-origin-depth] status=open grade=M kind=test owner=none filed=2026-11-30 src=design/FIX_tk_export_1130.md#8 :: The wallet_import fixtures read by nine verify-only manual transcripts (cross-format recipes 1/3/4/6/7/8, foreign-formats roundtrip-coldcard-multisig/-singlesig/-jade-multisig) put a depth-3 xpub under 4-step BIP-48 paths and a depth-4 xpub under m/84'/0'/0', so each prints a W-DEPTH warning; replace them with coherent keys and re-pin the Rust tests that read them (key C is in 63 files).
- [restore-format-origin-warnings] status=open grade=M kind=funds owner=none filed=2026-11-30 src=design/FIX_tk_export_1130.md#11 :: Apply the export-wallet origin warnings (W-ZERO, W-DEPTH, W-DUP, FIX_tk_export_1130 2.1) at restore --format's emit_payload sites (cmd/restore.rs:3734, :4065); recon first which cases restore's own origin checks already refuse or mark 4.
- [coldcard-edge-combination-refusal-exit-64] status=open grade=M kind=ux owner=none filed=2026-11-30 src=design/FIX_tk_export_1130.md#5.4 :: export-wallet --from-import-json and restore with --format coldcard-edge refuse before reading any input (a missing file gives the same refusal) but exit 2; exit spec rev 6 section 3 test 1 gives 64 (command line alone), as restore --format without --scheme already is. Move both to 64 with CHANGELOG, 41-mnemonic.md L1732/L2094 and the GUI manual.
