# FIX-tk-restore-designated-cosigner-label: a taproot card whose internal key is a cosigner is not k-of-n

Author: Claude Opus 5.5 (claude-opus-5-5), 2026-11-30. Track: **small** (one review round).
Base: origin/master `3deff36b` (v0.107.1). FOLLOWUPS slug `tk-restore-designated-cosigner-label` (grade I).
Sources (binding): coordinator `agent-reports/triage-tk-restore-label-1130.md` (CONFIRMED, grade I) and the ruling
`agent-reports/architect-tk-restore-label-1130.md` (Q1 grade I; Q2 texts; Q4 seam and manual texts). Every
holder-visible text below is copied verbatim from the ruling. The Sparrow `policyType` point (ruling Q3) is NOT in
this fix; it is its own FOLLOWUPS item (section 9).

## 1. Scope

`mnemonic restore --md1 ...` of a multisig/policy card is `cmd/restore.rs::run_multisig` (L4835). The defect and
every change are in that one function. No other verb changes: `bundle`, `export-wallet` and `import-wallet` already
call `bundle::plain_multisig_threshold` (bundle.rs L1217, L1657; export_wallet.rs L1108; import_wallet.rs L1519) and
are untouched.

Shapes in scope: a taproot md1 whose internal key is a cosigner (`TaprootInternalKey::Cosigner(ik)`), i.e. a non-NUMS
trunk key that is not also a leaf key. Two sub-cases:
- (a) the designated-cosigner multisig `tr(@N, multi_a|sortedmulti_a(k, ...))` (the defect: labeled k-of-n);
- (b) every other cosigner-trunk taproot restore (general leaves such as `tr(@N,and_v(v:pk(@M),older(144)))`,
  `tr(@N,pk(@M))`, and the multisig shape with a non-standard use-site, which restore.rs L4941-L4946 already routes to
  the general arm). Their header is already general; they gain only the note line.

Out of scope and unchanged: NUMS taproot (`TaprootInternalKey::Nums`), `--scheme tr-sortedmulti-a`, every `wsh`/`sh`
card, the `@-in-both` refusal, `LianaUnspendable` (refused earlier), keypath-only `tr(@0)` (refused exit 2 with
`error: --md1 taproot tree has no script leaf (keypath-only tr is single-sig, not multisig)`, row E2).

## 2. Defect at `3deff36b` (measured; section 5 rows)

restore.rs L5682-L5683: `threshold_field` is `k_opt` and the label is `{k}-of-{n} multisig` whenever `template_opt`
is `Some`. `classify_taproot_restore` returns `TaprootRestore::Template(t, Cosigner(ik))` for `tr(@0,multi_a(..))`
and `tr(@0,sortedmulti_a(..))`, so `template_opt` is `Some` and `k_opt` (`extract_multisig_threshold`, which walks
into the leaf) is `Some(k)`. Result, exit 0: header `2-of-3 multisig restore`, `--json` `"threshold":2`,
`"wallet_type":"2-of-3 multisig"` (R1-R4), though @0 spends alone by key path. `bundle --json` reports
`multisig.threshold` null for the same md1 (bundle.rs L1212-L1218), so the two verbs disagree.

## 3. Spec delta (what the builder changes)

All in `run_multisig`, at the label block (L5675-L5698) and the two header print sites (L5749 text, L5780 stderr).

