# `mnemonic verify-nonce` {#mnemonic-verify-nonce}

**Check a signing device's nonces.** Load a fresh **test seed** into a
hardware signer, have it sign a PSBT, and give `verify-nonce` the same
test seed, the PSBT you gave the device and what the device returned.
For every signature made by a key of that seed, it recomputes the
nonce the device should have used (RFC 6979 for ECDSA, with or without
low-R grinding; BIP 340 with all-zero auxiliary data for taproot) and
compares it with the nonce in the signature.
\index{mnemonic verify-nonce}

**Use a test seed, never your real one.** The command needs the seed's
private keys to recompute the nonces, and its whole point is to be run
on a seed you can afford to expose. Nothing is broadcast and no key
leaves the machine.

A pass shows that this device, for this seed and this PSBT, produced
the deterministic nonce its scheme prescribes: it did not choose a
nonce that leaks the key. It cannot show what the device does with
other seeds or other transactions, nor rule out a device that behaves
only when it is being tested. An ECDSA signature with any other nonce,
a random one included, is a *mismatch*: that is exactly the channel a
malicious device would use to leak the key. A taproot signature made
with random BIP 340 auxiliary data (which BIP 340 recommends) is
*unverifiable*: nothing outside the device can predict its nonce, so it
can be neither passed nor failed.

Exit codes add up: 0 all signatures match and the device changed
nothing unexpected; 1 a mismatch (an ECDSA nonce that is not the
expected one, a sighash you did not request, a signature on a taproot
path the PSBT did not ask for); 2 an invalid signature or a PSBT the
device changed in a way it may not, or no signature from the seed at all (the message names each missing key and how to get it); 4 something could not be verified
(a random-aux taproot signature, a seed key the PSBT asks to sign left
unsigned while another was checked, a weaker check without `--unsigned-psbt`, a field the device
added, or a final stack whose script shape the command cannot check,
note `unsupported-script-shape`); 8 a refused input such as a secret on argv; 32 an I/O
error; 64 a usage error. The full table, the verdicts and
the JSON shape are in the CLI manual's `mnemonic verify-nonce` section.

