# `me ndef` {#me-ndef}

Convert one public `md1`, `mk1` or `mt1` string to an NFC NDEF payload. This is what bare `me` does: the form runs `me ndef`. It refuses a secret `ms1`, and exactly one output mode is required.

In the subcommand selector the form is titled **NDEF (convert to an NFC tag record)**.

> **GUI form:** see [GUI Forms › me › ndef](#gui-form-me-ndef).

## Outline {#me-ndef-outline}

- [`--allow-world-readable`](#me-ndef-allow-world-readable) — Proceed even though stdout is a world-readable file (F-244)
- [`--base64`](#me-ndef-base64) — Print the NDEF bytes as base64 on stdout
- [`--echo`](#me-ndef-echo) — On success, echo the validated md1/mk1 string to stderr (for pasting into a phone NFC-writer app)
- [`--hex`](#me-ndef-hex) — Print the NDEF bytes as hex on stdout
- [`--in`](#me-ndef-in) — Read the input string from this file instead of stdin
- [`--out`](#me-ndef-out) — Write the NDEF bytes to this file (default: --stdout off => requires --out or an encoding flag)
- [`--stdout`](#me-ndef-stdout) — Write raw NDEF bytes to stdout

## `--allow-world-readable` {#me-ndef-allow-world-readable}

Checkbox. Proceed even though stdout is a world-readable file (F-244).

## `--base64` {#me-ndef-base64}

Checkbox. Print the NDEF bytes as base64 on stdout. The text on stdout is masked in the output pane, with a Reveal box, whatever the input was: the GUI does not classify the input, and an encoded `mt1` string is bearer text.

## `--echo` {#me-ndef-echo}

Checkbox. On success, echo the validated md1/mk1 string to stderr (for pasting into a phone NFC-writer app). Off by default. **Not shown in the form.** The form does not show this flag: it echoes the input, which may be a bearer `mt1` string, to stderr, where the output pane would show it unmasked.

## `--hex` {#me-ndef-hex}

Checkbox. Print the NDEF bytes as hex on stdout. The text on stdout is masked in the output pane, with a Reveal box, whatever the input was: the GUI does not classify the input, and an encoded `mt1` string is bearer text.

## `--in` {#me-ndef-in}

Path field with a **Browse…** button (an open-file dialog). Read the input string from this file instead of stdin.

## `--out` {#me-ndef-out}

Path field with a **Browse…** button (a save-file dialog). Write the NDEF bytes to this file (default: --stdout off => requires --out or an encoding flag). The form marks it `(required)` until `--hex` or `--base64` is ticked: the raw NDEF bytes are binary and are never shown in the output pane.

## `--stdout` {#me-ndef-stdout}

Checkbox. Write raw NDEF bytes to stdout. **Not shown in the form.** The form does not show this flag: it would write raw NDEF bytes into the output pane. Use `--out` for the binary file, or `--hex` or `--base64` for text.

## The stdin field

This verb reads its main input on stdin, and that input is secret or bearer text, so the form has one multi-line field that shows what you type (a row marked `[ stdin field ]` in the render) instead of a flag row. What you type or paste there is sent on the child's standard input and never on the command line, and it is never saved. One trailing line end is dropped; a second one is refused. While the field holds text, `--in` is greyed out, because the CLI would read the `--in` file and ignore what you typed. Off Linux the field is disabled and says to give the file in `--in`. As for any secret field, the run-confirm question appears before **Run**. See [Secret handling](#secret-channels).

## Output masking

With `--hex` or `--base64` ticked, the output pane masks stdout and shows a **Reveal** box, because the GUI does not classify the input and an encoded `mt1` string is bearer text. Nothing in the pane is saved, and **Copy** asks first.
