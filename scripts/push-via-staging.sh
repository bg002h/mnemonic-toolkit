#!/usr/bin/env bash
# push-via-staging.sh -- the ci/staging push ritual as a command.
#
# ONE FILE, EVERY REPO. This script is repo-agnostic: it derives the slug from
# `origin` and discovers what to wait for from the live branch-protection rule.
# Nothing in it names a repository, a context or a workflow. Keep the copies
# byte-identical; if it needs to learn something, teach it here and re-sync.
# (Unified 2026-09-17 from four copies that had drifted three generations apart:
# two repos discovered contexts, one hardcoded a single wrong one, one hardcoded
# a stale list whose own header warned it would "silently wait for the wrong
# job". Running one repo's copy inside another waited for a context that repo
# never emits.)
#
# WHY IT EXISTS. A required status check binds to a COMMIT SHA, not a branch, so
# a commit pushed straight at a protected branch carries no check when the rule
# is evaluated: GitHub reports the contexts as "expected" and the push is
# BYPASSED rather than satisfied:
#
#     remote: Bypassed rule violations for refs/heads/master:
#     remote: - 4 of 4 required status checks are expected.
#
# `strict: false` is what makes that fixable -- GitHub asks only whether the
# commit carries a passing context, not whether it is up to date. So let the SHA
# earn one on `ci/staging` first, then push the branch. This script IS the
# ritual; running it is the discipline.
#
#     scripts/push-via-staging.sh            # current branch
#     scripts/push-via-staging.sh master     # explicit
#
# IT DISCOVERS WHAT TO WAIT FOR, rather than being told. Two things went wrong
# on 2026-09-16 that a single hardcoded REQUIRED_CONTEXT cannot express:
#
#   * mnemonic-secret requires FOUR contexts. Waiting for one and pushing means
#     pushing while three are still running.
#   * the seedhammer fork's `main` is UNPROTECTED (the API returns 404). There
#     is no context to earn and no bypass is possible -- but the CI signal still
#     matters, and that repo fires THREE runs on a staging push, because
#     image.yml triggers on `push` AND on `create`. Waiting for "the" run waits
#     for whichever appeared first.
#
# So: protected -> wait for every required context. Unprotected -> wait for
# every workflow run on the SHA and require all of them green. Either way a
# FAILURE STOPS THE PUSH.
#
# A CONTEXT THAT NEVER RUNS IS NOT A CONTEXT THAT IS SLOW. Workflows are often
# path-filtered on `push`, so a commit touching only docs triggers none of them
# and the required contexts never appear at all. Waiting cannot fix that, and
# pushing anyway can only BYPASS. The script names this case specifically and
# points at the pull-request route, because those same workflows are usually
# unfiltered on `pull_request` (measured 2026-09-17 on mnemonic-toolkit, where a
# design/-only commit drew exactly one non-required job).
#
# FREEZE: no commits to the branch between invocation and completion. The tip is
# re-checked immediately before the final push and the run aborts if it moved --
# measured 2026-08-16, when two commits landed mid-window and reached the remote
# with no CI signal at all.
#
# OPTIONS ARE REFUSED, NEVER TAKEN AS A BRANCH NAME. On 2026-11-05 a reviewer ran
# `push-via-staging.sh --help`; `BRANCH="${1:-...}"` took `--help` as the branch
# and pushed HEAD to origin/ci/staging. `-h`/`--help` anywhere on the command
# line now prints the usage and exits 0 before any git or network command (so it
# works outside a repo too); any other argument starting with `-` exits 2, as do
# two or more arguments; nothing is pushed. Test: coordinator/scripts/test-push-via-staging.sh.
set -euo pipefail

usage() {
  cat <<'EOT'
push-via-staging.sh: pushes HEAD to ci/staging, waits for CI, then pushes the branch.
    scripts/push-via-staging.sh            # current branch
    scripts/push-via-staging.sh master     # explicit
EOT
}
for arg in "$@"; do
  case "$arg" in -h|--help) usage; exit 0 ;; esac
