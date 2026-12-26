# Appendix A — Glossary

Definitions are intentionally terse for v0.1; expanded in Phase 7. For
deeper background, see the newcomer primers in
[Appendix B](#appendix-b-bip-39-entropy-primer)–[Appendix E](#appendix-e-codex32-bch-m-codec-error-correction).

## BCH

Bose–Chaudhuri–Hocquenghem error-correction code. The `mk-codec` and
`md-codec` use a Bitcoin-tuned BCH polynomial (forked from BIP-93
codex32) to detect and locate engraving errors on each card. The
`ms-codec` uses BIP-93 codex32 directly (via `rust-codex32`).

## BIP-32

Hierarchical Deterministic (HD) wallet derivation. Defines extended
keys (`xprv` / `xpub`) and child-key derivation paths like
`m/84'/0'/0'`. See [Appendix C](#appendix-c-bip-32-derivation-primer).

## BIP-38

Passphrase encryption of a single private key. Used by the toolkit's
`mnemonic convert` subcommand for the `bip38` and `minikey` node types.
v0.8 introduced a distinct `--bip38-passphrase` channel separate from
the BIP-39 passphrase.

## BIP-39

Mnemonic phrase encoding of wallet entropy as 12, 15, 18, 21, or 24
English (or other-language) words. The "seed phrase" stored on the
**ms1** card. See [Appendix B](#appendix-b-bip-39-entropy-primer).

## BIP-44 / BIP-49 / BIP-84 / BIP-86

Purpose-field constants for single-sig HD wallets:
`44'` = legacy P2PKH, `49'` = P2SH-wrapped P2WPKH, `84'` = native
SegWit P2WPKH, `86'` = single-key taproot.

## BIP-85

Deterministic child-entropy derivation. From a single master seed,
derive deterministic child secrets for other wallets, password
strings, raw entropy, or BIP-85 DICE entropy. Exposed via
`mnemonic derive-child`.

## BIP-93

The codex32 standard. A Bitcoin-tuned 32-character alphabet with a
BCH-style checksum and human-readable prefix. Adopted directly by
the **ms1** format; **md1** and **mk1** fork the BCH plumbing.

## BIP-388

Wallet-policy descriptor templates. A canonical JSON shape for
exchanging multisig descriptors between wallets. Exposed via
`mnemonic export-wallet --format bip388`.

## bundle

The 3-card aggregate (ms1 + mk1 + md1) emitted by `mnemonic bundle`.
Each card is independently BCH-checksummed by its sibling codec; the
each mk1 card names the wallet by its [tie](#wallet-tie-glossary), which can
be worked out from an md1 card that holds the keys. (The `mnemonic`
toolkit is the integration *layer* over the three card formats; it
emits no separate "toolkit card" of its own.)

## card

A single engravable string emitted by one of the three card codecs:
**ms1** (secret), **mk1** (key), or **md1** (descriptor). Each card
carries its own BCH checksum so partial damage is locatable.

## checksum

The BCH residue suffix on every card. `ms1` uses BIP-93 codex32; `md1`
and `mk1` use HRP-mixed BCH (forked from codex32, not upstream-shared).

## codex32

The BIP-93 checksummed alphabet used by `ms-codec`. See **BCH**.

## cosigner

A participant in a multisig wallet, contributing one xpub. The toolkit
takes one `--slot @N.<subkey>=<value>` per cosigner when synthesising a
multi-source bundle.

## derivation path

A BIP-32 path string like `m/84'/0'/0'/0/0`. Apostrophes mark hardened
indices.

## descriptor

A Bitcoin Core wallet description-language string like
`wsh(sortedmulti(2,xpub.../84h/0h/0h/0/*,xpub.../84h/0h/0h/0/*))#cksum`.
The **md1** card encodes a descriptor.

## DICE

A BIP-85 application emitting deterministic dice rolls (1–6) or
n-sided rolls. Useful for paper-friendly child entropy. Added in
toolkit v0.8.

## engraving card

A printable layout that includes one card string plus its visual
checksum row, formatted for steel engraving. The `--no-engraving-card`
flag suppresses generation.

## entropy

Raw byte-level wallet seed material. BIP-39 phrases encode entropy of
128, 160, 192, 224, or 256 bits.

## exit code

The number a binary returns when it ends. Every binary in the
constellation uses the same codes: 0 done, 64 a bad command line, 101
an internal error, 130 stopped by the operator, and otherwise a sum of
the bits 1 (a check said no), 2 (an input is invalid), 4 (verify before
trusting), 8 (refused), 16 (a correction was applied) and 32 (a file,
device or helper failed). See [Appendix J](#appendix-j-exit-codes).

## fingerprint

The first 4 bytes of HASH160 of a public master key. Identifies a
wallet origin in BIP-32 / BIP-388 derivations.

## HMAC-SHA-512

The keyed-hash primitive driving BIP-32 child-key derivation and
BIP-85 child-entropy derivation.

## m-format constellation

The four sibling formats — **ms1**, **mk1**, **md1**, and the
`mnemonic-toolkit` integration layer. The "star" is the visual mental
model: toolkit at the centre, three card formats radiating out.

## me / me-cli

The SeedHammer II host CLI of repo `bg002h/mnemonic-engrave`. It owns
no card format: it converts a public md1 or mk1 string, or a bearer mt1 string, to an
NFC payload, checks a wallet backup's plates (`me bundle`), and packs
payloads for the machine (`me sysw pack`, `me seal`). It refuses every
ms1 on its NFC and bundle paths. See the
[`me` reference](#me-me-cli-reference).

## md1 / md-cli / md-codec

The descriptor card. Encodes a BIP-388-style wallet policy. CLI
binary `md`; library crate `md-codec` in repo
`bg002h/descriptor-mnemonic`.

## mk1 / mk-cli / mk-codec

The key card. Encodes an xpub plus its BIP-32 origin (master
fingerprint + derivation path). CLI binary `mk` (since v0.2);
library crate `mk-codec`. Repo `bg002h/mnemonic-key`.

## ms1 / ms-cli / ms-codec

The secret card. Encodes BIP-39 entropy (recovers the seed). CLI
binary `ms`; library crate `ms-codec`. Repo `bg002h/mnemonic-secret`.
Emitted per-slot in any bundle mode whenever the slot is
secret-bearing (supplied via `--slot @i.phrase=`, `entropy=`,
`wif=`, or `xprv=`). Watch-only slots have empty-string sentinels —
see SPEC §5.8 emission rule (mode-uniform across single-sig,
template multisig, descriptor multisig, multi-source, and hybrid).

## mt1 / mt-cli / mt-codec

The transaction card. Encodes an already-signed Bitcoin transaction as
a set of codex32 strings, all required; the set is **bearer** (anyone
holding it can broadcast the transaction). CLI binary `mt`; library
crate `mt-codec`. Repo `bg002h/mnemonic-transaction`. See the
[`mt` reference](#mt-mt-cli-reference).

## mnemonic

The integration CLI binary, shipped by the `mnemonic-toolkit` crate.
`mnemonic --help` lists its subcommands; the main ones are `bundle`,
`verify-bundle`, `restore`, `convert`, `addresses`, `export-wallet` and
`import-wallet`. Multi-source seeds, xpubs, and related wallet
inputs flow in via the uniform `--slot @N.<subkey>=<value>` shape
(where `@N` is a cosigner index).

## mnemonic phrase

A BIP-39 seed phrase. The plain-text representation of wallet
entropy.

## multi

A descriptor key-list constructor: `multi(K, key1, key2, …)` — keys
remain in the original order.

## multisig

A wallet that requires *at least K of N* cosigners' signatures to
spend. Composed at the script layer, not the seed layer; each
cosigner has their own seed. Toolkit support: `wsh-multi`,
`wsh-sortedmulti`, `sh-wsh-multi`, `sh-wsh-sortedmulti`, `tr-multi-a`,
`tr-sortedmulti-a`.

## multi_a

The taproot variant of `multi`, defined in BIP-386 (`multi_a`
descriptor) and exchanged via BIP-388 (wallet policy).

## NUMS internal key

A Nothing Up My Sleeve elliptic-curve point used as the taproot
internal key when a multisig is engraved with no cooperative-spend
path. Selected via `mnemonic export-wallet --taproot-internal-key nums`.

## SLIP-0132

The convention for prefixing extended-key serialisations with format-
identifying bytes (`xpub` / `ypub` / `zpub` / `Ypub` / `Zpub` etc.).
Toolkit v0.6 added prefix-tolerant input + a `--xpub-prefix` output
flag.

## slot

The toolkit's `--slot @N.<subkey>=<value>` input shape, where `@N` is
a cosigner index in a multisig wallet and `<subkey>` is `phrase`,
`entropy`, `xpub`, etc.

## sortedmulti

A descriptor key-list constructor that lexicographically sorts keys
before script construction; signing is order-independent.

## sortedmulti_a

The taproot variant of `sortedmulti`.

## taproot

BIP-341 single-leaf or multi-leaf P2TR script type. Toolkit supports
single-key taproot (BIP-86) and multisig taproot via `tr-multi-a` /
`tr-sortedmulti-a` templates.

## threshold (K-of-N)

A multisig parameter: any K of the N cosigners can sign. Set via
`--threshold K` (any value 1..=N). Note: K-of-N *secret-share splitting*
(splitting the seed itself into N shares) is a separate feature:
`mnemonic ms-shares split`.

## tr (taproot descriptor)

The descriptor outer wrapper for a taproot output: `tr(internal_key,
{leaf1, leaf2, …})`.

## repair (BCH error-correction)

A `mnemonic` subcommand introduced in v0.22.0 that uses the BIP-93
codex32 BCH code family to fix up to four substitution errors per
chunk in any `ms1` / `mk1` / `md1` card. Documented in chapter
*`mnemonic` reference*, section *`mnemonic repair`*. Also fires
automatically on decode failures in `convert` and `inspect` (an
`auto-fire short-circuit` prints a confidently-verified mk1/md1
correction as advice, and the verb still exits `2` because its input
was invalid; since Cycle F an `ms1` substitution-
correction is instead a VERIFY-ME candidate — it is NOT auto-applied but
falls through with an advisory); opt out with the global
`--no-auto-repair` flag.

## inspect (card-contents summary)

A `mnemonic` subcommand introduced in v0.22.0 that decodes any
`ms1` / `mk1` / `md1` card and prints a per-kind summary (tag /
bit-strength for `ms1`; xpub / fingerprint / origin path for `mk1`;
the keyless `@N` wallet-policy template / placeholder count / tree tag /
wallet-policy mode for `md1`). Sensitive `ms1` entropy hex is suppressed
by default; `--reveal-secret` opts in.

## verify-bundle

A `mnemonic` subcommand that re-derives expected card content from a
seed (or a partial set of cards) and checks parity across the three
cards.

## watch-only wallet

A wallet holding only public keys (`xpub`, descriptor) and no signing
material. Created via `mnemonic export-wallet`.

## wallet tie {#wallet-tie-glossary}

Four bytes that name a wallet, written as 8 hex characters: a hash of its
first scripts and of all its keys. A key card (`mk1`) carries the ties of
the wallets it is for, or none. The tie is the same for every order of the
keys of a `sortedmulti`, and does not depend on paths, fingerprints or the
network. `md inspect` prints it for an `md1` card that holds every key. It
shows that cards belong together; it is no secret and no proof of ownership.

## wallet_policy

The BIP-388 JSON shape: `{ name, description, description_template,
keys_info }`. Emitted via
`mnemonic export-wallet --format bip388`, which also writes the template as
`desc_template`, the name Coldcard Edge reads.

## wsh

Witness Script Hash — the descriptor wrapper for native SegWit
multisig (`wsh(multi(...))`, `wsh(sortedmulti(...))`).

## xprv / xpub

BIP-32 extended private / public keys. The 78-byte serialisation
that propagates across BIP-32 derivations.
