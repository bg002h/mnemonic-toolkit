# m-format constellation user manual

> **⚠ DISCLAIMER — UNTESTED ALPHA SOFTWARE.** **This software has not yet been independently tested or audited. Do not use the m-format constellation to back up significant sums of money at this time — doing so is tantamount to asking to be rekt.** Use only with disposable amounts, on testnet, or for evaluation. Assume bugs until external review happens.

> **Not version 1 yet.** This software has not reached v1 and has not been
> formally released. Every version published so far is an early build, including
> those that GitHub or this page calls a release. Backward compatibility is not
> guaranteed: a later build may change commands, file formats and card formats,
> and may not read what an earlier one made. Nor is it guaranteed that the
> software and its downloads stay available.

Authored sources, build pipeline, and lint scaffolding for the
m-format constellation end-user manual. The manual covers the constellation's
CLIs (chapters under `src/40-cli-reference/`): `mnemonic-toolkit` (binary
`mnemonic`), `descriptor-mnemonic` (`md-cli`), `mnemonic-secret` (`ms-cli`),
`mnemonic-key` (`mk-cli`), `mnemonic-transaction` (`mt-cli`),
`mnemonic-engrave` (`me`), and `mr` and `mr-sitting` from mnemonic-refugium.

Status: released as `manual-v*` tags (latest `manual-v0.5.1`).

## Building the manual

The canonical build is dockerized for reproducibility:

```sh
make pdf-docker
```

This produces `build/m-format-manual.pdf`. The Dockerfile pins pandoc,
texlive (xelatex + makeindex), mermaid-cli + mermaid-filter, and the
markdown lint toolchain.

For local iteration without Docker, install the pieces yourself:

```sh
# Arch / CachyOS:
sudo pacman -S pandoc-cli texlive-xetex texlive-binextra
npm install -g @mermaid-js/mermaid-cli mermaid-filter markdownlint-cli2 cspell
cargo install lychee
```

Then:

```sh
make md       # build/m-format-manual.md
make pdf      # build/m-format-manual.pdf
make lint     # markdownlint + cspell + lychee + flag-coverage + glossary-coverage + index check
make filter-smoke   # Phase 0 sanity check on the pandoc filter pipeline
```

## Source layout

See `design/IMPLEMENTATION_PLAN_user_manual_v0_1.md` (in the toolkit
repo root's `design/` directory) for the full source-tree layout, build
pipeline contract, and phase-by-phase execution plan.

The two highest-leverage authoring conventions:

1. **Two-track convention.** Power-user prose lives at the top level
   of each chapter; newcomer-friendly background goes inside fenced
   `:::primer` divs (rendered as boxed sidebars in PDF, blockquotes in
   markdown). Deep newcomer primers are in Part VI appendices.
2. **Index markers.** Insert `\index{TERM}` immediately after a term's
   first definitional use. The markdown render path strips the
   markers; the PDF render path picks them up for a page-numbered
   index. The `tests/lint.sh` `index bidirectional` check enforces
   that every `\index{TERM}` has a matching row in
   `src/60-appendices/69-index-table.md` and vice versa.

## Worked-example seed

All worked examples use the canonical BIP-39 test vector
`abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about`
— which is **public** and **swept**. Every chapter that introduces an
example seed must open with a `:::danger` admonition warning the
reader.

## License

MIT License. See [`../../LICENSE`](../../LICENSE).
