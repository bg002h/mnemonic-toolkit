# R8 review: `design/SPEC_verify_nonce.md` (revision 9, 2026-11-28)

Reviewer: independent R8 re-review (opus), 2026-11-28.
Tree: mnemonic-toolkit `claude/project-thread-rxakb2` at `52fe0a4e` (diff `HEAD~1`).
Scope: (1) did the fold fix R7's I1, I2, M1, M2 and N1; (2) did this fold add a new false
PASS, a false FAIL for an honest signer, or a contradiction. This is not a fresh audit.
Residuals that §7 names are accepted. The spec was not edited.

**Verdict: NOT GREEN. 0 Critical, 1 Important, 2 Minor, 1 Nit.** The one Important is a
single §8 test line added by the fold. Rewording it, or adding one sentence to §4.0,
fixes it.

## 1. R7 findings: fold status

| R7 | Status | Note |
| --- | --- | --- |
| I1 finals added with nothing removed reached 0 | **fixed.** The row now keys on "any input that gained `final_script_sig` / `final_script_witness`, whatever was removed with it … or nothing". This agrees with §4.0's intro, which limits exit 0 to added `partial_sigs` / `tap_key_sig` / `tap_script_sigs`. Finals the operator's PSBT already held are not "gained", so they are unaffected. The test covers it ("finals added with nothing removed") | |
| I2 surplus-cosigner choice free at 0 under `--signed-tx` | **fixed for the channel R7 named.** §4.0 now requires the operator's cosigner signatures in the transaction's stack, and leaving one out as surplus gives 4. Test {A,B} / {B,C} → 4. The remedy text now cites "§4.0's cosigner rule" as well as §4.2. The added test line has its own problem (I1 below) | |
| M1 P2SH-P2WPKH output needed a record | fixed: "is a P2WPKH program and hashes to the spk. A script fixed by the spk's hash needs no record". The hash still fixes the value, so this opens no new channel. Test added (no record → 4) | |
| M2 remedy unworkable with incomplete inputs | fixed: "sign without finalizing (Core `finalize=false`, BDK `try_finalize: false`)", and extraction is now offered only "when every input is complete". Both options exist: `walletprocesspsbt`'s `finalize` argument and BDK's `SignOptions::try_finalize` | |
| N1 taproot signature fields | fixed (`partial_sigs`, `tap_key_sig`, `tap_script_sigs` named) | |

## 2. Findings

### I1 (Important). The new `--signed-tx` test contradicts §4.2 and fails an honest coordinator-combined transaction with 2
The fold added this §8 line: "a stack carrying a cosigner signature not in the
operator's PSBT → 2". No normative text says this:

- §4.0's new sentence only requires the operator's signatures to reappear.
- §4.2 says the opposite: a signature by a key that is not a seed candidate, is a
  `CHECKSIG*` operand of the script, and verifies is `not-this-seed` ("listed, not
  counted", §5). Only a signature that is not an operand or does not verify is 2.

Under TDD this test line is what the implementer codes first. Read as written, it fails
the most natural `--signed-tx` input there is: the final broadcast transaction.
Example: the operator hands the device `mine.psbt`, and the coordinator then merges
cosigner C's separately signed PSBT, finalizes and extracts. C's signature is not in
`mine.psbt`, so the run exits 2 (device misbehaved). But the device did not choose that
signature and could not have made it. Under §4.2 the same input is `not-this-seed` and
can reach 0, which is correct: the device has no choice there.

In the test's own scenario (keys A, B, C, with A and C already held), the only "cosigner
signature not in the operator's PSBT" is a re-made A or C (for example an ECDSA `s → n−s`
malleation). There the operator's original is also missing, so the new §4.0 sentence
already gives at least 4. The test's 2 then disagrees with the text's 4.

**Fix:** state the rule once in §4.0 and make the test match it. Suggested wording:
- A signature in the stack by a key whose signature the operator's PSBT held must be
  byte-identical to it, else 2.
- A verifying operand signature by any other non-seed key is `not-this-seed` (§4.2).

Test: `--signed-tx` where the operator's PSBT held no cosigner signature and the stack
carries the device's B plus a coordinator-merged C → 0. Same, but with the held A
replaced by a malleated A′ → 2.

### M1 (Minor). The new cosigner rule gives 4 where dropping a signature is forced
Take a taproot input whose internal key is a seed key and whose operator PSBT holds
cosigner `tap_script_sigs`. The key path is the required spend (§4.2 signing set), so
the extracted witness (one key-path signature) cannot carry them. The new §4.0 sentence
makes that 4 (`cosigner-signature-omitted`), although no choice was made. This is not a
false FAIL (the result is 4, not 2), and PSBT mode without finalizing still reaches 0.
**Fix:** apply the rule only when the kept set is not determined. For example, exempt
signatures that the required spend path cannot carry.

### M2 (Minor). §4.1 still says operator signatures are "ignored" under `--signed-tx`
"(any signatures in `--unsigned-psbt` are ignored)" now conflicts with §4.0, which
checks them against the stack. Reword as "are not a signature source; §4.0 still
requires them in the stack".

### N1 (Nit). The §8 lines were spliced in the wrong place
The finalized-PSBT line now ends "→ 4 `device-finalized-psbt`, not 2;" with nothing
after the semicolon. Its "extracted transaction via `--signed-tx` … → 0" companion moved
two lines down onto the P2SH-P2WPKH line, where "the same device" now points at a
different device. Put the `→ 0` clause back on the finalized line.

## 3. Checked and fine

- I1 fix: an honest non-finalizing signer still reaches 0. A finalizing one gets 4,
  never 2, whatever it removed. The remedy offers a route to 0 in both cases: complete
  inputs (extract) and incomplete ones (sign without finalizing).
- I2 fix: with operator-held surplus signatures, every way of choosing a subset is now
  4. A stack that leaves out the device's own signature is `unsigned` (4). No new route
  to 0 was found.
- M1 fix: dropping the record requirement for hash-fixed scripts opens no channel. The
  redeem script's value is still fixed by the spk, and the run is still 4.
- The exit-4 row, JSON `notes` and §10 record are consistent with revision 9.

## 4. Summary

| ID | Severity | One line |
| --- | --- | --- |
| I1 | Important | New §8 line "cosigner signature not in operator's PSBT → 2" contradicts §4.2's `not-this-seed` and gives 2 for an honest coordinator-merged `--signed-tx` |
| M1 | Minor | Cosigner-omission rule gives 4 when dropping is forced (seed-internal-key key path with operator-held script signatures) |
| M2 | Minor | §4.1 still says operator signatures are "ignored" in `--signed-tx` mode |
| N1 | Nit | §8 lines spliced: dangling "not 2;" and the `--signed-tx → 0` clause moved onto the P2SH-P2WPKH line |
