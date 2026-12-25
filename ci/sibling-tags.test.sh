#!/usr/bin/env bash
# ci/sibling-tags.test.sh -- self-test of ci/sibling-tags.sh. No network: a
# stand-in for `git ls-remote` answers, and the .crates.toml files are made here.
#
#   usage: bash ci/sibling-tags.test.sh
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
S="$here/sibling-tags.sh"
TMP=$(mktemp -d "${SIBLING_TAGS_TEST_TMP:-${TMPDIR:-/tmp}/sibling-tags-test}.XXXXXX")
trap 'rm -r -- "$TMP"' EXIT

MD_C=5be95b0443071c3e93a172de0874a53d12d98ec2
MK_C=cd73441a2f335ffca1f7d93c77ac437c8f5f76e0
MS_C=59a84ccf63331c391e2ef6c0e61ccd5037c26066
BAD=0000000000000000000000000000000000000000
MD_T=descriptor-mnemonic-md-cli-v0.27.0
MK_T=mk-cli-v0.23.0
MS_T=ms-cli-v0.28.0

# The stand-in: `ls-remote URL REF REF^{}` prints a tag on $FAKE_<tool>, an
# annotated one (tag object, then the peeled commit) unless FAKE_SHAPE=light
# (the plain line only) or FAKE_SHAPE=peeled (the peeled line only). FAKE_PRE
# and FAKE_POST are whole lines printed ahead of and behind it.
cat >"$TMP/git" <<'STUB'
#!/usr/bin/env bash
ref=$3
case "$2" in
  */descriptor-mnemonic) c=$FAKE_MD ;;
  */mnemonic-key) c=$FAKE_MK ;;
  */mnemonic-secret) c=$FAKE_MS ;;
  *) exit 3 ;;
esac
[ -z "${FAKE_PRE:-}" ] || printf '%s\n' "$FAKE_PRE"
if [ -n "$c" ]; then
  case "${FAKE_SHAPE:-annotated}" in
    light) printf '%s\t%s\n' "$c" "$ref" ;;
    peeled) printf '%s\t%s^{}\n' "$c" "$ref" ;;
    *)
      printf '1111111111111111111111111111111111111111\t%s\n' "$ref"
      printf '%s\t%s^{}\n' "$c" "$ref"
      ;;
  esac
fi
[ -z "${FAKE_POST:-}" ] || printf '%s\n' "$FAKE_POST"
STUB
chmod +x "$TMP/git"

pass=0
fail=0
row() { # name, expected status, command...
  local name=$1 want=$2 got=0
  shift 2
  "$@" >"$TMP/out" 2>&1 || got=$?
  if [ "$got" = "$want" ]; then
    pass=$((pass + 1))
    echo "ok   $name"
  else
    fail=$((fail + 1))
    echo "FAIL $name: exit $got, want $want"
    sed 's/^/     /' "$TMP/out"
  fi
}

before() { # md-commit mk-commit ms-commit tool...
  local a=$1 b=$2 c=$3
  shift 3
  FAKE_MD=$a FAKE_MK=$b FAKE_MS=$c SIBLING_TAGS_GIT="$TMP/git" bash "$S" before "$@"
}

crates() { # dir, line...
  mkdir -p "$TMP/$1"
  local d=$1
  shift
  { echo '[v1]'; printf '%s\n' "$@"; } >"$TMP/$d/.crates.toml"
}
line() { # pkg version repo tag commit
  printf '"%s %s (git+https://github.com/bg002h/%s?tag=%s#%s)" = ["x"]' "$@"
}
MD_L=$(line md-cli 0.27.0 descriptor-mnemonic "$MD_T" "$MD_C")
MK_L=$(line mk-cli 0.23.0 mnemonic-key "$MK_T" "$MK_C")
MS_L=$(line ms-cli 0.28.0 mnemonic-secret "$MS_T" "$MS_C")

row before_all_tags_on_their_commits 0 before "$MD_C" "$MK_C" "$MS_C" mk md ms
row before_md_tag_moved 1 before "$BAD" "$MK_C" "$MS_C" mk md ms
row before_mk_tag_moved 1 before "$MD_C" "$BAD" "$MS_C" mk md ms
row before_ms_tag_moved 1 before "$MD_C" "$MK_C" "$BAD" mk md ms
row before_tag_missing 1 before "" "$MK_C" "$MS_C" md
row before_unknown_tool 2 before "$MD_C" "$MK_C" "$MS_C" mt
row before_no_tool 2 before "$MD_C" "$MK_C" "$MS_C"
row unknown_mode 2 bash "$S" sometime md

