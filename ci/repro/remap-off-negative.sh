#!/usr/bin/env bash
# ci/repro/remap-off-negative.sh — the remap-off NEGATIVE drift-gate probe (P4).
#
# WHAT IT PROVES (brainstorm §P4 "remap-off negative" / IMPLEMENTATION_PLAN P4).
#   The POSITIVE gate (double-build.sh) proves the two binaries are byte-IDENTICAL
#   *with* --remap-path-prefix. That is necessary but NOT sufficient: if the remap
#   ever silently became a no-op (the path leak it guards no longer present, or
#   the flag dropped), the positive gate would STILL pass — byte-identity with a
#   hollow remap is indistinguishable from byte-identity with a load-bearing one.
#   This negative probe closes that gap: it runs the SAME two-distinct-path build
#   with the remap DISABLED (empty CARGO_BUILD_RUSTFLAGS, no -ffile-prefix-map) and
#   asserts the protection is LOAD-BEARING. If the un-remapped build is ALSO
#   reproducible / leak-free, the remap is hollow → this gate REDs, alerting that
#   the path-leak protection has become unnecessary (and the positive gate's GREEN
#   is no longer evidence the remap works).
#
# ARCH-AWARE (BUILDER cargo vs cross) — the assertion differs per builder because
# the two builders expose the path leak differently:
#
#   * BUILDER=cargo (x86_64, direct in the digest-pinned container). The compiler
#     sees each leg's OWN real host path (/build-a/src vs /build-b/src). With the
#     remap OFF, that distinct absolute path leaks into .rodata (the file!()/
#     panic-Location literal) → the two binaries DIFFER (the empirically-measured
#     byte-~41 divergence, recon §1.1). ASSERTION: the two no-remap binaries MUST
#     DIFFER. (If they are byte-identical even WITHOUT the remap, the remap is not
#     load-bearing → RED.)
#
#   * BUILDER=cross (aarch64, under QEMU). cross bind-mounts BOTH host paths to its
#     FIXED internal /project (cross v0.2.5 src/docker/local.rs), so the two legs
#     collapse to the SAME in-container path → a no-remap A/B is byte-IDENTICAL
#     regardless of the remap (the path that would vary per-leg never does). So an
#     A/B-difference assertion is structurally impossible to satisfy under cross —
#     the SAME reason double-build.sh notes A/B is weak evidence for aarch64
#     (R0-I2). Instead the cross negative asserts the no-remap build LEAKS the
#     /project (and CARGO_HOME) host path into the binary — residue the remap +
#     -ffile-prefix-map would strip. ASSERTION: the no-remap binary MUST contain
#     /project (or $CARGO_HOME) path residue. (If a no-remap cross build has ZERO
#     path residue, the remap is not load-bearing → RED.)
#
# Either way the gate REDs when the remap has become a no-op, and GREENs when the
# remap is doing real work (un-remapped build is non-reproducible / leaks paths).
#
# COST. One extra no-remap build pair (cargo) or one no-remap build (cross). It
# reuses the same source trees the positive gate already materialized at <path-a>/
# <path-b>; the positive gate's own target/ is left untouched (this probe builds
# into the SAME target dirs but is run AFTER the positive gate has asserted, so a
# rebuild there does not perturb the positive result). Keep it cheap: cargo builds
# the bin at two paths; cross builds once.
#
# USAGE.  ci/repro/remap-off-negative.sh <path-a> <path-b>
# Same two distinct absolute source dirs the positive gate used. ENV mirrors
# double-build.sh (TARGET / CRATE / BIN / ARCH / SOURCE_DATE_EPOCH / BUILDER /
# CROSS_INTERNAL_SRC / MINISCRIPT_REV / CARGO_HOME). The remap is DELIBERATELY
# NOT constructed — that is the whole point.

set -euo pipefail
# shellcheck source=ci/repro/residue-lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/residue-lib.sh"

PATH_A="${1:?usage: remap-off-negative.sh <path-a> <path-b>}"
PATH_B="${2:?usage: remap-off-negative.sh <path-a> <path-b>}"

TARGET="${TARGET:-x86_64-unknown-linux-musl}"
CRATE="${CRATE:-mnemonic-toolkit}"
BIN="${BIN:-mnemonic}"
ARCH="${ARCH:-x86_64}"
: "${SOURCE_DATE_EPOCH:?SOURCE_DATE_EPOCH must be set (pinned epoch)}"

BUILDER="${BUILDER:-cargo}"
CROSS_INTERNAL_SRC="${CROSS_INTERNAL_SRC:-/project}"

if [ "$PATH_A" = "$PATH_B" ]; then
  echo "::error::remap-off-negative requires TWO DISTINCT paths (got identical '$PATH_A')." >&2
  exit 2
