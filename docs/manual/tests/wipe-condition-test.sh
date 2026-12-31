#!/usr/bin/env bash
# tests/wipe-condition-test.sh — the self-test of tests/wipe-condition.sh.
# Exit 0 when every case behaves, else 1.
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
bad=0
n=0
# expect NAME pass|fail TEXT
expect() {
  n=$((n + 1))
  local f="$dir/$1.md" rc=0 want=0 msg
  [ "$2" = pass ] || want=1
  printf '%s\n' "$3" >"$f"
  msg=$(bash "$here/wipe-condition.sh" "$f" 2>&1) || rc=$?
  [ "$rc" = "$want" ] || { printf '[wipe-condition-test] %s: want exit %s, got %s: %s\n' "$1" "$want" "$rc" "$msg" >&2; bad=1; }
}

good='If you made the root on a signer by mistake, first make sure that every
other seed on that signer is written down elsewhere; only then wipe it, before
any deposit.'
expect condition pass "$good"
expect quoted pass "> root 1 is on no signer: if you made it on one, first make sure that every other seed on that signer is written down elsewhere; only then wipe it there"
# The planted fault: the same advice with its condition taken out.
expect planted-fault fail 'If you made the root on a signer by mistake, wipe it there, before
any deposit.'
expect bare fail 'Seal the bags; wipe the sitting signers of the heirs.'
expect wiped fail 'The bag is sealed, the sitting signer wiped.'
expect wipes fail 'He then wipes his signer.'
expect pronoun fail "The signer holds other words: wipe it, load the words."
expect condition-after fail 'Wipe the signer once every other seed on it is written down elsewhere.'
expect condition-before-sentence fail 'First check that every other seed on the signer is written down elsewhere. Wipe it.'
expect second-item fail "- $good
- Then wipe that signer."
expect table fail '| refusal | wipe the signer |'
expect prohibitions pass 'Never wipe that signer. Do not wipe the signer. Wipe none of the signers;
on this signer there is nothing to wipe.'
expect computer pass 'Put the signer away, then wipe the offline computer; see the wipe line.'
expect no-signer pass 'Wipe the file.'
if [ "$bad" = 0 ]; then printf '[wipe-condition-test] OK: %d cases\n' "$n"; fi
exit "$bad"
