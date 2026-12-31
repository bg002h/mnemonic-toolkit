# `md` — per-tab reference

The `md` tab covers the descriptor-mnemonic CLI (`md-cli`), thirteen
subcommands that operate on `md1` cards (the descriptor card of
the m-format constellation bundle). The `md1` encodes a BIP-388
wallet-policy template plus the bound public-key references that
the bundle's `mk1` cards carry.

The `md` tab's pinned upstream version is
`md-cli v0.29.0` (per `docs/manual-gui/pinned-upstream.toml`).
Pinned-banner format `Pinned: md 0.29.0`. It reads the `md1` cards of
the current format only (see [Older cards](#older-cards)).

## Subcommand index

The subcommands group into six families:

- **Decode + inspect.** Read what an `md1` carries.
  - [`md inspect`](#md-inspect)\index{md inspect} — decode + pretty-print.
  - [`md decode`](#md-decode)\index{md decode} — decode an `md1`
    string into the canonical wallet-policy template.
  - [`md bytecode`](#md-bytecode)\index{md bytecode} — low-level
    payload-bit dump for debugging.
- **Encode + verify.** Round-trip from template to `md1` and
  back.
  - [`md encode`](#md-encode)\index{md encode} — emit an `md1`
    from a BIP-388 template (or compile from a sub-Miniscript-Policy
    expression).
  - [`md verify`](#md-verify)\index{md verify} — assert one or
    more `md1` strings re-encode to a given template.
- **Compile.** Translate higher-level policy to template.
  - [`md compile`](#md-compile)\index{md compile} — translate a
    sub-Miniscript-Policy expression into a BIP-388 template.
- **Derive.** Use an `md1` to produce wallet artifacts.
  - [`md address`](#md-address)\index{md address} — derive Bitcoin
    addresses from an `md1` (or from a template + cosigner xpubs).
  - [`md descriptor`](#md-descriptor) — render the concrete
    descriptor from an `md1`, a template + keys, or a keyless card +
    its `mk1` key cards.
- **Compose + decompose.** Build a policy, or take a wallet apart.
  - [`md compose`](#md-compose) — lower an ordered list of spend
    paths to a BIP-388 template (the Wallet Policy composer's CLI).
  - [`md decompose`](#md-decompose) — split one concrete descriptor
    into its template, key records and fingerprint flags.
  - [`md shape-key`](#md-shape-key) — print a policy's shape key, the
    summary md's coordinator verdicts are keyed by.
- **Maintainer tools.**
  - [`md vectors`](#md-vectors)\index{md vectors} — regenerate
    the test-vector corpus (typically used by md-cli developers,
    not end users).
  - [`md gen-man`](#md-gen-man)\index{md gen-man} — emit `roff`
    man pages for the whole `md` CLI tree into a directory.

## Form shape

All thirteen subcommands follow the same form scaffolding described
in [chapter 31](#first-launch-walkthrough): top-of-form `Pinned:
md 0.28.0` label + subcommand selector ComboBox + per-subcommand
`?` help-icon; per-flag widgets; an action bar with **Copy
command**, **Run** buttons; an always-on `Preview:` line. None of
the md-tab subcommands accept slot input (`allows_slots: false`
for all 13).

The `md` subcommands operate on **public** material throughout.
None of the schema flags is `secret: true`, and the run-confirm modal
does not fire for public input. The one exception is by content: a
private extended key (`xprv`, `tprv`, …) pasted into
[`md shape-key --descriptor`](#md-shape-key-descriptor),
[`md descriptor --key`](#md-descriptor-key) or the
[`md decompose`](#md-decompose) positional is shown as typed, never saved, and
makes the run ask for confirmation, even though md itself will refuse
it.

## Worked-example data convention

Examples in this chapter reuse the canonical `md1` strings derived
from the all-`abandon` BIP-39 vector at the BIP-84 m/84'/0'/0'
path (consistent with the bundle/verify-bundle worked examples
in chapter 42 / 43). The three canonical `md1` strings are:

```text
md1p4rspqsqyq802gggqpsq95peutks2x4zslhn90d555aq4vsmnhy4s6mew0chc9pj5w7
md1p4rspqs9cn5j59s3jnsrcrhnlagpftrf9apnc3m9fy8uqfc85cha4nnwn0lgrgu5ya0
md1p4rspqsgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xcljxz393hhvwmx
```

These are public material — `md1` cards encode wallet-policy
templates and, with all keys filled in, the wallet that the ties of
key cards name; they do not carry secret keys.
