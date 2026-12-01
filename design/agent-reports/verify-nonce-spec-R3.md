# R3 review: `design/SPEC_verify_nonce.md` (revision 4, 2026-11-28)

Reviewer: independent R3 re-review (opus), 2026-11-28.
Tree: mnemonic-toolkit `claude/project-thread-rxakb2` at `05878e5c`.
Scope: did the fold fix R2's three Importants, and did it add a defect (a false PASS, a
false FAIL that keeps an honest device from ever exiting 0, a contradiction between
sections, or something unbuildable with the vendored crates). Not a fresh audit. Spec not
edited.

Authoritative source checked for honest-device behaviour: Bitcoin Core `master`
`src/psbt.cpp` (`SignPSBTInput`, `PSBTInput::FromSignatureData`,
`RemoveUnnecessaryTransactions`), `src/wallet/wallet.cpp` (`CWallet::FillPSBT`),
`src/wallet/scriptpubkeyman.cpp` (`UpdatePSBTOutput` call), fetched 2026-11-28.

**Verdict: NOT GREEN. 0 Critical, 2 Important, 4 Minor, 1 Nit.**

## 1. R2 findings: fold status

| R2 | Status | Note |
| --- | --- | --- |
| I1 §3b exits 0 | **fixed** | §3b sets 4 (`expectations-from-device`) on every run; §6 4-row, §7 scope sentence and §8 test agree. One stale §8 line, M1 |
| I2 added fields / foreign signatures | **fixed for the false PASS, but the fold adds two false FAILs** (I1, I2 below) | Pair-for-pair comparison over globals, inputs, outputs, unknown and proprietary; `unexpected-signature` for an unbound or unverified foreign signature; `unexpected-witness-data` for extra stack data and an unrequested annex. No false PASS found through the new rule |
| I3 signing set | **fixed** | Per-input set (ECDSA operands; taproot key path when the internal key is the seed's, else every (seed key, leaf) operand pair), `--input` scope, `path-not-requested`, tests. §5's `unsigned` row still uses the old wording (M3) |

R2 Minors: M1 (Q from P) fixed; M2 (64) fixed in §3 and §8, but the §6 64 row does not
list it (M4); M3 (failed signatures do not vote) fixed; M4 (fields named) fixed. N1, N2 fixed.

## 2. Findings

### I1 (Important). Signatures already in the operator's PSBT make every second-signer run exit 2
§3 removes the signature fields from *the device's copy* only, then requires pair-for-pair
equality, and permits `partial_sigs` / `tap_*_sigs` removal only on finalized inputs. An
operator PSBT that already carries a cosigner's `partial_sigs` or `tap_script_sigs` (any
k-of-n where the seed is not the first signer) therefore always differs: the unsigned
copy holds a pair the stripped device copy lacks, `device-altered-psbt`, 2. Core keeps
such signatures (`FromSignatureData` inserts into `partial_sigs`; `SignPSBTInput` returns
early on an already-signed input), so this is a normal honest run that can never pass.
The test R2 asked for ("valid cosigner `partial_sigs` already in the unsigned PSBT →
`not-this-seed`, exit unaffected") was not added; it would have caught this.
**Fix:** strip the signature fields from both copies before the comparison, and add a
separate rule: every signature pair in the unsigned PSBT must appear unchanged in the
device PSBT, unless that input is finalized (then the final stack must contain it, or a
threshold-sufficient subset; dropping one the stack needed is 2). Add the R2 test, plus
"cosigner signature in the unsigned PSBT removed by a non-finalizing device → 2".

### I2 (Important). Honest Bitcoin Core adds and drops PSBT fields, so pair-for-pair refuses ordinary `walletprocesspsbt` runs
From the Core source above, for inputs and outputs it knows, `walletprocesspsbt`
(defaults `bip32derivs=true`, `finalize=true`):
- adds `non_witness_utxo` to every owned unsigned input that lacks one
  (`CWallet::FillPSBT`, "If we have no utxo, grab it from the wallet");
- adds `witness_utxo` whenever it produced a witness signature (`SignPSBTInput`,
  `input.witness_utxo = utxo`);
- on non-finalized inputs, fills `bip32_derivation`, `redeem_script`, `witness_script`,
  `tap_internal_key`, `tap_merkle_root`, `tap_scripts`, `tap_key_origins` and the hash
  preimages where absent (`FromSignatureData`), and fills output derivations, redeem and
  witness scripts (`UpdatePSBTOutput`);
- then drops `non_witness_utxo` from every input when all inputs are witness v1+ and none
  is ANYONECANPAY (`RemoveUnnecessaryTransactions`), on non-finalized inputs too.

So an operator PSBT with only `witness_utxo` on a segwit v0 input (the common shape from
BDK / Sparrow-built PSBTs), or without records Core can fill, or with `non_witness_utxo` on
an all-taproot spend, gives `device-altered-psbt` (2) on every honest Core run. HWI-mediated
hardware signers mostly add only signatures, but the rule cannot rely on that.

The allowance must keep the property that matters: a field the device adds or drops is
acceptable only when its content is fully determined by data already bound, so it
carries no free bits.
**Fix:** in §3, replace "anything added ... is 2" with a table:
- added `non_witness_utxo`: must hash to the input's prevout txid (and agree with any
  `witness_utxo`); allowed;
