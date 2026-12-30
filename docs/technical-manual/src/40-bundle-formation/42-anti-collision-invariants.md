# Anti-Collision Invariants

Bundle integrity rests on five invariants that police whether a set of recovered cards is *the same bundle* or fragments from different wallets pretending to be one. This chapter walks each invariant against its HEAD implementation: the wallet that the key cards name, the multiset `md1_xpub_match` rule, the four-case ms1 short-circuit table, the mk1 cosigner-mapping diagnostic, and BIP-388 distinct-key enforcement.

All five fire during `mnemonic verify-bundle`; only the BIP-388 rule additionally fires at bundle creation time (`mnemonic bundle`). The verify-bundle dispatch entry is `cmd::verify_bundle::run` at `mnemonic-toolkit/crates/mnemonic-toolkit/src/cmd/verify_bundle.rs::run`; the multisig per-cosigner emission core is `emit_multisig_checks` at `verify_bundle.rs::emit_multisig_checks`; the BIP-388 distinctness checks live at `mnemonic-toolkit/crates/mnemonic-toolkit/src/parse_descriptor.rs::check_key_vector_distinctness` (descriptor layer) and `mnemonic-toolkit/crates/mnemonic-toolkit/src/cmd/bundle.rs::check_resolved_slots_distinctness` (template-mode CLI layer) — both now typed `DerivationPath` equality. Subsequent references to these four files within this chapter use bare filenames.

## Invariant 1 — The key cards name this wallet

\index{wallet tie (bundle)}Every mk1 card of a bundle carries the wallet's **tie**, four bytes over the wallet's first scripts and all its keys (§II.2; `md_codec::compute_wallet_tie`). `mnemonic bundle` writes it on each key card, prints it on the engraving card, and makes no card that names a template's id instead; with `--untied` the cards name no wallet.

`verify-bundle` computes the tie of the wallet it checks and gives one row `mk1_wallet_tie` (`mk1_wallet_tie[i]` in a multisig) for each key card (`wallet_tie.rs::bundle_rows`):

| The card | Row |
|---|---|
| names this wallet | ok |
| names others, and another card names this wallet | ok; the detail says that it is right only if its key is also used in this wallet |
| names others, and no card names this wallet | fail |
| names none | `not checked`: `"status": "not checked"`, `"passed": null`; the last line says that the tie was not compared |

One key can stand in two wallets, and the other wallet's key card then has the right xpub, fingerprint and path. Only this row tells the two apart. `restore` gives the same verdict on the wallet that it completes, and refuses it when no card names it (exit 1; `--accept-tie-mismatch` goes on).

\index{cross-card binding (bundle)}**The ids on the plates bind nothing.** An mk1 card's `chunk_set_id` is the first 20 bits of SHA-256 of its content. It groups the strings of one card (`verify-bundle` reads the cards by it) and differs from card to card of one bundle. Two cards of one bundle share an id by chance with a probability of 2⁻²⁰; `verify-bundle` then does not read them as two cards and fails. The md1 engraved identifier (4 hex chars) is `policy_id[0..2]`.

## Invariant 2 — Multiset `md1_xpub_match` (sort-then-compare)

\index{md1\_xpub\_match}\index{multiset semantics}The `md1_xpub_match` check (`verify_bundle.rs::emit_multisig_checks`) asserts that the **multiset** of pubkeys in the supplied md1's `Tag::Pubkeys = 0x06` TLV equals the multiset of pubkeys in the expected md1's same TLV. Implementation:

```rust
let exp_pubs: Vec<[u8; 65]> = expected_md_decoded.tlv.pubkeys ...
let act_pubs: Vec<[u8; 65]> = desc.tlv.pubkeys ...
let mut exp_sorted = exp_pubs.clone();
let mut act_sorted = act_pubs.clone();
exp_sorted.sort();
act_sorted.sort();
let pubkeys_match = exp_sorted == act_sorted;
```

