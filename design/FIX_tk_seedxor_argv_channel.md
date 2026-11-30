# FIX: seed-xor's argv refusal prints a channel that fails as printed (R-tk5)

Small-fix track. Branch `fix/tk-seedxor-channel-1130`, base `origin/master` `3deff36b` (toolkit v0.107.1). Author: Claude Sonnet 5.5 (`claude-sonnet-5-5`).
Source: `design/agent-reports/architect-argv-batch5-1130.md` (coordinator repo), row R-tk5 and the Q3 note. Grade: **C** (a refusal whose printed remedy fails; present on released v0.107.1).

This document changes no code. The fix and test are the builder's.

## 1. Defect

`crates/mnemonic-toolkit/src/argv_guard.rs:269-273` (`channel_for`, arm `("--share", Some("seed-xor"))`) builds the channel line from the TYPED subkey (`subkey_form`, default `phrase=`). seed-xor reads only `phrase=` (`seed-xor only accepts phrase=<value> or phrase=-`), so for a share typed `entropy=<hex>` or `ms1=<card>` the refusal prints a remedy that exits 64 as printed.

Measured on origin/master `3deff36b` (debug binary, `PATH=$HOME/.cargo/bin`, cargo 1.85.0):

    $ mnemonic seed-xor combine --share entropy=00000000000000000000000000000000 --share phrase=- --shares 2   (stdin empty)
    mnemonic: argument 3 on ARGV (--share entropy=) is raw seed entropy. Nothing about it is printed here.
        ...
        Use a private channel instead -- these exist today:
            --share entropy=-   (stdin, one share; or --share entropy=@env:VAR, once per share)
    exit 8

    $ mnemonic seed-xor combine --share ms1=ms1xxxx --share phrase=- --shares 2
    mnemonic: argument 3 on ARGV (--share ms1=) is a codex32 (ms1) card -- seed-equivalent. ...
            --share ms1=-   (stdin, one share; or --share ms1=@env:VAR, once per share)
    exit 8

## 2. The text (decided, from the architect's R-tk5 row)

For `--share` on `seed-xor`, the channel line is always, whatever the typed subkey:

    --share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share)

The arm becomes a fixed string; `subkey_form` is no longer read there. Nothing else about the refusal changes (exit 8, header, purge block, "nothing about it is printed").

## 3. RED rows

| row | command (`mnemonic ...`, stdin empty) | today (measured) | GREEN |
|---|---|---|---|
| R-tk5 | `seed-xor combine --share entropy=<32 zero hex> --share phrase=- --shares 2` | exit 8; channel `--share entropy=-   (stdin, one share; or --share entropy=@env:VAR, once per share)` | exit 8; channel `--share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share)`; no `entropy=-` anywhere |
| R-tk5b | `seed-xor combine --share ms1=<any ms1 text> --share phrase=- --shares 2` | exit 8; channel `--share ms1=-   (...)` | exit 8; same `phrase=` channel line as R-tk5; no `ms1=-` |
| R-tk5g (guard, passes today) | `seed-xor combine --share phrase=<12 words> ... --shares 3` (existing `seed_xor_combine_share_on_argv_is_refused`) | exit 8; `--share phrase=@env:VAR` | unchanged |

R-tk5b is the same code path as R-tk5 and is measured above; the architect's table lists R-tk5 only (R-tk4's GREEN, exit 64 and no 8, belongs to the #239 fold, not to this FIX).

## 4. Tests that change

- Add to `crates/mnemonic-toolkit/tests/cli_argv_secrets_f688.rs` (uses `assert_refused`): test functions `rtk5_seed_xor_entropy_share_channel_says_phrase` and `rtk5_seed_xor_ms1_share_channel_says_phrase`. Each asserts exit 8, stderr contains the exact line of section 2, and does not contain `--share entropy=-` / `--share ms1=-`. (Names follow the TRACE row; the builder keeps them.)
- No existing test changes: `seed_xor_combine_share_on_argv_is_refused` (line 140) already expects `phrase=@env:VAR`.

## 5. Manual

`grep -rn "share entropy=-\|share ms1=-" docs/manual/src crates design` finds nothing. The manual already states the `phrase=` channel (`docs/manual/src/40-cli-reference/41-mnemonic.md:80`: `--share phrase=-` and `--share phrase=@env:VAR`). No manual line shows the old channel, so no manual edit. No flag or help text changes.

## 6. Coupling

PR tk#239's fold must carry the same change (the architect's Q3 fold: "k is always `phrase=`"), since tk 0.108.0 ships before #239 and master needs it too.
