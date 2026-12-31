#!/bin/sh
# install-mtme.test.sh — offline harness for scripts/install.sh's mt and me
# components: the bare-`v` tag rule (version_of), the retired key scoped to me,
# the me-preview sidecar (installed with me from the same verified archive,
# refused as a pair), the source-build note, the default set and the man hint.
# A stub `curl` serves fixture releases (as in install-verify.test.sh), signed
# on demand with a THROWAWAY key that the installer copy trusts (rewrite
# asserted). Nothing touches the network.
#
# Usage: sh scripts/install-mtme.test.sh
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
REAL_SH="$here/install.sh"
T=$(mktemp -d)
trap 'find "$T" -delete' EXIT
INSTALL_SH="$T/install.sh"
fail=0
ok()  { printf '  ok   %s\n' "$1"; }
bad() { printf '  FAIL %s\n' "$1"; fail=1; }
has() { case "$out" in *"$1"*) return 0 ;; esac; return 1; }
wipe() { for _d in "$@"; do [ -e "$_d" ] && find "$_d" -delete; done; return 0; }

echo "[install-mtme.test] $REAL_SH"

# ── version_of, signing_keys, trusted_keys: the real functions ───────────
eval "$(sed -n '/^version_of() {/,/^}/p; /^version_ge() {/,/^}/p; /^signing_keys() {/,/^}/p; /^trusted_keys() {/,/^}/p' "$REAL_SH")"
# Parser examples only. The CLI pin audit and sibling-pin-check own release versions.
for row in mnemonic-toolkit-v0.111.0=0.111.0 descriptor-mnemonic-md-cli-v0.24.0=0.24.0 \
           mnemonic-gui-v0.77.0=0.77.0 mt-cli-v0.6.0=0.6.0 v0.18.0=0.18.0 \
           mr-cli-v0.1.0-alpha.2=0.1.0-alpha.2; do
    got=$(version_of "${row%%=*}")
    if [ "$got" = "${row#*=}" ]; then ok "version_of ${row%%=*} = $got"
    else bad "version_of ${row%%=*} = '$got', want '${row#*=}'"; fi
done
OLDKEY=RWQPmgBXsuw5yi8W0SfDr8KF+IqY/Z5U2p724emSODS1UPfJBP3agbKW
if trusted_keys me 0.12.0 | grep -qxF "$OLDKEY"; then ok "retired key trusted for me 0.12.0"
else bad "retired key not trusted for me 0.12.0 (signing_keys row not keyed 'me')"; fi
if trusted_keys me 0.13.0 | grep -qxF "$OLDKEY"; then bad "retired key trusted for me 0.13.0"
else ok "retired key not trusted for me 0.13.0"; fi
if trusted_keys mt 0.12.0 | grep -qxF "$OLDKEY"; then bad "retired key trusted for mt"
else ok "retired key not trusted for mt"; fi

# ── installer copy trusting a throwaway key; stubs ───────────────────────
command -v minisign >/dev/null 2>&1 || { echo "needs minisign" >&2; exit 1; }
minisign -G -W -p "$T/sig.pub" -s "$T/sig.key" >/dev/null 2>&1
SIGPUB=$(sed -n 2p "$T/sig.pub")
awk -v k="*|||$SIGPUB" '/^\*\|\|\|/ { print k; n++; next } { print } END { exit n != 1 }' \
    "$REAL_SH" > "$INSTALL_SH" || { echo "cannot rewrite signing_keys" >&2; exit 1; }
grep -qxF "*|||$SIGPUB" "$INSTALL_SH" || { echo "signing_keys rewrite did not apply" >&2; exit 1; }
mkdir -p "$T/stub"
cat > "$T/stub/curl" <<STUB
#!/bin/sh
out=""; url=""; prev=""; fail=""; wcode=""
for a in "\$@"; do
    case "\$a" in --*) ;; -*f*) fail=1 ;; esac
    [ "\$prev" = "-o" ] && out="\$a"
    [ "\$prev" = "-w" ] && wcode=1
    prev="\$a"; url="\$a"
done
rel=\${url#https://github.com/bg002h/}
repo=\${rel%%/*}; rest=\${rel#*/releases/download/}
src="$T/fixture/\$repo/\$rest"
case "\$src" in
    *.minisig)
        if [ -f "\${src%.minisig}" ]; then
            minisign -S -s "$T/sig.key" -m "\${src%.minisig}" -x "\$out" >/dev/null 2>&1 </dev/null \
                && { [ -n "\$wcode" ] && echo 200; exit 0; }
        fi ;;
esac
if [ ! -f "\$src" ]; then
    [ -n "\$fail" ] && exit 22
    echo "Not Found" > "\$out"; [ -n "\$wcode" ] && echo 404; exit 0
fi
cp "\$src" "\$out"; [ -n "\$wcode" ] && echo 200; exit 0
STUB
printf '#!/bin/sh\necho "CARGO $*" >> "%s/cargo.log"\n' "$T" > "$T/stub/cargo"
chmod +x "$T/stub/curl" "$T/stub/cargo"

