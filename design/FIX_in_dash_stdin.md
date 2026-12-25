# FIX_in_dash_stdin: `-` reads stdin for `mnemonic`'s input-file flags, `repair --in -`, `inspect -` (§6j J1); the constellation manual lockstep

Small-fix track. Repo mnemonic-toolkit, branch `fix/in-dash-stdin-1208` from master `5e8ce546` (`mnemonic`
0.111.0). Crate `mnemonic-toolkit`. No new flag, verb or exit code. This doc also carries the toolkit manual
lockstep of the six sibling FIX docs (§M).
Author: Claude Opus 5.5 (claude-opus-5-5), 2026-12-08.

Sources that bind:
- Brian 2026-12-08 (coordinator `memory/in-dash-is-stdin-1208.md`): `-` is stdin for every input-file flag and
  input positional; a file named `-` is `./-`.
- mnemonic-engrave `design/SPEC_constellation_cli_uniformity.md` §6j **J1** at `54ec8838` (branch
  `design/me-stdio-6j-1208`): "`mnemonic` keeps each `--X-stdin` as an alias of `--X-file -`, both through one
  echo-off reader (J3), keeps `--decrypt-password-file -` as an alias of `--decrypt-password-stdin`, and accepts
  `--bsms-round1 -` when it is the only `-`".
- Coordinator `agent-reports/architect-stdio-contract-1208.md` §B rows 6 (`repair --in -`) and 7 (`inspect`
  positional `-`); coordinator `agent-reports/recon-in-dash-stdin-1208.md` (FIX-tk).

Scope boundary: J1 only. J2 (a second stdin reader refused, exit 64) is `design/FIX_stdio_contract.md`'s; here a
`-` joins the reader lists `mnemonic` already has (`passphrase_input::refuse_second_stdin`, `resolve_groups`), so
every pair a new `-` creates is refused with an existing text (D3). J3 is unchanged.

**No STOP is open.**

## 1. The defect (measured at 5e8ce546)

Each input-file flag opens `-` as a path: exit 32, `No such file or directory` (R1-R3, R5, R7, R10, R12, R13, R15,
R16, R18, R30, R31). `--bsms-round1 -` is refused as deferred (exit 64, R8, R32). `inspect -` routes the text `-`
by HRP and refuses it (exit 2, R22). Sites: `cmd/verify_message.rs` (`--message-file`), `cmd/nostr.rs` and
`cmd/silent_payment.rs` (`--secret-file`, through `passphrase_input::read_seed_input`), `cmd/electrum_decrypt.rs:123`
and `cmd/import_wallet.rs:2549` (`--decrypt-password-file`), `cmd/import_wallet.rs:2786`, `:2800`
(`--bsms-round1`), `cmd/bundle.rs:411`, `:1265`, `:1858` and `cmd/verify_bundle.rs:1701` (`--descriptor-file`),
`cmd/verify_bundle.rs:2393` (`--bundle-json`), `cmd/xpub_search/address_of_seed.rs:539` (`--descriptor-file`),
`cmd/xpub_search/passphrase_search.rs:55` (`--passphrase-candidates-file`), `cmd/repair.rs:651` (`gather`) and
`:517-590` (the mt1 path) (`--in`), `cmd/inspect.rs` (positional).

## 2. The rule (decided here; every point is in a RED row)

D1. Aliases (§6j). `--secret-file -` is `--secret-stdin`; `--message-file -` is `--message-stdin`;
    `--decrypt-password-file -` is `--decrypt-password-stdin` (electrum-decrypt and import-wallet). Each takes the
    `--X-stdin` reader, checks and texts unchanged (R1-R7 = O1-O7, R28 below).
D2. Plain reads. `--descriptor-file -` (bundle, verify-bundle, address-of-seed), `--bundle-json -` (through
    `read_secret_multiline`, below) and `--bsms-round1 -` read all of stdin as the file's text; every later step, text and exit code is the file's
    (R10 = O10, R12 = O12, R13 = O13, R15 = O15, R8 = O8). An empty stdin is an empty file (R32 = O32:
    `error: import-wallet: --bsms-round1: BIP-129 Round-1 record malformed: expected 5 lines (version /
    hex-TOKEN / KEY / description / SIG), got 0`, exit 2). The deferred refusal goes; the per-Signer probe
    (`import_wallet.rs:2786`) reads the same text the main loop uses (stdin is read once).
    `--passphrase-candidates-file -` reads all of stdin through `passphrase_input::read_secret_multiline` and
    splits it into candidate lines as for a file (R16 = O16, its match line `candidate on line 2`). Its note names
    stdin: `note: stdin holds candidate passphrases — treat as sensitive` (W-tk1; a file keeps `note: <path>
    holds …`).
    `--bundle-json -` holds ms1 cards (a secret): it reads stdin through `read_secret_multiline` (echo off at a
    terminal), as `--passphrase-candidates-file -` does. `--descriptor-file -` and `--bsms-round1 -` hold public text
    and keep the plain read.
D3. One stdin per invocation. `passphrase_input::path_is_stdin` matches `-` by name, beside `/dev/stdin`,
    `/dev/fd/0` and `/proc/self/fd/0`, so every existing reader list counts a `-` path. A list entry for a path
    flag names the value typed: `--descriptor-file -`, `--bundle-json -`, `--passphrase-candidates-file -`, and
    import-wallet's password spelling `--decrypt-password-file -`; a `/dev/stdin` path keeps today's label. So:
    R11 `error: --passphrase - and --descriptor-file - all read stdin; only one input can come from stdin per
    invocation` (64); R14 `error: --bundle-json - and --descriptor-file - all read stdin; …` (64); R17 the
    search note, then `error: --phrase-stdin/--ms1-stdin and --passphrase-candidates-file - all read stdin; …`
    (64); R29 `error: --phrase-stdin/--ms1-stdin and --descriptor-file - all read stdin; …` (64); R28 `error:
    --blob=- and --decrypt-password-file - cannot both read from stdin` (64). The alias pairs keep their alias's
    texts: R4 = O4 (exit 2, `…--passphrase - cannot be combined with --secret-stdin or a --secret-file that is
    stdin…`), R6 = O6 (exit 64). Two `--bsms-round1 -` keep today's text (R9, exit 64).
D4. `repair --in -` is a `-` positional placed after the last positional, in `gather` and in the mt1 path; with
    `--ms1` and no value it holds that one ms1, as `--in FILE` does (R30 = O30). So R18 = O18 (`repair -`),
    R19 = O19 (``error: repair: `-` was given twice; stdin can be read once. Give `-` once.``, 64), R20 = O20
    (`error: repair: no strings were read (the input held no non-blank line)`, 2), R31 = O31 (`--mt1 --in -` is
    `--mt1` reading stdin). `--in ./-` is the file (R21).
