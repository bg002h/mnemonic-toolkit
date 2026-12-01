# R1 review: `design/SPEC_verify_nonce.md` (revision 2, 2026-11-28)

Reviewer: independent R1 re-review (opus), 2026-11-28.
Tree: mnemonic-toolkit `claude/project-thread-rxakb2` at `107f8f61`.
Scope: did the fold fix R0's Criticals and Importants, and did it add a defect (above all a
false PASS). Not a fresh audit. Spec not edited.

**Verdict: NOT GREEN. 1 Critical, 3 Important, 5 Minor, 1 Nit.**

## 1. R0 findings: fold status

| R0 | Status | Note |
| --- | --- | --- |
| C1 variant | **fixed** | §4.4 deciding vs non-deciding is correct: a non-deciding signature (counter-0 r low) has the same expected signature under both variants, so it cannot carry the variant bit. A deciding signature that matches neither variant is a plain `mismatch`. Disagreement gives `variant-inconsistent`. The one free bit per run left under `auto` is disclosed (§4.4, §6 summary line, §6a, §7), as R0's fix (b)/(c) accepted |
| C2 sighash | **partly fixed; reopened, see C1 below** | The rule is right, but it reads the request from the PSBT the device returned |
| I1 ntxid | fixed | `compute_ntxid` blanks `script_sig` and `witness` and keeps version, locktime, outpoints, sequences and outputs (`vendor/bitcoin/src/blockdata/transaction.rs:744-760`) |
| I2 write gate | fixed | §3a: advisory after the report, exit unchanged; exit-8 row now covers only the argv guard |
| I3 high-S | fixed in §4.5; **reopened by §4.2, see I1 below** | |
| I4 binding | fixed | §4.3 table. `ControlBlock::verify_taproot_commitment` exists (`vendor/bitcoin/src/taproot/mod.rs:1158`) |
| I5 finalized / annex | fixed, except attribution (I1 below) | |
| I6 bound | fixed | grind search ≤ 1024, about 1024 signing calls on a random nonce, well within the 2 s test |
| I7 fixtures | fixed | §8 preamble |
| I9 lockstep | fixed | §8 process paragraph |

Checked and fine: `sign_schnorr_no_aux_rand(msg, &tweaked.to_inner())` is the BIP 340 zero-aux
signature for the key path. libsecp negates d for an odd-y Q and k for an odd-y R. A device
signing BIP 340 with a = 0³² over the BIP 341 key-spend sighash produces the same 64 bytes. The
script path with the untweaked leaf keypair is also right. The stdin rule exists live in
`cmd/restore.rs:492-499` (`parse.rs::check_no_concurrent_stdin` is `#[allow(dead_code)]`, so cite
restore). The exit table and §5 agree, apart from 101 (M2).

## 2. New findings

### C1 (Critical). The requested sighash, and every expectation input, comes from the PSBT the device returned
§4.4: "The requested type is the input's PSBT `sighash_type`". In the main mode
(`--psbt signed.psbt`, with no `--signed-tx`), that PSBT is the device's own output. A device
that signs with NONE, SINGLE or ALL|ANYONECANPAY, or that appends `01` to a taproot signature,
only needs to write the matching `sighash_type` into the PSBT it returns. The signature is then
"requested", its nonce is deterministic for that type, and the verdict is `match` with exit 0.
That is R0 C2's channel again, up to about 3 bits per signature, with the authorisation change
too, and the fold presents it as closed.

The same applies, with less force, to the other per-input fields that set the expectation:
`witness_utxo` (amount and spk, which segwit v0 and taproot sighashes commit to, and which
nothing checks), `tap_merkle_root`, the scripts and the derivation records. A rewritten
`witness_utxo` gives a signature that verifies against a fake message, so the tool says `match`
for a signature that is invalid on chain. Only `non_witness_utxo` is hash-checked. §7 tells the
operator to compare only the unsigned transaction, not these fields.

