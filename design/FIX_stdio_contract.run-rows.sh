#!/bin/bash
# FIX_stdio_contract rows runner (mnemonic-toolkit). Author: Claude Opus 5.5 (claude-opus-5-5), 2026-12-10.
# Shape copied from mnemonic-transaction design/FIX_stdio_contract.run-rows.sh (mt#50), plus a fixture setup.
#
# usage: design/FIX_stdio_contract.run-rows.sh ROWS BIN_DIR OUT [row-id ...]
# ROWS: one row per line, "ID<TAB>command"; '#' lines and empty ids are skipped. With row ids given, only those run.
# Each command runs under `bash -c` in a fresh empty directory under ${ROWTMP:-/scratch/cache/tmp/run-rows}, with
# BIN_DIR first on PATH (a row names the binary by its bare name, `mnemonic`, as the FIX doc prints it), stdin
# /dev/null, umask 022, LC_ALL=C.UTF-8, and the fixtures of setup() below in that directory and environment.
# Prints per row: the id, the command, its exit code, stdout and stderr (each capped at 12 lines).
# The rows file is read on fd 3 (mt#50 / md#99: rows read on fd 0 went missing after a pty row).
# Does NOT cover: macOS or Windows (the rows are Linux-only: /dev/stdout, os error texts, symlinks, file modes);
# a terminal on stdin (no row needs one); timing.
set -u
rows=$1 bindir=$(cd "$2" && pwd) out=$3
shift 3
want=" $* "
here=$(cd "$(dirname "$0")" && pwd)
base=${ROWTMP:-/scratch/cache/tmp/run-rows}
mkdir -p "$base" || exit 2
# Public test data only. PH: BIP-39 all-zero vector (12 words); P11: its first 11 words; MS1: the ms1 card of PH
# (FIX_in_dash_stdin rows); S1: SLIP-39 test vector 1 share (passphrase TREZOR, master secret
# bb54aac4b89dc868ba37d9cc21b2cece); CT/PW: the Electrum field-encryption vector of tests/cli_electrum_decrypt.rs.
export PH='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'
export P11='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon'
export MS1=ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
export S1='duckling enlarge academic academic agency result length solution fridge kidney coal piece deal husband erode duke ajar critical decision keyboard'
export CT='ABEiM0RVZneImaq7zN3u/zY0181f7qAY/NWiVQFLdHE='
export LC_ALL=C.UTF-8
setup() {
    printf 'old\n' > old.txt
    printf 'test-password\n' > pw.txt
    printf '%s\n' "$PH" > phrase.txt
    printf '%s\n' "$P11" > p11.txt
    printf '%s\n' "$MS1" > ms1.txt
    printf '%s\n' "$S1" > s.txt
    printf '\357\273\277%s\n' "$MS1" > bom.txt
    printf '\357\273\277\357\273\277%s\n' "$MS1" > bom2.txt
    printf '%s\n\357\273\277%s\n' "$MS1" "$MS1" > bomline2.txt
    printf 'x\377y\n' > bad.txt
    mkdir dd
    cp "$here/FIX_stdio_contract.v0.txt" v0.txt
    { printf '\357\273\277'; cat v0.txt; } > bomv0.txt
    mnemonic seed-xor split --from phrase=- --shares 2 --deterministic-from-master < phrase.txt > xor.txt 2>/dev/null
    mnemonic seedqr encode --from phrase=- < phrase.txt > qr.txt 2>/dev/null
}
: > "$out"
while IFS=$'\t' read -r -u 3 id cmd; do
  [ -z "$id" ] && continue
  case "$id" in \#*) continue ;; esac
  if [ -n "$*" ] && [ "${want#* "$id" }" = "$want" ]; then continue; fi
  d=$(mktemp -d "$base/row.XXXXXX") || exit 2
  ( cd "$d" && umask 022 && PATH="$bindir:$PATH" && setup && export X1=$(sed -n 1p xor.txt) X2=$(sed -n 2p xor.txt) \
      && env -u DISPLAY -u WAYLAND_DISPLAY bash -c "$cmd" >"$d.out" 2>"$d.err"; echo $? >"$d.rc" ) </dev/null
  {
    echo "### $id"
    echo "\$ $cmd"
    echo "exit=$(cat "$d.rc")"
    echo "--- stdout"; head -12 "$d.out"
    echo "--- stderr"; head -12 "$d.err"
  } >>"$out"
  rm -r -- "$d" "$d.out" "$d.err" "$d.rc"
done 3<"$rows"
