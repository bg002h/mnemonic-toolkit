#!/usr/bin/env python3
# FIX_seed_visible text checker (mnemonic-toolkit). Author: Claude Opus 5.5 (claude-opus-5-5), 2026-12-09.
#
# usage: python3 -I design/FIX_seed_visible.check-texts.py <repo-root> base|green [A|B]
#
# Reads design/FIX_seed_visible.texts.tsv (columns: id, variant, file, count, old, new; a literal \n in old/new is
# a line break; '#' lines skipped).
#   base : every row's <old> occurs exactly <count> times in <file> (run on 3484cc22, before any edit).
#   green: for the rows of variant `all` and of the variant given (A or B, STOP Q-tk1), <old> occurs 0 times and
#          <new> exactly <count> times. (T7's old is a prefix of its new, so T7 checks only the new count.)
# Prints one line per row checked and `FAIL <n>` / `OK <n>` last; exit 1 on any failure.
# Does NOT cover: text outside the listed files, the prompts printed by the binary (the rows runner does),
# wording quality.
import sys
from pathlib import Path

root = Path(sys.argv[1])
mode = sys.argv[2]
variant = sys.argv[3] if len(sys.argv) > 3 else None
if mode not in ("base", "green") or (mode == "green" and variant not in ("A", "B")):
    sys.exit("usage: check-texts.py <repo-root> base|green [A|B]")
rows = []
for line in (root / "design/FIX_seed_visible.texts.tsv").read_text().splitlines():
    if not line or line.startswith("#"):
        continue
    rid, var, f, count, old, new = line.split("\t")
    rows.append((rid, var, f, int(count), old.replace("\\n", "\n"), new.replace("\\n", "\n")))
bad = 0
for rid, var, f, count, old, new in rows:
    text = (root / f).read_text()
    if mode == "base":
        got = text.count(old)
        ok = got == count
        print(f"{rid}\t{f}\told x{got} (want {count})\t{'ok' if ok else 'FAIL'}")
    else:
        if var not in ("all", variant):
            continue
        got_new = text.count(new)
        got_old = 0 if new.startswith(old) else text.count(old)
        ok = got_new == count and got_old == 0
        print(f"{rid}\t{f}\tnew x{got_new} (want {count}), old x{got_old} (want 0)\t{'ok' if ok else 'FAIL'}")
    bad += not ok
print(f"FAIL {bad}" if bad else f"OK {len(rows)}")
sys.exit(1 if bad else 0)
