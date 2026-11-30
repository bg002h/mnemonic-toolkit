# SPEC: `repair` moves to `mnemonic repair`

Date: 2026-11-29. Status: **design.** Written as docs only (P3); since the T1
whole-diff review r1 (M12) the branch `claude/repair-move-t1`, which implements
it, carries it too; the T1 folds' changes to it are marked "(T1 review r1 …)"
with the fold commit on that branch. It is derived from `PLAN_repair_move.md` revision 4
(R0 rounds r1 to r4, closed at 0 Critical / 0 Important), copied with its
reviews to `design/agent-reports/repair-move-2026-11-29/`. Where this spec and
the plan disagree, the plan is the record of the reasoning and this spec is
the defect to fix.

Brian, 2026-11-28: *"work on mnemonic repair and then move and update docs"*.

Companions:
- mnemonic-engrave `design/FOLLOWUPS.md` `repair-move-mnemonic`, and the
  design text there: the uniformity spec's §5b, §5c, §6f and §9a, the
  exit-code spec's decision 6, ruling 3 and R11, and `SPEC_mt_v0_1.md`
  decision 1f and §8.2i;
- mnemonic-transaction: mt-cli's library (`mt_cli`), phase L1 below.

## 0. What is settled and what is pending

**Pending Brian's cards.** Each item below is written as the plan's working
assumption. A different answer changes the sections named.

| item | assumption | changes |
| --- | --- | --- |
| A1 | **option A**: `mnemonic repair` takes `mt1` beside `md1`, `mk1` and `ms1`, and (A2) `mr1`; `repair` in `md`, `mk`, `ms` and `mt` becomes hidden, prints a note, and is removed later. Sections §3 to §8 below are still written for four formats (mr1 is not yet designed into them) | §3, §6, §7 |
| A2 | **mr1 is in scope** (Brian, 2026-11-29): `mnemonic repair` handles all five formats. mr-codec is published in the new public repository `bg002h/mnemonic-refugium-alpha`, so a public toolkit can depend on it. The private `mnemonic-refugium` stays the work repository. This replaces the earlier assumption that mr1 is out of this cycle | §9 |
| Q1 | pointer texts in other verbs switch to `mnemonic repair` at removal, not at hiding | §6.3 |
| Q2 | ms-codec 0.10.2 reaches the toolkit by a crates.io publish (L3, its own PR, on Brian's explicit go), else by a git tag | §5 |
| Q3 | each per-format verb is removed in its tool's first minor release after its hide release | §6.4 |
| Q4 | in-process (`mt_cli` library) rather than running the installed `mt` | §1 |

**Settled.**
- `mt repair` exits **16** for a corrected complete set (plan A4).
- mt's argv classifier fix is on mnemonic-transaction #36 (`772d7cb`, RED
  rows `1f5fcb3`). FOLLOWUP `mt-argv-grouped-elided-leak` is closed there;
  `mt-argv-unquoted-groups` is open (§3.3).

## 1. How `mnemonic repair` reaches mt1

**In process.** mt-cli gains a library target, `mt_cli`, and the toolkit calls
`mt_cli::repair::run`, the code `mt repair` runs. `mnemonic` alone then
repairs every format it takes, offline, and `mt repair` can be removed later.
mt's output guards stay code that mt owns.

**Fallback (A-exec), pending only if L1 fails its review.** `mnemonic repair
--mt1` runs the installed `mt`'s hidden `repair` with inherited stdio, after
the toolkit's argv refusal (§3.2). A missing or failing named helper is 32,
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
  `Transaction` are bearer on every verb (8, with the purge block, §3.2
  item 2), as in `mt`: a signed raw transaction or a finalized PSBT is as
  bearer as its mt1 form. `ElidedMt1` is not refused (§3.2 item 3).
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
  spellings alike) is refused on every toolkit verb (8), every other row is
  answered without its value (the toolkit's redacted clap error, 64, or on
  the four HRP-routing verbs `UnknownHrp`'s 2 or §3.2 item 8's 8 for an
  `mt1` prefix, §3.2 items 3, 7 and 8, or 2 where the verb takes the
  positional as its input value, `decode-address`), and
  no 16-symbol window reaches stderr either way. The table's controls are
  refused on no verb that routes nothing by HRP; on the four that do, §3.2
  item 8 refuses one that begins `mt1` at any length (mt-3).

## 2. The surface

```
mnemonic repair [STRING|-]... [--ms1 [MS1|-|@env:VAR]] [--mk1 <MK1|->]...
                [--md1 <MD1|->]... [--mt1] [--in FILE] [--json]
                [--max-indel N] [--max-subst E]
                [--out FILE] [--elide-prefix] [--group-size N] [--separator S]
                [--allow-world-readable]
        (globals: --allow-argv-secret, --no-auto-repair)
```

