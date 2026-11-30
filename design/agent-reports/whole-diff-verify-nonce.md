# Whole-diff adversarial review: `mnemonic verify-nonce`

Reviewer: independent whole-diff execution review (risk set, post-implementation).
Diff: `git diff 7626a593..HEAD` on `claude/project-thread-rxakb2` (2189f0d9 feat, c2c05ee0 docs).
Spec: `design/SPEC_verify_nonce.md` rev 10 (GREEN at R9).
Date: 2026-11-29.

## Verdict

**NOT GREEN: 0 Critical, 5 Important, 6 Minor, 4 Nit.**

Four of the Important findings are false PASS paths: a device behaviour that carries a
free choice reaches exit 0. I confirmed each one by running the built binary
(`target/debug/mnemonic` from this branch) against fixtures made with the branch's own
test helpers. The probe crate is outside the repo, at `/tmp/claude-0/probe/tests/probe.rs`.
None of the four is Critical, because each needs either an unusual operator PSBT or a
transaction that standard policy or consensus would reject. All four still contradict
spec text, and the suite tests none of them.

What holds up well. Attribution by named key, the signing set, the variant inference and
voting, the high-S, grind-not-first and sighash-not-requested ordering, the §4.0 table
for input and output additions, the dropped-`non_witness_utxo` rule, the RFC 6979 and
low-R counters, BIP 340 parity and k recovery, and the verdict-to-bit mapping in
`finish()` all match the spec. I found no defect in `nonce.rs`. The 39
`cli_verify_nonce` tests pass (`cargo test --locked -p mnemonic-toolkit --test all --
cli_verify_nonce`, 0.96 s).

## Probe results (built binary, this branch)

| Probe | What the device did | Spec | Code |
| --- | --- | --- | --- |
| P1 | `--signed-tx` P2SH-P2WPKH, redeem script pushed with OP_PUSHDATA1 instead of a direct push | free choice, must not be 0 | **0** |
| P2a | operator PSBT's already-final input 1: device changed the signature in its `final_script_witness` | 2 (§4.0) | **0** |
| P2b | the same input: device dropped `final_script_witness` | 2 | **0** |
| P3 | seed internal key with no `tap_key_origins` record; device signs the key path with **random aux** and a seed leaf with zero aux | 2 (`unexpected-signature`, §4.2) | **0** (key path `not-this-seed`) |
| P7 | non-seed internal key; device *adds* a key-path signature (not held by the operator) | 2 (§4.2) | **0** (`not-this-seed`) |
| P4 | `--signed-tx` tapscript `pk(seed)` leaf with three extra empty elements | 2 (`unexpected-witness-data`) | **0** |
| P5 | `--signed-tx` P2WSH 1-of-2: seed signature included twice | 2 | **0** (two `match`es) |
| P6 | `--signed-tx` 2-of-3 with two seed keys, both signing; operator held cosigner C's signature (a forced drop) | 0 (forced drops are not counted, §4.0) | 4 |
| P8 | device-supplied `witness_utxo` with a P2TR program that is not a valid x-only key | 2 | **101** (panic) |

## Important

### I1. scriptSig push encoding is a free channel that reaches exit 0 (P1)

`verify_nonce/mod.rs:311-320` (`pushes`), used at `:1851` and `:2199`.

`pushes()` walks `script.instructions()`, which accepts non-minimal pushes: OP_PUSHDATA1,
2 and 4 for short data, and PUSHDATA1 with length 0 for an empty element. The ntxid
leaves out scriptSigs, so in `--signed-tx` mode the push opcode of every scriptSig
element is a free choice, worth about 2 bits per element. This covers P2PKH `[sig,
pubkey]`, P2SH and P2SH-P2WSH multisig, and the P2SH-P2WPKH or P2SH-P2WSH redeem-script
push. The P2SH-P2WPKH check `ss[0] == redeem` compares only the pushed data, not the
encoding. P1 exits 0. MINIMALDATA is a policy rule, not a consensus rule, so such a
transaction is valid but non-standard.

