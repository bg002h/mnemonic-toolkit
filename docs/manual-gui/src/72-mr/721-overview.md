# `mr` — per-tab reference {#tab-mr}

The `mr` tab covers the `mr` CLI (`mr-cli`) of mnemonic-refugium, and shows its public verbs: the ones that take cards, ids, keys and records, all of which are public. It is **step 1** of the tab; the tab's pinned upstream version is `mr-cli v0.1.0-alpha.4` (`mr 0.1.0-alpha.4`, per the GUI release's own `pinned-upstream.toml`). It reads the `mr1` cards of this release only; an older `mr1` card is refused (see [Older cards](#older-cards)).

## `mr` is not installed for you {#mr-availability}

mnemonic-refugium has no release archive, so the constellation installer does **not** install `mr`. Build it from its tag:

```sh
cargo install --locked --git https://github.com/bg002h/mnemonic-refugium --tag mr-cli-v0.1.0-alpha.7 mr-cli
```

The `mr` tab stays **disabled** until an `mr` that passes the GUI's identity probe is on your `PATH`. The probe asks the binary for `--version` (the first word must be `mr`) and then for `gui-schema` (which must name the CLI `mr`); a binary that fails either is rejected, and the tab's tooltip names the path it found. If `mr` is missing altogether, the tab is disabled and its tooltip prints an install line and notes that `mr` has no release archive yet.

## Subcommand index

The tab shows ten subcommands, in this order in the subcommand selector:

- [`mr decode`](#mr-decode) — Print everything an `mr1` card holds.
- [`mr units`](#mr-units) — List the units of a template or card. Given an md1 card, it lists the card's units in the order `upgrade --slots` takes.
- [`mr current`](#mr-current) — Find the nearest epoch whose locks are at least a lead away. The form asks for the tip's block height and median time past, and the lead.
- [`mr procedure`](#mr-procedure) — Print one procedure page by its name, or the list of pages when no name is given.
- [`mr verify`](#mr-verify) — Re-read an engraved card and check it against ids, keys or seeds. The form takes seeds and passphrases only from files you pick (`--seeds-file`, `--passphrase-file`); a run that types a seed is a command-line task.
- [`mr member`](#mr-member) — Print one member of the set as a descriptor, md1 card or policy.
- [`mr address`](#mr-address) — Derive one address of a member, for checking.
- [`mr export`](#mr-export) — Export watch-only descriptors for a wallet or an heir.
- [`mr lost-or-stolen`](#mr-lost-or-stolen) — Say what to do when a plate, signer, card or root plate is lost, stolen or destroyed, from the cards alone.
- [`mr repair`](#mr-repair) — Correct up to 4 substituted characters per `mr1` string.

The other `mr` verbs (for example `create`, `upgrade`, `root` and `child`) are not on the tab; run them from the command line.

## Form shape

All ten subcommands follow the form scaffolding described in [chapter 31](#first-launch-walkthrough): a subcommand selector with a per-subcommand `?` help-icon, per-flag widgets, an action bar with **Copy command** and **Run**, and an always-on `Preview:` line. None of them accepts slot input.

Every verb takes the card as its `mr1` positional (a repeating positional, one string per row; `mr procedure` takes a procedure name instead, and `mr units` a template name or the card), and every verb has a `--network` dropdown: `main`, `signet`, `testnet` or `regtest`.

**You choose the network.** The GUI does not assume mainnet: the field starts
empty and says *"Choose the network this Refugium is on."*, and **Run** is off
until you choose, except on `mr procedure` and `mr units`. One choice serves
every `mr` form; it is saved between runs and always stands in the command.

## No typed seeds {#mr-no-typed-seeds}

Where CLI help mentions `--seeds` and a seat letter, use `--seeds-file`
and the seed number in the GUI.

The step-1 forms take cards, ids, keys and records. A run that types a seed or a passphrase (`--seeds`, `--passphrase-stdin`, the refused `--passphrase`, and on `mr verify` the parentage form's `--hot-record`, `--hot-key`, `--hot-parent-fp` and `--hot-parent-passphrase`) is a command-line task: those flags are not on the forms. Seeds and passphrases that live in files you pick are supported:

- `--seeds-file` is a **Browse…** path row (an open-file dialog), repeating, one `--seeds-file PATH` per row, in row order.
- `--passphrase-file` is a repeating **seat row**: a seed position and a file, sent as `N=PATH`.
- `--seed-language` is a repeating seat row: a seed position and one of ten language names, sent as `N=LANG`.
- `--accept-seed-language` is a repeating seat row: a seed position, sent as `N`.

These rows are on `mr verify`, `member`, `address` and `export`. The GUI passes the path and never opens the file; `mr` reads and checks it. None of these rows is secret, so no run-confirm question appears, and the rows work on every operating system. A seed in a seeds file that is not English needs `--accept-seed-language N` (and a `0x00` ms1 plate of one also `--seed-language N=LANG`); without them `mr` refuses it with exit status 8 and names the flag. The paths in these rows are remembered between runs like any other path field; the file contents never are.

## Exit status

`mr` prints the shared exit-status legend, so the output pane's exit badge reads its status as a set of bits. `mr repair` exits 16 when it corrected something, shown as an amber **Corrected** badge, never green.

## Pinned versions

The GUI's floor for `mr` is `0.1.0-alpha.4`. The version check runs before a **Run** that carries a secret, and the `mr` forms never carry one, so an older `mr` is not refused here: check it with `mr --version`.
