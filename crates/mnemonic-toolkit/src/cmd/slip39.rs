//! `mnemonic slip39` subcommand — SLIP-39 K-of-N Shamir backup splitter.
//!
//! Realizes `design/SPEC_slip39_v0_13_0.md` §2.2 (CLI grammar), §2.3
//! (JSON envelope schema), §2.5 (24 refusal classes — row 24 added per
//! P2.2 GREEN Q3 fold), §2.6 (5 advisory classes — row 6 NEW env-var
//! always-on insecurity per Q2 fold), §4 acceptance gates G3, G4, G5,
//! G6, G9. Mirrors `cmd/seed_xor.rs` structurally.
//!
//! Two sub-subcommands:
//!   - `split`: master secret (BIP-39 phrase or hex entropy) → N SLIP-39
//!     shares organized in 1..=16 groups.
//!   - `combine`: exactly K SLIP-39 shares → master secret (hex entropy or
//!     BIP-39 phrase), per the share-set's recorded group/member thresholds.
//!
//! Cycle A/B discipline rails:
//!   - 5 argv-leakage advisory call sites (split: `--from phrase=`,
//!     `--from entropy=`, `--passphrase`; combine: `--share`,
//!     `--passphrase`)
//!   - `Zeroizing<String>` wraps on parsed `--from`, `--share`,
//!     `--passphrase`
//!   - `mlock::pin_pages_for` Site 1 pins on parsed-input heap buffers
//!     + O(N) per-rendered-share pins inside the stdout-emit loop (per
//!       SPEC §2.1 patch — Q6 fold: `Vec<Zeroizing<String>>` cannot be
//!       pinned in O(1) because the top-level Vec holds non-secret
//!       `String` headers and each share's UTF-8 bytes live in a
//!       separate heap allocation)
//!   - K-of-N stdout-on-TTY parameterized advisory (extends v0.12.0
//!     seed-xor TTY advisory shape)
//!   - `--json-out` written as a new owner-only file (`output_file::write_new_file`)
//!   - G9 iteration-exponent threshold advisory (E >= 5)
//!   - env-var determinism wedge (Q2 fold; TK-Q4): only with the off-by-default cargo feature
//!     `slip39-test-rng`, `MNEMONIC_SLIP39_TEST_RNG` (32-byte hex seed for `ChaCha20Rng`) +
//!     `MNEMONIC_SLIP39_TEST_IDENTIFIER` (decimal u16 in 0..=32767) drive split, with an always-on
//!     insecurity advisory. Without the feature (every shipped build) a set variable is refused
//!     before any input is read; split uses `OsRng` + a library-generated random identifier.

use crate::cmd::convert::{parse_from_input, FromInput, NodeType};
use crate::error::ToolkitError;
use crate::language::CliLanguage;
use crate::secret_advisory::secret_in_argv_warning;
use bip39::Mnemonic;
use clap::{Args, Subcommand, ValueEnum};
use mnemonic_toolkit::slip39::{
    parse_slip39_share, render_slip39_share, slip39_combine, slip39_split, GroupSpec, Share,
    Slip39Error,
};
#[cfg(feature = "slip39-test-rng")]
use rand_chacha::ChaCha20Rng;
#[cfg(feature = "slip39-test-rng")]
use rand_core::SeedableRng;
use std::io::{Read, Write};

const ENV_TEST_RNG: &str = "MNEMONIC_SLIP39_TEST_RNG";
const ENV_TEST_IDENTIFIER: &str = "MNEMONIC_SLIP39_TEST_IDENTIFIER";

/// SPEC §2.4 + plan §3.2 row 12 — the library returns this sentinel
/// value in `Slip39Error::InsufficientShares.group_idx` when the
/// insufficiency is at the GROUP level (not within a single group's
/// members). The CLI handler renders sentinel as the literal `<groups>`
/// token at the stem-formatter boundary.
const GROUP_LEVEL_SENTINEL: u8 = 255;

#[derive(Args, Debug)]
pub struct Slip39Args {
    #[command(subcommand)]
    pub command: Slip39Command,
}

#[derive(Subcommand, Debug)]
pub enum Slip39Command {
    /// Split a master secret into SLIP-39 shares (1..=16 groups × 1..=16 members).
    Split(Slip39SplitArgs),
    /// Combine SLIP-39 shares back into the master secret: exactly as many as are needed.
    Combine(Slip39CombineArgs),
}

#[derive(Args, Debug, Clone)]
pub struct Slip39SplitArgs {
    /// The seed as `phrase=`, `entropy=`, `ms1=` or `seedqr=`.
    ///
    /// `-` as the value reads it from stdin, `@env:VAR` from a variable. Written
    /// out here, an ms1 is taken with a warning and the others are refused
    /// (exit 8) unless `--allow-argv-secret` is given: other programs and the
    /// shell history see the command line.
    #[arg(
        long = "from",
        value_name = crate::seed_from::VALUE_NAME,
        value_parser = parse_from_input,
        required = true,
    )]
    pub from: FromInput,

    /// SLIP-39 passphrase (NOT BIP-39 passphrase).
    ///
    /// `-` reads it from stdin (same as `--passphrase-stdin`); `@env:VAR`
    /// reads it from an environment variable. Any other value is refused
    /// (exit 8) unless `--allow-argv-secret` is given: other programs and the
    /// shell history see the command line.
    #[arg(long = "passphrase", conflicts_with = "passphrase_stdin")]
    pub passphrase: Option<String>,

    /// Read passphrase from stdin (single-stdin-per-invocation;
    /// `conflicts_with = "passphrase"` enforced via clap).
    #[arg(long = "passphrase-stdin", default_value_t = false)]
    pub passphrase_stdin: bool,

    /// Use the passphrase exactly as given, also when it begins or ends with a
    /// space. Without this flag such a passphrase is refused (exit 8).
    /// `combine` then needs this flag too. A passphrase outside 1 to 100
    /// printable ASCII characters is refused with or without this flag.
    #[arg(long = "passphrase-exact")]
    pub passphrase_exact: bool,

    /// Groups required to reconstruct (1 <= group-threshold <= group_count).
    #[arg(long = "group-threshold", required = true)]
    pub group_threshold: u8,

    /// Group spec: repeating; `<member_count>,<member_threshold>` per
    /// `--group`. The flag's position in argv is the SLIP-39 `group_idx`
    /// returned in `BadGroupSpec` refusals.
    #[arg(
        long = "group",
        value_name = "N,T",
        required = true,
        action = clap::ArgAction::Append,
        value_parser = parse_group_spec,
    )]
    pub group: Vec<(u8, u8)>,

    /// PBKDF2 cost exponent; 0..=15; iterations = 10000 · 2^E. Trezor's
    /// reference uses E=1 (20000 iterations); E >= 5 emits a performance
    /// advisory.
    #[arg(long = "iteration-exponent", default_value_t = 0)]
    pub iteration_exponent: u8,

    /// BIP-39 language of input phrase; ignored for `entropy=` inputs.
    #[arg(long = "language", default_value = "english")]
    pub language: CliLanguage,

    /// Side-effect: write versioned JSON envelope to PATH (in addition
    /// to plain-stdout shares).
    #[arg(long = "json-out", value_name = "PATH")]
    pub json_out: Option<std::path::PathBuf>,
}

