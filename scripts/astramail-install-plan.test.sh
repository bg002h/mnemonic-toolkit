#!/bin/sh
# Only inspect the printed plan. Never write to either install location.
set -eu
plan() { sh "$(dirname "$0")/install.sh" --dry-run --from-source "$@"; }
for order in before after; do
    if [ "$order" = before ]; then
        out=$(plan --no-gui --exclude md --exclude=mk)
    else
        out=$(plan --exclude=md --exclude mk --no-gui)
    fi
    for name in mnemonic-gui md mk; do
        printf '%s\n' "$out" | grep -Eq "^skip +$name$"
    done
    printf '%s\n' "$out" | grep -Eq '^install +mnemonic '
done
root="$PWD/trial root"
for style in default before after; do
    case "$style" in
        default) set -- --root "$root"; expected="$root/share/man/man1" ;;
        before) set -- --man-dir "$root/pages" --root="$root"; expected="$root/pages" ;;
        after) set -- --root "$root" --man-dir="$root/pages"; expected="$root/pages" ;;
    esac
    out=$(plan --only mnemonic "$@")
    printf '%s\n' "$out" | grep -F "gen-man --out \"$expected\"" >/dev/null
done
