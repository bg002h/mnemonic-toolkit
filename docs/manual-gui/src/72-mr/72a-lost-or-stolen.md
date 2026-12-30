# `mr lost-or-stolen` {#mr-lost-or-stolen}

Say what to do when a plate, signer, card or root plate is lost, stolen or destroyed, from the cards alone.

In the subcommand selector the form is titled **Lost or stolen (what to do)**.

> **GUI form:** see [GUI Forms › mr › lost-or-stolen](#gui-form-mr-lost-or-stolen).

## Outline {#mr-lost-or-stolen-outline}

- [`--card`](#mr-lost-or-stolen-card) — Another card of this set's chain, one card per value (a chunked card's strings in one value, separated by spaces); repeat for each card
- [`--destroyed`](#mr-lost-or-stolen-destroyed) — An item you know was destroyed (one ITEM per flag; repeat the flag for each)
- [`--root-letters`](#mr-lost-or-stolen-root-letters) — The letters this set's roots made: the `--root-letters` values of the line "later cards …" in the kit notes of this set's newest card, as printed (one value `<n>:<letters>` per root, or the bare list when the set has one root; letters B to P, comma-separated); needed when `root` is named
- [`--grown`](#mr-lost-or-stolen-grown) — The seeds of this set grown from another seat's seed, as the line "later cards …" in the kit notes of this set's newest card prints them: `none`
- [`--sibling`](#mr-lost-or-stolen-sibling) — A card of another set of yours on these origin paths (one card per value, as `--card`; repeat for each): the successor command's new letters are then fresh of it too, as `create --sibling` requires
- [`--held`](#mr-lost-or-stolen-held) — The seats whose seeds you hold now, as a plate or on a signer of yours (`@<i>`,`@<j>`, seats of the positional card), or none
- [`--height`](#mr-lost-or-stolen-height) — The tip's block height (`blocks` in your node's `bitcoin-cli getblockchaininfo`); no tip check runs
- [`--time`](#mr-lost-or-stolen-time) — The tip's median time past, unix seconds (`mediantime` in your node's `bitcoin-cli getblockchaininfo`)
- [`--network`](#mr-lost-or-stolen-network) — Network: main (default; `mainnet` is accepted too), signet, testnet or regtest

## `--card` {#mr-lost-or-stolen-card}

Text field, repeating. Another card of this set's chain, one card per value (a chunked card's strings in one value, separated by spaces); repeat for each card.

## `--destroyed` {#mr-lost-or-stolen-destroyed}

Text field, repeating. An item you know was destroyed (one ITEM per flag; repeat the flag for each). Name an item lost, stolen, compromised or of unknown fate plain, without this flag.

## `--root-letters` {#mr-lost-or-stolen-root-letters}

Text field. The letters this set's roots made: the `--root-letters` values of the line "later cards …" in the kit notes of this set's newest card, as printed (one value `<n>:<letters>` per root, or the bare list when the set has one root; letters B to P, comma-separated); needed when `root` is named.

## `--grown` {#mr-lost-or-stolen-grown}

Text field. The seeds of this set grown from another seat's seed, as the line "later cards …" in the kit notes of this set's newest card prints them: `none`.

## `--sibling` {#mr-lost-or-stolen-sibling}

Text field, repeating. A card of another set of yours on these origin paths (one card per value, as `--card`; repeat for each): the successor command's new letters are then fresh of it too, as `create --sibling` requires. It is not a card of this chain and is not analysed.

## `--held` {#mr-lost-or-stolen-held}

Text field, repeating. The seats whose seeds you hold now, as a plate or on a signer of yours (`@<i>`,`@<j>`, seats of the positional card; the hot seat: its device, its own ms1 plate, or its parent seed), or none. A root's plate that you still have, with its passphrase if it has one, counts as a plate of every seed that root made. Reads every value up to the next flag, and may be repeated.

## `--height` {#mr-lost-or-stolen-height}

Number field. A whole number, at least 0 and at most 4294967295. The tip's block height (`blocks` in your node's `bitcoin-cli getblockchaininfo`); no tip check runs. The form marks it `(required)`.

## `--time` {#mr-lost-or-stolen-time}

Number field. A whole number, at least 0 and at most 4294967295. The tip's median time past, unix seconds (`mediantime` in your node's `bitcoin-cli getblockchaininfo`). The form marks it `(required)`.

## `--network` {#mr-lost-or-stolen-network}

Dropdown: `main`, `signet`, `testnet`, `regtest`. Network: main (default; `mainnet` is accepted too), signet, testnet or regtest. The CLI's default is `main`; the GUI field starts empty until you [choose the network](#tab-mr).

### Outline {#mr-lost-or-stolen-network-outline}

- [`main`]{#mr-lost-or-stolen-network-main} — Bitcoin mainnet, where coins have real value.
- [`signet`]{#mr-lost-or-stolen-network-signet} — The signed Bitcoin test network.
- [`testnet`]{#mr-lost-or-stolen-network-testnet} — The public Bitcoin test network.
- [`regtest`]{#mr-lost-or-stolen-network-regtest} — A local test chain.

## Positional `mr1 strings and ITEMs`

The card's mr1 strings, then the ITEMs that are lost or stolen. Optional. Repeating: one string per row.