done
for arg in "$@"; do
  case "$arg" in
    -*) echo "push-via-staging.sh: unknown option '$arg'" >&2; usage >&2; exit 2 ;;
  esac
done
if [ "$#" -gt 1 ]; then
  echo "push-via-staging.sh: expected at most one branch name" >&2; usage >&2; exit 2
fi

cd "$(git rev-parse --show-toplevel)"

BRANCH="${1:-$(git rev-parse --abbrev-ref HEAD)}"
TIP="$(git rev-parse HEAD)"   # full 40 chars: an abbreviated SHA makes gh queries
                              # return empty, which reads as "nothing ran".
SLUG="$(git remote get-url origin | sed -E 's#(git@github.com:|https://github.com/)##; s#\.git$##')"
echo "== $SLUG @ $BRANCH -- staging $TIP ($(git rev-list --count "origin/$BRANCH..HEAD" 2>/dev/null || echo '?') ahead)"

# TRACKED modifications block the window; UNTRACKED files do not.
#
# Uncommitted tracked work means the tip about to be gated is not the work you
# have, and mid-window is exactly when someone commits the rest -- which is the
# 2026-08-16 failure this ritual exists to prevent. An untracked file carries
# none of that risk: it cannot reach the remote and cannot move the tip. Blocking
# on it just means a scratch directory stops a legitimate push, which is what
# happened on 2026-09-17 -- `.claude/worktrees/` aborted this script's own first
# run, and mnemonic-toolkit carries 38 untracked recon notes that would abort
# every push there forever.
#
# They are still REPORTED, because "I forgot to `git add` it" is a real mistake
# and silence would hide it.
if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
  echo "FATAL: tracked files are modified. Empty your hands before a push window." >&2
  git status --short --untracked-files=no >&2
  exit 1
fi
if [ -n "$(git ls-files --others --exclude-standard)" ]; then
  echo "== note: untracked files present -- NOT blocking, NOT pushed:"
  git ls-files --others --exclude-standard | sed 's/^/     /'
fi
# CITATION GATE on changed design docs (blocking; skipped when the repo has no
# executable scripts/plan-cite-check.sh). Moved here from mnemonic-engrave's
# retired push-master.sh, which ran it as a blocking step (decided 2026-08-18,
# mnemonic-engrave design/DoNextList.md #8). It runs HERE, locally, rather than
# in CI: CI would resolve citations against sibling repos' origin HEAD, while
# the author wrote against the local sibling state.
#
# Scope is CHANGED DOCS ONLY (origin/$BRANCH..HEAD): "a fold is authorship and
# re-earns the gate". design/agent-reports/ and design/FOLLOWUPS.md are
# excluded: reports are persisted verbatim and never edited, and FOLLOWUPS.md
# is an append-only log whose old entries cite line numbers that have since
# moved, so checking it would bill each new entry for the whole history.
# COST, STATED: citations inside new FOLLOWUPS entries and reports go unchecked.
# ALSO UNCHECKED: a branch with no origin/$BRANCH yet (the diff cannot be taken,
# so no doc is gated); this ritual is for a branch that already exists remotely.
if [ -x scripts/plan-cite-check.sh ]; then
  DOCS="$(git diff --name-only --diff-filter=d "origin/$BRANCH..HEAD" -- \
            'design/*.md' 'design/**/*.md' \
            ':(exclude)design/agent-reports/**' \
            ':(exclude)design/FOLLOWUPS.md' 2>/dev/null)" || DOCS=""
  if [ -n "$DOCS" ]; then
    echo "== citation gate: $(printf '%s\n' "$DOCS" | wc -l | tr -d ' ') changed doc(s) (agent-reports excluded)"
    # shellcheck disable=SC2086
    ./scripts/plan-cite-check.sh $DOCS >&2 \
      || { echo "FATAL: citation gate failed on changed docs -- fix the citations or qualify the paths" >&2; exit 1; }
  fi
fi
echo "== FREEZE $BRANCH now: no commits until this script finishes"

