//! `mnemonic verify-bundle` subcommand.
//!
//! Realizes SPEC §2.2 + §5.4. Both full and watch-only emit the
//! fixed 9-element `checks` array in SPEC §5.4 order; watch-only
//! marks entropy + path-rederivation `skipped` (SPEC §2.2.2). Check
//! failures stay in §5.4 with `result: "mismatch"` per the §5.4
//! routing rule (only pre-decode failures escape to the §5.5 error
//! envelope).

use crate::cause::{self, Passphrase};
use crate::error::ToolkitError;
use crate::format::{chunk_set_id_extract, FailClass, VerifyBundleJson, VerifyCheck};
use crate::language::CliLanguage;
use crate::network::CliNetwork;
use crate::parse::MultisigPathFamily;
use crate::slot_input::SlotInput;
use crate::template::CliTemplate;
use clap::Args;
use mnemonic_toolkit::mlock::pin_pages_for;
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Args, Debug, Clone)]
pub struct VerifyBundleArgs {
    #[arg(long)]
    pub network: CliNetwork,

    /// Named wallet scheme (single-sig BIP-44/49/84/86 derivation schemes, or the
    /// BIP-388 common multisig schemes). Mutually-required-one-of with
    /// --descriptor / --descriptor-file. #28: ALSO optional when `--md1` is
    /// present — a keyless single-sig TEMPLATE md1 carries its own type (the
    /// type is read from the md1 tree); a keyed wallet-policy md1 still requires
    /// `--scheme` (guarded at runtime with a clear error, not a clap-required
    /// panic).
    // `--template` stays accepted as a hidden alias (renamed 2026-11-26).
    #[arg(
        id = "scheme", long = "scheme", value_name = "SCHEME", alias = "template",
        required_unless_present_any = ["descriptor", "descriptor_file", "md1", "bundle_json", "extra_strings"]
    )]
    pub template: Option<CliTemplate>,

    /// User-supplied descriptor (v0.3 §5.7 verify-bundle re-parse path).
    #[arg(long, conflicts_with = "descriptor_file")]
    pub descriptor: Option<String>,

    /// User-supplied descriptor file (single-line UTF-8). `-` reads stdin; a file named `-` is `./-`.
    #[arg(long = "descriptor-file")]
    pub descriptor_file: Option<PathBuf>,

    #[arg(long)]
    pub language: Option<CliLanguage>,

    /// BIP-39 mnemonic-extension passphrase used during the original
    /// `mnemonic bundle` emission. Empty (default) is the common case. `-`
    /// reads it from stdin (same as `--passphrase-stdin`); `@env:VAR` reads
    /// it from an environment variable. Any other value is refused (exit 8)
    /// unless `--allow-argv-secret` is given: other programs and the shell
    /// history see the command line.
    #[arg(long)]
    pub passphrase: Option<String>,

    /// SPEC v0.9.0 §1 item 1 — read `--passphrase` from stdin (raw,
    /// preserving NULL bytes; strips a single trailing `\r?\n`).
    /// Mutually exclusive with `--passphrase` AND with any
    /// `--slot @N.<secret>=-` (single stdin per invocation).
    /// Mirrors `convert.rs:181` precedent.
    #[arg(long = "passphrase-stdin", conflicts_with = "passphrase")]
    pub passphrase_stdin: bool,

    /// Use the passphrase exactly as given, also when it begins or ends with a
    /// space. Without this flag spaces, tabs and a byte-order mark at its ends
    /// are removed, and a note says so.
    #[arg(long = "passphrase-exact")]
    pub passphrase_exact: bool,

    /// BIP-32 account index (default 0). Non-zero values produce md1 with
    /// PathDeclPaths::Divergent per SPEC §4.2.
    #[arg(long, default_value = "0", value_parser = crate::parse::parse_account_arg)]
    pub account: u32,

    /// The `--search-addr-min`, `--search-addr-max` and `--search-chain` flags
    /// that were typed (their defaults hide whether they were).
    #[arg(skip)]
    pub search_range_given: Vec<&'static str>,
    /// Whether `--account` was typed, set by the CLI after parsing.
    #[arg(skip)]
    pub account_given: bool,

    /// #28 phase 1 — explicit origin derivation path for verifying + recomposing
    /// the own key of a keyless single-sig or multisig TEMPLATE bundle (`bundle --md1-form=template`).
    /// Overrides the template's canonical `m/<purpose>'/<coin>'/<account>'`
    /// default with an arbitrary BIP-32 path (e.g. `m/84'/0'/7'`), mirroring
    /// `restore --origin`. Only for a keyless template bundle, refused
    /// otherwise; the supplied origin is included in the wallet-ID comparison.
    #[arg(long = "origin")]
    pub origin: Option<String>,

    /// #28 phase 1 — expected `WalletPolicyId` (hex prefix) for a keyless
    /// single-sig or multisig TEMPLATE bundle. When set, verify-bundle recomputes the
    /// `WalletPolicyId` from the completed (fully-keyed, explicit-origin)
    /// wallet and matches its leading bytes; a mismatch is reported as a failed
    /// check (overall `mismatch`, exit 1). Only meaningful for a template
    /// bundle (`bundle --md1-form=template` output); refused otherwise.
    #[arg(long = "expect-wallet-id")]
    pub expect_wallet_id: Option<String>,

    /// P4 — RANGE fallback for the OWN seed's account when the exact account is
    /// unknown: derive the own seed at every account in `0..K` and let the
    /// multisig-template OWN-ACCOUNT SUBSET-SEARCH select the account actually
    /// used (own-only — the `--cosigner` cards must be EXACT; over-supply
    /// cosigners with `--search-cosigner-subset`). NEW on verify-bundle (mirrors
    /// `restore --own-account-max`). Mutually exclusive with `--account` (clap
    /// `conflicts_with` — `--own-account-max K` ALONE passes; the scalar
    /// `--account` default is ignored). `K ≤ 256`. Threaded into the SAME shared
    /// `complete_multisig_template` engine restore uses (verify == restore).
    #[arg(long = "own-account-max", conflicts_with = "account")]
    pub own_account_max: Option<u32>,

    /// P4 — OPT-IN bounded cosigner-subset search. By default (OFF) a multisig
    /// template completion requires the supplied `--cosigner` cards to be EXACT
    /// (own-only — over-supplying cosigners refuses). With this flag the operator
    /// MAY over-supply `--cosigner` cards (unsure which/how many cosigners
    /// belong); the search resolves the correct cosigner subset too. NEW on
    /// verify-bundle (mirrors `restore --search-cosigner-subset`). The space
    /// grows, so a LONGER `--expect-wallet-id` prefix may be needed; bounded by
    /// the §6 hard ceiling. Mutually exclusive with
    /// `--cosigner @N=`. Threaded into the SAME shared completion engine restore
    /// uses (verify == restore).
    #[arg(long = "search-cosigner-subset")]
    pub search_cosigner_subset: bool,

    /// #28 phase 2 — the operator's OWN seed for completing a keyless multisig
    /// (or general policy) TEMPLATE bundle (`bundle --md1-form=template`, n≥2).
    /// Same grammar and semantics as `restore --from` (an `ms1=`, `phrase=`,
    /// `entropy=` or `seedqr=` source; `@env:VAR` or stdin supported). REQUIRED to
    /// complete a multisig template (the template carries no keys); refused for a
    /// single-sig template or a bundle that has its keys. The own key is derived
    /// at `--account` (a single own account for verify; multi-own-account
    /// completion is restore-only this cycle) honoring `--origin`.
    #[arg(long = "from")]
    pub from: Option<String>,

    /// #28 phase 2 — an UNASSIGNED cosigner key (`mk1`/xpub) for completing a
    /// keyless MULTISIG / general TEMPLATE bundle; repeat per cosigner card. Same
    /// grammar + semantics as `restore --cosigner`: the bare form is search-
    /// placed; `@N=<mk1|xpub>` assigns it explicitly. The mk1 carries each
    /// cosigner's origin. Only meaningful with `--from` + a keyless multisig
    /// template; refused otherwise. (Distinct from `--mk1`, which supplies the
    /// engraved key cards, each compared with the wallet.)
    #[arg(long = "cosigner")]
    pub cosigner: Vec<String>,

    /// #28 phase 2 — a known receive (or change) ADDRESS of the wallet; triggers
    /// ADDRESS-SEARCH for a multisig template completion (mirrors
    /// `restore --search-address`). Recommended over `--expect-wallet-id`
    /// (full-scriptPubKey match). A `multi` and a `sortedmulti` wallet of the
    /// same keys can share an address.
    // SPEC §3.7 — MUTUALLY EXCLUSIVE with `--expect-wallet-id`, on BOTH surfaces.
    //
    // Before this, supplying both was accepted and the address was SILENTLY
    // IGNORED: the dispatch is `if id_search { .. } else if addr_search { .. }`,
    // so the id search simply won. The live demo taught "USE BOTH TOGETHER …
    // together the answer is fully determined", which that dispatch falsifies.
    // Refusing is the small fix; honouring both is a larger change and is not in
    // this cycle's scope.
    #[arg(long = "search-address", conflicts_with = "expect_wallet_id")]
    pub search_address: Option<String>,

    /// #28 phase 2 — inclusive lower address index for `--search-address`
    /// (default 0; mirrors `restore`).
    #[arg(long = "search-addr-min", default_value_t = 0)]
    pub search_addr_min: u32,

    /// #28 phase 2 — exclusive upper address index for `--search-address`
    /// (default 20; mirrors `restore`).
    #[arg(long = "search-addr-max", default_value_t = 20)]
    pub search_addr_max: u32,

    /// #28 phase 2 — which BIP-32 change-chain branch(es) `--search-address`
    /// scans: `receive` (0, default), `change` (1), or `both` (mirrors
    /// `restore`).
    #[arg(long = "search-chain", value_enum, default_value_t = crate::cmd::restore::CliSearchChain::Receive)]
    pub search_chain: crate::cmd::restore::CliSearchChain,

    /// DEPRECATED and IGNORED since v0.99.0 (as on `restore`) — accepted so
    /// existing scripts do not fail on an unknown flag, but it changes nothing.
    /// There is no search-time ceiling any more: the completion declares its
    /// estimate and reports progress instead (Ctrl-C stops it). Still parses a
    /// humantime duration (e.g. `2h`, `90min`) when a search runs.
    #[arg(long = "allow-search-time", alias = "accept-search-time")]
    pub accept_search_time: Option<String>,

    /// Per-slot `ms1` card(s) to verify. Single-sig: supply once
    /// (`--ms1 <s>`). Multisig: repeat per slot — `--ms1 <s1>
    /// --ms1 <s2>` for full-path. For watch-only cosigners, two
    /// equivalent forms are accepted per SPEC §5.8 (v0.25.1 restored
    /// the empty-string sentinel that v0.24.0 §2.C.1 accidentally
    /// broke): (1) **flag omission** — supply `--ms1` only for the
    /// full-path cosigners; positional vec naturally stops at the
    /// last full-path index (`--ms1 <s0>` skips cosigners 1+). Works
    /// only for trailing cosigners. (2) **empty-string sentinel
    /// `--ms1 ""`** — each `""` value marks the positionally-aligned
    /// cosigner as watch-only; required for middle-cosigner skips
    /// (`--ms1 <s0> --ms1 "" --ms1 <s2>`); emits a one-line stderr
    /// NOTICE per skipped cosigner. Mutually exclusive with
    /// `--bundle-json`. `--ms1 -` reads ONE ms1 from stdin (at most one per
    /// invocation; on a terminal it prompts `Enter ms1:` and shows what you type);
    /// stdin that is empty or only separators is refused, never read as the
    /// watch-only `""`. An inline card on argv is used as given, with a warning
    /// that it is now in your shell history; use `--ms1 -` or `--ms1 @env:VAR`.
    #[arg(long, action = clap::ArgAction::Append, conflicts_with = "bundle_json")]
    pub ms1: Vec<String>,

    /// The `mk1` xpub card(s) to verify. Single-sig: one `--mk1`.
    /// Multisig: one `--mk1` per cosigner, in slot order. Mutually
    /// exclusive with `--bundle-json`.
    #[arg(long, num_args = 1.., required_unless_present_any = ["bundle_json", "extra_strings"], conflicts_with = "bundle_json")]
    pub mk1: Vec<String>,

    /// The `md1` wallet-policy card(s) to verify. Single-sig
    /// templates emit one md1; multisig templates emit one md1
    /// total (the policy is shared). Mutually exclusive with
    /// `--bundle-json`.
    #[arg(long, num_args = 1.., required_unless_present_any = ["bundle_json", "extra_strings"], conflicts_with = "bundle_json")]
    pub md1: Vec<String>,

    /// v0.4.3 Phase Q: read supplied ms1/mk1/md1 cards from a JSON envelope
    /// file (the output of `bundle --json`). Mutually exclusive with the
    /// explicit --ms1/--mk1/--md1 triplet. Re-derivation flags (`--slot`)
    /// are STILL required to compute the expected bundle. `-` reads stdin; a file named `-` is `./-`.
    #[arg(long = "bundle-json", conflicts_with_all = ["ms1", "mk1", "md1"])]
    pub bundle_json: Option<PathBuf>,

    /// Emit a single JSON object on stdout instead of the multi-line
    /// `OK / mismatch` text form. The JSON envelope includes
    /// per-slot match details for multisig verifications.
    #[arg(long)]
    pub json: bool,

    /// v0.2 multisig path family (default: bip87).
    #[arg(long = "multisig-path-family", value_enum)]
    pub multisig_path_family: Option<MultisigPathFamily>,

    /// v0.2 privacy mode: expect mk1 omits master fingerprint.
    #[arg(long, default_value = "false")]
    pub privacy_preserving: bool,

    /// v0.2 multisig threshold K (1 ≤ K ≤ N ≤ 16).
    #[arg(long)]
    pub threshold: Option<u8>,

    /// v0.4 unified slot input. Repeating flag — see `BundleArgs::slot`
    /// for grammar.
    #[arg(long = "slot", action = clap::ArgAction::Append, value_parser = crate::slot_input::parse_slot_input)]
    pub slot: Vec<SlotInput>,

    /// v0.24.0 §2.C.1 — positional `<STRING>...` intake. Each value
    /// self-identifies by HRP prefix (`ms1` / `mk1` / `md1`) and is routed
    /// to the same internal storage as the matching typed flag. Unknown
    /// HRPs are rejected with `ToolkitError::UnknownHrp`. Mutually
    /// exclusive with `--bundle-json` (per I3 fold — preserves the
    /// existing `--bundle-json XOR cards-group` mutex).
    #[arg(
        value_name = "STRING",
        num_args = 0..,
        conflicts_with = "bundle_json",
    )]
    pub extra_strings: Vec<String>,

    /// Go on when an origin path's coin type (0h or 1h) disagrees with its key or the network; the output is for the run's network, every path is kept as written, and a warning is printed each time.
    #[arg(long = "allow-coin-type-mismatch", alias = "accept-coin-type-mismatch")]
    pub accept_coin_type_mismatch: bool,
}

/// SPEC_versioning R23: an `ms1` or `mk1` card the version rule refuses, or an
/// `md1` card of another wire version, ends the run here, before any check row.
/// A card that fails for another reason is left to the mode, which repairs and
/// reports it.
fn refuse_unread_cards(
    args: &VerifyBundleArgs,
    stderr: &mut impl Write,
) -> Result<(), ToolkitError> {
    for s in args.ms1.iter().filter(|s| !s.is_empty()) {
        if let Err(
            e @ (ms_codec::Error::UnknownVersion { .. } | ms_codec::Error::UnknownKind { .. }),
        ) = ms_codec::decode(s)
        {
            return Err(e.into());
        }
    }
    for card in mk1_card_groups(&args.mk1) {
        if let Err(e) = mk_codec::decode(&card) {
            if crate::repair::mk_not_read(&e) {
                return Err(e.into());
            }
        }
    }
    let md1: Vec<&str> = args
        .md1
        .iter()
        .map(String::as_str)
        .filter(|s| !s.is_empty())
        .collect();
    if !md1.is_empty() {
        if let Err(e @ md_codec::Error::WireVersionMismatch { .. }) =
            crate::cmd::restore::reassemble_any_form_with_opts(
                &md1,
                md_codec::DecodeOpts::partial(),
            )
        {
            let _ = writeln!(stderr, "warning: verification stopped at the md1 version. The other cards were not verified.");
            return Err(e.into());
        }
    }
    Ok(())
}

/// The `--mk1` strings, one group per card (by chunk-set id), first seen first.
fn mk1_card_groups(mk1: &[String]) -> Vec<Vec<&str>> {
    let mut groups: Vec<Vec<&str>> = Vec::new();
    let mut index_of: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
    for s in mk1 {
        match chunk_set_id_extract(s) {
            Some(csi) => {
                let gi = *index_of.entry(csi).or_insert_with(|| {
                    groups.push(Vec::new());
                    groups.len() - 1
                });
                groups[gi].push(s.as_str());
            }
            None => groups.push(vec![s.as_str()]),
        }
    }
    groups
}

/// The network-rule sources of a verify-bundle run (Spec B unit 8a): each
/// `--mk1` card (`the mk1 card`, or `mk1 card @N` when several; N is the
/// card's position among the cards, first seen first) with its own origin
/// coin; each slot origin coin of a keyed md1 bound to the card of that slot
/// (`key @N`), else a coin with no key; the `--slot` keys. Decoding is best
/// effort (R1-M1): a card that does not decode is no source, and the mode
/// decodes, repairs and reports it as today.
fn verify_bundle_network_sources(args: &VerifyBundleArgs) -> Vec<crate::network_rule::Source> {
    use crate::network_rule::{key_coin, mk1_key_source, PathWho, Source, Who};
    let groups = mk1_card_groups(&args.mk1);
    let several = groups.len() > 1;
    let mut cards: Vec<Option<crate::network_rule::KeySource>> = groups
        .iter()
        .enumerate()
        .map(|(i, g)| {
            mk_codec::decode(g).ok().map(|card| {
                let who = if several {
                    Who::stem("mk1 card", i)
                } else {
                    Who::plain("the mk1 card")
                };
                mk1_key_source(who, &card)
            })
        })
        .collect();
    let mut loose: Vec<Source> = Vec::new();
    if !args.md1.is_empty() {
        let refs: Vec<&str> = args.md1.iter().map(|s| s.as_str()).collect();
        let decoded = crate::cmd::restore::reassemble_any_form(&refs);
        // Only a keyed wallet-policy md1 carries its origins; a keyless
        // template's origin comes from the network (B1).
        if let Some(d) = decoded.ok().filter(|d| d.is_wallet_policy()) {
            for idx in 0..d.n as usize {
                let op = d
                    .tlv
                    .origin_path_overrides
                    .as_ref()
                    .and_then(|o| o.iter().find(|(i, _)| *i as usize == idx))
                    .map(|(_, op)| op.clone())
                    .or_else(|| match &d.path_decl.paths {
                        md_codec::origin_path::PathDeclPaths::Shared(op) => Some(op.clone()),
                        md_codec::origin_path::PathDeclPaths::Divergent(v) => v.get(idx).cloned(),
                    });
                let Some(path) =
                    op.and_then(|op| crate::cmd::bundle::origin_to_derivation_path(&op).ok())
                else {
                    continue;
                };
                let Some(coin) = key_coin(PathWho::Named(Who::key(idx)), &path) else {
                    continue;
                };
                match cards.get_mut(idx).and_then(|c| c.as_mut()) {
                    Some(card) => card.coins.insert(0, coin),
                    None => loose.push(Source::Coin(coin)),
                }
            }
        }
    }
    let mut out: Vec<Source> = cards.into_iter().flatten().map(Source::Key).collect();
    out.extend(crate::network_rule::slot_sources(&args.slot));
    out.extend(loose);
    out
}

/// TX-V (Spec A §3, Spec B unit 8a; plan R1-I2, R2-M1): printed after the
/// rows when at least one row failed and every failed row is one of the four
/// network-sensitive rows (an indexed multisig name `mk1_xpub_match[1]`
/// counts as its base name). The run reaching the rows was not refused.
fn tx_v_applies(checks: &[VerifyCheck]) -> bool {
    const NETWORK_ROWS: [&str; 4] = [
        "mk1_xpub_match",
        "mk1_path_match",
        "md1_xpub_match",
        "md1_origin_match",
    ];
    // A successful comparison of both keys and paths rules out a
    // different derivation on this run. Skipped comparisons do not.
    if ["md1_xpub_match", "md1_origin_match"]
        .iter()
        .all(|name| checks.iter().any(|c| c.name == *name && c.status() == "ok"))
    {
        return false;
    }
    // A card made for the wallet of other options names that wallet: the row
    // `mk1_wallet_tie` fails with the others then, and alone it decides nothing.
    let mut failed = checks
        .iter()
        .filter(|c| !c.passed && c.name.split('[').next() != Some(crate::wallet_tie::ROW))
        .peekable();
    failed.peek().is_some()
        && failed.all(|c| {
            let base = c.name.split('[').next().unwrap_or(&c.name);
            // A row about one supplied card (another wallet's, damaged, given
            // twice, missing) says nothing about the network.
            NETWORK_ROWS.contains(&base) && !c.detail.contains("--mk1 card")
        })
}

fn emit_tx_v<E: Write>(applies: bool, args: &VerifyBundleArgs, stderr: &mut E) {
    if applies {
        let _ = writeln!(
            stderr,
            "{}",
            crate::network_rule::texts::v(&run_options(args))
        );
    }
}

/// A last line on failed rows that [`emit_tx_v`]'s does not cover: a wrong or left
/// out passphrase changes the fingerprint too, and so do another seed and the key
/// card of another wallet, which look alike from here. `last`: what else than the
/// run's own words it can be.
fn causes_note(
    checks: &[VerifyCheck],
    args: &VerifyBundleArgs,
    options: &[&str],
    last: &str,
) -> Option<String> {
    if tx_v_applies(checks) || !keys_differ(checks) {
        return None;
    }
    let passphrase = match args.from.is_some() || args.slot.iter().any(holds_a_seed) {
        true => Passphrase::of(args.passphrase.as_deref().unwrap_or_default()),
        false => Passphrase::NoSeed,
    };
    let id_fails = checks
        .iter()
        .any(|c| c.name == "wallet_id_match" && !c.passed);
    let last = match id_fails {
        true => format!("--expect-wallet-id is another wallet's, or {last}"),
        false => last.to_string(),
    };
    Some(cause::note(passphrase, options, &last))
}

/// A slot value that a passphrase goes with: words or their entropy, not a key.
fn holds_a_seed(slot: &SlotInput) -> bool {
    use crate::slot_input::SlotSubkey::{Entropy, Ms1, Phrase, Seedqr};
    matches!(slot.subkey, Phrase | Seedqr | Entropy | Ms1)
}

/// Whether a row failed that another passphrase, account, scheme or seed can make
/// fail. Not one on a card that is damaged, missing or given twice. A wallet tie
/// or id alone is no such row beside keys that are all right.
fn keys_differ(checks: &[VerifyCheck]) -> bool {
    // A path or a fingerprint alone is wrong on the card: the key is right.
    const KEY_ROWS: [&str; 4] = [
        "ms1_entropy_match",
        "mk1_xpub_match",
        "md1_xpub_match",
        "card_fingerprint_match",
    ];
    const ONE_CARD: [&str; 4] = [
        "not supplied",
        "does not decode",
        "given more than once",
        "holds the key of cosigner slot",
    ];
    let base = |c: &VerifyCheck| c.name.split('[').next().unwrap_or_default().to_string();
    let failed = |name: &str| checks.iter().any(|c| !c.passed && base(c) == name);
    let unread = checks
        .iter()
        .any(|c| !c.passed && (c.detail.contains("decode failed") || c.name == "mk1_decode"));
    let of_one_card = |c: &VerifyCheck| {
        ONE_CARD.iter().any(|said| c.detail.contains(said))
            || unread && c.detail.contains("matches no cosigner")
    };
    let key_row = checks
        .iter()
        .any(|c| !c.passed && KEY_ROWS.contains(&base(c).as_str()) && !of_one_card(c));
    let own_card_not_there = checks
        .iter()
        .any(|c| c.detail.contains("no readable --mk1 card"));
    key_row
        || own_card_not_there && failed(crate::wallet_tie::ROW)
        || failed("wallet_id_match")
            && !checks
                .iter()
                .any(|c| c.passed && base(c) == "mk1_xpub_match")
}

/// The options of a run that has a scheme or a descriptor: what [`causes_note`]
/// names beside the passphrase.
fn wallet_options(args: &VerifyBundleArgs) -> Vec<&'static str> {
    use crate::slot_input::SlotSubkey;
    let mut options = match args.descriptor.is_some() || args.descriptor_file.is_some() {
        true => vec!["the descriptor"],
        false => vec!["--account", "--scheme"],
    };
    let seeds = args.slot.iter().filter(|s| holds_a_seed(s)).count();
    let beside = |s: &&SlotInput| matches!(s.subkey, SlotSubkey::Path | SlotSubkey::Fingerprint);
    let keys = args.slot.iter().filter(|s| !beside(s)).count();
    match (seeds, keys) {
        (_, 0) => {}
        (1, 1) => options.push("the seed"),
        (n, all) if n == all => options.push("a seed"),
        _ => options.push("a --slot value"),
    }
    options
}

/// The options that describe the wallet this run compared the cards with.
fn run_options(args: &VerifyBundleArgs) -> String {
    let mut options = vec![format!("--network {}", args.network.human_name())];
    if args.privacy_preserving {
        options.push(
            "check the original BIP-39 passphrase too, including whether it was empty".into(),
        );
    }
    if args.descriptor.is_some() || args.descriptor_file.is_some() {
        options.push("the descriptor given".into());
    } else if let Some(scheme) = args.template {
        options.push(format!("--scheme {}", scheme.human_name()));
        // `--own-account-max` is read only for an md1 with no keys, whose runs
        // never reach this note: the account compared here is `--account`'s.
        options.push(format!("--account {}", args.account));
        if scheme.is_multisig() {
            let family = args.multisig_path_family.unwrap_or_default();
            options.push(format!("--multisig-path-family {}", family.human_name()));
        }
        if let Some(k) = args.threshold {
            options.push(format!("--threshold {k}"));
        }
    }
    options.join(", ")
}

/// pp-s2-1: the stdin- or `@env:`-resolved passphrase sits in a clone of this
/// struct as a plain `String`; scrub it when the struct drops.
impl Drop for VerifyBundleArgs {
    fn drop(&mut self) {
        crate::passphrase_input::scrub_passphrase(&mut self.passphrase);
    }
}

impl VerifyBundleArgs {
    fn template_unchecked(&self) -> CliTemplate {
        self.template
            .expect("template-mode dispatch contract — descriptor-mode escapes earlier")
    }
}

thread_local! {
    /// The text of `--descriptor-file -`, read from stdin once per call.
    static DASH_DESCRIPTOR: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
    /// The text of `--bundle-json -` (ms1 cards: a secret), read once per call.
    static DASH_BUNDLE_JSON: std::cell::RefCell<Option<zeroize::Zeroizing<String>>> =
        const { std::cell::RefCell::new(None) };
}

/// The one-stdin refusal label for a path flag: `<flag> -` when typed `-`,
/// else the `/dev/stdin` label.
fn dash_label<'a>(p: Option<&std::path::Path>, dash: &'a str, other: &'a str) -> &'a str {
    if p == Some(std::path::Path::new("-")) {
        dash
    } else {
        other
    }
}

