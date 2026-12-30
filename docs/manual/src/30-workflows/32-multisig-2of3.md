# Multi-source 2-of-3 multisig

The headline use of the m-format constellation: a 2-of-3 segwit multisig
wallet whose three cosigners each generate their seed *on their own
machine*. Each cosigner ends up with a personal ms1 card plus the
same shared mk1-set + md1-set.

This chapter walks the *coordinated* synthesis flow first, where
one laptop has all three phrases briefly during the bundle pass.
For the fully air-gapped variant — where no machine ever sees more
than one cosigner's secret — see the section
["Air-gapped variant"](#air-gapped-variant) at the end.

:::danger
Examples below use the canonical BIP-39 test vector
`abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about`
for cosigner 0 and two derived BIP-39 test vectors for cosigners 1
and 2. All three are **public**. Never engrave or fund a wallet built
from these seeds.
:::

## What you build

```mermaid
flowchart LR
  c0["Cosigner 0<br/>seed phrase A"]:::secret
  c1["Cosigner 1<br/>seed phrase B"]:::secret
  c2["Cosigner 2<br/>seed phrase C"]:::secret
  toolkit{{mnemonic bundle<br/>--scheme wsh-sortedmulti<br/>--threshold 2}}:::layer
  c0 --> toolkit
  c1 --> toolkit
  c2 --> toolkit
  toolkit --> ms1A["ms1 (cosigner 0)"]:::secret
  toolkit --> ms1B["ms1 (cosigner 1)"]:::secret
  toolkit --> ms1C["ms1 (cosigner 2)"]:::secret
  toolkit --> mk1A["mk1 (cosigner 0)"]:::key
  toolkit --> mk1B["mk1 (cosigner 1)"]:::key
  toolkit --> mk1C["mk1 (cosigner 2)"]:::key
  toolkit --> md1["md1 (shared policy)"]:::desc

  classDef layer fill:#fef3c7,stroke:#92400e,stroke-width:2px
  classDef secret fill:#fee2e2,stroke:#991b1b,stroke-width:2px
  classDef key fill:#dbeafe,stroke:#1e40af,stroke-width:2px
  classDef desc fill:#dcfce7,stroke:#166534,stroke-width:2px
```

Three cosigners produce **seven cards total**: three ms1 cards (one per
cosigner), three mk1 cards (one per cosigner), and one md1 card (the
shared wallet policy). Each cosigner's private engraving set is their
own ms1 + the three mk1s + the one md1. The mk1s cannot spend, so the
cosigners can share them with each other; to others they are private.

## Step 1 — pick your template

`wsh-sortedmulti` is the segwit BIP-67 sorted-multisig template. The
toolkit also offers `wsh-multi` (unsorted), `sh-wsh-sortedmulti` and
`sh-wsh-multi` (nested-segwit, BIP-49-style addresses), and the two
taproot variants `tr-multi-a` and `tr-sortedmulti-a`. For new wallets,
prefer `wsh-sortedmulti` over `wsh-multi`: BIP-67 sorting means the
cosigner order on the engraved md1 is irrelevant during recovery, so
losing track of "who was @0?" doesn't brick the wallet.

For taproot multisig, see [Taproot multisig](#taproot-multisig).

## Step 2 — synthesise the bundle

The three phrases go in environment variables, and each `--slot` names
its variable with `@env:`. `mnemonic` refuses a phrase typed on the
command line (exit 8), where other processes could read it; stdin
(`--slot @N.phrase=-`) carries only one phrase, so a multi-seed bundle
uses `@env:`. See [Secret material on argv is REFUSED](#argv-refusal).

These are the published test phrases. Never type a real phrase or passphrase
into an `export` line: see [A file or a variable that holds a secret](#secret-files).
Step 3 shows the way with a prompt.

```sh
export SEED_0='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'
export SEED_1='legal winner thank year wave sausage worth useful legal winner thank yellow'
export SEED_2='letter advice cage absurd amount doctor acoustic avoid letter advice cage above'

umask 077
dir=$(mktemp -d -p /dev/shm)
mnemonic bundle \
  --network mainnet \
  --scheme wsh-sortedmulti \
  --threshold 2 \
  --multisig-path-family bip87 \
  --slot @0.phrase=@env:SEED_0 \
  --slot @1.phrase=@env:SEED_1 \
  --slot @2.phrase=@env:SEED_2 \
  --self-check \
  > "$dir/bundle.txt"
```

`bundle.txt` holds the ms1 cards of all three cosigners: whoever reads it can
spend everything. `$dir` is a new directory in memory that only you can read.
When every plate is checked, delete it: `rm -r "$dir"`, and `unset SEED_0
SEED_1 SEED_2`.

The interesting flags vs. single-sig:

- **`--scheme wsh-sortedmulti`** — BIP-67-sorted segwit multisig. The
  emitted descriptor will be `wsh(sortedmulti(2,@0,@1,@2))`.
- **`--threshold 2`** — the K of K-of-N. Required for multisig
  templates; ignored for single-sig.
- **`--slot @N.phrase=@env:SEED_N`** repeated three times — one slot per
  cosigner, indexed `@0` through `@2`. The slot index becomes the
  cosigner index in the BIP-388 wallet policy.
- **`--multisig-path-family bip87`** states the path family: the
  toolkit derives at `m/87'/0'/0'` for each cosigner. BIP-87 is also
  the default, but without the flag the cards record a path the
  command did not name, so `bundle` warns, prints this command with
  the flag added, and exits 4 (the cards are the same either way). To
  use the Coldcard / SeedSigner-friendly `m/48'/0'/0'/2'` BIP-48
  family, pass `--multisig-path-family bip48`.

The output is the full seven-card bundle. Each cosigner's ms1
appears under a `# === Cosigner N ===` separator on the engraving-card
stderr stream; the stdout strings are grouped per card type.

## Step 3 — verify before stamping

The three ms1 cards are secret too, so they also come from the
environment (`--ms1 @env:VAR`, once per card):

Use Bash or Zsh. Replace placeholders first. The shell parses the entire
subshell before asking for input. Enter a value only at its named prompt.
If you see an error or a shell prompt, stop.

```sh
(
printf 'Enter MS1_0: ' >&2
IFS= read -rs MS1_0 || exit 1
printf '\n' >&2
export MS1_0
printf 'Enter MS1_1: ' >&2
IFS= read -rs MS1_1 || exit 1
printf '\n' >&2
export MS1_1
printf 'Enter MS1_2: ' >&2
IFS= read -rs MS1_2 || exit 1
printf '\n' >&2
export MS1_2

mnemonic verify-bundle \
  --network mainnet \
  --scheme wsh-sortedmulti \
  --threshold 2 \
  --slot @0.phrase=@env:SEED_0 \
  --slot @1.phrase=@env:SEED_1 \
  --slot @2.phrase=@env:SEED_2 \
  --ms1 @env:MS1_0 \
  --ms1 @env:MS1_1 \
  --ms1 @env:MS1_2 \
  --mk1 <mk1-cosigner-0-line-1> --mk1 <mk1-cosigner-0-line-2> \
  --mk1 <mk1-cosigner-1-line-1> --mk1 <mk1-cosigner-1-line-2> \
  --mk1 <mk1-cosigner-2-line-1> --mk1 <mk1-cosigner-2-line-2> \
  --md1 <md1-line-1> --md1 <md1-line-2> --md1 <md1-line-3> \
  --md1 <md1-line-4> --md1 <md1-line-5> --md1 <md1-line-6>
)
```

The subshell discards the exported values when it exits.

Pass one `--md1` per line of the md1 card; this policy's md1 has six.

The order of `--mk1` repetitions is a BIP-67 sorted set; the toolkit
re-sorts on its side, so the on-screen ordering you pass does not
have to match the canonical BIP-67 order. The verifier reports
per-cosigner `mk1_xpub_match`, plus the across-cosigner
`md1_xpub_match` confirming each cosigner's xpub was bound into the
shared md1 in the right position.

`result: ok` with exit status 0 means all three personal sets check out
and the shared md1 binds the right xpubs at the right cosigner positions.
Exit status 16 means a card was damaged and repaired (mk1 only; an ms1 or
md1 error is `result: mismatch`, exit 2): see
[Verifying a bundle](#verifying-a-bundle).

## Step 4 — stamp each cosigner's set

Each cosigner physically receives three plates — their own ms1, the
three mk1s as a public xpub set, and the one shared md1.

A common arrangement:

| Plate | Held by | Engraved with |
|---|---|---|
| Red (ms1) | only cosigner N | their own ms1 (1 string) |
| Blue×3 (mk1s) | every cosigner | three mk1 cards (2 strings each) |
| Green (md1) | every cosigner | shared md1 (6 strings for this policy) |

The mk1 and md1 plates cannot spend, so every cosigner can hold a full
set. They are private, not secret: they show all addresses and balances, and
together with one private key from below a cosigner's account they give the
private key of that account ([Why hardening matters for
recovery](#why-hardening-matters-for-recovery)). The personal ms1 plate is the
seed: guard it as such.

Stamping discipline (plate-by-plate, decode-after-each) follows the
same drill as the [single-sig ceremony](#single-sig-steel-engraved-backup);
do not skip the post-stamp `verify-bundle` re-decode step. Then delete
`bundle.txt` (`rm -r "$dir"`).

## Recovery dynamics

A 2-of-3 wallet is *spendable* when any two cosigners cooperate. It
is *recoverable* with even fewer cards intact, depending on what
remains:

| Lost / damaged | Recovery |
|---|---|
| One cosigner's ms1 | Other two cosigners' ms1s + the public mk1 set + md1 reconstruct the wallet. The lost ms1 is a regenerable surface (re-stamp from the still-valid phrase, if the cosigner can restate it). |
| One mk1 plate | Re-run the watch-only `mnemonic bundle --scheme wsh-sortedmulti --threshold 2 --slot @N.xpub=… --slot @N.fingerprint=…` (one pair per cosigner, as in the [air-gapped variant](#air-gapped-variant)); it re-emits every mk1. `convert --to mk1` cannot do this: an mk1 binds its xpub to the wallet policy, so it comes only from `bundle`. The mk1 carries no secret; rebuilding it is fast. |
| The md1 plate | Re-derive from the same watch-only `mnemonic bundle` (one xpub and fingerprint per cosigner; no seeds are needed). |
| All mk1s, or the md1 | Recoverable — the seeds reconstruct both from scratch given the policy. |
| Two ms1s | Only one seed is left on steel, and two must sign. The funds are lost unless one of the two lost phrases is also kept elsewhere: make that ms1 again from it. |
| Three ms1s | The same, but two of the three phrases must be kept elsewhere. |

The detailed scenarios are in
[Recovery paths by damaged-card scenario](#recovery-paths-by-damaged-card-scenario).

## Air-gapped variant

The above flow has all three phrases on one machine briefly during
the `bundle` invocation. To keep each cosigner's seed strictly on
their own air-gapped device:

1. **On each cosigner's machine**, run:

   ```sh
   mnemonic convert \
       --from phrase=- \
       --to xpub \
       --to fingerprint \
       --scheme wsh-sortedmulti \
       --account 0
   ```

   The command asks for the phrase (`Enter seed input; finish with EOF on a new line.`): type it, press Enter, then Ctrl-D (on Windows, Ctrl-Z then Enter). What you type is shown, so you can check it; it does not enter your shell history.

   Output is the cosigner's xpub at the multisig derivation path and
   their master fingerprint. The phrase is read from stdin
   (`--from phrase=-`); a phrase on the command line is refused. A
   cosigner with a BIP-39 passphrase puts it in an environment variable
   and adds `--passphrase @env:VAR`: without it, the xpub and the
   fingerprint are another wallet's.

2. **On the coordinator's machine**, with only the three xpubs (no
   secrets), run:

   ```sh
   mnemonic bundle \
     --network mainnet \
     --scheme wsh-sortedmulti \
     --threshold 2 \
     --multisig-path-family bip87 \
     --slot @0.xpub=<xpub-0> --slot @0.fingerprint=<fingerprint-0> \
     --slot @1.xpub=<xpub-1> --slot @1.fingerprint=<fingerprint-1> \
     --slot @2.xpub=<xpub-2> --slot @2.fingerprint=<fingerprint-2>
   ```

   Pass each cosigner's fingerprint: without it the cards record
   `00000000` as that cosigner's master fingerprint.

   This emits the *watch-only* bundle: three mk1s + one md1, no ms1.
   The watch-only bundle is what every cosigner engraves on their
   blue and green plates.

3. **On each cosigner's machine**, separately, run:

   ```sh
   mnemonic convert --from phrase=- --to ms1
   ```

   The command asks for the phrase (`Enter seed input; finish with EOF on a new line.`): type it, press Enter, then Ctrl-D (on Windows, Ctrl-Z then Enter). What you type is shown, so you can check it; it does not enter your shell history.

   Output is just their personal ms1 string. Each cosigner engraves
   their own red plate without the coordinator ever seeing the seed.

Each cosigner's mk1 names the wallet by its tie, which is made from all three
keys and the script, so `verify-bundle` shows a key card of another wallet
that got among the cards. The tie is no guard against a coordinator who swaps
a cosigner's key for another before the cards are made: those cards all name
the wallet with the swapped key. Each cosigner therefore runs `verify-bundle`
with the `--slot` values of step 2 made from the xpubs and fingerprints that
the cosigners gave each other directly, not from the coordinator's list. With
a swapped key the rows `mk1_xpub_match` and `md1_xpub_match` then fail.

## Variants

- **3-of-5, 4-of-7, etc.** — pass `--threshold K` and `--slot @N.…`
  for `N=0..N-1`. The toolkit caps at `1 ≤ K ≤ N ≤ 16` (BIP-388 limit).
- **`wsh-multi` (unsorted)** — replace `wsh-sortedmulti` with
  `wsh-multi`. The cosigner order on the engraved md1 then matters
  during recovery; track it explicitly.
- **Nested-segwit (`sh-wsh-sortedmulti`)** — BIP-49-style P2SH-wrapped
  segwit. Useful for legacy-only wallet compatibility; addresses
  start with `3…` rather than `bc1q…`.
- **Taproot (`tr-multi-a` / `tr-sortedmulti-a`)** — see
  [Taproot multisig](#taproot-multisig).
- **BIP-48 path family** — add `--multisig-path-family bip48` for
  `m/48'/0'/0'/2'` derivation (Coldcard, SeedSigner, Sparrow's
  default for native segwit multisig).