# `gh api` prints its 404 body to STDOUT, so `2>/dev/null` does not suppress it
# and a naive mapfile captures {"message":"Branch not protected"...} as one
# bogus "context" the script would then wait forever to see. The EXIT CODE is
# the honest signal: 0 protected, 1 not.
if PROT="$(gh api "repos/$SLUG/branches/$BRANCH/protection" 2>/dev/null)"; then
  mapfile -t CONTEXTS < <(printf '%s' "$PROT" | jq -r '.required_status_checks.contexts[]?')
else
  CONTEXTS=()
fi
if [ "${#CONTEXTS[@]}" -gt 0 ]; then
  echo "== required contexts (${#CONTEXTS[@]}): ${CONTEXTS[*]}"
else
  echo "== branch is NOT protected: no context to earn, so no bypass is possible."
  echo "==   The CI signal still gates this push -- every run on the SHA must be green."
fi

git push origin "HEAD:refs/heads/ci/staging"

# An empty `gh` result is a RACE, never a conclusion (measured: runs can take
# ~30 s to appear). Poll for existence before polling for completion.
#
# Runs are listed by BRANCH (ci/staging) and matched on headSha EXACTLY here, not
# with `gh run list --commit`: on 2026-12-02 that filter returned [] for runs that
# existed (run 46942303837, headSha 74047cf9..., branch ci/staging) and
# cut-release.sh --push died three times at the FATAL below.
tip_runs() {  # JSON array of the ci/staging runs whose headSha is exactly $TIP
  gh run list --repo "$SLUG" --branch ci/staging --limit 100 \
    --json databaseId,name,status,conclusion,headSha \
    --jq "[.[]|select(.headSha==\"$TIP\")]"
}
for _ in $(seq 1 30); do
  [ "$(tip_runs 2>/dev/null | jq 'length' 2>/dev/null || echo 0)" != "0" ] && break
  sleep 10
done
if [ "$(tip_runs 2>/dev/null | jq 'length' 2>/dev/null || echo 0)" = "0" ]; then
  echo "FATAL: no workflow run appeared for $TIP after 5 minutes" >&2; exit 1
fi

echo "== waiting for every run on $TIP to conclude"
for _ in $(seq 1 180); do
  PENDING="$(tip_runs 2>/dev/null | jq '[.[]|select(.status!="completed")]|length' 2>/dev/null || echo 1)"
  [ "$PENDING" = "0" ] && break
  sleep 10
done
tip_runs | jq -r '.[]|"   \(.name) -> \(.conclusion)"'

# Judge the commit the way the branch rule does: by CHECK RUNS on the SHA
# (a required context is a check-run name), not by workflow job listings.
#
# Two defects the old job-listing version had, both measured 2026-09-25 on
# mnemonic-engrave 6405decd, which was staged three times:
#   1. It took the FIRST job whose name matched a context, so an older failed
#      run on a re-staged SHA shadowed the newer pass ("CI is not green" for a
#      commit whose latest run was green).
#   2. It waited only for the workflow runs the run listing returned. A
#      check run still in progress on the SHA (from a parallel staging of the
#      same commit) was not waited for, and the final push printed
#      "Bypassed rule violations" even though every run later ended green.
# So: wait until NO check run on the SHA is incomplete, then take the LATEST
# run (highest id) per required context.
check_runs() {
  gh api --paginate "repos/$SLUG/commits/$TIP/check-runs?per_page=100" \
    -q '.check_runs[]|[.name, .status, (.conclusion // "pending"), (.id|tostring)]|@tsv'
}
for _ in $(seq 1 180); do
  INCOMPLETE="$(check_runs | awk -F'\t' '$2!="completed"' | wc -l)"
  [ "$INCOMPLETE" = "0" ] && break
  sleep 10
done
mapfile -t CR < <(check_runs)
[ "${#CR[@]}" -gt 0 ] || { echo "FATAL: no check runs visible for $TIP" >&2; exit 1; }
if printf '%s\n' "${CR[@]}" | awk -F'\t' '$2!="completed"{f=1} END{exit !f}'; then
  echo "FATAL: check runs on $TIP still incomplete after 30 minutes -- NOT pushing" >&2
  printf '%s\n' "${CR[@]}" | awk -F'\t' '$2!="completed"{print "   "$1" -> "$2}' >&2
  exit 1
