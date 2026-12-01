# R4 review: `design/SPEC_verify_nonce.md` (revision 5, 2026-11-28)

Reviewer: independent R4 re-review (opus), 2026-11-28.
Tree: mnemonic-toolkit `claude/project-thread-rxakb2` at `aa9f41e2` (diff `HEAD~1`).
Scope: did the fold fix R3's two Importants and its Minors, and did the new §4.0 table add a
false PASS (a device-added, dropped or changed field carrying free bits that still allows
exit 0), a false FAIL for an honest signer, or a contradiction with §4.1-§8. Not a fresh
audit. Spec not edited.

Authoritative source for honest-signer behaviour: Bitcoin Core `master`, `src/psbt.cpp`
(`PSBTOutput::FromSignatureData` lines 510-531, `RemoveUnnecessaryTransactions` lines
760-790), `src/wallet/wallet.cpp` (line 2004), `src/wallet/scriptpubkeyman.cpp` (line 1481,
`UpdatePSBTOutput`), fetched 2026-11-28.

**Verdict: NOT GREEN. 0 Critical, 2 Important, 3 Minor, 2 Nit.**

## 1. R3 findings: fold status

| R3 | Status | Note |
| --- | --- | --- |
| I1 signatures stripped from the device copy only | **fixed** | §4.0 sets signature fields aside in both copies; operator signatures must reappear unchanged or in the final stack; §8 test added. Surplus-signature edge, M1 |
| I2 honest Core additions / drops | **partly fixed; adds a false PASS (I1) and leaves a false FAIL (I2)** | Table covers input utxos, scripts, taproot input fields, seed / cosigner records; Core's drop rule matches master (per-input `sighash_type` ACP check, psbt.cpp:781) |
| M1 §8 NONE test | fixed (→ 5) | |
| M2 JSON home | fixed (`notes` array) | |
| M3 `unsigned` wording, extra leaf signatures | fixed (`partial-leaf-set`) | residual choice, N2 |
| M4 §6 64 row | fixed | |
| N1 maps as sets | fixed | test added |

## 2. Findings

### I1 (Important). Presence of an accepted addition or drop is itself a free choice, so §4.0 reopens the channel it closes
The table's premise is "bound data fixes its content completely, so it carries no free
bits". That holds for each field's *value*, not for *whether* the device adds or drops it,
and every row is accepted independently per input / output:

- `non_witness_utxo` added on some inputs and not others (one bit per input lacking one);
- `witness_utxo` added or not on inputs that carry `non_witness_utxo` (one bit each);
- `non_witness_utxo` dropped on some inputs and kept on others when the all-v1+ / no-ACP
  condition holds (Core drops from all or none; the spec accepts any subset);
- seed records added for some seed keys, inputs and change outputs and not others;
- `redeem_script` / `witness_script` / `tap_internal_key` / `tap_merkle_root` added or not,
  and `tap_scripts` added for any subset of leaves (each control block is determined,
  the subset is not).

Each pattern passes the table and can exit 0, so a device can signal several bits per run
through the returned PSBT, the same kind of free choice the spec already refuses to call 0
for signing keys (decision 7, `unsigned` → 4) and sighash types (§4.4). Before the fold every
addition was 2, so this is new.
**Fix:** make the pattern determined, not only the values. E.g. accept with 0 only the
operator's PSBT unchanged or one canonical completion (each field kind present at every
position where the spec can determine it and the operator's copy lacks it, or at none;
`non_witness_utxo` dropped from every input or none), any other pattern → 4
(`device-chose-fields`); state the residual (at most one bit per field kind per run, as
`partial-leaf-set` already leaves one) or, if that residual is not acceptable, set 4 on any
addition and say that honest Core then needs the operator to pass a PSBT Core has already
filled (`walletprocesspsbt … sign=false`). Tests: `non_witness_utxo` added to one of two
eligible inputs → 4; dropped from one of two taproot inputs → 4; `tap_scripts` for one of two
leaves → 4.

