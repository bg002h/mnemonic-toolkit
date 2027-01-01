# `mk` (mk-cli) reference

<!-- cspell:ignore mkfifo -->

The standalone CLI for the mk1 format (mnemonic-key / mk-codec).
Ten subcommands. Most users will use `mnemonic bundle` and
`mnemonic verify-bundle` instead; `mk` is for direct key-card
inspection, mk1-plate recovery from an air-gapped machine without
shipping the secret-material code paths of the toolkit, or when
integrating mk1 into a non-toolkit pipeline.

`mk-cli` ships in the `bg002h/mnemonic-key` repo as a separate
binary alongside the `mk-codec` library; install with
`cargo install --locked --git https://github.com/bg002h/mnemonic-key --tag mk-cli-v0.26.0 mk-cli`.

Every subcommand below accepts `--help` (`-h`) for inline help.

## A secret on the command line {#mk-argv-secret}

`mk` takes no `ms1` card and no phrase. When an argument holds an `ms1` string or a BIP-39 phrase (twelve
or more words of one wordlist), or such a secret is typed unquoted over several
arguments, `mk` warns on stderr before anything else. An `ms1` string with up to
four wrong characters is warned about too. The warning names the
position, never the text. The exit code and stdout are unchanged. It then says:

```text
  While a command runs, every user of this machine can read its arguments (`ps`, /proc/$PID/cmdline), and `mk` cannot prevent that. Your shell has ALREADY written the line to its history. If other people have accounts here, treat the secret as seen.
```

and prints what to do about the copy in your shell's history: the safe way for a
secret that guards real money is a new one, since copies can stay behind that
nobody finds. It gives one line for bash and zsh and one for fish to take the
command out (in fish, answer with the number of the command typed twice with two
dots, as in `1..1`), on macOS four more lines that open the main history
file by name and delete the copies that Terminal keeps, and says that this
does not prove that the secret is gone.
Look for the command, never for the secret.

---

## `mk encode`

Encode an xpub plus origin metadata (master fingerprint + derivation
path) and the wallets that the card names, or none, into one or more mk1
backup strings.

### Synopsis

```sh
mk encode --xpub <XPUB> --origin-path <PATH> (--origin-fingerprint <HEX> | --privacy-preserving) [OPTIONS]
```

### Flags

