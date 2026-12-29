//! `mnemonic seed-xor` subcommand — Coldcard-compatible BIP-39 ↔ BIP-39
//! all-or-nothing XOR-based seed splitter.
//!
//! Realizes `design/SPEC_seed_xor_v0_12_0.md` §2.2. Two sub-subcommands:
//!   - `split`: master phrase → N XOR shares (each a valid BIP-39 phrase).
//!   - `combine`: N shares → master phrase.
//!
//! Cycle A/B discipline rails:
//!   - argv-leakage advisory via `secret_in_argv_warning` for inline secrets
//!   - `Zeroizing<String>` for parsed inputs
//!   - mlock Site 1 pins on parsed entropy bytes
//!   - new K-of-N stdout-on-TTY advisory class (first toolkit use)
//!   - `--json-out` written as a new owner-only file (`output_file::write_new_file`)

use crate::cmd::convert::{parse_from_input, FromInput, NodeType};
use crate::error::ToolkitError;
use crate::language::CliLanguage;
use crate::secret_advisory::secret_in_argv_warning;
use bip39::Mnemonic;
use clap::{Args, Subcommand};
use mnemonic_toolkit::seed_xor::{
    seed_xor_combine, seed_xor_split, seed_xor_split_deterministic, SeedXorError,
};
use std::io::{Read, Write};

#[derive(Args, Debug)]
pub struct SeedXorArgs {
    #[command(subcommand)]
    pub command: SeedXorCommand,
}

#[derive(Subcommand, Debug)]
pub enum SeedXorCommand {
    /// Split a BIP-39 phrase into N XOR shares (each a valid BIP-39 phrase).
    Split(SeedXorSplitArgs),
    /// Combine N XOR shares back into a BIP-39 phrase.
    Combine(SeedXorCombineArgs),
}

#[derive(Args, Debug, Clone)]
pub struct SeedXorSplitArgs {
    /// The master seed as `phrase=`, `entropy=`, `ms1=` or `seedqr=`.
    ///
    /// `-` as the value reads it from stdin, `@env:VAR` from a variable. Written
    /// out here, an ms1 is taken with a warning and the others are refused
    /// (exit 8) unless `--allow-argv-secret` is given: other programs and the
    /// shell history see the command line.
    /// The shares are in the language of an ms1 card that has one.
    #[arg(
        long = "from",
        value_name = crate::seed_from::VALUE_NAME,
        value_parser = parse_from_input,
        required = true,
    )]
    pub from: FromInput,

    /// Number of shares to emit. Must be >= 2.
    #[arg(long = "shares", required = true)]
    pub shares: usize,

    /// BIP-39 language of input + output. Defaults to english.
    #[arg(long = "language", default_value = "english")]
    pub language: CliLanguage,

    /// Use Coldcard's SHA256d-deterministic share generation instead of
    /// the OS CSPRNG. Required for byte-equal Coldcard hardware interop.
    #[arg(long = "deterministic-from-master")]
    pub deterministic_from_master: bool,

    /// Side-effect: write a versioned JSON envelope to this path.
    #[arg(long = "json-out", value_name = "PATH")]
    pub json_out: Option<std::path::PathBuf>,
}

#[derive(Args, Debug, Clone)]
pub struct SeedXorCombineArgs {
    /// Share phrase as `phrase=-` (stdin) or `phrase=@env:VAR`. Repeating; at
    /// most ONE may be `phrase=-` (single stdin per invocation). An inline
    /// `phrase=<value>` on argv is REFUSED (argv is public) unless the global
    /// `--allow-argv-secret` is given.
    #[arg(
        long = "share",
        action = clap::ArgAction::Append,
        value_parser = parse_from_input,
        required = true,
    )]
    pub share: Vec<FromInput>,

    /// Asserted share count. Must equal the number of `--share` flags.
    #[arg(long = "shares", required = true)]
    pub shares: usize,

    /// BIP-39 language of inputs + output. Defaults to english.
    #[arg(long = "language", default_value = "english")]
    pub language: CliLanguage,

    /// Side-effect: write a versioned JSON envelope to this path.
    #[arg(long = "json-out", value_name = "PATH")]
    pub json_out: Option<std::path::PathBuf>,
}

