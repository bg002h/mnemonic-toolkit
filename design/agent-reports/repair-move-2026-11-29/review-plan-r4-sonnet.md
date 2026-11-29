# R0 review r4 (mechanical): PLAN_repair_move.md (revision 4)

Reviewer: sonnet, 2026-11-29. Scope: the I-C fold and m1-m4. No repo modified.
Code read: toolkit `origin/claude/project-thread-o57s2k`, after fetch. Note the
helper is at `crates/mnemonic-toolkit/src/repair.rs:161-200` (not `cmd/repair.rs`;
`cmd/repair.rs` holds the group loop). `error.rs:934-938` is as cited.

**Verdict: 0 Critical, 0 Important, 2 Minor. Closed.**

## (1) I-C stated correctly: yes
- `validate_flag_hrp` (`repair.rs:191-199`) sets `got` to the text before the last `1`, or the whole lowercased value when there is none. `HrpMismatch`'s Display (`error.rs:934-938`) prints it. §4.2 item 3 and §8 item 2a describe this exactly.
- Callers match the plan's list: `repair`/`inspect` via `resolve_groups` (`repair.rs:287-293`, skipped under `--max-indel >= 1` via `relax_hrp_for_indel`, as the plan says), `verify-bundle` (`verify_bundle.rs:422-439`), and `xpub-search` (`seed_intake.rs:108,116`).
- Plan cites `repair.rs:188-197`; actual 191-199 (cosmetic).
- §8 rows are present for all three verbs, plus the `mk1qq...` -> `got 'mk'` and "1 at position 30" rows.

## (2) The "<= 4 chars before the last 1" rule: sufficient for the stated goal
- Every constellation HRP (md, mk, ms, mt, mr) is 2 characters, and bc/tb also fit.
- An elided mt1 chunk contains no `1`, so the rule prints nothing from it. A full mt1 string never gets here (item 2 refuses it first, exit 8).
- No bearer body is printed by any path in `validate_flag_hrp`.

## Minor
- **m-r4-1. Length-only rule can echo up to 4 arbitrary characters.** A value such as `abcd1<rest>` prints `got 'abcd'`. Harmless for real HRPs, but it is data from the token. Tighten to an allowlist of known HRPs (md, mk, ms, mt, mr, bc, tb), print `got` only on a match, and otherwise use the position/length text. Same test rows.
- **m-r4-2. `RepairError::HrpMismatch.found` is a second, unbounded echo of the prefix.** `parse_chunk` (`repair.rs:~745-768`) and the ms path (`:~1799`) fill `found` with everything before the last `1`, and its Display (`:681-686`) prints it plus a "did you mean". It is reached on the `--max-indel >= 1` path (the typed-flag gate is relaxed) and from `cmd/repair.rs` `Unrecoverable` (`Err(e.into())`). An elided mt1 chunk has no `1`, so it yields `UnparseableInput` (no echo) and is not affected; but a value with a late `1` is echoed up to its length. Plan item 3 says "`HrpMismatch` echoes only a short HRP" without distinguishing the two types. Apply the same bounded-prefix rule to `RepairError::HrpMismatch` (or state that it is out of scope and why).

## (3) m1-m4 folded with test rows: yes
- m1: arity-aware scan (§4.1 "Finding positionals before clap"), `--` honoured, scan-agrees-with-clap test, rows `--group-size 4`, `--separator ' '`, `--in f`, `-- -`.
- m2: `--mt1` positional row now states the plain sentence, purge block only if classified; rows `--mt1 md1...` and `--mt1 -- md1...` give 8 (§4.1, §8 2a).
- m3: 0.10.2 carrying the streaming predicate (§3 L3/T0, §4.2 item 4, §6); the fallback copy has a pin test and a counting-allocator no-allocation test.
- m4: `--in` error names no path when `argv_carrier` classifies; rows `--in <chunk>` and `--in=<chunk>`, with and without `--mt1`, and `--in ./no-such-file` still naming its path.

## (4) Contradictions elsewhere: none found
- "no echo": the remaining uses (item 7 `UnknownHrp`, §8 "give 2 with no echo") are consistent with the new rule.
- "0.10.1": every occurrence is historical (tag, `o57s2k` still says 0.10.1) or states the need for 0.10.2.
- `looks_like_ms1`: consistently the streaming form throughout; no residual copying-form reference.
- §15's I-C row matches the body.
