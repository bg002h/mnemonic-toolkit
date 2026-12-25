#!/usr/bin/env bash
# FIX_seed_visible RED/GREEN runner (mnemonic-toolkit). Author: Claude Opus 5.5 (claude-opus-5-5), 2026-12-09.
#
# usage: design/FIX_seed_visible.run-rows.sh <mnemonic-binary-dir> [row-id ...]
#
# Reads design/FIX_seed_visible.rows.tsv (columns: id, class, site, typed, marker, command, expected; '#' lines skipped).
# <typed> and <marker> are expanded by the shell in the row's directory (so they may read a fixture file).
# For each row (or only the ids given): in a fresh empty directory under $TMPDIR (default /scratch/cache/tmp),
# with <mnemonic-binary-dir> first on PATH and the row fixtures of the setup block below in that directory, it runs
# <command> on a pseudo-terminal (`script -qec`), waits 1.5 s, types <typed> and Enter, waits 0.5 s, types Ctrl-D,
# waits 0.5 s, types Ctrl-D again. It prints, per row:
#   <id> <class> exit=<n> shown=<lines of the terminal transcript holding <marker>> prompt=<the first stderr prompt
#   line, or "-">
# and then a verdict: a `seed` row is VISIBLE when shown>=1 and HIDDEN when shown=0; a `pass` row likewise.
# The fix wants every `seed` row VISIBLE and every `pass` row HIDDEN. A `drain` row types a second line after a
# one-line read; its marker is the discard note, and it reports DRAINED (note printed) or NOT-DRAINED. `ctl` is the
# control row (a plain `cat`), which must be VISIBLE on any binary: it proves the marker count works.
#
# Does NOT cover: a terminal whose echo cannot be switched off (the unit tests do), Ctrl-C at a prompt, non-Linux
# terminals, the GUI. The marker is chosen so the command's own output never holds it (a double space inside a
# typed phrase, an UPPER-CASE ms1, an UPPER-CASE hex string); a row whose command printed the marker itself would
# show shown>=1 at RED, which the RED run would expose.
set -u
BIN_DIR=$(cd "$1" && pwd) || { echo "usage: $0 <mnemonic-binary-dir> [row-id ...]" >&2; exit 64; }
shift
HERE=$(cd "$(dirname "$0")" && pwd)
ROWS="$HERE/FIX_seed_visible.rows.tsv"
BASE=${TMPDIR:-/scratch/cache/tmp}
export PATH="$BIN_DIR:$PATH" SHELL=/bin/bash
export TKFIX="$HERE/../crates/mnemonic-toolkit/tests/fixtures"
# BIP-39 public vectors (English): the all-zero entropy phrase and the 0x7f.. phrase.
export PHRASE='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'
export PHRASE_B='legal winner thank year wave sausage worth useful legal winner thank yellow'

# Fixtures (public vectors only, signet): written into each row's directory. Every fixture is made with the
# secret on argv (--allow-argv-secret): the rows test the STDIN read, not these.
setup() {
    local a=(mnemonic --allow-argv-secret)
    "${a[@]}" bundle --network signet --scheme bip84 --slot "@0.phrase=$PHRASE" > bundle.txt 2>/dev/null
    grep -E '^ms1' bundle.txt > card.ms1
    grep -E '^(mk1|md1)' bundle.txt > cards.mkmd
    "${a[@]}" bundle --network signet --scheme bip84 --slot "@0.phrase=$PHRASE" --json > bundle.json 2>/dev/null
    "${a[@]}" bundle --network signet --scheme bip84 --slot "@0.phrase=$PHRASE" --md1-form template > sst.txt 2>/dev/null
    grep -E '^md1' sst.txt > sst.md1
    "${a[@]}" bundle --network signet --scheme wsh-sortedmulti --threshold 2 --slot "@0.phrase=$PHRASE" \
        --slot "@1.phrase=$PHRASE_B" --group-size 0 --no-engraving-card --multisig-path-family bip87 > ms.txt 2>/dev/null
    grep -E '^md1' ms.txt > ms.md1
    "${a[@]}" bundle --network signet --scheme wsh-sortedmulti --threshold 2 --slot "@0.phrase=$PHRASE" \
        --slot "@1.phrase=$PHRASE_B" --group-size 0 --no-engraving-card --multisig-path-family bip87 \
        --md1-form template > mst.txt 2>/dev/null
    grep -E '^md1' mst.txt > mst.md1
    "${a[@]}" convert --from "phrase=$PHRASE" --to xpub --scheme bip84 --network signet 2>/dev/null \
        | sed -n 's/^xpub: //p' > xpub.txt
    "${a[@]}" seed-xor split --from "phrase=$PHRASE" --shares 2 > xor.txt 2>/dev/null
    "${a[@]}" ms-shares split --from "phrase=$PHRASE" --threshold 2 --shares 3 > shares.txt 2>/dev/null
    "${a[@]}" slip39 split --from "phrase=$PHRASE" --group-threshold 1 --group 3,2 > slip.txt 2>/dev/null
    "${a[@]}" seedqr encode --from "phrase=$PHRASE" > seedqr.txt 2>/dev/null
    printf '%s\n' "$PHRASE" > phrase.txt
}

failed=0
ran=0
want=" $* "
while IFS=$'\t' read -r id class site typed marker cmd expected; do
    case "$id" in ''|'#'*) continue ;; esac
    if [ $# -gt 0 ] && [ "${want#* "$id" }" = "$want" ]; then continue; fi
    ran=$((ran+1))
    d=$(mktemp -d "$BASE/seedvis-$id.XXXXXX") || exit 1
    ( cd "$d" && setup ) < /dev/null
    typed_now=$(cd "$d" && eval "printf '%s' \"$typed\"")
    marker_now=$(cd "$d" && eval "printf '%s' \"$marker\"")
    out=$( cd "$d" && (sleep 1.5; printf '%s\n' "$typed_now"; sleep 0.5; printf '\004'; sleep 0.5; printf '\004') \
        | timeout 30 script -qec "$cmd" /dev/null 2>&1 )
    code=$?
    shown=$(printf '%s\n' "$out" | grep -c -F -- "$marker_now")
    prompt=$(printf '%s\n' "$out" | grep -m1 -o -E 'Enter [^:;]*(:|;)' || echo -)
    if [ "$class" = drain ]; then
        if [ "$shown" -ge 1 ]; then verdict=DRAINED; else verdict=NOT-DRAINED; fi
    elif [ "$shown" -ge 1 ]; then verdict=VISIBLE; else verdict=HIDDEN; fi
    printf '%s\t%s\t%s\texit=%s\tshown=%s\tprompt=%s\t%s\n' "$id" "$class" "$site" "$code" "$shown" "$prompt" "$verdict"
    if [[ -z "$marker_now" || "$verdict" != "$expected" || "$code" -ge 124 ]]; then
        echo "$id: expected $expected, got $verdict (exit $code)" >&2
        failed=1
    fi
    rm -r -- "$d"
done < "$ROWS"

if (( ran == 0 )); then echo "No rows selected" >&2; exit 1; fi
exit "$failed"
