//! `mnemonic xpub-search account-of-descriptor` — P2 mode.
//!
//! SPEC: plan §4 (P2 account-of-descriptor).
//! - Seed-intake mutex (reused from P1): --phrase / --phrase-stdin / --ms1 /
//!   --ms1-stdin / positional (ms1 HRP only).
//! - Descriptor-intake polymorphism (NET-NEW): literal-xpub / md1 / BIP-388
//!   JSON shapes via auto-detect; explicit `--descriptor-from <node>=<value>`
//!   override; toolkit-@N refused.
//! - Per-cosigner search over the candidate path set; collect all matches.
//! - JSON envelope: `{"schema_version":"1","mode":"account-of-descriptor", ...}`
//!   with `matched_cosigners` array.

use super::account_search::match_descriptor_against_seed;
use super::candidate_paths::build_candidate_paths;
use super::descriptor_intake::{
    intake_from_descriptor_value, intake_from_explicit_form, DescriptorShape,
};
use super::seed_intake::{resolve_seed, SeedIntakeArgs};
use super::{XpubSearchEnvelope, XpubSearchJson};
use crate::derive_slot::derive_master_seed;
use crate::error::{BitcoinErrorKind, ToolkitError};
use crate::language::CliLanguage;
use crate::network::CliNetwork;
use bitcoin::bip32::Xpriv;
use clap::Args;
use serde::Serialize;
use std::io::{Read, Write};
use zeroize::Zeroizing;

#[derive(Args, Debug)]
pub struct AccountOfDescriptorArgs {
    /// Master BIP-39 phrase: `@env:VAR` reads it from an environment
    /// variable. Written out it is refused (exit 8) unless
    /// `--allow-argv-secret` is given; or use --phrase-stdin.
    #[arg(
        long,
        value_name = "PHRASE",
        conflicts_with_all = ["phrase_stdin", "ms1", "ms1_stdin"],
    )]
    pub phrase: Option<String>,

    /// Read master BIP-39 phrase from stdin.
    #[arg(
        long,
        conflicts_with_all = ["phrase", "ms1", "ms1_stdin"],
    )]
    pub phrase_stdin: bool,

    /// ms1 card carrying BIP-39 entropy: `@env:VAR` reads it from an
    /// environment variable. Written out it is taken with a warning, for it
    /// stays in the shell history; or use --ms1-stdin.
    #[arg(
        long,
        value_name = "MS1",
        conflicts_with_all = ["phrase", "phrase_stdin", "ms1_stdin"],
    )]
    pub ms1: Option<String>,

    /// Read ms1 card from stdin (single chunk).
    #[arg(
        long,
        conflicts_with_all = ["phrase", "phrase_stdin", "ms1"],
    )]
    pub ms1_stdin: bool,

    /// BIP-39 passphrase. `-` reads it from stdin (same as
    /// `--passphrase-stdin`); `@env:VAR` reads it from an environment
    /// variable. Any other value is refused (exit 8) unless
    /// `--allow-argv-secret` is given: other programs and the shell history
    /// see the command line.
    #[arg(long, conflicts_with = "passphrase_stdin")]
    pub passphrase: Option<String>,

    /// Read BIP-39 passphrase from stdin (NULL-byte-preserving; single trailing
    /// newline stripped).
    #[arg(long, conflicts_with = "passphrase")]
    pub passphrase_stdin: bool,

    /// Use the passphrase exactly as given, also when it begins or ends with a
    /// space. Without this flag spaces, tabs and a byte-order mark at its ends
    /// are removed, and a note says so.
    #[arg(long = "passphrase-exact")]
    pub passphrase_exact: bool,

    /// Wallet descriptor. Shape is auto-detected (BIP-388 JSON, md1 card,
    /// or literal-xpub descriptor). Toolkit `@N`-placeholder descriptors are
    /// refused (synthetic xpubs are non-searchable). Use
    /// `--descriptor-from <node>=<value>` to disambiguate when auto-detect
    /// picks the wrong shape.
    #[arg(long, value_name = "VALUE", conflicts_with = "descriptor_from")]
    pub descriptor: Option<String>,

    /// Explicit-form descriptor input: `<node>=<value>` where `<node>` is one
    /// of `literal` / `md1` / `bip388`. `<value>` is a literal string, or `-`
    /// to read from stdin (one chunk per line for md1; single string
    /// otherwise).
    #[arg(long, value_name = "NODE=VALUE", conflicts_with = "descriptor")]
    pub descriptor_from: Option<String>,

    /// BIP-39 wordlist language. Defaults to english.
    #[arg(long, default_value = "english")]
    pub language: CliLanguage,

    /// Network selector. Defaults to mainnet.
    #[arg(long, default_value = "mainnet")]
    pub network: CliNetwork,

    /// Lower bound of account-index iteration (inclusive). Default 0.
    #[arg(long, default_value_t = 0)]
    pub min_account: u32,

    /// Window size starting at `--min-account` (default 20).
    #[arg(long, default_value_t = 20)]
    pub number_of_accounts: u32,

    /// Optional upper bound. Effective end is
    /// `max(min_account + number_of_accounts, max_account + 1)`. Every account
    /// in the window must be below 2147483648 (2^31).
    #[arg(long)]
    pub max_account: Option<u32>,

    /// Additional derivation path pattern. Repeatable. The literal token
    /// `account'` (or `account`) is substituted with each iterated account
    /// index. Patterns without an `account` token are searched once at the
    /// literal path. Hardened steps take `'` or `h`; a pattern that is not a
    /// path is refused (exit 2).
    #[arg(long, value_name = "PATH")]
    pub add_path: Vec<String>,

    /// Emit a JSON envelope on stdout instead of the text-form report.
    #[arg(long)]
    pub json: bool,

    /// Go on when an origin path's coin type (0h or 1h) disagrees with its key or the network; the output is for the run's network, every path is kept as written, and a warning is printed each time.
    #[arg(long = "allow-coin-type-mismatch", alias = "accept-coin-type-mismatch")]
    pub accept_coin_type_mismatch: bool,

    /// Positional ms1 card (HRP-autodetect). BIP-39 phrase text is NOT
    /// accepted positionally (no HRP for autodetect) — use --phrase /
    /// --phrase-stdin.
    #[arg(
        value_name = "MS1",
        num_args = 0..,
        conflicts_with_all = ["phrase", "phrase_stdin", "ms1", "ms1_stdin"],
        required_unless_present_any = ["phrase", "phrase_stdin", "ms1", "ms1_stdin"],
    )]
    pub positional: Vec<String>,
}

