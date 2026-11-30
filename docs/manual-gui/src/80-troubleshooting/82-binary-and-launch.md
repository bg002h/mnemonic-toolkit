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

- `mnemonic-toolkit-v0.105.1`
- `descriptor-mnemonic-md-cli-v0.20.3`
- `ms-cli-v0.20.1`
- `mk-cli-v0.13.0`

The toolkit installer installs newer releases of all four (next
section). Run each binary with
`--version` to compare. The GUI checks only before a **Run that
carries a secret**: it asks the binary for `--version` and refuses the
Run unless the binary is the expected CLI at the pinned version or
newer. The refusal says why (for example *"the `ms` this GUI runs is
version 0.19.0, older than the pinned ms 0.20.1"*), names the channel
this OS's Run uses (private channels on Linux; the command line with
`--allow-argv-secret` on macOS and Windows), warns that the copied
command (Copy buttons) is not safe with that binary either, and asks
you to install the pinned version or newer so that it is the one found
first on the search path. A Run with no secret is not checked. The
GUI's secret channels were measured against exactly these binaries, so
an older release can misread or refuse the channel spellings the GUI
writes (for example `ms derive --passphrase @env:…` before `ms`
0.20); below `mnemonic` 0.104.0 even the macOS/Windows interim path
fails (older releases reject its `--allow-argv-secret`). See
[Version pinning](#version-pinning). Re-run the toolkit installer to
put its releases in place; the next section lists the four it installs
newer than these.

## When the installer is ahead of the GUI {#installer-ahead}

The toolkit installer currently installs four CLI releases newer than
this GUI was built against: `mnemonic-toolkit-v0.108.0` (the GUI's label
reads `Pinned: mnemonic 0.105.1`), `descriptor-mnemonic-md-cli-v0.22.1`
(label `Pinned: md 0.20.3`), `ms-cli-v0.22.0` (label
`Pinned: ms 0.20.1`) and `mk-cli-v0.18.0` (label `Pinned: mk 0.13.0`).
The forms run unchanged except these. On the `mk encode` form, the
`--separator` dropdown's `hyphen` and `comma` are now refused (see
below), so choose `space`. On the `md encode`, `md descriptor --emit
md1`, `ms encode` and `mk encode` forms, this GUI does not send
`--group-size 5` (its shown default), and these CLI releases print the
unbroken string unless `--group-size` is given: to print groups of
five, run the CLI with `--group-size 5`. On the `bundle`,
`verify-bundle`, `export-wallet`, `restore`, `convert`,
`derive-child` and `xpub-search path-of-xpub` forms, some inputs now
give a different wallet, a refusal or a different exit code; the
`mnemonic` list below names each one and what to do. Where an error or
a suggested command names `--scheme`, fill in the form's `--template`
field: `--scheme` is the new name of that flag, and these releases
still accept the `--template` this GUI sends. This `mnemonic` refuses
a secret typed on the command line at exit 8, now also for five more
flags (`ms-shares combine --share`, `slip39 combine --share`,
`seed-xor combine --share`, `import-wallet --ms1`, `verify-bundle
--ms1`), but no form is affected: the GUI sends each secret over a
private channel (`-` or `@env:`) or, on an OS without one, adds
`--allow-argv-secret` itself. `mnemonic --version`, `md --version`,
`ms --version` and `mk --version` printing the newer versions is
expected.

**Exit codes change at the constellation cutover.** From the first
release of each CLI whose root `--help` ends with the exit-code legend
(`Exit status: 0 = done, …`), every CLI exits with the constellation
codes: 0 done; 64 a bad command line (nothing ran);
101 an internal error; 130 stopped by the operator; otherwise a sum of
1 (a check said no), 2 (an input is invalid), 4 (verify the result
before trusting it), 8 (refused), 16 (a correction was applied) and 32
(a file, device or helper failed). All four CLIs the installer installs
use these codes. A `repair` that corrected a card now exits 16 or 20,
not 5 or 4; a mismatch is 1, not 4; a secret typed on the command line
is 8 in every CLI, where it was 2 in `mnemonic`, 1 in `ms`, 64 in `mk`
and 3 in `me`. This GUI's output panel does not read the legend: it
labels exit 4 `VERIFY-ME` and exit 5 `Repair Applied`, the older
releases' meanings, and shows every other code as `exit: N`. Read the
code with the legend instead: 4 still means verify the result before
trusting it, but 5 now means a check said no and the result needs
verifying (1 + 4), not a repair, and a repaired card shows `exit: 16`
or `exit: 20`. The codes quoted for older releases on this page are
those releases' own. The user manual's exit-code appendix has the full
table.