#[derive(Args, Debug, Clone)]
pub struct Slip39CombineArgs {
    /// SLIP-39 share mnemonic. Repeating; at most ONE may be `-` (stdin).
    ///
    /// An inline share on argv is REFUSED (argv is public) unless the global
    /// `--allow-argv-secret` is given. Use `--share -` (stdin, ONE share) and
    /// `--share @env:VAR` for each further share.
    #[arg(
        long = "share",
        value_name = "<slip39-mnemonic-or->",
        required = true,
        action = clap::ArgAction::Append,
    )]
    pub share: Vec<String>,

    /// SLIP-39 passphrase used at split time. `-` reads it from stdin (same
    /// as `--passphrase-stdin`); `@env:VAR` reads it from an environment
    /// variable. Same shape constraints as the split flag.
    #[arg(long = "passphrase", conflicts_with = "passphrase_stdin")]
    pub passphrase: Option<String>,

    /// Read passphrase from stdin (incompatible with any `--share -`
    /// AND with `--passphrase`).
    #[arg(long = "passphrase-stdin", default_value_t = false)]
    pub passphrase_stdin: bool,

    /// Use the passphrase exactly as given, also when it begins or ends with a
    /// space. Without this flag spaces, tabs and a byte-order mark at its ends
    /// are removed, and a note says so.
    #[arg(long = "passphrase-exact")]
    pub passphrase_exact: bool,

    /// Output shape: `entropy` (default; hex on stdout) or `phrase`
    /// (BIP-39 mnemonic).
    #[arg(long = "to", default_value = "entropy")]
    pub to: Slip39ToShape,

    /// BIP-39 language for `--to phrase`; ignored for `--to entropy`.
    #[arg(long = "language", default_value = "english")]
    pub language: CliLanguage,

    /// Side-effect: write versioned JSON envelope to PATH (in addition
    /// to plain-stdout secret).
    #[arg(long = "json-out", value_name = "PATH")]
    pub json_out: Option<std::path::PathBuf>,
}

/// `--to` output shape selector. SPEC §2.2 combine flag table.
#[derive(Clone, Copy, Debug, ValueEnum)]
#[clap(rename_all = "kebab-case")]
pub enum Slip39ToShape {
    /// Hex-encoded raw master secret bytes (default).
    Entropy,
    /// BIP-39 mnemonic, language per `--language`.
    Phrase,
}

/// `--group N,T` value parser. `N` is `member_count`, `T` is
/// `member_threshold`. Both 1..=16 per SLIP-0039.
///
/// Range validation (1 <= T <= N <= 16) happens at the library
/// boundary in `slip39_split` and surfaces via the `BadGroupSpec`
/// variant, mapped to SPEC §2.5 rows 4-5 by `map_slip39_error` below.
pub fn parse_group_spec(s: &str) -> Result<(u8, u8), String> {
    let (n, t) = s
        .split_once(',')
        .ok_or_else(|| format!("expected `<member_count>,<member_threshold>`; got `{s}`"))?;
    let n: u8 = n
        .parse()
        .map_err(|e| format!("member_count: {e} (`{n}` is not a valid 1..=16)"))?;
    let t: u8 = t
        .parse()
        .map_err(|e| format!("member_threshold: {e} (`{t}` is not a valid 1..=16)"))?;
    Ok((n, t))
}

pub fn run<R: Read, W: Write, E: Write>(
    args: &Slip39Args,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    match &args.command {
        Slip39Command::Split(a) => {
            crate::passphrase_input::making_verb();
            #[cfg(not(feature = "slip39-test-rng"))]
            refuse_test_rng_env()?;
            // v0.26.0 §3 — resolve `@env:<VAR>` sentinels on `--from` +
            // `--passphrase` before downstream consumption.
            // bh-tk-I5 (R-1, R-3): stdin and the argv advisory are judged on
            // the value as written, before resolution.
            let from_dash = a.from.value == "-";
            let from_inline = !from_dash && !crate::env_sentinel::is_private_ref(&a.from.value);
            let owned_a;
            let a = if needs_split_env_sentinel_resolution(a) {
                owned_a = resolve_split_env_sentinels(a)?;
                &owned_a
            } else {
                a
            };
            run_split(a, from_dash, from_inline, stdin, stdout, stderr)
        }
        Slip39Command::Combine(a) => {
            crate::passphrase_input::reading_verb();
            // SPEC §2.6 row 1d: per-share inline advisory, judged on the value
            // AS TYPED (`-` and `@env:VAR` are private channels).
            for sh in &a.share {
                if sh != "-" && !crate::env_sentinel::is_private_ref(sh) {
                    secret_in_argv_warning(stderr, "--share", "--share -");
                }
            }
            // v0.26.0 §3 — resolve `@env:<VAR>` sentinels on `--share` +
            // `--passphrase` before downstream consumption.
            // bh-tk-I5 (R-1, R-2): stdin shares are those written as `-`.
            let share_dash: Vec<bool> = a.share.iter().map(|s| s == "-").collect();
            let owned_a;
            let a = if needs_combine_env_sentinel_resolution(a) {
                owned_a = resolve_combine_env_sentinels(a)?;
                &owned_a
            } else {
                a
            };
            run_combine(a, &share_dash, stdin, stdout, stderr)
        }
    }
}

