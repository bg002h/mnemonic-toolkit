# R0 review: `design/SPEC_verify_nonce.md` (revision 1, 2026-11-28)

Reviewer: independent R0 architect (opus), 2026-11-28.
Tree: mnemonic-toolkit `claude/project-thread-rxakb2` at `89b58a98` (= PR #228 head).
Exit-code spec: mnemonic-engrave `origin/claude/project-thread-o57s2k:design/SPEC_constellation_exit_codes.md`.
Spec not edited.

**Verdict: NOT GREEN. 2 Critical, 8 Important, 11 Minor, 4 Nit.**

Both Criticals are false PASS paths: signatures the device chose freely get `match` and exit 0,
while §6 claims a match "carries no hidden bits".

## Facts re-checked against source

| Claim | Result | Where |
| --- | --- | --- |
| libsecp RFC 6979 input = key32 ‖ (msg mod n) ‖ [data32] ‖ [algo16]; a retry runs the DRBG `counter+1` times | true | `vendor/secp256k1-sys/depend/secp256k1/src/secp256k1.c:419-451` |
| rust-secp256k1 grind: first sign with NULL, then LE32(++counter) in a 32-byte zero buffer; low-R test is `compact[0] < 0x80` | true | `vendor/secp256k1/src/ecdsa/mod.rs:293-327, 355-357, 405-416` |
| Bitcoin Core `CKey::Sign` grinds the same way (spec §8 open item) | **true, now checked**: fetched `bitcoin/bitcoin` master `src/key.cpp`. Lines 210-225 use `extra_entropy[32]={0}`, NULL on the first try (`test_case`=0), then `WriteLE32(extra_entropy, ++counter)`. `SigHasLowR` (198-208) is `compact_sig[0] < 0x80`. §8's first bullet can be closed | Core master |
| `SecretKey::add_tweak`, `mul_tweak`, `negate`; `Scalar::from_be_bytes` | exist; `from_be_bytes` **errors on a value ≥ n** (no reduction) and is documented as not constant time; `SecretKey` is **`Copy`** | `vendor/secp256k1/src/key.rs:57,267,284,305`; `scalar.rs:68` |
| `sign_ecdsa_with_noncedata`, `sign_ecdsa_low_r`, `sign_schnorr_no_aux_rand`, `sign_schnorr_with_aux_rand`, `normalize_s` | exist | `ecdsa/mod.rs:136,284,355`; `schnorr.rs:133,138` |
| `verify_ecdsa` accepts high-S | **false**: libsecp's `ecdsa_verify` accepts lower-S only, and `ecdsa::Signature::from_slice` does not normalise | `ecdsa/mod.rs:383-402`; `vendor/bitcoin/src/crypto/ecdsa.rs:37-42` |
| `SighashCache::{legacy_signature_hash, p2wpkh_signature_hash, p2wsh_signature_hash, taproot_key_spend_signature_hash, taproot_script_spend_signature_hash, taproot_signature_hash(annex, (leaf, codesep))}` | exist; legacy returns UINT256_ONE for the SINGLE bug; `p2wpkh_signature_hash` takes the spk (native) or the redeemScript (nested); script-spend fixes codesep to 0xFFFFFFFF; legacy does not support OP_CODESEPARATOR | `vendor/bitcoin/src/crypto/sighash.rs:706-775, 835-880, 1015-1037` |
| PSBT input fields `partial_sigs, sighash_type, redeem_script, witness_script, bip32_derivation, final_script_sig, final_script_witness, tap_key_sig, tap_script_sigs, tap_scripts, tap_key_origins, tap_internal_key, tap_merkle_root` | exist | `vendor/bitcoin/src/psbt/map/input.rs:75-126` |
| PSBT parse of a non-standard ECDSA sighash byte | refused (whole PSBT fails to parse) | `psbt/serialize.rs:180-200` |
| `UntweakedKeypair::tap_tweak` handles internal-key parity | true (`add_xonly_tweak`) | `vendor/bitcoin/src/crypto/key.rs:826-835` |
| `Transaction::compute_ntxid` (txid with scriptSigs and witnesses blanked) | exists | `vendor/bitcoin/src/blockdata/transaction.rs:744` |
| `--from` argv guard is verb-agnostic | true (`Shape::NodeEquals`) | `src/argv_guard.rs:121-127` |
| A "secret-output write gate" in the toolkit, "as `convert --to phrase` does" | **false**: `convert` emits only the stderr advisory `emit_output_class_advisory(PrivateKeyMaterial)` and exits 0. No toolkit verb refuses a destination | `src/cmd/convert.rs:1292-1302`; `src/secret_advisory.rs:100-108` |
| GUI manual lives in mnemonic-gui | **false**: `docs/manual-gui/` is in this repo (`4k-verify-message.md`) | toolkit `CLAUDE.md` hazard 4 |

---

## Lens 1: cryptographic correctness

### C1 (Critical). Under `--variant auto`, plain RFC 6979 and low-R grinding are both accepted for every signature, which gives the device a free bit
For a signature whose counter-0 nonce has a high r (about half of them), two signatures are each
"deterministic": the counter-0 signature (`rfc6979`) and the first low-R counter (`rfc6979-low-r`).
`auto` (§4 step 6, "reports whichever matched") calls either one a `match`. A malicious device that
grinds or does not grind, per signature, as a key bit dictates leaks about 0.5 bit per signature.
Every verdict is then `match` and the exit is 0. That is exactly the false PASS §6 rules out ("the
unique signature ... carries no hidden bits"). One extra bit per signature is enough for a known
attack over many real spends.
**Fix:** treat the variant as a property of the device, not of the signature.
(a) Within a run, every ECDSA signature whose counter-0 r is high decides the variant. If they
disagree, every such signature is `mismatch`, reason `variant-inconsistent`. A signature whose
counter-0 r is already low agrees with both variants and does not decide.
(b) Print the inferred variant in the summary, and tell the operator, in the summary line and in §5a,
to pin `--variant` on later runs. Across runs, only a pinned variant closes the channel.
(c) Qualify §6: under `auto`, a match within a single run proves at most consistency.
Add tests for a mixed run → 1, and for a pinned variant against the other variant → 1.

### C2 (Critical). The sighash type is a free choice of the device and is never checked
Step 3 uses "the signature's sighash type". A device can sign with ALL, ALL|ANYONECANPAY, NONE or
SINGLE, all standard and relayable. On taproot it can also choose DEFAULT (64 bytes) or ALL
(65 bytes), and the two give different sighashes and different bytes. The nonce for the chosen type
is still deterministic, so the verdict is `match` and the exit is 0. Yet the choice carries up to
about 3 bits per signature. On a non-ALL type it also changes what the signature authorises, a
funds-safety issue in its own right. §6's claim fails here too.
**Fix:** take the requested type from the PSBT's `sighash_type` (`input.rs:85`). When it is absent,
it is ALL for ECDSA and DEFAULT for taproot. A signature with any other type is `mismatch`, reason
`sighash-not-requested`, whatever its nonce. Treat a 65-byte `…01` taproot signature, where DEFAULT
was implied, as not requested. Test both cases.

### I3 (Important). The handling of high-S is unbuildable as written, and wrong as a verdict
(a) Step 4, "verify first", calls libsecp `verify_ecdsa`, which rejects high-S. The parsed PSBT
signature is not normalised (`crypto/ecdsa.rs:40`). So a high-S signature becomes
`invalid-signature` and exits 2. That contradicts §4's last line ("reported (`high-s`) and its nonce
still compares").
(b) Even with a normalised copy, a high-S signature is the second of the two signatures that the
nonce allows. libsecp always emits low-S, so a deterministic libsecp signer never produces it. A
`match` on it is not "the unique signature".
**Fix:** run `normalize_s()` on a copy before verifying. Make high-S a `mismatch`, reason `high-s`,
even when the nonce compares (show the nonce comparison as information). Keep "low-S normalised" off
the report: every libsecp signature is normalised, so the line says nothing. Test a high-S
signature.

### I4 (Important). The key the signature is verified against, and its binding to the prevout, are unspecified
Step 4 does not say which public key is used. For the result to be meaningful:
- P2WPKH and P2SH-P2WPKH: the derived key's hash160 must equal the program in the spk or the
  redeemScript. `p2wpkh_signature_hash` must get the spk (native) or the redeemScript (nested)
  (`sighash.rs:831-835`), not a script rebuilt from the derived key.
- P2WSH, P2SH, and the script path: the derived key must occur in `witness_script`, `redeem_script`
  or the leaf script. The witness script must hash to the spk's program, and the redeem script to
  the P2SH hash.
- Taproot key path: `tap_tweak(derived internal key, tap_merkle_root)` must equal the output key in
  `witness_utxo.script_pubkey`. When `tap_merkle_root` is absent, the tweak with no merkle root
  (BIP 86) is right only if it reproduces the spk. Otherwise the output has a script tree the PSBT
  omits, and the input is "cannot check: merkle root missing" (2), not `not-this-seed`.
- Recovery uses the parity-normalised secret of the tweaked keypair. Negate
  `SecretKey::from_keypair(tweaked)` when Q has odd y. The spec says this only in the abstract.

Without these checks, a PSBT whose records disagree with its scripts produces a "check" of a key
that cannot spend the coin, or `invalid-signature` without a cause. **Fix:** add a step 2b that binds
the derived key to the prevout, as above, with one named error for each failure.

### I6 (Important). The search behind `grind-not-first` has no bound
§4 says a match at counter c counts only if every lower counter gave a high r. To report
`grind-not-first` rather than a plain `mismatch`, the tool has to search past the first low-R
counter. Nothing bounds that search. For a random-nonce signature, the common honest case
(anti-exfil, random-nonce devices), a naive implementation loops up to 2³² signing operations.
**Fix:** the expected low-R nonce is one value (first low-R counter; the expected loop length is 2,
and you can cap it at, say, 256 with an internal error if hit). Search for `grind-not-first` only
up to a fixed bound, for example counter ≤ 1024. State the bound in the spec, and above it report
`mismatch` with no reason. Test that a random-nonce signature finishes quickly.

### M1 (Minor). Scalar arithmetic gaps
- z (the sighash) and e (the BIP 340 challenge) must be reduced mod n before
  `Scalar::from_be_bytes`, which errors on a value ≥ n and does not reduce (`scalar.rs:68`). One
  conditional subtraction is enough. Say so.
- `add_tweak` and `mul_tweak` error when the result is 0. That is unreachable for a valid
  signature, but it should map to `Internal` and not be unwrapped.
- "Secret intermediates zeroized" cannot be met with `SecretKey` arithmetic. `SecretKey` is `Copy`
  (`key.rs:57`) and every tweak takes `self` by value. `Scalar` is documented as not constant time.
  Reword this as best effort: a test seed, with buffers the tool owns in `Zeroizing`.
- Pass the sighash to `Message::from_digest(sighash.to_byte_array())` with no reversal (the
  displayed txid-style hex is reversed). This matters for the SINGLE-bug value [1,0,…,0].

### M2 (Minor). For ECDSA, "R_obs must equal the signature's R" does not apply
An ECDSA signature carries r, not R. After verification, x(k_obs·G) mod n = r holds by
construction, so this check proves nothing. **Fix:** for ECDSA, print `r`, or print R = k_obs·G
labelled as recovered. Drop the equality check, or state it as x(R) mod n = r.

### M3 (Minor). Sighash edge cases
- Taproot SIGHASH_SINGLE with no matching output is invalid under BIP 341 (`taproot_signature_hash`
  errors). It is not the legacy "1" bug. Say so, and map it to `invalid-signature`.
- With ANYONECANPAY, taproot needs only this input's prevout (`Prevouts::One`). "A missing prevout
  makes that input invalid" is too strong for ACP. Prevouts of non-segwit inputs come from their
  `non_witness_utxo`.
- OP_CODESEPARATOR: legacy (`sighash.rs:1011-1014`) and the taproot script-spend helper (codesep
  fixed at 0xFFFFFFFF) do not support it. A script containing it gives a false
  `invalid-signature` (exit 2). Report it as unsupported instead.
- Annex: see I5.

### M7 (Minor). Random ECDSA exits 1 but random Schnorr exits 4, and §5a contradicts itself
§5a's "random or anti-exfil" text says the tool "cannot check them". "Could not confirm" is the
definition of bit 4 (exit spec §3). Yet the verdict is `mismatch`, which is 1. The asymmetry is
defensible (RFC 6979 is near-universal for ECDSA, while BIP 340 recommends randomness), but it is a
decision. **Fix:** record it as decision 6 with its reason, or make no-match ECDSA under `auto` exit
4 and keep 1 for a pinned `--variant`.

## Lens 2: buildability with the vendored crates

Everything §7 names exists (table above). The spec has three buildability defects: high-S
verification (I3), the `Scalar` range rule (M1), and the non-existent write gate (I2).

### M-design (Minor, strongly recommended). Compare by re-signing, and do not reimplement RFC 6979 or BIP 340 nonces
Decision 5 takes the scalar arithmetic and an RFC 6979 DRBG on `hmac` as home-grown code, in
risk-set code. The linked library already produces each expected signature:
- `sign_ecdsa` (rfc6979);
- `sign_ecdsa_low_r` (first low-R counter);
- `sign_ecdsa_with_noncedata(LE32(c))` (counter c, for `grind-not-first`);
- `sign_schnorr_no_aux_rand` (zero aux).

Compare the expected signature with the device's byte for byte. This is also the independent
reference: libsecp is what the counter scheme was defined against.

Recover k only for `--show-nonce` and for the ECDSA R display. For ECDSA use k = s⁻¹(z + r·d), and
the expected k from the expected signature by the same formula. For Schnorr use k = s − e·d.

This removes the HMAC DRBG, the BIP 340 nonce hash and the "two implementations" test. High-S
comes out as a mismatch on its own (I3).

## Lens 3: CLI fit

### I1 (Important). "Same txid" fails `--signed-tx` for every input that has a scriptSig
BIP 174's unsigned transaction has empty scriptSigs. A txid covers scriptSigs and excludes only
witnesses. So for P2PKH, P2SH, P2SH-P2WPKH and P2SH-P2WSH, the signed transaction's txid always
differs from the unsigned PSBT's. A literal implementation therefore exits 2 for four of the six
script types in §4's table. The only test (`--signed-tx` with another txid → 2) does not catch this.
**Fix:** compare `compute_ntxid()` (`transaction.rs:744`; scriptSigs and witnesses blanked), or
compare version, locktime, outpoints, sequences and outputs field by field. Add a P2SH-P2WPKH
`--signed-tx` match test.

### I2 (Important). §3a's "secret-output write gate" does not exist in the toolkit
The toolkit has no destination gate. `convert --to phrase` prints the phrase, adds one stderr line
(`emit_output_class_advisory(PrivateKeyMaterial)`, `secret_advisory.rs:100-108`) and exits 0. The
uniformity spec's §6e write gate (refuse a world-readable `--out` file) belongs to the
mnemonic-io-lib and `me`/`mt` layer, which the toolkit has not adopted. The verb also has no
`--out`. So the exit-8 row "secret output to an unsafe destination" and the test "`--show-nonce`
follows the write gate" cannot be built, and the test passes vacuously.
**Fix:** either (a) say `--show-nonce` emits `emit_output_class_advisory(PrivateKeyMaterial)` after
the report, as `convert` does, exits as usual, and drop the exit-8 row and that test; or (b) specify
a real gate (predicate, override flag, message) as a new toolkit-wide rule, which needs its own
ruling. (a) is consistent with today's toolkit.

### I9 (Important). The lockstep rules are misstated
§7 says "GUI schema mirror and GUI manual follow in mnemonic-gui after a toolkit release". But:
- The GUI manual is `docs/manual-gui/` in this repo (toolkit `CLAUDE.md` hazard 4; it already holds
  `4k-verify-message.md`), so it moves in the same PR.
- The schema-mirror invariant (toolkit `CLAUDE.md`, "GUI schema-mirror coverage") requires the same
  PR or a paired sibling PR. The release-triggered `schema_mirror` test is the lagging indicator the
  rule exists to avoid (the v0.27 case study).

**Fix:** same PR for `41-mnemonic.md` and `docs/manual-gui` (a new `4x-verify-nonce.md` plus the
overview list). Add a paired mnemonic-gui PR for `src/schema/mnemonic.rs`, opened with this PR.

### M4 (Minor). Exit classes and input plumbing the spec leaves open
- `--origin-path` against the PSBT's record: the operator's value is a reference the user gave, so
  exit spec test 4 gives 1. Ruling 4 gives 2 only for two parts of one input. Decide which and say
  why.
- `--input i` out of range: 2 (an input-dependent limit, R2), checked before any verdict is
  printed. Say so.
- Add `--origin-path` to `INPUT_VALUE_ARGS` (`cli.rs:59-82`) so a malformed path is 2, as
  `--origin` and `--path` are. Decide `--input` (a setting, so 64).
- Stdin channels: `--from …=-`, `--passphrase -`, `--passphrase-stdin`, `--psbt -` and
  `--signed-tx -`. At most one may read stdin; two is 64 (`parse.rs:242` is the existing pattern).
  The spec names only one pair.

### M5 (Minor). `--origin-path @i=PATH` cannot express two seed keys in one input
The P2WSH row says "each seed key". A multisig input that holds two of the seed's keys needs two
paths. **Fix:** allow repeated `@i=PATH` per input (each path is derived and matched against the
script's keys). Define a bare `PATH` (all inputs). Note that the toolkit's flag is still `--origin`
(restore, verify-bundle); `--origin-path` follows CLI-Consistency tk-6 ahead of the rename, which is
fine, but say so.

### M11 (Minor). Input formats need defining
- PSBT sniff: binary when the first five bytes are `70 73 62 74 ff`. Otherwise trim ASCII
  whitespace and decode base64.
- A PSBT v2 (BIP 370) input needs a named error ("PSBT v2 not supported", 2) rather than a generic
  parse failure.
- Is `--signed-tx` hex only? Is whitespace allowed?

## Lens 4: failure states

### I5 (Important). Finalized inputs cannot be checked as specified
- A BIP 174 Input Finalizer clears every field except the UTXOs and the finals, which removes
  `bip32_derivation`, `tap_key_origins`, `partial_sigs`, `witness_script` and `redeem_script`. On a
  finalized PSBT, step 2 then finds no record, and the run exits 2 with "no signature from this
  seed" unless the operator supplies `--origin-path` for every key.
- Which stack element is a signature, and which key it belongs to, is not specified for finalized
  witnesses or scriptSigs (multisig `0 sig1 sig2 script`, script-path stacks) or for `--signed-tx`.
- An annex (last element starting `0x50`, two or more elements) changes the taproot sighash
  (`taproot_signature_hash(annex)`, `sighash.rs:706-712`).

**Fix:** (a) attribute by trial: verify each signature-shaped element against each seed key the
script contains, and keep the pairs that verify. (b) For a finalized PSBT with no records, refuse
with a message that points to the unsigned PSBT plus `--signed-tx` (which keeps the records) or to
`--origin-path`. (c) Parse the annex and pass it on. (d) An input that has both partial and final
data, or `--signed-tx` with a PSBT that already holds signatures: state which source wins (the
recommendation is that `--signed-tx` wins, and disagreement between them is 2).

### M6 (Minor). Unreported outcomes
- A seed key with a derivation record but no signature (the device skipped an input) is silently
  absent. Report it as `unsigned`, an informational line with no bit, or decide a bit.
- A signature by a key that is not the seed's, in an input whose record names the seed's
  fingerprint, means the device signed with another key. Is that `not-this-seed` (not counted) or an
  inconsistency (2)? §4 step 2 says "require equality" but not what follows when it fails. It should
  be 2 and named.
- A wrong passphrase gives "no signature from this seed". Its message should say the computed
  master fingerprint and suggest checking the passphrase.

### N1 (Nit). The device can rewrite the unsigned transaction it returns
The tool verifies against the signed PSBT's own `unsigned_tx`. An optional `--unsigned-psbt` cross
check, or a note in §6, would cover a device that modifies it.

## Lens 5: test-plan adequacy

### I7 (Important). Fixtures that are random half the time make several tests vacuous
Signing "in-test by libsecp256k1" with an arbitrary key and message leaves the branch these tests
exist for to chance:
- The `rfc6979-low-r` match is identical to `rfc6979` whenever counter 0 is already low-R (50%), so
  no grinding is exercised.
- The low-S negation path (k_obs = n − k) runs only when the raw s was high (50%).
- Taproot parity: an internal key with odd y, an output key Q with odd y, and a raw nonce whose R
  has odd y. Each is 50%, and a missing negation passes whenever the fixture happens to be even.

**Fix:** pick fixtures by search and assert their properties inside the test: counter-0 high-R with
the first low-R counter ≥ 2; one raw-high-s and one raw-low-s case; each parity case odd and even.

Missing rows, given the findings above:
- C1 mixed variants → 1;
- C2 sighash not requested, and taproot 64 vs 65 bytes;
- I3 high-S;
- I1 P2SH-P2WPKH with `--signed-tx`;
- I5 a finalized P2WSH 2-of-3 holding two seed keys, and a taproot key path with a merkle root;
- the legacy SINGLE bug;
- a `non_witness_utxo` whose hash does not match;
- a missing taproot prevout, with and without ACP;
- `--origin-path` fallback and its disagreement case;
- `--input` out of range;
- a random-nonce run that finishes within a time limit (I6);
- the JSON `exit_code` field (R14);
- the exit-code table test for the new `ToolkitError` variants (R13);
- the BIP 340 vector rows with aux = 0 run through the verb's own path, not only the helper.

The `--show-nonce` write-gate test is vacuous (I2).

### N2 (Nit). Fixtures and lists that enumerate verbs
Root `--help` snapshots, `.examples-build/Examples.md`, the gen-man page list and the
`cli_gui_schema` fixtures enumerate verbs and will need updating. Name them so the implementer is
not surprised.

## Lens 6: spec gaps (an implementer would guess)

### M9 (Minor). JSON and report shape
- The top-level JSON object is undefined: the summary counts, the R14 `exit_code`, the inferred
  variant (C1), whether `not-this-seed` and `unsigned` entries appear, and the error envelope.
- Is the §5a explanation printed on an atomic failure (a malformed PSBT, exit 2)? On the
  usage-error path it cannot be (R2).
- New `ToolkitError` variants follow the alphabetical rule (toolkit `CLAUDE.md`) and need rows in
  the R13 table test.

### M8 (Minor). The §5a and §5 text overstates or asserts unknowns
- "a few bits per signature" understates the risk. Low-entropy-nonce attacks (Dark Skippy, 2024)
  recover a whole seed from about two signatures. Say "as few as two signatures can carry the whole
  seed".
- "expected R n/a (device used auxiliary randomness)" asserts what the tool cannot know. Say "not
  the zero-aux nonce".
- "Most taproot signers do this" is a vendor claim, which §8 says the tool does not make. Drop it,
  or cite it.

### M10 (Minor). §8's first open item is closed
Bitcoin Core master `src/key.cpp:198-225` matches rust-secp256k1's scheme (checked during this
review). Record it, with the commit, and remove the bullet.

### N3 (Nit). §2 overstates libsecp's retry
The DRBG reruns when k is invalid *or* when signing fails (r = 0 or s = 0). Both cases are
negligible, but the wording is narrower than the code.

### N4 (Nit). Uncompressed keys
P2PKH with an uncompressed key: `partial_sigs` is keyed by `bitcoin::PublicKey`, which carries a
compressed flag, while `bip32_derivation` is keyed by `secp256k1::PublicKey`. Say that the
comparison ignores the flag, or that uncompressed keys are out of scope.

---

## Summary of findings

| ID | Severity | One line |
| --- | --- | --- |
| C1 | Critical | `auto` accepts both rfc6979 and low-R for each signature: a free bit, still `match` / exit 0 |
| C2 | Critical | The signature's sighash type is never checked against the request: up to about 3 free bits (and 64 vs 65 bytes on taproot), still `match` |
| I1 | Important | "Same txid" breaks `--signed-tx` for every input with a scriptSig; use `compute_ntxid` |
| I2 | Important | No secret-output write gate exists in the toolkit; the exit-8 row and its test cannot be built |
| I3 | Important | `verify_ecdsa` rejects high-S (normalise first); a high-S signature must not be `match` |
| I4 | Important | The derived key's binding to the prevout script or output key (and a missing merkle root) is unspecified |
| I5 | Important | Finalized inputs lose their derivation records; signature-to-key attribution and the annex are unspecified |
| I6 | Important | The `grind-not-first` search has no bound and could loop up to 2³² times on random nonces |
| I7 | Important | Fixtures that are random half the time leave the grind, negation and parity branches untested half the time |
| I9 | Important | The GUI manual is in this repo (same PR); the schema mirror needs a paired PR, not one after a release |
| M1-M11 | Minor | Scalar ranges and zeroization; ECDSA R vs r; sighash edges; exit classes and stdin; per-key `@i` paths; unreported outcomes; ECDSA/Schnorr exit asymmetry; §5a text; JSON shape; §8 closed; input formats; plus the re-signing recommendation |
| N1-N4 | Nit | A rewritten unsigned transaction; verb-list fixtures; retry wording; uncompressed keys |

(I8 is not used: the re-signing recommendation is filed as M-design rather than as a defect.)