pub fn run<W: Write, E: Write>(
    args: &VerifyBundleArgs,
    stdin: &mut dyn std::io::Read,
    stdout: &mut W,
    stderr: &mut E,
    no_auto_repair: bool,
) -> Result<u8, ToolkitError> {
    crate::passphrase_input::reading_verb();
    use crate::cmd::bundle::mode_text;

    // v0.22.1 D18 — TTY-conditional auto-fire. See
    // `crate::repair::resolve_no_auto_repair` (v0.25.0 §2.A D4 fold) for the
    // full public-API contract: `MNEMONIC_FORCE_TTY={0,1}` forces the gate;
    // unset → runtime `is_terminal()` detection.
    let effective_no_auto_repair = crate::repair::resolve_no_auto_repair(no_auto_repair);
    let json_context = args.json;

    // SPEC v0.9.0 §1 item 1 — argv-leakage closure. Run BEFORE bundle-json
    // intake so the advisory fires uniformly even on the synthetic-args
    // intake path. v0.26.0 §I1 fold: emit BEFORE `@env:` sentinel
    // resolution; sentinel-bearing flag values are skipped (user opted
    // into the env-var leak-mitigation channel).
    emit_secret_in_argv_advisories(args, stderr);
    // F-687: `--passphrase -` reads stdin like `--passphrase-stdin`. Decided
    // from the value as written, before `@env:` resolution below.
    let pp_reads_stdin =
        crate::passphrase_input::reads_stdin(args.passphrase.as_deref(), args.passphrase_stdin);
    let pp_origin =
        crate::passphrase_input::origin(args.passphrase.as_deref(), args.passphrase_stdin);
    // F-687 fold 1 (M1): a `--bundle-json` / `--descriptor-file` path that IS
    // stdin reads the same stream as a stdin passphrase.
    crate::passphrase_input::refuse_second_stdin(&[
        (
            pp_reads_stdin,
            crate::passphrase_input::stdin_spelling(args.passphrase_stdin),
        ),
        (
            args.bundle_json
                .as_deref()
                .is_some_and(crate::passphrase_input::path_is_stdin),
            dash_label(
                args.bundle_json.as_deref(),
                "--bundle-json -",
                "--bundle-json /dev/stdin",
            ),
        ),
        (
            args.descriptor_file
                .as_deref()
                .is_some_and(crate::passphrase_input::path_is_stdin),
            dash_label(
                args.descriptor_file.as_deref(),
                "--descriptor-file -",
                "--descriptor-file /dev/stdin",
            ),
        ),
    ])?;

    // F-689: `--ms1 -` reads the ms1 from stdin. Before, the `-` reached the
    // display-separator strip below, became `""` -- the WATCH-ONLY sentinel
    // -- and a matching bundle reported a false `mismatch`. One stdin per
    // invocation: at most one `--ms1 -`, and not beside any other stdin reader.
    let ms1_as_written: Vec<String> = args.ms1.clone();
    let ms1_dash_count = ms1_as_written.iter().filter(|v| v.as_str() == "-").count();
    if ms1_dash_count > 1 {
        return Err(ToolkitError::Usage(
            "at most one --ms1 - per invocation (single stdin per invocation)".into(),
        ));
    }
    crate::passphrase_input::refuse_second_stdin(&[
        (ms1_dash_count == 1, "--ms1 -"),
        (
            pp_reads_stdin,
            crate::passphrase_input::stdin_spelling(args.passphrase_stdin),
        ),
        (
            args.slot.iter().any(|s| s.is_stdin_sentinel()),
            "--slot @N.<secret>=-",
        ),
        // Final review (fable) M3 of the echo/stdin fix: `--from <node>=-`.
        (
            args.from.as_deref().is_some_and(|v| v.ends_with("=-")),
            "--from <source>=-",
        ),
        // F-687b fold 1 (review M3): the path-is-stdin readers the F-687
        // guard above lists.
        (
            args.bundle_json
                .as_deref()
                .is_some_and(crate::passphrase_input::path_is_stdin),
            dash_label(
                args.bundle_json.as_deref(),
                "--bundle-json -",
                "--bundle-json /dev/stdin",
            ),
        ),
        (
            args.descriptor_file
                .as_deref()
                .is_some_and(crate::passphrase_input::path_is_stdin),
            dash_label(
                args.descriptor_file.as_deref(),
                "--descriptor-file -",
                "--descriptor-file /dev/stdin",
            ),
        ),
    ])?;

    // FIX_in_dash_stdin (D2): `--bundle-json -` and `--descriptor-file -` read
    // stdin ONCE, here (at most one of them, by the refusal above). The bundle
    // holds ms1 cards, so it is a seed read: shown at a terminal (FIX_seed_visible).
    if args.bundle_json.as_deref() == Some(std::path::Path::new("-")) {
        let text = crate::passphrase_input::read_secret_multiline(stdin)?;
        DASH_BUNDLE_JSON.with(|c| *c.borrow_mut() = Some(text));
    }
    if args.descriptor_file.as_deref() == Some(std::path::Path::new("-")) {
        let mut text = String::new();
        stdin
            .read_to_string(&mut text)
            .map_err(|e| crate::error::read_error("--descriptor-file -", e))?;
        DASH_DESCRIPTOR.with(|c| *c.borrow_mut() = Some(text));
    }

    // v0.26.0 §3 — resolve `@env:<VAR>` sentinels before HRP validation
    // + downstream consumption. Owned-args shadowing keeps the diff
    // localized; clones the original `args` only if any sentinel
    // actually needed substitution.
    // bh-tk-I5 (R-1): which slots read stdin is decided from the values as
    // written, before `@env:` resolution.
    let slot_stdin_idxs = crate::slot_input::stdin_slot_positions(&args.slot);
    let env_resolved_owned;
    let args: &VerifyBundleArgs = if needs_env_sentinel_resolution(args) {
        env_resolved_owned = resolve_env_sentinels(args)?;
        &env_resolved_owned
    } else {
        args
    };

    // F-689: substitute `--ms1 -` BEFORE the separator strip (which would
    // turn `-` into the watch-only `""`). Checked on the value AS WRITTEN:
    // an `@env:` variable holding `-` was resolved above and is literal.
    let ms1_stdin_owned;
    let args: &VerifyBundleArgs = if ms1_dash_count == 1 {
        let mut a = args.clone();
        // Same reader as a stdin passphrase: a terminal gets `Enter ms1: `, the typing is
        // shown (FIX_seed_visible; a typed seed is always visible), a pipe is read to EOF.
        let raw_in = crate::passphrase_input::read_stdin_raw(&crate::passphrase_input::MS1, stdin)?;
        let read = zeroize::Zeroizing::new(raw_in.trim().to_string());
        // F-687b fold 1 (review M1): judge emptiness on what the value will
        // BECOME after the display-separator strip below -- stdin of `-` or
        // `---` would otherwise pass here and strip to the watch-only `""`.
        if crate::display_grouping::strip_display_separators(&read).is_empty() {
            return Err(ToolkitError::BadInput(
                "--ms1 -: stdin was empty or only separators (an empty --ms1 would mean a \
                 watch-only cosigner)"
                    .into(),
            ));
        }
        for (v, raw) in a.ms1.iter_mut().zip(ms1_as_written.iter()) {
            if raw == "-" {
                *v = read.to_string();
            }
        }
        ms1_stdin_owned = a;
        &ms1_stdin_owned
    } else {
        args
    };

    // mstring display-grouping (SPEC §3.2): strip display separators from the
    // --ms1/--mk1/--md1 flag values up-front (each flag value is ONE chunk, so a
    // full strip is safe) so a grouped or unbroken card both re-ingest — and the
    // stripped (canonical) form reaches decode, the forensic `supplied == expected`
    // equality, AND the `expected`/`actual` JSON fields uniformly (R0-r1 C4).
    // NOT `--bundle-json` (that path is canonical-unbroken by construction).
    let stripped_owned;
    let args: &VerifyBundleArgs = if args
        .ms1
        .iter()
        .chain(&args.mk1)
        .chain(&args.md1)
        .any(|v| v.chars().any(crate::display_grouping::is_display_separator))
    {
        let mut a = args.clone();
        let strip = crate::display_grouping::strip_display_separators;
        a.ms1 = a.ms1.iter().map(|s| strip(s)).collect();
        a.mk1 = a.mk1.iter().map(|s| strip(s)).collect();
        a.md1 = a.md1.iter().map(|s| strip(s)).collect();
        stripped_owned = a;
        &stripped_owned
    } else {
        args
    };

    // v0.24.0 §2.C.1 (D34/I5 fold) — strict per-flag HRP validation across
    // verify-bundle's typed `--ms1` / `--mk1` / `--md1` flag args. Mirrors
    // the same gate in `cmd::repair::run` + `cmd::inspect::run` so all three
    // subcommands enforce mismatched-HRP rejection uniformly (architect
    // review C1 fold — previously verify-bundle dropped through to sibling
    // codec parse errors with no flag-name attribution).
    for (idx, v) in args.ms1.iter().enumerate() {
        crate::repair::validate_flag_hrp("--ms1", "ms", v)?;
        // v0.25.1 fix: empty-string positional watch-only sentinel per SPEC §5.8.
        // Emit an expressive NOTICE so the user sees the intent (catches the
        // accidental-empty-from-unset-shell-variable footgun while preserving
        // the intentional middle / trailing-cosigner skip convention).
        if v.is_empty() {
            let _ = writeln!(
                stderr,
                "notice: cosigner[{idx}] marked watch-only via empty `--ms1` \
                 sentinel (SPEC §5.8); no seed will be derived for this slot"
            );
        }
    }
    for v in &args.mk1 {
        crate::repair::validate_flag_hrp("--mk1", "mk", v)?;
    }
    for v in &args.md1 {
        crate::repair::validate_flag_hrp("--md1", "md", v)?;
    }

    let stdin_synth;
    let args: &VerifyBundleArgs = if needs_stdin_substitution(pp_reads_stdin, &slot_stdin_idxs) {
        stdin_synth = apply_stdin_substitutions(args, stdin, pp_reads_stdin, &slot_stdin_idxs)?;
        &stdin_synth
    } else {
        args
    };
    // §6j J4: `verify-bundle` reads. Here the passphrase is in, from every
    // source, and nothing has used it yet.
    let mut read_owned = None;
    if let Some(given) = args.passphrase.as_deref() {
        let (mut left, removed) = crate::passphrase_input::as_read(
            pp_origin.as_ref(),
            args.passphrase_exact,
            zeroize::Zeroizing::new(given.to_owned()),
            stderr,
        )?;
        if removed {
            let mut a = args.clone();
            crate::passphrase_input::scrub_passphrase(&mut a.passphrase);
            a.passphrase = Some(std::mem::take(&mut *left));
            read_owned = Some(a);
        }
    }
    let args: &VerifyBundleArgs = read_owned.as_ref().unwrap_or(args);

    // v0.24.0 §2.C.1 — positional `<STRING>...` intake. Route each
    // positional value to the matching typed-flag bucket (ms1/mk1/md1)
    // by HRP prefix. Unknown HRPs return `ToolkitError::UnknownHrp`.
    // Mutually exclusive with `--bundle-json` at clap-parse time
    // (per I3 fold; `conflicts_with = "bundle_json"` on the
    // `extra_strings` arg).
    let positional_synth;
    let args: &VerifyBundleArgs = if !args.extra_strings.is_empty() {
        positional_synth = apply_positional_hrp_autodetect(args)?;
        &positional_synth
    } else {
        args
    };

    // v0.4.3 Phase Q: --bundle-json intake. Load JSON envelope, extract
    // ms1/mk1/md1 into a synthetic VerifyBundleArgs, then continue dispatch
    // as if the user had supplied --ms1/--mk1/--md1 directly.
    let synthetic_args;
    let args = if args.bundle_json.is_some() {
        synthetic_args = load_bundle_json_into_args(args)?;
        &synthetic_args
    } else {
        args
    };

    refuse_unread_cards(args, stderr)?;

    // Cycle B Phase 3a Site 1 — pin argv-string secret heap pages for the
    // remainder of the handler scope. Lands AFTER both apply_stdin_substitutions
    // and load_bundle_json_into_args returns so the pin covers the final
    // post-substitution buffers (per SPEC §4 P3a).
    let _pin_passphrase = args
        .passphrase
        .as_ref()
        .map(|p| pin_pages_for(p.as_bytes()));
    let _pin_slot_values: Vec<_> = args
        .slot
        .iter()
        .map(|s| pin_pages_for(s.value.as_bytes()))
        .collect();

    // The network rule (Spec B unit 8a): the mk1 cards' versions and every
    // origin coin type against the run, before any mode (and so before any
    // row); `--network` is required, so the run is always given.
    {
        let mut input = crate::network_rule::Input::new(
            crate::network_rule::RunNet::new(args.network, true),
            verify_bundle_network_sources(args),
            crate::network_rule::Thing::Card,
        );
        input.seed_only = true;
        input.accept_coin_type = args.accept_coin_type_mismatch;
        crate::network_rule::enforce(&input, stderr)?;
    }

    // #28 phase 1 — keyless SINGLE-SIG TEMPLATE bundle short-circuit. A
    // template-form md1 (`bundle --md1-form=template`) is keyless + single-sig +
    // canonical-origin-elided; the policy-form expected-bundle reconstruction
    // below would never match it (no md1 pubkeys to compare). The
    // dedicated path compares the cards with the template and the tie, then completes +
    // recomposes the watch-only single-sig wallet from the supplied seed
    // (`--slot @0.<secret>=` + `--account`/`--origin`). Escapes before the
    // template/descriptor dispatch (a template bundle may omit `--scheme`).
    // An `--md1` that does not decode owns its own diagnosis below; the
    // unused-`--expect-wallet-id` refusal waits until the md1 decoded (review
    // tk271 s1 I-2).
    let mut md1_decode_error = None;
    if !args.md1.is_empty() {
        let md1_refs: Vec<&str> = args.md1.iter().map(|s| s.as_str()).collect();
        // A single supplied md1 may be a NON-chunked single-payload string (bare
        // `md encode` form) OR a chunked-of-1 string. decode_md1_string dispatches
        // on the in-band chunked-flag bit (decode.rs:187-196) — a chunked-of-1
        // routes internally back to reassemble, so this is byte-identical to today
        // for chunk-form input. STRICT (default opts, NOT partial): the classify
        // gate must preserve today's routing — a dead/pathless/corrupted card still
        // fails decode here and falls through (SPEC INV-5). Fixes intake routing for
        // BOTH single-sig and multisig template cards.
        let classify = crate::cmd::restore::reassemble_any_form(&md1_refs);
        if let Ok(d) = classify {
            let is_singlesig_template = !d.is_wallet_policy()
                && d.n == 1
                && md_codec::canonical_origin::canonical_origin(&d.tree).is_some()
                && crate::synthesize::cli_template_from_tree(&d.tree).is_some();
            if is_singlesig_template {
                crate::cmd::restore::reject_unused_search_address(args.search_address.as_deref())?;
                return verify_singlesig_template(
                    &d,
                    args,
                    stdin,
                    stdout,
                    stderr,
                    json_context,
                    effective_no_auto_repair,
                );
            }
            // #28 phase 2 — keyless MULTISIG / general TEMPLATE bundle (n≥2,
            // canonical OR general — same routing as restore P3b). The supplied
            // `--from` seed + `--cosigner` keys complete a concrete watch-only
            // wallet via the SHARED completion engine; verify-bundle then asserts
            // the card↔template-id binding + surfaces the completed id/address.
            // WITHOUT `--from` this still routes here and refuses (floor 1(i)),
            // naming `--from`.
            let is_multisig_template = !d.is_wallet_policy() && d.n >= 2;
            if is_multisig_template {
                return verify_multisig_template(&d, args, stdin, stdout, stderr, json_context);
            }
            if !d.is_wallet_policy() && args.expect_wallet_id.is_some() {
                return Err(ToolkitError::Usage(
                    "--expect-wallet-id is unsupported for this keyless template. Check the original wallet policy and key cards.".into(),
                ));
            }
        } else {
            md1_decode_error = classify.err();
        }
    }

    if md1_decode_error.is_none() {
        crate::cmd::restore::reject_unused_wallet_id(args.expect_wallet_id.as_deref())?;
        crate::cmd::restore::reject_unused_search_address(args.search_address.as_deref())?;
    }

    // v0.3 descriptor-mode dispatch (escapes before template_unchecked).
    let descriptor_mode = args.descriptor.is_some() || args.descriptor_file.is_some();
    if md1_decode_error.is_none() {
        refuse_completion_flags(args)?;
    }
    if descriptor_mode && args.threshold.is_some() {
        return Err(ToolkitError::ModeViolation {
            mode: "descriptor",
            flag: "--threshold",
            message: mode_text::DESCRIPTOR_WITH_THRESHOLD,
        });
    }
    if descriptor_mode && args.multisig_path_family.is_some() {
        return Err(ToolkitError::ModeViolation {
            mode: "descriptor",
            flag: "--multisig-path-family",
            message: mode_text::DESCRIPTOR_WITH_PATH_FAMILY,
        });
    }
    if descriptor_mode && args.template.is_some() {
        return Err(ToolkitError::ModeViolation {
            mode: "descriptor",
            flag: "--scheme",
            message: mode_text::DESCRIPTOR_AND_TEMPLATE,
        });
    }
    if descriptor_mode {
        return descriptor_mode_verify_run(
            args,
            stdin,
            stdout,
            stderr,
            effective_no_auto_repair,
            json_context,
        );
    }

    // #28 — `--scheme` is now clap-optional when `--md1`/`--bundle-json`/
    // positionals are present (to allow a keyless template md1 to carry its own
    // type). The template-form short-circuit above already handled the keyless
    // single-sig template; any md1 reaching here is a keyed wallet-policy md1
    // (or a non-template keyless shape) that DOES need an explicit `--scheme`.
    if args.template.is_none() {
        // Only the missing-scheme fallback has no other route to diagnose
        // this card. Preserve the descriptor and explicit-scheme repair paths.
        if let Some(e) = md1_decode_error {
            return Err(ToolkitError::BadInput(format!("--md1 decode: {e}")));
        }
        return Err(ToolkitError::ModeInputViolation {
            mode: "verify-bundle",
            flag: "--scheme",
            message: "--scheme is required (the supplied md1 is not a keyless single-sig \
                      template that carries its own type); supply --scheme <bip44|…> or \
                      --descriptor",
        });
    }
    if args.own_account_max.is_some() {
        return Err(ToolkitError::ModeViolation{ mode:"verify-bundle", flag:"--own-account-max", message:"--own-account-max requires a keyless multisig template card. Use --account for this scheme." });
    }
    let multisig = args.template_unchecked().is_multisig();

    if args.threshold.is_some() && !multisig {
        return Err(ToolkitError::ModeViolation {
            mode: "single-sig",
            flag: "--threshold",
            message: mode_text::THRESHOLD_WITHOUT_MULTISIG,
        });
    }
    if args.multisig_path_family.is_some() && !multisig {
        return Err(ToolkitError::ModeViolation {
            mode: "single-sig",
            flag: "--multisig-path-family",
            message: mode_text::PATH_FAMILY_WITHOUT_MULTISIG,
        });
    }

    // FOLLOWUP `multisig-tr-bip48-script-type-3-policy` (bless + warn): mirror
    // the bundle/export-wallet advisory so re-deriving a taproot+bip48 bundle
    // under verify-bundle surfaces the same non-standard m/48'/.../3' notice.
    // Fires once here (template-mode only; descriptor mode escaped at the top
    // and refuses --multisig-path-family).
    if let Some(w) = args
        .template_unchecked()
        .bip48_nonstandard_script_type_warning(args.multisig_path_family.unwrap_or_default())
    {
        let _ = writeln!(stderr, "{w}");
    }

    crate::slot_input::validate_slot_set(&args.slot)?;
    let n = args
        .slot
        .iter()
        .map(|s| s.index as usize)
        .max()
        .map(|m| m + 1)
        .unwrap_or(0);
    let template_str = args.template.map(|t| t.human_name());
    let multisig_template_name = template_str.filter(|_| multisig);
    crate::bundle_unified::pre_check_threshold(args.threshold, n, multisig_template_name)?;
    if let Some(t) = args.template {
        crate::bundle_unified::pre_check_template_n(t.human_name(), t.is_multisig(), n)?;
    }

    let mut checks: Vec<VerifyCheck> = Vec::new();
    if multisig {
        run_multisig(
            args,
            &mut checks,
            stdout,
            stderr,
            effective_no_auto_repair,
            json_context,
        )?;
    } else {
        let secret_bearing_at_0 = args
            .slot
            .iter()
            .any(|s| s.index == 0 && s.subkey.is_secret_bearing());
        if secret_bearing_at_0 {
            run_full(
                args,
                &mut checks,
                stdout,
                stderr,
                effective_no_auto_repair,
                json_context,
            )?;
        } else {
            run_watch_only(
                args,
                &mut checks,
                stdout,
                stderr,
                effective_no_auto_repair,
                json_context,
            )?;
        }
    }

    let any_fail = checks.iter().any(|c| !c.passed);
    let tx_v = tx_v_applies(&checks);
    let causes = causes_note(&checks, args, &wallet_options(args), cause::CARD);
    // P2.2 (pathless partial-decode) — funds-critical verdict gate. Precedence:
    // mismatch > partial > ok (M-1). A FAILED structural check ⇒ `mismatch`
    // WINS (a structurally-wrong dead card must never read as merely partial).
    // Otherwise, if the supplied md1 decodes cleanly EXCEPT for an unresolved
    // origin, downgrade the otherwise-`ok` verdict to `partial`/exit 4 (never a
    // pass — the origin is genuinely unspecified on this backup). The gate is
    // NOT delegated to `expand` (verify-bundle's compares exclude origin and it
    // never calls `expand` on the supplied card).
    let partial_indices = if any_fail {
        Vec::new()
    } else {
        crate::cmd::md1_partial::supplied_md1_unresolved_indices(&args.md1)
    };
    let partial = !partial_indices.is_empty();
    let result = if any_fail {
        "mismatch"
    } else if partial {
        "partial"
    } else {
        "ok"
    };

    let code = verdict_exit_code(&checks, partial);
    if args.json {
        let json = VerifyBundleJson {
            schema_version: "4",
            result,
            partial: partial.then(|| {
                crate::format::PartialDecodeInfo::missing_explicit_origin(partial_indices.clone())
            }),
            checks,
        };
        serde_json::to_writer(&mut *stdout, &json)
            .map_err(|e| ToolkitError::Io(std::io::Error::from(e)))?;
        writeln!(stdout).map_err(ToolkitError::Io)?;
    } else {
        for c in &checks {
            writeln!(stdout, "{}", c.line()).map_err(ToolkitError::Io)?;
        }
        writeln!(
            stdout,
            "result: {}{}",
            result,
            not_compared(result, &checks)
        )
        .map_err(ToolkitError::Io)?;
    }
    emit_tx_v(tx_v, args, stderr);
    if let Some(note) = causes {
        writeln!(stderr, "{note}").map_err(ToolkitError::Io)?;
    }
    if partial {
        crate::cmd::md1_partial::emit_partial_stderr_note(&partial_indices, stderr);
    }

    Ok(code)
}

/// #28 phase 1 — verify + recompose a keyless SINGLE-SIG TEMPLATE bundle.
///
/// The supplied md1 (`d`, already reassembled + classified) is keyless,
/// single-sig, canonical-origin-elided. We:
///  1. derive the type from the md1 tree, resolve the seed slot
///     (`--slot @0.<secret>=`) to the keyed xpub (+ `--account`/`--origin`);
///  2. re-synthesize the EXPECTED bundle in TEMPLATE form and compare the
///     supplied md1/mk1/ms1 against it — a card swap or a
///     policy/template cross-mix fails;
///  3. recompose the concrete watch-only single-sig wallet (descriptor +
///     first-receive) and print it;
///  4. honor `--expect-wallet-id` (D7 recompute-and-match).
///
/// A seed slot is REQUIRED (the template is keyless — without the seed there is
/// no wallet to recompose); a missing `--slot @0.<secret>=` is refused.
/// A template bundle's verify reads a flag or refuses it: none that `restore`
/// refuses passes unread.
fn refuse_unread_template_flags(
    d: &md_codec::Descriptor,
    args: &VerifyBundleArgs,
) -> Result<(), ToolkitError> {
    use crate::cmd::restore::{
        check_template_scheme, check_template_threshold, refuse_unread_flags,
    };
    check_template_scheme(d, args.template)?;
    let descriptor = [
        ("--descriptor", args.descriptor.is_some()),
        ("--descriptor-file", args.descriptor_file.is_some()),
    ];
    let family = [(
        "--multisig-path-family",
        args.multisig_path_family.is_some(),
    )];
    if d.n == 1 {
        let kind = "single-sig";
        refuse_unread_flags(&descriptor, kind, "the card states the script")?;
        refuse_unread_flags(
            &[("--cosigner", !args.cosigner.is_empty())],
            kind,
            "the key card is given with --mk1",
        )?;
        refuse_unread_flags(
            &[("--from", args.from.is_some())],
            kind,
            "the seed is given with --slot @0.<phrase|ms1|entropy|seedqr>=",
        )?;
        refuse_unread_flags(&family, kind, "this wallet has one key")?;
        let search = [
            ("--threshold", args.threshold.is_some()),
            ("--own-account-max", args.own_account_max.is_some()),
            ("--search-cosigner-subset", args.search_cosigner_subset),
            ("--allow-search-time", args.accept_search_time.is_some()),
        ];
        refuse_unread_flags(&search, kind, "this wallet has one key and runs no search")?;
        if let Some(flag) = args.search_range_given.first() {
            refuse_unread_flags(
                &[(flag, true)],
                kind,
                "this wallet has one key and runs no search",
            )?;
        }
        return Ok(());
    }
    check_template_threshold(d, args.threshold)?;
    let kind = "multisig";
    refuse_unread_flags(&descriptor, kind, "the card states the script")?;
    refuse_unread_flags(&family, kind, "the card and the key cards state the paths")?;
    refuse_unread_flags(
        &[("--slot", !args.slot.is_empty())],
        kind,
        "the seed is given with --from",
    )
}

fn verify_singlesig_template<W: Write, E: Write>(
    d: &md_codec::Descriptor,
    args: &VerifyBundleArgs,
    _stdin: &mut dyn std::io::Read,
    stdout: &mut W,
    stderr: &mut E,
    json_context: bool,
    no_auto_repair: bool,
) -> Result<u8, ToolkitError> {
    use crate::synthesize::ResolvedSlot;

    let template = crate::synthesize::cli_template_from_tree(&d.tree)
        .ok_or_else(|| ToolkitError::BadInput("template md1 tree is not single-sig".into()))?;
    refuse_unread_template_flags(d, args)?;
    crate::cmd::restore::check_declared_coin_types(
        d,
        args.network,
        true,
        args.accept_coin_type_mismatch,
        stderr,
    )?;
    // The card's path is the one checked, as restore uses it: `--origin` or a
    // typed `--account` that names another is refused.
    let card_path = crate::cmd::restore::card_path_of(d)?;
    let card_states_path = card_path.is_some();

    // Require a secret-bearing @0 slot (the seed).
    let secret_bearing_at_0 = args
        .slot
        .iter()
        .any(|s| s.index == 0 && s.subkey.is_secret_bearing());
    if !secret_bearing_at_0 {
        return Err(ToolkitError::ModeInputViolation {
            mode: "verify-bundle",
            flag: "--md1",
            message: "verifying a keyless single-sig TEMPLATE bundle requires the seed \
                      (`--slot @0.phrase=…` / `.ms1=` / `.entropy=` / `.seedqr=`) to recompose \
                      the watch-only wallet — the template carries no key",
        });
    }

    // Resolve the seed slot → keyed xpub at the template origin (+ account).
    let (resolved, _signals) = crate::cmd::bundle::resolve_slots(
        &args.slot,
        template,
        args.network,
        args.account,
        args.language,
        args.passphrase.as_deref(),
        args.multisig_path_family.unwrap_or_default(),
    )?;
    let canonical_slot = resolved
        .first()
        .ok_or_else(|| ToolkitError::BadInput("no @0 slot resolved".into()))?;

    // #28 phase 1 (R0 I2) — `--origin` override. Mirrors `restore --origin`: the
    // template is account/origin-agnostic (byte-identical md1), so a custom
    // origin is supplied at verify time. Re-derive the seed slot's xpub at the
    // explicit BIP-32 path (via the SAME `derive_bip32_from_entropy_at_path`
    // wrapper restore uses) so the recompose + the expected-bundle card
    // comparison both reflect the override origin. The canonical-account
    // `resolve_slots` result is used when `--origin` is absent.
    let typed_origin = match args.origin.as_deref() {
        Some(origin_str) => Some(
            crate::cmd::restore::parse_origin_text(origin_str)
                .map_err(|e| ToolkitError::BadInput(format!("--origin {origin_str}: {e}")))?,
        ),
        None => None,
    };
    if let Some(card) = &card_path {
        if let Some(typed) = typed_origin.as_ref().filter(|o| *o != card) {
            return Err(crate::cmd::restore::card_path_conflict(
                card, "--origin", typed,
            ));
        }
        if args.account_given {
            let typed = template.derivation_path(args.network, args.account);
            if typed != *card {
                return Err(crate::cmd::restore::card_path_conflict(
                    card,
                    "--account",
                    &typed,
                ));
            }
        }
    }
    if card_path.is_none()
        && args.account_given
        && typed_origin
            .as_ref()
            .is_some_and(|path| *path != template.derivation_path(args.network, args.account))
    {
        return Err(ToolkitError::ModeViolation {
            mode: "verify-bundle",
            flag: "--account",
            message:
                "--origin gives the whole path, account included. Drop --account or drop --origin.",
        });
    }
    let origin_slot: Option<ResolvedSlot> = match typed_origin.or(card_path) {
        Some(path) => {
            let entropy = canonical_slot.entropy.as_ref().ok_or_else(|| {
                ToolkitError::Usage(
                    "verify-bundle --origin requires a secret-bearing seed slot (the override \
                     re-derives the key at the supplied path)"
                        .into(),
                )
            })?;
            let passphrase = args.passphrase.as_deref().unwrap_or("");
            let derive_language: bip39::Language = canonical_slot
                .language
                .unwrap_or_else(|| args.language.unwrap_or_default().into());
            let acct = crate::derive_slot::derive_bip32_from_entropy_at_path(
                entropy,
                passphrase,
                derive_language,
                args.network,
                &path,
            )?;
            Some(ResolvedSlot {
                xpub: acct.account_xpub,
                fingerprint: acct.master_fingerprint,
                path: acct.account_path.clone(),
                entropy: None,
                master_xpub: None,
                language: None,
                _entropy_pin: None,
            })
        }
        None => None,
    };
    // The effective slot + single-element resolved vec for card-synthesis: the
    // override slot when `--origin` is set, else the canonical resolution.
    let resolved_for_synth: Vec<ResolvedSlot> = match &origin_slot {
        Some(s) => vec![s.clone()],
        None => resolved.clone(),
    };
    let slot: &ResolvedSlot = origin_slot.as_ref().unwrap_or(canonical_slot);

    // (2) Re-synthesize the EXPECTED bundle in TEMPLATE form; compare cards.
    let expected = crate::synthesize::synthesize_unified(
        &resolved_for_synth,
        template,
        1,
        args.network,
        args.privacy_preserving,
        args.language.unwrap_or_default().into(),
        crate::synthesize::Md1Form::Template,
        crate::wallet_tie::CardTie::None,
    )?;
    // Compare by CONTENT-ID, not raw strings: a non-chunked supplied md1 can never
    // string-equal the chunk-form synthesized expected, yet decodes to the SAME
    // descriptor. compute_md1_encoding_id hashes encode_payload (chunk/HRP/checksum-
    // agnostic, but sensitive to all descriptor content) — the faithful minimal
    // relaxation of byte-identity (SPEC §2.2/INV-3/INV-4). `d` is the already-decoded
    // supplied card; `expected.md1` is toolkit-generated chunk-form (mirror :2902-2904).
    let expected_md1_refs: Vec<&str> = expected.md1.iter().map(String::as_str).collect();
    let mut d_expected = md_codec::chunk::reassemble(&expected_md1_refs)?;
    // A card written before the path was kept states none: it is compared
    // without one.
    if md_codec::canonicalize::expand_per_at_n(d)?[0]
        .origin_path
        .components
        .is_empty()
    {
        d_expected.path_decl = d.path_decl.clone();
    }
    // The synthesized template declares no fingerprint. A declared one that
    // holds is compared by `card_fingerprint_match`; one that does not also
    // fails the card comparison.
    // A watch-only `--slot @0.xpub=` with no fingerprint has 00000000.
    let declared_fp = crate::cmd::restore::card_fingerprints(d)[0];
    let fp_held = declared_fp
        .is_none_or(|card| slot.fingerprint == card || slot.fingerprint == Default::default());
    if fp_held {
        d_expected.tlv.fingerprints = d.tlv.fingerprints.clone();
    }
    let md1_match =
        md_codec::compute_md1_encoding_id(d)? == md_codec::compute_md1_encoding_id(&d_expected)?;
    // The key card by what it decodes to, too: capitals and the order of the
    // strings do not make another card.
    let supplied_mk1: Vec<&str> = args.mk1.iter().map(String::as_str).collect();
    let key_card = crate::repair::decode_mk1(&supplied_mk1);
    let mut checks: Vec<VerifyCheck> = Vec::new();
    // FIX #37: a supplied --ms1 is checked against the canonical seed slot's
    // card (`resolved`, which carries the entropy even under --origin).
    // Every supplied card, not only the first.
    if args.ms1.iter().any(|m| !m.is_empty()) {
        let expected_seed = crate::synthesize::synthesize_unified(
            &resolved,
            template,
            1,
            args.network,
            args.privacy_preserving,
            args.language.unwrap_or_default().into(),
            crate::synthesize::Md1Form::Template,
            crate::wallet_tie::CardTie::None,
        )?;
        let expected_ms1 = expected_seed.ms1.first().map(String::as_str).unwrap_or("");
        for (k, card) in args.ms1.iter().enumerate() {
            if card.is_empty() {
                continue;
            }
            let mut rows = ms1_card_checks(card, expected_ms1, no_auto_repair);
            if args.ms1.len() > 1 {
                name_ms1_card(&mut rows, k);
            }
            checks.extend(rows);
        }
    } else {
        writeln!(stderr, "{NO_SEED_CARD_CHECKED}").map_err(ToolkitError::Io)?;
    }
    checks.push(VerifyCheck {
        name: "md1_template_match".into(),
        failure: FailClass::No,
        passed: md1_match,
        detail: if md1_match {
            "supplied md1 matches the expected keyless single-sig template".into()
        } else {
            "supplied md1 does NOT match the expected template for this seed/type".into()
        },
        ..Default::default()
    });
    if let Some(card) = declared_fp {
        let got = if canonical_slot.entropy.is_some() {
            format!("this seed gives {}", slot.fingerprint)
        } else {
            format!("the --slot key has {}", slot.fingerprint)
        };
        let unknown = slot.fingerprint == Default::default();
        let unchecked = format!(
            "skipped: --md1 declares master fingerprint {card} for @0, and the --slot key states \
             none, so it could not be checked"
        );
        checks.push(VerifyCheck {
            name: "card_fingerprint_match".into(),
            failure: FailClass::No,
            passed: fp_held,
            decode_error: unknown.then(|| unchecked.clone()),
            detail: if unknown {
                unchecked.clone()
            } else if fp_held {
                "the key has the master fingerprint --md1 declares for @0".into()
            } else {
                crate::cmd::restore::card_fingerprint_sentence(card, 0, &got)
            },
            ..Default::default()
        });
    }
    match &key_card {
        Ok(card) => {
            // The key, its fingerprint and its path: the tie of the card says
            // nothing of them, and an untied card has none.
            let crate::format::MkField::Single(chunks) = &expected.mk1 else {
                return Err(ToolkitError::Internal(
                    "verify-bundle: a wallet of one key has several key cards".into(),
                ));
            };
            let chunks: Vec<&str> = chunks.iter().map(String::as_str).collect();
            checks.extend(key_card_rows(&mk_codec::decode(&chunks)?, card));
            let wallet = crate::synthesize::keyed_singlesig_descriptor(template, slot);
            checks.extend(crate::wallet_tie::bundle_rows(
                md_codec::compute_wallet_tie(&wallet),
                &[(None, Ok(&card.wallet_ties[..]))],
            ));
        }
        Err(e) => {
            let e = crate::friendly::friendly_mk_codec(e);
            checks.push(VerifyCheck {
                name: "mk1_decode".into(),
                failure: FailClass::No,
                passed: false,
                detail: e.clone(),
                decode_error: Some(e),
                ..Default::default()
            });
        }
    }

    // (3) Recompose the concrete watch-only wallet.
    let descriptor = crate::wallet_export::build_descriptor_string(
        template,
        std::slice::from_ref(slot),
        1,
        None,
    )?;
    let secp = bitcoin::secp256k1::Secp256k1::verification_only();
    let script_type = crate::cmd::convert::script_type_from_template(template)
        .expect("single-sig template has a script type");
    let chain = bitcoin::bip32::ChildNumber::from_normal_idx(0).unwrap();
    let leaf = bitcoin::bip32::ChildNumber::from_normal_idx(0).unwrap();
    let dp: bitcoin::bip32::DerivationPath = vec![chain, leaf].into();
    let first_recv = slot
        .xpub
        .derive_pub(&secp, &dp)
        .map(|child| {
            crate::address_render::render_address_from_xpub(
                &secp,
                &child,
                script_type,
                args.network,
            )
        })
        .map_err(|e| ToolkitError::Bitcoin(crate::error::BitcoinErrorKind::Bip32(e)))?;

    // (4) --expect-wallet-id (D7 recompute-and-match), via the SHARED helper.
    if let Some(prefix_hex) = args.expect_wallet_id.as_deref() {
        let prefix = crate::cmd::restore::decode_wallet_id_prefix(prefix_hex)?;
        if prefix.len() < 4 {
            let _ = writeln!(
                stderr,
                "advisory: --expect-wallet-id prefix is only {} byte(s); ≥4 recommended.",
                prefix.len()
            );
        }
        let id = crate::synthesize::wallet_policy_id_for_singlesig(template, slot)?;
        let ok = id.as_bytes().len() >= prefix.len() && id.as_bytes()[..prefix.len()] == prefix[..];
        checks.push(VerifyCheck {
            name: "wallet_id_match".into(),
            failure: FailClass::No,
            passed: ok,
            detail: if ok {
                "completed wallet matches --expect-wallet-id".into()
            } else {
                "completed wallet does NOT match --expect-wallet-id".into()
            },
            ..Default::default()
        });
    }

    // ---- Emit verdict -------------------------------------------------------
    let any_fail = checks.iter().any(|c| !c.passed);
    let tx_v = tx_v_applies(&checks);
    if json_context {
        let result = if any_fail { "mismatch" } else { "ok" };
        let json = serde_json::json!({
            "result": result,
            "mode": "single-sig-template",
            "wallet_type": template.human_name(),
            "descriptor": descriptor,
            "first_receive": first_recv,
            "checks": checks.iter().map(VerifyCheck::short_json).collect::<Vec<_>>(),
        });
        writeln!(stdout, "{}", serde_json::to_string(&json).unwrap()).map_err(ToolkitError::Io)?;
    } else {
        for c in &checks {
            writeln!(stderr, "{}", c.marked_line()).map_err(ToolkitError::Io)?;
        }
        if any_fail {
            writeln!(stdout, "mismatch").map_err(ToolkitError::Io)?;
        } else {
            writeln!(
                stdout,
                "OK (single-sig template recomposed){}",
                crate::wallet_tie::not_compared(&checks)
            )
            .map_err(ToolkitError::Io)?;
            writeln!(stdout, "wallet type: {}", template.human_name()).map_err(ToolkitError::Io)?;
            writeln!(stdout, "descriptor:  {descriptor}").map_err(ToolkitError::Io)?;
            writeln!(stdout, "first recv:  {first_recv}").map_err(ToolkitError::Io)?;
        }
    }

    emit_tx_v(tx_v, args, stderr);
    // The path of the card is not in doubt.
    let path = args.origin.as_ref().map_or("--account", |_| "--origin");
    let path = (!card_states_path).then_some(path);
    // A key given with --slot is as it is, whatever the path.
    let options: Vec<&str> = match args.slot.iter().any(holds_a_seed) {
        true => path.into_iter().chain(["the seed"]).collect(),
        false => vec!["a --slot value"],
    };
    if let Some(note) = causes_note(&checks, args, &options, cause::CARD) {
        writeln!(stderr, "{note}").map_err(ToolkitError::Io)?;
    }
    Ok(verdict_exit_code(&checks, false))
}

/// What a last line `result: ok` adds when a key card's tie was not compared.
fn not_compared(result: &str, checks: &[VerifyCheck]) -> String {
    match result {
        "ok" => crate::wallet_tie::not_compared(checks),
        _ => String::new(),
    }
}

/// The key, fingerprint and path of a key card against the expected ones.
fn key_card_rows(want: &mk_codec::KeyCard, card: &mk_codec::KeyCard) -> [VerifyCheck; 3] {
    let row = |name: &str, what: &str, passed: bool, want: String, got: String| {
        let fits = if passed { "matches" } else { "does not match" };
        VerifyCheck {
            name: name.into(),
            failure: FailClass::No,
            passed,
            detail: format!("{what} {fits}"),
            diff_byte_offset: (!passed).then(|| VerifyCheck::diff_offset(&want, &got)),
            expected: (!passed).then_some(want),
            actual: (!passed).then_some(got),
            ..Default::default()
        }
    };
    let fingerprint = |c: &mk_codec::KeyCard| {
        c.origin_fingerprint
            .map(|f| f.to_string())
            .unwrap_or_default()
    };
    [
        row(
            "mk1_xpub_match",
            "xpub",
            crate::synthesize::same_xpub(&want.xpub, &card.xpub),
            want.xpub.to_string(),
            card.xpub.to_string(),
        ),
        row(
            "mk1_fingerprint_match",
            "fingerprint",
            fingerprint(want) == fingerprint(card),
            fingerprint(want),
            fingerprint(card),
        ),
        row(
            "mk1_path_match",
            "path",
            want.origin_path == card.origin_path,
            want.origin_path.to_string(),
            card.origin_path.to_string(),
        ),
    ]
}

