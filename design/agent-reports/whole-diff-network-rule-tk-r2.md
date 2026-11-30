# Whole-diff review r2: network rule (toolkit) fold re-review

Scope: the fold `00639a56..89e3e39a` (toolkit `5fc2a3ce`, `89e3e39a`) and
mnemonic-gui `bc4259b`. I checked it against the r1 report
(`whole-diff-network-rule-tk.md`) and the plan's §9 section "Whole-diff review
fold".

- **Binary:** `target/debug/mnemonic` rebuilt at `89e3e39a`. The r1 repros were
  re-run against it.
- **Not re-run:** the full suite. The gate reported 4566 passed, with fmt,
  clippy and the spec gate clean.
- **Test data:** the public BIP-39 test phrase "abandon ... about" only,
  passed through `--from phrase=-`.

**Verdict: GREEN.** Counts: Critical 0 / Important 0 / Minor 1 / Nit 3. None of
the four findings is new funds risk; all are wording or doc placement.

## Disposition check (r1 findings)

| r1 | Status | Evidence |
|----|--------|----------|
| I1 | Fixed | `export-wallet --from-import-json fx/env_x_tmk.json --format electrum` exits 8 with TX-H4C: "... says mainnet, but its bundle.mk1 key is a test-network key (tpub)". `bundle --import-json` behaves the same with `--network mainnet` and with `--network testnet`: TX-H4C only, which is correct because no `--network` repairs a file that contradicts itself. The control `env_x.json` exits 0. |
| I2 | Fixed | `import-wallet --blob fx/core2.json --json` exits 8. It prints TX-H2 (key @0 main vs key @1 test), then the short TX-H1, then SOFT without its flag sentence. That is N8 order. `--select-descriptor 0` still refuses, because the check runs before selection. |
| M1 | Fixed | `bundle --descriptor "wpkh([73c5da0a/84h/0h/0h]@0/<0;1>/*)" --slot @0.xpub=<tpub> --network testnet` now prints the key form: "--slot @0.xpub's path m/84h/0h/0h is a mainnet path ..., but --slot @0.xpub is a test-network key (tpub) ... export the key again". |
| M2 | Fixed | `[73c5da0a/84h/1h]` and `[73c5da0a/84h/1h/0]` with an xpub exit 0, so no coin is read from them. `[73c5da0a/84h/1h/0h]` still gives TX-S. Unit cases were added. |
| M3 | Fixed | `cli.rs` pushes TX-R into the trailer, which prints after `finish_exit`. `r4_bundle_dev_full_exits_1` now expects TX-R last and the write-error line second to last. That matches N12. The earlier "last line W" from FIX-tk-stdout-write-errors R4 is recorded as a reading in `netrule-tk-readings-for-spec-owner`. Acceptable. |
| M4 | Deferred, by design | Stays with the spec owner (`netrule-tk-a12-a14-spec-owner`). |
| M5 | Fixed | The FOLLOWUP `netrule-tk-gui-mirror-pair` is rewritten: the GUI commit turns schema-mirror CI red against v0.107.1, so it must land with the toolkit pin bump, moving `pinned-upstream.toml` and `Cargo.toml`/`Cargo.lock` together. `bc4259b` updates the `restore --origin` help to the 8a-0 ruling. |
| M6 | Fixed | `41-mnemonic.md` documents `MNEMONIC_NETWORK_JSON=1` after the exit-code table, with an example line. |
| M7 | Fixed (ruled) | Brian ruled "Honour --origin". The `--account` refusal lost its "restore: " prefix. Purpose inference was checked; results are below. |
| M8 | Fixed | `fx/cc_BTC_T_order.json` (bip84 before bip44 in the file) prints "its bip84 and bip44 keys", which is file order. |
| N1 | Fixed | The `NostrKeyParse` and `cli_network_from_str` doc comments are back on their own items. One new doc comment is displaced by the fold (Nit A below). |

## `--origin` purpose inference (restore.rs `template_of_origin`)

Runs with `--from phrase=-`:

- **Accepted, and the type follows the purpose:**
  - `m/84h/0h/1h` derives bip84 at account 1. The xpub is identical to `--template bip84 --account 1`.
  - `m/49h/0h/0h` gives `sh(wpkh(..))`.
  - `m/86h/0h/0h` gives `tr(..)`.
  - The spellings `m/84'/0'/0'` and `84h/0h/0h` both work.
- **Refused with exit 2** ("--origin names no single-sig type ..."): `m/45h/...`, `m/48h/0h/0h/2h` and the unhardened `m/84/0h/0h`.
- **Coin check still fires:** `m/84h/1h/0h` with no `--network` exits 8 with the run-form TX-S. With `--network testnet` it exits 0 and gives a tpub.
- **The inferred template feeds the later checks:**
  - `--expect-xpub` without `--template`: a match exits 0, a mismatch exits 4.
  - `--format descriptor` without `--template` emits one descriptor.
- **Not touched by inference:** `--md1` routes return before this code (restore.rs:540-571), so template completion is unchanged.
- **Pre-existing, not new:** `--origin m/84h/0h/0h --template bip44` emits `pkh` at an 84' path. An explicit template already won before the fold, so the fold did not introduce this. A purpose-vs-template cross-check would be a separate ruling.

## New-defect hunt (watched areas)

- **I1 card rule.**
  - Card i is matched to descriptor key @i by placeholder index. `envelope_to_resolved_slots` uses the same index.
  - A same-class card is skipped even when its own path carries a different coin. That is consistent: `envelope_to_resolved_slots` takes the emitted origin from the envelope's descriptor origin, not from the card (json_envelope.rs:351-356). So the descriptor key's coin is the coin that reaches the output.
  - A card of the other class has its coin cleared, so one coin is not read twice. TX-H4C/H2 still fires on the class.
  - A card that does not decode is left to the emitter's own refusal.
  - No false-accept path found.
- **I2 cross-entry TX-H2.** This is the literal N4 reading ("any two of {run, HARD sources}"), and it stays an exit-8 refusal. See Minor A.
- **TX-R after finish_exit.** It is still the last line, after the mlock summary. The machine line goes in the same trailer.

## Findings

### Minor A. Cross-entry TX-H2 wording for a multi-wallet blob

- **Where:** `crates/mnemonic-toolkit/src/cmd/import_wallet.rs` (`import_network_sources(.., first)` and the single evaluation).
- **Repro:** `mnemonic import-wallet --blob design/network-rule/fx/core2.json --json`.
- **Problem 1, the remedy text.** TX-H2 tells the user "Every key of one wallet is for one network", but the two keys belong to two different descriptors.
- **Problem 2, the numbering.** Key indices run on across entries, so "key @1" is entry 1's first key, while that entry's own descriptor calls it @0.
- **Severity:** funds-safe, since the run is still refused with exit 8. The reading is already filed in `netrule-tk-readings-for-spec-owner`.
- **Fix (spec owner):** either
  - name the entry in the `<who>` (for example "entry 1's key @0"), or
  - give a cross-entry variant of the TX-H2 remedy.

### Nit A. The fold displaced `run`'s doc comment

- **Where:** `crates/mnemonic-toolkit/src/cmd/restore.rs:496`.
- **Problem:** `/// Run \`mnemonic restore\`.` now opens `template_of_origin`'s doc comment, and `pub fn run` has none. This is the same class as r1 N1. The rustdoc gate does not catch it.
- **Fix:** move the new function and its doc above that line.

### Nit B. An unparseable `--origin` gets the purpose error

- **Repro:** `restore --from phrase=- --origin m/84H/0H/0H`.
- **Problem:** without `--template` it reports "--origin names no single-sig type (its purpose is not 44h ...)". With `--template bip84` it reports "invalid child number format". Both refuse, but the first message is misleading.
- **Fix:** in `template_of_origin`, return the parse error rather than `None`.

### Nit C. `--format` / `--expect-xpub` help still says a template is required

- **Where:** restore's clap help for `--format` ("REQUIRES a single `--template` ... no `--template` → exit 2") and the `--expect-xpub` message.
- **Problem:** neither mentions that `--origin` now supplies the type. Behaviour is correct.
- **Fix:** add "(or an `--origin` whose purpose names one)".
