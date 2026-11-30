# Whole-diff review R1 (fold re-review): `mnemonic verify-nonce`

Reviewer: independent re-review of the fold of `whole-diff-verify-nonce.md`.
Fold diff: `git diff c2c05ee0..8a3590ba` (f74b1002 code and tests, 8a3590ba docs; c00f6d79 spec §7 for M4).
Scope: did each finding get a real fix and a test that asserts it, and did the fold add a defect. This is not a fresh audit.
Date: 2026-11-29.

## Verdict

**NOT GREEN: 0 Critical, 1 Important, 2 Minor, 2 Nit.**

Every finding from the first review is fixed, and each fix has a test that asserts it.
I found no new false PASS. The fold did add one false FAIL: the new stack-shape rule
refuses honest final stacks for every script or leaf shape other than multisig, `pk` and
`multi_a`. The spec does not allow that refusal (R1-I1).

Suite: `cargo test --locked -p mnemonic-toolkit --test all -- cli_verify_nonce`, 47 passed
(1.75 s). Probes ran against the built binary from this branch. They live in
`/tmp/claude-0/probe-r1/tests/probe.rs`, in tests `r1_*`, and use the suite's own
fixture helpers.

## Findings from the first review

| Finding | Fix | Test | Judgement |
| --- | --- | --- | --- |
| I1 non-minimal scriptSig push | `pushes()` uses `instructions_minimal()`. In rust-bitcoin 0.32.8 this rejects PUSHDATA1/2/4 below the minimum length (including a zero-length PUSHDATA1) and a 1-byte push of 1..16 or 0x81 | `nonminimal_scriptsig_push_is_2` (P2PKH and P2SH-P2WPKH: minimal 0, PUSHDATA1 2) | Fixed. Honest stacks are not affected: P2SH 2-of-3 with a 105-byte redeem script (PUSHDATA1, minimal) and P2SH-P2WSH both exit 0 (probe `r1_sh_multi_honest`) |
| I2 operator's final data | `compare()` requires byte-identical 0x07/0x08 when the operator held them. `--signed-tx` requires the operator's scriptSig and witness byte for byte. `held_final` feeds the cosigner and key-path rules | `operator_final_data_kept_changed_dropped` (kept 0; changed 2; dropped 2; signed-tx kept 0, changed 2) | Fixed |
| I3 key-path signature by a non-seed key | `not-this-seed` only when the signature equals the held `tap_key_sig` or an element of the operator's final stack. A different held value is `device-altered-psbt`. Anything else is `unexpected-signature` | `key_path_signature_by_non_seed_key` (P3 2, P7 2, held-and-kept 0 with `not-this-seed`) | Fixed. See nit N1 on the message |
| I4 stack as a satisfaction | CHECKMULTISIG: the dummy, then exactly m signatures, no repeats. `<key> CHECKSIG`: exactly one signature. Tapscript `pk` and `multi_a`: one element per key, exactly m non-empty, each in its own key's slot (`TrialTap(lh, slot)`). Other shapes are refused | `stack_must_be_a_satisfaction` (P5 duplicate 2, m+1 2, P4 extra empties 2, multi_a short 2, multi_a extra 2, honest 0) | Fixed. Refusing other shapes is too broad (R1-I1). Signature order is open (R1-M1) |
| I5 GUI manual | §5/§6 wording: random ECDSA nonce 1, random aux 4, `unsigned` 4 | docs | Fixed |
| M1 forced drop | `ecdsa_room`: m > the number of distinct seed operand keys. `tap_room`: m > the seed keys in the leaf. A drop the threshold forces is not counted | `forced_cosigner_drop_two_seed_keys_is_0` (ECDSA) | Fixed and correct. When m ≤ the size of the signing set, the only path to exit 0 is every seed key signing, so no choice is left. The taproot branch has no suite test (R1-M2). The probe checks it: multi_a 2-of-3 with two seed keys and a held cosigner is 0, and one seed key with two held cosigners is 4 |
| M2 P2TR program panic | `ok_or_else(binding)` at all three former `expect("p2tr")` sites, plus an early check in `one_input` | `invalid_p2tr_program_is_2` (exit 6 = binding 2 + `utxo-from-device` 4) | Fixed |
| M3 held check outside `--input` | `run()` calls `one_input` on each out-of-scope input. It keeps only `device-altered-psbt` and the omission note, and falls back to `held_present` when the analysis fails | `held_cosigner_check_covers_inputs_outside_scope` | Fixed. Other error kinds outside the scope are ignored, as they should be |
| M4 | spec §7 now names seed-key identification (c00f6d79) | — | Handled as a spec note, as agreed |
| M5 JSON write failure | `json_write_error`: `is_io()` gives `ToolkitError::Io` (32) | unit `json_write_failure_is_io`; `unwritable_stdout_is_32` (`/dev/full`, JSON and text) | Fixed |
| M6 weak tests | surplus test checked by contrast; text report asserted; advisory-after-report asserted on the merged stream | — | Fixed |
| N1 `Xpriv` copy | master built inside `cfg`; `Cand` and `derive` scrub their copies | — | Fixed (best effort, as §4.6 says) |
| N2-N4 | manual mentions legacy `non_witness_utxo`, variant-line order and `legacy-sighash-single-bug` | docs | Fixed |