> **GUI form:** see [GUI Forms › mnemonic › verify-nonce](#gui-form-mnemonic-verify-nonce).
>
> **Output:** the output pane masks this verb's stdout, when `--show-nonce` is given, until you tick **reveal** (see [Masked output](#secret-output-masking)); **Clear result** drops it.

## Outline {#mnemonic-verify-nonce-outline}

- [`--from`](#mnemonic-verify-nonce-from) — the test seed
- [`--input`](#mnemonic-verify-nonce-input) — check only these inputs
- [`--json`](#mnemonic-verify-nonce-json) — emit one JSON object
- [`--language`](#mnemonic-verify-nonce-language) — BIP-39 wordlist language
- [`--no-explain`](#mnemonic-verify-nonce-no-explain) — leave out the nonce-type explanations
- [`--origin-path`](#mnemonic-verify-nonce-origin-path) — a key path the PSBT does not record
- [`--passphrase`](#mnemonic-verify-nonce-passphrase) — BIP-39 passphrase
- [`--passphrase-stdin`](#mnemonic-verify-nonce-passphrase-stdin) — read the passphrase from stdin
- [`--psbt`](#mnemonic-verify-nonce-psbt) — the PSBT the device returned
- [`--show-nonce`](#mnemonic-verify-nonce-show-nonce) — also print the nonce scalars
- [`--signed-tx`](#mnemonic-verify-nonce-signed-tx) — the signed transaction the device returned
- [`--unsigned-psbt`](#mnemonic-verify-nonce-unsigned-psbt) — the PSBT you gave the device
- [`--variant`](#mnemonic-verify-nonce-variant) — the expected nonce scheme

## `--from` {#mnemonic-verify-nonce-from}

For an ms1 seed use the protected input field or an environment reference.
Never paste the card into a shell command. If the CLI warns about command
history, check the input channel before continuing.

The test seed, in the same forms as `restore`: `phrase=`, `entropy=`,
`ms1=` or `seedqr=`. In a GUI field type the value (the field shows
what you type, the value is never saved and goes to `mnemonic` over a private
channel on Linux) or `@env:VAR`, read by the GUI; `-` is refused (the
GUI has no stdin of its own to forward). On the command line `-` reads stdin and a
literal secret on argv is refused (exit 8).

## `--input` {#mnemonic-verify-nonce-input}

Check only this input (repeatable). An index past the last input is an
error.

## `--json` {#mnemonic-verify-nonce-json}

Boolean flag. Emit one JSON object instead of the text report; its
`exit_code` equals the process exit status.

## `--language` {#mnemonic-verify-nonce-language}

The BIP-39 wordlist language for `phrase=` and `seedqr=` (default
English). The GUI renders this as a Dropdown widget.

### Outline {#mnemonic-verify-nonce-language-outline}

- [`english`](#mnemonic-verify-nonce-language-english)
- [`simplifiedchinese`](#mnemonic-verify-nonce-language-simplifiedchinese)
- [`traditionalchinese`](#mnemonic-verify-nonce-language-traditionalchinese)
- [`czech`](#mnemonic-verify-nonce-language-czech)
- [`french`](#mnemonic-verify-nonce-language-french)
- [`italian`](#mnemonic-verify-nonce-language-italian)
- [`japanese`](#mnemonic-verify-nonce-language-japanese)
- [`korean`](#mnemonic-verify-nonce-language-korean)
- [`portuguese`](#mnemonic-verify-nonce-language-portuguese)
- [`spanish`](#mnemonic-verify-nonce-language-spanish)
- [`(none)`](#mnemonic-verify-nonce-language-)

### `english` {#mnemonic-verify-nonce-language-english}

BIP-39 wordlist.

### `simplifiedchinese` {#mnemonic-verify-nonce-language-simplifiedchinese}

BIP-39 wordlist.

### `traditionalchinese` {#mnemonic-verify-nonce-language-traditionalchinese}

BIP-39 wordlist.

### `czech` {#mnemonic-verify-nonce-language-czech}

BIP-39 wordlist.

### `french` {#mnemonic-verify-nonce-language-french}

BIP-39 wordlist.

### `italian` {#mnemonic-verify-nonce-language-italian}

BIP-39 wordlist.

### `japanese` {#mnemonic-verify-nonce-language-japanese}

BIP-39 wordlist.

### `korean` {#mnemonic-verify-nonce-language-korean}

BIP-39 wordlist.

### `portuguese` {#mnemonic-verify-nonce-language-portuguese}

BIP-39 wordlist.

### `spanish` {#mnemonic-verify-nonce-language-spanish}

BIP-39 wordlist.

### `(none)` {#mnemonic-verify-nonce-language-}

The preset of a new form: no `--language` is sent, and the program uses
its default, `english`, unless the input names a language itself. A form
that an earlier version saved still holds `english`: set it to `(none)`
once.

## `--no-explain` {#mnemonic-verify-nonce-no-explain}

Boolean flag. Leave out the closing explanation of the nonce types.

## `--origin-path` {#mnemonic-verify-nonce-origin-path}

The master-to-key path of a seed key the PSBT carries no derivation
record for. A bare `PATH` is tried on every input; `@i=PATH` on input
`i` only. Repeatable.

## `--passphrase` {#mnemonic-verify-nonce-passphrase}

The test seed's BIP-39 passphrase. `-` reads it from stdin; `@env:VAR`
from an environment variable. In a GUI field type it or use `@env:VAR`;
`-` is refused.

## `--passphrase-stdin` {#mnemonic-verify-nonce-passphrase-stdin}

Boolean flag. Read the passphrase from stdin. Conflicts with
`--passphrase`.

## `--psbt` {#mnemonic-verify-nonce-psbt}

The PSBT the device returned: BIP 174 version 0, binary or base64; `-`
reads stdin. Exactly one of `--psbt` and `--signed-tx` is required.

## `--show-nonce` {#mnemonic-verify-nonce-show-nonce}

Boolean flag. Also print the nonce scalars. A nonce together with its
signature reveals the private key, so stderr then carries a
private-key-material advisory. Use it only with a test seed.

## `--signed-tx` {#mnemonic-verify-nonce-signed-tx}

The signed transaction the device returned, as hex; its scriptSigs
and witnesses are the signatures checked. Needs `--unsigned-psbt`.

## `--unsigned-psbt` {#mnemonic-verify-nonce-unsigned-psbt}

The PSBT you gave the device. Every expectation (amounts, scripts,
derivation records, the requested sighash) comes from it. Required
with `--signed-tx`. Without it the check relies on what the device
returned and cannot exit 0.

## `--variant` {#mnemonic-verify-nonce-variant}

The expected nonce scheme: `auto` (default), `rfc6979`,
`rfc6979-low-r` or `bip340-zero-aux`. `auto` infers the ECDSA variant
from the signatures that can tell the two apart and prints it; pin
that value on later runs of the same device. The GUI renders this as a
Dropdown widget.

### Outline {#mnemonic-verify-nonce-variant-outline}

- [`auto`](#mnemonic-verify-nonce-variant-auto)
- [`rfc6979`](#mnemonic-verify-nonce-variant-rfc6979)
- [`rfc6979-low-r`](#mnemonic-verify-nonce-variant-rfc6979-low-r)
- [`bip340-zero-aux`](#mnemonic-verify-nonce-variant-bip340-zero-aux)

### `auto` {#mnemonic-verify-nonce-variant-auto}

The default. Infers the ECDSA variant from the signatures that can tell the two apart and prints it.

### `rfc6979` {#mnemonic-verify-nonce-variant-rfc6979}

ECDSA with the RFC 6979 nonce, no low-R grinding.

### `rfc6979-low-r` {#mnemonic-verify-nonce-variant-rfc6979-low-r}

ECDSA with the RFC 6979 nonce and low-R grinding.

### `bip340-zero-aux` {#mnemonic-verify-nonce-variant-bip340-zero-aux}

Taproot: BIP 340 with all-zero auxiliary data.

## Worked example — check a device's signatures

1. Load a fresh test seed into the device and make a PSBT that spends
   from one of its addresses.
2. Keep a copy of that PSBT, have the device sign it, and save what it
   returns.
3. In the form, put `phrase=` plus the test phrase (or
   `phrase=@env:VAR`) in `--from`, the path of the PSBT you gave the
   device in `--unsigned-psbt` and the path of what it returned in
   `--psbt`, then click Run. On the command line: `mnemonic
   verify-nonce --from phrase=- --unsigned-psbt given.psbt --psbt
   signed.psbt`, typing the test phrase on stdin.

Each signature gets a block naming its input, key, expected and
observed nonce and a verdict. Then come the variant line (the variant
`auto` inferred, to pin on later runs), any notes, and a summary line. Exit 0 means every signature from the seed
matched and the device changed nothing it should not have.
