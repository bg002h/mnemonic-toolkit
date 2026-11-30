# Whole-diff adversarial review: network rule, toolkit units 0, 1, 7, 2, 3, 8a, 8b (toolkit part), 8a-0

Reviewer: Claude Opus 5.5 (claude-opus-5-5), independent context, 2026-11-28.
Diff: mnemonic-toolkit `d72a18b1..00639a56` (branch `claude/project-thread-cbnpjn`, 14 commits, 92 files);
paired mnemonic-gui `fb84503`.
Normative: `design/SPEC_network_rule.md` (A), `design/SPEC_network_rule_tk_rest.md` (B). Plan r2 §7/§9 read.
Binary: `target/debug/mnemonic` was older than `f3033f18` (8a-0), so it was rebuilt at HEAD
(`cargo build --locked`) before any probe. No source file was edited.

## Counts

Critical 0 / Important 2 / Minor 8 / Nit 5.

## What was executed (and passed)

- Every `mnemonic` RED row of Specs A and B (66 rows: R1.*, R7.*, R2.*, R3.*, R8a.*, R8b.1/2/4) run from
  `design/network-rule/fx` with the gate's `$X $T $P $T1 $T2 $X1 $X2 $X1c1`, `mdargs`, `cos`, under
  `MNEMONIC_NETWORK_JSON=1`. Every row's exit equals its "after rc"; every exit-8 row has empty stdout
  and the N10 machine line as the LAST stderr line; texts were compared by eye with §3 (TX-H1/H2/H3/H4/
  H4C/H5/S key and run forms/S-OK/N/T/R, plurals "keys @0 and @1", "jade keys @0, @1 and @2",
  "--cosigner @0's and @1's mk1 cards", N8 short forms of TX-H1 and TX-H3). §5's R1.4 machine line is
  byte-identical.
- `--output FILE` (pre-filled with `KEEP`) on export-wallet (`--descriptor` electrum/bsms,
  `--from-import-json` sparrow) and restore (md1, `--origin`, `--expect-xpub --format electrum`):
  every refusal leaves the file untouched and stdout empty.
- `--accept-coin-type-mismatch` beside a HARD contradiction (R2.4, R3.8, jade_T_0, export tpub at coin
  0, build-descriptor mixed + coin, cc_BTC_T_1, env_t): always exit 8; the SOFT line drops its flag
  sentence.
- Sources read from stdin / `@env:`: `convert --from xpub=-|wif=-|mk1=-`, `addresses --from xpub=-`,
  `derive-child --from xprv=-`, `silent-payment --secret-stdin`, `bundle --slot @0.wif=-|@0.xprv=-`
  (substituted before the check): all refused with the right TX line.
- address-of-xpub variants (key/address agree with each other but not the run; disagree with each
  other; tb1 on regtest; bcrt1 on signet): N8 short forms and "address agreeing with the run prints no
  TX-H3" hold.
- TX-R legs: convert, bundle, derive-child, silent-payment, convert `--to wif` on signet/testnet/regtest
  end with TX-R; mainnet does not print it; nostr never prints it.
- verify-bundle: test mk1 on mainnet (TX-H1 `the mk1 card`), `--slot @0.xpub` mixes (TX-H2 + short
  TX-H1), signet/regtest controls rc 0.
- `tests/cli_network_rule_vectors.rs`: the harness runs 37 rows and the vectors file has exactly 37
  `any`/`mnemonic` rows (V01-V25, V28-V33, V42-V46, V60); it checks ids, exit and class per row; the
  hash pin covers both the vendored and the design copy.
- Tests: the new `cli_network_rule_*` files assert literal §3 strings (no `texts::` from the code under
  test is used in a CLI test); `MNEMONIC_NETWORK_JSON=1` is exercised through the CLI once
  (`cli_network_rule_export_wallet.rs:78`). Every modified pre-existing test file is in the census;
  the deleted test fns (`parse_testnet_path_sets_network_testnet`, `parse_heterogeneous_coin_type_rejected`,
  `parse_testnet_network_inferred_from_coin_type_one` x2, `assert_network_agrees_*`,
  `network_kind_name_renders_two_families`) all test the deleted inference/helper; existing tests were
  strengthened (exact-line stderr, stdout empty), not weakened.