**mnemonic-gui's own exit codes.** This GUI release does not use the
constellation codes for itself. It exits 0 for `--help` or
`--version`, 2 for a bad command line, and 1 when it cannot start, for
example with no display, after printing `Error: WinitEventLoop(…)`.
Its `--help` ends with the option list, not an exit-code legend.

Outputs differ, mostly on invalid or unusual input or on the recovery
line of a card, and `md encode`, `ms encode` and `mk encode` now print
each string once, on stdout. Two `mnemonic` cases below give a
different wallet for the same form input (`bundle` with `--descriptor`,
seed slots and no `@N.path=`, and `restore` with `--origin`), and a
third (a template `@N.xpub=` slot with no `@N.path=`) is now refused
where it wrote a wrong origin. First `mnemonic`, twenty-two outputs:

- **`bundle` with `--import-json`, and `export-wallet` with
  `--from-import-json`.** An envelope whose parts disagree is now
  refused (exit 2, nothing on stdout, so the output panel shows only the
  error), where it printed wrong cards or wrong wallet files at exit 0.
  An envelope that `import-wallet --json` wrote still passes. If one is
  refused, run `import-wallet` again on the same wallet file to make a
  new one.
- **`bundle`.** For a descriptor that is not a plain k-of-n (a
  timelocked inheritance, a decaying or nested policy, a taproot
  descriptor with several leaves), the card no longer prints
  `# Threshold: K of N`; its recovery line reads `# Recovery: general
  policy, not k-of-n (the md1 policy decides which key sets can spend);
  keep all N signing keys, …`. A plain k-of-n descriptor and every
  multisig template print both lines as before. In `--json`,
  `multisig.threshold` is `null` for such a policy.
- **`bundle` with `--import-json` and `--threshold`.** The
  `--threshold` field no longer sets K: the card takes K from the
  envelope's descriptor, so `--threshold 1` on a 2-of-3 envelope prints
  `# Threshold: 2 of 3`, where it printed `1 of 3`.
- **`bundle` with `--descriptor`, seed slots and no `@N.path=`.** The
  toolkit now picks a different origin for some descriptors, so the
  cards hold different xpubs and a different wallet: a
  `tr(@0,sortedmulti_a(…))` gets `m/87'/<coin>'/0'` (it got
  `m/48'/<coin>'/0'/3'`), an `sh(sortedmulti(…))` gets
  `m/87'/<coin>'/0'` (it got `m/48'/<coin>'/0'/1'`), and a
  `wsh(sortedmulti(…))` gets `m/48'/<coin>'/0'/2'` (it got the master,
  shown as `(no path)`). The form's own banner still says
  `m/48'/coin'/acct'/2'`; the run's `warning: no origin was given for
  @0,…; the toolkit chose …` names the real one, and the run exits 4
  (`VERIFY-ME`). To make or check cards made before, add one
  `@N.path=` slot per cosigner with the origin the old cards show (`m`
  for `(no path)`); `verify-bundle` of the old cards then passes.
- **`bundle` with a multisig `--template` and seed slots.** The cards
  are the same, but the run exits 4 (`VERIFY-ME`) with `warning:
  --multisig-path-family was not given, so the toolkit chose BIP-87
  (m/87'/<coin>'/0')…`; set the form's `--multisig-path-family` field
  to `bip87` to state it. On signet or testnet, seed runs also print
  `warning: This rehearsal used your real seeds…`.
- **`export-wallet` and `bundle` with a multisig `--template` and an
  `@N.xpub=` slot with no `@N.path=`.** When the xpub's own header (its
  depth and child number) does not match the template's default origin,
  for example a BIP-48 `…/2'` xpub under the default `m/87'/<coin>'/0'`,
  the run is refused (exit 2; the error says no `@0.path=` was given
  and the default origin `m/87'/1'/0'` does not match the xpub's own
  header), where it wrote that wrong origin into the wallet file or
  cards at exit 0. Add the key's real origin as `@N.path=m/…`.
- **`bundle` and `verify-bundle` with placeholders out of order** (for
  example `@1` before `@0`). A matching set now passes (exit 0, `result:
  ok`), where it failed the `mk1_xpub_binding` check at exit 4. A real
  mismatch exits 1 (`exit: 1`, no `VERIFY-ME` badge); a repeated key is
  exit 2.
