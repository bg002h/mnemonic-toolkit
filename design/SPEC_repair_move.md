# SPEC: `repair` moves to `mnemonic repair`

Date: 2026-11-29. Status: **design.** Written as docs only (P3); since the T1
whole-diff review r1 (M12) the branch `claude/repair-move-t1`, which implements
it, carries it too; the T1 folds' changes to it are marked "(T1 review r1 …)"
with the fold commit on that branch. It is derived from `PLAN_repair_move.md` revision 4
(R0 rounds r1 to r4, closed at 0 Critical / 0 Important), copied with its
reviews to `design/agent-reports/repair-move-2026-11-29/`. Where this spec and
the plan disagree, the plan is the record of the reasoning and this spec is
the defect to fix. Exception: §0 A1/A2 and §9 follow Brian's 2026-11-29
ruling that mr1 is in scope; the plan's A2, §11 and the C1/I2/M7 rows are
superseded by them. Exception: §1.2, §2.1, §3.2, §3.3 and §4.2 (mt-3, mt-7,
mt-9, mt-10) follow Brian's 2026-11-29 rulings on the argv guard (a bearer
string on argv is accepted with a warning, not refused) and on mt-9; the
plan's refusals of such a string are superseded by them. Exception: the
same sections follow Brian's 2026-11-29 Batch 5b rulings (an mt1 string on
`mnemonic repair` is routed by its HRP without `--mt1`; several positionals
and `--in` lines under `--mt1` form one mt1 set; a secret `ms1` share on argv
is accepted with a warning, not refused).

Brian, 2026-11-28: *"work on mnemonic repair and then move and update docs"*.

Companions:
- mnemonic-engrave `design/FOLLOWUPS.md` `repair-move-mnemonic`, and the
  design text there: the uniformity spec's §5b, §5c, §6f and §9a, the
  exit-code spec's decision 6, ruling 3 and R11, and `SPEC_mt_v0_1.md`
  decision 1f and §8.2i;
- mnemonic-transaction: mt-cli's library (`mt_cli`), phase L1 below.

## 0. What is settled and what is pending

**Decided (Brian, 2026-11-29).** A1, A2, Q1, Q3 and Q4 are decisions, not
working assumptions (the plan called them assumptions before the ruling). A
different answer would be a new ruling by Brian and changes the sections
named.

| item | decision | changes |
| --- | --- | --- |
| A1 | **option A**: `mnemonic repair` takes `mt1` beside `md1`, `mk1` and `ms1`, and (A2) `mr1`; `repair` in `md`, `mk`, `ms` and `mt` becomes hidden, prints a note, and is removed later. Sections §3 to §8 below are still written for four formats (mr1 is not yet designed into them; the mr1 design is decided in a spec revision before the mr1 build, §9) | §3, §6, §7 |
| A2 | **mr1 is in scope** (Brian, 2026-11-29): `mnemonic repair` handles all five formats. mr-codec is published in the new public repository `bg002h/mnemonic-refugium-alpha`, so a public toolkit can depend on it. The private `mnemonic-refugium` stays the work repository. This replaces the earlier assumption that mr1 is out of this cycle | §9 |
| Q1 | pointer texts in other verbs switch to `mnemonic repair` at removal, not at hiding | §6.3 |
| Q3 | each per-format verb is removed in its tool's first minor release after its hide release | §6.4 |
| Q4 | in-process (`mt_cli` library) rather than running the installed `mt` | §1 |

