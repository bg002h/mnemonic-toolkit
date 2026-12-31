#!/usr/bin/env bash
# tests/wipe-condition.sh FILE...
#
# Refuses a sentence that says to wipe a signer without the condition that
# every other seed on it is written down elsewhere: a wiped signer may have
# held the only copy of a seed. Exit 1, one `[wipe-condition] FAIL:` line per
# finding; exit 0 when there is none.
#
# The rule: in a paragraph (or a table row) that names a signer, every sentence
# with a form of "wipe" holds "every other seed ... written down elsewhere"
# BEFORE that word. Not counted: a prohibition ("never wipe", "do not wipe",
# "wipe nothing", "wipe none", "nothing to wipe"), the offline computer's own
# wipe ("... at this sitting it is wiped once", "a live system ... is wiped by
# shutting it down"), and the names "wipe line", "wipe clause" and "wipe and
# destroy lines".
#
# NOT covered: a wipe advised in a paragraph that does not name a signer, and
# a signer called by another word.
set -euo pipefail
fail=0
for f in "$@"; do
  out=$(awk -v name="$f" '
    function check(text, start,    low, n, i, s, rest, at, cond) {
      low = tolower(text)
      gsub(/[*`]/, "", low)
      gsub(/  +/, " ", low)
      if (low !~ /signer/) return
      gsub(/\. /, ".\n", low)
      n = split(low, s, "\n")
      for (i = 1; i <= n; i++) {
        rest = s[i]
        gsub(/(never|not) wip[a-z]*/, "-", rest)
        gsub(/wipe (none|nothing)|nothing to wipe/, "-", rest)
        gsub(/wip[a-z]* the offline computer|offline computer (is )?wiped/, "-", rest)
        gsub(/at this sitting it is wiped once|storage is wiped by shutting/, "-", rest)
        gsub(/wipe (line|clause)|wipe and destroy lines/, "-", rest)
        gsub(/the wipe (at the end of step|deletes)/, "-", rest)
        at = match(rest, /(^|[^a-z])wip(e|es|ed|ing)([^a-z]|$)/)
        if (!at) continue
        cond = match(rest, /every other seed [^.]*written down elsewhere/)
        if (!cond || cond + RLENGTH > at)
          printf "%s:%d: a signer is wiped with no condition: %s\n", name, start, s[i]
      }
    }
    function flush() { if (buf != "") check(buf, at_line); buf = "" }
    { line = $0; sub(/^[ \t]*>[ \t]?/, "", line); sub(/^[ \t]+/, "", line) }
    line == "" || line ~ /^```/ || line ~ /^#/ { flush(); next }
    line ~ /^\|/ { flush(); check(line, NR); next }
    line ~ /^([-*]|[0-9]+\.) / { flush() }
    { if (buf == "") at_line = NR; buf = buf " " line }
    END { flush() }
  ' "$f")
  if [ -n "$out" ]; then
    while IFS= read -r l; do printf '[wipe-condition] FAIL: %s\n' "$l" >&2; done <<<"$out"
    fail=1
  fi
done
exit "$fail"
