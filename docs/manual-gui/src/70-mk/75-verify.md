# `mk verify` {#mk-verify}

Verify that one or more `mk1` strings decode cleanly (BCH check
passes, payload-format is valid) and optionally that their
decoded content matches user-supplied expected fields. **Exit 0**
on success; **exit 1** on content mismatch; **exit 2** on an invalid
input (a decode failure, a future format `UnsupportedVersion`, an
expected value that does not parse); **exit 64** on a command line
that cannot run. A card that decoded only after BCH correction adds
16 (17 for a mismatch on a corrected card), the OK line then reads
`decode after BCH correction`, and `--json` carries `"corrected": true`.

The content-match flags are all optional. A bare `mk verify
<mk1-strings>` exits 0 iff the strings decode cleanly. Supplying
any of `--xpub` / `--origin-fingerprint` / `--origin-path` /
`--tie` / `--untied` / `--from-md1` / `--from-md1-set` adds a
comparison with the matching decoded field; mismatch returns exit 1 with the
field name and the actual-vs-expected values.

> **GUI form:** see [GUI Forms › mk › verify](#gui-form-mk-verify).

## Outline {#mk-verify-outline}

- [`--xpub`](#mk-verify-xpub) — expected xpub (exit 1 on mismatch)
- [`--origin-fingerprint`](#mk-verify-origin-fingerprint) — expected master fingerprint
- [`--origin-path`](#mk-verify-origin-path) — expected derivation path
- [`--tie`](#mk-verify-tie) — a wallet that the card must name (repeating)
- [`--untied`](#mk-verify-untied) — the card must name no wallet
- [`--from-md1`](#mk-verify-from-md1) — a policy card that the card must belong to (repeating)
- [`--from-md1-set`](#mk-verify-from-md1-set) — the same, from `md1` strings in a file (repeating)
- [`--json`](#mk-verify-json) — emit JSON envelope on stdout
- [`--in`](#mk-verify-in) — read `mk1` strings from a file, one per line

## `--xpub` {#mk-verify-xpub}

Expected extended public key. Optional. When supplied, the
binary parses it via `parse_xpub` and compares against the
decoded card's xpub field. Mismatch returns exit 1 with
`error: verify mismatch on xpub: expected <expected>, got
<actual>` (per `crates/mk-cli/src/error.rs:65-75` ContentMismatch
formatting).

## `--origin-fingerprint` {#mk-verify-origin-fingerprint}

Expected master fingerprint, 8 lowercase hex chars. Optional.
The comparison handles the privacy-preserving case: if the
decoded card has `origin_fingerprint: None`, the mismatch
message reports `actual: (omitted, privacy-preserving mode)`
(per `crates/mk-cli/src/cmd/verify.rs:74-80`).

## `--origin-path` {#mk-verify-origin-path}

Expected BIP-32 derivation path (e.g. `m/84'/0'/0'`). Optional.
Compared against the decoded card's `origin_path` after parsing
via `parse_derivation_path`. Mismatch returns exit 1.

## `--tie` {#mk-verify-tie}

A wallet that the card must name, by its tie: 8 hex characters.
**Repeating**; the order does not matter. If the card also names a
wallet that you did not ask for, a note says which.

## `--untied` {#mk-verify-untied}

Checkbox. The card must name no wallet. Not together with
[`--tie`](#mk-verify-tie). The box is never saved.

## `--from-md1` {#mk-verify-from-md1}

An `md1` string of a policy card that holds every key. `mk` compares
the card's key and path with the policy, and a card that names a
wallet must name this one. **Repeating**: one row per string.

A card that names no wallet is compared by its key and path only.
The exit line then does not read `done` alone, but `done, but the
wallet tie of a key card was not compared: read why below`, and
`mk`'s note stands under it.

## `--from-md1-set` {#mk-verify-from-md1-set}

Path, repeating. Reads `md1` strings from FILE, as in
[`mk encode`](#mk-encode-from-md1-set). Lines that are not `md1`
strings are skipped.

## `--json` {#mk-verify-json}

Boolean. Emit a JSON envelope on stdout. On success: a single
JSON object with `schema_version`, `ok: true`, `chunks`, and
`wallet_ties`. On failure: the standard `mk-cli` error
envelope on stdout (the mismatch-detail rides in the envelope's
`details` field per `error.rs:91-105`).
When you supply descriptor cards, inspect `membership` in the JSON for
each policy. An equal tie alone does not establish full membership. If
the descriptor omits an origin and the expected path differs, check the
original wallet and all key origins before making replacement cards.
Keep the originals until replacements have been verified.

## `--in` {#mk-verify-in}

Path. Reads `mk1` strings from FILE, one per line, instead of (or in
addition to) the positional `mk1-strings`. Display separators are
stripped, so a card transcribed in grouped form re-ingests.

## Positional `mk1-strings`

One or more `mk1` strings. **Repeating** positional. The literal
`-` causes the binary to read one string per line from stdin
until EOF.

## Worked example — bare verify (no content-match)

1. **mk** tab; pick **Verify (mk1 content-match)**.
2. Paste both canonical mk1 strings into the `mk1-strings` field
   (one per row).
3. Leave the `--xpub`, `--origin-*`, `--tie`, `--untied` and
   `--from-md1` fields empty.
4. **Run**.

The output panel emits exit 0 and stdout:

```{.text include="75-mk-verify-bare.out"}
OK: mk1 string(s) decode cleanly (and any --xpub / --origin-* / --tie / --untied / --from-md1 inputs match)
```

(The suffix mentions the content-match flags unconditionally per
`cmd/verify.rs:128-137`; the trailing parenthetical is literal
even when no content-match flags were supplied.)

This run compared no wallet: none was given. The exit line therefore
reads `exit: 0 — done, but the wallet tie of a key card was not
compared: read why below`. Give `--tie` or the policy card to have it
compared.

## Worked example — content-match all fields

1. **mk** tab; **Verify** subcommand.
2. Paste both canonical mk1 strings.
3. `--xpub`: paste the canonical xpub
   (`xpub6BmeGmRo4Los…oCp2z6a`).
4. `--origin-fingerprint`: `deadbeef`.
5. `--origin-path`: `m/84'/0'/0'`.
6. `--tie`: `c0ffee00`.
7. **Run**.

All four fields match the decoded values; stdout emits the same
`OK:` line and exit 0. Changing any field to a non-matching
value (e.g. `--origin-fingerprint cafebabe`) exits 1 with stderr
`error: verify mismatch on origin_fingerprint: expected cafebabe,
got deadbeef`.

## Refusals

| Trigger | Refusal |
|---|---|
| No positional `mk1-strings` provided AND stdin not used | clap-level `required` error |
| Any positional that does not parse as `mk1` | exit 2 with the matching `mk-codec` error |
| Supplied chunks have inconsistent `chunk_set_id` headers | exit 2 with `error: chunk_set_id mismatch` |
| `mk1` future-format (`UnsupportedVersion`) | exit 2 with `error: unsupported version …` |
| `--xpub <value>` does not match the decoded card | **exit 1** with `error: verify mismatch on xpub: expected <expected>, got <actual>` |
| `--origin-fingerprint <value>` does not match the decoded card | **exit 1** with `error: verify mismatch on origin_fingerprint: …` (privacy-preserving mode reports `actual: (omitted, privacy-preserving mode)`) |
| `--origin-path <value>` does not match | **exit 1** with `error: verify mismatch on origin_path: …` |
| The card names wallets, and one that you asked for with `--tie`, `--from-md1` or `--from-md1-set` is not among them | **exit 1** with `error: verify mismatch on wallet_ties: expected <tie>, got <ties>` |
| `--untied`, and the card names a wallet | **exit 1** with `error: verify mismatch on wallet_ties: expected none, got <ties>` |
| `--untied` beside `--tie` | the form stops Run: `--untied asks that the card names no wallet, and --tie that it names one; give one of them` |
| `--xpub` / `--origin-fingerprint` / `--tie` / `--from-md1` value fails its own parse (bad hex, malformed xpub, etc.) | exit 2 with `error: …` per the matching `parse_*` helper |
