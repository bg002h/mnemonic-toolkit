# `mr units` {#mr-units}

List the units of a template or card. Given an md1 card, it lists the card's units in the order `upgrade --slots` takes.

In the subcommand selector the form is titled **Units (what a template or card holds)**.

> **GUI form:** see [GUI Forms › mr › units](#gui-form-mr-units).

## Outline {#mr-units-outline}

- [`--scheme`](#mr-units-scheme) — A named wallet scheme instead of a template (as in `create`): owner-heir, 2of3-heir, 3of5-2heirs, or any of them with `-tr`
- [`--shape`](#mr-units-shape) — The shape k of a card with two or more shapes (0 … K − 1; default 0)
- [`--network`](#mr-units-network) — Network: main (default; `mainnet` is accepted too), signet, testnet or regtest

## `--scheme` {#mr-units-scheme}

Text field. A named wallet scheme instead of a template (as in `create`): owner-heir, 2of3-heir, 3of5-2heirs, or any of them with `-tr`.

## `--shape` {#mr-units-shape}

Number field. A whole number, at least 0 and at most 4294967295. The shape k of a card with two or more shapes (0 … K − 1; default 0).

## `--network` {#mr-units-network}

Dropdown: `main`, `signet`, `testnet`, `regtest`. Network: main (default; `mainnet` is accepted too), signet, testnet or regtest. The CLI's default is `main`; the GUI field starts empty, and **Run** does not wait for it here.

### Outline {#mr-units-network-outline}

- [`main`]{#mr-units-network-main} — Bitcoin mainnet, where coins have real value.
- [`signet`]{#mr-units-network-signet} — The signed Bitcoin test network.
- [`testnet`]{#mr-units-network-testnet} — The public Bitcoin test network.
- [`regtest`]{#mr-units-network-regtest} — A local test chain.

## Positional `template|mr1`

A template name, or the mr1 strings of a card. Optional. Repeating: one string per row.