fn needs_split_env_sentinel_resolution(args: &Slip39SplitArgs) -> bool {
    // F-687: `--passphrase` is NOT resolved here; `run_split` resolves it
    // through `passphrase_input`, which needs the value as written.
    // `--from` carries `phrase=` or `entropy=` (both secret-bearing per
    // row 17). Resolve sentinel in the value side.
    crate::env_sentinel::is_private_ref(&args.from.value)
}

fn resolve_split_env_sentinels(args: &Slip39SplitArgs) -> Result<Slip39SplitArgs, ToolkitError> {
    use crate::env_sentinel::resolve_env_var_sentinel;
    let mut owned = args.clone();
    // Both `phrase=` and `entropy=` are secret-bearing per SPEC §2.5 row 17.
    let flag = format!("--from {}=", owned.from.node.as_str());
    owned.from.value = resolve_env_var_sentinel(&owned.from.value, &flag)?;
    Ok(owned)
}

fn needs_combine_env_sentinel_resolution(args: &Slip39CombineArgs) -> bool {
    // F-687: `--passphrase` is resolved in `run_combine` (see split).
    args.share
        .iter()
        .any(|v| crate::env_sentinel::is_private_ref(v))
}

fn resolve_combine_env_sentinels(
    args: &Slip39CombineArgs,
) -> Result<Slip39CombineArgs, ToolkitError> {
    use crate::env_sentinel::resolve_env_var_sentinel;
    let mut owned = args.clone();
    for v in owned.share.iter_mut() {
        *v = resolve_env_var_sentinel(v, "--share")?;
    }
    Ok(owned)
}

/// SPEC §2.5 row 26 (FIX sec-tk-slip39-test-rng-feature, TK-Q4): a build
/// without the `slip39-test-rng` feature refuses either test-RNG variable
/// when set (any value, even empty or not UTF-8), before any input is read.
#[cfg(not(feature = "slip39-test-rng"))]
fn refuse_test_rng_env() -> Result<(), ToolkitError> {
    if std::env::var_os(ENV_TEST_RNG).is_some() || std::env::var_os(ENV_TEST_IDENTIFIER).is_some() {
        return Err(ToolkitError::IoFailure(
            "slip39 split: MNEMONIC_SLIP39_TEST_RNG or MNEMONIC_SLIP39_TEST_IDENTIFIER is set, but this build has no test RNG; unset both to split with the system random source".to_string(),
        ));
    }
    Ok(())
}

#[cfg(feature = "slip39-test-rng")]
fn emit_env_var_advisory<E: Write>(stderr: &mut E) {
    let _ = writeln!(
        stderr,
        "warning: MNEMONIC_SLIP39_TEST_RNG set — output is deterministic and INSECURE; do not use for real shares",
    );
}

/// SPEC §2.5 row 18 refusal. Names the passphrase spelling the operator
/// typed (F-687 fold 1, review N2); the `--passphrase-stdin` wording is
/// unchanged byte for byte.
fn stdin_conflict_message(passphrase: Option<&str>, passphrase_stdin_flag: bool) -> String {
    let spelling = if !passphrase_stdin_flag && passphrase == Some("-") {
        "--passphrase -"
    } else {
        "--passphrase-stdin"
    };
    format!(
        "slip39: at most one stdin consumer per invocation (across --share, --from, and {spelling})"
    )
}

/// F-687: the shared `--passphrase` rule (`-` = stdin, `@env:VAR` = env).
fn resolve_passphrase<R: Read>(
    inline: Option<&String>,
    stdin_flag: bool,
    stdin: &mut R,
) -> Result<zeroize::Zeroizing<String>, ToolkitError> {
    crate::passphrase_input::resolve_or_empty(inline.map(String::as_str), stdin_flag, stdin)
}

fn parse_master_to_entropy(
    node: NodeType,
    language: CliLanguage,
    raw_value: &str,
) -> Result<zeroize::Zeroizing<Vec<u8>>, ToolkitError> {
    match node {
        NodeType::Phrase => {
            // SPEC §2.5 row 1 pre-check — word count must be in
            // {12, 15, 18, 21, 24} before bip39 parse.
            let word_count = raw_value.split_whitespace().count();
            if !matches!(word_count, 12 | 15 | 18 | 21 | 24) {
                return Err(ToolkitError::BadInput(format!(
                    "slip39 split: input phrase must be 12/15/18/21/24 words; got {word_count}",
                )));
            }
            let lang: bip39::Language = language.into();
            let m = Mnemonic::parse_in(lang, raw_value).map_err(ToolkitError::Bip39)?;
            Ok(crate::derive_slot::entropy_in_language(&m, lang))
        }
        NodeType::Entropy => {
            // SPEC §2.5 row 2 — both non-hex decode failures AND
            // valid-hex-wrong-byte-length cases share the row 2 stem.
            // For non-hex we report the assumed byte count as
            // chars/2 (rounding down) to follow `error.rs` doc:
            // "mapped to the byte count the CLI would report."
            let bytes = match hex::decode(raw_value) {
                Ok(b) => b,
                Err(_) => {
                    let assumed = raw_value.len() / 2;
                    return Err(ToolkitError::BadInput(format!(
                        "slip39 split: entropy hex must decode to 16/20/24/28/32 bytes; got {assumed} bytes",
                    )));
                }
            };
            if !matches!(bytes.len(), 16 | 20 | 24 | 28 | 32) {
                return Err(ToolkitError::BadInput(format!(
                    "slip39 split: entropy hex must decode to 16/20/24/28/32 bytes; got {} bytes",
                    bytes.len(),
                )));
            }
            Ok(zeroize::Zeroizing::new(bytes))
        }
        _ => unreachable!("row 17 pre-check enforces phrase/entropy node"),
    }
}

