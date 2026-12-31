# `mr member` {#mr-member}

Print one member of the set as a descriptor, md1 card or policy.

In the subcommand selector the form is titled **Member (a seat's descriptor)**.

> **GUI form:** see [GUI Forms › mr › member](#gui-form-mr-member).

## Outline {#mr-member-outline}

- [`--epoch`](#mr-member-epoch) — The epoch E
- [`--shape`](#mr-member-shape) — The shape k of a card with two or more shapes (0 … K − 1; default 0)
- [`--slot`](#mr-member-slot) — The slot S
- [`--keys`](#mr-member-keys) — Keys: mk1 plates (in groups or not, as `mk encode` prints them; a chunked plate's strings in one value, separated by spaces, or as values one after another) or `[fingerprint/path]xpub` records, each optionally `@i=`-bound
- [`--keys-file`](#mr-member-keys-file) — A file of keys: one key per line (a plate or a record, with its `@i=` binding where it has one), a chunked plate's strings as consecutive lines
- [`--seeds-file`](#mr-member-seeds-file) — A file of seeds only you can read (mode 600): one seed per line (its words, or its ms1 plate), as typed at the `--seeds -` prompt; repeat for each file, in seed order
- [`--seed-language`](#mr-member-seed-language) — The wordlist of seed n: `<n>=<lang>` (english, japanese, korean, spanish, chinese-simplified, chinese-traditional, french, italian, czech, portuguese)
- [`--accept-seed-language`](#mr-member-accept-seed-language) — Consent to use seed n in a language other than English
- [`--passphrase-file`](#mr-member-passphrase-file) — A seed's BIP-39 passphrase, read from a file: give `<n>=<path>` (`<n>` its input position) or `<letter>=<path>` (a letter one given seed has); one line end at the file's end is dropped
- [`--height`](#mr-member-height) — The tip's block height (`blocks` in your node's `bitcoin-cli getblockchaininfo`)
- [`--time`](#mr-member-time) — The tip's median time past, unix seconds (any u32) (`mediantime` in your node's `bitcoin-cli getblockchaininfo`)
- [`--accept-tip`](#mr-member-accept-tip) — Accept a tip whose height and time disagree with this release's anchor by more than 180 days
- [`--as`](#mr-member-as) — The output form
- [`--open-slot`](#mr-member-open-slot) — Hand out an open member (some key spends sooner than the template allows)
- [`--accept-clamped`](#mr-member-accept-clamped) — Accept a lock clamped at its minimum by a shift, to-deadline or add-deadline (prints "spendable immediately by")
- [`--reorder-slot`](#mr-member-reorder-slot) — Accept a member whose paths open in another order than at slot 0
- [`--lockup-slot`](#mr-member-lockup-slot) — Hand out a lock-up slot (no path spends without a lock)
- [`--lockup-no-window`](#mr-member-lockup-no-window) — Accept a lock-up window shorter than --min-lead
- [`--accept-deadline`](#mr-member-accept-deadline) — Accept a deadline already past or closer than --min-lead
- [`--beyond-horizon`](#mr-member-beyond-horizon) — Hand out a member beyond the heir's default scan
- [`--min-lead`](#mr-member-min-lead) — The minimum lead, in days (default 30)
- [`--for-spend`](#mr-member-for-spend) — Print the member as the source of a spend: importdescriptors JSON (inactive, timestamp 0) on stdout, the spend recipe on stderr; skips the tip check, the deadline and horizon guardrails and the hand-out consents, but an open slot still needs --open-slot
- [`--accept-tie-mismatch`](#mr-member-accept-tie-mismatch) — Go on with key plates that name another wallet than the one the keys make
- [`--accept-unconfirmed-seeds`](#mr-member-accept-unconfirmed-seeds) — Use seeds nothing on the card confirms
- [`--seat-check`](#mr-member-seat-check) — A seat's seat check as its holder compared it, as the kit notes give it: the card's set id (or its 8-hex-digit prefix) and a colon (optional on a run of one card), then `@i=sc:` and the 32 hex digits; ties a seat nothing on the card ties, and refuses a different key
- [`--min-deposit`](#mr-member-min-deposit) — The minimum sensible deposit to print, in sat (replaces the reference figure)
- [`--compromised`](#mr-member-compromised) — Declare this card's hot device lost or stolen (§7a): refuses unless --for-spend, which prints the destination rule
- [`--card`](#mr-member-card) — Another card of this set's chain, one card per value (a chunked card's strings in one value, separated by spaces); repeat for each card
- [`--next`](#mr-member-next) — With --for-spend, import the indexes up to the end of window k
- [`--kits-updated`](#mr-member-kits-updated) — The card's digest (16 hex digits), given only once every holder has told you that `mr verify --digest` passed at their kit: a member of an addendum or a successor needs it (not with --for-spend)
- [`--network`](#mr-member-network) — Network: main (default; `mainnet` is accepted too), signet, testnet or regtest

## `--epoch` {#mr-member-epoch}

Number field. A whole number, at least 0 and at most 4294967295. The epoch E. The form marks it `(required)`.

## `--shape` {#mr-member-shape}

Number field. A whole number, at least 0 and at most 4294967295. The shape k of a card with two or more shapes (0 … K − 1; default 0).

## `--slot` {#mr-member-slot}

Number field. A whole number, at least 0 and at most 4294967295. The slot S. The form marks it `(required)`.

## `--keys` {#mr-member-keys}

Text field, repeating. Keys: mk1 plates (in groups or not, as `mk encode` prints them; a chunked plate's strings in one value, separated by spaces, or as values one after another) or `[fingerprint/path]xpub` records, each optionally `@i=`-bound.

## `--keys-file` {#mr-member-keys-file}

Path field with a **Browse…** button (an open-file dialog). A file of keys: one key per line (a plate or a record, with its `@i=` binding where it has one), a chunked plate's strings as consecutive lines.

## `--seeds-file` {#mr-member-seeds-file}

Path field with a **Browse…** button (an open-file dialog). Repeatable. A file of seeds only you can read (mode 600): one seed per line (its words, or its ms1 plate), as typed at the `--seeds -` prompt; repeat for each file, in seed order.

## `--seed-language` {#mr-member-seed-language}

Repeating row: a seed position (a number) and a language from a dropdown (english, japanese, korean, spanish, chinese-simplified, chinese-traditional, french, italian, czech, portuguese), sent as `N=LANG`. The wordlist of seed n: `<n>=<lang>` (english, japanese, korean, spanish, chinese-simplified, chinese-traditional, french, italian, czech, portuguese).

## `--accept-seed-language` {#mr-member-accept-seed-language}

Repeating row: a seed position (a number), sent as `N`. Consent to use seed n in a language other than English.

## `--passphrase-file` {#mr-member-passphrase-file}

Repeating row: a seed position (a number) and a file, chosen with **Browse…** (an open-file dialog), sent as `N=PATH`. The GUI passes the path and never opens the file; `mr` reads and checks it. The paths are remembered between runs like any path field; the file contents never are. A seed's BIP-39 passphrase, read from a file: give `<n>=<path>` (`<n>` its input position) or `<letter>=<path>` (a letter one given seed has); one line end at the file's end is dropped.

## `--height` {#mr-member-height}

Number field. A whole number, at least 0 and at most 4294967295. The tip's block height (`blocks` in your node's `bitcoin-cli getblockchaininfo`). The form marks it `(required)`.

## `--time` {#mr-member-time}

Number field. A whole number, at least 0 and at most 4294967295. The tip's median time past, unix seconds (any u32) (`mediantime` in your node's `bitcoin-cli getblockchaininfo`). The form marks it `(required)`.

## `--accept-tip` {#mr-member-accept-tip}

Checkbox. Accept a tip whose height and time disagree with this release's anchor by more than 180 days.

## `--as` {#mr-member-as}

Dropdown: `descriptor`, `md1`, `policy`. The output form. The CLI's default is `descriptor`.

### Outline {#mr-member-as-outline}

- [`descriptor`]{#mr-member-as-descriptor} — The wallet descriptor as text.
- [`md1`]{#mr-member-as-md1} — The wallet policy in md1 form.
- [`policy`]{#mr-member-as-policy} — The signer registration policy.

## `--open-slot` {#mr-member-open-slot}

Checkbox. Hand out an open member (some key spends sooner than the template allows).

## `--accept-clamped` {#mr-member-accept-clamped}

Checkbox. Accept a lock clamped at its minimum by a shift, to-deadline or add-deadline (prints "spendable immediately by").

## `--reorder-slot` {#mr-member-reorder-slot}

Checkbox. Accept a member whose paths open in another order than at slot 0.

## `--lockup-slot` {#mr-member-lockup-slot}

Checkbox. Hand out a lock-up slot (no path spends without a lock).

## `--lockup-no-window` {#mr-member-lockup-no-window}

Checkbox. Accept a lock-up window shorter than --min-lead.

## `--accept-deadline` {#mr-member-accept-deadline}

Checkbox. Accept a deadline already past or closer than --min-lead.

## `--beyond-horizon` {#mr-member-beyond-horizon}

Checkbox. Hand out a member beyond the heir's default scan.

## `--min-lead` {#mr-member-min-lead}

Number field. A whole number, at least 0 and at most 4294967295. The minimum lead, in days (default 30). The CLI's default is `30`.

## `--for-spend` {#mr-member-for-spend}

Checkbox. Print the member as the source of a spend: importdescriptors JSON (inactive, timestamp 0) on stdout, the spend recipe on stderr; skips the tip check, the deadline and horizon guardrails and the hand-out consents, but an open slot still needs --open-slot.

## `--accept-tie-mismatch` {#mr-member-accept-tie-mismatch}

Checkbox. Go on with key plates that name another wallet than the one the keys make.

## `--accept-unconfirmed-seeds` {#mr-member-accept-unconfirmed-seeds}

Checkbox. Use seeds nothing on the card confirms.

## `--seat-check` {#mr-member-seat-check}

Text field, repeating. A seat's seat check as its holder compared it, as the kit notes give it: the card's set id (or its 8-hex-digit prefix) and a colon (optional on a run of one card), then `@i=sc:` and the 32 hex digits; ties a seat nothing on the card ties, and refuses a different key. Repeatable.

## `--min-deposit` {#mr-member-min-deposit}

Number field. A whole number, at least 0 and at most 2100000000000000. The minimum sensible deposit to print, in sat (replaces the reference figure).

## `--compromised` {#mr-member-compromised}

Checkbox. Declare this card's hot device lost or stolen (§7a): refuses unless --for-spend, which prints the destination rule.

## `--card` {#mr-member-card}

Text field, repeating. Another card of this set's chain, one card per value (a chunked card's strings in one value, separated by spaces); repeat for each card.

## `--next` {#mr-member-next}

Number field. A whole number, at most 2147482; k is at least 1. Use it only
with [`--for-spend`](#mr-member-for-spend), when a coin to spend sits past the
first 1,000 indexes: it imports the indexes up to the end of window k, as
`mr export --next k` searched it, 0 to k × 1000 + 999. Left empty, the import
is 0 to 999. One import takes at most 1,000,000 indexes, the last ones.

## `--kits-updated` {#mr-member-kits-updated}

Text field. The card's digest (16 hex digits), given only once every holder has told you that `mr verify --digest` passed at their kit: a member of an addendum or a successor needs it (not with --for-spend).

## `--network` {#mr-member-network}

Dropdown: `main`, `signet`, `testnet`, `regtest`. Network: main (default; `mainnet` is accepted too), signet, testnet or regtest. The CLI's default is `main`; the GUI field starts empty until you [choose the network](#tab-mr).

### Outline {#mr-member-network-outline}

- [`main`]{#mr-member-network-main} — Bitcoin mainnet, where coins have real value.
- [`signet`]{#mr-member-network-signet} — The signed Bitcoin test network.
- [`testnet`]{#mr-member-network-testnet} — The public Bitcoin test network.
- [`regtest`]{#mr-member-network-regtest} — A local test chain.

## Positional `mr1`

The card's mr1 strings (one, or each chunk of a chunked card). Required. Repeating: one string per row.