/// `--from`, `--cosigner` and `--origin` complete a card without keys. Beside a
/// card, a descriptor or a scheme that has its keys nothing reads them, and
/// "result: ok" would seem to speak for them too.
fn refuse_completion_flags(args: &VerifyBundleArgs) -> Result<(), ToolkitError> {
    let given = [
        ("--from", args.from.is_some()),
        ("--cosigner", !args.cosigner.is_empty()),
        ("--origin", args.origin.is_some()),
    ];
    let Some((flag, _)) = given.iter().find(|(_, set)| *set) else {
        return Ok(());
    };
    let instead = match *flag {
        "--from" => {
            " To check a seed: with --scheme or an @N descriptor give --slot @N.phrase=; with a \
             descriptor that holds its keys give all the cards one by one, with --ms1, --mk1 and \
             --md1 (not --bundle-json)."
        }
        "--cosigner" => {
            " To check a cosigner's key card, give all the cards one by one, with --mk1 and --md1 \
             (not --bundle-json)."
        }
        _ => "",
    };
    Err(ToolkitError::BadInput(format!(
        "{flag} completes a template card, one without keys; nothing here is one, so {flag} would \
         not be checked. Remove {flag}.{instead}"
    )))
}

/// #28 phase 2 — verify + recompose a keyless MULTISIG / general TEMPLATE bundle.
///
/// The supplied `--md1` (`d`, already reassembled + classified keyless n≥2) is a
/// `bundle --md1-form=template` policy. We:
///  1. require `--from` (the operator's own seed — the template is keyless);
///  2. run the SAME completion engine `restore` uses
///     (`complete_multisig_template`): `--from` own slot(s) + `--cosigner` keys →
///     per-slot origin BUILD → the floors → the search → the unique key→slot
///     assignment + a fresh, fully-keyed descriptor (NEVER the carried
///     `path_decl` — the C1 invariant);
///  3. compare the cards with the recomposed wallet:
///     - `md1_template_match`: the supplied keyless `--md1`'s
///       `WalletDescriptorTemplateId` (key-invariant) equals the completed
///       wallet's — i.e. the engraved md1 IS this wallet's template;
///     - `mk1_wallet_tie[slot]`: what each supplied `--mk1` card names, the
///       wallet's own tie, another, or none. Where nothing else is compared, the
///       `--cosigner` cards too: a slot whose two cards name different wallets
///       has two rows;
///  4. recompose the watch-only wallet (descriptor + first receive) via the
///     IDENTICAL engine restore emits with (funds-safety parity);
///  5. surface the completed `WalletPolicyId` + first address as a `VerifyCheck`.
///
/// `--expect-wallet-id` / `--search-address` are consumed BY the completion
/// engine (the search target), so a UNIQUE outcome already implies the completed
/// id/address matches; on NO-MATCH / AMBIGUOUS / any floor the engine RETURNS the
/// (refuse) error (exit 2/4), never a silent OK.
fn verify_multisig_template<W: Write, E: Write>(
    d: &md_codec::Descriptor,
    args: &VerifyBundleArgs,
    stdin: &mut dyn std::io::Read,
    stdout: &mut W,
    stderr: &mut E,
    json_context: bool,
) -> Result<u8, ToolkitError> {
    refuse_unread_template_flags(d, args)?;
    use crate::cmd::restore::{
        candidate_descriptor_string, complete_multisig_template, resolve_template_completion_seed,
        MultisigCompletionCtx,
    };
    use std::str::FromStr;

    let network = args.network;

    // (1) Floor 1(i): `--from` REQUIRED + resolve the seed (SHARED with restore).
    let no_from = ToolkitError::ModeInputViolation {
        mode: "verify-bundle",
        flag: "--md1",
        message: "verifying a keyless MULTISIG TEMPLATE bundle requires the operator's own seed \
                  via --from <seed> (the template carries no keys; the seed derives your cosigner \
                  key, and --cosigner <mk1> supplies the others). Supply \
                  --from ms1=…/phrase=…/entropy=…/seedqr=…",
    };
    // F-687: `args` here is post-substitution — the passphrase is already
    // resolved (stdin read, `@env:` expanded, argv note emitted). Passing it
    // as written made the helper re-read a drained stdin (the EMPTY
    // passphrase: a false NO MATCH, exit 4) and re-emit the argv note.
    let seed = resolve_template_completion_seed(
        "verify-bundle",
        args.from.as_deref(),
        no_from,
        crate::passphrase_input::PassphraseArg::Resolved {
            value: args.passphrase.as_deref(),
            // set by `apply_stdin_substitutions` for `-` as well as the flag
            consumed_stdin: args.passphrase_stdin,
        },
        args.language,
        stdin,
        stderr,
    )?;

    // The explicit own-origin override (#28 phase-1 `--origin`, reused).
    let explicit_own_origin = match args.origin.as_deref() {
        Some(s) => Some(
            crate::cmd::restore::parse_origin_text(s)
                .map_err(|e| ToolkitError::BadInput(format!("--origin {s}: {e}")))?,
        ),
        None => None,
    };

    // (2) Build the NEUTRAL ctx + run the SHARED completion engine. For the
    // verify surface `--account` is a single own account (multi-own-account
    // completion is restore-only this cycle).
    let ctx = MultisigCompletionCtx {
        allow_mismatch: false,
        entropy: &seed.entropy,
        passphrase: &seed.passphrase,
        derive_language: seed.derive_language,
        network_given: true,
        accept_coin_type: args.accept_coin_type_mismatch,
        own_accounts: vec![args.account],
        accounts_typed: args.account_given,
        explicit_own_origin,
        cosigner_specs: &args.cosigner,
        // P4 — verify-bundle now exposes `--own-account-max` / `--search-cosigner-
        // subset` (both NEW NAMES here) and threads them into the SHARED
        // `complete_multisig_template` engine restore uses, so verify == restore
        // over the subset-search (own pool from `0..K`, the opt-in cosigner
        // stratification, the ceilings, the §5a gates — all inherited).
        // `--account` stays SCALAR on verify-bundle (own-only-via-range covers
        // the over-supply there); `own_accounts` is still the single scalar.
        own_account_max: args.own_account_max,
        search_cosigner_subset: args.search_cosigner_subset,
        expect_wallet_id: args.expect_wallet_id.clone(),
        search_address: args.search_address.clone(),
        search_addr_min: args.search_addr_min,
        search_addr_max: args.search_addr_max,
        search_chain: args.search_chain,
        accept_search_time: args.accept_search_time.clone(),
        network,
        // SPEC §5 ruling: verify-bundle NEVER enumerates. A verifier must not
        // report PASS on a list of candidate wallets, so a below-threshold
        // prefix keeps today's `PrefixTooShort` refusal here even though
        // `restore` now lists. The two surfaces share an engine but not this
        // decision.
        allow_enumerate: false,
        // verify-bundle has no --recalibrate-threads flag: it reuses whatever
        // `restore` measured, and never re-measures on a verification path.
        recalibrate_threads: false,
        // The rows `mk1_wallet_tie` below compare the key cards: those of --mk1,
        // and those of --cosigner where no id or address is compared.
        use_wallet_ties: false,
        accept_tie_mismatch: false,
    };
    // SPEC §5: verify-bundle sets `allow_enumerate: false`, so the engine cannot
    // return a candidate LIST here. The match is defensive rather than
    // decorative -- a future edit that flipped the flag would otherwise reach
    // this code path and a verifier would have to invent a verdict for a list.
    // Refuse loudly instead: an unreachable!() here would be a false PASS
    // waiting to happen.
    let outcome = match complete_multisig_template(d, &ctx, stderr)? {
        crate::cmd::restore::MultisigCompletion::Completed(o) => o,
        crate::cmd::restore::MultisigCompletion::Listed(_) => {
            return Err(ToolkitError::Internal(
                "verify-bundle received a candidate LIST from the completion engine, which it \
                 must never do (allow_enumerate is false here): a verifier cannot report a \
                 verdict on a set of candidate wallets. This is a bug -- please report it."
                    .into(),
            ));
        }
    };

    // (3) The supplied md1 is the recomposed wallet's key-invariant template.
    let completed_template_id = md_codec::compute_wallet_descriptor_template_id(&outcome.completed)
        .map_err(ToolkitError::from)?;
    let supplied_template_id =
        md_codec::compute_wallet_descriptor_template_id(d).map_err(ToolkitError::from)?;
    let md1_match = completed_template_id.as_bytes() == supplied_template_id.as_bytes();

    let mut checks: Vec<VerifyCheck> = Vec::new();
    checks.push(VerifyCheck {
        name: "md1_template_match".into(),
        failure: FailClass::No,
        passed: md1_match,
        detail: if md1_match {
            "supplied md1 matches the recomposed wallet's keyless template (WalletDescriptorTemplateId)".into()
        } else {
            "supplied md1 does NOT match the recomposed wallet's template (card mismatch or policy/template cross-mix)".into()
        },
        ..Default::default()
    });

    // The rows on the key cards' ties go here, once the cards have their slots.
    let tie_rows_at = checks.len();

    // (4) Recompose the watch-only wallet via the IDENTICAL restore engine.
    let descriptor = candidate_descriptor_string(&outcome.completed, network)?;
    let parsed = miniscript::Descriptor::<miniscript::DescriptorPublicKey>::from_str(&descriptor)
        .map_err(|e| {
        ToolkitError::DescriptorParse(format!("completed descriptor parse: {e}"))
    })?;
    crate::timelock_advisory::emit_wallet_notes_descriptor(
        &parsed,
        network != CliNetwork::Mainnet,
        crate::wallet_notes::Verb::Shows,
        stderr,
    );
    let mut receive =
        crate::derive_address::derive_receive_addresses(&parsed, 2, network.to_bitcoin_network())?
            .into_iter();
    let first_recv = receive
        .next()
        .ok_or_else(|| ToolkitError::DescriptorParse("no first receive address".into()))?;
    let second_recv = receive.next();

    // (5) Surface the completed WalletPolicyId + first address (funds-safety).
    let completed_id =
        md_codec::compute_wallet_policy_id(&outcome.completed).map_err(ToolkitError::from)?;
    let completed_id_hex = hex::encode(completed_id.as_bytes());
    checks.push(VerifyCheck {
        name: "wallet_completed".into(),
        failure: FailClass::No,
        passed: true,
        detail: format!("completed WalletPolicyId {completed_id_hex}; first receive {first_recv}"),
        ..Default::default()
    });

    // A supplied `--ms1` card (typed, or from `--bundle-json`) must hold the
    // seed of one of the wallet's keys.
    for (k, card) in args.ms1.iter().enumerate() {
        if card.is_empty() {
            continue;
        }
        let named = checks.len();
        if let Err(e) = ms_codec::decode(card) {
            checks.push(VerifyCheck {
                name: "ms1_decode".into(),
                failure: FailClass::Invalid,
                passed: false,
                detail: "ms1 does not decode".into(),
                decode_error: Some(crate::friendly::friendly_ms_codec(&e)),
                ..Default::default()
            });
            if args.ms1.len() > 1 {
                name_ms1_card(&mut checks[named..], k);
            }
            continue;
        }
        let (entropy, language) = crate::cmd::restore::resolve_seed_entropy(
            &crate::cmd::convert::NodeType::Ms1,
            card,
            args.language,
        )?;
        let slot = outcome.slot_held_by(&entropy, &seed.passphrase, language, network)?;
        checks.push(VerifyCheck {
            name: "ms1_entropy_match".into(),
            failure: FailClass::No,
            passed: slot.is_some(),
            detail: match slot {
                Some(p) => format!("the ms1 card's seed holds the key of cosigner slot @{p}"),
                None => "the ms1 card's seed holds none of the wallet's cosigner keys".into(),
            },
            ..Default::default()
        });
        if args.ms1.len() > 1 {
            name_ms1_card(&mut checks[named..], k);
        }
    }

    // Each --mk1 card must hold one of the completed wallet's keys.
    // The path and fingerprint are the placed key's, or, for a key given as a
    // bare xpub, the ones --md1 declares for the slot (a slot with no path lies
    // at the script's standard path).
    let standard = crate::cmd::bundle::canonical_origin_for_network(&d.tree, args.network);
    let declared = md_codec::canonicalize::expand_per_at_n(d).map_err(ToolkitError::from)?;
    let declared_fps = crate::cmd::restore::card_fingerprints(d);
    let mut card_of_slot: Vec<Option<usize>> = vec![None; outcome.assignment.len()];
    let groups = mk1_card_groups(&args.mk1);
    let mut placed: Vec<(usize, mk_codec::KeyCard)> = Vec::new();
    for (k, group) in groups.iter().enumerate() {
        let mut fail = |name: &str, detail: String| {
            checks.push(VerifyCheck {
                name: name.into(),
                failure: FailClass::No,
                passed: false,
                detail: format!("--mk1 card {} {detail}", k + 1),
                ..Default::default()
            })
        };
        // A string given twice is said as that, and the card is read once.
        let plain = |s: &str| s.split_whitespace().collect::<String>().to_lowercase();
        let mut once: Vec<&str> = Vec::new();
        for s in group {
            if !once.iter().any(|t| plain(t) == plain(s)) {
                once.push(s);
            }
        }
        if once.len() < group.len() {
            fail(
                "mk1_xpub_match",
                "has a string that was given more than once: give each string of a card once"
                    .into(),
            );
        }
        let card = match crate::repair::decode_mk1(&once) {
            Ok(card) => card,
            Err(e) => {
                let e = crate::friendly::friendly_mk_codec(&e);
                fail("mk1_xpub_match", format!("does not decode: {e}"));
                continue;
            }
        };
        let key65 = crate::synthesize::xpub_to_65(&card.xpub);
        let holds = |slot: &usize| outcome.pool[outcome.assignment[*slot]].key.key == key65;
        let slots = 0..card_of_slot.len();
        let free = slots
            .clone()
            .find(|n| holds(n) && card_of_slot[*n].is_none());
        let Some(slot) = free.or_else(|| slots.clone().find(holds)) else {
            fail(
                "mk1_xpub_match",
                "holds none of the wallet's cosigner keys".into(),
            );
            continue;
        };
        if let Some(first) = card_of_slot[slot] {
            fail(
                "mk1_xpub_match",
                format!(
                    "holds the key of cosigner slot @{slot}, as --mk1 card {} does",
                    first + 1
                ),
            );
            continue;
        }
        card_of_slot[slot] = Some(k);
        let key = &outcome.pool[outcome.assignment[slot]];
        let path = if key.origin.is_empty() {
            let own = &declared[slot].origin_path;
            let lies = standard.as_ref().filter(|_| own.components.is_empty());
            crate::cmd::bundle::origin_to_derivation_path(lies.unwrap_or(own))?
        } else {
            key.origin.clone()
        };
        if !path.is_empty() && card.origin_path != path {
            fail(
                "mk1_path_match",
                format!(
                    "states the path m/{} for the key of cosigner slot @{slot}, which lies at \
                     m/{path}",
                    card.origin_path
                ),
            );
        }
        let known = Some(key.fingerprint)
            .filter(|f| *f != Default::default())
            .or(declared_fps[slot]);
        let stated = card.origin_fingerprint.filter(|f| *f != Default::default());
        if known.is_none() && stated.is_some() {
            writeln!(stderr, "warning: the mk1 master fingerprint for @{slot} was not checked. Neither the supplied key nor the md1 provides a reference.").map_err(ToolkitError::Io)?;
        }
        if let (Some(known), Some(stated)) = (known, stated) {
            if known != stated {
                fail(
                    "mk1_fingerprint_match",
                    format!(
                        "states master fingerprint {stated} for the key of cosigner slot \
                         @{slot}, which has {known}"
                    ),
                );
            }
        }
        placed.push((slot, card));
    }
    // What shows that this is the user's wallet and not another one that the same
    // template also makes: an id or an address to compare with, or the cards.
    let reference_holds = match (&outcome.mode, args.expect_wallet_id.as_deref()) {
        (crate::cmd::restore::CompletionMode::Explicit, None) => false,
        (crate::cmd::restore::CompletionMode::Explicit, Some(prefix)) => {
            let len = crate::cmd::restore::decode_wallet_id_prefix(prefix)?.len();
            mnemonic_toolkit::permutation_search::validate_prefix_strength(len, 1).is_ok()
        }
        _ => true,
    };
    let mut cards: Vec<(usize, &[crate::wallet_tie::Tie])> = placed
        .iter()
        .map(|(slot, card)| (*slot, &card.wallet_ties[..]))
        .collect();
    // The key cards given with --cosigner, where nothing else is compared.
    if !reference_holds {
        for (slot, &key) in outcome.assignment.iter().enumerate() {
            if let Some(card) = &outcome.pool[key].card {
                match cards.iter().position(|(s, _)| *s == slot) {
                    None => cards.push((slot, card.ties())),
                    // The --mk1 card of the same key names no wallet; this one may.
                    Some(i) if cards[i].1.is_empty() => cards[i].1 = card.ties(),
                    // Two cards of one key that name different wallets: both get a row.
                    Some(i) if !card.ties().is_empty() && cards[i].1 != card.ties() => {
                        cards.push((slot, card.ties()));
                    }
                    Some(_) => {}
                }
            }
        }
    }
    cards.sort_by_key(|(slot, _)| *slot);
    let tie_rows = crate::wallet_tie::bundle_rows(
        md_codec::compute_wallet_tie(&outcome.completed),
        &cards
            .iter()
            .map(|(slot, ties)| (Some(*slot), Ok(*ties)))
            .collect::<Vec<_>>(),
    );
    let a_card_names_it = tie_rows
        .iter()
        .any(|row| row.passed && row.decode_error.is_none());
    // The plates of every key (`--mk1`) hold the seed's own key too.
    let vouched = reference_holds || a_card_names_it || !groups.is_empty();
    // Then the holder compares addresses, two of them as `restore` shows.
    let compare = !reference_holds && !a_card_names_it;
    let a_tie_failed = tie_rows.iter().any(|row| !row.passed);
    checks.splice(tie_rows_at..tie_rows_at, tie_rows);
    if !groups.is_empty() {
        for (slot, _) in card_of_slot.iter().enumerate().filter(|(_, c)| c.is_none()) {
            checks.push(VerifyCheck {
                name: "mk1_xpub_match".into(),
                failure: FailClass::No,
                passed: false,
                detail: format!("no readable --mk1 card holds the key of cosigner slot @{slot}"),
                ..Default::default()
            });
        }
    }

    let own_pos = outcome.own_position();

    // ---- Emit verdict (mirror verify_singlesig_template's envelope) ---------
    let any_fail = checks.iter().any(|c| !c.passed);
    let tx_v = tx_v_applies(&checks);
    if json_context {
        let result = match (any_fail, vouched) {
            (true, _) => "mismatch",
            (false, true) => "ok",
            (false, false) => "unverified",
        };
        let json = serde_json::json!({
            "result": result,
            "mode": "multisig-template",
            "wallet_policy_id": completed_id_hex,
            "own_position": own_pos,
            "descriptor": descriptor,
            "first_receive": first_recv,
            "second_receive": second_recv,
            "checks": checks.iter().map(VerifyCheck::short_json).collect::<Vec<_>>(),
        });
        writeln!(stdout, "{}", serde_json::to_string(&json).unwrap()).map_err(ToolkitError::Io)?;
    } else {
        for c in &checks {
            writeln!(stderr, "{}", c.marked_line()).map_err(ToolkitError::Io)?;
        }
        if any_fail {
            writeln!(stdout, "mismatch").map_err(ToolkitError::Io)?;
        } else {
            let verdict = if vouched { "OK" } else { "UNVERIFIED" };
            writeln!(
                stdout,
                "{verdict} (multisig template recomposed){}",
                crate::wallet_tie::not_compared(&checks)
            )
            .map_err(ToolkitError::Io)?;
            writeln!(stdout, "wallet-policy-id: {completed_id_hex}").map_err(ToolkitError::Io)?;
            writeln!(stdout, "descriptor:  {descriptor}").map_err(ToolkitError::Io)?;
            writeln!(stdout, "first recv:  {first_recv}").map_err(ToolkitError::Io)?;
            if let Some(second) = second_recv.filter(|_| compare) {
                writeln!(stdout, "second recv: {second}").map_err(ToolkitError::Io)?;
            }
            if let Some(p) = own_pos {
                writeln!(stdout, "your seed completes cosigner slot @{p}")
                    .map_err(ToolkitError::Io)?;
            }
        }
    }

    // A `multi` and a `sortedmulti` wallet of these keys can share the address
    // given, and no card says which: `restore` says so too.
    let by_address = matches!(
        outcome.mode,
        crate::cmd::restore::CompletionMode::AddressSearch
    );
    if by_address && !any_fail && !a_card_names_it {
        let apart = crate::cmd::restore::address_apart_from_twin(&descriptor, &ctx)?;
        if let Some((index, address)) = apart {
            let line = crate::wallet_tie::ACCEPTED_BY_ADDRESS;
            let note = crate::cmd::restore::apart_note(index, &address);
            writeln!(stderr, "warning: {line}\n{note}").map_err(ToolkitError::Io)?;
        }
    }
    // One card given twice is one card; codex32 allows either case.
    let seed_cards = args
        .ms1
        .iter()
        .filter(|s| !s.is_empty())
        .map(|s| zeroize::Zeroizing::new(s.to_ascii_lowercase()))
        .fold(Vec::new(), |mut seen, card| {
            if !seen.contains(&card) {
                seen.push(card);
            }
            seen
        })
        .len();
    if seed_cards == 0 {
        writeln!(stderr, "{NO_SEED_CARD_CHECKED}").map_err(ToolkitError::Io)?;
    } else if seed_cards < usize::from(d.n) {
        writeln!(
            stderr,
            "note: {seed_cards} seed card(s) checked, for {} keys. A seed card that you did not \
             give is not checked.",
            d.n
        )
        .map_err(ToolkitError::Io)?;
    }
    if groups.is_empty() {
        writeln!(stderr, "{NO_KEY_CARD_CHECKED}").map_err(ToolkitError::Io)?;
    }
    emit_tx_v(tx_v, args, stderr);
    let options = ctx.own_key_options(crate::cmd::restore::declared_paths(d)?.as_deref());
    let note = causes_note(&checks, args, &options, cause::CARD_OR_KEY).or_else(|| {
        // The keys are right one by one, or none was compared: the ties alone say
        // that together they are not the wallet of the cards.
        (a_tie_failed && compare).then(|| match groups.is_empty() {
            true => cause::note(
                cause::Passphrase::of(args.passphrase.as_deref().unwrap_or_default()),
                &options,
                &format!(
                    "--cosigner @N= puts a card in the wrong place, or {}",
                    cause::CARD_OR_KEY
                ),
            ),
            false => cause::note(
                cause::Passphrase::NoSeed,
                &["the order of --cosigner @N="],
                cause::CARD_OR_KEY,
            ),
        })
    });
    if let Some(note) = note {
        writeln!(stderr, "{note}").map_err(ToolkitError::Io)?;
    }
    let unverified = !any_fail && !vouched;
    if unverified {
        writeln!(stderr, "{NOTHING_NAMES_THIS_WALLET}").map_err(ToolkitError::Io)?;
    } else if compare && !any_fail {
        let line = crate::wallet_tie::NO_CARD_NAMES_ITS_WALLET;
        writeln!(stderr, "{line}").map_err(ToolkitError::Io)?;
    }
    Ok(verdict_exit_code(&checks, unverified))
}

const NO_SEED_CARD_CHECKED: &str =
    "note: no seed card was checked. Supply --ms1 to verify the seed backup.";

const NO_KEY_CARD_CHECKED: &str =
    "note: no key card was checked as a plate. Supply every string of every key card with --mk1 \
     to verify them.";

const NOTHING_NAMES_THIS_WALLET: &str = "warning: nothing given here names this wallet, so the \
     cards are not verified. A forgotten --passphrase, a key card of another wallet or a wrong \
     @N= makes another wallet without an error. Compare the first two receive addresses with ones \
     you know. If every other key is a key card with a fingerprint, --expect-wallet-id with the \
     wallet id that you wrote down compares it too. The key card of every key, yours too, with --mk1 shows a \
     forgotten --passphrase, and the other two only if the cards name their wallet.";

fn run_full<W: Write, E: Write>(
    args: &VerifyBundleArgs,
    checks: &mut Vec<VerifyCheck>,
    stdout: &mut W,
    stderr: &mut E,
    no_auto_repair: bool,
    json_context: bool,
) -> Result<(), ToolkitError> {
    let template = args.template_unchecked();
    // verify-bundle does not surface SLIP-0132 input-normalization signals.
    // SPEC `design/SPEC_convert_v0_6.md` §11 v0.7 amendment (Option B): checker
    // semantics suppress info-lines to avoid breaking script callers parsing
    // VERIFIED/MISMATCH stderr line-by-line.
    let (resolved, _slip0132_signals) = crate::cmd::bundle::resolve_slots(
        &args.slot,
        template,
        args.network,
        args.account,
        args.language,
        args.passphrase.as_deref(),
        args.multisig_path_family.unwrap_or_default(),
    )?;
    let n = resolved.len() as u8;
    let threshold = args.threshold.unwrap_or(n);
    let expected = crate::synthesize::synthesize_unified(
        &resolved,
        template,
        threshold,
        args.network,
        args.privacy_preserving,
        args.language.unwrap_or_default().into(),
        crate::synthesize::Md1Form::Policy,
        crate::wallet_tie::CardTie::None,
    )?;
    let supplied = SuppliedCards {
        ms1: &args.ms1,
        mk1: &args.mk1,
        md1: &args.md1,
    };
    // v0.25.0 §2.D — ms1-driven parent_fingerprint check at depth ≥ 2.
    // Extends v0.24.0 D30 to the depth-≥-2 blind spot. Full-path single-sig:
    // ms1 supplied → derive parent xpub from seed; mismatch → stderr warning.
    emit_full_path_parent_fingerprint_check(
        &args.ms1,
        &args.mk1,
        &args.md1,
        false,
        args.passphrase.as_deref(),
        args.language,
        args.network,
        stderr,
    );
    checks.extend(emit_verify_checks(
        &expected,
        &supplied,
        false,
        no_auto_repair,
        json_context,
        stdout,
        stderr,
    )?);
    checks.extend(unread_ms1_checks(args, &expected, false, no_auto_repair)?);
    Ok(())
}

fn run_watch_only<W: Write, E: Write>(
    args: &VerifyBundleArgs,
    checks: &mut Vec<VerifyCheck>,
    stdout: &mut W,
    stderr: &mut E,
    no_auto_repair: bool,
    json_context: bool,
) -> Result<(), ToolkitError> {
    // SPEC §2.2.2 watch-only-cannot-verify-path warning. Emitted before any
    // parse error so the user always sees it, even if the supplied xpub is
    // malformed.
    writeln!(
        stderr,
        "warning: watch-only verify-bundle does not verify --slot @0.xpub= is actually at the"
    )
    .ok();
    writeln!(
        stderr,
        "warning: claimed BIP path m/<purpose>'/<coin>'/0' (no master seed available"
    )
    .ok();
    writeln!(
        stderr,
        "warning: for re-derivation). Use --slot @0.phrase= mode for end-to-end verification."
    )
    .ok();

    // v0.24.0 D30 — defense-in-depth cross-check between supplied mk1 xpub
    // fields and md1's claimed OriginPath. Warns (not errors) on mismatch.
    emit_watch_only_xpub_path_cross_check(&args.mk1, &args.md1, false, stderr);

    // v0.25.0 §2.D — watch-only NOTICE at depth ≥ 2 (no ms1 → cannot derive
    // parent xpub; per BIP-32 child→parent one-wayness).
    emit_full_path_parent_fingerprint_check(
        &args.ms1,
        &args.mk1,
        &args.md1,
        false,
        args.passphrase.as_deref(),
        args.language,
        args.network,
        stderr,
    );

    let template = args.template_unchecked();
    // verify-bundle does not surface SLIP-0132 input-normalization signals.
    // SPEC `design/SPEC_convert_v0_6.md` §11 v0.7 amendment (Option B): checker
    // semantics suppress info-lines to avoid breaking script callers parsing
    // VERIFIED/MISMATCH stderr line-by-line.
    let (resolved, _slip0132_signals) = crate::cmd::bundle::resolve_slots(
        &args.slot,
        template,
        args.network,
        args.account,
        args.language,
        args.passphrase.as_deref(),
        args.multisig_path_family.unwrap_or_default(),
    )?;
    let n = resolved.len() as u8;
    let threshold = args.threshold.unwrap_or(n);
    let expected = crate::synthesize::synthesize_unified(
        &resolved,
        template,
        threshold,
        args.network,
        args.privacy_preserving,
        args.language.unwrap_or_default().into(),
        crate::synthesize::Md1Form::Policy,
        crate::wallet_tie::CardTie::None,
    )?;
    let supplied = SuppliedCards {
        ms1: &args.ms1,
        mk1: &args.mk1,
        md1: &args.md1,
    };
    checks.extend(emit_verify_checks(
        &expected,
        &supplied,
        false,
        no_auto_repair,
        json_context,
        stdout,
        stderr,
    )?);
    checks.extend(unread_ms1_checks(args, &expected, false, no_auto_repair)?);
    Ok(())
}

/// Multisig verify-bundle entry. Synthesizes the expected Bundle (full or
/// watch-only) and dispatches to `emit_verify_checks(... is_multisig: true)`,
/// which emits `4 + 7N` rows (SPEC §5.7 and `mk1_wallet_tie`) in this order:
///
///   For each cosigner i ∈ 0..N (interleaved by slot):
///     ms1_decode[i], ms1_entropy_match[i],
///     mk1_decode[i], mk1_xpub_match[i],
///     mk1_fingerprint_match[i], mk1_path_match[i], mk1_wallet_tie[i].
///   Then 4 shared md1 checks:
///     md1_decode, md1_wallet_policy, md1_xpub_match, md1_origin_match.
///
/// Watch-only / wif slots (`expected.ms1[i] == ""`) short-circuit ms1_decode[i]
/// and ms1_entropy_match[i] with `passed: true + decode_error: "skipped: watch-only slot"`.
fn run_multisig<W: Write, E: Write>(
    args: &VerifyBundleArgs,
    checks: &mut Vec<VerifyCheck>,
    stdout: &mut W,
    stderr: &mut E,
    no_auto_repair: bool,
    json_context: bool,
) -> Result<(), ToolkitError> {
    let any_secret = args.slot.iter().any(|s| s.subkey.is_secret_bearing());
    let any_watch_only = args.slot.iter().any(|s| s.subkey.is_watch_only());
    let watch_only_multi = !any_secret && any_watch_only;

    if watch_only_multi {
        // SPEC §2.2.2 multisig watch-only stderr warning.
        writeln!(
            stderr,
            "warning: watch-only multisig verify-bundle does not verify --slot xpubs are at the"
        )
        .ok();
        writeln!(
            stderr,
            "warning: claimed BIP path (no per-cosigner master seed available for re-derivation)."
        )
        .ok();
        writeln!(
            stderr,
            "warning: Use --slot @N.phrase= mode for end-to-end verification of self-multisig backups."
        )
        .ok();

        // v0.24.0 D30 — defense-in-depth cross-check between supplied mk1
        // xpub fields and md1's claimed OriginPath, per-cosigner.
        emit_watch_only_xpub_path_cross_check(&args.mk1, &args.md1, true, stderr);
    }

    // v0.25.0 §2.D — ms1-driven parent_fingerprint check at depth ≥ 2.
    // Fires regardless of watch_only_multi: full-path multisig has ms1 for
    // every cosigner (warning on mismatch); partial-watch-only multisig has
    // ms1 for some cosigners (warning on those; notice on the empty/missing
    // ones).
    emit_full_path_parent_fingerprint_check(
        &args.ms1,
        &args.mk1,
        &args.md1,
        true,
        args.passphrase.as_deref(),
        args.language,
        args.network,
        stderr,
    );

    let template = args.template_unchecked();
    // verify-bundle does not surface SLIP-0132 input-normalization signals.
    // SPEC `design/SPEC_convert_v0_6.md` §11 v0.7 amendment (Option B): checker
    // semantics suppress info-lines to avoid breaking script callers parsing
    // VERIFIED/MISMATCH stderr line-by-line.
    let (resolved, _slip0132_signals) = crate::cmd::bundle::resolve_slots(
        &args.slot,
        template,
        args.network,
        args.account,
        args.language,
        args.passphrase.as_deref(),
        args.multisig_path_family.unwrap_or_default(),
    )?;
    let n = resolved.len() as u8;
    let threshold = args.threshold.unwrap_or(1);
    let expected = crate::synthesize::synthesize_unified(
        &resolved,
        template,
        threshold,
        args.network,
        args.privacy_preserving,
        args.language.unwrap_or_default().into(),
        crate::synthesize::Md1Form::Policy,
        crate::wallet_tie::CardTie::None,
    )?;
    let _ = n;

    let supplied = SuppliedCards {
        ms1: &args.ms1,
        mk1: &args.mk1,
        md1: &args.md1,
    };

    checks.extend(emit_verify_checks(
        &expected,
        &supplied,
        true,
        no_auto_repair,
        json_context,
        stdout,
        stderr,
    )?);
    checks.extend(unread_ms1_checks(args, &expected, true, no_auto_repair)?);
    Ok(())
}