(The plan numbers pointer texts Q1 and removal Q4; this spec's Q3 is the
plan's removal question.)

**Still pending Brian.**

| item | assumption | changes |
| --- | --- | --- |
| Q2 | ms-codec 0.10.2 reaches the toolkit by a crates.io publish (L3, its own PR, on Brian's explicit go), else by a git tag | §5 |
| mt-8 `space` | recommended text, not ruled: mt-8's `space` keyword (the toolkit also takes the keyword `space` for `--separator`; anything else that is not whitespace without a newline is 64) | §4.2 |

**Settled.**
- `mt repair` exits **16** for a corrected complete set (plan A4).
- **Argv guard (Brian, 2026-11-29): accept and warn.** A bearer string on
  argv (a signed raw transaction, a finalized PSBT, an mt1 string, an mt1
  prefix of any length on the four HRP-routing verbs) is accepted with a
  warning that never echoes the value, and the verb gives its normal output
  and exit code (§3.2 item 2). `mt` itself still refuses such a string today.
  This spec states what the toolkit does; `mt`'s guard and the toolkit's
  existing guard on its current verbs change in lockstep as separate small
  fixes (FOLLOWUPs, after W3).
- **Decided (Brian, 2026-11-29, Batch 5b): an mt1 string on `mnemonic repair`
  is routed by its HRP.** Without `--mt1`, a positional, `-` line or `--in`
  line that classifies as mt1 is routed as if `--mt1` were given and
  repaired; a positional gets the bearer warning and the purge block, a `-`
  or `--in` line gets neither (it is not in argv or shell history; Decided
  (coordinator, 2026-11-30: lines are not in shell history)); `--mt1` stays
  accepted and is now optional for an mt1 input (§3.2 items 2 and 8, §2.1).
- **Decided (Brian, 2026-11-29, Batch 5b): one mt1 set.** With `--mt1` (or
  HRP-routed mt1), several positionals and/or `--in FILE` lines form ONE mt1
  set (exception: explicit `--mt1` with both a bare `-` and `--in FILE` refuses two inputs, exit 64): positionals first in argument order, then file lines in file order, except a string that reads as md1, mk1 or ms1, which is refused with a two-run remedy (architect 2026-11-29, C-class fix),
  as `--in` does with md1, mk1 and ms1 (§2.1).
- **Decided (Brian, 2026-11-29, Batch 5b): a secret `ms1` share on argv is
  accepted with a warning too** (it was refused, 8): used as given, the
  verb's normal output and exit code, a stderr warning that never echoes it,
  then the purge block (§3.2 item 4). `ms`'s own argv guard changes in
  lockstep as a separate small fix (FOLLOWUP, after W3). Refusals that are
  not about argv stay (for example ms-1: an indel candidate that needed a
  substitution is not written to `--out`).
- mt's argv classifier fix is on mnemonic-transaction #36 (`772d7cb`, RED
  rows `1f5fcb3`). FOLLOWUP `mt-argv-grouped-elided-leak` is closed there;
  `mt-argv-unquoted-groups` is open (§3.3).

## 1. How `mnemonic repair` reaches mt1

**In process** (decision, Brian 2026-11-29: the `mt_cli` library, not the
installed `mt`). mt-cli gains a library target, `mt_cli`, and the toolkit calls
`mt_cli::repair::run`, the code `mt repair` runs. `mnemonic` alone then
repairs the four formats covered by §§3–8 (`md1`, `mk1`, `ms1`, `mt1`) offline.
The `mr1` extension is separate (§9). `mt repair` can be removed later.
mt's output guards stay code that mt owns.

**Fallback (A-exec), used only if L1 fails its review.** `mnemonic repair
--mt1` runs the installed `mt`'s hidden `repair` with inherited stdio, after
the toolkit's argv guard (§3.2). A missing or failing named helper is 32,
and a `--version` floor refuses an older `mt`. `mt repair` is then never
removed.

### 1.1 The library contract (L1)

```rust
pub fn mt_cli::repair::run(req: RepairRequest, io: &mut RepairIo<'_>) -> RepairOutcome
```

(As built at mt `92cd2d1`, folded at `3d50637` after the L1 whole-diff review
r1, M1-M3 and M7.)

- **`RepairRequest`** (`#[non_exhaustive]`, built with
  `RepairRequest::new(self_name)` and field assignment) holds `mt repair`'s
  parsed flags (`input` for `--in`, `stdin_dash` for the `-` positional,
  `out`, `elide_prefix`, `group_size`, `separator`, `allow_world_readable`),
  the `material` argv admitted (already stripped from argv), and
  `self_name`: `"mt repair"` (`mt_cli::repair::MT_REPAIR`) or `"mnemonic
  repair"`. **It is taken by value** and its material is moved, never
  copied; it is not `Clone`, and its `Debug` prints `material: <N bytes>`,
  never the strings. mt uses no `zeroize`, so the material is freed, not
  scrubbed; the toolkit wraps nothing it hands over.
- **`RepairIo::new(stdin, stdout, stderr, StdoutFacts { .. })`** holds the
  stdin reader and the stdout and stderr writers. The stdout writer is the
  raw process stdout; the toolkit does **not** pass its `OutSink`. The three
  facts the caller measures before anything is written are a **required**
  `StdoutFacts` (all fields public, no `Default`), so a caller cannot omit
  them and fail open:
  - `is_terminal`: whether stdout is a terminal;
  - `closed_at_start`, from the caller's own pre-main probe (mt's
    `.init_array` probe; the toolkit's `main.rs` probe). This is the only
    probe fact;
  - `read_only`, from `fcntl(1, F_GETFL)` (the toolkit's `fd1_read_only()`).
- **`RepairOutcome`** is `{ code: u8, write_error: Option<io::Error> }`.
  `code` is the full exit status, with 32 already added once. `write_error`
  is the first failed stdout or `--out` write; after it the library writes
  nothing more to stdout.
- **The self-name** leads the notice and heads each refusal (the program is
  the part before ` repair`), set before the text is wrapped. Every other
  line, `mt repair` inside a refusal's explanation included, is as `mt`
  prints it (SPEC_mt 1f).
- **The caller prints the one write-failure line,** last on stderr: `mt:
  cannot write the output: …` in `mt`, `mnemonic: cannot write the output: …`
  in the toolkit. The library prints none.
- The `link_section` probe stays in mt's binary. The library holds none.
- Exit bits and the write-error state are per call: two calls in one process
  share nothing.
- `mt repair`'s behaviour does not change.
- **`mt_cli::mt_main` is not for callers.** It is `#[doc(hidden)]` and is
  `mt`'s whole `main`: it reads the process's argv, keeps mt's process-wide
  exit state and takes the probe fact from mt's binary, not the caller's.
  The toolkit calls `repair::run` only.

### 1.2 The exported classifier

`mt_cli::argv` re-exports `argv_carrier(a: &str) -> Option<Carrier>`,
`Carrier { Transaction, Mt1, ElidedMt1 }` (`#[non_exhaustive]`; the toolkit
treats an unknown variant as bearer), `split_flag_value(a: &str) ->
(Option<&str>, &str)`, `admitted_form(carrier, value) -> String` (item 6
uses these two) and `dense_value(v: &str) -> bool` (§2.1's `--in` rule and
§3.2 item 9).

- Its input is the **raw** argv token; the toolkit puts no normalisation in
  front of it. As widened by the L1 review r1 C1 (SPEC_mt §8.2f, engrave
  `88e826f`): it splits `--flag=value` and `name=value`; removes every
  Unicode whitespace character, format character (zero-width space and
  joiners, BOM, soft hyphen, direction marks) and dash (`-`, U+2010-U+2015,
  U+2212); trims a leading or trailing run of quotes, backticks, brackets and
  `.,;:`; and classifies: a PSBT stem, or 100+ hex of either parity, is
  `Transaction`; `mt1` (or a leading `mtl`/`mti`) followed by 37+ symbols,
  each piece between prefixes (its edges trimmed) bech32 or the reader's
  confusables `1`, `b`, `i`, `o` with at most 4 to a piece, is `Mt1`; a run
  of 37+ bech32 symbols with no `mt1`, not all hex, and laid out unbroken or
  in groups of one length, is `ElidedMt1`. An `Mt1` string with no elided
  head must also be laid out as one (r2 I-2: a new string at each `mt1`
  group, each string's groups even), so `mt1-…`/`mtl-…` file names and
  labels are not refused; an unbroken name of `mt1` and 37+ letters and
  digits with at most 4 confusables still is (SPEC_mt §8.2f).
- Every card string carries a `1`, so an intact md1, mk1 or ms1 is never
  `ElidedMt1`. A damaged one can be: `mdqq…` (the separator dropped) and
  `mdlqq…` (the `1` read as `l`).
- The toolkit acts on all three kinds (T1 review r1 I2; report not persisted; folded in claude/repair-move-t1 3d27d789). `Mt1` and
  `Transaction` are bearer on every verb: the toolkit accepts the value and
  warns (§3.2 item 2; Brian, 2026-11-29: accept + warn); `repair` reads an
  mt1 string, the other verbs answer it as they answer any value they cannot
  use. A signed
  raw transaction or a finalized PSBT is as bearer as its mt1 form. `mt`
  still refuses both today; the toolkit follows the 2026-11-29 ruling and
  `mt` changes in lockstep as a separate fix. `ElidedMt1` is handled by
  §3.2 item 3.
- **The classifier is not what keeps a bearer string off stderr.** What it
  does not name (a string grouped with `.`, `/`, `_` or `:`, more than 4
  confusables in a piece, an elided chunk with a confusable or ragged
  groups) reaches the parser. mt answers that by never letting clap print an
  argument value (§8.2f); the toolkit does the same, §3.2 item 3.
- **Pin test.** T1 tracks mt's widened classifier with a row over mt's own
  table of C1 spellings (`crates/mt-cli/tests/common/mod.rs`,
  `argv_spellings`, at the pinned rev; the toolkit's test includes the
  vendored copy, `vendor/mt-cli/tests/common/mod.rs`, by `#[path]`, so the
  table moves with the pin): every `classified` row (mt1 and transaction
  spellings alike) gets the §3.2 item 2 warning on stderr, before any other
  output (its last sentence "It was taken as mt1 input." on `repair` for an mt1 spelling that §3.2 item 8 routes, else the "It was not taken as ..." ending of its kind),
  and then the verb's normal answer and exit code (never 8 for this
  reason; the warning is the difference from an unclassified row). Every
  other row is answered without its value and without the warning (the
  toolkit's redacted clap error, 64, or on the four HRP-routing verbs
  `UnknownHrp`'s 2, §3.2 items 3, 7 and 8, or 2 where the verb takes the
  positional as its input value, `decode-address`). No 16-symbol window
  reaches stderr either way. The table's controls get no warning on a verb
  that routes nothing by HRP; on the four that do, §3.2 item 8 warns on one
  that begins `mt1` at any length (mt-3); elsewhere the classifier's own
  thresholds decide.

## 2. The surface

```
mnemonic repair [STRING|-]... [--ms1 [MS1|-|@env:VAR]] [--mk1 <MK1|->]...
                [--md1 <MD1|->]... [--mt1] [--in FILE] [--json]
                [--max-indel N] [--max-subst E]
                [--out FILE] [--elide-prefix] [--group-size N] [--separator S]
                [--allow-world-readable]
        (globals: --allow-argv-secret, --no-auto-repair)
```

- **`--mt1` is a plain switch** (no value), and optional for an mt1 string
  that carries its `mt1` prefix: without it such a positional, `-` line or
  `--in` line is routed by its HRP as if `--mt1` were given (§3.2 item 2;
  only a positional is warned about, a line is not in shell history).
  It is still needed for an elided chunk (no `mt1` prefix, §3.2 item 3). The purge block's mt1 channel line names `--mt1` (§3.2 item 5). The
  set is read from the positionals and `--in FILE` lines, else from stdin;
  the bare `-` positional is allowed with it (§2.1).
- `--in`, the bare `-`, `--out` and `--mt1` are on `repair` only (new fields
  on `RepairArgs`; `CardArgs` is unchanged for `inspect` and
  `verify-bundle`).
- The argv value-shape layer (§3.2) runs before clap on every verb. Four
  verbs route positionals by HRP and change: `repair`, `inspect`,
  `verify-bundle` and `xpub-search`. Each gets a CHANGELOG entry and entries
  in `41-mnemonic.md` and the GUI manual (a positional ms1 gets the §3.2 item 4
  warning and is used as given, never 8; an mt1 one gets the item 2 warning,
  and on `repair` is repaired, on the other three `UnknownHrp`'s 2;
  `UnknownHrp` no longer echoes).
- No shipped GUI sends a positional to these verbs (gui `master` `f901421`:
  only `decode-address` and `word-card` declare positionals). G1 confirms it
  at every supported GUI release tag.

### 2.1 Input rules, judged in this order

| rule | decision | exit |
| --- | --- | --- |
| argv value shapes (§3.2), secret | a secret `ms1` shape anywhere in argv is **accepted** (Brian, 2026-11-29, Batch 5b; was refused 8): used as given where the verb reads an ms1 value, the verb's normal output and exit code; stderr gets the §3.2 item 4 warning, then the purge block, echoing nothing. "Anywhere" is every token after argv[0] (§3.2, "Which tokens") | the verb's own |
| argv value shapes (§3.2), bearer | a bearer `mt1` or transaction shape anywhere in argv is **accepted** (Brian, 2026-11-29): the verb's normal output and exit code; stderr gets the §3.2 item 2 warning first, then the purge block, echoing nothing. On `repair` an mt1 string is read and repaired (the next rows); otherwise the warning's "not taken" ending names what reads it | the verb's own |
| an mt1 string without `--mt1`, on `repair` (Brian, 2026-11-29, Batch 5b) | a positional, `-` line or `--in` line that classifies as mt1 (§3.2 item 8) is routed by its HRP as if `--mt1` were given: the call is an mt1 call (its one set is every positional and input line that does not read as another kind, the next row), repaired. A positional gets the item 2 warning ("It was taken as mt1 input.") and the purge block; a `-` or `--in` line gets neither warning nor purge block (it is not in argv or shell history) and is repaired silently (**Decided (coordinator, 2026-11-30: lines are not in shell history).**). Another kind in that call is refused (the row after next). `--mt1` stays accepted and is optional for it. Every row below that says `--mt1` applies to such a call, with one limit: a row judged before any read treats the call as `--mt1` only when the mt1 string is a positional (known before any read); for a `-` or `--in` line it is judged as without `--mt1`, so `--elide-prefix`, `--group-size`, `--separator`, `--allow-world-readable` and `--out` need `--mt1` typed with those lines (their 64 texts say so). In a call routed by a `-` or `--in` line without an explicit `--mt1`, after the library's refusal (8) the toolkit adds exactly: *"--out and --allow-world-readable need --mt1 when the mt1 set comes from - or --in: add --mt1 to the command."* | the reader's own |
| `--mt1=<value>` | read as `--mt1` followed by `<value>` as a positional (next row), whatever the value (`-` included); `--mt1` is a switch with no value of its own | as the next row |
| `--mt1` (or an HRP-routed mt1 call) with positionals and/or `--in FILE` (Brian, 2026-11-29, Batch 5b) | With explicit `--mt1`, combining a bare `-` with `--in FILE` is refused as two inputs by mt (64). Otherwise they form **one** mt1 set: the positionals first, in argument order (a bare `-` is a positional and puts its stdin lines at its place), then the `--in` lines in file order, whatever a positional's shape or length, except a positional or line that reads as md1, mk1 or ms1 (the next row); nothing is refused for being a value on argv, and there is no reader limit across them. The §3.2 item 2 warning is added when `argv_carrier` classifies the token (any of its three kinds), or §3.2 item 8 does; a token that is neither gets none, and a string that fails to parse keeps the reader's parse error plus the §3.3 remedy line. `mnemonic repair --mt1 A B C` is one set of three lines; `--mt1 A --in F` is A, then F's lines. `-` given twice is still 64 (the bare-`-` row below) | the reader's own |
| another kind in an mt1 call (mt-4) | in a call that holds an mt1 input (`--mt1` typed, or a positional or line item 8 routes), nothing is repaired when it also holds another kind, echoing nothing: a typed `--md1`, `--mk1`, `--ms1`, `--json`, `--max-indel` or `--max-subst`, or a positional `classify_hrp_prefix` reads as md1, mk1 or ms1 (known before any read: 64), or, without `--mt1` typed, a `-` or `--in` line the toolkit routes as md1, mk1 or ms1 (2, after the read; with `--mt1` typed, lines go to mt's reader as given). With `--mt1` typed, a typed flag keeps the next-but-one row's text. Otherwise exactly *"repair: an mt1 set is repaired alone, and {B} is {kind} input ({A}); nothing was repaired. Run `mnemonic repair` once for the mt1 strings and once for the others."* for an input, or *"repair: `{flag}` does not apply to an mt1 set, which is repaired alone ({A}); nothing was repaired. Drop `{flag}`."* for `--json`, `--max-indel`, `--max-subst`. {B}: "argument M (L characters)", "line K of {source} (L characters)" ({source} as route_lines names it) or "`--md1`"/"`--mk1`"/"`--ms1`"; {kind}: md1, mk1, ms1; {A}: "argument N is an mt1 string", "line K of {source} is an mt1 string" or "--mt1 was given" | 64; 2 for a line |
| `--mt1` with any other kind (`--md1`, `--mk1`, `--ms1`, `--json`, `--max-indel`, `--max-subst`) | mt1 is alone in a call | 64 |
| where `--mt1` reads | the positionals and `--in FILE` lines as the row above says; stdin only when there is no positional and no `--in` (or a `-` positional is given); with mt's reader; admitted material becomes the set | as mt |
| `--elide-prefix`, `--group-size`, `--separator`, `--allow-world-readable` without `--mt1` | they describe mt's output only | 64 |
| a `--separator` that is not whitespace, or holds a newline | mt's guard, before any read | 64 |
| `--out` without `--ms1` or `--mt1` | `--out` writes only repaired secret or bearer strings | 64 |
| `--out` is stdout or the input file, without `--mt1` | before any read | 8 |
| `--ms1` with `--out` naming the regular file read on stdin (Unix, including hard links) | refused before reading: *"repair: --out names the file read on stdin. Choose a separate output file."* | 8 |
| `--out` names stdout or the `--in` file, under `--mt1` (mt-9; Brian, 2026-11-29) | refused before any read, with no override, saying exactly: *"`--out` (argument N) names the same file as `--in` (or stdout); nothing was read or written. Name a different file for `--out`."* (N is the `--out` value's own argument number) | 8 |
| stdout is a world-readable file under `--mt1`, without `--allow-world-readable` | before any read | 8 |
| the `--ms1` value | `-`, `@env:VAR` (new), or omitted to read from `--in`; a literal is argv material: accepted with the §3.2 item 4 warning, used as given (Brian, 2026-11-29, Batch 5b) | the verb's own |
| `--in FILE` (new) | `--in -` is stdin (SPEC_constellation_cli_uniformity §6j J1): a `-` positional placed after the last positional, so `--in - -` is `-` given twice (exit 64); with `--ms1` and no value it holds that one ms1; with `--mt1` the set is read from stdin. Without `--mt1`: md1, mk1 and ms1 lines routed by HRP, combinable with typed strings. A line that begins `mt1` (§3.2 item 8) makes the call an mt1 call as if `--mt1` were given (the HRP-routing row above), with no warning and no purge block for the line (not in shell history; **Decided (coordinator, 2026-11-30: lines are not in shell history).**); a line that cannot be routed is refused by line number and length, never by its text. One leading UTF-8 byte order mark on stdin or on the `--in` file is dropped before the lines are split (§6j J4); a second one, or one at the start of a later line, is part of that line. Under `--mt1` with no positional, mt's reader reads stdin and the file, and drops no mark. A path that cannot be read is never printed (SPEC_constellation_cli_uniformity §6j J9): *"repair: cannot read the --in file: <os error>"* (32) or *"repair: the --in file is not UTF-8 text"* (2) when `mt_cli::argv::dense_value` is false for it (fewer than 37 letters and digits once everything else is removed; L1 review r2 I-1: `argv_carrier` returning `None` is not enough, since a `.`-grouped string is unclassified); otherwise *"the `--in` value (argument N, L characters) could not be opened"*, the §3.2 item 3 hint and the purge block. When that value was already warned (§3.2 items 2 and 4), the line prints alone: the warning's channel lines and purge block have run | 2; 32 for an unreadable file |
| a bare `-` positional (new) | stdin lines, routed the same way (an mt1 line: no warning, no purge block, as the `--in` row); one stdin reader per call, counted only among stdin readers (`-` given twice, or `-` with a stdin `--ms1 -`), never against positionals or `--in` | 64 for two readers; printed: *"repair: `-` was given twice; stdin can be read once. Give `-` once."* |

**Finding positionals before clap.** The scan walks argv once against
`Cli::command()`'s metadata (subcommand by name, each `Arg`'s long and short
names, `get_action()`, `get_num_args()`), read only. A value-taking action
consumes its value (the next token, or the `=` part); `num_args(1..)` consumes
up to the next token that names a known flag; `SetTrue`, `Count` and `--mt1`
consume nothing. A bare `-` is a positional. `--` is honoured. A test asserts
the scan agrees with clap's `get_many` on every row of §7 items 2 and 2a.

## 3. Bearer and secret intake

### 3.1 The rule

The toolkit is at least as strict as fixed `mt`, apart from one stated
difference (item 3).

### 3.2 The value-shape layer (in `argv_guard`, before clap, every token after argv[0])

**Which tokens** (T1 review r1 I1; report not persisted; folded in claude/repair-move-t1 3d27d789). Every token after argv[0] is judged:
positionals, flag values, `--flag=value` tokens, and dash-led tokens that
name no flag (`argv_carrier` removes dashes, so `-mt1…` and `--mt1…` are
judged as the string they hold). The one exception is a value the
flag-keyed guard (`argv_guard`'s table: `--phrase`, `--from <node>=`,
`--slot @N.<subkey>=` and the rest) judged **secret**: refused there, or
admitted there under the override, it keeps that verdict. An ms1 share is not that exception (Brian, 2026-11-29, Batch 5b): a table value holding one (`--ms1 <ms1>`, `--from ms1=<ms1>`, `--slot @N.ms1=<ms1>`, `--share <ms1>`) is judged by item 4 here, with or without the override. A table value
that guard judged **public** (`--from xpub=…`, `--slot @N.xpub=…` or
`@N.fingerprint=…`, `--share xpub=…`) is judged here like any other token,
on the whole token and on each `=`-split part.

1. **No toolkit normalisation in front of mt's classifier.** Each test
   normalises for itself, on the same raw token (and on the value of a
   `--flag=value` token).
2. **`Mt1` and `Transaction` are bearer on every verb: accepted with a
   warning** (decided, Brian, 2026-11-29: accept + warn). The verb gives its
   normal output and exit code, never 8 for this reason. On stderr, before
   any other output, one warning per flagged argument in argument order (N
   is the argument's position, L its length in characters; the value is never
   echoed):
   *"warning: argument N (L characters) looks like a bearer string (a signed transaction, a PSBT or an mt1 string); it is now in your shell history. It was taken as mt1 input."*
   when the token is handed to the mt1 reader (on repair: a positional or `--mt1=<value>` under `--mt1`, or one item 8 routes; a positional only: a line read from `-` or `--in` is never warned about and gets no purge block, since it is not in argv or shell history, **Decided (coordinator, 2026-11-30: lines are not in shell history).**) In every other case the last sentence is
   instead, by the token's kind, exactly *"It was not taken as mt1 input; the channel below names what reads it."* (Mt1, or item 8) or *"It was not taken as a
   transaction or PSBT; the channel below names what reads it."* (Transaction, or a Carrier variant this build does not know). The ending is chosen once the call has
   passed clap's parse and §2.1's rows judged before any read; the warnings still print before any other output, a clap error (item 3) or pre-read refusal prints after
   them, and then every ending is the "not taken" one. Then, once per call after the last warning, the channel lines and the purge block (item 5), and then the remedy
   line (§3.3) once if it applies. Per verb:
   - **`mnemonic repair`** reads an mt1 string. **HRP routing** (Brian,
     2026-11-29, Batch 5b): without `--mt1`, a positional, a `-` line or an
     `--in` line that classifies as mt1 (item 8) is routed by its HRP as if
     `--mt1` were given and repaired: for a positional the warning ends "It was taken as mt1 input.", the channel lines and purge block follow; a `-` or `--in` line gets no warning and no purge block; the exit code is the repair's.
     `--mt1` stays accepted and is now optional for an mt1 input (§2.1).
     With `--mt1`, a positional value is taken as mt1 input whatever its
     shape, and several positionals and `--in` lines form one set (§2.1).
   - **`inspect`, `verify-bundle`, `xpub-search`** route by HRP but do not
     read an mt1 string: the "not taken" ending, then `UnknownHrp`'s 2 (item
     7), echoing nothing.
   - **Every other verb:** the token goes on as usual and the verb answers it
     as it answers any value it cannot use: the redacted clap error (64, item
     3), or 2 where the verb takes the positional as its input value
     (`decode-address`); the "not taken" ending unless the verb reads the
     value.
   An `mt1` prefix of any length gets the warning on the four HRP-routing
   verbs (item 8); elsewhere the classifier's existing thresholds decide
   (`argv_carrier`, §1.2), so a short `mt1abc` gets none there. A false
   positive costs only a warning. `mt` still refuses today; the toolkit
   follows this ruling and `mt` changes in lockstep as a separate fix.
   A `Transaction` is mt's class (T1 re-review r3 R3-I1; report not persisted; folded in claude/repair-move-t1 1da04d2f, which reverts the
   r2 m4 narrowing, T1 re-review r2 m4; report not persisted; folded in claude/repair-move-t1 9d803aa4): any 100+ hex digits of either parity, with `0x`
   stripped, whatever they decode as, and the base64 and hex PSBT shapes.
   The toolkit also strips `0X`, which mt does not (a stated difference:
   the toolkit warns on more). One flag is exempt from the hex rule, by name,
   because its legitimate input may be 100+ hex digits:
   `verify-message --message` (spaced or `--message=`). A PSBT shape there
   still gets the warning, and that verb's errors never print the message. No
   other value flag takes 100+ hex legitimately (`nostr --pubkey` and
   `build-descriptor --hash` take at most 66 and 64; a secret hex value is
   `argv_guard`'s, §3.2 "Which tokens"). A `Carrier`
   variant this build does not know is bearer and gets the warning.
3. **`ElidedMt1` is not refused and gets no item 2 warning without `--mt1`** (a
   stated difference from `mt`, which refuses it today; its hint and purge
   block already say it is bearer). The token goes on as usual:
   - without `--mt1`, a positional gets `UnknownHrp` (2), echoing nothing, plus one hint (under `--mt1` it is taken as the mt1 input with the item 2 warning, §2.1):
     *"if this is an elided `mt1` chunk, it is bearer and is now in your shell
     history: purge it (recipe below) and use `mnemonic repair --mt1 < FILE`;
     if it is a damaged md1 or mk1 string whose `1` was lost or read as `l`,
     pass the whole set as `--md1 -` or `--mk1 -` with `--max-indel 1`"*, and the purge
     block naming `mnemonic <verb>`;
   - a typed `--md1`/`--mk1` value reaches `resolve_groups` as today; under
     `--max-indel ≥ 1` it reaches the indel search;
   - **`HrpMismatch` stops echoing the value.** It prints `got '<prefix>'`
     only when the value contains a `1` and the part before the last `1` is at
     most 4 characters; otherwise *"--md1 expects a value with HRP 'md';
     argument N (L characters) has no recognisable HRP"*, the hint, and, for
     `ElidedMt1`, the purge block. This covers `repair`, `inspect`,
     `verify-bundle` and `xpub-search --ms1-stdin`;
   - **no clap error prints an argument value, on any verb** (L1 review r1
     I1). Every clap error that carries a user value (an invalid value, an
     unexpected argument, an unrecognised subcommand, a wrong number of
     values), whatever the token's shape, is replaced by the toolkit's own
     text: the argument's position and length and the option it was given
     to, no characters. Its exit status stays the one clap's error maps to:
     64, or 2 for a value rejected on an input-value argument
     (`INPUT_VALUE_ARGS`, exit-code decision 2: a rejected input value is 2
     in every tool; T1 review r1 M6; report not persisted; folded in claude/repair-move-t1 3d27d789). The text, not the status, is what this
     item replaces; for a token of 16 or more characters, the hint above and the
     purge block naming `mnemonic <verb>`. A mistyped option (`--` and
     lowercase letters and dashes) or a short word is still named, as mt
     names it; `--help`, `--version` and value-free errors print as clap
     prints them; an unknown kind is redacted (fail closed). This is mt's
     `cli::clap_error_text` rule, and it is what covers the spellings
     `argv_carrier` does not name (§1.2).
4. **ms1 strings are secret: accepted with a warning** (decided, Brian,
   2026-11-29, Batch 5b; they were refused, 8, channel `--ms1 -`). A token
   for which ms-codec's streaming `hashlock::looks_like_ms1` is true (also on
   each `=`-split part), positionals included, is used as given where the
   verb reads an ms1 value (a positional on the four HRP-routing verbs, a `--ms1` literal, or the ms1 value of `--from ms1=`, `--slot @N.ms1=` or `--share`): the verb's normal output and exit code, never 8 for this
   reason. On stderr, once per such argument in argument order, with N and L
   as in item 2 and the value never echoed, exactly:
   *"warning: argument N (L characters) looks like a secret (an ms1 share); it is now in your shell history. It was taken as ms1 input."*
   When the token is not handed to the verb's ms1 reader (item 6), or the call is refused before any read (item 2's timing), the last sentence is instead exactly *"It was not taken as ms1 input; the channel below names what reads it."*
   Then the purge block (item 5). The test needs `ms1`, bech32 only, and 48 or
   more characters, so `ms1`, `ms1x` and `ms1-2026-08-23-backup.txt` get no
   warning. This replaces the positional-ms1 warning (which echoed) and
   `xpub-search`'s positional ms1 intake. Refusals that are not about argv
   stay (ms-1). `ms`'s own guard still refuses today and changes in
   lockstep (FOLLOWUP, after W3).
