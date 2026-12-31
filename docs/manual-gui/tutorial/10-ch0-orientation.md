# Orientation

This chapter teaches you how to read the rest of the book: the anatomy
of the application window, the two screenshots you get per step, why
the outputs are reproducible, and how the GUI keeps your seed off the
screen. Read it once; the journeys assume it.

## The whole window

Every screenshot in this book is the **whole application window** — no
operating-system title bar, no window-manager chrome (the harness that
captures these shots renders the app's own frame only, so what you see
below the top heading is exactly what the app draws). The window has
four regions, top to bottom:

- **The tab strip.** First a line for experts: *"For experts. This
  program is a set of forms for the mnemonic command-line tools. To
  make, use or restore a wallet, use Refugium Wallet instead."* Then a
  `mnemonic-gui` heading and one button per constellation CLI:
  `mnemonic`, `md`, `ms`, `mk`, `mr`, `mt`, `me`. The active tab is
  marked with `◀`. Every journey in this book stays on the `mnemonic`
  tab. A CLI missing from your `$PATH` would render greyed out.
- **The subcommand row.** A `Pinned: mnemonic 0.118.0` label, the
  **subcommand** ComboBox (the drop-down that selects `bundle`,
  `convert`, `export-wallet`, `restore`, and so on), and a `?`
  help-icon that deep-links into the reference manual.
- **The form.** One row per flag of the selected subcommand, top to
  bottom: text inputs, drop-downs, checkboxes, numeric `Set` fields,
  composite `--from` selectors, and — for subcommands that accept
  `--slot` — a repeating **Slot rows** block with a `+ Add slot`
  button. Below the form sits the action bar — **Copy command
  (POSIX)**, **Copy command (Windows)**, **Run** — and an always-on
  `Preview:` line showing the exact argument vector the app will run.
- **The output panel.** Three checkboxes — `show command-line`, `show
  stdout`, `show stderr` — and, until you click **Run**, the message
  `(no run yet)`.

The orientation shot at the end of this chapter is the fresh
application on launch, sitting on the `mnemonic` tab with `bundle`
selected. This is the **demo-seed baseline**: the form arrives with
`--language english`, `--account 0` and one empty Xpub slot row, and
with **no** `--network` and **no** `--scheme` chosen — the form does not
guess either, and **Run** stays off until you choose them. It is the
reproducible starting state every capture in this book begins from.
Journey 1 mutates exactly this form.

## Two shots per step

Each shot-bearing step shows the window at two (sometimes three)
moments:

1. **The filled form** — the fields the step fills, before you click
   **Run**. This is what you type.