/// Phase D descriptor-mode verify: re-run the descriptor pipeline to build the
/// expected Bundle, then compare each card against the supplied --ms1/--mk1/--md1.
/// Emits the same VerifyBundleJson schema as template-mode verify (per SPEC §5.7
/// the check schema is structurally unchanged; only the source of truth differs).
fn descriptor_mode_verify_run<W: Write, E: Write>(
    args: &VerifyBundleArgs,
    _stdin: &mut dyn std::io::Read,
    stdout: &mut W,
    stderr: &mut E,
    no_auto_repair: bool,
    json_context: bool,
) -> Result<u8, ToolkitError> {
    use crate::parse_descriptor::{
        check_key_vector_distinctness, lex_placeholders, parse_descriptor, resolve_placeholders,
        DescriptorBinding, ParsedFingerprint, ParsedKey,
    };
    use crate::synthesize::{xpub_to_65, CosignerKeyInfo};

    let descriptor_str = match (&args.descriptor, &args.descriptor_file) {
        (Some(s), None) => s.clone(),
        // v0.97.0 exit-tier: an unreadable file is INPUT, not evidence about an
        // artifact. Same tier + byte-identical detail as `bundle.rs`'s emit twin.
        (None, Some(p)) => (if p == std::path::Path::new("-") {
            Ok(DASH_DESCRIPTOR
                .with(|c| c.borrow().clone())
                .unwrap_or_default())
        } else {
            std::fs::read_to_string(p)
        })
        .map_err(|e| crate::error::read_error("--descriptor-file", e))?
        .trim_end()
        .to_string(),
        _ => unreachable!("clap conflicts_with rules out both"),
    };

    // md1-card pre-check — the THIRD `--descriptor` surface, missed by the
    // wave4-L2 sweep that wired `bundle` and `export-wallet` (found by the
    // 2026-08-03 post-implementation audit). Without it an md1 card falls into
    // `classify_descriptor_form`'s keyless arm and is told it is a "keyless
    // script (hashlock/timelock only)" and pointed at `export-wallet
    // --descriptor` — which then refuses the same card with the CORRECT md1
    // message, sending the user in a circle. Pasting the engraved card into the
    // verification surface is the natural mistake, so this is where the honest
    // message matters most. Runs after `--descriptor-file` is materialized so it
    // covers both flags, mirroring `bundle.rs:331`.
    crate::wallet_import::pipeline::reject_md1_card(&descriptor_str, "verify-bundle --descriptor")?;

    // BIP-388 wallet-policy intake (mirror bundle.rs:319): a leading-`{` policy
    // JSON expands to a concrete descriptor BEFORE classify — a raw policy trips
    // BOTH classify's @N and key-regex probes (the v0.49.0 ordering invariant).
    // verify-bundle is read-only → no policy-name preservation (unlike
    // export-wallet). Brings verify-bundle's --descriptor intake into parity with
    // bundle/export-wallet (FOLLOWUP verify-bundle-bip388-policy-intake).
    let descriptor_str = if crate::wallet_import::pipeline::is_bip388_policy_shape(&descriptor_str)
    {
        crate::wallet_import::pipeline::expand_bip388_policy(&descriptor_str)?
    } else {
        descriptor_str
    };

    // SPEC bip388-double-star-shorthand-support §5 — single per-command
    // chokepoint, placed AFTER the BIP-388 JSON expansion (which never
    // re-introduces `/**`) and BEFORE the Concrete/AtN split just below, so
    // both forks see the expanded string: the Concrete fork's
    // `descriptor_concrete_to_resolved_slots` → `parse_descriptor` (already
    // covered by parse_descriptor's own top-of-function expansion — this is
    // belt-and-suspenders, idempotent) AND the AtN fork's direct
    // `lex_placeholders` call below (NOT otherwise covered).
    let descriptor_str =
        crate::parse_descriptor::expand_literal_double_star(&descriptor_str).into_owned();

    // A1 P3b — bare-concrete fork: if the descriptor contains real xpubs (no
    // @N placeholders), route directly to the concrete-to-resolved-slots helper
    // and bypass the @N lex/resolve/slot-binding machinery entirely.
    {
        use crate::wallet_import::pipeline::{
            classify_descriptor_form, descriptor_concrete_to_resolved_slots, DescriptorForm,
        };
        if classify_descriptor_form(&descriptor_str)? == DescriptorForm::Concrete {
            crate::wallet_import::pipeline::refuse_slot_beside_keys(&args.slot)?;
            crate::wallet_import::pipeline::refuse_account_beside_keys(args.account)?;
            let body_no_csum = crate::wallet_import::json_envelope::descriptor_body_no_csum(
                &descriptor_str,
                "--descriptor",
            )?;
            let (descriptor, cosigners) = descriptor_concrete_to_resolved_slots(body_no_csum)?;
            // BIP-388 distinctness: verify-bundle uses the exit-4 variant.
            if dup_xpub_path(&cosigners) {
                return Err(ToolkitError::Bip388VerifyDistinctness);
            }
            return verify_emit_from_expected(
                args,
                descriptor,
                &cosigners,
                no_auto_repair,
                json_context,
                stdout,
                stderr,
            );
        }
    }

    // v0.97.0 exit-tier: lex/resolve already produce `DescriptorParse` (exit 2)
    // natively — these were re-wrapped to `DescriptorReparseFailed` (exit 4, the
    // BundleMismatch/VERIFY-ME tier), so a typo told the user their engraved
    // bundle might be corrupt. Wrappers deleted; the native error propagates.
    let occs = lex_placeholders(&descriptor_str)?;
    let mut descriptor_resolved = resolve_placeholders(&occs)?;
    let n = descriptor_resolved.n as usize;

    crate::slot_input::validate_slot_set(&args.slot)?;

    // Wave-4 L1: the cycle-11b L24 exact-coverage gate (formerly hand-copied
    // here, carrying an S-VERIFY fold-comment citing this dedup) now lives
    // inside the shared `bind_descriptor_mode_paths` called below — one gate,
    // both callers, drift structurally impossible.

    // v0.19.0 SPEC §4.12 — canonicity-aware verify-bundle round-trip.
    // Mirror bundle.rs's descriptor-mode binding logic so default-inferred
    // bundles round-trip correctly. Without this, verify-bundle would
    // re-derive xpubs at the template path (BIP-84 default) instead of
    // the inferred BIP-48 cosigner path, and md-codec's
    // validate_explicit_origin_required would refuse the wire.
    // v0.97.0 exit-tier: same as lex/resolve above — native `DescriptorParse`.
    let canonicity_probe = parse_descriptor(&descriptor_str, &[], &[])?;
    let is_non_canonical =
        md_codec::canonical_origin::canonical_origin(&canonicity_probe.tree).is_none();
    // As `bundle`: only a shape with no canonical origin takes `--account`.
    if !is_non_canonical && args.account != 0 {
        return Err(ToolkitError::ModeInputViolation {
            mode: "descriptor",
            flag: "--account",
            message: crate::cmd::bundle::mode_text::DESCRIPTOR_WITH_NONZERO_ACCOUNT,
        });
    }

    // Wave-4 L1: gate + default-inference + per-slot path-override + F4 collapse
    // now run in the SHARED `bind_descriptor_mode_paths` (the same fn bundle's
    // emit path calls), so the two sides cannot drift. `Verify` mode SKIPS the
    // emit-only §6.6 row-19 path-mismatch refusal (verify is read-only — a
    // genuine inline/slot conflict surfaces downstream as a md1 byte-mismatch,
    // never as a refusal, preserving verify's accept-set). The slots it
    // filled are reported below as an advisory.
    let bound_paths = crate::cmd::bundle::bind_descriptor_mode_paths(
        crate::cmd::bundle::DescriptorBindMode::Verify,
        &args.slot,
        &mut descriptor_resolved.path_decl,
        n,
        is_non_canonical,
        &canonicity_probe.tree,
        args.network,
        args.account,
    )?;
    // THE DEFAULTED SLOTS ARE REPORTED, not discarded. They used to be dropped
    // on the floor, so `bundle` told the operator it had chosen an origin for
    // them while `verify-bundle` -- running the SAME inference against the SAME
    // card -- said nothing. Two commands disagreeing about whether the operator
    // is owed a sentence is worse than either wording: someone who runs only
    // `verify-bundle` never learns an origin was assumed on their behalf.
    // Advisory on stderr, like the emit side; no check row and no exit code
    // moves.
    let defaulted = &bound_paths.defaulted;
    if !bound_paths.canonical_filled.is_empty() {
        let idx_list = bound_paths
            .canonical_filled
            .iter()
            .map(|i| format!("@{i}"))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(
            stderr,
            "info: no origin path supplied for {idx_list}; assuming this descriptor shape's \
             canonical origin to rebuild the expected card. If that is not where those \
             keys live, set it with [fp/path]@N or --slot @N.path=m/..."
        );
    }
    if !defaulted.is_empty() {
        let idx_list = defaulted
            .iter()
            .map(|i| format!("@{i}"))
            .collect::<Vec<_>>()
            .join(", ");
        // Name the path actually assumed (Brian's BIP-defaults ruling,
        // 2026-11-25: BIP-48 1'/2' for sh(wsh)/wsh, BIP-87 otherwise).
        let family = crate::template::DefaultOriginFamily::for_md_tree(&canonicity_probe.tree);
        let path = family.path_string(args.network, args.account);
        let label = family.label();
        let _ = writeln!(
            stderr,
            "info: no origin supplied for {idx_list}; assuming {path} ({label}) \
             to rebuild the expected card. If that is not where those keys \
             live, set it with [fp/path]@N or --slot @N.path=m/..."
        );
    }

    // Per-slot descriptor-mode binding loop using mutated path_decl as the
    // per-`@N` anno_path source. Mirror of bundle.rs:939-1099.
    use bitcoin::bip32::{Xpriv as BipXpriv, Xpub as BipXpub};
    use bitcoin::secp256k1::Secp256k1;
    use std::str::FromStr;
    let mut by_index_inputs: std::collections::BTreeMap<u8, Vec<&crate::slot_input::SlotInput>> =
        std::collections::BTreeMap::new();
    for s in &args.slot {
        by_index_inputs.entry(s.index).or_default().push(s);
    }
    let secp = Secp256k1::new();
    let mut keys: Vec<ParsedKey> = Vec::with_capacity(n);
    let mut fingerprints: Vec<ParsedFingerprint> = Vec::with_capacity(n);
    let mut cosigners: Vec<CosignerKeyInfo> = Vec::with_capacity(n);

    for idx in 0..(n as u8) {
        let slot_inputs = by_index_inputs
            .get(&idx)
            // v0.97.0 exit-tier: usage error, not an artifact verdict.
            // BELIEVED DEAD: `validate_slot_set` (contiguity from @0) and the
            // shared coverage gate (`max_idx+1 == n`) both run earlier, so
            // every idx in 0..n has an entry. Kept defensively; deliberately
            // NOT pinned by a test (SPEC §6 T8 — no contrived tests for dead
            // arms).
            .ok_or_else(|| {
                ToolkitError::DescriptorParse(format!(
                    "--slot @{idx} missing for descriptor with n={n} placeholders"
                ))
            })?;
        let subkeys: std::collections::BTreeSet<crate::slot_input::SlotSubkey> =
            slot_inputs.iter().map(|s| s.subkey).collect();

        let anno_path: bitcoin::bip32::DerivationPath = match &descriptor_resolved.path_decl.paths {
            md_codec::origin_path::PathDeclPaths::Shared(op) => {
                crate::cmd::bundle::origin_to_derivation_path(op)?
            }
            md_codec::origin_path::PathDeclPaths::Divergent(v) => {
                crate::cmd::bundle::origin_to_derivation_path(&v[idx as usize])?
            }
        };

        // v0.41.0 — 5-tuple widening (Plan-R0-I1 / R0-M-C): the 5th element
        // carries the per-slot emit language (Some(wire) for a mnem ms1 cosigner;
        // None otherwise). LOAD-BEARING — verify-bundle compares whole emitted
        // card strings, so the re-emitted card must preserve the wire language.
        let (xpub, fingerprint, path, ent_opt, emit_lang): (
            BipXpub,
            bitcoin::bip32::Fingerprint,
            bitcoin::bip32::DerivationPath,
            Option<Vec<u8>>,
            Option<bip39::Language>,
        ) = if subkeys.contains(&crate::slot_input::SlotSubkey::Phrase)
            || subkeys.contains(&crate::slot_input::SlotSubkey::Seedqr)
        {
            // v0.31.3 — Seedqr materialization. Decode at slot-emit
            // time; dispatch to the same materialization path as Phrase.
            let decoded_phrase: String;
            let phrase: &str = if subkeys.contains(&crate::slot_input::SlotSubkey::Seedqr) {
                let digits = slot_inputs
                    .iter()
                    .find(|s| s.subkey == crate::slot_input::SlotSubkey::Seedqr)
                    .map(|s| &*s.value)
                    .expect("contains() asserts presence");
                decoded_phrase = mnemonic_toolkit::seedqr::decode(digits).map_err(|e| {
                    crate::cmd::seedqr::map_seedqr_error(e, &format!("slot @{idx} decode"))
                })?;
                &decoded_phrase
            } else {
                slot_inputs
                    .iter()
                    .find(|s| s.subkey == crate::slot_input::SlotSubkey::Phrase)
                    .map(|s| &*s.value)
                    .expect("contains() asserts presence")
            };
            let language = args.language.unwrap_or_default();
            let passphrase: zeroize::Zeroizing<String> =
                zeroize::Zeroizing::new(args.passphrase.clone().unwrap_or_default());
            let mnemonic =
                bip39::Mnemonic::parse_in(language.into(), phrase).map_err(ToolkitError::Bip39)?;
            let entropy = crate::derive_slot::entropy_in_language(&mnemonic, language.into());
            let seed = crate::derive_slot::derive_master_seed(&mnemonic, &passphrase);
            let master = BipXpriv::new_master(args.network.network_kind(), &seed[..])
                .map_err(|e| ToolkitError::Bitcoin(crate::error::BitcoinErrorKind::Bip32(e)))?;
            let master_fp = master.fingerprint(&secp);
            let acct_xpriv = master
                .derive_priv(&secp, &anno_path)
                .map_err(|e| ToolkitError::Bitcoin(crate::error::BitcoinErrorKind::Bip32(e)))?;
            let xpub = BipXpub::from_priv(&secp, &acct_xpriv);
            (
                xpub,
                master_fp,
                anno_path.clone(),
                Some((*entropy).clone()),
                None,
            )
        } else if subkeys.contains(&crate::slot_input::SlotSubkey::Xpub) {
            let xpub_str = slot_inputs
                .iter()
                .find(|s| s.subkey == crate::slot_input::SlotSubkey::Xpub)
                .map(|s| &*s.value)
                .expect("contains() asserts presence");
            let (xpub_str, input_variant) = crate::slip0132::normalize_xpub_prefix(xpub_str)?;
            let xpub = BipXpub::from_str(&xpub_str)
                .map_err(|e| ToolkitError::Bitcoin(crate::error::BitcoinErrorKind::Bip32(e)))?;
            // FIX #44 (mirrors bundle.rs H7): parse the slot fingerprint strictly,
            // require it to agree with the descriptor annotation, and fall back to
            // the annotation when no slot fingerprint is given.
            let slot_fp: Option<bitcoin::bip32::Fingerprint> = slot_inputs
                .iter()
                .find(|s| s.subkey == crate::slot_input::SlotSubkey::Fingerprint)
                .map(|s| {
                    bitcoin::bip32::Fingerprint::from_str(&s.value).map_err(|e| {
                        ToolkitError::BadInput(format!("--slot @{idx}.fingerprint parse: {e}"))
                    })
                })
                .transpose()?;
            let anno_fp = descriptor_resolved.fingerprint_annos[idx as usize];
            if let (Some(anno), Some(slot)) = (anno_fp, slot_fp) {
                if anno != slot {
                    return Err(ToolkitError::DescriptorParse(format!(
                        "--slot @{idx}.fingerprint specifies {slot} but descriptor @{idx} annotation specifies {anno}"
                    )));
                }
            }
            let master =
                crate::master_fingerprint::of_master_slot(idx, slot_inputs, slot_fp, anno_fp)?;
            let fp = slot_fp
                .or(anno_fp.filter(|f| *f != bitcoin::bip32::Fingerprint::default()))
                .or(master)
                .unwrap_or_default();
            let path = match slot_inputs
                .iter()
                .find(|s| s.subkey == crate::slot_input::SlotSubkey::Path)
            {
                Some(p) => bitcoin::bip32::DerivationPath::from_str(&p.value).map_err(|e| {
                    ToolkitError::BadInput(format!("--slot @{idx}.path parse: {e}"))
                })?,
                None => {
                    // Review r2 I-B (mirrors bundle): an assumed origin (the
                    // shape's canonical one or the non-canonical default) is
                    // used for a foreign xpub only when its header agrees.
                    if bound_paths.canonical_filled.contains(&idx)
                        || bound_paths.defaulted.contains(&idx)
                    {
                        crate::cmd::bundle::check_defaulted_xpub_origin(idx, &xpub, &anno_path)?;
                    }
                    anno_path.clone()
                }
            };
            crate::key_claims::check_prefix(
                idx,
                input_variant,
                crate::key_claims::descriptor_script(&descriptor_str),
                &path,
                crate::key_claims::PREFIX_REMEDY,
            )?;
            (xpub, fp, path, None, None)
        } else if subkeys.contains(&crate::slot_input::SlotSubkey::Entropy) {
            // v0.43.1 — raw-`entropy` cosigner in descriptor verify-bundle mode
            // (FOLLOWUP `verify-bundle-descriptor-entropy-slot-gap`). Mirror of
            // the bundle-loop Entropy arm (bundle.rs:1438): hex-decode, then
            // derive at the descriptor-annotated `anno_path` via the shared
            // helper. emit_lang = None — raw entropy carries no BIP-39 wire
            // language (symmetric with the bundle Entropy arm, which returns None
            // as its 5th element). Placement mirrors the bundle loop's
            // Xpub→Entropy→Ms1 order; precedence is moot (`is_legal_set` forbids
            // `[Entropy, *]` co-occurrence).
            let entropy_hex = slot_inputs
                .iter()
                .find(|s| s.subkey == crate::slot_input::SlotSubkey::Entropy)
                .map(|s| &*s.value)
                .expect("contains() asserts presence");
            // SAFETY: third-party-blocked — `bip39::Mnemonic` + `Xpriv` have no
            // Drop+Zeroize. FOLLOWUPS: `rust-bip39-mnemonic-zeroize-upstream`,
            // `rust-bitcoin-xpriv-zeroize-upstream`. The decoded entropy is held
            // in `Zeroizing` and the returned `ent_opt` is re-pinned below.
            let entropy_bytes = zeroize::Zeroizing::new(hex::decode(entropy_hex).map_err(|e| {
                ToolkitError::BadInput(format!("--slot @{idx}.entropy hex-decode: {e}"))
            })?);
            let language = args.language.unwrap_or_default();
            let passphrase: zeroize::Zeroizing<String> =
                zeroize::Zeroizing::new(args.passphrase.clone().unwrap_or_default());
            let acc = crate::derive_slot::derive_bip32_from_entropy_at_path(
                &entropy_bytes,
                &passphrase,
                language.into(),
                args.network,
                &anno_path,
            )?;
            let (_acc_entropy, master_fp, xpub, _path) = acc.into_parts();
            (
                xpub,
                master_fp,
                anno_path.clone(),
                Some((*entropy_bytes).clone()),
                None,
            )
        } else if subkeys.contains(&crate::slot_input::SlotSubkey::Ms1) {
            // v0.41.0 — raw `ms1` codex32 secret cosigner in descriptor
            // verify-bundle mode. (SPEC-R0-I1: this loop has NO Entropy arm to
            // mirror; derive inline via the shared `slot_ms1` helper +
            // `derive_slot::derive_bip32_from_entropy_at_path` at the
            // descriptor-annotated `anno_path`.) Use `args.network` + the loop's
            // `args.passphrase` accessor (R0-M-A).
            let value = slot_inputs
                .iter()
                .find(|s| s.subkey == crate::slot_input::SlotSubkey::Ms1)
                .map(|s| &*s.value)
                .expect("contains() asserts presence");
            let res = crate::slot_ms1::resolve_ms1_slot(value, args.language, idx)?;
            let passphrase: zeroize::Zeroizing<String> =
                zeroize::Zeroizing::new(args.passphrase.clone().unwrap_or_default());
            let acc = crate::derive_slot::derive_bip32_from_entropy_at_path(
                &res.entropy,
                &passphrase,
                res.derive_language,
                args.network,
                &anno_path,
            )?;
            let (_acc_entropy, master_fp, xpub, _path) = acc.into_parts();
            (
                xpub,
                master_fp,
                anno_path.clone(),
                Some((*res.entropy).clone()),
                res.emit_language,
            )
        } else {
            // v0.97.0 exit-tier: a flag-usage error is INPUT (exit 2).
            return Err(ToolkitError::DescriptorParse(format!(
                "--slot @{idx} subkey set {:?} not supported in descriptor verify-bundle path",
                subkeys.iter().map(|s| s.as_str()).collect::<Vec<_>>()
            )));
        };

        crate::cmd::bundle::check_stated_fingerprint(idx, slot_inputs, fingerprint)?;

        let entropy = ent_opt.map(zeroize::Zeroizing::new);
        let entropy_pin = entropy.as_ref().map(|e| Rc::new(pin_pages_for(&e[..])));
        cosigners.push(CosignerKeyInfo {
            xpub,
            fingerprint,
            path,
            entropy,
            master_xpub: None,
            // v0.41.0 — per-slot emit language for the mnem-vs-entr re-emit; must
            // match the engraved card for the whole-card verify compare.
            language: emit_lang,
            _entropy_pin: entropy_pin,
        });
        keys.push(ParsedKey {
            i: idx,
            payload: xpub_to_65(&xpub),
            parent_fingerprint: xpub.parent_fingerprint.to_bytes(),
        });
        fingerprints.push(ParsedFingerprint {
            i: idx,
            fp: fingerprint.to_bytes(),
        });
    }

    let binding = DescriptorBinding {
        keys: keys.clone(),
        fingerprints: fingerprints.clone(),
        cosigners: cosigners.clone(),
    };

    // SPEC §4.11.c symmetric verify-bundle enforcement: re-wrap to the verify-bundle
    // exit-4 variant so v0.2 self-multisig artifacts fail with the §4.11.c stderr.
    if let Err(ToolkitError::Bip388Distinctness { .. }) = check_key_vector_distinctness(&binding) {
        return Err(ToolkitError::Bip388VerifyDistinctness);
    }

    // DEFENSIVE — believed UNREACHABLE, and deliberately kept at exit 4.
    //
    // `parse_descriptor` is a deterministic function of its string argument:
    // every fallible step reads `descriptor_str` only, while `keys`/`fingerprints`
    // feed infallible TLV attachment afterwards. `descriptor_str` is unmutated
    // since the canonicity probe above already parsed it clean, so this call
    // cannot fail on input grounds. A failure here would mean toolkit-internal
    // parse non-determinism (e.g. a miniscript bump changing behaviour between
    // two identical calls) — genuinely "something is wrong, verify out-of-band",
    // which is what exit 4 means. Precedent: `repair.rs`'s
    // `PostCorrectionDecodeFailed`. Per SPEC §6 T8 this arm is NOT pinned by a
    // contrived test, and per §3 it must NOT be presented in any user-facing doc
    // as a live exit-4 meaning.
    let mut descriptor = parse_descriptor(&descriptor_str, &keys, &fingerprints).map_err(|e| {
        ToolkitError::DescriptorReparseFailed {
            detail: e.message(),
        }
    })?;
    // v0.19.0 SPEC §4.11.c symmetric verify-bundle — propagate the
    // mutated path_decl into the freshly-parsed MdDescriptor so md-codec
    // wire validation passes for default-inferred non-canonical bundles.
    //
    // UNGATED 2026-09-19, in lockstep with the emit side. The word "symmetric"
    // above is the requirement: `bundle` now binds `--slot @N.path=` on
    // canonical descriptors too, and if verify kept the `is_non_canonical`
    // gate it would rebuild the SAME wallet with empty origins and report a
    // mismatch against a card that is right. A verifier that disagrees with
    // the emitter about what was emitted is worse than either being wrong
    // alone -- it turns a correct backup into a failed check.
    descriptor.path_decl.paths = descriptor_resolved.path_decl.paths.clone();
    verify_emit_from_expected(
        args,
        descriptor,
        &cosigners,
        no_auto_repair,
        json_context,
        stdout,
        stderr,
    )
}

/// Form-agnostic tail shared by both the @N path and the concrete-descriptor
/// path: synthesize the expected Bundle from the already-resolved descriptor +
/// cosigners, then emit the verify checks and write the result.
fn verify_emit_from_expected<W: Write, E: Write>(
    args: &VerifyBundleArgs,
    descriptor: md_codec::Descriptor,
    cosigners: &[crate::synthesize::ResolvedSlot],
    no_auto_repair: bool,
    json_context: bool,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    use crate::synthesize::expected_descriptor_bundle;
    // SPEC_older_timelock_advisory Task 6 — non-blocking consensus-masked older()
    // advisory (Adapter A). Hooked in the form-agnostic tail so it fires for BOTH
    // the @N-placeholder verify path AND the bare-concrete-descriptor fork (both
    // funnel `descriptor` here as the real, already-canonicalized md-codec parse),
    // before the verify-emit. Read-only: advisory only, never alters the verdict.
    let adv = crate::timelock_advisory::older_advisories_tree(&descriptor);
    crate::timelock_advisory::emit_advisories(&adv, stderr);
    crate::timelock_advisory::emit_wallet_notes_tree(
        &descriptor,
        args.network != CliNetwork::Mainnet,
        crate::wallet_notes::Verb::Shows,
        stderr,
    );
    // run_language for verify-bundle: use --language (defaulting to English).
    // cosigners[i].language is None in verify-bundle paths (slots come from
    // mk1 decode + phrase input, not from an ms1 mnem payload). The unwrap_or
    // in synthesize_descriptor correctly falls back to run_language for those
    // slots, matching the emit semantics of the original bundle --descriptor call.
    let run_language: bip39::Language = args.language.unwrap_or_default().into();
    let expected = expected_descriptor_bundle(
        &descriptor,
        cosigners,
        args.privacy_preserving,
        run_language,
    )?;

    // SPEC §5.7: descriptor-mode emits the same 11 / 4+7N rows as template-mode.
    // is_multisig := descriptor.n > 1.
    let supplied = SuppliedCards {
        ms1: &args.ms1,
        mk1: &args.mk1,
        md1: &args.md1,
    };
    let typed_to_wire = crate::synthesize::typed_to_wire(&descriptor)?;
    let mut checks = emit_verify_checks_mapped(
        &expected,
        &supplied,
        descriptor.n > 1,
        Some(&typed_to_wire),
        no_auto_repair,
        json_context,
        stdout,
        stderr,
    )?;
    checks.extend(unread_ms1_checks(
        args,
        &expected,
        descriptor.n > 1,
        no_auto_repair,
    )?);

    let any_fail = checks.iter().any(|c| !c.passed);
    let tx_v = tx_v_applies(&checks);
    let causes = causes_note(&checks, args, &wallet_options(args), cause::CARD);
    // P2.2 (pathless partial-decode) — the descriptor-mode verdict gate; SAME
    // funds-critical precedence as the template-mode `run` site: mismatch >
    // partial > ok. (Both descriptor forks — @N and bare-concrete — funnel here.)
    let partial_indices = if any_fail {
        Vec::new()
    } else {
        crate::cmd::md1_partial::supplied_md1_unresolved_indices(&args.md1)
    };
    let partial = !partial_indices.is_empty();
    let result_str = if any_fail {
        "mismatch"
    } else if partial {
        "partial"
    } else {
        "ok"
    };
    let code = verdict_exit_code(&checks, partial);
    if args.json {
        let json = VerifyBundleJson {
            schema_version: "4",
            result: result_str,
            partial: partial.then(|| {
                crate::format::PartialDecodeInfo::missing_explicit_origin(partial_indices.clone())
            }),
            checks,
        };
        serde_json::to_writer(&mut *stdout, &json)
            .map_err(|e| ToolkitError::Io(std::io::Error::from(e)))?;
        writeln!(stdout).map_err(ToolkitError::Io)?;
    } else {
        for c in &checks {
            writeln!(stdout, "{}", c.line()).map_err(ToolkitError::Io)?;
        }
        writeln!(
            stdout,
            "result: {}{}",
            result_str,
            not_compared(result_str, &checks)
        )
        .map_err(ToolkitError::Io)?;
    }
    emit_tx_v(tx_v, args, stderr);
    if let Some(note) = causes {
        writeln!(stderr, "{note}").map_err(ToolkitError::Io)?;
    }
    if partial {
        crate::cmd::md1_partial::emit_partial_stderr_note(&partial_indices, stderr);
    }
    Ok(code)
}

/// Returns true if any two slots share the same (xpub, path) pair.
/// Used by the concrete-descriptor verify-bundle fork to enforce BIP-388
/// distinctness (exit 2). One key at one use-site under two claimed origins is
/// not seen here, since a slot does not hold its use-site: `compare_check`
/// (`synthesize.rs`) refuses it for both forks, whatever origins are claimed.
fn dup_xpub_path(slots: &[crate::synthesize::ResolvedSlot]) -> bool {
    for i in 0..slots.len() {
        for j in (i + 1)..slots.len() {
            if crate::key_claims::same_key(&slots[i].xpub, &slots[j].xpub)
                && slots[i].path == slots[j].path
            {
                return true;
            }
        }
    }
    false
}

// ============================================================================
// SPEC v0.9.0 §1 item 1 — argv-leakage closure helpers (mirror bundle.rs)
// ============================================================================

/// Per-occurrence `secret-in-argv` stderr advisory emission for
/// `verify-bundle`. Mirrors `cmd/bundle.rs` shape (one advisory per
/// (flag, slot-index) site).
fn emit_secret_in_argv_advisories<E: std::io::Write>(args: &VerifyBundleArgs, stderr: &mut E) {
    use crate::secret_advisory::secret_in_argv_warning;
    for s in &args.slot {
        if s.subkey.is_secret_bearing()
            && !s.is_stdin_sentinel()
            && !crate::env_sentinel::is_private_ref(&s.value)
        {
            let flag = format!("--slot @{}.{}=", s.index, s.subkey.as_str());
            let alt = format!("--slot @{}.{}=-", s.index, s.subkey.as_str());
            secret_in_argv_warning(stderr, &flag, &alt);
        }
    }
    // F-687: one note for a literal argv passphrase; none for `-` (stdin)
    // or `@env:VAR`.
    crate::passphrase_input::emit_argv_note(
        args.passphrase.as_deref(),
        args.passphrase_stdin,
        stderr,
    );
}

fn needs_stdin_substitution(pp_reads_stdin: bool, slot_stdin_idxs: &[usize]) -> bool {
    pp_reads_stdin || !slot_stdin_idxs.is_empty()
}

/// v0.26.0 §3 — cheap pre-check for `@env:` sentinels across `verify-bundle`'s
/// secret-bearing flag surfaces (`--ms1`, `--passphrase`, secret `--slot` values).
/// Returning false avoids the `args.clone()` in the common case where no
/// sentinel is in play.
fn needs_env_sentinel_resolution(args: &VerifyBundleArgs) -> bool {
    let pp = args
        .passphrase
        .as_deref()
        .map(crate::env_sentinel::is_private_ref)
        .unwrap_or(false);
    let ms1 = args
        .ms1
        .iter()
        .any(|v| crate::env_sentinel::is_private_ref(v));
    let slot = args
        .slot
        .iter()
        .any(|s| s.subkey.is_secret_bearing() && crate::env_sentinel::is_private_ref(&s.value));
    pp || ms1 || slot
}

/// v0.26.0 §3 — resolve `@env:<VAR>` sentinels across `verify-bundle`'s
/// secret-bearing flag surfaces. Non-secret flag values (`--mk1`, `--md1`,
/// non-secret slot subkeys, `--network`, etc.) are NOT resolved per SPEC
/// §3.2 (opt-in per-callsite). On any resolution failure, returns the
/// `EnvVarMissing` error with the offending flag name for stderr attribution.
fn resolve_env_sentinels(args: &VerifyBundleArgs) -> Result<VerifyBundleArgs, ToolkitError> {
    use crate::env_sentinel::resolve_env_var_sentinel;
    let mut owned = args.clone();
    if let Some(pp) = owned.passphrase.as_ref() {
        // F-687: only `@env:` resolves here; `-` is stdin (substituted later).
        if crate::env_sentinel::is_private_ref(pp) {
            owned.passphrase = Some(crate::passphrase_input::resolve_env(pp)?);
        }
    }
    for v in owned.ms1.iter_mut() {
        *v = resolve_env_var_sentinel(v, "--ms1")?;
    }
    for s in owned.slot.iter_mut() {
        if s.subkey.is_secret_bearing() {
            let flag = format!("--slot @{}.{}=", s.index, s.subkey.as_str());
            // cycle-14 (L22): the @env: sentinel resolves to the ACTUAL secret
            // phrase — re-wrap into SecretString so it scrubs on drop.
            s.value =
                crate::secret_string::SecretString::new(resolve_env_var_sentinel(&s.value, &flag)?);
        }
    }
    Ok(owned)
}

/// `pp_reads_stdin` is decided from `--passphrase` AS WRITTEN (F-687: `-` or
/// `--passphrase-stdin`), before `@env:` resolution — a variable whose value
/// is `-` is that literal passphrase, not a request to read stdin.
fn apply_stdin_substitutions(
    args: &VerifyBundleArgs,
    stdin: &mut dyn std::io::Read,
    pp_reads_stdin: bool,
    slot_stdin_idxs: &[usize],
) -> Result<VerifyBundleArgs, ToolkitError> {
    let mut owned = args.clone();
    // bh-tk-I5 (R-1): the stdin slots were identified from the values as
    // written, before `@env:` resolution.
    let has_slot_stdin = !slot_stdin_idxs.is_empty();
    if pp_reads_stdin && has_slot_stdin {
        return Err(ToolkitError::Usage(format!(
            "{} cannot be used with --slot @N.<secret>=- (single stdin per invocation)",
            crate::passphrase_input::stdin_spelling(owned.passphrase_stdin)
        )));
    }
    if pp_reads_stdin {
        owned.passphrase = Some(crate::passphrase_input::read_stdin_passphrase(stdin)?);
        // From here on `passphrase` is RESOLVED and `passphrase_stdin` records
        // that it came from stdin (for `-` too) — see the template path.
        owned.passphrase_stdin = true;
    } else if has_slot_stdin {
        crate::slot_input::apply_slot_stdin_at(&mut owned.slot, slot_stdin_idxs, stdin)?;
    }
    Ok(owned)
}