pub fn run<R: Read, W: Write, E: Write>(
    args: &SeedXorArgs,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    match &args.command {
        SeedXorCommand::Split(a) => {
            // v0.26.0 §3 — resolve `@env:<VAR>` sentinels on `--from`
            // before downstream consumption; a kind that holds no seed is
            // refused after the resolution.
            // bh-tk-I5 (R-1, R-3): stdin and the argv advisory are judged on
            // the value as written, before resolution.
            let from_dash = a.from.value == "-";
            let from_inline = !from_dash && !crate::env_sentinel::is_private_ref(&a.from.value);
            let owned_a;
            let a = if crate::env_sentinel::is_private_ref(&a.from.value) {
                owned_a = resolve_split_env_sentinels(a)?;
                &owned_a
            } else {
                a
            };
            run_split(a, from_dash, from_inline, stdin, stdout, stderr)
        }
        SeedXorCommand::Combine(a) => {
            // Argv-leakage advisory per-occurrence for inline share values,
            // judged on the value AS TYPED (`-` and `@env:VAR` are private).
            for sh in &a.share {
                if sh.value != "-" && !crate::env_sentinel::is_private_ref(&sh.value) {
                    // An `ms1=` share is named by the flag as typed, so the
                    // value-shape warning that already covers it (Q5, §3.2
                    // item 4) suppresses this line.
                    let flag = if sh.node.as_str() == "ms1" {
                        "--share ms1="
                    } else {
                        "--share phrase="
                    };
                    secret_in_argv_warning(stderr, flag, "--share phrase=-");
                }
            }
            // v0.26.0 §3 — resolve `@env:<VAR>` sentinels on `--share`
            // values (all are `phrase=` secret-bearing per row 8).
            // bh-tk-I5 (R-1, R-2): stdin shares are those written as `-`.
            let share_dash: Vec<bool> = a.share.iter().map(|s| s.value == "-").collect();
            let owned_a;
            let a = if a
                .share
                .iter()
                .any(|s| crate::env_sentinel::is_private_ref(&s.value))
            {
                owned_a = resolve_combine_env_sentinels(a)?;
                &owned_a
            } else {
                a
            };
            run_combine(a, &share_dash, stdin, stdout, stderr)
        }
    }
}

fn resolve_split_env_sentinels(args: &SeedXorSplitArgs) -> Result<SeedXorSplitArgs, ToolkitError> {
    use crate::env_sentinel::resolve_env_var_sentinel;
    let mut owned = args.clone();
    // Every kind that holds a seed is accepted; another is refused below, and
    // the sentinel is resolved here so that refusal still fires with the
    // post-resolution value, which preserves user-facing behavior.
    let flag = format!("--from {}=", owned.from.node.as_str());
    owned.from.value = resolve_env_var_sentinel(&owned.from.value, &flag)?;
    Ok(owned)
}

fn resolve_combine_env_sentinels(
    args: &SeedXorCombineArgs,
) -> Result<SeedXorCombineArgs, ToolkitError> {
    use crate::env_sentinel::resolve_env_var_sentinel;
    let mut owned = args.clone();
    for sh in owned.share.iter_mut() {
        let flag = format!("--share {}=", sh.node.as_str());
        sh.value = resolve_env_var_sentinel(&sh.value, &flag)?;
    }
    Ok(owned)
}

