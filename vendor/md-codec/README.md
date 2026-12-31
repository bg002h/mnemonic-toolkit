# md-codec

> **Not version 1 yet.** This software has not reached v1 and has not been
> formally released. Every version published so far is an early build, including
> those that GitHub or this page calls a release. Backward compatibility is not
> guaranteed: a later build may change commands, file formats and card formats,
> and may not read what an earlier one made. Nor is it guaranteed that the
> software and its downloads stay available.

Reference implementation of the **Mnemonic Descriptor (MD)** format —
an engravable backup format for [BIP 388 wallet policies][bip388].

MD is to *wallet structure* what BIP 39 is to *seed entropy*: a canonical
engravable backup format. A 24-word BIP 39 phrase restores a wallet's keys; an
MD string restores a wallet's spending policy — the miniscript template, the
derivation paths and, on a card made with keys, the cosigner xpubs.

> **Scope note (v0.6+):** MD is *neutral* on hardware-signer compatibility.
> An MD-encoded backup is structurally well-formed if and only if the policy
> parses under BIP 388 + BIP 379; whether the policy is signable on a
> particular hardware signer is a separate concern handled by your wallet
> software and your signer's firmware. **You are responsible for ensuring
> your policy is signable on your target signer.** This crate ships no
> signer-subset validator (there is no `md-signer-compat` crate in this
> workspace); a caller that wants one checks the policy itself, above
> md-codec. See the BIP draft §"Signer compatibility (informational)" for the
> full framing.

See the [BIP draft](../../bip/bip-mnemonic-descriptor.mediawiki) for
the format specification and the
[design notes](../../design/POLICY_BACKUP.md) for the rationale.

## CLI

The `md` CLI ships in the sibling [`md-cli`](../md-cli/) crate. As of
md-codec v0.16.0, this crate is library-only — `cargo install md-codec`
no longer produces a binary. To install the CLI:

```sh
cargo install --path crates/md-cli
```

See [`crates/md-cli/README.md`](../md-cli/README.md) for the subcommand
reference, network-selection notes, and feature flags.

[bip388]: https://github.com/bitcoin/bips/blob/master/bip-0388.mediawiki

## Quickstart

md-codec is ahead of crates.io: the newest published release there is
0.42.0, so `md-codec = "0.49"` does not resolve. Depend on a release tag from
git instead, and repeat this workspace's `miniscript` patch, because a
dependency's `[patch.crates-io]` does not apply to your workspace and the
default `derive` feature does not compile against crates.io miniscript
(no `Descriptor::derive_at_index`, no `Terminal::SortedMulti`/`SortedMultiA`):

```toml
[dependencies]
md-codec = { git = "https://github.com/bg002h/descriptor-mnemonic", tag = "md-codec-v0.55.0" }

[patch.crates-io]
miniscript = { git = "https://github.com/rust-bitcoin/rust-miniscript", rev = "ff4732e5f75aa555682343cb180fa72ee3e8e9d5" }
```

Take the `miniscript` rev from this repository's root `Cargo.toml` at the tag
you pin. The sibling consumers (mnemonic-toolkit, mnemonic-engrave,
mnemonic-refugium) pin md-codec by git rev the same way.

Decode an engraved md1 card and encode it back:

```rust
use md_codec::{decode_md1_string, descriptor_to_template, encode_md1_string};

// A single-string card: `wpkh(@0/<0;1>/*)` with origin m/84'/0'/0'.
let card = "md1pqpm6jzzqqvqlqvrt6fr6t3wd";
let descriptor = decode_md1_string(card)?;
println!("template: {}", descriptor_to_template(&descriptor)?);

// Encoding is canonical: the decoded descriptor re-encodes to the same card.
assert_eq!(encode_md1_string(&descriptor)?, card);
# Ok::<(), Box<dyn std::error::Error>>(())
```

The crate-level rustdoc summarises the wire format and lists the modules;
the normative format is the [BIP draft](../../bip/bip-mnemonic-descriptor.mediawiki).
Build the rustdoc for this version locally with
`cargo doc -p md-codec --no-deps --open` (docs.rs has only the crates.io
releases).

## BCH error correction (v0.34.0+)

md-codec v0.34.0 exposes a `decode_with_correction` wrapper that runs
BCH error-correction (`BCH(93,80,8)`, `t=4`: up to four substitution
errors per chunk) before the standard decode pipeline. Use it when a
backup card may have a small number of damaged characters:

```rust
use md_codec::decode_with_correction;

// The card above with one character damaged (`jzzq` engraved as `jz2q`).
let inputs = ["md1pqpm6jz2qqvqlqvrt6fr6t3wd"];
let (descriptor, corrections) = decode_with_correction(&inputs)?;
for c in &corrections {
    println!("chunk {} pos {}: {:?} -> {:?}", c.chunk_index, c.position, c.was, c.now);
}
assert_eq!(corrections.len(), 1);
assert_eq!(md_codec::encode_md1_string(&descriptor)?, "md1pqpm6jzzqqvqlqvrt6fr6t3wd");
# Ok::<(), md_codec::Error>(())
```

The underlying BCH primitives (`bch::polymod_run`, `bch::hrp_expand`,
`bch::MD_REGULAR_CONST`, etc.) are also `pub` for downstream consumers
that need direct access (e.g., the `mnemonic-toolkit` `repair.rs`
delegates to `decode_with_correction` rather than reimplementing the
BCH arithmetic). The newly-exposed `bch_decode` module contains the
Berlekamp-Massey + Chien-search + Forney port (~450 LOC) that powers
the wrapper.

Multi-chunk inputs are processed atomically: if ANY chunk exceeds
the `t=4` correction capacity, the call returns
`Error::TooManyErrors { chunk_index, bound: 8 }` and no partial
result is emitted (the failing chunk's index is named for diagnostics).

A single non-chunked md1 string (the form plain `encode` emits for small payloads) is corrected the same way
(md-codec v0.35.0+).

## Cargo features

| Feature | Default? | Purpose |
|---|---|---|
| `derive` | yes | Enable `Descriptor::derive_address` (pulls in `miniscript` as a dep for the v0.32 AST → `miniscript::Descriptor` converter). |

md-codec became library-only at v0.16.0; the original CLI features
(`cli`, `cli-compiler`, `json`) moved to the sibling `md-cli` crate.
The `derive` feature was added at v0.32.0 — pure-codec consumers who
don't need address derivation can opt out with `default-features = false`.
Without `derive`, md-codec does not depend on `miniscript`, so the
`[patch.crates-io]` line above is not needed:

```toml
[dependencies]
md-codec = { git = "https://github.com/bg002h/descriptor-mnemonic", tag = "md-codec-v0.55.0", default-features = false }
```

Without `derive`, `policy_shape` never reports `complete = true` and
`skeleton` never returns a key: it returns `SkeletonError::KeysDoNotExpand`
for a card whose keys do not expand (that check runs first), and
`SkeletonError::NotMiniscript` otherwise. The miniscript type rule a
summary depends on needs `miniscript`, so no policy gets a spend-path
summary or a coordinator key in that build. For the same reason that build
writes no new card: `encode_payload`, `encode_md1_string`, `split` and
`canonical_payload_bytes` return `Error::NotMiniscript`. Reading, the ids and
the `*_unadmitted` writers, which print a card that already exists, work.

## License

Dual-licensed, at your option, under the MIT License or the Unlicense
(SPDX `MIT OR Unlicense`) — see [`../../LICENSE`](../../LICENSE) and
[`../../UNLICENSE`](../../UNLICENSE).