- **`bundle` with a multipath `<0;0>`.** Refused (exit 2; the error
  says the multipath repeats the value 0, which BIP-389 forbids),
  where it made cards at exit 0. Use `<0;1>`.
- **`bundle` with an `@N.wif=` slot and a `--template`.** Refused
  (exit 2, `error: --slot @0.wif is refused: a WIF is a single private
  key with no chain code, …`), where it failed at exit 1 with `invalid
  base58` on a valid WIF. Use a seed phrase, xprv or xpub slot.
- **`export-wallet` with `--format sparrow`, and `restore --md1` with
  `--format sparrow`, for a taproot script-path wallet** (a
  `tr-sortedmulti-a` template or a `tr(…)` descriptor with leaves).
  Refused (exit 2, `error: --format sparrow cannot hold this wallet:
  Sparrow imports taproot (P2TR) only as a single-signature key-path
  wallet …`), where the template printed a Sparrow file at exit 0. Use
  `--format bitcoin-core` or `--format descriptor`.
- **`export-wallet` with `--format coldcard` or `--format jade` for a
  taproot template.** Still refused, now at exit 2. The Coldcard
  message no longer suggests `--format sparrow` and adds `For a
  Coldcard running Edge firmware, use --format coldcard-edge.`; this
  GUI's dropdown has no `coldcard-edge`, so run the CLI for it.
- **`export-wallet` with `--format sparrow` and `--descriptor`.**
  Refused at exit 64 (it was exit 1); the message says it needs
  `--scheme`, which is the form's `--template`.
- **`export-wallet` with `--format bip388`.** A descriptor whose
  taproot internal key is a literal key (a NUMS point) is refused
  (exit 2, `error: --format bip388 cannot express the literal key …`),
  where it printed at exit 0; use `--format descriptor` or `--format
  bitcoin-core`. A key whose master fingerprint is `00000000` now adds
  `warning: key [00000000/…] has master fingerprint 00000000; a signer
  that checks key origins may refuse this wallet or fail to sign. …`;
  give the key's real fingerprint.
- **`export-wallet` and `convert` with `--network mainnet` and test
  keys or a test coin type.** `tpub` keys under `--network mainnet`
  (`error: network mismatch: keys @0, @1 and @2 are test-network keys
  (tpub), but --network is mainnet. Nothing was written. …`), or a
  `--path` with coin type `1'` under mainnet, are refused at exit 8,
  where they printed at exit 0. Set `--network` to the keys' network.
  The override the message names, `--accept-coin-type-mismatch`, is
  not on this GUI's form. A signet or testnet run whose input names no
  network now prints `warning: this run is on signet, a test network,
  because --network says so; …`.
- **`restore` with `--origin` and a single-key `--template`.** The
  `--origin` now sets the account: `--template bip84 --origin
  m/84'/1'/5'` prints the account-5 wallet, where it printed account 0
  and ignored `--origin`. Clear `--origin` to get account 0.
- **`restore --md1` of a taproot policy whose internal key is a
  cosigner** (`tr(@0,sortedmulti_a(2,@1,@2))`). The header reads
  `miniscript policy restore (3 cosigners)` with `note: cosigner @0 is
  the internal key: it can spend alone by key path (general policy,
  not k-of-n).`, where it read `2-of-3 multisig restore`; in `--json`,
  `threshold` is `null` and each key gains `"origin_source":"card"`.
- **`restore` with `--format` and no `--template`.** Refused at
  exit 64 (it was exit 2); the message names `--scheme`, the form's
  `--template`.
- **`convert` with `--account` and no target that uses it** (for
  example `--from xpub=`). Refused at exit 64 (`error: --account is not
  used by any requested --to target …; drop --account.`), where it was
  ignored at exit 0. Clear `--account`.
- **`derive-child` with `--from xprv=` of a key that is not a master
  key.** Refused (exit 2; the error gives the key's depth and says it
  is not a master key (depth 0)), where it printed a child at exit 0.
  Give the master xprv or the seed phrase.
- **`build-descriptor`.** `--older` above 65535 is refused (exit 2),
  and `--allow repeated-keys` with `--format bip388` is refused
  (exit 2); both printed at exit 0. Valid input prints the same
  descriptor and JSON.
- **`import-wallet` and `inspect`.** A Coldcard file with a repeated
  `Policy:` line is refused (exit 2; the error names the line of the
  repeated `Policy:` header), where it imported at exit 0.
  `inspect --md1` of a string with a
  character outside the codex32 alphabet names it (`character 'š' not
  in codex32 alphabet`, exit 2), where it reported a BCH checksum
  failure at exit 1.
