---
title: "m-format constellation -- Command-line Examples"
subtitle: "mnemonic-toolkit v0.117.0 -- worked examples (Linux), exact verbatim I/O"
date: "2026-07-05"
geometry: margin=1.8cm
fontsize: 10pt
colorlinks: true
toc: true
toc-depth: 2
monofont: "DejaVu Sans Mono"
---

\newpage

# About these examples

This document shows real, copy-pasteable command lines for the **m-format
constellation** -- a steel-engravable Bitcoin backup system built around four
CLIs (`mnemonic`, `md`, `ms`, `mk`). Every command below was executed against
`mnemonic` **v0.117.0** on Linux and **both the command and its full output are
reproduced verbatim** -- no abbreviations, no ellipses, no elided keys or
addresses. Long lines wrap with a grey hook-arrow continuation marker in the
left margin.

> **All seed phrases here are public BIP-39 TEST VECTORS** (`abandon abandon
> ... about`, etc.). They are world-known and hold no funds. **Never type a real
> seed phrase onto a networked machine, and never reuse these test phrases for
> real money.** The toolkit is alpha software -- use only with disposable
> amounts or on testnet until it has been independently audited.

## Seed input from a file

Yes -- the toolkit reads a seed phrase from a file. There is no `--phrase-file`
flag; instead every secret slot accepts the value `-`, meaning **"read this
secret from stdin"**, which you point at a file with the shell's `< file`
redirect:


```
$ mnemonic bundle --scheme bip84 --network mainnet --slot @0.phrase=- < seed.txt
```

This is the **secure** idiom: the phrase travels on stdin, so it never appears
in `argv` / `/proc/$PID/cmdline` or your shell history. The inline form
`--slot @0.phrase='<words>'` is **refused** at exit 2 before the command line
is parsed. The reader strips a single trailing newline, so an ordinary one-line
text file works.

## Multiple files for multiple seeds

Only **one** stdin secret is allowed per invocation, so `< file` reads exactly
one seed. To use several seed files there are two patterns:

1. **One file per invocation (secure -- recommended).** Process each seed file
   in its own command and combine only the resulting public xpubs. No machine
   ever holds more than one seed, and nothing secret reaches `argv`. This is the
   per-device 2-of-3 multisig flow in section 3.
2. **Several files in one command, via the environment.** Only one slot may
   use the `=-` stdin form; a second `=-` is rejected. For the rest, export each
   seed and point the slot at it with `--slot '@N.phrase=@env:VAR'`. The
   environment is not `argv`: it is absent from `ps` and from your shell
   history. Command substitution -- `--slot "@N.phrase=$(cat seedN.txt)"` --
   puts every phrase on `argv` and is now **refused**. Shown in section 3.4.

> **Convention in this document:** whenever a command reads a file (a seed, a
> descriptor, a policy JSON, or an `md1` chunk list), the file's contents are
> printed with `cat` immediately beforehand, so every input is visible.

The three engraved cards:

| Card | What it carries |
|------|-----------------|
| **ms1** | BIP-39 entropy (recovers the seed) |
| **mk1** | xpub + origin (master fingerprint + BIP path) |
| **md1** | wallet policy (descriptor template + bound xpubs) |

Throughout, `$` is the shell prompt; everything after it is what you type.

\newpage

# 1. Install the constellation on Linux

The in-repo installer downloads each component's prebuilt binary from its
pinned GitHub release, checks it against the `SHA256SUMS` file published with
that release (refusing a mismatch or an asset no checksum covers), runs it once
to confirm the pinned version, and installs it into `~/.cargo/bin` (no `sudo`,
no system files touched, no Rust toolchain needed). `--from-source` builds the
same pinned tags with `cargo install --locked --git ... --tag ...` instead.

Install all six CLIs (the output names this machine's paths, so it is not
reproduced here):

```
$ sh -c "$(curl -fsSL https://raw.githubusercontent.com/bg002h/mnemonic-toolkit/master/scripts/install.sh)" -- --no-gui
```

The installer carries the current version pins, so it never goes stale. Useful
flags: `--only <c>`, `--exclude <c>`, `--no-gui`, `--root <dir>`,
`--from-source`, `--dry-run`, `--list`. The pin table (`--list`) and a dry run
are deterministic (`$REPO` = your clone root):

```
$ sh "$REPO/scripts/install.sh" --list
platform: linux-x86_64-gnu
COMPONENT       CARGO_PACKAGE        FEATURES       GIT_TAG                              BINARY
---------       -------------        --------       -------                              ------
mnemonic        mnemonic-toolkit     (none)         mnemonic-toolkit-v0.117.0            mnemonic-0.117.0-x86_64-linux-musl.tar.gz
md              md-cli               cli-compiler   descriptor-mnemonic-md-cli-v0.28.0   md-0.28.0-linux-amd64.tar.gz
ms              ms-cli               (none)         ms-cli-v0.28.0                       ms-0.28.0-x86_64-linux-musl.tar.gz
mk              mk-cli               (none)         mk-cli-v0.24.0                       mk-0.24.0-x86_64-linux-musl.tar.gz
mt              mt-cli               (none)         mt-cli-v0.6.0                        mt-0.6.0-x86_64-linux-musl.tar.gz
me              mnemonic-engrave     (none)         v0.18.0                              mnemonic-engrave-v0.18.0-linux-musl-amd64.tar.gz
mnemonic-gui    mnemonic-gui         (none)         mnemonic-gui-v0.75.0                 mnemonic-gui-v0.75.0-x86_64-linux.tar.gz
```

```
$ sh "$REPO/scripts/install.sh" --no-gui --dry-run
m-format constellation installer
install root: /home/user/.cargo (binaries in /home/user/.cargo/bin)
platform: linux-x86_64-gnu
source: pinned GitHub release binaries, sha256-verified

NOTE: the mnemonic, md and me installed here do not read md1 cards made by
      releases from before 2026-12-23. Keep those cards, and keep the earlier
      programs until new cards are made and checked. This installer replaces
      the programs in
      /home/user/.cargo/bin. To keep the earlier ones, leave them out
      (--exclude mnemonic,md,me) or install into another folder (--root DIR).
      Earlier releases also stay on their GitHub release pages.
NOTE: No released SeedHammer II firmware supports the new md1 and mr1 cards yet.
      It cannot read the md1 cards, and it does not refuse the mr1 cards but counts
      each chunk of a split card as a separate card, so do not load new mr1 cards on it.
install  mnemonic (release mnemonic-toolkit-v0.117.0: mnemonic-0.117.0-x86_64-linux-musl.tar.gz)
  [dry-run] download https://github.com/bg002h/mnemonic-toolkit/releases/download/mnemonic-toolkit-v0.117.0/mnemonic-0.117.0-x86_64-linux-musl.tar.gz
  [dry-run] check that SHA256SUMS file's minisign signature (if minisign is installed); refuse a bad one
  [dry-run] verify its sha256 against the release's SHA256SUMS file; refuse on mismatch or no entry
  [dry-run] run 'mnemonic --version'; refuse unless it prints 'mnemonic 0.117.0'
  [dry-run] install /home/user/.cargo/bin/mnemonic
  [dry-run] mkdir -p "/home/user/.local/share/man/man1" && "/home/user/.cargo/bin/mnemonic" gen-man --out "/home/user/.local/share/man/man1"
install  md (release descriptor-mnemonic-md-cli-v0.28.0: md-0.28.0-linux-amd64.tar.gz)
  [dry-run] download https://github.com/bg002h/descriptor-mnemonic/releases/download/descriptor-mnemonic-md-cli-v0.28.0/md-0.28.0-linux-amd64.tar.gz
  [dry-run] check that SHA256SUMS file's minisign signature (if minisign is installed); refuse a bad one
  [dry-run] verify its sha256 against the release's SHA256SUMS file; refuse on mismatch or no entry
  [dry-run] run 'md --version'; refuse unless it prints 'md 0.28.0'
  [dry-run] install /home/user/.cargo/bin/md
  [dry-run] mkdir -p "/home/user/.local/share/man/man1" && "/home/user/.cargo/bin/md" gen-man --out "/home/user/.local/share/man/man1"
install  ms (release ms-cli-v0.28.0: ms-0.28.0-x86_64-linux-musl.tar.gz)
  [dry-run] download https://github.com/bg002h/mnemonic-secret/releases/download/ms-cli-v0.28.0/ms-0.28.0-x86_64-linux-musl.tar.gz
  [dry-run] check that SHA256SUMS file's minisign signature (if minisign is installed); refuse a bad one
  [dry-run] verify its sha256 against the release's SHA256SUMS file; refuse on mismatch or no entry
  [dry-run] run 'ms --version'; refuse unless it prints 'ms 0.28.0'
  [dry-run] install /home/user/.cargo/bin/ms
  [dry-run] mkdir -p "/home/user/.local/share/man/man1" && "/home/user/.cargo/bin/ms" gen-man --out "/home/user/.local/share/man/man1"
install  mk (release mk-cli-v0.24.0: mk-0.24.0-x86_64-linux-musl.tar.gz)
  [dry-run] download https://github.com/bg002h/mnemonic-key/releases/download/mk-cli-v0.24.0/mk-0.24.0-x86_64-linux-musl.tar.gz
  [dry-run] check that SHA256SUMS file's minisign signature (if minisign is installed); refuse a bad one
  [dry-run] verify its sha256 against the release's SHA256SUMS file; refuse on mismatch or no entry
  [dry-run] run 'mk --version'; refuse unless it prints 'mk 0.24.0'
  [dry-run] install /home/user/.cargo/bin/mk
  [dry-run] mkdir -p "/home/user/.local/share/man/man1" && "/home/user/.cargo/bin/mk" gen-man --out "/home/user/.local/share/man/man1"
note: mt may conflict with the tape utility or Windows SDK. Use /home/user/.cargo/bin/mt for mnemonic-transaction.
install  mt (release mt-cli-v0.6.0: mt-0.6.0-x86_64-linux-musl.tar.gz)
  [dry-run] download https://github.com/bg002h/mnemonic-transaction/releases/download/mt-cli-v0.6.0/mt-0.6.0-x86_64-linux-musl.tar.gz
  [dry-run] check that SHA256SUMS file's minisign signature (if minisign is installed); refuse a bad one
  [dry-run] verify its sha256 against the release's SHA256SUMS file; refuse on mismatch or no entry
  [dry-run] run 'mt --version'; refuse unless it prints 'mt 0.6.0'
  [dry-run] install /home/user/.cargo/bin/mt
install  me (release v0.18.0: mnemonic-engrave-v0.18.0-linux-musl-amd64.tar.gz)
  [dry-run] download https://github.com/bg002h/mnemonic-engrave/releases/download/v0.18.0/mnemonic-engrave-v0.18.0-linux-musl-amd64.tar.gz
  [dry-run] check that SHA256SUMS file's minisign signature (if minisign is installed); refuse a bad one
  [dry-run] verify its sha256 against the release's SHA256SUMS file; refuse on mismatch or no entry
  [dry-run] run 'me-preview --version'; refuse unless it prints 'me-preview 0.18.0'
  [dry-run] run 'me --version'; refuse unless it prints 'me 0.18.0'
  [dry-run] install /home/user/.cargo/bin/me
  [dry-run] install /home/user/.cargo/bin/me-preview
skip     mnemonic-gui

6 installed.

verify:
    mnemonic --version       md --version
    ms --version             mk --version
    mt --version             me --version
    mnemonic-gui --version

man pages installed to /home/user/.local/share/man/man1;
if "man <cli>" does not find them, run: man -M "/home/user/.local/share/man/man1" <cli>
```

Verify the install and list every subcommand:

```
$ mnemonic --version
mnemonic 0.117.0
```

```
$ mnemonic --help
engraving-bundle CLI for the m-format star (ms1 + mk1 + md1)

Usage: mnemonic [OPTIONS] <COMMAND>

Commands:
  bundle            emit a 3-card engraving bundle from a phrase or xpub
  verify-bundle     round-trip-check an engraved bundle
  convert           convert between seed/key formats (BIP-39 / BIP-32 / WIF / ms1 / mk1)
  addresses         list a wallet's receive/change addresses (batch, read-only)
  decode-address    decode a Bitcoin address → network(s) / script type / witness version / scriptPubKey
  export-wallet     emit watch-only wallet artifacts (Bitcoin Core importdescriptors, BIP-388 wallet_policy)
  import-wallet     import a third-party wallet blob into an m-format bundle (BSMS, Bitcoin Core, Coldcard, descriptor, Electrum, Jade, Sparrow, Specter)
  derive-child      derive deterministic child entropy / keys from a master xprv (BIP-85)
  electrum-decrypt  decrypt an Electrum field-encrypted secret (seed phrase / xprv) with a password
  final-word        emit the set of BIP-39 last words that yield a valid checksum for an N-1 partial phrase
  seed-xor          split a BIP-39 phrase into N XOR shares OR combine N shares back into a phrase
  seedqr            encode/decode SeedQR (BIP-39 mnemonic ↔ numeric digit-string QR payload)
  nostr             Wrap an existing nostr key (npub/nsec) as Bitcoin addresses/descriptors/WIF
  silent-payment    Derive a BIP-352 silent-payment receiver address (base + labeled) from a seed
  slip39            split a BIP-39 phrase or its entropy into SLIP-39 K-of-N shares (a Trezor opens another wallet with them) OR combine shares back
  ms-shares         split a secret into BIP-93 codex32 K-of-N (ms1) shares OR combine shares back
  gen-man           emit roff man pages for the whole CLI tree into a directory (clap-faithful)
  gui-schema        emit SPEC §7 GUI-overlay flag-surface schema JSON (companion to `mnemonic-gui` v0.2)
  repair            BCH error-correct a corrupted m-format card (ms1 / mk1 / md1 / mt1)
  inspect           describe the contents of an m-format card (ms1 / mk1 / md1)
  compare-cost      compare wsh-vs-tr per-spending-condition cost for a miniscript or descriptor
  xpub-search       search for a target (xpub, descriptor, address, or passphrase) under a seed or xpub
  verify-message    verify a Bitcoin message signature (legacy P2PKH signmessage + BIP-322 segwit/taproot)
  verify-nonce      check a signing device's nonces against RFC 6979 / BIP 340 with a test seed and the PSBT it signed
  restore           emit a watch-only restore document from a seed or --md1 (including single-sig templates); give --cosigner and seed inputs as needed
  build-descriptor  build a validated wsh(...) descriptor + BIP-388 policy from a JSON policy-tree spec
  word-card         encode an mk1/md1 card as an engravable BIP-39 Word Card (+ optional RAID), or --decode one back
  help              Print this message or the help of the given subcommand(s)

Options:
      --no-auto-repair     v0.22.0 — skip auto-fire repair on decode failures; preserve pre-v0.22 exit policy. Global flag. Honored by `convert`, `inspect`, and (v0.22.1+) `verify-bundle`. For `verify-bundle`, auto-fire is additionally gated on `std::io::stdout().is_terminal()` to preserve the legacy VerifyCheck-row behavior when output is piped or captured (per v0.22.1 D18 — TTY-conditional default). Standalone `repair` ignores this flag (the whole point of that subcommand IS repair). Under `--json` calling contexts the auto-fire emits a structured JSON envelope on stdout (per v0.22.1 D20) instead of text-form
      --allow-argv-secret  SPEC_constellation_cli_uniformity 6d — proceed even though secret material is on argv. Use it only where argv is safe (a single-user air-gapped box, an amnesic Tails session). The DECISION is not made here: `argv_guard::inspect` reads this flag out of raw `std::env::args()` before `Cli::try_parse()` runs; this declaration exists so clap ACCEPTS it and so `--help` and `gui-schema` show it. Greppable, so a reviewer can find every place a script opted in
  -h, --help               Print help
  -V, --version            Print version

RECOVERING A FORGOTTEN BIP-39 PASSPHRASE:
  If you have your seed words (entropy) but not the BIP-39 passphrase
  (the optional "25th word"): if you have a LIST of likely passphrases,
  `mnemonic xpub-search passphrase-of-xpub --passphrase-candidates-file
  <file> --target-xpub <a known xpub>` tests each candidate against a
  value you already know. To GENERATE or mutate a keyspace (wordlists,
  masks, typo models), `mnemonic` does not — an external open-source tool
  does: btcrecover searches passphrase candidates and confirms each by
  deriving an address / xpub / master-fingerprint at common default paths
  and matching a value you already know.
    btcrecover (maintained):  https://github.com/3rdIteration/btcrecover
    original:                 https://github.com/gurnec/btcrecover
  Pointer current as of 2026-05-25. Run untrusted recovery tools
  offline, on an air-gapped machine.

Exit status: 0 = done, every check passed. 64 = bad command line, nothing
ran. 101 = internal error. 130 = stopped by the operator. Other codes from
128 up = killed by a signal. Otherwise the sum (1 to 63) of: 1 a check said
no; 2 an input is invalid; 4 verify the result before trusting it; 8 refused
(network mismatch, secret on the command line, unsafe output); 16 a
correction was applied; 32 a file, device or helper failed.
```

\newpage

# 2. Single-sig card set from a seed phrase (file input)

Create a native-segwit (BIP-84, `m/84'/0'/0'`) single-sig 3-card bundle from one
seed phrase held in a file. Write the phrase to `seed0.txt` (here a public test
vector) and feed it on stdin:

```
$ printf '%s\n' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' > seed0.txt

```

```
$ cat seed0.txt
abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about
```

(`--scheme` choices for single-sig: `bip44`, `bip49`, `bip84`, `bip86`.) Run
the bundle. stdout carries the three cards to engrave; stderr carries the
human-readable engraving panel and the secret-material warning:

```
$ mnemonic bundle --scheme bip84 --network mainnet --slot @0.phrase=- < seed0.txt
# ms1 (entropy, BCH-checksummed)
ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f

# mk1 (xpub + origin)
mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l
mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn

# md1 (wallet policy)
md1pean9ssqyq802gggqpsq95peutks2z4qsjjn5z4jrwwujkrfcn5x7u88nrnyrygv
md1pean9ss99gtpr98q8s808l6szjkxjt6r83rk2jg0cqns0f30mtxq4agmphnztunt
md1pean9ssgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xclsk42kngjkxqx

# === Wallet bundle: bip84, mainnet ===
# ms1: 0b359
# mk1: 0b359
# fingerprint: 73c5da0a
# origin path: m/84'/0'/0'
# Template: bip84
# md1: 1c01
# wallet tie: 24ce9718
note: the card names wallet 24ce9718
warning: stdout carries private key material (can spend) — encrypt it (e.g. '| age -e ...')
```

Each card is printed once, grouped into 5-character blocks
(`ms10e ntrsq qqqqq ...`) -- exactly the form you punch or engrave. Add
`--no-engraving-card` to suppress the stderr panel when piping into other tools.

\newpage

# 3. Conventional 2-of-3 multisig from 3 seed phrases (per-device, file input)

A real multisig never lets one machine see more than one seed. Each cosigner
derives **only their public xpub** from their own seed file (on their own,
ideally air-gapped, device); the coordinator then combines the three **public**
keys into a watch-only `wsh(sortedmulti(...))`. No secret ever leaves its file.

Put each cosigner's seed in its own file:

```
$ printf '%s\n' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' > seed0.txt

```

```
$ printf '%s\n' 'legal winner thank year wave sausage worth useful legal winner thank yellow' > seed1.txt

```

```
$ printf '%s\n' 'letter advice cage absurd amount doctor acoustic avoid letter advice cage above' > seed2.txt

```

On each device, derive that cosigner's BIP-87 multisig fingerprint and account
xpub (`--scheme wsh-sortedmulti` implies the `m/87'/0'/0'` path) from the seed
file. Cosigner @0:

```
$ cat seed0.txt
abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about
```

```
$ mnemonic convert --from phrase=- --to fingerprint --scheme wsh-sortedmulti --network mainnet < seed0.txt
fingerprint: 73c5da0a
```

```
$ mnemonic convert --from phrase=- --to xpub        --scheme wsh-sortedmulti --network mainnet < seed0.txt
xpub: xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM
note: stdout is watch-only — public keys only, cannot spend
```

Cosigner @1:

```
$ cat seed1.txt
legal winner thank year wave sausage worth useful legal winner thank yellow
```

```
$ mnemonic convert --from phrase=- --to fingerprint --scheme wsh-sortedmulti --network mainnet < seed1.txt
fingerprint: b8688df1
```

