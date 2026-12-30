# Appendix C — BIP-32 derivation primer

BIP-32 is how one secret seed becomes an unlimited tree of public-
private keypairs. It is the foundation of every "HD" (hierarchical
deterministic) wallet.

For the formal spec see
[BIP-32](https://github.com/bitcoin/bips/blob/master/bip-0032.mediawiki).

## The basics

A BIP-32 *master node* is a 32-byte private key plus a 32-byte
"chain code" (extra entropy: without it, one child key does not give
its siblings). An extended public key (`xpub`) holds the chain code,
so with the xpub that protection is gone; see [Why hardening matters
for recovery](#why-hardening-matters-for-recovery). From any node, two
operations produce a child node:

- **Normal (non-hardened) derivation:** `child_i = HMAC-SHA-512(parent_chain_code, parent_pubkey || i)`
- **Hardened derivation:** `child_i' = HMAC-SHA-512(parent_chain_code, 0x00 || parent_privkey || ser32(i))` where the resulting child is labelled with index `i + 2^31`.

The leading `0x00` byte makes the hardened-derivation HMAC input
exactly 33 bytes, matching the length of a compressed pubkey used
in normal derivation; this is what differentiates the two paths.

Hardened derivation needs the parent's *private* key; normal
derivation can be done with only the parent's *public* key — which is
why xpubs can derive child addresses without exposing privkeys.

## Path notation

A BIP-32 derivation path is a slash-separated sequence:

```text
m / 84' / 0' / 0' / 0 / 5
```

- `m` = master.
- `'` (or `h`, or `H`) = hardened (add `2^31` to the index).
- Subsequent unprimed indices = non-hardened.

The standard wallet path `m/84'/0'/0'/0/5` reads:
"the 6th external receive address (index 5) of account 0 of Bitcoin
(coin 0) with BIP-84 (purpose 84')".

## Standard purpose paths

| Purpose | Path | Address shape |
|---|---|---|
| BIP-44 | `m/44'/0'/0'` | `1...` (legacy P2PKH) |
| BIP-49 | `m/49'/0'/0'` | `3...` (P2SH-wrapped P2WPKH) |
| BIP-84 | `m/84'/0'/0'` | `bc1q...` (native SegWit P2WPKH) |
| BIP-86 | `m/86'/0'/0'` | `bc1p...` (single-key taproot) |
| BIP-87 | `m/87'/0'/0'` | multisig (script-type-agnostic) |
| BIP-48 | `m/48'/0'/0'/2'` | multisig (script-type indexed via 4th level) |

Coin index `0` = Bitcoin mainnet; `1` = testnet/signet/regtest.

The mk1 card carries the *origin* — the master fingerprint plus the
hardened path used. Recovery software needs both to know which
sub-tree of the master node a given xpub came from.

## Multipath descriptors

Modern wallets use multipath notation `<0;1>/*` to mean "the same
xpub, with chain 0 for receives and chain 1 for change, then any
non-hardened child along the wildcard". This is what's actually
emitted on md1 cards — a wallet policy with multipath.

```text
wpkh([fp/84'/0'/0']xpub.../<0;1>/*)
```

reads "for each chain (0 = receive, 1 = change), all non-hardened
children form valid receive/change addresses."

## Why hardening matters for recovery

An xpub gives every public key below it that non-hardened steps make.
And an xpub together with **any one private key below it** that only
non-hardened steps made gives the xpub's own private key, and so every
private key under it (BIP-32, "Implications").

For a usual wallet this means: the account's xpub and the private key
of a **single address**, a WIF for example, are the whole account. The
xpub is on the mk1 and md1 cards and in every watch-only wallet. So
guard a private key that you take out of a wallet as you guard the
seed, for as long as that wallet holds coins. `mnemonic convert` prints
a note when it makes such a key.

A hardened step stops this. Whoever has the xpub of one account and a
private key below it learns nothing about another account: that is why
purpose, coin and account are hardened.

The m-format constellation follows this convention: hardened path up to the
account level, then non-hardened wildcards for receive/change.