5. **Refusals and warnings echo nothing; the order.** Position, length, the
   channel, and `mnemonic_io_lib::remedy::history_purge_block` naming
   `mnemonic <verb>`. A call prints one warning per flagged argument in
   argument order (the item 3 hint is the warning of its argument), then the
   purge block **once** per call after the last warning, then the §3.3 remedy
   line once if it applies. After the last warning the toolkit prints, once per call, exactly "  Use a private channel next time:", then one line per warned kind, indented 8 spaces, sorted and
   deduplicated, then a blank line and the purge block; with no line to print the header is omitted. Test each flag fragment on the verb that printed it (`mnemonic <verb> <fragment>`):
   - an mt1 kind (Mt1, ElidedMt1 under `--mt1`, item 8): `mnemonic repair --mt1 < FILE   (or --mt1 --in FILE)` (T1 argv_shape.rs:834 as built; `--mt1` keeps it right for an
     elided chunk and with `--out` or the layout flags). The item 3 hint names the same command, so an ElidedMt1 that gets the hint adds no line;
   - Transaction (and an unknown Carrier variant): none on `<surface>` (substitute the purge surface, e.g. `mnemonic repair`, or just `mnemonic` when argv[1] is not a verb); `mt encode --in FILE` (or `mt encode < FILE`) reads a signed raw transaction or a finalized PSBT
     (`<surface>` is the purge surface; mt-cli EncodeArgs `--in` and stdin, at the pin and on mt main). A verb that gains its own transaction or PSBT flag names it with `-` instead;
   - ms1 (item 4): the verb's line from `argv_shape::ms1_channel` as built (T1 1da04d2f, argv_shape.rs:590-605), verbatim.
   A test runs each printed line (§7 item 2); the `mt encode` line runs in the parity harness, which has the pinned mt (§7 item 1), on mt1_v1.json's first raw_hex in a 0600
   file with stdout a pipe (exit 0, three mt1 lines; measured at ca92b7a5).
   When the flag-keyed guard then refuses the call (8), its refusal follows the channel lines and carries the call's one purge block.