- **`--mt1` is a plain switch** (no value). The set is read from `--in FILE`,
  else from stdin; the bare `-` positional is allowed with it.
- `--in`, the bare `-`, `--out` and `--mt1` are on `repair` only (new fields
  on `RepairArgs`; `CardArgs` is unchanged for `inspect` and
  `verify-bundle`).
- The argv value-shape layer (§3.2) runs before clap on every verb. Four
  verbs route positionals by HRP and change: `repair`, `inspect`,
  `verify-bundle` and `xpub-search`. Each gets a CHANGELOG entry and entries
  in `41-mnemonic.md` and the GUI manual (a positional ms1 now gives 8, an mt1
  one gives 8, `UnknownHrp` no longer echoes).
- No shipped GUI sends a positional to these verbs (gui `master` `f901421`:
  only `decode-address` and `word-card` declare positionals). G1 confirms it
  at every supported GUI release tag.

### 2.1 Input rules, judged in this order

| rule | decision | exit |
| --- | --- | --- |
| argv value shapes (§3.2) | a bearer `mt1` or transaction shape or a secret `ms1` shape anywhere in argv is refused before clap, echoing nothing. "Anywhere" is every token after argv[0] (§3.2, "Which tokens") | 8 |
| `--mt1=<anything>` | refused before clap, whatever the value (`-` included), echoing nothing; channel `--mt1 < FILE` or `--mt1 --in FILE` | 8 |
| `--mt1` with a positional other than one bare `-` | refused, whatever its shape or length, echoing nothing: *"a value was given on the command line with `--mt1` (argument N, L characters); `--mt1` reads only `--in FILE` or stdin"*. The bearer sentence and the purge block are added only when `argv_carrier` classifies the token, or §3.2 item 8 does | 8 |
| `--mt1` with any other kind (`--md1`, `--mk1`, `--ms1`, `--json`, `--max-indel`, `--max-subst`) | mt1 is alone in a call | 64 |
| where `--mt1` reads | `--in FILE`, else stdin, with mt's reader; admitted material becomes the set | as mt |
| `--elide-prefix`, `--group-size`, `--separator`, `--allow-world-readable` without `--mt1` | they describe mt's output only | 64 |
| a `--separator` that is not whitespace, or holds a newline | mt's guard, before any read | 64 |
| `--out` without `--ms1` or `--mt1` | `--out` writes only repaired secret or bearer strings | 64 |
| `--out` is stdout or the input file | before any read | 8 |
| stdout is a world-readable file under `--mt1`, without `--allow-world-readable` | before any read | 8 |
| the `--ms1` value | `-`, `@env:VAR` (new), or omitted to read from `--in`; a literal is argv material | a literal is 8 |
| `--in FILE` (new) | without `--mt1`: md1, mk1 and ms1 lines routed by HRP, combinable with typed strings. A line that begins `mt1`, or one that cannot be routed, is refused by line number and length, never by its text. A path that cannot be opened is named only when `mt_cli::argv::dense_value` is false for it (fewer than 37 letters and digits once everything else is removed; L1 review r2 I-1: `argv_carrier` returning `None` is not enough, since a `.`-grouped string is unclassified); otherwise *"the `--in` value (argument N, L characters) could not be opened"*, the §3.2 item 3 hint and the purge block | 2; 32 for an unreadable file |
| a bare `-` positional (new) | stdin lines, routed the same way; one stdin reader per call | 64 for two readers |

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
admitted there under the override, it keeps that verdict. A table value
that guard judged **public** (`--from xpub=…`, `--slot @N.xpub=…` or
`@N.fingerprint=…`, `--share xpub=…`) is judged here like any other token,
on the whole token and on each `=`-split part.

1. **No toolkit normalisation in front of mt's classifier.** Each test
   normalises for itself, on the same raw token (and on the value of a
   `--flag=value` token).
