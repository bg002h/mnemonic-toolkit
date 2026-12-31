# `ms verify` {#ms-verify}

Verify that an `ms1` string is structurally valid (and optionally
round-trips against a supplied BIP-39 phrase). Exit-code-oriented:
**exit 0** = valid v0.1 entr, **exit 2** = an invalid input (a format
violation, a parse error, or a reserved tag (`seed`, `xprv`: planned, not yet supported; nothing is checked or printed as OK)),
**exit 1** = `--phrase` round-trip
mismatch, **exit 64** = a command line that cannot run. Use this for cross-implementation conformance checks and
end-to-end engraving verification.

> **GUI form:** see [GUI Forms › ms › verify](#gui-form-ms-verify).

## Outline {#ms-verify-outline}

- [`--phrase`](#ms-verify-phrase) — original BIP-39 phrase to round-trip-check (secret-bearing; exit 1 on mismatch)
- [`--language`](#ms-verify-language) — BIP-39 wordlist for `--phrase` (default `english`)
- [`--json`](#ms-verify-json) — emit success JSON on stdout
- [`--in`](#ms-verify-in) — read the `ms1` string from a file

## `--phrase` {#ms-verify-phrase}

The original BIP-39 phrase. **Secret-bearing** —
schema-`secret: true`. When supplied, the binary decodes the
`ms1` to entropy, parses the supplied phrase against the same
wordlist, derives a phrase from the entropy via
`Mnemonic::from_entropy_in`, and compares the two phrase strings.
Mismatch returns **exit 1** with `error: phrase mismatch (decoded
does not match --phrase)`.

The GUI renders this as a `SecretLineEdit` widget (a text
field that shows what you type). Any non-empty value triggers the run-confirm modal at
click-Run time. On the command line a literal `-` reads the phrase
from stdin, and supplying both `ms1` and `--phrase` as `-` is refused
(exit 64 with `error: cannot read both ms1 and --phrase from stdin`).
In the GUI a typed `-` is refused before Run; with both the card and
`--phrase` filled, the GUI sends the phrase over stdin and the card
through a pipe (`--in /dev/fd/N`) on Linux (see
[Secret channels](#secret-channels)).

## `--language` {#ms-verify-language}

BIP-39 wordlist used to parse [`--phrase`](#ms-verify-phrase).
Optional; defaults to `english`. Dropdown widget; 10 valid values,
hyphenated Chinese tokens (see [§61 cross-tab
divergence](#ms-per-tab-reference)). Unlike
[`ms decode --language`](#ms-decode-language), there is no
explicit-default annotation here — `--language` only matters when
`--phrase` is also supplied (the round-trip path), and the
mismatch-exit-1 path already surfaces wordlist mistakes.

### Outline {#ms-verify-language-outline}

- [`english`](#ms-verify-language-english)
- [`japanese`](#ms-verify-language-japanese)
- [`korean`](#ms-verify-language-korean)
- [`spanish`](#ms-verify-language-spanish)
- [`chinese-simplified`](#ms-verify-language-chinese-simplified)
- [`chinese-traditional`](#ms-verify-language-chinese-traditional)
- [`french`](#ms-verify-language-french)
- [`italian`](#ms-verify-language-italian)
- [`czech`](#ms-verify-language-czech)
- [`portuguese`](#ms-verify-language-portuguese)
- [`(none)`](#ms-verify-language-)

### `english` {#ms-verify-language-english}

See [`ms encode --language english`](#ms-encode-language-english).

### `japanese` {#ms-verify-language-japanese}

See [`ms encode --language japanese`](#ms-encode-language-japanese).

### `korean` {#ms-verify-language-korean}

See [`ms encode --language korean`](#ms-encode-language-korean).

### `spanish` {#ms-verify-language-spanish}

See [`ms encode --language spanish`](#ms-encode-language-spanish).

### `chinese-simplified` {#ms-verify-language-chinese-simplified}

See [`ms encode --language
chinese-simplified`](#ms-encode-language-chinese-simplified).

### `chinese-traditional` {#ms-verify-language-chinese-traditional}

See [`ms encode --language
chinese-traditional`](#ms-encode-language-chinese-traditional).

### `french` {#ms-verify-language-french}

See [`ms encode --language french`](#ms-encode-language-french).

### `italian` {#ms-verify-language-italian}

See [`ms encode --language italian`](#ms-encode-language-italian).

### `czech` {#ms-verify-language-czech}

See [`ms encode --language czech`](#ms-encode-language-czech).

### `portuguese` {#ms-verify-language-portuguese}

See [`ms encode --language
portuguese`](#ms-encode-language-portuguese).

### `(none)` {#ms-verify-language-}

The preset of a new form: no `--language` is sent, and the program uses
its default, `english`, unless the input names a language itself. A form
that an earlier version saved still holds `english`: set it to `(none)`
once.

## `--json` {#ms-verify-json}

Boolean. Emit a single success JSON object on stdout (fields:
`schema_version`, `status`, `message`) instead of the labeled-text
OK line. Default off.

The `status` field is `valid` for the no-phrase path and
`round-trip-ok` for the `--phrase`-supplied path. Failure paths
emit the standard `ms-cli` error envelope on stdout under `--json`
(not the success object).

## `--in` {#ms-verify-in}

Path widget. Read the `ms1` string from FILE instead of the
positional. It is the private channel that frees stdin: a path on
argv is not secret, so a run that uses it shows no run-confirm modal. The GUI lets only
one input source through: the first filled source wins and the others
grey out, because the CLI refuses `--in` alongside them.

## Positional `ms1`

A single `ms1` string to verify. Optional at the clap level; when
omitted or set to literal `-`, the binary reads the string from
stdin. In the GUI a typed `-` is refused (the GUI has no stdin of its
own to forward); on Linux the GUI itself sends the typed card as a
positional `-` over stdin (see [Secret channels](#secret-channels)).

## Worked example — bare verify

1. **ms** tab; pick **Verify (phrase ↔ ms1 round-trip)**.
2. Paste the canonical `ms1` into the `ms1` positional field:

   ```text
   ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
   ```

3. Leave `--phrase` empty.
4. Click **Run**. The run-confirm modal fires, because the `ms1`
   positional is secret-bearing even with `--phrase` empty. On Linux
   the card goes over stdin (argv ends in `-- -`); on macOS and Windows
   the field is disabled (see [Secret handling](#secret-channels-other-os)).
   Confirm to proceed.

The output panel emits the simple OK line on stdout and exit 0:

```{.text include="65-ms-verify-bare.out"}
OK: valid v0.1 entr (12 words, 50 chars)
```

## Worked example — round-trip with phrase

1. **ms** tab; pick **Verify (phrase ↔ ms1 round-trip)**.
2. Paste the canonical `ms1` into the `ms1` positional field.
3. `--phrase` (it shows the words): paste

   ```text
   abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about
   ```

4. Leave `--language` at default `english`.
5. **Run**. The run-confirm modal fires (because `--phrase` is
   non-empty); confirm to proceed.

The output panel emits the round-trip OK line on stdout and exit 0:

```{.text include="65-ms-verify-roundtrip.out"}
OK: round-trip valid (12 words, language=english)
```

If the supplied phrase does not match the entropy in the `ms1`
(or if the wordlist disagrees), the binary exits 1 with stderr
`error: phrase mismatch (decoded does not match --phrase)`.

## Refusals

| Trigger | Refusal |
|---|---|
| `ms1` and `--phrase` both `-` | exit 64 with `error: cannot read both ms1 and --phrase from stdin` |
| Positional `ms1` is not a parseable BIP-93 string | exit 2 with `error: <codex32 parse error>` |
| `ms1` has wrong HRP / threshold / share-index / prefix byte | exit 2 with the matching `FormatViolation` message |
| `ms1` tag reserved (`seed`, `xprv`: planned, not yet supported) | **exit 2**, nothing on stdout; stderr `error: tag "<tag>" is planned but not yet supported by this ms (no seed or xprv card can be read yet); nothing was checked`. The card was not checked and is never reported OK. Under `--json`, the binary emits the standard error envelope on stdout instead |
| `--phrase` supplied and does not round-trip-match the decoded entropy | **exit 1** with `error: phrase mismatch (decoded does not match --phrase)` |
| `--phrase` does not parse under the chosen `--language` | exit 2 with `error: <bip39 error>` per `friendly_bip39` |
| `--language <token>` not a member of the 10-value set | clap-level value-parser refusal |
