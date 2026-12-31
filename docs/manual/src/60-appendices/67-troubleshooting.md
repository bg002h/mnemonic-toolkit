# Appendix G — Troubleshooting matrix

Common failure modes when building, verifying, or recovering an
m-format constellation bundle, ordered by frequency.

## Bundle synthesis fails

| Symptom | Likely cause | Fix |
|---|---|---|
| `error: a value is required for '--scheme <SCHEME>'` | Forgot `--scheme` (or `--descriptor`) | Pick one of `bip44`/`bip49`/`bip84`/`bip86`/`wsh-multi`/`wsh-sortedmulti`/`sh-wsh-multi`/`sh-wsh-sortedmulti`/`tr-multi-a`/`tr-sortedmulti-a`, or supply `--descriptor`. |
| `error: a value is required for '--threshold <THRESHOLD>'` | Multisig template without `--threshold K` | Pass `--threshold K` (1 ≤ K ≤ N). |
| `error: invalid mnemonic` | Phrase typo, wordlist mismatch, or non-canonical wordlist | Check word spellings; pass `--language <LANGUAGE>` if the phrase isn't English. |
| Bundle synthesis silently produces a different xpub from the wallet you intended | Wrong `--scheme`, `--account`, or `--network` | Run `mnemonic convert --from phrase=… --to xpub --scheme <T>` and compare to your wallet's xpub *before* stamping. |

## verify-bundle fails

