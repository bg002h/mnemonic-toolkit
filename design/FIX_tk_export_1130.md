# FIX: `export-wallet` warns on a zero fingerprint, an origin that does not fit the xpub, or a repeated key (every format but `coldcard-edge`)

Model: Claude Opus 5.5 (claude-opus-5-5), 2026-11-30. Small-fix track (RULES.md "Authors"). Branch
`fix/tk-export-1130`, base `origin/master` `3deff36b` (tk 0.107.1; it differs from `6295452d`, where every row and suite below was run, only by 18 appended FOLLOWUPS lines). This document's commit changes no production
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
  here; no binding source gives the three texts below (STOP S1).
- **`--format bip388` duplicate refusal (FIX `design/FIX_export_wallet_bip388_validity.md` §11 S3, ruled
  2026-11-24):** BIP-388 L193 requires pairwise distinct keys. This document keeps that refusal (STOP S2).

**Status: STOPs S1-S5 (section 11) are open.** Every other point is decided here. The document is written for the
recommended option of each STOP; section 11 states what changes under the other options.

## 1. Summary

Today every format but `coldcard-edge` writes a wallet at exit 0, with no word on stderr, when a key has master
fingerprint `00000000` (an omitted `--slot @N.fingerprint=`), when a key's origin path length is not its xpub
depth, or when two keys share a public key (section 6, "current" column: every RED row prints only the watch-only
note). After the fix the same calls write the same bytes at the same exit code (0) and print one `warning: ` line
per offending key (or key pair) on stderr, after the wallet is written. `--format coldcard-edge` is unchanged: it
still refuses each of these (exit 2). `--format bip388` still refuses a repeated public key (exit 2), since that
output would definitely be an invalid BIP-388 policy (S2); it warns on the other two cases.

The md#77 half needs no change in this repo (section 5.5).

## 2. Holder-visible behaviour (after the fix)

### 2.1 Texts (byte-exact stderr lines, each ending in a newline)

`{label}` is the key's origin as `[fp/path]` (`[fp]` when the origin path is empty), with ` (@N)` appended on the
`--scheme` / `--slot` arm (rule 2.2 item 6). `{unit}` is `step` when `{steps}` is 1, else `steps`.

- **W-ZERO:**
  `warning: key {label} has master fingerprint 00000000 (an omitted --slot @N.fingerprint= is rendered as 00000000); a signer that checks key origins may refuse this wallet or fail to sign. Supply each key's real master fingerprint.`
- **W-DEPTH:**
  `warning: key {label} has an origin path of {steps} {unit} but its xpub is at depth {depth}; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real path (--slot @N.path=m/...).`
- **W-DUP:** `warning: {pair} use the same public key; a signer may refuse a wallet with a repeated key or one key under two origins, or sign for a wallet that does not match the backup. Give each cosigner its own key.`
  `{pair}` is `the internal key {label_a} and the leaf key {label_b}` when the first key of the pair is a taproot
  internal key, else `the keys {label_a} and {label_b}`.

`--slot @N.fingerprint=` and `--slot @N.path=m/...` are literal text (a capital N), on both arms, as in the
`coldcard-edge` refusals they are taken from.

### 2.2 The rules

1. **Formats.** The warnings run for every `--format` value except `coldcard-edge`: `bitcoin-core`,
   `bitcoin-core-addresses`, `bip388`, `coldcard`, `coldcard-multisig`, `jade`, `sparrow`, `specter`, `electrum`,
   `green`, `bsms`, `descriptor` (12 values).
2. **Arms.** Both `export-wallet` arms: `run` (`--descriptor`, and `--scheme` with `--slot`) and
   `run_from_import_json` (`--from-import-json`). `restore --format` is not covered (S5).
3. **When.** Only after the wallet is written: after the stdout line and its watch-only note, or after the
   `--output FILE` write. A call that refuses (any exit other than 0) prints none of them. The exit code is
   unchanged (0). Stdout and the `--output` file are byte-identical to today.