6. **Material taken as input never reaches clap.** An ms1 token where the
   verb reads an ms1 value is stripped from argv and routed as input, as
   mt's `argv_intake` does (`mt_cli::argv` exports the same split and
   admitted form), with the item 4 warning; `--allow-argv-secret` no longer
   changes anything for an ms1 string (accept + warn needs no override); it
   still governs the flag-keyed secrets. With `--mt1`, or on `repair` for an
   mt1 string item 8 routes, a positional or `--mt1=<value>` is taken as mt1
   input and is stripped from argv, so clap never sees it. Any other `Mt1`
   and `Transaction` token is not stripped; the verb answers it as item 2
   says. The admitted ms1 copy the verb resolves is `Zeroizing`
   (T1 review r1 M10; report not persisted; folded in claude/repair-move-t1 3d27d789). The
   flag-keyed secrets (`--phrase`, `--passphrase` and the rest) keep today's
   behaviour; FOLLOWUP `argv-admitted-flag-secrets-reach-clap` (filed with
   T1).
7. **`UnknownHrp` echoes nothing** on the four HRP-routing verbs, for argv,
   stdin and `--in` lines alike.
8. **An `mt1` prefix is bearer at any length in HRP routing, and gets the
   item 2 warning.** On those four
   verbs `classify_hrp_prefix` gains an mt kind: a positional that, squashed
   as `argv_carrier` squashes (whitespace, format characters and dashes
   removed, edge punctuation trimmed) and lowercased, starts `mt1`, `mtl` or
   `mti` and continues in bech32 **or the reader's confusables** (`1`, `b`,
   `i`, `o`) gets the warning, with the purge block, and then: on `repair`,
   it is routed as mt1 input as if `--mt1` were given (item 2), with or
   without `--mt1` (a `-` or `--in` line routed as mt1 gets no warning and no purge block, **Decided (coordinator, 2026-11-30: lines are not in shell history).**); on `inspect`, `verify-bundle` and `xpub-search`,
   `UnknownHrp`'s 2 (item 7) and the "not taken" ending. This any-length
   rule is for these four verbs only. A
   plate read with `0` typed as `o` is the input repair exists for (L1 review
   r1 I1), and a false positive costs only a warning.

