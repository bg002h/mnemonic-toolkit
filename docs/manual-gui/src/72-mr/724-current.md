# `mr current` {#mr-current}

Find the nearest epoch whose locks are at least a lead away. The form asks for the tip's block height and median time past, and the lead.

In the subcommand selector the form is titled **Current (the current window and lead)**.

> **GUI form:** see [GUI Forms › mr › current](#gui-form-mr-current).

## Outline {#mr-current-outline}

- [`--shape`](#mr-current-shape) — The shape k of a card with two or more shapes (0 … K − 1; default 0)
- [`--height`](#mr-current-height) — The tip's block height (`blocks` in your node's `bitcoin-cli getblockchaininfo`)
- [`--time`](#mr-current-time) — The tip's median time past, unix seconds (any u32) (`mediantime` in your node's `bitcoin-cli getblockchaininfo`)
- [`--accept-tip`](#mr-current-accept-tip) — Accept a tip whose height and time disagree with this release's anchor by more than 180 days
- [`--lead`](#mr-current-lead) — The lead: how far every absolute lock must be from the tip (2y, 26w, 30d, 36h; a bare number is days; a block counts 9 minutes)
- [`--slot`](#mr-current-slot) — The slot S (default 0; without it, each own-wallet row is answered too)
- [`--min-lead`](#mr-current-min-lead) — The minimum lead: never offers a lead below it (default 30 days)
- [`--beyond-horizon`](#mr-current-beyond-horizon) — Answer an epoch beyond the heir's default scan
- [`--card`](#mr-current-card) — Another card of this set's chain, one card per value (a chunked card's strings in one value, separated by spaces); repeat for each card
- [`--network`](#mr-current-network) — Network: main (default; `mainnet` is accepted too), signet, testnet or regtest

## `--shape` {#mr-current-shape}

Number field. A whole number, at least 0 and at most 4294967295. The shape k of a card with two or more shapes (0 … K − 1; default 0).

## `--height` {#mr-current-height}

Number field. A whole number, at least 0 and at most 4294967295. The tip's block height (`blocks` in your node's `bitcoin-cli getblockchaininfo`). The form marks it `(required)`.

## `--time` {#mr-current-time}

Number field. A whole number, at least 0 and at most 4294967295. The tip's median time past, unix seconds (any u32) (`mediantime` in your node's `bitcoin-cli getblockchaininfo`). The form marks it `(required)`.

## `--accept-tip` {#mr-current-accept-tip}

Checkbox. Accept a tip whose height and time disagree with this release's anchor by more than 180 days.

## `--lead` {#mr-current-lead}

Text field. The lead: how far every absolute lock must be from the tip (2y, 26w, 30d, 36h; a bare number is days; a block counts 9 minutes). The form marks it `(required)`.

## `--slot` {#mr-current-slot}

Number field. A whole number, at least 0 and at most 4294967295. The slot S (default 0; without it, each own-wallet row is answered too).

## `--min-lead` {#mr-current-min-lead}

Text field. The minimum lead: never offers a lead below it (default 30 days). The CLI's default is `30`.

## `--beyond-horizon` {#mr-current-beyond-horizon}

Checkbox. Answer an epoch beyond the heir's default scan.

## `--card` {#mr-current-card}

Text field, repeating. Another card of this set's chain, one card per value (a chunked card's strings in one value, separated by spaces); repeat for each card.

## `--network` {#mr-current-network}

Dropdown: `main`, `signet`, `testnet`, `regtest`. Network: main (default; `mainnet` is accepted too), signet, testnet or regtest. The CLI's default is `main`; the GUI field starts empty until you [choose the network](#tab-mr).

### Outline {#mr-current-network-outline}

- [`main`]{#mr-current-network-main} — Bitcoin mainnet, where coins have real value.
- [`signet`]{#mr-current-network-signet} — The signed Bitcoin test network.
- [`testnet`]{#mr-current-network-testnet} — The public Bitcoin test network.
- [`regtest`]{#mr-current-network-regtest} — A local test chain.

## Positional `mr1`

The card's mr1 strings (one, or each chunk of a chunked card). Required. Repeating: one string per row.
