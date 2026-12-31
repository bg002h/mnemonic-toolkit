# Verifying a bundle

After producing a bundle (and ideally before engraving), confirm it
round-trips. The `mnemonic verify-bundle` subcommand re-derives the
expected card content from the seed and reports per-card pass/fail
plus the overall result.

## The command

Pass the original `--slot @0.phrase=…` plus the cards that came back
from your bundle invocation. (Same canonical test seed as
[Chapter 22](#your-first-bundle); see the DANGER box there.) For a
single-sig BIP-84 mainnet wallet with one ms1, two mk1 strings, and
three md1 strings:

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

- **`--ms1 <STRING>`** takes one ms1 card. An ms1 card is secret
  material: `mnemonic` takes one typed on the command line, but warns that
  it is now in your shell history. Here it comes from the `MS1` environment
  variable (`@env:MS1`). `--ms1 -` reads it from stdin instead.
- **`--mk1 <STRING>`** can be repeated; for this BIP-84 wallet the
  bundle emits two mk1 strings, so you pass `--mk1` twice.
- **`--md1 <STRING>`** can be repeated; this wallet emits three md1
  strings.

The same `--network`, `--scheme`, and `--slot` flags as the
original `bundle` invocation are required so the verifier knows what
*should* match.

## Output

```{.text include="23-verify.out" lines="1-12"}
PLACEHOLDER — generated from transcripts/23-verify.out lines 1-12 at build
```

Each line is a discrete check:

| Check | What it confirms |
|---|---|
| `ms1_decode` / `mk1_decode` / `md1_decode` | The card string parses back to a structured value (BCH checksum verified, internal layout matches the format). |
| `ms1_entropy_match` | The decoded entropy round-trips byte-for-byte from the supplied `--slot @0.phrase=…`. |
| `mk1_xpub_match` | The xpub on the mk1 card equals the xpub re-derived from the seed at the same origin. |
| `mk1_fingerprint_match` | The mk1 card's master fingerprint matches the seed's. |
| `mk1_path_match` | The mk1 card's origin path matches the template's expected derivation path. |
| `mk1_wallet_tie` | The mk1 card names this wallet by its tie, not another wallet that holds the same key. For a card that names no wallet the row says `not checked`: nothing was compared. |
| `md1_wallet_policy` | The md1 card was emitted in wallet-policy mode (vs. legacy descriptor mode). |
| `md1_xpub_match` | The xpub bound in md1 matches the xpub re-derived from the seed. |

Final line `result: ok` with exit status 0 means the bundle is
internally consistent and matches the seed. `result: mismatch` would
mean one of the sub-checks failed; the failing line names the cause.
A mismatch says that the cards and this run's options disagree. Check the
scheme, the account and the network before you doubt a card.

An mk1 card with a few wrong characters (up to four) is not a failure line.
`verify-bundle` repairs it with the BCH error-correcting code, finishes
the check on the repaired card, prints `result: ok`, and exits with
status 16 and a note on stderr ("a damaged card was corrected by BCH
error correction ... the plate is damaged -- run `mnemonic repair` on it
and re-engrave it"). `result: ok` with exit status 16 is not a clean
pass. An ms1 or md1 card is not repaired by `verify-bundle`: even one
wrong character prints `ms1_decode: fail` (or `md1_decode: fail`),
`result: mismatch` and exit status 2. In every case `verify-bundle` never
prints the position of a wrong character; run `mnemonic repair --mk1`,
`--ms1 -` or `--md1` on the card, whose report names each one (up to four),
for instance `1 correction at position 37: 'q' -> 't'`. The next line of the
report says how to count, and which character of which group of five the
first one is (positions count from 0, after the three-character
`mk1`/`ms1`/`md1` prefix). With more
than four wrong characters even `repair` cannot help: re-read the plate
against the original bundle, or re-derive it.

## Why this matters before engraving

Verification protects against three failure modes:

1. **Transcription errors.** If you typed a card wrong from the
   bundle output, the BCH checksum catches it: a wrong character
   in an mk1 card (up to four) is repaired and the run exits 16; a wrong
   character in an ms1 or md1 card, or more than four in any card, fails
   `*_decode` (exit 2). Either way run `mnemonic repair` on the card (it
   corrects up to four wrong characters).
2. **Wrong template / network.** If you bundled BIP-84 mainnet but
   typed `--scheme bip49` here, every `*_match` for the expected-
   xpub-side fails.
3. **Mixed-bundle confusion.** If you passed an mk1 card from a
   different wallet, the row `mk1_wallet_tie` fails: the card names
   another wallet (covered in the
   [recovery-paths workflow](#recovery-paths-by-damaged-card-scenario)).

Run `verify-bundle` once after every bundle synthesis. If it returns
`result: ok` and the exit status is 0, you are safe to engrave.
