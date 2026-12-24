# Installing the toolkit

The m-format constellation ships as six CLIs across six repositories,
each with a standalone binary (`mnemonic`, `md`, `ms`, `mk`, `mt`, `me`).
This chapter installs the six binaries.

:::primer
**The first four repos** are `bg002h/mnemonic-toolkit` (CLI:
`mnemonic`), `bg002h/descriptor-mnemonic` (CLI: `md`),
`bg002h/mnemonic-secret` (CLI: `ms`), and `bg002h/mnemonic-key`
(library `mk-codec` plus CLI `mk`, since v0.2). `mt` comes from
`bg002h/mnemonic-transaction` and `me` (with its `me-preview` helper) from
`bg002h/mnemonic-engrave`. Each tags its releases
and attaches prebuilt binaries to them. The versions this manual
documents are the ones pinned in the toolkit's installer,
`scripts/install.sh` (`install.sh --list` prints them).
:::

**Do not install these CLIs from crates.io.** The copies there are
several releases older than this manual (for example `md` 0.13 against
the 0.25.0 the installer pins) and lack flags it describes.

## Path A — the installer (prebuilt binaries)

This is the recommended path. It needs no Rust toolchain.

**If you hold `md1` cards made by earlier releases, read this first.**
`mnemonic` 0.113.0, `md` 0.25.0 and `me` 0.16.0 do not read them. Keep those
cards, and keep the earlier programs until new cards are made and checked. The
installer replaces the programs in place. To keep the earlier ones, put
`--exclude mnemonic,md,me,mnemonic-gui` where the command below has `--no-gui`,
or add `--root DIR` to install into another folder. Earlier releases also stay
on their GitHub release pages. No released SeedHammer II
firmware supports the new `md1` and `mr1` cards yet. It cannot read the `md1`
cards, and it does not refuse the `mr1` cards but counts each chunk of a split
card as a separate card, so do not load new `mr1` cards on it.

```sh
sh -c "$(curl -fsSL https://raw.githubusercontent.com/bg002h/mnemonic-toolkit/master/scripts/install.sh)" -- --no-gui
```

For each CLI the installer downloads the binary for your platform from
its pinned GitHub release and checks it against the `SHA256SUMS` file
published with that release. It refuses a download whose digest does
not match, or that no published checksum covers, and it runs each
binary once before installing it, refusing one that does not report
the pinned version.

If `minisign` is installed, the installer first checks that the
`SHA256SUMS` file carries a valid signature from the constellation's
release key, which is pinned in the installer:

```text
RWRUl0DYNI0r72HYC0ou+T/7pHEf0km3a8RWHwqGwZmIEMWtiSd4k0B5
```