**3.1 Threshold and labels (seam: `bundle::plain_multisig_threshold`).** Replace L5682 with
`threshold_field = template_opt.and(crate::cmd::bundle::plain_multisig_threshold(&d.tree))` (gated by `template_opt`
being `Some`; the value is `plain_multisig_threshold`'s). The label match switches on `threshold_field`:
`Some(k)` gives (`{k}-of-{n_cosigners} multisig restore`, `{k}-of-{n_cosigners} multisig`); `None` gives the existing
general pair (`miniscript policy restore ({n_cosigners} cosigner|cosigners)`, `miniscript-policy`), unchanged text and
singular rule. Do not re-encode the internal-key rule in restore (no local `matches!(.., Cosigner(_))` for the
threshold); do not call `plain_multisig_threshold` ungated (it would relabel `wsh(thresh(pure keys))` and
override/non-standard-path cards). `k_opt` stays as is for its other uses. The `--format` payload computation
(`template_opt`, L5660-L5672) is unchanged, so the designated-cosigner multisig keeps its `--format` list.

Result for case (a), `tr(@0,sortedmulti_a(2,@1,@2))`:
- header (text stdout; stderr doc under `--format`): `miniscript policy restore (3 cosigners)`
- `--json`: `"threshold": null`, `"wallets":[{"wallet_type": "miniscript-policy", ...}]`; every other field unchanged
  (`"cosigners": 3`, `mode`, `network`, `verification`, descriptor, first_addresses, cosigner_keys, import_payload).
  The JSON schema does not change (both values are already emitted for general policies).

**3.2 Note line.** When `tap_internal_key` is `Some(TaprootInternalKey::Cosigner(ik))` (cases (a) and (b), every
`template_opt`), print exactly this line, with `{ik}` the md1 index (the same number as that key's
`  cosigner @{ik}:` table line):

    note: cosigner @{ik} is the internal key: it can spend alone by key path (general policy, not k-of-n).

Placement: immediately after the header line, on the header's stream, before the `CONFIRM:` line:
- text mode (no `--format`, no `--json`): in the stdout content after the header (L5749). With `--output FILE`
  the stdout content is the file, so the note is the file's line 2.
- `--format X` without `--json`: on stderr after the header (L5780), before `CONFIRM: ... payload above.`
- `--json` (with or without `--format`): not printed anywhere; the JSON envelope gains no field.
- `Nums`, `LianaUnspendable`, non-taproot (`None`): no note.
Nothing else moves: the stderr `UNVERIFIED:` and `note: stdout is watch-only ...` lines are unchanged.

Exit codes: unchanged everywhere (0 for every row in section 5 except E2, which stays 2). No new refusal.

## 4. Guard sites (grep `threshold_field|header_label|wallet_type_label` in restore.rs)

| site | path:line at `3deff36b` | change |
|---|---|---|
| threshold | crates/mnemonic-toolkit/src/cmd/restore.rs:5682 | 3.1 seam |
| label match | crates/mnemonic-toolkit/src/cmd/restore.rs:5683 | switch on `threshold_field` |
| JSON `threshold` | crates/mnemonic-toolkit/src/cmd/restore.rs:5725 | value follows 3.1 |
| JSON `wallet_type` | crates/mnemonic-toolkit/src/cmd/restore.rs:5729 | value follows 3.1 |
| text header | crates/mnemonic-toolkit/src/cmd/restore.rs:5749 | note after it (3.2) |
| `--format` stderr header | crates/mnemonic-toolkit/src/cmd/restore.rs:5780 | note after it (3.2) |

No other file prints these labels (grep `multisig restore|miniscript policy restore` in `src/`: restore.rs only;
L4869 is an unrelated refusal string).

## 5. RED rows

### 5.1 Test rows (new; in existing files already registered in tests/all.rs L194, L198)

Command: `cargo nextest run --locked -p mnemonic-toolkit --test all -E 'test(designated_cosigner_) | test(non_nums_general_leaf_gets_key_path_note) | test(nums_sortedmulti_a_keeps_k_of_n_label) | test(scheme_tr_sortedmulti_a_keeps_k_of_n_label) | test(every_test_file_is_listed)'`
Expected before the fix: `9 tests run: 3 passed, 6 failed`; after: `9 tests run: 9 passed`. (The ruling ran rows 1-5,
C1, C2, C3 as tests: `8 tests run: 3 passed, 5 failed`, then `8 passed`. Row 6 is new here and was run as CLI row E1
only, so the 9-row counts are derived, not yet run.)

Keys: the file's `K0`, `K1`, `K2`, `NUMS_HEX` (cli_restore_taproot.rs L37-L42), md1 via its `bundle_md1` (mainnet,
public test xpubs, no seed); `N` below is `note: cosigner @0 is the internal key: it can spend alone by key path (general policy, not k-of-n).`

