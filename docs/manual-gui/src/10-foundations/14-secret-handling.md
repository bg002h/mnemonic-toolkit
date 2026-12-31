# Secret handling

`mnemonic-gui` treats every flag marked `secret: true` in the GUI's
schema as catastrophic-on-leak material. As of v1.0 the
schema-`secret: true` set covers the following classes:

- **BIP-39 phrases**\index{BIP-39} — `ms --phrase`; the canonical
  12/24-word mnemonic.
- **Raw entropy bytes** — `ms --hex`; the underlying entropy in hex.
- **`ms1` strings**\index{ms1} — `mnemonic <subcommand> --ms1`; the
  bech32-style encoding of the entropy plus a checksum.
- **BIP-39 passphrases**\index{passphrase} — `mnemonic <subcommand>
  --passphrase`; the optional 25th-word extension to a phrase.
- **BIP-38 passphrases** — `mnemonic <subcommand> --bip38-passphrase`;
  a distinct cryptographic passphrase used by BIP-38-encrypted
  minikey paths.
- **SLIP-39 passphrases** — `mnemonic slip39 split/combine
  --passphrase`; mechanically distinct from the BIP-39 passphrase
  even though the flag name is shared (different subcommand
  context).
- **SLIP-39 share phrases** — `mnemonic slip39 combine --share`;
  the per-share secret material itself.

Public material (`mk1`, `md1`, fingerprints, paths, xpubs, derivation
templates) is **NOT** secret-class and does NOT trigger the
run-confirm modal or any of the other defenses below. The
`?` help-icon button still attaches to those flags (per the §1.6
Option C affordance contract), but the runtime treats them as
ordinary text.

The schema is the type-level single source of truth: anything marked
`secret: true` in `mnemonic-gui/src/schema/*.rs` flows through the
`SecretLineEdit` widget, never persists, and triggers run-confirm.
Anything `secret: false` does not. Anyone who reads a secret-class
value can reconstruct your full wallet and spend your funds. The GUI's
secret-handling model has four independent defenses, each addressing
a different leak vector.

## Defense 1 — type-level never-persist invariant

Secret-class form fields live in `FormState.secret_widgets`, a map
that is `#[serde(skip)]` at the type level. This means:

- Save form state to disk → secret fields are skipped, even if you
  asked for them to be persisted.
- Load form state from disk → secret fields default-construct to
  empty.

This is a *compile-time* guarantee: serde's codegen cannot serialize
or deserialize a `#[serde(skip)]` field. The persistence layer cannot
accidentally leak a secret because the type system forbids it. The
test suite (`tests/persistence.rs::cell_2_never_persist_audit_strips_all_secret_flags`)
empirically verifies this against the schema's `secret: true` flags.

:::primer
Type-level invariants are stronger than runtime checks. Even if a
future code path mistakenly tries to serialise the secret widget,
the compiler will refuse — and the schema's `secret: true` boolean
is the single source of truth for what counts as a secret.
:::

## Defense 2 — run-confirm modal

Before a subprocess fires for any form containing a secret-class
flag, a modal pops up showing the assembled argv as it will be
passed to the subprocess. The modal has two buttons: **Run**
(confirm) and **Cancel** (abort). The modal title is
"Confirm secret-bearing run" and it is centered. There is no
Escape-key affordance: you must click **Run** or **Cancel**
explicitly to dismiss the modal. This is intentional under the
security-relevant-modal threat model — an accidental Escape that
fires a secret-bearing run would be a worse UX failure mode than
requiring a deliberate click. This guards against:

- Muscle-memory clicks on a pre-populated form.
- Forms reloaded from disk that you'd forgotten contained a secret.
- Unintentional invocations from a stuck **Run** button.

