# R0 review r1: PLAN_repair_move.md

Reviewer: independent adversarial R0 (opus), 2026-11-28. Design review only.
No repository was modified: refs were fetched and read with `git show <ref>:<path>`.
One scratch build of mt at `claude/project-thread-ddw4xm` `b747ce7` was made
from `git archive`, outside every repo, to measure the argv guard (C2).

Heads read, all equal to the plan's §0: toolkit o57s2k `89b58a98` and ddw4xm
`bd6708d0`; mt ddw4xm `b747ce7`; engrave ddw4xm `1b5bc43` and o57s2k `92a21d7`;
mr o57s2k `9131377b0`; md `8c85bf9`; mk `21c6498`; ms `ba72a5c`; gui `69263bf`
(and xmm60t); refugium-wallet `50a355ef`.

Settled facts taken as given, not re-argued: Brian's 2026-11-28 move ruling;
`mt repair` exits 16 for a corrected complete set; nothing merges without his
review.

**Verdict: RED. 2 Critical, 7 Important, 14 Minor.**

---

## Claims verified true

- crates.io (API queried 2026-11-28): `mt-codec`, `mt-cli`, `mr-codec`, `mr-cli`
  "does not exist". `ms-codec` max is 0.9.0, `mk-codec` max is 0.5.0,
  `mnemonic-io-lib` max is 0.1.3. ms-codec 0.10.1 is tagged (`ms-codec-v0.10.1`)
  and its dependencies are all on crates.io (getrandom, pbkdf2, sha2, ripemd,
  zeroize), so it can be published.
- Pins. The toolkit pins md-codec git `e11b4ce1`, which carries the tags
  `md-codec-v0.48.7` and `descriptor-mnemonic-md-cli-v0.21.1`. It also pins
  mk-codec 0.4.1, ms-codec 0.7.0, mnemonic-io-lib 0.1.3 and the miniscript
  patch `ff4732e5`. mr pins md-codec `c8bb97a5` (0.48.5), mk-codec "0.5",
  ms-codec "0.9" and the same miniscript patch. Engrave (master and ddw4xm)
  and refugium-wallet lock md-codec at `c8bb97a5` as well. mr-codec is
  `publish = false`.
- `vendor-git-sources.txt` has two rows (md-codec, miniscript), and `vendor/`
  is committed.
- The toolkit's argv guard refuses `repair --ms1 <literal>` with channel
  `--ms1 -` (`argv_guard.rs:262`).
- `STACK_BYTES = 64 << 20` (`mr-codec/src/par.rs:31`).
- `network_given()` defaults to `true` when unset (`app/common.rs:472-473`).
- mr's trace-runs rows `jf12_repair_card_next_step`,
  `jf12_repair_lone_chunk_named`, `jf3_nit_repair_points_to_the_sibling_tools`
  and `jfm_repair_unquoted_groups_named` exist with their allowlist lines.
- Toolkit `manual.yml` pins md-cli v0.21.0, mk-cli v0.17.0 and ms-cli v0.21.0
  by tag, with no MR_BIN or MT_BIN. `lint.sh` checks verbs both ways from
  `Commands:`.
- md's gui-schema skips subcommands by a name list (`HIDDEN_SUBCOMMANDS`); mk
  and ms iterate `get_subcommands()` unfiltered.
- refugium-wallet's `LEGEND_FLAGS` holds the substring `"mr repair"`.
- gui #64 has `("ms", "repair", "--ms1", "--in")`.

---

## Critical

### C1. mnemonic-refugium is a private repository, and the plan makes public repos depend on it

**Evidence.**
- `gh api repos/bg002h/mnemonic-refugium --jq .private` returns `true`, and an
  anonymous fetch of github.com/bg002h/mnemonic-refugium returns 404. The same
  check gives `false` for mnemonic-toolkit, mnemonic-gui, mnemonic-transaction
  and mnemonic-engrave. refugium-wallet is also private.
- mr's own CI says so: the `manual-mr` job comment reads *"The toolkit's own CI
  cannot build mr (this repository is private)"* (`.github/workflows/ci.yml:354-360`).

The plan never mentions repository visibility. It makes the public toolkit
take mr-codec as a git dependency (§7.1), adds the repo to
`vendor-git-sources.txt`, and commits the vendored source under `vendor/`.
Then:

1. The public toolkit CI cannot fetch the dependency, and neither can the
   reproducible-build workflows, `vendor-freshness.sh` check 4 (it re-derives
   each git source from upstream) or the §9.1 `repair-parity` job ("`mr` by
   rev").
2. Committing `vendor/mr-codec` to a public repo **publishes the private
   source**. Only Brian can decide that.
3. mnemonic-gui (public) links the toolkit **library** by git tag
   (`Cargo.toml:81`). G1's bump would make the public GUI's build need the
   private crate as well.
4. `scripts/install.sh` and the README's install path build from public
   sources.

**Fix.** Put a decision in front of Brian before P2, L2 and T1. The choices:
- (a) mnemonic-refugium, or a public extraction of the mr1 string and card
  layer, goes public before T1;
- (b) mr1 leaves this cycle (option B plus the md/mk/ms hides), and `mr repair`
  stays visible;
- (c) `mnemonic repair --mr1` runs the installed `mr` (its hidden `repair`) as a
  helper.

Until he rules, L2, H-mr, the mr half of T1 and §9.3 are blocked. See also
"Scope" below: (c) costs little, because the mr1 next step (`mr verify
--digest`) needs `mr` anyway.

### C2. The mt1 argv mitigation the plan depends on does not catch grouped or elided strings: measured leaking bearer strings today

The plan's highest-stakes risk (§11.1) rests on 4.1 row 1. That row says a
literal mt1 *"(positional or `--mt1`, any case, grouped)"* is refused, and *"the
`mt1` classifier is the one L1 exports, so `mt` and `mnemonic` refuse the same
strings"*. §3 L1 also says *"no behaviour change"*. These cannot all hold.

**Evidence.**
- `validate.rs:987-1025` `looks_like_a_transaction`: after one outer `trim()`,
  it requires `mt1` followed by at least 37 characters that are **all** bech32.
  A grouped string has internal spaces and an elided chunk has no `mt1`, so
  neither matches.
- Measured on the scratch build, with the public corpus vector from
  `mt1_v1.json`:
  - `mt repair "<plain>"` gives the §8.2f refusal, as intended.
  - `mt repair "mt1p 9h8j qq9q …"` (grouped 4/4) gives `error: invalid value
    'mt1p 9h8j qq9q qqqg … sax' for '[-]'`, exit 64. **clap echoes the whole
    bearer string.** `mt verify` does the same.
  - `mt repair --allow-argv-secret "<grouped>"` leaks the same way, because the
    override only strips tokens the classifier recognises.
  - An elided-style body (no `mt1`) is echoed in full the same way.
  - `mt repair --in "<grouped>"` echoes it in the "cannot read …" refusal.
- The toolkit side is weaker still:
  - Its guard is flag-keyed only. `argv_guard.rs:58-66` keeps positionals
    *"deliberately outside"* the guard.
  - Its `Admitted` verdict leaves the material in argv for clap. mt instead
    strips admitted tokens and routes them as `--in` material.
  - `ToolkitError::UnknownHrp` prints the first 12 characters of any
    unroutable positional or stdin line (`error.rs:1023-1030`), for example
    an elided mt1 chunk.

So exporting L1's classifier unchanged carries the leak into the toolkit.
mt's own §8.2f defect exists independently of this plan.

**Fix.**
- L1 is a behaviour change and must say so:
  - The classifier tests the candidate with all internal ASCII whitespace
    removed.
  - On mt, which takes no material positionally, it also refuses any token
    of 37 or more pure-bech32 characters with no `mt1` prefix (an elided
    chunk).
  - F-274's measured grid is extended with grouped variants, every allowed
    separator, elided bodies, uppercase and `=`-joined forms.
  - A FOLLOWUP in mt records the pre-existing leak, and the fix lands with a
    RED test first.
- T1 adds the value-shape layer the toolkit lacks, for `repair` positionals
  and stdin-or-`--in` lines. It also adopts mt's strip-and-route of admitted
  tokens, so admitted material never reaches clap.
- `UnknownHrp` echoes nothing for `repair`. A length and position are
  enough.
- §9.2's R0 port gains the grouped, elided and `--allow-argv-secret`+grouped
  rows, on both binaries.

---

## Important

### I1. Positional ms1: the toolkit prints a secret that `ms repair` refuses (exit 8), and §5 omits the difference

- ms-cli's argv guard has a value-shape layer: *"an `ms1` by HRP and
  charset"* (`ms-cli/src/argv_guard.rs` header). `ms repair` takes no
  positional, and any ms1 on argv is refused with 8.
- The toolkit only warns: `repair.rs:311-315` calls
  `secret_in_argv_warning(stderr, "positional ms1", "--ms1 -")` and then
  repairs and prints the string, exit 0 or 20. `argv_guard.rs:63` documents
  the hole.

At removal, `mnemonic repair` becomes the only route, and it would be weaker
than the tool it replaces. 4.1's wording ("a literal `ms1` is secret:
refused") may intend to close the hole, but §5 has no row for it, and closing
it changes `mnemonic repair ms1…` (and `inspect ms1…`) from 0/20 to 8.

**Fix.** Add a §5 row: positional ms1 is refused with 8, channel `--ms1 -`,
which matches ms. Make this a stated behaviour change with CHANGELOG, manual
and GUI-manual entries. It uses the same value-shape layer as C2.

### I2. mr: "move `mr-cli/src/repair.rs` into `mr_codec::app::repair` unchanged" contradicts `SPEC_mr_codec_api.md`

- §2.2 of that spec says: *"Nothing that needs `clap`, a terminal, a file
  descriptor or the process moves: … the writer (`out.rs`) … stay in
  `mr-cli`."* `repair.rs:66` writes the report with
  `crate::out::Sink::stdout().text(…)`.
- `repair.rs` uses `crate::common::*` helpers. `RepairString`, the clap value
  parser that carries the sibling pointers and the unechoed seed-like refusal
  (mr-5), is in §6.2's STAY set.
- §2.1 makes `design/mr-codec-api/moves.tsv` normative: 501 items move and
  102 stay, re-derived by `scripts/api-moves.py --check`. C1 is a pure-move
  commit checked by `scripts/api-move-check.py`.
- §2.4 / MD-4 keeps `NETWORK_GIVEN` as a process `OnceLock`.

The repair body is therefore a rewrite that returns the report in
`RepairView`, not a move. The seed-like refusal does not come with
`api::repair`, so the toolkit must provide it.

**Fix.** P2 amends `SPEC_mr_codec_api.md`, R0-gated:
- a new §3.x for `api::repair`;
- `moves.tsv` rows plus `api-moves.py --check`;
- an explicit MD-4 exception (a request field for `network_given`);
- the report returned as data, so the Io-first, report-last contract holds;
- a stated owner of the seed-like classifier: either move `RepairString`'s
  seed test into `mr_codec` as a pure function the toolkit calls, or have the
  toolkit use its bip39-based detection, with §9.3's row.

L2's proof stays the golden replay plus `api_parity.rs`.

### I3. mr's "run what you print" gate has no path for the deprecation note

- The note names `mnemonic repair`, a command `mr` prints. Under mr CLAUDE.md
  and `trace-runs-check.py` (definition 1), a TRACE row about a command mr
  prints is listed "printed", and its test must *run* that command.
- mr's tests and CI have no `mnemonic` binary.
- `trace-runs-allowlist.txt` "only shrinks". Its three exceptions (a spec
  PR's "test not found" block, partial-command advice, a build plan's own
  row) do not admit a permanent "runs nothing printed" line for a row whose
  printed command lives in another repo.

The plan is silent on this.

The plan also cites the spec's "Build impact note", but not the numbered
handoff note that the process gates require from spec PR 58 on
(`handoffs/<round>/spec-prNN-build-impact.md`). Nor does it say that P2's
printed rows need trace-runs-rows entries and a commented "test not found"
block naming the `owed-to-build` FOLLOWUP.

**Fix.** P2 states, as part of its rows, either:
- (a) mr's CI installs `mnemonic` at the T1 release tag (public, `cargo install
  --git … --tag`), and the row's test runs `mnemonic repair --mr1 …` on a
  public vector; or
- (b) a Brian ruling that admits a cross-repo partial-command exception,
  recorded in the gates.

P2 also writes the handoff note and the trace-runs rows and allowlist block.

### I4. The md-codec pin move in L2 is a baseline move, mixed into the PR whose proof is "0 differing runs"

- `c8bb97a5`..`e11b4ce1` changes md-codec's `decode.rs` and `encode.rs`
  (0.48.6 placeholder order, 0.48.7 "encode_payload decodes its own output
  (partial mode)" and encoder admission).
- mr's gates: *"Before building against a moved spec or baseline (md-codec
  rev …), re-check them; a GREEN expires when its inputs move."* A golden
  replay that includes the pin move cannot tell a move regression from an
  md-codec change.
- Engrave CLAUDE.md: me-cli's md-codec rev *"must equal
  mnemonic-refugium's"*. "Pulls me-cli along at its next bump" breaks that
  rule from the moment L2 merges.

**Fix.**
- Split the work. L2a moves the pin alone, with its own full gate, the TRACE
  rows run, golden diffs explained, `cargo vendor` and vendor-freshness.
- A paired engrave PR moves me-cli to the same rev in lockstep.
- L2b is the repair move, replayed against L2a's binary.
- Record the dependency in refugium-wallet's FOLLOWUPS: its md-codec moves
  with its next mr-codec bump, and its miniscript patch equality still holds.

### I5. The mt-cli library extraction misses process-start state: a closed stdout would lose bearer output with a success code

- `mt-cli/src/out.rs:48-104`: a `#[used]` `.init_array` (macOS
  `__mod_init_func`) probe records `STDOUT_WAS_CLOSED` and plugs fds 0-2
  *before main*.