4. **Which keys.** The keys of the canonical descriptor (the text the format emits from), in this order: for `tr`,
   the internal key, then every leaf's keys in leaf order; otherwise every key in descriptor order (miniscript
   `for_each_key`). Each occurrence of a key expression is one key. Only extended keys (xpub/tpub, single or
   multipath) with an origin `[...]` are checked; a bare key with no origin and a non-extended key (hex or x-only
   public key) give no warning (S3 lists the scope question for single-sig wallets).
5. **Conditions.**
   - W-ZERO: the origin fingerprint is `00000000`.
   - W-DEPTH: the number of steps in the origin path differs from the xpub's depth byte (an empty path counts as 0
     steps). A depth-0 master key written `[fp]xpub` is 0 = 0 and gives no warning. The child-number,
     depth-0 own-fingerprint and depth-1 parent-fingerprint checks of `coldcard-edge` are not part of this rule.
   - W-DUP: two keys (i < j) whose xpubs have the same 33-byte public key AND the same derivation suffix after
     the xpub (`/<0;1>/*`, `/0/*`, ...). One key under two fingerprints or two paths warns; the same xpub with two
     different suffixes (`A/<0;1>/*` and `A/<2;3>/*` in two spending paths) does not (S4).
6. **Labels.** `{label}` gets ` (@N)` only on the `run` arm with `--scheme` (no `--descriptor`): for a `tr-*`
   scheme with `--taproot-internal-key @K` the internal key is `@K` and the leaf keys are the other slots in
   ascending order; with `--taproot-internal-key nums` the internal key is not an extended key (no warning) and
   the leaf keys are `@0`, `@1`, ...; for every other scheme key j is `@j`. `--descriptor` and
   `--from-import-json` labels have no ` (@N)`.
7. **Count and order.** One line per (key, condition) and one line per offending pair. Per key in key order:
   W-ZERO, then W-DEPTH. After the last key, the W-DUP lines in (i, j) order. No line is printed twice; no
   summary line follows.
8. **Unchanged.** `--format coldcard-edge` (its refusals, texts, exit 2, and its four success warnings);
   `--format bip388`'s repeated-key refusal (exit 2) and every other refusal of every format; the watch-only note;
   the `--allow` notes; the network warnings; `restore`; `bundle`; `build-descriptor`.

### 2.3 Surfaces (every call site; grep of `emit_payload(`, `coldcard_edge_warnings`, `check_key` at `6295452d`)

| site | path:line | change |
| --- | --- | --- |
| `run` emit | `crates/mnemonic-toolkit/src/cmd/export_wallet.rs:868` | after the write block (L870-883), before the `coldcard-edge` warning block (L889): `if args.format != CliExportFormat::ColdcardEdge`, print `origin_warnings(&inputs, args.descriptor.is_none())`, each line `writeln!(stderr, ..).map_err(ToolkitError::Io)?` |
| `run_from_import_json` emit | `crates/mnemonic-toolkit/src/cmd/export_wallet.rs:1181` | after the write block (L1183-1197): print `origin_warnings(&inputs, false)` (this arm already refuses `coldcard-edge` at L923) |
| Edge predicates (unchanged texts) | `crates/mnemonic-toolkit/src/wallet_export/coldcard_edge.rs:314` (zero fp), `:320` (empty path), `:352` (length), `:222-240` (distinct) | none; the refusals keep their bytes and order |
| `restore` emit | `crates/mnemonic-toolkit/src/cmd/restore.rs:3734`, `:4065` | none (S5) |
| unit-test emit calls | `crates/mnemonic-toolkit/src/cmd/export_wallet.rs:1290-1437` | none (they call `emit_payload`, which does not print) |

## 3. Code delta (the reference patch, run by the author)

The author built a reference patch in a throwaway worktree (`/scratch/cache/tk-fix-export-1130-proto`, not
committed) and ran section 6's rows and the toolkit suite on it; the "after" column of section 6 is its output.