| # | test (path::name) | input | after (asserted) | before (measured, section 5.2) |
|---|---|---|---|---|
| 1 | tests/cli_restore_taproot.rs::designated_cosigner_sortedmulti_a_header_is_general | `tr(K0,sortedmulti_a(2,K1,K2))`, text | stdout line 1 `miniscript policy restore (3 cosigners)`, line 2 `N`; a line starts `  cosigner @0: 73c5da0a ` | FAIL: line 1 `2-of-3 multisig restore` |
| 2 | tests/cli_restore_taproot.rs::designated_cosigner_json_threshold_null | same, `--json` | `threshold` null, `wallets[0].wallet_type` `miniscript-policy`, `cosigners` 3 | FAIL: `threshold` 2 |
| 3 | tests/cli_restore_taproot.rs::designated_cosigner_multi_a_note_names_table_index | `tr(K2,multi_a(2,K0,K1))`, text | line 1 general header; line 2 is the note form with `@<i>`, and a line starts `  cosigner @<i>: 28645006 ` (md1 stores the trunk at @0, so `<i>` is 0; the row pins note and table agree) | FAIL: line 1 `2-of-3 multisig restore` |
| 4 | tests/cli_restore_taproot.rs::designated_cosigner_format_stderr_header_is_general | row 1 card, `--format descriptor` | stderr line 1 `miniscript policy restore (3 cosigners)`, line 2 `N` | FAIL: stderr line 1 `2-of-3 multisig restore` |
| 5 | tests/cli_restore_taproot.rs::non_nums_general_leaf_gets_key_path_note | `tr(K2,and_v(v:pk(K0),older(144)))`, text | line 1 `miniscript policy restore (2 cosigners)`, line 2 `N` | FAIL: line 2 `CONFIRM: verify each cosigner fingerprint against your records before importing.` |
| 6 | tests/cli_restore_taproot.rs::designated_cosigner_nonstandard_use_site_gets_note | `tr(K0,sortedmulti_a(2,K1,K2))` with every `<0;1>/*` replaced by `<2;3>/*`, text | line 1 `miniscript policy restore (3 cosigners)`, line 2 `N` | FAIL: line 2 `CONFIRM: ...` |
| C1 | tests/cli_restore_taproot.rs::nums_sortedmulti_a_keeps_k_of_n_label | `tr(NUMS_HEX,sortedmulti_a(2,K0,K1,K2))` | line 1 `2-of-3 multisig restore`, line 2 starts `CONFIRM: `; `--json` threshold 2, wallet_type `2-of-3 multisig` | PASS (unchanged) |
| C2 | tests/cli_restore_multisig.rs::scheme_tr_sortedmulti_a_keeps_k_of_n_label | the file's `bundle_multisig("tr-sortedmulti-a", "signet")`, `restore --network signet` | as C1 | PASS (unchanged) |
| C3 | tests/all.rs every_test_file_is_listed (existing) | - | PASS | PASS |

Row 6 is this document's addition to the ruling's five: it pins the ruling's reason for one rule over a
multisig-only rule (Q2: the non-standard use-site multisig has `template_opt` None and must still get the note).

### 5.2 CLI rows run on `3deff36b` (current output; script in section 5.3)

