# `mt inspect` {#mt-inspect}

Report what is in a set of `mt1` strings. It queries a local node automatically if one is reachable, with no timeout, so the form says the window waits while this runs.

In the subcommand selector the form is titled **Inspect (mt1 report)**.

> **GUI form:** see [GUI Forms › mt › inspect](#gui-form-mt-inspect).

## Outline {#mt-inspect-outline}

- [`--allow-argv-secret`](#mt-inspect-allow-argv-secret) — Accepted for compatibility; it changes nothing
- [`--bitcoin-cli`](#mt-inspect-bitcoin-cli) — Path to `bitcoin-cli`, for a binary not on `PATH` (`decode` and `inspect`; `verify` never asks a node and refuses it, 64)
- [`--in`](#mt-inspect-in) — Read the strings from a file
- [`--json`](#mt-inspect-json) — Machine-readable report
- [`--offline`](#mt-inspect-offline) — Never ask a node: no `bitcoin-cli` is run, not even one on `PATH` (`decode` and `inspect`; `verify` never asks a node and refuses it, 64)
- [`--quiet`](#mt-inspect-quiet) — Suppress the report
- [`--transaction`](#mt-inspect-transaction) — Compare against a transaction, by FULL txid

## `--allow-argv-secret` {#mt-inspect-allow-argv-secret}

Checkbox. Accepted for compatibility; it changes nothing. A transaction, PSBT or mt1 string given as an argument is used as given, with a warning (§8.2f). **Not shown in the form.** The form never shows this flag. It would put a secret on the command line, which the GUI never does: the input goes on the child's stdin instead.

## `--bitcoin-cli` {#mt-inspect-bitcoin-cli}

Path field with a **Browse…** button (an open-file dialog). Path to `bitcoin-cli`, for a binary not on `PATH` (`decode` and `inspect`; `verify` never asks a node and refuses it, 64). Naming it disables `--offline` (the CLI refuses both). This field is a named exception to "the form's default equals the CLI's": it starts empty, and any text, even `bitcoin-cli`, is sent, because naming the flag makes the node required while leaving it out only warns. The window waits while a node is asked.

## `--in` {#mt-inspect-in}

Path field with a **Browse…** button (an open-file dialog). Read the strings from a file. Defaults to stdin.

## `--json` {#mt-inspect-json}

Checkbox. Machine-readable report.

## `--offline` {#mt-inspect-offline}

Checkbox. Never ask a node: no `bitcoin-cli` is run, not even one on `PATH` (`decode` and `inspect`; `verify` never asks a node and refuses it, 64). Ticking it disables `--bitcoin-cli` (the CLI refuses both).

## `--quiet` {#mt-inspect-quiet}

Checkbox. Suppress the report. Warnings and refusals are never suppressed.

## `--transaction` {#mt-inspect-transaction}

Path field with a **Browse…** button (an open-file dialog). Compare against a transaction, by FULL txid. Takes a **PATH**. **Not shown in the form.** The form does not show this flag: `mt inspect` refuses it (exit 64). It belongs to `mt verify`.

## The stdin field

This verb reads its main input on stdin, and that input is secret or bearer text, so the form has one multi-line field that shows what you type (a row marked `[ stdin field ]` in the render) instead of a flag row. What you type or paste there is sent on the child's standard input and never on the command line, and it is never saved. One trailing line end is dropped; a second one is refused. While the field holds text, `--in` is greyed out, because the CLI would read the `--in` file and ignore what you typed. Off Linux the field is disabled and says to give the file in `--in`. As for any secret field, the run-confirm question appears before **Run**. See [Secret handling](#secret-channels).