fn run_split<R: Read, W: Write, E: Write>(
    args: &SeedXorSplitArgs,
    from_dash: bool,
    from_inline: bool,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    crate::seed_from::require_seed(args.from.node, "seed-xor split")?;

    // R2 (review I6): `--shares` is a setting, judged from argv alone, so it
    // is checked before the phrase is read (64 whatever the input).
    if args.shares < mnemonic_toolkit::seed_xor::MIN_SHARES {
        return Err(map_seed_xor_error(SeedXorError::TooFewShares {
            got: args.shares,
            min: mnemonic_toolkit::seed_xor::MIN_SHARES,
        }));
    }

    if from_inline {
        let flag = format!("--from {}=", args.from.node.as_str());
        secret_in_argv_warning(stderr, &flag, &format!("{flag}-"));
    }

    let from_value: zeroize::Zeroizing<String> = if from_dash {
        crate::passphrase_input::read_seed_input(stdin)?
    } else {
        zeroize::Zeroizing::new(args.from.value.clone())
    };
    let _pin_from = mnemonic_toolkit::mlock::pin_pages_for(from_value.as_bytes());
    let crate::seed_from::Seed {
        phrase: master_phrase,
        language,
        ..
    } = crate::seed_from::seed(
        args.from.node,
        &from_value,
        crate::seed_from::typed_language(args.language),
    )?;
    let _pin_master = mnemonic_toolkit::mlock::pin_pages_for(master_phrase.as_bytes());

    let lang: bip39::Language = language.into();
    let mnemonic = Mnemonic::parse_in(lang, master_phrase.as_str()).map_err(ToolkitError::Bip39)?;

    let word_count = mnemonic.word_count();
    if !matches!(word_count, 12 | 15 | 18 | 21 | 24) {
        return Err(ToolkitError::BadInput(format!(
            "seed-xor split: phrase must be 12/15/18/21/24 words; got {word_count}",
        )));
    }

    let entropy: zeroize::Zeroizing<Vec<u8>> =
        crate::derive_slot::entropy_in_language(&mnemonic, lang);
    let _pin_entropy = mnemonic_toolkit::mlock::pin_pages_for(entropy.as_slice());

    let shares_bytes = if args.deterministic_from_master {
        seed_xor_split_deterministic(entropy.as_slice(), args.shares).map_err(map_seed_xor_error)?
    } else {
        let mut rng = rand_core::OsRng;
        seed_xor_split(entropy.as_slice(), args.shares, &mut rng).map_err(map_seed_xor_error)?
    };

    // Per-share BIP-39 checksum recompute via Mnemonic::from_entropy_in.
    let share_phrases: Vec<zeroize::Zeroizing<String>> = shares_bytes
        .iter()
        .map(|s| {
            Mnemonic::from_entropy_in(lang, s.as_slice())
                .map(|m| zeroize::Zeroizing::new(m.to_string()))
                .map_err(ToolkitError::Bip39)
        })
        .collect::<Result<Vec<_>, _>>()?;

    // --json-out is written before any share reaches stdout: a refusal or write failure
    // leaves stdout empty (FIX_cc1205_tk_outputs_restore review r1 I1).
    if let Some(path) = &args.json_out {
        write_split_json(
            path,
            language.human_name(),
            word_count,
            args.deterministic_from_master,
            &share_phrases,
        )?;
    }

    for phrase in &share_phrases {
        writeln!(stdout, "{}", phrase.as_str())
            .map_err(|e| ToolkitError::IoFailure(format!("stdout write: {e}")))?;
    }

    // SPEC §2.6 row 5 — deterministic + 15/21 toolkit-only advisory.
    if args.deterministic_from_master && matches!(word_count, 15 | 21) {
        let _ = writeln!(
            stderr,
            "warning: --deterministic-from-master with {word_count}-word input is toolkit-only — \
             Coldcard's xor_seed.py natively supports 12/18/24 only; resulting shares will NOT \
             round-trip a Coldcard device. For Coldcard interop, use 12/18/24-word input.",
        );
    }

    // SPEC §2.6 row 2 — emit class advisory unconditionally (TTY gate dropped, Cycle B P1).
    // Addendum with the bespoke safety clause follows the unified line.
    if !share_phrases.is_empty() {
        crate::secret_advisory::emit_output_class_advisory(
            crate::secret_advisory::OutputClass::PrivateKeyMaterial,
            stderr,
        );
        let _ = writeln!(
            stderr,
            "warning: Seed XOR shares on stdout — each of the N={} lines is independently a complete BIP-39 phrase; ALL N shares are required to reconstruct the master; distribute them to N separate locations; do not paste this output into a single untrusted tool. Substitution of a wrong-but-valid-BIP-39 share is undetectable by Seed XOR — verify the recovered wallet's derived address before trusting it.",
            share_phrases.len(),
        );
        let _ = writeln!(
            stderr,
            "note: mark each share with its number and the count (\"1 of {}\"), and keep the wallet's master fingerprint or first address beside them. If a share is missing, the others still combine to a valid phrase, but of another wallet, and no program can notice it.",
            share_phrases.len(),
        );
        let _ = writeln!(stderr, "{}", crate::cmd::ms_shares::PASSPHRASE_NOTE);
    }

    Ok(0)
}