- Rustdoc claim: `RUSTDOCFLAGS="-D warnings" cargo doc -p mnemonic-toolkit --no-deps
  --document-private-items --all-features` gives 49 errors at 48 locations; `git blame` at HEAD puts
  none of the 48 lines in `d72a18b1..00639a56`, and no error is an unresolved link to an item this diff
  deleted (`NetworkMismatch`, `assert_network_agrees`, `network_from_xpub` ...). The claim holds.
- mnemonic-gui `fb84503`: `MNEMONIC_BIN=<HEAD mnemonic> cargo test --test schema_mirror
  mnemonic_schema` passes; the eight verbs match the toolkit's eight flag-carrying verbs.

## Important

### I1. An import envelope's mk1 cards are not a source: a self-contradicting envelope passes (export-wallet regression; bundle emits a wrong-network card, exit 0)

`crates/mnemonic-toolkit/src/wallet_import/json_envelope.rs:422` (`envelope_source`) collects the keys of
`bundle.descriptor` only. The keys the emitters actually use are decoded from `bundle.mk1`
(`envelope_to_resolved_slots`, `cmd/export_wallet.rs:936`), and the old guard that compared those
decoded slots with `bundle.network` (`assert_network_agrees(slot.xpub.network, ...)`, master
`export_wallet.rs:926`) is deleted with nothing in its place. `check_envelope_consistency` compares
mk1 and descriptor keys with `xpub_to_65` (pubkey + chain code, no version), so it does not catch it
either. N1 lists mk1's key version as HARD; Spec A §4.1 row "export-wallet `--from-import-json`,
envelope network against its own keys | rc 2 NetworkMismatch | stays | TX-H4C".

Reproduce (public data): take `design/network-rule/fx/env_x.json` and replace its `bundle.mk1` with
the cards of the same key re-versioned to tpub:

```
TX=<$X re-encoded with version 043587cf>   # tpubDCxX2sYFS5bDkSe5GKKYHjBW7tgy...
mnemonic bundle --template bip84 --slot "@0.xpub=$TX" --slot @0.fingerprint=73c5da0a \
  --slot @0.path=m/84h/0h/0h --network testnet --accept-coin-type-mismatch --json > b.json
# splice b.json's mk1 into a copy of env_x.json -> env_x_tmk.json
mnemonic export-wallet --from-import-json env_x_tmk.json --format electrum      # rc 0 (master: rc 2)
mnemonic bundle --import-json env_x_tmk.json --network mainnet --json          # rc 0, "network":"mainnet", mk1 = the tpub cards
```

The export's addresses happen to be right (same key data, re-versioned to the run), so no funds move
to a wrong address here, but a refusal the spec says "stays" is gone, and `bundle --import-json`
writes a mainnet bundle whose mk1 cards are test-network cards (a kept artifact of the wrong network
at exit 0; master did not check this either, but I-7/A16 put this arm under N4).

Fix: in `envelope_source`, decode `bundle.mk1` (best effort, as the verb does) and add each card as a
`SectionKey { section: "bundle.mk1", key: mk1_key_source(...) }` (its own coin included), so a card
of the other class than `bundle.network` is TX-H4C and a card agreeing with the statement but not the
run falls under TX-H4. Add a leg to `nr1_export_wallet_import_json_contradicts_itself` and to the
bundle `--import-json` plan test with the spliced envelope.

### I2. import-wallet with several ParsedImports breaks N8: SOFT before HARD, and a SOFT line names the flag on a HARD refusal

`crates/mnemonic-toolkit/src/cmd/import_wallet.rs:1318-1333` evaluates each ParsedImport separately
and concatenates the lines. With a Bitcoin Core blob whose entry 0 is an xpub at coin 1 (SOFT) and
entry 1 a tpub (HARD on a mainnet run):

```
# core2.json: descriptors[0] = wpkh([b8688df1/84'/1'/0']xpub6FQya7zG...), descriptors[1] = wpkh([704c7836/84'/1'/0']tpubDEgS9fUE...)  (checksummed)
mnemonic import-wallet --blob core2.json --json      # rc 8
error: network mismatch (coin type): key @0's path m/84h/1h/0h ... To use this key as it is, add --accept-coin-type-mismatch: ...
error: network mismatch: key @0 is a test-network key (tpub), but this run is on mainnet (no --network given). ...
{"kind":"network_mismatch","class":"hard","contradictions":[{"class":"soft",...},{"class":"hard",...}]}
```

