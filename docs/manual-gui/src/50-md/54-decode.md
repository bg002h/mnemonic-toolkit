# `md decode` {#md-decode}

Decode one or more `md1` strings into the canonical BIP-388
wallet-policy template — terser than [`md inspect`](#md-inspect),
intended for piping the template string into other tooling.

> **GUI form:** see [GUI Forms › md › decode](#gui-form-md-decode).

## Outline {#md-decode-outline}

- [`--json`](#md-decode-json) — emit JSON output
- [`--in`](#md-decode-in) — read the `md1` strings from a file, one per line

## `--json` {#md-decode-json}

Boolean. Emit JSON output. Default off.

## `--in` {#md-decode-in}

Path widget. Read the `md1` strings from FILE, one per line, instead of
the positional (P3 §6b, the file channel added in md 0.20). Display separators are stripped per line, so a card copied off the engraving card re-ingests. The
GUI treats `--in` as an alternative to the positional, which is no
longer marked required: fill one or the other.

## Positional `strings`

One or more `md1` strings. Required, repeating.

## Worked example

1. **md** tab; pick **Decode (md1 → template)**.
2. Paste all three canonical md1 strings into `strings` (a
   wallet-policy template spans every chunk, so the full set is
   required to reassemble it):

   ```text
   md1p4rspqsqyq802gggqpsq95peutks2x4zslhn90d555aq4vsmnhy4s6mew0chc9pj5w7
   md1p4rspqs9cn5j59s3jnsrcrhnlagpftrf9apnc3m9fy8uqfc85cha4nnwn0lgrgu5ya0
   md1p4rspqsgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xcljxz393hhvwmx
   ```

3. Click **Run**.

The output panel renders the canonical template string on stdout
(`wpkh(@0/<0;1>/*)` for this single-sig BIP-84 bundle).
Use this output as input to [`md verify`](#md-verify) or to
external descriptor-aware tooling.

## Refusals

| Trigger | Refusal |
|---|---|
| No positional `strings` provided | clap-level `required` error |
| Any positional that does not parse as `md1` | md1-decode error per `md-cli` |