impl SeedIntakeArgs for AccountOfDescriptorArgs {
    fn phrase(&self) -> Option<&str> {
        self.phrase.as_deref()
    }
    fn phrase_stdin(&self) -> bool {
        self.phrase_stdin
    }
    fn ms1(&self) -> Option<&str> {
        self.ms1.as_deref()
    }
    fn ms1_stdin(&self) -> bool {
        self.ms1_stdin
    }
    fn positional(&self) -> &[String] {
        &self.positional
    }
    fn language(&self) -> CliLanguage {
        self.language
    }
}

/// Per-mode JSON body for account-of-descriptor.
///
/// v0.29.0 SemVer-minor wire-shape break: converted from struct to tagged
/// enum. `#[serde(tag = "result")]` emits `"result": "match"` /
/// `"result": "no_match"`. The `matched_cosigners` field moves to the `Match`
/// variant only; `NoMatch` carries envelope-scope fields.
/// Closes FOLLOWUP `xpub-search-result-type-level-invariant-blocked-on-wire-shape-evolution`.
#[derive(Debug, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum AccountOfDescriptorResult {
    /// Match: matched cosigner positions populated.
    Match {
        /// Matched cosigners (non-empty).
        matched_cosigners: Vec<MatchedCosignerJson>,
        /// Total cosigner positions in the descriptor.
        cosigners_total: usize,
        /// Number of candidates exhausted per cosigner.
        searched_count_per_cosigner: usize,
        /// Detected descriptor shape.
        descriptor_shape: DescriptorShape,
        /// Cosigners flagged as unspendable internal key (taproot NUMS sentinel).
        unspendable_internal_keys: Vec<usize>,
    },
    /// No match: envelope-scope fields preserved; matched_cosigners absent.
    NoMatch {
        /// Total cosigner positions in the descriptor.
        cosigners_total: usize,
        /// Number of candidates exhausted per cosigner.
        searched_count_per_cosigner: usize,
        /// Detected descriptor shape.
        descriptor_shape: DescriptorShape,
        /// Cosigners flagged as unspendable internal key.
        unspendable_internal_keys: Vec<usize>,
    },
}

