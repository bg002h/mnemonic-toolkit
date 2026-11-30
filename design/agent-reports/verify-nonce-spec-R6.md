# R6 review: `design/SPEC_verify_nonce.md` (revision 7, 2026-11-28)

Reviewer: independent R6 re-review (opus), 2026-11-28.
Tree: mnemonic-toolkit `claude/project-thread-rxakb2` at `e9199155` (diff `HEAD~1`).
Scope: did the fold fix R5's two Importants and its Minors, and did it introduce a new
false PASS, a false FAIL for an honest signer (Core `walletprocesspsbt`, BDK, typical
hardware wallets) or a contradiction. Not a fresh audit. Residual one-bit-per-run choices
that §7 names are accepted by design. Spec not edited.

Sources fetched 2026-11-28: Bitcoin Core `master` `src/psbt.cpp`
(`PSBTInput::FromSignatureData` 354-369, `PSBTOutput::FromSignatureData` 510-531) and
`src/script/sign.cpp` (`ProduceSignature`, 755-768); `bitcoindevkit/bdk_wallet` `master`
`src/wallet/mod.rs` (`sign` 1955-1956, `finalize_psbt` 2066, `try_finalize_psbt_with`
2087-2177) and `src/wallet/signer.rs` (`try_finalize: true` default, 908);
`rust-bitcoin/rust-miniscript` `master` `src/psbt/finalizer.rs` (`finalize_input`
407-428).

**Verdict: NOT GREEN. 0 Critical, 3 Important, 2 Minor, 1 Nit.**

## 1. R5 findings: fold status

| R5 | Status | Note |
| --- | --- | --- |
| I1 finalizer removal subsets | **mostly fixed**: arbitrary subsets now 4 (`finalizer-pattern`); finalize all-or-none (`finalize-pattern`); §7 names a per-run bit. But the shape is not held uniform across inputs (I1 below) | |
| I2 output `redeem_script` / `witness_script` | **fixed for P2WSH, P2SH-P2WSH and bare P2SH multisig**; the added binding parenthetical false-FAILs P2SH-P2WPKH change (I2 below) | |
| M1 §4.2 candidate records | fixed ("plus device additions §4.0 accepted"); consistent with the seed-record row, which already requires re-derivation | |
| M2 output `tap_internal_key` without `tap_tree` | fixed (empty merkle root; test added) | |
| N1 MuSig2 participants | fixed | |

Core's own pattern is reproduced exactly by the new row: on a complete input Core clears
`partial_sigs`, `hd_keypaths`, `redeem_script`, `witness_script` and returns
(psbt.cpp:356-367), keeping `sighash_type` and every taproot field. BDK's current
finalizer matches the "full clear" shape as defined (keeps UTXOs, finals, `unknown`,
`proprietary`; mod.rs:2140-2156). Core and BDK both attempt every input, so all-or-none
finalizing holds for them.

## 2. Findings