```
$ mnemonic convert --from phrase=- --to xpub        --scheme wsh-sortedmulti --network mainnet < seed1.txt
xpub: xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9
note: stdout is watch-only — public keys only, cannot spend
```

Cosigner @2:

```
$ cat seed2.txt
letter advice cage absurd amount doctor acoustic avoid letter advice cage above
```

```
$ mnemonic convert --from phrase=- --to fingerprint --scheme wsh-sortedmulti --network mainnet < seed2.txt
fingerprint: 28645006
```

```
$ mnemonic convert --from phrase=- --to xpub        --scheme wsh-sortedmulti --network mainnet < seed2.txt
xpub: xpub6DB7HNqw6CZojxN85NuFTPWZhi2FagSnexPS1rv3nYQhngkmdHgb7iebYvTFmFKKDA3ozf5yezDsCH6cXAw3WZijviSZtZC2hjHn2uazz4z
note: stdout is watch-only — public keys only, cannot spend
```

Wrap each as an origin-annotated descriptor key `[fingerprint/87'/0'/0']xpub`
and combine into a 2-of-3 sorted-multisig descriptor (`/<0;1>/*` = the
external/change multipath). The assembled descriptor file:

```
$ cat multisig.desc
wsh(sortedmulti(2,[73c5da0a/87'/0'/0']xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM/<0;1>/*,[b8688df1/87'/0'/0']xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9/<0;1>/*,[28645006/87'/0'/0']xpub6DB7HNqw6CZojxN85NuFTPWZhi2FagSnexPS1rv3nYQhngkmdHgb7iebYvTFmFKKDA3ozf5yezDsCH6cXAw3WZijviSZtZC2hjHn2uazz4z/<0;1>/*))
```

Validate and canonicalise it (this also computes the BIP-380 checksum):

```
$ mnemonic export-wallet --descriptor "$(cat multisig.desc)" --format descriptor --network mainnet
wsh(sortedmulti(2,[73c5da0a/87'/0'/0']xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM/<0;1>/*,[b8688df1/87'/0'/0']xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9/<0;1>/*,[28645006/87'/0'/0']xpub6DB7HNqw6CZojxN85NuFTPWZhi2FagSnexPS1rv3nYQhngkmdHgb7iebYvTFmFKKDA3ozf5yezDsCH6cXAw3WZijviSZtZC2hjHn2uazz4z/<0;1>/*))#4wup4at0
note: stdout is watch-only — public keys only, cannot spend
```

The first receive address (here via the BSMS / BIP-129 record, which also
carries the `/0/*,/1/*` derivation):

```
$ mnemonic export-wallet --descriptor "$(cat multisig.desc)" --format bsms --network mainnet
BSMS 1.0
wsh(sortedmulti(2,[73c5da0a/87'/0'/0']xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM/<0;1>/*,[b8688df1/87'/0'/0']xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9/<0;1>/*,[28645006/87'/0'/0']xpub6DB7HNqw6CZojxN85NuFTPWZhi2FagSnexPS1rv3nYQhngkmdHgb7iebYvTFmFKKDA3ozf5yezDsCH6cXAw3WZijviSZtZC2hjHn2uazz4z/<0;1>/*))#4wup4at0
/0/*,/1/*
bc1qkssenl2m6t3aynza394sr9m86vt6md2v76kj52jun2xlwrdeaa4q84qtpl
note: stdout is watch-only — public keys only, cannot spend
```

Engrave the shared watch-only card set from the public descriptor (the md1
policy card is shared by all cosigners; each cosigner additionally backs up
their own seed as a single-sig ms1 set per section 2). With only public xpubs
supplied, the ms1 cards are empty placeholders:

```
$ mnemonic bundle --descriptor-file multisig.desc --network mainnet
# ms1 (omitted — descriptor watch-only mode)

# mk1[0] (cosigner 0 xpub + origin)
mk1ppmm66pqpcqhee8q79eutks2quzg3vs76zc6jkuyg2f6g9kqktgkrn2usgxe5z9f06hxk46wu9q4k25jnq8kp6xcpqphzhpgsy7ndj4y4exd
mk1ppmm66pplgxr8trr2w5zjcz3yjdljk09uqpundske0fyqydejr33h30x0m00tttdjjjjqs9ml2yga

# mk1[1] (cosigner 1 xpub + origin)
mk1ppegm5pqpcqhee8q7xux3r03quzg3vs7srw5lagha67c26qdy32l4cf4l7vcguc5z0uwdfgwafx3dzmj02p3qtffjqpx2r53hs0eyeupac97
mk1ppegm5pp7fz6fpwukqg0fqfv6hc42kr05h84ng8whqn9uc3dm3qa03segh9rwsps45ck8nn69jz0z

# mk1[2] (cosigner 2 xpub + origin)
mk1ppn6rcpqpcqhee8q7y5xg5qxquzg3vs7euu8zlgfj592wwtp5rvw6lw4n7c22ntkh3myr20vg0raur5mr4e59ef7u5p0s05ycuhaf60yser6
mk1ppn6rcppnezhhjv6cjmcqmu328ay376tgu7u2ty8elftecmq3qe7afhljx0g0raf8glaxy8s6kuna

# md1 (multisig wallet policy)
md1p3jr3pgqyz80tcggqpsgwzyxp0npeutks2dcdzxlrzsezsqc27rcs3pf8fqkczedzcwdg2jpxjqqf9jzw6
md1p3jr3pg9eqsdngy2jl4wddt5ac2ptv4f9xq0vr5dszqrw8aqcvavvdf6s2tq2yjfh72ecuuprkv3xj88py
md1p3jr3pg2tcqrexmpdj7jgqgmny8rr0z7vlj9lwhkzksrfy2hawzd0lnxz8x9qnlrn22rsdth285a44q85u
md1p3jr3pg04y695twfagxypd9xgqye0jgkjgth9szr6gztx47924sma9eav6pm4cye0xytgt8jfkeu6utcqx
md1p3jr3pgnwyr47xr9zcye2z4889s6pk8d0h2elv99f4mtcajp48ky8377p6d36u6zu5lwgald0fn04pnzj6
md1p3jr3pg4qtufu3tmexdvfduqd7g4r7jgld95w0w99jrul54uudsgsvlw5mlezq5p5hw38pfjhau

# === Wallet bundle: descriptor, mainnet ===
# Threshold: 2 of 3
# Cosigners:
#   @0: (no ms1; watch-only),mk1:def5a (73c5da0a @ m/87'/0'/0')
#   @1: (no ms1; watch-only),mk1:ca374 (b8688df1 @ m/87'/0'/0')
#   @2: (no ms1; watch-only),mk1:9e878 (28645006 @ m/87'/0'/0')
# Template: descriptor
# md1: c8c3
# wallet tie: 7ce4e0f1
# Recovery: any 2 of 3 signing keys + md1 (template card).
note: the 3 key cards name wallet 7ce4e0f1
note: stdout is watch-only — public keys only, cannot spend
```

## 3.4 Building from all seeds on one machine (multiple files, one command)

If instead you hold all the seeds yourself, you can build the whole bundle in a
single command, reading each seed from its own file into an environment
variable. It needs no per-device coordination, and the seeds stay off `argv`:
command substitution would put all three there, which the toolkit refuses at
exit 2 before parsing. The three seed files (shown again for reference):

```
$ cat seed0.txt
abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about
```

```
$ cat seed1.txt
legal winner thank year wave sausage worth useful legal winner thank yellow
```

```
$ cat seed2.txt
letter advice cage absurd amount doctor acoustic avoid letter advice cage above
```

Because seeds (not just xpubs) are supplied, this emits the **full secret card
set** -- one `ms1` per cosigner -- not the watch-only placeholders of 3.3:

```
$ export SEED0="$(cat seed0.txt)" SEED1="$(cat seed1.txt)" SEED2="$(cat seed2.txt)"

```

```
$ mnemonic bundle --scheme wsh-sortedmulti --threshold 2 --network mainnet --slot "@0.phrase=@env:SEED0" --slot "@1.phrase=@env:SEED1" --slot "@2.phrase=@env:SEED2"
warning: --multisig-path-family was not given, so the toolkit chose BIP-87 (m/87'/0'/0') for @0,@1,@2 and the cards record it. Verify that your wallet keeps these keys there (compare the first address with it) before trusting the cards.
warning: to state this choice explicitly, run:
  mnemonic bundle --scheme wsh-sortedmulti --threshold 2 --network mainnet --slot @0.phrase=@env:SEED0 --slot @1.phrase=@env:SEED1 --slot @2.phrase=@env:SEED2 --multisig-path-family bip87
note: the example above uses POSIX shell quoting.
# ms1[0] (entropy, BCH-checksummed)
ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f

# ms1[1] (entropy, BCH-checksummed)
ms10entrsqplh7lml0alh7lml0alh7lml0als5cclar2zmksh6

# ms1[2] (entropy, BCH-checksummed)
ms10entrsqzqgpqyqszqgpqyqszqgpqyqszqqlfm7mep84hunu

# mk1[0] (cosigner 0 xpub + origin)
mk1ppmm66pqpcqhee8q79eutks2quzg3vs76zc6jkuyg2f6g9kqktgkrn2usgxe5z9f06hxk46wu9q4k25jnq8kp6xcpqphzhpgsy7ndj4y4exd
mk1ppmm66pplgxr8trr2w5zjcz3yjdljk09uqpundske0fyqydejr33h30x0m00tttdjjjjqs9ml2yga

# mk1[1] (cosigner 1 xpub + origin)
mk1ppegm5pqpcqhee8q7xux3r03quzg3vs7srw5lagha67c26qdy32l4cf4l7vcguc5z0uwdfgwafx3dzmj02p3qtffjqpx2r53hs0eyeupac97
mk1ppegm5pp7fz6fpwukqg0fqfv6hc42kr05h84ng8whqn9uc3dm3qa03segh9rwsps45ck8nn69jz0z

# mk1[2] (cosigner 2 xpub + origin)
mk1ppn6rcpqpcqhee8q7y5xg5qxquzg3vs7euu8zlgfj592wwtp5rvw6lw4n7c22ntkh3myr20vg0raur5mr4e59ef7u5p0s05ycuhaf60yser6
mk1ppn6rcppnezhhjv6cjmcqmu328ay376tgu7u2ty8elftecmq3qe7afhljx0g0raf8glaxy8s6kuna

# md1 (multisig wallet policy)
md1p3jr3pgqyz80tcggqpsgwzyxp0npeutks2dcdzxlrzsezsqc27rcs3pf8fqkczedzcwdg2jpxjqqf9jzw6
md1p3jr3pg9eqsdngy2jl4wddt5ac2ptv4f9xq0vr5dszqrw8aqcvavvdf6s2tq2yjfh72ecuuprkv3xj88py
md1p3jr3pg2tcqrexmpdj7jgqgmny8rr0z7vlj9lwhkzksrfy2hawzd0lnxz8x9qnlrn22rsdth285a44q85u
md1p3jr3pg04y695twfagxypd9xgqye0jgkjgth9szr6gztx47924sma9eav6pm4cye0xytgt8jfkeu6utcqx
md1p3jr3pgnwyr47xr9zcye2z4889s6pk8d0h2elv99f4mtcajp48ky8377p6d36u6zu5lwgald0fn04pnzj6
md1p3jr3pg4qtufu3tmexdvfduqd7g4r7jgld95w0w99jrul54uudsgsvlw5mlezq5p5hw38pfjhau

# === Wallet bundle: wsh-sortedmulti, mainnet ===
# Threshold: 2 of 3
# Cosigners:
#   @0: ms1:def5a,mk1:def5a (73c5da0a @ m/87'/0'/0')
#   @1: ms1:ca374,mk1:ca374 (b8688df1 @ m/87'/0'/0')
#   @2: ms1:9e878,mk1:9e878 (28645006 @ m/87'/0'/0')
# Template: wsh-sortedmulti
# md1: c8c3
# wallet tie: 7ce4e0f1
# Recovery: any 2 of 3 signing keys + md1 (template card).
note: the 3 key cards name wallet 7ce4e0f1
warning: stdout carries private key material (can spend) — encrypt it (e.g. '| age -e ...')
```

Only one secret may arrive on stdin, so you cannot replace more than one
substitution with the `=-` file-redirect form -- a second `=-` is rejected:

```
$ mnemonic bundle --scheme wsh-sortedmulti --threshold 2 --network mainnet --slot @0.phrase=- --slot @1.phrase=- --slot "@2.phrase=@env:SEED2" < seed0.txt
error: at most one --slot @N.<secret>=- per invocation (single stdin per invocation)
```

\newpage

# 4. Card set -> Bitcoin Core wallet descriptor (and how to import)

`mnemonic restore --md1 <chunks>` reconstructs the watch-only wallet from the
**shared md1 card alone** -- no seeds needed. First produce that card from the
section-3 wallet (descriptor file shown again) and pull out its md1 chunks:

```
$ cat multisig.desc
wsh(sortedmulti(2,[73c5da0a/87'/0'/0']xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM/<0;1>/*,[b8688df1/87'/0'/0']xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9/<0;1>/*,[28645006/87'/0'/0']xpub6DB7HNqw6CZojxN85NuFTPWZhi2FagSnexPS1rv3nYQhngkmdHgb7iebYvTFmFKKDA3ozf5yezDsCH6cXAw3WZijviSZtZC2hjHn2uazz4z/<0;1>/*))
```

```
$ mnemonic bundle --descriptor-file multisig.desc --network mainnet --json | jq -r ".md1[]" > multisig.md1
note: the 3 key cards name wallet 7ce4e0f1
note: stdout is watch-only — public keys only, cannot spend
```

```
$ cat multisig.md1
md1p3jr3pgqyz80tcggqpsgwzyxp0npeutks2dcdzxlrzsezsqc27rcs3pf8fqkczedzcwdg2jpxjqqf9jzw6
md1p3jr3pg9eqsdngy2jl4wddt5ac2ptv4f9xq0vr5dszqrw8aqcvavvdf6s2tq2yjfh72ecuuprkv3xj88py
md1p3jr3pg2tcqrexmpdj7jgqgmny8rr0z7vlj9lwhkzksrfy2hawzd0lnxz8x9qnlrn22rsdth285a44q85u
md1p3jr3pg04y695twfagxypd9xgqye0jgkjgth9szr6gztx47924sma9eav6pm4cye0xytgt8jfkeu6utcqx
md1p3jr3pgnwyr47xr9zcye2z4889s6pk8d0h2elv99f4mtcajp48ky8377p6d36u6zu5lwgald0fn04pnzj6
md1p3jr3pg4qtufu3tmexdvfduqd7g4r7jgld95w0w99jrul54uudsgsvlw5mlezq5p5hw38pfjhau
```

Restore reconstructs the wallet from exactly those chunks. The default form
prints the descriptor and first address (note the address matches section 3 --
same wallet -- while the descriptor *string* differs because the md1 card stores
each key as a depth-0 master xpub, an equivalent serialisation):

```
$ mnemonic restore --network mainnet $(sed "s/^/--md1 /" multisig.md1)
2-of-3 multisig restore
CONFIRM: verify each cosigner fingerprint against your records before importing.
  descriptor: wsh(sortedmulti(2,[73c5da0a/87'/0'/0']xpub6BemYiVNp19a1SyyZSfGjq1cGbiBf4zSe4aPtayb3z18XpxVDc9biYKZf6x59n3ygbD2cChbh9yPZLguns3v7Jb5UByfgur7nd4rN9cAXyh/<0;1>/*,[b8688df1/87'/0'/0']xpub6BemYiVNp19ZzNRrxhwXbi7QAtviUfRXBNX4Bq1S1LDgWPsZuXmgMtbjiEFwTeGKnR9CZrdgCVeqDQ8WhFPwPXvWbLBZHTyrg1ZHURg94U4/<0;1>/*,[28645006/87'/0'/0']xpub6BemYiVNp19ZzE9EkGbRXq6ngj5nAsy1eVpJKQMi2ZkRPSGVRjxxkWpCR2M8APkTJ6rM3DniPzdzDJKS8Kxo5iTj8RZAdpAUXAbsvhBmpS9/<0;1>/*))#284ufd99
  first recv: bc1qkssenl2m6t3aynza394sr9m86vt6md2v76kj52jun2xlwrdeaa4q84qtpl
  cosigner @0: 73c5da0a [87'/0'/0']  from md1 (not independently verified)
  cosigner @1: b8688df1 [87'/0'/0']  from md1 (not independently verified)
  cosigner @2: 28645006 [87'/0'/0']  from md1 (not independently verified)
UNVERIFIED: no --from/--cosigner cross-check supplied; verify each cosigner fingerprint above against your records before importing
note: stdout is watch-only — public keys only, cannot spend
```

Add `--format bitcoin-core` for a ready-to-import `importdescriptors` request
array (external `.../0/*` + change `.../1/*`):

```
$ mnemonic restore --network mainnet $(sed "s/^/--md1 /" multisig.md1) --format bitcoin-core
[
  {
    "active": true,
    "desc": "wsh(sortedmulti(2,[73c5da0a/87'/0'/0']xpub6BemYiVNp19a1SyyZSfGjq1cGbiBf4zSe4aPtayb3z18XpxVDc9biYKZf6x59n3ygbD2cChbh9yPZLguns3v7Jb5UByfgur7nd4rN9cAXyh/0/*,[b8688df1/87'/0'/0']xpub6BemYiVNp19ZzNRrxhwXbi7QAtviUfRXBNX4Bq1S1LDgWPsZuXmgMtbjiEFwTeGKnR9CZrdgCVeqDQ8WhFPwPXvWbLBZHTyrg1ZHURg94U4/0/*,[28645006/87'/0'/0']xpub6BemYiVNp19ZzE9EkGbRXq6ngj5nAsy1eVpJKQMi2ZkRPSGVRjxxkWpCR2M8APkTJ6rM3DniPzdzDJKS8Kxo5iTj8RZAdpAUXAbsvhBmpS9/0/*))#f507s7vs",
    "internal": false,
    "range": [
      0,
      999
    ],
    "timestamp": 0
  },
  {
    "active": true,
    "desc": "wsh(sortedmulti(2,[73c5da0a/87'/0'/0']xpub6BemYiVNp19a1SyyZSfGjq1cGbiBf4zSe4aPtayb3z18XpxVDc9biYKZf6x59n3ygbD2cChbh9yPZLguns3v7Jb5UByfgur7nd4rN9cAXyh/1/*,[b8688df1/87'/0'/0']xpub6BemYiVNp19ZzNRrxhwXbi7QAtviUfRXBNX4Bq1S1LDgWPsZuXmgMtbjiEFwTeGKnR9CZrdgCVeqDQ8WhFPwPXvWbLBZHTyrg1ZHURg94U4/1/*,[28645006/87'/0'/0']xpub6BemYiVNp19ZzE9EkGbRXq6ngj5nAsy1eVpJKQMi2ZkRPSGVRjxxkWpCR2M8APkTJ6rM3DniPzdzDJKS8Kxo5iTj8RZAdpAUXAbsvhBmpS9/1/*))#mpn2n3dn",
    "internal": true,
    "range": [
      0,
      999
    ],
    "timestamp": 0
  }
]
2-of-3 multisig restore
CONFIRM: verify each cosigner fingerprint against your records before importing the payload above.
  descriptor: wsh(sortedmulti(2,[73c5da0a/87'/0'/0']xpub6BemYiVNp19a1SyyZSfGjq1cGbiBf4zSe4aPtayb3z18XpxVDc9biYKZf6x59n3ygbD2cChbh9yPZLguns3v7Jb5UByfgur7nd4rN9cAXyh/<0;1>/*,[b8688df1/87'/0'/0']xpub6BemYiVNp19ZzNRrxhwXbi7QAtviUfRXBNX4Bq1S1LDgWPsZuXmgMtbjiEFwTeGKnR9CZrdgCVeqDQ8WhFPwPXvWbLBZHTyrg1ZHURg94U4/<0;1>/*,[28645006/87'/0'/0']xpub6BemYiVNp19ZzE9EkGbRXq6ngj5nAsy1eVpJKQMi2ZkRPSGVRjxxkWpCR2M8APkTJ6rM3DniPzdzDJKS8Kxo5iTj8RZAdpAUXAbsvhBmpS9/<0;1>/*))#284ufd99
  first recv: bc1qkssenl2m6t3aynza394sr9m86vt6md2v76kj52jun2xlwrdeaa4q84qtpl
  cosigner @0: 73c5da0a [87'/0'/0']  from md1 (not independently verified)
  cosigner @1: b8688df1 [87'/0'/0']  from md1 (not independently verified)
  cosigner @2: 28645006 [87'/0'/0']  from md1 (not independently verified)
UNVERIFIED: no --from/--cosigner cross-check supplied; verify each cosigner fingerprint above against your records before importing
note: stdout is watch-only — public keys only, cannot spend
```

