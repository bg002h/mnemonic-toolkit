# `mnemonic export-wallet` {#mnemonic-export-wallet}

Emit watch-only wallet artifacts from the bundle's public material
in a wallet-software-specific format. Eleven target formats span
the major Bitcoin wallets — Bitcoin Core's `importdescriptors`
JSON, BIP-388 wallet policies for descriptor-aware tooling,
Coldcard generic JSON + the explicit Coldcard multisig text,
Blockstream Jade, Sparrow, Specter, the historical Electrum format,
Blockstream Green, BSMS Round-2 (BIP-129), and a bare BIP-380
descriptor. Inputs are
slot-shaped (same `--slot @N.<subkey>=<value>` grammar as bundle
and verify-bundle); outputs are watch-only by design — secret-
bearing slot subkeys are refused by the watch-only validator.

The companion to bundle: where bundle EMITS the three engravable
cards, export-wallet TRANSLATES the bundle's public material into
whatever shape your spending wallet imports.

> **GUI form:** see [GUI Forms › mnemonic › export-wallet](#gui-form-mnemonic-export-wallet).

## Outline {#mnemonic-export-wallet-outline}

- [`--scheme`](#mnemonic-export-wallet-scheme) — named wallet scheme (mutually-required-one-of with `--descriptor`)
- [`--descriptor`](#mnemonic-export-wallet-descriptor) — user-supplied BIP-388 descriptor (XOR with `--scheme`)
- [`--threshold`](#mnemonic-export-wallet-threshold) — multisig threshold K (1 ≤ K ≤ N)
- [`--multisig-path-family`](#mnemonic-export-wallet-multisig-path-family) — `bip48` or `bip87` (no preset: choose one for a multisig scheme)
- [`--network`](#mnemonic-export-wallet-network) — Bitcoin network (no preset: choose one)
- [`--account`](#mnemonic-export-wallet-account) — BIP-32 account index (default 0)
- [`--slot`](#mnemonic-export-wallet-slot) — repeating slot input (the public material)
- [`--path-exact`](#mnemonic-export-wallet-path-exact) — take a path without its hardening marks
- [`--format`](#mnemonic-export-wallet-format) — output format (default `bitcoin-core`)
- [`--out`](#mnemonic-export-wallet-out) — output path for a new file (`-` = stdout, default)
- [`--range`](#mnemonic-export-wallet-range) — Bitcoin Core `range` field (left empty: the imported file's own range, otherwise `0,999`)
- [`--timestamp`](#mnemonic-export-wallet-timestamp) — Bitcoin Core `timestamp` field (default `0`; rescan from genesis)
- [`--bitcoin-core-version`](#mnemonic-export-wallet-bitcoin-core-version) — `24` or `25` (default `25`)
- [`--taproot-internal-key`](#mnemonic-export-wallet-taproot-internal-key) — `nums` or `@N` for tr-multi-a / tr-sortedmulti-a
- [`--wallet-name`](#mnemonic-export-wallet-wallet-name) — wallet label (required for `sparrow` / `specter` / `electrum` / `green`)
- [`--bsms-form`](#mnemonic-export-wallet-bsms-form) — BSMS Round-2 emit shape (`4-line` default / `2-line`)
- [`--from-import-json`](#mnemonic-export-wallet-from-import-json) — emit from an `import-wallet --json` envelope
- [`--from-import-json-index`](#mnemonic-export-wallet-from-import-json-index) — pick one entry from a multi-entry import envelope
- [`--allow`](#mnemonic-export-wallet-allow) — reviewed opt-out of one funds-safety rule (repeating; only `sigless-branch` is enforced here)
- [`--count`](#mnemonic-export-wallet-count) — addresses per chain for `--format bitcoin-core-addresses` (default 20)

## `--scheme` {#mnemonic-export-wallet-scheme}

The named wallet scheme the bundle was emitted under. Mutually-
required-one-of with `--descriptor` (the conditional-visibility
engine marks both as `Required` when neither is set, and
`Disabled` for the other when one has a value). The same 10 values
as [`mnemonic bundle --scheme`](#mnemonic-bundle-scheme), **plus**
the GUI-only `(none)` unset sentinel below — export-wallet's dropdown
appends an empty entry so the reader can clear `--scheme` and drive
`--descriptor` instead. There is no preset scheme: on a fresh form
the list is empty, so `--descriptor` is open for typing, and choosing
a scheme switches `--descriptor` off until you pick `(none)` again.
`bundle`'s `--scheme` has no such sentinel — the
11-vs-10 asymmetry is intended: **export-wallet and
[restore](#mnemonic-restore-scheme-) carry the sentinel; bundle /
verify-bundle / convert stay at 10.**

### Outline {#mnemonic-export-wallet-scheme-outline}

- [`bip44`](#mnemonic-export-wallet-scheme-bip44)
- [`bip49`](#mnemonic-export-wallet-scheme-bip49)
- [`bip84`](#mnemonic-export-wallet-scheme-bip84)
- [`bip86`](#mnemonic-export-wallet-scheme-bip86)
- [`wsh-multi`](#mnemonic-export-wallet-scheme-wsh-multi)
- [`wsh-sortedmulti`](#mnemonic-export-wallet-scheme-wsh-sortedmulti)
- [`sh-wsh-multi`](#mnemonic-export-wallet-scheme-sh-wsh-multi)
- [`sh-wsh-sortedmulti`](#mnemonic-export-wallet-scheme-sh-wsh-sortedmulti)
- [`tr-multi-a`](#mnemonic-export-wallet-scheme-tr-multi-a)
- [`tr-sortedmulti-a`](#mnemonic-export-wallet-scheme-tr-sortedmulti-a)
- [`(none)`](#mnemonic-export-wallet-scheme-)

### `bip44` {#mnemonic-export-wallet-scheme-bip44}

See [`mnemonic bundle --scheme bip44`](#mnemonic-bundle-scheme-bip44).

### `bip49` {#mnemonic-export-wallet-scheme-bip49}

See [`mnemonic bundle --scheme bip49`](#mnemonic-bundle-scheme-bip49).

### `bip84` {#mnemonic-export-wallet-scheme-bip84}

See [`mnemonic bundle --scheme bip84`](#mnemonic-bundle-scheme-bip84).

### `bip86` {#mnemonic-export-wallet-scheme-bip86}

See [`mnemonic bundle --scheme bip86`](#mnemonic-bundle-scheme-bip86).

### `wsh-multi` {#mnemonic-export-wallet-scheme-wsh-multi}

See [`mnemonic bundle --scheme wsh-multi`](#mnemonic-bundle-scheme-wsh-multi).

### `wsh-sortedmulti` {#mnemonic-export-wallet-scheme-wsh-sortedmulti}

See [`mnemonic bundle --scheme wsh-sortedmulti`](#mnemonic-bundle-scheme-wsh-sortedmulti).

### `sh-wsh-multi` {#mnemonic-export-wallet-scheme-sh-wsh-multi}

See [`mnemonic bundle --scheme sh-wsh-multi`](#mnemonic-bundle-scheme-sh-wsh-multi).

### `sh-wsh-sortedmulti` {#mnemonic-export-wallet-scheme-sh-wsh-sortedmulti}

See [`mnemonic bundle --scheme sh-wsh-sortedmulti`](#mnemonic-bundle-scheme-sh-wsh-sortedmulti).

### `tr-multi-a` {#mnemonic-export-wallet-scheme-tr-multi-a}

See [`mnemonic bundle --scheme tr-multi-a`](#mnemonic-bundle-scheme-tr-multi-a).

### `tr-sortedmulti-a` {#mnemonic-export-wallet-scheme-tr-sortedmulti-a}

See [`mnemonic bundle --scheme tr-sortedmulti-a`](#mnemonic-bundle-scheme-tr-sortedmulti-a).

### `(none)` {#mnemonic-export-wallet-scheme-}

The empty-string unset sentinel — **no template selected**. Unlike
[`build-descriptor --scheme`](#mnemonic-build-descriptor-scheme),
where `(none)` is the Dropdown's *default*, here `(none)` is an
**appended** entry the reader selects deliberately, to undo a
scheme choice: a fresh form already has no scheme. Choosing
`(none)` clears `--scheme` from the assembled argv, flips
`has_value("--scheme")` to false, and lets the conditional-visibility
engine stop marking [`--descriptor`](#mnemonic-export-wallet-descriptor)
as `Disabled` — the required/enabled field then becomes `--descriptor`.
This is the honest "clear Template to unlock Descriptor" affordance the
GUI presents; it emits no `--scheme` token and never leaks an empty
string into the argv echo or the masked copy-command string. It is a
GUI-render-scoped affordance only — the toolkit's projected conditional
rules are unchanged (the `--descriptor` mutex simply does not fire when
`--scheme` has no value).

## `--descriptor` {#mnemonic-export-wallet-descriptor}

User-supplied BIP-388 descriptor. Mutually-required-one-of with
`--scheme`. The conditional-visibility engine (per
`mnemonic-gui/src/form/conditional::export_wallet`) implements
both the clap `conflicts_with` and the runtime pre-check
(`crates/mnemonic-toolkit/src/cmd/export_wallet.rs:215-219`):
when neither flag is set, both render with `Visibility::Required`;
when one has a value, the other is `Disabled`.

For a descriptor that holds its own keys, stderr has a `note:`: nothing in it
proves who made it, and a fingerprint proves no key. Compare what the note names
before the wallet receives coins.

## `--threshold` {#mnemonic-export-wallet-threshold}

Multisig threshold K. Same range (1 to 16 inclusive) and same
single-sig refusal as [`mnemonic bundle --threshold`](#mnemonic-bundle-threshold).
**Required for every multisig scheme with more than one key, in every
format**: without it `mnemonic` stops at exit 2 with
`--threshold required for multisig template '<scheme>'` and writes
nothing.

The form asks for the number with every multisig scheme: there is no
preset, and Run stays off with
`Enter the number of signatures the wallet needs (threshold) first.`
until you enter one. The number stays as you enter it, and the form
shows the same amber lines as
[`mnemonic bundle --threshold`](#mnemonic-bundle-threshold). If you
made a wallet of several keys with an earlier version of the GUI,
check how many signatures it needs: the warning under
[`mnemonic bundle --threshold`](#mnemonic-bundle-threshold) says where
to read the number and what to do if it is too low.

## `--multisig-path-family` {#mnemonic-export-wallet-multisig-path-family}

`bip48` or `bip87`. Same semantics as
[`mnemonic bundle --multisig-path-family`](#mnemonic-bundle-multisig-path-family).
There is no preset: the field is greyed out until a multisig scheme
is chosen, and then Run stays off with
`Choose the multisig path family first.` until you choose one.

### Outline {#mnemonic-export-wallet-multisig-path-family-outline}

- [`(choose)`](#mnemonic-export-wallet-multisig-path-family-)
- [`bip48`](#mnemonic-export-wallet-multisig-path-family-bip48)
- [`bip87`](#mnemonic-export-wallet-multisig-path-family-bip87)

### `(choose)` {#mnemonic-export-wallet-multisig-path-family-}

Nothing chosen: what the form starts with. With a multisig scheme,
Run stays off until you choose a family.

### `bip48` {#mnemonic-export-wallet-multisig-path-family-bip48}

See [`mnemonic bundle --multisig-path-family bip48`](#mnemonic-bundle-multisig-path-family-bip48).

### `bip87` {#mnemonic-export-wallet-multisig-path-family-bip87}

See [`mnemonic bundle --multisig-path-family bip87`](#mnemonic-bundle-multisig-path-family-bip87).

## `--network` {#mnemonic-export-wallet-network}

Same 4 values + descriptions as
[`mnemonic bundle --network`](#mnemonic-bundle-network). There is no
preset: Run stays off with `Choose the network first.` until you
choose one.

### Outline {#mnemonic-export-wallet-network-outline}

- [`mainnet`](#mnemonic-export-wallet-network-mainnet)
- [`testnet`](#mnemonic-export-wallet-network-testnet)
- [`signet`](#mnemonic-export-wallet-network-signet)
- [`regtest`](#mnemonic-export-wallet-network-regtest)

### `mainnet` {#mnemonic-export-wallet-network-mainnet}

See [`mnemonic bundle --network mainnet`](#mnemonic-bundle-network-mainnet).

### `testnet` {#mnemonic-export-wallet-network-testnet}

See [`mnemonic bundle --network testnet`](#mnemonic-bundle-network-testnet).

### `signet` {#mnemonic-export-wallet-network-signet}

See [`mnemonic bundle --network signet`](#mnemonic-bundle-network-signet).

### `regtest` {#mnemonic-export-wallet-network-regtest}

See [`mnemonic bundle --network regtest`](#mnemonic-bundle-network-regtest).

## `--account` {#mnemonic-export-wallet-account}

BIP-32 account index. Default 0; range 0..2_147_483_647. Number
widget; no `?` help-icon. Beside `--descriptor`, which holds its own keys
and paths, an account other than 0 is refused, as is every `--slot`.

## `--path-exact` {#mnemonic-export-wallet-path-exact}

Checkbox. A path that begins with 44, 45, 48, 49, 84, 86 or 87 and has no
hardening mark (`h` or `'`) on the purpose, coin type, account or (for 48)
script type is refused (exit 2; under 45 only the purpose counts). Paths
under 352 and 270028 are not checked: compare their marks yourself. Mostly a
mark was lost when the path was copied. Tick the box only when you know that
your wallet was made on the path exactly as written. Without the marks it is
another wallet, one that no other wallet program shows by itself; so never
tick it only to get past the message. The box is never saved.

## `--slot` {#mnemonic-export-wallet-slot}

The repeating slot-input flag. Same grammar as
[`mnemonic bundle --slot`](#mnemonic-bundle-slot). For
export-wallet, secret-bearing slot subkeys (`phrase`, `entropy`,
`wif`, `xprv`) are **refused** by the watch-only validator —
export-wallet only emits public artifacts, so passing a master
phrase would be inconsistent with the subcommand's purpose.

The slot editor renders identically; rows with secret subkeys
will be refused at run time with a watch-only-validator error.
The `master_xpub` subkey is the export-wallet-shaped optional
add-on documented at
[`mnemonic bundle --slot`](#mnemonic-bundle-slot).

## `--format` {#mnemonic-export-wallet-format}

The output format. Default `bitcoin-core`. Thirteen allowed values
covering the major spending-wallet ecosystems.

Every format but `coldcard-edge` writes the wallet and exits 0 but prints a warning for each key with master
fingerprint `00000000`, each key whose origin path does not fit its xpub's depth, and each pair of keys that share a
public key and derive at least one path in common; `coldcard-edge` refuses these, and `bip388` refuses a repeated key.

### Outline {#mnemonic-export-wallet-format-outline}

- [`bitcoin-core`](#mnemonic-export-wallet-format-bitcoin-core)
- [`bip388`](#mnemonic-export-wallet-format-bip388)
- [`coldcard`](#mnemonic-export-wallet-format-coldcard)
- [`coldcard-multisig`](#mnemonic-export-wallet-format-coldcard-multisig)
- [`jade`](#mnemonic-export-wallet-format-jade)
- [`sparrow`](#mnemonic-export-wallet-format-sparrow)
- [`specter`](#mnemonic-export-wallet-format-specter)
- [`electrum`](#mnemonic-export-wallet-format-electrum)
- [`green`](#mnemonic-export-wallet-format-green)
- [`bsms`](#mnemonic-export-wallet-format-bsms)
- [`descriptor`](#mnemonic-export-wallet-format-descriptor)
- [`bitcoin-core-addresses`](#mnemonic-export-wallet-format-bitcoin-core-addresses)
- [`coldcard-edge`](#mnemonic-export-wallet-format-coldcard-edge)

### `bitcoin-core` {#mnemonic-export-wallet-format-bitcoin-core}

Bitcoin Core `importdescriptors` JSON. Default. Includes the
`range`, `timestamp`, and `internal` fields per the
`importdescriptors` RPC schema. Pair with
`--bitcoin-core-version` to target Core 24 or 25 (the latter is
default).

### `bitcoin-core-addresses` {#mnemonic-export-wallet-format-bitcoin-core-addresses}

An `addr()` watch list for Bitcoin Core's `importdescriptors`, rather
than the wallet descriptor: [`--count`](#mnemonic-export-wallet-count)
receive plus `--count` change addresses (default 20 each). It is the
only Bitcoin Core route that survives a wallet with a signature-free
spend path — Core's sanity rule has nothing to object to in a bare
scriptPubKey. The list is **fixed**: Core cannot derive past it,
because the file holds addresses, not the descriptor.

### `bip388` {#mnemonic-export-wallet-format-bip388}

Bare BIP-388 wallet-policy JSON without the Bitcoin-Core-specific
wrapper. Use for descriptor-aware tooling that consumes the
upstream BIP-388 standard format directly.
It refuses (exit 2) a policy BIP-388 calls invalid: a NUMS taproot internal key, a repeated public key or an extra derivation step before the branch selector; see Refusals below.

### `coldcard` {#mnemonic-export-wallet-format-coldcard}

Coldcard generic JSON (single-sig) or text (multisig). For single-sig, the
account is the third step of the key origin. The three steps must be hardened
and the first must match the selected scheme (exit 8 otherwise). Multisig
text caps `Name:` at 20 Unicode scalar values per the Coldcard
reference format; longer names are cut to the first 20 characters. See
[`--wallet-name`](#mnemonic-export-wallet-wallet-name) for the characters that
it takes.

### `coldcard-multisig` {#mnemonic-export-wallet-format-coldcard-multisig}

The Coldcard multisig text export, selected explicitly (the plain
`coldcard` format auto-routes single-sig to JSON and multisig to this
text shape; `coldcard-multisig` forces the multisig text form). Same
20-codepoint `Name:` cap as `coldcard` / `jade`.

### `coldcard-edge` {#mnemonic-export-wallet-format-coldcard-edge}

Taproot multisig for Coldcard's **experimental Edge firmware** (Coinkite:
"DO NOT use for large Bitcoin amounts"); mainline Coldcard firmware cannot
import taproot multisig, so `coldcard` / `coldcard-multisig` refuse it.
Accepts only `tr-multi-a` / `tr-sortedmulti-a` with
`--taproot-internal-key @N`, or a `--descriptor` of the same shape (one
`multi_a` / `sortedmulti_a` leaf). Emits the same one-line descriptor as
`descriptor`, or `{"name","desc"}` JSON when `--wallet-name` is set (1-30
printable ASCII). Refuses (exit 2) what Edge would refuse or register
differently: a NUMS or bare-key internal key, a missing or `00000000`
fingerprint, an origin path that does not fit the xpub, a repeated key,
more than 32 keys, a suffix other than `/<0;1>/*`. Not offered by
`--from-import-json` or `restore` (exit 64). Prints a four-line warning on stderr.

### `jade` {#mnemonic-export-wallet-format-jade}

Blockstream Jade format (byte-identical to the Coldcard multisig
text for multisig templates; distinct JSON shape for single-sig).
Same `--wallet-name` 20-codepoint cap and characters as Coldcard.

### `sparrow` {#mnemonic-export-wallet-format-sparrow}

Sparrow's wallet JSON. **`--threshold` is required for multisig
templates**, under this format and under every other one: without it the CLI
refuses.
The toolkit writes the threshold as `sortedmulti(K, ...)` in
`defaultPolicy.miniscript.script`. For unsorted multisig, export the
descriptor to a wallet that preserves key order. Sparrow sorts the keys
and would derive different addresses.

### `specter` {#mnemonic-export-wallet-format-specter}

Specter Desktop format. **`--wallet-name` is required** —
Specter refuses an empty wallet label via the SPEC §4
missing-info channel (other formats fall back to
`<template-human-name>-<account>` when the name is omitted).
The file states the receive chain `/0/*` only, the one form Specter
Desktop reads (it adds the change chain `/1/*` itself), so a wallet at
another path is refused (exit 2). `import-wallet` reads the file back
with the change chain.

### `electrum` {#mnemonic-export-wallet-format-electrum}

Electrum's historical JSON wallet format. Use for importing into
Electrum 4.x watch-only wallets.

### `green` {#mnemonic-export-wallet-format-green}

Blockstream Green format. v0.13.0 ships this as a Phase-3 promoted
format (no longer a stub).

### `bsms` {#mnemonic-export-wallet-format-bsms}

BSMS Round-2 (BIP-129) emit. The watch-only round-trip partner of
[`import-wallet --format bsms`](#mnemonic-import-wallet-format-bsms):
emits a BSMS Round-2 descriptor record from the bundle's public
material. Pair with [`--bsms-form`](#mnemonic-export-wallet-bsms-form)
to pick the `4-line` (default, BIP-129-canonical) or `2-line` (lenient
excerpt) wire shape.

### `descriptor` {#mnemonic-export-wallet-format-descriptor}

A bare watch-only BIP-380 descriptor (the concrete `wsh(...)#checksum`
/ `wpkh(...)#checksum` string), optionally with leading `#`-comment
lines. The round-trip partner of
[`import-wallet --format descriptor`](#mnemonic-import-wallet-format-descriptor):
the emitted text is re-importable verbatim. Singlesig and multisig.

## `--out` {#mnemonic-export-wallet-out}

Output destination path (it was `--output` in earlier releases). Default `-` (stdout). Pass a filesystem
path to write the wallet artifact to disk; this is also the
recommended pattern for non-text formats that benefit from
explicit `.json` filenames.

The path must be NEW: an existing path (a file, the file that supplied
`--from-import-json -` on stdin, a link) is refused with exit 32 and
left untouched; the GUI stops such a run before it starts (see
[An existing output file](#an-existing-output-file)).

The GUI renders this as a Path widget. The schema sets
`stdio_sentinel: true` for this flag — the GUI accepts `-` as a
valid value to mean stdout.

## `--range` {#mnemonic-export-wallet-range}

Bitcoin Core `range` field as a comma-separated `start,end` pair.
The box has no fixed default. Left empty, a wallet that came from a
Bitcoin Core file (through `--from-import-json`) keeps the range of that
file; any other wallet gets `0,999`. A value you type, or one saved with
the form, is sent as it stands, also when it is `0,999`. Used only for `--format bitcoin-core` (other
formats ignore this flag).

The GUI renders this as a Range widget (a single text field
with parsing for the `start,end` shape). Refusal: `--range start
must be <= end` (per `cmd/export_wallet.rs::parse_range`).

## `--timestamp` {#mnemonic-export-wallet-timestamp}

Bitcoin Core `timestamp` field. The default is `0` (rescan from
genesis, so an existing wallet's full transaction history is
discovered). Other forms: `now` (emits the literal string
`"now"`, which Core interprets at import time as the current
block timestamp — watch going forward, skipping the historical
rescan) or a non-negative integer Unix-seconds value. Used only
for `--format bitcoin-core`.

The GUI renders this as a Timestamp widget. Refusal: `--timestamp
unix seconds must be >= 0` (per `cmd/export_wallet.rs`).

## `--bitcoin-core-version` {#mnemonic-export-wallet-bitcoin-core-version}

Bitcoin Core target version. Number widget; range 24..25
inclusive; default 25. Different Core versions accept slightly
different `importdescriptors` field shapes; this flag picks
which to emit.

## `--taproot-internal-key` {#mnemonic-export-wallet-taproot-internal-key}

The Taproot internal-key designation for `tr-multi-a` /
`tr-sortedmulti-a` templates. Two valid forms: the literal
`nums` (a BIP-341 NUMS-point unspendable internal key) or
`@N`: cosigner N alone can then spend everything; only the other
cosigners count towards the threshold. Choose `nums` unless you want
that. Every run with `@N` says so: `warning: Key @N alone can spend,
whatever the threshold. Choose nums to always need the threshold.`

The GUI renders this as a TaggedOrIndexed widget — a Dropdown
with the `nums` tag plus a Number spinner for the `@N` form.
The `?` help-icon deep-links here per
[§33 placement](#help-icons-and-deep-links-into-this-manual)
(Class-2 enumerated-flag affordance).

**Required for tr-multi-a and tr-sortedmulti-a** (per
`cmd/export_wallet.rs::BadInput`):
`--scheme <T> requires --taproot-internal-key (use 'nums' for
an unspendable BIP-341 NUMS point, or '@N' to designate cosigner
N as the key-path internal key)`. Refused for non-Taproot
templates: `--taproot-internal-key applies only to --scheme
tr-multi-a / tr-sortedmulti-a`.

### `nums` {#mnemonic-export-wallet-taproot-internal-key-nums}

The enumerated-tag form. Designates a BIP-341 NUMS-point
unspendable internal key as the Taproot internal key. The
`@N` form (cosigner-N designation) is handled by the same flag
but goes through the `Indexed` half of the `TaggedOrIndexed`
widget — the GUI's Number spinner accompanies the dropdown.

## `--wallet-name` {#mnemonic-export-wallet-wallet-name}

Wallet label. Optional for most formats (defaults to
`<template-human-name>-<account>`); **required** for
`--format sparrow`, `specter`, `electrum`, and `green`.
20-codepoint cap for `coldcard` + `jade` multisig text formats
(silently truncates longer names).

The name in a Coldcard or Jade multisig setup file begins with a letter (`A` to
`Z`, `a` to `z`) or a digit (`0` to `9`), and holds only letters, digits, spaces,
hyphens, underscores and periods. Another name, typed here or taken from an
imported file, stops the export (exit 2).

## `--bsms-form` {#mnemonic-export-wallet-bsms-form}

(v0.27.0) The BSMS Round-2 emit shape for
[`--format bsms`](#mnemonic-export-wallet-format-bsms). Dropdown;
default `4-line`. Ignored by every non-BSMS format per the per-format
ignored-input contract. The GUI renders this flag with a `?` help-icon.

### Outline {#mnemonic-export-wallet-bsms-form-outline}

- [`2-line`](#mnemonic-export-wallet-bsms-form-2-line)
- [`4-line`](#mnemonic-export-wallet-bsms-form-4-line)

### `2-line` {#mnemonic-export-wallet-bsms-form-2-line}

The lenient 2-line excerpt (`BSMS 1.0\n<descriptor>#<checksum>`),
symmetric with the v0.26.0
[`import-wallet --format bsms`](#mnemonic-import-wallet-format-bsms)
parser's reduced form.

### `4-line` {#mnemonic-export-wallet-bsms-form-4-line}

The BIP-129-canonical 4-line shape. Default.

## `--from-import-json` {#mnemonic-export-wallet-from-import-json}

(v0.27.0) Emit a per-format wallet config from an
[`import-wallet --json`](#mnemonic-import-wallet-json) envelope instead
of from `--scheme` / `--descriptor`. The envelope's
`bundle.descriptor` becomes the canonical descriptor, cosigner xpubs
decode from `bundle.mk1`, and the network derives from
`bundle.network`. Mutually exclusive with `--scheme` and
`--descriptor`; `--account` is rejected (the envelope's
`bundle.account` is authoritative). Since v0.37.0, for
template-requiring file-import formats (`sparrow` / `coldcard` /
`jade` / `electrum`) the `--scheme` is **auto-derived** from the
envelope descriptor, so those now round-trip via `--from-import-json`
(you still cannot pass `--scheme` explicitly — it remains mutually
exclusive).

The output says in a `note:` on stderr what to compare before the wallet
receives coins, as [`import-wallet`](#iw-what-to-compare) does.

Two value shapes: a filesystem path or `-` (stdin). The GUI renders
this as a Path widget; `stdio_sentinel: true`.

## `--from-import-json-index` {#mnemonic-export-wallet-from-import-json-index}

(v0.27.0) Pick a specific entry from a multi-entry envelope array;
required when the envelope has more than one entry. The GUI renders
this as a Number widget; no `?` help-icon.

## `--allow` {#mnemonic-export-wallet-allow}

Repeating Dropdown. A reviewed opt-out of **one** funds-safety sanity
rule per occurrence, with the same five-value vocabulary as
[`build-descriptor --allow`](#mnemonic-build-descriptor). On this
surface only `sigless-branch` is enforced: asking for any of the other
four prints a note that the descriptor was not checked against that
rule, and changes nothing. The emit is never silent — a waived rule
that actually fires is named in a stderr warning, and the emitted
wallet file records no allowance.

**Scope:** it permits *emitting* a wallet file for a wallet with an
anyone-can-spend path. It does not make any wallet application accept
that file: Bitcoin Core, Nunchuk and Sparrow enforce the same rule on
import, and in Core it cannot be waived. Use it for inspection,
archival and parity; for a Core watch-only of such a wallet, use
[`--format bitcoin-core-addresses`](#mnemonic-export-wallet-format-bitcoin-core-addresses).

### Outline {#mnemonic-export-wallet-allow-outline}

- [`malleable`](#mnemonic-export-wallet-allow-malleable)
- [`mixed-timelock`](#mnemonic-export-wallet-allow-mixed-timelock)
- [`repeated-keys`](#mnemonic-export-wallet-allow-repeated-keys)
- [`resource-limit`](#mnemonic-export-wallet-allow-resource-limit)
- [`sigless-branch`](#mnemonic-export-wallet-allow-sigless-branch)

### `malleable` {#mnemonic-export-wallet-allow-malleable}

A malleable satisfaction. Not enforced by `export-wallet`: the flag
only produces the "not checked" note here.

### `mixed-timelock` {#mnemonic-export-wallet-allow-mixed-timelock}

An unspendable mixed height/time timelock path. Not enforced by
`export-wallet` (note only).

### `repeated-keys` {#mnemonic-export-wallet-allow-repeated-keys}

A key used more than once. Not enforced by `export-wallet` (note
only).

### `resource-limit` {#mnemonic-export-wallet-allow-resource-limit}

Exceeds script resource limits. Not enforced by `export-wallet` (note
only).

### `sigless-branch` {#mnemonic-export-wallet-allow-sigless-branch}

An anyone-can-spend path — a spend path with no signature, such as a
bare hashlock + timelock tier. The one rule `export-wallet` enforces;
waiving it lets the file be emitted, with the warning described above.

## `--count` {#mnemonic-export-wallet-count}

Number widget; default `20` (the BIP-44 gap limit). Addresses **per
chain** for
[`--format bitcoin-core-addresses`](#mnemonic-export-wallet-format-bitcoin-core-addresses):
N receive and N change, indices `0..N-1`. Ignored by every other
format.

## Worked example — Bitcoin Core watch-only from canonical bundle

1. **mnemonic** tab; pick **Export Wallet (watch-only)**.
2. Set `--scheme` to `bip84`, `--network` to `mainnet`.
3. `--multisig-path-family` and `--threshold` stay greyed out for a
   single-sig scheme.
4. In the slot editor click **+ Add slot** first. Set the row,
   `@0.xpub`, to the canonical mainnet BIP-84 m/84'/0'/0' xpub:

   ```text
   xpub6CatWdiZiodmU...VMrjPC7PW6V
   ```

   (extract from `mk decode <canonical mk1>` if you don't have
   it on hand). The slot is `xpub` (public; not refused). Click
   **+ Add slot** again, set that row to `@0.fingerprint` and type
   `73c5da0a`.
5. Leave `--format` at `bitcoin-core` and `--out` at `-`.
6. Click **Run**. No run-confirm modal (no secret-class flag
   value). The output panel renders the
   `importdescriptors` JSON on stdout:

   ```json
   [
     {
       "desc": "wpkh([73c5da0a/84h/0h/0h]xpub6CatWdiZi.../0/*)#checksum",
       "active": true,
       "internal": false,
       "range": [0, 999],
       "timestamp": 0
     },
     {
       "desc": "wpkh([73c5da0a/84h/0h/0h]xpub6CatWdiZi.../1/*)#checksum",
       "active": true,
       "internal": true,
       "range": [0, 999],
       "timestamp": 0
     }
   ]
   ```

   This example abbreviates both descriptors. Use the complete array from
   the output panel when importing into a watch-only wallet.

## Refusals

| Trigger | Refusal |
|---|---|
| neither `--scheme` nor `--descriptor` | `export-wallet requires either --scheme or --descriptor` (per `cmd/export_wallet.rs:215-219`) |
| `--scheme` AND `--descriptor` | clap-level `conflicts_with` |
| Taproot-multisig template without `--taproot-internal-key` | `--scheme <T> requires --taproot-internal-key (use 'nums' for an unspendable BIP-341 NUMS point, or '@N' to designate cosigner N as the key-path internal key)` |
| `--taproot-internal-key` with non-Taproot template | `--taproot-internal-key applies only to --scheme tr-multi-a / tr-sortedmulti-a` |
| `--range start > end` | `--range start <START> must be <= end <END>` |
| `--timestamp <negative integer>` | `--timestamp unix seconds must be >= 0; got <N>` |
| Slot row with secret-bearing subkey (`phrase` / `entropy` / `wif` / `xprv`) | watch-only-validator refusal: secret material rejected |
| Multisig template with more than one key, no `--threshold` | `--threshold required for multisig template '<scheme>'` |
| `--format specter` without `--wallet-name` | Specter-specific missing-info refusal |
| `--format bip388` with `--taproot-internal-key nums`, or a `--descriptor` whose taproot internal key is a literal key with no origin (e.g. the NUMS key) | `--format bip388 cannot express the literal key <hex> (a taproot internal key with no origin, e.g. the BIP-341 NUMS key): a BIP-388 wallet policy allows only @N key placeholders; use --format descriptor or --format bitcoin-core for this wallet` |
| `--format bip388` and two keys with one public key (a repeated key, or one xpub under two origins) | `--format bip388 cannot express a wallet that uses one public key more than once (keys_info @<i> and @<j>: <xpub>): a BIP-388 wallet policy requires pairwise distinct keys; use --format descriptor or --format bitcoin-core for this wallet` |
| `--format bip388` and a `--descriptor` key with a step before `/<0;1>/*` (e.g. `…xpub/5/<0;1>/*`) | ``--format bip388 cannot express the key <key> (a derivation step between the extended public key and `/<0;1>/*`): a BIP-388 key information entry is an extended public key with no path after it; use --format descriptor or --format bitcoin-core for this wallet`` |

## Advisories

The watch-only nature of export-wallet means there are no
argv-leakage advisories — no flag carries secret material. The
secret-bearing-slot-rejection refusals above prevent secret input
from reaching the assembled argv.
