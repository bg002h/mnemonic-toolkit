# Binary, launch, and version mismatch {#binary-and-launch}

The GUI is a thin shell over the seven sibling CLIs (`mnemonic`,
`md`, `ms`, `mk`, `mr`, `mt`, `me`); every **Run** click spawns the corresponding
subprocess. When the subprocess can't be found, can't be
executed, or returns a version-mismatch banner, the GUI surfaces
the failure as a top-of-form banner or an output-panel error.

## Symptom matrix

| Symptom | Likely cause | Fix |
|---|---|---|
| `Pinned: mnemonic ?` (literal `?`) in the top-of-form banner | The `mnemonic` binary is not on `$PATH` | Install `mnemonic-toolkit` per [chapter 21/22/23](#install-linux); add its directory to the GUI process’s `$PATH` and restart the GUI. |
| `Pinned: md ?` / `Pinned: ms ?` / `Pinned: mk ?` | The matching sibling CLI is missing from `$PATH` | Install `md-cli` / `ms-cli` / `mk-cli` (each ships as a separate `cargo install` target — see [§12 relation-to-cli](#relation-to-cli)). |
| Top-of-form banner reads `Pinned: <name> <version-string>` but the version differs from the chapter's pinned upstream | The GUI was built against a different release than this manual documents | Re-install the matching pinned version per `docs/manual-gui/pinned-upstream.toml`; help-text and refusal messages may differ from this manual. |
| The `mr` tab is greyed out | `mr` is not on `$PATH`, or the `mr` found there failed the identity probe. mnemonic-refugium has no release archive, so the installer does not install it | Build an `mr` at `0.1.0-alpha.7` or newer from its tag and put it on `$PATH`. See [the `mr` tab](#mr-availability). |
| The `mt` or `me` tab is greyed out although a binary of that name is installed | The binary is some other program (the tape tool is also called `mt`) or too old to answer `gui-schema`; the tooltip names the path the GUI found | Put the constellation's `mt` / `me` first on `$PATH` (re-run the toolkit installer). |
| `error: failed to spawn subprocess: …` in the output panel after **Run** | Binary on `$PATH` but not executable, or sandboxed away (Flatpak / Snap) | Ensure the intended executable is on the GUI process’s `$PATH`. Flatpak users: GUI cannot reach binaries outside the sandbox without an `--filesystem=host` permission. |
| GUI window never appears (process exits silently on Linux) | wgpu / egui graphics-stack mismatch — Wayland\index{Wayland} compositor without vulkan, or older Mesa | Verify `vulkaninfo` returns at least one device; fall back to OpenGL via `WGPU_BACKEND=gl`. See [chapter 21 wgpu/egui notes](#install-linux). winit ≥ 0.30 auto-selects the windowing-system backend from the standard `WAYLAND_DISPLAY` / `DISPLAY` env vars (the pre-0.29 `WINIT_UNIX_BACKEND` override no longer exists). |
| GUI launches but the window is black or full of artefacts | wgpu device picked an unstable backend | Set `WGPU_BACKEND=gl` (force OpenGL) or `WGPU_BACKEND=vulkan` explicitly. |

**Choose a new filename.** The SeedQR encode and decode forms and Final word
can replace an existing `--json-out` file. A refusal on another form does
not protect these outputs.

## Older cards {#older-cards}

**Older `md1` and `mr1` cards are not read.** The programs this GUI is pinned
to read `md1` and `mr1` cards of the current format only. An older card is
refused with `md1 version N is not one this release reads (it reads 1)` or
`mr1 version 0 is not one this release reads (it reads 1)`; the number after
"version" is not a release number. `mk1`, `ms1` and `mt1` strings are still
read. A word card made from an `mk1` card is still read; a word card made from
an older `md1` card is refused.

There is no converter. **Do not throw an older card away**, and keep the
program that reads it until the new card is made and checked. Installing the
new tools replaces the old programs, so first copy your old `mnemonic`, `md`,
`mr` and `me` to another folder. The toolkit's CHANGELOG for this release
gives the steps for `md1` cards.

**SeedHammer II firmware.** No released SeedHammer II firmware supports the new
`md1` and `mr1` cards yet. It cannot read the `md1` cards, and it does not
refuse the `mr1` cards but counts each chunk of a split card as a separate card,
so do not load new `mr1` cards on it.

**Template cards.** `restore` and `verify-bundle` use the path that a template
card carries. If you restored from a template card with an earlier release,
read the toolkit's CHANGELOG: the wallet you were shown may not be the card's
wallet.

## Verifying the pinned-upstream tags

The GUI's `Pinned:` labels are the CLI releases it was built
against. `docs/manual-gui/pinned-upstream.toml` records the same tags
for this manual. The GUI was built against:

- `mnemonic-toolkit-v0.116.0`
- `descriptor-mnemonic-md-cli-v0.28.0`
- `ms-cli-v0.28.0`
- `mk-cli-v0.24.0`
- `mr-cli-v0.1.0-alpha.7`
- `mt-cli-v0.6.0`
- `v0.18.0` (mnemonic-engrave, for `me`)

The toolkit installer installs these releases, except a newer `mnemonic`
(see [When the installer is ahead of the GUI](#installer-ahead)) and
`mr`, which it does not install. Run each binary with
`--version` to compare. The GUI checks
only before a **Run that carries a secret**: it asks the binary for
`--version` and refuses the Run unless the binary is the expected CLI
at the pinned version or newer. The refusal says why (for example
*"the `ms` this GUI runs is version 0.21.0, older than the pinned ms
0.28.0"*), names the channel this OS's Run uses (private channels on
Linux; none on macOS and Windows, where secret fields are disabled), warns that the copied command (Copy buttons) is not safe
with that binary either, and asks you to install the pinned version or
newer so that it is the one found first on the search path. A Run with
no secret is not checked, so an old `mnemonic`, `md` or `mr` still runs and
still makes cards in the old format. Install all seven before you make any
card. The GUI's secret channels were measured
against exactly these binaries, so an older release can misread or
refuse the channel spellings the GUI writes (for example `ms derive
--passphrase @env:…` before `ms` 0.20). See [Version pinning](#version-pinning).

## When the installer is ahead of the GUI {#installer-ahead}

The toolkit installer currently installs one CLI release newer than this
GUI was built against: `mnemonic-toolkit-v0.117.0` (the GUI's label reads
`Pinned: mnemonic 0.116.0`). `mnemonic --version` printing 0.117.0 is
expected, and the GUI runs it: it asks for the pinned version or newer.
Measured with `gui-schema`: the newer release has one flag that the forms do
not show, `--path-exact` (Export wallet), and takes none away. The cards are
the same, except that with a scheme a `master_xpub` row without a `fingerprint`
row now puts the key's fingerprint on them, where 0.116.0 wrote 00000000. The
main things that read differently in the output panel:

- **Export wallet**: the form already waits for the threshold. If you exported
  a multisig wallet with a GUI older than 0.73.1 and left the field empty, read
  the head of the toolkit's CHANGELOG for 0.117.0 before you use that wallet.
- **Export wallet refuses slots that do not say one wallet**: a gap in the
  slot numbers, or a second key under a single-key scheme. It also refuses a
  key path that lost its hardening marks, and a wallet that nobody can ever
  spend (exit 8).
- **Import wallet refuses a file whose stated first address is not the one
  that its keys give** (exit 2): a BSMS record or a Coldcard file.
- **Build descriptor counts one key written with two origins as one signer**
  and refuses it (exit 2).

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
