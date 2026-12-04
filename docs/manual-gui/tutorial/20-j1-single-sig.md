# Journey 1 — Single-signature card set

The first journey is the simplest: turn one seed phrase into a
native-segwit (BIP-84, `m/84'/0'/0'`) **single-signature** three-card
engraving set. One form, one **Run**, three cards — an `ms1` entropy
card, an `mk1` xpub card, and an `md1` policy card — printed ready to
punch into steel. This is `Examples.pdf` section 2, driven from the
demo-seed baseline the orientation chapter left us on.

> The seed used here — `abandon abandon … about` — is a **public**
> BIP-39 test vector. Any wallet derived from it is swept. Never
> engrave it; never fund it.

## Bundle the single-signature card set {#tut-j1-01-bundle-single-sig}

Start from the demo-seed baseline: the `bundle` form already carries
`--network mainnet` and `--template bip84` (the native-segwit
single-sig template — the alternatives are `bip44`, `bip49`, and
`bip86`). The only change is the seed. In the **Slot rows** block, flip
the single row's subkey drop-down from `xpub` to `phrase` and type the
demo phrase into its value box. The box masks it as `••••` by default;
the filled-form shot below holds the row's **reveal** toggle so you
can read the exact public phrase to type (it re-masks the instant you
release, or click **Run**). Notice the `Preview:` line reads
`… --slot '@0.phrase=-'`, with a line under it,
`` --slot @N.phrase= ← stdin via `-` + '\r\n' (typed) ``: on Linux the GUI
sends the phrase to `mnemonic` on its standard input (the one secret of
this run takes stdin), so the words never appear on the command line or
on screen. The reveal is display-only and changes none of this. The
filled form is below.

Clicking **Run** does not spawn immediately — the form carries a
secret, so the **"Confirm secret-bearing run"** modal appears (second
shot). Its first line reads *"This invocation sends these secrets
privately to mnemonic:"*; it lists the exact argument vector, which
carries only the `-` reference, and under **Secrets:** the same
`` ← stdin via `-` + '\r\n' (typed) `` line. **Copy command** copies a command
with no secret in it: a comment line tells you how to supply the phrase
yourself on stdin before running it. Confirm with the modal's **Run**.

The populated panel (third shot) carries the three engraving cards on
standard output. `bundle` output is private (it holds the `ms1` card), so
the panel shows it **masked**, every character a bullet, with a **reveal**
box beside the note *secret output is masked*; the screenshot is taken
with reveal off, and the text blocks below print what **reveal** would
show. The cards are: `ms1` (the BIP-39 entropy, BCH-checksummed), `mk1`
(the account xpub plus its origin), and `md1` (the wallet policy). Each
card is printed once, as one unbroken line — the default
`--group-size 0` (set `--group-size 5` for five-character blocks, the
**form you punch or engrave**). Standard
error carries the human-readable engraving panel (fingerprint
`73c5da0a`, origin path `m/84'/0'/0'`, template `bip84`) and the
`stdout carries private key material (can spend)` warning — a reminder
that this card set is the *spendable* backup and belongs on steel,
offline. There is no argv warning, because the phrase never went on the
command line. The `argv:` line shows the same `-` reference as
the preview; the fingerprint `73c5da0a` is the proof the real phrase
was used.

![GUI form (screenshot)](../figures/tutorial/tut-j1-01-bundle-single-sig-form.png)

![Run-confirm modal (screenshot)](../figures/tutorial/tut-j1-01-bundle-single-sig-modal.png)

![Output pane after Run (screenshot)](../figures/tutorial/tut-j1-01-bundle-single-sig-run.png)

**Output (stdout):**

```{.text include="tutorial/tut-j1-01-bundle-single-sig.stdout.txt"}
(captured transcript — included at build time)
```

**Standard error (stderr):**

```{.text include="tutorial/tut-j1-01-bundle-single-sig.stderr.txt"}
(captured transcript — included at build time)
```

**Exit code:**

```{.text include="tutorial/tut-j1-01-bundle-single-sig.exit.txt"}
(captured transcript — included at build time)
```
