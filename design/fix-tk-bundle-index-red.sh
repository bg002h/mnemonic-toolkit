#!/usr/bin/env bash
# RED/GREEN probe for design/FIX_tk_bundle-index_1130.md.
# Usage: design/fix-tk-bundle-index-red.sh <path-to-mnemonic-binary>
# Prints one line per row: "<row> rc=<exit> <facts>", where the facts are
# `mismatch=<count of "bundle mismatch" lines on stderr>` for a bundle row and
# `result=<verify result line> fails=<comma list of failing check names>` for a
# verify-bundle row; C1/C2 also print the cards they pin.
# Covers: CLI rows R1-R5, controls C1-C2 and manual rows D1-D3 of the FIX doc
# (D1-D3 type chapter 33's descriptors as printed, on signet, with no `@N.path=`). Does NOT cover:
# R6 (the error.rs unit test; run it with nextest), the in-crate self-check
# unit tests, restore/md decode numbering, or GUI paths.
# Signet only; BIP-39 public test vectors only (phrases passed by @env:, never argv).
set -u
B=${1:?usage: $0 <mnemonic-binary>}
export SEED_0='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'
export SEED_1='legal winner thank year wave sausage worth useful legal winner thank yellow'
export SEED_2='letter advice cage absurd amount doctor acoustic avoid letter advice cage above'
export SEED_3='zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong'
export SEED_4='jelly better achieve collect unaware mountain thought cargo oxygen act hood bridge'
P="m/87'/1'/0'"
TR_AT2="tr(@2/<0;1>/*,sortedmulti_a(2,@0/<0;1>/*,@1/<0;1>/*))"
TR_AT0="tr(@0/<0;1>/*,sortedmulti_a(2,@1/<0;1>/*,@2/<0;1>/*))"
WSH_AT1="wsh(sortedmulti(2,@1/<0;1>/*,@0/<0;1>/*,@2/<0;1>/*))"
LEAF="tr(@4/*,{multi_a(2,@0/*,@1/*,@2/*),and_v(v:older(52596),pk(@3/*))})"
T=$(mktemp -d)
trap 'rm -r "$T"' EXIT

seeds() { # seeds <count> <with-path:0|1>
  local i
  for ((i = 0; i < $1; i++)); do
    printf '%s\n' --slot "@$i.phrase=@env:SEED_$i"
    if [ "$2" = 1 ]; then printf '%s\n' --slot "@$i.path=$P"; fi
  done
}
brow() { # brow <name> <descriptor> <slots-file> [extra...]
  local name=$1 d=$2 s=$3 rc; shift 3
  mapfile -t S <"$s"
  "$B" bundle --network signet --descriptor "$d" "${S[@]}" "$@" >"$T/out" 2>"$T/err"; rc=$?
  printf '%s rc=%s mismatch=%s\n' "$name" "$rc" "$(grep -c 'bundle mismatch' "$T/err")"
  grep -E "bundle mismatch|^error:" "$T/err" | cut -c1-120
}
vrow() { # vrow <name> <descriptor> <slots-file> <bundle-json>
  local name=$1 d=$2 s=$3 j=$4 rc
  mapfile -t S <"$s"
  "$B" verify-bundle --network signet --descriptor "$d" "${S[@]}" --bundle-json "$j" >"$T/vout" 2>"$T/verr"; rc=$?
  printf '%s rc=%s result=%s fails=%s\n' "$name" "$rc" "$(grep '^result:' "$T/vout")" \
    "$(grep ': fail' "$T/vout" | cut -d: -f1 | paste -sd, -)"
}
mkjson() { # mkjson <descriptor> <slots-file> <out>
  mapfile -t S <"$2"
  "$B" bundle --network signet --descriptor "$1" "${S[@]}" --json >"$3" 2>/dev/null
  echo $? >"$3.rc"
}

seeds 3 1 >"$T/s3p"
seeds 3 0 >"$T/s3"
seeds 5 1 >"$T/s5p"

brow R1-selfcheck-tr-at2 "$TR_AT2" "$T/s3p" --self-check
mkjson "$TR_AT2" "$T/s3p" "$T/at2.json"
vrow R2-verify-tr-at2 "$TR_AT2" "$T/s3p" "$T/at2.json"
brow R3a-selfcheck-wsh-at1 "$WSH_AT1" "$T/s3" --self-check
mkjson "$WSH_AT1" "$T/s3" "$T/wsh.json"
vrow R3b-verify-wsh-at1 "$WSH_AT1" "$T/s3" "$T/wsh.json"
brow R4-selfcheck-multi-leaf "$LEAF" "$T/s5p" --self-check

# R5: watch-only. Build from the three typed xpubs, then verify with typed @0 and @1 swapped.
xp() { jq -r ".multisig.cosigners[$1].xpub" "$T/at2.json"; }
fp() { jq -r ".multisig.cosigners[$1].master_fingerprint" "$T/at2.json"; }
wo() { # wo <typed-0 source> <typed-1 source> <typed-2 source>
  local i=0 c
  for c in "$@"; do
    printf '%s\n' --slot "@$i.xpub=$(xp "$c")" --slot "@$i.fingerprint=$(fp "$c")" --slot "@$i.path=$P"
    i=$((i + 1))
  done
}
wo 0 1 2 >"$T/wo"
wo 1 0 2 >"$T/wo-swapped"
mkjson "$TR_AT2" "$T/wo" "$T/wo.json"
vrow R5-verify-watch-only-swapped "$TR_AT2" "$T/wo-swapped" "$T/wo.json"

# Manual rows: chapter 33's descriptors as printed (no path given: chosen origin, exit 4 when the self-check passes).
seeds 5 0 >"$T/s5"
brow D1-manual-tr-at2-keypath "tr(@2/*,sortedmulti_a(2,@0/*,@1/*))" "$T/s3" --self-check
brow D2a-manual-five-key-as-printed-today "tr(@0,sortedmulti_a(3,@1,@2,@3,@4))" "$T/s5" --self-check
brow D2b-manual-five-key-new "tr(@0/*,sortedmulti_a(3,@1/*,@2/*,@3/*,@4/*))" "$T/s5" --self-check
brow D3-manual-multi-leaf "$LEAF" "$T/s5" --self-check

# Controls: unchanged before and after the fix.
brow C1-selfcheck-tr-at0 "$TR_AT0" "$T/s3p" --self-check
printf 'C2-cards rc=%s mk1[0][0]=%s md1[0]=%s fp0=%s\n' "$(cat "$T/at2.json.rc")" \
  "$(jq -r '.mk1[0][0]' "$T/at2.json")" "$(jq -r '.md1[0]' "$T/at2.json")" "$(fp 0)"
