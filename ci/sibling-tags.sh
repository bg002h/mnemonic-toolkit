#!/usr/bin/env bash
# ci/sibling-tags.sh -- the released commits behind the md, ms and mk tags the
# workflows install, and the two checks of them. This table is the one place
# the expected commits stand. Self-test: ci/sibling-tags.test.sh.
#
#   usage: bash ci/sibling-tags.sh before md|ms|mk ...
#          bash ci/sibling-tags.sh after INSTALL_ROOT md|ms|mk ...
#
# before: run ahead of the first `cargo install` of a job (an install runs the
#   package's build scripts). Each tag must still stand on the released commit.
# after: run ahead of the first use of a binary. INSTALL_ROOT/.crates.toml, the
#   record cargo keeps of what it installed (also after a cache restore), must
#   name that commit.
#
# The `--tag` of each `cargo install` line stays in the workflow, where
# sibling-pin-check reads it. A new tag changes the workflows and this table.
# SIBLING_TAGS_GIT stands in for `git` in the self-test.
set -euo pipefail

usage() {
  echo "usage: $0 before md|ms|mk ... | $0 after INSTALL_ROOT md|ms|mk ..." >&2
  exit 2
}

die() {
  echo "::error::sibling-tags: $*" >&2
  exit 1
}

# Sets repo, pkg, tag and commit.
lookup() {
  case "$1" in
    md)
      repo=descriptor-mnemonic pkg=md-cli
      tag=descriptor-mnemonic-md-cli-v0.25.0
      commit=e85c5dc979c96076757e2393770a8de96adc6ea4
      ;;
    mk)
      repo=mnemonic-key pkg=mk-cli
      tag=mk-cli-v0.21.0
      commit=ff3bebe6fb10b084a176a34b38dd38ca680aac9d
      ;;
    ms)
      repo=mnemonic-secret pkg=ms-cli
      tag=ms-cli-v0.26.0
      commit=f422eb85c774e952c52e176570d46bd025eb7fd8
      ;;
    *) usage ;;
  esac
}

mode=${1:-}
[ "$#" -gt 0 ] && shift
case "$mode" in
  before) ;;
  after)
    root=${1:-}
    [ "$#" -gt 0 ] && shift
    ;;
  *) usage ;;
esac
[ "$#" -gt 0 ] || usage

for tool in "$@"; do
  lookup "$tool"
  url="https://github.com/bg002h/$repo"
  if [ "$mode" = before ]; then
    refs=$("${SIBLING_TAGS_GIT:-git}" ls-remote "$url" "refs/tags/$tag" "refs/tags/$tag^{}")
    # An annotated tag's commit is its peeled (^{}) line, a plain tag's the only line.
    got=$(awk '/\^\{\}$/ { peeled = $1; next } { plain = $1 } END { print peeled ? peeled : plain }' <<<"$refs")
    [ "$got" = "$commit" ] || die "$repo tag $tag is at '$got', released at $commit"
    echo "ok $repo tag $tag is at $commit"
  else
    file="$root/.crates.toml"
    [ -f "$file" ] || die "no $file"
    got=$(grep -E "^\"$pkg " "$file" || true)
    case "$got" in
      *$'\n'*) die "$file records $pkg more than once" ;;
      *"(git+$url?tag=$tag#$commit)\""*) echo "ok $pkg installed from $commit" ;;
      *) die "$file does not record $pkg from $url at $tag, commit $commit; it has: '$got'" ;;
    esac
  fi
done
