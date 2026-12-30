# Taproot multisig

Taproot multisig (`tr-multi-a` / `tr-sortedmulti-a`) puts the
K-of-N script in a **script-path leaf**. Beside it stands a
**key-path internal key**, and the toolkit does not make a joint key of all
cosigners for it (no MuSig2): it is either a point that nobody can sign for,
or the key of **one** cosigner, who can then spend everything alone. A
key-path spend looks on-chain like a single-sig taproot spend.

This chapter covers the two key-path designs the toolkit supports:

- **NUMS** internal key — a verifiable nothing-up-my-sleeve point that
  cannot sign; forces all spends through the script path.
- **Designated cosigner** internal key — one cosigner's xpub is the
  key-path; that cosigner can spend solo via the key path; the others
  fall back to the script path.

:::primer
**Background — taproot multisig vs. Bitcoin multisig.** A pre-taproot
2-of-3 wallet (`wsh(sortedmulti(2,…))`) reveals the cosigner xpubs
on every spend, every time. (Only the public keys of that address, not
the xpubs themselves.) A taproot *script-path* spend shows the leaf, and with
it the same N public keys. A *key-path* spend shows one signature and nothing
of the multisig, but with these wallets it is always the spend of one
cosigner alone.
:::

:::danger
Examples below use the canonical BIP-39 test vector and two derived
test vectors. All three are **public**. Never engrave or fund a
wallet built from these seeds.
:::

## Key-path design choice

```mermaid
flowchart TD
  A{K of N always<br/>or one key alone too} --> B[K of N always<br/>NUMS internal key]
  A --> C[Solo-spend allowed<br/>designated cosigner internal key]
  B --> D["--taproot-internal-key nums"]
  C --> E["--taproot-internal-key @N"]
  D --> F[Every spend shows the script<br/>and all N public keys]
  E --> G[Spends by cosigner @N look<br/>like single-sig taproot]
  G --> H[Cosigner @N can spend solo<br/>via the key path]
```

| Internal key | Solo-spendable by | On-chain footprint | When to choose |
|---|---|---|---|
| `nums` | nobody (BIP-341 reference NUMS point) | every spend reveals script | privacy-by-uniformity is less important than guaranteeing K-of-N enforcement on every spend |
| `@N` (cosigner xpub) | cosigner N alone (key path) | a spend by cosigner N alone is single-sig-shaped; a K-of-N spend reveals the script | one cosigner is "primary" and may spend everything alone, and the multisig is only a way to recover without them |

The two key-path variants are selected differently in `bundle`:

- **NUMS variant** — the *default* for `tr-multi-a` and
  `tr-sortedmulti-a` templates. Just pass the template; no extra
  flag is needed. The bundle embeds the BIP-341 reference NUMS
  point as the internal key.
- **Designated-cosigner variant** — supply a user-defined BIP-388
  descriptor via `--descriptor 'tr(@N/<0;1>/*,sortedmulti_a(K,@0/<0;1>/*,…))'`,
  promoting cosigner `@N` out of the script-path leaf set into the
  key-path. The bundle binds slot `@N` to the chosen cosigner's
  xpub.

