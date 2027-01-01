# mnemonic-gui user manual — CHANGELOG

Versioned changelog for the user manual under `docs/manual-gui/`.
The manual is a separate artifact from the CLI manual under
`docs/manual/`; the two ship under their own tag namespaces
(`manual-gui-v*` vs `manual-v*`) and track independent version
numbers.

## [Unreleased]

The installer supplies `mnemonic-toolkit-v0.119.0`. The GUI keeps its
0.118.0 pin. Section 82 explains how to preserve significant spaces in
a passphrase during recovery.

**The installer's `mnemonic` pin moves to `mnemonic-toolkit-v0.117.0`.** `[installer-ahead]` declares it, and §82's *When the installer is ahead of the GUI* section names the one flag the forms do not show, `--path-exact` on Export wallet, and what a GUI user sees differently.

**The manual and the installer move to `mnemonic-gui-v0.75.0` (the key card tie).** The GUI pins the releases that the installer installs (`mr`, which it does not install, at 0.1.0-alpha.7), so the `[installer-ahead]` table and §82's *When the installer is ahead of the GUI* section, described in the entries below, are removed. The pages describe `--tie`, `--untied`, `--accept-tie-mismatch`, `--passphrase-exact`, `--path-exact`, `ms hashlock --random-phrase` and `mr member --next`; `--accept-search-time` is now `--allow-search-time`; the `mt` fields that the forms no longer have are gone.

**The installer's `mnemonic` pin moves to `mnemonic-toolkit-v0.116.0`, `md` to 0.28.0 and `mk` to 0.24.0.** `[installer-ahead]` declares them, and §82's *When the installer is ahead of the GUI* section names the flags the forms do not show (`--tie`, `--untied`, `--from-md1-set`, `--accept-tie-mismatch`) and what a GUI user sees differently: key cards are version 1, and the `mk` forms' policy id stub field is refused.

**The installer's `mnemonic` pin moves to `mnemonic-toolkit-v0.115.0`.** `[installer-ahead]` declares it, and §82's *When the installer is ahead of the GUI* section names the two renamed options, whose old spellings the forms use and `mnemonic` still takes, and what a GUI user sees differently.

**The installer's `me` pin moves to mnemonic-engrave `v0.17.0`, and the `mr` tag this manual implies to `mr-cli-v0.1.0-alpha.7`.** The GUI release still pins `me` 0.16.0 and `mr` 0.1.0-alpha.4; §82 says what `me` 0.17.0 refuses that 0.16.0 took and which flags the forms do not show.

**The installer's `mnemonic` pin moves to `mnemonic-toolkit-v0.114.0`.** `[installer-ahead]` declares it, and §82's *When the installer is ahead of the GUI* section names the two flags the forms do not show, `--passphrase-exact` and `--path-exact`, and what a GUI user sees differently.

**The installer moves to `descriptor-mnemonic-md-cli-v0.27.0`, `ms-cli-v0.28.0` `mk-cli-v0.23.0` and `mt-cli-v0.6.0`.** `[installer-ahead]` declares the first three, `mt-cli-tag-implied` records the last, and §82's *When the installer is ahead of the GUI* section names the flags the forms do not show and what now reads differently (the `gui-schema` outputs of the pinned and the newer releases compared).

**The installer runs ahead of the GUI on `md` and `mk` too.** It pins `descriptor-mnemonic-md-cli-v0.26.0` and `mk-cli-v0.22.0`; `[installer-ahead]` declares both, and §82's *When the installer is ahead of the GUI* section says what a GUI user sees: the coin-type refusal (exit 8) and the checked template checksum. The `md` and `mk` schemas gain one flag, `--accept-coin-type-mismatch`, which the forms do not show (the `gui-schema` outputs of the pinned and the newer releases compared). The `tiered-recovery` scheme of Build descriptor is described as `multi`, as the toolkit now makes it.

**The manual and the installer move to `mnemonic-gui-v0.73.1`** (the tag peels to `674a3571`). Its CLI pins are the same as 0.73.0's. The pages say that no form presets the network, that `bundle`, `verify-bundle` and the other scheme lists start empty, what each form waits for and says, that the threshold is kept as entered (with the amber lines), and that the exit line reads `exit: 0 — done`. §42 and §45 carry the advice about wallets of several keys made with an earlier version. Every walkthrough chooses the network. Transcripts, form renders and pictures are remade. The broken multi-output walkthrough of `mnemonic convert` is replaced (`--to path` from an xpub is refused).

**The installer runs ahead of the GUI again, on `mnemonic` and `ms`.** It pins `mnemonic-toolkit-v0.113.1` and `ms-cli-v0.26.1`; `[installer-ahead]` declares both, and §82's *When the installer is ahead of the GUI* section says what a GUI user sees differently (measured with the released programs). §00, §12, §21 and §82 no longer say the installer installs exactly the GUI's pins.

**The manual and the installer move to `mnemonic-gui-v0.73.0`.** Its pins are `mnemonic-toolkit-v0.113.0`, `md` 0.25.0, `ms` 0.26.0, `mk` 0.21.0, `mr` 0.1.0-alpha.4, `mt` 0.5.0 and mnemonic-engrave `v0.16.0`, the releases the installer already installs, so the installer no longer runs ahead: the `[installer-ahead]` table and §82's *When the installer is ahead of the GUI* section, described in the paragraphs below, are removed. §82 gains *Older cards*. The pages describe the question before an existing output file is replaced, `--out` on Export wallet and Restore, the line for experts, the version check before a Run that carries a secret, and the `mr` network choice. Transcripts, form renders and pictures are remade. `mnemonic` forms and the tutorial say `--scheme`.

**The installer's `mt` pin moves to `mt-cli-v0.5.0`.** §82's *When the installer is ahead of the GUI* section names it and says that `mt` 0.5.0 refuses a Verify whose file holds the same transaction with other signatures, which 0.4.0 reported as matching. `mt-cli-tag-implied` now records the installer's pin, as `me-tag-implied` does; the tier tables keep naming the GUI's 0.4.0. The `mt gui-schema` output is the same in both releases. The same section's template-card item is corrected from runs of the released `mnemonic` 0.113.0: not every refusal exits 2.

**The installer's `mnemonic` pin moves to `mnemonic-toolkit-v0.113.0`.** `[installer-ahead]` declares it, and §82's *When the installer is ahead of the GUI* section names it. The section no longer says to wait for `mnemonic` 0.113.0, as the two paragraphs below describe it: it says that `mnemonic` 0.113.0 and `md` 0.25.0 do not read `md1` cards made by `mnemonic` 0.112.0 or `md` 0.24.0, and it adds the template-card refusals and `repair`'s exit 22. The new text is taken from the toolkit's CHANGELOG; the GUI forms were not run with 0.113.0.

**The installer also runs ahead of the GUI on `md`, `ms`, `mk` and `me`.** It now pins `descriptor-mnemonic-md-cli-v0.25.0`, `ms-cli-v0.26.0`, `mk-cli-v0.21.0` and mnemonic-engrave `v0.16.0`. `[installer-ahead]` declares the first three; `me-tag-implied` records the installer's `me` pin, because the pin check allows no `[installer-ahead]` entry for `me`, and the tier tables keep naming the GUI's v0.15.0. §82's *When the installer is ahead of the GUI* section says that `md` 0.25.0 and `mnemonic` 0.112.0 do not read each other's `md1` cards, and that `ms` 0.26.0 refuses an existing `--out` file on the encode, repair and hashlock forms (run with `ms` 0.24.0 and 0.26.0). The `md` and `mk` form schemas are the same as before; `ms` and `me` only add flags.

