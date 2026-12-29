# `me seal` {#me-seal}

Encrypt a payload (records) for delivery to SeedHammer II flash. The passphrase is generated for you and printed once on stderr; there is deliberately no way to supply your own.

In the subcommand selector the form is titled **Seal (encrypt records to a UF2)**.

> **GUI form:** see [GUI Forms › me › seal](#gui-form-me-seal).

## Outline {#me-seal-outline}

- [`--allow-argv-secret`](#me-seal-allow-argv-secret) — Proceed even though a secret or bearer record was passed on argv, if it is written exactly as `sysw pack` takes it and given on its own, not as an option's value
- [`--in`](#me-seal-in) — Read newline-separated records to ENCRYPT from this file, or from stdin when neither this nor argv records are given
- [`--iterations`](#me-seal-iterations) — PBKDF2 iterations
- [`--out`](#me-seal-out) — Write the UF2 here
- [`--plaintext`](#me-seal-plaintext) — Records to carry in the CLEAR
- [`--seal-secret`](#me-seal-seal-secret) — Required to encrypt seed material — an ms1 record or a BIP-39 mnemonic

## `--allow-argv-secret` {#me-seal-allow-argv-secret}

Checkbox. Proceed even though a secret or bearer record was passed on argv, if it is written exactly as `sysw pack` takes it and given on its own, not as an option's value. **Not shown in the form.** The form never shows this flag. It would put a secret on the command line, which the GUI never does: the input goes on the child's stdin instead.

## `--in` {#me-seal-in}

Path field with a **Browse…** button (an open-file dialog). Read newline-separated records to ENCRYPT from this file, or from stdin when neither this nor argv records are given.

## `--iterations` {#me-seal-iterations}

Number field. A whole number; `me` takes 100000 to 2000000 and refuses any other (exit 64). PBKDF2 iterations. 300,000 = 30.9 s on device, from the measured 9,715 iters/sec (§7.1, measured 2026-08-07 on real RP2350). The CLI's default is `300000`.

## `--out` {#me-seal-out}

Path field with a **Browse…** button (a save-file dialog). Write the UF2 here. Created 0600. REQUIRED — never stdout, because the passphrase shares that stream. It may also be given before `seal` (the converter's `--out`); `apply_root_options` enforces the requirement after that merge, with clap's own text. The form marks it `(required)`. Binary output goes to a file, never to the output pane.

## `--plaintext` {#me-seal-plaintext}

Text field. Records to carry in the CLEAR. Authenticated via the AAD when something is also encrypted; unauthenticated otherwise. Never an ms1 or a BIP-39 mnemonic.

## `--seal-secret` {#me-seal-seal-secret}

Checkbox. Required to encrypt seed material — an ms1 record or a BIP-39 mnemonic. A best-effort guard so it never happens by accident, not a security boundary.

## The stdin field

This verb reads its main input on stdin, and that input is secret or bearer text, so the form has one multi-line field that shows what you type (a row marked `[ stdin field ]` in the render) instead of a flag row. What you type or paste there is sent on the child's standard input and never on the command line, and it is never saved. One trailing line end is dropped; a second one is refused. While the field holds text, `--in` is greyed out, because the CLI would read the `--in` file and ignore what you typed. Off Linux the field is disabled and says to give the file in `--in`. As for any secret field, the run-confirm question appears before **Run**. See [Secret handling](#secret-channels).

## The generated passphrase

This verb prints a generated passphrase on stderr, once. The form always shows stderr for this verb (it is never hidden) with a write-it-down note: write the passphrase down now and store it apart from the machine. Nothing in the pane is saved, and **Copy** asks first.
