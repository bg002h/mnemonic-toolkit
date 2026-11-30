# FIX: seed-xor's argv refusal prints a channel that fails as printed (R-tk5)

Small-fix track. Branch `fix/tk-seedxor-channel-1130`, base `origin/master` `3deff36b` (toolkit v0.107.1). Author: Claude Sonnet 5.5 (`claude-sonnet-5-5`).
Source: `design/agent-reports/architect-argv-batch5-1130.md` (coordinator repo), row R-tk5 and the Q3 note; folded (2026-11-30) with `rv-fix-tk-seedxor-b-1130.md` I1, M2, N1, N2 and `architect-argv-c-1130.md` Q-tk5b, M1 (rulings, binding). Grade: **C** (a refusal whose printed remedy fails; present on released v0.107.1).

This document changes no code. The fix and test are the builder's.

## 1. Defect

Two arms of `crates/mnemonic-toolkit/src/argv_guard.rs` `channel_for` build the printed channel from the TYPED token (`subkey_form`), so a refusal can print a remedy that the verb itself rejects (exit 64, or exit 2 on `restore`, `verify-bundle`, `verify-nonce`, `xpub-search address-of-seed`, `word-card`):

1. the `("--share", Some("seed-xor"))` arm (call site `classify` :484; `shapeless` :405 is already `phrase=`): seed-xor reads only `phrase=`;
2. the `("--from", _)` arm (call sites `classify` :435 and `shapeless` :405): 18 surfaces (14 subcommand paths declare `--from`, plus `bundle`, `inspect`, `seed-xor combine`, `xpub-search path-of-xpub` and the bare `mnemonic` which have none).

Measured on origin/master `8ccdb258` (toolkit v0.107.1; `argv_guard.rs` and `cli.rs` are unchanged since `3deff36b`), debug binary, `PATH=$HOME/.cargo/bin`, cargo 1.85.0, with the architect's harness `tkfrom-matrix2.sh` (kept at `/scratch/cache/arch-argvc-1130/scripts/tkfrom-matrix2.sh`: every verb x the 9 `SECRET_NODE_TYPES_ARGV` tokens, then the printed channel run as printed with a valid value on stdin): **`rows=180 fail=140`** (output kept at `/scratch/cache/fold-fix2-tk-master/m2-master.txt`). Example, abbreviated here (the purge block is identical for every refusal and is omitted; the header, the lines shown and the exit code are verbatim):

    $ mnemonic seed-xor combine --share ms1=ms1xxxx --share phrase=- --shares 2   (stdin empty)
    mnemonic: argument 3 on ARGV (--share ms1=) is a codex32 (ms1) card -- seed-equivalent. Nothing about it is printed here.
          Refused BEFORE the command line was parsed; nothing was read and nothing was written.
          Use a private channel instead -- these exist today:
              --share ms1=-   (stdin, one share; or --share ms1=@env:VAR, once per share)
    exit 8

## 2. The text (decided: architect Q-tk5b rule and M1 ruling)

Nothing else about a refusal changes (exit 8, header, purge block, "nothing about it is printed").

### 2a. `--share` on `seed-xor combine`

The channel is `--share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share)` for t = phrase. For any other typed token t the same line gets a clause before the closing `)`: `; seed-xor combine reads phrase= only, not t=`, and for t in entropy, ms1, seedqr also `; mnemonic convert --from t=- --to phrase prints one` (M1: the hint only where it is true and runs; none for xprv, wif, bip38, minikey, which are one-way, nor for electrum-phrase, whose conversion gives a different wallet). Verbatim, all 9 tokens (`token | channel line`):

    phrase | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share)
    entropy | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not entropy=; mnemonic convert --from entropy=- --to phrase prints one)
    ms1 | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not ms1=; mnemonic convert --from ms1=- --to phrase prints one)
    xprv | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not xprv=)
    wif | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not wif=)
    bip38 | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not bip38=)
    electrum-phrase | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not electrum-phrase=)
    seedqr | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not seedqr=; mnemonic convert --from seedqr=- --to phrase prints one)
    minikey | --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share; seed-xor combine reads phrase= only, not minikey=)

### 2b. `--from` (applies to `classify` NodeEquals arm :435 and to `shapeless` :405 when the flag is `--from`)

