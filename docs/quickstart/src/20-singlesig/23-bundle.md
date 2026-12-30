# Producing your first bundle

This chapter produces a complete 3-card bundle for a single-sig
BIP-84 mainnet wallet. End-to-end takes about three minutes.

## The command

> **Reminder.** The phrase below is the public BIP-39 test vector —
> never engrave or fund a wallet built from it. See [Generating
> entropy safely](22-generate-entropy.md) for the full warning.

```sh
printf '%s' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' \
  | mnemonic bundle \
      --network mainnet \
      --scheme bip84 \
      --slot @0.phrase=-
```

Three flags carry the work:

- **`--network mainnet`** — the wallet is for Bitcoin mainnet.
  Other values: `testnet`, `signet`, `regtest`.
- **`--scheme bip84`** — the wallet's spending rule. `bip84` is
  single-sig native SegWit (P2WPKH) at derivation `m/84'/0'/0'`.
  Other single-sig templates: `bip44` (legacy), `bip49`
  (nested-segwit), `bip86` (taproot).
- **`--slot @0.phrase=…`** — the seed-bearing input for cosigner
  index `@0`. Single-sig has only one cosigner, so only `@0`. The
  multisig walkthrough in Part III uses `@0`, `@1`, `@2`.

:::primer
The `@N` notation is the toolkit's way of indexing a slot in a
wallet template. For single-sig there is only `@0`. For 2-of-3
multisig there are `@0`, `@1`, `@2` — one per cosigner. Inputs
attach to slots via `--slot @N.<subkey>=<value>` where `<subkey>`
can be `phrase` (BIP-39 seed phrase), `xpub` (watch-only xpub),
`entropy` (raw bytes), `wif` (single-key import), and a few more.
The full subkey grammar lives in `mnemonic bundle --help`.
:::

For a real bundle, use the phrase that you generated in [Generating
entropy safely](22-generate-entropy.md), and never put it in the
command, where it stays in your shell's history. Leave out the
`printf` line and the `|`:

```sh
mnemonic bundle \
    --network mainnet \
    --scheme bip84 \
    --slot @0.phrase=-
```

The command asks for the phrase: type it, press Enter, then Ctrl-D
(on Windows, Ctrl-Z then Enter).

## Output

Each card's strings are printed unbroken by default; pass
`--group-size 5` for the 5-character groups that are handy for
engraving:

```{.text include="qs-23-bundle.out" lines="1-"}
```

## Reading the output

Each card section opens with a header comment, then its string(s)
unbroken (`--group-size 5` chunks them into 5-character groups). The
trailing block beginning
`# === Wallet bundle:` is a metadata summary, not part of the
engraving.

| Card | Contiguous form | What it is |
|---|---|---|
| **ms1** | `ms10entrsqq…34v7f` (1 string) | Goes on the *secret* card. Carries the BIP-39 entropy. |
| **mk1** | `mk1qprsqhp…854wq4` and `mk1qprsqhp…ma0nh` (2 strings) | Goes on the *key* card. The xpub + origin is too long for one BCH-checksummed group, so it splits across two strings. |
| **md1** | `md1fgdxlpq…` (3 strings) | Goes on the *descriptor* card. Encodes the wallet policy and binds it to the xpub. |

The metadata block at the end shows the version stamps (`1c017`),
master fingerprint, origin path, template, and md1 version — useful
for visually comparing two bundles, never engraved.

The trailing `warning: stdout carries private key material` is real. For a
real bundle, write it to a file in a new private directory in memory
(Linux):

```sh
umask 077
dir=$(mktemp -d -p /dev/shm)
```

Add `> "$dir/bundle.txt"` to the command above, and delete the directory
after engraving with `rm -r "$dir"`. Or pipe through `age -e` to encrypt
at rest. On a disk, `rm` leaves the bytes behind. The secret here is your
seed phrase and the ms1 card derived from it.

## What about the engraving cards themselves?

The toolkit also emits an *engraving-card* layout to stderr — a
visual aid showing where each chunk goes on the physical plate.
The cards covered in Part II ([Stamping the steel plates](25-stamp.md))
walk through using the layout when transferring strings to steel.
Pass `--no-engraving-card` to suppress the stderr emission if you
don't want it.

Onward: verify the bundle round-trips before engraving.
