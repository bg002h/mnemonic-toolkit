# `mnemonic restore` {#mnemonic-restore}

Take **secret seed material + an optional BIP-39 passphrase** and emit
a **watch-only "restore document"**: a verification block leading with
the master fingerprint (the passphrase-correctness oracle) and the
first receive address(es), followed by the concrete single-sig
descriptor(s) for BIP-44/49/84/86. Restore is **read-only /
watch-only-out** — it emits xpub / fingerprint / addresses / descriptor
only and NEVER any private material (`xprv` / WIF). It does not sign.

Two modes. *Single-sig* (the default, `--from <seed>`) emits the
BIP-44/49/84/86 descriptors. *Multisig-cosigner* (`--md1 <card>`)
reconstructs the concrete watch-only multisig descriptor from the
shared wallet-policy `md1` card alone — the card already carries every
cosigner's public key, so `--from` / `--cosigner` are *optional
cross-check* inputs, not build inputs. A **keyless multisig / general
TEMPLATE `md1`** (no concrete keys, from
[`bundle --md1-form=template`](#mnemonic-bundle-md1-form-template)) is
*not* a refusal — it is **completed** by re-supplying the keys via the
`--from` / `--cosigner` / `--account` and search flags below.

\index{mnemonic restore}

:::danger
The worked example uses the canonical all-`abandon` BIP-39 test vector.
**Never engrave or fund** a wallet derived from this phrase — chain
watchers have swept it continuously since 2017. The literal secret — the `--from` own-seed and any `--passphrase` —
is never drawn in the Preview or the run-confirm modal: on Linux both go to `mnemonic` privately
(`phrase=@env:MNEMONIC_GUI_S0`, `--passphrase-stdin`) and the
run-confirm modal shows only those references; on macOS and Windows the field is disabled (see [§14 Defense 2](#secret-handling) for the
masking semantics and the residual flag-name exposure). Restore is
watch-only-out: no `xprv` / WIF / seed reaches stdout, stderr, or
`--json`. The cold/airgapped operational practice remains good hygiene
for every secret-bearing invocation.
:::

> **GUI form:** see [GUI Forms › mnemonic › restore](#gui-form-mnemonic-restore).

## Outline {#mnemonic-restore-outline}

- [`--from`](#mnemonic-restore-from) — seed source `ms1=`/`phrase=`/`entropy=`/`seedqr=` (required for single-sig)
- [`--format`](#mnemonic-restore-format) — importable wallet-software payload via an `export-wallet` emitter
- [`--scheme`](#mnemonic-restore-scheme) — restrict to a single single-sig wallet scheme
- [`--network`](#mnemonic-restore-network) — Bitcoin network (no preset: choose one)
- [`--language`](#mnemonic-restore-language) — BIP-39 wordlist for `phrase=` / `seedqr=` (default `english`)
- [`--account`](#mnemonic-restore-account) — BIP-32 account index(es) (default 0)
- [`--count`](#mnemonic-restore-count) — number of first-receive addresses to show per wallet type (default 1)
- [`--origin`](#mnemonic-restore-origin) — explicit BIP-32 origin path for a keyless single-sig template `md1`, or `@N=m/...` for a keyed `md1` key whose card carries none
- [`--expect-wallet-id`](#mnemonic-restore-expect-wallet-id) — expected `WalletPolicyId` hex prefix for template-completion
- [`--expect-fingerprint`](#mnemonic-restore-expect-fingerprint) — reference master fingerprint (mismatch → exit 1)
- [`--expect-xpub`](#mnemonic-restore-expect-xpub) — reference account xpub (requires `--scheme`)
- [`--accept-tie-mismatch`](#mnemonic-restore-accept-tie-mismatch) — go on when no key card names the wallet that these keys make
- [`--allow-mismatch`](#mnemonic-restore-allow-mismatch) — emit descriptors even when a reference does not match
- [`--passphrase`](#mnemonic-restore-passphrase) — BIP-39 mnemonic-extension passphrase (XOR with `--passphrase-stdin`)
- [`--passphrase-stdin`](#mnemonic-restore-passphrase-stdin) — read `--passphrase` from stdin
- [`--out`](#mnemonic-restore-out) — write the stdout content to a new file (`-` = stdout, default)
- [`--json`](#mnemonic-restore-json) — emit a single structured JSON object on stdout
- [`--md1`](#mnemonic-restore-md1) — the shared wallet-policy `md1` card chunk(s) (multisig mode; repeating)
- [`--cosigner`](#mnemonic-restore-cosigner) — cross-check / unassigned cosigner key (multisig mode; repeating)
- [`--own-account-max`](#mnemonic-restore-own-account-max) — RANGE fallback for the own seed's account(s)
- [`--search-cosigner-subset`](#mnemonic-restore-search-cosigner-subset) — opt-in bounded cosigner-subset search
- [`--search-address`](#mnemonic-restore-search-address) — a known address triggers address-search for template completion
- [`--search-addr-min`](#mnemonic-restore-search-addr-min) — inclusive lower address index for `--search-address` (default 0)
- [`--search-addr-max`](#mnemonic-restore-search-addr-max) — exclusive upper address index for `--search-address` (default 20)
- [`--search-chain`](#mnemonic-restore-search-chain) — which BIP-32 change-chain `--search-address` scans
- [`--allow-search-time`](#mnemonic-restore-allow-search-time) — deprecated and ignored; leave it empty
- [`--recalibrate-threads`](#mnemonic-restore-recalibrate-threads) — re-measure this machine's search-thread count

## `--from` {#mnemonic-restore-from}

For an ms1 seed use the protected input field or an environment reference.
Never paste the card into a shell command. If the CLI warns about command
history, check the input channel before continuing.

The seed source, in `<node>=<value>` form. One of `ms1=<v>` /
`phrase=<v>` / `entropy=<hex>` / `seedqr=<digits>`; on the command
line the value supports `@env:VAR` and `-` (stdin). In a GUI field,
`@env:VAR` is read by the GUI itself and `-` is refused (the GUI has
no stdin to forward); see [Secret channels](#secret-channels-typed-sentinels).
Non-seed nodes (`xpub` / `xprv` / `wif` /
…) are refused — restore needs a master secret. REQUIRED for single-sig
restore **and for multisig-template completion** (the OWN seed);
OPTIONAL in keyed-multisig (`--md1`) mode, where it cross-checks the
own cosigner position (inferred by matching the derived key against the
md1's slots).

The GUI renders this as one text field, with no node drop-down: write
the node and `=` in front of the value, as in `phrase=abandon … about`.
Without it Run stays off with
`Write what this is in front of the value: phrase= for seed words, ms1= for a seed card.`
The value is the master secret, and a run with it raises the
run-confirm modal, which shows
`phrase=-` on Linux (the phrase goes on stdin; it is
`phrase=@env:MNEMONIC_GUI_S0` when another secret of the run, such as a
`--passphrase` with its own stdin switch, already has stdin); on macOS
and Windows the field is disabled.
On the command line the suffix `=-` reads from stdin; in the GUI a
typed `-` is refused.

## `--format` {#mnemonic-restore-format}

Emit an importable wallet-software payload via an
[`export-wallet`](#mnemonic-export-wallet) emitter, instead of the
plain restore document. Dropdown; thirteen values. For single-sig this
REQUIRES a single `--scheme` (one-descriptor-in / one-out);
`--format` with no `--scheme` → exit 64. For multisig (`--md1`) mode
the payload class matches `export-wallet --scheme <multisig>
--format <X>`, built from the reconstructed cosigner keys + threshold —
`--md1` mode needs NO `--scheme` for `--format` (the multisig shape
comes from the card; a single-sig `--scheme` there is refused, so
select [`(none)`](#mnemonic-restore-scheme-)).
When set, the importable payload goes to stdout and the verification
block goes to stderr so the payload pipes cleanly; with `--json` the
payload is embedded as the `import_payload` field. The GUI renders this
flag with a `?` help-icon.

The list starts empty, `(none)`: no format is preset. Restore then
gives the plain restore document, as text, and not an importable
Bitcoin Core file; choose `bitcoin-core` here when you want that file.

### Outline {#mnemonic-restore-format-outline}

- [`bitcoin-core`](#mnemonic-restore-format-bitcoin-core)
- [`bip388`](#mnemonic-restore-format-bip388)
- [`coldcard`](#mnemonic-restore-format-coldcard)
- [`coldcard-multisig`](#mnemonic-restore-format-coldcard-multisig)
- [`jade`](#mnemonic-restore-format-jade)
- [`sparrow`](#mnemonic-restore-format-sparrow)
- [`specter`](#mnemonic-restore-format-specter)
- [`electrum`](#mnemonic-restore-format-electrum)
- [`green`](#mnemonic-restore-format-green)
- [`bsms`](#mnemonic-restore-format-bsms)
- [`descriptor`](#mnemonic-restore-format-descriptor)
- [`bitcoin-core-addresses`](#mnemonic-restore-format-bitcoin-core-addresses)
- [`coldcard-edge`](#mnemonic-restore-format-coldcard-edge)
- [`(none)`](#mnemonic-restore-format-)

### `(none)` {#mnemonic-restore-format-}

No format sent: what the form starts with.

### `bitcoin-core` {#mnemonic-restore-format-bitcoin-core}

Bitcoin Core `importdescriptors` JSON. See
[`export-wallet --format bitcoin-core`](#mnemonic-export-wallet-format-bitcoin-core).

### `bitcoin-core-addresses` {#mnemonic-restore-format-bitcoin-core-addresses}

The [`export-wallet --format bitcoin-core-addresses`](#mnemonic-export-wallet-format-bitcoin-core-addresses)
emitter: an `addr()` watch list for Bitcoin Core rather than the
descriptor, the one Core route for a wallet with a signature-free spend
path.

### `bip388` {#mnemonic-restore-format-bip388}

BIP-388 wallet-policy JSON. See
[`export-wallet --format bip388`](#mnemonic-export-wallet-format-bip388).
For a general taproot policy card this format refuses (no named-template
form); such a card emits `descriptor` / `bitcoin-core` only.
A NUMS taproot multisig card, and a card whose policy uses one public key more than
once, refuse it too (exit 2): BIP-388 allows only `@N` key placeholders and requires pairwise distinct keys.

### `coldcard` {#mnemonic-restore-format-coldcard}

Coldcard generic JSON. See
[`export-wallet --format coldcard`](#mnemonic-export-wallet-format-coldcard).

### `coldcard-multisig` {#mnemonic-restore-format-coldcard-multisig}

Coldcard multisig text. See
[`export-wallet --format coldcard-multisig`](#mnemonic-export-wallet-format-coldcard-multisig).

### `coldcard-edge` {#mnemonic-restore-format-coldcard-edge}

Refused by restore (exit 64): restore does not run the Coldcard Edge
checks. Restore with `descriptor`, then pass that descriptor to
[`export-wallet --format coldcard-edge`](#mnemonic-export-wallet-format-coldcard-edge).

### `jade` {#mnemonic-restore-format-jade}

Blockstream Jade. See
[`export-wallet --format jade`](#mnemonic-export-wallet-format-jade).

### `sparrow` {#mnemonic-restore-format-sparrow}

Sparrow wallet JSON. See
[`export-wallet --format sparrow`](#mnemonic-export-wallet-format-sparrow).

### `specter` {#mnemonic-restore-format-specter}

Specter Desktop. In multisig restore `specter` is refused (it needs a
wallet name, which multisig restore does not take). See
[`export-wallet --format specter`](#mnemonic-export-wallet-format-specter).

### `electrum` {#mnemonic-restore-format-electrum}

Electrum's JSON wallet format. See
[`export-wallet --format electrum`](#mnemonic-export-wallet-format-electrum).

### `green` {#mnemonic-restore-format-green}

Blockstream Green. In multisig restore `green` is refused (Green has no
file-import multisig support, and explicitly refuses a general taproot
policy card because Green's file-import surface is singlesig-only). See
[`export-wallet --format green`](#mnemonic-export-wallet-format-green).

### `bsms` {#mnemonic-restore-format-bsms}

BSMS Round-2 (BIP-129). The default descriptor-driven format for the
non-taproot multisig arms. See
[`export-wallet --format bsms`](#mnemonic-export-wallet-format-bsms).

### `descriptor` {#mnemonic-restore-format-descriptor}

A bare BIP-380 descriptor. See
[`export-wallet --format descriptor`](#mnemonic-export-wallet-format-descriptor).

## `--scheme` {#mnemonic-restore-scheme}

Restrict single-sig restore to a single wallet type; omit to emit all
four (`bip44` / `bip49` / `bip84` / `bip86`). In single-sig mode a
multisig template is refused (single-sig restore reconstructs multisig
from `--md1`, not `--scheme`). Beside `--md1` the value must be the type
of the card (exit 2 otherwise); a single-sig value beside a card that holds
its keys is refused, the type of the card too (exit 64). The same 10 values as
[`bundle --scheme`](#mnemonic-bundle-scheme), **plus** the GUI-only
`(none)` unset sentinel below; without `--md1` only the four single-sig
values are taken. On
a fresh form no scheme is chosen; `(none)` undoes a choice.
`bundle`'s `--scheme` has no such sentinel — export-wallet
and restore carry it; bundle / verify-bundle / convert stay at 10. The
GUI renders this flag with a `?` help-icon.

### Outline {#mnemonic-restore-scheme-outline}

- [`bip44`](#mnemonic-restore-scheme-bip44)
- [`bip49`](#mnemonic-restore-scheme-bip49)
- [`bip84`](#mnemonic-restore-scheme-bip84)
- [`bip86`](#mnemonic-restore-scheme-bip86)
- [`wsh-multi`](#mnemonic-restore-scheme-wsh-multi)
- [`wsh-sortedmulti`](#mnemonic-restore-scheme-wsh-sortedmulti)
- [`sh-wsh-multi`](#mnemonic-restore-scheme-sh-wsh-multi)
- [`sh-wsh-sortedmulti`](#mnemonic-restore-scheme-sh-wsh-sortedmulti)
- [`tr-multi-a`](#mnemonic-restore-scheme-tr-multi-a)
- [`tr-sortedmulti-a`](#mnemonic-restore-scheme-tr-sortedmulti-a)
- [`(none)`](#mnemonic-restore-scheme-)

### `bip44` {#mnemonic-restore-scheme-bip44}

See [`bundle --scheme bip44`](#mnemonic-bundle-scheme-bip44).

### `bip49` {#mnemonic-restore-scheme-bip49}

See [`bundle --scheme bip49`](#mnemonic-bundle-scheme-bip49).

### `bip84` {#mnemonic-restore-scheme-bip84}

See [`bundle --scheme bip84`](#mnemonic-bundle-scheme-bip84).

### `bip86` {#mnemonic-restore-scheme-bip86}

See [`bundle --scheme bip86`](#mnemonic-bundle-scheme-bip86).

### `wsh-multi` {#mnemonic-restore-scheme-wsh-multi}

A multisig value — refused for single-sig restore (reconstruct multisig
via `--md1`). See [`bundle --scheme wsh-multi`](#mnemonic-bundle-scheme-wsh-multi).

### `wsh-sortedmulti` {#mnemonic-restore-scheme-wsh-sortedmulti}

Multisig — refused for single-sig restore. See
[`bundle --scheme wsh-sortedmulti`](#mnemonic-bundle-scheme-wsh-sortedmulti).

### `sh-wsh-multi` {#mnemonic-restore-scheme-sh-wsh-multi}

Multisig — refused for single-sig restore. See
[`bundle --scheme sh-wsh-multi`](#mnemonic-bundle-scheme-sh-wsh-multi).

### `sh-wsh-sortedmulti` {#mnemonic-restore-scheme-sh-wsh-sortedmulti}

Multisig — refused for single-sig restore. See
[`bundle --scheme sh-wsh-sortedmulti`](#mnemonic-bundle-scheme-sh-wsh-sortedmulti).

### `tr-multi-a` {#mnemonic-restore-scheme-tr-multi-a}

Multisig — refused for single-sig restore. See
[`bundle --scheme tr-multi-a`](#mnemonic-bundle-scheme-tr-multi-a).

### `tr-sortedmulti-a` {#mnemonic-restore-scheme-tr-sortedmulti-a}

Multisig — refused for single-sig restore. See
[`bundle --scheme tr-sortedmulti-a`](#mnemonic-bundle-scheme-tr-sortedmulti-a).

### `(none)` {#mnemonic-restore-scheme-}

The empty-string unset sentinel — **no template selected**. Like
[`export-wallet --scheme (none)`](#mnemonic-export-wallet-scheme-),
it is an **appended** entry the reader selects deliberately, to undo a
scheme choice (a fresh form already has none). Choosing `(none)`
clears `--scheme` from the assembled argv and flips
`has_value("--scheme")` to false. Its restore semantics differ from
export-wallet's, and depend on the restore mode:

- **Single-sig restore** (`--from <seed>`, no `--md1`): `(none)` is the
  honest "emit all four" affordance — with no `--scheme`, restore
  emits the full `bip44` / `bip49` / `bip84` / `bip86` descriptor set
  (the flag's own omit-to-emit-all default), rather than restricting to
  one wallet type.
- **Multisig-cosigner restore** (`--md1 <card>`): `(none)` **removes a
  single-sig template the CLI refuses**. A single-sig `--scheme` in
  `--md1` mode is a mode violation — `mnemonic restore --md1 … --scheme
  bip84` **exits 2**. The form presets no scheme, so a multisig restore
  from the `md1` card alone needs nothing done here; selecting
  `(none)` removes a scheme chosen earlier.

Like export-wallet's, it is a GUI-render-scoped affordance only — the
toolkit's projected conditional rules are unchanged; it emits no
`--scheme` token and never leaks an empty string into the argv echo or
the masked copy-command string.

## `--network` {#mnemonic-restore-network}

The Bitcoin network. There is no preset: Run stays off with
`Choose the network first.` until you choose one. Same 4 values +
descriptions as [`bundle --network`](#mnemonic-bundle-network). The GUI
renders this flag with a `?` help-icon.

### Outline {#mnemonic-restore-network-outline}

- [`mainnet`](#mnemonic-restore-network-mainnet)
- [`testnet`](#mnemonic-restore-network-testnet)
- [`signet`](#mnemonic-restore-network-signet)
- [`regtest`](#mnemonic-restore-network-regtest)

### `mainnet` {#mnemonic-restore-network-mainnet}

See [`bundle --network mainnet`](#mnemonic-bundle-network-mainnet).

### `testnet` {#mnemonic-restore-network-testnet}

See [`bundle --network testnet`](#mnemonic-bundle-network-testnet).

### `signet` {#mnemonic-restore-network-signet}

See [`bundle --network signet`](#mnemonic-bundle-network-signet).

### `regtest` {#mnemonic-restore-network-regtest}

See [`bundle --network regtest`](#mnemonic-bundle-network-regtest).

## `--language` {#mnemonic-restore-language}

The BIP-39 wordlist for `phrase=` / `seedqr=` input. Default `english`.
A `mnem`-kind `ms1` carries its own wire language; a conflicting
`--language` is refused. Same 10 values as
[`bundle --language`](#mnemonic-bundle-language). The GUI renders this
flag with a `?` help-icon.

### Outline {#mnemonic-restore-language-outline}

- [`english`](#mnemonic-restore-language-english)
- [`simplifiedchinese`](#mnemonic-restore-language-simplifiedchinese)
- [`traditionalchinese`](#mnemonic-restore-language-traditionalchinese)
- [`czech`](#mnemonic-restore-language-czech)
- [`french`](#mnemonic-restore-language-french)
- [`italian`](#mnemonic-restore-language-italian)
- [`japanese`](#mnemonic-restore-language-japanese)
- [`korean`](#mnemonic-restore-language-korean)
- [`portuguese`](#mnemonic-restore-language-portuguese)
- [`spanish`](#mnemonic-restore-language-spanish)
- [`(none)`](#mnemonic-restore-language-)

### `english` {#mnemonic-restore-language-english}

See [`bundle --language english`](#mnemonic-bundle-language-english).

### `simplifiedchinese` {#mnemonic-restore-language-simplifiedchinese}

See [`bundle --language simplifiedchinese`](#mnemonic-bundle-language-simplifiedchinese).

### `traditionalchinese` {#mnemonic-restore-language-traditionalchinese}

See [`bundle --language traditionalchinese`](#mnemonic-bundle-language-traditionalchinese).

### `czech` {#mnemonic-restore-language-czech}

See [`bundle --language czech`](#mnemonic-bundle-language-czech).

### `french` {#mnemonic-restore-language-french}

See [`bundle --language french`](#mnemonic-bundle-language-french).

### `italian` {#mnemonic-restore-language-italian}

See [`bundle --language italian`](#mnemonic-bundle-language-italian).

### `japanese` {#mnemonic-restore-language-japanese}

See [`bundle --language japanese`](#mnemonic-bundle-language-japanese).

### `korean` {#mnemonic-restore-language-korean}

See [`bundle --language korean`](#mnemonic-bundle-language-korean).

### `portuguese` {#mnemonic-restore-language-portuguese}

See [`bundle --language portuguese`](#mnemonic-bundle-language-portuguese).

### `spanish` {#mnemonic-restore-language-spanish}

See [`bundle --language spanish`](#mnemonic-bundle-language-spanish).

### `(none)` {#mnemonic-restore-language-}

The preset of a new form: no `--language` is sent, and the program uses
its default, `english`, unless the input names a language itself. A form
that an earlier version saved still holds `english`: set it to `(none)`
once.

## `--account` {#mnemonic-restore-account}

BIP-32 account index(es). Default 0. Single-sig restore + single-sig
template completion use one account (the first value). For **multisig
template completion** this is the comma-separated LIST of accounts the
OWN seed is used at — one own key per account (e.g. `0,1,2,3` for a
4-own-slot policy); the search places each own-derived key. Mutually
exclusive with [`--own-account-max`](#mnemonic-restore-own-account-max).
The GUI renders this as a Number widget (or a text field for the
comma-list multisig form); no `?` help-icon. Beside an `md1` card that
holds its keys it is refused (exit 64): the card states the paths.

## `--count` {#mnemonic-restore-count}

Number of first-receive addresses to show per wallet type. Default 1.
The GUI renders this as a Number widget; no `?` help-icon.

## `--origin` {#mnemonic-restore-origin}

Explicit BIP-32 origin path of the account key (e.g. `m/84'/0'/7'`),
overriding the template's canonical `m/<purpose>'/<coin>'/<account>'`
default. Single-sig restore (no `--md1`) derives at it as one wallet
(its purpose, `44'`/`49'`/`84'`/`86'`, names the type when `--scheme`
is not given; another purpose needs `--scheme`) and refuses a typed
`--account`; completing a **keyless
template** `md1`
([`bundle --md1-form=template`](#mnemonic-bundle-md1-form-template))
takes it as the own key's origin (`m/...` only for a multisig template). A one-key wallet's key is `@0`, so `@0=m/...` is the same path; the same path given twice is one path, and two different paths are refused (exit 2). Its coin type (`0h`/`1h`) must agree
with `--network`. When supplied, `--expect-wallet-id` is checked against
the id of the wallet at that origin. The GUI renders this as a Text widget.

**Keyed `--md1` (Brian's ruling of 2026-11-26).** A key whose card
carries NO origin is refused (exit 2) unless a seed (`--from`) finds it
or you state its path: `--origin @N=m/...` (repeat it per key; a bare
`m/...` for a single-key card), or, for a single-key card, the
single-sig `--scheme` the card was made with. Restore checks the path
against the depth and child number of any `--cosigner @N` xpub given
(exit 1 on a mismatch), renders the key at that path, marks it
"asserted by you, not on the card" on stderr and beside the key in the
output (`--json`: `origin_source: "asserted"`, status `unverified`), and
exits 4; a refused cross-check (`✗ MISMATCH`, nothing written) exits 1. An mk1 card given with
`--cosigner @N` whose key is the md1's key supplies its recorded path
instead (labelled `origin from its mk1 card`, exit 0 when every
origin is on a card); a `--origin @N` that differs from it is refused
(exit 1). A key whose
card carries an origin cannot be given one (exit 2). An empty or
malformed value is refused (exit 2), never read as `m`.

A key the card proves to be the master key (its own fingerprint, the
first 4 bytes of the hash160 of its public key, is the fingerprint the
card records for it; Brian's ruling of 2026-11-26 17:33Z) needs no
`--origin`: restore resolves it to `m`, shows the origin as `m`, warns
that the wallet sits on the master key, labels it `--json`
`origin_source: "master"`, and exits 0 unless another key's origin is
asserted. The proof is only as good as the card's fingerprint field: a
card that records the key's own fingerprint instead of the seed's
master fingerprint (forged, or minted with that fingerprint typed by
mistake) matches too, so the warning asks you to confirm with
`--cosigner @N=<the master xpub from your wallet>` (depth 0) or
`--from` (the addresses are the same either way). `--origin @N=m` for it
gives the same result; any other path for it, `--scheme` included, is
refused (exit 1). `--format coldcard` and `--format jade` refuse such a
wallet (exit 2; their multisig file is not written for a cosigner at the master
node) and point to `sparrow`, `bitcoin-core` or `descriptor`. The CLI takes
`--origin` more than once in this form. If your GUI has only one origin
field, use the CLI for multiple origins. In a GUI with repeatable rows,
enter one slot and path per row.

## `--expect-wallet-id` {#mnemonic-restore-expect-wallet-id}

(#28) Expected `WalletPolicyId` hex prefix for template-completion
(single-sig phase 1 **and** multisig phase 2 id-search). Restore
recomputes the id from the completed, fully-keyed wallet and matches
its leading bytes; a **mismatch refuses loudly** (exit 1). Single-sig
restore refuses prefixes shorter than 4 bytes (8 hex characters) before
comparison (exit 8). For multisig the prefix must be **strong** (sized to the
realized search space) or the search refuses an ambiguous match. Checked
under `--origin` too (the id covers the origin used). On a restore with no
keyless template `md1` the flag is refused (usage error, exit 64). The GUI renders this as a Text
widget.

## `--expect-fingerprint` {#mnemonic-restore-expect-fingerprint}

Reference master fingerprint (8 lowercase hex). When the derived
material does not match → **hard error, exit 1** (`RestoreMismatch`),
the wrong-passphrase / wrong-seed guard; the verification block prints
derived-vs-expected under a `✗ MISMATCH` banner and no descriptors are
emitted (unless `--allow-mismatch`). The GUI renders this as a Text
widget.

Beside an `md1` card that holds its keys, the value must be the master
fingerprint of the seed in `--from` or of one of the card's keys. A `note:`
says which: a match with what the card states checks no key.

## `--expect-xpub` {#mnemonic-restore-expect-xpub}

Reference account xpub. Requires `--scheme` (single-sig only).
Mismatch → exit 1 unless `--allow-mismatch`. The GUI renders this as a
Text widget.

## `--accept-tie-mismatch` {#mnemonic-restore-accept-tie-mismatch}

Checkbox. Go on, with a warning, when key cards name a wallet and none
of them names the one that these keys make. Without it `mnemonic` refuses such
a set. It is for a wallet made after its key cards were cut. The line
under the box says what you accept: `Goes on when no key card names the wallet
that these keys make. A card of another wallet may be among them.
Compare the first two addresses with ones you know before you trust
it.`

One equal address is no proof: two wallets of the same keys can share
their first one. The window shows both addresses with the warning,
whatever "show stdout" and "show stderr" say. The box is never saved.

## `--allow-mismatch` {#mnemonic-restore-allow-mismatch}

Boolean. Emit descriptors even when a reference (`--expect-fingerprint`
/ `--expect-xpub`) does not match — under a loud `✗ MISMATCH
(overridden)` stderr banner, exit 0. Use only when you know the
reference itself is wrong. The GUI renders this as a Boolean toggle.

## `--passphrase` {#mnemonic-restore-passphrase}

The BIP-39 mnemonic-extension passphrase. On the command line `-`
reads it from stdin and `@env:VAR` from the environment (see
[The CLIs on their own](#secret-channels-cli)); in the GUI field,
`@env:VAR` is read by the GUI and `-` is refused. Empty (default) = no
passphrase. The TREZOR-passphrase wallet has a different
fingerprint than the empty-passphrase wallet from the same phrase.
Schema-`secret: true`; XOR with `--passphrase-stdin`. The GUI renders
this as a `SecretLineEdit`; any non-empty value triggers the
run-confirm modal. On Linux it is sent over `--passphrase-stdin`,
never on the command line.

## `--passphrase-stdin` {#mnemonic-restore-passphrase-stdin}

Boolean. Read the BIP-39 passphrase from stdin (raw, NULL-byte
preserving). Conflicts with `--passphrase`; mutually exclusive with
`--from <node>=-` (a single stdin per invocation — use `@env:` for one
of the two channels when both must stay off the argv). Schema-`secret:
true`. The GUI renders it disabled: it sets the flag itself when it
sends the passphrase over stdin (see [Secret channels](#secret-channels-linux)).

## `--out` {#mnemonic-restore-out}

Write the stdout content to a NEW file (it was `--output` in earlier
releases). Default `-` (stdout); the
verification block / banners / advisory still go to stderr. An existing
path is refused (exit 32) and left untouched, and the GUI stops such a run
before it starts (see [An existing output file](#an-existing-output-file)).
The GUI renders this as a Path widget; `stdio_sentinel: true`.

## `--json` {#mnemonic-restore-json}

For a seed restore, `verification.checks` records each supplied reference
as true or false. A null entry means that reference was not checked.
For a template card it records the address, the wallet id, the key cards and,
for one key, the references of the seed; `"key_cards": false` means that a
key card names another wallet.

Boolean. Emit a single structured JSON object on stdout instead of the
text document. Seed material is NEVER echoed (redacted by
construction); no `xprv` / `tprv` token appears. `import_payload` is
present only when `--format` is also set. The GUI renders this as a
Boolean toggle.

## `--md1` {#mnemonic-restore-md1}

(v0.44.0; multisig mode) The shared wallet-policy `md1` card chunk(s) —
reconstructs the concrete watch-only multisig descriptor from the card
alone. Also accepts a **keyless multisig / general TEMPLATE `md1`**
([`bundle --md1-form=template`](#mnemonic-bundle-md1-form-template)),
completed via `--from` + `--account` + `--cosigner`. Repeat for chunked
cards. Covers `wsh` / `sh(wsh)`, NUMS taproot multisig, general
NUMS-taproot policies, non-NUMS key-path taproot, and deeper tap trees:
a depth-2 four-leaf tree restores (the CLI's own `--help` text still
says depth-≥2 is refused; it is not). The `@-in-both`
shape (trunk key also a leaf key) is refused (exit 2). Watch-only (non-secret). The GUI
renders this as a Text widget with `repeating: true`.

## `--cosigner` {#mnemonic-restore-cosigner}

(v0.44.0; multisig mode; needs `--md1`, else refused with exit 64) A
cross-check assertion `@N=<mk1-chunk|xpub>`
— cosigner at position `N` is this public key. Repeat the same `@N=`
for each chunk of a multi-chunk `mk1`. A mismatch against the md1's
slot is a hard error (exit 1) unless `--allow-mismatch`. For
multisig-template completion the bare form (no `@N=`) supplies an
UNASSIGNED cosigner the search places; the `@N=` form assigns it
explicitly. Watch-only (non-secret). The GUI renders this as a Text
widget with `repeating: true`.

## `--own-account-max` {#mnemonic-restore-own-account-max}

(v0.70.0; #28 phase 2) RANGE fallback for the OWN seed's account(s)
when the exact accounts are unknown: derive the own seed at **every**
account in `0..K` and let the multisig-template **own-account
subset-search** select the subset actually used. Own-only — the
supplied `--cosigner` cards must be EXACT (over-supply cosigners with
[`--search-cosigner-subset`](#mnemonic-restore-search-cosigner-subset)).
Mutually exclusive with `--account` (clap `conflicts_with` —
`--own-account-max K` ALONE passes; the `--account` default is
ignored). `K ≤ 256`. The realized search space sizes the strong-prefix
requirement, so a LONGER `--expect-wallet-id` prefix (or
`--search-address`) is needed than for the exact-account path. The GUI
renders this as a Number widget.

## `--search-cosigner-subset` {#mnemonic-restore-search-cosigner-subset}

(v0.70.0; #28 phase 2) **OPT-IN bounded cosigner-subset search.** By
default (OFF) a multisig template completion requires the supplied
`--cosigner` cards to be EXACT (own-only — over-supplying cosigners
refuses). With this flag the operator MAY over-supply `--cosigner`
cards (unsure which / how many cosigners belong); the search resolves
the correct cosigner subset too. The space grows
(`S_opt = Σ_j C(K_own,j)·C(M_sup,N−j)·N!`), so a LONGER
`--expect-wallet-id` prefix is needed (a too-short prefix refuses;
`--search-address` is the recommended mode for large
opt-in pools). Bounded by the §6 hard ceiling (`S_opt ≤ 1e15`). Mutually exclusive with `--cosigner @N=`. Composes
with `--own-account-max` / `--account`. The GUI renders this as a
Boolean toggle.

## `--search-address` {#mnemonic-restore-search-address}

This reference requires a keyless multisig template. Remove the field
for other wallets. An unused search address is refused (exit 64).

(#28 phase 2) A known receive (or change) ADDRESS of the wallet;
triggers **address-search** for a multisig-template completion — the
search finds the unique key→slot assignment whose scriptPubKey at some
`(chain, index)` in the range equals this address's. Recommended over
`--expect-wallet-id` (full-scriptPubKey match). A `multi` and a
`sortedmulti` wallet of the same keys can share an address. On a route
that runs no address search (no md1, a keyed md1, a single-sig template md1) it
is refused (exit 64). The GUI renders this as a Text widget.

## `--search-addr-min` {#mnemonic-restore-search-addr-min}

(#28 phase 2) Inclusive lower address index for `--search-address`
(default 0). The GUI renders this as a Number widget.

## `--search-addr-max` {#mnemonic-restore-search-addr-max}

(#28 phase 2) Exclusive upper address index for `--search-address`
(default 20). Deepen (`0..20`, then `20..40`, …) if the target is not
found; a narrow range expresses "I know the index". The GUI renders
this as a Number widget.

## `--search-chain` {#mnemonic-restore-search-chain}

(#28 phase 2) Which BIP-32 change-chain branch(es) `--search-address`
scans. Dropdown; default `receive`. The GUI renders this flag with a
`?` help-icon.

### Outline {#mnemonic-restore-search-chain-outline}

- [`receive`](#mnemonic-restore-search-chain-receive)
- [`change`](#mnemonic-restore-search-chain-change)
- [`both`](#mnemonic-restore-search-chain-both)

### `receive` {#mnemonic-restore-search-chain-receive}

Scan the external (receive) chain — BIP-32 chain `0`. The default.

### `change` {#mnemonic-restore-search-chain-change}

Scan the internal (change) chain — BIP-32 chain `1`.

### `both` {#mnemonic-restore-search-chain-both}

Scan both chains (doubles the per-index search cost).

## `--allow-search-time` {#mnemonic-restore-allow-search-time}

Text field. You never need it: leave it empty. It is deprecated and ignored
since v0.99.0; with a card that holds its keys, a card of one key or no card
it is refused (exit 64). There is no time
limit on the search to raise: the search runs until it finishes, filled or
not. The limit on the size of the search still applies. The field was
called `--accept-search-time` before.

## `--recalibrate-threads` {#mnemonic-restore-recalibrate-threads}

Boolean. Ignore any recorded search-thread count, **measure** this
machine, and overwrite the `[search]` section of `~/.mnemonic/mt.conf`.
The optimal thread count is a property of the machine, so it is
measured once and reused; use this after a hardware change, or when
the recorded value looks wrong. A search of fewer than 10,000 orders of
the keys measures nothing, and says so.

## Worked example — single-sig BIP-84 restore from the canonical phrase

1. Switch to **mnemonic** tab; pick
   **Restore (re-derive a wallet export from a source)** in the
   subcommand selector.
2. In the `--from` field, type `phrase=` and then the canonical phrase
   (the field shows the words):

   ```text
   phrase=abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about
   ```

3. Set `--scheme` to `bip84`, `--network` to `mainnet`. Optionally
   set `--expect-fingerprint` to `73c5da0a` to hard-gate the
   passphrase-correctness oracle.
4. Click **Run**. The run-confirm modal appears; on Linux its argv
   shows `--from phrase=-` (on macOS and Windows the field is
   disabled, so this step needs Linux). Click **Run** in the modal.

The output panel renders the watch-only restore document on stdout (the
concrete `wpkh([73c5da0a/84'/0'/0']xpub6CatW…/<0;1>/*)#…` descriptor +
first receive address), with the verification block + watch-only
advisory (`note: stdout is watch-only — public keys only, cannot
spend`) on stderr. The seed is never echoed in any output mode.

A wrong `--expect-fingerprint` prints `✗ MISMATCH`, emits no
descriptor, and exits 1 — add `--allow-mismatch` to override only when
you know the reference itself is wrong.

## Refusals

| Trigger | Refusal |
|---|---|
| `--from` with a non-seed node (`xpub` / `xprv` / `wif`) | exit 2 (an invalid input: `--from xpub is not a seed source for restore`) — restore needs a master secret |
| `--format` without `--scheme` (single-sig) | exit 64 — `--format` needs one `--scheme` (one-in/one-out) |
| `--scheme <multisig value>` (single-sig restore) | refused — reconstruct multisig via `--md1` |
| `--expect-fingerprint` / `--expect-xpub` mismatch | exit 1 (`RestoreMismatch`) unless `--allow-mismatch` |
| `--expect-fingerprint` not 8 hex digits, or `--expect-xpub` not an extended public key | exit 2, even with `--allow-mismatch` |
| `--md1` card that holds its keys, with `--account`, `--own-account-max`, `--search-cosigner-subset`, `--search-addr-min`/`-max`, `--search-chain`, `--recalibrate-threads` or `--allow-search-time`, or with a `--language` other than `english` and no `--from` | exit 64, `... does not apply to an md1 card that holds its keys: ...` |
| `--scheme` that is not the type of the `--md1` card | exit 2 (a single-sig value beside a card that holds its keys: exit 64) |
| `--cosigner @N=` mismatch against the md1 slot | exit 1 unless `--allow-mismatch` |
| `--md1` `@-in-both` taproot shape | exit 2 (faithful card preserved) |
| `--language` conflicting with a `mnem`-kind ms1's wire language | refused |

## Advisories

Restore emits the watch-only `note: stdout is watch-only` advisory on
every run, plus the argv-leakage advisory when a secret-bearing
`--from` value or `--passphrase` is passed inline — from a shell; the
GUI passes neither inline on any OS and gets no such advisory. It also emits the non-blocking
consensus-masked `older()` intake advisory in `--md1` mode (see the
CLI manual). From a shell, use `@env:VAR` or stdin to keep the seed
off argv.

## See also

- [`mnemonic restore` (CLI manual)](#mnemonic-restore) — flag-by-flag
  reference, the multisig-cosigner restore walkthrough, and the
  general-policy / taproot scope matrix.
- [`mnemonic bundle --md1-form template`](#mnemonic-bundle-md1-form-template)
  — emits the keyless template `md1` that restore completes.
- [`mnemonic verify-bundle`](#mnemonic-verify-bundle) — the same
  template-completion engine, used to verify rather than reconstruct.
