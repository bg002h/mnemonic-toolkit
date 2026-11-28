# R7 review: `design/SPEC_verify_nonce.md` (revision 8, 2026-11-28)

Reviewer: independent R7 re-review (opus), 2026-11-28.
Tree: mnemonic-toolkit `claude/project-thread-rxakb2` at `1f116142` (diff `HEAD~1`).
Scope: (1) did the fold fix R6's three Importants; (2) did it introduce a new false PASS
(a free device choice still reaching exit 0), a false FAIL (2 for an honest signer) or a
contradiction, including in the `--signed-tx` mode the new remedy leans on. Not a fresh
audit. Residual one-bit choices that §7 names are accepted by design. Spec not edited.

**Verdict: NOT GREEN. 0 Critical, 2 Important, 2 Minor, 1 Nit.**

## 1. R6 findings: fold status

| R6 | Status | Note |
| --- | --- | --- |
| I1 removal shape chosen per input | **fixed**: there are no longer any shapes to choose between. Any finalizer removal is 4, so mixing shapes gains nothing at 0, and the §7 per-run bit was removed with the rule. One caveat: the trigger is worded as removal, not finalization (I1 below) | |
| I2 `sh(wpkh)` change false FAIL | **fixed**: P2SH-P2WPKH redeem script = P2WPKH program of the key, hashing to the spk, as in §4.3's input row. An over-strict edge remains (M1) | |
| I3 BDK clears output records | **fixed**: output `bip32_derivation` / `tap_key_origins` cleared after finalizing → 4, not 2; test added | |
| M1 "complete input" undefined | moot: `finalize-pattern` is gone | |
| M2 rust-miniscript drops unknown/proprietary | fixed: named in the row → 4 | |
| N1 nested P2SH-P2WSH wording | fixed ("both steps") | |

Notes, the exit-4 row, JSON `notes` and §8 tests all moved consistently from
`finalizer-pattern` / `finalize-pattern` to `device-finalized-psbt`. Nothing removed
from §7 is still a reachable residual at 0.

## 2. Findings

### I1 (Important). `device-finalized-psbt` fires on removal, not on finalization: a non-clearing finalize can still reach 0
The row's trigger is "any field removed by finalizing (an input that gained
`final_script_sig` / `final_script_witness`)". A device that adds `final_script_witness`
to some inputs and removes nothing hits no row: final fields are signature fields, set
aside by §4.0's comparison, and no pair was added or dropped. No §4.0 note is set, so the
exit-4 row does not fire either. §4.1 then reads the final data ("the final data wins"),
and the run exits 0. Whether to finalize each complete input is then a free bit per input
at exit 0. This is the `finalize-pattern` channel R5 I1 closed, reopened by removing that
row. §4.0's intro sentence ("only a PSBT the device left unchanged apart from added
partial signatures … can exit 0") and the R6 fold note ("any finalization … sets 4")
say otherwise, so the spec contradicts itself. An implementer coding the table
literally gets the false PASS.
**Fix:** key the row on finalization itself: "an input that gained `final_script_sig` /
`final_script_witness` (whatever the finalizer removed, including nothing) … always 4
(`device-finalized-psbt`)". Test: a device PSBT with `final_script_witness` added to one
of two complete inputs and every other field kept → 4.

### I2 (Important). `--signed-tx` leaves the surplus-cosigner choice free at exit 0, while the remedy says the witness shape is fixed
§4.1 ignores every signature in `--unsigned-psbt` under `--signed-tx`. §4.0's rules,
"operator's cosigner signatures must reappear" (else 2) and "surplus signature left out
→ 4 `cosigner-signature-omitted`", apply only to a device PSBT. So take a multisig input
where the operator's PSBT already holds more cosigner signatures than the threshold
leaves room for (2-of-3 with A and C present, the device holding B). The extracted
transaction may carry {A, B} or {B, C}. Each verifies (`not-this-seed` plus `match`),
and the run exits 0 either way: one free bit per such input (about log2 C(n, k) in
general). Before R6 this channel was 4 in PSBT mode. The fold now sends every finalizing
device to `--signed-tx`, and its remedy text claims "its witness shape is fixed by
§4.2", which is not true here. §7 does not name it. It is narrow, because it needs the
operator to supply surplus cosigner signatures, but it is a device choice at 0 on the
path the fold made the main route.
**Fix:** under `--signed-tx`, apply the same rule to the transaction's stack: every
cosigner signature in the operator's PSBT must appear in it unchanged, or be left out
only as surplus, which gets 4 (`cosigner-signature-omitted`). Alternatively, name the bit
in §7 and drop "fixed" from the remedy. Test: 2-of-3 `--signed-tx` where the operator
PSBT holds two cosigner signatures and the stack carries one of them → 4.

### M1 (Minor). The P2SH-P2WPKH output row requires a seed record, so Core with `bip32derivs=false` gets 2
"redeem script is the P2WPKH program of the seed record's key". Core with
`bip32derivs=false` adds the output `redeem_script` without `hd_keypaths`. No record
means no key to compare, so the row fails and the run falls to 2. The script's hash to
the spk already fixes its value. Accept it when it hashes to the spk, and require the
key match only when a seed record is present (added or the operator's). That is the same
standard as the P2WSH branch, which needs no record.

### M2 (Minor). The remedy is unworkable when not every input is complete
Core finalizes only complete inputs. A device PSBT with one input finalized and another
still waiting for a cosigner cannot be extracted, so "extract the device's transaction"
leaves the run at 4 with no route to 0. Add the other remedy to the printed text: sign
without finalizing (Core `walletprocesspsbt … finalize=false`, BDK
`SignOptions { try_finalize: false }`).

### N1 (Nit). "Added partial signatures" in §4.0's intro
Say it includes `tap_key_sig` / `tap_script_sigs`, so taproot signers are not read as
excluded from exit 0.

## 3. Checked and fine

- No new false FAIL for Core, BDK or rust-miniscript in PSBT mode. Every finalizer
  removal now gets 4. Removing fields from an input that was not finalized, or removing
  output records with no finalization, is still 2, and no honest signer does either.
- `--signed-tx` otherwise: a taproot seed internal key forces the key path, and a
  script-only spend is `mismatch`. With a non-seed internal key the leaf choice leaves
  other pairs `unsigned` (4). Sighash comes from the operator's PSBT, an annex not in
  the operator's PSBT is 2, and the ntxid is checked. There are no PSBT fields to vary.
- The §4.2 `no-key-info` pointer to `--signed-tx` agrees with the new remedy, since
  records come from the unsigned PSBT.
- The output-binding rows match §4.3 for P2SH, P2WSH, P2SH-P2WSH, P2SH-P2WPKH and P2TR.

## 4. Summary

| ID | Severity | One line |
| --- | --- | --- |
| I1 | Important | `device-finalized-psbt` triggers on removal; finalizing without removing anything reaches 0 (per-input finalize bit), contradicting §4.0's intro |
| I2 | Important | `--signed-tx` ignores operator signatures, so which surplus cosigner signature the stack keeps is a free bit at 0; remedy claims the witness shape is fixed |
| M1 | Minor | P2SH-P2WPKH output row needs a seed record; Core `bip32derivs=false` → 2 |
| M2 | Minor | Extraction remedy fails when some inputs are incomplete; also print the "sign without finalizing" remedy |
| N1 | Nit | "Added partial signatures" should name the taproot signature fields |