The spec's own words (§4.2: data "must be exactly what the script type needs") and the
review brief's "witness data" lens both cover this case.

**Fix:** require a minimally encoded scriptSig. Either rebuild it from the parsed pushes
with `Builder::push_slice` and compare the bytes with the device's scriptSig, or parse
with `instructions_minimal()`. Refuse any other encoding as `unexpected-witness-data`.
Add a test with one PUSHDATA1 element for P2PKH and one for P2SH-P2WPKH, each expecting 2.

### I2. Final data already in the operator's PSBT is never compared (P2a, P2b)

`mod.rs:219-221` (`is_sig_type` includes 0x07 and 0x08), `:497-513`, `:2392-2399` (`held`
keeps only 0x02, 0x13 and 0x14), `:2182`.

`compare()` sets aside `final_script_sig` and `final_script_witness` in both copies, and
`finalized[i]` is true only when the device *gained* finals. So when the operator's PSBT
already has an input finalized (a coinjoin or payjoin input, or an input from another
wallet):

- the device can drop the final data (P2b, exit 0, no note), or
- it can replace the final data with another stack, which then becomes the signature
  source (P2a: a changed cosigner signature inside the final witness, exit 0).

`held` never includes signatures inside the operator's finals, so the cosigner rule
does not apply to them. Spec §4.0 says: "every signature already in the operator's PSBT
(a cosigner's) must reappear unchanged in the device's copy, or in its final stack …
else 2". Changed or dropped values are also "never: 2".

**Fix:** set 0x07 and 0x08 aside only when the operator's copy lacks them. When the
operator's copy has them, require the device's values to be byte-identical; otherwise
report `device-altered-psbt` for that input. Add a test for the P2a and P2b shapes.

### I3. A key-path signature by a non-seed output key is accepted as `not-this-seed` (P3, P7)

`mod.rs:1682-1694`, the `else if self.tap_verifies(c, &item.raw, &q, None)` branch of
`Who::TapKey`.

Spec §4.2 lists `not-this-seed` only for a key that "is a `CHECKSIG*` operand of that
input's script (or leaf)", and makes anything else 2. Q is not a CHECKSIG operand, and
the code checks only that the signature verifies. Two consequences:

- **P3 (realistic):** an operator PSBT that names the internal key but has no
  `tap_key_origins` record for it, plus a seed leaf key with a record. `internal_seed` is
  `None`, so the device's **random-aux key-path signature by the seed** is filed as
  `not-this-seed`. The device's zero-aux leaf signature then satisfies the signing set,
  and the run exits **0** with a nonce the tool never judged.
- **P7:** any device-added key-path signature by a key the device holds but the seed does
  not derive gets the same result.

The branch exists for the held case, a coordinator's key-path signature that the operator
already had. That case is handled by `held_by_key(&[0x13])` just above.

**Fix:** in that branch, give `not-this-seed` only when the operator's PSBT held this
exact `tap_key_sig` (byte-identical). Otherwise return
`unexpected-signature`. Also, when `tap_internal_key` is present with no
`tap_key_origins` record and no `--origin-path` covers it, a verifying key-path signature
deserves at least a `no-key-info`-style error rather than silent attribution. Add the P3
fixture as a test expecting 2.

### I4. Stacks are not checked as a satisfaction: extra empties or duplicate signatures exit 0 (P4, P5)

`mod.rs:2004-2015` (tapscript loop: `if e.is_empty() { continue; }` with no bound) and
`:1877-1901` (`script_stack`: no count against the multisig m).

The implementer's reading, "empty tapscript elements allowed", allows any number of
empties anywhere. P4 (three extra empties around a `pk()` leaf signature) exits 0. In
ECDSA multisig, P5 (the same seed signature twice in a 1-of-2) exits 0 with two
`match`es. More signatures than m, and repeated signatures, are not refused either.

Both stacks fail consensus (CLEANSTACK in segwit v0 and tapscript, and CHECKMULTISIG
consuming exactly m signatures). That limits on-chain exfiltration, which is why this is
not Critical. Still, the run reports 0 for a device that emitted a malformed spend. §8
names "witness with an extra element → 2", and §4.2 allows only "the multisig dummy
empty element" as non-signature data.

**Fix, minimal and without an interpreter:**

- CHECKMULTISIG: require exactly m signature elements after the dummy, and no repeats.
- Tapscript: require exactly one stack element per CHECKSIG* operand of the leaf, in
  operand order. An empty element is allowed only for an operand with no signature, and
  only in pk() and multi_a-shaped leaves.
- Refuse any other leaf shape as unsupported (2).

Alternatively, run `miniscript`'s interpreter if it is already in the dependency graph.
Add P4 and P5 as tests expecting 2.

### I5. GUI manual misstates verdicts and exit bits for the core threat

`docs/manual-gui/src/40-mnemonic/4p-verify-nonce.md:21-23, 25-29`.

- "A device that uses random nonces (or random BIP 340 auxiliary data) is reported
  *unverifiable*, not as a failure: those signatures may be fine". For ECDSA a random
  nonce is `mismatch` (1, decision 6). That is exactly the Dark-Skippy carrier, and the
  page tells users it "may be fine".
- "1 a mismatch (… or a requested key or path left unsigned)". `unsigned` is 4.
  `path-not-requested` is a signature on the wrong path, not a missing one.
- "4 … (a random nonce …)". Only random *taproot* aux gives 4.

The CLI manual section (`41-mnemonic.md`) is correct.

**Fix:** align the page with §5 and §6: random ECDSA nonce gives 1, random taproot aux
gives 4, and `unsigned` gives 4.

## Minor

- **M1. Forced cosigner drops are counted (P6).** `mod.rs:1515-1517` raises
  `cosigner-signature-omitted` whenever a held ECDSA cosigner signature is absent and the
  stack is non-empty. It does not check whether the signing set's required signatures
  already fill the threshold. An honest 2-of-3 device holding two seed keys gets 4, but
  §4.0 says "a forced drop … is not counted", so the right answer is 0.
  **Fix:** count the note only when `|seed signing-set members| + |held cosigners kept| <
  m` would have left room for the dropped signature, that is, when m exceeds the number
  of signing-set signatures.
- **M2. Reachable panic (P8), exit 101 on malformed input.** `mod.rs:1661`
  (`c.q.expect("p2tr")`) and `:2283` (`q.expect("p2tr")`). A P2TR spk whose 32-byte
  program is not a valid x-only key panics. Such an spk can come from the operator's own
  PSBT or from a `utxo-from-device` `witness_utxo`. **Fix:** when `output_key()` returns
  `None` in `one_input`, report a `binding` error (2).
- **M3. The held-cosigner check is skipped for inputs outside `--input`.** The comment at
  `mod.rs:2138` says out-of-scope §4.0 errors still count, and they do for `compare()`.
  The held-signature check (`:1502-1565`) runs only inside `input()`, so a dropped or
  changed cosigner signature on an out-of-scope input goes unreported. **Fix:** run the
  held-signature comparison in `compare()` for every input, or note that `--input`
  narrows it.
- **M4. Spec-level gap, flagged for the spec owner.** A seed key that is a CHECKSIG
  operand but has no record and no `--origin-path` (for example the second seed key of a
  P2WSH multisig) gets its device signature reported `not-this-seed`, and it is not in
  the signing set. A random-nonce signature by it therefore leaves the run at 0. The
  code follows §4.2 here. §7 should list the case, or the run could carry a note when a
  verifying `not-this-seed` signature was device-added rather than held.
- **M5. JSON write failure exits 2 instead of 32.** `cmd/verify_nonce.rs:497` maps a
  `serde_json::to_writer_pretty` error, which includes a broken stdout, to
  `ToolkitError::VerifyNonce` (2). §6 says 32 for an unwritable stdout. **Fix:** map
  `e.is_io()` to `ToolkitError::Io`.
- **M6. Tests that assert less than their names.**
  - `finalized_2of3_surplus_cosigner_omitted` (tests `:1319`): the exit 4 is already
    forced by `device-finalized-psbt`, so only the note assertion tests the rule.
  - `match_per_script_type_rfc6979_low_r` (`:834-839`): runs a text report and discards
    it (`let _ = text`).
  - `argv_secret_and_show_nonce`: does not check that the advisory follows the report.
  - No test covers I1-I4 or M1-M3.

## Nit

- **N1.** `Xpriv` is `Copy`: `cmd/verify_nonce.rs:260` leaves an unscrubbed copy of the
  master key in `run`'s frame, and `Config::drop` (`mod.rs:91-101`) scrubs only the
  copy held in `cfg`. This is best effort per §4.6, but the comment implies more.
- **N2.** `mod.rs:2261` requires `non_witness_utxo` for bare P2SH as well as P2PKH. The
  §4.3 P2SH row asks only that the redeem script hash to the spk, which the operator's
  own `witness_utxo` can supply. The extra strictness is defensible; a one-line spec or
  manual mention would do.
- **N3.** The GUI page's step 3 says the summary is "followed by … the variant". The
  text prints the variant line before the summary.
- **N4.** `legacy-sighash-single-bug` is emitted in `notes` (JSON) but is not one of the
  §6 note names. Harmless, but it is undocumented in the manual's JSON list.

## Implementer interpretations, judged against the spec

| Interpretation | Judgement |
| --- | --- |
| Annex always refused | Correct. A PSBT v0 has no annex field, so "an annex the operator's PSBT did not carry" is every annex. |
| Empty tapscript elements allowed | Needed for multi_a dissatisfactions, but unbounded as written: I4. |
| Hash-fixed scripts may come from the stack | Acceptable. A script fixed by the spk or program hash carries no choice, and the PSBT copy wins when present (`check_script`). |
| Legacy kinds require `non_witness_utxo` | Matches the P2PKH row. Stricter than the P2SH row: N2. |
| Script-path-only on a seed-internal-key input gives 1 with no extra `unsigned` | Matches §4.2 and the §8 line "script-path signature only → `path-not-requested` (1)". |
| Whole-run errors for `unsigned_tx` mismatch, ntxid and `--input` range | Matches §6 ("prints the error only"). |
| Global and output map differences listed as errors while inputs are still checked | Matches §5 ("An input error stops that input only"); exit 2 either way. |

## Lenses covered

1. **False PASS in mod.rs and raw.rs.** I1-I4, M4. `raw.rs` is sound: duplicate keys
   are refused, trailing bytes are refused, the typed parse enforces minimal varints,
   and v2 is refused by name.
2. **Crypto in nonce.rs.** No findings. Checked:
   - RFC 6979 counters: counter 0 has no extra data, and LE32(c) goes in a 32-byte
     buffer.
   - Low-R stops at the first counter, equal to `sign_ecdsa_low_r` (tested).
   - `find_grind_counter` excludes the first counter.
   - BIP 340 negation of d (odd P), and k recovered with even R (tested).
   - z and e reduced mod n before `Scalar`.
   - s^(n-2) by MSB-first square-and-multiply.
3. **Secrets.** No k without `--show-nonce`. The advisory is emitted after the report
   with the exit code unchanged. A secret on argv is refused by the global guard (8,
   tested). The seed, entropy and `--from` value are Zeroizing. N1.
4. **Exit and JSON contract.** Bits are correct. The JSON `exit_code` is checked
   against the process exit in every `run()` call. M2, M5.
5. **Tests.** M6.
6. **Docs.** The CLI manual is accurate except that its "Stack shapes are checked
   strictly" overstates I4. The GUI page has the errors in I5.
