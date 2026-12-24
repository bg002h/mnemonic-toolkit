# `mnemonic xpub-search address-of-seed` {#mnemonic-xpub-search-address-of-seed}

Find the wallet of one or more seeds from one or more addresses you
know it holds. The search covers the common derivation paths and, for
multisig, which key sits in which slot. On a match it prints the full
path of every matched address and the whole `mnemonic bundle` command
that mints that wallet. It writes no cards and changes nothing. The GUI
exposes this as one form under the **mnemonic** tab's subcommand
selector.
\index{mnemonic xpub-search address-of-seed}

**This mode takes seed material.** In the GUI, type the phrase (shown as you type,
sent over a private channel on Linux) or use `@env:VAR`; the stdin
checkboxes are greyed out because the GUI picks the channel itself (on Linux it turns a typed secret into stdin, a pipe or an environment entry as needed). On the command
line, use `@env:VAR` or stdin: the CLI refuses an inline secret unless
`--allow-argv-secret` is given; the GUI never gives it. The run-confirm modal fires.

> **GUI form:** see [GUI Forms › mnemonic › xpub-search-address-of-seed](#gui-form-mnemonic-xpub-search-address-of-seed).

## Outline {#mnemonic-xpub-search-address-of-seed-outline}

- [`--target-address`](#mnemonic-xpub-search-address-of-seed-target-address) — target address (repeatable; at least one required)
- [`--phrase`](#mnemonic-xpub-search-address-of-seed-phrase) — one seed: BIP-39 phrase
- [`--phrase-stdin`](#mnemonic-xpub-search-address-of-seed-phrase-stdin) — one seed: read the phrase from stdin
- [`--ms1`](#mnemonic-xpub-search-address-of-seed-ms1) — one seed: ms1 card
- [`--ms1-stdin`](#mnemonic-xpub-search-address-of-seed-ms1-stdin) — one seed: read the ms1 card from stdin
- [`--from`](#mnemonic-xpub-search-address-of-seed-from) — two or more seeds, `<node>=<value>` (repeatable)
- [`--passphrase`](#mnemonic-xpub-search-address-of-seed-passphrase) — BIP-39 passphrase, applied to every seed
- [`--passphrase-stdin`](#mnemonic-xpub-search-address-of-seed-passphrase-stdin) — read the passphrase from stdin
- [`--language`](#mnemonic-xpub-search-address-of-seed-language) — BIP-39 wordlist language (default `english`)
- [`--descriptor`](#mnemonic-xpub-search-address-of-seed-descriptor) — `@N` template, keyed descriptor or BIP-388 policy JSON
- [`--descriptor-file`](#mnemonic-xpub-search-address-of-seed-descriptor-file) — read the descriptor from a file
- [`--descriptor-from`](#mnemonic-xpub-search-address-of-seed-descriptor-from) — keyless `md1=<chunk>` template (repeatable)
- [`--cosigner`](#mnemonic-xpub-search-address-of-seed-cosigner) — a key that is not a seed (repeatable)
- [`--min-account`](#mnemonic-xpub-search-address-of-seed-min-account) — lower bound of the account window (default `0`)
- [`--number-of-accounts`](#mnemonic-xpub-search-address-of-seed-number-of-accounts) — accounts in the window (default `20`)
- [`--max-account`](#mnemonic-xpub-search-address-of-seed-max-account) — optional upper bound of the account window
- [`--add-path`](#mnemonic-xpub-search-address-of-seed-add-path) — additional path template (repeatable)
- [`--gap-limit`](#mnemonic-xpub-search-address-of-seed-gap-limit) — index window searched on each chain (default `20`)
- [`--external-only`](#mnemonic-xpub-search-address-of-seed-external-only) — search the receive chain only
- [`--independent-paths`](#mnemonic-xpub-search-address-of-seed-independent-paths) — multisig: each seed at its own path
- [`--refugium-seats`](#mnemonic-xpub-search-address-of-seed-refugium-seats) — add the Refugium seat paths
- [`--network`](#mnemonic-xpub-search-address-of-seed-network) — network selector (no preset: choose one)
- [`--json`](#mnemonic-xpub-search-address-of-seed-json) — emit a JSON envelope instead of text

## `--target-address` {#mnemonic-xpub-search-address-of-seed-target-address}

A target address the wallet holds, repeatable; at least one is required. Classified by its decoded scriptPubKey; an address that does not belong to `--network` is refused (exit 8). The GUI renders this as a repeating Text input (one `--target-address` token per row).

## `--phrase` {#mnemonic-xpub-search-address-of-seed-phrase}

One seed: the master BIP-39 phrase. Type the value, or `@env:VAR` (read by the GUI); a value that is `-` or starts with `@env` is refused in this field. Secret: the GUI masks the field and the run-confirm modal fires.

## `--phrase-stdin` {#mnemonic-xpub-search-address-of-seed-phrase-stdin}

Boolean flag. One seed: read the BIP-39 phrase from stdin. Secret. The GUI renders this as a checkbox.

## `--ms1` {#mnemonic-xpub-search-address-of-seed-ms1}

One seed: an `ms1` card carrying BIP-39 entropy. Type the value, or `@env:VAR`. Secret: the field shows what you type.

## `--ms1-stdin` {#mnemonic-xpub-search-address-of-seed-ms1-stdin}

Boolean flag. One seed: read the `ms1` card from stdin. Secret.

## `--from` {#mnemonic-xpub-search-address-of-seed-from}

Two or more seeds, in `<node>=<value>` form, repeatable. Seeds are
numbered from 0 in the order given. The GUI renders this as a
NodeValueComposite widget (a Dropdown selecting the node and a text
field for the value). Every node is secret-bearing, so the value field
shows what you type (it is never saved). Type the value, or `@env:VAR`; a value that is `-` or
starts with `@env` is refused in this field. Conflicts with the
one-seed flags.

### Outline {#mnemonic-xpub-search-address-of-seed-from-outline}

- [`phrase`](#mnemonic-xpub-search-address-of-seed-from-phrase)
- [`ms1`](#mnemonic-xpub-search-address-of-seed-from-ms1)
- [`entropy`](#mnemonic-xpub-search-address-of-seed-from-entropy)
- [`seedqr`](#mnemonic-xpub-search-address-of-seed-from-seedqr)

### `phrase` {#mnemonic-xpub-search-address-of-seed-from-phrase}

A BIP-39 phrase.

### `ms1` {#mnemonic-xpub-search-address-of-seed-from-ms1}

An `ms1` card carrying BIP-39 entropy.

### `entropy` {#mnemonic-xpub-search-address-of-seed-from-entropy}

Raw entropy as hex.

### `seedqr` {#mnemonic-xpub-search-address-of-seed-from-seedqr}

A SeedQR digit string.

## `--passphrase` {#mnemonic-xpub-search-address-of-seed-passphrase}

The BIP-39 passphrase, applied to every seed. It changes the master fingerprint of the output and of the printed command. Type the value, or `@env:VAR`. Secret.

## `--passphrase-stdin` {#mnemonic-xpub-search-address-of-seed-passphrase-stdin}

Boolean flag. Read the BIP-39 passphrase from stdin. Secret.

## `--language` {#mnemonic-xpub-search-address-of-seed-language}

The BIP-39 wordlist language. One language for every seed. Default `english`. The GUI renders this as a Dropdown widget.

### Outline {#mnemonic-xpub-search-address-of-seed-language-outline}

- [`english`](#mnemonic-xpub-search-address-of-seed-language-english)
- [`simplifiedchinese`](#mnemonic-xpub-search-address-of-seed-language-simplifiedchinese)
- [`traditionalchinese`](#mnemonic-xpub-search-address-of-seed-language-traditionalchinese)
- [`czech`](#mnemonic-xpub-search-address-of-seed-language-czech)
- [`french`](#mnemonic-xpub-search-address-of-seed-language-french)
- [`italian`](#mnemonic-xpub-search-address-of-seed-language-italian)
- [`japanese`](#mnemonic-xpub-search-address-of-seed-language-japanese)
- [`korean`](#mnemonic-xpub-search-address-of-seed-language-korean)
- [`portuguese`](#mnemonic-xpub-search-address-of-seed-language-portuguese)
- [`spanish`](#mnemonic-xpub-search-address-of-seed-language-spanish)

### `english` {#mnemonic-xpub-search-address-of-seed-language-english}

BIP-39 wordlist.

### `simplifiedchinese` {#mnemonic-xpub-search-address-of-seed-language-simplifiedchinese}

BIP-39 wordlist.

### `traditionalchinese` {#mnemonic-xpub-search-address-of-seed-language-traditionalchinese}

BIP-39 wordlist.

### `czech` {#mnemonic-xpub-search-address-of-seed-language-czech}

BIP-39 wordlist.

### `french` {#mnemonic-xpub-search-address-of-seed-language-french}

BIP-39 wordlist.

### `italian` {#mnemonic-xpub-search-address-of-seed-language-italian}

BIP-39 wordlist.

### `japanese` {#mnemonic-xpub-search-address-of-seed-language-japanese}

BIP-39 wordlist.

### `korean` {#mnemonic-xpub-search-address-of-seed-language-korean}

BIP-39 wordlist.

### `portuguese` {#mnemonic-xpub-search-address-of-seed-language-portuguese}

BIP-39 wordlist.

### `spanish` {#mnemonic-xpub-search-address-of-seed-language-spanish}

BIP-39 wordlist.

## `--descriptor` {#mnemonic-xpub-search-address-of-seed-descriptor}

A descriptor: an `@N` template, a keyed descriptor, or a BIP-388 policy JSON. Without one the search is single-sig (`pkh`, `sh(wpkh)`, `wpkh`, `tr`). Exclusive with `--descriptor-file` and `--descriptor-from`.

## `--descriptor-file` {#mnemonic-xpub-search-address-of-seed-descriptor-file}

Path. Read the descriptor from a file. A BIP-380 checksum (`#…`) is verified and accepted.

## `--descriptor-from` {#mnemonic-xpub-search-address-of-seed-descriptor-from}

A keyless `md1` template, `md1=<chunk>`, repeated per chunk. Its recorded origin paths pin the search.

## `--cosigner` {#mnemonic-xpub-search-address-of-seed-cosigner}

A key that is not a seed: `@N=<xpub|[fp/path]xpub|mk1>` (slot stated) or `<xpub|[fp/path]xpub|mk1>` (slot searched). Repeatable. Needs `--descriptor`. Private keys are refused.

## `--min-account` {#mnemonic-xpub-search-address-of-seed-min-account}

Number. Lower bound of the account window, inclusive. Default `0`.

## `--number-of-accounts` {#mnemonic-xpub-search-address-of-seed-number-of-accounts}

Number. Accounts in the window starting at `--min-account`. Default `20`.

## `--max-account` {#mnemonic-xpub-search-address-of-seed-max-account}

Number. Optional upper bound; the window ends at `max(min_account + number_of_accounts, max_account + 1)`.

## `--add-path` {#mnemonic-xpub-search-address-of-seed-add-path}

An additional path template (`account'` substituted per account). Repeatable. Hardened steps take `'` or `h`; a template that is not a path is refused (exit 2). One that repeats a searched path is dropped.

## `--gap-limit` {#mnemonic-xpub-search-address-of-seed-gap-limit}

Number. The index window `[0, N)` searched on each chain; not BIP-44's "N consecutive unused addresses" rule. At most 2^31; a run whose child-key cache or estimated memory is too large is refused (exit 2), naming the flags that narrow it. Default `20`.

## `--external-only` {#mnemonic-xpub-search-address-of-seed-external-only}

Boolean flag. Search use-site alternative 0 only (the receive chain under `<0;1>`).

## `--independent-paths` {#mnemonic-xpub-search-address-of-seed-independent-paths}

Boolean flag. Multisig: let each seed sit at its own path (C^k path tuples) instead of every seed at the same path.

## `--refugium-seats` {#mnemonic-xpub-search-address-of-seed-refugium-seats}

Boolean flag. Add the Refugium seat paths `m/270028'/coin'/n'`: all 256 for one key, the 8 rounds of its seat per slot for multisig.

## `--network` {#mnemonic-xpub-search-address-of-seed-network}

The Bitcoin network. There is no preset: Run stays off with `Choose the network first.` until you choose one. It also sets the coin level of every path. A target address of another network is refused (exit 8). The GUI renders this as a Dropdown widget.

### Outline {#mnemonic-xpub-search-address-of-seed-network-outline}

- [`mainnet`](#mnemonic-xpub-search-address-of-seed-network-mainnet)
- [`testnet`](#mnemonic-xpub-search-address-of-seed-network-testnet)
- [`signet`](#mnemonic-xpub-search-address-of-seed-network-signet)
- [`regtest`](#mnemonic-xpub-search-address-of-seed-network-regtest)

### `mainnet` {#mnemonic-xpub-search-address-of-seed-network-mainnet}

Production Bitcoin mainnet.

### `testnet` {#mnemonic-xpub-search-address-of-seed-network-testnet}

The legacy public test network. Funds are valueless.

### `signet` {#mnemonic-xpub-search-address-of-seed-network-signet}

The signature-secured test network. Funds are valueless.

### `regtest` {#mnemonic-xpub-search-address-of-seed-network-regtest}

A locally-controlled regression-test network.

## `--json` {#mnemonic-xpub-search-address-of-seed-json}

Boolean flag. Emit one JSON document on stdout (`mode: "address-of-seed"`) instead of the text report.

## Worked example — find the wallet of a seed from one address

1. Switch to the **mnemonic** tab; pick **xpub-search:
   address-of-seed** in the subcommand selector.
2. Enter `@env:SEED_A` in `--phrase`.
3. Add an address the wallet holds to the `--target-address` rows, and
   choose its network in `--network`.
4. Click **Run**.

Stdout (text form, match):

```text
match: bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu
  path:        m/84'/0'/0'/0/0
  chain:       alternative 0 (step 0, external)      index: 0
  account:     0   (bip84, m/84'/0'/0')
  script type: p2wpkh
  slots:       @0 = seed 0 (73c5da0a)
to mint this wallet, run:
  mnemonic bundle --network mainnet --descriptor 'wpkh([73c5da0a/84h/0h/0h]@0/<0;1>/*)' --slot @0.phrase=@env:SEED_A
searched: 6440 child keys on 161 paths, index window [0, 20); 1 wallet(s) match
```

The search is the whole space: a hit does not stop it. Before any key is
derived, stderr states the candidate and script counts and the
estimated time and memory.

For multisig, one address cannot tell `multi` from `sortedmulti`: when
both wallets fit every target the run exits 4 and prints both, with the
first indices where their addresses differ.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | One wallet (one per seed when several seeds are searched without a descriptor), every target in it, no twin, the printed command mints it as printed |
| 1 | Nothing matched |
| 2 | Malformed phrase or address, or a refusal that needs input (a slot without a key, the same seed twice, private-key material, a count or memory estimate above its ceiling, a malformed `--add-path`) |
| 4 | A wallet was found but must be verified (for example a `multi` / `sortedmulti` twin) |
| 8 | Refused: secret material on argv without `--allow-argv-secret`, or a target on another network |
| 32 | An unset `@env:VAR`, an input that cannot be read, or a stdout failure |
| 64 | Usage error, or a conflict or bad setting on the command line |
