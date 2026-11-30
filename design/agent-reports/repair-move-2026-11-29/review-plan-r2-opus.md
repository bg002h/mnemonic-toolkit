# R0 review r2: PLAN_repair_move.md (revision 2)

Reviewer: opus, 2026-11-28. This is a scoped re-review. It asks two things:
did each fold fix its r1 finding, and did any fold introduce a new defect.
No repository was modified.

Settled for this round, and not re-audited:
- A2: mr1 is out of this cycle.
- A3: mt's classifier fix lands on #36, and this plan depends on it.
- 16 is settled.
- Every r1 fact the plan now cites.

**Verdict: not yet GREEN. 0 Critical, 2 Important, 6 Minor.** Both Important
findings are in §4.2/§4.1. Each has a small, local fix, and neither reopens
the architecture.

## Folds that fix their finding

| r1 | verdict |
| --- | --- |
| C1 | **Fixed.** mr1 is out (A2); nothing private is built or vendored; §11 keeps both routes in, and §10.1 drops the md-codec move. |
| C2 | **Fixed in design** (A3 and §4.2), apart from I-A and I-B below. Strip-and-route (item 6), `UnknownHrp` with no echo (item 7) and the both-binaries grid (§8.2) are right. |
| I1 | **Fixed** (§4.2 item 4, §5.2 ms-6, §8.3), stated as a behaviour change. Its scope is incomplete: see M-a. |
| I2, I3, I4, I6 (mr) | They fall away with A2, and §11 route 2 keeps them correctly. I6's mt half is right: the `mt repair` list line goes in T2, and mt has no manual-lint job that reads the toolkit's list. |
| I5 | **Fixed** (§2.1): the probe stays in mt's binary, its facts are passed in, no `link_section` static is allowed in the lib (checked by §8.6), and the closed-stdout rows are in §8.2. See M-b and M-c for two precision gaps. |
| I7 | **Fixed** (§7.1). The rule (the note goes just before any existing last-line contract, otherwise last) keeps mt's `bh1119_mt_output_writes` `lines().last()` assertions and 1f's "notice leads". Tests change through a stated helper. I found no new conflict. |
| M1-M14 | **Fixed** or falling away as §14 says. M3, M4, M5, M6, M8, M10, M11 and M14 each land where claimed. |
| Scope (in-process vs exec) | **The choice is sound.** The rebuttal of r1's "the next step needs `mt` anyway" is correct: decision 1f itself says that re-verifying a re-cut is circular, so a complete-set repair needs no `mt verify`. Option A's end state needs the verb removable, which exec cannot give. Recording A-exec as the fallback is right. No defect was introduced. |

## Important

### I-A. §4.2 item 3 (the elided-chunk rule) refuses damaged md1/mk1 strings as "possible elided mt1", with exit 8 and channel `--mt1 -`

Item 3 refuses, on `repair`, *"any token of 37 or more pure-bech32 characters
without an `md1`, `mk1` or `ms1` prefix"*. The bech32 data alphabet
(`qpzry9x8gf2tvdw0s3jn54khce6mua7l`) contains `m`, `d`, `k`, `s` and `l`, but
not `1`. So the rule catches two common transcription errors:

- **A dropped separator:** `md1qq…` typed as `mdqq…`.
- **A `1` read as `l`**, the classic confusion on engraved steel: `mdlqq…`.

Both now normalise to pure bech32 with no `md1` prefix, and both are refused
as bearer (8), with an mt1 channel.

Two problems follow:
1. **It breaks an existing feature.** The toolkit's indel search exists
   partly to recover prefix-region errors. `resolve_groups`
   (`repair.rs:269-295`, "Phase-5 indel amendment") relaxes the HRP gate so
   that `--mk1 mkqq…` reaches `repair_card`. Item 3 runs earlier, before
   clap, on flag values too, so `--md1 mdqq… --max-indel 1` can no longer
   reach it.
2. **It misdirects the operator.** A damaged descriptor card is told it is a
   bearer mt1 chunk, and is pointed at `--mt1 -`.

Item 3 is not needed for echo safety on `repair`:
- `repair`'s positional `STRING` takes any value, so clap does not echo.
- Item 7 makes `UnknownHrp` echo nothing.

What item 3 adds is the history warning, and a refusal is too blunt a tool
for that.

**Fix.** Drop the elided-chunk refusal on `repair`. An unprefixed token then
gets `UnknownHrp` (2, nothing echoed), plus one line: *"if this is an elided
`mt1` chunk, it is bearer: it is in your shell history; purge it (recipe) and
use `mnemonic repair --mt1 -`"*.

If a refusal is still wanted:
- exempt tokens that start with `md` or `mk` (a likely damaged public card,
  left to `UnknownHrp` and the indel path);
- refuse `ms…` as secret, with channel `--ms1 -`;
- refuse the rest as a possible mt1;
- never refuse a typed `--md1` or `--mk1` value under `--max-indel ≥ 1`.

