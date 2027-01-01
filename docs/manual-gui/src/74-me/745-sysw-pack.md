# `me sysw-pack` {#me-sysw-pack}

Build the system-wide container the SeedHammer II engraves from: a `tx:` record (from `mt encode --qr`) becomes QR plates, and `mt1` strings (from `mt encode`) become transaction text plates. The form runs `me sysw pack`.

In the subcommand selector the form is titled **Sysw pack (records -> SeedHammer II blob)**.

> **GUI form:** see [GUI Forms › me › sysw-pack](#gui-form-me-sysw-pack).

## Outline {#me-sysw-pack-outline}

- [`--allow-argv-secret`](#me-sysw-pack-allow-argv-secret) — Proceed even though a secret or bearer record was passed on argv, if it is written exactly as `sysw pack` takes it and given on its own, not as an option's value (ruling 2026-08-26)
- [`--allow-weak`](#me-sysw-pack-allow-weak) — Accepted and ignored
- [`--allow-world-readable`](#me-sysw-pack-allow-world-readable) — Proceed even though stdout is a world-readable file (F-244)
- [`--as`](#me-sysw-pack-as) — How a wallet DESCRIPTOR is packed
- [`--expect`](#me-sysw-pack-expect) — Refuse unless the container holds every kind listed here — comma-separated: descriptor, cosigner, transaction, mnemonic, secret
- [`--in`](#me-sysw-pack-in) — Read newline-separated records from this file instead of argv
- [`--iterations`](#me-sysw-pack-iterations) — PBKDF2 rounds
- [`--no-now`](#me-sysw-pack-no-now) — Never append the pack time, even when a `key:`/`hash:` record is present
- [`--no-passphrase`](#me-sysw-pack-no-passphrase) — No passphrase — the plaintext variant
- [`--now`](#me-sysw-pack-now) — Append the pack time as a trailing `now:` record to THIS payload even though it holds no `key:`/`hash:` record
- [`--out`](#me-sysw-pack-out) — Write the blob here instead of stdout
- [`--pack-preimage`](#me-sysw-pack-pack-preimage) — Admit a hashlock PREIMAGE into this payload: an ms1 kind-0x03 plate string, or a `phrase:` record carrying a hashlock phrase and its method
- [`--parent`](#me-sysw-pack-parent) — The transaction that made a pay-to-anchor output which a payment here spends: a file with its raw hex, signed or not
- [`--passphrase-words`](#me-sysw-pack-passphrase-words) — Generate a passphrase of N words (2..=24)
- [`--passphrase-exact`](#me-sysw-pack-passphrase-exact) — keep a space at an end of a `pass:` record
- [`--phrase-looks-like-digest-ok`](#me-sysw-pack-phrase-looks-like-digest-ok) — Confirm a `phrase:` record whose phrase LOOKS LIKE a digest in hex (F-677, the same flag as `ms hashlock`'s F-539)
- [`--region`](#me-sysw-pack-region) — Pad the container out to a full `REGION_LEN` image, ready to write at `0x10D00000`

## `--allow-argv-secret` {#me-sysw-pack-allow-argv-secret}

Checkbox. Proceed even though a secret or bearer record was passed on argv, if it is written exactly as `sysw pack` takes it and given on its own, not as an option's value (ruling 2026-08-26). **Not shown in the form.** The form never shows this flag. It would put a secret on the command line, which the GUI never does: the input goes on the child's stdin instead.

## `--allow-weak` {#me-sysw-pack-allow-weak}

Checkbox. Accepted and ignored. `me` warns rather than refusing (spec §13 D3); kept so existing invocations keep working.

## `--allow-world-readable` {#me-sysw-pack-allow-world-readable}

Checkbox. Proceed even though stdout is a world-readable file (F-244).

## `--as` {#me-sysw-pack-as}

Dropdown: `descriptor`, `md1`. How a wallet DESCRIPTOR is packed. Required whenever the input is a descriptor; there is no default and no fallback.

### Outline {#me-sysw-pack-as-outline}

- [`descriptor`]{#me-sysw-pack-as-descriptor} — The wallet descriptor as text.
- [`md1`]{#me-sysw-pack-as-md1} — The wallet policy in md1 form.

## `--expect` {#me-sysw-pack-expect}

Text field. Refuse unless the container holds every kind listed here — comma-separated: descriptor, cosigner, transaction, mnemonic, secret.

## `--in` {#me-sysw-pack-in}

Path field with a **Browse…** button (an open-file dialog). Read newline-separated records from this file instead of argv.

## `--iterations` {#me-sysw-pack-iterations}

Number field. A whole number; `me` takes 100000 to 2000000 and refuses any other (exit 64). PBKDF2 rounds. The CLI's default is `100000`.

## `--no-now` {#me-sysw-pack-no-now}

Checkbox. Never append the pack time, even when a `key:`/`hash:` record is present. A fixture whose output must be a pure function of its inputs passes this.

## `--no-passphrase` {#me-sysw-pack-no-passphrase}

Checkbox. No passphrase — the plaintext variant.

## `--now` {#me-sysw-pack-now}

Checkbox. Append the pack time as a trailing `now:` record to THIS payload even though it holds no `key:`/`hash:` record. By default `pack` appends `now:<hex of unix seconds>` as the LAST record only when the records include a composer-only record (`key:` or `hash:`) and no `now:` of their own, so a Wallet Policy build gets a lower bound on the present beside a time lock (SPEC_wallet_policy_composer.md §6a) while every other p.

## `--out` {#me-sysw-pack-out}

Path field with a **Browse…** button (a save-file dialog). Write the blob here instead of stdout. The form marks it `(required)`. Binary output goes to a file, never to the output pane.

## `--pack-preimage` {#me-sysw-pack-pack-preimage}

Checkbox. Admit a hashlock PREIMAGE into this payload: an ms1 kind-0x03 plate string, or a `phrase:` record carrying a hashlock phrase and its method.

## `--parent` {#me-sysw-pack-parent}

Path field with a **Browse…** button (an open-file dialog), repeating. The transaction that made a pay-to-anchor output which a payment here spends: a file with its raw hex, signed or not. Repeatable. No plate is cut from it.

## `--passphrase-words` {#me-sysw-pack-passphrase-words}

Number field. A whole number, at least 0 and at most 4294967295. Generate a passphrase of N words (2..=24).

## `--passphrase-exact` {#me-sysw-pack-passphrase-exact}

Checkbox. This is about a wallet's passphrase inside a `pass:` record (its
bytes as lowercase hex), not about the passphrase that seals the payload.
Tick it only when a space at the start or end is really part of that
passphrase. Without it such a record is refused (exit 8): nobody can see the
space on paper or on a screen, and the passphrase without it opens another
wallet. A passphrase outside 1 to 100 printable ASCII characters is refused
with or without this box. The box is never saved.

## `--phrase-looks-like-digest-ok` {#me-sysw-pack-phrase-looks-like-digest-ok}

Checkbox. Confirm a `phrase:` record whose phrase LOOKS LIKE a digest in hex (F-677, the same flag as `ms hashlock`'s F-539).

## `--region` {#me-sysw-pack-region}

Checkbox. Pad the container out to a full `REGION_LEN` image, ready to write at `0x10D00000`.

## The stdin field

This verb reads its main input on stdin, and that input is secret or bearer text, so the form has one multi-line field that shows what you type (a row marked `[ stdin field ]` in the render) instead of a flag row. What you type or paste there is sent on the child's standard input and never on the command line, and it is never saved. One trailing line end is dropped; a second one is refused. While the field holds text, `--in` is greyed out, because the CLI would read the `--in` file and ignore what you typed. Off Linux the field is disabled and says to give the file in `--in`. As for any secret field, the run-confirm question appears before **Run**. See [Secret handling](#secret-channels).

## The generated passphrase

If a record is secret and you leave `--no-passphrase` off, this verb generates a passphrase and prints it once on stderr. Otherwise it generates none. The form always shows stderr for this verb (it is never hidden) with a write-it-down note: if one was generated, write the passphrase down now and store it apart from the machine. Nothing in the pane is saved, and **Copy** asks first.