**Fix:** take expectations only from data the operator holds.
(a) Add `--unsigned-psbt <FILE|->`, the PSBT the operator gave the device. Read `sighash_type`,
the UTXOs, scripts, records and merkle root from it. Refuse (2, named) when the signed PSBT's
copy of any of them differs, or when the ntxids differ. With `--signed-tx`, the `--psbt` file
already plays this role: say so, and say it must be the operator's own file.
(b) With only a device-returned PSBT, ignore its `sighash_type` when forming the request: use
ALL for ECDSA and DEFAULT for taproot. A non-default `sighash_type` in that PSBT is reported, and
it means the run cannot exit 0 (either `sighash-not-requested`, 1, or a named 2 that points to
`--unsigned-psbt`). An operator who really asked for a non-default type passes
`--unsigned-psbt` (or a `--sighash` flag).
(c) Extend §7 to say that without the operator's own PSBT the UTXO amounts and scripts are the
device's word.
Tests: a device-returned PSBT whose `sighash_type` is NONE, with a deterministic NONE signature,
must not exit 0. A rewritten `witness_utxo` amount with `--unsigned-psbt` gives 2.

### I1 (Important). Attribution by trial (§4.2) contradicts §4.5 and lets invalid and high-S signatures go uncounted
§4.2: "a signature that verifies against no candidate is `not-this-seed` (listed, not counted)".
Attribution runs before §4.5, so §4.5 step 2 (`invalid-signature`, 2) is never reached: every
signature that fails to verify has already become `not-this-seed`. Two false passes follow:
- A tampered or garbage signature, even in `partial_sigs` under the seed's own pubkey, is "not
  counted". The key then shows as `unsigned` (no bit), and any other `match` gives exit 0. The §8
  test "tampered signature → `invalid-signature` (2)" contradicts the text.
- §4.2's trial verification does not normalise S, and libsecp rejects high S. So a high-S
  signature fails trial, becomes `not-this-seed`, and R0 I3's `high-s` mismatch never fires.

