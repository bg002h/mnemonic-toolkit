#!/usr/bin/env bash
# ci/release-pins.sh FILE... -- check that release workflows name the outside
# software they run exactly, so a release does not change unless this
# repository does. FILE is a workflow, a composite action or Cross.toml:
#   1. every `uses:` is a local path (./...) or ends in a full 40-hex commit;
#   2. every `cargo install` names a version, tag, rev or path;
#   3. every image written out (`image:`, `container:`, `image =`) has a digest;
#   4. no `secrets: inherit`, and secrets are read by plain name;
#   5. a job that reads secrets.MINISIGN_SECRET_KEY uses only GitHub's own
#      actions (actions/*), restores no cache (setup-* with `cache: false`) and
#      runs none of the build and download tools listed in the pattern below;
#      and the key is not read outside a job.
# It does not look at permissions, at `--locked` on a build, or into scripts that
# a job starts. Comments do not count. Prints one line per problem, then PASS or
# FAIL.
# Exit 0 = no problem, 1 = at least one, 2 = wrong use.
set -euo pipefail
[ "$#" -gt 0 ] || { echo "usage: $0 FILE..." >&2; exit 2; }
for f in "$@"; do [ -s "$f" ] || { echo "release-pins: no such file, or empty: $f" >&2; exit 2; }; done
awk '
function bad(n, msg) { printf "%s:%d: %s\n", file, n, msg; k++ }
# The end of a job: rule 5 on the lines kept from it.
function endjob(   i) {
  if (setup != "" && !nocache) keep(setupat, setup " without cache: false")
  if (key) for (i = 1; i <= m; i++) bad(at[i], "job " job " reads the signing key and also has: " what[i])
  key = 0; m = 0; job = ""; setup = ""; nocache = 0
}
function keep(n, s) { m++; at[m] = n; what[m] = s }
# One logical line of shell or YAML, continuation lines joined.
function check(n, s,   ref, w, raw) {
  raw = s; sub(/ #.*$/, "", s)
  if (s ~ /(^|[^A-Za-z0-9_-])cargo +(\+[^ ]+ +)?install / && s !~ / --(version|tag|rev|path)[ =]/)
    bad(n, "cargo install without --version, --tag, --rev or --path")
  if (s ~ /^ *secrets: *["\047]?inherit["\047]? *$/) bad(n, "secrets: inherit")
  if (s ~ /[Ss][Ee][Cc][Rr][Ee][Tt][Ss] *\[/ || s ~ /toJSON\( *secrets/) bad(n, "secrets not read by a plain name")
  if (toupper(s) ~ /SECRETS\.MINISIGN_SECRET_KEY([^_A-Z0-9]|$)/) {
    if (!injobs) bad(n, "the signing key is read outside a job")
    key = 1
  }
  if (s ~ /^ *(image|container): *[^ {]/ && s !~ /[$][{][{]/ && s !~ /@sha256:[0-9a-f]+["\047]? *$/) bad(n, "an image without a digest")
  if (file ~ /[.]toml$/ && s ~ /(^|[ .{])image *= *["\047]/ && s !~ /@sha256:[0-9a-f]+["\047]/) bad(n, "an image without a digest")
  if (s ~ /^ *(- +)?["\047]uses/ || s ~ /[{,] *["\047]?(uses|image|secrets)["\047]? *:/ || s ~ /^ *(- +)?uses +:/) bad(n, "write uses: plainly, on a line of its own")
  if (s ~ /^ *cache: *false *$/) nocache = 1
  if (s ~ /^ *(- +)?uses:/) {
    ref = s; sub(/^ *(- +)?uses: */, "", ref); sub(/ +#.*$/, "", ref); gsub(/["\047 ]/, "", ref)
    if (ref !~ /^\.\// && ref !~ /@[0-9a-f]{40}$/) bad(n, "not a full commit: " ref)
    if (ref !~ /^actions\//) keep(n, "uses: " ref)
    if (ref ~ /^actions\/cache/) keep(n, "a cache: " ref)
    if (ref ~ /^actions\/setup-/) { setup = ref; setupat = n }
  } else if (s !~ /^ *(- +)?(name|if|description):/ && \
      match(raw, /(^|[ ;&|(\/])(cargo|cross|rustup|docker|npm|npx|pipx?3?|uvx?|nix|curl|wget|go +(run|build|install|test|generate)) +[^ ]/)) {
    w = substr(raw, RSTART, RLENGTH); sub(/^[ ;&|(\/]+/, "", w); sub(/ .*/, "", w); keep(n, w)
  }
}
FNR == 1 { endjob(); file = FILENAME; injobs = 0; part = "" }
/^ *#/ { next }
/^[A-Za-z]/ { endjob(); injobs = ($0 ~ /^jobs:/) }
injobs && /^  [A-Za-z0-9_-]+: *(#.*)?$/ { endjob(); job = $1; sub(/:.*/, "", job) }
{
  if (part == "") start = FNR
  line = $0
  if (line ~ /\\$/) { sub(/\\$/, " ", line); part = part line; next }
  check(start, part line); part = ""
}
END { endjob(); exit (k > 0) }
' "$@" && { echo "release-pins: PASS ($# file(s))"; exit 0; }
echo "release-pins: FAIL"
exit 1