`bash red.sh target/debug/mnemonic` (binary built from `3deff36b`, `cargo build --locked -p mnemonic-toolkit --bin
mnemonic`, cargo 1.85.0). Condensed from the run's output: the `descriptor:` line, the stderr `UNVERIFIED:` and
`note: stdout is watch-only ...` lines and the R4 stdout payload are omitted; the R3 table line is from a separate grep:

    == R1-text            exit=0
    stdout: 2-of-3 multisig restore
            CONFIRM: verify each cosigner fingerprint against your records before importing.
    == R2-json            exit=0
            {"threshold":2,"cosigners":3,"wt":"2-of-3 multisig"}
    == R3-multi_a-trunk-last exit=0
    stdout: 2-of-3 multisig restore
            CONFIRM: verify each cosigner fingerprint against your records before importing.
            (table: cosigner @0: 28645006, @1: 73c5da0a, @2: b8688df1)
    == R4-format-descriptor exit=0
    stderr: 2-of-3 multisig restore
            CONFIRM: verify each cosigner fingerprint against your records before importing the payload above.
    == R5-general-leaf    exit=0
    stdout: miniscript policy restore (2 cosigners)
            CONFIRM: verify each cosigner fingerprint against your records before importing.
    == C1-nums            exit=0
    stdout: 2-of-3 multisig restore
            CONFIRM: verify each cosigner fingerprint against your records before importing.
    == C1-json            {"threshold":2,"cosigners":3,"wt":"2-of-3 multisig"}
    == E1-nonstd-usesite  exit=0   (row 6)
    stdout: miniscript policy restore (3 cosigners)
            CONFIRM: verify each cosigner fingerprint against your records before importing.
    == E2-single-key      exit=2
    stderr: error: --md1 taproot tree has no script leaf (keypath-only tr is single-sig, not multisig)
    == E3-one-leaf-key    exit=0
    stdout: miniscript policy restore (2 cosigners)
            CONFIRM: verify each cosigner fingerprint against your records before importing.
    == C2-scheme-text     exit=0
    stdout: 2-of-3 multisig restore
            CONFIRM: verify each cosigner fingerprint against your records before importing.
    == C2-scheme-json     {"threshold":2,"cosigners":3,"wt":"2-of-3 multisig"}

Expected after the fix (exit codes all unchanged; confirmed by running the script on a scratch build of the ruling's
reference diff `fix-restore.diff`, reverted after, not committed):
- R1, R3: line 1 `miniscript policy restore (3 cosigners)`, line 2 `N`, line 3 the same `CONFIRM:` line.
- R2: `{"threshold":null,"cosigners":3,"wt":"miniscript-policy"}`.
- R4: stderr line 1 `miniscript policy restore (3 cosigners)`, line 2 `N`, line 3 the same `CONFIRM: ... payload above.`;
  stdout (the descriptor payload) unchanged.
- R5, E3: line 1 unchanged (`miniscript policy restore (2 cosigners)`), line 2 `N`.
- E1: line 1 unchanged, line 2 `N`.
- C1, C1-json, C2, C2-json, E2: byte-identical.

