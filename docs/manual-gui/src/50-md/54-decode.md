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
   md1pean9ssqyq802gggqpsq95peutks2z4qsjjn5z4jrwwujkrfcn5x7u88nrnyrygv
   md1pean9ss99gtpr98q8s808l6szjkxjt6r83rk2jg0cqns0f30mtxq4agmphnztunt
   md1pean9ssgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xclsk42kngjkxqx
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
