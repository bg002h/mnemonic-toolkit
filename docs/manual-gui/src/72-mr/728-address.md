# `mr address` {#mr-address}

Derive one address of a member, for checking.

In the subcommand selector the form is titled **Address (a receive or change address)**.

> **GUI form:** see [GUI Forms › mr › address](#gui-form-mr-address).

## Outline {#mr-address-outline}

- [`--epoch`](#mr-address-epoch) — The epoch E
- [`--slot`](#mr-address-slot) — The slot S
- [`--shape`](#mr-address-shape) — The shape k of a card with two or more shapes (0 … K − 1; default 0)
- [`--index`](#mr-address-index) — The address index I (unhardened: 0 … 2,147,483,647)
- [`--keys`](#mr-address-keys) — Keys: mk1 plates (in groups or not, as `mk encode` prints them; a chunked plate's strings in one value, separated by spaces, or as values one after another) or `[fingerprint/path]xpub` records, each optionally `@i=`-bound
- [`--keys-file`](#mr-address-keys-file) — A file of keys: one key per line (a plate or a record, with its `@i=` binding where it has one), a chunked plate's strings as consecutive lines
- [`--seeds-file`](#mr-address-seeds-file) — A file of seeds only you can read (mode 600): one seed per line (its words, or its ms1 plate), as typed at the `--seeds -` prompt; repeat for each file, in seed order
- [`--seed-language`](#mr-address-seed-language) — The wordlist of seed n: `<n>=<lang>` (english, japanese, korean, spanish, chinese-simplified, chinese-traditional, french, italian, czech, portuguese)
- [`--accept-seed-language`](#mr-address-accept-seed-language) — Consent to use seed n in a language other than English
- [`--passphrase-file`](#mr-address-passphrase-file) — A seed's BIP-39 passphrase, read from a file: give `<n>=<path>` (`<n>` its input position) or `<letter>=<path>` (a letter one given seed has); one line end at the file's end is dropped
- [`--height`](#mr-address-height) — The tip's block height (`blocks` in your node's `bitcoin-cli getblockchaininfo`)
- [`--time`](#mr-address-time) — The tip's median time past, unix seconds (any u32) (`mediantime` in your node's `bitcoin-cli getblockchaininfo`)
- [`--accept-tip`](#mr-address-accept-tip) — Accept a tip whose height and time disagree with this release's anchor by more than 180 days
- [`--change`](#mr-address-change) — The change chain (/c+1/*) instead of the receive chain
- [`--open-slot`](#mr-address-open-slot) — Hand out an open member (some key spends sooner than the template allows)
- [`--accept-clamped`](#mr-address-accept-clamped) — Accept a lock clamped at its minimum by a shift, to-deadline or add-deadline (prints "spendable immediately by")
- [`--reorder-slot`](#mr-address-reorder-slot) — Accept a member whose paths open in another order than at slot 0
- [`--lockup-slot`](#mr-address-lockup-slot) — Hand out a lock-up slot (no path spends without a lock)
- [`--lockup-no-window`](#mr-address-lockup-no-window) — Accept a lock-up window shorter than --min-lead
- [`--accept-deadline`](#mr-address-accept-deadline) — Accept a deadline already past or closer than --min-lead
- [`--beyond-horizon`](#mr-address-beyond-horizon) — Hand out a member beyond the heir's default scan
- [`--min-lead`](#mr-address-min-lead) — The minimum lead, in days (default 30)
- [`--accept-tie-mismatch`](#mr-address-accept-tie-mismatch) — Go on with key plates that name another wallet than the one the keys make
- [`--accept-unconfirmed-seeds`](#mr-address-accept-unconfirmed-seeds) — Use seeds nothing on the card confirms
- [`--seat-check`](#mr-address-seat-check) — A seat's seat check as its holder compared it, as the kit notes give it: the card's set id (or its 8-hex-digit prefix) and a colon (optional on a run of one card), then `@i=sc:` and the 32 hex digits; ties a seat nothing on the card ties, and refuses a different key
- [`--min-deposit`](#mr-address-min-deposit) — The minimum sensible deposit to print, in sat (replaces the reference figure)
- [`--compromised`](#mr-address-compromised) — Declare this card's hot device lost or stolen (§7a): refuses at every row
- [`--card`](#mr-address-card) — Another card of this set's chain, one card per value (a chunked card's strings in one value, separated by spaces); repeat for each card
- [`--kits-updated`](#mr-address-kits-updated) — The card's digest (16 hex digits), given only once every holder has told you that `mr verify --digest` passed at their kit: an address of an addendum or a successor needs it
- [`--network`](#mr-address-network) — Network: main (default; `mainnet` is accepted too), signet, testnet or regtest

## `--epoch` {#mr-address-epoch}

Number field. A whole number, at least 0 and at most 4294967295. The epoch E. The form marks it `(required)`.

## `--slot` {#mr-address-slot}

Number field. A whole number, at least 0 and at most 4294967295. The slot S. The form marks it `(required)`.

## `--shape` {#mr-address-shape}

Number field. A whole number, at least 0 and at most 4294967295. The shape k of a card with two or more shapes (0 … K − 1; default 0).

## `--index` {#mr-address-index}

Number field. A whole number, at least 0 and at most 4294967295. The address index I (unhardened: 0 … 2,147,483,647). The form marks it `(required)`.

## `--keys` {#mr-address-keys}

Text field, repeating. Keys: mk1 plates (in groups or not, as `mk encode` prints them; a chunked plate's strings in one value, separated by spaces, or as values one after another) or `[fingerprint/path]xpub` records, each optionally `@i=`-bound.

## `--keys-file` {#mr-address-keys-file}

Path field with a **Browse…** button (an open-file dialog). A file of keys: one key per line (a plate or a record, with its `@i=` binding where it has one), a chunked plate's strings as consecutive lines.

## `--seeds-file` {#mr-address-seeds-file}

Path field with a **Browse…** button (an open-file dialog). Repeatable. A file of seeds only you can read (mode 600): one seed per line (its words, or its ms1 plate), as typed at the `--seeds -` prompt; repeat for each file, in seed order.

## `--seed-language` {#mr-address-seed-language}

Repeating row: a seed position (a number) and a language from a dropdown (english, japanese, korean, spanish, chinese-simplified, chinese-traditional, french, italian, czech, portuguese), sent as `N=LANG`. The wordlist of seed n: `<n>=<lang>` (english, japanese, korean, spanish, chinese-simplified, chinese-traditional, french, italian, czech, portuguese).

## `--accept-seed-language` {#mr-address-accept-seed-language}

Repeating row: a seed position (a number), sent as `N`. Consent to use seed n in a language other than English.

## `--passphrase-file` {#mr-address-passphrase-file}

Repeating row: a seed position (a number) and a file, chosen with **Browse…** (an open-file dialog), sent as `N=PATH`. The GUI passes the path and never opens the file; `mr` reads and checks it. The paths are remembered between runs like any path field; the file contents never are. A seed's BIP-39 passphrase, read from a file: give `<n>=<path>` (`<n>` its input position) or `<letter>=<path>` (a letter one given seed has); one line end at the file's end is dropped.

## `--height` {#mr-address-height}

Number field. A whole number, at least 0 and at most 4294967295. The tip's block height (`blocks` in your node's `bitcoin-cli getblockchaininfo`). The form marks it `(required)`.

## `--time` {#mr-address-time}

Number field. A whole number, at least 0 and at most 4294967295. The tip's median time past, unix seconds (any u32) (`mediantime` in your node's `bitcoin-cli getblockchaininfo`). The form marks it `(required)`.

## `--accept-tip` {#mr-address-accept-tip}

Checkbox. Accept a tip whose height and time disagree with this release's anchor by more than 180 days.

## `--change` {#mr-address-change}

Checkbox. The change chain (/c+1/*) instead of the receive chain.

## `--open-slot` {#mr-address-open-slot}

Checkbox. Hand out an open member (some key spends sooner than the template allows).

## `--accept-clamped` {#mr-address-accept-clamped}

Checkbox. Accept a lock clamped at its minimum by a shift, to-deadline or add-deadline (prints "spendable immediately by").

## `--reorder-slot` {#mr-address-reorder-slot}

Checkbox. Accept a member whose paths open in another order than at slot 0.

## `--lockup-slot` {#mr-address-lockup-slot}

Checkbox. Hand out a lock-up slot (no path spends without a lock).

## `--lockup-no-window` {#mr-address-lockup-no-window}

Checkbox. Accept a lock-up window shorter than --min-lead.

## `--accept-deadline` {#mr-address-accept-deadline}

Checkbox. Accept a deadline already past or closer than --min-lead.

## `--beyond-horizon` {#mr-address-beyond-horizon}

Checkbox. Hand out a member beyond the heir's default scan.

## `--min-lead` {#mr-address-min-lead}

Number field. A whole number, at least 0 and at most 4294967295. The minimum lead, in days (default 30). The CLI's default is `30`.

## `--accept-tie-mismatch` {#mr-address-accept-tie-mismatch}

Checkbox. Go on with key plates that name another wallet than the one the keys make.

## `--accept-unconfirmed-seeds` {#mr-address-accept-unconfirmed-seeds}

Checkbox. Use seeds nothing on the card confirms.

## `--seat-check` {#mr-address-seat-check}

Text field, repeating. A seat's seat check as its holder compared it, as the kit notes give it: the card's set id (or its 8-hex-digit prefix) and a colon (optional on a run of one card), then `@i=sc:` and the 32 hex digits; ties a seat nothing on the card ties, and refuses a different key. Repeatable.

## `--min-deposit` {#mr-address-min-deposit}

Number field. A whole number, at least 0 and at most 2100000000000000. The minimum sensible deposit to print, in sat (replaces the reference figure).

## `--compromised` {#mr-address-compromised}

Checkbox. Declare this card's hot device lost or stolen (§7a): refuses at every row.

## `--card` {#mr-address-card}

Text field, repeating. Another card of this set's chain, one card per value (a chunked card's strings in one value, separated by spaces); repeat for each card.

## `--kits-updated` {#mr-address-kits-updated}

Text field. The card's digest (16 hex digits), given only once every holder has told you that `mr verify --digest` passed at their kit: an address of an addendum or a successor needs it.

## `--network` {#mr-address-network}

Dropdown: `main`, `signet`, `testnet`, `regtest`. Network: main (default; `mainnet` is accepted too), signet, testnet or regtest. The CLI's default is `main`; the GUI field starts empty until you [choose the network](#tab-mr).

### Outline {#mr-address-network-outline}

- [`main`]{#mr-address-network-main} — Bitcoin mainnet, where coins have real value.
- [`signet`]{#mr-address-network-signet} — The signed Bitcoin test network.
- [`testnet`]{#mr-address-network-testnet} — The public Bitcoin test network.
- [`regtest`]{#mr-address-network-regtest} — A local test chain.

## Positional `mr1`

The card's mr1 strings (one, or each chunk of a chunked card). Required. Repeating: one string per row.