ME_REL="$T/fixture/mnemonic-engrave/v0.18.0"
ME_ASSET=mnemonic-engrave-v0.18.0-linux-musl-amd64.tar.gz
MT_REL="$T/fixture/mnemonic-transaction/mt-cli-v0.6.0"
MT_ASSET=mt-0.6.0-x86_64-linux-musl.tar.gz
# me_release <me-preview version line, or "absent">
me_release() {
    wipe "$T/fixture" "$T/pkg"; mkdir -p "$ME_REL" "$MT_REL" "$T/pkg"
    printf '#!/bin/sh\necho "me 0.18.0"\n' > "$T/pkg/me"
    printf '#!/bin/sh\necho "%s"\n' "$1" > "$T/pkg/me-preview"
    printf '#!/bin/sh\necho "mt 0.6.0"\n' > "$T/pkg/mt"
    chmod +x "$T/pkg/me" "$T/pkg/me-preview" "$T/pkg/mt"
    if [ "$1" = absent ]; then tar -czf "$ME_REL/$ME_ASSET" -C "$T/pkg" me
    else tar -czf "$ME_REL/$ME_ASSET" -C "$T/pkg" me me-preview; fi
    tar -czf "$MT_REL/$MT_ASSET" -C "$T/pkg" mt
    ( cd "$ME_REL" && sha256sum "$ME_ASSET" > SHA256SUMS )
    ( cd "$MT_REL" && sha256sum "$MT_ASSET" > SHA256SUMS.portable )
}
run() {
    wipe "$T/root" "$T/cargo.log"; rc=0
    out=$(PATH="$T/stub:$PATH" MNEMONIC_INSTALL_PLATFORM=linux-x86_64-gnu \
          sh "$INSTALL_SH" --no-man --root "$T/root" "$@" 2>&1) || rc=$?
}
there() { [ -x "$T/root/bin/$1" ]; }

me_release "me-preview 0.18.0"
run --only me
if [ "$rc" -eq 0 ] && there me && there me-preview && [ "$("$T/root/bin/me-preview" --version)" = "me-preview 0.18.0" ] \
   && has "installed $T/root/bin/me-preview (me-preview 0.18.0)"; then ok "me installs with its me-preview sidecar"
else bad "me + sidecar (rc=$rc): $out"; fi
run --only mt
if [ "$rc" -eq 0 ] && there mt && has "verified signature on SHA256SUMS.portable"; then ok "mt installs from SHA256SUMS.portable"
else bad "mt (rc=$rc): $out"; fi
me_release absent
run --only me
if [ "$rc" -ne 0 ] && ! there me && ! there me-preview && has "expected exactly one 'me-preview'"; then
    ok "archive without me-preview: refused, nothing installed"
else bad "missing sidecar (rc=$rc): $out"; fi
me_release "me-preview 0.13.0"
run --only me
if [ "$rc" -ne 0 ] && ! there me && ! there me-preview && has "did not print 'me-preview 0.18.0'"; then
    ok "me-preview of another version: refused, nothing installed"
else bad "sidecar version (rc=$rc): $out"; fi
run --only me --from-source
if [ "$rc" -eq 0 ] && grep -q -- '--tag v0.18.0 *mnemonic-engrave$' "$T/cargo.log" \
   && has "note: a source build installs me alone; me-preview comes only in the release archive."; then
    ok "source build: cargo builds mnemonic-engrave at v0.18.0, note printed"
else bad "source build (rc=$rc): $out / $(cat "$T/cargo.log" 2>/dev/null)"; fi
run --dry-run
if has "install  mt (release mt-cli-v0.6.0" && has "install  me (release v0.18.0" \
   && has "[dry-run] install $T/root/bin/me-preview"; then ok "default set plans mt, me and me-preview"
else bad "default set (rc=$rc): $out"; fi
out=$(PATH="$T/stub:$PATH" MNEMONIC_INSTALL_PLATFORM=linux-x86_64-gnu sh "$INSTALL_SH" --dry-run --only mt,me --root "$T/root" 2>&1)
if ! has "man pages installed to"; then ok "--only mt,me: no man-page hint (neither has gen-man)"
else bad "--only mt,me prints the man-page hint: $out"; fi
out=$(PATH="$T/stub:$PATH" MNEMONIC_INSTALL_PLATFORM=linux-x86_64-gnu sh "$INSTALL_SH" --dry-run --only mk --root "$T/root" 2>&1)
if has "man pages installed to"; then ok "--only mk: man-page hint kept"
else bad "--only mk lost the man-page hint: $out"; fi

GUI_V=$(version_of "$(sed -n 's/.*echo "mnemonic-gui|[^|]*|\([^|]*\)|.*/\1/p' "$REAL_SH")")
NEWER="note: this installer names mnemonic-gui $GUI_V. If https://github.com/bg002h/mnemonic-gui/releases has a newer one, use the newer one"
if ! has "names mnemonic-gui"; then ok "--only mk: no word of the GUI's version"
else bad "--only mk speaks of the GUI: $out"; fi
run --dry-run --only mnemonic-gui
if [ "$rc" -eq 0 ] && has "$NEWER"; then ok "the GUI's version is named, with the page of newer ones"
else bad "GUI version note (rc=$rc): $out"; fi

if [ "$fail" -eq 0 ]; then echo "[install-mtme.test] OK"
else echo "[install-mtme.test] FAILED" >&2; exit 1; fi
