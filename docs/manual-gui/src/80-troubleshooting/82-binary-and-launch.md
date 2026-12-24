# Binary, launch, and version mismatch {#binary-and-launch}

The GUI is a thin shell over the seven sibling CLIs (`mnemonic`,
`md`, `ms`, `mk`, `mr`, `mt`, `me`); every **Run** click spawns the corresponding
subprocess. When the subprocess can't be found, can't be
executed, or returns a version-mismatch banner, the GUI surfaces
the failure as a top-of-form banner or an output-panel error.

## Symptom matrix

| Symptom | Likely cause | Fix |
|---|---|---|
| `Pinned: mnemonic ?` (literal `?`) in the top-of-form banner | The `mnemonic` binary is not on `$PATH` or `$MNEMONIC_BIN` does not point to an executable | Install `mnemonic-toolkit` per [chapter 21/22/23](#install-linux); set `$MNEMONIC_BIN` if the binary lives outside `$PATH`. |
| `Pinned: md ?` / `Pinned: ms ?` / `Pinned: mk ?` | The matching sibling CLI is missing from `$PATH` | Install `md-cli` / `ms-cli` / `mk-cli` (each ships as a separate `cargo install` target — see [§12 relation-to-cli](#relation-to-cli)). |
| Top-of-form banner reads `Pinned: <name> <version-string>` but the version differs from the chapter's pinned upstream | Sibling-CLI version on `$PATH` is newer or older than the GUI was tested against | Re-install the matching pinned version per `docs/manual-gui/pinned-upstream.toml`; the GUI WILL still run against drifted versions, but help-text and refusal messages may differ from this manual. |
| The `mr` tab is greyed out | `mr` is not on `$PATH`, or the `mr` found there failed the identity probe. mnemonic-refugium is private with no release archive, so the installer does not install it | Put an `mr` at or above `0.1.0-alpha.3` on `$PATH` (the tab's tooltip prints an install line and notes that `mr` has no release archive yet). See [the `mr` tab](#mr-availability). |
| The `mt` or `me` tab is greyed out although a binary of that name is installed | The binary is some other program (the tape tool is also called `mt`) or too old to answer `gui-schema`; the tooltip names the path the GUI found | Put the constellation's `mt` / `me` first on `$PATH` (re-run the toolkit installer). |
| `error: failed to spawn subprocess: …` in the output panel after **Run** | Binary on `$PATH` but not executable, or sandboxed away (Flatpak / Snap) | `chmod +x` the binary, or invoke via an absolute path via `$MNEMONIC_BIN`. Flatpak users: GUI cannot reach binaries outside the sandbox without an `--filesystem=host` permission. |
| GUI window never appears (process exits silently on Linux) | wgpu / egui graphics-stack mismatch — Wayland\index{Wayland} compositor without vulkan, or older Mesa | Verify `vulkaninfo` returns at least one device; fall back to OpenGL via `WGPU_BACKEND=gl`. See [chapter 21 wgpu/egui notes](#install-linux). winit ≥ 0.30 auto-selects the windowing-system backend from the standard `WAYLAND_DISPLAY` / `DISPLAY` env vars (the pre-0.29 `WINIT_UNIX_BACKEND` override no longer exists). |
| GUI launches but the window is black or full of artefacts | wgpu device picked an unstable backend | Set `WGPU_BACKEND=gl` (force OpenGL) or `WGPU_BACKEND=vulkan` explicitly. |

## Verifying the pinned-upstream tags

The GUI's `Pinned:` labels are the CLI releases it was built
against; `docs/manual-gui/pinned-upstream.toml` records the same tags
for this manual, except for `mt` and `me`, where it records the newer
releases the installer pins:

- `mnemonic-toolkit-v0.111.0`
- `descriptor-mnemonic-md-cli-v0.24.0`
- `ms-cli-v0.24.0`
- `mk-cli-v0.20.0`
- `mr-cli-v0.1.0-alpha.3`
- `mt-cli-v0.4.0`
- `v0.15.0` (mnemonic-engrave, for `me`)

The toolkit installer installs newer releases of `mnemonic`, `md`, `ms`,
`mk`, `mt` and `me` (next section), and not `mr`. Run each
binary with `--version` to compare. The GUI checks
only before a **Run that carries a secret**: it asks the binary for
`--version` and refuses the Run unless the binary is the expected CLI
at the pinned version or newer. The refusal says why (for example
*"the `ms` this GUI runs is version 0.21.0, older than the pinned ms
0.24.0"*), names the channel this OS's Run uses (private channels on
Linux; none on macOS and Windows, where secret fields are disabled), warns that the copied command (Copy buttons) is not safe
with that binary either, and asks you to install the pinned version or
newer so that it is the one found first on the search path. A Run with
no secret is not checked. The GUI's secret channels were measured
against exactly these binaries, so an older release can misread or
refuse the channel spellings the GUI writes (for example `ms derive
--passphrase @env:…` before `ms` 0.20). See [Version pinning](#version-pinning).
Re-run the toolkit installer to put its releases in place; the next
section lists those it installs newer than these.

## When the installer is ahead of the GUI {#installer-ahead}

The toolkit installer currently installs six CLI releases newer than
this GUI was built against:

- `mnemonic-toolkit-v0.113.0` (the GUI's label reads `Pinned: mnemonic 0.111.0`)
- `descriptor-mnemonic-md-cli-v0.25.0`
- `ms-cli-v0.26.0`
- `mk-cli-v0.21.0`
- `mt-cli-v0.5.0`
- `v0.16.0` (mnemonic-engrave, for `me`)

On the `mt` tab, `mt` 0.5.0 refuses a Verify whose transaction file holds the
same transaction with other signatures (exit 1); `mt` 0.4.0 reported it as
matching.

**New `md1` cards.** `mnemonic` 0.113.0 and `md` 0.25.0 write and read `md1`
cards of a new version only; they begin `md1p`. They do not read `md1` cards
made by `mnemonic` 0.112.0 or `md` 0.24.0, and those do not read the new cards,
so take all tools from the same day. GUI 0.72.0 runs the installed `mnemonic`
for the forms on its `mnemonic` tab and the installed `md` for its `md` tab, so
both tabs read the cards that those programs read. `mk` 0.21.0 and `me` 0.16.0
refuse the older `md1` cards too. Do not throw an older card away. The release
notes of `mnemonic` 0.113.0 and of `md` 0.25.0 say how to make the new one.

**SeedHammer II firmware.** No released SeedHammer II firmware supports the new
`md1` and `mr1` cards yet. It cannot read the `md1` cards, and it does not
refuse the `mr1` cards but counts each chunk of a split card as a separate card,
so do not load new `mr1` cards on it.

Some forms fail or behave differently:

- **An existing file in an `ms` form's `--out` field is refused.** On the
  `ms` encode, repair and hashlock forms, `ms` 0.26.0 does not overwrite a
  file (exit 8); `ms` 0.24.0 did (a hashlock `--random` preimage was already
  refused). The message offers `--replace`, except with `--random`, and these
  forms do not have it: name a new file, or run the command in a terminal. With
  `--out` and `--json` together, the secret goes to the file only and no
  longer into the JSON.
- **A file name in the Restore or Export wallet `--output` field is refused.**
  With the field left at its default `-`, the form sends no `--output` and the
  result appears in the output panel as before. With a file name typed
  into it, the Run fails with exit 64 and the output panel carries the CLI's
  own message:
  `error: unexpected argument '--output' found`, a blank line,
  an indented `tip: a similar argument exists: '--out'`, a blank line, then
  `For more information, try '--help'.` No file is written. Fix: leave the
  field at `-` and copy the result from the output panel, or run the same
  command in a terminal with `--out FILE` in place of `--output FILE`. The
  new file name must not exist yet: `--out` refuses an existing file with exit
  32 (`error: the --out file already exists; refusing to overwrite it (name a
  new file, or remove the old one first)`).
- **Some lines in the output panel read differently.** A form whose output
  carries private key material prints
  `warning: stdout carries private key material (can spend) — encrypt it (e.g. '| age -e ...') or write it owner-only (e.g. 'umask 077; set -o noclobber' first, then '> file.txt')`
  where this manual quotes the 0.111.0 line ending
  `redirect or encrypt (e.g. '> file.txt' or '| age -e ...')`. The ms-shares
  Split and Combine forms end with
  `note: these shares do not contain a BIP-39 passphrase. If you used one, back it up separately and check the recovered wallet.`
  A Run that replaces an existing `--json-out` file, or the Repair form's
  `--out` file, adds the line `mnemonic: replaced` followed by the file's
  path. A seed you type in a terminal at a copied command's stdin prompt is
  now shown as you type it (the prompt reads
  `Enter seed input; finish with EOF on a new line.`). The toolkit's
  CHANGELOG for 0.112.0 and 0.113.0 lists every change to `mnemonic`; the
  CHANGELOGs of `md`, `ms`, `mk`, `mt` and `me` list theirs.
- **Template cards and repair.** `mnemonic` 0.113.0 uses the path that a
  template card carries. `restore` and `verify-bundle` refuse (exit 2) an
  `--origin`, `--account` or `--scheme` that contradicts the card, and
  `verify-bundle` a `--threshold` that is not a multisig card's. A `--network`
  that contradicts the coin type of the card's path is refused with exit 8,
  and on a single-key card a `restore --cosigner` that is not the key your
  seed gives is a mismatch (exit 1). The flags they used to accept and ignore
  on a template card are refused too (for example `restore --own-account-max`
  on a single-key card, exit 64). If you restored from a template card with an
  earlier release, read the 0.113.0 release notes: the wallet you were shown
  may not be the card's wallet. `repair` prints the corrected string, then
  `repair: corrected, but <reason>`, and exits 22 when it corrected a string
  that it cannot read.

## When the GUI is older than the CLI

If your installed sibling CLI is **newer** than the GUI's
`Pinned:`, you may see new flags in `--help` that the GUI's
schema does not enumerate (so they're absent from the form), or
new dropdown variants in `--help` that the GUI's dropdown does
not list. The GUI ships its own schema; it does not
re-introspect the CLI at launch. Fix: pin both to matching
versions, or fall back to the terminal for the new flags.

## When the GUI is newer than the CLI

The reverse — GUI ships a schema entry for a flag the installed
CLI hasn't grown yet — surfaces as a clap-level
`unexpected argument` refusal at **Run** time. The output panel
will carry the byte-exact clap error. Fix: upgrade the CLI to
the version listed in `pinned-upstream.toml`.
