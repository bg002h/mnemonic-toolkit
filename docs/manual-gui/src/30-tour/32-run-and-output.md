# Run and read the output panel

This chapter picks up where chapter 31 left off, with the `mk
inspect` form filled in. We click **Run**, read the output panel,
and then run a second walkthrough that exercises the run-confirm
modal — the GUI's pre-flight pause for any form containing a
secret-class flag. The second walkthrough uses the canonical
all-`abandon` BIP-39 test phrase and is therefore the first
`:::danger` admonition in this manual.

## Click Run on a non-secret form

With the `mk inspect` form from chapter 31 filled in, click the
**Run** button at the right end of the action bar. Because no
flag in the form is `secret: true` and no NodeValueComposite
node value is in the secret-class set, the GUI fires the
subprocess immediately — no modal interposes. The output panel at
the bottom of the window updates in place:

```text
+--------------------------------------------------------------+
| ☑ show command-line  ☑ show stdout  ☑ show stderr            |
| argv: mk inspect mk1pppv6epqpcqjfn5hrpeutks...0gej4l mk1p... |
| exit: 0 — done                                               |
| stdout:                                                      |
|   xpub:                xpub6CatWdiZiodmU...VMrjPC7PW6V       |
|   origin_fingerprint:  73c5da0a                              |
|   xpub_fingerprint:    fd13aac9                              |
|   origin_path:         84'/0'/0'                             |
|     component[0]:      84h (hardened)                        |
|     component[1]:      0h (hardened)                         |
|     component[2]:      0h (hardened)                         |
|   wallet_ties:         24ce9718                              |
|   chunks:              2                                     |
|     chunk[0]:          long (BCH variant)                    |
|     chunk[1]:          regular (BCH variant)                 |
|   chunk_set_id:        0b359 (stamped)                       |
| stderr:                                                      |
|   note: stdout is watch-only — public keys only, cannot     |
|   spend                                                      |
+--------------------------------------------------------------+
```

These are the same fields the CLI surfaces when you run
`mk inspect <MK1-STRING>` from a shell — `mk inspect`'s text-mode
output is documented in detail at the CLI manual's `40-cli-reference/44-mk-cli.md`
chapter. The GUI does not re-format or re-shape the output; it
captures stdout verbatim and displays it in the panel's monospace
scroll region.

The three checkboxes at the top of the panel toggle visibility of
each section: **show command-line** (the assembled argv as it was
spawned), **show stdout** (the binary's standard-output stream),
and **show stderr** (its standard-error stream). All three are
checked by default. The `exit:` line shows the subprocess's exit
code, decoded by the codes that CLI speaks. The GUI asks each binary
once (and again when the binary file changes) whether its root `--help`
ends with the constellation exit-code legend, the paragraph that begins
`Exit status: 0 = done`. It probes the same file it then runs. It
splits the help into paragraphs on blank lines and compares with the
whitespace normalised:

- **The exact legend is the last paragraph (new codes).** The code is decoded with the
  constellation's codes (see the user manual's exit-code appendix):
  `exit: 0 — done`. When a run succeeds but not everything was
  checked, the line is amber and reads `exit: 0 — done, but not
  everything was checked: read the UNVERIFIED line in stderr`. A sum
  from 1 to 63 names each
  bit, for example `exit: 20 = 4 + 16 — verify the result before
  trusting it; a correction was applied: re-engrave the damaged plate`;
  `64 — bad command line, nothing ran`; `101 — internal error (a bug;
  report it)`; `130 — stopped by the operator`; and any other code `—
  ended abnormally (a bug: please report)`. Red marks 1, 2, 8, 32, 64
  and 101; amber marks 4, 130 and 16 alone. 16 alone reads "a
  correction was applied — verified, or verifiable only once the whole
  set is read; re-engrave the damaged plate": a lone corrected chunk of
  a larger set is verified only when the set is reassembled.