### I2 (Important). Output `tap_tree` is not in the table, so honest Core with a taproot script-tree change output always exits 2
`PSBTOutput::FromSignatureData` (psbt.cpp:524-526) sets `m_tap_tree` (PSBT_OUT_TAP_TREE)
whenever the wallet's descriptor for that output has scripts, and sets `m_tap_internal_key`
and `m_tap_bip32_paths`; `UpdatePSBTOutput` runs on every output (scriptpubkeyman.cpp:1481).
`tap_tree` falls under "anything else … never: 2", so any md1-style taproot wallet with
leaves gives `device-altered-psbt` on every honest run with change. The table's "added
`tap_internal_key` … passes the §4.3 commitment check" also cannot be applied to such an
output: §4.3 is an input table, and an output has no `tap_merkle_root`, so the tweak needs
the tree.
**Fix:** add an output row: `tap_tree` (with `tap_internal_key`) accepted when the tree's
merkle root and the internal key tweak to the output key in the unsigned transaction's
spk; state §4.3's output analogue (spk from `unsigned_tx` output, redeem / witness script
hash to it). Note that `tap_tree` lists leaves in depth-first order and TapBranch sorts its
children, so sibling order is free even when the root matches: require a canonical order or
give an added `tap_tree` 4 (`record-from-device`). Output seed `tap_key_origins` for leaf
keys are then bound through that tree. Test: Core-shaped change output with a two-leaf tree
→ 0 (or 4, whichever is chosen), tree not matching the output key → 2.

### M1 (Minor). A surplus cosigner signature dropped by an honest finalizer is 2
"must reappear … in its final stack … else 2". Core's MULTISIG step keeps the first
`required` signatures in key order, and the miniscript satisfier picks any satisfying set,
so when the input already held a threshold of cosigner signatures and the device signs and
finalizes, one operator signature (or the seed's) can be left out honestly. R3 asked for "or
a threshold-sufficient subset". Rare (the input was already complete), but say which: 2 by
design, or accepted when the final stack is a valid satisfaction.

### M2 (Minor). §3 "Who supplies what" and §4.2 / §4.3 not updated for device-supplied data
§3 still says every expectation comes from `--unsigned-psbt`; §4.3 says a missing prevout is
2; §4.2 takes records "from `--unsigned-psbt` when given". §4.0 now uses a device-only
`witness_utxo` (with 4) and accepts device-added seed records. Say in §3 that a device value
may be used only under §4.0, in §4.3 that a missing prevout is 2 unless §4.0's
`utxo-from-device` row applies, and in §4.2 whether a verified device-added seed record
becomes a candidate key.

### M3 (Minor). §8 lacks tests for three §4.0 rows
R3's "added seed record at the wrong path → 2" is missing; also `witness_utxo` only from the
device → 4 (`utxo-from-device`), and `non_witness_utxo` dropped with an ACP input → 2.

### N1 (Nit). Preimages → 2 is a deliberate departure from R3; say why
Core never adds preimages (its miniscript satisfier reads them only from the PSBT's own
fields), so refusing them is not a false FAIL for Core. One line in §4.0 keeps a later
round from "fixing" it.

### N2 (Nit). `partial-leaf-set` leaves one bit per seed-internal-key input
Key path only and key path plus every leaf both give 0. Acceptable, but name it alongside
I1's residual so the spec states every bit it leaves open.

## 3. Checked and fine

- R3 I1: both copies stripped; cosigner signatures preserved; the §8 test matches.
- Values in the table are determined where claimed: `non_witness_utxo` by txid,
  `witness_utxo` by `non_witness_utxo.output[vout]`, scripts and taproot input fields by
  §4.3 commitments, input `tap_scripts` by the control block; device-only `witness_utxo` and
  cosigner records are 4, so their free bits never reach 0.
- Core's drop rule as written matches master (per-input `sighash_type` & 0x80, all inputs
  witness v1+).
- Finalized inputs: Core's `FromSignatureData` on a complete input clears only
  `partial_sigs`, `hd_keypaths`, `redeem_script`, `witness_script`; it adds
  `witness_utxo` (`SignPSBTInput`) and `non_witness_utxo` (`FillPSBT`) on finalized inputs
  too, and the table rows are not restricted to non-finalized inputs, so no false FAIL there.
- §6 4-row, JSON `notes`, §6 64 row and §8's new exits agree with §4.0 and §4.2.

## 4. Summary

| ID | Severity | One line |
| --- | --- | --- |
| I1 | Important | Whether a determined field is added or dropped is a free per-input / per-output choice; any pattern exits 0. Require a canonical pattern or 4 |
| I2 | Important | Output `tap_tree` (Core sets it for script-tree change) is 2; add an output row with a merkle-root check and a sibling-order rule |
| M1 | Minor | Surplus cosigner signature dropped by an honest finalizer is 2; decide |
| M2 | Minor | §3 / §4.2 / §4.3 still say expectations only from the operator |
| M3 | Minor | Tests for wrong-path seed record, device-only `witness_utxo`, ACP drop |
| N1-N2 | Nit | Say why preimages are 2; name the `partial-leaf-set` residual bit |