fn run_combine<R: Read, W: Write, E: Write>(
    args: &SeedXorCombineArgs,
    share_dash: &[bool],
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    // SPEC §2.5 row 8 — non-phrase variants refuse.
    for sh in &args.share {
        if sh.node != NodeType::Phrase {
            return Err(ToolkitError::Usage(
                "seed-xor only accepts phrase=<value> or phrase=-".into(),
            ));
        }
    }

    // SPEC §2.5 row 9 — multi-stdin refusal.
    let stdin_count = share_dash.iter().filter(|d| **d).count();
    if stdin_count > 1 {
        return Err(ToolkitError::Usage(
            "seed-xor combine: at most one --share value may be `-` (single stdin per invocation)"
                .into(),
        ));
    }

    // R2 (review I6): too few shares is judged from argv alone (64), before
    // any share is read.
    if args.shares < mnemonic_toolkit::seed_xor::MIN_SHARES {
        return Err(ToolkitError::Usage(format!(
            "seed-xor combine: --shares must be >= {}; got {}",
            mnemonic_toolkit::seed_xor::MIN_SHARES,
            args.shares,
        )));
    }

    // SPEC §2.5 row 3 — cardinality assertion.
    if args.share.len() != args.shares {
        return Err(ToolkitError::Usage(format!(
            "seed-xor combine: --shares {} requires exactly {} --share arguments; got {} --share values for --shares {}",
            args.shares, args.shares, args.share.len(), args.shares,
        )));
    }

    // Resolve all shares into Zeroizing<String>.
    let mut share_strings: Vec<zeroize::Zeroizing<String>> = Vec::with_capacity(args.share.len());
    let mut stdin_consumed = false;
    for (sh, dash) in args.share.iter().zip(share_dash.iter().copied()) {
        let s = if dash {
            if stdin_consumed {
                // Defensive: already rejected by stdin_count check above, but be belt-and-suspenders.
                return Err(ToolkitError::Usage(
                    "seed-xor combine: at most one --share value may be `-` (single stdin per invocation)".into(),
                ));
            }
            stdin_consumed = true;
            crate::passphrase_input::read_seed_input(stdin)?
        } else {
            zeroize::Zeroizing::new(sh.value.clone())
        };
        let _pin = mnemonic_toolkit::mlock::pin_pages_for(s.as_bytes());
        share_strings.push(s);
    }

    let lang: bip39::Language = args.language.into();

    // Parse each as BIP-39 in the chosen language; collect entropies.
    let mut share_entropies: Vec<zeroize::Zeroizing<Vec<u8>>> =
        Vec::with_capacity(share_strings.len());
    for (i, s) in share_strings.iter().enumerate() {
        let m = Mnemonic::parse_in(lang, s.as_str()).map_err(|e| match e {
            bip39::Error::UnknownWord(idx) => ToolkitError::BadInput(format!(
                "seed-xor combine: share number {}: unknown BIP-39 word: word number {} is not in the selected wordlist (counted from 1; check spelling, case, stray punctuation, invisible characters and the wordlist language)",
                i + 1,
                idx + 1,
            )),
            other => ToolkitError::BadInput(format!(
                "seed-xor combine: share number {} has invalid BIP-39 checksum (not a parseable mnemonic in --language {}): {other}",
                i + 1,
                args.language.human_name(),
            )),
        })?;
        share_entropies.push(crate::derive_slot::entropy_in_language(&m, lang));
    }

    // SPEC §2.5 row 4 — mixed-length shares refuse.
    let lengths: Vec<usize> = share_entropies.iter().map(|e| e.len()).collect();
    let first_len = lengths[0];
    if lengths.iter().any(|&l| l != first_len) {
        let word_counts: Vec<usize> = lengths
            .iter()
            .map(|&l| entropy_bytes_to_word_count(l))
            .collect();
        return Err(ToolkitError::BadInput(format!(
            "seed-xor combine: all shares must be the same word count; got mix of {word_counts:?}",
        )));
    }

    // Library combine.
    let refs: Vec<&[u8]> = share_entropies.iter().map(|e| e.as_slice()).collect();
    let recovered = seed_xor_combine(&refs).map_err(map_seed_xor_error)?;
    let _pin_recovered = mnemonic_toolkit::mlock::pin_pages_for(recovered.as_slice());

    // Two equal shares cancel out and leave another valid phrase, with no sign of the mistake.
    // Only the all-zero test phrase splits into two equal shares, so there it is a warning.
    let equal = (1..share_entropies.len()).find_map(|i| {
        let first = share_entropies[..i]
            .iter()
            .position(|s| *s == share_entropies[i])?;
        Some((first + 1, i + 1))
    });
    if recovered.iter().all(|b| *b == 0) {
        let _ = writeln!(
            stderr,
            "warning: seed-xor combine: the shares cancel out to the all-zero phrase, which belongs to no real wallet. One share was probably given twice, or one is wrong: check them, and do not use this phrase.",
        );
    } else if let Some((first, second)) = equal {
        return Err(ToolkitError::BadInput(format!(
            "seed-xor combine: share number {first} and share number {second} are the same phrase, and two equal shares cancel out. Give each of the N different shares once",
        )));
    }

    // Convert recovered entropy back to BIP-39 phrase in the same language.
    let phrase = Mnemonic::from_entropy_in(lang, recovered.as_slice())
        .map(|m| zeroize::Zeroizing::new(m.to_string()))
        .map_err(ToolkitError::Bip39)?;

    writeln!(stdout, "{}", phrase.as_str())
        .map_err(|e| ToolkitError::IoFailure(format!("stdout write: {e}")))?;

    let word_count = entropy_bytes_to_word_count(first_len);
    if let Some(path) = &args.json_out {
        let existed = crate::stdio_alias::existing_regular(path);
        write_combine_json(
            path,
            args.language.human_name(),
            word_count,
            args.share.len(),
            phrase.as_str(),
        )?;
        crate::stdio_alias::replace_notice(stderr, "--json-out", path, existed, None);
    }

    // SPEC §2.6 row 3 — emit class advisory unconditionally (TTY gate dropped, Cycle B P1).
    // Addendum with the bespoke safety clause follows the unified line.
    crate::secret_advisory::emit_output_class_advisory(
        crate::secret_advisory::OutputClass::PrivateKeyMaterial,
        stderr,
    );
    let _ = writeln!(
        stderr,
        "warning: combined phrase is secret material — Seed XOR has no authentication tag; verify the recovered wallet's expected derived address before trusting; if a share is missing, or was substituted with a wrong-but-valid one, the result will validate but derive the wrong wallet",
    );
    let _ = writeln!(stderr, "{}", crate::cmd::ms_shares::PASSPHRASE_NOTE);

    Ok(0)
}