- `read_only()` caches the fd-1 status in a `OnceLock`.
- `exit_code` prints `mt: cannot write the output: …`.
- The toolkit has its own probe (`main.rs:25-50`, calling
  `mnemonic_toolkit::mark_stdout_closed_at_start()`).

If out.rs moves into the lib, the binary gets two initialisers in an
unspecified order. When the toolkit's runs first, fd 1 is already plugged,
mt's probe never sets `STDOUT_WAS_CLOSED`, and `mnemonic repair --mt1 … >&-`
writes the corrected bearer strings to /dev/null and exits 16/0. mt's S1d
rule makes that 32/48. §2 lists only "stdout-is-terminal / stdout-is-a-file"
in `io`.

**Fix.**
- The probe stays in mt's binary.
- `repair::run`'s `io` carries `stdout_closed_at_start` and the read-only
  fact; the toolkit fills them from its own probe.
- The write-failure line takes `self_name`.
- §9.2 adds `>&-`, `1</dev/null` and `/dev/full` rows (expected 48/32) for
  `mnemonic repair --mt1`.
- §9.6 asserts that the lib has no `link_section` static.

### I6. T1 dropping `mr repair` / `mt repair` from `cli-subcommands.list` blocks other mr PRs

mr's `manual-mr` job lints the toolkit commit in `ci/toolkit-manual.rev` (it
must be on toolkit master's first-parent history) against the `mr` the PR
builds, both ways. After T1 merges:
- any mr PR that bumps the pin, as every mr flag or printed-text change must
  (#246, #250, #252 are open), fails with *"`mr repair` is a subcommand of the
  pinned binary but is missing from cli-subcommands.list"*;
- this lasts until H-mr hides the verb.

§6.2's "safe to merge first" covers only the toolkit's own CI.

**Fix.** Keep the `mr repair` and `mt repair` lines through T1. Drop each in a
toolkit PR paired with H-mr and H-mt, or in T2 after the hidden releases.
State the mr-PR sequencing in P2's handoff note.

### I7. "The note is the last stderr line on every path" conflicts with mt's normative write-failure rule and breaks tests the plan calls unchanged

`mt-cli/src/out.rs:9-12` (FIX_bh1119_mt_output_writes S1) says the
`mt: cannot write the output: <error>` line is printed *"once, as the last
stderr line"*. `tests/bh1119_mt_output_writes.rs:130,166` asserts
`lines().last()`. §6.1 puts the deprecation note last, and §9.5 says the
existing repair tests stay unchanged. Other tools may have similar last-line
contracts (mr's report-last split, ms's lost-report line, "e.g. 52").

**Fix.** Pick one per-tool order, say which contract governs, and change the
tests and spec text deliberately. A likely choice: the note goes before any
write-failure line, or comes only on paths where stdout was written
successfully. Each change goes through mt's spec copy (P1) and refusals.toml,
which §6.2 already plans.

---

## Minor

- **M1. §5 mk-4 is factually wrong.**
  - mk-codec 0.5.1 changed the decoder: *"`decode_string` lowercases ASCII
    only and refuses a non-ASCII data part"* (`mk-codec/CHANGELOG.md`
    [0.5.1]).
  - 0.6.0 (mk-cli's) says only "Decoders: unaffected" for its own encoder
    changes.
  - crates.io stops at 0.5.0, so 0.5.1 and 0.6.0 are unpublished.
  - The toolkit's `parse_chunk` lowercases the HRP with Unicode
    `to_lowercase` (`repair.rs:753`).

  Add Unicode case-fold and non-ASCII damage vectors (for example U+212A in
  the HRP) to §9, and correct the row.
- **M2. "Exit statuses: no difference left to decide" (§5) is overstated.**
  Ruling 3's uniform list is `md`, `mk`, `ms`, `mr` and the toolkit (exit-code
  spec §2a item 3); `mt` follows decision 1f's own table. I1 and hashlock
  plates (2 in the toolkit today, 0/20 in ms) are live differences. Rephrase,
  and let the harness carry the proof.
