# Recovery paths by damaged-card scenario

Cards get scratched, water-damaged, partly-stamped, lost, or
confiscated. This chapter walks through what each failure mode means
for the wallet and how to recover, ordered roughly by frequency.

For a single-sig wallet **the seed reconstructs everything else**
(with the passphrase, if there is one, and the scheme and account): mk1
and md1 are derivable from it. A multisig needs more than its K seeds:
**the public keys of all N cosigners**. The shared md1 card holds them,
and so do the N mk1 cards; without them K seeds cannot spend. So recovery
paths fan out from "do you still have a seed?".

```mermaid
flowchart TD
  A{Seed available?} -- yes --> B{Single-sig or<br/>multisig?}
  A -- no --> C{All cosigners' seeds<br/>still available?}
  B -- single-sig --> D[Re-derive mk1 + md1<br/>from the seed]
  B -- multisig --> E[Plus other cosigners'<br/>mk1s + the shared md1]
  C -- yes --> F[Multisig still recoverable<br/>via cosigner cooperation]
  C -- no --> G{Threshold<br/>still met?}
  G -- yes --> H[Spend with K cosigners' seeds<br/>and the shared md1 or all N mk1s]
  G -- no --> I[Wallet bricked]
```

## "I have my seed + passphrase — restore my wallet on a PC"

The headline recovery: you hold the seed (the words, or the `ms1` card)
and — if you used one — the BIP-39 passphrase, and you want to bring the
wallet up watch-only on a computer. `mnemonic restore` turns that secret
material into a watch-only restore document: the master fingerprint, the
first receive address(es), and the concrete single-sig descriptor(s),
ready to paste into wallet software.

**Verify the master fingerprint against your records *before* funding or
trusting any address.** The fingerprint is the cheapest
passphrase-correctness oracle: a wrong passphrase (or a transcription
slip in the seed) derives a *different* valid wallet, with a different
fingerprint, silently. Hard-gate it with `--expect-fingerprint` so a
mismatch fails loudly (exit 1) instead of handing you addresses for the
wrong wallet:

```sh
mnemonic restore --from phrase=- --scheme bip84 \
    --expect-fingerprint 73c5da0a
```

It asks for the phrase: type it, press Enter, then Ctrl-D (on Windows, Ctrl-Z
then Enter). Never put your phrase in the command itself, where it stays in
your shell's history. `73c5da0a` is the fingerprint of the public test phrase
(`abandon` eleven times, then `about`); give your own.

Stdout leads with the verification line, then the descriptor + first
address:

```{.text include="35-recovery-restore-fingerprint.out" lines="1-6"}
```

If you do not know which wallet type you used, omit `--scheme` to emit
all four (BIP-44/49/84/86) and match the address against your records.
If you used a passphrase, feed it through the stdin channel (the seed
then comes via `@env:` so neither secret touches the argv):

```sh
IFS= read -rs RSEED; export RSEED
mnemonic restore --from phrase=@env:RSEED --scheme bip84 \
    --passphrase - --expect-fingerprint <your-fingerprint>
unset RSEED
```

The first line waits for the phrase: type it and press Enter; nothing is shown
or kept in your shell's history. (In fish, type `read -s -x --delimiter \n RSEED`
for the first line and `set -e RSEED` for the last.) The second asks for the
passphrase and does not show it.