D5. `inspect -`: a positional `-` reads stdin once (`read_secret_multiline`); each non-blank line is routed by its
    HRP at the `-`'s place, `ms1` included (stdin is not argv; R22 = O22). It joins `resolve_groups`' count of
    `-` values: a second `-` anywhere in the call gives `error: inspect: at most one `-` (stdin) value across all
    inspect inputs` (64; R23, R24); an empty stdin gives `error: inspect: stdin (`-`) yielded no non-blank chunks`
    (2; R25). A line with no known HRP gets `repair`'s text (`route_lines`): `error: line 1 of stdin (3
    characters) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1); the value is not
    shown` (2; R27 matches O27 except that repair also lists mt1).
    `inspect` reads no mt1: a line that begins `mt1` is a line with no known HRP and gets the same text and exit
    (`line <n> of stdin (<len> characters) does not begin with a recognized HRP prefix …`, 2), checked before any
    line is inspected; no line of stdin is ever dropped (R33).
D6. Files named `-`: `./-` is a file on every flag (R21, R26).
D7. The GUI manual (`docs/manual-gui`) is unchanged: no flag name changes (the mnemonic-gui schema mirror is
    name-based), and a GUI field passes a picked path; stdin is a terminal channel the GUI does not offer.

## 3. Changes

### 3.1 Code (`crates/mnemonic-toolkit/src/`)

- `passphrase_input.rs:158` `path_is_stdin`: `-` by name (D3).
- `cmd/verify_message.rs`, `cmd/nostr.rs`, `cmd/silent_payment.rs`, `cmd/electrum_decrypt.rs:123`,
  `cmd/import_wallet.rs:2549`: a `-` value takes the `--X-stdin` branch (D1).
- `cmd/bundle.rs:411`, `:1265`, `:1858`: `bundle` reads `--descriptor-file` up to three times in one call (`:411`;
  `:1858` again for an `@N` descriptor; `:1265` for the `--json` `descriptor` field). For `-` it reads stdin once, at
  the first of these reads, and the later sites use that same string; no site reads stdin a second time (a second
  read sees an empty stream: today `--descriptor-file /dev/stdin` on a pipe exits 2 `descriptor must contain at
  least one @N placeholder.`). R10 (= O10, byte-equal stdout with `--json`) pins it (D2).
- `cmd/verify_bundle.rs:1701` (`--descriptor-file`), `cmd/xpub_search/address_of_seed.rs:539`: one helper reads stdin
  for `-`, else the file, once per call (D2).
- `cmd/verify_bundle.rs:2393` (`--bundle-json`): for `-` it reads stdin once through
  `passphrase_input::read_secret_multiline` (echo off at a terminal; the bundle holds ms1 cards), else the file (D2).
- `cmd/import_wallet.rs:2786-2810`: stdin read once for the one `-`; the deferred refusal removed (D2).
- `cmd/xpub_search/passphrase_search.rs:36-60`: the note and the read for `-` (D2).
- The reader-list labels: `cmd/bundle.rs:290`, `cmd/verify_bundle.rs:417`, `:423`, `:459`, `:465`,
  `cmd/xpub_search/address_of_seed.rs:455`, `cmd/xpub_search/passphrase_of_xpub.rs:304`, and import-wallet's
  `pw_spelling` (D3).
- `cmd/repair.rs:517-590`, `:651` (D4); `cmd/inspect.rs` and `repair.rs:322` `resolve_groups` (D5).

### 3.2 Help text (W1 = " `-` reads stdin; a file named `-` is `./-`."; each old matches once in its file, measured)

| file (`src/cmd/`) | old (the doc comment's last line, exact) | new |
|---|---|---|
| `verify_message.rs` | `/// stripped — pipes/editors commonly append one).` | old + W1 |
| `nostr.rs` | `/// Read the secret key from a file (avoids argv exposure).` | old + W1 |
| `silent_payment.rs` | `/// Read the seed-bearing secret from a file (avoids argv exposure).` | old + W1 |
| `electrum_decrypt.rs` | `/// Read the decryption password from a file (trailing newline stripped).` | old + W1 |
| `import_wallet.rs` (`--decrypt-password-file`) | `    /// newline stripped).` | old + W1 |
| `import_wallet.rs` (`--bsms-round1`) | `/// and sets `signature_verified: false` per-record.` | old + W1 |
| `bundle.rs` | `/// trailing newline tolerated. XOR with --descriptor (clap conflicts).` | old + W1 |
| `verify_bundle.rs` (`--descriptor-file`) | `/// User-supplied descriptor file (single-line UTF-8).` | old + W1 |
| `verify_bundle.rs` (`--bundle-json`) | `/// are STILL required to compute the expected bundle.` | old + W1 |
| `xpub_search/address_of_seed.rs` | `/// Read the descriptor from a file.` | old + W1 |
| `xpub_search/passphrase_of_xpub.rs` | `/// One of the `passphrase_source` group.` | old + W1 |
| `repair.rs` (`--in`) | `/// `--ms1` and no value, FILE holds that one ms1. With --mt1: the mt1 set.` | old + W1 |
| `inspect.rs` (positional) | `/// {--ms1, --mk1, --md1, positional} is required.` | old + " A lone `-` reads one string per line from stdin, each routed by its HRP (one `-` across all inspect inputs)." (W-tk2) |

"old + W1" is the old line with W1 appended (one space, then the sentence).

- §3.2, `import_wallet.rs` (`--bsms-round1`), applied before the W1 row: the three lines
  "    /// flag — one per record. `<FILE>` reads file contents; stdin (`-`)",
  "    /// is NOT supported in v0.27.0 (multi-record stdin intake is filed",
  "    /// as a future FOLLOWUP — supply file paths per record)."
  become the two lines
  "    /// flag — one per record. `<FILE>` reads file contents; `-` reads one",
  "    /// record from stdin (one `-` per call).".
  (The line count of `41-mnemonic.md` is unchanged, so the TSV line numbers hold; `import_wallet.rs` loses one
  line, which no §3 line number below 211 depends on; `import_wallet.rs:2549`, `:2786`, `:2800` cited in §1 and
  §3.1 are base lines.)

### 3.3 Spec delta

`design/SPEC_repair_move.md` (the `--in FILE` row, line 262; old matches once, measured):
- old: "| `--in FILE` (new) | without `--mt1`:"
  new: "| `--in FILE` (new) | `--in -` is stdin (SPEC_constellation_cli_uniformity §6j J1): a `-` positional placed
  after the last positional, so `--in - -` is `-` given twice (exit 64); with `--ms1` and no value it holds that
  one ms1; with `--mt1` the set is read from stdin. Without `--mt1`:"

The other flags have no toolkit design spec that states their file semantics; §6j J1 is their spec, and the manual
rows (§M-tk) are the holder-facing text.

### 3.4 CHANGELOG (`CHANGELOG.md`, `## [Unreleased]`, a new first bullet)

"- **`-` reads stdin** (§6j J1) for `--message-file`, `--secret-file`, `--decrypt-password-file` (each an alias of
  its `--X-stdin`), `--descriptor-file`, `--bundle-json`, `--bsms-round1` (no longer deferred),
  `--passphrase-candidates-file`, `repair --in`, and `inspect`'s positional `-`. They used to open a file named `-`
  (exit 32) or refuse. A file named `-` is `./-`. A `-` counts as stdin in the one-stdin-per-invocation check."

