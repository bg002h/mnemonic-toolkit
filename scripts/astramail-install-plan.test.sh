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