2. **`Mt1` and `Transaction` are bearer on every verb:** 8, with the purge
   block. No toolkit verb takes mt1 or a transaction on argv. A
   `Transaction` is mt's class (T1 re-review r3 R3-I1; report not persisted; folded in claude/repair-move-t1 1da04d2f, which reverts the
   r2 m4 narrowing, T1 re-review r2 m4; report not persisted; folded in claude/repair-move-t1 9d803aa4): any 100+ hex digits of either parity, with `0x`
   stripped, whatever they decode as, and the base64 and hex PSBT shapes.
   The toolkit also strips `0X`, which mt does not (a stated difference:
   the toolkit refuses more). One flag is exempt from the hex rule, by name,
   because its legitimate input may be 100+ hex digits:
   `verify-message --message` (spaced or `--message=`). A PSBT shape there
   is still refused, and that verb's errors never print the message. No
   other value flag takes 100+ hex legitimately (`nostr --pubkey` and
   `build-descriptor --hash` take at most 66 and 64; a secret hex value is
   `argv_guard`'s, §3.2 "Which tokens"). The refusal's remedy is
   verb-neutral: no `mnemonic` verb takes a transaction, so it says to keep
   it in a file and hand the file (or stdin) to the tool that reads it. A `Carrier`
   variant this build does not know is bearer.
3. **`ElidedMt1` is not refused** (a stated difference from `mt`, which
   refuses it). The token goes on as usual:
   - a positional gets `UnknownHrp` (2), echoing nothing, plus one hint:
     *"if this is an elided `mt1` chunk, it is bearer and is now in your shell
     history: purge it (recipe below) and use `mnemonic repair --mt1 < FILE`;
     if it is a damaged md1 or mk1 string whose `1` was lost or read as `l`,
     pass it as `--md1 -` or `--mk1 -` with `--max-indel 1`"*, and the purge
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
4. **ms1 strings are secret:** a token for which ms-codec's streaming
   `hashlock::looks_like_ms1` is true (also on each `=`-split part) gives 8,
   channel `--ms1 -`, positionals included. It needs `ms1`, bech32 only, and
   48 or more characters, so `ms1`, `ms1x` and `ms1-2026-08-23-backup.txt` are
   not refused. It replaces the positional-ms1 warning and `xpub-search`'s
   positional ms1 intake.
5. **Refusals echo nothing.** Position, length, the channel, and
   `mnemonic_io_lib::remedy::history_purge_block` naming `mnemonic <verb>`.
6. **Admitted material never reaches clap (mt1 and ms1 shapes only).** Under
   `--allow-argv-secret`, `Mt1` and `Transaction` tokens, `ElidedMt1` tokens
   on a call with `--mt1`, and ms1 tokens are stripped from argv and routed
   as input, as mt's `argv_intake` does (`mt_cli::argv` exports the same
   split and admitted form). Admitted mt1 or transaction material without
   `--mt1` is 64. The admitted ms1 copy the verb resolves is `Zeroizing`
   (T1 review r1 M10; report not persisted; folded in claude/repair-move-t1 3d27d789). The
   flag-keyed secrets (`--phrase`, `--passphrase` and the rest) keep today's
   behaviour; FOLLOWUP `argv-admitted-flag-secrets-reach-clap` (filed with
   T1).
7. **`UnknownHrp` echoes nothing** on the four HRP-routing verbs, for argv,
   stdin and `--in` lines alike.
8. **An `mt1` prefix is bearer at any length in HRP routing.** On those four
   verbs `classify_hrp_prefix` gains an mt kind: a positional that, squashed
   as `argv_carrier` squashes (whitespace, format characters and dashes
   removed, edge punctuation trimmed) and lowercased, starts `mt1`, `mtl` or
   `mti` and continues in bech32 **or the reader's confusables** (`1`, `b`,
   `i`, `o`) is 8, with the purge block. A plate read with `0` typed as `o`
   is the input repair exists for (L1 review r1 I1).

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
has 37 symbols.
- On the four HRP-routing verbs the toolkit does not inherit it: after
  `--mt1` every group is a positional (8, §2.1); without it the first group
  `mt1p` is 8 by §3.2 item 8. Under the override short groups are not
  admitted, so the same refusal applies.
- The residue: strings 2 to n typed unquoted alone get `UnknownHrp` (2),
  nothing echoed, no purge block.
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

### 4.2 Differences, each decided

