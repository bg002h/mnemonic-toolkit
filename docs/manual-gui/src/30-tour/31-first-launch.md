# First-launch walkthrough

This chapter is a hands-on tour of `mnemonic-gui` from cold start to
your first non-secret-bearing **Run**. It assumes you have installed
the GUI per chapter 21 / 22 / 23 and that the constellation CLIs
(`mnemonic`, `md`, `ms`, `mk`, and optionally `mt`, `me` and `mr`) are
present on `$PATH`; the walkthrough itself uses the first four. The whole
walkthrough is non-secret — you can do it on any machine without
exposing material from a real wallet. Chapter 32 picks up the
secret-bearing flow and the run-confirm modal; chapter 33 covers the
`?` help-icons.

## Launch and the three-panel layout

The window says first, above the tabs, on every form:

> For experts. This program is a set of forms for the mnemonic
> command-line tools. To make, use or restore a wallet, use Refugium
> Wallet instead.

Run `mnemonic-gui` from a terminal (or your desktop launcher). On
first launch the window opens with three panels — a top **tab strip**,
a central **form**, and an **output panel** (each described below). The
default tab is `mnemonic` with the `bundle` subcommand selected; the
central form's generated structural render (from the pinned
`gui-render`, seed fields shown, passphrase fields masked) is:

```{.text include="gui/mnemonic-bundle.gui"}
(structural form render — generated from the pinned renderer at build time)
```

The live window frames this form with the tab strip above it and the
output panel below it, and adds an action bar (**Copy command (POSIX)**,
**Copy command (Windows)**, **Run**) plus an always-on `Preview:` line;
those chrome elements are out of the generated form render and are
described in prose below.

The `Pinned: <cli> <version>` banner the GUI shows above each form
(e.g. `Pinned: mnemonic 0.118.0`) is the CLI release the GUI was
**built against**, written in the same format as that CLI's
`--version` output. The banner does not show the installed version.
The GUI asks a binary for it only before a **Run** that carries a
secret, and refuses an older one; before any other Run, compare it
yourself (`mnemonic --version`). The banner is
distinct from the git-tag form `mnemonic-toolkit-v0.118.0` that lives
in `docs/manual-gui/pinned-upstream.toml` and drives CI install. The
two artifacts pin the same release; only their string formats
differ.

The **top tab strip** has the heading `mnemonic-gui`, a separator,
and one button per CLI (`mnemonic`, `md`, `ms`, `mk`, `mr`, `mt`, `me`). The currently
active tab is marked with `◀` immediately to its right. If a CLI's
binary is missing from `$PATH` the corresponding tab renders greyed
out with a hover tooltip explaining how to install it. A binary that is
found but fails the identity probe (a different program called `mt`, for
example) also greys its tab out, and the tooltip names the path it found.

The **central form** has, top-to-bottom: a `Pinned: <version>` label
showing the pinned upstream tag for the active tab, the subcommand
selector (a ComboBox labelled `subcommand`) with a `?` help-icon
next to it, the form widgets for the selected subcommand (one per
flag), an optional `Slot rows:` section if the subcommand accepts
the `--slot` repeating flag, an action bar with **Copy command
(POSIX)**, **Copy command (Windows)**, and **Run** buttons, and an
always-on `Preview:` line showing the assembled argv as you would
type it at the shell.

The **output panel** has three checkboxes (`show command-line`,
`show stdout`, `show stderr`) and a placeholder `(no run yet)` until
you click **Run** for the first time.

## Default-launch state

The first time you open the GUI, the active tab is `mnemonic` and
the subcommand selector is set to `bundle`. The bundle form opens as
shown in the render above: `--network` and `--scheme` hold no choice.
`--multisig-path-family` is greyed out until `--scheme` names a multisig
scheme, and `--threshold` is greyed out once it names a single-key one.
The live window also starts with `--account` at `0` and one empty
`xpub` slot row (the render does not show those two). The form does not
guess the network or the scheme: **Run** stays off and the form says what it
waits for (first `Choose the network first.`). The bundle subcommand
also needs a secret-class seed — supplied through the slot editor
(e.g. `--slot @0.phrase=`) — to actually run, which is why we do not
click **Run** here; chapter 32 picks that up.

If you used an earlier version, a settings file it saved loses once,
on first load, the values that version preset: `mainnet`, `--scheme
bip44` (and `bip84` on Bundle), Restore's and Import wallet's `--format
bitcoin-core`, the path family `bip48`, the threshold 2, the address type
`p2pkh` of `mk address`, the script type `p2wpkh` of `convert`, the
origin path `bip44` of `ms derive`, `--as descriptor` of `sysw-pack`, and
`tr` and `tap` on the `md` forms. If you had chosen one of these
yourself, choose it once more. Other saved values stay.

## Pick a tab — switch to `mk`

Click the **mk** button in the top tab strip. The tab strip now
shows `mk ◀` and the central form re-renders for the `mk` CLI. The
default `mk` subcommand is `inspect`, which has one flag (`--json`)
and one repeating positional argument (`mk1-strings`). Its generated
form render is:

```{.text include="gui/mk-inspect.gui"}
(structural form render — generated from the pinned renderer at build time)
```

The subcommand selector's *closed* state shows the bare CLI name
(`inspect`). When you click the ▾ to open the dropdown, the
per-option labels switch to the *human-readable* form
(`Inspect (structural commentary)`) — easier to skim when
choosing among 5–10 subcommands. The bare CLI name is what appears
in the `Preview:` line and in the assembled argv. Compare a
similar pair from the open dropdown: the `Encode (xpub → mk1)`
option corresponds to `mk encode`.

## Fill in a positional — paste the canonical mk1

Paste the canonical worked-example `mk1` card, both of its chunks, into
the `mk1-strings` text field (one string per row):

```text
mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l
mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn
```

This mk1 is the key card of one account, derived from the canonical
all-`abandon` BIP-39 test vector at the BIP-84 / m/84'/0'/0'
account-zero path. It is **public** material — `mk1` strings
encode an xpub plus a derivation origin and carry no spending
authority on their own. As you type, the `Preview:` line updates
in real time:

```text
Preview: mk inspect mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn
```

The argv assembly rules are the same ones the CLI manual documents;
the GUI does not introduce new argument ordering or quoting.
Whitespace inside a positional or flag value is preserved verbatim
(POSIX argv semantics — the GUI passes argv tokens directly to
`std::process::Command::args` with no shell interposition).

## What you have so far

You have launched the GUI, navigated tabs, picked a non-default
subcommand, and filled in one positional argument. The form is
ready to **Run** — which is the next chapter. Nothing on screen so
far is secret-bearing, so the **Run** button will fire the
subprocess immediately when you click it (no run-confirm modal).
The only pre-Run sanity-check at this point is the always-on
`Preview:` line; if its argv looks wrong, fix the form before
clicking **Run**.