### 5.3 The script (run as printed; `jq` on PATH)

    #!/usr/bin/env bash
    M=${1:?bin}
    K0="[73c5da0a/87'/0'/0']xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM/<0;1>/*"
    K1="[b8688df1/87'/0'/0']xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9/<0;1>/*"
    K2="[28645006/87'/0'/0']xpub6DB7HNqw6CZojxN85NuFTPWZhi2FagSnexPS1rv3nYQhngkmdHgb7iebYvTFmFKKDA3ozf5yezDsCH6cXAw3WZijviSZtZC2hjHn2uazz4z/<0;1>/*"
    NUMS=50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0
    md1args() { "$M" bundle --descriptor "$1" --network mainnet --json | jq -r '.md1[] | "--md1\n" + .'; }
    row() { local name=$1 desc=$2; shift 2; mapfile -t A < <(md1args "$desc"); echo "== $name"
      "$M" restore --network mainnet "${A[@]}" "$@" > out.txt 2> err.txt; echo "exit=$?"
      echo "-- stdout"; head -3 out.txt | cut -c1-120; echo "-- stderr"; head -3 err.txt | cut -c1-120; }
    row R1-text "tr($K0,sortedmulti_a(2,$K1,$K2))"
    mapfile -t A < <(md1args "tr($K0,sortedmulti_a(2,$K1,$K2))")
    echo "== R2-json"; "$M" restore --network mainnet "${A[@]}" --json | jq -c '{threshold, cosigners, wt: .wallets[0].wallet_type}'
    row R3-multi_a-trunk-last "tr($K2,multi_a(2,$K0,$K1))"
    row R4-format-descriptor "tr($K0,sortedmulti_a(2,$K1,$K2))" --format descriptor
    row R5-general-leaf "tr($K2,and_v(v:pk($K0),older(144)))"
    row C1-nums "tr($NUMS,sortedmulti_a(2,$K0,$K1,$K2))"
    mapfile -t A < <(md1args "tr($NUMS,sortedmulti_a(2,$K0,$K1,$K2))")
    echo "== C1-json"; "$M" restore --network mainnet "${A[@]}" --json | jq -c '{threshold, cosigners, wt: .wallets[0].wallet_type}'
    row E1-nonstd-usesite "$(echo "tr($K0,sortedmulti_a(2,$K1,$K2))" | sed 's#<0;1>/\*#<2;3>/*#g')"
    row E2-single-key "tr($K0)"
    row E3-one-leaf-key "tr($K0,pk($K1))"
    P0="abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"
    P1="legal winner thank year wave sausage worth useful legal winner thank yellow"
    P2="letter advice cage absurd amount doctor acoustic avoid letter advice cage above"
    mapfile -t A < <("$M" --allow-argv-secret bundle --scheme tr-sortedmulti-a --threshold 2 --network signet \
      --slot "@0.phrase=$P0" --slot "@1.phrase=$P1" --slot "@2.phrase=$P2" --json --no-engraving-card 2>/dev/null \
      | jq -r '.md1[] | "--md1\n" + .')
    echo "== C2-scheme-text"; "$M" restore --network signet "${A[@]}" 2>/dev/null | head -2
    echo "== C2-scheme-json"; "$M" restore --network signet "${A[@]}" --json 2>/dev/null | jq -c '{threshold, cosigners, wt: .wallets[0].wallet_type}'

(C2's phrases are the public BIP-39 test vectors the existing `cli_restore_multisig.rs` uses, on signet.)

## 6. Tests

- New: rows 1-6 and C1 in `crates/mnemonic-toolkit/tests/cli_restore_taproot.rs` (appended after the last test,
  L849, under a `// Designated-cosigner labels (architect-tk-restore-label-1130)` banner); C2 in
  `crates/mnemonic-toolkit/tests/cli_restore_multisig.rs` (appended). No new test file, so `tests/all.rs` is unchanged.
- Existing tests that change: none. The ruling measured the full suite green with the fix (`4906 tests run: 4906
  passed, 31 skipped`); no existing test asserts a k-of-n label for a cosigner-trunk taproot card (triage).

## 7. Manual, GUI manual, CHANGELOG, specs

**Manual** `docs/manual/src/40-cli-reference/41-mnemonic.md`, two replacements (ruling Q4, verbatim):
- L2045 `` `threshold`, since a general policy has no single k-of-n threshold). `` becomes the three lines:

      `threshold`, since a general policy has no single k-of-n threshold; a
      taproot card whose internal key is a cosigner is labeled the same way, see
      below).

- L2074 ``its x-only xpub. The one shape that stays **refused** (exit 2) is `@-in-both` `` becomes the eight lines:

      its x-only xpub. Both are labeled general policies, the distinct-trunk
      multisig included (`miniscript policy restore (N cosigners)`, `--json`
      `wallet_type: "miniscript-policy"`, null `threshold`), because the trunk
      cosigner can spend alone by key path. Right after the header line (on stderr
      with `--format`; not in `--json`) restore prints `note: cosigner @N is the
      internal key: it can spend alone by key path (general policy, not k-of-n).`
      The distinct-trunk multisig keeps its `--format` list (below). The one shape
      that stays **refused** (exit 2) is `@-in-both`

L2007 (a `wsh` card) and the GUI manual `docs/manual-gui/src/40-mnemonic/4d-restore.md` need no change. No flag
changes, so no `gui-schema`/schema-mirror change.

