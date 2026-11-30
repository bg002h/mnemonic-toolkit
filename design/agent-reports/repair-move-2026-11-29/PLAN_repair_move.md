# PLAN: `repair` moves to `mnemonic repair` (revision 4)

Superseded in part: A1/A2 and §11 (mr1 out) by `design/SPEC_repair_move.md` §0/§9, 2026-11-29: Brian ruled mr1 is in scope (via `bg002h/mnemonic-refugium-alpha`); the C1/I2/M7 rows and "without mr1" below no longer hold. Q1 (pointer texts at removal), Q4 (removal in the first minor after the hide release; spec Q3) and the in-process `mt_cli` library are Brian's decisions of 2026-11-29, not working assumptions. The detailed mr1 design is written in a spec revision before the mr1 build. Q2 (how ms-codec 0.10.2 reaches the toolkit) is still pending Brian, and mt-8's `space` keyword is recommended text, not ruled. The plan's refusals of a bearer string on argv are superseded by Brian's 2026-11-29 ruling (accept + warn; spec §3.2 item 2) and mt-9 by his 2026-11-29 refusal text (spec §2.1). His Batch 5b rulings of 2026-11-29 also supersede the plan's refusal of a secret ms1 string on argv (accept + warn, spec §3.2 item 4) and its mt1 handling (an mt1 string on `mnemonic repair` is routed by its HRP without `--mt1`; several positionals and `--in` lines form one mt1 set, spec §2.1).

Date: 2026-11-29. Design only: no repository was changed to write this.

Revision 2 folded every finding of `review-plan-r1-opus.md` (2C, 7I, 14M).
Revision 3 folds every finding of `review-plan-r2-opus.md` (0C, 2I, 6M):
I-A, I-B and M-a to M-f. It also repins A3 to the landed mt fix, and records
how the toolkit stands on FOLLOWUP `mt-argv-unquoted-groups`.
Revision 4 folds every finding of `review-plan-r3-opus.md` (0C, 1I, 4M): I-C
and m1 to m4. Each fold is tagged where it lands (`[C1]`, `[I-A]`, `[M-c]`,
`[I-C]`, `[m1]` and so on). §14 (r1) and §15 (r2 and r3) list every finding of the three rounds
with its place.

Status: **draft for R0 round 4** (r3 asks for a mechanical re-check of the
I-C fold). It is risk-set work: it touches seed and
bearer material, the repair exit codes and normative refusal text, across
eight repositories.

Brian, 2026-11-28: *"work on mnemonic repair and then move and update docs"*.

## Working assumptions (pending Brian's cards)

These are assumptions, not rulings. A different answer changes the sections
named.

- **A1. Option A, without mr1.**
  - `mnemonic repair` takes `mt1` beside `md1`, `mk1` and `ms1`.
  - `repair` in `md`, `mk`, `ms` and `mt` becomes hidden. It still works,
    prints a stderr note naming `mnemonic repair`, and is removed in a later
    release.
- **A2. mr1 is out of this cycle** [C1].
  - mnemonic-refugium is private: `gh api repos/bg002h/mnemonic-refugium
    --jq .private` is `true`, while the toolkit, mnemonic-transaction and
    mnemonic-secret are `false`.
  - A public toolkit cannot take mr-codec as a git dependency, or vendor it,
    without publishing private source.
  - So **`mr repair` stays visible and unchanged.** §11 keeps two ways mr1
    could come later.
  - What falls away with mr1: L2, P2, H-mr and the md-codec pin move; I2
    (the `SPEC_mr_codec_api` move rules), I3 (mr's run-what-you-print gate
    for the note), I4 (the md-codec baseline move) and I6 (the `mr repair`
    line in `cli-subcommands.list` blocking mr PRs); and M7, M9, M12 and
    M13.
- **A3. mt's argv classifier fix has landed on mt #36** [C2].
  - It is commit `772d7cb` on `claude/project-thread-ddw4xm`, with RED rows
    at `1f5fcb3`. `5a4f5a7` closes FOLLOWUP `mt-argv-grouped-elided-leak`.
  - The classifier is `validate::argv_carrier(a: &str) -> Option<Carrier>`,
    now `pub(crate)`. Its contract, read at `772d7cb`, is pinned in §2.2.
  - **This plan depends on that commit.** L1 exports the function unchanged,
    and the toolkit calls it on the same raw token mt does (§4.2) [M-e].
  - FOLLOWUP `mt-argv-unquoted-groups` is still open (§4.3).
- **A4.** `mt repair` exits 16 for a corrected complete set. This is settled
  [M3].

## 0. Bases read