| Symptom | Likely cause | Fix |
|---|---|---|
| `result: ok` but exit status 16, with a stderr note "a damaged card was corrected by BCH error correction" | An mk1 card has 1 to 4 wrong characters; `verify-bundle` repaired it and does not name them | Run `mnemonic repair --mk1` on the card: its report names each wrong character (`1 correction at position N: 'x' -> 'y'`; the line after it says how to count, and which group of five the first one is in). Re-stamp it. |
| `ms1_decode: fail ...` (or `mk1_decode`, `md1_decode`) | A wrong character in an ms1 or md1 card (`verify-bundle` repairs only mk1), or more than 4 in an mk1, or not a card | Run `mnemonic repair --mk1` / `--md1` / `--ms1 -` on the card (for an ms1 card, paste it on stdin, so the seed stays off the command line); it names each wrong character (up to 4). If repair also fails, re-read the plate against the original digital bundle or re-derive it. |
| `error: md1 version N is not one this release reads (it reads 1)` and no check rows (exit 2) | The card is from an earlier release, not a bad card | **Keep it**, and read it with the programs that made it. `verify-bundle` stops there, before any check row, and a `note:` line under the error says what to do. |
| `mk1_xpub_match: mismatch` | Wrong cosigner xpub bound to the slot, or wrong template/account/network | Re-derive the expected xpub from the slot's seed; if it differs from the mk1's xpub, the mk1 was bound for a different cosigner. |
| `md1_xpub_match: mismatch` | md1 carries a different cosigner's xpub for the slot than the multisig set expects | Verify each cosigner's slot index; the md1 binds slot `@N` to a specific xpub and the verifier compares to the slot input. |
| `mk1_wallet_tie: fail the card names 072d124e; this wallet is cdd1a3e4` | A key card of another wallet that holds the same key, or key cards made for another wallet of these keys | Look for this wallet's own key card. If there is none, compare a receive address with one you know before you trust the cards. |
| `note: either --passphrase … is not the one this wallet was made with, or a card is from another wallet. Keep the cards. Rerun with the right options: what still differs then is from another wallet.` (`verify-bundle`, `restore`; without a passphrase: `note: either this wallet was made with a --passphrase and none was given, …`) | The keys of this run are not the keys of the cards. A wrong passphrase gives no error of its own | Run it again with the wallet's passphrase, then check the other options that the line names, then the seed. Doubt a card last, and throw none away. |
| `error: the keys make wallet …, and no key card names it` (`restore`, `md address`, `md descriptor`) | The passphrase is wrong or was left out, or the seed or its account is another wallet's (`restore`); or a key card of another wallet is among the cards, or a card was put in the wrong place | Keep the cards. Check the passphrase, the seed and `--account`. Leave `@N=` (or `--seat`) out, and check that all cards are of one wallet. If you know that they belong together, `--accept-tie-mismatch` goes on; compare the first two addresses before you trust it. |
| `mk1 version 0 is not one this release reads (it reads 1)` | A key card made by an earlier release. That is no fault, and `mk` 0.23.0 reads it (see [An older plate](#mk-version-0)) | Make the key card again from its xpub, fingerprint and path with `mk encode`, or all cards with `mnemonic bundle`. If only the card has them, `mk` 0.23.0 reads it: <https://github.com/bg002h/mnemonic-key/releases/tag/mk-cli-v0.23.0>. |

## convert / recovery

| Symptom | Likely cause | Fix |
|---|---|---|
| `error: BIP-38 decryption failed` | Wrong `--bip38-passphrase` or wrong source key | Try the alternative passphrase channel (v0.7 used a single `--passphrase`; v0.8 split). |
| Empty stdout from `convert --to phrase` | Source node was an xpub (no privkey to derive phrase from) | Phrases require entropy or seed; xpub is public-only. |
| Wrong-network xpub prefix on output | `--network` mis-set or `--xpub-prefix` mis-set | Pass the matching network; for SLIP-0132 prefixes (zpub, ypub, …) use `--xpub-prefix`. |

## Engraving / stamping

| Symptom | Likely cause | Fix |
|---|---|---|
| Verifier passes on digital bundle but fails on engraved cards | Stamping error (e.g., `0` vs `o`) | Re-decode the engraved card; run `mnemonic repair` on it: its report names the offending character. |
| Plate has a single ambiguous character | Glance bias (e.g., `s` could be `5`) | Use a magnifier; the codex32 / m-format alphabets exclude visually-similar characters but stamping artefacts can still confuse. |
| Plate damaged beyond the BCH correction radius | Physical destruction beyond the codec's repair limit | For an `ms1` plate, first type `?` for each character that you cannot read and run `ms repair --ms1 -`: it fills in up to 8, if every other character is right. An `mk1` or `md1` card can be made again from the seed (and the template, account and passphrase). An `ms1` card is the seed: beyond repair, only the seed words, a second copy or K shares of it bring it back, so make a second copy in time. |

## Wallet-export

| Symptom | Likely cause | Fix |
|---|---|---|
| Bitcoin Core returns "non-canonical descriptor" | Old Bitcoin Core version | Pass `--bitcoin-core-version 24` for Bitcoin Core 24, or upgrade. |
| Sparrow or Specter rejects the file | Wrong format or unsupported policy | Use `--format sparrow` for supported single-sig and supported sorted multisig (excludes `tr-sortedmulti-a` and bare P2SH sorted multisig), or `--format specter --wallet-name <NAME>` for Specter. For unsorted multisig, use `--format bitcoin-core` with Bitcoin Core. Sparrow sorts the keys even on a descriptor import. |
| Address scan misses recent receives | `--range` too small | Pass a larger `--range`, or re-scan the chain via `bitcoin-cli rescanblockchain`. |

## BIP-85 derive-child

| Symptom | Likely cause | Fix |
|---|---|---|
| `application not in scope` for `rsa` / `rsa-gpg` | These are deferred to v0.9 (RUSTSEC-2023-0071) | Use a different application or wait for v0.9. |
| `--length 0 invalid for application bip39` | `bip39` requires `--length 12`, `18`, or `24` | Use a valid word count. |
| `--application dice requires --dice-sides <N> (number of sides; >=2)` | DICE app needs the side count | Pass `--dice-sides N` (2..=2^31-1). |
| `derive-child: … does not say which language its words are in` | `--language` beside `entropy=` or an `ms1` card that names no language | Follow the way in the message for the language of the seed's words; see [A child phrase in another language](#a-child-phrase-in-another-language). |

## When in doubt

1. **Re-read the chapter.** Most failures trace to a small flag-set
   discrepancy between the example and the actual command.
2. **Run `--help` directly.** Each CLI's `--help` (`mnemonic` /
   `md` / `ms` / `mk`, and any subcommand) is authoritative for the
   installed version; the CLI-reference chapters (chapter 40) mirror
   the current flag surface.
3. **Run `verify-bundle` on the engraved cards.** It is the
   single most useful diagnostic.
4. **Compare against the canonical test seed.** If a worked example
   from the manual doesn't reproduce, the toolkit version may have
   drifted; check the manual's release-history appendix
   ([Appendix H](#appendix-h-release-history)) for which toolkit
   version this manual was built against.
