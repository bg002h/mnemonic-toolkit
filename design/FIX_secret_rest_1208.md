# FIX-SECREST-1208: four toolkit secret rows (580, 514, 493, tk231)

Status: FIX document (small-fix track), awaiting the FIX review. Author: Claude Opus 5.5 (claude-opus-5-5), 2026-12-07.
Branch `fix/tk-secrest-1208`, base `origin/master` `842e7fb3` (the tree the architect measured; no commit has landed since).
Build on a new branch from `origin/master`; its first commit is this document, cherry-picked from `712dd0fa` (or its folded successor).

## 1. Inputs and scope

- Ruling (binds): coordinator `agent-reports/architect-secret-rest-1208.md` sections Q2, Q3, Q4, Q5 and "Units and order". Its exact texts, exit codes, RED rows and grades are the fix. Where this document and the ruling differ, the ruling wins and the difference is a review finding.
- Rows (coordinator `status/secret-criticals.md`): `deep-l4-inspect-ms1-stdin-echo` (:580), `rv-tk259-i2-ms1-channel-restore` (:514), `tk-swap-inode-reuse` (:493), `tk231-history-recipes` (:472, with its duplicate :477). All grade I.
- The architect's scratch fix and tests: `/scratch/cache/arch-secrest/logs/tk-scratch.patch` (applies to `842e7fb3`; `git apply --check` passes). This author split it into `/scratch/cache/fix-tk-secrest-1208/fix-only.patch` (the production hunks) and `tests-only.patch` (the test hunks and the test seam). Applying both gives exactly the architect's patch (`git apply -R --check tk-scratch.patch` passes on the result).
- One PR, one repo (mnemonic-toolkit), four units in the ruled order: U1 = 580 (Q4), U2 = 514 (Q3), U3 = 493 (Q5), U4 = tk231 (Q2). The order follows "Units and order": tk-A (580+514), then tk-B (493), then tk-D (tk231 docs).
- No new flag, type, command or exit code. The GUI schema mirror (`mnemonic-gui/src/schema/mnemonic.rs`) is unaffected. `docs/manual-gui` quotes none of the changed texts (section 6).

## 2. Each cited fact, re-checked at `origin/master` `842e7fb3`

Every line below was read at `842e7fb3`. Two architect line cites are off by a few lines; the correct lines are given.

