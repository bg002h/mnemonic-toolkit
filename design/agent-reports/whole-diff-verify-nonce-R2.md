# Whole-diff review R2 (fold re-review): `mnemonic verify-nonce`

Reviewer: independent re-review of the R1 fold.
Fold diff: `git diff c00f6d79..ae8a8d4f` (85b99d5e code and tests, ae8a8d4f spec and docs).
Scope: two questions only.

1. Does each of R1-I1, R1-M1, R1-M2 and the nits have a real fix and a test that asserts it?
2. Did the fold add a new false PASS or false FAIL? This covers in particular:
   - the `pkh`-fragment key attribution;
   - the CHECKMULTISIG order rule.

Everything judged fixed in R1 is settled and was not re-derived.
Date: 2026-11-29.

## Verdict

**GREEN: 0 Critical, 0 Important, 1 Minor, 1 Nit.** The review loop closes. The Minor
and the Nit are spec and test coverage only; they can be folded without another round.

Suite: `cargo test --locked -p mnemonic-toolkit --test all -- cli_verify_nonce`, 50 passed
(1.56 s). The probes ran against the built binary from this branch, using the suite's own
fixture helpers. They live in `/tmp/claude-0/probe-r1/tests/probe.rs`, in tests `r2_*`.

## R1 findings

| Finding | Fix | Test | Judgement |
| --- | --- | --- | --- |
| R1-I1 shapes refused | A shape whose satisfaction the verb cannot check gets note `unsupported-script-shape` (4), added to `finish()`'s set of 4-bit notes. Its signatures are still attributed and judged: ECDSA by trial, or named by the following key of a `pkh` fragment; tapscript by trial (`TrialTap(lh, None)`). A repeated signature is still 2. Spec §4.2, §5, §6 and both manuals name the note | `unsupported_script_shape_is_4_with_nonces_judged`: P2WSH `or_d` primary and recovery branches, P2WSH and tapscript `and_v(v:pk,older)`; each 4 with `match`, and a random nonce 5 | Fixed. No path to 0: the note is pushed whenever `parse_stack` sets `unchecked_shape`, and the probe shows extra junk elements stay at 5 / 4 |
| R1-M1 CHECKMULTISIG order | In stack mode for a multisig script, the operand index each signature verifies against must strictly increase in stack order, else 2 `unexpected-witness-data` | `checkmultisig_signature_order` (seed + cosigner, two seed keys: in order 0, swapped 2) | Fixed, and correct against consensus (below) |
| R1-M2 taproot forced drop untested | — | `multi_a_forced_and_surplus_drop` (forced 0, surplus 4, swapped slots 2) | Fixed |
| N1 key-path message | now "an output key not known to be the seed's (no derivation record or --origin-path …)" | — | Fixed |
| N2 stale comment | removed | — | Fixed |

## The CHECKMULTISIG order rule, checked against how the opcode consumes the stack

`OP_CHECKMULTISIG` (Core `EvalScript`) works from the top of the stack:

- It pops n, the n keys and m, then m signatures. Below them is the dummy, which is
  popped and never read.
- It compares the topmost signature with the topmost key, that is, the last key in
  script order.
- A key is consumed on every comparison; a signature is consumed only when it verifies.
- It fails as soon as fewer keys than signatures remain.

With distinct keys, each signature verifies against exactly one key. The stack is then
valid if and only if the signatures, bottom to top, verify against keys of strictly
increasing script index. Keys may be skipped, so fewer signatures than keys is fine.

The code checks exactly that:

- `ecdsa_operand_keys` gives the multisig keys in script order (`operands()`).
- The items are the signatures after the dummy, in witness or scriptSig order.
- The check is `j <= last` → 2.

The dummy is excluded before the check, and `exactly m` was already enforced. The probe
`r2_order_gap_and_legacy` confirms the behaviour on P2WSH, bare P2SH and P2SH-P2WSH:

- 2-of-3 `[A, C, B]` signed by A and B (indices 0 and 2, with a gap): 0 in order, 2 swapped.
- The same as a finalized device PSBT: 4, `device-finalized-psbt` only.
- 3-of-3 with a held cosigner in the middle: 0 in order, 2 with the first two swapped.

Duplicate keys in one script would make `position()` pick the first occurrence.
Miniscript and BIP 388 forbid duplicates, and two signatures by one key are already
refused as a repeat or by the nonce checks, so this is not a finding.

## The `pkh` addition

The change is to `is_ecdsa_operand`: a key whose hash160 appears in an `OP_DUP OP_HASH160
<20> OP_EQUALVERIFY OP_CHECKSIG*` fragment now counts as an operand. It also changed
behaviour in PSBT partial-signature mode and in the signing set, beyond the final-stack
naming the spec text describes. I probed it:

| Case (P2WSH `or_d(pk(A), and_v(v:pkh(B), older))`) | Result |
| --- | --- |
| A and B both seed keys, device signs A only (partial mode) | 4 (`unsigned` B) |
| both seed keys, device signs A and B | 0, two `match` |
| both seed keys, B signed with a random nonce | 1 (`mismatch`) |
| B a cosigner, device adds a verifying B partial signature | 0, B `not-this-seed` |
| final stack `[sigB(random), pkB, <>]`, B seed | 5 (`mismatch` + note) |
| the same with an extra 40-byte junk element | 5 |

**No false PASS.** The named key is fixed by the hash in a hash-committed script, so it
carries no choice. A signature named by it must verify: a seed key goes to §4.5,
otherwise `not-this-seed` only when it verifies, else 2. In final stacks the note's 4 is
unconditional.

**No new false FAIL.** It removes one. Before the fold, a seed key's partial signature in
a `pkh` fragment hit "seed key … cannot spend this prevout" (2) in partial mode, because
the key was not an operand. It is now judged.

The one new 4, a `pkh` seed key left `unsigned`, follows decision 7 (which keys a device
signs with is a free choice). That is the same treatment as a second seed key in a
multisig.

## Minor

- **R2-M1. The spec does not say that a `pkh` key counts as a `CHECKSIG*` operand
  outside final stacks, and no test covers partial mode.**
  - Spec §4.2 still defines the signing set, `not-this-seed` and the §4.3 binding
    ("key occurs in it") as `CHECKSIG*` operands. The new paragraph mentions `pkh` only
    for naming signatures in a final stack.
  - The code now applies the `pkh` rule in every mode and in the signing set.
  - Fix: one sentence in §4.2 ("a key whose hash160 is in a `pkh` fragment counts as a
    `CHECKSIG*` operand: signing set, `not-this-seed`, binding"). Add a partial-mode
    test: two seed keys, A only → 4 `unsigned`; A and B → 0.

## Nit

- **N1.** `checkmultisig_signature_order` covers only adjacent indices. A case with a
  gap (2-of-3 signed by keys 0 and 2), and a bare P2SH case, would pin the "fewer
  signatures than keys" half of the rule. The probe shows both pass today.