- **M3. The 7.2 step 1 dependency is closed.** It says "Decision 1f's pending
  16-vs-20 card is ruled before L1 tags", but 16 is settled. Drop the
  dependency. P1 should still change 1f's "pending an operator card"
  sentence (`SPEC_mt_v0_1.md` ~L1190) to the ruling.
- **M4. T1's base cannot work as written.** "`o57s2k` (#228), with #233 merged
  in" carries #233's diff into T1's PR. T1 also cannot merge before the L1
  and L2 tags exist, and those need #36 and #249 merged. Base T1 on toolkit
  master after #228 and #233 merge; until then, draft it on an integration
  branch.
- **M5. L3 is an irreversible publish.** crates.io is in the risk set (a) as a
  release. State Brian's explicit go. The toolkit's ms-codec 0.7 → 0.10 bump
  is its own FOLLOWUP (`toolkit-ms-codec-bump-bughunt-ms-fixes`) with an API
  surface of its own (Preimage, vendored codex32); give it a PR before T1,
  not inside it.
- **M6. §9.1's normalisation list is incomplete.** It omits:
  - the argv-refusal text (the toolkit's `refusal_message` and purge recipe
    match `mnemonic`, while mt's and ms's match `mt <verb>` and `ms`);
  - mt's other self-references ("mt read", "mt discarded", "mt could not
    read", "mt reads from a FILE or STDIN only");
  - the `mt:` write-failure prefix.

  List them, or the harness will be loosened ad hoc. Keep the purge recipe
  matching the command that actually leaked, as the mt comments at
  `validate.rs:896-912` warn.
