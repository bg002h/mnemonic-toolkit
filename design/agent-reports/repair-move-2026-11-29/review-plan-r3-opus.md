# R0 review r3: PLAN_repair_move.md (revision 3)

Reviewer: opus, 2026-11-28. This is a scoped re-review. It asks two things:
did I-A, I-B and M-a to M-f get fixed, and did any fold introduce a defect.
No repository was modified.

Evidence read:
- mt `772d7cb` (`validate.rs:1054-1130`, `argv_carrier`);
- ms-codec `hashlock.rs` at the tag `ms-codec-v0.10.1` and at mnemonic-secret
  `o57s2k`;
- toolkit `89b58a98`: `repair.rs:136-200` (`validate_flag_hrp`) and
  `error.rs:934-938` (the `HrpMismatch` text).

**Verdict: 0 Critical, 1 Important, 4 Minor.** The loop is not closed. The
Important finding is a one-line fold of a false claim. A re-check of that
fold alone is enough: it is mechanical, and sonnet can do it.

## The r2 findings

| r2 | verdict |
| --- | --- |
| I-A | **Fixed.** Dropping the elided-chunk refusal is the right call, and the reasons in §4.2 item 3 hold: no second classifier, and the toolkit's indel path is kept for `mdqq…` and `mdlqq…`. On positionals, `UnknownHrp` echoes nothing and adds a hint and the purge block. Item 8 refuses a `mt1`/`mtl`/`mti` prefix at any length in HRP routing; since no card begins `mt`, this is safe. **One residual echo path remains**, on typed flags (I-C below). |
| I-B | **Fixed.** `--mt1` is a `SetTrue` switch. `--mt1=<anything>` gives 8, and any positional with `--mt1` other than one bare `-` gives 8. Both are judged before the 64 rules, so clap has nothing to echo. §4.3 also closes `mt-argv-unquoted-groups` on the four HRP-routing verbs. Two precision gaps remain: m1 and m2. |
| M-a | **Fixed.** The four HRP-routing verbs are listed by grep, `xpub-search` included, and each changes with entries in the CHANGELOG and the manual. The GUI sends no positional (checked at `f901421`, re-checked per supported tag in G1). ms's predicate has its 48-character minimum. **`looks_like_ms1` exists and is `pub`** at `ms-codec-v0.10.1` (`hashlock.rs:343`, `MIN_MS1_LEN = 48` at `:305`, `pub mod hashlock` in `lib.rs:48`). T1 follows T0, and the "neither route" copy is pinned by a test, so the "toolkit may not have 0.10 yet" case is handled. A secret-memory point remains: m3. |
| M-b | **Fixed.** `RepairOutcome { code, write_error }`. The library adds 32 once and stops writing after the first failure. The caller prints the one line, last. The toolkit passes raw stdout, so `OutSink` sees no write. The `/dev/full` row asserts exactly one line. I found no double-count path: the toolkit's exit path adds a sink bit only for writes the sink saw. |
| M-c | **Fixed.** Only `stdout_closed_at_start` comes from a probe. `read_only` comes from `fcntl(F_GETFL)` before the first write. |
| M-d | **Fixed.** The rule is scoped to mt1 and ms1 shapes. The flag-keyed secrets keep today's behaviour, with a FOLLOWUP. Admitted mt1 without `--mt1` gives 64. |
| M-e | **Fixed.** I checked the contract at `772d7cb` against §2.2. It takes a raw token, `split_flag_value` only splits `--x=y`, and `squash` strips whitespace and `-`. `mtl`/`mti` are rewritten to `mt1`, the token is split at every `mt1`, and the thresholds are 37 symbols and not all hex. No `debug_assert` remains. |
| M-f | **Accepted as stated.** The ms strip set is whitespace, `-` and `,`, with ASCII lowercase, then a refusal of non-ASCII. This matches `looks_like_ms1`'s own filter. |

## Important

### I-C. §4.2 item 3's claim "`validate_flag_hrp` refuses it as today, with no echo" is false: a typed `--md1`/`--mk1` value with no `1` is echoed in full

**The code today.** `validate_flag_hrp` (`repair.rs:188-197`) builds
`HrpMismatch.got` as follows:

