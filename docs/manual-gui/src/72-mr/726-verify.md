# `mr verify` {#mr-verify}

Re-read an engraved card and check it against ids, keys or seeds. The form takes seeds and passphrases only from files you pick (`--seeds-file`, `--passphrase-file`); a run that types a seed is a command-line task.

In the subcommand selector the form is titled **Verify (check a card against keys and seeds)**.

> **GUI form:** see [GUI Forms › mr › verify](#gui-form-mr-verify).

## Outline {#mr-verify-outline}

- [`--seat-lines`](#mr-verify-seat-lines) — Check `--seeds` against the seat-key lines of a sealed or executor-mode heir's kit, reading no card: a file, or the text itself; only lines that begin "seat key:" are read
- [`--set-id`](#mr-verify-set-id) — Fails unless the card's set id is ID (16 hex digits)
- [`--digest`](#mr-verify-digest) — Fails unless the card digest is D (16 hex digits, not `export`'s 8-digit `[card …]` prefix): proves this engraving
- [`--against`](#mr-verify-against) — Checks that member (0, 0) matches this md1 card (its strings in one value, separated by spaces)
- [`--keys`](#mr-verify-keys) — Keys: mk1 plates (in groups or not, as `mk encode` prints them; a chunked plate's strings in one value, separated by spaces, or as values one after another) or `[fingerprint/path]xpub` records, each optionally `@i=`-bound
- [`--keys-file`](#mr-verify-keys-file) — A file of keys: one key per line (a plate or a record, with its `@i=` binding where it has one), a chunked plate's strings as consecutive lines
- [`--seeds-file`](#mr-verify-seeds-file) — A file of seeds only you can read (mode 600): one seed per line (its words, or its ms1 plate), as typed at the `--seeds -` prompt; repeat for each file, in seed order
- [`--seed-language`](#mr-verify-seed-language) — The wordlist of seed n: `<n>=<lang>` (english, japanese, korean, spanish, chinese-simplified, chinese-traditional, french, italian, czech, portuguese)
- [`--accept-seed-language`](#mr-verify-accept-seed-language) — Consent to use seed n in a language other than English
- [`--passphrase-file`](#mr-verify-passphrase-file) — A seed's BIP-39 passphrase, read from a file: give `<n>=<path>` (`<n>` its input position) or `<letter>=<path>` (a letter one given seed has); one line end at the file's end is dropped
- [`--seat-check`](#mr-verify-seat-check) — A seat's seat check as its holder compared it, as the kit notes give it: the card's set id (or its 8-hex-digit prefix) and a colon (optional on a run of one card), then `@i=sc:` and the 32 hex digits; ties a seat nothing on the card ties, and refuses a different key
- [`--card`](#mr-verify-card) — Another card of this set's chain, one card per value (a chunked card's strings in one value, separated by spaces); repeat for each card
- [`--network`](#mr-verify-network) — Network: main (default; `mainnet` is accepted too), signet, testnet or regtest

## `--seat-lines` {#mr-verify-seat-lines}

Text field. Check `--seeds` against the seat-key lines of a sealed or executor-mode heir's kit, reading no card: a file, or the text itself; only lines that begin "seat key:" are read.

## `--set-id` {#mr-verify-set-id}

Text field. Fails unless the card's set id is ID (16 hex digits).

## `--digest` {#mr-verify-digest}

Text field. Fails unless the card digest is D (16 hex digits, not `export`'s 8-digit `[card …]` prefix): proves this engraving.

## `--against` {#mr-verify-against}

Text field. Checks that member (0, 0) matches this md1 card (its strings in one value, separated by spaces).

## `--keys` {#mr-verify-keys}

Text field, repeating. Keys: mk1 plates (in groups or not, as `mk encode` prints them; a chunked plate's strings in one value, separated by spaces, or as values one after another) or `[fingerprint/path]xpub` records, each optionally `@i=`-bound.

## `--keys-file` {#mr-verify-keys-file}

Path field with a **Browse…** button (an open-file dialog). A file of keys: one key per line (a plate or a record, with its `@i=` binding where it has one), a chunked plate's strings as consecutive lines.

## `--seeds-file` {#mr-verify-seeds-file}

Path field with a **Browse…** button (an open-file dialog). Repeatable. A file of seeds only you can read (mode 600): one seed per line (its words, or its ms1 plate), as typed at the `--seeds -` prompt; repeat for each file, in seed order.

## `--seed-language` {#mr-verify-seed-language}

Repeating row: a seed position (a number) and a language from a dropdown (english, japanese, korean, spanish, chinese-simplified, chinese-traditional, french, italian, czech, portuguese), sent as `N=LANG`. The wordlist of seed n: `<n>=<lang>` (english, japanese, korean, spanish, chinese-simplified, chinese-traditional, french, italian, czech, portuguese).

## `--accept-seed-language` {#mr-verify-accept-seed-language}

Repeating row: a seed position (a number), sent as `N`. Consent to use seed n in a language other than English.

## `--passphrase-file` {#mr-verify-passphrase-file}

Repeating row: a seed position (a number) and a file, chosen with **Browse…** (an open-file dialog), sent as `N=PATH`. The GUI passes the path and never opens the file; `mr` reads and checks it. The paths are remembered between runs like any path field; the file contents never are. A seed's BIP-39 passphrase, read from a file: give `<n>=<path>` (`<n>` its input position) or `<letter>=<path>` (a letter one given seed has); one line end at the file's end is dropped.

## `--seat-check` {#mr-verify-seat-check}

Text field, repeating. A seat's seat check as its holder compared it, as the kit notes give it: the card's set id (or its 8-hex-digit prefix) and a colon (optional on a run of one card), then `@i=sc:` and the 32 hex digits; ties a seat nothing on the card ties, and refuses a different key. Repeatable.

## `--card` {#mr-verify-card}

Text field, repeating. Another card of this set's chain, one card per value (a chunked card's strings in one value, separated by spaces); repeat for each card.

## `--network` {#mr-verify-network}

Dropdown: `main`, `signet`, `testnet`, `regtest`. Network: main (default; `mainnet` is accepted too), signet, testnet or regtest. The CLI's default is `main`; the GUI field starts empty until you [choose the network](#tab-mr).

### Outline {#mr-verify-network-outline}

- [`main`]{#mr-verify-network-main} — Bitcoin mainnet, where coins have real value.
- [`signet`]{#mr-verify-network-signet} — The signed Bitcoin test network.
- [`testnet`]{#mr-verify-network-testnet} — The public Bitcoin test network.
- [`regtest`]{#mr-verify-network-regtest} — A local test chain.

## Positional `mr1`

The card's mr1 strings (one, or each chunk of a chunked card). Optional. Repeating: one string per row.