Import into Bitcoin Core: save the array, create a blank descriptor wallet, and
load it (these run against your own node, so their output is not shown here):

```
$ mnemonic restore --network mainnet $(sed "s/^/--md1 /" multisig.md1) --format bitcoin-core > wallet.json
$ bitcoin-cli -named createwallet wallet_name="multisig-2of3" disable_private_keys=true blank=true descriptors=true
$ bitcoin-cli -rpcwallet="multisig-2of3" importdescriptors "$(cat wallet.json)"
$ bitcoin-cli -rpcwallet="multisig-2of3" getnewaddress
```

Tips: `--timestamp now` skips the rescan for a fresh wallet (default `0` rescans
from genesis); `--range 0,4999` widens the gap limit; `--bitcoin-core-version 24`
targets older Core. `restore` also emits `--format descriptor` (the bare
`wsh(...)#checksum`) for other wallets.

\newpage

# 5. Custom degrading-miniscript wallet -- the pathological example (distinct keys per tier) + watch-only export

A four-tier vault -- our **pathological example** wallet. **Each tier uses its own distinct key set (no key reuse)**,
deliberately mixing all four Bitcoin timelock kinds:

| Tier | Spend condition | Timelock kind |
|---|---|---|
| 1 | **3-of-3** (K0,K1,K2) **+ secret word** | absolute height -- `after(1000000)` |
| 2 | **2-of-3** (K3,K4,K5) **+ secret word** | absolute time -- `after(1893456000)` |
| 3 | **both** K6 and K7 | relative blocks -- `older(65535)` |
| 4 | **any 1 of** K8,K9,K10 | relative time -- `older(4255898)` |

**The tier numbers are not a spending schedule.** At ten minutes per
block, tier 4 lets one signer spend after about 365 days, roughly 90 days
before tier 3 lets two signers spend together. Actual block intervals vary.
Do not use this example if the two signers must have priority.

That is **11 distinct keys** (3+3+2+3). Absolute locks (`after`) count from the
chain's height/clock; relative locks (`older`) count from each coin's own
confirmation. Encodings:

- `after(1000000)` -- absolute **block height** 1,000,000 (BIP-65; values below
  500,000,000 are heights).
- `after(1893456000)` -- absolute **Unix time** = 2030-01-01 00:00 UTC (values
  at/above 500,000,000 are timestamps).
- `older(65535)` -- relative **blocks**: 65,535 blocks (~455 days). This is the
  largest safe relative-block lock; `older(65536)` would be BIP-68
  consensus-masked to zero, and the toolkit warns if it sees one.
- `older(4255898)` -- relative **time**: BIP-68's time flag (bit 22) set, plus
  61,594 units x 512 s ~= 365 days.

## 5.1 The secret word (a hashlock shared by tiers 1 and 2)

Reusing a *hash* across tiers is fine -- it is not a key. The secret word is
`opensessame`; the descriptor commits to `H = sha256(sha256(word))` and a spend
reveals the 32-byte preimage `X = sha256(word)`:

```
$ python3 -c "import hashlib; w=b'opensessame'; X=hashlib.sha256(w).digest(); print('preimage X =', X.hex()); print('hash H     =', hashlib.sha256(X).hexdigest())"
preimage X = cd6f70a4440de96063f8dbd7a4a3bbcff6b993af6c83e08d87b359e0760ca9c6
hash H     = a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad
```

## 5.2 The guided builder caps complexity -- use the raw descriptor path

`mnemonic build-descriptor` runs a satisfiability + cost preview that it
**bounds** for funds-safety. An 11-key, 4-branch policy exceeds that envelope, so
the guided builder refuses and points you at the raw `--descriptor` path. The
policy-tree spec it reads:

```
$ cat policy.json
{
  "schema_version": 1,
  "wrapper": "wsh",
  "root": {
    "or_i": [
      {
        "and_v": [
          {
            "wrap": {
              "w": "v",
              "sub": {
                "after": 1000000
              }
            }
          },
          {
            "and_v": [
              {
                "wrap": {
                  "w": "v",
                  "sub": {
                    "sha256": "a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad"
                  }
                }
              },
              {
                "multi": {
                  "k": 3,
                  "keys": [
                    "[73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V",
                    "[73c5da0a/84'/0'/1']xpub6CatWdiZiodmYVtWLtEQsAg1H9ooS1bmsJUBwQ83FE1Fyk386FWcyicJgEZv3quZSJKA5dh5Lo2PbubMGxCfZtRthV6ST2qquL9w3HSzcUn",
                    "[73c5da0a/84'/0'/2']xpub6CatWdiZiodmbNGqcQxxjGN165QxTU4PwNNi9WrijYgYf7VxcmuFxosRw3foczLgRDbjDjJbqZhPCTfkcaWmL9BuSw98ybKKJtcHgWeryy6"
                  ]
                }
              }
            ]
          }
        ]
      },
      {
        "or_i": [
          {
            "and_v": [
              {
                "wrap": {
                  "w": "v",
                  "sub": {
                    "after": 1893456000
                  }
                }
              },
              {
                "and_v": [
                  {
                    "wrap": {
                      "w": "v",
                      "sub": {
                        "sha256": "a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad"
                      }
                    }
                  },
                  {
                    "multi": {
                      "k": 2,
                      "keys": [
                        "[73c5da0a/84'/0'/3']xpub6CatWdiZiodmdHurRokjbycCrxddTDJgTsyEAaQfKjkWbwUi79LAWG5gHjMCQB7BeJc47MkubXuZdf45JZHK1qcr1GZ5EwREUDVDLVdPkEC",
                        "[b8688df1/84'/0'/0']xpub6DNfJehqF1LUs9kwaqDu12Ajpz9psYVtbGhTykQo1CYdkkqV2vAyR4DiWXSTTDujWHzVy1AtV6ENGKWgwbLWqa4wXMZR4ZmdpRjQBG5EgTV",
                        "[b8688df1/84'/0'/1']xpub6DNfJehqF1LUsoh1a4XLG3yuFY1oCRJd6Bkba97xvW6SwvY71Nc6LvkqfDLWuyCivJ4eMDxgFtiTxnazgp8rYVzQSKR3L8EGRs9asBarqpe"
                      ]
                    }
                  }
                ]
              }
            ]
          },
          {
            "or_i": [
              {
                "and_v": [
                  {
                    "wrap": {
                      "w": "v",
                      "sub": {
                        "older": 65535
                      }
                    }
                  },
                  {
                    "multi": {
                      "k": 2,
                      "keys": [
                        "[b8688df1/84'/0'/2']xpub6DNfJehqF1LUwZ1DrFcQN365CDMPLSsrqpSwaz4eRrtYz9qWdsVH9JqsHpQ6yNGdG4VXGKbLgcxKkXtwTB5B4iCuHcmjomqR8z6NNxNpU51",
                        "[b8688df1/84'/0'/3']xpub6DNfJehqF1LUxb8gRSstbR9LcAxWgwD4V678z5FZ7BLftWzwQCt3yZb5eW4U8AVJwbKcZ2iegjjvKv2xggJpMBRkk3CE7bz7g4uMV7Qp3TU"
                      ]
                    }
                  }
                ]
              },
              {
                "and_v": [
                  {
                    "wrap": {
                      "w": "v",
                      "sub": {
                        "older": 4255898
                      }
                    }
                  },
                  {
                    "multi": {
                      "k": 1,
                      "keys": [
                        "[28645006/84'/0'/0']xpub6DBbzvudcQg2nS4tHSkrm7FGkXL6arWxEYoZ1g1GWbaNdWRobcJmxH8KQdjuzTZJtwDveibGd83eGzdGCR6NjSqpU8p2Xx4wWQK7iGBycAm",
                        "[28645006/84'/0'/1']xpub6DBbzvudcQg2sPDRWpqfEn5VzPiwrd1zNes4aHmmNUog9Jmc2fc2JSfM2E39YZy2iakmpWRpa3rXhzGNmd4GKiJEZxmTCftQpwBGd9ihVks",
                        "[28645006/84'/0'/2']xpub6DBbzvudcQg2uk9BrxsuxCWjsYsbfPYkPahQfmTVABfJ4j8TRxUnRd5eGgEXfgPJ63xcuTV9uny7pQBFbu3XKCn9rNxcNGRaDT9BD1gkBGZ"
                      ]
                    }
                  }
                ]
              }
            ]
          }
        ]
      }
    ]
  }
}
```

Running the guided builder on it:

```
$ mnemonic build-descriptor --spec policy.json --network mainnet
build-descriptor: refused — 1 diagnostic(s):
  [over_envelope] root: policy exceeds the always-previewable envelope (2^(11 keys + 1 hashes) × 9 timelock-states > cap 4096); use the raw `--descriptor` path for arbitrarily complex policies
```

(For a policy *within* the envelope -- fewer keys -- `build-descriptor --spec`
validates and emits it for you.) For arbitrarily complex policies you hand the
miniscript descriptor straight to `export-wallet` / `bundle`. The hand-written
descriptor file:

```
$ cat policy.desc
wsh(or_i(and_v(v:after(1000000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi(3,[73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*,[73c5da0a/84'/0'/1']xpub6CatWdiZiodmYVtWLtEQsAg1H9ooS1bmsJUBwQ83FE1Fyk386FWcyicJgEZv3quZSJKA5dh5Lo2PbubMGxCfZtRthV6ST2qquL9w3HSzcUn/<0;1>/*,[73c5da0a/84'/0'/2']xpub6CatWdiZiodmbNGqcQxxjGN165QxTU4PwNNi9WrijYgYf7VxcmuFxosRw3foczLgRDbjDjJbqZhPCTfkcaWmL9BuSw98ybKKJtcHgWeryy6/<0;1>/*))),or_i(and_v(v:after(1893456000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi(2,[73c5da0a/84'/0'/3']xpub6CatWdiZiodmdHurRokjbycCrxddTDJgTsyEAaQfKjkWbwUi79LAWG5gHjMCQB7BeJc47MkubXuZdf45JZHK1qcr1GZ5EwREUDVDLVdPkEC/<0;1>/*,[b8688df1/84'/0'/0']xpub6DNfJehqF1LUs9kwaqDu12Ajpz9psYVtbGhTykQo1CYdkkqV2vAyR4DiWXSTTDujWHzVy1AtV6ENGKWgwbLWqa4wXMZR4ZmdpRjQBG5EgTV/<0;1>/*,[b8688df1/84'/0'/1']xpub6DNfJehqF1LUsoh1a4XLG3yuFY1oCRJd6Bkba97xvW6SwvY71Nc6LvkqfDLWuyCivJ4eMDxgFtiTxnazgp8rYVzQSKR3L8EGRs9asBarqpe/<0;1>/*))),or_i(and_v(v:older(65535),multi(2,[b8688df1/84'/0'/2']xpub6DNfJehqF1LUwZ1DrFcQN365CDMPLSsrqpSwaz4eRrtYz9qWdsVH9JqsHpQ6yNGdG4VXGKbLgcxKkXtwTB5B4iCuHcmjomqR8z6NNxNpU51/<0;1>/*,[b8688df1/84'/0'/3']xpub6DNfJehqF1LUxb8gRSstbR9LcAxWgwD4V678z5FZ7BLftWzwQCt3yZb5eW4U8AVJwbKcZ2iegjjvKv2xggJpMBRkk3CE7bz7g4uMV7Qp3TU/<0;1>/*)),and_v(v:older(4255898),multi(1,[28645006/84'/0'/0']xpub6DBbzvudcQg2nS4tHSkrm7FGkXL6arWxEYoZ1g1GWbaNdWRobcJmxH8KQdjuzTZJtwDveibGd83eGzdGCR6NjSqpU8p2Xx4wWQK7iGBycAm/<0;1>/*,[28645006/84'/0'/1']xpub6DBbzvudcQg2sPDRWpqfEn5VzPiwrd1zNes4aHmmNUog9Jmc2fc2JSfM2E39YZy2iakmpWRpa3rXhzGNmd4GKiJEZxmTCftQpwBGd9ihVks/<0;1>/*,[28645006/84'/0'/2']xpub6DBbzvudcQg2uk9BrxsuxCWjsYsbfPYkPahQfmTVABfJ4j8TRxUnRd5eGgEXfgPJ63xcuTV9uny7pQBFbu3XKCn9rNxcNGRaDT9BD1gkBGZ/<0;1>/*))))))#4ld0crxa
```

Validate and canonicalise it (this adds the BIP-380 checksum). The full
canonical descriptor, with every xpub in full:

```
$ mnemonic export-wallet --descriptor "$(cat policy.desc)" --format descriptor --network mainnet
note: after(1000000) is block height 1000000, not a date and not 1000000 blocks from now. Bitcoin mainnet reaches it about May 2027.
note: after(1893456000) is the Unix time 1893456000: 1 January 2030, 00:00 UTC.
warning: a hash path opens only with a secret of exactly 32 bytes (64 hex characters). mnemonic sees only the hash, so it cannot check that. The hash of anything else, such as the text of a passphrase or the 64 characters themselves, gives a path that nobody can ever spend. For a new wallet, `ms hashlock` makes a secret of the right length, and its hash.
wsh(or_i(and_v(v:after(1000000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi(3,[73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*,[73c5da0a/84'/0'/1']xpub6CatWdiZiodmYVtWLtEQsAg1H9ooS1bmsJUBwQ83FE1Fyk386FWcyicJgEZv3quZSJKA5dh5Lo2PbubMGxCfZtRthV6ST2qquL9w3HSzcUn/<0;1>/*,[73c5da0a/84'/0'/2']xpub6CatWdiZiodmbNGqcQxxjGN165QxTU4PwNNi9WrijYgYf7VxcmuFxosRw3foczLgRDbjDjJbqZhPCTfkcaWmL9BuSw98ybKKJtcHgWeryy6/<0;1>/*))),or_i(and_v(v:after(1893456000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi(2,[73c5da0a/84'/0'/3']xpub6CatWdiZiodmdHurRokjbycCrxddTDJgTsyEAaQfKjkWbwUi79LAWG5gHjMCQB7BeJc47MkubXuZdf45JZHK1qcr1GZ5EwREUDVDLVdPkEC/<0;1>/*,[b8688df1/84'/0'/0']xpub6DNfJehqF1LUs9kwaqDu12Ajpz9psYVtbGhTykQo1CYdkkqV2vAyR4DiWXSTTDujWHzVy1AtV6ENGKWgwbLWqa4wXMZR4ZmdpRjQBG5EgTV/<0;1>/*,[b8688df1/84'/0'/1']xpub6DNfJehqF1LUsoh1a4XLG3yuFY1oCRJd6Bkba97xvW6SwvY71Nc6LvkqfDLWuyCivJ4eMDxgFtiTxnazgp8rYVzQSKR3L8EGRs9asBarqpe/<0;1>/*))),or_i(and_v(v:older(65535),multi(2,[b8688df1/84'/0'/2']xpub6DNfJehqF1LUwZ1DrFcQN365CDMPLSsrqpSwaz4eRrtYz9qWdsVH9JqsHpQ6yNGdG4VXGKbLgcxKkXtwTB5B4iCuHcmjomqR8z6NNxNpU51/<0;1>/*,[b8688df1/84'/0'/3']xpub6DNfJehqF1LUxb8gRSstbR9LcAxWgwD4V678z5FZ7BLftWzwQCt3yZb5eW4U8AVJwbKcZ2iegjjvKv2xggJpMBRkk3CE7bz7g4uMV7Qp3TU/<0;1>/*)),and_v(v:older(4255898),multi(1,[28645006/84'/0'/0']xpub6DBbzvudcQg2nS4tHSkrm7FGkXL6arWxEYoZ1g1GWbaNdWRobcJmxH8KQdjuzTZJtwDveibGd83eGzdGCR6NjSqpU8p2Xx4wWQK7iGBycAm/<0;1>/*,[28645006/84'/0'/1']xpub6DBbzvudcQg2sPDRWpqfEn5VzPiwrd1zNes4aHmmNUog9Jmc2fc2JSfM2E39YZy2iakmpWRpa3rXhzGNmd4GKiJEZxmTCftQpwBGd9ihVks/<0;1>/*,[28645006/84'/0'/2']xpub6DBbzvudcQg2uk9BrxsuxCWjsYsbfPYkPahQfmTVABfJ4j8TRxUnRd5eGgEXfgPJ63xcuTV9uny7pQBFbu3XKCn9rNxcNGRaDT9BD1gkBGZ/<0;1>/*))))))#4ld0crxa
note: stdout is watch-only — public keys only, cannot spend
```

First receive address (Mainnet), via the BSMS record:

```
$ mnemonic export-wallet --descriptor "$(cat policy.desc)" --format bsms --network mainnet
note: after(1000000) is block height 1000000, not a date and not 1000000 blocks from now. Bitcoin mainnet reaches it about May 2027.
note: after(1893456000) is the Unix time 1893456000: 1 January 2030, 00:00 UTC.
warning: a hash path opens only with a secret of exactly 32 bytes (64 hex characters). mnemonic sees only the hash, so it cannot check that. The hash of anything else, such as the text of a passphrase or the 64 characters themselves, gives a path that nobody can ever spend. For a new wallet, `ms hashlock` makes a secret of the right length, and its hash.
BSMS 1.0
wsh(or_i(and_v(v:after(1000000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi(3,[73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*,[73c5da0a/84'/0'/1']xpub6CatWdiZiodmYVtWLtEQsAg1H9ooS1bmsJUBwQ83FE1Fyk386FWcyicJgEZv3quZSJKA5dh5Lo2PbubMGxCfZtRthV6ST2qquL9w3HSzcUn/<0;1>/*,[73c5da0a/84'/0'/2']xpub6CatWdiZiodmbNGqcQxxjGN165QxTU4PwNNi9WrijYgYf7VxcmuFxosRw3foczLgRDbjDjJbqZhPCTfkcaWmL9BuSw98ybKKJtcHgWeryy6/<0;1>/*))),or_i(and_v(v:after(1893456000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi(2,[73c5da0a/84'/0'/3']xpub6CatWdiZiodmdHurRokjbycCrxddTDJgTsyEAaQfKjkWbwUi79LAWG5gHjMCQB7BeJc47MkubXuZdf45JZHK1qcr1GZ5EwREUDVDLVdPkEC/<0;1>/*,[b8688df1/84'/0'/0']xpub6DNfJehqF1LUs9kwaqDu12Ajpz9psYVtbGhTykQo1CYdkkqV2vAyR4DiWXSTTDujWHzVy1AtV6ENGKWgwbLWqa4wXMZR4ZmdpRjQBG5EgTV/<0;1>/*,[b8688df1/84'/0'/1']xpub6DNfJehqF1LUsoh1a4XLG3yuFY1oCRJd6Bkba97xvW6SwvY71Nc6LvkqfDLWuyCivJ4eMDxgFtiTxnazgp8rYVzQSKR3L8EGRs9asBarqpe/<0;1>/*))),or_i(and_v(v:older(65535),multi(2,[b8688df1/84'/0'/2']xpub6DNfJehqF1LUwZ1DrFcQN365CDMPLSsrqpSwaz4eRrtYz9qWdsVH9JqsHpQ6yNGdG4VXGKbLgcxKkXtwTB5B4iCuHcmjomqR8z6NNxNpU51/<0;1>/*,[b8688df1/84'/0'/3']xpub6DNfJehqF1LUxb8gRSstbR9LcAxWgwD4V678z5FZ7BLftWzwQCt3yZb5eW4U8AVJwbKcZ2iegjjvKv2xggJpMBRkk3CE7bz7g4uMV7Qp3TU/<0;1>/*)),and_v(v:older(4255898),multi(1,[28645006/84'/0'/0']xpub6DBbzvudcQg2nS4tHSkrm7FGkXL6arWxEYoZ1g1GWbaNdWRobcJmxH8KQdjuzTZJtwDveibGd83eGzdGCR6NjSqpU8p2Xx4wWQK7iGBycAm/<0;1>/*,[28645006/84'/0'/1']xpub6DBbzvudcQg2sPDRWpqfEn5VzPiwrd1zNes4aHmmNUog9Jmc2fc2JSfM2E39YZy2iakmpWRpa3rXhzGNmd4GKiJEZxmTCftQpwBGd9ihVks/<0;1>/*,[28645006/84'/0'/2']xpub6DBbzvudcQg2uk9BrxsuxCWjsYsbfPYkPahQfmTVABfJ4j8TRxUnRd5eGgEXfgPJ63xcuTV9uny7pQBFbu3XKCn9rNxcNGRaDT9BD1gkBGZ/<0;1>/*))))))#4ld0crxa
/0/*,/1/*
bc1q4g7564xxd9hj68hqwu5e558cqafhsklerkr0asfzqp6puq74veesrp6qss
note: stdout is watch-only — public keys only, cannot spend
```

