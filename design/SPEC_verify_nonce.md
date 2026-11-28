# SPEC: `mnemonic verify-nonce` (signing-device deterministic-nonce check)

Status: revision 2, 2026-11-28 (R0 findings folded, §10). Decisions 1-5 accepted by
Brian 2026-11-28, plus the explanation requirement (§6a). Decision 5 is refined by the
R0 re-signing recommendation (§2, §8): still no new dependency, and now no home-grown
nonce code either.
Baseline: toolkit branch `claude/project-thread-o57s2k` (PR #228, summable exit codes)
at `89b58a98`. Vendored: bitcoin 0.32.8, secp256k1 0.29.1, secp256k1-sys 0.10.

## 1. Summary

A new toolkit verb, `mnemonic verify-nonce`. Given a test seed and the PSBT a signing
device signed, it derives each signing key, re-signs each message the device signed with
the linked libsecp256k1 under each recognised deterministic scheme, and compares the
device's signature with the expected one byte for byte. It reports the expected and the
observed nonce (as public values by default) and a verdict per signature.

The comparison means something only for deterministic schemes: RFC 6979 for ECDSA
(legacy and segwit v0), and BIP 340 with all-zero auxiliary data for Schnorr (taproot).
A taproot signature that is not the zero-aux one is "unverifiable": BIP 340 recommends
random aux, and then nothing outside the device can predict the nonce.

Why the toolkit: it reads seeds over stdin with argv hardening (`--from phrase=-`),
derives BIP 32 keys, links rust-bitcoin and libsecp256k1, and has `verify-message`.

Decisions:

1. Verb name `verify-nonce` (accepted).
2. The PSBT is required; a device that returns only a finished transaction is handled
   with the unsigned PSBT plus `--signed-tx` (accepted).
3. Public nonce values by default; nonce scalars k only with `--show-nonce` (accepted).
4. Low-R grinding is recognised only at the first counter that yields a low r (accepted),
   and the variant is a property of the device, held constant across a run (§4.4, R0 C1).
5. No new dependency (accepted). Refined: expected signatures come from libsecp256k1's
   own signing functions, not from a reimplementation of RFC 6979 or BIP 340.
6. (Author's call, open to Brian.) An ECDSA signature matching no deterministic scheme is
   NO (1), while a non-zero-aux taproot signature is UNVERIFIED (4). Reason: RFC 6979 is
   the norm for ECDSA and a non-deterministic ECDSA nonce is a definite "no, not
   deterministic", whereas BIP 340 itself recommends randomness, so for taproot the tool
   simply cannot say.

## 2. Background

Every signature uses a one-time secret scalar k with R = k·G. Knowing the private key d
and the message, k can be solved for; a device that controls k can leak d through it.
Low-entropy-nonce attacks (Dark Skippy, 2024) recover a whole seed from about two
signatures.

**ECDSA.** Signature (r, s), r = x(R) mod n, sighash z (reduced mod n):
k = s⁻¹ (z + r·d) mod n. libsecp256k1 always emits low S (s ≤ n/2).

RFC 6979 §3.2 (libsecp `nonce_function_rfc6979`, vendored `secp256k1.c`): HMAC-SHA256
DRBG over the 32-byte key ‖ the message reduced mod n ‖ optional 32 bytes of extra data
(§3.6). The DRBG continues if k is invalid or signing fails (r = 0 or s = 0); negligible.

**Low-R grinding.** Sign with no extra data; while the compact r has its top bit set,
re-sign with extra data = LE32 counter (1, 2, …) in a 32-byte zero buffer. Vendored
rust-secp256k1 `sign_grind_with_check` (`secp256k1/src/ecdsa/mod.rs`), exposed as
`sign_ecdsa_low_r`; Bitcoin Core master `src/key.cpp` lines 198-225 do the same (read by
the R0 reviewer). `sign_ecdsa_with_noncedata(msg, sk, &LE32(c))` signs at counter c.

**Schnorr (BIP 340).** s = k + e·d with e = H_challenge(R ‖ P ‖ m) reduced mod n, so
k = s − e·d mod n, after BIP 340's negation of d (P odd y) and k (R odd y). k =
H_nonce(t ‖ P ‖ m), t = d XOR H_aux(a). libsecp treats NULL aux as a = 0
(`nonce_function_bip340`, precomputed H_aux(0³²)), so `sign_schnorr_no_aux_rand` is the
zero-aux signature.

Taproot key path: the key is the BIP 341 tweaked key Q = P + H_TapTweak(P ‖ merkle_root)·G.
Script path: the leaf key, untweaked; the sighash commits to the leaf hash.

## 3. Command line

    mnemonic verify-nonce --from phrase=- --psbt signed.psbt [OPTIONS]
    mnemonic verify-nonce --from phrase=- --psbt unsigned.psbt --signed-tx signed.hex [OPTIONS]

| Flag | Meaning |
| --- | --- |
| `--from <node>=<value>` | Required. Test seed, grammar and code of `restore --from` (`phrase=`, `entropy=`, `ms1=`, `seedqr=`); `-` = stdin, `@env:VAR`. A literal secret on argv is refused by the argv guard (exit 8) unless `--allow-argv-secret` |
| `--passphrase <-\|@env:VAR>` / `--passphrase-stdin` | BIP 39 passphrase, as on `restore` |
| `--language <LANG>` | Wordlist for `phrase=`, as on `restore` |
| `--psbt <FILE\|->` | Required. BIP 174 PSBT v0. Binary when the first five bytes are `70 73 62 74 ff` (sniffed before any whitespace handling); otherwise ASCII whitespace is trimmed and the text is base64. A PSBT v2 (BIP 370) is refused by name (2) |
| `--signed-tx <FILE\|->` | Signed transaction, hex, surrounding whitespace trimmed. `--psbt` is then the unsigned PSBT given to the device. The two must have the same `compute_ntxid()` (scriptSigs and witnesses blanked), else 2. The transaction's scriptSigs and witnesses are the signature source; the PSBT supplies prevouts, scripts and records |
| `--origin-path <[@i=]PATH>` | Master-to-key path. Bare `PATH`: tried for every input. `@i=PATH`: input i only; repeatable, also several for one input (e.g. a multisig holding two seed keys). Used where the PSBT has no derivation record for a key. Malformed: 2 (listed in `INPUT_VALUE_ARGS`) |
| `--input <i>` | Repeatable. Check only these inputs. Not a number: 64; out of range for the PSBT: 2, before any report |
| `--variant <auto\|rfc6979\|rfc6979-low-r\|bip340-zero-aux>` | Expected scheme (§4.4). Default `auto` |
| `--show-nonce` | Also print the nonce scalars k (§3a) |
| `--json` | One JSON object instead of the text report (§6) |
| `--no-explain` | Leave out the nonce-type explanation (§6a) |

Stdin: at most one of `--from …=-`, `--passphrase -`, `--passphrase-stdin`, `--psbt -`,
`--signed-tx -` may read stdin; two is a usage error (64), following `parse.rs`'s existing
rule. `--origin-path` takes the CLI-consistency name (tk-6) ahead of the toolkit-wide
rename of `--origin`. No `--network`: nothing here depends on it.

### 3a. Secret output

R and r are public. k with its signature yields the private key. With `--show-nonce`
the verb prints the scalars, then emits
`emit_output_class_advisory(PrivateKeyMaterial)` on stderr after the report, exactly as
`convert --to phrase` does; the exit code is unchanged. There is no destination gate in
the toolkit today, so none is specified here.

## 4. Algorithm

### 4.1 Collect signatures

Sources per input, in order: with `--signed-tx`, the transaction's scriptSig and witness
(the PSBT's own partial or final fields are ignored for signatures; if the PSBT also holds
signatures that differ, 2); otherwise `final_script_sig` / `final_script_witness` when
present (a PSBT holding both partial and final data for an input: the final data wins, and a
partial signature that disagrees with it is 2); otherwise `partial_sigs`, `tap_key_sig`,
`tap_script_sigs`.

Signature-shaped elements of a scriptSig or witness are DER plus one sighash byte
(ECDSA) or 64 / 65 bytes (Schnorr). A taproot annex (last witness element starting 0x50,
with ≥ 2 elements) is parsed and passed to the sighash.

### 4.2 Find the seed's keys

Candidate keys for an input: every `bip32_derivation` / `tap_key_origins` record whose
fingerprint is the seed's master fingerprint, derived at its path; a derived key that
differs from the record's key is 2 (`derivation-mismatch`). Then each `--origin-path`
for the input. Keys are compared as 33-byte compressed keys (an uncompressed P2PKH key is
out of scope: 2, named).

A finalized PSBT normally has its records removed (BIP 174 finalizer). With no record and
no `--origin-path`, the input is reported `no-key-info` and the run's message points to
`--signed-tx` with the unsigned PSBT (which keeps the records), or to `--origin-path`.

Attribution is by trial: each signature is verified against each candidate key; the
pairs that verify are checked. A signature that verifies against no candidate is
`not-this-seed` (listed, not counted). A candidate key with a record but no signature is
`unsigned` (listed, no bit).

### 4.3 Bind the key to the coin, rebuild the message

Before checking a signature the derived key must be able to spend the prevout:

| Script type | Binding check | Sighash |
| --- | --- | --- |
| P2PKH | hash160(key) = spk program; `non_witness_utxo` hashes to the prevout txid | legacy, scriptCode = spk |
| P2SH (bare script) | redeem script hashes to the spk; key occurs in it | legacy, scriptCode = redeem script |
| P2WPKH | hash160(key) = program | BIP 143 via `p2wpkh_signature_hash(spk)` |
| P2SH-P2WPKH | redeem script is P2WPKH of the key and hashes to the spk | BIP 143 with the redeem script |
| P2WSH, P2SH-P2WSH | witness script hashes to the program (and the redeem script to the spk); key occurs in it | BIP 143, scriptCode = witness script |
| P2TR key path | tap_tweak(key, `tap_merkle_root`) = output key in the spk. Without a merkle root, the no-script tweak (BIP 86) must reproduce the spk, else 2 (`merkle-root-missing`) | BIP 341 key spend |
| P2TR script path | the leaf (from `tap_scripts` / the control block) contains the x-only key, and the control block commits to the output key | BIP 341 script spend with the leaf hash |

Any binding failure is 2 and named. Prevouts come from `witness_utxo`, or from
`non_witness_utxo` (which must hash to the input's prevout txid). BIP 341 needs every
input's prevout (`Prevouts::All`), except with ANYONECANPAY (`Prevouts::One`); a missing
one is 2 for that input. A script containing OP_CODESEPARATOR is unsupported (2, named).
The sighash bytes go to `Message::from_digest` as computed, not reversed.

Sighash edge cases: the legacy SIGHASH_SINGLE out-of-range value (1) is used as
consensus does and flagged; taproot SIGHASH_SINGLE without a matching output is invalid
(BIP 341), reported `invalid-signature`.

### 4.4 Requested sighash and the device's variant

**Requested sighash (R0 C2).** The requested type is the input's PSBT `sighash_type`;
absent, it is ALL for ECDSA and DEFAULT for taproot. A signature of any other type is
`mismatch`, reason `sighash-not-requested`, whatever its nonce: the type is otherwise a
free choice of the device (up to about 3 bits, plus taproot's 64-byte DEFAULT versus
65-byte ALL). A 65-byte taproot signature where DEFAULT was implied is not requested.

**Variant (R0 C1).** An ECDSA signature is *deciding* when its counter-0 signature has a
high r: then `rfc6979` and `rfc6979-low-r` expect different signatures. A non-deciding
signature (counter-0 r already low) agrees with both.

- `--variant rfc6979` / `rfc6979-low-r`: each ECDSA signature is compared with that
  variant's expected signature only.
- `--variant auto`: the variant is inferred from the deciding signatures. If they all
  agree, that is the run's variant and it is printed, with a line telling the operator to
  pin `--variant <it>` on later runs (only a pinned variant closes the choice across
  runs). If deciding signatures disagree, every deciding signature is `mismatch`, reason
  `variant-inconsistent`. With no deciding signature the variant prints as
  `rfc6979 (low-R not distinguishable in this run)`.
- `--variant bip340-zero-aux` applies to taproot; `rfc6979*` variants apply to ECDSA. A
  variant for the other algorithm does not constrain it.

### 4.5 Per-signature check

1. Parse; if ECDSA with high S, normalise a copy to verify (libsecp rejects high S).
2. Verify against the bound key and the rebuilt sighash; failure is `invalid-signature`
   (2), no nonce reported.
3. Check the requested sighash (§4.4).
4. Expected signatures, by libsecp256k1:
   - ECDSA counter 0: `sign_ecdsa(msg, sk)`;
   - ECDSA low-R: `sign_ecdsa_low_r(msg, sk)` (expected loop length 2; capped at counter
     256, beyond which is `Internal`, 101);
   - Schnorr: `sign_schnorr_no_aux_rand(msg, keypair)`, with the key-path keypair tweaked
     by `tap_tweak` (libsecp handles parity).
5. Compare byte for byte (compact r‖s for ECDSA, 64 bytes for Schnorr):
   - equal to the run's variant expectation → `match`;
   - ECDSA high S whose normalised form equals an expectation → `mismatch`, reason
     `high-s` (the sign of s was a free choice);
   - ECDSA equal to `sign_ecdsa_with_noncedata(LE32(c))` for some c in 1..=1024 that is
     not the first low-R counter → `mismatch`, reason `grind-not-first` (search bounded at
     1024; above, plain `mismatch`);
   - ECDSA otherwise → `mismatch`;
   - Schnorr otherwise → `unverifiable`.

### 4.6 Nonce values shown

- ECDSA: expected r and observed r (32-byte x-coordinates, public). With `--show-nonce`,
  observed k = s⁻¹(z + r·d) and expected k by the same formula on the expected signature
  (both low-S-adjusted, so a match shows equal k).
- Schnorr: expected R and observed R (x-only, public); for `unverifiable` the expected
  line reads "zero-aux R …, not what the device used". With `--show-nonce`, k = s − e·d
  with d the parity-normalised secret of the (tweaked) keypair.

Arithmetic: `SecretKey::mul_tweak`, `add_tweak`, `negate`; s⁻¹ = s^(n−2) by
square-and-multiply; z and e reduced mod n (one conditional subtraction) before
`Scalar::from_be_bytes`; a zero intermediate maps to `Internal`. `SecretKey` is `Copy` and
`Scalar` arithmetic is not constant time, so secret hygiene is best effort: the seed and
owned buffers are `Zeroizing`, the keys are a test seed's.

## 5. Verdicts

| Verdict | Meaning | Bit |
| --- | --- | --- |
| `match` | identical to the run's deterministic expected signature | 0 |
| `mismatch` | valid, but not the expected signature (reason: `sighash-not-requested`, `variant-inconsistent`, `high-s`, `grind-not-first`, or none) | 1 |
| `unverifiable` | taproot signature that is not the zero-aux one | 4 |
| `invalid-signature` | does not verify against the bound key and the PSBT's sighash | 2 |
| `not-this-seed` | verifies against no seed key; listed, not counted | none |
| `unsigned` | a seed key with a record but no signature; listed | none |

Input-level errors (2, named): `derivation-mismatch`, `merkle-root-missing`,
binding failures, missing prevout, OP_CODESEPARATOR, uncompressed key, `no-key-info`.
An input error stops that input only; the others are still reported.

## 6. Output and exit codes

Text: one block per checked signature, the summary, then the explanation (§6a).

    input 0  p2wpkh  ecdsa  SIGHASH_ALL  m/84h/1h/0h/0/3
      expected r  a1…  (rfc6979-low-r, counter 2)
      observed r  a1…
      verdict     match
    input 1  p2tr key path  schnorr  SIGHASH_DEFAULT  m/86h/1h/0h/0/0
      expected R  4f…  (zero-aux, not what the device used)
      observed R  9c…
      verdict     unverifiable
    variant: rfc6979-low-r (inferred from 1 deciding signature); pin --variant rfc6979-low-r on later runs
    summary: 2 signatures from this seed; 1 match, 0 mismatch, 1 unverifiable, 0 invalid

JSON: `{ "verb": "verify-nonce", "variant": {"requested", "inferred", "deciding"},
"signatures": [ … ], "inputs": [ {"input", "error"} ], "summary": {"match", "mismatch",
"unverifiable", "invalid", "not_this_seed", "unsigned"}, "explanations": [ … ],
"exit_code": N }`. Each signature: `input`, `script_type`, `algorithm`, `sighash_type`,
`origin_path`, `pubkey`, `expected_nonce`, `observed_nonce`, `variant`, `grind_counter`,
`verdict`, `reason`, and `expected_k` / `observed_k` only with `--show-nonce`.
`exit_code` follows the exit spec's R14 rule.

Exit codes (constellation summable scheme, `SPEC_constellation_exit_codes.md` rev 6):

| Code | Class | When |
| --- | --- | --- |
| 0 | OK | ≥ 1 signature checked and all `match` |
| 1 | NO | ≥ 1 `mismatch` |
| 2 | INVALID | ≥ 1 `invalid-signature` or input error; malformed PSBT or transaction; ntxid differs; PSBT v2; no signature from this seed (the message gives the computed master fingerprint and suggests checking the passphrase); `--origin-path` disagreeing with a record, or `--input` out of range |
| 4 | UNVERIFIED | ≥ 1 `unverifiable` |
| 8 | REFUSED | a secret on argv (argv guard) |
| 32 | IO | unreadable file, unwritable stdout |
| 64 | USAGE | bad command line, two stdin readers; never combined |

Bits combine (mismatch + unverifiable = 5). Nothing checked is 2, never 0. A malformed
PSBT or another whole-run failure prints the error only: no report, no explanation.
An `--origin-path` that disagrees with the PSBT's own record is 2, not 1: it says the
inputs disagree with each other, not that the device failed.

New `ToolkitError` variants are added alphabetically and get rows in the R13 exit-code
table test.

### 6a. Explaining the nonce types (every report)

Every report ends with a short explanation of all nonce types, taproot included; types
seen in the run are marked `[seen]`. `--no-explain` suppresses it. Fixed text; it changes
no verdict and no exit code. Text form: after the summary, on stdout. JSON: an
`explanations` array of `{ "type", "seen", "text" }`, absent under `--no-explain`.

| Type | Text |
| --- | --- |
| `nonce` | Every Bitcoin signature uses a one-time secret number, the nonce. Anyone who knows the nonce of a signature can compute the private key, and a device that chooses its nonces can hide your seed in them: as few as two signatures can carry the whole seed, in transactions that look normal. A deterministic nonce is computed from the key and the transaction alone, so there is nothing left to choose and nothing to hide in. |
| `rfc6979` | Legacy and segwit v0 inputs sign with ECDSA. RFC 6979 makes the nonce a fixed function of the private key and the transaction hash. Signing the same transaction twice gives the same signature, and this tool can recompute it exactly. |
| `rfc6979-low-r` | Bitcoin Core and others re-sign with a counter until the signature's r value is small, which saves one byte. It stays deterministic only if the device always grinds and always stops at the first counter that works. This tool checks both, but a single run cannot rule out a device that chooses per run whether to grind: pin --variant on later runs. |
| `ecdsa-other` | Some devices use a random nonce, or an anti-exfil protocol where your computer adds randomness the device must commit to. Both are legitimate designs, but they are not deterministic, so this tool reports them as a mismatch. Ask the vendor which scheme the device documents. |
| `bip340-zero-aux` | Taproot inputs sign with Schnorr (BIP 340). Its nonce is computed from the key, the transaction and 32 bytes of auxiliary data. When the device sets that data to zero, the nonce is deterministic and this tool checks it exactly. |
| `bip340-random-aux` | BIP 340 recommends fresh random auxiliary data, as protection against side-channel and fault attacks. A device that follows it makes a nonce no one outside the device can predict, so this tool reports unverifiable: neither a pass nor a fail. |
| `sighash` | The device must also sign with the sighash type the PSBT asked for. Any other type changes what the signature authorises and is a free choice that could carry hidden bits, so it is a mismatch. |
| `scope` | A match covers only the signatures tested here, with this test seed. It cannot show how the device behaves with your real seed or in future, so never treat it as a certificate. |

## 7. What a pass proves, and what it cannot

With a pinned `--variant`, a `match` proves the device produced the one signature the
scheme allows for the requested sighash, so it carries no hidden bits. Under `auto`, a
single run proves the signatures are consistent with one deterministic scheme.

It does not prove: behaviour on other seeds, networks, amounts or later signatures; that
a published test seed is not special-cased (use a fresh seed made outside the tool, never
"abandon … about" or BIP vector seeds); anything about the real seed; absence of other
leak channels (change, fee, SD card, QR, USB, radio); that the returned unsigned
transaction equals the one sent (compare it yourself, or use `--signed-tx` with your own
unsigned PSBT, whose ntxid is checked); malice on a mismatch; anything for random-aux
taproot signing.

Follow-up idea: the same PSBT signed twice by a deterministic device gives identical
signatures; this needs no seed.

## 8. Tests (RED first)

Fixtures are chosen by search and their properties asserted in the test (R0 I7): a
counter-0 high-r message whose first low-R counter is ≥ 2; one raw-high-s and one
raw-low-s case; internal key, output key and nonce R each with odd and even y.

- `match` per script type of §4.3 under `rfc6979` and `rfc6979-low-r`
- taproot key path (with and without a merkle root) and script path, zero aux → `match`; random aux → `unverifiable` (4)
- mixed run (one deciding signature ground, one not) under `auto` → `variant-inconsistent` (1); pinned variant against the other → 1
- signature with a non-requested sighash type → `sighash-not-requested`; taproot 65-byte ALL where DEFAULT implied → same
- high-S signature → `high-s` (1)
- later grind counter → `grind-not-first`; random-nonce ECDSA → `mismatch` and the run finishes in under 2 s
- tampered signature → `invalid-signature` (2); no seed signature → 2 with the fingerprint in the message
- `--signed-tx` P2SH-P2WPKH → `match` (ntxid); different ntxid → 2
- finalized P2WSH 2-of-3 holding two seed keys, via `--origin-path @0=… @0=…` → two `match`es; finalized with no records and no path → `no-key-info` (2)
- legacy SIGHASH_SINGLE bug; `non_witness_utxo` hash mismatch → 2; missing taproot prevout → 2, and with ACP → checked
- `--origin-path` fallback; disagreeing with a record → 2; `--input` out of range → 2; two stdin readers → 64
- binary PSBT containing 0x09/0x0a/0x20 reads intact; PSBT v2 → 2 named
- secret on argv → 8, nothing printed; `--show-nonce` prints k and the advisory line, exit unchanged
- mismatch + unverifiable → 5; JSON `exit_code` equals the process exit
- explanation: all eight entries with the right `seen` marks in text and JSON; `--no-explain` removes them and nothing else
- BIP 340 `test-vectors.csv` zero-aux rows reproduced through the verb's Schnorr path
- R13 exit table rows for the new error variants

Also updated: root `--help` snapshots, `gen-man` page list, `cli_gui_schema` fixtures,
examples lists that enumerate verbs.

Process: risk set. Same PR updates the toolkit manual (`41-mnemonic.md`) and the GUI
manual (`docs/manual-gui/`, new verify-nonce page plus the overview list). A paired
mnemonic-gui PR updates `src/schema/mnemonic.rs`.

## 9. Open questions

- Which devices use which scheme: a measurement for the tool, not a vendor claim.
- PSBT v2, anti-exfil sessions, MuSig2: out of scope for v1.
- Decision 6 (ECDSA no-match 1 versus taproot 4) awaits Brian's confirmation.

## 10. Review record

| Round | Verdict | Report |
| --- | --- | --- |
| R0 | NOT GREEN: 2 Critical, 8 Important, 12 Minor, 4 Nit | `agent-reports/verify-nonce-spec-R0.md` |

R0 fold: C1 §4.4 variant; C2 §4.4 sighash; I1 ntxid; I2 advisory not gate (§3a); I3
high-S (§4.5); I4 binding (§4.3); I5 finalized and annex (§4.1-4.2); I6 bounds (§4.5);
I7 fixtures (§8); I9 lockstep (§8); M1 arithmetic (§4.6); M2 r not R; M3 sighash edges;
M4 exit classes and stdin; M5 repeated `@i=`; M6 `unsigned`, mismatch named; M7
decision 6; M8 §6a text; M9 JSON; M10 Core confirmed; M11 formats; M-design adopted;
N1 §7; N2 §8; N3 §2; N4 uncompressed out of scope.