| # | verb | difference today | decision |
| --- | --- | --- | --- |
| mt-1 | mt | the self-name | substituted (§4.1) |
| mt-2 | mt | `mt repair [--in PATH \| -]` | `mnemonic repair --mt1 [--in PATH \| -]` |
| mt-3 | mt | the argv guard | §3.2 items 2 and 6 with mt's classifier; `ElidedMt1` not refused (item 3); stricter after `--mt1` and on an `mt1` prefix of any length |
| mt-7 | mt | an unquoted grouped set | `mt` echoes the first group (64); the toolkit refuses it (8) on the HRP-routing verbs |
| mt-4 | mt | no `--json`, `--quiet`, `--transaction`, `--bitcoin-cli`, `--offline` | the same 64; `--max-indel`, `--max-subst` and other kinds with `--mt1` are 64 |
| mt-5 | toolkit | the output-class advisory | not printed for mt1 |
| mt-6 | mt | closed stdout, `/dev/full`, read-only fd 1 | identical (§1.1) |
| mt-8 | toolkit | `--separator space` | **Decided (Brian, 2026-11-29).** The toolkit takes the keyword `space`, as its other grouping flags do (any whitespace without a newline is also taken; anything else is 64); `mt repair --separator space` is 64. A stated difference; parity does not test it (T1 review r1, decision 3; report not persisted; folded in claude/repair-move-t1 3d27d789) |
| mt-9 | toolkit | `--out` naming stdout or the `--in` file, under `--mt1` | **Proposed, pending Brian** (§QUESTIONS FOR BRIAN, 1). Refused (8) before any read, by §2.1, which is stricter than `mt` (`mt repair --out F > F` exits 16 with nothing on stdout). The refusal names the `--out` value by its own argument number. The argument number in mt's `--out` legend also differs by one (the toolkit's argv holds `--mt1`). A stated difference; parity does not test it (T1 review r1, decision 9, M1; report not persisted; folded in claude/repair-move-t1 3d27d789 and fa9bdbb5) |
| mt-10 | toolkit | a raw transaction or PSBT on argv | **Proposed, pending Brian** (§QUESTIONS FOR BRIAN, 2). Refused (8) on every verb, as `mt` refuses it (§1.2, §3.2 item 2); the class is `mt`'s (any 100+ hex, `0x` stripped, and PSBTs), and the toolkit also strips `0X`; long hex on `verify-message --message` alone reaches its verb, which never prints it (T1 re-review r3 R3-I1; report not persisted; folded in claude/repair-move-t1 1da04d2f) |
| ms-1 | ms | `--in` and `--out` (0600, not written at 22) | **Decided (Brian, 2026-11-29).** Added for ms1. A BCH-corrected ms1 is written, as `ms repair --out` writes it (20, VERIFY-ME, as in `ms`). An indel candidate that needed a substitution (`--max-subst`, no `ms` counterpart) is **not** written: stderr says why and points to verifying the candidate on stdout, the safer of the two choices (a file holds no warning; T1 review r1 M11; report not persisted; folded in claude/repair-move-t1 3d27d789) |
| ms-2 | ms | hashlock preimage plates | T0 bumps ms-codec, then T1 repairs them; `ms repair` hides only after (§5) |
| ms-3 | ms | a wrapped card joins | join only when no single line has a valid ms1 length and the joined text does |
| ms-4 | ms | `--ms1 @env:VAR` | added |
| ms-5 | ms | no echo at a terminal | checked and made the same |
| ms-6 | both | positional ms1: the toolkit warns and prints it; `ms` refuses it (8) | refused, 8, on all four HRP-routing verbs (a behaviour change, documented per verb) |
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

## 6. The hidden per-format verbs (pending, A1)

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

Other verbs' remedies that name each tool's repair switch to `mnemonic
repair` at removal, not at hiding.

### 6.4 Removal (Q3)

In each tool's first minor release after its hide release, once T1, T2, G1, a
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
   prefixes, the argv-refusal text and its purge recipe, the deprecation note,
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
   override); the `--mt1` value rows; the unquoted-group rows; §2.1's 64 rows;
   `--out`, same-file and world-readable; `>&-`, `1</dev/null` and
   `>/dev/full` (32, or 48 after a printed correction); exactly one
   write-failure line, last; no stdout byte attempted on `1</dev/null`.
   2a. Prefix damage under the elided shape: `mdqq…`, `mdlqq…` (2, hint, purge
   block); `--mk1 mkqq… --max-indel 1` and `--md1 mdlqq… --max-indel 1`
   (16, as before T1); the `HrpMismatch` rows; the `--in` rows; the scan rows.
3. **ms1 and the closed gaps:** positional ms1 is 8 on the four verbs; ms-7;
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

What this section does not yet decide, and the mr1 design must before any mr1
code: how the toolkit takes mr-codec (a git dependency on the alpha repository
or a later crates.io publish); the `--mr1` flags and refusals; the
`--network` handling that mr1 needs; whether `mr repair` is hidden and
removed on the §6 schedule; and the manual and `cli-subcommands.list` edits.
The plan's revision 1 (before A2 was written) is the starting design. Until
that design is written, §3 to §8 describe four formats, and `mr repair`,
`45-mr.md`, the `mr repair` line of `cli-subcommands.list` and
`ci/toolkit-manual.rev` stay as they are.

## QUESTIONS FOR BRIAN

Two lines of §4.2 are holder-visible choices between behaviours that no ruling
covers; the Project wrote them as decided. They stand as proposed until Brian
rules.

1. **mt-9.** Under `--mt1`, `--out` naming stdout or the `--in` file is refused
   (8) before any read, where `mt repair --out F > F` exits 16 with nothing on
   stdout. Recommendation: keep the refusal (silently clobbering the input is
   worse).
2. **mt-10.** A raw transaction or PSBT on argv is refused (8) on every verb
   (any 100+ hex, `0x` and `0X` stripped, and PSBTs; long hex on
   `verify-message --message` alone reaches its verb). Recommendation: confirm
   as written; it mirrors `mt`.