## 5.3 Engrave the card set

Because every key is **distinct**, this is a valid BIP-388 wallet policy, so --
unlike a key-reusing policy -- `bundle` will engrave it. With only public xpubs
supplied, the result is watch-only (the ms1 cards are empty placeholders). The
descriptor file it reads:

```
$ cat policy.desc
wsh(or_i(and_v(v:after(1000000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi(3,[73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*,[73c5da0a/84'/0'/1']xpub6CatWdiZiodmYVtWLtEQsAg1H9ooS1bmsJUBwQ83FE1Fyk386FWcyicJgEZv3quZSJKA5dh5Lo2PbubMGxCfZtRthV6ST2qquL9w3HSzcUn/<0;1>/*,[73c5da0a/84'/0'/2']xpub6CatWdiZiodmbNGqcQxxjGN165QxTU4PwNNi9WrijYgYf7VxcmuFxosRw3foczLgRDbjDjJbqZhPCTfkcaWmL9BuSw98ybKKJtcHgWeryy6/<0;1>/*))),or_i(and_v(v:after(1893456000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi(2,[73c5da0a/84'/0'/3']xpub6CatWdiZiodmdHurRokjbycCrxddTDJgTsyEAaQfKjkWbwUi79LAWG5gHjMCQB7BeJc47MkubXuZdf45JZHK1qcr1GZ5EwREUDVDLVdPkEC/<0;1>/*,[b8688df1/84'/0'/0']xpub6DNfJehqF1LUs9kwaqDu12Ajpz9psYVtbGhTykQo1CYdkkqV2vAyR4DiWXSTTDujWHzVy1AtV6ENGKWgwbLWqa4wXMZR4ZmdpRjQBG5EgTV/<0;1>/*,[b8688df1/84'/0'/1']xpub6DNfJehqF1LUsoh1a4XLG3yuFY1oCRJd6Bkba97xvW6SwvY71Nc6LvkqfDLWuyCivJ4eMDxgFtiTxnazgp8rYVzQSKR3L8EGRs9asBarqpe/<0;1>/*))),or_i(and_v(v:older(65535),multi(2,[b8688df1/84'/0'/2']xpub6DNfJehqF1LUwZ1DrFcQN365CDMPLSsrqpSwaz4eRrtYz9qWdsVH9JqsHpQ6yNGdG4VXGKbLgcxKkXtwTB5B4iCuHcmjomqR8z6NNxNpU51/<0;1>/*,[b8688df1/84'/0'/3']xpub6DNfJehqF1LUxb8gRSstbR9LcAxWgwD4V678z5FZ7BLftWzwQCt3yZb5eW4U8AVJwbKcZ2iegjjvKv2xggJpMBRkk3CE7bz7g4uMV7Qp3TU/<0;1>/*)),and_v(v:older(4255898),multi(1,[28645006/84'/0'/0']xpub6DBbzvudcQg2nS4tHSkrm7FGkXL6arWxEYoZ1g1GWbaNdWRobcJmxH8KQdjuzTZJtwDveibGd83eGzdGCR6NjSqpU8p2Xx4wWQK7iGBycAm/<0;1>/*,[28645006/84'/0'/1']xpub6DBbzvudcQg2sPDRWpqfEn5VzPiwrd1zNes4aHmmNUog9Jmc2fc2JSfM2E39YZy2iakmpWRpa3rXhzGNmd4GKiJEZxmTCftQpwBGd9ihVks/<0;1>/*,[28645006/84'/0'/2']xpub6DBbzvudcQg2uk9BrxsuxCWjsYsbfPYkPahQfmTVABfJ4j8TRxUnRd5eGgEXfgPJ63xcuTV9uny7pQBFbu3XKCn9rNxcNGRaDT9BD1gkBGZ/<0;1>/*))))))#4ld0crxa
```

The watch-only card set:

```
$ mnemonic bundle --descriptor-file policy.desc --network mainnet
note: after(1000000) is block height 1000000, not a date and not 1000000 blocks from now. Bitcoin mainnet reaches it about May 2027.
note: after(1893456000) is the Unix time 1893456000: 1 January 2030, 00:00 UTC.
warning: a hash path opens only with a secret of exactly 32 bytes (64 hex characters). mnemonic sees only the hash, so it cannot check that. The hash of anything else, such as the text of a passphrase or the 64 characters themselves, gives a path that nobody can ever spend. For a new wallet, `ms hashlock` makes a secret of the right length, and its hash.
# ms1 (omitted — descriptor watch-only mode)

# mk1[0] (cosigner 0 xpub + origin)
mk1pp293kpqpcqsd6kldfeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qdzudl96ccqjtcdt
mk1pp293kpp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6ndgkxe7a7m9jlk7sy950s

# mk1[1] (cosigner 1 xpub + origin)
mk1ppdxdppqpcqsd6kldfeutks2lcpafqyqsqygpqyqsqygrqyqsqyqfz9jrel0x27me4pjk9uasssulhxkl96863j7zkx7crh0vd7heq4fyuh9
mk1ppdxdpppxf3c9895ghkha0gk58rcw6qzw4cdxzxd3en9mnxhqdpwsx2ec6jxdf33axrmjszkn4t8pc6l88xknxskw5sjcd2ughyhxzden

# mk1[2] (cosigner 2 xpub + origin)
mk1ppe0f6pqpcqsd6kldfeutks2lcpafqyqsqygpqyqsqyg9qyqsqyqfz9jrel0x27ma4nxjquuhc32y6rxwxttx8w3xuf3srx3ymthev5345yn
mk1ppe0f6pp6l2errqlch68l94cdsr0vpczp3r2nl3fl8w9u69d9kyunwhx5kj2kz0z0gzur658w5ztm5n7ydhvh5afvyz824s35yatm5xay

# mk1[3] (cosigner 3 xpub + origin)
mk1ppwlpvpqpcqsd6kldfeutks2lcpafqyqsqygpqyqsqyg8qyqsqyqfz9jrel0x27m46avmph7l9hudyflwggranpmd7avuck97r54su3tgf8d
mk1ppwlpvppkasq24gnq3578mne3sjr6yqz7mkeplsf50pwl7utrxuuvh02w0jpye84uspyzdujgj02d9u9ynsh0skyfqra56ne6hdj26hja

# mk1[4] (cosigner 4 xpub + origin)
mk1pp63lhpqpcqsd6kld2ux3r03qvzg3vs7afghae0rhwz39k4sk9ejeku6jn6z5ng97tlv6kn0ru5kswgtdzmrgpk7l5pz79w44cqcplcyu7j6
mk1pp63lhpp450k4vmqvakpywv7pkdanhr5g2a605szqzpgggzzg55fzuu4zn287lpvtgjdn5hxkwm9h

# mk1[5] (cosigner 5 xpub + origin)
mk1ppjw69pqpcqsd6kld2ux3r03lcpafqyqsqygpqyqsqygrqyqsqyqfz9jrm49zlh9y44lf6jq54x4sk40zyu8yrpjjgjqx760j6lhawc6rg2w
mk1ppjw69pp5zrzs70jdmtqvx7wwt0z66qr5khh37ffam35enlqler9y056mgrnahrfgxkkuw8r64ptghq93kxf8dz55g6ql3j04yn26s4dn

# mk1[6] (cosigner 6 xpub + origin)
mk1ppnwkypqpcqsd6kld2ux3r03lcpafqyqsqygpqyqsqyg9qyqsqyqfz9jrm49zlh9nhqhte49t6kp4ew6lhrhf7t7ects6guth7tlzwv6e9r6
mk1ppnwkyppe6pcswdrm73ejss4lts9qcszq6fnt9u8jvs93uep30g6dqtng0aj0c55pz0eykxhftlk456pzlvehtzxgyp9s32c5y7acw2hy

# mk1[7] (cosigner 7 xpub + origin)
mk1pp4cgppqpcqsd6kld2ux3r03lcpafqyqsqygpqyqsqyg8qyqsqyqfz9jrm49zlh9qh3za8msktlmcqvgkmuj2dwpkhhlkcdn425a9z6fevh8
mk1pp4cgpppa4zhsvtx5p6e3s3rggp2ezqz979cuua2cye3dpjpc6nlu60er2cx8uh4vfyal63djz5gad5s5pf2uyqctul2gt8qxm80uevj0

# mk1[8] (cosigner 8 xpub + origin)
mk1pp85lgpqpcqsd6kldg5xg5qxqvzg3vs76psuyrqg8vt6w7wmgj73n889zv2eymp4zxqs9x6du0nfrz8e7qgymg03kcptxccedcwstnj6h4gz
mk1pp85lgppudnky9jhqsh5zpemaskg7ht32a5xh89h8wkwwt7ke08nrvkdfs7napjd7d492czp0d307

# mk1[9] (cosigner 9 xpub + origin)
mk1pp5lydpqpcqsd6kldg5xg5qxlcpafqyqsqygpqyqsqygrqyqsqyqfz9jrmgxrssvl9l6s7es0gykkfrlmp54wjaaznrywkr8g92ea8uk8xh7
mk1pp5lydppzx6t3lmtep8skfujv0xfalsrxwl3g9hkccvpd8xsrz64u2ncgunuyjafvpjwuctzc2jexlhzte420jxk3cs5xd08gmgxcvqx2

# mk1[10] (cosigner 10 xpub + origin)
mk1pp5egupqpcqsd6kldg5xg5qxlcpafqyqsqygpqyqsqyg9qyqsqyqfz9jrmgxrssvu605eg3e8nx3qv65dr8wap7w6n9pudyayrejh7l72lem
mk1pp5egupp9jwhy7qnx8r24vls4gl055grp683k8luk3chss0cnthusns607jerrdxzxuh07l4mhgs6ut6pxj2v5wqhs3f39y08vcg67r83

# md1 (multisig wallet policy)
md1p7s9w4cq92802ggrh4yyvaafp9rh4yykw75ss802ggem6jz2802gfvaafpqw75s3nh4yy4dyj3ehk6qz6sg
md1p7s9w4cyqqcyefntvqq7sjqfntk5ymnjqjatj0sucqg70h4gdtkemje3rw4fp6rc6cckmmv0cdpd47wsaw4
md1p7s9w4cgznwdq3tgcggqjv5e4kuxmmzqye4m2zdeeqfw4e8cwvqy08m65x4mvaevc3h25sreukz39a4sh55
md1p7s9w4c0583433dhkpfhxsg45vzydzk2v6uqqq0llccy9n5e4cqzq7zdpsq5f5r8rq883w6pm47ddw7fdep
md1p7s9w4cng9pw0za5z3883w6pgmnchdq5jux3r03twrg3hckhp5gmutms6yd7xpgv3gqdy5uc2y8myptx6jh
md1p7s9w4c5ezsq63gv3gqv9k6zqfff6p2eph8wftp5uf6f2zcgefcpupmel75q5435j7seugmma2zhx0kzxap
md1p7s9w4cmk2jg0cqns0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nvwdgxkk7xjplychhz
md1p7s9w4cajk9uasssulhxkl96863j7zkx7cvnrs2wtg30d0673dgw8sa5qyats6vyvmrnxt9e80h75hqdpnr
md1p7s9w4ezue4crgt5pjkwx53n2vv0fs7u5q45a2ecwxheee5hdve5s8897y23xsen3j6e3mp6e4l0rc24a9s
md1p7s9w4ex3xuf33474jxxpl30507ttsmqx7crsyrzx48lzn7wute526tvfexawdfdy4vy7y4gzqgk6mvl8da
md1p7s9w4et6qhq74pm4qj7ayl3rdcawhtxcdlhedlrfz0mjzqlvcwm0ht8twcq925fsg60ranc3rcm2emjjdu
md1p7s9w4e08nrpy85gq9ahdjrlqng7zalackxdecew75ulyzfj0teqzgymey3y756tc2f8pfhuejqp46pf8d3
md1p7s9w4enrhwz39k4sk9ejeku6jn6z5ng97tlv6kn0ru5kswgtdzmrgpk7l5pzltgld2ekqf55amwhxfj04z
md1p7s9w4eh8dsfrn8sdn0vacazzhwnayqsqs2zzqsj99zgh89g52ftt7n4ypf2dtpd27yfcwwsalwkkxj4qz2
md1p7s9w4eeqcv5jysp6pp3g08exa4sxr0889h3ddqp6ttmcly57ac6vels0u3jj86dd5pe7mg4mafw6upqy98
md1p7s9w4e7xjsdddcuw842zk3wqtrvvd8wpwhn22h4vrtja4lw8wnuhanshph8g8zpe50068tf9ffv2a8ek4f
md1p7s9w46qegg2l4czsvgpqdye4j7rexgzc7vsch5dxs9e587e8u22q38ujtrt54lm26dq30avvrfw7rm20ak
md1p7s9w46xewp0z960hpvhlhsqc3dhey56urd00l0k527p3v6s8txxzydpq9tygqghchrnn4q3q3605w6rqlw
md1p7s9w46fvzvcksequdfl7d8u34vrr7t6kyjwlagkep2ywk6g2q55qswch5auak39arxww2sg6l2djrq0cvt
md1p7s9w46vnzkfxcdg3sypfkn0ru6gc370szpx6rudkq2e7xemzzetsgt6pqua7cty0t4c4wuvpzjp7ts4f4s
md1p7s9w46ngdwwtwwavuuhadj70xxev6nyljlag0vc85ztty3las62hfw73f3j8zx6t3lmte8vjjc4mdutpzk
md1p7s9w465y7ze8jf3ue8h7qvem79qk7mrps95u6qvt2h320prj0sjt49sxfmnpvtp2tym7unukp8crp0glnp
md1p7s9w46e9u64wd86v5gunengsxd2x3nhwsl8dfjs79jwhy7qnx8r24vls4gl055grp683kf6kgm9pjpejp4
md1p7s9w46ullj68z7zplzdwljzwrfl6tyvd5cgmjalm7hwazrt30gy6gakwtmhcdrwfy4

# === Wallet bundle: descriptor, mainnet ===
# Cosigners:
#   @0: (no ms1; watch-only),mk1:51636 (73c5da0a @ m/84'/0'/0')
#   @1: (no ms1; watch-only),mk1:699a1 (73c5da0a @ m/84'/0'/1')
#   @2: (no ms1; watch-only),mk1:cbd3a (73c5da0a @ m/84'/0'/2')
#   @3: (no ms1; watch-only),mk1:77c2c (73c5da0a @ m/84'/0'/3')
#   @4: (no ms1; watch-only),mk1:d47f7 (b8688df1 @ m/84'/0'/0')
#   @5: (no ms1; watch-only),mk1:93b45 (b8688df1 @ m/84'/0'/1')
#   @6: (no ms1; watch-only),mk1:9bac4 (b8688df1 @ m/84'/0'/2')
#   @7: (no ms1; watch-only),mk1:ae101 (b8688df1 @ m/84'/0'/3')
#   @8: (no ms1; watch-only),mk1:3d3e8 (28645006 @ m/84'/0'/0')
#   @9: (no ms1; watch-only),mk1:a7c8d (28645006 @ m/84'/0'/1')
#   @10: (no ms1; watch-only),mk1:a651c (28645006 @ m/84'/0'/2')
# Template: descriptor
# md1: 5a70
# wallet tie: 06eadf6a
# Recovery: general policy, not k-of-n (the md1 policy decides which key sets can spend); keep all 11 signing keys, any hash preimages it names, and md1 (template card).
note: the 11 key cards name wallet 06eadf6a
note: stdout is watch-only — public keys only, cannot spend
```

## 5.4 Restore round-trip -- the card set reconstructs the same first address

This 11-key, 4-branch policy is about as complex as a BIP-388 wallet gets, but
the md1 cards carry it faithfully: take the md1 chunks and `restore` to read back
the descriptor and its first address. The reconstructed first address is
**identical** to the canonical descriptor's (section 5.2) -- proof the card set
round-trips this whole policy without loss, every `after`/`older`/`sha256` lock
and `multi(...)` threshold across all four `or_i` branches preserved.

Appendix B carries the depth->=2 *taproot* twin of this idea. It used to be the
one shape the shipped `mnemonic` refused to restore; since v0.97.0 it is
supported too, so both round-trips below run on the real shipped binary.

```
$ mnemonic bundle --descriptor-file policy.desc --network mainnet --json | jq -r ".md1[]" > policy.md1
note: after(1000000) is block height 1000000, not a date and not 1000000 blocks from now. Bitcoin mainnet reaches it about May 2027.
note: after(1893456000) is the Unix time 1893456000: 1 January 2030, 00:00 UTC.
warning: a hash path opens only with a secret of exactly 32 bytes (64 hex characters). mnemonic sees only the hash, so it cannot check that. The hash of anything else, such as the text of a passphrase or the 64 characters themselves, gives a path that nobody can ever spend. For a new wallet, `ms hashlock` makes a secret of the right length, and its hash.
note: the 11 key cards name wallet 06eadf6a
note: stdout is watch-only — public keys only, cannot spend
```

