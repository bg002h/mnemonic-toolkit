# How the GUI relates to the seven CLIs {#relation-to-cli}

The GUI has one tab for each of seven CLIs (`mnemonic`, `md`, `ms`, `mk`,
`mr`, `mt` and `me`) and requires them to be **already installed on
`$PATH`**. It does not bundle them. At launch, `mnemonic-gui` runs a
`PATH` sweep for each binary; tabs whose binary is missing render
greyed-out with an install-instructions tooltip. A binary that is found
must also pass an **identity probe** before its tab is enabled: its
`--version` must start with the CLI's own name (`mt 0.5.0`, not the
tape tool's `mt`) and its `gui-schema` must name that CLI. A binary
that fails the probe disables the tab, and the tooltip names the path
it found.

The constellation installer installs six of the seven (`mnemonic`, `md`,
`ms`, `mk`, `mt` and `me`). It does **not** install `mr`: mnemonic-refugium
has no release archive, so the `mr` tab stays disabled until you build `mr`
from its tag (see [the `mr` tab](#mr-availability)) and it passes the probe.

## Subprocess invocation model

When you click **Run**, the GUI:

1. Composes an argv tuple from the form widgets. Dropdowns become
   `--name value` pairs; NodeValueComposite flags become
   `--name node=value` (fused with `=`); repeating-field flags
   become `--name v1 --name v2 ...`; `--slot @N.subkey=value`
   composes from the slot-editor table.
2. Spawns the binary as a subprocess with that argv. The binary is
   the one detected on `$PATH` at startup — pinned binary paths are
   not yet supported (FOLLOWUP `gui-pin-binary-path`).
3. Captures stdout, stderr, and exit code; renders them into the
   output panel at the bottom of the window.

Secrets enter through the GUI's `SecretLineEdit` widget (a text field
that shows a typed seed and masks a passphrase). On Linux the GUI never puts one on the command line: it
hands each secret to the CLI through the CLI's own private spellings —
standard input (`--passphrase-stdin`), a pipe, or, last, an
environment variable of the child (`--passphrase @env:MNEMONIC_GUI_S0`).
On macOS and Windows it puts no secret on the command line either: every
secret field is disabled there, and a run that needs one is refused (the
public forms still run). See [Secret channels](#secret-channels).

## Version pinning {#version-pinning}

The GUI is built against specific CLI releases. `pinned-upstream.toml`
declares the exact tags this manual matches. The toolkit's installer
(`scripts/install.sh`) installs these, all but `mr`, except where it has
already moved to a newer CLI release (see
[When the installer is ahead of the GUI](#installer-ahead)):

| CLI | Pinned tag | Oldest release that works with this GUI |
|---|---|---|
| `mnemonic` (this toolkit) | `mnemonic-toolkit-v0.113.0` | the pinned tag — the GUI's forms mirror this release's flags, and its secret channels were measured against this exact binary |
| `md` | `descriptor-mnemonic-md-cli-v0.25.0` | the pinned tag — older releases lack flags the form offers (`--in`, `--experimental`, `address --from-mk1`) |
| `ms` | `ms-cli-v0.26.0` | the pinned tag — the secret channels were measured against it (`ms derive --passphrase @env:` needs 0.20), and `ms verify` with an `ms1` card and `--phrase` fails on `0.19.0` |
| `mk` | `mk-cli-v0.21.0` | the pinned tag — older releases lack flags the form offers (`encode --chunk-set-id`) |
| `mr` | `mr-cli-v0.1.0-alpha.4` | the pinned tag. Not installed by the installer (no release archive); step 1 forms only |
| `mt` | `mt-cli-v0.5.0` | the pinned tag — the GUI refuses a secret-bearing run on an older `mt`, and its stdin channel was measured against this release |
| `me` | `v0.16.0` (mnemonic-engrave; the tag has no `-v` prefix) | the pinned tag — the GUI refuses a secret-bearing run on an older `me`, and its stdin channel was measured against this release |

Use the pinned releases for `mnemonic`, `md`, `ms` and `mk`. A crates.io
install can give you an older CLI with different flags.

The GUI's schema (Dropdown value-sets, NodeValueComposite shapes,
flag inventories) is generated from each pinned CLI's source. The `Pinned:`
label above each form is the version the GUI was built against, not the one
installed. The GUI asks a CLI for its version only before a **Run** that
carries a secret, and refuses an older one; the `md`, `mk` and `mr` forms
carry none, so they are never checked. Compare them yourself with
`mnemonic --version`, `md --version`, `ms --version`, `mk --version`,
`mr --version`, `mt --version` and `me --version`. A mismatch shows up as either:

- A flag the GUI offers that the CLI rejects (CLI is older).
- A flag the CLI accepts that the GUI doesn't render (CLI is newer).

Both surface as the CLI's own error message in the output panel.
**Re-run the toolkit installer** (`install.sh`, or `install.sh --only
<cli>` for one CLI) to put its releases in place: the pinned ones, or
the newer ones listed under
[When the installer is ahead of the GUI](#installer-ahead).

:::primer
The pin is *which CLI release* the GUI knows about, not *which
features your wallet uses*. A newer CLI usually works as long as the
flag set you click on overlaps. An older one is riskier: below the
minimums in the table, a whole class of runs fails, not just a flag.
The pin is most load-bearing when the schema changes: flag renames,
new variants in a dropdown, new subcommands.
:::

## What the GUI does **not** do

- It does not provide a network connection. Address derivation,
  policy verification, and engraving-bundle assembly are all
  offline operations; the GUI never speaks to a peer or a blockchain.
- It does not store form state between sessions by default. Watch-only
  form fields (network, template, account index) optionally persist
  via Phase 8 disk-state (`~/.config/mnemonic-gui/` on Linux, the
  OS-equivalent on macOS / Windows); secret-class fields are
  `#[serde(skip)]` and never serialize, ever. See
  [§14 Secret handling](#secret-handling) for the full type-level
  invariant.
- It does not modify the CLIs. If you find a CLI bug, the GUI is
  the wrong place to fix it; file the bug against the relevant
  sibling repository (`descriptor-mnemonic`, `mnemonic-secret`,
  `mnemonic-key`, or `mnemonic-toolkit`).