- **`xpub-search` and `word-card --decode`.** `path-of-xpub` searches
  161 candidate paths by default, where it searched 140, and a window
  past account 2^31 − 1 (`--min-account` plus `--number-of-accounts`)
  is refused at exit 64, where it crashed at exit 101.
  `passphrase-of-xpub --json` reports `matched_candidate_line` but no
  longer prints `matched_passphrase`. `word-card --decode` now reads a
  plate whose last or second-to-last word was mis-copied (exit 0,
  `truncated: false`), where it refused it (exit 2) or reported
  `truncated: true`.

Then `ms`, eight outputs:

- **`ms encode`.** The stderr `engraving card:` line (the ms1 in
  groups of five) is gone; stdout still carries the unbroken ms1 once.
  A `--group-size` other than `0` or `5` now groups stdout instead.
  `--no-engraving-card` still drops the word count, language and
  passphrase lines.
- **`ms hashlock` with `--out` or `--json`.** The stderr card no longer
  prints the preimage: its `preimage (ms1):` and `preimage (hex):`
  lines (and, under `--json`, `record (phrase):`) say where it is, and
  its first line says where the preimage is instead of `THIS CARD
  CARRIES THE PREIMAGE`. Without `--out` or `--json` the card is
  unchanged.
- **`--in` and `--out` beside `--allow-argv-secret`** (the path this
  GUI takes on macOS and Windows). A file name of 32 to 64 hex
  characters, or one shaped like an ms1 string, is now read or written
  as named, where it was taken for a secret and replaced by `-` (so
  `--out` wrote a file named `-`).
- **`ms inspect`.** A share at share index `s` (the secret itself,
  which `ms combine` refuses) now reads `FAIL: would NOT combine`,
  where it read `OK: K-of-N share (would combine: …)`. A mnem string
  whose language code `ms decode` refuses now reads `FAIL: would NOT
  decode v0.1`, where it read `OK: would decode v0.2`.
- **`ms combine`.** For a hashlock preimage share set, `--to entropy`
  now prints the 64-hex preimage (with a `warning:` line that it is a
  preimage, not seed entropy) and `--to ms1` prints the `hash` plate
  string; both used to print the preimage record, which `--to phrase`
  (the default) still prints.
- **`ms repair`.** A character outside the codex32 alphabet is now
  named (`error: invalid character 'b' (not in codex32 alphabet)`),
  where it used to be reported as a string-length error.
- **`ms split` with `--out`.** A file that already exists (a
  directory, a symlink or `/dev/null` too) is now refused before the
  secret is read (exit 64, nothing written, the file left as it was):
  `error: --out shares.txt already exists; a new share set will not
  overwrite it (choose another file, or move the old one first)`,
  where it was overwritten at exit 0. Choose a new file name.
- **`ms decode`, `ms derive`, `ms hashlock` and `ms repair`.** An ms1
  whose tag is reserved for a later format (`seed`, for example) still
  exits 3 with nothing on stdout, and now prints `error: tag "seed"
  reserved-not-emitted in v0.1; deferred to v0.2+` on stderr, where
  the output panel showed nothing. With `--json` the output is
  unchanged. Since mnemonic-secret PR #52, `ms verify` behaves the same
  way: it no longer prints `OK: valid future format (v0.2+, tag seed)`,
  and the refusal now reads `error: tag "seed" is planned but not yet
  supported by this ms (no seed or xprv card can be read yet); nothing
  was checked`, exit 3.

Then `mk`, six outputs:

