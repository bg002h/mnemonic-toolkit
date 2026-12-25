#!/bin/sh
# install-assets.test.sh — every platform mapping in scripts/install.sh names a
# real asset of the PINNED release, and that release's SHA256SUMS* lists it
# (F-676). NEEDS NETWORK (plain HTTPS to github.com; no API, no token).
#
# For each platform the installer knows, it asks `install.sh --list` which
# asset each component would download (so this tests the real mapping code,
# not a copy), then:
#   * the asset URL must resolve (HTTP 200 after redirects);
#   * exactly one of the release's SHA256SUMS* files must list it by name.
# The platforms/components WITHOUT a binary are asserted explicitly too, so a
# mapping that silently returns "none" (a typo in a case arm) fails here.
#
# Run it whenever a pin in component_info moves: the repos name their assets
# differently and a release can change its naming.
#
# Usage: sh scripts/install-assets.test.sh
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
INSTALL_SH="$here/install.sh"
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT

fail=0
ok()  { printf '  ok   %s\n' "$1"; }
bad() { printf '  FAIL %s\n' "$1"; fail=1; }

PLATFORMS="linux-x86_64-gnu linux-x86_64-musl linux-aarch64-gnu linux-aarch64-musl macos-x86_64 macos-aarch64 windows-x86_64 freebsd-x86_64"
# component@platform pairs that have NO binary in the pinned releases.
EXPECT_NONE="md@linux-x86_64-musl mnemonic-gui@linux-x86_64-musl mnemonic-gui@linux-aarch64-musl mnemonic@freebsd-x86_64 md@freebsd-x86_64 ms@freebsd-x86_64 mk@freebsd-x86_64 mt@freebsd-x86_64 me@freebsd-x86_64 mnemonic-gui@freebsd-x86_64"
SUMS_FILES=$(sed -n 's/^SUMS_FILES="\(.*\)"$/\1/p' "$INSTALL_SH")
[ -n "$SUMS_FILES" ] || { echo "cannot read SUMS_FILES from install.sh" >&2; exit 1; }

# repo URL + tag per component, from the table itself.
base_of() {
    sed -n "s/.*echo \"[a-z-]*|\(https:[^|]*\)|\([^|]*\)|$1|.*/\1\/releases\/download\/\2/p" "$INSTALL_SH"
}

# Signed releases, BOTH directions (review I1):
#   * the pinned release publishes <sums>.minisig -> first_signed <component>
#     must be filled and <= the pin. Otherwise a stripped signature on this
#     SIGNED release would be accepted as "predates signed releases".
#   * first_signed says the pin is signed -> the .minisig must be published.
# signed_pin_gate is the rule; scripts/install-assets-gate.test.sh exercises
# (and mutation-tests) it offline.
eval "$(sed -n '/^first_signed() {/,/^}/p; /^version_ge() {/,/^}/p; /^version_of() {/,/^}/p; /^sidecars_of() {/,/^}/p' "$INSTALL_SH")"
command -v first_signed >/dev/null 2>&1 && command -v version_ge >/dev/null 2>&1 \
    || { echo "cannot read first_signed / version_ge from install.sh" >&2; exit 1; }

# signed_pin_gate <component> <pinned version> <.minisig published: yes|no>
# echoes "ok <why>" or "bad <why>".
signed_pin_gate() {
    _g_first=$(first_signed "$1")
    if [ "$3" = yes ]; then
        if [ -z "$_g_first" ]; then
            echo "bad $1 $2 publishes a .minisig but first_signed $1 is empty; set it to a version <= $2 in install.sh, or a stripped signature on this release is accepted as unsigned"
        elif ! version_ge "$2" "$_g_first"; then
            echo "bad $1 $2 publishes a .minisig but first_signed $1 is $_g_first, above the pin"
        else
            echo "ok $1 $2: signed, first_signed $_g_first <= pin"
        fi
    else
        if [ -n "$_g_first" ] && version_ge "$2" "$_g_first"; then
            echo "bad $1 $2 publishes no .minisig, but install.sh says $1 is signed from $_g_first"
        else
            echo "ok $1 $2: unsigned release, first_signed '${_g_first}' does not cover it"
        fi
    fi
}
sigchecked=0

