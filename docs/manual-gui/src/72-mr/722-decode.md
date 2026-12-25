# `mr decode` {#mr-decode}

Print everything an `mr1` card holds.

In the subcommand selector the form is titled **Decode (mr1 card -> contents)**.

> **GUI form:** see [GUI Forms › mr › decode](#gui-form-mr-decode).

## Outline {#mr-decode-outline}

- [`--card`](#mr-decode-card) — Another card of this set's chain, one card per value (a chunked card's strings in one value, separated by spaces); repeat for each card
- [`--network`](#mr-decode-network) — Network: main (default; `mainnet` is accepted too), signet, testnet or regtest

## `--card` {#mr-decode-card}

Text field, repeating. Another card of this set's chain, one card per value (a chunked card's strings in one value, separated by spaces); repeat for each card.

## `--network` {#mr-decode-network}

Dropdown: `main`, `signet`, `testnet`, `regtest`. Network: main (default; `mainnet` is accepted too), signet, testnet or regtest. The CLI's default is `main`; the GUI field starts empty until you [choose the network](#tab-mr).

### Outline {#mr-decode-network-outline}

- [`main`]{#mr-decode-network-main} — Bitcoin mainnet, where coins have real value.
- [`signet`]{#mr-decode-network-signet} — The signed Bitcoin test network.
- [`testnet`]{#mr-decode-network-testnet} — The public Bitcoin test network.
- [`regtest`]{#mr-decode-network-regtest} — A local test chain.

## Positional `mr1`

The card's mr1 strings (one, or each chunk of a chunked card). Required. Repeating: one string per row.
