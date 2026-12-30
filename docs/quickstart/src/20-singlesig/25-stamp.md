# Stamping the steel plates

Engraving turns three card strings on a screen into three steel
plates that survive fire, flood, and time. The discipline is
short: stamp all three plates, then re-decode them as a set
through `mnemonic verify-bundle`.

## Ceremony at a glance

```mermaid
flowchart TD
  A[Generate fresh entropy<br/>on air-gapped device] --> B[Run mnemonic bundle]
  B --> C[Run mnemonic verify-bundle<br/>against the printed output]
  C --> D{result: ok?}
  D -- no --> A
  D -- yes --> E[Stamp ms1 on plate 1<br/>red / secret card]
  E --> F[Stamp mk1 on plate 2<br/>blue / key card]
  F --> G[Stamp md1 on plate 3<br/>green / descriptor card]
  G --> H[Re-decode each plate<br/>via mnemonic verify-bundle]
  H --> I{result still ok?}
  I -- no --> J[Locate stamped error<br/>via BCH error position]
  J --> H
  I -- yes --> K[Geographic separation<br/>across three locations]
```

The chapters before this one cover the first three boxes
(entropy → bundle → verify). This chapter covers the rest.

## Stamping discipline

- **Pick the right steel.** Use a plate rated for the heat of the
  worst fire you're insuring against — most products advertise the
  rating in degrees Celsius. The toolkit's character set is
  deliberately limited to letters and digits that stamp cleanly,
  so almost any modern engraving plate works.
- **Use a magnifier.** The codec alphabet excludes visually-similar
  characters (no `0`/`O`, no `1`/`l`), but stamping artefacts can
  still mimic the wrong character at a glance. A 5x loupe pays for
  itself the first time it catches a misaligned strike.
- **Re-decode the set after stamping.** Don't trust your own typing
  or your own striking. Once all three plates are stamped, read the
  characters off each plate and run `mnemonic verify-bundle` with
  the steel-read strings (same `--ms1`/`--mk1`/`--md1` shape as
  chapter 24). If `result: ok` and the exit status is 0, the set is
  engraved correctly. If the exit status is 16, `verify-bundle`
  corrected a damaged card to reach `result: ok`: run
  `mnemonic repair` on that card to see which characters are wrong,
  then re-strike the plate. If a sub-check fails (e.g.,
  `mk1_decode: fail mk1 BCH uncorrectable`), the line names the card
  that could not be read: run `mnemonic repair` on it (it corrects up
  to four wrong characters; an ms1 or md1 fails here even with one; for
  an ms1 card use `mnemonic repair --ms1 -` and paste the card on stdin (in a Unix terminal, press Enter, then Ctrl-D)).
  With more than four, re-read the plate against the original bundle.

## Where each plate goes

This guide colour-keys the plates: red for ms1, blue for mk1, green
for md1. The colours are this guide's convention for telling the
plates apart; the toolkit's engraving card does not print them:

| Plate | Card | Strings to stamp | What it carries |
|---|---|---|---|
| **Red** | ms1 | 1 | BIP-39 entropy |
| **Blue** | mk1 | 2 | xpub + origin (master fingerprint, BIP path) |
| **Green** | md1 | 3 | wallet policy + bound xpub |

Use the *chunked* form (`ms10e ntrsq qqqqq qqqqq qqqqq qqqqq qqqqq qqcj9 sxraq 34v7f`)
as the engraving guide — five-character groups separated by spaces,
which `mnemonic bundle --group-size 5` prints (the default is
unbroken strings).

## Geographic separation

Once all three plates verify, store them in three independent
locations. A common arrangement:

- **Red (ms1)** — primary safe, on-site, fireproof.
- **Blue (mk1)** — bank safe-deposit box.
- **Green (md1)** — trusted family member, attorney, or off-site
  vault.

The plates are not worth the same to a thief:

- **ms1 alone is the money.** It is the seed. Whoever reads it can
  spend everything in a single-sig wallet: any wallet program tries
  the usual derivations by itself. Hide it as you would hide the
  phrase. Only a BIP-39 passphrase, which is on no card, stands
  between this plate and the coins.
- **mk1 and md1, alone or together, cannot spend.** They show the
  wallet's addresses and balance, so they are private, not secret.

For taproot variants, `--privacy-preserving`, and the long version
of this ceremony, see the reference manual's
**Single-sig steel-engraved backup** workflow chapter.

Onward: practice recovery from the engraved plates.