/// v0.4.3 Phase Q: load a `bundle --json` envelope file and synthesize
/// a VerifyBundleArgs with the extracted ms1/mk1/md1 vecs populated. Other
/// args (re-derivation flags --slot/--phrase/etc) are preserved from the
/// caller's args. SPEC_versioning R54: any `schema_version` but `"4"` is
/// refused before a card is read.
fn load_bundle_json_into_args(args: &VerifyBundleArgs) -> Result<VerifyBundleArgs, ToolkitError> {
    let path = args
        .bundle_json
        .as_ref()
        .expect("caller checked bundle_json.is_some()");
    let raw: zeroize::Zeroizing<String> = if path.as_path() == std::path::Path::new("-") {
        DASH_BUNDLE_JSON
            .with(|c| c.borrow_mut().take())
            .unwrap_or_default()
    } else {
        zeroize::Zeroizing::new(
            std::fs::read_to_string(path)
                .map_err(|e| crate::error::read_error("--bundle-json", e))?,
        )
    };
    let v: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| ToolkitError::BadInput(format!("--bundle-json parse: {e}")))?;
    let schema = v.get("schema_version");
    if schema.and_then(|s| s.as_str()) != Some("4") {
        // The value is printed only when it is short and plain: a prepared
        // file must not send a second line or a control character to the
        // terminal of the person who checks it.
        let plain = |s: &str| {
            !s.is_empty()
                && s.len() <= 16
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'))
        };
        let got = match schema {
            None => "(none)".to_string(),
            Some(serde_json::Value::String(s)) if plain(s) => s.clone(),
            Some(serde_json::Value::String(_)) => "(not shown)".to_string(),
            // The number 4 is not the text "4": say so, or the line would read
            // "schema_version 4 is not one this release reads (it reads 4)".
            Some(_) => "(not text)".to_string(),
        };
        return Err(ToolkitError::BadInput(format!(
            "--bundle-json: schema_version {got} is not one this release reads (it reads 4)"
        )));
    }
    // Extract ms1 (MsField = Vec<String>) + mk1 (MkField — flat or nested) + md1 (Vec<String>).
    let ms1: Vec<String> = v["ms1"]
        .as_array()
        .ok_or_else(|| ToolkitError::BadInput("--bundle-json ms1 field is not an array".into()))?
        .iter()
        .map(|s| s.as_str().unwrap_or("").to_string())
        .collect();
    // mk1 may be flat (Vec<String>) or nested (Vec<Vec<String>>); both flatten
    // into a single Vec<String> for verify-bundle's --mk1 vec semantics.
    let mk1: Vec<String> = match &v["mk1"] {
        serde_json::Value::Array(arr) => {
            let mut flat = Vec::new();
            for item in arr {
                match item {
                    serde_json::Value::String(s) => flat.push(s.clone()),
                    serde_json::Value::Array(inner) => {
                        for s in inner {
                            if let Some(t) = s.as_str() {
                                flat.push(t.to_string());
                            }
                        }
                    }
                    _ => {
                        return Err(ToolkitError::BadInput(
                            "--bundle-json mk1 element is neither string nor array".into(),
                        ))
                    }
                }
            }
            flat
        }
        _ => {
            return Err(ToolkitError::BadInput(
                "--bundle-json mk1 field is not an array".into(),
            ))
        }
    };
    let md1: Vec<String> = v["md1"]
        .as_array()
        .ok_or_else(|| ToolkitError::BadInput("--bundle-json md1 field is not an array".into()))?
        .iter()
        .map(|s| s.as_str().unwrap_or("").to_string())
        .collect();
    // Construct synthetic args: clone everything from caller, override the
    // card-input fields. bundle_json field is cleared to avoid recursion.
    let mut out = args.clone();
    out.ms1 = ms1;
    out.mk1 = mk1;
    out.md1 = md1;
    out.bundle_json = None;
    Ok(out)
}

/// v0.24.0 §2.C.1 — route `extra_strings` positional values to the
/// typed-flag buckets (ms1/mk1/md1) by HRP prefix. Returns a synthetic
/// `VerifyBundleArgs` with the positional values merged into the
/// existing flag-form vectors (flag-form first, then positional). The
/// `extra_strings` field is cleared on the synthetic args.
///
/// Unknown HRPs return `ToolkitError::UnknownHrp` per D34/I5 (toolkit-
/// internal validation; not a clap parser callback).
///
/// Mutual exclusion with `--bundle-json` is enforced at clap-parse time
/// by the `conflicts_with = "bundle_json"` attribute on `extra_strings`.
fn apply_positional_hrp_autodetect(
    args: &VerifyBundleArgs,
) -> Result<VerifyBundleArgs, ToolkitError> {
    let mut ms1 = args.ms1.clone();
    let mut mk1 = args.mk1.clone();
    let mut md1 = args.md1.clone();
    for s in &args.extra_strings {
        // An admitted positional ms1 (SPEC_repair_move §3.2 item 6).
        let s = crate::argv_shape::resolve_admitted(s);
        match crate::repair::classify_hrp_prefix(&s)? {
            crate::repair::CardKind::Ms1 => ms1.push(s.to_string()),
            crate::repair::CardKind::Mk1 => mk1.push(s.to_string()),
            crate::repair::CardKind::Md1 => md1.push(s.to_string()),
        }
    }
    let mut out = args.clone();
    out.ms1 = ms1;
    out.mk1 = mk1;
    out.md1 = md1;
    out.extra_strings = Vec::new();
    Ok(out)
}

// ============================================================================
// v0.4.4 Phase P — emit_verify_checks helper (SPEC §5.7 11 / 4+7N + forensics).
// ============================================================================

use crate::synthesize::Bundle;

/// User-supplied --ms1/--mk1/--md1 vectors packaged for the helper.
/// `mk1[i]` is the mk1 card for cosigner @i (0-indexed); `len(mk1) == N` expected.
pub struct SuppliedCards<'a> {
    pub ms1: &'a [String],
    pub mk1: &'a [String],
    pub md1: &'a [String],
}

/// Cycle F (`ms1-repair-demote-to-candidate`) C1 — ground-truth compare.
///
/// On a supplied-ms1 decode failure, attempt a PURE (non-advisory)
/// substitution-correction via a DIRECT `repair_card` call — deliberately
/// bypassing `try_repair_and_short_circuit`, which would either short-
/// circuit the whole run (pre-Cycle-F ms1 semantics) or (post-Cycle-F) emit
/// the standalone-inline I2 advisory; neither is appropriate here, since the
/// candidate is surfaced via the `ms1_decode`/`ms1_entropy_match` check rows
/// instead (SPEC §0.3).
///
/// Returns `Some(true)` when a correction was applied AND it byte-matches
/// `expected_ms1` (the user's TYPED seed — the ground truth: recovered,
/// confirmed). Returns `Some(false)` when a correction was applied but does
/// NOT match (the wrong-bundle case — SPEC §5.5 funds anchor: the candidate
/// must NOT be blessed). Returns `None` when no correction could be applied
/// (uncorrectable, or the failure wasn't a repair-class error) — the caller
/// falls back to the original decode-error check rows unchanged.
///
/// The corrected candidate is carried in the repair engine's `SecretString`
/// (zeroize-on-drop + redacting Debug; secret-hygiene — SPEC §8 risk 6 / G5)
/// even though it is only ever compared here, never emitted.
/// `ms1_decode` + `ms1_entropy_match` for a seed-bearing single-sig slot: the
/// supplied card against the expected (typed-seed) card. Shared by the keyed
/// single-sig check list and the single-sig TEMPLATE verify (FIX #37).
fn ms1_card_checks(
    supplied_ms1: &str,
    expected_ms1: &str,
    no_auto_repair: bool,
) -> Vec<VerifyCheck> {
    let mut checks: Vec<VerifyCheck> = Vec::with_capacity(2);
    match ms_codec::decode(supplied_ms1) {
        Ok(_) => {
            checks.push(VerifyCheck {
                name: "ms1_decode".into(),
                failure: FailClass::Invalid,
                passed: true,
                detail: "decoded successfully".into(),
                ..Default::default()
            });
            if same_ms1_card(supplied_ms1, expected_ms1) {
                checks.push(VerifyCheck {
                    name: "ms1_entropy_match".into(),
                    failure: FailClass::No,
                    passed: true,
                    detail: ms1_match_words(supplied_ms1, expected_ms1).into(),
                    ..Default::default()
                });
            } else {
                checks.push(VerifyCheck {
                    name: "ms1_entropy_match".into(),
                    failure: FailClass::No,
                    passed: false,
                    detail: "expected ms1 bytes differ from supplied".into(),
                    ..Default::default()
                });
            }
        }
        Err(e) => {
            // v0.22.1 Phase 4 site #1 → Cycle F C1 (SPEC §0.4/§3) — a
            // direct, non-advisory `repair_card` call replaces the
            // short-circuiting helper here: the corrected candidate is
            // compared against the user's TYPED seed (`expected_ms1`)
            // and surfaced via the check rows, never silently applied.
            // Invariant (SPEC §3/§8.1): this site is only reached for a
            // non-watch-only slot, so the typed-seed ground truth is present.
            debug_assert!(
                !expected_ms1.is_empty(),
                "verify-bundle ms1 compare reached with empty ground truth (watch-only must skip)"
            );
            let ground_truth = if !no_auto_repair {
                ms1_ground_truth_compare(supplied_ms1, expected_ms1)
            } else {
                None
            };
            match ground_truth {
                Some(true) => {
                    // Match — the repair recovered the right card,
                    // confirmed by the ground truth the user typed.
                    checks.push(VerifyCheck {
                        name: "ms1_decode".into(),
                        failure: FailClass::Invalid,
                        passed: true,
                        detail: "recovered via auto-repair, confirmed against expected seed".into(),
                        ..Default::default()
                    });
                    checks.push(VerifyCheck {
                        name: "ms1_entropy_match".into(),
                        failure: FailClass::No,
                        passed: true,
                        detail: "recovered via auto-repair, confirmed against expected seed".into(),
                        ..Default::default()
                    });
                }
                Some(false) => {
                    // Mismatch (SPEC §5.5 funds anchor / wrong-bundle
                    // attack) — a failed check row, full table, exit 4.
                    // REDACTED: no seed bytes, diff_byte_offset pinned
                    // None (G5 — the offset would leak positional info
                    // about two secret strings).
                    checks.push(VerifyCheck {
                        name: "ms1_decode".into(),
                        failure: FailClass::Invalid,
                        passed: true,
                        detail: "recovered via auto-repair (unconfirmed)".into(),
                        ..Default::default()
                    });
                    checks.push(VerifyCheck {
                        name: "ms1_entropy_match".into(),
                        failure: FailClass::No,
                        passed: false,
                        detail: "auto-repair candidate did not match the expected seed — \
                            this card is not a card for this seed"
                            .into(),
                        ..Default::default()
                    });
                }
                None => {
                    // Uncorrectable, or auto-repair disabled — original
                    // decode-error behavior, unchanged.
                    let err_msg = crate::friendly::friendly_ms_codec(&e);
                    checks.push(VerifyCheck {
                        name: "ms1_decode".into(),
                        failure: FailClass::Invalid,
                        passed: false,
                        detail: err_msg.clone(),
                        decode_error: Some(err_msg),
                        ..Default::default()
                    });
                    checks.push(VerifyCheck {
                        name: "ms1_entropy_match".into(),
                        failure: FailClass::No,
                        passed: true,
                        detail: "ms1 decode failed; entropy match cannot run".into(),
                        decode_error: Some("skipped: ms1 decode failed".into()),
                        ..Default::default()
                    });
                }
            }
        }
    }
    checks
}

fn ms1_ground_truth_compare(supplied_ms1: &str, expected_ms1: &str) -> Option<bool> {
    let outcome =
        crate::repair::repair_card(crate::repair::CardKind::Ms1, &[supplied_ms1.to_string()])
            .ok()?;
    if outcome.repairs.is_empty() {
        // Decoded-and-clean is unreachable from the caller (which only
        // invokes this after `ms_codec::decode` already failed), but guard
        // defensively rather than assume — fall back to the original error.
        return None;
    }
    // R6: the verdict below uses the corrected value, so the run reports 16.
    crate::repair::note_correction_used();
    // `outcome.repairs.is_empty()` already guarded non-empty above, so
    // `corrected_chunks` (len() == input chunk count, SPEC §1) is guaranteed
    // non-empty here — no `SecretString: Default` fallback needed.
    Some(
        outcome
            .corrected_chunks
            .first()
            .is_some_and(|c| same_ms1_card(c, expected_ms1)),
    )
}

/// Whether two ms1 cards hold one seed: the same entropy in the same word
/// list. A card in capitals, as a plate may show it, is the same card; one that
/// names English and one that names no list are too.
fn same_ms1_card(a: &str, b: &str) -> bool {
    let read = |card: &str| -> Option<(zeroize::Zeroizing<Vec<u8>>, u8)> {
        let english = crate::language::bip39_to_wire_code(bip39::Language::English);
        match &ms_codec::decode(card).ok()?.1 {
            ms_codec::Payload::Entr(b) => Some((zeroize::Zeroizing::new(b.clone()), english)),
            ms_codec::Payload::Mnem { language, entropy } => {
                Some((zeroize::Zeroizing::new(entropy.clone()), *language))
            }
            _ => None,
        }
    };
    a == b || read(a).is_some_and(|x| read(b).is_some_and(|y| x == y))
}

fn ms1_match_words(supplied: &str, expected: &str) -> &'static str {
    if supplied == expected {
        "ms1 byte-identical"
    } else {
        "ms1 holds the same seed (written differently)"
    }
}

/// The rows that compare a decoded key card, in their order. The row
/// `mk1_wallet_tie` follows them.
const MK1_COMPARISONS: [&str; 3] = ["mk1_xpub_match", "mk1_fingerprint_match", "mk1_path_match"];

/// The tie of the wallet that a keyed bundle holds, from its expected md1.
fn expected_wallet_tie(expected: &Bundle) -> Result<crate::wallet_tie::Tie, md_codec::Error> {
    let md1: Vec<&str> = expected.md1.iter().map(String::as_str).collect();
    let wallet = md_codec::chunk::reassemble_with_opts(&md1, md_codec::DecodeOpts::partial())?;
    md_codec::compute_wallet_tie(&wallet)
}

/// The supplied key card's path against the path the supplied `md1` states for
/// the same key, `wire` being the `md1`'s own number for it. `Some(sentence)`
/// when the two cards contradict each other: then one of them is wrong whatever
/// the run's options say. An `md1` that states no path, or holds another key
/// there, says nothing here (`md1_origin_match` and `*_xpub_match` do).
fn key_card_against_md1_path(
    card: &mk_codec::KeyCard,
    md1: &md_codec::Descriptor,
    wire: usize,
) -> Option<String> {
    let slot = md_codec::canonicalize::expand_per_at_n(md1)
        .ok()?
        .into_iter()
        .nth(wire)?;
    let key = md1
        .tlv
        .pubkeys
        .as_ref()?
        .iter()
        .find(|(i, _)| usize::from(*i) == wire)?
        .1;
    if slot.origin_path.components.is_empty()
        || key.key != crate::synthesize::xpub_to_65(&card.xpub)
    {
        return None;
    }
    let stated = crate::cmd::bundle::origin_to_derivation_path(&slot.origin_path).ok()?;
    (stated != card.origin_path).then(|| {
        format!(
            "the two cards give one key two paths: the key card (mk1) says m/{}, the wallet \
             card (md1) says m/{stated}. One of them is wrong. Look up the key's path where it \
             was exported, and make the cards again with it",
            card.origin_path
        )
    })
}

/// SPEC §5.7 verify-bundle check emission. Returns the 11-check array (single-sig)
/// or 4+7N (multisig) per the SPEC's check-name ordering. Forensic fields
/// populated per SPEC §5.7 rules: pass → all None; string-mismatch → expected/
/// actual/diff_byte_offset; decode-failure → decode_error; watch-only short-
/// circuit → passed: true + decode_error: "skipped: watch-only slot" (printed as
/// "not checked", `passed: null` in the JSON).
///
/// `expected.ms1[i].is_empty()` discriminates watch-only slots per SPEC §5.7
/// (the §5.8 MsField wire-format defines the empty-string sentinel; §5.7
/// specifies the watch-only short-circuit semantics in verify-bundle).
/// `is_multisig` selects the 11 vs 4+7N schema.
///
pub fn emit_verify_checks(
    expected: &Bundle,
    supplied: &SuppliedCards,
    is_multisig: bool,
    no_auto_repair: bool,
    json_context: bool,
    stdout: &mut dyn std::io::Write,
    stderr: &mut dyn std::io::Write,
) -> Result<Vec<VerifyCheck>, ToolkitError> {
    emit_verify_checks_mapped(
        expected,
        supplied,
        is_multisig,
        None,
        no_auto_repair,
        json_context,
        stdout,
        stderr,
    )
}

/// Says in each row which `--ms1` card it is about.
fn name_ms1_card(rows: &mut [VerifyCheck], k: usize) {
    for row in rows {
        row.detail = format!("--ms1 card {}: {}", k + 1, row.detail);
    }
}

/// The `--ms1` cards the positional rows do not read (more cards than slots, or
/// a card at a watch-only slot). Each must hold the seed of one of the run's
/// keys: its `--ms1` card, or a key card's key at that card's path.
fn unread_ms1_checks(
    args: &VerifyBundleArgs,
    expected: &Bundle,
    is_multisig: bool,
    no_auto_repair: bool,
) -> Result<Vec<VerifyCheck>, ToolkitError> {
    let slots = if is_multisig { expected.ms1.len() } else { 1 };
    let key_cards: Vec<&Vec<String>> = match &expected.mk1 {
        crate::format::MkField::Single(chunks) => vec![chunks],
        crate::format::MkField::Multi(cards) => cards.iter().collect(),
    };
    let mut checks = Vec::new();
    for (k, card) in args.ms1.iter().enumerate() {
        let read = k < slots && expected.ms1.get(k).is_some_and(|m| !m.is_empty());
        if read || card.is_empty() {
            continue;
        }
        if ms_codec::decode(card).is_err() {
            let mut rows = ms1_card_checks(card, "", no_auto_repair);
            name_ms1_card(&mut rows, k);
            checks.extend(rows);
            continue;
        }
        let mut held = expected.ms1.contains(card);
        if !held {
            let (entropy, language) = crate::cmd::restore::resolve_seed_entropy(
                &crate::cmd::convert::NodeType::Ms1,
                card,
                args.language,
            )?;
            for chunks in &key_cards {
                let strs: Vec<&str> = chunks.iter().map(String::as_str).collect();
                let Ok(key_card) = crate::repair::decode_mk1(&strs) else {
                    continue;
                };
                let account = crate::derive_slot::derive_bip32_from_entropy_at_path(
                    &entropy,
                    args.passphrase.as_deref().unwrap_or(""),
                    language,
                    args.network,
                    &key_card.origin_path,
                )?;
                if crate::synthesize::same_xpub(&account.account_xpub, &key_card.xpub) {
                    held = true;
                    break;
                }
            }
        }
        let mut rows = vec![
            VerifyCheck {
                name: "ms1_decode".into(),
                failure: FailClass::Invalid,
                passed: true,
                detail: "decoded successfully".into(),
                ..Default::default()
            },
            VerifyCheck {
                name: "ms1_entropy_match".into(),
                failure: FailClass::No,
                passed: held,
                detail: if held {
                    "the card's seed holds a key of this wallet".into()
                } else {
                    "the card's seed holds none of this wallet's keys (at their paths, with this \
                     passphrase)"
                        .into()
                },
                ..Default::default()
            },
        ];
        name_ms1_card(&mut rows, k);
        checks.extend(rows);
    }
    Ok(checks)
}

/// `emit_verify_checks` with the holder's typed-`@N` -> md1-stored-index map
/// (FIX tk-bundle-index §3.3; `None` = identity). md1 numbers placeholders by
/// first occurrence while the cards keep the typed numbers.
#[allow(clippy::too_many_arguments)]
pub fn emit_verify_checks_mapped(
    expected: &Bundle,
    supplied: &SuppliedCards,
    is_multisig: bool,
    typed_to_wire: Option<&[usize]>,
    no_auto_repair: bool,
    json_context: bool,
    stdout: &mut dyn std::io::Write,
    stderr: &mut dyn std::io::Write,
) -> Result<Vec<VerifyCheck>, ToolkitError> {
    warn_of_two_parents(supplied, typed_to_wire, stderr);
    if is_multisig {
        return emit_multisig_checks(
            expected,
            supplied,
            typed_to_wire,
            no_auto_repair,
            json_context,
            stdout,
            stderr,
        );
    }
    let mut checks = Vec::with_capacity(9);
    let watch_only = expected.ms1.first().map(|s| s.is_empty()).unwrap_or(true);

    // 1. ms1_decode + 2. ms1_entropy_match — both pass-vacuously for watch-only.
    if watch_only {
        checks.push(VerifyCheck {
            name: "ms1_decode".into(),
            failure: FailClass::Invalid,
            passed: true,
            detail: "skipped: watch-only slot".into(),
            decode_error: Some("skipped: watch-only slot".into()),
            ..Default::default()
        });
        checks.push(VerifyCheck {
            name: "ms1_entropy_match".into(),
            failure: FailClass::No,
            passed: true,
            detail: "skipped: watch-only slot".into(),
            decode_error: Some("skipped: watch-only slot".into()),
            ..Default::default()
        });
    } else {
        let supplied_ms1 = supplied.ms1.first().map(|s| s.as_str()).unwrap_or("");
        let expected_ms1 = expected.ms1.first().map(|s| s.as_str()).unwrap_or("");
        let mut rows = ms1_card_checks(supplied_ms1, expected_ms1, no_auto_repair);
        if supplied.ms1.len() > 1 {
            name_ms1_card(&mut rows, 0);
        }
        checks.extend(rows);
    }

    // 3. mk1_decode — must succeed for checks 4/5/6 to run.
    let mk1_strs: Vec<&str> = supplied.mk1.iter().map(|s| s.as_str()).collect();
    let mk_card_result = crate::repair::decode_mk1(&mk1_strs);
    match &mk_card_result {
        Ok(_) => {
            checks.push(VerifyCheck {
                name: "mk1_decode".into(),
                failure: FailClass::Invalid,
                passed: true,
                detail: "decoded successfully".into(),
                ..Default::default()
            });
        }
        Err(e) => {
            // v0.22.1 Phase 4 site #2 — auto-fire on supplied mk1 (single-sig) decode-fail.
            if !no_auto_repair {
                let chunks: Vec<String> = supplied.mk1.to_vec();
                crate::repair::try_repair_and_short_circuit(
                    crate::repair::CardKind::Mk1,
                    &chunks,
                    stdout,
                    stderr,
                    json_context,
                )?;
            }
            let err_msg = crate::friendly::friendly_mk_codec(e);
            checks.push(VerifyCheck {
                name: "mk1_decode".into(),
                failure: FailClass::Invalid,
                passed: false,
                detail: err_msg.clone(),
                decode_error: Some(err_msg),
                ..Default::default()
            });
            // 4/5/6 cascade-skipped.
            for n in MK1_COMPARISONS {
                checks.push(VerifyCheck {
                    name: n.into(),
                    failure: FailClass::No,
                    passed: true,
                    detail: "mk1 decode failed; check cannot run".into(),
                    decode_error: Some("skipped: mk1 decode failed".into()),
                    ..Default::default()
                });
            }
            checks.extend(crate::wallet_tie::bundle_rows(
                expected_wallet_tie(expected),
                &[(None, Err("skipped: mk1 decode failed".into()))],
            ));
            // Try md1 anyway for diagnostic completeness.
            emit_md1_checks(
                expected,
                supplied,
                &mut checks,
                no_auto_repair,
                json_context,
                stdout,
                stderr,
            )?;
            return Ok(checks);
        }
    }
    let mk_card = mk_card_result.expect("Ok branch handled above");

    // expected.mk1 is MkField::Single for single-sig. Caller invariant: only
    // multisig dispatch passes MkField::Multi (handled in emit_multisig_checks).
    let expected_mk1_strs: Vec<&str> = match &expected.mk1 {
        crate::format::MkField::Single(v) => v.iter().map(|s| s.as_str()).collect(),
        crate::format::MkField::Multi(_) => {
            unreachable!("single-sig branch reached MkField::Multi — caller invariant violation")
        }
    };
    let exp_card =
        crate::repair::decode_mk1(&expected_mk1_strs).expect("expected bundle is well-formed");

    // 4. mk1_xpub_match.
    let exp_xpub = exp_card.xpub.to_string();
    let act_xpub = mk_card.xpub.to_string();
    if crate::synthesize::same_xpub(&exp_card.xpub, &mk_card.xpub) {
        checks.push(VerifyCheck {
            name: "mk1_xpub_match".into(),
            failure: FailClass::No,
            passed: true,
            detail: "xpub matches".into(),
            ..Default::default()
        });
    } else {
        let diff = VerifyCheck::diff_offset(&exp_xpub, &act_xpub);
        checks.push(VerifyCheck {
            name: "mk1_xpub_match".into(),
            failure: FailClass::No,
            passed: false,
            detail: "xpub does not match".into(),
            expected: Some(exp_xpub),
            actual: Some(act_xpub),
            diff_byte_offset: Some(diff),
            decode_error: None,
        });
    }

    // 5. mk1_fingerprint_match.
    let exp_fp = exp_card
        .origin_fingerprint
        .map(|f| f.to_string())
        .unwrap_or_default();
    let act_fp = mk_card
        .origin_fingerprint
        .map(|f| f.to_string())
        .unwrap_or_default();
    if exp_fp == act_fp {
        checks.push(VerifyCheck {
            name: "mk1_fingerprint_match".into(),
            failure: FailClass::No,
            passed: true,
            detail: "fingerprint matches".into(),
            ..Default::default()
        });
    } else {
        let diff = VerifyCheck::diff_offset(&exp_fp, &act_fp);
        checks.push(VerifyCheck {
            name: "mk1_fingerprint_match".into(),
            failure: FailClass::No,
            passed: false,
            detail: "fingerprint does not match".into(),
            expected: Some(exp_fp),
            actual: Some(act_fp),
            diff_byte_offset: Some(diff),
            decode_error: None,
        });
    }

    // 6. mk1_path_match.
    let exp_path = exp_card.origin_path.to_string();
    let act_path = mk_card.origin_path.to_string();
    let supplied_md1: Vec<&str> = supplied.md1.iter().map(String::as_str).collect();
    let supplied_wallet = crate::cmd::restore::reassemble_any_form_with_opts(
        &supplied_md1,
        md_codec::DecodeOpts::partial(),
    )
    .ok();
    let conflict = supplied_wallet
        .as_ref()
        .and_then(|d| key_card_against_md1_path(&mk_card, d, 0));
    if let Some(detail) = conflict {
        checks.push(VerifyCheck {
            name: "mk1_path_match".into(),
            failure: FailClass::No,
            passed: false,
            detail,
            ..Default::default()
        });
    } else if exp_path == act_path {
        checks.push(VerifyCheck {
            name: "mk1_path_match".into(),
            failure: FailClass::No,
            passed: true,
            detail: "path matches".into(),
            ..Default::default()
        });
    } else {
        let diff = VerifyCheck::diff_offset(&exp_path, &act_path);
        checks.push(VerifyCheck {
            name: "mk1_path_match".into(),
            failure: FailClass::No,
            passed: false,
            detail: "path does not match".into(),
            expected: Some(exp_path),
            actual: Some(act_path),
            diff_byte_offset: Some(diff),
            decode_error: None,
        });
    }

    checks.extend(crate::wallet_tie::bundle_rows(
        expected_wallet_tie(expected),
        &[(None, Ok(&mk_card.wallet_ties[..]))],
    ));

    // 7+8+9: md1.
    emit_md1_checks(
        expected,
        supplied,
        &mut checks,
        no_auto_repair,
        json_context,
        stdout,
        stderr,
    )?;

    Ok(checks)
}

/// SPEC §5.7 multisig 4+7N emission.
///
/// Output ordering: 7N per-cosigner first (interleaved by slot), then 4 shared
/// md1 checks. For each cosigner i in 0..N:
///   ms1_decode[i], ms1_entropy_match[i],
///   mk1_decode[i], mk1_xpub_match[i], mk1_fingerprint_match[i], mk1_path_match[i],
///   mk1_wallet_tie[i].
/// Then shared: md1_decode, md1_wallet_policy, md1_xpub_match, md1_origin_match.
///
/// Watch-only / wif slots (where `expected.ms1[i].is_empty()`): the two ms1
/// checks short-circuit with `passed: true + decode_error: "skipped: watch-only slot"`.
/// Per-cosigner mapping outcome. v0.5 SPEC §5.7 mk1-mapping diagnostic.
/// Precedence when multiple modes apply: `XpubNotInPolicy > DecodeFailed > NotSupplied`.
#[derive(Debug)]
enum MappingFailure {
    NotSupplied,
    DecodeFailed(String),
    XpubNotInPolicy,
}

