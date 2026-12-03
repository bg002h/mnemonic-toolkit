# Binary, launch, and version mismatch {#binary-and-launch}

The GUI is a thin shell over the four sibling CLIs (`mnemonic`,
`md`, `ms`, `mk`); every **Run** click spawns the corresponding
subprocess. When the subprocess can't be found, can't be
executed, or returns a version-mismatch banner, the GUI surfaces
the failure as a top-of-form banner or an output-panel error.

## Symptom matrix

| Symptom | Likely cause | Fix |
|---|---|---|
| `Pinned: mnemonic ?` (literal `?`) in the top-of-form banner | The `mnemonic` binary is not on `$PATH` or `$MNEMONIC_BIN` does not point to an executable | Install `mnemonic-toolkit` per [chapter 21/22/23](#install-linux); set `$MNEMONIC_BIN` if the binary lives outside `$PATH`. |
| `Pinned: md ?` / `Pinned: ms ?` / `Pinned: mk ?` | The matching sibling CLI is missing from `$PATH` | Install `md-cli` / `ms-cli` / `mk-cli` (each ships as a separate `cargo install` target — see [§12 relation-to-cli](#relation-to-cli)). |
| Top-of-form banner reads `Pinned: <name> <version-string>` but the version differs from the chapter's pinned upstream | Sibling-CLI version on `$PATH` is newer or older than the GUI was tested against | Re-install the matching pinned version per `docs/manual-gui/pinned-upstream.toml`; the GUI WILL still run against drifted versions, but help-text and refusal messages may differ from this manual. |
| `error: failed to spawn subprocess: …` in the output panel after **Run** | Binary on `$PATH` but not executable, or sandboxed away (Flatpak / Snap) | `chmod +x` the binary, or invoke via an absolute path via `$MNEMONIC_BIN`. Flatpak users: GUI cannot reach binaries outside the sandbox without an `--filesystem=host` permission. |
| GUI window never appears (process exits silently on Linux) | wgpu / egui graphics-stack mismatch — Wayland\index{Wayland} compositor without vulkan, or older Mesa | Verify `vulkaninfo` returns at least one device; fall back to OpenGL via `WGPU_BACKEND=gl`. See [chapter 21 wgpu/egui notes](#install-linux). winit ≥ 0.30 auto-selects the windowing-system backend from the standard `WAYLAND_DISPLAY` / `DISPLAY` env vars (the pre-0.29 `WINIT_UNIX_BACKEND` override no longer exists). |
| GUI launches but the window is black or full of artefacts | wgpu device picked an unstable backend | Set `WGPU_BACKEND=gl` (force OpenGL) or `WGPU_BACKEND=vulkan` explicitly. |

## Verifying the pinned-upstream tags

The GUI's `Pinned:` labels are the CLI releases it was built
against; `docs/manual-gui/pinned-upstream.toml` records the same tags
for this manual:

- `mnemonic-toolkit-v0.110.0`
- `descriptor-mnemonic-md-cli-v0.23.0`
- `ms-cli-v0.22.0`
- `mk-cli-v0.19.0`

The toolkit installer installs these, except a newer `ms` (next
section). Run each binary with `--version` to compare. The GUI checks
only before a **Run that carries a secret**: it asks the binary for
`--version` and refuses the Run unless the binary is the expected CLI
at the pinned version or newer. The refusal says why (for example
*"the `ms` this GUI runs is version 0.21.0, older than the pinned ms
0.22.0"*), names the channel this OS's Run uses (private channels on
Linux; the command line with `--allow-argv-secret` on macOS and
Windows), warns that the copied command (Copy buttons) is not safe
with that binary either, and asks you to install the pinned version or
newer so that it is the one found first on the search path. A Run with
no secret is not checked. The GUI's secret channels were measured
against exactly these binaries, so an older release can misread or
refuse the channel spellings the GUI writes (for example `ms derive
--passphrase @env:…` before `ms` 0.20); below `mnemonic` 0.104.0 even
the macOS/Windows interim path fails (older releases reject its
`--allow-argv-secret`). See [Version pinning](#version-pinning).
Re-run the toolkit installer to put its releases in place; the next
section lists the one it installs newer than these.

## When the installer is ahead of the GUI {#installer-ahead}

The toolkit installer currently installs one CLI release newer than
this GUI was built against: `ms-cli-v0.23.0` (the GUI's label reads
`Pinned: ms 0.22.0`). `mnemonic`, `md` and `mk` are the pinned
releases. The forms run unchanged except as listed below, and
`ms --version` printing 0.23.0 is expected. On Linux, where the GUI
sends every secret over a private channel, no `ms` form's output
differs apart from the first item; the rest concerns macOS and
Windows, where the GUI puts the phrase on the command line with
`--allow-argv-secret`.

- **The version in a hashlock card.** The Hashlock form's output panel
  (the card on stderr) says `try each method that shipped with the
  version named on this card (ms-cli 0.23.0)` where 0.22.0 said `ms-cli
  0.22.0`. The digest on stdout and the exit code are unchanged.
- **Hashlock with a phrase that starts or ends with `-`, on macOS and
  Windows.** A phrase of `-` followed by a space was refused
  by the argument parser (exit 64, `error: unexpected argument '- '
  found`); it is still refused at exit 64, now with `error:
  --hashlock-phrase was given "- ", which is a flag and not a value.`
  and the advice to use a private channel. A phrase of a space followed by
  `-` is taken verbatim as before, at exit 0, with the same
  card.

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