N8: "HARD before SOFT ... When any HARD contradiction is printed, every SOFT line drops its last
sentence". Here the SOFT line comes first and tells the user the flag passes a run it cannot pass;
the machine line's contradictions are out of order too; and two different keys are both `key @0`.
Tests miss it because every fixture is one ParsedImport.

Fix: evaluate once over the union (`Input.sources` = every ParsedImport's sources, `<who>` numbered
across the blob, or prefixed per entry, e.g. `descriptors[1] key @0`, a reading to record in §9), or at
least re-render: collect all lines, stable-sort HARD (by text-id order) before SOFT, and re-render
the SOFT groups with `flag = false` when any HARD line exists. Add a two-entry fixture leg.

## Minor

### M1. bundle `--descriptor` @N: a placeholder origin coin that disagrees with its slot key and the run prints the run form

`crates/mnemonic-toolkit/src/cmd/bundle.rs:420-437` adds each `@N` origin as `Source::Coin` (no key),
even when `--slot @N.xpub=` supplies the key. `mnemonic bundle --descriptor
"wpkh([73c5da0a/84h/0h/0h]@0/<0;1>/*)" --slot "@0.xpub=$T" --network testnet` prints the run form with
`b = this run`. N8: "A coin type that disagrees with both its own key's version and the run (the key
agrees with the run) ... prints one TX-S in its key-version form, whose machine-line b is that key; the
run form is only for a coin type with no key version of its own". Fix: when slot `@N` has an xpub
source, push the coin into that `KeySource.coins` (`PathWho::Named(key @N)`), as restore does for md1
slots.

### M2. `coin_of_path` reads a coin from paths outside N1's shape

`crates/mnemonic-toolkit/src/network_rule.rs:527-541` requires only `purpose'` and `coin'`. N1's shape
is `purpose'/coin'/account'...`; "every other path ... is no source: no check, no warning". `export-wallet
--descriptor "wpkh([73c5da0a/84h/1h]$X/<0;1>/*)"` and `convert --from phrase=... --to xpub --path m/84h/1h`
both refuse (exit 8, TX-S). Safe direction and overridable, but not the spec. Fix: also require
`steps.get(2)` to be `Hardened`; add a unit case (`m/84h/1h`, `m/84h/1h/0`) to `coin_of_path_shapes`.

### M3. TX-R is not the last stderr line when the mlock summary prints

`crates/mnemonic-toolkit/src/cli.rs:268-277` prints TX-R before `finish_exit`, which prints
`mlock::report_at_exit()` (`cli.rs:328`). N12: TX-R is "the last line of the run on stderr (after every
other line, advisories included)". The §9 note keeps a stdout write-error line last (T6), which is a
reasonable reading, but the mlock summary has no such standing. Fix: split `finish_exit` so the order
is write-error line (if any), mlock summary, then TX-R; or record the reading in the spec owner's
FOLLOWUP (`netrule-tk-readings-for-spec-owner` names only the write-error case).

### M4. TX-S key form with "make the md1 card again" is not a §3 text (A13)

`network_rule.rs:860-866` substitutes "If the path is a mistake, make the md1 card again at the
<kclass> path (coin type <c2>h)." when the coin is an md1 slot's (restore md1 + `--cosigner`,
verify-bundle). §3's key form says "export the key again"; the card form is "mr only" with a different
sentence. Declared (plan A13, FOLLOWUP `netrule-tk-a12-a14-spec-owner`); keep that FOLLOWUP open and do
not treat these literals as settled until the spec owner rules.

### M5. mnemonic-gui `fb84503` turns its schema-mirror CI red until the pin bump; the FOLLOWUP says the opposite

`.github/workflows/schema-mirror.yml` installs the toolkit at `pinned-upstream.toml` `tag =
"mnemonic-toolkit-v0.107.1"`, which has no `--accept-coin-type-mismatch`; `assert_schema_matches_help`
(`tests/schema_mirror.rs:110-119`) fails on "only in schema" for the eight verbs. The commit itself is
correct and minimal (eight verbs, GUI-managed via `is_gui_managed_flag`, pinned by
`nr8f_schema_flag_gui_managed`; passes against the HEAD binary), but FOLLOWUP
`netrule-tk-gui-mirror-pair` ("schema_mirror stays green until the pin bump") is inverted. Fix: land
`fb84503` in the same GUI PR as the toolkit pin bump (both `pinned-upstream.toml` and `Cargo.toml`
per the GUI's two-couplings hazard) and correct the FOLLOWUP text. Also, the GUI's `--origin` help
("for keyless single-sig template restore") is stale if 8a-0 is kept.

### M6. `MNEMONIC_NETWORK_JSON` is documented nowhere in the manual

`grep -rn MNEMONIC_NETWORK_JSON docs/` is empty. N10's line is a public contract (mnemonic-gui keys
off it). Fix: one sentence under the 41-mnemonic exit table's `8` row.