Add §8 rows for `mdqq…`, `mdlqq…` and `--mk1 mkqq… --max-indel 1`.

### I-B. 4.1's "a literal `--mt1` value is 8" is not implemented by §4.2: a short literal reaches clap, and clap echoes it

4.1 says `--mt1` *"takes no literal value … A literal value is argv material
(§4.2) … a literal is 8"*. But §4.2 only refuses *shapes*: `mt1` plus 37 or
more characters (item 2), or 37 or more unprefixed characters (item 3).

The gap:
- The synopsis makes `--mt1 [-]` an optional-value flag. clap
  (`num_args(0..=1)`) takes the next token that is not a flag as its value.
- An elided **final** chunk of a set can be well under 37 characters, and so
  can a truncated paste. Such a token passes §4.2.
- clap then rejects it with `invalid value '<token>' for '--mt1 [<->]'`,
  printing bearer characters. This is the same echo class as r1 C2.

The same holds after I-A's fix, which removes item 3.

**Fix.** Add one rule to the pre-clap layer: the token after `--mt1`, and any
`--mt1=<value>`, is refused (8, unechoed, channel `--mt1 -`) unless it is
exactly `-`, whatever its shape.

Better still, make `--mt1` a plain boolean switch and keep `-` as the
existing positional stdin marker. clap then has no value to echo. Add the
short-literal row to §8.2's grid.

## Minor

- **M-a. Item 4's ms1 refusal reaches more verbs than §4 "Scope" states.**
  - The layer is global, and `verify-bundle` also takes HRP-routed
    positionals (`cmd/verify_bundle.rs:250` `extra_strings`). So
    `verify-bundle ms1…` changes too, not only `inspect`.
  - List every verb whose behaviour changes (grep the `extra_strings` and
    `classify_hrp_prefix` callers), with CHANGELOG and manual entries for
    each.
  - Confirm that no shipped GUI release sends a positional ms1 to these
    verbs. A newer toolkit would refuse an older GUI, and the GUI's version
    check only refuses binaries that are *older* than its pin.
  - Give item 4 a minimum length, the shortest valid ms1 string, so that a
    short token such as a label `ms1` or `ms1x` is not refused.
- **M-b. Who owns the stdout write failure is not said.**
  - `RepairIo` carries "the stdout and stderr writers". If the toolkit passes
    its `out_sink`, then the toolkit's sink and mt's per-call state both see
    a failed write. Two write-failure lines could print, or the 32/48 bit
    could be counted twice or dropped.
  - State one owner. One option: the lib reports the write error in its
    return value and prints the single `mnemonic: cannot write the output: …`
    line itself, last. Another: the toolkit's sink owns both the line and
    the bit.
  - Then test `/dev/full` for exactly one such line.
- **M-c. `read_only` is not a pre-main fact.** mt computes it with
  `fcntl(F_GETFL)` at the first stdout write. §2.1 calls both fields "pre-main
  probe" facts. Say that the caller computes `read_only` from fd 1 before any
  write (the toolkit's `out_sink.rs:30-31` does this already), and that only
  `stdout_closed_at_start` comes from the probe.
- **M-d. Item 6's scope is unstated.**
  - Does "admitted material never reaches clap" cover only mt1 and ms1
    shapes, or also the existing flag-keyed secrets (`--phrase`,
    `--passphrase`, …), which `Admitted` leaves in argv today? Say which. The
    second is a change to every verb.
  - Also say what admitted mt1 material without `--mt1` on the command line
    does. Recommended: it is 64, and is never routed as another kind.
- **M-e. Pin the A3 classifier's contract in P3.**
  - §4.2 item 2 names `mt_cli::argv::looks_like_bearer`, which does not
    exist yet.
  - mt's present recogniser `debug_assert`s an already-trimmed input
    (`validate.rs:994`), while the toolkit normalises first (item 1).
  - P3 should state the function's input contract (normalised by the caller,
    or by itself), its exact accepted set, and that the toolkit calls it on
    the same normalised candidate. Otherwise the two binaries can disagree.
- **M-f. Check ms's Unicode handling before closing mk-3.**
  - §5.2 mk-3 refuses non-ASCII in md1, mk1 and ms1 strings "before
    decoding, as `mk` does".
  - For ms1 this is a parity claim against `ms repair`, which I have not
    checked: ms-cli may transliterate or normalise some Unicode input.
  - Check it, and record the result as an ms row. Otherwise the harness will
    find the difference.

## Did any fold introduce a defect elsewhere?

Apart from I-A (new in item 3) and I-B (a gap between §4.1 and §4.2), no. The
re-sequenced stack is coherent:
- T0 before T1;
- T1 on master after its bases;
- L3 only on Brian's go;
- H-ms after T0 and T1;
- the `mt repair` list line in T2.

§12's A-exec fallback inherits §4.2 unchanged, so I-A and I-B apply to it
too.
