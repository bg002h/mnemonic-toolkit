# R9 verification: `design/SPEC_verify_nonce.md` (revision 10, 2026-11-28)

Mechanical pass on `git diff HEAD~1`. Scope: did revision 10 fix R8 I1, M1, M2, N1, and does
the diff contradict §4.0, §4.1, §4.2, §5, §6, §8. Not a fresh audit. Spec not edited.

**Verdict: 0 Critical / 0 Important.** 0 Minor, 1 Nit.

## R8 findings

| R8 | Status | Evidence |
| --- | --- | --- |
| I1 coordinator-merged cosigner signature gave 2 | fixed | §4.0 now: a held cosigner's signature must be byte-identical (else 2); any other verifying operand signature stays `not-this-seed` (§4.2). This agrees with §4.2 (a non-seed `CHECKSIG*` operand whose signature verifies is `not-this-seed`; anything else 2). §8 line rewritten: stack carrying A altered -> 2; coordinator-merged verifying signature -> `not-this-seed`, run unaffected. A re-made held signature is also missing the original, so 2 (§4.0 "else 2") and the test agree. |
| M1 forced drop counted as 4 | fixed | §4.0: a drop forced by the required spend path (key path with seed internal key, cosigner script signatures held) is not counted. The §5 surplus row ("left out of a complete final stack (surplus to the threshold)") is unchanged and consistent, since surplus is the free-choice case. |
| M2 §4.1 "ignored" | fixed | §4.1 now: operator-PSBT signatures "are not a signature source, but §4.0's cosigner rule applies to them". |
| N1 spliced §8 lines | fixed | The finalized-PSBT line again carries "the same device's extracted transaction via `--signed-tx` with `--unsigned-psbt` -> 0"; the P2SH-P2WPKH line stands alone. |

## Contradiction check

§4.0, §4.1, §4.2, §5 (rows at the cosigner and `device-finalized-psbt` lines), §6 / exit-code
table (notes list unchanged), §8 and the §10 record (R8 row added; R8 fold paragraph present,
status line says revision 10, R0-R8) are mutually consistent. No new false PASS or false FAIL
found.

## Nit

N1. §4.0 "Dropping that is forced (...) is not counted" reads awkwardly; "Dropping one is
forced" or "A drop that is forced ... is not counted" is clearer. Wording only.