fi

# The job-scoped [source] activation — IDENTICAL construction to double-build.sh /
# cc-validate.sh (so the negative build resolves the committed vendor/ offline the
# same way the positive build does; only the REMAP is dropped). MINISCRIPT_REV
# UNSET ⇒ toolkit rev (THREE-block); EMPTY ⇒ TWO-block (codec). Single-dash default
# fires ONLY when UNSET so a codec caller's explicit empty is honored.
MINISCRIPT_REV="${MINISCRIPT_REV-ff4732e5f75aa555682343cb180fa72ee3e8e9d5}"
# F-324: optional SECOND git-source stanza (both empty ⇒ no-op). No sensible
# non-empty default rev for an arbitrary caller dependency, so plain ${VAR:-}.
GIT_SOURCE_URL="${GIT_SOURCE_URL:-}"
GIT_SOURCE_REV="${GIT_SOURCE_REV:-}"
SRC_CONFIG=(
  --config 'source.crates-io.replace-with="vendored-sources"'
)
if [ -n "$MINISCRIPT_REV" ]; then
  SRC_CONFIG+=(
    --config "source.\"git+https://github.com/rust-bitcoin/rust-miniscript?rev=${MINISCRIPT_REV}\".git=\"https://github.com/rust-bitcoin/rust-miniscript\""
    --config "source.\"git+https://github.com/rust-bitcoin/rust-miniscript?rev=${MINISCRIPT_REV}\".rev=\"${MINISCRIPT_REV}\""
    --config "source.\"git+https://github.com/rust-bitcoin/rust-miniscript?rev=${MINISCRIPT_REV}\".replace-with=\"vendored-sources\""
  )
fi
if [ -n "$GIT_SOURCE_URL" ] && [ -n "$GIT_SOURCE_REV" ]; then
  SRC_CONFIG+=(
    --config "source.\"git+${GIT_SOURCE_URL}?rev=${GIT_SOURCE_REV}\".git=\"${GIT_SOURCE_URL}\""
    --config "source.\"git+${GIT_SOURCE_URL}?rev=${GIT_SOURCE_REV}\".rev=\"${GIT_SOURCE_REV}\""
    --config "source.\"git+${GIT_SOURCE_URL}?rev=${GIT_SOURCE_REV}\".replace-with=\"vendored-sources\""
  )
fi
# GIT_SOURCES: further git-source stanzas, one `<url>@<rev>` per
# whitespace-separated word (empty ⇒ no-op). The toolkit's Cargo.lock carries
# md-codec (GIT_SOURCE_URL/REV) AND mt-cli + mt-codec, which share the one
# source key git+https://github.com/bg002h/mnemonic-transaction?rev=… .
for _gs in ${GIT_SOURCES:-}; do
  _gs_url="${_gs%@*}"
  _gs_rev="${_gs##*@}"
  if [ -z "$_gs_url" ] || [ -z "$_gs_rev" ] || [ "$_gs_url" = "$_gs" ]; then
    echo "GIT_SOURCES: malformed entry '$_gs' (want <url>@<rev>)" >&2
    exit 2
  fi
  SRC_CONFIG+=(
    --config "source.\"git+${_gs_url}?rev=${_gs_rev}\".git=\"${_gs_url}\""
    --config "source.\"git+${_gs_url}?rev=${_gs_rev}\".rev=\"${_gs_rev}\""
    --config "source.\"git+${_gs_url}?rev=${_gs_rev}\".replace-with=\"vendored-sources\""
  )
done
SRC_CONFIG+=(
  --config 'source.vendored-sources.directory="vendor"'
)

# Build one leg with the remap DELIBERATELY DISABLED. No --remap-path-prefix, no
# -ffile-prefix-map — the un-remapped baseline the positive gate compares against.
# CARGO_BUILD_RUSTFLAGS is forced EMPTY for this probe (the brainstorm's literal
# "empty CARGO_BUILD_RUSTFLAGS for that probe"). Everything ELSE (epoch, locale,
# offline vendor resolution) is held identical so the ONLY removed variable is the
# remap — otherwise an unrelated non-determinism could mask the result.
build_leg_no_remap() {
  local real_root="$1" outdir="$2"
  mkdir -p "$outdir"
  (
    cd "$real_root"
    umask 022
    env \
      CARGO_BUILD_RUSTFLAGS="" \
      LC_ALL=C TZ=UTC \
      "$BUILDER" build --locked --offline --release \
        --target "$TARGET" -p "$CRATE" --bin "$BIN" \
        "${SRC_CONFIG[@]}"
  )
  cp "$real_root/target/$TARGET/release/$BIN" "$outdir/$BIN"
}

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