1. V = the verb words taken from the clap command tree, never from a typed token: the first non-dash token if it is a subcommand name; for a group (`seed-xor`, `slip39`, `ms-shares`, `seedqr`, `xpub-search`) plus the next non-dash token if it is a child name; otherwise V is empty. (Building V from raw tokens made `mnemonic --from phrase=<words>` print the words in the channel.)
2. FORMS(V), the secret forms V's own `--from` reads, in printed order, as ONE const table next to `TABLE`: `convert`: every form (unchanged, `--from t=-`). `seed-xor split`, `final-word`, `seedqr encode`: phrase. `seedqr decode`: seedqr. `ms-shares split`, `slip39 split`: phrase, entropy. `derive-child`: phrase, xprv. `addresses`: phrase, entropy, seedqr, electrum-phrase, xpub. `restore`, `verify-bundle`, `verify-nonce`, `xpub-search address-of-seed`: phrase, entropy, ms1, seedqr. Every other V (including `word-card`, whose `--from` takes a public mk1/md1): none.
3. Channel text, typed token t (None for a shapeless value); F = FORMS(V)[0]; LIST = `phrase= only` (one form), `phrase= or entropy=` (two), `phrase=, entropy=, ms1= or seedqr=` (more; the last form follows `or`), in FORMS order:
   - FORMS none: ``none on `mnemonic V`; see `mnemonic V --help` `` (V empty: ``none on `mnemonic`; see `mnemonic --help` ``). Still exit 8.
   - t None, or t in FORMS: `--from F=-` for None, `--from t=-` otherwise (today's text).
   - t not in FORMS: `--from F=-   (V reads LIST, not t=)`; when F is phrase, V is not `final-word` and t is entropy, ms1 or seedqr, insert before `)`: `; mnemonic convert --from t=- --to phrase prints one` (M1; `final-word` gets none because `convert` output is not a final-word input).
4. The complete expected text for every V x token (171 `--from` cells; the 9 `--share` cells are in 2a). Format `V | typed token | channel line`:

```
seed-xor split | phrase | --from phrase=-
seed-xor split | entropy | --from phrase=-   (seed-xor split reads phrase= only, not entropy=; mnemonic convert --from entropy=- --to phrase prints one)
seed-xor split | ms1 | --from phrase=-   (seed-xor split reads phrase= only, not ms1=; mnemonic convert --from ms1=- --to phrase prints one)
seed-xor split | xprv | --from phrase=-   (seed-xor split reads phrase= only, not xprv=)
seed-xor split | wif | --from phrase=-   (seed-xor split reads phrase= only, not wif=)
seed-xor split | bip38 | --from phrase=-   (seed-xor split reads phrase= only, not bip38=)
seed-xor split | electrum-phrase | --from phrase=-   (seed-xor split reads phrase= only, not electrum-phrase=)
seed-xor split | seedqr | --from phrase=-   (seed-xor split reads phrase= only, not seedqr=; mnemonic convert --from seedqr=- --to phrase prints one)
seed-xor split | minikey | --from phrase=-   (seed-xor split reads phrase= only, not minikey=)
final-word | phrase | --from phrase=-
final-word | entropy | --from phrase=-   (final-word reads phrase= only, not entropy=)
final-word | ms1 | --from phrase=-   (final-word reads phrase= only, not ms1=)
final-word | xprv | --from phrase=-   (final-word reads phrase= only, not xprv=)
final-word | wif | --from phrase=-   (final-word reads phrase= only, not wif=)
final-word | bip38 | --from phrase=-   (final-word reads phrase= only, not bip38=)
final-word | electrum-phrase | --from phrase=-   (final-word reads phrase= only, not electrum-phrase=)
final-word | seedqr | --from phrase=-   (final-word reads phrase= only, not seedqr=)
final-word | minikey | --from phrase=-   (final-word reads phrase= only, not minikey=)
seedqr encode | phrase | --from phrase=-
seedqr encode | entropy | --from phrase=-   (seedqr encode reads phrase= only, not entropy=; mnemonic convert --from entropy=- --to phrase prints one)
seedqr encode | ms1 | --from phrase=-   (seedqr encode reads phrase= only, not ms1=; mnemonic convert --from ms1=- --to phrase prints one)
seedqr encode | xprv | --from phrase=-   (seedqr encode reads phrase= only, not xprv=)
seedqr encode | wif | --from phrase=-   (seedqr encode reads phrase= only, not wif=)
seedqr encode | bip38 | --from phrase=-   (seedqr encode reads phrase= only, not bip38=)
seedqr encode | electrum-phrase | --from phrase=-   (seedqr encode reads phrase= only, not electrum-phrase=)
seedqr encode | seedqr | --from phrase=-   (seedqr encode reads phrase= only, not seedqr=; mnemonic convert --from seedqr=- --to phrase prints one)
seedqr encode | minikey | --from phrase=-   (seedqr encode reads phrase= only, not minikey=)
seedqr decode | phrase | --from seedqr=-   (seedqr decode reads seedqr= only, not phrase=)
seedqr decode | entropy | --from seedqr=-   (seedqr decode reads seedqr= only, not entropy=)
seedqr decode | ms1 | --from seedqr=-   (seedqr decode reads seedqr= only, not ms1=)
seedqr decode | xprv | --from seedqr=-   (seedqr decode reads seedqr= only, not xprv=)
seedqr decode | wif | --from seedqr=-   (seedqr decode reads seedqr= only, not wif=)
seedqr decode | bip38 | --from seedqr=-   (seedqr decode reads seedqr= only, not bip38=)
seedqr decode | electrum-phrase | --from seedqr=-   (seedqr decode reads seedqr= only, not electrum-phrase=)
seedqr decode | seedqr | --from seedqr=-
seedqr decode | minikey | --from seedqr=-   (seedqr decode reads seedqr= only, not minikey=)
ms-shares split | phrase | --from phrase=-
ms-shares split | entropy | --from entropy=-
ms-shares split | ms1 | --from phrase=-   (ms-shares split reads phrase= or entropy=, not ms1=; mnemonic convert --from ms1=- --to phrase prints one)
ms-shares split | xprv | --from phrase=-   (ms-shares split reads phrase= or entropy=, not xprv=)
ms-shares split | wif | --from phrase=-   (ms-shares split reads phrase= or entropy=, not wif=)
ms-shares split | bip38 | --from phrase=-   (ms-shares split reads phrase= or entropy=, not bip38=)
ms-shares split | electrum-phrase | --from phrase=-   (ms-shares split reads phrase= or entropy=, not electrum-phrase=)
ms-shares split | seedqr | --from phrase=-   (ms-shares split reads phrase= or entropy=, not seedqr=; mnemonic convert --from seedqr=- --to phrase prints one)
ms-shares split | minikey | --from phrase=-   (ms-shares split reads phrase= or entropy=, not minikey=)
slip39 split | phrase | --from phrase=-
slip39 split | entropy | --from entropy=-
slip39 split | ms1 | --from phrase=-   (slip39 split reads phrase= or entropy=, not ms1=; mnemonic convert --from ms1=- --to phrase prints one)
slip39 split | xprv | --from phrase=-   (slip39 split reads phrase= or entropy=, not xprv=)
slip39 split | wif | --from phrase=-   (slip39 split reads phrase= or entropy=, not wif=)
slip39 split | bip38 | --from phrase=-   (slip39 split reads phrase= or entropy=, not bip38=)
slip39 split | electrum-phrase | --from phrase=-   (slip39 split reads phrase= or entropy=, not electrum-phrase=)
slip39 split | seedqr | --from phrase=-   (slip39 split reads phrase= or entropy=, not seedqr=; mnemonic convert --from seedqr=- --to phrase prints one)
slip39 split | minikey | --from phrase=-   (slip39 split reads phrase= or entropy=, not minikey=)
derive-child | phrase | --from phrase=-
derive-child | entropy | --from phrase=-   (derive-child reads phrase= or xprv=, not entropy=; mnemonic convert --from entropy=- --to phrase prints one)
derive-child | ms1 | --from phrase=-   (derive-child reads phrase= or xprv=, not ms1=; mnemonic convert --from ms1=- --to phrase prints one)
derive-child | xprv | --from xprv=-
derive-child | wif | --from phrase=-   (derive-child reads phrase= or xprv=, not wif=)
derive-child | bip38 | --from phrase=-   (derive-child reads phrase= or xprv=, not bip38=)
derive-child | electrum-phrase | --from phrase=-   (derive-child reads phrase= or xprv=, not electrum-phrase=)
derive-child | seedqr | --from phrase=-   (derive-child reads phrase= or xprv=, not seedqr=; mnemonic convert --from seedqr=- --to phrase prints one)
derive-child | minikey | --from phrase=-   (derive-child reads phrase= or xprv=, not minikey=)
addresses | phrase | --from phrase=-
addresses | entropy | --from entropy=-
addresses | ms1 | --from phrase=-   (addresses reads phrase=, entropy=, seedqr=, electrum-phrase= or xpub=, not ms1=; mnemonic convert --from ms1=- --to phrase prints one)
addresses | xprv | --from phrase=-   (addresses reads phrase=, entropy=, seedqr=, electrum-phrase= or xpub=, not xprv=)
addresses | wif | --from phrase=-   (addresses reads phrase=, entropy=, seedqr=, electrum-phrase= or xpub=, not wif=)
addresses | bip38 | --from phrase=-   (addresses reads phrase=, entropy=, seedqr=, electrum-phrase= or xpub=, not bip38=)
addresses | electrum-phrase | --from electrum-phrase=-
addresses | seedqr | --from seedqr=-
addresses | minikey | --from phrase=-   (addresses reads phrase=, entropy=, seedqr=, electrum-phrase= or xpub=, not minikey=)
convert | phrase | --from phrase=-
convert | entropy | --from entropy=-
convert | ms1 | --from ms1=-
convert | xprv | --from xprv=-
convert | wif | --from wif=-
convert | bip38 | --from bip38=-
convert | electrum-phrase | --from electrum-phrase=-
convert | seedqr | --from seedqr=-
convert | minikey | --from minikey=-
restore | phrase | --from phrase=-
restore | entropy | --from entropy=-
restore | ms1 | --from ms1=-
restore | xprv | --from phrase=-   (restore reads phrase=, entropy=, ms1= or seedqr=, not xprv=)
restore | wif | --from phrase=-   (restore reads phrase=, entropy=, ms1= or seedqr=, not wif=)
restore | bip38 | --from phrase=-   (restore reads phrase=, entropy=, ms1= or seedqr=, not bip38=)
restore | electrum-phrase | --from phrase=-   (restore reads phrase=, entropy=, ms1= or seedqr=, not electrum-phrase=)
restore | seedqr | --from seedqr=-
restore | minikey | --from phrase=-   (restore reads phrase=, entropy=, ms1= or seedqr=, not minikey=)
verify-nonce | phrase | --from phrase=-
verify-nonce | entropy | --from entropy=-
verify-nonce | ms1 | --from ms1=-
verify-nonce | xprv | --from phrase=-   (verify-nonce reads phrase=, entropy=, ms1= or seedqr=, not xprv=)
verify-nonce | wif | --from phrase=-   (verify-nonce reads phrase=, entropy=, ms1= or seedqr=, not wif=)
verify-nonce | bip38 | --from phrase=-   (verify-nonce reads phrase=, entropy=, ms1= or seedqr=, not bip38=)
verify-nonce | electrum-phrase | --from phrase=-   (verify-nonce reads phrase=, entropy=, ms1= or seedqr=, not electrum-phrase=)
verify-nonce | seedqr | --from seedqr=-
verify-nonce | minikey | --from phrase=-   (verify-nonce reads phrase=, entropy=, ms1= or seedqr=, not minikey=)
xpub-search address-of-seed | phrase | --from phrase=-
xpub-search address-of-seed | entropy | --from entropy=-
xpub-search address-of-seed | ms1 | --from ms1=-
xpub-search address-of-seed | xprv | --from phrase=-   (xpub-search address-of-seed reads phrase=, entropy=, ms1= or seedqr=, not xprv=)
xpub-search address-of-seed | wif | --from phrase=-   (xpub-search address-of-seed reads phrase=, entropy=, ms1= or seedqr=, not wif=)
xpub-search address-of-seed | bip38 | --from phrase=-   (xpub-search address-of-seed reads phrase=, entropy=, ms1= or seedqr=, not bip38=)
xpub-search address-of-seed | electrum-phrase | --from phrase=-   (xpub-search address-of-seed reads phrase=, entropy=, ms1= or seedqr=, not electrum-phrase=)
xpub-search address-of-seed | seedqr | --from seedqr=-
xpub-search address-of-seed | minikey | --from phrase=-   (xpub-search address-of-seed reads phrase=, entropy=, ms1= or seedqr=, not minikey=)
verify-bundle | phrase | --from phrase=-
verify-bundle | entropy | --from entropy=-
verify-bundle | ms1 | --from ms1=-
verify-bundle | xprv | --from phrase=-   (verify-bundle reads phrase=, entropy=, ms1= or seedqr=, not xprv=)
verify-bundle | wif | --from phrase=-   (verify-bundle reads phrase=, entropy=, ms1= or seedqr=, not wif=)
verify-bundle | bip38 | --from phrase=-   (verify-bundle reads phrase=, entropy=, ms1= or seedqr=, not bip38=)
verify-bundle | electrum-phrase | --from phrase=-   (verify-bundle reads phrase=, entropy=, ms1= or seedqr=, not electrum-phrase=)
verify-bundle | seedqr | --from seedqr=-
verify-bundle | minikey | --from phrase=-   (verify-bundle reads phrase=, entropy=, ms1= or seedqr=, not minikey=)
word-card | phrase | none on `mnemonic word-card`; see `mnemonic word-card --help`
word-card | entropy | none on `mnemonic word-card`; see `mnemonic word-card --help`
word-card | ms1 | none on `mnemonic word-card`; see `mnemonic word-card --help`
word-card | xprv | none on `mnemonic word-card`; see `mnemonic word-card --help`
word-card | wif | none on `mnemonic word-card`; see `mnemonic word-card --help`
word-card | bip38 | none on `mnemonic word-card`; see `mnemonic word-card --help`
word-card | electrum-phrase | none on `mnemonic word-card`; see `mnemonic word-card --help`
word-card | seedqr | none on `mnemonic word-card`; see `mnemonic word-card --help`
word-card | minikey | none on `mnemonic word-card`; see `mnemonic word-card --help`
bundle | phrase | none on `mnemonic bundle`; see `mnemonic bundle --help`
bundle | entropy | none on `mnemonic bundle`; see `mnemonic bundle --help`
bundle | ms1 | none on `mnemonic bundle`; see `mnemonic bundle --help`
bundle | xprv | none on `mnemonic bundle`; see `mnemonic bundle --help`
bundle | wif | none on `mnemonic bundle`; see `mnemonic bundle --help`
bundle | bip38 | none on `mnemonic bundle`; see `mnemonic bundle --help`
bundle | electrum-phrase | none on `mnemonic bundle`; see `mnemonic bundle --help`
bundle | seedqr | none on `mnemonic bundle`; see `mnemonic bundle --help`
bundle | minikey | none on `mnemonic bundle`; see `mnemonic bundle --help`
inspect | phrase | none on `mnemonic inspect`; see `mnemonic inspect --help`
inspect | entropy | none on `mnemonic inspect`; see `mnemonic inspect --help`
inspect | ms1 | none on `mnemonic inspect`; see `mnemonic inspect --help`
inspect | xprv | none on `mnemonic inspect`; see `mnemonic inspect --help`
inspect | wif | none on `mnemonic inspect`; see `mnemonic inspect --help`
inspect | bip38 | none on `mnemonic inspect`; see `mnemonic inspect --help`
inspect | electrum-phrase | none on `mnemonic inspect`; see `mnemonic inspect --help`
inspect | seedqr | none on `mnemonic inspect`; see `mnemonic inspect --help`
inspect | minikey | none on `mnemonic inspect`; see `mnemonic inspect --help`
seed-xor combine | phrase | none on `mnemonic seed-xor combine`; see `mnemonic seed-xor combine --help`
seed-xor combine | entropy | none on `mnemonic seed-xor combine`; see `mnemonic seed-xor combine --help`
seed-xor combine | ms1 | none on `mnemonic seed-xor combine`; see `mnemonic seed-xor combine --help`
seed-xor combine | xprv | none on `mnemonic seed-xor combine`; see `mnemonic seed-xor combine --help`
seed-xor combine | wif | none on `mnemonic seed-xor combine`; see `mnemonic seed-xor combine --help`
seed-xor combine | bip38 | none on `mnemonic seed-xor combine`; see `mnemonic seed-xor combine --help`
seed-xor combine | electrum-phrase | none on `mnemonic seed-xor combine`; see `mnemonic seed-xor combine --help`
seed-xor combine | seedqr | none on `mnemonic seed-xor combine`; see `mnemonic seed-xor combine --help`
seed-xor combine | minikey | none on `mnemonic seed-xor combine`; see `mnemonic seed-xor combine --help`
xpub-search path-of-xpub | phrase | none on `mnemonic xpub-search path-of-xpub`; see `mnemonic xpub-search path-of-xpub --help`
xpub-search path-of-xpub | entropy | none on `mnemonic xpub-search path-of-xpub`; see `mnemonic xpub-search path-of-xpub --help`
xpub-search path-of-xpub | ms1 | none on `mnemonic xpub-search path-of-xpub`; see `mnemonic xpub-search path-of-xpub --help`
xpub-search path-of-xpub | xprv | none on `mnemonic xpub-search path-of-xpub`; see `mnemonic xpub-search path-of-xpub --help`
xpub-search path-of-xpub | wif | none on `mnemonic xpub-search path-of-xpub`; see `mnemonic xpub-search path-of-xpub --help`
xpub-search path-of-xpub | bip38 | none on `mnemonic xpub-search path-of-xpub`; see `mnemonic xpub-search path-of-xpub --help`
xpub-search path-of-xpub | electrum-phrase | none on `mnemonic xpub-search path-of-xpub`; see `mnemonic xpub-search path-of-xpub --help`
xpub-search path-of-xpub | seedqr | none on `mnemonic xpub-search path-of-xpub`; see `mnemonic xpub-search path-of-xpub --help`
xpub-search path-of-xpub | minikey | none on `mnemonic xpub-search path-of-xpub`; see `mnemonic xpub-search path-of-xpub --help`
(no verb) | phrase | none on `mnemonic`; see `mnemonic --help`
(no verb) | entropy | none on `mnemonic`; see `mnemonic --help`
(no verb) | ms1 | none on `mnemonic`; see `mnemonic --help`
(no verb) | xprv | none on `mnemonic`; see `mnemonic --help`
(no verb) | wif | none on `mnemonic`; see `mnemonic --help`
(no verb) | bip38 | none on `mnemonic`; see `mnemonic --help`
(no verb) | electrum-phrase | none on `mnemonic`; see `mnemonic --help`
(no verb) | seedqr | none on `mnemonic`; see `mnemonic --help`
(no verb) | minikey | none on `mnemonic`; see `mnemonic --help`
```

Reference implementation (scratch, not committed): `/scratch/cache/arch-argvc-1130/tk-fix.diff` (`from_channel`, `verb_words`, `from_forms`, `share_channel_seed_xor`; `Cli` made `pub(crate)`). With it the harness gives `rows=180 fail=0` and the full toolkit suite passed (4937 run, 4937 passed, 31 skipped). The builder may write its own code; the texts above are what is binding.

## 3. RED rows

Every row below was RUN on origin/master `8ccdb258` (command per `/scratch/cache/fold-fix2-tk-master/target/debug/mnemonic`, stdin empty, values only the abandon/about vector and its signet derivations from the harness); the "today" column is that output. Each GREEN is asserted by the named test: exit 8, empty stdout, stderr contains the GREEN channel line, no echo of the value, and NO stderr line (trimmed) equal to the old channel (the whole line is compared, because the hint text itself contains `--from t=-`).

Test function names are the first column, exactly.

| test fn (row) | command | today (measured on master) | GREEN |
|---|---|---|---|
| `rtk5_seed_xor_entropy_share_channel_says_phrase` (R-tk5) | `mnemonic seed-xor combine --share entropy=<32 zero hex> --share phrase=- --shares 2` | rc 8; `--share entropy=-   (stdin, one share; or --share entropy=@env:VAR, once per share)`; remedy run: rc 64 | rc 8; the 2a line for entropy (with the convert hint) |
| `rtk5_seed_xor_ms1_share_channel_says_phrase` (R-tk5b) | `mnemonic seed-xor combine --share ms1=<ms1 text> --share phrase=- --shares 2` | rc 8; `--share ms1=-   (...)`; remedy rc 64 | rc 8; the 2a line for ms1 (with the convert hint) |
| `rtk5_seed_xor_xprv_share_channel_says_phrase` (R-tk5x, M1 no-hint case) | `mnemonic seed-xor combine --share xprv=<tprv> --share phrase=- --shares 2` | rc 8; `--share xprv=-   (...)`; remedy rc 64 | rc 8; the 2a line for xprv (no hint) |
| `seed_xor_combine_share_on_argv_is_refused` (R-tk5g, guard, exists, passes today) | `seed-xor combine --share phrase=<12 words> ... --shares 3` | rc 8; `--share phrase=@env:VAR` | unchanged |
| `rtk5f_seed_xor_split_entropy` | `mnemonic seed-xor split --shares 2` `--from entropy=<value>` | rc 8; `--from entropy=-`; printed remedy run: rc 64 | rc 8; `--from phrase=-   (seed-xor split reads phrase= only, not entropy=; mnemonic convert --from entropy=- --to phrase prints one)` |
| `rtk5f_seed_xor_split_xprv` | `mnemonic seed-xor split --shares 2` `--from xprv=<value>` | rc 8; `--from xprv=-`; printed remedy run: rc 64 | rc 8; `--from phrase=-   (seed-xor split reads phrase= only, not xprv=)` |
| `rtk5f_final_word_entropy` | `mnemonic final-word` `--from entropy=<value>` | rc 8; `--from entropy=-`; printed remedy run: rc 64 | rc 8; `--from phrase=-   (final-word reads phrase= only, not entropy=)` |
| `rtk5f_seedqr_encode_entropy` | `mnemonic seedqr encode` `--from entropy=<value>` | rc 8; `--from entropy=-`; printed remedy run: rc 64 | rc 8; `--from phrase=-   (seedqr encode reads phrase= only, not entropy=; mnemonic convert --from entropy=- --to phrase prints one)` |
| `rtk5f_ms_shares_split_ms1` | `mnemonic ms-shares split --threshold 2 --shares 3` `--from ms1=<value>` | rc 8; `--from ms1=-`; printed remedy run: rc 64 | rc 8; `--from phrase=-   (ms-shares split reads phrase= or entropy=, not ms1=; mnemonic convert --from ms1=- --to phrase prints one)` |
| `rtk5f_slip39_split_xprv` | `mnemonic slip39 split --group-threshold 1 --group 3,2` `--from xprv=<value>` | rc 8; `--from xprv=-`; printed remedy run: rc 64 | rc 8; `--from phrase=-   (slip39 split reads phrase= or entropy=, not xprv=)` |
| `rtk5f_seedqr_decode_phrase` | `mnemonic seedqr decode` `--from phrase=<value>` | rc 8; `--from phrase=-`; printed remedy run: rc 64 | rc 8; `--from seedqr=-   (seedqr decode reads seedqr= only, not phrase=)` |
| `rtk5f_derive_child_entropy` | `mnemonic derive-child --application bip39 --length 12 --index 0 --network signet` `--from entropy=<value>` | rc 8; `--from entropy=-`; printed remedy run: rc 64 | rc 8; `--from phrase=-   (derive-child reads phrase= or xprv=, not entropy=; mnemonic convert --from entropy=- --to phrase prints one)` |
| `rtk5f_addresses_ms1` | `mnemonic addresses --address-type p2wpkh --network signet --count 1` `--from ms1=<value>` | rc 8; `--from ms1=-`; printed remedy run: rc 64 | rc 8; `--from phrase=-   (addresses reads phrase=, entropy=, seedqr=, electrum-phrase= or xpub=, not ms1=; mnemonic convert --from ms1=- --to phrase prints one)` |
| `rtk5f_restore_xprv` | `mnemonic restore --network signet` `--from xprv=<value>` | rc 8; `--from xprv=-`; printed remedy run: rc 2 | rc 8; `--from phrase=-   (restore reads phrase=, entropy=, ms1= or seedqr=, not xprv=)` |
| `rtk5f_verify_bundle_xprv` | `mnemonic verify-bundle --network signet` `--from xprv=<value>` | rc 8; `--from xprv=-`; printed remedy run: rc n/a | rc 8; `--from phrase=-   (verify-bundle reads phrase=, entropy=, ms1= or seedqr=, not xprv=)` |
| `rtk5f_verify_nonce_xprv` | `mnemonic verify-nonce --psbt arch-no-such.psbt` `--from xprv=<value>` | rc 8; `--from xprv=-`; printed remedy run: rc 2 | rc 8; `--from phrase=-   (verify-nonce reads phrase=, entropy=, ms1= or seedqr=, not xprv=)` |
| `rtk5f_xpub_search_address_of_seed_xprv` | `mnemonic xpub-search address-of-seed --target-address tb1q6rz28mcfaxtmd6v789l9rrlrusdprr9pqcpvkl --network signet --from phrase=@env:ARCH_P2` `--from xprv=<value>` | rc 8; `--from xprv=-`; printed remedy run: rc 2 | rc 8; `--from phrase=-   (xpub-search address-of-seed reads phrase=, entropy=, ms1= or seedqr=, not xprv=)` |
| `rtk5f_word_card_phrase` | `mnemonic word-card` `--from phrase=<value>` | rc 8; `--from phrase=-`; printed remedy run: rc 2 | rc 8; ``none on `mnemonic word-card`; see `mnemonic word-card --help``` |
| `rtk5f_bundle_phrase` | `mnemonic bundle --network signet` `--from phrase=<value>` | rc 8; `--from phrase=-`; printed remedy run: rc 64 | rc 8; ``none on `mnemonic bundle`; see `mnemonic bundle --help``` |
| `rtk5f_inspect_phrase` | `mnemonic inspect` `--from phrase=<value>` | rc 8; `--from phrase=-`; printed remedy run: rc 64 | rc 8; ``none on `mnemonic inspect`; see `mnemonic inspect --help``` |
| `rtk5f_xpub_search_path_of_xpub_phrase` | `mnemonic xpub-search path-of-xpub` `--from phrase=<value>` | rc 8; `--from phrase=-`; printed remedy run: rc 64 | rc 8; ``none on `mnemonic xpub-search path-of-xpub`; see `mnemonic xpub-search path-of-xpub --help``` |
| `rtk5f_no_verb_entropy` | `mnemonic` `--from entropy=<value>` | rc 8; `--from entropy=-`; printed remedy run: rc 64 | rc 8; ``none on `mnemonic`; see `mnemonic --help``` |
| `rtk5f_bundle_shapeless_from` | `mnemonic bundle --network signet --from "<12 test words>"` | rc 8; `--from phrase=-`; printed remedy run: rc 64 `unexpected argument '--from' found` | rc 8; ``none on `mnemonic bundle`; see `mnemonic bundle --help` `` |
| `rtk5f_no_verb_shapeless_from` | `mnemonic --from "<12 test words>"` | rc 8; `--from phrase=-`; printed remedy run: rc 64 | rc 8; ``none on `mnemonic`; see `mnemonic --help` `` (the value is the first non-dash token, so this also pins rule 1) |
| `rtk5f_convert_unchanged` (guard, passes today) | `mnemonic convert --to fingerprint --scheme bip84 --network signet --from xprv=<tprv>` | rc 8; `--from xprv=-` | unchanged |

The 20 `--from` rows (one CLI test per verb; `seed-xor split` has two; the two `*_shapeless_from` rows pin the shapeless arm, a value with no `node=`, on a FORMS-none V, `bundle`, and on the empty V) cover the six rows of rv I1 plus the others the architect named: `seedqr decode --from phrase=`, `restore --from xprv=`, `word-card --from phrase=`, `bundle --from phrase=`, the bare `mnemonic --from entropy=`, and `seed-xor combine --share ms1=`. In the `xpub-search address-of-seed` row the command is the harness's (its own valid `--from phrase=@env:ARCH_P2`, `ARCH_P2="zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong"` exported, comes first and the typed `--from` follows). On `verify-nonce` the printed remedy run on GREEN exits 32 (the harness's `arch-no-such.psbt`; not 64, no form rejection), and on `verify-bundle` the remedy is judged by code only (no template cards in the harness: the form is one `restore.rs:1224` reads). Full master output (140 of 180 cells fail as printed): `/scratch/cache/fold-fix2-tk-master/m2-master.txt`.