fi
fail=0
MISSING=()
if [ "${#CONTEXTS[@]}" -gt 0 ]; then
  for ctx in "${CONTEXTS[@]}"; do
    # Exact string compare, never a regex: context names contain parentheses --
    # "test (ubuntu-latest)" as a pattern matches the literal text WITHOUT them.
    # Latest run for the context = the highest check-run id.
    got="$(printf '%s\n' "${CR[@]}" | awk -F'\t' -v c="$ctx" \
           '$1==c && ($4+0)>best {best=$4+0; conc=$3} END{print conc}')"
    n="$(printf '%s\n' "${CR[@]}" | awk -F'\t' -v c="$ctx" '$1==c' | wc -l)"
    echo "   context '$ctx' -> ${got:-MISSING} (latest of $n run(s))"
    if [ -z "$got" ]; then MISSING+=("$ctx"); fail=1
    elif [ "$got" != "success" ]; then fail=1
    fi
  done
else
  # Unprotected branch: every check run's latest conclusion must be green.
  while IFS=$'\t' read -r name conc; do
    case "$conc" in
      success|skipped|neutral) ;;
      *) echo "   check '$name' -> $conc"; fail=1 ;;
    esac
  done < <(printf '%s\n' "${CR[@]}" | awk -F'\t' \
             '{if(($4+0)>best[$1]){best[$1]=$4+0; c[$1]=$3}} END{for(n in c) print n"\t"c[n]}')
fi

if [ "${#MISSING[@]}" -gt 0 ]; then
  echo
  echo "FATAL: ${#MISSING[@]} required context(s) NEVER RAN for $TIP:"
  printf '         %s\n' "${MISSING[@]}"
  echo "       This is not slowness -- the job did not start, so waiting cannot"
  echo "       earn it and pushing could only BYPASS the rule."
  echo "       Most likely the workflow is PATH-FILTERED on 'push' and these"
  echo "       commits touch none of the filtered paths. Check with:"
  echo "           awk '/^on:/,/^jobs:/' .github/workflows/<workflow>.yml"
  echo "       Those workflows are usually UNFILTERED on 'pull_request', so the"
  echo "       route for such a change is a PR, which runs them unconditionally:"
  echo "           git push origin HEAD:refs/heads/<topic>"
  echo "           gh pr create --repo $SLUG --base $BRANCH --head <topic>"
  echo "           # merge once the required contexts are green"
  git push origin --delete ci/staging || true
  exit 1
fi
if [ "$fail" != "0" ]; then
  echo "FATAL: CI is not green for $TIP -- NOT pushing $BRANCH." >&2
  echo "       A red suite is a finding, not an obstacle: fix it and re-run." >&2
  git push origin --delete ci/staging || true
  exit 1
fi

[ "$(git rev-parse HEAD)" = "$TIP" ] || {
  echo "FATAL: the tip moved during the window -- re-stage the new tip" >&2; exit 1; }

OUT="$(git push origin "HEAD:$BRANCH" 2>&1)"; echo "$OUT"
# Here-string, not `echo | grep -q` (F-695): under pipefail a SIGPIPE'd echo
# makes the test false, and a bypass would be reported as a clean push.
if grep -qi "bypassed rule violations" <<<"$OUT"; then
  echo "FATAL: bypass message detected -- ci/staging left in place for forensics" >&2
  echo "       check runs on $TIP at push time (name, status, conclusion, id):" >&2
  check_runs | sed 's/^/         /' >&2 || true
  exit 1
fi
git push origin --delete ci/staging
git fetch -q origin
[ "$(git rev-parse "origin/$BRANCH")" = "$TIP" ] || {
  echo "FATAL: origin/$BRANCH is not $TIP after the push" >&2; exit 1; }
echo "== OK: $TIP is on $BRANCH, CI green, no bypass"