9. **The toolkit's own messages show a typed value by mt's rule** (L1
   review r2 I-1). Every refusal, warning or error line that shows a path or
   flag value the operator typed (`--in`, `--out`, `--separator`,
   `--input-value`-style `<n>:<value>` flags, and any other) shows it as *"the `--flag` value (argument N, L characters)"* when
   `mt_cli::argv::dense_value` is true for it, with the purge block naming
   `mnemonic <verb>` in a refusal, and as typed otherwise. The `mt1` path
   inherits this inside `repair::run`. A free-text field the toolkit prints
   back on purpose (a label) follows mt's legend rule (SPEC_mt §8.2f, L1
   review r3): named by position only when dense and holding a word of 16+
   letters and digits that is no short hex id. A parser's error that quotes
   the typed value (T1 re-review r3 item 2; report not persisted; folded in claude/repair-move-t1 1da04d2f: `compare-cost --descriptor` and
   `--miniscript`, `export-wallet --descriptor`) keeps its text only when
   the value is not dense or the text quotes none of it (no 16 of its
   letters and digits in a row); otherwise it says *"the `--flag` value
   (argument N, L characters) does not parse"* and drops the parser's text.
   An unreadable path (`export-wallet --from-import-json`, `build-descriptor
   --spec`) is shown by the same rule. So material the classifier does not
   name (`0X` hex in mt, hex with a non-hex typo, a base64 PSBT missing its
   first character) is not printed back by these paths either.

