# Exporting to Bitcoin Core / BIP-388 / vendor formats

The bundle's md1 card carries the wallet policy (template + bound
xpubs). To turn that into a watch-only wallet your monitoring
software can import, run `mnemonic export-wallet`. The subcommand
emits the same wallet in any of eight interchange formats (v0.8.1
expanded the original four with `coldcard`, `jade`, `sparrow`,
`specter`, `electrum`, `green`); pick the one your software wants.

## Format selection

```mermaid
flowchart LR
  A[Wallet policy<br/>md1 + mk1 set] --> B{Receiving<br/>software?}
  B -- Bitcoin Core 25+ --> C["--format bitcoin-core<br/>(importdescriptors JSON)"]
  B -- Generic BIP-388 --> D["--format bip388<br/>(wallet_policy JSON)"]
  B -- Coldcard --> E["--format coldcard<br/>(generic JSON or multisig text)"]
  B -- Blockstream Jade --> F["--format jade<br/>(multisig text)"]
  B -- Sparrow --> G["--format sparrow<br/>(wallet JSON)"]
  B -- Specter Desktop --> H["--format specter<br/>(import JSON)"]
  B -- Electrum --> I["--format electrum<br/>(wallet-db JSON)"]
  B -- Blockstream Green --> J["--format green<br/>(descriptor text)"]
```

## Bitcoin Core (default format)

Bitcoin Core's `importdescriptors` RPC accepts a JSON array; export-wallet
emits exactly that shape (the example below passes `--timestamp now`
explicitly; the default is `0` — see the Timestamp note under Tips):

```sh
mnemonic export-wallet \
  --scheme bip84 \
  --slot @0.xpub=<xpub> \
  --network mainnet \
  --range 0,999 \
  --timestamp now
```

Output is a JSON array with the descriptor, its `range`, the
`timestamp`, and the `internal` flag for receive vs. change. Pipe
into `bitcoin-cli`:

```sh
bitcoin-cli importdescriptors "$(mnemonic export-wallet --scheme bip84 --slot @0.xpub=<xpub>)"
```

For a multisig wallet, repeat `--slot @N.xpub` and add `--threshold K`.

The `--bitcoin-core-version` flag controls compatibility:
`--bitcoin-core-version 24` emits the older format; `25` (the
default) is current.

## BIP-388 wallet policy

Sparrow, Specter, Coldcard Edge (6.4.0X and later), and most modern
wallets accept BIP-388 wallet policies (Sparrow only for sorted multisig: it sorts the keys of an imported policy). Bitcoin Core takes none: give it the descriptors of the section above.

```sh
mnemonic export-wallet \
  --scheme wsh-sortedmulti \
  --threshold 2 \
  --slot @0.xpub=<xpub-0> \
  --slot @1.xpub=<xpub-1> \
  --slot @2.xpub=<xpub-2> \
  --format bip388
```

Output is the canonical BIP-388 JSON shape:

```json
{
  "name": "wsh-sortedmulti-2-of-3",
  "description": "",
  "desc_template": "wsh(sortedmulti(2,@0/**,@1/**,@2/**))",
  "description_template": "wsh(sortedmulti(2,@0/**,@1/**,@2/**))",
  "keys_info": [
    "[fp0/87h/0h/0h]xpub...",
    "[fp1/87h/0h/0h]xpub...",
    "[fp2/87h/0h/0h]xpub..."
  ]
}
```

(The default `--multisig-path-family bip87` produces `m/87'/0'/0'`
paths. For Coldcard / SeedSigner / older-Sparrow compatibility, add
`--multisig-path-family bip48` and the paths become `m/48'/0'/0'/2'`.)

## Sparrow + Specter (native export)

`--format sparrow` and `--format specter` emit each wallet's native
import shape directly — no BIP-388 detour required.

`--format sparrow` produces a Sparrow wallet JSON: a `MULTI` /
`P2WSH` policy with the miniscript template under `defaultPolicy`,
and one `keystore` per cosigner carrying its master fingerprint,
derivation, and watch-only extended public key (`source: SW_WATCH`):