2. **The confirm modal** — *for secret-bearing steps only.* Any form
   carrying a seed phrase raises a "Confirm secret-bearing run" modal
   before it spawns anything; the shot shows the masked argument list
   you are about to run. To keep the book lean, only one step keeps
   its modal shot (Journey 1's single-sig bundle); every other secret
   step still passes through the same modal, it just is not photographed
   twice.
3. **The populated output panel** — after **Run** completes. The
   command line, exit code, standard output, and standard error, filled
   in by a real run of the pinned CLI.

Below each populated-panel shot the book reproduces the **full**
captured output as three text blocks — standard output, standard error
(when non-empty), and the exit code. Read those blocks for the exact
bytes; read the screenshot for what the panel looks like in the app.

## Why the outputs are reproducible

The book pins a single **tier**: the `Pinned: mnemonic 0.118.0` line you
see in every shot is the command-line release the GUI was built
against. The capture harness refuses to render or run a single step
unless every spawned CLI reports that exact version — a wrong-tier
machine cannot produce honest-looking pages. Every journey command is a
pure function of its fixed, public inputs (no random numbers, no
timestamps, no wall-clock), so the same inputs always yield the same
cards, descriptors, and addresses. That is why the fingerprints and
descriptors in this book match `Examples.pdf` byte for byte where they
describe the same wallet.

## The output panel clips; the transcript does not

The output panel scrolls. Its standard-output area is capped at a fixed
height, so a long result (a full card set, a 12-key descriptor) shows a
**top slice** in the screenshot with a scrollbar — that is correct, not
a defect; it is what the app shows at that window size. The complete,
untruncated output always accompanies the shot as the transcript text
blocks below it. Likewise the form itself scrolls inside the window
when a subcommand has more fields than fit; each form shot is captured
at a scroll offset that keeps the fields the step fills on screen. When
you want the full geometry of a form, the reference manual's GUI-Forms
gallery renders each form in one un-clipped image.

## Your seed never appears

The three demo phrases are public, so this book prints their derived
material freely. Your own seed is different: the GUI is built to keep it
out of every place but the field you type it in. Watch for four
surfaces that never show it, all visible in the
Journey 1 shots:

- **Seed fields show what you type.** A seed typed into a phrase slot or a `--from
  phrase=` composite appears as words in the input box, so you can
  see a typing mistake (there is no reveal button on a seed field; a
  passphrase field still masks what you type, with a hold-to-reveal
  button). The words stay in that box only: see *Demo phrases in this
  book* below.
- **The private preview.** On Linux the GUI never puts a secret on the
  command line. The `Preview:` line shows the argument vector with a
  private reference where the secret goes (for example
  `… --slot '@0.phrase=-'`), and under it one line per
  secret saying how it travels (`` --slot @N.phrase= ← stdin via `-` +
  '\r\n' (typed) ``). Chapter 14 explains how stdin is assigned. A stdin-only
  secret takes priority, then the first input with its own `--…-stdin`
  switch, then the first that takes `-`. Every other secret
  gets a descriptor of its own (`@fd:3`), or a child-only environment variable
  where the program takes no descriptor.
- **The confirm modal.** The "Confirm secret-bearing run" dialog lists
  the same argument vector and the same per-secret lines, and makes you
  click **Run** a second time before anything spawns.
- **The `argv:` echo.** After a run, the output panel's command-line
  line echoes the argument vector the app actually ran — the private
  reference, never the words.

That last surface deserves a word, because it looks like the command
"lost" your seed. It did not. The GUI sent the phrase to the child process
on its standard input and told the tool to read it from there
(`phrase=-`); the run succeeded, the cards came
out, the fingerprint is correct. Because the phrase never went on the
command line, the tool prints no "secret material on argv" warning. (On
macOS and Windows no secret ever goes on the command line either:
every secret field is disabled there, so the steps of this book that
type a seed need Linux; the reference manual's *Secret handling*
chapter has the details.)

A fifth surface is the **output**. Run output the toolkit calls private
(a `bundle` that carries an `ms1` card, for example) is shown **masked**,
every character a bullet, until you tick the **reveal** box under the
exit line; the `Clear result` button beside the three checkboxes drops
the captured output at once. The screenshots of such runs are taken with
reveal off, and the transcript blocks below each shot print the text
that reveal would show. Clicking **Clear result**, running again, and
closing the window each put the reveal box back to off.

## Demo phrases in this book

Every filled-form shot in Journeys 1 and 2 shows the demo seed phrase in
plaintext in its field, because a seed field always shows what you
type. Every
phrase shown is one of the three **public** test vectors — safe
to print, never to fund. With your *own* seed the field shows it the
same way, so check it against your paper backup and take care who can
read the screen; the field never puts the phrase into the preview, the
confirm modal, the `argv:` echo, or the saved session state.

## What the panel's `argv:` line really contains

The `Preview:` line and the post-run `argv:` line show the app's **real
argument vector**, including flags the form fills in for you as
defaults. So a run may echo `--language english` even when you never
touched that field — that is one of the form's materialised defaults,
not something you typed. (`--network` and `--scheme` are not defaults:
you choose them.) The shell
examples in `Examples.pdf` write the shortest command that works and
omit such defaults; the GUI is explicit about them. When a journey's
`argv:` line carries more tokens than the matching `Examples.pdf`
command, that is why — the wallet is the same; the command is spelled
out in full.

## Version skew

This book pins its own tier and does **not** promise byte-parity with
`Examples.pdf`, which is branded against an older `mnemonic` version.
Journey *shape* — which subcommand, which fields, which teaching
moments — is stable; output *bytes* are whatever the pinned tier
produces, and the fingerprints and descriptors match because the same
public seeds drive both books. If you run a **newer** `mnemonic-gui`
than the one this book pins, the window may look or read slightly
differently; trust your installed app's own `Pinned:` line and `?`
help over these fixed pages.

## The orientation step

The single step in this chapter, shown above, runs nothing: it is the
launch window, the `(no run yet)` panel, and the demo-seed baseline the
journeys build on. Turn the page to Journey 1 to fill it in.

## The launch window {#tut-ch0-00-orientation}

The launch window on the `mnemonic` tab, `bundle` selected — the
demo-seed baseline described above, captured before any field is
touched. `--network` and `--scheme` read `(choose)`; the form carries
`--language english` and `--account 0`; the `Preview:` line reads
`mnemonic bundle --language english`, with **Run disabled — Choose the
network first.** under it; the output panel shows `(no run yet)`.
Journey 1 starts here.

![GUI form (screenshot)](../figures/tutorial/tut-ch0-00-orientation-form.png)