- U1 (580). `crates/mnemonic-toolkit/src/repair.rs:424-425@842e7fb3`: `resolve_groups` reads a `-` with `let mut buf = String::new(); stdin.read_to_string(&mut buf)` (no prompt, echo untouched). `resolve_groups` is `repair.rs:322@842e7fb3`. Its callers are `cmd/inspect.rs:144@842e7fb3` and `cmd/repair.rs:874@842e7fb3`. `count_dashes` (`repair.rs:282-286@842e7fb3`) counts a `-` in `--ms1`, `--mk1` and `--md1`. Repair's own `-` reads already go through `crate::passphrase_input::read_secret_multiline`: the closure at `cmd/repair.rs:697-699@842e7fb3` serves the positional `-` (`:701-702`) and `--ms1 -` (`:716-717`). So repair's `--ms1 -` never reaches `repair.rs:425`, but `repair --mk1 -` and `--md1 -` do (`cmd/repair.rs:685-686@842e7fb3` copy `args.mk1`/`args.md1`). `read_secret_multiline` is `passphrase_input.rs:544@842e7fb3`. Its prompt is `passphrase_input.rs:532@842e7fb3`: `Enter seed input (hidden); finish with EOF on a new line.`
- U2 (514). `crates/mnemonic-toolkit/src/argv_shape.rs:727-747@842e7fb3` is `ms1_channel`. `restore` and `verify-nonce` have no arm there, so they fall to `Some(v)` at `:741-744`, which prints ``none on `mnemonic {v}`, which takes no ms1 card; `mnemonic inspect --ms1 -` and `mnemonic repair --ms1 -` read one from stdin`` (the architect's cite `:743` is inside this arm). `reads_ms1` is `:752-783@842e7fb3`, and its verb list `:771-782` omits both verbs, so the ending is always the "not taken" one (`:690-694@842e7fb3`). The `ms-shares` early return the new check follows is `:766-768@842e7fb3`.
- U3 (493). `crates/mnemonic-toolkit/src/phrase_file.rs:489@842e7fb3` is `drop(tf);`, after `ours` is read at `:484-488`. The `(dev, ino)` comparison is `:543@842e7fb3` (`if ours.is_none() || now != ours {`; the architect wrote `:542`). The refusal text is `:548@842e7fb3` (the architect wrote `:582`): `the temporary file was replaced during the write (another user can write to this directory); nothing was saved`. `Faults` is `:288-299@842e7fb3`, `write_new` is `:436`, and the existing swap test `swapped_temp_is_refused_and_name_removed` is `:657`.
- U4 (tk231). The completion grep prints 19 lines at `842e7fb3` (section 4, row U4-R1), at exactly the 12 pattern-S sites and 7 pattern-E lines the ruling lists. The out-of-scope public-vector lines are `docs/manual/src/30-workflows/32-multisig-2of3.md:74-76@842e7fb3` and `docs/ultraquickstart.md:60@842e7fb3`. The GUI's form of pattern E is `docs/manual-gui/src/10-foundations/14-secret-handling.md:323@842e7fb3`.
- Manual sites. `docs/manual/src/40-cli-reference/41-mnemonic.md:131-133@842e7fb3` holds the sentence ending ``…or a finalized PSBT``.`` (U2's insertion point, on line 133). `:206-219@842e7fb3` holds the paragraph "A seed read from stdin on a terminal is also not echoed" (U1's edit at `:208`, plus the DECIDED sentence at `:219`).
- r_tk11 (brief item). In the architect's first full run (`/scratch/cache/arch-secrest/logs/tk-full.log:1749`) `cli_argv_accept_warn::r_tk11` failed: its `--in S` file existed because the first version of r_tk16 wrote its `--output S` file into the crate directory, the test's working directory. `r_tk11` itself (`tests/cli_argv_accept_warn.rs:330-346@842e7fb3`) does not change. The test change that covers it is r_tk16 running in a tempdir (`.current_dir(d.path())` in the patch), so no test writes a file named S where `r_tk11` runs. `tk-full2.log:5230` is the final patch state: `5222 tests run: 5222 passed, 31 skipped`. This author's RED and GREEN runs include `r_tk11`, which passes in both (section 4).

## 3. Production change (what, not how)

The hunks are `fix-only.patch`. The builder transcribes them; the texts below are normative.

### 3.1 U1 (580): `inspect --ms1 -` reads hidden
Current behavior: non-UTF-8 input on inspect or repair with `--ms1 -`, `--mk1 -` or `--md1 -` reports `error: stdin read: the input is not UTF-8 text`.


- `repair.rs:424-425`: the two lines become one read through `crate::passphrase_input::read_secret_multiline(stdin)?`. The result is a `Zeroizing<String>`, and the `.lines()` chain after it is unchanged.
- Holder-visible on a terminal: `inspect --ms1 -` prints `Enter seed input (hidden); finish with EOF on a new line.` on stderr, turns echo off, reads to EOF and turns echo back on (also on Ctrl-C, by `read_secret_multiline`'s guard). Exit codes are unchanged. With a pipe or file as stdin nothing is printed and the bytes read are unchanged.
- **DECIDED D8 (scope beyond the ruling's wording; measured):** `resolve_groups` is the one `-` reader for `--ms1`, `--mk1` and `--md1` on both `inspect` and `repair`. So the change also hides `inspect --mk1 -`, `inspect --md1 -`, `repair --mk1 -` and `repair --md1 -` at a terminal, and prints the same prompt there. Reason: one read path, and repair's precedent (its positional `-`, which can carry any kind, already reads hidden with this prompt at `cmd/repair.rs:697-702@842e7fb3`). Splitting the read by kind would add code the ruling does not ask for. Measured with the fixed binary under a pty (`/scratch/cache/arch-secrest/echo_probe.py`): `inspect --mk1 -` gives `ECHO_OFF` and the prompt line, and the card is not shown (`/scratch/cache/fix-tk-secrest-1208/probe-mk1-green.txt`). `repair --md1 -` gives `ECHO_OFF`, the prompt and rc 0 (`probe-repair-md1-green.txt`; its output shows the repaired public md1). The manual gets one sentence for this (section 6, M3).

### 3.2 U2 (514): restore and verify-nonce name their ms1 channel

- `ms1_channel`: add the arm `Some("restore" | "verify-nonce") => "--from ms1=-   (stdin; or --from ms1=@env:VAR)".into(),` before the `verify-bundle` arm (so before the `Some(v)` fallback).
- `reads_ms1`: after the `ms-shares` early return, add `if matches!(verb, Some("restore" | "verify-nonce")) { return id == Some("from"); }` with the comment ``// `restore` and `verify-nonce` read an ms1 only as `--from ms1=`.``.
- Holder-visible (stderr, exit codes unchanged):
  - An ms1-shaped `--from` value on these verbs: the warning line ends `It was taken as ms1 input.`
  - An ms1-shaped value in any other argument of these verbs: the line ends `It was not taken as ms1 input; the channel below names what reads it.`
  - The channel line for both verbs, in both cases: `--from ms1=-   (stdin; or --from ms1=@env:VAR)`.
  - These verbs no longer print the text ``none on `mnemonic restore`, which takes no ms1 card; …`` or the matching `verify-nonce` text.

### 3.3 U3 (493): hold T open through the identity check

- `phrase_file.rs:489`: `drop(tf);` gets `#[cfg(not(unix))]` and, above it, the comment from the patch (cites tk-swap-inode-reuse). On unix `tf` drops when `write_new` returns, so T's inode stays allocated and its number cannot be reused before the comparison at `:543`.
- Test seam (test-only behaviour, in `tests-only.patch`): `Faults.reuse_temp: bool`, the `#[cfg(test)] thread_local! TEMP_HELD_AT_SWAP`, and the `if faults.reuse_temp { … }` block before step 2.
- **DECIDED D6 (build hygiene):** gate the `thread_local!` with `#[cfg(all(test, target_os = "linux"))]` instead of the patch's `#[cfg(test)]`. Its only readers (the fault block's measuring part and the test) are linux-only, so a macOS or Windows test build would otherwise compile an unused static. The reuse_temp field and its remove-and-recreate block are test-only on every platform. Measured on linux: `cargo clippy --locked -p mnemonic-toolkit --all-targets -- -D warnings` gives rc 0 both with the architect's patch as is (`/scratch/cache/fix-tk-secrest-1208/clippy.log`) and with this change (`clippy-d6.log`). With this change, `reused_temp_inode_cannot_pass_as_ours` and `swapped_temp_is_refused_and_name_removed` pass (`green-d6.log`). Off linux it is not measured: a `--target x86_64-pc-windows-gnu` check stops at `secp256k1-sys` (no mingw C compiler here, `clippy-win.log`). The macOS and Windows CI jobs are the check.
- Holder-visible: nothing. The refusal text (`:548`) and its exit path are unchanged. Off unix the behaviour is unchanged.

### 3.4 U4 (tk231): docs only

No code. Section 5 is the exact delta.

### 3.5 Formatting (measured)

The architect's patch fails the `fmt` job. `cargo fmt --all -- --check` gives rc 1 with diffs in `phrase_file.rs:520` and in five spots of the two test files (`/scratch/cache/fix-tk-secrest-1208/fmt.log`); on `842e7fb3` alone it gives rc 0. The builder runs `cargo fmt --all` after transcribing. The result, which only reflows lines, is `/scratch/cache/fix-tk-secrest-1208/scratch-fmt.diff`.

## 4. RED rows

The rows are the architect's, under its names, and live in `tests-only.patch`:

- `r_tk14_restore_from_ms1_is_taken`, `r_tk15_verify_nonce_from_ms1_is_taken` and `r_tk16_restore_output_value_is_not_taken`, appended to `crates/mnemonic-toolkit/tests/cli_argv_accept_warn.rs` after `:367`, with the const `FROM_MS1_LINE`.
- `inspect_ms1_on_stdin_terminal_is_read_hidden_and_echo_restored`, appended to `crates/mnemonic-toolkit/tests/cli_f687_passphrase_channels.rs` after `:2049`. Linux-only, it uses the file's `run_on_a_terminal` (`:983`) and `signet_ms1_card` (`:1992`, signet).
- `phrase_file::tests::reused_temp_inode_cannot_pass_as_ours`, a linux-only unit test in `crates/mnemonic-toolkit/src/phrase_file.rs` `mod tests`.

Two existing tests run as controls: `r_tk11` and `phrase_file::tests::swapped_temp_is_refused_and_name_removed`.

Environment for every cargo row: `C/briefs/cargo-env-standard-1124.md` (wrapped with `build-at-const-path`; `CARGO_BUILD_JOBS=6`, `CARGO_PROFILE_{DEV,TEST}_DEBUG=line-tables-only`, `TMPDIR=/scratch/cache/tmp/fix-tk-secrest-1208`, `. ~/bin/jobserver-env`, `env -u DISPLAY -u WAYLAND_DISPLAY`). `cargo --version`: `cargo 1.85.0 (d73d2caf9 2024-12-31)` (pin 1.85.0).

Command (worktree root), run once RED and once GREEN, each captured to a file:

`build-at-const-path cargo nextest run --locked -p mnemonic-toolkit --build-jobs 6 -j 6 --no-fail-fast -E 'test(r_tk14_restore_from_ms1_is_taken) | test(r_tk15_verify_nonce_from_ms1_is_taken) | test(r_tk16_restore_output_value_is_not_taken) | test(inspect_ms1_on_stdin_terminal_is_read_hidden_and_echo_restored) | test(reused_temp_inode_cannot_pass_as_ours) | test(swapped_temp_is_refused_and_name_removed) | test(r_tk11)'`

### 4.1 RED (`842e7fb3` + `tests-only.patch`; log `/scratch/cache/fix-tk-secrest-1208/red.log`, rc 100)

```text
        PASS [   0.005s] (1/7) mnemonic-toolkit phrase_file::tests::swapped_temp_is_refused_and_name_removed
        FAIL [   0.007s] (2/7) mnemonic-toolkit phrase_file::tests::reused_temp_inode_cannot_pass_as_ours
        PASS [   0.007s] (3/7) mnemonic-toolkit::all cli_argv_accept_warn::r_tk11
        FAIL [   0.008s] (4/7) mnemonic-toolkit::all cli_argv_accept_warn::r_tk15_verify_nonce_from_ms1_is_taken
        FAIL [   0.009s] (5/7) mnemonic-toolkit::all cli_argv_accept_warn::r_tk14_restore_from_ms1_is_taken
        FAIL [   0.011s] (6/7) mnemonic-toolkit::all cli_argv_accept_warn::r_tk16_restore_output_value_is_not_taken
        FAIL [  20.011s] (7/7) mnemonic-toolkit::all cli_f687_passphrase_channels::inspect_ms1_on_stdin_terminal_is_read_hidden_and_echo_restored
     Summary [  20.020s] 7 tests run: 2 passed, 5 failed, 5246 skipped
```

Each RED fails for the stated reason (`red.log` lines):

| Row | Unit | Failure on `842e7fb3` (pasted) |
|---|---|---|
| `inspect_ms1_on_stdin_terminal_is_read_hidden_and_echo_restored` | U1 | `the prompt "Enter seed input (hidden)" never appeared on stderr (child killed)` (:280) |
| `r_tk14_restore_from_ms1_is_taken` | U2 | `… It was not taken as ms1 input; the channel below names what reads it.` and the channel ``none on `mnemonic restore`, which takes no ms1 card; …`` (:216, :218) |
| `r_tk15_verify_nonce_from_ms1_is_taken` | U2 | the same ending, and ``none on `mnemonic verify-nonce`, which takes no ms1 card; …`` (:185, :187) |
| `r_tk16_restore_output_value_is_not_taken` | U2 | the ending is already right ("not taken"); it fails on the channel line ``none on `mnemonic restore` …`` (:248, :250) |
| `reused_temp_inode_cannot_pass_as_ours` | U3 | `T's inode was not held open when T was replaced, so its number was free for reuse`, `left: Some(false)`, `right: Some(true)` (:163-165) |

### 4.2 GREEN (`842e7fb3` + `tests-only.patch` + `fix-only.patch` = the architect's patch; log `/scratch/cache/fix-tk-secrest-1208/green.log`, rc 0)

```text
        PASS [   0.006s] (1/7) mnemonic-toolkit phrase_file::tests::reused_temp_inode_cannot_pass_as_ours
        PASS [   0.006s] (2/7) mnemonic-toolkit phrase_file::tests::swapped_temp_is_refused_and_name_removed
        PASS [   0.008s] (3/7) mnemonic-toolkit::all cli_argv_accept_warn::r_tk11
        PASS [   0.008s] (4/7) mnemonic-toolkit::all cli_argv_accept_warn::r_tk15_verify_nonce_from_ms1_is_taken
        PASS [   0.009s] (5/7) mnemonic-toolkit::all cli_argv_accept_warn::r_tk14_restore_from_ms1_is_taken
        PASS [   0.009s] (6/7) mnemonic-toolkit::all cli_argv_accept_warn::r_tk16_restore_output_value_is_not_taken
        PASS [   0.012s] (7/7) mnemonic-toolkit::all cli_f687_passphrase_channels::inspect_ms1_on_stdin_terminal_is_read_hidden_and_echo_restored
     Summary [   0.021s] 7 tests run: 7 passed, 5246 skipped
```

Plant (architect, `/scratch/cache/arch-secrest/logs/tk-plant16.log`): making `reads_ms1` `return true` for these verbs fails r_tk16 with `It was taken as ms1 input.` So r_tk16 pins the "only `--from`" half of U2. Not re-run here.

### 4.3 U4 rows (docs; RED and GREEN run by this author)

- U4-R1, the completion check. It is a RED row on the docs. Command (worktree root): `git grep -n -E "printf '%s' '<|export [A-Z0-9_]+='<" -- docs`
  - Expected GREEN: no output, exit 1.
  - RED at `842e7fb3`: exit 0, 19 lines (`/scratch/cache/fix-tk-secrest-1208/q2-red.txt`):

```text
docs/manual/src/30-workflows/32-multisig-2of3.md:117:export MS1_0='<ms1-cosigner-0>'
docs/manual/src/30-workflows/32-multisig-2of3.md:118:export MS1_1='<ms1-cosigner-1>'
docs/manual/src/30-workflows/32-multisig-2of3.md:119:export MS1_2='<ms1-cosigner-2>'
docs/manual/src/30-workflows/32-multisig-2of3.md:198:   printf '%s' '<their phrase>' \
docs/manual/src/30-workflows/32-multisig-2of3.md:235:   printf '%s' '<their phrase>' \
docs/manual/src/30-workflows/35-recovery-paths.md:103:printf '%s' '<your phrase>' \
docs/manual/src/30-workflows/35-recovery-paths.md:116:printf '%s' '<your phrase>' \
docs/manual/src/30-workflows/36-migration.md:56:printf '%s' '<your phrase>' \
docs/manual/src/30-workflows/36-migration.md:73:printf '%s' '<your phrase>' \
docs/manual/src/30-workflows/36-migration.md:94:printf '%s' '<your phrase>' \
docs/manual/src/30-workflows/36-migration.md:142:   printf '%s' '<their phrase>' | mnemonic convert --from phrase=- --to ms1
docs/manual/src/50-comparing/56-bip39-vs-bip38-pass.md:37:export BIP39_PASS='<BIP-39 passphrase>'
docs/manual/src/50-comparing/56-bip39-vs-bip38-pass.md:38:export BIP38_PASS='<BIP-38 passphrase>'
docs/manual/src/50-comparing/56-bip39-vs-bip38-pass.md:39:printf '%s' '<your phrase>' \
docs/manual/src/50-comparing/56-bip39-vs-bip38-pass.md:80:export WIF='<WIF private key>'
docs/quickstart/src/40-watch-only/42-multisig-watch-only.md:54:printf '%s' '<this cosigner phrase>' \
docs/quickstart/src/40-watch-only/42-multisig-watch-only.md:109:printf '%s' '<cosigner N phrase>' \
docs/ultraquickstart.md:59:export MS1='<ms1-string>'
docs/ultraquickstart.md:92:printf '%s' '<ms1-string>' | mnemonic convert --from ms1=- --to phrase
```

  - GREEN with section 5's delta applied as a scratch change: no output, `grep-rc=1`. The scratch change was then removed.
- The recipes' behaviour comes from the architect's pty runs (`q2-probe.log`, `fish-probe3.log`, `pp-probe.log`): the `read` forms in bash, zsh and fish, the three `=-` readers' prompt, and `--passphrase-stdin`'s `Enter passphrase: ` prompt. This author did not re-run them, so they are evidence by citation.

## 5. Spec and manual delta (exact old and new)

The toolkit has no separate spec for these texts. The holder-visible texts are the stderr lines in 3.1 and 3.2, and the manual. The block below is the complete docs delta, as `git diff` of the scratch edit at `842e7fb3`: every `-` line is the exact old text and every `+` line the exact new text. The builder may apply it directly: copy the block's body into a file and `git apply` it, then re-run U4-R1. It covers U4's 12 S sites and 7 E lines, U2's sentence (41-mnemonic.md hunk `@@ -130`), U1's ruled replacement (`@@ -205`) and U1's DECIDED sentence (`@@ -216`).

Transcription choices beyond the ruling's words (all DECIDED):

- **DECIDED D1 (pattern S, list items):** in a numbered list item (32-multisig-2of3.md steps 1 and 3; 36-migration.md step 3), the S sentence goes inside the item, as its own paragraph right after the closing fence, at the item's 3-space indent. Reason: the ruling says "after the code block (or list item)", and the sentence belongs to that step.
- **DECIDED D2 (pattern S re-indent):** after the `| ` is deleted, every line from `mnemonic` to the end of the command moves two columns left. So `  | mnemonic convert \` becomes `mnemonic convert \` and `      --from phrase=- \` becomes `    --from phrase=- \`; in list items, 3 and 7 spaces. Reason: the ruling's "re-indent the continuation lines two spaces left", applied to the line the `| ` left behind as well.
- **DECIDED D3 (pattern E sentence placement):** the E sentence goes once, right after the closing fence of a block that has `read` lines. If a block has both (56-bip39-vs-bip38-pass.md:36-46), the E sentence comes first and the S sentence second, matching the order things are typed. Reason: the ruling fixes the text and "once per block" but not the place; S is placed after the block, so E is too.
- **DECIDED D4 (noun):** `phrase` at every S site except ultraquickstart.md:92, which reads `ms1 string` (its reader is `--from ms1=-`). Reason: the ruling's "as the site reads".
- **DECIDED D5 (56:86-87):** the ruled text is appended inside the existing parenthesis, before its `)`, after a space.
- Kept as ruled: at ultraquickstart.md:91-95 the block has three commands, and the S sentence says "The command". Only the first command reads stdin.

````diff
diff --git i/docs/manual/src/30-workflows/32-multisig-2of3.md w/docs/manual/src/30-workflows/32-multisig-2of3.md
index b3415290..e4dfa14e 100644
--- i/docs/manual/src/30-workflows/32-multisig-2of3.md
+++ w/docs/manual/src/30-workflows/32-multisig-2of3.md
@@ -114,9 +114,9 @@ The three ms1 cards are secret too, so they also come from the
 environment (`--ms1 @env:VAR`, once per card):
 
 ```sh
-export MS1_0='<ms1-cosigner-0>'
-export MS1_1='<ms1-cosigner-1>'
-export MS1_2='<ms1-cosigner-2>'
+IFS= read -rs MS1_0; export MS1_0
+IFS= read -rs MS1_1; export MS1_1
+IFS= read -rs MS1_2; export MS1_2
 
 mnemonic verify-bundle \
   --network mainnet \
@@ -135,6 +135,8 @@ mnemonic verify-bundle \
   --md1 <md1-line-4> --md1 <md1-line-5> --md1 <md1-line-6>
 ```
 
+Each `read` waits for one value: type it and press Enter. Nothing is shown or kept in your shell history. In fish, type `read -s -x --delimiter \n VAR` in place of each `IFS= read` line (same VAR).
+
 Pass one `--md1` per line of the md1 card; this policy's md1 has six.
 
 The order of `--mk1` repetitions is a BIP-67 sorted set; the toolkit
@@ -195,15 +197,16 @@ their own air-gapped device:
 1. **On each cosigner's machine**, run:
 
    ```sh
-   printf '%s' '<their phrase>' \
-     | mnemonic convert \
-         --from phrase=- \
-         --to xpub \
-         --to fingerprint \
-         --scheme wsh-sortedmulti \
-         --account 0
+   mnemonic convert \
+       --from phrase=- \
+       --to xpub \
+       --to fingerprint \
+       --scheme wsh-sortedmulti \
+       --account 0
    ```
 
+   The command asks for the phrase (`Enter seed input (hidden); finish with EOF on a new line.`): type it, press Enter, then Ctrl-D. What you type is not shown and does not enter your shell history.
+
    Output is the cosigner's xpub at the multisig derivation path and
    their master fingerprint. The phrase is read from stdin
    (`--from phrase=-`); a phrase on the command line is refused.
@@ -232,10 +235,11 @@ their own air-gapped device:
 3. **On each cosigner's machine**, separately, run:
 
    ```sh
-   printf '%s' '<their phrase>' \
-     | mnemonic convert --from phrase=- --to ms1
+   mnemonic convert --from phrase=- --to ms1
    ```
 
+   The command asks for the phrase (`Enter seed input (hidden); finish with EOF on a new line.`): type it, press Enter, then Ctrl-D. What you type is not shown and does not enter your shell history.
+
    Output is just their personal ms1 string. Each cosigner engraves
    their own red plate without the coordinator ever seeing the seed.
 
diff --git i/docs/manual/src/30-workflows/35-recovery-paths.md w/docs/manual/src/30-workflows/35-recovery-paths.md
index 3293a549..d66c3003 100644
--- i/docs/manual/src/30-workflows/35-recovery-paths.md
+++ w/docs/manual/src/30-workflows/35-recovery-paths.md
@@ -100,12 +100,13 @@ for the full reference.
 stdin; a phrase on the command line is refused):
 
 ```sh
-printf '%s' '<your phrase>' \
-  | mnemonic convert \
-      --from phrase=- \
-      --to ms1
+mnemonic convert \
+    --from phrase=- \
+    --to ms1
 ```
 
+The command asks for the phrase (`Enter seed input (hidden); finish with EOF on a new line.`): type it, press Enter, then Ctrl-D. What you type is not shown and does not enter your shell history.
+
 Re-stamp.
 
 **Lost mk1 or md1**: re-run the bundle from the seed. `convert --to mk1`
@@ -113,13 +114,14 @@ cannot do this (an mk1 binds its xpub to the wallet policy, so only
 `bundle` emits one):
 
 ```sh
-printf '%s' '<your phrase>' \
-  | mnemonic bundle \
-      --network mainnet \
-      --scheme bip84 \
-      --slot @0.phrase=-
+mnemonic bundle \
+    --network mainnet \
+    --scheme bip84 \
+    --slot @0.phrase=-
 ```
 
+The command asks for the phrase (`Enter seed input (hidden); finish with EOF on a new line.`): type it, press Enter, then Ctrl-D. What you type is not shown and does not enter your shell history.
+
 The `mk1` and `md1` emitted should match the originals (cross-check
 with `verify-bundle` before discarding the originals); re-stamp the
 lost card. To keep the seed off the bundling host, run the watch-only
diff --git i/docs/manual/src/30-workflows/36-migration.md w/docs/manual/src/30-workflows/36-migration.md
index 5fb28c1b..ee917e7d 100644
--- i/docs/manual/src/30-workflows/36-migration.md
+++ w/docs/manual/src/30-workflows/36-migration.md
@@ -53,13 +53,14 @@ If your wallet exports a BIP-388 wallet policy or a descriptor
 string directly, prefer that:
 
 ```sh
-printf '%s' '<your phrase>' \
-  | mnemonic bundle \
-      --network mainnet \
-      --descriptor 'wpkh([73c5da0a/84h/0h/0h]xpub.../<0;1>/*)' \
-      --slot @0.phrase=-
+mnemonic bundle \
+    --network mainnet \
+    --descriptor 'wpkh([73c5da0a/84h/0h/0h]xpub.../<0;1>/*)' \
+    --slot @0.phrase=-
 ```
 
+The command asks for the phrase (`Enter seed input (hidden); finish with EOF on a new line.`): type it, press Enter, then Ctrl-D. What you type is not shown and does not enter your shell history.
+
 The toolkit accepts any BIP-388-conformant descriptor. Every command in
 this chapter reads the phrase from stdin (`=-`): a phrase typed on the
 command line is refused (exit 8). See
@@ -70,15 +71,16 @@ command line is refused (exit 8). See
 Once the template is known:
 
 ```sh
-printf '%s' '<your phrase>' \
-  | mnemonic bundle \
-      --network mainnet \
-      --scheme <template> \
-      --account <account-index> \
-      --slot @0.phrase=- \
-      --self-check
+mnemonic bundle \
+    --network mainnet \
+    --scheme <template> \
+    --account <account-index> \
+    --slot @0.phrase=- \
+    --self-check
 ```
 
+The command asks for the phrase (`Enter seed input (hidden); finish with EOF on a new line.`): type it, press Enter, then Ctrl-D. What you type is not shown and does not enter your shell history.
+
 The default `--account 0` matches most wallets. Hardware wallets
 sometimes use `--account 1` and up; check your device's documentation.
 
@@ -89,18 +91,20 @@ the *same* xpub your wallet currently uses? Mismatch means the
 template / account / network is wrong, and a wallet built from the
 bundle would diverge from your existing wallet — fund-loss risk.
 
-```sh
-# Extract the xpub the bundle would emit
-printf '%s' '<your phrase>' \
-  | mnemonic convert \
-      --from phrase=- \
-      --to xpub \
-      --scheme <template> \
-      --account <account-index>
+Extract the xpub the bundle would emit:
 
-# Compare against your wallet's "Show xpub" dialog
+```sh
+mnemonic convert \
+    --from phrase=- \
+    --to xpub \
+    --scheme <template> \
+    --account <account-index>
 ```
 
+The command asks for the phrase (`Enter seed input (hidden); finish with EOF on a new line.`): type it, press Enter, then Ctrl-D. What you type is not shown and does not enter your shell history.
+
+Compare it against your wallet's "Show xpub" dialog.
+
 If they agree, you've matched the wallet. If they don't, iterate on
 template/account until they do — *do not stamp a bundle whose xpub
 doesn't match the wallet you intended to back up*.
@@ -139,9 +143,11 @@ devices:
    own seed on their own air-gapped device:
 
    ```sh
-   printf '%s' '<their phrase>' | mnemonic convert --from phrase=- --to ms1
+   mnemonic convert --from phrase=- --to ms1
    ```
 
+   The command asks for the phrase (`Enter seed input (hidden); finish with EOF on a new line.`): type it, press Enter, then Ctrl-D. What you type is not shown and does not enter your shell history.
+
 4. Verify the resulting bundle's xpub set matches the existing
    wallet's xpub set.
 
diff --git i/docs/manual/src/40-cli-reference/41-mnemonic.md w/docs/manual/src/40-cli-reference/41-mnemonic.md
index 75ed51b4..e6dfe69e 100644
--- i/docs/manual/src/40-cli-reference/41-mnemonic.md
+++ w/docs/manual/src/40-cli-reference/41-mnemonic.md
@@ -130,7 +130,7 @@ position and the length, never the value, and a call prints the channel
 lines (sorted, one per kind) and **one** purge block. Where no channel
 reads the value it says so: ``none on `mnemonic <verb>`; `mt encode --in
 FILE` (or `mt encode < FILE`) reads a signed raw transaction or a finalized
-PSBT``. If the flag-keyed guard then refuses the same call (`8`, for a
+PSBT``. On `restore` and `verify-nonce` an ms1 card is read only as the `--from ms1=` value: there the line ends `It was taken as ms1 input.`; in any other argument of those verbs it ends `It was not taken as ms1 input; ...`. Both name the channel `--from ms1=-   (stdin; or --from ms1=@env:VAR)`. If the flag-keyed guard then refuses the same call (`8`, for a
 phrase or passphrase on argv), its refusal follows the channel lines and
 carries the call's one purge block.
 
@@ -205,7 +205,7 @@ command consumes is read.
 
 **A seed read from stdin on a terminal is also not echoed.** Every verb that
 takes a seed or other secret as `--from <node>=-` (or `--slot @N.<key>=-`,
-`--share phrase=-`, `--secret-stdin`, `--ms1-stdin`, `--phrase-stdin`) —
+`--share phrase=-`, `--secret-stdin`, `--ms1-stdin`, `--phrase-stdin`, or `--ms1 -` on `inspect` and `repair`) —
 `restore`, `convert`, `addresses`, `derive-child`, `final-word`, `ms-shares`,
 `seed-xor`, `seedqr`, `slip39`, `nostr`, `silent-payment`, `verify-nonce`,
 `xpub-search`, and the `--slot` readers — prints
@@ -216,7 +216,8 @@ the command exits, as at a passphrase prompt. If the terminal's echo cannot
 be switched off, the command does not refuse: the prompt reads
 `Enter seed input (input will be visible); finish with EOF on a new line.`
 and it goes on, so use a private terminal then. With stdin a pipe or file
-nothing is printed and the input is read to EOF as before.
+nothing is printed and the input is read to EOF as before. On `inspect` and
+`repair`, `--mk1 -` and `--md1 -` are read with the same hidden prompt.
 
 ### `--allow-argv-secret`
 
diff --git i/docs/manual/src/50-comparing/56-bip39-vs-bip38-pass.md w/docs/manual/src/50-comparing/56-bip39-vs-bip38-pass.md
index 98a41599..11f9bbd3 100644
--- i/docs/manual/src/50-comparing/56-bip39-vs-bip38-pass.md
+++ w/docs/manual/src/50-comparing/56-bip39-vs-bip38-pass.md
@@ -34,17 +34,20 @@ ambiguous.
 v0.8 split the two:
 
 ```sh
-export BIP39_PASS='<BIP-39 passphrase>'
-export BIP38_PASS='<BIP-38 passphrase>'
-printf '%s' '<your phrase>' \
-  | mnemonic convert \
-      --from phrase=- \
-      --to bip38 \
-      --path "m/84'/0'/0'/0/0" \
-      --passphrase @env:BIP39_PASS \
-      --bip38-passphrase @env:BIP38_PASS
+IFS= read -rs BIP39_PASS; export BIP39_PASS
+IFS= read -rs BIP38_PASS; export BIP38_PASS
+mnemonic convert \
+    --from phrase=- \
+    --to bip38 \
+    --path "m/84'/0'/0'/0/0" \
+    --passphrase @env:BIP39_PASS \
+    --bip38-passphrase @env:BIP38_PASS
 ```
 
+Each `read` waits for one value: type it and press Enter. Nothing is shown or kept in your shell history. In fish, type `read -s -x --delimiter \n VAR` in place of each `IFS= read` line (same VAR).
+
+The command asks for the phrase (`Enter seed input (hidden); finish with EOF on a new line.`): type it, press Enter, then Ctrl-D. What you type is not shown and does not enter your shell history.
+
 (The phrase comes on stdin and both passphrases from the environment:
 `mnemonic` refuses a phrase or passphrase typed on the command line,
 exit 8. See [Secret material on argv is REFUSED](#argv-refusal).)
@@ -77,15 +80,17 @@ at NULL). So passing a NULL-byte passphrase via `--passphrase` or
 v0.8 added `--passphrase-stdin` to close this gap:
 
 ```sh
-export WIF='<WIF private key>'
+IFS= read -rs WIF; export WIF
 printf '\x00secret' | mnemonic convert \
   --from wif=@env:WIF \
   --to bip38 \
   --passphrase-stdin
 ```
 
+Each `read` waits for one value: type it and press Enter. Nothing is shown or kept in your shell history. In fish, type `read -s -x --delimiter \n VAR` in place of each `IFS= read` line (same VAR).
+
 (stdin carries the passphrase here, so the WIF comes from the
-environment with `@env:`.)
+environment with `@env:`. `\x00secret` is a demonstration value. For your own passphrase leave out `printf '\x00secret' |`: the command asks `Enter passphrase:` and does not show what you type.)
 
 The flag tells the binary to read `--passphrase`'s value from stdin
 (raw, no newline-stripping, no UTF-8 normalisation), preserving
diff --git i/docs/quickstart/src/40-watch-only/42-multisig-watch-only.md w/docs/quickstart/src/40-watch-only/42-multisig-watch-only.md
index 77054e24..e0866aeb 100644
--- i/docs/quickstart/src/40-watch-only/42-multisig-watch-only.md
+++ w/docs/quickstart/src/40-watch-only/42-multisig-watch-only.md
@@ -51,14 +51,15 @@ On each cosigner's air-gapped machine, derive the xpub from that
 cosigner's own seed:
 
 ```sh
-printf '%s' '<this cosigner phrase>' \
-  | mnemonic convert \
-      --from phrase=- \
-      --to xpub --to fingerprint \
-      --scheme wsh-sortedmulti \
-      --network mainnet
+mnemonic convert \
+    --from phrase=- \
+    --to xpub --to fingerprint \
+    --scheme wsh-sortedmulti \
+    --network mainnet
 ```
 
+The command asks for the phrase (`Enter seed input (hidden); finish with EOF on a new line.`): type it, press Enter, then Ctrl-D. What you type is not shown and does not enter your shell history.
+
 The phrase is read from stdin (`--from phrase=-`); `mnemonic` refuses a
 phrase typed on the command line (exit 8).
 
@@ -105,11 +106,11 @@ sign, each cosigner derives their *own* ms1 on their own air-gapped
 machine:
 
 ```sh
-# On cosigner N's air-gapped machine (phrase on stdin)
-printf '%s' '<cosigner N phrase>' \
-  | mnemonic convert --from phrase=- --to ms1
+mnemonic convert --from phrase=- --to ms1
 ```
 
+The command asks for the phrase (`Enter seed input (hidden); finish with EOF on a new line.`): type it, press Enter, then Ctrl-D. What you type is not shown and does not enter your shell history.
+
 Each cosigner stamps their own ms1 plate alongside copies of the
 3 mk1 plates and the shared md1 plate. The result is identical to
 the [chapter 33](../30-multisig/33-stamp-and-recover.md) per-cosigner
diff --git i/docs/ultraquickstart.md w/docs/ultraquickstart.md
index 31dfee8a..e150e167 100644
--- i/docs/ultraquickstart.md
+++ w/docs/ultraquickstart.md
@@ -56,7 +56,7 @@ engraving guide. Each card has its own BCH error-correcting checksum.
 ## Verify (before stamping)
 
 ```sh
-export MS1='<ms1-string>'
+IFS= read -rs MS1; export MS1
 printf '%s' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' \
   | mnemonic verify-bundle \
   --network mainnet --scheme bip84 \
@@ -66,6 +66,8 @@ printf '%s' 'abandon abandon abandon abandon abandon abandon abandon abandon aba
   --md1 <md1-line-1> --md1 <md1-line-2> --md1 <md1-line-3>
 ```
 
+Each `read` waits for one value: type it and press Enter. Nothing is shown or kept in your shell history. In fish, type `read -s -x --delimiter \n VAR` in place of each `IFS= read` line (same VAR).
+
 The phrase comes on stdin and the `ms1` card from the `MS1` environment
 variable (`@env:MS1`). `result: ok` → safe to stamp. A `*_decode: error at position N` line names
 the single character whose checksum disagrees — re-stamp character `N` of
@@ -89,11 +91,13 @@ derive the wallet alone.
 Read the cards off steel and reverse:
 
 ```sh
-printf '%s' '<ms1-string>' | mnemonic convert --from ms1=- --to phrase
+mnemonic convert --from ms1=- --to phrase
 mnemonic convert --from "mk1=<mk1-line-1> <mk1-line-2>" --to xpub --to fingerprint --to path
 md decode <md1-line-1> <md1-line-2> <md1-line-3>
 ```
 
+The command asks for the ms1 string (`Enter seed input (hidden); finish with EOF on a new line.`): type it, press Enter, then Ctrl-D. What you type is not shown and does not enter your shell history.
+
 `mnemonic convert` recovers the seed phrase from `ms1` (read from stdin:
 `--from ms1=-`), the xpub + origin from `mk1` (both strings in one quoted
 value). `md decode` takes the three `md1` strings positionally and
````

## 6. Lockstep files

- M1 (U2): `docs/manual/src/40-cli-reference/41-mnemonic.md:133`, the ruled sentence. It is in section 5's block.
- M2 (U1): `41-mnemonic.md:208`, the ruled replacement. It is in section 5's block.
- M3 (U1, DECIDED D8, see 3.1): `41-mnemonic.md:218-219`. The paragraph's last sentence `nothing is printed and the input is read to EOF as before.` gains ``On `inspect` and `repair`, `--mk1 -` and `--md1 -` are read with the same hidden prompt.`` Reason: the manual must not leave a new terminal prompt unexplained, and the M2 replacement names only `--ms1 -`.
- U4 sites: in section 5's block.
- Other reference pages checked: the `inspect` and `repair` flag tables (`41-mnemonic.md:4368-4370`, `:5014@842e7fb3`) say "use `-` to read … from stdin" and stay true; no change. The `restore` and `verify-nonce` sections hold no text about an ms1 on argv (`git grep -n -E 'none on .mnemonic (restore|verify-nonce)|which takes no ms1' -- docs` prints nothing at `842e7fb3`).
- `docs/manual-gui`: no change. `git grep` for `Enter seed input`, `--ms1-stdin\`, \`--phrase-stdin\``, `ms1 -   (stdin)`, `which takes no ms1`, `or a finalized` and the U4 patterns finds nothing in `docs/manual-gui/src` (run at `842e7fb3`). The GUI already ships pattern E (`14-secret-handling.md:323`). Its transcripts that carry `It was taken as ms1 input.` (`43-verify-bundle-singlesig.err`, `62-ms-inspect.err`, `64-ms-decode.err`, `65-ms-verify-*.err`) are `verify-bundle` and `ms` runs, and U2 does not touch them.
- GUI schema mirror: no flag change, none.
- CHANGELOG (DECIDED D7, the repo's `[Unreleased]` bullet precedent, e.g. `3aac0e46`): one bullet under `## [Unreleased]`:
  `- **Secret channels and the seed-file write (secret rows).** \`inspect --ms1 -\` (and \`--mk1 -\`/\`--md1 -\` on \`inspect\` and \`repair\`) is read hidden at a terminal with the seed-input prompt; on \`restore\` and \`verify-nonce\` an ms1 card typed as the \`--from\` value is reported as taken and the warning names \`--from ms1=-\` (or \`--from ms1=@env:VAR\`); a seed file's temporary file stays open through the replaced-file check, so a reused inode number cannot pass it; the manual's recipes no longer put a phrase, ms1 string or passphrase in shell history.`

## 7. Tests that change

- Added (the architect's, under its names; bodies verbatim from `tests-only.patch`, then `cargo fmt`):
  - `crates/mnemonic-toolkit/tests/cli_argv_accept_warn.rs`: const `FROM_MS1_LINE`, `r_tk14_restore_from_ms1_is_taken`, `r_tk15_verify_nonce_from_ms1_is_taken`, `r_tk16_restore_output_value_is_not_taken` (after `:367`).
  - `crates/mnemonic-toolkit/tests/cli_f687_passphrase_channels.rs`: `inspect_ms1_on_stdin_terminal_is_read_hidden_and_echo_restored` (after `:2049`).
  - `crates/mnemonic-toolkit/src/phrase_file.rs` `mod tests`: `reused_temp_inode_cannot_pass_as_ours` (after `swapped_temp_is_refused_and_name_removed`, `:657`).
- Test seam added to `phrase_file.rs` (test-only behaviour): `Faults.reuse_temp`, `TEMP_HELD_AT_SWAP` (gated per D6), and the `reuse_temp` block.
- Existing tests that change: none. The architect's full run with the patch (`tk-full2.log:5230`) is `5222 tests run: 5222 passed, 31 skipped`.
- r_tk11 (`cli_argv_accept_warn.rs:330-346`) does not change. What covers it is r_tk16's `.current_dir(tempdir)` (section 2), so r_tk16 creates its `--output` file, named S, in a tempdir and never in the crate directory where r_tk11 expects `--in S` to be absent. Without that line the full suite fails r_tk11 (`tk-full.log:1749`, exit 2 instead of 32). The review checks that r_tk16 keeps `.current_dir(d.path())`.

## 8. Build order and steps (one PR, one branch from `origin/master`)

Each unit is RED commit then GREEN commit. The RED commit is the unit's tests, run with section 4's command and seen to fail as listed. The GREEN commit is the fix, the unit's manual and the rows passing. Units are file-disjoint in code. In the manual, U1 and U2 touch `41-mnemonic.md` at different paragraphs (`:133`, `:208`, `:219`), so their hunks do not conflict.

1. U1 (580): RED `inspect_ms1_on_stdin_terminal_is_read_hidden_and_echo_restored`. GREEN 3.1 plus M2 and M3.
2. U2 (514): RED r_tk14, r_tk15, r_tk16. GREEN 3.2 plus M1.
3. U3 (493): RED the seam and `reused_temp_inode_cannot_pass_as_ours` (with `#[cfg(not(unix))]` absent). GREEN 3.3.
4. U4 (tk231): RED U4-R1 run on the docs (19 lines). GREEN section 5's U4 hunks, then U4-R1 prints nothing. The CHANGELOG bullet (section 6) goes in the U4 GREEN commit.
5. `cargo fmt --all` before each GREEN commit (3.5).

## 9. Gate (full toolkit CI on the final head; the builder runs it)

The changed paths are `crates/mnemonic-toolkit/src/{repair,argv_shape,phrase_file}.rs`, two test files, `docs/manual`, `docs/quickstart`, `docs/ultraquickstart.md` and `CHANGELOG.md`. The jobs: `rust.yml` (fmt, test, test-macos, install-sh-harnesses, test-release-mlock-einval, miri, clippy (both lines), lib-cross-platform, lib-cross-platform-windows, g6-invariant, musl-build-test), `manual.yml`, `quickstart.yml`, and `examples.yml` if its path filter fires. Locally: `cargo nextest run --locked` for the whole workspace, never `--release`; capture once to a file and grep. Already measured here, for the patch only: fmt (fails as is; 3.5), linux clippy (rc 0), the 7-row filter (RED and GREEN). Not measured here: the full suite on this author's tree (the architect's is `tk-full2.log`), macOS, Windows, miri, the manual and quickstart builds and their lint.

## 10. Review class

`C/scripts/review-class.sh <wt> origin/master` on a temporary local commit of the architect's patch (removed, never pushed) printed: `C other production (3 files): argv_shape.rs, phrase_file.rs, repair.rs`; `D tests/docs/evidence (2 files)`; `REVIEW: one Sonnet slice …`. The docs delta was not in that commit and adds only class D paths.

Class **A by judgement** (override upward). U2 changes printed holder text in `argv_shape.rs`, outside the script's A list. U1 changes a terminal prompt and echo on a secret read. All four are secret-list rows. Add a **B lens** for U3: `phrase_file.rs` writes the seed file, and a wrong file there is funds loss. The review runs the U3 RED with `#[cfg(not(unix))]` removed (it must fail) and checks that the refusal path still removes the name.

## 11. Proposed `design/WORDING_REVIEW.md` rows (listed, not committed)

```text
### Secret rows 580/514/493/tk231 holder-visible wordings (8 wordings, TKSR-W1..W8; Claude Opus 5.5 claude-opus-5-5, 2026-12-07)
- **TKSR-W1** (mnemonic restore / verify-nonce stderr private-channel line under the argv ms1 warning, crates/mnemonic-toolkit/src/argv_shape.rs ms1_channel, rv-tk259-i2-ms1-channel-restore; manual: 41-mnemonic.md argv section; source: C:agent-reports/architect-secret-rest-1208.md Q3; status: PROPOSED, architect-ruled): > "--from ms1=-   (stdin; or --from ms1=@env:VAR)"
- **TKSR-W2** (41-mnemonic.md argv section, after "…or a finalized PSBT``."; Q3; status: PROPOSED, architect-ruled): > "On `restore` and `verify-nonce` an ms1 card is read only as the `--from ms1=` value: there the line ends `It was taken as ms1 input.`; in any other argument of those verbs it ends `It was not taken as ms1 input; ...`. Both name the channel `--from ms1=-   (stdin; or --from ms1=@env:VAR)`."
- **TKSR-W3** (41-mnemonic.md "A seed read from stdin on a terminal is also not echoed", channel list; deep-l4-inspect-ms1-stdin-echo; Q4; status: PROPOSED, architect-ruled): > "`--share phrase=-`, `--secret-stdin`, `--ms1-stdin`, `--phrase-stdin`, or `--ms1 -` on `inspect` and `repair`) —"
- **TKSR-W4** (same paragraph, last sentence; FIX_secret_rest_1208 D8, M3; status: PROPOSED, author-decided): > "On `inspect` and `repair`, `--mk1 -` and `--md1 -` are read with the same hidden prompt."
- **TKSR-W5** (manual/quickstart/ultraquickstart recipe note after a stdin reader, 12 sites, noun `phrase` or `ms1 string`; tk231-history-recipes; Q2 pattern S; status: PROPOSED, architect-ruled): > "The command asks for the phrase (`Enter seed input (hidden); finish with EOF on a new line.`): type it, press Enter, then Ctrl-D. What you type is not shown and does not enter your shell history."
- **TKSR-W6** (recipe line replacing `export VAR='<placeholder>'`, and its once-per-block note; Q2 pattern E; status: PROPOSED, architect-ruled): > "IFS= read -rs VAR; export VAR" / "Each `read` waits for one value: type it and press Enter. Nothing is shown or kept in your shell history. In fish, type `read -s -x --delimiter \n VAR` in place of each `IFS= read` line (same VAR)."
- **TKSR-W7** (56-bip39-vs-bip38-pass.md NUL-passphrase parenthetical, appended; Q2; status: PROPOSED, architect-ruled): > "`\x00secret` is a demonstration value. For your own passphrase leave out `printf '\x00secret' |`: the command asks `Enter passphrase:` and does not show what you type."
- **TKSR-W8** (CHANGELOG [Unreleased] bullet; FIX_secret_rest_1208 D7; status: PROPOSED, author-decided): > the bullet text in FIX_secret_rest_1208 section 6.
```

## 12. Proposed FOLLOWUPS lines (listed, not committed; direct-pushed after merge)

```text
- [tk231-history-recipes] status=closed@<merge-sha> grade=I kind=secret owner=none filed=2026-11-29 src=coordinator/agent-reports/rv-tk231-s1-1129.md#s1 repo=tk :: manual recipes rewritten to stdin `-` (hidden prompt) and hidden `read` (FIX_secret_rest_1208 U4) (2026-12-07: closed by the PR)
- [deep-l4-inspect-ms1-stdin-echo] status=closed@<merge-sha> grade=I kind=secret owner=none filed=2026-12-04 src=coordinator/agent-reports/review-codex-deep-l4-1204.md#s-1 refs=codex-tk-echo repo=mnemonic-toolkit :: inspect --ms1 - reads hidden via read_secret_multiline (FIX_secret_rest_1208 U1) (2026-12-07: closed by the PR)
- [tk-docs-read-block-paste] status=open grade=M kind=secret owner=none filed=2026-12-07 src=coordinator/agent-reports/review-fixdoc-tk-secrest-1208.md#m1 repo=mnemonic-toolkit :: a recipe block with `IFS= read -rs` lines pasted whole with bracketed paste OFF: bash's read swallows the rest of the paste (nothing runs, no leak); zsh gives the first read the next pasted line, runs the rest as commands, and the value the holder then types runs as a command and is kept in history (measured, pty, review-fixdoc-tk-secrest-1208 po2-zsh.log); conditions: paste off, whole-block paste, typing after visible errors
- [tk-secrest-u1-nonutf8-text] status=open grade=N kind=docs owner=none filed=2026-12-07 src=coordinator/agent-reports/review-fixdoc-tk-secrest-1208.md#n1 repo=mnemonic-toolkit :: FIX_secret_rest_1208 3.1 omits that non-UTF-8 stdin on inspect/repair `--ms1|--mk1|--md1 -` now reads `error: stdin read: the input is not UTF-8 text` (was `error: the input is not UTF-8 text`); matches 41-mnemonic.md:6447
- [tk-secrest-d8-seed-prompt-public] status=open grade=N kind=ux owner=none filed=2026-12-07 src=coordinator/agent-reports/review-fixdoc-tk-secrest-1208.md#n2 repo=mnemonic-toolkit :: `inspect --md1 -`/`--mk1 -` at a terminal prompt `Enter seed input (hidden)` for a public card (as repair's positional `-` already does)
- [tk-secrest-w5-windows-eof] status=open grade=N kind=docs owner=none filed=2026-12-07 src=coordinator/agent-reports/review-fixdoc-tk-secrest-1208.md#n5 repo=mnemonic-toolkit :: TKSR-W5 "then Ctrl-D" has no Windows form (mr's manual: "or ctrl+z then Enter on Windows")
```

`<merge-sha>` is filled in at the direct push (the format needs 7-40 hex). `tk-swap-inode-reuse` and `rv-tk259-i2-ms1-channel-restore` have no line in `design/FOLLOWUPS.md` at `842e7fb3` (grep), so they close only in the coordinator's secret list.

## 13. STOPs

None. The ruling decides every product point. This document's choices are D1-D8 (DECIDED, listed above), and none touches funds or safety.

## 14. Coverage map (ruling sentence -> row)

| Ruling | Row(s) |
|---|---|
| Q4 "inspect --ms1 - reads through read_secret_multiline"; prompt; echo off and restored; card not shown; `kind: ms1` on stdout | `inspect_ms1_on_stdin_terminal_is_read_hidden_and_echo_restored` |
| Q3 `--from` value is taken; ending `It was taken as ms1 input.`; channel line (restore) | `r_tk14_restore_from_ms1_is_taken` |
| Q3 same, verify-nonce, rc 32 unchanged | `r_tk15_verify_nonce_from_ms1_is_taken` |
| Q3 any other argument: "not taken" plus the same channel line; `--output` used as a path | `r_tk16_restore_output_value_is_not_taken` (plant: tk-plant16.log) |
| Q3 exit codes unchanged | r_tk14 (0), r_tk15 (32), r_tk16 (0) |
| Q5 T held open until the identity check; error text; no seed file | `reused_temp_inode_cannot_pass_as_ours`; control `swapped_temp_is_refused_and_name_removed` |
| Q2 completion check prints nothing | U4-R1 |
| Q2 pattern S / E transcription, 56:81 kept, 56:86-87 append, public vectors out of scope | U4-R1 plus section 5's exact delta (review reads it) |
| Q3/Q4 manual lockstep | section 5 hunks `@@ -130`, `@@ -205` |
| brief: r_tk11 cover | `r_tk11` in the 7-row filter, plus r_tk16's tempdir |

## 15. Handing on

Worktree `/scratch/cache/fix-tk-secrest-1208/wt` is handed on to the builder with its `target/`: do not `cargo clean`, do not remove it. Evidence and logs: `/scratch/cache/fix-tk-secrest-1208/` (`fix-only.patch`, `tests-only.patch`, `docs.diff`, `scratch-fmt.diff`, `red.log`, `green.log`, `green-d6.log`, `clippy*.log`, `fmt*.log`, `q2-red.txt`, `probe-*.txt`, `class.txt`).
