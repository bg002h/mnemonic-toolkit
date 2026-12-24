# `me sysw-show` {#me-sysw-show}

Print what a container file holds, and its digest. The form runs `me sysw show`.

In the subcommand selector the form is titled **Sysw show (read a blob back)**.

> **GUI form:** see [GUI Forms › me › sysw-show](#gui-form-me-sysw-show).

## `--path-stdin` {#me-sysw-show-path-stdin}

Boolean. Read the container's file name from standard input, one line,
taken as it stands, instead of from the `file` argument. A name `-` then
means a file named `-`. The form does not draw this flag; it shows the
`file` field only.

## Positional `file`

The blob file to read back. Required.

## Output masking

The output pane masks this verb's stdout and shows a **Reveal** box; the text is bearer material. Nothing in the pane is saved, and **Copy** asks before it writes bearer text to the clipboard.