The signature proves who published the checksums, where the checksum
alone proves only that the download is intact. A signature that does
not verify is refused. A missing one is refused for any release at or
after that component's first signed release; older releases were
published unsigned, and install with a note saying so. Without
`minisign`, the installer says once that signatures were not checked
and relies on the checksum. Pass `--require-signature` to refuse
instead: then a missing `minisign`, or a release with no signature, is
an error. (A source build downloads no checksum file, so the flag does
not affect it.) Binaries
land in `~/.cargo/bin/` (`--root DIR` or `$CARGO_INSTALL_ROOT` puts them
in `DIR/bin/` instead; cargo's `install.root` config setting is not read);
the installer warns if that directory is not on your `PATH`.
`--root` covers the binaries only: man pages go to
`${XDG_DATA_HOME:-~/.local/share}/man/man1` unless you pass
`--man-dir DIR`, or `--no-man` to skip them.
`--dry-run` shows every URL first; `--help` lists the options.

If a release has no binary for your platform (FreeBSD, for example),
the installer says so and builds that component from the same pinned
tag with `cargo`, which then needs a Rust toolchain (below).
`--from-source` does that for every component. The same happens on
Linux where a binary needs a newer C library than yours:

| Binary | Needs |
|---|---|
| `mnemonic-gui`, Linux x86_64 and aarch64 | glibc ≥ 2.18 |
| `md`, Linux x86_64 | glibc ≥ 2.34 |
| `mnemonic`, `ms`, `mk`, `mt`, `me` (and `me-preview`), and `md` on aarch64 | any Linux (static) |

So on Ubuntu 20.04 (glibc 2.31) or RHEL 8 (2.28) `md` is built from
source; the GUI binary runs on any glibc from 2.18 (2013) on. On a musl system
(Alpine, Void musl) the GUI is always built from source, because the
static musl build cannot open a window.

### Building the pinned tags from source

With a Rust toolchain you can build the same versions yourself. The
six CLIs build on `rustc` ≥ 1.85 (the toolkit MSRV); the optional
`mnemonic-gui` overlay (Path D) needs `rustc` ≥ 1.88. Install the
toolchain via `rustup` if you do not have it:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Then run the installer with `--from-source` added: it builds each
pinned tag with `cargo install --locked --git <repo> --tag <pin>`.
To see those commands, with their tags, without running them:

```sh
sh -c "$(curl -fsSL https://raw.githubusercontent.com/bg002h/mnemonic-toolkit/master/scripts/install.sh)" -- --no-gui --from-source --dry-run
```

If you run such a command by hand, always pass `--tag`: without it
cargo builds the repository's default branch, which is not a release.

Verify the binaries:

```sh
mnemonic --version
md --version
ms --version
mk --version
mt --version
me --version
```

`me` installs together with `me-preview`, its sidecar, which comes only in
`me`'s release archive; a source build installs `me` alone and says so.

## Path B — clone and build (for contributors)

If you intend to read the code, modify it, or run the test suites:

```sh
git clone https://github.com/bg002h/mnemonic-toolkit.git
git clone https://github.com/bg002h/descriptor-mnemonic.git
git clone https://github.com/bg002h/mnemonic-key.git
git clone https://github.com/bg002h/mnemonic-secret.git

cd mnemonic-toolkit && cargo build --release --bin mnemonic
cd ../descriptor-mnemonic && cargo build --release -p md-cli --features cli-compiler
cd ../mnemonic-secret && cargo build --release --bin ms
cd ../mnemonic-key && cargo build --release --bin mk
```

`--features cli-compiler` gives `md` its `compile` verb and `encode
--from-policy`, as in the installer's build; without it both refuse.
The release binaries land in each repo's `target/release/`. Either
copy them onto your `PATH` (`cp target/release/mnemonic ~/.local/bin/`)
or invoke them directly.

The four repos coordinate via cross-repo `FOLLOWUPS.md` mirrors and
shared release-cycle conventions; clone them as siblings rather than
nested. The `CLAUDE.md` files in each repo are non-binding guidance
for AI-assisted contributions.

## Path C — Docker (CI / reproducible builds)

For CI and reproducible installations, the toolkit ships a build
image at `docs/manual/Dockerfile.build` (used by `make pdf-docker`
for the manual). For the *binaries themselves* there is no
distribution image; use the release binaries (Path A), which for the
toolkit's Linux builds are reproducible from source (see
`docs/verify-reproducibility.md` in the toolkit repository).

## Path D — graphical interface (`mnemonic-gui`)

If you prefer a graphical front-end over the four CLIs,
`bg002h/mnemonic-gui` provides one. It is a cross-platform desktop
application that drives the same four binaries underneath: every
form maps 1:1 onto a CLI subcommand, the assembled command line is
visible before you run it, and the GUI never substitutes its own
implementation for the CLI behaviour. The CLIs remain the
ground truth.

The installer in Path A installs it too: run it without `--no-gui`,
or with `--only mnemonic-gui` to add only the GUI. It downloads the
pinned `mnemonic-gui` release binary for your platform and checks it
the same way. The four CLIs must still be on your `PATH` — the GUI
invokes them as subprocesses. The binaries are currently unsigned on
macOS and Windows; on first launch you will need to right-click → Open
(macOS) or click "More info → Run anyway" past SmartScreen (Windows).

The GUI's source lives at `bg002h/mnemonic-gui`; a dedicated
standalone paper covering the GUI in depth is planned separately.
This manual continues with the CLI surface.

Building the GUI from source requires `rustc` ≥ 1.88 (its
dependencies' MSRV); the six CLIs build on `rustc` ≥ 1.85. When the
installer (`scripts/install.sh`) has to build the GUI from source, it
skips it with a warning on an older toolchain and still installs the
six CLIs — upgrade `rustc` and re-run to add the GUI.

## Verifying your install

A trivial smoke check that all six CLIs respond:

```sh
mnemonic --help | head -5
md --help | head -5
ms --help | head -5
mk --help | head -5
mt --help | head -5
me --help | head -5
```

You should see a short usage banner from each. Now read on to
[Your first bundle](#your-first-bundle) — a single-sig BIP-84
walkthrough that produces three real card strings on your terminal.
