# `mnemonic verify-bundle` {#mnemonic-verify-bundle}

The round-trip companion to [`mnemonic bundle`](#mnemonic-bundle).
Re-derives expected card content from the input set (a master
seed plus optional cosigner cards) and reports per-card pass/fail
plus an overall verdict. Two input modes: **cards mode** (pass
`--ms1` / `--mk1` / `--md1` strings directly) and **bundle-json
mode** (pass a `--bundle-json PATH` from a previous
`bundle --json` invocation). The two modes are mutually
exclusive — the conditional-visibility engine disables one set
when the other has any value.

:::danger
The worked examples reuse the canonical all-`abandon` BIP-39 test
vector. **Never engrave or fund** the wallets verified here — the
phrase is public. The literal secret — the master `ms1`, any `--passphrase`, any
secret-bearing `--slot` row, and the `--from` own-seed — is never
drawn in the Preview or the run-confirm modal: on Linux each goes to `mnemonic` privately and the
run-confirm modal shows only references; on macOS and Windows the field is disabled (see
[§14 Defense 2](#secret-handling) for the masking semantics). The
cold-node operational practice remains good hygiene for every
secret-bearing verification, even though it is no longer the
load-bearing element of the on-screen security model.
:::

> **GUI form:** see [GUI Forms › mnemonic › verify-bundle](#gui-form-mnemonic-verify-bundle).

**Cards (any kind).** The form also has a block of rows (they show what you type) where you can paste cards of any kind and press **Sort into fields**; each card moves to the end of its `--ms1`, `--mk1` or `--md1` field, and the order of the cards is the cosigner order (see [Cards (any kind)](#gui-cards-intake)). While `--bundle-json` is set the three card fields are disabled and a sort is refused; clear `--bundle-json` first.

## Outline {#mnemonic-verify-bundle-outline}

- [`--network`](#mnemonic-verify-bundle-network) — Bitcoin network (required; no preset: choose one)
- [`--scheme`](#mnemonic-verify-bundle-scheme) — named wallet scheme (required unless `--descriptor*`)
- [`--descriptor`](#mnemonic-verify-bundle-descriptor) — user-supplied BIP-388 descriptor (XOR with `--descriptor-file`)
- [`--descriptor-file`](#mnemonic-verify-bundle-descriptor-file) — descriptor read from file
- [`--language`](#mnemonic-verify-bundle-language) — BIP-39 wordlist (default `english`)
- [`--passphrase`](#mnemonic-verify-bundle-passphrase) — BIP-39 mnemonic passphrase (XOR with `--passphrase-stdin`)
- [`--passphrase-stdin`](#mnemonic-verify-bundle-passphrase-stdin) — read `--passphrase` from stdin
- [`--account`](#mnemonic-verify-bundle-account) — BIP-32 account index (default 0)
- [`--own-account-max`](#mnemonic-verify-bundle-own-account-max) — RANGE fallback for the own seed's account (multisig-template completion)
- [`--origin`](#mnemonic-verify-bundle-origin) — explicit BIP-32 origin path for a keyless single-sig template bundle
- [`--expect-wallet-id`](#mnemonic-verify-bundle-expect-wallet-id) — expected `WalletPolicyId` hex prefix (template bundle)
- [`--from`](#mnemonic-verify-bundle-from) — own seed for completing a keyless multisig / general template bundle
- [`--cosigner`](#mnemonic-verify-bundle-cosigner) — unassigned cosigner key for template completion (repeating)
- [`--search-cosigner-subset`](#mnemonic-verify-bundle-search-cosigner-subset) — opt-in bounded cosigner-subset search
- [`--search-address`](#mnemonic-verify-bundle-search-address) — a known address triggers address-search for template completion
- [`--search-addr-min`](#mnemonic-verify-bundle-search-addr-min) — inclusive lower address index for `--search-address` (default 0)
- [`--search-addr-max`](#mnemonic-verify-bundle-search-addr-max) — exclusive upper address index for `--search-address` (default 20)
- [`--search-chain`](#mnemonic-verify-bundle-search-chain) — which BIP-32 change-chain `--search-address` scans
- [`--allow-search-time`](#mnemonic-verify-bundle-allow-search-time) — deprecated and ignored; leave it empty
- [`--ms1`](#mnemonic-verify-bundle-ms1) — repeating; one ms1 card per slot (XOR with `--bundle-json`)
- [`--mk1`](#mnemonic-verify-bundle-mk1) — repeating; one mk1 card per slot (XOR with `--bundle-json`; required without it)
- [`--md1`](#mnemonic-verify-bundle-md1) — repeating; one md1 card per slot (XOR with `--bundle-json`; required without it)
- [`--bundle-json`](#mnemonic-verify-bundle-bundle-json) — path to a JSON envelope from `bundle --json` (XOR with `--ms1`/`--mk1`/`--md1`)
- [`--json`](#mnemonic-verify-bundle-json) — emit JSON-shaped output
- [`--multisig-path-family`](#mnemonic-verify-bundle-multisig-path-family) — `bip48` or `bip87`
- [`--privacy-preserving`](#mnemonic-verify-bundle-privacy-preserving) — expect mk1 to omit master fingerprint
- [`--threshold`](#mnemonic-verify-bundle-threshold) — multisig threshold K
- [`--slot`](#mnemonic-verify-bundle-slot) — repeating slot input (master seed + optional cosigner public material)

## `--network` {#mnemonic-verify-bundle-network}

The Bitcoin network the bundle was emitted under. Required. There is
no preset: Run stays off with `Choose the network first.` until you
choose one.
Determines BIP-32 chain coin-type, address HRP, BCH-code variant.
Same 4 values + descriptions as
[`mnemonic bundle --network`](#mnemonic-bundle-network).

### Outline {#mnemonic-verify-bundle-network-outline}

- [`mainnet`](#mnemonic-verify-bundle-network-mainnet)
- [`testnet`](#mnemonic-verify-bundle-network-testnet)
- [`signet`](#mnemonic-verify-bundle-network-signet)
- [`regtest`](#mnemonic-verify-bundle-network-regtest)

### `mainnet` {#mnemonic-verify-bundle-network-mainnet}

See [`mnemonic bundle --network mainnet`](#mnemonic-bundle-network-mainnet).

### `testnet` {#mnemonic-verify-bundle-network-testnet}

See [`mnemonic bundle --network testnet`](#mnemonic-bundle-network-testnet).

### `signet` {#mnemonic-verify-bundle-network-signet}

See [`mnemonic bundle --network signet`](#mnemonic-bundle-network-signet).

### `regtest` {#mnemonic-verify-bundle-network-regtest}

See [`mnemonic bundle --network regtest`](#mnemonic-bundle-network-regtest).

## `--scheme` {#mnemonic-verify-bundle-scheme}

The named wallet scheme the bundle was emitted under. Same 10
values as [`mnemonic bundle --scheme`](#mnemonic-bundle-scheme).
Marked `Required` by the conditional-visibility engine when
neither `--descriptor` nor `--descriptor-file` is set. There is no
preset: Run stays off with
`Choose the scheme the bundle was made with first.` until you choose
one. A descriptor, typed or read from a file, stands in for the
scheme, and the scheme is then not sent.

### Outline {#mnemonic-verify-bundle-scheme-outline}

- [`bip44`](#mnemonic-verify-bundle-scheme-bip44)
- [`bip49`](#mnemonic-verify-bundle-scheme-bip49)
- [`bip84`](#mnemonic-verify-bundle-scheme-bip84)
- [`bip86`](#mnemonic-verify-bundle-scheme-bip86)
- [`wsh-multi`](#mnemonic-verify-bundle-scheme-wsh-multi)
- [`wsh-sortedmulti`](#mnemonic-verify-bundle-scheme-wsh-sortedmulti)
- [`sh-wsh-multi`](#mnemonic-verify-bundle-scheme-sh-wsh-multi)
- [`sh-wsh-sortedmulti`](#mnemonic-verify-bundle-scheme-sh-wsh-sortedmulti)
- [`tr-multi-a`](#mnemonic-verify-bundle-scheme-tr-multi-a)
- [`tr-sortedmulti-a`](#mnemonic-verify-bundle-scheme-tr-sortedmulti-a)

### `bip44` {#mnemonic-verify-bundle-scheme-bip44}

See [`mnemonic bundle --scheme bip44`](#mnemonic-bundle-scheme-bip44).

### `bip49` {#mnemonic-verify-bundle-scheme-bip49}

See [`mnemonic bundle --scheme bip49`](#mnemonic-bundle-scheme-bip49).

### `bip84` {#mnemonic-verify-bundle-scheme-bip84}

See [`mnemonic bundle --scheme bip84`](#mnemonic-bundle-scheme-bip84).

### `bip86` {#mnemonic-verify-bundle-scheme-bip86}

See [`mnemonic bundle --scheme bip86`](#mnemonic-bundle-scheme-bip86).

### `wsh-multi` {#mnemonic-verify-bundle-scheme-wsh-multi}

See [`mnemonic bundle --scheme wsh-multi`](#mnemonic-bundle-scheme-wsh-multi).

### `wsh-sortedmulti` {#mnemonic-verify-bundle-scheme-wsh-sortedmulti}

See [`mnemonic bundle --scheme wsh-sortedmulti`](#mnemonic-bundle-scheme-wsh-sortedmulti).

### `sh-wsh-multi` {#mnemonic-verify-bundle-scheme-sh-wsh-multi}

See [`mnemonic bundle --scheme sh-wsh-multi`](#mnemonic-bundle-scheme-sh-wsh-multi).

### `sh-wsh-sortedmulti` {#mnemonic-verify-bundle-scheme-sh-wsh-sortedmulti}

See [`mnemonic bundle --scheme sh-wsh-sortedmulti`](#mnemonic-bundle-scheme-sh-wsh-sortedmulti).

### `tr-multi-a` {#mnemonic-verify-bundle-scheme-tr-multi-a}

See [`mnemonic bundle --scheme tr-multi-a`](#mnemonic-bundle-scheme-tr-multi-a).

### `tr-sortedmulti-a` {#mnemonic-verify-bundle-scheme-tr-sortedmulti-a}

See [`mnemonic bundle --scheme tr-sortedmulti-a`](#mnemonic-bundle-scheme-tr-sortedmulti-a).

## `--descriptor` {#mnemonic-verify-bundle-descriptor}

User-supplied BIP-388 descriptor for the re-parse path. XOR with
`--descriptor-file` (the GUI disables one when the other has a
value). Mutually-required-one-of with `--scheme`. Same semantics
as [`mnemonic bundle --descriptor`](#mnemonic-bundle-descriptor): a
`--slot` beside a descriptor that holds its own keys is refused, because
its seed would not be checked.

## `--descriptor-file` {#mnemonic-verify-bundle-descriptor-file}

Path to a single-line UTF-8 descriptor file. XOR with
`--descriptor`. Same semantics as
[`mnemonic bundle --descriptor-file`](#mnemonic-bundle-descriptor-file).

## `--language` {#mnemonic-verify-bundle-language}

BIP-39 wordlist for any phrase passed via slot input. Same 10
values as [`mnemonic bundle --language`](#mnemonic-bundle-language).

### Outline {#mnemonic-verify-bundle-language-outline}

- [`english`](#mnemonic-verify-bundle-language-english)
- [`simplifiedchinese`](#mnemonic-verify-bundle-language-simplifiedchinese)
- [`traditionalchinese`](#mnemonic-verify-bundle-language-traditionalchinese)
- [`czech`](#mnemonic-verify-bundle-language-czech)
- [`french`](#mnemonic-verify-bundle-language-french)
- [`italian`](#mnemonic-verify-bundle-language-italian)
- [`japanese`](#mnemonic-verify-bundle-language-japanese)
- [`korean`](#mnemonic-verify-bundle-language-korean)
- [`portuguese`](#mnemonic-verify-bundle-language-portuguese)
- [`spanish`](#mnemonic-verify-bundle-language-spanish)
- [`(none)`](#mnemonic-verify-bundle-language-)

### `english` {#mnemonic-verify-bundle-language-english}

See [`mnemonic bundle --language english`](#mnemonic-bundle-language-english).

### `simplifiedchinese` {#mnemonic-verify-bundle-language-simplifiedchinese}

See [`mnemonic bundle --language simplifiedchinese`](#mnemonic-bundle-language-simplifiedchinese).

### `traditionalchinese` {#mnemonic-verify-bundle-language-traditionalchinese}

See [`mnemonic bundle --language traditionalchinese`](#mnemonic-bundle-language-traditionalchinese).

### `czech` {#mnemonic-verify-bundle-language-czech}

See [`mnemonic bundle --language czech`](#mnemonic-bundle-language-czech).

### `french` {#mnemonic-verify-bundle-language-french}

See [`mnemonic bundle --language french`](#mnemonic-bundle-language-french).

### `italian` {#mnemonic-verify-bundle-language-italian}

See [`mnemonic bundle --language italian`](#mnemonic-bundle-language-italian).

### `japanese` {#mnemonic-verify-bundle-language-japanese}

See [`mnemonic bundle --language japanese`](#mnemonic-bundle-language-japanese).

### `korean` {#mnemonic-verify-bundle-language-korean}

See [`mnemonic bundle --language korean`](#mnemonic-bundle-language-korean).

### `portuguese` {#mnemonic-verify-bundle-language-portuguese}

See [`mnemonic bundle --language portuguese`](#mnemonic-bundle-language-portuguese).

### `spanish` {#mnemonic-verify-bundle-language-spanish}

See [`mnemonic bundle --language spanish`](#mnemonic-bundle-language-spanish).

### `(none)` {#mnemonic-verify-bundle-language-}

The preset of a new form: no `--language` is sent, and the program uses
its default, `english`, unless the input names a language itself. A form
that an earlier version saved still holds `english`: set it to `(none)`
once.

## `--passphrase` {#mnemonic-verify-bundle-passphrase}

The BIP-39 mnemonic-extension passphrase the bundle was emitted
with. Same semantics as
[`mnemonic bundle --passphrase`](#mnemonic-bundle-passphrase) —
schema-`secret: true`; XOR with `--passphrase-stdin`. The
verifier needs the same passphrase that produced the original
bundle, otherwise the re-derivation drifts and the verifier
reports a mismatch.

## `--passphrase-stdin` {#mnemonic-verify-bundle-passphrase-stdin}

Boolean. Read passphrase from stdin (raw, NULL-byte preserving).
Schema-`secret: true`. XOR with `--passphrase`.

## `--account` {#mnemonic-verify-bundle-account}

BIP-32 account index (default 0). Range 0..2_147_483_647. Number
widget; no `?` help-icon (Number widgets are not in the
help-icon class).

## `--own-account-max` {#mnemonic-verify-bundle-own-account-max}

(v0.70.0; #28 phase 2) RANGE fallback for the **own seed's account**
when the exact account is unknown: derive the own seed at every account
in `0..K` and let the multisig-template **own-account subset-search**
select the account actually used. Own-only — the supplied
[`--cosigner`](#mnemonic-verify-bundle-cosigner) cards must be EXACT
(over-supply cosigners with
[`--search-cosigner-subset`](#mnemonic-verify-bundle-search-cosigner-subset)).
NEW on `verify-bundle`, mirroring
[`restore --own-account-max`](#mnemonic-restore-own-account-max), and
threaded into the SAME shared completion engine `restore` uses
(verify == restore). Mutually exclusive with `--account` (clap
`conflicts_with` — `--own-account-max K` ALONE passes; the scalar
`--account` default is ignored). `K ≤ 256`.

The GUI renders this as a Number widget; no `?` help-icon.

## `--origin` {#mnemonic-verify-bundle-origin}

(#28) Explicit BIP-32 origin path (e.g. `m/84'/0'/7'`) for verifying +
recomposing the own key of a **keyless single-sig or multisig template** bundle
([`bundle --md1-form=template`](#mnemonic-bundle-md1-form-template));
overrides the canonical `m/<purpose>'/<coin>'/<account>'` default,
mirroring [`restore --origin`](#mnemonic-restore-origin). Only
for a keyless template bundle; refused otherwise (exit 2).

The GUI renders this as a Text widget; no `?` help-icon.

## `--expect-wallet-id` {#mnemonic-verify-bundle-expect-wallet-id}

(#28) Expected `WalletPolicyId` hex prefix for a keyless single-sig or multisig
template bundle. When set, `verify-bundle` recomputes the id from the
completed, fully-keyed, explicit-origin wallet and matches its leading
bytes; a mismatch is a **failed check** (overall `mismatch`, exit 1).
Only meaningful for a template bundle; on any other bundle it is refused
(usage error, exit 64). Checked under `--origin` too (the id covers the
origin used). The GUI renders this as a Text widget.

## `--from` {#mnemonic-verify-bundle-from}

(#28 phase 2) The operator's **OWN seed** for completing a keyless
**multisig / general** TEMPLATE bundle
([`bundle --md1-form=template`](#mnemonic-bundle-md1-form-template),
n≥2). Same grammar + semantics as
[`restore --from`](#mnemonic-restore-from) (`ms1=` / `phrase=` /
`entropy=` / `seedqr=`; `@env:VAR` or stdin on the command line, and
in a GUI field `@env:VAR` only — see
[Secret channels](#secret-channels-typed-sentinels)). REQUIRED to complete a
multisig template; refused on a single-sig template (exit 64) or a
bundle that has its keys (exit 2), which it would not check. The own key is derived at `--account` (a single
own account for verify) honoring `--origin`. Distinct from
[`--ms1`](#mnemonic-verify-bundle-ms1) (the engraved cards the binding
check validates).

Schema-`secret: true` — the `--from` value is the master secret. The
GUI renders this as a `SecretLineEdit`; any non-empty value triggers
the run-confirm modal, which shows only a private reference on Linux; on macOS and Windows the field is disabled (see [Secret channels](#secret-channels)).

## `--cosigner` {#mnemonic-verify-bundle-cosigner}

(#28 phase 2) An UNASSIGNED cosigner key (`mk1` / xpub) for completing
a keyless multisig / general TEMPLATE bundle; repeat per cosigner card.
Same grammar + semantics as
[`restore --cosigner`](#mnemonic-restore-cosigner): the bare form is
search-placed, the `@N=<mk1|xpub>` form assigns it explicitly. Only
meaningful with `--from` + a keyless multisig template. A single-sig template refuses this flag (exit 64). Distinct from
[`--mk1`](#mnemonic-verify-bundle-mk1) (the engraved key cards the
binding check validates).

The GUI renders this as a Text widget with `repeating: true`. Cosigner
keys are public material (`secret: false`); no run-confirm modal.

## `--search-cosigner-subset` {#mnemonic-verify-bundle-search-cosigner-subset}

(v0.70.0; #28 phase 2) **OPT-IN bounded cosigner-subset search.** By
default (OFF) a multisig template completion requires the supplied
`--cosigner` cards to be EXACT (own-only — over-supplying cosigners
refuses). With this flag the operator MAY over-supply `--cosigner`
cards (unsure which / how many cosigners belong); the search resolves
the correct cosigner subset too. NEW on `verify-bundle`, mirroring
[`restore --search-cosigner-subset`](#mnemonic-restore-search-cosigner-subset).
The space grows, so a LONGER `--expect-wallet-id` prefix may be needed;
bounded by the §6 hard ceiling. Mutually
exclusive with `--cosigner @N=`. Threaded into the SAME shared
completion engine `restore` uses (verify == restore).

The GUI renders this as a Boolean toggle.

## `--search-address` {#mnemonic-verify-bundle-search-address}

This reference requires a keyless multisig template. Remove the field
for other wallets. An unused search address is refused (exit 64).

(#28 phase 2) A known receive (or change) ADDRESS of the wallet;
triggers **address-search** for a multisig-template completion (mirrors
[`restore --search-address`](#mnemonic-restore-search-address)).
Recommended over `--expect-wallet-id` (full-scriptPubKey match).
A `multi` and a `sortedmulti` wallet of the same keys can share an address.
On a route that runs no address search (a keyed or
single-sig template bundle) it is refused (exit 64). The GUI renders this as a
Text widget.

## `--search-addr-min` {#mnemonic-verify-bundle-search-addr-min}

(#28 phase 2) Inclusive lower address index for `--search-address`
(default 0; mirrors `restore`). The GUI renders this as a Number
widget.

## `--search-addr-max` {#mnemonic-verify-bundle-search-addr-max}

(#28 phase 2) Exclusive upper address index for `--search-address`
(default 20; mirrors `restore`). Deepen the range (`0..20`, then
`20..40`, …) if the target is not found. The GUI renders this as a
Number widget.

## `--search-chain` {#mnemonic-verify-bundle-search-chain}

(#28 phase 2) Which BIP-32 change-chain branch(es) `--search-address`
scans. Dropdown; default `receive` (mirrors `restore`). The GUI
renders this flag with a `?` help-icon.

### Outline {#mnemonic-verify-bundle-search-chain-outline}

- [`receive`](#mnemonic-verify-bundle-search-chain-receive)
- [`change`](#mnemonic-verify-bundle-search-chain-change)
- [`both`](#mnemonic-verify-bundle-search-chain-both)

### `receive` {#mnemonic-verify-bundle-search-chain-receive}

Scan the external (receive) chain — BIP-32 chain `0`. The default.

### `change` {#mnemonic-verify-bundle-search-chain-change}

Scan the internal (change) chain — BIP-32 chain `1`.

### `both` {#mnemonic-verify-bundle-search-chain-both}

Scan both the receive and change chains (doubles the per-index search
cost).

## `--allow-search-time` {#mnemonic-verify-bundle-allow-search-time}

Text field. You never need it: leave it empty. It is deprecated and ignored
since v0.99.0, and kept so that old scripts do not fail. There is no time
limit on the search to raise: the search runs until it finishes, filled or
not. The limit on the size of the search still applies. The field was
called `--accept-search-time` before.

## `--ms1` {#mnemonic-verify-bundle-ms1}

Per-slot `ms1` card. Repeating flag — one occurrence per slot.
Schema-`secret: true`. The card encodes the BIP-39 entropy plus a
checksum; the card is never drawn in the Preview or the run-confirm modal (a private reference in
the run-confirm modal on Linux; on macOS and Windows the field is disabled).

The empty string is the **watch-only sentinel** (`--ms1 ""` for
schema-2/3 single-use and per-slot for schema-4 length-N): it
marks a slot whose secret material is intentionally absent and
the verifier should re-derive only the public mk1+md1 fields for
that slot.

XOR with `--bundle-json` (the conditional-visibility engine
disables `--ms1` when `--bundle-json` has a value).

## `--mk1` {#mnemonic-verify-bundle-mk1}

Per-slot `mk1` card. Repeating flag. Schema-`secret: false`
(public material). The conditional-visibility engine marks this
flag `Required` when `--bundle-json` is empty (every cards-mode
verification needs at least one mk1).

XOR with `--bundle-json`.

## `--md1` {#mnemonic-verify-bundle-md1}

Per-slot `md1` card. Repeating flag. Schema-`secret: false`.
Marked `Required` when `--bundle-json` is empty. XOR with
`--bundle-json`.

## `--bundle-json` {#mnemonic-verify-bundle-bundle-json}

Path to a JSON envelope previously written by
`mnemonic bundle --json`. Mutually exclusive with the cards-mode
flags `--ms1`, `--mk1`, `--md1` (the conditional-visibility
engine disables all three when this has a value, and disables
this when any of the three has a value).

The envelope must follow the schema documented at
[`mnemonic bundle --json`](#mnemonic-bundle-json) (`schema_version`
`"4"`; 14 fields in canonical order). The verifier reads the
file, hydrates a `BundleJson` struct, and re-derives expected
card content from the master seed (or from the cards' public
material if no `ms1` is present).

The GUI renders this as a Path widget. Note that the upstream
toolkit does **not** support `--bundle-json -` (stdin
sentinel); the schema's `stdio_sentinel: false` setting reflects
this — the GUI cannot accidentally emit a stdin-form argv that
the upstream would reject.

## `--json` {#mnemonic-verify-bundle-json}

Boolean. Emit verifier output as JSON instead of human-readable
check rows. The JSON envelope has `result` (`ok`, `mismatch` or
`partial`) and `checks`, one entry per check with its `name`,
`passed` (`true`, `false`, or `null` for a check that did not run) and
`status`.

## `--multisig-path-family` {#mnemonic-verify-bundle-multisig-path-family}

`bip48` or `bip87`. Same semantics as
[`mnemonic bundle --multisig-path-family`](#mnemonic-bundle-multisig-path-family);
the verifier needs the same path family the bundle was emitted
under. It is greyed until the template is a multisig one, so a
single-key check does not send it. There is no preset: with a
multisig scheme, Run stays off with
`Choose the multisig path family the bundle was made with first.`
until you choose one.

### Outline {#mnemonic-verify-bundle-multisig-path-family-outline}

- [`(choose)`](#mnemonic-verify-bundle-multisig-path-family-)
- [`bip48`](#mnemonic-verify-bundle-multisig-path-family-bip48)
- [`bip87`](#mnemonic-verify-bundle-multisig-path-family-bip87)

### `(choose)` {#mnemonic-verify-bundle-multisig-path-family-}

Nothing chosen: what the form starts with. With a multisig scheme,
Run stays off until you choose the family the bundle was made with.

### `bip48` {#mnemonic-verify-bundle-multisig-path-family-bip48}

See [`mnemonic bundle --multisig-path-family bip48`](#mnemonic-bundle-multisig-path-family-bip48).

### `bip87` {#mnemonic-verify-bundle-multisig-path-family-bip87}

See [`mnemonic bundle --multisig-path-family bip87`](#mnemonic-bundle-multisig-path-family-bip87).

## `--privacy-preserving` {#mnemonic-verify-bundle-privacy-preserving}

Boolean. When set, the verifier expects the input `mk1` cards to
have been emitted under `--privacy-preserving` (i.e., master
fingerprint is omitted from the card payload). Without this flag,
the verifier expects the fingerprint to be present and reports a
mismatch on a privacy-preserving card.

## `--threshold` {#mnemonic-verify-bundle-threshold}

Multisig threshold K. Same semantics as
[`mnemonic bundle --threshold`](#mnemonic-bundle-threshold).
Required for multisig templates; refused for single-sig templates
with the same `mode_text::THRESHOLD_WITHOUT_MULTISIG` mirror as
bundle.

## `--slot` {#mnemonic-verify-bundle-slot}

The repeating slot-input flag, identical grammar to
[`mnemonic bundle --slot`](#mnemonic-bundle-slot). For
verify-bundle, slot rows carry the **master seed material** that
should re-derive the cards (typically a single `@0.phrase=<value>`
row for single-sig verification, or N cosigner rows for
multisig). The slot editor renders identically.

## Worked example — verify the canonical single-sig bundle

1. Switch to **mnemonic** tab; pick **Verify Bundle (round-trip)**.
2. Set `--network` to `mainnet`, `--scheme` to `bip84`.
3. `--multisig-path-family` stays greyed out for a single-sig
   scheme.
4. In the slot editor click **+ Add slot**, set the row's subkey from
   `xpub` to `phrase` and paste the canonical phrase
   `abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about`.
5. Add three rows to the form (or paste into the repeating
   `--ms1` / `--mk1` / `--md1` text fields if rendered as
   text rather than slot editor):

   ```text
   --ms1 ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
   --mk1 mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l
   --mk1 mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn
   --md1 md1p4rspqsqyq802gggqpsq95peutks2x4zslhn90d555aq4vsmnhy4s6mew0chc9pj5w7
   --md1 md1p4rspqs9cn5j59s3jnsrcrhnlagpftrf9apnc3m9fy8uqfc85cha4nnwn0lgrgu5ya0
   --md1 md1p4rspqsgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xcljxz393hhvwmx
   ```

6. Click **Run**. The run-confirm modal appears (the `@0.phrase=`
   slot row is secret-class). Click **Run** in the modal.

The row `mk1_wallet_tie` compares the wallet that the card names with
this one. For a card that names none it reads `not checked`, and the
exit line then says that a tie was not compared.

The output panel renders the SPEC §5.4 check schema, 11 rows here, on
stdout (one line per named check, format `<name>: ok|fail [detail]`,
or `<name>: not checked: <why>` for a tie that was not compared, plus a
final `result: ok|mismatch` line):

```{.text include="43-verify-bundle-singlesig.out"}
ms1_decode: ok decoded successfully
ms1_entropy_match: ok ms1 byte-identical
mk1_decode: ok decoded successfully
mk1_xpub_match: ok xpub matches
mk1_fingerprint_match: ok fingerprint matches
mk1_path_match: ok path matches
mk1_wallet_tie: ok the card names this wallet (24ce9718)
md1_decode: ok decoded successfully
md1_wallet_policy: ok wallet-policy mode confirmed
md1_xpub_match: ok 65-byte xpub matches expected
md1_origin_match: ok all 1 key origins match expected
result: ok
```

(Note: a single-sig bundle's wire format is 2 mk1 strings + 3
md1 strings — the multi-string serialization is one card per
output line in `mnemonic bundle`'s stdout, but the verifier's
check schema operates per-named-check, NOT per-string.
Multisig invocations use the per-cosigner-interleaved
`7N + 4` schema variant per `verify_bundle.rs::run_multisig`.)

A real bundle that has drifted from its master (passphrase typo,
wrong template, wrong account index) reports `fail` on the
relevant check rows plus an overall `result: mismatch`. The exit
code is 0 for `result: ok`, 1 for `result: mismatch`, 2 for a card that
does not decode, and 4 for `result: partial` or for a multisig template
with nothing that names the wallet (`UNVERIFIED`). A corrected card
adds 16.

## Refusals

Most refusals are inherited from `bundle` (the descriptor-mode and
single-sig-template constraints apply identically). The
verify-bundle-specific refusal is the cards-vs-bundle-json XOR:

| Trigger | Refusal |
|---|---|
| `--bundle-json` AND any of `--ms1` / `--mk1` / `--md1` | clap-level `conflicts_with` error |
| `--bundle-json` is `-` (stdin sentinel) | upstream `verify-bundle` does not implement a `-`/stdin sentinel for `--bundle-json` (it calls `std::fs::read_to_string(path)` unconditionally — a literal `-` becomes a filesystem-path lookup and fails as a generic I/O error). The GUI's `stdio_sentinel: false` schema setting prevents this argv from being assembled. |
| missing `--mk1` and `--md1` (without `--bundle-json`) | clap-level `required_unless_present` error |

Plus the descriptor-mode and single-sig-template refusals from
[`mnemonic bundle`](#mnemonic-bundle); see the bundle Refusals
table for the byte-exact `mode_text::*` strings.

## Advisories

The verifier surfaces the same argv-leakage advisories as bundle
for inline secret-bearing slot input or inline `--passphrase`.
In a script, go by the exit code: 0 is the only one that says that
everything given was checked and agrees. The words are in lower case: `ok`
and `fail` on the check rows, and `result: ok` or `result: mismatch` on the
last line.