## 4. Holder-visible changes

| command | today | after |
|---|---|---|
| the flags of §3.2 with `-` | exit 32 (`No such file or directory`); `--bsms-round1 -` exit 64 deferred; `inspect -` exit 2 | stdin (D1-D5) |
| a `-` path beside another stdin reader | exit 32 or a downstream error | the existing one-stdin refusal, exit 64, naming `<flag> -` (D3) |
| `--passphrase-candidates-file -` note | `note: - holds candidate passphrases …` | `note: stdin holds candidate passphrases — treat as sensitive` |
| `--help` of the flags of §3.2 | §3.2 old | §3.2 new |

## 5. RED rows

Run under `bash -c` in a fresh empty directory with `target/debug/mnemonic` built at 5e8ce546 first on PATH,
stdin `/dev/null` unless the row redirects it, and `TKFIX=<worktree>/crates/mnemonic-toolkit/tests/fixtures`
(runner: coordinator-side `/scratch/cache/fix-in-dash-1208/run-rows.sh`; rows: the committed
`design/FIX_in_dash_stdin.rows.tsv`, exact bytes). Fixtures: BIP-39 public vectors (the all-`abandon … about`
phrase, the `satoshi` Electrum BIE1 storage fixture, the BIP-322 `Hello World` vector, NIP-19's published nsec
vector), the toolkit's committed BSMS fixture, the all-zero ms1 `ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f`,
mt's published mt1 vector set (mnemonic-tx `design/vectors/mt1_v1_vectors.md:24-29`). Signet addresses and xpubs.
An `O` row gives the same input by a file or an existing stdin flag; its R row equals it after the fix, except
where the GREEN column names a changed label.

| row | what (the TSV is exact) | RED (today) | GREEN |
|---|---|---|---|
| R1 | verify-message `--message-file -` | 32 | = O1 (`--message-stdin`, 0) |
| R2 | nostr `--secret-file -` | 32 | = O2 (`--secret-stdin`, 0) |
| R3 | silent-payment `--secret-file -` | 32 | = O3 (0) |
| R4 | silent-payment `--secret-file - --passphrase -` | 32 | = O4 (2) |
| R5 | electrum-decrypt `--decrypt-password-file -` | 32 | = O5 (0) |
| R6 | electrum-decrypt `--ciphertext - --decrypt-password-file -` | 32 | = O6 (64) |
| R7 | import-wallet `--blob <fixture> --decrypt-password-file -` | 32 | = O7 (0) |
| R8 | import-wallet `--bsms-round1 - --json < <fixture>` | 64, `stdin input deferred in v0.27.0` | = O8 (0) |
| R9 | two `--bsms-round1 -` | 64, `--bsms-round1 and --bsms-round1 all read stdin; …` | unchanged |
| R10 | bundle `--descriptor-file -` | 32 | = O10 (0) |
| R11 | bundle `--descriptor-file - --passphrase -` | 32 | 64, D3's text (O11 is `/dev/stdin`'s) |
| R12 | verify-bundle `--bundle-json -` | 32 | = O12 (0) |
| R13 | verify-bundle `--descriptor-file -` | 32 | = O13 (0) |
| R14 | verify-bundle `--descriptor-file - --bundle-json -` | 32 | 64, D3's text |
| R15 | address-of-seed `--descriptor-file -` | 32 | = O15 (0) |
| R16 | passphrase-of-xpub `--passphrase-candidates-file -` | 32 after `note: - holds …` | = O16 (0) with the note `note: stdin holds candidate passphrases — treat as sensitive` |
| R17 | `--phrase-stdin --passphrase-candidates-file -` | 2, word count | 64, D3's text (O17 is `/dev/stdin`'s) |
| R18 | repair `--in -` | 32 | = O18 (0) |
| R19 | repair `--in - -` | 32 | = O19 (64) |
| R20 | repair `--in - < /dev/null` | 32 | = O20 (2) |
| R21 | repair `--in ./-` | 0 (pin) | unchanged |
| R22 | `inspect -` (an ms1 line) | 2, `argument 2 (1 character) does not begin with a recognized HRP…` | = O22 (`inspect --ms1 -`, 0) |
| R23 | `inspect - -` | 2 | 64, `inspect: at most one `-` (stdin) value across all inspect inputs` |
| R24 | `inspect - --mk1 -` | 2 | 64, as R23 |
| R25 | `inspect - < /dev/null` | 2 | 2, `inspect: stdin (`-`) yielded no non-blank chunks` |
| R26 | nostr `--secret-file ./-` | 0 (pin) | unchanged |
| R27 | `printf 'zzz\n' \| inspect -` | 2, `argument 2 …` | = O27 except that only repair lists mt1 (`repair -`'s `line 1 of stdin (3 characters) …`, 2) |
| R28 | import-wallet `--blob - --decrypt-password-file -` | 2 | 64, D3's text (O28 is `/dev/stdin`'s) |
| R29 | address-of-seed `--phrase-stdin --descriptor-file -` | 32 | 64, D3's text (O29 is `/dev/stdin`'s) |
| R30 | repair `--ms1 --in -` | 32 | = O30 (0) |
| R31 | repair `--mt1 --in -` (the mt1 set on stdin) | 32, `REFUSED — §1.1e, cannot read -` | = O31 (0) |
| R32 | import-wallet `--bsms-round1 - < /dev/null` | 64, deferred | = O32 (2) |
| R33 | `inspect -` with an mt1 line then an ms1 line | 2, `argument 2 (1 character) …` | 2, `error: line 1 of stdin (87 characters) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1); the value is not shown` |

RED rows run: 33 R rows plus 25 O rows (58), as printed, on 5e8ce546. Output in the appendix.

## 6. Tests

New file `crates/mnemonic-toolkit/tests/in_dash_stdin.rs`, one test per R row, named `in_dash_r<N>_<what>`:
`r1_message_file`, `r2_nostr_secret_file`, `r3_sp_secret_file`, `r4_sp_secret_file_and_passphrase_dash`,
`r5_electrum_password_file`, `r6_electrum_ciphertext_and_password_file`, `r7_import_wallet_password_file`,
`r8_bsms_round1`, `r9_bsms_round1_twice`, `r10_bundle_descriptor_file`, `r11_bundle_descriptor_and_passphrase`,
`r12_verify_bundle_bundle_json`, `r13_verify_bundle_descriptor_file`, `r14_verify_bundle_two_dashes`,
`r15_address_of_seed_descriptor_file`, `r16_candidates_file`, `r17_candidates_and_phrase_stdin`, `r18_repair_in`,
`r19_repair_in_and_dash`, `r20_repair_in_empty`, `r21_repair_in_dot_slash_dash`, `r22_inspect_dash`,
`r23_inspect_two_dashes`, `r24_inspect_dash_and_mk1_dash`, `r25_inspect_dash_empty`,
`r26_secret_file_dot_slash_dash`, `r27_inspect_dash_bad_line`, `r28_blob_and_password_file`,
`r29_phrase_stdin_and_descriptor_file`, `r30_repair_ms1_in`, `r31_repair_mt1_in`, `r32_bsms_round1_empty`,
`r33_inspect_dash_mt1_line`
(each prefixed `in_dash_`). Each compares with its O row's output run in the same test where the table says "=".