## 4. Tests that change

New tests (the rows' test names are the first column of section 3; helpers: `assert_refused` in `crates/mnemonic-toolkit/tests/cli_argv_secrets_f688.rs`, which already checks exit 8, empty stdout, the channel substring and no echo of the value):

- the 24 CLI tests of section 3 (3 `--share`, 20 `--from`, 1 convert guard), in `cli_argv_secrets_f688.rs`;
- unit, in `argv_guard.rs` tests: `rtk5m_share_channel_all_nine_tokens` (M2: loops all 9 `SECRET_NODE_TYPES_ARGV` tokens and asserts the exact 2a line for each, so a token added to the table fails here until the rule covers it); `rtk5f_from_channel_all_verbs_all_tokens` (loops every FORMS key plus `convert`, `word-card`, `bundle`, `inspect`, `seed-xor combine`, `xpub-search path-of-xpub` and the empty V, each x the 9 tokens, asserting the exact line of 2b item 4: 171 cells, and each also with no token (t = None, a shapeless value) for all 19 V: expected `--from F=-` (F = FORMS(V)[0]; `phrase` for `convert`, `seedqr` for `seedqr decode`) or the V's `none on` line; 171 + 19 = 190 cells); `rtk5f_from_forms_keys_match_clap_tree` (the set of subcommand paths in `Cli::command()` that declare `--from` equals FORMS' keys plus `convert` and `word-card`);
- CLI, `rtk5f_from_matrix_accept_iff_in_forms`: for every V x token except `verify-bundle`, run `printf '%s\n' <valid value> | mnemonic <V args> --from t=-` (`final-word` takes 11 words) and assert accepted iff t is in FORMS(V), where accepted = rc != 64 and no stderr line matches `recognized HRP prefix|only accepts|accepts only|not a seed|not supported by|must be xprv=|unexpected argument|word count|got [0-9]+ words`. Run each printed channel and hint the same way, with the same verdict. `verify-bundle` is excluded from the run half; a unit test asserts that its FORMS row equals the NodeType set at restore.rs:1224.
- No existing test changes: `seed_xor_combine_share_on_argv_is_refused` (line 140) and the unit tests at `argv_guard.rs:884-917` expect `phrase=` and stay green.

## 5. Manual

`grep -rn "share entropy=-\|share ms1=-" docs/manual/src crates design` (this FIX excluded) finds nothing, and the refusal text is not quoted in `docs/manual` or `docs/manual-gui`. The manual states the `phrase=` channel at `docs/manual/src/40-cli-reference/41-mnemonic.md:80`. No flag or help text changes, so no manual lockstep.

## 6. Coupling

PR tk#239's fold must carry the same change (`k` is always `phrase=` for `--share`, and the `--from` rule), since tk 0.108.0 ships before #239 and master needs it too (`status/w4-decisions-1130.md`, REVISED 09:00).