#[derive(Debug, Serialize)]
pub struct MatchedCosignerJson {
    pub cosigner_index: usize,
    pub path: String,
    pub template: String,
    pub account: Option<u32>,
}

/// Construct an `AccountOfDescriptorResult::Match` variant.
pub(super) fn build_account_match(
    matched_cosigners: Vec<MatchedCosignerJson>,
    cosigners_total: usize,
    searched_count_per_cosigner: usize,
    descriptor_shape: DescriptorShape,
    unspendable_internal_keys: Vec<usize>,
) -> AccountOfDescriptorResult {
    AccountOfDescriptorResult::Match {
        matched_cosigners,
        cosigners_total,
        searched_count_per_cosigner,
        descriptor_shape,
        unspendable_internal_keys,
    }
}

/// Construct an `AccountOfDescriptorResult::NoMatch` variant.
pub(super) fn build_account_no_match(
    cosigners_total: usize,
    searched_count_per_cosigner: usize,
    descriptor_shape: DescriptorShape,
    unspendable_internal_keys: Vec<usize>,
) -> AccountOfDescriptorResult {
    AccountOfDescriptorResult::NoMatch {
        cosigners_total,
        searched_count_per_cosigner,
        descriptor_shape,
        unspendable_internal_keys,
    }
}

pub fn run_account_of_descriptor<R: Read, W: Write, E: Write>(
    args: &AccountOfDescriptorArgs,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
    no_auto_repair: bool,
) -> Result<u8, ToolkitError> {
    crate::passphrase_input::reading_verb();
    super::candidate_paths::check_account_window(
        args.min_account,
        args.number_of_accounts,
        args.max_account,
    )?;
    super::candidate_paths::check_add_paths(
        "account-of-descriptor",
        args.min_account,
        args.number_of_accounts,
        args.max_account,
        &args.add_path,
    )?;
    // F-687: one stdin per invocation. Before this, `--phrase-stdin
    // --passphrase-stdin` let the seed read drain stdin and searched with the
    // EMPTY passphrase (a false "no match", exit 4).
    crate::passphrase_input::refuse_second_stdin(&[
        (
            args.phrase_stdin || args.ms1_stdin,
            "--phrase-stdin/--ms1-stdin",
        ),
        (
            crate::passphrase_input::reads_stdin(args.passphrase.as_deref(), args.passphrase_stdin),
            crate::passphrase_input::stdin_spelling(args.passphrase_stdin),
        ),
        (
            args.descriptor_from
                .as_deref()
                .is_some_and(|s| s.ends_with("=-")),
            "--descriptor-from <node>=-",
        ),
    ])?;
    // Mutex: --descriptor xor --descriptor-from.
    if args.descriptor.is_none() && args.descriptor_from.is_none() {
        return Err(ToolkitError::Usage(
            "supply --descriptor <value> or --descriptor-from <node>=<value>".into(),
        ));
    }
    // For per-mode design, deduce account window first so default-path
    // inference + candidate range are uniformly parameterized.
    let candidates = build_candidate_paths(
        args.min_account,
        args.number_of_accounts,
        args.max_account,
        &args.add_path,
        args.network,
    );
    let searched_count = candidates.len();

    // 1) Resolve descriptor intake. Note: this MUST run before
    //    `resolve_seed` consumes `stdin`, since `--descriptor-from md1=-`
    //    also reads from stdin. Both consuming stdin would be ambiguous;
    //    by convention if `--descriptor-from <node>=-` is the requested
    //    descriptor route, the seed intake cannot also be a stdin form.
    //    (clap's conflict-graph doesn't model this; the user gets a
    //    "stdin already drained" empty-payload error on the second read
    //    if they try to combine them.)
    let descriptor_intake = if let Some(spec) = &args.descriptor_from {
        let (node, value) = spec.split_once('=').ok_or_else(|| {
            ToolkitError::BadInput("--descriptor-from expects <node>=<value> form".into())
        })?;
        intake_from_explicit_form(node, value, args.network, args.min_account, stdin, stderr)?
    } else {
        let value = args.descriptor.as_deref().expect("checked above");
        intake_from_descriptor_value(value, args.network, args.min_account, stderr)?
    };

    // The network rule (Spec B R8a.20): the descriptor's keys and origin
    // coin types against the run (`--network`, default mainnet), before any
    // search; `--descriptor-from` too.
    {
        let mut input = crate::network_rule::Input::new(
            crate::network_rule::RunNet::from_defaulted(args.network),
            descriptor_intake.rule_sources.clone(),
            crate::network_rule::Thing::Descriptor,
        );
        input.accept_coin_type = args.accept_coin_type_mismatch;
        crate::network_rule::enforce(&input, stderr)?;
    }

    // 2) Resolve seed intake.
    let mnemonic = resolve_seed(args, stdin, stdout, stderr, no_auto_repair)?;

    // 3) Resolve passphrase (mirrors path_of_xpub.rs:178-198).
    // F-687: the one `--passphrase` rule (`-` = stdin, `@env:VAR` = env,
    // anything else literal + one stderr note).
    crate::passphrase_input::emit_argv_note(
        args.passphrase.as_deref(),
        args.passphrase_stdin,
        stderr,
    );
    let passphrase: Zeroizing<String> = crate::passphrase_input::resolve_for_reading(
        args.passphrase.as_deref(),
        args.passphrase_stdin,
        args.passphrase_exact,
        stdin,
        stderr,
    )?
    .0;
    let _passphrase_pin = mnemonic_toolkit::mlock::pin_pages_for(passphrase.as_bytes());

    // 4) Derive master xprv.
    let seed = derive_master_seed(&mnemonic, passphrase.as_str());
    let master_xprv = Xpriv::new_master(args.network.network_kind(), &seed[..])
        .map_err(|e| ToolkitError::Bitcoin(BitcoinErrorKind::Bip32(e)))?;
    let _seed_pin = mnemonic_toolkit::mlock::pin_pages_for(&seed[..]);

    // 5) Per-cosigner search.
    let matches =
        match_descriptor_against_seed(&master_xprv, &descriptor_intake.cosigners, &candidates);

    let cosigners_total = descriptor_intake.cosigners.len();
    let unspendable: Vec<usize> = descriptor_intake
        .cosigners
        .iter()
        .filter(|c| c.is_nums)
        .map(|c| c.idx)
        .collect();

    // 6) Emit result.
    if !matches.is_empty() {
        if args.json {
            let matched_cosigners = matches
                .iter()
                .map(|m| MatchedCosignerJson {
                    cosigner_index: m.cosigner_index,
                    path: format!("m/{}", m.path),
                    template: m.template.clone(),
                    account: m.account,
                })
                .collect();
            let envelope = XpubSearchEnvelope {
                schema_version: "1",
                body: XpubSearchJson::AccountOfDescriptor(build_account_match(
                    matched_cosigners,
                    cosigners_total,
                    searched_count,
                    descriptor_intake.shape,
                    unspendable.clone(),
                )),
            };
            let body = serde_json::to_string(&envelope).map_err(|e| {
                ToolkitError::Internal(format!("account-of-descriptor JSON serialize: {e}"))
            })?;
            writeln!(stdout, "{body}").map_err(ToolkitError::Io)?;
        } else {
            for m in &matches {
                writeln!(
                    stdout,
                    "match: cosigner @{}  m/{}  (template={}, account={})",
                    m.cosigner_index,
                    m.path,
                    m.template,
                    m.account
                        .map(|a| a.to_string())
                        .unwrap_or_else(|| "n/a".to_string()),
                )
                .map_err(ToolkitError::Io)?;
            }
            writeln!(
                stdout,
                "cosigners total: {cosigners_total}; matched: {}",
                matches.len()
            )
            .map_err(ToolkitError::Io)?;
            writeln!(
                stdout,
                "searched: {searched_count} candidates × {cosigners_total} cosigners"
            )
            .map_err(ToolkitError::Io)?;
        }
        Ok(0)
    } else {
        if args.json {
            let envelope = XpubSearchEnvelope {
                schema_version: "1",
                body: XpubSearchJson::AccountOfDescriptor(build_account_no_match(
                    cosigners_total,
                    searched_count,
                    descriptor_intake.shape,
                    unspendable,
                )),
            };
            let body = serde_json::to_string(&envelope).map_err(|e| {
                ToolkitError::Internal(format!("account-of-descriptor JSON serialize: {e}"))
            })?;
            writeln!(stdout, "{body}").map_err(ToolkitError::Io)?;
        }
        Err(ToolkitError::XpubSearchNoMatch {
            mode: "account-of-descriptor",
            searched: searched_count.saturating_mul(cosigners_total.max(1)),
        })
    }
}