```sh
mnemonic export-wallet \
  --format sparrow \
  --scheme wsh-sortedmulti \
  --threshold 2 \
  --multisig-path-family bip48 \
  --network mainnet \
  --wallet-name "VaultColdStorage" \
  --slot @0.xpub=<xpub-0> \
  --slot @0.fingerprint=<fp-0> \
  --slot @0.path=m/48h/0h/0h/2h \
  --slot @1.xpub=<xpub-1> \
  --slot @1.fingerprint=<fp-1> \
  --slot @1.path=m/48h/0h/0h/2h \
  --slot @2.xpub=<xpub-2> \
  --slot @2.fingerprint=<fp-2> \
  --slot @2.path=m/48h/0h/0h/2h \
  --out sparrow-wallet.json
```

Output (`sparrow-wallet.json`):

```{.text include="37-wallet-export-sparrow.out"}
```

For multisig, `--format sparrow` takes the sorted schemes only (`wsh-sortedmulti`, `sh-wsh-sortedmulti`). Sparrow builds every multisig address from BIP-67 sorted keys, so it refuses `wsh-multi` and `sh-wsh-multi` (exit 2); use `--format descriptor` or `--format bitcoin-core` for those. Sparrow cannot watch an unsorted multisig in any form: it sorts the keys of an imported descriptor or BIP-388 policy too.

Like every `export-wallet` format the payload is **watch-only** —
public keys only, no secret material. When the JSON is written to
stdout (omit `--out`) the binary prints a `note: stdout is
watch-only — public keys only, cannot spend` line to stderr as a
reminder; that note is suppressed when the payload is written to a
file as above.

The wallet's name is `--wallet-name`; each keystore is labelled with
Sparrow's own default, `Keystore 1` … `Keystore N` in slot order,
because Sparrow refuses duplicate keystore labels and labels longer
than 16 characters.

Import into Sparrow via *File → Import Wallet → Sparrow → Import
File* (or paste the JSON). `--format specter` likewise emits
Specter's native single-object shape (`label`, `blockheight`, `descriptor`,
`devices`), imported via *Add Wallet → Import → Multisig*. Its descriptor
states the receive chain `/0/*` only, the one form Specter reads; Specter adds
the change chain `/1/*` itself. The
BIP-388 wallet-policy export (`--format bip388`, above) remains
available for any wallet that prefers the portable wallet-policy
shape.

## From a user-supplied descriptor

If you have a descriptor string that doesn't match a built-in
template, give it whole, each key with its origin (test keys here):

```sh
mnemonic export-wallet \
  --descriptor 'wsh(or_d(pk([b8688df1/48h/0h/0h/2h]xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX/<0;1>/*),and_v(v:pkh([28645006/48h/0h/0h/2h]xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6/<0;1>/*),older(26280))))' \
  --format bip388
```

The policy it prints has this template under `description_template` (and, with
the same text, under `desc_template`, the name Coldcard Edge reads), and the two keys
under `keys_info`:

```text
wsh(or_d(pk(@0/**),and_v(v:pkh(@1/**),older(26280))))
```

`export-wallet --descriptor` does not take `@N` placeholders with
`--slot`. `--slot` goes with `--scheme`, or with `bundle --descriptor`.

## Taproot multisig export

Taproot multisig requires the `--taproot-internal-key` flag (mirrors
`bundle`):

```sh
mnemonic export-wallet \
  --scheme tr-sortedmulti-a \
  --threshold 2 \
  --taproot-internal-key nums \
  --slot @0.xpub=<xpub-0> \
  --slot @1.xpub=<xpub-1> \
  --slot @2.xpub=<xpub-2> \
  --format bitcoin-core
```

