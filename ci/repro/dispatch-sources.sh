#!/usr/bin/env bash
# Direct toolkit dispatch has no caller to supply the sibling git pins.
# Read the checked-out lock, emitting only validated source names and revisions.
set -euo pipefail
sources=()
for repo in descriptor-mnemonic mnemonic-key mnemonic-secret mnemonic-transaction; do
  url="https://github.com/bg002h/$repo"
  rev=$(sed -nE "s|^source = \"git[+]https://github[.]com/bg002h/$repo[?]rev=([0-9a-f]{40})#\\1\"$|\\1|p" Cargo.lock | sort -u)
  if [[ ! $rev =~ ^[a-f0-9]{40}$ ]]; then
    echo "Expected one locked revision for $repo" >&2
    exit 1
  fi
  sources+=("$url@$rev")
done
printf '%s\n' "${sources[*]}"