**Resolved in T1 (review r4, minor):** m-r4-1, `got` is printed only for a
known HRP (`md`, `mk`, `ms`, `mt`, `mr`, `bc`, `tb`) rather than any prefix of
at most 4 characters; m-r4-2, `RepairError::HrpMismatch.found` is bounded the
same way on the `--max-indel ≥ 1` path.

### 3.3 FOLLOWUP `mt-argv-unquoted-groups`

A grouped string typed unquoted arrives as one token per group, and no token
has 37 symbols. Decided (Brian, 2026-11-29: accept + warn, mt-7; Batch 5b
for HRP routing): there is no silent join, because a later positional with
no `1` may be a damaged card string (`mdqq…`), so a join can be wrong.
- On the four HRP-routing verbs: the group that begins `mt1` gets the item 2
  warning (item 8). On `repair` it makes an mt1 call (with or without
  `--mt1`) in which every later positional is a line of the one set (§2.1);
  on the other three the first group `mt1p…` gets `UnknownHrp`'s 2 after the
  warning.
- A later positional with no md1, mk1 or ms1 HRP that fails to parse because it is a continuation group (one with such an HRP is §2.1's other-kind refusal, before any read)
  keeps the existing parse error (the reader's on an mt1 call, `UnknownHrp`'s
  2 on the other three), echoes nothing, and the toolkit prints, once, after
  the library's output (the library prints none), when the call also holds a
  warned `mt1` group, exactly this remedy line (no value echoed; the
  angle-bracket words and the `…` are literal):
  *"if these are groups of one string, quote them as one argument: mnemonic repair '<group> <group> …'"*.
  For an elided chunk recognized under explicit `--mt1`, keep that flag after `mnemonic repair` so the example preserves the route.
  Only `repair` reads mt1, so even on other verbs this line always names `mnemonic repair`. It comes after the purge
  block (item 5).
- On verbs that route nothing by HRP, clap's error names the stray group by
  position and length (§3.2 item 3), as in `mt` since the L1 fold; nothing
  is echoed, and a group of 16 or more characters gets the purge block.
- Companion FOLLOWUP `toolkit-argv-unquoted-groups` (filed with T1) closes
  when mt picks its run-of-tokens rule and `mt_cli::argv` exports it.

## 4. Output and differences

### 4.1 mt1

`mnemonic repair --mt1` produces exactly `mt repair`'s stdout, stderr and exit
status (decision 1f's R0-R10, the duplicate rule, ruling 2's exception, 48 or
32 on a failed write). Only the self-name changes: the notice's lead
(`mnemonic repair: CORRECTED — …`), each refusal's header line, and the
write-failure prefix (`mnemonic:`). mt's other self-references ("mt read …",
"mt discarded …") and the references to `mt verify` and `mt encode` stay. No
output-class advisory is printed for mt1.

### 4.2 Differences (decided 2026-11-29; mt-8's `space` keyword is recommended text)