fn emit_multisig_checks(
    expected: &Bundle,
    supplied: &SuppliedCards,
    typed_to_wire: Option<&[usize]>,
    no_auto_repair: bool,
    json_context: bool,
    stdout: &mut dyn std::io::Write,
    stderr: &mut dyn std::io::Write,
) -> Result<Vec<VerifyCheck>, ToolkitError> {
    let n = expected.ms1.len();
    let mut checks: Vec<VerifyCheck> = Vec::with_capacity(6 * n + 3);

    // Decode expected.mk1 per-cosigner. expected.mk1 is MkField::Multi(Vec<Vec<String>>)
    // for multisig; on legacy single-element MkField::Single(v) self-multisig
    // bundles, treat the single card as cosigner-0 and emit "missing card"
    // failures for the remaining cosigners.
    let expected_mk1_per_cos: Vec<Option<mk_codec::KeyCard>> = match &expected.mk1 {
        crate::format::MkField::Multi(per_cosigner) => per_cosigner
            .iter()
            .map(|chunks| {
                let strs: Vec<&str> = chunks.iter().map(|s| s.as_str()).collect();
                crate::repair::decode_mk1(&strs).ok()
            })
            .collect(),
        crate::format::MkField::Single(v) => {
            let strs: Vec<&str> = v.iter().map(|s| s.as_str()).collect();
            let mut out = vec![crate::repair::decode_mk1(&strs).ok()];
            out.resize_with(n, || None);
            out
        }
    };

    // Group supplied.mk1 by chunk_set_id; remember per-group decode outcome
    // (Ok(card) or Err(message)) so the mapping diagnostic can distinguish
    // DecodeFailed from NotSupplied.
    // scratch fix #13: group in FIRST-SEEN order, not chunk_set_id order.
    let groups = mk1_card_groups(supplied.mk1);
    // v0.22.1 Phase 4 site #5 — auto-fire on per-group supplied mk1 decode-fail.
    // The closure-return is `Result<Result<KeyCard, String>, ToolkitError>`:
    // outer Result threads RepairShortCircuit via `?` after collect; inner
    // Result preserves the per-group diagnostic message for MappingFailure.
    let supplied_decoded: Vec<Result<mk_codec::KeyCard, String>> = groups
        .iter()
        .map(
            |g| -> Result<Result<mk_codec::KeyCard, String>, ToolkitError> {
                match crate::repair::decode_mk1(g) {
                    Ok(card) => Ok(Ok(card)),
                    Err(e) => {
                        if !no_auto_repair {
                            let chunk_strs: Vec<String> =
                                g.iter().map(|s| (*s).to_string()).collect();
                            crate::repair::try_repair_and_short_circuit(
                                crate::repair::CardKind::Mk1,
                                &chunk_strs,
                                stdout,
                                stderr,
                                json_context,
                            )?;
                        }
                        Ok(Err(crate::friendly::friendly_mk_codec(&e)))
                    }
                }
            },
        )
        .collect::<Result<Vec<_>, _>>()?;

    // Decode supplied.md1 once for cosigner-mapping by tlv.pubkeys.
    // v0.22.1 Phase 4 site #6 — auto-fire on supplied md1 (multisig) decode-fail.
    // P2.2 (pathless partial-decode): opt this SUPPLIED-card decode into the
    // partial-allowing entry. A `canonical_origin == None` supplied card with an
    // elided-and-unresolvable origin (a "dead card") now decodes Ok (its
    // `tlv.pubkeys` stay available for correct cosigner-mapping) instead of
    // erroring — so (a) the auto-repair trigger below does NOT fire on an intact
    // dead card (M-3b clean fall-through: `is_err()` is false), and (b) the
    // origin-excluding structural checks can pass, letting the verdict gate
    // (run/verify_emit_from_expected) downgrade an otherwise-`ok` verdict to
    // `partial`/exit 4. Every other decode check — per-chunk BCH, cross-chunk
    // content-id oracle — stays enforced under partial: a doctored-content-id
    // dead card still errors here → `md1_decode` fails → `mismatch` (NOT a
    // false-pass, NOT `partial`).
    let supplied_md1_strs: Vec<&str> = supplied.md1.iter().map(|s| s.as_str()).collect();
    let supplied_md_decoded = crate::cmd::restore::reassemble_any_form_with_opts(
        &supplied_md1_strs,
        md_codec::DecodeOpts::partial(),
    );
    if supplied_md_decoded.is_err() && !no_auto_repair {
        let chunks: Vec<String> = supplied.md1.to_vec();
        crate::repair::try_repair_and_short_circuit(
            crate::repair::CardKind::Md1,
            &chunks,
            stdout,
            stderr,
            json_context,
        )?;
    }

    // B.2: positional fallback condition refactored to match for clarity.
    let needs_positional_fallback = match supplied_md_decoded.as_ref() {
        Err(_) => true,
        Ok(d) => d.tlv.pubkeys.is_none(),
    };

    // Map decoded supplied groups → cosigner positions, tracking failure modes.
    // B.4: Vec<Result<&KeyCard, MappingFailure>> with precedence enforcement.
    let mut card_for_cosigner: Vec<Result<&mk_codec::KeyCard, MappingFailure>> =
        (0..n).map(|_| Err(MappingFailure::NotSupplied)).collect();

    if !needs_positional_fallback {
        let desc = supplied_md_decoded
            .as_ref()
            .expect("Ok per needs_positional_fallback");
        let pubkeys = desc
            .tlv
            .pubkeys
            .as_ref()
            .expect("Some per needs_positional_fallback");
        // md1 stores keys by first occurrence; the holder's cards/slots are typed
        // order. Translate each stored index to its typed index (identity when
        // no map). A stored index absent from the map has no typed index and
        // places nothing (never unwrap: the supplied md1 is holder input).
        let typed_of = |stored: u8| -> Option<usize> {
            match typed_to_wire {
                None => Some(stored as usize),
                Some(m) => m.iter().position(|w| *w == stored as usize),
            }
        };
        let typed_pubkeys: Vec<(usize, [u8; 65])> = pubkeys
            .iter()
            .filter_map(|(s, b)| typed_of(*s).map(|t| (t, b.key)))
            .collect();
        // First pass: place decoded groups into matching cosigner slots by xpub.
        let mut unplaced_groups = 0usize;
        for (gi, decode_res) in supplied_decoded.iter().enumerate() {
            if let Ok(card) = decode_res {
                let want = crate::synthesize::xpub_to_65(&card.xpub);
                // Prefer slot gi if its typed pubkey matches.
                if gi < n
                    && typed_pubkeys.iter().any(|(t, b)| *t == gi && b == &want)
                    && matches!(card_for_cosigner[gi], Err(MappingFailure::NotSupplied))
                {
                    card_for_cosigner[gi] = Ok(card);
                    continue;
                }
                // Otherwise the first unfilled typed index whose pubkey matches.
                if let Some(t) = typed_pubkeys
                    .iter()
                    .filter(|(t, b)| {
                        b == &want
                            && *t < n
                            && matches!(card_for_cosigner[*t], Err(MappingFailure::NotSupplied))
                    })
                    .map(|(t, _)| *t)
                    .min()
                {
                    card_for_cosigner[t] = Ok(card);
                } else {
                    // scratch fix #12: defer the blame until every matching card
                    // has been placed.
                    unplaced_groups += 1;
                }
            }
        }
        for _ in 0..unplaced_groups {
            for slot in card_for_cosigner.iter_mut() {
                if matches!(slot, Err(MappingFailure::NotSupplied)) {
                    *slot = Err(MappingFailure::XpubNotInPolicy);
                    break;
                }
            }
        }
        // Second pass: any remaining group with DecodeFailed promotes a NotSupplied slot.
        // Precedence: XpubNotInPolicy > DecodeFailed > NotSupplied.
        for decode_res in &supplied_decoded {
            if let Err(msg) = decode_res {
                for slot in card_for_cosigner.iter_mut() {
                    if matches!(slot, Err(MappingFailure::NotSupplied)) {
                        *slot = Err(MappingFailure::DecodeFailed(msg.clone()));
                        break;
                    }
                }
            }
        }
    } else {
        // Positional fallback: position-i decoded card → Ok; per-position decode error → DecodeFailed.
        for (i, slot) in card_for_cosigner.iter_mut().enumerate().take(n) {
            match supplied_decoded.get(i) {
                Some(Ok(c)) => *slot = Ok(c),
                Some(Err(msg)) => *slot = Err(MappingFailure::DecodeFailed(msg.clone())),
                None => {} // stays NotSupplied
            }
        }
    }

    // A card that no slot took and no slot row reports.
    let reported = card_for_cosigner
        .iter()
        .filter(|c| {
            matches!(
                c,
                Err(MappingFailure::XpubNotInPolicy | MappingFailure::DecodeFailed(_))
            )
        })
        .count();
    let left_over: Vec<usize> = supplied_decoded
        .iter()
        .enumerate()
        .filter(|(_, decoded)| match decoded {
            Ok(card) => !card_for_cosigner
                .iter()
                .any(|c| matches!(c, Ok(placed) if std::ptr::eq(*placed, card))),
            Err(_) => true,
        })
        .map(|(gi, _)| gi)
        .skip(reported)
        .collect();

    let cards: Vec<_> = card_for_cosigner
        .iter()
        .enumerate()
        .map(|(i, card)| {
            let card = card.as_ref().map(|card| &card.wallet_ties[..]);
            let why = |failure: &MappingFailure| match failure {
                MappingFailure::NotSupplied => format!("skipped: mk1[{i}] not supplied"),
                _ => format!("skipped: mk1[{i}] decode failed"),
            };
            (Some(i), card.map_err(why))
        })
        .collect();
    let mut tie_rows =
        crate::wallet_tie::bundle_rows(expected_wallet_tie(expected), &cards).into_iter();

    // 7N per-cosigner emission.
    #[allow(clippy::needless_range_loop)]
    for i in 0..n {
        let exp_ms1 = expected.ms1.get(i).map(|s| s.as_str()).unwrap_or("");
        let watch_only_slot = exp_ms1.is_empty();
        let sup_ms1 = supplied.ms1.get(i).map(|s| s.as_str());

        // SPEC §5.7 four-case ms1_decode[i] + ms1_entropy_match[i].
        if watch_only_slot {
            // Case 1: watch-only slot — pass-vacuously regardless of supplied.
            checks.push(VerifyCheck {
                name: format!("ms1_decode[{}]", i),
                failure: FailClass::Invalid,
                passed: true,
                detail: "skipped: watch-only slot".into(),
                decode_error: Some("skipped: watch-only slot".into()),
                ..Default::default()
            });
            checks.push(VerifyCheck {
                name: format!("ms1_entropy_match[{}]", i),
                failure: FailClass::No,
                passed: true,
                detail: "skipped: watch-only slot".into(),
                decode_error: Some("skipped: watch-only slot".into()),
                ..Default::default()
            });
        } else if let Some(s) = sup_ms1.filter(|s| !s.is_empty()) {
            match ms_codec::decode(s) {
                Ok(_) => {
                    // Case 2: full-mode, supplied present, decodes Ok.
                    checks.push(VerifyCheck {
                        name: format!("ms1_decode[{}]", i),
                        failure: FailClass::Invalid,
                        passed: true,
                        detail: format!("cosigner[{}] ms1 decoded", i),
                        ..Default::default()
                    });
                    if same_ms1_card(s, exp_ms1) {
                        checks.push(VerifyCheck {
                            name: format!("ms1_entropy_match[{}]", i),
                            failure: FailClass::No,
                            passed: true,
                            detail: format!("cosigner[{i}] {}", ms1_match_words(s, exp_ms1)),
                            ..Default::default()
                        });
                    } else {
                        checks.push(VerifyCheck {
                            name: format!("ms1_entropy_match[{}]", i),
                            failure: FailClass::No,
                            passed: false,
                            detail: format!("cosigner[{}] ms1 differs", i),
                            ..Default::default()
                        });
                    }
                }
                Err(e) => {
                    // v0.22.1 Phase 4 site #7 → Cycle F C1 — per-cosigner
                    // ground-truth compare (mirrors the single-sig site
                    // above; see `ms1_ground_truth_compare` doc-comment).
                    // Invariant (SPEC §3/§8.1): non-watch-only cosigner slot →
                    // the typed-seed ground truth for this index is present.
                    debug_assert!(
                        !exp_ms1.is_empty(),
                        "verify-bundle multisig ms1 compare reached with empty ground truth (watch-only must skip)"
                    );
                    let ground_truth = if !no_auto_repair {
                        ms1_ground_truth_compare(s, exp_ms1)
                    } else {
                        None
                    };
                    match ground_truth {
                        Some(true) => {
                            checks.push(VerifyCheck {
                                name: format!("ms1_decode[{}]", i),
                                failure: FailClass::Invalid,
                                passed: true,
                                detail: format!(
                                    "cosigner[{}] recovered via auto-repair, confirmed against \
                                        expected seed",
                                    i
                                ),
                                ..Default::default()
                            });
                            checks.push(VerifyCheck {
                                name: format!("ms1_entropy_match[{}]", i),
                                failure: FailClass::No,
                                passed: true,
                                detail: format!(
                                    "cosigner[{}] recovered via auto-repair, confirmed against \
                                        expected seed",
                                    i
                                ),
                                ..Default::default()
                            });
                        }
                        Some(false) => {
                            // Mismatch (SPEC §5.5 multisig analogue) — REDACTED
                            // (G5): no seed bytes, diff_byte_offset pinned None.
                            checks.push(VerifyCheck {
                                name: format!("ms1_decode[{}]", i),
                                failure: FailClass::Invalid,
                                passed: true,
                                detail: format!(
                                    "cosigner[{}] recovered via auto-repair (unconfirmed)",
                                    i
                                ),
                                ..Default::default()
                            });
                            checks.push(VerifyCheck {
                                name: format!("ms1_entropy_match[{}]", i),
                                failure: FailClass::No,
                                passed: false,
                                detail: format!(
                                    "cosigner[{}] auto-repair candidate did not match the \
                                        expected seed — this card is not a card for this seed",
                                    i
                                ),
                                ..Default::default()
                            });
                        }
                        None => {
                            // Case 3: full-mode, supplied present, decodes Err.
                            let err_msg = crate::friendly::friendly_ms_codec(&e);
                            checks.push(VerifyCheck {
                                name: format!("ms1_decode[{}]", i),
                                failure: FailClass::Invalid,
                                passed: false,
                                detail: err_msg.clone(),
                                decode_error: Some(err_msg),
                                ..Default::default()
                            });
                            checks.push(VerifyCheck {
                                name: format!("ms1_entropy_match[{}]", i),
                                failure: FailClass::No,
                                passed: true,
                                detail: format!(
                                    "cosigner[{}] ms1 decode failed; entropy match cannot run",
                                    i
                                ),
                                decode_error: Some("skipped: ms1 decode failed".into()),
                                ..Default::default()
                            });
                        }
                    }
                }
            }
        } else {
            // Case 4: full-mode, supplied absent. v0.5 SPEC §5.7 — passed: false.
            checks.push(VerifyCheck {
                name: format!("ms1_decode[{}]", i),
                failure: FailClass::Invalid,
                passed: false,
                detail: format!(
                    "cosigner[{}] ms1 expected (full-mode bundle) but not supplied",
                    i
                ),
                decode_error: Some(format!(
                    "error: ms1[{}] expected (full-mode bundle) but not supplied",
                    i
                )),
                ..Default::default()
            });
            checks.push(VerifyCheck {
                name: format!("ms1_entropy_match[{}]", i),
                failure: FailClass::No,
                passed: false,
                detail: format!("cosigner[{}] ms1 not supplied", i),
                decode_error: Some(format!("skipped: ms1[{}] not supplied", i)),
                ..Default::default()
            });
        }

        // mk1_decode[i] + mk1_xpub_match[i] + mk1_fingerprint_match[i] + mk1_path_match[i].
        let sup_card_result = &card_for_cosigner[i];
        let exp_card = expected_mk1_per_cos.get(i).and_then(|o| o.as_ref());
        match (sup_card_result, exp_card) {
            (Ok(sup), Some(exp)) => {
                checks.push(VerifyCheck {
                    name: format!("mk1_decode[{}]", i),
                    failure: FailClass::Invalid,
                    passed: true,
                    detail: format!("cosigner[{}] mk1 decoded", i),
                    ..Default::default()
                });
                let exp_x = exp.xpub.to_string();
                let act_x = sup.xpub.to_string();
                if crate::synthesize::same_xpub(&exp.xpub, &sup.xpub) {
                    checks.push(VerifyCheck {
                        name: format!("mk1_xpub_match[{}]", i),
                        failure: FailClass::No,
                        passed: true,
                        detail: format!("cosigner[{}] xpub matches", i),
                        ..Default::default()
                    });
                } else {
                    let diff = VerifyCheck::diff_offset(&exp_x, &act_x);
                    checks.push(VerifyCheck {
                        name: format!("mk1_xpub_match[{}]", i),
                        failure: FailClass::No,
                        passed: false,
                        detail: format!("cosigner[{}] xpub mismatch", i),
                        expected: Some(exp_x),
                        actual: Some(act_x),
                        diff_byte_offset: Some(diff),
                        decode_error: None,
                    });
                }
                let exp_fp = exp
                    .origin_fingerprint
                    .map(|f| f.to_string())
                    .unwrap_or_default();
                let act_fp = sup
                    .origin_fingerprint
                    .map(|f| f.to_string())
                    .unwrap_or_default();
                if exp_fp == act_fp {
                    checks.push(VerifyCheck {
                        name: format!("mk1_fingerprint_match[{}]", i),
                        failure: FailClass::No,
                        passed: true,
                        detail: format!("cosigner[{}] fingerprint matches", i),
                        ..Default::default()
                    });
                } else {
                    let diff = VerifyCheck::diff_offset(&exp_fp, &act_fp);
                    checks.push(VerifyCheck {
                        name: format!("mk1_fingerprint_match[{}]", i),
                        failure: FailClass::No,
                        passed: false,
                        detail: format!("cosigner[{}] fingerprint mismatch", i),
                        expected: Some(exp_fp),
                        actual: Some(act_fp),
                        diff_byte_offset: Some(diff),
                        decode_error: None,
                    });
                }
                let exp_p = exp.origin_path.to_string();
                let act_p = sup.origin_path.to_string();
                let wire = typed_to_wire.map_or(Some(i), |m| m.get(i).copied());
                let conflict = match (supplied_md_decoded.as_ref(), wire) {
                    (Ok(d), Some(w)) => key_card_against_md1_path(sup, d, w),
                    _ => None,
                };
                if let Some(detail) = conflict {
                    checks.push(VerifyCheck {
                        name: format!("mk1_path_match[{}]", i),
                        failure: FailClass::No,
                        passed: false,
                        detail: format!("cosigner[{}] {detail}", i),
                        ..Default::default()
                    });
                } else if exp_p == act_p {
                    checks.push(VerifyCheck {
                        name: format!("mk1_path_match[{}]", i),
                        failure: FailClass::No,
                        passed: true,
                        detail: format!("cosigner[{}] path matches", i),
                        ..Default::default()
                    });
                } else {
                    let diff = VerifyCheck::diff_offset(&exp_p, &act_p);
                    checks.push(VerifyCheck {
                        name: format!("mk1_path_match[{}]", i),
                        failure: FailClass::No,
                        passed: false,
                        detail: format!("cosigner[{}] path mismatch", i),
                        expected: Some(exp_p),
                        actual: Some(act_p),
                        diff_byte_offset: Some(diff),
                        decode_error: None,
                    });
                }
            }
            (Err(failure), _) => {
                // SPEC §5.7 mk1-mapping diagnostic: distinguish three failure modes.
                let (detail, decode_error) = match failure {
                    MappingFailure::NotSupplied => (
                        format!("cosigner[{}] mk1 not supplied", i),
                        format!("skipped: mk1[{}] not supplied", i),
                    ),
                    MappingFailure::DecodeFailed(msg) => {
                        (format!("cosigner[{}] mk1 decode failed", i), msg.clone())
                    }
                    MappingFailure::XpubNotInPolicy => (
                        format!(
                            "cosigner[{}] supplied mk1 card xpub absent from descriptor policy",
                            i
                        ),
                        "supplied mk1 card xpub absent from descriptor policy".to_string(),
                    ),
                };
                checks.push(VerifyCheck {
                    name: format!("mk1_decode[{}]", i),
                    failure: FailClass::Invalid,
                    passed: false,
                    detail,
                    decode_error: Some(decode_error),
                    ..Default::default()
                });
                // Cascade-skip dependent checks: passed=true (vacuous-skip; no oracle).
                for nm in MK1_COMPARISONS {
                    checks.push(VerifyCheck {
                        name: format!("{}[{}]", nm, i),
                        failure: FailClass::No,
                        passed: true,
                        detail: format!("cosigner[{}] mk1 decode failed; cannot evaluate", i),
                        decode_error: Some(format!("skipped: mk1[{}] decode failed", i)),
                        ..Default::default()
                    });
                }
            }
            (Ok(_), None) => {
                // Expected card unavailable (legacy MkField::Single beyond i=0): treat as
                // unknown — supplied card decoded but no comparison oracle.
                checks.push(VerifyCheck {
                    name: format!("mk1_decode[{}]", i),
                    failure: FailClass::Invalid,
                    passed: true,
                    detail: format!("cosigner[{}] mk1 decoded; no expected oracle", i),
                    ..Default::default()
                });
                for nm in MK1_COMPARISONS {
                    checks.push(VerifyCheck {
                        name: format!("{}[{}]", nm, i),
                        failure: FailClass::No,
                        passed: true,
                        detail: format!("cosigner[{}] no expected mk1 oracle", i),
                        decode_error: Some(format!("skipped: expected mk1[{}] not available", i)),
                        ..Default::default()
                    });
                }
            }
        }
        checks.extend(tie_rows.next());
    }

    // 3 shared md1 checks.
    let expected_md1_strs: Vec<&str> = expected.md1.iter().map(|s| s.as_str()).collect();
    let expected_md_decoded =
        md_codec::chunk::reassemble(&expected_md1_strs).expect("expected bundle is well-formed");

    match supplied_md_decoded.as_ref() {
        Ok(desc) => {
            checks.push(VerifyCheck {
                name: "md1_decode".into(),
                failure: FailClass::Invalid,
                passed: true,
                detail: "decoded successfully".into(),
                ..Default::default()
            });
            let wp = desc.is_wallet_policy();
            if wp {
                checks.push(VerifyCheck {
                    name: "md1_wallet_policy".into(),
                    failure: FailClass::Invalid,
                    passed: true,
                    detail: "wallet-policy mode confirmed".into(),
                    ..Default::default()
                });
                // md1_xpub_match — H1 (cycle-1): widened from a sorted-pubkey-
                // multiset-only compare (B.3 SPEC §5.7) to ALSO require a
                // STRUCTURAL decoded-policy compare. The legacy multiset gate
                // GREEN-lit a supplied md1 that reconstructs a DIFFERENT wallet
                // (wrong threshold / sorted-vs-unsorted / script-type-wrapper /
                // divergent change-chain multipath) whenever its cosigner pubkey
                // SET matched — a false-assurance hole. The widened gate compares
                // the derived `md_codec::Descriptor` structure:
                //   - `tree ==`            → Tag (Multi/SortedMulti/Tr/…) + threshold
                //                            `k` + script-type wrapper + nesting
                //                            (distinguishes `sh(multi)` from
                //                            `sh(wsh(multi))`) + index-aware per-slot
                //                            binding (`Body::MultiKeys.indices` order).
                //   - `use_site_path ==`   → the change-chain / multipath
                //                            alternatives (`<0;1>` vs `<2;3>`,
                //                            presence/count) that fix the WATCHED
                //                            ADDRESS SET (md-codec `derive_address`).
                //   - per-`@N` `tlv.use_site_path_overrides ==` → the per-cosigner
                //                            override paths that ALSO fix the
                //                            address set (the #25/#26 silent-wrong-
                //                            address class).
                // Origins (`path_decl` + the origin/fingerprint TLV columns) are
                // EXCLUDED: they carry legitimate elision/canonicalization variance
                // (bug-hunt L14) and binding them would false-FAIL a legit
                // origin-elided descriptor-mode backup — the exact class the v0.5.0
                // B.3 multiset change exists to tolerate.
                //
                // FALSE-FAIL SAFETY BASIS — the DECODE BOUNDARY, not field stability:
                // both operands here are DECODED md1 (`expected_md_decoded` /
                // `desc`). md-codec's decoder enforces canonical form on every
                // `Descriptor` (ascending placeholder first-occurrences; rejected
                // `@0`/baseline-redundant overrides; ascending TLV idx column), so
                // two semantically-identical wallets decode to byte-identical `tree`
                // labels AND `use_site_path_overrides` `@N` keys. Hence `==` over
                // these decoded fields cannot false-fail a legitimately-equal
                // wallet. (The baseline `use_site_path` is additionally intrinsically
                // stable — it has no in-field canonicalization; the override map IS
                // canonicalization-touched but is made `==`-safe by this same decode
                // boundary. Per plan-doc R0 round-2 m-NEW-1: the precise basis is
                // decode-boundary canonicalization, NOT `validate_multipath_consistency`,
                // which only checks alt-COUNT equality.)
                let policy_match = expected_md_decoded.tree == desc.tree
                    && expected_md_decoded.use_site_path == desc.use_site_path
                    && expected_md_decoded.tlv.use_site_path_overrides
                        == desc.tlv.use_site_path_overrides;
                let exp_pubs: Vec<[u8; 65]> = expected_md_decoded
                    .tlv
                    .pubkeys
                    .as_ref()
                    .map(|v| v.iter().map(|(_, b)| b.key).collect())
                    .unwrap_or_default();
                let act_pubs: Vec<[u8; 65]> = desc
                    .tlv
                    .pubkeys
                    .as_ref()
                    .map(|v| v.iter().map(|(_, b)| b.key).collect())
                    .unwrap_or_default();
                let mut exp_sorted = exp_pubs.clone();
                let mut act_sorted = act_pubs.clone();
                exp_sorted.sort();
                act_sorted.sort();
                let pubkeys_match = exp_sorted == act_sorted;
                // NAME unchanged (`md1_xpub_match`) per Q-WIRE — only the `passed`
                // predicate widens; the `--json` `checks[]` wire-shape is identical.
                if policy_match && pubkeys_match {
                    checks.push(VerifyCheck {
                        name: "md1_xpub_match".into(),
                        failure: FailClass::No,
                        passed: true,
                        detail: format!(
                            "all {} pubkeys match expected (multiset) and decoded policy \
                             (tree + use-site path) matches",
                            exp_pubs.len()
                        ),
                        ..Default::default()
                    });
                } else if !policy_match {
                    // Structural divergence (wrong threshold / sorted-vs-unsorted /
                    // script-type-wrapper / divergent change-chain multipath /
                    // per-`@N` use-site override). Reconstructs a DIFFERENT wallet
                    // even if the pubkey SET matched.
                    let mut classes: Vec<&str> = Vec::new();
                    if expected_md_decoded.tree != desc.tree {
                        classes.push("policy tree (threshold/script-type/order)");
                    }
                    if expected_md_decoded.use_site_path != desc.use_site_path {
                        classes.push("use-site path (change-chain/multipath)");
                    }
                    if expected_md_decoded.tlv.use_site_path_overrides
                        != desc.tlv.use_site_path_overrides
                    {
                        classes.push("per-cosigner use-site override");
                    }
                    checks.push(VerifyCheck {
                        name: "md1_xpub_match".into(),
                        failure: FailClass::No,
                        passed: false,
                        detail: format!(
                            "md1 is not the wallet this run's options describe: {}",
                            classes.join(", ")
                        ),
                        expected: Some(format!("{:?}", expected_md_decoded.tree)),
                        actual: Some(format!("{:?}", desc.tree)),
                        diff_byte_offset: None,
                        decode_error: None,
                    });
                } else {
                    let exp_hex = exp_pubs
                        .iter()
                        .map(hex::encode)
                        .collect::<Vec<_>>()
                        .join(",");
                    let act_hex = act_pubs
                        .iter()
                        .map(hex::encode)
                        .collect::<Vec<_>>()
                        .join(",");
                    let diff = VerifyCheck::diff_offset(&exp_hex, &act_hex);
                    checks.push(VerifyCheck {
                        name: "md1_xpub_match".into(),
                        failure: FailClass::No,
                        passed: false,
                        detail: "md1 pubkeys differ from expected set".into(),
                        expected: Some(exp_hex),
                        actual: Some(act_hex),
                        diff_byte_offset: Some(diff),
                        decode_error: None,
                    });
                }
            } else {
                checks.push(VerifyCheck {
                    name: "md1_wallet_policy".into(),
                    failure: FailClass::Invalid,
                    passed: false,
                    detail: "descriptor is template-only (no pubkeys TLV)".into(),
                    decode_error: Some("not in wallet-policy mode".into()),
                    ..Default::default()
                });
                checks.push(VerifyCheck {
                    name: "md1_xpub_match".into(),
                    failure: FailClass::No,
                    passed: true,
                    detail: "skipped: not in wallet-policy mode".into(),
                    decode_error: Some("skipped: not in wallet-policy mode".into()),
                    ..Default::default()
                });
            }
            // EMITTED ON EVERY BRANCH, not just the happy one. A check that
            // appears only when other checks pass is not part of the schema --
            // `--json` consumers read a FIXED list, and a row that sometimes
            // vanishes is worse than no row, because its absence reads as
            // "nothing to say" rather than "not evaluated".
            checks.push(md1_origin_check(&expected_md_decoded, desc, typed_to_wire));
        }
        Err(e) => {
            let err_msg = crate::friendly::friendly_md_codec(e);
            checks.push(VerifyCheck {
                name: "md1_decode".into(),
                failure: FailClass::Invalid,
                passed: false,
                detail: err_msg.clone(),
                decode_error: Some(err_msg),
                ..Default::default()
            });
            checks.push(VerifyCheck {
                name: "md1_wallet_policy".into(),
                failure: FailClass::Invalid,
                passed: true,
                detail: "skipped: md1 decode failed".into(),
                decode_error: Some("skipped: md1 decode failed".into()),
                ..Default::default()
            });
            checks.push(VerifyCheck {
                name: "md1_xpub_match".into(),
                failure: FailClass::No,
                passed: true,
                detail: "skipped: md1 decode failed".into(),
                decode_error: Some("skipped: md1 decode failed".into()),
                ..Default::default()
            });
            checks.push(VerifyCheck {
                name: "md1_origin_match".into(),
                failure: FailClass::No,
                passed: true,
                detail: "skipped: md1 decode failed".into(),
                decode_error: Some("skipped: md1 decode failed".into()),
                ..Default::default()
            });
        }
    }

    for gi in left_over {
        checks.push(VerifyCheck {
            name: "mk1_xpub_match".into(),
            failure: FailClass::No,
            passed: false,
            detail: format!("--mk1 card {} matches no cosigner of this bundle", gi + 1),
            ..Default::default()
        });
    }

    Ok(checks)
}

/// Emit md1_decode + md1_wallet_policy + md1_xpub_match (checks 7-9 of SPEC §5.7).
fn emit_md1_checks(
    expected: &Bundle,
    supplied: &SuppliedCards,
    checks: &mut Vec<VerifyCheck>,
    no_auto_repair: bool,
    json_context: bool,
    stdout: &mut dyn std::io::Write,
    stderr: &mut dyn std::io::Write,
) -> Result<(), ToolkitError> {
    let supplied_md1: Vec<&str> = supplied.md1.iter().map(|s| s.as_str()).collect();
    // P2.2 (pathless partial-decode): opt the SUPPLIED single-sig md1 decode
    // into the partial-allowing entry (symmetric with the multisig site). A dead
    // card decodes Ok (origin-excluding `md1_xpub_match` can then pass) so the
    // verdict gate downgrades `ok` → `partial`/exit 4; the auto-repair trigger in
    // the `Err` arm below does NOT fire on an intact dead card (M-3b). The
    // content-id oracle stays enforced (a doctored dead card still errors here →
    // `md1_decode` fails → `mismatch`). Expected-card decode (`:exp_desc`) stays
    // STRICT — the synthesized expected always carries an explicit origin.
    match crate::cmd::restore::reassemble_any_form_with_opts(
        &supplied_md1,
        md_codec::DecodeOpts::partial(),
    ) {
        Ok(desc) => {
            checks.push(VerifyCheck {
                name: "md1_decode".into(),
                failure: FailClass::Invalid,
                passed: true,
                detail: "decoded successfully".into(),
                ..Default::default()
            });
            let wp = desc.is_wallet_policy();
            if wp {
                checks.push(VerifyCheck {
                    name: "md1_wallet_policy".into(),
                    failure: FailClass::Invalid,
                    passed: true,
                    detail: "wallet-policy mode confirmed".into(),
                    ..Default::default()
                });
                // 9. md1_xpub_match — compare descriptor's first pubkey to expected mk1's xpub.
                let expected_md1: Vec<&str> = expected.md1.iter().map(|s| s.as_str()).collect();
                let exp_desc = md_codec::chunk::reassemble(&expected_md1)
                    .expect("expected bundle is well-formed");
                let exp_xpub = exp_desc
                    .tlv
                    .pubkeys
                    .as_ref()
                    .and_then(|v| v.first())
                    .map(|(_, b)| b.key);
                let act_xpub = desc
                    .tlv
                    .pubkeys
                    .as_ref()
                    .and_then(|v| v.first())
                    .map(|(_, b)| b.key);
                let xpub_match = exp_xpub == act_xpub;
                // FIX #39: the policy (tree + use-site path + overrides) must match too.
                let policy_match = exp_desc.tree == desc.tree
                    && exp_desc.use_site_path == desc.use_site_path
                    && exp_desc.tlv.use_site_path_overrides == desc.tlv.use_site_path_overrides;
                if xpub_match && policy_match {
                    checks.push(VerifyCheck {
                        name: "md1_xpub_match".into(),
                        failure: FailClass::No,
                        passed: true,
                        detail: "65-byte xpub matches expected".into(),
                        ..Default::default()
                    });
                } else if !policy_match {
                    let mut classes: Vec<&str> = Vec::new();
                    if exp_desc.tree != desc.tree {
                        classes.push("policy tree (threshold/script-type/order)");
                    }
                    if exp_desc.use_site_path != desc.use_site_path {
                        classes.push("use-site path (change-chain/multipath)");
                    }
                    if exp_desc.tlv.use_site_path_overrides != desc.tlv.use_site_path_overrides {
                        classes.push("per-cosigner use-site override");
                    }
                    checks.push(VerifyCheck {
                        name: "md1_xpub_match".into(),
                        failure: FailClass::No,
                        passed: false,
                        detail: format!(
                            "md1 is not the wallet this run's options describe: {}",
                            classes.join(", ")
                        ),
                        expected: Some(format!("{:?}", exp_desc.tree)),
                        actual: Some(format!("{:?}", desc.tree)),
                        diff_byte_offset: None,
                        decode_error: None,
                    });
                } else {
                    let exp_hex = exp_xpub.map(hex::encode).unwrap_or_default();
                    let act_hex = act_xpub.map(hex::encode).unwrap_or_default();
                    let diff = VerifyCheck::diff_offset(&exp_hex, &act_hex);
                    checks.push(VerifyCheck {
                        name: "md1_xpub_match".into(),
                        failure: FailClass::No,
                        passed: false,
                        detail: "md1 xpub differs from expected".into(),
                        expected: Some(exp_hex),
                        actual: Some(act_hex),
                        diff_byte_offset: Some(diff),
                        decode_error: None,
                    });
                }
            } else {
                checks.push(VerifyCheck {
                    name: "md1_wallet_policy".into(),
                    failure: FailClass::Invalid,
                    passed: false,
                    detail: "descriptor is template-only (no pubkeys TLV)".into(),
                    decode_error: Some("not in wallet-policy mode".into()),
                    ..Default::default()
                });
                checks.push(VerifyCheck {
                    name: "md1_xpub_match".into(),
                    failure: FailClass::No,
                    passed: true,
                    detail: "skipped: not in wallet-policy mode".into(),
                    decode_error: Some("skipped: not in wallet-policy mode".into()),
                    ..Default::default()
                });
            }
        }
        Err(e) => {
            // v0.22.1 Phase 4 site #8 — auto-fire on supplied md1 decode-fail.
            if !no_auto_repair {
                let chunks: Vec<String> = supplied.md1.to_vec();
                crate::repair::try_repair_and_short_circuit(
                    crate::repair::CardKind::Md1,
                    &chunks,
                    stdout,
                    stderr,
                    json_context,
                )?;
            }
            let err_msg = crate::friendly::friendly_md_codec(&e);
            checks.push(VerifyCheck {
                name: "md1_decode".into(),
                failure: FailClass::Invalid,
                passed: false,
                detail: err_msg.clone(),
                decode_error: Some(err_msg),
                ..Default::default()
            });
            checks.push(VerifyCheck {
                name: "md1_wallet_policy".into(),
                failure: FailClass::Invalid,
                passed: true,
                detail: "skipped: md1 decode failed".into(),
                decode_error: Some("skipped: md1 decode failed".into()),
                ..Default::default()
            });
            checks.push(VerifyCheck {
                name: "md1_xpub_match".into(),
                failure: FailClass::No,
                passed: true,
                detail: "skipped: md1 decode failed".into(),
                decode_error: Some("skipped: md1 decode failed".into()),
                ..Default::default()
            });
        }
    }
    // The fourth md1 row, on this path too. The schema is one list for every
    // wallet shape: a check that exists only for multisig is a check a
    // single-sig consumer cannot rely on.
    checks.push(md1_origin_check_from_strings(&expected.md1, &supplied_md1));
    Ok(())
}

// ============================================================================
// v0.24.0 sub-item 1 — D30 watch-only xpub↔path cross-check.
// ============================================================================

