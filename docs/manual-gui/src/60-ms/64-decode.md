# `ms decode` {#ms-decode}

Decode an `ms1` string back to its BIP-39 mnemonic and raw entropy
bytes. The inverse of [`ms encode`](#ms-encode). Wordlist is
disambiguated via [`--language`](#ms-decode-language); when
omitted, the binary defaults to English and emits an explicit
`DEFAULT` annotation on both stderr and the stdout `language:`
line so users notice when the default may not match their wallet.

> **GUI form:** see [GUI Forms › ms › decode](#gui-form-ms-decode).
>
> **Output:** the output pane masks this verb's stdout, every run, until you tick **reveal** (see [Masked output](#secret-output-masking)); **Clear result** drops it.

## Outline {#ms-decode-outline}

- [`--language`](#ms-decode-language) — BIP-39 wordlist for the recovered phrase (default `english`, with explicit-default annotation)
- [`--json`](#ms-decode-json) — emit a single JSON object on stdout
- [`--in`](#ms-decode-in) — read the `ms1` string from a file
- [`--out`](#ms-decode-out) — write the recovered phrase to a new file instead of showing it

## `--language` {#ms-decode-language}

BIP-39 wordlist used to render the recovered phrase. Optional;
when omitted, the binary defaults to English **and emits a
"DEFAULT" annotation** per SPEC §6.3 on both the stderr
diagnostic line and the stdout `language:` line. This is the
hazard-surfacing default: if your wallet was created with a
non-English wordlist and you decode without `--language`, the
output mnemonic will be the wrong words for the same entropy
bytes — the binary nudges you to verify.

Dropdown widget; 10 valid values, hyphenated Chinese tokens (see
[§61 cross-tab divergence](#ms-per-tab-reference)).

### Outline {#ms-decode-language-outline}

- [`english`](#ms-decode-language-english)
- [`japanese`](#ms-decode-language-japanese)
- [`korean`](#ms-decode-language-korean)
- [`spanish`](#ms-decode-language-spanish)
- [`chinese-simplified`](#ms-decode-language-chinese-simplified)
- [`chinese-traditional`](#ms-decode-language-chinese-traditional)
- [`french`](#ms-decode-language-french)
- [`italian`](#ms-decode-language-italian)
- [`czech`](#ms-decode-language-czech)
- [`portuguese`](#ms-decode-language-portuguese)
- [`(none)`](#ms-decode-language-)

### `english` {#ms-decode-language-english}

See [`ms encode --language english`](#ms-encode-language-english).
Default when `--language` is omitted; output carries an explicit
`DEFAULT` annotation in that case.

### `japanese` {#ms-decode-language-japanese}

See [`ms encode --language japanese`](#ms-encode-language-japanese).

### `korean` {#ms-decode-language-korean}

See [`ms encode --language korean`](#ms-encode-language-korean).

### `spanish` {#ms-decode-language-spanish}

See [`ms encode --language spanish`](#ms-encode-language-spanish).

### `chinese-simplified` {#ms-decode-language-chinese-simplified}

See [`ms encode --language
chinese-simplified`](#ms-encode-language-chinese-simplified).

### `chinese-traditional` {#ms-decode-language-chinese-traditional}

See [`ms encode --language
chinese-traditional`](#ms-encode-language-chinese-traditional).

### `french` {#ms-decode-language-french}

See [`ms encode --language french`](#ms-encode-language-french).

### `italian` {#ms-decode-language-italian}

See [`ms encode --language italian`](#ms-encode-language-italian).

### `czech` {#ms-decode-language-czech}

See [`ms encode --language czech`](#ms-encode-language-czech).

### `portuguese` {#ms-decode-language-portuguese}

See [`ms encode --language
portuguese`](#ms-encode-language-portuguese).

### `(none)` {#ms-decode-language-}

The preset of a new form: no `--language` is sent, and the program uses
its default, `english`, unless the input names a language itself. A form
that an earlier version saved still holds `english`: set it to `(none)`
once.

## `--json` {#ms-decode-json}

Boolean. Emit a single JSON object on stdout (fields:
`schema_version`, `entropy_hex`, `phrase`, `language`,
`word_count`, `language_defaulted`) instead of the labeled-block
text form. Default off.

The `language_defaulted` field is `true` iff the user omitted
`--language` — useful for programmatic detection of the
hazard-surfacing case.

## `--in` {#ms-decode-in}

Path widget. Read the `ms1` string from FILE instead of the
positional. It is the private channel that frees stdin: a path on
argv is not secret, so a run that uses it shows no run-confirm modal. The GUI lets only
one input source through: the first filled source wins and the others
grey out, because the CLI refuses `--in` alongside them.

## `--out` {#ms-decode-out}

Path widget. Write the recovered phrase (for a preimage card, its 64 hex
characters) to a new owner-only file (`0600`). The output panel then
carries no secret. An existing FILE is refused (exit 8) unless the
`--replace` box is ticked or you answer **Replace** at **Run** (see
[An existing output file](#an-existing-output-file)). `-` means stdout.

## Positional `ms1`

A single `ms1` string to decode. Optional at the clap level; when
omitted or set to literal `-`, the binary reads the string from
stdin. In the GUI a typed `-` is refused (the GUI has no stdin of its
own to forward); on Linux the GUI itself sends the typed card as a
positional `-` over stdin (see [Secret channels](#secret-channels)). The GUI renders this as a text field at the bottom of the
form.

## Worked example

1. **ms** tab; pick **Decode (ms1 → phrase)**.
2. Paste the canonical `ms1` into the `ms1` positional field:

   ```text
   ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
   ```

3. Leave `--language` unset.
4. Click **Run**. The run-confirm modal fires, because the `ms1`
   positional is secret-bearing. On Linux its argv ends in `-- -` and
   its **Secrets:** line reads
   `` <ms1> ← stdin via positional `-` + '\r\n' (typed) ``: the card
   goes over stdin. On macOS and Windows the
   field is disabled (see [Secret handling](#secret-channels-other-os)).
   Confirm to proceed.

The output panel renders the decoded entropy, phrase, and the
language line (with the explicit-default annotation since
`--language` was omitted):

```{.text include="64-ms-decode.out"}
entropy: 00000000000000000000000000000000
phrase: abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about
language: english (12 words, default — verify against your records)
```

Stderr adds the explicit-default diagnostic:

```{.text include="64-ms-decode.err" lines="1-1"}
note: --language defaulted to 'english'; if your wallet was created with a different wordlist, decode with --language <lang>.
```

## Refusals

| Trigger | Refusal |
|---|---|
| Positional `ms1` is not a parseable BIP-93 string | exit 2 with `error: <codex32 parse error>` |
| `ms1` parses but its tag is `entr`-adjacent unknown (not `entr`, not reserved-not-emitted) | exit 2 with `error: unknown tag …` |
| `ms1` tag is reserved (for example, `seed`) | exit 2 with `error: tag "seed" is planned but not yet supported by this ms; only its checksum was checked, not the secret it holds` on stderr. Under `--json`, the error envelope on stdout carries `kind: "FutureFormat"`. |
| `ms1` has wrong HRP / threshold / share-index / prefix byte | exit 2 with the matching `FormatViolation` message |
| `--language <token>` not a member of the 10-value set | clap-level value-parser refusal |