#[allow(clippy::too_many_arguments)]
fn run_split<R: Read, W: Write, E: Write>(
    args: &Slip39SplitArgs,
    from_dash: bool,
    from_inline: bool,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    // SPEC §2.5 row 17 — --from holds a seed.
    crate::seed_from::require_seed(args.from.node, "slip39 split")?;

    // SPEC §2.5 row 18 — single stdin consumer per invocation.
    // For split: --from - + --passphrase-stdin = max 2 candidates.
    let split_stdin_count = from_dash as usize
        + crate::passphrase_input::reads_stdin(args.passphrase.as_deref(), args.passphrase_stdin)
            as usize;
    if split_stdin_count > 1 {
        return Err(ToolkitError::Usage(stdin_conflict_message(
            args.passphrase.as_deref(),
            args.passphrase_stdin,
        )));
    }

    // SPEC §2.5 row 5 — CLI-layer pre-check for `--group 1,1`. The
    // library accepts (member_count=1, member_threshold=1) (no
    // structural violation; both fields ≥ 1 and T ≤ N), but the
    // toolkit policy refuses it as "no recovery benefit." This check
    // is CLI-only per plan §3.5 step 1.
    for (g_idx, (n, t)) in args.group.iter().enumerate() {
        if *n == 1 && *t == 1 {
            return Err(ToolkitError::Usage(format!(
                "slip39 split: 1-of-1 group offers no recovery benefit; use --group N,T with N >= 2 (toolkit policy); got group {g_idx}=1,1"
            )));
        }
    }

    // Build GroupSpec vec from --group args (R0 I4 fold:
    // order-preserving so group_idx matches argv position).
    let groups: Vec<GroupSpec> = args
        .group
        .iter()
        .map(|(n, t)| GroupSpec {
            member_count: *n,
            member_threshold: *t,
        })
        .collect();

    // Final review M2 (spec R2): the group, threshold and iteration settings
    // are judged before the secret is read, so a bad one is 64 whatever the
    // input is.
    mnemonic_toolkit::slip39::validate_split_settings(
        args.group_threshold,
        &groups,
        args.iteration_exponent,
    )
    .map_err(map_slip39_error)?;

    // SPEC §2.6 rows 1a/1b — argv-leakage advisories for inline --from.
    if from_inline {
        let flag = format!("--from {}=", args.from.node.as_str());
        secret_in_argv_warning(stderr, &flag, &format!("{flag}-"));
    }
    // SPEC §2.6 row 1c — argv-leakage advisory for inline --passphrase.
    // Fires for any literal value, including `--passphrase ""` (R0 C1 fold);
    // F-687: not for `-` (stdin) or `@env:VAR`.
    crate::passphrase_input::emit_argv_note(
        args.passphrase.as_deref(),
        args.passphrase_stdin,
        stderr,
    );

    // Env-var determinism wedge (SPEC §2.6 row 6 — always-on insecurity
    // advisory; SPEC §6 documents the two env-vars).
    #[cfg(feature = "slip39-test-rng")]
    let test_rng_hex = std::env::var(ENV_TEST_RNG).ok();
    #[cfg(feature = "slip39-test-rng")]
    let test_identifier_raw = std::env::var(ENV_TEST_IDENTIFIER).ok();
    #[cfg(feature = "slip39-test-rng")]
    if test_rng_hex.is_some() || test_identifier_raw.is_some() {
        emit_env_var_advisory(stderr);
    }

    // Resolve --from value (Zeroizing + mlock pin).
    let from_value: zeroize::Zeroizing<String> = if from_dash {
        crate::passphrase_input::read_seed_input(stdin)?
    } else {
        zeroize::Zeroizing::new(args.from.value.clone())
    };
    let _pin_from = mnemonic_toolkit::mlock::pin_pages_for(from_value.as_bytes());

    // Resolve --passphrase (Zeroizing + mlock pin).
    let passphrase = resolve_passphrase(args.passphrase.as_ref(), args.passphrase_stdin, stdin)?;
    let _pin_pp = mnemonic_toolkit::mlock::pin_pages_for(passphrase.as_bytes());
    crate::passphrase_input::refuse_unfit(
        crate::passphrase_input::origin(args.passphrase.as_deref(), args.passphrase_stdin).as_ref(),
        args.passphrase_exact,
        &passphrase,
    )?;
    crate::passphrase_input::say_edge_made(&passphrase, stderr);

    // Parse master secret to entropy bytes (rows 1, 2).
    let (node, from_value, language) =
        crate::seed_from::as_words(args.from.node, from_value, args.language)?;
    let _pin_words = mnemonic_toolkit::mlock::pin_pages_for(from_value.as_bytes());
    let master_entropy = parse_master_to_entropy(node, language, from_value.as_str())?;
    let _pin_master = mnemonic_toolkit::mlock::pin_pages_for(master_entropy.as_slice());

    // v0.37.11 — non-English BIP-39 wordlist advisory (path A of the `mnem` footgun):
    // SLIP-39 shares encode the master entropy (language-agnostic); the BIP-39
    // wordlist language is dropped. Emitted after the phrase parse succeeds.
    if let Some(msg) = crate::language::non_english_seed_advisory(language, "SLIP-39 shares") {
        let _ = writeln!(stderr, "{msg}");
    }

    // Identifier override (env-var wedge).
    #[cfg(not(feature = "slip39-test-rng"))]
    let identifier: Option<u16> = None;
    #[cfg(feature = "slip39-test-rng")]
    let identifier = if let Some(s) = test_identifier_raw {
        let id: u16 = s.parse().map_err(|_| {
            ToolkitError::BadInput(format!(
                "MNEMONIC_SLIP39_TEST_IDENTIFIER: must be a u16 decimal; got {s:?}",
            ))
        })?;
        if id > 32767 {
            return Err(ToolkitError::BadInput(format!(
                "MNEMONIC_SLIP39_TEST_IDENTIFIER: must be 0..=32767 (15-bit); got {id}",
            )));
        }
        Some(id)
    } else {
        None
    };

    // Call slip39_split with either ChaCha20Rng (test wedge) or OsRng
    // (production). Map Slip39Error via map_slip39_error.
    #[cfg(feature = "slip39-test-rng")]
    let share_groups: Vec<Vec<Share>> = if let Some(hex_str) = test_rng_hex {
        let seed_bytes = hex::decode(&hex_str).map_err(|_| {
            ToolkitError::BadInput(format!(
                "MNEMONIC_SLIP39_TEST_RNG: must be 32-byte hex (64 chars); got non-hex {hex_str:?}",
            ))
        })?;
        if seed_bytes.len() != 32 {
            return Err(ToolkitError::BadInput(format!(
                "MNEMONIC_SLIP39_TEST_RNG: must decode to exactly 32 bytes; got {} bytes",
                seed_bytes.len(),
            )));
        }
        let mut seed = [0u8; 32];
        seed.copy_from_slice(&seed_bytes);
        let mut rng = ChaCha20Rng::from_seed(seed);
        slip39_split(
            master_entropy.as_slice(),
            passphrase.as_bytes(),
            args.group_threshold,
            &groups,
            args.iteration_exponent,
            true,
            identifier,
            &mut rng,
        )
    } else {
        let mut rng = rand_core::OsRng;
        slip39_split(
            master_entropy.as_slice(),
            passphrase.as_bytes(),
            args.group_threshold,
            &groups,
            args.iteration_exponent,
            true,
            identifier,
            &mut rng,
        )
    }
    .map_err(map_slip39_error)?;
    #[cfg(not(feature = "slip39-test-rng"))]
    let share_groups: Vec<Vec<Share>> = {
        let mut rng = rand_core::OsRng;
        slip39_split(
            master_entropy.as_slice(),
            passphrase.as_bytes(),
            args.group_threshold,
            &groups,
            args.iteration_exponent,
            true,
            identifier,
            &mut rng,
        )
    }
    .map_err(map_slip39_error)?;

    // Render shares to strings (one Zeroizing<String> per share).
    let rendered: Vec<Vec<zeroize::Zeroizing<String>>> = share_groups
        .iter()
        .map(|group| {
            group
                .iter()
                .map(|s| zeroize::Zeroizing::new(render_slip39_share(s)))
                .collect::<Vec<_>>()
        })
        .collect();

    // --json-out side-effect (SPEC §2.3 split schema), written before any share reaches
    // stdout: a refusal or write failure leaves stdout empty (review r1 I1).
    if let Some(path) = &args.json_out {
        write_split_json(path, args, &share_groups, &rendered)?;
    }

    // Emit shares to stdout: one per line, blank-line separator
    // between groups, trailing newline. Per-rendered-share mlock pin
    // inside the loop (Q6 fold — O(N) pinning).
    for (g_idx, g) in rendered.iter().enumerate() {
        if g_idx > 0 {
            writeln!(stdout).map_err(|e| ToolkitError::IoFailure(format!("stdout write: {e}")))?;
        }
        for s in g {
            let _pin = mnemonic_toolkit::mlock::pin_pages_for(s.as_bytes());
            writeln!(stdout, "{}", s.as_str())
                .map_err(|e| ToolkitError::IoFailure(format!("stdout write: {e}")))?;
        }
    }

    // SPEC §2.6 row 2 — emit class advisory unconditionally (TTY gate dropped, Cycle B P1).
    // Addendum with the bespoke safety clause follows the unified line.
    crate::secret_advisory::emit_output_class_advisory(
        crate::secret_advisory::OutputClass::PrivateKeyMaterial,
        stderr,
    );
    let _ = writeln!(
        stderr,
        "note: each share is secret material — distribute across separate locations; \
        SLIP-39 shares have no authentication tag",
    );
    if node == NodeType::Phrase {
        // The shares do not hold the language: without it, `combine` prints the
        // phrase of another wallet.
        let language = match language {
            CliLanguage::English => String::new(),
            other => format!(" --language {}", other.human_name()),
        };
        let _ = writeln!(
            stderr,
            "warning: a Trezor opens ANOTHER wallet with these shares, and so does any other SLIP-39 wallet. The shares hold the phrase's entropy, not the seed that such a wallet makes its keys from; one that accepts them shows an empty wallet. `mnemonic slip39 combine` with `--to phrase{language}` gives this phrase back. If your wallet also has a BIP-39 passphrase, the shares do not hold it: keep it too.",
        );
        let _ = writeln!(
            stderr,
            "note: write beside every share: SLIP-39 share of a BIP-39 phrase, not for a Trezor or another SLIP-39 wallet; get the phrase with mnemonic slip39 combine --to phrase{language}",
        );
    } else {
        let _ = writeln!(
            stderr,
            "warning: if this hex is the entropy of a BIP-39 phrase, a Trezor opens ANOTHER wallet with these shares, and so does any other SLIP-39 wallet. `mnemonic slip39 combine` with `--to phrase` gives the phrase back; if the phrase is not English, give its `--language` too, or you get the phrase of ANOTHER wallet. Keep that note with the shares. If your wallet also has a BIP-39 passphrase, the shares do not hold it: keep it too.",
        );
    }
    if !passphrase.is_empty() {
        let _ = writeln!(
            stderr,
            "note: the shares also need the SLIP-39 passphrase you gave. Without it, or with a wrong one, `mnemonic slip39 combine` gives another wallet and does not say so.",
        );
    }

    // SPEC §2.6 row 5 — G9 iteration-exponent threshold advisory.
    if args.iteration_exponent >= 5 {
        let iters = 10000u32 * (1u32 << args.iteration_exponent);
        let _ = writeln!(
            stderr,
            "warning: --iteration-exponent E={e} yields {iters} × PBKDF2-HMAC-SHA-256 iterations; split + combine performance may be observably slow (sub-second to multi-second). Trezor's reference uses E=1 (20000 iters) as default; the SLIP-0039 spec gives no recommended values. E >= 10 may exceed 30s on weak hardware.",
            e = args.iteration_exponent,
        );
    }

    Ok(0)
}

