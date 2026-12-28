# BIP-39 passphrase vs BIP-38 passphrase

Two unrelated standards both call their additional secret a
"passphrase," and they do *very* different things. Confusing them
costs funds. Toolkit v0.8 made the distinction explicit by splitting
them into two separate CLI flags.

## The two standards

| Standard | What the passphrase protects | KDF | Composes with |
|---|---|---|---|
| **BIP-39** | The seed-derivation step | PBKDF2-HMAC-SHA-512, 2048 iterations | a 12-/24-word mnemonic |
| **BIP-38** | A single-key WIF | Scrypt (memory-hard) | one privkey at a time, not a wallet |

A BIP-39 passphrase becomes part of the wallet's identity: with one
phrase + one passphrase you have one wallet; with the same phrase +
a different passphrase you have a different wallet. There's no way
to test a passphrase without trying it.

A BIP-38 passphrase is encryption-at-rest for one private key. The
encrypted form (`6P...`) is decryptable only with the right
passphrase. The encrypted form holds a check value, so a wrong
passphrase is refused and no key is shown.

## The toolkit v0.8 BREAKING change

In toolkit v0.7, `mnemonic convert --passphrase` covered both
purposes. On a `(phrase, xpub)` edge it fed BIP-39 PBKDF2; on a
`(wif, bip38)` edge it fed BIP-38 Scrypt. On a *composite* edge
like `(phrase, bip38)` (encrypt the BIP-39-derived WIF with BIP-38
Scrypt), the same flag was reused for both KDFs — operationally
ambiguous.

v0.8 split the two:

Use Bash or Zsh. Replace placeholders first. The shell parses the entire
child shell before asking for input. Enter a value only at its named prompt.
If you see an error or a shell prompt, stop.

```sh
(
printf 'Enter BIP39_PASS: ' >&2
IFS= read -rs BIP39_PASS || exit 1
printf '\n' >&2
export BIP39_PASS
printf 'Enter BIP38_PASS: ' >&2
IFS= read -rs BIP38_PASS || exit 1
printf '\n' >&2
export BIP38_PASS
mnemonic convert \
    --from phrase=- \
    --to bip38 \
    --path "m/84'/0'/0'/0/0" \
    --passphrase @env:BIP39_PASS \
    --bip38-passphrase @env:BIP38_PASS
)
```

The subshell discards the exported values when it exits.

The command asks for the phrase (`Enter seed input; finish with EOF on a new line.`): type it, press Enter, then Ctrl-D (on Windows, Ctrl-Z then Enter). What you type is shown, so you can check it; it does not enter your shell history.

(The phrase comes on stdin and both passphrases from the environment:
`mnemonic` refuses a phrase or passphrase typed on the command line,
exit 8. See [Secret material on argv is REFUSED](#argv-refusal).)

The two arguments are now independent. On a composite
`(seedqr|phrase|entropy) → bip38` edge, `--bip38-passphrase` is
**required**: `--passphrase` feeds only the BIP-39 PBKDF2 leg, so an
unset `--bip38-passphrase` is **refused** rather than silently
encrypting the BIP-38 layer with the empty passphrase. To deliberately
use an empty BIP-38 passphrase, pass `--bip38-passphrase ""` explicitly.
On direct `(wif, bip38)` and `(bip38, wif)` edges, `--bip38-passphrase`
falls back to `--passphrase` if the dedicated flag is absent.

| Edge | `--passphrase` | `--bip38-passphrase` |
|---|---|---|
| `(phrase, ms1)` | unused, with a warning: an ms1 card never holds the passphrase, so keep it separately | unused |
| `(wif, bip38)` direct | falls through to BIP-38 if `--bip38-passphrase` unset | BIP-38 |
| `(phrase, bip38)` composite | BIP-39 | BIP-38 (independent; **REFUSED if unset**; `--bip38-passphrase ""` for an explicit empty passphrase) |
| `(entropy, bip38)` composite | BIP-39 (the entropy becomes a phrase) | BIP-38 (**REFUSED if unset**; `--bip38-passphrase ""` for an explicit empty passphrase) |
| `(seedqr, bip38)` composite | BIP-39 (seedqr decodes to a phrase) | BIP-38 (**REFUSED if unset**; `--bip38-passphrase ""` for an explicit empty passphrase) |

## NULL-byte passphrase edge case

BIP-38 V3 (the encrypted-private-key spec) explicitly allows
passphrases containing `U+0000` (NULL). POSIX argv cannot carry
NULL bytes (the C runtime's argv parser terminates each argument
at NULL). So passing a NULL-byte passphrase via `--passphrase` or
`--bip38-passphrase` is impossible.

v0.8 added `--passphrase-stdin` to close this gap:

Use Bash or Zsh. Replace placeholders first. The shell parses the entire
subshell before asking for input. Enter a value only at its named prompt.
If you see an error or a shell prompt, stop.

```sh
(
printf 'Enter WIF: ' >&2
IFS= read -rs WIF || exit 1
printf '\n' >&2
export WIF
printf '\x00secret' | mnemonic convert \
  --from wif=@env:WIF \
  --to bip38 \
  --passphrase-stdin
)
```

The subshell discards the exported values when it exits.

(stdin carries the passphrase here, so the WIF comes from the
environment with `@env:`. `\x00secret` is a demonstration value. For your own passphrase leave out `printf '\x00secret' |`: the command asks `Enter passphrase:` and does not show what you type.)

The flag tells the binary to read `--passphrase`'s value from stdin
(raw, no newline-stripping, no UTF-8 normalisation), preserving
NULL bytes. Mutually exclusive with `--passphrase`.

This was driven by the v0.7.1 BIP-38 test-vector audit cycle, which
exposed a third-party test vector (BIP-38 V3 NULL-byte passphrase)
that the toolkit could not reproduce because of the argv NULL
limitation. v0.8 fixed it.

## Practical recommendations

- **Use a BIP-39 passphrase only if you understand its
  always-mandatory nature.** Forgetting the passphrase loses the
  wallet, and there's no way to check "is this the right one?"
  short of trying to derive an address you've previously used.
- **Use a BIP-38 passphrase for one-off-key paper wallets, never
  for HD wallet backup.** BIP-38 was designed for "import this one
  WIF into your wallet"; HD wallets and the m-format constellation are for
  multi-key setups.
- **If your software offers "extra word" or "13th word" prompts,
  it is offering BIP-39 passphrase mode.** This is *not* BIP-38.
  Knowing which standard you're invoking is non-negotiable for
  recovery.