```
$ mnemonic restore --network mainnet $(sed "s/^/--md1 /" policy.md1)
note: after(1000000) is block height 1000000, not a date and not 1000000 blocks from now. Bitcoin mainnet reaches it about May 2027.
note: after(1893456000) is the Unix time 1893456000: 1 January 2030, 00:00 UTC.
note: a hash path opens only with a secret of exactly 32 bytes (64 hex characters). mnemonic sees only the hash, so it cannot check that.
miniscript policy restore (11 cosigners)
CONFIRM: verify each cosigner fingerprint against your records before importing.
  descriptor: wsh(or_i(and_v(v:after(1000000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi(3,[73c5da0a/84'/0'/0']xpub6BemYiVNp19ZzsXfZEitq3w1XJmqRCJcSbxPVjjkZEbmdd445fc9CJ9qiRzFf5MLa3KsF6tb8rWoVUfQW489vNiYJUAYvfiaDBP3Tq1adUC/<0;1>/*,[73c5da0a/84'/0'/1']xpub6BemYiVNp19a4ixx5zcrcQkt1gzKUazQNvK4TNzJYiHrYwoEyi5EC6qmA4dLYWirABF9dDyK8rAAS31QTiwXRhVsUQmWgMeQd9gF7tjL9dt/<0;1>/*,[73c5da0a/84'/0'/2']xpub6BemYiVNp19a7bMHMXMQUWSspcbUW3T2SzDafViz32y9EKG5WETsBC6tQsjE7f9y96XimKaqdcqA2b5ooMFdBxFtDrpDCv7t2i8bm8hR53S/<0;1>/*))),or_i(and_v(v:after(1893456000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi(2,[73c5da0a/84'/0'/3']xpub6BemYiVNp19a9WzJAv9BMDh5bVp9VnhJyVp6gZGvdE37B9EpzbtmieK8mZQctqvUNBY3ex39Pb3LTnU8VL2AsegpnCE9UGDoC31XR3WAZWn/<0;1>/*,[b8688df1/84'/0'/0']xpub6BemYiVNp19a2Q7Yh4tnz2XbBSE35qiWtfWyoeiSrU3mRgMJASFzwWD6fi3MJXtmV7xqxGfEjCEzwQh76naRg9tj5j29BzPMi9enXJFp5Hh/<0;1>/*,[b8688df1/84'/0'/1']xpub6BemYiVNp19a343cgJCEF4Lkbz61QiXFPaa7Q3Rcmmbacr3v8th7sNkDpPwQmHBku82zLVT2Vzj6dsmQr1NmP5pBzgsmTYqzKb4yD6T84ZT/<0;1>/*))),or_i(and_v(v:older(65535),multi(2,[b8688df1/84'/0'/2']xpub6BemYiVNp19a6oMpxVHJM3SvYfRbYk6V9DGTQtNJH8Pgf5MKmPaJfkqFSzzzpgFfEtTsFb5gvixxRd5McNK5uJ2gqzETwCT92i1kisSt5xi/<0;1>/*,[b8688df1/84'/0'/3']xpub6BemYiVNp19a7qVHXgYnaRWBxd2iuERgnUveoyZCxSqoZSWkXiy5W1aTogfMyUULvRHxYJCzvqkZ11DNqsYjBmFYJQexF2bqZnpjqBDvs3W/<0;1>/*)),and_v(v:older(4255898),multi(1,[28645006/84'/0'/0']xpub6BemYiVNp19ZzDMyfc6TFHCG9DFcjBi9ft6Xq4LpA4aqbZPXLkCe9SNyY2cGHFenn8aXMkcbQdivJ8Y6YGLvr9H42vRCA7ua5veGXuAqXM8/<0;1>/*,[28645006/84'/0'/1']xpub6BemYiVNp19a5AWWtzBFix2VP5eTzxDBozA3Pg7K1wp97MjKmoVtVbv19cuVqN4Wbn7NXYT9MZXoj8BD7UJpSQjU8kNcpqj3QTWRSrBAVBj/<0;1>/*,[28645006/84'/0'/2']xpub6BemYiVNp19a7XSHF8DWSNTjGEo7oijwpuzPV9o2oefm2n6BB6NecnLJQ56sxUUmyFKDcVWUhJePqY65wkJ5RuDPRAZmzSGCnyUL2gQgfkg/<0;1>/*))))))#rt43kz5s
  first recv: bc1q4g7564xxd9hj68hqwu5e558cqafhsklerkr0asfzqp6puq74veesrp6qss
  cosigner @0: 73c5da0a [84'/0'/0']  from md1 (not independently verified)
  cosigner @1: 73c5da0a [84'/0'/1']  from md1 (not independently verified)
  cosigner @2: 73c5da0a [84'/0'/2']  from md1 (not independently verified)
  cosigner @3: 73c5da0a [84'/0'/3']  from md1 (not independently verified)
  cosigner @4: b8688df1 [84'/0'/0']  from md1 (not independently verified)
  cosigner @5: b8688df1 [84'/0'/1']  from md1 (not independently verified)
  cosigner @6: b8688df1 [84'/0'/2']  from md1 (not independently verified)
  cosigner @7: b8688df1 [84'/0'/3']  from md1 (not independently verified)
  cosigner @8: 28645006 [84'/0'/0']  from md1 (not independently verified)
  cosigner @9: 28645006 [84'/0'/1']  from md1 (not independently verified)
  cosigner @10: 28645006 [84'/0'/2']  from md1 (not independently verified)
UNVERIFIED: no --from/--cosigner cross-check supplied; verify each cosigner fingerprint above against your records before importing
note: stdout is watch-only — public keys only, cannot spend
```

(As in section 6.3, `restore` re-serialises each key as a depth-0 `xpub661My...`
-- a different descriptor string, identical addresses. Compare the `first recv:`
line above with the BSMS first address in 5.2: byte-for-byte the same.)

## 5.5 Watch-only export for Nunchuk / Core / Sparrow

There is no dedicated `nunchuk` emitter, but Nunchuk imports miniscript wallets
from a **descriptor** or a **BSMS (BIP-129)** record -- both shown above in 5.2
(`--format descriptor` for *Add Wallet -> Import -> descriptor*, and
`--format bsms` for the multisig import format, which also Bitcoin Core and
Sparrow accept). After import, fund the address; each spend path opens only when
its lock matures, and the hashlock tiers additionally require revealing the
secret word's preimage `X`.

\newpage

# 6. Taproot version of the degrading wallet (the pathological example)

`wsh(...)` reveals the whole policy on every spend. **Taproot** gives a
cooperative **key-path** spend (cheap, private, looks like single-sig) and
splits the fallbacks into **script-tree leaves**, so a spend reveals only the
leaf it uses. We keep the same four timelock/hash/multisig tiers as fallbacks
and add a distinct cooperative internal key `Kint` (`[.../84'/0'/4']`). Taproot
multisig uses `multi_a`, not `multi`. **12 distinct keys** in total.

## 6.1 Why depth-1 (the one-tier-per-leaf limit on master)