/// Watch-only defense-in-depth cross-check between supplied mk1 cards and the
/// supplied md1 card. Operates entirely on the decoded structs (no seed
/// required); emits stderr WARNING lines for each detected inconsistency.
///
/// Closes `verify-bundle-watch-only-xpub-path-internal-consistency` (D30
/// tier upgrade from `v1+` to `v0.24.0`). Distinct from the existing
/// "compare each card against a synthesized expected Bundle" path: that path
/// holds when the user-supplied template + slots match the cards' origin;
/// the cross-check below is independent of the synthesized expectation and
/// catches mk1↔md1 internal inconsistency even when both cards happen to
/// agree with the synthesized Bundle (e.g. via tampering on both sides).
///
/// Three cross-checks per cosigner (all on already-decoded fields):
///   1. mk1.xpub.depth == md1 OriginPath length.
///   2. mk1.xpub.child_number == md1 OriginPath last component
///      (value + hardened bit).
///   3. mk1.xpub.parent_fingerprint sanity: at depth 0 it must be all-zeros
///      (BIP-32 master invariant); at depth 1 it must equal mk1's claimed
///      origin_fingerprint (the master fingerprint) when the latter is
///      supplied. Deeper paths skip this check (would require deriving the
///      parent xpub, which the watch-only path cannot do).
///
/// Failure mode: stderr WARNING (not hard error). Matches existing watch-only
/// stderr disclaimer pattern (see `run_watch_only` and `run_multisig`'s
/// watch-only branch). The verify-bundle exit code is unchanged.
fn emit_watch_only_xpub_path_cross_check<E: std::io::Write>(
    supplied_mk1: &[String],
    supplied_md1: &[String],
    is_multisig: bool,
    stderr: &mut E,
) {
    // Decode md1; bail silently on failure — the regular `md1_decode` check
    // path will surface decode errors via the VerifyCheck schema.
    let md1_strs: Vec<&str> = supplied_md1.iter().map(|s| s.as_str()).collect();
    let desc = match crate::cmd::restore::reassemble_any_form(&md1_strs) {
        Ok(d) => d,
        Err(_) => return,
    };

    // Map of cosigner index → md1's OriginPath. Use TLV
    // origin_path_overrides if present (per-`@N` override), else path_decl.
    let n = desc.n as usize;
    let md_path_for = |idx: usize| -> Option<md_codec::origin_path::OriginPath> {
        if let Some(overrides) = &desc.tlv.origin_path_overrides {
            if let Some((_, op)) = overrides.iter().find(|(i, _)| *i as usize == idx) {
                return Some(op.clone());
            }
        }
        match &desc.path_decl.paths {
            md_codec::origin_path::PathDeclPaths::Shared(op) => Some(op.clone()),
            md_codec::origin_path::PathDeclPaths::Divergent(v) => v.get(idx).cloned(),
        }
    };

    // Map of cosigner index → claimed master fingerprint (TLV fingerprints,
    // wallet-policy mode only).
    let md_fp_for = |idx: usize| -> Option<[u8; 4]> {
        desc.tlv.fingerprints.as_ref().and_then(|v| {
            v.iter()
                .find(|(i, _)| *i as usize == idx)
                .map(|(_, fp)| *fp)
        })
    };

    // Decode supplied mk1 cards.
    let mk_cards: Vec<(usize, mk_codec::KeyCard)> = if is_multisig {
        // In the order given: a set id comes from the card's content and says
        // nothing of its slot.
        let groups = mk1_card_groups(supplied_mk1);
        let mut out: Vec<(usize, mk_codec::KeyCard)> = Vec::new();
        // Map each decoded card to its cosigner index via md1.tlv.pubkeys
        // when in wallet-policy mode, else positional.
        let pubkeys = desc.tlv.pubkeys.as_ref();
        let mut assigned = vec![false; n];
        for (gi, g) in groups.iter().enumerate() {
            let card = match crate::repair::decode_mk1(g) {
                Ok(c) => c,
                Err(_) => continue,
            };
            let want = crate::synthesize::xpub_to_65(&card.xpub);
            let mut placed_idx: Option<usize> = None;
            if let Some(pubs) = pubkeys {
                if let Some((slot, _)) = pubs.iter().find(|(slot, b)| {
                    b.key == want && (*slot as usize) < n && !assigned[*slot as usize]
                }) {
                    placed_idx = Some(*slot as usize);
                }
            }
            if placed_idx.is_none() && gi < n && !assigned[gi] {
                placed_idx = Some(gi);
            }
            if let Some(idx) = placed_idx {
                assigned[idx] = true;
                out.push((idx, card));
            }
        }
        out
    } else {
        match crate::repair::decode_mk1(&mk1_strs_to_str_refs(supplied_mk1)) {
            Ok(card) => vec![(0, card)],
            Err(_) => Vec::new(),
        }
    };

    for (i, card) in &mk_cards {
        let md_path = match md_path_for(*i) {
            Some(p) => p,
            None => continue,
        };

        // Check 1 (overlap-prefix, v0.37.10): compare the decoded mk1 origin_path
        // against md1's origin on min(len). One is a prefix of the other by
        // construction (3→4 truncate: mk1 ⊆ md1; 4→3 extend: md1 ⊆ mk1; 4→4: equal),
        // so a depth difference is the legitimate truncation/extension/under-
        // annotation shape — NOT flagged. Only a genuine disagreement on the shared
        // prefix is an inconsistency. This subsumes the old depth + terminal-child
        // checks (the mk1 path's length is xpub.depth and its terminal is
        // xpub.child_number, by the mk-codec 0.4.0 encode guard).
        let d = card.xpub.depth as usize;
        let mk_comps: Vec<bitcoin::bip32::ChildNumber> =
            card.origin_path.into_iter().copied().collect();
        // zip stops at the shorter (= the overlap = min(len)); compare each shared
        // component. enumerate gives the 0-based index for the warning message.
        for (k, (mk_c, md_c)) in mk_comps.iter().zip(md_path.components.iter()).enumerate() {
            let (mi, mh) = match *mk_c {
                bitcoin::bip32::ChildNumber::Normal { index } => (index, false),
                bitcoin::bip32::ChildNumber::Hardened { index } => (index, true),
            };
            if mi != md_c.value || mh != md_c.hardened {
                writeln!(
                    stderr,
                    "warning: cosigner[{}] mk1 origin-path component #{} ({}{}) does not match md1 ({}{}); cards are internally inconsistent",
                    i,
                    k + 1,
                    mi,
                    if mh { "'" } else { "" },
                    md_c.value,
                    if md_c.hardened { "'" } else { "" },
                )
                .ok();
                break; // one warning per cosigner
            }
        }

        // Check 2: parent_fingerprint structural sanity, keyed off the xpub's OWN
        // depth d (NOT md_depth). Depth >= 2 is verified by
        // emit_full_path_parent_fingerprint_check (needs ms1 to derive the parent).
        let pfp = card.xpub.parent_fingerprint.to_bytes();
        if d == 0 {
            // Master xpub MUST have all-zero parent_fingerprint per BIP-32.
            if pfp != [0u8; 4] {
                writeln!(
                    stderr,
                    "warning: cosigner[{}] mk1 xpub parent_fingerprint ({}) is non-zero at depth 0 (expected 00000000); cards are internally inconsistent",
                    i, hex::encode(pfp)
                )
                .ok();
            }
        } else if d == 1 {
            // At depth 1, parent IS the master. Cross-check against the master
            // fingerprint claimed by md1 (TLV fingerprints) or mk1 (origin_fingerprint).
            let claimed_master_fp =
                md_fp_for(*i).or_else(|| card.origin_fingerprint.map(|f| f.to_bytes()));
            if let Some(master_fp) = claimed_master_fp {
                if pfp != master_fp {
                    writeln!(
                        stderr,
                        "warning: cosigner[{}] mk1 xpub parent_fingerprint ({}) does not match claimed master fingerprint ({}) at depth 1; cards are internally inconsistent",
                        i,
                        hex::encode(pfp),
                        hex::encode(master_fp),
                    )
                    .ok();
                }
            }
        }
        // Deeper paths (depth >= 2) skip here; emit_full_path_parent_fingerprint_check
        // derives the parent from the seed (ms1) when available.
    }
}

/// Warns of a key whose parent fingerprint the md1 and its key card state
/// differently, in every mode. `00000000` states none. The keys are the same,
/// so the exit code is not changed.
fn warn_of_two_parents(
    supplied: &SuppliedCards,
    typed_to_wire: Option<&[usize]>,
    stderr: &mut dyn std::io::Write,
) {
    let md1: Vec<&str> = supplied.md1.iter().map(|s| s.as_str()).collect();
    let Ok(desc) = crate::cmd::restore::reassemble_any_form(&md1) else {
        return;
    };
    for group in mk1_card_groups(supplied.mk1) {
        let Ok(card) = crate::repair::decode_mk1(&group) else {
            continue;
        };
        let key = crate::synthesize::xpub_to_65(&card.xpub);
        let of_card = card.xpub.parent_fingerprint.to_bytes();
        for (wire, k) in desc.tlv.pubkeys.iter().flatten() {
            let wire = usize::from(*wire);
            let of_md1 = k.parent_fingerprint;
            if k.key != key || of_card == of_md1 || of_card == [0; 4] || of_md1 == [0; 4] {
                continue;
            }
            // The number that the holder typed, as in the rows.
            let typed = typed_to_wire
                .and_then(|m| m.iter().position(|w| *w == wire))
                .unwrap_or(wire);
            writeln!(
                stderr,
                "warning: cosigner[{typed}] mk1 xpub parent_fingerprint ({}) does not match the md1's ({}); the keys and the addresses are the same, but only one of the two xpub texts is the signer's own: compare them with the signer",
                hex::encode(of_card),
                hex::encode(of_md1),
            )
            .ok();
        }
    }
}

/// Single-sig mk1 decode helper for `emit_watch_only_xpub_path_cross_check`.
/// Pulled into a free function to dodge a borrow-checker issue caused by
/// constructing the `Vec<&str>` inline at the match arm.
fn mk1_strs_to_str_refs(v: &[String]) -> Vec<&str> {
    v.iter().map(|s| s.as_str()).collect()
}

// ============================================================================
// v0.25.0 §2.D Tranche #1 — ms1-driven parent_fingerprint check at depth ≥ 2.
// ============================================================================

/// Defense-in-depth check that extends v0.24.0's `emit_watch_only_xpub_path_cross_check`
/// at depth ≥ 2, where the parent xpub cannot be recovered from the supplied
/// mk1 alone (BIP-32 child→parent derivation is one-way). For each cosigner
/// with `path.len() >= 2`:
///
/// * **Full-path mode (ms1 supplied + non-empty):** decode ms1 → BIP-39
///   mnemonic in the bundle's language → master seed (passphrase-aware) →
///   master xpriv at the bundle's network → derive parent xpriv at the
///   `path[..N-1]` prefix → compute the parent xpub's fingerprint → compare
///   against the claimed `mk1.xpub.parent_fingerprint`. Emit a stderr WARNING
///   on mismatch.
/// * **Watch-only mode (ms1 absent / empty for this cosigner):** emit a
///   stderr NOTICE marking the parent_fingerprint as unverified-by-design
///   (cryptographic ceiling per BIP-32 child→parent one-wayness; no seed →
///   no derivation possible).
///
/// Failure mode: stderr WARNING / NOTICE (not hard error). The verify-bundle
/// exit code and `result: ok / mismatch` verdict are UNCHANGED — matches the
/// permissive-input / expressive-output philosophy + the existing v0.24.0
/// cross-check pattern.
///
/// Closes FOLLOWUP `verify-bundle-xpub-parent-fingerprint-derivation` (the
/// original "derive parent from mk1" framing was structurally impossible;
/// corrected to ms1-driven derivation, with explicit wontfix partition for
/// the watch-only ceiling).
#[allow(clippy::too_many_arguments)]
fn emit_full_path_parent_fingerprint_check<E: std::io::Write>(
    supplied_ms1: &[String],
    supplied_mk1: &[String],
    supplied_md1: &[String],
    is_multisig: bool,
    passphrase: Option<&str>,
    // `Some(x)` = user explicitly supplied `--language x`; `None` = defaulted.
    language_opt: Option<CliLanguage>,
    network: CliNetwork,
    stderr: &mut E,
) {
    let language = language_opt.unwrap_or_default();
    use bitcoin::bip32::{Xpriv, Xpub};
    use bitcoin::secp256k1::Secp256k1;

    // Decode md1; bail silently on failure — regular `md1_decode` check path
    // surfaces decode errors via the VerifyCheck schema.
    let md1_strs: Vec<&str> = supplied_md1.iter().map(|s| s.as_str()).collect();
    let desc = match crate::cmd::restore::reassemble_any_form(&md1_strs) {
        Ok(d) => d,
        Err(_) => return,
    };

    // Map of cosigner index → md1's OriginPath. Mirrors the lookup pattern in
    // `emit_watch_only_xpub_path_cross_check`.
    let n = desc.n as usize;
    let md_path_for = |idx: usize| -> Option<md_codec::origin_path::OriginPath> {
        if let Some(overrides) = &desc.tlv.origin_path_overrides {
            if let Some((_, op)) = overrides.iter().find(|(i, _)| *i as usize == idx) {
                return Some(op.clone());
            }
        }
        match &desc.path_decl.paths {
            md_codec::origin_path::PathDeclPaths::Shared(op) => Some(op.clone()),
            md_codec::origin_path::PathDeclPaths::Divergent(v) => v.get(idx).cloned(),
        }
    };

    // Decode supplied mk1 cards, as `emit_watch_only_xpub_path_cross_check` does.
    let mk_cards: Vec<(usize, mk_codec::KeyCard)> = if is_multisig {
        // In the order given: a set id comes from the card's content and says
        // nothing of its slot.
        let groups = mk1_card_groups(supplied_mk1);
        let mut out: Vec<(usize, mk_codec::KeyCard)> = Vec::new();
        let pubkeys = desc.tlv.pubkeys.as_ref();
        let mut assigned = vec![false; n];
        for (gi, g) in groups.iter().enumerate() {
            let card = match crate::repair::decode_mk1(g) {
                Ok(c) => c,
                Err(_) => continue,
            };
            let want = crate::synthesize::xpub_to_65(&card.xpub);
            let mut placed_idx: Option<usize> = None;
            if let Some(pubs) = pubkeys {
                if let Some((slot, _)) = pubs.iter().find(|(slot, b)| {
                    b.key == want && (*slot as usize) < n && !assigned[*slot as usize]
                }) {
                    placed_idx = Some(*slot as usize);
                }
            }
            if placed_idx.is_none() && gi < n && !assigned[gi] {
                placed_idx = Some(gi);
            }
            if let Some(idx) = placed_idx {
                assigned[idx] = true;
                out.push((idx, card));
            }
        }
        out
    } else {
        match crate::repair::decode_mk1(&mk1_strs_to_str_refs(supplied_mk1)) {
            Ok(card) => vec![(0, card)],
            Err(_) => Vec::new(),
        }
    };

    let secp = Secp256k1::new();

    for (i, card) in &mk_cards {
        let md_path = match md_path_for(*i) {
            Some(p) => p,
            None => continue,
        };
        // Keyed off the xpub's OWN depth d (v0.37.10): the mk1 card's parent is at
        // depth d-1, not md_depth-1 (md1 may be deeper/shallower than the xpub).
        let d = card.xpub.depth as usize;
        if d < 2 {
            // Depth 0/1 handled by `emit_watch_only_xpub_path_cross_check`'s Check 2.
            continue;
        }

        let ms1_str = supplied_ms1.get(*i).map(|s| s.as_str()).unwrap_or("");

        if ms1_str.is_empty() {
            // Watch-only at depth ≥ 2: emit expressive notice (cryptographic
            // ceiling per BIP-32 child→parent one-wayness).
            writeln!(
                stderr,
                "notice: cosigner[{}] mk1 parent_fingerprint at depth {} unverified (requires ms1 to derive parent xpub)",
                i,
                d
            )
            .ok();
            continue;
        }

        // Full-path: ms1 supplied — derive parent xpub from seed.
        // ms mnem Phase 3 (R2-I7): widen match to bind BOTH Entr and Mnem payloads;
        // a mnem cosigner card previously silently `continue`d, skipping the cross-check.
        let mut decoded = ms_codec::decode(ms1_str);
        let mut words: &[&str] = &[];
        let (entropy, card_lang) = match &mut decoded {
            Ok((_tag, ms_codec::Payload::Entr(bytes))) => {
                // Such a card does not say its word list.
                words = &["--language"];
                (bytes, language.into())
            }
            Ok((
                _tag,
                ms_codec::Payload::Mnem {
                    language: wire_lang,
                    entropy,
                },
            )) => {
                // Per-card wire language wins over run-level --language.
                let lang = match crate::language::wire_code_to_bip39(*wire_lang) {
                    Ok(l) => l,
                    Err(_) => continue, // invalid wire code — skip silently
                };
                // Wire-wins note: emit if --language was explicit AND differs.
                if let Some(cli_lang) = language_opt {
                    let cli_bip39: bip39::Language = cli_lang.into();
                    if cli_bip39 != lang {
                        let wire_name = ms_codec::consts::MNEM_LANGUAGE_NAMES
                            .get(*wire_lang as usize)
                            .copied()
                            .unwrap_or("unknown");
                        let _ = writeln!(
                            stderr,
                            "note: cosigner[{i}] ms1 carries wordlist language {wire_name}; \
                             ignoring --language {}",
                            cli_lang.human_name()
                        );
                    }
                }
                (entropy, lang)
            }
            // ms1 didn't decode — the regular ms1_decode check surfaces errors
            // via VerifyCheck; skip silently here so we don't double-report.
            Err(_) => continue,
            // Forward-compat: unknown future payload kinds — skip silently.
            Ok(_) => continue,
        };
        let entropy = zeroize::Zeroizing::new(std::mem::take(entropy));

        // entropy → mnemonic → seed → master xpriv. Mirrors descriptor-mode
        // verify path at `derive_slot::derive_bip32_from_entropy`.
        let mnemonic = match bip39::Mnemonic::from_entropy_in(card_lang, &entropy) {
            Ok(m) => m,
            Err(_) => continue,
        };
        let seed = crate::derive_slot::derive_master_seed(&mnemonic, passphrase.unwrap_or(""));
        let master = match Xpriv::new_master(network.network_kind(), &seed[..]) {
            Ok(m) => m,
            Err(_) => continue,
        };

        // Convert md1 OriginPath → bitcoin DerivationPath, then truncate to the
        // xpub's PARENT level (full[..d-1]), not md_depth-1: the mk1 card's xpub is
        // at depth d, so its parent is at depth d-1. d == full.len()+1 (the 4→3 leaf
        // one below md1's origin) is valid — full[..d-1] = all of full = the parent.
        let full_path = match crate::cmd::bundle::origin_to_derivation_path(&md_path) {
            Ok(p) => p,
            Err(_) => continue,
        };
        let full_components: Vec<bitcoin::bip32::ChildNumber> =
            full_path.into_iter().copied().collect();
        if d - 1 > full_components.len() {
            // The xpub claims a node ≥2 levels below md1's origin; can't form the
            // parent prefix. (Check 1's overlap-prefix already covers consistency.)
            continue;
        }
        let parent_components: Vec<bitcoin::bip32::ChildNumber> = full_components[..d - 1].to_vec();
        let parent_path = bitcoin::bip32::DerivationPath::from(parent_components);

        let parent_xpriv = match master.derive_priv(&secp, &parent_path) {
            Ok(p) => p,
            Err(_) => continue,
        };
        let parent_xpub = Xpub::from_priv(&secp, &parent_xpriv);
        let derived_fp = parent_xpub.fingerprint().to_bytes();
        let claimed_fp = card.xpub.parent_fingerprint.to_bytes();

        // 00000000 is "not stated" (`synthesize::same_parent`).
        if claimed_fp != [0u8; 4] && derived_fp != claimed_fp {
            writeln!(
                stderr,
                "warning: cosigner[{}] mk1 xpub parent_fingerprint ({}) does not match derived parent fingerprint ({}) from ms1 at depth {}; {}. {} {}",
                i,
                hex::encode(claimed_fp),
                hex::encode(derived_fp),
                d,
                cause::either(
                    Passphrase::of(passphrase.unwrap_or_default()),
                    words,
                    cause::CARD
                ),
                cause::KEEP,
                cause::TELL
            )
            .ok();
        }
    }
}

/// `md1_origin_match` — does the card declare the ORIGIN the expectation does?
///
/// WHY THIS ROW EXISTS. `md1_xpub_match` compares pubkeys, tree and use-site
/// path. It does NOT compare the key ORIGIN, and nothing else did either, so
/// `bundle --descriptor` could drop every `--slot @N.path=` and this command
/// still reported `result: ok`. Measured before the emit fix: a card declaring
/// an empty origin verified clean against slots that declared
/// `m/48'/0'/0'/2'` and `m/48'/0'/1'/2'`. The one field that was wrong was the
/// one field nothing compared.
///
/// THREE OUTCOMES, and the middle one is the point:
///
/// 1. origins EQUAL — pass.
/// 2. the card OMITS an origin the expectation carries — pass, with the
///    omission named. The card describes the SAME wallet: same keys, same
///    script, same addresses. It is missing metadata, not describing something
///    else, and the plate is already engraved — so failing here would cry wolf
///    on every card written before the emit fix, which the operator cannot
///    act on. Saying it plainly is the useful thing.
/// 3. the card declares a DIFFERENT non-empty origin — FAIL. That is a
///    contradiction with consequences: it points a signer at a key that is not
///    there, and no address check can see it, because addresses derive from
///    the xpubs a card CARRIES rather than the origin it DECLARES.
fn md1_origin_check(
    expected: &md_codec::Descriptor,
    actual: &md_codec::Descriptor,
    typed_to_wire: Option<&[usize]>,
) -> VerifyCheck {
    // The holder knows a key by the number of its slot, not by the md1's own.
    let typed = |wire: usize| {
        typed_to_wire
            .and_then(|m| m.iter().position(|w| *w == wire))
            .unwrap_or(wire)
    };
    let render = |d: &md_codec::Descriptor| -> Option<Vec<String>> {
        let ex = md_codec::canonicalize::expand_per_at_n(d).ok()?;
        Some(
            ex.iter()
                .map(|e| {
                    e.origin_path
                        .components
                        .iter()
                        .map(|c| format!("{}{}", c.value, if c.hardened { "'" } else { "" }))
                        .collect::<Vec<_>>()
                        .join("/")
                })
                .collect(),
        )
    };
    let (Some(exp), Some(act)) = (render(expected), render(actual)) else {
        return VerifyCheck {
            name: "md1_origin_match".into(),
            failure: FailClass::No,
            passed: true,
            detail: "skipped: origins not expandable".into(),
            decode_error: Some("skipped: origins not expandable".into()),
            ..Default::default()
        };
    };
    if exp.len() != act.len() {
        return VerifyCheck {
            name: "md1_origin_match".into(),
            failure: FailClass::No,
            passed: false,
            detail: format!(
                "expected {} origins, card declares {}",
                exp.len(),
                act.len()
            ),
            ..Default::default()
        };
    }
    let mut contradictions: Vec<(usize, String)> = Vec::new();
    let mut omissions: Vec<usize> = Vec::new();
    let numbers = |mut slots: Vec<usize>| {
        slots.sort_unstable();
        let slots: Vec<String> = slots.iter().map(|i| format!("@{i}")).collect();
        slots.join(", ")
    };
    let mut no_fingerprint: Vec<usize> = Vec::new();
    for (i, stated) in md1_fingerprint_differences(expected, actual) {
        let i = typed(i);
        match stated {
            Some((e, a)) => contradictions.push((
                i,
                format!("@{i}: expected master fingerprint {e}, card declares {a}"),
            )),
            None => no_fingerprint.push(i),
        }
    }
    for (i, (e, a)) in exp.iter().zip(act.iter()).enumerate() {
        if e == a {
            continue;
        }
        let i = typed(i);
        if a.is_empty() {
            omissions.push(i);
        } else {
            contradictions.push((i, format!("@{i}: expected {e:?}, card declares {a:?}")));
        }
    }
    contradictions.sort();
    if !contradictions.is_empty() {
        let texts: Vec<String> = contradictions.into_iter().map(|(_, t)| t).collect();
        return VerifyCheck {
            name: "md1_origin_match".into(),
            failure: FailClass::No,
            passed: false,
            detail: format!(
                "the card's key origin is not the one this run's options give ({})",
                texts.join("; ")
            ),
            ..Default::default()
        };
    }
    if !omissions.is_empty() {
        let which = numbers(omissions);
        return VerifyCheck {
            name: "md1_origin_match".into(),
            failure: FailClass::No,
            passed: true,
            detail: if actual.is_wallet_policy() {
                format!("card omits the key origin for {}. A signer cannot locate those keys from this card alone.", which)
            } else {
                format!("keyless template omits the key origin for {}. Check the key cards and derivation paths separately.", which)
            },
            ..Default::default()
        };
    }
    VerifyCheck {
        name: "md1_origin_match".into(),
        failure: FailClass::No,
        passed: true,
        detail: if no_fingerprint.is_empty() || !actual.is_wallet_policy() {
            format!("all {} key origins match expected", exp.len())
        } else {
            format!(
                "all {} derivation paths match expected. The card states no master fingerprint for {}.",
                exp.len(),
                numbers(no_fingerprint)
            )
        },
        ..Default::default()
    }
}

/// The master fingerprints that `expected` states and `actual` does not repeat:
/// the two values where the card declares another one, `None` where it states
/// none. A key is looked for by its xpub, because a sorted multisig card may
/// hold the same keys in another order.
fn md1_fingerprint_differences(
    expected: &md_codec::Descriptor,
    actual: &md_codec::Descriptor,
) -> Vec<(
    usize,
    Option<(bitcoin::bip32::Fingerprint, bitcoin::bip32::Fingerprint)>,
)> {
    let keys = |d| md_codec::canonicalize::expand_per_at_n(d).unwrap_or_default();
    let stated = |f: Option<[u8; 4]>| {
        f.map(bitcoin::bip32::Fingerprint::from)
            .filter(|f| *f != bitcoin::bip32::Fingerprint::default())
    };
    let (expected, actual) = (keys(expected), keys(actual));
    let mut out = Vec::new();
    for (i, e) in expected.iter().enumerate() {
        // One key is one key, whether a card knows its parent fingerprint or not.
        let by_xpub = |a: &&md_codec::canonicalize::ExpandedKey| {
            a.xpub.map(|k| k.key) == e.xpub.map(|k| k.key)
        };
        let same_key = |a: &&md_codec::canonicalize::ExpandedKey| {
            a.xpub.is_some() && by_xpub(a) && a.origin_path == e.origin_path
        };
        // A card without keys states its origins by slot.
        let a = actual.iter().find(same_key).or_else(|| match e.xpub {
            Some(_) if actual.iter().any(|a| a.xpub.is_some()) => actual.iter().find(by_xpub),
            _ => actual.get(i),
        });
        let (Some(want), Some(a)) = (stated(e.fingerprint), a) else {
            continue;
        };
        match stated(a.fingerprint) {
            Some(got) if got == want => {}
            got => out.push((i, got.map(|got| (want, got)))),
        }
    }
    out
}

/// `md1_origin_check` for the single-sig emitter, which holds card STRINGS
/// rather than decoded descriptors. Decoding here keeps one comparison for both
/// paths -- the row must mean the same thing in single-sig and multisig, or
/// `--json` consumers get a field whose semantics depend on the wallet shape.
fn md1_origin_check_from_strings(expected_md1: &[String], supplied_md1: &[&str]) -> VerifyCheck {
    let exp_refs: Vec<&str> = expected_md1.iter().map(String::as_str).collect();
    let skipped = |why: &str| VerifyCheck {
        name: "md1_origin_match".into(),
        failure: FailClass::No,
        passed: true,
        detail: format!("skipped: {why}"),
        decode_error: Some(format!("skipped: {why}")),
        ..Default::default()
    };
    if exp_refs.is_empty() || supplied_md1.is_empty() {
        return skipped("no md1 to compare");
    }
    let Ok(e) = md_codec::chunk::reassemble(&exp_refs) else {
        return skipped("expected origin unavailable for comparison");
    };
    let Ok(a) = crate::cmd::restore::reassemble_any_form(supplied_md1) else {
        return skipped(
            "supplied origin unavailable for comparison; see md1_decode for card status",
        );
    };
    md1_origin_check(&e, &a, None)
}

/// The exit status of a verify-bundle verdict (`SPEC_constellation_exit_codes.md`
/// §3, §7f): each failed row adds its own [`FailClass`] (review M4: set where
/// the row is made, never read from its name): a comparison that came out no
/// is 1 (NO), a supplied card that does not decode or is insufficient for the
/// check (a template-only md1) is 2 (INVALID). A `partial` result (the origin
/// is unspecified on the backup) adds 4 (UNVERIFIED). The bits sum; no failed
/// row and no partial is 0. A failed row with no class is a bug: 101.
pub(crate) fn verdict_exit_code(checks: &[VerifyCheck], partial: bool) -> u8 {
    use crate::exit_code::Bits;
    let mut bits = Bits::OK;
    for c in checks.iter().filter(|c| !c.passed) {
        bits |= match c.failure {
            FailClass::No => Bits::NO,
            FailClass::Invalid => Bits::INVALID,
            FailClass::Unclassified => {
                debug_assert!(false, "verify-bundle row {} failed with no class", c.name);
                return crate::exit_code::INTERNAL;
            }
        };
    }
    if partial {
        bits |= Bits::UNVERIFIED;
    }
    bits.to_exit_code()
}

#[cfg(test)]
mod helper_tests {
    #[test]
    fn keyless_omission_does_not_claim_address_equivalence() {
        use md_codec::origin_path::{OriginPath, PathComponent, PathDeclPaths};
        let mut d =
            crate::cmd::restore::reassemble_any_form(&["md1p3mwlsqqyqqqcqwhrtxhr06ja7k"]).unwrap();
        d.path_decl.paths = PathDeclPaths::Shared(OriginPath { components: vec![] });
        let mut e = d.clone();
        e.path_decl.paths = PathDeclPaths::Shared(OriginPath {
            components: vec![PathComponent {
                hardened: true,
                value: 84,
            }],
        });
        let check = md1_origin_check(&e, &d, None);
        assert!(
            check.passed
                && check.detail.contains("keyless")
                && !check.detail.contains("same wallet"),
            "{}",
            check.detail
        );
    }

    /// Exit-code spec §7f: a mismatch row is 1, an undecodable card row 2,
    /// a partial result 4; the bits sum.
    #[test]
    fn verdict_exit_code_classes() {
        let row = |name: &str, passed: bool| VerifyCheck {
            name: name.into(),
            passed,
            failure: if name.contains("_decode") || name == "md1_wallet_policy" {
                FailClass::Invalid
            } else {
                FailClass::No
            },
            ..VerifyCheck::default()
        };
        assert_eq!(verdict_exit_code(&[row("mk1_xpub_match", true)], false), 0);
        assert_eq!(verdict_exit_code(&[row("mk1_xpub_match", false)], false), 1);
        assert_eq!(verdict_exit_code(&[row("md1_decode", false)], false), 2);
        assert_eq!(verdict_exit_code(&[row("ms1_decode[1]", false)], false), 2);
        assert_eq!(
            verdict_exit_code(
                &[row("ms1_decode[1]", false), row("mk1_path_match[0]", false)],
                false
            ),
            3
        );
        assert_eq!(verdict_exit_code(&[row("ok", true)], true), 4);
        // Review M4: a template-only md1 is insufficient input (2), not a
        // mismatch, although its row name has no `_decode`.
        assert_eq!(
            verdict_exit_code(&[row("md1_wallet_policy", false)], false),
            2
        );
    }

    use super::*;
    use crate::format::MkField;
    use crate::network::CliNetwork;
    use crate::synthesize::synthesize_full;
    use crate::template::CliTemplate;
    use bip39::Mnemonic;
    use bitcoin::bip32::{Xpriv, Xpub};
    use bitcoin::secp256k1::Secp256k1;
    use std::str::FromStr;

    const TREZOR_24: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art";

    fn synth_full_bundle() -> Bundle {
        synth_full_bundle_for(TREZOR_24)
    }

