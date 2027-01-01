% m-format Constellation UltraQuickStart

# DISCLAIMER — UNTESTED ALPHA SOFTWARE {.unnumbered}

**This software has not yet been independently tested, audited, or
proven in production. Do not use the m-format constellation to back
up significant sums of money at this time. Doing so is tantamount to
asking to be rekt.** Use only with disposable amounts (a few sats),
on testnet, or for evaluation. The codecs, CLIs, BCH error-correcting
math, BIP-388 wallet-policy emission, and cross-card binding
invariants have all been authored and reviewed only by the original
developer; assume bugs until external review happens.

\newpage

# m-format Constellation UltraQuickStart {.unnumbered}

A two-page 3-card steel-backup recipe for a single-sig Bitcoin wallet. For
the gentle newcomer walkthrough see
[`m-format-quickstart.pdf`](https://github.com/bg002h/mnemonic-toolkit/releases/download/quickstart-v0.1.10/m-format-quickstart.pdf);
for the comprehensive
reference see [`m-format-manual.pdf`](https://github.com/bg002h/mnemonic-toolkit/releases/download/manual-v0.5.1/m-format-manual.pdf).

## Install

```sh
sh -c "$(curl -fsSL https://raw.githubusercontent.com/bg002h/mnemonic-toolkit/master/scripts/install.sh)" -- --no-gui
mnemonic --version
```

The installer fetches the pinned, checksummed releases of `mnemonic`, `md`,
`ms`, `mk`, `mt` and `me` (the recover step below uses `md`); add
`--only mnemonic,md,ms,mk` for just the four. To build from source
instead, see the manual's install chapter: a bare `cargo install --git`
without `--tag` builds an unreleased branch.

## Bundle

Generate fresh entropy on an air-gapped machine for a real wallet. This
recipe uses the **public BIP-39 test phrase** so the output is reproducible
— never engrave or fund a wallet derived from it.

```sh
printf '%s' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' \
  | mnemonic bundle \
      --network mainnet \
      --scheme bip84 \
      --slot @0.phrase=-
```

`--slot @0.phrase=-` reads the phrase from stdin. `mnemonic` refuses a seed
phrase or a passphrase typed on the command line (exit 8), because other
processes can read a command line. It takes an `ms1` card typed there, with a
warning; use `-` for that too.

For your own phrase, leave out the `printf` line and the `|`. The command
then asks for the phrase: type it, press Enter, then Ctrl-D (on Windows,
Ctrl-Z then Enter). A phrase in the command itself stays in your shell's
history. If your wallet has a BIP-39 passphrase, add
`--passphrase @env:PASSPHRASE` with the passphrase in that variable: without it the
cards are those of another wallet. Fill the variable first, so that the passphrase does not enter the history:
`IFS= read -rs PASSPHRASE; export PASSPHRASE` (in fish,
`read -s -x --delimiter \n PASSPHRASE`), then type it and press Enter: nothing is
shown.

Output: three card strings (`ms1…`, `mk1…`, `md1…`) plus a summary of the
bundle on stderr; add `--group-size 5` for the chunked form (five-character
groups) that is easier to stamp. Each card has its own BCH error-correcting
checksum.

## Verify (before stamping)

```sh
IFS= read -rs MS1; export MS1
printf '%s' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' \
  | mnemonic verify-bundle \
  --network mainnet --scheme bip84 \
  --slot @0.phrase=- \
  --ms1 @env:MS1 \
  --mk1 <mk1-line-1> --mk1 <mk1-line-2> \
  --md1 <md1-line-1> --md1 <md1-line-2> --md1 <md1-line-3>
```

Each `read` waits for one value: type it and press Enter. Nothing is shown or kept in your shell history. In fish, type `read -s -x --delimiter \n VAR` in place of each `IFS= read` line (same VAR).
When you are done, type `unset MS1` (in fish, `set -e MS1`). If you made the cards with a passphrase, add `--passphrase @env:PASSPHRASE` here too, or the result is `mismatch`; at the end type `unset PASSPHRASE` (in fish, `set -e PASSPHRASE`).

The phrase comes on stdin and the `ms1` card from the `MS1` environment
variable (`@env:MS1`). For your own phrase, leave out the `printf` line and the
`|` here too. `result: ok` with exit status 0 → safe to stamp. Exit
status 16 means a damaged card was repaired to reach `result: ok`: run
`mnemonic repair` on it, which names each wrong character, and re-stamp it.
A `*_decode: fail` line names a card that could not be read: run `mnemonic
repair` on it (it corrects up to four wrong characters; an ms1 or md1 fails
here even with one). For an ms1 card use `mnemonic repair --ms1 -` and paste
the card on stdin (in a Unix terminal, press Enter, then Ctrl-D), so the seed stays off the command line. With more than
four, re-read the plate against the
original bundle.

## Stamp + separate

Stamp all three card strings on rated steel, re-decode the engraved set with
`verify-bundle` against the steel-read strings, then geographically separate
the three plates:

- **Red** (`ms1`) — primary safe.
- **Blue** (`mk1`) — bank safe-deposit box.
- **Green** (`md1`) — off-site (trusted person, attorney, vault).

The plates are not worth the same to a thief. **ms1 alone is the money:** it is
the seed, and whoever reads it can spend everything in a single-sig wallet.
Only a BIP-39 passphrase, which is on no card, stands between that plate and
the coins. mk1 and md1, alone or together, cannot spend; they show the wallet's
addresses and balance.

## Recover

Read the cards off steel and reverse:

```sh
mnemonic convert --from ms1=- --to phrase
mnemonic convert --from "mk1=<mk1-line-1> <mk1-line-2>" --to xpub --to fingerprint --to path
md decode <md1-line-1> <md1-line-2> <md1-line-3>
```

The command asks for the ms1 string (`Enter seed input; finish with EOF on a new line.`): type it, press Enter, then Ctrl-D (on Windows, Ctrl-Z then Enter). What you type is shown, so you can check it; it does not enter your shell history.

`mnemonic convert` recovers the seed phrase from `ms1` (read from stdin:
`--from ms1=-`), the xpub + origin from `mk1` (both strings in one quoted
value). `md decode` takes the three `md1` strings positionally and
returns the wallet policy.

**If the wallet had a BIP-39 passphrase, you need that too.** No card holds it.
The phrase without it, or with a wrong one, opens another wallet, which is empty,
and a wallet program gives no error. The other two cards do show it:
`mnemonic verify-bundle` with the phrase and all cards says `result: mismatch`
while the passphrase is missing or wrong, and `result: ok` with the right one.
Give it with `--passphrase @env:PASSPHRASE`, after
`IFS= read -rs PASSPHRASE; export PASSPHRASE` (in fish,
`read -s -x --delimiter \n PASSPHRASE`). If the wallet you open is empty, look for a
passphrase before you conclude that the coins are gone.

If you have installed `mk-cli` separately, `mk decode <mk1-line-1> <mk1-line-2>` is
the minimal-surface alternative for the public-card recovery step.

For multisig (`--scheme wsh-sortedmulti --threshold 2 --slot @0.phrase=@env:SEED_0 --slot @1.phrase=@env:SEED_1 --slot @2.phrase=@env:SEED_2`)
or watch-only (`--slot @0.xpub=…`), see the QuickStart's Parts III + IV.
