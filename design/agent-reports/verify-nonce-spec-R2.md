# R2 review: `design/SPEC_verify_nonce.md` (revision 3, 2026-11-28)

Reviewer: independent R2 re-review (opus), 2026-11-28.
Tree: mnemonic-toolkit `claude/project-thread-rxakb2` at `50191099`.
Scope: did the fold fix R1's Critical and Importants, and did it add a defect (above all a
false PASS, a contradiction between sections, or something unbuildable with the vendored
crates). Not a fresh audit. Spec not edited.

**Verdict: NOT GREEN. 0 Critical, 3 Important, 4 Minor, 2 Nit.**

## 1. R1 findings: fold status

| R1 | Status | Note |
| --- | --- | --- |
| C1 expectations from device PSBT | **fixed for the full modes** | `--unsigned-psbt` is the expectation source (§3 "Who supplies what"), `unsigned_tx` equality or ntxid, per-field equality → `device-altered-psbt` (2). Fields the device drops are harmless (finalizer removal is allowed by "where the device's PSBT has it"); fields it *adds* are not checked, see I2. §3b ignores the device's `sighash_type`. §7 extended. §8 tests present. The §3b weaker mode still reaches exit 0, see I1 |
| I1 attribution | fixed | Named-key binding for `partial_sigs`, `tap_key_sig`, `tap_script_sigs`, P2PKH/P2WPKH stacks; trial only for script stacks, on an S-normalised copy, after §4.3; a stack element verifying against no key is `invalid-signature`. §8 tests the `partial_sigs` cases. One wording gap on `tap_key_sig`, M1 |
| I2 raw `…00` | fixed | Raw length / last-byte check before `from_slice` (`crypto/taproot.rs:30-42` confirmed). PSBT_IN_TAP_KEY_SIG = 0x13 and PSBT_IN_TAP_SCRIPT_SIG = 0x14 are right. Buildability note: `psbt::raw::Pair::decode` is `pub(crate)` (`psbt/raw.rs:77,140`), so the walk is hand-written (compact-size key, compact-size value, 0x00 separator); trivial, Nit N2 |
| I3 `unsigned` | **partly fixed; see I3 below** | `unsigned` is 4 (decision 7), §5/§6/§8 agree. But "the records say should sign" is not a defined set: taproot records list internal and leaf keys together, so the rule either blocks every taproot input from exit 0 or leaves leaf / path choice free |

R1 Minors: M1 (pinned zero-aux, §4.4 and §4.5 step 5) fixed; M2 (own capped loop, 101 in §6)
fixed; M3 (raw bytes compared, §4.5 step 5) fixed; M4 (leaf version, leaf hash, CHECKSIG operand,
§4.3) fixed; M5 (`variant-not-pinned`) fixed; N1 citation fixed.

Checked and fine: `legacy_signature_hash` returns `UINT256_ONE` for the SINGLE bug
(`crypto/sighash.rs:1022-1037`), so "used as consensus does" is buildable; `p2wpkh_signature_hash`
and `p2wsh_signature_hash` exist (`:835`, `:857`); §5, §6 and §8 agree on the new verdicts and
reasons (`unsigned` 4, `variant-not-pinned` 1, `device-altered-psbt` 2, 65-byte `…00` 2).

## 2. Findings

### I1 (Important). §3b weaker mode can still exit 0 with every expectation chosen by the device
Without `--unsigned-psbt`, only `sighash_type` is neutralised. The device still chooses, and the
tool still accepts, the `unsigned_tx` (outputs, amounts), every `witness_utxo` (amount and spk:
unchecked, only `non_witness_utxo` is hash-checked), `tap_merkle_root`, the scripts and the
derivation records. Concrete false passes at exit 0:
- The device picks one of 2^k merkle roots, writes `spk = tap_tweak(P, root)` into the returned
  `witness_utxo`, and signs zero-aux over that. Binding (§4.3) passes because the spk is the
  device's own; the signature is deterministic; verdict `match`, exit 0, k bits carried (and the
  signature is invalid on chain).
- The same with the `witness_utxo` amount, or with which records it keeps: dropping the records
  of seed keys it chose not to sign with removes them from the `unsigned` set (decision 7 is
  defined against "the unsigned PSBT's records", which in §3b are the device's).
§7's "with a pinned `--variant`, a `match` ... carries no hidden bits" is then false, and §7's
disclosure sits in a list the operator reads after seeing `0`.
**Fix:** in §3b the best result is UNVERIFIED: a run without `--unsigned-psbt` sets bit 4
(reason `expectations-from-device`) on top of the verdicts, so it can never exit 0. State it in
§3b, the §6 exit table (4 row), §7 (scope the "no hidden bits" sentence to runs with
`--unsigned-psbt`) and §8 (a §3b run with all `match` → 4; a §3b run with a rewritten
merkle root and matching zero-aux signature → 4, not 0).

### I2 (Important). Fields and signatures the device *adds* are unchecked, and foreign named signatures are not verified
The equality rule covers only fields the unsigned PSBT holds. A device can add, in its returned
PSBT, extra `partial_sigs` / `tap_script_sigs` entries under any pubkey, extra records,
`unknown` or proprietary (0xFC) pairs, or global fields. §4.2 makes a named key that is not a
seed candidate `not-this-seed` ("listed, not counted"), and §4.5 (verification) is reached only
for seed keys, so such an entry is never verified and never bound to the input's script. The
device can therefore hand the coordinator a PSBT with e.g. `partial_sigs[<random key>] = <64
bytes of seed>`, while every real signature is deterministic: `match`, exit 0. This is the
signing output itself, not an out-of-band channel, and it answers the brief's "what if the
device's PSBT adds a field".
**Fix:** (a) With `--unsigned-psbt` and `--psbt`: the device's PSBT, with its signature fields
removed (`partial_sigs`, `tap_key_sig`, `tap_script_sigs`, `final_script_sig`,
`final_script_witness`) and with the finalizer's permitted removals applied to the unsigned copy,
must equal the unsigned PSBT pair for pair (globals, inputs, outputs, `unknown`, proprietary);
anything added is `device-altered-psbt` (2, naming the key type). (b) A named non-seed signature
is `not-this-seed` only when its key is a `CHECKSIG*` operand of that input's script (bound by
§4.3) and the signature verifies; otherwise `invalid-signature` (2) or `foreign-signature` (2).
(c) In a final stack, a signature-shaped element beyond what the script consumes is 2. Tests: an
extra `partial_sigs` entry under a key not in the script → 2; a proprietary pair added by the
device → 2; a valid cosigner `partial_sigs` already in the unsigned PSBT → `not-this-seed`,
exit unaffected.