- added `witness_utxo`: must equal `non_witness_utxo.output[vout]` from either copy;
  allowed;
- removed `non_witness_utxo`: allowed only when Core's rule holds for the whole PSBT
  (every input's `witness_utxo` is witness v1+, none with an ANYONECANPAY `sighash_type`);
  any other removal of a non-signature field from a non-finalized input is 2 (it is a bit
  per field otherwise);
- added `redeem_script` / `witness_script` / `tap_internal_key` / `tap_merkle_root` /
  `tap_scripts`: allowed when §4.3's binding holds for them (hash or control-block
  commitment to the spk), else 2;
- added hash preimages: allowed when the preimage hashes to the key;
- added `bip32_derivation` / `tap_key_origins` (inputs and outputs) under the seed's
  fingerprint: the key must equal the seed's derivation at that path and must be bound to
  that input's or output's script (§4.3 for inputs; for outputs, the same table against the
  output's spk), else 2; under another fingerprint: listed and UNVERIFIED (4,
  `device-added-records`), because its fingerprint and path are not checkable;
- anything else added (unknown, proprietary, global xpub, version): 2 as now.
Expectations still come only from `--unsigned-psbt`; a device-added field may be used for
binding only where the commitment check makes it determined. Tests: Core-shaped device PSBT
adding `non_witness_utxo` and `witness_utxo` → 0; added seed record at the wrong path → 2;
added cosigner record → 4; `non_witness_utxo` dropped on an all-taproot PSBT → 0, dropped
with a segwit v0 input present → 2.

### M1 (Minor). §8 line 387 still expects 1 for the §3b NONE case
"device PSBT whose `sighash_type` says NONE ..., no `--unsigned-psbt` → not 0 (1)". Under
the I1 fold the run also sets 4, so the exit is 5. Change to "→ 5 (1 + 4)".

### M2 (Minor). `expectations-from-device` has no JSON home
§3b says the line appears "in the report and JSON", but §6's JSON shape has no field for
it. Add e.g. `"mode": "expectations-from-device" | "unsigned-psbt"` (or a run-level
`reasons` array) and say which.

### M3 (Minor). §5's `unsigned` row and `path-not-requested` classification
§5 still says "a seed key the unsigned PSBT says should sign"; point it at §4.2's signing
set. Separately, an honest signer such as BDK with `try_finalize = false` signs the key
path and every leaf it holds a key for (default `TapLeavesOptions::All`); each extra
script-path signature is then `mismatch` (1), i.e. "NO", for a valid zero-aux signature.
Adding them is a free choice, so not 0 is right, but it is the same kind of choice as
`unsigned`: report extra script-path signatures that each `match` as UNVERIFIED (4,
`path-not-requested`) unless every (seed key, leaf) pair is signed (then no choice was
made), and keep 1 for a non-matching one.

### M4 (Minor). §6's 64 row omits `--signed-tx` without `--unsigned-psbt`
§3 and §8 now say 64; add it to the §6 64 row so the three agree.

### N1 (Nit). Say "pair for pair" compares sets, not byte order
Core re-serializes maps in its own key order. State that each map is compared as a set of
(key, value) pairs (or via the parsed `psbt::Input` / `Output` structs, which derive
`PartialEq` in bitcoin 0.32, plus the raw walk for `unknown` / `proprietary`), not as a byte
sequence.

## 3. Checked and fine

- No false PASS through the new rules: a device-added signature under a non-seed key is
  accepted only when the key is a bound `CHECKSIG*` operand and the signature verifies
  (the device cannot forge it); a `tap_key_sig` under a non-seed internal key is
  `unexpected-signature`; extra stack elements and an unrequested annex are 2.
- Finalized inputs: Core's finalizer clears only `partial_sigs`, `hd_keypaths`,
  `redeem_script`, `witness_script` and keeps the taproot fields; the §3 allowance permits
  removal, so keeping is equal and passes.
- §3b → 4, §6 4-row and §7's scoped sentence are consistent; the signing set, `--input`
  scope and the new §8 tests agree with §4.2 and §5.
- Buildable: the hand-written key-value walk is sufficient for both the raw taproot bytes
  and the unknown / proprietary comparison; nothing new needs a non-public crate item.

## 4. Summary

| ID | Severity | One line |
| --- | --- | --- |
| I1 | Important | Signatures stripped from the device copy only: any operator PSBT holding a cosigner signature exits 2 |
| I2 | Important | Honest Core adds `non_witness_utxo` / `witness_utxo` / records / scripts and drops `non_witness_utxo`; allow additions only when determined by bound data, cosigner records → 4 |
| M1-M4 | Minor | §8 NONE test exit 5; JSON field for `expectations-from-device`; §5 `unsigned` wording and extra matching script-path signatures → 4; §6 64 row |
| N1 | Nit | compare maps as sets |