- **M7. `--network` name sets differ.** Toolkit verbs default to `mainnet`;
  mr's default is `main`. Accept both on `repair`. The printed `mr verify …
  --network X` must echo a name `mr` accepts.
- **M8. `CardArgs` is shared with `inspect` and `verify-bundle`.** The new
  `--in`, positional `-` and value-shape rules would reach those verbs'
  surfaces, with manual and GUI-mirror lockstep. Scope it explicitly, either
  repair only or all three.
- **M9. §9.3's stack-thread test has no mechanism.** Specify one, for
  example a toolkit wrapper `run_on_mr_stack` that every `api::repair` call
  goes through, tested by a deep-recursion probe or a `#[cfg(test)]` hook.
- **M10. mt's lint settings apply to the new lib.** mt has `missing_docs =
  "warn"` and `-D warnings` in clippy, so the new lib's `pub` items need docs
  (`repair::run`, the request and io types, the classifier).
- **M11. Pre-existing mt echo.** `mt <verb> --in "<string>"` echoes the
  value in the "cannot read" refusal. Fix it with C2, or file a FOLLOWUP.
- **M12. Mixed `--mr1` plus md1/mk1/ms1 calls are underspecified.** Two `#
  Repair report` blocks, mr's 0-indexed positions "after `mr1`" next to the
  toolkit's numbering, and mr's stderr trailer interleaved with toolkit lines
  invite mis-identifying a plate. Either refuse mixing mr1 this cycle (64,
  like mt1, the simpler option) or specify the order and labels.
- **M13. §0 is missing a base row.** "mr-cli is a library too" is true, but
  mr-cli's `[lib]` pulls clap and libc. The plan rightly uses `api`, but §0
  should list `SPEC_mr_codec_api.md` §2.2, §2.4 and §6.2 as read, given I2.
- **M14. Removal (6.5) misses grep targets.** Add gui `exit_badge.rs`'s
  repair special case and the `CLI-Consistency-2026-11-25.md` copies. Also
  add a check that no installer (`scripts/install.sh`) or demo script calls
  a removed verb.

---

## Scope: is there a materially simpler design?

1. **md1, mk1, ms1: the plan's choice is right.** The toolkit engine exists;
   hiding the verb plus a note is cheap. The real work is closing I1 and the
   §5 gaps.
2. **mt1 and mr1: the follow-up step needs the per-format binary anyway.** The
   1f notice says *"run mt verify on the whole set"*, and the mr next step is
   `mr verify … --digest`. Repo CLAUDE.md files make "repair is not
   verification" a hazard, so in-process repair does not give an offline
   operator a single binary for these formats. That weakens the argument
   against shelling out, and the argument for removing `mt repair` and `mr
   repair` at all (Q2).
3. **A materially simpler design meets the stated requirement** ("`mnemonic
   repair` takes every format; per-format repair hidden"):
   - `mnemonic repair --mt1` and `--mr1` run the installed `mt` / `mr`
     hidden `repair` as a named helper. Material goes over stdin only, never
     argv; stdout and stderr pass through; the exit status is passed through,
     with 32 when the helper is missing (R9's named-helper rule).
   - A `--version` floor check refuses a binary older than the toolkit's
     pin.
   - The hidden mt and mr verbs stay permanently as the back ends.

   This removes C1 entirely, along with I2, I4, I5, the mt lib refactor, two
   git sources, the second mk/ms codec copies in `vendor/`, the repro-script
   generalisation and the parity harness for mt and mr (the code is the
   same).

   Its cost: `mnemonic repair --mt1/--mr1` fails without mt/mr installed, and
   mt/mr's hidden verbs are never removed.
4. **My recommendation.** Do md/mk/ms (hide) plus mt1 now. mt is public, and
   L1 is justified if C2 and I5 are fixed. Reuse in-process is preferable for
   mt because the toolkit can then own the argv and stdout gates before the
   material is read. For mr1, decide between exec and repository visibility
   (C1) before writing P2 and L2. Do not commit vendored private source to a
   public repo under any option.

## The four open questions

1. **Pointer texts at removal, not at hiding: agree.** This keeps mr's printed
   rows and refugium-wallet's legend stable, and changes each text once. Add
   one condition: the note's own text (I3) is the only new printed command
   in the hide release.
2. **Install `mnemonic` on every mr and mt machine: disagree as recommended.**
   On the offline Refugium computer this adds a large binary whose other
   verbs handle seeds; the operator still needs `mr` for `verify --digest`;
   and C1 blocks the in-process route anyway. Recommend option C for mr
   (keep `mr repair` visible), or the exec design with `mr repair`
   hidden-permanent. For mt, the same reasoning favours keeping `mt repair`
   as the hidden back end rather than removing it.
3. **ms-codec 0.10.x to crates.io: agree.** All its dependencies are on
   crates.io, and it matches the toolkit's registry pin. It is an
   irreversible publish needing Brian's explicit go (M5), and the 0.7 → 0.10
   bump should be its own toolkit PR before T1.
4. **Removal in each tool's first minor release after its hide release: agree
   with conditions.** Removal waits until T1, T2, G1, the hidden releases and
   a GUI release on those pins have all shipped. It also waits until
   engrave's `demo/sh2/rehearse.sh` and refugium-wallet's legend have moved.
   mr removal waits on C1's resolution, or does not happen.