### I3 (Important). "Should sign" is undefined, so `unsigned` either blocks every taproot spend or leaves path and leaf choice free
§4.2 defines `unsigned` as a seed key "that the unsigned PSBT's records say should sign". BIP 174
records do not say who should sign: `bip32_derivation` lists every key of the script and
`tap_key_origins` lists the internal key and every leaf key together (with their leaf hashes).
Read literally:
- A taproot input whose internal key and a leaf key both come from the seed (a recovery leaf,
  the common test setup) can never exit 0: a key-path spend leaves the leaf key `unsigned`, a
  script-path spend leaves the internal key `unsigned`. The same for a finalized k-of-n stack
  holding more seed keys than the threshold (§8's 2-of-3 with two seed keys is fine; three is not).
- Read per key rather than per (key, leaf), a key in two leaves is "signed" by either, so the
  choice of leaf is a free bit at exit 0; and key path versus script path is a free bit
  whenever the implementer exempts one of them.
Also, the internal key P is the record's key, while `tap_key_sig` is made by Q (M1): an
implementer can count P as `unsigned` even when the key-path signature matched.
**Fix:** define the signing set per input explicitly. Taproot: if the internal key is a seed
key, the key path is expected (P counts as signed by a `tap_key_sig` / key-path witness under
Q = tap_tweak(P, root)); a script-path signature there is `mismatch`, reason
`path-not-requested`. Otherwise every (seed x-only key, leaf hash) pair in `tap_key_origins` is
expected. ECDSA scripts: every seed key that is a `CHECKSIG*` operand; where a finalized stack
cannot hold them all (more seed keys than the threshold), the omission is `unsigned` (4) and §6a
says why. Restrict the set to inputs selected by `--input`. Tests: key-path P2TR with a seed
recovery leaf, key-path signed and matching → 0; the same signed by script path → 1; a seed key
in two leaves, one leaf signed → 4.

### M1 (Minor). `tap_key_sig` "named key (the output key)" is never a seed candidate as written
Candidates (§4.2) are record keys derived at their path, i.e. the internal key P; the key-path
signer is Q. Literally, every `tap_key_sig` is `not-this-seed`, the run finds no seed signature
and exits 2. Say: a `tap_key_sig` is attributed to the seed when `tap_internal_key` (from the
unsigned PSBT) is a seed candidate and §4.3's key-path binding holds; it is then checked under Q.

### M2 (Minor). Missing exit for `--signed-tx` without `--unsigned-psbt`
§3 says "Required with `--signed-tx`" but neither §3 nor the §6 64 row names the exit. Add it to
the 64 row ("`--signed-tx` without `--unsigned-psbt`") and a §8 test.

### M3 (Minor). Variant inference should skip signatures that already failed
Under `auto`, a deciding signature that is `sighash-not-requested` or `high-s` should not vote on
the variant (else a device can make the run report a variant its requested signatures never
showed, or trigger `variant-inconsistent` with an off-type signature). State that only signatures
that pass §4.5 steps 1-3 and are low-S decide.

### M4 (Minor). The device-altered list leaves out `tap_key_origins` leaf hashes and the outputs map
"records" should name `bip32_derivation` and `tap_key_origins` (key, fingerprint, path and, for
taproot, the leaf-hash set, which I3's signing set depends on). Folds into I2(a) if that is taken.

### N1 (Nit). §3b holds the `--origin-path` / `--network` paragraph
Lines 112-113 ("`--origin-path` takes the CLI-consistency name … No `--network`") belong to §3,
not §3b; and §3b precedes §3a. Move the paragraph and order 3a, 3b.

### N2 (Nit). Say the key-value walk is hand-written
`psbt::raw::Pair::decode` is `pub(crate)`; note in §4.1 that the walk reads compact-size key and
value lengths itself, so no one goes looking for a public decoder.

## 3. Summary

| ID | Severity | One line |
| --- | --- | --- |
| I1 | Important | §3b still exits 0: the device chooses `witness_utxo`, merkle root, records and outputs; cap §3b at 4 |
| I2 | Important | Added fields and foreign named signatures in the device PSBT are never checked or verified; a seed-carrying extra `partial_sigs` entry leaves exit 0 |
| I3 | Important | "Should sign" undefined: taproot with seed internal and leaf keys can never pass, or leaf / path choice stays free; define the signing set |
| M1-M4 | Minor | `tap_key_sig` attribution via P→Q; exit for `--signed-tx` without `--unsigned-psbt`; failed signatures vote on the variant; name the record fields |
| N1-N2 | Nit | misplaced §3b paragraph; hand-written walk |
