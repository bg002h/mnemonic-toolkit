# `md descriptor` {#md-descriptor}

\index{md descriptor}Render the **concrete BIP-380 descriptor** of a
wallet — the string a wallet coordinator imports — from what you hold:
an `md1` card, a template plus keys, or a keyless policy card plus its
`mk1` key cards. It is the descriptor-producing sibling of
[`md address`](#md-address), and shares its input modes and seating
flags.

Three input modes (`form::conditional::md_descriptor`):

- **A — `md1` phrases.** Paste the card into the `[PHRASES]`
  positional. [`--template`](#md-descriptor-template),
  [`--key`](#md-descriptor-key) and
  [`--fingerprint`](#md-descriptor-fingerprint) grey out.
- **B — template + keys.** Fill [`--template`](#md-descriptor-template);
  [`--key`](#md-descriptor-key) becomes **Required** until it has at
  least one row (md: `--key @i=<XPUB> required when --template is
  supplied`, exit 64), and the key-card flags grey out.
- **C — key cards.** Fill [`--from-mk1`](#md-descriptor-from-mk1) or
  [`--from-mk1-file`](#md-descriptor-from-mk1-file) together with the
  **keyless** policy card's phrases (the positional turns Required).
  Only here are [`--seat`](#md-descriptor-seat) and
  [`--emit`](#md-descriptor-emit) enabled.

While nothing is filled, `--template` and the positional are both
marked Required. [`--chain`](#md-descriptor-chain) and
[`--change`](#md-descriptor-change) exclude each other: filling one
greys the other.

The inputs are public, so the run-confirm modal does not fire — with
one exception: a `--key` row holding a **private** key (see
[`--key`](#md-descriptor-key)).

> **GUI form:** see [GUI Forms › md › descriptor](#gui-form-md-descriptor).

## Outline {#md-descriptor-outline}

- [`--template`](#md-descriptor-template) — BIP-388 template (mode B; XOR with the phrases)
- [`--key`](#md-descriptor-key) — concrete xpub for placeholder `@i` (repeating; mode B)
- [`--fingerprint`](#md-descriptor-fingerprint) — master fingerprint for `@i` (repeating; mode B)
- [`--path`](#md-descriptor-path) — shared origin path for slots whose template gave none
- [`--from-mk1`](#md-descriptor-from-mk1) — `mk1` key cards to seat into a keyless policy card (repeating; mode C)
- [`--from-mk1-file`](#md-descriptor-from-mk1-file) — read `mk1` key cards from a file (mode C)
- [`--seat`](#md-descriptor-seat) — assert which card seats a slot (repeating; mode C)
- [`--network`](#md-descriptor-network) — network for xpub validation (no preset: choose one)
- [`--chain`](#md-descriptor-chain) — collapse the multipath group to one chain (XOR with `--change`)
- [`--change`](#md-descriptor-change) — sugar for `--chain 1`
- [`--emit`](#md-descriptor-emit) — `md1`: print the keyed card instead of the descriptor (mode C only)
- [`--out`](#md-descriptor-out) — write the keyed `md1` to a file (only with `--emit md1`)
- [`--group-size`](#md-descriptor-group-size) — engraving-card grouping (only with `--emit md1`)
- [`--separator`](#md-descriptor-separator) — engraving-card separator (only with `--emit md1`)
- [`--json`](#md-descriptor-json) — emit JSON output
- [`--verify-against`](#md-descriptor-verify-against) — spend-equality check against another card
- [`--accept-tie-mismatch`](#md-descriptor-accept-tie-mismatch) — go on when no key card names the wallet that these keys make
- [`--experimental`](#md-descriptor-experimental) — accept a template with a signature-free spend path
- [`--allow-invalid-miniscript`](#md-descriptor-allow-invalid-miniscript) — render a card whose policy is not valid miniscript (asks you to confirm)

## `--template` {#md-descriptor-template}

Text widget. A BIP-388 template such as `wpkh(@0/<0;1>/*)` (for
example the output of [`md compose`](#md-compose) or
[`md decompose --emit template`](#md-decompose-emit-template)).
Requires at least one [`--key`](#md-descriptor-key). Greyed when the
positional has a value.

## `--key` {#md-descriptor-key}

Repeating Text widget, `@i=XPUB` or the origin-notated
`@i=[fingerprint/path]XPUB`. Enabled only in mode B, and Required
there until one row is filled.

**Public keys only.** A row holding a private extended key (`xprv`,
`tprv`, …) is shown as typed in the field, never saved with the session, shown
as `••••` in the Preview, and **Run is refused** with
`private-key-in-public-field` (*"this field takes public values only; it
holds a private key or an ms1 card, which would go to the CLI on its
command line (and the CLI refuses it). Remove it"*): the GUI never puts a
private key on a command line. md would refuse it anyway, but the GUI does
not wait for that. The **Copy command** buttons still build a command and
read *"— reveals secret"*: md takes the key only on the command line, so a
copied command would carry it. (Before v0.68.0 the GUI asked for
confirmation and then ran it; that path is gone.)

## `--fingerprint` {#md-descriptor-fingerprint}

Repeating Text widget, `@i=HEX` (eight hex digits). Mode B only.

## `--path` {#md-descriptor-path}

Text widget. A shared origin path applied **per slot** to whichever
`@i` the template gave no inline origin; an inline origin always
wins. Same rule as [`md address --path`](#md-address-path).

## `--from-mk1` {#md-descriptor-from-mk1}

Repeating Text widget. An `mk1` key-card string, supplied together
with the keyless policy card's phrases: each card is seated in the
slot whose declared origin it satisfies. Greyed in mode B. The seating
rules are those of [`md address --from-mk1`](#md-address-from-mk1).

## `--from-mk1-file` {#md-descriptor-from-mk1-file}

Path widget. Read `mk1` key-card strings from FILE, one per line
(blank lines and `#` comments skipped). Combines with
[`--from-mk1`](#md-descriptor-from-mk1).

## `--seat` {#md-descriptor-seat}

Repeating Text widget, `@i=<chunk-set-id>[#k]`. Asserts the seating of
one slot; greyed until a key card is given. Same rule as
[`md address --seat`](#md-address-seat).

## `--network` {#md-descriptor-network}

Dropdown. There is no preset: Run stays off with
`Choose the network first.` until you choose one. The network the xpubs
are validated against.

### Outline {#md-descriptor-network-outline}

- [`mainnet`](#md-descriptor-network-mainnet)
- [`testnet`](#md-descriptor-network-testnet)
- [`signet`](#md-descriptor-network-signet)
- [`regtest`](#md-descriptor-network-regtest)

### `mainnet` {#md-descriptor-network-mainnet}

See [`mnemonic bundle --network mainnet`](#mnemonic-bundle-network-mainnet).

### `testnet` {#md-descriptor-network-testnet}

See [`mnemonic bundle --network testnet`](#mnemonic-bundle-network-testnet).

### `signet` {#md-descriptor-network-signet}

See [`mnemonic bundle --network signet`](#mnemonic-bundle-network-signet).

### `regtest` {#md-descriptor-network-regtest}

See [`mnemonic bundle --network regtest`](#mnemonic-bundle-network-regtest).

## `--chain` {#md-descriptor-chain}

Number widget, `0` or `1`. Collapse the `<0;1>` multipath group to one
chain (`0` = receive, `1` = change). Leave it unset for the multipath
form. Greyed while [`--change`](#md-descriptor-change) is set.

## `--change` {#md-descriptor-change}

Boolean. Sugar for `--chain 1`; greyed while `--chain` has a value.

## `--emit` {#md-descriptor-emit}

Dropdown. Enabled only in mode C; greyed otherwise, which also keeps a
stale `md1` choice off the command line (md refuses `--emit md1`
outside mode C, exit 64, and points to `md encode <TEMPLATE> --key …`).

### Outline {#md-descriptor-emit-outline}

- [`(none)`](#md-descriptor-emit-)
- [`md1`](#md-descriptor-emit-md1)

### `(none)` {#md-descriptor-emit-}

The default: no flag; stdout is the concrete descriptor.

### `md1` {#md-descriptor-emit-md1}

Put the **keyed** `md1` card on stdout instead of the descriptor,
minted from the seating result, with its engraving card on stderr.
Enables [`--out`](#md-descriptor-out),
[`--group-size`](#md-descriptor-group-size) and
[`--separator`](#md-descriptor-separator).

## `--out` {#md-descriptor-out}

Path widget. Write the keyed `md1` to FILE (created `0600`) instead of
stdout. Only with `--emit md1`.

## `--group-size` {#md-descriptor-group-size}

Number widget, `0..=255`, default `5` (`0` = unbroken). Groups the
engraving card on stderr. Only with `--emit md1`.

## `--separator` {#md-descriptor-separator}

Dropdown with one value, `space` (the default). Only with
`--emit md1`.

### `space` {#md-descriptor-separator-space}

ASCII space between groups.

## `--json` {#md-descriptor-json}

Boolean. Emit JSON output.

## `--verify-against` {#md-descriptor-verify-against}

Text widget. A **spend-equality** comparison target: an `md1` string,
or a FILE holding one or more. Exit `0` = spend-equal, `1` = not
spend-equal, `2` = an input that does not decode, `32` = a file that
cannot be read. Works with any input mode.

## `--accept-tie-mismatch` {#md-descriptor-accept-tie-mismatch}

Checkbox. Go on, with a warning, when key cards name a wallet and none
of them names the one that these keys make. Without it `md` refuses such
a set. It is for a wallet made after its key cards were cut. The line
under the box says what you accept: `Goes on when no key card names the wallet
that these keys make. A card of another wallet may be among them.
Compare the first two addresses with ones you know before you trust
it.`

One equal address is no proof: two wallets of the same keys can share
their first one. The window shows both addresses with the warning,
whatever "show stdout" and "show stderr" say. The box is never saved.

## `--experimental` {#md-descriptor-experimental}

Boolean. Accept a template with a spend path that requires no
signature, mirroring [`md encode --experimental`](#md-encode-experimental).

## `--allow-invalid-miniscript` {#md-descriptor-allow-invalid-miniscript}

Boolean (checkbox). Renders a card whose policy is not valid
miniscript (an untyped tree, a tap leaf whose root is not B, or a tap
leaf that can never be satisfied), which md refuses without it. md then
warns: funds sent to such a wallet may be unspendable, or spendable
without a signature. Ticking the box opens the dialog **Allow invalid
miniscript?**, which says so; only its **Allow invalid miniscript**
button ticks the box, and **Cancel**, Escape, Enter or a click outside
leave it unchecked (Cancel has focus). The tick is never saved or
restored, and it clears when **Run** is clicked with it set. A run that
carries it shows md's stderr (its WARNING) even with **show stderr**
off. A valid card and `--template` are unaffected.

## Positional `[PHRASES]`

One or more `md1` phrases (mode A), or, with `--from-mk1`, the keyless
policy card's phrases (mode C). Mutually exclusive with `--template`.

## Worked example — template + key

1. **md** tab; pick **Descriptor (md1 / template / key cards -> descriptor)**.
2. `--template`: `wpkh(@0/<0;1>/*)`.
3. Add a `--key` row:
   `@0=[73c5da0a/84'/0'/0']xpub6CatWdiZi…VMrjPC7PW6V`.
4. Choose `mainnet` in `--network`.
5. **Run**.

```text
exit: 0 — done
stdout:
wpkh([73c5da0a/84'/0'/0']xpub6BemYiVNp19ZzsXfZEitq3w1XJmqRCJcSbxPVjjkZEbmdd445fc9CJ9qiRzFf5MLa3KsF6tb8rWoVUfQW489vNiYJUAYvfiaDBP3Tq1adUC/<0;1>/*)#j8a2anzg
stderr:
note: coordinators for this descriptor, multipath form (verified versions only; newer: unmeasured):
  …
note: stdout is watch-only — public keys only, cannot spend
```

The xpub text differs from the one you pasted, but the key is the
same: md writes the xpub with a zero parent fingerprint, because a card
cannot carry one (the key and chain code are unchanged). Tick
`--change` and the same run prints the change-chain descriptor,
`…/1/*)#6m00nkeg`.

## Refusals

| Trigger | Refusal |
|---|---|
| `--template` without a `--key` | `md: --key @i=<XPUB> required when --template is supplied`, exit 64 (the GUI marks `--key` Required) |
| `--emit md1` outside mode C | md, exit 64 (the GUI greys `--emit`) |
| `--chain` and `--change` together | clap, exit 64 (the GUI greys the other) |
| A private key in `--key` | md refuses it (exit 2; a key of the other network, exit 8); the GUI refuses the run first |
