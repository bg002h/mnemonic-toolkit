# FIX tk-bundle-index: `--self-check` and `verify-bundle` bind typed `@N` to md1's stored index

Author: Claude Opus 5.5 (claude-opus-5-5), 2026-11-30. Track: **small** (one review round).
Base: origin/master `3deff36b` (= `6295452d` mnemonic 0.107.1 plus FOLLOWUPS lines only).
Keys: FOLLOWUPS `tk-taproot-selfcheck-internal-key-index` (grade I; coordinator
`agent-reports/rv-tk231-s1-1129.md` I1) and `tk-verify-bundle-internal-key-index` (grade I; coordinator
`agent-reports/fix-tk-selfcheck-1130.md` I1).
Ruling (binding): coordinator `agent-reports/architect-tk-bundle-index-1130.md`, Q1 option (A), Q2, Q3. It
answers the STOP in `fix-tk-selfcheck-1130.md`.

**Status: complete.** The hint, the two manual texts and the exit code are quoted from the ruling. The two
unreachable internal messages (3.1, 3.2) are the ruling's applied implementation (its scratch patch). The CHANGELOG
entry (4.3) is this doc's: the ruling leaves it to the FIX author. No open question.

Fixtures: section 5 and the new tests run on signet at `m/87'/1'/0'` (the ruling measured mainnet at
`m/87'/0'/0'`; chapter 33 itself keeps its mainnet commands). The pinned card bytes and keys below are the signet
values, measured at `3deff36b`.

## 1. Defect (measured at `3deff36b`; section 5 has the rows)

md-codec's encoder renumbers BIP-388 placeholders by first occurrence (md-codec `e11b4ce`
`canonicalize.rs:142-215`, `canonicalize_placeholder_indices`, public at `md_codec::canonicalize_placeholder_indices`).
It permutes the tree and every per-`@N` TLV, `tlv.pubkeys` included. The mk1 and ms1 cards and the bundle header keep
the holder's typed numbers (`synthesize.rs:529-547`). A card carries its typed index in its own bytes: its
chunk_set_id is `derive(stub) ^ typed slot` (`synthesize.rs:97-98`, `:546`).

Two readers compare typed card `i` against md1's stored `@i`:

- `self_check_bundle` (`cmd/bundle.rs:3686`) -> `check_mk1_xpub_binding` (`cmd/bundle.rs:3877-3898`, slot-exact
  `*s as usize == slot`). Any descriptor whose first occurrences are not `@0, @1, ...` in order exits 101 at
  `self-check[mk1_xpub_binding[0]]`, with a hint (`--account <N>`) that cannot fix it.
- `verify-bundle` card placement (`cmd/verify_bundle.rs:3041-3075`) places a card at md1's stored index, then checks
  it against the holder's typed `cosigner[i]`. A correct bundle reads `result: mismatch`, exit 1.

It is not taproot-only: `wsh(sortedmulti(2,@1/<0;1>/*,@0/<0;1>/*,@2/<0;1>/*))` fails both readers the same way.

## 2. Ruling (A): what does and does not change

- Cards and the bundle header keep the holder's typed numbers, **byte-identical to 0.107.1**. No JSON, header, card
  or GUI change.
- `--self-check` and `verify-bundle` map typed slot `i` to md1's stored index before they compare. Card `i` must
  equal md1 pubkey `@typed_to_wire[i]` exactly. The check stays slot-exact: a card bound to the wrong slot still
  fails.
- Only md1 readers (`md decode`, `mnemonic restore --md1`) use the stored number. Chapter 33 says so (section 4.1).
- Holder-visible text that changes: the `BundleMismatch` hint (section 3.4) and the two manual texts (section 4).
  Nothing else.

## 3. Spec delta (what the builder changes)

### 3.1 The map (new, `crates/mnemonic-toolkit/src/synthesize.rs`, after the chunk_set_id helper at `:97-99`)

