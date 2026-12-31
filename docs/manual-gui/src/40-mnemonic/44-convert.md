# `mnemonic convert` {#mnemonic-convert}

Single-format conversion across the m-format constellation's
13-node typed graph: `phrase`, `entropy`, `xpub`, `xprv`, `wif`,
`fingerprint`, `path`, `ms1`, `mk1`, `bip38`, `minikey`,
`electrum-phrase`, `address`. One source via `--from <node>=<value>`;
one or more destinations via `--to <node>` (repeating). The CLI
walks the typed-graph edges to produce each requested output.

This is the GUI's most flexible subcommand: it covers every
single-format pivot (`phrase` → `ms1`, `entropy` → `mk1`, etc.)
that does not require the bundle's slot machinery. For
multi-output bundle assembly use [`mnemonic bundle`](#mnemonic-bundle)
instead; for share-splitting use the slip39 / seed-xor families.

:::danger
Several `--from` nodes are **secret-bearing**: `phrase`,
`entropy`, `xprv`, `wif`, `ms1`, `bip38`, `electrum-phrase`. The
canonical worked examples below use the all-`abandon` BIP-39 test
vector. **Never engrave or fund** any wallet derived from this
phrase. The [§14 Defense 2](#secret-handling) cold-node operational
warning applies whenever `--from` carries a secret-class node OR
when `--passphrase` / `--bip38-passphrase` is non-empty.
:::

> **GUI form:** see [GUI Forms › mnemonic › convert](#gui-form-mnemonic-convert).
>
> **Output:** the output pane masks this verb's stdout, when `--to` names a secret node type, until you tick **reveal** (see [Masked output](#secret-output-masking)); **Clear result** drops it.

## Outline {#mnemonic-convert-outline}

- [`--group-size`](#mnemonic-convert-group-size) — mstring display grouping width when emitting an `ms1`/`mk1` card (default 0, unbroken)
- [`--separator`](#mnemonic-convert-separator) — grouping separator for `--group-size` (default `space`)
- [`--from`](#mnemonic-convert-from) — source node `<name>=<value>` (required; secrecy is value-dependent)
- [`--to`](#mnemonic-convert-to) — destination node (required, repeating)
- [`--network`](#mnemonic-convert-network) — Bitcoin network
- [`--scheme`](#mnemonic-convert-scheme) — named wallet scheme (when `--to` involves derivation)
- [`--path`](#mnemonic-convert-path) — explicit BIP-32 derivation path
- [`--path-exact`](#mnemonic-convert-path-exact) — take a path without its hardening marks
- [`--language`](#mnemonic-convert-language) — BIP-39 wordlist (default `english`)
- [`--passphrase`](#mnemonic-convert-passphrase) — BIP-39 PBKDF2 passphrase (XOR with `--passphrase-stdin`)
- [`--bip38-passphrase`](#mnemonic-convert-bip38-passphrase) — BIP-38 Scrypt passphrase (XOR with `--bip38-passphrase-stdin`)
- [`--bip38-passphrase-stdin`](#mnemonic-convert-bip38-passphrase-stdin) — read `--bip38-passphrase` from stdin
- [`--passphrase-stdin`](#mnemonic-convert-passphrase-stdin) — read `--passphrase` from stdin
- [`--passphrase-exact`](#mnemonic-convert-passphrase-exact) — keep a space at an end of the passphrase
- [`--account`](#mnemonic-convert-account) — BIP-32 account index
- [`--fingerprint`](#mnemonic-convert-fingerprint) — master fingerprint (8 hex chars)
- [`--xpub-prefix`](#mnemonic-convert-xpub-prefix) — SLIP-0132 prefix override for `--to xpub`
- [`--electrum-version`](#mnemonic-convert-electrum-version) — Electrum seed-version selector
- [`--electrum-language`](#mnemonic-convert-electrum-language) — Electrum wordlist (distinct from `--language`)
- [`--script-type`](#mnemonic-convert-script-type) — script-type selector for `(Xpub, Address)` derivation
- [`--phrase-out-dir`](#mnemonic-convert-phrase-out-dir) — save the `phrase` output to a new owner-only file in this directory
- [`--name-with-passphrase-fp`](#mnemonic-convert-name-with-passphrase-fp) — add the passphrase-applied fingerprint to that file's name
- [`--json`](#mnemonic-convert-json) — emit JSON-shaped output

## `--group-size` {#mnemonic-convert-group-size}

mstring display grouping. When `convert` emits an `ms1` / `mk1` card
(`--to ms1` / `--to mk1`), inserts a separator every N characters to
ease engraving + read-aloud verification. `0` = unbroken, the
default since toolkit 0.104.0.
Display only — `--json` output stays unbroken. The same flag (with
`--separator`) is also accepted on
[`bundle`](#mnemonic-bundle-group-size). Has no effect for non-card
`--to` targets (e.g. `--to address`).

The GUI renders this as a Number widget; no `?` help-icon.

## `--separator` {#mnemonic-convert-separator}

The grouping separator inserted by `--group-size`. Default `space`.
Dropdown; the same single value as
[`bundle --separator`](#mnemonic-bundle-separator). The GUI renders
this flag with a `?` help-icon.

### Outline {#mnemonic-convert-separator-outline}

- [`space`](#mnemonic-convert-separator-space)

### `space` {#mnemonic-convert-separator-space}

See [`bundle --separator space`](#mnemonic-bundle-separator-space).

## `--from` {#mnemonic-convert-from}

The source node, in `<node>=<value>` form. Required. The GUI
renders this as a NodeValueComposite widget (a Dropdown selecting
the node + a text field for the value). Schema-`secret: false`
but secrecy is value-dependent: when the chosen node is in
`NodeType::is_secret_bearing()`'s true-arm
(`crates/mnemonic-toolkit/src/cmd/convert.rs:85-95`), the value
field renders as a `SecretLineEdit` and the run-confirm modal
fires.

Suffix `=-` reads the value from stdin. All 13 nodes accept
`=-` syntactically, but the GUI's secret widget treatment fires
only for nodes in `is_argv_secret_bearing()` (the 7 secret-class
nodes plus `minikey` per `cmd/convert.rs:107-109`). Public
nodes accept `=-` as a plain stdin pipe with no secret-widget
masking and no argv-leakage advisory.

### Outline {#mnemonic-convert-from-outline}

- [`phrase`](#mnemonic-convert-from-phrase)
- [`seedqr`](#mnemonic-convert-from-seedqr)
- [`entropy`](#mnemonic-convert-from-entropy)
- [`xpub`](#mnemonic-convert-from-xpub)
- [`xprv`](#mnemonic-convert-from-xprv)
- [`wif`](#mnemonic-convert-from-wif)
- [`fingerprint`](#mnemonic-convert-from-fingerprint)
- [`path`](#mnemonic-convert-from-path)
- [`ms1`](#mnemonic-convert-from-ms1)
- [`mk1`](#mnemonic-convert-from-mk1)
- [`bip38`](#mnemonic-convert-from-bip38)
- [`minikey`](#mnemonic-convert-from-minikey)
- [`electrum-phrase`](#mnemonic-convert-from-electrum-phrase)
- [`address`](#mnemonic-convert-from-address)

### `phrase` {#mnemonic-convert-from-phrase}

A BIP-39 mnemonic phrase. Secret-bearing. Length must be one of
12 / 15 / 18 / 21 / 24 words, each in the `--language` wordlist;
checksum must validate.

### `seedqr` {#mnemonic-convert-from-seedqr}

A SeedQR digit-string (input-only, v0.31.6+). Secret-bearing.
`seedqr=<digits>` decodes a 48 / 60 / 72 / 84 / 96-digit SeedQR string
to a BIP-39 phrase, then projects to any phrase-reachable target.
`seedqr` is a valid `--from` node only — it is NOT a valid `--to`
target (use the `mnemonic seedqr encode` subcommand to emit a
SeedQR digit-string). The same conversion is reachable via
`mnemonic seedqr decode --from seedqr=<digits>`.

### `entropy` {#mnemonic-convert-from-entropy}

Raw BIP-39 entropy as hex bytes. Secret-bearing. Length must be
one of 16 / 20 / 24 / 28 / 32 bytes (32-64 hex chars).

### `xpub` {#mnemonic-convert-from-xpub}

A BIP-32 extended public key. Public material; not secret. Use
when you have an xpub and want to derive an address, fingerprint,
or `mk1` representation.

### `xprv` {#mnemonic-convert-from-xprv}

A BIP-32 extended private key. Secret-bearing. Use when you
have an xprv and want to derive an xpub, wif, address, etc.

### `wif` {#mnemonic-convert-from-wif}

A WIF-encoded single private key. Secret-bearing. Use for
single-key conversions (no BIP-32 derivation tree).

### `fingerprint` {#mnemonic-convert-from-fingerprint}

An 8-hex-character master fingerprint. Public. Used as input on
certain edges (e.g., `mk` reconstruction from xpub plus
fingerprint plus path).

### `path` {#mnemonic-convert-from-path}

A BIP-32 derivation path string (e.g., `m/84'/0'/0'`). Public.

### `ms1` {#mnemonic-convert-from-ms1}

An `ms1` seed-secret card. Secret-bearing. Use to recover a
phrase, entropy, mk1, md1, or address from an engraved ms1.

### `mk1` {#mnemonic-convert-from-mk1}

An `mk1` key card. Public. Use to derive xpub +
fingerprint + path metadata, or to re-emit the mk1 in a different
SLIP-0132 prefix.

### `bip38` {#mnemonic-convert-from-bip38}

A BIP-38 encrypted private key. Secret-bearing. Requires
`--bip38-passphrase` to decrypt; the result is a `wif` or
derived form.

### `minikey` {#mnemonic-convert-from-minikey}

A Casascius mini-key (1990s-era short-form private key, distinct
from `bip38`). Secret-bearing. The argv-leakage advisory uses
the wider `is_argv_secret_bearing()` predicate that includes
`minikey` (per `cmd/convert.rs:107-109`); the narrower
`is_secret_bearing()` predicate that gates other secret machinery
does NOT include `minikey` (a deliberate v0.9.0 split documented
at the toolkit's `convert-minikey-stdout-redaction` FOLLOWUP).

### `electrum-phrase` {#mnemonic-convert-from-electrum-phrase}

An Electrum seed phrase (distinct from BIP-39 — uses the Electrum
wordlist + seed-version-prefix scheme). Secret-bearing. Pair with
`--electrum-version` and `--electrum-language` to disambiguate.

### `address` {#mnemonic-convert-from-address}

A Bitcoin address. Public. Useful only as a sanity-check pivot
(e.g., re-derive the address from a fingerprint+path+xpub combo
and assert byte-identical output).

## `--to` {#mnemonic-convert-to}

The destination node. Required, repeating. Same 13-node value-set
as `--from` but rendered as a Dropdown widget (no value field —
the value is computed from the source). For multi-output, add
multiple `--to` rows; the assembled argv emits one `--to <node>`
per row.

### Outline {#mnemonic-convert-to-outline}

- [`phrase`](#mnemonic-convert-to-phrase)
- [`entropy`](#mnemonic-convert-to-entropy)
- [`xpub`](#mnemonic-convert-to-xpub)
- [`xprv`](#mnemonic-convert-to-xprv)
- [`wif`](#mnemonic-convert-to-wif)
- [`fingerprint`](#mnemonic-convert-to-fingerprint)
- [`path`](#mnemonic-convert-to-path)
- [`ms1`](#mnemonic-convert-to-ms1)
- [`mk1`](#mnemonic-convert-to-mk1)
- [`bip38`](#mnemonic-convert-to-bip38)
- [`minikey`](#mnemonic-convert-to-minikey)
- [`electrum-phrase`](#mnemonic-convert-to-electrum-phrase)
- [`address`](#mnemonic-convert-to-address)

### `phrase` {#mnemonic-convert-to-phrase}

Emit a BIP-39 phrase. Refusal: `--to phrase` from a
non-entropy-bearing source is a one-way derivation barrier
(e.g., `--from xpub --to phrase`).

### `entropy` {#mnemonic-convert-to-entropy}

Emit raw BIP-39 entropy hex.

### `xpub` {#mnemonic-convert-to-xpub}

Emit a BIP-32 extended public key. Optionally pair with
`--xpub-prefix` (zpub, ypub, etc.) per SLIP-0132.

### `xprv` {#mnemonic-convert-to-xprv}

Emit a BIP-32 extended private key.

### `wif` {#mnemonic-convert-to-wif}

Emit a WIF single private key.

### `fingerprint` {#mnemonic-convert-to-fingerprint}

Emit an 8-hex-character master fingerprint. From an `xpub` or `xprv`
this works for the master key only: a key below the master is refused
(exit 2), because its own fingerprint is not the master's. Take the
master fingerprint from the signer, or from the seed (with the
wallet's BIP-39 passphrase, if it has one).

### `path` {#mnemonic-convert-to-path}

Emit a BIP-32 derivation path.

### `ms1` {#mnemonic-convert-to-ms1}

Emit an `ms1` seed-secret card.

### `mk1` {#mnemonic-convert-to-mk1}

Emit an `mk1` key card. Refusal: `--from xpub --to mk1`
is refused: `--to mk1 is not offered: make a key card with mk encode,
or all cards of a wallet with mnemonic bundle`. Supplying `--fingerprint` and `--path` does NOT unblock
this refusal.

### `bip38` {#mnemonic-convert-to-bip38}

Emit a BIP-38 encrypted private key. Requires
`--bip38-passphrase` for the encryption.

### `minikey` {#mnemonic-convert-to-minikey}

Emit a Casascius mini-key. Note: emitting a minikey from a
random secret is non-trivial (the minikey format requires a
specific entropy preprocessing) — the convert subcommand
supports the round-trip but production-grade minikey *generation*
is outside scope.

### `electrum-phrase` {#mnemonic-convert-to-electrum-phrase}

Emit an Electrum seed phrase.

### `address` {#mnemonic-convert-to-address}

Emit a Bitcoin address. Refusal: `--to address` from a phrase or
entropy without `--script-type` is refused (the script type
disambiguates which SegWit / Taproot derivation path applies).

## `--network` {#mnemonic-convert-network}

Same 4 values as [`mnemonic bundle --network`](#mnemonic-bundle-network).
There is no preset: Run stays off with `Choose the network first.`
until you choose one, and the chosen network always stands in the
command. A key source (xpub, xprv, mk1, WIF) of another network is
refused (exit 8).

### Outline {#mnemonic-convert-network-outline}

- [`mainnet`](#mnemonic-convert-network-mainnet)
- [`testnet`](#mnemonic-convert-network-testnet)
- [`signet`](#mnemonic-convert-network-signet)
- [`regtest`](#mnemonic-convert-network-regtest)

### `mainnet` {#mnemonic-convert-network-mainnet}

See [`mnemonic bundle --network mainnet`](#mnemonic-bundle-network-mainnet).

### `testnet` {#mnemonic-convert-network-testnet}

See [`mnemonic bundle --network testnet`](#mnemonic-bundle-network-testnet).

### `signet` {#mnemonic-convert-network-signet}

See [`mnemonic bundle --network signet`](#mnemonic-bundle-network-signet).

### `regtest` {#mnemonic-convert-network-regtest}

See [`mnemonic bundle --network regtest`](#mnemonic-bundle-network-regtest).

## `--scheme` {#mnemonic-convert-scheme}

Same 10 values as [`mnemonic bundle --scheme`](#mnemonic-bundle-scheme).
Used when `--to` involves derivation (e.g., `--to address` or
`--to xpub`) to disambiguate the BIP-32 path family. There is no
preset scheme.

### Outline {#mnemonic-convert-scheme-outline}

- [`bip44`](#mnemonic-convert-scheme-bip44)
- [`bip49`](#mnemonic-convert-scheme-bip49)
- [`bip84`](#mnemonic-convert-scheme-bip84)
- [`bip86`](#mnemonic-convert-scheme-bip86)
- [`wsh-multi`](#mnemonic-convert-scheme-wsh-multi)
- [`wsh-sortedmulti`](#mnemonic-convert-scheme-wsh-sortedmulti)
- [`sh-wsh-multi`](#mnemonic-convert-scheme-sh-wsh-multi)
- [`sh-wsh-sortedmulti`](#mnemonic-convert-scheme-sh-wsh-sortedmulti)
- [`tr-multi-a`](#mnemonic-convert-scheme-tr-multi-a)
- [`tr-sortedmulti-a`](#mnemonic-convert-scheme-tr-sortedmulti-a)

### `bip44` {#mnemonic-convert-scheme-bip44}

See [`mnemonic bundle --scheme bip44`](#mnemonic-bundle-scheme-bip44).

### `bip49` {#mnemonic-convert-scheme-bip49}

See [`mnemonic bundle --scheme bip49`](#mnemonic-bundle-scheme-bip49).

### `bip84` {#mnemonic-convert-scheme-bip84}

See [`mnemonic bundle --scheme bip84`](#mnemonic-bundle-scheme-bip84).

### `bip86` {#mnemonic-convert-scheme-bip86}

See [`mnemonic bundle --scheme bip86`](#mnemonic-bundle-scheme-bip86).

### `wsh-multi` {#mnemonic-convert-scheme-wsh-multi}

See [`mnemonic bundle --scheme wsh-multi`](#mnemonic-bundle-scheme-wsh-multi).

### `wsh-sortedmulti` {#mnemonic-convert-scheme-wsh-sortedmulti}

See [`mnemonic bundle --scheme wsh-sortedmulti`](#mnemonic-bundle-scheme-wsh-sortedmulti).

### `sh-wsh-multi` {#mnemonic-convert-scheme-sh-wsh-multi}

See [`mnemonic bundle --scheme sh-wsh-multi`](#mnemonic-bundle-scheme-sh-wsh-multi).

### `sh-wsh-sortedmulti` {#mnemonic-convert-scheme-sh-wsh-sortedmulti}

See [`mnemonic bundle --scheme sh-wsh-sortedmulti`](#mnemonic-bundle-scheme-sh-wsh-sortedmulti).

### `tr-multi-a` {#mnemonic-convert-scheme-tr-multi-a}

See [`mnemonic bundle --scheme tr-multi-a`](#mnemonic-bundle-scheme-tr-multi-a).

### `tr-sortedmulti-a` {#mnemonic-convert-scheme-tr-sortedmulti-a}

See [`mnemonic bundle --scheme tr-sortedmulti-a`](#mnemonic-bundle-scheme-tr-sortedmulti-a).

## `--path` {#mnemonic-convert-path}

An explicit BIP-32 derivation path string (e.g., `m/84'/0'/0'`).
Overrides the path derived from `--scheme` + `--account` +
`--script-type`. Use when the destination edge needs a non-default
path (e.g., for cosigner-derivation pivots). A path that begins with 44,
45, 48, 49, 84, 86, 87, 352 or 270028 and lacks a hardening mark (`h` or `'`)
on the purpose, coin type, account (for 270028 the seat), (for 48) script type or
(for 352) the step after the account is refused (exit 2; under 45 only the purpose counts), and the message prints the path that was probably meant.
[`--path-exact`](#mnemonic-convert-path-exact) takes such a path as it stands.

## `--path-exact` {#mnemonic-convert-path-exact}

Checkbox. A path that begins with 44, 45, 48, 49, 84, 86, 87, 352 or
270028 and has no hardening mark (`h` or `'`) on the purpose, coin type,
account (for 270028 the seat), (for 48) script type or (for 352) the step
after the account is refused (exit 2; under 45 only the purpose counts). Mostly a
mark was lost when the path was copied, and the message prints the path
that was probably meant. Tick the box only when you know that your wallet
was made on the path exactly as written,
here in [`--path`](#mnemonic-convert-path). Without the marks it is another
wallet, one that no other wallet program shows by itself; so never tick it
only to get past the message. The box is never saved.

## `--language` {#mnemonic-convert-language}

BIP-39 wordlist for parsing `--from phrase=` input AND for
emitting `--to phrase` output. Same 10 values as
[`mnemonic bundle --language`](#mnemonic-bundle-language).

### Outline {#mnemonic-convert-language-outline}

- [`english`](#mnemonic-convert-language-english)
- [`simplifiedchinese`](#mnemonic-convert-language-simplifiedchinese)
- [`traditionalchinese`](#mnemonic-convert-language-traditionalchinese)
- [`czech`](#mnemonic-convert-language-czech)
- [`french`](#mnemonic-convert-language-french)
- [`italian`](#mnemonic-convert-language-italian)
- [`japanese`](#mnemonic-convert-language-japanese)
- [`korean`](#mnemonic-convert-language-korean)
- [`portuguese`](#mnemonic-convert-language-portuguese)
- [`spanish`](#mnemonic-convert-language-spanish)
- [`(none)`](#mnemonic-convert-language-)

### `english` {#mnemonic-convert-language-english}

See [`mnemonic bundle --language english`](#mnemonic-bundle-language-english).

### `simplifiedchinese` {#mnemonic-convert-language-simplifiedchinese}

See [`mnemonic bundle --language simplifiedchinese`](#mnemonic-bundle-language-simplifiedchinese).

### `traditionalchinese` {#mnemonic-convert-language-traditionalchinese}

See [`mnemonic bundle --language traditionalchinese`](#mnemonic-bundle-language-traditionalchinese).

### `czech` {#mnemonic-convert-language-czech}

See [`mnemonic bundle --language czech`](#mnemonic-bundle-language-czech).

### `french` {#mnemonic-convert-language-french}

See [`mnemonic bundle --language french`](#mnemonic-bundle-language-french).

### `italian` {#mnemonic-convert-language-italian}

See [`mnemonic bundle --language italian`](#mnemonic-bundle-language-italian).

### `japanese` {#mnemonic-convert-language-japanese}

See [`mnemonic bundle --language japanese`](#mnemonic-bundle-language-japanese).

### `korean` {#mnemonic-convert-language-korean}

See [`mnemonic bundle --language korean`](#mnemonic-bundle-language-korean).

### `portuguese` {#mnemonic-convert-language-portuguese}

See [`mnemonic bundle --language portuguese`](#mnemonic-bundle-language-portuguese).

### `spanish` {#mnemonic-convert-language-spanish}

See [`mnemonic bundle --language spanish`](#mnemonic-bundle-language-spanish).

### `(none)` {#mnemonic-convert-language-}

The preset of a new form: no `--language` is sent, and the program uses
its default, `english`, unless the input names a language itself. A form
that an earlier version saved still holds `english`: set it to `(none)`
once.

## `--passphrase` {#mnemonic-convert-passphrase}

The BIP-39 PBKDF2 passphrase (the "25th word"). Schema-`secret: true`.
XOR with `--passphrase-stdin` (the conditional-visibility engine
disables one when the other has a value).

## `--bip38-passphrase` {#mnemonic-convert-bip38-passphrase}

The BIP-38 Scrypt passphrase. **Distinct from `--passphrase`** —
they are two different cryptographic channels and a v0.8 BREAKING
change separated them. Use when `--from bip38` (decryption) or
`--to bip38` (encryption). Schema-`secret: true`. XOR with
`--bip38-passphrase-stdin`.

## `--bip38-passphrase-stdin` {#mnemonic-convert-bip38-passphrase-stdin}

Boolean. Read `--bip38-passphrase` from stdin (raw, NULL-byte
preserving). Closes the BIP-38 V3 spec NULL-byte argv gap.
Schema-`secret: true`. XOR with `--bip38-passphrase`.

## `--passphrase-stdin` {#mnemonic-convert-passphrase-stdin}

Boolean. Read `--passphrase` from stdin (raw, NULL-byte
preserving). Schema-`secret: true`. XOR with `--passphrase`.

## `--passphrase-exact` {#mnemonic-convert-passphrase-exact}

Checkbox. Tick it only when a space at the start or end is really part of
your passphrase. Without it such a passphrase is refused (exit 8), so
nothing is made from a passphrase with a stray space. With the space and
without it are two different wallets. It is about the BIP-39
passphrase, and applies when an output is derived from it.
A passphrase outside 1 to 100 printable ASCII characters (with a tab or a
line break, for one) is refused with or without this box. The box is never
saved.

## `--account` {#mnemonic-convert-account}

BIP-32 account index (default 0). Range 0..2_147_483_647.
Read only by `--to xpub` / `--to xprv` from a phrase, SeedQR or entropy source without `--path`; a non-zero
value is refused (exit 64) together with `--path`, or where no requested target reads it.

## `--fingerprint` {#mnemonic-convert-fingerprint}

A master fingerprint (8 hex chars). Used as input on certain
edges where the destination needs origin metadata that the
source does not supply (e.g., `--from xpub --to mk1` requires
`--fingerprint` and `--path` to construct the mk1 origin block).

## `--xpub-prefix` {#mnemonic-convert-xpub-prefix}

SLIP-0132 prefix override for `--to xpub`. Allowed values
include the BIP-44 family (`xpub`, `ypub`, `zpub`, `Ypub`,
`Zpub`) and the testnet equivalents (`tpub`, `upub`, `vpub`,
`Upub`, `Vpub`). When omitted, defaults to the prefix that
matches the active `--scheme` + `--network`.

## `--electrum-version` {#mnemonic-convert-electrum-version}

Dropdown. Electrum seed-version selector for the
`(Entropy, ElectrumPhrase)` edge. Two allowed values; **2FA
versions are explicitly refused** (per
`crates/mnemonic-toolkit/src/cmd/convert.rs:272-286`'s
`parse_electrum_version_arg`).
The box is grey unless the conversion makes an Electrum phrase.

### Outline {#mnemonic-convert-electrum-version-outline}

- [`standard`](#mnemonic-convert-electrum-version-standard)
- [`segwit`](#mnemonic-convert-electrum-version-segwit)

### `standard` {#mnemonic-convert-electrum-version-standard}

Electrum's "standard" seed-version (legacy P2PKH derivation).

### `segwit` {#mnemonic-convert-electrum-version-segwit}

Electrum's "segwit" seed-version (P2WPKH derivation).

## `--electrum-language` {#mnemonic-convert-electrum-language}

Electrum-specific wordlist (distinct from `--language` which is
BIP-39's set). Accepts `english` plus 4 non-English options. Used
only with `--from electrum-phrase` or `--to electrum-phrase`; the box
is grey where no conversion reads it.

## `--script-type` {#mnemonic-convert-script-type}

Dropdown. Script-type selector for `(Xpub, Address)` derivation
— disambiguates which SegWit / Taproot family the address belongs
to. Required when `--to address` and the source does not
unambiguously imply the script type. The form presets no script type:
the list starts empty (`(none)` sends nothing).

### Outline {#mnemonic-convert-script-type-outline}

- [`(none)`](#mnemonic-convert-script-type-)
- [`p2pkh`](#mnemonic-convert-script-type-p2pkh)
- [`p2wpkh`](#mnemonic-convert-script-type-p2wpkh)
- [`p2sh-p2wpkh`](#mnemonic-convert-script-type-p2sh-p2wpkh)
- [`p2tr`](#mnemonic-convert-script-type-p2tr)

### `(none)` {#mnemonic-convert-script-type-}

Nothing chosen: what the form starts with. No `--script-type` is sent.

### `p2pkh` {#mnemonic-convert-script-type-p2pkh}

Legacy single-signature P2PKH (BIP-44 family). Address prefix `1` on
mainnet, `m` or `n` on the test networks.

### `p2wpkh` {#mnemonic-convert-script-type-p2wpkh}

Native SegWit P2WPKH (BIP-84 family). Address prefix `bc1q` on
mainnet.

### `p2sh-p2wpkh` {#mnemonic-convert-script-type-p2sh-p2wpkh}

Nested P2SH-P2WPKH (BIP-49 family). Address prefix `3` on
mainnet.

### `p2tr` {#mnemonic-convert-script-type-p2tr}

Taproot P2TR (BIP-86 family). Address prefix `bc1p` on mainnet.

## `--json` {#mnemonic-convert-json}

Boolean. Emit each `--to` output as a JSON envelope instead of
plain stdout. The envelope shape is `{"node": "<name>", "value":
"<...>"}` per output, joined as a JSON array when multiple
`--to` rows are present.
Under the CLI's `--phrase-out-dir` (below) the envelope's
`schema_version` is `"2"` and the phrase entry is `{"node":
"phrase", "path": "<file>", "already_saved": <bool>}` with no
`value`; without it the envelope is unchanged (`"1"`).

## `--phrase-out-dir` {#mnemonic-convert-phrase-out-dir}

Path. Writes the `phrase` output to a new owner-only (`0600`) file in
an existing directory instead of stdout, named
`seed-<YYYY-MM-DD>-<fingerprint>[-<language>].txt` (local date; the
master fingerprint of the words with an empty passphrase). The file
holds the bare words and one newline, so `bundle --slot @0.phrase=-`
reads it back. It never replaces anything: the same words already
there print `already saved`; anything else there is refused (exit 8).
It needs `--to phrase`. The full rules are in the user manual's
`mnemonic convert` chapter.

## `--name-with-passphrase-fp` {#mnemonic-convert-name-with-passphrase-fp}

Boolean. Adds the passphrase-applied master fingerprint to the
`--phrase-out-dir` file name, after the raw one. It needs
`--phrase-out-dir` and a non-empty `--passphrase`, which is never
written to the file or the name. It gives anyone holding the file an
offline passphrase checker.

## Worked example — phrase → ms1

This is the same conversion shown in chapter 32's tour
walkthrough.

1. **mnemonic** tab; pick **Convert (between formats)**.
2. `--from`: pick `phrase` from the node Dropdown; paste the
   canonical phrase into the value field:

   ```text
   abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about
   ```

3. `--to`: pick `ms1`.
4. `--network`: choose `mainnet`. Leave all other flags empty.
5. Click **Run**. The run-confirm modal appears (the `phrase`
   node is secret-class). Click **Run** in the modal.

Output panel stdout:

```{.text include="44-convert-phrase-to-ms1.out"}
ms1: ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
```

The output is the canonical `ms1` for the all-`abandon` vector,
emitted with the `ms1:` label prefix, unbroken (the default
`--group-size 0`; set `5` for five-character engraving blocks). The
string `ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f`
is byte-identical to the bundle output and to the
`docs/manual/src/40-cli-reference/43-ms.md:40` reference.

## Worked example — an address from an xpub

1. `--from`: `xpub` with the canonical mainnet BIP-84 account xpub
   (extract from `mk decode <canonical mk1>`).
2. `--to`: `address`.
3. `--network`: choose `mainnet`.
4. `--script-type`: `p2wpkh`; `--path`: `m/0/0` (below the account
   key).
5. **Run** (no modal — xpub source is public).

Output panel stdout:

```text
address: bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu
```

Do not add `fingerprint` to the `--to` rows here. An account xpub cannot
give the master fingerprint, and the CLI refuses (exit 2) rather than print
the account key's own, which no signer would find.

## Refusals

The `convert` command's edge graph has many one-way barriers and
sibling-format pivots that cannot be performed as single-format
conversions. The toolkit emits specific refusal classes:

| Trigger | Refusal class |
|---|---|
| `--to <X>` from a `--from <Y>` where the edge is cryptographically one-way | `--to X is cryptographically unrecoverable from --from Y (one-way derivation barrier)` (per `cmd/convert.rs::refusal_one_way`) |
| `--from <X> --to <Y>` is a sibling-format pivot (multi-output bundle) | `--from X --to Y is a sibling-format pivot, not a single-format conversion. Use 'mnemonic bundle' instead.` (per `refusal_sibling_pivot`) |
| `--from xpub --to mk1` (any arguments) | `--to mk1 is not offered: make a key card with mk encode, or all cards of a wallet with mnemonic bundle` |
| `--to address` from `phrase`/`entropy` without `--script-type` | `refusal_address_no_script_type` — directs the user to supply `--script-type p2wpkh` / `p2sh-p2wpkh` / `p2tr` |
| `--electrum-version standard-2fa` (or `segwit-2fa` / `101` / `102`) | `electrum 2FA seed-versions are not supported` (per `convert.rs:272-286`) |
| `--passphrase` AND `--passphrase-stdin` | clap-level `conflicts_with` |
| `--bip38-passphrase` AND `--bip38-passphrase-stdin` | clap-level `conflicts_with` |
| `--from <node>=<empty>` | `--from <name> value is empty; supply a non-empty value (or '-' to read from stdin)` |

The full edge-by-edge refusal matrix is documented in the SPEC's
typed-graph appendix; the CLI manual at
`docs/manual/src/40-cli-reference/41-mnemonic.md` `convert`
section cross-references each edge.

## Advisories

The `warning:` strings below are byte-exact mirrors of the toolkit's
`secret_advisory.rs::secret_in_argv_warning` (seeds) and
`passphrase_input.rs` (passphrases). A seed-bearing
`--from` uses the
`warning: secret material on argv ({flag}) — pipe via {alternative} to avoid /proc/$PID/cmdline exposure`
form; a passphrase uses the form that names its private spellings
(`-`, `-stdin`, `@env:VAR`). None fires on a Linux GUI run, which puts
no secret on the command line (see [Secret channels](#secret-channels)).

| Trigger | Stderr advisory |
|---|---|
| Inline `--from <secret-class>=<value>` | `warning: secret material on argv (--from <name>=) — pipe via --from <name>=- to avoid /proc/$PID/cmdline exposure` |
| Inline `--passphrase <value>` | `warning: secret material on argv (--passphrase) — read it privately with --passphrase - or --passphrase-stdin (stdin), or --passphrase @env:VAR (environment variable)` |
| Inline `--bip38-passphrase <value>` | `warning: secret material on argv (--bip38-passphrase) — read it privately with --bip38-passphrase - or --bip38-passphrase-stdin (stdin), or --bip38-passphrase @env:VAR (environment variable)` |
| `--from minikey=<value>` (the wider `is_argv_secret_bearing` predicate fires here, even though `is_secret_bearing` returns false) | argv-leakage advisory in the same `pipe via` format as the secret-class rows above |