1. New module `crates/mnemonic-toolkit/src/wallet_export/origin_warnings.rs`, declared in
   `wallet_export/mod.rs` next to `mod coldcard_edge;` and re-exported as
   `pub(crate) use origin_warnings::origin_warnings;`. It holds
   `pub(crate) fn origin_warnings(inputs: &EmitInputs, slot_labels: bool) -> Vec<String>`: parse
   `inputs.canonical_descriptor` with `crate::parse_descriptor::parse_descriptor_lenient` (a parse error returns an
   empty list: the emitter has already parsed it); collect the keys per 2.2 item 4 (`tr.internal_key()`, then
   `tr.leaves()` / `leaf.miniscript().for_each_key`; else `Descriptor::for_each_key`); compute labels per item 6
   (`slot_labels && inputs.template.is_some()`, `inputs.taproot_internal_key`); emit per items 5 and 7.
2. The key helpers (`origin_of`, `xpub_of`, `path_str`, `origin_label`) are moved from `coldcard_edge.rs` into the
   new module as `pub(super)` and `coldcard_edge.rs` imports them, so both files read one definition. The
   suffix comparison of W-DUP uses the key's `derivation_path` + `wildcard` (`XPub`) or `derivation_paths` +
   `wildcard` (`MultiXPub`).
3. The two call sites of section 2.3.

No new `ToolkitError` variant, no new flag, no GUI schema change (no flag or value changes), no `gui-schema`
count change.

## 4. Spec delta

`design/SPEC_export_wallet_v0_8.md` gains one subsection after its refusal contract, "Origin warnings (every format
but coldcard-edge)", whose body is section 2.1 and 2.2 of this document, verbatim. The FOLLOWUPS entry
`export-wallet-zero-fingerprint-path-depth-duplicate-keys` is closed in the GREEN commit (`Status: resolved` with
this document's name and the commit), which RULES allows inside a PR.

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
  derivation suffix (one key under two origins, or a cosigner repeated as the taproot internal key). A signer that
  checks key origins may refuse such a wallet or fail to sign; supply the real fingerprint and path. The keys are
  named by their `[fingerprint/path]`, plus `(@N)` with `--scheme`. `--format coldcard-edge` refuses each of
  these instead, and `--format bip388` refuses a repeated public key."

### 5.2 `docs/manual/src/30-workflows/37-wallet-export.md`

L288-290, "without it the origin defaults to the all-zeros `[00000000/…]` placeholder (derive the master
fingerprint once with `convert`, exactly as in the four-types recipe above):" becomes "without it the origin
defaults to the all-zeros `[00000000/…]` placeholder and `export-wallet` prints a warning naming that key (derive
the master fingerprint once with `convert`, exactly as in the four-types recipe above):".

### 5.3 `docs/manual-gui/src/40-mnemonic/45-export-wallet.md`

