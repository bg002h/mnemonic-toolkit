# `me sysw-wipe` {#me-sysw-wipe}

Emit a full-region overwrite image. The form runs `me sysw wipe`.

In the subcommand selector the form is titled **Sysw wipe (overwrite a blob file)**.

> **GUI form:** see [GUI Forms › me › sysw-wipe](#gui-form-me-sysw-wipe).

## Outline {#me-sysw-wipe-outline}

- [`--fill`](#me-sysw-wipe-fill) — random (default), zeros, or ones
- [`--out`](#me-sysw-wipe-out) — Write the image to this file (created owner-only)

## `--fill` {#me-sysw-wipe-fill}

Dropdown: `random`, `zeros`, `ones`. random (default), zeros, or ones. NOTE: ones is the ERASED state of NOR flash, so that region is indistinguishable from one never written. The CLI's default is `random`.

### Outline {#me-sysw-wipe-fill-outline}

- [`random`]{#me-sysw-wipe-fill-random} — Fill with random data.
- [`zeros`]{#me-sysw-wipe-fill-zeros} — Write zero bits.
- [`ones`]{#me-sysw-wipe-fill-ones} — Write one bits, the erased state of NOR flash.

## `--out` {#me-sysw-wipe-out}

Path field with a **Browse…** button (a save-file dialog). Write the image to this file (created owner-only). The form marks it `(required)`. Binary output goes to a file, never to the output pane.
