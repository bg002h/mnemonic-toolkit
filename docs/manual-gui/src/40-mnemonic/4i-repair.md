# `mnemonic repair` {#mnemonic-repair}

BCH error-correct a corrupted m-format card (`ms1` / `mk1` / `md1` /
`mt1`).
All three formats share the BIP-93 codex32 BCH code family — regular
`BCH(93,80,8)` for short data-parts and long `BCH(108,93,8)` for the
xpub-bearing first chunk of a typical `mk1`. Both codes correct up to
four substitution errors per chunk (singleton bound `t=4`). The GUI
exposes the toolkit's `repair` subcommand as a flat **Repair** form on
the `mnemonic` tab. At least one of `--ms1` / `--mk1` / `--md1` is
required; the three may be combined (one HRP per card).

Use cases: recover a corroded engraving (one or two letters unreadable),
salvage a hand-copied card with a single typo, or sanity-check a freshly
engraved card against its source bundle before committing to steel.

:::danger
The worked example repairs a deliberately-corrupted zero-entropy `ms1`
card. **Never engrave or fund** any wallet recovered from a
demonstration card. A corrected `ms1` is master key material; the
`--ms1` field is secret-bearing. The card is never drawn in
the Preview or the run-confirm modal — on Linux it goes over stdin
(`--ms1 -`), on macOS and Windows the field is disabled (see [Secret channels](#secret-channels)). `mk1` and `md1` carry no secret material.
:::

> **GUI form:** see [GUI Forms › mnemonic › repair](#gui-form-mnemonic-repair).
>
> **Output:** the output pane masks this verb's stdout, when an `--ms1` is given, until you tick **reveal** (see [Masked output](#secret-output-masking)); **Clear result** drops it.

**One verb for every format (CLI, from this toolkit release).** The
command-line `mnemonic repair` also repairs an `mt1` set (`--mt1`, read
from `--in FILE` or stdin) and gained `--in`, `--out`, `--elide-prefix`,
`--group-size`, `--separator` and `--allow-world-readable`, plus
positional strings routed by HRP. This form shows `--mt1` and those
six flags (sections below). It does not emit positional strings; instead
a **Cards (any kind)** intake takes pasted cards and sorts them into the
`--ms1`, `--mk1` and `--md1` fields (see
[Cards (any kind)](#gui-cards-intake)).
`md repair`, `mk repair` and `mt repair`
are hidden and deprecated in favour of `mnemonic repair`. On the command
line an `ms1` card or an `mt1` string given as a positional is accepted
and read as given on `repair`, `inspect`, `verify-bundle` and
`xpub-search`, with a warning on stderr that it is now in your shell
history (use stdin or `--in FILE` instead), and a string with no
recognized HRP is refused (exit 2) without being printed back; see the user manual's `mnemonic repair`
chapter.

**At-least-one input (not a conjunction).** The `(required)` markers on `--ms1` / `--mk1` / `--md1` in the GUI form linked above are conditional-sourced: the form marks all three required only until you fill *any one* of them. Supply at least one card to run; you need not provide all three.

## Outline {#mnemonic-repair-outline}

- [`--ms1`](#mnemonic-repair-ms1) — single `ms1` chunk to repair (`-` reads from stdin)
- [`--mk1`](#mnemonic-repair-mk1) — one or more `mk1` chunks (repeating; `-` reads from stdin)
- [`--md1`](#mnemonic-repair-md1) — one or more `md1` chunks (repeating; `-` reads from stdin)
- [`--json`](#mnemonic-repair-json) — emit a single JSON envelope instead of the text repair report
- [`--max-indel`](#mnemonic-repair-max-indel) — insert/delete recovery budget for length-mismatch chunks (0..=4; default 0)
- [`--max-subst`](#mnemonic-repair-max-subst) — substitution budget alongside the indels (0..=4; default 0)
- [`--mt1`](#mnemonic-repair-mt1) — repair an `mt1` set with `mt`'s own repair
- [`--in`](#mnemonic-repair-in) — read the strings from FILE
- [`--out`](#mnemonic-repair-out) — also write the repaired `ms1` (or `mt1` set) to FILE, created `0600`; overwrites
- [`--elide-prefix`](#mnemonic-repair-elide-prefix) — with `--mt1`: elide every chunk but chunk 1
- [`--group-size`](#mnemonic-repair-group-size) — with `--mt1`: group each printed `mt1` string (0..=65535; default 0)
- [`--separator`](#mnemonic-repair-separator) — with `--mt1`: the group separator (`space` only)
- [`--allow-world-readable`](#mnemonic-repair-allow-world-readable) — with `--mt1`: proceed even though stdout is a world-readable file

## `--ms1` {#mnemonic-repair-ms1}

Text field. A single `ms1` chunk to repair. Use `-` to read one chunk
from stdin. Combinable with `--mk1` / `--md1` (at least one card across
the three flags is required, per the toolkit's D35 rule). The GUI
renders the value editor as a `SecretLineEdit` that shows what you type; an `ms1`
card is secret-bearing — note the argv-leakage advisory fires for
`--ms1` even under `--max-indel` relaxation, where the corrupted value
no longer HRP-classifies.

## `--mk1` {#mnemonic-repair-mk1}

Text field, repeating. One or more `mk1` chunks to repair, rendered as a
repeating row with a **+ Add mk1** button — one chunk per row. Use `-`
on a single occurrence to read chunks from stdin (one per line).
Combinable with `--ms1` / `--md1`. `mk1` is public; the value editors
are not masked.

## `--md1` {#mnemonic-repair-md1}

Text field, repeating. One or more `md1` chunks to repair, rendered as a
repeating row with a **+ Add md1** button. Use `-` on a single
occurrence to read chunks from stdin (one per line). Combinable with
`--ms1` / `--mk1`. `md1` is public; the value editors are not masked.

For multi-chunk inputs the repair is atomic per card: if ANY chunk
fails (e.g. > 4 errors) the whole call fails with the offending
`chunk_index` named, rather than returning a half-fixed card that could
mislead you into committing it.

## `--json` {#mnemonic-repair-json}

Boolean flag. When set, emits a single JSON envelope on stdout
(`schema_version: "1"`) instead of the text-form repair report. After
`verdict` come three fields, each absent unless it applies:
`not_a_card` (`{"kind", "message"}`, exit `22`; kind `invalid_card` at exit `2` or `18` for an `mk1` card that fails validation), `incomplete: true`
(an incomplete `mk1` or `md1` chunk set) and `share` (`{"threshold",
"index"}`, a distributed `ms1` share of a K-of-N set). A failing call
prints nothing on stdout; an `mk1`
card that fails validation is not a failure of this kind: the envelope is
printed, with `not_a_card` kind `invalid_card`.

## `--max-indel` {#mnemonic-repair-max-indel}

Number widget (0..=4; default 0). The maximum insert/delete (indel)
distance to search when a chunk failed normal BCH repair because a
character was added (too long) or dropped (too short) during
transcription. `0` disables indel recovery. Applies to `ms1` / `mk1` /
`md1`. A unique indel recovery is reported as `REPAIR_APPLIED` (exit 16).

## `--max-subst` {#mnemonic-repair-max-subst}

Number widget (0..=4; default 0). Also tolerate up to E substitution
(wrong-but-in-place) errors alongside the indels. `0` is pure indel.
A recovery that consumed a substitution is printed as a **VERIFY-ME**
candidate (exit 20) rather than a confident correction — verify each
candidate against an independent source before trusting it.

## `--mt1` {#mnemonic-repair-mt1}

Boolean flag. Repair an `mt1` set (a transaction's strings) with `mt`'s
own repair: the same output, refusals and exit status as `mt repair`. A
plain switch: the set comes from the lines in `--in FILE`. This form has no positional input.
Alone in a call: no other kind, `--json`, `--max-indel` or
`--max-subst`.

## `--in` {#mnemonic-repair-in}

Path widget. Read the strings from FILE. Without `--mt1`: `md1`, `mk1`
and `ms1` strings, one per line, combinable with typed strings. With
`--mt1`: the `mt1` set.

## `--out` {#mnemonic-repair-out}

Path widget. Also write the repaired `ms1` (or, with `--mt1`, the
repaired `mt1` set) to FILE, created `0600`. **Overwrites** an existing
file. Only with `--ms1` or `--mt1`.

## `--elide-prefix` {#mnemonic-repair-elide-prefix}

Boolean flag. With `--mt1`: elide every chunk but chunk 1, by chunk
number (as `mt repair --elide-prefix`).

## `--group-size` {#mnemonic-repair-group-size}

Number widget (0..=65535; default 0). With `--mt1`: group each printed
`mt1` string in groups of N characters; `0` (the default) prints it
unbroken.

## `--separator` {#mnemonic-repair-separator}

Dropdown widget with one value, `space` (the default). With `--mt1`:
the group separator.

### Outline {#mnemonic-repair-separator-outline}

- [`space`](#mnemonic-repair-separator-space)

### `space` {#mnemonic-repair-separator-space}

Default. The only separator offered.

## `--allow-world-readable` {#mnemonic-repair-allow-world-readable}

Boolean flag. With `--mt1`: proceed even though stdout is a
world-readable file.

## Exit codes

The GUI surfaces the toolkit exit code in the output panel:

| Code | Meaning |
|---|---|
| `0` | all chunks already valid (input echoed unchanged); also a clean but incomplete `mk1` or `md1` chunk set (a lone chunk of a larger card), and a clean distributed `ms1` share (stderr names it as share `<i>` of a `<k>`-of-N set, to be recovered with `mnemonic ms-shares combine`) |
| `16` | at least one chunk corrected AND self-verified (`REPAIR_APPLIED`) — `mk1` (a full `chunk_set_id` group reassembles) / chunked `md1` (content-id check passes), incl. a unique full-checksum `--max-indel` recovery that re-validates by reassembly; also a corrected `mk1` or `md1` chunk set that is INCOMPLETE, such as a lone chunk of a larger card (the rest of the set verifies it when it is reassembled); stdout = repair report + corrected chunks |
| `20` | 16 + 4: ambiguous (multiple `--max-indel` candidates), **or a candidate required ≥1 substitution with no self-oracle** — **every `--ms1` substitution correction** (a distributed share included) and every non-chunked `--md1` single-string correction — verify each candidate before trusting it |
| `22` | 16 + 4 + 2: a correction was applied, but this program cannot read the result: an `ms1` whose payload does not decode or that is the secret share (index `s`) of a K-of-N set, an `md1` or single-string `mk1` that does not decode, or a corrected `mk1` chunk whose header does not parse. The corrected strings are printed, then `repair: corrected, but <reason>`. If the reason is `md1 version N is not one this release reads (it reads 1)`, the card is from an earlier release, not a bad card: **keep it**, with the corrected strings, and read it with the programs that made it (see [Older cards](#older-cards)); this release has not checked the correction |
| `2` | unrepairable (too many errors, HRP mismatch, reserved-length, or `--max-indel` exhausted), clean strings that are not a card (a clean `mk1` chunk whose header does not parse, a clean `ms1` secret share), `mk1` chunks that are not one card's set (an index given twice or outside the set, more chunks than the set declares, chunks that disagree on its size, or short groups under different `chunk_set_id`s that declare one size and together cover every index of it: a suspected miscorrection, or two cards mixed), **or** (`mk1` only, since toolkit v0.80.0) a COMPLETE corrected chunk set that fails cross-chunk reassembly (`SetReassemblyMismatch` — the correction aliased to a different, wrong card; the correction is NOT applied), **or** an `mk1` card that decodes but is invalid (for example a depth-0 key with a parent fingerprint; `18` when a correction was applied) |
| `32` | a file, stdin or stdout failed |
| `64` | a bad command line; nothing ran |

A clean `md1` card of an earlier release also ends with `2`, with
`md1 version N is not one this release reads (it reads 1)`. It is not
damaged: **keep it** (see [Older cards](#older-cards)).

Every group is decided before anything is printed: a call that mixes
`--ms1`, `--mk1` and `--md1`, or holds several groups, prints nothing
when any group fails with `2`.

These are the constellation codes (see the user manual's exit-code
appendix). Bit 16 in any code means a correction was applied: the
plate is damaged, so re-engrave it. Bit 4 means nothing checked the
correction a second time — always true for `--ms1` (a bearer secret
with no cross-chunk hash) and for a single non-chunked `--md1` string —
so verify it before trusting it. See [`ms repair`](#ms-repair). The deprecated `md repair` and
`mk repair` commands have no GUI forms. Their exit-code tables are in
the user manual’s md and mk CLI chapters.

**Version scoping.** A `mnemonic` released before the constellation
exit-code cutover (its root `--help` does not end with the exit-code
legend) uses the old codes: `5` for a verified correction, `4` for an
ambiguous or unverified one, `1` for an I/O failure. The output panel
reads such a binary's code with those meanings (see [Run and read the
output panel](#run-and-read-the-output-panel)).

## Worked example — repair a single-character `ms1` corruption

1. Switch to the **mnemonic** tab; pick **Repair** in the subcommand
   selector.
2. Paste a corrupted `ms1` chunk (position 17 `q` → `z`) into the
   `--ms1` field (it shows the chunk):

   ```text
   ms10entrsqqqqqqqqqqqzqqqqqqqqqqqqqqqqcj9sxraq34v7f
   ```

3. Leave `--max-indel` and `--max-subst` at `0` (a single substitution
   is within the base BCH correction budget).
4. On Linux the `Preview:` line resembles (the card goes over stdin; on
   macOS and Windows the field is disabled):

   ```text
   mnemonic repair --ms1 -
     --ms1 ← stdin via `-` (typed)
   ```

5. Click **Run**; redact-confirm in the modal.

The output panel renders the repair report on stdout — comment lines
describe the fix and the corrected chunk is on the last line — with exit
code `20` (16 + 4: a correction was applied and it is a `VERIFY-ME` Candidate; see Exit codes
above). A `repair: correction UNVERIFIED — a corrected
seed card cannot be self-verified; confirm the derived address/xpub
against a known-good copy before use; BIP-93 recommends confirming a
corrected codex32 string` advisory fires on stderr, alongside a
`warning: stdout carries private key material (can spend) …` advisory
because the corrected `ms1` is secret-bearing.

\index{mnemonic repair}