For the cosigner-as-internal-key variant, use `--taproot-internal-key @N`; only that variant emits `--format bip388`
(BIP-388 allows only `@N` key placeholders, so `bip388` refuses `nums`, exit 2).
See [Taproot multisig](#taproot-multisig) for the design choice.

## All four single-sig types from one seed

`export-wallet` is watch-only: it binds an account *xpub* (one BIP
path), never a seed. To emit all four BIP-defined single-sig wallet
types from one seed — BIP-44 (P2PKH), BIP-49 (P2SH-P2WPKH), BIP-84
(P2WPKH), BIP-86 (P2TR) — compose two commands and loop: derive each
type's *public* account xpub with `convert`, then bind it with
`export-wallet`. The seed is consumed by `convert` to produce a public
key and never reaches `export-wallet`, so the watch-only boundary holds.

The master fingerprint identifies the master key independent of the
derivation path, so it is the same for all four types — derive it once.
If the wallet has a BIP-39 passphrase, put it in an environment variable and
add `--passphrase @env:VAR` to every `convert` line: without it, the keys and
the fingerprint are another wallet's.

```sh
read -rs PHRASE

mfp=$(printf '%s' "$PHRASE" \
  | mnemonic convert --from phrase=- --to fingerprint --scheme bip84 \
  | sed 's/^fingerprint: //')

for t in bip44 bip49 bip84 bip86; do
  xpub=$(printf '%s' "$PHRASE" \
    | mnemonic convert --from phrase=- --to xpub --scheme "$t" \
    | sed 's/^xpub: //')
  mnemonic export-wallet \
    --scheme "$t" \
    --slot "@0.xpub=$xpub" \
    --slot "@0.fingerprint=$mfp" \
    --format bitcoin-core \
    --out "wallet-$t.json"
done
```

Each `wallet-<type>.json` is a Bitcoin Core `importdescriptors` array
with the correct origin — e.g. for BIP-84, using the all-zeros BIP-39
test seed (master fingerprint `73c5da0a`; see
[Test seeds and example data](#appendix-f-test-seeds-and-example-data)):

```text
wpkh([73c5da0a/84'/0'/0']xpub6CatWdiZiodmU.../0/*)#...
```

Use `--format bitcoin-core` for this recipe: its `importdescriptors`
array is the one interchange shape that holds several descriptors in a
single artifact (you can even concatenate all four into one array for a
single import). The single-wallet file formats (`coldcard`, `electrum`,
`green`, …) describe one wallet per file, so for those the loop writes
four separate files, as `--out wallet-$t.json` above already does.

For just the **receive/change addresses** (not an import artifact),
`addresses` reads the seed directly — loop the four script types:

```sh
read -rs PHRASE
for st in p2pkh p2sh-p2wpkh p2wpkh p2tr; do
  echo "# $st"
  printf '%s' "$PHRASE" | mnemonic addresses --from phrase=- --address-type "$st" --count 3
done
```

## Concrete descriptor ↔ bundle round-trip

The `md1` card of an ordinary bundle carries the BIP-388 `@N` *template*
(the script policy) **and the account xpub of every `@N`**: `mnemonic
restore --md1` prints the whole wallet from that card alone. Whoever reads it
sees all of the wallet's addresses. Only `bundle --md1-form=template` makes a
card without keys (see [Template-only md1](#template-only-md1)); that one needs
the `mk1` cards beside it. A *concrete* descriptor is the template with each
`@N` resolved to a real `[fingerprint/path]xpub` key.

This gives a closed loop: a concrete descriptor can be turned **into**
cards (`bundle --descriptor`, watch-only) and an existing bundle can be
emitted **back out** as a bare concrete descriptor
(`export-wallet … --format descriptor`).

### IN — concrete descriptor → cards

Feed a concrete (or `@N`-template) descriptor plus the per-placeholder
xpubs to `bundle`; the cards are synthesised watch-only:

```sh
x0=xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX
x1=xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6

mnemonic bundle \
  --network mainnet \
  --descriptor 'wsh(sortedmulti(2,@0/*,@1/*))' \
  --slot "@0.xpub=$x0" \
  --slot "@1.xpub=$x1"
```

This emits the steel-engravable `md1` card plus one `mk1` card
per cosigner (no `ms1` — descriptor mode is watch-only). No `@N` names
an origin, so the cards record this shape's canonical origin
`m/48'/0'/0'/2'` (when each xpub's header agrees with it); `bundle`
warns, prints the command that states it, and exits 4. Add
`--slot @N.path=` with each cosigner's real path to state it. See
[From a user-supplied descriptor](#from-a-user-supplied-descriptor) for
the full bundle layout.

### OUT — bundle → bare concrete descriptor

`--format descriptor` emits exactly one line — the canonical descriptor
with its BIP-380 checksum, `<descriptor>#<checksum>` — and nothing else
(no JSON, no wallet-file wrapper). It works for single-sig and multisig
alike.

The most direct form binds an account xpub straight to a template. Add
`--slot @N.fingerprint=<mfp>` for a real key origin — without it the
origin defaults to the all-zeros `[00000000/…]` placeholder and `export-wallet` prints a warning naming that key (derive the
master fingerprint once with `convert`, exactly as in the four-types
recipe above, and with `--passphrase @env:VAR` if the wallet has a BIP-39
passphrase):

```sh
read -rs PHRASE

mfp=$(printf '%s' "$PHRASE" \
  | mnemonic convert --from phrase=- --to fingerprint --scheme bip84 \
  | sed 's/^fingerprint: //')
xpub=$(printf '%s' "$PHRASE" \
  | mnemonic convert --from phrase=- --to xpub --scheme bip84 \
  | sed 's/^xpub: //')

mnemonic export-wallet \
  --scheme bip84 \
  --slot "@0.xpub=$xpub" \
  --slot "@0.fingerprint=$mfp" \
  --format descriptor
```

For the all-zeros BIP-39 test seed (master fingerprint `73c5da0a`) this
prints:

```text
wpkh([73c5da0a/84'/0'/0']xpub6CatWdiZiodmU.../<0;1>/*)#hpg6d6w2
```

To round-trip an **existing** bundle (or any imported wallet) back to a
descriptor, pipe an `import-wallet --json` envelope through
`--from-import-json`. The descriptor body is reproduced losslessly
(only the checksum is recomputed):

```sh
mnemonic import-wallet --blob wallet.json --format sparrow --json \
  | mnemonic export-wallet --from-import-json - --format descriptor
```

For the `sparrow-multisig-2of3-p2wsh-sortedmulti` example wallet this
prints:

```text
wsh(sortedmulti(2,[b8688df1/48'/0'/0'/2']xpub6FQya.../<0;1>/*,[28645006/48'/0'/0'/2']xpub6DnEB.../<0;1>/*,[5436d724/48'/0'/0'/2']xpub6Buxw.../<0;1>/*))#he0ej3xr
```

### Caveats

- **Taproot via `--from-import-json` is refused.** The import path does
  not surface a taproot internal-key designation (NUMS vs raw x-only),
  so `export-wallet --from-import-json … --format descriptor` rejects
  `tr(...)` envelopes. Emit a taproot descriptor through the direct
  passthrough door instead — supply the concrete `tr(...)` body to
  `--descriptor`:

  ```sh
  mnemonic export-wallet \
    --descriptor 'tr([73c5da0a/86h/0h/0h]xpub6CatWdiZiodmU.../<0;1>/*)' \
    --format descriptor
  ```

- **An inconsistent envelope is refused.** If the envelope's
  md1, mk1 cards or descriptor disagree, both `--from-import-json` and
  `bundle --import-json` exit 2 and ask you to re-create the envelope
  with `import-wallet` from the same blob.

- **`--format descriptor` vs `--format green`.** `descriptor` emits the
  raw canonical descriptor for **any** policy (single-sig or multisig).
  `green` emits Blockstream Green's wallet text and is **single-sig
  only**. Pick `descriptor` whenever you want the policy-agnostic
  descriptor string itself.

## Tips

- **Range.** The `--range 0,999` default covers the first 1000
  addresses. Increase if you've used more (e.g., a heavily-used
  exchange wallet). Bitcoin Core re-scans the chain for the
  imported range; large ranges cost time, not safety.
- **Timestamp.** The default is `--timestamp 0` (rescan from genesis),
  so Bitcoin Core discovers an existing key's full transaction history —
  the right choice when importing a wallet you may already have used.
  Pass `--timestamp now` to skip the re-scan (assumes the wallet has no
  historical transactions before "now"), or a unix-seconds value to
  re-scan from a specific epoch — e.g. `--timestamp 1700000000` for late
  2023. (The example above passes `now` explicitly to show the flag.)
- **Output redirect.** Use `--out file.json` (or `> file.json`)
  to keep the JSON out of your shell history and ready for
  piped import.

## Coldcard multisig text (worked example)

Coldcard's multisig wallet-import format is a small text file with
exactly five line-types: `Name:`, `Policy:`, `Derivation:`,
`Format:`, and one `<XFP>: xpub...` line per cosigner. The same
shape is accepted byte-for-byte by Blockstream Jade
(`--format jade` delegates to Coldcard's emitter).

The 2-of-3 wsh-sortedmulti export below uses three test
xpubs at the BIP-48 wsh path `m/48'/0'/0'/2'` (the third is the all-zeros BIP-39 test
seed's, master fingerprint `73c5da0a`):

```sh
mnemonic export-wallet \
  --format coldcard \
  --scheme wsh-sortedmulti \
  --threshold 2 \
  --multisig-path-family bip48 \
  --network mainnet \
  --wallet-name "VaultColdStorage" \
  --slot @0.xpub=xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX \
  --slot @0.fingerprint=b8688df1 \
  --slot @0.path=m/48\'/0\'/0\'/2\' \
  --slot @1.xpub=xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6 \
  --slot @1.fingerprint=28645006 \
  --slot @1.path=m/48\'/0\'/0\'/2\' \
  --slot @2.xpub=xpub6DkFAXWQ2dHxq2vatrt9qyA3bXYU4ToWQwCHbf5XB2mSTexcHZCeKS1VZYcPoBd5X8yVcbXFHJR9R8UCVpt82VX1VhR28mCyxUFL4r6KFrf \
  --slot @2.fingerprint=73c5da0a \
  --slot @2.path=m/48\'/0\'/0\'/2\' \
  --out coldcard-multisig.txt
```

Output (`coldcard-multisig.txt`):

```{.text include="37-wallet-export-coldcard-multisig.out"}
```

Vendor-specific details encoded here:

- **Cosigner order.** For `wsh-sortedmulti` (and `sh-wsh-sortedmulti`)
  the cosigner lines are ordered by xpub. Coldcard, Jade and Electrum
  exports refuse unsorted multisig (exit 2). Keep the original key order
  by exporting the descriptor instead.
- **XFP case.** Coldcard expects uppercase 8-hex master fingerprints
  on cosigner lines. The slot input `@N.fingerprint=` accepts
  either case; the emitter upcases.
- **xpub form.** BIP-32 base58 form (`xpub.../xprv...`); SLIP-132
  variants (`Zpub` / `Vpub` — capital, multisig) are NOT used on
  cosigner lines per the Coldcard format, even though the toolkit
  accepts them on the slot input (and normalizes to BIP-32 internally).
- **`Format:`.** `P2WSH` for `wsh-*` templates; `P2SH-P2WSH` for `sh-wsh-*`.
- **`Derivation:`.** When all cosigners share one origin path, a single
  `Derivation:` line carries it (the common case, shown above). When the
  cosigner origin paths **diverge**, the export emits one `Derivation:
  <path>` line per cosigner, immediately before that cosigner's
  `<XFP>: <xpub>` line — the faithful per-cosigner form the toolkit (and
  Coldcard / Jade) round-trip. Each per-cosigner `Derivation:` is read
  from the SAME sorted cosigner slot as its xpub, so path↔xpub never
  scramble under the `sortedmulti` xpub re-ordering. (cycle-13a replaced
  the prior `m/0'/0'` collapse, which silently corrupted divergent
  origins.) If any cosigner has an *empty* origin path, the export
  **refuses** rather than substitute a placeholder origin into a steel
  backup.
- **`Name:` truncation.** Capped at 20 Unicode scalar values per the
  Coldcard reference format. The name, given with `--wallet-name` or
  taken from an imported file, begins with a letter (`A` to `Z`, `a` to
  `z`) or a digit (`0` to `9`), and holds only letters, digits, spaces,
  hyphens, underscores and periods; another name stops the export
  (exit 2).

The same text is byte-identical to Jade's
`register_multisig.multisig_file` — switch `--format coldcard` to
`--format jade` and the output is the same file. Both Coldcard and
Jade firmware import this file via SD-card or QR-stream.

Taproot multisig (`tr-multi-a` / `tr-sortedmulti-a`) is not
supported by mainline Coldcard or by Jade firmware (tracked under
FOLLOWUPS `coldcard-tr-multi-a-pending-firmware` and
`jade-tr-multi-a-pending-firmware`). Coldcard's experimental **Edge**
firmware does import it: use `--format coldcard-edge` with
`--taproot-internal-key @N` (see "Coldcard Edge (taproot multisig)" in the
`mnemonic` reference; Edge refuses a NUMS internal key). Edge 6.4.0X and
later also accept `--format bip388`, which skips the Edge checks
`coldcard-edge` runs. For other taproot multisig setups, use
`--format bitcoin-core` (descriptor) or `--format descriptor`; Sparrow has no
taproot multisig wallet type, so `--format sparrow` refuses it.
