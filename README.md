# mnemonic-toolkit

> **⚠ DISCLAIMER — UNTESTED ALPHA SOFTWARE.** **This software has not yet been independently tested or audited. Do not use the m-format constellation to back up significant sums of money at this time — doing so is tantamount to asking to be rekt.** Use only with disposable amounts, on testnet, or for evaluation. Codecs, CLIs, BCH math, and cross-card invariants have all been authored and reviewed only by the original developer. Assume bugs until external review happens.

> **Not version 1 yet.** This software has not reached v1 and has not been
> formally released. Every version published so far is an early build, including
> those that GitHub or this page calls a release. Backward compatibility is not
> guaranteed: a later build may change commands, file formats and card formats,
> and may not read what an earlier one made. Nor is it guaranteed that the
> software and its downloads stay available.

Top-level integration crate for the **m-format constellation** of Bitcoin self-custody backup formats: takes a BIP-39 seed phrase (or watch-only xpub, or multi-source set of seeds) and emits a complete steel-engravable bundle of three sibling cards.

| Card | Format | What's on it |
|---|---|---|
| **ms1** | [`ms-codec`](https://github.com/bg002h/mnemonic-secret) | BIP-39 entropy (recovers the seed) |
| **mk1** | [`mk-codec`](https://github.com/bg002h/mnemonic-key) | xpub + origin (master fingerprint + BIP path) |
| **md1** | [`md-codec`](https://github.com/bg002h/descriptor-mnemonic) | wallet policy (template + bound xpub) |

<!-- toolkit-version: 0.116.0 -->
Status: the `mnemonic` CLI (see [CHANGELOG.md](CHANGELOG.md) for the current release; subcommands grouped under [Subcommands](#subcommands)) spans seed/key/descriptor handling across the m-format constellation: 3-card bundle synthesis + round-trip verification; single-sig (BIP-44/49/84/86) + multisig + BIP-388 descriptors + multi-leaf taproot + multi-source full multisig; guided descriptor construction (`build-descriptor`: a validated policy-tree → wsh descriptor engine with 5 named wallet schemes (`--scheme`) and a reviewed `--allow` sanity opt-out); cross-format wallet import/export (Bitcoin Core, BIP-388, BSMS/BIP-129, Coldcard, Sparrow, Specter, Electrum); watch-only restore documents (single-sig from a seed + passphrase, fingerprint-gated; multisig from the shared md1 card alone, incl. taproot NUMS); seed/key conversion (BIP-39 / BIP-32 / WIF / ms1 / mk1 / BIP-38 / Casascius mini-key / Electrum native seed); batch watch-only address listing; backup splitting (Coldcard seed-XOR, SLIP-39, BIP-93 codex32 K-of-N shares via `ms-shares`, SeedQR); BIP-85 child derivation; BIP-352 silent-payment receiver addresses; nostr key wrapping; legacy + BIP-322 message verification; address decoding; and BCH error-correction / inspection. Mainnet / testnet / signet / regtest. Secret-input hygiene throughout (zeroize + `mlock` + argv-leak advisories + `*-stdin` / `@env:` channels).

For the authoritative, always-current CLI reference see the **[end-user manual](docs/manual/)** (single source of truth, lint-gated against the live `--help` surface); for the full release history see **[CHANGELOG.md](CHANGELOG.md)**.

## Install

Install the six CLIs (`mnemonic`, `md`, `ms`, `mk`, `mt` and `me`) and
the `mnemonic-gui` overlay with the in-repo installer:

```sh
sh -c "$(curl -fsSL https://raw.githubusercontent.com/bg002h/mnemonic-toolkit/master/scripts/install.sh)"
```

If you already have the repo cloned, run `scripts/install.sh` directly.
`scripts/install.sh --help` lists per-component flags (`--only`,
`--exclude`, `--no-gui`, `--root`, `--from-source`, `--dry-run`, `--list`).
For each component the script downloads the prebuilt binary from its
**pinned GitHub release** (`--list` prints the pins), checks it against the
`SHA256SUMS` file published with that release, runs it once to confirm it
reports the pinned version, and installs it into `~/.cargo/bin` (`--root DIR`
puts it in `DIR/bin`); no `sudo`, no system files touched, no Rust toolchain
needed. A digest mismatch, or an asset no published checksum covers, is
refused. With `minisign` installed, the `SHA256SUMS` file must first verify
against the constellation's pinned release key
(`RWRUl0DYNI0r72HYC0ou+T/7pHEf0km3a8RWHwqGwZmIEMWtiSd4k0B5`, key id `EF2B8D34D8409754`), which proves who
published it; a bad signature is refused, and so is a missing one for any
release at or after that component's first signed release. Without `minisign`
the installer says once that signatures were not checked; `--require-signature`
makes that an error. Nothing installs from crates.io, whose copies lag these
pins.

`--from-source` (and any platform a release has no binary for, e.g. FreeBSD)
builds the same pinned tags with `cargo install --locked --git … --tag …`,
which needs `cargo` + `git` + a C toolchain. The installer also builds from
source where a Linux binary needs a newer glibc than the host has: the
GUI needs **glibc ≥ 2.18** (x86_64 and aarch64) and x86_64 `md` needs **≥ 2.34**;
`mnemonic`, `ms`, `mk`, `mt` and `me` (and `md` on aarch64) are static. On musl the GUI is always built from
source. The CLIs build on `rustc` ≥ 1.85
(the toolkit MSRV); building the `mnemonic-gui` overlay needs **`rustc` ≥ 1.88**
(its dependencies' MSRV), and on an older toolchain a source install
**auto-skips the GUI with a warning** (the run still exits 0).

To install just this toolkit's `mnemonic` binary (no constellation
siblings), use the installer's `--only` flag (it carries the
current version pin, so it never goes stale):

```sh
sh -c "$(curl -fsSL https://raw.githubusercontent.com/bg002h/mnemonic-toolkit/master/scripts/install.sh)" -- --only mnemonic
```

## Man pages

`mnemonic` and the sibling `md` / `ms` / `mk` CLIs ship man pages generated from their own clap definitions — the same source as `--help` — so they cannot drift from the binary. Three ways to install them:

1. **Automatic (default).** The installer installs them alongside the binaries into `~/.local/share/man/man1` — no sudo, no system files:

   ```sh
   sh -c "$(curl -fsSL https://raw.githubusercontent.com/bg002h/mnemonic-toolkit/master/scripts/install.sh)"
   ```

   Then `man mnemonic` works (and `man mnemonic-<subcommand>` per subcommand; likewise `man md` / `man ms` / `man mk`). Pass `--no-man` to skip, or `--man-dir <dir>` to relocate.

2. **By hand.** If you installed a binary some other way, emit its pages yourself:

   ```sh
   mnemonic gen-man --out ~/.local/share/man/man1
   ```

3. **Download.** Each release attaches a `<cli>-man.tar.gz` asset — extract it into your manpath.

If `man mnemonic` can't find them (older `man-db`, or macOS/BSD `man` that doesn't auto-read `~/.local/share/man`): `man -M ~/.local/share/man mnemonic`.

## Subcommands

The `mnemonic` subcommands, grouped below. Run any with `--help`, or see the
**[CLI reference chapter](docs/manual/src/40-cli-reference/41-mnemonic.md)** for
the authoritative, per-flag documentation.

Which verbs belong to `mnemonic` and which stay with the per-format CLIs (`ms`, `mk`, `md`, `mt`, `mr`): [Which tool owns which verb](docs/manual/src/50-comparing/51-format-decision.md#which-tool-owns-which-verb).

- **Bundle** — `bundle` (synthesize the 3-card ms1+mk1+md1 backup, or watch-only 2-card from xpub), `verify-bundle` (re-derive + parity-check across cards).
- **Convert / derive** — `convert` (seed/key conversions across the typed graph: phrase / entropy / xpub / xprv / wif / fingerprint / path / ms1 / mk1 / bip38 / minikey / electrum-phrase / address), `addresses` (list a wallet's receive/change addresses, batch watch-only), `derive-child` (BIP-85 child entropy/keys).
- **Wallet import / export** — `import-wallet` (third-party blob → m-format bundle: Bitcoin Core, BSMS/BIP-129, Coldcard, Sparrow, Specter, Electrum), `export-wallet` (watch-only artifacts: Bitcoin Core importdescriptors, BIP-388 wallet_policy, BSMS), `restore` (watch-only restore documents — single-sig from a seed + passphrase, fingerprint-gated; multisig from the shared md1 card alone, incl. taproot NUMS), `decode-address` (address → network / script type / witness version / scriptPubKey).
- **Backup splitting** — `seed-xor` (Coldcard BIP-39 XOR split/combine), `slip39` (SLIP-39 K-of-N Shamir), `ms-shares` (BIP-93 codex32 ms1 K-of-N share split/combine), `seedqr` (SeedSigner SeedQR encode/decode).
- **Keys & messages** — `nostr` (wrap an nsec/npub as BTC addresses/descriptors/WIF), `silent-payment` (BIP-352 receiver address), `verify-message` (legacy signmessage + BIP-322), `verify-nonce` (check a signing device's RFC 6979 / BIP 340 nonces with a test seed), `final-word` (BIP-39 checksum-completion words).
- **Decrypt / repair / inspect** — `electrum-decrypt` (Electrum field-encrypted secret), `repair` (BCH error-correct ms1/mk1/md1), `inspect` (describe a card), `compare-cost` (wsh-vs-tr spending-condition cost), `xpub-search` (locate an xpub/descriptor/address/passphrase under a seed).
- **Word Card** — `word-card` (re-encode a PUBLIC `mk1` xpub / `md1` descriptor card as an engravable BIP-39 word list with progressive Reed–Solomon ECC, integrity tag, and optional cross-plate RAID-5/RAID-6 recovery plates; `--decode`/`--decode-plate` recovers the card; the secret `ms1` entropy card is intentionally not word-card-able).
- **Descriptor construction** — `build-descriptor` (versioned JSON policy-tree or named wallet scheme → funds-safety-gated wsh descriptor + BIP-388 + cost preview; `--allow` reviewed sanity opt-out — cost preview unavailable on an overridden emit).
- **Introspection** — `gui-schema` (emit the GUI-overlay flag-surface schema; no user-facing semantics).

The three cards engrave together as a coherent backup. Each card is independently BCH-checksummed by its sibling codec; the toolkit binds them together by the wallet's **tie**, four bytes made from the wallet's first scripts and all its keys: each mk1 card carries it, and it can be worked out from an md1 card that holds the keys. A card made with `--untied` names no wallet.

## Documentation

- **[`docs/manual/`](docs/manual/)** — the end-user manual: the single source of truth for the m-format constellation CLI surface (`mnemonic` / `md` / `ms` / `mk`, plus the `mr` and `mr-sitting` chapters for mnemonic-refugium), lint-gated against the live `--help` output. Each `manual-v*` tag attaches the PDF and HTML to its GitHub release.
- **[`docs/manual-gui/`](docs/manual-gui/)** — the GUI end-user manual (the `mnemonic-gui` egui overlay over the four CLIs), plus a companion worked-journeys tutorial **`gui_example.pdf`** — the GUI counterpart to the CLI `Examples.pdf`, built from [`docs/manual-gui/tutorial/`](docs/manual-gui/tutorial/) and **attached to the `manual-gui-*` GitHub release** (its ~50 whole-window screenshots are not committed).
- [`CHANGELOG.md`](CHANGELOG.md) — full release history.
- [`design/`](design/) — SPECs, implementation plans, per-cycle architect reviews, and [`design/FOLLOWUPS.md`](design/FOLLOWUPS.md) (deferred-work tracker).

## Verifying your download

The release `mnemonic-<version>-x86_64-linux-musl.tar.gz` and `…-aarch64-linux-musl.tar.gz`
binaries are **reproducible** — bit-for-bit rebuildable from source. Each release
attaches `SHA256SUMS.x86_64`, `SHA256SUMS.aarch64`, and `PROVENANCE.<arch>.txt`.

**Integrity** (did my download arrive intact?):

```sh
sha256sum -c SHA256SUMS.x86_64      # or SHA256SUMS.aarch64
```

**Origin** (did the project publish these checksums?): from the first release built by the signing
workflows on, every checksum file is signed with
[minisign](https://jedisct1.github.io/minisign/) by the m-format constellation's
release key (key id `EF2B8D34D8409754`, shared by every constellation repo):

```text
RWRUl0DYNI0r72HYC0ou+T/7pHEf0km3a8RWHwqGwZmIEMWtiSd4k0B5
```

| your download | checksum file | its signature |
|---|---|---|
| Linux x86_64 / aarch64, static musl (`mnemonic-<ver>-<arch>-linux-musl.tar.gz`) | `SHA256SUMS.x86_64` / `SHA256SUMS.aarch64` | `SHA256SUMS.x86_64.minisig` / `SHA256SUMS.aarch64.minisig` |
| macOS amd64 / arm64, Windows amd64 | `SHA256SUMS.portable` | `SHA256SUMS.portable.minisig` |

Verify the signature first, then the checksum it vouches for:

```sh
minisign -Vm SHA256SUMS.x86_64 -P RWRUl0DYNI0r72HYC0ou+T/7pHEf0km3a8RWHwqGwZmIEMWtiSd4k0B5
sha256sum -c SHA256SUMS.x86_64 --ignore-missing
```

**Look at the version too.** `minisign` prints a line
`Trusted comment: mnemonic mnemonic-toolkit-v<ver> <checksum file>`. Check
that `<ver>` is the release you meant to download. Every signed release uses the
same key, so an older one offered in its place passes both commands. If the line
names another version, or none, do not use the files.

(Swap in the checksum file for your platform from the table. On macOS, where
`sha256sum` is usually absent, use `shasum -a 256 -c <file> --ignore-missing`.) A signature
proves who published the checksums; the checksum alone proves only that the
download is intact. Releases from before signing began have no `.minisig`.
The toolkit's `scripts/install.sh` runs these two commands for you when `minisign` is
installed.

**Provenance** (was it really built from this source — no hidden changes?):
independently rebuild and confirm you get the *same* hash. See
[`docs/verify-reproducibility.md`](docs/verify-reproducibility.md) for the exact
steps — in brief: `git checkout` the release commit (from `PROVENANCE.<arch>.txt`),
`docker pull ghcr.io/bg002h/repro-musl-mnemonic-toolkit@sha256:<digest>` (the pinned,
public build image), rebuild offline, and compare to `SHA256SUMS.<arch>`. A match
proves the published binary came from this source.

**Scope:** the static-musl Linux **x86_64** and **aarch64** `mnemonic` binaries.
(gnu, macOS/Windows, and the GUI are not yet reproducible.) Note: a local
`cargo install` / `install.sh --from-source` build is *not* bit-for-bit reproducible — the
guarantee is for the published container-built release tarballs.

## License

Dual-licensed, at your option, under either the [MIT License](LICENSE) or the
[Unlicense](UNLICENSE) public-domain dedication — SPDX `MIT OR Unlicense`. Use
the Unlicense for maximal freedom, or MIT where a public-domain dedication
isn't accepted.