**GUI tutorial transcript (not changed in this PR).** `docs/manual-gui/transcripts/tutorial/tut-j4-17-restore.stderr.txt`
(a non-NUMS general `tr([73c5da0a/84'/0'/4']...)`, header `miniscript policy restore (12 cosigners)`) is byte-gated
against mnemonic-gui `tests/snapshots/tutorial` at the pinned tag (`.github/workflows/manual-gui.yml` L80-L83). It
gains the note as stderr line 2 when mnemonic-gui next bumps its toolkit pin; it is re-blessed then (proposed FOLLOWUPS
line, section 9). Editing it now would fail that byte gate.

**CHANGELOG** `CHANGELOG.md`: insert after `## [Unreleased]` and its blank line (L9-L10), before the first `###`:

    ### `restore`: a taproot card whose internal key is a cosigner is a general policy, not k-of-n

    - **`restore --md1`** of a taproot multisig whose internal key is a cosigner (for example
      `tr(@0,sortedmulti_a(2,@1,@2))`) printed `2-of-3 multisig restore`, `--json` `"threshold": 2` and
      `"wallet_type": "2-of-3 multisig"`, though @0 can spend alone by key path. It now prints
      `miniscript policy restore (3 cosigners)`, `"threshold": null` and `"wallet_type": "miniscript-policy"`, as
      `bundle` reports for the same card. The descriptor, addresses, cosigner table, `--format` list and exit codes
      are unchanged.
    - Every taproot restore whose internal key is a cosigner (that multisig and general policies such as
      `tr(@0,and_v(v:pk(@1),older(144)))`) prints, right after the header line,
      `note: cosigner @N is the internal key: it can spend alone by key path (general policy, not k-of-n).`
      It goes to stdout, or to stderr with `--format`, and is not in `--json`.
    - NUMS taproot multisig (`--scheme tr-sortedmulti-a`, `tr(NUMS,sortedmulti_a(...))`) is unchanged.
    - Manual: chapter 41 (`restore`, general wallet policies).

Version: no `Cargo.toml` version change in this PR. The ruling says the fold owes "a version bump"; on this repo the
version line moves only in `release:` commits (945f5734 for 0.107.1, f73a6779 for 0.107.0) and the `[Unreleased]`
section ships with the next release, so the bump is that release's. (Flagged to the coordinator in the author report.)

**Specs:** none. `design/SPEC_faithful_general_policy_restore.md` and `design/PLAN_restore_non_nums_taproot_internal_key.md`
are historical records of shipped work and are not edited.

## 8. Gate (builder; once, to a file, then grep)

1. RED: section 5.1 command on the branch with the tests only (before the src change): `9 tests run: 3 passed, 6 failed`
   with the failures named in 5.1; then GREEN `9 tests run: 9 passed`. Run the section 5.3 script on the built binary
   and compare with the 5.2 "after" list.
2. `coordinator/scripts/build-gate.sh /scratch/cache/fix-tk-restore-label-1130 origin/master --no-mutation` (exit 3
   alone is a pass; conf section `[mnemonic-toolkit]`).
3. The toolkit `manual` CI job locally (`.github/workflows/manual.yml`: `make audit` in `docs/manual` with
   `MNEMONIC_BIN=target/debug/mnemonic` and the pinned md/ms/mk, then `bash ci/doc-flag-lint.test.sh`). Transcripts that
   need unreleased md/mk/ms/mt builds are waived until W4; name each one waived.
4. `docs/manual-gui` lint only if its path guard reports relevant (this PR does not touch `docs/manual-gui`).
Pre-existing failures (the same on origin/master) are listed, not blocking.

## 9. FOLLOWUPS (proposed lines; direct-pushed after the merge, not in this PR)

- `[tk-restore-designated-cosigner-label] status=closed@<merge-sha> grade=I kind=ux owner=none filed=2026-11-30 src=coordinator/agent-reports/architect-tk-restore-label-1130.md#q1 refs=tk-taproot-selfcheck-internal-key-index repo=tk :: ...` (the ruling's line, verbatim, `<sha>` = merge).
- `[tk-sparrow-taproot-multisig-unimportable] status=open grade=I ...` (the ruling's Q3 line, verbatim).
- A new line for the GUI transcript knock-on (text in the author report `fix-tk-restore-label-1130.md`).
