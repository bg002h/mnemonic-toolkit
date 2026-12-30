# SPEC: `mnemonic verify-nonce` (signing-device deterministic-nonce check)

Status: revision 11, 2026-11-28 (R0-R8 findings folded, §10). Decisions 1-5 accepted by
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
   with the unsigned PSBT plus `--signed-tx` (accepted). Refined by R1: the operator's own
   unsigned PSBT (`--unsigned-psbt`) is the source of expectations (completed only as §4.0 allows, at exit 4); without it the
   check is weaker (§3b).
3. Public nonce values by default; nonce scalars k only with `--show-nonce` (accepted).
4. Low-R grinding is recognised only at the first counter that yields a low r (accepted),
   and the variant is a property of the device, held constant across a run (§4.4, R0 C1).
5. No new dependency (accepted). Refined: expected signatures come from libsecp256k1's
   own signing functions, not from a reimplementation of RFC 6979 or BIP 340.
6. (Brian 2026-11-29, Q5: kept.) An ECDSA signature matching no deterministic scheme is
   NO (1), while a non-zero-aux taproot signature is UNVERIFIED (4). Reason: RFC 6979 is
   the norm for ECDSA and a non-deterministic ECDSA nonce is a definite "no, not
   deterministic", whereas BIP 340 itself recommends randomness, so for taproot the tool
   simply cannot say.
7. (Brian 2026-11-29, Q6.) A seed key the operator's PSBT says should sign but the signed
   input lacks is `unsigned`. If no seed signature was checked, the run is INVALID (exactly
   2), like a typo; if some were, their results stand and each `unsigned` adds UNVERIFIED
   (4), because which keys a device signs with is a free choice that could carry bits.
   Either way stderr names each missing key and how to get its signature (§6).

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

    mnemonic verify-nonce --from phrase=- --psbt signed.psbt --unsigned-psbt mine.psbt [OPTIONS]
    mnemonic verify-nonce --from phrase=- --unsigned-psbt mine.psbt --signed-tx signed.hex [OPTIONS]
    mnemonic verify-nonce --from phrase=- --psbt signed.psbt [OPTIONS]   # weaker, §3b

**Who supplies what (R1 C1).** The *signed* input (`--psbt` or `--signed-tx`) is the
device's word and supplies only signatures. Every expectation (requested sighash type,
UTXO amounts and scripts, redeem / witness / leaf scripts, derivation records, merkle
root, the unsigned transaction) comes from `--unsigned-psbt`, the operator's own file;
fields the device added are used only as §4.0 allows, and then the run cannot exit 0.

| Flag | Meaning |
| --- | --- |
| `--from <node>=<value>` | Required. Test seed, grammar and code of `restore --from` (`phrase=`, `entropy=`, `ms1=`, `seedqr=`); `-` = stdin, `@env:VAR`. A literal secret on argv is refused by the argv guard (exit 8) unless `--allow-argv-secret` |
| `--passphrase <-\|@env:VAR>` / `--passphrase-stdin` | BIP 39 passphrase, as on `restore` |
| `--language <LANG>` | Wordlist for `phrase=`, as on `restore` |
| `--psbt <FILE\|->` | The PSBT the device returned (signature source). BIP 174 PSBT v0. Binary when the first five bytes are `70 73 62 74 ff` (sniffed before any whitespace handling); otherwise ASCII whitespace is trimmed and the text is base64. A PSBT v2 (BIP 370) is refused by name (2). Exactly one of `--psbt` / `--signed-tx` is required (64 otherwise) |
| `--unsigned-psbt <FILE\|->` | The PSBT the operator gave the device; the source of expectations (§4.0). Same format rules. Its `unsigned_tx` must equal the device PSBT's `unsigned_tx` exactly (or, with `--signed-tx`, have the same `compute_ntxid()`), and the device PSBT must otherwise agree with it under §4.0. Any other difference is 2 (`device-altered-psbt`, naming the map, input or output, and key type). Required with `--signed-tx` (without it: 64) |
| `--signed-tx <FILE\|->` | Signed transaction, hex, surrounding whitespace trimmed; its scriptSigs and witnesses are the signature source |
| `--origin-path <[@i=]PATH>` | Master-to-key path. Bare `PATH`: tried for every input. `@i=PATH`: input i only; repeatable, also several for one input (e.g. a multisig holding two seed keys). Used where the PSBT has no derivation record for a key. Malformed: 2 (listed in `INPUT_VALUE_ARGS`) |
| `--input <i>` | Repeatable. Check only these inputs. Not a number: 64; out of range for the PSBT: 2, before any report |
| `--variant <auto\|rfc6979\|rfc6979-low-r\|bip340-zero-aux>` | Expected scheme (§4.4). Default `auto` |
| `--show-nonce` | Also print the nonce scalars k (§3a) |
| `--json` | One JSON object instead of the text report (§6) |
| `--no-explain` | Leave out the nonce-type explanation (§6a) |