The tidiest layout is one tier per leaf (4 leaves), but that is a **depth-2**
taptree, and the shipped rust-miniscript pin mis-formats depth->=2 taptrees (the
PR-#953 bug). The toolkit refuses such a descriptor up front rather than emit a
malformed one. The four-leaf (depth-2) descriptor file:

```
$ cat taproot-4leaf.desc
tr([73c5da0a/84'/0'/4']xpub6CatWdiZiodmeXswr13Gd5aNtNqr2UHCBEsCoL3eEFVaM7n8kY5kS4daaP83gWQncmzL3Wzt79mEiLix6XZs6XQmGcQNeQ4HcjfVTn9TuXE/<0;1>/*,{{and_v(v:after(1000000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(3,[73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*,[73c5da0a/84'/0'/1']xpub6CatWdiZiodmYVtWLtEQsAg1H9ooS1bmsJUBwQ83FE1Fyk386FWcyicJgEZv3quZSJKA5dh5Lo2PbubMGxCfZtRthV6ST2qquL9w3HSzcUn/<0;1>/*,[73c5da0a/84'/0'/2']xpub6CatWdiZiodmbNGqcQxxjGN165QxTU4PwNNi9WrijYgYf7VxcmuFxosRw3foczLgRDbjDjJbqZhPCTfkcaWmL9BuSw98ybKKJtcHgWeryy6/<0;1>/*))),and_v(v:after(1893456000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(2,[73c5da0a/84'/0'/3']xpub6CatWdiZiodmdHurRokjbycCrxddTDJgTsyEAaQfKjkWbwUi79LAWG5gHjMCQB7BeJc47MkubXuZdf45JZHK1qcr1GZ5EwREUDVDLVdPkEC/<0;1>/*,[b8688df1/84'/0'/0']xpub6DNfJehqF1LUs9kwaqDu12Ajpz9psYVtbGhTykQo1CYdkkqV2vAyR4DiWXSTTDujWHzVy1AtV6ENGKWgwbLWqa4wXMZR4ZmdpRjQBG5EgTV/<0;1>/*,[b8688df1/84'/0'/1']xpub6DNfJehqF1LUsoh1a4XLG3yuFY1oCRJd6Bkba97xvW6SwvY71Nc6LvkqfDLWuyCivJ4eMDxgFtiTxnazgp8rYVzQSKR3L8EGRs9asBarqpe/<0;1>/*)))},{and_v(v:older(65535),multi_a(2,[b8688df1/84'/0'/2']xpub6DNfJehqF1LUwZ1DrFcQN365CDMPLSsrqpSwaz4eRrtYz9qWdsVH9JqsHpQ6yNGdG4VXGKbLgcxKkXtwTB5B4iCuHcmjomqR8z6NNxNpU51/<0;1>/*,[b8688df1/84'/0'/3']xpub6DNfJehqF1LUxb8gRSstbR9LcAxWgwD4V678z5FZ7BLftWzwQCt3yZb5eW4U8AVJwbKcZ2iegjjvKv2xggJpMBRkk3CE7bz7g4uMV7Qp3TU/<0;1>/*)),and_v(v:older(4255898),multi_a(1,[28645006/84'/0'/0']xpub6DBbzvudcQg2nS4tHSkrm7FGkXL6arWxEYoZ1g1GWbaNdWRobcJmxH8KQdjuzTZJtwDveibGd83eGzdGCR6NjSqpU8p2Xx4wWQK7iGBycAm/<0;1>/*,[28645006/84'/0'/1']xpub6DBbzvudcQg2sPDRWpqfEn5VzPiwrd1zNes4aHmmNUog9Jmc2fc2JSfM2E39YZy2iakmpWRpa3rXhzGNmd4GKiJEZxmTCftQpwBGd9ihVks/<0;1>/*,[28645006/84'/0'/2']xpub6DBbzvudcQg2uk9BrxsuxCWjsYsbfPYkPahQfmTVABfJ4j8TRxUnRd5eGgEXfgPJ63xcuTV9uny7pQBFbu3XKCn9rNxcNGRaDT9BD1gkBGZ/<0;1>/*))}})
```

Asking the toolkit to export it:

```
$ mnemonic export-wallet --descriptor "$(cat taproot-4leaf.desc)" --format descriptor --network mainnet
note: after(1000000) is block height 1000000, not a date and not 1000000 blocks from now. Bitcoin mainnet reaches it about May 2027.
note: after(1893456000) is the Unix time 1893456000: 1 January 2030, 00:00 UTC.
warning: a hash path opens only with a secret of exactly 32 bytes (64 hex characters). mnemonic sees only the hash, so it cannot check that. The hash of anything else, such as the text of a passphrase or the 64 characters themselves, gives a path that nobody can ever spend. For a new wallet, `ms hashlock` makes a secret of the right length, and its hash.
warning: [73c5da0a/84'/0'/4'] is the taproot internal key of this wallet and alone can spend, whatever the threshold. A new wallet that shall always need the threshold takes the key that nobody holds in its place: 50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0.
tr([73c5da0a/84'/0'/4']xpub6CatWdiZiodmeXswr13Gd5aNtNqr2UHCBEsCoL3eEFVaM7n8kY5kS4daaP83gWQncmzL3Wzt79mEiLix6XZs6XQmGcQNeQ4HcjfVTn9TuXE/<0;1>/*,{{and_v(v:after(1000000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(3,[73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*,[73c5da0a/84'/0'/1']xpub6CatWdiZiodmYVtWLtEQsAg1H9ooS1bmsJUBwQ83FE1Fyk386FWcyicJgEZv3quZSJKA5dh5Lo2PbubMGxCfZtRthV6ST2qquL9w3HSzcUn/<0;1>/*,[73c5da0a/84'/0'/2']xpub6CatWdiZiodmbNGqcQxxjGN165QxTU4PwNNi9WrijYgYf7VxcmuFxosRw3foczLgRDbjDjJbqZhPCTfkcaWmL9BuSw98ybKKJtcHgWeryy6/<0;1>/*))),and_v(v:after(1893456000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(2,[73c5da0a/84'/0'/3']xpub6CatWdiZiodmdHurRokjbycCrxddTDJgTsyEAaQfKjkWbwUi79LAWG5gHjMCQB7BeJc47MkubXuZdf45JZHK1qcr1GZ5EwREUDVDLVdPkEC/<0;1>/*,[b8688df1/84'/0'/0']xpub6DNfJehqF1LUs9kwaqDu12Ajpz9psYVtbGhTykQo1CYdkkqV2vAyR4DiWXSTTDujWHzVy1AtV6ENGKWgwbLWqa4wXMZR4ZmdpRjQBG5EgTV/<0;1>/*,[b8688df1/84'/0'/1']xpub6DNfJehqF1LUsoh1a4XLG3yuFY1oCRJd6Bkba97xvW6SwvY71Nc6LvkqfDLWuyCivJ4eMDxgFtiTxnazgp8rYVzQSKR3L8EGRs9asBarqpe/<0;1>/*)))},{and_v(v:older(65535),multi_a(2,[b8688df1/84'/0'/2']xpub6DNfJehqF1LUwZ1DrFcQN365CDMPLSsrqpSwaz4eRrtYz9qWdsVH9JqsHpQ6yNGdG4VXGKbLgcxKkXtwTB5B4iCuHcmjomqR8z6NNxNpU51/<0;1>/*,[b8688df1/84'/0'/3']xpub6DNfJehqF1LUxb8gRSstbR9LcAxWgwD4V678z5FZ7BLftWzwQCt3yZb5eW4U8AVJwbKcZ2iegjjvKv2xggJpMBRkk3CE7bz7g4uMV7Qp3TU/<0;1>/*)),and_v(v:older(4255898),multi_a(1,[28645006/84'/0'/0']xpub6DBbzvudcQg2nS4tHSkrm7FGkXL6arWxEYoZ1g1GWbaNdWRobcJmxH8KQdjuzTZJtwDveibGd83eGzdGCR6NjSqpU8p2Xx4wWQK7iGBycAm/<0;1>/*,[28645006/84'/0'/1']xpub6DBbzvudcQg2sPDRWpqfEn5VzPiwrd1zNes4aHmmNUog9Jmc2fc2JSfM2E39YZy2iakmpWRpa3rXhzGNmd4GKiJEZxmTCftQpwBGd9ihVks/<0;1>/*,[28645006/84'/0'/2']xpub6DBbzvudcQg2uk9BrxsuxCWjsYsbfPYkPahQfmTVABfJ4j8TRxUnRd5eGgEXfgPJ63xcuTV9uny7pQBFbu3XKCn9rNxcNGRaDT9BD1gkBGZ/<0;1>/*))}})#trqmzhua
note: stdout is watch-only — public keys only, cannot spend
```

So we use a **depth-1** tree (2 leaves) and pack two tiers per leaf with `or_i`:
Leaf A = tier 1 or tier 2 (the absolute-timelock + secret-word tiers); Leaf B =
tier 3 or tier 4 (the relative-timelock tiers). (A rust-miniscript release
> 13.1.0 containing #953 reopens deep trees -- tracked in FOLLOWUP
`taproot-coverage-cycle-on-miniscript-gt-13-1-0`.)

## 6.2 Build + validate

The hand-written depth-1 `tr(...)` descriptor file:

```
$ cat taproot.desc
tr([73c5da0a/84'/0'/4']xpub6CatWdiZiodmeXswr13Gd5aNtNqr2UHCBEsCoL3eEFVaM7n8kY5kS4daaP83gWQncmzL3Wzt79mEiLix6XZs6XQmGcQNeQ4HcjfVTn9TuXE/<0;1>/*,{or_i(and_v(v:after(1000000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(3,[73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*,[73c5da0a/84'/0'/1']xpub6CatWdiZiodmYVtWLtEQsAg1H9ooS1bmsJUBwQ83FE1Fyk386FWcyicJgEZv3quZSJKA5dh5Lo2PbubMGxCfZtRthV6ST2qquL9w3HSzcUn/<0;1>/*,[73c5da0a/84'/0'/2']xpub6CatWdiZiodmbNGqcQxxjGN165QxTU4PwNNi9WrijYgYf7VxcmuFxosRw3foczLgRDbjDjJbqZhPCTfkcaWmL9BuSw98ybKKJtcHgWeryy6/<0;1>/*))),and_v(v:after(1893456000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(2,[73c5da0a/84'/0'/3']xpub6CatWdiZiodmdHurRokjbycCrxddTDJgTsyEAaQfKjkWbwUi79LAWG5gHjMCQB7BeJc47MkubXuZdf45JZHK1qcr1GZ5EwREUDVDLVdPkEC/<0;1>/*,[b8688df1/84'/0'/0']xpub6DNfJehqF1LUs9kwaqDu12Ajpz9psYVtbGhTykQo1CYdkkqV2vAyR4DiWXSTTDujWHzVy1AtV6ENGKWgwbLWqa4wXMZR4ZmdpRjQBG5EgTV/<0;1>/*,[b8688df1/84'/0'/1']xpub6DNfJehqF1LUsoh1a4XLG3yuFY1oCRJd6Bkba97xvW6SwvY71Nc6LvkqfDLWuyCivJ4eMDxgFtiTxnazgp8rYVzQSKR3L8EGRs9asBarqpe/<0;1>/*)))),or_i(and_v(v:older(65535),multi_a(2,[b8688df1/84'/0'/2']xpub6DNfJehqF1LUwZ1DrFcQN365CDMPLSsrqpSwaz4eRrtYz9qWdsVH9JqsHpQ6yNGdG4VXGKbLgcxKkXtwTB5B4iCuHcmjomqR8z6NNxNpU51/<0;1>/*,[b8688df1/84'/0'/3']xpub6DNfJehqF1LUxb8gRSstbR9LcAxWgwD4V678z5FZ7BLftWzwQCt3yZb5eW4U8AVJwbKcZ2iegjjvKv2xggJpMBRkk3CE7bz7g4uMV7Qp3TU/<0;1>/*)),and_v(v:older(4255898),multi_a(1,[28645006/84'/0'/0']xpub6DBbzvudcQg2nS4tHSkrm7FGkXL6arWxEYoZ1g1GWbaNdWRobcJmxH8KQdjuzTZJtwDveibGd83eGzdGCR6NjSqpU8p2Xx4wWQK7iGBycAm/<0;1>/*,[28645006/84'/0'/1']xpub6DBbzvudcQg2sPDRWpqfEn5VzPiwrd1zNes4aHmmNUog9Jmc2fc2JSfM2E39YZy2iakmpWRpa3rXhzGNmd4GKiJEZxmTCftQpwBGd9ihVks/<0;1>/*,[28645006/84'/0'/2']xpub6DBbzvudcQg2uk9BrxsuxCWjsYsbfPYkPahQfmTVABfJ4j8TRxUnRd5eGgEXfgPJ63xcuTV9uny7pQBFbu3XKCn9rNxcNGRaDT9BD1gkBGZ/<0;1>/*)))})
```

Validate and canonicalise it. The full canonical descriptor, every xpub in full:

```
$ mnemonic export-wallet --descriptor "$(cat taproot.desc)" --format descriptor --network mainnet
note: after(1000000) is block height 1000000, not a date and not 1000000 blocks from now. Bitcoin mainnet reaches it about May 2027.
note: after(1893456000) is the Unix time 1893456000: 1 January 2030, 00:00 UTC.
warning: a hash path opens only with a secret of exactly 32 bytes (64 hex characters). mnemonic sees only the hash, so it cannot check that. The hash of anything else, such as the text of a passphrase or the 64 characters themselves, gives a path that nobody can ever spend. For a new wallet, `ms hashlock` makes a secret of the right length, and its hash.
warning: [73c5da0a/84'/0'/4'] is the taproot internal key of this wallet and alone can spend, whatever the threshold. A new wallet that shall always need the threshold takes the key that nobody holds in its place: 50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0.
tr([73c5da0a/84'/0'/4']xpub6CatWdiZiodmeXswr13Gd5aNtNqr2UHCBEsCoL3eEFVaM7n8kY5kS4daaP83gWQncmzL3Wzt79mEiLix6XZs6XQmGcQNeQ4HcjfVTn9TuXE/<0;1>/*,{or_i(and_v(v:after(1000000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(3,[73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*,[73c5da0a/84'/0'/1']xpub6CatWdiZiodmYVtWLtEQsAg1H9ooS1bmsJUBwQ83FE1Fyk386FWcyicJgEZv3quZSJKA5dh5Lo2PbubMGxCfZtRthV6ST2qquL9w3HSzcUn/<0;1>/*,[73c5da0a/84'/0'/2']xpub6CatWdiZiodmbNGqcQxxjGN165QxTU4PwNNi9WrijYgYf7VxcmuFxosRw3foczLgRDbjDjJbqZhPCTfkcaWmL9BuSw98ybKKJtcHgWeryy6/<0;1>/*))),and_v(v:after(1893456000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(2,[73c5da0a/84'/0'/3']xpub6CatWdiZiodmdHurRokjbycCrxddTDJgTsyEAaQfKjkWbwUi79LAWG5gHjMCQB7BeJc47MkubXuZdf45JZHK1qcr1GZ5EwREUDVDLVdPkEC/<0;1>/*,[b8688df1/84'/0'/0']xpub6DNfJehqF1LUs9kwaqDu12Ajpz9psYVtbGhTykQo1CYdkkqV2vAyR4DiWXSTTDujWHzVy1AtV6ENGKWgwbLWqa4wXMZR4ZmdpRjQBG5EgTV/<0;1>/*,[b8688df1/84'/0'/1']xpub6DNfJehqF1LUsoh1a4XLG3yuFY1oCRJd6Bkba97xvW6SwvY71Nc6LvkqfDLWuyCivJ4eMDxgFtiTxnazgp8rYVzQSKR3L8EGRs9asBarqpe/<0;1>/*)))),or_i(and_v(v:older(65535),multi_a(2,[b8688df1/84'/0'/2']xpub6DNfJehqF1LUwZ1DrFcQN365CDMPLSsrqpSwaz4eRrtYz9qWdsVH9JqsHpQ6yNGdG4VXGKbLgcxKkXtwTB5B4iCuHcmjomqR8z6NNxNpU51/<0;1>/*,[b8688df1/84'/0'/3']xpub6DNfJehqF1LUxb8gRSstbR9LcAxWgwD4V678z5FZ7BLftWzwQCt3yZb5eW4U8AVJwbKcZ2iegjjvKv2xggJpMBRkk3CE7bz7g4uMV7Qp3TU/<0;1>/*)),and_v(v:older(4255898),multi_a(1,[28645006/84'/0'/0']xpub6DBbzvudcQg2nS4tHSkrm7FGkXL6arWxEYoZ1g1GWbaNdWRobcJmxH8KQdjuzTZJtwDveibGd83eGzdGCR6NjSqpU8p2Xx4wWQK7iGBycAm/<0;1>/*,[28645006/84'/0'/1']xpub6DBbzvudcQg2sPDRWpqfEn5VzPiwrd1zNes4aHmmNUog9Jmc2fc2JSfM2E39YZy2iakmpWRpa3rXhzGNmd4GKiJEZxmTCftQpwBGd9ihVks/<0;1>/*,[28645006/84'/0'/2']xpub6DBbzvudcQg2uk9BrxsuxCWjsYsbfPYkPahQfmTVABfJ4j8TRxUnRd5eGgEXfgPJ63xcuTV9uny7pQBFbu3XKCn9rNxcNGRaDT9BD1gkBGZ/<0;1>/*)))})#snerswx7
note: stdout is watch-only — public keys only, cannot spend
```

`Kint` (`[73c5da0a/84'/0'/4']`) is the key-path; the two `or_i(...)` blocks are
the two script leaves; `after(...)` are the absolute (height/time) locks and
`older(...)` the relative (blocks/time) locks -- the same four kinds as section 5.

## 6.3 Engrave + first address

Every key is distinct, so it engraves (watch-only). Take the md1 chunks and
restore to read the first address (this round-trip also proves the **real
internal key** at the trunk reconstructs -- the non-NUMS internal-key feature,
shipped in v0.55.3). The
descriptor file (shown again):

```
$ cat taproot.desc
tr([73c5da0a/84'/0'/4']xpub6CatWdiZiodmeXswr13Gd5aNtNqr2UHCBEsCoL3eEFVaM7n8kY5kS4daaP83gWQncmzL3Wzt79mEiLix6XZs6XQmGcQNeQ4HcjfVTn9TuXE/<0;1>/*,{or_i(and_v(v:after(1000000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(3,[73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*,[73c5da0a/84'/0'/1']xpub6CatWdiZiodmYVtWLtEQsAg1H9ooS1bmsJUBwQ83FE1Fyk386FWcyicJgEZv3quZSJKA5dh5Lo2PbubMGxCfZtRthV6ST2qquL9w3HSzcUn/<0;1>/*,[73c5da0a/84'/0'/2']xpub6CatWdiZiodmbNGqcQxxjGN165QxTU4PwNNi9WrijYgYf7VxcmuFxosRw3foczLgRDbjDjJbqZhPCTfkcaWmL9BuSw98ybKKJtcHgWeryy6/<0;1>/*))),and_v(v:after(1893456000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(2,[73c5da0a/84'/0'/3']xpub6CatWdiZiodmdHurRokjbycCrxddTDJgTsyEAaQfKjkWbwUi79LAWG5gHjMCQB7BeJc47MkubXuZdf45JZHK1qcr1GZ5EwREUDVDLVdPkEC/<0;1>/*,[b8688df1/84'/0'/0']xpub6DNfJehqF1LUs9kwaqDu12Ajpz9psYVtbGhTykQo1CYdkkqV2vAyR4DiWXSTTDujWHzVy1AtV6ENGKWgwbLWqa4wXMZR4ZmdpRjQBG5EgTV/<0;1>/*,[b8688df1/84'/0'/1']xpub6DNfJehqF1LUsoh1a4XLG3yuFY1oCRJd6Bkba97xvW6SwvY71Nc6LvkqfDLWuyCivJ4eMDxgFtiTxnazgp8rYVzQSKR3L8EGRs9asBarqpe/<0;1>/*)))),or_i(and_v(v:older(65535),multi_a(2,[b8688df1/84'/0'/2']xpub6DNfJehqF1LUwZ1DrFcQN365CDMPLSsrqpSwaz4eRrtYz9qWdsVH9JqsHpQ6yNGdG4VXGKbLgcxKkXtwTB5B4iCuHcmjomqR8z6NNxNpU51/<0;1>/*,[b8688df1/84'/0'/3']xpub6DNfJehqF1LUxb8gRSstbR9LcAxWgwD4V678z5FZ7BLftWzwQCt3yZb5eW4U8AVJwbKcZ2iegjjvKv2xggJpMBRkk3CE7bz7g4uMV7Qp3TU/<0;1>/*)),and_v(v:older(4255898),multi_a(1,[28645006/84'/0'/0']xpub6DBbzvudcQg2nS4tHSkrm7FGkXL6arWxEYoZ1g1GWbaNdWRobcJmxH8KQdjuzTZJtwDveibGd83eGzdGCR6NjSqpU8p2Xx4wWQK7iGBycAm/<0;1>/*,[28645006/84'/0'/1']xpub6DBbzvudcQg2sPDRWpqfEn5VzPiwrd1zNes4aHmmNUog9Jmc2fc2JSfM2E39YZy2iakmpWRpa3rXhzGNmd4GKiJEZxmTCftQpwBGd9ihVks/<0;1>/*,[28645006/84'/0'/2']xpub6DBbzvudcQg2uk9BrxsuxCWjsYsbfPYkPahQfmTVABfJ4j8TRxUnRd5eGgEXfgPJ63xcuTV9uny7pQBFbu3XKCn9rNxcNGRaDT9BD1gkBGZ/<0;1>/*)))})
```

```
$ mnemonic bundle --descriptor-file taproot.desc --network mainnet --json | jq -r ".md1[]" > taproot.md1
note: after(1000000) is block height 1000000, not a date and not 1000000 blocks from now. Bitcoin mainnet reaches it about May 2027.
note: after(1893456000) is the Unix time 1893456000: 1 January 2030, 00:00 UTC.
warning: a hash path opens only with a secret of exactly 32 bytes (64 hex characters). mnemonic sees only the hash, so it cannot check that. The hash of anything else, such as the text of a passphrase or the 64 characters themselves, gives a path that nobody can ever spend. For a new wallet, `ms hashlock` makes a secret of the right length, and its hash.
warning: [73c5da0a/84'/0'/4'] is the taproot internal key of this wallet and alone can spend, whatever the threshold. A new wallet that shall always need the threshold takes the key that nobody holds in its place: 50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0.
note: the 12 key cards name wallet 089f1825
note: stdout is watch-only — public keys only, cannot spend
```

```
$ cat taproot.md1
md1pnl3hkgq9t802gfcw75ss802ggem6jz2802gfvaafpqw75s3nh4yy5w75sjem6jzqaafpr8y2jva3dynzgd
md1pnl3hkgyaafp9gqpsyz9v5e4kqq0gfqye4m2zdeeqfw4e8cwvqy08m65x4mvaevc3h25sa24cdqkduvrv5h
md1pnl3hkgg83433dhkpfhxsg45syyy35e4kuxmmzqye4m2zdeeqfw4e8cwvqy08m65x4mvaelyeq8cnfcvmku
md1pnl3hkgdnzxa2jr583433dhkpfhxsg45szy3tx2v6uqqq0lleqy9uye4cqzq7zdzqq56kruqa5w9upaznc2
md1pnl3hkgsasqu79mg9pw0za5z3883w6pgmnchdq53eutks2twrg3hckhp5gmutms6yd7x9c58r0sd3ervx2s
md1pnl3hkg45gmuvjsezsq63gv3gqdv5xg5qxzm3yqzkklrzg24law6vadkpmu66mfzz3a6p9yvpt58guxv4f4
md1pnl3hkg6axw2evkgukdy046kgg44qg8y4ma0tcvs4652m56zcjcvkmqtuj2eeu8uted94ra2psx6vfrw7yh
md1pnl3hkguw5vsqg3krvc555aq4vsmnhy4s6wyay4pvyv5uq7qaull2q22c6f0gv7ywe2fplreqtw9jc0pepx
md1pnl3hkfqqfc85cha4npxa2dk8vwpj7gx74hwqxqdp083jehp5tdrfa0n5zdfktx5x2chnkqz2rq7lkmv8wj
md1pnl3hkfyggw0mnt0jarage0ptr0vxf3c9895ghkha0gk58rcw6qzw4cdxzxd3en9mnxhqdwe4nfxu6fvwgl
md1pnl3hkfg96qet8r2ge4xx85c0w2q26w4vu8rtuuu60kkv6grnjlz9gngvecedvca6ym3xx9tgmsjqheq4h9
md1pnl3hkfv6l2errqlch68l94cdsr0vpczp3r2nl3fl8w9u69d9kyunwhx5kj2kz0z0gzur6uj5pky6ac9lj7
md1pnl3hkfjsa6sf0wj0c3kujht4nvxlmukl3538aepq0kv8dhm4n4hvqz42ycyd837u7vvys6ve09jp357hhf
md1pnl3hkfh6yqz7mkeplsf50pwl7utrxuuvh02w0jpye84uspyzdujgj02d9u9yns4uwac2y69gz34j09z4n5
md1pnl3hkf6m2ctzuevmwdffap2f5zl9lkdtfh372tg8y9k3d35qm006q30450k4vmqvakpywmjkm6390nwqgc
md1pnl3hkfancxehkwuw3pthf7jqgqg9ppqgfzj3ytnj52xy44lf6jq54x4sk40zyu8yrpjjg6ye68qu2ujpte
md1pnl3hk2zgqaqsc58nunw6crphnnjmckksqa94au0j20wudxvlc87gefraxk6quldc62p44d6z6ccgemnks6
md1pnl3hk2xuw8r64ptghq93kx8nhqhte49t6kp4ew6lhrhf7t7ectsmn5r3qu68harn9ppt77neftrfw8dhec
md1pnl3hk22upgxyqsxjv6e0punypv0xgvt6xngzu6rlvn799qgn7f93462la4dxsghmxq9ugnnnrcnwff4nlh
md1pnl3hk2wa8msktlmcqvgkmuj2dwpkhhlhm290qckdgr4nrpzxssz4jyqytut3ee64sfnz6vxnn3m848e7mw
md1pnl3hk2svswx5llxn7g6kp3l9atzf8075tvs4z8tdy9q22gg8vt6w7wmgj73n889zv2eymay866qw3ddmnp
md1pnl3hk25x5gczq5mfh37dyvgl8cpqndp7xmq9vlrva3pv4cy9aqswwlv9j846u2hdp4eed6wzlrjr5kdy0y
md1pnl3hk2m8wkwwt7ke08nrvkdfjhe0758kvr6p94jgl7cd9t5h0g5cer3rd9cla4usncty7whcvyumwd94tn
md1pnl3hk2ayc7vnmlqxvalzst0d3scz6wdqx94tc48s3e8cf96jcryaesk9s49jdlwyhn2helra28tzsgrgdj
md1pnl3hktznax2ywfue5grx4rgemhg0nk5eg0ze8tj0qfnr342k0c250h62ypsarcmrl7tgun7m56uyk4u66c
md1pnl3hkt90pql3xh0ep8p5la9jxx6vydewlalthw3p4ch5zdyqqvkugzddjh7txu
```

```
$ mnemonic restore --network mainnet $(sed "s/^/--md1 /" taproot.md1)
note: after(1000000) is block height 1000000, not a date and not 1000000 blocks from now. Bitcoin mainnet reaches it about May 2027.
note: after(1893456000) is the Unix time 1893456000: 1 January 2030, 00:00 UTC.
note: a hash path opens only with a secret of exactly 32 bytes (64 hex characters). mnemonic sees only the hash, so it cannot check that.
miniscript policy restore (12 cosigners)
note: cosigner @0 is the internal key: it can spend alone by key path (general policy, not k-of-n).
CONFIRM: verify each cosigner fingerprint against your records before importing.
  descriptor: tr([73c5da0a/84'/0'/4']xpub6BemYiVNp19aAkxPb7RiNKfFcv2N53fpgri5KJuuXjnAvKYFdzeMeSs34DBUBBE5LevKb7H7uCu1YU91HJJixLUk3Y5SsirrLZBoYTVyQoP/<0;1>/*,{or_i(and_v(v:after(1000000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(3,[73c5da0a/84'/0'/0']xpub6BemYiVNp19ZzsXfZEitq3w1XJmqRCJcSbxPVjjkZEbmdd445fc9CJ9qiRzFf5MLa3KsF6tb8rWoVUfQW489vNiYJUAYvfiaDBP3Tq1adUC/<0;1>/*,[73c5da0a/84'/0'/1']xpub6BemYiVNp19a4ixx5zcrcQkt1gzKUazQNvK4TNzJYiHrYwoEyi5EC6qmA4dLYWirABF9dDyK8rAAS31QTiwXRhVsUQmWgMeQd9gF7tjL9dt/<0;1>/*,[73c5da0a/84'/0'/2']xpub6BemYiVNp19a7bMHMXMQUWSspcbUW3T2SzDafViz32y9EKG5WETsBC6tQsjE7f9y96XimKaqdcqA2b5ooMFdBxFtDrpDCv7t2i8bm8hR53S/<0;1>/*))),and_v(v:after(1893456000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(2,[73c5da0a/84'/0'/3']xpub6BemYiVNp19a9WzJAv9BMDh5bVp9VnhJyVp6gZGvdE37B9EpzbtmieK8mZQctqvUNBY3ex39Pb3LTnU8VL2AsegpnCE9UGDoC31XR3WAZWn/<0;1>/*,[b8688df1/84'/0'/0']xpub6BemYiVNp19a2Q7Yh4tnz2XbBSE35qiWtfWyoeiSrU3mRgMJASFzwWD6fi3MJXtmV7xqxGfEjCEzwQh76naRg9tj5j29BzPMi9enXJFp5Hh/<0;1>/*,[b8688df1/84'/0'/1']xpub6BemYiVNp19a343cgJCEF4Lkbz61QiXFPaa7Q3Rcmmbacr3v8th7sNkDpPwQmHBku82zLVT2Vzj6dsmQr1NmP5pBzgsmTYqzKb4yD6T84ZT/<0;1>/*)))),or_i(and_v(v:older(65535),multi_a(2,[b8688df1/84'/0'/2']xpub6BemYiVNp19a6oMpxVHJM3SvYfRbYk6V9DGTQtNJH8Pgf5MKmPaJfkqFSzzzpgFfEtTsFb5gvixxRd5McNK5uJ2gqzETwCT92i1kisSt5xi/<0;1>/*,[b8688df1/84'/0'/3']xpub6BemYiVNp19a7qVHXgYnaRWBxd2iuERgnUveoyZCxSqoZSWkXiy5W1aTogfMyUULvRHxYJCzvqkZ11DNqsYjBmFYJQexF2bqZnpjqBDvs3W/<0;1>/*)),and_v(v:older(4255898),multi_a(1,[28645006/84'/0'/0']xpub6BemYiVNp19ZzDMyfc6TFHCG9DFcjBi9ft6Xq4LpA4aqbZPXLkCe9SNyY2cGHFenn8aXMkcbQdivJ8Y6YGLvr9H42vRCA7ua5veGXuAqXM8/<0;1>/*,[28645006/84'/0'/1']xpub6BemYiVNp19a5AWWtzBFix2VP5eTzxDBozA3Pg7K1wp97MjKmoVtVbv19cuVqN4Wbn7NXYT9MZXoj8BD7UJpSQjU8kNcpqj3QTWRSrBAVBj/<0;1>/*,[28645006/84'/0'/2']xpub6BemYiVNp19a7XSHF8DWSNTjGEo7oijwpuzPV9o2oefm2n6BB6NecnLJQ56sxUUmyFKDcVWUhJePqY65wkJ5RuDPRAZmzSGCnyUL2gQgfkg/<0;1>/*)))})#9nr7mke2
  first recv: bc1p9stcwz5597fmkxae9343k8edzkcvdczf9qp65r6p447pg0et82yqst3d2c
  cosigner @0: 73c5da0a [84'/0'/4']  from md1 (not independently verified)
  cosigner @1: 73c5da0a [84'/0'/0']  from md1 (not independently verified)
  cosigner @2: 73c5da0a [84'/0'/1']  from md1 (not independently verified)
  cosigner @3: 73c5da0a [84'/0'/2']  from md1 (not independently verified)
  cosigner @4: 73c5da0a [84'/0'/3']  from md1 (not independently verified)
  cosigner @5: b8688df1 [84'/0'/0']  from md1 (not independently verified)
  cosigner @6: b8688df1 [84'/0'/1']  from md1 (not independently verified)
  cosigner @7: b8688df1 [84'/0'/2']  from md1 (not independently verified)
  cosigner @8: b8688df1 [84'/0'/3']  from md1 (not independently verified)
  cosigner @9: 28645006 [84'/0'/0']  from md1 (not independently verified)
  cosigner @10: 28645006 [84'/0'/1']  from md1 (not independently verified)
  cosigner @11: 28645006 [84'/0'/2']  from md1 (not independently verified)
UNVERIFIED: no --from/--cosigner cross-check supplied; verify each cosigner fingerprint above against your records before importing
note: stdout is watch-only — public keys only, cannot spend
```

(Restore re-serialises each key as a depth-0 `xpub661My...` -- a different
descriptor string, identical addresses; that is how the md1 card stores keys.)

## 6.4 Export for wallets (Nunchuk / Core / Sparrow)

`descriptor` and `bitcoin-core` both work for taproot. The descriptor file
(shown again):

```
$ cat taproot.desc
tr([73c5da0a/84'/0'/4']xpub6CatWdiZiodmeXswr13Gd5aNtNqr2UHCBEsCoL3eEFVaM7n8kY5kS4daaP83gWQncmzL3Wzt79mEiLix6XZs6XQmGcQNeQ4HcjfVTn9TuXE/<0;1>/*,{or_i(and_v(v:after(1000000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(3,[73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*,[73c5da0a/84'/0'/1']xpub6CatWdiZiodmYVtWLtEQsAg1H9ooS1bmsJUBwQ83FE1Fyk386FWcyicJgEZv3quZSJKA5dh5Lo2PbubMGxCfZtRthV6ST2qquL9w3HSzcUn/<0;1>/*,[73c5da0a/84'/0'/2']xpub6CatWdiZiodmbNGqcQxxjGN165QxTU4PwNNi9WrijYgYf7VxcmuFxosRw3foczLgRDbjDjJbqZhPCTfkcaWmL9BuSw98ybKKJtcHgWeryy6/<0;1>/*))),and_v(v:after(1893456000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(2,[73c5da0a/84'/0'/3']xpub6CatWdiZiodmdHurRokjbycCrxddTDJgTsyEAaQfKjkWbwUi79LAWG5gHjMCQB7BeJc47MkubXuZdf45JZHK1qcr1GZ5EwREUDVDLVdPkEC/<0;1>/*,[b8688df1/84'/0'/0']xpub6DNfJehqF1LUs9kwaqDu12Ajpz9psYVtbGhTykQo1CYdkkqV2vAyR4DiWXSTTDujWHzVy1AtV6ENGKWgwbLWqa4wXMZR4ZmdpRjQBG5EgTV/<0;1>/*,[b8688df1/84'/0'/1']xpub6DNfJehqF1LUsoh1a4XLG3yuFY1oCRJd6Bkba97xvW6SwvY71Nc6LvkqfDLWuyCivJ4eMDxgFtiTxnazgp8rYVzQSKR3L8EGRs9asBarqpe/<0;1>/*)))),or_i(and_v(v:older(65535),multi_a(2,[b8688df1/84'/0'/2']xpub6DNfJehqF1LUwZ1DrFcQN365CDMPLSsrqpSwaz4eRrtYz9qWdsVH9JqsHpQ6yNGdG4VXGKbLgcxKkXtwTB5B4iCuHcmjomqR8z6NNxNpU51/<0;1>/*,[b8688df1/84'/0'/3']xpub6DNfJehqF1LUxb8gRSstbR9LcAxWgwD4V678z5FZ7BLftWzwQCt3yZb5eW4U8AVJwbKcZ2iegjjvKv2xggJpMBRkk3CE7bz7g4uMV7Qp3TU/<0;1>/*)),and_v(v:older(4255898),multi_a(1,[28645006/84'/0'/0']xpub6DBbzvudcQg2nS4tHSkrm7FGkXL6arWxEYoZ1g1GWbaNdWRobcJmxH8KQdjuzTZJtwDveibGd83eGzdGCR6NjSqpU8p2Xx4wWQK7iGBycAm/<0;1>/*,[28645006/84'/0'/1']xpub6DBbzvudcQg2sPDRWpqfEn5VzPiwrd1zNes4aHmmNUog9Jmc2fc2JSfM2E39YZy2iakmpWRpa3rXhzGNmd4GKiJEZxmTCftQpwBGd9ihVks/<0;1>/*,[28645006/84'/0'/2']xpub6DBbzvudcQg2uk9BrxsuxCWjsYsbfPYkPahQfmTVABfJ4j8TRxUnRd5eGgEXfgPJ63xcuTV9uny7pQBFbu3XKCn9rNxcNGRaDT9BD1gkBGZ/<0;1>/*)))})
```

Bitcoin Core `importdescriptors` payload:

```
$ mnemonic export-wallet --descriptor "$(cat taproot.desc)" --format bitcoin-core --network mainnet
note: after(1000000) is block height 1000000, not a date and not 1000000 blocks from now. Bitcoin mainnet reaches it about May 2027.
note: after(1893456000) is the Unix time 1893456000: 1 January 2030, 00:00 UTC.
warning: a hash path opens only with a secret of exactly 32 bytes (64 hex characters). mnemonic sees only the hash, so it cannot check that. The hash of anything else, such as the text of a passphrase or the 64 characters themselves, gives a path that nobody can ever spend. For a new wallet, `ms hashlock` makes a secret of the right length, and its hash.
warning: [73c5da0a/84'/0'/4'] is the taproot internal key of this wallet and alone can spend, whatever the threshold. A new wallet that shall always need the threshold takes the key that nobody holds in its place: 50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0.
[
  {
    "active": true,
    "desc": "tr([73c5da0a/84'/0'/4']xpub6CatWdiZiodmeXswr13Gd5aNtNqr2UHCBEsCoL3eEFVaM7n8kY5kS4daaP83gWQncmzL3Wzt79mEiLix6XZs6XQmGcQNeQ4HcjfVTn9TuXE/0/*,{or_i(and_v(v:after(1000000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(3,[73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/0/*,[73c5da0a/84'/0'/1']xpub6CatWdiZiodmYVtWLtEQsAg1H9ooS1bmsJUBwQ83FE1Fyk386FWcyicJgEZv3quZSJKA5dh5Lo2PbubMGxCfZtRthV6ST2qquL9w3HSzcUn/0/*,[73c5da0a/84'/0'/2']xpub6CatWdiZiodmbNGqcQxxjGN165QxTU4PwNNi9WrijYgYf7VxcmuFxosRw3foczLgRDbjDjJbqZhPCTfkcaWmL9BuSw98ybKKJtcHgWeryy6/0/*))),and_v(v:after(1893456000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(2,[73c5da0a/84'/0'/3']xpub6CatWdiZiodmdHurRokjbycCrxddTDJgTsyEAaQfKjkWbwUi79LAWG5gHjMCQB7BeJc47MkubXuZdf45JZHK1qcr1GZ5EwREUDVDLVdPkEC/0/*,[b8688df1/84'/0'/0']xpub6DNfJehqF1LUs9kwaqDu12Ajpz9psYVtbGhTykQo1CYdkkqV2vAyR4DiWXSTTDujWHzVy1AtV6ENGKWgwbLWqa4wXMZR4ZmdpRjQBG5EgTV/0/*,[b8688df1/84'/0'/1']xpub6DNfJehqF1LUsoh1a4XLG3yuFY1oCRJd6Bkba97xvW6SwvY71Nc6LvkqfDLWuyCivJ4eMDxgFtiTxnazgp8rYVzQSKR3L8EGRs9asBarqpe/0/*)))),or_i(and_v(v:older(65535),multi_a(2,[b8688df1/84'/0'/2']xpub6DNfJehqF1LUwZ1DrFcQN365CDMPLSsrqpSwaz4eRrtYz9qWdsVH9JqsHpQ6yNGdG4VXGKbLgcxKkXtwTB5B4iCuHcmjomqR8z6NNxNpU51/0/*,[b8688df1/84'/0'/3']xpub6DNfJehqF1LUxb8gRSstbR9LcAxWgwD4V678z5FZ7BLftWzwQCt3yZb5eW4U8AVJwbKcZ2iegjjvKv2xggJpMBRkk3CE7bz7g4uMV7Qp3TU/0/*)),and_v(v:older(4255898),multi_a(1,[28645006/84'/0'/0']xpub6DBbzvudcQg2nS4tHSkrm7FGkXL6arWxEYoZ1g1GWbaNdWRobcJmxH8KQdjuzTZJtwDveibGd83eGzdGCR6NjSqpU8p2Xx4wWQK7iGBycAm/0/*,[28645006/84'/0'/1']xpub6DBbzvudcQg2sPDRWpqfEn5VzPiwrd1zNes4aHmmNUog9Jmc2fc2JSfM2E39YZy2iakmpWRpa3rXhzGNmd4GKiJEZxmTCftQpwBGd9ihVks/0/*,[28645006/84'/0'/2']xpub6DBbzvudcQg2uk9BrxsuxCWjsYsbfPYkPahQfmTVABfJ4j8TRxUnRd5eGgEXfgPJ63xcuTV9uny7pQBFbu3XKCn9rNxcNGRaDT9BD1gkBGZ/0/*)))})#q3s6u2uk",
    "internal": false,
    "range": [
      0,
      999
    ],
    "timestamp": 0
  },
  {
    "active": true,
    "desc": "tr([73c5da0a/84'/0'/4']xpub6CatWdiZiodmeXswr13Gd5aNtNqr2UHCBEsCoL3eEFVaM7n8kY5kS4daaP83gWQncmzL3Wzt79mEiLix6XZs6XQmGcQNeQ4HcjfVTn9TuXE/1/*,{or_i(and_v(v:after(1000000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(3,[73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/1/*,[73c5da0a/84'/0'/1']xpub6CatWdiZiodmYVtWLtEQsAg1H9ooS1bmsJUBwQ83FE1Fyk386FWcyicJgEZv3quZSJKA5dh5Lo2PbubMGxCfZtRthV6ST2qquL9w3HSzcUn/1/*,[73c5da0a/84'/0'/2']xpub6CatWdiZiodmbNGqcQxxjGN165QxTU4PwNNi9WrijYgYf7VxcmuFxosRw3foczLgRDbjDjJbqZhPCTfkcaWmL9BuSw98ybKKJtcHgWeryy6/1/*))),and_v(v:after(1893456000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(2,[73c5da0a/84'/0'/3']xpub6CatWdiZiodmdHurRokjbycCrxddTDJgTsyEAaQfKjkWbwUi79LAWG5gHjMCQB7BeJc47MkubXuZdf45JZHK1qcr1GZ5EwREUDVDLVdPkEC/1/*,[b8688df1/84'/0'/0']xpub6DNfJehqF1LUs9kwaqDu12Ajpz9psYVtbGhTykQo1CYdkkqV2vAyR4DiWXSTTDujWHzVy1AtV6ENGKWgwbLWqa4wXMZR4ZmdpRjQBG5EgTV/1/*,[b8688df1/84'/0'/1']xpub6DNfJehqF1LUsoh1a4XLG3yuFY1oCRJd6Bkba97xvW6SwvY71Nc6LvkqfDLWuyCivJ4eMDxgFtiTxnazgp8rYVzQSKR3L8EGRs9asBarqpe/1/*)))),or_i(and_v(v:older(65535),multi_a(2,[b8688df1/84'/0'/2']xpub6DNfJehqF1LUwZ1DrFcQN365CDMPLSsrqpSwaz4eRrtYz9qWdsVH9JqsHpQ6yNGdG4VXGKbLgcxKkXtwTB5B4iCuHcmjomqR8z6NNxNpU51/1/*,[b8688df1/84'/0'/3']xpub6DNfJehqF1LUxb8gRSstbR9LcAxWgwD4V678z5FZ7BLftWzwQCt3yZb5eW4U8AVJwbKcZ2iegjjvKv2xggJpMBRkk3CE7bz7g4uMV7Qp3TU/1/*)),and_v(v:older(4255898),multi_a(1,[28645006/84'/0'/0']xpub6DBbzvudcQg2nS4tHSkrm7FGkXL6arWxEYoZ1g1GWbaNdWRobcJmxH8KQdjuzTZJtwDveibGd83eGzdGCR6NjSqpU8p2Xx4wWQK7iGBycAm/1/*,[28645006/84'/0'/1']xpub6DBbzvudcQg2sPDRWpqfEn5VzPiwrd1zNes4aHmmNUog9Jmc2fc2JSfM2E39YZy2iakmpWRpa3rXhzGNmd4GKiJEZxmTCftQpwBGd9ihVks/1/*,[28645006/84'/0'/2']xpub6DBbzvudcQg2uk9BrxsuxCWjsYsbfPYkPahQfmTVABfJ4j8TRxUnRd5eGgEXfgPJ63xcuTV9uny7pQBFbu3XKCn9rNxcNGRaDT9BD1gkBGZ/1/*)))})#zvdvstsr",
    "internal": true,
    "range": [
      0,
      999
    ],
    "timestamp": 0
  }
]
note: stdout is watch-only — public keys only, cannot spend
```

But **BSMS / BIP-129 is not available for taproot** (BIP-129 predates BIP-386) --
the toolkit says so and points you elsewhere:

```
$ mnemonic export-wallet --descriptor "$(cat taproot.desc)" --format bsms --network mainnet
note: after(1000000) is block height 1000000, not a date and not 1000000 blocks from now. Bitcoin mainnet reaches it about May 2027.
note: after(1893456000) is the Unix time 1893456000: 1 January 2030, 00:00 UTC.
warning: a hash path opens only with a secret of exactly 32 bytes (64 hex characters). mnemonic sees only the hash, so it cannot check that. The hash of anything else, such as the text of a passphrase or the 64 characters themselves, gives a path that nobody can ever spend. For a new wallet, `ms hashlock` makes a secret of the right length, and its hash.
warning: [73c5da0a/84'/0'/4'] is the taproot internal key of this wallet and alone can spend, whatever the threshold. A new wallet that shall always need the threshold takes the key that nobody holds in its place: 50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0.
error: --format bsms does not support taproot (P2trMulti); BIP-129 §1 prerequisites do not yet include BIP-386. Real emit support is tracked at FOLLOWUP `bsms-taproot-emit` and depends on a BIP-129 spec update. Use --format bitcoin-core (Core-importable) or --format descriptor for taproot watch-only setup (a Sparrow file holds single-signature taproot only).
```

## 6.5 Adding a condition: which depth? (a spending-cost comparison)

Suppose you want a fifth spend path: a **new key Knew plus the preimage of a
RIPEMD-160 hashlock** (secret word "please"). Should it be **folded** into an
existing leaf (tree stays depth-1) or given its **own leaf** (forcing depth-2)?
Decide on spending cost, not aesthetics. A taproot script-path witness costs:
(satisfaction) + the **revealed leaf script** + a **control block** of
`33 + 32*depth` bytes. Folding many conditions into one leaf bloats *every*
spend through it (you reveal the unused branches too); a deeper leaf adds one
32-byte hash per level. A witness byte weighs 1 WU = 0.25 vB, so **one extra
depth level = +8 vB**.

The new hashlock (same two-step scheme): preimage `X = sha256("please")`,
descriptor hash `Hp = ripemd160(X)`:

```
$ python3 -c "import hashlib; X=hashlib.sha256(b'please').digest(); print('preimage X =', X.hex()); print('hash Hp    =', hashlib.new('ripemd160', X).hexdigest())"
preimage X = 56ccc4dcfc96534b06fc0c08a301be24f13b491484d5d984953cc0dba9bbb89a
hash Hp    = 06d05e2f02fb90ddf98d8cd95d806ba12b27aff4
```

`mnemonic compare-cost` reports per-condition witness vbytes (key-agnostic --
abstract labels A,B,... are auto-dummy-keyed). **Folded** -- the new tier joins
Leaf B, so spending it reveals all of tiers 3+4+5:

```
$ mnemonic compare-cost --miniscript "or_i(and_v(v:older(65535),multi(2,A,B)),or_i(and_v(v:older(4255898),multi(1,C,D,E)),and_v(v:pk(F),ripemd160(06d05e2f02fb90ddf98d8cd95d806ba12b27aff4))))"
Input: or_i(and_v(v:older(65535),multi(2,A,B)),or_i(and_v(v:older(4255898),multi(1,C,D,E)),and_v(v:pk(F),ripemd160(06d05e2f02fb90ddf98d8cd95d806ba12b27aff4))))
Wrapper comparison: wsh(M)  vs  tr(NUMS, {M})
Feerate: 1.0 sat/vB

Condition             | wsh vB | tr vB |  Δ vB | wsh sats | tr sats | Δ sats
----------------------+--------+-------+-------+----------+---------+-------
A + B + older(blocks) |    144 |   147 |    +3 |      144 |     147 |     +3
C + older(512s)       |    126 |   132 |    +6 |      126 |     132 |     +6
D + older(512s)       |    126 |   132 |    +6 |      126 |     132 |     +6
E + older(512s)       |    126 |   132 |    +6 |      126 |     132 |     +6
F + preimage(h0)      |    133 |   139 |    +6 |      133 |     139 |     +6

note: per-condition vbytes are rounded individually; absolute numbers may differ by ±1 from real-tx accounting, Δ values are correct
note: input contains hash-preimage fragments; preimage-known rows are enumerated assuming the user can supply each preimage (cost only — no preimage knowledge is implied)
```

**Dedicated** -- the new tier is its own leaf, revealing only itself:

```
$ mnemonic compare-cost --miniscript "and_v(v:pk(F),ripemd160(06d05e2f02fb90ddf98d8cd95d806ba12b27aff4))"
Input: and_v(v:pk(F),ripemd160(06d05e2f02fb90ddf98d8cd95d806ba12b27aff4))
Wrapper comparison: wsh(M)  vs  tr(NUMS, {M})
Feerate: 1.0 sat/vB

Condition        | wsh vB | tr vB |  Δ vB | wsh sats | tr sats | Δ sats
-----------------+--------+-------+-------+----------+---------+-------
F + preimage(h0) |     84 |    90 |    +6 |       84 |      90 |     +6

note: per-condition vbytes are rounded individually; absolute numbers may differ by ±1 from real-tx accounting, Δ values are correct
note: input contains hash-preimage fragments; preimage-known rows are enumerated assuming the user can supply each preimage (cost only — no preimage knowledge is implied)
```

`compare-cost` models each input as a single leaf at the tree root (depth-0,
33-byte control block); add the real Merkle depth (+8 vB per level):

| Placement | revealed script | tr vB (depth-0) | real depth | + control block | real tr |
|---|---|---:|---|---:|---:|
| Folded into Leaf B | whole `or_i(t3,t4,t5)` | 139 | 1 (still 2 leaves) | +8 | ~147 vB |
| Dedicated leaf | just t5 | 90 | 2 (now 3 leaves) | +16 | ~106 vB |

**A dedicated leaf is ~41 vB (~28%) cheaper** to spend the new condition: not
revealing tiers 3+4 (~49 vB) beats the +8 vB for the extra depth level. It is
better still in practice because folding also makes *t3 and t4* spends reveal
t5's script, and a 3-leaf tree can place the **most-used** condition in the
shallow slot and bury cold paths deeper.

**Rule of thumb:** in taproot, one-condition-per-leaf almost always wins -- each
sibling script you avoid revealing is worth far more than the 8 vB/level of
depth -- and you order leaves hot-shallow / cold-deep.

**The catch:** cost says depth-2, but master cannot build depth->=2 yet (the
PR-#953 taptree-Display bug, 6.1), so today the only buildable option is the
folded depth-1 leaf at the ~28% premium. That premium is the concrete,
quantified motive for landing the upstream fix.

\newpage

## 6.6 Taproot multisig (NUMS), cross-checked against Bitcoin Core

The taproot wallets above are deliberately complex. The *simplest* taproot
**multisig** is a single `sortedmulti_a` 2-of-3 leaf under the BIP-341 **NUMS**
("nothing-up-my-sleeve") internal key -- an **unspendable** key-path, so the
only way to spend is the sorted multisig script. It round-trips on the
**shipped** binary, and Bitcoin Core derives the **identical** first address.
(The toolkit's own `tests/bitcoind_differential.rs` gate proves exactly this --
`bundle` -> `restore` -> `first_addresses` vs Core `deriveaddresses` -- for the
taproot-multisig corpus against a pinned Bitcoin Core v27.0.) Reuse the three
section-3 cosigners:

```
$ cat taproot-multi.desc
tr(50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0,sortedmulti_a(2,[73c5da0a/87'/0'/0']xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM/<0;1>/*,[b8688df1/87'/0'/0']xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9/<0;1>/*,[28645006/87'/0'/0']xpub6DB7HNqw6CZojxN85NuFTPWZhi2FagSnexPS1rv3nYQhngkmdHgb7iebYvTFmFKKDA3ozf5yezDsCH6cXAw3WZijviSZtZC2hjHn2uazz4z/<0;1>/*))
```

Validate and canonicalise it (the NUMS hex is the BIP-341 unspendable H-point):

```
$ mnemonic export-wallet --descriptor "$(cat taproot-multi.desc)" --format descriptor --network mainnet
tr(50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0,sortedmulti_a(2,[73c5da0a/87'/0'/0']xpub6DBjiYnc4ewKti13Q1L35bqdodw5z3VGJnf516B3icHrEGEUcCuCG5GVQDZtH8Xmsyt3Fs9YDNwLaqjUbbRidwXZ6sxufZcr4VqqzrXvicM/<0;1>/*,[b8688df1/87'/0'/0']xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qpatZjUuPGTyxf5TYU1vA34YFE9FHB4TvfYmokYLVsyEFZFt9/<0;1>/*,[28645006/87'/0'/0']xpub6DB7HNqw6CZojxN85NuFTPWZhi2FagSnexPS1rv3nYQhngkmdHgb7iebYvTFmFKKDA3ozf5yezDsCH6cXAw3WZijviSZtZC2hjHn2uazz4z/<0;1>/*))#8nz0lwja
note: stdout is watch-only — public keys only, cannot spend
```

Engrave the watch-only card set and read the first address back from the md1
chunks alone:

```
$ mnemonic bundle --descriptor-file taproot-multi.desc --network mainnet --json | jq -r ".md1[]" > taproot-multi.md1
note: the 3 key cards name wallet 59caa5d0
note: stdout is watch-only — public keys only, cannot spend
```

```
$ mnemonic restore --network mainnet $(sed "s/^/--md1 /" taproot-multi.md1)
2-of-3 multisig restore
CONFIRM: verify each cosigner fingerprint against your records before importing.
  descriptor: tr(50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0,sortedmulti_a(2,[73c5da0a/87'/0'/0']xpub6BemYiVNp19a1SyyZSfGjq1cGbiBf4zSe4aPtayb3z18XpxVDc9biYKZf6x59n3ygbD2cChbh9yPZLguns3v7Jb5UByfgur7nd4rN9cAXyh/<0;1>/*,[b8688df1/87'/0'/0']xpub6BemYiVNp19ZzNRrxhwXbi7QAtviUfRXBNX4Bq1S1LDgWPsZuXmgMtbjiEFwTeGKnR9CZrdgCVeqDQ8WhFPwPXvWbLBZHTyrg1ZHURg94U4/<0;1>/*,[28645006/87'/0'/0']xpub6BemYiVNp19ZzE9EkGbRXq6ngj5nAsy1eVpJKQMi2ZkRPSGVRjxxkWpCR2M8APkTJ6rM3DniPzdzDJKS8Kxo5iTj8RZAdpAUXAbsvhBmpS9/<0;1>/*))#c6tjr7uh
  first recv: bc1p550zvnachy40z6hh8llka93mkm0c3635samp264ck6rfd0dcdc8s00n8c8
  cosigner @0: 73c5da0a [87'/0'/0']  from md1 (not independently verified)
  cosigner @1: b8688df1 [87'/0'/0']  from md1 (not independently verified)
  cosigner @2: 28645006 [87'/0'/0']  from md1 (not independently verified)
UNVERIFIED: no --from/--cosigner cross-check supplied; verify each cosigner fingerprint above against your records before importing
note: stdout is watch-only — public keys only, cannot spend
```

`restore` reports a `bc1p...` Taproot address. Confirm it against Bitcoin
Core's **independent C++** derivation: `deriveaddresses` on the receive
(`.../0/*`) descriptor (split from the `<0;1>` multipath, which Core rejects):

*(STATIC CAPTURE -- recorded from Bitcoin Core v27.0. `deriveaddresses` is a
deterministic descriptor-to-address function of the fixed descriptor above;
this line is NOT regenerated by `gen.sh` and needs no node in CI.)*

```
$ bitcoin-cli -chain=main deriveaddresses "tr(50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0,sortedmulti_a(2,[73c5da0a/87'/0'/0']xpub661MyMwAqRbcFrooZ2966EcDmVX5MoFXZhuJqXTudvJzwBTBfPQSc5JzX52fvS18oqSdEJXJ4kTGRJ76wPWDUSNJsY5JsgVBQoD6KrbdCLL/0/*,[b8688df1/87'/0'/0']xpub661MyMwAqRbcEnFgxHRLx7i1fnjcBPgc71qy8mVkbGXYukNGMK2XFRbAaCLYEJDUufNoBxTNa68i5MYhqmrEkfhjzgHCUEcvJBhXS5bk4RW/0/*,[28645006/87'/0'/0']xpub661MyMwAqRbcEdy4jr5EtEhQBctfscE6a99DGLr2cW4HnnmBsXDoe3odGzRiw3hcRM5wfKcQmb7s5FjdGrR6SrExXmeopaoY9Lk7tQusDjN/0/*))#mk8vdqmt" "[0,0]"
["bc1p550zvnachy40z6hh8llka93mkm0c3635samp264ck6rfd0dcdc8s00n8c8"]
```

Byte-for-byte the same `bc1p...` that `restore` reported -- the toolkit's own
derivation (which v0.49.1 routes *around* the codec for taproot) agrees with
Bitcoin Core. `tr(NUMS,sortedmulti_a)` is a shape **only** the toolkit can
render -- its pinned rust-miniscript fork has `sortedmulti_a`, the codec's
crates.io build does not -- so this end-to-end check is the only place an
external oracle sees it.

\newpage

# Appendix A -- the public test seeds used

| Slot | BIP-39 test phrase | Fingerprint (BIP-87) |
|---|---|---|
| @0 | `abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about` | `73c5da0a` |
| @1 | `legal winner thank year wave sausage worth useful legal winner thank yellow` | `b8688df1` |
| @2 | `letter advice cage absurd amount doctor acoustic avoid letter advice cage above` | `28645006` |

These are world-known BIP-39 vectors with no funds. Sections 5-6 derive their
keys from these same three seeds at distinct `m/84'/0'/N'` accounts. Generated
with `mnemonic` v0.117.0 on Linux. See the in-repo manual (`docs/manual/`) for
the authoritative per-flag reference.

\newpage

# Appendix B -- depth->=2 taproot reconstruction

This appendix used to be titled EXPERIMENTAL and told you to build a
proof-of-concept binary from a never-merged branch. **It is a supported feature
as of v0.104.0** and everything below is live-captured from the shipped
`mnemonic`, like the rest of this guide.

What changed: a depth->=2 taptree always ENGRAVED faithfully -- only reading it
back was gated, because the pinned rust-miniscript mis-formatted nested
taptrees on Display, printing `{{a,b},c}` as `{{a,b,c}}`, which its own parser
then rejected. Upstream PR #953 fixes it. Waiting for a crates.io release
carrying that fix was never a plan with a date: 13.1.0 was cut from a
maintenance line and is *newer* than the merge, so it does not contain it. The
toolkit pins the merge commit directly.

One caveat survives, and it is about YOUR build rather than this one: recovery
needs a `mnemonic` >= 0.97.0. An older binary still cannot reconstruct a
depth->=2 taptree, and a backup outlives the software that made it.

Recall the depth-2 four-leaf descriptor from section 6.1 (one tier per leaf):

```
$ cat taproot-4leaf.desc
tr([73c5da0a/84'/0'/4']xpub6CatWdiZiodmeXswr13Gd5aNtNqr2UHCBEsCoL3eEFVaM7n8kY5kS4daaP83gWQncmzL3Wzt79mEiLix6XZs6XQmGcQNeQ4HcjfVTn9TuXE/<0;1>/*,{{and_v(v:after(1000000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(3,[73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*,[73c5da0a/84'/0'/1']xpub6CatWdiZiodmYVtWLtEQsAg1H9ooS1bmsJUBwQ83FE1Fyk386FWcyicJgEZv3quZSJKA5dh5Lo2PbubMGxCfZtRthV6ST2qquL9w3HSzcUn/<0;1>/*,[73c5da0a/84'/0'/2']xpub6CatWdiZiodmbNGqcQxxjGN165QxTU4PwNNi9WrijYgYf7VxcmuFxosRw3foczLgRDbjDjJbqZhPCTfkcaWmL9BuSw98ybKKJtcHgWeryy6/<0;1>/*))),and_v(v:after(1893456000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(2,[73c5da0a/84'/0'/3']xpub6CatWdiZiodmdHurRokjbycCrxddTDJgTsyEAaQfKjkWbwUi79LAWG5gHjMCQB7BeJc47MkubXuZdf45JZHK1qcr1GZ5EwREUDVDLVdPkEC/<0;1>/*,[b8688df1/84'/0'/0']xpub6DNfJehqF1LUs9kwaqDu12Ajpz9psYVtbGhTykQo1CYdkkqV2vAyR4DiWXSTTDujWHzVy1AtV6ENGKWgwbLWqa4wXMZR4ZmdpRjQBG5EgTV/<0;1>/*,[b8688df1/84'/0'/1']xpub6DNfJehqF1LUsoh1a4XLG3yuFY1oCRJd6Bkba97xvW6SwvY71Nc6LvkqfDLWuyCivJ4eMDxgFtiTxnazgp8rYVzQSKR3L8EGRs9asBarqpe/<0;1>/*)))},{and_v(v:older(65535),multi_a(2,[b8688df1/84'/0'/2']xpub6DNfJehqF1LUwZ1DrFcQN365CDMPLSsrqpSwaz4eRrtYz9qWdsVH9JqsHpQ6yNGdG4VXGKbLgcxKkXtwTB5B4iCuHcmjomqR8z6NNxNpU51/<0;1>/*,[b8688df1/84'/0'/3']xpub6DNfJehqF1LUxb8gRSstbR9LcAxWgwD4V678z5FZ7BLftWzwQCt3yZb5eW4U8AVJwbKcZ2iegjjvKv2xggJpMBRkk3CE7bz7g4uMV7Qp3TU/<0;1>/*)),and_v(v:older(4255898),multi_a(1,[28645006/84'/0'/0']xpub6DBbzvudcQg2nS4tHSkrm7FGkXL6arWxEYoZ1g1GWbaNdWRobcJmxH8KQdjuzTZJtwDveibGd83eGzdGCR6NjSqpU8p2Xx4wWQK7iGBycAm/<0;1>/*,[28645006/84'/0'/1']xpub6DBbzvudcQg2sPDRWpqfEn5VzPiwrd1zNes4aHmmNUog9Jmc2fc2JSfM2E39YZy2iakmpWRpa3rXhzGNmd4GKiJEZxmTCftQpwBGd9ihVks/<0;1>/*,[28645006/84'/0'/2']xpub6DBbzvudcQg2uk9BrxsuxCWjsYsbfPYkPahQfmTVABfJ4j8TRxUnRd5eGgEXfgPJ63xcuTV9uny7pQBFbu3XKCn9rNxcNGRaDT9BD1gkBGZ/<0;1>/*))}})
```

The engraved card is a faithful backup even on master -- `bundle` accepts it;
only *reading it back* is gated. Make the card and pull its md1 chunks with the
shipped binary:

```
$ mnemonic bundle --descriptor-file taproot-4leaf.desc --network mainnet --json | jq -r ".md1[]" > depth2.md1
note: after(1000000) is block height 1000000, not a date and not 1000000 blocks from now. Bitcoin mainnet reaches it about May 2027.
note: after(1893456000) is the Unix time 1893456000: 1 January 2030, 00:00 UTC.
warning: a hash path opens only with a secret of exactly 32 bytes (64 hex characters). mnemonic sees only the hash, so it cannot check that. The hash of anything else, such as the text of a passphrase or the 64 characters themselves, gives a path that nobody can ever spend. For a new wallet, `ms hashlock` makes a secret of the right length, and its hash.
warning: [73c5da0a/84'/0'/4'] is the taproot internal key of this wallet and alone can spend, whatever the threshold. A new wallet that shall always need the threshold takes the key that nobody holds in its place: 50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0.
note: the 12 key cards name wallet a962732c
note: stdout is watch-only — public keys only, cannot spend
```

```
$ cat depth2.md1
md1p6hrjkgq9t802gfcw75ss802ggem6jz2802gfvaafpqw75s3nh4yy5w75sjem6jzqaafprfr25yt034dccj
md1p6hrjkgyaafp9gqpsyz9z5e4kqq0gfqye4m2zdeeqfw4e8cwvqy08m65x4mvaevc3h25sav93svjmpngc9a
md1p6hrjkgg83433dhkpfhxsg45syyy35e4kuxmmzqye4m2zdeeqfw4e8cwvqy08m65x4mvae3rex0wd4fjpxr
md1p6hrjkgdnzxa2jr583433dhkpfhxsg45szy3tp2v6uqqq0lleqy9uye4cqzq7zdzqq56kr3rl804n8grmks
md1p6hrjkgsasqu79mg9pw0za5z3883w6pgmnchdq53eutks2twrg3hckhp5gmutms6yd7x9c6qrfcm09jju60
md1p6hrjkg45gmuvjsezsq63gv3gqdv5xg5qxzm3yqzkklrzg24law6vadkpmu66mfzz3a6p92tpdu3kqhj0e2
md1p6hrjkg6axw2evkgukdy046kgg44qg8y4ma0tcvs4652m56zcjcvkmqtuj2eeu8uted94rndpkwvj4jsy5g
md1p6hrjkguw5vsqg3krvc555aq4vsmnhy4s6wyay4pvyv5uq7qaull2q22c6f0gv7ywe2fpld7qdxnvy7lr3e
md1p6hrjkfqqfc85cha4npxa2dk8vwpj7gx74hwqxqdp083jehp5tdrfa0n5zdfktx5x2chnkw929ggp22ja7d
md1p6hrjkfyggw0mnt0jarage0ptr0vxf3c9895ghkha0gk58rcw6qzw4cdxzxd3en9mnxhqdq744pszxcj5cq
md1p6hrjkfg96qet8r2ge4xx85c0w2q26w4vu8rtuuu60kkv6grnjlz9gngvecedvca6ym3xxtvgacy7tg7086
md1p6hrjkfv6l2errqlch68l94cdsr0vpczp3r2nl3fl8w9u69d9kyunwhx5kj2kz0z0gzur6j4587jypfm9zp
md1p6hrjkfjsa6sf0wj0c3kujht4nvxlmukl3538aepq0kv8dhm4n4hvqz42ycyd837u7vvys5tefdyld9qd8k
md1p6hrjkfh6yqz7mkeplsf50pwl7utrxuuvh02w0jpye84uspyzdujgj02d9u9yns4uwac2y5zgyervn5u0rt
md1p6hrjkf6m2ctzuevmwdffap2f5zl9lkdtfh372tg8y9k3d35qm006q30450k4vmqvakpyw44kaj8mnzs6c8
md1p6hrjkfancxehkwuw3pthf7jqgqg9ppqgfzj3ytnj52xy44lf6jq54x4sk40zyu8yrpjjg5reu0kzkdvmmx
md1p6hrjk2zgqaqsc58nunw6crphnnjmckksqa94au0j20wudxvlc87gefraxk6quldc62p44razuswk92dvq9
md1p6hrjk2xuw8r64ptghq93kx8nhqhte49t6kp4ew6lhrhf7t7ectsmn5r3qu68harn9ppt7s5e0r4hjkndf8
md1p6hrjk22upgxyqsxjv6e0punypv0xgvt6xngzu6rlvn799qgn7f93462la4dxsghmxq9uga5n9s9s4ctf0g
md1p6hrjk2wa8msktlmcqvgkmuj2dwpkhhlhm290qckdgr4nrpzxssz4jyqytut3ee64sfnz6zpn4edefk8yt3
md1p6hrjk2svswx5llxn7g6kp3l9atzf8075tvs4z8tdy9q22gg8vt6w7wmgj73n889zv2eymnr8ujksdunpr7
md1p6hrjk25x5gczq5mfh37dyvgl8cpqndp7xmq9vlrva3pv4cy9aqswwlv9j846u2hdp4eed5fzetyag8n7lm
md1p6hrjk2m8wkwwt7ke08nrvkdfjhe0758kvr6p94jgl7cd9t5h0g5cer3rd9cla4usncty7qsc2v29jum0mv
md1p6hrjk2ayc7vnmlqxvalzst0d3scz6wdqx94tc48s3e8cf96jcryaesk9s49jdlwyhn2he3yav0auveajad
md1p6hrjktznax2ywfue5grx4rgemhg0nk5eg0ze8tj0qfnr342k0c250h62ypsarcmrl7tguaemjj262yzq28
md1p6hrjkt90pql3xh0ep8p5la9jxx6vydewlalthw3p4ch5zdyqq708lec3utzee6
```

And the shipped `mnemonic` reconstructs it -- depth-2 taptree and all:

```
$ mnemonic restore --network mainnet $(sed "s/^/--md1 /" depth2.md1)
note: after(1000000) is block height 1000000, not a date and not 1000000 blocks from now. Bitcoin mainnet reaches it about May 2027.
note: after(1893456000) is the Unix time 1893456000: 1 January 2030, 00:00 UTC.
note: a hash path opens only with a secret of exactly 32 bytes (64 hex characters). mnemonic sees only the hash, so it cannot check that.
miniscript policy restore (12 cosigners)
note: cosigner @0 is the internal key: it can spend alone by key path (general policy, not k-of-n).
CONFIRM: verify each cosigner fingerprint against your records before importing.
  descriptor: tr([73c5da0a/84'/0'/4']xpub6BemYiVNp19aAkxPb7RiNKfFcv2N53fpgri5KJuuXjnAvKYFdzeMeSs34DBUBBE5LevKb7H7uCu1YU91HJJixLUk3Y5SsirrLZBoYTVyQoP/<0;1>/*,{{and_v(v:after(1000000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(3,[73c5da0a/84'/0'/0']xpub6BemYiVNp19ZzsXfZEitq3w1XJmqRCJcSbxPVjjkZEbmdd445fc9CJ9qiRzFf5MLa3KsF6tb8rWoVUfQW489vNiYJUAYvfiaDBP3Tq1adUC/<0;1>/*,[73c5da0a/84'/0'/1']xpub6BemYiVNp19a4ixx5zcrcQkt1gzKUazQNvK4TNzJYiHrYwoEyi5EC6qmA4dLYWirABF9dDyK8rAAS31QTiwXRhVsUQmWgMeQd9gF7tjL9dt/<0;1>/*,[73c5da0a/84'/0'/2']xpub6BemYiVNp19a7bMHMXMQUWSspcbUW3T2SzDafViz32y9EKG5WETsBC6tQsjE7f9y96XimKaqdcqA2b5ooMFdBxFtDrpDCv7t2i8bm8hR53S/<0;1>/*))),and_v(v:after(1893456000),and_v(v:sha256(a84dce40975727c398023cfbd50d5db3b9662375521d0f1ac62dbd829b9a08ad),multi_a(2,[73c5da0a/84'/0'/3']xpub6BemYiVNp19a9WzJAv9BMDh5bVp9VnhJyVp6gZGvdE37B9EpzbtmieK8mZQctqvUNBY3ex39Pb3LTnU8VL2AsegpnCE9UGDoC31XR3WAZWn/<0;1>/*,[b8688df1/84'/0'/0']xpub6BemYiVNp19a2Q7Yh4tnz2XbBSE35qiWtfWyoeiSrU3mRgMJASFzwWD6fi3MJXtmV7xqxGfEjCEzwQh76naRg9tj5j29BzPMi9enXJFp5Hh/<0;1>/*,[b8688df1/84'/0'/1']xpub6BemYiVNp19a343cgJCEF4Lkbz61QiXFPaa7Q3Rcmmbacr3v8th7sNkDpPwQmHBku82zLVT2Vzj6dsmQr1NmP5pBzgsmTYqzKb4yD6T84ZT/<0;1>/*)))},{and_v(v:older(65535),multi_a(2,[b8688df1/84'/0'/2']xpub6BemYiVNp19a6oMpxVHJM3SvYfRbYk6V9DGTQtNJH8Pgf5MKmPaJfkqFSzzzpgFfEtTsFb5gvixxRd5McNK5uJ2gqzETwCT92i1kisSt5xi/<0;1>/*,[b8688df1/84'/0'/3']xpub6BemYiVNp19a7qVHXgYnaRWBxd2iuERgnUveoyZCxSqoZSWkXiy5W1aTogfMyUULvRHxYJCzvqkZ11DNqsYjBmFYJQexF2bqZnpjqBDvs3W/<0;1>/*)),and_v(v:older(4255898),multi_a(1,[28645006/84'/0'/0']xpub6BemYiVNp19ZzDMyfc6TFHCG9DFcjBi9ft6Xq4LpA4aqbZPXLkCe9SNyY2cGHFenn8aXMkcbQdivJ8Y6YGLvr9H42vRCA7ua5veGXuAqXM8/<0;1>/*,[28645006/84'/0'/1']xpub6BemYiVNp19a5AWWtzBFix2VP5eTzxDBozA3Pg7K1wp97MjKmoVtVbv19cuVqN4Wbn7NXYT9MZXoj8BD7UJpSQjU8kNcpqj3QTWRSrBAVBj/<0;1>/*,[28645006/84'/0'/2']xpub6BemYiVNp19a7XSHF8DWSNTjGEo7oijwpuzPV9o2oefm2n6BB6NecnLJQ56sxUUmyFKDcVWUhJePqY65wkJ5RuDPRAZmzSGCnyUL2gQgfkg/<0;1>/*))}})#3p0ljhgy
  first recv: bc1p6yc7kzttzsafprr6hwsaefuyqxvee4j48zdrqt4kl9ers68mhcestwvn66
  cosigner @0: 73c5da0a [84'/0'/4']  from md1 (not independently verified)
  cosigner @1: 73c5da0a [84'/0'/0']  from md1 (not independently verified)
  cosigner @2: 73c5da0a [84'/0'/1']  from md1 (not independently verified)
  cosigner @3: 73c5da0a [84'/0'/2']  from md1 (not independently verified)
  cosigner @4: 73c5da0a [84'/0'/3']  from md1 (not independently verified)
  cosigner @5: b8688df1 [84'/0'/0']  from md1 (not independently verified)
  cosigner @6: b8688df1 [84'/0'/1']  from md1 (not independently verified)
  cosigner @7: b8688df1 [84'/0'/2']  from md1 (not independently verified)
  cosigner @8: b8688df1 [84'/0'/3']  from md1 (not independently verified)
  cosigner @9: 28645006 [84'/0'/0']  from md1 (not independently verified)
  cosigner @10: 28645006 [84'/0'/1']  from md1 (not independently verified)
  cosigner @11: 28645006 [84'/0'/2']  from md1 (not independently verified)
UNVERIFIED: no --from/--cosigner cross-check supplied; verify each cosigner fingerprint above against your records before importing
note: stdout is watch-only — public keys only, cannot spend
```

The reconstructed descriptor is the genuine depth-2 shape `tr(Kint,{{A,B},{C,D}})`
-- four leaves, one tier each. The capture above is LIVE and CI-gated now; it was
a static paste from an experimental build until v0.97.0, which is why this
appendix once carried a warning that it was not reproducible.
