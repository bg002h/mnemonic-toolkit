# `mk encode` {#mk-encode}

Encode an extended public key (xpub) plus origin metadata
(master fingerprint, derivation path) into one or more `mk1`
strings. The card names the wallet that it belongs to by a tie of
8 hex characters, unless you ask for a card that names none. The encoder may emit
a single `mk1` (regular BCH variant) or split the payload across
multiple chunks (chunked-with-long-leading-code variant) when the
single-string size would exceed the BCH budget.

Conditional input rule: `--origin-fingerprint` and
`--privacy-preserving` are mutually exclusive — enforced by a
runtime guard at `crates/mk-cli/src/cmd/encode.rs:58-62` (the
clap `--arg` attributes do NOT carry a `conflicts_with`, despite
the doc-comments' "Mutually exclusive with …" phrasing). The
conditional-visibility engine at
`mnemonic-gui/src/form/conditional::mk_encode` mirrors the
runtime guard: setting either flag disables the other.

The form also needs to know which wallet the card names. Give the
policy card that holds every key, in
[`--from-md1`](#mk-encode-from-md1) or
[`--from-md1-set`](#mk-encode-from-md1-set), or the tie itself in
[`--tie`](#mk-encode-tie). Or tick [`--untied`](#mk-encode-untied)
for a card that names none. Run and Copy wait until one is given.

> **GUI form:** see [GUI Forms › mk › encode](#gui-form-mk-encode).

## Outline {#mk-encode-outline}

- [`--group-size`](#mk-encode-group-size) — display grouping width, characters per group (default 0 = unbroken)
- [`--separator`](#mk-encode-separator) — display-grouping separator (`space` only; default `space`)
- [`--xpub`](#mk-encode-xpub) — BIP-32 extended public key (required)
- [`--origin-fingerprint`](#mk-encode-origin-fingerprint) — master fingerprint (XOR with `--privacy-preserving`)
- [`--origin-path`](#mk-encode-origin-path) — BIP-32 derivation path (required)
- [`--path-exact`](#mk-encode-path-exact) — take a path without its hardening marks
- [`--short-path`](#mk-encode-short-path) — write the path in its short form where it has one
- [`--tie`](#mk-encode-tie) — a wallet that the card names, by its tie (repeating)
- [`--from-md1`](#mk-encode-from-md1) — the policy card whose wallet the card names (repeating)
- [`--privacy-preserving`](#mk-encode-privacy-preserving) — omit fingerprint from the mk1 (XOR with `--origin-fingerprint`)
- [`--json`](#mk-encode-json) — emit a single JSON object instead of one mk1 string per line
- [`--chunk-set-id`](#mk-encode-chunk-set-id) — pin the 20-bit `chunk_set_id` (conformance fixtures only)
- [`--in`](#mk-encode-in) — read the key records from a file (one `[fingerprint/path]xpub` per line)
- [`--out`](#mk-encode-out) — write the `mk1` artifact to a file instead of stdout
- [`--from-md1-set`](#mk-encode-from-md1-set) — the same, from `md1` strings in a file (repeating)
- [`--untied`](#mk-encode-untied) — make a shorter card that names no wallet

## `--group-size` {#mk-encode-group-size}

Number widget (range 0–65535; default `0`). mstring display
grouping: break each emitted `mk1` string into groups of N
characters separated by [`--separator`](#mk-encode-separator).
`0` (the default) emits an unbroken single line. **Cosmetic only** — intake
strips separators, so a grouped card and an unbroken card both
re-ingest identically on [`mk decode`](#mk-decode) / inspect /
verify. Display grouping is suppressed under `--json`: the JSON
`mk1_strings` field always carries the unbroken form.

## `--separator` {#mk-encode-separator}

Dropdown (`space` only; default `space`). The grouping character
inserted every [`--group-size`](#mk-encode-group-size) characters.
`hyphen` and `comma` were retired. Non-load-bearing — like
`--group-size` it affects only the rendered card, not the decoded
bytes.

### Outline {#mk-encode-separator-outline}

- [`space`](#mk-encode-separator-space) — ASCII space (default)

### `space` {#mk-encode-separator-space}

ASCII space (`U+0020`). The default. Groups read as
`mk1pp ydzkp qpcqu …`.

## `--xpub` {#mk-encode-xpub}

The BIP-32 extended public key to encode. **Required.** Plain
Text widget. Accepts the canonical xpub-prefixed form
(`xpub6…` for mainnet; `tpub…` for testnet/signet/regtest; the
mk1 format encodes the network indicator internally). The mk1
encoder embeds the 33-byte compressed pubkey + 32-byte chaincode
from the parsed BIP-32 envelope.

## `--origin-fingerprint` {#mk-encode-origin-fingerprint}

The master-key fingerprint, 8 lowercase hex chars (= 4 bytes).
Optional. Mutually exclusive with
[`--privacy-preserving`](#mk-encode-privacy-preserving) — the
conditional-visibility engine `Disables` whichever flag the user
did not select.

When omitted (and `--privacy-preserving` is also omitted), the
encoded mk1 carries `origin_fingerprint = None`. At the wire
format the two omission paths produce identical bytes — per
`encode.rs:77-82` both `(None, true)` and `(None, false)` resolve
to the same `KeyCard::new(...)` call argument. The
`--privacy-preserving` flag exists to make operator intent
explicit and to gate the runtime mutual-exclusion check; it does
not change the encoded bytes for an already-omitted fingerprint.

## `--origin-path` {#mk-encode-origin-path}

The BIP-32 derivation path from the master xprv to the supplied
xpub. **Required.** Plain Text widget. Accepts the conventional
form `m/<index>'/<index>'/...` where `'` (or `h`) marks
hardened children. Example: `m/84'/0'/0'` for a single-sig
mainnet BIP-84 account.

The encoder validates the path against mk-codec's path-indicator
dictionary; unknown or unrepresentable paths produce
`error: invalid path indicator …` or `error: path too deep …` at
exit 2.

## `--path-exact` {#mk-encode-path-exact}

Checkbox. A path that begins with 44, 45, 48, 49, 84, 86 or 87 and has no
hardening mark (`h` or `'`) on the purpose, coin type, account or (for 48)
script type is refused (exit 2; under 45 only the purpose counts). Mostly a
mark was lost when the path was copied, and the message prints the path
that was probably meant. Tick the box only when you know that your wallet
was made on the path exactly as written,
here in [`--origin-path`](#mk-encode-origin-path). Without the marks it is another
wallet, one that no other wallet program shows by itself; so never tick it
only to get past the message. The box is never saved.

## `--short-path` {#mk-encode-short-path}

Checkbox. Writes the origin path in its short form where it has one, so fewer characters to engrave: BIP 44, 48, 49, 84, 86, 87 and Refugium paths at any account number. Nothing is left out of the card. A program that does not know the form refuses the card: read the card with each program you will use before you rely on it. Where a path has no short form, or is one byte already, the card is made as without the box and a note says so. The box is never saved.

## `--tie` {#mk-encode-tie}

A wallet that the card names, by its tie: 8 hex characters, as
`md inspect` prints it after `wallet-tie:`, or as Bundle prints it
after `# wallet tie:`. **Repeating**: a key that is used in several
wallets can name each of them, one per row.

`mk` does not check a tie against the key. Prefer the policy card in
[`--from-md1`](#mk-encode-from-md1): then `mk` also checks that the
key is one of the wallet's. A card with a wrong tie is refused, or
warned about, when you restore from it.

## `--from-md1` {#mk-encode-from-md1}

An `md1` string of a policy card that holds every key. The card
names the wallet of that policy, and `mk` refuses a key or a path
that the policy does not have. **Repeating**: one row per string; the
strings of several policy cards may stand together.

A template card without keys has no tie yet, because the wallet
depends on every key. `mk` refuses it.

[`--tie`](#mk-encode-tie) and the policy cards may be used together;
the card then names every wallet given.

## `--privacy-preserving` {#mk-encode-privacy-preserving}

Boolean. Omits the master fingerprint from the encoded `mk1`.
Default off. Mutually exclusive with
[`--origin-fingerprint`](#mk-encode-origin-fingerprint).

Use case: cold-card scenarios where the master fingerprint is
considered metadata-leakage (it bridges this card to other cards
under the same master). The card still names its wallet. The decoded card
shows `origin_fingerprint: (omitted, privacy-preserving mode)`
for these.

## `--json` {#mk-encode-json}

Boolean. Emit a single JSON object on stdout (fields:
`schema_version`, `mk1_strings`, `chunk_count`, `code_variant`)
instead of one mk1 string per stdout line. Default off.

The `code_variant` field reports the first chunk's variant
(`regular` for single-chunk emission; `long` for chunked
emission's leading chunk).

## `--chunk-set-id` {#mk-encode-chunk-set-id}

Text widget, hex (`0x` prefix optional). Pin the 20-bit `chunk_set_id`
instead of deriving it from the payload. Chunked output only —
single-string encodings carry no such field. It exists for vector
regeneration and conformance fixtures; the derived default is already
deterministic, so ordinary encoding never needs it.

## `--in` {#mk-encode-in}

Path. Reads the key records from FILE: `mk encode`'s own input
material, one `[fingerprint/path]xpub` per line. Mutually exclusive
with `--xpub`, `--origin-path`, `--origin-fingerprint` and
`--privacy-preserving`.

## `--out` {#mk-encode-out}

Path. Writes the `mk1` artifact to FILE, created `0600`, instead of
to stdout. It **overwrites** an existing file.

## `--from-md1-set` {#mk-encode-from-md1-set}

Path, repeating. Reads `md1` strings from FILE (what `md encode --out`
writes) and names their wallets exactly as repeated
[`--from-md1`](#mk-encode-from-md1) does. Lines that are not `md1`
strings are skipped; a file with no `md1` string is refused.

## `--untied` {#mk-encode-untied}

Checkbox. Makes a shorter card that names no wallet. The line under
the box says what that costs: `The card names no wallet. Nothing on
it will show if it is mixed up with a card of another wallet of the
same kind.`

Not together with `--tie`, `--from-md1` or `--from-md1-set`: Run
waits until you leave one side out. The box is never saved.

## Worked example — typical mainnet mk1 with fingerprint

1. **mk** tab; pick **Encode (xpub → mk1)**.
2. `--xpub`:
   `xpub6BmeGmRo4LosAcU21HDaGcvtaQ7GrqQcY48nBkE22qM6KVwQUjRJ1BGzk84SFVHgLcd61Vcnhr8petHexjjn5WbQ9PriVrRhphw4oCp2z6a`
3. `--origin-fingerprint`: `deadbeef`
4. `--origin-path`: `m/84'/0'/0'`
5. `--tie`: `c0ffee00`
6. **Run**. No run-confirm modal — `mk encode` operates on
   public material.

The output panel emits two `mk1` strings, one per chunk, to
stdout (the payload exceeds the single-chunk size budget so the
encoder picks chunked emission):

```text
mk1pplkrkpqpcq…    (leading chunk; long BCH variant)
mk1pplkrkpp…       (trailing chunk; regular BCH variant)
```

The same key, path, tie and choice of the short path always give the same strings: the
`chunk_set_id` in them is worked out from the content. The published
vector in [§71](#mk-per-tab-reference) was made with a fixed
`chunk_set_id`, so its strings differ. Decode the pair with
[`mk decode`](#mk-decode) to confirm it.

`mk` also prints `note: the card names wallet c0ffee00`. Compare it
with the tie that `md inspect` prints for your policy card.

## Worked example — privacy-preserving mode

1. **mk** tab; **Encode** subcommand.
2. `--xpub`: same canonical xpub.
3. `--privacy-preserving`: checked.
4. Note that the conditional-visibility engine `Disables`
   `--origin-fingerprint` once `--privacy-preserving` is set.
5. `--origin-path`: `m/84'/0'/0'`.
6. `--tie`: `c0ffee00`.
7. **Run**.

The output panel emits the chunked pair under privacy-preserving
mode; decode via `mk decode` to confirm the
`origin_fingerprint` field reads `(omitted, privacy-preserving
mode)`.

## Refusals

| Trigger | Refusal |
|---|---|
| `--xpub` missing | clap-level `required` error |
| `--origin-path` missing | clap-level `required` error |
| Both `--origin-fingerprint` and `--privacy-preserving` supplied | exit 64 with `error: --privacy-preserving and --origin-fingerprint are mutually exclusive` (runtime guard at `encode.rs:58-62`; no clap `conflicts_with`, so the runtime always fires when both are present) |
| None of `--tie`, `--from-md1`, `--from-md1-set` and `--untied` | the form stops Run; `mk` says the same with exit 64: `say which wallet the card names: --from-md1 or --from-md1-set with the policy card that holds every key, or --tie as mr create printed it for this plate; or --untied for a shorter card that names none` |
| `--untied` beside `--tie`, `--from-md1` or `--from-md1-set` | the form stops Run; `mk` says the same with exit 64: `--untied makes a card that names no wallet; leave out --tie, --from-md1 and --from-md1-set` |
| `--tie 00000000` | the form stops Run; `mk` says the same with exit 2: `--tie 00000000 names no wallet; use --untied` |
| `--tie <value>` not 8 hex characters | the form stops Run with `--tie takes 8 hex characters.` |
| `--from-md1` with a policy card that lacks a key | exit 2: `the policy card holds no key for @<i>, so the wallet has no name yet: it needs every key. …` |
| `--from-md1 <value>` not a parseable md1 | exit 2 with `error: md1 input rejected: …` per `md-codec` |
| `--origin-fingerprint <value>` not 8 hex chars | exit 2 with `error: …` per `parse_fingerprint` |
| `--xpub <value>` not a parseable BIP-32 extended public key | exit 2 with `error: …` per `parse_xpub` |
| `--origin-path <value>` not a parseable BIP-32 derivation path string | exit 2 with `error: …` per `parse_derivation_path` (caught before mk-codec dispatch) |
| `--origin-path <value>` parses but is rejected by mk-codec's path-indicator dictionary | exit 2 with `error: invalid path indicator …` or `error: path too deep …` |
