# `mr export` {#mr-export}

Export watch-only descriptors for a wallet or an heir.

In the subcommand selector the form is titled **Export (heir file and windows)**.

> **GUI form:** see [GUI Forms › mr › export](#gui-form-mr-export).

## Outline {#mr-export-outline}

- [`--card`](#mr-export-card) — Another card of the bundle or of this set's chain, scanned with the same keys or seeds (a chunked card's strings in one value, separated by spaces); repeat for each card
- [`--keys`](#mr-export-keys) — Keys: mk1 plates (in groups or not, as `mk encode` prints them; a chunked plate's strings in one value, separated by spaces, or as values one after another) or `[fingerprint/path]xpub` records, each optionally `@i=`-bound
- [`--keys-file`](#mr-export-keys-file) — A file of keys: one key per line (a plate or a record, with its `@i=` binding where it has one), a chunked plate's strings as consecutive lines
- [`--seeds-file`](#mr-export-seeds-file) — A file of seeds only you can read (mode 600): one seed per line (its words, or its ms1 plate), as typed at the `--seeds -` prompt; repeat for each file, in seed order
- [`--seed-language`](#mr-export-seed-language) — The wordlist of seed n: `<n>=<lang>` (english, japanese, korean, spanish, chinese-simplified, chinese-traditional, french, italian, czech, portuguese)
- [`--accept-seed-language`](#mr-export-accept-seed-language) — Consent to use seed n in a language other than English
- [`--passphrase-file`](#mr-export-passphrase-file) — A seed's BIP-39 passphrase, read from a file: give `<n>=<path>` (`<n>` its input position) or `<letter>=<path>` (a letter one given seed has); one line end at the file's end is dropped
- [`--height`](#mr-export-height) — The tip's block height (with --time; `blocks` in your node's `bitcoin-cli getblockchaininfo`): the default scan, epochs 0 … e_hi
- [`--time`](#mr-export-time) — The tip's median time past, unix seconds (with --height; `mediantime` in your node's `bitcoin-cli getblockchaininfo`)
- [`--horizon`](#mr-export-horizon) — The horizon in years (default: the card's horizon field, else 10)
- [`--epochs`](#mr-export-epochs) — Scan epochs a … b (inclusive) instead of the default range
- [`--exhaustive`](#mr-export-exhaustive) — Scan every valid epoch
- [`--next`](#mr-export-next) — Emit window k of the run (k ≥ 1, or 0 with a target; at most 2,147,482), optionally narrowed to targets, repeated with one k: `[<digest prefix>:]<e>/<s>`, or a bundle entry (`held:84:0`, `C:84:0`, `A/24/0:86:0`)
- [`--history`](#mr-export-history) — Check history, spent or not: the gap-20 address-index output and the Core rescan, instead of the quick scan
- [`--child`](#mr-export-child) — Declare given seed n to be the child `<letter>/<len>/<i>` a bundle entry names (e.g
- [`--try-seatings`](#mr-export-try-seatings) — Export every seating of the undecided seats, up to K!
- [`--heir-file`](#mr-export-heir-file) — Also write window 0's calls, headed by the set id, card digest, tip, horizon and epoch range, to this file: a pre-exported fallback whose scan calls need no `mr` and whose spend lines run `mr member` (it holds every descriptor, so every address)
- [`--no-child-discovery`](#mr-export-no-child-discovery) — Leave out the child discovery scan (account 0 of each given seed's BIP-85 children 0 … 15, both lengths, four purposes)
- [`--accept-unconfirmed-seeds`](#mr-export-accept-unconfirmed-seeds) — Use seeds nothing on the card confirms
- [`--seat-check`](#mr-export-seat-check) — A seat's seat check as its holder compared it, as the kit notes give it: the card's set id (or its 8-hex-digit prefix) and a colon (optional on a run of one card), then `@i=sc:` and the 32 hex digits; ties a seat nothing on the card ties, and refuses a different key
- [`--network`](#mr-export-network) — Network: main (default; `mainnet` is accepted too), signet, testnet or regtest

## `--card` {#mr-export-card}

Text field, repeating. Another card of the bundle or of this set's chain, scanned with the same keys or seeds (a chunked card's strings in one value, separated by spaces); repeat for each card.

## `--keys` {#mr-export-keys}

Text field, repeating. Keys: mk1 plates (in groups or not, as `mk encode` prints them; a chunked plate's strings in one value, separated by spaces, or as values one after another) or `[fingerprint/path]xpub` records, each optionally `@i=`-bound.

## `--keys-file` {#mr-export-keys-file}

Path field with a **Browse…** button (an open-file dialog). A file of keys: one key per line (a plate or a record, with its `@i=` binding where it has one), a chunked plate's strings as consecutive lines.

## `--seeds-file` {#mr-export-seeds-file}

Path field with a **Browse…** button (an open-file dialog). Repeatable. A file of seeds only you can read (mode 600): one seed per line (its words, or its ms1 plate), as typed at the `--seeds -` prompt; repeat for each file, in seed order.

## `--seed-language` {#mr-export-seed-language}

Repeating row: a seed position (a number) and a language from a dropdown (english, japanese, korean, spanish, chinese-simplified, chinese-traditional, french, italian, czech, portuguese), sent as `N=LANG`. The wordlist of seed n: `<n>=<lang>` (english, japanese, korean, spanish, chinese-simplified, chinese-traditional, french, italian, czech, portuguese).

## `--accept-seed-language` {#mr-export-accept-seed-language}

Repeating row: a seed position (a number), sent as `N`. Consent to use seed n in a language other than English.

## `--passphrase-file` {#mr-export-passphrase-file}

Repeating row: a seed position (a number) and a file, chosen with **Browse…** (an open-file dialog), sent as `N=PATH`. The GUI passes the path and never opens the file; `mr` reads and checks it. The paths are remembered between runs like any path field; the file contents never are. A seed's BIP-39 passphrase, read from a file: give `<n>=<path>` (`<n>` its input position) or `<letter>=<path>` (a letter one given seed has); one line end at the file's end is dropped.

## `--height` {#mr-export-height}

Number field. A whole number, at least 0 and at most 4294967295. The tip's block height (with --time; `blocks` in your node's `bitcoin-cli getblockchaininfo`): the default scan, epochs 0 … e_hi.

## `--time` {#mr-export-time}

Number field. A whole number, at least 0 and at most 4294967295. The tip's median time past, unix seconds (with --height; `mediantime` in your node's `bitcoin-cli getblockchaininfo`).

## `--horizon` {#mr-export-horizon}

Number field. A whole number, at least 0 and at most 4294967295. The horizon in years (default: the card's horizon field, else 10).

## `--epochs` {#mr-export-epochs}

Text field. Scan epochs a … b (inclusive) instead of the default range.

## `--exhaustive` {#mr-export-exhaustive}

Checkbox. Scan every valid epoch.

## `--next` {#mr-export-next}

Text field. Emit window k of the run (k ≥ 1, or 0 with a target; at most 2,147,482), optionally narrowed to targets, repeated with one k: `[<digest prefix>:]<e>/<s>`, or a bundle entry (`held:84:0`, `C:84:0`, `A/24/0:86:0`). SAME_ARGUMENTS, in a command `export` prints, is this run's arguments less its --next, --heir-file and --history values.

## `--history` {#mr-export-history}

Checkbox. Check history, spent or not: the gap-20 address-index output and the Core rescan, instead of the quick scan.

## `--child` {#mr-export-child}

Text field. Declare given seed n to be the child `<letter>/<len>/<i>` a bundle entry names (e.g. `2=A/24/0`), as a `hot` kit's child plate reads --try-seatings [`<K>`] Export every seating of the undecided seats, up to K! of them (default K = 4, i.e. 24).

## `--try-seatings` {#mr-export-try-seatings}

Number field. A whole number, at least 0 and at most 4294967295. Export every seating of the undecided seats, up to K! of them (default K = 4, i.e. 24).

## `--heir-file` {#mr-export-heir-file}

Path field with a **Browse…** button (a save-file dialog). Also write window 0's calls, headed by the set id, card digest, tip, horizon and epoch range, to this file: a pre-exported fallback whose scan calls need no `mr` and whose spend lines run `mr member` (it holds every descriptor, so every address).

## `--no-child-discovery` {#mr-export-no-child-discovery}

Checkbox. Leave out the child discovery scan (account 0 of each given seed's BIP-85 children 0 … 15, both lengths, four purposes).

## `--accept-unconfirmed-seeds` {#mr-export-accept-unconfirmed-seeds}

Checkbox. Use seeds nothing on the card confirms.

## `--seat-check` {#mr-export-seat-check}

Text field, repeating. A seat's seat check as its holder compared it, as the kit notes give it: the card's set id (or its 8-hex-digit prefix) and a colon (optional on a run of one card), then `@i=sc:` and the 32 hex digits; ties a seat nothing on the card ties, and refuses a different key. Repeatable.

## `--network` {#mr-export-network}

Dropdown: `main`, `signet`, `testnet`, `regtest`. Network: main (default; `mainnet` is accepted too), signet, testnet or regtest. The CLI's default is `main`; the GUI field starts empty until you [choose the network](#tab-mr).

### Outline {#mr-export-network-outline}

- [`main`]{#mr-export-network-main} — Bitcoin mainnet, where coins have real value.
- [`signet`]{#mr-export-network-signet} — The signed Bitcoin test network.
- [`testnet`]{#mr-export-network-testnet} — The public Bitcoin test network.
- [`regtest`]{#mr-export-network-regtest} — A local test chain.

## Positional `mr1`

The card's mr1 strings (one, or each chunk of a chunked card). Required. Repeating: one string per row.