| Flag | Purpose |
|---|---|
| `--xpub <XPUB>` | BIP-32 extended public key (xpub-prefixed string) |
| `--origin-fingerprint <HEX>` | 8-hex-char master fingerprint (`0x` prefix optional, as for `--tie`); mutually exclusive with `--privacy-preserving`; a single-card encode needs one of the two (exit 64 otherwise); refused with `--keys`/`--in`, whose records carry their own |
| `--origin-path <PATH>` | derivation path (e.g., `m/84'/0'/0'`) |
| `--tie <TIE>` | a wallet that the card names, by its [tie](#wallet-tie-glossary): 8 hex characters, as `md inspect` and `mr create` print it; repeatable. It is not checked against the key |
| `--untied` | make a shorter card that names no wallet; not together with `--tie`, `--from-md1` or `--from-md1-set` |
| `--from-md1 <MD1-STRING>` | an md1 string of a policy card that holds every key; the card names its wallet. Repeatable. A policy card without keys is refused (exit 2): its wallet has no name yet |
| `--from-md1-set <FILE>` | repeatable; read md1 strings from FILE (what `md encode --out` writes) and name their wallets exactly as repeated `--from-md1` does; lines that are not md1 strings (the `chunk-set-id:` header, blanks, `#` comments) are skipped; a leading byte-order mark is removed and CRLF line ends are read as LF; any other carriage return or line-break character, or a byte-order mark after the first character, is refused (exit 2) naming the line. `-` reads stdin; a file named `-` is `./-`. |
| `--keys <FILE>` | mint ONE card per key record in FILE (`-` for stdin) instead of the single card described by `--xpub`/`--origin-path`; each record is BIP-380 origin notation `[fingerprint/path]xpub` on its own line; blanks and `#` comments ignored; a leading byte-order mark is removed and CRLF line ends are read as LF; a CR-only file, any other carriage return or line-break character, or a byte-order mark after the first character, is refused (exit 2) naming the line |
| `--in <FILE>` | read the key records from FILE (`-` for stdin) — the same reader `--keys` uses; the two are mutually exclusive |
| `--out <FILE>` | write the mk1 artifact to FILE, created `0600`, instead of stdout; the file holds exactly what stdout would without `--json` (grouped under `--group-size`); with `--json` the file still gets the mk1 string(s) and the JSON goes to stdout; overwrites an existing file (operator ruling 2026-08-26). The new contents go to a temporary `FILE.<pid>.<n>.tmp` beside FILE that then replaces it, so a failed write leaves an existing FILE unchanged, FILE's directory must be writable, and a run killed mid-write can leave that owner-only temporary behind. A symlink is followed and its target replaced. Replacing an existing file prints `mk: replaced <FILE>` on stderr. `--out -` is stdout (with `--json` it is refused, exit `64`); a file named `-` is `./-`. FILE may not be one of the inputs (`--in`, `--keys`, `--from-md1-set`): that is refused (exit `8`) before anything is read or written; stdin read through `-` counts only when FILE names stdin's own stream (`/dev/stdin`, `/dev/fd/0`). From mk-cli v0.20.0, a standard-stream name (`/dev/stdout`, `/dev/fd/1`, `/dev/fd/N`) is compared by the open descriptor, not by its path, so FILE naming the redirected stdout is refused (exit `8`) when that stream is the same regular file as an input; macOS reports such a name as a device, so a path comparison alone missed it. From mk-cli v0.22.0, a FIFO another user owns, a FIFO of your own that gives group or other any access (make one with `mkfifo -m 600`), and a character device that neither you nor root owns are refused (exit `32`) |
| `--privacy-preserving` | emit without master fingerprint; mutually exclusive with `--origin-fingerprint`; a single-card encode needs one of the two (exit 64 otherwise) |
| `--accept-coin-type-mismatch` | go on when an origin path's coin type (`0h` or `1h`) disagrees with its key or the network; the output is for the run's network, every path is kept as written, and a warning is printed each time (mk-cli v0.22.0; see [below](#mk-coin-type)) |
| `--path-exact` | take an origin path as it stands, also when it begins with 44, 45, 48, 49, 84, 86, 87, 352 or 270028 and the purpose, coin type, account (for 270028 the seat), (for 48) script type or (for 352) the step after the account has no hardening mark; without it such a path is refused (exit 2; see [below](#mk-path-marks)) |
| `--short-path` | write the origin path in its short form where it has one, so fewer characters to engrave: BIP 44, 48, 49, 84, 86, 87 and Refugium paths at any account number. A program that does not know the form refuses the card; read the card with each program you will use before you rely on it. Where a path has no short form, or is one byte already, the card is made as without this flag and a note says so |
| `--chunk-set-id <HEX>` | pin the 20-bit `chunk_set_id` (`0x` prefix optional) instead of deriving it from the payload. Chunked output only. A value over 20 bits is refused, not truncated. For test fixtures, not for a plate: `mk` warns of such a card each time it reads it. The derived default is deterministic, so re-encoding a card, with --short-path if the card has its path in the short form, reproduces its strings byte for byte. |
| `--group-size <N>` | group each mk1 string on stdout every N characters, for hand engraving (default `0` = unbroken). `--out` receives the same bytes; `--json` stays unbroken. Separator-stripping on intake means grouped and unbroken cards both re-ingest on `decode`/`verify`/etc. |
| `--separator <space>` | the separator for `--group-size`: `space` (keyword, the default) or the literal `" "`. Whitespace only: `hyphen` and `comma` (and the literals `-` and `,`) are refused (exit 64); a card already grouped with them still decodes |
| `--json` | emit a single JSON object on stdout |

One of `--tie`, `--from-md1`, `--from-md1-set` or `--untied` is required
(exit 64 without). stderr says which wallet the card names, for example
`note: the card names wallet 24ce9718`.

Without a policy card `mk` cannot tell whether the path and the fingerprint
belong to the key, so it says that it took them as given:

```text
note: mk cannot tell whether the path m/84h/0h/0h and the fingerprint 73c5da0a belong to this key, and took them as given. Compare both with what the wallet shows.
```

With a wrong path or fingerprint a signer may not find its key, and `mk address`
may give addresses that the wallet does not watch. An address that agrees does
not prove them. With a policy card `mk` compares the path, and the fingerprint
if the policy card holds one for the key; if it holds none, `mk` says that it
took the fingerprint as given. A policy card helps only as far as its own path is
right: `md encode` writes the standard path when none is given, and says so. A
key at depth 0 or 1 proves its own origin, and nothing is said.

### Tie at least one key card of each wallet {#mk-tie-one-card}

A key card can name its wallet by a tie, or name none (`--untied`). Tie at
least one key card of every wallet: `md address` and `md descriptor` then
refuse a set in which a card of another wallet took the place of the right
one, unless you tell them to go on.

Untied cards of two wallets of the same kind can be mixed up without a sign:
they make a wallet that looks right and may be wrong. Only an address that
you know shows it.

If you have more untied cards than the wallet has places, and do not know
which belong together:

- With a seed of the wallet and one of its addresses, `mnemonic restore`
  searches: give it the seed with `--from`, each other key card once with
  `--cosigner`, and `--search-cosigner-subset` and `--search-address`.
- With key cards alone, try the sets by hand. Give `md address` the policy
  card and as many key cards as there are places, and compare the first
  address with one you know. Go on until they are equal.

`--force-chunked` and `--force-long-code` are refused (exit 64) and no longer
listed in `mk encode --help`: mk always picks single-string or chunked output,
and the regular or long BCH code, from the card's size, so neither flag ever
changed a card. `--policy-id-stub`, the flag of releases before 0.24.0, is
refused the same way (`mk verify` too), and the refusal says what took its
place. Its value is not a tie.

A depth-0 xpub (`--origin-path m`, or a key record with no path) must be a valid BIP 32 master: its parent
fingerprint must be `00000000`, and a declared origin fingerprint must be the key's own. At depth 1 a declared
origin fingerprint must be the xpub's parent fingerprint. `mk encode` refuses any of these with exit 2 and mints
nothing, and every verb that reads a card refuses such a card (exit 2) and prints nothing of it.

The origin fingerprint `00000000` means "not known". At a path of two steps or more `mk encode` makes the card and
warns, and so does every verb that reads one:

```text
warning: the mk1 card has the origin fingerprint 00000000, which stands for "not known". A signer finds its key by the master fingerprint and will not find this one. If the wallet shows the fingerprint, make the card with that one.
```

### Worked example

```sh
mk encode \
  --xpub xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V \
  --origin-fingerprint 73c5da0a \
  --origin-path "m/84'/0'/0'" \
  --tie 24ce9718
```

(`24ce9718` is the tie of the BIP-84 wallet of this key. `--from-md1
<MD1-STRING>` is the alternative to `--tie`: it works the tie out from the
wallet's policy card instead of taking it from you.)

### Output

Text mode prints each mk1 string once, on stdout: one per line, one per
chunk, unbroken by default and grouped under `--group-size`. stderr
carries what `mk` took as given, the note on the wallet that the card names
and the watch-only note; with `--keys` and two or more cards
it is preceded by one `card <i> of <n>: lines <a>-<b>` line per card. JSON
mode emits a `{ "schema_version", "mk1_strings", "chunk_count",
"code_variant", "origin_fingerprint", "origin_path", "wallet_ties" }` object (the
`mk1_strings` values are elided here; the chunk-set identifier is
derived from the card's content, so the same inputs print the same
strings every run):

```json
{
  "schema_version": 1,
  "mk1_strings": ["mk1...", "mk1..."],
  "chunk_count": 2,
  "code_variant": "mixed",
  "origin_fingerprint": "73c5da0a",
  "origin_path": "84'/0'/0'",
  "wallet_ties": ["24ce9718"]
}
```

`origin_fingerprint` is `null` for a `--privacy-preserving` card, and
`wallet_ties` is empty for an `--untied` one.

`code_variant` is `regular` or `long` per the BCH-code dispatch, or `mixed`
when the strings of one card do not all use one code (`mk decode` reports it
too).

### SLIP-0132 prefix acceptance (`--xpub`)

`mk encode --xpub` (and `mk verify --xpub`) accept SLIP-0132
extended-public-key prefixes in addition to the canonical `xpub`:
mainnet `ypub`/`zpub` (single-sig) and `Ypub`/`Zpub` (BIP-48
multisig), plus their testnet counterparts `upub`/`vpub` and
`Upub`/`Vpub`. The prefix is normalized to the canonical `xpub`
(mainnet) or `tpub` (testnet) before encoding — the key material is
unchanged (same chain code, public key, depth, and parent
fingerprint); only the four version bytes are rewritten. A one-line
stderr note names the original prefix, e.g.:

```text
note: the xpub was a SLIP-0132 zpub (BIP-84 P2WPKH); normalized to canonical xpub — script type is conveyed by the origin path, not the key prefix
```

In mk1 the script type is conveyed by the card's origin path
(`m/49'/…` → P2SH-P2WPKH, `m/84'/…` → P2WPKH, `m/48'/…/1'|2'` →
BIP-48 multisig), not by the key prefix. When `--origin-path` is
supplied and the prefix's implied script type contradicts it (for
example a `zpub` with an `m/49'/…` path), `mk` refuses the input with
an `InvalidInput` error (exit 2) and an actionable message naming the
expected path and the same key without its prefix. Do not fit the path
to the prefix: look the path up in the wallet's own software, and if it
is right, give the key without its prefix.

### A path without its hardening marks {#mk-path-marks}

From mk-cli v0.23.0, `mk encode` refuses (exit 2, no card is made) an origin
path that begins with 44, 45, 48, 49, 84, 86, 87, 352 or 270028 (352 and
270028 since mk-cli v0.25.0) where the purpose, coin type, account (for 270028
the seat), (for 48) script type or (for 352) the step after the account has no
hardening mark (`h` or `'`); under 45 only the purpose counts. The steps below those are not looked at. The path
may come from `--origin-path` or from a `--keys` or `--in` record. A shell takes
the `'` marks out of a path that is not in quotes, so `m/84'/0'/0'` can arrive
as `m/84/0/0`:

```text
error: the path m/84/0/0 begins with 84 without its hardening mark, so nothing was made. A shell takes a ' away when the path is not in quotes. Look up the path of this key in the wallet's own software and type it with h, which means the same as ' and needs no quotes. If the wallet shows m/84/0/0 as it stands, add --path-exact.
```

With `--path-exact` the card is made, and stderr says so:

```text
warning: --path-exact: the path m/84/0/0 begins with 84 without its hardening mark; the card is made at it as it stands.
```

The verbs that read a card (`decode`, `inspect`, `verify`, `address`,
`derive`, `repair`) say on stderr that such a path has an unusual form; their
exit codes are unchanged:

```text
note: the mk1 card's path m/84/0/0 has an unusual form: 84 at step 1 has no hardening mark. Check it against the path the wallet shows.
```

### A path of the other network {#mk-coin-type}

From mk-cli v0.22.0, `mk encode` refuses (exit 8, no card is made) an origin
path whose coin type disagrees with its key: a mainnet key (`xpub`) at a
test-network path (coin type `1h`), or a test-network key (`tpub`) at a
mainnet path (`0h`). With `--keys`, every such record is named, one
`error:` line each, as `key 2 of 3 (fingerprint 73c5da0a)`. A coin type that is
neither `0h` nor `1h` gets a warning, and the card is made. For example:

```sh
mk encode \
  --xpub xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V \
  --origin-fingerprint 73c5da0a \
  --origin-path "m/84'/1'/0'" \
  --untied
```

prints, on stderr:

```text
error: network mismatch (coin type): the path m/84h/1h/0h of the key is a test-network path (coin type 1h), but the key is a mainnet key (xpub). Nothing was written. If the key belongs to a wallet that exists, look up the path of the key with fingerprint 73c5da0a in the wallet's own software. If it shows another path, rerun with the key and the path it shows. If it shows m/84h/1h/0h and the wallet is on mainnet, change neither key nor path (another path is another wallet): add --accept-coin-type-mismatch; the output is then for mainnet and a warning is printed every time. If it shows m/84h/1h/0h and the wallet is on a test network, export the key again at m/84h/1h/0h with its signer set to a test network (a tpub), and rerun with that key and its path. For a new wallet, export the key from its signer, on mainnet at a path with coin type 0h or on a test network at one with coin type 1h, and rerun with that key and its path.
```

With `--accept-coin-type-mismatch` the same command makes the card, keeps the
path as written, and prints one warning for each such key:

```text
warning: network mismatch (coin type) accepted with --accept-coin-type-mismatch: the path m/84h/1h/0h of the key is a test-network path; the output is for mainnet. A signer or recovery tool that looks only at mainnet paths will not find coins sent here.
```

---

## `mk decode`

Reassemble + decode one or more mk1 strings into the underlying
xpub + origin + the wallets that the card names (`wallet_ties`).

### Synopsis

```sh
mk decode [OPTIONS] <MK1-STRING>...
```

Use `-` as a positional argument to read one mk1 string per line
from stdin. In `--in` or stdin input, the verbs that read a card skip a line
whose first non-blank character is `#`, so the text output of `mk repair` can
be read back.

### Flags

| Flag | Purpose |
|---|---|
| `--in <FILE>` | read mk1 strings from FILE, one per line, instead of (or as well as) the positional arguments. Display separators are stripped, so a card typed back from its grouped engraving form re-ingests. `-` reads stdin; a file named `-` is `./-`. |
| `--json` | emit JSON output |

### Worked example

```sh
mk decode \
  mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l \
  mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn
```

### Output

Text mode:

```{.text include="44-mk-decode-text.out"}
```

`origin_fingerprint` reads `(omitted, privacy-preserving mode)` for
cards encoded under `--privacy-preserving`.

JSON mode:

```{.json include="44-mk-decode-json.out"}
```

`origin_fingerprint` is `null` for privacy-preserving cards.

`corrected` says whether wrong characters were put right, and `corrections`
lists them: `[{"string": 1, "characters": 2}]` is two characters in string 1
of the card. `mk inspect`, `mk verify`, `mk address` and `mk derive` have both
fields too.

`short_path` is `true` when the card has its path in the short form, and
`false` when it has not. The text form then has one more line,
`path_form:           short`, before `wallet_ties:`; for any other card it has
no such line.

### What an error names

An error in one string names it, `string 2 of 3, in the order given`, and
counts the position of a character from 1 after `mk1`, without the blanks. A
missing string is called missing (`this card has 3 strings, and string 2 was
not given`). Strings of several cards, such as the file that `mk encode --keys
FILE --out OUT` writes, are refused with the numbers of the strings of each
card: give the strings of one card.

### Wrong characters {#mk-wrong-characters}

The verbs that read a card put right up to 4 wrong characters in each string,
say so on stderr, and add 16 to the exit code. With 5 or more, a string can
rarely be read as another valid one. In a measurement with 60000 random strings
each, 12 strings of 93 characters with 5 wrong ones were read as another valid
string, and none of 108 characters. A hash over the whole card stands behind
that, so a card with such a string is refused. Compare what `mk` reads with the
wallet all the same.

### An older plate {#mk-version-0}

A plate made by an `mk` before 0.24.0 has version 0; its strings begin `mk1q`.
That is no fault: `mk` 0.23.0 reads it and says
whether the card is whole. Newer releases refuse it (exit 2):

```text
error: mk1 version 0 is not one this release reads (it reads 1)
note: cards made before mk 0.24.0 have version 0. That is no fault: mk 0.23.0 reads them, and says whether this card is whole. Download it from https://github.com/bg002h/mnemonic-key/releases/tag/mk-cli-v0.23.0
```

To have a card of version 1, read the old one with `mk` 0.23.0 and make a new
one with `mk encode` from its key, path and fingerprint.

---

## `mk inspect`

Decode + structural commentary: the xpub-derived fingerprint, each
derivation-path component spelled out (hardened vs. normal), per-chunk
BCH-code variant.

### Synopsis

```sh
mk inspect [OPTIONS] <MK1-STRING>...
```

### Flags

| Flag | Purpose |
|---|---|
| `--in <FILE>` | read mk1 strings from FILE, one per line, instead of (or as well as) the positional arguments. Display separators are stripped, so a card typed back from its grouped engraving form re-ingests. `-` reads stdin; a file named `-` is `./-`. |
| `--json` | emit JSON output |

### Output

Text mode emits the full decode fields plus the structural commentary
(`xpub_fingerprint` — the fingerprint *of the card's xpub*, distinct
from the master `origin_fingerprint`; the spelled-out path components;
the per-chunk BCH variant; and, for a chunked card, a last
`chunk_set_id:` line giving the id stamped in its headers):

```{.text include="44-mk-inspect-text.out"}
```

JSON mode adds `xpub_fingerprint`, `origin_path_components` (array of
strings), and `chunk_variants` (array of `"regular"|"long"`).

`short_path` is `true` when the card has its path in the short form, and
`false` when it has not. The text form then has one more line,
`path_form:           short`, before `wallet_ties:`; for any other card it has
no such line.

---

## `mk repair`

> **Deprecated, hidden from the next `mk` release.** From the `mk`
> release that follows the toolkit release carrying `mnemonic repair`
> (until then this verb is unchanged), `mk repair` is
> hidden from `mk --help`, gen-man and gui-schema and deprecated in favour of
> [`mnemonic repair`](#mnemonic-repair), which takes the same mk1 strings
> and exits the same way. It still runs with the flags below and prints one
> line on stderr, ``note: `mk repair` is deprecated and will be removed in a
> later release; …``, last.

BCH error-correct one or more corrupted mk1 strings. Both BCH code
variants are supported: the regular `BCH(93,80,8)` code for data-parts
of 14–93 symbols (short mk1 chunks) and the long `BCH(108,93,8)` code
for data-parts of 96–108 symbols (the xpub-bearing first chunk of
typical mk1 emissions). Both correct up to four substitution errors
per chunk (singleton bound `t=4`).

`mk repair` is the per-codec sibling of toolkit's `mnemonic repair`
(see `41-mnemonic.md` `## mnemonic repair`). The two surfaces share the
`RepairJson` envelope's fields (cross-CLI parser reuse — D27 of the
toolkit v0.22.x follow-ups cycle plan). Since Cycle F, toolkit's
`RepairJson` is a strict **superset**: it carries an extra `verdict`
field (inserted after `kind`) that the NO-BUMP `mk repair` envelope does
not; a shared-field parser still reads both. Beyond that, `mk repair`
operates exclusively on the `mk` HRP (no `--ms1`/`--mk1`/`--md1`
selector flag) and emits no Levenshtein-1 "did you mean" suggestion on
HRP mismatch (single-HRP context).

Note that `mk decode` already performs internal BCH correction within
the same `t=4` capacity during normal decode. `mk repair` is the
explicit-fix-with-report counterpart: it surfaces which character
positions were corrected, what the original symbols were, and what
the repaired symbols are — useful for recovery of a corroded engraving
(one or two letters unreadable), salvage of a hand-copied card with a
single typo, or sanity-checking a freshly engraved card against its
source bundle before committing to steel.

### Synopsis

```sh
mk repair [OPTIONS] [MK1_STRINGS]...
```

### Flags

| Flag | Purpose |
|---|---|
| `[MK1_STRINGS]...` | one or more mk1 strings to attempt to repair; use `-` to read one string per line from stdin |
| `--in <FILE>` | read mk1 strings from FILE, one per line, instead of (or as well as) the positional arguments. Display separators are stripped, so a card typed back from its grouped engraving form re-ingests. `-` reads stdin; a file named `-` is `./-`. |
| `--json` | emit a single JSON envelope on stdout instead of the text-form report; shares the `RepairJson` fields with `mnemonic repair --json` (whose toolkit envelope is a superset since Cycle F — see above) |
| `--help` | print help |

### Exit codes

| Code | Meaning |
|---|---|
| `0` | all strings already valid (no repair applied; input echoed to stdout unchanged) |
| `16` | at least one string corrected (`REPAIR_APPLIED`), and the corrected group decodes; stdout = repair report + corrected strings. If the supplied strings are an INCOMPLETE `chunk_set_id` group (e.g. a single chunk of a multi-chunk card: fewer chunks than the set holds, each index given once and inside the set), stderr additionally carries a `warning:` line saying the correction is verifiable when the rest of the set is reassembled, and telling you to run `mk decode` with every chunk — see [Set-level re-verify](#set-level-re-verify) below. A clean incomplete group is echoed at `0`. Short groups under different `chunk_set_id`s that declare one size and together cover every index of it are not incomplete: they are refused (`2`) |
| `22` | `16 + 4 + 2`: a corrected string that is not a card — a corrected single (not chunked) string that does not decode, or a corrected string whose chunk header does not parse as an mk1 chunk. It is still printed, with an error line telling you not to trust it. (A corrected single string that decodes, `20`, cannot occur in mk: a single string cannot hold a 65-byte xpub.) |
| `2` | unrepairable (per-chunk `RepairError`; e.g. too many errors, HRP mismatch; the error names the string); a card that breaks a key rule of `mk encode`, clean or corrected; a clean string `mk decode` rejects, or a clean string whose chunk header does not parse; a COMPLETE `chunk_set_id` group whose correction fails cross-chunk reassembly (`SetReassemblyMismatch` — the per-chunk correction aliased to a different, wrong card; see [Set-level re-verify](#set-level-re-verify) below); **or** a malformed group: an index given twice, an index outside the set, more chunks than the set declares, or chunks that disagree on the set's size; **or** short groups under different `chunk_set_id`s that declare one size and together cover every index of it (a suspected miscorrection of a set id, or chunks of two cards mixed). Nothing is printed, and the reason is on stderr |
| `32` | a file or stream could not be read or written |
| `64` | the command line is wrong; nothing ran |

**The same codes as the toolkit.** `mk repair` and `mnemonic repair
--mk1` give the same code, and print the same strings, on mk-codec's
negative test vectors N6 to N21, each clean and with one substitution
(the toolkit's tests compare the two when `MK_BIN` names an `mk`
build). Bit 16 means a correction
was applied: it is **verified now** (a complete, cleanly-reassembling
`chunk_set_id` group) or **verifiable by reassembly later** (an
incomplete group, whose `warning:` line tells you to reassemble the
full card; short groups under different set ids that together cover
every index of one size are refused, `2`, instead). A corrected single (not chunked) string that does not decode
is printed at `22`; a chunked set of one follows the complete-set rule
(`2`, nothing printed). See
[Appendix J](#appendix-j-exit-codes).

### Set-level re-verify {#set-level-re-verify}

BCH correction is a best-fit operation: it returns the codeword within
Hamming distance 4 of the corrupted input, and for a genuine ≤4-error
corruption that is provably the originally-encoded chunk. Beyond that
bound (5 or more substitution errors in one chunk), a correction can
still *succeed* — the corrected chunk passes its own BCH check — while
actually **aliasing to a different, valid-but-wrong codeword** rather
than recovering the original. The corrected chunk alone cannot tell the
two cases apart; only reassembling the FULL card (checking the
cross-chunk hash that ties every chunk of a card together) can.

An empirically measured rate for this failure mode — a 5-substitution
corruption of the regular-code chunk aliasing to a different, valid
codeword — is on the order of **7.2 × 10⁻⁵** (a 95% Clopper-Pearson
upper confidence bound, measured by a seeded, reproducible harness in
the toolkit test suite; not a theoretical estimate); a later measurement
on strings of the full 93 characters gave 12 in 60000. Small, but not
zero, and disproportionate in consequence: an aliased "correction"
looks exactly like a confident fix.

`mk repair` re-verifies every full `chunk_set_id` group it can before
reporting a confident fix:

- **A COMPLETE group (every chunk of the card supplied) reassembles
  cleanly** — reported as repaired, exit `16`.
- **A COMPLETE group's correction FAILS reassembly** — the per-chunk
  correction has aliased to a different card. `mk repair` REJECTS it
  outright: exit `2` (`SetReassemblyMismatch`), no corrected string is
  printed, no partial output. This is a breaking exit-code change from
  pre-Cycle-E behavior, where such a miscorrection could be reported as
  a confident fix.
- **An INCOMPLETE group is supplied** (a single chunk of a multi-chunk
  card, or otherwise fewer chunks than the card's `total_chunks` — the
  documented per-plate recovery workflow in the worked example below) —
  reassembly cannot be checked, because the other chunks aren't
  present. `mk repair` still corrects and reports the chunk (exit `16`:
  the rest of the set verifies it when reassembled), and adds a `warning:`
  line on stderr: the correction is verifiable when the rest of the set is
  reassembled, so run `mk decode` with every chunk of the card to confirm
  it. `--json` marks such a group `"incomplete": true`.
- **The chunks are not one card's set** (an index given twice, an index
  outside the set, more chunks than the set declares, or chunks that
  disagree on its size): exit `2`, nothing printed, the reason on
  stderr. Such a group is not an incomplete set.
- **Short groups under different `chunk_set_id`s cover one set**: two
  or more incomplete groups that declare the same size and whose
  indices together cover every index of it (overlap allowed) are a
  suspected miscorrection of a set id, or chunks of two cards mixed
  (`md` refuses chunks of two cards the same way): exit `2`, nothing
  printed, clean or corrected. Groups that declare different sizes never
  combine, and a complete card in the same batch never counts: a whole
  card beside a lone chunk of another card is a card plus an incomplete
  set.

BIP-93 itself recommends confirming a corrected codex32 string before
relying on it; this advisory operationalizes that recommendation for
the one case `mk repair` cannot verify on its own. When in doubt,
decode the full card (`mk decode` with every chunk of the set) — full
reassembly's cross-chunk hash check is the authoritative confirmation
that a correction recovered the true original card, not merely *a*
valid one.

### Worked example

```sh
# A valid mk1 chunk with one character substituted at position 17.
# This is ONE chunk of a 2-chunk mk1 card — the documented single-plate
# recovery workflow (only this plate is legible; the sibling chunk is
# not being supplied) — so the group is INCOMPLETE and the correction
# below is verifiable only by reassembly, per Set-level re-verify above.
mk repair mk1pppv6epqpcqjfn5hrqeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l
```

Stdout (the corrected string is on the LAST line; comment lines
describe the fix):

```{.text include="44-mk-repair-text.out"}
```

Stderr (the `warning:` line is the [Set-level re-verify](#set-level-re-verify)
advisory — this single chunk cannot be reassembled against its sibling,
so reassemble the full card with `mk decode` before trusting the fix):

```{.text include="44-mk-repair-text.err"}
```

Exit code: `16`.

### JSON output

`mk repair --json` emits the shared `RepairJson` fields (`kind` is
`"mk1"`); toolkit's `mnemonic repair --mk1 --json` is a superset of this
since Cycle F (it adds a `verdict` field after `kind` that this NO-BUMP
envelope omits — shared-field-parser compatible). Two fields follow `kind`
and are absent unless they apply: `"not_a_card": {"kind": "<error
kind>", "message": "<reason>"}` at exit `22`, and `"incomplete": true`
for an incomplete group (exit `0` or `16`). The incomplete-set `warning:`
line (same wording as the text mode above) is still emitted on
stderr — `--json` only changes stdout.

In each entry of `repairs`, `input_index` is the zero-based place of the string
among the ones supplied, and `chunk_index` is the zero-based index read from
the corrected chunk header (0 for a single string), or `null` if that header
cannot be read. Correction notes and text reports number a chunk by its header
too, and name an unreadable one by its place in the input, counted from 1:

```{.json include="44-mk-repair-json.out"}
```

### Stdin via `-`

Pass a single `-` token in place of any positional string to read mk1
strings from stdin, one per line:

```sh
printf '%s\n%s\n' "$BAD_MK1_FIRST" "$BAD_MK1_SECOND" | mk repair -
```

This composes with shell pipelines and is the recommended path when
the corrupted strings are large or already in a file.

### Per-chunk atomic semantics

When multiple mk1 strings are supplied (typical for chunked mk1
emissions of multi-chunk xpub material), if ANY chunk fails to repair
(more than four substitution errors), the WHOLE call fails with the
offending chunk index named. Partial repair of sibling chunks is NOT
returned — this avoids surfacing a half-fixed key-card that could
mislead the user into committing it.

### Regular vs long BCH variant

Each input is auto-classified by data-part length: data-parts of
14–93 symbols use the regular `BCH(93,80,8)` code; data-parts of
96–108 symbols use the long `BCH(108,93,8)` code. The decoded code
variant is surfaced as `code` in the JSON envelope's per-repair
detail (when present in mk-codec's `DecodedString`). Mixed-variant
inputs in the same call are supported — each chunk is decoded
independently.

---

## `mk verify`

Verify mk1 strings decode cleanly (BCH check + structural validity)
and optionally cross-check against expected field values.

### Synopsis

```sh
mk verify [OPTIONS] <MK1-STRING>...
```

### Flags

| Flag | Purpose |
|---|---|
| `--xpub <EXPECTED-XPUB>` | assert decoded xpub equals this |
| `--origin-fingerprint <EXPECTED-HEX>` | assert decoded fingerprint equals this |
| `--origin-path <EXPECTED-PATH>` | assert decoded path equals this |
| `--tie <TIE>` | a wallet that the card must name, by its tie; repeatable, in any order. A further tie on the card is named in a note |
| `--untied` | the card must name no wallet; not together with `--tie` (exit 64) |
| `--from-md1 <MD1-STRING>` | an md1 string of a policy card that holds every key; repeatable, in any order. The card's key, its path and any shared fingerprint are compared with the policy (a note says so when no fingerprint could be compared), and a card that names a wallet must name this one. A policy card without keys is refused (exit 2). `--json` reports each policy under `membership` (see below) |
| `--from-md1-set <FILE>` | the same, with the md1 strings read from FILE, as `mk encode --from-md1-set` does |
| `--in <FILE>` | read mk1 strings from FILE, one per line, instead of (or as well as) the positional arguments. Display separators are stripped, so a card typed back from its grouped engraving form re-ingests. `-` reads stdin; a file named `-` is `./-`. |
| `--json` | emit a JSON envelope on stdout |

Without any expected-* flags, `mk verify` performs BCH-checksum and
structural validation only. With expected flags, it additionally
asserts content equality on each supplied field.

`--xpub` accepts SLIP-0132 prefixes (ypub/zpub/Ypub/Zpub and the
testnet upub/vpub/Upub/Vpub) on the same terms as `mk encode` — see
[SLIP-0132 prefix acceptance](#slip-0132-prefix-acceptance---xpub)
above: the expected xpub is normalized to canonical xpub/tpub before
comparison, a stderr note names the original prefix, and a
prefix↔origin-path script-type mismatch is refused.

### Membership under `--from-md1` (mk-cli v0.20.0)

Give each chunk of every policy. A key missing from a complete list, the same
key in two slots, or a conflicting path or shared master fingerprint is a
mismatch (exit 1), and so is a card that names another wallet and not this
one. A policy card without keys, or with some missing, is refused (exit 2): one
key card cannot be compared with it. Give all key cards to [`md
descriptor`](#md-wallet-tie) instead.

If the md1 omits the expected origin, the standard origin for that slot is
compared. If `mk` reports a path mismatch, keep the original
backup. Check the actual origins against the wallet before re-encoding
the md1 or minting any replacement. Verify replacements before retiring
any backup.

Successful `--json` output carries `membership`, one object per policy in the
order the policies were given:
`{"wallet_tie": "24ce9718", "result": "checked", "fingerprint_compared": true}`. `checked` means that this
key matched one listed slot, passed the applicable origin checks, and that the
card names this wallet; it does not prove that the holder can sign. `key_only`
means that the key and path match and the card names no wallet. `fingerprint_compared` is `true` when the card and this
policy both hold a master fingerprint for the key, and they are equal. When
none was compared, a note on stderr says so and the OK line ends `inputs
match, but no fingerprint was compared)`. A bare `--tie`
adds no entry, and the field is absent without `--from-md1`. Treat a missing
result as unknown.

### Worked example

```sh
mk verify \
  --xpub xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V \
  --origin-fingerprint 73c5da0a \
  --origin-path "m/84'/0'/0'" \
  mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l \
  mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn
```

Exits 0 with `OK: mk1 string(s) decode cleanly ...` on success; with nothing to compare the line ends `Nothing was given to compare the card with`. For a card that names no wallet the line goes on `The card names no wallet; only the values you gave were compared with it`. Exits 2 when the card breaks one of the key rules of `mk encode` (kind
`MasterParentFingerprintNonzero`, `MasterFingerprintMismatch` or `OriginParentFingerprintMismatch`), before any expected-\* comparison. Exits 1 with a
`ContentMismatch` error envelope when an expected-* flag disagrees with the decoded value. A card that
decoded only after BCH correction adds 16 (17 for a mismatch on a corrected card), and the OK line reads
`decode after BCH correction` instead of `decode cleanly`, and
the `--json` report carries an additive `"corrected": true|false` field.
For a chunked card the `--json` envelope also carries `chunk_set_id`: `declared`, `derived` and
`matches`.

---

## `mk vectors`

Print the SHA-pinned test vectors of the mk1 format as JSON.

### Synopsis

```sh
mk vectors [OPTIONS]
```

### Flags

| Flag | Purpose |
|---|---|
| `--pretty` | indent the files written under `--out`; the corpus on stdout is indented as it stands |
| `--out <DIR>` | write one `<name>.json` per fixture into `<DIR>` instead of emitting to stdout. A name there that is a link or not a regular file is refused (exit 8) with nothing written; a file is replaced as a whole, and stderr says how many were |

The corpus is `include_str!`-baked into the binary at build time, so
`cargo install`-style installs are fully self-contained: `mk vectors`
runs from any working directory without a fixture-path dependency.

### Worked example

```sh
mk vectors --out /tmp/mk-vectors
# (stderr) wrote N vector file(s) to /tmp/mk-vectors
```

---

## `mk address`

Render the receive/change addresses controlled by a card's xpub. Read-only
public derivation — no private keys, no signing.

The address type is inferred from the origin-path purpose **at canonical
single-sig account depth** (`m/44'`→`p2pkh`, `49'`→`p2sh-p2wpkh`, `84'`→`p2wpkh`,
`86'`→`p2tr`) and is overridable with `--address-type`. A card whose origin is
not at account depth requires the explicit flag (and prints a stderr advisory
that addresses are derived relative to the card's xpub). A card that holds one fixed key (depth 0 with an all-zero chain code — how the toolkit writes a WIF key) is **refused** before anything else is checked (exit 2): it has no child keys that any wallet watches. The refusal prints the `mnemonic convert` command that renders the key's own address; a key in a multisig wallet takes its addresses from the md1 policy card with `md address`. Multisig-cosigner cards
(`m/45'`/`m/48'`/`m/87'`) are **refused** — single-key addresses would not match the
wallet; derive its addresses with `md address <MD1>... --from-mk1-file FILE` (the md1 policy card, and every cosigner's mk1 card in FILE; for testnet cards add `--network testnet`, `--network signet` or `--network regtest`) instead.

A card that names a wallet gives addresses only when that is the wallet of its
key alone, of the address type that is printed. If the card names another
wallet, it is **refused** (exit 2) and no flag changes that: the addresses of
the key alone would not be the wallet's. The refusal prints the `md address`
command. For a card that names no wallet, stderr says what the addresses are:

```text
note: the card names no wallet: these are the addresses of its key alone (p2wpkh, mainnet). A wallet with more keys or other rules has other addresses; take those from its policy card with md address. Before you use any of these, compare one with the wallet's own list: if the path on the card is wrong, the wallet may not watch them. An address that agrees does not prove the path.
```

For a card that names its own wallet and others, stderr says which one the
addresses are of.

### Synopsis

```sh
mk address [OPTIONS] <MK1-STRING>...
```

Use `-` as a positional argument to read one mk1 string per line from stdin.

### Flags

| Flag | Purpose |
|---|---|
| `--address-type <TYPE>` | `p2pkh` \| `p2sh-p2wpkh` \| `p2wpkh` \| `p2tr`; defaults to the account-depth purpose heuristic |
| `--count <N>` | number of addresses per chain, starting at index 0 (default 10, max 1000000); `0` is refused (exit 64); conflicts with `--range` |
| `--range <A,B>` | inclusive index range `A..=B`, at most 1000000 indices; conflicts with `--count` |
| `--chain <WHICH>` | `receive` (default) \| `change` \| `both` |
| `--network <NET>` | `mainnet` \| `testnet` \| `signet` \| `regtest`; defaults to the xpub's version bytes and must agree with its network kind |
| `--accept-coin-type-mismatch` | go on when an origin path's coin type (`0h` or `1h`) disagrees with its key or the network; the output is for the run's network, every path is kept as written, and a warning is printed each time (mk-cli v0.22.0). Without it such a card is refused, exit 8 |
| `--in <FILE>` | read mk1 strings from FILE, one per line, instead of (or as well as) the positional arguments. Display separators are stripped, so a card typed back from its grouped engraving form re-ingests. `-` reads stdin; a file named `-` is `./-`. |
| `--json` | emit JSON output |

### Worked example

```sh
mk address \
  mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l \
  mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn \
  --count 3
```

### Output

Text mode (receive chain):

```{.text include="44-mk-address-text.out"}
```

With `--chain both`, rows are grouped by chain (`receive` then `change`).

JSON mode (here with `--count 2`):

```{.json include="44-mk-address-json.out"}
```

**A card whose path is of the other network (mk-cli v0.22.0).** When the
card's coin type disagrees with its key, `mk address` prints no address and
exits 8. For the card that the `--accept-coin-type-mismatch` example
[above](#mk-coin-type) makes:

```sh
mk address \
  mk1ppv9jupqp3eutks2zvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8q7nzlkkvyfljwl0fpa4kcymy \
  mk1ppv9juppd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6ndskts9vp2daxd5krxfl0
```

```text
error: network mismatch (coin type): the path m/84h/1h/0h of the mk1 card is a test-network path (coin type 1h), but its key is a mainnet key (xpub). Nothing was written. If the key belongs to a wallet that exists, look up the path of the key with fingerprint 73c5da0a in the wallet's own software. If it shows another path, make the mk1 card again with the key and the path it shows. If it shows m/84h/1h/0h and the wallet is on mainnet, change neither key nor path (another path is another wallet): add --accept-coin-type-mismatch; the output is then for mainnet and a warning is printed every time. If it shows m/84h/1h/0h and the wallet is on a test network, export the key again at m/84h/1h/0h with its signer set to a test network (a tpub), and make the mk1 card again from that key and its path. For a new wallet, export the key from its signer, on mainnet at a path with coin type 0h or on a test network at one with coin type 1h, and make the mk1 card again from that key and its path.
```

The other verbs that read a card print it and warn that its path is of the other
network; their exit codes are unchanged.

---

## `mk derive`

Derive a child xpub at a relative path from the card's xpub. An xpub can only
derive **unhardened** children (it has no private key); hardened components are
rejected. A `--path` with no steps (`''`, `m`, `m/`) is rejected (the card's own key is `mk decode`'s output), and a fixed-key card (see `mk address`) is refused. The emitted `child_xpub` is composable — pipe it back into `mk encode`.
Read-only; no signing.

### Synopsis

```sh
mk derive [OPTIONS] <MK1-STRING>...
```

Exactly one of `--path` / `--index` is required. Use `-` as a positional to read
mk1 strings from stdin.

### Flags

| Flag | Purpose |
|---|---|
| `--path <REL>` | relative derivation path, unhardened only, at least one step (e.g. `m/0/5`) |
| `--index <N>` | single external-chain index — sugar for `--path m/0/<N>` |
| `--in <FILE>` | read mk1 strings from FILE, one per line, instead of (or as well as) the positional arguments. Display separators are stripped, so a card typed back from its grouped engraving form re-ingests. `-` reads stdin; a file named `-` is `./-`. |
| `--json` | emit JSON output |

### Worked example

```sh
mk derive \
  mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l \
  mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn \
  --path m/0/5
```

### Output

Text mode:

```{.text include="44-mk-derive-text.out"}
```

JSON mode emits the same fields as a `{ "schema_version": 1, … }` object.

---

## Error envelope

In `--json` mode, errors are emitted as a structured envelope:

```json
{
  "schema_version": 1,
  "error": {
    "kind": "<error-kind-name>",
    "message": "<human-readable>",
    "exit_code": 2,
    "details": { }
  }
}
```

Error `kind` values map 1:1 to mk-codec's `Error` enum variants
(e.g., `InvalidHrp`, `MixedCase`, `BchUncorrectable`,
`ChunkSetIdMismatch`, `PathTooDeep`) plus mk-cli-only kinds:
`UsageError`, `InvalidInput`, `ContentMismatch`, `Mismatch`, `Refused`,
`IoError`, `Internal`, `MdCodec` (`--from-md1` parse failures),
`SetReassemblyMismatch`, and `FutureFormat` (reserved for v0.3+ when
mk-codec distinguishes future-version strings from currently-unsupported
ones). The envelope's `exit_code` is the process's exit status.
The `details` field is kind-specific (e.g., `ContentMismatch` carries
`{field, expected, actual}`).

## Exit codes

`mk` uses the constellation codes of [Appendix J](#appendix-j-exit-codes);
codes 1 to 63 are sums of the bits below.

| Code | Meaning |
|---|---|
| 0 | Success. |
| 1 | A check said no: `mk verify` content mismatch with an expected-* flag, a key that is not a cosigner of the policy, an origin that contradicts its policy, a `--keys` batch membership failure. |
| 2 | An input is invalid: an mk1 format violation (every `Error::*` kind, including `UnsupportedVersion` for a newer format) in any verb, an md1 that does not decode or lacks a key, a bad tie, fingerprint, origin path or SLIP-132 xpub (from mk-cli v0.20.0, an unparsable `--xpub` or key-record xpub is refused with the fixed text `invalid xpub (not echoed). Supply an extended public key exported by the wallet.`, and none of its text, first characters or length is printed), a bad key record (a record without the `[fingerprint/path]xpub` shape is refused without its text or its length), an empty named input (an empty `--in` file or empty stdin), input that is not UTF-8, a fixed-key card given to `derive` or `address`, a multisig card given to `address`, a card that names another wallet than the one of its key alone given to `address`, a card that breaks a key rule (nothing of it is printed), or a repair that fails reassembly or whose chunks are not one card's set. A private extended key gets its own refusal that says so; from mk-cli v0.20.0, no other bad `--xpub` text is echoed. |
| 8 | Refused: an output file that is also an input, a card of the other network given to `address` (`--network` disagrees with its xpub), or, in `encode` and `address`, a path whose coin type disagrees with its key (`--accept-coin-type-mismatch` goes on); a name in the directory of `gen-man --out` or `vectors --out` that is a link or not a regular file. |
| 16 | A BCH correction was applied and the corrected value used: `mk repair`, and also `decode`, `verify`, `inspect`, `address` and `derive` on a damaged card (re-engrave it). |
| 18 | `16 + 2`: a corrected card that is still invalid for the verb, for example a multisig card given to `address`. |
| 22 | `16 + 4 + 2`: `mk repair` corrected a string that is not a card — a single (not chunked) string that does not decode, or a chunk whose header does not parse; it is printed. |
| 32 | A file, stdin or stdout failed: an unreadable `--in FILE` or `--keys FILE`, an unwritable `--out`. |
| 64 | The command line is wrong (unrecognized flag, missing required argument, a bad setting, no input named at all: no positional, no `--in`, no `-`; two `-` in one command; `mk encode --json --out -`); nothing ran. A value that begins with `-` after an option gets the tip `write it as <flag>=VALUE or ./VALUE` (`./VALUE` for a path). |
| 101 | An internal error. |

**Per-verb exit status.** Every `mk` verb's `-h` and `--help` ends with one `Exit status: ...` line
that names the codes that verb can give (for example `mk repair --help`); the root
`--help` ends with the shared legend of [Appendix J](#appendix-j-exit-codes).

A reader that closes the pipe early (`mk address … | head -3`) only stops the output: the exit code is the verb's own. Any other write error on stdout (a full disk, `> /dev/full`), from a verb or `--help`, prints `mk: cannot write the output: <error>` on stderr and adds 32 to the verb's code (0 becomes 32, 16 becomes 48, a `verify` mismatch that prints its report, 1, becomes 33); a verb that fails before writing anything keeps its code (an invalid input stays 2); 64 and 101 are kept. A write error on `mk encode --out FILE` (a full disk, a directory that does not exist or cannot be written) prints `mk: cannot write the output: the --out file: <error>`, followed by `. It is unchanged.` or `. Nothing was written.` when mk can see that is so, and exits 32. An error names a file by its flag and never prints the text of an argument it rejected (`error: unrecognized subcommand at position 1 (not echoed)`). `mk encode` refuses (exit 8, before reading anything) an `--out` FILE or a redirected stdout that is the same file as one of its inputs, naming both; stdin read through `-` is never the same file as an `--out` path, so `mk encode --keys - --out F < F` replaces F, while an `--out` that names stdin's own stream (`/dev/stdin`, `/dev/fd/0`) is still refused. Replacing an existing file prints `mk: replaced <FILE>` on stderr, the path as given and quoted for the shell (`mk: replaced the --out file` when it cannot be printed). An `--out` that names a closed stdout (`--out /dev/stdout >&-`) exits 32.

`-` reads stdin once per command: a second `-` (`mk decode - -`, `mk decode --in - -`, `mk encode --keys - --from-md1-set -`) is refused before anything is read, exit 64 (``error: the first positional and the second positional both read stdin, and stdin can be read once. Give `-` once.``; on `mk encode` the text ends ``Give `-` to one of them and a file to the other.``). At a terminal mk first prints one line on stderr naming what it reads, for example `mk: reading the mk1 strings, one per line, from stdin — end with Ctrl-D. (Or give it with --in FILE.)`; what you type is shown. One leading byte-order mark (U+FEFF) is removed from stdin or an `--in` file; CRLF line ends and blank lines are accepted.

## `mk gui-schema`

Emit a machine-readable JSON description of `mk`'s flag surface, which the
`mnemonic-gui` overlay uses to build and drift-check its per-subcommand
forms. It takes no flags; the output is for programs, not for reading.

```sh
mk gui-schema | jq '.subcommands[].name'
```

---

## `mk gen-man` (v0.11.0) {#mk-gen-man}

Emit roff man pages for the whole `mk` CLI tree into a directory. The pages are
generated directly from the compiled clap `Command` tree (`clap_mangen`), so
they are binary-faithful by construction. One page per (nested) subcommand is
written, hyphen-joined: `mk.1` (root), `mk-encode.1`, `mk-decode.1`, and so on.
`scripts/install.sh` invokes this after installing the binary to drop pages into the
user manpath (no sudo).

### Synopsis

```sh
mk gen-man --out <DIR>
```

### Flags

| Flag | Meaning |
|---|---|
| `--out <DIR>` (required) | Directory to write the `*.1` man pages into (created if absent). Pages that are there are replaced, and stderr says how many. |
| `--help` | Print help and exit. |

### Exit codes

| Condition | Exit |
|---|---|
| success | `0` |
| a page's name in the directory is a link or not a regular file (nothing written) | `8` |
| output-dir create / write I/O error | `32` |
