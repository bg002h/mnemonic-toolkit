# codex32 and BCH

All three card formats use Bose–Chaudhuri–Hocquenghem (BCH)\index{BCH code} error-correction codes over GF(32)\index{GF(32)}. This chapter covers the cryptographic mechanism at engineering depth — enough to reproduce the checksum computation by hand for a short payload, understand the error-detection / error-correction guarantees, and grasp why md1 and mk1 *fork* the polynomial while ms1 adopts BIP-93\index{BIP-93} codex32\index{codex32} directly.

For the formal codex32 spec see [BIP-93](https://github.com/bitcoin/bips/blob/master/bip-0093.mediawiki); for the original codex32 design analysis see the Pearlwort / Poelstra paper cited in §66.

## What a BCH code does

A BCH code is a class of cyclic block codes parameterised by (a) the field size `q`, (b) the codeword length `n`, (c) the dimension `k` (number of data symbols), and (d) the *designed distance* `δ` (minimum Hamming distance between any two codewords). The codec works in three steps:

1. **Encode.** The encoder appends `n − k` *check symbols* to the `k` data symbols. The check symbols are the unique values that make the full `n`-symbol string a multiple of a fixed *generator polynomial*\index{generator polynomial} `g(x)`. Geometrically: the codewords form a subspace of all length-`n` strings; the check symbols project the data onto that subspace.

2. **Detect.** The decoder computes the *syndrome* — the remainder of the received string modulo `g(x)`. Syndrome = 0 iff the received string is a codeword (no errors, or undetectable error pattern). Syndrome ≠ 0 signals one or more errors.

3. **Correct.** When the syndrome is nonzero, the decoder uses the BCH decoding algorithm (Berlekamp–Massey for the error-locator polynomial, then Chien search for the roots) to recover the error positions. The number of correctable errors is bounded by `⌊(δ − 1) / 2⌋`.

The `q = 32` choice in codex32 is what makes the alphabet a 32-character bech32 alphabet — each symbol holds 5 bits. Each card character is one GF(32) symbol; a card with payload length `k` and check length `n − k` is exactly `n` characters long.

## The codex32 alphabet

BIP-93 inherits the bech32\index{bech32} alphabet (introduced for BIP-173\index{BIP-173} SegWit addresses) with deliberate visual-disambiguation properties:

```text
values 0 to 31, in this order:  qpzry9x8gf2tvdw0s3jn54khce6mua7l
```

(`q` is 0, `p` is 1, `z` is 2, and so on to `7`, which is 30, and `l`, which is 31. The characters `1`, `b`, `i` and `o` are not in it. Two characters of the alphabet that look alike on a worn engraving have *different* GF(32) values, so a misread is detected by the BCH check.)

Each character carries 5 bits, so an `n`-character card holds `5n` bits of (data + check) capacity. The HRP and separator are not in the BCH-protected space; they are read literally and used as cofactors in the polynomial computation (see "HRP mixing" below).

## ms1: BIP-93 codex32 direct

ms1 uses the codex32 polynomial verbatim, as specified in BIP-93. The `ms-codec` crate calls into `rust-codex32` for both encode (compute check symbols, emit the card string) and decode (parse the card, verify the checksum, return the payload). There is no md1- or mk1-style fork.

The implication for cross-implementation work: an ms1 implementation in any other language can be built on any conforming BIP-93 codex32 library; ms1 *adds* nothing to the polynomial computation. The ms1 wire format (§II.3) describes only what payload bytes go into the codex32 envelope, not the BCH computation itself.

## md1 and mk1: forked BCH plumbing

md1 and mk1 use BCH codes over GF(32) with the *same algebraic machinery* as codex32 — same alphabet, same field, same encoding/decoding algorithms, **same generator polynomial coefficients** (regular and long code alike). The fork is not in the polynomial; it is in the **target residue** and the **HRP-mixing convention** layered on top of the shared generator.

md1's reference implementation pins one BCH code (the v0.11+ regular code\index{regular code}; the historical long code\index{long code} was retired together with the v0.x wire format). The generator coefficients (`GEN_REGULAR` in `crates/md-codec/src/bch.rs`) are the standard BCH(93,80,8) polynomial used across the bech32/codex32 family. The per-format differentiation appears in `MD_REGULAR_CONST`\index{MD\_REGULAR\_CONST} — a non-zero 65-bit constant derived from the top 65 bits of `SHA-256("shibbolethnums")` — that the verifier compares the polymod\index{polymod} output against. The format-specific constant is the **target residue**\index{target residue}. mk1's `bch.rs` follows the same shape with its own format-specific constant.

The BIP-93 design distance\index{BIP-93 design distance} properties — guaranteed correction of up to 4 unknown-position substitutions, or up to 8 known-position erasures, or up to 13 consecutive erasures — carry through because the *generator* is the same. The target-residue swap doesn't change the distance, only which polymod output counts as "valid" for the format.

### HRP mixing

The HRP is mixed in via the standard **BIP-173 HRP expansion**\index{HRP-mixing}: each character of the HRP contributes two values to the polymod input, namely `c >> 5` (the high-3-bit half) and `c & 31` (the low-5-bit half), with a zero separator between the two halves. The expanded HRP is *prepended* to the data + checksum stream before the polymod runs; the generator itself is unchanged. The reference implementation is at `crates/md-codec/src/bch.rs::hrp_expand`.

The verify path for md1 and mk1 is therefore:

1. Take `hrp_expand(hrp) || data_symbols || check_symbols` as a flat GF(32)-symbol stream.
2. Compute the polymod from the fixed initial state `POLYMOD_INIT = 0x23181b3`.
3. Compare the result against the target residue of the format and the code.

**ms1 is computed as BIP-93 writes it, without the HRP expansion:** the stream is `data_symbols || check_symbols` alone, and the initial state is `0x23181b3`. (That number is the state after the expanded HRP `ms`, counted from `1`; md1 and mk1 start from it and then add their own HRP.)

| Format | Code | HRP expanded into the stream | Target residue |
|---|---|---|---|
| ms1 | regular | no | `0x10ce0795c2fd1e62a` (BIP-93 `MS32_CONST`) |
| md1 | regular | yes | `0x0815c07747a3392e7` |
| mk1 | regular | yes | `0x1062435f91072fa5c` |
| mk1 | long | yes | `0x41890d7e441cbe97273` |

Consequences:

1. **No cross-format confusion.** A decoder applying mk1's target-residue check to an md1 string fails the comparison, regardless of payload content. The forked encoding prevents an md1 card from being mistakenly decoded as an mk1 card or vice versa, even when the character set overlaps.
2. **Format identification by prefix alone.** The HRP (`ms` / `mk` / `md`) is structurally inseparable from the polymod input. Stripping the HRP before BCH verification produces a different polymod path that matches no format's target residue. Format identification is therefore: read the HRP, dispatch to the correct codec, run its polymod (for md1 and mk1 with the HRP-expanded prefix, for ms1 from its start value), compare against the format's target residue.
3. **md1 and mk1 are distinct in the residue, not the polynomial.** Same generator polynomial, different target constants. There is no possibility of an mk1 codeword's polymod output accidentally matching `MD_REGULAR_CONST` (or vice versa) for any non-trivial payload.

### Why fork at all?

The decision tree:

- **ms1's payload (BIP-39 entropy / BIP-32 master seed)** is exactly what BIP-93 codex32 was designed for. The K-of-N share encoding (planned for ms-codec v0.2) is also already specified in BIP-93. ms1 adopting codex32 *directly* is value-aligned: no extra spec surface, no risk of divergence from BIP-93.
- **md1's payload (BIP-388 wallet-policy templates)** is not what codex32 was designed for. md1's wire format is a bit-aligned bytecode (§II.1) — a different shape than codex32's "secret blob with optional sharing." Forking the BCH plumbing lets md1 carry an arbitrary bit-aligned payload in a codex32-style envelope, with its own HRP-mixed BCH for cross-format safety.
- **mk1's payload (xpub + origin metadata)** is similarly outside codex32's scope. The same forked-BCH-plus-HRP-mixing pattern applies.

A previously-planned `mc-codex32` shared-crate extraction (sharing the forked-BCH plumbing between md1 and mk1 as a single dependency) was retired on 2026-05-03 — the HRP-mixed BCH is not generic enough to be useful outside the m-format pair. md1 and mk1 maintain their own `bch.rs` modules; the *pattern* will be documented in a future cross-repo `PATTERNS.md`.

## Worked decode example (no errors)

The cleanest way to convince yourself the BCH math is concrete: walk through a short md1 card by hand. Take the corpus vector for `wpkh_basic`, the template `wpkh(@0/<0;1>/*)`:

| Part | Value |
|---|---|
| HRP | `md` |
| Separator | `1` |
| Data symbols | `pqqgqpsq` |
| Check symbols | `w3qj3kpgceney` |
| Full card | `md1pqqgqpsqw3qj3kpgceney` |

Each character (data + check) is one GF(32) symbol. The decoder:

1. Strips `md1` (HRP + separator); retains `pqqgqpsqw3qj3kpgceney` as the GF(32)-symbol stream.
2. Computes the BCH syndrome by polynomial division: feed the stream + HRP-mixed initial state into the polynomial computation; read off the residue.
3. For a conforming md1 card, the residue equals the target residue `R_md1` (the format-specific constant pinned in `md-codec`'s `bch.rs`).
4. Decoder proceeds to parse the data symbols into the v0.30 wire format payload (§II.1).

For an actual bit-by-bit trace of the polynomial computation, see the reference implementation at `crates/md-codec/src/bch.rs`. The hand-computation is mechanically straightforward but symbol-dense; the worked example here is the high-level shape only.

## Error-detection guarantees

md1 uses the regular code only (its historical long code was retired in md-codec v0.12 along with the rest of the v0.x wire format). mk1 uses both: a string whose data part has 14 to 93 symbols is in the regular code, one of 96 to 108 symbols in the long code, and 94 and 95 do not occur. The first string of every mk1 card is a long one, with a checksum of 15 characters. ms1 uses the regular code; BIP-93 defines a long one that no ms1 needs. The guaranteed-correction counts follow from the BIP-93 BCH design distance:

| Error pattern | md1, and mk1's short strings (regular) | ms1 (regular) | mk1's long strings |
|---|---|---|---|
| Corrected (random-position substitutions) | Up to 4 | Up to 4 | Up to 4 |
| Corrected (known-position erasures) | Up to 8 | Up to 8 | Up to 8 |
| Corrected (consecutive erasures — single contiguous burn mark) | Up to 13 | Up to 13 | Up to 15 |

Any error pattern outside the corrected range either produces a different valid codeword (extremely rare; designed-against) or fails the check. For real-world engraving damage (a scratch obscuring 1–3 characters, light pitting on a small contiguous run), the codes are over-engineered.

What the BCH does *not* protect against:

- **Wrong HRP transcribed.** If the user engraves the HRP wrong (e.g., types `mk1...` for what should be `md1...`), the polynomial check fails. No correction is attempted across the wrong-HRP boundary; the codec returns an error and the user re-checks the HRP. This is the right behavior: a wrong HRP is almost certainly a typo, not a damage event, and silently auto-correcting it would risk decoding the wrong payload.
- **Cross-card binding.** The BCH guarantees a *single card* is intact. Cross-card invariants (the wallet tie on mk1, the multiset xpub-match rule, etc.) are computed at the toolkit layer after each card decodes individually. The BCH cannot detect a bundle assembled from cards belonging to different wallets — that's what `mnemonic verify-bundle` is for.

## Note on the retired long code

md1 carried a long code in v0.x — used for payloads exceeding the regular envelope. v0.12 introduced bit-aligned chunking (multiple regular-code cards carrying a chunked payload), which subsumed the long code's role; the long-code path was dropped at the same time. The `md` CLI refuses `--force-long-code` with exit 64.

mk1 kept its long code: a decoder for mk1 needs both (§II.2).

## Summary

- All three formats use BCH codes over GF(32) with the BIP-93 design distance.
- ms1 uses BIP-93 codex32 directly via `rust-codex32`.
- md1 and mk1 share the BIP-93 generator polynomials. They differ from codex32 in the HRP, which they mix in with the BIP-173 expansion, and from codex32 and each other in the **target residue** the verifier compares the polymod output against.
- The forked-vs-direct split is deliberate; the `mc-codex32` shared-crate extraction was retired on 2026-05-03.
- Cross-card binding (the wallet tie and the invariants of §IV.2) is enforced at the toolkit layer, not the BCH layer.

The wire-format chapters (§II.1 / §II.2 / §II.3) describe what the data symbols *encode*, which is the next layer above the BCH plumbing.
