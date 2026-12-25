# `mr procedure` {#mr-procedure}

Print one procedure page by its name, or the list of pages when no name is given.

In the subcommand selector the form is titled **Procedure (a named procedure, step by step)**.

> **GUI form:** see [GUI Forms › mr › procedure](#gui-form-mr-procedure).

## `--network` {#mr-procedure-network}

Dropdown: `main`, `signet`, `testnet`, `regtest`. Network: main (default; `mainnet` is accepted too), signet, testnet or regtest. The CLI's default is `main`; the GUI field starts empty, and **Run** does not wait for it here.

### Outline {#mr-procedure-network-outline}

- [`main`]{#mr-procedure-network-main} — Bitcoin mainnet, where coins have real value.
- [`signet`]{#mr-procedure-network-signet} — The signed Bitcoin test network.
- [`testnet`]{#mr-procedure-network-testnet} — The public Bitcoin test network.
- [`regtest`]{#mr-procedure-network-regtest} — A local test chain.

## Positional `name`

The name of the procedure. Optional.