## Important

### R1-I1. The new shape rule refuses honest final stacks the spec allows (a false FAIL)

`verify_nonce/mod.rs`:

- `script_stack`, the `else` arm, "a stack for a script shape whose satisfaction this verb does not check".
- The tapscript branch, `tap_leaf_shape(&script).ok_or_else(... "pk or multi_a only")`.

In `--signed-tx` mode, and for a finalized device PSBT, every witness script other than
`m…n CHECKMULTISIG` and `<key> CHECKSIG` now gets 2 `unexpected-witness-data`. So does
every tapscript leaf other than `pk` and `multi_a`. That covers the miniscript shapes
honest wallets finalize:

- Liana-style P2WSH `or_d(pk(A), and_v(v:pkh(B), older(N)))`, primary branch stack `[sigA]`.
- Timelocked recovery leaves such as `and_v(v:pk(K), older(N))` (`<K> CHECKSIGVERIFY <N> OP_CSV`).

Bitcoin Core, BDK and miniscript-capable hardware wallets finalize these shapes. Before
the fold they were accepted, because the stack held only signatures. Spec §4.0 sends
users of finalizing signers to `--signed-tx`, and §4.2 allows a stack that is "exactly
what the script type needs". The spec names no shape restriction: its only "unsupported
(2, named)" cases are leaf version, OP_CODESEPARATOR and uncompressed keys. The error
name also blames the device ("unexpected witness data") for an honest stack. The manual
now documents the restriction, but the normative spec does not.

The safe direction (no false PASS) is right, but exit 2 is the wrong class.

**Fix (either):**

- (a) For a shape whose satisfaction the verb does not check, keep the old per-element
  rules: signatures attributed by trial, and empties only in a dissatisfaction. Then add
  4 with a named note, for example `stack-shape-unchecked`, since extra elements are
  then an unjudged free choice. This gives no false PASS and no false FAIL.
- (b) Amend the spec: name the supported final-stack shapes in §4.2 and §7, give the
  refusal its own error name (for example `unsupported-script`, 2), and use it here
  instead of `unexpected-witness-data`.

Either way, add a test with one non-multisig P2WSH or tapscript shape.

## Minor

- **R1-M1. CHECKMULTISIG signature order is not checked. Graded Minor, not Important.**
  The probe `r1_multisig_order_swapped` exits 0 on two swapped stacks: a 2-of-2 (seed,
  held cosigner), and a 2-of-2 holding two seed keys. Consensus requires the signatures
  in key order, so each such transaction is invalid.

  Why Minor:
  - Every nonce is still judged, and the verdicts are right.
  - The channel is bounded: log2 of the valid orderings, which is 1 bit for the usual 2-of-3.
  - It exists only in a transaction that cannot confirm. Only the coordinator or the
    broadcast endpoint ever sees it, and the operator sees the broadcast fail.

  That differs from I4's extra empty elements, which could carry any amount of data.
  The tapscript path already enforces slot order, so ECDSA is the odd one out. The
  manual's new sentence, "must be a valid satisfaction … exactly m distinct
  signatures", is true only of count and repeats.

  **Fix (cheap):** in `script_stack` attribution, require the matched operand indices to
  strictly increase in script order, else 2 `unexpected-witness-data`. Or soften the
  manual to say that order is not checked.
- **R1-M2. Test gap.** The taproot `tap_room` branch (forced drop in a `multi_a` leaf, and
  a surplus drop) has no suite test. The probe `r1_tap_room` confirms the behaviour:
  forced 0, surplus 4, swapped slots 2, honest 0.

## Nit

- **N1.** The I3 error message reads "a key-path signature by an output key the seed
  does not derive". In the P3 case the output key does derive from the seed; the
  operator's PSBT simply has no `tap_key_origins` record for it. Something like "…by
  an output key not known to be the seed's (no record or `--origin-path`)" is accurate.
  The first review also suggested a `no-key-info`-style error here. Exit 2 matches the
  spec, so the message is all that needs to change.
- **N2.** `script_stack` keeps its stale comment line "ECDSA script stack: [dummy?]
  sig... ; returns items." above the new comment.

## Checked and sound (no finding)

- **No new false PASS.** The forced-drop rule leaves no path to 0 that carries a choice,
  in both the ECDSA and `multi_a` cases (argued above, and probed).
  - I3 still sends seed-internal-key signatures to the seed branch first.
  - `held_final` can only make an operator-held value `not-this-seed`. In `--signed-tx`
    mode the stack must equal the operator's final data.
  - The M3 loop writes into a scratch report, and imports only `device-altered-psbt`
    and the omission note.
- **Witness order in the tapscript slots.** The element at position j belongs to
  `keys[n-1-j]`, because the top of the stack (the last element) is consumed by K1.
  That matches BIP 342.
- **Honest stacks still pass:**
  - minimal pushes with a PUSHDATA1 redeem script over 75 bytes;
  - the Core-shaped CHECKMULTISIG with exactly m signatures;
  - `multi_a` with exactly m signatures and empties for the rest;
  - an operator-finalized input the device left unchanged;
  - a 1-of-2 held-cosigner forced drop (0, probe `r1_ecdsa_room`).
