# R5 review: `design/SPEC_verify_nonce.md` (revision 6, 2026-11-28)

Reviewer: independent R5 re-review (opus), 2026-11-28.
Tree: mnemonic-toolkit `claude/project-thread-rxakb2` at `f52b2961` (diff `HEAD~1`).
Scope: did the fold fix R4's two Importants and its Minors, and did it introduce a new
false PASS (a device free choice that still allows exit 0), a new false FAIL (exit 2 for
an honest signer) or a contradiction. Not a fresh audit. Spec not edited.

Authoritative source: Bitcoin Core `master` `src/psbt.cpp`, fetched 2026-11-28
(`PSBTInput::FromSignatureData` lines 354-369, `PSBTOutput::FromSignatureData` lines
510-531).

**Verdict: NOT GREEN. 0 Critical, 2 Important, 2 Minor, 1 Nit.**

## 1. R4 findings: fold status

| R4 | Status | Note |
| --- | --- | --- |
| I1 presence of an addition / drop is a free choice | **fixed for additions and `non_witness_utxo` drops; not for finalizer drops** (I1 below) | every accepted addition or drop now sets 4 `device-completed-psbt`; remedy (pre-complete the PSBT) stated; test "unchanged → 0" added |
| I2 output `tap_tree` | **fixed** for taproot change; sibling order no longer matters because the row is 4. The fold's "input" qualifier now makes Core's output `redeem_script` / `witness_script` a 2 (I2 below) | |
| M1 surplus cosigner signature | fixed (4 `cosigner-signature-omitted`, test) | |
| M2 §3 / §4.2 / §4.3 wording | §1, §3, §4.3 fixed; §4.2 not (M1 below) | |
| M3 three tests | fixed | |
| N1 preimages | fixed (reason in the row) | |
| N2 leaf bit | fixed (§4.2 and §7) | |

## 2. Findings

### I1 (Important). The finalizer allowance is still a per-field, per-input free choice at exit 0
The fold's invariant is "only a PSBT the device left unchanged (apart from signatures and
the finalizer's removals) can exit 0", and the removal row is "always (no 4)" for any of
eleven fields. The row accepts any *subset*: on a finalized input the device may remove
`bip32_derivation` and keep `witness_script`, keep `sighash_type` or not, remove
`tap_key_origins` and keep `tap_internal_key`, and so on. Each choice is independent per
finalized input and every pattern exits 0, so this is exactly R4 I1's class ("whether a
device drops a field in one place and not another"), left open by the exemption. Honest
finalizers do not need the freedom: BIP 174 says the finalizer clears all of them (except
UTXOs and unknowns), and Core clears exactly `partial_sigs`, `hd_keypaths`,
`redeem_script`, `witness_script` on a complete input (psbt.cpp:356-360) and keeps the
taproot fields and `sighash_type`.
Separately, whether to finalize a complete input at all is one bit per input; that is
acceptable as a residual but is not named.
**Fix:** accept at 0 only canonical removal patterns on a finalized input, e.g. (a) every
listed field the operator's copy holds removed (BIP 174), or (b) exactly Core's four
removed and the rest kept; any other subset → 4 (`device-completed-psbt`). Name "finalize
or not, one bit per input the device's signatures complete" in §7 next to the leaf bit.
Test: finalized input with `bip32_derivation` removed and `witness_script` kept → 4; BIP
174 full clear → 0; Core's pattern → 0.

### I2 (Important). Core's output `redeem_script` / `witness_script` are now 2: false FAIL on every P2WSH / P2SH change
`PSBTOutput::FromSignatureData` (psbt.cpp:512-517) adds `redeem_script` and
`witness_script` to every change output whose descriptor has them; `UpdatePSBTOutput` runs
it on every output. The fold rewrote the row as "added **input** `redeem_script`,
`witness_script`, …", and the new output row covers only `tap_internal_key` / `tap_tree`,
so an added output script falls under "anything else … never: 2". An honest Core signing
an md1 `wsh(sortedmulti(...))` wallet with change therefore exits 2
(`device-altered-psbt`) on every run. It also contradicts §8's "Core-style returned PSBT
(… filled seed derivations on inputs and change output) → 4", which for a P2WSH wallet
necessarily includes the output `witness_script`. (R4 I2's fix text asked for this
analogue: "redeem / witness script hash to it".) The output seed-record row ("bound to
the output's script") also has no binding rule for a script-hash output without the
script.
**Fix:** add to the output row: added `redeem_script` / `witness_script` whose hash
(HASH160 / SHA256, nested as for §4.3's sh-wsh) equals the operator's output spk → 4;
say that an output seed record is bound through that script. Test: Core-shaped P2WSH change
output with added `witness_script` and seed `bip32_derivation` → 4; script not hashing to
the spk → 2.

### M1 (Minor). §4.2 still says candidate records come only from `--unsigned-psbt`
R4 M2's third part. §4.2: "every `bip32_derivation` / `tap_key_origins` record (from
`--unsigned-psbt` when given, else from `--psbt`)". §4.0 accepts device-added seed
records (at 4) and §4.3 now says records may come from accepted additions; §4.2 should
say whether a verified device-added seed record is a candidate key (it matters for an
operator PSBT with no records, where the alternative is `no-key-info`, 2).

### M2 (Minor). An added output `tap_internal_key` without `tap_tree` is not spelled out
Core sets `m_tap_internal_key` on a key-path-only taproot change output and no
`tap_tree` (psbt.cpp:521-526: the tree only `HasScripts()`). The row reads as a pair;
say "merkle root empty when no `tap_tree`" so `tr(KEY)` change is 4, not 2.

### N1 (Nit). Output `musig2_participant_pubkeys`
Core master also adds `m_musig2_participants` to outputs (psbt.cpp:530). It falls under
"anything else: 2", which is fine while md1 has no MuSig2 descriptors; one word would
stop the row claiming "Core never does" too broadly.

## 3. Checked and fine

- Every addition row and the `non_witness_utxo` drop row now carry 4; §3, decision 2,
  §6 JSON `notes`, the exit-4 row and §8 agree. No addition reaches 0.
- Output `tap_tree`: a wrong tree fails the tweak (2), a right one is 4, so sibling order
  carries nothing at 0.
- `utxo-from-device`, `record-from-device`, `cosigner-signature-omitted` are all 4; the
  surplus-signature row requires a valid satisfaction, so dropping a needed signature is
  still 2.
- The remedy (`walletprocesspsbt sign=false bip32derivs=true` first) is sound: Core's
  drop of `non_witness_utxo` happens in that pass, so a second Core pass adds or drops
  nothing beyond signing and finalizing (subject to I1's canonical-pattern rule, which
  Core's pattern satisfies).
- §7 names the leaf bit; the preimage row states its reason.

## 4. Summary

| ID | Severity | One line |
| --- | --- | --- |
| I1 | Important | Finalizer removals accept any subset per finalized input at exit 0; require a canonical pattern (BIP 174 full clear or Core's four), else 4; name the finalize-or-not bit in §7 |
| I2 | Important | "input"-only script row makes Core's output `redeem_script` / `witness_script` a 2 on every P2WSH / P2SH change; add the output hash-to-spk row at 4 |
| M1 | Minor | §4.2 candidate records still operator-only |
| M2 | Minor | Output `tap_internal_key` without `tap_tree` (empty root) |
| N1 | Nit | Output MuSig2 participants; "Core never does" too broad |
