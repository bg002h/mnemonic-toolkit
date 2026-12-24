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
      tag=descriptor-mnemonic-md-cli-v0.26.0
      commit=7a8fb7fe85c190d5b95e201a186c7cb8f8182f42
      ;;
    mk)
      repo=mnemonic-key pkg=mk-cli
      tag=mk-cli-v0.22.0
      commit=dfa7a349f2b9eb0b7d9cc6070ca999d241d54bfe
      ;;
    ms)
      repo=mnemonic-secret pkg=ms-cli
      tag=ms-cli-v0.26.1
      commit=8f6b0dfe51a697cef95fb6475622609935a1c8b2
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
    # ls-remote matches its pattern against the END of a ref name, so another
    # ref can come back beside the tag. Only the two exact names are taken; any
    # other line refuses. An annotated tag's commit is its peeled (^{}) line, a
    # lightweight tag's the plain one.
    plain='' peeled=''
    while IFS= read -r l; do
      [ -n "$l" ] || continue
      [[ $l =~ ^([0-9a-f]{40})$'\t'(.+)$ ]] || die "$repo: ls-remote printed a line of another shape: '$l'"
      case "${BASH_REMATCH[2]}" in
        "refs/tags/$tag") plain=${BASH_REMATCH[1]} ;;
        "refs/tags/$tag^{}") peeled=${BASH_REMATCH[1]} ;;
        *) die "$repo: ls-remote returned another ref beside $tag: '${BASH_REMATCH[2]}'" ;;
      esac
    done <<<"$refs"
    [ -n "$plain" ] || die "$repo has no ref refs/tags/$tag"
    got=${peeled:-$plain}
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
