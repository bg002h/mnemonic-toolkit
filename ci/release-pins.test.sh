#!/usr/bin/env bash
# Self-test of ci/release-pins.sh: each case is a small workflow with the exit
# code and the one line it must give. Exit 0 = every case as expected.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
d=$(mktemp -d "${TMPDIR:-/tmp}/release-pins.XXXXXX")
trap 'rm -rf "$d"' EXIT
sha=0123456789abcdef0123456789abcdef01234567
fails=0 n=0

t() { # t <name> <want rc> <text the output must hold> ; the job body on stdin
  local rc=0 out
  { printf 'on: push\njobs:\n  one:\n    runs-on: ubuntu-latest\n    steps:\n'; cat; } > "$d/w.yml"
  out=$(bash "$here/release-pins.sh" "$d/w.yml" 2>&1) || rc=$?
  n=$((n + 1))
  if [ "$rc" -eq "$2" ] && [[ "$out" == *"$3"* ]]; then echo "ok   $1"
  else echo "FAIL $1: rc=$rc (want $2), output: $out"; fails=$((fails + 1)); fi
}

t commit 0 'PASS' <<< "      - uses: actions/checkout@$sha # v4.4.0"
t local-path 0 'PASS' <<< "      - uses: ./.github/actions/apt-cache"
t tag 1 'w.yml:6: not a full commit: actions/checkout@v4' <<< "      - uses: actions/checkout@v4"
t branch 1 'not a full commit: a/b@master' <<< "        uses: a/b@master # $sha"
t short-commit 1 'not a full commit: a/b@0123456' <<< "      - uses: a/b@0123456"
t quoted 1 'not a full commit: a/b@v1' <<< "      - uses: 'a/b@v1'"
t commented-out 0 'PASS' <<< "      # - uses: actions/checkout@v4"
t install-version 0 'PASS' <<< "      - run: cargo install cross --locked --version 0.2.5"
t install-bare 1 'w.yml:6: cargo install without' <<< "      - run: cargo install --locked cross"
t install-continued 0 'PASS' << 'X'
      - run: |
          cargo install --locked \
            --git https://example.invalid/x \
            --tag "$TAG" x
X
t inherit 1 'w.yml:6: secrets: inherit' <<< "    secrets: inherit"
t key-alone 0 'PASS' << X
      - uses: actions/download-artifact@$sha # v4.3.0
      - name: cargo and docker are only words here
        env:
          K: \${{ secrets.MINISIGN_SECRET_KEY }}
        run: minisign -S
X
t key-beside-action 1 'w.yml:6: job one reads the signing key and also has: uses: a/b@' << X
      - uses: a/b@$sha
      - env:
          K: \${{ secrets.MINISIGN_SECRET_KEY }}
X
t key-beside-cargo 1 'w.yml:8: job one reads the signing key and also has: cargo' << X
      - env:
          K: \${{ secrets.MINISIGN_SECRET_KEY }}
        run: cargo build --locked
X
t key-in-the-other-job 0 'PASS' << X
      - run: cargo build --locked
  two:
    steps:
      - env:
          K: \${{ secrets.MINISIGN_SECRET_KEY }}
        run: minisign -S
X
t install-toolchain 1 'cargo install without' <<< "      - run: cargo +1.85.0 install --locked cross"
t install-comment 1 'cargo install without' <<< "      - run: cargo install --locked cross # --version 0.2.5"
t inherit-quoted 1 'secrets: inherit' <<< "    secrets: 'inherit'"
t uses-in-braces 1 'write uses: plainly' <<< "      - {uses: a/b@v1}"
t uses-inside-braces 1 'write uses: plainly' <<< "      - {name: x, uses: a/b@v1}"
t image-tag 1 'an image without a digest' <<< "          image: docker.io/a/b:latest"
t image-digest 0 'PASS' <<< "          image: docker.io/a/b@sha256:$sha"
t image-from-a-job 0 'PASS' <<< '      image: ${{ needs.a.outputs.image }}'
t secret-by-index 1 'not read by a plain name' <<< "          K: \${{ secrets['MINISIGN_SECRET_KEY'] }}"
t key-lower-case 1 'reads the signing key and also has: curl' << 'X'
      - env:
          K: ${{ secrets.minisign_secret_key }}
        run: curl -O https://example.invalid/x
X
t key-beside-cargo-toolchain 1 'also has: cargo' << 'X'
      - env:
          K: ${{ secrets.MINISIGN_SECRET_KEY }}
        run: cargo +1.85.0 build