- **No paragraph begins `Exit status:` (old codes, a CLI released
  before the change).** The code is read with the old per-command
  meanings: `md descriptor --verify-against` 5 is a red NOT
  spend-equal, `mk verify` and `ms verify` 4 is a red MISMATCH, any
  other 4 (`mnemonic`'s included) is an amber VERIFY-ME, a 5 is a green
  Repair Applied only on `repair` (any CLI) and on `mnemonic inspect`,
  `convert` and `verify-bundle` (its auto-repair), and anything else is
  `exit: N`.
- **Anything else** (an `Exit status:` paragraph that is not the exact
  legend, or not the last paragraph), **or the binary could not be
  asked** (its `--help` failed or hung): the code is shown undecoded,
  as `exit: N (not decoded: …)`.

In every case a process terminated by a signal shows `killed by signal
N`. When stderr is
non-empty (warnings, diagnostic
messages, errors), it renders below stdout in its own scroll
region. If the subprocess could not be spawned at all (binary
missing from `$PATH`, permission denied, etc.), the GUI shows a
red `subprocess error: <message>` line at the top of the panel
instead of an `exit:` line.

## A non-zero-exit example

If you click **Run** on `mk inspect` with no positional arguments
and the `--json` checkbox unchecked, the subprocess exits 64
(usage error: nothing ran). The output panel renders the CLI's own error
message in the `stderr:` region:

```text
exit: 64 — bad command line, nothing ran
stderr:
  error: expected at least one mk1 string (positional, via --in FILE, or via stdin with '-')
```

This is the CLI's own usage diagnostic (no input channel was named, so
nothing was read), surfaced through the GUI without modification. The same diagnostic appears if you
run `mk inspect` from a shell with no arguments.

## A second walkthrough — the run-confirm modal

Now switch back to the **mnemonic** tab and pick **Convert (between
formats)** from the subcommand selector. The `convert` form
appears, with `--from` (a NodeValueComposite flag — pick the
`phrase` node from its dropdown) and `--to` (a Dropdown flag — pick
`ms1`) as the two required flags. The form also waits for a network
(`Choose the network first.`).

