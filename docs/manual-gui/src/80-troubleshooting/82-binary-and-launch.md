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

- `mnemonic-toolkit-v0.108.0`
- `descriptor-mnemonic-md-cli-v0.22.1`
- `ms-cli-v0.22.0`
- `mk-cli-v0.18.0`

The toolkit installer installs these, except a newer `mnemonic` (next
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
this GUI was built against: `mnemonic-toolkit-v0.109.0` (the GUI's
label reads `Pinned: mnemonic 0.108.0`). `md`, `ms` and `mk` are the
pinned releases. The forms run unchanged except as listed below, and
`mnemonic --version` printing 0.109.0 is expected. This release's
`repair` also takes new inputs (`--mt1`, `--in`, `--out`) that the
Repair form does not offer; use them in a terminal.

- **Export Wallet and Restore with `--format sparrow` on an unsorted
  multisig.** On Export Wallet, a `wsh-multi` or `sh-wsh-multi`
  `--scheme`, or a `--from-import-json` envelope or `--descriptor` whose
  script is `multi(…)`, and on Restore, `md1` cards of such a wallet, are
  now refused (exit 2, nothing on stdout; the error begins `error: --format
  sparrow cannot faithfully export an UNSORTED multisig`), where 0.108.0
  wrote a Sparrow file at exit 0 (a `--descriptor` was refused there too,
  with exit 64). Sparrow sorts the keys of every
  multisig it imports, so that file watched addresses that are not the
  wallet's. Choose `descriptor` or `bitcoin-core` in the `--format`
  dropdown, or, on the `--scheme` path, a `sortedmulti` scheme if the wallet is sorted. The same
  refusal for `electrum`, `coldcard`, `coldcard-multisig`, `jade` and
  `green` no longer suggests `--format sparrow`.
- **Export Wallet with `--from-import-json` and a use-site other than
  `<0;1>/*`.** With `--format` `sparrow`, `coldcard`,
  `coldcard-multisig`, `jade` or `electrum`, an envelope whose
  descriptor uses another use-site path (for example `<2;3>/*`) is now
  refused (exit 2, `error: --from-import-json: --format sparrow derives
  every address at <0;1>/* (receive 0, change 1), and this envelope's
  descriptor uses another use-site path, so the file would watch other
  addresses. Use --format descriptor for a watch-only import.`), where
  0.108.0 wrote the file at exit 0. Choose `descriptor` or
  `bitcoin-core`.
- **Import Wallet with a Sparrow file whose script is `multi(…)`.**
  The toolkit 0.108.0 and earlier wrote such files. The file is now read
  as `sortedmulti(…)`, the wallet Sparrow watched, whether `--format` is
  `sparrow` or left empty, and the output panel adds `warning:
  import-wallet: sparrow: the file's script is "wsh(multi(…))", but
  Sparrow sorts multisig keys (BIP-67), so it is read as
  "wsh(sortedmulti(…))", the script Sparrow watched; coins may also be
  on the unsorted "wsh(multi(…))" script.` The run still exits 0 and its
  plain output is unchanged; with `--json`, the descriptor and the `md1`
  cards are the sorted wallet's.
- **An `ms1` share in a secret field, on macOS and Windows.** There the
  GUI passes the secret on the command line with `--allow-argv-secret`.
  Where 0.108.0 printed one line, `warning: secret material on argv
  (--ms1) …`, an `ms1` share now gets a block: `warning: argument N (L
  characters) looks like a secret (an ms1 share); it is now in your
  shell history. It was taken as ms1 input.`, then `Use a private
  channel next time:` and a shell-history purge recipe. The run's
  output and exit code are unchanged. The GUI does not run the CLI
  through a shell, so nothing reached a shell history and the recipe
  does not apply. A seed phrase gets the one line as before. On Restore and Verify Nonce
  the block says instead `It was not taken as ms1 input` and that the verb
  `takes no ms1 card`. Both are wrong: the share was used, and the output
  is what 0.108.0 printed. On Linux
  the GUI sends the share over a private channel, and nothing changes. On any system, a share typed into a field that is
  not secret (for example the Repair or Inspect form's `--mk1` or `--md1`)
  went on the command line with 0.108.0 too; 0.109.0 now adds the same
  block before its error. Its `It was taken as ms1 input` is wrong there:
  the run refused the value (exit 2). Move the share to the `--ms1` field.
- **Some errors no longer repeat what you typed.** An error about a value
  names its place on the command line and its length instead of the
  value (others, such as a bad `--origin` path, still quote it). On the Repair form, an `--mk1` value with an unknown prefix
  now gives `error: --mk1 expects a value with HRP 'mk'; argument N (L
  characters) has no recognisable HRP; the value is not shown` and a
  `hint:` line (its commands are for a terminal; the recipe it mentions is not
  printed), where 0.108.0 printed `got 'zz'` (the prefix typed);
  on Export Wallet, a long `--descriptor` that does not parse now names `the
  --descriptor value (argument N, L characters)`. The exit codes are
  unchanged.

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