```rust
let got_hrp = lower.rfind('1').map(|i| lower[..i].to_string()).unwrap_or(lower);
```

An `ElidedMt1` token holds no `1`, by definition, since bech32 has no `1`. So
`got` is the **whole lowercased value**. `Display` (`error.rs:934-938`) then
prints `--md1 expects a value with HRP 'md', got '<the whole value>'`.

**The bearer path.** An elided mt1 chunk typed as `--md1 <chunk>` or `--mk1
<chunk>` without `--max-indel` is echoed in full. This happens on `repair`,
`inspect` and `verify-bundle`, the three verbs that run `validate_flag_hrp`.

Item 2 does not catch it, because `argv_carrier` returns `ElidedMt1`, not
`Mt1`. Item 3 lets the token through on purpose. Item 7's no-echo rule covers
`UnknownHrp` only.

This is the one bearer-echo path left on the HRP-routing verbs. The plan's own
text says it is closed.

**Fix.** On these verbs `HrpMismatch` prints `got` only when the value
contains a `1` and the part before it is at most 4 characters, for example
`got 'mk'`. Otherwise it gives only the position and length, the item 3 hint
and, when `argv_carrier` says `ElidedMt1`, the purge block. Add a §8 row:
`--md1 <elided public mt1 vector chunk>` and `--mk1 <…>` without `--max-indel`
give 2 and echo nothing, on all three verbs.

## Minor

- **m1. How the pre-clap layer finds "positionals" is unspecified.** §4.1's
  rule "`--mt1` with a positional other than `-`" is judged before clap, so it
  must know which tokens are flag values.
  - Without the arities, `mnemonic repair --mt1 --group-size 4 < f` or
    `--separator ' '` would be refused (8) as a stray positional.
  - Fix: take each flag's arity from `Cli::command()`'s metadata
    (`get_action`/`get_num_args`, read without parsing), and honour `--`.
  - Add `--group-size 4`, `--separator ' '` and `--in f` rows with `--mt1`.
- **m2. The refusal text when `--mt1` meets a public card.**
  `mnemonic repair --mt1 md1…` gives 8 (the positional rule), not 64. That
  is acceptable, but the refusal must not *assert* bearer. Use wording such
  as "a value was given on the command line with `--mt1`; `--mt1` reads only
  `--in FILE` or stdin". Print the purge block only when `argv_carrier` or
  item 8 classifies the token.
- **m3. Take ms's streaming `looks_like_ms1`, not 0.10.1's.**
  - At the tag `ms-codec-v0.10.1`, `looks_like_ms1` builds a lowercased
    `String` copy of the token and never wipes it.
  - mnemonic-secret `o57s2k` (still `version = "0.10.1"`) has the streaming,
    non-allocating version (`hashlock.rs:344-366`, *"a normalised copy would
    be freed without being wiped"*).
  - The toolkit runs the predicate on every argv token, ms1 secrets
    included. So L3 and T0 should take the version that carries the
    streaming form, a 0.10.2 cut after #49, and the "neither route" copy
    should be the streaming one.
- **m4. The new `--in FILE` read-failure text.** Item 2 refuses an `Mt1`
  value on `--in`, but an `ElidedMt1` value given as `--in <chunk>` would
  reach the toolkit's new `--in` reader. If that reader's "cannot read FILE"
  error prints the path, as mt's did before M11, the chunk is echoed. Under
  `--mt1` the read goes through mt's reader, whose text M11 fixed at A3;
  without `--mt1` it is the toolkit's own. Fix: the toolkit's `--in` error
  gives no path when `argv_carrier` classifies it. Add a §8 row.

## Did any fold introduce a defect elsewhere?

No, beyond I-C, which comes from the I-A fold's reliance on today's
`validate_flag_hrp`. These were all checked and found sound:
- the item 8 prefix rule (no card begins `mt`; `xpub-search`'s positional is
  an ms1 card);
- the strip-and-route scope;
- the stack order (T0, then T1, then H-ms);
- the M-b single owner.

The A-exec fallback inherits §4.2 unchanged, so I-C and m1 to m4 apply to it
as well.
