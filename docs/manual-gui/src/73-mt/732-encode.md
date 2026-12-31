# `mt encode` {#mt-encode}

Turn a signed transaction into engravable form. By default the result is `mt1` strings, to engrave by hand or to pipe into `me sysw pack` as bare records for text plates; with `--qr` it is a `tx:` record for QR plates instead. The CLI asks a local node by itself when `bitcoin-cli` answers, with no timeout, so the form says the window waits while this runs.

In the subcommand selector the form is titled **Encode (signed transaction -> mt1)**.

> **GUI form:** see [GUI Forms › mt › encode](#gui-form-mt-encode).

## Outline {#mt-encode-outline}

- [`--allow-argv-secret`](#mt-encode-allow-argv-secret) — Accepted for compatibility; it changes nothing
- [`--allow-world-readable`](#mt-encode-allow-world-readable) — Proceed even though stdout is a world-readable file (§8.2h)
- [`--bitcoin-cli`](#mt-encode-bitcoin-cli) — Path to `bitcoin-cli`, for a binary not on `PATH`
- [`--elide-prefix`](#mt-encode-elide-prefix) — Emit the set's invariant 8 characters on the first string only
- [`--from`](#mt-encode-from) — Wallet id or fingerprint for the legend's `FROM` line
- [`--group-size`](#mt-encode-group-size) — Group the output every N characters, for hand engraving
- [`--in`](#mt-encode-in) — Read the transaction from a file
- [`--input-value`](#mt-encode-input-value) — An input's value, as `<index>:<amount>`
- [`--offline`](#mt-encode-offline) — Never ask a node: no `bitcoin-cli` is run, not even one on `PATH`
- [`--out`](#mt-encode-out) — Write the artifact to a FILE, **created owner-only (0600)**, instead of stdout
- [`--parent`](#mt-encode-parent) — The transaction that made a coin this payment spends: a file with its raw hex, signed or not
- [`--qr`](#mt-encode-qr) — Emit the `tx:` RECORD for `me sysw pack` — the SeedHammer II path — instead of `mt1` strings to engrave by hand
- [`--quiet`](#mt-encode-quiet) — Suppress the inspection report
- [`--separator`](#mt-encode-separator) — Separator to use with `--group-size`
- [`--to`](#mt-encode-to) — Wallet id or fingerprint for the legend's `TO` line
- [`--to-label`](#mt-encode-to-label) — Free-text destination label

## `--allow-argv-secret` {#mt-encode-allow-argv-secret}

Checkbox. Accepted for compatibility; it changes nothing. A transaction, PSBT or mt1 string given as an argument is used as given, with a warning (§8.2f). **Not shown in the form.** The form never shows this flag. It would put a secret on the command line, which the GUI never does: the input goes on the child's stdin instead.

## `--allow-world-readable` {#mt-encode-allow-world-readable}

Checkbox. Proceed even though stdout is a world-readable file (§8.2h).

## `--bitcoin-cli` {#mt-encode-bitcoin-cli}

Path field with a **Browse…** button (an open-file dialog). Path to `bitcoin-cli`, for a binary not on `PATH`. Leave it empty for the CLI's default (`bitcoin-cli`: used if it answers; if not, no strings are made and the exit status is 8). Naming it, even as `bitcoin-cli`, makes the node required: a path that is missing, fails or does not answer adds 32 to the exit status. To run offline use --offline. Naming it disables `--offline` (the CLI refuses both). This field is a named exception to "the form's default equals the CLI's": it starts empty, and any text, even `bitcoin-cli`, is sent, because naming the flag makes the node required and a failure then adds 32. The window waits while a node is asked.

## `--elide-prefix` {#mt-encode-elide-prefix}

Checkbox. Emit the set's invariant 8 characters on the first string only. Ticking it disables `--qr`.

## `--from` {#mt-encode-from}

Text field. Wallet id or fingerprint for the legend's `FROM` line.

## `--group-size` {#mt-encode-group-size}

Number field. A whole number, at least 0 and at most 4294967295. Group the output every N characters, for hand engraving. Setting it disables `--qr`.

## `--in` {#mt-encode-in}

Path field with a **Browse…** button (an open-file dialog). Read the transaction from a file. Defaults to stdin.

## `--input-value` {#mt-encode-input-value}

Text field, repeating. An input's value, as `<index>:<amount>`. Repeatable, one per input.

## `--offline` {#mt-encode-offline}

Checkbox. Never ask a node: no `bitcoin-cli` is run, not even one on `PATH`. Without it, the node is given the whole signed transaction to check the signatures; it does not broadcast it. Makes the strings though nobody checks the signatures. Ticking it disables `--bitcoin-cli` (the CLI refuses both).

The tick is never saved in this form. While the box is not ticked, a line at it says: "Not ticked: Run gives the whole signed transaction to your Bitcoin node to check it. The node does not send it on. This tick is never saved, so set it again each time you open the window."

## `--out` {#mt-encode-out}

Path field with a **Browse…** button (a save-file dialog). Write the artifact to a FILE, **created owner-only (0600)**, instead of stdout.

## `--parent` {#mt-encode-parent}

Path field with a **Browse…** button (an open-file dialog), repeating. The transaction that made a coin this payment spends: a file with its raw hex, signed or not. Repeatable. Needed for a payment that spends a pay-to-anchor output, when neither a node nor a PSBT shows that output.

## `--qr` {#mt-encode-qr}

Checkbox. Emit the `tx:` RECORD for `me sysw pack` — the SeedHammer II path — instead of `mt1` strings to engrave by hand. Ticking it disables `--group-size` and `--elide-prefix` (the CLI refuses them with `--qr`).

## `--quiet` {#mt-encode-quiet}

Checkbox. Suppress the inspection report. **Warnings and refusals are never suppressed**, on any verb.

## `--separator` {#mt-encode-separator}

Text field. Separator to use with `--group-size`. **Whitespace only, never a newline.** The CLI's default is a single space.

## `--to` {#mt-encode-to}

Text field. Wallet id or fingerprint for the legend's `TO` line.

## `--to-label` {#mt-encode-to-label}

Text field. Free-text destination label.

## The stdin field

This verb reads its main input on stdin, and that input is secret or bearer text, so the form has one multi-line field that shows what you type (a row marked `[ stdin field ]` in the render) instead of a flag row. What you type or paste there is sent on the child's standard input and never on the command line, and it is never saved. One trailing line end is dropped; a second one is refused. While the field holds text, `--in` is greyed out, because the CLI would read the `--in` file and ignore what you typed. Off Linux the field is disabled and says to give the file in `--in`. As for any secret field, the run-confirm question appears before **Run**. See [Secret handling](#secret-channels).

## Output masking

The output pane masks this verb's stdout and shows a **Reveal** box; the text is bearer material. Nothing in the pane is saved, and **Copy** asks before it writes bearer text to the clipboard.