Tests that change: `tests/cli_bsms_round1.rs:250` `cell_11_stdin_dash_rejected_in_v_0_27_0` is renamed
`cell_11_stdin_dash_reads_stdin` and asserts R32 (empty stdin: exit 2, `BIP-129 Round-1 record malformed:
expected 5 lines`). The `/dev/stdin` label tests (`tests/cli_f687_passphrase_channels.rs:1671`,
`tests/cli_secret_echo_and_stdin.rs:174`, `tests/cli_xpub_search_address_of_seed.rs:1956`) keep passing: a
`/dev/stdin` path keeps its label.

## M. Manual lockstep (`docs/manual/src/40-cli-reference/`, at 5e8ce546)

**The W1 rows.** `design/FIX_in_dash_stdin.manual.tsv` lists 70 table rows (file, line, and the row's first cell,
which must match before the edit). Each row is `| <flag> | <purpose> |`; its purpose cell gets `.` appended when it
does not already end in `.`, then W1. Example: `| `--in <FILE>` | read the ms1 string from FILE |` becomes
`| `--in <FILE>` | read the ms1 string from FILE. `-` reads stdin; a file named `-` is `./-`. |`. Apply these
first: they change no line count. Check after: every listed line ends `` a file named `-` is `./-`. | ``.

| section | file | rows (TSV) |
|---|---|---|
| §M-tk | `41-mnemonic.md` | 12 |
| §M-ms | `43-ms.md` | 9 (every `--in` row) |
| §M-md | `42-md.md` | 9 (`--in`, `--from-mk1-file`, `--verify-against`) |
| §M-mk | `44-mk-cli.md` | 7 (`--from-md1-set`, the `--in` rows; line 41's `--in` already says `-`) |
| §M-mt | `47-mt.md` | 6 (`--in`, `verify`'s `--transaction` at 211; 173 and 262 are refusals, unchanged) |
| §M-me | `48-me.md` | 4 (`--in` rows) |
| §M-mr | `45-mr.md` | 23 (`--keys-file`, `--seeds-file`, `--seat-lines`, `--shapes`, `--root-record`, `--slots`, `--passphrase-file`) |

`46-mr-sitting.md` is unchanged (mnemonic-refugium FIX doc D7).

**The other texts**, applied after the W1 rows (each old matches once, measured):
- §M-tk, `41-mnemonic.md:2356`, applied before the W1 row: old "v0.27.0 accepts a file path only — stdin form `-` is
  rejected, supply a file path per record (FOLLOWUP: multi-record stdin intake)." -> new "`-` reads one record from
  stdin (one `-` per call; a second is refused, `64`)."
- §M-tk, `41-mnemonic.md:167`: old "`--secret-file /dev/stdin` or `--import-json -` — as is `--passphrase -`" ->
  new "`--secret-file -`, `--secret-file /dev/stdin` or `--import-json -` — as is `--passphrase -`".
- §M-tk, the inspect synopsis (`41-mnemonic.md:5008`): old "… [--json] [--reveal-secret]" (the whole line) -> new
  the same line followed by " [STRING|-]...".
- §M-tk, the inspect flag table: after the row "| `--reveal-secret` | reveal `ms1` entropy hex on stdout (no
  effect for `mk1` / `md1`, which carry no secret material) |" insert "| `[STRING\|-]...` | positional strings
  routed by HRP (`mk1`, `md1`); a lone `-` reads one string per line from stdin, each routed by its HRP, `ms1`
  included (one `-` across all inspect inputs, else `64`) |" (W-tk3).
- §M-me, `48-me.md:301` (the `me sysw show` synopsis): old "me sysw show <FILE>" -> new two lines "me sysw show
  <FILE>" and "me sysw show --path-stdin"; after the synopsis's closing fence (line 302) insert a blank line,
  "### Flags", a blank line, and the table "| Flag | Purpose |", "|---|---|", "| `<FILE>` | The container file.
  `-` reads stdin; a file named `-` is `./-`. |", "| `--path-stdin` | Read the container's file name from stdin
  instead: one line, taken byte for byte (a name `-` is the file named `-`). Beside `<FILE>` it is refused (`64`);
  no line, or more than one, is `2` |" (mnemonic-engrave FIX doc D5-D8, W-me1, W-me2).

## 7. Records

WORDING_REVIEW (to log): W1; W-tk1 `note: stdin holds candidate passphrases — treat as sensitive`; W-tk2 the
inspect positional help sentence; W-tk3 the inspect manual row; the reader-list labels `<flag> -` (D3).

FOLLOWUPS: none new.

SECRET: one, tk-in-dash-bundle-json-echo (graded I, S-1): `--bundle-json -` holds ms1 cards, so it reads stdin through
`read_secret_multiline` (D2, §3.1); a plain read would echo the pasted cards at a terminal. Otherwise none: the secret
flags (`--secret-file`, `--decrypt-password-file`, `--message-file`, `--passphrase-candidates-file`) take `-` through the
existing echo-off secret readers (D1, D2), and D3 keeps the second-reader refusal, so a secret is never read as empty or
from argv; no message carries a value.

## 8. Gate

The coordinator gate `scripts/build-gate.sh` section `[mnemonic-toolkit]` on the GREEN head (every CI job,
including the `manual` job and the doc-flag-lint mutation test), plus the 33 rows re-run on the GREEN binary.

## Appendix: RED run at 5e8ce546 (verbatim runner output; each stream capped at 12 lines)

```
### R1
$ printf 'Hello World\n' | mnemonic verify-message --address bc1q9vza2e8x573nczrlzms0wvx3gsqjx7vavgkx0l --signature AkcwRAIgZRfIY3p7/DoVTty6YZbWS71bc5Vct9p9Fia83eRmw2QCICK/ENGfwLtptFluMGs2KsqoNSk89pO7F29zJLUx9a/sASECx/EgAxlkQpQ9hYjgGu6EBCPMVPwVIVJqO4XCsMvViHI= --message-file -
exit=32
--- stdout
--- stderr
error: I/O error: No such file or directory (os error 2)
### O1
$ printf 'Hello World\n' | mnemonic verify-message --address bc1q9vza2e8x573nczrlzms0wvx3gsqjx7vavgkx0l --signature AkcwRAIgZRfIY3p7/DoVTty6YZbWS71bc5Vct9p9Fia83eRmw2QCICK/ENGfwLtptFluMGs2KsqoNSk89pO7F29zJLUx9a/sASECx/EgAxlkQpQ9hYjgGu6EBCPMVPwVIVJqO4XCsMvViHI= --message-stdin
exit=0
--- stdout
VALID  (format: bip322)
--- stderr
### R2
$ printf '%s\n' nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5 | mnemonic nostr --secret-file - --script-type p2tr
exit=32
--- stdout
--- stderr
error: I/O error: No such file or directory (os error 2)
### O2
$ printf '%s\n' nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5 | mnemonic nostr --secret-stdin --script-type p2tr
exit=0
--- stdout
nostr key (secret)
  x-only:      7e7e9c42a91bfef19fa929e5fda1b72e0ebc1a4c1141673e2794234d86addf4e
  script-type: p2tr
  descriptor:  tr(7e7e9c42a91bfef19fa929e5fda1b72e0ebc1a4c1141673e2794234d86addf4e)#548pk2gr
  address:     bc1pvvymzaajnverlq90cqupmtwep2txzarvvwqfs4p8jfvkepqaws5scnww04
  wif:         Kzhcun32YwFnMsQGdJB5fyYTS84TmHb4hs4xQ6BL8ef94vvceGvP
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
warning: nothing here names a network and no --network was given: read as mainnet. For a signet, testnet or regtest wallet, rerun with --network signet, --network testnet or --network regtest.
### R3
$ printf '%s\n' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' | mnemonic silent-payment --network signet --secret-file -
exit=32
--- stdout
--- stderr
error: I/O error: No such file or directory (os error 2)
### O3
$ printf '%s\n' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' | mnemonic silent-payment --network signet --secret-stdin
exit=0
--- stdout
silent-payment (signet, account 0)
  address:      tsp1qqdpels3srq45dlezqvk20t3dlueftry6p5thc7msjm0s6jm3g84jzq5rxzzunfck6d45va2jcqxk429agt3e4klf3vzmcgp3zqthryhhqgnz4k3n
  scan_pubkey:  03439fc230182b46ff22032ca7ae2dff32958c9a0d177c7b7096df0d4b7141eb21
  spend_pubkey: 02833085c9a716d36b467552c00d6aa8bd42e39adbe98b05bc203110177192f702
  scan_path:    m/352'/1'/0'/1'/0
  spend_path:   m/352'/1'/0'/0'/0
  scan_priv:    38658693c017c46fd6b8bb94b8766c123cd5baf6026338305b6f59f82b36f9c0   (online / hot key)
  spend_priv:   9fd37137e760930c7208fa905e991c78c522689d237a220b2820c3ddb4c745a8   (COLD — full spending authority)
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
warning: This rehearsal used your real seeds. Everything it engraved or printed from them is as secret as your real kit: destroy it, do not discard it.
### R4
$ printf '%s\n' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' | mnemonic silent-payment --network signet --secret-file - --passphrase -
exit=32
--- stdout
--- stderr
error: I/O error: No such file or directory (os error 2)
### O4
$ printf '%s\n' 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about' | mnemonic silent-payment --network signet --secret-stdin --passphrase -
exit=2
--- stdout
--- stderr
error: silent-payment: --passphrase - cannot be combined with --secret-stdin or a --secret-file that is stdin (single stdin per invocation)
### R5
$ printf 'test-password\n' | mnemonic electrum-decrypt --ciphertext ABEiM0RVZneImaq7zN3u/zY0181f7qAY/NWiVQFLdHE= --decrypt-password-file -
exit=32
--- stdout
--- stderr
error: --decrypt-password-file: cannot read -: No such file or directory (os error 2)
### O5
$ printf 'test-password\n' | mnemonic electrum-decrypt --ciphertext ABEiM0RVZneImaq7zN3u/zY0181f7qAY/NWiVQFLdHE= --decrypt-password-stdin
exit=0
--- stdout
hello world
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
### R6
$ printf 'x\n' | mnemonic electrum-decrypt --ciphertext - --decrypt-password-file -
exit=32
--- stdout
--- stderr
error: --decrypt-password-file: cannot read -: No such file or directory (os error 2)
### O6
$ printf 'x\n' | mnemonic electrum-decrypt --ciphertext - --decrypt-password -
exit=64
--- stdout
--- stderr
error: --ciphertext=- and --decrypt-password - (or a --decrypt-password-file that is stdin) cannot both read from stdin
### R7
$ printf 'satoshi\n' | mnemonic import-wallet --blob "$TKFIX/wallet_import/electrum-bie1-storage-bip84.txt" --decrypt-password-file -
exit=32
--- stdout
--- stderr
error: --decrypt-password-file: cannot read -: No such file or directory (os error 2)
### O7
$ printf 'satoshi\n' | mnemonic import-wallet --blob "$TKFIX/wallet_import/electrum-bie1-storage-bip84.txt" --decrypt-password-stdin
exit=0
--- stdout
import-wallet: bundles=1
bundles[0].cosigners=1
bundles[0].network=mainnet
bundles[0].threshold=none
bundles[0].bsms_audit=none
bundles[0].entropy=none
bundles[0].source_metadata=none
bundles[0].cosigners[0].fingerprint=5436d724
cosigners[0].fingerprint=5436d724
cosigners=1
network=mainnet
threshold=none
--- stderr
notice: import-wallet: electrum: BIE1 user-password storage decrypted
note: stdout is watch-only — public keys only, cannot spend
### R8
$ mnemonic import-wallet --bsms-round1 - --json < "$TKFIX/bsms_round1/tv1-no-encryption-pubkey-signer1.bsms"
exit=64
--- stdout
--- stderr
error: --bsms-round1 -: stdin input deferred in v0.27.0; supply a file path (record index 0)
### O8
$ mnemonic import-wallet --bsms-round1 "$TKFIX/bsms_round1/tv1-no-encryption-pubkey-signer1.bsms" --json
exit=0
--- stdout
{"bsms_round1_verifications":[{"description":"Signer 1 key","failure_reason":null,"index":0,"signature_verified":true,"signer_pubkey":"026d15412460ba0d881c21837bb999233896085a9ed4e5445bd637c10e579768ba","token_hex":"00"}],"source_format":"bsms-round1"}
--- stderr
### R9
$ printf 'x\n' | mnemonic import-wallet --bsms-round1 - --bsms-round1 -
exit=64
--- stdout
--- stderr
error: --bsms-round1 and --bsms-round1 all read stdin; only one input can come from stdin per invocation
### R10
$ export PH='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'; printf "wpkh([73c5da0a/84'/1'/0']@0/<0;1>/*)\n" | mnemonic bundle --network signet --descriptor-file - --slot '@0.phrase=@env:PH' --json
exit=32
--- stdout
--- stderr
error: --descriptor-file -: No such file or directory (os error 2)
### O10
$ export PH='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'; printf "wpkh([73c5da0a/84'/1'/0']@0/<0;1>/*)\n" > d.txt; mnemonic bundle --network signet --descriptor-file d.txt --slot '@0.phrase=@env:PH' --json
exit=0
--- stdout
{"schema_version":"4","mode":"full","network":"signet","template":null,"descriptor":"wpkh([73c5da0a/84'/1'/0']@0/<0;1>/*)","account":0,"origin_path":"m/84'/1'/0'","origin_paths":null,"master_fingerprint":"73c5da0a","ms1":["ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f"],"mk1":["mk1qpg397pqqsq5gjlze9eutks2zvzrtp70pm6trteu3ssr0mjvzcsa5rf53k63zcmsnf3z6rfg8rw7dkzpn3glvvquvgpms6mzamgctgratycf","mk1qpg397pp3c8mu0myvvm7myaups8nhpplea7jtz09ajyyw48xgqsz02ysk3l6fyxg6m66tmvhzh70a"],"md1":["md1fkwsupqpqpm6j8pqqxqqks883w6pg25zpu3ssr0mjvzcsa5rf5sfn48qvmn2cutt","md1fkwsupqtd4z93hpxnz95xjswxaumvyr8z37ccpccsrhz8ql03lv04y7x3v7nh0ze","md1fkwsupq3rrxlke80qvpuacg07005jcne0v3pr4fejqyqn63y95qcngq49s9nrnck"],"multisig":null,"privacy_preserving":false}
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
warning: This rehearsal used your real seeds. Everything it engraved or printed from them is as secret as your real kit: destroy it, do not discard it.
### R11
$ export PH='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'; printf 'x\n' | mnemonic bundle --network signet --descriptor-file - --slot '@0.phrase=@env:PH' --passphrase -
exit=32
--- stdout
--- stderr
error: --descriptor-file -: No such file or directory (os error 2)
### O11
$ export PH='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'; printf 'x\n' | mnemonic bundle --network signet --descriptor-file /dev/stdin --slot '@0.phrase=@env:PH' --passphrase -
exit=64
--- stdout
--- stderr
error: --passphrase - and --descriptor-file /dev/stdin all read stdin; only one input can come from stdin per invocation
### R12
$ export PH='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'; printf "wpkh([73c5da0a/84'/1'/0']@0/<0;1>/*)\n" > d.txt; mnemonic bundle --network signet --descriptor-file d.txt --slot '@0.phrase=@env:PH' --json 2>/dev/null | mnemonic verify-bundle --network signet --scheme bip84 --slot '@0.phrase=@env:PH' --bundle-json -
exit=32
--- stdout
--- stderr
error: --bundle-json -: No such file or directory (os error 2)
### O12
$ export PH='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'; printf "wpkh([73c5da0a/84'/1'/0']@0/<0;1>/*)\n" > d.txt; mnemonic bundle --network signet --descriptor-file d.txt --slot '@0.phrase=@env:PH' --json 2>/dev/null > b.json; mnemonic verify-bundle --network signet --scheme bip84 --slot '@0.phrase=@env:PH' --bundle-json b.json
exit=0
--- stdout
ms1_decode: ok decoded successfully
ms1_entropy_match: ok ms1 byte-identical
mk1_decode: ok decoded successfully
mk1_xpub_match: ok xpub matches
mk1_fingerprint_match: ok fingerprint matches
mk1_path_match: ok path matches
md1_decode: ok decoded successfully
md1_wallet_policy: ok wallet-policy mode confirmed
md1_xpub_match: ok 65-byte xpub matches expected
md1_origin_match: ok all 1 key origins match expected
result: ok
--- stderr
### R13
$ export PH='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'; printf "wpkh([73c5da0a/84'/1'/0']@0/<0;1>/*)\n" > d.txt; mnemonic bundle --network signet --descriptor-file d.txt --slot '@0.phrase=@env:PH' --json 2>/dev/null > b.json; mnemonic verify-bundle --network signet --descriptor-file - --slot '@0.phrase=@env:PH' --bundle-json b.json < d.txt
exit=32
--- stdout
--- stderr
error: --descriptor-file -: No such file or directory (os error 2)
### O13
$ export PH='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'; printf "wpkh([73c5da0a/84'/1'/0']@0/<0;1>/*)\n" > d.txt; mnemonic bundle --network signet --descriptor-file d.txt --slot '@0.phrase=@env:PH' --json 2>/dev/null > b.json; mnemonic verify-bundle --network signet --descriptor-file d.txt --slot '@0.phrase=@env:PH' --bundle-json b.json
exit=0
--- stdout
ms1_decode: ok decoded successfully
ms1_entropy_match: ok ms1 byte-identical
mk1_decode: ok decoded successfully
mk1_xpub_match: ok xpub matches
mk1_fingerprint_match: ok fingerprint matches
mk1_path_match: ok path matches
md1_decode: ok decoded successfully
md1_wallet_policy: ok wallet-policy mode confirmed
md1_xpub_match: ok 65-byte xpub matches expected
md1_origin_match: ok all 1 key origins match expected
result: ok
--- stderr
### R14
$ printf 'x\n' | mnemonic verify-bundle --network signet --descriptor-file - --scheme bip84 --bundle-json -
exit=32
--- stdout
--- stderr
error: --bundle-json -: No such file or directory (os error 2)
### R15
$ export PH='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'; printf 'wpkh(@0/<0;1>/*)\n' | mnemonic xpub-search address-of-seed --from 'phrase=@env:PH' --descriptor-file - --target-address tb1q6rz28mcfaxtmd6v789l9rrlrusdprr9pqcpvkl --network signet
exit=32
--- stdout
--- stderr
error: --descriptor-file: No such file or directory (os error 2)
### O15
$ export PH='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'; printf 'wpkh(@0/<0;1>/*)\n' > ds.txt; mnemonic xpub-search address-of-seed --from 'phrase=@env:PH' --descriptor-file ds.txt --target-address tb1q6rz28mcfaxtmd6v789l9rrlrusdprr9pqcpvkl --network signet
exit=0
--- stdout
match: tb1q6rz28mcfaxtmd6v789l9rrlrusdprr9pqcpvkl
  path:        m/84'/1'/0'/0/0
  chain:       alternative 0 (step 0, external)      index: 0
  account:     0   (bip84, m/84'/1'/0')
  script type: p2wpkh
  slots:       @0 = seed 0 (73c5da0a)
to mint this wallet, run:
  mnemonic bundle --network signet --descriptor 'wpkh([73c5da0a/84h/1h/0h]@0/<0;1>/*)' --slot @0.phrase=@env:PH
searched: 6440 child keys on 161 paths, index window [0, 20); 1 wallet(s) match
--- stderr
estimate: 161 candidate(s), 6440 script(s) over index window [0, 20); 161 account key derivation(s) and a child-key cache of 6440 keys, estimated 0.0 s to derive; memory estimated 1 MB (ceiling 6144 MB)
scan estimate: 161 candidate(s), 6440 script(s) over 2 alternative(s) and index window [0, 20); 1 slot order(s); child-key cache 6440 keys (207 KB); estimated 0.0 s on 24 thread(s)
### R16
$ export PH='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'; printf 'decoy1\nsatoshi\n' | mnemonic xpub-search passphrase-of-xpub --phrase @env:PH --passphrase-candidates-file - --target-xpub xpub6CvHDtn5otAu9fjb7mPpbfizn2A31pQkwLsogfkHaMfsnoGVCwRidN6rZryTBE6G8b6MF152XgJSKiEBpgt3Jx7udU43auRCHB1hvJTRuBu
exit=32
--- stdout
--- stderr
note: passphrase verification searches the standard BIP-44/49/84/86 + BIP-48 templates × account range; if the wallet uses a non-standard path, supply --add-path or use `xpub-search path-of-xpub` to find the path first.
note: - holds candidate passphrases — treat as sensitive
error: --passphrase-candidates-file -: No such file or directory (os error 2)
### O16
$ export PH='abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'; printf 'decoy1\nsatoshi\n' > c.txt; mnemonic xpub-search passphrase-of-xpub --phrase @env:PH --passphrase-candidates-file c.txt --target-xpub xpub6CvHDtn5otAu9fjb7mPpbfizn2A31pQkwLsogfkHaMfsnoGVCwRidN6rZryTBE6G8b6MF152XgJSKiEBpgt3Jx7udU43auRCHB1hvJTRuBu
exit=0
--- stdout
match: candidate on line 2 derives the target xpub at m/84'/0'/0' (template=bip84, account=0)
target-xpub: xpub6CvHDtn5otAu9fjb7mPpbfizn2A31pQkwLsogfkHaMfsnoGVCwRidN6rZryTBE6G8b6MF152XgJSKiEBpgt3Jx7udU43auRCHB1hvJTRuBu
searched: 161 candidate paths per passphrase
--- stderr
note: passphrase verification searches the standard BIP-44/49/84/86 + BIP-48 templates × account range; if the wallet uses a non-standard path, supply --add-path or use `xpub-search path-of-xpub` to find the path first.
note: c.txt holds candidate passphrases — treat as sensitive
### R17
$ printf 'x\n' | mnemonic xpub-search passphrase-of-xpub --phrase-stdin --passphrase-candidates-file - --target-xpub xpub6CvHDtn5otAu9fjb7mPpbfizn2A31pQkwLsogfkHaMfsnoGVCwRidN6rZryTBE6G8b6MF152XgJSKiEBpgt3Jx7udU43auRCHB1hvJTRuBu
exit=2
--- stdout
--- stderr
note: passphrase verification searches the standard BIP-44/49/84/86 + BIP-48 templates × account range; if the wallet uses a non-standard path, supply --add-path or use `xpub-search path-of-xpub` to find the path first.
error: BIP-39 word count 1 invalid (must be 12, 15, 18, 21, or 24)
### O17
$ printf 'x\n' | mnemonic xpub-search passphrase-of-xpub --phrase-stdin --passphrase-candidates-file /dev/stdin --target-xpub xpub6CvHDtn5otAu9fjb7mPpbfizn2A31pQkwLsogfkHaMfsnoGVCwRidN6rZryTBE6G8b6MF152XgJSKiEBpgt3Jx7udU43auRCHB1hvJTRuBu
exit=64
--- stdout
--- stderr
note: passphrase verification searches the standard BIP-44/49/84/86 + BIP-48 templates × account range; if the wallet uses a non-standard path, supply --add-path or use `xpub-search path-of-xpub` to find the path first.
error: --phrase-stdin/--ms1-stdin and --passphrase-candidates-file /dev/stdin all read stdin; only one input can come from stdin per invocation
### R18
$ printf '%s\n' ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f | mnemonic repair --in -
exit=32
--- stdout
--- stderr
error: repair: cannot read --in -: No such file or directory (os error 2)
### O18
$ printf '%s\n' ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f | mnemonic repair -
exit=0
--- stdout
ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
### R19
$ printf '%s\n' ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f | mnemonic repair --in - -
exit=32
--- stdout
--- stderr
error: repair: cannot read --in -: No such file or directory (os error 2)
### O19
$ printf '%s\n' ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f | mnemonic repair - -
exit=64
--- stdout
--- stderr
error: repair: `-` was given twice; stdin can be read once. Give `-` once.
### R20
$ mnemonic repair --in - < /dev/null
exit=32
--- stdout
--- stderr
error: repair: cannot read --in -: No such file or directory (os error 2)
### O20
$ mnemonic repair - < /dev/null
exit=2
--- stdout
--- stderr
error: repair: no strings were read (the input held no non-blank line)
### R21
$ printf '%s\n' ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f > ./-; mnemonic repair --in ./-
exit=0
--- stdout
ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
### R22
$ printf '%s\n' ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f | mnemonic inspect -
exit=2
--- stdout
--- stderr
error: argument 2 (1 character) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1); the value is not shown
### O22
$ printf '%s\n' ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f | mnemonic inspect --ms1 -
exit=0
--- stdout
kind: ms1
tag: entr
payload_kind: Entr
byte_length: 16
bit_strength: 128
entropy_hex: <suppressed; pass --reveal-secret to print>
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
### R23
$ printf '%s\n' ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f | mnemonic inspect - -
exit=2
--- stdout
--- stderr
error: argument 2 (1 character) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1); the value is not shown
### R24
$ printf '%s\n' ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f | mnemonic inspect - --mk1 -
exit=2
--- stdout
--- stderr
error: argument 2 (1 character) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1); the value is not shown
### R25
$ mnemonic inspect - < /dev/null
exit=2
--- stdout
--- stderr
error: argument 2 (1 character) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1); the value is not shown
### R26
$ printf '%s\n' nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5 > ./-; mnemonic nostr --secret-file ./- --script-type p2tr
exit=0
--- stdout
nostr key (secret)
  x-only:      7e7e9c42a91bfef19fa929e5fda1b72e0ebc1a4c1141673e2794234d86addf4e
  script-type: p2tr
  descriptor:  tr(7e7e9c42a91bfef19fa929e5fda1b72e0ebc1a4c1141673e2794234d86addf4e)#548pk2gr
  address:     bc1pvvymzaajnverlq90cqupmtwep2txzarvvwqfs4p8jfvkepqaws5scnww04
  wif:         Kzhcun32YwFnMsQGdJB5fyYTS84TmHb4hs4xQ6BL8ef94vvceGvP
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
warning: nothing here names a network and no --network was given: read as mainnet. For a signet, testnet or regtest wallet, rerun with --network signet, --network testnet or --network regtest.
### R27
$ printf 'zzz\n' | mnemonic inspect -
exit=2
--- stdout
--- stderr
error: argument 2 (1 character) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1); the value is not shown
### O27
$ printf 'zzz\n' | mnemonic repair -
exit=2
--- stdout
--- stderr
error: line 1 of stdin (3 characters) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1); the value is not shown
### R28
$ printf 'x\n' | mnemonic import-wallet --blob - --decrypt-password-file -
exit=2
--- stdout
--- stderr
notice: import-wallet: no BIE1 storage-encrypted wallet detected; --decrypt-password* ignored
error: import-wallet: could not detect format; supply --format <bitcoin-core|bsms|coldcard|coldcard-multisig|electrum|jade|sparrow|specter>
### O28
$ printf 'x\n' | mnemonic import-wallet --blob - --decrypt-password-file /dev/stdin
exit=64
--- stdout
--- stderr
error: --blob=- and --decrypt-password-file /dev/stdin cannot both read from stdin
### R29
$ printf 'x\n' | mnemonic xpub-search address-of-seed --phrase-stdin --descriptor-file - --target-address tb1q6rz28mcfaxtmd6v789l9rrlrusdprr9pqcpvkl --network signet
exit=32
--- stdout
--- stderr
error: --descriptor-file: No such file or directory (os error 2)
### O29
$ printf 'x\n' | mnemonic xpub-search address-of-seed --phrase-stdin --descriptor-file /dev/stdin --target-address tb1q6rz28mcfaxtmd6v789l9rrlrusdprr9pqcpvkl --network signet
exit=64
--- stdout
--- stderr
error: --phrase-stdin/--ms1-stdin and --descriptor-file /dev/stdin all read stdin; only one input can come from stdin per invocation
### R30
$ printf '%s\n' ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f | mnemonic repair --ms1 --in -
exit=32
--- stdout
--- stderr
error: repair: cannot read --in -: No such file or directory (os error 2)
### O30
$ printf '%s\n' ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f > m.txt; mnemonic repair --ms1 --in m.txt
exit=0
--- stdout
ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f
--- stderr
warning: stdout carries private key material (can spend) — redirect or encrypt (e.g. '> file.txt' or '| age -e ...')
### R31
$ set -o pipefail; printf '%s\n' mt1p9h8jqq9qqqqgqqqqqqqyqherdfykhhpey6z2cvafak8804qd7g0dl6v8ex9wr2cvky023skwkeud2229sax mt1p9h8jqq9qqphgdqqqqqqqq0mllllupyqj6vqqqqqqqqzcqpfsw7ph2rt5w54kt768636cls8zxg0najlzunp mt1p9h8jqq9qqzj8yqpnzw4vl2rwffqyqqqqqkqq282yyhc2vavd20hvk94pz39hts3u5s9a0qd8pwskxfl7ju5 mt1p9h8jqq9qqrqfrnq3qzyp77h37cnxzvwutegzmzy5zrrrfvrpykdfsckvk03dcq6rcjtvlsfcglv7zx43yaz mt1p9h8jqq9qqylgpzqmhcwhuupdvnrc82rncvzzdahpgjsdwgu52jd7vmxsve9x3w5ujeqyssuvddxvwqze4ve mt1p9h8jqq9qq9qdcc7h75twfxyf340c4sgqzhfdq6xtgt7zhxngpwa049l0z59l6jqcqqqqqq5k5y2ye5nv8yf | mnemonic repair --mt1 --in - | cat
exit=32
--- stdout
--- stderr
mnemonic repair: REFUSED — §1.1e, cannot read -

  The file could not be opened: No such file or directory (os error
  2).
### O31
$ set -o pipefail; printf '%s\n' mt1p9h8jqq9qqqqgqqqqqqqyqherdfykhhpey6z2cvafak8804qd7g0dl6v8ex9wr2cvky023skwkeud2229sax mt1p9h8jqq9qqphgdqqqqqqqq0mllllupyqj6vqqqqqqqqzcqpfsw7ph2rt5w54kt768636cls8zxg0najlzunp mt1p9h8jqq9qqzj8yqpnzw4vl2rwffqyqqqqqkqq282yyhc2vavd20hvk94pz39hts3u5s9a0qd8pwskxfl7ju5 mt1p9h8jqq9qqrqfrnq3qzyp77h37cnxzvwutegzmzy5zrrrfvrpykdfsckvk03dcq6rcjtvlsfcglv7zx43yaz mt1p9h8jqq9qqylgpzqmhcwhuupdvnrc82rncvzzdahpgjsdwgu52jd7vmxsve9x3w5ujeqyssuvddxvwqze4ve mt1p9h8jqq9qq9qdcc7h75twfxyf340c4sgqzhfdq6xtgt7zhxngpwa049l0z59l6jqcqqqqqq5k5y2ye5nv8yf | mnemonic repair --mt1 | cat
exit=0
--- stdout
mt1p9h8jqq9qqqqgqqqqqqqyqherdfykhhpey6z2cvafak8804qd7g0dl6v8ex9wr2cvky023skwkeud2229sax
mt1p9h8jqq9qqphgdqqqqqqqq0mllllupyqj6vqqqqqqqqzcqpfsw7ph2rt5w54kt768636cls8zxg0najlzunp
mt1p9h8jqq9qqzj8yqpnzw4vl2rwffqyqqqqqkqq282yyhc2vavd20hvk94pz39hts3u5s9a0qd8pwskxfl7ju5
mt1p9h8jqq9qqrqfrnq3qzyp77h37cnxzvwutegzmzy5zrrrfvrpykdfsckvk03dcq6rcjtvlsfcglv7zx43yaz
mt1p9h8jqq9qqylgpzqmhcwhuupdvnrc82rncvzzdahpgjsdwgu52jd7vmxsve9x3w5ujeqyssuvddxvwqze4ve
mt1p9h8jqq9qq9qdcc7h75twfxyf340c4sgqzhfdq6xtgt7zhxngpwa049l0z59l6jqcqqqqqq5k5y2ye5nv8yf
--- stderr
mnemonic repair: no correction applied — 6 chunks, set 0x2dcf2, transaction re-derives its id.

WARNING: the strings just left this terminal — and they are BEARER, exactly like the plate.

  stdout is not a terminal, so the strings went somewhere that keeps
  them — a file, a pipe, or another program. mt did not choose that
  file's mode; `--out <FILE>` is the channel where it does. Wherever
  that is, anyone who reads it can broadcast this transaction: it is
  the engraving, in a form that copies itself.
  
  If it landed in a FILE, keep it with the damaged plates: it is the
  record of what mt corrected. Destroy it only once the plates are
### R32
$ mnemonic import-wallet --bsms-round1 - < /dev/null
exit=64
--- stdout
--- stderr
error: --bsms-round1 -: stdin input deferred in v0.27.0; supply a file path (record index 0)
### O32
$ : > e.bsms; mnemonic import-wallet --bsms-round1 e.bsms
exit=2
--- stdout
--- stderr
error: import-wallet: --bsms-round1: BIP-129 Round-1 record malformed: expected 5 lines (version / hex-TOKEN / KEY / description / SIG), got 0
### R33
$ printf '%s\n' mt1p9h8jqq9qqqqgqqqqqqqyqherdfykhhpey6z2cvafak8804qd7g0dl6v8ex9wr2cvky023skwkeud2229sax ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f | mnemonic inspect -
exit=2
--- stdout
--- stderr
error: argument 2 (1 character) does not begin with a recognized HRP prefix (expected one of: ms1, mk1, md1); the value is not shown
```