| # | verb | difference today | decision |
| --- | --- | --- | --- |
| mt-1 | mt | the self-name | substituted (§4.1) |
| mt-2 | mt | `mt repair [--in PATH \| -]` | `mnemonic repair [--mt1] [--in PATH \| -]` (`--mt1` optional for an mt1 string, §3.2 item 2) |
| mt-3 | mt | the argv guard | **Decided (Brian, 2026-11-29): accept + warn.** §3.2 items 2 and 6 with mt's classifier: a bearer string is accepted and warned about (taken where the verb reads it, else the "not taken" ending), an `mt1` prefix of any length too on the four HRP-routing verbs; `ElidedMt1` not refused (item 3); an mt1 string on `repair` is routed by its HRP, and with `--mt1` or HRP routing several positionals and `--in` lines form one set (§2.1). `mt` still refuses today; the toolkit follows the ruling and `mt` changes in lockstep as a separate fix |
| mt-7 | mt | an unquoted grouped set | **Decided (Brian, 2026-11-29): accept + warn.** `mt` echoes the first group (64) today; the toolkit does not join the groups: the `mt1` group gets the warning and a continuation group that fails to parse keeps the existing parse error and adds the quote-the-set remedy line (§3.3) |
| mt-4 | mt | no `--json`, `--quiet`, `--transaction`, `--bitcoin-cli`, `--offline` | the same 64; `--max-indel`, `--max-subst` and other kinds with `--mt1` are 64 |
| mt-5 | toolkit | the output-class advisory | not printed for mt1 |
| mt-6 | mt | closed stdout, `/dev/full`, read-only fd 1 | identical (§1.1) |
| mt-8 | toolkit | `--separator space` | **Decided (Brian, 2026-11-29): `--separator` accepts any whitespace without a newline.** Coordinator text, recommended (not ruled): the toolkit also takes the keyword `space`, as its other grouping flags do, and anything else is 64; `mt repair --separator space` is 64. A stated difference; parity does not test it (T1 review r1, decision 3; report not persisted; folded in claude/repair-move-t1 3d27d789) |
| mt-9 | toolkit | `--out` naming stdout or the `--in` file, under `--mt1` | **Decided (Brian, 2026-11-29).** Refused (8) before any read, with no override, by §2.1 (its text is there), which is stricter than `mt` (`mt repair --out F > F` exits 16 with nothing on stdout). The refusal names the `--out` value by its own argument number. The argument number in mt's `--out` legend also differs by one (the toolkit's argv holds `--mt1`). A stated difference; parity does not test it (T1 review r1, decision 9; report not persisted; folded in claude/repair-move-t1 3d27d789. T1 review r1 M1, also folded in claude/repair-move-t1 fa9bdbb5) |
| mt-10 | toolkit | a raw transaction or PSBT on argv | **Decided (Brian, 2026-11-29): accept + warn.** Accepted with the §3.2 item 2 warning on every verb (taken where the verb reads it, else the "not taken" ending); `mt` refuses it today and changes in lockstep as a separate fix. The class is `mt`'s (any 100+ hex, `0x` stripped, and PSBTs), and the toolkit also strips `0X`; long hex on `verify-message --message` alone gets no warning and reaches its verb, which never prints it (T1 re-review r3 R3-I1; report not persisted; folded in claude/repair-move-t1 1da04d2f) |
| ms-1 | ms | `--in` and `--out` (0600, not written at 22) | **Decided (Brian, 2026-11-29).** Added for ms1. A BCH-corrected ms1 is written, as `ms repair --out` writes it (20, VERIFY-ME, as in `ms`). An indel candidate that needed a substitution (`--max-subst`, no `ms` counterpart) is **not** written: stderr says why and points to verifying the candidate on stdout, the safer of the two choices (a file holds no warning; T1 review r1 M11; report not persisted; folded in claude/repair-move-t1 3d27d789) |
| ms-2 | ms | hashlock preimage plates | T0 bumps ms-codec, then T1 repairs them; `ms repair` hides only after (§5) |
| ms-3 | ms | a wrapped card joins | join only when no single line has a valid ms1 length and the joined text does |
| ms-4 | ms | `--ms1 @env:VAR` | added |
| ms-5 | ms | no echo at a terminal | checked and made the same |
| ms-6 | both | positional ms1: the toolkit warns and prints it; `ms` refuses it (8) | **Decided (Brian, 2026-11-29, Batch 5b): accept + warn** on all four HRP-routing verbs: used as given, the verb's normal output and exit code, the §3.2 item 4 warning without echo, then the purge block (a behaviour change, documented per verb); `ms` still refuses today and changes in lockstep (FOLLOWUP, after W3) |
| ms-7 | ms | separators and Unicode | strip every Unicode whitespace character, `-` and `,`, then refuse any remaining non-ASCII before decoding |
| md-1 | md | `--in` and the positional `-` | added |
| md-2 | md | `md: repair:` prefix | the toolkit keeps `repair:` (and `post-correction decode failed:` before a decoder's message); normalised |
| md-3 | toolkit | the output-class advisory for md1 and mk1 | kept; normalised |
| md-4 | md, mk | their JSON has no `verdict` | the toolkit's has it (additive) |
| md-5 | md, ms | the reason for a string past correction: `md` prints "chunk 0 exceeds the BCH correction capacity of t=4 substitution errors; uncorrectable", `ms` "more than 8 errors; uncorrectable", `mk` "BCH uncorrectable: regular code: more than 4 substitutions or pathological pattern", the toolkit "chunk 0 has too many errors to correct uniquely (exceeds singleton bound = 8); cannot suggest correction" | kept (each is one engine's wording); normalised in parity (§7 item 1). The exit status matches (2) and is compared (T1 review r1 I4; report not persisted; folded in claude/repair-move-t1 3d27d789) |
| md-6 | mk | why a set with a duplicated chunk does not reassemble: `mk` "3 chunks, but the set declares 2; these strings are not one card's chunk set, so nothing is printed", the toolkit "chunk index 1 appears twice; these strings are not one card's chunk set" | kept; normalised in parity; exit 2 matches and is compared |
| mk-1 | mk | `--in` with positionals | allowed |
| mk-2 | mk, ms | a `--json` failure envelope on stdout | the toolkit prints nothing on stdout on failure and says why on stderr; parity reads the envelope as its message and exit code, and does not compare a full or closed stdout for it (where the envelope's own failed write adds 32) |
| mk-3 | both | decoder skew (mk-codec 0.5.1 ASCII-only) | refuse non-ASCII in mk1, md1 and ms1 before decoding |
| all | toolkit | `--max-indel`, `--max-subst` | a superset for md1, mk1 and ms1; 64 with `--mt1` |

Exit statuses are not identical by construction; the proof is the parity
harness (§7 item 1). `mnemonic repair --help` ends with the bits line R11 owes
(2, 4, 8, 16, 32, 64), exact, because the GUI reads its legend.

## 5. ms hashlock plates and ms-codec 0.10.2 (pending, Q2)

`ms repair` hides only once `mnemonic repair` reads `ms10hash…` plates, which
needs ms-codec 0.10.0 or later; the toolkit pins 0.7.0. The version must be
**0.10.2**, cut after mnemonic-secret #49 so it carries the streaming,
non-allocating `looks_like_ms1`. Recommended: publish 0.10.2 to crates.io (L3,
its own PR, only on Brian's explicit go: a publish cannot be undone), then
bump the toolkit in its own PR (T0). Alternative: a git tag
`ms-codec-v0.10.2`. If neither is approved, `ms repair` stays visible; md, mk
and mt hide on schedule. Under neither route, T1 carries a copy of the
streaming function, pinned equal to ms's on ms's rows, with a no-allocation
test.

## 6. The hidden per-format verbs (A1)

### 6.1 Behaviour

- `repair` gets clap's `hide = true` in `md`, `mk`, `ms` and `mt`: it leaves
  the root `--help`, `gen-man` and `gui-schema` (every gui-schema emitter
  skips hidden subcommands).
- It still works as before. `<tool> repair --help` starts `Deprecated: use
  \`mnemonic repair\` (it takes the same <hrp> strings).`
- One stderr note once the verb has parsed, on success and refusal alike:
  `note: \`md repair\` is deprecated and will be removed in a later release;
  use \`mnemonic repair\`, which takes the same md1 strings and exits the same
  way.` For `mt`: "…use `mnemonic repair --mt1`, which reads the same input…";
  for `ms`: "…use `mnemonic repair --ms1 -`…".
- **Where the note goes:** last on stderr, unless the tool already puts
  another line last; then just before it. `mt`: before the write-failure line
  (and never first, so decision 1f's notice still leads). `ms`: before its
  lost-output line. `md`, `mk`: last.
- The note never changes the exit status; a failed write of the note adds
  nothing; a clap usage error prints clap's error alone (64).

### 6.2 Order

No hide PR merges until a toolkit release carries T1. `ms`'s also waits on T0.

### 6.3 Pointer texts (Q1)

Decision (Brian, 2026-11-29): other verbs' remedies that name each tool's
repair switch to `mnemonic repair` at removal, not at hiding.

### 6.4 Removal (Q3)

Decision (Brian, 2026-11-29): each per-format verb is removed in its tool's
first minor release after its hide release, once T1, T2, G1, a
GUI release on those pins, and engrave's `demo/sh2/rehearse.sh` (moved off
`md repair`) have shipped. Removal greps every repo for the verb (scripts,
`scripts/install.sh`, demos, READMEs, mnemonic-gui's `exit_badge.rs`, the
`CLI-Consistency-2026-11-25.md` copies).

## 7. Tests (public vectors only)

Vectors: md-codec's, mk-codec's and ms-codec's corpora, BIP-93's codex32
vectors, ms's `hashlock-v0.8.json`, and `mt-codec/src/test_vectors/mt1_v1.json`.
Damage is deterministic (k = 0 to 5 substitutions at fixed positions, one
insertion or deletion, a chunk dropped or duplicated, two sets mixed, non-zero
padding, elided sets, transliterable characters, Unicode case-folding and
non-ASCII).

1. **Parity harness** (`tests/cli_repair_parity.rs`, `#[ignore]`, CI job
   `repair-parity` with pinned `md`, `mk`, `ms` and `mt`). Exit code and
   stdout compared exactly (`verdict` removed for md and mk); stderr after
   exactly these normalisations: the self-name, the error and write-failure
   prefixes, the argv-refusal, bearer-warning and ms1-warning texts and the purge recipe, the deprecation note,
   the output-class advisory **for md1, mk1 and ms1 only** (each tool words
   its own class line, md-3; the line's class is still checked: secret for
   ms1, public for md1 and mk1; for mt1 nothing is removed, so an advisory
   from either side fails, mt-5), the reason line for a string past
   correction (md-5, keeping the chunk it names, except for mk1, whose line
   names none) and for a set with a duplicated chunk (md-6, keeping the set
   id), and the `--out` path; `mk`'s and `ms`'s `--json` failure envelope is
   read as its message and exit code (mk-2), and its exit field must equal
   the process status. The harness needs all four binaries (an unset
   variable fails it) and asserts at least one paired run per format.
   Any other difference fails. Cases (T1 review r1 I4; report not persisted; folded in claude/repair-move-t1 3d27d789): for each format
   `--in FILE`, stdin and the bare `-` (ms: `--ms1 -`), clean, corrected and
   uncorrectable input, a duplicated chunk (md, mk, mt), `--json` (md, mk, ms),
   `--out` (ms, mt; the file's bytes and mode compared), `>/dev/full` and a
   closed stdout; for mt also a dropped chunk, an uneven set and the layout
   flags. mt-8 and mt-9 are stated differences and not run. The CI job is
   owed (FOLLOWUP `toolkit-repair-parity-ci-job`): it needs the four
   binaries built at their pins; until it runs, the harness is run by hand
   against the hide branches' builds before any hide PR merges (§6.2).
2. **mt1 rows in process** (`tests/cli_repair_mt1.rs`): every decision-1f row
   R0-R10; the argv grid on both binaries (plain, grouped, uppercase,
   `=`-joined, elided, `--in "<string>"`, each with and without the
   override, which changes nothing for an ms1 shape now); the bearer-warning rows (the
   exact §3.2 item 2 text first on stderr, before any other output, the value
   never echoed, one warning per flagged argument in argument order, the
   purge block once after the last, the verb's normal exit code), in each ending: "It was taken as mt1 input." (`repair` with an mt1 string, with and without `--mt1`), each "not taken" ending of its kind (an mt1 string, a transaction, a PSBT, on `inspect`, `verify-bundle`, `xpub-search`, a
   verb that takes no such value, `decode-address`, each with the verb's own name); a routed mt1 positional with a typed `--md1` (the "not taken" ending, then 64); `verify-message --message` with a PSBT shape (the transaction ending, exit as without it); HRP-routing rows (an mt1 positional, `-` line and `--in` line on
   `repair` without `--mt1` is repaired; `--mt1` still accepted);
   line-routed rows (**Decided (coordinator, 2026-11-30: lines are not in shell history)**): `--in F` and `-` holding an mt1 line, with and without `--mt1`: no warning, no purge block, nothing of the line on stderr, exit as the repair's, while the same string as a positional gets the warning and the purge block;
   one-set rows (`--mt1 A B C`, `--mt1 A --in F`, `A B` without the flag,
   `-` twice is 64, a string that fails to parse keeps the parse error plus
   the remedy line); other-kind rows (`mt1… md1…` and `--mt1 mt1… mk1…` 64 with the exact text and no quote-the-set line; `--in F` holding an mt1 and an md1 line, 2; `mt1… --json`, 64); the line-routed world-readable row (8, then the added line); a row that runs every channel the purge block prints
   (item 5) and expects it to work; the mt-9 refusal text row; the `--mt1`
   value rows; the unquoted-group rows (no join, the remedy line, once,
   after the purge block); §2.1's 64 rows;
   `--out`, same-file and world-readable; `>&-`, `1</dev/null` and
   `>/dev/full` (32, or 48 after a printed correction); exactly one
   write-failure line, last; no stdout byte attempted on `1</dev/null`. A
   bearer-on-argv or ms1-on-argv row compares against `mt` (or `ms`) only once
   that tool's guard accepts and warns (a separate fix); until then the row
   asserts the toolkit side alone.
   2a. Prefix damage under the elided shape: `mdqq…`, `mdlqq…` (2, hint, purge
   block); `--mk1 mkqq… --max-indel 1` and `--md1 mdlqq… --max-indel 1`
   (16, as before T1); the `HrpMismatch` rows; the `--in` rows; the scan rows.
3. **ms1 and the closed gaps:** a positional ms1 gets the §3.2 item 4 warning
   (both endings) and is used as given on the four verbs, never 8, with the
   purge block once; ms-7;
   `--in`, `-`, `@env:VAR`; `--ms1 --out`; the join rule; a hashlock plate (0,
   or 20 corrected); no echo at a terminal; `UnknownHrp` echoes nothing.
4. **mk1 and md1:** U+212A in the HRP and a non-ASCII data part are refused.
5. **Each hide PR:** the verb runs and exits as before; the note's position;
   absent from `--help` and `gui-schema`; mt's `check-refusal-coverage.sh`.
6. **mt's library (L1):** `tests/repair.rs` and `journeys.sh` stay green; two
   `run` calls share no exit state; the classifier is exported unchanged; no
   `link_section` static in the library.
7. **The GUI (G1):** `schema_mirror`; `--mt1` and `--ms1` are bearer/secret
   fields sent on stdin; a positional ms1 never on argv; exit badges for 8,
   16, 32 and 48.

## 8. Pins and release order

- **mt-cli and mt-codec:** a git dependency on the public
  `bg002h/mnemonic-transaction` at L1's merged tag (`mt-cli-v0.3.0`; mt-codec
  0.3.0). No new transitive crate. A PR-branch rev only while T1 is a draft.
- **Reproducible build (T1):** `vendor-git-sources.txt` gains `mt-cli` and
  `mt-codec`; `double-build.sh`, `man-pages.yml` and
  `reproducible-musl-build.yml` take a list of git sources; the shared vendor
  hash is re-pinned; T1 reports the build-time and size change.
- md-codec and miniscript are unchanged.

| id | repo | content |
| --- | --- | --- |
| P1 | mnemonic-engrave | the design text named in "Companions" |
| P3 | mnemonic-toolkit | this spec and the plan, docs only |
| L1 | mnemonic-transaction | the `mt_cli` library (§1.1, §1.2) |
| L3 | mnemonic-secret | ms-codec 0.10.2, only on Brian's go (§5) |
| T0 | mnemonic-toolkit | ms-codec 0.7 → 0.10.2 |
| T1 | mnemonic-toolkit | §2-§4 and §7; the manual and GUI manual; the repro scripts; `vendor/` |
| H-md, H-mk, H-ms, H-mt | md, mk, ms, mt | §6 |
| T2 | mnemonic-toolkit | the manual's pins and lists move to the hidden releases; `cli-subcommands.list` drops the per-format repair lines here, not in T1 |
| G1 | mnemonic-gui | the schema mirror (`--mt1`, `--in`, `--out`, the layout flags; `--mt1`/`--ms1` delivered on stdin), the md/mk/ms `repair` mirrors removed at the hidden pins |

Order: the prerequisite PRs merge; P1 and P3; L1, then its tag; T0, T1 and a
toolkit release; the hide releases (ms after T0 and T1); T2 and G1; removal.

## 9. mr1 (in scope, A2)

Brian ruled on 2026-11-29 that mr1 joins `mnemonic repair` (five formats) and
that mr-codec is published in the public repository
`bg002h/mnemonic-refugium-alpha` (a squashed snapshot of mr, marked alpha).
The earlier reason for leaving mr1 out, that a public toolkit cannot depend on
a private repository, no longer holds.

The detailed mr1 design is not decided here and is not an implementer's
choice. It is decided in a spec revision, written before the mr1 build, and
no mr1 code is written until that revision lands. It must decide: how the
toolkit takes mr-codec (a git dependency on the alpha repository or a later
crates.io publish); the `--mr1` flags and refusals, with exit codes; the
`--network` handling that mr1 needs; whether `mr repair` is hidden and
removed on the §6 schedule; and the manual and `cli-subcommands.list` edits.
Revision 1 of the plan is not kept in this branch or its history; the mr1
design starts from `mr repair`'s own code. Until that revision lands, §3 to
§8 describe four formats, `mnemonic repair` is not specified for an mr1
string, and `mr repair`,
`45-mr.md`, the `mr repair` line of `cli-subcommands.list` and
`ci/toolkit-manual.rev` stay as they are.

## Questions for Brian (closed)

Decided: mt-9 on 2026-11-29 (Batch 4); mt-3, mt-7 and mt-10 on 2026-11-29 (Batch 5, accept + warn); HRP routing, the one mt1 set and ms1 accept + warn on 2026-11-29 (Batch 5b). Still pending: §0's Q2. Not ruled: mt-8's `space` keyword is recommended text.
