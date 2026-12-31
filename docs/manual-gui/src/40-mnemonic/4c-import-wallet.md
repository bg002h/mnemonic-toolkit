# `mnemonic import-wallet` {#mnemonic-import-wallet}

Import a third-party watch-only wallet blob — BSMS Round-2 (BIP-129)
or Bitcoin Core `listdescriptors` JSON — into an m-format bundle.
The companion to [`mnemonic export-wallet`](#mnemonic-export-wallet):
where export TRANSLATES the bundle's public material into a foreign
format, import INGESTS that foreign format and reconstructs the
equivalent bundle. The round-trip discipline gates byte-exact vs
semantic-only equivalence (see the CLI manual chapter on
[foreign wallet formats](#foreign-wallet-formats) for the format
taxonomy).

Nine source formats are read (see `--format` below). They
are watch-only by construction; the resulting bundle's cosigners
carry no secret material unless the user re-attaches a seed via
the `--ms1` / `--slot @N.phrase=` overlay flags. Bitcoin Core blobs
that carry `xprv` extended private keys are refused with a stderr
pointer.

> **GUI form:** see [GUI Forms › mnemonic › import-wallet](#gui-form-mnemonic-import-wallet).
>
> **Output:** the output pane masks this verb's stdout, when `--ms1` or a `--slot` is given, until you tick **reveal** (see [Masked output](#secret-output-masking)); **Clear result** drops it.

## Outline {#mnemonic-import-wallet-outline}

- [`--blob`](#mnemonic-import-wallet-blob) — path to the third-party wallet blob (required; `-` reads stdin)
- [`--format`](#mnemonic-import-wallet-format) — format override (9 values); auto-detected via sniff if absent
- [`--select-descriptor`](#mnemonic-import-wallet-select-descriptor) — which wallet of a file with several
- [`--ms1`](#mnemonic-import-wallet-ms1) — repeating seed-overlay flag (positional cosigner-index)
- [`--slot`](#mnemonic-import-wallet-slot) — per-slot seed-overlay flag (`@N.phrase=<value>` form only)
- [`--json`](#mnemonic-import-wallet-json) — emit JSON envelope on stdout instead of engraving cards
- [`--bsms-encryption-token`](#mnemonic-import-wallet-bsms-encryption-token) — BIP-129 §Encryption decrypt token (repeatable)
- [`--bsms-round1`](#mnemonic-import-wallet-bsms-round1) — BIP-129 Round-1 key record for BIP-322 verify (repeating)
- [`--bsms-verify-strict`](#mnemonic-import-wallet-bsms-verify-strict) — make Round-1 SIG verify failures fatal
- [`--decrypt-password`](#mnemonic-import-wallet-decrypt-password) — Electrum BIE1 storage password (inline)
- [`--decrypt-password-file`](#mnemonic-import-wallet-decrypt-password-file) — read the BIE1 password from a file
- [`--decrypt-password-stdin`](#mnemonic-import-wallet-decrypt-password-stdin) — read the BIE1 password from stdin
- [`--network`](#mnemonic-import-wallet-network) — the imported wallet's network (no preset: choose one)

## `--blob` {#mnemonic-import-wallet-blob}

The path to the third-party wallet blob. Required. Two value
shapes:

- A filesystem path — the GUI renders this as a FilePath widget
  with a file-picker button. The picker filters to extensions
  `.json` / `.txt` / `.bsms` by default; "All Files" toggles the
  filter off.
- The literal `-` — reads the blob from the spawned subprocess's
  stdin. The schema sets `stdio_sentinel: true` for this flag.

The blob's content is NOT secret-class on its own — both source
formats are watch-only. The GUI does not redact `--blob <path>` in
the run-confirm modal.

## `--format` {#mnemonic-import-wallet-format}

The source format. Optional for the auto-sniffable formats; required
for `descriptor` (never auto-sniffed). Without `--format`, the toolkit
auto-detects via sniff (SPEC §6): BSMS blobs begin with the literal
prefix `BSMS 1.0\n`; Bitcoin Core blobs are JSON objects with a
`descriptors: [...]` array; the hardware-wallet exports
(`coldcard` / `coldcard-multisig` / `electrum` / `jade` / `sparrow` /
`specter`) sniff by their characteristic JSON / text shapes. The GUI
renders this flag as a Dropdown with a `?` help-icon. It starts empty
(`(none)`): no format is preset, so the tool sniffs. Nine formats and
`(none)`:

### Outline {#mnemonic-import-wallet-format-outline}

- [`(none)`](#mnemonic-import-wallet-format-)
- [`bitcoin-core`](#mnemonic-import-wallet-format-bitcoin-core)
- [`bsms`](#mnemonic-import-wallet-format-bsms)
- [`coldcard`](#mnemonic-import-wallet-format-coldcard)
- [`coldcard-multisig`](#mnemonic-import-wallet-format-coldcard-multisig)
- [`descriptor`](#mnemonic-import-wallet-format-descriptor)
- [`electrum`](#mnemonic-import-wallet-format-electrum)
- [`jade`](#mnemonic-import-wallet-format-jade)
- [`sparrow`](#mnemonic-import-wallet-format-sparrow)
- [`specter`](#mnemonic-import-wallet-format-specter)

### `(none)` {#mnemonic-import-wallet-format-}

No format sent: what the form starts with. The tool sniffs the blob.

### `bsms` {#mnemonic-import-wallet-format-bsms}

BSMS Round-2 per BIP-129. Two accepted wire shapes: a lenient
2-line excerpt (`BSMS 1.0\n<descriptor>#<checksum>`) and the full
6-line shape (additionally carrying token, derivation_path,
first_address, signature). The 2-line shape emits a stderr WARNING
about reduced form. See [BSMS Round-2](#bsms-round-2) in the CLI
manual for full normative grammar.

### `bitcoin-core` {#mnemonic-import-wallet-format-bitcoin-core}

Bitcoin Core's `listdescriptors` RPC output: a JSON envelope of
the shape `{"wallet_name": ..., "descriptors": [...]}`. v0.26.0
accepts both the canonical wrapper shape and the bare-array shape
some older Core clients emit. Refuses `xprv`-bearing descriptors
(`listdescriptors true` output) with a stderr pointer; re-run
`bitcoin-cli listdescriptors` without the `true` argument to get
xpub-only output. See
[Bitcoin Core listdescriptors](#bitcoin-core-listdescriptors) in
the CLI manual.

### `coldcard` {#mnemonic-import-wallet-format-coldcard}

Coldcard generic JSON export (single-sig). Watch-only — xpub material
only.

### `coldcard-multisig` {#mnemonic-import-wallet-format-coldcard-multisig}

The Coldcard multisig text export (the `Name: / Policy: / Derivation:
/ Format:` text shape). Watch-only.

### `descriptor` {#mnemonic-import-wallet-format-descriptor}

(v0.58.0) Reads a watch-only descriptor from a text file, tolerating
leading `#`-comment lines + blank lines (so it accepts
[`export-wallet --format green`](#mnemonic-export-wallet-format-green) /
[`--format descriptor`](#mnemonic-export-wallet-format-descriptor)
output and any hand-written / foreign commented descriptor). Singlesig
**and** multisig; the BIP-380 checksum is validated if present
(tolerated if absent). `descriptor` is **explicit-only** — it is never
auto-sniffed (a bare descriptor is too generic), so `--format
descriptor` is required.

### `electrum` {#mnemonic-import-wallet-format-electrum}

Electrum's JSON wallet format. Watch-only material is imported; an
encrypted (`use_encryption=true`) wallet imports only the watch-only
fields with a stderr NOTICE. A BIE1 storage-encrypted wallet (a single
base64 blob) is decrypted first via the
[`--decrypt-password*`](#mnemonic-import-wallet-decrypt-password)
flags.

### `jade` {#mnemonic-import-wallet-format-jade}

Blockstream Jade export. Watch-only.

### `sparrow` {#mnemonic-import-wallet-format-sparrow}

Sparrow wallet JSON. Watch-only. For non-Taproot multisig the script
must match the wallet type and use every keystore exactly once. Plain
`multi` imports as `sortedmulti` with a warning. If the policy is more
complex, use the original descriptor in the descriptor format.

### `specter` {#mnemonic-import-wallet-format-specter}

Specter Desktop export. Watch-only. The file states the receive chain
`/0/*` alone; it is read as `/<0;1>/*`, with the change chain that Specter
adds itself, and a `note:` says so.

## `--select-descriptor` {#mnemonic-import-wallet-select-descriptor}

Which wallet of a file with several. Applies to Bitcoin Core blobs and
to Coldcard files; BSMS blobs coerce non-default values to `all` with a
stderr NOTICE.
At v0.49.0 the schema kind is free-form `Text` (default `all`), not
an enumerated dropdown — the toolkit accepts the union of an integer
index and the named tags, which does not fit a fixed dropdown, so
the GUI renders a single text field and CLI-side validation rejects
out-of-union values:

- `all` (default) — emit one bundle per descriptor entry in the
  input. Bundles are separated by a literal `\n;\n` line in the
  engraving-card output; the `--json` envelope is an array.
- `<N>` (integer index) — select the N-th descriptor entry.
- `active-receive` — filter to entries with
  `active: true, internal: false` (Core's external chain). Multiple
  matches emit multiple bundles; zero matches yields exit 2.
- `active-change` — filter to entries with
  `active: true, internal: true` (Core's internal / change chain).
  Same multi/zero handling.
- `bip44`, `bip49`, `bip84`, `bip86` — the wallet of that address type
  in a Coldcard file. A Coldcard file with more than one is refused
  (exit 2) until one is named; the refusal lists each with its path and
  first address.

The GUI renders this flag as a free-form text input, empty on
load, with `all` shown as dimmed placeholder (hint) text — leave
it empty to accept the default; typing replaces the hint. The
user types one of the named tags or an integer N. CLI-side validation rejects
invalid values with a clear error in the output pane.

## `--ms1` {#mnemonic-import-wallet-ms1}

Seed overlay (SPEC §8.3). Repeatable flag; positional cosigner-index
— the i-th `--ms1` applies to cosigner i. The toolkit derives the
xpub from the supplied entropy at the cosigner's blob-declared
origin path and asserts equality against the blob's xpub; mismatch
yields exit 1. Three value shapes are accepted: an inline
`ms1xxx...` string (canonical `ms1` HRP form), the `@env:<VAR>`
sentinel (resolved at clap-parse time via `std::env::var(VAR)`;
whole-value only; missing → exit 32 `EnvVarMissing`), and the
empty-string sentinel `""` (preserves v0.25.1 watch-only semantics;
stderr NOTICE; cosigner stays watch-only).

The GUI renders this as a Text widget with `repeatable: true` and
`secret: true`. The `secret: true` flag triggers the paste-warn
modal at paste time and opens the run-confirm modal before
subprocess spawn. The seed is never drawn in the Preview or the run-confirm modal, and on Linux it
never reaches argv either: each `--ms1` row goes to the toolkit
through the GUI's own environment variable (see
[Env-var seed channel](#iw-env-var-channel) below).

### Env-var seed channel {#iw-env-var-channel}

On Linux the GUI does this for you: a seed typed into a `--ms1` or
secret `--slot` row is placed in a variable of the child process
(`MNEMONIC_GUI_S0`, `MNEMONIC_GUI_S1`, …) and the toolkit is handed
`--ms1 @env:MNEMONIC_GUI_S0`, so the seed never appears on argv (see
[Secret channels](#secret-channels-linux)). You can also type
`@env:MY_VAR` into the row, with `MY_VAR` exported in the shell that
launched the GUI: the **GUI** then reads `MY_VAR` itself and sends its
value the same way. On macOS and Windows these rows are disabled: the GUI puts no secret
on argv on any OS (see [macOS and Windows](#secret-channels-other-os)).

## `--slot` {#mnemonic-import-wallet-slot}

Per-slot seed overlay via `--slot @<N>.phrase=<BIP-39 phrase>`.
Equivalent to `--ms1`: the phrase is converted to entropy and the
derived xpub at the cosigner's origin path is compared against the
blob's xpub. Mutually exclusive with `--ms1[N]` for the same N.
Accepts the `@env:VAR` sentinel for the phrase value.

In v0.26.0 only the `phrase` subkey is accepted on `import-wallet`;
other subkeys (`entropy`, `xpub`, etc.) are rejected. The GUI's
slot editor renders all subkeys; the **toolkit** (not the GUI)
rejects non-`phrase` subkeys at parse time and the error appears
in the output pane.

## `--json` {#mnemonic-import-wallet-json}

Emit a JSON envelope array on stdout (SPEC §7.4) instead of the
human-readable engraving-card summary. One envelope per emitted
bundle. Each envelope carries `bundle` (parse-side summary),
`source_format`, `roundtrip` (`byte_exact` / `semantic_match` /
`diff` / `status`), `bsms_audit?` (BSMS only), and
`source_metadata?` (Bitcoin Core only).

Under `--json`, the round-trip diff lives in the envelope's
`roundtrip.diff` field only — stderr is silent for the diff.
Default mode renders the diff to stderr.

The GUI renders this as a Boolean toggle. The output panel
auto-formats the JSON when this toggle is set.

## `--bsms-encryption-token` {#mnemonic-import-wallet-bsms-encryption-token}

(v0.31.0) BIP-129 §Encryption decrypt token. Reads a session TOKEN
from a path (or `-` for stdin); applies PBKDF2-SHA512 + AES-256-CTR +
HMAC-SHA256 per BIP-129. Combine with `--format bsms` to decrypt
encrypted Round-2 wallet shares, OR (v0.32.1) with `--bsms-round1` to
decrypt encrypted Round-1 key records. **(v0.32.2) repeatable**: a
SINGLE token is SHARED (decrypts every encrypted Round-1 record AND the
Round-2 blob); MULTIPLE tokens pair POSITIONALLY with `--bsms-round1`
records (the Nth token decrypts the Nth record). Token file contents:
lowercase ASCII hex (16 chars STANDARD, 32 chars EXTENDED). A MAC verify
failure → exit 1 (`BsmsMacMismatch`).

The GUI renders this as a Path widget with `repeating: true` and
`stdio_sentinel: true`. The token is BIP-129 key material; treat it as
secret-class operationally. When using `--bsms-encryption-token -` at a
command-line terminal, wait for the hidden-input prompt. If it warns that
typing will be visible, cancel before entering the token. Retry on a private offline terminal with hidden input. Otherwise enter
the token, press Enter and signal EOF.

## `--bsms-round1` {#mnemonic-import-wallet-bsms-round1}

(v0.27.0) BIP-129 Round-1 key record (Signer → Coordinator) for BIP-322
ECDSA signature verification. Repeating flag — one per record; each is
verified independently; verify state propagates to the `--json`
envelope's `bsms_round1_verifications` field. A standalone mode (no
`--blob`) emits a per-record verify envelope. (v0.32.1) the record file
may be plaintext (5-line `BSMS 1.0\n…`) OR an ENCRYPTED Round-1 wire
(hex `MAC || ciphertext`); encrypted records are auto-detected and
decrypted with `--bsms-encryption-token`. v0.27.0 accepts a file path
only (no stdin `-`).

With a wallet file as well, the run also compares the file with the records: a
record whose key is not in the wallet, a key with another origin than the signed
one, or a wallet key without a record is a warning and exit 4 (exit 1 under
`--bsms-verify-strict`). No record signs the rule of the wallet: a `note:` shows
it with the fingerprint of each key and the first address. Compare the rule, every
signer's whole key with its fingerprint, and the address with every other signer. A
fingerprint proves no key: a stranger can sign a record of a key of their own with
another signer's fingerprint in it.

The GUI renders this as a Path widget with `repeating: true`. When
`--bsms-round1` is supplied without `--blob`, `--blob` is no longer
required (the standalone Round-1 verify mode).

## `--bsms-verify-strict` {#mnemonic-import-wallet-bsms-verify-strict}

(v0.27.0) Make BIP-129 Round-1 SIG verification failures fatal. Without
this flag, verify mismatches emit a stderr NOTICE and proceed with
`signature_verified: false`. Requires `--bsms-round1` to be meaningful.
The GUI renders this as a Boolean toggle.

## `--decrypt-password` {#mnemonic-import-wallet-decrypt-password}

(v0.33.2) Password for an Electrum **BIE1** (user-password)
storage-encrypted wallet file. A storage-encrypted Electrum wallet is a
single base64 blob (decoded magic `BIE1`), NOT JSON; the toolkit
auto-detects it and decrypts it to the wallet JSON (ECIES) BEFORE
sniff/parse, then imports watch-only as usual. Only consumed when a
`BIE1` blob is detected; ignored (with a stderr notice) otherwise. A
wrong password → `decryption failed (wrong password or corrupted wallet
file)`: exit 1 when the file's HMAC does not verify (the password is
proven wrong, or the file altered), exit 2 when the HMAC verified but
the decryption after it failed (the file is damaged). Mutually exclusive with the other two `--decrypt-password*`
forms.

Schema-`secret: true`. The GUI renders this as a `SecretLineEdit`; any
non-empty value triggers the run-confirm modal. On Linux the GUI sends
the password privately (never on argv); on macOS and Windows the field is
disabled and its line points to `--decrypt-password-file`.

## `--decrypt-password-file` {#mnemonic-import-wallet-decrypt-password-file}

(v0.33.2) Read the BIE1 decryption password from a file (one trailing
newline stripped). The GUI renders this as a Path widget. The password
never appears on argv.

## `--decrypt-password-stdin` {#mnemonic-import-wallet-decrypt-password-stdin}

(v0.33.2) Read the BIE1 decryption password from stdin (NULL-byte
preserving). Cannot co-exist with any other stdin consumer
(`--blob=-`, `--bsms-encryption-token=-`). The GUI renders this as a
Boolean toggle (it routes the GUI's stdin to the subprocess).

## `--network` {#mnemonic-import-wallet-network}

The network of the imported wallet. The form presets none: Run stays
off with `Choose the network first.` until you choose one. (On the
command line, leaving the flag out means mainnet.) Nothing is
inferred from the blob. Every key of the blob (and a Coldcard file's
stated `chain`) must be of this network, so a testnet, signet or
regtest export is imported with that network picked; a contradiction is
refused (exit 8, nothing written). The GUI renders this flag as a
Dropdown with a `?` help-icon.

### Outline {#mnemonic-import-wallet-network-outline}

- [`mainnet`](#mnemonic-import-wallet-network-mainnet)
- [`testnet`](#mnemonic-import-wallet-network-testnet)
- [`signet`](#mnemonic-import-wallet-network-signet)
- [`regtest`](#mnemonic-import-wallet-network-regtest)

### `mainnet` {#mnemonic-import-wallet-network-mainnet}

Mainnet. A blob of test-network keys is refused.

### `testnet` {#mnemonic-import-wallet-network-testnet}

A testnet blob (test-network keys). See
[`mnemonic bundle --network testnet`](#mnemonic-bundle-network-testnet).

### `signet` {#mnemonic-import-wallet-network-signet}

A signet blob. Signet shares testnet's address params (`tb1…`).

### `regtest` {#mnemonic-import-wallet-network-regtest}

A regtest blob; addresses use the `bcrt1…` HRP.

## `--no-auto-repair` {#iw-no-auto-repair}

Global flag. Skips auto-fire repair on decode failures and
preserves the pre-v0.22 exit policy. The same flag is honored by
`convert`, `inspect`, and (v0.22.1+) `verify-bundle`. For
`import-wallet`, auto-fire applies to BCH-correctable `mk1` chunks
embedded in the descriptor's key sources.

## Worked example — BSMS Round-2 decay-32768 import {#iw-walkthrough-bsms}

1. **mnemonic** tab; pick **Import Wallet (watch-only)** from the
   subcommand combobox.
2. Click the **`--blob`** file-picker; navigate to the blob (e.g.,
   `/tmp/decay-32768.bsms`); confirm.
3. Leave `--format` unset (sniff will auto-detect BSMS from the
   `BSMS 1.0\n` prefix).
4. Leave `--select-descriptor` at default `all` (BSMS coerces to
   `all` anyway with a stderr NOTICE).
5. Optional: to re-attach the cosigner @0 seed, add a `--ms1` row
   with the cosigner's `ms1xxx...` value, OR add a `--slot
   @0.phrase=<words>` row with the BIP-39 phrase. On Linux the GUI
   keeps it off argv itself; you may also type `@env:MY_MS1_0` and
   export `MY_MS1_0=<ms1-value>` in the shell that launches the GUI.
6. Choose the blob's network in `--network` (Run waits for it).
   Leave `--json` unset for engraving-card stdout (recommended
   for visual inspection); toggle on for machine-readable output.
7. Click **Run**.
   - If a `--ms1` or secret-bearing `--slot` row is filled, the
     run-confirm modal opens. On Linux its argv shows only
     `--ms1 @env:MNEMONIC_GUI_S0`, and its **Secrets:** line names the
     channel; on macOS and Windows these rows are disabled. The
     seed is never drawn in the Preview or the run-confirm modal. Confirm.
   - Output panel renders the synthesized engraving cards (stdout)
     and the BSMS 2-line WARNING (stderr).

Screenshot: TODO post-v0.11.0-GUI tag.

## Worked example — Bitcoin Core listdescriptors active-receive {#iw-walkthrough-core}

Generate the blob (`bitcoin-cli listdescriptors > /tmp/core-export.json`
— *do not* pass `true`; toolkit refuses `xprv` descriptors), pick
it via the file-picker, set `--select-descriptor` to `active-receive`
to filter to the external chain, choose the wallet's network in
`--network`, toggle `--json` on, click **Run**
(no run-confirm modal — no secret-bearing flag). The output panel
renders a JSON envelope array with one entry per matched descriptor;
each carries `bundle`, `source_format: "bitcoin-core"`,
`source_metadata: {wallet_name, active, internal, range}`, and
`roundtrip: {byte_exact, semantic_match, diff, status: "ok"}`.

Screenshot: TODO post-v0.11.0-GUI tag.

## What to compare before you use the wallet {#iw-what-to-compare}

Nothing in a wallet file proves who made it. Whoever can change the file can put a
key of their own in it, beside the fingerprint of an honest signer. So the program
writes a `note:` on stderr. Read it there: the exit line stays `exit: 0 — done`. If
**show stderr** is off, tick it.

- A wallet of several keys: compare the rule, every whole key and the first
  address with every other signer.
- A wallet of one key: compare the whole key and the first address with what your
  own signing device or seed gives. The note is absent when you give the seed in
  `--ms1` or `--slot`: the program has then derived the key itself.
- A wallet of one key with a condition beside it, such as a wait or a hash:
  compare the rule and the first address with your own records too. The note stays
  when you give the seed, since a seed proves the key and not the rule.

## Refusals + advisories

The full refusal + advisory matrix lives in the CLI manual at
[`mnemonic import-wallet` refusals](#mnemonic-import-wallet). Key
GUI-relevant behaviors: on Linux a typed `--ms1` value never reaches
argv (the GUI sends it through its own environment variable); on
macOS and Windows the rows are disabled and nothing goes on argv (see
[§9.3](#iw-env-var-channel)). Bitcoin
Core round-trip DROPS the `timestamp` / `next` / `next_index`
wallet-state fields with a stderr NOTICE. BSMS round-trip DROPS
the audit envelope; the `--json` envelope preserves these verbatim
in `bsms_audit` for external re-attachment.

## See also

- [`mnemonic import-wallet` (CLI manual)](#mnemonic-import-wallet) —
  flag-by-flag reference + worked examples on the CLI side.
- [Foreign wallet formats (CLI manual)](#foreign-wallet-formats) —
  normative grammar for BSMS Round-2 and Bitcoin Core
  `listdescriptors`, plus the round-trip discipline + the
  not-yet-supported coverage matrix.
- [`mnemonic export-wallet`](#mnemonic-export-wallet) — the
  watch-only emit side (BSMS emitter is FOLLOWUP for v0.27+;
  Bitcoin Core emit ships v0.13.0+).
