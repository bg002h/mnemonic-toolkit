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
| The `mr` tab is greyed out | `mr` is not on `$PATH`, or the `mr` found there failed the identity probe. mnemonic-refugium has no release archive, so the installer does not install it | Build an `mr` at `0.1.0-alpha.4` or newer from its tag and put it on `$PATH`. See [the `mr` tab](#mr-availability). |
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
for this manual, except for `mr`, `mt` and `me`, where it records the newer
`mr-cli-v0.1.0-alpha.7`, `mt-cli-v0.6.0` and `v0.17.0`. The GUI was built
against:

- `mnemonic-toolkit-v0.113.0`
- `descriptor-mnemonic-md-cli-v0.25.0`
- `ms-cli-v0.26.0`
- `mk-cli-v0.21.0`
- `mr-cli-v0.1.0-alpha.4`
- `mt-cli-v0.5.0`
- `v0.16.0` (mnemonic-engrave, for `me`)

The toolkit installer installs these releases, except a newer
`mnemonic`, `md`, `ms`, `mk`, `mt` and `me` (next section) and `mr`, which it does not install. Run each binary with
`--version` to compare. The GUI checks
only before a **Run that carries a secret**: it asks the binary for
`--version` and refuses the Run unless the binary is the expected CLI
at the pinned version or newer. The refusal says why (for example
*"the `ms` this GUI runs is version 0.21.0, older than the pinned ms
0.26.0"*), names the channel this OS's Run uses (private channels on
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

The toolkit installer currently installs six CLI releases newer than this
GUI was built against: `mnemonic-toolkit-v0.116.0` (the GUI's label reads
`Pinned: mnemonic 0.113.0`), `descriptor-mnemonic-md-cli-v0.28.0`
(`Pinned: md 0.25.0`), `ms-cli-v0.28.0` (`Pinned: ms 0.26.0`) and
`mk-cli-v0.24.0` (`Pinned: mk 0.21.0`), `mt-cli-v0.6.0` (`Pinned: mt 0.5.0`)
and mnemonic-engrave `v0.17.0` for `me` (`Pinned: me 0.16.0`). `mnemonic --version`
printing 0.116.0, `md --version` printing 0.28.0, `ms --version` printing
0.28.0, `mk --version` printing 0.24.0, `mt --version` printing 0.6.0 and
`me --version` printing 0.17.0 are expected. Measured with `gui-schema`: the newer releases add flags
which the forms do not show. `mnemonic` adds `--passphrase-exact`
(addresses, bundle, convert, derive-child, silent-payment, slip39 split) and
`--path-exact` (bundle, convert), `--untied` (bundle) and
`--accept-tie-mismatch` (restore); `md` adds
`--accept-coin-type-mismatch` and `--accept-tie-mismatch` (address,
descriptor); `mk` adds `--accept-coin-type-mismatch`,
`--path-exact`, `--tie` and `--untied` (encode, verify) and
`--from-md1-set` (verify), and no longer takes `--policy-id-stub`; and `ms` adds `--passphrase-exact` (derive) and
`--random-phrase` (hashlock); `mt` adds none, and no longer lists the
flags a verb refuses; `me` adds `--accept-coin-type-mismatch` (bundle, sysw
pack) and `--passphrase-exact` (sysw pack). What reads differently in the
output panel:

- **Key cards are now version 1.** A key card names its wallet by a tie,
  four bytes made from the wallet's first scripts and all its keys, or it
  names none. The GUI's `mk` forms still show the policy id stub field,
  which `mk` 0.24.0 refuses: leave it empty. An encode needs the wallet's
  policy card (the md1 field, a card that holds every key), or else run the
  copied command in a terminal with `--tie` or `--untied` added.
- **`me bundle` refuses cards that are no backup** (exit 8, nothing
  written): two or more different md1 cards, md1 and mk1 cards that
  conflict, mk1 cards of both networks, or an md1 card that `md` restores no
  wallet from. Run it once for each md1 card, with that wallet's own mk1
  cards. `me sysw pack` refuses these too when its `--expect` holds
  `descriptor,cosigner`.
- **`me` checks a key's coin type** (exit 8) and refuses a `pass:` record
  with a space at an end. A wallet that really needs either has to run the
  copied command in a terminal with `--accept-coin-type-mismatch` or
  `--passphrase-exact`; the forms have no field for them.
- **`md` and `mk` refuse a key whose origin path is of the other network**
  (exit 8), `md` on the address, descriptor, decompose and encode forms, `mk`
  on the encode and address forms: a mainnet key at a
  path with coin type `1h`, or a test-network key at coin type `0h`. The
  refusal says what to look up first. A wallet that really uses such a path
  needs `--accept-coin-type-mismatch`; the forms have no field for it, so run
  the copied command in a terminal with the flag added.
- **`md` checks a `#checksum` typed after a template**; a wrong one is
  refused.
- **`mk` refuses a path without its hardening marks** on the encode form
  (exit 2): a path that begins with 44, 45, 48, 49, 84, 86 or 87 needs `h`
  or `'` where that standard hardens it. Type the marks. A card that really
  uses such a path needs `--path-exact` in a terminal.
- **`ms derive` refuses a passphrase that begins or ends with a space, a
  tab or a byte-order mark** (exit 8). If those characters are part of the
  passphrase, run the copied command in a terminal with `--passphrase-exact`.
- **`ms hashlock` warns about a typed phrase**: one that people make up can
  be guessed. It names `--random-phrase`, which the form does not show.
- **`md` names every path it fills in**: a `warning:` says which standard
  path was written for a key given without one. Check it against the
  signer.
- **`mt` refuses a multisig with too few signatures** (exit 2), on Encode
  and on Verify against a transaction; 0.5.0 took it.
  Finish signing in the wallet first. A line break in the `--from`, `--to`
  or `--to-label` field is refused (exit 64), and `--group-size 0` too:
  leave the field empty.

- **Verify bundle refuses an `md1` card of another version before its
  check rows**: `error: md1 version 9 is not one this release reads (it
  reads 1)`, exit 2, nothing on stdout. 0.113.0 printed the rows, with
  `md1_decode: fail …` and `result: mismatch`.
- **A `note:` line follows a refusal of an `md1` version.** It says that
  the card is not thereby bad and, for the versions that cards of earlier
  releases show, that `mnemonic` 0.112.0 and `md` 0.24.0 read them. Keep
  the card.
- **The mismatch texts of Verify bundle name the options compared
  with.** The closing `note:` lists the network, scheme or descriptor of
  the run and says to keep the cards. The `md1_xpub_match` and
  `md1_origin_match` details are reworded. Exit codes and the other rows
  are the same.
- **A word that is not in the wordlist is numbered from 1**, by both
  programs. For a wrong twelfth word `ms` 0.26.1 prints `error: unknown
  BIP-39 word: word number 12 is not in the selected wordlist (counted
  from 1; did you pick the right --language?)`; 0.26.0 printed `error:
  unknown BIP-39 word at position 11 (not in selected wordlist; did you
  pick the right --language?)`, counting from 0. `mnemonic seed-xor
  combine` numbers its shares from 1 too (`share number 2`, where 0.113.0
  printed `share at position 1`).
- **`mnemonic` refuses some passphrases** on bundle, convert, addresses,
  derive-child, silent-payment and slip39 split (exit 8, nothing printed):
  one with a space, a tab or a byte-order mark at an end, one with a
  character outside printable ASCII, and one of more than 100 characters.
  Only the first of these has a way on: if the space is part of the
  passphrase, run the copied command in a terminal with
  `--passphrase-exact`.
- **Convert and Bundle refuse a path without its hardening marks** (exit 2):
  a path that begins with 44, 45, 48, 49, 84, 86 or 87 needs `h` or `'` where
  that standard hardens it. Type the marks. A wallet that really uses such a
  path needs `--path-exact` in a terminal.
- **Verify bundle, Bundle and Export wallet refuse a field that they did not
  use.** Beside a descriptor that holds its own keys: a slot (exit 2) and an
  account other than 0 (exit 2). Verify bundle also refuses `--from`,
  `--cosigner` and `--origin` where nothing is a template card (exit 2), and
  beside a descriptor `--threshold` and `--multisig-path-family` (exit 64).
  0.113.0 printed `result: ok` without reading them: if you checked a seed
  that way, check it again with a scheme or an `@N` descriptor.
- **Bundle refuses a key that says otherwise than what is given with it**
  (exit 2, nothing written): the depth, the last path step or the prefix of
  an extended key.
- **Verify bundle has a new row, `mk1_wallet_match`**, one for each key card,
  and a check that did not run reads `not checked: <why>`, not `ok`.
- **Import wallet reads some files as another wallet than before**: a Jade
  setup file with `Sorted: False` keeps its key order, and an Electrum
  wallet takes its script type from its key. If you made cards from such a
  file with 0.113.0, import it again and compare the first address with your
  wallet. A Coldcard file that holds several wallets now asks which one.
- **Restore refuses `--cosigner` without `--md1`** (exit 64).
- **Build descriptor with the `tiered-recovery` scheme gives other
  addresses**: the primary keys are now in `multi`, in the order given.
- **Convert refuses `xpub` or `xprv` to `fingerprint` for a key below the
  master** (exit 2).
- **`mnemonic` has renamed two options**, to `--allow-coin-type-mismatch` and
  `--allow-search-time`. The forms keep the `--accept-…` spellings, which
  still work; a refusal now names the `--allow-…` one. `md`, `mk` and `me`
  keep `--accept-coin-type-mismatch`.
- **Export wallet in the Coldcard format writes the account number of the
  key.** 0.114.0 wrote `"account": 0` for a single-sig key of another
  account; if you made such a file, make it again.
- **Export wallet refuses what it took before**: a Coldcard single-sig key
  whose path is not exactly `purpose'/coin type'/account'` for the script
  type (exit 8), a Coldcard or Jade multisig file with a wallet name that is
  not ASCII (exit 2), and a two-step coin path of the other network such as
  `m/84'/1'` on mainnet (exit 8).
- **Restore refuses `--account` given more than once for a single-sig
  wallet** (exit 64; run it once for each account) and an
  `--expect-wallet-id` of fewer than 4 bytes (exit 8).
- **Verify bundle refuses an own-account maximum where the `md1` is not a
  multisig template card** (exit 64). Use the account field.
- The full list is in the toolkit's `CHANGELOG.md`.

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