After L285 ("The output format. Default `bitcoin-core`. Thirteen allowed values covering the major spending-wallet
ecosystems."), a new paragraph (no heading, so the anchor set is unchanged):

"Every format but `coldcard-edge` writes the wallet and exits 0 but prints a warning for each key with master
fingerprint `00000000`, each key whose origin path does not fit its xpub's depth, and each pair of keys that share a
public key; `coldcard-edge` refuses these, and `bip388` refuses a repeated key."

### 5.4 `CHANGELOG.md`

Under `## [Unreleased]`, a new first subsection:

"### `export-wallet` warns on a zero fingerprint, an origin that does not fit the xpub, or a repeated key

- **`export-wallet`** (every `--format` but `coldcard-edge`, with `--descriptor`, `--scheme` or
  `--from-import-json`): after the wallet is written, one `warning:` line on stderr per key with master
  fingerprint `00000000`, per key whose origin path length differs from its xpub depth, and per pair of keys with
  the same public key and derivation suffix. Output and exit code (0) are unchanged. `--format coldcard-edge` still
  refuses each case; `--format bip388` still refuses a repeated public key."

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
run by the author on `origin/master` `6295452d` (the "current" column) and on the reference patch (the "after"
column), stdout to a file, stderr captured whole. All rows exit 0 before and after except G2 and G3 (exit 2 both
times); stdout bytes are identical before and after on every row.

| id | command (`mnemonic export-wallet ...`) | current stderr | after stderr (WO first where shown) |
| --- | --- | --- | --- |
| R1 | `--format descriptor --scheme wsh-sortedmulti $S --slot @0.xpub=$A --slot @0.fingerprint=b8688df1 --slot "@0.path=m/48'/0'/0'/2'" --slot @1.xpub=$B --slot "@1.path=m/48'/0'/0'/2'" --slot @2.xpub=$C --slot @2.fingerprint=5436d724 --slot "@2.path=m/87'/0'/0'"` | WO | WO; W-ZERO label `[00000000/48'/0'/0'/2'] (@1)` |
| R2 | `--format bitcoin-core --descriptor "wsh(sortedmulti(2,$ka,[00000000/48'/0'/0'/2']$B/<0;1>/*,$kc))"` | WO | WO; W-ZERO `[00000000/48'/0'/0'/2']` |
| R3 | `--format bitcoin-core --from-import-json r3.json`, where `r3.json` is `import-wallet --format descriptor --blob r3.desc --json` of R2's descriptor written by `--format descriptor` | WO | WO; W-ZERO `[00000000/48'/0'/0'/2']` |
| R4 | `--format coldcard-multisig --scheme wsh-sortedmulti $S` with R1's slots but `@0.path=m/87'/0'/0'` and `@1.fingerprint=28645006` | WO | WO; W-DEPTH `[b8688df1/87'/0'/0'] (@0)`, 3 steps, depth 4 |
| R5 | `--format descriptor --descriptor "wsh(sortedmulti(2,$ka,$kb,[5436d724]$C/<0;1>/*))"` | WO | WO; W-DEPTH `[5436d724]`, 0 steps, depth 3 |
| R6 | `--format bsms --descriptor "wsh(sortedmulti(2,$ka,$kb,[5436d724/87'/0'/0'/0']$C/<0;1>/*))"` | WO | WO; W-DEPTH `[5436d724/87'/0'/0'/0']`, 4 steps, depth 3 |
| R7 | `--format bitcoin-core --descriptor "wsh(sortedmulti(2,$ka,$kb,[11111111/48'/0'/0'/2']$B/<0;1>/*))"` | WO | WO; W-DUP `the keys [28645006/48'/0'/0'/2'] and [11111111/48'/0'/0'/2']` |
| R8 | `--format jade --scheme wsh-sortedmulti $S`, slots `@0` = A (b8688df1, m/48'/0'/0'/2'), `@1` = B (28645006, m/48'/0'/0'/2'), `@2` = B (11111111, m/48'/0'/0'/2') | WO | WO; W-DUP `the keys [28645006/48'/0'/0'/2'] (@1) and [11111111/48'/0'/0'/2'] (@2)` |
| R9 | `--format descriptor --descriptor "tr($ka,sortedmulti_a(1,$ka,$kb))"` | WO | WO; W-DUP `the internal key [b8688df1/48'/0'/0'/2'] and the leaf key [b8688df1/48'/0'/0'/2']` |
| R10 | `--format sparrow --scheme bip84 --slot @0.xpub=$C --slot "@0.path=m/84'/0'/0'"` | WO | WO; W-ZERO `[00000000/84'/0'/0'] (@0)` (S3) |
| R11 | `--format descriptor --descriptor "wsh(sortedmulti(2,[b8688df1/87'/0'/0']$A/<0;1>/*,[00000000/48'/0'/0'/2']$B/<0;1>/*,[11111111/48'/0'/0'/2']$B/<0;1>/*))"` | WO | WO; then exactly three lines in this order: W-DEPTH `[b8688df1/87'/0'/0']` 3 steps depth 4; W-ZERO `[00000000/48'/0'/0'/2']`; W-DUP `the keys [00000000/48'/0'/0'/2'] and [11111111/48'/0'/0'/2']` |
| R12 | R2 with `--format descriptor --output r12.txt` | (empty) | W-ZERO `[00000000/48'/0'/0'/2']` only (no WO on the file branch); `r12.txt` is 455 bytes before and after |
| G1 | `--format descriptor --descriptor "wsh(sortedmulti(2,$ka,$kb,$kc))"` | WO | WO (guard: no warning) |
| G2 | `--format coldcard-edge --descriptor "tr($ka,sortedmulti_a(2,[00000000/48'/0'/0'/2']$B/<0;1>/*,$kc))"` | exit 2, `error: --format coldcard-edge: key [00000000/48'/0'/0'/2'] has master fingerprint 00000000 (an omitted --slot @N.fingerprint= is rendered as 00000000); supply each key's real master fingerprint` | the same (guard) |
| G3 | `--format bip388` with R7's descriptor | exit 2, `error: --format bip388 cannot express a wallet that uses one public key more than once (keys_info @1 and @2: $B): a BIP-388 wallet policy requires pairwise distinct keys; use --format descriptor or --format bitcoin-core for this wallet` | the same (guard; S2) |
| G4 | `--format descriptor --descriptor "wsh(sortedmulti(1,[3442193e]$M/<0;1>/*,$kb))"` | WO | WO (guard: depth 0, 0 steps) |
| G5 | `--format descriptor --descriptor "wsh(or_d(pk($ka),and_v(v:pk([b8688df1/48'/0'/0'/2']$A/<2;3>/*),older(1000))))"` | WO | WO (guard; S4) |

The full "after" lines are section 2.1's texts with the labels and numbers above, for example R1's:
`warning: key [00000000/48'/0'/0'/2'] (@1) has master fingerprint 00000000 (an omitted --slot @N.fingerprint= is rendered as 00000000); a signer that checks key origins may refuse this wallet or fail to sign. Supply each key's real master fingerprint.`
and R4's:
`warning: key [b8688df1/87'/0'/0'] (@0) has an origin path of 3 steps but its xpub is at depth 4; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real path (--slot @N.path=m/...).`

**Test rows the builder writes** (new file `crates/mnemonic-toolkit/tests/export_wallet_origin_warnings.rs`; each R row
asserts exit 0, stdout non-empty with no `warning:` in it, and stderr's lines equal exactly the list in the table
above (WO first on the stdout branch, then the warnings in rule 2.2 item 7's order); R12 also asserts the
`--output` file equals R2's stdout under `--format descriptor`. RED on `6295452d` because the warning lines are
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
| R13 | `origin_warn_one_step_singular` | `--format descriptor --descriptor "wsh(sortedmulti(2,$ka,[28645006/48']$B/<0;1>/*,$kc))"`: stderr is WO then exactly `warning: key [28645006/48'] has an origin path of 1 step but its xpub is at depth 4; a signer that checks key origins may refuse this wallet or fail to sign. Supply the key's real path (--slot @N.path=m/...).` (author-run on the reference patch) |
| R14 | `origin_warn_every_format_but_edge` | R1's call under each of `descriptor`, `bitcoin-core`, `bitcoin-core-addresses`, `bip388`, `coldcard`, `coldcard-multisig`, `jade`, `sparrow`, `electrum`, `bsms` (10 formats), plus `specter` with `--wallet-name w` added, plus `green` on R10's single-sig call (green refuses multisig): each exits 0 and its stderr carries the W-ZERO line exactly once (author-run on the reference patch for all 12) |
| G1-G5 | `origin_warn_guard_clean`, `origin_warn_guard_coldcard_edge_refuses`, `origin_warn_guard_bip388_dup_refuses`, `origin_warn_guard_depth0_master`, `origin_warn_guard_two_suffixes` | pass before and after |

R1-R14 are seen to fail on `6295452d` before the code lands (RED), then pass (GREEN).

## 7. Coverage (ruling sentence → rows)

| ruling text | rows |
| --- | --- |
| "formats other than coldcard-edge" | R14 (all 12), G2 |
| "a zero cosigner fingerprint" | R1, R2, R3, R10, R12 |
| "an origin length != key depth" | R4, R5, R6, R13, G4 |
| "a duplicate key" | R7, R8, R9, G3 (bip388, S2), G5 (S4) |
| "WARN ONLY (keep exit 0 ...)" | every R row asserts exit 0 and unchanged stdout |
| "one stderr warning per case" | R11 (three cases, three lines, fixed order) |
| "coldcard-edge keeps refusing" | G2 and the existing `tests/export_wallet_coldcard_edge.rs` rows |

## 8. Tests that change

Measured by the author, each suite run once to a file: `cargo nextest run --locked -p mnemonic-toolkit -j 6
--no-fail-fast` on `6295452d` and on the reference patch, and `make -C docs/manual verify-examples` with
`MNEMONIC_BIN` set to each binary (`MD_BIN`/`MS_BIN`/`MK_BIN` the installed `~/.cargo/bin` builds).

- **Rust tests: none change.** Both runs: `4899 tests run: 4899 passed, 31 skipped`. No existing test asserts the
  whole stderr of an export-wallet call that hits one of the three conditions.
- **Manual transcripts: 11 change** (new on the patch; the base run's 4 failures are pre-existing, below). Each is
  regenerated by running its `.cmd` with the GREEN binary; the only difference is the added `warning:` line(s):

  | transcript (`docs/manual/transcripts/`) | file that changes | line added |
  | --- | --- | --- |
  | `37-wallet-export-coldcard-multisig.cmd` | `.out (pair format, 2>&1)` | one W-DEPTH line: `[5436d724/48'/0'/0'/2'] (@2)`, 4 steps, depth 3 |
  | `37-wallet-export-sparrow.cmd` | `.out (pair format, 2>&1)` | one W-DEPTH line: `[5436d724/48'/0'/0'/2'] (@2)`, 4 steps, depth 3 |
  | `cross-format-recipes/recipe-1-bsms-to-bitcoin-core.cmd` | `.err` | one W-DEPTH line: `[5436d724/48'/0'/0'/1']`, 4 steps, depth 3 |
  | `cross-format-recipes/recipe-3-bsms-to-bip388.cmd` | `.err` | one W-DEPTH line: `[5436d724/48'/0'/0'/2']`, 4 steps, depth 3 |
  | `cross-format-recipes/recipe-4-sparrow-to-bsms.cmd` | `.err` | one W-DEPTH line: `[5436d724/48'/0'/0'/2']`, 4 steps, depth 3 |
  | `cross-format-recipes/recipe-6-coldcard-singlesig-to-bip388.cmd` | `.err` | one W-DEPTH line: `[b8688df1/84'/0'/0']`, 3 steps, depth 4 |
  | `cross-format-recipes/recipe-7-jade-to-bsms.cmd` | `.err` | one W-DEPTH line: `[b7f7dfea/48'/0'/0'/2']`, 4 steps, depth 3 |
  | `cross-format-recipes/recipe-8-electrum-multisig-to-bsms.cmd` | `.err` | one W-DEPTH line: `[5436d724/48'/0'/0'/2']`, 4 steps, depth 3 |
  | `foreign-formats/roundtrip-coldcard-multisig.cmd` | `.err` | one W-DEPTH line: `[b7f7dfea/48'/0'/0'/2']`, 4 steps, depth 3 |
  | `foreign-formats/roundtrip-coldcard-singlesig.cmd` | `.err` | one W-DEPTH line: `[b8688df1/84'/0'/0']`, 3 steps, depth 4 |
  | `foreign-formats/roundtrip-jade-multisig.cmd` | `.err` | one W-DEPTH line: `[b7f7dfea/48'/0'/0'/2']`, 4 steps, depth 3 |

  The builder regenerates them from the binary and checks the diff is warning lines only; it does not hand-edit.
  The manual's own example fixtures pair depth-3 xpubs with 4-step BIP-48 paths (and a depth-4 xpub with a 3-step
  BIP-84 path), so the rendered 37-wallet-export examples will show the warning (S6).
- **Pre-existing manual failures (same on `6295452d`, not blocking, waived until W4):** `42-md-repair-text.cmd`
  STDERR, `44-mk-repair-json.cmd` STDERR and STDOUT, `44-mk-repair-text.cmd` STDERR (they need unreleased md and
  mk builds; FOLLOWUPS `tk228-transcripts-sibling-pins`).
- **mnemonic-gui:** no schema change. Any GUI test that pins export-wallet stderr for one of these inputs moves at
  the next toolkit pin bump (not run here).

## 9. Gate (the builder runs it once on the GREEN head; capture to a file and grep it)

`coordinator/scripts/build-gate.sh <worktree> origin/master --no-mutation` (section `[mnemonic-toolkit]`; exit 3
alone is a pass), plus the manual CI jobs (`docs/manual` markdownlint, cspell, the `mr`-line lint, and the GUI
manual anchor-parity check), and `make -C docs/manual audit` with `MNEMONIC_BIN` the GREEN build: exactly the
three pre-existing transcript failures of section 8 remain. The new heading in 41-mnemonic.md is a user-manual heading only; the GUI manual gains
no heading.

## 10. WORDING_REVIEW proposals

mnemonic-toolkit has no `design/WORDING_REVIEW.md`; the three texts of section 2.1 and the manual and CHANGELOG
sentences of section 5 are the proposals (S1).

## 11. STOPs (open; each needs a ruling before the build)

**S1. The three warning texts (2.1).** No binding source gives them. They reuse the `coldcard-edge` refusal clauses
(`coldcard_edge.rs:315`, `:354`, `:235`) with the Edge-specific reason replaced by "a signer that checks key
origins may refuse this wallet or fail to sign", and add `step`/`steps` agreement. Options: (a) as written; (b)
other wording (every "after" cell and test row text follows it).

**S2. `--format bip388` and a repeated public key.** The ruling's words cover every format but coldcard-edge, so
read literally bip388 would warn and emit. That emits a policy BIP-388 L193 calls invalid, which the 2026-11-24
FIX (`FIX_export_wallet_bip388_validity.md` §11 S3) made a refusal, and which the expressive-output principle
keeps as a refusal ("output would definitely be wrong"; the refusal names `--format descriptor or --format
bitcoin-core`). Options: (a) keep the refusal, warn on the other two cases (this document; G3); (b) bip388 warns
and emits (G3 becomes an R row: exit 0, W-DUP; `check_bip388_distinct_keys` is removed from the export path and
also from `build-descriptor`, or kept there only; 5.1-5.4 drop "bip388 refuses a repeated key").

**S3. Single-sig wallets.** The ruling says "a zero cosigner fingerprint". Options: (a) every key of every wallet,
single-sig included (this document; R10): a single-sig file with `00000000` has the same signing problem;
(b) multisig only (`R10` becomes a guard with no warning; rule 2.2 item 4 adds "only when the descriptor has more
than one key").

**S4. Which keys are "duplicate".** Options: (a) same 33-byte public key AND same derivation suffix (this
document; G5 no warning): the same xpub under `/<0;1>/*` and `/<2;3>/*` is a legitimate miniscript pattern and
BIP-388 writes it as one key (`@0/<0;1>/*`, `@0/<2;3>/*`); (b) same public key alone, as coldcard-edge and the
bip388 refusal compare (G5 becomes an R row with one W-DUP line).

**S5. `restore --format`.** `restore` calls the same `emit_payload` (`restore.rs:3734`, `:4065`) and can emit
`00000000` for a key the md1 card records that way. The ruling names export-wallet. Options: (a) export-wallet
only (this document; a FOLLOWUP is proposed in the author report); (b) restore too (two more call sites, rows
for restore single-sig and multisig, and the manual's restore section).

**S6. The manual's example fixtures trip W-DEPTH.** Eleven transcripts (section 8) export wallets whose
fixture keys have an origin that cannot lead to the xpub (for example `[5436d724/48'/0'/0'/2']` on a depth-3
xpub whose real path is `87'/0'/0'`). Options: (a) regenerate the 11 transcripts so the rendered examples show
the new warning, and file a FOLLOWUP to replace the incoherent fixtures (this document); (b) fix the fixtures in
this PR (new paths or new xpubs, which also changes the descriptors, checksums, addresses and prose of those
examples), so no example prints the warning.

## 12. FOLLOWUPS (not appended in this branch; listed in the author report for a direct push)

See the author report `coordinator/agent-reports/fix-tk-export-1130.md`.