#[allow(clippy::too_many_arguments)]
fn run_combine<R: Read, W: Write, E: Write>(
    args: &Slip39CombineArgs,
    share_dash: &[bool],
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    // SPEC §2.5 row 18 — single stdin consumer per invocation.
    let combine_stdin_count = share_dash.iter().filter(|d| **d).count()
        + crate::passphrase_input::reads_stdin(args.passphrase.as_deref(), args.passphrase_stdin)
            as usize;
    if combine_stdin_count > 1 {
        return Err(ToolkitError::Usage(stdin_conflict_message(
            args.passphrase.as_deref(),
            args.passphrase_stdin,
        )));
    }

    // SPEC §2.6 row 1e (passphrase inline). Row 1d (per-share inline) is
    // emitted by the dispatcher, before `@env:` resolution.
    crate::passphrase_input::emit_argv_note(
        args.passphrase.as_deref(),
        args.passphrase_stdin,
        stderr,
    );

    // Resolve --share values (stdin or inline) into Zeroizing<String>.
    let mut share_strings: Vec<zeroize::Zeroizing<String>> = Vec::with_capacity(args.share.len());
    let mut stdin_consumed = false;
    for (sh, dash) in args.share.iter().zip(share_dash.iter().copied()) {
        let s = if dash {
            if stdin_consumed {
                return Err(ToolkitError::Usage(
                    "slip39: at most one stdin consumer per invocation (across --share, --from, and --passphrase-stdin)".into(),
                ));
            }
            stdin_consumed = true;
            crate::passphrase_input::read_seed_input(stdin)?
        } else {
            zeroize::Zeroizing::new(sh.clone())
        };
        let _pin = mnemonic_toolkit::mlock::pin_pages_for(s.as_bytes());
        share_strings.push(s);
    }

    // SPEC §2.5 row 19 — empty share list (stdin read returned blank).
    let non_empty_count = share_strings
        .iter()
        .filter(|s| !s.trim().is_empty())
        .count();
    if non_empty_count == 0 {
        return Err(ToolkitError::BadInput(
            "slip39 combine: at least one share required".into(),
        ));
    }

    // Resolve --passphrase (passphrase-stdin uses read_stdin_passphrase
    // per R0 Note 2 — preserves NULL, distinct from read_stdin_to_string
    // which `.trim()`s), then as a verb that reads takes it (§6j J4).
    let passphrase = crate::passphrase_input::resolve_for_reading(
        args.passphrase.as_deref(),
        args.passphrase_stdin,
        args.passphrase_exact,
        stdin,
        stderr,
    )?
    .0;
    let _pin_pp = mnemonic_toolkit::mlock::pin_pages_for(passphrase.as_bytes());

    // Parse each share via parse_slip39_share. Re-tag the lib's
    // share_idx=0 with the actual input position so the row 9/10/16/23
    // stems byte-faithfully name the position.
    let mut shares: Vec<Share> = Vec::with_capacity(non_empty_count);
    for (idx, s_str) in share_strings.iter().enumerate() {
        if s_str.trim().is_empty() {
            continue;
        }
        let parsed = parse_slip39_share(s_str.as_str())
            .map_err(|e| map_slip39_error(reindex_share_idx(e, idx)))?;
        shares.push(parsed);
    }

    // Library combine → master entropy bytes.
    let master_entropy =
        slip39_combine(&shares, passphrase.as_bytes()).map_err(map_slip39_error)?;
    let _pin_master = mnemonic_toolkit::mlock::pin_pages_for(master_entropy.as_slice());

    // FIX_stdio_contract D7: SLIP-39 allows printable ASCII only (code points 32-126). The
    // passphrase was used all the same; one stderr line first, and no passphrase character in it.
    if passphrase.chars().any(|c| !(' '..='~').contains(&c)) {
        let _ = writeln!(
            stderr,
            "warning: slip39 combine: the passphrase has a character outside printable ASCII, which SLIP-39 does not allow (only characters 32 to 126); it was used all the same, so a wallet that follows SLIP-39 may refuse it.",
        );
    }

    // v0.37.11 — non-English BIP-39 wordlist advisory: `--to entropy` drops the
    // wordlist language (raw entropy carries only bytes). `--to phrase` re-encodes
    // in `--language` and keeps it. Emitted after the combine succeeds.
    if matches!(args.to, Slip39ToShape::Entropy) {
        if let Some(msg) = crate::language::non_english_seed_advisory(args.language, "raw entropy")
        {
            let _ = writeln!(stderr, "{msg}");
        }
    }

    // Render output per --to.
    let output: zeroize::Zeroizing<String> = match args.to {
        Slip39ToShape::Entropy => zeroize::Zeroizing::new(hex::encode(master_entropy.as_slice())),
        Slip39ToShape::Phrase => {
            let lang: bip39::Language = args.language.into();
            let m = Mnemonic::from_entropy_in(lang, master_entropy.as_slice())
                .map_err(ToolkitError::Bip39)?;
            zeroize::Zeroizing::new(m.to_string())
        }
    };
    let _pin_output = mnemonic_toolkit::mlock::pin_pages_for(output.as_bytes());

    writeln!(stdout, "{}", output.as_str())
        .map_err(|e| ToolkitError::IoFailure(format!("stdout write: {e}")))?;

    // SPEC §2.6 row 3 — emit class advisory unconditionally (TTY gate dropped, Cycle B P1).
    // Addendum with the bespoke safety clause follows the unified line.
    crate::secret_advisory::emit_output_class_advisory(
        crate::secret_advisory::OutputClass::PrivateKeyMaterial,
        stderr,
    );
    let _ = writeln!(
        stderr,
        "note: verify the recovered wallet's expected derived address before trusting",
    );
    let other_wallet = match args.to {
        Slip39ToShape::Phrase => "warning: this phrase is right only if the shares were made from a phrase or its entropy, as `mnemonic slip39 split` makes them, and only in the language of that phrase (`--language`; English if you gave none). Shares made by a Trezor or another SLIP-39 wallet hold the seed itself: this phrase then opens ANOTHER wallet, an empty one. Restore those shares in a SLIP-39 wallet.",
        Slip39ToShape::Entropy => "warning: this hex is the entropy of a phrase only if the shares were made from a phrase or its entropy, as `mnemonic slip39 split` makes them. Shares made by a Trezor or another SLIP-39 wallet hold the seed itself: a phrase made from this hex then opens ANOTHER wallet, an empty one. Restore those shares in a SLIP-39 wallet.",
    };
    let _ = writeln!(stderr, "{other_wallet}");

    // --json-out side-effect (SPEC §2.3 combine schema).
    if let Some(path) = &args.json_out {
        let identifier = shares[0].identifier;
        let iter_exp = shares[0].iteration_exponent;
        let existed = crate::stdio_alias::existing_regular(path);
        write_combine_json(path, identifier, iter_exp, args.to, output.as_str())?;
        crate::stdio_alias::replace_notice(stderr, "--json-out", path, existed, None);
    }

    Ok(0)
}

