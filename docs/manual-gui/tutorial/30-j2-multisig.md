# Journey 2 — Two-of-three multisignature

A real multisig never lets one machine see more than one seed. This
journey builds a **2-of-3** `wsh(sortedmulti(...))` the safe way: each
cosigner derives only their own **public** fingerprint and account xpub
from their own seed (on their own device), and a coordinator combines
the three public keys into one watch-only wallet. We drive all three
`convert` derivations here for illustration, assemble the descriptor,
canonicalise it, read its first address, and engrave the shared
watch-only card set. A closing pair of steps shows the *convenient,
less-safe* alternative — one machine holding all three seeds — and a
restore from the shared `md1` card alone. This is `Examples.pdf`
sections 3 and 3.4.

> The three demo seeds and their fingerprints (`73c5da0a`,
> `b8688df1`, `28645006`) are **public** test vectors. Never engrave
> them; never fund them.

Two mechanics recur below and are worth naming once. **Unlocking the
descriptor field:** `export-wallet` and `bundle` will not accept a
literal descriptor while a **`--scheme`** is chosen (a scheme and a
hand-written descriptor are mutually exclusive inputs). A fresh form has
no scheme chosen, so the **`--descriptor`** text box is ready for it; on
`export-wallet` you may still pick the drop-down's **`(none)`** entry,
and if you chose a scheme earlier, `(none)` clears it. **Choose the
network:** no form presets one, so every running step starts by choosing
`mainnet` in `--network`. **Materialised defaults:** the panel's `argv:`
line spells out flags the form fills for you (`--language english`, and
so on) even when you did not touch them; the wallet is identical to the
shorter `Examples.pdf` command, just written in full.

## Convert the fingerprint {#tut-j2-02-convert-fingerprint}

On cosigner 0's device, `convert` derives that cosigner's BIP-87
multisig **fingerprint** from their seed alone. Select **Convert
(between formats)**, set the composite **`--from`** selector to
`phrase` and type the demo phrase (the field shows the words; the
filled-form shot below shows the public phrase), choose **`--to`** `fingerprint`, choose
**`--network`** `mainnet`, and set
**`--scheme`** `wsh-sortedmulti` (which implies the `m/87'/0'/0'`
path). The filled form is below; the run panel returns
`fingerprint: 73c5da0a`.