fn entropy_bytes_to_word_count(len: usize) -> usize {
    match len {
        16 => 12,
        20 => 15,
        24 => 18,
        28 => 21,
        32 => 24,
        _ => 0,
    }
}

fn map_seed_xor_error(e: SeedXorError) -> ToolkitError {
    match e {
        SeedXorError::BadEntropyLength {
            got,
            expected_one_of,
        } => ToolkitError::BadInput(format!(
            "seed-xor: entropy length {got} bytes invalid; expected one of {expected_one_of:?}",
        )),
        SeedXorError::TooFewShares { got, min } => ToolkitError::Usage(format!(
            "seed-xor split: --shares must be >= {min}; got {got}",
        )),
        SeedXorError::MismatchedShareLengths { lengths } => ToolkitError::BadInput(format!(
            "seed-xor combine: all shares must be the same length; got mix of {lengths:?} bytes",
        )),
    }
}

#[derive(serde::Serialize)]
struct SplitJson<'a> {
    schema_version: &'static str,
    operation: &'static str,
    language: &'static str,
    word_count: usize,
    share_count: usize,
    deterministic: bool,
    shares: Vec<&'a str>,
}

#[derive(serde::Serialize)]
struct CombineJson<'a> {
    schema_version: &'static str,
    operation: &'static str,
    language: &'static str,
    word_count: usize,
    share_count: usize,
    phrase: &'a str,
}

fn write_split_json(
    path: &std::path::Path,
    language: &'static str,
    word_count: usize,
    deterministic: bool,
    share_phrases: &[zeroize::Zeroizing<String>],
) -> Result<(), ToolkitError> {
    let shares: Vec<&str> = share_phrases.iter().map(|s| s.as_str()).collect();
    let envelope = SplitJson {
        schema_version: "1",
        operation: "split",
        language,
        word_count,
        share_count: shares.len(),
        deterministic,
        shares,
    };
    let body = serde_json::to_string(&envelope)
        .map_err(|e| ToolkitError::Internal(format!("--json-out serialize: {e}")))?;
    crate::output_file::write_new_file("--json-out", &path.to_string_lossy(), &body)?;

    Ok(())
}

fn write_combine_json(
    path: &std::path::Path,
    language: &'static str,
    word_count: usize,
    share_count: usize,
    phrase: &str,
) -> Result<(), ToolkitError> {
    let envelope = CombineJson {
        schema_version: "1",
        operation: "combine",
        language,
        word_count,
        share_count,
        phrase,
    };
    let body = serde_json::to_string(&envelope)
        .map_err(|e| ToolkitError::Internal(format!("--json-out serialize: {e}")))?;
    crate::stdio_alias::write_private(path, body.as_bytes()).map_err(|e| {
        ToolkitError::IoFailure(format!("--json-out write {}: {e}", path.display()))
    })?;
    Ok(())
}
