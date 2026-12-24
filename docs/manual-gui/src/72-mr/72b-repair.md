# `mr repair` {#mr-repair}

Correct up to 4 substituted characters per `mr1` string.

In the subcommand selector the form is titled **Repair (correct a mistyped mr1 string)**.

> **GUI form:** see [GUI Forms › mr › repair](#gui-form-mr-repair).

## `--network` {#mr-repair-network}

Dropdown: `main`, `signet`, `testnet`, `regtest`. Network: main (default; `mainnet` is accepted too), signet, testnet or regtest. The CLI's default is `main`; the GUI field starts empty until you [choose the network](#tab-mr).

## Positional `mr1 strings`

The mr1 strings to correct. Required. Repeating: one string per row.

## Exit status

`mr repair` exits 16 when it corrected something; the output pane then shows an amber **Corrected** badge, never green.
