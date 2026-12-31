# BIP-129 BSMS Round-1 verification (v0.27.0)

BIP-129 BSMS ("Bitcoin Secure Multisig Setup") specifies a three-round
protocol between cosigners and a coordinator. **Round 1** is the
Signer → Coordinator handshake: each signer sends a 5-line key record
that bundles the cosigner's xpub (with origin annotation) and a
BIP-322 ECDSA signature over the first four lines of the record:

```text
BSMS 1.0                                       # Line 1 — protocol version
<TOKEN_HEX>                                    # Line 2 — hex-encoded session TOKEN
[<fingerprint>/<derivation-path>]<KEY>         # Line 3 — origin annotation + KEY (raw 33-byte pubkey OR xpub)
<DESCRIPTION>                                  # Line 4 — text description, ≤80 chars
<SIGNATURE>                                    # Line 5 — base64 BIP-322 ECDSA signature
```

`<KEY>` carries the BIP-380 `[fingerprint/path]` origin annotation INLINE
on line 3 (e.g., `[deadbeef/48'/0'/0'/2']xpub6E…`). The derivation
path is NOT a separate line; it is embedded in the `[...]` annotation
preceding the KEY.

The signature on line 5 is computed over the **first four lines**
concatenated with `\n` (no trailing newline), then BIP-322-hashed using
the standard Bitcoin signed-message digest. The coordinator's
responsibility is to verify that each signer's signature matches the
KEY on line 3, providing assurance that the recorded xpub really came
from the holder of the corresponding private key (or master seed).
v0.27.0's `mnemonic import-wallet --bsms-round1` verifies these
records.

## When to use this

- **As a coordinator** consolidating Round-1 records before assembling
  the multisig descriptor. Verify each record before trusting its
  xpub.
- **As an auditor** double-checking a recorded coordinator → signer
  exchange. The records are typically retained alongside the Round-2
  output for the cohort's audit trail.
- **As a signer** sanity-checking your own outgoing record before
  sending it to the coordinator (verify-on-emit catches a corrupted
  paste before the bytes leave your machine).

## Standalone verify mode

The simplest use case: you have one or more Round-1 record files and
want to verify them. `--bsms-round1` accepts a file path; pass it
repeating to verify multiple records:

```sh
mnemonic import-wallet \
  --bsms-round1 signer-1.txt \
  --bsms-round1 signer-2.txt \
  --bsms-round1 signer-3.txt
```

Standalone mode (no `--blob`) emits a per-record human-readable
summary on **stdout** showing the verify state for each record:

```text
bsms-round1: 3 record(s) processed
  record[0]: signer_pubkey=02… token_hex=… verified=true description="Coordinator 1"
  record[1]: signer_pubkey=03… token_hex=… verified=true description="Coordinator 2"
  record[2]: signer_pubkey=02… token_hex=… verified=true description="Coordinator 3"
```

The description is free text that the signer wrote. It stands last, in quotes,
with `"`, `\` and control characters escaped: only the `verified=` before it is
the toolkit's own.

Lenient default behavior on **failure** (per record): one **stderr
NOTICE** is emitted and the record's stdout line shows `verified=false`
plus the `failure_reason` field is populated; the toolkit continues
processing remaining records. **Since v0.85.0, the invocation's own
exit code now reflects this**: if ANY record failed to verify, the
full report/envelope is still printed but the process exits **4**
(VERIFY-ME — do not trust), not `0`; `$?`-gated scripts that treated
exit `0` as "all signatures verified" must check for exit `4` instead.
Strict mode (`--bsms-verify-strict`, below) flips failure to fatal
`BsmsSignatureMismatch` exit 1 on the first failing record.

## Strict mode (`--bsms-verify-strict`)

For audit / signing-ceremony contexts where any verification failure
is unacceptable, add `--bsms-verify-strict`. Verify failures become
fatal `BsmsSignatureMismatch` (exit 1, a check said no):

```sh
mnemonic import-wallet \
  --bsms-round1 signer-1.txt \
  --bsms-round1 signer-2.txt \
  --bsms-verify-strict
```

On any record's signature mismatch the toolkit exits 1 with a stderr
template like:

```text
error: BIP-129 Round-1 signature mismatch for record 1
       (signer pubkey 03abcd…): signature does not verify against the supplied key
```

Without `--bsms-verify-strict`, the same condition only emits a
NOTICE and `signature_verified: false`. Pick the mode that matches
your trust model — lenient for "process and report", strict for
"refuse the entire batch on any failure".

## JSON envelope mode

Pass `--json` to emit a structured envelope on stdout, suitable for
piping into other tooling:

```sh
mnemonic import-wallet \
  --bsms-round1 signer-1.txt \
  --bsms-round1 signer-2.txt \
  --json
```

Output (formatted):

```json
{
  "source_format": "bsms-round1",
  "bsms_round1_verifications": [
    {
      "index": 0,
      "signer_pubkey": "02abc…",
      "description": "Cosigner 1",
      "token_hex": "deadbeef…",
      "signature_verified": true,
      "failure_reason": null,
      "key_in_wallet": null,
      "origin_matches_wallet": null
    },
    {
      "index": 1,
      "signer_pubkey": "03def…",
      "description": "Cosigner 2",
      "token_hex": "deadbeef…",
      "signature_verified": true,
      "failure_reason": null,
      "key_in_wallet": null,
      "origin_matches_wallet": null
    }
  ]
}
```

The `failure_reason` field is `Some(<string>)` on lenient-mode failures
(strict mode exits early before emitting the envelope).
`key_in_wallet` is `true` or `false` when a wallet file is given with
`--blob`, and `null` without one: a good signature alone does not say that
the signer belongs to your wallet. `origin_matches_wallet` is `true` or `false`
when the key is in the wallet file, and `null` otherwise.

## Combined with Round-2 import

When `--bsms-round1` is supplied alongside `--blob` (a BSMS Round-2
blob), both runs proceed and the Round-1 verifications propagate
into every emitted envelope's `bsms_round1_verifications` field:

```sh
mnemonic import-wallet \
  --blob round-2-coordinator-output.bsms \
  --format bsms \
  --bsms-round1 signer-1.txt \
  --bsms-round1 signer-2.txt \
  --bsms-round1 signer-3.txt \
  --json