| repo | branch (head) | read for |
| --- | --- | --- |
| mnemonic-toolkit | `claude/project-thread-o57s2k` `89b58a98` (#228, on #227 `utm1aa` `40b35942`) | `src/cmd/repair.rs`, `src/repair.rs` (`classify_hrp_prefix`, `resolve_groups`), `cmd/inspect.rs`, `cmd/verify_bundle.rs`, `cmd/xpub_search/seed_intake.rs`, `argv_guard.rs`, `error.rs` (`UnknownHrp`), `main.rs` (closed-fd probe), `out_sink.rs` (`fd1_read_only`), `Cargo.toml`/`Cargo.lock`, `ci/repro/*` |
| mnemonic-toolkit | `claude/project-thread-ddw4xm` `bd6708d0` (#233, on #231 `prs8y7` `a8a621fd`) | the manual: `47-mt.md`, `51-format-decision.md`, `cli-subcommands.list`, `tests/lint.sh`, `manual.yml` |
| mnemonic-transaction | `claude/project-thread-ddw4xm` `b747ce7` (#36, on #33 `o57s2k` `b1d07a7`); revision 3 re-read `validate.rs` and `design/FOLLOWUPS.md` at `5a4f5a7` (fix `772d7cb`) | `mt repair`; `validate.rs` (`argv_carrier`, `argv_intake`, `command_line_guard`); `out.rs` (the pre-main probe, the last-line rule); `pipeline::decode_partial` |
| mnemonic-engrave | `claude/project-thread-ddw4xm` `1b5bc43` (#72, on #69 `o57s2k` `92a21d7`) | `SPEC_mt_v0_1.md` 1f and §8.2f; uniformity §5b, §5c, §6f, §9a; exit-code decisions 6 and 7, rulings 2 and 3, R11 |
| descriptor-mnemonic | `claude/project-thread-o57s2k` `8c85bf9` (#77) | `md repair`, gui-schema |
| mnemonic-key | `claude/project-thread-o57s2k` `21c6498` (#44) | `mk repair`; the mk-codec CHANGELOG for 0.5.1 and 0.6.0 |
| mnemonic-secret | `claude/project-thread-o57s2k` `ba72a5c` (#49; revision 4 read its streaming `hashlock::looks_like_ms1`, `hashlock.rs:344-366`, still `version = "0.10.1"`); revision 3 also the local `claude/project-thread-ddw4xm` `1f8de48` and tag `ms-codec-v0.10.1` | `ms repair`, `argv_guard.rs` (`looks_like_ms1`), `format.rs` (`is_display_separator`), `parse.rs`; ms-codec 0.10.1's `hashlock::looks_like_ms1` |
| mnemonic-gui | `claude/project-thread-o57s2k` `69263bf` (#59, on #58), `xmm60t` (#64); revision 3 also `master` `f901421` | the schema mirrors (which verbs declare positionals), `exit_badge.rs`, `secret_file_read.rs` |
| mnemonic-refugium, refugium-wallet | the `o57s2k` heads `9131377b0` and `50a355ef` | only to confirm that leaving mr1 out leaves them untouched (§11) |

## 1. Facts this plan rests on

1. **`mnemonic repair` is an in-process engine.**
   - `src/repair.rs` (4,098 lines) corrects ms1, mk1 and md1 over
     `ms_codec`, `mk_codec` and `md_codec`.
   - Its inputs: `--ms1` (one value); `--mk1` and `--md1` (repeating);
     positionals, routed by HRP; and `-` on one flag (stdin, one string per
     line).
   - It also takes `--json` (`RepairJson`, D27, with `verdict`, `not_a_card`,
     `incomplete` and `share`), `--max-indel` and `--max-subst`. It has no
     `--in` and no `--out`.
   - Every group is decided before anything prints (final review M1).
   - `CardArgs` is shared with `inspect` and `verify-bundle`.
2. **The toolkit's argv guard is keyed on flags only.**
   - It refuses `repair --ms1 <literal>` with exit 8 and channel `--ms1 -`
     (`argv_guard.rs:262`).
   - It leaves positionals *"deliberately outside"* the guard (`:58-66`). A
     positional ms1 only gets a warning (`repair.rs:311-315`) and is then
     repaired and printed [I1].
   - An `Admitted` verdict leaves the material in argv, so clap sees it.
   - `ToolkitError::UnknownHrp` prints the first 12 characters of any value
     it cannot route (`error.rs:1023-1030`) [C2].
3. **mt's argv guard at `b747ce7` missed grouped and elided strings** [C2].
   `772d7cb` fixes it (A3, §2.2). What follows is the state before the fix.
   - `looks_like_a_transaction` (`validate.rs:987-1025`) needs `mt1`
     followed by 37 or more characters that are all bech32.
   - Measured by the reviewer: `mt repair "mt1p 9h8j …"` gives clap's
     `invalid value '<the whole string>'` and exit 64, which echoes the
     bearer string. `--allow-argv-secret` does not stop it.
   - An elided body is echoed the same way.
   - `--in "<string>"` echoes the value in its "cannot read" refusal [M11].
4. **mt sets up its output state before main** [I5].
   - `out.rs:48-104` has an `.init_array` probe that records
     `STDOUT_WAS_CLOSED` and plugs fds 0-2.
   - `read_only()` caches the state of fd 1 in a `OnceLock`, and the exit
     bits are statics (`NOTED`, `CLOSED`).
   - The write-failure line `mt: cannot write the output: …` is *"the last
     stderr line"* (`out.rs:9-12`; asserted at
     `tests/bh1119_mt_output_writes.rs:130,166`) [I7].
   - The toolkit has a probe of its own (`main.rs:25-50`).
5. **mt adds no new crates to the toolkit.**
   - mt-cli's dependencies (mnemonic-io-lib 0.1.3, bitcoin 0.32, clap 4,
     serde_json) are all in the toolkit's tree already. mt-codec needs only
     bitcoin and thiserror.
   - Neither crate is on crates.io. mnemonic-transaction is public, so a git
     dependency works for public CI.
6. **The toolkit's reproducible build knows one generic git source**
   (md-codec), besides the miniscript fork. That is wired into:
   - `ci/repro/double-build.sh` (`GIT_SOURCE_URL` and `GIT_SOURCE_REV`);
   - `man-pages.yml` and `reproducible-musl-build.yml`;
   - `vendor-git-sources.txt` (two rows), with `vendor/` committed.
7. **Hashlock preimage plates (`ms10hash…`) need ms-codec 0.10.0 or later.**
   - crates.io stops at 0.9.0, and the toolkit pins 0.7.0.
   - `ms-codec-v0.10.1` is tagged in the public mnemonic-secret repo, and
     all its dependencies are on crates.io.
   - FOLLOWUP `toolkit-ms-codec-bump-bughunt-ms-fixes` already owes the bump.
8. **mk-codec's decoder changed in 0.5.1** [M1].
   - Its changelog: *"`decode_string` lowercases ASCII only and refuses a
     non-ASCII data part"*.
   - The toolkit is on 0.4.1, and lowercases the HRP with Unicode
     `to_lowercase` (`repair.rs:753`).
   - mk-cli uses 0.6.0. Neither 0.5.1 nor 0.6.0 is published.
9. **Hidden verbs meet the lints.**
   - `docs/manual/tests/lint.sh` reads verbs from each pinned binary's
     `Commands:` list and checks them both ways.
   - Toolkit CI pins md-cli v0.21.0, mk-cli v0.17.0 and ms-cli v0.21.0 by
     tag. It sets no `MT_BIN`, so the `mt` lines are skipped.
   - md's gui-schema skips subcommands by a name list. mk's and ms's iterate
     `get_subcommands()` unfiltered.
   - mnemonic-gui mirrors md, mk, ms and mnemonic. It has no mt schema.

## 2. Architecture: how `mnemonic repair` reaches mt1

The coordinator asked for a choice between two designs, judged on two
criteria: **offline single-binary use**, and **the bearer-output guards**.

- **In-process (L1).** `mt-cli` gains a `[lib]` target, and the toolkit calls
  `mt_cli::repair::run(req, io)`, the same code `mt repair` runs.
- **Exec (the reviewer's simpler option).** `mnemonic repair --mt1 …` runs the
  installed `mt`'s hidden `repair` as a named helper. Stdin, stdout and
  stderr are inherited, and the exit status passes through. A missing or
  failing named helper is 32 (R9), and a `--version` floor refuses an older
  `mt`.

| criterion | in-process | exec |
| --- | --- | --- |
| offline, one binary | **yes**: `mnemonic` alone repairs every format it takes | no: `mt` must be installed beside `mnemonic` |
| bearer output guards | mt's own code (same-file, world-readable, 0600 `--out`, 32/48), with the pre-main state passed in [I5] | mt's own process, **unchanged**: the child judges its own inherited fds |
| argv | the toolkit must refuse every bearer shape before clap [C2] (§4.2) | the same toolkit refusal; the child never sees argv material |
| the toolkit holds bearer bytes | yes, in its own process, while `run` reads them | no: they go from the inherited stdin straight to `mt` |
| `mt repair` can be removed later | yes | no: it is the permanent back end |
| cost | L1's refactor (library, per-call state, the probe's facts), one new git source, repro plumbing | a helper runner, a version floor and the 32 rule; no new dependency |
| self-name in mt's text | `mnemonic repair` (passed in) | `mt repair`, unless `mt` learns a hidden `--as-name` |

**Decision: in-process (L1).** The reasons:

1. **It is the ruling's end state.** Brian ruled that `repair` moves to the
   toolkit, and option A removes the per-format verbs. Exec keeps
   `mt repair` as a permanent hidden verb, which is option C's end state, not
   A's.
2. **The offline criterion favours one binary.** The reviewer says the next
   step needs `mt` anyway; that is only partly true. For a complete set, the
   1f notice itself says re-verifying a re-cut is circular, so no `mt verify`
   follows. Only a partial set needs `mt verify` later, on the whole set.
3. **Both designs keep mt's guards as code mt owns.** The in-process risk is
   the pre-main state [I5], and §2.1 closes it. Exec's real advantage is that
   the toolkit never holds bearer bytes. But the toolkit already reads ms1
   secrets in-process, under its zeroising and closed-stdout rules.

**The fallback is recorded.** If L1's refactor fails its review, T1 ships the
exec design instead (§12, A-exec). No other section changes, except that
`mt repair` is then never removed.

### 2.1 L1's library contract

`mt_cli::repair::run(req: &RepairRequest, io: &mut RepairIo) -> RepairOutcome`

- **`RepairRequest`** holds:
  - the parsed flags: `--in`, `--out`, `--elide-prefix`, `--group-size`,
    `--separator` and `--allow-world-readable`;
  - the material argv admitted, already stripped from argv;
  - `self_name`, either `"mt repair"` or `"mnemonic repair"`.
- **`RepairIo`** holds:
  - a stdin reader, and the stdout and stderr writers. The stdout writer is
    the raw locked stdout: the toolkit does **not** pass its `OutSink` [M-b];
  - whether stdout is a terminal or a file;
  - **`stdout_closed_at_start`** [I5]: from the caller's pre-main probe. This
    is the only probe fact. mt's binary has `out.rs`'s `.init_array` probe,
    and the toolkit has its `main.rs:25-50` probe;
  - **`read_only`** [M-c]: not a pre-main fact. The caller computes it from
    fd 1 with `fcntl(F_GETFL)` before anything is written. In the toolkit,
    `out_sink.rs`'s `fd1_read_only()` (lines 14-24) does this already, and mt
    keeps its `OnceLock` in the binary.
- **`RepairOutcome`** [M-b] is `{ code: u8, write_error: Option<io::Error> }`:
  - `code` is the full exit status, with 32 already added. The library
    applies mt's rules once, including ruling 2's exception for a repair that
    printed nothing, so it is never counted twice.
  - `write_error` is the first failed stdout write. Once it is set, the
    library writes nothing more to stdout.
  - **The caller prints the one write-failure line,** last on stderr:
    `mt: cannot write the output: …` in mt's binary, and `mnemonic: cannot
    write the output: …` in the toolkit. The library prints no such line, and
    the toolkit's `OutSink` sees no write for this call, so there is exactly
    one line and one 32. §8 item 2 tests this on `/dev/full`.
- **The `#[used]` `link_section` probe stays in mt's binary** (`main.rs`).
  The library holds no `link_section` static; §8.6 asserts it.
- **Exit bits and the write-error state become per-call values.** The
  statics stay only in the binary's adapter.
- **The write-failure line stays the last stderr line** [I7]. The caller
  prints it under its own name (above), after anything else, including the
  deprecation note (§7.1).
- **Every `pub` item is documented** [M10]: mt has `missing_docs = "warn"`,
  and clippy runs with `-D warnings`.
- **`mt repair`'s behaviour does not change,** apart from A3's classifier
  fix, which landed on #36 (`772d7cb`) before L1.

### 2.2 The exported classifier: `argv_carrier`'s contract at `772d7cb` [A3, M-e]

L1 makes these public unchanged, re-exported as `mt_cli::argv`:

- `pub fn argv_carrier(a: &str) -> Option<Carrier>`
- `pub enum Carrier { Transaction, Mt1, ElidedMt1 }`, marked
  `#[non_exhaustive]`. The toolkit's match treats an unknown variant as
  bearer.

**Its input is the raw argv token.** The caller does not normalise first, and
nothing is asserted about its shape. The `debug_assert` on a trimmed input
that r2 found at `validate.rs:994` is gone at `772d7cb`. The function does
this itself:

1. It splits `--flag=value` and keeps only the value (`split_flag_value`;
   only for a token starting `--` that contains `=`).
2. It removes every Unicode whitespace character and every `-` (`squash`).
   Case is kept.
3. **`Transaction`:** the squashed value starts with the PSBT base64 stem.
4. Otherwise it ASCII-lowercases, rewrites a leading `mtl` or `mti` to
   `mt1`, and splits at every `mt1`. The head and every body must be all
   bech32 (`qpzry9x8gf2tvdw0s3jn54khce6mua7l`). Then:
   - **`Mt1`:** some body has 37 or more symbols;
   - **`ElidedMt1`:** no `mt1` at all, and the head has 37 or more symbols
     and is not all hex;
   - `Mt1` also when such a head is followed by `mt1` pieces.
5. **`Transaction` again:** after an optional `0x`, 100 or more hex
   characters of even length.
6. Anything else is `None`.

**What follows from this contract for the toolkit:**
- One function on one raw token, so the two binaries cannot disagree about
  what a candidate is. The toolkit adds no normalisation of its own in front
  of it. Its other tests (ms1 below) normalise for themselves.
- Any md1, mk1 or ms1 string carries a `1`, which is outside bech32's data
  alphabet. So an intact card string is never `ElidedMt1`. A damaged one
  can be: `mdqq…` (the separator dropped) and `mdlqq…` (the `1` read as
  `l`) are both `ElidedMt1`. That is I-A, and §4.2 handles it.
- The toolkit acts on `Mt1` and `ElidedMt1` only. It takes no transaction on
  any verb, so `Transaction` is mt's business (mt §8.2f and §10.10) and the toolkit leaves
  it alone.

## 3. Scope per repo, base branch, PR stack

The ground rules:
- Nothing is pushed to a default branch. Every change is a PR on a
  `claude/project-thread-<id>` branch, and Brian merges after review.
- A stacked PR is retargeted once its base merges.
- Each PR passes its repo's gates and a whole-diff adversarial review.

| id | repo | PR | base | content |
| --- | --- | --- | --- | --- |
| P1 | mnemonic-engrave | design: repair moves to `mnemonic` | `claude/project-thread-ddw4xm` (#72) | the uniformity spec's §5b, §5c, §6f and §9a; the exit-code spec; `SPEC_mt_v0_1.md` 1f (verb ownership, and "pending an operator card" replaced by the ruling [M3]); the note's place in mt's stderr order [I7]; a FOLLOWUPS companion |
| P3 | mnemonic-toolkit | design: `SPEC_repair_move.md` and this plan | `master` (docs only) | R0 to 0C/0I before any code |
| L1 | mnemonic-transaction | the `mt_cli` library and its repair entry point | #36's branch, after A3's fix | §2.1; the spec copy re-synced from P1. Once merged, tag `mt-cli-v0.3.0` (mt-codec 0.3.0, since `decode_partial` is new public API) |
| L3 | mnemonic-secret | cut ms-codec **0.10.2** (the streaming `looks_like_ms1` from #49 [m3]) and publish it to crates.io | `master`, after #49 | **its own PR, only on Brian's explicit go** [M5]; §6 |
| T0 | mnemonic-toolkit | ms-codec 0.7 → 0.10.2 [m3] | `master`, after #228 | its own PR [M5]: the Preimage kind, vendored codex32, FOLLOWUP `toolkit-ms-codec-bump-bughunt-ms-fixes`, `cargo vendor` |
| T1 | mnemonic-toolkit | `mnemonic repair` takes mt1; the md/mk/ms gaps closed | **`master`**, once #227, #228, #231, #233 and T0 have merged [M4] | §4, §5 and §8; the manual and GUI manual in the same PR (the lint checks both ways); the repro scripts; `vendor/`; mt pinned to L1's tag |
| H-md | descriptor-mnemonic | `md repair` hidden, with the note | `claude/project-thread-o57s2k` (#77) | §7; gui-schema skips hidden subcommands |
| H-mk | mnemonic-key | `mk repair` hidden, with the note | `claude/project-thread-o57s2k` (#44) | the same |
| H-ms | mnemonic-secret | `ms repair` hidden, with the note | `claude/project-thread-o57s2k` (#49) | the same; after T1 has shipped reading hashlock plates |
| H-mt | mnemonic-transaction | `mt repair` hidden, with the note | L1's branch | the same; refusals.toml rows |
| T2 | mnemonic-toolkit | manual: the per-format repair verbs are hidden | `master`, after T1 and the hidden releases | the `manual.yml` pins move to the H-md, H-mk and H-ms tags; `cli-subcommands.list` drops `md`, `mk`, `ms` and `mt repair` here, not in T1 [I6]; the chapters |
| G1 | mnemonic-gui | mirror the move | `claude/project-thread-o57s2k` (#59) | §9; coordinated with #64 |
| R* | md, mk, ms, mt | removal, in a later release | their default branches by then | §7.4 |

Until its bases merge, T1 is drafted on an integration branch that merges
their heads. It is never offered for merge from that branch [M4].

`mr` is not in the stack (A2). `45-mr.md`, the `mr repair` line of
`cli-subcommands.list`, and `ci/toolkit-manual.rev` stay as they are.

Open PRs to rebase past: toolkit #229, #230 and #232; mt #34 and #35; md #78
and #79; ms #50, #51 and #52; gui #60, #61, #63 and #64.

## 4. The `mnemonic repair` surface

```
mnemonic repair [STRING|-]... [--ms1 [MS1|-|@env:VAR]] [--mk1 <MK1|->]...
                [--md1 <MD1|->]... [--mt1] [--in FILE] [--json]
                [--max-indel N] [--max-subst E]
                [--out FILE] [--elide-prefix] [--group-size N] [--separator S]
                [--allow-world-readable]
        (globals: --allow-argv-secret, --no-auto-repair)
```

**`--mt1` is a plain switch** [I-B] (clap `ArgAction::SetTrue`, no value).
It says "the input is an mt1 set". The set is read from `--in FILE`, else
from stdin. The bare `-` positional is the existing stdin marker, and is
allowed with it. Because the flag takes no value, clap has nothing after it
to echo.

**Scope** [M8, M-a]:
- `--in`, the bare `-` positional, `--out` and `--mt1` are on `repair` only.
  The new fields live on `RepairArgs`; `CardArgs` keeps its present fields
  for `inspect` and `verify-bundle`.
- The argv value-shape layer (§4.2) runs before clap, so it covers every
  verb. Four verbs route positionals by HRP through `classify_hrp_prefix`,
  and each changes [M-a]. The callers, by grep at `89b58a98`:
  - `repair` (`repair.rs:311-327`);
  - `inspect` (`cmd/inspect.rs:70`, through `CardArgs`);
  - `verify-bundle` (`cmd/verify_bundle.rs:250` `extra_strings`, routed at
    `:2296`);
  - `xpub-search` (`cmd/xpub_search/seed_intake.rs:131`). Its one positional
    is **documented as an ms1 card** today.
- For each of the four verbs, the CHANGELOG, `41-mnemonic.md` and the GUI
  manual gain an entry. It says that a positional ms1 now gives 8, an mt1 one
  gives 8, and `UnknownHrp` no longer echoes. §5.2 ms-6 has the detail.
- **No shipped GUI sends a positional to these verbs** [M-a]. At gui `master`
  `f901421`, only `decode-address` and `word-card` declare positionals in
  `src/schema/mnemonic.rs` (`:4646`, `:4835`). Every other toolkit verb is
  `NO_POSITIONALS`, with the stated policy (`:2935-2939`) that power users
  type positionals by hand. G1 confirms the same at each GUI release tag
  still supported, by reading that file at the tag. A GUI that sent one
  would be refused by a newer toolkit, and the GUI's version check would not
  catch it, since it refuses only binaries older than its pin.

### 4.1 Input rules, judged in this order

| rule | decision | exit |
| --- | --- | --- |
| argv value shapes (§4.2) | a bearer `mt1` shape or a secret `ms1` shape anywhere in argv, as a positional or a flag value, is refused before clap, echoing nothing | 8 |
| `--mt1=<anything>` [I-B] | refused before clap, whatever the value (`-` included), echoing nothing: position and length only, channel `--mt1 < FILE` or `--mt1 --in FILE` | 8 |
| `--mt1` with a positional other than one bare `-` [I-B] | refused, whatever its shape or length, echoing nothing. It is judged before the 64 row below, because a short literal after `--mt1` (an elided final chunk, a truncated paste, one unquoted group, §4.3) is probably bearer. **What counts as a positional** [m1]: see "Finding positionals before clap" below. **Wording** [m2]: the refusal does not assert bearer. It reads *"a value was given on the command line with `--mt1` (argument N, L characters); `--mt1` reads only `--in FILE` or stdin"*. The bearer sentence and the purge block are added only when `argv_carrier` classifies the token, or §4.2 item 8 does. So `mnemonic repair --mt1 md1…` gives 8 with the plain sentence and no purge block | 8 |
| `--mt1` with any other kind on the command line (a typed `--md1`, `--mk1` or `--ms1`, `--json`, `--max-indel`, `--max-subst`) | mt1 is alone in a call, because its stdout is the strings themselves | 64 |
| where `--mt1` reads | the set is read from `--in FILE`, else from stdin (the bare `-` changes nothing), with mt's reader: split first, strip, transliterate, de-elide (§1.1e). `-` with `--in` meets mt's own guard. Material admitted under `--allow-argv-secret` becomes the set (§4.2 item 6) | as mt |
| the mt layout and gate flags (`--elide-prefix`, `--group-size`, `--separator`, `--allow-world-readable`) without `--mt1` | they describe mt's output only | 64 |
| a `--separator` that is not whitespace, or holds a newline | mt's guard, judged before any read | 64 |
| `--out` without `--ms1` or `--mt1` on the command line | `--out` writes only repaired secret or bearer strings | 64 |
| `--out` is stdout, or is the input file (mt §8.2i, ms bh-ms-I1) | judged before any read | 8 |
| stdout is a world-readable file under `--mt1`, without `--allow-world-readable` | mt §8.2h, judged before any read | 8 |
| the `--ms1` value | `-` (stdin); `@env:VAR` (new, FOLLOWUP `toolkit-repair-inspect-ms1-env-sentinel`); or omitted, to read from `--in`. A literal is argv material | a literal is 8 |
| `--in FILE` (new, CLI-13) | without `--mt1`: md1, mk1 and ms1 strings, one per line, routed by HRP. It can be combined with typed strings, as `mk repair` allows. A line that begins `mt1`, or one that cannot be routed, is refused by line number and length, never by its text [C2]. **A path that cannot be opened** [m4]: the toolkit's "cannot read" error names the path only when `argv_carrier` returns `None` for it. Otherwise (an `ElidedMt1` value, since `Mt1` was already refused by §4.2 item 2) it gives *"the `--in` value (argument N, L characters) could not be opened"*, the §4.2 item 3 hint and the purge block. Under `--mt1` the read goes through mt's reader, whose text M11 fixed at A3; the §8 row covers both | 2; 32 for an unreadable file, as now |
| a bare `-` positional (new, as `md` and `mk` take it) | stdin lines, routed the same way; at most one stdin reader per call | 64 for two readers |

**Finding positionals before clap** [m1]. The rules above that mention
positionals, and §4.2 items 3 and 8, run before clap. They therefore need to
know which tokens are flag values, without parsing.
- The scan walks argv once against the metadata of `Cli::command()`: the
  subcommand found by name, then each `Arg`'s long and short names, its
  `get_action()` and `get_num_args()`. It is read only; nothing is parsed,
  and no clap error can be raised by the scan.
- A flag whose action takes values (`Set`, `Append`) consumes its value: the
  next token, or the `=` part of `--flag=value`. With `num_args` of `1..`
  (`verify-bundle --md1`), it consumes tokens up to the next one starting
  `-` that names a known flag. `SetTrue`, `Count` and `--mt1` consume
  nothing.
- A bare `-` is a positional (the stdin marker). An unknown `--x` consumes
  nothing and is left to clap, whose error text is already covered by the
  §4.2 item 3 redaction.
- **`--` is honoured.** Every token after it is a positional, whatever it
  looks like.
- A test asserts that the scan agrees with clap's own `get_many` result on
  every row of §8 items 2 and 2a, so the two cannot drift. The global flags
  (`--allow-argv-secret`, `--no-auto-repair`) come from the root command.
- Rows: `mnemonic repair --mt1 --group-size 4 < f`, `--mt1 --separator ' ' <
  f`, `--mt1 --in f` and `--mt1 -- -` read normally. `--mt1 -- md1…` gives
  8 with the plain sentence (m2).

### 4.2 Bearer and secret intake: at least as strict as fixed mt [C2]

The toolkit gains the value-shape layer it lacks. It runs in `argv_guard`
before clap, on every token after argv[0], positional or flag value.

1. **No toolkit-side normalisation in front of mt's classifier** [M-e]. Each
   test normalises for itself: `argv_carrier` as §2.2 states, and the ms1
   test as item 4 states. Both see the same raw token, including the value
   of a `--flag=value` token.
2. **mt1 strings are bearer, on every verb.** `argv_carrier` returning `Mt1`
   gives 8. No toolkit verb takes mt1 on argv, so nothing legitimate is
   refused. The toolkit and `mt` call the same function (§2.2), so they
   refuse the same set.
3. **The elided-chunk shape is not refused in the toolkit** [I-A]. If
   `argv_carrier` returns `ElidedMt1`, the token goes on as usual: a
   positional to HRP routing, a typed `--md1` or `--mk1` value to its own
   path. Then:
   - a positional gets `UnknownHrp` (2), which echoes nothing (item 7), plus
     **one hint line**: *"if this is an elided `mt1` chunk, it is bearer and
     is now in your shell history: purge it (recipe below) and use `mnemonic
     repair --mt1 < FILE`; if it is a damaged md1 or mk1 string whose `1`
     was lost or read as `l`, pass it as `--md1 -` or `--mk1 -` with
     `--max-indel 1`"*. The history-purge block follows, naming `mnemonic
     <verb>`;
   - a typed `--md1`/`--mk1` value reaches `resolve_groups` exactly as
     today. Under `--max-indel ≥ 1` it reaches `repair_card`'s indel search
     (`repair.rs:269-295`). Without it, `validate_flag_hrp` refuses it (2),
     and **its text changes** [I-C]:
     - **Today it echoes the value.** `validate_flag_hrp`
       (`repair.rs:188-197`) takes `got` as the text before the last `1`, or
       the **whole lowercased value** when there is none, and
       `HrpMismatch`'s `Display` (`error.rs:934-938`) prints `--md1 expects
       a value with HRP 'md', got '<got>'`. An `ElidedMt1` token has no `1`
       by definition, so `--md1 <chunk>` echoes the whole bearer chunk. This
       happens on `repair`, `inspect` and `verify-bundle`, the three verbs
       that call it (`xpub-search`'s `--ms1-stdin` call reads stdin, not
       argv, and gets the same rule).
     - **After T1,** `HrpMismatch` prints `got '<prefix>'` only when the
       value contains a `1` and the part before the last `1` is at most 4
       characters (for example `got 'mk'`, or `got 'ms'` for a value typed
       on the wrong flag). In every other case it prints *"--md1 expects a
       value with HRP 'md'; argument N (L characters) has no recognisable
       HRP"*, the item 3 hint, and, when `argv_carrier` says `ElidedMt1`,
       the purge block. No characters of the value are printed.
     - The 4-character limit admits every HRP in the constellation (`md`,
       `mk`, `ms`, `mt`, `mr`) and `bc`/`tb`. A longer "prefix" is data, not
       an HRP, and it is not echoed;
   - on a verb that routes nothing by HRP, a clap error that would echo an
     `ElidedMt1` token is replaced by the toolkit's own 64. That message
     gives the position and length, the same hint, and no characters.

   **Why drop the rule rather than exempt `md`/`mk` heads.**
   - mt can afford the shape rule because mt takes no material on argv at
     all. The toolkit takes public card strings by position and by flag, and
     the shapes overlap exactly. The bech32 alphabet holds `m`, `d`, `k`,
     `s` and `l` but no `1`, so `mdqq…`, `mdlqq…`, `mkqq…` and `mklqq…` are
     the two commonest prefix errors on engraved steel. Recovering them is
     what the toolkit's indel search is for.
   - An exemption list (`md`/`mk` heads exempt, `ms` heads refused as
     secret, under `--max-indel` never) is a second classifier beside mt's.
     It drifts the way §2.2 exists to prevent, and it still misdirects a
     damaged card whose first letters are also damaged.
   - The refusal bought nothing for echo safety. `repair`'s positional takes
     any value, `UnknownHrp` echoes nothing (item 7), `HrpMismatch` echoes
     only a short HRP [I-C], the `--in` error names no classified path
     [m4], and the clap-error case is redacted above.
   - What it did buy was the history warning, and the hint gives that
     without refusing a recoverable card.
   - Since `--mt1` takes no value [I-B], no mt1 set can enter the toolkit
     through argv anyway, except as admitted material under the override.
     An elided chunk on the command line is always a mistake that has
     already reached history, and a refusal cannot undo it.
4. **ms1 strings are secret** [I1, M-a]. A token for which
   `ms_codec::hashlock::looks_like_ms1` is true gives 8, with channel
   `--ms1 -`, positionals included. The test runs on the token and, as ms's
   `argv_candidates` does, on each `=`-split part.
   - This is **ms's own predicate**, in its **streaming form** [m3]: the one
     on mnemonic-secret `claude/project-thread-o57s2k` (`ba72a5c`, #49,
     `hashlock.rs:344-366`). It trims, strips whitespace, `-` and `,`,
     ASCII-lowercases each character as it streams, and needs `ms1`, then
     bech32 only, and **48 or more characters**: `MIN_MS1_LEN`, BIP-93's
     shortest codex32 string.
   - **Why the streaming form.** At the tag `ms-codec-v0.10.1`
     (`hashlock.rs:343`) the predicate builds a lowercased `String` copy and
     never wipes it. The toolkit runs it on every argv token, ms1 secrets
     and phrases included, so a copy per token would leave secret bytes in
     freed memory. The streaming form allocates nothing.
   - So a label such as `ms1` or `ms1x`, or a filename like
     `ms1-2026-08-23-backup.txt`, is not refused.
   - The toolkit reaches the predicate through T0's bump to **ms-codec
     0.10.2**, cut after #49 merges so that it carries the streaming form
     (§6). T1 already follows T0. Under §6's "neither route", T1 carries a
     copy of the **streaming** function (its 20 lines from `ba72a5c`), with
     a test pinning it equal to ms's on ms's own rows, and a test that it
     allocates nothing (a counting global allocator in the test binary).
   - It replaces the toolkit's positional-ms1 warning (`repair.rs:311-315`),
     and `xpub-search`'s positional ms1 intake (§4 Scope).
5. **Refusals echo nothing.** A refusal names the token's position and
   length, the channel (`--mt1 < FILE` or `--ms1 -`), and a purge recipe
   that names the command that actually leaked (`mnemonic <verb>`) [M6]. The
   recipe is `mnemonic_io_lib::remedy::history_purge_block`, which mt uses,
   printed verbatim.
6. **Admitted material never reaches clap: mt1 and ms1 shapes only** [M-d].
   - Under `--allow-argv-secret`, the tokens of item 2 (`Mt1`, and any
     `ElidedMt1` on a call that has `--mt1`) and of item 4 are stripped from
     the argv clap sees, and routed as input, as mt's `argv_intake` does.
     For `--mt1` they become the set's lines, in order (mt's
     `admitted_form`); for ms1, the one string.
   - **Admitted mt1 material on a call without `--mt1`** gives 64 ("mt1
     material was admitted, but `--mt1` was not given"). It is never routed
     as another kind.
   - **The existing flag-keyed secrets** (`--phrase`, `--passphrase` and
     the rest) **keep today's `Admitted` behaviour**: the value stays in the
     argv clap parses. Moving them would change every verb that takes them,
     and that is out of scope. It is filed as a toolkit FOLLOWUP,
     `argv-admitted-flag-secrets-reach-clap`.
7. **`UnknownHrp` echoes nothing** [C2] on all four HRP-routing verbs
   (§4 Scope). It gives only position and length, for argv, stdin and
   `--in` lines alike.
8. **An `mt1` prefix is bearer at any length in HRP routing** (§4.3). On the
   four HRP-routing verbs, `classify_hrp_prefix` gains an mt kind. A
   positional that, squashed and lowercased, starts `mt1`, `mtl` or `mti`
   and continues in bech32 is refused with 8, whatever its length, with the
   purge block. On these verbs the HRP router does that work, so it need not
   wait for item 2's 37-symbol rule. Their positionals are cards only, and
   no card begins `mt`.

### 4.3 FOLLOWUP `mt-argv-unquoted-groups`: does the toolkit inherit it?

mt's open FOLLOWUP (filed 2026-11-28, grade M): a grouped string typed
**unquoted**, such as `mt repair mt1p 9h8j qq9q …`, arrives as one argv token
per group. No single token has 37 or more symbols, so §8.2f does not fire. The
set sits in shell history with no purge recipe, and clap echoes the first
stray group (4 symbols, not the bearer string).

**The toolkit does not inherit it on `repair`, or on the other three
HRP-routing verbs.**
- `mnemonic repair --mt1 mt1p 9h8j …`: every group is a positional after
  `--mt1`, so §4.1 refuses it (8) before anything is read. Nothing is
  echoed, and the purge block matches the whole `mnemonic repair` line.
- `mnemonic repair mt1p 9h8j …` (no `--mt1`): the first group `mt1p` is
  refused by §4.2 item 8 (8, any length), with the same purge block. Strings
  2 to n of an elided set, typed unquoted, sit on the same line and are
  purged with it.
- Under `--allow-argv-secret` the short groups are not admitted, because
  `argv_carrier` says `None`. So the same refusal applies. The toolkit
  refuses rather than reassembling a set from loose tokens.
- **The residue:** strings 2 to n of an elided set typed unquoted *alone*,
  with no first string. Each group is a short all-bech32 positional. It
  gets `UnknownHrp` (2), echoing nothing, but no purge block, since a
  4-symbol token cannot be told from noise.

**It inherits the residue on the verbs that route nothing by HRP**
(`bundle`, `export-wallet` and the rest). There, `mnemonic bundle mt1p 9h8j`
gets clap's `unexpected argument 'mt1p'`. That echoes one group, not the
string, as in mt, and the set stays in history with no recipe.

The toolkit files a companion FOLLOWUP, `toolkit-argv-unquoted-groups`,
citing mt's. It closes when mt picks its run-of-tokens rule (mr's
`jfm_repair_unquoted_groups_named` is the precedent named), and L1 exports
that rule beside `argv_carrier`, so the binaries do not drift. It does not
block T1.

## 5. Output, exit codes and differences

### 5.1 mt1

`mnemonic repair --mt1` produces exactly `mt repair`'s stdout, stderr and exit
status. That covers decision 1f's rows R0-R10, the duplicate rule, ruling 2's
exception for repair, and 48 or 32 on a failed write.

**The only text that changes is the self-name** [M6], and the harness lists
each place:
- the notice's lead, which becomes `mnemonic repair: CORRECTED — …`;
- the verb in refusals;
- the write-failure prefix, `mnemonic:` in place of `mt:`.

**What stays as mt wrote it:**
- mt's other self-references stay: "mt read …", "mt discarded …", "mt could
  not read …", "mt reads from a FILE or STDIN only". They describe the mt
  reader that did the work.
- References to `mt verify` and `mt encode` stay.
- The toolkit adds no output-class advisory to an mt1 run, since mt's bearer
  warning is the warning.

### 5.2 Differences, each decided

| # | verb | difference today | decision |
| --- | --- | --- | --- |
| mt-1 | mt | the self-name | substituted (§5.1); normalised in the parity harness |
| mt-2 | mt | `mt repair [--in PATH \| -]` | `mnemonic repair --mt1 [--in PATH \| -]`; `--mt1` is a switch [I-B] |
| mt-3 | mt | the argv guard and its override routing | §4.2 items 2 and 6, using mt's `argv_carrier`. The toolkit does **not** refuse the `ElidedMt1` shape [I-A]: that is a stated difference from `mt` (which refuses it, 8), because the toolkit takes card strings on argv and `mt` takes none. The toolkit is stricter instead on any value after `--mt1` (§4.1) and on an `mt1` prefix of any length (§4.2 item 8). The parity harness's argv grid lists the rows where the two binaries differ by design |
| mt-7 | mt | an unquoted grouped set (§4.3) | `mt` echoes the first group (64) under FOLLOWUP `mt-argv-unquoted-groups`; the toolkit refuses it (8) with the purge block on the HRP-routing verbs. Listed as a by-design difference until mt's rule lands |
| mt-4 | mt | no `--json`, `--quiet`, `--transaction`, `--bitcoin-cli` or `--offline` | the same 64; `--max-indel`, `--max-subst` and other kinds with `--mt1` are 64 too |
| mt-5 | toolkit | the output-class advisory | not printed for mt1 |
| mt-6 | mt | a closed stdout, `/dev/full`, a read-only fd 1 | identical, through `stdout_closed_at_start` and `read_only` [I5] |
| ms-1 | ms | `--in FILE` and `--out FILE` (0600 via `write_private`, not written at 22) | added for ms1, with ms's guards |
| ms-2 | ms | hashlock preimage plates: `ms` gives 0 or 20; the toolkit gives 2 today | T0 bumps ms-codec, then T1 repairs them. H-ms waits for that (§6) |
| ms-3 | ms | `ms` reads one ms1 from a file or stdin with all whitespace stripped, so a wrapped card joins; the toolkit reads one string per line | the ruled rule of FOLLOWUP `toolkit-repair-ms1-stdin-second-line-ignored`: join only when no single line has a valid ms1 length and the joined text does |
| ms-4 | ms | `--ms1 @env:VAR` | added |
| ms-5 | ms | stdin at a terminal is not echoed | the toolkit's `--ms1 -` and `--mt1 -` are checked and made the same |
| ms-6 | both | **positional ms1: the toolkit warns and prints it; `ms` refuses it (8)** [I1] | refused with 8 (§4.2 item 4, ms's own predicate, 48-character minimum). **A behaviour change on four verbs** [M-a]: `mnemonic repair ms1…`, `inspect ms1…` and `verify-bundle ms1…` go from their present exits to 8, and `xpub-search ms1…`, whose documented intake this is, gives 8 with the channel `--ms1-stdin`. Each verb gets entries in the CHANGELOG, the manual (`41-mnemonic.md`) and the GUI manual. No shipped GUI sends one (§4 Scope) |
| ms-7 | ms | **separators and Unicode** [M-f], checked at ms `1f8de48` and tag `ms-codec-v0.10.1`: `ms` strips **every Unicode whitespace character, `-` and `,`** on intake (`format.rs:9` `is_display_separator`, `parse.rs:167`); it ASCII-lowercases, and transliterates nothing; a non-ASCII character that is left reaches codex32's decoder, which refuses it | the toolkit's ms1 intake strips the same set (`is_display_separator`, all Unicode whitespace including U+00A0 and U+2028), then refuses any remaining non-ASCII character before decoding (mk-3). So a card grouped with NBSP or commas is accepted, as by `ms`, and U+212A in the HRP is refused, as by `ms`. The harness compares the exit and the error class, not the decoder's wording |
| md-1 | md | `--in FILE` and the positional `-` | added |
| md-2 | md | the stderr prefix `md: repair:` | the toolkit keeps `repair:`; normalised |
| md-3 | toolkit | the output-class advisory for md1 and mk1 | kept (toolkit-only stderr); normalised |
| md-4 | md, mk | their JSON has no `verdict` | the toolkit's has it (additive); compared with `verdict` removed |
| mk-1 | mk | `--in` combined with positionals | allowed in the toolkit too |
| mk-2 | mk | a `--json` failure prints an error envelope on stdout | the toolkit prints nothing on stdout on failure, as `md` and `ms` do (decision 6). Recorded in mk's CHANGELOG with the note. Ruling 10 leaves the JSON `kind` names to mnemonic-io-lib |
| mk-3 | both | **decoder skew** [M1]: mk-codec 0.5.1 (and mk-cli's 0.6.0) lowercases ASCII only and refuses a non-ASCII data part; the toolkit's 0.4.1 path lowercases with Unicode `to_lowercase` | after each format's own separator stripping (ms-7 for ms1), the toolkit refuses any non-ASCII character in an mk1, md1 or ms1 string before decoding, as `mk` does and as `ms`'s decoder does (ms-7). Vectors in §8, e.g. U+212A KELVIN SIGN in the HRP, and a non-ASCII data part |
| all | toolkit | `--max-indel` and `--max-subst` exist only here | a superset for md1, mk1 and ms1; refused (64) with `--mt1` |

**Exit statuses are not identical by construction** [M2]:
- Ruling 3's uniform list is `md`, `mk`, `ms`, `mr` and the toolkit; `mt`
  follows decision 1f's own table.
- ms-2 and ms-6 are live differences today, closed by T0 and T1.
- So the proof is the parity harness (§8.1), not this table.

**Help.** `mnemonic repair --help` ends with the bits line that R11 owes for
`mnemonic` (2, 4, 8, 16, 32, 64). It is kept exact, because the GUI detects
the exit-code scheme from its help legend.

## 6. ms hashlock plates and ms-codec 0.10

`ms repair` cannot be hidden until `mnemonic repair` reads `ms10hash…`
plates. That needs ms-codec 0.10.0 or later in the toolkit (§1, fact 7).

**Recommended: cut ms-codec 0.10.2 and publish it to crates.io (L3), then
bump the toolkit in its own PR (T0).** It must be 0.10.2, not 0.10.1 [m3]:
the version bump is cut after #49 merges, so that the published crate carries
the streaming, non-allocating `hashlock::looks_like_ms1` that §4.2 item 4
needs. `o57s2k` still says `version = "0.10.1"`, so L3 makes the bump and a
CHANGELOG entry.
- It keeps the toolkit's ms-codec pin on the registry, as now, and adds no
  git source to the repro plumbing.
- Every dependency of 0.10.1 is already published, and #49 adds none.
- **A crates.io publish cannot be undone.** A version can be yanked, never
  deleted or replaced. That makes it a release in the risk set, so L3 is
  **its own PR, opened only on Brian's explicit go**, and it names the
  publish step. Nothing in this plan publishes on its own.

**Alternative: pin ms-codec by a git tag `ms-codec-v0.10.2`**, cut on
mnemonic-secret after #49 (the repo is public). Not `ms-codec-v0.10.1`,
which has the copying predicate [m3]. It can be undone, but it adds a third git source to
`vendor-git-sources.txt` and the repro scripts, and the toolkit would later
move back to the registry.

**If neither route is approved,** H-ms waits and `ms repair` stays visible.
md, mk and mt hide on schedule.

## 7. The hidden per-format verbs

### 7.1 Behaviour (H-md, H-mk, H-ms, H-mt)

- **Hidden from listings.** `repair` gets clap's `hide = true`, so it leaves
  the root `--help` `Commands:` list, `gen-man`'s index and `gui-schema`.
  Every gui-schema emitter skips `is_hide_set()` subcommands: mk and ms
  iterate unfiltered today, and md's name list stays as it is.
- **Still works as before.** `<tool> repair` keeps its flags, stdout and exit
  status. `<tool> repair --help` still prints, with this first line:
  `Deprecated: use \`mnemonic repair\` (it takes the same <hrp> strings).`
- **One note on stderr,** once the verb has parsed, on success and refusal
  alike:
  `note: \`md repair\` is deprecated and will be removed in a later release; use \`mnemonic repair\`, which takes the same md1 strings and exits the same way.`
  - For `mt` it reads "…use `mnemonic repair --mt1`, which reads the same
    input…"; for `ms`, "…use `mnemonic repair --ms1 -`…".
  - It names a verb only. It never rebuilds argv.
- **Where the note goes** [I7]: last on stderr, unless a tool's contract
  already puts another line last. In that case the other line stays last and
  the note comes just before it.
  - **mt:** the write-failure line stays last (`out.rs` S1,
    `bh1119_mt_output_writes.rs`). 1f's rule that its notice leads stderr
    also holds, because the note never comes first.
  - **ms:** its lost-output line stays last (`ms: cannot write the output:
    …`, for example exit 52).
  - **md, mk:** no last-line contract was found, so the note is last.
- **The note never changes the exit status.** A failed write of the note adds
  nothing. A clap usage error prints clap's error alone (64).
- **Tests change deliberately, not silently.**
  - Each H-PR adds a test helper that strips the note line and asserts its
    position. The existing repair tests go through that helper.
  - mt's write-failure tests keep their `lines().last()` assertions as they
    are, since the note comes before that line.
  - P1 records the order in mt's spec text (§8.2h and 1f), and refusals.toml
    gains rows for the note.
- This is the alias pattern from `CLI-Consistency-2026-11-25.md`
  ("Compatibility", items 1-3), applied to a verb.

### 7.2 The target must exist first

The note names a verb that has to exist, so no H-PR is offered for merge
until a toolkit **release** carries T1. H-ms also waits on T0.

### 7.3 Pointer texts in other verbs (Q1)

Other verbs' remedies name each tool's own repair: `mk`'s "`mk repair` corrects
substitutions", mt's "`mt repair`" remedies, and ms's equivalents.

**Recommended:** they switch to `mnemonic repair` at removal, not at hiding.
The note is then the only new printed command in the hide release.

### 7.4 Removal (Q4)

**When:** in each tool's first minor release after its hide release, and only
once all of these have shipped:
- T1, T2 and G1;
- a GUI release on those pins;
- engrave's `demo/sh2/rehearse.sh`, moved off `md repair`.

**What removal does:**
- removes the verb, its tests, and its traces in gui-schema and the manual;
- switches the pointer texts (§7.3);
- greps every repo for the removed verb in scripts, installers
  (`scripts/install.sh`), demos, READMEs, mnemonic-gui's `exit_badge.rs`
  repair case, and the `CLI-Consistency-2026-11-25.md` copies [M14].

**After removal:** the toolkit's md1, mk1 and ms1 engine is the only one, and
mt's repair code lives on in `mt_cli` as the toolkit's back end.

## 8. Tests (public vectors only)

**Vectors** come from public sources only: md-codec's, mk-codec's and
ms-codec's corpora; BIP-93's published codex32 vectors; ms's
`hashlock-v0.8.json`; and `mt-codec/src/test_vectors/mt1_v1.json`. No seed of
a real wallet appears.

**Damage is applied deterministically:**
- k symbols substituted at fixed positions, for k = 0 to 5;
- one character added, or one dropped;
- a chunk dropped, or duplicated (clean and damaged);
- two sets mixed together;
- non-zero padding;
- an elided set, and transliterable characters;
- Unicode case-folding and non-ASCII characters [M1].

1. **The parity harness** (toolkit `tests/cli_repair_parity.rs`, `#[ignore]`).
   - A CI job, `repair-parity`, installs pinned `md`, `mk` and `ms` by tag (as
     `manual.yml` does) and `mt` at L1's tag.
   - For every vector and damage, it runs `<tool> repair …` and the mapped
     `mnemonic repair …`.
   - **Compared exactly:** the exit code, and stdout (text and `--json`, with
     `verdict` removed for md and mk).
   - **stderr is compared after exactly these normalisations** [M6]:
     - the self-name (`mt repair` → `mnemonic repair`, and the `ms`, `md` and
       `mk` verb names);
     - error and write-failure prefixes (`md: repair:`, `ms:` and `mt:`
       against `repair:`, `error:` and `mnemonic:`);
     - the argv-refusal text and its purge recipe, since each names its own
       binary;
     - the deprecation note line;
     - the toolkit's output-class advisory lines.
   - Any other difference fails the test. The list is §5.1 and §5.2, so the
     harness and the plan cannot drift apart.
   - It runs against the binaries before hiding (T1) and after (the H-PRs);
     after hiding it also checks the note's position (§7.1).
2. **mt1 rows, in-process** (`tests/cli_repair_mt1.rs`).
   - Every 1f row, R0 to R10, ported from mt's `tests/repair.rs`.
   - **The argv grid, on both binaries** [C2]:
     - the forms: plain; grouped, with each allowed separator; uppercase;
       `=`-joined; an elided body; and `--in "<string>"`;
     - each form also under `--allow-argv-secret`;
     - expected: 8 with nothing echoed, or a correct repair for admitted
       material. Never clap's `invalid value`. Where the two binaries differ
       by design (§5.2 mt-3, mt-7), each row states both expectations;
   - **the `--mt1` value rows** [I-B]: `--mt1 <a short elided final chunk>`
     (18 to 36 symbols), `--mt1 <a truncated paste>`, `--mt1=<value>` and
     `--mt1=-`, each giving 8 with no character of the value on stderr;
     `--mt1 -` and `--mt1 --in FILE` reading normally;
   - **the unquoted-group rows** (§4.3): `repair --mt1 mt1p 9h8j …` and
     `repair mt1p 9h8j …` give 8 with the purge block; `bundle mt1p` records
     the inherited residue (clap's echo of one group), so that mt's rule,
     when it lands, turns that row red on purpose;
   - §4.1's exit-64 rows, including admitted mt1 material without `--mt1`
     [M-d]; `--out` (0600, overwrite); same-file; world-readable.
   - **A closed or odd stdout** [I5]: `>&-`, `1</dev/null` and `>/dev/full`
     give 32, or 48 when a correction was printed.
   - **One write-failure line** [M-b]: on `>/dev/full`, stderr holds exactly
     one `cannot write the output` line, last, on both binaries. The exit
     carries 32 once.
   - **`read_only` is measured before the first write** [M-c]: on
     `1</dev/null`, no stdout byte is attempted before the refusal.
2a. **md1 and mk1 prefix damage under the elided shape** [I-A].
   - `mnemonic repair mdqq…` and `mnemonic repair mdlqq…` (an md1 vector
     with its `1` dropped, or read as `l`): 2 (`UnknownHrp`), nothing
     echoed, the hint line and the purge block. They are never 8, and the
     channel `--mt1` appears only inside the hint's conditional.
   - `mnemonic repair --mk1 mkqq… --max-indel 1` and `--md1 mdlqq…
     --max-indel 1`: corrected (16), exactly as at `89b58a98`. Checked
     against a run of the pre-T1 binary, so that T1 cannot regress the
     indel path.
   - The same tokens on `inspect` give 2 with no echo.
   - **The `HrpMismatch` rows** [I-C]: `--md1 <an elided chunk of the public
     `mt1_v1.json` vector>` and `--mk1 <the same>`, without `--max-indel`,
     give 2 and print no character of the value, with the hint and the
     purge block, on `repair`, `inspect` and `verify-bundle`. `--md1
     mk1qq…` still prints `got 'mk'`. `--md1 <a 40-character value with a
     `1` at position 30>` prints no `got`.
   - **The `--in` rows** [m4]: `repair --in <an elided chunk>` and
     `--in=<an elided chunk>`, with and without `--mt1`, give the
     unreadable-file exit with no character of the value on stderr.
     `--in ./no-such-file` still names its path.
   - **The scan rows** [m1, m2]: §4.1's "Finding positionals before clap"
     rows, and the scan-agrees-with-clap test.
3. **ms1 and the closed gaps.**
   - A positional ms1 gives 8 on `repair`, `inspect`, `verify-bundle` and
     `xpub-search` [I1, M-a]. `ms1`, `ms1x` and `ms1-2026-08-23-backup.txt`
     are not refused (the 48-character minimum, and the charset).
   - ms-7: an ms1 grouped with U+00A0, `-` or `,` repairs as `ms` repairs
     it; a non-ASCII letter left after stripping is refused, as by `ms`.
   - `--in`; the positional `-`; `--ms1 @env:VAR`.
   - `--ms1 --out`: written 0600; not written at 22; an `--out` that is
     stdout gives 8.
   - The wrapped-ms1 join rule.
   - A hashlock preimage plate: 0, or 20 when corrected.
   - No echo at a terminal.
   - `UnknownHrp` echoing nothing [C2].
4. **mk1 and md1.** U+212A in the HRP, and a non-ASCII data part, are refused,
   as `mk` refuses them [M1].
5. **The per-format repos (each H-PR).**
   - The hidden verb runs, and exits as it did before.
   - The note is in its §7.1 position.
   - `repair` is absent from `--help` and from `gui-schema`, and `repair
     --help` still works.
   - mt's `scripts/check-refusal-coverage.sh` passes.
6. **mt's library (L1).**
   - `tests/repair.rs` and `journeys.sh` stay GREEN. A3's classifier rows are
     written RED first, on #36.
   - Two `repair::run` calls in one process share no exit state.
   - `argv_carrier` and `Carrier` are exported unchanged: mt's own §8.2f
     rows run against the re-exported path, and a toolkit test drives the
     same token list through both binaries' intake [M-e].
   - A source scan, or `nm` on the built library, finds no `link_section`
     static in the library [I5].
7. **The GUI (G1).**
   - `schema_mirror` passes against the new pins.
   - `--mt1` is a bearer field: masked, sent on stdin, never on argv.
   - A positional ms1 is never put on argv.
   - Exit badges show for 8, 16, 32 and 48.

## 9. GUI schema mirror (G1)

- **`src/schema/mnemonic.rs`, `repair`:**
  - add `--mt1`, `--in`, `--out`, `--elide-prefix`, `--group-size`,
    `--separator` and `--allow-world-readable`;
  - `--mt1` and `--ms1` become secret or bearer fields, delivered on stdin;
  - T1 adds `mt1` to the toolkit's secret taxonomy, and G1 bumps both
    couplings: `pinned-upstream.toml`, and `Cargo.toml` with `Cargo.lock`.
- **`md.rs`, `mk.rs`, `ms.rs`:** the `repair` subcommand goes when the pins
  move to the hidden releases.
- **#64's intake row** `("ms", "repair", "--ms1", "--in")` moves to
  `("mnemonic", "repair", …)`. Either #64 is rebased, or G1 stacks on it.
- **`exit_badge.rs`'s repair case** follows #59, and is a removal grep target
  [M14].
- **The GUI manual** changes land in the paired toolkit PR.

## 10. Dependencies, pins and release order

### 10.1 Pins

- **mt-cli (the library) and mt-codec:** a git dependency on the public
  `bg002h/mnemonic-transaction`, at L1's merged tag.
  - They bring no new transitive crate.
  - A PR-branch rev may be used while T1 is a draft, never as its merge pin.
- **ms-codec 0.10.2:** see §6 [m3].
- **The repro plumbing,** changed in T1:
  - `vendor-git-sources.txt` gains rows for `mt-cli` and `mt-codec`;
  - `double-build.sh`, `man-pages.yml` and `reproducible-musl-build.yml` take
    a list of git sources instead of one `GIT_SOURCE_URL`/`GIT_SOURCE_REV`
    pair (the F-324 stanza, generalised);
  - `shared-vendor.sha256` is re-pinned;
  - T1 reports how much build time and binary size change.
- **md-codec and miniscript are unchanged.** With mr1 out, mr-codec is not a
  dependency, so the md-codec skew between mr (`c8bb97a5`) and the toolkit
  (`e11b4ce1`) is not this plan's concern (I4 falls away).

### 10.2 Release order

1. **Prerequisites merge** (Brian):
   - the exit-code train: #227 → #228, #77, #44, #49, #33, #69, and
     #58 → #59;
   - mt repair: #36, #72, and #231 → #233;
   - A3's classifier fix on #36.
2. **Design:** P1 and P3, each through R0.
3. **Libraries:** L1, which is then tagged. L3 only on Brian's go.
4. **T0** (the ms-codec bump), then **T1**, then a toolkit release (the next
   minor after v0.107.1).
5. **Hiding:** H-md, H-mk and H-mt, then H-ms once T0 and T1 have shipped.
   Each tool makes a release.
6. **T2** (the manual's pins and lists) and **G1**.
7. **Removal** (§7.4).

## 11. mr1: why it is out, and the two ways in

`mr repair` stays visible and unchanged in this cycle (A2). Nothing in
mnemonic-refugium or refugium-wallet changes. The toolkit manual's
`51-format-decision.md` says that `mr` keeps `repair` for now, and why.

**Route 1: run the installed `mr` (exec). This is the cheapest route.**
- `mnemonic repair --mr1` runs `mr repair` as a named helper. The mr1 strings
  are public, so they can go on its argv or stdin. stdout, stderr and the exit
  status pass through.
- A missing helper is 32 (R9), and a `--version` floor applies.
- Nothing private is built or vendored.
- `mr repair` stays as the permanent back end and is never removed. The next
  step, `mr verify --digest`, needs `mr` anyway.
- It could follow T1 as a small PR of its own.

**Route 2: make mr-codec public.** Either mnemonic-refugium goes public, or a
public extraction of the mr1 string and card layer is made. Then revision 1's
design (`api::repair`) becomes possible, with its folds:
- I2: a new section in `SPEC_mr_codec_api.md`, `moves.tsv` rows, an MD-4
  exception, and a named owner for the seed-like classifier;
- I3: either mr's CI installs `mnemonic`, so the note's TRACE row can run it,
  or Brian rules an exception to the gate;
- I4: the md-codec pin moves in its own PR, with engrave in lockstep;
- I6: `mr repair` leaves `cli-subcommands.list` only together with H-mr.

The repo's visibility is Brian's decision alone.

## 12. Under option B, C or A-exec

**B (mt only).**
- T1 keeps only `--mt1` and its flags, and only H-mt runs.
- T0, L3, H-md, H-mk and H-ms drop out.
- The md, mk and ms gaps of §5.2 become optional. Two are still recommended
  as security fixes: the positional-ms1 refusal [I1] and the C2 intake rules.
- The uniformity spec's §5c moves `repair` for mt only.

**C (add mt1, remove nothing).**
- Keep L1, T0, T1 and the parity harness. The harness then guards permanent
  duplicates instead of a transition.
- Drop every H-PR, T2's list removals, the notes, the gui-schema hidden
  filter, §7.3, §7.4, Q1 and Q4.
- §5c then reads "repair is in both, by design", and D26's parity set grows.

**A-exec (the §2 fallback).**
- In T1, `--mt1` runs the installed `mt`'s hidden `repair` with inherited
  stdio, after §4.2's argv refusal, with R9's 32 and a version floor.
- L1 drops out, and so do the mt git dependency and its repro plumbing.
- H-mt is permanent, and `mt repair` is never removed.

## 13. Open questions for Brian

Working assumptions A1-A3 already sit on Brian's cards. These four are the
rest.

1. **Pointer texts (§7.3).** *Recommended:* switch them at removal, not at
   hiding.
2. **The ms-codec 0.10.2 route (§6).** *Recommended:* publish to crates.io
   (L3), as its own PR, on your explicit go. The publish cannot be undone.
   The alternative is a pin to the git tag.
3. **Removal timing (§7.4).** *Recommended:* in each tool's first minor
   release after its hide release, on the conditions listed there.
4. **In-process or exec for mt1 (§2).** *Recommended:* in-process. It gives
   one offline binary, and lets `mt repair` be removed later. Its cost is
   L1's refactor. A-exec is the fallback.

## 14. Disposition of review r1

| id | where | how |
| --- | --- | --- |
| C1 | A2, §11 | mr1 is out; two routes kept; no private source vendored |
| C2 | A3, §1 fact 3, §4.1, §4.2, §5.2 mt-3, §8 items 2-3 | depends on #36's fix; the toolkit gets a value-shape layer, strips and routes admitted material, and `UnknownHrp` echoes nothing |
| I1 | §4.2 item 4, §5.2 ms-6, §8 item 3 | positional ms1 refused (8), as a stated behaviour change |
| I2 | A2, §11 | falls away with mr1; kept for route 2 |
| I3 | A2, §11 | falls away; kept for route 2 |
| I4 | A2, §10.1, §11 | falls away; kept for route 2 |
| I5 | §1 fact 4, §2.1, §5.2 mt-6, §8 items 2 and 6 | the probe stays in the binary; its facts are passed in `RepairIo` |
| I6 | §3 T2, §11 | the `mt repair` line is dropped in T2; mr is untouched |
| I7 | §1 fact 4, §2.1, §7.1, P1 | the note goes just before a tool's last-line contract; tests change deliberately |
| M1 | §1 fact 8, §5.2 mk-3, §8 item 4 | row corrected; non-ASCII refused; vectors added |
| M2 | §5.2 | rephrased |
| M3 | A4, P1 | dependency dropped; the 1f sentence updated |
| M4 | §3 T1 | based on master once its bases merge; drafted on an integration branch until then |
| M5 | §3 L3 and T0, §6 | separate PRs; Brian's explicit go for the publish |
| M6 | §4.2 item 5, §5.1, §8 item 1 | the normalisation list is complete; the purge recipe names the command that leaked |
| M7 | A2 | falls away (`--network` was for mr1 only) |
| M8 | §4 "Scope" | the new inputs are on `repair` only; the argv layer is global, and its `inspect` change is stated |
| M9 | A2 | falls away |
| M10 | §2.1 | docs on every `pub` item |
| M11 | §1 fact 3, §8 item 2 | fixed with A3 on #36, otherwise in L1; tested on both binaries |
| M12 | A2 | falls away |
| M13 | §0 | the mr rows reduced to "untouched" |
| M14 | §7.4, §9 | grep targets added |
| Scope | §2, §12 | exec weighed; in-process chosen; exec kept as the fallback |

## 15. Disposition of reviews r2 and r3 (r3 rows: I-C, m1-m4)

| id | where | how |
| --- | --- | --- |
| I-A | §2.2 (consequences), §4.2 item 3, §5.2 mt-3, §8 item 2a | the elided-chunk refusal is **dropped** in the toolkit; `UnknownHrp` (2, nothing echoed) with a hint and the purge block; typed `--md1`/`--mk1` reach the indel path unchanged; clap errors on non-routing verbs are redacted; rows for `mdqq…`, `mdlqq…`, `--mk1 mkqq… --max-indel 1` |
| I-B | §4 synopsis and switch paragraph, §4.1, §5.2 mt-2, §8 item 2 | `--mt1` is a plain switch; `--mt1=<anything>` and any positional but `-` after it are 8, unechoed, before the 64 rules; short-literal rows added |
| M-a | §4 Scope, §4.2 item 4, §5.2 ms-6, §8 item 3 | four verbs listed by grep (repair, inspect, verify-bundle, xpub-search), each with CHANGELOG and manual entries; ms's own predicate with its 48-character minimum; no shipped GUI sends a positional (checked at `f901421`; G1 checks the tags) |
| M-b | §2.1 `RepairOutcome`, §8 item 2 | the library owns the 32 bit once, and returns the error; the caller prints the single line, last; the toolkit passes raw stdout, not `OutSink`; `/dev/full` row |
| M-c | §2.1 `RepairIo` | only `stdout_closed_at_start` comes from a probe; `read_only` is computed by the caller from fd 1 before any write (`out_sink.rs:14-24`) |
| M-d | §4.2 item 6 | mt1 and ms1 shapes only; the flag-keyed secrets keep today's behaviour (FOLLOWUP filed); admitted mt1 without `--mt1` is 64 |
| M-e | A3, §2.2, §4.2 item 1, §8 item 6 | the contract of `argv_carrier` at `772d7cb` is pinned (raw token in, self-normalising; the old `debug_assert` is gone); the toolkit calls it on the same raw token, with nothing in front |
| M-f | §5.2 ms-7, mk-3, §8 item 3 | ms checked: it strips Unicode whitespace, `-` and `,`, ASCII-lowercases, transliterates nothing; the toolkit strips the same set and then refuses non-ASCII |
| A3 | A3, §0, §1 fact 3, §2.2 | repinned to `772d7cb` and `argv_carrier` |
| `mt-argv-unquoted-groups` | §4.3, §5.2 mt-7, §8 item 2 | not inherited on the four HRP-routing verbs (refused, 8, with the purge block); the residue is inherited on non-routing verbs; companion FOLLOWUP `toolkit-argv-unquoted-groups` |
| I-C | §4.2 item 3 (the typed-flag bullet and the "why" list), §8 item 2a | the false "no echo" claim is replaced: `HrpMismatch` prints `got` only for a value with a `1` and a prefix of at most 4 characters; otherwise position, length, the hint, and the purge block for `ElidedMt1`; rows on `repair`, `inspect` and `verify-bundle` |
| m1 | §4.1 "Finding positionals before clap", §8 item 2a | a read-only, arity-aware scan from `Cli::command()` metadata (`get_action`, `get_num_args`), honouring `--`; a test that it agrees with clap; rows for `--group-size 4`, `--separator ' '`, `--in f` and `--` with `--mt1` |
| m2 | §4.1 (`--mt1` positional row) | the refusal states only that a value was given with `--mt1`; the bearer sentence and purge block appear only for a classified token |
| m3 | §0, §3 L3 and T0, §4.2 item 4, §6, §10.1, §13 | ms-codec 0.10.2, cut after #49, carrying the streaming `looks_like_ms1` (`ba72a5c`, `hashlock.rs:344-366`); the fallback copy is the streaming one, with a no-allocation test |
| m4 | §4.1 (`--in FILE` row), §8 item 2a | the toolkit's `--in` open error names no path that `argv_carrier` classifies; rows with and without `--mt1` |