Standard error is empty. On Linux the GUI hands the phrase to the tool
privately, on its standard input
(`--from phrase=-` in the `argv:` line, never the
words), so the tool has no argv warning to print (the reference
manual's *Secret handling* chapter explains the channels). `Examples.pdf` keeps the phrase off the command line its own way
(`< seed0.txt`); the fingerprint is identical either way. The phrase is
never drawn anywhere on screen but its field.

![GUI form (screenshot)](../figures/tutorial/tut-j2-02-convert-fingerprint-form.png)

![Output pane after Run (screenshot)](../figures/tutorial/tut-j2-02-convert-fingerprint-run.png)

**Output (stdout):**

```{.text include="tutorial/tut-j2-02-convert-fingerprint.stdout.txt"}
(captured transcript — included at build time)
```

**Exit code:**

```{.text include="tutorial/tut-j2-02-convert-fingerprint.exit.txt"}
(captured transcript — included at build time)
```

## Convert the xpub {#tut-j2-03-convert-xpub}

Same form, same seed (the **`--from`** phrase field shows the words in the
shot again, as in the previous step), **`--to`** set to `xpub`: this
returns cosigner 0's account **public** key,
`xpub6DBjiYnc4ewKti13Q1L35…VqqzrXvicM`. Standard error carries one
line, `stdout is watch-only — public keys only, cannot spend` — this
xpub is safe to hand to the coordinator. In practice you
run these two `convert` steps on the air-gapped signing device and
carry out only the fingerprint and the xpub.

![GUI form (screenshot)](../figures/tutorial/tut-j2-03-convert-xpub-form.png)

![Output pane after Run (screenshot)](../figures/tutorial/tut-j2-03-convert-xpub-run.png)

**Output (stdout):**

```{.text include="tutorial/tut-j2-03-convert-xpub.stdout.txt"}
(captured transcript — included at build time)
```

**Standard error (stderr):**

```{.text include="tutorial/tut-j2-03-convert-xpub.stderr.txt"}
(captured transcript — included at build time)
```

**Exit code:**

```{.text include="tutorial/tut-j2-03-convert-xpub.exit.txt"}
(captured transcript — included at build time)
```

## Canonicalise the descriptor {#tut-j2-04-canonicalise}

With all three cosigners' fingerprints and xpubs in hand, the
coordinator assembles the 2-of-3 descriptor
`wsh(sortedmulti(2,[73c5da0a/87'/0'/0']xpub…,[b8688df1/87'/0'/0']xpub…,[28645006/87'/0'/0']xpub…))`
and validates it with `export-wallet`. Choose `mainnet` in
**`--network`**, open the **`--scheme`** drop-down and select `(none)`
(a scheme and a literal descriptor cannot both be set), paste the
assembled descriptor into the **`--descriptor`** box and set
**`--format`** to `descriptor`. The filled form is below.

The panel returns the canonical descriptor with its BIP-380 checksum
appended: `…#4wup4at0`. This is the coordinator's authoritative wallet
string; before trusting it, every cosigner should compare the rule and
every whole key in it with the other cosigners. A fingerprint proves no
key: a changed descriptor can hold a stranger's key beside it.

![GUI form (screenshot)](../figures/tutorial/tut-j2-04-canonicalise-form.png)

![Output pane after Run (screenshot)](../figures/tutorial/tut-j2-04-canonicalise-run.png)

**Output (stdout):**

```{.text include="tutorial/tut-j2-04-canonicalise.stdout.txt"}
(captured transcript — included at build time)
```

**Standard error (stderr):**

```{.text include="tutorial/tut-j2-04-canonicalise.stderr.txt"}
(captured transcript — included at build time)
```

**Exit code:**

```{.text include="tutorial/tut-j2-04-canonicalise.exit.txt"}
(captured transcript — included at build time)
```

## Export the BSMS record {#tut-j2-05-bsms}

Re-run `export-wallet` on the same descriptor with **`--format`**
switched to `bsms` (`--scheme` stays on `(none)`, the descriptor
stays pasted). The panel returns a **BSMS 1.0** record (BIP-129): the
canonical descriptor, the `/0/*,/1/*` external/change derivation, and
the wallet's **first receive address**,
`bc1qkssenl2m6t3aynza394sr9m86vt6md2v76kj52jun2xlwrdeaa4q84qtpl`. BSMS
is the interchange format Bitcoin Core, Sparrow, and Nunchuk accept for
importing a multisig; the first address lets every cosigner confirm
they built the same wallet.

![GUI form (screenshot)](../figures/tutorial/tut-j2-05-bsms-form.png)

![Output pane after Run (screenshot)](../figures/tutorial/tut-j2-05-bsms-run.png)

**Output (stdout):**

```{.text include="tutorial/tut-j2-05-bsms.stdout.txt"}
(captured transcript — included at build time)
```

**Standard error (stderr):**

```{.text include="tutorial/tut-j2-05-bsms.stderr.txt"}
(captured transcript — included at build time)
```

**Exit code:**

```{.text include="tutorial/tut-j2-05-bsms.exit.txt"}
(captured transcript — included at build time)
```

## Bundle the watch-only card set {#tut-j2-06-bundle-watch-only}

Now engrave the **shared** card set from the public descriptor. Switch
to `bundle`, choose `mainnet` in **`--network`**, and paste the
descriptor straight into its **`--descriptor`** box (the form-to-form
route the GUI uses in place of `--descriptor-file`); with a descriptor no
scheme is chosen. The filled form is below.

Because only public xpubs were supplied, the panel prints a watch-only
set: the `ms1` entropy card is omitted (there is no secret to back up),
and you get one `mk1` card per cosigner plus the single shared `md1`
policy card. That `md1` card is the one every cosigner keeps a copy of;
each cosigner *additionally* backs up their own seed as a single-sig
`ms1` set (Journey 1). The engraving panel on standard error lists the
2-of-3 threshold and each cosigner's fingerprint and origin.

![GUI form (screenshot)](../figures/tutorial/tut-j2-06-bundle-watch-only-form.png)

![Output pane after Run (screenshot)](../figures/tutorial/tut-j2-06-bundle-watch-only-run.png)

**Output (stdout):**

```{.text include="tutorial/tut-j2-06-bundle-watch-only.stdout.txt"}
(captured transcript — included at build time)
```

**Standard error (stderr):**

```{.text include="tutorial/tut-j2-06-bundle-watch-only.stderr.txt"}
(captured transcript — included at build time)
```

**Exit code:**

```{.text include="tutorial/tut-j2-06-bundle-watch-only.exit.txt"}
(captured transcript — included at build time)
```

## Bundle from all three seeds {#tut-j2-07-bundle-all-seeds}

If instead you hold all three seeds yourself, one `bundle` run can emit
the whole set. This is the **convenient but less-safe** path from
`Examples.pdf` section 3.4. On the `bundle` form choose **`--network`**
`mainnet`, **`--scheme`** `wsh-sortedmulti` and
**`--multisig-path-family`** `bip87` (none of the three is preset), click
**`+ Add slot`** twice to reach three rows, set their `@N` indices to
`0`, `1`, `2`, and set **`--threshold`** to `2`. Then flip each row's
subkey to `phrase` and type the three demo seeds. In the filled-form
shot below all three rows show their public seeds as typed. The
filled form is below.

Clicking **Run** raises the same "Confirm secret-bearing run" modal as
Journey 1 (three private references this time, one per slot: the first row goes
on stdin as `@0.phrase=-`, the other two through child-only environment
variables, `@env:MNEMONIC_GUI_S1` and `@env:MNEMONIC_GUI_S2`); it runs through the confirm
path but, to keep the book lean, is not re-photographed. Because seeds
— not just xpubs — are supplied, the panel emits the **full secret card
set**: one `ms1` per cosigner alongside the `mk1` and shared `md1`
cards. Standard error carries the engraving panel and the `can spend`
warning — this is the spendable set. The three seeds went to the tool
privately, but they still met on one machine, so the safe path remains
the per-device flow above.

![GUI form (screenshot)](../figures/tutorial/tut-j2-07-bundle-all-seeds-form.png)

![The same form, scrolled down (screenshot)](../figures/tutorial/tut-j2-07-bundle-all-seeds-form2.png)

![Output pane after Run (screenshot)](../figures/tutorial/tut-j2-07-bundle-all-seeds-run.png)

**Output (stdout):**

```{.text include="tutorial/tut-j2-07-bundle-all-seeds.stdout.txt"}
(captured transcript — included at build time)
```

**Standard error (stderr):**

```{.text include="tutorial/tut-j2-07-bundle-all-seeds.stderr.txt"}
(captured transcript — included at build time)
```

**Exit code:**

```{.text include="tutorial/tut-j2-07-bundle-all-seeds.exit.txt"}
(captured transcript — included at build time)
```

## Restore from the card {#tut-j2-08-restore}

Finally, prove the shared `md1` card alone rebuilds the wallet — no
seeds needed. Select **Restore (re-derive a wallet export from a
source)** and choose `mainnet` in **`--network`**. Paste the `md1`
strings that step 06 or 07 printed, one per line, into **`--md1`**.
Leave **`--scheme`** at `(none)` —
restoring from an `md1` card needs no scheme (the card already carries
the full policy), and a *single-sig* scheme would be refused in `--md1`
mode (exit 2). The filled form is below.

The **`--format`** field also starts at `(none)`, so the panel's
standard output is the plain text summary — the descriptor, the **first
receive address**
`bc1qkssenl2m6t3aynza394sr9m86vt6md2v76kj52jun2xlwrdeaa4q84qtpl`
(byte-for-byte the address from the BSMS step — same wallet) and each
cosigner's fingerprint. Before importing, compare the rule, every
cosigner's whole key and the first address with your records; a
fingerprint proves no key. Standard error carries an `UNVERIFIED` line,
since nothing was cross-checked, so the exit line is
amber: `exit: 0 — done, but not everything was checked: read the
UNVERIFIED line in stderr`. To emit a bare descriptor or a Bitcoin Core
payload instead, choose it in **`--format`** (Journey 5 does exactly
that).

![GUI form (screenshot)](../figures/tutorial/tut-j2-08-restore-form.png)

![Output pane after Run (screenshot)](../figures/tutorial/tut-j2-08-restore-run.png)

**Output (stdout):**

```{.text include="tutorial/tut-j2-08-restore.stdout.txt"}
(captured transcript — included at build time)
```

**Standard error (stderr):**

```{.text include="tutorial/tut-j2-08-restore.stderr.txt"}
(captured transcript — included at build time)
```

**Exit code:**

```{.text include="tutorial/tut-j2-08-restore.exit.txt"}
(captured transcript — included at build time)
```

## Device 1 — convert fingerprint {#tut-j2-dev1-convert-fingerprint}

Cosigner 1 runs the identical `convert` interaction on their own device
with their own seed. The transcript below is that run; it returns
`fingerprint: b8688df1`. There is no separate screenshot — the form and
gestures are exactly those of the convert-fingerprint step, only the
seed differs.

**Output (stdout):**

```{.text include="tutorial/tut-j2-dev1-convert-fingerprint.stdout.txt"}
(captured transcript — included at build time)
```

**Exit code:**

```{.text include="tutorial/tut-j2-dev1-convert-fingerprint.exit.txt"}
(captured transcript — included at build time)
```

## Device 1 — convert xpub {#tut-j2-dev1-convert-xpub}

Cosigner 1's account **public** key,
`xpub6CbhrPzY2z7NcCGCGjLAJLq8iRyjUfwmdXQs66MxTVUReKqb9DpLnVJ5D1qp…`,
derived the same way as the convert-xpub step. Transcript only.

**Output (stdout):**

```{.text include="tutorial/tut-j2-dev1-convert-xpub.stdout.txt"}
(captured transcript — included at build time)
```

**Standard error (stderr):**

```{.text include="tutorial/tut-j2-dev1-convert-xpub.stderr.txt"}
(captured transcript — included at build time)
```

**Exit code:**

```{.text include="tutorial/tut-j2-dev1-convert-xpub.exit.txt"}
(captured transcript — included at build time)
```

## Device 2 — convert fingerprint {#tut-j2-dev2-convert-fingerprint}

Cosigner 2, same interaction again — the transcript returns
`fingerprint: 28645006`. Transcript only.

**Output (stdout):**

```{.text include="tutorial/tut-j2-dev2-convert-fingerprint.stdout.txt"}
(captured transcript — included at build time)
```

**Exit code:**

```{.text include="tutorial/tut-j2-dev2-convert-fingerprint.exit.txt"}
(captured transcript — included at build time)
```

## Device 2 — convert xpub {#tut-j2-dev2-convert-xpub}

Cosigner 2's account **public** key,
`xpub6DB7HNqw6CZojxN85NuFTPWZhi2FagSnexPS1rv3nYQhngkmdHgb7iebYvTFm…`.
These three fingerprints and xpubs are exactly what the coordinator
combined at the canonicalise step. Transcript only.

**Output (stdout):**

```{.text include="tutorial/tut-j2-dev2-convert-xpub.stdout.txt"}
(captured transcript — included at build time)
```

**Standard error (stderr):**

```{.text include="tutorial/tut-j2-dev2-convert-xpub.stderr.txt"}
(captured transcript — included at build time)
```

**Exit code:**

```{.text include="tutorial/tut-j2-dev2-convert-xpub.exit.txt"}
(captured transcript — included at build time)
```

## Restore — feed the bundle JSON {#tut-j2-restore-feed-bundle-json}

This is the plumbing behind the restore step: a `bundle --descriptor … --json`
run whose JSON output carries the wallet's `md1` chunks. The harness
parses them out and feeds them into the restore form's `--md1` rows —
the point-and-click equivalent of `Examples.pdf`'s `jq -r ".md1[]" |
sed "s/^/--md1 /"` glue. Transcript only; the chunks are real
per-run output, not a fixture.

**Output (stdout):**

```{.text include="tutorial/tut-j2-restore-feed-bundle-json.stdout.txt"}
(captured transcript — included at build time)
```

**Standard error (stderr):**

```{.text include="tutorial/tut-j2-restore-feed-bundle-json.stderr.txt"}
(captured transcript — included at build time)
```

**Exit code:**

```{.text include="tutorial/tut-j2-restore-feed-bundle-json.exit.txt"}
(captured transcript — included at build time)
```