/// Re-tag a per-share `Slip39Error` variant's `share_idx=0` (the
/// `parse_slip39_share` default) with the actual input position.
fn reindex_share_idx(e: Slip39Error, idx: usize) -> Slip39Error {
    match e {
        Slip39Error::UnknownWord { word_idx, .. } => Slip39Error::UnknownWord {
            share_idx: idx,
            word_idx,
        },
        Slip39Error::InvalidChecksum { .. } => Slip39Error::InvalidChecksum { share_idx: idx },
        Slip39Error::InvalidPadding { .. } => Slip39Error::InvalidPadding { share_idx: idx },
        Slip39Error::GroupThresholdExceedsCount {
            threshold, count, ..
        } => Slip39Error::GroupThresholdExceedsCount {
            share_idx: idx,
            threshold,
            count,
        },
        Slip39Error::InvalidShareValueLength { got, .. } => Slip39Error::InvalidShareValueLength {
            share_idx: idx,
            got,
        },
        other => other,
    }
}

/// Map a [`Slip39Error`] to the SPEC §2.5 stem byte-faithfully per
/// plan §3.2 `format!` template table. Row 24 `MemberThresholdMismatch`
/// added in this commit (Q3 fold).
fn map_slip39_error(e: Slip39Error) -> ToolkitError {
    use Slip39Error::*;
    // Exit-code spec decision 2: a split's group, threshold and iteration
    // settings are judged from the command line alone (64); everything else is
    // an input wrong for the verb (2).
    let is_setting = matches!(
        e,
        BadGroupThreshold { .. } | BadGroupSpec { .. } | BadIterationExponent(_)
    );
    let msg = match e {
        BadPhraseWordCount(got) => format!(
            "slip39 split: input phrase must be 12/15/18/21/24 words; got {got}"
        ),
        BadEntropyByteLength(got) => format!(
            "slip39 split: entropy hex must decode to 16/20/24/28/32 bytes; got {got} bytes"
        ),
        BadGroupThreshold { got, group_count } => format!(
            "slip39 split: --group-threshold must be in 1..={group_count} (number of --group flags); got {got}"
        ),
        BadGroupSpec {
            group_idx,
            n: 1,
            t: 1,
        } => format!(
            "slip39 split: 1-of-1 group offers no recovery benefit; use --group N,T with N >= 2 (toolkit policy); got group {group_idx}=1,1"
        ),
        BadGroupSpec { group_idx, n, t } => format!(
            "slip39 split: --group N,T requires 1 <= T <= N <= 16; got group {group_idx}={n},{t}"
        ),
        BadIterationExponent(got) => format!(
            "slip39 split: --iteration-exponent must be 0..=15 (4-bit field); got {got}"
        ),
        IdentifierMismatch => "slip39 combine: shares disagree on identifier; shares must come from the same secret".to_string(),
        IterationExponentMismatch => "slip39 combine: shares disagree on iteration-exponent".to_string(),
        InvalidChecksum { share_idx } => format!(
            "slip39 combine: share at position {} has invalid SLIP-39 checksum (RS1024)", share_idx + 1
        ),
        UnknownWord { share_idx, word_idx } => format!(
            "slip39 combine: share at position {}: word at position {} not in SLIP-39 wordlist", share_idx + 1, word_idx + 1
        ),
        DigestVerificationFailed => "slip39 combine: reconstructed master digest mismatch — a share was substituted, corrupted, or the shares do not reconstruct the intended secret; this check runs BEFORE passphrase decryption and does NOT verify --passphrase (a wrong --passphrase still exits 0 with a different, incorrect master)".to_string(),
        InsufficientShares {
            group_idx,
            needed,
            got,
        } => {
            if group_idx == GROUP_LEVEL_SENTINEL {
                format!("slip39 combine: insufficient shares for group <groups>: need {needed}, got {got}")
            } else {
                format!("slip39 combine: insufficient shares for group {group_idx}: need {needed}, got {got}")
            }
        }
        TooManyShares { keep } => {
            let numbers: Vec<String> = keep.iter().map(|i| (i + 1).to_string()).collect();
            let list = match numbers.split_last() {
                Some((last, [])) => format!("share {last}"),
                Some((last, rest)) => format!("shares {} and {last}", rest.join(", ")),
                None => String::new(),
            };
            format!(
                "slip39 combine: too many shares: combine takes exactly as many as are needed. Leave the others out and give only {list}, counted in the order you gave them"
            )
        }
        GroupThresholdMismatch => "slip39 combine: shares disagree on group_threshold".to_string(),
        GroupCountMismatch => "slip39 combine: shares disagree on group_count".to_string(),
        DuplicateMemberIndex {
            group_idx,
            member_idx,
        } => format!(
            "slip39 combine: duplicate member index {member_idx} in group {group_idx}"
        ),
        InvalidPadding { share_idx } => format!(
            "slip39 combine: share at position {} has non-zero padding bits (encoding violation)", share_idx + 1
        ),
        EmptyShares => "slip39 combine: at least one share required".to_string(),
        InvalidShareValueLength { share_idx, got } => format!(
            "slip39 combine: share at position {} has value length {got} (must be 16/20/24/28/32 bytes)", share_idx + 1
        ),
        ShareValueLengthMismatch => "slip39 combine: shares disagree on value length".to_string(),
        ExtendableMismatch => "slip39 combine: shares disagree on the extendable bit".to_string(),
        GroupThresholdExceedsCount {
            share_idx,
            threshold,
            count,
        } => format!(
            "slip39 combine: share at position {}: group_threshold {threshold} exceeds group_count {count}", share_idx + 1
        ),
        MemberThresholdMismatch => "slip39 combine: shares within a group disagree on member_threshold".to_string(),
    };
    if is_setting {
        ToolkitError::Usage(msg)
    } else {
        ToolkitError::BadInput(msg)
    }
}

