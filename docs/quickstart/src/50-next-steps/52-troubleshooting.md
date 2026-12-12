# Troubleshooting

Five most common newcomer issues. For the full failure-mode matrix,
see the manual's
[Appendix G — Troubleshooting matrix](../../../manual/src/60-appendices/67-troubleshooting.md).

## 1. "I forgot `--threshold`"

```text
error: --threshold required for multisig template 'wsh-sortedmulti'
```

The command exits with status 2. The quoted template name is the one
you passed.

Multisig templates (`wsh-multi`, `wsh-sortedmulti`, `sh-wsh-multi`,
`sh-wsh-sortedmulti`, `tr-multi-a`, `tr-sortedmulti-a`) require an
explicit threshold `K`. Single-sig templates (`bip44`, `bip49`,
`bip84`, `bip86`) refuse one (exit 64).

**Fix:** add `--threshold K` (with `1 ≤ K ≤ N ≤ 16`). For the 2-of-3
walkthrough in [chapter 32](../30-multisig/32-bundle.md), `K = 2`.

## 2. "verify-bundle exits 16, or says a card is uncorrectable"

```text
result: ok
mnemonic: note: a damaged card was corrected by BCH error correction and the corrected value was used (exit bit 16); the plate is damaged -- run `mnemonic repair` on it and re-engrave it
```

Up to four wrong characters in an mk1 card are repaired for the check, so
the run says `result: ok` while the exit status is 16. That is a
damaged plate or a mis-typed character, not a clean pass.

**Fix:** run `mnemonic repair` on the card (`mnemonic repair --mk1 <string>`,
and likewise `--md1`; for an ms1 use `--ms1 @env:VAR` or `--ms1 -` so the
secret stays off the command line). Its report names each wrong
character, for instance `1 correction at position 107: '5' -> '4'`
(counted from the character after `mk1`, starting at 0; compare with the
corrected string `repair` prints); compare to the steel plate and re-stamp
that character. Re-run
`verify-bundle` after the correction and expect exit status 0.

An ms1 or md1 card is not repaired for the check: even one wrong
character fails its `*_decode` line (run `mnemonic repair` as above).
With more than four wrong characters in any card a `*_decode` line fails,
for example `mk1_decode: fail mk1 BCH uncorrectable: long code: more
than 4 substitutions or pathological pattern`, and the run exits with
status 2. Re-read the plate against the original digital bundle (or
the ms1 re-derived with `mnemonic convert --from phrase=- --to ms1`)
and correct the characters you find.

## 3. "Bitcoin Core won't import"

```text
error: Descriptor not in canonical form
```

Bitcoin Core 25+ accepts the toolkit's default `--format bitcoin-core`
output directly; older Bitcoin Core versions need the v24 shape,
and the other wallets (Sparrow, Specter, Coldcard, Ledger) need a
different format entirely.

**Fix:** re-run `mnemonic export-wallet` with the format matched to
the receiving software:

- Bitcoin Core 25+ → `--format bitcoin-core` (default).
- Bitcoin Core 24 → `--format bitcoin-core --bitcoin-core-version 24`.
- Sparrow → `--format sparrow`.
- Specter → `--format specter --wallet-name <NAME>` (the command asks
  for the name and exits 2 without it).
- Coldcard → `--format coldcard` (single-sig) or
  `--format coldcard-multisig`.
- Ledger and other BIP-388 wallet-policy importers → `--format bip388`.

`mnemonic export-wallet --help` lists every format. The manual's
[Exporting to Bitcoin Core / BIP-388 / vendor formats](../../../manual/src/30-workflows/37-wallet-export.md)
chapter covers the import-shape matrix.

## 4. "Wrong xpub for my wallet"

`mnemonic bundle` produced a perfectly-valid bundle, but the
addresses don't match the wallet you intended to back up. The
toolkit derived a different xpub than your existing wallet uses.

**Cause:** mismatched `--scheme`, `--account`, or `--network`. The
xpub depends on all three; changing any one produces a different
xpub. Common pitfalls:

- BIP-44 vs. BIP-49 vs. BIP-84 vs. BIP-86 — each emits a different
  xpub at a different derivation path.
- `--account 0` (default) vs. `--account 1` — non-zero accounts
  derive at `m/<purpose>'/<coin>'/N'` for the selected `N`.
- `mainnet` vs. `testnet` — different network identifiers, different
  xpub prefixes.

**Fix:** before stamping, run `mnemonic convert --from phrase=… --to xpub`
with the same `--scheme`, `--account`, and `--network` as your
bundle invocation, and compare to your wallet's xpub. If they
match, the bundle is correct; if not, adjust the flags to match the
wallet you're backing up.

## 5. "I'm on Windows and the symlinks broke"

The Quick Start and the reference manual share files via git
symlinks (e.g., the worked-example transcripts). Windows clones
default to leaving symlinks as plain text files containing the path
target, which breaks builds and reads.

**Fix:** enable symlink support in git:

```sh
git config --global core.symlinks true
git checkout -- .  # re-materialise as symlinks
```

Symlink creation on Windows requires either Developer Mode enabled
or running git as administrator. The Microsoft documentation on
"Enable Developer Mode" walks through the setting; `core.symlinks=true`
on its own is necessary but not sufficient.

## When in doubt

1. **Re-read the chapter.** Most failures trace to a small flag-set
   discrepancy between the example and the actual command.
2. **Run `--help` directly.** Each CLI's `--help` (`mnemonic` /
   `md` / `ms` / `mk`, and any subcommand) is authoritative for the
   installed version.
3. **Run `verify-bundle` on the engraved cards.** It is the single
   most useful diagnostic — check the exit status as well as the
   `result:` line (16 means a card needed repair), then run
   `mnemonic repair` on that card to see which characters are wrong.

For the full failure-mode matrix — bundle synthesis, verify-bundle,
convert / recovery, engraving, wallet-export, and BIP-85 — see
[Appendix G — Troubleshooting matrix](../../../manual/src/60-appendices/67-troubleshooting.md).
