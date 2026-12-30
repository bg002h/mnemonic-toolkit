# Recovering from the plates

Recovery is the inverse of [Producing your first bundle](23-bundle.md):
read the cards off the engraved plates and reconstruct what you
need to spend or watch the wallet. Three commands, one per card.

## What you have, what you want

In hand: three engraved plates with the card strings from
[Producing your first bundle](23-bundle.md).
Wanted:

- the seed phrase (to sign spends),
- the xpub plus origin (to construct addresses),
- the wallet policy (to know *what kind* of wallet to recover into).

## Step 1 — recover the phrase from ms1

> **Reminder.** This Quick Start uses the public BIP-39 test phrase
> throughout — including in the output below. See [Generating entropy
> safely](22-generate-entropy.md) for why you must never use it for a
> real wallet.

```sh
printf '%s' 'ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f' \
  | mnemonic convert --from ms1=- --to phrase
```

For your own card, leave out the `printf` line and the `|`. The command then
asks for the card: type it, press Enter, then Ctrl-D (on Windows, Ctrl-Z then
Enter). A card in the command itself stays in your shell's history.

Output:

```{.text include="qs-26-recover-phrase.out" lines="1-"}
```

The phrase imports directly into any BIP-39 wallet. The `warning`
on stderr is a reminder that the phrase is on your terminal and
should not stay there — redirect to a file or pipe through `age -e`
if you need to persist it.

**If the wallet had a BIP-39 passphrase, you need that too.** No card holds it.
The phrase without it, or with a wrong one, opens another wallet, which is empty,
and a wallet program gives no error. The other two cards do show it:
`mnemonic verify-bundle` with the phrase and all cards says `result: mismatch`
while the passphrase is missing or wrong, and `result: ok` with the right one.
Give it with `--passphrase @env:PASSPHRASE`, after
`IFS= read -rs PASSPHRASE; export PASSPHRASE` (in fish,
`read -s -x --delimiter \n PASSPHRASE`). If the wallet you open is empty, look for a
passphrase before you conclude that the coins are gone.

## Step 2 — recover xpub, fingerprint, and path from mk1

The two mk1 strings are passed positionally to `mk decode`:

```sh
mk decode \
  mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l \
  mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn
```

Output:

```{.text include="qs-26-recover-mk1.out"}
```

`mk decode` reassembles the two strings, verifies the BCH checksum on
each, and emits the decoded card fields. `mk-cli` is the
minimal-surface tool for mk1 recovery: it has no secret-material
dependencies, so it is the cleanest binary to install on an air-gapped
recovery machine.

> If you have already installed `mnemonic-toolkit`, the equivalent
> `mnemonic convert --from mk1="<string-1> <string-2>" --to xpub --to fingerprint --to path`
> works too — pick whichever matches your recovery host's tooling.

## Step 3 — recover the wallet policy from md1

The three md1 strings are passed *positionally* to `md decode`:

```sh
md decode \
  md1p4rspqsqyq802gggqpsq95peutks2x4zslhn90d555aq4vsmnhy4s6mew0chc9pj5w7 \
  md1p4rspqs9cn5j59s3jnsrcrhnlagpftrf9apnc3m9fy8uqfc85cha4nnwn0lgrgu5ya0 \
  md1p4rspqsgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xcljxz393hhvwmx
```

Output:

```{.text include="qs-26-recover-md1.out"}
```

`wpkh(@0/<0;1>/*)` is the BIP-388 wallet policy template for a
BIP-84 single-sig wallet: one key (`@0`), native segwit (`wpkh`),
with `<0;1>` covering the external-and-change descriptor pair.

## Putting it together

You now have everything a watch-only wallet needs (xpub, path,
fingerprint, template) and everything a signer needs (the
phrase, and the passphrase if the wallet has one). Re-running [`mnemonic verify-bundle`](24-verify.md)
with the recovered values is a useful final sanity check — it
makes the same checks as the original verification, the wallet that
the key card names included, and confirms that the three plates still
belong together.

If verification passes, import the phrase into your signing wallet
and the xpub-plus-policy into your watch-only wallet of choice.
[Part IV — watch-only](../40-watch-only/41-singlesig-watch-only.md)
covers the import shapes for Bitcoin Core, Sparrow, and Specter.

For multisig (a 2-of-3 wallet built from three independent
cosigners), continue with [Part III — multisig](../30-multisig/31-why-multisig.md).