Stdin: at most one of `--from …=-`, `--passphrase -`, `--passphrase-stdin`, `--psbt -`,
`--unsigned-psbt -`, `--signed-tx -` may read stdin; two is a usage error (64), following
the live rule in `cmd/restore.rs:492-499`.

### 3b. Without `--unsigned-psbt`

Allowed, but weaker, and the report says so in one line ("expectations taken from the
device's own PSBT; give --unsigned-psbt to check against yours"). In this mode the PSBT's
`sighash_type` is ignored: the requested type is ALL for ECDSA and DEFAULT for taproot,
and a signature of another type is `mismatch` (`sighash-not-requested`), so the run
cannot exit 0. UTXO amounts, scripts, merkle roots, records and outputs are the device's
word (§7), so every run in this mode also sets UNVERIFIED (4), with the line
`expectations-from-device` in the report and JSON (R2 I1): this mode can never exit 0.

`--origin-path` takes the CLI-consistency name (tk-6) ahead of the toolkit-wide rename of
`--origin`. No `--network`: nothing here depends on it.

### 3a. Secret output

R and r are public. k with its signature yields the private key. With `--show-nonce`
the verb prints the scalars, then emits
`emit_output_class_advisory(PrivateKeyMaterial)` on stderr after the report, exactly as
`convert --to phrase` does; the exit code is unchanged. There is no destination gate in
the toolkit today, so none is specified here.

## 4. Algorithm

### 4.0 Comparing the device's PSBT with the operator's (R2 I2, R3 I1-I2)

Each map (global, every input, every output) is compared as a set of key-value pairs,
not as bytes in order. Signature fields (`partial_sigs`, `tap_key_sig`,
`tap_script_sigs`, `final_script_sig`, `final_script_witness`) are set aside in both
copies; every signature already in the operator's PSBT (a cosigner's) must reappear
unchanged in the device's copy, or in its final stack if the input is finalized, else 2.
This holds in `--signed-tx` mode too: the transaction's stack must carry the operator's
cosigner signatures unchanged, and one left out as surplus to the threshold is 4
(`cosigner-signature-omitted`), since which surplus signature to drop is a free choice
(R7 I2). A forced drop (the spend path the device's signing set requires has
no place for it, e.g. key path with a seed internal key and cosigner script signatures in
the operator's PSBT) is not counted. A signature by a key whose signature the operator's
PSBT held must be byte-identical, else 2; any other verifying operand signature (one a
coordinator merged in later) stays `not-this-seed` (§4.2) (R8 I1).

Only a PSBT the device left unchanged apart from added signatures (`partial_sigs`,
`tap_key_sig`, `tap_script_sigs`) (or, with
`--signed-tx`, a transaction) can exit 0 (R4 I1, R6). A pair the device added or dropped is accepted only when
bound data fixes its value, and then the run still gets UNVERIFIED (4), with the note
`device-completed-psbt` listing every change, because *whether* a device adds a field in
one place and not another is itself a free choice. To reach 0 with a signer that fills
PSBTs in (Bitcoin Core does), give it a PSBT your coordinator already completed (Core:
`walletprocesspsbt` with `sign=false`, `bip32derivs=true`).

| Change | Accepted (with 4) when |
| --- | --- |
| added `non_witness_utxo` | it hashes to the input's prevout txid |
| added `witness_utxo` | it equals the prevout output of `non_witness_utxo` (if either copy has one); otherwise accepted and the input's amount and spk are the device's word (note `utxo-from-device`) |
| dropped `non_witness_utxo` | every input is witness v1+, none uses ANYONECANPAY (Bitcoin Core's own drop rule), and `witness_utxo` is present |
| added input `redeem_script`, `witness_script`, `tap_internal_key`, `tap_merkle_root`, `tap_scripts` | it passes the §4.3 commitment check against the operator's spk |
| added output `redeem_script`, `witness_script` | the scripts commit to the operator's output spk as §4.3 requires for an input of the same type: P2SH redeem script hashes to the spk; P2WSH witness script hashes to the program; P2SH-P2WSH both steps; P2SH-P2WPKH redeem script is a P2WPKH program and hashes to the spk. A script fixed by the spk's hash needs no record. An output seed record, when added, is bound the same way as an input's (§4.3) |
| added output `tap_internal_key`, `tap_tree` | tap_tweak(internal key, merkle root built from `tap_tree`) equals the output key in the operator's output spk; with no `tap_tree` the merkle root is empty (`tr(KEY)` change) |
| added seed record (`bip32_derivation`, `tap_key_origins`, input or output) | it re-derives from the seed to its key, and that key is bound to the input's or output's script |
| added cosigner record | its key is bound to the script (fingerprint and path cannot be checked; note `record-from-device`) |
| any input that gained `final_script_sig` / `final_script_witness`, whatever was removed with it (input fields, `unknown` / `proprietary` pairs the finalizer drops, output `bip32_derivation` / `tap_key_origins` cleared afterwards by BDK, or nothing) | always 4 (`device-finalized-psbt`): which fields a finalizer drops, where, is a free choice no single rule pins down across Core, BDK and rust-miniscript (R6). Remedy printed: sign without finalizing (Core `finalize=false`, BDK `try_finalize: false`); or, when every input is complete, extract the device's transaction and pass it as `--signed-tx` with your `--unsigned-psbt` (a transaction carries no PSBT fields; its witness shape is fixed by §4.2 and §4.0's cosigner rule) |
| a cosigner signature from the operator's PSBT left out of a complete final stack (surplus to the threshold) | the final stack is a valid satisfaction; note `cosigner-signature-omitted` (4) |
| anything else: changed values, unknown, proprietary, global xpub, preimages (Core never adds these), MuSig2 participant keys (MuSig2 is out of scope) | never: 2 |

### 4.1 Collect signatures

Sources per input, in order: with `--signed-tx`, the transaction's scriptSig and witness
(signatures in `--unsigned-psbt` are not a signature source, but §4.0's cosigner rule applies to them); otherwise, from the device's `--psbt`, `final_script_sig` / `final_script_witness` when
present (a PSBT holding both partial and final data for an input: the final data wins, and a
partial signature that disagrees with it is 2); otherwise `partial_sigs`, `tap_key_sig`,
`tap_script_sigs`.

Signature-shaped elements of a scriptSig or witness are DER plus one sighash byte
(ECDSA) or 64 / 65 bytes (Schnorr). A taproot annex (last witness element starting 0x50,
with ≥ 2 elements) is parsed and passed to the sighash.

Raw taproot bytes (R1 I2): the length and last byte of every Schnorr signature are
checked on the raw bytes before `taproot::Signature::from_slice`, which maps a 65-byte
`…00` to DEFAULT. For `tap_key_sig` / `tap_script_sigs` the raw values are read by a small
key-value walk over the PSBT bytes (types 0x13 and 0x14), hand-written because the
crate's `Pair::decode` is `pub(crate)`; the same walk serves the pair-for-pair comparison. A 65-byte signature whose last
byte is 0x00 is `invalid-signature` (BIP 341).

### 4.2 Find the seed's keys

Candidate keys for an input: every `bip32_derivation` / `tap_key_origins` record (from
`--unsigned-psbt` plus device additions §4.0 accepted, else from `--psbt`) whose
fingerprint is the seed's master fingerprint, derived at its path; a derived key that
differs from the record's key is 2 (`derivation-mismatch`). Then each `--origin-path`
for the input. Keys are compared as 33-byte compressed keys (an uncompressed P2PKH key is
out of scope: 2, named).

A finalized PSBT normally has its records removed (BIP 174 finalizer). With no record and
no `--origin-path`, the input is reported `no-key-info` and the run's message points to
`--signed-tx` with the unsigned PSBT (which keeps the records), or to `--origin-path`.

Attribution (R1 I1) runs after §4.3's binding and sighash, and binds each signature to
the key its source names wherever one is named: the `partial_sigs` map key,
`tap_key_sig` (the output key Q, attributed to the seed when Q = tap_tweak(P, merkle
root) for a seed internal key P), the `tap_script_sigs` (x-only key, leaf hash) key, the
pubkey element of a P2PKH or P2WPKH stack. A named seed key goes straight to §4.5, so a
signature that fails to verify is `invalid-signature`, never dropped. A named key that
is not a seed candidate is `not-this-seed` only if it is a `CHECKSIG*` operand of that
input's script (or leaf) and its signature verifies; anything else is 2
(`unexpected-signature`), because an unverified extra signature could carry data (R2 I2).
An input of one key (P2PKH, P2WPKH, P2SH-P2WPKH) has no cosigner: there, as on a taproot
key path, only a signature that the operator's PSBT already held is `not-this-seed`; any
other by a key that is not the seed's is 2 (0.118.0).

Non-signature witness or scriptSig data must be exactly what the script type needs (the
pubkey for P2PKH / P2WPKH, the redeem / witness script, the multisig dummy empty element,
the leaf script and control block); anything else, and an annex the operator's PSBT did
not carry, is 2 (`unexpected-witness-data`).

A final stack (from `--signed-tx`, or a finalized device PSBT) must be a valid
satisfaction where the verb can check one (whole-diff review I4, R1-I1). Script
pushes are minimal. `m … n OP_CHECKMULTISIG` takes the dummy and exactly m distinct
signatures in key order; `<key> OP_CHECKSIG` exactly one signature; a tapscript `pk`
or `multi_a` leaf one element per key, the last key's first, empty only for a key that
did not sign, exactly m signatures, each in its own key's slot. Any of these broken is
2 (`unexpected-witness-data`). For any other script or leaf shape (a miniscript
`or_d`, `and_v(v:pk(K),older(N))`, …) the satisfaction is not checked: its signatures
are still attributed and judged (by trial against the `CHECKSIG*` operands, or named by
the key that follows them for a `pkh` fragment), its other elements are not, and the
run gets 4 with the note `unsupported-script-shape`, since those elements are an
unjudged free choice.

A key whose hash160 is pushed in a `pkh` fragment (`OP_DUP OP_HASH160 <h> OP_EQUALVERIFY
OP_CHECKSIG(VERIFY)`) counts as a `CHECKSIG*` operand in every mode: for the signing
set, for `not-this-seed`, and for the §4.3 binding (R2-M1).

Trial is used only for script stacks without named keys (multisig, script path): each
element is verified, on an S-normalised copy, against every key the script holds as a
`CHECKSIG*` operand. An element that verifies against a seed key goes to §4.5; one that
verifies against a non-seed key is `not-this-seed`; one that verifies against none is
`invalid-signature`.

**Signing set (R2 I3).** For each input in scope (all, or those given by `--input`):

- ECDSA inputs: every seed key that is the P2PKH / P2WPKH key or a `CHECKSIG*` operand of
  the redeem / witness script.
- Taproot, internal key is a seed key: the key path (one signature by Q). Script-path
  signatures by seed keys on such an input are extras (some signers, e.g. BDK with
  `try_finalize = false`, sign every path): each is checked like any signature, and a
  set of extras that is not every (seed key, leaf) pair gets 4 (`partial-leaf-set`).
  Whether to add extras at all remains one free bit per such input even when the set is
  complete; §7 says so. A
  script-path signature with no key-path signature is `mismatch`, reason
  `path-not-requested`.
- Taproot, internal key not a seed key: every (seed key, leaf) pair where the key is a
  `CHECKSIG*` operand of the leaf.

A member of the signing set with no signature is `unsigned` (decision 7): UNVERIFIED (4)
when a seed signature was checked, else the run is 2 (§6).

### 4.3 Bind the key to the coin, rebuild the message

Before checking a signature the derived key must be able to spend the prevout. Scripts,
UTXOs and records come from the operator's PSBT, or from the device's additions accepted
by §4.0:

| Script type | Binding check | Sighash |
| --- | --- | --- |
| P2PKH | hash160(key) = spk program; `non_witness_utxo` hashes to the prevout txid | legacy, scriptCode = spk |
| P2SH (bare script) | redeem script hashes to the spk; key occurs in it | legacy, scriptCode = redeem script |
| P2WPKH | hash160(key) = program | BIP 143 via `p2wpkh_signature_hash(spk)` |
| P2SH-P2WPKH | redeem script is P2WPKH of the key and hashes to the spk | BIP 143 with the redeem script |
| P2WSH, P2SH-P2WSH | witness script hashes to the program (and the redeem script to the spk); key occurs in it | BIP 143, scriptCode = witness script |
| P2TR key path | tap_tweak(key, `tap_merkle_root`) = output key in the spk. Without a merkle root, the no-script tweak (BIP 86) must reproduce the spk, else 2 (`merkle-root-missing`) | BIP 341 key spend |
| P2TR script path | leaf version 0xc0 (others unsupported, 2); the leaf script holds the x-only key as a `CHECKSIG*` operand; the control block commits to the output key (`verify_taproot_commitment`); a `tap_script_sigs` leaf hash equals that leaf's hash | BIP 341 script spend with the leaf hash |

Any binding failure is 2 and named. Prevouts come from `witness_utxo`, or from
`non_witness_utxo` (which must hash to the input's prevout txid). BIP 341 needs every
input's prevout (`Prevouts::All`), except with ANYONECANPAY (`Prevouts::One`); a missing
one is 2 for that input. A script containing OP_CODESEPARATOR is unsupported (2, named).
The sighash bytes go to `Message::from_digest` as computed, not reversed.

Sighash edge cases: the legacy SIGHASH_SINGLE out-of-range value (1) is used as
consensus does and flagged; taproot SIGHASH_SINGLE without a matching output is invalid
(BIP 341), reported `invalid-signature`.

### 4.4 Requested sighash and the device's variant

**Requested sighash (R0 C2, R1 C1).** The requested type is the `sighash_type` of the
input in `--unsigned-psbt`; absent, or without `--unsigned-psbt` (§3b), it is ALL for
ECDSA and DEFAULT for taproot. A signature of any other type is
`mismatch`, reason `sighash-not-requested`, whatever its nonce: the type is otherwise a
free choice of the device (up to about 3 bits, plus taproot's 64-byte DEFAULT versus
65-byte ALL). A 65-byte taproot signature where DEFAULT was implied is not requested.

**Variant (R0 C1).** An ECDSA signature is *deciding* when its counter-0 signature has a
high r: then `rfc6979` and `rfc6979-low-r` expect different signatures. A non-deciding
signature (counter-0 r already low) agrees with both.

- `--variant rfc6979` / `rfc6979-low-r`: each ECDSA signature is compared with that
  variant's expected signature only.
- `--variant auto`: the variant is inferred from the deciding signatures. Signatures
  that already failed (`invalid-signature`, `sighash-not-requested`, `high-s`,
  `path-not-requested`) do not vote (R2 M3). If they all
  agree, that is the run's variant and it is printed, with a line telling the operator to
  pin `--variant <it>` on later runs (only a pinned variant closes the choice across
  runs). If deciding signatures disagree, every deciding signature is `mismatch`, reason
  `variant-inconsistent`. With no deciding signature the variant prints as
  `rfc6979 (low-R not distinguishable in this run)`.
- `--variant bip340-zero-aux` applies to taproot: a taproot signature that is not the
  zero-aux one is then `mismatch` (1) rather than `unverifiable`. `rfc6979*` variants
  apply to ECDSA. A variant for the other algorithm does not constrain it.
- Under a pinned variant, a deciding signature that equals the other ECDSA variant's
  expectation is `mismatch`, reason `variant-not-pinned`.

### 4.5 Per-signature check

1. Parse; if ECDSA with high S, normalise a copy to verify (libsecp rejects high S).
2. Verify against the bound key and the rebuilt sighash; failure is `invalid-signature`
   (2), no nonce reported.
3. Check the requested sighash (§4.4).
4. Expected signatures, by libsecp256k1:
   - ECDSA counter 0: `sign_ecdsa(msg, sk)`;
   - ECDSA low-R: our own loop of `sign_ecdsa_with_noncedata(LE32(c))` from c = 1 until
     a low r, capped at c = 256 (beyond: `Internal`, 101); a test asserts it equals
     `sign_ecdsa_low_r`, which loops without bound;
   - Schnorr: `sign_schnorr_no_aux_rand(msg, keypair)`, with the key-path keypair tweaked
     by `tap_tweak` (libsecp handles parity).
5. Compare the device's raw bytes (never the normalised copy, which serves only step 2
   and the `high-s` reason) byte for byte (compact r‖s for ECDSA, 64 bytes for Schnorr):
   - equal to the run's variant expectation → `match`;
   - ECDSA high S whose normalised form equals an expectation → `mismatch`, reason
     `high-s` (the sign of s was a free choice);
   - ECDSA equal to `sign_ecdsa_with_noncedata(LE32(c))` for some c in 1..=1024 that is
     not the first low-R counter → `mismatch`, reason `grind-not-first` (search bounded at
     1024; above, plain `mismatch`);
   - ECDSA otherwise → `mismatch`;
   - Schnorr otherwise → `unverifiable`, or `mismatch` under a pinned `bip340-zero-aux`.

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
| `mismatch` | valid, but not the expected signature (reason: `sighash-not-requested`, `variant-inconsistent`, `variant-not-pinned`, `high-s`, `grind-not-first`, `path-not-requested`, or none) | 1 |
| `unverifiable` | taproot signature that is not the zero-aux one (variant not pinned) | 4 |
| `invalid-signature` | does not verify against its bound seed key and the sighash, or a 65-byte taproot `…00` | 2 |
| `not-this-seed` | made by a key that is not the seed's; listed, not counted | none |
| `unsigned` | a member of the signing set (§4.2) with no signature | 4 (the run is 2 when nothing was checked, §6) |

Notes that set 4 beside the verdicts: the §4.0 notes, `partial-leaf-set`, and
`unsupported-script-shape` (a final stack whose script or leaf shape the verb cannot
check as a satisfaction, §4.2; its signatures keep their verdicts).

Input-level errors (2, named): `device-altered-psbt`, `unexpected-signature`, `unexpected-witness-data`, `derivation-mismatch`, `merkle-root-missing`,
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
"notes": ["expectations-from-device", "device-completed-psbt", "utxo-from-device",
"record-from-device", "cosigner-signature-omitted", "device-finalized-psbt", "partial-leaf-set",
"unsupported-script-shape", …], "exit_code": N }`. Each signature: `input`, `script_type`, `algorithm`, `sighash_type`,
`origin_path`, `pubkey`, `expected_nonce`, `observed_nonce`, `variant`, `grind_counter`,
`verdict`, `reason`, and `expected_k` / `observed_k` only with `--show-nonce`.
`exit_code` follows the exit spec's R14 rule.

Exit codes (constellation summable scheme, `SPEC_constellation_exit_codes.md` rev 6):

| Code | Class | When |
| --- | --- | --- |
| 0 | OK | ≥ 1 signature checked and all `match` |
| 1 | NO | ≥ 1 `mismatch` |
| 2 | INVALID | ≥ 1 `invalid-signature` or input error; malformed PSBT or transaction; ntxid differs; PSBT v2; no signature from this seed (the message gives the computed master fingerprint and suggests checking the passphrase); no seed signature checked because the signed input lacks them (every seed key `unsigned`); `--origin-path` disagreeing with a record, or `--input` out of range |
| 4 | UNVERIFIED | ≥ 1 `unverifiable`, or ≥ 1 `unsigned` beside a checked seed signature; every run without `--unsigned-psbt`; any §4.0 note (`device-completed-psbt`, `utxo-from-device`, `record-from-device`, `cosigner-signature-omitted`, `device-finalized-psbt`), `partial-leaf-set` or `unsupported-script-shape` (§4.2) |
| 8 | REFUSED | a secret on argv (argv guard) |
| 32 | IO | unreadable file, unwritable stdout |
| 64 | USAGE | bad command line, two stdin readers, neither or both of `--psbt` / `--signed-tx`, `--signed-tx` without `--unsigned-psbt`; never combined |
| 101 | INTERNAL | a bug, e.g. the low-R cap reached or a zero scalar; never combined |

Bits combine (mismatch + unverifiable = 5). Nothing checked is exactly 2: never 0, and a 4 note is still listed but adds no bit (bit 4 means a check ran and could not confirm). A malformed
PSBT or another whole-run failure prints the error only: no report, no explanation.
An `--origin-path` that disagrees with the PSBT's own record is 2, not 1: it says the
inputs disagree with each other, not that the device failed.

Missing signatures (decision 7). Stderr gives, for each `unsigned` row,
`verify-nonce: missing signature: input <i>, key <pubkey> (<origin path>)`, then once
`verify-nonce: to get a missing signature, sign the PSBT with the device that holds that key and give the PSBT it returns as --psbt (or its transaction as --signed-tx, with --unsigned-psbt)`.
When nothing was checked these follow `verify-nonce: nothing checked: no seed key has signed (master fingerprint <fp>)`;
the wrong-seed line (`...; check the seed, the passphrase and --origin-path`) is printed only when there is no `unsigned` row.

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

With `--unsigned-psbt` and a pinned `--variant`, a `match` proves the device produced the one signature the
scheme allows for the requested sighash, so it carries no hidden bits. Under `auto`, a
single run proves the signatures are consistent with one deterministic scheme.

It does not prove: behaviour on other seeds, networks, amounts or later signatures; that
a published test seed is not special-cased (use a fresh seed made outside the tool, never
"abandon … about" or BIP vector seeds); anything about the real seed; anything about a key the tool was not told is the seed's (a key counts as a seed key only through a derivation record with the seed's fingerprint or an `--origin-path`, so a seed key with neither is treated as a cosigner's: give `--origin-path` for every seed key a PSBT omits); absence of other
leak channels (change, fee, SD card, QR, USB, radio); on a taproot input with a seed
internal key, whether the device also signed every leaf (one bit per such input); without `--unsigned-psbt`, that the
UTXO amounts, scripts and unsigned transaction are the ones you sent (they are then the
device's word); malice on a mismatch; anything for random-aux
taproot signing.

Follow-up idea: the same PSBT signed twice by a deterministic device gives identical
signatures; this needs no seed.

## 8. Tests (RED first)

Fixtures are chosen by search and their properties asserted in the test (R0 I7): a
counter-0 high-r message whose first low-R counter is ≥ 2; one raw-high-s and one
raw-low-s case; internal key, output key and nonce R each with odd and even y.

- `match` per script type of §4.3 under `rfc6979` and `rfc6979-low-r`
- device PSBT whose `sighash_type` says NONE with a deterministic NONE signature, no `--unsigned-psbt` → 5 (1 for `sighash-not-requested`, 4 for `expectations-from-device`); with `--unsigned-psbt` saying ALL → 2 `device-altered-psbt`
- rewritten `witness_utxo` amount in the device PSBT, with `--unsigned-psbt` → 2
- tampered signature in `partial_sigs` under a seed key → `invalid-signature` (2), not dropped; high-S in `partial_sigs` → `high-s` (1)
- 65-byte taproot `…00` signature, in `tap_key_sig` and in a witness → `invalid-signature` (2)
- two seed inputs, one signed and matching → 4 (`unsigned`); stderr names input 1's key and the remedy; a random-nonce signature on input 0 instead → 5, a tampered one → 6; the same with `--input` naming only the signed one → 0
- taproot input with a seed internal key and a seed leaf key: key-path signature only → 0; script-path signature only → `path-not-requested` (1)
- no `--unsigned-psbt`, every signature matching → 4 (`expectations-from-device`)
- operator PSBT already holding a cosigner's `partial_sigs`: device keeps it → 0; device drops or changes it → 2
- Core-style returned PSBT (added `non_witness_utxo` hashing to the prevout, added `witness_utxo`, filled seed derivations on inputs and change output) → 4; added `non_witness_utxo` with a wrong hash → 2; added unknown or proprietary pair → 2; added cosigner record → 4
- `non_witness_utxo` dropped with all inputs taproot and no ACP → accepted (4); dropped otherwise → 2
- maps written in another key order → no difference reported; operator PSBT already complete and device changed nothing → 0
- Core-style additions (above) → 4 with `device-completed-psbt`, not 0 and not 2; added output `tap_tree` committing to the change output key → 4; one not committing → 2
- added seed record at a wrong path (derives to another key) → 2; `witness_utxo` supplied only by the device → 4 `utxo-from-device`; `non_witness_utxo` dropped with an ANYONECANPAY input → 2
- 2-of-3 finalized with a surplus cosigner signature left out → 4 `cosigner-signature-omitted`
- finalized device PSBT (Core removal, BIP 174 full clear, BDK clearing output records, or finals added with nothing removed) → 4 `device-finalized-psbt`, not 2; the same device's extracted transaction via `--signed-tx` with `--unsigned-psbt` → 0
- `--signed-tx` 2-of-3 where the operator's PSBT held cosigner signatures A and C and the device holds B: stack {A,B} or {B,C} → 4 `cosigner-signature-omitted`; a stack carrying A altered → 2; a stack carrying a verifying signature by a cosigner whose signature the operator's PSBT did not hold (coordinator-merged) → that signature `not-this-seed`, run unaffected
- P2SH-P2WPKH change with an added redeem script and no record → 4
- P2WSH change output with a device-added `witness_script` hashing to the spk and a seed record → 4; P2SH-P2WPKH change with added redeem script and seed record → 4; script not hashing → 2; added output `tap_internal_key` with no `tap_tree` for `tr(KEY)` change → 4
- seed internal key, key path signed plus every leaf → 0; key path plus some leaves → 4 (`partial-leaf-set`)
- device PSBT with an extra `partial_sigs` entry under a non-operand key, or an added proprietary pair → 2
- `--signed-tx` without `--unsigned-psbt` → 64; witness with an extra element or an added annex → 2
- pinned `bip340-zero-aux` with random aux → 1; pinned `rfc6979` with a first-low-R deciding signature → `variant-not-pinned`
- our low-R loop equals `sign_ecdsa_low_r` on the search-chosen fixtures; script path with leaf version ≠ 0xc0 → 2
- taproot key path (with and without a merkle root) and script path, zero aux → `match`; random aux → `unverifiable` (4)
- mixed run (one deciding signature ground, one not) under `auto` → `variant-inconsistent` (1); pinned variant against the other → 1
- signature with a non-requested sighash type → `sighash-not-requested`; taproot 65-byte ALL where DEFAULT implied → same
- high-S signature → `high-s` (1)
- later grind counter → `grind-not-first`; random-nonce ECDSA → `mismatch` and the run finishes in under 2 s
- tampered signature → `invalid-signature` (2); device PSBT with no seed signature, with and without `--unsigned-psbt` → exactly 2, stderr `nothing checked`, the key and the remedy, not the wrong-seed hint; the same via `--signed-tx` (2-of-3 finalized by the two cosigners) → 2; another seed without `--unsigned-psbt` → exactly 2 with the fingerprint and the wrong-seed hint; a binding error with nothing checked plus `utxo-from-device` → 2
- `--unsigned-psbt` + `--signed-tx` P2SH-P2WPKH → `match` (ntxid); different ntxid → 2; neither or both of `--psbt` / `--signed-tx` → 64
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

## 10. Review record

| Round | Verdict | Report |
| --- | --- | --- |
| R0 | NOT GREEN: 2 Critical, 8 Important, 12 Minor, 4 Nit | `agent-reports/verify-nonce-spec-R0.md` |
| R1 | NOT GREEN: 1 Critical, 3 Important, 5 Minor, 1 Nit | `agent-reports/verify-nonce-spec-R1.md` |
| R2 | NOT GREEN: 0 Critical, 3 Important, 4 Minor, 2 Nit | `agent-reports/verify-nonce-spec-R2.md` |
| R3 | NOT GREEN: 0 Critical, 2 Important, 4 Minor, 1 Nit | `agent-reports/verify-nonce-spec-R3.md` |
| R4 | NOT GREEN: 0 Critical, 2 Important, 3 Minor, 2 Nit | `agent-reports/verify-nonce-spec-R4.md` |
| R5 | NOT GREEN: 0 Critical, 2 Important, 2 Minor, 1 Nit | `agent-reports/verify-nonce-spec-R5.md` |
| R6 | NOT GREEN: 0 Critical, 3 Important, 2 Minor, 1 Nit | `agent-reports/verify-nonce-spec-R6.md` |
| R7 | NOT GREEN: 0 Critical, 2 Important, 2 Minor, 1 Nit | `agent-reports/verify-nonce-spec-R7.md` |
| R8 | NOT GREEN: 0 Critical, 1 Important, 2 Minor, 1 Nit | `agent-reports/verify-nonce-spec-R8.md` |
| R9 | GREEN: 0 Critical, 0 Important, 1 Nit (wording) | `agent-reports/verify-nonce-spec-R9.md` |

R0 fold: C1 §4.4 variant; C2 §4.4 sighash; I1 ntxid; I2 advisory not gate (§3a); I3
high-S (§4.5); I4 binding (§4.3); I5 finalized and annex (§4.1-4.2); I6 bounds (§4.5);
I7 fixtures (§8); I9 lockstep (§8); M1 arithmetic (§4.6); M2 r not R; M3 sighash edges;
M4 exit classes and stdin; M5 repeated `@i=`; M6 `unsigned`, mismatch named; M7
decision 6; M8 §6a text; M9 JSON; M10 Core confirmed; M11 formats; M-design adopted;
N1 §7; N2 §8; N3 §2; N4 uncompressed out of scope.

R1 fold: C1 `--unsigned-psbt` as the expectation source, `device-altered-psbt`, §3b
weaker mode ignores the device's `sighash_type`, §7; I1 attribution by named key, trial
only for script stacks on S-normalised copies, after binding; I2 raw taproot length and
last byte; I3 `unsigned` is 4 (decision 7); M1 pinned zero-aux; M2 own low-R loop, 101 in
§6; M3 raw bytes compared; M4 leaf version, leaf hash, CHECKSIG operand; M5
`variant-not-pinned`; N1 citation.

R2 fold: I1 §3b always sets 4 (`expectations-from-device`), §7 scoped; I2 pair-for-pair
comparison of all maps with finalizer allowances, `unexpected-signature`,
`unexpected-witness-data`; I3 signing set per input, `path-not-requested`, `--input`
scope; M1 Q from P; M2 64; M3 failed signatures do not vote; M4 fields named; N1, N2.

R3 fold: I1 signatures set aside in both copies, cosigner signatures must survive; I2
§4.0 table of bound additions and drops (Core `walletprocesspsbt` behaviour); M1 test
now 5; M2 `notes` in JSON; M3 `unsigned` points to the signing set, extra leaf
signatures; M4 64 row; N1 maps compared as sets.

R4 fold: I1 any accepted device addition or drop sets 4 (`device-completed-psbt`); only
an unchanged PSBT can exit 0, with the remedy (complete the PSBT first); I2 output
`tap_internal_key` / `tap_tree` row checked against the output key; M1 surplus cosigner
signature omitted → 4; M2 §1/§3/§4.3 wording; M3 three tests; N1 preimages; N2 the leaf
bit named in §4.2 and §7.

R5 fold: I1 finalizer removals held to two exact shapes and all-or-none finalizing, else
4, and the per-run bit named in §7; I2 output `redeem_script` / `witness_script` row; M1
§4.2 records include accepted additions; M2 `tap_internal_key` without `tap_tree`; N1
MuSig2 participant keys.

R6 fold: I1, I3, M1, M2 replaced by one rule: any finalization in a device PSBT sets 4
(`device-finalized-psbt`), with the remedy `--signed-tx`, whose transaction has no PSBT
fields to vary; the two-shape and all-or-none rules and their §7 bit are removed. I2 and
N1: output scripts and seed records bind exactly as §4.3 binds inputs of the same type.

R7 fold: I1 `device-finalized-psbt` triggers on gained finals; I2 cosigner rule extended
to `--signed-tx`; M1 hash-fixed scripts need no record; M2 remedy names
sign-without-finalizing; N1 signature fields named.

R8 fold (text only): I1 a held cosigner's signature must be byte-identical, other
verifying operand signatures stay `not-this-seed`, test rewritten; M1 forced drops not
counted; M2 §4.1 wording; N1 §8 lines repaired.

Brian 2026-11-29: Q5 keeps decision 6; Q6 rewrites decision 7 and makes nothing-checked exactly 2 (architect-tk237-q6-1130).
