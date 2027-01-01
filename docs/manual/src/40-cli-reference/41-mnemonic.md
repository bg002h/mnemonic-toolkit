# `mnemonic` reference

<!-- cspell:ignore Cbhr -->

The integration-layer CLI for the m-format constellation. The subcommands:
[`bundle`](#mnemonic-bundle), [`verify-bundle`](#mnemonic-verify-bundle),
[`convert`](#mnemonic-convert), [`export-wallet`](#mnemonic-export-wallet),
[`restore`](#mnemonic-restore),
[`import-wallet`](#mnemonic-import-wallet),
[`derive-child`](#mnemonic-derive-child),
[`electrum-decrypt`](#mnemonic-electrum-decrypt),
[`final-word`](#mnemonic-final-word), [`seed-xor`](#mnemonic-seed-xor),
[`seedqr`](#mnemonic-seedqr), [`slip39`](#mnemonic-slip39),
[`ms-shares`](#mnemonic-ms-shares),
[`nostr`](#mnemonic-nostr), [`silent-payment`](#mnemonic-silent-payment),
[`addresses`](#mnemonic-addresses),
[`decode-address`](#mnemonic-decode-address),
[`verify-message`](#mnemonic-verify-message),
[`verify-nonce`](#mnemonic-verify-nonce), [`repair`](#mnemonic-repair),
[`inspect`](#mnemonic-inspect), [`compare-cost`](#mnemonic-compare-cost),
[`xpub-search`](#mnemonic-xpub-search),
[`build-descriptor`](#mnemonic-build-descriptor), and
[`gui-schema`](#mnemonic-gui-schema) (introspection only, no user-facing
semantics). Run any with `--help` for the authoritative flag set; this
reference tracks the current release.

> **Recovering a forgotten BIP-39 passphrase.** If you have your seed
> words (entropy) but not the BIP-39 passphrase (the optional "25th
> word"): a BIP-39 passphrase has no internal verifier — every candidate
> yields a valid-looking wallet — so correctness is only definable against
> a value you already know (an address, xpub, or master-fingerprint). If
> you have a **list of likely passphrases**, `mnemonic xpub-search
> passphrase-of-xpub --passphrase-candidates-file <file> --target-xpub <a
> known xpub>` (see [that mode](#mnemonic-xpub-search-passphrase-of-xpub))
> tests each candidate against that known value. To **generate or mutate a
> keyspace** (wordlists, masks, typo models), `mnemonic` does not — an
> external open-source tool does:
> [**btcrecover**](https://github.com/3rdIteration/btcrecover) (maintained
> fork; [original](https://github.com/gurnec/btcrecover)) searches
> passphrase candidates and confirms each by deriving an address / xpub /
> master-fingerprint at common default paths and matching your known
> value. Pointer current as of 2026-05-25; run untrusted recovery tools
> offline, on an air-gapped machine. This mirrors the `mnemonic --help`
> footer.

## Secret material on argv is REFUSED {#argv-refusal}

**`mnemonic` will not accept most secret material as a command-line
argument** (a phrase, a passphrase, entropy, a key). It refuses at **exit
8**, before the command line is parsed — nothing is
read, nothing is written, and the argument parser never sees the value.

Why the refusal exists: argv is **public**. It is visible in
`/proc/<pid>/cmdline` to every user of the machine, it shows up in `ps`, and
your shell writes it into its history file. A seed pasted there survives
long after the command finished.

The refusal names the **class** of what it found and its **position** on
the command line, never the value or its length, and prints what to do about the copy in your shell's history: the
safe way for a secret that guards real money is a new one, since copies can stay behind that nobody finds. It gives
one line for bash and zsh and two for fish to take the command out (in fish, answer with the number of every line that
shows the command, each typed twice with two dots, as in `1..1` or `1..1 2..2`), and says that this does not prove that
the secret is gone. Look for the command, never for the secret. Type the steps in the shell in which you typed the
command: a shell started inside another one, and one reached by ssh, su or sudo, has a history of its own.

### The private channels

| you were passing | pass this instead |
|---|---|
| `--from <node>=<value>` | `--from <node>=-` and pipe the value on stdin |
| `--slot @N.<subkey>=<value>` | `--slot @N.<subkey>=-` (one per invocation), or `--slot @N.<subkey>=@env:VAR` |
| `--passphrase <value>` | `--passphrase -` or `--passphrase-stdin` (stdin), or `--passphrase @env:VAR` |
| `--bip38-passphrase <value>` | `--bip38-passphrase -` or `--bip38-passphrase-stdin` (stdin), or `--bip38-passphrase @env:VAR` |
| `--decrypt-password <value>` | `--decrypt-password -` or `--decrypt-password-stdin` (stdin), `--decrypt-password @env:VAR`, or `--decrypt-password-file` |
| `--phrase <value>` | `--phrase-stdin` |
| `--secret <value>` | `--secret-stdin` |
| `--digits <value>` | `--digits -` |
| `--ms1 <value>` (on `inspect` / `repair`) | `--ms1 -`, or `--ms1 @env:VAR` (warned, not refused, on argv) |
| `--ms1 <value>` (on `xpub-search`) | `--ms1-stdin` (warned, not refused, on argv) |
| `--ms1 <value>` (on `verify-bundle`) | `--ms1 -` (one card on stdin), or `--ms1 @env:VAR` (warned, not refused, on argv) |
| `--ms1 <value>` (on `import-wallet`) | `--ms1 @env:VAR` (warned, not refused, on argv) |
| `--share <value>` (on `ms-shares combine`) | `--share -` (one share on stdin) and `--share @env:VAR` for each further share (an ms1 share is warned, not refused, on argv) |
| `--share <value>` (on `slip39 combine`) | `--share -` (one share on stdin) and `--share @env:VAR` for each further share |
| `--share phrase=<value>` (on `seed-xor combine`) | `--share phrase=-` (one share on stdin) and `--share phrase=@env:VAR` for each further share |

Only **one** input per invocation can come from stdin. When a command
needs two or more secrets at once — a multi-cosigner `bundle`, or
`ms-shares combine` with K ≥ 2 shares — use the `@env:VAR` sentinel or
[`@fd:N`](#fd-values) where the flag supports it, or `--allow-argv-secret`. When another argument on
the same command line already reads stdin, or another refused argument's
channel needs it, the refusal names only the `@env:VAR` form for
`--passphrase`, `--bip38-passphrase` and `--decrypt-password`.

`@env:VAR`, on every flag that accepts it, means the value of `VAR`: a variable whose value is
`-` is that one-character value, never a request to read stdin.

#### A second secret on a descriptor of its own: `@fd:N` {#fd-values}

Every flag that accepts `@env:VAR` accepts `@fd:N` in the same place (Linux,
macOS and other Unix systems). The secret is read from the open file descriptor
`N` of `mnemonic`, to its end. It never stands in a variable. It is meant for a
program that runs `mnemonic`. In Bash or Zsh it can be used by hand too, here
with a password manager:

```sh
mnemonic bundle --network mainnet --scheme bip84 \
  --slot @0.phrase=- --passphrase @fd:3 3< <(pass show wallet-passphrase)
```

- `N` is a plain number, 3 or higher. The descriptor must be open when
  `mnemonic` starts, and it must be a pipe, a socket or a file, not a terminal.
  It must be a blocking one, or be written and closed before `mnemonic` starts.
- Each secret needs a descriptor of its own (`@fd:3`, `@fd:4`).
- One trailing newline (`\n` or `\r\n`) is removed, then the text is used like
  the value of a variable. It must be UTF-8, 1 MiB at most.
- An empty descriptor is refused, also for a passphrase: if the program that was
  to give the passphrase failed, the wallet without a passphrase must not come
  out in its place.

| what is wrong | exit code |
|---|---|
| descriptor `N` was not open, or could not be read | 32 |
| it held nothing, more than 1 MiB, or no valid UTF-8 | 2 |
| a descriptor named twice, a terminal, or Windows | 64 |
| no plain number of 3 or higher after `@fd:`: it is taken for a secret typed on the command line | 8, with `--allow-argv-secret` 64 |

A command that `mnemonic` prints for another run names the same descriptors.
Give them again. `xpub-search address-of-seed` names stdin or a variable instead.

#### A file or a variable that holds a secret {#secret-files}

**A variable.** A typed `export` line goes into the shell's history, with the
value in it. In Bash or Zsh, let the shell ask for the value instead;
it is not shown while you type:

```sh
printf 'Passphrase: ' >&2
IFS= read -rs PASS
export PASS
```

`unset PASS` clears it when you are done. So does closing the terminal.

**A file.** The output of `bundle` holds the `ms1` cards: such a file is worth
as much as the seed. So is a file of shares, of seed words or of passphrases.
Paste the secret on stdin where you can. Where you need a file, make it in a
new private directory in memory (Linux):

```sh
umask 077
dir=$(mktemp -d -p /dev/shm)
```

`umask 077` makes every file that this shell creates yours alone. `/dev/shm`
is memory: a restart empties it. Turn swap off first (`sudo swapoff -a`),
else a part of it can reach the disk. A fixed name in `/tmp`, such as
`/tmp/shares.txt`, is worse: other users of the machine know where to look.

Delete the directory as soon as the plates are checked:

```sh
rm -r "$dir"
```

**A file that was on a disk.** `rm` takes away the name and leaves the bytes.
`shred -u <file>` (Linux) writes over them first, which works on a magnetic
disk with a plain file system. On an SSD, a USB stick, or a file system that
keeps old versions (btrfs, ZFS, APFS), no program can promise that: treat that
disk as one that holds the secret. Look also for copies in a backup, a sync
folder and the undo files of an editor.

Watch-only material (`--from xpub=`, `--slot @N.xpub=`, `mk1` and `md1`
cards) is **not** refused: a leak there costs privacy, not the money.

An unquoted phrase is refused too: twelve or more arguments in a row that
are each a word of one BIP-39 wordlist. The refusal names the first and
last position (`arguments 2 through 13 on ARGV (unquoted) are a BIP-39
phrase`), never a word, and exits `8`. The verb itself never counts. A single word is never
refused, and `word-card --decode <WORD>...` is exempt (Word-Card words
carry public material).

**An `ms1` share, an `mt1` string and a raw transaction on argv are warned
about, not refused** (the value-shape layer). Any argument that holds an
`ms1` card (`ms1` and bech32 characters, 48 or more in all, with spaces, `-`
and `,` dropped): alone, several in one argument, or among other text such as
a label. So is a card typed with up to four wrong characters. A value that is such a card, an `mt1`
string or prefix, or a raw transaction or PSBT (100 or more hex digits, `0x`
or `0X` stripped, and PSBTs; only `verify-message --message` takes such hex)
is used as given, exactly as if it had come from a private channel, and the
verb answers with its own output and exit code, never `8` for the value
being on argv. On stderr, before anything else, one line per argument, in
argument order:

```text
warning: argument 3 (50 characters) looks like a secret (an ms1 share); it is now in your shell history. It was taken as ms1 input.
  Use a private channel next time:
        --ms1 -   (stdin; or --ms1 @env:VAR, or --ms1 --in FILE)

  While a command runs, every user of this machine can read its arguments (`ps`, /proc/$PID/cmdline), and `mnemonic` cannot prevent that. Your shell has ALREADY written the line to its history. If other people have accounts here, treat the secret as seen.
  YOUR SHELL MAY HAVE KEPT THIS COMMAND, WITH THE SECRET, IN ITS HISTORY. ...
```

A bearer string (`mt1` or a transaction) reads `looks like a bearer string
(a signed transaction, a PSBT or an mt1 string)`. The line ends `It was
taken as ms1 input.` (or `mt1 input.`) when the value was handed to the
reader that reads it, and `It was not taken as ...; the channel below names
what reads it.` when it was not (a verb that reads no such card, or a refusal
before the read, such as a clap error). The warning names only the
position and the length, never the value, and a call prints the channel
lines (sorted, one per kind) and **one** history block. Where no channel
reads the value it says so: ``none on `mnemonic <verb>`; `mt encode --in
FILE` (or `mt encode < FILE`) reads a signed raw transaction or a finalized
PSBT``. On `restore` and `verify-nonce` an ms1 card is read only as the `--from ms1=` value: there the line ends `It was taken as ms1 input.`; in any other argument of those verbs it ends `It was not taken as ms1 input; ...`. Both name the channel `--from ms1=-   (stdin; or --from ms1=@env:VAR)`. If the flag-keyed guard then refuses the same call (`8`, for a
phrase or passphrase on argv), its refusal follows the channel lines and
carries the call's one history block.

An argument that holds an `ms1` card but is not one (two cards, `share: ms1...`)
gets the same warning and history block; the verb then accepts or refuses it
exactly as it would have without the warning. An argument that holds a BIP-39
phrase (twelve or more words of one wordlist in a row), where the flag-keyed
guard did not already judge it, is warned about too: `looks like a secret (a
BIP-39 phrase)`, `It was not taken as phrase input; ...`, with the verb's
phrase channel. The words may be joined by spaces, `, ; : = - _ . /` or plain
numbers. `word-card` is exempt.

An `ms1` card typed unquoted in groups, or a phrase typed unquoted under
`--allow-argv-secret`, is spread over several arguments. When no single argument
holds a secret and the call is not refused, one warning names the range:
`warning: arguments 2 through 14 look like a secret (an ms1 share); ...`.

Every warning and the refusal carry this sentence before the history block:

```text
  While a command runs, every user of this machine can read its arguments (`ps`, /proc/$PID/cmdline), and `mnemonic` cannot prevent that. Your shell has ALREADY written the line to its history. If other people have accounts here, treat the secret as seen.
```

The history block says that for a secret that guards real money the safe way is
a new one, gives the line for bash and zsh and the line for fish that take the
command out (on macOS, four more lines open the main history file by name and delete the copies that Terminal keeps), and
says that this does not prove that the secret is gone. The line for fish names
`mnemonic <verb>` in a warning about a known verb, and `mnemonic` alone in the
refusal.

When an argument of the call holds a line break, this line precedes the history
block, in the warning and in the refusal:

```text
  A line break was typed inside an argument of that command, so bash and zsh keep it on more than one line: delete every one of them.
```

A value with **no `=`** on `--from`, `--slot` or `seed-xor combine --share`
(for example a bare phrase) is refused the same way, reported as "secret key
material" and answered with that flag's `<node>=-` channel. Without this the
flag's own parser would reject the value and print it back in its error
message. `-`, `@env:VAR` and an empty value carry no material and are not
refused. A value whose node (`--from`, `--share`) or `@N.<subkey>` (`--slot`) is not one the flag accepts is refused the same way.

### How `--passphrase` is read (every subcommand)

The same rule holds on every subcommand that takes `--passphrase`
(`addresses`, `restore`, `derive-child`, `bundle`, `verify-bundle`,
`convert`, `silent-payment`, `slip39 split` / `combine`, and the seed-taking
`xpub-search` modes), and in `ms derive`. The same rule, with its own flag
names, holds for `convert --bip38-passphrase` / `--bip38-passphrase-stdin`
and for `import-wallet` / `electrum-decrypt --decrypt-password` /
`--decrypt-password-stdin`:

| you write | the passphrase is |
|---|---|
| nothing | empty (the no-passphrase wallet) |
| `--passphrase-stdin` | stdin, with exactly **one** trailing newline (`\n` or `\r\n`) removed; every other byte kept (but see *A space at an end* below) |
| `--passphrase -` | the same as `--passphrase-stdin`, byte for byte |
| `--passphrase @env:VAR` | the value of `VAR`, resolved once, with the same one-newline rule. `VAR` unset, not valid UTF-8, or not a valid name (`[A-Z_][A-Z0-9_]*`) is an error naming it (unset: exit 32; not a valid name: exit 64; not UTF-8: exit 2); set but empty is the empty passphrase (warned, see below) |
| `--passphrase @fd:N` | what the open descriptor `N` holds, with the same one-newline rule; an empty one is an error (see [`@fd:N`](#fd-values)) |
| `--passphrase <anything else>` | refused as argv material (exit 8) unless `--allow-argv-secret` is given; with it, that string, verbatim (but see *A space at an end* below), plus one stderr line: `warning: secret material on argv (--passphrase) — read it privately with --passphrase - or --passphrase-stdin (stdin), or --passphrase @env:VAR (environment variable)` |

A passphrase that differs by one byte is a different wallet, so a second
trailing newline, interior newlines and interior spaces are all kept; for a
space at an end see below. A command that reads (`restore`, `verify-bundle`, `slip39 combine`,
`xpub-search`) and gets a passphrase with a line break, another control
character or a character that cannot be seen (a zero-width space, a soft hyphen)
prints a stderr `warning:` that names it: it is used as it is, and it opens
another wallet than the text without it. Only the exact value `-` is stdin: a dash padded with a space or tab is a literal.
`--passphrase -` beside another input read from stdin is refused (one
stdin per invocation) — including a file path that is stdin, such as
`--secret-file -`, `--secret-file /dev/stdin` or `--import-json -` — as is `--passphrase -`
together with `--passphrase-stdin`. Since F-687 there is no way to pass the one-character
passphrase `-`, or one beginning `@env:` or `@fd:`, on the command line; pipe it on
stdin instead. As a separate argument, a value that begins with `-` (other
than `-` itself) is a usage error (exit 64); write `--passphrase=<value>`.

**`bundle`, `slip39 split`, `derive-child`, `silent-payment`, `addresses` and
`convert` take a passphrase of 1 to 100 printable ASCII characters**: letters,
digits, punctuation and spaces. What they give is kept, paid to or built on (a
backup, child words, addresses, keys), so the passphrase must be one that you can
write down, and type again on another device. They stop with exit 8 and print
nothing. The message names the place, and the character if it cannot be seen:

```text
error: the passphrase from stdin holds a zero-width space (U+200B) at character 7, so it was not used. A command that makes something takes a passphrase of 1 to 100 printable ASCII characters: letters, digits, punctuation and spaces. The commands that read what was made with another one still take it: `restore`, `verify-bundle`, `slip39 combine` and `xpub-search`. None of them gives a private key, a BIP-85 child or a silent-payment address: if you made one of those with this passphrase, the release 0.113.1 of mnemonic makes it again.
```

No flag lifts this limit. If you have a wallet with another passphrase, the
commands that read still take it. They do not give a private key, a BIP-85 child
or a silent-payment address: if you made one of those with such a passphrase, the
release 0.113.1 of `mnemonic` makes it again. `addresses` takes it for an `electrum-phrase=`
source, which no other command reads. Where the passphrase plays no part, nothing
is refused: `derive-child` and `silent-payment` ignore it for an xprv or tprv, and
`convert` refuses only when an output is derived from it (not for `--to entropy`
or `--to ms1`, and not for `--bip38-passphrase`).

**The same commands refuse a space at an end.** Nobody can see it on paper or on a
screen:

```text
error: the passphrase from stdin begins or ends with spaces, tabs or a byte-order mark, so it was not used. Remove them; or, if they are part of the passphrase, give --passphrase-exact, here and every time this passphrase is read.
```

With `--passphrase-exact` the passphrase is used exactly as given. Write down
that it has a space at an end: every later command needs the flag too. `bundle`
and `slip39 split` print a note that says so.

**A space at an end, when a command reads.** `restore`, `verify-bundle`,
`verify-nonce`, `slip39 combine` and the `xpub-search` commands remove spaces,
tabs and a byte-order mark at both ends of the passphrase, from every source
alike, and say so on stderr:

```text
mnemonic: the passphrase from stdin began or ended with spaces, tabs or a byte-order mark; they were removed. If they are part of the passphrase, give --passphrase-exact; it then keeps them on every passphrase of this command.
```

The wallet they open is that of the passphrase without them. If it is not yours,
and your passphrase does have a space at an end, run the command again with
`--passphrase-exact`. A passphrase of nothing else is refused (exit 8). A list
for `--passphrase-candidates-file` is different: each line is tried exactly as
it is.

**An empty passphrase from a private channel is announced, not refused.**
When `-`, `--passphrase-stdin` or `@env:VAR` yields an empty value (empty
stdin, a lone newline, an empty variable), one stderr line says so and the
command proceeds with the empty value — for `--passphrase`, the
no-passphrase wallet:

```text
warning: --passphrase from stdin is empty; proceeding with the EMPTY passphrase
warning: --passphrase from environment variable PP is empty; proceeding with the EMPTY passphrase
```

**On a terminal, you are prompted.** When the passphrase is read from stdin
and stdin is a terminal, `Enter passphrase:` (for the other flags,
`Enter BIP-38 passphrase:` / `Enter decryption password:`) is printed on
stderr, what you type is not echoed (where the terminal allows; otherwise
the prompt adds `(input will be visible)`), and one line is read — press
Enter, not Ctrl-D. Ctrl-C at the prompt restores the terminal's echo before
the command exits (by the signal, status 130 in a shell); so do SIGTERM,
SIGHUP and SIGQUIT. Anything already typed or pasted after that one line —
the rest of a multi-line paste, or type-ahead — is read (for 0.1 s after
input stops) and discarded, so the shell never runs it or records it in its
history. Stderr shows one line naming how many lines were discarded and
none of their text (no preview, no word or character counts), so a pasted
secret never reaches the screen or the scrollback:

```text
note: discarded 2 line(s) typed after the passphrase (not run, not used; not shown)
```

**The prompt asks once, and a slip in a passphrase raises no error:** it opens another
wallet. After such a prompt `bundle` therefore ends with a `note:` that names
`mnemonic verify-bundle` and the options to give it. Run that command before you stamp a
plate: it asks for the passphrase again, and ends with exit 1 when the two differ. Two
card sets get no such note: `bundle --import-json` compares the passphrase with the keys
of the file itself, and a set without an ms1 card holds no passphrase. For a taproot
template that `restore` cannot rebuild, the note says to run `bundle` again and to
compare the two wallet-ids.

With stdin a pipe or file nothing is printed and nothing beyond what the
command consumes is read.
`verify-bundle --ms1 -` reads its ms1 the same way (`Enter ms1:`, one line, and the same discard of anything typed after it), except that what you type is shown.

**A seed read from stdin on a terminal is shown as you type it.** Every verb that
takes a seed or other secret as `--from <node>=-` (or `--slot @N.<key>=-`,
`--share phrase=-`, `--secret-stdin`, `--ms1-stdin`, `--phrase-stdin`, or `--ms1 -` on `inspect` and `repair`) —
`restore`, `convert`, `addresses`, `derive-child`, `final-word`, `ms-shares`,
`seed-xor`, `seedqr`, `slip39`, `nostr`, `silent-payment`, `verify-nonce`,
`xpub-search`, and the `--slot` readers — prints
`Enter seed input; finish with EOF on a new line.` on stderr and reads with
the terminal's echo on, so you can check what you type. The input may span
several lines and ends at EOF (Ctrl-D on an empty line). With stdin a pipe or
file nothing is printed and the input is read to EOF as before. On `inspect`
and `repair`, `--mk1 -` and `--md1 -` show `Enter card strings, one per line; finish with EOF on a new line.`. The one
exception is `xpub-search passphrase-of-xpub --passphrase-candidates-file -`:
its candidates are passphrases, so it prints
`Enter passphrase candidates (hidden); finish with EOF on a new line.` and switches echo
off before it reads; Ctrl-C restores the terminal's echo before the command
exits, and if the echo cannot be switched off the prompt reads
`Enter passphrase candidates (input will be visible); finish with EOF on a new line.`
and the run goes on.

If you already saved a secret with plain `>`, restrict that file now
with `chmod 600 file.txt` (substitute its actual name). This cannot undo
past reads or copies. Treat the secret as exposed if others could read it.

### `--allow-argv-secret`

A global flag; it makes `mnemonic` proceed anyway. Use it when argv is
safe where you are — a single-user air-gapped box, or an amnesic Tails
session. It is deliberately greppable, so a reviewer can find every place
a script opted in.

### The per-command `warning: secret material on argv` rows

The advisory tables further down this chapter still list a
`warning: secret material on argv (<flag>) — pipe via <alternative>`
line for each inline-secret flag, and those rows are still accurate —
they are what you see **after** `--allow-argv-secret` admits the material.
An `ms1` card or share is the one kind of secret that is not refused
without the override, wherever it stands (a positional, `--ms1`,
`ms-shares combine --share`, `--from ms1=`): the tool takes it, says that it
is now in your shell history, and names the private channel. The shares of
`slip39 combine` and `seed-xor combine` are refused like the rest. For a
K-of-N recovery pass one share with `-` and every further share with
`@env:VAR`.

## What `mnemonic` wipes from memory {#memory-wipe}

`mnemonic` writes zeros over every block of memory it frees, and it moves
a block it resizes and wipes the old one, so a copy of a secret that the
toolkit's Rust code makes and frees does not stay in freed memory. It does
not wipe live buffers, the stack, or memory that C or C++ libraries or the
OS allocate outside it. Three upstream types leave copies there that
`mnemonic` cannot reach: an extended private key (`bitcoin`'s `Xpriv`) and
a private key (`secp256k1`'s `SecretKey`) are plain copyable values that
are not wiped when dropped, and the `bip38` crate keeps its scrypt and AES
working state on the stack. Those copies can stay in memory until it is
reused. `ms` uses the same allocator and has the same limit.

---

## `mnemonic bundle`

Synthesise a 3-card engraving bundle from a phrase, entropy, or
xpub. Inputs are slotted via `--slot @N.<subkey>=<value>`, repeating.

### Consensus-masked relative timelocks {#consensus-masked-relative-timelocks}

If a descriptor's `older(N)` value is BIP-68 consensus-masked (stray bits,
or a zero 16-bit value such as `older(65536)`), this command prints a
non-blocking advisory to stderr noting the effective (weaker) value. The
command still succeeds — it never refuses to back up or inspect an
already-deployed wallet.

`md encode` refuses such a policy when it writes a new card (md-cli
v0.24.0). `bundle` still writes the card, with the advisory, so a deployed
wallet keeps a backup that `restore --md1` and `md address` read back.

One `--language` is read for every seed of the run that names no language of
its own: an `entropy=` value, or an `ms1` card that names none (one made from an
English phrase or from `entropy=`). If
several seeds are given and the flag is not English, a `warning:` names each
such slot, with the master fingerprint of the key that was made and the one the
seed has in English. Compare it with that cosigner's own signer. When the
cosigners' seeds are in different languages, give each seed as its `ms1` card
and leave `--language` out: `mnemonic convert --from phrase=- --to ms1
--language japanese` makes a card that names its language.

### What an absolute timelock means {#past-timelock}

`bundle`, `export-wallet`, `build-descriptor`, `import-wallet`, `restore` and
`verify-bundle` print one line on stderr for each different `after(N)` of a
wallet, smallest first:

- Below 500,000,000, `N` is a block height: not a date and not `N` blocks from
  now. The line gives about the month in which Bitcoin mainnet reaches it (the
  year, when that is more than 30 years away).
- From 500,000,000 on, `N` is a Unix time, and the line gives its date and time
  (UTC).
- A lock more than 30 years away is a warning: until then nobody can use a spend
  path that needs it.
- A lock that is past, by this computer's clock, is a warning where the wallet
  is made (`bundle`, `export-wallet`, `build-descriptor`) and a note where it is
  shown, checked or restored (`import-wallet`, `restore`, `verify-bundle`):

```text
warning: after(1700000000) is the Unix time 1700000000: 14 November 2023,
22:13 UTC. That is already past, by this computer's clock: it holds nobody back.
Where a spend path has no other wait, its keys can spend from the first coin on.
If it should wait, use a Unix time that is still ahead. But a wallet that
already holds coins keeps its number: with another number it is another wallet,
with other addresses.
```

- When the command was told a test network, a block height has no date and is
  not called past: each test network counts its own blocks.

The wallet is written all the same: a wallet that is in use keeps its backup.
Only `build-descriptor --scheme decaying-multisig` refuses an `--after` that is
past. It judges a height by mainnet, on a test network too: there, use `--spec`.

A wallet with a `sha256`, `hash256`, `ripemd160` or `hash160` path gets one
more line. Such a path opens only with a secret of exactly 32 bytes, and
`mnemonic` sees only the hash, so it cannot check what was hashed. The hash of a
passphrase typed as text gives a path that nobody can ever spend.
[`ms hashlock`](#ms-hashlock) makes a secret of the right length, and its hash.

### Unrestorable descriptor shapes {#unrestorable-shapes}

Some descriptor shapes engrave a wire-faithful `md1` card that
[`mnemonic restore`](#mnemonic-restore) cannot yet mechanically reconstruct
(it refuses loudly rather than silently rebuild a different wallet). When the
descriptor has one of these shapes, this command prints a non-blocking advisory
to stderr at engrave time — the card is still emitted (a faithful backup); keep
the full descriptor to restore. The shapes are:

- **per-cosigner use-site overrides on a `tr(sortedmulti_a)` card** — the
  `tr(sortedmulti_a)` reconstruction renderer is not yet enabled: the build's
  pinned rust-miniscript already provides `Terminal::SortedMultiA`, and the
  remaining gate is a tracked follow-up (no release is awaited for it); interim
  loud-refuse;
- **per-cosigner use-site overrides on a taproot card whose internal key is a
  real key (non-NUMS)** — the faithful override path (v0.59.1) covers only
  NUMS-internal `tr(multi_a)`, so a non-NUMS internal key combined with
  *divergent* per-cosigner suffixes is still refused. This is the **override**
  case only: a **baseline** non-NUMS key-path taproot card (no divergent
  per-cosigner suffixes) **is** restorable since v0.55.3 — see
  [restore](#mnemonic-restore);
- **a `sortedmulti_a` leaf beside other leaves of a taproot tree** (e.g.
  `tr(NUMS,{sortedmulti_a(2,…),pk(…)})`), on a keyed card. A card with
  `sortedmulti_a` as its only leaf restores. The `--md1-form template` card of
  this shape restores with `--expect-wallet-id`, or with each cosigner at its
  slot (`--cosigner @N=`); `--search-address` reports it AMBIGUOUS, because the
  keys of a sorted leaf match in any order. Record the wallet-id that `bundle`
  prints.

The two override legs are tracked by FOLLOWUP
`restore-md1-taproot-use-site-override-arm`, the last shape by
`md-codec-sortedmulti-a-to-miniscript-rendering-gap`.

`sortedmulti()` **inside a combinator** (not the sole child of `wsh`/`sh`) is
**refused** (exit 2), here, by `import-wallet --json`, by `build-descriptor`, by the
`export-wallet` formats that carry the descriptor (`bitcoin-core`, `bip388`,
`bsms`, `green`, `specter`) and by `md encode`: Bitcoin Core refuses such a
descriptor and no restore command can rebuild a wallet from a card of it.
`export-wallet --format descriptor` and `--format bitcoin-core-addresses` still
serve a wallet that exists already. Up to v0.113.1 this command made the card with an advisory. Such a
card is still read by `verify-bundle`, `word-card`, `inspect` and `md decode`.
If the wallet holds coins, keep the full descriptor text and every seed.

Non-hardened **per-cosigner use-site path overrides** (cosigners with divergent
derivation suffixes) are **reconstructed faithfully** and no longer fire the
*unrestorable*-shape advisory for: non-taproot `wsh`/`sh` multisig (since
v0.58.2), and NUMS-keyed single-leaf `tr(multi_a)` taproot cards (since v0.59.1)
— both via md-codec 0.37.0's per-`@N` multipath reconstruction. The taproot one,
however, now fires a separate **loud funds-safety warning** — see
[Custom use-site on a NUMS-taproot card](#custom-use-site-nums-taproot) below.

These are the shapes the [multisig-cosigner restore](#multisig-cosigner-restore)
path refuses to reconstruct. The same advisory fires on
[`mnemonic import-wallet`](#mnemonic-import-wallet) (the other surface that
engraves an `md1` from a descriptor).

### Custom use-site on a NUMS-taproot card {#custom-use-site-nums-taproot}

A `tr(NUMS, multi_a)` multisig card with **custom per-cosigner use-site
derivation paths** — divergent derivation suffixes per cosigner, e.g. `@0` on
`/<0;1>/*` but `@1` on `/<2;3>/*` — **restores faithfully** (since v0.59.1; see
above). Unlike the unrestorable shapes, this card is **not** refused at restore.

But **no known wallet produces this shape**: every standard wallet uses one
**uniform** `<0;1>/*` suffix across all cosigners. A user on this path has almost
certainly misconfigured, and the reconstructed addresses will not match any
standard wallet software — a funds-loss risk. So, rather than refuse (which would
strand the rare legitimate user who deliberately chose divergent paths), the
toolkit **reconstructs the card faithfully and warns loudly**. At engrave
([`mnemonic bundle`](#mnemonic-bundle) and
[`mnemonic import-wallet`](#mnemonic-import-wallet)) *and* at restore
([`mnemonic restore --md1`](#mnemonic-restore)), it prints a non-blocking stderr
line beginning:

> `WARNING (funds-safety): this card is a tr(NUMS, multi_a) multisig with CUSTOM
> per-cosigner use-site derivation paths …`

— going on to state that no known wallet produces the shape, that the
reconstructed addresses will **not** match your wallet software, that you risk
**permanent loss of funds** if the divergence was unintended, and that you should
**verify the descriptor against your wallet** before relying on the card. The
operation still succeeds (exit 0) and the addresses are still emitted; if you
*did* deliberately intend divergent per-cosigner paths the warning is benign.

A **baseline** `tr(NUMS, multi_a)` card with the same uniform `<0;1>/*` suffix on
every cosigner is **not** custom, so it carries **no** use-site overrides and
fires **no** funds-safety warning.

`bundle --descriptor` and `bundle --import-json` also warn of a wallet that is not safe to use. The cards are made and
the exit code does not change; stderr says, for each rule that the wallet breaks:

- `WARNING: sigless-branch: this wallet has a spend path that needs no signature — anyone who learns the descriptor can
  move the funds.` For example `wsh(or_d(pk(@0/<0;1>/*),older(10)))`, 10 blocks after a coin arrives.
- `WARNING: repeated-keys: this wallet uses a key more than once.`
- `WARNING: mixed-timelock: this wallet has an unspendable path that mixes height and time timelocks.`

The names are those of `--allow` of [`mnemonic export-wallet`](#mnemonic-export-wallet).
`import-wallet` prints the same three lines, and `restore` prints the first.

Four more words can stand on stderr; the cards are made and the exit code does not change:

- `WARNING: NOBODY can ever spend from this wallet: every path in it asks for something that can never be met.` For
  example a path that waits for a block and for a date, `wsh(and_v(v:pk(@0/<0;1>/*),and_v(v:after(1000),after(1700000000))))`.
  `export-wallet` and `restore --md1` refuse such a wallet (exit 8), and
  `import-wallet` warns.
- `warning: [<fingerprint>/<path>] is the taproot internal key of this wallet and alone can spend, whatever the
  threshold.` It stands for a `tr(...)` with scripts whose internal key is a key of the wallet. `export-wallet
  --descriptor` and `import-wallet` say it too.
- `warning: the cards state master fingerprint 00000000, which is none, for key @N.` A signer looks for its key by
  the fingerprint, and nothing can be added to a plate. Give the real one before you engrave.
- `` note: `mnemonic restore --md1` does not read this md1 card (taproot with one key and no script). `` It stands for
  a `bip86` wallet, and names the command that shows the addresses: `md address --network <net> <md1…>`.

A `sh()` around a miniscript, for example `sh(and_v(v:pk(A),older(144)))`, gets no cards (exit 2): Bitcoin Core takes
a miniscript only inside `wsh()` or `tr()`. `export-wallet` writes only its descriptor (`--format descriptor`), and
`import-wallet` warns.

This list is about **keyed wallet-policy `md1` cards**. A **keyless
multisig / general TEMPLATE `md1`** (`bundle --md1-form=template`) is a
different artifact: it carries no keys by design and **is restorable** —
you complete it by re-supplying the keys (see [Multisig template
completion](#multisig-template-completion)). `sortedmulti()` inside a
combinator and hardened use-sites are refused at *emit* time, so no such
template card exists to restore.

### A hardened step after a key {#hardened-use-site-no-cards}

A wallet with a hardened step after a key, as in `/*h` or `/<0h;1h>/*`, gets
no cards. Its addresses cannot be worked out from the public keys that cards
hold, so nobody could compare one. `bundle` refuses it with exit 2, before
anything is printed or written, with or without `--untied` and with either
`--md1-form`; `import-wallet --json`, whose envelope holds a card set, does
the same:

```text
error: no cards made: this wallet has a hardened step after a key (as in /*h), so its addresses cannot be worked out from the public keys that cards hold, and nobody could compare one. Keep its seeds and its descriptor text; to use cards, make a wallet whose keys end in /<0;1>/*
```

When a file holds other wallets too, `import-wallet --json` adds that
`--select-descriptor` takes one of them alone. Without `--json`,
`import-wallet` still shows a wallet whose keys end in `/*h`. Cards that an
earlier version made are read as before; `restore` refuses them, because it
cannot show an address.

### Non-representable use-site steps {#non-representable-use-site-steps}

md1's use-site path can only encode two shapes for the derivation steps
that follow a key placeholder (an `@N` slot, or an inline
`[fp/path]xpub` key): the BIP-389 **multipath** form `/<a;b>/*` (receive
and change sharing one card), or a **bare** `/*` wildcard. A **fixed
single step** — `/0/*`, `/0h/*`, or any other literal index in place of
the multipath alternatives — is *not representable* in md1.

The BIP-388 **combined-wildcard shorthand** `/**` is **accepted**: it is
defined as an exact synonym for `/<0;1>/*` (receive = index 0, change =
index 1), so a final-use-site `/**` is **rewritten to `/<0;1>/*` before
the descriptor reaches the parser** and behaves byte-for-byte
identically to the explicit multipath spelling. This happens on every
literal-descriptor surface — `mnemonic bundle --descriptor`, `mnemonic
verify-bundle --descriptor`, `mnemonic import-wallet` (every source
format whose descriptor carries an `@N`/bracketed key), `mnemonic
export-wallet --descriptor`, `mnemonic xpub-search
account-of-descriptor`, and `mnemonic gui-schema
--classify-descriptor`. (Only the *exact* `/**` is expanded; `/***` and
`/**'` are not the shorthand and are left untouched.)

A **fixed step** is a different matter. It used to be *silently dropped*
rather than rejected: `@0/0/*` lexed identically to bare `@0`, so a
receive-only (`/0/*`) and a change-only (`/1/*`) descriptor for the
*same* key collapsed to a byte-identical wallet-policy card — a
funds-loss bug, since the card derives a *different* address space than
the wallet actually in use. This is now refused rather than silently
collapsed: `mnemonic bundle --descriptor`, `mnemonic import-wallet`
(every source format whose descriptor carries an `@N`/bracketed key —
Sparrow is unaffected, see below), and `mnemonic verify-bundle` all
**reject** (exit 2, `DescriptorParse`) a use-site path ending in a fixed
step. One file format is the exception: a Specter file states the receive chain
alone, and `import-wallet` reads its `/0/*` as `/<0;1>/*`, with a `note:` that
says so (see [Specter-DIY](#specter-diy)). (A fixed step *combined* with the shorthand, e.g. `/0/**`, still
rejects: the `/**` expands to `/0/<0;1>/*`, whose leading `/0` fixed
step is un-representable.)

**Remedy:** rewrite the use-site path as the explicit multipath form —
e.g. replace separate `/0/*` (receive) and `/1/*` (change) entries for
the same key with one `/<0;1>/*` entry (alternative order follows the
receive/change convention: index 0 = receive, index 1 = change), or use
the `/**` shorthand for the same thing.

A **multipath with no trailing wildcard** — `@0/<0;1>` (or an inline
`[fp/path]xpub/<0;1>`) with no `/*` after it — names a non-ranged wallet
that md1 cannot encode either. It used to be encoded silently as the
ranged `/<0;1>/*` wallet; it is now refused (exit 2, `DescriptorParse`) on
the same surfaces. Bare `@N`, with no use-site at all, is unaffected. The
remedy above does **not** apply: adding `/*` describes a different wallet
(`/<0;1>/*` ranges over `/0/i` and `/1/i`; `/<0;1>` is the two keys `/0`
and `/1`). md1 has no card for it; keep the full descriptor.

A **multipath that repeats a value** — `<0;0>`, `<1;1>`, `<0;1;0>` (values compare as numbers, so
`<1;01>` repeats 1) — is invalid under BIP-389, which forbids duplicate values in a tuple; with `<0;0>`
the receive and change chains would be one chain. It is refused (exit 2, `DescriptorParse`; for
`import-wallet`, exit 2 `ImportWalletParse`) on the same surfaces, before the fixed-step and
no-wildcard checks above. **Remedy:** copy the tuple from the wallet's own exported descriptor; most
wallets use `/<0;1>/*` (receive 0, change 1). A guessed tuple describes a different wallet.

**Sparrow is unaffected.** Sparrow's own `@N/**` template placeholder is
expanded to the multipath form internally before this check runs, so a
normal Sparrow import is unaffected by this rule.

**Bitcoin Core auto-recombination.** `bitcoin-cli listdescriptors`
exports the receive and change branches of an account as two *separate*
descriptor entries (`/0/*` + `/1/*`), never as one combined multipath
entry. Rather than hard-fail this check on each entry, `import-wallet
--format bitcoin-core` **auto-recombines** a same-key receive/change
pair into one `/<0;1>/*` multipath bundle at parse time (a
receive/change-shaped pair whose keys differ is still refused —
distinct keys are different wallets). See
[Foreign wallet formats → Bitcoin Core](#bitcoin-core-listdescriptors)
for the guard matrix.

**`verify-bundle` rejects both intake paths at exit 2.** A **concrete**
descriptor (inline `[fp/path]xpub` keys) rejects at exit 2
(`DescriptorParse`) *before* comparing against the supplied cards — this
closes a false-pass: previously, a `/0/*`-collapsed descriptor verified
successfully against the *wrong* card, because both sides collapsed
identically. Since **v0.97.0** an **`@N`-template** descriptor (keys
supplied via `--slot`) rejects at the **same** exit 2, matching `bundle`.
It previously rejected at exit 4, which is the
[VERIFY-ME tier](#exit-codes) — telling a user who mistyped a descriptor
that their engraved bundle might be corrupt.

### Synopsis

```sh
mnemonic bundle --network <NETWORK> [OPTIONS]
```

### Flags

| Flag | Purpose |
|---|---|
| `--network <NETWORK>` | mainnet / testnet / signet / regtest |
| `--scheme <SCHEME>` | named wallet scheme: bip44 / bip49 / bip84 / bip86 / wsh-multi / wsh-sortedmulti / sh-wsh-multi / sh-wsh-sortedmulti / tr-multi-a / tr-sortedmulti-a. Single-sig BIP-44/49/84/86 derivation schemes, or the BIP-388 common multisig schemes. Before 2026-11-26 this flag was `--template`; that spelling is still accepted as a hidden alias in `bundle`, `verify-bundle`, `convert`, `export-wallet` and `restore` |
| `--descriptor <DESCRIPTOR>` | user-supplied descriptor; accepts either a BIP-388 `@N` template (keys supplied via `--slot`) **or a bare concrete descriptor** with inline `[fp/path]xpub` keys (watch-only output; it holds its own keys and paths, so a `--slot` or an `--account` other than 0 beside it is refused, exit 2); **(v0.49.0) or a BIP-388 wallet-policy JSON** `{name, description_template, keys_info}` (the template may stand under `desc_template` instead, as in Coldcard Edge's own policy file; auto-detected by a leading `{`, origin-annotated `keys_info` required), expanded to the concrete descriptor — the inverse of `export-wallet --format bip388`; both apostrophe and `h`-form hardened paths are accepted; mutually exclusive with `--scheme` and `--descriptor-file` |
| `--descriptor-file <DESCRIPTOR_FILE>` | descriptor read from a single-line UTF-8 file; mutually exclusive with `--descriptor`. `-` reads stdin; a file named `-` is `./-`. |
| `--language <LANGUAGE>` | BIP-39 wordlist for the input phrase |
| `--passphrase <PASSPHRASE>` | BIP-39 mnemonic-extension passphrase. No card holds it. The engraving card says that one was used; `--json` says it in `passphrase_used` (`true` or `false`; left out when no seed was given), and with `--json` or `--no-engraving-card` a `note:` says it too. Beside keys alone it changes nothing on the cards, and a `note:` says that it was not used: if the seed of one of the keys has a passphrase, the wallet still needs it. (`--language` gets such a `note:` too.) |
| `--passphrase-stdin` | read `--passphrase` from stdin (raw, NULL-byte preserving); single stdin per invocation |
| `--passphrase-exact` | use the passphrase exactly as given, a space at an end included; without it such a passphrase is refused (exit 8). A passphrase outside 1 to 100 printable ASCII characters is refused with or without it |
| `--account <ACCOUNT>` | BIP-32 account index (default 0); must be below 2147483648 (2^31), else refused (usage error, exit 64) |
| `--md1-form <policy\|template\|template-with-fingerprints>` | (#28) what the `md1` card encodes (default `policy`). `policy` = the full keyed wallet-policy `md1` (pre-#28; identifies **this** wallet). `template` = a **keyless**, fingerprint-stripped, template `md1` — the wallet's shape without its keys. The path is left off only when every key sits at the shape's standard path (such cards are byte-identical across all users of the type, "one engraving for thousands"); any other path (another account, a test network, BIP-87) is written on the card, and a `bip49` card always carries its path. Keys are supplied at restore and the specific wallet is identified out-of-band by the `WalletPolicyId` printed on **stderr**. **(phase 1, v0.59.0)** single-sig (`bip44` / `bip49` / `bip84` / `bip86`). **(phase 2, v0.60.0)** ALSO multisig (`wsh(multi/sortedmulti)`, `sh(wsh)`), general / thresh policies, `tr(NUMS, multi_a)` and `tr(sortedmulti_a)` — emitting one keyless template `md1` + N cosigner key cards (`mk1`), which name the wallet by its tie, with a loud key-ordering warning. Still refused: other single-key scripts — use `--md1-form=policy`. `template-with-fingerprints` = the same card with the master fingerprint of each key, for one wallet of two or more keys; see [Fingerprints on a template](#template-with-fingerprints). See [Template-only md1](#template-only-md1) and [Multisig template completion](#multisig-template-completion) |
| `--untied` | make shorter key cards that name no wallet. Nothing on such a card shows it if it is mixed up with a card of another wallet of the same kind; compare an address before you trust a set of them. Without the flag every key card names the wallet by its [tie](#wallet-tie-glossary). A wallet with [a hardened step after a key](#hardened-use-site-no-cards) gets no cards, with or without the flag |
| `--json` | emit JSON output |
| `--no-engraving-card` | suppress the stderr engraving-card layout |
| `--group-size <N>` | mstring display grouping: insert a separator every N characters in the emitted `ms1`/`mk1`/`md1` card strings; `0` = unbroken (**default 0** — pass `5` for the engraving-friendly five-character groups). Display only — `--json` and `verify-bundle` forensic strings always stay unbroken. The same flag (with `--separator`) is also accepted on `convert` (when emitting an `ms1`/`mk1` card) and on `ms-shares split` / `ms-shares combine --to ms1`. |
| `--separator <space>` | the grouping separator for `--group-size` (default `space`); accepts the keyword `space` or the literal `" "`. **Whitespace only**: `hyphen` and `comma` were retired, because [`mt`](#mt-mt-cli-reference)'s decoder strips whitespace and nothing else, so a hyphen-grouped card round-trips here and is refused there. Intake still strips `-` and `,`, so cards grouped by an older build still decode. |
| `--multisig-path-family <FAMILY>` | bip48 or bip87 (default bip87). With a multisig `--scheme`, leaving it out records the BIP-87 path the toolkit chose: `bundle` warns, prints the command with `--multisig-path-family bip87` added, and exits 4 (see [Exit status](#mnemonic-bundle-exit-status)) |
| `--privacy-preserving` | suppress the master fingerprint from mk1 + engraving card. The suggested explicit command on stderr can still show fingerprints in inline origins. Keep it private |
| `--self-check` | re-parse and verify the emitted bundle round-trips |
| `--threshold <THRESHOLD>` | multisig K of N (1 ≤ K ≤ N ≤ 16) |
| `--slot <SLOT>` | repeating; `@N.<subkey>=<value>` (subkey: `phrase`, `seedqr`, `entropy`, `ms1`, `xpub`, `master_xpub`, `fingerprint`, `path`, `wif`, `xprv`); for secret-bearing subkeys `=-` reads from stdin. `seedqr` (v0.31.3+) takes a 48- or 96-digit SeedQR string and decodes inline at slot-emit time, materializing the BIP-39 phrase identically to a `@N.phrase=` invocation. `ms1` (v0.41.0+) takes a raw BIP-93 codex32 secret string and decodes it inline, materializing the slot's entropy identically to a `@N.entropy=` invocation; it is **language-preserving** — a `mnem`-kind ms1 carries its BIP-39 wordlist language on the wire, so the emitted card round-trips that language without re-specifying `--language`. Supplying `--language` whose wordlist disagrees with the slot's wire language is refused (`SlotInputViolation` `kind:"language-conflict"`, exit 2); omit `--language` or set it to match. A K-of-N codex32 **share** (not a single-string secret) is rejected with a pointer to `ms-shares combine` — reassemble the secret first, then slot the combined `ms1`. The share at index `s` is the secret itself, not a distributed share, and `ms-shares combine` does not take it, so it is rejected (exit 2) without that pointer. With `--scheme`, `@N.path=` / `@N.fingerprint=` beside a seed slot (`phrase` / `seedqr` / `entropy` / `ms1`) is refused (`SlotInputViolation` `kind:"conflict"`, exit 2): the key is derived at the template's path, so choose the account with `--account` (a per-key path beside a seed is accepted only with a non-canonical `--descriptor`). An `@N.xpub=` slot with no `@N.path=` takes the template's default origin only when the xpub's own header agrees (depth equal to the path length, child number equal to its last component); otherwise it is refused (exit 2) and asks for `--slot @N.path=` (for example a BIP-48 `m/48'/0'/0'/2'` xpub under the BIP-87 multisig default). A typed `@N.path=` or a SLIP-0132 prefix that the key contradicts is refused too (exit 2; see [What a key says of itself](#what-a-key-says)). `wif` is refused at mint (exit 2): a WIF is one key with no chain code, while every template derives ranged child addresses (`/<0;1>/*`), so the cards would describe addresses no wallet importing the WIF watches. |
| `--import-json <FILE\|->` | (v0.27.0) synthesize a bundle from an `import-wallet --json` envelope rather than from `--scheme` / `--descriptor`; the envelope's `bundle.descriptor` carries the descriptor and `bundle.mk1` chunks decode to per-cosigner xpubs + fingerprints + paths; mutually exclusive with `--scheme`, `--descriptor`, `--descriptor-file`; seed overlay (`--slot @N.phrase=`) applies to slots where envelope `ms1[N] == ""` (watch-only); supplying overlay for an already-seeded slot is `BadInput`. Any other `--slot` subkey (`entropy`, `ms1`, `seedqr`, `xpub`, `fingerprint`, `path`, …) is refused (exit 64): get the phrase of a seed card with `mnemonic convert --from <subkey>=- --to phrase` (it prints `phrase: <words>`) and give the words alone, without the "phrase: " label, on stdin to `--slot @N.phrase=-`. `--threshold` (exit 64) and an `--account` other than 0 (exit 2) are refused: K, the keys and the paths come from the envelope's descriptor; `--network` must equal the envelope's `bundle.network`: a disagreement is refused (exit 8, `error: network mismatch: <file> says network <net>, but --network is <run>. ...`), as is an envelope whose stated network contradicts its own keys, and an origin coin type that disagrees with its key unless `--allow-coin-type-mismatch` is given. The replayed `bundle.descriptor` re-parses through the same pipeline as `--descriptor`, so an old envelope carrying a fixed use-site step (`/0/*`) now hits the [use-site residue reject](#non-representable-use-site-steps) too (exit 2) **An inconsistent envelope is refused.** If the envelope's md1, mk1 cards or descriptor disagree, both `--from-import-json` and `bundle --import-json` exit 2 and ask you to re-create the envelope with `import-wallet` from the same blob. |
| `--import-json-index <N>` | (v0.27.0) pick a specific entry from a multi-entry envelope array (e.g., Bitcoin Core `listdescriptors` with multiple descriptors); required when the envelope has > 1 entry; out-of-range is `BadInput` exit 2 |
| `--allow-coin-type-mismatch` | go on when an origin path's coin type (`0h` or `1h`) disagrees with its key or the network: the output is for the run's network, every path is kept as written, and a warning (`warning: network mismatch (coin type) accepted with --allow-coin-type-mismatch: ...`) is printed each time. Without it the run is refused (exit 8). It never passes a key, address or file of the other network |
| `--path-exact` | take a key path (in a slot, a descriptor or an envelope) as it stands, also when it begins with 44, 45, 48, 49, 84, 86, 87, 352 or 270028 and the purpose, coin type, account (for 270028 the seat), (for 48) script type or (for 352) the step after the account has no hardening mark (`h` or `'`); under 45 only the purpose counts. Without this flag such a path is refused (exit 2), and the message prints the path with `h`: a shell takes a `'` away when the path is not in quotes |
| `--help` | print help |

### Exit status {#mnemonic-bundle-exit-status}

| Exit | Meaning |
|---|---|
| `0` | the cards were written, and every origin they record is one the command gave (a typed `--slot @N.path=` or `[fp/path]@N`, a `--multisig-path-family`, or the scheme a single-sig `--scheme` names) |
| `4` | the cards and JSON were written exactly as with exit 0, but they record an origin the command did not give: a descriptor-mode default (BIP-48, or BIP-87 including bare `sh(...)`), a canonical shape's canonical origin, or the BIP-87 family of a multisig `--scheme` without `--multisig-path-family`. One warning names the path, and the next line prints the command that states it explicitly (Brian's ruling of 2026-11-26) |
| `1`, `2`, `8`, `64` | refused, and nothing was written: a stated value that contradicts what it is checked against (`1`, such as a slot path against its xpub), wrong or insufficient input (`2`, such as a slot or descriptor refusal), a policy refusal a flag would waive or a network mismatch (`8`: a `--slot @N.xpub=` of the other network than `--network` says, single-sig or multisig, `network mismatch: --slot @N.xpub: key encodes mainnet but testnet was asserted ...`; `verify-bundle` refuses the same slot the same way), or a usage error (`64`) |

An inline `[fingerprint]@N` with no derivation path names a master key.
Supply the actual origin explicitly. Bundle refuses to substitute a default
path for that annotation, including on noncanonical descriptors.

A new `mk1` card is not minted when its key breaks a BIP 32 origin rule
(mk-codec 0.6.0); the refusal is exit `2` with nothing written, and it starts
`error: mk1 invalid card:`. (`bundle` refuses a depth-0 key with a stated path
before that; see [What a key says of itself](#what-a-key-says).) A depth-0 key with a nonzero parent fingerprint is
refused as it stands. An origin fingerprint that is not the depth-0 key's own, or
not the depth-1 key's parent, is refused with the remedy on the same line:
`... Leave the origin fingerprint out with --privacy-preserving, or give the key's own: <fingerprint>` (at
depth 1: `... or give the key's parent's: <fingerprint>`). `import-wallet` refuses
the same way but names only the second branch,
`... Give the key's own: <fingerprint>` (depth 1:
`... Give the key's parent's: <fingerprint>`), since it has no
`--privacy-preserving`. Every command that only reads a card, such as `inspect`, prints the bare `error: mk1 invalid card: <reason>`;
`verify-bundle` gives the same reason in its row `mk1_decode`. An existing card that
breaks such a rule is refused too, by every command that reads it.

A key below the master whose origin begins with the key's own fingerprint
(`mnemonic convert --from xpub=… --to fingerprint` printed that number up to
0.113.1) is refused too, with exit `2`: `error: key @0: the origin
[e99b8628/84'/1'/0'] must begin with the master fingerprint, but e99b8628 is
this key's own fingerprint: no signer finds its key by it. …`. `bundle`,
`verify-bundle` and `export-wallet` say it. `import-wallet`, and
`export-wallet --from-import-json`, show the wallet as its file has it and
print the same sentence as a `warning:`. The addresses of such a wallet are
right, but its cards name no signer: make them again with the master
fingerprint. The command that the sentence ends with needs the wallet's BIP-39
passphrase too, if it has one (`--passphrase @env:VAR`).

If you run the suggested command with inline origins, the `descriptor` field
in `bundle --json` echoes that rewritten input. It can differ from the original
command’s JSON even when both commands produce the same cards.

One exception to both rows: `--self-check` runs after the cards are
written, so a self-check failure leaves them on stdout
and exits non-zero: `101`, with `bundle mismatch on
self-check[...]: ...` on stderr (`kind: "BundleMismatch"`), for a card
that does not round-trip. A card the toolkit itself wrote that does not
read back is a bug in the toolkit, not in your input, so the code is the
internal-error code; please report it. Treat such
cards as bad: discard them and investigate; that error line, not the
exit code alone, tells this apart from a chosen origin.

Exit 4 is a verdict, not a failure to write: check the path against the
wallet (its first address) and then either keep the cards or re-run the
printed command, which writes the same cards and exits 0. Scripts that
treat any non-zero exit as failure should accept 4 from `bundle` or
state every origin. A defaulted `--account` is not a chosen origin: the
scheme you named fixes the path, and account 0 is the account the
scheme starts with.

The printed command is the one you typed, with `mnemonic` as the program
name, each argument shell-quoted, and the stated path added. It never
repeats a secret typed on the command line: such a value (any slot
value other than `xpub`, `master_xpub`, `fingerprint` and `path`, a
`--from` value, or `--passphrase`) shows `<...>` in its place, and a
further line asks you to put yours back or pass it as `=-` on stdin.
`-` (stdin) and `@env:VAR` are kept as typed.

### What a key says of itself {#what-a-key-says}

An extended public key states two things beside the key: in its header the
depth and the last step of its path, and in a SLIP-0132 prefix the script it
belongs to. `bundle` holds both against what you give, and refuses (exit 2,
nothing written) when they disagree, because one of the two is wrong and the
cards would not show it:

- **The path.** `key @0: the path m/84'/1'/5' given with --slot @N.path= is not
  the path of this key. The key's own header says depth 3, child number 0'`.
  Look the path up where the key was exported. A master key (depth 0) has the
  path `m`, so it fits no other. The header does not show the steps before the
  last: a wrong purpose or coin type of the same length is not seen.
- **The prefix.** `key @0 is a upub: its prefix says that it belongs to a
  sh(wpkh) wallet (single-signature, BIP-49), and this wallet's script is
  wpkh`. `ypub`/`upub` go with `sh(wpkh)`, `zpub`/`vpub` with `wpkh`,
  `Ypub`/`Upub` with `sh(wsh(…))` and `Zpub`/`Vpub` with `wsh(…)`; a plain
  `xpub`/`tpub` names no script and is taken everywhere. If the key is the
  right one all the same, the command the refusal prints gives it with the
  plain prefix.

`export-wallet` refuses the same prefixes. A path that the key contradicts it
writes, with a `warning:` line that names the key. `verify-bundle` refuses the
same prefixes, and it fails `mk1_path_match` when
the key card (`mk1`) and the wallet card (`md1`) state two paths for one key.
Such a pair was made without a word before this release: the key card has the
path that fits the key. `import-wallet` reads files that other programs wrote,
so there a wrong path is a warning (`warning: import-wallet: key @0: the path …`).

`mr` writes a key that no seed or plate gave without its place: depth 0 and no
parent, as a master key has. `restore --cosigner` does not hold such a header
against the `md1`'s path, and says so: `note: the xpub given for @1 is the md1's
key and states no path, so the md1's path m/87'/0'/0' was not checked against it`.

### Worked example

See [Your first bundle](#your-first-bundle) for a single-sig
walkthrough; [Multi-source 2-of-3 multisig](#multi-source-2-of-3-multisig)
for multisig.

### Non-English seeds: `mnem` ms1 faithful preserve

When `--language` is set to a non-English BIP-39 wordlist, `bundle`
emits a **`mnem`-kind ms1 card** (ms-codec 0.3.0+) that stores the
wordlist language on the wire. This means a future `ms decode` or
`mnemonic inspect --ms1` can recover the phrase in the original
language without the caller knowing or specifying `--language` at
decode time. English sources (the default) continue to emit the
classic `entr`-kind ms1 — byte-identical with prior toolkit versions.

See [`ms encode` auto-routing](#entr-vs-mnem-payload-kind-auto-routing)
in the `ms` reference for the full encoding spec. See FOLLOWUP
`toolkit-mnem-ms1-wire-shape-downstream-consumers` for the
downstream-compatibility note for GUI consumers.

### Template-only md1 {#template-only-md1}

`--md1-form=template` (#28) emits a **keyless single-sig template
`md1`** instead of the full keyed wallet-policy card. The template is
fingerprint-stripped. For `bip44` / `bip84` / `bip86` at account 0 on
mainnet it carries no path either, so it is **byte-identical across every
user of the same wallet type** ("one engraving for thousands"). For another
account or a test network the card carries the path, and a `bip49` card
always carries it (it is the card the SeedHammer writes). When a template card
states no path, single-sig or multisig, `bundle` says so on **stderr** with the
standard path of the script type: `note: this card has no keys and states no
path for @0. The standard path of this script type is m/84'/0'/0' (on a test
network m/84'/1'/0'). The keys of this run are at the standard path, and each
key card (mk1) records it.` The card itself does not change.

Because the card carries no keys, the toolkit prints the wallet's
**`WalletPolicyId`** on **stderr** at emit time. Record it out-of-band
(it is the only thing that pins the engraved template to *your* wallet);
the printed convenience prefix is 4 bytes, but you may keep and later
match a prefix of any length. The `restore with:` line printed beside it
names the network (`--network <network>`) and the origin the id was computed over (`--account <n>` at a canonical
account path, else `--origin <path>`, written with `h` so it needs no
shell quoting), so the command passes `--expect-wallet-id` on your wallet
as printed. Where a passphrase was used, the line has
`--passphrase @env:VAR` too: `VAR` is the environment variable that holds the
passphrase. Without the passphrase the line restores another wallet. Where the words are not English, the line has
`--language <language>` too. For a
multisig template whose keys all sit at one path the line
says `--account <n>` when that path is a `bip87` or `bip48` family path at
account `n`, else `--origin <path>`; the cosigners' mk1 cards come in as
`--cosigner @N=<mk1>`. Replace that placeholder once per chunk of each
other key's mk1 card, with the number that the key has in the md1 card, the same number for every chunk of one key.
The md1 numbers its keys by first use. Where that is not the number you typed, the line under the recipe gives it for
each key card (`mk1[0] is @1, mk1[1] is @0`); else it is the original slot number. The wallet-id follows the md1's
numbers too. **Up to v0.115.0** both followed the typed numbers: a wallet-id printed for a descriptor whose `@N` are
not numbered in order of first use may be that of another wallet, and the recipe could restore that wallet. Make the
wallet-id again.
When the keys sit at different paths no single `--origin` fits every holder (restore
of a keyless multisig template takes one `--origin`, your key's, and refuses
`--origin @N=<path>`), so the bundle prints the id and no `restore with:` line.

The wallet-id format supports origin steps up to 536870911. A larger
index can produce a `wallet-id unavailable` warning. Keep the original
paths and key cards and verify a known address before relying on the backup.

Completion happens at restore time. Re-supply the seed to turn the keyless
template back into a fully-keyed wallet. **A card that carries a path is
restored at that path**; restore prints it as `path: m/… (from the card)`,
and `--json` gives `origin` and `origin_source`. An `--origin` or
`--account` that names another path is refused (exit 2):
`--md1 carries the path m/<card>, and <--origin|--account> names m/<typed>.
Restore does not mix them: drop <flag> to restore the card's path, or check
that this is the right card. Keep the cards.` The card's coin type must agree with
`--network`. For a card with no path, `--account` or `--origin` chooses it:

```sh
# canonical account (default origin m/<purpose>'/<coin>'/<account>'):
mnemonic restore --md1 <template-md1> --from phrase=- --account 7 \
    --expect-wallet-id <id-from-stderr>
# arbitrary explicit origin (overrides the canonical account default):
mnemonic restore --md1 <template-md1> --from phrase=- \
    --origin "m/84'/0'/7'"
```

The same completion works on [`verify-bundle`](#mnemonic-verify-bundle)
via its `--slot @0.phrase=` seed slot (or `.ms1=` / `.entropy=` /
`.seedqr=`) + `--account` / `--origin` / `--expect-wallet-id` flags.
`--expect-wallet-id` recomputes the `WalletPolicyId` from the
completed wallet and refuses loudly on mismatch (exit 1). The id covers
the account key, the fingerprint and the origin actually used, so it is
checked under `--origin` too: give the id the `bundle` run printed for
that origin (at the canonical origin of a `--scheme` / `--account` bundle
the id is the same as in earlier releases). `--expect-wallet-id` on a
route that has no keyless template md1 to check it against is refused as
a usage error (exit 64, `--expect-wallet-id requires a keyless template
md1`), not ignored. An unsupported keyless template exits 64 with
`--expect-wallet-id is unsupported for this keyless template. Check the original wallet policy and key cards.`
A wallet-id mismatch adds `Check the recorded wallet-id and template, then the network, account or origin, seed and passphrase.`
If `verify-bundle --md1` without `--scheme` cannot decode the card, it
reports `--md1 decode: <error>` (exit 2). On `verify-bundle`, every
supplied `--ms1` is compared against the seed (the `ms1_decode` /
`ms1_entropy_match` rows); a card for a different seed fails (exit 1), and
when several are given the row says which one (`--ms1 card 2: …`). For a
multisig template a card passes when its seed holds the key of one of the
completed wallet's slots. Each `--mk1` card takes one slot: it must hold
that slot's key, and when `--mk1` cards are given every slot needs one (a
failed `mk1_xpub_match` row names the card, or the slot that has none). The
path a card states (`mk1_path_match`) and its master fingerprint, when it
states one (`mk1_fingerprint_match`), must agree with the slot's; for a
`--cosigner` given as a bare xpub they are compared with what `--md1`
declares for the slot (a slot with no path lies at the script's standard
path; with no declared fingerprint the card's is not compared). A string
given twice fails `mk1_xpub_match` too.
Card numbers here count groups of strings in input order. If a damaged
string has no readable set identifier, it forms its own group and later
numbers can shift. Resolve the first decoding error and retry the full set
before concluding that a physical card is missing.

**A `--cosigner` given as a bare xpub** states no path and no master
fingerprint, so it takes both from the slot of the `md1` where it sits, if the
`md1` states them. `--search-address` then completes every scheme. In a sorted
wallet an address does not tell which key sits at which path: where the xpubs
do not tell it either, the wallet is shown with no path for them. The wallet id
covers the master fingerprints, so `--expect-wallet-id` needs the mk1 key cards;
with a bare xpub that does not match, the answer is that the id was not checked
(exit 2). `NO MATCH` means that every wallet these keys can make was compared.

**A mismatch names what you typed before it doubts a card.** A wrong or left out
passphrase makes other keys without a word, and every good card then looks like
a card of another wallet. A `note:` line before the error therefore names the
passphrase first, then `--account` or the path where the card leaves it open,
then the seed, and a card last:

```text
note: either --passphrase or the seed is not the one this wallet was made with, or a card or --cosigner key is from another wallet. Keep the cards. Rerun with the right options: what still differs then is from another wallet.
```

Without a passphrase in the run it begins `either this wallet was made with a
--passphrase and none was given`. Try those first, and do not throw a card away.

**A declared master fingerprint is compared.** A template `md1` may declare a
master fingerprint for a slot (`md encode --fingerprint`; the cards
`mnemonic bundle` and the SeedHammer write declare none, and `00000000`
declares none). `restore` compares it with the fingerprint your seed gives,
passphrase included: a difference is a mismatch (exit 1) that prints both
fingerprints, and means another seed, or a missing or other passphrase.
`--allow-mismatch` overrides it, on single-sig and multisig templates alike.
On a multisig template it is compared for every slot that declares one, with
your own key and with each key card that carries a fingerprint (a bare xpub
carries none). `verify-bundle` compares it too: a single-sig template gets a
`card_fingerprint_match` row, and a multisig template is refused (exit 1).
A key that states no fingerprint (`--slot @0.wif=`) is not compared, and the
row says `not checked:`.
`verify-bundle` also compares a single-sig template's path as it is written,
so a card that writes the standard path out (as `md encode` does when the
path is in the template) fails `md1_template_match` although `restore` reads
it.

`verify-bundle` reads a template bundle's flags as `restore` does. It uses
the card's path and refuses (exit 2) an `--origin` or `--account` that names
another, a `--scheme` that is not the card's type, and on a multisig
template a `--threshold` that is not the card's. A declared coin type that
contradicts `--network` is refused as `restore` refuses it (exit 8, unless
`--allow-coin-type-mismatch`). It also refuses (exit 64) `--descriptor`,
`--descriptor-file` and `--multisig-path-family`; on a single-sig template
`--cosigner`, `--from`, `--threshold` and the multisig search flags; and on a
multisig template `--slot` (the seed is given with `--from`).

The single-sig reference flags work on `restore` here too: a wrong
`--expect-fingerprint` or `--expect-xpub` refuses with `✗ MISMATCH`
(exit 1) unless `--allow-mismatch`, which prints the descriptor under a
`✗ MISMATCH (overridden)` banner. `--format` is refused (exit 2); run
without it to print the completed descriptor.

A multisig template takes `--format`, `--expect-xpub` (exit 64),
`--expect-fingerprint` as a refusal too, `--allow-mismatch` as one when the
card declares no fingerprint, and a `--scheme` that is not the card's type; check such a wallet with
`--expect-wallet-id` or `--search-address`.

No flag of this route is accepted and ignored. A `--scheme` that is not the
card's type, or a `--cosigner` that is not the key the seed gives at the
card's path (mismatch, exit 1, unless `--allow-mismatch`), is refused; a
matching value is accepted. The multisig search flags (`--own-account-max`,
`--search-cosigner-subset`, `--search-addr-min`/`-max`, `--search-chain`,
`--recalibrate-threads`, `--allow-search-time`) are refused, as is
`--language` beside `--from entropy=` (every route of `restore` refuses it, exit 64: raw entropy is read with the
English wordlist, and another wordlist makes another wallet). For a wallet made with another wordlist make the phrase
first: `mnemonic convert --from entropy=- --to phrase --language french`, then `--from phrase=- --language french`.
Restore needs the seed: a key card
(`mk1`) alone is refused, and the refusal names the command that shows the
addresses from the cards, `md address <md1> --from-mk1 <mk1>`.

The single-sig template form covers the shapes `bip44` / `bip49` /
`bip84` / `bip86` at the standard `/<0;1>/*` use-site; other single-key
scripts and any other use-site (`/*`,
`/<2;3>/*`) are refused (exit 2) — use
`--md1-form=policy` for those. `restore` also refuses (exit 2) a
single-sig template card with another use-site, which earlier versions
could emit. **Multisig and general
policies** have their own template form (phase 2, v0.60.0) — see
[Multisig template completion](#multisig-template-completion) below.

### Fingerprints on a template {#template-with-fingerprints}

A template states no master fingerprints, so that one template can serve many
wallets. For a template of **one** wallet you can have them on the card:
`--md1-form=template-with-fingerprints`. The card then says which seed goes
with which key, and for a slot whose fingerprint the card states, `restore`
refuses another seed or key card. Key cards that name the wallet are placed without a wallet
id or an address, as with `template`; for others give `--cosigner @N=`, the
wallet id or an address. `bundle` says on stderr

```text
notice: this template states the master fingerprint of your keys — keep it for this one wallet and do not share it.
```

and, when fingerprint and path together name each slot, `note: the md1 card
says which key goes in which slot, by master fingerprint and path.` in place of
the key-ordering warning. A fingerprint links the card to the other wallets of
the same seed: anyone who reads the card learns it. Refused (exit 2): together
with `--privacy-preserving`, for a wallet of one key, and when no key has a
fingerprint. When only some have one, the notice says how many ("of 1 of your 3
keys"). If you then `restore` without one of the key cards, `restore` names the
slot and the master fingerprint of each missing one (exit 2).

### Multisig template completion {#multisig-template-completion}

**(#28 phase 2, v0.60.0.)** `--md1-form=template` also admits **multisig**
(`wsh(multi/sortedmulti)`, `sh(wsh)`), **general / thresh** policies, and
**`tr(NUMS, multi_a)`**. Such a bundle emits ONE keyless template `md1`
(the shared policy, keys stripped) plus **N key cards** (`mk1`), one for each
cosigner: the md1 is a reusable "engraving of the wallet *type*", and each key
card names the wallet by its [tie](#wallet-tie-glossary). `tr(sortedmulti_a)`
is admitted too. A wallet with [a hardened step after a
key](#hardened-use-site-no-cards) gets no cards in either form.

**Paths.** The template leaves the paths off only when every key sits at the
shape's standard path (`m/48'/0'/0'/2'` for `wsh`, `…/1'` for `sh(wsh)`).
Otherwise every path stays on the card — this includes the default
`bip87` family of `bundle --scheme` multisig, other accounts, and test
networks. Restore reads them: your own key is derived at the card's paths,
and a key is placed only at a slot that declares its path. A `--account`,
`--origin`, `--own-account-max` or `--cosigner` key card that names a path
the card does not declare is refused (exit 2) with both named. A card with
no paths is completed as before, from those flags.

A card may carry paths for some keys and none for others (`md` writes and
reads such cards). Restore never takes another slot's path for your key: your
seed is not tried in a slot that has no path, and when the one slot left for
it has none, restore refuses (exit 2) until `--origin` or `--account` says
where your key is. If the key cards name different path families and the
card does not settle which is yours, give `--origin`.

Because a `multi()` descriptor is **order-sensitive** — N keys can be
assigned to the N slots N! ways and only one assignment is the wallet you
funded — `bundle` prints a **loud key-ordering warning** plus the
order-sensitive **`WalletPolicyId`** (the completion checksum) on
**stderr** at emit time. (For order-independent `sortedmulti` the warning
is softened — slot order does not change the wallet. It is not softened for
`tr(<cosigner key>,sortedmulti_a(…))`: another key as the internal key is
another wallet; nor when the slots use different paths after the key, such as
`/<0;1>/*` and `/<2;3>/*`.) Record the
`WalletPolicyId` out-of-band. Restore picks the assignment that the key cards
name by their tie; without one that does (cards made with `--untied`), the id
or a known address is what lets it pick.

Both card forms refuse (exit 2) one key in two slots, unless the slots' paths
after the key share no step (`/<0;1>/*` and `/<2;3>/*`), and two keys at one
origin. A template card shows no keys, so it could not show such a mistake.

**Completion** re-supplies the keys and lets a parallel permutation-search
engine place them. Provide:

- your **OWN seed** via `--from <seed>` and the account(s) it is used at
  via `--account <list>` (one own key per account — e.g. `--account 0,1,2,3`
  for four own slots);
- each **cosigner key** via a `--cosigner <mk1>` card — unassigned
  (search-placed) or explicit (`--cosigner @N=<mk1|xpub>`).

The engine then resolves the unique key→slot assignment. With no other
reference given, it takes the one whose wallet the key cards name (see
[What the key cards say](#restore-wallet-tie)). Otherwise it uses one of three
**completion modes**:

1. **id-search** — `--expect-wallet-id <prefix>` (a **strong** prefix
   sized to the realized search space) recomputes the `WalletPolicyId` for
   each candidate assignment and keeps the unique match.
2. **address-search** — `--search-address <addr>` (recommended; a `multi`
   and a `sortedmulti` wallet of the same keys can share an address) matches
   a known receive/change scriptPubKey across the
   `--search-addr-min`..`--search-addr-max` index range on the
   `--search-chain` branch(es) (`receive` (default) / `change` / `both`).
   Where the keys of a sorted wallet differ in their last steps
   (`@0/<0;1>/*` beside `@1/<0;2>/*`), two orders of the keys can share every
   receive address and differ in the change. The answer is then `AMBIGUOUS`
   (exit 2). With whole key cards that name their wallet, leave
   `--search-address` out. Else search with a change address (`--search-chain change`) or give the
   wallet id. Give the places (`--cosigner @N=`) only if you know them: a wrong
   order has that address too, so it does not confirm them.
3. **explicit assignment** — pin every cosigner with `--cosigner @N=` (no
   search). It checks `--expect-wallet-id` if given (a mismatch refuses,
   exit 1) and refuses `--search-address` (exit 64): drop the `@N=` prefixes
   to let the address place the cosigners. Without `--expect-wallet-id` only the
   [ties of the key cards](#wallet-tie-glossary) say that it is your wallet.

#### What the key cards say {#restore-wallet-tie}

A key card names its wallet by a tie, or names none. When every slot has its
key, `restore` works out the tie of the wallet that was made and compares it
with the cards:

- **A card names this wallet.** `note: the keys make wallet 7cb27ebf, and 2 of 2
  key cards name it: 3538b, 8a9e0`. If no card names another wallet, this
  counts as a reference, like a matching `--expect-wallet-id`. A card that
  names only another wallet gets a warning, and the wallet stays unverified:
  compare the first two addresses, which `restore` then shows.
- **The cards name other wallets, none this one.** Refused, exit 1, and no
  address is shown. Either the passphrase is wrong or was left out, or
  `--account` (where the `md1` states no path) or the seed is another wallet's,
  or a card is, or an `@N=` puts a card in the wrong place. Keep the cards. If
  you know that the keys belong together,
  `--accept-tie-mismatch` goes on with a warning. A match with
  `--expect-wallet-id` or `--search-address` outweighs the cards. Then compare
  the first two addresses, not one: a `multi` and a `sortedmulti` wallet of the
  same keys can share an address.
- **No card names a wallet.** A warning, and nothing is known: give a
  reference, or a place for each card (`--cosigner @N=`), and compare the
  first two addresses with ones you know.

With `--search-address`, key cards that name no wallet, or bare xpubs, leave one
thing open: a `multi` and a `sortedmulti` wallet of the same keys can share the
address that you gave, and the addresses after it too. Where that is so, `restore`
says `warning: Accepted, because this wallet has the address given with
--search-address. Another wallet of these keys can share that address: compare a
second one with one you know before you trust it.` The `note: address …` line
after it shows the address to compare, the first that the two wallets do not
share. Compare that one, not the one before it in your list.

Wherever a warning asks for two addresses, `restore` shows both: an address that
`--count` leaves out of the output, or that goes to a file with `--out`, stands in
a `note: address 0 …` or `note: address 1 …` line on
stderr. This holds for a keyed `md1` with key cards beside it too. When all those
cards name its wallet, one line says so:
`note: the md1 card makes wallet <tie>, and 2 of 2 key cards name it: <ids>`.

More key cards than the wallet has places are refused, exit 2, sorted by the
wallet they name: give the cards of one wallet. If none of them names a
wallet, `--search-cosigner-subset` with `--search-address` finds the right
ones; without an address, compare the first two addresses of each try. A bare xpub is not a key card and says nothing of its wallet.

There is **no search-time ceiling** (since v0.99.0). The scan starts at
once; if the throughput it measures after a short warm-up projects a long
run, it prints `searching N candidate assignment(s) — estimated T
(measured; press Ctrl-C to stop)` on stderr and a progress line every ten
seconds, and it ends with `scan complete in T`. You decide whether to
wait. `--allow-search-time <duration>` is still accepted for such a search, so
that scripts do not fail, but it changes nothing.

The search runs on several threads. The best thread count is a property
of the machine, not of its core count, so the first search of 10,000 orders of
the keys or more **measures** it (a one-off probe of about half a second per rung, reported on stderr
as `measuring search threads on this machine …`) and records the winner
as `threads` under `[search]` in `~/.mnemonic/mt.conf`; later searches
reuse it. A smaller search measures nothing: it uses the recorded number, or all
cores (always with the next flag). **`--recalibrate-threads`** ignores the recorded value,
measures again and overwrites it — use it after a hardware change, or
when the recorded value looks wrong. If the file cannot be written the
tool uses the measurement anyway and measures again next time; a
tuning file never stops a recovery.

**Funds-safety floors (all refuse loudly — never a silent wrong wallet):**
distinct-keys (no slot may collide), every-slot-supplied (own + cosigner
keys must fill all N slots), a strong `--expect-wallet-id` prefix, and an
**ambiguity / no-match** refusal (≥2 assignments match, or none does).
Per-slot origins in the completed wallet are **built fresh** from the keys
placed there; where the template card declares a slot's path, only a key at
that path is placed in it. A `--cosigner @N=` xpub records no path, but it
states its depth and child number; where they do not fit the path the card
declares for slot N, it is refused (exit 2). `verify-bundle` refuses it the
same way.

When the exact own account(s) are unknown, **`--own-account-max K`**
(v0.70.0) over-supplies the own candidates and the engine selects the
subset actually used — see
[Subset-search / over-supply completion](#subset-search-over-supply-completion)
below.

The same completion intake is available on
[`verify-bundle`](#mnemonic-verify-bundle) (`--from` / `--cosigner` /
`--search-address` + range + `--search-chain` / `--allow-search-time`,
plus `--own-account-max` / `--search-cosigner-subset`), which verifies the
md1 against the wallet's template and each `--mk1` card against the wallet it
names, and recomposes the wallet via the same engine.

#### Subset-search / over-supply completion {#subset-search-over-supply-completion}

The exact-account path above assumes the operator knows precisely which
account(s) the own seed is used at (`--account <list>`) and supplies
exactly the right cosigner cards. When that knowledge is incomplete,
**over-supply** the candidates and let the engine resolve the unique
assignment by an **own-anchored k-permutation subset-search** (v0.70.0).

- **Own-only by default — `--own-account-max K`.** The common case: the
  operator does **not recall their account index**. Deriving the own seed
  at every account `0..K-1` over-supplies `K` own candidates; the search
  picks the subset actually placed in the template. The supplied
  `--cosigner` cards are still matched **exactly** (own-only). Mutually
  exclusive with `--account` (a fixed index needs no search). `K ≤ 256`.
- **Opt-in cosigner subset — `--search-cosigner-subset`.** For uncertain
  **cosigner** cards (the operator over-supplies `--cosigner` cards, unsure
  which/how many belong), this opt-in flag extends the search to resolve
  the cosigner subset too. Bounded (below). Mutually exclusive with
  `--cosigner @N=` (explicit placement); composes with `--own-account-max`
  / `--account`.

Over-supply enlarges the search space, so the **strong-prefix requirement
scales with it**: the realized space `realized_s` (`= S_own =
C(K_own,j)·N!` for own-only, `= S_opt = Σ_j C(K_own,j)·C(M_sup,N−j)·N!`
when cosigner-subset is engaged) sizes the `--expect-wallet-id` prefix the
engine demands. A too-short prefix **refuses an ambiguous match** (never a
silent wrong wallet). For large pools, **`--search-address` is recommended**
(full-scriptPubKey match, no prefix-length tuning).

**Bounds (§6 ceilings).** Own pool `K_own ≤ 256`; the optional-cosigner
search space `S_opt ≤ 1e15` (a hard ceiling). Inputs that would exceed a
ceiling **refuse** (exit ≠ 0) rather than run unbounded; below it there is
no time cap, only the measured estimate and progress lines described
above. The own candidate pool is derived **public-only** (the
own xpriv is scrubbed by-move, never lingering un-scrubbed). All refusals
exit ≠ 0.

```sh
# 2-of-3 wsh(multi) template; operator does not recall their own account
# index — over-supply own accounts 0..4 and id-search the result:
mnemonic restore --md1 <template-md1> \
    --from phrase=- --own-account-max 5 \
    --cosigner <cosigner-mk1-A> --cosigner <cosigner-mk1-B> \
    --expect-wallet-id <strong-id-prefix-from-stderr>
```

```sh
# 2-of-3 wsh(multi) template: own key at account 0, two cosigner key cards,
# id-search against the WalletPolicyId printed by `bundle --md1-form=template`:
mnemonic restore --md1 <template-md1> \
    --from phrase=- --account 0 \
    --cosigner <cosigner-mk1-A> --cosigner <cosigner-mk1-B> \
    --expect-wallet-id <id-from-stderr>
```

### Non-canonical descriptor mode

A descriptor is **canonical** when it matches one of the six wrapper
shapes md-codec's `canonical_origin` table recognises — `pkh(@N)`,
`wpkh(@N)`, `sh(wpkh(@N))`, `tr(@N)` key-path-only,
`wsh(multi/sortedmulti(...))`, or `sh(wsh(multi/sortedmulti(...)))`.
Anything else — bare `wsh(@N)`, miniscript bodies like
`wsh(andor(...))`, taproot trees with leaves (`tr(@N, <TapTree>)`),
legacy `sh(sortedmulti(...))` — is **non-canonical**.

**Every `@N` needs a derivation (2026-11-25).** A placeholder with
nothing after it, such as `wpkh(@0)`, is refused (exit 2): md1 would
record it as `@0/*`, which names different keys from a bare key, and
BIP-388 has each placeholder "always followed by" `/**` or `/<M;N>/*`.
Write `@0/<0;1>/*` (receive addresses on 0, change on 1, as most wallets
do; `/**` is the same) or, for a wallet that really uses one chain,
`@0/*`:

```text
error: @0 has no derivation after it: a bare `@0` would be recorded as `@0/*`, which names different keys from the ones typed. Write `@0/<0;1>/*` (receive addresses on 0, change on 1, as most wallets do), or `@0/*` if this wallet really uses a single chain.
```

Only minting is refused: an existing card decodes, verifies and restores
as before.

**Canonical shape, origin-elided `@N` (bug hunt 2026-11-25).** When a canonical
descriptor gives an `@N` no origin (no inline `[fingerprint/path]@N`, no
`--slot @N.path=`), the toolkit uses that shape's canonical origin, with
`<coin>` from `--network`: `m/44'/<coin>'/0'` for `pkh`,
`m/49'/<coin>'/0'` for `sh(wpkh)`, `m/84'/<coin>'/0'` for `wpkh`,
`m/86'/<coin>'/0'` for key-path `tr`, `m/48'/<coin>'/0'/2'` for
`wsh(multi|sortedmulti)` and `m/48'/<coin>'/0'/1'` for
`sh(wsh(multi|sortedmulti))`. A seed slot (`phrase` / `seedqr` /
`entropy` / `ms1`) is derived there and the origin is WRITTEN on the
card. Because the cards record a path the command did not give, stderr
warns, prints the command that states it, and `bundle` exits 4 (see
[Exit status](#mnemonic-bundle-exit-status)):

```text
warning: no origin was given for @0; the toolkit chose m/84'/0'/0' (this descriptor shape's canonical origin) and the cards record it. Verify that your wallet keeps these keys there (compare the first address with it) before trusting the cards.
warning: to state this path explicitly, run:
  mnemonic bundle --network mainnet --descriptor 'wpkh([73c5da0a/84'\''/0'\''/0'\'']@0/<0;1>/*)' --slot @0.phrase=- --json
```

A seed slot on a canonical shape cannot take `--slot @N.path=` (see
below), so for those the command
writes the origin inline in the descriptor, `[fp/path]@N`; other slots
get `--slot @N.path=`. With `--descriptor-file` the command line cannot
carry it, and the second line says instead: `warning: to state this
path explicitly, write [fp/path]@N in the descriptor file.`

An `@N.xpub=` slot takes the canonical origin only when the xpub's own
header agrees (its depth equals the path length and its child number the
last component). This cannot establish the purpose or coin type. A BIP-49
account key and a BIP-84 one can have the same depth and child number.
Check the full path on the signer. If the header disagrees, the bundle is refused (exit 2) and asks for
`--slot @N.path=`. `--slot @N.path=m` (the master node) is refused on a
canonical shape: an empty origin on the card means the canonical origin,
so the master node cannot be recorded there. The same refusal applies
with `--scheme` (for example `--scheme bip84 --slot @0.xpub=... --slot
@0.path=m`). For the same reason an inline fingerprint with no
path, `[fp]@N` (which says the key is the master key of `fp`), is refused
(exit 2) on a canonical shape: give `[fp/<path>]@N`, or drop the brackets. Before this, such a slot was
derived at the MASTER key and the card carried an empty origin.

For the multisig shapes the canonical origin is BIP-48
(`m/48'/<coin>'/0'/2'`), while `--scheme wsh-sortedmulti` defaults to
the BIP-87 family (`m/87'/<coin>'/<account>'`); give an explicit origin if
you need the descriptor-mode wallet to match a template-mode one.

Non-canonical descriptors typically lack per-`@N` origin paths in the
descriptor string itself. The toolkit handles this two ways:

1. **Default path inference** — when an `@N` has no inline
   `[fingerprint/path]@N` annotation AND no `--slot @N.path=` CLI input,
   the toolkit picks a path from the descriptor's outermost wrapper,
   **only when the descriptor is a multisig**, which here means it
   references two or more distinct keys (two or more `@N`), whatever its
   fragments (`multi`, `thresh`, `or_d`, taproot leaves, ...):
   - `wsh(...)` → BIP-48 `m/48'/<coin>'/<account>'/2'` (BIP-48: "Native
     Segwit (p2wsh)"; the Liana / Specter convention);
   - `sh(wsh(...))` → BIP-48 `m/48'/<coin>'/<account>'/1'` (BIP-48:
     "Nested Segwit (p2sh-p2wsh)");
   - any other `sh(...)` (legacy bare P2SH) and any `tr(...)` script
     tree → BIP-87 `m/87'/<coin>'/<account>'`. BIP-48 defines only `1'`
     and `2'`, so it has no path for bare P2SH or taproot; BIP-87 is
     script-agnostic: "Any script that is supported by descriptors (and
     the specific wallet implementation) is compatible with this BIP."
   - a non-canonical descriptor that holds **only one key** gets **no**
     default, whichever family would apply: BIP-48 and BIP-87 are
     multisig hierarchies (BIP-87: "it is best to restrict this
     script-agnostic hierarchy to multisignature wallets only"). For
     example `wsh(and_v(v:pk(@0/<0;1>/*),older(144)))`,
     `sh(wsh(pk(@0/<0;1>/*)))`,
     `wsh(thresh(2,pk(@0/<0;1>/*),sln:after(1000000),sln:older(65535)))`
     (one key and two timelocks), `tr(NUMS,and_v(v:pk(@0/<0;1>/*),after(N)))`
     and the 1-of-1 `tr(NUMS,multi_a(1,@0/<0;1>/*))` are all single-key.
     Two keys make a multisig even without a `multi` fragment:
     `wsh(thresh(2,pk(@0/<0;1>/*),s:pk(@1/<0;1>/*),sln:after(1000000)))`,
     `wsh(or_d(pk(@0/<0;1>/*),and_v(v:pk(@1/<0;1>/*),older(144))))` and
     `tr(NUMS,{pk(@0/<0;1>/*),pk(@1/<0;1>/*)})` take the family default.
     `bundle` refuses a single-key descriptor (`SlotInputViolation`
     `kind:"missing-origin"`, exit 2) when its `@N` has no origin, names
     it, and asks for the key's real origin with `--slot @N.path=m/...`
     or inline `[fp/path]@N`. `verify-bundle`
     mints nothing and still rebuilds such a card at the family default
     when no origin is given, so a single-key card minted at that default
     before 2026-11-26 still verifies with its original command line.
   - The same rule covers the canonical BIP-48 shapes: a 1-of-1
     `wsh(multi(1,@0/**))`, `wsh(sortedmulti(1,@0/<0;1>/*))` or
     `sh(wsh(sortedmulti(1,@0/<0;1>/*)))` (any `wsh` / `sh(wsh)` of
     `multi` / `sortedmulti` with fewer than two distinct keys) whose `@N`
     has no origin does **not** take the canonical `m/48'/...` origin;
     `bundle` refuses it with the same `missing-origin` error (exit 2).
     A canonical shape refuses `@N.path=` beside a phrase, SeedQR or
     `ms1` slot, so for those slots the error adds that only the inline
     `[fp/path]@N` form works. The single-sig canonical shapes (`pkh`,
     `wpkh`, `sh(wpkh)`, key-path `tr`) keep their BIP-44/49/84/86 fill.
     Decoding, `verify-bundle` and `restore` of an existing 1-of-1 card
     are unchanged.

   `<coin>` = `0'` for mainnet, `1'` for testnet/signet/regtest;
   `<account>` consumes `--account N` (defaults to `0'`). An `@N.xpub=`
   slot takes the default only when the xpub's own header agrees (its
   depth equals the path length and its child number the last
   component), as on canonical shapes; otherwise `bundle` and
   `verify-bundle` refuse (exit 2) and ask for `--slot @N.path=`. A
   taproot cosigner xpub exported at `m/48'/<coin>'/<account>'/3'`
   therefore needs `--slot @N.path=m/48'/0'/0'/3'`. A stderr warning
   lists the `@N` indices that received the default and the path
   chosen, the next line prints the command that states it explicitly,
   and `bundle` exits 4 (see [Exit status](#mnemonic-bundle-exit-status)).
   For BIP-87 it adds that the same key serves every script type at one
   account:

   ```text
   warning: no origin was given for @0,@1; the toolkit chose m/87'/0'/0' (BIP-87) and the cards record it. Verify that your wallet keeps these keys there (compare the first address with it) before trusting the cards. The same BIP-87 key serves every script type at one account: use a different --account for each wallet from this seed.
   warning: to state this path explicitly, run:
     mnemonic bundle --network mainnet --descriptor 'tr(50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0,sortedmulti_a(2,@0/<0;1>/*,@1/<0;1>/*))' --slot @0.phrase=@env:S0 --slot @1.phrase=@env:S1 --json --slot '@0.path=m/87'\''/0'\''/0'\''' --slot '@1.path=m/87'\''/0'\''/0'\'''
   ```

   For a legacy bare `sh(...)` descriptor the warning says more,
   because other wallets place legacy P2SH multisig keys elsewhere
   (BIP-45's `m/45'`, or `m/45'/0`, `m/45'/0'/0'`). It is still one
   warning: it names the path used, asks you to compare the wallet's
   first address, and asks for a different `--account` for a second
   wallet from the same seed. Then come the command that states the
   BIP-87 path explicitly and, when a seed slot took the default, the
   command that mints the same bundle at `m/45'` instead (seed slots at
   `m/45'`; an `xpub` slot keeps its path, stated explicitly, because its
   key does not move with its path). `bundle` exits 4:

   ```text
   warning: no origin was given for @0,@1 in a legacy P2SH descriptor (sh(...)); the toolkit chose m/87'/0'/0' (BIP-87) and the cards record it. BIP-48 assigns no path to this script type, and other wallets place legacy P2SH multisig keys elsewhere (for example m/45', m/45'/0, m/45'/0'/0'). Verify that your wallet keeps these keys there (compare the first address with it) before trusting the cards. For a second wallet from the same seed, use a different --account.
   warning: to state this path explicitly, run:
     mnemonic bundle --network mainnet --descriptor 'sh(sortedmulti(2,@0/<0;1>/*,@1/<0;1>/*))' --slot @0.phrase=- --slot @1.xpub=XPUB --slot @1.fingerprint=b8688df1 --json --slot '@0.path=m/87'\''/0'\''/0'\''' --slot '@1.path=m/87'\''/0'\''/0'\'''
   warning: to mint this bundle at m/45' instead, run:
     mnemonic bundle --network mainnet --descriptor 'sh(sortedmulti(2,@0/<0;1>/*,@1/<0;1>/*))' --slot @0.phrase=- --slot @1.xpub=XPUB --slot @1.fingerprint=b8688df1 --json --slot '@0.path=m/45'\''' --slot '@1.path=m/87'\''/0'\''/0'\'''
   warning: m/45' has no coin or account level (every --account and network gives the same keys); pass the same m/45' origins to verify-bundle.
   ```

   (`XPUB` stands for the `xpub6CbhrPzY…` value typed; the command
   repeats it in full.) `m/45'` has no coin or account level, so
   `--account` and the network do not separate keys there: every account
   and network gives the same keys. `verify-bundle` rebuilds the card
   from the slots it is given, so pass it the same `--slot @N.path=`
   values.

   Neither command repeats a secret typed on the command line (see
   [Exit status](#mnemonic-bundle-exit-status)).

   Before 2026-11-25 a bare `sh(...)` defaulted to BIP-48 `1'`, the
   P2SH-P2WSH path, and a `tr(...)` to `m/48'/<coin>'/<account>'/3'`,
   which no BIP defines. Restore reads the origin recorded in an old card.
   When repeating `verify-bundle --descriptor`, give each original path
   explicitly with `--slot @N.path=m/48'/<coin>'/<account>'/3'` for the old
   taproot default or `1'` as the last step for bare sh. Otherwise the new
   default can produce a different xpub and a verification mismatch.
2. **Explicit per-`@N` override** — either inline BIP-380 syntax
   `[deadbeef/48'/0'/0'/2']@N` embedded in the descriptor, or
   `--slot @N.path=m/48'/0'/0'/2'` on the CLI. Either takes precedence
   over the default. The slot-CLI form is most useful when the user
   wants distinct paths per cosigner without re-typing the descriptor.

#### Example: 3-key time-locked inheritance wallet

This descriptor expresses an inheritance flow: `@0` can spend
unconditionally after Bitcoin block 1,200,000; `@1` can spend after
a 4032-block relative timelock; `@2` after 32,768 blocks. Cosigners
`@0`, `@1`, `@2` each derive at the BIP-48 default
`m/48'/0'/0'/2'` from their respective BIP-39 phrases.

:::danger
The three BIP-39 phrases below are public test vectors; chain
watchers have long since swept anything ever derived from them.
**Never engrave or fund a wallet built from these phrases.** Generate
fresh entropy for real wallets (see
[Test seeds and example data](#appendix-f-test-seeds-and-example-data)).
:::

The miniscript body is single-line; using a shell variable keeps the
recipe readable while preserving that constraint:

```sh
DESC='wsh(andor(pkh(@0/<0;1>/*),after(1200000),or_i(and_v(v:pkh(@1/<0;1>/*),older(4032)),and_v(v:pkh(@2/<0;1>/*),older(32768)))))'
```

##### Default text-form output

Running `bundle` without `--json` prints the cards directly to stdout
in a human-readable form — by default each card is printed once, in the
dense single-line form, which is what intake normalises to and what
pipes into another tool without a filter (`--group-size 5` gives the
space-separated groups of five that suit steel engraving and reading
aloud during verification):

```sh
export SEED_0='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'
export SEED_1='legal winner thank year wave sausage worth useful legal winner thank yellow'
export SEED_2='letter advice cage absurd amount doctor acoustic avoid letter advice cage above'
mnemonic bundle --network mainnet --account 0 \
  --descriptor "$DESC" \
  --language english \
  --slot '@0.phrase=@env:SEED_0' \
  --slot '@1.phrase=@env:SEED_1' \
  --slot '@2.phrase=@env:SEED_2'
```

Stdout (the cards — under v0.21.0+ SPEC §5.8 per-slot emission, all three cosigners now get their own ms1 card when phrases are supplied for all three slots):

```{.text include="41-bundle-inheritance-cards.out" lines="1-29"}
PLACEHOLDER — generated from transcripts/41-bundle-inheritance-cards.out lines 1-29 at build
```

Each card type is printed once, unbroken (the default). The grouping
separators are non-load-bearing — pass `--group-size 5` for the
5-character groups that suit steel-plate engraving and reading aloud
during verification; intake strips the separators, so every form decodes
back to the same payload.

Stderr (the chosen-origin warning, the command that states the path
explicitly, and the bundle-summary engraving card). `bundle` exits 4
here, because the cards record a path the command did not give (see
[Exit status](#mnemonic-bundle-exit-status)); the cards on stdout are
the same either way:

```{.text include="41-bundle-inheritance-cards.err" lines="1-17"}
PLACEHOLDER — generated from transcripts/41-bundle-inheritance-cards.err lines 1-17 at build
```

The engraving-card block on stderr is a wallet-level summary the user
copies onto a separate piece of paper kept with the bundle; it lists
the per-cosigner fingerprint+origin triples and the recovery rule.
This inheritance descriptor is a general policy, not k-of-n (its
timelocked branches decide which key sets can spend), so the card
prints no `# Threshold:` line, and its Recovery line tells the holder
to keep all 3 signing keys, any hash preimages the policy names, and
md1. A plain k-of-n descriptor prints `# Threshold: K of N` and
`# Recovery: any K of N signing keys + md1 (template card).` instead;
so does every multisig `--scheme`. A descriptor is plain k-of-n when
the only child of `wsh`, `sh` or `sh(wsh)` is `multi`, `sortedmulti`,
`multi_a`, `sortedmulti_a`, or a `thresh` whose children are all
`pk`/`pkh` keys with only `s:`/`a:` wrappers, or when that operator is
the only leaf of a `tr` whose internal key is the NUMS point. A
single-key bundle prints neither line. The `e35c1` / `5521` short tags
are chunk-set-id hex prefixes for the corresponding cards, useful when
matching a recovered card-set back to its bundle.

All this is for the default md1, which holds the keys. With
`--md1-form=template` it holds none, and the Recovery line of every multisig
also names the key cards of all N: `# Recovery: any K of N signing keys + the
key cards (mk1) of all N + md1 (template card).`

##### JSON envelope form (`--json`)

For programmatic consumption — and crucially for the verify-bundle
round-trip in the next section — re-run the same invocation with
`--json` and redirect stdout to a file. Stderr is unchanged. The file holds
the three `ms1` cards, so it goes into a private directory; delete it after
the next section (`rm -r "$dir"`). These are the published test phrases. Never type a real phrase or passphrase
into an `export` line: see [A file or a variable that holds a secret](#secret-files).

```sh
export SEED_0='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'
export SEED_1='legal winner thank year wave sausage worth useful legal winner thank yellow'
export SEED_2='letter advice cage absurd amount doctor acoustic avoid letter advice cage above'
umask 077
dir=$(mktemp -d -p /dev/shm)
mnemonic bundle --network mainnet --account 0 \
  --descriptor "$DESC" \
  --language english \
  --slot '@0.phrase=@env:SEED_0' \
  --slot '@1.phrase=@env:SEED_1' \
  --slot '@2.phrase=@env:SEED_2' \
  --json > "$dir/inheritance-bundle.json"
```

The resulting `inheritance-bundle.json` envelope (pretty-printed
via `python3 -m json.tool`):

```{.text include="41-bundle-inheritance-json.out"}
PLACEHOLDER — generated from transcripts/41-bundle-inheritance-json.out at build
```

Things to notice in the envelope:

- **`origin_path`** = `m/48'/0'/0'/2'` — the default-inferred BIP-48
  cosigner path, applied to every `@N` placeholder that lacked an
  inline `[fp/path]@N` annotation or `--slot @N.path=` override.
- **`ms1`** is a 3-element array with **all three entries populated**
  — per SPEC §5.8 emission rule (added in toolkit-v0.21.0; uniform
  across all bundle modes), every phrase-bearing slot's entropy is
  encoded as that slot's ms1 card independently. The byte values for
  `ms1[0]`, `ms1[1]`, `ms1[2]` correspond 1:1 to the
  `--slot @0.phrase=` / `--slot @1.phrase=` / `--slot @2.phrase=`
  inputs above. In a real-world multi-cosigner deployment each
  cosigner generates their own ms1 card on their own machine from
  their own phrase (they never see the other cosigners' phrases);
  the consolidated 3-entry `ms1` array shown here is what happens
  when a single operator runs the bundle with all three phrases at
  once — the typical inheritance-rehearsal or backup-audit case.
  If a slot is supplied as watch-only (e.g., `--slot @i.xpub=...`),
  its `ms1[i]` entry is `""` per §5.8 (the "hybrid" example in the
  SPEC). Each cosigner physically holds (engraves, geographically
  separates) only THEIR own ms1 card alongside the shared `md1`
  wallet-policy card and all three `mk1` watch-only cards.

  Equivalent per-cosigner conversion (each cosigner runs this on
  their own machine; produces the same `ms1[i]` byte content):

  ```sh
  # Cosigner @1 generates their personal ms1 backup (phrase on stdin)
  printf '%s' 'legal winner thank year wave sausage worth useful legal winner thank yellow' \
    | mnemonic convert --from phrase=- --to ms1
  # → ms1: ms10entrsqplh7lml0alh7lml0alh7lml0als5cclar2zmksh6

  # Cosigner @2 generates theirs
  printf '%s' 'letter advice cage absurd amount doctor acoustic avoid letter advice cage above' \
    | mnemonic convert --from phrase=- --to ms1
  # → ms1: ms10entrsqzqgpqyqszqgpqyqszqgpqyqszqqlfm7mep84hunu
  ```

- **`mk1`** is a `Vec<Vec<String>>` — outer per cosigner, inner per
  bech32-chunk. The two-chunk shape per cosigner is the canonical
  mk1 chunking for the wrapped key card. Each key card has its own
  `chunk_set_id`, made from the card's content, so the verify-bundle
  intake can group chunks back per cosigner before mk-codec decode. The
  same card made by `mk encode` without `--short-path` has the same strings.
- **`md1`** is a 7-chunk wallet-policy descriptor card, shared across
  all three cosigners (the descriptor body is the same — only the
  cosigner xpubs and origins differ).
- **`multisig.cosigners[]`** carries the three master-fingerprint /
  origin-path / xpub triples the toolkit derived from the supplied
  BIP-39 phrases at the inferred path. These are the watch-only
  binding records used by external wallets (Sparrow, Specter, etc.)
  when importing the descriptor.
- **`multisig.threshold`** is `null` here, because this descriptor is a
  general policy, not k-of-n. It is the integer K for a plain k-of-n
  descriptor and for every multisig `--scheme`.

#### Verifying the inheritance bundle (v0.20.0+)

Round-trip the emitted JSON envelope through `verify-bundle` to
confirm every card decodes back to the seed at the inferred path.
The `--bundle-json` intake reads the same three-card vector the
preceding `bundle` invocation just wrote:

```sh
mnemonic verify-bundle --network mainnet --account 0 \
  --descriptor "$DESC" \
  --slot '@0.phrase=@env:SEED_0' \
  --slot '@1.phrase=@env:SEED_1' \
  --slot '@2.phrase=@env:SEED_2' \
  --bundle-json "$dir/inheritance-bundle.json"
```

The preceding `bundle` and `verify-bundle` commands emit stderr
disclosures alongside the JSON / stdout. From `bundle`:

```{.text include="41-inheritance.out" lines="1-7"}
PLACEHOLDER — generated from transcripts/41-inheritance.out lines 1-7 at build
```

The first warning is the default-origin warning firing on this
recipe's non-canonical `wsh(andor(...))` descriptor: no `@N` names an
origin, so the toolkit chose the BIP-48 path, wrote it on the cards,
and exits 4 (Brian's ruling of 2026-11-26). The command after it is
this one with `--slot @N.path=m/48'/0'/0'/2'` added for each key; run
it, or write `[fp/path]@N` in the descriptor, and `bundle` exits 0 with
the same cards. `verify-bundle` prints its own `info:` line (the first
line of its output below), naming the path it assumes to rebuild the
expected cards.
Neither command emits a secret-on-argv line, because the three phrases
arrive through the `@env:` sentinel rather than on argv — on argv they
would be REFUSED before the command line was parsed.

Expected output (one block per cosigner; final `result: ok`):

```{.text include="41-inheritance.out" lines="8-35"}
PLACEHOLDER — generated from transcripts/41-inheritance.out lines 8-35 at build
```

Per SPEC §5.8 emission rule (v0.21.0+), descriptor mode populates
`ms1[i]` for every phrase-bearing slot, so the round-trip reports
all three slots as `ok` on both `ms1_decode` and `ms1_entropy_match`.
The `not checked: watch-only slot` report appears only when a slot was
bound via `--slot @i.xpub=` rather than `@i.phrase=` (the "hybrid"
case in SPEC §5.8). Pre-v0.21.0 bundles — where `ms1[1+]` was `""`
despite phrases being supplied for those slots — are rejected by
v0.21.0 verify-bundle with `ms1_decode[i]: fail` per SPEC §5.7
case 4; the v0.21.0 migration note in SPEC §5.8 explains.

`verify-bundle` re-applies the same canonicity-aware default-path
inference on the descriptor before binding the supplied cards, so the
round-trip works without re-typing the inferred path on the CLI.

Prior to v0.20.0, this multi-cosigner round-trip failed with
`ChunkedHeaderMalformed`; the bugfix shipped in `mnemonic-toolkit-v0.20.0`
(FOLLOWUP `verify-bundle-multi-cosigner-mk1-chunk-assembly`). v0.21.0
followed with the SPEC §5.8 per-slot ms1 emission fix that this
example illustrates (FOLLOWUP `synthesize-descriptor-deduplicate-with-unified`
tracks the next-step refactor opportunity).

#### Example: script-path-only P2TR wallet (NUMS sentinel)

```sh
mnemonic bundle --network mainnet \
  --descriptor 'tr(NUMS, and_v(v:pk(@0/*), after(1200000)))' \
  --language english \
  --slot '@0.phrase=…' \
  --slot '@0.path=m/…'
```

`NUMS` is a literal token the toolkit substitutes with the BIP-341
unspendable internal-key hex
`50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0`
before rust-miniscript parses. The resulting wallet is P2TR (bech32m
addresses) with key-path spending intentionally disabled — only the
tap-script path is spendable. This tree holds only one key, so it is not a multisig,
and it gets no default origin: give the path at which `@0`'s key
lives with `--slot @0.path=` (or inline `[fp/path]@0`); without it `bundle`
refuses (see the inference rule above).

#### Refusal cases

| Trigger | Stderr |
|---|---|
| Descriptor with only one key (non-canonical `wsh(...)`, `sh(wsh(...))`, `tr(...)` script tree or bare `sh(...)`, or a canonical 1-of-1 `wsh` / `sh(wsh)` of `multi` / `sortedmulti`) and an `@N` lacking an origin | `error: no origin was given for @{N}, and this descriptor holds only one key. BIP-48 (m/48'/...) is for wallets with two or more keys, so no default origin is assumed. Give each key's real origin with --slot @N.path=m/... or inline [fp/path]@N in the descriptor.` (exit 2; `BIP-87 (m/87'/...)` for a `tr(...)` or bare `sh(...)`; on a canonical 1-of-1 shape a seed slot (phrase, SeedQR, entropy or `ms1`) adds `On this descriptor shape a seed slot (@N) takes only the inline form.`) |
| Bare `tr(<miniscript>)` (no internal key) | `error: tr() requires an internal key. For script-path-only spending use tr(NUMS, <ms>); for full taproot use tr(@<index>, <ms>) with a slot binding for the internal key.` |
| Canonical descriptor + `--account != 0` | `error: --account != 0 is meaningful only with --scheme; descriptor mode encodes account index in the @i origin path.` |
| `--slot @N.fingerprint=X` AND inline `[Y/...]@N` disagree | `error: --slot @{N}.fingerprint specifies X but descriptor @{N} annotation specifies Y` (exit 2) |
| The fingerprint of a phrase or SeedQR slot disagrees with inline `[Y/...]@N` | `error: --slot @{N}.<phrase or seedqr> derives master fingerprint X but descriptor @{N} annotation specifies Y` |
| `--slot @N.fingerprint=X` beside a seed whose master fingerprint is `Y` | `error: --slot @{N}.fingerprint specifies X but the seed given for @{N} has master fingerprint Y. Check that seed and the passphrase.` (exit 2; `verify-bundle` refuses it too) |
| `--slot @N.path=X` AND inline `[Y/Z]@N` paths differ | `error: slot @{N} path mismatch: --slot says X, descriptor inline [.../Z] disagrees; supply consistent values or remove one source.` (exit 2, `kind: "path-conflict"`: one input that disagrees with itself, as a slot fingerprint that disagrees with its annotation is; Brian, 2026-11-26) |
| Canonical descriptor + `--slot @N.phrase= + --slot @N.path=` | `error: slot @{N} has both secret-bearing input and watch-only input; pick one per slot.` (the same for `seedqr`, `entropy` and `ms1`; a seed with a path is legal only in non-canonical mode) |
| `@N`/key use-site path ends in a fixed step (`/0/*`, `/0h/*`) | refused, exit 2 (`DescriptorParse`) — message names the offending residue and the multipath remedy; see [Non-representable use-site steps](#non-representable-use-site-steps). The BIP-388 `/**` shorthand is **accepted** (expanded to `/<0;1>/*`), not refused |
| `@N`/key multipath repeats a value (`<0;0>`, `<0;1;0>`) | refused, exit 2 (`DescriptorParse`) — ``error: @N multipath `<0;0>` repeats the value 0; BIP-389 forbids duplicate values in a multipath tuple, so this descriptor is invalid; copy the tuple from your wallet's own descriptor (most wallets use `<0;1>`: receive 0, change 1)``; see [Non-representable use-site steps](#non-representable-use-site-steps) |

---

## `mnemonic verify-bundle`

Re-derive expected card content from a seed (or from a partial set
of cards) and report per-card pass/fail plus the overall verdict.

See [Consensus-masked relative timelocks](#consensus-masked-relative-timelocks)
for the non-blocking `older()` advisory this command emits on intake.

### Synopsis

```sh
mnemonic verify-bundle --network <NETWORK> [OPTIONS] [--ms1 ...] [--mk1 ...] [--md1 ...]
```

### Flags

| Flag | Purpose |
|---|---|
| `--network <NETWORK>` | mainnet / testnet / signet / regtest |
| `--scheme <SCHEME>` | as for `bundle` |
| `--descriptor <DESCRIPTOR>` | user-supplied descriptor; accepts either a BIP-388 `@N` template (keys supplied via `--slot`) **or a bare concrete descriptor** with inline `[fp/path]xpub` keys (watch-only output; a `--slot` beside it is refused, exit 2, because its key or seed would not be checked: to check a seed against the cards, give `--scheme` or an `@N` descriptor with `--slot @N.phrase=`); **(v0.57.0) or a BIP-388 wallet-policy JSON** `{name, description_template, keys_info}` (the template may stand under `desc_template` instead, as in Coldcard Edge's own policy file; auto-detected by a leading `{`), expanded to the concrete descriptor before verifying — parity with `bundle`/`export-wallet --descriptor`; both apostrophe and `h`-form hardened paths are accepted |
| `--descriptor-file <DESCRIPTOR_FILE>` | descriptor read from file (also accepts a BIP-388 wallet-policy JSON, same as `--descriptor`). `-` reads stdin; a file named `-` is `./-`. |
| `--threshold <THRESHOLD>` | multisig threshold |
| `--multisig-path-family <FAMILY>` | bip48 or bip87 |
| `--privacy-preserving` | match a privacy-preserving mk1 emission |
| `--language <LANGUAGE>` | BIP-39 wordlist |
| `--passphrase <PASSPHRASE>` | BIP-39 mnemonic passphrase |
| `--passphrase-stdin` | read `--passphrase` from stdin (raw, NULL-byte preserving); single stdin per invocation |
| `--passphrase-exact` | use the passphrase exactly as given; without it spaces, tabs and a byte-order mark at its ends are removed, with a note (see [How `--passphrase` is read](#how---passphrase-is-read-every-subcommand)) |
| `--account <ACCOUNT>` | BIP-32 account index; must be below 2147483648 (2^31), else refused (usage error, exit 64) |
| `--origin <ORIGIN>` | (#28) explicit BIP-32 origin path (e.g. `m/84'/0'/7'`) for the own key of a **keyless single-sig or multisig template** bundle (`bundle --md1-form=template`); derives the key at this path instead of the canonical `m/<purpose>'/<coin>'/<account>'` default. Only for a keyless template bundle; refused otherwise (exit 2). See [Template-only md1](#template-only-md1) |
| `--expect-wallet-id <PREFIX>` | (#28) expected `WalletPolicyId` hex prefix for a keyless single-sig or multisig template bundle. When set, verify-bundle recomputes the id from the completed, fully-keyed, explicit-origin wallet and matches its leading bytes; a mismatch is a **failed check** (overall `mismatch`, exit 1). An empty, odd-length or non-hex, or longer-than-16-byte prefix is refused (exit 2), as on [`restore`](#mnemonic-restore). Only meaningful for a template bundle; on any other bundle it is refused (usage error, exit 64, `--expect-wallet-id requires a keyless template md1`). Checked under `--origin` too: the id covers the origin actually used. See [Template-only md1](#template-only-md1) |
| `--from <FROM>` | (#28 phase 2) the operator's OWN seed for completing a keyless **multisig / general** TEMPLATE bundle (`bundle --md1-form=template`, n≥2). Same grammar + semantics as [`restore --from`](#mnemonic-restore) (`ms1=` / `phrase=` / `entropy=` / `seedqr=`; `@env:VAR` or stdin). REQUIRED to complete a multisig template; refused for a single-sig template (exit 64) or a bundle that has its keys (exit 2), which it would not check. The own key is derived at `--account` (a single own account for verify) honoring `--origin`. See [Multisig template completion](#multisig-template-completion) |
| `--cosigner <COSIGNER>` | (#28 phase 2) an UNASSIGNED cosigner key (`mk1` / xpub) for completing a keyless multisig / general TEMPLATE bundle; repeat per cosigner card. Same grammar + semantics as [`restore --cosigner`](#mnemonic-restore): the bare form is search-placed, `@N=<mk1\|xpub>` assigns it explicitly. Only with `--from` + a keyless multisig template. Refused on a single-sig template (exit 64) or beside keys (exit 2). Distinct from `--mk1` (the engraved key cards, each compared with the wallet) |
| `--own-account-max <OWN_ACCOUNT_MAX>` | Keyless multisig templates only. An ordinary scheme comparison refuses this option (exit 64). Use `--account` to compare one account. (v0.70.0; #28 phase 2) RANGE fallback for the OWN seed's account when the exact account is unknown: derive the own seed at every account in `0..K` and let the multisig-template **own-account subset-search** select the account actually used (own-only — the `--cosigner` cards must be EXACT; over-supply cosigners with `--search-cosigner-subset`). NEW on `verify-bundle` (mirrors [`restore --own-account-max`](#mnemonic-restore)). Mutually exclusive with `--account` (clap `conflicts_with` — `--own-account-max K` ALONE passes; the scalar `--account` default is ignored). `K ≤ 256`. Threaded into the SAME shared completion engine `restore` uses (verify == restore). See [Subset-search / over-supply completion](#subset-search-over-supply-completion) |
| `--search-cosigner-subset` | (v0.70.0; #28 phase 2) **OPT-IN bounded cosigner-subset search.** By default (OFF) a multisig template completion requires the supplied `--cosigner` cards to be EXACT (own-only — over-supplying cosigners refuses). With this flag the operator MAY over-supply `--cosigner` cards (unsure which/how many cosigners belong); the search resolves the correct cosigner subset too. NEW on `verify-bundle` (mirrors [`restore --search-cosigner-subset`](#mnemonic-restore)). The space grows, so a LONGER `--expect-wallet-id` prefix may be needed; bounded by the §6 hard ceiling. Mutually exclusive with `--cosigner @N=`. Threaded into the SAME shared completion engine `restore` uses (verify == restore). See [Subset-search / over-supply completion](#subset-search-over-supply-completion) |
| `--search-address <SEARCH_ADDRESS>` | (#28 phase 2) a known receive (or change) ADDRESS of the wallet; triggers **address-search** for a multisig-template completion (mirrors [`restore --search-address`](#mnemonic-restore)). Recommended over `--expect-wallet-id` (full-scriptPubKey match). A `multi` and a `sortedmulti` wallet of the same keys can share an address. On a route that runs no address search (a keyed bundle, a single-sig template bundle, `--descriptor`, `--scheme`) it is refused (exit 64, `--search-address requires a keyless multisig template md1`) |
| `--search-addr-min <SEARCH_ADDR_MIN>` | (#28 phase 2) inclusive lower address index for `--search-address` (default 0; mirrors `restore`) |
| `--search-addr-max <SEARCH_ADDR_MAX>` | (#28 phase 2) exclusive upper address index for `--search-address` (default 20; mirrors `restore`) |
| `--search-chain <SEARCH_CHAIN>` | (#28 phase 2) which BIP-32 change-chain branch(es) `--search-address` scans: `receive` (chain 0, default), `change` (chain 1), or `both` (mirrors `restore`) |
| `--allow-search-time <ACCEPT_SEARCH_TIME>` | **Deprecated and ignored since v0.99.0** (as on [`restore`](#mnemonic-restore)): accepted so existing scripts do not fail, but there is no search-time ceiling any more; the completion reports a measured estimate and progress instead |
| `--slot <SLOT>` | repeating slot input `@N.<subkey>=<value>`; subkeys mirror `mnemonic bundle --slot` (`phrase`, `seedqr`, `entropy`, `ms1`, `xpub`, `master_xpub`, `fingerprint`, `path`, `wif`, `xprv`); for secret-bearing subkeys `=-` reads from stdin. `seedqr` (v0.31.3+) decodes a 48- or 96-digit SeedQR string inline. `ms1` (v0.41.0+) decodes a raw BIP-93 codex32 secret inline (language-preserving; `--language` conflicting with the slot's wire language is refused with exit 2; a K-of-N share is rejected with a pointer to `ms-shares combine`, except the share at index `s`, the secret itself, which `ms-shares combine` does not take), mirroring `mnemonic bundle --slot @N.ms1=`. The same slot checks as `bundle --scheme` apply (since bug hunt 2026-11-25): `@N.path=` / `@N.fingerprint=` beside a seed slot is refused, and an `@N.xpub=` slot with no `@N.path=` whose header contradicts the default origin is refused, as is one with the prefix of another script (all exit 2; see [What a key says of itself](#what-a-key-says)). |
| `--bundle-json <PATH>` | read the bundle from a JSON file emitted by `bundle --json`. `-` reads stdin; a file named `-` is `./-`. |
| `--ms1 <STRING>` | repeating; one ms1 card. Every card given is compared: one that holds no seed of this wallet is a failed `ms1_entropy_match` row (exit 1). On a watch-only run the card's seed must give the key on one of the `mk1` cards, at its path, with the `--passphrase` given. `--ms1 -` reads one card from stdin (at most one; empty or separator-only stdin is refused); `--ms1 @env:VAR` also works. An inline card on argv is used as given, with a warning (see [argv refusal](#argv-refusal)) |
| `--mk1 <STRING>` | repeating; one mk1 card. Every card given is compared; on a multisig wallet one that no cosigner slot takes is a failed `mk1_xpub_match` row (exit 1) |
| `--md1 <STRING>` | repeating; one md1 card |
| `--json` | JSON output |
| `--allow-coin-type-mismatch` | go on when an origin path's coin type (`0h` or `1h`) disagrees with its key or the network: the output is for the run's network, every path is kept as written, and a warning (`warning: network mismatch (coin type) accepted with --allow-coin-type-mismatch: ...`) is printed each time. Without it the run is refused (exit 8). It never passes a key, address or file of the other network |
| `--help` | print help |

**Positional strings** are routed by HRP (`mk1`, `md1`). A positional
`ms1` card is read as given, with a warning (exit as the verb's own); an
`mt1` string or an `mt1` prefix of any length gets the bearer warning (it
is not an input of this verb); each names only its position and length. A
positional with no recognised HRP is refused (exit 2) without being echoed. A
`--md1`/`--mk1` value with the wrong HRP names that HRP only when it is a
known one. See [`mnemonic repair`](#mnemonic-repair)'s flag notes.

**A template set.** The keys and the seed rebuild the wallet, and `OK` says that
it is the wallet of the cards. A card that you did not give was not checked, and
`verify-bundle` says so: `note: no seed card was checked. Supply --ms1 to
verify the seed backup.`, or `note: 1 seed card(s) checked, for 2 keys. A seed card
that you did not give is not checked.` (a seed card given more than once counts
once), and, for a multisig template, `note: no key card was
checked as a plate. Supply every string of every key card with --mk1 to verify
them.`

### What is compared: the content, not the spelling

Every card is compared by what it decodes to. A string in capitals (as in a QR
code) or with spaces is the same card. An `ms1` whose letters differ and that
holds the same seed says `ms1_entropy_match: ok ms1 holds the same seed
(written differently)`.
A card with another seed fails the row, which shows no letter of either card, in text and in `--json`.

The row `md1_origin_match` compares each key origin that the `md1` states: the master fingerprint and the path. Another
one fails (exit 1): `@1: expected master fingerprint b8688df1, card declares deadbeef`. A card that states none passes,
and the row says so. `@1` is the number that you typed, also where the `md1` numbers its keys in another order.

When the `md1` and a key card state different parent fingerprints for one key, stderr has a warning, and the exit code
does not change: `warning: cosigner[0] mk1 xpub parent_fingerprint (bac14839) does not match the md1's (deadbeef); the
keys and the addresses are the same, but only one of the two xpub texts is the signer's own: compare them with the
signer`. `00000000` says that it was not known, and is not compared.
An xpub that you type is compared with the key card as a whole: when both state a parent fingerprint and the two
differ, `mk1_xpub_match` fails (exit 1).

The row `mk1_wallet_tie` (`mk1_wallet_tie[i]` for each cosigner) compares the
wallet a key card names, by its [tie](#wallet-tie-glossary), with this wallet.
One key can stand in two wallets, and the other wallet's key card then has the
right key, fingerprint and path. If no key card names this wallet, such a card
fails the row (exit 1) with both ties: look for this wallet's own key card. If
another card of the bundle names this wallet, the row passes and says so. A key
has two rows if its `--mk1` card and its `--cosigner` card name different wallets.

A card made with `--untied` names no wallet. Its row reads `mk1_wallet_tie: not
checked: the card names no wallet`, and the last line `result: ok (wallet tie not
compared for 1 key card: it names no wallet)`, exit 0. Its key, fingerprint and
path were compared. In `--json` the row has `"status": "not checked"`,
`"passed": null` and the reason in `decode_error`.

### A multisig template and nothing that names the wallet {#verify-bundle-template-unverified}

A keyless multisig template that is completed with `--cosigner @N=` makes a
wallet of whatever keys it is given, so something must name the wallet: the
ties of the key cards, those given with `--cosigner` too, or a whole
`--expect-wallet-id`. If a card names another wallet and none names this one, its
row fails (exit 1), and a `note:` says what it can come from: the `--passphrase`
was left out, an `@N=` puts a card in the wrong place, or a card is from another
wallet. If nothing names the wallet, stdout says `UNVERIFIED (multisig template
recomposed)`, `--json` has `"result": "unverified"`, a `warning:` says what to
compare, and the exit code is 4.

The key card of every key with `--mk1` shows a left-out `--passphrase` even when
the cards name no wallet, so the verdict is then `OK`, with a `warning:`: such
cards cannot show a card of another wallet or a wrong `@N=`. In both cases the
second receive address is printed too: compare the two with ones you know.

With `--search-address` and cards that name no wallet the verdict is `OK` too. If
a `multi` and a `sortedmulti` wallet of these keys share the address given, a
`warning:` says so, and the `note: address …` line after it shows the address to
compare, as [`restore`](#restore-wallet-tie) does.

### A check that did not run {#verify-bundle-not-checked}

A row is `ok`, `fail` or `not checked`. `not checked: <why>` says that the
check had nothing to compare (a watch-only slot has no `ms1`, a card that does
not decode has no key) and proves nothing: `result: ok` speaks for the rows
that ran. In `--json` such a row has `"status": "not checked"` and
`"passed": null`, and every row has a `status`. Up to v0.113.1 it said
`"passed": true`, so read `status`, or count only `passed == true` as a pass.
The exit code does not change for a row that did not run.

### A mismatch, and an `md1` card of another version

A mismatch says that the cards and this run's options disagree. Check the
scheme, the account and the network before you doubt a card. When only the
key, path and `mk1_wallet_tie` rows fail, a last `note:` line on stderr names the options the
cards were compared with:

```text
note: these rows do not by themselves mean a bad card. The cards were compared with the wallet that this run's options describe (--network testnet, --scheme bip44, --account 0). If the bundle was made with other options, rerun with those. Keep the cards.
```

A wrong or left out passphrase changes the master fingerprint too, and so do
another seed and the key card of another wallet: from the cards alone they look
the same. The last line then names them all, what you typed first:

```text
note: either --passphrase, --account, --scheme or the seed is not the one this wallet was made with, or a card is from another wallet. Keep the cards. Rerun with the right options: what still differs then is from another wallet.
```

Without a passphrase in the run it begins `either this wallet was made with a
--passphrase and none was given`. No such line stands under a card that is only
damaged, missing or given twice: the row itself says what is wrong.

An `md1` card of another version (for example one made by an earlier
release) is not compared at all: `verify-bundle` stops before the first row,
with exit `2`, the refusal and its `note:` line (see [Strings of an unread
version](#mnemonic-repair-md1-unreadable-version)). `--bundle-json` is the
same.

### Non-representable use-site steps

`verify-bundle` applies the same [use-site residue reject](#non-representable-use-site-steps)
as `bundle` / `import-wallet` when re-parsing a `--descriptor` /
`--descriptor-file` input, and **both intake paths reject at exit 2**
(`DescriptorParse`) *before* any comparison against the supplied cards
runs — a **concrete** descriptor (inline keys) and an **`@N`-template**
descriptor (keys supplied via `--slot`) alike.

> **Changed in v0.97.0.** The `@N`-template path previously rejected at
> exit 4. Descriptor **input** errors on `verify-bundle` — an unparseable
> descriptor, an unreadable `--descriptor-file`, or an unsupported
> `--slot` subkey — are now exit 2, the same as `bundle`. Exit 4 from
> descriptor-mode verify now means only: **the cards mismatched**, a
> **dead/pathless card partial-decoded** (`result: partial`), or
> **BIP-388 key-distinctness failed**. `$?`-gated scripts that treated
> exit 4 from this path as "possible bundle corruption" should treat
> exit 2 as "fix your input".
>
> **Changed again at the constellation exit-code cutover.** A card
> mismatch is now exit 1, a failed BIP-388 key-distinctness check and an
> undecodable supplied card are exit 2, and exit 4 means `result:
> partial`, or a multisig template with [nothing that names the
> wallet](#verify-bundle-template-unverified) (see
> [Appendix J](#appendix-j-exit-codes)). A supplied md1
> that decodes but is a template only (the `md1_wallet_policy` check
> fails, so there are no keys to compare) is exit 2 too: the card is the
> wrong kind of input, not a card that disagrees with the seed. Each
> check carries its class explicitly; a failing check outside both
> classes would be a toolkit bug (exit 101).

### Worked example

See [Verifying a bundle](#verifying-a-bundle).

### Auto-fire on decode failure (v0.22.1)

When `verify-bundle` encounters a `ms_codec` / `mk_codec` / `md_codec`
decode failure on the SUPPLIED side of the bundle (corrupted engraving
re-typed into `--ms1` / `--mk1` / `--md1` or supplied via
`--bundle-json`), the BCH error-correction primitive from `mnemonic
repair` auto-fires — but only when stdout is attached to a TTY (the
v0.22.1 D18 default). The behavior matrix:

| TTY? | `--no-auto-repair`? | Outcome |
|---|---|---|
| yes | no | Auto-fire attempts a correction: **mk1** (a full `chunk_set_id` group that reassembles cleanly) / **md1 chunked** (multi-chunk, or chunked-of-1 — e.g. the `mnemonic bundle` / `--md1-form=template` shape) — exit 2 + repair report on stderr, corrected chunk on stdout (the report is advice: the verb still failed on an invalid input, so the code is the same as in a pipe; run `mnemonic repair` and re-verify with the corrected card). **md1 non-chunked** (v0.86.0 — the plain `md encode` single-string form; no cross-chunk/content-id oracle, see [md1 non-chunked demotion](#mnemonic-repair-md1-non-chunked-demotion) below) and **ms1** (Cycle F) — NO short-circuit. The md1 non-chunked candidate falls through with a one-line stderr advisory pointing at `mnemonic repair --md1`; the ms1 corrected candidate is instead compared to the expected (typed) seed via the `ms1_decode` / `ms1_entropy_match` check rows below |
| yes | yes | Legacy VerifyCheck row (`md1_decode` / `mk1_decode` fails) + `result: mismatch` + exit 2 |
| no (pipe / redirected / CI) | no | Legacy VerifyCheck row + exit 2 (preserves automation contract) |
| no | yes | Legacy VerifyCheck row + exit 2 |

The exit code does not depend on whether stdout is a terminal: an
undecodable supplied card is exit 2 in every row.

**Principled distinction across all CLIs:** exit bit 16 means a
correction was applied and the corrected value used; it is **verified
now** (an mk1/**chunked** md1 cross-chunk reassembly hash or content-id
check; a unique full-checksum `--max-indel` recovery) **or verifiable
by reassembly later** (an incomplete mk1 `chunk_set_id` group or md1 chunk set, once the
rest of its set is supplied). Bit 4 is added (exit 20) when a
bounded-distance BCH SUBSTITUTION correction spent the checksum's
error-detection budget and has **no self-oracle** — this is ms1's case
always, a **non-chunked** md1 single-string correction (see [md1
non-chunked demotion](#mnemonic-repair-md1-non-chunked-demotion) below),
or an ambiguous `--max-indel` recovery. Bit 16 is never "an oracle
verified it" — that phrasing is false for the incomplete-set case, which
is merely *not yet* falsified.

**Pathless (dead-card) partial verdict (v0.88.0).** When the SUPPLIED `md1` is a
**dead card** — no canonical origin *and* an elided-and-unresolvable per-`@N`
origin (see [inspect](#mnemonic-inspect)) — that would otherwise verify `ok`,
`verify-bundle` returns `result: partial` and exits **4** instead of `ok`/exit 0.
All structural checks (which already exclude origin) still run; the verdict
precedence is **mismatch > partial > ok** — a dead card that ALSO fails any
structural check reports `mismatch` (exit 1), and a *corrupted* dead
card (content-id oracle failure) fails `md1_decode` → `mismatch` (exit 2), never
`partial`. The partial verdict downgrades only an otherwise-clean `ok`, honestly
signalling that the origin on this backup is unspecified and must be confirmed
out-of-band before restoring funds. The `--json` envelope gains an additive
`partial` field on the partial verdict (`schema_version` unchanged; a
non-partial verdict's JSON is byte-identical). The strict template route
(`--scheme`) and `restore` are unaffected — they stay fail-closed. GUI
consumers of the `--json` verdict must handle the new `partial` value (tracked
follow-up; the clap flag surface is unchanged, so the schema mirror is not
affected).

**mk1 set-level re-verify (Cycle E):** for an `--mk1` / `--bundle-json`
mk1 payload, the "Auto-fire" outcome above (exit 2, corrected chunk
printed to stdout) only occurs when the FULL `chunk_set_id` group is
supplied AND the correction reassembles cleanly. If the correction
would alias to a different card (a complete group whose reassembly
fails), auto-fire does **not** apply it — the original decode error
surfaces instead (the Legacy VerifyCheck row / `result: mismatch`
outcome), never a silent short-circuit onto a wrong card. If only a
partial group is supplied, auto-fire likewise does not blindly apply
the correction (it cannot be set-verified); the original error
surfaces the same way. See [mk1 set-level
re-verify](#mnemonic-repair-mk1-set-level-reverify) under `mnemonic
repair` below.

**ms1 ground-truth compare (Cycle F funds fix):** ms1 is a single-string
bearer secret with no cross-chunk hash and no internal redundancy beyond
the BCH checksum itself, so — unlike mk1/**chunked** md1 — a
substitution-correction can never be confirmed by reassembly (a
**non-chunked** md1 shares ms1's structural gap here; see [md1
non-chunked demotion](#mnemonic-repair-md1-non-chunked-demotion) below,
v0.86.0); every other surface demotes it to
an unverified Candidate (see [ms1 substitution-correction
demotion](#mnemonic-repair-ms1-substitution-demotion) under `mnemonic
repair` below). Here, uniquely, the user's own TYPED seed
(`--slot @N.phrase=…` / `--slot @N.ms1=…`) is already the ground truth,
so `verify-bundle` feeds the corrected candidate into the existing
`ms1_decode` / `ms1_entropy_match` check-row comparison against it
instead of emitting a stderr advisory: **match** ⇒ both checks PASS
("recovered via auto-repair, confirmed against expected seed") and the
run finishes `exit 16` (a correction was used: the plate is damaged, so
re-engrave it); **mismatch** ⇒ `ms1_entropy_match` FAILS
("auto-repair candidate did not match the expected seed — this card is
not a card for this seed"), the full check table is still emitted, and
the run exits `17` (`16 + 1`) — never a silent "recovered", never an abort. This
closes the wrong-bundle attack a derived-xpub oracle could not: a
corroded `--ms1` that happens to correct to a DIFFERENT wallet's seed is
caught by the comparison rather than accepted. No mk1/xpub derivation is
involved, and the compare is skipped identically to the mk1/md1 paths
when the corresponding slot is watch-only (no typed seed to compare
against).

The TTY gate exists so scripts that parse the `VerifyCheck` array (or
the JSON envelope's `checks` field) don't see a single corrupted chunk
silently short-circuit the entire check matrix. See the shared
[Auto-fire behavior (all three subcommands)](#auto-fire-behavior-all-three-subcommands-v0250)
section below for the cross-subcommand summary.

Under `--json` calling context (any of `convert --json`, `inspect
--json`, `verify-bundle --json`), the auto-fire emits a structured JSON
envelope per v0.22.1 D20 — see `mnemonic repair` below for the schema.

#### Environment variable `MNEMONIC_FORCE_TTY` (v0.24.0+)

The TTY-detection step above can be overridden by the environment
variable `MNEMONIC_FORCE_TTY`. This is a **first-class public-API
contract** with semver-stable semantics (promoted from test-only at
v0.24.0):

| Value | Effect |
|---|---|
| `1` | force the TTY-positive auto-fire path |
| `0` | force the TTY-negative legacy path |
| unset / any other | fall back to runtime `is_terminal()` detection |

Known consumers (the public-API contract guarantees these continue to
work through future toolkit refactors):

- **`mnemonic-gui` v0.9.0+** sets `MNEMONIC_FORCE_TTY=1` in the toolkit
  subprocess environment. The GUI pipes the toolkit's stdin/stdout
  (not a real TTY), so without the env override the GUI would never see
  auto-fire repair under `convert` / `inspect` / `verify-bundle`.
- The toolkit's own integration test suite sets it to `1` to force
  auto-fire under `cargo test` (cargo's test harness pipes stdout).

The env-var applies uniformly to all three TTY-conditional auto-fire
surfaces — `convert`, `inspect`, and `verify-bundle` — since v0.25.0
extended the v0.22.1 D18 gate to `convert` and `inspect`. It is not
part of the clap `--help` surface (env-vars are not part of
clap-derive) nor the `mnemonic gui-schema` JSON.

---

### Auto-fire behavior (all three subcommands) (v0.25.0)

The TTY-conditional auto-fire contract documented above for
`verify-bundle` applies identically to `convert` and `inspect` since
v0.25.0:

| Subcommand | Trigger | TTY-positive default | TTY-negative default |
|---|---|---|---|
| `convert` | `mk_codec` decode failure on `--from mk1=…` | Auto-fire (repair report printed as advice; exit 2) | Typed decode error (exit 2) |
| `convert` | `ms_codec` decode failure on `--from ms1=…` (Cycle F) | **NO short-circuit** — the original decode error surfaces (its own exit code) + a one-line stderr advisory pointing at `mnemonic repair --ms1` | Typed decode error (no advisory) |
| `inspect` | `mk_codec` decode failure on `--mk1`, or `md_codec` decode failure on a **chunked** `--md1` (multi-chunk, or chunked-of-1) | Auto-fire (repair report printed as advice; exit 2) | Typed decode error (exit 2) |
| `inspect` | `md_codec` decode failure on a **non-chunked** `--md1` (v0.86.0 — see [md1 non-chunked demotion](#mnemonic-repair-md1-non-chunked-demotion) below) | **NO short-circuit** — same advisory-and-fall-through shape as ms1 below, pointing at `mnemonic repair --md1` | Typed decode error (no advisory) |
| `inspect` | `ms_codec` decode failure on `--ms1` (Cycle F) | **NO short-circuit** — same advisory-and-fall-through as `convert` above | Typed decode error (no advisory) |
| `verify-bundle` | `mk_codec` decode failure, or `md_codec` decode failure on a **chunked** md1 (as above, plus the `--bundle-json` intake path) | Auto-fire (repair report; corrected chunk on stdout as advice; exit 2) | Legacy VerifyCheck row + exit 2 |
| `verify-bundle` | `md_codec` decode failure on a **non-chunked** md1 (v0.86.0, plus `--bundle-json`) | **NO short-circuit** — falls through to the Legacy VerifyCheck row + a one-line stderr advisory pointing at `mnemonic repair --md1` | Legacy VerifyCheck row + exit 2 |
| `verify-bundle` | `ms_codec` decode failure (as above, plus `--bundle-json`) (Cycle F) | `ms1_decode` / `ms1_entropy_match` check-row compare against the typed seed — PASS on match, `ms1_entropy_match` fail → exit 1 on mismatch, with 16 added when a correction was used (see [ms1 ground-truth compare](#auto-fire-on-decode-failure-v0221) above); NO stderr advisory on this path | Legacy VerifyCheck row + exit 2 |

The TTY gate exists so scripts that parse the typed error envelope
(or, for `verify-bundle`, the `VerifyCheck` array / JSON envelope's
`checks` field) don't see a single corrupted chunk silently
short-circuit the entire flow. Interactive users see the helpful
auto-fire UX; piped consumers see the v0.22.0-and-earlier behavior
unchanged. Set `MNEMONIC_FORCE_TTY=1` in CI / scripts to opt back into
auto-fire under pipes (same mechanism `mnemonic-gui` uses).

---

## `mnemonic convert`

Single-format conversion across the typed node graph: `phrase`,
`seedqr` (input-only, v0.31.6+), `entropy`, `xpub`, `xprv`, `wif`,
`fingerprint`, `path`, `ms1`, `mk1`, `bip38`, `minikey`,
`electrum-phrase`, `address`.

### Synopsis

```sh
mnemonic convert --from <NODE>=<value> --to <NODE> [--to <NODE>]... [OPTIONS]
```

### Flags

| Flag | Purpose |
|---|---|
| `--from <FROM>` | source node (`phrase=…`, `seedqr=…`, `entropy=…`, `xpub=…`, `xprv=…`, `wif=…`, `ms1=…`, `mk1=…`, `bip38=…`, `minikey=…`, `electrum-phrase=…`); `=-` reads from stdin. `seedqr=<digits>` (v0.31.6+) decodes a 48/60/72/84/96-digit SeedQR string to a BIP-39 phrase then projects to any phrase-reachable target |
| `--to <TO>` | target node; repeating for multi-output. `seedqr` is NOT a valid target (input-only); use `mnemonic seedqr encode` to emit a SeedQR digit-string. `fingerprint` is the master fingerprint, the one an origin `[fingerprint/path]` begins with: from a seed, or from an `xpub` or `xprv` that is the master key. An account key cannot give it and is refused (exit 2); the message names the number the key does have, which is its own fingerprint and no origin (from a `wif`, `fingerprint` is that one key's) |
| `--network <NETWORK>` | mainnet / testnet / signet / regtest; default mainnet. Every `--to` is computed for this network: a key, xprv, mk1 card or WIF of the other network is refused (exit 8), and a `--path` coin type (`0h`/`1h`) that disagrees with it is refused unless `--allow-coin-type-mismatch` is given. Nothing is inferred from an xpub |
| `--scheme <SCHEME>` | as for `bundle` |
| `--path <PATH>` | BIP-32 path from the master key, literal `m/...` only. For `--to xpub`/`--to xprv` it overrides the `--scheme`/`--account` path (and makes `--scheme` optional); required for `--to wif`, `--to address` from a seed, and composite `--to bip38`. Does not change `--to fingerprint` (always the master fingerprint). Refused (exit 2) with a non-zero `--account`, or when no requested target uses it. Write `h` for a hardened step (`m/84h/0h/0h`): a shell takes a `'` away when the path is not in quotes |
| `--path-exact` | take `--path` as it stands, also when it begins with 44, 45, 48, 49, 84, 86, 87, 352 or 270028 and the purpose, coin type, account (for 270028 the seat), (for 48) script type or (for 352) the step after the account has no hardening mark (`h` or `'`); under 45 only the purpose counts. Without this flag such a path is refused (exit 2), and the message prints the path with `h` |
| `--account <ACCOUNT>` | account index (default 0); read only by `--to xpub` / `--to xprv` from a `phrase=`, `seedqr=` or `entropy=` source without `--path`. Refused (exit 64) when non-zero together with `--path`, or when non-zero and no requested target reads it; must be below 2147483648 (2^31), else refused (usage error, exit 64) |
| `--language <LANGUAGE>` | BIP-39 wordlist |
| `--passphrase <PASSPHRASE>` | BIP-39 passphrase |
| `--passphrase-stdin` | read `--passphrase` from stdin (raw, NULL-byte preserving); BIP-38 V3 use case |
| `--passphrase-exact` | use the BIP-39 passphrase exactly as given, a space at an end included; without it such a passphrase is refused (exit 8), and one outside 1 to 100 printable ASCII characters is refused with or without it, when an output is derived from the passphrase (`--to xpub`, `xprv`, `fingerprint`, `wif`, `address`, `bip38` from a `phrase=`, `seedqr=` or `entropy=` source, or `--name-with-passphrase-fp`) |
| `--bip38-passphrase <BIP38_PASSPHRASE>` | distinct BIP-38 Scrypt passphrase channel (v0.8 BREAKING — separate from `--passphrase`). On a composite `(seedqr\|phrase\|entropy)→bip38` edge, `--bip38-passphrase` is **required**; an unset value is refused (it would otherwise encrypt the BIP-38 layer with the empty passphrase, since `--passphrase` feeds only BIP-39 PBKDF2). Pass `--bip38-passphrase ""` to deliberately use an empty BIP-38 passphrase. `-` reads it from stdin and `@env:VAR` from the environment (the `--passphrase` rule); any other value is refused (exit 8) unless `--allow-argv-secret` is given. |
| `--bip38-passphrase-stdin` | read `--bip38-passphrase` from stdin (raw, NULL-byte preserving); closes the BIP-38 V3 spec NULL-byte passphrase argv gap |
| `--electrum-version <ELECTRUM_VERSION>` | Electrum seed-version selector for `(Entropy, ElectrumPhrase)`. A conversion that does not read it says so in a warning |
| `--electrum-language <ELECTRUM_LANGUAGE>` | Electrum-specific wordlist (English + 4 non-English). A conversion that does not read it says so in a warning |
| `--fingerprint <FINGERPRINT>` | read by no conversion; giving it prints a warning. An mk1 card with a stated fingerprint is made by `mnemonic bundle` |
| `--xpub-prefix <XPUB_PREFIX>` | SLIP-0132 prefix selector for emitted xpubs (`xpub`/`ypub`/`Ypub`/`zpub`/`Zpub`; requires `--network`). **(v0.58.1)** Reading an `mk1` card (`--from mk1= --to xpub`) prints a non-blocking stderr note naming the SLIP-0132 variant the card's derivation path conventionally implies (e.g. `m/84'` → zpub) and pointing here — stdout stays the BIP-32-neutral xpub. The mk1 card stores only the neutral xpub (the variant is normalized away on intake and is not recoverable exactly); pass `--xpub-prefix <variant>` to emit the SLIP-0132 form. |
| `--script-type <SCRIPT_TYPE>` | `p2pkh` / `p2wpkh` / `p2sh-p2wpkh` / `p2tr` for `(Xpub, Address)` derivation (v0.26.0: `p2pkh` added). A `zpub`, `ypub` or the like whose prefix names another script is refused (exit 2). A conversion that does not read it says so in a warning |
| `--json` | JSON output |
| `--group-size <N>` | insert a separator every N characters in an emitted ms1 or mk1 card (default `0` = unbroken). Display only; `--json` and non-card outputs (xpub, WIF, …) stay unbroken |
| `--separator <SEPARATOR>` | the grouping separator: `space` (keyword, the default) or the literal `" "`. Whitespace only — `hyphen` and `comma` are refused |
| `--allow-coin-type-mismatch` | go on when an origin path's coin type (`0h` or `1h`) disagrees with its key or the network: the output is for the run's network, every path is kept as written, and a warning (`warning: network mismatch (coin type) accepted with --allow-coin-type-mismatch: ...`) is printed each time. Without it the run is refused (exit 8). It never passes a key, address or file of the other network |
| `--phrase-out-dir <DIR>` | write the `phrase` output to a new owner-only (`0600`) file in `DIR` instead of stdout; see [Saving the words to a file](#convert-phrase-out-dir). Needs `--to phrase` (exit 64 otherwise). `DIR` must already exist and is never created; missing or not a directory is exit 32, `-` is exit 64; a symlink to a directory is followed. Admits `--from phrase=…` with `--to phrase` (the words re-rendered canonically), which stays refused (exit 2) without the flag. Never replaces anything. Under `--json` the envelope's `schema_version` is `"2"` |
| `--name-with-passphrase-fp` | add the passphrase-applied master fingerprint to the `--phrase-out-dir` file name, after the raw one. Requires `--phrase-out-dir` (exit 64 without it) and a non-empty `--passphrase` (absent: exit 64; given but empty: exit 2). **It gives anyone holding the file an offline passphrase checker**: the file holds the words and the name holds the target |
| `--help` | print help |

### Saving the words to a file (`--phrase-out-dir`) {#convert-phrase-out-dir}

`convert` never draws randomness; `--phrase-out-dir` saves words you already
have (typed, from your own entropy, from an ms1 card, from `final-word`) to a
file that reads straight back. Inputs: `phrase`, `seedqr`, `entropy`, `ms1`.

- **Name.** `seed-<YYYY-MM-DD>-<fp>[-<fp-pass>][-<language>].txt`. The date
  is today in the machine's local time zone (if the Unix local-time call
  fails, the UTC date and `note: local time zone unavailable; file date is
  UTC`). `<fp>` is the BIP-32 master fingerprint of the words written with an
  empty passphrase (what `--to fingerprint` prints without `--passphrase`;
  `73c5da0a` for the all-zero test seed); no `--scheme` or `--network` is
  needed. `<fp-pass>` appears only with `--name-with-passphrase-fp`.
  `<language>` appears when the words are not English and is the language
  they are in (an ms1 `mnem` card's own language wins over `--language`),
  spelled as the toolkit's `--language` value (`japanese`,
  `simplifiedchinese`, …; `simplified-chinese` and `traditional-chinese` are
  accepted too). ms-cli spells the Chinese lists
  `chinese-simplified` / `chinese-traditional`.
- **Contents.** The words, single ASCII spaces, then one newline. No label.
- **Never replaces anything.** The same words already at the name print
  `already saved: <path>` and exit 0 with the file untouched. Anything else
  at the name (other contents, a symlink, a FIFO, a directory) is refused
  (exit 8, `PhraseFileExists`) and nothing is written.
- **stdout and stderr.** The phrase is not printed; other `--to` targets
  print as usual, after the file is written (a failed write prints nothing on
  stdout). `--to phrase` given twice writes one file. `--group-size` groups a
  printed ms1 card, never the file. stderr says `saved phrase to <path>
  (fingerprint <fp>, without passphrase)`, or with the flag `(fingerprint <fp>
  without passphrase, <fp-pass> with it)`.
- **`--json`.** `schema_version` is `"2"` under `--phrase-out-dir` and the
  phrase entry is `{"node":"phrase","path":"<path>","already_saved":<bool>}`
  (no `value`), once however many times `--to phrase` is given. Without the
  flag the envelope is unchanged (`"1"`).
- **Passphrase.** Without `--name-with-passphrase-fp` the passphrase plays no
  part in the file or its name (and the usual `--passphrase ignored on this
  edge` warning prints where it did before). The passphrase is never written.
- **Warnings.** A file whose mode the filesystem does not restrict (vfat,
  exFAT, SMB and FUSE mounts set modes from mount options) or any run on
  Windows prints `warning: file permissions not restricted …; protect <path>`.
  A group- or world-writable `DIR` warns. Another day's `seed-*-<fp>*.txt` or a
  leftover `seed-tmp-*.txt` in `DIR` is noted.
- **Leftover temporary file.** A kill during the write can leave
  `seed-tmp-<pid>-<k>.txt` (0600, holding the words) in `DIR`; delete it.
- **What a file is.** A 0600 file is still a plaintext seed: backups, sync,
  root and any process running as you can read it, and the fingerprint in its
  name links it to your wallet for anyone who sees the name. For a durable
  backup encode it with `ms encode` and engrave the card.

```sh
mnemonic convert --from entropy=- --to phrase --phrase-out-dir ~/seeds < my-entropy.hex
mnemonic convert --from phrase=- --to phrase --phrase-out-dir ~/seeds
mnemonic convert --from ms1=- --to phrase --to ms1 --group-size 5 --phrase-out-dir ~/seeds
PP='…' mnemonic convert --from phrase=- --to phrase --phrase-out-dir ~/seeds \
  --passphrase @env:PP --name-with-passphrase-fp

# reading it back (one stdin, so a passphrase comes through @env:)
mnemonic bundle --network mainnet --scheme bip84 --slot @0.phrase=- < ~/seeds/seed-2026-11-28-xxxxxxxx.txt
PP='…' mnemonic bundle --network mainnet --scheme bip84 --passphrase @env:PP \
  --slot @0.phrase=- < ~/seeds/seed-2026-11-28-xxxxxxxx-yyyyyyyy.txt
mnemonic bundle --network mainnet --scheme bip84 --language japanese \
  --slot @0.phrase=- < ~/seeds/seed-2026-11-28-xxxxxxxx-japanese.txt
ms encode --in ~/seeds/seed-2026-11-28-xxxxxxxx.txt
```

### A private key below an account {#mnemonic-convert-child-key}

`--to wif`, `--to bip38` and `--to xprv` with a `--path` whose last step is not
hardened print a `note:` on stderr. That key and the extended public key above
it, which is on the mk1 and md1 cards, together give the private key of the
whole account, so guard it as you guard the seed. See [Why hardening matters for
recovery](#why-hardening-matters-for-recovery).

### Exit codes {#mnemonic-convert-exit-codes}

- **Settings before input.** A target the given settings cannot produce
  (a derivation target with neither `--scheme` nor `--path`, `--to wif`
  or `--to address` from a seed without `--path`, `--to address` with no
  script type, `--to path`, a composite `--to bip38` without
  `--bip38-passphrase`) is judged from the command line alone, before
  stdin or any `--from` value is read. It exits the same code whatever
  the input holds, valid or not.
- **A wrong BIP-38 passphrase is `1`.** Decrypting a `bip38=` key with
  the wrong `--passphrase` fails BIP-38's address-hash check on a key
  whose base58check checksum already passed, so the passphrase is proven
  wrong rather than the key damaged: `error: BIP-38 decryption failed:
  passphrase does not match the encrypted key …`, exit `1`. A key whose
  checksum fails is input that does not decode: exit `2`.

### Worked example

See [Minimal recovery walkthrough](#minimal-recovery-walkthrough)
and [Migrating from BIP-39 to the m-format](#migrating-from-bip-39-to-the-m-format).

### Non-English ms1 output: `mnem` kind

When `--from phrase=…` is used with a non-English `--language` and `--to ms1`,
`convert` emits a **`mnem`-kind ms1** (ms-codec 0.3.0+) preserving the
wordlist language on the wire — consistent with `bundle`'s behavior.
English sources and `--from entropy=…` continue to emit the classic
`entr`-kind ms1 (byte-identical with prior versions).

---

## `mnemonic export-wallet`

Emit watch-only wallet artifacts for Bitcoin Core, BIP-388, Coldcard,
Blockstream Jade, Sparrow, or Specter.

See [Consensus-masked relative timelocks](#consensus-masked-relative-timelocks)
for the non-blocking `older()` advisory this command emits on intake.

### Synopsis

```sh
mnemonic export-wallet [OPTIONS]
```

### Flags

| Flag | Purpose |
|---|---|
| `--scheme <SCHEME>` | as for `bundle` |
| `--descriptor <DESCRIPTOR>` | accepts a concrete descriptor (with or without key origins); a `--slot` or an `--account` other than 0 beside it is refused (exit 2); **(v0.49.0) also a BIP-388 wallet-policy JSON** `{name, description_template, keys_info}` (the template may stand under `desc_template` instead, as in Coldcard Edge's own policy file; auto-detected by a leading `{`), expanded to the concrete descriptor — the inverse of `--format bip388`; a keyless `@N` template is rejected with a pointer to `--scheme … --slot …` or `--from-import-json` |
| `--threshold <THRESHOLD>` | multisig threshold K; required for a multisig `--scheme` with more than one key (exit 2 without it, in every format). Refused with a single-key scheme (exit 64) |
| `--multisig-path-family <FAMILY>` | bip48 or bip87. Refused with a single-key scheme (exit 64) |
| `--network <NETWORK>` | default mainnet. Every `--slot` xpub (and `@N.master_xpub=`), every `--descriptor` key and the `--from-import-json` envelope must be of this network, on every `--format`; a contradiction is refused (exit 8, nothing written). An origin coin type that disagrees is refused unless `--allow-coin-type-mismatch` is given |
| `--account <ACCOUNT>` | account index (default 0); must be below 2147483648 (2^31), else refused (usage error, exit 64) |
| `--slot <SLOT>` | repeating `@N.<subkey>=<value>`; subkeys: `phrase`, `seedqr`, `entropy`, `xpub`, `master_xpub`, `fingerprint`, `path`, `wif`, `xprv` (secret-bearing subkeys, including `seedqr`, are refused by `export-wallet`'s watch-only validator per SPEC §3). An `@N.xpub=` slot with no `@N.path=` takes the template's default origin only when the xpub's own header agrees (depth equal to the path length, child number equal to its last component); otherwise it is refused (exit 2) and asks for `--slot @N.path=` (since bug hunt 2026-11-25: the exported origin used to be the default even for, say, a BIP-48 `m/48'/0'/0'/2'` xpub under the BIP-87 default). A SLIP-0132 prefix that names another script is refused too (exit 2), and a stated path that the key contradicts gets a `warning:` line (see [What a key says of itself](#what-a-key-says)). Every format writes each slot's own origin path (`m` for a master key), never the template default in its place; before 2026-11-25 the Sparrow, Electrum and Coldcard files wrote the template default for single-sig, and for a multisig slot with an empty path. |
| `--format <FORMAT>` | `bitcoin-core` (default) / `bitcoin-core-addresses` / `bip388` / `coldcard` / `coldcard-multisig` / `jade` / `sparrow` / `specter` / `electrum` / `green` / `bsms` (v0.27.0) / `descriptor` (v0.42.0) — bare canonical descriptor string + BIP-380 checksum (`<descriptor>#<checksum>`), no wallet-file wrapper / `coldcard-edge` — taproot multisig for Coldcard's **experimental Edge firmware**, see "Coldcard Edge (taproot multisig)" below. **`coldcard`** / **`coldcard-multisig`** refuse `tr-multi-a` / `tr-sortedmulti-a` (mainline Coldcard firmware cannot import taproot multisig) and point to `coldcard-edge`. **`bitcoin-core-addresses`** emits an `addr()` WATCH LIST instead of a descriptor — see "Watching a wallet Core will not describe" below. **`electrum`** refuses every taproot template (`bip86`, `tr-multi-a`, `tr-sortedmulti-a`; exit 2): Electrum reads a plain-xpub `standard` wallet as p2pkh and has no taproot multisig wallet type, so use `bitcoin-core` or `descriptor` for taproot multisig (`sparrow` takes `bip86` only). **`bip388`** refuses (exit 2) a policy BIP-388 calls invalid: a NUMS taproot internal key (`--taproot-internal-key nums`, or a `--descriptor` `tr(<NUMS hex>,…)`), which is a literal key and not an `@N` placeholder, and a wallet that uses one public key more than once (BIP-388 requires pairwise distinct `keys_info` keys, whatever their origins), and a `--descriptor` key with a derivation step before `/<0;1>/*` (e.g. `xpub/5/<0;1>/*`; a BIP-388 key entry is an xpub with no path after it); use `descriptor` or `bitcoin-core` for these wallets |
| `--out <FILE>` | output path (`-` = stdout, default; renamed from `--output`, which is now refused, exit 64). The path must be NEW: a path that already exists (a file, the file that supplied `--from-import-json -` on stdin, a link, `/dev/null`) is refused with exit 32 (regular file or link: `the --out file already exists; refusing to overwrite it ...`, directory or device: name a new file) and left untouched. The file is created owner-only (mode `0600` on Unix) and appears whole or not at all |
| `--range <RANGE>` | Bitcoin Core `range` field; comma-separated. Default: with `--from-import-json` of a Bitcoin Core file, the range that file states; otherwise `0,999` |
| `--timestamp <TIMESTAMP>` | Bitcoin Core `timestamp` field; `0` (default; rescan from genesis to discover an existing key's funds), `now`, or unix seconds |
| `--bitcoin-core-version <BITCOIN_CORE_VERSION>` | 24 or 25 (default 25) |
| `--count <N>` | addresses PER CHAIN for `--format bitcoin-core-addresses` — **default 20**, the BIP-44 gap limit: N receive + N change, indices `0..N-1`. `--count 0` is refused. Distinct from `--range`, which is Core's rescan window for a *ranged* descriptor; this one bounds how many addresses exist in the artifact at all. Ignored by every other format per the per-format ignored-input contract |
| `--wallet-name <WALLET_NAME>` | wallet name/label for formats that publish one (Coldcard generic JSON, Sparrow, Specter, Electrum); default `<template-human-name>-<account>` |
| `--taproot-internal-key <TAPROOT_INTERNAL_KEY>` | `nums` or `@N` for `tr-multi-a` / `tr-sortedmulti-a`. `nums`: every spend needs the threshold. `@N`: cosigner N alone can then spend everything, and only the other cosigners count towards the threshold; every such run says on stderr `warning: Key @N alone can spend, whatever the threshold. Choose nums to always need the threshold.` (exit code unchanged) |
| `--bsms-form <FORM>` | (v0.27.0) BSMS Round-2 emit shape — `4-line` (default; BIP-129-canonical) or `2-line` (lenient excerpt symmetric with the v0.26.0 import-side parser); ignored by every non-BSMS format per the per-format ignored-input contract |
| `--from-import-json <FILE\|->` | (v0.27.0) emit a per-format wallet config from an `import-wallet --json` envelope rather than from `--scheme` / `--descriptor`; the envelope's `bundle.descriptor` becomes the canonical descriptor, cosigner xpubs decode from `bundle.mk1` per SPEC §3.6.1, network derives from `bundle.network`; mutually exclusive with `--scheme` and `--descriptor`; `--account` is rejected (envelope's `bundle.account` is authoritative). **(v0.37.0)** for template-requiring file-import formats (`sparrow`/`coldcard`/`jade`/`electrum`) the `--scheme` is **auto-derived from the envelope descriptor** (so these now round-trip via `--from-import-json`); you still cannot pass `--scheme` explicitly here (it remains mutually exclusive). These formats write every address at `<0;1>/*`, so an envelope whose descriptor uses another use-site path (`<2;3>/*`, a bare `/*`, or a different path for one key) is refused (exit 2); use `--format descriptor`. **An inconsistent envelope is refused.** If the envelope's md1, mk1 cards or descriptor disagree, both `--from-import-json` and `bundle --import-json` exit 2 and ask you to re-create the envelope with `import-wallet` from the same blob. |
| `--from-import-json-index <N>` | (v0.27.0) pick a specific entry from a multi-entry envelope array; required when the envelope has > 1 entry |
| `--allow <RULE>` | reviewed opt-out of ONE funds-safety sanity rule per occurrence (repeatable): `malleable`, `mixed-timelock`, `repeated-keys`, `resource-limit`, `sigless-branch` — the same vocabulary as `build-descriptor`. On THIS surface only `sigless-branch` is ENFORCED; the other four never run and say so. Never silent — see "Reviewed sanity opt-out" below |
| `--allow-coin-type-mismatch` | go on when an origin path's coin type (`0h` or `1h`) disagrees with its key or the network: the output is for the run's network, every path is kept as written, and a warning (`warning: network mismatch (coin type) accepted with --allow-coin-type-mismatch: ...`) is printed each time. Without it the run is refused (exit 8). It never passes a key, address or file of the other network |
| `--path-exact` | take a key path (in a slot, a descriptor or an envelope) as it stands, also when it begins with 44, 45, 48, 49, 84, 86, 87, 352 or 270028 and the purpose, coin type, account (for 270028 the seat), (for 48) script type or (for 352) the step after the account has no hardening mark (`h` or `'`); under 45 only the purpose counts. Without this flag such a path is refused (exit 2) and nothing is written: a shell takes a `'` away when the path is not in quotes |
| `--help` | print help |

`export-wallet` reads only public keys. Remove `--language` and its value
from older commands. Supplying it now gives a usage error (exit 64).

### Reviewed sanity opt-out (`--allow`)

`export-wallet` runs ONE admission check on every descriptor it emits, on every
intake arm (`--descriptor`, `--scheme`/`--slot`, `--from-import-json`) and
every wrapper (`wsh`, `sh`, `bare`, `tr`): **does some spend path require no
signature at all?** If one does, the export refuses (exit 2) and names the flag:

```text
error: export-wallet: this wallet has a spend path that requires no signature
(anyone-can-spend); rerun with --allow sigless-branch after review. …
```

- **Only `sigless-branch` is enforced here.** The other four rules parse (one
  shared vocabulary with `build-descriptor`) but never run on this surface.
  Requesting one emits `note: --allow <rule> has no effect on export-wallet —
  only sigless-branch is enforced here; the descriptor was NOT checked against
  <rule>`. It deliberately does NOT say the descriptor "passes" that rule: the
  descriptor was not checked, so nothing passed. If you want all five enforced,
  author the policy with `build-descriptor`, which does.
- **Never silent.** A waived rule that actually fires prints an unmissable
  stderr `WARNING` naming it. A waiver that was requested and did not fire
  prints a note. The emitted wallet file records **no** allowance — the trace
  lives on stderr and in your records, because a comment field would be
  format-specific and silently dropped by most targets.
- **Detection is per wrapper.** For `wsh`/`sh`/`bare` the top-level miniscript
  is checked; for `tr` **every tapleaf** is, because one keyless leaf makes the
  whole output anyone-can-spend regardless of the key path.
- **`--scheme`/`--slot` is gated too, and cannot trip the rule.** A
  builder-produced descriptor never carries a sigless branch, so the check runs
  and does not fire — a consequence of the uniform gate, not an exemption from
  it.

#### What the flag does NOT do

**`--allow sigless-branch` permits EMISSION of a wallet file. It does not make
any wallet application accept that file.** Measured against real software:

| target | verdict on a keyless spend path |
|---|---|
| Bitcoin Core (every version through v31.1) | refuses at `importdescriptors` — *"is not sane: witnesses without signature exist"*, and the rule is **not waivable** |
| Nunchuk | refuses via libnunchuk's `IsSane()` / `NeedsSignature()` |
| Sparrow | no miniscript engine at all (its `Miniscript` class is a regex shim) |

Use the flag for inspection, archival and parity — not to unblock an import.
The change that would unblock one is a wallet-design change: give the keyless
tier a key.

#### `restore` is not gated

`restore --md1 --format bitcoin-core` on a wallet with a keyless spend path
emits at exit 0 with no flag, unchanged. `restore` has no `--allow` flag.

### Coldcard Edge (taproot multisig) (`--format coldcard-edge`)

Coldcard's experimental **Edge** firmware (Coinkite: "DO NOT use for large
Bitcoin amounts") imports taproot multisig as a descriptor file
(Settings > Miniscript > Import from file). `--format coldcard-edge` writes
that file and runs the checks Edge would otherwise fail, or silently
change, at import (facts from Coldcard/firmware `new_edge` @ `825ab7d`):

- **Shape.** Only `--scheme tr-multi-a` / `tr-sortedmulti-a` with
  `--taproot-internal-key @N`, or a `--descriptor` `tr(<key>,multi_a(…))` /
  `tr(<key>,sortedmulti_a(…))` with exactly one leaf. A wsh multisig points
  to `coldcard-multisig`, `bip44`/`bip49`/`bip84` to `coldcard`, anything else
  to `descriptor`. `--from-import-json` and `restore --format coldcard-edge`
  are refused (exit 64).
- **Internal key.** A ranged xpub with its origin. `--taproot-internal-key
  nums` and any bare key are refused: current Edge refuses a static internal
  key, and Edge's own NUMS form (an xpub with a random chain code) is a
  different wallet. So is the same multisig with `--taproot-internal-key @N`:
  other addresses, cards of its own, and cosigner `N` can spend alone.
- **Keys.** Every key has an origin with a non-zero fingerprint (an omitted
  `.fingerprint=` is `00000000`); the origin path length equals the xpub
  depth, the last step equals its child number, a depth-1 origin
  fingerprint equals the parent fingerprint and a depth-0 one the xpub's
  own; no public key appears twice (internal key included); at most 32 keys
  including the internal key; every key ends in exactly `/<0;1>/*` (Edge
  would rewrite `/0/*`); every key is on the `--network` chain (Edge refuses a
  key from another chain, so a mixed xpub/tpub file is refused too).
- **Output.** The one-line descriptor, byte-identical to `--format
  descriptor`. With `--wallet-name` (1-30 printable ASCII) it is
  `{"name":"…","desc":"…"}` JSON instead; a name lifted from a BIP-388
  `--descriptor` does not select JSON. An `--out` file that does not end in
  `.txt` / `.json` (any case) gets a warning, since Edge's picker lists only
  those; for the plain form, so does a name whose part up to its first dot is
  not 1-30 printable ASCII (Edge names the wallet after the file).
- **Warning.** Four lines on stderr once the file is written (exit 0): the Edge caveat;
  the import path, that the Coldcard's own key must be a cosigner and that a
  testnet export needs Testnet mode; that the internal key can spend alone
  by key path, which Coldcard prefers; and to check the first receive
  address against `--format bitcoin-core-addresses --count 1`.

Edge 6.4.0X and later also import a BIP-388 policy (`--format bip388`); that route skips the
checks above and prints the warnings below instead (and refuses a repeated public key, as BIP-388 requires).

### Origin warnings (every format but coldcard-edge)

Every other `--format` writes the wallet as given and exits 0, then prints one `warning:` line on stderr for
each key whose master fingerprint is `00000000` (an omitted `--slot @N.fingerprint=`), each key whose origin path
has a different number of steps from its xpub's depth, and each pair of keys that share a public key and
derive at least one path in common (one key under two origins, or a cosigner repeated as the taproot internal key). A signer that
checks key origins may refuse such a wallet or fail to sign; supply the real fingerprint and path. The keys are
named by their `[fingerprint/path]`, plus `(@N)` with `--scheme`. `--format coldcard-edge` refuses each of
these instead, and `--format bip388` refuses a repeated public key.

### Watching a wallet Core will not describe (`--format bitcoin-core-addresses`)

The table above is the whole problem: a wallet with a keyless spend path cannot
be handed to Bitcoin Core **as a descriptor**, on any version through v31.1, and
Core has no flag to waive that. `--allow sigless-branch` only moves the refusal
from our side to Core's.

`--format bitcoin-core-addresses` takes the other route. It derives the wallet's
addresses locally and emits them as N non-ranged `addr(<address>)#<checksum>`
entries in an `importdescriptors` array. An `addr()` carries no spend policy, so
Core's sanity rule has nothing to object to and the entries import.

**You can watch such a wallet in Core; you cannot describe it to Core.** The
distinction is the entire feature, and it has consequences the artifact states
for itself:

- **The list is FIXED.** Core cannot derive past it — the file holds addresses,
  not the wallet. Re-export with a larger `--count` before the last exported
  index is used. Every receive entry carries this caveat, the address count and
  the last index in its Core `label`, so a consumer holding only the file can
  read its own limits.
- **Both chains are emitted** — N receive (`internal: false`) and N change
  (`internal: true`). A change-blind watch wallet silently under-reports the
  balance. Change entries carry no label because Core refuses `label` together
  with `internal: true` (*"Internal addresses should not have a label"*).
- **The Phase-1 gate still applies.** A keyless spend path still needs
  `--allow sigless-branch` here, on `tr` and `wsh` alike — the gate is about the
  wallet's spend policy, not about which file shape is being written. The
  refusal's wording is format-specific: it says Core does accept `addr()`
  entries and will never accept this wallet's descriptor.
- **Core solves nothing from this file.** It is watch-only in the strongest
  sense: no signing, no change generation, no address top-up.

```sh
mnemonic export-wallet --descriptor "$(cat wallet.desc)" \
  --format bitcoin-core-addresses --count 50 --allow sigless-branch \
  > watch.json
bitcoin-cli -rpcwallet=watch importdescriptors "$(cat watch.json)"
```

Verified end-to-end against pinned Bitcoin Core v27.0 (and re-checked on
v31.1): every entry returns `success: true`, every checksum matches Core's own
`getdescriptorinfo`, and the same wallet's descriptor route still returns
`success: false` with *"witnesses without signature exist"*.

### Notes

- **`--wallet-name` for multisig setup files.** The setup file of a Coldcard or Jade is plain text, so the wallet name in it begins with a letter (`A` to `Z`, `a` to `z`) or a digit (`0` to `9`), and holds only letters, digits, spaces, hyphens, underscores and periods. Another name stops the export (exit 2, nothing written). The rule holds for a name that you type and for one that comes from an imported file: give another with `--wallet-name`. Only the first 20 characters appear on the `Name:` line. The JSON formats take any name.
- **A descriptor or a file from somebody else.** With `--descriptor` (one that holds its own keys) or `--from-import-json`, stderr says what to compare before the wallet receives coins: see [What nobody signed](#mnemonic-import-wallet-unsigned-note).
- **Overlapping keys.** A parent key with a fixed suffix and its child can represent the same signer. Check duplicate-key warnings before relying on a multisig threshold.
- **Coldcard single-sig account.** The JSON account number comes from the third step of the key origin. Use a three-step hardened path whose first step matches the selected scheme. Other paths are refused (exit 8).
- **`@N.master_xpub=`.** `--format coldcard` with a single-key scheme (`bip44` / `bip49` / `bip84`) writes it as the file's top-level `xpub`. Without the slot that field is left out, which a Coldcard accepts. In every format it gives the key's master fingerprint when `@N.fingerprint=` is left out; it is refused (exit 2) when it is no master key or when its fingerprint is not the one that `@N.fingerprint=` states. `bundle` and `verify-bundle` take it so too, also with `--descriptor`, whose own fingerprint must then agree with it.
- **A path that nobody gave.** With a multisig `--scheme`, a key without `@N.path=` is written at the path of `--multisig-path-family`. Without that flag it is BIP-87, and stderr says so: `warning: --multisig-path-family was not given, so m/87'/0'/0' (BIP-87) is written as the path of @0.` A signer whose key was made at another path does not find it.
- **Two keys with one origin.** An origin is one key, so two different keys that state the same `[fingerprint/path]` get a `warning:`: at least one of the two signers will not find its key.
- **What a Bitcoin Core file says beside the descriptor.** `--from-import-json` of a Bitcoin Core file keeps `active`, `internal` and `range` on the way back to `--format bitcoin-core`. No other format can hold them: a `note:` says so when the wallet is not active in that file, or when it watches addresses above 999.
- **`--threshold` is required for a multisig `--scheme` with more than one key, in every format.** Without it `export-wallet` stops at exit 2 and writes nothing, as `bundle` does: `--threshold required for multisig template '<scheme>'`. K is part of the wallet, and a K that nobody typed would make another wallet with other addresses.
- **`--format bitcoin-core` of a descriptor without `*`** is one address: the entry has `"active": false` and no `range`, as Core asks.
- **`--format sparrow` refuses a taproot script path** (`tr-multi-a`, `tr-sortedmulti-a`, or a `--descriptor` `tr(...)` with a script tree; exit 2): Sparrow imports P2TR only as single-signature. Use `--format bitcoin-core` or `--format descriptor`.
- **`--format sparrow` refuses an unsorted multisig** (`wsh-multi`, `sh-wsh-multi`, or a `--descriptor` / `--from-import-json` `wsh(multi(...))` / `sh(wsh(multi(...)))`; exit 2): Sparrow builds every multisig address from BIP-67 sorted keys, whatever the key order in the file, so it would watch other addresses. Use `--format descriptor` or `--format bitcoin-core`. Sparrow cannot watch an unsorted multisig in any form: it sorts the keys of an imported descriptor or BIP-388 policy too. `--format electrum`, `coldcard`, `coldcard-multisig` and `jade` refuse it the same way.
- **`--wallet-name` is REQUIRED for `--format specter`.** Specter Desktop's UX requires an explicit wallet label; emitting a Specter wallet without one produces a wallet that displays as an empty string in the Specter UI (a UX regression vs. the user's likely intent). Other formats fall back to `<template-human-name>-<account>` when `--wallet-name` is omitted; Specter refuses via the SPEC §4 missing-info channel. `restore` has no `--wallet-name`, so `restore --format specter` is refused and names the way: `restore --format descriptor`, then this command with `--descriptor`.
- **`--format specter` writes the receive chain only.** Specter Desktop reads a wallet file only when every key is at `/0/*`, and adds the change chain `/1/*` itself. So a wallet at `/<0;1>/*` is written at `/0/*` (with its own checksum), and a wallet at any other path is refused (exit 2). `devices` holds one object per key, `{"type": "other", "label": "<wallet name> key N"}`; choose the real devices in Specter. `import-wallet` reads this file back with the change chain, and says so in a `note:`.

### Worked example

See [Exporting to Bitcoin Core / BIP-388 / Sparrow / Specter](#exporting-to-bitcoin-core-bip-388-sparrow-specter).

---

## `mnemonic restore` {#mnemonic-restore}

Take **secret seed material + an optional BIP-39 passphrase** and emit
a **watch-only "restore document"**: a verification block leading with
the master fingerprint (the passphrase-correctness oracle) and the first
receive address(es), followed by the concrete single-sig descriptor(s)
for BIP-44/49/84/86. Restore is **read-only / watch-only-out** — it
emits xpub / fingerprint / addresses / descriptor only and NEVER any
private material (`xprv` / WIF). It does NOT sign: the toolkit stops at
key material and read-only derivation (see
[Watch-only operation](../30-workflows/34-watch-only.md)).

See [Consensus-masked relative timelocks](#consensus-masked-relative-timelocks)
for the non-blocking `older()` advisory `restore --md1` emits on intake.

**Two modes.** *Single-sig* (the default, `--from <seed>`) emits the
BIP-44/49/84/86 descriptors. *Multisig-cosigner* (v0.44.0, `--md1 <card>`)
reconstructs the concrete watch-only **multisig** descriptor from the shared
wallet-policy `md1` card **alone** — the card already carries every cosigner's
public key, so `--from`/`--cosigner` are *optional cross-check* inputs, not
build inputs. Multisig mode covers `wsh`, `sh(wsh)`, **NUMS taproot**
multisig (`tr-multi-a` / `tr-sortedmulti-a`), (v0.55.1) **general
NUMS-taproot policies** with a single script leaf or a tap tree of any
depth (depth ≥ 2 since the 2026-08-20 miniscript pin), and (v0.55.3)
**non-NUMS key-path taproot** — a real cosigner key at the trunk — for
general policies and distinct-trunk multisig. A **keyless multisig / general TEMPLATE `md1`** (no concrete
keys) is *not* a refusal — it is **completed** by re-supplying the keys
(see [Multisig template completion](#multisig-template-completion)). Still
refused (exit 2): the `@-in-both` shape (the trunk key is *also* a leaf
key) and a `sortedmulti_a` leaf inside a multi-leaf tree.

### Synopsis

```sh
# single-sig
mnemonic restore --from <node>=<value> [--scheme <SCHEME>] [OPTIONS]
# multisig-cosigner (reconstruct from the shared md1; cross-check is optional)
mnemonic restore --md1 <card> [--md1 <card> …] \
    [--from <node>=<value>] [--cosigner @N=<mk1|xpub> …] [OPTIONS]
```

`<node>` is one of `ms1` / `phrase` / `entropy` / `seedqr` (seed-bearing
only — a non-seed node such as `xpub=` / `xprv=` / `wif=` is refused with
exit 2). The value supports `@env:VAR` and `-` (stdin), the two secret
channels that keep the seed off the argv.

### Flags

| Flag | Purpose |
|---|---|
| `--from <FROM>` | seed source `ms1=<v>` / `phrase=<v>` / `entropy=<hex>` / `seedqr=<digits>`; value supports `@env:VAR` and `-` (stdin). Non-seed nodes (`xpub` / `xprv` / `wif` / …) are refused as an invalid input, exit 2 (`--from xpub is not a seed source for restore`; restore needs a master secret). `verify-bundle --from` on a keyless multisig template refuses them the same way. REQUIRED for single-sig restore **and for multisig-template completion** (the OWN seed); OPTIONAL in keyed-multisig (`--md1`) mode, where it cross-checks the own cosigner position (inferred by matching the derived key against the md1's slots) and that slot's engraved master fingerprint (a different engraved fingerprint refuses, exit 1, unless `--allow-mismatch`; `00000000` states none and is not compared). See [Multisig template completion](#multisig-template-completion) |
| `--md1 <MD1>` | (v0.44.0; multisig mode) the shared wallet-policy `md1` card chunk(s) — reconstructs the concrete watch-only multisig descriptor from the card alone. **(#28 phase 2) also accepts a keyless multisig / general TEMPLATE `md1`** (`bundle --md1-form=template`), completed via `--from` + `--account` + `--cosigner` (see [Multisig template completion](#multisig-template-completion)). Repeat for chunked cards, or give `-` once: then the card is read from stdin, its strings on one or more lines (`--from <node>=-` and `--passphrase-stdin` cannot read stdin in the same run, exit 64). A single `--md1` can be the non-chunked form that `md encode` prints for a short template (for example `md1pqqgqpsqw3qj3kpgceney`); it restores exactly as the chunked card. `wsh` / `sh(wsh)`, taproot NUMS multisig (`tr-multi-a` / `tr-sortedmulti-a`), (v0.55.1) general NUMS-taproot policies in a tap tree of any depth, and (v0.55.3) non-NUMS key-path taproot (a real cosigner trunk key) for general policies + distinct-trunk multisig; the `@-in-both` shape (trunk key also a leaf key) or a `sortedmulti_a` leaf inside a multi-leaf tree is refused (exit 2). Watch-only (non-secret) |
| `--cosigner <@N=KEY>` | (v0.44.0; multisig mode; needs `--md1`, else refused with exit 64) cross-check assertion `@N=<mk1-chunk\|xpub>` — cosigner at position `N` is this public key. Repeat the same `@N=` for each chunk of a multi-chunk `mk1`. A mismatch against the md1's slot is a hard error (exit 1) unless `--allow-mismatch`. **(#28 phase 2) for multisig-template completion** the bare form (`--cosigner <mk1>`, no `@N=`) supplies an UNASSIGNED cosigner the search places; the `@N=` form assigns it explicitly. Watch-only (non-secret) |
| `--accept-tie-mismatch` | (multisig-template completion) go on, with a warning, when key cards name a wallet and none of them names the one that these keys make. For a wallet made after its key cards were cut; compare the first two addresses before you trust it. See [What the key cards say](#restore-wallet-tie). Refused without `--md1` (exit 64) |
| `--passphrase <PASSPHRASE>` | BIP-39 mnemonic-extension passphrase; `-` reads stdin, `@env:VAR` the environment. Empty (default) = no passphrase. Refused without `--from` (exit 64): there is no seed for it to change |
| `--passphrase-stdin` | read the BIP-39 passphrase from stdin (conflicts with `--passphrase`; mutually exclusive with `--from <node>=-`). Refused without `--from` (exit 64) |
| `--passphrase-exact` | use the passphrase exactly as given; without it spaces, tabs and a byte-order mark at its ends are removed, with a note (see [How `--passphrase` is read](#how---passphrase-is-read-every-subcommand)) |
| `--language <LANGUAGE>` | BIP-39 wordlist for `phrase=` / `seedqr=` (default `english`); one of `english` / `simplifiedchinese` (or `simplified-chinese`) / `traditionalchinese` (or `traditional-chinese`) / `czech` / `french` / `italian` / `japanese` / `korean` / `portuguese` / `spanish`. A `mnem`-kind ms1 carries its own wire language; a conflicting `--language` is refused |
| `--network <NETWORK>` | `mainnet` (default) / `testnet` / `signet` / `regtest` |
| `--account <ACCOUNT>` | BIP-32 account index(es) (default 0). Single-sig restore + single-sig template completion: one account. A single-key card with an asserted `--scheme` also refuses distinct account values (exit 2). A template that carries a path is restored at it, and an account that names another path is refused. **(#28 phase 2) MULTISIG template completion**: the comma-separated LIST of accounts the OWN seed is used at — one own key per account (e.g. `--account 0,1,2,3` for a 4-own-slot policy); the search places each own-derived key. See [Multisig template completion](#multisig-template-completion); must be below 2147483648 (2^31), else refused (usage error, exit 64) |
| `--origin <ORIGIN>` | explicit BIP-32 origin path (e.g. `m/84'/0'/7'`), as `m/...` or `@N=m/...`. **Without `--md1`:** the one path single-sig restore derives at (without `--scheme` its purpose `44'`/`49'`/`84'`/`86'` names the type; another purpose needs `--scheme`); a typed `--account` beside it must name the same account, else it is refused. **Keyless single-sig template `md1`** (see [Template-only md1](#template-only-md1)): the key's origin, overriding the canonical `m/<purpose>'/<coin>'/<account>'` of a card with no path; a card that carries a path refuses another. **Keyless multisig template `md1`:** your key's origin, `m/...` only (the search places your key); a card that carries paths refuses one it does not declare. In these, a one-key wallet's key is `@0`, so `@0=m/...` is the same path, and the same path given twice is one path; two different paths, or `@N=` for any other N, are refused. **Keyed `--md1` (2026-11-26):** repeating, `@N=m/...` (a bare `m/...` for a single-key card) states the origin of a key whose card carries **none**; restore checks it against any `--cosigner @N=<xpub>` header, renders it as asserted by you, and exits 4. A key whose card carries an origin is refused. See [A key with no origin on the card](#multisig-cosigner-restore). Every `--origin` refusal exits 2, except two judged from the command line alone, which exit 64: a purpose with no single-sig type (add `--scheme`) and an `--account` beside `--origin` that names another account. Its coin type (`0h`/`1h`) must agree with `--network` unless `--allow-coin-type-mismatch` is given (exit 8) |
| `--expect-wallet-id <PREFIX>` | (#28) expected `WalletPolicyId` hex prefix for template-completion (single-sig phase 1 **and** multisig phase 2 id-search). Restore recomputes the id from the completed, fully-keyed wallet and matches its leading bytes; a **mismatch refuses loudly** (exit 1). Single-sig restore requires at least 4 bytes (8 hex characters). A shorter prefix is refused before comparison (exit 8). For multisig the prefix must be **strong** (sized to the realized search space) or the search refuses an ambiguous match. Checked under `--origin` too: the id covers the origin actually used, so give the id the `bundle` run printed for that origin. On a restore with no keyless template md1 (a `--scheme` seed restore, or a keyed multisig `--md1`) the flag is refused (usage error, exit 64, `--expect-wallet-id requires a keyless template md1`), not ignored. An unsupported keyless shape also exits 64 (`--expect-wallet-id is unsupported for this keyless template`). See [Template-only md1](#template-only-md1) and [Multisig template completion](#multisig-template-completion) |
| `--own-account-max <OWN_ACCOUNT_MAX>` | (v0.70.0; #28 phase 2) RANGE fallback for the OWN seed's account(s) when the exact accounts are unknown: derive the own seed at **every** account in `0..K` and let the multisig-template **own-account subset-search** select the subset actually used. Own-only — the supplied `--cosigner` cards must be EXACT (over-supply cosigners with `--search-cosigner-subset`). Mutually exclusive with `--account` (clap `conflicts_with` — `--own-account-max K` ALONE passes; the `--account` default is ignored). `K ≤ 256`. The realized search space sizes the strong-prefix requirement, so a LONGER `--expect-wallet-id` prefix (or `--search-address`) is needed than for the exact-account path. See [Subset-search / over-supply completion](#subset-search-over-supply-completion) |
| `--search-cosigner-subset` | (v0.70.0; #28 phase 2) **OPT-IN bounded cosigner-subset search.** By default (OFF) a multisig template completion requires the supplied `--cosigner` cards to be EXACT (own-only — over-supplying cosigners refuses). With this flag the operator MAY over-supply `--cosigner` cards (unsure which/how many cosigners belong); the search resolves the correct cosigner subset too. The space grows to `S_opt = Σ_j C(K_own,j)·C(M_sup,N−j)·N!`, so a LONGER `--expect-wallet-id` prefix is needed (a too-short prefix refuses; `--search-address` is the recommended mode for large opt-in pools). Bounded by the §6 hard ceiling (`S_opt ≤ 1e15`). Mutually exclusive with `--cosigner @N=` (explicit placement). Composes with `--own-account-max` / `--account`. See [Subset-search / over-supply completion](#subset-search-over-supply-completion) |
| `--search-address <SEARCH_ADDRESS>` | (#28 phase 2) a known receive (or change) ADDRESS of the wallet; triggers **address-search** for a multisig-template completion — the search finds the unique key→slot assignment whose scriptPubKey at some `(chain, index)` in the range equals this address's. Recommended over `--expect-wallet-id` (full-scriptPubKey match). A `multi` and a `sortedmulti` wallet of the same keys can share an address. Not combinable with explicit `--cosigner @N=` placement (exit 64). On a route that runs no address search (no `--md1`, a keyed `--md1`, a single-sig template `--md1`) it is refused (exit 64, `--search-address requires a keyless multisig template md1`). See [Multisig template completion](#multisig-template-completion) |
| `--search-addr-min <SEARCH_ADDR_MIN>` | (#28 phase 2) inclusive lower address index for `--search-address` (default 0) |
| `--search-addr-max <SEARCH_ADDR_MAX>` | (#28 phase 2) exclusive upper address index for `--search-address` (default 20). Deepen (`0..20`, then `20..40`, …) if the target is not found; a narrow range expresses "I know the index" |
| `--search-chain <SEARCH_CHAIN>` | (#28 phase 2) which BIP-32 change-chain branch(es) `--search-address` scans: `receive` (chain 0, the **default**), `change` (chain 1), or `both` (doubles the per-index search cost) |
| `--allow-search-time <ACCEPT_SEARCH_TIME>` | **Deprecated and ignored since v0.99.0.** Accepted (and still parsed as a humantime duration such as `2h` or `90min`) so that scripts do not fail, but it changes nothing: there is no search-time ceiling any more. With a card that holds its keys, a card of one key or no card it is refused (exit 64). The completion declares its measured estimate and reports progress, and Ctrl-C stops it |
| `--recalibrate-threads` | ignore the search-thread count recorded under `[search]` in `~/.mnemonic/mt.conf`, measure this machine again and overwrite the record. The count is measured once, on the first multisig-template search of 10,000 orders of the keys or more, and reused (a smaller search measures nothing; beside this flag it uses all cores and says so), because the best count is a property of the machine rather than of its core count; use this after a hardware change or when the recorded value looks wrong. Only a multisig-template completion (id-search or `--search-address`) runs the search; any other restore refuses the flag (exit 64) |
| `--scheme <SCHEME>` | restrict to a single wallet type (`bip44` / `bip49` / `bip84` / `bip86`); omit = emit all four. A multisig scheme is refused without `--md1`. Beside `--md1` it must name the card's type (exit 2 otherwise); beside a card that holds its key, a single-key scheme is refused, the card's own too (exit 64), unless the card carries no path |
| `--expect-fingerprint <EXPECT_FINGERPRINT>` | reference master fingerprint (8 hex digits); mismatch → exit 1 (unless `--allow-mismatch`). Beside an `--md1` that holds its keys, one of them must have it, which compares what the card states and checks no key; with `--from`, the seed's own fingerprint counts too, and a `note:` says whether the seed has the value or only the card states it. A value that is not 8 hex digits is refused (exit 2), with or without `--allow-mismatch` |
| `--expect-xpub <EXPECT_XPUB>` | reference account xpub, also in a SLIP-0132 spelling (`zpub`, `ypub`, `vpub`, …), which is compared by its key (requires `--scheme`, or a keyless single-sig template `--md1`, whose type it takes); mismatch → exit 1 (unless `--allow-mismatch`); a value that is not an extended public key is refused (exit 2), with or without `--allow-mismatch` |
| `--allow-mismatch` | emit descriptors even when a reference (an `--expect-*` value, or a master fingerprint a template `--md1` declares) does not match (loud `✗ MISMATCH (overridden)` banner, exit 0) |
| `--count <COUNT>` | number of first-receive addresses to show per wallet type (default 1) |
| `--format <FORMAT>` | emit an importable wallet-software payload via an `export-wallet` emitter (`descriptor`, `bitcoin-core`, `bip388`, `coldcard`, `sparrow`, `specter`, `jade`, `electrum`, `green`, `bsms`, …; `coldcard-edge` is refused, exit 64). REQUIRES a single `--scheme` (one-descriptor-in/one-out); `--format` with no `--scheme` → exit 64. Refused (exit 2) when completing a keyless single-sig template `--md1`. When set, the importable payload goes to stdout and the verification block goes to stderr so the payload pipes cleanly. With `--json` the payload is embedded as the `import_payload` field instead |
| `--json` | emit a single structured JSON object on stdout instead of the text document; seed material is NEVER echoed (redacted by construction). `import_payload` is present only when `--format` is also set |
| `--out <FILE>` | (renamed from `--output`, which is now refused, exit 64) write the stdout content to a NEW `<FILE>` (`-`, the default, → stdout); the verification block / banners / advisory still go to stderr. The path must not exist: an existing path (a file, the file that supplied the seed on stdin, a link, `/dev/null`) is refused with exit 32 (regular file or link: `the --out file already exists; refusing to overwrite it ...`, directory or device: name a new file) and left untouched. The file is created owner-only (mode `0600` on Unix) and appears whole or not at all |
| `--no-auto-repair` | (global) skip auto-fire repair on decode failures; same global flag honored by `convert` / `inspect` / `verify-bundle` |
| `--allow-coin-type-mismatch` | go on when an origin path's coin type (`0h` or `1h`) disagrees with its key or the network: the output is for the run's network, every path is kept as written, and a warning (`warning: network mismatch (coin type) accepted with --allow-coin-type-mismatch: ...`) is printed each time. Without it the run is refused (exit 8). It never passes a key, address or file of the other network |
| `--help` | print help |

### Verification policy

Restore is built around the master fingerprint as the
**passphrase-correctness oracle**:

- **Reference present** (`--expect-fingerprint` / `--expect-xpub`) and
  the derived material **matches** → emit, exit 0.
- **Reference present and it does NOT match** → **hard error, exit 1**
  (`RestoreMismatch`); the verification block prints derived-vs-expected
  under a `✗ MISMATCH` banner and **no descriptors are emitted**. This is
  the wrong-passphrase / wrong-seed guard.
- **`--allow-mismatch`** override → emit the descriptors the supplied
  seed+passphrase produced under a loud `✗ MISMATCH (overridden)` stderr
  banner, exit 0.
- **A reference that is not a fingerprint or an xpub** (`--expect-fingerprint
  zz`) → exit 2, before any comparison and whether or not
  `--allow-mismatch` is given: a malformed reference cannot be overridden.
- **No reference at all** → emit, with a loud `UNVERIFIED` stderr banner
  pointing at the fingerprint to verify against your own records. The seed is
  yours here, so the fingerprint shows whether the passphrase was right. It proves
  no key that comes from a card or a file.

With `--json` the same outcome is `verification.status`: `"verified"` (a
reference was given and matched), `"overridden"` (it did not match and
`--allow-mismatch` was given) or `"unverified"` (no reference). A single-sig
seed restore outside template completion also carries `verification.checks`, which names what was compared:
`{"master_fingerprint": true|false|null, "account_xpub": true|false|null}`,
`null` for a reference that was not given or that decides nothing (a short wallet
id, key cards that name no wallet). A restore from a template card has the same
`status`; there a key card that names the wallet, a matching wallet id and a
matching address are references too. Its `checks` add `wallet_id` and `key_card` for a
card of one key (`key_card` is `true` when the seed gives the key of the card, and
`false` when it does not or when the card names another wallet), and are `{"search_address": ..., "wallet_id": ..., "key_cards": ...}`
for several. **`"key_cards": false` means that a key card names another wallet**: an
address alone can then fit more than one wallet, so compare a second address, also when
the status is `"verified"`. A fingerprint reference alone
(`"master_fingerprint": true`, `"account_xpub": null`) shows only that the
seed and passphrase gave that master fingerprint; it does not show that the
`--scheme` / `--account` you chose is the account of your wallet. Use
`--expect-xpub` or compare the addresses for that.

### Worked example

Single-sig BIP-84 restore from the public zero-entropy test seed
(`abandon` × 11 + `about`), with the fingerprint hard-gated against a
known reference:

```sh
seed="abandon abandon abandon abandon abandon abandon abandon \
abandon abandon abandon abandon about"
printf '%s' "$seed" |
  mnemonic restore --from phrase=- --scheme bip84 \
    --expect-fingerprint 73c5da0a
```

For your own seed, leave out the `seed=` lines and `printf '%s' "$seed" |`: the
command asks for the phrase, and it stays out of your shell's history. Type it,
press Enter, then Ctrl-D (on Windows, Ctrl-Z then Enter). In the example with a
passphrase, type `IFS= read -rs RSEED; export RSEED` in place of the line
`export RSEED="$seed"`, then the phrase. Type `unset RSEED` when you are done.

Stdout:

```{.text include="41-restore-bip84.out"}
PLACEHOLDER — generated from transcripts/41-restore-bip84.out at build
```

Stderr carries the watch-only advisory (`note: stdout is watch-only —
public keys only, cannot spend`). Piping the seed via `--from phrase=-`
keeps it off the argv; passing `--from phrase="$seed"` inline instead
is refused at exit 8 before the command line is parsed (see
[Secret material on argv is REFUSED](#argv-refusal)).

**All four wallet types** (omit `--scheme`):

```sh
printf '%s' "$seed" | mnemonic restore --from phrase=-
```

emits a `bip44` / `bip49` / `bip84` / `bip86` block each (same
master fingerprint, four descriptors + first-recv addresses).

**The hard-gate (exit 1) on a wrong reference:**

```sh
printf '%s' "$seed" |
  mnemonic restore --from phrase=- --scheme bip84 \
    --expect-fingerprint deadbeef ; echo "exit=$?"
```

prints `✗ MISMATCH` + `error: restore: fingerprint mismatch — derived
73c5da0a, expected deadbeef` on stderr, with the `note:` line of causes between
them, **emits no descriptor**, and
`exit=1`. Add `--allow-mismatch` to override (descriptors emitted under
`✗ MISMATCH (overridden)`, exit 0) — only when you know the reference
itself is wrong.

**Passphrase via stdin**, seed via `@env:` (both secret channels — the
TREZOR-passphrase wallet has a *different* fingerprint, `b4e3f5ed`):

```sh
export RSEED="$seed"
# (TREZOR is a published test passphrase; for a real one leave out the
# printf line and type it when --passphrase-stdin asks for it.)
printf 'TREZOR' |
  mnemonic restore --from phrase=@env:RSEED --scheme bip84 \
    --passphrase-stdin --expect-fingerprint b4e3f5ed
```

`--passphrase-stdin` and `--from <node>=-` cannot both read stdin in one
invocation; use `@env:` for one of the two channels (as above) when you
need both off the argv.

**Importable payload** (`--format`) — the payload pipes from stdout, the
verification block goes to stderr:

```sh
printf '%s' "$seed" |
  mnemonic restore --from phrase=- --scheme bip84 \
    --format descriptor --expect-fingerprint 73c5da0a
```

Stdout is the bare BIP-380 descriptor
`wpkh([73c5da0a/84'/0'/0']xpub6CatW…/<0;1>/*)#hpg6d6w2`. With `--json`
the payload is embedded as the `import_payload` field of the structured
object.

**Structured output** (`--json`):

```sh
printf '%s' "$seed" |
  mnemonic restore --from phrase=- --scheme bip84 \
    --expect-fingerprint 73c5da0a --json
```

emits a single object:

```{.text include="41-restore-bip84-json.out"}
PLACEHOLDER — generated from transcripts/41-restore-bip84-json.out at build
```

The seed is never echoed in any output mode (redacted by construction);
no `xprv` / `tprv` token appears in restore's stdout or `--json`.

### Multisig-cosigner restore (`--md1`) {#multisig-cosigner-restore}

**A key with no origin on the card (bug hunt 2026-11-25; Brian's ruling
of 2026-11-26).** Cards minted by older toolkit or `md` releases can carry a
key with an EMPTY origin path. `restore` never invents one, and never prints
such a key as a bare `[fingerprint]xpub`, which claims to be the master key
of that fingerprint:

- With `--from <seed>`, the seed's common paths are searched for an EXACT
  key match (chain code and public key): the master key `m`; the shape's
  canonical origin; BIP-44/49/84/86 and BIP-87 `m/<purpose>'/<coin>'/<a>'`
  and BIP-48 `m/48'/<coin>'/<a>'/1'` and `/2'` for accounts `a` = 0..9;
  BIP-45 `m/45'` (the purpose key a BIP-45 cosigner shares: "Only the
  hardened purpose extended public key is shared"); and the Refugium seat
  paths `m/270028'/<coin>'/<n>'` for `n` = 0..255 (rounds
  0..7, `n` = 32·round + seat). `<coin>` follows `--network`. On exactly one
  match the restore proceeds with that origin and warns loudly that the path
  was FOUND, not read from the card (and, for `m`, that the wallet sits on
  the master key, which is non-standard). On no match it refuses (exit 2):
  the card carries no origin and no common path of this seed produces its
  key. The search covers common paths only, so no match proves nothing
  against the seed: the input is insufficient, and `--origin @N=` supplies
  the rest.
- Any other empty-origin key (no `--from`, or a cosigner's key the seed
  does not produce) is refused (exit 2, `kind: "missing-origin"`) unless you
  state its path. The refusal names the keys and prints your command with
  `--origin '@N=m/<path>'` added for each; it suggests no example path,
  because the right one is wherever the key really lives:

  ```text
  error: --md1 cosigners @0, @1 carry NO origin path on the card, and without the corresponding seed nothing can be derived. Refusing rather than show the key with no path (a bare [fp]xpub claims to be the master key of fp, and this key is not). If you know where the key lives, state it with --origin @N=m/<path>: restore then checks it against any --cosigner @N=<xpub> you give, shows it as asserted by you, and exits 4. Or give the key's seed with --from to search its common paths. To state each path you know, replace each <path> and run:
    mnemonic restore --md1 md1f2z66psp... --md1 md1f2z66psw... --md1 md1f2z66psh... --md1 md1f2z66psm... --origin '@0=m/<path>' --origin '@1=m/<path>'
  ```

  State a path with `--origin @N=m/...` (repeat it per key), or, for a
  single-key card, `--origin m/...` or the scheme the card was made with
  (`--scheme bip44|bip49|bip84|bip86` with `--account`; the scheme must
  describe the card's script, so `--scheme bip44` on a `wpkh` card is
  refused). For the master node `m` the key must be the master key of its
  fingerprint. A malformed or empty value (`--origin @1=`, as an unset
  shell variable gives), an `@N` the card does not have, or the same `@N`
  twice with different paths is refused (exit 2, like every `--origin`
  refusal; the same path twice is one path); an empty value
  is never read as `m`.

  **Limit for Taproot.** A key-path-only `tr(@0)` card has no script leaf.
  `restore --md1` refuses it (exit 2), even with an origin. The master-key
  rule below does not enable restore for that shape.

  **A key the card proves to be the master key** (Brian's ruling of
  2026-11-26 17:33Z): when an empty-origin key's own fingerprint (the
  first 4 bytes of the hash160 of its public key) is the fingerprint the
  card records for it, the key is the master key of that fingerprint (a
  chance match is about 1 in 2^32), so restore resolves its origin to `m`
  without a seed and without `--origin`. That proof holds only if the
  card's fingerprint field is the seed's genuine master fingerprint: a
  card that records the key's own fingerprint instead (forged, or minted
  by an operator who typed the xpub's own fingerprint as
  `--slot @N.fingerprint=`) matches too. The addresses are the same
  either way, but the origin shown would be wrong, so the warning and the
  cosigner line (`…, if the card's fingerprint is genuine; …`) say so and
  ask for `--cosigner @N=<the master xpub, depth 0, from your wallet>` or
  `--from` to confirm (a depth-4 xpub or the wrong seed is refused). It prints the wallet on the
  master key (`[fp]xpub661My…`), shows the origin as `m`
  (`cosigner @0: 73c5da0a [m]  origin m: the key is the master key of its
  fingerprint, if the card's fingerprint is genuine; …`), labels it `origin_source: "master"` in `--json` (its
  `origin` is `""`, the master node), warns on stderr that the wallet sits
  on the master key, and counts the origin as read from the card: restore
  exits 0 unless something else is unverified (an asserted origin for
  another key). An explicit `--origin @N=m` (or `--origin m` for a
  single-key card) for such a key is consistent with it and gives the same
  result. Any other path stated for it, `--scheme` included, or an mk1
  card for it recording a path, is refused (exit 1,
  `kind: "path-mismatch"`, "the key is the master key of `<fp>`"). A
  `--cosigner @N=<xpub>` for it must have depth 0. `--format coldcard`
  and `--format jade` refuse such a multisig (`a cosigner of this wallet
  sits on its master key (origin m), …`; exit 2) and name `sparrow`,
  `bitcoin-core` and `descriptor` instead. With a `--from` seed the
  search is unchanged: it tries `m` first, labels the key `"seed-search"`
  (the seed proved it), and prints the same `m` and the same master-key
  warning.

  If you also give `--cosigner @N=<xpub>` for a key with a stated path, the
  path's length and last component must match the xpub's depth and child
  number, and for a one-step path the xpub's parent fingerprint must be the
  md1's fingerprint; otherwise restore refuses (exit 1,
  `kind: "path-mismatch"`). On success the key is rendered at that path,
  one warning per key says so, and restore exits 4:

  ```text
  WARNING: md1 cosigner @1's origin m/48'/0'/0'/2' (--origin @1) is asserted by you, not on the card. The xpub you gave for it (--cosigner @1) has the depth and child number this path implies; that checks only the path's length and last step, not the steps before it. An xpub header cannot confirm the purpose or coin of a path: check this path against your records, and the wallet's first address, before trusting this wallet.
  ```

  Without `--cosigner @N` the warning says that not even the depth and
  child number were checked. Older releases printed the key with no path
  (and before that the template default, such as `[fp/87'/0'/0']`, an
  origin at which the key does not live).
- **Check recorded origins.** When a matching mk1 and md1 both record the origin, restore refuses conflicting paths or fingerprints before producing a wallet. Check the original cards and cosigner numbers.
- **An mk1 card for the key.** An mk1 card records its key's origin path
  (and, unless it was made `--privacy-preserving`, the fingerprint). Give it
  with `--cosigner @N=<mk1>` (one `--cosigner @N=` per chunk): once its key
  (chain code and public key) is the md1's key, restore takes the mk1's
  path as the key's origin (only then: an mk1 whose key is another key,
  kept under `--allow-mismatch`, supplies no path and checks none, so the
  key is refused as having no origin unless you state one, and the warning
  for a stated one says the key you gave is not the md1's key), says so on
  stderr
  (`NOTE: md1 cosigner @N's origin m/... is read from the mk1 card you gave
  for it`), and labels it `origin from its mk1 card`. The path is on a card
  you hold, so it is not an assertion: with every origin on a card, restore
  exits 0. A `--origin @N=` that differs from the mk1's path, or an mk1
  fingerprint that differs from the md1's, is refused (exit 1,
  `kind: "path-mismatch"`, naming both); an equal one is accepted. An mk1
  that records no path cannot supply or check one: state the path with
  `--origin @N=` as above (exit 4).

  On stdout an asserted origin is marked beside the key:
  `cosigner @1: b8688df1 [48'/0'/0'/2']  origin asserted by you, not on the
  card; key not independently verified` (or `key cross-checked; origin
  asserted by you, not on the card` when a `--cosigner @N` matched the key).
  With `--json` each `cosigner_keys` entry carries `origin_source`
  (`"card"`, `"mk1"`, `"asserted"`, `"seed-search"` or `"master"`), and
  `verification.status` is `"unverified"` whenever any origin is asserted,
  however many keys were cross-checked. No `--format` wallet file has a
  field that marks an asserted path, so restore says on stderr that the
  exported file carries one (`WARNING: the exported wallet file carries an
  origin path asserted by you, not on the card (@1 m/48'/0'/0'/2'), and
  nothing in the file marks it; ...`).

  **A refused mismatch and an asserted origin have different codes.** A
  cross-check that refuses (a `--from` seed, `--cosigner` key, stated path
  or `--expect-*` reference that does not match; nothing written) exits 1.
  A wallet written with an origin asserted by you exits 4 (verify before
  trusting). Releases before the constellation exit codes exited 4 for
  both. They also differ on stderr and in `--json`:

  | | refused mismatch (exit 1) | asserted origin (exit 4) |
  |---|---|---|
  | stderr | `✗ MISMATCH`, then `error: restore: <reference> mismatch …` | `WARNING: … is asserted by you, not on the card`, then `UNVERIFIED: an origin path is asserted by you, not on the card (@N m/…); exit 4 here means verify before trusting, not a mismatch. …` |
  | stdout / `--out` | nothing written | the wallet (text, `--format` payload or `--json`) |
  | `--json` | no JSON object (the error is on stderr only) | `verification.status` is `"unverified"`, and `cosigner_keys[].origin_source` is `"asserted"` for the stated keys |

  Under `--allow-mismatch` a mismatch is written instead, with
  `✗ MISMATCH (overridden)` and status `"overridden"`.

A wallet-policy `md1` card (the multisig descriptor card the toolkit emits
for any multisig bundle) carries **every cosigner's public key**, so the
concrete watch-only multisig descriptor is reconstructible from the card
alone — you do not need any seed to recover the *watch-only* wallet:

```sh
mnemonic restore --md1 md1f5przzs... --md1 md1f5przzs...   # all chunks
```

emits the concrete 2-of-3 descriptor, a first receive address, and a
per-cosigner table, with a loud `UNVERIFIED` stderr banner (nothing was
cross-checked):

```text
2-of-3 multisig restore
CONFIRM: before importing, compare the rule, every cosigner's whole key and the first address with your records; a fingerprint proves no key.
  descriptor: wsh(sortedmulti(2,[73c5da0a/87'/0'/0']xpub6.../<0;1>/*,[b8688df1/87'/0'/0']xpub6.../<0;1>/*,[28645006/87'/0'/0']xpub6.../<0;1>/*))#yjp7hj7w
  first recv: bc1q...
  cosigner @0: 73c5da0a [87'/0'/0']  from md1 (not independently verified)
  cosigner @1: b8688df1 [87'/0'/0']  from md1 (not independently verified)
  cosigner @2: 28645006 [87'/0'/0']  from md1 (not independently verified)
```

**Cross-checking** is optional and *per-position*. Add `--from phrase=-`
to prove which cosigner is yours (the position is inferred by matching the
derived key against the md1 slots), and/or `--cosigner @N=<mk1|xpub>` to
assert another cosigner's key. Only the positions you actually supply are
marked verified; the rest stay `from md1 (not independently verified)`, and
the verdict is `PARTIAL` until **every** position is cross-checked (and
`UNVERIFIED`, on stderr and in `--json`, while any origin is asserted by
you, see above).
A cross-check compares the key (chain code and public key), never the
origin path, except as described above for a key whose md1 carries no
origin:

```sh
mnemonic restore --md1 md1f5przzs... \
    --from phrase=- --cosigner @1=mk1pp... --cosigner @2=xpub6...
```

**No flag is accepted and ignored here.** The card has a place for every key and
states the paths, so the search flags (`--own-account-max`,
`--search-cosigner-subset`, `--search-addr-min`/`-max`, `--search-chain`,
`--recalibrate-threads`, `--allow-search-time`), an `--account`, and a
`--language` other than `english` without `--from` are refused (exit 64,
`... does not apply to an md1 card that holds its keys: ...`). A `--scheme` that is
not the card's type is refused (exit 2). `--expect-fingerprint` must be the master
fingerprint of one of the card's keys (mismatch, exit 1, unless
`--allow-mismatch`); a match says for which key, and leaves the verdict as it is.
A card can hold `00000000` for a key, which states no fingerprint: then the seed that you give with
`--from` answers, and without it a `note:` says that nothing was compared.

A supplied key (own seed or `--cosigner`) that does **not** match the md1's
slot is a hard error (`✗ MISMATCH`, exit 1, `RestoreMismatch`) unless
`--allow-mismatch`. Restore stays watch-only-out in multisig mode too: no
`xprv` / WIF / seed reaches stdout, stderr, or `--json`.

**General wallet policies (v0.54.0; taproot v0.55.1).** Beyond plain
`multi`/`sortedmulti`, an `md1` for a *general* policy — timelocks
(`older`/`after`), hashlocks (`sha256`/`hash256`/`ripemd160`/`hash160`),
`andor`/`and_v`/`or_*`/`thresh`, or a decaying-quorum vault — reconstructs
**faithfully**, preserving the full policy (it is no longer collapsed to
plain multisig). These are labeled `miniscript policy restore (N cosigners)`
(and `--json` `wallet_type: "miniscript-policy"` with a null top-level
`threshold`, since a general policy has no single k-of-n threshold; a
taproot card whose internal key is a cosigner is labeled the same way, see
below).
Descriptor-driven `--format`s (`bitcoin-core` / `descriptor`) emit the
faithful descriptor (`bsms` for the non-taproot arms; `bip388` for a
multipath `/<0;1>/*` non-taproot card — it refuses a wildcard-only one);
template-requiring k-of-n formats refuse. (A card with a hardened
wildcard `/*h` (or a hardened per-cosigner override), or with taproot
per-cosigner use-site overrides, is refused rather than mis-rendered;
non-taproot non-hardened per-cosigner use-site overrides reconstruct faithfully
since v0.58.2. The engraved card remains a faithful backup either way.)

Since v0.55.1 the general arm also covers **NUMS taproot** policies whose tap
tree is a single general miniscript leaf (e.g. `tr(NUMS,and_v(v:pk(K),
after(N)))`) or a depth-1 **two-leaf** tree (e.g. `tr(NUMS,{pk(K0),pk(K1)})`,
including a `multi_a` leaf alongside another leaf). The reconstructed
descriptor prints the NUMS internal key as its x-only **hex**
(`50929b74…803ac0`), not the engraving-side literal `NUMS` token — the two
spellings are the same key. Deeper trees (**≥3 leaves / depth ≥2**)
reconstruct too, since the 2026-08-20 miniscript pin (toolkit v0.55.1 refused
them). A `sortedmulti_a` leaf *inside* a multi-leaf tree is still refused
(exit 2) pending a sibling md-codec rendering fix — the engraved card remains
a faithful backup.

Since v0.55.3 the trunk (internal) key may also be a **real cosigner key**
(non-NUMS, "key-path") rather than the NUMS sentinel: a general single-leaf /
depth-1 policy (e.g. `tr(D,and_v(v:pk(K),older(N)))`) and a distinct-trunk
multisig (e.g. `tr(D,multi_a(2,K0,K1))`, trunk `D` not one of the leaf keys)
both reconstruct faithfully, with the live key-path internal key rendered as
its x-only xpub. Both are labeled general policies, the distinct-trunk
multisig included (`miniscript policy restore (N cosigners)`, `--json`
`wallet_type: "miniscript-policy"`, null `threshold`), because the trunk
cosigner can spend alone by key path. Right after the header line (on stderr
with `--format`; not in `--json`) restore prints `note: cosigner @N is the
internal key: it can spend alone by key path (general policy, not k-of-n).`
The distinct-trunk multisig keeps its `--format` list (below). The one shape
that stays **refused** (exit 2) is `@-in-both`
— the trunk key is *also* one of the leaf keys (e.g. `tr(@0,multi_a(2,@0,@1))`)
— because reconstructing it needs a leaf-membership-aware rebuild not yet
supported; the toolkit refuses rather than emit a silently-different multisig
(FOLLOWUP `restore-non-nums-tr-internal-key-also-in-leaf`). The engraved card
remains a faithful backup.

**Importable wallet payloads (`--format`).** As with single-sig restore,
`--format <X>` emits an importable wallet-software payload instead of the
plain descriptor doc — the same payload class as `mnemonic export-wallet
--scheme <multisig> --format <X>`, built from the reconstructed cosigner
keys + threshold. The payload pipes from stdout while the verification doc
(descriptor + cosigner table) moves to stderr:

```sh
mnemonic restore --md1 md1f5przzs... --format bitcoin-core > import.json
```

Supported for plain k-of-n cards: `bitcoin-core`, `bip388`, `coldcard`,
`coldcard-multisig`, `jade`, `sparrow` (Taproot script paths and unsorted
`wsh(multi(...))` and `sh(wsh(multi(...)))` cards are refused before
reading a seed with exit 2. Legacy `sh(multi(...))` and `sh(sortedmulti(...))` cards can reach a
later format refusal with exit 64 after seed entry), `electrum`, `bsms`, `descriptor`
(`coldcard-edge` is refused by every `restore` route, exit 64: restore with
`descriptor`, then run `export-wallet --format coldcard-edge --descriptor`)
(general-policy cards narrow this — descriptor-driven formats emit, k-of-n
template formats refuse; see the general-policies section above). `specter`
is refused (it needs a wallet name, which multisig restore does not take)
and `green` is refused — for k-of-n cards because Green has no file-import
multisig support (identically to `export-wallet`), and (v0.55.1) for a
general taproot policy card explicitly (NUMS or non-NUMS), because Green's
file-import surface is singlesig-only and must not receive a script-tree
policy dressed as singlesig. `bip388` likewise refuses a **general** taproot
card (a tap-script-tree reconstructed via the general route-around has no
named-template form): such a card emits `descriptor` / `bitcoin-core` only.
A non-NUMS **distinct-trunk taproot multisig** card, by contrast,
takes the template path and *does* emit `bip388` faithfully — `tr(@idx/**,
multi_a(k,…))`. A **NUMS** taproot multisig card refuses `bip388` (exit 2):
its internal key is a literal key, and BIP-388 allows only `@N` key
placeholders; it emits `descriptor` / `bitcoin-core`. A card whose policy
uses one public key more than once (e.g. a `bundle --descriptor` that
repeats `@0`) refuses `bip388` too (exit 2; BIP-388 requires pairwise
distinct keys). No `--scheme` is needed (the threshold and script type come
from the `md1`). A cross-check `✗ MISMATCH` still hard-fails (exit 1)
**before** any payload is emitted unless `--allow-mismatch`.

**Scope.** `wsh`, `sh(wsh)`, **NUMS taproot** (`tr-multi-a` /
`tr-sortedmulti-a`) multisig, (v0.55.1) **general NUMS-taproot policies**
in a tap tree of any depth (reconstructed with the NUMS H-point hex internal
key; depth ≥ 2 since the 2026-08-20 miniscript pin), and (v0.55.3)
**non-NUMS key-path taproot** — a real cosigner key at the trunk — for
general policies and distinct-trunk multisig. The `@-in-both` shape (the
trunk key is *also* a leaf key) is refused (exit 2, citing
`restore-non-nums-tr-internal-key-also-in-leaf`), as is a `sortedmulti_a`
leaf inside a multi-leaf tree (exit 2, citing its tracking slug), and a
`multi_a` / `sortedmulti_a` leaf that repeats a key index (exit 2). A **keyless multisig / general
TEMPLATE `md1`** (no concrete keys, `bundle --md1-form=template`) is
**completed** rather than refused — see [Multisig template
completion](#multisig-template-completion). A non-NUMS **general** tr
emits `descriptor` / `bitcoin-core` only (`bip388` / `green` refused), while a
non-NUMS distinct-trunk **multisig** also emits `bip388`. `--scheme` and
`--expect-xpub` are single-sig only.

**Liana unspendable internal key.** An `md1` whose taproot internal key is
Liana's unspendable key (`tr(UNSPENDABLE(liana),…)`) restores, as a keyed
card and as a keyless template card in every completion mode
(`--search-address`, explicit `--cosigner @N=`, `--expect-wallet-id`).
`verify-bundle` runs the same completion engine, so it takes the template
card; it cannot yet check a keyed one, because `--descriptor` cannot name
Liana's key. That key is an
xpub derived from the leaf keys, so the descriptor begins
`tr(xpub661MyMwAqRbc…/<0;1>/*,…)` (`tpub` on a test network); it is not the
BIP-341 NUMS point, which would be a different wallet. The card is labeled
a general policy, and the `--format` list of general taproot policies
applies. Refused (exit 2): Liana's key with a `sortedmulti_a` leaf, which
Liana never makes, and Liana's key with any key at a path other than
`/<0;1>/*`. Liana does make the second: a signer used in two spending paths
gets `/<2;3>/*` in the second one. An md1 card does not hold that wallet yet
(`md encode` refuses it), so keep the descriptor Liana shows.
`mnemonic inspect` decodes the card (`template:
tr(UNSPENDABLE(liana),…)`).

---

## `mnemonic import-wallet`

Import a third-party wallet blob into an m-format bundle. Parses a
foreign wallet export (BSMS Round-2 per BIP-129, Bitcoin Core's
`listdescriptors` JSON, a Coldcard single-sig or multisig export, a
bare descriptor file, or an Electrum, Jade, Sparrow or Specter export),
reconstructs the equivalent watch-only
bundle, and round-trips it back through the toolkit canonicalizer
to surface byte-exact vs semantic-only equivalence (see [foreign
wallet formats](#foreign-wallet-formats) for the format taxonomy).

See [Consensus-masked relative timelocks](#consensus-masked-relative-timelocks)
for the non-blocking `older()` advisory this command emits on intake.

Nine source formats are accepted — `bitcoin-core`, `bsms`, `coldcard`,
`coldcard-multisig`, `descriptor`, `electrum`, `jade`, `sparrow` and
`specter` — selectable via `--format` or auto-detected by sniff
(`descriptor` is explicit-only). All are watch-only by design; the resulting bundle's cosigners carry no
secret material unless the user supplies an `--ms1` / `--slot
@N.phrase=` seed overlay (see [seed overlay](#mnemonic-import-wallet-seed-overlay)).
Bitcoin Core blobs containing `xprv` extended private keys are
refused (re-run `bitcoin-cli listdescriptors` without the `true`
flag to obtain xpub-only output).

Because import-wallet engraves an `md1` from the imported descriptor, it
emits the same non-blocking advisories `bundle` does when the descriptor
carries a [consensus-masked `older()`](#consensus-masked-relative-timelocks)
or an [unrestorable shape](#unrestorable-shapes). It is also subject to
the same [use-site residue reject](#non-representable-use-site-steps): a
descriptor whose key placeholder is followed by a fixed derivation step
(`/0/*`) — rather than the multipath `/<a;b>/*` (or bare `/*`, or the
BIP-388 `/**` shorthand, which is expanded to `/<0;1>/*` and accepted) —
is refused (exit 2) instead of silently collapsed.
Bitcoin Core's receive/change split export is the main surface this
would affect — but `--format bitcoin-core` **auto-recombines** a
same-key receive/change pair into one `/<0;1>/*` multipath bundle before
this check runs, so a standard split Core export imports cleanly; see
[foreign wallet formats](#foreign-wallet-formats) for the guard matrix.

### Synopsis

```sh
mnemonic import-wallet --blob <FILE|-> [OPTIONS]
```

### Flags

| Flag | Purpose |
|---|---|
| `--blob <FILE\|->` | path to the third-party wallet blob; `-` reads from stdin (required UNLESS `--bsms-round1` is supplied as a standalone Round-1 verify mode) |
| `--no-auto-repair` | (global) skip auto-fire repair on decode failures; same global flag honored by `convert` / `inspect` / `verify-bundle` |
| `--format <bitcoin-core\|bsms\|coldcard\|coldcard-multisig\|descriptor\|electrum\|jade\|sparrow\|specter>` | format override; if absent, auto-detected via sniff (SPEC §6). **`descriptor` (v0.58.0)** reads a watch-only descriptor from a text file, tolerating leading `#`-comment lines + blank lines (so it accepts `export-wallet --format green` / `--format descriptor` output and any hand-written/foreign commented descriptor); singlesig **and** multisig; the BIP-380 checksum is validated if present (tolerated if absent). `descriptor` is **explicit-only** — it is never auto-sniffed (a bare descriptor is too generic), so `--format descriptor` is required |
| `--select-descriptor <N\|active-receive\|active-change\|all\|bip44\|bip49\|bip84\|bip86>` | which wallet of a file with several. Bitcoin Core (SPEC §5.3): integer index, `active-receive`, `active-change`, or `all` (default). Coldcard: the address type; a file with more than one is refused without it ([Coldcard](#coldcard-singlesig)). An address type with another format is a usage error (exit 64). BSMS blobs coerce non-default values to `all` with stderr NOTICE |
| `--ms1 <STRING>` | seed overlay (SPEC §8.3): supply the secret material that matches the blob's declared xpub at the cosigner's origin path; repeatable + positional cosigner-index — the i-th `--ms1` applies to cosigner i; cosigners not addressed by any `--ms1[N]` flag remain watch-only (no entropy attached); accepts the `@env:VAR` sentinel; empty-string `""` preserves the v0.25.1 watch-only sentinel An inline card on argv is used as given, with a warning (see [argv refusal](#argv-refusal)); pass it as `@env:VAR`. |
| `--slot <@N.phrase=<phrase>>` | per-slot seed overlay; equivalent to `--ms1` but the phrase is converted to entropy and the derived xpub at the cosigner's origin path is compared against the blob's xpub; mutually exclusive with `--ms1[N]` for the same N; accepts `@env:VAR`; only the `phrase` subkey is accepted on `import-wallet` in v0.26.0. A seed for a cosigner that the wallet does not have is refused (exit 2); they are numbered from 0. So is a surplus `--ms1` |
| `--json` | emit a JSON envelope array on stdout (SPEC §7.4) instead of the human-readable summary; refused, exit 2, for a wallet with [a hardened step after a key](#hardened-use-site-no-cards), because the envelope holds a card set; the v0.27.0 envelope `bundle` field is the full toolkit-native `BundleJson` shape (was a parse-side summary in v0.26.0; the v0.27.0 wire-shape replacement is documented in CHANGELOG `### Changed`) plus a new top-level `schema_version: "1"` field |
| `--bsms-encryption-token <FILE\|->` | (v0.31.0) BIP-129 §Encryption decrypt token; reads session TOKEN from PATH or `-` for stdin. At a terminal, wait for the prompt. If it warns that typing will be visible, cancel before entering the token. Retry on a private offline terminal with hidden input. Otherwise type the token, press Enter and signal EOF. The command applies PBKDF2-SHA512 + AES-256-CTR + HMAC-SHA256 per BIP-129 §Encryption. Combine with `--format bsms` to decrypt encrypted Round-2 wallet shares (`--blob`), **OR (v0.32.1)** with `--bsms-round1` to decrypt encrypted Round-1 key records. **(v0.32.2) repeatable** (BIP-129 line 74: one shared TOKEN or one per Signer): a SINGLE `--bsms-encryption-token` is SHARED — it decrypts every encrypted Round-1 record AND the Round-2 blob (backward-compatible). MULTIPLE tokens are paired POSITIONALLY with `--bsms-round1` records (the Nth token decrypts the Nth record); per-Signer mode requires every `--bsms-round1` record to be encrypted, the token count to equal the record count, and NO encrypted Round-2 `--blob` in the same invocation (a single Round-2 share carries a single token → supplying multiple tokens with an encrypted blob is refused). Token file contents: lowercase ASCII hex (16 chars STANDARD, 32 chars EXTENDED); whitespace stripped; uppercase normalized. At most one token may read from stdin (`-`). Encrypted Round-2 blobs lack the `BSMS 1.0` header so `--format bsms` is REQUIRED for the encrypted Round-2 path. MAC verify failure → exit 1 (typed `BsmsMacMismatch`). |
| `--bsms-round1 <FILE>` | (v0.27.0) BIP-129 Round-1 key record (Signer → Coordinator) for BIP-322 ECDSA signature verification; repeating flag — one per record; each record verified independently; verify state propagates to `--json` envelope's `bsms_round1_verifications` field; standalone mode (no `--blob` supplied) emits per-record verify envelope and exits 0 when every record verifies. `-` reads one record from stdin (one `-` per call; a second is refused, `64`). **(v0.32.1)** the record file may be EITHER plaintext (5-line `BSMS 1.0\n…`) OR an ENCRYPTED Round-1 wire (hex `MAC \|\| ciphertext`); encrypted records are auto-detected (raw hex, no `BSMS 1.0` header) and decrypted with `--bsms-encryption-token` (MAC-verified per BIP-129 §Encryption) before the BIP-322 verify. An encrypted record supplied without `--bsms-encryption-token` → `BadInput` (exit 2); MAC verify failure → exit 1 (`BsmsMacMismatch`). **(v0.85.0)** in the default lenient mode, if ANY record's `signature_verified` is `false`, the full per-record report/envelope is still printed but the invocation now exits **4** (VERIFY-ME — do not trust) instead of 0 — this applies in BOTH standalone mode (no `--blob`) AND combined mode (`--blob` + `--bsms-round1` together; the parsed bundle/card is still synthesized and emitted, only the exit code changes). `$?`-gated scripts that previously treated exit 0 as "all signatures verified" must check for exit 4. `--bsms-verify-strict` is unaffected — a failed signature under strict mode was already fatal (exit 1) before this point. In combined mode each record's key must also be among the wallet's keys (same public key and chain code; for a record with a raw public key only the public key, and a `note:` says so), with the origin that its signer signed, and every key of the wallet must have a record: if not, a `warning:` names the record or the key and the exit is **4**. A `note:` shows the rule of the wallet and its first address, which no record signs: [compare them with every other signer](#combined-with-round-2-import). `-` reads stdin; a file named `-` is `./-`. |
| `--bsms-verify-strict` | (v0.27.0) make BIP-129 Round-1 SIG verification failures fatal; without this flag, verify mismatches emit a stderr NOTICE and proceed with `signature_verified: false` (exit 4 per the `--bsms-round1` row above, v0.85.0); a record whose key is not in the `--blob` wallet, a wallet key with another origin than the signed one and a wallet key without a record are fatal too (exit 1); requires `--bsms-round1` to be meaningful |
| `--decrypt-password <VALUE>` | (v0.33.2) password for an Electrum **BIE1** (user-password) storage-encrypted wallet file. A storage-encrypted Electrum wallet is a single base64 blob (decoded magic `BIE1`), NOT JSON; the toolkit auto-detects it and decrypts it to the wallet JSON (ECIES: PBKDF2-HMAC-SHA512 → secp256k1 key → AES-128-CBC + HMAC-SHA256 + zlib) BEFORE sniff/parse, then imports watch-only as usual. Only consumed when a `BIE1` blob is detected; ignored (with a stderr notice) otherwise. `-` reads it from stdin and `@env:VAR` from the environment (the `--passphrase` rule); any other value is refused (exit 8) unless `--allow-argv-secret` is given. Wrong password → `decryption failed (wrong password or corrupted wallet file)`. Mutually exclusive with the other two `--decrypt-password*` forms. |
| `--decrypt-password-file <PATH>` | (v0.33.2) read the BIE1 decryption password from a file (one trailing newline stripped). `-` reads stdin; a file named `-` is `./-`. |
| `--decrypt-password-stdin` | (v0.33.2) read the BIE1 decryption password from stdin (NULL-byte preserving). Cannot co-exist with any other stdin consumer (`--blob=-`, `--bsms-encryption-token=-`). |
| `--network <mainnet\|testnet\|signet\|regtest>` | the network of the imported wallet; default mainnet (nothing is inferred from the blob). Every key of the blob, and a Coldcard file's stated `chain`, must be of this network: a test blob without `--network` (or with `--network mainnet`) is refused (exit 8, nothing written), so import a testnet, signet or regtest export with that `--network`. A file whose stated network contradicts its own keys is refused whatever `--network` says. An origin coin type that disagrees with its key is refused unless `--allow-coin-type-mismatch` is given. Note: signet shares testnet's address params (`tb1…`); regtest uses `bcrt1…`. |
| `--allow-coin-type-mismatch` | go on when an origin path's coin type (`0h` or `1h`) disagrees with its key or the network: the output is for the run's network, every path is kept as written, and a warning (`warning: network mismatch (coin type) accepted with --allow-coin-type-mismatch: ...`) is printed each time. Without it the run is refused (exit 8). It never passes a key, address or file of the other network |
| `--help` | print help |

### Description

The default mode emits the synthesized engraving card(s) on stdout
— the same byte-shape `mnemonic bundle` produces — separated by
`\n;\n` when a single invocation yields multiple bundles (Bitcoin
Core blobs with `--select-descriptor all` and N ≥ 2 entries). Round-
trip discipline (SPEC §7) runs canonicalize-on-input vs canonicalize-
on-re-emit; if the comparison yields a non-byte-exact / semantic-only
match, a unified diff is printed to stderr.

`--json` mode replaces the engraving-card stdout with a JSON array,
one envelope per emitted bundle. Each envelope carries:

- `bundle` — parse-side summary of the shape `{cosigners: [{fingerprint, path_raw, xpub, has_entropy}], network, threshold}` (v0.26.0 ships this summary; the full toolkit-native `BundleJson` shape is FOLLOWUP `wallet-import-json-envelope-full-bundle`, v0.27+). `bundle.multisig.threshold` is K for a plain k-of-n descriptor (the rule the `mnemonic bundle` card's `# Threshold:` line uses) and `null` for a general policy; a single-key bundle has `multisig: null`. The text summary's two `threshold=` lines print K for a plain descriptor (a 1-of-1 `multi` prints `1`) and `none` otherwise.
- `source_format` — `"bsms"` or `"bitcoin-core"`.
- `roundtrip` — `{byte_exact: bool, semantic_match: bool, diff: Option<String>, status: "ok" | "blocked_no_emitter" | "canonicalize_failed"}`. The `diff` field is `Some(...)` iff `byte_exact == false`; under `--json` the diff lives in the envelope only (stderr is silent).
- `bsms_audit?` — BSMS source only: `{token, signature, first_address, derivation_path, signature_verified: false}`. v0.26.0 preserves these fields verbatim from the Round-2 blob but does not verify the signature (FOLLOWUP `bsms-verify-signatures`). The first address is checked: a record whose first address is not the one of its descriptor is refused (exit 2).
- `source_metadata?` — Bitcoin Core source only: per-entry `active` / `internal` / `range` / `wallet_name` preserved from the input.

### What nobody signed {#mnemonic-import-wallet-unsigned-note}

Nothing in a wallet file proves who made it. Whoever can change the file can put a
key of their own in it, beside the master fingerprint of an honest signer: a
fingerprint is only written there, and proves no key. So `import-wallet` prints
a `note:`, with and without `--json`; the exit code does not change.

For a wallet of several keys it shows the rule, with its keys as `@0`, `@1`, …, and
the first address. Compare the rule, every whole key and the address with every
other signer:

```text
note: nothing in this file proves who made it, and a [fingerprint] proves no key. Compare the rule, every whole key and the address with every other signer before the wallet receives coins: rule <rule>, first address <address>
```

For a wallet of one key it shows the key. Compare it, and the address, with what
your own signing device or seed gives:

```text
note: nothing in this file proves who made it, and a [fingerprint] proves no key. Compare the whole key and the address with what your own signing device or seed gives before the wallet receives coins: key <xpub>, first address <address>
```

The note is not printed for a wallet of one key when you give its seed with `--ms1`
or `--slot @0.phrase=`: the run then derives the key at the path in the file and
stops if it is another key or another master fingerprint. In a wallet of several
keys a seed proves one key only, so the note stays. With `--bsms-round1` another
note stands in its place, since the records sign the keys but not the rule.

A wallet of one key can hold a condition beside the key, such as a wait
(`older`, `after`) or a hash. The note then shows the rule too:

```text
note: nothing in this file proves who made it, and a [fingerprint] proves no key. Compare the rule, the whole key and the address with your own records before the wallet receives coins: rule <rule>, key <xpub>, first address <address>
```

It stays when you give the seed, for the seed does not prove the condition:

```text
note: nothing in this file proves who made it. The seed that you gave proves the key, not the rule. Compare the rule and the address with your own records before the wallet receives coins: rule <rule>, first address <address>
```

From a key with a hardened step after it (`/*h`) no address can be computed. The
note then ends with `. The first address could not be computed here: take it from
your own signing device`.

`bundle --import-json` and `export-wallet --from-import-json` print the same note
(`bundle` not for a wallet of one key with no condition whose seed you give with
`--slot @0.phrase=`).
`bundle --descriptor`, `bundle --descriptor-file` and `export-wallet --descriptor`
print it for a descriptor that holds its own keys: `nothing in this descriptor
proves ...`.

### `--ms1` / `--slot @N.phrase=` seed overlay {#mnemonic-import-wallet-seed-overlay}

By default, `import-wallet` produces a watch-only bundle: each
cosigner carries its blob-declared xpub and origin path but no
entropy. To re-attach secret material to a known cosigner, pass
`--ms1 <ms1-string>` (or `--slot @N.phrase=<BIP-39 phrase>`) at the
positional cosigner-index. The toolkit derives the xpub from the
supplied entropy at the cosigner's declared origin path and asserts
equality against the blob's declared xpub. Mismatch returns exit 1
with stderr `error: import-wallet: cosigner <N>: supplied seed
produces xpub <X> at path <P>; blob declares <Y>. Either the wallet was
made with another BIP-39 passphrase than this run used (import-wallet uses
none), or the seed is not this cosigner's. Keep the cards.`

When the seed has the key but not the master fingerprint that the file states
for it, the run is refused (exit 2) with both fingerprints: correct the one in
the file and import it again. `00000000` states none and is taken.
`bundle --import-json` checks a `--slot @N.phrase=` seed the same way.

The `@env:<VAR>` sentinel (SPEC §3) resolves at clap-parse time via
`std::env::var(VAR)`. Whole-value only — `--ms1 prefix@env:VAR` is
treated as literal text. Missing or unset env-var → exit 32 with
`error: --ms1: env-var VAR referenced by sentinel is not set`.
Pipe entropy via `@env:VAR` sentinel to avoid argv-leak; the
v0.11.0 GUI emits typed values verbatim, so users must type
`@env:VAR` explicitly themselves (per FOLLOWUP
`gui-import-wallet-env-var-secret-channel` v0.12.0+ for
auto-rewriting).

### Exit codes

| Code | Meaning |
|---|---|
| `0` | success (round-trip ok; may emit WARNING for semantic-only match) |
| `1` | `ImportWalletSeedMismatch` — supplied seed does not match blob's declared xpub at the cosigner's origin path; `BsmsMacMismatch`; under `--bsms-verify-strict`, a failed BIP-322 signature, a Round-1 key that is not in the wallet (`BsmsKeyNotInWallet`), or a wallet key with another origin than the signed one or without a record (`BsmsWalletNotAsSigned`) |
| `2` | `ImportWalletAmbiguousFormat`, `ImportWalletFormatMismatch`, `ImportWalletParse`, `ImportWalletXprvForbidden`, a future format (e.g. `BSMS 2.0`, `FutureFormat`), or a BCH-correctable BSMS descriptor `mk1` chunk (the repair is printed as advice; see [auto-fire on decode failure](#auto-fire-on-decode-failure-v0221)) |
| `4` | (v0.85.0) `--bsms-round1` lenient-default mode with any record's `signature_verified: false` (standalone OR combined with `--blob`), or with a Round-1 key that is not in the `--blob` wallet, or a key of that wallet with another origin than the signed one or without a record — report/envelope still printed |
| `8` | network mismatch: a source of one network contradicts the run's network or another source (SPEC_network_rule); nothing was written |
| `32` | `EnvVarMissing` (an `@env:VAR` that is unset), an `@fd:N` that is not open, or a file that cannot be read |
| `64` | an `@env:` reference with an invalid variable name, or another command-line error |
| `101` | `ImportWalletWatchOnlyViolation` — an internal invariant failed (a watch-only path carried private material); report it |

With the environment variable `MNEMONIC_NETWORK_JSON=1`, every `mnemonic` run that exits `8` (any verb) prints one more line, the last on stderr: a JSON object such as `{"kind":"network_mismatch","class":"hard","contradictions":[{"class":"hard","text":"TX-H1","a":{"what":"key @0","network":"test"},"b":{"what":"this run","network":"main"}}]}`, one entry per printed refusal, for a program to read instead of the text (Spec A N10).

### Stderr templates

| Class | Template |
|---|---|
| WARNING (exit 0) | `warning: import-wallet: bsms: 2-line excerpt; full BIP-129 Round-2 carries token + signature + first-address verification fields; accepting reduced form` |
| WARNING (exit 0) | `warning: import-wallet: bsms: signature present but not verified in v0.26.0; see FOLLOWUP \`bsms-verify-signatures\`` |
| WARNING (exit 0) | `warning: import-wallet: roundtrip not byte-exact; semantic equivalent; diff below` (+ unified-diff body on stderr OR in `--json` envelope, never both) |
| WARNING (exit 0) | `warning: import-wallet: sparrow: the file's script is "<file>", but Sparrow sorts multisig keys (BIP-67), so it is read as "<sorted>", the script Sparrow watched; coins may also be on the unsorted "<file>" script. To check the original unsorted descriptor separately, use import-wallet --format descriptor --blob - with that descriptor, preserving key order.` (a supported plain multisig file whose script says `multi(...)`. The bundle uses `sortedmulti`.) |
| ERROR (exit 2) | `error: import-wallet: sparrow: parse error: expected a plain multisig matching scriptType and using every keystore exactly once. For a custom policy, use the original descriptor with --format descriptor.` |
| NOTICE (exit 0) | `notice: import-wallet: bsms: --select-descriptor <X> has no effect; BSMS Round-2 carries a single descriptor` |
| NOTICE (exit 0) | `notice: import-wallet: bitcoin-core: dropped wallet-state fields <fields>: not preserved in bundle output (key-state only)` |
| NOTICE (exit 0) | `notice: import-wallet: electrum: wallet is encrypted (use_encryption=true); importing watch-only material only (encrypted seed/xprv/passphrase/keypairs fields ignored). To see the seed, run 'electrum getseed --offline -w FILE' on this wallet file.` |
| NOTICE (exit 0) | `notice: import-wallet: bsms: BIP-129 encrypted Round-2 envelope decrypted (token width <N> hex chars; MAC verified)` |
| NOTICE (decrypt succeeded; overall exit is 0 or 4 — v0.85.0) | `notice: import-wallet: --bsms-round1: BIP-129 encrypted Round-1 record <i> decrypted (token width <N> hex chars; MAC verified)` (v0.32.1). This NOTICE only reports that the record's ENCRYPTION layer decrypted and MAC-verified; it says nothing about the record's own BIP-322 SIGNATURE. Since v0.85.0, if that signature then fails to verify (lenient mode), the overall invocation exits `4` despite this NOTICE having fired — see the `--bsms-round1` exit-code row above. |
| NOTICE (exit 0) | `notice: import-wallet: electrum: BIE1 user-password storage decrypted` (v0.33.2) |
| NOTICE (exit 0) | `notice: import-wallet: no BIE1 storage-encrypted wallet detected; --decrypt-password* ignored` (v0.33.2; emitted when a `--decrypt-password*` flag is supplied for a non-encrypted wallet) |
| Error (exit 1) | `error: import-wallet: bsms: BIP-129 MAC verification failed (token width <N> hex chars; wrong token or tampered ciphertext)` |
| Error (exit 2) | `error: import-wallet: electrum: this wallet is encrypted with a hardware-device key (BIE2 / XPUB_PASSWORD); it cannot be decrypted from a password…` (v0.33.2) |
| Error (exit 1) | `error: import-wallet: electrum: decryption failed (wrong password or corrupted wallet file)` (v0.33.2), when the BIE1 HMAC does not verify: the password is proven wrong (or the file altered), as with a BSMS MAC |
| Error (exit 2) | the same message, when the HMAC verified but the AES decryption that follows failed: the file is damaged, not the password wrong |
| Error (exit 2) | `error: import-wallet: electrum: BIE1 storage-encrypted wallet detected; supply the wallet password via --decrypt-password, --decrypt-password-file, or --decrypt-password-stdin` (v0.33.2) |
| Error (exit 2) | `error: import-wallet: could not detect format; supply --format <bsms\|bitcoin-core>` |
| Error (exit 2) | `error: import-wallet: --format <X> supplied but blob looks like <Y>` |
| Error (exit 32) | `error: <flag>: env-var <VAR> referenced by sentinel is not set` |
| Error (exit 2) | `error: import-wallet: <format>: parse error: <detail>` |
| Error (exit 2) | `error: import-wallet: bsms: the record says the wallet's first address is "<D>", but its descriptor gives <C>. One of the two was changed or damaged, so nothing was made. Ask the coordinator for the record again, and compare its first address with what the other signers see` |
| Error (exit 2) | `error: import-wallet: coldcard: the file says the wallet's first address is <D>, but its key gives <C>. One of the two was changed or damaged, so nothing was made. Export the file from the Coldcard again, and compare its first address with what the device shows` |
| Error (exit 2) | `error: import-wallet: bitcoin-core: xprv-bearing descriptor refused; re-run \`bitcoin-cli listdescriptors\` without \`true\` to get xpub-only output` |
| Error (exit 2) | `error: future format: bsms: version "<V>"; toolkit supports "1.0"` |
| Error (exit 1) | `error: import-wallet: cosigner <N>: supplied seed produces xpub <X> at path <P>; blob declares <Y>. Either the wallet was made with another BIP-39 passphrase than this run used (import-wallet uses none), or the seed is not this cosigner's. Keep the cards.` |

A BSMS record states the wallet's first address (BIP-129). `import-wallet`
derives it from the descriptor and refuses the record when the two differ.
With path restrictions it is the first address of the first restriction
(`/1/*,/0/*`: the address at `/1/0`).

A Coldcard single-signature export states a first address too (`first`, the
receive address at `/0/0`). `import-wallet` derives it from the key and refuses
the file when the two differ (exit 2).

### Worked example — BSMS Round-2 decaying-multisig import

The kickoff seed-case for v0.26.0: a BSMS Round-2 2-line excerpt
emitted by a coordinator for a `wsh(thresh(...))` decaying-multisig
descriptor (flagship use case per SPEC §10.1).

```sh
cat > /tmp/decay-32768.bsms <<'EOF'
BSMS 1.0
wsh(thresh(2,pk([73c5da0a/48h/0h/0h/2h]xpub6E.../<0;1>/*),s:pk([4e1f...]xpub6F.../<0;1>/*),sln:older(32768)))#abcdefgh
EOF
mnemonic import-wallet --blob /tmp/decay-32768.bsms
```

Stdout (the synthesized engraving cards; the bundle is watch-only,
so the `ms1` line is the watch-only sentinel `""`):

```text
ms1: ""
mk1[0]: mk10... (cosigner @0 origin [73c5da0a/48h/0h/0h/2h])
mk1[1]: mk10... (cosigner @1 origin [4e1f.../...])
md1: md10... (decaying-multisig descriptor)
```

Stderr:

```text
warning: import-wallet: bsms: 2-line excerpt; full BIP-129 Round-2 carries token + signature + first-address verification fields; accepting reduced form
```

Exit code: `0`. Append `--ms1 <ms1-string>` (or `--slot
@0.phrase=...`) to attach entropy to cosigner @0; the toolkit will
derive the xpub at the declared origin path and assert match
against the blob's xpub.

### Worked example — Bitcoin Core `listdescriptors` split import

Bitcoin Core emits `listdescriptors` output as **two separate
descriptor entries** for the canonical receive/change pair — `.../0/*`
(`"internal": false`) and `.../1/*` (`"internal": true`) — never a
combined `<0;1>/*` multipath (multipath is import-only for Core). The
toolkit **auto-recombines** this same-key pair into **one** `<0;1>/*`
multipath bundle at parse time, so a standard split export imports
directly and yields a single merged bundle (not one-per-entry):

```sh
bitcoin-cli listdescriptors > /tmp/core-export.json
mnemonic import-wallet --blob /tmp/core-export.json --format bitcoin-core --json
```

Stdout — one merged envelope (`[...]` collapsed for brevity). The
merged descriptor carries the `<0;1>/*` multipath use-site and a freshly
recomputed BIP-380 checksum; its `source_metadata.internal` is `null`
("both chains"), so the single bundle satisfies both
`--select-descriptor active-receive` and `active-change`:

```json
[
  {
    "bundle": {
      "cosigners": [{"fingerprint": "73c5da0a", "path_raw": "[73c5da0a/84h/0h/0h]", "xpub": "xpub6CatWdi...", "has_entropy": false}],
      "descriptor": "wpkh([73c5da0a/84h/0h/0h]xpub6CatWdi.../<0;1>/*)#........",
      "network": "mainnet",
      "threshold": null
    },
    "source_format": "bitcoin-core",
    "source_metadata": {"wallet_name": "mywallet", "active": true, "internal": null, "range": [0, 999]},
    "roundtrip": {"byte_exact": false, "semantic_match": true, "diff": "...", "status": "ok"}
  }
]
```

A receive/change-*shaped* pair whose keys or origins differ is **not**
merged — it is refused (exit 2) with a distinct-key message, since
distinct keys are different wallets. A same-key pair whose script
bodies differ (e.g. `wsh(pk(…/0/*))` + `wsh(pkh(…/1/*))`) is not
merged either; its first entry gets the fixed-step refusal (exit 2).
Stderr is silent under `--json`
(the diff lives in the envelope).
Re-run without `--json` to get the human-readable engraving card
on stdout + the round-trip status on stderr.

### Refusals

| Trigger | Refusal |
|---|---|
| Bitcoin Core blob contains `xprv` | exit 2 — see `xprv-bearing descriptor refused` stderr template above |
| Cosigner in `ParsedImport.cosigners` carries entropy post-parse | exit 2 — `error: import-wallet: cosigner <N> has entropy populated post-parse; watch-only invariant violated (internal bug)` |
| BSMS line 1 is not `BSMS 1.0` | exit 2 `ImportWalletParse` |
| BSMS version > 1.0 (e.g., `BSMS 2.0`) | exit 2 via existing `FutureFormat` From-impl |
| Sniff finds no match AND no `--format` supplied | exit 2 — see `could not detect format` stderr template |
| Sniff finds positive match for format X AND `--format Y` supplied | exit 2 — see `--format X supplied but blob looks like Y` template |
| Auto-detect ambiguity (≥2 parsers' sniff return true) | exit 2 — `blob matches multiple format heuristics; supply --format <X>` |
| Supplied `--ms1` derives a different xpub than declared at cosigner's path | exit 1 `ImportWalletSeedMismatch` (see template above) |
| `@env:VAR` sentinel references unset env-var | exit 32 `EnvVarMissing` (see template above) |
| Invalid env-var name (e.g., `@env:1FOO`, `@env:`) | exit 64 `EnvVarMissing` with stderr `invalid env-var name '<VARNAME>'` |
| `@fd:N` names a descriptor that was not open | exit 32 (see [`@fd:N`](#fd-values)) |
| Descriptor's key placeholder use-site path ends in a fixed step (`/0/*`, `/0h/*`) | exit 2 `ImportWalletParse` — message names the offending residue and the multipath remedy; see [Non-representable use-site steps](#non-representable-use-site-steps). The BIP-388 `/**` shorthand is **accepted** (expanded to `/<0;1>/*`), not refused. Bitcoin Core's separate receive/change entries are **auto-recombined** into one `/<0;1>/*` bundle before this check, so a standard split export imports cleanly; a lone fixed-step entry with no receive/change partner still rejects — see [foreign wallet formats](#foreign-wallet-formats) |
| Descriptor's key placeholder multipath repeats a value (`<0;0>`, `<0;1;0>`) | exit 2 `ImportWalletParse` — the `bundle` text after the format's parse-error prefix (``import-wallet: descriptor: parse error: @0 multipath `<0;0>` repeats the value 0; …``); see [Non-representable use-site steps](#non-representable-use-site-steps) |
| Bitcoin Core receive/change-shaped pair whose keys/origins differ | exit 2 `ImportWalletParse` — not merged (distinct keys are different wallets); see [foreign wallet formats](#foreign-wallet-formats) |
| Bitcoin Core same-key receive/change pair whose script bodies differ (e.g. `wsh(pk(…/0/*))` + `wsh(pkh(…/1/*))`) | exit 2 `ImportWalletParse` — not merged; the first entry gets the fixed-step refusal above |
| Coldcard generic JSON: `account` present but not a non-negative JSON integer (`"5"`, `-1`, `1.5`, `null`) | exit 2 `ImportWalletParse` — ``import-wallet: coldcard: parse error: `account` must be a non-negative integer, got <value>`` |
| Coldcard generic JSON: `xfp` holds a character that is not a hex digit | exit 2 `ImportWalletParse` — ``import-wallet: coldcard: parse error: `xfp` must contain only hex digits`` |
| Coldcard generic JSON: no `bip44`/`bip49`/`bip84`/`bip86` block and a depth-0 (master) top-level `xpub` | exit 2 `ImportWalletParse` — ``import-wallet: coldcard: parse error: top-level `xpub` is a depth-0 master xpub, not an account xpub; no bip44/bip49/bip84/bip86 block to import`` |

### Advisories

`import-wallet` warns of a wallet that is not safe to use with the lines of
[`mnemonic bundle`](#mnemonic-bundle): `sigless-branch`, `repeated-keys` and
`mixed-timelock`.

Bitcoin Core and Specter write a `#checksum` after a descriptor. A file of theirs
without one is read, with `note: import-wallet: bitcoin-core: a descriptor in this
file has no #checksum, and Bitcoin Core writes one, so it is not as Bitcoin Core
wrote it: a wrong character is not noticed here. ...`. Compare the first addresses
with those that the program shows.

The `--ms1` / `--slot @N.phrase=` overlay flags carry secret material;
an inline value on argv is refused unless `--allow-argv-secret` is given,
so pass entropy via the `@env:VAR` sentinel;
the v0.11.0 GUI emits typed values verbatim, so users must type
`@env:VAR` explicitly themselves (per FOLLOWUP
`gui-import-wallet-env-var-secret-channel` v0.12.0+ for
auto-rewriting).
Re-emitted Bitcoin Core blobs DROP `timestamp` / `next` / `next_index`
fields (wallet-state, not key-state); the dropped-fields NOTICE
template above fires when input carries any of these. BSMS Round-2
re-emission via `mnemonic export-wallet --format bsms` is FOLLOWUP
`wallet-export-bsms-emitter` (blocks the BSMS bundle round-trip
discipline; `--json` envelope reports `status: "blocked_no_emitter"`
in the interim).

### What's NOT supported

A file of a format that `--format` does not list. See [foreign wallet
formats](#foreign-wallet-formats) for what each format covers and what it
leaves out.

---

## `mnemonic derive-child`

BIP-85 deterministic child entropy. Six in-scope applications:
`bip39`, `hd-seed`, `xprv`, `hex`, `password-base64`, `password-base85`,
plus `dice` (BIP-85 v1.3.0).

### Synopsis

```sh
mnemonic derive-child --from <FROM> --application <APP> --length <LEN> --index <INDEX> [OPTIONS]
```

### Flags

| Flag | Purpose |
|---|---|
| `--from <FROM>` | `xprv=<value>`, or a seed as `phrase=`, `entropy=`, `ms1=` or `seedqr=` (with `--passphrase` + `--language`); `=-` reads the value from stdin and `=@env:VAR` from a variable. An `ms1` card in another language than English, with `--application bip39`, needs `--language`: it says which language the child phrase is in. `entropy=`, and an `ms1` card that names no language, are read as English words; another `--language` beside them is refused (exit 64 and exit 2), and the refusal names the way for each case. A non-master xprv/tprv (depth ≠ 0, e.g. an account-level key) is refused (exit 2) |
| `--application <APPLICATION>` | `bip39` / `hd-seed` / `xprv` / `hex` / `password-base64` / `password-base85` / `dice` |
| `--length <LENGTH>` | application-specific size; pass `0` for `hd-seed` and `xprv` |
| `--index <INDEX>` | hardened child index (`0..2^31`) |
| `--network <NETWORK>` | for `hd-seed` / `xprv` apps; defaults to mainnet |
| `--language <LANGUAGE>` | language of the child phrase of `--application bip39` (BIP-39 wordlist and BIP-85 language code), and of the words of `--from phrase=`; English when left out. For a child in another language than the seed see [A child phrase in another language](#a-child-phrase-in-another-language) |
| `--passphrase <PASSPHRASE>` | BIP-39 passphrase, for a seed; not for `--from xprv=` |
| `--passphrase-stdin` | read `--passphrase` from stdin (raw, NULL-byte preserving); single stdin per invocation |
| `--passphrase-exact` | use the passphrase exactly as given, a space at an end included; without it such a passphrase is refused (exit 8). A passphrase outside 1 to 100 printable ASCII characters is refused with or without it |
| `--dice-sides <DICE_SIDES>` | required for `--application dice`; range `2..=2^31-1`. Refused with another application (exit 64) |
| `--help` | print help |

### Worked example

See [Deterministic child secrets via BIP-85](#deterministic-child-secrets-via-bip-85).

---

## `mnemonic electrum-decrypt`

Decrypt an Electrum **field-encrypted** secret (a base64 `iv ‖
aes-256-cbc(plaintext + PKCS7)` blob, key = `sha256d(password)` per
Electrum's `_hash_password` version 1) and emit the recovered plaintext —
an Electrum-native seed phrase or a BIP-32 xprv (the keystore type
determines which; the wire carries no discriminator, so the output is
emitted opaquely). Surfaces the `electrum_crypto::decrypt_field` library
primitive (cross-impl-validated against the Python `cryptography` backend).

### Synopsis

```sh
mnemonic electrum-decrypt --ciphertext <VALUE|-> (--decrypt-password <VAL> | --decrypt-password-file <PATH> | --decrypt-password-stdin) [--json-out <PATH>]
```

### Flags

| Flag | Purpose |
|---|---|
| `--ciphertext <VALUE\|->` | the Electrum field-encrypted secret as base64; `-` reads from stdin. NOT secret (it is ciphertext) — no argv advisory |
| `--decrypt-password <VALUE>` | decryption password; `-` reads stdin, `@env:VAR` the environment (the `--passphrase` rule); any other value is refused at exit 8 before parsing (see [argv refusal](#argv-refusal)); only `--allow-argv-secret` admits it, with an argv-leakage advisory. Exactly one password form is required |
| `--decrypt-password-file <PATH>` | read the password from a file (single trailing newline stripped). `-` reads stdin; a file named `-` is `./-`. |
| `--decrypt-password-stdin` | read the password from stdin (raw, NULL-byte preserving); single stdin per invocation (mutually exclusive with `--ciphertext -`) |
| `--json-out <PATH>` | emit a JSON envelope (`{schema_version, operation, plaintext}`; no password echo) instead of plain text on stdout. On Unix the file is written owner-only (mode 0600), an existing file's mode included. Replacing an existing file prints `mnemonic: replaced <PATH>` (the path as a shell word) on stderr. A PATH that is a symbolic link to a file, or to nothing, is refused (exit 32), and the file behind it stays as it was. A PATH that is the `--decrypt-password-file` file (the same path, a symlink or a hard link) is refused with exit 8 before anything is read or written (on Windows: the same path or a symlink). |
| `--help` | print help |

The three password forms are mutually exclusive and exactly one is
required (clap arg-group; missing/multiple → exit 64). A wrong password
(or corrupted ciphertext) surfaces as `electrum-decrypt: decryption failed
(wrong password or corrupted ciphertext)` (exit 2) — Format A field
encryption carries no MAC, so the two underlying failure modes (PKCS7
unpad refusal / non-UTF-8 result) are reported uniformly, and with no
authentication tag a wrong password cannot be told apart from damaged
ciphertext: the code is `2`, not the `1` that a failed MAC or HMAC gives
(`import-wallet`'s BSMS and BIE1 paths, a BIP-38 address hash). The recovered
plaintext on stdout is private key material and emits the
output-class advisory.

### Worked example

```sh
mnemonic electrum-decrypt \
  --ciphertext ABEiM0RVZneImaq7zN3u/zY0181f7qAY/NWiVQFLdHE= \
  --decrypt-password-stdin <<<'test-password'
# → hello world
```

For a whole-file-encrypted Electrum wallet (Format B), see
[§Foreign formats](../45-foreign-formats.md) — that path is
`import-wallet`, not `electrum-decrypt`.

---

## `mnemonic final-word`

Given an N-1 word BIP-39 partial phrase, emit the lexicographically
sorted set of wordlist entries that, when appended as the Nth word,
yield a phrase with a valid BIP-39 checksum. Output set size is a
function of N alone: 128 for N=12, 64 for N=15, 32 for N=18, 16 for
N=21, 8 for N=24.

Use cases include paper-backup recovery (a smudged last word), manual
seed generation (find the words that complete the checksum of a
hand-rolled partial; pick one of them by chance), and phrase-typo verification (look up whether
your last word appears in the candidate set for the first N-1 you've
written down).

### Synopsis

```sh
mnemonic final-word --from <phrase=<value-or-->> [--language <LANGUAGE>] [--json-out <PATH>]
```

### Flags

| Flag | Purpose |
|---|---|
| `--from <phrase=<value-or-->>` | partial phrase as `phrase=-` to read from stdin (or `phrase=@env:VAR`); the inline `phrase=<N-1 words>` form is refused at exit 8 before parsing (see [argv refusal](#argv-refusal)); only `--allow-argv-secret` admits it, with an argv-leakage advisory |
| `--language <LANGUAGE>` | BIP-39 wordlist; one of `english` / `simplifiedchinese` (or `simplified-chinese`) / `traditionalchinese` (or `traditional-chinese`) / `czech` / `french` / `italian` / `japanese` / `korean` / `portuguese` / `spanish` (default `english`) |
| `--json-out <PATH>` | side-effect: write a versioned JSON envelope to `<PATH>` in addition to the plain candidate list on stdout. On Unix the file is written owner-only (mode 0600), an existing file's mode included. Replacing an existing file prints `mnemonic: replaced <PATH>` (the path as a shell word) on stderr. A PATH that is a symbolic link to a file, or to nothing, is refused (exit 32), and the file behind it stays as it was. |
| `--help` | print help |

### Worked example

```sh
echo "abandon abandon abandon abandon abandon abandon abandon abandon \
abandon abandon abandon abandon abandon abandon abandon abandon \
abandon abandon abandon abandon abandon abandon abandon" |
  mnemonic final-word --from phrase=- --language english
```

For your own words, leave out the `echo` line and the `|`: the command then asks
for them. Type them, press Enter, then Ctrl-D (on Windows, Ctrl-Z then Enter).
Words in the command itself stay in your shell's history.

Stdout: 8 sorted candidate words, one per line — including `art` (the
canonical zero-entropy 24-word vector). For N=12 partial input
(`abandon × 11`), the output is 128 lines including `about` (the
canonical Trezor zero-entropy 12-word vector).

### JSON output

```json
{
  "schema_version": "1",
  "language": "english",
  "partial_word_count": 11,
  "target_word_count": 12,
  "candidate_count": 128,
  "candidates": ["abandon", "ability", "above", "..."]
}
```

Field order is part of the schema (SHA-pinned in
`tests/cli_final_word_json.rs`). `candidates` is lexicographically
sorted; `candidate_count == candidates.len()`. The plain stdout output
is emitted in parallel (the JSON file is a side-effect, not a
stdout-replacement).

### Refusals

| Trigger | Refusal |
|---|---|
| Partial word count not in `{11, 14, 17, 20, 23}` | `final-word: got K words; expected one of [11, 14, 17, 20, 23] ...` |
| Empty partial (0 words after `split_whitespace`) | `final-word: empty partial phrase; need 11/14/17/20/23 words ...` |
| Unknown word | `final-word: unknown BIP-39 word: word number N is not in the selected wordlist (counted from 1; check spelling, case, stray punctuation, invisible characters and the wordlist language)` |
| `--from` variant other than `phrase=` | `final-word --from only accepts phrase=<value> or phrase=-` |

### Advisories

| Trigger | Stderr advisory |
|---|---|
| Inline `--from phrase=<value>` **with `--allow-argv-secret`** (without it the value is refused at exit 8 before parsing; see [argv refusal](#argv-refusal)) | `warning: secret material on argv (--from phrase=) — pipe via --from phrase=- to avoid /proc/$PID/cmdline exposure` |
| Stdout is a TTY AND candidate set non-empty | `warning: candidate list is secret material — pairing the partial phrase with any candidate yields a valid seed phrase; do not paste this output into untrusted tools` |

---

## `mnemonic seed-xor`

Coldcard-compatible BIP-39 ↔ BIP-39 all-or-nothing XOR-based seed splitter.
Two sub-subcommands: `split` (master phrase → N BIP-39 shares) and `combine`
(N shares → master phrase). NOT a threshold scheme — ALL N shares are
required to reconstruct (for K-of-N use [`mnemonic slip39`](#mnemonic-slip39)).

**Coldcard interop:** native at 12/18/24-word sizes (per Coldcard
`shared/xor_seed.py` accepting entropy lengths 16/24/32 bytes). 15/21-word
sizes are toolkit-only extensions; Coldcard hardware cannot round-trip
those two sizes.

**Keep the passphrase separately.** Seed XOR restores the seed words. If you used a BIP-39 passphrase, you also need that exact passphrase to recover the same wallet. Verify the recovered wallet before relying on the shares. `split` and `combine` say so on stderr: `note: these shares do not contain a BIP-39 passphrase. If you used one, back it up separately and check the recovered wallet.`

**Security caveat:** Seed XOR has no authentication tag. Substitution of
a wrong-but-valid-BIP-39 share is mathematically undetectable — the
recovered phrase will validate but derive the wrong wallet. Verify the
recovered wallet's expected derived address before trusting.

**Mark each share.** Nothing in a share says that it is one, how many there are,
or which wallet they make: each is an ordinary phrase, and any number of them
combine to a valid phrase. Write "1 of 3" (its number and the count) on each, and
keep the wallet's master fingerprint or first address beside them. If a share is
missing and you do not know it, the others open another, empty wallet, and no
program can notice it.

### Synopsis

```sh
mnemonic seed-xor split   --from <phrase|entropy|ms1|seedqr=<value-or-->> --shares <N> [OPTIONS]
mnemonic seed-xor combine --share <phrase=<value-or-->> ... --shares <N> [OPTIONS]
```

### `seed-xor split` flags

| Flag | Purpose |
|---|---|
| `--from <phrase\|entropy\|ms1\|seedqr=<value-or-->>` | the seed to split, in any of the four forms; `=-` reads the value from stdin and `=@env:VAR` from a variable. The shares are always phrases, in the language of an `ms1` card that states one. An inline `phrase=`, `entropy=` or `seedqr=` is refused at exit 8 before parsing (see [argv refusal](#argv-refusal)); only `--allow-argv-secret` admits it, with an argv-leakage advisory |
| `--shares <N>` | number of shares to emit; must be >= 2 |
| `--language <LANGUAGE>` | BIP-39 wordlist: `english` (default) / `simplifiedchinese` (or `simplified-chinese`) / `traditionalchinese` (or `traditional-chinese`) / `czech` / `french` / `italian` / `japanese` / `korean` / `portuguese` / `spanish` |
| `--deterministic-from-master` | use Coldcard's SHA256d-deterministic share generation instead of OS CSPRNG; required for byte-equal Coldcard hardware interop |
| `--json-out <PATH>` | side-effect: write versioned JSON envelope to PATH (does NOT replace stdout): a new file, owner-only; an existing path is refused (exit 32, for regular files: `the --json-out file already exists; refusing to overwrite it (name a new file, or remove the old one first)`), and nothing is written. |
| `--help` | print help |

### `seed-xor combine` flags

| Flag | Purpose |
|---|---|
| `--share <phrase=<value-or-->>` | share phrase; repeating; at most ONE may be `phrase=-` (single stdin per invocation); use `phrase=@env:VAR` for each further share. An inline `phrase=<value>` on argv is refused unless `--allow-argv-secret` is given |
| `--shares <N>` | asserted share count; MUST equal the number of `--share` flags (hard refusal on mismatch — catches cardinality omissions, NOT substitution) |
| `--language <LANGUAGE>` | BIP-39 wordlist of inputs + output (default `english`) |
| `--json-out <PATH>` | side-effect: write versioned JSON envelope. On Unix the file is written owner-only (mode 0600), an existing file's mode included. Replacing an existing file prints `mnemonic: replaced <PATH>` (the path as a shell word) on stderr. A PATH that is a symbolic link to a file, or to nothing, is refused (exit 32), and the file behind it stays as it was. |
| `--help` | print help |

### Worked example

```sh
# Split a 24-word seed into 3 shares (deterministic, Coldcard-interop)
echo "abandon abandon abandon abandon abandon abandon abandon abandon \
abandon abandon abandon abandon abandon abandon abandon abandon \
abandon abandon abandon abandon abandon abandon abandon art" |
  mnemonic seed-xor split --from phrase=- --shares 3 --deterministic-from-master
```

For your own phrase, leave out the `echo` line and the `|`: the command then asks
for the phrase. Type it, press Enter, then Ctrl-D (on Windows, Ctrl-Z then Enter).
A phrase in the command itself stays in your shell's history.

Stdout: 3 lines, each a 24-word BIP-39 phrase. Reverse via:

```sh
mnemonic seed-xor combine \
  --share "phrase=<share-1>" \
  --share "phrase=<share-2>" \
  --share "phrase=<share-3>" \
  --shares 3
```

> **Shares on the command line.** The inline `--share "phrase=<share-N>"` form above is shown for brevity and is refused unless `--allow-argv-secret` is given. Pass the first share as `--share phrase=-` (stdin) and every further share as `--share phrase=@env:VAR`.

Stdout: the original 24-word phrase recovered.

### JSON output

`--json-out <PATH>` writes a versioned envelope. Schema `v1`. `split`
shape:

```json
{
  "schema_version": "1",
  "operation": "split",
  "language": "english",
  "word_count": 12,
  "share_count": 3,
  "deterministic": false,
  "shares": ["phrase-1 ...", "phrase-2 ...", "phrase-3 ..."]
}
```

`combine` shape:

```json
{
  "schema_version": "1",
  "operation": "combine",
  "language": "english",
  "word_count": 12,
  "share_count": 3,
  "phrase": "reconstructed phrase ..."
}
```

Field order is part of the schema (SHA-pinned in
`tests/cli_seed_xor_json.rs`).

### Refusals

| Trigger | Refusal |
|---|---|
| `split --from` phrase word-count not in {12,15,18,21,24} | `seed-xor split: phrase must be 12/15/18/21/24 words; got K` |
| `split --shares` < 2 | `seed-xor split: --shares must be >= 2; got N` |
| `combine --shares` < 2 | `seed-xor combine: --shares must be >= 2; got N` |
| `combine --share` count mismatch vs `--shares` | `seed-xor combine: --shares N requires exactly N --share arguments; got K --share values for --shares N` |
| `combine` mixed-length shares | `seed-xor combine: all shares must be the same word count; got mix of {K1, K2, ...}` |
| `combine` two equal shares | `seed-xor combine: share number I and share number J are the same phrase, and two equal shares cancel out. Give each of the N different shares once` (exit 2). Where the result is the all-zero test phrase (`abandon … about`) this is a warning instead: that phrase splits into two equal shares and belongs to no real wallet |
| `combine` share number I has BIP-39 checksum failure | `seed-xor combine: share number I has invalid BIP-39 checksum (...)` |
| `combine` unknown word in share number I | `seed-xor combine: share number I: unknown BIP-39 word: word number N is not in the selected wordlist (counted from 1; ...)` |
| `split --from` variant other than `phrase=`, `entropy=`, `ms1=` or `seedqr=` | ``seed-xor split: --from only accepts phrase=, entropy=, ms1= or seedqr= (`-` reads the value from stdin, `@env:VAR` from a variable); got <node>=`` |
| `combine --share` variant other than `phrase=` | `seed-xor only accepts phrase=<value> or phrase=-` |
| Two or more `--share phrase=-` (multi-stdin) | `seed-xor combine: at most one --share value may be \`-\` (single stdin per invocation)` |

`--shares` below 2 (either verb) and a `combine --shares` that does not
match the number of `--share` flags are usage errors (exit `64`), judged
from the command line before any phrase or share is read, so the code
does not depend on the input. A phrase or share that does not decode is
exit `2`.

### Advisories

| Trigger | Stderr advisory |
|---|---|
| Inline `--from phrase=<v>` OR inline `--share phrase=<v>`, **with `--allow-argv-secret`** (without it the value is refused at exit 8 before parsing; see [argv refusal](#argv-refusal)) | `warning: secret material on argv (--from phrase= OR --share phrase=) — pipe via phrase=- to avoid /proc/$PID/cmdline exposure` (per-occurrence) |
| `split` AND stdout is a TTY | `warning: Seed XOR shares on stdout — each of the N=<n> lines is independently a complete BIP-39 phrase; ALL N shares are required to reconstruct the master; distribute them to N separate locations; do not paste this output into a single untrusted tool. Substitution of a wrong-but-valid-BIP-39 share is undetectable by Seed XOR — verify the recovered wallet's derived address before trusting it.` |
| `split`, always | `note: mark each share with its number and the count ("1 of 3"), and keep the wallet's master fingerprint or first address beside them. If a share is missing, the others still combine to a valid phrase, but of another wallet, and no program can notice it.` |
| `combine` AND stdout is a TTY | `warning: combined phrase is secret material — Seed XOR has no authentication tag; verify the recovered wallet's expected derived address before trusting; if a share is missing, or was substituted with a wrong-but-valid one, the result will validate but derive the wrong wallet` |
| `split --deterministic-from-master` with 15/21-word input | `warning: --deterministic-from-master with 15-word input is toolkit-only — Coldcard's xor_seed.py natively supports 12/18/24 only; resulting shares will NOT round-trip a Coldcard device. For Coldcard interop, use 12/18/24-word input.` |

---

## `mnemonic slip39`

Check the spelling and capitalization before changing the wordlist language. English BIP-39 words and SLIP-39 share words are lowercase. A BIP-39 language choice does not change the SLIP-39 wordlist. Preserve the exact case of any passphrase.

SLIP-39\index{SLIP-39} (Trezor's `SLIP-0039`) is the K-of-N threshold
share-splitting standard for cryptocurrency seeds. Two sub-subcommands:
`split` (master secret → groups × members of SLIP-39 mnemonic shares)
and `combine` (exactly K shares → master secret). Unlike the all-N XOR
scheme in [`seed-xor`](#mnemonic-seed-xor), this IS a true threshold
scheme — any K-of-N subset of shares reconstructs.

The shares of a phrase hold its **entropy**. A Trezor or another SLIP-39 wallet
reads the shared bytes as the seed itself, so it accepts these shares and opens **another**,
empty wallet; the other way round, `combine --to phrase` on a
Trezor's shares prints the phrase of a different wallet. Use this command to get
back a phrase that it split itself, with the same `--language` and the same `--passphrase` as at the split: the shares hold
neither, and another one prints another wallet's phrase without an error. A warning says so in both directions.

Shares are SLIP-39 mnemonics (NOT BIP-39 — different 1024-word
wordlist, longer length, RS1024 checksum). Toolkit shares are
bit-identical to Trezor SLIP-0039 reference shares; cross-impl
verification recipe in [Trezor interop](#trezor-interop) below.

### Concept signposts

- **Master secret** — the BIP-39 phrase or raw entropy that `split`
  consumes / `combine` recovers. Sizes: 16/20/24/28/32 bytes
  (12/15/18/21/24 BIP-39 words).
- **Share**\index{SLIP-39 share} — a single SLIP-39 mnemonic produced
  by `split`. Each share is independently secret material; substitution
  with a wrong-but-valid share is undetectable until the digest check
  at `combine` (refusal row 11 in the table below).
- **Group / member** — a group is a partition of shares; a member is
  one share within a group.
- **Group threshold (`G`)**\index{group threshold} — how many groups
  must contribute ≥ their member threshold of shares to reconstruct.
- **Member threshold (`T`)**\index{member threshold} — per-group: how
  many of that group's `N` shares must combine to reconstruct that
  group's secret.
- **Identifier** — random 15-bit per-secret tag shared across all
  shares of one split; mismatch on `combine` → refusal row 7.
- **Iteration exponent (`E`)** — PBKDF2 cost; iterations = 10000 ×
  2^E. Trezor default E=1 (20000 iters); E ≥ 5 emits a perf advisory.
- **Passphrase** — SLIP-39 passphrase (NOT the BIP-39 passphrase);
  empty string is the SLIP-39 default.
- **Extendable bit** — 1-bit flag controlling whether the identifier
  participates in the PBKDF2 salt. Toolkit emits the extendable form;
  `combine` accepts both (refusal row 22 catches mixed shares).

### Synopsis

```sh
mnemonic slip39 split   --from <phrase|entropy|ms1|seedqr=<value-or-->> --group-threshold G --group N,T [--group N,T]... [OPTIONS]
mnemonic slip39 combine --share <slip39-mnemonic-or-> ... [OPTIONS]
```

### `slip39 split` flags

| Flag | Purpose |
|---|---|
| `--from <phrase\|entropy\|ms1\|seedqr=<value-or-->>` | the seed to split, in any of the four forms; `=-` reads the value from stdin and `=@env:VAR` from a variable |
| `--passphrase <P>` | SLIP-39 passphrase (NOT the BIP-39 mnemonic-extension passphrase); `-` reads stdin, `@env:VAR` the environment |
| `--passphrase-stdin` | read `--passphrase` from stdin (single stdin per invocation) |
| `--passphrase-exact` | use the passphrase exactly as given, a space at an end included (`combine` then needs the same flag); without it such a passphrase is refused (exit 8). A passphrase outside 1 to 100 printable ASCII characters is refused with or without it |
| `--group-threshold <G>` | groups required to reconstruct (1 ≤ G ≤ group count) |
| `--group <N,T>` | repeating group spec (`<member_count>,<member_threshold>`); position in argv = SLIP-39 `group_idx` |
| `--iteration-exponent <E>` | PBKDF2 cost; iterations = 10000 · 2^E (range 0..=15, default 0); E ≥ 5 emits a perf advisory |
| `--language <LANGUAGE>` | BIP-39 wordlist of input phrase; ignored for `entropy=` inputs |
| `--json-out <PATH>` | side-effect: write versioned JSON envelope to `<PATH>` (in addition to plain-stdout shares): a new file, owner-only; an existing path is refused (exit 32, for regular files: `the --json-out file already exists; refusing to overwrite it (name a new file, or remove the old one first)`), and nothing is written. |
| `--help` | print help |

### `slip39 combine` flags

| Flag | Purpose |
|---|---|
| `--share <slip39-mnemonic-or->` | repeating share input; at most ONE may be `-` (stdin); use `@env:VAR` for each further share. An inline share on argv is refused unless `--allow-argv-secret` is given |
| `--passphrase <P>` | SLIP-39 passphrase used at split time; `-` reads stdin, `@env:VAR` the environment. One with a character outside printable ASCII (32-126), which SLIP-39 does not allow, is used all the same, with a warning on stderr after a successful combine |
| `--passphrase-stdin` | read `--passphrase` from stdin (incompatible with any `--share -`) |
| `--passphrase-exact` | use the passphrase exactly as given; without it spaces, tabs and a byte-order mark at its ends are removed, with a note (see [How `--passphrase` is read](#how---passphrase-is-read-every-subcommand)) |
| `--to <entropy\|phrase>` | output shape (default `entropy`); `phrase` emits a BIP-39 mnemonic per `--language` |
| `--language <LANGUAGE>` | BIP-39 wordlist for `--to phrase`; ignored for `--to entropy` |
| `--json-out <PATH>` | side-effect: write versioned JSON envelope to `<PATH>` (in addition to plain-stdout secret). On Unix the file is written owner-only (mode 0600), an existing file's mode included. Replacing an existing file prints `mnemonic: replaced <PATH>` (the path as a shell word) on stderr. A PATH that is a symbolic link to a file, or to nothing, is refused (exit 32), and the file behind it stays as it was. |
| `--help` | print help |

### Worked examples

The four examples below build progressively from the simplest case to
a realistic multi-group setup. All use the canonical zero-entropy
24-word master `abandon × 23 + art` (matching the
[`seed-xor` chapter's](#mnemonic-seed-xor) precedent for reader
recognition); share text is shown as `<share-N>` placeholders because
`split` is CSPRNG-driven (run the commands locally to see actual
share text).

#### Example 1 — smallest legal 2-of-2 single group, no passphrase

Smallest legal split (the toolkit refuses `--group 1,1` per refusals
row 5 AND `--group N,1` with N>1 per row 25 — the python `split_ems`
algorithm replicates the group share to all N members so any T=1
spec is degenerate; `--group 2,2` is the smallest non-degenerate
form). Two shares, BOTH required to recover.

```sh
echo "abandon abandon abandon abandon abandon abandon abandon abandon \
abandon abandon abandon abandon abandon abandon abandon abandon \
abandon abandon abandon abandon abandon abandon abandon art" |
  mnemonic slip39 split --from phrase=- --group-threshold 1 --group 2,2
```

For your own phrase, leave out the `echo` line and the `|`: the command then asks
for the phrase. Type it, press Enter, then Ctrl-D (on Windows, Ctrl-Z then Enter).
A phrase in the command itself stays in your shell's history.

Stdout: 2 shares, each a 33-word SLIP-39 mnemonic (33 words for the
32-byte master entropy at default `iter_exp=0`). Reverse with both:

```sh
mnemonic slip39 combine --share "<share-1>" --share "<share-2>" \
  --to phrase --language english
```

> **Shares on the command line.** The inline `--share "<share-N>"` form above is shown for brevity and is refused unless `--allow-argv-secret` is given. Pass the first share as `--share -` (stdin) and every further share as `--share @env:VAR`.

Stdout: the original `abandon × 23 + art` 24-word phrase. (Without
`--to phrase`, `combine` defaults to `--to entropy` and emits 64 hex
chars — `0000000000000000000000000000000000000000000000000000000000000000`
for the canonical zero-vector master.)

> Alternative master input via raw hex entropy:
>
> ```sh
> printf '%s' 0102030405060708090a0b0c0d0e0f10 | \
>   mnemonic slip39 split --from entropy=- \
>   --group-threshold 1 --group 2,2
> ```
>
> Produces 2 shares of 20 words each (16-byte entropy maps to 20-word
> shares). The JSON envelope's `identifier` + `iteration_exponent`
> shape is the same regardless of `phrase=` vs `entropy=` input.

#### Example 2 — 2-of-2 single group, with passphrase

Adds a SLIP-39 passphrase. Same threshold shape as example 1; only
the passphrase differs.

```sh
# TREZOR is a published test passphrase. Read a real one with
# IFS= read -rs SLIP39_PASS; export SLIP39_PASS
SLIP39_PASS=TREZOR
export SLIP39_PASS
echo "abandon abandon abandon abandon abandon abandon abandon abandon \
abandon abandon abandon abandon abandon abandon abandon abandon \
abandon abandon abandon abandon abandon abandon abandon art" |
  mnemonic slip39 split --from phrase=- --group-threshold 1 --group 2,2 \
    --passphrase @env:SLIP39_PASS
```

Stdout contains two shares. In these examples, supply each share through
a separately populated environment variable. Keep share values out of
shell history and clear the variables afterward. To recover with the
matching passphrase, run

```sh
mnemonic slip39 combine --share @env:SLIP39_SHARE_1 --share @env:SLIP39_SHARE_2 \
  --passphrase @env:SLIP39_PASS --to phrase --language english
```

Stdout: the original 24-word phrase.

> **Passphrase has no authentication tag.** `combine` with the WRONG
> passphrase silently recovers a DIFFERENT entropy — the digest check
> (refusal row 11) only fires when the recovered secret fails its
> internal HMAC, which the wrong-passphrase result will pass for any
> non-empty input. Same security model as the BIP-39 passphrase. Always
> verify the recovered wallet's expected derived address before
> trusting.
>
> **Passphrase on argv:** the passphrase comes from the environment
> (`--passphrase @env:SLIP39_PASS`) because a literal `--passphrase TREZOR`
> is refused at exit 8 before the command line is parsed, like every
> inline secret (see [Secret material on argv is REFUSED](#argv-refusal)).
> Only with `--allow-argv-secret` does a literal run, and then the toolkit
> emits `warning: secret material on argv (--passphrase) — read it privately with --passphrase - or --passphrase-stdin (stdin), or --passphrase @env:VAR (environment variable)` on stderr.
> When stdin is free, `--passphrase -` (or `--passphrase-stdin`) works too.

#### Example 3 — standard 2-of-3 single group, no passphrase

Introduces the K-of-N\index{K-of-N} threshold (the headline SLIP-39
feature). 1 group with 3 members at threshold 2: any 2 shares
reconstruct; losing 1 share is recoverable; losing 2 of 3 is total
loss.

```sh
echo "abandon abandon abandon abandon abandon abandon abandon abandon \
abandon abandon abandon abandon abandon abandon abandon abandon \
abandon abandon abandon abandon abandon abandon abandon art" |
  mnemonic slip39 split --from phrase=- --group-threshold 1 --group 3,2
```

Stdout: 3 shares `<share-1>`, `<share-2>`, `<share-3>`. Reverse with
any 2:

```sh
mnemonic slip39 combine --share @env:SLIP39_SHARE_1 --share @env:SLIP39_SHARE_2 \
  --to phrase --language english
```

Equivalent recoveries with `--share @env:SLIP39_SHARE_1 --share @env:SLIP39_SHARE_3`
or `--share @env:SLIP39_SHARE_2 --share @env:SLIP39_SHARE_3`. (Without `--to phrase`,
`combine` defaults to `--to entropy` and emits 64 hex chars.)

> Attempting recovery with only 1 share: `mnemonic slip39 combine
> --share @env:SLIP39_SHARE_1` exits 2 with stderr `slip39 combine: insufficient
> shares for group 0: need 2, got 1` (refusal row 12).

#### Example 4 — multi-group 2-of-3 of 2-of-3, with passphrase

The comprehensive case: 3 groups, each with 3 members at 2-of-3 member
threshold; 2 of 3 groups required (group threshold). 9 shares total.

This shape is "social-recovery"-style: 3 trustees each hold 3 shares;
any 2 trustees with ≥2 of their 3 shares can cooperate. A trustee
losing 1 share is not catastrophic; an entire trustee being unavailable
is also recoverable as long as the other 2 trustees can each contribute
their 2-of-3.

```sh
echo "abandon abandon abandon abandon abandon abandon abandon abandon \
abandon abandon abandon abandon abandon abandon abandon abandon \
abandon abandon abandon abandon abandon abandon abandon art" |
  mnemonic slip39 split --from phrase=- \
    --group-threshold 2 \
    --group 3,2 --group 3,2 --group 3,2 \
    --passphrase @env:SLIP39_PASS
```

(`SLIP39_PASS=TREZOR`, exported as in example 2.)

Stdout: 9 shares in group-major order, with a blank-line separator
between groups (the Trezor interop recipe below relies on this layout
when slicing shares with `sed -n`):

```text
<g0-m0>
<g0-m1>
<g0-m2>

<g1-m0>
<g1-m1>
<g1-m2>

<g2-m0>
<g2-m1>
<g2-m2>
```

Reverse with 2 shares from group 0 + 2 shares from group 1 (group 2
unused — the group threshold of 2 is satisfied by groups 0 + 1):

```sh
mnemonic slip39 combine \
  --share @env:SLIP39_G0_M0 --share @env:SLIP39_G0_M1 \
  --share @env:SLIP39_G1_M0 --share @env:SLIP39_G1_M1 \
  --passphrase @env:SLIP39_PASS --to phrase --language english
```

Stdout: the original 24-word phrase. Many valid 4-share subsets exist
(any 2 from 2 of the 3 groups). (Without `--to phrase`, `combine`
defaults to `--to entropy`.)

> **Note:** to exercise the iteration-exponent perf advisory below,
> append `--iteration-exponent 5` to the `split` invocation; stderr
> will print `warning: --iteration-exponent E=5 yields 320000 ×
> PBKDF2-HMAC-SHA-256 iterations; ...`. The exponent is encoded in
> each share's `id_exp` field, so the matching `combine` invocation
> needs no extra flag — it reads the exponent from the shares
> automatically.

This example's combine recipe is also the input to the
[Trezor interop](#trezor-interop) cross-impl recipe below.

### JSON output

`--json-out <PATH>` writes a versioned JSON envelope (in addition to
the plain-stdout shares/secret). Schema `v1`. Field order is part of
the schema (SHA-pinned in `tests/cli_slip39_json.rs`).

`split` envelope (using example 4's shape):

```json
{
  "schema_version": "1",
  "operation": "split",
  "identifier": <u64>,
  "iteration_exponent": 0,
  "group_threshold": 2,
  "groups": [
    {"member_count": 3, "member_threshold": 2, "shares": ["<g0-m0>", "<g0-m1>", "<g0-m2>"]},
    {"member_count": 3, "member_threshold": 2, "shares": ["<g1-m0>", "<g1-m1>", "<g1-m2>"]},
    {"member_count": 3, "member_threshold": 2, "shares": ["<g2-m0>", "<g2-m1>", "<g2-m2>"]}
  ]
}
```

Each group entry is `{member_count, member_threshold, shares}` in that
exact order (mirrors the `seed_xor` envelope precedent). NO top-level
`language` field, NO `master_word_count` field — those are conveyed
via the `--language` and `--from` CLI flags out of band.

`combine` envelope (`--to entropy` shape, default):

```json
{
  "schema_version": "1",
  "operation": "combine",
  "identifier": <u64>,
  "iteration_exponent": 0,
  "output_shape": "entropy",
  "entropy_hex": "0000000000000000000000000000000000000000000000000000000000000000",
  "phrase": null
}
```

`combine` envelope (`--to phrase` shape):

```json
{
  "schema_version": "1",
  "operation": "combine",
  "identifier": <u64>,
  "iteration_exponent": 0,
  "output_shape": "phrase",
  "entropy_hex": null,
  "phrase": "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art"
}
```

Both `entropy_hex` and `phrase` are always present; one carries the
value, the other is `null`, selected by `output_shape`. The
`--language` flag controls which BIP-39 wordlist `phrase` uses
(English / Czech / Korean / etc.) but is not itself reflected in the
envelope.

`split --json-out` writes a new file, owner-only (mode 0600 on Unix); an existing
path is refused (exit 32). `combine --json-out`
writes its file owner-only (mode 0600), an existing file's mode included, and prints `mnemonic: replaced <PATH>` (the path as a shell word) when it replaces one.

### Refusals

Each refusal prints its stem on stderr and exits with the code in the last column: 64 for a bad setting on the command line, 2 for an input that is wrong, 32 for a feature this build lacks. Mirror of SPEC §2.5
(26 classes; row 24 added at v0.13.0 P2.2 GREEN per Q3 fold; row 25
added at v0.13.0 P3 R1 fold for the toolkit-policy refusal of any
`--group N,T` with `T==1 AND N>1` — surfaced when chapter examples
1+2 attempted `--group 2,1` and the lib refused per the python
`split_ems` rule; row 26 refuses the test-only RNG variables, which a shipped
binary does not read).

| Trigger | Refusal stem | Exit |
|---|---|---|
| `--from phrase` word-count not in {12,15,18,21,24} | `slip39 split: input phrase must be 12/15/18/21/24 words; got K` | 2 |
| `--from entropy=` hex not parseable / odd length / length not in {16,20,24,28,32} bytes | `slip39 split: entropy hex must decode to 16/20/24/28/32 bytes; got K bytes` | 2 |
| `--group-threshold` outside `1..=group_count` | `slip39 split: --group-threshold must be in 1..=K (number of --group flags); got G` | 64 |
| `--group N,T` with `T > N` OR `T < 1` OR `N > 16` | `slip39 split: --group N,T requires 1 <= T <= N <= 16; got group <idx>=N,T` | 64 |
| Any `--group 1,1` (toolkit usability policy) | `slip39 split: 1-of-1 group offers no recovery benefit; use --group N,T with N >= 2 (toolkit policy)` | 64 |
| `--iteration-exponent` outside 0..=15 | `slip39 split: --iteration-exponent must be 0..=15 (4-bit field); got E` | 64 |
| `combine` shares: identifier mismatch across shares | `slip39 combine: shares disagree on identifier; shares must come from the same secret` | 2 |
| `combine` shares: iteration-exponent mismatch | `slip39 combine: shares disagree on iteration-exponent` | 2 |
| `combine` shares: RS1024 checksum failure on share I | `slip39 combine: share at position I has invalid SLIP-39 checksum (RS1024)` | 2 |
| `combine` shares: unknown SLIP-39 word at position I in share J (both counted from 1) | `slip39 combine: share at position J: word at position I not in SLIP-39 wordlist` | 2 |
| `combine` shares: digest verification failure | `slip39 combine: reconstructed master digest mismatch — a share was substituted, corrupted, or the shares do not reconstruct the intended secret; this check runs BEFORE passphrase decryption and does NOT verify --passphrase (a wrong --passphrase still exits 0 with a different, incorrect master)` | 2 |
| `combine` shares: insufficient share count for one or more required groups | `slip39 combine: insufficient shares for group <idx>: need <member_threshold>, got <K>` | 2 |
| `combine` shares: more than are needed (a third share of a 2-of-3 group, or a share of another group beside a complete one); SLIP-0039 wants exactly the threshold | `slip39 combine: too many shares: combine takes exactly as many as are needed. Leave the others out and give only shares <i>, <j> and <k>, counted in the order you gave them` | 2 |
| `combine` shares: mismatching group thresholds across shares | `slip39 combine: shares disagree on group_threshold` | 2 |
| `combine` shares: mismatching group counts across shares | `slip39 combine: shares disagree on group_count` | 2 |
| `combine` shares: duplicate member index within a single group | `slip39 combine: duplicate member index <I> in group <G>` | 2 |
| Invalid padding bits in encoded share | `slip39 combine: share at position I has non-zero padding bits (encoding violation)` | 2 |
| `--from` variant other than `phrase=`, `entropy=`, `ms1=` or `seedqr=` | ``slip39 split: --from only accepts phrase=, entropy=, ms1= or seedqr= (`-` reads the value from stdin, `@env:VAR` from a variable); got <node>=`` | 64 |
| Multi-stdin contention (e.g. `--passphrase-stdin` + `--share -`) | `slip39: at most one stdin consumer per invocation (across --share, --from, and --passphrase-stdin)` | 64 |
| `combine` called with empty share list | `slip39 combine: at least one share required` | 2 |
| `combine` shares: share at position I has value-byte length L not in {16,20,24,28,32} | `slip39 combine: share at position I has value length L (must be 16/20/24/28/32 bytes)` | 2 |
| `combine` shares: shares disagree on value-byte length | `slip39 combine: shares disagree on value length` | 2 |
| `combine` shares: shares disagree on the `extendable` (ext) bit | `slip39 combine: shares disagree on the extendable bit` | 2 |
| `combine` shares: parse-time refusal — share at position J encodes `group_count < group_threshold` | `slip39 combine: share at position J: group_threshold T exceeds group_count N` | 2 |
| `combine` shares: shares within a single group disagree on `member_threshold` | `slip39 combine: shares within a group disagree on member_threshold` | 2 |
| Any `--group N,T` with `T==1 AND N>1` (toolkit policy; python `split_ems` rule — algorithm replicates the group share to all N members so T=1+N>1 is degenerate; jointly with row 5 means smallest legal split is `--group 2,2`) | `slip39 split: --group N,T requires 1 <= T <= N <= 16; got group <idx>=N,T` | 64 |
| `split` with `MNEMONIC_SLIP39_TEST_RNG` or `MNEMONIC_SLIP39_TEST_IDENTIFIER` set in the environment (any value, even empty; checked before every other refusal in this table and before any input is read) | `slip39 split: MNEMONIC_SLIP39_TEST_RNG or MNEMONIC_SLIP39_TEST_IDENTIFIER is set, but this build has no test RNG; unset both to split with the system random source` | 32 |

### Advisories

Stderr advisories are non-fatal and do not change exit code (0 on
success). Mirror of SPEC §2.6; its row for the test RNG warning exists only in a
test build, and a shipped binary refuses those variables (see Refusals).

| Trigger | Stderr advisory |
|---|---|
| Inline secret on argv (`--from`, `--share`), **with `--allow-argv-secret`** (without it: refused at exit 8 before parsing; see [argv refusal](#argv-refusal)) | per-occurrence `warning: secret material on argv (<flag>) — pipe via <alternative> to avoid /proc/$PID/cmdline exposure` |
| Literal `--passphrase <v>` (not `-`, not `@env:VAR`) **with `--allow-argv-secret`** (without it: refused at exit 8 before parsing) | `warning: secret material on argv (--passphrase) — read it privately with --passphrase - or --passphrase-stdin (stdin), or --passphrase @env:VAR (environment variable)` |
| `split` (always, unconditional) | `warning: stdout carries private key material (can spend) — encrypt it (e.g. '\| age -e ...')` followed by `note: each share is secret material — distribute across separate locations; SLIP-39 shares have no authentication tag` |
| `combine` (always, unconditional) | `warning: stdout carries private key material (can spend) — encrypt it (e.g. '\| age -e ...')` followed by `note: verify the recovered wallet's expected derived address before trusting` |
| `--iteration-exponent E` where E ≥ 5 | `warning: --iteration-exponent E=<E> yields <iters> × PBKDF2-HMAC-SHA-256 iterations; split + combine performance may be observably slow (sub-second to multi-second); Trezor's reference uses E=1 (20000 iters) as default; the SLIP-0039 spec gives no recommended values; E ≥ 10 may exceed 30s on weak hardware` |
| `split --from phrase=` (also `ms1=` and `seedqr=`); for a phrase in another language the command also has its `--language` | ``warning: a Trezor opens ANOTHER wallet with these shares, and so does any other SLIP-39 wallet. The shares hold the phrase's entropy, not the seed that such a wallet makes its keys from; one that accepts them shows an empty wallet. `mnemonic slip39 combine` with `--to phrase` gives this phrase back. If your wallet also has a BIP-39 passphrase, the shares do not hold it: keep it too.`` |
| `split --from phrase=` (also `ms1=` and `seedqr=`), the line after it; for a phrase in another language the command also has its `--language` | `note: write beside every share: SLIP-39 share of a BIP-39 phrase, not for a Trezor or another SLIP-39 wallet; get the phrase with mnemonic slip39 combine --to phrase` |
| `split --from entropy=` | ``warning: if this hex is the entropy of a BIP-39 phrase, a Trezor opens ANOTHER wallet with these shares, and so does any other SLIP-39 wallet. `mnemonic slip39 combine` with `--to phrase` gives the phrase back; if the phrase is not English, give its `--language` too, or you get the phrase of ANOTHER wallet. Keep that note with the shares. If your wallet also has a BIP-39 passphrase, the shares do not hold it: keep it too.`` |
| `split`, either source, when the SLIP-39 passphrase is not empty | ``note: the shares also need the SLIP-39 passphrase you gave. Without it, or with a wrong one, `mnemonic slip39 combine` gives another wallet and does not say so.`` |
| `combine --to entropy`, given or by default | ``warning: this hex is the entropy of a phrase only if the shares were made from a phrase or its entropy, as `mnemonic slip39 split` makes them. Shares made by a Trezor or another SLIP-39 wallet hold the seed itself: a phrase made from this hex then opens ANOTHER wallet, an empty one. Restore those shares in a SLIP-39 wallet.`` |
| `combine --to phrase` | ``warning: this phrase is right only if the shares were made from a phrase or its entropy, as `mnemonic slip39 split` makes them, and only in the language of that phrase (`--language`; English if you gave none). Shares made by a Trezor or another SLIP-39 wallet hold the seed itself: this phrase then opens ANOTHER wallet, an empty one. Restore those shares in a SLIP-39 wallet.`` |

### Trezor interop

Toolkit shares are bit-identical to Trezor SLIP-0039
interop\index{Trezor SLIP-0039 interop}. The recipe below proves this
via cross-implementation verification against `shamir-mnemonic`, the
Python reference implementation maintained by the Trezor team
(reproduces without hardware).

**Recipe** (validated 2026-05-14 against `shamir-mnemonic` 0.3.0 on
Linux x86_64; toolkit reference baseline is `python-shamir-mnemonic`
upstream commit `17fcce14`):

```sh
pipx install 'shamir-mnemonic[cli]==0.3.0'

# Produce shares with the toolkit (using example 4's shape: multi-group
# 2-of-3 of 2-of-3 with passphrase=TREZOR, master = abandon × 23 + art)
# (stdin carries the passphrase, so the master phrase comes from the
# environment: a phrase on the command line is refused. This one is a
# published test phrase; a real one never goes into an `export` line.)
umask 077
dir=$(mktemp -d -p /dev/shm)
export MASTER='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art'
printf 'TREZOR' | mnemonic slip39 split \
  --from phrase=@env:MASTER \
  --group-threshold 2 \
  --group 3,2 --group 3,2 --group 3,2 \
  --passphrase-stdin > "$dir/shares.txt"

# Recover via shamir-mnemonic — pipe 4 shares (2 from group 0, 2 from
# group 1), then the passphrase twice (shamir prompts for confirmation).
# NOTE: multi-group split output is group-major with a BLANK LINE
# between groups; for 3 groups of 3 members each the file layout is
# lines 1-3 = group 0, line 4 = blank, lines 5-7 = group 1, line 8 =
# blank, lines 9-11 = group 2.
SHARE_G0_M0=$(sed -n 1p "$dir/shares.txt")
SHARE_G0_M1=$(sed -n 2p "$dir/shares.txt")
SHARE_G1_M0=$(sed -n 5p "$dir/shares.txt")
SHARE_G1_M1=$(sed -n 6p "$dir/shares.txt")
printf '%s\n%s\n%s\n%s\nTREZOR\nTREZOR\n' \
  "$SHARE_G0_M0" "$SHARE_G0_M1" "$SHARE_G1_M0" "$SHARE_G1_M1" |
  shamir recover -p
rm -r "$dir"
```

Expected output (last 2 lines):

```text
SUCCESS!
Your master secret is: 0000000000000000000000000000000000000000000000000000000000000000
```

That hex (32 zero bytes) is the BIP-39 entropy of `abandon × 23 + art`
— the same master `mnemonic slip39 combine` recovers from the same
shares + passphrase. Convert to phrase form via
`printf '%s' 00...00 | mnemonic convert --from entropy=- --to phrase` if desired.

**Version-pin caveat:** the recipe pins `shamir-mnemonic==0.3.0` (the
latest released PyPI version at chapter-write 2026-05-14). The
toolkit's library bit-exact verification baseline is upstream commit
`17fcce14`; if the recipe fails for you, the released PyPI version
may have diverged. The version-pinned PyPI archive is at
<https://pypi.org/project/shamir-mnemonic/0.3.0/>; file a toolkit
issue with the failing share text + python error if encountered.

**Not for a Trezor.** A Trezor reads the shared bytes as the seed itself, so the shares of examples 1 to 4 open another,
empty wallet on it. To bring the wallet to a Trezor, get the phrase back with `mnemonic slip39 combine --to phrase` and
enter the phrase there (an English one of 12, 18 or 24 words), with its BIP-39 passphrase if it has one. To hold a wallet in
shares that a Trezor reads, make a new wallet with a SLIP-39 backup on a Trezor Model T or Safe (the Trezor One has no
SLIP-39) and send the coins to it. The recipe above shows that the shares follow SLIP-0039, not that
another wallet opens your coins with them.

---

## `mnemonic ms-shares` {#mnemonic-ms-shares}

BIP-93\index{BIP-93} **codex32**\index{codex32} K-of-N share splitting
of an `ms1` secret. Two sub-subcommands: `split` (a secret →
N codex32 shares) and `combine` (≥K shares → the recovered secret).
Like [`slip39`](#mnemonic-slip39) this is a true threshold scheme — any
K-of-N subset of shares reconstructs — but the shares are `ms1`
strings (the same human-typeable codex32 alphabet as a single-string
ms1 card), produced by codex32's native `threshold(k)`+`index` Shamir
mechanism over `GF(32)`. This is the toolkit front-end for the
[`ms split` / `ms combine`](#ms-split) ms-cli surface; the recovered
`ms1` (`combine --to ms1`) composes with the rest of the toolkit (feed
it to `bundle --slot @0.ms1=…`).

The `mnem`-vs-`entr` payload kind survives the split: a non-English
`--language` splits as a `mnem` share-set, for `phrase=` and for `entropy=`,
so the BIP-39 wordlist language is preserved on the wire; without it the source
splits as a plain `entr` share-set, which is read as English.

### Concept signposts

- **Secret** — the BIP-39 phrase or raw entropy that `split` consumes /
  `combine` recovers (the same payload an `ms1` card carries). Sizes:
  16/20/24/28/32 bytes (12/15/18/21/24 BIP-39 words).
- **Share**\index{codex32 share} — a single distributed `ms1`-format
  codex32 string emitted by `split`, carrying the threshold digit `k`,
  a random per-split identifier, and a non-`s` share index. The whole
  N-share SET is secret-equivalent.
- **Threshold (`K`)**\index{threshold} — the minimum number of shares
  that recombine (2..=9; the codex32 threshold field is a single ASCII
  digit, so `0` is the unshared single-string sentinel and `1` is
  invalid).
- **Share count (`N`)** — total shares emitted (K ≤ N ≤ 31; there are
  exactly 31 valid non-`s` codex32 share indices).
- **Identifier** — random 4-character per-split tag shared across all
  shares of one split; `combine` rejects a mixed-identifier set.
- **Secret share (index `s`)** — the codex32 secret-carrying share at
  index `s` is NEVER a valid `combine` input (it would short-circuit
  interpolation and bypass validation); `combine` rejects it.

### Synopsis

```sh
mnemonic ms-shares split   --from <phrase|entropy|ms1|seedqr=<value-or-->> --threshold K --shares N [OPTIONS]
mnemonic ms-shares combine --share <ms1-share-or-> ... [OPTIONS]
```

### `ms-shares split` flags

| Flag | Purpose |
|---|---|
| `--from <phrase\|entropy\|ms1\|seedqr=<value-or-->>` | the seed to split, in any of the four forms; `=-` reads the value from stdin and `=@env:VAR` from a variable. An inline `phrase=`, `entropy=` or `seedqr=` is refused at exit 8 before parsing (see [argv refusal](#argv-refusal)); only `--allow-argv-secret` admits it, with an argv-leakage advisory |
| `--threshold <K>` | threshold K — minimum shares needed to recombine (2..=9) |
| `--shares <N>` | total shares N to emit (K ≤ N ≤ 31) |
| `--language <LANGUAGE>` | BIP-39 wordlist of the input phrase, or of the phrase that an `entropy=` input belongs to. A non-English language produces a `mnem` share-set so the wordlist survives the split |
| `--json` | emit a JSON object on stdout (`{"shares": [...]}`) instead of the one-share-per-line text form |
| `--group-size <N>` | insert a separator every N characters in each printed share (default `0` = unbroken). Display only; `--json` stays unbroken, and separators are stripped on intake, so a grouped share re-ingests |
| `--separator <SEPARATOR>` | the grouping separator: `space` (keyword, the default) or the literal `" "`. Whitespace only — `hyphen` and `comma` are refused |
| `--no-auto-repair` | global flag; skip auto-fire BCH repair on a decode failure (see [`verify-bundle` auto-fire](#mnemonic-verify-bundle)) |
| `--help` | print help |

### `ms-shares combine` flags

| Flag | Purpose |
|---|---|
| `--share <ms1-share-or->` | repeating share input; supply at least K. At most ONE may be `-` (stdin); use `@env:VAR` for each further share. An inline share on argv is used as given, with a warning (see [argv refusal](#argv-refusal)) |
| `--to <phrase\|entropy\|ms1>` | output shape (default `phrase`); `phrase` emits a BIP-39 mnemonic (language per the recovered card / `--language`), `entropy` emits hex, `ms1` re-encodes a recovered single-string ms1 |
| `--language <LANGUAGE>` | BIP-39 wordlist for `--to phrase` when the recovered secret is a plain `entr` payload (no wire language); ignored for `mnem` payloads and for `--to entropy`/`--to ms1` |
| `--json` | emit a JSON object on stdout instead of the plain secret line |
| `--group-size <N>` | insert a separator every N characters in a recovered `--to ms1` card (default `0` = unbroken). Display only; `--json`, `--to phrase` and `--to entropy` stay raw |
| `--separator <SEPARATOR>` | the grouping separator: `space` (keyword, the default) or the literal `" "`. Whitespace only |
| `--no-auto-repair` | global flag; skip auto-fire BCH repair on a decode failure |
| `--help` | print help |

### Worked example — 2-of-3 split + recombine

The canonical zero-entropy 24-word master `abandon × 23 + art` (matching
the [`seed-xor`](#mnemonic-seed-xor) / [`slip39`](#mnemonic-slip39)
precedent). Share text is shown as `<share-N>` placeholders because
`split` is CSPRNG-driven (the random identifier and the non-defining
share payloads are random); run the commands locally to see actual
share text.

```sh
echo "abandon abandon abandon abandon abandon abandon abandon abandon \
abandon abandon abandon abandon abandon abandon abandon abandon \
abandon abandon abandon abandon abandon abandon abandon art" |
  mnemonic ms-shares split --from phrase=- --threshold 2 --shares 3
```

For your own phrase, leave out the `echo` line and the `|`: the command then asks
for the phrase. Type it, press Enter, then Ctrl-D (on Windows, Ctrl-Z then Enter).
A phrase in the command itself stays in your shell's history.

Stdout: 3 `ms1`-format codex32 shares, one per line, each carrying the
threshold digit `2`, a shared random identifier, and a distinct non-`s`
index. Reverse with any 2:

```sh
mnemonic ms-shares combine --share "<share-1>" --share "<share-2>" \
  --to phrase --language english
```

> **Shares on the command line.** The inline `--share "<share-N>"` form above is shown for brevity and is refused unless `--allow-argv-secret` is given. Pass the first share as `--share -` (stdin) and every further share as `--share @env:VAR`.

Stdout: the original `abandon × 23 + art` 24-word phrase. (Without
`--to phrase`, `combine` defaults to `--to phrase`; use `--to entropy`
for 64 hex chars or `--to ms1` for a single recovered ms1 string.)

> **Compose with `bundle`.** A recovered single-string ms1
> (`combine --to ms1`) is a normal `ms1` card payload — feed it to
> `mnemonic bundle --slot @0.ms1=-` (the card on stdin) to rebuild the rest
> of the bundle.

### Non-English (`mnem`) split

A non-English source preserves its wordlist language across the share
set:

```sh
mnemonic ms-shares split --from phrase=- --language japanese \
  --threshold 2 --shares 3 < ja-phrase.txt
```

The shares are `mnem`-kind; `combine --to phrase` recovers the phrase in
its wire language (Japanese) regardless of the `--language` flag, which
is honored only for plain `entr` recoveries.

### Output class

Both `split` and `combine` emit private key material on stdout — the
whole N-share SET is secret-equivalent, and the recovered secret
obviously is — so both print the
`warning: stdout carries private key material (can spend) …` stderr
advisory. The last stderr line of both, in text and `--json` modes, is
`note: these shares do not contain a BIP-39 passphrase. If you used one, back it up separately and check the recovered wallet.`
The shares carry the seed only: back up a BIP-39 passphrase separately,
because the recovered phrase without it derives a different wallet.
Entropy intermediates are held in zeroizing buffers. Engrave
each share on its own backup medium; storing K shares together
re-creates a single-point-of-failure.

### Refusals

- `--threshold` outside 2..=9, or `--shares` outside K..=31 → usage
  error (exit 64).
- `combine` with fewer than K shares → a codex32 "threshold not passed"
  refusal.
- a repeated share index, a mixed identifier/threshold/length, or the
  secret share at index `s` → a friendly codex32 / share refusal.

When a set does not combine and a share's checksum is wrong, a `note:` before
the error names that share by its number among those given, never by its text:

| the share | the note ends |
|---|---|
| can be corrected | ``does not pass its checksum; `mnemonic repair --in FILE` (that share alone, in FILE) can propose a correction, as an unverified candidate`` |
| has too many errors, or is not the length of a card | ``does not pass its checksum, with more errors than `mnemonic repair` can correct`` |
| holds a character outside the codex32 alphabet | ``holds a character that is not in the codex32 alphabet (b, i, o or 1 among them), which `mnemonic repair` does not correct; check that character against the share`` |
| is something else | `is not an ms1 share string` |

A `?` counts as a character outside the alphabet: unlike `ms repair`,
`mnemonic repair` does not fill it. A share whose only fault is its length, with
a sound checksum, gets no note, and neither does a value that holds more than one
share string (`--share -` reads one share).

---

## `mnemonic seedqr`

SeedQR is an open spec originated by [SeedSigner](https://seedsigner.com/seedqr-instructions/):
a BIP-39 mnemonic encoded as a numeric-string QR payload where each
English-wordlist index is rendered as a 4-digit zero-padded decimal.
12-word phrases produce 48 digits; 24-word phrases produce 96.

`mnemonic seedqr` has two subsubcommands:

- `decode` — read a SeedQR numeric string, emit the BIP-39 phrase.
- `encode` — read a seed, emit the SeedQR numeric string.

### Synopsis

```text
mnemonic seedqr decode --from seedqr=<VALUE|-> [--variant <standard|compact>] [--json-out <PATH>]
mnemonic seedqr encode --from <phrase|entropy|ms1|seedqr=<VALUE|->> [--variant <standard|compact>] [--json-out <PATH>]
```

### Flags

`decode`:

- `--from seedqr=<VALUE|->`: **(canonical, v0.31.6+)** the SeedQR payload. Under `--variant standard` (default) this is a numeric digit string (48, 60, 72, 84, or 96 ASCII digits — 12 / 15 / 18 / 21 / 24-word phrases). Under `--variant compact` this is lowercase hex of the raw BIP-39 entropy bytes (32 hex chars = 16 bytes = 12-word; 64 hex chars = 32 bytes = 24-word). `seedqr=-` reads from stdin. Only the `seedqr` node type is accepted.
- `--variant <standard|compact>`: **(v0.32.0+)** SeedQR variant (default `standard`). See [§Scope](#scope-v0300-widened-in-v0315-v0320) below.
- `--digits <VALUE|->`: **(DEPRECATED, v0.31.6)** the original digit-string flag (Standard variant only). Still accepted, but emits a stderr deprecation notice directing to `--from seedqr=`; will be removed in a future release. Mutually exclusive with `--from` (clap-level conflict; exit 64). Exactly one of `--from seedqr=` or `--digits` is required.
- `--json-out <PATH>`: emit a JSON envelope at PATH instead of plain text on stdout. On Unix the file is written owner-only (mode 0600), an existing file's mode included. If the write fails, an existing file keeps its contents (its mode may already be 0600) and no new file is made; replacing an existing file prints `mnemonic: replaced <PATH>` (the path as a shell word) on stderr. A PATH that is a symbolic link to a file, or to nothing, is refused (exit 32), and the file behind it stays as it was. A standard-stream name such as `/dev/stdout` is written into that stream and never truncated, so a failed write there can leave part of the envelope in the stream. If that stream is closed (`>&-`), the command fails with exit 32. A stream another user can read is refused (exit 32) with nothing written: a FIFO another user owns, a FIFO of your own that lets others open it (make one with `mkfifo -m 600`), or another user's terminal. The other `--json-out` flags that replace a file, and `repair --out`, do the same.

The equivalent Standard conversion is also reachable via `mnemonic convert --from seedqr=<digits> --to phrase` (the `seedqr` node type was unified into the shared `--from` grammar in v0.31.6).

`encode`:

- `--from <phrase|entropy|ms1|seedqr=<VALUE|->>`: the seed, in any of the four forms (12, 15, 18, 21, or 24 words, English, for Standard; 12 or 24 only for Compact). `=-` reads from stdin and `=@env:VAR` from a variable. A key node (`xpub=`, `xprv=`, `wif=`, ...) is refused.
- `--variant <standard|compact>`: **(v0.32.0+)** SeedQR variant (default `standard`). Standard emits the decimal digit string; Compact emits lowercase hex of the entropy bytes.
- `--json-out <PATH>`: emit a JSON envelope at PATH instead of plain text on stdout. The envelope's `variant` field reflects the selected variant; the `digits` field holds the payload (decimal for standard, hex for compact). On Unix the file is written owner-only (mode 0600), an existing file's mode included. If the write fails, an existing file keeps its contents (its mode may already be 0600) and no new file is made; replacing an existing file prints `mnemonic: replaced <PATH>` (the path as a shell word) on stderr. A PATH that is a symbolic link to a file, or to nothing, is refused (exit 32), and the file behind it stays as it was. A standard-stream name such as `/dev/stdout` is written into that stream and never truncated, so a failed write there can leave part of the envelope in the stream. If that stream is closed (`>&-`), the command fails with exit 32. A stream another user can read is refused (exit 32) with nothing written: a FIFO another user owns, a FIFO of your own that lets others open it (make one with `mkfifo -m 600`), or another user's terminal. The other `--json-out` flags that replace a file, and `repair --out`, do the same.

Both subsubcommands refuse a secret supplied inline (`--from
seedqr=<value>`, the deprecated `--digits <value>`, or `--from
phrase=<value>`) at exit 8, before the command line is parsed; see
[Secret material on argv is REFUSED](#argv-refusal). Pass the value on
stdin with `-`.

### Scope (v0.30.0, widened in v0.31.5 + v0.32.0)

- **Variants:** Standard SeedQR (decimal digit string) + CompactSeedQR (v0.32.0+; raw BIP-39 entropy bytes, the SeedSigner binary-mode QR payload, represented on the CLI as lowercase hex). Select via `--variant <standard|compact>` (default `standard`).
  - **Standard** word counts: 12 / 15 / 18 / 21 / 24 — the complete BIP-39 word-count set (v0.30.0 shipped 12 + 24; v0.31.5 widened to all 5 per FOLLOWUP `seedqr-15-18-21-word-counts`). SeedQR encodes 4 decimal digits per BIP-39 word index, agnostic to word count.
  - **Compact** word counts: **12 and 24 only**, matching SeedSigner's `CompactSeedQrEncoder` (which strips the trailing checksum bits for exactly those two cases). 15 / 18 / 21 are refused for compact (`compact: invalid word count: N (CompactSeedQR supports only 12 or 24)`). The compact payload equals the raw BIP-39 entropy: 16 bytes (12-word) or 32 bytes (24-word).
- **Language:** English only. SeedQR's open spec defines the encoding against the BIP-39 English wordlist.

### Worked example — compact encode + binary QR render

The CLI emits the compact payload as hex; pipe through `xxd -r -p` to get
the raw bytes for a binary-mode QR:

```sh
printf '%s' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' \
  | mnemonic seedqr encode --variant compact --from phrase=-
# → 00000000000000000000000000000000   (16 entropy bytes as 32 hex chars)

printf '%s' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' \
  | mnemonic seedqr encode --variant compact --from phrase=- \
  | xxd -r -p \
  | qrencode -8 -o compact-seedqr.png   # -8 = byte mode
```

For your own phrase, leave out the `printf` line and the `|` before `mnemonic`:
the command then asks for the phrase. Type it, press Enter, then Ctrl-D (on
Windows, Ctrl-Z then Enter). A phrase in the command itself stays in your
shell's history.

Decode a scanned CompactSeedQR (hex of the scanned bytes):

```sh
printf '%s' '00000000000000000000000000000000' \
  | mnemonic seedqr decode --variant compact --from seedqr=-
# → abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about
```

### Worked example — decode

```sh
printf '%s' '000000000000000000000000000000000000000000000003' \
  | mnemonic seedqr decode --from seedqr=-
```

Stdout:

```{.text include="41-seedqr-decode.out"}
PLACEHOLDER — generated from transcripts/41-seedqr-decode.out at build
```

JSON envelope form:

```sh
dir=$(mktemp -d -p /dev/shm)
printf '%s' '000000000000000000000000000000000000000000000003' \
  | mnemonic seedqr decode --from seedqr=- --json-out "$dir/decode.json"
cat "$dir/decode.json"
rm -r "$dir"
```

`--json-out` makes the file yours alone (mode `0600`). It holds the seed words,
so it is kept in memory and deleted at once. Its contents:

```{.text include="41-seedqr-decode-json.out"}
PLACEHOLDER — generated from transcripts/41-seedqr-decode-json.out at build
```

### Worked example — encode

```sh
printf '%s' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' \
  | mnemonic seedqr encode --from phrase=-
```

Stdout:

```{.text include="41-seedqr-encode.out"}
PLACEHOLDER — generated from transcripts/41-seedqr-encode.out at build
```

Pipe to a QR generator:

```sh
printf '%s' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' \
  | mnemonic seedqr encode --from phrase=- | tr -d '\n' | qrencode -o out.png
```

For your own phrase, leave out the `printf` line and the `|` before `mnemonic`:
the command then asks for the phrase. Type it, press Enter, then Ctrl-D (on
Windows, Ctrl-Z then Enter). A phrase in the command itself stays in your
shell's history.

### Worked example — 24-word vector

The canonical Trezor 24-word `all-abandon-art` vector encodes to 92
zero-padded digits followed by `0102` (BIP-39 English index of "art"):

```sh
printf '%s' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art' \
  | mnemonic seedqr encode --from phrase=-
```

Stdout:

```{.text include="41-seedqr-encode-24.out"}
PLACEHOLDER — generated from transcripts/41-seedqr-encode-24.out at build
```

Round-tripping through `decode` yields the original 24-word phrase
byte-for-byte.

### Cross-impl smoke recipe

`mnemonic seedqr encode` is byte-identical to SeedSigner's Python
reference encoder at `src/seedsigner/models/encode_qr.py::SeedQrEncoder`.
Verify locally:

```sh
git clone https://github.com/SeedSigner/seedsigner /tmp/ss
cd /tmp/ss
python3 -c "
import sys; sys.path.insert(0, 'src')
from seedsigner.models.encode_qr import SeedQrEncoder
phrase = 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'
enc = SeedQrEncoder(mnemonic=phrase.split())
print(enc.data)
"
```

Expected: `000000000000000000000000000000000000000000000003`. Compare
against the toolkit:

```sh
printf '%s' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' \
  | mnemonic seedqr encode --from phrase=-
```

The two outputs match byte-for-byte.

### Exit codes

- `0` — success.
- `2` — `BadInput` (any `SeedqrError` variant: invalid digit count/character, word index out of range, wrong word count, BIP-39 checksum failure).
- `32` — a `--json-out` file or stdout could not be written.
- `64` — a non-phrase node passed to `encode --from`, a non-`seedqr` node passed to `decode --from`, or `decode` with no input named.

### Stderr templates

- `seedqr: decode: invalid digit count (expected 48, 60, 72, 84, or 96; got N)`
- `seedqr: decode: invalid character at position N: <char>`
- `seedqr: decode: invalid word index N at position M (must be 0..=2047)`
- `seedqr: decode: BIP-39 checksum failure: <bip39-crate-diagnostic>`
- `seedqr: encode: invalid word count: N (only 12, 15, 18, 21, or 24 supported)`
- `seedqr: encode: BIP-39 checksum failure: <bip39-crate-diagnostic>` (an unknown word: `mnemonic contains an unknown word (word number N, counted from 1)`)
- ``seedqr encode: --from only accepts phrase=, entropy=, ms1= or seedqr= (`-` reads the value from stdin, `@env:VAR` from a variable); got <node>=``

---

## `mnemonic nostr`

Wrap an existing nostr key (`npub`/`nsec`, NIP-19 bech32 or 64-hex) as
Bitcoin addresses, descriptors, and (for `nsec`) a WIF. Taproot (`p2tr`)
is the default and the native x-only mapping for nostr keys — the
x-only pubkey is used directly as the taproot internal key, yielding a
key-path-only P2TR output. Non-taproot script types (`p2pkh`,
`p2wpkh`, `p2sh-p2wpkh`) use the BIP-340 even-y `02‖x` compressed
form of the x-only pubkey.

For `nsec` inputs, the secret is **normalized to even-y** (BIP-340): if
`d·G` has odd y, the toolkit uses `n−d` instead so the emitted WIF
controls the emitted address. A `notice:` is printed on stderr when
the normalization negates the key.

### Synopsis

```sh
mnemonic nostr (--pubkey <PUBKEY> | --secret <SECRET> | --secret-file <FILE> | --secret-stdin) [OPTIONS]
```

### Flags

| Flag | Purpose |
|---|---|
| `--pubkey <PUBKEY>` | Public key: `npub1…` (NIP-19 bech32) or 64-hex x-only. Emits watch-only outputs (no WIF) |
| `--secret <SECRET>` | Secret key: `nsec1…` (NIP-19 bech32) or 64-hex scalar. Adds WIF + `electrum:` line (non-taproot script types only). SECRET — leaks via argv; use `--secret-stdin`, `--secret-file` or `--secret @env:VAR` |
| `--secret-file <SECRET_FILE>` | Read the secret key from a file (avoids argv exposure). `-` reads stdin; a file named `-` is `./-`. A file that cannot be read is `32` (`nostr: cannot read the --secret-file file: <reason>`), one that is not UTF-8 `2`. |
| `--secret-stdin` | Read the secret key from stdin (avoids argv exposure) |
| `--script-type <SCRIPT_TYPE>` | Address/descriptor script type: `p2pkh` / `p2wpkh` / `p2sh-p2wpkh` / `p2tr`. Defaults to `p2tr` when neither this nor `--all-script-types` is given |
| `--all-script-types` | Emit descriptor + address for all four script types (`p2tr`, `p2wpkh`, `p2sh-p2wpkh`, `p2pkh`) |
| `--network <NETWORK>` | Bitcoin network — affects address HRP and WIF version byte. One of `mainnet` / `testnet` / `signet` / `regtest` (default `mainnet`). A nostr key names no network, so after the output-class advisory the run says which network it used: with no `--network`, `warning: nothing here names a network and no --network was given: read as mainnet. ...`; with a test `--network`, `warning: this run is on <net>, a test network, because --network says so; ...` |
| `--json` | Emit JSON instead of the human-readable block |
| `--import <IMPORT>` | Append a ready-to-paste Bitcoin Core `importdescriptors` recipe for the derived address(es). `readonly` = watch-only (the pubkey descriptor). `spending` / `both` are reserved for a future cycle (rejected with a "deferred" message) |
| `--timestamp <TIMESTAMP>` | Bitcoin Core rescan anchor for `--import`: `now` or unix seconds. Default `0` (rescan from genesis to discover an existing key's funds) |
| `--help` | Print help |

### Bitcoin Core import (`--import readonly`)

With `--import readonly`, an `import:` line is appended carrying a ready-to-paste
**watch-only** `importdescriptors` recipe built from the address descriptor(s)
(`active: false`, `internal: false`, `timestamp` from `--timestamp`, default `0`).
With `--all-script-types`, one array carries all four watch-only descriptors —
paste it once to watch every address type.

```text
$ mnemonic nostr --pubkey npub10elfcs4fr0l0r8af98jlmgdh9c8tcxjvz9qkw038js35mp4dma8qzvjptg --script-type p2wpkh --import readonly
  …
  import:      importdescriptors '[{"active":false,"desc":"wpkh(02…)#csum","internal":false,"timestamp":0}]'
```

Paste the single-quoted array into Bitcoin Core: `bitcoin-cli importdescriptors '<array>'`.
Only the **public** descriptor is emitted (no private key); a *spending* recipe
(embedding the WIF) is deferred to a future cycle.

Exactly one of `--pubkey` / `--secret` / `--secret-file` / `--secret-stdin`
is required (clap arg-group; missing/multiple → exit 64).

### Secret-handling notes

- `--secret` passes the key via process arguments, which are visible in
  `/proc/$PID/cmdline` and `ps` output, so an inline `--secret <value>` is
  refused at exit 8 before the command line is parsed (see
  [Secret material on argv is REFUSED](#argv-refusal)). With
  `--allow-argv-secret` it runs and the toolkit warns:
  `warning: secret material on argv (--secret) — pipe via --secret-stdin
  to avoid /proc/$PID/cmdline exposure`. Prefer `--secret-stdin` or
  `--secret-file` in scripts and when a shoulder-surfing observer is a
  concern.
- WIF output is secret material. The toolkit always emits:
  `warning: stdout carries private key material (can spend) — encrypt it (e.g. '| age -e ...')`.

### The `electrum:` line

For `nsec` inputs, each non-taproot output row includes an `electrum:` line
of the form `<prefix>:<WIF>`, where `<prefix>` mirrors the Electrum import
convention (per Electrum's `WIF_SCRIPT_TYPES` in `bitcoin.py`). Taproot
(`p2tr`) has no Electrum WIF-import path — Electrum's `WIF_SCRIPT_TYPES`
has no `p2tr` entry — so no `electrum:` line is emitted for `p2tr`.

| Script type | Electrum prefix |
|---|---|
| `p2tr` | — (Electrum has no taproot private-key import) |
| `p2wpkh` | `p2wpkh:` |
| `p2sh-p2wpkh` | `p2wpkh-p2sh:` |
| `p2pkh` | `p2pkh:` |

Paste the `electrum:` value into Electrum ▸ Wallet ▸ Private Keys ▸ Import
to sweep the address into an Electrum wallet of the matching script type.

### Worked example — `npub` (watch-only, default `p2tr`)

```sh
mnemonic nostr --pubkey npub10elfcs4fr0l0r8af98jlmgdh9c8tcxjvz9qkw038js35mp4dma8qzvjptg
```

Stdout:

```{.text include="41-nostr-npub.out"}
PLACEHOLDER — generated from transcripts/41-nostr-npub.out at build
```

The same key, all four script types:

```sh
mnemonic nostr --pubkey npub10elfcs4fr0l0r8af98jlmgdh9c8tcxjvz9qkw038js35mp4dma8qzvjptg \
  --all-script-types
```

```{.text include="41-nostr-npub-all.out"}
PLACEHOLDER — generated from transcripts/41-nostr-npub-all.out at build
```

Note that `p2tr` uses the bare x-only key, while `p2wpkh`, `p2sh-p2wpkh`,
and `p2pkh` use the BIP-340 even-y `02‖x` compressed form
(`027e7e9c42…`).

### Worked example — `nsec` via stdin

```sh
echo 'nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5' \
  | mnemonic nostr --secret-stdin
```

Stdout:

```text
nostr key (secret)
  x-only:      7e7e9c42a91bfef19fa929e5fda1b72e0ebc1a4c1141673e2794234d86addf4e
  script-type: p2tr
  descriptor:  tr(7e7e9c42a91bfef19fa929e5fda1b72e0ebc1a4c1141673e2794234d86addf4e)#548pk2gr
  address:     bc1pvvymzaajnverlq90cqupmtwep2txzarvvwqfs4p8jfvkepqaws5scnww04
  wif:         Kzhcun32YwFnMsQGdJB5fyYTS84TmHb4hs4xQ6BL8ef94vvceGvP
```

Stderr:

```{.text include="41-nostr-nsec-stderr.out"}
PLACEHOLDER — generated from transcripts/41-nostr-nsec-stderr.out at build
```

(No argv warning because `--secret-stdin` was used.)

Note: taproot (`p2tr`) emits no `electrum:` line — Electrum has no taproot
private-key import path. Use `--script-type p2wpkh` to get the `electrum:`
hint for a SegWit address:

```sh
echo 'nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5' \
  | mnemonic nostr --secret-stdin --script-type p2wpkh
```

```text
nostr key (secret)
  x-only:      7e7e9c42a91bfef19fa929e5fda1b72e0ebc1a4c1141673e2794234d86addf4e
  script-type: p2wpkh
  descriptor:  wpkh(027e7e9c42a91bfef19fa929e5fda1b72e0ebc1a4c1141673e2794234d86addf4e)#qayh3r2k
  address:     bc1qgyrepq5ukvwl7z7z5lk0066wx6vz75pn9ww6pv
  electrum:    p2wpkh:Kzhcun32YwFnMsQGdJB5fyYTS84TmHb4hs4xQ6BL8ef94vvceGvP
  wif:         Kzhcun32YwFnMsQGdJB5fyYTS84TmHb4hs4xQ6BL8ef94vvceGvP
```

### Worked example — even-y normalization notice

When the raw nostr secret has odd y, the toolkit negates the scalar and
prints a notice:

```sh
mnemonic nostr --secret-stdin <<< '0000000000000000000000000000000000000000000000000000000000000006'
```

Stderr (in addition to the output-class advisory):

```{.text include="41-nostr-evenY-stderr.out" lines="1-1"}
PLACEHOLDER — generated from transcripts/41-nostr-evenY-stderr.out line 1 at build
```

The emitted WIF and address correspond to the normalized (even-y) key,
not the raw scalar, so `WIF → address` is always self-consistent.

### JSON output (`--json`)

`--json` emits a single JSON object on stdout:

```sh
mnemonic nostr --pubkey npub10elfcs4fr0l0r8af98jlmgdh9c8tcxjvz9qkw038js35mp4dma8qzvjptg \
  --json
```

```{.text include="41-nostr-json.out"}
PLACEHOLDER — generated from transcripts/41-nostr-json.out at build
```

For `nsec` inputs the object additionally carries `"wif": "<WIF>"` at the
top level and each non-taproot `outputs` entry includes
`"electrum": "<prefix>:<WIF>"` (taproot entries omit the `"electrum"` key).

---

## `mnemonic silent-payment` {#mnemonic-silent-payment}

Derive a [BIP-352](https://github.com/bitcoin/bips/blob/master/bip-0352.mediawiki) **Silent Payments** *receiver* static address from a seed-bearing secret. A silent payment address (`sp1…` mainnet, `tsp1…` testnet/signet/regtest) is published once; senders derive a unique on-chain output for each payment with no on-chain link and no sender↔receiver interaction.

```text
mnemonic silent-payment --secret <SEED> [OPTIONS]
mnemonic silent-payment --secret-stdin [OPTIONS]
```

The scan key is derived at `m/352'/<coin>'/<account>'/1'/0` and the spend key at `m/352'/<coin>'/<account>'/0'/0`; the base (unlabeled) address encodes the compressed pubkeys `B_scan ‖ B_spend`. A labeled address (`--label <m>`, m≥1) encodes `B_scan ‖ B_m` where `B_m = B_spend + hash_BIP0352/Label(b_scan ‖ m)·G`.

### Flags

| Flag | Purpose |
|---|---|
| `--secret <SEED>` | seed-bearing secret: BIP-39 phrase / ms1 / entropy-hex / master xprv. A single private key (WIF/minikey) is refused — it cannot derive `m/352'`. A non-master xprv/tprv (depth ≠ 0, e.g. an account-level key) is refused (exit 2). SECRET: leaks via argv; prefer `--secret-file`, `--secret-stdin` or `--secret @env:VAR` |
| `--secret-file <PATH>` | read the seed-bearing secret from a file (avoids argv exposure). `-` reads stdin; a file named `-` is `./-`. A file that cannot be read is `32` (`silent-payment: cannot read the --secret-file file: <reason>`), one that is not UTF-8 `2`. |
| `--secret-stdin` | read the seed-bearing secret from stdin |
| `--passphrase <P>` | BIP-39 mnemonic-extension passphrase ("25th word"). Applies to phrase / ms1 / entropy-hex inputs; **ignored (with a warning) for an xprv input** (the xprv is already the master). SECRET: leaks via argv; prefer `--passphrase -` / `--passphrase-stdin` (stdin) or `--passphrase @env:VAR` |
| `--passphrase-stdin` | read the BIP-39 passphrase from stdin (whitespace-preserving — significant PBKDF2 salt). Mutually exclusive with `--passphrase`, and with `--secret-stdin` (one stdin per invocation) |
| `--passphrase-exact` | use the passphrase exactly as given, a space at an end included; without it such a passphrase is refused (exit 8). A passphrase outside 1 to 100 printable ASCII characters is refused with or without it |
| `--network <mainnet\|testnet\|signet\|regtest>` | mainnet → `sp` address + coin-type 0; testnet/signet/regtest → `tsp` address + coin-type 1 (default mainnet). An xprv/tprv `--secret` of the other network (including against the default) is refused (exit 8, nothing written); phrase/ms1/entropy-hex secrets mint the master at `--network` |
| `--account <N>` | BIP-32 account index `m/352'/coin'/<account>'/…` (default 0); must be below 2147483648 (2^31), else refused (usage error, exit 64) |
| `--label <m>` | emit a labeled address for label m (repeatable); **m≥1**. `--label 0` is refused — m=0 is the reserved BIP-352 change label and must never be published |
| `--change-address` | also emit the BIP-352 **m=0 change address** — for the wallet's OWN change detection ONLY; **never hand it out as a receiving address** (additive; the base address is still emitted) |
| `--json` | emit a JSON envelope instead of the human-readable block |
| `--help` | print help |

### Output

The address(es) and the scan/spend **public** keys are publishable — hand the base address to senders. The command also emits the **scan private key** (`b_scan`, the *online / hot* key a watch-server uses to scan) and the **spend private key** (`b_spend`, the *COLD* key with full spending authority) behind the `warning: stdout carries private key material` advisory (the secret is `mlock`-pinned + zeroized). Treat them differently: never paste `b_spend` into a scanning service.

A BIP-39 `--passphrase` derives the address for the *passphrase-protected* wallet (a different wallet than the no-passphrase default); whitespace in the passphrase is significant. `--change-address` adds the m=0 change address (with a `change_address_warning` in the JSON envelope) — it is the receiver's own change-detection address and must never be published; `--label 0` remains refused as the separate publish-path guard.

### Scope

This derives the **receiver** address only. **Sender** output construction (which needs the sender's input private keys + ECDH) and **chain scanning** (which needs blockchain data) are out of scope — `mnemonic` has no transaction inputs, no chain access, and does not sign.

---

## `mnemonic addresses` {#mnemonic-addresses}

List a wallet's receive/change addresses (batch). The watch-only complement to `export-wallet --range` and the multi-address sibling of `convert --to address`. Read-only public derivation — **no private keys reach stdout, and `mnemonic` never signs.**

```text
mnemonic addresses --from <SOURCE> --address-type <T> [--account <N>] \
                   [--count <N> | --range <A,B>] [--chain <receive|change|both>] \
                   [--network <NET>] [--passphrase <V> | --passphrase-stdin] [--passphrase-exact] \
                   [--language <L>] [--json]
```

`--from` accepts an account `xpub=` (derived directly) or a seed source (`phrase=` / `entropy=` / `seedqr=` / `electrum-phrase=`). For a BIP-39 seed source, `--address-type` selects the BIP-44/49/84/86 account path (`p2pkh`→44', `p2sh-p2wpkh`→49', `p2wpkh`→84', `p2tr`→86') at `m/<purpose>'/<coin>'/<account>'`, and the addresses are `m/<chain>/<index>` under it. For an `xpub=` source the xpub *is* the account key, so `--account` / `--passphrase` do not apply (supplying them is an error). An `xpub=` in a SLIP-0132 spelling (`zpub`, `ypub`, …) is the same key; its prefix names a script, and an `--address-type` of another script is refused (exit 2). Secret values support `@env:VAR` and `-` (stdin).

`electrum-phrase=` (v0.47.0+) derives Electrum's **own** native-seed addresses (NOT BIP-39/BIP-44): `PBKDF2-HMAC-SHA512(seed, "electrum"+passphrase, 2048)` → BIP-32 root → for a **standard** seed `m/<chain>/<index>` (P2PKH), for a **segwit** seed `m/0'/<chain>/<index>` (P2WPKH). The script type and derivation are **fixed by the Electrum seed version**, so `--address-type` must match it (`p2pkh` for standard, `p2wpkh` for segwit — a mismatch is refused), `--account` does not apply (refused if non-zero), and `--language` is ignored (the seed is stretched from the raw phrase string, not decoded via a wordlist). 2FA seeds (versions 101/102) are refused. A seed from **before Electrum 2.0** (12 or 24 words that are all in its old list, or its hex form) is refused by name, exit 2: it makes other keys. Some of these are also valid as a seed of a later version; the refusal then names both kinds and shows no address of either. The seed is not wrong: open it in Electrum. `--passphrase` is the Electrum seed-extension passphrase. The `<chain>` is `0` (receive) / `1` (change) per `--chain`, as in Electrum.

### Flags

| Flag | Purpose |
|---|---|
| `--from <SOURCE>` | `xpub=<v>` \| `phrase=<v>` \| `entropy=<hex>` \| `seedqr=<digits>` \| `electrum-phrase=<v>`; `@env:VAR` / `-` (stdin) for secret values |
| `--address-type <T>` | `p2pkh` \| `p2sh-p2wpkh` \| `p2wpkh` \| `p2tr` (required; selects the account path for BIP-39 seed sources and the render type. For `electrum-phrase=` it must match the seed version: `p2pkh` standard / `p2wpkh` segwit) |
| `--account <N>` | account index for BIP-39 seed sources (default 0; not applicable to `xpub=` or `electrum-phrase=`); must be below 2147483648 (2^31), else refused (usage error, exit 64) |
| `--count <N>` | number of addresses per chain, from index 0 (default 10); conflicts with `--range` |
| `--range <A,B>` | inclusive index range `A..=B`; conflicts with `--count` |
| `--chain <receive\|change\|both>` | which chain(s) to list (default `receive`) |
| `--network <NET>` | `mainnet` \| `testnet` \| `signet` \| `regtest`. Defaults to mainnet; an xpub of another class is refused (exit 8) |
| `--passphrase <V>` | BIP-39 passphrase (seed sources); `-` reads stdin, `@env:VAR` the environment |
| `--passphrase-stdin` | read the BIP-39 passphrase from stdin (conflicts with `--passphrase`) |
| `--passphrase-exact` | use the passphrase exactly as given, a space, tab or byte-order mark at an end included; without it such a passphrase is refused (exit 8), for an `electrum-phrase=` source too, although Electrum itself drops a space or tab at an end. One outside 1 to 100 printable ASCII characters is refused with or without it, but taken for an `electrum-phrase=` source |
| `--language <L>` | BIP-39 wordlist language for `phrase=` (default `english`); `seedqr=` requires `english`; ignored for `electrum-phrase=` (the Electrum seed is stretched from the raw phrase string, not decoded via a wordlist); one other than `english` is refused with `xpub=` (exit 64) |
| `--json` | emit a JSON envelope instead of the text rows |
| `--help` | print help |

`--count`/`--range` indices are bounded by the BIP-32 normal-index ceiling (`< 2^31`); an out-of-range request is rejected (never a panic).

### Worked example

```sh
mnemonic addresses --from xpub=xpub6BmeGmRo4LosAcU21HDaGcvtaQ7GrqQcY48nBkE22qM6KVwQUjRJ1BGzk84SFVHgLcd61Vcnhr8petHexjjn5WbQ9PriVrRhphw4oCp2z6a \
  --address-type p2wpkh --count 3
```

```{.text include="41-addresses-xpub.out"}
PLACEHOLDER — generated from transcripts/41-addresses-xpub.out at build
```

### Output

Text mode prints two-space-indented `<index>  <address>` rows; with `--chain both` rows are grouped by a `receive (m/0/i):` / `change (m/1/i):` header. JSON mode emits `{ "schema_version": "1", "source", "address_type", "network", "account"?, "addresses": [ { "chain", "index", "address" }, … ] }` (`account` is present only for seed sources). Because the addresses are derived keys, the non-English wordlist advisory does **not** fire here (the language is already baked into the derivation).

---

## `mnemonic decode-address` {#mnemonic-decode-address}

Decode a Bitcoin address string into its facts: the network(s) it is valid for, script type, witness version, and scriptPubKey. Public-data utility — no secrets, no key material; the inverse of `convert --to address`.

```text
mnemonic decode-address <ADDRESS> [--json]
```

The address layer cannot disambiguate testnet / testnet4 / signet (shared `tb1` and base58 prefixes), so `networks` reports the full set the address is valid for; `regtest` (`bcrt1`) is distinct.

### Flags

| Flag | Purpose |
|---|---|
| `<ADDRESS>` | the address to decode (positional); P2PKH / P2SH / P2WPKH / P2WSH / P2TR, any network |
| `--json` | emit a JSON envelope instead of the human-readable block |
| `--help` | print help |

### Output

`networks` (the valid-for set), `script_type` (`p2pkh`/`p2sh`/`p2wpkh`/`p2wsh`/`p2tr`), `witness_version` (segwit only; absent for legacy), and `script_pubkey` (hex). An unparseable address exits non-zero.

---

## `mnemonic verify-message` {#mnemonic-verify-message}

**Verify** a Bitcoin message signature (verification only — `mnemonic` never signs). Two formats are supported and partition cleanly by address type:

- **legacy** "Bitcoin Signed Message" (the `signmessage`/`verifymessage` format) — **P2PKH only**.
- **[BIP-322](https://github.com/bitcoin/bips/blob/master/bip-0322.mediawiki) simple** — **P2WPKH / P2SH-P2WPKH / P2TR** (key path) and **P2WSH** with a plain multisig. The signature is read with its prefix `smp`, which the BIP requires, and without it, as older tools write it.

```text
mnemonic verify-message --address <ADDR> --message <MSG> --signature <B64> [--format <auto|legacy|bip322>]
mnemonic verify-message --address <ADDR> --message-stdin --signature <B64>
```

With `--format auto` (default) the format is chosen by address type: P2PKH → legacy, segwit/taproot → BIP-322. `--format legacy` on a non-P2PKH address is refused (legacy verification is P2PKH-only).

### Flags

| Flag | Purpose |
|---|---|
| `--address <ADDR>` | the address the message was signed by |
| `--message <MSG>` | the signed message, inline (exact bytes) |
| `--message-file <PATH>` | read the message from a file (a single trailing newline is stripped). `-` reads stdin; a file named `-` is `./-`. |
| `--message-stdin` | read the message from stdin (a single trailing newline is stripped) |
| `--signature <B64>` | the signature: a 65-byte recoverable signature in base64 (legacy), or a BIP-322 simple signature, with or without its prefix `smp` |
| `--format <auto\|legacy\|bip322>` | signature format (default `auto` — legacy for P2PKH, BIP-322 otherwise) |
| `--json` | emit a JSON envelope instead of the human-readable line |
| `--help` | print help |

Exactly one of `--message` / `--message-file` / `--message-stdin` is required.

### Exit codes

A **valid** signature exits 0. A cleanly-decoded signature that simply does **not** verify exits 1 with the structured `valid: false` result on stdout (no error on stderr). Malformed input — a bad address, a signature that cannot be read (cut off, or not base64), or `--format legacy` on a non-P2PKH address — exits 2 with an error on stderr.

A signature of a form that this tool does not check exits 2 too, with `error: … not checked: <why>. The signature may be valid; check it with a tool that knows this form`. That says nothing about the signer, and the answer is never `INVALID`.

### Scope

Verification only. Signing is out of scope. Not checked (exit 2): the BIP-322 *full* form (prefix `ful`) and proofs of funds (`pof`); a taproot **script path** or annex; a P2WSH script other than a plain multisig; an uncompressed key; and an old-style 65-byte signature for an address that is not P2PKH.

---

## `mnemonic verify-nonce` {#mnemonic-verify-nonce}

An unreadable input file gives `<flag>: cannot read file: <error>` (exit 32).
The message leaves out the path.

**Check a signing device's nonces.** Give it a *test* seed and the PSBT
the device signed; it derives each signing key, re-signs each message
with libsecp256k1 under every recognised deterministic scheme, and
compares the device's signature with the expected one byte for byte.
It reports the expected and the observed nonce (public values by
default) and a verdict per signature.

Every signature uses a one-time secret number, the nonce. A device that
chooses its nonces can hide your seed in them: as few as two signatures
can carry a whole seed (the "Dark Skippy" attack), in transactions that
look normal. A deterministic nonce leaves the device nothing to choose.
The check means something only for deterministic schemes: RFC 6979 for
ECDSA (legacy and segwit v0, with or without low-R grinding) and BIP 340
with all-zero auxiliary data for Schnorr (taproot).

```text
mnemonic verify-nonce --from phrase=- --psbt signed.psbt --unsigned-psbt mine.psbt [OPTIONS]
mnemonic verify-nonce --from phrase=- --unsigned-psbt mine.psbt --signed-tx signed.hex [OPTIONS]
mnemonic verify-nonce --from phrase=- --psbt signed.psbt [OPTIONS]   # weaker: never exits 0
```

**Use a fresh test seed** made outside the tool (never "abandon … about"
or a BIP test-vector seed, which a device could special-case), and never
your real seed: the seed is read in full and `--show-nonce` prints
secrets.

**Who supplies what.** The device's file (`--psbt` or `--signed-tx`)
supplies only signatures. Every expectation — the requested sighash
type, the UTXO amounts and scripts, redeem / witness / leaf scripts,
derivation records, the taproot merkle root, the unsigned transaction —
comes from `--unsigned-psbt`, the PSBT you gave the device. The two
PSBTs are compared map by map as sets of key-value pairs (key order does
not matter). Fields the device added are accepted only when bound data
fixes their value (a `non_witness_utxo` that hashes to the prevout, a
redeem script that hashes to the scriptPubKey, a seed derivation record
that re-derives to its key, …), and then the run cannot exit 0
(`device-completed-psbt`): *whether* a device fills a field in is itself
a free choice. Any other change is exit 2 (`device-altered-psbt`). To
reach 0 with a signer that fills PSBTs in (Bitcoin Core does), give it a
PSBT your coordinator already completed (Core: `walletprocesspsbt` with
`sign=false`, `bip32derivs=true`). A device that finalizes the PSBT
always gets 4 (`device-finalized-psbt`); sign without finalizing, or
extract the device's transaction and pass it as `--signed-tx` with your
`--unsigned-psbt`.

Signatures your `--unsigned-psbt` already holds (a cosigner's) must come
back unchanged, on every input, including those outside `--input`;
changed or dropped is 2. A held cosigner signature left out of a final
stack is 4 (`cosigner-signature-omitted`) when the threshold had room
for it beside the seed's own keys; when every slot is taken by a seed
key the operator's PSBT asks to sign (a 2-of-3 holding two seed keys),
the drop is forced and not counted.

### Flags

| Flag | Purpose |
|---|---|
| `--from <node>=<value>` | **Required.** The test seed: `phrase=`, `entropy=`, `ms1=` or `seedqr=`, as on `restore`. The value is `-` (stdin) or `@env:VAR`; a literal phrase, entropy or seedqr on argv is refused (exit 8) unless `--allow-argv-secret`; a literal `ms1=` card is used as given, with a warning |
| `--passphrase <-\|@env:VAR>` | BIP-39 passphrase, as on `restore` (`-` reads stdin) |
| `--passphrase-stdin` | read the BIP-39 passphrase from stdin |
| `--passphrase-exact` | use the passphrase exactly as given; without it spaces, tabs and a byte-order mark at its ends are removed, with a note (see [How `--passphrase` is read](#how---passphrase-is-read-every-subcommand)) |
| `--language <LANG>` | BIP-39 wordlist for `phrase=` / `seedqr=` (default english) |
| `--psbt <FILE\|->` | the PSBT the device returned (signature source). BIP 174 PSBT v0, binary (sniffed by its first five bytes before any whitespace handling) or base64 (surrounding whitespace trimmed). A PSBT v2 (BIP 370) is refused by name (2). Exactly one of `--psbt` / `--signed-tx` is required (64 otherwise) |
| `--unsigned-psbt <FILE\|->` | the PSBT you gave the device: the source of every expectation. Its unsigned transaction must equal the device PSBT's (with `--signed-tx`: the same ntxid). Required with `--signed-tx` (64 without it) |
| `--signed-tx <FILE\|->` | the signed transaction the device returned, hex; its scriptSigs and witnesses are the signature source |
| `--origin-path <[@i=]PATH>` | master-to-key path for a key the PSBT has no derivation record for. Bare `PATH`: tried for every input; `@i=PATH`: input *i* only. Repeatable, also several for one input (a multisig holding two seed keys). Malformed: 2. A path that disagrees with the PSBT's own record for that key: 2 |
| `--input <i>` | repeatable: check only these inputs. Not a number: 64; out of range: 2, before any report |
| `--variant <auto\|rfc6979\|rfc6979-low-r\|bip340-zero-aux>` | the expected scheme (default `auto`, below) |
| `--show-nonce` | also print the nonce scalars k (expected and observed). A nonce with its signature reveals the private key, so stderr then carries the private-key-material advisory; the exit code is unchanged |
| `--json` | one JSON object instead of the text report |
| `--no-explain` | leave out the explanation of the nonce types at the end of the report |
| `--help` | print help |

At most one input may come from stdin (`--from …=-`, `--passphrase -`,
`--passphrase-stdin`, `--psbt -`, `--unsigned-psbt -`, `--signed-tx -`);
two is a usage error (64).

### Verdicts

| Verdict | Meaning | Exit bit |
|---|---|---|
| `match` | identical to the run's deterministic expected signature | 0 |
| `mismatch` | valid, but not the expected signature; reason `sighash-not-requested`, `variant-inconsistent`, `variant-not-pinned`, `high-s`, `grind-not-first`, `path-not-requested`, or none (for example a random ECDSA nonce) | 1 |
| `unverifiable` | a taproot signature that is not the zero-aux one (BIP 340 recommends random aux, so nothing outside the device can predict its nonce) | 4 |
| `invalid-signature` | does not verify against its seed key and the sighash, or a 65-byte taproot signature ending `00` | 2 |
| `not-this-seed` | a verifying signature by a cosigner key of the input's script or leaf; on a taproot key path, only the key-path signature your `--unsigned-psbt` already held and likewise on an input of a single key (P2PKH, P2WPKH, P2SH-P2WPKH), which has no cosigner (any other signature there by a key the seed does not derive is 2, `unexpected-signature`); listed, not counted | — |
| `unsigned` | a seed key the operator's PSBT says should sign, left unsigned (which keys a device signs with is a free choice); stderr names it and how to get its signature | 4; the run is 2 when no seed signature was checked |

**The sighash type.** The requested type is the input's `sighash_type`
in `--unsigned-psbt`; absent, it is ALL for ECDSA and DEFAULT (a 64-byte
signature) for taproot. A signature of any other type is `mismatch`
(`sighash-not-requested`) whatever its nonce.

**The ECDSA variant.** An ECDSA signature is *deciding* when its
counter-0 RFC 6979 signature has a high r: then plain RFC 6979 and
low-R grinding expect different signatures. Under `--variant auto` the
variant is inferred from the deciding signatures and printed, with a
line telling you to pin it (`--variant rfc6979-low-r`) on later runs:
only a pinned variant closes the choice across runs. Deciding
signatures that disagree are all `mismatch` (`variant-inconsistent`).
Under a pinned variant, a deciding signature equal to the other
variant's expectation is `variant-not-pinned`. Low-R grinding is
recognised only at the first counter that yields a low r; a later
counter is `grind-not-first`. `--variant bip340-zero-aux` turns a
taproot `unverifiable` into `mismatch`.

### Exit codes

The constellation's summable exit codes; bits combine (a mismatch plus
an unverifiable signature is 5).

| Code | When |
|---|---|
| 0 | at least one signature checked, and every one `match` |
| 1 | at least one `mismatch` |
| 2 | an `invalid-signature` or an input error (`device-altered-psbt`, `unexpected-signature`, `unexpected-witness-data`, `derivation-mismatch`, `merkle-root-missing`, `no-key-info`, a binding failure, a missing prevout, OP_CODESEPARATOR, an uncompressed key, a leaf version other than 0xc0); a malformed PSBT or transaction; a different ntxid; PSBT v2; no signature from this seed (stderr gives the computed master fingerprint: check the passphrase); no seed signature checked because the PSBT or transaction lacks them (every seed key `unsigned`); `--origin-path` disagreeing with a record; `--input` out of range |
| 4 | an `unverifiable`, or an `unsigned` beside a checked signature; every run without `--unsigned-psbt`; any of the notes `device-completed-psbt`, `utxo-from-device`, `record-from-device`, `cosigner-signature-omitted`, `device-finalized-psbt`, `partial-leaf-set`, `unsupported-script-shape` |
| 8 | a secret on argv (nothing is read or printed) |
| 32 | an unreadable file, an unwritable stdout |
| 64 | a bad command line, two stdin readers, neither or both of `--psbt` / `--signed-tx`, `--signed-tx` without `--unsigned-psbt` |
| 101 | a bug (for example the low-R loop's cap of 256 reached) |

Nothing checked is exactly 2: never 0, and a note still listed adds no 4. A malformed PSBT or another whole-run
failure prints the error only, with no report. An input error stops
that input only; the others are still reported. The JSON `exit_code`
field equals the process exit.

A missing seed signature is named on stderr, in text and JSON mode:

```text
verify-nonce: nothing checked: no seed key has signed (master fingerprint <fp>)
verify-nonce: missing signature: input <i>, key <pubkey> (<origin path>)
verify-nonce: to get a missing signature, sign the PSBT with the device that holds that key and give the PSBT it returns as --psbt (or its transaction as --signed-tx, with --unsigned-psbt)
```

With some signature checked, the first line is left out and the run
adds 4. With no `unsigned` key (a wrong seed or passphrase) stderr
instead says `verify-nonce: no signature from this seed was found (master
fingerprint <fp>); check the seed, the passphrase and --origin-path`.

### What a pass proves, and what it cannot

With `--unsigned-psbt` and a pinned `--variant`, a `match` proves the
device produced the one signature the scheme allows for the requested
sighash, so that signature carries no hidden bits. Under `auto`, a
single run proves the signatures are consistent with one deterministic
scheme.

It does **not** prove: behaviour on other seeds, networks, amounts or
later signatures; that a published test seed is not special-cased;
anything about your real seed; the absence of other leak channels
(change, fee, SD card, QR, USB, radio); on a taproot input with a seed
internal key, whether the device also signed every leaf; without
`--unsigned-psbt`, that the amounts, scripts and transaction are the
ones you sent (they are then the device's word, and the run exits 4);
malice on a mismatch; anything for random-aux taproot signing. Treat a
match as a measurement, never as a certificate.

### Output

Text: one block per signature (input, script type, algorithm, sighash,
origin path; the key; expected and observed r or R; the verdict and its
reason), the variant line, any notes, the summary, then the explanation
of the eight nonce types (`nonce`, `rfc6979`, `rfc6979-low-r`,
`ecdsa-other`, `bip340-zero-aux`, `bip340-random-aux`, `sighash`,
`scope`), each marked `[seen]` when it occurred in the run.

```text
input 0  p2wpkh  ecdsa  SIGHASH_ALL  m/84h/1h/0h/0/3
  key         02…
  expected r  a1…  (rfc6979-low-r, counter 2)
  observed r  a1…
  verdict     match
variant: rfc6979-low-r (inferred from 1 deciding signature); pin --variant rfc6979-low-r on later runs
summary: 1 signature from this seed; 1 match, 0 mismatch, 0 unverifiable, 0 invalid, 0 unsigned, 0 not this seed
```

JSON (`--json`): `verb`, `variant` (`requested`, `inferred`,
`deciding`), `fingerprint`, `signatures` (each with `input`,
`script_type`, `algorithm`, `sighash_type`, `origin_path`, `pubkey`,
`expected_nonce`, `observed_nonce`, `variant`, `grind_counter`,
`verdict`, `reason`, and `expected_k` / `observed_k` only with
`--show-nonce`), `inputs` (the input- and map-level errors), `summary`,
`notes`, `note_details`, `explanations` (absent under `--no-explain`)
and `exit_code`.

### Scope

PSBT v0 only; PSBT v2, anti-exfil signing sessions and MuSig2 are out of
scope. Taproot script-path leaves must be version 0xc0; a script with
OP_CODESEPARATOR is refused; an annex is refused as unexpected witness
data. A final stack (from `--signed-tx` or a finalized device PSBT)
of a shape the verb checks must be a valid satisfaction, else 2
`unexpected-witness-data`:

- scriptSig pushes are minimally encoded (a PUSHDATA1 where a direct
  push would do is refused);
- `m … n OP_CHECKMULTISIG`: the empty dummy, then exactly m distinct
  signatures in the keys' order; `<key> OP_CHECKSIG`: exactly one
  signature;
- tapscript `pk(K)` and `multi_a(m, …)` leaves: one element per key,
  empty only for a key that did not sign, exactly m signatures, each in
  its own key's slot.

For any other script or leaf shape (a miniscript `or_d`,
`and_v(v:pk(K),older(N))`, …) the satisfaction is not checked: its
signatures still get their verdicts, but its other elements are not
judged, so the run gets 4 with the note `unsupported-script-shape`.
Final data already in your `--unsigned-psbt` (an input another
wallet finalized) must come back byte for byte, else 2
`device-altered-psbt`. A legacy input (P2PKH and bare P2SH alike)
needs its `non_witness_utxo`, since a legacy sighash commits to neither
the amount nor the spk.

The JSON `notes` may also carry `legacy-sighash-single-bug`: a legacy
SIGHASH_SINGLE signature on an input with no matching output signs the
constant 1 (the consensus bug), and the note says the message was that
constant. It does not change the exit code.

---

## `mnemonic gui-schema`

Emit the SPEC §7 machine-readable schema of every existing
subcommand's flag surface as JSON to stdout. Companion to the
`mnemonic-gui` v0.2 schema-mirror contract — the GUI consumes this
output to render forms.

The schema is generated by walking the clap-derive `Command` tree
via `clap::CommandFactory`; the `gui-schema` subcommand itself is
filtered out (self-reference suppression).

### Synopsis

```sh
mnemonic gui-schema
mnemonic gui-schema --classify-descriptor <DESCRIPTOR>
```

### Flags

| Flag | Purpose |
|---|---|
| `--classify-descriptor <DESCRIPTOR>` | diagnostic: print `canonical` or `non-canonical` for `<DESCRIPTOR>` per md-codec's canonical-origin table; suppresses JSON schema |
| `--help` | print help |

### `--classify-descriptor`

When `--classify-descriptor <DESCRIPTOR>` is supplied, the JSON schema
is suppressed and a single line is printed to stdout:

- `canonical\n` (exit 0) — the descriptor maps to one of the canonical
  shapes in md-codec's `canonical_origin` table (`pkh / wpkh / tr (keypath-only) /
  wsh(multi|sortedmulti) / sh(wsh(multi|sortedmulti))`); its origin path is
  inferred from BIP-44/49/84/86 or BIP-48 conventions.
- `non-canonical\n` (exit 0) — the descriptor parses but does not map to a
  canonical shape. The `mnemonic bundle` default-path inference per
  SPEC §4.12.b applies (`m/48'/<coin>'/<account>'/2'` for `wsh(...)`,
  `m/48'/<coin>'/<account>'/1'` for `sh(wsh(...))`, BIP-87
  `m/87'/<coin>'/<account>'` for any other `sh(...)` and for `tr(...)`,
  when the descriptor has two or more keys; a single-key descriptor gets no
  default and `bundle` refuses it without an origin; see
  "Non-canonical descriptor mode" under `mnemonic bundle`).
- exit 2 with empty stdout — descriptor failed to parse
  (`DescriptorParse` error variant).

```sh
$ mnemonic gui-schema --classify-descriptor 'pkh(@0)'
canonical
$ echo $?
0
$ mnemonic gui-schema --classify-descriptor 'wsh(andor(pkh(@0),after(12000000),pk(@1)))'
non-canonical
$ echo $?
0
$ mnemonic gui-schema --classify-descriptor 'this is not a descriptor'
$ echo $?
2
```

This is the toolkit-side authority used by `mnemonic-gui` v0.8.1 (and
later) to detect non-canonical descriptors and surface the appropriate
default-path-inference banner + slot-editor placeholder. The drift gate
at `mnemonic-gui/tests/canonicity_drift.rs` pins agreement between the
GUI's regex classifier and this toolkit verdict on every canonicity-corpus
fixture.

### Output shape

```json
{
  "version": 5,
  "cli": "mnemonic",
  "subcommands": [
    {
      "name": "bundle",
      "flags":       [ {"name": "--network", "required": true, "kind": "dropdown", "choices": ["mainnet","testnet","signet","regtest"]} ],
      "positionals": []
    }
  ]
}
```

`kind` is one of `text` / `boolean` / `number` / `dropdown` / `path`.
`choices` is non-null only when `kind == "dropdown"`. A flag or a
positional whose value is a secret has `"secret": true`; `--from` and
`--slot` have not, because there the value says what it is (`phrase=`,
`xpub=`). `conditional_rules` name the flags that another flag requires or
rules out, and `default_value` a flag's default. Complex
GUI-side variants (NodeValueComposite, TaggedOrIndexed, Range,
Timestamp) intentionally collapse to `"text"` upstream and are
re-parsed client-side per the SPEC §7 lossy-mapping contract.

---

## `mnemonic repair`

If a damaged md1 or mk1 string lost its separator `1` or shows `l` instead,
supply **all strings on that card** together on stdin with `--md1 -` or
`--mk1 -` and `--max-indel 1`.

BCH error-correct a corrupted m-format card (`ms1` / `mk1` / `md1` /
`mt1`). The `ms1`, `mk1` and `md1` formats share the BIP-93 codex32 BCH code family — regular
`BCH(93,80,8)` for data-parts of 14–93 symbols (every `ms1`, every
`md1`, and short `mk1` chunks), long `BCH(108,93,8)` for data-parts of
96–108 symbols (the xpub-bearing first chunk of typical `mk1`
emissions). Both codes correct up to four substitution errors per
chunk (singleton bound `t=4`).

Use cases include recovery of a corroded engraving (one or two letters
unreadable), salvage of a hand-copied card with a single typo, or
sanity-checking a freshly engraved card against its source bundle
before committing to steel.

### Synopsis

```sh
mnemonic repair [STRING|-]... [--ms1 [-|@env:VAR]] [--mk1 <MK1|->]... [--md1 <MD1|->]...
                [--mt1] [--in FILE] [--json] [--max-indel N] [--max-subst E]
                [--out FILE] [--elide-prefix] [--group-size N] [--separator S]
                [--allow-world-readable]
```

`repair` takes every format's strings: `ms1`, `mk1` and `md1` (with the
flags below, from `--in FILE`, or as positionals routed by their HRP),
and an `mt1` set with `--mt1`. `md repair`, `mk repair` and `mt repair`
are deprecated in favour of this verb. They are hidden only from the `md`,
`mk` and `mt` releases that follow the toolkit release carrying this verb;
from then on they still run, and print one `note:` line on stderr saying
so. Until then they are unchanged.

### Flags

| Flag | Purpose |
|---|---|
| `--ms1 <MS1>` | single `ms1` chunk to repair; use `-` to read one chunk from stdin; may be combined with `--mk1` / `--md1` (one HRP per card; per D35) |
| `--mk1 <MK1>` | one or more `mk1` chunks (repeating flag); use `-` to read chunks from stdin (one per line); may be combined with `--ms1` / `--md1` (one HRP per card; per D35) |
| `--md1 <MD1>` | one or more `md1` chunks (repeating flag); use `-` to read chunks from stdin (one per line); may be combined with `--ms1` / `--mk1` (one HRP per card; per D35) |
| `--json` | emit a single JSON envelope on stdout instead of the text-form repair report |
| `--max-indel <N>` | search up to N (0–4, default 0) insert/delete edits to recover a chunk that failed normal repair — a single character added (too long) or dropped (too short) during transcription; ms1/mk1/md1 |
| `--max-subst <E>` | also tolerate up to E (0–4, default 0) substitution errors alongside the indels; a recovery that used a substitution is printed as a VERIFY-ME candidate (exit 20), not a confident correction |
| `--mt1` | repair an `mt1` set (mixed case accepted and normalized to lowercase, unlike ms1, mk1 and md1) (a switch, no value): the set is the positionals and `--mt1=<value>` tokens, then the `--in FILE` lines; with neither, stdin (a lone `-` positional is allowed, but combining it with `--in FILE` under explicit `--mt1` exits 64). This runs the code `mt repair` runs and prints exactly its stdout, stderr and exit status, with `mnemonic repair` as the self-name. `--mt1` is alone in a call: with `--ms1`, `--mk1`, `--md1`, `--json`, `--max-indel` or `--max-subst` it exits `64`. Every positional and `--mt1=<value>` is a line of the one set (a bare `-` puts its stdin lines at its place), whatever its shape or length, then the `--in` lines; a positional that reads as `md1`, `mk1` or `ms1` is refused (`64`) with the "alone" text, and without `--mt1` typed so is a `-` or `--in` line routed as `md1`, `mk1` or `ms1` (`2`, after the read, naming its line). An `mt1` string, a prefix or a transaction among them is warned about, not refused. A call whose first positional or line begins `mt1` is an `mt1` call as if `--mt1` were given |
| `--in <FILE>` | read strings from FILE, one per line. Without `--mt1`, each line is routed by its HRP (`ms1`, `mk1`, `md1`) and combines with typed strings; a line that begins `mt1` makes the call an `mt1` call as if `--mt1` were given (a line in a file is not in shell history: no warning for it), and one that cannot be routed is refused by its line number and length, never by its text (`2`). A `--in` value that was already warned about as argv material prints its unopenable-file line alone. `--ms1` with no value reads the `ms1` from here. A file that cannot be read is `32` (`repair: cannot read the --in file: <reason>`); one that is not UTF-8 is `2` (`repair: the --in file is not UTF-8 text`). One leading byte order mark is dropped, except under `--mt1` with no positional. `-` reads stdin; a file named `-` is `./-`. |
| `--out <FILE>` | write the repaired `ms1` (with `--ms1`) or the repaired `mt1` set (with `--mt1`) to FILE, created `0600`; with `--ms1` stdout carries no report and no repaired `ms1` (as `ms repair --out`), `--json` prints only `schema_version`, `kind`, `verdict`, `not_a_card`, `share` and the corrected positions (for an `--max-indel` recovery, everything but `recovered`), and after the write stderr says `repair: wrote the private file. Corrected symbols: <n>`; with `--mt1` nothing goes to stdout; nothing is written when the repair fails or when the corrected `ms1` is neither a card nor a share this release reads (with `--mt1` the file is written as `mt repair` writes it), nor for an `--max-indel` candidate that needed a substitution (`--max-subst`) or for more than one candidate: stderr says why, and a run without `--out` shows them. Without `--ms1` or `--mt1` it is `64`; replacing an existing FILE prints `mnemonic: replaced <FILE>` (the path as a shell word) on stderr (with `--ms1`; under `--mt1` the pinned mt writer replaces an existing regular file and reports `mnemonic: replaced …` on stderr); FILE may not be stdout, under any name (a link to it included), nor `/dev/stderr` or a link to it, nor the `--in` file (`8`, judged before any read, also under `--mt1`, where `mt repair` is less strict) |
| `--elide-prefix` | (`--mt1` only, else `64`) print chunks 2 to n without the prefix they share with chunk 1, as `mt repair --elide-prefix` does |
| `--group-size <N>` | (`--mt1` only, else `64`) group each printed string into runs of N characters; `0` (the default) prints it whole |
| `--separator <S>` | (`--mt1` only, else `64`) the separator between groups: `space` (the default) or a run of whitespace without a newline; anything else is `64`. With `--group-size`, a control character other than a tab is `64` too |
| `--allow-world-readable` | (`--mt1` only, else `64`) allow writing the bearer set to a stdout file that other users can read; without it that is refused (`8`) before anything is read |
| `[STRING\|-]...` | positional strings routed by HRP (`mk1`, `md1`); a lone `-` reads routed lines from stdin (one stdin reader per call, else `64`). A positional `ms1` string is read as given, with a warning; an `mt1` string makes the call an `mt1` call (see `--mt1`), with the bearer warning; nothing is echoed |
| `--help` | print help |

**Secret and bearer strings do not belong on the command line.** Any
argument that reads as an `ms1` card (`ms1` and bech32 characters, 48 or more
in all, `ms1` included), an `mt1` string, or a raw transaction or PSBT (100
or more hex digits, `0x` or `0X` stripped, and PSBTs; only `verify-message
--message` takes such hex) is **accepted with a warning on every verb**,
never refused for being there (Batch 5/5b): it is used as given where the
verb reads such a value (an `ms1` as an ms1 input; an `mt1` string or prefix
on `repair`, as a line of the one mt1 set), the verb's normal output and exit
code stand, and stderr leads with one warning per such argument, naming only
its position and length, then the private channel for each kind, then one
history block (see [Secret material on argv](#argv-refusal)). Every argument is
judged: a positional, a flag's value (`--from xpub=…`, `--slot @0.xpub=…` and
the other public values included, on each `=`-separated part) and a dash-led
argument that names no flag (`-mt1…`). On `repair`, `inspect`,
`verify-bundle` and `xpub-search`, which route positionals by HRP, an `mt1`
prefix of any length is warned the same way. The override
`--allow-argv-secret` changes nothing for these. A positional with no
recognised HRP is refused (`2`) by position and length, never echoed; when
it could be an elided `mt1` chunk the refusal adds a hint and the history
block. If the unquoted groups of one grouped `mt1` string arrive as several
positionals, the reader's parse error stands and one line follows it: *if
these are groups of one string, quote them as one argument: `mnemonic repair
'<group> <group> …'`* (the angle-bracket words and the `…` are literal).
`--md1`/`--mk1` values whose HRP does not match name the HRP only when it is
a known one (`md`, `mk`, `ms`, `mt`, `mr`, `bc`, `tb`).

### Exit codes

`mnemonic repair --help` ends with the line *Exit status: 0, 64 or 101,
or the sum of: 2 an input is invalid; 4 verify the result before trusting
it; 8 refused; 16 a correction was applied or a damaged copy needs
re-cutting; 32 a file or device failed.*

| Code | Meaning |
|---|---|
| `0` | all chunks already valid (no repair applied; input echoed to stdout unchanged); also a clean but INCOMPLETE mk1 or md1 chunk set (a lone chunk of a larger card), echoed; for md1 a stderr line says the set is incomplete; also a clean distributed `ms1` share of a K-of-N set (see [ms1 shares](#mnemonic-repair-ms1-shares) below) |
| `16` | at least one chunk corrected AND self-verified (`REPAIR_APPLIED`) — mk1 (full `chunk_set_id` group reassembles) / **chunked** md1 (multi-chunk, or chunked-of-1 — content-id check passes), incl. a unique full-checksum `--max-indel` recovery that re-validates by reassembly (a non-chunked md1 indel cannot reassemble, so it is not among these — it exits 2); stdout = repair report + corrected chunks; also **a corrected mk1 or md1 chunk set that is INCOMPLETE** (a lone chunk of a larger card, or fewer chunks than the card's count): each chunk is corrected on its own and printed, and the rest of the set verifies the correction when it is reassembled, so it is not a no-oracle correction. An md1 set with a repeated index, an index past its count or more chunks than its count is not an incomplete set: it exits `2`; nor are mk1 short groups under different `chunk_set_id`s that together cover every index of one size (`2`, below) |
| `20` | ambiguous (multiple `--max-indel` candidates), **or a candidate required ≥1 substitution with no self-oracle** — **every `--ms1` substitution correction (Cycle F — see [ms1 substitution-correction demotion](#mnemonic-repair-ms1-substitution-demotion) below)**, **every non-chunked `--md1` single-string correction (v0.86.0 — see [md1 non-chunked demotion](#mnemonic-repair-md1-non-chunked-demotion) below)** — verify each before trusting; all candidates are printed |
| `22` | 16 + 4 + 2: a correction was applied, nothing checks it a second time, and this release cannot read the corrected string. This is an `ms1` whose payload does not decode or that is the secret share (index `s`) of a K-of-N set, a non-chunked `md1` or single-string `mk1` that does not decode, a corrected `mk1` chunk whose chunk header does not parse, or strings or a chunk set the version rule refuses (see [Strings of an unread version](#mnemonic-repair-md1-unreadable-version) below). The corrected string is still printed, with a `repair: error:` line on stderr (refused versions print `repair: corrected, but …` instead). `ms repair`, `md repair` and `mk repair` exit `22` on the same strings. If the reason is `md1 version N is not one this release reads (it reads 1)`, the card is from an earlier release, not a bad card: **keep it**, with the corrected strings, and read it with the programs that made it; this release has not checked the correction |
| `2` | unrepairable (per-chunk `RepairError`; e.g. `TooManyErrors`, `HrpMismatch`, `ReservedInvalidLength`, `UnsupportedCodeVariant`, or `--max-indel` exhausted without a recovery; strings of an unread version that need no correction or cannot be corrected); **or clean strings that are not a card** (nothing to correct, and the card does not decode: a clean mk1 string whose chunk header does not parse, a clean `ms1` secret share at index `s`) **or (mk1) chunks that are not one card's set** (an index given twice, an index outside the set, more chunks than the set declares, or chunks that disagree on its size; or short groups under different `chunk_set_id`s that declare one size and together cover every index of it, a suspected miscorrection of a set id or chunks of two cards mixed, clean or corrected; the reason is on stderr) **or (mk1 only, Cycle E) a COMPLETE corrected chunk set that fails cross-chunk reassembly** (`SetReassemblyMismatch` — the correction aliased to a different, wrong card; auto-repair does NOT apply it); also an mk1 card that breaks a key rule (for example a depth-0 key with a parent fingerprint), clean or corrected: the reason is on stderr and nothing is printed. See [mk1 set-level re-verify](#mnemonic-repair-mk1-set-level-reverify) |
| `32` | a file, stdin or stdout failed (stdout failure adds 32 to the code above) |
| `64` | a bad command line; nothing ran |

Strings of an incomplete `mk1` set that come from more than one key card are named as
such: `repair: INCOMPLETE mk1 chunk set. These strings are from 2 different key
cards. Supply the remaining strings to check the whole card.` With `--max-indel` the
other key cards may stand beside the damaged one if they are whole.

A verb that reads a card and does not repair it ends its refusal of a damaged one
with a `note:` that names `mnemonic repair`. An `mk1` string is corrected while it is
read, up to four characters; for one that has more wrong, or some missing or added,
the `note:` says so.

A clean `md1` card of an earlier release also ends with `2`, with
`md1 version N is not one this release reads (it reads 1)`. It is not
damaged: **keep it**, and read it with the programs that made it. A
`note:` line says so (see [Strings of an unread
version](#mnemonic-repair-md1-unreadable-version)).

**Every group is decided before anything is printed.** A call that
mixes kinds (`--ms1`, `--mk1` and `--md1` together) or several groups
of one kind prints nothing at all when any group fails with `2`: no
group's corrected strings appear on stdout, so a failing call never
hands a script a partial recovery. Only groups that are printed add
their bits (16, 20, 22) to the code.

`mnemonic repair --mk1` refuses an mk1 card that breaks a key rule, such as a
depth-0 key with a parent fingerprint: it exits `2` with the reason on stderr
and prints nothing, also when a correction was needed first.

**Case.** A chunk typed all in lower case or all in capitals (the
BIP-93 handwritten and QR form) is accepted, with or without
`--max-indel`; a corrected or recovered chunk is printed in lower
case, and a chunk that needed no correction is echoed as typed. A
chunk that mixes upper and lower case is refused (exit 2) for `ms1`,
`mk1` and `md1` alike, also under `--max-indel` (BIP-173, BIP-93):
`repair: chunk <N> parse failed before correction could run: string
mixes upper and lower case (BIP-173 forbids mixed case)`.

### mk1 set-level re-verify (Cycle E funds fix) {#mnemonic-repair-mk1-set-level-reverify}

BCH correction is a best-fit operation: it returns the codeword within
Hamming distance 4 of the corrupted input, and for a genuine ≤4-error
corruption that is provably the originally-encoded chunk. Beyond that
bound (5 or more substitution errors in one chunk), a correction can
still *succeed* — the corrected chunk passes its own BCH check — while
actually **aliasing to a different, valid-but-wrong codeword** rather
than recovering the original. This PARTIAL-SET failure mode matters
specifically for **mk1**, whose chunks are repaired and reported
per-chunk: a **chunked** `md1` (multi-chunk, or chunked-of-1) always
carries the content-id and rejects a full-set alias on its own
(unchanged by this cycle). A **non-chunked** `md1` single-string card
has no such check to fall back on at all — see [md1 non-chunked
demotion](#mnemonic-repair-md1-non-chunked-demotion) below (v0.86.0)
for that card's own, structurally-analogous-to-ms1 gap. `ms1` has no
chunk-set at all (it is always a single string), so this particular
partial-set gap never applied to it — but ms1 has a **worse,
undetectable variant** of the same underlying substitution-aliasing
risk with no self-oracle whatsoever; see [ms1
substitution-correction demotion](#mnemonic-repair-ms1-substitution-demotion)
below.

An empirically measured rate for this failure mode — a 5-substitution
corruption of an mk1 regular-code chunk aliasing to a different, valid
codeword — is on the order of **7.2 × 10⁻⁵** (a 95% Clopper-Pearson
upper confidence bound, measured by a seeded, reproducible harness in
the toolkit test suite; not a theoretical estimate). Small, but not
zero — and the corrected chunk alone cannot distinguish the two cases;
only reassembling the full card (its cross-chunk hash) can.

`mnemonic repair --mk1` (and the auto-fire short-circuit on `convert` /
`inspect` / `verify-bundle`, [above](#auto-fire-on-decode-failure-v0221))
re-verify every full `chunk_set_id` group before reporting a confident
fix:

- **A COMPLETE group (every chunk of the card supplied) reassembles
  cleanly** — reported as repaired, exit `16`, as before.
- **A COMPLETE group's correction FAILS reassembly** — the per-chunk
  correction has aliased to a different card. `mnemonic repair` REJECTS
  it outright: the un-repaired decode error surfaces (exit `2`); no
  corrected chunk is printed, and — critically — **auto-repair does NOT
  apply the miscorrection either**; it falls through to the original
  error. This is a breaking exit-code change from pre-Cycle-E behavior,
  where such a miscorrection could be reported (or silently applied via
  auto-fire) as a confident fix.
- **An INCOMPLETE group is supplied** (a single plate of a multi-chunk
  card, or otherwise fewer chunks than `total_chunks`) — reassembly
  cannot be checked yet, because the other chunks aren't present.
  `mnemonic repair` prints the corrected chunks and exits `16`, with a
  stderr advisory: the rest of the set verifies the correction when the
  full card is reassembled (e.g. `mnemonic inspect --mk1` for every
  chunk, or `mk decode`), so reassemble it before trusting the
  correction. A clean incomplete group exits `0`. A batch call mixing an
  incomplete group with a fully-reassembling group reports the
  incomplete group's advisory — but a batch containing a REJECTED
  (aliased) group fails the WHOLE call (reject dominates candidate and
  bless; the rejected group's chunks are never presented as recovered).
- **Short groups under different `chunk_set_id`s cover one set** (Brian,
  2026-11-26): two or more incomplete groups that declare the same size
  and whose indices together cover every index of it (overlap allowed)
  are a suspected miscorrection of a set id, or chunks of two cards
  mixed, as `md` refuses chunks of two cards. The call exits `2` with
  nothing printed, clean or corrected, and stderr names the set ids.
  Groups that declare different sizes never combine, short groups that
  do not cover every index stay incomplete sets, and a complete card in
  the same batch never counts. `mk repair` gives the same code on the
  same strings.

BIP-93 itself recommends confirming a corrected codex32 string before
relying on it; this advisory operationalizes that recommendation for
the one case the re-verify cannot resolve on its own.

### ms1 shares of a K-of-N set {#mnemonic-repair-ms1-shares}

`mnemonic repair --ms1` takes a distributed share of a K-of-N set (a
threshold digit 2 to 9 and a share index other than `s`, as `mnemonic
ms-shares split` writes it) as `ms repair` does:

- A clean share is echoed, exit `0`; a corrected one is printed, exit
  `20` (every `ms1` correction is unverified, below).
- stderr names it: ``repair: this is share '<i>' of a <k>-of-N set, not
  a single card; recover the secret with `mnemonic ms-shares combine`
  and <k> shares``.
- `--json` adds `"share": {"threshold": <k>, "index": "<i>"}`; the
  field is absent for a card.

The share at index `s` of a K-of-N set is the secret itself, not a
distributed share, and `mnemonic ms-shares combine` does not take it.
Clean, it exits `2` with nothing printed and the reason on stderr;
corrected, it is printed at `22` with a `repair: error:` line, and
`--json` gives `"not_a_card": {"kind": "IsShareNotSingleString", ...}`.

### ms1 substitution-correction demotion (Cycle F funds fix) {#mnemonic-repair-ms1-substitution-demotion}

`ms1` encodes raw BIP-39 entropy as a SINGLE codex32 string — a bearer
secret with no cross-chunk hash, no fingerprint, and no internal
redundancy beyond the BCH checksum itself. A bounded-distance (≤4-error)
BCH substitution-correction is provably the original chunk, but beyond
that bound the "correction" can still *succeed* while **aliasing to a
DIFFERENT, valid-but-wrong seed** — and unlike mk1/**chunked** md1, there
is no cross-chunk hash or content-id to catch it (a **non-chunked** md1
shares this exact gap — v0.86.0, see [md1 non-chunked
demotion](#mnemonic-repair-md1-non-chunked-demotion) below). A miscorrection *presents*
as an ordinary small correction; the BCH code cannot distinguish a
genuine ≤4-error fix from a longer-distance aliasing event at the same
apparent edit distance.

Every `ms1` substitution-correction is therefore demoted to an
exit-`20` **VERIFY-ME Candidate** — **never** a silent exit-`16`
"recovered" — across every surface that touches it:

- **`mnemonic repair --ms1`** (and **`ms repair`**, ms-cli's standalone
  binary): any touched correction reports the corrected string as a
  Candidate, exit `20`, plus a stderr advisory recommending the user
  confirm the derived address/xpub against a known-good copy before
  trusting it. A clean (already-valid) decode is unaffected: exit `0`.
- **Auto-fire on `convert` / `inspect` / `xpub-search`:** a corrected
  `ms1` no longer short-circuits (no silent apply). The caller's
  ORIGINAL decode error surfaces unchanged, plus a one-line stderr
  advisory ("a candidate correction exists but a seed card cannot be
  self-verified — run `mnemonic repair --ms1 …` to inspect it") so the
  withheld candidate is not silently invisible.
- **`verify-bundle`:** the one surface with an actual ground truth
  available — the user's own TYPED seed. See [ms1 ground-truth
  compare](#auto-fire-on-decode-failure-v0221) above: match against the
  expected seed ⇒ checks pass; mismatch ⇒ `ms1_entropy_match` fails ⇒
  exit `20`.

**The one carve-out — indel recovery keeps exit `16`:** `mnemonic repair
--ms1 --max-indel <N>` (standalone only; `ms repair` has no `--max-indel`
flag, and no auto-fire site has indel plumbing) is a DIFFERENT
mechanism: it enumerates candidate insert/delete edits and RE-VALIDATES
the FULL BCH checksum on each, rather than spending the checksum's
substitution budget. A UNIQUE full-checksum indel candidate is
trustworthy to within the checksum's own false-accept rate —
cryptographically stronger than the reassembly/content-id check mk1 /
chunked md1 are ALREADY blessed on — so it remains a genuine
self-verification and stays exit `16`. A multi-hit (ambiguous) indel
recovery is not unique and falls to exit `20` like any other ambiguous
candidate.

BIP-93 itself recommends against automatically proceeding with a
corrected codex32 string without user confirmation; this demotion
operationalizes that recommendation for the one card kind with no
self-oracle at all.

**K-of-N shares.** A K-of-N `ms1` share (threshold `2`–`9`) is
corrected like any `ms1`: a corrected share exits `20` (VERIFY-ME),
and stderr says `repair: correction UNVERIFIED — a corrected K-of-N
share cannot be self-verified; recombine it with the other shares
(mnemonic ms-shares combine --share - --share @env:VAR …, one share on
stdin and each further share in an exported variable) and confirm the
recovered seed's address/xpub against a known-good copy before use;
BIP-93 recommends confirming a corrected codex32 string`. A clean share exits `0`, echoed.
A corrected string at share index `s` (the secret itself, which `ms-shares combine` does not take) gets the same exit `20` with
its own reason instead of the recombine advice. A call that corrects both kinds keeps the recombine advice and says
to leave the index-`s` string out.

### md1 non-chunked demotion (v0.86.0 funds fix) {#mnemonic-repair-md1-non-chunked-demotion}

`md1` has TWO wire shapes sharing the same 37-bit chunk header: a
**chunked** form (multi-chunk, or **chunked-of-1** — `count == 1` with
the chunked-flag bit set, the shape `mnemonic bundle` /
`--md1-form=template` always emits via `md_codec::chunk::split`) and a
**non-chunked** single-string form (the chunked-flag bit clear — the
compact form plain `md encode` emits for a small-enough payload). Both
decode through the SAME `md_codec::decode_with_correction` delegate, but
only the chunked form re-derives and compares the content-id
(`vendor/md-codec/src/chunk.rs:379-387`) — md-codec 0.35.0 added a
bypass (`chunk.rs:615-631`) that routes a non-chunked single string
straight to `decode_md1_string`, skipping that check entirely. A
non-chunked md1 therefore has the SAME structural gap as `ms1` (above):
a bounded-distance (≤4-error) correction is provably the original
payload, but beyond that bound it can still *succeed* while **aliasing
to a DIFFERENT, valid-but-wrong descriptor**, with no cross-chunk hash
or content-id to catch it.

From v0.86.0, every TOUCHED non-chunked md1 correction is therefore
demoted to an exit-`20` **VERIFY-ME Candidate** — **never** a silent
exit-`16` "recovered" — mirroring the ms1 treatment exactly:

- **`mnemonic repair --md1`:** any touched correction on a non-chunked
  single string reports the corrected string as a Candidate, exit `20`,
  plus a stderr `UNVERIFIED` advisory recommending the user re-derive
  the wallet/address to confirm before trusting it. A clean
  (already-valid) decode, and any CHUNKED correction (multi-chunk or
  chunked-of-1), are unaffected: still exit `0` / exit `16` respectively.
- **Auto-fire on `convert`\* / `inspect` / `verify-bundle`:** a
  corrected non-chunked md1 no longer short-circuits (no silent apply).
  The caller's ORIGINAL decode error surfaces unchanged, plus a
  one-line stderr advisory ("a candidate correction exists but a
  non-chunked descriptor cannot be self-verified — run `mnemonic repair
  --md1 …` to inspect it") so the withheld candidate is not silently
  invisible. \*`convert` has no `--from md1=…` target, so this applies
  to `inspect` / `verify-bundle` only.
- md1 has no `--max-indel` carve-out distinct from the above. A
  `--max-indel` recovery re-validates the whole checksum **by
  reassembly**, so it succeeds (and correctly stays exit 16) only for a
  **chunked** md1 (chunked-of-1 or multi-chunk); a **non-chunked** md1
  indel cannot reassemble and is not recoverable at all (exit 2), so
  this substitution-correction demotion leaves the md1 indel path
  untouched (see [Recovering an incorrect-length
  card](#mnemonic-repair-max-indel) below).

**Sibling CLI:** the standalone `md repair` (md-cli, see `42-md.md`)
applies the same demotion since the constellation exit-code cutover:
a corrected non-chunked md1 exits `20` there too (FOLLOWUP
`md-cli-non-chunked-single-string-repair-demote` is closed). The two
give the same code, and print or withhold the same strings, for an
incomplete set, a lone chunk and a corrected string that is not a card;
the toolkit's tests compare them when `MD_BIN` names an `md` build.

BIP-93 itself recommends against automatically proceeding with a
corrected codex32 string without user confirmation; this demotion
closes the one md1 shape where the earlier content-id-based reasoning
did not actually apply.

### Strings of an unread version {#mnemonic-repair-md1-unreadable-version}

BCH correction does not read the payload, so it works on strings this
release refuses to read: an unread version or kind, a reserved bit that
is not 0, content of another version, or an unknown field, in an `md1`,
`mk1`, `ms1` or `mt1` string or chunk set. When characters were corrected,
`mnemonic repair` keeps the correction: the report and every corrected
string go to stdout, and stderr gives one line with the refusal, for
example `repair: corrected, but md1 version 2 is not one this release
reads (it reads 1)` (`--mt1` starts the line `mnemonic repair:`). The exit
code is `22`, and in `--json` output the `verdict` is
`"unreadable_version"`. There is no output-class advisory for `md1`, since
nothing was decoded to classify.

**Why `22`.** It is 16 + 4 + 2: a correction was applied (16), nothing
past the BCH checksum checks it (4, as in the [md1 non-chunked
demotion](#mnemonic-repair-md1-non-chunked-demotion), which exits `20`),
and the corrected string is not a card this release reads (2). `md repair`
exits `22` on the same card.

An `md1` card of an earlier release is one of these. It is not a bad card:
**keep it**, with the corrected strings, and read it with the programs that
made it. This release has not checked the correction.

After a refusal of an `md1` version, here and on every other command of
`mnemonic`, one `note:` line follows on stderr. For the numbers cards of
earlier releases show (4, 8, 9, 17, 20 and 24):

```text
note: md1 cards made by earlier releases show this version. That does not make the card bad: mnemonic 0.112.0 and md 0.24.0 read them. Keep the card, and one of those programs, until you have made a new card and checked it.
```

For any other number:

```text
note: this does not mean that the card is bad: another release may read it. Keep the card.
```

Under `--json`, `repair` gives the same text, without the `note:` head,
as `not_a_card.note`; the note is still printed on stderr. An `ms1` or `mk1`
version refusal has no note.

Strings that need no correction are not "already valid": the refusal is
given alone, nothing is printed on stdout, and the exit code is `2`.

### Worked example

```sh
# A valid ms1 chunk with one character corrupted (position 17 'q' → 'z'):
printf '%s' 'ms10entrsqqqqqqqqqqqzqqqqqqqqqqqqqqqqcj9sxraq34v7f' | mnemonic repair --ms1 -
```

Stdout (the corrected chunk is on the LAST line; comment lines describe the fix):

```{.text include="41-repair-ms1.out"}
PLACEHOLDER — generated from transcripts/41-repair-ms1.out at build
```

Stderr:

```{.text include="41-repair-ms1.err"}
PLACEHOLDER — generated from transcripts/41-repair-ms1.err at build
```

Exit code: `20` (Candidate — see [ms1 substitution-correction
demotion](#mnemonic-repair-ms1-substitution-demotion) above; the
corrected string is printed, but a seed card cannot self-verify, so it
is never a confident exit-`16` "recovered").

### JSON output

The `verdict` field (Cycle F) is `"blessed"` for a clean or confidently-
recovered card, `"candidate"` for a touched-but-unverified correction (exit `20`) —
reachable for every `ms1` substitution-correction and (v0.86.0) every non-chunked `md1` single-string
correction (see [md1 non-chunked
demotion](#mnemonic-repair-md1-non-chunked-demotion) above). It is
`"unreadable_version"` for corrected strings the version rule refuses,
which exits `22` (see [Strings of an unread
version](#mnemonic-repair-md1-unreadable-version) above), and
`"incomplete_set"` for a correction in an incomplete mk1 or md1 chunk
set, which exits `16` because the rest of the set verifies it when it is
reassembled (a clean incomplete md1 set has the same verdict and exits
`0`). `ms-cli`'s
standalone `ms repair --json` byte-matches this field's position.

Three more fields follow `verdict`, each absent unless it applies, as
`ms`, `md` and `mk repair --json` carry them:

- `"not_a_card": {"kind": "<error kind>", "message": "<reason>"}` (with a
  third member, `"note"`, for an `md1` version refusal; see [Strings of an
  unread version](#mnemonic-repair-md1-unreadable-version)) at
  exit `22`: the corrected string is not a card (`kind` names the
  codec's error, for example `IsShareNotSingleString` or
  `WireVersionMismatch`; `WireVersionMismatch` on an `md1` card of an
  earlier release does not mean a bad card: **keep it**, and read it with
  the programs that made it);
- `"incomplete": true` for an incomplete mk1 or md1 chunk set (exit `0`
  or `16`);
- `"share": {"threshold": <k>, "index": "<i>"}` for a distributed
  `ms1` share (exit `0` or `20`).

A call that fails with `2` prints nothing on stdout, under `--json` as
in text mode.

```{.text include="41-repair-ms1-json.out"}
PLACEHOLDER — generated from transcripts/41-repair-ms1-json.out at build
```

### Per-chunk atomic semantics

For multi-chunk inputs (`--mk1 <c0> --mk1 <c1> --mk1 <c2>` or the `md1`
analog), and for a call that mixes kinds, if ANY chunk fails to repair
(e.g. > 4 errors), the WHOLE call fails with the offending
`chunk_index` named and nothing on stdout. Partial repair of
sibling chunks is NOT returned — this avoids surfacing a half-fixed
card that could mislead the user into committing it. Re-run with
better data for the failing chunk.

### Refusals

| Trigger | Refusal |
|---|---|
| `chunk_index N` has more than 4 substitutions | `repair: chunk N has too many errors to correct uniquely (exceeds singleton bound = 8); cannot suggest correction` |
| `chunk_index N` HRP is not the expected one | `repair: chunk N HRP mismatch — expected 'XX', found 'YY' (HRP is not BCH-protected; re-type the prefix)`. `YY` is named only when it is a known card or address HRP or exactly two letters (the shape of a mistyped card HRP); any other prefix reads `found a prefix that is not a card HRP (input withheld)`, since it may be the start of a secret typed into the wrong field. |
| `chunk_index N` data-part length is 94 or 95 | `repair: chunk N data-part length L is in BIP-93's reserved-invalid band [94, 95]; re-type the chunk` |
| `chunk_index N` data-part length triggers long code for an HRP whose codec doesn't define one (`ms` / `md`) | `repair: chunk N data-part length L would require the long BCH code, which is not defined for HRP 'X' in this codec version` |
| No chunks supplied | `repair: no chunks supplied` |
| `chunk_index N` is an `ms1` string of a length no card has | `repair: chunk N: <the codec's length sentence>`, for example `repair: chunk 0: 51 characters is not a length this card can have (50, 56, 62, 69 or 75): a character is extra or missing (look for a correction mark)` |
| `chunk_index N` mixes upper and lower case (any kind; also under `--max-indel`) | `repair: chunk N parse failed before correction could run: string mixes upper and lower case (BIP-173 forbids mixed case)` |
| Post-correction sibling-codec decode failed (`ms1` / `md1` only, v0.23.0+) | `repair: chunk N post-correction decode failed: <upstream codec Display>` (chunk index `N` is omitted when atomic-fail context lost the offending chunk's position). |

#### `PostCorrectionDecodeFailed` (v0.23.0)

At v0.23.0, the `ms1` and `md1` repair branches delegate to the
sibling codecs' native `decode_with_correction` APIs
(`ms_codec::decode_with_correction` from ms-codec v0.2.0 +
`md_codec::decode_with_correction` from md-codec v0.34.0) instead of
the v0.22.x toolkit-side BCH primitive (which vendored
`MS_NUMS_TARGET` + `MD_NUMS_TARGET` constants). Because the
sibling-codec wrappers run BCH correction AND the full §4-rule
wire-format decoder in one call, decoder errors that occur AFTER
BCH correction (e.g. ms-codec's `ThresholdNotZero` / `TagInvalidAlphabet`
/ `PayloadLengthMismatch` orphan §4-rule variants, or md-codec's
`BitStreamTruncated` / `WireVersionMismatch` wire-format variants)
surface through a new `RepairError::PostCorrectionDecodeFailed { chunk_index: Option<usize>, detail: String }` variant.

This is the catch-all for sibling-codec error variants that the
toolkit's per-variant translation table does not enumerate individually.
The `detail` field is the upstream codec's `Display`-rendered error,
verbatim. Mk1 repair is unaffected (mk-codec primitives are still
consumed natively per the unchanged Mk1 branch).

### Advisories

| Trigger | Stderr advisory |
|---|---|
| Corrected `ms1` emitted to stdout (a pipe or a file), where the same call with `--out FILE` writes the file | `warning: stdout carries private key material (can spend) — encrypt it (e.g. '\| age -e ...') or rerun with --out FILE, which writes it owner-only` |
| The same, stdout a terminal | `warning: stdout carries private key material (can spend) — it is on this screen and in the terminal's scrollback: clear both when done (or rerun with --out FILE)` |
| Corrected `ms1` emitted to stdout (a pipe or a file), where `--out` would write no file: no `--ms1`; the corrected string is not a card this release reads; an `--max-indel` candidate that needed a substitution, or more than one candidate | `warning: stdout carries private key material (can spend) — encrypt it (e.g. '\| age -e ...')` |
| The same, stdout a terminal | `warning: stdout carries private key material (can spend) — it is on this screen and in the terminal's scrollback: clear both when done` |
| `--ms1 --out FILE`, file written | `repair: wrote the private file. Corrected symbols: <n>`; stdout carries no report and no `ms1`, `--json` only public fields, and no private-key advisory fires |
| Repair fired and emitted ≥ 1 correction | `repair: applied K correction(s) across J chunk(s)` |
| An `ms1` positional or an inline `--ms1 <value>` (used as given, never refused; see [argv refusal](#argv-refusal)) | `warning: argument N (L characters) looks like a secret (an ms1 share); it is now in your shell history. It was taken as ms1 input.`, then the channel line (`--ms1 -`) and one history block (per occurrence, in argument order; fires for `--ms1` even under `--max-indel` relaxation, where the corrupted value no longer HRP-classifies) |

### Recovering an incorrect-length card (`--max-indel`) {#mnemonic-repair-max-indel}

`mnemonic repair` corrects substitution errors at a FIXED length. When a
character was inserted or dropped during hand-copy (so the string is the
wrong length and no longer decodes), pass `--max-indel <N>` (1–4) to also
search for that indel. The search covers the data-part (delete-and-validate
for too-long; BCH-solve the omitted symbol for too-short) and the `ms1`/`mk1`
prefix; it also considers indels split across **both** the prefix and the
data-part simultaneously (tagged `cross-region`), within the `--max-indel`
budget. Outcomes: a unique recovery prints the corrected string (exit 16 — a
unique indel candidate re-validates the full checksum, so it self-verifies,
unlike a substitution-correction which is demoted to an exit-20 candidate);
multiple equally-valid candidates print all of them (exit 20 — choose
manually); none within the budget exits 2. `ms1` candidates are secret
material (the usual stderr advisory applies). `md1` (chunked) recovers
per-chunk like mk1, with cross-chunk reassembly validation. Default `0`
disables the search (behavior unchanged).

The search takes one `ms1` card at a time. When several are given and one of
them needs it, nothing is repaired: the run names the cards by their place and
exits 2. Run the command once for each card. Several cards that need no search
are repaired as usual.

For an `mk1` or `md1` card only the recovered string is printed. If another
string of an `mk1` card has wrong characters, a line on stderr names it
(`repair: string 1 of the mk1 card also has 1 wrong character, …`), and `--json`
lists it in `other_strings_wrong`: put the recovered string in the place of the
damaged one, and run the command again without `--max-indel` for the whole card.

A unique recovery that this release does not read (see [Strings of an
unread version](#mnemonic-repair-md1-unreadable-version)) is reported as a
corrected string of that kind is: the recovered string alone goes to
stdout, stderr gives `repair: corrected, but <reason>`, the exit code is
`22`, and `--out` writes no file. The other strings of its set must need no
correction. Under `--json` the report is the one for an unread string, not
the candidate list: `verdict` is `"unreadable_version"` for `md1` and
`"candidate"` for `ms1` and `mk1`, `not_a_card` gives the reason, and
`corrected_positions` is empty. For example, this `ms1` string has one
character missing:

```sh
printf '%s' 'ms10entrspqqqqqqqqqqqqqqqqqqqqqqqqqqnfqaa294cduns' | mnemonic repair --ms1 - --max-indel 1
# stdout: ms10entrspqqqqqqqqqqqqqqqqqqqqqqqqqqqnfqaa294cduns
# stderr: repair: corrected, but ms1 version 1 is not one this release reads (it reads 0)
# exit 22
```

### Recovering an indel that also has a wrong character (`--max-subst`) {#mnemonic-repair-max-subst}

`--max-subst <E>` (default 0) widens the indel search to also accept
candidates that have up to E **substitution** (wrong-but-in-place)
errors alongside the indel. A substitution is a position whose
corrected symbol differs from the original but is NOT one of the
inserted placeholder positions — so it required an additional BCH
correction beyond the indel itself. The shared BCH budget is
`placeholders + substitutions ≤ 4` (the `t = 4` singleton bound),
meaning `--max-indel` and `--max-subst` draw from the same pool.

Candidates that needed a substitution are printed as **VERIFY-ME**
candidates (exit 20 — same as ambiguous), NOT as confident corrections
(exit 16). This is intentional: the BCH code cannot distinguish a
genuine indel+substitution from a longer-distance all-substitution
error at the same budget; the user should verify the recovered string
against independent notes before trusting it. `--max-subst` has no
effect without `--max-indel ≥ 1` (a notice is printed to stderr if
only `--max-subst` is passed).

### `--no-auto-repair` interaction

The standalone `mnemonic repair` subcommand IGNORES the global
`--no-auto-repair` flag (the whole point of this subcommand IS repair).
The flag applies only to the auto-fire short-circuit on the OTHER
subcommands (`convert`, `inspect`, `verify-bundle`).

### HRP "did you mean" (v0.22.1)

When the user supplies a chunk whose human-readable prefix is one
substitution away from a known HRP, the `HrpMismatch` error appends a
`; did you mean '<suggestion>'?` suffix:

```sh
printf '%s' 'ns10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f' | mnemonic repair --ms1 -
# stderr: error: repair: chunk 0 HRP mismatch — expected 'ms', found a 2-character prefix (not shown)
#   (HRP is not BCH-protected; re-type the prefix); did you mean 'ms'?
```

The suggestion is OMITTED when the input is ambiguous (e.g., `mb` is
1-sub from all three known HRPs) or has no Levenshtein-1 neighbor in
`{"ms", "mk", "md"}`. The HRP is not part of the BCH-protected payload,
so the suggestion is purely informational — the user must re-type the
prefix manually.

**Scope:** D19 is observable via the standalone `mnemonic repair`
error path only. Auto-fire (`convert` / `inspect` / `verify-bundle`)
falls through to the typed sibling-codec error on repair-failure (per
the v0.22.0 fall-through discipline), so the auto-fire path surfaces
the codec's own message — NOT this suggestion.

### JSON-context auto-fire envelope (v0.22.1 D20)

When auto-fire fires under any `--json` calling context (`convert
--json`, `inspect --json`, `verify-bundle --json`), the stdout is a
structured JSON envelope instead of the text-form repair report. Schema
(the `kind: "ms1"` value below illustrates the field SHAPE only — since
Cycle F, an `ms1` substitution-correction can no longer produce this
envelope; it always falls through to the original decode error plus a
stderr advisory instead, see [ms1 substitution-correction
demotion](#mnemonic-repair-ms1-substitution-demotion). The only kinds
that can still emit `auto_repair_short_circuit: true` are `mk1` — a
full, cleanly-reassembling `chunk_set_id` group — and `md1`). Since the
constellation exit-code cutover the process exits `2` here, as it does
in a pipe: the repair is advice, and the verb still failed on an invalid
input. `exit_code` holds that same number:

```json
{
  "schema_version": "1",
  "auto_repair_short_circuit": true,
  "exit_code": 2,
  "kind": "ms1",
  "corrected_chunks": ["ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f"],
  "repairs": [
    {
      "chunk_index": 0,
      "original_chunk": "ms10entrsqqqqqqqqqqqzqqqqqqqqqqqqqqqqcj9sxraq34v7f",
      "corrected_chunk": "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f",
      "corrected_positions": [{"position": 17, "was": "z", "now": "q"}]
    }
  ]
}
```

The two top-level fields `auto_repair_short_circuit: true` and
`exit_code` discriminate the envelope from the standalone
`mnemonic repair --json` envelope (which is structurally similar but
omits those fields). Stderr summary and D9 sensitive-secret warning
remain identical regardless of stdout format.

The standalone `mnemonic repair --json` invocation still emits the
v0.22.0 `RepairJson` envelope (without the D20 discriminator fields) —
the discriminator marks emission as "auto-fire short-circuit" vs
"user-invoked repair subcommand."

When `--max-indel ≥ 1` triggers the indel engine and produces a result,
the `--json` envelope instead has the shape:

```json
{
  "schema_version": "1",
  "status": "unique",
  "confident": true,
  "candidates": [
    {
      "recovered": "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f",
      "indel_count": 1,
      "subst_count": 0,
      "region": "data-part",
      "direction": "deleted"
    }
  ]
}
```

`status` is `"unique"` (one candidate, exit 16) or `"ambiguous"` (multiple,
exit 20). `confident` is `true` iff every candidate has `subst_count == 0`
(pure-indel recovery — no substitution was needed); `false` when any
candidate required a substitution (exit 20, VERIFY-ME advisory). `region` is
`"data-part"`, `"prefix"`, or `"cross-region"` (the indel spanned both the
prefix and the data-part). `direction` is `"deleted"` (removed an added
char — too-long input) or `"inserted"` (restored a dropped char — too-short
input). `subst_count` is the number of substitution corrections beyond the
indel placeholders that the BCH decoder applied for that candidate (0 for a
pure-indel recovery). The indel envelope is NOT emitted for the
`Unrecoverable` outcome — that surfaces via the normal error path (exit 2, no
JSON on stdout).

---

## `mnemonic inspect`

Describe the contents of an m-format card without performing any
conversion. Per kind:

- `ms1` — tag (`entr` for classic entropy-only ms1; `mnem` for
  language-tagged ms1 produced by ms-cli v0.2+ for non-English
  phrases), payload kind, byte length, bit strength (= 8 × bytes).
  Entropy hex is suppressed by default (sensitive material); pass
  `--reveal-secret` to print it. `mnem`-kind cards also report the
  stored wordlist language (e.g. `language: japanese`).
- `mk1` — the wallets the card names (their ties, or none), origin fingerprint (or `<absent>`
  for the privacy-preserving emission mode), origin path, xpub.
- `md1` — the keyless BIP-388 `@N` wallet-policy template (the full
  miniscript expression with `@N` key placeholders, e.g.
  `wsh(or_i(and_v(v:pk(@0/<0;1>/*),after(1000000)),multi(2,@1/<0;1>/*,@2/<0;1>/*)))`;
  rendered identically to `md decode`), placeholder count (`n`),
  root-tree tag (`Wpkh` / `Tr` / `Wsh` / …), wallet-policy-mode flag,
  path-decl shape (`Shared` vs `Divergent`).

**Pathless (dead-card) partial decode (v0.88.0).** An `md1` whose card shape
has no canonical origin *and* whose per-`@N` origin is elided-and-unresolvable —
a **dead card** — is now **partial-decoded** rather than rejected. `inspect`
still renders the always-available `template:` line, but replaces the
`origin_fingerprint:` / `origin_path:` lines with an explicit
`origin: «unspecified — supply on restore»` marker (never a fabricated `m/`
path), prints a `VERIFY-ME` note on stderr, and exits **4**. The `--json`
envelope gains an additive `partial` object (unresolved `@N` indices);
`schema_version` is unchanged and a non-partial card's JSON is byte-identical to
before. The marker and note are byte-identical to `md decode` (a human reads the
same bytes on both binaries). This embodies the "expressive on output, permissive
on input — never silently misrepresent" contract: the template is shown, but the
origin is honestly flagged as unknown, so it is never mistaken for a derivable
wallet. A **corrupted** dead card (cross-chunk content-id mismatch) is *not*
partial-decoded — the content-id oracle stays enforced, so it fails to decode
(exit 2), exactly as before. Since **v0.89.0** `inspect` accepts both a
chunk-form `md1` and a plain non-chunked single-string `md1` (the bare
`md encode` form) — a valid single renders its `template:` at exit 0, a
non-chunked dead card partial-decodes at exit 4 exactly like the chunked path.
(`verify-bundle` intake is still chunk-form only for this class.)

### Synopsis

```sh
mnemonic inspect [--ms1 <MS1>] [--mk1 <MK1> [--mk1 <MK1>...]] [--md1 <MD1> [--md1 <MD1>...]] [--json] [--reveal-secret] [STRING|-]...
```

### Flags

| Flag | Purpose |
|---|---|
| `--ms1 <MS1>` | single `ms1` chunk to inspect; use `-` to read one chunk from stdin, or `@env:VAR` to read it from the environment; may be combined with `--mk1` / `--md1` (one HRP per card; per D35); a second ms1 (positional or stdin line) is refused (exit 64) |
| `--mk1 <MK1>` | one or more `mk1` chunks (repeating flag); use `-` for stdin |
| `--md1 <MD1>` | one or more `md1` chunks (repeating flag); use `-` for stdin |
| `--json` | emit a single JSON envelope on stdout instead of the text-form report |
| `--reveal-secret` | reveal `ms1` entropy hex on stdout (no effect for `mk1` / `md1`, which carry no secret material) |
| `[STRING\|-]...` | positional strings routed by HRP (`mk1`, `md1`); a lone `-` reads one string per line from stdin, each routed by its HRP, `ms1` included (one `-` across all inspect inputs, else `64`) |
| `--help` | print help |

**Positional strings** are routed by HRP (`mk1`, `md1`). A positional
`ms1` card is read as given, with a warning; an `mt1` string, or an `mt1`
prefix of any length, gets the bearer warning (it is not an input of this
verb, exit 2); each warning names only the position and length. A positional with no recognised HRP is refused (exit 2)
without being echoed, with a hint and the history block when it could be an
elided `mt1` chunk. A `--md1`/`--mk1` value with the wrong HRP names that
HRP only when it is a known one.

### Worked example

```sh
printf '%s' 'ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f' | mnemonic inspect --ms1 -
```

Stdout:

```{.text include="41-inspect-ms1.out"}
PLACEHOLDER — generated from transcripts/41-inspect-ms1.out at build
```

Stderr:

```{.text include="41-inspect-ms1.err" lines="1-1"}
PLACEHOLDER — generated from transcripts/41-inspect-ms1.err line 1 at build
```

### JSON output (v0.27.0)

When `--json` is supplied, `inspect` emits a single JSON envelope on
stdout instead of the text-form report. The envelope carries a
top-level `schema_version: "2"` field (v0.27.0 backfill via the new
`InspectEnvelope` wrapper; bumped `"1"`→`"2"` in v0.75.0 when the md1
body gained the `template` field) followed by the kind-specific fields
(the md1 body leads with `template`, the keyless `@N` wallet-policy
expression):

```{.text include="41-inspect-ms1-json.out"}
PLACEHOLDER — generated from transcripts/41-inspect-ms1-json.out at build
```

`schema_version` is the shared top-level envelope field, so the ms1 /
mk1 / md1 envelopes all report `"2"` even though only the md1 body
changed. It is currently pinned at `"2"` (v0.75.0); future format
changes will bump the version with explicit migration notes in the
SPEC. `mnemonic repair`'s JSON output carries its own, independent
`schema_version` (still `"1"` since v0.22.0) — the inspect bump does
not touch it.

### Auto-fire short-circuit

When a corrupted card is supplied to `inspect`, the sibling-codec
decode fails and v0.22.0 auto-fire kicks in. For `md1`, instead of
surfacing the typed decode error, the toolkit attempts BCH correction
and — on success — prints the corrected card as advice and exits `2`
(the input was invalid; the exit does not depend on whether stdout is a
terminal).
For **`ms1` (Cycle F)**, auto-fire no longer short-circuits: a
substitution-correction is a Candidate with no self-oracle (see [ms1
substitution-correction
demotion](#mnemonic-repair-ms1-substitution-demotion)), so the
ORIGINAL typed decode error surfaces unchanged, plus a one-line stderr
advisory pointing at `mnemonic repair --ms1` to inspect the withheld
candidate. Pass the global `--no-auto-repair` flag to suppress even
that advisory and restore the pre-v0.22 behavior verbatim.

For `mk1` specifically, the toolkit's auto-fire is essentially
redundant: `mk-codec` performs INTERNAL BCH correction at the same
`t=4` capacity inside `mk_codec::decode`, so corrupted `mk1` chunks
within capacity are fixed before reaching the auto-fire boundary. Such
a correction is not silent: stderr says a correction was used and the
exit has 16 added (the plate is damaged; re-engrave it). Auto-fire (the
short-circuit) is reachable only for
`md1` (no internal correction in `md-codec`); `ms1` (codex32-delegated;
no internal correction) never short-circuits per the above.

### Refusals

`inspect` surfaces whatever the underlying sibling-codec `decode`
returns; consult the per-codec chapters (`md`, `ms`, `mk-cli`) for
the full per-error taxonomy.

### Advisories

| Trigger | Stderr advisory |
|---|---|
| Any `ms1` inspection (regardless of `--reveal-secret`) | `warning: stdout carries private key material (can spend) …` |
| An `ms1` positional or an inline `--ms1 <value>` (used as given, never refused; see [argv refusal](#argv-refusal)) | `warning: argument N (L characters) looks like a secret (an ms1 share); it is now in your shell history. It was taken as ms1 input.`, then the channel line (`--ms1 -`) and one history block (per occurrence, in argument order) |

Card intake is case-tolerant (v0.53.3 routing; `ms1` end-to-end since v0.53.5):
all-uppercase cards — the BIP-173 QR alphanumeric form — are routed to the
right codec, and `mk1`/`md1`/`ms1` all decode end-to-end. The codecs remain
the authority on case — `mk1`, `ms1` and `md1` reject mixed-case input.

## `mnemonic xpub-search` (v0.26.0) {#mnemonic-xpub-search}

Umbrella subcommand for **reverse searches over a BIP-32 derivation graph** — given a seed (or xpub), find which derivation produces a target xpub / descriptor / address / passphrase. It has five modes:

- **`path-of-xpub`** — given seed + target xpub (or mk1 card), find the BIP-32 path under the seed that produces it.
- **`account-of-descriptor`** — given seed + descriptor, find the cosigner role + account index.
- **`address-of-xpub`** — given xpub + address, scan child indices to a gap limit.
- **`passphrase-of-xpub`** — given seed + passphrase + target xpub, verify the passphrase produces the xpub at a standard path.
- **`address-of-seed`** — given one or more seeds + one or more addresses, search the common paths (and the multisig key-to-slot map) and print the `bundle` command that mints the wallet.

See [Consensus-masked relative timelocks](#consensus-masked-relative-timelocks)
for the non-blocking `older()` advisory the descriptor-bearing modes
(`account-of-descriptor`) emit on intake.

### `mnemonic xpub-search path-of-xpub`

Given a seed (BIP-39 phrase OR ms1 card) and a target xpub (or mk1 card carrying an xpub), search the standard derivation templates (BIP-44 / BIP-49 / BIP-84 / BIP-86 single-sig + BIP-48 multisig at `script_type ∈ {1', 2', 3'}` + BIP-87 multisig `m/87'/<coin>'/<account>'` + BIP-45 `m/45'` once) × account range, returning the matching path on first hit. `--add-path <PATH>` (a derivation path pattern) extends the candidate set.

#### Synopsis

```sh
mnemonic xpub-search path-of-xpub \
    {--phrase <BIP39> | --phrase-stdin | --ms1 <MS1> | --ms1-stdin | <positional MS1>} \
    [--passphrase <P> | --passphrase-stdin] [--passphrase-exact] \
    --target-xpub <XPUB-OR-MK1> \
    [--language <LANG>] [--network <NET>] \
    [--min-account 0] [--number-of-accounts 20] [--max-account <N>] \
    [--add-path <PATH>]... \
    [--json]
```

#### Flags

| Flag | Purpose |
|---|---|
| `--phrase <PHRASE>` | master BIP-39 phrase (inline); refused at exit 8 before parsing (see [argv refusal](#argv-refusal)); only `--allow-argv-secret` admits it, with an argv-leakage advisory; use `--phrase-stdin` |
| `--phrase-stdin` | read master BIP-39 phrase from stdin |
| `--ms1 <MS1>` | ms1 card carrying BIP-39 entropy (inline); used as given, with a warning (see [argv refusal](#argv-refusal)); use `--ms1-stdin` |
| `--ms1-stdin` | read ms1 card from stdin (single chunk) |
| `<positional MS1>` | positional ms1 card (HRP-autodetect). Like every `ms1` card on argv it is used as given, with a warning (see [argv refusal](#argv-refusal)). Use `--ms1-stdin`. An `mt1` string or prefix positional is warned about the same way and read by no mode here. BIP-39 phrase text is NOT accepted positionally (no HRP for autodetect) |
| `--passphrase <P>` | BIP-39 passphrase; `-` reads stdin, `@env:VAR` the environment; any other (literal) value is refused at exit 8 before parsing (see [argv refusal](#argv-refusal)); only `--allow-argv-secret` admits it, with an argv-leakage advisory |
| `--passphrase-stdin` | read BIP-39 passphrase from stdin (NULL-byte-preserving; single trailing newline stripped) |
| `--passphrase-exact` | use the passphrase exactly as given; without it spaces, tabs and a byte-order mark at its ends are removed, with a note (see [How `--passphrase` is read](#how---passphrase-is-read-every-subcommand)) |
| `--target-xpub <XPUB-OR-MK1>` | target xpub (any SLIP-0132 prefix: `xpub`/`tpub`/`ypub`/`Ypub`/`zpub`/`Zpub`/`upub`/`Upub`/`vpub`/`Vpub`) OR an `mk1...` bech32 card carrying an xpub |
| `--language <LANGUAGE>` | BIP-39 wordlist (default `english`; same options as `seed-xor`) |
| `--network <NETWORK>` | network selector: `mainnet` (default) / `testnet` / `signet` / `regtest` |
| `--min-account <N>` | lower bound of account-index iteration, inclusive (default `0`) |
| `--number-of-accounts <N>` | window size starting at `--min-account` (default `20`) |
| `--max-account <N>` | optional upper bound; effective end is `max(min_account + number_of_accounts, max_account + 1)`; every account in the window must be below `2^31` (exit 64 otherwise) |
| `--add-path <PATH>` | additional derivation path pattern (repeatable). Literal token `account'` (or `account`) substituted with each iterated account index. Patterns without an `account` token are searched once at the literal path. Multi-occurrence within one pattern requires multiple `--add-path` flags. Hardened steps take `'` or `h`; a pattern that is not a derivation path (a typographic quote `’`, `H`, a trailing `/`) is refused with exit 2 naming it. Before this, such a pattern was silently skipped and the run reported no match. |
| `--json` | emit JSON envelope on stdout instead of text-form |
| `--no-auto-repair` | (global) skip BCH auto-fire on `--ms1` decode failure; preserve typed decode error exit |
| `-h, --help` | print help |

Seed-intake mutex: exactly one of `{--phrase, --phrase-stdin, --ms1, --ms1-stdin, positional}` is required. Auto-fire BCH repair applies ONLY to the `--ms1` decode-failure path (BIP-39 phrase parse failure routes direct exit 2 — phrases have no BCH primitive).

#### Worked example

```sh
# Test BIP-39 phrase (12-word vector from BIP-39 spec)
PHRASE="abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"

# Derive the BIP-84 account-0 xpub for this seed (via mnemonic bundle or external tool); call it ZPUB.

# Find the path under the seed that produces ZPUB. The phrase goes on stdin:
# one typed on the command line is refused (exit 8).
printf '%s' "$PHRASE" | mnemonic xpub-search path-of-xpub --phrase-stdin --target-xpub "$ZPUB"
```

For your own phrase, leave out the `PHRASE=` line and `printf '%s' "$PHRASE" |`:
the command waits for the phrase. Type it, press Enter, then Ctrl-D (on Windows,
Ctrl-Z then Enter).

Stdout (text form):

```text
match: m/84'/0'/0'  (template=bip84, account=0)
target-xpub: xpub6... (normalized from zpub; variant=zpub)
searched: 161 candidate paths
```

#### JSON output

`--json` emits a versioned envelope. Schema `v1`. Match shape:

```json
{
  "schema_version": "1",
  "mode": "path-of-xpub",
  "result": "match",
  "path": "m/84'/0'/0'",
  "template": "bip84",
  "account": 0,
  "target_xpub_canonical": "xpub6...",
  "target_xpub_variant": "zpub",
  "searched_count": 161
}
```

No-match shape:

```json
{
  "schema_version": "1",
  "mode": "path-of-xpub",
  "result": "no_match",
  "target_xpub_canonical": "xpub6...",
  "target_xpub_variant": "zpub",
  "searched_count": 161
}
```

`target_xpub_variant` serializes as `null` when the target was supplied in canonical xpub/tpub form (no SLIP-0132 alt-prefix swap occurred). The field is always emitted (not skipped) to keep the JSON envelope structurally stable across runs.

**Envelope tag deviation:** `xpub-search` uses `tag = "mode"` (not the project's `tag = "kind"` used by `InspectJson` / `RepairJson`). Rationale: `mode` is the natural domain term for `xpub-search`'s four sub-modes; `kind` would conflict with `RepairJson`'s `kind: "ms1"|"mk1"|"md1"` per-card-type semantic.

#### Exit codes

| Code | Meaning |
|---|---|
| 0 | Match found |
| 1 | No match in searched set (`ToolkitError::XpubSearchNoMatch`) |
| 2 | Bad input (BIP-39 parse failure, xpub parse failure, mk1 decode failure, or an `--ms1` decode failure — since Cycle F an `--ms1` substitution-correction never short-circuits here; the original decode error always surfaces, with a stderr advisory when a candidate correction exists) |
| 8 | network mismatch: a source of one network contradicts the run's network or another source (SPEC_network_rule); nothing was written |
| 64 | Clap arg-parse error |

The auto-fire short-circuit is **not reachable** by this subcommand (Cycle F): the seed's
`--ms1` intake previously auto-fired a short-circuit on TTY-positive
decode failure; it now always falls through to the typed decode error
(exit `2`) plus the advisory above. See [ms1 substitution-correction
demotion](#mnemonic-repair-ms1-substitution-demotion).

#### Refusals

| Trigger | Refusal |
|---|---|
| Positional argument with no `ms1` HRP (e.g., a BIP-39 phrase typed positionally) | `BIP-39 phrase must be supplied via --phrase or --phrase-stdin (no HRP for positional autodetect)` |
| Multiple seed-intake flags supplied (`--phrase` AND `--ms1`, etc.) | clap mutex error |
| Invalid SLIP-0132 prefix on `--target-xpub` | xpub parse error (exit 2) |

#### Advisories

| Trigger | Stderr advisory |
|---|---|
| Inline `--phrase <v>` **with `--allow-argv-secret`** (without it: refused at exit 8 before parsing) | `warning: secret material on argv (--phrase) — pipe via --phrase-stdin to avoid /proc/$PID/cmdline exposure` |
| Inline `--ms1 <v>` (used as given, never refused) | `warning: argument N (L characters) looks like a secret (an ms1 share); ...`, the channel line `--ms1-stdin`, then one history block |
| Literal `--passphrase <v>` (not `-`, not `@env:VAR`) **with `--allow-argv-secret`** (without it: refused at exit 8 before parsing) | `warning: secret material on argv (--passphrase) — read it privately with --passphrase - or --passphrase-stdin (stdin), or --passphrase @env:VAR (environment variable)` |

#### Candidate path set

The default candidate set is the cross-product of:

- **Templates:** BIP-44 / BIP-49 / BIP-84 / BIP-86 (single-sig) + BIP-48 at `script_type ∈ {1', 2', 3'}` (sh-wsh / wsh / tr-multi-a multisig) + BIP-87 `m/87'/<coin>'/<account>'` (multisig; the toolkit's multisig template default, and the default `bundle` uses for bare `sh(...)` and `tr(...)` descriptors) — eight templates, fixed order, each over the account range — then BIP-45 `m/45'` once (BIP-45 has no coin or account level: "Only the hardened purpose extended public key is shared")
- **Accounts:** half-open range `[min_account, max(min_account + number_of_accounts, max_account + 1))`
- **Add-paths:** each `--add-path <PATH>` iterated over the same account range (or once if the pattern contains no `account` token)

Iteration is deterministic: m/45' first, then the account families in fixed order, accounts ascending, add-paths in user-supplied order. First match wins. If an added path duplicates BIP-87, the built-in name `bip87` wins. The matching template name is one of `bip44` / `bip49` / `bip84` / `bip86` / `bip48-sh-wsh` / `bip48-wsh` / `bip48-tr-multi-a` / `bip87` / `bip45` for standard templates, or the literal user-supplied template string (e.g. `m/88'/0'/account'`) for `--add-path` entries. The `account` field is `null` for `bip45` and when the matched template carries no `account` token (e.g., a fully-literal `--add-path m/9999'/0'/0'`).

### `mnemonic xpub-search account-of-descriptor`

Given a seed (BIP-39 phrase OR ms1 card) + a wallet descriptor, identify which cosigner role(s) the seed plays in the descriptor and at which account index. Searches the same candidate-path set as `path-of-xpub`, run once per cosigner.

#### Synopsis

```sh
mnemonic xpub-search account-of-descriptor \
    {--phrase <BIP39> | --phrase-stdin | --ms1 <MS1> | --ms1-stdin | <positional MS1>} \
    [--passphrase <P> | --passphrase-stdin] [--passphrase-exact] \
    {--descriptor <VALUE> | --descriptor-from <NODE>=<VALUE>} \
    [--language <LANG>] [--network <NET>] \
    [--min-account 0] [--number-of-accounts 20] [--max-account <N>] \
    [--add-path <PATH>]... \
    [--json]
```

#### Descriptor input shapes (auto-detect tie-break order)

| Shape | Detection rule | Source |
|---|---|---|
| BIP-388 wallet-policy JSON | input (after `trim_start`) begins with `{` | reversed via `wallet_export/pipeline.rs:160-205` emitter; substitution rule `@N/**` → `keys_info[N] + "/<0;1>/*"` |
| md1 card(s) | input begins with `md1` HRP (single inline) OR `--descriptor-from md1=-` stdin (one chunk per line) | `md_codec::chunk::reassemble` tree-walk on `desc.tlv` xpub material (pubkeys + fingerprints + origin-path overrides) + `desc.path_decl.paths` |
| Toolkit `@N`-placeholder descriptor | regex `@\d+` outside string-literal context | REFUSED (synthetic xpubs are non-searchable; supply a literal-xpub descriptor / md1 card / BIP-388 JSON instead) |
| External literal-xpub descriptor | else | `rust_miniscript::Descriptor::<DescriptorPublicKey>::from_str` + `iter_pk()` walk (precedent `wallet_export/pipeline.rs:177`) |

Explicit override via `--descriptor-from <node>=<value>` where `<node>` is `literal` / `md1` / `bip388`; `<value>` is a literal string or `-` for stdin.

#### Flags

| Flag | Purpose |
|---|---|
| `--phrase` / `--phrase-stdin` / `--ms1` / `--ms1-stdin` / `<positional MS1>` | seed-intake mutex (same as `path-of-xpub`) |
| `--passphrase` / `--passphrase-stdin` | optional BIP-39 passphrase; `--passphrase -` reads stdin, `@env:VAR` the environment |
| `--passphrase-exact` | use the passphrase exactly as given; without it spaces, tabs and a byte-order mark at its ends are removed, with a note (see [How `--passphrase` is read](#how---passphrase-is-read-every-subcommand)) |
| `--descriptor <VALUE>` | wallet descriptor; shape auto-detected per tie-break order |
| `--descriptor-from <NODE>=<VALUE>` | explicit shape override (`literal=` / `md1=` / `bip388=`; `-` for stdin) |
| `--language` / `--network` | BIP-39 wordlist + network selector (same defaults as `path-of-xpub`) |
| `--min-account` / `--number-of-accounts` / `--max-account` / `--add-path` | candidate-set range (same as `path-of-xpub`, including the refusal of a malformed `--add-path`; search runs once per cosigner) |
| `--json` | emit JSON envelope on stdout |
| `--no-auto-repair` | (global) skip BCH auto-fire on `--ms1` decode failure |
| `--allow-coin-type-mismatch` | go on when an origin path's coin type (`0h` or `1h`) disagrees with its key or the network: the output is for the run's network, every path is kept as written, and a warning (`warning: network mismatch (coin type) accepted with --allow-coin-type-mismatch: ...`) is printed each time. Without it the run is refused (exit 8). It never passes a key, address or file of the other network |
| `-h, --help` | print help |

#### v0.19.0 silent-default-path inference

Literal-xpub descriptors with missing `[fp/path]` annotations on `@N` cosigners trigger the same default path as `mnemonic bundle` (`m/48'/<coin>'/<account>'/2'` for `wsh(...)`, `m/48'/<coin>'/<account>'/1'` for `sh(wsh(...))`, BIP-87 `m/87'/<coin>'/<account>'` for any other `sh(...)` and for `tr(...)`; `xpub-search` records no origin, so it keeps these defaults even for the single-key shapes `bundle` refuses) + a stderr `info:` notice naming the path (`info: non-canonical descriptor; defaulting origin path for @0,@1 to m/87'/0'/0' (BIP-87). …`). The notice is printed only for a descriptor with two or more distinct keys; a one-key descriptor is no multisig, so no multisig hierarchy is named for it (the search is the same). Override per-placeholder via inline `[fp/path]xpub.../<...>/*` in the descriptor.

#### NUMS sentinel

A cosigner xpub matching the BIP-341 unspendable internal-key NUMS H point (`50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0`) is skipped — search does not run for that cosigner — and reported in the JSON envelope's `unspendable_internal_keys` array.

#### Output (text, multisig match)

```text
match: cosigner @0  m/48'/0'/0'/2'  (template=bip48-wsh, account=0)
descriptor: wsh(sortedmulti(2, [fp1/48h/0h/0h/2h]xpub1.../0/*, ...))
cosigners total: 3
matched cosigner indices: [0]
searched: 161 candidates × 3 cosigners
```

#### Output (`--json`)

```json
{
  "schema_version": "1",
  "mode": "account-of-descriptor",
  "result": "match",
  "matched_cosigners": [
    {"cosigner_index": 0, "path": "m/48'/0'/0'/2'", "template": "bip48-wsh", "account": 0}
  ],
  "cosigners_total": 3,
  "searched_count_per_cosigner": 161,
  "descriptor_shape": "literal_xpub",
  "unspendable_internal_keys": []
}
```

#### Exit codes

| Code | Meaning |
|---|---|
| 0 | At least one cosigner matched |
| 1 | No cosigner matched (`ToolkitError::XpubSearchNoMatch`) |
| 2 | Bad input (descriptor parse error, toolkit-@N refusal, no-xpub-keys refusal, seed-intake error — since Cycle F an `--ms1` decode failure always surfaces here, with a stderr advisory when a candidate correction exists) |
| 8 | network mismatch: a source of one network contradicts the run's network or another source (SPEC_network_rule); nothing was written |
| 64 | Clap arg-parse error |

The auto-fire short-circuit is **not reachable** here (Cycle F) — see [ms1
substitution-correction demotion](#mnemonic-repair-ms1-substitution-demotion).

#### Refusals

| Trigger | Refusal |
|---|---|
| Toolkit `@N`-placeholder descriptor (e.g. `wsh(sortedmulti(2, @0[fp/...], @1[fp/...]))`) | `toolkit @N descriptors carry synthetic xpubs; supply a literal-xpub descriptor, md1 card, or BIP-388 wallet-policy JSON instead` |
| Descriptor containing no extended keys (all raw public keys) | `descriptor contains no extended keys; xpub-search requires xpub-shaped cosigners` |
| Bare `tr(...)` with no key form | rust-miniscript parse error (exit 2) |
| `--descriptor-from <unknown>=...` | `--descriptor-from: <node> must be one of literal / md1 / bip388` |

### `mnemonic xpub-search address-of-xpub`

Given a parent xpub (or an mk1 card carrying an xpub) plus one or more target addresses, scan child receive (`chain=0`) and change (`chain=1`) addresses across the gap-limit window and report which targets matched at which `(chain, index)`. Takes **no seed material** — auto-fire BCH repair does not apply, and there is no argv-leakage surface beyond the (non-secret) xpub itself.

The script-type used to render each child address comes from the xpub's SLIP-0132 prefix where unambiguous (`ypub`/`upub` → P2SH-P2WPKH; `zpub`/`vpub` → P2WPKH); for neutral `xpub`/`tpub` (and any override), supply `--address-type` explicitly. Multisig SLIP-0132 prefixes (`Ypub`/`Zpub`/`Upub`/`Vpub`) are refused — use `account-of-descriptor` instead, since single-sig address derivation from a multisig cosigner xpub is semantically wrong.

#### Synopsis

```sh
mnemonic xpub-search address-of-xpub \
    {--xpub <XPUB-OR-MK1> | --xpub-stdin} \
    --target-address <ADDR> [--target-address <ADDR>]... \
    [--gap-limit 20] \
    [--external-only] \
    [--address-type <p2pkh|p2sh-p2wpkh|p2wpkh|p2tr>] \
    [--network <NET>] \
    [--json]
```

#### Flags

| Flag | Purpose |
|---|---|
| `--xpub <XPUB-OR-MK1>` | parent xpub (any SLIP-0132 single-sig prefix: `xpub`/`tpub`/`ypub`/`upub`/`zpub`/`vpub`) OR an `mk1...` bech32 card carrying an xpub. Multisig prefixes (`Ypub`/`Zpub`/`Upub`/`Vpub`) refused |
| `--xpub-stdin` | read parent xpub from stdin (single line, trailing newline stripped); mutex with `--xpub` |
| `--target-address <ADDR>` | target address to search for; repeatable; at least one required. Spaces around it and capitals (a QR code writes them) do not matter; a value that is no address is refused (exit 2) before the search |
| `--gap-limit <N>` | the index window `[0, N)` scanned on each chain (not BIP-44's "N consecutive unused addresses" rule). Default `20`. After "no match", raise it |
| `--external-only` | restrict scan to the external (receive) chain; skip change chain. Default scans both |
| `--address-type <TYPE>` | explicit script-type for child-address rendering (`p2pkh` / `p2sh-p2wpkh` / `p2wpkh` / `p2tr`). Required for neutral `xpub`/`tpub`; overrides prefix-inferred type otherwise |
| `--network <NET>` | network selector: `mainnet` / `testnet` / `signet` / `regtest`. Defaults to mainnet; an xpub of another class is refused. The (possibly mk1-decoded) `--xpub` and every `--target-address` must be of this network, or the run is refused (exit 8) before any search |
| `--json` | emit JSON envelope on stdout instead of text-form report |
| `-h, --help` | print help |

#### Worked example

```sh
# Take an externally-supplied account-level zpub and an address you suspect
# was derived from it. Confirm by index:
ZPUB="zpub6r..."           # account-0 zpub from a BIP-84 wallet
ADDR="bc1q..."             # candidate child address

mnemonic xpub-search address-of-xpub \
    --xpub "$ZPUB" \
    --target-address "$ADDR"
```

Stdout (text form, match):

```text
match: bc1q... → 0/5  (script_type=p2wpkh, chain=external, index=5)
targets: 1; matched: 1; unmatched: 0
```

Stdout (text form, no match):

```text
no match: bc1q... (searched 0/0..19 + 1/0..19)
targets: 1; matched: 0; unmatched: 1
```

The summary line reports total / matched / unmatched counts after all per-target lines.

#### JSON output

`--json` emits a versioned envelope. Schema `v1`. The `results` array carries one entry per `--target-address` in user-supplied order. Mixed match / no-match payloads are supported; the envelope shape stays stable.

Match entry:

```json
{
  "schema_version": "1",
  "mode": "address-of-xpub",
  "results": [
    {"target": "bc1q...", "result": "match", "chain": "external", "index": 5, "script_type": "p2wpkh"}
  ],
  "xpub_canonical": "xpub6...",
  "xpub_variant": "zpub",
  "gap_limit": 20
}
```

No-match entry (single target):

```json
{
  "schema_version": "1",
  "mode": "address-of-xpub",
  "results": [
    {"target": "bc1q...", "result": "no_match", "scanned_external": 20, "scanned_internal": 20}
  ],
  "xpub_canonical": "xpub6...",
  "xpub_variant": "zpub",
  "gap_limit": 20
}
```

`xpub_variant` serializes as `null` when the input was already-canonical `xpub`/`tpub` or an mk1 card (no SLIP-0132 alt-prefix swap occurred). When `--external-only` is supplied, `scanned_internal` is `0` for no-match entries.

#### Exit codes

| Code | Meaning |
|---|---|
| 0 | All targets matched |
| 1 | At least one target unmatched (`ToolkitError::XpubSearchNoMatch` with `mode: "address-of-xpub"`) |
| 2 | Bad input (xpub parse failure, address parse failure, multisig SLIP-0132 prefix, missing `--address-type` for neutral xpub) |
| 8 | network mismatch: a source of one network contradicts the run's network or another source (SPEC_network_rule); nothing was written |
| 64 | Clap arg-parse error |

P3 takes no secret material; auto-fire BCH repair does not apply.

#### Refusals

| Trigger | Refusal |
|---|---|
| Multisig SLIP-0132 prefix on `--xpub` (`Ypub` / `Zpub` / `Upub` / `Vpub`) | `address-of-xpub is single-sig only; the <Ypub\|Zpub\|Upub\|Vpub> prefix is a multisig SLIP-0132 variant. Multisig address derivation requires the full descriptor — use xpub-search account-of-descriptor to find the matching account.` |
| Neutral `xpub`/`tpub` with no `--address-type` | `xpub has no SLIP-0132 single-sig prefix signal — supply --address-type <p2pkh\|p2sh-p2wpkh\|p2wpkh\|p2tr>.` |
| Both `--xpub` and `--xpub-stdin` supplied | clap mutex error |
| Neither `--xpub` nor `--xpub-stdin` supplied | `supply --xpub <VALUE> or --xpub-stdin` |
| No `--target-address` supplied | clap `required` error |
| `--target-address hello` | `--target-address hello is not an address. Give the whole address, and nothing beside it (no "bitcoin:" either).` |

### `mnemonic xpub-search passphrase-of-xpub`

Given a seed (BIP-39 phrase OR ms1 card) **plus a specific passphrase** + a target xpub (or mk1 card carrying an xpub), verify that this passphrase produces the xpub under the seed at one of the standard derivation templates (BIP-44 / BIP-49 / BIP-84 / BIP-86 single-sig + BIP-48 multisig at `script_type ∈ {1', 2', 3'}` + BIP-87 multisig `m/87'/<coin>'/<account>'` + BIP-45 `m/45'` once) × account range. Same candidate-set + first-match-wins primitive as `path-of-xpub`; the semantic difference is that this mode answers **"does THIS passphrase produce the xpub?"** rather than **"what path produced this xpub?"**.

The passphrase source is **mandatory**: exactly one of `--passphrase` / `--passphrase-stdin` / `--passphrase-candidates-file` must be supplied. Omitting all three is a clap arg-parse error (exit 64).

**Candidate-list scan (`--passphrase-candidates-file`, v0.46.0).** Instead of one passphrase, supply a text file with **one candidate passphrase per line** (no argv exposure). The command derives the master seed per candidate and stops at the **first** that produces `--target-xpub`, reporting the matching **file line number** to stdout (the matching passphrase itself is never printed: it is that line of your file). Blank lines are skipped; each non-blank line is a literal candidate (only the trailing newline/CR is stripped — no other trimming, since a passphrase is an exact byte string). When the line that matched begins or ends with a space, a tab or a byte-order mark, a `note:` says that every other command needs `--passphrase-exact` with it. No match ⇒ exit 1 with the count of candidates tried. This is bounded **verification of a list you supply** — for keyspace *generation* (wordlists, masks, typo models) use [`btcrecover`](https://github.com/3rdIteration/btcrecover) (see the passphrase-recovery note at the top of this chapter). The candidate file is sensitive (holds secret candidates); it is classified as a path (non-secret) flag.

#### Synopsis

```sh
mnemonic xpub-search passphrase-of-xpub \
    {--phrase <BIP39> | --phrase-stdin | --ms1 <MS1> | --ms1-stdin | <positional MS1>} \
    {--passphrase <P> | --passphrase-stdin | --passphrase-candidates-file <PATH>} [--passphrase-exact] \
    --target-xpub <XPUB-OR-MK1> \
    [--language <LANG>] [--network <NET>] \
    [--min-account 0] [--number-of-accounts 20] [--max-account <N>] \
    [--add-path <PATH>]... \
    [--json]
```

#### Flags

| Flag | Purpose |
|---|---|
| `--phrase <PHRASE>` | master BIP-39 phrase (inline); refused at exit 8 before parsing (see [argv refusal](#argv-refusal)); only `--allow-argv-secret` admits it, with an argv-leakage advisory; use `--phrase-stdin` |
| `--phrase-stdin` | read master BIP-39 phrase from stdin |
| `--ms1 <MS1>` | ms1 card carrying BIP-39 entropy (inline); used as given, with a warning (see [argv refusal](#argv-refusal)); use `--ms1-stdin` |
| `--ms1-stdin` | read ms1 card from stdin (single chunk) |
| `<positional MS1>` | positional ms1 card (HRP-autodetect). Like every `ms1` card on argv it is used as given, with a warning (see [argv refusal](#argv-refusal)). Use `--ms1-stdin`. An `mt1` string or prefix positional is warned about the same way and read by no mode here. BIP-39 phrase text is NOT accepted positionally (no HRP for autodetect) |
| `--passphrase <P>` | BIP-39 passphrase; `-` reads stdin, `@env:VAR` the environment; any other (literal) value is refused at exit 8 before parsing (see [argv refusal](#argv-refusal)); only `--allow-argv-secret` admits it, with an argv-leakage advisory. One of the mandatory passphrase-source group |
| `--passphrase-stdin` | read BIP-39 passphrase from stdin (NULL-byte-preserving; single trailing newline stripped). One of the mandatory passphrase-source group |
| `--passphrase-exact` | use the passphrase exactly as given; without it spaces, tabs and a byte-order mark at its ends are removed, with a note (see [How `--passphrase` is read](#how---passphrase-is-read-every-subcommand)) |
| `--passphrase-candidates-file <PATH>` | scan a text file of candidate passphrases (one per line, no argv exposure); first match wins, reports the file line, never the passphrase; exit 1 if none match. Each line is tried exactly as it is; a `warning:` names, by number, the lines that begin or end with a space or hold a character that cannot be seen. When the line that matched begins or ends with a space, a tab or a byte-order mark, a `note:` says that every other command needs `--passphrase-exact` with it. One of the mandatory passphrase-source group. `-` reads stdin; a file named `-` is `./-`. |
| `--target-xpub <XPUB-OR-MK1>` | target xpub (any SLIP-0132 prefix: `xpub`/`tpub`/`ypub`/`Ypub`/`zpub`/`Zpub`/`upub`/`Upub`/`vpub`/`Vpub`) OR an `mk1...` bech32 card carrying an xpub |
| `--language <LANGUAGE>` | BIP-39 wordlist (default `english`) |
| `--network <NETWORK>` | network selector: `mainnet` (default) / `testnet` / `signet` / `regtest` |
| `--min-account <N>` | lower bound of account-index iteration, inclusive (default `0`) |
| `--number-of-accounts <N>` | window size starting at `--min-account` (default `20`) |
| `--max-account <N>` | optional upper bound; effective end is `max(min_account + number_of_accounts, max_account + 1)`; every account in the window must be below `2^31` (exit 64 otherwise) |
| `--add-path <PATH>` | additional derivation path pattern (repeatable). Literal token `account'` (or `account`) substituted with each iterated account index. Patterns without an `account` token are searched once at the literal path. Hardened steps take `'` or `h`; a pattern that is not a derivation path (a typographic quote `’`, `H`, a trailing `/`) is refused with exit 2 naming it. Before this, such a pattern was silently skipped and the run reported no match. |
| `--json` | emit JSON envelope on stdout instead of text-form |
| `--no-auto-repair` | (global) skip BCH auto-fire on `--ms1` decode failure; preserve typed decode error exit |
| `-h, --help` | print help |

Seed-intake mutex (identical to `path-of-xpub`): exactly one of `{--phrase, --phrase-stdin, --ms1, --ms1-stdin, positional}` is required. Auto-fire BCH repair applies ONLY to the `--ms1` decode-failure path.

#### Stderr advisory (always emitted)

Every invocation emits the following advisory on stderr BEFORE the search starts (it does not gate on match / no-match):

```text
note: passphrase verification searches the standard BIP-44/49/84/86, BIP-48 and BIP-87 paths over the account range plus m/45' once; if the wallet uses a non-standard path, supply --add-path or use `xpub-search path-of-xpub` to find the path first.
```

The advisory is load-bearing UX: a "no match" result does NOT prove the passphrase is wrong — only that no standard path under the (seed, passphrase) pair produces the target. Users with non-standard paths must extend the candidate set via `--add-path`, or solve the path-lookup separately via `path-of-xpub`.

#### Worked example

```sh
# Test BIP-39 phrase (12-word vector from BIP-39 spec)
PHRASE="abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"

# Suppose a wallet's account-0 zpub was derived from this seed + passphrase "satoshi".
# Verify by supplying the passphrase + the target xpub:
# The phrase goes on stdin and the passphrase in the environment: either
# one typed on the command line is refused (exit 8). Let the shell ask for
# the passphrase (Bash or Zsh): an `export PASS=...` line stays in its history.
printf 'Passphrase: ' >&2
IFS= read -rs PASS
export PASS
printf '%s' "$PHRASE" | mnemonic xpub-search passphrase-of-xpub \
    --phrase-stdin \
    --passphrase @env:PASS \
    --target-xpub "$ZPUB"
```

For your own phrase, leave out the `PHRASE=` line and `printf '%s' "$PHRASE" |`:
the command waits for the phrase. Type it, press Enter, then Ctrl-D (on Windows,
Ctrl-Z then Enter).

Stdout (text form, match):

```text
match: m/84'/0'/0'  (template=bip84, account=0)
target-xpub: xpub6... (normalized from zpub; variant=zpub)
searched: 161 candidate paths
```

**Candidate-list scan (`--passphrase-candidates-file`).** Supply a text file of
candidate passphrases (one per line) instead of a single `--passphrase`. The
scan stops at the first candidate that produces the target and reports the
matching **file line** (the passphrase itself is never printed):

```sh
umask 077
dir=$(mktemp -d -p /dev/shm)
# Type one candidate per line, then press Enter and Ctrl-D. What you type here
# does not go into the shell's history.
cat > "$dir/candidates.txt"
printf '%s' "$PHRASE" | mnemonic xpub-search passphrase-of-xpub \
    --phrase-stdin \
    --passphrase-candidates-file "$dir/candidates.txt" \
    --target-xpub "$ZPUB"
rm -r "$dir"
```

Here the lines were `hunter2`, `satoshi` and `correct horse battery staple`.
See [A file or a variable that holds a secret](#secret-files).

Stdout (text form, match on line 2) — plus a `note: <file> holds candidate passphrases — treat as sensitive` advisory on stderr:

```text
match: candidate on line 2 derives the target xpub at m/84'/0'/0' (template=bip84, account=0)
target-xpub: xpub6... (normalized from zpub; variant=zpub)
searched: 161 candidate paths per passphrase
```

#### JSON output

`--json` emits a versioned envelope. Schema `v1`. Same shape as `path-of-xpub` with `mode` substituted (separate `PassphraseOfXpubResult` body type keeps future divergence clean). Match shape:

```json
{
  "schema_version": "1",
  "mode": "passphrase-of-xpub",
  "result": "match",
  "path": "m/84'/0'/0'",
  "template": "bip84",
  "account": 0,
  "target_xpub_canonical": "xpub6...",
  "target_xpub_variant": "zpub",
  "searched_count": 161
}
```

No-match shape:

```json
{
  "schema_version": "1",
  "mode": "passphrase-of-xpub",
  "result": "no_match",
  "path": null,
  "template": null,
  "account": null,
  "target_xpub_canonical": "xpub6...",
  "target_xpub_variant": "zpub",
  "searched_count": 161
}
```

`target_xpub_variant` serializes as `null` when the target was supplied in canonical xpub/tpub form (no SLIP-0132 alt-prefix swap occurred). The field is always emitted (not skipped) to keep the JSON envelope structurally stable across runs.

**Candidate-list scan fields.** With `--passphrase-candidates-file`, the `match`
body additionally carries `matched_candidate_line` (1-indexed file line; the matching passphrase itself is
never printed, it is already in your file), and the
`no_match` body carries `candidates_tried` (#non-blank lines tried). These fields
use `skip_serializing_if` — they are ABSENT (not `null`) on the single-`--passphrase`
path, so that envelope is byte-unchanged:

```json
{ "schema_version": "1", "mode": "passphrase-of-xpub", "result": "match",
  "path": "m/84'/0'/0'", "template": "bip84", "account": 0,
  "target_xpub_canonical": "xpub6...", "target_xpub_variant": "zpub",
  "searched_count": 161, "matched_candidate_line": 2 }
```

#### Exit codes

| Code | Meaning |
|---|---|
| 0 | Match found (this passphrase produces the target xpub at one of the searched paths) |
| 2 | Bad input (BIP-39 parse failure, xpub parse failure, mk1 decode failure, or an `--ms1` decode failure — since Cycle F an `--ms1` substitution-correction never short-circuits here; the original decode error always surfaces, with a stderr advisory when a candidate correction exists) |
| 1 | No match — single passphrase (`XpubSearchNoMatch`), OR no candidate in `--passphrase-candidates-file` produced the target (`XpubSearchPassphraseCandidatesExhausted`, with the count of candidates tried; an all-blank/empty file gets a tailored "no candidates" note) |
| 8 | network mismatch: a source of one network contradicts the run's network or another source (SPEC_network_rule); nothing was written |
| 64 | Clap arg-parse error (missing/duplicate passphrase source — exactly one of `--passphrase` / `--passphrase-stdin` / `--passphrase-candidates-file`) |

The auto-fire short-circuit is **not reachable** by this subcommand (Cycle F) — see [ms1
substitution-correction demotion](#mnemonic-repair-ms1-substitution-demotion).

#### Refusals

| Trigger | Refusal |
|---|---|
| None of `--passphrase` / `--passphrase-stdin` / `--passphrase-candidates-file` supplied | clap `the following required arguments were not provided` error (exit 64) |
| More than one of the three passphrase sources supplied | clap `passphrase_source` group mutex error (exit 64) |
| Positional argument with no `ms1` HRP (e.g., a BIP-39 phrase typed positionally) | `BIP-39 phrase must be supplied via --phrase or --phrase-stdin (no HRP for positional autodetect)` |
| Multiple seed-intake flags supplied | clap mutex error |
| Invalid SLIP-0132 prefix on `--target-xpub` | xpub parse error (exit 2) |

#### Advisories

| Trigger | Stderr advisory |
|---|---|
| Inline `--phrase <v>` **with `--allow-argv-secret`** (without it: refused at exit 8 before parsing) | `warning: secret material on argv (--phrase) — pipe via --phrase-stdin to avoid /proc/$PID/cmdline exposure` |
| Inline `--ms1 <v>` (used as given, never refused) | `warning: argument N (L characters) looks like a secret (an ms1 share); ...`, the channel line `--ms1-stdin`, then one history block |
| Literal `--passphrase <v>` (not `-`, not `@env:VAR`) **with `--allow-argv-secret`** (without it: refused at exit 8 before parsing) | `warning: secret material on argv (--passphrase) — read it privately with --passphrase - or --passphrase-stdin (stdin), or --passphrase @env:VAR (environment variable)` |
| Every invocation (before search starts) | `note: passphrase verification searches the standard BIP-44/49/84/86, BIP-48 and BIP-87 paths over the account range plus m/45' once; if the wallet uses a non-standard path, supply --add-path or use \`xpub-search path-of-xpub\` to find the path first.` |

### `mnemonic xpub-search address-of-seed`

Given one or more seeds and one or more addresses you know the wallet holds,
search the common derivation paths — and, for multisig, which key sits in
which slot — for the wallet that produces them. On a match it prints the full
path of every matched address and the whole `mnemonic bundle` command that
mints that wallet. It writes no cards and changes nothing.
(`design/SPEC_xpub_search_address_of_seed.md`, approved 2026-11-26.)

#### Synopsis

```sh
mnemonic xpub-search address-of-seed \
    --target-address <ADDR> [--target-address <ADDR>]... \
    { --phrase <@env:VAR> | --phrase-stdin | --ms1 <MS1> | --ms1-stdin | <MS1>
      | --from <phrase|ms1|entropy|seedqr>=<-|@env:VAR> [--from ...]... } \
    [--passphrase <-|@env:VAR> | --passphrase-stdin] [--passphrase-exact] [--language <L>] \
    [--descriptor <D> | --descriptor-file <FILE> | --descriptor-from md1=<CHUNK|->...] \
    [--cosigner [@N=]<xpub|[fp/path]xpub|mk1>]... \
    [--min-account 0] [--number-of-accounts 20] [--max-account <N>] [--add-path <T>]... \
    [--gap-limit 20] [--external-only] [--independent-paths] [--refugium-seats] \
    [--network mainnet] [--json]
```

#### Flags

| Flag | Purpose |
|---|---|
| `--target-address <ADDR>` | an address the wallet holds; repeatable, at least one. Classified by its decoded scriptPubKey; one that does not belong to `--network` is refused (exit 8, the network rule) |
| `--phrase <PHRASE>` / `--phrase-stdin` / `--ms1 <MS1>` / `--ms1-stdin` / `<MS1>` | one seed, as in the sibling modes. Inline `--phrase` is refused by the argv guard unless `--allow-argv-secret`; an inline `--ms1` or a positional `<MS1>` is used as given and gets the stderr warning instead. Use `@env:VAR` or stdin |
| `--from <node>=<value>` | two or more seeds: `phrase`, `ms1`, `entropy` or `seedqr`, each `=-` (stdin, at most one) or `=@env:VAR`; repeatable. Seeds are numbered from 0 in the order given. Conflicts with the one-seed flags |
| `--passphrase <-\|@env:VAR>` / `--passphrase-stdin` | one BIP-39 passphrase, applied to every seed (see [How `--passphrase` is read](#how---passphrase-is-read-every-subcommand)). It changes the master fingerprint the output and the printed command use |
| `--passphrase-exact` | use the passphrase exactly as given; without it spaces, tabs and a byte-order mark at its ends are removed, with a note (see [How `--passphrase` is read](#how---passphrase-is-read-every-subcommand)) |
| `--language <L>` | BIP-39 wordlist. Default `english`. One language for every seed: seeds of two languages cannot be combined in one run |
| `--descriptor <D>` | an `@N` template (`wsh(sortedmulti(2,@0/<0;1>/*,@1/<0;1>/*))`), a keyed descriptor (its targets are confirmed directly and the seeds placed by key derivation), or a BIP-388 policy JSON. Without it the search is single-sig: `pkh`, `sh(wpkh)`, `wpkh` and `tr`, each over `@0/<0;1>/*` |
| `--descriptor-file <FILE>` | the same, read from a file. A BIP-380 checksum (`#…`) is verified and accepted. A literal xpub written beside `@N` placeholders is taken as a placed cosigner. `-` reads stdin; a file named `-` is `./-`. |
| `--descriptor-from md1=<CHUNK\|->` | a keyless md1 template (repeat per chunk, or `md1=-` for stdin); its recorded origin paths pin the search |
| `--cosigner [@N=]<KEY>` | a key that is not a seed: an xpub, `[fp/path]xpub` or mk1. `@N=` states its slot; without it the slot is searched. An mk1's chunks may be given one per `--cosigner` (grouped by the chunk-set id in their headers) or together in one value; placed chunks repeat `@N=` per chunk. Needs `--descriptor`. Private keys are refused and never echoed |
| `--min-account <N>` / `--number-of-accounts <N>` / `--max-account <N>` | the account window. Default `[0, 20)`: BIP-44, 49, 84, 86, BIP-48 script types 1', 2', 3' and BIP-87 per account, plus `m/45'` once (161 paths) |
| `--add-path <PATH>` | another derivation path pattern (`account'` substituted per account); repeatable. Hardened steps take `'` or `h`; a pattern that is not a derivation path (a typographic quote `’`, `H`, a trailing `/`) is refused (exit 2, naming it), never skipped. One that repeats a searched path (also spelt another way, `m/0'` beside `m/0h`) is dropped, as is a repeated `--target-address` |
| `--gap-limit <N>` | the index window `[0, N)` on each searched chain — not BIP-44's "N consecutive unused addresses" rule. Default `20`, at most 2^31; see the cache ceiling below |
| `--external-only` | search use-site alternative 0 only (the receive chain under `<0;1>`) |
| `--independent-paths` | multisig: each seed at its own path (C^k path tuples) instead of every seed at the same path |
| `--refugium-seats` | add the Refugium seat paths `m/270028'/coin'/n'`: all 256 for one key; for multisig the 8 rounds of each slot's seat (`n = 32r + slot`); all keys must use seats together or standard paths together. Even with `--independent-paths`, the search skips mixed seat and standard tuples |
| `--network <NET>` | `mainnet` (default), `testnet`, `signet` or `regtest`; also sets the coin level of every path |
| `--json` | one JSON document on stdout (`mode: "address-of-seed"`) |
| `--no-auto-repair` | global flag; skip auto-fire BCH repair on a decode failure |

The search is the whole space: a hit does not stop it. Before any key is
derived, stderr states (`estimate:`) the candidate and script counts, the
account-key derivations and the child-key cache with their estimated time,
and the estimated memory; once the keys exist, a `scan estimate:` line gives
the scan's estimated time (progress follows when it passes 30 s). Three
ceilings refuse a run before it starts (exit 2), naming the flags that narrow
it: more than 10^15 candidate scripts; a child-key cache of more than 2^26
keys (paths × chains × `--gap-limit` per key: one seed at the default 161
paths reaches it at a `--gap-limit` of about 208,000); and an estimated
memory (the path lists plus the child-key cache) above 6144 MB, which a very
wide account window reaches first (for example `--number-of-accounts
3000000`).

In JSON, `slots[].template` describes how that key was placed. A standard
search reports `bip44`, `bip48`, `bip49`, `bip84`, `bip86` or `bip87`, even
in keyed mode. Other values are `bundle-sh-default` (bare sh), `add-path`,
`refugium-seat`, `keyed`, `cosigner` (supplied public key), `stated`
(descriptor path) and `md1` (card path).

#### Worked example

```sh
# In Bash or Zsh; type the phrase at the prompt.
printf 'Phrase: ' >&2
IFS= read -rs SEED_A
export SEED_A
mnemonic xpub-search address-of-seed --phrase @env:SEED_A \
    --target-address bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu
```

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

For multisig, one address cannot tell `multi` from `sortedmulti`: at any one
index, `multi` with its keys in sorted order gives the same script. Every
match therefore gets a twin check; when the twin also fits every target the
result is exit 4, both wallets are printed with their commands, and the first
three indices where the two wallets' addresses differ are listed so you can
decide from your own records (or rerun with one of them as a second
`--target-address`).

The printed command is built from references, never from a secret: a seed
given as `-` or `@env:VAR` is repeated that way; one typed inline or given as `@fd:N` becomes `-`
(if nothing else reads stdin) or `@env:MNEMONIC_SEED_<i>`, and an inline
passphrase `@env:MNEMONIC_PASSPHRASE`. When spaces, tabs or a byte-order mark
were removed from the passphrase, a note (in JSON, `redaction_note`) says to
give the command the passphrase without them and not to add
`--passphrase-exact`; until then `bundle` refuses it (exit 8). A match at a path
step of 2^29 or more
(md1 cannot record it), or at the master `m` itself (`--add-path m`; a card
cannot record the master as a key origin), prints the path and no command
(exit 4, `path_unrecordable`). A cosigner xpub with no
origin gets the shape's canonical origin, marked assumed, when its own header
fits it, and a placeholder otherwise; the header shows only the depth and the
last step, so an xpub at another account can fit too: check the path against
your records.

#### JSON output

`{"schema_version":"1","mode":"address-of-seed","result":"match|unverified|no_match","reasons":[...],"wallets":[...],"unmatched_targets":[...],"seeds_without_match":[...],"searched":{...}}`.
Each `wallets[]` entry carries `role` (`found` or `twin`), `twin_of`,
`from_user_template`, `descriptor`, `script_type`, `merged_forms`, `slots`
(`slot`, `source`, `seed_index`, `master_fingerprint`, `stated_fingerprint`,
`origin_path`, `origin_known`, `template`, `account`, `refugium_seat`,
`refugium_round`), `targets` (`address`, `alternative`, `step`, `index`, and
each slot's full `path`, null for a cosigner whose origin is not known), `distinguishing`, `bundle_command` (null when none
can be printed, with `bundle_command_unavailable` saying why: `path_unrecordable`,
`origin_unknown`, `passphrase_limit`, a passphrase that `bundle` does not take, or
`sortedmulti_nested`, a `sortedmulti()` inside another fragment, of which no card can be made),
`bundle_command_redacted` and `redaction_note`. The normative shape is the
spec's §6.

#### Exit codes

| Code | Meaning |
|---|---|
| 0 | one wallet (one per seed when several seeds are searched without a descriptor), every target in it, no twin, mintable by the printed command as printed (no command is printed when `bundle` does not take the passphrase, or for a `sortedmulti()` inside another fragment; as printed means with the passphrase given without the spaces at its ends, when the note says so) |
| 1 | nothing matched (`XpubSearchNoMatch`, `result: "no_match"`) |
| 2 | malformed phrase or address; or a refusal that needs input (`XpubSearchRefusal`): a slot without a key, more keys than slots, the same seed twice, a seed that equals no key of a keyed descriptor, targets none of which a searched script can produce, private-key material, `/*h`, a fixed single step, a bare `@N`, a count or memory estimate above its ceiling, a malformed `--add-path`, two keys for one `--cosigner @N=` slot, a keyed shape a card cannot record (named by the key you typed) |
| 4 | a wallet was found but must be verified (`XpubSearchUnverified`, `result: "unverified"`, `reasons` among `twin`, `split`, `unmatched`, `path_unrecordable`, `origin_unknown`, `cap`) |
| 8 | refused: secret material on argv, or a target on another network |
| 32 | an unset `@env:VAR`, an input file or stdin that cannot be read, or a stdout failure |
| 64 | clap usage error, or a conflict or bad setting on the command line: a second stdin reader, `--cosigner` without `--descriptor`, `--gap-limit` out of range |

## `mnemonic compare-cost`

Compare per-spending-condition cost of wrapping the same miniscript as
`wsh(M)` (Segwit v0 native) versus `tr(NUMS, {M})` (Taproot,
script-path-only, with the BIP-341 H-point as the unspendable internal
key). For every minimal satisfying assignment of `M` — every distinct
"spending condition" — emit one row showing the witness-bytes cost
under each wrapper in virtual bytes, in sats at the user-supplied
feerate, and the `Δ` between the two.

See [Consensus-masked relative timelocks](#consensus-masked-relative-timelocks)
for the non-blocking `older()` advisory this command emits on intake.

Cost is computed via rust-miniscript v13's `Descriptor::plan(...)`
API. `Plan::witness_size()` counts the witness items, their length
prefixes and the stack-count varint, and for `tr` the tapscript and
control block. For `wsh` the plan's template omits the witnessScript,
so `compare-cost` adds it as one more witness item (the script plus its
length prefix) and re-encodes the stack-count varint. Per-input
costs include the constant 41 vB SegWit-input overhead (36-byte
outpoint + 1-byte scriptSig-length-zero + 4-byte sequence) so the
absolute `wsh vB` and `tr vB` numbers match what Sparrow / Bitcoin
Core / mempool fee-estimators report.

### Synopsis

```sh
mnemonic compare-cost {--miniscript <STR> | --descriptor <STR> | stdin (when non-TTY)} [--feerate <SATS_PER_VB>] [--max-conditions <N>] [--json]
```

### Flags

| Flag | Purpose |
|---|---|
| `--miniscript <STR>` | bare miniscript fragment with abstract labels (`pk(A)`, `pk(B)`, …) or concrete hex pubkeys; cost is key-agnostic so abstract labels auto-substitute to deterministic dummy keys. Mutually exclusive with `--descriptor`. A word that looks like a private key (WIF, Casascius mini key, `xprv`, `nsec1`, `ms1`) is refused without being printed (exit 2), in either flag and on stdin. |
| `--descriptor <STR>` | full descriptor — `wsh(M)`, `sh(wsh(M))`, or single-leaf `tr(IK, {M})` (v0.28.0). The wrapper is stripped to recover the inner miniscript `M` before the comparison. Multi-leaf `tr(IK, {M1, M2, ...})` and keypath-only `tr(IK)` are refused with exit `2`. Mutually exclusive with `--miniscript`. |
| `--feerate <SATS_PER_VB>` | decimal sats per virtual byte for the sats columns; default `1.0`, max `10000.0`. Out-of-range values exit `64`. |
| `--max-conditions <N>` | hard cap on raw enumeration size `n_abs × n_rel × 2^(\|signers\|+\|preimages\|)`; exceeding the cap exits `8` (refused; raise the cap to proceed) before any enumeration. Default `4096` (permits up to 10 signers+preimages). When `>256`, a soft warn-trail entry appears in `notes[]` once 256 rows are produced. Min `1`. |
| `--json` | emit a JSON envelope on stdout instead of the plaintext aligned-column table. |
| `--help` | print help. |

When neither `--miniscript` nor `--descriptor` is supplied and stdin
is not a terminal, the first non-blank line of stdin is read and
classified: if its top-level identifier is in `{wsh, sh, tr, wpkh,
pkh, combo, addr, rawtr, raw}` it routes as a descriptor, otherwise
as a miniscript. If both flags are supplied, the command exits `64`
(clap `conflicts_with`).

### Row labels

Each row is labeled by the minimal satisfying assignment that
produces it. Components are joined by ` + `:

- **Signers** — the user's input label (`A`, `Alice`, …) for the
  abstract-label case; `key[i]` (AST-order index) for concrete-key
  input where no user label is available.
- **Preimages** — `preimage(h<i>)` in AST-order, one per distinct hash
  digest (a digest repeated in several `sha256` / `hash256` /
  `ripemd160` / `hash160` leaves is one preimage).
- **Absolute timelocks** — `after(height)` for block-height locks
  (`after(N)` with `N<500_000_000`), `after(time)` for MTP-time locks
  (`N≥500_000_000`).
- **Relative timelocks** — `older(blocks)` for sequence-based locks
  (`older(N)` with the TIME_LOCK_FLAG / bit 22 clear),
  `older(512s)` for 512-second-interval locks (bit 22 set).

### Worked examples

**1. Bare miniscript with `--feerate` set:**

```sh
mnemonic compare-cost --miniscript 'or_b(pk(A),s:pk(B))' --feerate 25.0
```

Stdout:

```{.text include="41-compare-cost-orb.out"}
PLACEHOLDER — generated from transcripts/41-compare-cost-orb.out at build
```

Either A or B can sign alone; both pay the same cost. tr costs `+6`
vB more per spend than wsh because the tr witness carries an extra
33-byte control block.

**2. Timelocked recovery path (SPEC §5 hero example):**

```sh
mnemonic compare-cost --miniscript 'or_d(pk(A),and_v(v:pk(B),older(144)))'
```

Stdout:

```{.text include="41-compare-cost-ord.out"}
PLACEHOLDER — generated from transcripts/41-compare-cost-ord.out at build
```

Two rows: A can sign at any time (no timelock needed); B can sign
after 144 blocks (the recovery path costs `+1` vB more than A's
direct path on both wrappers).

**3. Descriptor input via stdin, JSON output:**

```sh
echo 'wsh(pk(02998512205ec6a5cdb77d5b4f7de63c560d1e846162612ee178c49e7b6cc44fb9))' | \
  mnemonic compare-cost --json
```

Stdout:

```{.text include="41-compare-cost-json.out"}
PLACEHOLDER — generated from transcripts/41-compare-cost-json.out at build
```

The stdin path auto-classifies the input as a descriptor (top-level
identifier `wsh`); the JSON envelope's `input.form` field records the
chosen path. For `--descriptor` input the `extracted_miniscript` field
holds the wrapper-stripped inner miniscript M (SPEC §5) — note the
example above shows `pk(02998512…)` in that field, not the full
`wsh(pk(02998512…))` the user supplied.

**4. Single-leaf `tr(IK, {M})` with a non-NUMS internal key (v0.28.0):**

```sh
mnemonic compare-cost --descriptor \
  'tr(f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9,pk(dff1d77f2a671c5f36183726db2341be58feae1da2deced843240f7b502ba659))' \
  --feerate 25.0
```

Stdout:

```{.text include="41-compare-cost-tr-ik.out"}
PLACEHOLDER — generated from transcripts/41-compare-cost-tr-ik.out at build
```

The per-condition table compares `wsh(M)` against the script-path of
`tr(NUMS, {M})` (the script-path is canonicalized to a NUMS internal
key for the comparison so the wsh and tr sides are like-for-like
script-spend cost). Because the user supplied a non-NUMS internal key,
the **keypath-spend** path is also available: signing with the IK
directly costs `58 vB` (Schnorr 64B + length prefix + stack-count = 66
witness bytes; `(164+66+3)/4 = 58`). That annotation line is the
cheapest spend if signing with IK is acceptable for the wallet's
spending policy.

When `IK == NUMS`, the keypath-spend cost is **not** surfaced — the
NUMS H-point has no known discrete-log so signing under it is
impossible by construction; only the script-path is meaningful.

The internal key is reverse-projected from x-only (32B) to compressed
(33B) by prepending the byte `0x02` (BIP-340 lift-x even-y LOCK; SPEC
§11.2). Cost is parity-invariant — the choice of `0x02` over `0x03`
does not affect any vbyte count — so the LOCK is a convention for
deterministic round-trips, not a cost-load-bearing decision. (Pinned
by `tests/cli_compare_cost.rs::cost_is_parity_invariant_02_vs_03`.)

Multi-leaf `tr(IK, {M1, M2, ...})` is rejected; supply one leaf at a
time via `--miniscript`. Keypath-only `tr(IK)` with no script-tree is
also rejected — there's no inner miniscript to compare.

### Notes catalog

The `notes[]` array in JSON output (and the trailing `note:` lines
in plaintext output) carry advisory text. Known entries:

| Note | Trigger |
|---|---|
| `per-condition vbytes are rounded individually; …` | always present (vbyte rounding caveat per §4). |
| `feerate is 0; sats columns will be 0` | `--feerate 0.0`. |
| `enumeration reached soft threshold; <N> conditions shown` | row count ≥ 256 (or `--max-conditions` if smaller). |
| `input had concrete keys; cost is identical to the abstract case` | input contained no abstract labels. |
| `input contains hash-preimage fragments; …` | input has at least one `sha256` / `hash256` / `ripemd160` / `hash160` leaf. |
| `input had a non-NUMS internal key IK; …` | (v0.28.0) `--descriptor tr(IK, {M})` with `IK ≠ NUMS`. The advisory carries the IK hex; the JSON envelope's `keypath_spend` field carries the keypath-spend cost (`{ internal_key_xonly_hex, vbytes: 58, sats }`); plaintext output adds a `Keypath-spend (via IK …): 58 vB \| <SATS> sats` annotation line below the per-condition table. |
| `input had a p2sh wrapper, sh(wsh(M)); …` | `--descriptor sh(wsh(M))`. The `wsh` figures and deltas already include the 35 vB per input for the redeem-script push. |

### Exit codes

| Condition | Exit |
|---|---|
| success (rows emitted; advisories in `notes[]`) | `0` |
| input parse error (malformed miniscript / descriptor) | `2` |
| no input supplied (TTY stdin + no flag) | `64` |
| empty input on stdin | `2` |
| miniscript valid in only one of {Segwitv0, Tap} after `multi↔multi_a` rewrite | `2` |
| unsupported wrapper (pkh, wpkh, bare, keypath-only `tr(IK)` with no script-tree) | `2` |
| multi-leaf `tr(IK, {M1, M2, ...})` (one-leaf-at-a-time via `--miniscript`) | `2` |
| eager precheck exceeded `--max-conditions` cap (raise the cap to proceed) | `8` |
| miniscript has zero satisfying conditions | `2` |
| `--miniscript` AND `--descriptor` both supplied | `64` (clap mutex) |
| `--feerate` out of `[0.0, 10000.0]` or non-numeric | `64` |
| `--max-conditions 0` | `64` |

## `mnemonic build-descriptor` (v0.50.0; archetype presets v0.51.0; `--allow` v0.52.0) {#mnemonic-build-descriptor}

Build a **validated `wsh(...)` descriptor** + its **BIP-388 wallet-policy**
from a **versioned JSON policy-tree spec**. The spec is a fragment-level
miniscript tree (keys, multisig, timelocks, hashlocks, combinators); the
engine renders it to a concrete multipath descriptor and runs it through a
**fail-closed validation gate** before emitting anything. Like `restore`
/ `export-wallet`, build-descriptor is **watch-only-out** — it takes
cosigner **xpub**s and NEVER accepts secret material (an extended private
key `xprv` / WIF in a key node is refused, exit 2, without ever echoing the
key). It does not sign.

The engine is a deterministic renderer + validator, **not** a policy
compiler — you author the exact fragment tree (wrappers explicit), and a
mis-typed or unsafe tree is rejected with a node-addressed diagnostic.

### Synopsis

```sh
mnemonic build-descriptor --spec <FILE|-> [--allow <RULE>]… [--network <NET>] [--format <FMT>] [--json]
mnemonic build-descriptor --scheme <NAME> <PARAMS…> [--allow <RULE>]… [--format <FMT>] [--json]
mnemonic build-descriptor --scheme <NAME> <PARAMS…> --emit-spec   # print the lowered spec JSON
mnemonic build-descriptor --spec-schema      # dump the node-tree grammar and exit
```

### The spec (`--spec`)

A versioned JSON document `{"schema_version": 1, "wrapper": "wsh", "root": <node>}`
(`deny_unknown_fields` — typo'd fields are rejected). Each `<node>` is an
**externally-tagged** object (exactly one key). The fragment set (run
`mnemonic build-descriptor --spec-schema` for the machine-readable grammar):

| Node | miniscript | Notes |
|---|---|---|
| `{"pk": "<key>"}` / `{"pkh": "<key>"}` | `pk` / `pkh` | `<key>` = a concrete `[fp/path]xpub`; the engine appends the `/<0;1>/*` multipath suffix |
| `{"multi": {"k": K, "keys": [..]}}` / `{"sortedmulti": …}` | `multi` / `sortedmulti` | `1 ≤ k ≤ n`; `sortedmulti` only as the root: miniscript has no such fragment, and Bitcoin Core refuses it inside another node |
| `{"older": N}` / `{"after": N}` | `older` / `after` | relative / absolute timelock |
| `{"sha256": "<hex>"}` (+ `hash256`/`hash160`/`ripemd160`) | hashlocks | 64-hex (sha256/hash256) or 40-hex (hash160/ripemd160) |
| `{"and_v": [A,B]}` / `{"or_d": …}` / `{"or_i": …}` / `{"or_b": …}` | binary combinators | exactly 2 children |
| `{"andor": [A,B,C]}` | `andor` | exactly 3 children |
| `{"thresh": {"k": K, "subs": [..]}}` | `thresh` | k-of-n over sub-policies |
| `{"wrap": {"w": "<wrappers>", "sub": <node>}}` | `<w>:<frag>` | explicit miniscript wrapper(s) (`v`,`s`,`a`,…) on a child |

### Named wallet schemes (`--scheme`, v0.51.0)

Five curated vault shapes over the same engine — no JSON authoring. Each
preset lowers your flag parameters into the canonical policy tree below and
runs the full validation gate; the result is byte-identical to authoring the
equivalent `--spec` by hand.

| Archetype | Shape | Parameters |
|---|---|---|
| `simple-timelocked-inheritance` | `or_d(pk(P), and_v(v:pkh(H), older(N)))` — owner spends anytime; heir after `N` blocks | `--key` ×1, `--recovery-key` ×1, `--older` |
| `kofn-recovery` | `or_d(multi(k,K…), and_v(v:pk(R), older(N)))` — k-of-n multisig; single recovery key after `N` blocks | `--key` ×n (≥2), `--threshold`, `--recovery-key` ×1, `--older` |
| `decaying-multisig` | `andor(multi(k1,T1…), older(N1), andor(multi(k2,T2…), older(N2), and_v(v:pk(F), after(T))))` — quorum decays through a recovery quorum to a final key | `--key` ×n (≥2), `--threshold`, `--older`, `--recovery-key` ×n (≥2), `--recovery-threshold`, `--recovery-older` (> `--older`), `--final-key` ×1, `--after` |
| `tiered-recovery` | `or_i(multi(k1,P…), and_v(v:older(N), thresh(k2, pk, s:pk…)))` — primary multisig OR a timelocked recovery threshold of distinct keys | `--key` ×n (≥2), `--threshold`, `--older`, `--recovery-key` ×n (≥2), `--recovery-threshold` |
| `hashlock-gated` | `andor(pk(A), sha256(H), and_v(v:pk(B), older(N)))` — primary key + SHA-256 preimage; recovery key after `N` blocks | `--key` ×1, `--hash`, `--recovery-key` ×1, `--older` |

Notes:

- **Key order is significant** — argv order maps into the quorum untouched.
- `tiered-recovery` used `sortedmulti` up to v0.113.1. With the same keys it
  now makes a **different wallet with different addresses**. For a wallet made
  before, keep its descriptor and its cards; `verify-bundle` still checks
  them, and `bundle` no longer makes new ones (see
  [unrestorable shapes](#unrestorable-shapes)).
- `--older` means "the timelock gating the recovery path" everywhere except
  `decaying-multisig`, where it is the **tier-1** timelock (the table above
  is the disambiguator).
- A parameter that does not belong to the chosen archetype, a missing
  required parameter, too few keys, an `--older` or `--recovery-older`
  outside `1..=65535`, or `--recovery-older` ≤ `--older` is refused with a
  `param`-kind diagnostic naming the flag (exit 2). The two timelock flags
  take blocks only: a value BIP-68 would read as 512-second units
  (`0x400001..=0x40FFFF`) is refused with that reading spelled out; author a
  time-based lock with `--spec`. Everything else — k > n, duplicate keys, bad
  hex, an `xprv` — flows to the SAME validation gate as `--spec` and is
  refused there; in preset
  mode those node-addressed diagnostics also name the responsible flag
  (`(from --key)` in the human output, `flag` in `--json`).
- A deliberately unusual variant (inverted decay ordering, same-key
  degradation, …) is out of preset scope — author it as a `--spec` tree, or
  take the raw `--descriptor` door on `export-wallet` / `bundle`.

```sh
# 2-of-3 multisig, single recovery key after ~1 year — no JSON authoring:
mnemonic build-descriptor --scheme kofn-recovery \
  --key "[11111111/48h/0h/0h/2h]xpubA…" --key "[22222222/48h/0h/0h/2h]xpubB…" \
  --key "[33333333/48h/0h/0h/2h]xpubC…" --threshold 2 \
  --recovery-key "[44444444/48h/0h/0h/2h]xpubD…" --older 52560 \
  --format descriptor

# Review the generated tree first, then build from it:
mnemonic build-descriptor --scheme kofn-recovery … --emit-spec > policy.json
mnemonic build-descriptor --spec policy.json --format descriptor
```

### Flags

| Flag | Purpose |
|---|---|
| `--spec <SPEC>` | the JSON node-tree spec — a file path, or `-` for stdin. If omitted, stdin is read when it is not a TTY |
| `--network <NETWORK>` | `mainnet` (default) / `testnet` / `signet` / `regtest`. Target network: every key's version and origin coin type is checked against it (a contradiction is refused, exit 8), and the human-view first receive address is shown for it |
| `--format <FORMAT>` | emit a single bare artifact instead of the rich human view: `descriptor` = the concrete `wsh(M)#checksum`; `bip388` = the BIP-388 wallet-policy JSON. Omit `--format` for the human view (descriptor + first receive address + cost table). Overridden by `--json` |
| `--json` | emit a structured JSON envelope `{descriptor, bip388, cost, diagnostics}` for the GUI (the `cost` field is the embedded `compare-cost --json` object; `bip388` is `null` when BIP-388 cannot express the policy, e.g. an allowed `repeated-keys` policy). On a gate failure: `{diagnostics: [{node_path, kind, message}]}` with exit 2. In preset mode each diagnostic may additionally carry `flag` — the CLI flag it traces back to (absent when no single flag is responsible, e.g. a duplicate key across two branches) |
| `--spec-schema` | dump the versioned node-tree grammar JSON (the schema the GUI + presets consume) and exit; ignores all other inputs. Since v0.51.0 it also carries an `archetypes` section: per-preset parameter field-specs (`flag`, `kind`, `required`, `repeatable`, `min`), generated from the registry |
| `--scheme <SCHEME>` | build from a named wallet scheme instead of a `--spec` node-tree (conflicts with `--spec`): `decaying-multisig`, `hashlock-gated`, `kofn-recovery`, `simple-timelocked-inheritance`, `tiered-recovery`. Parameters via the flags below; the lowered tree flows through the SAME validation gate. Before 2026-11-26 this flag was `--archetype`; that spelling is still accepted as a hidden alias |
| `--key <KEY>` | primary-path cosigner key (`[fp/path]xpub…`); repeat per cosigner. **Argv order is preserved into the quorum** (even `sortedmulti`'s descriptor string keeps authored order; sorting is script-time) |
| `--threshold <THRESHOLD>` | primary quorum k |
| `--recovery-key <RECOVERY_KEY>` | recovery-path cosigner key; repeat per cosigner (argv order preserved) |
| `--recovery-threshold <RECOVERY_THRESHOLD>` | recovery quorum k |
| `--final-key <FINAL_KEY>` | last-resort key (`decaying-multisig` tier 3) |
| `--older <OLDER>` | relative timelock in blocks, `1..=65535`, gating the recovery path. In a `decaying-multisig` the first quorum waits too: it can spend a coin only this many blocks after the coin came in. From `--after` on, the final key alone can spend every coin at once, without waiting |
| `--recovery-older <RECOVERY_OLDER>` | `decaying-multisig` tier-2 relative timelock in blocks, `1..=65535`; must be **greater than** `--older` (tiers must unlock progressively later) |
| `--after <AFTER>` | `decaying-multisig` tier-3 absolute locktime (block height, or unix time past the BIP-65 threshold). It is the moment the lock opens, not a number of blocks to wait. One that is already past by this computer's clock is refused (exit 2): the tier would be open at once. For a height the clock gives a lower bound, so a height some weeks behind the chain's tip can still pass: look the current height up |
| `--hash <HASH>` | SHA-256 digest (64 hex chars) for `hashlock-gated`: the hash of a secret of exactly 32 bytes (`ms hashlock` makes one) |
| `--emit-spec` | print the lowered + gate-validated node-tree spec JSON instead of building — review it, edit it, feed it back via `--spec`. Conflicts with `--format` / `--json`; `--network` is accepted and checked against the keys. The gate still runs: an invalid preset emits diagnostics, never a spec |
| `--allow <ALLOW>` | reviewed opt-out of ONE funds-safety sanity rule per occurrence (repeatable): `malleable`, `mixed-timelock`, `repeated-keys`, `resource-limit`, `sigless-branch`. Never silent — see "Reviewed sanity opt-out" below |
| `--no-auto-repair` | (global) no-op for this subcommand (there is no card decode to repair); accepted for global-flag uniformity |
| `--allow-coin-type-mismatch` | go on when an origin path's coin type (`0h` or `1h`) disagrees with its key or the network: the output is for the run's network, every path is kept as written, and a warning (`warning: network mismatch (coin type) accepted with --allow-coin-type-mismatch: ...`) is printed each time. Without it the run is refused (exit 8). It never passes a key, address or file of the other network |
| `--help` | print help |

### The validation gate

Emit is gated, in order; the first failure short-circuits to a
**node-addressed** diagnostic (`node_path` = a path like
`root.or_d[1].and_v[0]`) and exit 2:

1. **schema field-validate** — `1 ≤ k ≤ n`; hashlock hex length/validity;
   `older` must be a valid BIP-68 relative timelock — only the low 16 bits
   carry the value and bit 22 (`0x400000`) selects 512-second units, so the
   accepted domain is `1..=65535` (blocks) or `0x400000|(1..=65535)` (512-second
   units); any other bit set (incl. the bit-31 disable flag) or a zero 16-bit
   value is rejected, because consensus would silently mask it to a weakened or
   no-op timelock. `after` `1 ≤ N ≤ 0x7fffffff`. `sortedmulti` only alone at the
   root (BIP-383); inside another node use `multi`. **watch-only screen** (an `xprv`
   / extended-private key is refused here, never echoed).
2. **type-check** — the rendered `wsh(M)` must parse (a missing `v:`
   wrapper → a `type_error` diagnostic at the offending subtree).
3. **`sanity_check`** — the BIP-built-in funds-footgun rules:
   `sigless_branch` (an anyone-can-spend path), `malleable`,
   `resource_limit`, `repeated_keys` (one xpub written with two different
   origins counts as one key), and `mixed_timelock` (an unspendable
   mixed height/time path — the "wrong timelock loses money" guard). Each
   is localized to the offending subtree.
4. **build-time complexity cap** — refuse a tree whose
   `2^(keys+hashes) × timelock-states` (each distinct key and each
   distinct hash digest counted once) exceeds the always-previewable
   envelope (so the cost preview always renders); past the envelope, use a
   raw `--descriptor` with `compare-cost` / `export-wallet` instead.

### Reviewed sanity opt-out (`--allow`, v0.52.0)

Each `--allow <RULE>` waives exactly one step-3 sanity rule for THIS
invocation — a deliberate, reviewed act, never silent:

- Every rule that **actually fired** is named in an unmissable stderr
  warning (all output modes, `--json` included), and `--json` adds
  `"allowed_rules_fired": ["repeated_keys", …]` to the success envelope.
- An allowance that was requested but **did not fire** gets a
  `note: … did not fire` nudge (drop the stale flag).
- A refusal for an allowable rule names the exact token:
  `…; rerun with --allow mixed-timelock after review`.
- Allowing one rule never waives another: the gate refuses on the next
  failing rule.
- **The cost preview is unavailable on a sanity-overridden descriptor**
  (its taproot comparison would re-run the waived rules): the human view
  prints `cost preview unavailable for a sanity-overridden descriptor`,
  and `--json` emits `"cost": null`.
- `--emit-spec` records NO allowance in the spec document — replaying an
  emitted spec without `--allow` correctly refuses. The banner still
  prints on the emitting run.
- An allowed `repeated-keys` policy has no BIP-388 form (BIP-388 requires
  pairwise distinct `keys_info` keys): `--format bip388` refuses it (exit 2)
  with `error: --format bip388 cannot express a wallet that uses one public
  key more than once (keys_info @<i> and @<j>: <xpub>): a BIP-388 wallet
  policy requires pairwise distinct keys; use --format descriptor for this
  wallet`, and `--json` emits `"bip388": null`. `--format descriptor` and the
  human view are unchanged.
- miniscript's 6th opt-out, `raw_pkh`, is not exposed — it is
  unreachable from this builder's node grammar.

Example — the same-key "degrading threshold" the presets deliberately
refuse (`RepeatedPubkeys`), built anyway after review:

```sh
mnemonic build-descriptor --spec degrading.json --allow repeated-keys --format descriptor
# stderr: WARNING: sanity rules OVERRIDDEN by --allow and FIRED: repeated-keys. …
```

### Worked example

A 2-of-3 multisig that degrades to a single recovery key after ~1 year
(`52560` blocks):

```sh
cat > policy.json <<'JSON'
{
  "schema_version": 1, "wrapper": "wsh",
  "root": { "or_d": [
    { "multi": { "k": 2, "keys": [
      "[11111111/48h/0h/0h/2h]xpubA…", "[22222222/48h/0h/0h/2h]xpubB…",
      "[33333333/48h/0h/0h/2h]xpubC…" ] } },
    { "and_v": [
      { "wrap": { "w": "v", "sub": { "pk": "[44444444/48h/0h/0h/2h]xpubD…" } } },
      { "older": 52560 } ] }
  ] }
}
JSON
mnemonic build-descriptor --spec policy.json --format descriptor
# → wsh(or_d(multi(2,…/<0;1>/*,…),and_v(v:pk(…),older(52560))))#<checksum>
```

The emitted descriptor round-trips: `export-wallet --descriptor <D> --format
bip388` reproduces `build-descriptor --format bip388`.

### Exit codes

| Condition | Exit |
|---|---|
| success | `0` |
| spec parse error (bad JSON, unknown field, unsupported `schema_version`) | `2` |
| spec file or stdin cannot be read, or stdout cannot be written | `32` |
| no spec named and stdin is a terminal | `64` |
| validation-gate failure (field / type / sanity / over-envelope / secret-key) | `2` |
| network mismatch: a source of one network contradicts the run's network or another source (SPEC_network_rule); nothing was written | `8` |

## `mnemonic gen-man` (v0.73.0) {#mnemonic-gen-man}

Emit roff man pages for the whole `mnemonic` CLI tree into a directory. The
pages are generated directly from the compiled clap `Command` tree
(`clap_mangen`), so they are **binary-faithful by construction** — the man page
cannot drift from the binary's actual flag surface, and there is no
hand-authored man content to maintain.

One page is written per (nested) subcommand, named hyphen-joined parent→child:
`mnemonic.1` (root), `mnemonic-bundle.1`, `mnemonic-seed-xor-split.1`,
`mnemonic-xpub-search-path-of-xpub.1`, and so on. `scripts/install.sh` invokes
this after installing the binary to drop the pages into the user manpath (no sudo, no
system files); see the install chapter.

### Synopsis

```sh
mnemonic gen-man --out <DIR>
```

### Flags

| Flag | Meaning |
|---|---|
| `--out <DIR>` (required) | Directory to write the `*.1` man pages into. Created if absent (`mkdir -p` semantics). |
| `--help` | Print help and exit. |

### Worked example

```sh
mnemonic gen-man --out ~/.local/share/man/man1
# → writes mnemonic.1 + one page per subcommand into that directory
man mnemonic            # if man does not find it: man -M ~/.local/share/man mnemonic
```

### Notes

- The global `--no-auto-repair` flag **does** render in every generated page's
  `OPTIONS` section (clap_mangen surfaces the root command's global args on each
  page); it is also discoverable via `mnemonic --help`.
- The output carries **no** `*-help*.1` pages (the generator uses the bare
  `generate_to` call with no pre-`build()`).

### Exit codes

| Condition | Exit |
|---|---|
| success | `0` |
| output-dir create / write I/O error | `32` |

---

## `mnemonic word-card` (v0.74.0) {#mnemonic-word-card}

Re-encode a **public** `mk1` xpub card or `md1` descriptor card as an engravable
BIP-39 **Word Card** — a list of BIP-39 words that carries the same payload as
the source `m*1` card, but rendered in the wordlist alphabet for hand-stamping
onto a steel plate. The encoding layers progressive Reed–Solomon error-correction
(`--parity-words` / `--parity-pct`), a non-linear integrity tag
(`--integrity-bits`) that catches an RS miscorrection, and an optional
cross-plate **RAID** layer (`--raid`) so a lost plate in an `mk1` xpub array can
be reconstructed from the survivors. `--decode` (and `--decode-plate` for a RAID
array) recovers the original `m*1` / xpub / descriptor.

The source `mk1` / `md1` cards are **PUBLIC, watch-only** material (an xpub or a
descriptor) — **not** spending secrets. So `--from` is not secret-classified, and
the secret `ms1` entropy card is intentionally **not** word-card-able. The value
engine lives in the in-workspace `wc-codec` crate; the toolkit bridges the
sibling codecs to it via a canonical-payload adapter.

### Synopsis

```sh
# encode (default): one solo Word Card per --from card
mnemonic word-card --from <MK1|MD1> [--from <MK1|MD1>]... [OPTIONS]

# encode an mk1 xpub array with RAID recovery plates
mnemonic word-card --from <MK1> --from <MK1> [--from <MK1>]... --raid <1|2> [OPTIONS]

# decode a single solo Word Card
mnemonic word-card --decode <WORD>... [OPTIONS]

# decode (RAID-reconstruct) an array from its surviving plates
mnemonic word-card --decode --decode-plate "<WORDS>" --decode-plate "<WORDS>"... [OPTIONS]
```

### Flags

| Flag | Purpose |
|---|---|
| `--from <MK1\|MD1>` | source `m*1` card to encode: an `mk1` xpub card or an `md1` descriptor card. Repeating flag (one per `mk1`/`md1`; multi-chunk cards may be passed joined or repeated — chunks auto-group by HRP). `-` reads one card per line from stdin. With `--raid 1\|2`, supply the `n` `mk1` data cards via repeated `--from`. PUBLIC material — not a secret |
| `--decode` | decode mode: recover the payload from an engraved Word Card. Words come from the positional `<WORD>...` list or a lone `-` (stdin, whitespace-separated; `-` with any other `<WORD>` is refused, exit 64). For a RAID array, repeat `--decode-plate` once per surviving plate |
| `--decode-plate <WORDS>` | one RAID plate's whitespace-separated word list for `--decode` reconstruction (repeating flag). Supply the surviving `≥ n` plates of an `n + r` array to reconstruct a lost data plate. Mutually exclusive with the positional `<WORD>...` single-card form |
| `--parity-words <N>` | Reed–Solomon parity words `m` to append (the repair budget). Default `0` (detection only). Repair works on whole checkpoint blocks of about √K data words (all `K` when `K < 16`): a mis-stamped data word erases its whole block; a mis-stamped checkpoint word costs its block plus one, or plus two when only its CRC field changed; a mis-stamped parity word costs 2. The card repairs while the total stays within `m`. The header words cannot be repaired. To survive one mis-stamped word anywhere outside the header, `m` must be at least the block size plus 2 (see *Repair budget* below). Mutually exclusive with `--parity-pct` |
| `--parity-pct <PCT>` | Reed–Solomon parity as a PERCENTAGE of the data-symbol count `K` (`m = ceil(K * pct / 100)`), an alternative to `--parity-words`. E.g. `--parity-pct 25` ≈ a 25% redundancy budget. Mutually exclusive with `--parity-words` |
| `--raid <0\|1\|2>` | RAID recovery tier: `0` = no RAID (a single solo card; default), `1` = one XOR recovery plate (RAID-5, survives any 1 lost plate), `2` = two recovery plates (RAID-6, survives any 2). RAID requires `≥ 2` `mk1` data cards via repeated `--from`. Default `0` |
| `--integrity-bits <BITS>` | integrity-tag bit width `t` (the non-linear SHA-256 truncation that catches an RS miscorrection at `≤ 2⁻ᵗ`). Default `44` (4 words); minimum `33` |
| `--json` | emit a single JSON envelope on stdout instead of the text-form report (`schema_version: "3"`) |
| `--no-auto-repair` | global flag; skip auto-fire repair on decode failures (see [`verify-bundle` auto-fire](#mnemonic-verify-bundle)) |
| `--help` | print help and exit |

### Worked example

Encode a 2-chunk `mk1` xpub card as a solo Word Card (detection-only, no parity):

```sh
mnemonic word-card --from "mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn"
# →
# # solo plate [0] (mk1, 88 words)
# abandon actor airport gas forest thing license abandon abandon abandon … logic
```

Add an 8-word Reed–Solomon repair budget (this card's checkpoint blocks hold 8
data words, so it repairs one mis-stamped data word, or up to 4 mis-stamped
parity words, but not a mis-stamped checkpoint or header word; `--parity-words
10` would survive any one non-header word; see *Repair budget* below), then
decode it back to the original xpub:

```sh
WORDS=$(mnemonic word-card --from "$MK1" --parity-words 8 | sed -n '2p')
echo "$WORDS" | mnemonic word-card --decode -
# →
# source_kind: mk1
# truncated: false
# erasures_filled: 0
# wrong_words: 0
# xpub: xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V
# wallet_tie_count: 1
# wallet_ties: 24ce9718
# mk1: mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l
# mk1: …
```

Encode a 3-cosigner `mk1` xpub array with one XOR recovery plate (RAID-5), so any
single lost plate can be reconstructed from the other three:

```sh
mnemonic word-card --from "$MK1_A" --from "$MK1_B" --from "$MK1_C" --raid 1
# → 3 data plates + 1 recovery plate (each a labeled `# … plate [i]` header + word list)
```

Later, reconstruct a lost data plate from any three surviving plates:

```sh
mnemonic word-card --decode \
  --decode-plate "$PLATE0_WORDS" \
  --decode-plate "$PLATE2_WORDS" \
  --decode-plate "$RECOVERY_WORDS"
# → raid-reconstruct: n=3, reconstructed=[1]
#     [0] xpub: …
#     [1 *recovered] xpub: …
#       ! verify: reconstructed from RAID parity — independently verify this xpub against your other records before trusting it (it carries no integrity tag of its own)
#     [2] xpub: …
# (stderr) word-card: WARNING — plate(s) [1] were reconstructed from RAID parity; independently verify each *recovered xpub against your other records before trusting it.
```

A `*recovered` plate is one whose value came from the RAID parity solve, not its
own engraving — so it carries no per-plate integrity tag of its own. The always-on
`! verify:` advisory (text + `stderr`, and a `verify_advisory` field on the plate
in `--json`) fires ONLY for such MDS-solved plates; an all-present decode carries
no advisory. **When decoding a card SET, include a parity plate** — a mixed-vintage
chimera of plates from two different wallets that share a cosigner set is then
turned into a loud `RaidArrayMismatch` refusal by the spare-parity consistency
check, instead of silently returning a wrong xpub (constellation-eval F2).

### Notes

- **Public-only.** Only `mk1` (xpub) and `md1` (descriptor) cards can be
  word-carded; the secret `ms1` entropy card is refused by construction (it
  carries spending material). `--from` is intentionally absent from the
  argv-secret taxonomy.
- **`--parity-words` vs `--parity-pct`.** The two are mutually exclusive.
  `--parity-words N` is an absolute symbol budget; `--parity-pct P` scales the
  budget to the card size (`ceil(K · P / 100)`). With neither, the card is
  detection-only (`0` parity): one wrong word in the header or the payload, and
  `--decode` refuses the card.
- **Wrong words are named.** After a decode the whole card is built again from
  what was recovered, and every word given is compared with it: payload, parity,
  ledger and stop words. `wrong_words: 0` means that each word is right. Otherwise
  a line for each says its place, the word given and the right one
  (``word 91: `zoo` should be `cat` ``), or that a word is missing or one too
  many; stderr says to stamp the card again, and the exit code is `16`. The
  payload is right all the same. Places count from 1 in the words given; for a
  missing word, in the whole card. In `--json` the list is `wrong_words`, with
  `position`, `given` and `correct` (`null` for a missing or a surplus word) and,
  for a RAID decode, `plate_given`, counted from 1 in the order of
  `--decode-plate`.
- **Repair budget.** The `m` parity words are spent per damaged *block*, not
  per damaged word. The data words are laid out in blocks of about √K words
  (`K` = data words; one block of all `K` when `K < 16`), each followed by a
  checkpoint word carrying a 5-bit CRC of the block. The CRC says a block is
  wrong but not which word, so the decoder erases the whole block: one
  mis-stamped data word costs the block size, and a mis-stamped parity word
  costs 2. A mis-stamped checkpoint word costs the block size plus one; but if
  the slip changes only its 5-bit CRC field (the word still reads as the same
  block's checkpoint), it costs the block size plus two, since the block is
  erased and the word itself is an RS error. Repair succeeds while the total is
  at most `m`. The first 5 words (the header; 9 on a RAID plate) are
  CRC-checked and cannot be repaired; the ledger and stop words after them do
  not use the budget. So `m` = block size + 2 survives one mis-stamped word
  anywhere outside the header, and each further damaged block needs another
  block size + 2. A 2-chunk `mk1` card has blocks of 8 words:
  `--parity-words 10` survives any one mis-stamped non-header word,
  `--parity-words 20` any two in different blocks. A decode beyond the budget
  refuses; it does not return a wrong payload.
- **Integrity tag.** `--integrity-bits` sizes the non-linear SHA-256 truncation
  appended to the payload; it bounds the probability that an RS *miscorrection*
  (a confident-but-wrong repair) is silently accepted to `≤ 2⁻ᵗ`. The default
  `44` is 4 words; the floor is `33`.
- **RAID** (`--raid 1|2`) applies only to an array of `mk1` xpub cards (an
  `md1` is a single descriptor — use `--raid 0`). `--raid 1` is a single XOR
  parity plate (RAID-5); `--raid 2` adds an MDS recovery plate (RAID-6). Decode a
  RAID array with one `--decode-plate` per surviving plate. **Include a parity
  plate when decoding a card set** so the spare-parity consistency check can turn
  a mixed-vintage chimera (plates from two different wallets that share a cosigner
  set) into a loud `RaidArrayMismatch` refusal (constellation-eval F2).
- **Reserved bits.** A word card with a reserved bit that is not 0 is
  refused with `error: word card: reserved bits are not 0` (exit `2`), and
  nothing of its content is printed. The 6 bits beside the length of a RAID
  plate's content are reserved too; they are read once the plates are joined.
- **Verify a `*recovered` xpub.** A plate reconstructed from RAID parity carries
  no integrity tag of its own, so decode emits an always-on `! verify:` advisory
  (text + `stderr`; a `verify_advisory` field in `--json`) for every MDS-solved
  plate. Independently confirm the reconstructed xpub against your other records
  before trusting it. The advisory never fires on an all-present decode.
- **A card that breaks a key rule is refused**, when words are made from it and
  when words are read back: a depth-0 key with a nonzero parent fingerprint; an
  origin fingerprint that is not the depth-0 key's own; one that is not the
  depth-1 key's parent. The exit code is `2` and nothing is printed. `bundle`
  makes no such card.
- The Word Card is a re-rendering of **public** card material; it does not change
  the underlying xpub / descriptor identity. A Word Card holds the content of
  the key card, the wallets that it names included. The `mk1` strings that
  decode prints differ from the input strings only when those were made with
  another set id (`mk encode --chunk-set-id`).
- The `--json` wire-shape (`schema_version: "3"`) is **not** covered by the GUI
  `schema_mirror` gate (which enforces clap flag-name parity only); GUI consumers
  self-update via the paired-PR rule.

### Exit codes

| Condition | Exit |
|---|---|
| success (encode, or decode of a card whose words are all right) | `0` |
| decoded, but the card has wrong, missing or surplus words (`wrong_words`): stamp it again | `16` |
| bad command line (no `--from`, no words to decode, `--raid` other than 0/1/2 or with too few cards, `--integrity-bits` below floor, `-` mixed with other `<WORD>` values) | `64` |
| a non-`mk1` card under `--raid` | `2` |
| a file, stdin or stdout failed | `32` |
| an `mk1` card (a `--from` source, or one recovered by `--decode` / `--decode-plate`) that breaks a key rule: `error: mk1 invalid card: <reason>` on stderr, nothing printed | `2` |
| decode / reconstruct refusal (parse failure beyond the repair budget, integrity-tag or header-CRC mismatch, a reserved bit that is not 0, unknown BIP-39 word, `ms1` / unknown HRP, RAID array-id or parity mismatch, RAID underdetermined — more than `r` plates missing) | `2` |

---

## Input that is not UTF-8 text

Every place `mnemonic` reads text (stdin under `-`, `--descriptor-file`,
`--import-json`, `--from-import-json`, `--bundle-json`, `--spec`,
`--passphrase-candidates-file`, password and token files) treats bytes
that are not UTF-8 as an invalid input: exit `2`, with `<source>: the
input is not UTF-8 text` on stderr (`repair --in` and `--secret-file` say `the --in file is not UTF-8 text` and `the --secret-file file is not UTF-8 text`). Any other read failure (a missing
or unreadable file) is `32`.

## Settings are judged before input is read

A setting (a count, a range, a length, an index, share K and N, a
group, an output form) is checked from the command line before any
input is read, so a bad one is `64` whatever the input is, even input
that would itself be refused. This covers `ms-shares split
--threshold`/`--shares` (for example `--threshold 1 --shares 3` and
`--threshold 3 --shares 2`), `derive-child --length`, `--index`, the
application and `--dice-sides`, `slip39 split --group`,
`--group-threshold` and `--iteration-exponent`, `addresses --range`,
and `addresses --from xpub=` with `--account` or `--passphrase`.

## When stdout fails

A reader that closes the pipe early (`mnemonic addresses … | head -3`) only stops the output: the exit code is the verb's own. Any other write error on stdout (a full disk, `> /dev/full`), from a verb or `--help`, prints `mnemonic: cannot write the output: <error>` on stderr and adds 32 to the exit code: a clean run exits 32, and a `repair` that would have exited 20 exits 52. Exit 64 and 101 are kept as they are. See [Appendix J](#appendix-j-exit-codes).
