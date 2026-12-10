# `mt decode` {#mt-decode}

Read `mt1` strings back and emit the broadcastable transaction hex on stdout. The CLI asks a local node by itself when `bitcoin-cli` answers, with no timeout, so the form says the window waits while this runs.

In the subcommand selector the form is titled **Decode (mt1 -> transaction)**.

> **GUI form:** see [GUI Forms › mt › decode](#gui-form-mt-decode).

## Outline {#mt-decode-outline}

- [`--allow-argv-secret`](#mt-decode-allow-argv-secret) — Accepted for compatibility; it changes nothing
- [`--bitcoin-cli`](#mt-decode-bitcoin-cli) — Path to `bitcoin-cli`, for a binary not on `PATH`
- [`--in`](#mt-decode-in) — Read the strings from a file
- [`--json`](#mt-decode-json) — Machine-readable report
- [`--offline`](#mt-decode-offline) — Never ask a node: no `bitcoin-cli` is run, not even one on `PATH` (`decode` and `inspect`; `verify` never asks a node and refuses it, 64)
- [`--quiet`](#mt-decode-quiet) — Suppress the report
- [`--transaction`](#mt-decode-transaction) — Compare against a transaction, by FULL txid

## `--allow-argv-secret` {#mt-decode-allow-argv-secret}

Checkbox. Accepted for compatibility; it changes nothing. A transaction, PSBT or mt1 string given as an argument is used as given, with a warning (§8.2f). **Not shown in the form.** The form never shows this flag. It would put a secret on the command line, which the GUI never does: the input goes on the child's stdin instead.

## `--bitcoin-cli` {#mt-decode-bitcoin-cli}

Path field with a **Browse…** button (an open-file dialog). Path to `bitcoin-cli`, for a binary not on `PATH`. Leave it empty for the CLI's default (`bitcoin-cli`: used if it answers, a warning if not). Naming it, even as `bitcoin-cli`, makes the node required: a path that is missing, fails or does not answer adds 32 to the exit status. To run offline use --offline. Naming it disables `--offline` (the CLI refuses both). This field is a named exception to "the form's default equals the CLI's": it starts empty, and any text, even `bitcoin-cli`, is sent, because naming the flag makes the node required while leaving it out only warns. The window waits while a node is asked.

## `--in` {#mt-decode-in}

Path field with a **Browse…** button (an open-file dialog). Read the strings from a file. Defaults to stdin.

## `--json` {#mt-decode-json}

Checkbox. Machine-readable report.

## `--offline` {#mt-decode-offline}

Checkbox. Never ask a node: no `bitcoin-cli` is run, not even one on `PATH` (`decode` and `inspect`; `verify` never asks a node and refuses it, 64). Ticking it disables `--bitcoin-cli` (the CLI refuses both).

## `--quiet` {#mt-decode-quiet}

Checkbox. Suppress the report. Warnings and refusals are never suppressed.

## `--transaction` {#mt-decode-transaction}

Path field with a **Browse…** button (an open-file dialog). Compare against a transaction, by FULL txid. Takes a **PATH**. **Not shown in the form.** The form does not show this flag: `mt decode` refuses it (exit 64). It belongs to `mt verify`.

## The stdin field

This verb reads its main input on stdin, and that input is secret or bearer text, so the form has one multi-line field that shows what you type (a row marked `[ stdin field ]` in the render) instead of a flag row. What you type or paste there is sent on the child's standard input and never on the command line, and it is never saved. One trailing line end is dropped; a second one is refused. While the field holds text, `--in` is greyed out, because the CLI would read the `--in` file and ignore what you typed. Off Linux the field is disabled and says to give the file in `--in`. As for any secret field, the run-confirm question appears before **Run**. See [Secret handling](#secret-channels).

## Output masking

The output pane masks this verb's stdout and shows a **Reveal** box; the text is bearer material. Nothing in the pane is saved, and **Copy** asks before it writes bearer text to the clipboard.