`pub(crate) fn typed_to_wire(d: &Descriptor) -> Result<Vec<usize>, ToolkitError>`. Entry `i` is the index md1
stores for the holder's typed `@i`.

- It probes a clone of `d` with per-slot fingerprint markers through `md_codec::canonicalize_placeholder_indices`.
  Clear the clone's TLV section first, then give slot `i` the marker fingerprint `[i, 0, 0, 0]`. Read each marker's
  new index back. The map depends only on the tree and md-codec's own function, never on the keys.
- Any slot whose marker does not come back is `ToolkitError::Internal("typed_to_wire: md-codec dropped a placeholder
  marker")` (exit 101; unreachable).
- A first-occurrence spelling gives the identity.
- An Err from `canonicalize_placeholder_indices` propagates through `ToolkitError::from` (unreachable: md1's encode already ran it on this tree).

### 3.2 `self_check_bundle` (`cmd/bundle.rs:3686`)

- New last parameter `typed_to_wire: &[usize]`.
- `check_mk1_xpub_binding` (`:3877`) gains a `wire: usize` parameter after `slot`. The match becomes
  `*s as usize == wire && *b == want`. Its message is unchanged: it keeps the typed `@{slot}` (the typed
  descriptor's `@slot`).
- Single arm (`:3745`): passes `slot 0, wire 0` (n=1, always the identity).
- Multi arm (`:3782-3790`): before the loop, if `typed_to_wire.len() != decoded_cards.len()` return
  `BundleMismatch { card: "self-check[mk1_xpub_binding]", message: format!("{} cards but a placeholder map of {}",
  decoded_cards.len(), typed_to_wire.len()) }` (exit 101; unreachable). Then card `i` passes
  `slot i, wire typed_to_wire[i]`.

Every caller of `self_check_bundle` (grep `self_check_bundle(` on `3deff36b`):

| Call site | Path | Map passed |
|---|---|---|
| `cmd/bundle.rs:677` | `bundle_run_unified` (`--scheme` templates; they number `@0..@n-1` in first-occurrence order) | identity `(0..resolved.len()).collect()` |
| `cmd/bundle.rs:2409` | `bundle_run_unified_descriptor` (the failing path) | `crate::synthesize::typed_to_wire(&descriptor)?` |
| `cmd/bundle.rs:2477` | `bundle_run_concrete_descriptor` | `crate::synthesize::typed_to_wire(&descriptor)?` |
| `cmd/bundle.rs:2806` | `bundle_run_from_import_json` | `crate::synthesize::typed_to_wire(&descriptor)?` |
| `cmd/bundle.rs:4107, 4114, 4132, 4147` (`self_check_ms1_tests`) and `:4337, 4347, 4360, 4370, 4390` (`self_check_mk1_xpub_binding_tests`) | unit tests | `&identity(expected.len())`, with `fn identity(n: usize) -> Vec<usize> { (0..n).collect() }` in each of the two test modules |

No other file constructs `BundleMismatch` (grep: only `cmd/bundle.rs:3694-3890`, inside `self_check_bundle`).

### 3.3 `verify-bundle` (`cmd/verify_bundle.rs`)

- `emit_verify_checks` (`:2693`) keeps its signature and delegates to a new
  `pub fn emit_verify_checks_mapped(expected, supplied, is_multisig, typed_to_wire: Option<&[usize]>, no_auto_repair,
  json_context, stdout, stderr)`. `None` means the identity.
- `emit_multisig_checks` (`:2924`, which builds `card_for_cosigner`) gains `typed_to_wire: Option<&[usize]>` after
  `supplied`; `emit_verify_checks_mapped` passes it through on the `is_multisig` branch.
- The mapping at `:3041-3075`: translate each stored index `s` in `tlv.pubkeys` to its typed index (the position of
  `s` in the map; identity when `None`) before placing a card. Both passes use the typed index: the "prefer slot `gi`"
  pass places card `gi` only if a pubkey whose typed index is `gi` equals the card's key; the scan pass places the
  card at the first unfilled typed index whose pubkey matches.
- A stored index that is not in the map (a supplied md1 with more keys than the descriptor) has no typed index. No card is placed through it, as a stored index `>= n` is skipped today. Never unwrap: the supplied md1 is holder input.
- `emit_verify_checks_mapped` takes 8 arguments, so it carries `#[allow(clippy::too_many_arguments)]` (clippy `-D warnings`).
- The positional fallback is already typed (supplied order = card order). It does not change.

Every caller of `emit_verify_checks` (grep `emit_verify_checks(` on `3deff36b`):

| Call site | Path | Map |
|---|---|---|
| `:1489` | `run_full` (template mode) | `None` (via `emit_verify_checks`) |
| `:1575` | `run_watch_only` (template mode) | `None` |
| `:1684` | `run_multisig` (template mode) | `None` |
| `:2215` | `verify_emit_from_expected` (descriptor mode; reached from `:1778` and `:2163`) | calls `emit_verify_checks_mapped(.., Some(&crate::synthesize::typed_to_wire(&descriptor)?), ..)` |
| `:4512, 4582, 4623, 4717, 4854, 4969, 5084, 5307, 5363, 5434` | unit tests | unchanged (`None`) |

### 3.4 The `BundleMismatch` hint (`error.rs:888-891`; Q2)

`error.rs:889` becomes exactly:

`format!("bundle mismatch on {}: {}; the cards this run wrote do not read back as written (a bug; please report it): discard them", card, message)`

So the stderr line for any self-check failure reads, for example:

`error: bundle mismatch on self-check[mk1_xpub_binding[0]]: <message>; the cards this run wrote do not read back as written (a bug; please report it): discard them`

Exit stays **101** (`error.rs:666`, INTERNAL). Reason (ruling Q2, exit spec engrave#69 rev 6
`SPEC_constellation_exit_codes.md:401, 420-451`): the comparison is the run's own output against its own
expectation, not "a separate reference the operator gave" (test 4); the check finished with a definite no (not 4
UNVERIFIED); once the map is fixed no input reaches it, so test 7 applies. Manual `41-mnemonic.md:404-411` already
says 101, "report it" and "discard them": no change there.

The brief's "a wrong binding must still exit 4" is superseded: the ruling keeps 101.

## 4. Manual, technical manual, README, CHANGELOG

### 4.1 `docs/manual/src/30-workflows/33-taproot-multi.md` (Q3)

- Line 124: delete the parenthetical ``(Put the designated cosigner at `@0`: with the internal key at any other
  index, `--self-check` currently fails at `mk1_xpub_binding[0]`, a toolkit bug.)``. In its place, after
  "promoted out.", put exactly:

  `` Any cosigner can hold the key-path: `tr(@2/*,sortedmulti_a(2,@0/*,@1/*))` works too. md1 numbers the keys in the order they first appear, so `md decode` and `mnemonic restore --md1` (with its `--cosigner @N=`) call the key-path key `@0` whatever number you typed; the cards and the bundle header keep the numbers you typed. ``

  Wrap at the chapter's width; the text that follows ("With K=2 and two remaining cosigners, ...") is unchanged.
- The step 2 command (`:104-112`) keeps `tr(@0/*,sortedmulti_a(2,@1/*,@2/*))`: it is the first-occurrence spelling
  and agrees with every reader.
- Line 129: `` `tr(@0,sortedmulti_a(3,@1,@2,@3,@4))` `` becomes `` `tr(@0/*,sortedmulti_a(3,@1/*,@2/*,@3/*,@4/*))` ``.
  As printed today the bare `@N` form exits 2 ("@0 has no derivation after it"; row D2a).
- Line 60 (`tr(@N/<0;1>/*,...)`) is right as written once fixed: no change.

### 4.2 `docs/technical-manual/src/60-back-matter/65-troubleshooting.md:178` (Q2)

The `BundleMismatch` row's middle cell (today: "Verify-bundle: an engraved card ... pass `--account <N>`.") becomes
exactly:

`` `bundle --self-check`: a card this run wrote (md1/mk1/ms1, optionally `mk1[N]`) does not read back as written. Exit 101: a toolkit bug, not the input. Discard the cards and report it. ``

The first and third cells are unchanged.

### 4.3 CHANGELOG (`CHANGELOG.md`, new section at the top of `## [Unreleased]`, before line 11)

```text
### `bundle --self-check` and `verify-bundle` accept placeholders typed out of first-occurrence order

- **`bundle --self-check`, `verify-bundle`**: a descriptor whose placeholders are not numbered in the order they
  first appear, such as `tr(@2/<0;1>/*,sortedmulti_a(2,@0/<0;1>/*,@1/<0;1>/*))`, now passes. md1 numbers the keys
  by first occurrence; the self-check compared each card with md1's key of the same number and exited 101 at
  `self-check[mk1_xpub_binding[0]]`, and `verify-bundle` read a correct bundle as `result: mismatch` (exit 1). Both
  now bind the `@N` you typed to md1's number for that key. No card changes: the cards and the bundle header keep
  the numbers you typed, byte for byte, and a card bound to the wrong slot still fails.
- **`BundleMismatch`**: the hint no longer says to pass `--account <N>`, which never fixed a self-check failure. It
  now ends `the cards this run wrote do not read back as written (a bug; please report it): discard them`. The
  exit code stays 101.
- Manual: chapter 33 (any cosigner can hold the key-path; `md decode` and `restore --md1` number keys by first
  occurrence; the five-key example gains its `/*`). Technical manual: the troubleshooting `BundleMismatch` row.
```

### 4.4 Unchanged

README: no line names the hint or the binding (grep `account <N>`, `mk1_xpub_binding`). GUI manual and the GUI schema
mirror: no flag, option or JSON key changes. `41-mnemonic.md:404-411`: already right (section 3.4). No toolkit manual
transcript prints the hint (grep `non-zero BIP-32 account` over `docs/`: only `65-troubleshooting.md:178`).

## 5. RED rows (run at `3deff36b`, signet, BIP-39 public test vectors only)

Command for every CLI row: `design/fix-tk-bundle-index-red.sh target/debug/mnemonic` (committed with this doc; its
header states what it does not cover). Seeds: `SEED_0` = `abandon` x11 + `about`, `SEED_1` = `legal winner thank
year wave sausage worth useful legal winner thank yellow`, `SEED_2` = `letter advice cage absurd amount doctor
acoustic avoid letter advice cage above`, `SEED_3` = `zoo` x11 + `wrong`, `SEED_4` = `jelly better achieve collect
unaware mountain thought cargo oxygen act hood bridge`, all passed as `@N.phrase=@env:SEED_N`. `P` = `m/87'/1'/0'`,
given as `@N.path=P` on every slot where the row says "at P". `--network signet` on every command.

`TR_AT2` = `tr(@2/<0;1>/*,sortedmulti_a(2,@0/<0;1>/*,@1/<0;1>/*))`; `WSH_AT1` =
`wsh(sortedmulti(2,@1/<0;1>/*,@0/<0;1>/*,@2/<0;1>/*))`; `LEAF` =
`tr(@4/*,{multi_a(2,@0/*,@1/*,@2/*),and_v(v:older(52596),pk(@3/*))})`. `H` = the hint tail
`; if the engraved bundle was produced at a non-zero BIP-32 account, pass --account <N> to match (default 0)`.

Measured on the base binary (`3deff36b`, mnemonic 0.107.1) and, to check the GREEN column before review, on a
scratch build of the ruling's reference patch (not committed; the builder writes its own code, test first). The
script prints only the first 120 characters of an error line; R1's full line at `3deff36b` is:

`error: bundle mismatch on self-check[mk1_xpub_binding[0]]: mk1 card @0 carries xpub tpubDCChhoz5… which is not the descriptor's @0 pubkey; if the engraved bundle was produced at a non-zero BIP-32 account, pass --account <N> to match (default 0)`

| Row | Command | At `3deff36b` (measured) | GREEN (measured on the reference build) |
|---|---|---|---|
| R1 | `bundle --descriptor TR_AT2`, `SEED_0..2` at P, `--self-check` | rc=101, the line above (ends `H`) | rc=0, no `bundle mismatch` line |
| R2 | R1's bundle with `--json` (no `--self-check`) to a file, then `verify-bundle --descriptor TR_AT2` (same slots) `--bundle-json` it | rc=1, `result: mismatch`, fails `mk1_xpub_match[0..2]` and `mk1_fingerprint_match[0..2]` | rc=0, `result: ok`, no `: fail` |
| R3a | `bundle --descriptor WSH_AT1`, `SEED_0..2` (no path), `--self-check` | rc=101, `bundle mismatch on self-check[mk1_xpub_binding[0]]: mk1 card @0 carries xpub tpubDFH9dgzv…` | rc=4 (chosen BIP-48 origin), no `bundle mismatch` line |
| R3b | R3a's bundle with `--json`, then `verify-bundle --descriptor WSH_AT1` | rc=1, `result: mismatch`, fails `mk1_xpub_match[0..1]`, `mk1_fingerprint_match[0..1]` | rc=0, `result: ok`, no `: fail` |
| R4 | `bundle --descriptor LEAF`, `SEED_0..4` at P, `--self-check` | rc=101, `bundle mismatch on self-check[mk1_xpub_binding[0]]` | rc=0, no `bundle mismatch` line |
| R5 | watch-only: R2's bundle rebuilt from `@N.xpub=`/`@N.fingerprint=`/`@N.path=P` of the three typed keys; `verify-bundle` with typed `@0` and `@1` swapped | rc=1, `result: mismatch`, fails `[0]` and `[2]` (`mk1_xpub_match`, `mk1_fingerprint_match`), `[1]` ok | rc=1, `result: mismatch`, fails exactly `[0]` and `[1]`, `[2]` ok (slot-exact: the wrong binding still fails, at the swapped slots) |
| R6 | `cargo nextest run --locked -p mnemonic-toolkit --lib -E 'test(=error::tests::bundle_mismatch_names_the_bug_and_the_remedy)'` | the test does not exist; the text it asserts against is R1's line, which ends `H`, so written first it fails at `assert_eq!` with `left` ending `pass --account <N> to match (default 0)` (ruling: `0 passed, 1 failed`) | 1 passed |
| D1 | chapter 33's new line: `bundle --descriptor 'tr(@2/*,sortedmulti_a(2,@0/*,@1/*))'`, `SEED_0..2` (no path), `--self-check` | rc=101, `bundle mismatch on self-check[mk1_xpub_binding[0]]` | rc=4 (chosen BIP-87 origin), no `bundle mismatch` line |
| D2a | chapter 33's five-key line as printed today: `tr(@0,sortedmulti_a(3,@1,@2,@3,@4))`, `SEED_0..4`, `--self-check` | rc=2, `error: @0 has no derivation after it: ...` | unchanged (the manual stops printing it) |
| D2b | the new five-key line `tr(@0/*,sortedmulti_a(3,@1/*,@2/*,@3/*,@4/*))`, `SEED_0..4`, `--self-check` | rc=4 | rc=4 |
| D3 | chapter 33's multi-leaf block (`LEAF`, no path) with `--self-check` | rc=101, `bundle mismatch on self-check[mk1_xpub_binding[0]]` | rc=4 |
| C1 | control: `bundle --descriptor 'tr(@0/<0;1>/*,sortedmulti_a(2,@1/<0;1>/*,@2/<0;1>/*))'`, `SEED_0..2` at P, `--self-check` | rc=0 | rc=0 |
| C2 | control: R2's `--json` cards | `mk1[0][0]` = `mk1qpf2cgpqqsp54vyfre9tpzg7f2cgj8nnchdq59cyxkru7xptn82drf3nrdyl8lrmklqyrszf4cwn68836suqsxd5s8thqvmaf5q8d3t8ydj8`, `md1[0]` = `md1fq8szzspq3m678pqqxq3ysskp0nq5xg5qxtnchdq4ts6yd7y27rc7zk0lnv0wuvva5gls90exp4l09lgch`, `multisig.cosigners[0].master_fingerprint` = `73c5da0a`; and the whole `mk1`, `md1` and `ms1` arrays: `jq -c '{md1,mk1,ms1}'` = the string pinned after the section 6 table (sha256 of that line with its newline `9dc7d503bf14308fa09d88a3e5731461bd9ee7032062c69f64386fc5a8b1343f`) | byte-identical |

Rows R1-R4 and D1, D3 are the bug; R5 and the unit tests in section 6 are the other direction (a wrong binding still
fails). R6's RED is seen when the builder writes the test before the hint change.

## 6. Tests

Test functions carry these names exactly. Every CLI test runs `--network signet`, passes phrases as
`@N.phrase=@env:SEED_N` with the seed set through `Command::env` (no phrase on argv, no `--allow-argv-secret`), and
uses the section 5 seeds, descriptors and `P`.

New file `crates/mnemonic-toolkit/tests/cli_placeholder_order_binding.rs`, with `mod cli_placeholder_order_binding;`
inserted in `crates/mnemonic-toolkit/tests/all.rs` between `:182` (`mod cli_p3_grouping_surface;`) and `:183`
(`mod cli_positional_hrp_autodetect;`). Nine tests; RED at `3deff36b` = the six marked fail:

| Test (`cli_placeholder_order_binding::`) | Row | Asserts | At `3deff36b` |
|---|---|---|---|
| `self_check_passes_when_the_internal_key_is_typed_at_2` | R1 | exit 0; stderr has no `bundle mismatch` | fail |
| `self_check_passes_for_the_at0_spelling_control` | C1 | exit 0 | pass |
| `self_check_passes_for_an_out_of_order_wsh` | R3a | exit 4; stderr has no `bundle mismatch` | fail |
| `self_check_passes_for_the_manuals_multi_leaf_example` | R4 | exit 0 | fail |
| `cards_keep_the_typed_order_and_their_bytes` | C2 | `--json` exit 0; `mk1[0][0]`, `md1[0]` and `multisig.cosigners[0].master_fingerprint` equal C2's three values; and the compact serialization `{"md1":..,"mk1":..,"ms1":..}` of the whole three arrays equals the pinned string below | pass |
| `verify_bundle_ok_when_the_internal_key_is_typed_at_2` | R2 | verify exit 0; stdout has `result: ok` and no `: fail` | fail |
| `verify_bundle_ok_for_an_out_of_order_wsh` | R3b | bundle `--json` exit 4; verify exit 0; `result: ok` | fail |
| `verify_bundle_still_names_swapped_typed_slots` | R5 | verify exit 1; stdout has `mk1_xpub_match[0]: fail`, `mk1_xpub_match[1]: fail`, `mk1_xpub_match[2]: ok` | fail |
| `verify_bundle_mismatch_when_the_md1_has_more_keys_than_the_descriptor` | (guard) | bundle `tr(@3/<0;1>/*,sortedmulti_a(2,@0/<0;1>/*,@1/<0;1>/*,@2/<0;1>/*))` with `SEED_0..3` at P `--json` (exit 0); verify-bundle `--descriptor TR_AT2` with `SEED_0..2` at P `--bundle-json` it: exit 1, stdout has `result: mismatch`, stderr has no `panicked` | pass |

The C2 pinned string (`jq -c '{md1,mk1,ms1}'` of R2's `--json` cards, captured at `3deff36b`; sha256 of the line with its newline `9dc7d503bf14308fa09d88a3e5731461bd9ee7032062c69f64386fc5a8b1343f`):

```
{"md1":["md1fq8szzspq3m678pqqxq3ysskp0nq5xg5qxtnchdq4ts6yd7y27rc7zk0lnv0wuvva5gls90exp4l09lgch","md1fq8szzsdmanh0ctue2mua90n7vd8gmwqa9eahwcyewcrrl4r0v9zyzry2k7zprklq2tfqx68jmkprgmkrc","md1fq8szzske2xdhm56zfpssh6nywd49lfvxat5dxxvd5nulu0wmuqswqfxhp60gu782rszqzcnj5wdjd7ngm","md1fq8szzscvmfqwhwqrhzud7u9asynaxppp0uslaga3fzup656vhfg3j96p47d7x4n20ytqs84j7q4zwy92w","md1fq8szz39932tc4qwdc8ccng5mj8g6pm384s85paf9akf3rzemcp82254arxhefurcdtxss2efuuyzykx2s","md1fq8szz3vqgyvgf44dsm9gqpxyeln0c72qyfx4jtd583vwpyrdfm20dudey6eqqd56f82a8zpr5t"],"mk1":[["mk1qpf2cgpqqsp54vyfre9tpzg7f2cgj8nnchdq59cyxkru7xptn82drf3nrdyl8lrmklqyrszf4cwn68836suqsxd5s8thqvmaf5q8d3t8ydj8","mk1qpf2cgppqachr0hp0vpylfsggtly8l28v2ghqw4xn962yv3wsd0n034v6nez6jc49u2s8x6qp3eczm4zx9w7tch97h"],["mk1qpf2cfpqqsp54vyfre9tpzg7f2cgj84cdzxlz9cyxkru7qlxlstslrzdznwgarg8wy7kq7s84yhkexyvt80qyaf2jh5v6f8nd9z6n0eqj789","mk1qpf2cfpp0jnc8s6kdspq33pxk4krv4qqycn87dlregq3y6kfdks793cysd48dfah3hyntyxgefk7ua2fhedxplfjgu"],["mk1qpf2c2pqqsp54vyfre9tpzg7f2cgj83gv3gqv9cyxkru7u3agvslpt8lek8hwxxw6y0amanh0ctue2mua90n7vd8gmwquqm3uqcdpt2j2t3x","mk1qpf2c2ppju7mhvzvhvp3l63hkz3zppj9t0pq3m0s995ke2xdhm56zfpssh6nywd49lfvxa2mg7665xtd4hndya4fey"]],"ms1":["ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f","ms10entrsqplh7lml0alh7lml0alh7lml0als5cclar2zmksh6","ms10entrsqzqgpqyqszqgpqyqszqgpqyqszqqlfm7mep84hunu"]}
```

R5's three signet keys at P (typed `@0`, `@1`, `@2`; pin them as constants):

- `tpubDCChhoz5Qdrkn7Z7KXawq6Ad6r3A4MUkCoVTqeWxfTkA6bHNJ3CHUEtALQdkNeixNz4446PcAmw4WKcj3mV2vb29H7sg9EPzbyCU1y2merw` `73c5da0a`
- `tpubDC44ZFebbFm5ZXnG5Xt8k9PpdSZXUQ4HyuU8e8u5zfutYuu8EW4MLKS54EFTfGYgeqt7P2jEEd1iCF5kSPi7Xrj6EZcsStCcAjPy97DSiLb` `b8688df1`
- `tpubDCs6kWyAq2CsViTz5YR3tKpCQ4kq2xwDmERmF5cGet45CsHAqR8wbQGRin6fzLJgCdrKfYts4ddyTJ7Zo4ocmG1zHK3vw71mh32wj25WmsT` `28645006`

New unit tests:

- `cmd::bundle::self_check_mk1_xpub_binding_tests::self_check_binds_each_card_through_the_typed_to_wire_map`: with
  the module's two-cosigner `distinct_xpub_multisig_bundle()`, the map `[1, 0]` on the unswapped cards fails at
  `mk1_xpub_binding[0]`, and the same map on cards swapped 0 <-> 1 passes. (It does not compile before 3.2; its RED is
  the plants in section 7.)
- `error::tests::bundle_mismatch_names_the_bug_and_the_remedy` (R6): `BundleMismatch { card:
  "self-check[mk1_xpub_binding[0]]", message: "m" }.to_string()` equals `error: bundle mismatch on
  self-check[mk1_xpub_binding[0]]: m; the cards this run wrote do not read back as written (a bug; please report it):
  discard them`, and its `exit_code()` is `exit_code::INTERNAL`.

Edited (signature only; expectations unchanged): the nine `self_check_bundle(..)` unit calls listed in 3.2 gain
`&identity(expected.len())`. Unchanged and still required green (the wrong-binding direction):
`cmd::bundle::self_check_mk1_xpub_binding_tests::self_check_detects_single_mk1_xpub_descriptor_mismatch`,
`::self_check_detects_multi_mk1_xpub_descriptor_mismatch`, `::self_check_detects_multi_cross_slot_card_swap`.

No existing expectation changes. Grep on `3deff36b` finds no test or doc that pins the old hint (`account <N> to
match`, `non-zero BIP-32 account`) other than `error.rs:889` and `65-troubleshooting.md:178`.

## 7. Gate (builder: one run to a file, then grep)

- RED first: commit the nine CLI tests and the two unit tests with no fix (the unit map test may land with 3.2,
  since it does not compile before), run
  `cargo nextest run --locked -p mnemonic-toolkit -j 6 --no-fail-fast -E 'test(cli_placeholder_order_binding) | test(=error::tests::bundle_mismatch_names_the_bug_and_the_remedy)'`
  once to a file and grep it: expect `10 tests run: 3 passed, 7 failed` (the six marked fail plus R6; the two controls and the guard pass). Then GREEN:
  all pass.
- Plants (revert each after): P2, `check_mk1_xpub_binding` by membership only (`*b == want`): expect
  `self_check_binds_each_card_through_the_typed_to_wire_map` and `self_check_detects_multi_cross_slot_card_swap` to
  fail. P3, `typed_to_wire` returns the identity: expect the six CLI tests marked fail to fail. Run `cargo nextest run --locked -p mnemonic-toolkit -j 6 --no-fail-fast -E 'test(cli_placeholder_order_binding) | test(self_check_binds_each_card_through_the_typed_to_wire_map) | test(self_check_detects_multi_cross_slot_card_swap)'` once per plant, to a file.
- `design/fix-tk-bundle-index-red.sh target/debug/mnemonic` on the head: every line equals section 5's GREEN column.
- Full gate, once to a file: `coordinator/scripts/build-gate.sh <worktree> origin/master --no-mutation`
  (`[mnemonic-toolkit]` section; exit 3 alone = pass) plus the manual jobs it does not run:
  `make -C docs/manual audit MNEMONIC_BIN=$PWD/target/debug/mnemonic MD_BIN=md MS_BIN=ms MK_BIN=mk FIXTURES_DIR=$PWD/crates/mnemonic-toolkit/tests/fixtures/wallet_import`,
  `ci/doc-flag-lint.test.sh` (same binaries) and
  `make -C docs/technical-manual lint MNEMONIC_BIN=true MD_BIN=true MS_BIN=true MK_BIN=true`. (CI's technical-manual job also runs `make verify-examples` and the html/pdf builds; they are not part of this gate, recorded only.) Transcripts that need
  unreleased md/mk/ms builds are waived until W4; say which. Failures that are the same on `origin/master` are listed,
  not blocking.

## 8. FOLLOWUPS

No line is added inside the PR. The proposed lines (closing both keys, plus the ruling's two new lines) are in the
coordinator report `agent-reports/fix-tk-bundle-index-1130.md`; they are direct-pushed after the merge.
