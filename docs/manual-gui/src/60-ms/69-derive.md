# `ms derive` {#ms-derive}

\index{ms derive}Derive the **master fingerprint** (the cheapest
"did I recover the right seed?" check) and, with
[`--origin-path`](#ms-derive-origin-path), an **account xpub** for
watch-only setup (ms-cli v0.5+). This is **read-only public
derivation** — no master seed, root xprv, or private keys reach
stdout, and `ms` never signs. For secret-bearing outputs use the
toolkit's `mnemonic convert`.

The entropy source is one of: a positional `ms1` string, raw
[`--hex`](#ms-derive-hex) entropy, or a BIP-39
[`--phrase`](#ms-derive-phrase). The BIP-39 seed is `PBKDF2` over
the *language-specific* mnemonic string, so the fingerprint / xpub
depend on [`--language`](#ms-derive-language); when omitted,
`english` is used and annotated `DEFAULT` on stdout and stderr
(exactly like [`ms decode`](#ms-decode)).

> **GUI form:** see [GUI Forms › ms › derive](#gui-form-ms-derive).

## Outline {#ms-derive-outline}

- [`--hex`](#ms-derive-hex) — raw entropy hex (alternative to the `ms1`, secret-bearing)
- [`--phrase`](#ms-derive-phrase) — BIP-39 mnemonic (alternative to the `ms1`, secret-bearing)
- [`--origin-path`](#ms-derive-origin-path) — account origin path, by derivation scheme name; emits an account xpub
- [`--account`](#ms-derive-account) — account index for `--origin-path` (default `0`)
- [`--network`](#ms-derive-network) — `mainnet` or `testnet` (no preset: choose one); coin-type + xpub/tpub serialization
- [`--passphrase`](#ms-derive-passphrase) — BIP-39 passphrase (secret-bearing)
- [`--passphrase-stdin`](#ms-derive-passphrase-stdin) — read the BIP-39 passphrase from stdin
- [`--passphrase-exact`](#ms-derive-passphrase-exact) — keep a space or tab at an end of the passphrase
- [`--language`](#ms-derive-language) — BIP-39 wordlist (load-bearing; default `english`)
- [`--json`](#ms-derive-json) — emit a single JSON object on stdout instead of text
- [`--in`](#ms-derive-in) — read the `ms1` string from a file

## Positional `ms1`

A single `ms1` string to derive from. **Secret-bearing** —
schema-`secret: true` on the positional. Optional at the clap
level; when omitted or set to a literal `-`, the binary reads the
string from stdin. In the GUI a typed `-` is refused (the GUI has no
stdin of its own to forward); on Linux the GUI itself sends the typed
card as a positional `-` over stdin (see [Secret channels](#secret-channels)). Alternative to [`--hex`](#ms-derive-hex) /
[`--phrase`](#ms-derive-phrase). Any non-empty value triggers the
run-confirm modal.

## `--in` {#ms-derive-in}

Path widget. Read the `ms1` string from FILE instead of the
positional (or `--phrase` / `--hex`). It is the private channel that frees stdin: a path on
argv is not secret, so a run that uses it shows no run-confirm modal. The GUI lets only
one input source through: the first filled source wins and the others
grey out, because the CLI refuses `--in` alongside them.

## `--hex` {#ms-derive-hex}

Raw entropy as a hex string, an alternative to the positional
`ms1`. **Secret-bearing** — schema-`secret: true`. The GUI renders
this as a `SecretLineEdit` widget; a non-empty value fires the
run-confirm modal.

## `--phrase` {#ms-derive-phrase}

A BIP-39 mnemonic phrase, an alternative to the positional `ms1`.
**Secret-bearing** — schema-`secret: true`. The GUI renders this
as a `SecretLineEdit` widget; a non-empty value fires the
run-confirm modal. Parsed under [`--language`](#ms-derive-language).

## `--origin-path` {#ms-derive-origin-path}

Account origin path, by derivation scheme name. Dropdown widget; the
form presets none (`(none)`). When
supplied, `ms derive` additionally emits an **account xpub**; without
it, only the master fingerprint is emitted. `bip44` (legacy P2PKH),
`bip49` (P2SH-P2WPKH), `bip84` (native P2WPKH) and `bip86` (P2TR) are
single-sig account paths at `m/<purpose>'/<coin>'/<account>'`. The
`bip48-*` values are multisig account paths
(`m/48'/<coin>'/<account>'/<script>'`): `bip48-p2wsh` is native segwit
(script 2', the BIP's recommended default), `bip48-p2sh-p2wsh` is
nested segwit (script 1'), `bip48` names no script type and assumes 2'
(p2wsh) and says so, and `bip48-p2tr` is the taproot multisig
convention (script 3'). `bg002h-tr` and `bg002h-wsh` are the
constellation's own paths for taproot and wsh keys,
`m/270028'/<coin>'/<account>'/0'` and `/1'`. The coin index follows
[`--network`](#ms-derive-network); the account index follows
[`--account`](#ms-derive-account).

### Outline {#ms-derive-origin-path-outline}

- [`bip44`]{#ms-derive-origin-path-bip44} — Legacy P2PKH accounts.
- [`bip49`]{#ms-derive-origin-path-bip49} — Nested SegWit accounts.
- [`bip84`]{#ms-derive-origin-path-bip84} — Native SegWit accounts.
- [`bip86`]{#ms-derive-origin-path-bip86} — Single-key Taproot accounts.
- [`bip48-p2wsh`]{#ms-derive-origin-path-bip48-p2wsh} — Native SegWit multisig, script index 2.
- [`bip48-p2sh-p2wsh`]{#ms-derive-origin-path-bip48-p2sh-p2wsh} — Nested SegWit multisig, script index 1.
- [`bip48`]{#ms-derive-origin-path-bip48} — Assume native SegWit multisig, script index 2.
- [`bip48-p2tr`]{#ms-derive-origin-path-bip48-p2tr} — Taproot multisig, script index 3.
- [`bg002h-tr`]{#ms-derive-origin-path-bg002h-tr} — Refugium Taproot keys, script index 0.
- [`bg002h-wsh`]{#ms-derive-origin-path-bg002h-wsh} — Refugium witness script keys, script index 1.

## `--account` {#ms-derive-account}

Account index for [`--origin-path`](#ms-derive-origin-path). Text widget
(`u32`); default `0`. Selects the hardened account level in
`m/<purpose>'/<coin>'/<account>'`. Has no effect without
`--origin-path`.

## `--network` {#ms-derive-network}

Network selector. Dropdown widget; `mainnet` or `testnet`. There is no
preset: Run stays off with `Choose the network first.` until you choose
one. Sets the coin-type in the derivation path and the xpub
(`xpub`) vs tpub (`tpub`) serialization of the account key.

### Outline {#ms-derive-network-outline}

- [`mainnet`]{#ms-derive-network-mainnet} — Bitcoin mainnet, where coins have real value.
- [`testnet`]{#ms-derive-network-testnet} — The public Bitcoin test network.

## `--passphrase` {#ms-derive-passphrase}

The optional BIP-39 passphrase (the "25th word"). **Secret-
bearing** — schema-`secret: true`. The GUI renders this as a
`SecretLineEdit` widget; a non-empty value fires the run-confirm
modal. Conflicts with
[`--passphrase-stdin`](#ms-derive-passphrase-stdin). The passphrase
changes the derived seed, so the fingerprint and xpub differ from
the no-passphrase derivation.

## `--passphrase-stdin` {#ms-derive-passphrase-stdin}

Boolean. Read the BIP-39 passphrase from stdin instead of the
[`--passphrase`](#ms-derive-passphrase) argument (keeps the
passphrase off the argv). Conflicts with `--passphrase`. Default
off.

## `--passphrase-exact` {#ms-derive-passphrase-exact}

Checkbox. Tick it only when a space, a tab or a byte-order mark at the start
or end is really part of your passphrase. Without it such a passphrase is
refused (exit 8), so you are not shown the fingerprint of a passphrase with
a stray space. With it and without it are two different wallets. The box is
never saved.

## `--language` {#ms-derive-language}

BIP-39 wordlist used to interpret [`--phrase`](#ms-derive-phrase).
**Load-bearing** — the seed is `PBKDF2` over the language-specific
phrase, so the wrong wordlist yields a different fingerprint /
xpub. Optional; defaults to `english` (annotated `DEFAULT`).
Dropdown widget; 10 valid values, hyphenated Chinese tokens (see
[§61 cross-tab divergence](#ms-per-tab-reference)).

### Outline {#ms-derive-language-outline}

- [`english`](#ms-derive-language-english)
- [`japanese`](#ms-derive-language-japanese)
- [`korean`](#ms-derive-language-korean)
- [`spanish`](#ms-derive-language-spanish)
- [`chinese-simplified`](#ms-derive-language-chinese-simplified)
- [`chinese-traditional`](#ms-derive-language-chinese-traditional)
- [`french`](#ms-derive-language-french)
- [`italian`](#ms-derive-language-italian)
- [`czech`](#ms-derive-language-czech)
- [`portuguese`](#ms-derive-language-portuguese)
- [`(none)`](#ms-derive-language-)

### `english` {#ms-derive-language-english}

See [`ms encode --language english`](#ms-encode-language-english).
Default; annotated `DEFAULT` when omitted.

### `japanese` {#ms-derive-language-japanese}

See [`ms encode --language japanese`](#ms-encode-language-japanese).

### `korean` {#ms-derive-language-korean}

See [`ms encode --language korean`](#ms-encode-language-korean).

### `spanish` {#ms-derive-language-spanish}

See [`ms encode --language spanish`](#ms-encode-language-spanish).

### `chinese-simplified` {#ms-derive-language-chinese-simplified}

See [`ms encode --language
chinese-simplified`](#ms-encode-language-chinese-simplified).

### `chinese-traditional` {#ms-derive-language-chinese-traditional}

See [`ms encode --language
chinese-traditional`](#ms-encode-language-chinese-traditional).

### `french` {#ms-derive-language-french}

See [`ms encode --language french`](#ms-encode-language-french).

### `italian` {#ms-derive-language-italian}

See [`ms encode --language italian`](#ms-encode-language-italian).

### `czech` {#ms-derive-language-czech}

See [`ms encode --language czech`](#ms-encode-language-czech).

### `portuguese` {#ms-derive-language-portuguese}

See [`ms encode --language
portuguese`](#ms-encode-language-portuguese).

### `(none)` {#ms-derive-language-}

The preset of a new form: no `--language` is sent, and the program uses
its default, `english`, unless the input names a language itself. A form
that an earlier version saved still holds `english`: set it to `(none)`
once.

## `--json` {#ms-derive-json}

Boolean. Emit a single JSON object on stdout instead of the
labeled-text form. Default off. Fields: `schema_version`,
`master_fingerprint`, `network`, `account_path?`, `account_xpub?`,
`language`, `language_defaulted` (the `account_*` fields are
present only with [`--origin-path`](#ms-derive-origin-path)).

## Worked example — master fingerprint + bip84 account xpub

:::danger
Examples use the canonical all-`abandon` test vector — a
**public** seed swept since 2017. Never engrave or fund any wallet
derived from it.
:::

1. **ms** tab; pick **Derive (master fingerprint + account
   xpub)**.
2. Paste the canonical `ms1` into the `ms1` positional field:

   ```text
   ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
   ```

3. [`--origin-path`](#ms-derive-origin-path): `bip84`.
4. Choose `mainnet` in [`--network`](#ms-derive-network). Leave
   [`--account`](#ms-derive-account) at `0` and
   [`--language`](#ms-derive-language) at default `english`.
5. Click **Run**. The run-confirm modal fires (secret-bearing
   `ms1`); confirm to proceed.

The output panel emits the public derivation result on stdout:

```{.text include="69-ms-derive-bip84.out"}
master_fingerprint:  73c5da0a
account_path:        m/84'/0'/0'
account_xpub:        xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V
language:            english (DEFAULT)
```

## Refusals

| Trigger | Refusal |
|---|---|
| No entropy source (`ms1` / `--hex` / `--phrase`) | clap refusal: required input not provided |
| More than one entropy source | clap-group refusal: mutually-exclusive |
| `--passphrase` and `--passphrase-stdin` together | clap conflict refusal |
| `--account` without `--origin-path` | the account index is ignored (master-fingerprint-only output) |
| `--phrase` with invalid BIP-39 checksum | exit 2 with `error: <bip39 error>` |
| `--language <token>` not in the 10-value set | clap value-parser refusal |
