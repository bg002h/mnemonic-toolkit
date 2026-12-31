# Make the wallet (one click, Linux) {#one-click-wallet}

The `mnemonic bundle` form has a box at its top, **One-click wallet**, with
the button **Make the wallet**. One click reads a seed from the file
`/run/seed/seed.txt` and makes a mainnet, native segwit, single-signature
wallet: account 0, no passphrase. The form below the box is not used. The
button works on Linux only for now.

:::danger
If your seed has a passphrase, do not use this button: it would make a
different wallet.
:::

## Before the click {#one-click-wallet-seed-file}

The seed file holds the words of an English BIP-39 phrase: 12, 15, 18, 21 or
24 of them. The **?** button beside **Make the wallet** says how to keep that
file in an encrypted folder that exists only in memory, with a **Copy** button
for each block of commands. You need administrator rights and the
`cryptsetup` program. Keep your seed on paper or steel too.

The box says what it sees. There may be no seed file yet. The file may be
there in RAM only. It may be refused, with the reason. It may be in a place
that is not safe: RAM that is not encrypted, or a folder that can stay
readable on a disk. In that last case you see a warning.

The program asks systemd to run it without swap, so that a seed in its memory
does not reach the disk. When that did not work, the box says so and names the
command `sudo swapoff -a`.

The two wallet files go to your Documents folder, or to your home folder when
there is none. **Change folder** picks another one. An existing file is never
replaced.

## The click {#one-click-wallet-run}

There is no question before the run. The program makes the cards, checks them
against the seed, and writes the wallet files. The result area then shows:

- the fingerprint and the first address. The button finds most mistakes in the
  words, but not every one: if you know either of the two for this wallet,
  compare it;
- `one-click-wallet-bitcoin-core.json`, the wallet file for Bitcoin Core. In
  Bitcoin Core, make a new wallet with private keys disabled. Press **Copy the
  command for Bitcoin Core's console**, and paste it in Window > Console with
  that wallet chosen. The window also shows the line for a terminal;
- `one-click-wallet-sparrow.json`, the wallet file for Sparrow. In Sparrow,
  choose File > Import Wallet, scroll down to "Sparrow" and press its
  "Import File..." button;
- the key card (`mk1`), the wallet card (`md1`) and, masked until you tick
  **reveal**, the seed card (`ms1`).

Neither wallet file holds the seed. Whoever has one can see all your addresses
and amounts, but cannot spend. Whoever has the seed card can spend everything:
save it, and anything else that holds the seed, only in `/run/seed`.

The program does not change or delete the seed file.

A press of "Make the wallet" that makes no cards, for example because the wallet
files are there already, keeps the earlier result on the screen, below the new
error.

## Afterwards {#one-click-wallet-close}

Press **Clear result**. If you copied the seed card, copy something else. Then
close the folder with the last commands of the **?** window. Everything in it
is gone for good. Do not hibernate while the folder is open: hibernation copies
memory to the disk.