### M7. Step 8a-0 is a behaviour change on unruled ground

`cmd/restore.rs:602-617`: `restore --from phrase=... --origin m/84h/0h/1h` (no `--template`) now exits 2;
before, `--origin` was silently ignored and the four default wallets printed (which was itself a
silent wrong output, so the change is defensible). It is its own commit (`f3033f18`) with FOLLOWUP
`netrule-tk-8a0-ruling`; keep it revertable and do not merge the branch until Brian rules. The two new
ModeViolation texts are inconsistent (`--origin requires ...` vs `restore: --origin gives ...`).

### M8. Coldcard sections are compared in name order, not the file's key order

`cmd/import_wallet.rs:301-311` sorts section names (`names.sort()`). Spec A §3 TX-H4C: "every section
object of the file that holds an xpub is compared with chain, in the file's key order". It only
changes the order of the merged `<section>` list ("its bip44, bip48_1 and bip84 keys"). Fix: iterate
the file's order (serde_json `preserve_order`, or a raw-JSON key scan), or record the reading (plan M-6
says "by name") for the spec owner.

## Nit

- N1. Displaced doc comments: in `error.rs:283-290` the `NostrKeyParse` doc ("A nostr key ... failed to
  decode") now heads `NetworkRule`, and `NostrKeyParse` has none; in `json_envelope.rs:413-422` the
  `cli_network_from_str` doc now heads `envelope_source`. Move each block back to its item.
- N2. `export-wallet --template bip84 --slot "@0.xpub= $T"` (unparseable slot) prints TX-N, then
  `error: base58check decode`: a no-source warning on a run that fails for another reason. Harmless;
  could run the rule after `resolve_slots` succeeds, or skip TX-N when a typed slot key did not parse.
- N3. `convert --from xpub=$X --to xpub --xpub-prefix zpub` (no `--network`) still refuses with
  "requires explicit --network (cannot infer mainnet ...)" (`convert.rs:508`), which reads against D1
  ("no --network means mainnet"). Pre-existing and outside §4.1's rows; worth a FOLLOWUP.
- N4. `<file>` for stdin is `the blob on stdin` / `the envelope on stdin`; §3 says "the path as given"
  (`-`). Reasonable reading, recorded in §9; fine.
- N5. `verify-bundle --slot @0.xpub=$T` + a test mk1 merges as "the mk1 card and --slot @0.xpub are
  test-network keys" (mk1 listed first though typed after); "input order" is ambiguous here.

## Deviations (plan §9) assessed

- Unit 3 deleting `ImportWalletNetworkClassMismatch` / `assert_slots_network_agrees` early: justified
  (Spec A §11 unit 0, "until the unit that owns their arm").
- Jade `<who>` built in `import_wallet.rs`: same texts; fine.
- Electrum null-derivation synthesized path passed to the rule: agrees with its key by construction;
  harmless.
- convert `reads_kept = false`: no network-dependent output from fingerprint/path/address inputs; fine.
- WIF check before the wif->xpub advisory, nostr TX-N after the class advisory (B says "key advisory,
  then TX-N"): fine.
- TX-R before a write error: fine for T6; see M3 for the mlock summary.
- silent-payment `<who>` = `--secret`: fine (§3 has no entry).
- `CosignerSpec` kept as an unreachable library invariant: every CLI path probed (`bundle`/`verify-bundle
  --slot @N.xpub=`) is refused first with TX-H1; fine.
- bundle `--descriptor` @N origins as coin sources: right to add them (closes a regtest/coin-0 hole), but
  see M1 for the form.
- 8a-0: see M7.
- R2-M1 (`tx_v_applies` strips `[i]`), R1-I1 (BSMS audit on the run network after the check): built and
  tested; fine.