X
t key-beside-cargo-after-hash 1 'also has: cargo' << 'X'
      - env:
          K: ${{ secrets.MINISIGN_SECRET_KEY }}
        run: echo "see #12"; cargo build
X
t key-beside-go-run 1 'also has: go' << 'X'
      - env:
          K: ${{ secrets.MINISIGN_SECRET_KEY }}
        run: go run ./x
X
t key-beside-cache 1 'also has: a cache: actions/cache@' << X
      - uses: actions/cache@$sha
      - env:
          K: \${{ secrets.MINISIGN_SECRET_KEY }}
X
t key-beside-setup 1 'without cache: false' << X
      - uses: actions/setup-go@$sha
      - env:
          K: \${{ secrets.MINISIGN_SECRET_KEY }}
X
t key-beside-setup-no-cache 0 'PASS' << X
      - uses: actions/setup-go@$sha
        with:
          cache: false
      - env:
          K: \${{ secrets.MINISIGN_SECRET_KEY }}
X

# Cross.toml: an image by tag fails, one by digest passes.
printf '[target.x]\nimage = "ghcr.io/a/b:0.2.5"\n' > "$d/tag.toml"
printf '[target.x]\nimage = "ghcr.io/a/b@sha256:%s"\n' "$sha" > "$d/digest.toml"
rc=0; out=$(bash "$here/release-pins.sh" "$d/tag.toml" 2>&1) || rc=$?
n=$((n + 1))
if [ "$rc" -eq 1 ] && [[ "$out" == *"tag.toml:2: an image without a digest"* ]]; then echo "ok   cross-toml-tag"
else echo "FAIL cross-toml-tag: rc=$rc, output: $out"; fails=$((fails + 1)); fi
printf '[target.x]\n  image = %sghcr.io/a/b:0.2.5%s\n' "'" "'" > "$d/single.toml"
rc=0; bash "$here/release-pins.sh" "$d/single.toml" > /dev/null 2>&1 || rc=$?
n=$((n + 1)); [ "$rc" -eq 1 ] && echo "ok   cross-toml-tag-single-quotes" || { echo "FAIL cross-toml-tag-single-quotes: rc=$rc"; fails=$((fails + 1)); }
rc=0; bash "$here/release-pins.sh" "$d/digest.toml" > /dev/null 2>&1 || rc=$?
n=$((n + 1)); [ "$rc" -eq 0 ] && echo "ok   cross-toml-digest" || { echo "FAIL cross-toml-digest: rc=$rc"; fails=$((fails + 1)); }

# A finding at the end of the first of two files names the first file.
printf 'jobs:\n  one:\n    steps:\n      - run: cargo build\n        env:\n          K: ${{ secrets.MINISIGN_SECRET_KEY }}\n' > "$d/first.yml"
printf 'jobs:\n  two:\n    steps:\n      - run: true\n' > "$d/second.yml"
rc=0; out=$(bash "$here/release-pins.sh" "$d/first.yml" "$d/second.yml" 2>&1) || rc=$?
n=$((n + 1))
if [ "$rc" -eq 1 ] && [[ "$out" == *"first.yml:4: job one reads"* ]]; then echo "ok   two-files"
else echo "FAIL two-files: rc=$rc, output: $out"; fails=$((fails + 1)); fi

printf 'env:\n  K: ${{ secrets.MINISIGN_SECRET_KEY }}\njobs:\n  one:\n    steps:\n      - run: true\n' > "$d/top.yml"
rc=0; out=$(bash "$here/release-pins.sh" "$d/top.yml" 2>&1) || rc=$?
n=$((n + 1))
if [ "$rc" -eq 1 ] && [[ "$out" == *"top.yml:2: the signing key is read outside a job"* ]]; then echo "ok   key-outside-a-job"
else echo "FAIL key-outside-a-job: rc=$rc, output: $out"; fails=$((fails + 1)); fi

rc=0; bash "$here/release-pins.sh" > /dev/null 2>&1 || rc=$?
n=$((n + 1)); [ "$rc" -eq 2 ] && echo "ok   no-argument" || { echo "FAIL no-argument: rc=$rc"; fails=$((fails + 1)); }
rc=0; bash "$here/release-pins.sh" "$d/none.yml" > /dev/null 2>&1 || rc=$?
n=$((n + 1)); [ "$rc" -eq 2 ] && echo "ok   missing-file" || { echo "FAIL missing-file: rc=$rc"; fails=$((fails + 1)); }

if [ "$fails" -eq 0 ]; then echo "release-pins.test: PASS ($n cases)"; exit 0; fi
echo "release-pins.test: FAIL ($fails of $n)"; exit 1