### I1 (Important). The removal shape is chosen per finalized input, not per run: one free bit per such input at exit 0, contradicting §7
The row reads "no 4 only for one of two exact patterns" per finalized input; nothing
requires the same pattern on every finalized input of the run. The two shapes differ on
every taproot input (full clear removes `tap_internal_key`, `tap_key_origins`,
`tap_merkle_root`, `tap_scripts`; Core keeps them) and on every input carrying
`sighash_type` (which §4.4 makes the operator's normal way to state the requested type).
So on an N-input taproot spend the device picks full-clear or Core-shape independently per
input and every one of the 2^N patterns exits 0. §7 says the residual is "a device
choosing per run between the two removal shapes … a bit per run", which the §4.0 row does
not enforce: §4.0 and §7 disagree, and the actual residual is the per-input class R5 I1
closed. No honest finalizer mixes shapes within one PSBT.
**Fix:** in the row, "the same one of the two patterns on every finalized input where
they differ; a mix gets 4 (`finalizer-pattern`)". Test: two finalized taproot inputs,
one Core-shape and one full clear → 4.

### I2 (Important). The new output-script row false-FAILs Core on every P2SH-P2WPKH (BIP 49) change output
`ProduceSignature` sets `sigdata.redeem_script = subscript` for every P2SH spk,
including `sh(wpkh)` where the subscript is the P2WPKH program (sign.cpp:760-766);
`UpdatePSBTOutput` → `PSBTOutput::FromSignatureData` copies it and the key into
`redeem_script` and `hd_keypaths` (psbt.cpp:512-520). The fold's row accepts the script
(it hashes to the spk) but then says "an output seed record is then bound through it
(the key is a `CHECKSIG*` operand)". In `0014<hash160(key)>` the key is not a
`CHECKSIG*` operand, so the added seed record fails "bound to the … output's script" and
falls to 2. md1 supports `sh(wpkh)` and §4.3 / §8 treat P2SH-P2WPKH as in scope, so an
honest Core signing a BIP 49 wallet with change exits 2 on every run.
**Fix:** bind the output record as §4.3 binds an input of the same type: `CHECKSIG*`
operand of the witness / redeem script for P2SH, P2WSH and P2SH-P2WSH; redeem script equal
to P2WPKH of the key for P2SH-P2WPKH. Test: Core-shaped `sh(wpkh)` change with added
`redeem_script` and seed `bip32_derivation` → 4.

### I3 (Important). BDK's default `sign` removes output records on finalization: 2 for an honest BDK signer
`Wallet::sign` with `SignOptions::default()` (`try_finalize: true`, signer.rs:908) calls
`finalize_psbt` (mod.rs:1955-1956), which runs `try_finalize_psbt_with(psbt, true)` and,
once every input is finalized, clears `bip32_derivation` and `tap_key_origins` on every
output (mod.rs:2170-2175). The removal rows cover only inputs, so the dropped output
records fall to "anything else … never: 2". Any operator PSBT whose change output carries
records (the common case: coordinators add them so the device can recognise change)
therefore exits 2 when the device is BDK. This predates the fold, but it sits in the
finalizer allowance the fold rewrote, and BDK is a named honest signer.
**Fix:** treat it as part of the finalize shape: when every input is finalized, the
device may remove all output `bip32_derivation` / `tap_key_origins` or none; partial
removal, or removal when not every input is finalized, gets 4 (`finalizer-pattern`).
Extend §7's per-run bit to "and whether output records are cleared". Test: all inputs
finalized with BIP 174 full clear and output records cleared → no 4; one output's records
cleared and another's kept → 4.

### M1 (Minor). "Complete input" is undefined
`finalize-pattern` turns on which inputs are "complete". Say whose judgment: e.g. "an
input whose signatures in the device's PSBT (with the operator's scripts and preimages)
form a valid satisfaction". Where Core cannot build a satisfaction the verifier can
(missing script in its provider), the result is a false 4, not a 2, so this is wording.

### M2 (Minor). rust-miniscript's finalizer clears `unknown` / `proprietary`
`finalize_input` (finalizer.rs:422-427) rebuilds the input from the UTXOs and finals
only, dropping `unknown` and `proprietary`. That is neither defined shape; removal of
those pairs is "anything else": 2. Narrow (only when the operator's PSBT carries such
input pairs, and current BDK keeps them), but a rust-miniscript finalizer (`finalize_mut`)
is honest. Either accept "full clear including unknown/proprietary" as a third shape under
I1's uniformity rule, or give it 4.

### N1 (Nit). Nested P2SH-P2WSH output wording
"it hashes to the operator's output spk (… P2SH-P2WSH)" is singular; for the nested case
say the witness script hashes to the redeem script's program and the redeem script to
the spk, as §4.3 does.

## 3. Checked and fine

- The §4.0 intro, the exit-4 row, §6 JSON `notes` and §8 tests all carry the two new
  notes; nothing new reaches 0 except an unchanged PSBT, Core's exact shape and the full
  clear.
- Core's pattern and BDK's input shape both satisfy the row; all-or-none finalizing is
  what both do.
- Output `tap_internal_key` without `tap_tree`: empty root matches Core
  (psbt.cpp:521-526, tree only when `HasScripts()`).
- §4.2's added candidate records cannot widen attribution: an accepted seed record has
  re-derived and been bound, and a wrong-path record is still 2.

## 4. Summary

| ID | Severity | One line |
| --- | --- | --- |
| I1 | Important | Removal shape not held uniform across finalized inputs: one free bit per taproot / sighash_type input at exit 0; §7 claims per run |
| I2 | Important | Output-script row's "`CHECKSIG*` operand" binding makes Core's `sh(wpkh)` change (added redeem script + seed record) a 2 |
| I3 | Important | BDK default `sign` clears output `bip32_derivation` / `tap_key_origins` after finalizing; output removals are 2 |
| M1 | Minor | Define "complete input" for `finalize-pattern` |
| M2 | Minor | rust-miniscript finalizer drops unknown/proprietary: 2 |
| N1 | Nit | Nested P2SH-P2WSH output wording |
