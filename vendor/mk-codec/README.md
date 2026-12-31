# mk-codec

> **Not version 1 yet.** This software has not reached v1 and has not been
> formally released. Every version published so far is an early build, including
> those that GitHub or this page calls a release. Backward compatibility is not
> guaranteed: a later build may change commands, file formats and card formats,
> and may not read what an earlier one made. Nor is it guaranteed that the
> software and its downloads stay available.

Reference implementation of the **Mnemonic Key (MK)** backup format —
codex32-derived BCH-checksummed strings encoding individual extended
public keys (xpubs) for engraving alongside MD-encoded policy cards.

> **Status:** wire version 1 is implemented. `encode` / `decode`
> round-trip a `KeyCard` (xpub, origin path, optional master fingerprint,
> up to 255 wallet ties) through BCH-checksummed `mk1` strings with error
> correction, and the crate ships the conformance corpus
> (`test_vectors::V0_1_JSON`). The `mk` CLI is the sibling
> [`mk-cli`](../mk-cli/) crate.

## Design surface

- [`design/SPEC_mk_v0_1.md`](../../design/SPEC_mk_v0_1.md) — wire-format spec
- [`design/DECISIONS.md`](../../design/DECISIONS.md) — rolling decisions log
- [`bip/bip-mnemonic-key.mediawiki`](../../bip/bip-mnemonic-key.mediawiki) — BIP draft

## Sibling project

- [`bg002h/descriptor-mnemonic`](https://github.com/bg002h/descriptor-mnemonic) — the MD policy-template format and its reference implementation. MK is designed to engrave alongside MD policy cards for foreign-xpub multisig recovery.

## BCH layer

Per [`design/DECISIONS.md`](../../design/DECISIONS.md) §D-13, this crate carries its own copy of the BCH primitives, forked from the sibling [`md-codec`](https://github.com/bg002h/descriptor-mnemonic/tree/main/crates/md-codec). The planned extraction of a shared `mc-codex32` crate was retired on 2026-05-03 (`design/FOLLOWUPS.md` `mc-codex32-extraction-retired-2026-05-03`), so the fork is permanent: a BCH fix here must be checked against md-codec's copy too.

## See also

For the Rust API reference, see [docs/MK_CODEC_RUST_API.md](https://github.com/bg002h/mnemonic-key/blob/main/docs/MK_CODEC_RUST_API.md).

## License

Dual-licensed, at your option, under the MIT License or the Unlicense (SPDX `MIT OR Unlicense`) — see [`../../LICENSE`](../../LICENSE) and [`../../UNLICENSE`](../../UNLICENSE).