\index{multiplicity (multiset)}Three pieces of pedantry matter here:

- **Set equality, not order equality.** A `wsh(multi(2,@0,@1,@2))` template with cosigners written in slot-index order vs. xpub-sort order would otherwise produce two distinct bundles with the same wallet semantics. Sort-then-compare neutralizes that.
- **Multiplicity matters.** A degenerate `wsh(multi(K,@0,@0))` (same key twice) would compare equal to `wsh(multi(K,@0,@1))` under plain set semantics. The sorted-Vec equality preserves multiplicity: two copies of pubkey *X* in `exp_pubs` require two copies in `act_pubs`. SPEC v0.5 §5.7 line 138 makes this normative.
- **65-byte form, not 33-byte form.** The comparison uses 65 bytes of each entry (`chain_code || compressed_pubkey`, `AccountKey::key`, `synthesize.rs::xpub_to_65`). The parent fingerprint, which the entry holds too, does not enter: `00000000` there says that it is not known. Two xpubs with the same compressed pubkey but different chain codes are *distinct* under this comparison — which is the correct behavior, since a BIP-32 derivation step depends on the chain code as well as the parent pubkey.

The check fails with `passed: false` and populated forensic fields (`expected` and `actual` set to comma-joined hex; `diff_byte_offset` set to first-differ index). The `detail` text reads `"md1 pubkeys differ from expected set"`.

Single-sig (N=1) uses a separate path: `emit_md1_checks` (`verify_bundle.rs::emit_md1_checks`) compares only the *first* pubkey via `.first()` rather than the full sorted multiset — there is only one cosigner, so multiplicity is vacuous. Its success detail reads `"65-byte xpub matches expected"` (`verify_bundle.rs::emit_md1_checks`); failure detail reads `"md1 xpub differs from expected"`. The multiset semantics described above apply to the multisig path (`emit_multisig_checks`, `verify_bundle.rs::emit_multisig_checks`) only.

## Invariant 3 — Four-case ms1 short-circuit table

\index{ms1 four-case table}Per-cosigner ms1 checks divide into four mutually-exclusive cases per SPEC v0.5 §5.7 (`verify_bundle.rs::emit_multisig_checks`). The check emits *exactly two* rows per slot: `ms1_decode[i]` and `ms1_entropy_match[i]`. The case-split discriminator is `expected.ms1[i].is_empty()` (watch-only sentinel) combined with whether `supplied.ms1[i]` is present and whether it decodes:

| Case | `expected.ms1[i]` | `supplied.ms1[i]` | `ms_codec::decode(supplied)` | `ms1_decode[i]` | `ms1_entropy_match[i]` |
|---|---|---|---|---|---|
| 1 | `""` (watch-only) | any | any | `passed: true`, `decode_error: "skipped: watch-only slot"` | `passed: true`, `decode_error: "skipped: watch-only slot"` |
| 2 | non-empty | non-empty | `Ok(...)` | `passed: true` | `passed: true` if byte-equal; else `false` + forensic fields |
| 3 | non-empty | non-empty | `Err(e)` | `passed: false`, `decode_error: <e>`† | `passed: true`, `decode_error: "skipped: ms1 decode failed"` |
| 4 | non-empty | empty / missing | n/a | `passed: false`, `decode_error: "error: ms1[{i}] expected (full-mode bundle) but not supplied"` | `passed: false`, `decode_error: "skipped: ms1[{i}] not supplied"` |

†Rows marked `<e>` or `<mk_codec error message>` carry the `format!("{:?}", e)` Debug representation of the underlying codec error (`verify_bundle.rs::emit_multisig_checks`, `verify_bundle.rs::emit_multisig_checks`), not the `Display` form.

The table and the text below give the values in the program. On output a row whose `decode_error` starts `skipped:` and that did not fail reads `not checked: <why>`, in `--json` `"status": "not checked"` with `"passed": null`: a check that did not run is not shown as a pass.

\index{cascade-skip}Three principles to internalize:

- **Case 1 is silent absorption.** Supplying `--ms1 ms1...` to a slot whose expected ms1 is empty is *not* an error — the table treats it as a noop. This is essential for hybrid multisig: a user re-running `verify-bundle` after stamping with the original CLI invocation may pass all ms1 strings for all slots; only the secret-bearing slots are checked.
- **Case 3 cascades.** A malformed ms1 fails `ms1_decode[i]` but emits `ms1_entropy_match[i]` with `passed: true, decode_error: "skipped: ms1 decode failed"`. This is **vacuous-skip semantics**: the dependent check has no oracle to evaluate against, so it cannot fail; the diagnostic is the absent decode, not a phantom byte-mismatch.
- **Case 4 is the absent-secret signal.** If the bundle was created as full-mode (`expected.ms1[i]` was synthesized as a real BIP-39 entropy ms1 string) but the user forgot to supply that slot's `--ms1`, both checks fail. The decode-error text contains the slot index `{i}` (verbatim curly-brace substitution from `format!`) so a reader can spot the missing slot directly.

Single-sig (N=1) uses an analogous but simpler path in `emit_verify_checks` (`verify_bundle.rs::emit_verify_checks`), discriminating via `expected.ms1.first().map(|s| s.is_empty())` since there is only one slot.

`wif` slots are treated as watch-only for ms1 purposes per SPEC §5.7 line 145 — the ms1 check pair short-circuits per case 1 because the bundle synthesis writes `""` into `expected.ms1[i]` for wif slots (no card holds a WIF's secret: an ms1 holds only seed entropy, and an mk1 holds only public material, so the WIF must be backed up separately).

## Invariant 4 — mk1 cosigner-mapping diagnostic

\index{cosigner-mapping diagnostic}When a multisig verify-bundle invocation fails to attach a supplied `--mk1` group to a cosigner slot, the helper distinguishes three failure modes (`verify_bundle.rs::MappingFailure`):

```rust
enum MappingFailure {
    NotSupplied,
    DecodeFailed(String),
    XpubNotInPolicy,
}
```

Each surfaces as a distinct `mk1_decode[i]` `detail` and `decode_error` (`verify_bundle.rs::emit_multisig_checks`):

| `MappingFailure` | `mk1_decode[i]` `passed` | `detail` (cosigner `i`) | `decode_error` |
|---|---|---|---|
| `NotSupplied` | `false` | `cosigner[i] mk1 not supplied` | `skipped: mk1[{i}] not supplied` |
| `DecodeFailed(msg)` | `false` | `cosigner[i] mk1 decode failed` | `<mk_codec error message>`† |
| `XpubNotInPolicy` | `false` | `cosigner[i] supplied mk1 card xpub absent from descriptor policy` | `supplied mk1 card xpub absent from descriptor policy` |

\index{XpubNotInPolicy}Each diagnostic encodes a different incident type. `NotSupplied` is a recoverable user error (forgot to type a `--mk1` flag). `DecodeFailed` is a card-stamping or transcription error (BCH checksum doesn't validate, malformed envelope, etc.). `XpubNotInPolicy` is the **wrong-key attack indicator** — a supplied mk1 card decoded cleanly but its xpub is absent from the descriptor's `tlv.pubkeys` set. That is the signature of an attacker substituting an attacker-controlled mk1 card into the user's bundle, OR of the user supplying an mk1 card from a different wallet by mistake.

**Precedence: `XpubNotInPolicy > DecodeFailed > NotSupplied`** (`verify_bundle.rs::emit_multisig_checks`, enforced by the two-pass algorithm at `verify_bundle.rs::emit_multisig_checks`). The first pass attempts xpub-based mapping; surplus successfully-decoded cards with no matching slot promote a `NotSupplied` slot to `XpubNotInPolicy`. The second pass assigns `DecodeFailed` to remaining unfilled slots. The ordering matters because a single forensic message should describe the most-actionable failure: an `XpubNotInPolicy` finding tells the user "this card is from a different wallet" — strictly more diagnostic than "you forgot a card."

The four dependent checks (`mk1_xpub_match[i]` / `mk1_fingerprint_match[i]` / `mk1_path_match[i]` / `mk1_wallet_tie[i]`) cascade-skip with `passed: true, decode_error: "skipped: mk1[{i}] decode failed"` (`verify_bundle.rs::emit_multisig_checks`) — vacuous-skip because no oracle is available.

## Invariant 5 — BIP-388 distinct-key enforcement

\index{BIP-388 distinct-key}\index{distinct-key rule}BIP-388 §"Specification" requires that the key-information vector contain **distinct** entries — two `@N` slots resolving to the same `(xpub, derivation_path)` tuple is forbidden. The toolkit enforces this symmetrically across bundle creation (SPEC §4.11.b, exit code 2) and verify-bundle (SPEC §4.11.c, exit code 4).

\index{hardened apostrophe folding}\index{h-notation}The **normalization domain** (SPEC v0.5 §4.11.b) is **typed `DerivationPath` equality** via `bitcoin::bip32::DerivationPath`'s parse-then-compare. The typed form folds `h`-notation into `'`-notation, so `48h/0h/0h/2h` and `48'/0'/0'/2'` compare EQUAL and produce a collision. This is the **v0.4→v0.5 deliberate reversal**: v0.4 used raw-string equality, v0.5 reversed to typed equality because the SPEC reasoned that `h` and `'` are syntactic sugar for the same hardened-bit encoding and bundles distinguished only by that notation are de-facto identical.

The typed check is `check_key_vector_distinctness` at `parse_descriptor.rs::check_key_vector_distinctness`:

```rust
for i in 0..cs.len() {
    for j in (i + 1)..cs.len() {
        if crate::key_claims::same_key(&cs[i].xpub, &cs[j].xpub) && cs[i].path == cs[j].path {
            return Err(ToolkitError::Bip388Distinctness { i, j });
        }
    }
}
```

`cs[i].path: DerivationPath` compares via the typed `PartialEq` derived for `DerivationPath`, which is what folds `h` ↔ `'`. `key_claims::same_key` compares the chain code and the public key: one key is one key, whatever parent fingerprint its xpub states (`00000000` when it was not known).

### Both layers are typed: no bifurcation

\index{bifurcation (BIP-388 enforcement)}Template-mode bundle synthesis (where the user supplies `--scheme <name>` + per-slot subkeys) goes through `check_resolved_slots_distinctness` at `bundle.rs::check_resolved_slots_distinctness`, which compares **`same_key(&slots[i].xpub, &slots[j].xpub) && slots[i].path == slots[j].path`** — the **typed** `DerivationPath`, exactly like the descriptor-layer `check_key_vector_distinctness` (`parse_descriptor.rs::check_key_vector_distinctness`). `h`/`'`-notation folds in **both** layers, so `48h/0h/0h/2h` and `48'/0'/0'/2'` (with the same xpub) collide at synthesis **and** at verify-bundle. There is no raw-string-vs-typed asymmetry.

This convergence is the result of the v0.37.9 path unification (`SPEC_path_raw_bracketed_bare_unification.md` A2): the former `ResolvedSlot.path_raw` raw-string field was **deleted**, leaving the typed `path` (plus the `origin_path_bare()` / `bracketed_origin()` accessors) as the only path representation. The `bundle.rs::check_resolved_slots_distinctness` doc-comment was updated to the typed framing (v0.5 §4.11.b deliberate reversal) at the same time, and the `error.rs::ToolkitError::Bip388Distinctness` variant doc-comment was likewise resynced to the typed `(key, path)` `DerivationPath` framing. Both the runtime behavior at both layers and the source doc-comments are now typed; no raw-string lag remains.

### Error surfacing

Bundle creation collision (exit 2): byte-exact stderr `error: BIP-388 distinct-key violation: slot @{i} and slot @{j} resolve to identical (xpub, path)` (`error.rs::ToolkitError::message`).

Verify-bundle collision (exit 4): byte-exact stderr `error: bundle violates BIP-388 distinct-key rule; regenerate with distinct keys` (`error.rs::ToolkitError::message`). The verify-bundle path re-wraps the typed-check failure into `Bip388VerifyDistinctness` (`verify_bundle.rs::descriptor_mode_verify_run`) so the exit code and stderr text differ from the creation-time variant.

## Worked example — a colliding bundle

The simplest BIP-388 collision: a 2-of-2 multisig where both slots are the same wallet, supplied as two `@N.phrase=...` slots with identical phrases. Both resolve to the same `(xpub, path)` pair, the distinctness check fires, and synthesis aborts before any cards are emitted.

The full invocation, stderr, and exit code are captured at `transcripts/mnemonic-bundle-bip388-collision.cmd` / `.out`. Re-running via `tests/verify-examples.sh` produces the byte-exact one-line error and exit 2.

```{.text include="mnemonic-bundle-bip388-collision.out" lines="1-1"}
error: BIP-388 distinct-key violation: slot @0 and slot @1 resolve to identical (xpub, path)
```

The diagnostic identifies the two colliding slot indices (`@0` and `@1`); for an N>2 bundle, only the first colliding pair is reported (the pairwise scan returns at the first collision rather than enumerating all of them).

## Source pointers

- `mnemonic-toolkit/crates/mnemonic-toolkit/src/cmd/verify_bundle.rs::emit_multisig_checks` — `emit_multisig_checks` (4-case ms1, cosigner-mapping diagnostic, multiset md1_xpub_match).
- `mnemonic-toolkit/crates/mnemonic-toolkit/src/cmd/verify_bundle.rs::MappingFailure` — `MappingFailure` enum.
- `mnemonic-toolkit/crates/mnemonic-toolkit/src/cmd/verify_bundle.rs::emit_multisig_checks` — two-pass mapping algorithm enforcing precedence.
- `mnemonic-toolkit/crates/mnemonic-toolkit/src/cmd/verify_bundle.rs::emit_multisig_checks` — multiset `md1_xpub_match` (sort-then-compare).
- `mnemonic-toolkit/crates/mnemonic-toolkit/src/parse_descriptor.rs::check_key_vector_distinctness` — typed `check_key_vector_distinctness`.
- `mnemonic-toolkit/crates/mnemonic-toolkit/src/cmd/bundle.rs::check_resolved_slots_distinctness` — typed-`DerivationPath` `check_resolved_slots_distinctness`; doc-comment updated (v0.5 §4.11.b).
- `mnemonic-toolkit/crates/mnemonic-toolkit/src/cmd/bundle.rs::build_unified_card` — the engraved identifiers.
- `mnemonic-toolkit/crates/mnemonic-toolkit/src/wallet_tie.rs` — the verdicts on ties and their texts.
- `mnemonic-toolkit/crates/mnemonic-toolkit/src/error.rs::ToolkitError::Bip388Distinctness` — `Bip388Distinctness` / `Bip388VerifyDistinctness` variants (exit-code mapping at `error.rs::ToolkitError::exit_code`). The `Bip388Distinctness` variant doc-comment at `error.rs::ToolkitError::Bip388Distinctness` carries the typed `(key, path)` `DerivationPath`-equality framing (v0.5 §4.11.b), resynced in lockstep with the `bundle.rs` doc-comment.
- BIP-388 §"Specification" — wallet-policy template + distinct key-information vector requirement.
- Toolkit SPEC v0.5 §4.11.b — typed `DerivationPath` equality (the deliberate v0.4 → v0.5 reversal). §5.7 — multiset `md1_xpub_match` + four-case ms1 table + mk1 cosigner-mapping diagnostic. §6.6 row 13 — `Bip388Distinctness` exit-2 row.