If your seed lives on an `ms1` card rather than as words, restore reads
it directly — `--from ms1=-` reads the card from stdin, or
`--from ms1=@env:VAR` from the environment (a card typed on the command
line is read too, with a warning: it is then in your shell's history).
Restore is **watch-only-out and never signs** — it emits public keys,
addresses, and descriptors only, never `xprv` or WIF. To get an
importable wallet file rather than a bare descriptor, add `--format`
(e.g. `--format bitcoin-core` / `sparrow` / `coldcard`) with a single
`--scheme`; the payload then pipes from stdout and the verification
block goes to stderr. See [`mnemonic
restore`](../40-cli-reference/41-mnemonic.md#mnemonic-restore) for the
full flag reference.

**Multisig recovery (v0.44.0):** restore also reconstructs a **multisig**
wallet from its shared wallet-policy `md1` card — the card carries every
cosigner's public key, so the concrete watch-only multisig descriptor comes
from the card alone:

```sh
mnemonic restore --md1 <card-chunk> [--md1 <card-chunk> …]
```

Add `--from phrase=-` to prove which cosigner is yours, and/or
`--cosigner @N=<mk1|xpub>` to cross-check another cosigner's key; only the
positions you supply are marked verified (the verdict stays `PARTIAL`
otherwise). `wsh` / `sh(wsh)` and taproot NUMS multisig (`tr-multi-a` /
`tr-sortedmulti-a`) reconstruct, and so does a taproot `md1` whose internal key
is a cosigner's (as a policy restore, with a note that this cosigner can spend alone).
See [Multisig-cosigner restore](../40-cli-reference/41-mnemonic.md#multisig-cosigner-restore)
for the full reference.

## Single-sig wallet — single card lost

**Lost ms1**: re-derive from the seed phrase you remember (read from
stdin; a phrase on the command line is refused):

```sh
mnemonic convert \
    --from phrase=- \
    --to ms1
```

The command asks for the phrase (`Enter seed input; finish with EOF on a new line.`): type it, press Enter, then Ctrl-D (on Windows, Ctrl-Z then Enter). What you type is shown, so you can check it; it does not enter your shell history.

Re-stamp.

**Lost mk1 or md1**: re-run the bundle from the seed. `convert --to mk1`
cannot do this (an mk1 binds its xpub to the wallet policy, so only
`bundle` emits one):

```sh
mnemonic bundle \
    --network mainnet \
    --scheme bip84 \
    --slot @0.phrase=-
```

The command asks for the phrase (`Enter seed input; finish with EOF on a new line.`): type it, press Enter, then Ctrl-D (on Windows, Ctrl-Z then Enter). What you type is shown, so you can check it; it does not enter your shell history.

The `mk1` and `md1` emitted should match the originals (cross-check
with `verify-bundle` before discarding the originals); re-stamp the
lost card. To keep the seed off the bundling host, run the watch-only
form there instead, `--slot @0.xpub=<xpub> --slot @0.fingerprint=<fingerprint>`,
with both values from `mnemonic convert --from phrase=- --to xpub --to
fingerprint --scheme bip84` on the seed-holding machine. Without the
fingerprint the cards record `00000000` and do not match the originals.

If the wallet has a BIP-39 passphrase, neither the ms1 card nor the phrase
holds it. The new mk1 and md1 come out right only with
`--passphrase @env:PASSPHRASE` added to `mnemonic bundle` with the phrase, or to
`mnemonic convert --to xpub --to fingerprint`. Fill the variable first, so that the passphrase does not enter the history:
`IFS= read -rs PASSPHRASE; export PASSPHRASE` (in fish,
`read -s -x --delimiter \n PASSPHRASE`), then type it and press Enter: nothing is
shown. At the end type `unset PASSPHRASE`
(in fish, `set -e PASSPHRASE`).

## Single-sig wallet — seed is the only thing left

If you have *only* the seed phrase (no cards), import the phrase
into a wallet that supports BIP-39 directly. Sparrow, Electrum (choose
its option for a BIP-39 seed) and hardware wallets recover from the
phrase; Bitcoin Core takes no seed phrase. The m-format constellation
bundle is a *backup*, not a *requirement*.

If the wallet had a BIP-39 passphrase, you need that too: the phrase
without it opens another wallet, which is empty, and nothing tells you so.

If you previously used a non-default template (BIP-86 taproot, for
example), specify it on import; the seed alone does not record the
template, only the m-format md1 does.

## Multisig wallet — one cosigner's ms1 lost

The other cosigners still have their seeds; the shared mk1 set and
md1 are intact. Recovery:

1. The cosigner with the missing ms1 re-derives it from their seed
   (if memorised) and re-stamps.
2. If the cosigner cannot recall their seed but the wallet's
   *threshold* remains met by the surviving cosigners, the wallet
   stays spendable. The compromised cosigner is replaced by a fresh
   key in a follow-up "key rotation" — synthesise a fresh seed,
   generate a new bundle replacing the lost cosigner's slot, and
   transfer all funds to the new wallet.

## Multisig wallet — md1 is lost or unreadable

The mk1 cards hold every key, but not the threshold and not the kind of
script (`--scheme`). You must know both, from your records or from a wallet
program that still has the wallet. Then rebuild from the cosigners' xpubs:

```sh
mnemonic export-wallet \
  --scheme wsh-sortedmulti \
  --threshold 2 \
  --slot @0.xpub=<xpub-0> \
  --slot @1.xpub=<xpub-1> \
  --slot @2.xpub=<xpub-2> \
  --format bip388
```

Or rebuild the full bundle:

```sh
mnemonic bundle \
  --network mainnet \
  --scheme wsh-sortedmulti \
  --threshold 2 \
  --multisig-path-family bip87 \
  --slot @0.xpub=<xpub-0> --slot @0.fingerprint=<fingerprint-0> \
  --slot @1.xpub=<xpub-1> --slot @1.fingerprint=<fingerprint-1> \
  --slot @2.xpub=<xpub-2> --slot @2.fingerprint=<fingerprint-2>
```

The wallet's tie comes out the same as long as the cosigner xpubs and the
template are unchanged; the paths and master fingerprints are not part of it.
The cards themselves carry both: a slot given without `@N.fingerprint` records
`00000000`, and the new cards are then not those that were engraved.

## Multisig wallet — partial card damage

When an `ms1` card is transcribed with damage, `mnemonic convert`
rejects it rather than silently decoding to the wrong seed. The
**first** gate is length: a v0.1 `ms1` string is one of a fixed set
of lengths, and a string off by even one character is rejected
before the checksum is examined:

```sh
echo "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f" \
  | mnemonic convert --from ms1=- --to phrase
```

Outputs (a 49-character string — one short of the canonical
50-character 12-word length):

```{.text include="35-recovery-paths-ms1-length-reject.out"}
```

(The `--from ms1=-` form reads the string from stdin so it never
lands in `/proc/$PID/cmdline`; passing it inline via
`--from ms1=<string>` works, with a warning that the card is now in your
shell history.)

If the length is correct but a character is wrong, the codex32
checksum gate rejects it — an out-of-charset or wrong-case symbol
surfaces as `mixed case` or `a character outside the codex32
alphabet` (the character withheld), and an
in-charset substitution surfaces as `invalid short checksum` with
the input withheld. `convert` does not say which character it is;
`mnemonic repair` does. It finds up to four wrong characters, names each one
and prints the mended card:

```sh
mnemonic repair --ms1 -
```

Type the card, press Enter, then Ctrl-D (on Windows, Ctrl-Z then Enter). For
an mk1 or md1 card use `--mk1` or `--md1`. A line such as `1 correction at
position 13: 'p' -> 'q'` counts from 0 and leaves out the prefix. The exit
code is 20 (repaired, and not checked against anything else): compare the
mended card with the plate, and the wallet it gives with one you know. For
a character of an ms1 card that you cannot read at all, run `ms repair --ms1 -`
instead and type the card the same way, with `?` in the place of that
character: it fills in up to eight, if every other character is right (see
[Unreadable characters: what to type](#unreadable-characters-what-to-type)). For more damage that you cannot
correct by re-reading the plate, fall back to re-deriving from the seed (or other cosigners' cards in
multisig).

## Worst-case scenarios

| Scenario | Recoverable? |
|---|---|
| Single-sig, all cards intact | yes (trivially) |
| Single-sig, ms1 only | yes: import the phrase into a BIP-39 wallet. If the wallet had a passphrase, only with that passphrase |
| Single-sig, mk1 + md1 only | yes (watch-only); spending requires the seed |
| Single-sig, no ms1 + no seed | no |
| 2-of-3 multisig, 2 cosigners' ms1s + md1 | yes |
| 2-of-3 multisig, 1 cosigner's ms1 + md1 | watch-only only; spending requires another seed |
| 2-of-3 multisig, all 3 cosigners lose ms1 | no — wallet bricked |

## After recovery

Treat the recovered wallet as a *signal* that the original engraving
discipline was compromised. After moving funds:

1. Generate a fresh wallet with new entropy.
2. Stamp a new bundle.
3. Move funds.
4. Destroy the damaged plates carefully (they may still contain
   secrets even though the wallet is empty).
