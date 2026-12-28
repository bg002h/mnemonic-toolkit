# Single-sig steel-engraved backup

The full ceremony for a single-cosigner BIP-84 mainnet wallet, from
fresh entropy to three engraved plates. Allow about 90 minutes; most
of that is the engraving itself.

This chapter assumes you have read [Your first bundle](#your-first-bundle)
and [Verifying a bundle](#verifying-a-bundle). The CLI mechanics are
identical here; what is added is the *physical* discipline.

:::danger
Examples in this chapter use the canonical BIP-39 test vector
`abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about`.
This phrase is **public** — chain watchers have swept any wallet
ever derived from it. **Never engrave or fund a wallet built from
the canonical test seed.** For real bundles, generate fresh entropy
on an air-gapped device.
:::

## Ceremony at a glance

```mermaid
flowchart TD
  A[Generate fresh BIP-39 phrase<br/>on air-gapped device] --> B[Run mnemonic bundle]
  B --> C[Run mnemonic verify-bundle<br/>against the printed output]
  C --> D{verify-bundle<br/>result: ok and exit 0?}
  D -- no --> A
  D -- yes --> E[Stamp ms1 on plate 1<br/>red / secret card]
  E --> F[Stamp mk1 on plate 2<br/>blue / key card]
  F --> G[Stamp md1 on plate 3<br/>green / descriptor card]
  G --> H[Re-decode each engraved plate<br/>with mnemonic verify-bundle]
  H --> I{verify-bundle<br/>result: ok and exit 0?}
  I -- no --> J[Run mnemonic repair on the<br/>flagged card, re-stamp it]
  J --> H
  I -- yes --> K[Geographic separation<br/>of the three plates]
```

## Step 1 — generate fresh entropy off-line

Use any reputable BIP-39 generator: a hardware wallet's "new seed"
flow, the Coldcard's dice roller, or an offline machine running
`bitcoinjs` in a browser kept off the network. The toolkit accepts
any standards-conforming 12 / 15 / 18 / 21 / 24-word mnemonic in any
of the ten BIP-39 wordlists.

Write the resulting phrase down on scratch paper *only for the
duration of the ceremony*. The phrase will live on the ms1 card and
in your head; the scratch paper is destroyed at the end.

## Step 2 — synthesise the bundle

```sh
umask 077
dir=$(mktemp -d -p /dev/shm)
printf '%s' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' \
  | mnemonic bundle \
      --network mainnet \
      --scheme bip84 \
      --slot @0.phrase=- \
      --self-check \
      > "$dir/bundle.txt"
```

The phrase arrives on stdin (`--slot @0.phrase=-`): `mnemonic` refuses a
phrase typed on the command line (exit 8), where other processes could
read it. See [Secret material on argv is REFUSED](#argv-refusal).

For your own phrase, leave out the `printf` line and the `|`. The command
then asks for the phrase: type it, press Enter, then Ctrl-D (on Windows,
Ctrl-Z then Enter). A phrase in the command itself stays in your shell's
history.

Three additions vs. [Your first bundle](#your-first-bundle):

- **`--self-check`** — the toolkit re-parses its own emitted bundle and
  verifies it round-trips before exiting. A bug in card synthesis
  surfaces here, not later when you have stamped two plates and
  discover the third disagrees.
- **redirect to `$dir/bundle.txt`** — keeps secret material off the
  scrollback buffer. `$dir` is a new directory in memory that only you can
  read. The file holds the ms1 card, which is the seed: it is deleted in
  step 5. Without `/dev/shm` (macOS), read
  [A file or a variable that holds a secret](#secret-files) first.
- **omit `--no-engraving-card`** (the default behaviour) — the
  engraving-card layout is emitted on stderr, separate from the
  copy-pasteable card strings on stdout. The layout is the
  visual aid you align against when stamping.

## Step 3 — verify before stamping

`bundle.txt` now contains the three card strings (`cat "$dir/bundle.txt"`
shows them; keep this terminal open until step 5). Read them back with
`mnemonic verify-bundle`:

```sh
printf '%s' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' \
  | MS1=ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f \
    mnemonic verify-bundle \
  --network mainnet \
  --scheme bip84 \
  --slot @0.phrase=- \
  --ms1 @env:MS1 \
  --mk1 mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l \
  --mk1 mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn \
  --md1 md1pean9ssqyq802gggqpsq95peutks2z4qsjjn5z4jrwwujkrfcn5x7u88nrnyrygv \
  --md1 md1pean9ss99gtpr98q8s808l6szjkxjt6r83rk2jg0cqns0f30mtxq4agmphnztunt \
  --md1 md1pean9ssgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xclsk42kngjkxqx
```

For your own bundle, keep the phrase and the ms1 card out of the command: what
is in it stays in your shell's history. First type

```sh
IFS= read -rs MS1; export MS1
```

(in fish, `read -s -x --delimiter \n MS1`), then the ms1 card, and press Enter:
nothing is shown. Then run the command above without the `printf` line, the
`|` and `MS1=…`. It asks for the phrase: type it, press Enter, then Ctrl-D.
Then type `unset MS1` (in fish, `set -e MS1`).

The `result: ok` final line with exit status 0 is the green light to begin
stamping.

## Step 4 — stamp the three plates

The convention is colour-keyed. The `mnemonic-toolkit` engraving-card
emission uses red for ms1, blue for mk1, green for md1; the same
colours apply to physical plates if you label them.

| Plate | Card | Strings to stamp | What it carries |
|---|---|---|---|
| **Red** | ms1 | 1 | BIP-39 entropy |
| **Blue** | mk1 | 2 (concatenated `xpub` + origin) | xpub fingerprint + path |
| **Green** | md1 | 3 (concatenated wallet-policy chunks) | template + bound xpub |

The chunked form (`ms10e ntrsq qqqqq qqqqq qqqqq qqqqq qqqqq qqcj9 sxraq 34v7f`)
is the engraving guide — five-character groups separated by spaces
align with the printed engraving cards.

Each plate carries its own BCH\index{BCH error correction} error-correction
checksum. If you mis-stamp a single character (`s` instead of `5`,
say), the codec located it during decode and tells you the *position*
of the error so you can verify against the original. The single-string
ms1 card tolerates more errors than the longer mk1/md1 strings, but
all three are recoverable from a small number of stamping mistakes.

## Step 5 — verify each engraved plate

Crucially: don't trust your own typing. After stamping, re-decode
each plate by reading the engraved characters and running them
through `mnemonic verify-bundle` again — *with the same flags as
Step 3*. If `result: ok` and the exit status is 0, the plate is faithful
to the bundle. If the exit status is 16, an mk1 plate has up to four wrong
characters: `verify-bundle` repaired them, still printed `result: ok`, and
does not say where they are. If a `*_decode` sub-check fails (for instance
`ms1_decode: fail` or `mk1_decode: fail`), the plate has wrong characters
that `verify-bundle` did not repair (any error in ms1 or md1; more than
four in mk1). In both cases run `mnemonic repair --mk1`/`--ms1 -`/`--md1` on
that card (for an ms1 card, paste it on stdin (in a Unix terminal, press Enter, then Ctrl-D), so the seed stays off the
command line): its report names each wrong character, up to four (for instance
`1 correction at position 37: 'q' -> 't'`), so you know which character to
re-stamp. The count starts at 0 and leaves out the prefix (`ms1`, `mk1` or
`md1`): position 0 is the first character after it. For a plate in groups of
five, the next line of the report names the group and the character in it. A card with more than four wrong characters is beyond `mnemonic
repair` too: re-read the plate against the original bundle, or re-derive
it from the seed and re-stamp. Never strike out a wrong character with an X:
x is an ms1 character, so an X reads as an extra character. Stamp a new plate,
or cover the wrong character with a mark that is no letter or digit and stamp
the right one beside it; then type the plate into `ms verify -` to check it. If an `*_xpub_match`, `*_path_match` or
`*_origin_match` sub-check fails instead, a typo is not the cause: the flags
(template, network, account) are wrong, or the card belongs to another
bundle.

Use a magnifier; eyes lie about `0` vs `o` and `1` vs `l`. The codec
alphabet is *deliberately* chosen to exclude visually-similar
characters, but stamping artefacts (a struck depth difference, a
misaligned letter) can mimic the wrong character at glance.

When every plate is checked, delete the file and destroy the scratch paper:

```sh
rm -r "$dir"
```

If the terminal was closed before that, `ls -d /dev/shm/tmp.*` finds the
directory; a restart of the computer empties `/dev/shm` too. If you wrote the
file on a disk instead, `rm` is not enough: see
[A file or a variable that holds a secret](#secret-files).

## Step 6 — geographic separation

For meaningful protection against fire, flood, theft, or seizure,
the three plates should rest in three independent locations. A common
arrangement:

- **Red (ms1)** — primary safe, on-site, fireproof.
- **Blue (mk1)** — bank safe-deposit box.
- **Green (md1)** — trusted family member, attorney, or off-site
  vault.

The three cards are separate\index{cross-binding}; the mk1 card only names its
wallet by its tie. They are not worth the same to a thief, or to you:

- **ms1 alone is the money.** It is the seed. Whoever reads it can spend
  everything in a single-sig wallet: `mnemonic convert --from ms1=- --to
  phrase` gives the phrase, and any wallet program tries the usual
  derivations by itself. Guard it as you would the phrase. Only a BIP-39
  passphrase, which is on no card, stands between this plate and the coins.
- **mk1 and md1, alone or together, cannot spend.** Who reads them can see
  the wallet's addresses and its balance, so they are private, not secret.
- **Losing mk1 or md1 loses no coins** of a single-sig wallet with a usual
  derivation: the seed on ms1 makes both again. Losing ms1 does, unless the
  phrase is kept elsewhere: no other plate holds the seed.

The recovery side of this arithmetic is covered in
[Recovery paths by damaged-card scenario](#recovery-paths-by-damaged-card-scenario).

## Variants

- **BIP-86 taproot single-sig.** Replace `--scheme bip84` with
  `--scheme bip86`. The derivation switches to `m/86'/0'/0'`; the
  ceremony is otherwise identical.
- **BIP-44 / BIP-49.** Same pattern, derivation changes to
  `m/44'/0'/0'` (legacy) or `m/49'/0'/0'` (nested-segwit).
- **Testnet / signet.** Replace `--network mainnet` with `--network testnet`
  or `--network signet`. The ms1 card re-encodes the same entropy,
  but the mk1's xpub serialises with the testnet prefix (`tpub`).
- **Privacy-preserving fingerprint.** Add `--privacy-preserving` to
  suppress the master fingerprint from the mk1 emission. Recovery
  software then re-derives the fingerprint from the seed at import.

For multisig variants — the more security-meaningful use of the
m-format constellation — read the next chapter,
[Multi-source 2-of-3 multisig](#multi-source-2-of-3-multisig).