**Fix:** bind each signature to its key directly wherever the source names the key:
`partial_sigs` (map key), `tap_key_sig` (the output key), `tap_script_sigs` ((x-only key, leaf
hash)), and a P2PKH or P2WPKH stack (the pubkey element). If such a signature fails to verify
against its named seed key, it is `invalid-signature`. Use trial only for script stacks without
named keys (multisig, script path), and normalise a copy of S before every trial. In such a
stack, a signature-shaped element that verifies against no key of the script is
`invalid-signature` (it cannot be a cosigner's). `not-this-seed` is kept for a signature that
verifies against a key of the script that is not a seed candidate. Also put §4.3 (binding and
sighash) before attribution, because trial verification needs the message.

### I2 (Important). A 65-byte taproot signature ending in `0x00` is matched as DEFAULT
`taproot::Signature::from_slice` maps a 65-byte slice ending in `00` to
`TapSighashType::Default` (`vendor/bitcoin/src/crypto/taproot.rs:37-41`,
`from_consensus_u8(0)`). BIP 341 makes that form invalid ("if the sighash byte is 0x00, fail").
The PSBT deserializer goes through the same function (`psbt/serialize.rs:273-278`), so the raw
length is lost. The tool would compare the 64-byte core with the zero-aux expectation, find the
type equal to the implied DEFAULT, and report `match`, exit 0. The device's choice between 64
bytes and 65 bytes ending in `00` is a free bit, which the fold's own 64/65-byte rule meant to
remove.
**Fix:** check the raw element length and the last byte before `from_slice`. For witness and
`--signed-tx` stacks this is direct. For PSBT `tap_key_sig` and `tap_script_sigs`, either scan the
raw key-value pairs for those types (a small pass over the PSBT bytes) or compare against
`serialize()` of the parsed PSBT for those fields. A 65-byte `…00` signature is
`invalid-signature` (2). Add a test.

### I3 (Important). Which keys the device signs with is a free choice, and `unsigned` carries no bit
`unsigned` is "listed, no bit", and exit 0 needs only "≥ 1 signature checked and all `match`".
A device that holds several seed keys in a PSBT (several inputs, a multisig with two seed keys,
key path versus script leaves) can choose which of them to sign with, per signature, as a key bit
dictates. Every signature it does produce is deterministic, so the run exits 0. Seen at the
coordinator, the set of signatures leaks bits. §7 claims a `match` "carries no hidden bits"
without noting this.
**Fix:** give `unsigned` a bit. Use 4 (the tool cannot confirm the device's choice), or 1 if a
signing set is defined (for example, every seed key with a record that can sign). Say this in
§5, the §6 table and §7. Add a test: 2 seed inputs, one signed and matching → not 0. If Brian
prefers no bit, record it as decision 7 and qualify §7's claim instead.

### M1 (Minor). `--variant bip340-zero-aux` has no effect
§4.5 step 5 makes every non-zero-aux Schnorr signature `unverifiable` whatever the variant. By
decision 6's own reasoning, an operator who pins zero-aux (the device documents it) has turned
"cannot say" into a definite answer. **Fix:** under a pinned `bip340-zero-aux`, a non-match is
`mismatch` (1). Otherwise drop the value.

### M2 (Minor). `sign_ecdsa_low_r` cannot be capped, and 101 is missing from §6
`sign_grind_with_check` loops with no bound (`vendor/secp256k1/src/ecdsa/mod.rs:293-327`), so "capped
at counter 256 → `Internal`" cannot be built with that call. **Fix:** loop
`sign_ecdsa_with_noncedata(LE32(c))` yourself with the cap, and assert it equals
`sign_ecdsa_low_r` in a test. Add 101 (INTERNAL, `exit_code.rs:37`) to the §6 table.

### M3 (Minor). §4.5 step 5 does not say which bytes are compared
Step 1 builds a normalised copy. Say that the compare in step 5 uses the device's raw bytes, and
that the normalised copy serves only for verification and the `high-s` reason. Otherwise an
implementer can compare the copy and get `match` (I3 reopened).

### M4 (Minor). Script-path binding details
Require leaf version 0xc0 (other versions are unsupported, 2). Require the leaf hash of a
`tap_script_sigs` key to equal the leaf whose control block is checked. Require the key to appear
as a `CHECKSIG*` operand, not as any push.

### M5 (Minor). Pinned `rfc6979` and a first-low-R signature
§4.5's `grind-not-first` excludes the first low-R counter, so a first-low-R signature under a pinned
`rfc6979` is a plain `mismatch`. Give it a reason (`variant-not-pinned`, or reuse
`variant-inconsistent`) for the report.

### N1 (Nit). Stdin citation
Cite `cmd/restore.rs:492-499` (live), not `parse.rs` (dead code).

## 3. Summary

| ID | Severity | One line |
| --- | --- | --- |
| C1 | Critical | Requested sighash (and UTXOs, scripts) read from the device-returned PSBT: the device writes its chosen type there and gets `match`, exit 0 |
| I1 | Important | Trial attribution makes invalid and unnormalised high-S signatures `not-this-seed` (uncounted), so they never reach `invalid-signature` / `high-s` |
| I2 | Important | A 65-byte taproot signature ending in `00` parses as DEFAULT and matches; it is consensus-invalid, and the choice is a free bit |
| I3 | Important | `unsigned` has no bit: which seed keys the device signs with is a free choice that still exits 0 |
| M1-M5 | Minor | pinned zero-aux has no effect; low-R cap not buildable with `sign_ecdsa_low_r`, 101 missing; raw vs normalised compare; script-path binding details; first-low-R under pinned rfc6979 has no reason |
| N1 | Nit | stdin citation |
