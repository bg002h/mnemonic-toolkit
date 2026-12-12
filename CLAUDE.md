# CLAUDE.md — mnemonic-toolkit repo notes

This file is auto-loaded by Claude Code when starting a session in this repository.

@AGENTS.md

## Known hazards

- **Slot and material integrity (bundle and recovery).** Bundle and recovery code preserves slot ordering, the empty-string sentinel that marks missing or watch-only material, the origin, language and passphrase distinctions, and verification against the ground truth the user typed.
- **Word-card bit counts (wc-codec and its adapter).** wc-codec is codec-agnostic; the toolkit adapter owns the mk1/md1 conversion. Preserve the source kind, and carry md1's exact payload bit count verbatim (never `bytes * 8`); mk1 payloads are byte-aligned.
- **Consumer pins differ from the siblings.** The toolkit resolves its sibling codecs (md-codec by git rev, mk-codec and ms-codec from crates.io) independently of the sibling checkouts, so the newest sibling API may not exist here. Inspect `Cargo.lock` and vendored code before assuming it does.
- **GUI manual lockstep.** A CLI surface change also updates the GUI manual (`docs/manual-gui`), which keeps anchor parity with mnemonic-gui's schema and its own pinned-upstream, in addition to the user manual and the GUI schema mirror described below.

## What this is

`mnemonic-toolkit` is the top-level integration crate of the **m-format constellation**:

- [`md-codec`](https://github.com/bg002h/descriptor-mnemonic) — wallet descriptors / policies (`md1`, HRP `md`); CLI `md`.
- [`mk-codec`](https://github.com/bg002h/mnemonic-key) — xpubs (`mk1`, HRP `mk`); CLI `mk` (since v0.2).
- [`ms-codec`](https://github.com/bg002h/mnemonic-secret) — BIP-39 entropy (`ms1`, HRP `ms`); CLI `ms`.
- **mnemonic-toolkit** (this repo) — takes a seed phrase, emits the three cards as a coherent steel-engravable bundle; CLI `mnemonic`.

The three sibling codecs ship independently; this toolkit consumes them as library deps: `md-codec` and `ms-codec` by git rev, `mk-codec` from crates.io (see `crates/mnemonic-toolkit/Cargo.toml`). It also links the `mt-cli` library by git rev (`mnemonic repair --mt1`).

## Cross-repo follow-ups

When toolkit work surfaces an action item that affects a sibling codec, mirror an entry in BOTH repos' `design/FOLLOWUPS.md` with cross-citing `Companion:` lines. When the action ships, both entries update in lockstep.

## Manual coverage

The end-user manual lives at `docs/manual/` in this repo and is the single source of truth for the m-format constellation end-user surface (`mnemonic` / `md` / `ms` / `mk` / `mt` / `me` CLIs, plus the `mr` and `mr-sitting` chapters). Tagged builds attach a PDF asset to the GitHub release (CI workflow at `.github/workflows/manual.yml`).

Mirror invariant: any flag/API addition or removal in this repo's CLI surface — or in the sibling-codec CLIs (`descriptor-mnemonic/md-cli`, `mnemonic-secret/ms-cli`, `mnemonic-key/mk-cli`) — must update the manual under `docs/manual/src/40-cli-reference/` in lockstep with the implementing PR. The bidirectional flag-coverage check lives at `docs/manual/tests/lint.sh` and is invoked via `make -C docs/manual lint MNEMONIC_BIN=... MD_BIN=... MS_BIN=... MK_BIN=...`; CI calls this from `.github/workflows/manual.yml`. The manual chapters mirror clap-derive's `--help` output for all four CLIs. See `design/FOLLOWUPS.md` entry `manual-cli-surface-mirror` for the canonical record; sibling repos carry companion entries.

## GUI schema-mirror coverage

The downstream consumer `mnemonic-gui` maintains a clap-flag schema mirror at `mnemonic-gui/src/schema/mnemonic.rs` (subcommand-by-subcommand flag listings + dropdown value enums), enforced by the `schema_mirror` integration test which runs `mnemonic gui-schema` against the pinned toolkit binary and compares against the hand-maintained schema.

**Scope of the gate — clap flag-NAME parity, NOT JSON wire-shape.** `schema_mirror` enforces that the hand-maintained `SubcommandSchema`'s clap **flag-name set** (plus dropdown value enums) matches `gui-schema`'s output. It does NOT gate the runtime **`--json` wire-shape** of any subcommand (`xpub-search`, `import-wallet`, `export-wallet`, `bundle`, …). GUI consumers of those `--json` payloads have no automated drift gate — they must self-update when a wire-shape changes, coordinated manually via the paired-PR rule. (Extending the gate to per-subcommand `--json` output-shape declarations is FOLLOWUP `schema-mirror-flag-name-vs-wire-shape-conceptual-clarification` option (b), v0.30+.)

Mirror invariant: **any flag/option/subcommand/dropdown-value addition, removal, or rename in `mnemonic-toolkit`'s clap-derived CLI surface MUST update `mnemonic-gui/src/schema/mnemonic.rs` in lockstep with the implementing PR** (same PR if cross-repo authoring is feasible; otherwise a paired sibling PR on mnemonic-gui).

The `schema_mirror` test fires on `mnemonic-gui` pin bumps via the toolkit binary it consumes — so missing the lockstep update does not surface immediately; it accumulates silently until the next GUI pin bump catches the cumulative delta. The drift gate is therefore a **lagging indicator**, not a leading one. The leading discipline is the paired-PR rule.

Historical case study (v0.27.0 + v0.27.1): neither cycle paired its toolkit CLI additions with a GUI schema-mirror update. v0.11.1's pin bump v0.26.0 → v0.27.2 fired the drift gate against 8 accumulated missing flags (`bundle --import-json`, `--import-json-index`; `export-wallet --bsms-form`, `--from-import-json`, `--from-import-json-index`, `bsms` format, `BSMS_FORMS` enum; `import-wallet --bsms-round1`, `--bsms-verify-strict`). The Phase 3 of v0.27.2 had to backfill all 8 in one go.

See `design/FOLLOWUPS.md` entry `gui-schema-mirror-lockstep-discipline` for the canonical record. Companion convention lives in `mnemonic-gui/CLAUDE.md`.

## Conventions

- **MANDATORY pre-implementation R0 gate — NO code before GREEN (0C/0I).** Every brainstorm spec and implementation plan-doc MUST pass an opus architect **R0 review BEFORE any implementation begins**. R0 is mandatory — never skipped, never deferred "until after a first cut." Implementation (writing code, dispatching implementer subagents) MUST NOT start until the reviewer-loop has **converged to 0 Critical / 0 Important** — fold findings → persist the review verbatim to `design/agent-reports/` → re-dispatch → repeat until GREEN. **Proceeding past ANY gate (start coding, advance to the next phase, tag, ship) with an open Critical or Important finding is prohibited.** This is a hard gate at every level: brainstorm spec, plan-doc, and per-phase execution. (See the two reviewer-loop bullets below for the per-fold / per-phase mechanics this gate builds on.)
- **Default to ultracode (multi-agent orchestration) — refined policy** (2026-06-17, after an architect panel; verdict: keep default-ON, refine per-phase). Standing user directive, project-wide across the m-format constellation + seedhammer fork; does NOT require the per-turn `ultracode` keyword. **Default ON for every *substantial* task; token cost is not a constraint.** Trivial one-line/mechanical edits, version bumps, and plain Q&A run solo. **Per-phase pattern:** (1) **research/recon** — fan out parallel subagents; any agent handling **external protocol facts** (BIP-39, BCH/codec semantics, NDEF, RP2350 OTP, SDK behavior) MUST verify them against **authoritative source text**, not just the draft doc (guards against false-consensus on plausible-but-wrong facts — the "1 valid last word" class). (2) **design/spec/plan** — single author + the mandatory R0 loop. (3) **implementation** — a *single* subagent executes the GREEN plan in a worktree (NOT parallel re-implementations); TDD. (4) **post-implementation** — a **mandatory, non-deferrable** independent adversarial execution review over the whole diff (R0 = plan correctness; this catches implementation-introduced regressions TDD misses). (5) if Agent-API dispatch fails mid-session, **flag it explicitly** and defer the formal review to API recovery — never silently substitute inline self-review. Composes with — does not replace — the R0 gate above; verbatim agent reports persist to `design/agent-reports/`.
- Reference implementation in `crates/mnemonic-toolkit/`.
- Design artifacts in `design/`: `BRAINSTORM_*`, `SPEC_*`, `IMPLEMENTATION_PLAN_*`, `FOLLOWUPS.md`.
- Per-phase opus reviews persist to `design/agent-reports/`.
- Per-phase TDD: tests written before impl. Per-phase reviewer-loop until 0 critical / 0 important.
- **Plan-doc + spec citations are grep-verified at write time.** `FOLLOWUPS.md` entries cite source line numbers but those are snapshots from when the entry was filed — they decay every merge. When lifting a citation from `FOLLOWUPS.md` into a plan-doc, brainstorm spec, or SPEC body, re-grep against current `origin/master` source (`git show origin/master:<path> | grep -n <pattern>`) and use the live line numbers. Document the source SHA in the spec for future readers.
- **Reviewer-loop continues after every fold.** "Per-phase reviewer-loop until 0 critical / 0 important" applies to plan-docs and brainstorm specs too, not just per-phase execution. After folding architect findings, re-dispatch the architect. Stopping after R0 → fold → done is insufficient because folds themselves can introduce drift.
- **New `enum ToolkitError` variants + new exhaustive `match self { ... }` blocks use alphabetical-by-variant-name ordering.** Drift across concurrent feature PRs (9+ new variants in v0.26.0 cycle) is otherwise a guaranteed merge-conflict generator; alphabetical order makes resolution mechanical. Pre-v0.27.2 variants in `error.rs::ToolkitError` + its `Display` / `exit_code` / `kind` match blocks are not yet sorted — retroactive sort tracked as `error-rs-retroactive-alphabetical-sort` in `design/FOLLOWUPS.md`.
- **Per-phase architect-review agent outputs persist verbatim to `design/agent-reports/<cycle>-phase-N-<round>-review.md` BEFORE the fold-and-commit step.** Transcript-only review text is unrecoverable from outside the session. Future cycles MUST persist the full review-agent output (Critical / Important / Minor sections + file/line citations) before applying folds, so the audit trail survives session boundaries. Compare-cost cycle (v0.26.0 C2-C5) reviews were lost via this gap.
- Stage paths explicitly (no `git add -A`).
- Multi-instance coordination playbook: see `design/PLAN_v0_26_0_three_way_merge.md` (integration-branch model + per-instance branch ownership).

## Parallel execution — this machine has 24 CPU cores

**Standing directive (2026-08-19): consider parallel execution for ALL tests,
cache generation and long calculations.** The defaults use almost none of the
box. Measured constellation-wide the same day: **824s → 204s (~4×)**.

- **Rust — `cargo nextest run --locked`**, not `cargo test`. `cargo test` runs
  each test *binary* serially; nextest spreads them over all cores. Per-repo
  measurements: mnemonic-toolkit 256s→49s, descriptor-mnemonic 40s→27s,
  mnemonic-engrave 33s→16s, mnemonic-secret 2s→0.3s. `cargo-nextest` 0.9.140 is
  installed.
- **Go — shard the package.** `-parallel` does NOTHING unless tests call
  `t.Parallel()`; the fork's `gui` package has 886 test funcs and zero of them.
  `mnemonic-engrave/scripts/gui-shard-test.sh <pkg> 24` took `./gui/` from 493s
  to 112s. It enumerates its partition from `go test -list` and **asserts the
  union is exhaustive before running**, so it cannot silently drop a test — any
  replacement must do the same.
- **Long independent work** — cache/corpus generation, fixture derivation, batch
  rendering — is a candidate too. Ask whether it is CPU-bound and independent
  before running it in a loop.

**Speed WITHOUT dropping debug_assertions.** Do NOT reach for `--release` to
speed tests up — it drops `debug_assertions` and overflow checks, so mutation
tests and invariant panics stop detecting things while still reporting green.
Raise the optimisation level instead and keep them:

```toml
[profile.test]
opt-level = 2

[profile.dev]
opt-level = 2
```

`debug-assertions` defaults to **true** on both profiles, so this is pure gain.
Measured on descriptor-mnemonic: execution **25.4s → 0.765s**, versus 0.775s for
`--release` — the same speed, with the checks intact. Verified empirically, not
inferred: at `opt-level = 2` both `cfg!(debug_assertions)` and an
`attempt to add with overflow` panic still fire. Cost is a slower first build of
dependencies, cached thereafter.

**Check what `/tmp` is before building there.** On this box it is a 32 GB tmpfs,
and a scratch worktree's `target/` filled it and killed a running test.

**Never run the same suite twice** to collect counts and failures separately.
Capture once to a file, then grep it — otherwise every measurement costs double.
