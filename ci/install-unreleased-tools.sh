#!/usr/bin/env bash
# ci/install-unreleased-tools.sh -- build md, ms and mk for the doc and
# differential workflows from fixed commits instead of release tags.
#
#   usage: bash ci/install-unreleased-tools.sh md|ms|mk ...
#
# `cargo install` honours CARGO_INSTALL_ROOT, which the calling step sets.
#
# TEMPORARY. The released tags write the card format from before the version
# rule, and this tree's `mnemonic` refuses it. This file ends at the first
# release tags after that format change (plan step 8a): put the `--tag` lines
# back in manual.yml, quickstart.yml, technical-manual.yml and
# cross-tool-differential.yml, at scripts/install.sh's pins, and delete this
# file with its mentions in those workflows. While these commits stand in for
# tags, ci/sibling-pin-check has no line to compare in those four workflows.
#
# The commits are the merged revisions, one place for all four workflows.
# mnemonic-gui's manual is not built from them: it describes a released GUI.
set -euo pipefail

MD_REV=dca903fc4ff0954ff81fddf5d7e34582e72d9cf8
MS_REV=42befa0450d11c8885800bad27a9d3eb545a12b5
MK_REV=a4e28217c30c43dc0c2f51e91256820b138732d6

[ "$#" -gt 0 ] || { echo "usage: $0 md|ms|mk ..." >&2; exit 2; }

for tool in "$@"; do
  case "$tool" in
    md) cargo install --locked --git https://github.com/bg002h/descriptor-mnemonic --rev "$MD_REV" md-cli --features cli-compiler ;;
    ms) cargo install --locked --git https://github.com/bg002h/mnemonic-secret --rev "$MS_REV" ms-cli ;;
    mk) cargo install --locked --git https://github.com/bg002h/mnemonic-key --rev "$MK_REV" mk-cli ;;
    *) echo "$0: unknown tool '$tool' (md, ms or mk)" >&2; exit 2 ;;
  esac
done
