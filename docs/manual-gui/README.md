# mnemonic-gui user manual

> **⚠ DISCLAIMER — UNTESTED ALPHA SOFTWARE.** **This software has not yet been independently tested or audited. Do not use the m-format constellation to back up significant sums of money at this time — doing so is tantamount to asking to be rekt.** Use only with disposable amounts, on testnet, or for evaluation. Assume bugs until external review happens.

> **Not version 1 yet.** This software has not reached v1 and has not been
> formally released. Every version published so far is an early build, including
> those that GitHub or this page calls a release. Backward compatibility is not
> guaranteed: a later build may change commands, file formats and card formats,
> and may not read what an earlier one made. Nor is it guaranteed that the
> software and its downloads stay available.

Authored sources, build pipeline, and lint scaffolding for the
**`mnemonic-gui` end-user manual** — a cross-platform egui overlay
over the seven CLIs (`mnemonic`, `md`, `ms`, `mk`, `mr`, `mt`, `me`).

This is the GUI-shaped companion to the CLI manual under
`../manual/`. The two manuals are independent build units: the CLI
manual reflects the clap-derive `--help` output of all seven CLIs;
this manual reflects `mnemonic-gui`'s `SubcommandSchema` arrays in
`mnemonic-gui/src/schema/{mnemonic,md,ms,mk,mr,mt,me}.rs`.

Status: released as `manual-gui-v*` tags (latest `manual-gui-v1.5.0`).

## How the manual relates to the GUI

Every help-icon (`?`) button in `mnemonic-gui` deep-links to a
section in this manual via stable kebab-case anchors. The manual is
shaped like the GUI: each tab → chapter, each subcommand → section,
each dropdown → outline with one link per variant. The two artifacts
ship in lockstep — a `gui-schema-coverage` lint phase fails CI if
the GUI's SubcommandSchema and the manual's anchors diverge.

See `/home/bcg/.claude/plans/eager-giggling-castle.md` for the
manual-gui v1.0 cycle plan (sections, lint gates, two-PR landing).

## Building the manual

The canonical build is dockerized for reproducibility:

```sh
make pdf-docker
```

This produces `build/m-format-gui-manual.pdf`. The Dockerfile pins
pandoc, texlive (xelatex + makeindex + xurl + seqsplit), and the
markdown lint toolchain.

For local iteration without Docker:

```sh
# Arch / CachyOS:
sudo pacman -S pandoc-cli texlive-xetex texlive-binextra
npm install -g markdownlint-cli2 cspell
cargo install lychee

# Then:
make md       # build/m-format-gui-manual.md
make pdf      # build/m-format-gui-manual.pdf
make html     # build/m-format-gui-manual.html (for gh-pages deploy)
make lint     # markdownlint + cspell + lychee + gui-schema-coverage + outline-coverage + glossary-coverage
make filter-smoke   # sanity check on the pandoc filter pipeline
```

## The companion tutorial (`gui_example.pdf`)

Beside this reference manual, a standalone **worked-journeys tutorial**
walks all five `Examples.pdf` wallet journeys — single-sig card set,
2-of-3 multisig, the 4-tier degrading vault, its taproot twin, and
watch-only export — through the GUI, with whole-window screenshots and
real, populated output panels. It builds from [`tutorial/`](tutorial/):

```sh
make gui-example-pdf    # build/gui_example.pdf   (RELEASE-ATTACH ONLY — never committed)
make gui-example-html   # build/gui_example.html
```

The rendered PDF (~50 screenshots) is **not committed** — it is attached
to the `manual-gui-*` GitHub release. Its screenshots and transcripts are
byte-copied from the pinned `mnemonic-gui` tag and gated in `make lint`
by `verify-tutorial-figures` / `verify-tutorial-transcripts` /
`tutorial-xref`.

## Source layout

| Range | Purpose |
|---|---|
| `00-*` | Frontmatter + disclaimer |
| `10-foundations/` | What the GUI is, its relation to the 7 CLIs, the bundle/card/slot concept, secret-handling model |
| `20-install/` | Cross-platform install (Linux/macOS/Windows binaries from GitHub releases), wgpu/egui graphics-stack notes |
| `30-tour/` | First-launch walkthrough |
| `40-mnemonic/` | Reference for the `mnemonic` tab (10 subcommands) |
| `50-md/` | Reference for the `md` tab (8 subcommands) |
| `60-ms/` | Reference for the `ms` tab (5 subcommands) |
| `70-mk/` | Reference for the `mk` tab (5 subcommands) |
| `72-mr/`, `73-mt/`, `74-me/` | Reference for the `mr` (10 subcommands), `mt` (4) and `me` (6) tabs |
| `75-gui-forms/` | The GUI Forms gallery: a screenshot and a structural render for each of the 86 forms |
| `80-troubleshooting/` | Common errors, binary-missing diagnostic, secret-occlusion advisories |
| `90-appendices/` | Glossary, per-flag index, per-dropdown enumeration reference, release history |

## License

MIT License. See [`../../LICENSE`](../../LICENSE).
