# `mt` — per-tab reference {#tab-mt}

The `mt` tab covers the `mt` CLI (`mt-cli`) of mnemonic-transaction: it turns a signed Bitcoin transaction into `mt1` strings to engrave by hand (or a `tx:` record for QR plates) and reads them back. The tab's pinned upstream version is `mt-cli v0.7.0` (`mt 0.7.0`). The constellation installer installs `mt`.

## Subcommand index

The tab shows four subcommands:

- [`mt encode`](#mt-encode) — Turn a signed transaction into engravable form. By default the result is `mt1` strings, to engrave by hand or to pipe into `me sysw pack` as bare records for text plates; with `--qr` it is a `tx:` record for QR plates instead. The CLI asks a local node by itself when `bitcoin-cli` answers, with no timeout, so the form says the window waits while this runs.
- [`mt decode`](#mt-decode) — Read `mt1` strings back and emit the broadcastable transaction hex on stdout. The CLI asks a local node by itself when `bitcoin-cli` answers, with no timeout, so the form says the window waits while this runs.
- [`mt verify`](#mt-verify) — Check a set of `mt1` strings structurally. It asks a local node by itself whether the signatures are right, if one is reachable.
- [`mt inspect`](#mt-inspect) — Report what is in a set of `mt1` strings. It queries a local node automatically if one is reachable, with no timeout, so the form says the window waits while this runs.

## Form shape

The four subcommands follow the form scaffolding described in [chapter 31](#first-launch-walkthrough): a subcommand selector with a `?` help-icon, per-flag widgets, an action bar with **Copy command** and **Run**, and an always-on `Preview:` line. None of them accepts slot input, and none has a positional.

## The stdin field {#mt-stdin-field}

A signed transaction, and the `mt1` strings made from it, are bearer material, so every `mt` verb reads its main input on stdin. Each form has one multi-line field that shows what you type for it (a row marked `[ stdin field ]` in the render): what you type or paste is sent on the child's standard input and never on the command line, and is never saved. One trailing line end is dropped; a second one is refused. While the field holds text, `--in` is greyed out, because the CLI would read the `--in` file and ignore what you typed. Off Linux the field is disabled and says to give the file in `--in`.

## Output masking {#mt-output-masking}

The output pane masks the stdout of `mt encode` and `mt decode`, which is bearer text (`mt1` strings, and broadcastable hex), and shows a **Reveal** box. Nothing in the pane is saved, and **Copy** asks before it writes bearer text to the clipboard.

## Asking a node {#mt-node}

`mt encode`, `mt decode`, `mt inspect` and `mt verify` ask a local node by themselves when `bitcoin-cli` answers, with no timeout, so the form says the window waits while this runs. A desktop-launched GUI's short `PATH` may not find `bitcoin-cli`, and `mt encode` then makes no strings (exit 8) unless `--offline` is ticked, while `mt decode`, `mt inspect` and `mt verify` go on without one; the `--bitcoin-cli` path field names the binary. Naming `--bitcoin-cli` makes the node required (a failure adds 32 to the exit status), and `--offline` conflicts with it. `--transaction` is on `mt verify` only: `mt decode` and `mt inspect` refuse it.

`--bitcoin-cli` is the one named exception to the rule that a form's default equals the CLI's: the CLI's own default is `bitcoin-cli`, but the form starts with the field empty and sends any text you type, even `bitcoin-cli`, because naming the flag is what makes the node required.

## Identity probe

Before the tab is enabled the GUI checks that the `mt` on your `PATH` is mnemonic-transaction's: its `--version` must start with `mt` and its `gui-schema` must name the CLI `mt`. A different program called `mt` (the tape tool, for example) disables the tab, and the tooltip names the path it found. The GUI refuses a secret-bearing run when `mt` is older than 0.7.0.
