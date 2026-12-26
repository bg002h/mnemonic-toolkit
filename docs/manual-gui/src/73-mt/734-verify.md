# `mt verify` {#mt-verify}

Check a set of `mt1` strings structurally. It never asks a node.

In the subcommand selector the form is titled **Verify (mt1 against a transaction)**.

> **GUI form:** see [GUI Forms › mt › verify](#gui-form-mt-verify).

## Outline {#mt-verify-outline}

- [`--allow-argv-secret`](#mt-verify-allow-argv-secret) — Accepted for compatibility; it changes nothing
- [`--in`](#mt-verify-in) — Read the strings from a file
- [`--transaction`](#mt-verify-transaction) — Compare against a transaction, by FULL txid

## `--allow-argv-secret` {#mt-verify-allow-argv-secret}

Checkbox. Accepted for compatibility; it changes nothing. A transaction, PSBT or mt1 string given as an argument is used as given, with a warning (§8.2f). **Not shown in the form.** The form never shows this flag. It would put a secret on the command line, which the GUI never does: the input goes on the child's stdin instead.

## `--in` {#mt-verify-in}

Path field with a **Browse…** button (an open-file dialog). Read the strings from a file. Defaults to stdin.

## `--transaction` {#mt-verify-transaction}

Path field with a **Browse…** button (an open-file dialog). Compare against a transaction, by FULL txid. Takes a **PATH**.

## The stdin field

This verb reads its main input on stdin, and that input is secret or bearer text, so the form has one multi-line field that shows what you type (a row marked `[ stdin field ]` in the render) instead of a flag row. What you type or paste there is sent on the child's standard input and never on the command line, and it is never saved. One trailing line end is dropped; a second one is refused. While the field holds text, `--in` is greyed out, because the CLI would read the `--in` file and ignore what you typed. Off Linux the field is disabled and says to give the file in `--in`. As for any secret field, the run-confirm question appears before **Run**. See [Secret handling](#secret-channels).