What the modal shows depends on how the secret travels (see
[Secret channels](#secret-channels) below). On Linux no secret is on
the command line at all: the modal's argv carries only a private
reference such as `phrase=-`, `phrase=@fd:3` or
`--passphrase-stdin`, its first line reads *"This invocation sends
these secrets privately to mnemonic:"*, and a **Secrets:** list names
each secret and its channel. On macOS and Windows no secret goes on
the command line either, so there is no modal of this kind: every
secret field is disabled (see
[On macOS and Windows](#secret-channels-other-os)).

**Residual exposure.** The flag NAMES stay visible (`--passphrase`,
`--slot @N.phrase=`), so anything that can read the screen can tell a
secret-bearing run is in progress. The secret never reaches the
child's command line, so another user's `ps` does not show it: on
Linux it reaches the child through its standard input, a descriptor of
its own, or (the last resort) its environment. In every case the secret is
still in the GUI's memory until the on-exit zeroize sweep runs (see
Defense 3).

### The CLI refuses secrets on argv and the GUI never opts in {#secret-argv-opt-in}

The `mnemonic` and `ms` CLIs **refuse** a secret on the command line
— before parsing, reading or writing anything — unless the invocation
carries `--allow-argv-secret`. In a shell that refusal is exactly
right: the shell has already written the line to its history.

The GUI never needs the flag and never adds it, on any OS, because no
secret goes on the command line (before v0.68.0 an interim path added it
on macOS and Windows; that path is gone). The **Copy command** buttons
never include it either (see
[What you see](#secret-channels-what-you-see)). The `mt` and `me`
flag pages list `--allow-argv-secret` as a CLI flag the form never
shows.

**General hygiene (no longer load-bearing).** With the modal redaction
in place, running secret-bearing flows on a cold / airgapped machine is
operational hygiene rather than the security model's load-bearing
element — but it is still good practice, because it bounds the blast
radius if any *other* secret surface (process memory, swap, a
screenshot of a non-redacted field) is captured. A machine whose
network connection is physically disabled or non-existent removes the
on-screen-to-network exfiltration path entirely. Two cold-node
patterns, if you choose to adopt one:

- A dedicated offline machine that never connects to the internet,
  with Bitcoin block updates delivered via sneakernet using
  `bitcoind`'s `loadblock` startup option (download `blk*.dat` files
  on a hot machine; transfer via removable media; load them on the
  cold node).
- A node that receives Bitcoin block updates one-way via a
  Blockstream Satellite receiver (the satellite link is
  receive-only at the radio layer; the node itself never speaks to
  the internet).

## Defense 3 — on-exit zeroize sweep

When the GUI window closes (either by normal close or by Ctrl-C /
SIGTERM), the `on_exit` hook runs `secrets::zeroize_form_state` over
every per-form state in memory. This explicitly overwrites the
secret-widget buffers with zeros before the process exits. The
sweep is *best-effort*: it cannot reach buffers that the OS has
already swapped out to disk, and it cannot reach buffers in the
heap allocator's free list that haven't been reused yet.

For stronger guarantees against swap-out, the host OS should run
the GUI under a `mlock`-aware shim or with `vm.swappiness=0`. The
GUI itself does not call `mlock` on its secret buffers today
(FOLLOWUP `gui-mlock-secret-buffers`). At start the GUI also sets
`RLIMIT_CORE` to 0 (and `PR_SET_DUMPABLE` to 0 on Linux, the Windows
Error Reporting no-heap flag on Windows), so a crash leaves no heap dump;
if that fails it only warns. The undo history of every secret field
is scrubbed on every frame.

## Defense 4 — OS-snapshot occlusion

On macOS, the GUI sets the window's `NSWindowSharingType` to
`None` so screen-recording APIs and the OS-level Mission Control
preview cannot capture the window's contents. On Windows, it sets
`WDA_EXCLUDEFROMCAPTURE` for the same effect on `BitBlt` / DXGI
capture. On Linux, **no equivalent compositor API exists at v0.3**;
the FOLLOWUP `gui-os-snapshot-secret-occlusion` tracks this gap.

It is a best effort: macOS 15.4 and later are reported to ignore it (see
[the macOS chapter](#installing-on-macos)). Where the system honours it, this
defense protects against:

- A screen-recording tool running in the background.
- A screenshot taken at the OS level (e.g., `cmd-shift-3` on macOS).
- The OS-rendered window thumbnail in Mission Control / Alt-Tab.

It does **not** protect against:

- A screenshot tool that uses a screen-grab API your platform's
  capture-protection doesn't cover (rare, but possible — research
  what your OS exposes).
- Anyone with a camera looking at your monitor.

## Secret channels — how a secret reaches the CLI {#secret-channels}

A form's secret — a phrase, an `ms1` card, a passphrase, a share, a
hashlock phrase — has to reach the CLI somehow. The command line is
the one place it must not go: other users' `ps`, `/proc` and crash
reports can read it. Since mnemonic-gui v0.63.0 the GUI chooses a
**private channel** for every secret on Linux, and never falls back
to the command line: if it cannot send a secret privately, it refuses
to run. Since v0.68.0 the same holds on every OS: off Linux there is no
private channel, so every secret field of every tab is disabled (see
[On macOS and Windows](#secret-channels-other-os)).

### On Linux: every secret goes privately {#secret-channels-linux}

For each secret the GUI picks one of three channels, using only the
ones measured to deliver the exact bytes to that input of the pinned
CLI. It tries them in this order:

- **Standard input.** One secret per run can go on stdin, through the
  input's own switch (`--passphrase-stdin`, `--hashlock-phrase-stdin`)
  or a `-` in its place (`--hex -`, `phrase=-`, a positional `-`). The
  GUI adds the line ending the CLI strips, so the CLI receives the
  exact value. An input that can only use stdin gets it first (two such
  inputs in one run are refused); otherwise the first input, in
  argument order, with its own `--…-stdin` switch; otherwise the first
  remaining secret whose input takes `-`.
- **A descriptor of its own.** For a secret that cannot have stdin (it
  is taken), a file descriptor the child inherits. `mnemonic` takes it as
  `@fd:3` in the place of the value: `--from phrase=@fd:3`,
  `--slot @0.phrase=@fd:3`. Another CLI takes it as a path (for
  example `--in /dev/fd/3`). The payload is written and closed before
  the child starts; it is limited to 4096 bytes.
- **Its own environment variable**, the fallback. The GUI puts the value
  in a variable of the child process, `MNEMONIC_GUI_S0`,
  `MNEMONIC_GUI_S1`, …, and passes the CLI's own reference to it:
  `--passphrase @env:MNEMONIC_GUI_S1`. Only `ms derive` from a phrase or a
  hex value with a passphrase still needs it.
  Before spawning it removes every `MNEMONIC_GUI_*` variable it
  inherited, so only its own are set. A run with several secrets thus
  has one on stdin and the rest on descriptors or in variables; if no channel
  is left for one of them, the run is refused.

The command line then carries only these references. For example,
`restore` with a typed phrase and passphrase runs as

```text
mnemonic restore --from 'phrase=@fd:3' --format bitcoin-core --scheme bip84 --network mainnet --language english --passphrase-stdin
```

with no `--allow-argv-secret` and no CLI warning about argv.

### `-` and `@env:VAR` in a secret field {#secret-channels-typed-sentinels}

On the command line, `-` means "read it from stdin" and `@env:VAR`
means "read it from the environment variable `VAR`". In a GUI secret
field these spellings keep their meaning, and the GUI **never sends
the characters themselves as your secret**, on any OS:

- **`@env:VAR`** — the GUI reads `VAR` from **its own** environment
  when you click **Run** (so export it before you start the GUI), and
  sends the value over the private channel as if you had typed it. The
  value never appears on screen; the Preview says where it came from,
  as `(value of $VAR)`. `VAR` must match `[A-Z_][A-Z0-9_]*`, must be
  set, and must not be empty.
- **`-`** — refused. The GUI has no standard input of its own to
  forward, so there is nothing to read. Type the value, or use
  `@env:VAR`.

A consequence: a secret that is literally `-`, or that starts with
`@env` or `@fd:`, cannot be entered in the GUI at all (see the lookalike rule
below). Nobody should choose such a passphrase.

### Refusals {#secret-channels-refusals}

When a secret cannot be sent safely, **Run** is disabled, the form
shows *"Run refused — `<code>`: `<field>`: `<reason>`"*, both Copy
buttons are disabled with the same reason as their tooltip, and
nothing is sent anywhere. The first eight rows below were reproduced by typing
the value into `restore --passphrase` in the GUI; the last five come from
the GUI's source and its own tests:

| You typed | Refusal code | The form says |
|---|---|---|
| `-` | `C1-dash` | the GUI has no stdin of its own to forward; type the value, or use @env:VAR |
| `@env:VAR`, `VAR` not set | `C1-env-unset` | `$VAR` is not set in the GUI's environment |
| `@env:VAR`, `VAR` empty | `C1-env-empty` | `$VAR` is empty (after the CLI's @env: rule) |
| `@env:my_var` (not `[A-Z_][A-Z0-9_]*`) | `C1-bad-name` | `"my_var" is not a valid name ([A-Z_][A-Z0-9_]*)` |
| `@env:MNEMONIC_GUI_S0` | `C1-reserved-name` | MNEMONIC_GUI_* names are the GUI's own |
| a value that reads like `-`, `@env…` or `@fd:…` after normalizing: ` - `, `@ENV:X`, `@environment`, a zero-width space before `-`, a full-width hyphen-minus (U+FF0D), or a variable holding `@env:OTHER` | `value-looks-like-a-channel` | after trimming and case-folding this value reads like `-`, `@env…` or `@fd:…`, which a CLI may treat as a channel; nobody wants that as a secret |
| a value ending in CR or LF: typed, or read from a variable that still ends in one after the CLI's `@env:` rule (see below) | `value-ends-in-newline` | the value ends in a newline or CR (check how the variable was set); CLIs differ in how many they strip, so the GUI does not send it |
| a value containing a NUL byte | `nul-in-value` | the value contains a NUL byte |
| any secret, on macOS or Windows | `secret-field-linux-only` | secret input over a private channel is Linux-only in this release; on this system, give the file in `<flag>` instead (or: use the CLI directly) |
| text in the `mt`/`me` stdin field, on macOS or Windows | `stdin-field-linux-only` | secret input over a private channel is Linux-only in this release; on this system, give the file in --in instead |
| a private key or `ms1` card in a public-only field | `private-key-in-public-field` | this field takes public values only; it holds a private key or an ms1 card, which would go to the CLI on its command line (and the CLI refuses it). Remove it |
| text that does not parse as its public type in a public node or slot row | `invalid-public-input` | the input does not parse as the selected public node type (or: public slot type) |
| 12 to 24 words from one BIP-39 list in a public text field | `invalid-public-input` | this looks like seed words; a public field never takes a seed, and this value is not run, copied or saved: clear the field |
| more secrets than channels (stdin taken, no descriptor or environment route) | `no-channel-left` | stdin already used and no env/fd channel |

The **lookalike rule** normalizes the value first (Unicode NFKC,
control and invisible format characters removed, surrounding
whitespace stripped, case folded) and refuses it if the result is `-`
or starts with `@env` or `@fd:`. It applies to typed values and to values read
from `@env:VAR` alike, so a variable can never smuggle a channel
spelling to the CLI. A value that merely *starts* with `-` (such as
`-lead`) is not a lookalike and goes privately on Linux.

A value read from `@env:VAR` is first given the same treatment the
CLI's own `@env:VAR` would give it on that input. For passphrase and
password inputs (`--passphrase`, `--bip38-passphrase`,
`--decrypt-password`) that strips **one** trailing newline, so a
variable set from a file with one newline works; a variable holding
`hunter2` and two newlines is refused. Seed, share and card inputs are
taken verbatim, so a variable ending in a newline is refused there.

The `@env:MNEMONIC_GUI_…` refusal applies in **every** field, public
ones included, because those names belong to the GUI's own channels.
So does the refusal of `@fd:` with a number after it: the only
descriptors that the child has are the GUI's.

### What you see: Preview, the dialog, and Copy {#secret-channels-what-you-see}

- **Preview.** The `Preview:` line shows the command line as it will
  run — with references, not secrets — and under it one line per
  secret: the field, its channel, and where the value came from.

  ```text
  Preview: mnemonic restore --from 'phrase=@fd:3' … --passphrase-stdin
    --from phrase= ← socket fd via `@fd:3` + '\r\n' (typed)
    --passphrase ← stdin via --passphrase-stdin + '\r\n' (value of $MY_PW)
  ```

  `(typed)` means you typed the value; `(value of $MY_PW)` means the
  GUI read it from `$MY_PW`. `+ '\r\n'` is the line ending the GUI
  appends for the CLI to strip.
- **The confirm dialog.** Its first line reads *"This invocation sends
  these secrets privately to mnemonic:"*. It lists the command line
  (references only) and, under **Secrets:**, the same per-secret lines
  as the Preview. **Run** and **Cancel** work as described under
  Defense 2.
- **Copy command.** The copied text never contains a secret value and
  never contains `--allow-argv-secret`. It is built from the Linux
  plan on **every** OS, with one comment line per secret telling you
  how to supply it in your shell. It starts with one more comment
  line naming the CLI version it needs (`REM` instead of `#` in the
  Windows copy), because an older CLI can read a reference as the
  secret itself:

  ```text
  # Needs mnemonic <pinned version> or newer: an older mnemonic can take an @env:/stdin reference below literally as the secret.
  ```

  and then:

  ```text
  # --from phrase=: IFS= read -rs MNEMONIC_GUI_S0; export MNEMONIC_GUI_S0   (fish: read -s -x --delimiter \n MNEMONIC_GUI_S0)
  # stdin (--passphrase): type it, then Enter, then Ctrl-D
  mnemonic restore --from 'phrase=@env:MNEMONIC_GUI_S0' … --passphrase-stdin
  ```

  A secret you supplied as `@env:MY_PW` is copied as your own
  reference instead. Where the CLI itself reads `@env:` for that input
  (every passphrase), that is `--passphrase @env:MY_PW` with the
  comment `# --passphrase: read by the CLI from $MY_PW`; otherwise the
  value is piped, for example `# --phrase: stdin from $MY_SEED` and
  `printf '%s\r\n' "$MY_SEED" | mnemonic xpub-search path-of-xpub
  --phrase-stdin …`. A file-bound
  secret becomes `--in <FILE>` with a comment naming what the file
  must hold. Copy is **disabled** when the plan is refused (the tooltip
  is the refusal), when a typed value that would go through an
  environment variable spans several lines (*"this value spans lines;
  use Run, or paste it into the command's own stdin prompt"*), and, for
  **Copy command (Windows)** only, when a secret needs stdin (*"needs a
  pipe; use the POSIX copy"*).

  **The one exception** is not a secret field: a private extended key
  (`xprv…`) or an `ms1` card pasted into a field that takes public
  values only (see [Private keys in public fields](#secret-private-key-public)).
  **Run** refuses it. The Copy buttons still build a command for it,
  because md reads those fields only from the command line and the key
  would sit in the copied text; the buttons then read
  *"Copy command (POSIX) — reveals secret"* and *"Copy command
  (Windows) — reveals secret"*.

  A dedicated stdin toggle gets first choice. For remaining fields the
  Windows copy tries an environment variable before stdin or a pipe.
  Run tries stdin, then a descriptor, then the environment. The POSIX copy
  does too, but it never has `@fd:`: that descriptor is the GUI's own, so
  the copy names a variable there.

### Private keys in public fields {#secret-private-key-public}

A field that takes public values only must not receive a private key.
If one of these holds a private key (an `xprv…`/`tprv…`-style extended
key, or a WIF by its shape) or an `ms1` card, **Run** is disabled with *"Run refused — `private-key-in-public-field`:
`<tool> <field>`: this field takes public values only; it holds a private
key or an ms1 card, which would go to the CLI on its command line (and
the CLI refuses it). Remove it"*, and nothing is sent:

- `mnemonic xpub-search`: `address-of-seed` `--descriptor`, `--cosigner`,
  `--target-address`, `--add-path` and `--descriptor-from`;
  `account-of-descriptor` `--descriptor`; `address-of-xpub` `--xpub`;
  `path-of-xpub` and `passphrase-of-xpub` `--target-xpub`;
- `md`: [`md descriptor --key`](#md-descriptor-key),
  [`md shape-key --descriptor`](#md-shape-key-descriptor) and the
  [`md decompose`](#md-decompose) positional.

The field shows the key as typed and never saves it. Before v0.68.0
the md fields asked you to confirm and then ran with the key on the
command line; that path is gone.

A phrase typed under a **public** label is refused too. In a
`mnemonic --from` value or a slot row whose label is public (`xpub=`,
`fingerprint=`, `path=`, `mk1=`, `address=`), text that does not parse as
that public type is refused at Run and Copy with `invalid-public-input`
(*"the input does not parse as the selected public node type"*, or
*"… public slot type"*); the refusal names the field, never the text.
An `@env:NAME` reference still passes.
A label in another case or with spaces (`XPUB=`, `xpub =`) is refused the same way; the toolkit refuses those spellings too.
Such a phrase is not saved to `state.json` either: a slot row or node
composite keeps a typed value only while its label is a secret one,
the editor state of a removed slot row no longer shifts onto the next
row, and drafts saved by an older GUI are scrubbed when loaded. A draft this GUI
cannot read is not loaded, scrubbed or renamed: it stays where it is, and draft
saving stays off until you delete or move it and restart mnemonic-gui; a line at
the top of the window names the file.

### On macOS and Windows: secret fields are disabled {#secret-channels-other-os}

Private channels are switched on per OS, and only for an OS whose
continuous-integration job runs the GUI's real-binary channel tests.
Today that is Linux only. Since v0.68.0 the GUI never puts a secret on a
child's command line, on any OS (before it, macOS and Windows used an
interim path with `--allow-argv-secret`; it is gone). So on macOS and
Windows:

- **every secret field of every tab is disabled**, with its
  **Load from file…** button, and a line beside it reads *"secret input
  over a private channel is Linux-only in this release; on this system,
  give the file in `<flag>` instead"* when the field has a sibling file
  flag (`--in`, `--secret-file`, `--decrypt-password-file`), or *"… use the CLI
  directly"* when it has none;
- the `mt` and `me` stdin field is disabled with the same line, naming
  `--in`;
- a run that still carries a secret is refused: `secret-field-linux-only`
  (any secret field) or `stdin-field-linux-only` (the stdin field);
- **public forms still run**: a form with no secret in it works as on
  Linux, and so do the file flags the line points to;
- a few fields cannot be disabled before you type, because whether they are secret depends on what is typed: a node value (`--from phrase=…`) and a private key pasted into a public field. A secret node value typed there is refused at **Run** with `secret-field-linux-only`; a private key in a public field is refused with `private-key-in-public-field` (see [Private keys in public fields](#secret-private-key-public)).

The two **Copy command** buttons still work and behave the same on
every OS: they are built from the private plan, so a pasted command
behaves like a Linux run.

### The CLIs on their own: `-`, `@env:VAR`, and the terminal prompt {#secret-channels-cli}

The same spellings work when you run the CLIs yourself, in
mnemonic-toolkit v0.105.1 and ms-cli v0.20.1 and later. Measured with
the all-`abandon` phrase and the passphrase `TREZOR` (fingerprint
`b4e3f5ed`; with no passphrase, `73c5da0a`):

- **`--passphrase -`** reads the passphrase from standard input, the
  same as `--passphrase-stdin`; **`--passphrase @env:VAR`** reads it
  from the environment variable `VAR`. Both apply to `--passphrase` in
  `mnemonic` and `ms`, and to `--bip38-passphrase` and
  `--decrypt-password` in `mnemonic`. (Before these releases both
  spellings were taken literally, as a passphrase of `-` or
  `@env:VAR`, which derived a different wallet.)
- **Exactly one line ending is stripped** from stdin: `TREZOR` followed
  by `\n` or `\r\n` gives `b4e3f5ed`; `TREZOR` followed by two `\n`
  gives another wallet.
- **An empty passphrase is a warning, not a refusal:**
  `warning: --passphrase from stdin is empty; proceeding with the
  EMPTY passphrase` (or `… from environment variable VAR is empty …`),
  and the run derives the no-passphrase wallet. An unset variable is
  refused: `error: --passphrase: env-var VAR referenced by sentinel is
  not set`, exit 32.
- **A passphrase typed on the command line** is refused before parsing
  unless you add `--allow-argv-secret`; with it, the CLI warns
  `warning: secret material on argv (--passphrase) — read it privately
  with --passphrase - or --passphrase-stdin (stdin), or --passphrase
  @env:VAR (environment variable)` and proceeds.
- **At a terminal**, `--passphrase -` (or `--passphrase-stdin`) prints
  `Enter passphrase:` on stderr and reads one line without echoing it.
  Anything typed or pasted after that line is **discarded** rather than
  left for your shell to run, and one line says how many lines were
  discarded (none of their text is shown):

  ```text
  Enter passphrase:
  note: discarded 2 line(s) typed after the passphrase (not run, not used; not shown)
  ```

The GUI never relies on your typing `-` at such a prompt: it has no
terminal to prompt on, which is why a `-` in a GUI field is refused.

## The reveal toggle on passphrase fields {#secret-reveal-toggle}

A seed field shows what you type, and has no reveal button because there is
nothing to reveal: BIP-39 words, an `ms1` card or share, entropy hex, a
SeedQR digit string, an xprv, a WIF, a Casascius minikey, a BIP-38 string,
the `ms hashlock` phrase and preimage, and the stdin field of the `mt` and
`me` tabs. Brian, 2026-12-09: "A user must be able to see a seed they type
anywhere and everywhere. Otherwise they will make a mistake." A typed seed
is still never saved, never on the command line, never in the run-confirm
modal, the `argv:` echo or a copied command, and is wiped on exit.

A passphrase field (`--passphrase`, `--bip38-passphrase`,
`--decrypt-password`) masks its value on load, as a password field. Since `mnemonic-gui-v0.57.0` each passphrase field
also carries a small **reveal button** so you can *deliberately* check what
you typed — verifying a passphrase against a paper backup is a real need,
and forcing a re-type is worse UX than a bounded, opt-in reveal. In the
structural form renders (the `.gui` gallery) the affordance shows as a
trailing `[reveal]` marker on each masked passphrase row, e.g.
`--passphrase text (secret) -> <masked> [reveal]`; that marker is the eye
button, not part of the value.

The reveal is **bounded and opt-in by construction**:

- **Hold-to-reveal is the primary interaction.** Press and hold the eye
  (pointer button down) to unmask; release to re-mask. A pointer **tap
  does not latch** — reveal lasts only while you hold.
- **A bounded latch backs keyboard / accessibility use.** Activating the
  eye by keyboard or an assistive-technology click latches the reveal so
  keyboard-only and screen-reader users are not required to hold a
  pointer button. There is **no timeout** — the latch is released by the
  auto-hide triggers below, not a timer.
- **Exactly one field can be revealed at a time.** Revealing a second
  field re-masks the first (a single-revealed-field invariant).
- **Auto-hide is aggressive.** The reveal (hold or latch) clears the
  moment you click **Run**, when the field loses focus, when the window
  loses focus (you Alt-Tab away), or when you switch tab or subcommand.
  There is a one-frame window on window-focus-loss where the field can
  still read as revealed before the next repaint masks it; treat a
  revealed field as on-screen until you have looked away and back.

Crucially, the reveal is **display-only and never widens any other
surface.** Regardless of whether a field is revealed:

- the **run-confirm modal** (Defense 2) still shows only references, never the value;
- the output panel's **`argv:` echo** never shows the secret, and the
  **Copy command** text never contains it (see
  [What you see](#secret-channels-what-you-see));
- the **paste-warn** modal, the **never-persist** invariant (Defense 1),
  and the **on-exit zeroize sweep** (Defense 3) are entirely unaffected —
  the reveal state is transient UI chrome, not part of `FormState`, so it
  cannot reach disk.

The reveal appears on the single-line passphrase fields only.

## Pasting secrets — the paste-warn modal

When you paste into a secret-class text field for the first time in
a session, a `paste-warn` modal asks for explicit confirmation. The
modal reminds you that:

- The paste source (clipboard) may have a content history readable
  by other applications.
- Some platform clipboards are *synced* (iCloud, Windows Cloud
  Clipboard) and may have transmitted the secret to another device.
- Typing the secret directly is safer than pasting in most threat
  models — though slower and more error-prone.

You can opt out for the rest of the session via the modal's
"don't warn again" checkbox; the opt-out does not persist across
sessions (the modal returns on next launch). Per-flag suppression
is **not** offered (would create an inconsistent default state across
forms).

## Load from file — a secret read from a file {#secret-load-from-file}

Beside a secret field the GUI draws a **Load from file…** button. It
opens the OS file dialog, reads the chosen file and makes its text the
field's value, so a card or phrase kept in a file never has to pass
through the clipboard. From then on the value is treated as a typed one:
the passphrase mask and reveal toggle, the run-confirm modal, persistence
redaction, the exit sweep and the private channel all apply. The button
sits beside every secret text field, every row of a repeating secret
flag or positional, each [Cards (any kind)](#gui-cards-intake) row, a
slot row while its subkey is secret (phrase, seedqr, entropy, ms1, wif,
xprv), and a composite value while a secret node is chosen.

What the GUI accepts from the file:

- A regular file only: a symlink, FIFO, device or folder is refused
  before it is opened, and again on the open handle.
- At most 4096 bytes, strict UTF-8, with no byte-order mark and no NUL.
- Exactly one trailing `\n` or `\r\n` is removed (the toolkit's own stdin
  rule). An extra trailing line end asks you to remove the blank line.
  A file with multiple lines is refused ("one card or share per row"),
  and so are an empty value, a value over 4094 bytes, and a value that
  reads as a channel (`-`, `@env…` or `@fd:…`). Other whitespace is kept.

A refusal never names the path or shows a byte of the file. The answer
applies only if the field is as it was when you clicked, and is dropped
with a note otherwise. While a load is pending on a form, **Run**, both
**Copy** buttons and the buttons that add or remove rows are disabled;
the field's own **Cancel load** button stops that load, and a
**Cancel loading** button beside the "Run disabled" line cancels every
load on the form.

After a load the field's undo history and reveal latch are cleared, and
a line says the file is still on disk and your system may list it under
recent files, until you edit the field or leave the form. The path is
kept nowhere: not in the form state, `state.json` or the logs. On macOS
and Windows the button is disabled, with the line from
[On macOS and Windows](#secret-channels-other-os) beside it: a secret
never goes on the command line, so the field and its button wait for
Linux, and the line names the CLI's file flag where the field has one.

## The stdin field and masked output on the `mt` and `me` tabs {#secret-stdin-field}

The `mt` and `me` tabs have a secret channel the other tabs do not: a verb that reads its main input on stdin, where that input is secret or bearer text, gets **one multi-line field that shows what you type** instead of a flag row. The verbs are `mt encode`, `mt decode`, `mt verify` and `mt inspect`, and `me ndef`, `me seal` and `me sysw-pack`. The field's text is sent on the child's standard input, never on the command line, and is never persisted. One trailing line end is dropped and a second is refused. A filled field disables `--in`, because those CLIs read `--in` and ignore stdin when given both. Off Linux the field is disabled and says to give the file in `--in`. These forms never offer `--allow-argv-secret`, and the `seal` and `sysw-pack` argument positionals (records on the command line) are not on the forms. See [the `mt` tab](#mt-stdin-field) and [the `me` tab](#me-stdin-field).

The output pane hides what these verbs print that is bearer text, with a **Reveal** box and nothing saved: the stdout of `mt encode` and `mt decode`, of `me ndef` with `--hex` or `--base64`, and of `me sysw-show`. `me seal` and `me sysw-pack` print a generated passphrase on stderr; the pane always shows it, with a write-it-down note. **Copy** asks before it writes any of this to the clipboard. `me ndef --echo` is not on the form, because it would echo the input to stderr, unmasked.

The `mr` tab (step 1) has no secret field. Its seeds and passphrases come only from files you pick; the GUI passes the path and never reads the file (see [the `mr` tab](#mr-no-typed-seeds)).

## Masked output on the `mnemonic` and `ms` tabs {#secret-output-masking}

Output that holds private material is masked in the output pane, as it is on the
`mt` and `me` tabs: every non-blank character shows as a bullet, line breaks and
spaces stay, a note beside a **reveal** box reads *"secret output is
masked"*, and a **Copy stdout** (or **Copy stderr**) button asks before it
writes the text to the clipboard. Tick **reveal** to read the text; it is
never saved. The masked streams are:

- `ms`: `inspect`, `encode`, `decode`, `repair`, `split` and `combine`
  (stdout), and `hashlock` on **both** stdout and stderr;
- `mnemonic`: `bundle`, `derive-child`, `electrum-decrypt`, `nostr`,
  `silent-payment`, `final-word`, `seed-xor` (split and combine),
  `seedqr` (encode and decode), `slip39` (split and combine) and the
  `ms-shares` verbs (split and combine), always on stdout;
- `mnemonic convert` when `--to` names a secret node type;
- the flag-conditional rows: `mnemonic inspect` and `repair` when an
  `--ms1` is given, `import-wallet` when `--ms1` or a `--slot` is given,
  and `verify-nonce` when `--show-nonce` is given.

Masking is by verb, not by content: `bundle` masks even a bundle of
xpub-only slots, and `nostr` even with `--pubkey`, because the GUI does
not classify the input.

The **Clear result** button beside the *show stdout* and *show stderr* boxes
(it appears once a run has finished) drops the captured argv, stdout and stderr
at once. The **reveal** box is put back to off when you click **Clear
result**, when a new result arrives, and when the window closes; a result
never opens already revealed.

## What the GUI deliberately does NOT do

- The GUI does not **echo** a typed passphrase back to you in plaintext by
  default. Passphrase fields render as masked dots; the passive
  confirmation is the count of characters typed. The one exception is the
  deliberate, opt-in [reveal toggle](#secret-reveal-toggle) — a
  hold-to-reveal affordance you actuate on a single field; it is
  display-only and never widens any other surface (the run-confirm modal,
  the `argv:` echo / copy-command, persistence, and the exit sweep all
  stay masked regardless). A typed seed is the opposite case, by design:
  every seed field shows what you type, so you can see a typing mistake. A
  seed is still never saved, never on the command line, never shown in the
  run-confirm modal, the `argv:` echo or a copied command, and is wiped on
  exit.
- The GUI does not log secrets. Tracing output to stderr (via
  `--debug` or `RUST_LOG`) strips secret values from log lines;
  the test suite verifies no secret literals survive the tracing
  formatter.
- The GUI does not write secrets to its session-state JSON. See
  Defense 1.