(The `mnemonic export-wallet` subcommand has a `--taproot-internal-key
<nums|@N>` flag that toggles the variant on the watch-only export
side; this flag does not exist on `bundle` or `verify-bundle`. See
[the wallet-export workflow](#exporting-to-bitcoin-core-bip-388-sparrow-specter).)

**Coldcard Edge caveat.** Coldcard's experimental Edge firmware, the only
Coldcard firmware that imports taproot multisig, refuses a static internal
key, so a NUMS wallet built here cannot be registered on current Edge
(Edge's own NUMS form is an xpub with a random chain code: a different
wallet). For Edge, designate a cosigner (`--taproot-internal-key @N`) and
export with `mnemonic export-wallet --format coldcard-edge`.

## Step 1 — synthesise (NUMS internal key)

As in the [2-of-3 flow](#multi-source-2-of-3-multisig), each cosigner's
phrase comes from an environment variable (`--slot @N.phrase=@env:VAR`):
a phrase typed on the command line is refused (exit 8).

These are the published test phrases. Never type a real phrase or passphrase
into an `export` line: see [A file or a variable that holds a secret](#secret-files).

```sh
export SEED_0='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'
export SEED_1='legal winner thank year wave sausage worth useful legal winner thank yellow'
export SEED_2='letter advice cage absurd amount doctor acoustic avoid letter advice cage above'

mnemonic bundle \
  --network mainnet \
  --scheme tr-sortedmulti-a \
  --threshold 2 \
  --multisig-path-family bip87 \
  --slot @0.phrase=@env:SEED_0 \
  --slot @1.phrase=@env:SEED_1 \
  --slot @2.phrase=@env:SEED_2 \
  --self-check
```

The descriptor inside md1 is
`tr(NUMS_POINT,sortedmulti_a(2,@0,@1,@2))`. Spends always traverse
the script path; the NUMS point cannot sign.

## Step 2 — synthesise (designated cosigner)

```sh
mnemonic bundle \
  --network mainnet \
  --descriptor 'tr(@0/*,sortedmulti_a(2,@1/*,@2/*))' \
  --slot @0.phrase=@env:SEED_0 \
  --slot @1.phrase=@env:SEED_1 \
  --slot @2.phrase=@env:SEED_2 \
  --self-check
```

No `@N` here names an origin, so the toolkit derives every key at the
BIP-87 default `m/87'/0'/0'`, writes it on the cards, warns, prints the
command that states it, and `bundle` exits 4 (see
[Exit status](#mnemonic-bundle-exit-status)). Add
`--slot @N.path=m/87'/0'/0'` for each key, or the path your cosigners
really use, and it exits 0.

`/*` gives the wallet one chain of addresses, and change goes to that chain
too. Write `/<0;1>/*` for each key to get a separate change chain, as most
wallet programs do.

Cosigner 0's xpub becomes the key-path. The script-path leaf is
`sortedmulti_a(2, @1, @2)` — only cosigners 1 and 2 in the leaf,
because cosigner 0 has been promoted out. Any cosigner can hold the
key-path: `tr(@2/*,sortedmulti_a(2,@0/*,@1/*))` works too. md1 numbers the
keys in the order they first appear, so `md decode` and `mnemonic restore
--md1` (with its `--cosigner @N=`) call the key-path key `@0` whatever number
you typed; the cards and the bundle header keep the numbers you typed. With
K=2 and two remaining cosigners, the script path requires unanimity of the
script-path participants.

For larger sets, write the descriptor to preserve the original K:
e.g. `tr(@0/*,sortedmulti_a(3,@1/*,@2/*,@3/*,@4/*))` gives a script-path of
3-of-4, still K=3, just over the remaining four cosigners.

## Step 3 — verify and stamp

`mnemonic verify-bundle` accepts the same `--descriptor` (or
`--scheme`) the bundle was built with and re-derives the expected
key-path point and script-path leaf to verify the engraved cards
match. The stamping ceremony is identical to the
[non-taproot multisig flow](#multi-source-2-of-3-multisig).

## Multi-leaf taproot

For more sophisticated taproot policies — multiple script-path
branches, e.g. "2-of-3 of cosigners A/B/C or timelock-recovery key
D" — supply a user-defined BIP-388 wallet policy directly:

```sh
mnemonic bundle \
  --network mainnet \
  --descriptor 'tr(@4/*,{multi_a(2,@0/*,@1/*,@2/*),and_v(v:older(52596),pk(@3/*))})' \
  --slot @0.phrase=@env:SEED_0 \
  --slot @1.phrase=@env:SEED_1 \
  --slot @2.phrase=@env:SEED_2 \
  --slot @3.phrase=@env:SEED_3 \
  --slot @4.phrase=@env:SEED_4
```

(`SEED_3` and `SEED_4` are exported like the first three.) Two
script-path leaves (cooperative-multisig + emergency-timelock)
and a key-path internal key. The toolkit emits the wallet policy
bound to the five xpubs in the appropriate slots.

For a deep dive on writing safe multi-leaf taproot policies, the
authoritative reference is BIP-388 itself; the
[descriptors and BIP-388 primer](#appendix-d-descriptors-and-bip-388-primer)
gives a 1-page orientation.

## Variants

- **`tr-multi-a` (unsorted)** — same as `tr-sortedmulti-a` but the
  cosigner xpubs in the script-path leaf are *not* re-sorted. Use
  this only if you have a reason to fix cosigner order on-chain.
- **Single-sig taproot** — for a one-cosigner taproot wallet, prefer
  `--scheme bip86` (covered in
  [single-sig steel-engraved backup](#single-sig-steel-engraved-backup)).
- **Tapscript opcodes other than `multi_a`** — supply a
  `--descriptor` directly. The toolkit's user-supplied descriptor
  parser accepts the BIP-388 grammar.
