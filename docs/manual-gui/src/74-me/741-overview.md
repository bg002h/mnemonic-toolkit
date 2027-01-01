# `me` — per-tab reference {#tab-me}

The `me` tab covers `me`, the mnemonic-engrave CLI: it prepares wallet backups and signed transactions for a SeedHammer II and converts public constellation strings to NFC records. The tab's pinned upstream version is mnemonic-engrave `v0.19.0` (`me 0.19.0`, per the GUI release's own `pinned-upstream.toml`; its tag is a bare `v0.19.0`). The constellation installer installs `me`, and its release archive also carries the `me-preview` sidecar.

No released SeedHammer II firmware supports the new `md1` and `mr1` cards yet (see [SeedHammer II firmware](#seedhammer-ii-firmware)).

## Subcommand index

The tab shows six subcommands:

- [`me ndef`](#me-ndef) — Convert one public `md1`, `mk1` or `mt1` string to an NFC NDEF payload. This is what bare `me` does: the form runs `me ndef`. It refuses a secret `ms1`, and exactly one output mode is required.
- [`me bundle`](#me-bundle) — Validate a wallet backup's public strings and emit a plate manifest and checklist. The strings are public; the CLI refuses secret ones.
- [`me seal`](#me-seal) — Encrypt a payload (records) for delivery to SeedHammer II flash. The passphrase is generated for you and printed once on stderr; there is deliberately no way to supply your own.
- [`me sysw-pack`](#me-sysw-pack) — Build the system-wide container the SeedHammer II engraves from: a `tx:` record (from `mt encode --qr`) becomes QR plates, and `mt1` strings (from `mt encode`) become transaction text plates. The form runs `me sysw pack`.
- [`me sysw-show`](#me-sysw-show) — Print what a container file holds, and its digest. The form runs `me sysw show`.
- [`me sysw-wipe`](#me-sysw-wipe) — Emit a full-region overwrite image. The form runs `me sysw wipe`.

The nested `me sysw` verbs are flattened with a hyphen (`sysw-pack`). `me hash` is not on the tab.

## Form shape

The six subcommands follow the form scaffolding described in [chapter 31](#first-launch-walkthrough): a subcommand selector with a `?` help-icon, per-flag widgets, an action bar with **Copy command** and **Run**, and an always-on `Preview:` line. None of them accepts slot input.

## The stdin field {#me-stdin-field}

`me ndef`, `me seal` and `me sysw-pack` read input that can be secret or bearer text, so each form has one multi-line field that shows what you type for it (a row marked `[ stdin field ]` in the render): what you type or paste is sent on the child's standard input and never on the command line, and is never saved. One trailing line end is dropped; a second one is refused. While the field holds text, `--in` is greyed out, because the CLI would read the `--in` file and ignore what you typed. Off Linux the field is disabled and says to give the file in `--in`. The `[PAYLOAD]` and `[RECORDS]` argument positionals of `seal` and `sysw-pack` are not on the forms, because they would put records on the command line.

## Output {#me-output}

- Binary output goes to a file: `seal`, `sysw-pack` and `sysw-wipe` have a required `--out` Save row, and so does `ndef` (raw NDEF) until `--hex` or `--base64` is ticked, and the output pane never shows the bytes.
- The output pane masks the text of `me ndef` with `--hex` or `--base64`, and of `me sysw-show`, with a **Reveal** box.
- `me seal` and `me sysw-pack` print a generated passphrase on stderr, once. The form always shows it (stderr is never hidden for these two) with a write-it-down note. **Copy** asks first.
- Nothing in the pane is saved.

`me ndef --echo` is not on the form: it echoes the input, which may be a bearer `mt1` string, to stderr, where the pane would show it unmasked.

## `me-preview` {#me-preview}

`me bundle --preview` renders the public plates through the `me-preview` sidecar, which `me` finds only next to its own executable or through `ME_PREVIEW_BIN` (never `PATH`). Without it `me` prints a note, skips the previews and still writes the manifest. The form says the window waits while this runs.

## Identity probe

Before the tab is enabled the GUI checks that the `me` on your `PATH` is mnemonic-engrave's: its `--version` must start with `me` and its `gui-schema` must name the CLI `me`; otherwise the tab is disabled and the tooltip names the path it found. The GUI refuses a secret-bearing run when `me` is older than 0.19.0.