// ============================================================
// JSON envelope structs (SPEC §2.3; field order is part of the schema
// per SPEC §4 G4 SHA-pin + R0 N4 fold).
// ============================================================

#[derive(serde::Serialize)]
struct SplitJson<'a> {
    schema_version: &'static str,
    operation: &'static str,
    identifier: u16,
    iteration_exponent: u8,
    group_threshold: u8,
    groups: Vec<SplitGroupEntry<'a>>,
}

#[derive(serde::Serialize)]
struct SplitGroupEntry<'a> {
    member_count: u8,
    member_threshold: u8,
    // `shares` is intentionally LAST per R0 N4 fold (mirrors
    // `seed_xor.rs::SplitJson::shares` field-order precedent).
    shares: Vec<&'a str>,
}

#[derive(serde::Serialize)]
struct CombineJson<'a> {
    schema_version: &'static str,
    operation: &'static str,
    identifier: u16,
    iteration_exponent: u8,
    output_shape: &'static str,
    phrase: Option<&'a str>,
    entropy_hex: Option<&'a str>,
}

fn write_split_json(
    path: &std::path::Path,
    args: &Slip39SplitArgs,
    share_groups: &[Vec<Share>],
    rendered: &[Vec<zeroize::Zeroizing<String>>],
) -> Result<(), ToolkitError> {
    // Identifier is consistent across all shares in a single split.
    let identifier = share_groups[0][0].identifier;
    let groups: Vec<SplitGroupEntry> = args
        .group
        .iter()
        .zip(rendered.iter())
        .map(|((n, t), r_g)| SplitGroupEntry {
            member_count: *n,
            member_threshold: *t,
            shares: r_g.iter().map(|s| s.as_str()).collect(),
        })
        .collect();
    let envelope = SplitJson {
        schema_version: "1",
        operation: "split",
        identifier,
        iteration_exponent: args.iteration_exponent,
        group_threshold: args.group_threshold,
        groups,
    };
    let body = serde_json::to_string(&envelope)
        .map_err(|e| ToolkitError::Internal(format!("--json-out serialize: {e}")))?;
    crate::output_file::write_new_file("--json-out", &path.to_string_lossy(), &body)?;
    Ok(())
}

