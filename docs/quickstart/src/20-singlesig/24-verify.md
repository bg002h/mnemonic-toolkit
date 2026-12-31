# Verifying the bundle

Run `mnemonic verify-bundle` *before* you engrave. It re-derives the
expected card content from the seed and confirms the bundle you
produced matches.

## The command

Pass the same `--network`, `--scheme`, and `--slot @0.phrase=…`
as the original `bundle` invocation, plus the cards that came back
in the bundle output:

> **Reminder.** Still the public BIP-39 test phrase — see
> [Generating entropy safely](22-generate-entropy.md).

```sh
printf '%s' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' \
  | MS1=ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f mnemonic verify-bundle \
      --network mainnet \
      --scheme bip84 \
      --slot @0.phrase=- \
  --ms1 @env:MS1 \
  --mk1 mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l \
  --mk1 mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn \
  --md1 md1p4rspqsqyq802gggqpsq95peutks2x4zslhn90d555aq4vsmnhy4s6mew0chc9pj5w7 \
  --md1 md1p4rspqs9cn5j59s3jnsrcrhnlagpftrf9apnc3m9fy8uqfc85cha4nnwn0lgrgu5ya0 \
  --md1 md1p4rspqsgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xcljxz393hhvwmx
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

The flag set:

- **`--ms1 <STRING>`** — the single ms1 card. It is secret material:
  `mnemonic` takes one typed on the command line, but warns that it is now in
  your shell history. Here it comes from the `MS1` environment variable
  (`@env:MS1`), and `--ms1 -` reads it from stdin.
- **`--mk1 <STRING>`** — repeat once per mk1 string. BIP-84 emits
  two, so `--mk1` appears twice.
- **`--md1 <STRING>`** — repeat once per md1 string. BIP-84 emits
  three, so `--md1` appears three times.

The `--network`, `--scheme`, and `--slot` flags must match the
original `bundle` invocation so the verifier knows what to expect.

## Output

```{.text include="qs-24-verify.out" lines="1-"}
```

Each line is a discrete check. `*_decode` lines confirm the BCH
checksum verifies and the card parses. The `*_match` lines confirm
the decoded content equals what the seed and template would produce
at this network. `result: ok` on the final line is the green light.

If something is wrong — a flag mismatch with the original bundle, a
card from a different wallet, a damaged card — the failing
sub-check names what disagrees and the run exits with a non-zero
status.

:::primer
An **mk1** card with a few wrong characters (up to four) is not a failure
line. `verify-bundle` repairs that card with the BCH error-correcting
code, finishes the check on the repaired card, prints `result: ok`,
and still exits with status 16 and a note on stderr that begins
"a damaged card was corrected by BCH error correction" and ends
"the plate is damaged -- run `mnemonic repair` on it and re-engrave
it". So `result: ok` with
exit status 16 is **not** a clean pass. Run `mnemonic repair` on the
card: its report names each wrong character, for instance
`1 correction at position 107: '5' -> '4'` (counted from the character
after `mk1`, starting at 0; compare with the corrected string `repair`
prints), so you re-stamp that character and re-run the check. With more
than four wrong characters the card cannot be repaired and `*_decode` fails, for instance
`mk1_decode: fail mk1 BCH uncorrectable: long code: more than 4
substitutions or pathological pattern`. An ms1 or md1 card with even
one wrong character is not repaired: its `*_decode` line says `fail`
and the run exits with status 2. Run `mnemonic repair` on that card
too (it corrects up to four wrong characters) and re-stamp. For an ms1
card run `mnemonic repair --ms1 -` and paste the card on stdin (in a Unix terminal, press Enter, then Ctrl-D), so the
seed stays off the command line.
:::

## Why this matters before engraving

Verification protects against three failure modes you do *not*
want to discover after stamping steel:

1. **Transcription errors.** A copy-paste typo flips one character.
   The BCH checksum on the affected card catches it: the check
   exits with status 16 (an mk1 with up to four wrong characters,
   repaired) or `*_decode` fails with status 2 (an ms1 or md1 with any
   wrong character, or more than four wrong characters in any card).
2. **Wrong template or network.** If you bundled `bip84` mainnet
   but mistakenly invoke `verify-bundle` with `--scheme bip49`,
   every `*_xpub_match` fails because the verifier re-derives at
   the wrong path.
3. **Mixed cards from different wallets.** An mk1 card names its
   wallet by its tie, so an mk1 from one bundle does not pass beside
   an md1 from another: the row `mk1_wallet_tie` fails.

Run `verify-bundle` once after every bundle synthesis. If
`result: ok` and the exit status is 0, you are safe to stamp.

Onward: stamp the cards onto steel.