- **`mk encode`.** stdout carries each unbroken string once, one per
  line, where it carried them in groups of five (with a blank line
  between `--keys` cards); nothing repeats them on stderr. A
  `--group-size` other than `0` or `5` now groups stdout. With `--keys`
  and two or more cards, stderr names each card's lines (`card <i> of
  <n>: lines <a>-<b>`). With `--json`, the card also names its
  `origin_fingerprint` and `origin_path`.
- **`mk encode` with `--separator`.** `hyphen` and `comma` (and the
  literals `-` and `,`) are now refused (exit 64), with a message
  naming `--separator space`.
- **A chunked card.** `mk inspect` now ends with a
  `chunk_set_id: <id> (stamped)` line.
- **A card that error correction repaired.** `mk decode` and
  `mk verify` now print a stderr `note: BCH error-correction repaired
  this card while decoding -- chunk <i>: <n> correction(s). …` that
  names `mk repair`, and `mk decode` then exits 16 (a correction was
  applied), where it exited 0; stdout is unchanged.
- **`mk verify` with several stubs.** `--policy-id-stub` (or
  `--from-md1`) values given in another order than the card's now
  pass (exit 0, with a stderr note), where they failed at exit 4.
- **`mk address` on a multisig cosigner card.** Still refused
  (exit 64); the message now says to derive the wallet's addresses
  with `md address <MD1>... --from-mk1-file FILE`, where it pointed at
  `mnemonic verify-bundle`.

Last `md`, ten outputs:

- **`md encode` and `md descriptor --emit md1`.** The grouped copy of
  each md1 string on stderr, and its `group size:` and `separator:`
  lines, are gone; stdout still carries each unbroken string once. A
  `--group-size` other than `0` or `5` now groups stdout instead.
  `chunk-set-id:` stays on stderr. With `--out`, the file holds exactly
  what stdout would.
- **`md decompose`.** `--emit commands` prints a mint route only after
  proving that it mints the input's wallet; a route it cannot prove is
  withheld with one line, and when no route does, the command refuses
  (exit 1). `--emit template` and `--emit all` now refuse a descriptor
  whose key use-site an md1 card cannot hold (a fixed step such as
  `/0/*`, or none), where they printed a template that minted a
  different wallet.
- **`md descriptor --verify-against`.** A template that numbers its
  slots out of first-occurrence order no longer reports its own fresh
  card as `NOT spend-equal`.
- **`md encode`.** `--fingerprint` takes hex digits only: `@0=+f+f+f+f`
  is now refused (`md: --fingerprint @0: invalid hex byte: +f`) where
  it was read as a fingerprint. A multipath alternative of 2^31 or more
  is now refused as hardened (`md: template parse error: …`, naming
  the alternative as hardened), where the error was a `md: codec error:`
  saying the value 2147483648 exceeds the single-extension range.
  With `--policy-id-fingerprint`, the `policy-id-fingerprint: 0x…` line
  now goes to stderr, so stdout carries only the md1 string(s).
- **`md encode --json`.** `older(65536)` is now refused with `md: codec
  error: older(65536) is not what consensus enforces: …`, where it
  printed a card that locks for 0 blocks. A card that needs several
  chunks now prints `chunk_set_id` and `chunks`, where it failed with
  `md: codec error: payload is N data symbols; the codex32 regular
  code caps single strings at 80 …`.
- **`md inspect`.** A card that carries keys now ends with the stderr
  note `note: stdout is watch-only — public keys only, cannot spend`,
  where it read `note: stdout is a keyless descriptor template (no
  keys)`.
- **`md decode`.** A single key at its canonical origin, on a card that
  carries no fingerprint for it (for example `wpkh` at `m/84'/0'/0'`
  minted without `--fingerprint`), no longer prints the stderr note
  `key origins carried by this card …` and its `--path` hint. A card
  that carries the fingerprint still prints both.
- **`md compile`, and `md encode` with `--from-policy`.** A policy that
  nests more than 8 `or`s (for `--context tap`, inside one taproot
  leaf) is now refused at exit 1 with a message naming the
  `thresh(1,...)` rewrite, where it compiled in a time that doubles
  with each further `or`.
- **`md address` and `md descriptor` with `--from-mk1` or
  `--from-mk1-file`.** An mk1 card whose xpub is of the other network
  kind than `--network` is now refused (exit 1, naming the card and the
  `--network` to re-run with: `md: seating refused: --from-mk1 card
  <id>: its xpub is a testnet key, but --network says mainnet. …`),
  where an address of the wrong network printed at exit 0. A testnet
  card set needs `--network testnet`, `signet` or `regtest`.
- **`md encode` of a concrete descriptor.** The remedy lines it
  prints now run as printed: the `md decompose` lines carry
  `--network <testnet|signet|regtest>` when every key is a `tpub`; no
  `md decompose` line is printed when a key is in another spelling
  than `xpub`/`tpub` (the message says to export the descriptor again
  with xpub or tpub keys); and only the `--emit template` line is
  printed when a key carries no `[fingerprint/path]` origin. A key
  whose origin is a fingerprint alone (`[fingerprint]xpub…`) is treated
  like one with no origin, and when `md decompose` would refuse the
  descriptor or print no template for it, no `md decompose` line is
  printed and the message quotes its refusal.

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