# `git ls-remote` matches a pattern against the END of a ref name, so a ref such
# as refs/tags/aa/refs/tags/<tag> comes back with the real one. Each decoy here
# carries the released commit.
decoy() { # prefix
  printf '%s\trefs/tags/%s/refs/tags/%s\n%s\trefs/tags/%s/refs/tags/%s^{}' \
    "$MD_C" "$1" "$MD_T" "$MD_C" "$1" "$MD_T"
}
shaped() { # shape pre post md-commit
  FAKE_SHAPE=$1 FAKE_PRE=$2 FAKE_POST=$3 before "$4" "$MK_C" "$MS_C" md
}
row before_annotated_tag 0 shaped annotated "" "" "$MD_C"
row before_lightweight_tag 0 shaped light "" "" "$MD_C"
row before_lightweight_tag_moved 1 shaped light "" "" "$BAD"
row before_decoy_ahead_of_a_moved_tag 1 shaped annotated "$(decoy aa)" "" "$BAD"
row before_decoy_behind_a_moved_tag 1 shaped annotated "" "$(decoy zz)" "$BAD"
row before_decoy_behind_a_moved_lightweight_tag 1 shaped light "" "$(decoy zz)" "$BAD"
row before_decoy_ahead_of_a_good_tag 1 shaped annotated "$(decoy aa)" "" "$MD_C"
row before_decoy_behind_a_good_tag 1 shaped annotated "" "$(decoy zz)" "$MD_C"
row before_decoy_and_no_tag 1 shaped annotated "" "$(decoy zz)" ""
row before_peeled_line_without_the_plain_one 1 shaped peeled "" "" "$MD_C"
row before_line_of_another_shape 1 shaped annotated "" "warning: something" "$MD_C"

crates good "$MD_L" "$MK_L" "$MS_L"
row after_all_recorded 0 bash "$S" after "$TMP/good" mk md ms
crates moved "$(line md-cli 0.27.0 descriptor-mnemonic "$MD_T" "$BAD")" "$MK_L" "$MS_L"
row after_other_commit 1 bash "$S" after "$TMP/moved" mk md ms
crates absent "$MK_L" "$MS_L"
row after_package_not_recorded 1 bash "$S" after "$TMP/absent" mk md ms
crates twice "$MD_L" "$(line md-cli 0.24.0 descriptor-mnemonic "$MD_T" "$BAD")"
row after_package_recorded_twice 1 bash "$S" after "$TMP/twice" md
crates fork "$(line md-cli 0.27.0 elsewhere "$MD_T" "$MD_C")"
row after_other_repository 1 bash "$S" after "$TMP/fork" md
row after_no_crates_toml 1 bash "$S" after "$TMP/nowhere" md
row after_no_tool 2 bash "$S" after "$TMP/good"

# The workflows and the table name the same tags, and every sibling install is
# --locked. Each workflow that installs also runs both modes.
lines=$(grep -hE 'cargo install .*--git https://github.com/bg002h/(descriptor-mnemonic|mnemonic-key|mnemonic-secret) ' "$here"/../.github/workflows/*.yml)
table=$(printf '%s\n' "$MD_T" "$MK_T" "$MS_T" | sort)
row workflow_tags_match_the_table 0 test "$(echo "$lines" | grep -oE -- '--tag [^ ]+' | awk '{print $2}' | sort -u)" = "$table"
row workflow_installs_are_locked 1 grep -v -- 'cargo install --locked ' <<<"$lines"
words() { tr ' ' '\n' | grep . | sort -u | tr '\n' ' ' || true; }
for f in "$here"/../.github/workflows/*.yml; do
  grep -qE 'cargo install .*--git https://github.com/bg002h/(descriptor-mnemonic|mnemonic-key|mnemonic-secret) ' "$f" || continue
  wf=$(basename "$f" .yml)
  # Both checks must name every tool the workflow installs.
  installed=$({ grep -E 'cargo install ' "$f" | grep -oE ' (md|mk|ms)-cli( |$)' | sed 's/-cli//'; } | words)
  row "before_names_the_installs_in_$wf" 0 test "$(sed -n 's/.*ci\/sibling-tags\.sh before //p' "$f" | words)" = "$installed"
  row "after_names_the_installs_in_$wf" 0 test "$(sed -n 's/.*ci\/sibling-tags\.sh after "[^"]*" //p' "$f" | words)" = "$installed"
  first=$(grep -n 'cargo install --locked --git' "$f" | head -n1 | cut -d: -f1 || true)
  last=$(grep -n 'cargo install --locked --git' "$f" | tail -n1 | cut -d: -f1 || true)
  b=$(grep -n 'ci/sibling-tags.sh before ' "$f" | cut -d: -f1 || true)
  a=$(grep -n 'ci/sibling-tags.sh after ' "$f" | cut -d: -f1 || true)
  row "order_in_$wf" 0 test "${b:-999999}" -lt "${first:-0}" -a "${a:-0}" -gt "${last:-999999}"
done

echo "sibling-tags.test: $pass passed, $fail failed"
[ "$fail" -eq 0 ]