if [ "$BUILDER" = "cross" ]; then
  # ── aarch64/cross: A/B collapses to /project → assert PATH RESIDUE instead ────
  echo "== remap-off NEGATIVE (cross/aarch64): no-remap build MUST leak /project residue =="
  build_leg_no_remap "$PATH_A" "$WORK/out-a"
  BINARY="$WORK/out-a/$BIN"
  # The remap (and -ffile-prefix-map) would have stripped /project (cross's fixed
  # internal mount) and $CARGO_HOME. With the remap OFF, that residue MUST survive
  # in .rodata — proving the remap is load-bearing. Zero residue here means the
  # remap is unnecessary → RED.
  # m2 (P4 R1): the /project literal is cross v0.2.5's fixed mount point — a future
  # cross-image digest bump MUST re-verify cross still bind-mounts the source to
  # /project (same pin the positive scripts carry: double-build.sh / cc-validate.sh).
  RESIDUE_RE="${CROSS_INTERNAL_SRC}|${CARGO_HOME:-/cargo}/registry"
  # residue_hits (residue-lib.sh), never `grep | head -1 | grep -q`: under
  # pipefail that shape REDed this gate whenever the residue was plentiful
  # enough to SIGPIPE the first grep ("grep: write error: Broken pipe", then
  # "leaked ZERO") — repro-drift 08-17 and 09-21 (F-675).
  HITS="$(residue_hits "$RESIDUE_RE" "$BINARY")"
  if [ -n "$HITS" ]; then
    echo "  OK: no-remap cross build leaks the expected host-path residue ($(wc -l <<<"$HITS") matches):"
    sort -u <<<"$HITS" | sed -n 1,5p
    echo "== remap-off NEGATIVE PASSED: the remap/-ffile-prefix-map IS load-bearing (it strips this /project leak). =="
    exit 0
  fi
  echo "::error::remap-off NEGATIVE FAILED — a no-remap cross build leaked ZERO ${CROSS_INTERNAL_SRC}/\$CARGO_HOME path residue. The --remap-path-prefix protection is HOLLOW (a no-op): either the leak source is gone or the remap is not doing real work. The positive gate's byte-identity is no longer evidence the remap works (R0-r3-I1 / brainstorm §P4 remap-off negative)." >&2
  exit 1
fi

# ── x86_64/cargo: each leg sees its OWN real path → assert the two binaries DIFFER ─
echo "== remap-off NEGATIVE (cargo/x86_64): no-remap binaries at two distinct paths MUST DIFFER =="
build_leg_no_remap "$PATH_A" "$WORK/out-a"
build_leg_no_remap "$PATH_B" "$WORK/out-b"

if cmp -s "$WORK/out-a/$BIN" "$WORK/out-b/$BIN"; then
  echo "::error::remap-off NEGATIVE FAILED — two no-remap builds at DISTINCT paths ($PATH_A vs $PATH_B) are byte-IDENTICAL. The --remap-path-prefix protection is HOLLOW (a no-op): the binary is reproducible across distinct paths EVEN WITHOUT the remap, so the positive gate's byte-identity is no longer evidence the remap works (R0-r3-I1 / brainstorm §P4 remap-off negative)." >&2
  exit 1
fi
echo "  OK: the two no-remap binaries DIFFER (the absolute build-path leak returns when the remap is off)."
echo "     cmp first-difference offset:"
cmp "$WORK/out-a/$BIN" "$WORK/out-b/$BIN" || true

# m1 (P4 R1) — DIFFER alone proves only "some" non-determinism between the legs;
# it does NOT prove the divergence is SPECIFICALLY the build-path leak the remap
# guards (an unrelated source of non-determinism would also make cmp differ and
# would falsely GREEN this gate). Pin the cause: at least one no-remap leg MUST
# carry its OWN build-root path substring (/build-a or /build-b) in .rodata — the
# very leak --remap-path-prefix=${real_root}=/build collapses. Cheap (one grep/leg).
if grep -aq "/build-a" "$WORK/out-a/$BIN" || grep -aq "/build-b" "$WORK/out-b/$BIN"; then
  echo "  OK: a no-remap leg leaks its own build-root path substring (/build-a or /build-b) —"
  echo "      the DIFFER is specifically the build-path leak, not unrelated non-determinism."
else
  echo "::error::remap-off NEGATIVE FAILED — the two no-remap binaries DIFFER but NEITHER leg leaks its own build-root path (/build-a / /build-b) into .rodata. The divergence is therefore NOT demonstrably the build-path leak the remap guards (it could be unrelated non-determinism), so this probe is no longer evidence --remap-path-prefix is load-bearing (m1 / P4 R1)." >&2
  exit 1
fi
echo "== remap-off NEGATIVE PASSED: --remap-path-prefix IS load-bearing (it collapses this path divergence). =="