:::danger
The next paragraphs walk through entering a BIP-39 phrase into the
GUI. **Use only the canonical test vector**
`abandon abandon abandon abandon abandon abandon abandon abandon
abandon abandon abandon about`. This phrase is **public**: every
wallet derived from it has been swept by chain watchers continuously
since 2017 and is worth zero satoshis on every chain. **Do not type
your real seed phrase into the GUI on this or any other walkthrough**
— see [§14 Defense 2](#secret-handling) for the secret-redaction
semantics (and the residual flag-name exposure) that apply to every
secret-bearing GUI run.
:::

Fill in the form:

```text
--from     [ phrase ▾ ] = abandon abandon ... about
--to       [ ms1 ▾ ]
--network  [ mainnet ▾ ]
```

Click **Run**. Because the `phrase` node is in the secret-class
set, the GUI does NOT fire the subprocess immediately; instead the
**run-confirm modal** appears, centered over the main window:

```text
+-----------------------------------------------------------------+
|              Confirm secret-bearing run                         |
+-----------------------------------------------------------------+
| This invocation sends these secrets privately to mnemonic:      |
| ----                                                            |
| Argv:                                                           |
|   mnemonic                                                      |
|   convert                                                       |
|   --from                                                        |
|   phrase=-                                                     |
|   --to                                                          |
|   ms1                                                           |
|   --network                                                     |
|   mainnet                                                       |
|   --language                                                    |
|   english                                                       |
| ----                                                            |
| Secrets:                                                        |
|   --from phrase= ← stdin via `-` + '\r\n' (typed)               |
| ----                                                            |
| [ Run ]   [ Cancel ]                                            |
+-----------------------------------------------------------------+
```

Two buttons: **Run** confirms and fires the subprocess; **Cancel**
dismisses the modal and leaves the form unchanged. There is no
Escape-key affordance — see [§14 Defense 2](#secret-handling) for
the threat-model rationale.

**The phrase is not in the argv at all.** On Linux the GUI sends it
to the child on its standard input and passes `mnemonic` the reference
`phrase=-` (a run with several secrets gives stdin to one, then a pipe
or `MNEMONIC_GUI_S0`-style environment variables to the rest);
the **Secrets:** line says so, and `(typed)` says the value came from
the field. The same argv and line appear under the form's `Preview:`
before you click **Run**. On macOS and Windows the secret field is
disabled, so this form cannot be used there; the GUI never puts a
secret on a command line. See [Secret channels](#secret-channels) for
the channels, and for what `-` or `@env:VAR` typed into a secret field
does.

Click **Run** in the modal. The subprocess fires; the output panel
updates. The result is an `ms1` card, a private output, so the panel
shows it **masked** (every non-blank character a bullet, a **reveal** box
beside the note *secret output is masked*):

```text
exit: 0 — done
[ ] reveal   secret output is masked
stdout:
  •••• ••••••••••••••••••••••••••••••••••••••••••••••••••
stderr:
  warning: stdout carries private key material (can spend) — encrypt it (e.g. '| age -e ...') or write it owner-only (e.g. 'umask 077; set -o noclobber' first, then '> file.txt')
```

Tick **reveal** to read it, and the `stdout:` area then shows the `ms1`
encoding of the test vector (never saved; the **Clear result** button next to
the *show stderr* box drops the whole result, and puts **reveal** back to off):

```text
stdout:
  ms1: ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
```

That same `ms1` string is the canonical worked-example seed-secret
card used throughout the CLI manual's quickstart. You have just
demonstrated that the GUI's `mnemonic convert --from phrase --to
ms1` produces the same output as the CLI invocation it wraps.

## An existing output file {#an-existing-output-file}

When a form names an output file that already exists, the GUI asks or
stops before anything runs. What happens depends on the command:

- **The command replaces files** (for example `md encode --out`,
  `me seal --out`, `mnemonic repair --out`): the GUI asks *"A file already
  exists at PATH. Replace it?"*, with **Replace** and **Go back**.
- **The command replaces a file only with `--replace`** (`ms encode`,
  `ms decode`, `ms repair`, `ms combine`, and `ms hashlock` from a phrase):
  the same question, and **Replace** adds `--replace` for that one run.
  The command line shown and copied for the run holds the flag; the box
  itself is left as it was. With the box already ticked there is no question.
- **The command never replaces a file** (**Export wallet**, **Restore**,
  `ms split`, `ms hashlock --random`, and the `--json-out` of
  `mnemonic seed-xor-split` and `slip39-split`): the window says *"A file
  already exists at PATH. This command never replaces a file. Choose
  another file name."* and offers only **Go back**.

## The result area

**Run**, the **Copy** buttons and the `Preview:` line stay in the window at
every size. The result takes the height that is left, and you can resize
it. A public result has a **Copy** button, which leaves out the final line
break. A new run, or a change of form or tab, drops the result, its staged
copy and **reveal** together.

## What the output panel does NOT do

- It does not stream output line-by-line as the subprocess writes
  it. The GUI captures stdout and stderr *to completion* and
  renders them after the subprocess exits. Long-running commands
  show no progress indicator beyond the absence of an updated
  `exit:` line.
- It does not preserve previous runs. Each **Run** click overwrites
  the panel with the most recent invocation's output. To keep a
  transcript, copy text out of the panel before re-running, or
  invoke the same argv from a shell where you control the
  scrollback.
- It does **not** echo secrets in the `argv:` line. On Linux the
  line shows the private references the run used
  (`phrase=-`, `phrase=@env:MNEMONIC_GUI_S0`, `--passphrase-stdin`). The flag
  NAMES remain visible (the same residual exposure as the modal).

The next chapter (33) covers the `?` help-icons that deep-link
into this manual.