    /// Cycle F — parameterized variant of `synth_full_bundle` for building a
    /// SECOND, DISTINCT wallet's bundle (the §5.5 wrong-bundle fixtures need
    /// two independently-derived bundles).
    fn synth_full_bundle_for(phrase: &str) -> Bundle {
        let m = Mnemonic::parse_in(bip39::Language::English, phrase).unwrap();
        let entropy = m.to_entropy();
        let seed = m.to_seed("");
        let secp = Secp256k1::new();
        let master = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &seed).unwrap();
        let fp = master.fingerprint(&secp);
        let path = CliTemplate::Bip84.derivation_path(CliNetwork::Mainnet, 0);
        let acct_xpriv = master.derive_priv(&secp, &path).unwrap();
        let xpub = Xpub::from_priv(&secp, &acct_xpriv);
        synthesize_full(
            &entropy,
            fp,
            xpub,
            CliTemplate::Bip84,
            CliNetwork::Mainnet,
            0,
        )
        .unwrap()
    }

    #[test]
    fn helper_singlesig_full_emits_11_checks_in_spec_order() {
        let expected = synth_full_bundle();
        let supplied_ms1 = expected.ms1.clone();
        let supplied_mk1 = match &expected.mk1 {
            MkField::Single(v) => v.clone(),
            MkField::Multi(_) => panic!("expected single-sig"),
        };
        let supplied_md1 = expected.md1.clone();
        let supplied = SuppliedCards {
            ms1: &supplied_ms1,
            mk1: &supplied_mk1,
            md1: &supplied_md1,
        };
        let mut _test_so: Vec<u8> = Vec::new();
        let mut _test_se: Vec<u8> = Vec::new();
        let checks = emit_verify_checks(
            &expected,
            &supplied,
            false,
            true,
            false,
            &mut _test_so,
            &mut _test_se,
        )
        .unwrap();
        assert_eq!(
            checks.len(),
            11,
            "single-sig must emit 11 checks: SPEC §5.7 and `mk1_wallet_tie`"
        );
        let names: Vec<&str> = checks.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "ms1_decode",
                "ms1_entropy_match",
                "mk1_decode",
                "mk1_xpub_match",
                "mk1_fingerprint_match",
                "mk1_path_match",
                "mk1_wallet_tie",
                "md1_decode",
                "md1_wallet_policy",
                "md1_xpub_match",
                // SPEC §5.7 grows by one: `md1_origin_match`. The row exists
                // because nothing compared the key ORIGIN, which is how
                // `bundle --descriptor` could drop every `--slot @N.path=` and
                // still be told `result: ok`. This list is the contract, and
                // it moving is the point -- a new check that no consumer can
                // see is not a check.
                "md1_origin_match",
            ],
            "checks must be in SPEC §5.7 order"
        );
        assert!(
            checks.iter().all(|c| c.passed),
            "happy-path bundle must produce all-passed checks"
        );
    }

    #[test]
    fn helper_singlesig_tampered_mk1_populates_forensics() {
        let expected = synth_full_bundle();
        let supplied_ms1 = expected.ms1.clone();
        // Tamper: replace the last char with '0'.
        let supplied_mk1: Vec<String> = match &expected.mk1 {
            MkField::Single(v) => v
                .iter()
                .map(|s| {
                    let mut s = s.clone();
                    s.pop();
                    s.push('0');
                    s
                })
                .collect(),
            MkField::Multi(_) => panic!("expected single-sig"),
        };
        let supplied_md1 = expected.md1.clone();
        let supplied = SuppliedCards {
            ms1: &supplied_ms1,
            mk1: &supplied_mk1,
            md1: &supplied_md1,
        };
        let mut _test_so: Vec<u8> = Vec::new();
        let mut _test_se: Vec<u8> = Vec::new();
        let checks = emit_verify_checks(
            &expected,
            &supplied,
            false,
            true,
            false,
            &mut _test_so,
            &mut _test_se,
        )
        .unwrap();
        // Either mk1_decode fails (BCH checksum mismatch) OR mk1_xpub_match fails.
        let mk1_decode = checks
            .iter()
            .find(|c| c.name == "mk1_decode")
            .expect("mk1_decode present");
        if !mk1_decode.passed {
            assert!(
                mk1_decode.decode_error.is_some(),
                "decode-failure must populate decode_error"
            );
        }
    }

    #[test]
    fn helper_singlesig_watch_only_short_circuits_ms1() {
        let mut expected = synth_full_bundle();
        // Convert to watch-only by emptying ms1[0].
        expected.ms1[0].clear();
        let supplied_ms1: Vec<String> = vec!["".into()];
        let supplied_mk1 = match &expected.mk1 {
            MkField::Single(v) => v.clone(),
            MkField::Multi(_) => panic!("expected single-sig"),
        };
        let supplied_md1 = expected.md1.clone();
        let supplied = SuppliedCards {
            ms1: &supplied_ms1,
            mk1: &supplied_mk1,
            md1: &supplied_md1,
        };
        let mut _test_so: Vec<u8> = Vec::new();
        let mut _test_se: Vec<u8> = Vec::new();
        let checks = emit_verify_checks(
            &expected,
            &supplied,
            false,
            true,
            false,
            &mut _test_so,
            &mut _test_se,
        )
        .unwrap();
        assert_eq!(checks.len(), 11);
        // ms1_decode and ms1_entropy_match are skipped per SPEC §5.7.
        let ms1_decode = &checks[0];
        let ms1_match = &checks[1];
        assert!(ms1_decode.passed);
        assert!(ms1_match.passed);
        assert_eq!(
            ms1_decode.decode_error.as_deref(),
            Some("skipped: watch-only slot")
        );
        assert_eq!(
            ms1_match.decode_error.as_deref(),
            Some("skipped: watch-only slot")
        );
        // mk1 + md1 substantive checks all pass.
        for c in &checks[2..] {
            assert!(c.passed, "{} should pass on watch-only happy path", c.name);
        }
    }

    #[test]
    fn helper_multisig_watch_only_emits_4plus7n_checks_in_spec_order() {
        use crate::parse::{CosignerSpec, MultisigPathFamily};
        use crate::synthesize::synthesize_multisig_watch_only;
        use bitcoin::bip32::DerivationPath;
        // Derive 2 distinct cosigner xpubs at the canonical BIP-48 depth-4 path
        // from 2 distinct mnemonic seeds. Distinct xpubs → distinct chunk_set_ids
        // (avoids the legacy self-multisig csi-collision case which is out of
        // scope for SPEC §5.7).
        let secp = Secp256k1::new();
        let path = DerivationPath::from_str("m/48'/0'/0'/2'").unwrap();
        let m_a = Mnemonic::parse_in(bip39::Language::English, TREZOR_24).unwrap();
        let seed_a = m_a.to_seed("");
        let master_a = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &seed_a).unwrap();
        let xpriv_a = master_a.derive_priv(&secp, &path).unwrap();
        let xpub_a = Xpub::from_priv(&secp, &xpriv_a);
        let fp_a = master_a.fingerprint(&secp);
        let m_b = Mnemonic::parse_in(
            bip39::Language::English,
            "legal winner thank year wave sausage worth useful legal winner thank yellow",
        )
        .unwrap();
        let seed_b = m_b.to_seed("");
        let master_b = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &seed_b).unwrap();
        let xpriv_b = master_b.derive_priv(&secp, &path).unwrap();
        let xpub_b = Xpub::from_priv(&secp, &xpriv_b);
        let fp_b = master_b.fingerprint(&secp);
        let cosigners = vec![
            CosignerSpec {
                xpub: xpub_a,
                master_fingerprint: fp_a,
                path: Some(path.clone()),
            },
            CosignerSpec {
                xpub: xpub_b,
                master_fingerprint: fp_b,
                path: Some(path.clone()),
            },
        ];
        let n: usize = 2;
        let expected = synthesize_multisig_watch_only(
            &cosigners,
            CliNetwork::Mainnet,
            CliTemplate::WshSortedMulti,
            2,
            0,
            MultisigPathFamily::default(),
            false,
        )
        .unwrap();
        let supplied_ms1 = expected.ms1.clone();
        let supplied_mk1: Vec<String> = match &expected.mk1 {
            MkField::Multi(per_cos) => per_cos.iter().flat_map(|v| v.iter().cloned()).collect(),
            MkField::Single(_) => panic!("expected multisig"),
        };
        let supplied_md1 = expected.md1.clone();
        let supplied = SuppliedCards {
            ms1: &supplied_ms1,
            mk1: &supplied_mk1,
            md1: &supplied_md1,
        };
        let mut _test_so: Vec<u8> = Vec::new();
        let mut _test_se: Vec<u8> = Vec::new();
        let checks = emit_verify_checks(
            &expected,
            &supplied,
            true,
            true,
            false,
            &mut _test_so,
            &mut _test_se,
        )
        .unwrap();
        assert_eq!(
            checks.len(),
            7 * n + 4,
            "multisig must emit 4+7N checks (N={n}): SPEC §5.7 and `mk1_wallet_tie`"
        );
        let names: Vec<&str> = checks.iter().map(|c| c.name.as_str()).collect();
        // First 7N: per-cosigner [i]-indexed.
        let mut expected_names: Vec<String> = Vec::new();
        for i in 0..n {
            expected_names.push(format!("ms1_decode[{i}]"));
            expected_names.push(format!("ms1_entropy_match[{i}]"));
            expected_names.push(format!("mk1_decode[{i}]"));
            expected_names.push(format!("mk1_xpub_match[{i}]"));
            expected_names.push(format!("mk1_fingerprint_match[{i}]"));
            expected_names.push(format!("mk1_path_match[{i}]"));
            expected_names.push(format!("mk1_wallet_tie[{i}]"));
        }
        // Last 4: shared md1. (Was 3; `md1_origin_match` joined them -- see the
        // sibling test above for why.)
        expected_names.push("md1_decode".into());
        expected_names.push("md1_wallet_policy".into());
        expected_names.push("md1_xpub_match".into());
        expected_names.push("md1_origin_match".into());
        let expected_names_ref: Vec<&str> = expected_names.iter().map(String::as_str).collect();
        assert_eq!(names, expected_names_ref, "SPEC §5.7 ordering");
        // The fixture uses two distinct mnemonic seeds → two distinct cosigner
        // xpubs → two distinct chunk_set_ids; mk_codec grouping works correctly.
        // Per-cell forensic content on the chunked multi-card path is fully
        // exercised by cli_bundle_multisig.rs / cli_verify_bundle_*.rs end-to-end.
        // This unit test asserts the helper's structural contract (4+7N name
        // vec + ms1_decode happy-path) only.
        let ms1_decode_passed = checks
            .iter()
            .filter(|c| c.name.starts_with("ms1_decode"))
            .all(|c| c.passed);
        assert!(
            ms1_decode_passed,
            "ms1_decode[i] must pass on byte-identical happy path"
        );
    }

    #[test]
    fn helper_multisig_full_emits_4plus7n_checks_in_spec_order() {
        // B.1: full-mode multisig fixture. Reuses watch-only synthesis for the
        // mk1+md1 (distinct cosigners → distinct chunk_set_ids → grouping works)
        // then manually populates expected.ms1 with two distinct non-empty ms1
        // strings derived from synthesize_full(seed_a/seed_b). The unit-test
        // scope is emit_multisig_checks behavior in isolation, not synthesis.
        use crate::parse::{CosignerSpec, MultisigPathFamily};
        use crate::synthesize::{synthesize_full, synthesize_multisig_watch_only};
        use bitcoin::bip32::DerivationPath;
        let secp = Secp256k1::new();
        let path = DerivationPath::from_str("m/48'/0'/0'/2'").unwrap();
        let m_a = Mnemonic::parse_in(bip39::Language::English, TREZOR_24).unwrap();
        let entropy_a = m_a.to_entropy();
        let seed_a = m_a.to_seed("");
        let master_a = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &seed_a).unwrap();
        let xpriv_a = master_a.derive_priv(&secp, &path).unwrap();
        let xpub_a = Xpub::from_priv(&secp, &xpriv_a);
        let fp_a = master_a.fingerprint(&secp);
        let m_b = Mnemonic::parse_in(
            bip39::Language::English,
            "legal winner thank year wave sausage worth useful legal winner thank yellow",
        )
        .unwrap();
        let entropy_b = m_b.to_entropy();
        let seed_b = m_b.to_seed("");
        let master_b = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &seed_b).unwrap();
        let xpriv_b = master_b.derive_priv(&secp, &path).unwrap();
        let xpub_b = Xpub::from_priv(&secp, &xpriv_b);
        let fp_b = master_b.fingerprint(&secp);
        let cosigners = vec![
            CosignerSpec {
                xpub: xpub_a,
                master_fingerprint: fp_a,
                path: Some(path.clone()),
            },
            CosignerSpec {
                xpub: xpub_b,
                master_fingerprint: fp_b,
                path: Some(path.clone()),
            },
        ];
        let n: usize = 2;
        let mut expected = synthesize_multisig_watch_only(
            &cosigners,
            CliNetwork::Mainnet,
            CliTemplate::WshSortedMulti,
            2,
            0,
            MultisigPathFamily::default(),
            false,
        )
        .unwrap();
        // Manually populate per-cosigner ms1 with non-empty strings (full-mode shape).
        let bundle_a = synthesize_full(
            &entropy_a,
            fp_a,
            xpub_a,
            CliTemplate::Bip84,
            CliNetwork::Mainnet,
            0,
        )
        .unwrap();
        let bundle_b = synthesize_full(
            &entropy_b,
            fp_b,
            xpub_b,
            CliTemplate::Bip84,
            CliNetwork::Mainnet,
            0,
        )
        .unwrap();
        expected.ms1 = vec![bundle_a.ms1[0].clone(), bundle_b.ms1[0].clone()];
        let supplied_ms1 = expected.ms1.clone();
        let supplied_mk1: Vec<String> = match &expected.mk1 {
            MkField::Multi(per_cos) => per_cos.iter().flat_map(|v| v.iter().cloned()).collect(),
            MkField::Single(_) => panic!("expected multisig"),
        };
        let supplied_md1 = expected.md1.clone();
        let supplied = SuppliedCards {
            ms1: &supplied_ms1,
            mk1: &supplied_mk1,
            md1: &supplied_md1,
        };
        let mut _test_so: Vec<u8> = Vec::new();
        let mut _test_se: Vec<u8> = Vec::new();
        let checks = emit_verify_checks(
            &expected,
            &supplied,
            true,
            true,
            false,
            &mut _test_so,
            &mut _test_se,
        )
        .unwrap();
        assert_eq!(
            checks.len(),
            7 * n + 4,
            "multisig must emit 4+7N checks (N={n}): SPEC §5.7 and `mk1_wallet_tie`"
        );
        // Substantive ms1 happy-path: case 2 (decodes Ok + byte-equal) for both slots.
        for i in 0..n {
            let dec = checks
                .iter()
                .find(|c| c.name == format!("ms1_decode[{i}]"))
                .unwrap();
            assert!(dec.passed, "case 2 ms1_decode[{i}] must pass");
            let mat = checks
                .iter()
                .find(|c| c.name == format!("ms1_entropy_match[{i}]"))
                .unwrap();
            assert!(
                mat.passed,
                "case 2 ms1_entropy_match[{i}] must pass on byte-identical"
            );
        }
    }

    #[test]
    fn helper_multisig_missing_ms1_emits_passed_false_per_spec_5_7_case_4() {
        // B.5: SPEC §5.7 case 4 — full-mode bundle with no supplied ms1 → passed=false.
        use crate::parse::{CosignerSpec, MultisigPathFamily};
        use crate::synthesize::{synthesize_full, synthesize_multisig_watch_only};
        use bitcoin::bip32::DerivationPath;
        let secp = Secp256k1::new();
        let path = DerivationPath::from_str("m/48'/0'/0'/2'").unwrap();
        let m_a = Mnemonic::parse_in(bip39::Language::English, TREZOR_24).unwrap();
        let entropy_a = m_a.to_entropy();
        let seed_a = m_a.to_seed("");
        let master_a = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &seed_a).unwrap();
        let xpriv_a = master_a.derive_priv(&secp, &path).unwrap();
        let xpub_a = Xpub::from_priv(&secp, &xpriv_a);
        let fp_a = master_a.fingerprint(&secp);
        let m_b = Mnemonic::parse_in(
            bip39::Language::English,
            "legal winner thank year wave sausage worth useful legal winner thank yellow",
        )
        .unwrap();
        let entropy_b = m_b.to_entropy();
        let seed_b = m_b.to_seed("");
        let master_b = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &seed_b).unwrap();
        let xpriv_b = master_b.derive_priv(&secp, &path).unwrap();
        let xpub_b = Xpub::from_priv(&secp, &xpriv_b);
        let fp_b = master_b.fingerprint(&secp);
        let cosigners = vec![
            CosignerSpec {
                xpub: xpub_a,
                master_fingerprint: fp_a,
                path: Some(path.clone()),
            },
            CosignerSpec {
                xpub: xpub_b,
                master_fingerprint: fp_b,
                path: Some(path.clone()),
            },
        ];
        let mut expected = synthesize_multisig_watch_only(
            &cosigners,
            CliNetwork::Mainnet,
            CliTemplate::WshSortedMulti,
            2,
            0,
            MultisigPathFamily::default(),
            false,
        )
        .unwrap();
        let bundle_a = synthesize_full(
            &entropy_a,
            fp_a,
            xpub_a,
            CliTemplate::Bip84,
            CliNetwork::Mainnet,
            0,
        )
        .unwrap();
        let bundle_b = synthesize_full(
            &entropy_b,
            fp_b,
            xpub_b,
            CliTemplate::Bip84,
            CliNetwork::Mainnet,
            0,
        )
        .unwrap();
        expected.ms1 = vec![bundle_a.ms1[0].clone(), bundle_b.ms1[0].clone()];
        // Supply EMPTY ms1 to trigger case 4.
        let supplied_ms1: Vec<String> = vec![];
        let supplied_mk1: Vec<String> = match &expected.mk1 {
            MkField::Multi(per_cos) => per_cos.iter().flat_map(|v| v.iter().cloned()).collect(),
            MkField::Single(_) => panic!("expected multisig"),
        };
        let supplied_md1 = expected.md1.clone();
        let supplied = SuppliedCards {
            ms1: &supplied_ms1,
            mk1: &supplied_mk1,
            md1: &supplied_md1,
        };
        let mut _test_so: Vec<u8> = Vec::new();
        let mut _test_se: Vec<u8> = Vec::new();
        let checks = emit_verify_checks(
            &expected,
            &supplied,
            true,
            true,
            false,
            &mut _test_so,
            &mut _test_se,
        )
        .unwrap();
        for i in 0..2 {
            let dec = checks
                .iter()
                .find(|c| c.name == format!("ms1_decode[{i}]"))
                .unwrap();
            assert!(
                !dec.passed,
                "case 4 ms1_decode[{i}] must fail (passed=false)"
            );
            assert_eq!(
                dec.decode_error.as_deref().unwrap(),
                &format!("error: ms1[{i}] expected (full-mode bundle) but not supplied")
            );
            let mat = checks
                .iter()
                .find(|c| c.name == format!("ms1_entropy_match[{i}]"))
                .unwrap();
            assert!(!mat.passed, "case 4 ms1_entropy_match[{i}] must fail");
        }
    }

    // ───────────────────────── H1 (cycle-1) ─────────────────────────
    //
    // H1 — `md1_xpub_match` must FAIL for a supplied md1 that reconstructs a
    // DIFFERENT wallet than the engraved bundle, even when the cosigner
    // pubkey-SET is identical (so the legacy sorted-multiset compare wrongly
    // GREEN-lit it). The widened gate ALSO requires a structural decoded-policy
    // compare (`tree == && use_site_path ==` + per-`@N`
    // `tlv.use_site_path_overrides`), keeping the subordinate pubkey-set check.
    // Origins (`path_decl` + origin/fingerprint TLV) are EXCLUDED (legitimate
    // elision/canonicalization variance — bug-hunt L14). See
    // design/IMPLEMENTATION_PLAN_cycle1_critical_fixes.md §6.3 / R0 round-2.

    use crate::parse::{CosignerSpec, MultisigPathFamily};
    use crate::synthesize::synthesize_multisig_watch_only;
    use bitcoin::bip32::DerivationPath;

    /// Build N distinct cosigner specs at the canonical BIP-48 depth-4 path
    /// from N distinct mnemonics. The 65-byte md1 pubkeys derive ONLY from the
    /// cosigner xpubs (chain_code||pubkey), so they are template-/threshold-
    /// independent — a divergent-policy bundle synthesized from the SAME
    /// cosigners carries the SAME pubkey multiset (the precise condition under
    /// which the legacy multiset-only gate false-GREENed).
    fn h1_cosigners(phrases: &[&str]) -> Vec<CosignerSpec> {
        let secp = Secp256k1::new();
        let path = DerivationPath::from_str("m/48'/0'/0'/2'").unwrap();
        phrases
            .iter()
            .map(|p| {
                let m = Mnemonic::parse_in(bip39::Language::English, *p).unwrap();
                let seed = m.to_seed("");
                let master = Xpriv::new_master(CliNetwork::Mainnet.network_kind(), &seed).unwrap();
                let xpriv = master.derive_priv(&secp, &path).unwrap();
                let xpub = Xpub::from_priv(&secp, &xpriv);
                let fp = master.fingerprint(&secp);
                CosignerSpec {
                    xpub,
                    master_fingerprint: fp,
                    path: Some(path.clone()),
                }
            })
            .collect()
    }

    const H1_P1: &str = TREZOR_24;
    const H1_P2: &str =
        "legal winner thank year wave sausage worth useful legal winner thank yellow";
    const H1_P3: &str =
        "letter advice cage absurd amount doctor acoustic avoid letter advice cage above";

    /// Synthesize a watch-only multisig bundle from the SAME 3 cosigners with a
    /// chosen `(template, threshold)`. The cosigner pubkey multiset is identical
    /// across all `(template, threshold)` choices.
    fn h1_bundle(template: CliTemplate, threshold: u8) -> Bundle {
        let cosigners = h1_cosigners(&[H1_P1, H1_P2, H1_P3]);
        synthesize_multisig_watch_only(
            &cosigners,
            CliNetwork::Mainnet,
            template,
            threshold,
            0,
            MultisigPathFamily::default(),
            false,
        )
        .unwrap()
    }

    /// Run `emit_verify_checks` with `expected`'s ms1/mk1 but a SUPPLIED md1
    /// drawn from a DIFFERENT policy (same cosigners). Returns the
    /// `md1_xpub_match` check.
    fn h1_run(expected: &Bundle, supplied_md1: &[String]) -> VerifyCheck {
        let supplied_ms1 = expected.ms1.clone();
        let supplied_mk1: Vec<String> = match &expected.mk1 {
            MkField::Multi(per_cos) => per_cos.iter().flat_map(|v| v.iter().cloned()).collect(),
            MkField::Single(_) => panic!("expected multisig"),
        };
        let supplied_md1_v = supplied_md1.to_vec();
        let supplied = SuppliedCards {
            ms1: &supplied_ms1,
            mk1: &supplied_mk1,
            md1: &supplied_md1_v,
        };
        let mut so: Vec<u8> = Vec::new();
        let mut se: Vec<u8> = Vec::new();
        let checks =
            emit_verify_checks(expected, &supplied, true, true, false, &mut so, &mut se).unwrap();
        checks
            .into_iter()
            .find(|c| c.name == "md1_xpub_match")
            .expect("md1_xpub_match present")
    }

    /// Re-encode `expected`'s md1 with a mutated `use_site_path` baseline (same
    /// `.tree`, same pubkeys) — for the C-PLAN-1 multipath-divergence case.
    fn h1_remap_use_site_path(
        md1: &[String],
        new_use_site: md_codec::use_site_path::UseSitePath,
    ) -> Vec<String> {
        let refs: Vec<&str> = md1.iter().map(|s| s.as_str()).collect();
        let mut desc = md_codec::chunk::reassemble(&refs).expect("expected md1 decodes");
        desc.use_site_path = new_use_site;
        md_codec::chunk::split(&desc).expect("re-encode mutated descriptor")
    }

    /// H1 case 1 — wrong threshold: engraved `wsh(sortedmulti(2,A,B,C))`,
    /// supplied `wsh(sortedmulti(1,A,B,C))` (1-of-3 anyone-spends). Same pubkey
    /// SET ⇒ legacy multiset gate passed; widened gate MUST fail.
    #[test]
    fn h1_wrong_threshold_fails() {
        let expected = h1_bundle(CliTemplate::WshSortedMulti, 2);
        let supplied = h1_bundle(CliTemplate::WshSortedMulti, 1);
        let c = h1_run(&expected, &supplied.md1);
        assert!(
            !c.passed,
            "wrong-threshold (1-of-3 vs 2-of-3) md1 must FAIL md1_xpub_match"
        );
    }

    /// H1 case 2 — sorted-vs-unsorted: engraved `wsh(sortedmulti(2,…))`,
    /// supplied unsorted `wsh(multi(2,…))` (different Tag → consensus-different).
    #[test]
    fn h1_sorted_vs_unsorted_fails() {
        let expected = h1_bundle(CliTemplate::WshSortedMulti, 2);
        let supplied = h1_bundle(CliTemplate::WshMulti, 2);
        let c = h1_run(&expected, &supplied.md1);
        assert!(
            !c.passed,
            "sorted-vs-unsorted (SortedMulti vs Multi) md1 must FAIL md1_xpub_match"
        );
    }

    /// H1 case 3 — script-type wrapper: engraved `wsh(sortedmulti(2,…))`,
    /// supplied `sh(wsh(sortedmulti(2,…)))` (P2SH-nested — different address
    /// type). The `sh(multi)`/`sh(wsh(multi))` trap: `tree ==` distinguishes
    /// the nested body that a root-tag-only check would miss.
    #[test]
    fn h1_script_type_wrapper_fails() {
        let expected = h1_bundle(CliTemplate::WshSortedMulti, 2);
        let supplied = h1_bundle(CliTemplate::ShWshSortedMulti, 2);
        let c = h1_run(&expected, &supplied.md1);
        assert!(
            !c.passed,
            "wsh vs sh(wsh(...)) md1 must FAIL md1_xpub_match (script-type/nesting)"
        );
    }

    /// H1 case 4 — C-PLAN-1: identical `.tree`, DIVERGENT `use_site_path`
    /// multipath (`<0;1>` vs `<2;3>` change-chains → DIFFERENT watched-address
    /// set). This is the gap a `.tree`-only gate would have GREEN-lit.
    #[test]
    fn h1_multipath_divergence_fails() {
        use md_codec::use_site_path::{Alternative, UseSitePath};
        let expected = h1_bundle(CliTemplate::WshSortedMulti, 2);
        // <2;3>/* — same .tree, same pubkeys, different change-chains.
        let divergent = UseSitePath {
            multipath: Some(vec![
                Alternative {
                    hardened: false,
                    value: 2,
                },
                Alternative {
                    hardened: false,
                    value: 3,
                },
            ]),
            wildcard_hardened: false,
        };
        let supplied_md1 = h1_remap_use_site_path(&expected.md1, divergent);
        let c = h1_run(&expected, &supplied_md1);
        assert!(
            !c.passed,
            "use_site_path-divergent (<0;1> vs <2;3>) md1 must FAIL md1_xpub_match — \
             a .tree-only gate would have false-GREENed this different-address wallet"
        );
    }

    /// H1 case 4b — C-PLAN-1 variant: multipath PRESENCE/COUNT divergence
    /// (`<0;1>/*` vs bare `/*`, no multipath). Same `.tree`, same pubkeys.
    #[test]
    fn h1_multipath_presence_divergence_fails() {
        use md_codec::use_site_path::UseSitePath;
        let expected = h1_bundle(CliTemplate::WshSortedMulti, 2);
        let bare = UseSitePath {
            multipath: None,
            wildcard_hardened: false,
        };
        let supplied_md1 = h1_remap_use_site_path(&expected.md1, bare);
        let c = h1_run(&expected, &supplied_md1);
        assert!(
            !c.passed,
            "multipath presence/count divergence (<0;1>/* vs bare /*) must FAIL md1_xpub_match"
        );
    }

    /// H1 clean-negative 1 — genuine match: byte-identical engraved md1 must
    /// still PASS (no over-rejection). Identical `.tree` AND `use_site_path`.
    #[test]
    fn h1_genuine_match_passes() {
        let expected = h1_bundle(CliTemplate::WshSortedMulti, 2);
        let supplied_md1 = expected.md1.clone();
        let c = h1_run(&expected, &supplied_md1);
        assert!(
            c.passed,
            "genuine matching md1 must PASS md1_xpub_match (no over-rejection)"
        );
    }

    /// H1 clean-negative 2 — origin-DIVERGENT-but-policy-equal: the SAME
    /// `.tree` / `use_site_path` / pubkey SET with a DIFFERENT per-cosigner
    /// origin path must still PASS. Origins are EXCLUDED from the gate (L14
    /// elision/canonicalization brittleness), so changing only the origin does
    /// NOT false-fail. (Binding origins would re-introduce the v0.5.0-era
    /// origin-elision false-FAIL the B.3 multiset change exists to avoid.)
    /// Re-encoded via decode → mutate `path_decl` origin → re-split; `.tree`,
    /// `use_site_path`, and pubkeys are UNCHANGED — only the origin differs.
    #[test]
    fn h1_origin_divergent_but_policy_equal_passes() {
        use md_codec::origin_path::{OriginPath, PathComponent, PathDeclPaths};
        let expected = h1_bundle(CliTemplate::WshSortedMulti, 2);
        let refs: Vec<&str> = expected.md1.iter().map(|s| s.as_str()).collect();
        let mut desc = md_codec::chunk::reassemble(&refs).expect("expected md1 decodes");
        // A DIFFERENT-but-valid origin: m/48'/0'/5'/2' (account index 0' → 5').
        let alt_origin = OriginPath {
            components: vec![
                PathComponent {
                    hardened: true,
                    value: 48,
                },
                PathComponent {
                    hardened: true,
                    value: 0,
                },
                PathComponent {
                    hardened: true,
                    value: 5,
                },
                PathComponent {
                    hardened: true,
                    value: 2,
                },
            ],
        };
        desc.path_decl.paths = match desc.path_decl.paths {
            PathDeclPaths::Shared(_) => PathDeclPaths::Shared(alt_origin),
            PathDeclPaths::Divergent(v) => {
                PathDeclPaths::Divergent(v.iter().map(|_| alt_origin.clone()).collect())
            }
        };
        // Also clear origin-bearing TLV columns (fingerprints/overrides) — all
        // origin-category fields the gate must IGNORE. `.tree`/`use_site_path`/
        // pubkeys remain identical to `expected`.
        desc.tlv.fingerprints = None;
        desc.tlv.origin_path_overrides = None;
        let supplied_md1 =
            md_codec::chunk::split(&desc).expect("re-encode origin-mutated descriptor");
        let c = h1_run(&expected, &supplied_md1);
        assert!(
            c.passed,
            "origin-divergent-but-policy-equal md1 must PASS md1_xpub_match (origins EXCLUDED)"
        );
    }

    // ========================================================================
    // Cycle F (`ms1-repair-demote-to-candidate`) — C1 ground-truth compare
    // (SPEC §0.4/§3/§5.4/§5.5/§8.6). Unit-level coverage of
    // `emit_verify_checks`'s ms1 decode-failure branch, complementing the
    // CLI-level cells in `tests/cli_ms1_repair_demote.rs` and the flipped
    // `tests/cli_auto_repair.rs::cell_27`/`cell_30`.
    // ========================================================================

    /// Deterministically flip the bech32 char at data-part index `pos` (mirrors
    /// the `flip_at` helper duplicated across the integration test suite).
    fn cycle_f_flip_at(chunk: &str, pos: usize) -> String {
        const ALPHABET: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
        let sep = chunk.rfind('1').unwrap();
        let (prefix, rest) = chunk.split_at(sep + 1);
        let mut chars: Vec<char> = rest.chars().collect();
        let was = chars[pos];
        let was_idx = ALPHABET.find(was).unwrap();
        chars[pos] = ALPHABET.chars().nth((was_idx + 1) % 32).unwrap();
        let mut out = String::from(prefix);
        for c in chars {
            out.push(c);
        }
        out
    }

    /// §5.4 MATCH — a decode-failing ms1 whose auto-repair correction
    /// byte-matches `expected.ms1[0]` (the SAME wallet's own card) → both
    /// `ms1_decode` and `ms1_entropy_match` PASS, noted as recovered +
    /// confirmed against the expected seed; no forensic fields populated.
    #[test]
    fn cycle_f_ms1_ground_truth_match_recovers_and_confirms() {
        let expected = synth_full_bundle();
        let clean_ms1 = expected.ms1[0].clone();
        let supplied_ms1: Vec<String> = vec![cycle_f_flip_at(&clean_ms1, 17)];
        let supplied_mk1 = match &expected.mk1 {
            MkField::Single(v) => v.clone(),
            MkField::Multi(_) => panic!("expected single-sig"),
        };
        let supplied_md1 = expected.md1.clone();
        let supplied = SuppliedCards {
            ms1: &supplied_ms1,
            mk1: &supplied_mk1,
            md1: &supplied_md1,
        };
        let mut _test_so: Vec<u8> = Vec::new();
        let mut _test_se: Vec<u8> = Vec::new();
        let checks = emit_verify_checks(
            &expected,
            &supplied,
            false,
            false,
            false,
            &mut _test_so,
            &mut _test_se,
        )
        .unwrap();
        let ms1_decode = checks.iter().find(|c| c.name == "ms1_decode").unwrap();
        let ms1_match = checks
            .iter()
            .find(|c| c.name == "ms1_entropy_match")
            .unwrap();
        assert!(ms1_decode.passed, "{ms1_decode:?}");
        assert!(ms1_match.passed, "{ms1_match:?}");
        assert!(ms1_decode
            .detail
            .contains("recovered via auto-repair, confirmed against expected seed"));
        assert!(ms1_match
            .detail
            .contains("recovered via auto-repair, confirmed against expected seed"));
        assert!(ms1_match.expected.is_none());
        assert!(ms1_match.actual.is_none());
        assert!(ms1_match.diff_byte_offset.is_none());
    }

    /// §5.5 (FUNDS ANCHOR) MISMATCH — a decode-failing ms1 whose auto-repair
    /// correction resolves to a DIFFERENT wallet's clean card (NOT
    /// `expected.ms1[0]`) → `ms1_decode` reports "recovered (unconfirmed)"
    /// but `ms1_entropy_match` FAILS with the redacted detail — never
    /// blessed merely because the candidate happens to decode.
    #[test]
    fn cycle_f_ms1_ground_truth_mismatch_fails_and_redacts() {
        let expected = synth_full_bundle(); // wallet E (TREZOR_24)
        let other = synth_full_bundle_for(
            "legal winner thank year wave sausage worth useful legal winner thank yellow",
        ); // wallet A — a DIFFERENT seed
        let other_ms1 = other.ms1[0].clone();
        let supplied_ms1: Vec<String> = vec![cycle_f_flip_at(&other_ms1, 17)];
        // mk1/md1 are irrelevant to this assertion (ms1 check is independent
        // of the mk1/md1 checks) — reuse `expected`'s own so decode succeeds
        // and doesn't distract from the ms1 assertions.
        let supplied_mk1 = match &expected.mk1 {
            MkField::Single(v) => v.clone(),
            MkField::Multi(_) => panic!("expected single-sig"),
        };
        let supplied_md1 = expected.md1.clone();
        let supplied = SuppliedCards {
            ms1: &supplied_ms1,
            mk1: &supplied_mk1,
            md1: &supplied_md1,
        };
        let mut _test_so: Vec<u8> = Vec::new();
        let mut _test_se: Vec<u8> = Vec::new();
        let checks = emit_verify_checks(
            &expected,
            &supplied,
            false,
            false,
            false,
            &mut _test_so,
            &mut _test_se,
        )
        .unwrap();
        let ms1_match = checks
            .iter()
            .find(|c| c.name == "ms1_entropy_match")
            .unwrap();
        assert!(
            !ms1_match.passed,
            "a candidate that does not match the typed seed must NOT be blessed"
        );
        assert!(ms1_match
            .detail
            .contains("this card is not a card for this seed"));
        // §8.6/G5 secret-hygiene redaction: no seed bytes, no offset.
        assert!(ms1_match.expected.is_none(), "{ms1_match:?}");
        assert!(ms1_match.actual.is_none(), "{ms1_match:?}");
        assert!(ms1_match.diff_byte_offset.is_none(), "{ms1_match:?}");
        for c in &checks {
            assert!(
                !c.detail.contains(&other_ms1),
                "leaked corrected seed: {c:?}"
            );
            assert!(
                !c.detail.contains(&expected.ms1[0]),
                "leaked expected seed: {c:?}"
            );
            if let Some(e) = &c.expected {
                assert!(!e.contains(&other_ms1) && !e.contains(&expected.ms1[0]));
            }
            if let Some(a) = &c.actual {
                assert!(!a.contains(&other_ms1) && !a.contains(&expected.ms1[0]));
            }
        }
        // Overall run-level property: a mismatch is a failed CHECK ROW, not
        // an abort — the full check array still emits (G3).
        assert_eq!(
            checks.len(),
            11,
            "mismatch must not truncate the check table"
        );
    }

    /// §5.8 — `no_auto_repair: true` suppresses the ground-truth compare
    /// entirely: a decode-failing ms1 (even one that WOULD recover to the
    /// expected seed) falls back to the legacy decode-error check rows.
    #[test]
    fn cycle_f_no_auto_repair_suppresses_ground_truth_compare() {
        let expected = synth_full_bundle();
        let clean_ms1 = expected.ms1[0].clone();
        let supplied_ms1: Vec<String> = vec![cycle_f_flip_at(&clean_ms1, 17)];
        let supplied_mk1 = match &expected.mk1 {
            MkField::Single(v) => v.clone(),
            MkField::Multi(_) => panic!("expected single-sig"),
        };
        let supplied_md1 = expected.md1.clone();
        let supplied = SuppliedCards {
            ms1: &supplied_ms1,
            mk1: &supplied_mk1,
            md1: &supplied_md1,
        };
        let mut _test_so: Vec<u8> = Vec::new();
        let mut _test_se: Vec<u8> = Vec::new();
        // no_auto_repair = true.
        let checks = emit_verify_checks(
            &expected,
            &supplied,
            false,
            true,
            false,
            &mut _test_so,
            &mut _test_se,
        )
        .unwrap();
        let ms1_decode = checks.iter().find(|c| c.name == "ms1_decode").unwrap();
        let ms1_match = checks
            .iter()
            .find(|c| c.name == "ms1_entropy_match")
            .unwrap();
        assert!(!ms1_decode.passed, "{ms1_decode:?}");
        assert!(
            ms1_decode.decode_error.is_some(),
            "legacy decode-error path must populate decode_error when auto-repair is disabled"
        );
        assert!(!ms1_decode.detail.contains("recovered"), "{ms1_decode:?}");
        assert!(ms1_match.passed, "skipped-vacuously: {ms1_match:?}");
    }

    fn check(name: &str, passed: bool) -> VerifyCheck {
        VerifyCheck {
            name: name.to_string(),
            passed,
            ..VerifyCheck::default()
        }
    }

    #[test]
    fn a_matching_policy_rules_out_a_network_rerun() {
        let mut rows = [
            check("mk1_xpub_match[0]", false),
            check("md1_xpub_match", true),
            check("md1_origin_match", true),
        ];
        assert!(!tx_v_applies(&rows));
        rows[2].decode_error = Some("skipped: no reference".into());
        assert!(tx_v_applies(&rows));
    }

    #[test]
    fn nr8a_tx_v_applies_strips_index() {
        // R2-M1: multisig rows carry `[i]`; only the four network rows count.
        assert!(tx_v_applies(&[
            check("mk1_xpub_match[0]", false),
            check("mk1_path_match[1]", false),
            check("md1_xpub_match[1]", false),
            check("ms1_decode", true),
        ]));
        assert!(!tx_v_applies(&[
            check("mk1_xpub_match[0]", false),
            check("ms1_decode[1]", false),
        ]));
        assert!(!tx_v_applies(&[check("mk1_xpub_match[0]", true)]));
        assert!(!tx_v_applies(&[]));
    }
}