fn write_combine_json(
    path: &std::path::Path,
    identifier: u16,
    iteration_exponent: u8,
    to: Slip39ToShape,
    output: &str,
) -> Result<(), ToolkitError> {
    let (output_shape, phrase, entropy_hex) = match to {
        Slip39ToShape::Phrase => ("phrase", Some(output), None),
        Slip39ToShape::Entropy => ("entropy", None, Some(output)),
    };
    let envelope = CombineJson {
        schema_version: "1",
        operation: "combine",
        identifier,
        iteration_exponent,
        output_shape,
        phrase,
        entropy_hex,
    };
    let body = serde_json::to_string(&envelope)
        .map_err(|e| ToolkitError::Internal(format!("--json-out serialize: {e}")))?;
    crate::stdio_alias::write_private(path, body.as_bytes()).map_err(|e| {
        ToolkitError::IoFailure(format!("--json-out write {}: {e}", path.display()))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_group_spec_accepts_canonical_shape() {
        assert_eq!(parse_group_spec("3,2").unwrap(), (3, 2));
        assert_eq!(parse_group_spec("16,16").unwrap(), (16, 16));
        assert_eq!(parse_group_spec("1,1").unwrap(), (1, 1));
    }

    #[test]
    fn parse_group_spec_rejects_missing_comma() {
        let err = parse_group_spec("32").unwrap_err();
        assert!(err.contains("member_count"), "got: {err}");
    }

    #[test]
    fn parse_group_spec_rejects_non_numeric() {
        assert!(parse_group_spec("a,2").is_err());
        assert!(parse_group_spec("2,b").is_err());
    }
}
