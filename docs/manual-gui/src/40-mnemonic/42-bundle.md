# `mnemonic bundle` {#mnemonic-bundle}

Synthesise a 3-card engraving bundle (`ms1` + `mk1` + `md1`) from
a master BIP-39 phrase or other secret-bearing seed input. This is
the headline subcommand of the `mnemonic` tab and the entry point
for every fresh wallet the constellation handles. Inputs flow
through the `--slot` repeating flag (one occurrence per (slot,
subkey) tuple); outputs are the three engravable card strings on
stdout, with an optional human-readable engraving-card panel on
stderr and an optional JSON envelope when `--json` is set.

:::danger
The worked examples in this chapter use the canonical all-`abandon`
BIP-39 test vector. **Never engrave or fund** a wallet derived
from this phrase — chain watchers have swept it continuously since
2017. The literal secret — including a BIP-39 phrase on the slot editor's
secret-bearing rows — is never drawn in the Preview or the run-confirm modal: on Linux each goes to
`mnemonic` privately and the run-confirm modal shows only a reference
(`--slot @0.phrase=-`, or `@fd:3` and so on for a second secret); on macOS and Windows the field is disabled (see [§14 Defense 2](#secret-handling) for the exact
masking semantics and the residual flag-name exposure). The
cold/airgapped operational practice remains good hygiene for every
secret-bearing invocation under this subcommand, even though it is no
longer the load-bearing element of the on-screen security model.
:::

> **GUI form:** see [GUI Forms › mnemonic › bundle](#gui-form-mnemonic-bundle).
>
> **Output:** the output pane masks this verb's stdout, every run, until you tick **reveal** (see [Masked output](#secret-output-masking)); **Clear result** drops it.

On Linux the form also has a box that makes a whole single-key wallet in
one step: see [Make the wallet](#one-click-wallet).

## Outline {#mnemonic-bundle-outline}

- [`--group-size`](#mnemonic-bundle-group-size) — mstring display grouping width (default 0 = unbroken; `5` for engraving blocks)
- [`--separator`](#mnemonic-bundle-separator) — grouping separator for `--group-size` (default `space`)
- [`--network`](#mnemonic-bundle-network) — Bitcoin network for derivations + address encoding (required; no preset: choose one)
- [`--scheme`](#mnemonic-bundle-scheme) — named wallet scheme (required unless `--descriptor*`)
- [`--descriptor`](#mnemonic-bundle-descriptor) — user-supplied BIP-388 descriptor (XOR with `--descriptor-file`)
- [`--descriptor-file`](#mnemonic-bundle-descriptor-file) — descriptor read from a single-line UTF-8 file
- [`--import-json`](#mnemonic-bundle-import-json) — synthesize a bundle from an `import-wallet --json` envelope
- [`--import-json-index`](#mnemonic-bundle-import-json-index) — pick one entry from a multi-entry import envelope
- [`--language`](#mnemonic-bundle-language) — BIP-39 wordlist (default `english`)
- [`--passphrase`](#mnemonic-bundle-passphrase) — BIP-39 mnemonic-extension passphrase (XOR with `--passphrase-stdin`)
- [`--passphrase-stdin`](#mnemonic-bundle-passphrase-stdin) — read `--passphrase` from stdin (raw, NULL-byte preserving)
- [`--passphrase-exact`](#mnemonic-bundle-passphrase-exact) — keep a space at an end of the passphrase
- [`--account`](#mnemonic-bundle-account) — BIP-32 account index (default 0; with a descriptor, refused for canonical `@i` shapes; the GUI pins it to 0)
- [`--json`](#mnemonic-bundle-json) — emit envelope JSON (`ms1`/`mk1`/`md1` + metadata)
- [`--no-engraving-card`](#mnemonic-bundle-no-engraving-card) — suppress the human-readable engraving-card panel
- [`--multisig-path-family`](#mnemonic-bundle-multisig-path-family) — `bip48` or `bip87` (no preset: choose one for a multisig scheme)
- [`--md1-form`](#mnemonic-bundle-md1-form) — what the `md1` encodes: `policy` (keyed) or `template` (keyless)
- [`--privacy-preserving`](#mnemonic-bundle-privacy-preserving) — suppress master fingerprint from `mk1` + engraving card
- [`--self-check`](#mnemonic-bundle-self-check) — re-parse the emitted bundle and verify round-trip
- [`--untied`](#mnemonic-bundle-untied) — make shorter key cards that name no wallet
- [`--path-exact`](#mnemonic-bundle-path-exact) — take a path without its hardening marks
- [`--threshold`](#mnemonic-bundle-threshold) — multisig threshold K (1 ≤ K ≤ N ≤ 16)
- [`--slot`](#mnemonic-bundle-slot) — repeating; `@N.<subkey>=<value>` (the input grammar; rendered by the slot editor)

## `--group-size` {#mnemonic-bundle-group-size}

mstring display grouping. Inserts a separator every N characters in
the emitted `ms1` / `mk1` / `md1` card strings to make them easier to
engrave and read aloud during verification. `0` = unbroken (single
dense line), the default since toolkit 0.104.0; set `5` for the
five-character blocks you engrave. **Display only** — the `--json` envelope and
the forensic strings `verify-bundle` consumes always stay unbroken, so
grouping never changes the wire payload. The same flag (with
`--separator`) is also accepted on [`convert`](#mnemonic-convert-group-size)
when emitting an `ms1` / `mk1` card.

The GUI renders this as a Number widget (range 0..); no `?` help-icon
(Number widgets are not in the help-icon class).

## `--separator` {#mnemonic-bundle-separator}

The grouping separator inserted by `--group-size`. Default `space`.
Dropdown with one value; the GUI renders this flag with a `?`
help-icon deep-linking here.
Only `space` is offered: `mnemonic` retired `hyphen` and `comma`, and
the CLI refuses them for new cards. Intake still strips any separator,
so an already-engraved hyphen- or comma-grouped card still re-ingests.

### Outline {#mnemonic-bundle-separator-outline}

- [`space`](#mnemonic-bundle-separator-space)

### `space` {#mnemonic-bundle-separator-space}

Group with an ASCII space (U+0020). Default. The dense,
read-aloud-friendly grouping used by the engraving panel.

## `--network` {#mnemonic-bundle-network}

The Bitcoin network the bundle targets. Required. There is no
preset: the list starts at `(choose)`, Run stays off with
`Choose the network first.` until you choose one, and the chosen
network always stands in the command, `--network mainnet` included.
Determines BIP-32 chain coin-type (0 for mainnet; 1 for testnet /
signet / regtest), the address HRP / version bytes embedded in the
emitted descriptor, and the BCH-code variant the cards encode. The
GUI renders this flag as a Dropdown widget; the `?` help-icon
deep-links here.

### Outline {#mnemonic-bundle-network-outline}

- [`mainnet`](#mnemonic-bundle-network-mainnet)
- [`testnet`](#mnemonic-bundle-network-testnet)
- [`signet`](#mnemonic-bundle-network-signet)
- [`regtest`](#mnemonic-bundle-network-regtest)

### `mainnet` {#mnemonic-bundle-network-mainnet}

Production Bitcoin mainnet. BIP-44 coin-type 0 (`m/.../0'/.../`).
Address HRP `bc1` for SegWit; version 0x00 for P2PKH. Use this
for any wallet that will hold real funds.

### `testnet` {#mnemonic-bundle-network-testnet}

The legacy public test network. BIP-44 coin-type 1. Address HRP
`tb1`. Funds are valueless. Note: most production-track tooling
has migrated to `signet`; testnet remains for compatibility
testing only.

### `signet` {#mnemonic-bundle-network-signet}

The signature-secured test network (Bitcoin Core's preferred
post-2021 testnet). Coin-type 1. HRP `tb1`. Funds are valueless;
the signet-faucet at `https://signet.bc-2.jp/` is the canonical
way to acquire test sats.

### `regtest` {#mnemonic-bundle-network-regtest}

A locally-controlled regression-test network. Coin-type 1. HRP
`bcrt1`. Funds exist only on the local node (typically
`bitcoind -regtest` or Polar). Use for offline integration tests
that need a controllable chain.

## `--scheme` {#mnemonic-bundle-scheme}

The named wallet scheme the bundle materialises. Marked
**required** by the conditional-visibility engine unless
`--descriptor` or `--descriptor-file` is set; clap-level
`required_unless_present_any` enforces the same constraint.
The GUI Dropdown widget renders this flag with a `?` help-icon.

There is no preset scheme. Without a descriptor or an import
envelope, Run stays off with `Choose the wallet's scheme first.`
until you choose one. A descriptor, typed or read from a file, stands
in for the scheme: the scheme is then switched off and not sent.

The 10 templates split into two families: 4 single-sig (`bip44`,
`bip49`, `bip84`, `bip86`) and 6 multisig (`wsh-multi` /
`wsh-sortedmulti` for legacy P2WSH multisig; `sh-wsh-multi` /
`sh-wsh-sortedmulti` for nested P2SH-P2WSH multisig; `tr-multi-a`
/ `tr-sortedmulti-a` for Taproot multisig). For multisig
templates, `--threshold` and the `--slot` editor's per-cosigner
rows become required.

### Outline {#mnemonic-bundle-scheme-outline}

- [`bip44`](#mnemonic-bundle-scheme-bip44)
- [`bip49`](#mnemonic-bundle-scheme-bip49)
- [`bip84`](#mnemonic-bundle-scheme-bip84)
- [`bip86`](#mnemonic-bundle-scheme-bip86)
- [`wsh-multi`](#mnemonic-bundle-scheme-wsh-multi)
- [`wsh-sortedmulti`](#mnemonic-bundle-scheme-wsh-sortedmulti)
- [`sh-wsh-multi`](#mnemonic-bundle-scheme-sh-wsh-multi)
- [`sh-wsh-sortedmulti`](#mnemonic-bundle-scheme-sh-wsh-sortedmulti)
- [`tr-multi-a`](#mnemonic-bundle-scheme-tr-multi-a)
- [`tr-sortedmulti-a`](#mnemonic-bundle-scheme-tr-sortedmulti-a)

### `bip44` {#mnemonic-bundle-scheme-bip44}

Legacy P2PKH single-sig (`m/44'/<coin>'/<account>'/...`). Address
prefix `1` on mainnet. Used for compatibility with very old wallet
software; new wallets should prefer `bip84` (native SegWit) for
lower fees.

### `bip49` {#mnemonic-bundle-scheme-bip49}

Nested P2SH-P2WPKH single-sig (`m/49'/<coin>'/<account>'/...`).
Address prefix `3` on mainnet. SegWit benefits with backwards
compatibility to non-SegWit-aware wallets.

### `bip84` {#mnemonic-bundle-scheme-bip84}

Native SegWit P2WPKH single-sig (`m/84'/<coin>'/<account>'/...`).
Address prefix `bc1q` on mainnet. The current default for most
single-sig wallets; lowest fee, modern address format.

### `bip86` {#mnemonic-bundle-scheme-bip86}

Taproot single-sig P2TR (`m/86'/<coin>'/<account>'/...`). Address
prefix `bc1p` on mainnet. Privacy-preserving (key-path spends
indistinguishable from script-path spends to outside observers);
cooperative-spend-only at the GUI level (no scripts beyond the
internal-key path).

### `wsh-multi` {#mnemonic-bundle-scheme-wsh-multi}

Native P2WSH multisig with a *strict-order* `multi(...)`
descriptor. Cosigner order is fixed by `--slot` index. Used when
script reproduction across implementations must be deterministic
relative to a known cosigner ordering.

### `wsh-sortedmulti` {#mnemonic-bundle-scheme-wsh-sortedmulti}

Native P2WSH multisig with `sortedmulti(...)`. Cosigner pubkeys
are lexicographically sorted at script-construction time, so
cosigner ordering at backup time is irrelevant for spending. The
preferred multisig variant for human-engraved backups; recovery
does not require remembering slot order.

### `sh-wsh-multi` {#mnemonic-bundle-scheme-sh-wsh-multi}

Nested P2SH-P2WSH multisig with strict-order `multi(...)`. Use
for backwards compatibility with cosigner wallets that don't
emit native-SegWit multisig descriptors. Strictly higher fees
than `wsh-multi`.

### `sh-wsh-sortedmulti` {#mnemonic-bundle-scheme-sh-wsh-sortedmulti}

Nested P2SH-P2WSH multisig with `sortedmulti(...)`. The legacy
backwards-compatible variant of `wsh-sortedmulti`.

### `tr-multi-a` {#mnemonic-bundle-scheme-tr-multi-a}

Taproot multisig with `multi_a(...)`: every spend shows the script
and its keys (the internal key is a NUMS point nobody can sign for).

### `tr-sortedmulti-a` {#mnemonic-bundle-scheme-tr-sortedmulti-a}

Taproot multisig with `sortedmulti_a(...)`. The order-agnostic
variant of `tr-multi-a`; preferred for human-engraved backups
where cosigner slot-ordering may drift.

## `--descriptor` {#mnemonic-bundle-descriptor}

A user-supplied BIP-388 descriptor string. Mutually-required-one-of
with `--scheme` (and clap-level conflicts with both `--scheme`
and `--descriptor-file`). When used, the conditional-visibility
engine disables `--descriptor-file`. Several other flags become
refused under descriptor-mode: `--threshold` and
`--multisig-path-family` are not permitted because the descriptor
itself fully specifies them. A descriptor that holds its own keys
refuses every `--slot` and a non-zero `--account` (exit 2). With `@i`
places, a non-zero `--account` is refused only for a canonical shape (see [`--account`](#mnemonic-bundle-account));
the GUI pins `--account` to `0` whenever `--descriptor` is set, so the
form never sends one.

For a descriptor that holds its own keys, stderr has a `note:`: nothing in it
proves who made it, and a fingerprint proves no key. Compare what the note names
before the wallet receives coins. `--descriptor-file` prints it too.

The GUI renders this flag as a plain Text widget with no `?`
help-icon (per [§33 Option C placement](#help-icons-and-deep-links-into-this-manual)
— Text fields rely on their hover tooltip).

## `--descriptor-file` {#mnemonic-bundle-descriptor-file}

Path to a single-line UTF-8 file containing the descriptor.
Tolerates a trailing newline. XOR with `--descriptor` (the GUI
disables one when the other has a value). Useful for descriptors
that exceed shell-quote-friendly length, or for sharing
descriptors via filesystem rather than copy-paste.

While a descriptor file is given, the form switches `--scheme`,
`--threshold` and `--multisig-path-family` off and sends none of
them; the tool refuses the file with any of the three.

The GUI renders this flag as a Path widget: a text field that
accepts a filesystem path string, with a **Browse…** button beside it
that opens the OS open dialog and writes the chosen path into the field.
No `?` help-icon.

## `--import-json` {#mnemonic-bundle-import-json}

Synthesize a bundle from an [`import-wallet --json`](#mnemonic-import-wallet-json)
envelope instead of from `--scheme` / `--descriptor`. The envelope's
`bundle.descriptor` carries the descriptor and the `bundle.mk1` chunks
decode to per-cosigner xpubs + fingerprints + paths. Mutually exclusive
with `--scheme`, `--descriptor`, and `--descriptor-file` (the
conditional-visibility engine disables those when this has a value).
A seed overlay (`--slot @N.phrase=`) applies to slots where the
envelope's `ms1[N] == ""` (watch-only); supplying an overlay for an
already-seeded slot is `BadInput`. `--threshold` and a non-zero
`--account` are refused: the envelope states them.

Stderr says in a `note:` what to compare before the wallet receives coins, as
[`import-wallet`](#iw-what-to-compare) does.

Two value shapes: a filesystem path or `-` (stdin). The GUI renders
this as a Path widget; `stdio_sentinel: true` (accepts `-`).

## `--import-json-index` {#mnemonic-bundle-import-json-index}

Pick a specific entry from a multi-entry envelope array (e.g. a Bitcoin
Core `listdescriptors` export with multiple descriptors). Required when
the envelope has more than one entry; an out-of-range index is
`BadInput` (exit 2). The GUI renders this as a Number widget; no `?`
help-icon.

## `--language` {#mnemonic-bundle-language}

The BIP-39 wordlist used to interpret any phrase passed via
`--slot @N.phrase=<value>`. Optional; defaults to `english`. Same
10 allowed values as in [`mnemonic final-word
--language`](#mnemonic-final-word-language); the cross-tab
naming convention applies (`simplifiedchinese` etc., no hyphen
— compare `ms encode --language chinese-simplified`).

### Outline {#mnemonic-bundle-language-outline}

- [`english`](#mnemonic-bundle-language-english)
- [`simplifiedchinese`](#mnemonic-bundle-language-simplifiedchinese)
- [`traditionalchinese`](#mnemonic-bundle-language-traditionalchinese)
- [`czech`](#mnemonic-bundle-language-czech)
- [`french`](#mnemonic-bundle-language-french)
- [`italian`](#mnemonic-bundle-language-italian)
- [`japanese`](#mnemonic-bundle-language-japanese)
- [`korean`](#mnemonic-bundle-language-korean)
- [`portuguese`](#mnemonic-bundle-language-portuguese)
- [`spanish`](#mnemonic-bundle-language-spanish)
- [`(none)`](#mnemonic-bundle-language-)

### `english` {#mnemonic-bundle-language-english}

The BIP-39 English wordlist (2048 entries). Default when
`--language` is omitted.

### `simplifiedchinese` {#mnemonic-bundle-language-simplifiedchinese}

BIP-39 Simplified Chinese wordlist (UTF-8). The `mnemonic` tab
joins the qualifier as a single token. Cross-tab divergence with
`ms encode --language chinese-simplified` is documented at
[`ms encode --language`](#ms-encode-language).

### `traditionalchinese` {#mnemonic-bundle-language-traditionalchinese}

BIP-39 Traditional Chinese wordlist.

### `czech` {#mnemonic-bundle-language-czech}

BIP-39 Czech wordlist.

### `french` {#mnemonic-bundle-language-french}

BIP-39 French wordlist.

### `italian` {#mnemonic-bundle-language-italian}

BIP-39 Italian wordlist.

### `japanese` {#mnemonic-bundle-language-japanese}

BIP-39 Japanese wordlist. ASCII-space separators accepted; the
canonical ideographic-space (U+3000) separator is normalised at
parse time.

### `korean` {#mnemonic-bundle-language-korean}

BIP-39 Korean wordlist.

### `portuguese` {#mnemonic-bundle-language-portuguese}

BIP-39 Portuguese wordlist.

### `spanish` {#mnemonic-bundle-language-spanish}

BIP-39 Spanish wordlist.

### `(none)` {#mnemonic-bundle-language-}

The preset of a new form: no `--language` is sent, and the program uses
its default, `english`, unless the input names a language itself. A form
that an earlier version saved still holds `english`: set it to `(none)`
once.

## `--passphrase` {#mnemonic-bundle-passphrase}

The optional BIP-39 mnemonic-extension passphrase (sometimes
called "the 25th word"). Concatenated with the phrase via PBKDF2
to produce the BIP-32 seed. Empty passphrase (default) is the
common case; non-empty passphrases produce a wholly distinct
wallet from the same phrase. It must be 1 to 100 printable ASCII
characters, without a space at an end; every other one is refused
(exit 8). The forms that make something (`slip39 split`,
`derive-child`, `silent-payment`, `addresses`, `convert`) have the
same limit; those that read (`restore`, `verify-bundle`,
`slip39 combine`, `xpub-search`) take every passphrase.

The GUI renders this as a `SecretLineEdit` widget (masked text
field). Schema-`secret: true`. Conditional: disabled by the
visibility engine when `--passphrase-stdin` is set (XOR pair). Any
non-empty value triggers the run-confirm modal at click-Run time.

## `--passphrase-stdin` {#mnemonic-bundle-passphrase-stdin}

Boolean flag. When set, the CLI reads the passphrase from stdin
(raw bytes, preserving NULL bytes; strips at most one trailing
`\r?\n`). The GUI surfaces stdin routing through the
secret-bearing widget; the passphrase does not appear in argv.

Schema-`secret: true` (the *flag* triggers the modal because its
presence implies a stdin secret will be passed). Conditional:
disabled when `--passphrase` is set. Single-stdin-per-invocation:
mutually exclusive with any `--slot @N.<secret>=-` row.

## `--passphrase-exact` {#mnemonic-bundle-passphrase-exact}

Checkbox. Tick it only when a space at the start or end is really part of
your passphrase. Without it such a passphrase is refused (exit 8), so
nothing is made from a passphrase with a stray space. With the space and
without it are two different wallets. [`restore`](#mnemonic-restore)
then needs the same characters.
A passphrase outside 1 to 100 printable ASCII characters (with a tab or a
line break, for one) is refused with or without this box. The box is never
saved.

## `--account` {#mnemonic-bundle-account}

BIP-32 account index (default 0). Range 0..2_147_483_647 (the
hardened-derivation limit). The GUI renders this as a Number
widget; no `?` help-icon (Number widgets are not in the
help-icon class).

With a descriptor (`--descriptor` or `--descriptor-file`), a non-zero
`--account` depends on the descriptor's shape (measured on the pinned
0.104.0):

- A canonical `@i` shape (`wpkh(@0/<0;1>/*)`,
  `wsh(sortedmulti(2,@0/<0;1>/*,@1/<0;1>/*))`, …) is refused, exit `2`:
  `--account != 0 is meaningful only with --scheme; descriptor mode encodes account index in the @i origin path.`
  (`mode_text::DESCRIPTOR_WITH_NONZERO_ACCOUNT` in
  `crates/mnemonic-toolkit/src/cmd/bundle.rs`).
- A non-canonical shape with two or more keys
  (`wsh(or_d(pk(@0/<0;1>/*),and_v(v:pk(@1/<0;1>/*),older(144))))`)
  accepts it as the account in the default origin it infers
  (`--account 1` → `m/48'/0'/1'/2'`). The pinned 0.104.0 did the same
  for a single-key `wsh(pk(@0/<0;1>/*))`; since Brian's ruling of
  2026-11-26 (`tk-bh1125-rr1-m3-bip48-thresh-scope`) a single-key
  descriptor takes no default origin, and the CLI refuses it (exit `2`)
  unless each key's origin is given.
- A key written with its own origin (`[73c5da0a/84'/0'/0']xpub…`) keeps
  that origin; `--account` does not change it.

The GUI pins `--account` to `0` whenever `--descriptor` is set.

## `--json` {#mnemonic-bundle-json}

A keyless template bundle can print a `restore with:` example on stderr.
If cosigners use different paths, no single origin fits every holder and
the example may be absent. Keep the individual origins.

Boolean flag. When set, emits the bundle as a JSON envelope on
stdout instead of the plain three-card text output. Envelope
shape (per `mnemonic-toolkit/src/format.rs` `BundleJson` struct;
field order is part of the schema, schema_version `"4"`):

```json
{
  "schema_version": "4",
  "mode": "full",
  "network": "mainnet",
  "template": "bip84",
  "descriptor": null,
  "account": 0,
  "origin_path": "m/84'/0'/0'",
  "origin_paths": null,
  "master_fingerprint": "73c5da0a",
  "ms1": ["ms10entrsq..."],
  "mk1": ["mk1pppv6epqp..."],
  "md1": ["md1pean9ss...", "md1pean9ss..."],
  "multisig": null,
  "privacy_preserving": false,
  "passphrase_used": false
}
```

`passphrase_used` says whether a BIP-39 passphrase went into the keys: no card
holds it, so record it separately. The field is left out when no seed was given,
because then the program cannot know it.

`mode` is `"full"` when the bundle includes secret-bearing slot
input (the master `ms1` is emitted) or `"watch-only"` when every
input slot is public (the `ms1` array becomes length-N empty
strings — sentinels marking the watch-only slots). `template` is
populated in template mode; `descriptor` is the verbatim
user-supplied string in descriptor mode (the two are mutually
`Option`-exclusive). `origin_path` and `origin_paths` are also
mutually exclusive — `origin_paths` (plural) appears only for
divergent-path multisig.

For multisig templates `mk1` becomes a nested array (one
sub-array per cosigner via the `MkField::Multi` discriminated
union; `serde(untagged)` flattens to bare nested arrays in JSON)
and `multisig` becomes a populated `MultisigInfo` block
(`template`, `threshold`, `cosigner_count`, `path_family`,
`cosigners[]`). `master_fingerprint` is `null` when
`--privacy-preserving` is set OR when the bundle is multisig
(per-cosigner fingerprints land in the `cosigners[]`
sub-objects).

## `--no-engraving-card` {#mnemonic-bundle-no-engraving-card}

Boolean flag. When set, suppresses the human-readable
engraving-card panel that the CLI normally emits to stderr
alongside the three card strings. Use this for piping the bundle
through downstream tooling without the panel cluttering stderr.

## `--multisig-path-family` {#mnemonic-bundle-multisig-path-family}

Dropdown. The BIP-32 path family used for multisig templates.
Two allowed values. The form presets neither: the field is greyed out
until a multisig scheme is chosen, then starts at `(choose)`, and Run
stays off with `Choose the multisig path family first.` until you
choose one.

### Outline {#mnemonic-bundle-multisig-path-family-outline}

- [`(choose)`](#mnemonic-bundle-multisig-path-family-)
- [`bip48`](#mnemonic-bundle-multisig-path-family-bip48)
- [`bip87`](#mnemonic-bundle-multisig-path-family-bip87)

### `(choose)` {#mnemonic-bundle-multisig-path-family-}

Nothing chosen: what the form starts with. With a multisig scheme,
Run stays off until you choose a family.

### `bip48` {#mnemonic-bundle-multisig-path-family-bip48}

The BIP-48 multisig path family
(`m/48'/<coin>'/<account>'/<script-type>'`).
The legacy multisig path; matches the convention used by older
hardware wallets and Sparrow's earlier multisig defaults.

### `bip87` {#mnemonic-bundle-multisig-path-family-bip87}

The BIP-87 multisig path family
(`m/87'/<coin>'/<account>'`). The CLI's own default; preferred
for new multisig setups and matches modern hardware-wallet
conventions. For an existing wallet, choose the family its keys were
made with.

Refused under descriptor mode (the descriptor specifies the
path family directly). On the command line, a multisig template
without this flag uses BIP-87 but warns and exits 4, because the
cards record a path the command did not name (see Advisories
below).

## `--md1-form` {#mnemonic-bundle-md1-form}

What the engraved `md1` card encodes. Dropdown; default `policy`. The
GUI renders this flag with a `?` help-icon deep-linking here.

### Outline {#mnemonic-bundle-md1-form-outline}

- [`policy`](#mnemonic-bundle-md1-form-policy)
- [`template`](#mnemonic-bundle-md1-form-template)
- [`template-with-fingerprints`](#mnemonic-bundle-md1-form-template-with-fingerprints)

### `policy` {#mnemonic-bundle-md1-form-policy}

The full **keyed** wallet-policy `md1` (the pre-#28 behavior).
Identifies **this** specific wallet — every cosigner's public key is
baked into the card. Default.

### `template` {#mnemonic-bundle-md1-form-template}

A **keyless**, fingerprint-stripped, origin-conditional template `md1`
— a backup of the wallet **type**, byte-identical (for a canonical
type) across all users of that type ("one engraving for thousands").
Keys / accounts are supplied at restore (see
[`restore --md1`](#mnemonic-restore-md1) and the template-completion
flags); the specific wallet is identified out-of-band by the
`WalletPolicyId` printed on **stderr**. Phase-1 (v0.59.0) covers
canonical single-sig (`bip44` / `bip84` / `bip86`); phase-2 (v0.60.0)
ALSO covers multisig (`wsh(multi/sortedmulti)`, `sh(wsh)`), general /
thresh policies, and `tr(NUMS, multi_a)`, emitting one keyless template
`md1` plus N key cards (`mk1`), one for each cosigner, with a loud
key-ordering warning. Still refused: other single-key scripts — use
`policy` for those. A wallet with a hardened step after a key (as in
`/*h`) gets no cards in either form.

### `template-with-fingerprints` {#mnemonic-bundle-md1-form-template-with-fingerprints}

The same as `template`, with the master fingerprint of each key, for one wallet
of two or more keys: it says which seed goes with which key.

## `--privacy-preserving` {#mnemonic-bundle-privacy-preserving}

Boolean flag. When set, suppresses the master fingerprint from
the emitted `mk1` card AND from the engraving-card panel. Useful
when you want to engrave an `mk1` that does not link the card
back to the master seed via the well-known fingerprint
correspondence.

In multisig contexts, the per-cosigner fingerprints in the JSON
envelope's `cosigners[]` sub-objects are also nulled. The bundle
remains mathematically correct; only the fingerprint metadata is
suppressed.

## `--self-check` {#mnemonic-bundle-self-check}

Boolean flag. When set, the CLI re-parses the freshly-emitted
bundle (`ms1`/`mk1`/`md1`) end-to-end and asserts that the
re-derivation produces byte-identical card strings. Exits 101 (an
internal error: please report it) on any drift, with the cards
already written. This is a runtime safety check; recommended for
production engraving workflows.

## `--untied` {#mnemonic-bundle-untied}

Checkbox. Makes shorter key cards that name no wallet. Without it each
`mk1` card carries the tie of this wallet, and Bundle prints it after
`# wallet tie:`. The line under the box says what the box costs.
Nothing on such a card shows if it is mixed up with a card of another
wallet of the same kind. The box is never saved.

## `--path-exact` {#mnemonic-bundle-path-exact}

Checkbox. A path that begins with 44, 45, 48, 49, 84, 86, 87, 352 or
270028 and has no hardening mark (`h` or `'`) on the purpose, coin type,
account (for 270028 the seat), (for 48) script type or (for 352) the step
after the account is refused (exit 2; under 45 only the purpose counts). Mostly a
mark was lost when the path was copied, and the message prints the path
that was probably meant. Tick the box only when you know that your wallet
was made on the path exactly as written,
here the path of a slot's `path` row. Without the marks it is another
wallet, one that no other wallet program shows by itself; so never tick it
only to get past the message. The box is never saved.

## `--threshold` {#mnemonic-bundle-threshold}

Number widget. Multisig threshold K — for a K-of-N bundle, set
this to K. Allowed range 1 to 16 inclusive. Refused under
descriptor mode AND under single-sig templates (the CLI emits
`--threshold is meaningful only with a multisig --scheme; single-sig templates ignore threshold.`
under a single-sig template — byte-exact mirror of
`mode_text::THRESHOLD_WITHOUT_MULTISIG`; under descriptor mode it
emits `--threshold is meaningful only with a multisig --scheme; descriptor mode encodes K directly.`
mirroring `mode_text::DESCRIPTOR_WITH_THRESHOLD`).

For multisig templates, the GUI's slot editor expects N cosigner
rows (where N = total slot rows after the master row); K is the
number that must sign to spend.

There is no preset number: with a multisig scheme, Run stays off with
`Enter the number of signatures the wallet needs (threshold) first.`
until you enter one. The number stays as you enter it. While it is
larger than the number of key rows, the form says
`More signatures than keys: add the missing keys or lower the threshold.`
in amber, and the tool refuses it. With more than one key and a
threshold of 1, the form says `Any one of these keys alone can spend.`
in amber.

::: warning
Earlier versions of the GUI lowered a number entered before the keys,
without a word: 3-of-3 could become 1-of-3. If you made a wallet of
several keys with an earlier version, check how many signatures it
needs. Read the number in the wallet's descriptor, as your wallet
program shows it, or on the wallet's `md1` card: on the `md` tab pick
[`Decode`](#md-decode), paste the card's strings into `strings` and
click **Run**. The number is the one just after `multi(`,
`sortedmulti(`, `multi_a(` or `sortedmulti_a(`: `sortedmulti(2,…)` needs
two signatures. If `md` answers that the card's version is not one it
reads, the card is from an earlier release: keep it, and read the number
from the descriptor or with the program that made the card (see
[Older cards](#older-cards)).

If the number is lower than you meant, making new cards does not repair
the wallet: it keeps its addresses and its number. Make a new wallet
with the right number, move the coins to it, and keep the old cards and
words until the old wallet is empty.
:::

## `--slot` {#mnemonic-bundle-slot}

The repeating input flag. Grammar: `@N.<subkey>=<value>` per
occurrence; one occurrence per (slot, subkey) tuple. Allowed
subkeys (per `mnemonic-toolkit/src/slot_input.rs` `SlotSubkey`
enum, 8 variants in canonical order): `phrase`, `entropy`,
`xpub`, `master_xpub`, `fingerprint`, `path`, `wif`, `xprv`. For
secret-bearing subkeys (`phrase`, `entropy`, `wif`, `xprv`) the
suffix `=-` reads the value from stdin. The watch-only subkeys
(`xpub`, `master_xpub`, `fingerprint`, `path`) NEVER consume
stdin — those values are public so no argv-leakage protection
applies. `master_xpub` is an export-wallet-shaped optional add-on
to any watch-only set that already includes `xpub`; in pure
bundle invocations the canonical 7 are sufficient. (Note: the
toolkit's parser refusal message currently lists only 7 — see
`slot_input.rs::ParseError`'s `expected one of: phrase, entropy,
xpub, fingerprint, path, wif, xprv` — for historical reasons.
The 8th `master_xpub` subkey IS accepted; the prose lag is
tracked at design/FOLLOWUPS.md.)

The GUI renders the slot input not as a series of `--slot` text
fields but as a structured **slot editor** — a per-row table at
the bottom of the form (visible because `bundle` has
`allows_slots: true`). Each row carries:

- An **index** spinner (`@N`, drag-value 0..15).
- A **subkey** Dropdown (the 8 subkeys above).
- A **value** text field whose width and obscuration depend on
  the subkey choice (secret-bearing subkeys render as
  `SecretLineEdit`).
- An **×** remove button.
- A **+ Add slot** button below the last row.

The repeating-flag `?` help-icon for `--slot` lives at the
"Slot rows:" label above the table. The argv assembler emits
`--slot @0.phrase=...` style tokens in slot-index ascending
order regardless of the order the user added the rows.

A single-sig bundle has exactly one slot row (e.g. `@0.phrase=...`).
A 2-of-3 multisig bundle has three slots (one per cosigner), each
of which contributes either a `phrase=` (you control the cosigner
seed) or an `xpub=` plus optional `fingerprint=` and `path=` (you
have the cosigner's public material only).

## Worked example — single-sig bundle from the canonical phrase

1. Switch to **mnemonic** tab; pick **Bundle (emit 3-card)** in
   the subcommand selector.
2. Set `--network` to `mainnet`, `--scheme` to `bip84`. Leave
   `--account` (defaults to 0), `--language`, and `--passphrase`
   empty.
3. `--multisig-path-family` and `--threshold` stay greyed out for a
   single-sig scheme; nothing of them is sent.
4. In the slot editor, the seeded default row is `@0` with
   subkey `xpub`. Change subkey to `phrase` (the row's value
   field flips to a `SecretLineEdit` that shows what you type).
5. Type or paste the canonical phrase into the value field:

   ```text
   abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about
   ```

6. The `Preview:` line should resemble:

   ```text
   mnemonic bundle --network mainnet --scheme bip84 --slot '@0.phrase=-'
   ```

   (On Linux the phrase goes on stdin, so the line carries the `-`
   reference, never the words; on macOS and Windows the slot row is
   disabled.)

7. Click **Run**. The run-confirm modal appears with the argv and a
   **Secrets:** line naming the channel (the phrase itself is not shown;
   see the `:::danger` admonition at the top of this chapter). Click
   **Run** in the modal.

The output panel masks the three card strings on stdout (`bundle` output
is private; tick **reveal** to read it, **Clear result** drops it) and,
revealed, renders them:

```{.text include="42-bundle-singlesig-bip84.out"}
# ms1 (entropy, BCH-checksummed)
ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f

# mk1 (xpub + origin)
mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l
mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn

# md1 (wallet policy)
md1p4rspqsqyq802gggqpsq95peutks2x4zslhn90d555aq4vsmnhy4s6mew0chc9pj5w7
md1p4rspqs9cn5j59s3jnsrcrhnlagpftrf9apnc3m9fy8uqfc85cha4nnwn0lgrgu5ya0
md1p4rspqsgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xcljxz393hhvwmx
```

Plus the engraving-card panel on stderr (rendered in the output
panel's stderr region; suppress via `--no-engraving-card`).
The bundle round-trips: pass these three cards back into
`mnemonic verify-bundle` and the verifier asserts the seed
phrase + descriptor reconstruct the same three card strings.

## Refusals

The CLI refuses several inconsistent flag combinations with
mode-violation errors. Run waits for the network, the scheme, and for
a multisig scheme the path family and the threshold. For the other
refusals the GUI submits the form and surfaces the CLI's refusal in
the output panel's stderr region.

All `mode:` strings below are byte-exact mirrors of the
`mode_text::*` constants at
`crates/mnemonic-toolkit/src/cmd/bundle.rs:91-101`. Drift is
SPEC §6.6 / §6.9 byte-pinned and integration-test-gated.

| Trigger | Refusal message |
|---|---|
| `--descriptor` AND `--scheme` | `--descriptor and --scheme are mutually exclusive; pick descriptor passthrough or template, not both.` |
| `--descriptor` AND `--descriptor-file` | clap `conflicts_with`, exit 64: `the argument '--descriptor <DESCRIPTOR>' cannot be used with '--descriptor-file <DESCRIPTOR_FILE>'` |
| `--descriptor*` AND `--threshold` | `--threshold is meaningful only with a multisig --scheme; descriptor mode encodes K directly.` |
| `--descriptor*` AND `--multisig-path-family` | `--multisig-path-family is meaningful only with --scheme; descriptor mode encodes paths directly via @i/path syntax.` |
| `--descriptor*` with a non-canonical descriptor that holds only one key (for example `wsh(and_v(v:pk(@0/<0;1>/*),older(144)))`, `sh(wsh(pk(@0/<0;1>/*)))`, `tr(NUMS,and_v(v:pk(@0/<0;1>/*),after(N)))`), or a canonical 1-of-1 `wsh` / `sh(wsh)` of `multi` / `sortedmulti` (for example `wsh(sortedmulti(1,@0/<0;1>/*))`), AND an `@N` with no origin | exit 2: `no origin was given for @N, and this descriptor holds only one key. BIP-48 (m/48'/...) is for wallets with two or more keys, so no default origin is assumed. Give each key's real origin with --slot @N.path=m/... or inline [fp/path]@N in the descriptor.` (`BIP-87 (m/87'/...)` for a `tr(...)` or bare `sh(...)`; on a canonical 1-of-1 a phrase, SeedQR or `ms1` slot adds that it takes only the inline form). Two or more distinct keys make a multisig whatever the fragments (`thresh`, `or_d`, taproot leaves), and those take the default |
| `--descriptor*` with a canonical `@i` shape AND `--account != 0` | exit 2: `--account != 0 is meaningful only with --scheme; descriptor mode encodes account index in the @i origin path.` |
| `--threshold` AND single-sig template | `--threshold is meaningful only with a multisig --scheme; single-sig templates ignore threshold.` |
| `--multisig-path-family` AND single-sig template | `--multisig-path-family is meaningful only with a multisig --scheme.` |
| `--passphrase` AND `--passphrase-stdin` | clap `conflicts_with`, exit 64: `the argument '--passphrase <PASSPHRASE>' cannot be used with '--passphrase-stdin'` (the GUI cannot produce this: its `--passphrase-stdin` checkbox is always greyed out, and the GUI never adds `--allow-argv-secret`) |

The conditional-visibility engine pre-disables several of these
combinations in the GUI form (`--descriptor` disables
`--descriptor-file` and vice versa; `--passphrase` disables
`--passphrase-stdin`); the disabled widgets are still visible
but greyed out, matching the egui `add_enabled_ui(false)`
affordance.

## Advisories

The CLI emits stderr advisories for non-fatal but security-relevant
conditions. The GUI surfaces these in the output panel's stderr
region after the run completes.

| Trigger | Stderr advisory |
|---|---|
| Inline `--slot @N.<secret>=<value>` (any of `phrase`, `entropy`, `wif`, `xprv`) | `warning: secret material on argv (--slot @N.<subkey>=) — pipe via --slot @N.<subkey>=- to avoid /proc/$PID/cmdline exposure` |
| Inline `--passphrase <value>` | `warning: secret material on argv (--passphrase) — read it privately with --passphrase - or --passphrase-stdin (stdin), or --passphrase @env:VAR (environment variable)` |
| `--self-check` failure (re-derivation drift) | exits 101 with `bundle mismatch on self-check[...]: ...` |
| Descriptor mode: an `@N` with no inline `[fp/path]@N` and no `@N.path` slot, so the toolkit chose the origin (a canonical shape's canonical origin, or the BIP-48 / BIP-87 default; a BIP-48 origin, canonical or default, only for a descriptor with two or more keys) | `warning: no origin was given for @N; the toolkit chose m/<path> (<why>) and the cards record it. Verify that your wallet keeps these keys there (compare the first address with it) before trusting the cards.`, then `warning: to state this path explicitly, run:` and the command with the path stated (secrets typed inline shown as `<...>`). The cards and JSON are written as usual and the run **exits 4** (Brian's ruling of 2026-11-26) |
| Descriptor mode: an `@N.path` slot that disagrees with the inline `[fp/path]@N` path, or an `@N.fingerprint` slot that disagrees with the inline fingerprint | refused with `error: slot @N path mismatch: …` (or the fingerprint form); nothing is written and the run **exits 2**: the input disagrees with itself (Brian's ruling of 2026-11-26; the path case was 1 before) |
| Multisig `--scheme` without `--multisig-path-family` (command line only; the form keeps Run off until you choose a family) | `warning: --multisig-path-family was not given, so the toolkit chose BIP-87 (m/87'/<coin>'/<account>') for @N... and the cards record it. ...`, then the command with `--multisig-path-family bip87`; **exits 4** |

The first two rows are for the command line. The GUI passes each secret
to the CLI through a private channel, never in the command itself
([Secret channels](#secret-channels)), so they do not appear on a GUI run.