**The installer runs ahead of the GUI on `mnemonic`.** `mnemonic-toolkit-v0.112.0` shipped after `mnemonic-gui-v0.72.0` pinned 0.111.0 (it renames `restore` and `export-wallet`'s `--output` to `--out`, with no alias), and the installer pins it. `pinned-upstream.toml` declares it in a new `[installer-ahead]` table, and §82's *When the installer is ahead of the GUI* section is back: it names `mnemonic-toolkit-v0.112.0` and says what a GUI user sees (a file name typed into the Restore or Export wallet `--output` field is refused with exit 64, `unexpected argument '--output' found`; the default `-` still works) and which output-panel lines read differently (the private-key warning, the ms-shares passphrase note, `mnemonic: replaced`, a seed shown as typed in a terminal), measured by running the 0.111.0 and 0.112.0 binaries the way the forms do and by comparing the `mnemonic` schema of 0.111.0 and 0.112.0 (two flag names differ, nothing else). §12, §21 and §82's pin list no longer say the installer installs exactly the GUI's pins.

**`mnemonic electrum-decrypt`: keeping the plaintext.** The page no longer says to redirect or encrypt the plaintext, since the output panel has no shell. It now says to set `--json-out`, which writes an owner-only file (mode 0600). The `--json-out` section no longer describes a world-readable-file advisory, which the toolkit stopped printing in 0.111.0.

**The pin moves to `mnemonic-gui-v0.72.0`** (the tag peels to `9c95e500`; the installer moves to it in the same change). Its pin changes are `descriptor-mnemonic-md-cli-v0.23.0` to `descriptor-mnemonic-md-cli-v0.24.0` and `mk-cli-v0.19.0` to `mk-cli-v0.20.0` (the tag's own `pinned-upstream.toml`, checked row by row: toolkit 0.111.0, ms-cli 0.24.0, mr, mt and me unchanged), so the installer installs exactly the pinned tags. The `Pinned: md` label reads `0.24.0` and the `Pinned: mk` label reads `0.20.0`.

**The pin moves to `mnemonic-gui-v0.70.0`** (the tag peels to `7385bd36`; the installer already installs it). Its one pin change is `mnemonic-toolkit-v0.110.0` to `mnemonic-toolkit-v0.111.0` (the tag's own `pinned-upstream.toml`, checked row by row: md-cli 0.23.0, ms-cli 0.24.0, mk-cli 0.19.0, mr, mt and me unchanged; `mnemonic gui-schema` is byte-identical between the two toolkit releases), so the installer installs exactly the pinned tags again. The `[installer-ahead]` table and §82's "installer is ahead" section are gone, and §12, §21 and §82 say the installer installs exactly the pinned tags. The `Pinned: mnemonic` label reads `0.111.0`. The form count (86) and the schema inventory are unchanged.

**The installer runs ahead of the GUI on `mnemonic`.** `mnemonic-toolkit-v0.111.0` shipped after `mnemonic-gui-v0.69.0` pinned 0.110.0 (it carries the ms-codec 0.10.3 share fix), and the installer pins it. `pinned-upstream.toml` declares it in a new `[installer-ahead]` table, and §82's *When the installer is ahead of the GUI* section is back: it names `mnemonic-toolkit-v0.111.0` and lists what a GUI user sees differently (a file `--output` or `--json-out` would overwrite is refused; an `--expect-wallet-id` or `--search-address` nothing can check is refused; `verification.checks` in `restore --json`; the `restore with:` line of a template bundle; `inspect --ms1 @env:VAR` is read), each item measured by running the 0.111.0 and 0.110.0 binaries over the GUI's Linux channels (the `mnemonic` schema is byte-identical between the two). §12, §21 and §82's pin list no longer say the installer installs exactly the GUI's pins.

**The pin moves to `mnemonic-gui-v0.69.0`** (the tag peels to `d8ca9290`; the installer already installs it). Its one pin change is `ms-cli-v0.23.0` to `ms-cli-v0.24.0` (the tag's own `pinned-upstream.toml`, checked row by row: toolkit 0.110.0, md-cli 0.23.0, mk-cli 0.19.0, mr, mt and me unchanged), so the installer installs exactly the pinned tags again. The `[installer-ahead]` table and §82's "installer is ahead" section are gone, and §12, §21 and §82 say the installer installs exactly the pinned tags. The `Pinned: ms` label and the hashlock card read `0.24.0`. The form count (86) and the schema inventory are unchanged.

**The installer runs ahead of the GUI on `ms` again.** `ms-cli-v0.24.0` shipped after `mnemonic-gui-v0.68.0` pinned 0.23.0, and the installer pins it. `pinned-upstream.toml` declares it in a new `[installer-ahead]` table, and §82's *When the installer is ahead of the GUI* section is back: it names `ms-cli-v0.24.0` and lists the one thing a GUI user sees differently (the ms-cli version printed on a hashlock card), measured by running the 0.24.0 and 0.23.0 binaries over the Linux channels (stdin, --in FILE) (the `ms` schema is byte-identical between the two). §12, §21 and §82's pin list no longer say the installer installs exactly the GUI's pins. (Superseded by the v0.69.0 GUI pin above.)

**The pin moves to `mnemonic-gui-v0.68.0`** (the tag peels to `781846f5`). It is pin-neutral: the tag's own `pinned-upstream.toml` equals v0.67.0's, every `[manual-gui]` row is unchanged, and the form census (86) and the schema inventory are unchanged. The corpus re-syncs to the tag (29 tutorial screenshots changed; the 86 form figures and `.gui` renders are byte-identical). The text follows the GUI's Codex/Astra security release (FOLLOWUP `tk-manual-gui-codex-security-text`): no secret on any child's command line on any OS; off Linux every secret field is disabled (the sibling-file-flag line, `secret-field-linux-only`, `stdin-field-linux-only`); on Linux a secret goes by stdin, then an inherited pipe fd, then the environment; a private key or `ms1` card in a public field (`mnemonic xpub-search`, and `md descriptor`, `md shape-key`, `md decompose`) is refused (`private-key-in-public-field`); a phrase typed under a public label (`xpub=`, `fingerprint=`, `path=`, `mk1=`, `address=`) is refused and not saved (`invalid-public-input`); private output of the `mnemonic` and `ms` verbs is masked until **reveal** (`ms hashlock` on both streams); the **Clear result** button; the reveal reset. Every sentence that described the interim argv path or `--allow-argv-secret` off Linux is removed.

**The pin moves to `mnemonic-gui-v0.67.0`** (the tag peels to `f0d0499e`). The toolkit 0.110.0, md-cli 0.23.0, ms-cli 0.23.0 and mk-cli 0.19.0 the installer installs stay the pinned tags (verified against the tag's own `pinned-upstream.toml`), and `[manual-gui]` gains `mr-cli-tag-implied` (`mr-cli-v0.1.0-alpha.3`), `mt-cli-tag-implied` (`mt-cli-v0.4.0`) and `me-tag-implied` (`v0.15.0`). `check_cli_pins.py` holds `mt` and `me` to the installer's pins and requires an `mr` row (the installer does not install `mr`). The schema grows from 66 to 86 forms: three new tabs, `mr` (step 1, ten public verbs), `mt` (four) and `me` (six). The figure and `.gui` render corpus is re-synced to the v0.67.0 snapshots (66 → 86 figures and renders; the tutorial corpus is re-copied), `tests/expected_gui_schema_inventory.json` is regenerated, and `tests/extract_gui_schema.py` reads the three new schema files.

**New chapters.** One per new tab, in the shape of the `ms` chapter: §72 `mr` (overview and ten subcommand pages), §73 `mt` (overview and four), §74 `me` (overview and six), each with a per-flag section whose text is the GUI's own help; and three gallery pages in the GUI Forms part (`mr`, `mt`, `me`). They cover the masked **stdin field** on the `mt` and `me` verbs that read a secret from stdin, the output masking with **Reveal**, the forced stderr of `me seal` and `me sysw-pack`, the hidden `me ndef --echo`, the identity probe that disables a tab whose binary is not the right CLI, and the `mt --bitcoin-cli` named exception. The install chapters say the installer installs `mt` and `me`, and that `mr` is private with no release archive, so its tab stays disabled until an identity-probed `mr` is on `PATH`. §11, §12, §14, §31, §82 and the flag index follow.

**Dropdown values of the new tabs are listed in prose, not as anchors.** `extract_gui_schema.py` reads only named dropdown lists; the `mr`, `mt` and `me` dropdowns (and some older ones) are written inline in the schema, so the schema-coverage lint does not ask for variant anchors for them.

**The pin moves to `mnemonic-gui-v0.66.0`** (the toolkit 0.110.0, md-cli 0.23.0, ms-cli 0.23.0 and mk-cli 0.19.0 the installer installs, now the pinned tags). The `[installer-ahead]` table and §82's "installer is ahead" section are gone again, and §12, §21 and §82 say the installer installs exactly the pinned tags. The form count stays 66; the gallery figures, the `.gui` renders and the tutorial figures re-sync to the tag (every form with a path field shows a Browse button, each secret text field and positional shows `[load]`, and `mnemonic inspect`, `repair` and `verify-bundle` show the card-intake line).

**New GUI controls (from `mnemonic-gui-v0.66.0`, mnemonic-gui PR #64).** A **Browse…** button beside every path field (open, save or folder dialog), a **Load from file…** button beside each secret text field and positional, and a **Cards (any kind)** intake with **Sort into fields** on `mnemonic inspect`, `repair` and `verify-bundle`. New text: [Cards (any kind)](#gui-cards-intake) and the `[browse:…]`, `[load]` and `[ card intake: N rows ]` render markers in §750, [Load from file](#secret-load-from-file) in §14, and a card-intake paragraph in the `inspect`, `repair` and `verify-bundle` chapters. Four "OS file picker is not yet wired" sentences (`bundle --descriptor-file`, `seedqr encode --json-out`, `seedqr decode --json-out`, `electrum-decrypt --decrypt-password-file`) now describe the Browse… button.

**The installer runs ahead of the GUI on `ms` again.** `ms-cli-v0.23.0` shipped after `mnemonic-gui-v0.65.0` pinned 0.22.0, and the installer pins it. `pinned-upstream.toml` declares it in a new `[installer-ahead]` table, and §82's *When the installer is ahead of the GUI* section is back: it names `ms-cli-v0.23.0` and lists what a GUI user sees differently, each item measured by running the 0.23.0 and 0.22.0 binaries on the argument shapes the GUI's v0.65.0 schema produces. §12, §21 and §82's pin list no longer say the installer installs exactly the GUI's pins. (Superseded by the v0.66.0 GUI pin above.)

**The pin moves to `mnemonic-gui-v0.65.0`** (the toolkit 0.110.0, md-cli 0.23.0, ms-cli 0.22.0 and mk-cli 0.19.0 the installer installs, now the pinned tags). The `[installer-ahead]` table and §82's "installer is ahead" section are gone again, and §12, §21 and §82 say the installer installs exactly the pinned tags. Two forms are gone (68 → 66): `md repair` and `mk repair`, with their chapters and gallery sections. `md compose --path` is now `--spend-path`. `md encode --force-long-code`, `mk encode --force-chunked` and `--force-long-code`, and `export-wallet --language` are no longer on the forms, and their sections are gone. The `mnemonic repair` form gains `--mt1`, `--in`, `--out`, `--elide-prefix`, `--group-size`, `--separator` and `--allow-world-readable`, each with a section, and its `--ms1` goes through the GUI's own environment variable on Linux. The figure and `.gui` render corpus is byte-identical to the v0.65.0 snapshots, and `tests/expected_gui_schema_inventory.json` is regenerated from the v0.65.0 schema.

**The installer runs ahead of the GUI on `mnemonic` again.** Toolkit 0.109.0 shipped after `mnemonic-gui-v0.64.0` pinned 0.108.0, and the installer pins it. `pinned-upstream.toml` declares it in a new `[installer-ahead]` table, and §82's *When the installer is ahead of the GUI* section is back: it names `mnemonic-toolkit-v0.109.0` and lists what a GUI user sees differently (Export Wallet and Restore refuse `--format sparrow` for an unsorted multisig, whichever way it is given; Export Wallet `--from-import-json` refuses a use-site other than `<0;1>/*` for the formats that write every address at `<0;1>/*`; Import Wallet reads an unsorted Sparrow file as sorted and warns; on macOS and Windows an `ms1` share on the command line gets a longer warning; errors name a typed value by position and length). §12, §21 and §82 no longer say the installer installs exactly the GUI's pins.

**The pin moves to `mnemonic-gui-v0.64.0`** (the toolkit 0.108.0, md-cli 0.22.1, ms-cli 0.22.0 and mk-cli 0.18.0 the installer installs, now the pinned tags). The `[installer-ahead]` table and §82's "installer is ahead" section are gone; the installer no longer runs ahead of the GUI. Two forms are new (66 → 68): `mnemonic xpub-search address-of-seed` and `mnemonic verify-nonce`, each with a chapter. `--template` and `--archetype` are now `--scheme` on the toolkit forms, `md compose --preset` is `--scheme` and `ms derive --template` is `--origin-path` (the JSON keys are unchanged). New flags: `--in` on the mk forms that take cards, `mk encode --out` and `--from-md1-set`, `md --allow-invalid-miniscript`, `convert --phrase-out-dir` and `--name-with-passphrase-fp`. `--separator` offers `space` only and `mk encode --group-size` defaults to `0`. §32 and its worked example are re-run against the released binaries (the exit-code legend decoding is released; the `mk inspect` card is the real two-chunk card). The figure and transcript corpus is byte-identical to the v0.64.0 snapshots, the worked-example goldens are regenerated, and the J3 and J4 callouts describe the pinned toolkit's `# Recovery` line. The GUI is not offered as a musl archive; the installer builds it from source there.

**The front matter names the current pins.** It said manual-gui v1.0 tracking mnemonic-gui v0.3.0 (toolkit v0.13.0, md-cli v0.5.0, ms-cli v0.2.1, mk-cli v0.3.1), against the body's and `pinned-upstream.toml`'s mnemonic-gui v0.63.0 (toolkit v0.105.1, md-cli v0.20.3, ms-cli v0.20.1, mk-cli v0.13.0); it now names those and points to `{#installer-ahead}`. (Superseded by the v0.64.0 GUI pin above.)

**The installer's newer toolkit tag moves to 0.108.0** (the constellation exit codes; `bundle --descriptor` with seed slots and no `@N.path=` picks a new origin for `tr`, `sh` and `wsh(sortedmulti)` descriptors; `restore --origin` sets the account; a template `@N.xpub=` slot whose header contradicts the default origin is refused; network mismatches are refused at exit 8; messages name `--scheme` for `--template`). `[installer-ahead]` and §82 name it; §82 lists nineteen more `mnemonic` outputs and says which forms need a change, says this GUI's output panel labels only exits 4 and 5 and does not read the legend, gives this GUI's own exit codes (0, 2 and 1), and corrects the envelope refusal's exit code (2) and two `mk` outputs (`mnemonic bundle` cards print no stamped-id warning; an invalid card still exits 2, and a card that decoding repaired exits 16). (Superseded by the v0.64.0 GUI pin above.)

**The installer's newer toolkit tag moves to 0.107.1** (no `mnemonic` change; the release carries the md, ms and mk pins above). `[installer-ahead]` and §82 name it; nothing else in the GUI-facing text changes. (Superseded by the v0.64.0 GUI pin above.)

**The installer's md, ms and mk tags move to 0.21.0, 0.21.0 and 0.17.0** (each md1, ms1 and mk1 string printed once, on stdout; `--group-size` now groups stdout and defaults to `0`; `ms hashlock` prints no preimage on the card under `--out` or `--json`; `md decompose` proves a mint route before printing it). `[installer-ahead]` and §82 name them; §82 says the four encode forms print the unbroken string because this GUI does not send its shown default `--group-size 5`, and lists three more `ms` outputs and three more `md` outputs. The GUI re-pin to these CLIs follows (mnemonic-gui 0.64.0), after which the table and section go.

**The installer's newer toolkit tag moves to 0.107.0** (argv-secret refusals on `ms-shares`, `slip39` and `seed-xor combine --share`, `import-wallet --ms1` and `verify-bundle --ms1`). `[installer-ahead]` and §82 name it and say no GUI form is affected, since the GUI's private channels and its `--allow-argv-secret` fallback both pass; nothing else in the GUI-facing text changes.

**The installer's md tag moves to 0.20.6 and it runs ahead of the GUI on mk 0.15.0.** `pinned-upstream.toml`'s `[installer-ahead]` table moves `md-cli-tag-implied` to `descriptor-mnemonic-md-cli-v0.20.6` and adds `mk-cli-tag-implied = "mk-cli-v0.15.0"`; §82 *When the installer is ahead of the GUI* now names four CLIs, lists five `mk` outputs and three more `md` outputs. DRAFTED: the architect rules the §82 text before review.

**The installer's newer ms tag moves to 0.20.4** (`ms split --out` refuses an existing file; a reserved-tag ms1 says why it exits 3). `[installer-ahead]` and §82 name it, and §82 lists the two outputs; nothing else in the GUI-facing text changes.

**The installer runs ahead of the GUI on a third CLI.** mnemonic 0.106.0 (import-json envelopes whose parts disagree are refused, a general policy's card names no k-of-n rule, `bundle --import-json` ignores `--threshold`) shipped before the GUI re-pinned, and the installer pins it. `pinned-upstream.toml`'s `[installer-ahead]` table already carries `toolkit-tag-implied = "mnemonic-toolkit-v0.106.0"`, and the §82 section *When the installer is ahead of the GUI* now names three CLIs and the three `mnemonic` outputs that differ, each from the 0.106.0 CHANGELOG.

**The installer runs ahead of the GUI on a second CLI.** md 0.20.4 (the md bug-hunt fixes: `md encode --json` checks relative timelocks and chunks as the text path does, a multipath alternative of 2^31 or more is refused as hardened, `--policy-id-fingerprint` prints on stderr, `md inspect` calls a keyed card watch-only, `--fingerprint` takes hex digits only, `md decode` drops the origins note for a single key at its canonical origin when the card carries no fingerprint for it) shipped before the GUI re-pinned, and the installer pins it. `pinned-upstream.toml` adds `md-cli-tag-implied = "descriptor-mnemonic-md-cli-v0.20.4"` to `[installer-ahead]`, and the §82 section *When the installer is ahead of the GUI* now names two CLIs and the four `md` outputs that differ, each measured on md 0.20.3 and 0.20.4.

**The installer runs ahead of the GUI on one CLI.** ms 0.20.2 (the ms bug-hunt fixes: `ms inspect` of the secret share and of an unknown mnem language, `ms combine --to` on a preimage share set, `ms repair` naming a character outside the alphabet) shipped before the GUI re-pinned, and the installer pins it. The manual keeps documenting `mnemonic-gui-v0.63.0`'s tier (ms 0.20.1); `pinned-upstream.toml` re-adds the `[installer-ahead]` table with `ms-cli-tag-implied = "ms-cli-v0.20.2"`, which `check_cli_pins.py` accepts only while it matches `scripts/install.sh`. A new §82 section, *When the installer is ahead of the GUI*, names it and the three outputs that differ. §12, §21 and §82 no longer say the installer installs exactly the GUI's pins.

## [1.4.0] - 2026-09-25

**Minor — GUI pin bump `mnemonic-gui-v0.62.0` → `mnemonic-gui-v0.63.0` (F-694), five new form chapters, and the secret-channels section.** v0.63.0 (`d82c889`) pins mnemonic 0.105.1, md 0.20.3, ms 0.20.1 and mk 0.13.0 — the installer's own tags — so `[installer-ahead]` and the §82 *When the installer is ahead of the GUI* section are gone, and the toolkit installer now installs mnemonic-gui v0.63.0. This release also carries the never-tagged v0.62.0 pin (entries below).

- **Pin step:** `pinned-upstream.toml` → v0.63.0 and its four CLI tags; the render/figure census 61 → 66 in the Makefile, `lint.sh` and `manual-gui.yml` (whose `verify-examples` tier moves to toolkit v0.105.1 / ms v0.20.1); 50 tutorial figures re-synced from the tag (the `Pinned:` labels); every prose line naming the old pins updated or listed as history; the `4e-xpub-search-passphrase-advisory` transcript regenerated.
- **Per-form pages** that said the confirm dialog shows a secret as `••••` now match §14: a private reference on Linux, `••••` on macOS and Windows. §12 no longer says the GUI puts secrets on argv.
- **Secret channels at v0.63.0:** a value read from `@env:VAR` for a passphrase or password is given the CLI's own rule (one trailing newline stripped) before the trailing-newline refusal; Copy spells a passphrase from `$VAR` as `--passphrase @env:VAR`.

**F-694 content (written against mnemonic-gui master `3ca1d60`, re-checked against the v0.63.0 tag):**

- **Five new form chapters:** `md compose` (§5C), `md shape-key` (§5D), `md descriptor` (§5E), `md decompose` (§5F) and `ms hashlock` (§6c), with gallery sections, overview and index entries. All 80 schema anchors and all 20 help-icon anchors the GUI builds for them resolve. `extract_gui_schema.py` now resolves `&str` consts inside a variant slice (it had dropped hashlock's "all kinds — lookup only").
- **Secret channels (§14, `#secret-channels`):** on Linux every secret goes to the CLI over the GUI's own environment variable, stdin or a pipe, never on argv; `-` in a secret field is refused and `@env:VAR` is read by the GUI; the lookalike, trailing-CR/LF, NUL and name refusals; what Preview, the confirm dialog and Copy show (Copy never carries a secret, except an `xprv` pasted into a public md field, which relabels the buttons); the macOS/Windows interim path; and the CLIs' own `-` / `@env:` / terminal prompt / paste drain (toolkit 0.105.1, ms 0.20.1). Tour, troubleshooting and per-form pages that said otherwise are corrected, as are five worked examples that told the reader to tick a GUI-managed `*-stdin` toggle.
- **Corpora:** 5 new gallery PNGs and `.gui` renders (61 → 66); the tutorial's J1/J2 private-channel re-drive (9 figures and 5 transcripts moved, 3 empty stderr transcripts dropped) with the prose that described argv warnings updated.

**The installer's newer tags move to toolkit 0.105.1 and ms 0.20.1** (the F-687e macOS stdin fix). `[installer-ahead]` and §82 name them; nothing else in the GUI-facing text changes.

**The installer runs ahead of the GUI on two CLIs.** Toolkit 0.105.0 and ms 0.20.0 (F-687) shipped before the GUI re-pinned, and the installer pins them. The manual keeps documenting `mnemonic-gui-v0.62.0`'s tier; `pinned-upstream.toml` declares the two newer tags in a new `[installer-ahead]` table, which `check_cli_pins.py` accepts only while it matches `scripts/install.sh`. A new §82 section, *When the installer is ahead of the GUI*, names them and the one behaviour change a GUI user can hit: a passphrase of exactly `-`, or one beginning `@env:`, is now read from stdin or the environment instead of taken literally. §12, §21 and §82 no longer say the installer installs exactly the GUI's pins.

**Minor — GUI pin bump `mnemonic-gui-v0.57.0` → `mnemonic-gui-v0.62.0` (F-679), NOT pin-neutral.** The tag pins mnemonic 0.104.0, md 0.20.3, ms 0.19.1 and mk 0.13.0, so the four `*-tag-implied` fields in `pinned-upstream.toml` and the `verify-examples` CLI tier in `.github/workflows/manual-gui.yml` move with it (the workflow had also lagged at toolkit v0.74.0).

- **Corpora re-synced from the tag:** 19 of 61 gallery PNGs, 23 of 61 `.gui` renders (regenerated with the tag's `gui-render`), and the tutorial corpus: 48 of 50 figures and 17 of 98 transcripts moved, and step 14 (2 figures, 3 transcripts) is renamed `tut-j4-14-depth2-refusal` → `tut-j4-14-depth2-export`.
- **Journey 4 step 14 rewritten:** toolkit 0.104.0 exports the four-leaf depth-2 taptree (its `rust-miniscript` pin carries the PR-#953 fix), so the step shows the export (`…#trqmzhua`) instead of a refusal. Other tutorial prose updated to the new transcripts: J1's cards are printed unbroken (`--group-size` now defaults to `0`), J3's restore note now describes the corrected xpub headers (origin depth and child number, zero parent fingerprint), and J5's canonical descriptor checksum is `#284ufd99`.
- **Secret on argv:** `mnemonic` and `ms` now refuse a secret on argv unless `--allow-argv-secret` is given. A new §14 subsection describes the GUI-managed opt-in (added on Run, shown in the confirm modal, never in Copy command). The `ms` worked-example transcripts use the Run argv, and three `ms` steps that claimed no run-confirm modal now say it fires (the `ms1` positional is secret-bearing, as it has been since GUI v0.34.0).
- **New schema surface documented** (39 anchors): md `--in` on inspect/decode/verify/bytecode/repair, `encode --in/--out/--experimental`, `verify --path/--experimental`, `address --path/--from-mk1/--from-mk1-file/--seat/--experimental`; mk `encode --chunk-set-id`; `export-wallet --allow` (5 values) and `--count`, the `bitcoin-core-addresses` format on export-wallet and restore, `restore --recalibrate-threads`; the `(none)` entries on `xpub-search address-of-xpub --address-type/--network`; ms `--in` on all 8 material verbs and `--out` on encode/repair/split.
- **`--separator` offers `space` only** on `mnemonic`, `md` and `ms` (the `hyphen`/`comma` variant sections are removed; `mk` keeps all three), and the `mnemonic` group-size defaults read `0`.
- **Install pages:** the GUI's `cargo install --git` lines are pinned to `--tag mnemonic-gui-v0.62.0`, the stated GUI MSRV is corrected to 1.88, and Path C points at the toolkit installer's checksum-verified GUI install.
- **Fold 1 (review `f679-toolkit-review.md`, I-1/M-1..M-3):** every sentence naming a stale CLI pin now names the v0.62.0 pins. That covers the 12-relation-to-cli table, which now gives the oldest release that works (toolkit 0.104.0, ms 0.19.1) instead of a "re-install at the pinned tag" remedy that pointed at toolkit v0.13.0; the md/ms/mk overview banners; the first-launch banner description (the `Pinned:` label is compiled in, not read from the binary); the ch82 list; the tutorial frontmatter and orientation; and the three repair pages' "pinned to X, exits 5" paragraphs (now exit 4 for `mnemonic repair --ms1` and `ms repair`, mk 0.13.0 behaviour for `mk repair`). New lint phase 13 `cli-pin-consistency` (`tests/check_cli_pins.py`; also run on every push by `sibling-pin-check.yml`) fails when `pinned-upstream.toml` disagrees with `scripts/install.sh`, or when the prose names an off-pin CLI version not listed as history in `tests/cli-version-history.txt`. The 11 measured false claims are corrected: `restore --md1` depth-2 restores; `bundle --descriptor` refuses `--account != 0` only for canonical `@i` shapes; and the exit codes and wording for ms encode/combine/split, md encode/address, bundle's descriptor and passphrase conflicts, and derive-child's node list. The `mk vectors` fixture count is now 41.

## [1.3.1] - 2026-07-05

**Patch — `gui_example.pdf` tutorial prose-accuracy fixes** (no figure/transcript/code change; corpus + gates byte-unchanged). A prose-accuracy sweep against the byte-committed transcripts + figures — prompted by a user-caught error — found three un-gated narration mistakes (the output *blocks* are byte-verified, the prose describing them was not):

- **J1 card output** (`20-j1`): "each card is printed twice — once unbroken, once grouped" → **printed once**, grouped into 5-char blocks (default `--group-size 5`). The "twice" form was a stale carry-over from the pre-`--group-size` (≤ v0.55.x) CLI; the tutorial renders current 0.75.0 output, which groups once.
- **Modal-shot count** (`10-ch0`): "only two steps keep their modal shot (J1 + J2 all-seeds)" → **only one** (J1); only `tut-j1-01-…-modal.png` exists, and the claim contradicted J2-07's own prose.
- **J3 canonical descriptor** (`40-j3`): "all three `multi(...)` thresholds across the four `or_i` branches" → the `multi(...)` threshold in **each of the four** branches (the descriptor has four `multi()` nodes: `multi(3)/multi(2)/multi(2)/multi(1)`).

## [1.3.0] - 2026-07-05

**Minor — the tutorial-surfaced-fixes ripple + GUI pin bump `mnemonic-gui-v0.56.0` → `mnemonic-gui-v0.57.0`.** The `gui_example.pdf` tutorial (a usability-testing instrument) surfaced two real GUI defects; both are fixed at v0.57.0, and this manual leg re-pins the affected renders/figures and re-drives the tutorial to teach the *fixed* flows. **Pin-neutral** for the four CLIs.

- **Secret-field reveal (👁) toggle** — the GUI gained a reveal affordance on every on-load-masked secret field (so a user can verify a typed seed, and the tutorial can show the reader what to type). Manual ripple: **28** structural `.gui` renders gain an ASCII ` [reveal]` marker on their masked secret rows; **32** gallery figures (`figures/gui/`) re-pin (the 28 emit-movers ∪ 4 composite-default-secret forms, visual only); a new reveal-toggle reference section (`14-secret-handling.md`); the OS-snapshot guidance (`84-secrets-and-os.md`) reconciled (a *revealed* field IS snapshot-capturable — re-mask before looking away).
- **restore `--template` `(none)` unset** — restore's single-sig `--template` default (`bip44`) is rejected in multisig `--md1` mode (exit 2); `(none)` now lets the user clear it. New REQUIRED reference section `### (none) {#mnemonic-restore-template-}` in `4d-restore.md` (`gui-schema-coverage` 983 → **984**); the `TEMPLATES` dropdown appendix notes export-wallet + restore use the 11-value variant.
- **Combined tutorial re-drive** — the 50-shot corpus re-copies its **26** moved figures: the 6 md1-restore steps now teach the clean `(none)` restore (dropping the multisig-template workaround); the 4 rule-derived secret steps **reveal their public demo phrase** so the reader sees exactly what to type; every other secret shot gains the 👁 chrome but stays masked. Tutorial transcripts byte-identical (zero delta); `gui_example.pdf` rebuilt + release-attached.
- **Gates:** `make lint` 12/12 (gui-schema-coverage 984, verify-examples-gui 61/61, verify-figures-gui 61/61, verify-tutorial-figures 50, verify-tutorial-transcripts 98 zero-delta, tutorial-xref 50+98). Full R0 pipeline (Fable-authored batched plan → opus plan-R0 → per-phase R0 · Leg-2 post-impl + convergence) all GREEN.

## [1.2.0] - 2026-07-05

**Minor — the standalone `gui_example.pdf` GUI tutorial book + GUI pin bump
`mnemonic-gui-v0.55.0` → `mnemonic-gui-v0.56.0`.** A new release-attached
companion to the CLI `Examples.pdf`: a worked-journeys tutorial that walks all
five Examples wallet journeys — single-sig card set, conventional 2-of-3
multisig, the pathological four-tier degrading `wsh` vault, its taproot twin,
and watch-only export — through the `mnemonic-gui` desktop application, with
**whole-window screenshots** (tab bar + subcommand list + filled form + output
panel) whose **output panels are genuinely populated by real pinned-CLI runs**.

- **New tutorial book** under [`tutorial/`](tutorial/): 7 chapters (orientation
  + the 5 journeys), ~6,800 words of prose, embedding **50 whole-window
  screenshots** + 98 run transcripts. Byte-copied from the pinned
  `mnemonic-gui-v0.56.0` snapshot corpus (its tag-push `tutorial-snapshots` +
  `snapshots` CI runs — the provenance anchors — verified `success` pre-copy).
- **Release-attach only.** The rendered `gui_example.pdf` (~50 screenshots) is
  **never committed** — `make gui-example-pdf` builds it and the `manual-gui-v*`
  release job attaches it (this release is its sole distribution channel).
  Discoverability pointers added to the toolkit README + `docs/manual-gui/README.md`.
- **Three new byte-gates** in `make lint` (`verify-tutorial-figures`,
  `verify-tutorial-transcripts`, `tutorial-xref`): the committed
  figures/transcripts are byte-identical to the pinned tag; every artifact is
  embedded exactly once (no orphan, no dead include); fail-closed both directions.
- **F1 structural ripple.** The GUI's export-wallet `--template` gained a
  `(none)` unset sentinel at v0.56.0 (so the watch-only-export journey can clear
  the template and drive `--descriptor`); the one affected structural render
  (`mnemonic-export-wallet.gui`) + the required `(none)` reference section
  (`45-export-wallet.md`) + the schema inventory are re-pinned. `gui-schema-coverage`
  982 → **983 anchors**; `verify-figures-gui` 61/61 unchanged (append, not prepend).
- **Pin bump otherwise inert:** v0.56.0 is pin-neutral for the four implied CLI
  tags; no CLI-surface / flag name/kind/enum change.

The v1.2.0 release also publishes the two prior manual cycles that merged to
master but had not yet been tagged (batched into this release):

---

**Patch — hint-text ghost depiction for schema-defaulted Text/Path fields +
GUI pin bump `mnemonic-gui-v0.54.0` → `mnemonic-gui-v0.55.0` (the manual leg
of the hint-text-defaults cycle, `design/SPEC_gui_hint_text_defaults.md`).**
At v0.55.0 a Text/Path flag with a schema `default_value` no longer
pre-fills its widget with the default as real editable text (typing used to
APPEND — `--feerate` `1.0` + `5` → `1.05`); the field is now empty on load
with the default shown as a dimmed `hint_text` ghost — typing replaces, and
an empty field means "the CLI applies its own default" (argv byte-identical:
at-default values were already suppressed by the assembler). The manual
adopts the new depiction:

- **6 of 61 structural renders regenerated** (`transcripts/gui/`): the
  defaulted flag's value column gains the `<hint:…>` sentinel —
  `mnemonic-compare-cost` (`--feerate` → `<hint:1.0>`),
  `mnemonic-import-wallet` (`--select-descriptor` → `<hint:all>`),
  `mnemonic-nostr` (`--timestamp` → `<hint:0>`),
  `mnemonic-export-wallet` + `mnemonic-restore` (`--output` → `<hint:->`),
  `ms-derive` (`--account` → `<hint:0>`). `verify-examples-gui` still
  61/61 byte-identical against the pinned `gui-render`.
- **6 of 61 figures re-copied byte-exactly** (`figures/gui/`) from the
  v0.55.0 tag's snapshot corpus (`tests/snapshots/forms/`; the tag-push
  `snapshots` CI run — the provenance anchor — verified `success`
  pre-bump); `verify-figures-gui` census clean both directions at 61.
- **Prose:** `import-wallet --select-descriptor` now documents the ghost
  behavior (was "pre-filled with `all`"); `md encode --group-size` fixed
  to the actual `Set`-affordance behavior (a pre-existing stale claim —
  "spin-box pre-filled with `5`" — Number fields seed unset and never
  pre-filled).
- **Pin bump is otherwise inert:** no CLI-surface and no flag
  name/kind/enum change at v0.55.0; the tag's four implied CLI pins are
  identical, so the manual's CLI pins and `manual-gui.yml`'s
  verify-examples tags are untouched; `gui-schema-coverage` unchanged at
  982 anchors / 61 subcommands. GUI-side, the fix ships +11 tests
  (append-regression, the all-61-subs never-prefill sweep, the AccessKit
  empty-value ghost anchor, persisted at-default migration vectors).

**Minor — pixel screenshots of all 61 GUI forms + the `verify-figures-gui`
byte-gate + GUI pin bump `mnemonic-gui-v0.53.0` → `mnemonic-gui-v0.54.0`
(Leg 2 of the visual-screenshot track).** The GUI-Forms gallery now pairs
every structural render with a **screenshot of the real GUI form**: each
section in `75-gui-forms/751…754` opens with its
`figures/gui/<tab>-<sub>.png` (61 total — dark theme, the GUI's on-launch
default; 2x scale; egui content only, no OS titlebar; frame = flags +
positionals + `Run`), copied **byte-for-byte** from the pinned GUI's
`egui_kittest` snapshot corpus (`tests/snapshots/forms/` at
`mnemonic-gui-v0.54.0`, whose tag-push `snapshots` CI run — GREEN,
verified pre-bump — arbitrates the pixels on the pinned rasterizer).

- **New gate `verify-figures-gui`** (`make lint` phase 9/9, banners
  renumbered from /8): byte-compares every committed figure against the
  pinned clone's snapshot corpus with a **both-direction census** at 61 —
  an orphan manual figure, a missing figure, or any byte drift fails,
  offending stems named, fail-closed.
- **Image-path mechanics:** chapters reference figures FILE-relative
  (`../../figures/gui/…`, the form lychee resolves); pandoc-HTML gets
  `--resource-path`, xelatex gets `\graphicspath` + image-scaling Gin
  defaults + non-floating `[H]` figures (61 floats would queue), and a
  guarded `\pandocbounded` shim covers pandoc ≥ 3.2.1. A green
  `make html` proves nothing about embeds (pandoc warns + exits 0 on a
  missing image) — the load-bearing check is the positive embed census:
  61 `data:image/png` embeds in the built HTML (CI-enforced in the
  `manual-gui.yml` build job).
- **Pin bump is otherwise inert:** the v0.53.0 → v0.54.0 delta is the
  GUI-side snapshot suite + its permanent `snapshots` CI job (+ a
  Cargo.lock delta of exactly 12 dev-graph packages) and the PR-#26
  word-card help-text fix — no CLI-surface change. The tag's four
  implied CLI pins are identical, so the manual's CLI pins and
  `manual-gui.yml`'s verify-examples tags are untouched;
  `gui-schema-coverage` unchanged at 982 anchors / 61 subcommands;
  `verify-examples-gui` still 61/61 byte-identical (structural renders
  untouched).

**Minor — the 61 GUI form renders consolidated into a dedicated "GUI Forms"
Part (restructuring; no render-content change).** The per-subcommand form
renders (added the prior leg) are moved OUT of the 61 subcommand chapters
INTO a new Part `75-gui-forms/` — 4 per-tab chapters (mnemonic 32 / md 10 /
ms 10 / mk 9) — so all the GUI screens read as one dedicated reference. Each
subcommand chapter keeps a one-line cross-link to its form (`> **GUI form:**
see [GUI Forms › …]`); its prose, flag anchors, and CLI-output transcript are
unchanged. The 3 forms with a conditional-`(required)` caveat (`inspect`/
`repair` = at-least-one; `ms encode` = exactly-one/XOR) keep their caveat,
reworded to point at the cross-linked render. The tour keeps its 2 inline
renders.

- **New gate `gui-form-xref`** (`tests/check_gui_form_xref.py`, `make lint`
  phase 8/8): bidirectional, fail-closed — for each `transcripts/gui/*.gui`
  stem, EXACTLY ONE `{#gui-form-<tab>-<sub>}` gallery anchor + EXACTLY ONE
  `](#gui-form-…)` cross-link, no orphans. So the 61 cross-links are a gated
  invariant, not a by-construction hope (lychee skips intra-doc fragments).
- **Gate-inert by construction:** the `.gui` render files are UNCHANGED
  (`verify-examples-gui` 61/61 byte-identical); `gui-schema-coverage` is
  unchanged at 982 anchors / 61 subs (the gallery uses prose-shaped
  `gui-form-*` anchors, exempt from the schema orphan check). `make lint` 8/8,
  HTML/PDF build clean.

**Minor — generated, gated GUI form renders in the manual + a GUI pin
catch-up (`mnemonic-gui-v0.49.0` → `mnemonic-gui-v0.53.0`), Leg 2 of the
generated-GUI-form-renders cycle.** The manual now SHOWS the real GUI: a
generated structural render of every one of the 61 GUI subcommand forms
is embedded in its chapter and gated against drift — extending the
manual's "prose == output by construction" discipline (today
CLI-transcript-only) to the GUI surface. Plus the pin catch-up the bump
to a `gui-render`-capable GUI tag required: additive coverage of +5
newly-exposed subcommand sections, +17 schema anchors, +1 outline
target; 0 removed.

- **Pin bump.** `pinned-upstream.toml`: `[mnemonic-gui]` `v0.49.0` →
  `v0.53.0`; the four implied CLI tags re-pinned to what the GUI tag
  pins in its own schema-mirror map (`mnemonic-toolkit-v0.74.0`,
  `descriptor-mnemonic-md-cli-v0.11.0`, `ms-cli-v0.13.0`,
  `mk-cli-v0.11.0`). `.github/workflows/manual-gui.yml` `verify-examples`
  job re-pinned the same four CLI install tags in lockstep.
- **`mnemonic word-card`** — new full chapter
  (`src/40-mnemonic/4n-word-card.md`): the toolkit-v0.74.0
  steel-engravable BIP-39 word-card encoder/decoder (8 flags +
  repeating decode positional), with its `### Outline`, glossary entry,
  and index row.
- **`gen-man`** — new stub sections on all four CLI tabs
  (`src/40-mnemonic/4o-gen-man.md`, `src/50-md/5B-gen-man.md`,
  `src/60-ms/6b-gen-man.md`, `src/70-mk/7a-gen-man.md`): the
  `--out`-only roff man-page generator now exposed in each schema.
- **Inventory hygiene.** `tests/expected_gui_schema_inventory.json`
  regenerated from the v0.53.0 GUI schema source.
- **61 generated GUI form renders (the headline, P5).** Each GUI
  subcommand form is emitted as a deterministic ASCII structural render
  (`transcripts/gui/<tab>-<sub>.gui`) by the pinned headless `gui-render`
  binary (`mnemonic-gui-v0.53.0 --no-default-features`) and embedded in
  its chapter via `include="gui/<tab>-<sub>.gui"`. Secret fields render a
  fixed `<masked>` sentinel (the value is never sourced from form state);
  the render seeds flag defaults exactly as the GUI does on load, so it
  depicts the screen the user actually sees.
- **`verify-examples-gui` fidelity gate (`tests/verify-examples-gui.sh` +
  Makefile target + `manual-gui.yml` job 1c).** Regenerates the renders
  with the pinned `gui-render` and `diff`s == committed (fail-closed),
  plus a census (all 61) and an independent secret-unmask scan — so the
  manual's GUI depiction can never silently drift from the real GUI. This
  closes the **form-mockup leg** of
  `manual-gui-output-blocks-non-gateable-residual`.
- **Tour mockups replaced.** The two hand-drawn full-window form mockups
  in `src/30-tour/31-first-launch.md` (which had silently DRIFTED from
  the real GUI — e.g. `--template bip84` vs the real `bip44`, a stale
  slot-row count) were swapped for the generated, gated renders. An
  at-least-one `(required)` caveat was added to the three genuine
  at-least-one forms (`inspect`, `repair`, `ms encode`).
- `make lint` 7/7 GREEN (0-missing / 0-orphan against the v0.53.0 GUI
  schema), `verify-examples` + `verify-examples-gui` GREEN against the
  pinned bins, HTML + PDF build clean (renders appear, no empty fences).

## [1.1.0] - 2026-06-23

**Minor — manual-gui v1.1 modernization (GUI pin `mnemonic-gui-v0.3.0`
→ `mnemonic-gui-v0.49.0`).** Purely additive coverage: +28 subcommand
chapters/sections, +506 schema anchors, +69 outline targets; 0 schema
anchors removed, 0 chapters deleted.

- **Pin bump.** `pinned-upstream.toml`: `[mnemonic-gui]` `v0.3.0` →
  `v0.49.0`; the four implied CLI tags re-pinned to what the GUI tag
  pins in its own schema-mirror map (`mnemonic-toolkit-v0.70.0`,
  `descriptor-mnemonic-md-cli-v0.7.0`, `ms-cli-v0.8.0`, `mk-cli-v0.9.0`);
  stale line-number comment rewritten.
- **Secret-redaction prose sync (GUI `v0.39.0`+).** Chapters 11, 14,
  32, 42, and 84 corrected from the v0.3.0-era "modal renders argv in
  plaintext" framing to the shipped `••••`-sentinel redaction:
  secret-bearing argv VALUES are masked in both the run-confirm modal
  and the output-panel `argv:` echo; multi-row / slot secret rows carry
  a per-row mask bit; the cold-node operational practice is demoted from
  load-bearing to general hygiene. Residual flag-name exposure and the
  spawned-argv (`/proc/<pid>/cmdline`) exposure preserved as
  still-true caveats.
- **Per-tab overview counts** corrected (mnemonic 10→30, md 8→9,
  ms 5→9, mk 5→8) plus pinned-version labels.
- **import-wallet orphan reconcile.** Renamed 5 prose/walkthrough
  anchors out of the schema-shaped namespace (`iw-*`) and removed the
  `--select-descriptor` enumerated-dropdown anchors/outline (it is a
  0-variant flag at v0.49.0) to clear the orphan-direction lint at the
  re-pin.
- `.cspell.json`: added `exfiltration`, `nostr`, `sentinel`,
  `unredacted`.
- **Output-fidelity gating (P4).** 19 worked-example fences across the
  `mnemonic`-tab chapters are wired to GUI-pinned golden transcripts
  (`{.text/.json include="<stem>.out"}`, fail-closed via
  `pandoc/filters/include-transcript.lua`) and re-run against the pinned
  binaries by `make verify-examples` (17 transcripts) in CI — so the
  documented argv/output for the gated forms is drift-checked, not just
  the schema anchors.
- **Modernization phases (P1–PE) complete.** The +506 new schema
  anchors were authored per-tab across the v1.1 phases and gated GREEN:
  `make lint` is 7/7 (0-missing / 0-orphan against the v0.49.0 GUI
  schema), `verify-examples` GREEN against the pinned bins, and HTML +
  PDF build clean. Closes FOLLOWUP
  `gui-run-confirm-modal-secret-redaction-manual-companion` (the
  redaction prose was blocked on this modernization).

## [1.0.2] - 2026-06-07

**Patch — prose sync with toolkit v0.47.3** (GUI pin unchanged at
`mnemonic-gui-v0.3.0`).

- `45-export-wallet.md`: `--timestamp` default reworded `now` → `0`
  (rescan from genesis), matching the toolkit v0.47.3 default flip
  (summary + prose + JSON example).
- `.cspell.json`: added `rescan`.
- Routine doc re-capture (output-class advisory wording).

## [1.0.1] - 2026-05-15

**Patch — post-ship cosmetic fixes.** Surfaced by a fresh local
rebuild after v1.0.0 shipped.

- **PDF glyph fix.** Replaced U+2715 (✕ multiplication-X) with
  U+00D7 (× multiplication sign) in 2 locations
  (`src/30-tour/31-first-launch.md` and
  `src/40-mnemonic/42-bundle.md`). DejaVu Serif Bold lacks U+2715,
  so the ✕ rendered as a "?" replacement char in the v1.0.0 PDF.
- **2 stale intra-document cross-references** fixed (LaTeX
  hyperref caught them; the lint suite's lychee phase doesn't
  validate intra-document anchors):
  - `src/10-foundations/11-what-is-mnemonic-gui.md`: 2 links to
    `#how-the-gui-relates-to-the-four-clis` updated to
    `#relation-to-cli` (the v1.0 cycle's batch-9 named-anchor
    add).
  - `src/90-appendices/92-flag-index.md`: removed fabricated
    `md verify --json` link — schema's `VERIFY_FLAGS` does NOT
    include `--json` (verified against
    `mnemonic-gui/src/schema/md.rs:183-216`).

No content changes; identical anchor set; lint still 7/7 GREEN.
PDF stays at 223 pages.

## [1.0.0] - 2026-05-15

**First release.** Complete coverage of the `mnemonic-gui` v0.3.0
GUI surface across all four CLI tabs (`mnemonic`, `md`, `ms`,
`mk`), with bidirectional schema-coverage lint enforced on every
PR and a help-icon contract that deep-links every `?` button to
its matching anchor in the rendered HTML.

### Highlights

- **~3,400 lines of markdown** across **51 source files**
  rendering to a **223-page PDF** + a single-file HTML at
  `https://bg002h.github.io/mnemonic-toolkit/manual-gui/`.
- **459 schema anchors** + **59 outlines** + **44 indexed terms**
  enforced by `make lint` (7 phases: markdownlint, cspell,
  lychee, gui-schema-coverage, outline-coverage,
  glossary-coverage, index bidirectional).
- **3-job CI workflow** at `.github/workflows/manual-gui.yml`
  (lint / build / release) — gh-pages deploy on `manual-gui-v*`
  tag push.
- **Lockstep companion** in `mnemonic-gui` (branch
  `manual-gui-help-icons`): URL helper module, per-subcommand /
  per-Dropdown / per-NodeValueComposite `?` button rendering,
  egui_kittest cell pinning the click → `OpenUrl` command path,
  and a `manual_anchor_coverage` Rust test asserting every
  schema-derived URL fragment resolves in the rendered HTML.

### Pinned upstream tags

- `mnemonic-toolkit-v0.13.0` — `mnemonic` CLI
- `descriptor-mnemonic-md-cli-v0.5.0` — `md` CLI
- `ms-cli-v0.2.1` — `ms` CLI
- `mk-cli-v0.3.1` — `mk` CLI
- `mnemonic-gui-v0.3.0` — the GUI itself

(See `docs/manual-gui/pinned-upstream.toml` for the
machine-readable form.)

### Chapter coverage

| Range | Coverage |
|---|---|
| `00-frontmatter` + `00-disclaimer` | Front-matter; secret-class disclaimer |
| `10-foundations/` (4 files) | What the GUI is; relation to the four CLIs; bundle/card/slot mental model; secret-handling threat model |
| `20-install/` (3 files) | Linux / macOS / Windows install + wgpu/egui graphics-stack notes |
| `30-tour/` (3 files) | First-launch walkthrough; **Run** + output-panel; help-icons + deep-links |
| `40-mnemonic/` (10 subcommand chapters + overview) | `mnemonic` tab: bundle, verify-bundle, convert, export-wallet, derive-child, final-word, seed-xor-split/combine, slip39-split/combine |
| `50-md/` (8 subcommand chapters + overview) | `md` tab: inspect, encode, decode, verify, bytecode, vectors, compile, address |
| `60-ms/` (5 subcommand chapters + overview) | `ms` tab: inspect, encode, decode, verify, vectors |
| `70-mk/` (5 subcommand chapters + overview) | `mk` tab: inspect, encode, decode, verify, vectors |
| `80-troubleshooting/` (4 files) | Binary-missing + launch issues; form-fill + output errors; secrets + OS hygiene |
| `90-appendices/` (5 files) | Glossary; alphabetical flag index; Dropdown/NodeValueComposite/TaggedOrIndexed reference; release history; bidirectional `\index{}` table |

### What's NOT in scope (v1.1 deferrals)

Tracked in `design/FOLLOWUPS.md` at this repo and at the
`mnemonic-gui` repo's `FOLLOWUPS.md`:

- `gui-manual-cross-refs-to-cli-manual` — bidirectional links
  between this manual and the CLI manual where concepts overlap
  (currently one-way: this manual references the CLI manual but
  not vice versa).
- `cli-manual-html-target` — HTML render of the CLI manual to
  match this manual's pipeline; only PDF + Markdown today.
- `gui-manual-localization` — non-English translations.
- `gui-help-icon-per-flag-affordance` — per-flag `?` buttons (in
  addition to the existing per-subcommand / per-Dropdown /
  per-NodeValueComposite / per-repeating-field icons).
- `gui-manual-base-url-runtime-override` — `--manual-base-url`
  runtime flag if the build-time `MNEMONIC_GUI_MANUAL_BASE_URL`
  env-var override proves insufficient.
- `mk-vectors-pretty-out-help-mismatch` — upstream `mk-cli`
  help-text claim that `--pretty` is ignored under `--out`
  (source actually honors it; lockstep fix needed across mk-cli
  source + mnemonic-gui schema + this manual's note).

### Reviewer-loop record

Ten reviewer-locked batches under M-P2.4 (40-mnemonic 5
sub-batches; 50-md 3 sub-batches; 60-ms 1 sub-batch; 70-mk 1
sub-batch; 80-troubleshooting 1 sub-batch; 90-appendices 1
sub-batch) plus M-P0/M-P1/M-P2.5/P3 reviewer passes. R0
ITERATE → fold → R1 LOCK on every batch except where R0
returned LOCK on nits-only. Drift catches across the cycle
included the `ms-encode-lang` → `ms-encode-language` anchor
rewire, the `mk-cli` false `conflicts_with` tri-cite drift, the
fabricated `winit-wayland-masked-input` FOLLOWUP citation, the
appendix flag-index fabrication catch (rewritten from schema
source), and the gh-pages publish-path-vs-URL-helper mismatch.

### Companion PRs

- Track M (this repo): see PR opened against `master` from
  branch `manual-gui-v1`.
- Track G (`bg002h/mnemonic-gui`): see PR opened against
  `master` from branch `manual-gui-help-icons`. **Both PRs MUST
  merge in lockstep** per the cycle's
  `[[feedback-manual-gui-lockstep]]` mirror invariant.