echo "[install-assets.test] $INSTALL_SH"
checked=0
for p in $PLATFORMS; do
    # glibc pinned high: this checks the mapping, not this host's glibc floor.
    MNEMONIC_INSTALL_PLATFORM="$p" MNEMONIC_INSTALL_GLIBC=99.0 sh "$INSTALL_SH" --list > "$T/list"
    for n in mnemonic md ms mk mt me mnemonic-gui; do
        asset=$(awk -v n="$n" '$1 == n { print $NF }' "$T/list")
        case " $EXPECT_NONE " in
            *" $n@$p "*)
                if [ "$asset" = "source)" ]; then ok "$n@$p: no binary (expected; builds from source)"
                else bad "$n@$p: expected no binary, installer maps it to '$asset'"; fi
                continue ;;
        esac
        if [ "$asset" = "source)" ] || [ -z "$asset" ]; then
            bad "$n@$p: installer has no binary mapping, but one is expected"
            continue
        fi
        base=$(base_of "$n")
        [ -n "$base" ] || { bad "$n: cannot read its repo/tag from install.sh"; continue; }
        if ! curl -fsSLI --proto '=https' -o /dev/null "$base/$asset"; then
            bad "$n@$p: $base/$asset does not resolve"
            continue
        fi
        hits=""
        for s in $SUMS_FILES; do
            key=$(echo "$base/$s" | tr '/:' '__')
            if [ ! -e "$T/$key" ] && [ ! -e "$T/$key.404" ]; then
                # Share successful manifests and definitive misses across platforms.
                # A timeout or a server error must leave the next platform free to retry.
                if ! status=$(curl --retry 3 -fsSL --proto '=https' -w '%{http_code}' -o "$T/$key" "$base/$s" 2>/dev/null); then
                    rm -f "$T/$key"
                    if [ "$status" = 404 ]; then : > "$T/$key.404"; fi
                fi
            fi
            [ -e "$T/$key" ] || continue
            if awk -v a="$asset" '$2 == a || $2 == "*" a { f = 1 } END { exit !f }' "$T/$key"; then
                hits="$hits $s"
            fi
        done
        set -- $hits
        if [ $# -eq 1 ]; then
            ok "$n@$p: $asset (listed in $1)"
            checked=$((checked + 1))
            tag=${base##*/}; ver=$(version_of "$tag")
            if curl -fsSLI --proto '=https' -o /dev/null "$base/$1.minisig"; then pub=yes; else pub=no; fi
            verdict=$(signed_pin_gate "$n" "$ver" "$pub")
            case "$verdict" in
                ok\ *) ok "$n@$p: ${verdict#ok }"; sigchecked=$((sigchecked + 1)) ;;
                *)     bad "$n@$p: ${verdict#bad }" ;;
            esac
        else
            bad "$n@$p: $asset listed in $# SHA256SUMS files (want exactly 1):${hits:- none}"
        fi
    done
done

# ── glibc floors: re-measure every Linux asset ───────────────────────────
# A glibc-dynamic asset must declare, in install.sh's glibc_floor, exactly the
# newest GLIBC_x.y it needs (readelf -V; arch-independent). A static asset must
# declare none. This is what catches a pin bump that raises a floor, or a
# release that turns a static build dynamic.
eval "$(sed -n '/^glibc_floor() {/,/^}/p' "$INSTALL_SH")"
command -v glibc_floor >/dev/null 2>&1 || { bad "cannot read glibc_floor from install.sh"; }
floors=0
for p in linux-x86_64-gnu linux-aarch64-gnu linux-x86_64-musl linux-aarch64-musl; do
    MNEMONIC_INSTALL_PLATFORM="$p" MNEMONIC_INSTALL_GLIBC=99.0 sh "$INSTALL_SH" --list > "$T/list"
    for n in mnemonic md ms mk mt me mnemonic-gui; do
        asset=$(awk -v n="$n" '$1 == n { print $NF }' "$T/list")
        [ "$asset" = "source)" ] && continue
        f="$T/dl/$asset"
        if [ ! -e "$f" ]; then
            mkdir -p "$T/dl"
            curl -fsSL --proto '=https' -o "$f" "$(base_of "$n")/$asset" || { bad "$n@$p: cannot download $asset"; continue; }
        fi
        x="$T/x/$asset"; mkdir -p "$x"; tar -xzf "$f" -C "$x"
        b=$(find "$x" -type f -name "$n" | head -n1)
        [ -n "$b" ] || { bad "$n@$p: no '$n' in $asset"; continue; }
        # A sidecar ships in the same archive and must be static.
        for sc in $(sidecars_of "$n"); do
            s=$(find "$x" -type f -name "$sc" | head -n1)
            if [ -z "$s" ]; then bad "$n@$p: no '$sc' in $asset"
            elif readelf -d "$s" 2>/dev/null | grep -q '(NEEDED)'; then bad "$n@$p: $sc in $asset is not static"
            else ok "$n@$p: $sc static"; floors=$((floors + 1)); fi
        done
        want=$(glibc_floor "$n" "$p")
        if readelf -d "$b" 2>/dev/null | grep -q '(NEEDED)'; then
            got=$(readelf -V "$b" 2>/dev/null | grep -oE 'GLIBC_[0-9]+\.[0-9]+(\.[0-9]+)?' \
                  | sed 's/^GLIBC_//' | sort -t. -k1,1n -k2,2n -k3,3n | tail -n1 | cut -d. -f1,2)
            if [ -n "$got" ] && [ "$got" = "$want" ]; then ok "$n@$p: glibc-dynamic, floor $got declared"
            else bad "$n@$p: $asset needs glibc ${got:-?}, install.sh declares '${want:-none}'"; fi
        else
            if [ -z "$want" ]; then ok "$n@$p: static, no floor declared"
            else bad "$n@$p: $asset is static but install.sh declares floor $want"; fi
        fi
        floors=$((floors + 1))
    done
done
# 6 CLIs x 4 Linux platforms + 2 glibc GUIs, minus md on x86_64 musl, plus
# me's me-preview sidecar on the 4 Linux platforms.
if [ "$floors" -eq 29 ]; then ok "$floors Linux binaries checked for their glibc floor"
else bad "only $floors of 29 Linux binaries checked for their glibc floor"; fi

# The count is the guard against a loop that checked nothing.
want=$(( $(echo "$PLATFORMS" | wc -w) * 7 - $(echo "$EXPECT_NONE" | wc -w) ))
if [ "$checked" -eq "$want" ]; then ok "$checked of $want mapped assets verified"
else bad "only $checked of $want mapped assets verified"; fi
if [ "$sigchecked" -eq "$want" ]; then ok "$sigchecked of $want mapped assets passed the signed-pin gate (both directions)"
else bad "only $sigchecked of $want mapped assets passed the signed-pin gate"; fi

if [ "$fail" -eq 0 ]; then
    echo "[install-assets.test] OK"
else
    echo "[install-assets.test] FAILED" >&2
    exit 1
fi