```

It reads the Round-2 output, checks the signature of each Round-1 record, and
compares the wallet file with the records. Each of these is a warning and
exit 4; with `--bsms-verify-strict` it is an error (exit 1) and nothing is
written:

- The key of a record is not among the wallet's keys (the same public key and
  chain code, not only the same fingerprint): the coordinator's file is not the
  wallet that signer gave a key for. A record that holds a raw public key and no
  xpub signs no chain code, so only the public key is compared: a `note:` shows
  each xpub of the file with that public key, and that signer compares it with
  their own device.
- A key has another origin in the wallet file than the one its signer signed:
  that signer's device may not find its key, and then does not sign.
- A key of the wallet has no record. So give every signer's record. As a signer
  who has only your own, read the keys that the warning names to the signers who
  hold them.

With `--json` the second is `origin_matches_wallet` in each record, and the keys
without a record are in `bsms_keys_without_record` of the envelope.

**What no record can show, you compare with each other.** A signer signs a key,
not the wallet that the coordinator makes of the keys. A file with every right
key can still ask for one signature where you agreed on two, or have another way
to spend, or let another signer than agreed spend alone. So a `note:` prints the
rule of the wallet, with its keys as `@0`, `@1`, … and the fingerprint of the
signer's device behind each, and the first address:

```text
note: a Round-1 record signs one key only, not the rule of the wallet, and a [fingerprint] proves no key. Compare this rule, every signer's whole key with its [fingerprint], and the address with every other signer before the wallet receives coins: rule wsh(sortedmulti(2,@0[5046779f]/**,@1[81fe63d9]/**,@2[cbb5cde9]/**)), first address bc1q090nc2q7mtqrk3kh2pmju2rzp36zne3x0cp9d4ykjxs7vvyzcs6s08h83r
```

Read the number of signatures, count the keys, and see whose fingerprint stands in
which place. One that stands twice has two places, or two signers state the same
fingerprint: a second `note:` then shows the whole keys to compare. Then every signer runs this on
the file that they themselves received, and all compare the rule, every whole
key with its fingerprint, and the first address over a channel that the coordinator does not control, by voice for
example. Send no coins to the wallet before all of them agree.

The fingerprint alone is not enough. A record is signed by the key that stands in
it, so a stranger can sign a good record of a key of their own and write another
signer's fingerprint in it. Every check above then passes. Only the signer who
holds the device can say that the whole key is theirs.

## Verification protocol details

The toolkit verifies BIP-322 ECDSA recoverable signatures against
the **xpub's own embedded pubkey** (bytes 45–78 of the serialized
xpub), per BIP-129 §Specification → Round 1. The signed body is the
**first four lines of the record** joined by `\n` (no trailing
newline); the BIP-322 legacy-format digest is computed over that
body via the canonical Bitcoin signed-message hash:

```text
body   = "<line 1>\n<line 2>\n<line 3>\n<line 4>"
digest = SHA-256(SHA-256("\x18Bitcoin Signed Message:\n" || varint(len(body)) || body))
```

(Implementation: `crates/mnemonic-toolkit/src/wallet_import/bsms_round1.rs::signed_body`,
plus `bsms_verify::verify_round1_signature`.)

The signature is base64-decoded into a 65-byte recoverable signature
(`[recovery-id: 1] [r: 32] [s: 32]`), recovered, and compared against the
declared pubkey. Mismatch produces `BsmsSignatureMismatch`.

The verifier accepts both raw-pubkey KEYs (line 3 carries a 33-byte
compressed secp256k1 pubkey hex inside the `[fingerprint/path]` origin
annotation) and xpub KEYs (line 3 carries a base58 xpub inside the
origin annotation); pubkey extraction uses the xpub's OWN embedded
pubkey, NOT any child-derived key.

## Limitations (v0.27.0)

- **No standalone `--bsms-round2` verifier.** Round-2 verification
  is implicit in `import-wallet --format bsms`'s parse + canonicalize
  step (the blob's BIP-380 checksum + the toolkit's round-trip
  canonicalizer assert structural integrity). The optional BIP-129
  Round-2 6-line signature field (`<SIGNATURE>` on line 6) is preserved
  in `bundle.bsms_audit.signature` for downstream tooling but is not
  cryptographically verified by `import-wallet` itself (FOLLOWUP
  `bsms-round2-signature-verify` for v0.28+).
- **No multi-record stdin intake.** `--bsms-round1 -` reads one record
  from stdin; supply a file path for each further record.
- **BIP-322 recoverable signatures only.** The bare ECDSA BIP-322
  "signed message" form; not the script-aware BIP-322 v0.7 form. BIP-129
  predates BIP-322 v0.7 and uses the recoverable-ECDSA shape exclusively.

## Related

- [`mnemonic import-wallet`](../40-cli-reference/41-mnemonic.md#mnemonic-import-wallet)
  — full flag reference incl `--bsms-round1` / `--bsms-verify-strict`
- [Cross-format wallet conversion](./39-cross-format-conversion.md)
  — Round-2 ingest + envelope-mediated emit
