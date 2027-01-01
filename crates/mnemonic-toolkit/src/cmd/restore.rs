//! `mnemonic restore` — watch-only restore document (single-sig, or multisig via `--md1`).
//!
//! Takes secret seed material (`ms1`/`phrase`/`entropy`/`seedqr`) + an optional
//! BIP-39 passphrase and emits a watch-only "restore document" to facilitate
//! restoring a wallet on a PC: the document leads with the master fingerprint
//! (the passphrase-correctness oracle) + first receive address(es), then the
//! concrete single-sig descriptor(s) for bip44/49/84/86 (or a single
//! `--scheme`).
//!
//! Read-only public derivation: NO private keys reach stdout, NO signing
//! (`feedback_no_signing_read_only_derivation_boundary`). Derivation uses a
//! verification-only secp context and NEVER touches `account_xpriv`.
//!
//! A keyed `--md1` can be read without a seed or `--cosigner`. Template
//! completion also supports single-sig. Supply missing keys as required.

use std::io::{Read, Write};
use std::str::FromStr;

use bip39::Mnemonic;
use bitcoin::bip32::{ChainCode, ChildNumber, DerivationPath, Fingerprint, Xpub};
use bitcoin::secp256k1::{PublicKey, Secp256k1};
use clap::Args;

use serde_json::json;

use crate::address_render::render_address_from_xpub;
use crate::cause::{self, Passphrase};
use crate::cmd::convert::{parse_from_input, script_type_from_template, NodeType};
use crate::cmd::export_wallet::CliExportFormat;
use crate::derive_slot::derive_bip32_from_entropy;
use crate::error::{BitcoinErrorKind, ToolkitError};
use crate::language::CliLanguage;
use crate::network::CliNetwork;
use crate::synthesize::ResolvedSlot;
use crate::template::CliTemplate;
use crate::wallet_export::{
    self, build_descriptor_string, BsmsForm, CheckedDescriptor, EmitInputs, TaprootInternalKey,
    TimestampArg,
};
use crate::wallet_tie::{self, NamedCard};
use miniscript::{translate_hash_clone, Descriptor as MsDescriptor, DescriptorPublicKey};

/// The advice below every multisig restore that is not wholly cross-checked: a
/// changed card can state a cosigner's fingerprint beside a stranger's key.
const STATED_FINGERPRINT: &str = "The card states each fingerprint, and a fingerprint proves no \
    key: a changed card can have your cosigner's fingerprint beside a stranger's key. Before \
    importing, give each cosigner's own key card or xpub, not one copied from this card, with \
    --cosigner @N=<mk1|xpub>, and compare the rule and the first address with ones you know";

/// The four single-sig templates restore emits when no `--scheme` is given.
const ALL_SINGLE_SIG: [CliTemplate; 4] = [
    CliTemplate::Bip44,
    CliTemplate::Bip49,
    CliTemplate::Bip84,
    CliTemplate::Bip86,
];

/// SPEC §6 — the hard ceiling on `--own-account-max K` (own-account candidate
/// count). Larger → `BadInput`. A sane account-range; the subset-search space
/// grows as `C(K, own-slots)·N!`.
const OWN_ACCOUNT_MAX_CEILING: usize = 256;

/// SPEC §6 (P3 open-item) — a sane hard ceiling on the supplied cosigner-
/// candidate count `M_sup` under `--search-cosigner-subset` (opt-in over-supply).
/// The `s_opt` ceiling already catches the combinatorial blow-up, but a concrete
/// per-axis bound refuses an absurd pool early. Mirrors `OWN_ACCOUNT_MAX_CEILING`
/// — the total pool (`K_own + M_sup`) stays bounded.
const COSIGNER_SUBSET_MAX_CANDIDATES: usize = 256;

/// SPEC §6 — the hard `realized_s` ceiling: refuse (before cap calibration,
/// distinct from the time-cap) if the realized candidate count exceeds this.
/// `1e15` is ~4000 days at the #28 benchmark's ~170M cand/min — clearly refuse;
/// the operator must narrow inputs.
const REALIZED_S_MAX: u128 = 1_000_000_000_000_000;

/// `mnemonic restore` arguments.
#[derive(Args, Debug, Clone)]
pub struct RestoreArgs {
    /// Seed source: `ms1=<v>` | `phrase=<v>` | `entropy=<hex>` | `seedqr=<digits>`.
    /// Secret values support `@env:VAR` and `-` (stdin). Non-seed nodes
    /// (xpub/xprv/wif/…) are refused (restore needs a master secret).
    /// REQUIRED for single-sig restore; OPTIONAL in multisig mode (`--md1`),
    /// where it cross-checks the own cosigner position.
    #[arg(long, required_unless_present = "md1")]
    pub from: Option<String>,

    /// Multisig-cosigner restore (v0.44.0): the shared wallet-policy `md1` card
    /// chunk(s). Reconstructs the concrete watch-only multisig descriptor from
    /// the md1 ALONE; `--from`/`--cosigner` are optional cross-check inputs.
    /// wsh / sh(wsh) and taproot multisig (NUMS or a non-NUMS distinct-trunk
    /// cosigner key) plus general taproot policies, in a tap tree of any
    /// depth; the @-in-both shape (trunk key also a leaf key) and
    /// `sortedmulti_a` anywhere but as the single leaf are refused.
    /// Repeat for chunked cards, or give `-` once and the strings on stdin,
    /// one on a line.
    #[arg(long)]
    pub md1: Vec<String>,

    /// Cross-check assertion (multisig mode): `@N=<mk1-chunk|xpub>` — cosigner at
    /// position `N` is this public key. Repeat the SAME `@N=` for each chunk of a
    /// multi-chunk `mk1`. A mismatch against the md1's slot is a hard error
    /// (exit 1) unless `--allow-mismatch`. Watch-only (non-secret).
    #[arg(long)]
    pub cosigner: Vec<String>,

    /// BIP-39 mnemonic-extension passphrase. `-` reads it from stdin (same as
    /// `--passphrase-stdin`); `@env:VAR` reads it from an environment
    /// variable. Empty (default) = no passphrase.
    #[arg(long)]
    pub passphrase: Option<String>,

    /// Read the BIP-39 passphrase from stdin (conflicts with `--passphrase`).
    #[arg(long, conflicts_with = "passphrase")]
    pub passphrase_stdin: bool,

    /// Use the passphrase exactly as given, also when it begins or ends with a
    /// space. Without this flag spaces, tabs and a byte-order mark at its ends
    /// are removed, and a note says so.
    #[arg(long = "passphrase-exact")]
    pub passphrase_exact: bool,

    /// BIP-39 wordlist language for `phrase=`/`seedqr=` (default english).
    /// A `mnem` ms1 card carries its own wire language; supplying a conflicting
    /// `--language` is refused.
    #[arg(long, value_enum)]
    pub language: Option<CliLanguage>,

    /// Network (default mainnet).
    #[arg(long, value_enum)]
    pub network: Option<CliNetwork>,

    /// BIP-32 account index(es). For single-sig restore + single-sig template
    /// completion this is one account. A template that carries a path is
    /// restored at that path, and a value that names another is refused. For a MULTISIG
    /// template completion (#28 phase 2) this is the LIST of accounts the OWN
    /// seed is used at — one own key per account (e.g. `--account 0,1,2,3` for a
    /// 4-own-slot policy); the search places each own-derived key. Default `0`.
    /// Comma-separated; whitespace tolerated.
    #[arg(
        long,
        value_delimiter = ',',
        default_value = "0",
        value_parser = crate::parse::parse_account_arg
    )]
    pub account: Vec<u32>,

    /// Explicit origin derivation path (e.g. `m/84'/0'/7'`), as `m/...` or
    /// `@N=m/...`. Without `--md1`: the one path a single-sig restore derives
    /// at (its purpose 44h/49h/84h/86h names the type when `--scheme` is
    /// omitted; a typed `--account` is refused beside it). For a keyless
    /// single-sig template md1: the key's origin. For a keyless multisig
    /// template md1: your key's origin (`m/...` only; the search places your
    /// key). A template that carries paths is restored at them: a path the card
    /// does not declare is refused. A one-key wallet's key is `@0`, so `@0=m/...` is the same path;
    /// the same path given twice is one path, two different paths are refused.
    /// For a KEYED md1 whose card carries no origin for a key and no seed
    /// (`--from`) produces it: `@N=m/...` asserts that key's origin (repeat
    /// per key; a bare `m/...` for a single-key card). Restore checks it
    /// against any `--cosigner @N=` xpub's depth and child number, renders it
    /// as asserted, and exits 4 (unverified). Its coin type (0h/1h) must agree
    /// with `--network` unless `--allow-coin-type-mismatch` is given (exit 8).
    #[arg(long = "origin", action = clap::ArgAction::Append)]
    pub origin: Vec<String>,

    /// Whether `--account` was typed on the command line (the default `0`
    /// does not count); set by the CLI after parsing.
    #[arg(skip)]
    pub account_given: bool,

    /// The `--search-addr-min` / `--search-addr-max` / `--search-chain` flags
    /// typed on the command line (their defaults do not count); set by the CLI
    /// after parsing.
    #[arg(skip)]
    pub search_range_given: Vec<&'static str>,

    /// #28 phase 1 — expected `WalletPolicyId` (hex prefix) for single-sig
    /// template-completion. Restore recomputes the `WalletPolicyId` from the
    /// completed, fully-keyed, explicit-origin wallet and matches its leading
    /// bytes against this prefix; a MISMATCH refuses loudly (exit 1).
    /// Single-sig requires at least 4 bytes (8 hex characters), as printed by
    /// bundle. A shorter prefix is refused (exit 8).
    #[arg(long = "expect-wallet-id")]
    pub expect_wallet_id: Option<String>,

    /// #28 phase 2 / P2 — RANGE fallback for the OWN seed's account(s) when the
    /// exact accounts are unknown: derive the own seed at every account in
    /// `0..K` and let the multisig-template OWN-ACCOUNT SUBSET-SEARCH select the
    /// subset actually used (own-only — the `--cosigner` cards must be EXACT;
    /// over-supply cosigners with `--search-cosigner-subset`). Mutually exclusive
    /// with `--account` (clap `conflicts_with` — `--own-account-max K` ALONE
    /// passes; the `--account` default is ignored). `K ≤ 256`.
    #[arg(long = "own-account-max", conflicts_with = "account")]
    pub own_account_max: Option<u32>,

    /// P3 — OPT-IN bounded cosigner-subset search. By default (OFF) a multisig
    /// template completion requires the supplied `--cosigner` cards to be EXACT
    /// (own-only — over-supplying cosigners refuses). With this flag the operator
    /// MAY over-supply `--cosigner` cards (unsure which/how many cosigners belong);
    /// the search resolves the correct cosigner subset too. The space grows to
    /// `S_opt = Σ_j C(K_own,j)·C(M_sup,N−j)·N!`, so a LONGER `--expect-wallet-id`
    /// prefix is needed (a too-short prefix refuses; `--search-address` is the
    /// recommended mode for large opt-in pools). Bounded by the §6
    /// hard ceiling. Mutually exclusive with `--cosigner
    /// @N=` (explicit placement). Composes with `--own-account-max` / `--account`.
    #[arg(long = "search-cosigner-subset")]
    pub search_cosigner_subset: bool,

    /// #28 phase 2 — a known receive (or change) ADDRESS of the wallet; triggers
    /// ADDRESS-SEARCH for a multisig template completion. The search finds the
    /// unique key→slot assignment whose scriptPubKey at some `(chain, index)` in
    /// the range equals this address's. Recommended over `--expect-wallet-id`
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

    /// Ignore any recorded search-thread count, MEASURE this machine, and
    /// overwrite `[search]` in `~/.mnemonic/mt.conf`.
    ///
    /// The optimal thread count is a property of the machine, so it is measured
    /// once and reused. Use this after a hardware change, or when the recorded
    /// value looks wrong.
    #[arg(long = "recalibrate-threads")]
    pub recalibrate_threads: bool,

    /// #28 phase 2 — inclusive lower address index for `--search-address`
    /// (default 0).
    #[arg(long = "search-addr-min", default_value_t = 0)]
    pub search_addr_min: u32,

    /// #28 phase 2 — exclusive upper address index for `--search-address`
    /// (default 20). Deepen (`0..20`, then `20..40`, …) if the target is not
    /// found; a narrow range expresses "I know the index."
    #[arg(long = "search-addr-max", default_value_t = 20)]
    pub search_addr_max: u32,

    /// #28 phase 2 — which BIP-32 change-chain branch(es) `--search-address`
    /// scans: `receive` (0, default), `change` (1), or `both`.
    #[arg(long = "search-chain", value_enum, default_value_t = CliSearchChain::Receive)]
    pub search_chain: CliSearchChain,

    /// DEPRECATED and IGNORED since v0.99.0 — accepted where keys are searched, so
    /// that scripts do not fail, but it changes nothing; refused with a card
    /// that holds its keys, a card of one key or no card. There is no longer a
    /// search-time ceiling to acknowledge: `restore` declares its estimate up
    /// front and reports progress while it scans, and you decide whether to wait
    /// (Ctrl-C stops it). Still parses a humantime duration (e.g. `2h`, `90min`).
    #[arg(long = "allow-search-time", alias = "accept-search-time")]
    pub accept_search_time: Option<String>,

    /// Restrict to a single named wallet scheme (single-sig derivation scheme).
    /// Omit = all four (bip44/49/84/86). A multisig scheme needs `--md1`, and
    /// must be that card's type.
    // `--scheme` stays accepted as a hidden alias (renamed 2026-11-26).
    #[arg(
        id = "scheme",
        long = "scheme",
        value_name = "SCHEME",
        alias = "template",
        value_enum
    )]
    pub template: Option<CliTemplate>,

    /// Reference master fingerprint (8 lowercase hex). Mismatch → exit 1
    /// (unless `--allow-mismatch`).
    #[arg(long)]
    pub expect_fingerprint: Option<String>,

    /// Reference account xpub (requires one type from `--scheme` or `--origin`). Mismatch → exit 1
    /// (unless `--allow-mismatch`).
    #[arg(long)]
    pub expect_xpub: Option<String>,

    /// Emit descriptors even when a reference (--expect-*, or a master
    /// fingerprint a template --md1 declares) does not match (loud banner,
    /// exit 0).
    #[arg(long)]
    pub allow_mismatch: bool,

    /// Number of first-receive addresses to show per wallet type (default 1).
    #[arg(long, default_value_t = 1)]
    pub count: u32,

    /// Emit an importable wallet-software payload (an `export-wallet` emitter:
    /// `descriptor`, `bitcoin-core`, `bip388`, `coldcard`, `sparrow`, …).
    /// For a seed restore, choose one type with `--scheme` or `--origin`;
    /// `--format` without one type from `--scheme` or `--origin` (the all-4 default) → exit 64. When set,
    /// the importable PAYLOAD goes to stdout and the verification block
    /// (fingerprint / CONFIRM / descriptor / first recv) goes to stderr, so the
    /// payload pipes cleanly into wallet software. (With `--json`, the payload is
    /// embedded as the `import_payload` field instead.)
    #[arg(long, value_enum)]
    pub format: Option<CliExportFormat>,

    /// Emit a single structured JSON object on stdout instead of the text
    /// document. Seed material is NEVER echoed (redacted by construction). The
    /// `import_payload` field is present only when `--format` is also set.
    #[arg(long)]
    pub json: bool,

    /// Write the stdout content to a NEW `<FILE>` instead of standard output
    /// (`-`, the default, → stdout); an existing path is refused (exit 32). The
    /// verification block / banners / advisory still go to stderr.
    #[arg(long = "out", value_name = "FILE", default_value = "-")]
    pub output: String,

    /// Go on, with a warning, when key cards given with `--cosigner` name a
    /// wallet and none of them names the one that these keys make. For a wallet
    /// made after its key cards were cut; compare the first two addresses
    /// before you trust it.
    #[arg(long = "accept-tie-mismatch")]
    pub accept_tie_mismatch: bool,

    /// Go on when an origin path's coin type (0h or 1h) disagrees with its key or the network; the output is for the run's network, every path is kept as written, and a warning is printed each time.
    #[arg(long = "allow-coin-type-mismatch", alias = "accept-coin-type-mismatch")]
    pub accept_coin_type_mismatch: bool,
}

/// The network rule for a restore run: refuse (exit 8) or print its warnings.
fn network_check<E: Write>(
    args: &RestoreArgs,
    sources: Vec<crate::network_rule::Source>,
    seed_only: bool,
    stderr: &mut E,
) -> Result<(), ToolkitError> {
    let mut input = crate::network_rule::Input::new(
        crate::network_rule::RunNet::from_opt(args.network),
        sources,
        crate::network_rule::Thing::Card,
    );
    input.seed_only = seed_only;
    input.accept_coin_type = args.accept_coin_type_mismatch;
    crate::network_rule::enforce(&input, stderr)
}

/// The sources of restore's `--origin` and `--expect-xpub` (Spec B unit 8a,
/// R8a.6, R8a.22, R8a.23): a typed `--origin` with an N1 coin type is a coin
/// with no key (`the path <p> given with --origin`, run form); `--expect-xpub`
/// is a key. A value that does not parse is left to the verb's own checks.
fn origin_expect_sources(
    args: &RestoreArgs,
    origin: Option<&DerivationPath>,
) -> Vec<crate::network_rule::Source> {
    use crate::network_rule::{key_coin, KeySource, PathWho, Source, Who};
    let mut out = Vec::new();
    if let Some(x) = args.expect_xpub.as_deref() {
        if let Some(k) = KeySource::from_text(Who::plain("--expect-xpub"), x.trim(), vec![]) {
            out.push(Source::Key(k));
        }
    }
    if let Some(c) = origin.and_then(|p| key_coin(PathWho::Flag("--origin".into()), p)) {
        out.push(Source::Coin(c));
    }
    out
}

/// One `--cosigner @N=` value set, decoded: its 65-byte key and its source.
struct ParsedCosigner {
    key65: [u8; 65],
    source: crate::network_rule::KeySource,
    /// What the key's header says about an origin asserted for it.
    header: SuppliedHeader,
    /// The origin an mk1 card records (a non-empty path, and its fingerprint).
    mk1_origin: Option<(DerivationPath, Option<Fingerprint>)>,
    /// The key card, when the value is one.
    card: Option<NamedCard>,
}

/// Group and decode every `--cosigner @N=<mk1|xpub>` (keyed md1). Each key's
/// coins are `extra(N)` (the md1 slot's coin) followed by an mk1's own coin.
fn parse_positioned_cosigners(
    specs: &[String],
    extra: impl Fn(u8) -> Vec<crate::network_rule::KeyCoin>,
) -> Result<std::collections::BTreeMap<u8, ParsedCosigner>, ToolkitError> {
    use crate::network_rule::{mk1_key_source, KeySource, Who};
    let mut by_pos: std::collections::BTreeMap<u8, Vec<String>> = std::collections::BTreeMap::new();
    for spec in specs {
        let (lhs, rhs) = spec.split_once('=').ok_or_else(|| {
            // Withheld: the value may be a secret pasted into the
            // wrong flag (final review fable I1 of the echo fix).
            bad("--cosigner expects @N=<mk1|xpub>; the value has no `=` \
                     (input withheld)"
                .to_string())
        })?;
        let n: u8 = lhs
            .trim_start_matches('@')
            .parse()
            .map_err(|_| bad(format!("--cosigner position `{lhs}` is not `@N`")))?;
        by_pos.entry(n).or_default().push(rhs.to_string());
    }
    let mut out = std::collections::BTreeMap::new();
    for (n, values) in &by_pos {
        let n = *n;
        // mk1 (multi-chunk) vs a single raw xpub. Case-insensitive PROBE
        // (v0.53.3 audit M11); originals pass to mk-codec, the case
        // authority (it lowercase-normalizes; rejects mixed).
        let parsed = if values.iter().all(|v| v.to_lowercase().starts_with("mk1")) {
            let refs: Vec<&str> = values.iter().map(|v| v.as_str()).collect();
            let kc = crate::repair::decode_mk1(&refs).map_err(|e| {
                crate::repair::grouped_key_error(
                    &refs,
                    bad(format!(
                        "--cosigner @{n} mk1 decode: {}",
                        crate::friendly::friendly_mk_codec(&e)
                    )),
                )
            })?;
            let mut source = mk1_key_source(Who::cosigner(n as usize, "mk1 card"), &kc);
            let mut coins = extra(n);
            coins.append(&mut source.coins);
            source.coins = coins;
            let (header, mk1_origin) = if kc.origin_path.is_empty() {
                (SuppliedHeader::Mk1WithoutPath, None)
            } else {
                (
                    SuppliedHeader::Xpub {
                        depth: kc.xpub.depth,
                        child: kc.xpub.child_number,
                        parent: kc.xpub.parent_fingerprint,
                    },
                    Some((kc.origin_path.clone(), kc.origin_fingerprint)),
                )
            };
            ParsedCosigner {
                key65: crate::synthesize::xpub_to_65(&kc.xpub),
                source,
                header,
                mk1_origin,
                card: Some(NamedCard::new(&refs, &kc)),
            }
        } else if values.len() == 1 {
            let xpub = Xpub::from_str(&values[0])
                .map_err(|e| bad(format!("--cosigner @{n} xpub parse: {e}")))?;
            let source = KeySource {
                who: Who::cosigner(n as usize, "xpub"),
                pfx: values[0].chars().take(4).collect(),
                class: crate::network_rule::Class::of_kind(xpub.network),
                coins: extra(n),
            };
            ParsedCosigner {
                key65: crate::synthesize::xpub_to_65(&xpub),
                source,
                header: SuppliedHeader::Xpub {
                    depth: xpub.depth,
                    child: xpub.child_number,
                    parent: xpub.parent_fingerprint,
                },
                mk1_origin: None,
                card: None,
            }
        } else {
            return Err(bad(format!(
                "--cosigner @{n}: multiple values must all be mk1 chunks, or a single xpub"
            )));
        };
        out.insert(n, parsed);
    }
    Ok(out)
}

/// The keys of a template completion's `--cosigner` values, best effort (the
/// completion engine reports a value that does not decode): `@N=` values as
/// `--cosigner @N's mk1 card` / `xpub`, unassigned ones in the order given as
/// `--cosigner mk1 card @i` / `--cosigner xpub @i`.
fn template_cosigner_sources(specs: &[String]) -> Vec<crate::network_rule::Source> {
    use crate::network_rule::{mk1_key_source, KeySource, Source, Who};
    let xpub_source = |who: Who, text: &str| {
        Xpub::from_str(text).ok().map(|x| KeySource {
            who,
            pfx: text.chars().take(4).collect(),
            class: crate::network_rule::Class::of_kind(x.network),
            coins: vec![],
        })
    };
    let mut assigned: std::collections::BTreeMap<u8, Vec<&str>> = std::collections::BTreeMap::new();
    let mut unassigned: Vec<&str> = Vec::new();
    for spec in specs {
        if spec.starts_with('@') {
            if let Some((lhs, rhs)) = spec.split_once('=') {
                if let Ok(n) = lhs.trim_start_matches('@').parse::<u8>() {
                    assigned.entry(n).or_default().push(rhs);
                }
            }
        } else {
            unassigned.push(spec);
        }
    }
    let mut out = Vec::new();
    for (n, chunks) in &assigned {
        let n = *n as usize;
        let key = if chunks
            .first()
            .is_some_and(|c| c.to_lowercase().starts_with("mk1"))
        {
            crate::repair::decode_mk1(chunks)
                .ok()
                .map(|kc| mk1_key_source(Who::cosigner(n, "mk1 card"), &kc))
        } else if chunks.len() == 1 {
            xpub_source(Who::cosigner(n, "xpub"), chunks[0])
        } else {
            None
        };
        out.extend(key.map(Source::Key));
    }
    let (mut cards, mut xpubs) = (0usize, 0usize);
    let mut buf: Vec<&str> = Vec::new();
    for chunk in unassigned {
        if !chunk.to_lowercase().starts_with("mk1") {
            out.extend(xpub_source(Who::stem("--cosigner xpub", xpubs), chunk).map(Source::Key));
            xpubs += 1;
            buf.clear();
            continue;
        }
        buf.push(chunk);
        if let Ok(kc) = crate::repair::decode_mk1(&buf) {
            out.push(Source::Key(mk1_key_source(
                Who::stem("--cosigner mk1 card", cards),
                &kc,
            )));
            cards += 1;
            buf.clear();
        }
    }
    out
}

/// Exit-code spec decision 2 (review I5): `--expect-fingerprint` and
/// `--expect-xpub` are input values. A value that is not a fingerprint (8 hex
/// digits) or an extended key is wrong input (2), refused before it is
/// compared, so a typo is never reported as a mismatch (1) nor waved through
/// by `--allow-mismatch`.
fn check_expect_references(args: &RestoreArgs) -> Result<(), ToolkitError> {
    if let Some(fp) = args.expect_fingerprint.as_deref() {
        let fp = fp.trim();
        if fp.len() != 8 || !fp.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(bad(
                "--expect-fingerprint is not a master fingerprint (8 hex digits)",
            ));
        }
    }
    if let Some(x) = args.expect_xpub.as_deref() {
        crate::slip0132::normalize_xpub_prefix(x.trim())
            .and_then(|(neutral, _)| {
                bitcoin::bip32::Xpub::from_str(&neutral)
                    .map(|_| ())
                    .map_err(|e| ToolkitError::BadInput(e.to_string()))
            })
            .map_err(|e| {
                bad(format!(
                    "--expect-xpub is not an extended public key: {}",
                    e.message()
                ))
            })?;
    }
    Ok(())
}

/// What each `--expect-*` reference was compared with. A reference is evidence for the one value
/// it names: a matching master fingerprint alone does not identify an account or a descriptor
/// (codex-tk-fingerprint-verified). Each field is `(derived, expected)`, `None` when that
/// reference was not given.
struct SeedReferenceChecks {
    fingerprint: Option<(String, String)>,
    account_xpub: Option<(String, String)>,
}

impl SeedReferenceChecks {
    fn compare(args: &RestoreArgs, fingerprint: &str, xpub: &Xpub) -> Self {
        Self {
            fingerprint: args
                .expect_fingerprint
                .as_ref()
                .map(|s| (fingerprint.to_owned(), s.trim().to_lowercase())),
            account_xpub: args.expect_xpub.as_ref().map(|s| {
                // A SLIP-0132 spelling (zpub, ...) names the same key; one that
                // does not match is shown as it was typed.
                let (derived, given) = (xpub.to_string(), s.trim());
                let same = crate::slip0132::normalize_xpub_prefix(given)
                    .is_ok_and(|(neutral, _)| neutral == derived);
                let expected = if same {
                    derived.clone()
                } else {
                    given.to_owned()
                };
                (derived, expected)
            }),
        }
    }

    /// The first reference that did not match: `(name, derived, expected)`.
    fn mismatch(&self) -> Option<(&'static str, String, String)> {
        [
            ("fingerprint", &self.fingerprint),
            ("xpub", &self.account_xpub),
        ]
        .into_iter()
        .find_map(|(name, check)| {
            let (derived, expected) = check.as_ref()?;
            (derived != expected).then(|| (name, derived.clone(), expected.clone()))
        })
    }

    /// The additive `verification.checks` object: `true` / `false` per reference given, `null`
    /// for a reference not given.
    fn json(&self) -> serde_json::Value {
        let matches = |check: &Option<(String, String)>| check.as_ref().map(|(a, b)| a == b);
        json!({"master_fingerprint": matches(&self.fingerprint), "account_xpub": matches(&self.account_xpub)})
    }
}

fn bad(s: impl Into<String>) -> ToolkitError {
    ToolkitError::BadInput(s.into())
}

/// Raw entropy is read as an English wallet's: a `--language` beside it is
/// refused, never dropped, because the wordlist decides which wallet it is.
fn refuse_entropy_language(
    node: NodeType,
    language: Option<CliLanguage>,
) -> Result<(), ToolkitError> {
    let Some(name) = language
        .filter(|_| node == NodeType::Entropy)
        .and_then(|l| clap::ValueEnum::to_possible_value(&l))
    else {
        return Ok(());
    };
    let name = name.get_name();
    Err(usage(format!(
        "--language does not apply to --from entropy=, which is read with the English wordlist. \
         If this wallet was made with the {name} wordlist, make the phrase first: \
         mnemonic convert --from entropy=- --to phrase --language {name}; then use \
         --from phrase=- --language {name}. Otherwise drop --language."
    )))
}

/// Exit-code spec decision 2: the command line alone is wrong (64).
fn usage(s: impl Into<String>) -> ToolkitError {
    ToolkitError::Usage(s.into())
}

/// Exit-code spec §3 test 5 (or 3, a network mismatch): refused (8).
fn refused(s: impl Into<String>) -> ToolkitError {
    ToolkitError::Refused(s.into())
}

/// Exit-code spec R13: a bug (101).
fn internal(s: impl Into<String>) -> ToolkitError {
    ToolkitError::Internal(s.into())
}

/// `--search-chain` value enum (#28 phase 2). Maps to the engine's
/// [`mnemonic_toolkit::permutation_search::ChainScope`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum CliSearchChain {
    /// External / receive chain only (chain 0) — the default.
    Receive,
    /// Internal / change chain only (chain 1).
    Change,
    /// Both chains (doubles the per-index search cost).
    Both,
}

impl CliSearchChain {
    fn to_scope(self) -> mnemonic_toolkit::permutation_search::ChainScope {
        match self {
            CliSearchChain::Receive => mnemonic_toolkit::permutation_search::ChainScope::Receive,
            CliSearchChain::Change => mnemonic_toolkit::permutation_search::ChainScope::Change,
            CliSearchChain::Both => mnemonic_toolkit::permutation_search::ChainScope::Both,
        }
    }
}

impl RestoreArgs {
    /// The single account index for single-sig paths (the first / only value of
    /// the `--account` list). The clap parser guarantees ≥1 element.
    fn account_primary(&self) -> u32 {
        self.account.first().copied().unwrap_or(0)
    }
}

/// One derived wallet type: its template, concrete descriptor, and first
/// receive address(es). `slot` is the watch-only `ResolvedSlot` (entropy:
/// None) retained so a `--format` emitter can rebuild `EmitInputs` for the
/// single-template case.
struct WalletRow {
    template: CliTemplate,
    account_xpub: Xpub,
    descriptor: String,
    first_recv: Vec<String>,
    slot: ResolvedSlot,
}

/// The single-sig type an `--origin` names by its purpose step (hardened
/// 44, 49, 84 or 86); `None` for any other path (step 8a-0).
fn template_of_path(p: &DerivationPath) -> Option<CliTemplate> {
    match p.into_iter().next()? {
        ChildNumber::Hardened { index: 44 } => Some(CliTemplate::Bip44),
        ChildNumber::Hardened { index: 49 } => Some(CliTemplate::Bip49),
        ChildNumber::Hardened { index: 84 } => Some(CliTemplate::Bip84),
        ChildNumber::Hardened { index: 86 } => Some(CliTemplate::Bip86),
        _ => None,
    }
}

/// Decode supplied md1 strings in either form: one string may be non-chunked (the bare
/// `md encode` form) or chunked-of-1; several strings are a chunk set. Shared by restore
/// and verify-bundle so both accept the same cards.
pub(crate) fn reassemble_any_form(refs: &[&str]) -> Result<md_codec::Descriptor, md_codec::Error> {
    reassemble_any_form_with_opts(refs, md_codec::DecodeOpts::default())
}

/// [`reassemble_any_form`], honoring `opts`.
pub(crate) fn reassemble_any_form_with_opts(
    refs: &[&str],
    opts: md_codec::DecodeOpts,
) -> Result<md_codec::Descriptor, md_codec::Error> {
    match refs {
        [single] => md_codec::decode_md1_string_with_opts(single, opts),
        _ => md_codec::chunk::reassemble_with_opts(refs, opts),
    }
}

/// `--search-address` is only checked by a keyless multisig template completion; on any
/// other route it would be accepted and ignored, so it is refused (usage, exit 64).
pub(crate) fn reject_unused_search_address(a: Option<&str>) -> Result<(), ToolkitError> {
    if a.is_some() {
        return Err(usage(
            "--search-address requires a keyless multisig template md1",
        ));
    }
    Ok(())
}

/// `--expect-wallet-id` is only checked on a keyless template md1 route; on any other route
/// the flag would be accepted and ignored, so it is refused (usage, exit 64).
pub(crate) fn reject_unused_wallet_id(id: Option<&str>) -> Result<(), ToolkitError> {
    if id.is_some() {
        return Err(usage("--expect-wallet-id requires a keyless template md1"));
    }
    Ok(())
}

/// Publish a complete restore document: to `stdout` for `-`, else to a NEW file named by
/// `--out` (codex-tk-overwrite: an existing file is never opened for writing, exit 32).
fn write_document<W: Write>(output: &str, body: &str, stdout: &mut W) -> Result<(), ToolkitError> {
    if output == "-" {
        return stdout.write_all(body.as_bytes()).map_err(ToolkitError::Io);
    }
    crate::output_file::write_new_file("--out", output, body)
}

/// `args` with the strings of `--md1 -` in its place, one from each line of stdin.
fn with_card_from_stdin<R: Read>(
    args: &RestoreArgs,
    stdin: &mut R,
) -> Result<RestoreArgs, ToolkitError> {
    if args.md1.len() > 1 {
        return Err(usage(
            "--md1 - reads the whole card from stdin; give it once, without another --md1",
        ));
    }
    let from_dash = args.from.as_deref().is_some_and(|f| f.ends_with("=-"));
    crate::passphrase_input::refuse_second_stdin(&[
        (true, "--md1 -"),
        (from_dash, "--from <node>=-"),
        (
            crate::passphrase_input::reads_stdin(args.passphrase.as_deref(), args.passphrase_stdin),
            crate::passphrase_input::stdin_spelling(args.passphrase_stdin),
        ),
    ])?;
    let text = crate::passphrase_input::read_card_lines(stdin)?;
    let lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let md1: Vec<String> = lines.map(str::to_string).collect();
    if md1.is_empty() {
        return Err(bad("--md1 -: stdin holds no md1 string"));
    }
    Ok(RestoreArgs {
        md1,
        ..args.clone()
    })
}

/// Run `mnemonic restore`.
pub fn run<R: Read, W: Write, E: Write>(
    args: &RestoreArgs,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
    _no_auto_repair: bool,
) -> Result<u8, ToolkitError> {
    crate::passphrase_input::reading_verb();
    // PLAN `PLAN_export_wallet_coldcard_edge.md` §3.1: before every route
    // into `emit_payload` (the md1 dispatch below and the single-sig path).
    if args.format == Some(CliExportFormat::ColdcardEdge) {
        return Err(ToolkitError::Usage(
            "restore does not support --format coldcard-edge (restore does not run the \
             Coldcard Edge checks); restore with --format descriptor, then pass the wallet to \
             `mnemonic export-wallet --format coldcard-edge --descriptor <descriptor>`"
                .into(),
        ));
    }
    // `--md1` present → md1-driven reconstruction. Two ingest routes:
    //
    //   (1) #28 phase 1 — a KEYLESS SINGLE-SIG TEMPLATE md1 (`--md1-form=template`
    //       output): `!is_wallet_policy() && n==1 && canonical_origin().is_some()
    //       && cli_template_from_tree().is_some()` (the 4-clause code below).
    //       The template carries the script type + use-site; the seed (`--from`,
    //       REQUIRED here) provides the key; `--account`/`--origin` the origin.
    //       Routed to the single-sig template completion below (bip44, bip49,
    //       bip84, bip86).
    //   (2) everything else (a keyed wallet-policy md1, OR a keyless MULTISIG
    //       template) → today's multisig reconstruction. run_multisig's
    //       keyless-md1 gate then correctly catches a keyless *multisig* template.
    //
    // The reassemble here mirrors run_multisig's (cheap; the cards are already in
    // memory). On a decode error we fall through to run_multisig so it owns the
    // (identical) error message.
    let passphrase = args.passphrase.is_some() || args.passphrase_stdin;
    if passphrase && args.from.is_none() {
        let flag = match args.passphrase {
            Some(_) => "--passphrase",
            None => "--passphrase-stdin",
        };
        return Err(usage(format!(
            "{flag} is used only with a seed (--from), and none was given, so it would change \
             nothing here. Add the seed with --from, or drop {flag}."
        )));
    }
    let read_card;
    let args = if args.md1.iter().any(|s| s == "-") {
        read_card = with_card_from_stdin(args, stdin)?;
        &read_card
    } else {
        args
    };
    if !args.md1.is_empty() {
        let md1_refs: Vec<&str> = args.md1.iter().map(|s| s.as_str()).collect();
        if let Ok(d) = reassemble_any_form(&md1_refs) {
            let is_singlesig_template = !d.is_wallet_policy()
                && d.n == 1
                && md_codec::canonical_origin::canonical_origin(&d.tree).is_some()
                && crate::synthesize::cli_template_from_tree(&d.tree).is_some();
            if is_singlesig_template {
                reject_unused_search_address(args.search_address.as_deref())?;
                return run_singlesig_template_completion(&d, args, stdin, stdout, stderr);
            }
            // (3) #28 phase 2 — a KEYLESS MULTISIG/GENERAL TEMPLATE md1
            //     (`--md1-form=template`, n≥2). The template carries the tree +
            //     use-site but NO keys; the operator's seed (`--from`) +
            //     externally-supplied cosigner `mk1`s complete a concrete
            //     watch-only wallet via the permutation-search engine. WITHOUT
            //     `--from` this still routes here and refuses (floor 1(i)),
            //     naming `--from`.
            //     - P3a: CANONICAL multisig (`canonical_origin().is_some()` —
            //       `wsh(multi/sortedmulti)`, `sh(wsh(...))`).
            //     - P3b: GENERAL/thresh policies (`canonical_origin().is_none()`
            //       — `wsh(or_i(...))`/timelocks/hashlocks, e.g. degrade2). The
            //       per-slot `path_decl` is built FRESH from the supplied keys'
            //       origins (NEVER the carried one — the C1 invariant), so the
            //       same tree-agnostic completion path handles both. The own
            //       origin honors the ACTUAL purpose (BIP-84 for degrade2), so a
            //       general template with cosigner mk1s never needs the canonical
            //       (BIP-48) fallback.
            //     A KEYED wallet-policy md1 has `is_wallet_policy()==true` → it
            //     falls through to `run_multisig` below (the full-policy path),
            //     which is correct.
            let is_multisig_template = !d.is_wallet_policy() && d.n >= 2;
            if is_multisig_template {
                return run_multisig_template_completion(&d, args, stdin, stdout, stderr);
            }
            // A keyless but unsupported shape is already a template. Asking
            // for another keyless md1 is misleading.
            if !d.is_wallet_policy() && args.expect_wallet_id.is_some() {
                return Err(usage(
                    "--expect-wallet-id is unsupported for this keyless template. Check the original wallet policy and key cards.",
                ));
            }
            // A keyless single-key script with no template type: name it
            // (`run_multisig` would call it a multisig).
            if !d.is_wallet_policy() && d.n == 1 {
                return Err(bad(format!(
                    "--md1 is a keyless template of {}, which restore cannot complete: it \
                     completes single-key pkh, wpkh, sh(wpkh) and tr key-path templates, and \
                     templates with two or more keys. Use the wallet's full descriptor or a \
                     --md1-form=policy card.",
                    crate::synthesize::script_text(&d)
                )));
            }
            // A keyed wallet-policy md1 never checks the id: refuse the flag
            // now that the md1 decoded. An md1 that does NOT decode falls
            // through to `run_multisig`, whose first step reports
            // `--md1 decode: <e>` (exit 2), not the wrong "requires a keyless
            // template md1" diagnosis (review tk271 s1 I-2).
            reject_unused_wallet_id(args.expect_wallet_id.as_deref())?;
            reject_unused_search_address(args.search_address.as_deref())?;
        }
        return run_multisig(args, stdin, stdout, stderr);
    }

    if !args.cosigner.is_empty() {
        return Err(usage(
            "--cosigner requires --md1: without the wallet card, restore shows the single-signature \
             wallets of the --from seed, not the wallet it shares with that key. Give the \
             wallet's md1 card with --md1, or drop --cosigner for the single-signature wallets",
        ));
    }
    reject_unused_wallet_id(args.expect_wallet_id.as_deref())?;
    reject_unused_search_address(args.search_address.as_deref())?;
    reject_search_flags(args, "a seed without the wallet's md1 card")?;
    if args.accept_tie_mismatch {
        return Err(usage(
            "--accept-tie-mismatch is used only with the wallet's cards (--md1); drop \
             --accept-tie-mismatch.",
        ));
    }
    // Single-sig mode: `--from` is mandatory here (clap `required_unless_present
    // = "md1"` + the md1-empty check above guarantee `Some`).
    let from_raw = args
        .from
        .as_deref()
        .expect("--from is required in single-sig mode (required_unless_present = md1)");
    let from = parse_from_input(from_raw).map_err(bad)?;
    let from_uses_stdin = from.value == "-";

    // Seed-bearing nodes only — restore needs a master secret to derive from.
    // Final review M3: a node of another kind is an invalid input (2), not a
    // usage error; the same at every `--from` site below.
    if !matches!(
        from.node,
        NodeType::Ms1 | NodeType::Phrase | NodeType::Entropy | NodeType::Seedqr
    ) {
        return Err(bad(format!(
            "--from {} is not a seed source for restore (use ms1/phrase/entropy/seedqr)",
            from.node.as_str()
        )));
    }
    refuse_entropy_language(from.node, args.language)?;

    // Reject a multisig --scheme (restore is single-sig this cycle).
    if let Some(t) = args.template {
        if t.is_multisig() {
            return Err(usage(
                "restore is single-sig only; --scheme ∈ {bip44,bip49,bip84,bip86}",
            ));
        }
    }

    if args.account.iter().any(|n| *n != args.account_primary()) {
        return Err(usage(
            "--account takes one account for single-sig restore. Run restore once per account.",
        ));
    }

    // Step 8a-0 (Brian's ruling 2026-11-28, "Honour --origin"): `--origin`
    // names one account of one type. Without `--scheme` the type is the
    // origin's purpose (44h/49h/84h/86h); another purpose needs `--scheme`.
    // The origin already holds the account step, so another `--account` is
    // refused beside it.
    let explicit_origin = one_key_origin(args, OneKeyOrigin::SingleSig)?;
    let template: Option<CliTemplate> = match (args.template, explicit_origin.as_ref()) {
        (Some(t), _) => Some(t),
        (None, Some(o)) => Some(template_of_path(o).ok_or(ToolkitError::ModeViolation {
            mode: "restore",
            flag: "--origin",
            message: "--origin names no single-sig type (its purpose is not 44h, 49h, 84h or 86h); add --scheme <bip44|bip49|bip84|bip86>",
        })?),
        (None, None) => None,
    };
    // An account that says the same as the origin's third step is accepted
    // (Brian's principle of 2026-11-29; the card paths do it too).
    let agrees = |origin: &DerivationPath| {
        origin.len() == 3 && account_of(origin) == Some(args.account_primary())
    };
    if args.account_given && explicit_origin.as_ref().is_some_and(|o| !agrees(o)) {
        return Err(ToolkitError::ModeViolation {
            mode: "restore",
            flag: "--account",
            message:
                "--origin gives the whole path, account included; drop --account or drop --origin.",
        });
    }

    // `--expect-xpub` compares the per-template account xpub, which is only
    // unambiguous when a single `--scheme` is selected.
    if args.expect_xpub.is_some() && template.is_none() {
        return Err(ToolkitError::ModeViolation {
            mode: "restore",
            flag: "--expect-xpub",
            message:
                "--expect-xpub requires --scheme <bip44|bip49|bip84|bip86> or --origin naming one type (the account xpub is per-type)",
        });
    }

    // `--format` drives a single `export-wallet` emitter — one descriptor in,
    // one payload out — so it cannot straddle the all-4 default. Require a single
    // `--scheme` (SPEC I-A: ModeViolation exit 2, NOT BadInput exit 1).
    if args.format.is_some() && template.is_none() {
        return Err(ToolkitError::ModeViolation {
            mode: "restore",
            flag: "--format",
            message:
                "--format requires --scheme <bip44|bip49|bip84|bip86> or --origin naming one type (an importable payload is one descriptor — pick one type)",
        });
    }

    // Single-stdin-per-invocation guard (mirror convert / addresses).
    // F-687: `--passphrase -` reads stdin exactly as `--passphrase-stdin`.
    if crate::passphrase_input::reads_stdin(args.passphrase.as_deref(), args.passphrase_stdin)
        && from_uses_stdin
    {
        return Err(usage(format!(
            "{} cannot coexist with --from <node>=- (a single stdin cannot serve both)",
            crate::passphrase_input::stdin_spelling(args.passphrase_stdin)
        )));
    }

    // argv-leak advisories for inline secret-bearing values (mirror addresses scope).
    if !from_uses_stdin && !crate::env_sentinel::is_private_ref(&from.value) {
        let node = from_raw.split('=').next().unwrap_or("");
        crate::secret_advisory::secret_in_argv_warning(
            stderr,
            &format!("--from {node}="),
            &format!("--from {node}=-"),
        );
    }
    crate::passphrase_input::emit_argv_note(
        args.passphrase.as_deref(),
        args.passphrase_stdin,
        stderr,
    );

    // Effective BIP-39 passphrase (stdin / @env: / inline).
    // cycle-14 (L22): wrap the passphrase / --from secret in Zeroizing so the
    // handler-scope local scrubs on drop (mlock-pinned below; mlock != scrub).
    // F-687: the one `--passphrase` rule (`-` = stdin, `@env:VAR` = env).
    let passphrase: zeroize::Zeroizing<String> = crate::passphrase_input::resolve_for_reading(
        args.passphrase.as_deref(),
        args.passphrase_stdin,
        args.passphrase_exact,
        stdin,
        stderr,
    )?
    .0;
    let passphrase_applied = !passphrase.is_empty();

    // Resolved `--from` value (stdin / @env: / literal).
    let from_value: zeroize::Zeroizing<String> = if from_uses_stdin {
        crate::passphrase_input::read_seed_input(stdin)?
    } else {
        zeroize::Zeroizing::new(crate::env_sentinel::resolve_env_var_sentinel(
            &from.value,
            "--from",
        )?)
    };

    let network = args.network.unwrap_or(CliNetwork::Mainnet);

    // Resolve the seed node → (entropy, derive_language). For ms1, the `mnem`
    // wire language wins (refuse-on-`--language`-conflict, exit 2).
    let (entropy, derive_language): (zeroize::Zeroizing<Vec<u8>>, bip39::Language) = match from.node
    {
        NodeType::Ms1 => {
            let res = crate::slot_ms1::resolve_ms1_slot(&from_value, args.language, 0)?;
            (res.entropy, res.derive_language)
        }
        NodeType::Phrase => {
            let language = args.language.unwrap_or_default();
            let entropy = crate::derive_slot::entropy_in_language(
                &Mnemonic::parse_in(language.into(), &*from_value).map_err(ToolkitError::Bip39)?,
                language.into(),
            );
            (entropy, language.into())
        }
        NodeType::Seedqr => {
            let language = args.language.unwrap_or_default();
            let phrase = mnemonic_toolkit::seedqr::decode(&from_value)
                .map_err(|e| crate::cmd::seedqr::map_seedqr_error(e, "restore"))?;
            let entropy = crate::derive_slot::entropy_in_language(
                &Mnemonic::parse_in(language.into(), &phrase).map_err(ToolkitError::Bip39)?,
                language.into(),
            );
            (entropy, language.into())
        }
        NodeType::Entropy => {
            let entropy = zeroize::Zeroizing::new(
                hex::decode(from_value.trim())
                    .map_err(|e| bad(format!("--from entropy= hex-decode: {e}")))?,
            );
            // No wordlist — language is irrelevant to derivation (english).
            (entropy, bip39::Language::English)
        }
        _ => unreachable!("seed-node guard above restricts to ms1/phrase/seedqr/entropy"),
    };

    // Pin the secret buffers for the remainder of the handler scope.
    let _pin_entropy = mnemonic_toolkit::mlock::pin_pages_for(&entropy[..]);
    let _pin_pp = if passphrase.is_empty() {
        None
    } else {
        Some(mnemonic_toolkit::mlock::pin_pages_for(
            passphrase.as_bytes(),
        ))
    };

    let templates: &[CliTemplate] = match &template {
        Some(t) => std::slice::from_ref(t),
        None => &ALL_SINGLE_SIG,
    };

    // The network rule (Spec B R8a.6, R8a.22, R8a.23): `--expect-xpub` and a
    // typed `--origin` against the run, before any derivation or compare
    // (`--allow-mismatch` does not pass it). The seed is typed now (N6).
    // Step 8a-0: a typed `--origin` (parsed above) is the account path.
    network_check(
        args,
        origin_expect_sources(args, explicit_origin.as_ref()),
        true,
        stderr,
    )?;

    // Derive each selected single-sig type. The master fingerprint is
    // path-independent — identical across all four — so capture it once.
    let secp = Secp256k1::verification_only();
    let mut master_fingerprint: Option<Fingerprint> = None;
    let mut rows: Vec<WalletRow> = Vec::with_capacity(templates.len());

    for &template in templates {
        let acct = match &explicit_origin {
            Some(path) => crate::derive_slot::derive_bip32_from_entropy_at_path(
                &entropy,
                &passphrase,
                derive_language,
                network,
                path,
            )?,
            None => derive_bip32_from_entropy(
                &entropy,
                &passphrase,
                derive_language,
                network,
                template,
                args.account_primary(),
            )?,
        };
        master_fingerprint = Some(acct.master_fingerprint);

        let script_type = script_type_from_template(template)
            .expect("single-sig template has a ScriptType (multisig rejected above)");

        // First receive address(es): m/0/i children of the account xpub, derived
        // with a verification-only secp (watch-only by construction).
        let mut first_recv = Vec::with_capacity(args.count as usize);
        for i in 0..args.count {
            let chain = ChildNumber::from_normal_idx(0).unwrap();
            let leaf = ChildNumber::from_normal_idx(i).map_err(|_| {
                bad(format!(
                    "address index {i} out of BIP-32 normal range (0..2147483647)"
                ))
            })?;
            let dp: DerivationPath = vec![chain, leaf].into();
            let child = acct
                .account_xpub
                .derive_pub(&secp, &dp)
                .map_err(|e| ToolkitError::Bitcoin(BitcoinErrorKind::Bip32(e)))?;
            first_recv.push(render_address_from_xpub(
                &secp,
                &child,
                script_type,
                network,
            ));
        }

        // Concrete descriptor. The watch-only ResolvedSlot mirrors the
        // wallet_import watch-only ctor: all 7 fields spelled, no entropy.
        let slot = ResolvedSlot {
            xpub: acct.account_xpub,
            fingerprint: acct.master_fingerprint,
            path: acct.account_path.clone(),
            entropy: None,
            master_xpub: None,
            language: None,
            _entropy_pin: None,
        };
        let descriptor = build_descriptor_string(template, std::slice::from_ref(&slot), 1, None)?;

        rows.push(WalletRow {
            template,
            account_xpub: acct.account_xpub,
            descriptor,
            first_recv,
            slot,
        });
        // NB: `acct` (and its `account_xpriv`) is dropped here — never emitted.
    }

    let master_fingerprint = master_fingerprint.expect("at least one template derived");
    let fp_str = master_fingerprint.to_string().to_lowercase();

    // ---- Verification gate (§3.4) -------------------------------------------
    // Compute the reference comparison (if any). `--expect-xpub` is gated to a
    // single `--scheme` above, so `rows[0]` is the only row when it is set.
    check_expect_references(args)?;
    let references = SeedReferenceChecks::compare(args, &fp_str, &rows[0].account_xpub);
    let mismatch = references.mismatch();

    let has_reference = args.expect_fingerprint.is_some() || args.expect_xpub.is_some();

    if let Some((reference, derived, expected)) = &mismatch {
        if !args.allow_mismatch {
            // Hard fail (exit 1, NO) — no descriptors. The verify summary goes to
            // stderr; the typed error carries the derived-vs-expected detail.
            writeln!(stderr, "✗ MISMATCH").map_err(ToolkitError::Io)?;
            writeln!(
                stderr,
                "master fingerprint: {fp_str}  (passphrase: {})",
                if passphrase_applied {
                    "applied"
                } else {
                    "none"
                }
            )
            .map_err(ToolkitError::Io)?;
            let path = explicit_origin.as_ref().map_or("--account", |_| "--origin");
            let (options, last): (&[&str], &str) = match *reference {
                "xpub" => (
                    &[path, "--scheme", "the seed"],
                    "--expect-xpub is another wallet's",
                ),
                _ => (&["the seed"], "--expect-fingerprint is another wallet's"),
            };
            let note = cause::note(Passphrase::of(&passphrase), options, last);
            writeln!(stderr, "{note}").map_err(ToolkitError::Io)?;
            return Err(ToolkitError::RestoreMismatch {
                reference,
                derived: derived.clone(),
                expected: expected.clone(),
                slot: None,
            });
        }
    }

    // Verification status label for the `--json` envelope (§3.5).
    let verification_status = if mismatch.is_some() {
        // Reached only with `--allow-mismatch` (the hard-fail path returned above).
        "overridden"
    } else if has_reference {
        "verified"
    } else {
        "unverified"
    };

    // ---- Importable payload (§3.5; Task 2.1) --------------------------------
    // `--format` is gated to a single `--scheme` above, so `rows[0]` is the
    // only row and the payload is one descriptor in / one payload out.
    let import_payload: Option<String> = if let Some(format) = args.format {
        Some(build_import_payload(
            stderr,
            format,
            &rows[0],
            network,
            args.account_primary(),
        )?)
    } else {
        None
    };

    // ---- Compose the stdout content (§3.5) ----------------------------------
    // The "stdout content" is JSON (when `--json`), or the importable payload
    // alone (when `--format` without `--json`), or the text verification doc.
    // It is routed to `--out <FILE>` when set, else to stdout. The
    // verification block + banners + advisory always go to stderr.
    let stdout_content: String = if args.json {
        let mut verification =
            json!({ "status": verification_status, "checks": references.json() });
        if let Some((reference, derived, expected)) = &mismatch {
            verification["reference"] = json!(reference);
            verification["derived"] = json!(derived);
            verification["expected"] = json!(expected);
        }
        let wallets: Vec<_> = rows
            .iter()
            .map(|row| {
                json!({
                    "wallet_type": row.template.human_name(),
                    "descriptor": row.descriptor,
                    "first_addresses": row.first_recv,
                })
            })
            .collect();
        // Seed material (the `--from` value, passphrase) is NEVER serialized —
        // the envelope carries only public derivation products. `passphrase_applied`
        // is a bool, not the passphrase itself.
        let mut envelope = json!({
            "master_fingerprint": fp_str,
            "passphrase_applied": passphrase_applied,
            "network": network.human_name(),
            "verification": verification,
            "wallets": wallets,
        });
        if let Some(payload) = &import_payload {
            envelope["import_payload"] = json!(payload);
        }
        let s = serde_json::to_string(&envelope)
            .map_err(|e| internal(format!("json serialization: {e}")))?;
        format!("{s}\n")
    } else if let Some(payload) = &import_payload {
        // `--format` without `--json`: the payload alone is stdout so it pipes
        // cleanly into wallet software; the verification doc goes to stderr.
        format!("{payload}\n")
    } else {
        // Phase-1 text document.
        let mut s = String::new();
        s.push_str(&format!(
            "master fingerprint: {fp_str}  (passphrase: {})\n",
            if passphrase_applied {
                "applied"
            } else {
                "none"
            }
        ));
        s.push_str(
            "CONFIRM: this fingerprint matches the wallet you are restoring before importing any descriptor.\n",
        );
        for row in &rows {
            s.push('\n');
            s.push_str(&format!("{}:\n", template_label(row.template)));
            s.push_str(&format!("  descriptor: {}\n", row.descriptor));
            for addr in &row.first_recv {
                s.push_str(&format!("  first recv: {addr}\n"));
            }
        }
        s
    };

    // When `--format` is set (and not `--json`), the human verification doc is
    // not the stdout content — surface it on stderr so the operator can still
    // confirm the fingerprint while the payload pipes onward.
    if import_payload.is_some() && !args.json {
        writeln!(
            stderr,
            "master fingerprint: {fp_str}  (passphrase: {})",
            if passphrase_applied {
                "applied"
            } else {
                "none"
            }
        )
        .map_err(ToolkitError::Io)?;
        writeln!(
            stderr,
            "CONFIRM: this fingerprint matches the wallet you are restoring before importing the payload above."
        )
        .map_err(ToolkitError::Io)?;
        for row in &rows {
            writeln!(stderr, "{}:", template_label(row.template)).map_err(ToolkitError::Io)?;
            writeln!(stderr, "  descriptor: {}", row.descriptor).map_err(ToolkitError::Io)?;
            for addr in &row.first_recv {
                writeln!(stderr, "  first recv: {addr}").map_err(ToolkitError::Io)?;
            }
        }
    }

    // ---- Route the stdout content (stdout | --out FILE) ------------------
    write_document(&args.output, &stdout_content, stdout)?;

    // ---- Verification banners (stderr) --------------------------------------
    if mismatch.is_some() {
        // Reached only with `--allow-mismatch` (the hard-fail path returned above).
        writeln!(
            stderr,
            "✗ MISMATCH (overridden): derived material does NOT match the supplied reference; \
             descriptors above are of the seed {}, NOT of the expected wallet",
            if passphrase_applied {
                "with the passphrase you gave"
            } else {
                "as given, without a passphrase"
            }
        )
        .map_err(ToolkitError::Io)?;
    } else if !has_reference {
        writeln!(
            stderr,
            "UNVERIFIED: no --expect-fingerprint/--expect-xpub supplied; verify the master \
             fingerprint above ({fp_str}) against your records before importing"
        )
        .map_err(ToolkitError::Io)?;
    }

    crate::secret_advisory::emit_output_class_advisory(
        crate::secret_advisory::OutputClass::WatchOnly,
        stderr,
    );

    Ok(0)
}

/// The path a keyless single-key card carries for `@0` (`None` when the card
/// carries none: the elided form).
pub(crate) fn card_path_of(
    d: &md_codec::Descriptor,
) -> Result<Option<DerivationPath>, ToolkitError> {
    let expanded = md_codec::canonicalize::expand_per_at_n(d).map_err(ToolkitError::from)?;
    let origin = &expanded[0].origin_path;
    if origin.components.is_empty() {
        return Ok(None);
    }
    origin_path_to_derivation_path(origin).map(Some)
}

/// The refusal of a flag that names another path than the card's.
pub(crate) fn card_path_conflict(
    card: &DerivationPath,
    flag: &str,
    typed: &DerivationPath,
) -> ToolkitError {
    bad(format!(
        "--md1 carries the path {}, and {flag} names {}. Restore does not mix them: drop {flag} \
         to restore the card's path, or check that this is the right card. Keep the cards.",
        origin_text(card),
        origin_text(typed)
    ))
}

/// A restore of one key (`what`: a template card, or a seed without a card)
/// runs no search: a flag that only a search reads is refused, never ignored.
fn reject_search_flags(args: &RestoreArgs, what: &str) -> Result<(), ToolkitError> {
    let given = [
        ("--own-account-max", args.own_account_max.is_some()),
        ("--search-cosigner-subset", args.search_cosigner_subset),
        ("--recalibrate-threads", args.recalibrate_threads),
        ("--allow-search-time", args.accept_search_time.is_some()),
    ];
    let flag = given
        .iter()
        .find_map(|(flag, set)| set.then_some(*flag))
        .or_else(|| args.search_range_given.first().copied());
    match flag {
        Some(flag) => Err(usage(format!(
            "{flag} does not apply to {what}: this restore has one key and runs no search; drop \
             {flag}."
        ))),
        None => Ok(()),
    }
}

/// The same for an md1 that holds its keys: each has its place, so there is no
/// search, and the card states the paths.
fn refuse_flags_a_keyed_card_leaves_unread(args: &RestoreArgs) -> Result<(), ToolkitError> {
    const SEARCH: &str = "each key has its place, so nothing is searched. Compare an address \
                          that you know with those that restore shows";
    const PATHS: &str = "the card states the paths";
    const NO_SEED: &str = "no seed is given with --from";
    let given = [
        ("--own-account-max", args.own_account_max.is_some(), SEARCH),
        (
            "--search-cosigner-subset",
            args.search_cosigner_subset,
            SEARCH,
        ),
        ("--recalibrate-threads", args.recalibrate_threads, SEARCH),
        (
            "--allow-search-time",
            args.accept_search_time.is_some(),
            SEARCH,
        ),
        (
            args.search_range_given.first().copied().unwrap_or_default(),
            !args.search_range_given.is_empty(),
            SEARCH,
        ),
        (
            "--account",
            // A single-key scheme has its own rules below: it can state a path.
            args.account_given && args.template.is_none_or(|t| t.is_multisig()),
            PATHS,
        ),
        (
            "--language",
            args.from.is_none() && args.language.is_some_and(|l| l != CliLanguage::English),
            NO_SEED,
        ),
    ];
    match given.iter().find(|(_, set, _)| *set) {
        Some((flag, _, why)) => Err(usage(format!(
            "{flag} does not apply to an md1 card that holds its keys: {why}; drop {flag}."
        ))),
        None => Ok(()),
    }
}

/// `--expect-fingerprint` beside an md1 that holds its keys: one of them must have
/// that master fingerprint. The card states it (00000000 states none), or the seed
/// that was shown to hold a key (`seed`: its place and master fingerprint) has it.
/// `false` is a mismatch that `--allow-mismatch` lets pass.
fn check_expected_fingerprint_of_a_keyed_card<E: Write>(
    args: &RestoreArgs,
    cosigners: &[CosignerInfo],
    seed: Option<(u8, Fingerprint)>,
    stderr: &mut E,
) -> Result<bool, ToolkitError> {
    let Some(expected) = args.expect_fingerprint.as_deref() else {
        return Ok(true);
    };
    let expected = expected.trim().to_lowercase();
    let is_expected = |fp: &Fingerprint| fp.to_string() == expected;
    let of_seed = |c: &CosignerInfo| seed.filter(|(n, _)| *n == c.idx).map(|(_, fp)| fp);
    let stated = |c: &CosignerInfo| Some(c.fingerprint).filter(|fp| *fp != Fingerprint::default());
    let places = |which: &dyn Fn(&CosignerInfo) -> bool| {
        let found = cosigners.iter().filter(|c| which(c));
        found.map(|c| format!("@{}", c.idx)).collect::<Vec<_>>()
    };
    let on_card = places(&|c| stated(c).as_ref().is_some_and(is_expected));
    let by_seed = places(&|c| of_seed(c).as_ref().is_some_and(is_expected));
    let unknown = places(&|c| stated(c).or(of_seed(c)).is_none());
    let (fits, line) = if !by_seed.is_empty() {
        let at = by_seed.join(", ");
        (
            true,
            format!(
                "note: --expect-fingerprint {expected} is the master fingerprint of the seed that \
                 you gave, which holds {at}."
            ),
        )
    } else if !on_card.is_empty() {
        let at = on_card.join(", ");
        (
            true,
            format!(
                "note: --expect-fingerprint {expected} is what the card states for {at}. That does \
                 not check a key."
            ),
        )
    } else if !unknown.is_empty() {
        let at = unknown.join(", ");
        (
            true,
            format!(
                "note: --expect-fingerprint {expected} was not checked: this card states no master \
                 fingerprint for {at}. To check it, give the seed of that key with --from."
            ),
        )
    } else if args.allow_mismatch {
        (
            false,
            format!(
                "✗ MISMATCH (overridden): no key of this card has the master fingerprint {expected}."
            ),
        )
    } else {
        writeln!(stderr, "✗ MISMATCH").map_err(ToolkitError::Io)?;
        let known = cosigners.iter().filter_map(|c| stated(c).or(of_seed(c)));
        let known: Vec<String> = known.map(|fp| fp.to_string()).collect();
        return Err(ToolkitError::RestoreMismatch {
            reference: "fingerprint",
            derived: format!("{} (the keys of the card)", known.join(", ")),
            expected,
            slot: None,
        });
    };
    writeln!(stderr, "{line}").map_err(ToolkitError::Io)?;
    Ok(fits)
}

/// The `--cosigner` values of a single-key template restore, decoded: the one
/// key `@0`, with or without the `@0=` prefix.
fn single_key_cosigner(specs: &[String]) -> Result<Option<ParsedCosigner>, ToolkitError> {
    let positioned: Vec<String> = specs
        .iter()
        .map(|s| {
            // Only a public value gets `@0=`; anything else keeps the
            // withheld "no `=`" refusal.
            if !s.contains('=')
                && (s.to_lowercase().starts_with("mk1") || Xpub::from_str(s).is_ok())
            {
                format!("@0={s}")
            } else {
                s.clone()
            }
        })
        .collect();
    let mut parsed = parse_positioned_cosigners(&positioned, |_| vec![])?;
    if let Some(n) = parsed.keys().find(|n| **n != 0) {
        return Err(bad(format!(
            "--cosigner @{n}: this card has one key, @0; give --cosigner @0=<mk1|xpub>"
        )));
    }
    Ok(parsed.remove(&0))
}

/// The refusal of a single-key template restore with no seed. It names the
/// command that reads addresses from the md1 and a key card.
fn seed_required(args: &RestoreArgs, card_path: Option<&DerivationPath>) -> ToolkitError {
    let compact: Vec<String> = args
        .cosigner
        .iter()
        .map(|s| s.split_once('=').map_or(s.as_str(), |(_, v)| v))
        .map(|v| v.split_whitespace().collect::<String>())
        .filter(|v| v.to_lowercase().starts_with("mk1"))
        .collect();
    let mk1: Vec<_> = compact.iter().map(String::as_str).collect();
    // A string typed in groups is printed without its spaces, so the printed
    // command runs.
    let joined = |v: &[&str]| -> String {
        let one = |s: &&str| s.split_whitespace().collect::<String>();
        v.iter().map(one).collect::<Vec<_>>().join(" ")
    };
    let mk1 = if !mk1.is_empty() && crate::repair::decode_mk1(&mk1).is_ok() {
        mk1.join(" ")
    } else {
        "<mk1>".to_string()
    };
    // `md address` defaults to mainnet.
    let network = match args.network {
        Some(CliNetwork::Mainnet) => None,
        Some(n) => Some(n.human_name()),
        None => card_path
            .and_then(|p| p.into_iter().nth(1))
            .filter(|c| **c == ChildNumber::Hardened { index: 1 })
            .map(|_| CliNetwork::Testnet.human_name()),
    };
    let network = network.map_or(String::new(), |n| format!(" --network {n}"));
    bad(format!(
        "restore of a keyless single-sig TEMPLATE md1 requires --from <seed> (the template \
         carries no key; the seed derives it). Supply --from ms1=…/phrase=…/entropy=…/seedqr=…. \
         Without a seed, md-cli shows the addresses of this md1 with its key card: md address {} \
         --from-mk1 {mk1}{network}",
        joined(&args.md1.iter().map(String::as_str).collect::<Vec<_>>())
    ))
}

/// #28 phase 1 — complete a KEYLESS SINGLE-SIG TEMPLATE md1 into a concrete
/// watch-only wallet. The template (`d`, already reassembled + classified by
/// the caller) supplies the script type + use-site; the seed (`--from`,
/// MANDATORY here) supplies the key. The origin is the one the card carries;
/// a card with none takes it from `--origin` / `--account`. A flag that names
/// another path or type than the card's is refused.
///
/// FUNDS-SAFETY (C2): `--from` is `required_unless_present="md1"` at clap level,
/// so `restore --md1 <template>` with NO `--from` is clap-valid and would
/// mis-route to a watch-only document for nobody's wallet. This arm REJECTS a
/// missing `--from` explicitly — the seed is the key; a no-seed template
/// restore is a silent-wrong-route hole.
///
/// `--expect-wallet-id <prefix>` (optional): recomputes the `WalletPolicyId`
/// from the completed, fully-keyed, EXPLICIT-origin, presence-`0b11` descriptor
/// (via the SHARED `wallet_policy_id_for_singlesig` — the same preimage the
/// `bundle` D7 advisory printed) and matches its leading bytes; a MISMATCH
/// refuses loudly (exit 1, NO), including when the caller supplied `--origin`
/// (the id covers the origin actually used).
fn run_singlesig_template_completion<R: Read, W: Write, E: Write>(
    d: &md_codec::Descriptor,
    args: &RestoreArgs,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    let network = args.network.unwrap_or(CliNetwork::Mainnet);

    // tree → CliTemplate (the caller already guaranteed Some).
    let template = crate::synthesize::cli_template_from_tree(&d.tree)
        .ok_or_else(|| bad("template md1 tree is not a canonical single-sig shape"))?;

    // FIX 11b: single-sig template completion rebuilds only `/<0;1>/*`.
    if d.use_site_path != md_codec::use_site_path::UseSitePath::standard_multipath()
        || d.tlv.use_site_path_overrides.is_some()
    {
        return Err(ToolkitError::ModeInputViolation {
            mode: "restore",
            flag: "--md1",
            message: "this keyless single-sig template md1 has a use-site path other than /<0;1>/*, which single-sig template completion cannot rebuild (it would print a different wallet); use the wallet's full descriptor or a --md1-form=policy card instead",
        });
    }
    // FIX #2: --format is refused in template completion.
    if args.format.is_some() {
        return Err(ToolkitError::ModeInputViolation {
            mode: "restore",
            flag: "--format",
            message: "--format is not supported when completing a keyless single-sig template md1; run without --format to print the completed descriptor, or (canonical origin only) restore with --scheme <bip44|bip49|bip84|bip86> --account <N> --format <FORMAT> and no --md1",
        });
    }
    reject_search_flags(args, "a single-sig template md1")?;
    if let Some(named) = args.template.filter(|t| *t != template) {
        return Err(bad(format!(
            "--md1 is a {card} template, and --scheme names {named}. Restore does not mix them: \
             drop --scheme to restore the card's type, or check that this is the right card. Keep the cards.",
            card = template.human_name(),
            named = named.human_name()
        )));
    }
    let card_path = card_path_of(d)?;

    // --- (b) `--from` REQUIRED (the C2 funds-safety hole) -------------------
    let from_raw = args
        .from
        .as_deref()
        .ok_or_else(|| seed_required(args, card_path.as_ref()))?;
    let from = parse_from_input(from_raw).map_err(bad)?;
    let from_uses_stdin = from.value == "-";
    if !matches!(
        from.node,
        NodeType::Ms1 | NodeType::Phrase | NodeType::Entropy | NodeType::Seedqr
    ) {
        return Err(bad(format!(
            "--from {} is not a seed source for restore (use ms1/phrase/entropy/seedqr)",
            from.node.as_str()
        )));
    }
    refuse_entropy_language(from.node, args.language)?;

    // Single-stdin guard (mirror the single-sig path).
    // F-687: `--passphrase -` reads stdin exactly as `--passphrase-stdin`.
    if crate::passphrase_input::reads_stdin(args.passphrase.as_deref(), args.passphrase_stdin)
        && from_uses_stdin
    {
        return Err(usage(format!(
            "{} cannot coexist with --from <node>=- (a single stdin cannot serve both)",
            crate::passphrase_input::stdin_spelling(args.passphrase_stdin)
        )));
    }

    // argv-leak advisory.
    if !from_uses_stdin && !crate::env_sentinel::is_private_ref(&from.value) {
        let node = from_raw.split('=').next().unwrap_or("");
        crate::secret_advisory::secret_in_argv_warning(
            stderr,
            &format!("--from {node}="),
            &format!("--from {node}=-"),
        );
    }
    crate::passphrase_input::emit_argv_note(
        args.passphrase.as_deref(),
        args.passphrase_stdin,
        stderr,
    );

    // cycle-14 (L22): wrap in Zeroizing (handler-scope scrub; mlock-pinned).
    // F-687: the one `--passphrase` rule (`-` = stdin, `@env:VAR` = env).
    let passphrase: zeroize::Zeroizing<String> = crate::passphrase_input::resolve_for_reading(
        args.passphrase.as_deref(),
        args.passphrase_stdin,
        args.passphrase_exact,
        stdin,
        stderr,
    )?
    .0;
    let passphrase_applied = !passphrase.is_empty();

    let from_value: zeroize::Zeroizing<String> = if from_uses_stdin {
        crate::passphrase_input::read_seed_input(stdin)?
    } else {
        zeroize::Zeroizing::new(crate::env_sentinel::resolve_env_var_sentinel(
            &from.value,
            "--from",
        )?)
    };

    // Resolve the seed node → (entropy, derive_language). Mirrors the single-sig
    // `run` body.
    let (entropy, derive_language): (zeroize::Zeroizing<Vec<u8>>, bip39::Language) = match from.node
    {
        NodeType::Ms1 => {
            let res = crate::slot_ms1::resolve_ms1_slot(&from_value, args.language, 0)?;
            (res.entropy, res.derive_language)
        }
        NodeType::Phrase => {
            let language = args.language.unwrap_or_default();
            let entropy = crate::derive_slot::entropy_in_language(
                &Mnemonic::parse_in(language.into(), &*from_value).map_err(ToolkitError::Bip39)?,
                language.into(),
            );
            (entropy, language.into())
        }
        NodeType::Seedqr => {
            let language = args.language.unwrap_or_default();
            let phrase = mnemonic_toolkit::seedqr::decode(&from_value)
                .map_err(|e| crate::cmd::seedqr::map_seedqr_error(e, "restore"))?;
            let entropy = crate::derive_slot::entropy_in_language(
                &Mnemonic::parse_in(language.into(), &phrase).map_err(ToolkitError::Bip39)?,
                language.into(),
            );
            (entropy, language.into())
        }
        NodeType::Entropy => {
            let entropy = zeroize::Zeroizing::new(
                hex::decode(from_value.trim())
                    .map_err(|e| bad(format!("--from entropy= hex-decode: {e}")))?,
            );
            (entropy, bip39::Language::English)
        }
        _ => unreachable!("seed-node guard above restricts to ms1/phrase/seedqr/entropy"),
    };
    let _pin_entropy = mnemonic_toolkit::mlock::pin_pages_for(&entropy[..]);
    let _pin_pp = if passphrase.is_empty() {
        None
    } else {
        Some(mnemonic_toolkit::mlock::pin_pages_for(
            passphrase.as_bytes(),
        ))
    };

    // The network rule (Spec B unit 2/8a): the sources are the card's path,
    // `--origin`, `--expect-xpub` and the `--cosigner` key, before any
    // derivation or compare. The seed is typed now (N6).
    let explicit_origin = one_key_origin(args, OneKeyOrigin::SingleSigTemplate)?;
    let cosigner = single_key_cosigner(&args.cosigner)?;
    let mut sources = origin_expect_sources(args, explicit_origin.as_ref());
    if let Some(path) = &card_path {
        use crate::network_rule::{key_coin, PathWho, Source, Who};
        sources.extend(key_coin(PathWho::Named(Who::key(0)), path).map(Source::Coin));
    }
    if let Some(c) = &cosigner {
        sources.push(crate::network_rule::Source::Key(c.source.clone()));
    }
    network_check(args, sources, true, stderr)?;

    // --- (c) the path: the card's, else --origin, else the type's default ---
    let typed_accounts: &[u32] = if args.account_given {
        &args.account
    } else {
        &[]
    };
    let (path, origin_source) = match (card_path, &explicit_origin) {
        (Some(card), origin) => {
            if let Some(typed) = origin.as_ref().filter(|o| **o != card) {
                return Err(card_path_conflict(&card, "--origin", typed));
            }
            for n in typed_accounts {
                let typed = template.derivation_path(network, *n);
                if typed != card {
                    return Err(card_path_conflict(&card, "--account", &typed));
                }
            }
            (card, "card")
        }
        (None, Some(origin)) => {
            if typed_accounts
                .iter()
                .any(|n| template.derivation_path(network, *n) != *origin)
            {
                return Err(ToolkitError::ModeViolation {
                    mode: "restore",
                    flag: "--account",
                    message: "--origin gives the whole path, account included; drop --account or drop --origin.",
                });
            }
            (origin.clone(), "--origin")
        }
        (None, None) => {
            if typed_accounts.iter().any(|n| *n != args.account_primary()) {
                return Err(usage(
                    "--account takes one account here: a single-sig template restores one \
                     account. Run restore once per account.",
                ));
            }
            (
                template.derivation_path(network, args.account_primary()),
                if args.account_given {
                    "--account"
                } else {
                    "default"
                },
            )
        }
    };
    let acct = crate::derive_slot::derive_bip32_from_entropy_at_path(
        &entropy,
        &passphrase,
        derive_language,
        network,
        &path,
    )?;
    let master_fingerprint = acct.master_fingerprint;
    let fp_str = master_fingerprint.to_string().to_lowercase();

    let script_type = script_type_from_template(template)
        .expect("template_from_tree only yields single-sig templates");

    // First receive address(es): m/0/i children of the account xpub.
    let secp = Secp256k1::verification_only();
    let mut first_recv = Vec::with_capacity(args.count as usize);
    for i in 0..args.count {
        let chain = ChildNumber::from_normal_idx(0).unwrap();
        let leaf = ChildNumber::from_normal_idx(i)
            .map_err(|_| bad(format!("address index {i} out of BIP-32 normal range")))?;
        let dp: DerivationPath = vec![chain, leaf].into();
        let child = acct
            .account_xpub
            .derive_pub(&secp, &dp)
            .map_err(|e| ToolkitError::Bitcoin(BitcoinErrorKind::Bip32(e)))?;
        first_recv.push(render_address_from_xpub(
            &secp,
            &child,
            script_type,
            network,
        ));
    }

    // Concrete watch-only descriptor.
    let slot = ResolvedSlot {
        xpub: acct.account_xpub,
        fingerprint: master_fingerprint,
        path: acct.account_path.clone(),
        entropy: None,
        master_xpub: None,
        language: None,
        _entropy_pin: None,
    };
    let descriptor = build_descriptor_string(template, std::slice::from_ref(&slot), 1, None)?;

    // FIX #2: honour --expect-fingerprint / --expect-xpub / --allow-mismatch.
    check_expect_references(args)?;
    let references = SeedReferenceChecks::compare(args, &fp_str, &acct.account_xpub);
    let mut ref_mismatch = references
        .mismatch()
        .map(|(reference, derived, expected)| (reference, derived, expected, None));
    if let Some(card) = card_fingerprints(d)[0] {
        if !fingerprint_fits(Some(card), master_fingerprint) {
            let got = format!("this seed gives {master_fingerprint}");
            writeln!(stderr, "{}", card_fingerprint_sentence(card, 0, &got))
                .map_err(ToolkitError::Io)?;
            ref_mismatch.get_or_insert((
                "card fingerprint",
                fp_str.clone(),
                card.to_string(),
                Some(0),
            ));
        }
    }
    if let Some(c) = &cosigner {
        if ref_mismatch.is_none() && c.key65 != crate::synthesize::xpub_to_65(&acct.account_xpub) {
            ref_mismatch = Some((
                "cosigner-key",
                acct.account_xpub.to_string(),
                "the key given with --cosigner @0".to_string(),
                Some(0),
            ));
        }
    }
    if let Some((reference, derived, expected, slot)) = &ref_mismatch {
        if !args.allow_mismatch {
            writeln!(stderr, "✗ MISMATCH").map_err(ToolkitError::Io)?;
            writeln!(
                stderr,
                "master fingerprint: {fp_str}  (passphrase: {})",
                if passphrase_applied {
                    "applied"
                } else {
                    "none"
                }
            )
            .map_err(ToolkitError::Io)?;
            // The key alone hangs on the path; the card's own path is not in doubt.
            let (path, last) = match *reference {
                "fingerprint" => (None, "--expect-fingerprint is another wallet's"),
                "card fingerprint" => (None, cause::CARD),
                "xpub" => (
                    Some(origin_source),
                    "--expect-xpub or a card is from another wallet",
                ),
                _ => (Some(origin_source), cause::CARD_OR_KEY),
            };
            let path = path.filter(|p| *p != "card").map(|p| match p {
                "--origin" => p,
                _ => "--account",
            });
            let options: Vec<&str> = path.into_iter().chain(["the seed"]).collect();
            let note = cause::note(Passphrase::of(&passphrase), &options, last);
            writeln!(stderr, "{note}").map_err(ToolkitError::Io)?;
            return Err(ToolkitError::RestoreMismatch {
                reference,
                derived: derived.clone(),
                expected: expected.clone(),
                slot: *slot,
            });
        }
    }

    // --- --expect-wallet-id (D7 recompute-and-match) ------------------------
    // The id is recomputed over the account key, fingerprint and ORIGIN actually used
    // (`slot.path`), so it is checked under `--origin` too (codex-tk-wallet-id).
    if let Some(prefix_hex) = args.expect_wallet_id.as_deref() {
        let prefix = decode_wallet_id_prefix(prefix_hex)?;
        // One candidate. Apply the same 32-bit minimum as a one-candidate search
        // without changing the shared decoder or multisig enumeration.
        mnemonic_toolkit::permutation_search::validate_prefix_strength(prefix.len(), 1)
            .map_err(|_| refused("restore: single-sig --expect-wallet-id needs at least 4 bytes (8 hex characters). Check the wallet ID recorded at bundle time."))?;
        let id = crate::synthesize::wallet_policy_id_for_singlesig(template, &slot)?;
        let id_bytes = id.as_bytes();
        if id_bytes.len() < prefix.len() || id_bytes[..prefix.len()] != prefix[..] {
            let shown = prefix.len().max(4).min(id_bytes.len());
            let derived_prefix = hex::encode(&id_bytes[..shown]);
            writeln!(stderr, "✗ WALLET-ID MISMATCH").map_err(ToolkitError::Io)?;
            writeln!(
                stderr,
                "Check the recorded wallet-id and template, then the network, account or origin, seed and passphrase. Keep the cards."
            )
            .map_err(ToolkitError::Io)?;
            return Err(ToolkitError::RestoreMismatch {
                reference: "wallet-id",
                derived: derived_prefix,
                expected: prefix_hex.trim().to_lowercase(),
                slot: None,
            });
        }
        writeln!(
            stderr,
            "✓ wallet-id verified: completed wallet matches --expect-wallet-id"
        )
        .map_err(ToolkitError::Io)?;
    }

    // --- The wallet that a key card names (SPEC_mk1_optional_wallet_tie 5.5) -
    // Beside a key that is not the seed's (`--allow-mismatch`) it says nothing.
    let card = cosigner.as_ref().and_then(|c| c.card.as_ref());
    let mut other_wallet = false;
    if let Some(card) = card.filter(|_| ref_mismatch.is_none()) {
        let keyed = crate::synthesize::keyed_singlesig_descriptor(template, &slot);
        let asked = wallet_tie::Asked {
            one_key: true,
            causes: String::new(),
            placed: false,
            accept: args.accept_tie_mismatch,
            reference: args
                .expect_wallet_id
                .is_some()
                .then_some(wallet_tie::Reference::WalletId),
        };
        let (verdict, lines) = wallet_tie::verdict(&keyed, &[card], &asked)?;
        other_wallet = matches!(
            verdict,
            wallet_tie::Verdict::Doubtful | wallet_tie::Verdict::Accepted { .. }
        );
        for line in lines {
            writeln!(stderr, "{line}").map_err(ToolkitError::Io)?;
        }
        if verdict.wants_a_second_address() {
            emit_addresses_not_shown(&descriptor, addresses_on_stdout(args), network, stderr)?;
        }
    }

    // A master fingerprint checks the seed, not the account: that is the card's word, or none.
    // A key card that names another wallet is no reference.
    let only_fingerprint = args.expect_wallet_id.is_none()
        && args.expect_xpub.is_none()
        && (cosigner.is_none() || other_wallet);
    let unverified = only_fingerprint && args.expect_fingerprint.is_none();
    if only_fingerprint && !unverified && origin_source != "card" && ref_mismatch.is_none() {
        writeln!(
            stderr,
            "note: --expect-fingerprint is the seed's, and says nothing of the account: this card \
             states no path. Compare the first address."
        )
        .map_err(ToolkitError::Io)?;
    }

    // ---- Compose output (text or JSON) -------------------------------------
    let stdout_content: String = if args.json {
        let status = match (ref_mismatch.is_some(), unverified) {
            (true, _) => "overridden",
            (false, true) => "unverified",
            (false, false) => "verified",
        };
        // As for a seed without a card: `null` is a reference that was not given.
        let mut checks = references.json();
        checks["wallet_id"] = json!(args.expect_wallet_id.as_ref().map(|_| true));
        checks["key_card"] = json!(cosigner.as_ref().map(|c| {
            !other_wallet && c.key65 == crate::synthesize::xpub_to_65(&acct.account_xpub)
        }));
        let envelope = json!({
            "master_fingerprint": fp_str,
            "passphrase_applied": passphrase_applied,
            "network": network.human_name(),
            "completed_from": "template-md1",
            "verification": { "status": status, "checks": checks },
            "wallets": [json!({
                "wallet_type": template.human_name(),
                "origin": slot.path.to_string(),
                "origin_source": origin_source,
                "descriptor": descriptor,
                "first_addresses": first_recv,
            })],
        });
        format!(
            "{}\n",
            serde_json::to_string(&envelope)
                .map_err(|e| internal(format!("json serialization: {e}")))?
        )
    } else {
        let mut s = String::new();
        s.push_str(&format!(
            "master fingerprint: {fp_str}  (passphrase: {})\n",
            if passphrase_applied {
                "applied"
            } else {
                "none"
            }
        ));
        s.push_str(
            "CONFIRM: before importing, compare the whole key and the first address with your \
             records; a fingerprint proves no key.\n",
        );
        s.push('\n');
        s.push_str(&format!("{}:\n", template_label(template)));
        if origin_source == "card" {
            s.push_str(&format!(
                "  path: {} (from the card)\n",
                origin_text(&slot.path)
            ));
        }
        s.push_str(&format!("  descriptor: {descriptor}\n"));
        for addr in &first_recv {
            s.push_str(&format!("  first recv: {addr}\n"));
        }
        s
    };

    write_document(&args.output, &stdout_content, stdout)?;

    if ref_mismatch.is_some() {
        writeln!(
            stderr,
            "✗ MISMATCH (overridden): derived material does NOT match the supplied reference; \
             descriptors above are of the seed {}, NOT of the expected wallet",
            if passphrase_applied {
                "with the passphrase you gave"
            } else {
                "as given, without a passphrase"
            }
        )
        .map_err(ToolkitError::Io)?;
    } else if unverified {
        writeln!(
            stderr,
            "UNVERIFIED: no --expect-wallet-id supplied; before importing, compare the whole key \
             and the first address with your records; a fingerprint proves no key"
        )
        .map_err(ToolkitError::Io)?;
    }
    crate::secret_advisory::emit_output_class_advisory(
        crate::secret_advisory::OutputClass::WatchOnly,
        stderr,
    );
    Ok(0)
}

/// How many first addresses the document puts on the screen: none when it goes to a
/// file.
fn addresses_on_stdout(args: &RestoreArgs) -> u32 {
    match args.output == "-" {
        true => args.count,
        false => 0,
    }
}

/// The first two addresses, for a warning that asks to compare them: a line for
/// each after the `shown` first ones, which the holder sees already.
fn emit_addresses_not_shown<E: Write>(
    descriptor: &str,
    shown: u32,
    network: CliNetwork,
    stderr: &mut E,
) -> Result<(), ToolkitError> {
    if shown >= 2 {
        return Ok(());
    }
    let parsed = MsDescriptor::<DescriptorPublicKey>::from_str(descriptor)
        .map_err(|e| bad(format!("completed descriptor parse: {e}")))?;
    let first =
        crate::derive_address::derive_receive_addresses(&parsed, 2, network.to_bitcoin_network())?;
    for (i, address) in first.iter().enumerate().skip(shown as usize) {
        writeln!(
            stderr,
            "note: address {i} (chain 0, index {i}) is {address} — compare against your wallet \
             software before trusting."
        )
        .map_err(ToolkitError::Io)?;
    }
    Ok(())
}

// ===========================================================================
// #28 phase 2 (P3a) — keyless CANONICAL MULTISIG template completion.
//
// The funds-safety / silent-wrong-wallet core. The keyless template md1 carries
// the policy tree + use-site (incl. #25 overrides) but NO keys. The operator's
// own seed (`--from` at `--account`s) + externally-supplied cosigner `mk1`s are
// permuted across the N `@N` slots by the permutation-search engine
// (`mnemonic_toolkit::permutation_search`) until a UNIQUE assignment matches a
// recorded `--expect-wallet-id` (id-search) or a known `--search-address`
// (address-search). A wrong assignment NO-MATCHES → refuse (never silent-wrong).
//
// ORIGIN MODEL (load-bearing — see the module-level note + the report):
// the per-slot origins are BUILT FRESH from the supplied keys, NOT loaded from
// the template's carried `path_decl` (the C1 invariant). Cosigner origins come
// from each mk1's `origin_path`. The OWN origin defaults to the SAME path-family
// the cosigners use (read off a cosigner mk1, the own `--account` substituted
// into the account component) — because the toolkit's multisig emit DEFAULTS to
// BIP-87 (`m/87'/coin'/acct'`), NOT the BIP-48 `canonical_origin(tree)` the
// SPEC's worked example assumed. Honoring the cosigners' actual family is what
// reproduces a toolkit-emitted wallet regardless of `--multisig-path-family`;
// `--origin` overrides it explicitly. Either way the build is search-VERIFIED,
// so a wrong own origin only NO-MATCHES (fail-safe), never silent-wrong.
// ===========================================================================

/// A supplied candidate key for the multisig-template search: its 65-byte form,
/// master fingerprint, BUILT origin, and provenance (for the output + the
/// every-slot-supplied gate). The `(key, origin)` PAIR is the search's
/// permutable unit.
#[derive(Clone, Debug)]
pub(crate) struct CandidateKey {
    pub(crate) key: md_codec::AccountKey,
    pub(crate) fingerprint: Fingerprint,
    pub(crate) origin: DerivationPath,
    /// The depth and child number a bare `--cosigner` xpub states about itself
    /// (`None` for a key that records its origin).
    header: Option<(u8, ChildNumber)>,
    /// True for an own-seed-derived key (for the "your seed" annotation + the
    /// own-position gate); false for a cosigner mk1/xpub.
    is_own: bool,
    /// The key card that this key came from (`None`: your seed, a bare xpub).
    pub(crate) card: Option<NamedCard>,
}

/// #28 phase 2 — the ARG-STRUCT-NEUTRAL input to the shared multisig-template
/// completion engine [`complete_multisig_template`]. Both `restore` and
/// `verify-bundle` populate this from their own `*Args` (the only difference
/// between the two surfaces) and then run the IDENTICAL completion. The funds-
/// safety core (cosigner parse → per-slot origin BUILD → floors → mode → search
/// → fresh-descriptor build) lives once, behind this struct — so the two
/// surfaces can never drift on a silent-wrong-wallet decision.
pub(crate) struct MultisigCompletionCtx<'a> {
    /// `--allow-mismatch`: go on past a fingerprint the card declares.
    pub allow_mismatch: bool,
    /// The seed entropy already resolved by the caller (stdin/`@env:`/etc.).
    pub entropy: &'a [u8],
    /// The BIP-39 passphrase (already resolved; empty = none).
    pub passphrase: &'a str,
    /// The wordlist language to derive the own key under.
    pub derive_language: bip39::Language,
    /// The own account(s) the `--from` seed is used at (one own key each).
    pub own_accounts: Vec<u32>,
    /// Whether `--account` was typed: the default does not narrow a template
    /// that declares paths.
    pub accounts_typed: bool,
    /// An explicit `--origin` own-origin override (else cosigner-family default).
    pub explicit_own_origin: Option<DerivationPath>,
    /// `--cosigner` specs verbatim (assigned `@N=` or unassigned), pre-grouped.
    pub cosigner_specs: &'a [String],
    /// `--own-account-max K` — the OWN-account RANGE subset-search (P2): derive
    /// the own seed at accounts `0..K` and resolve the unique own→slot
    /// assignment over the enlarged (own-first) pool. Carried so BOTH restore +
    /// verify-bundle drive the subset-search uniformly. `K ≤ 256` (SPEC §6).
    pub own_account_max: Option<u32>,
    /// P3 — `--search-cosigner-subset`: OPT-IN bounded cosigner-subset search.
    /// When `true` the supplied `--cosigner` cards MAY exceed the wallet's true
    /// cosigner count; the search ranges over the `(own-subset, cosigner-subset,
    /// ordering)` opt-in space `S_opt` (SPEC §4.3) and resolves the correct
    /// subset. When `false` (default) the cosigner cards must be EXACT (own-only).
    /// Carried so BOTH restore + verify-bundle drive the opt-in path uniformly.
    pub search_cosigner_subset: bool,
    /// The completion mode target — `--expect-wallet-id` (id-search).
    pub expect_wallet_id: Option<String>,
    /// The completion mode target — `--search-address` (address-search).
    pub search_address: Option<String>,
    /// Address-search range `[min, max)`.
    pub search_addr_min: u32,
    pub search_addr_max: u32,
    /// Address-search chain scope.
    pub search_chain: CliSearchChain,
    /// `--allow-search-time`: DEPRECATED and ignored (no time ceiling since
    /// v0.99.0). Retained so existing callers compile.
    pub accept_search_time: Option<String>,
    /// The network the recomposed wallet is on.
    pub network: CliNetwork,
    /// Whether `--network` was given, and `--allow-coin-type-mismatch`: the
    /// network rule over the template's declared paths reads both.
    pub network_given: bool,
    pub accept_coin_type: bool,
    /// SPEC §5 — may a below-threshold `--expect-wallet-id` ENUMERATE instead of
    /// refusing? `restore` passes `true`; `verify-bundle` passes `false`.
    ///
    /// This is a FIELD rather than an inherited default on purpose. Both
    /// surfaces drive the same engine, and a verifier must never report PASS on
    /// a list of candidate wallets — "these 6 wallets are consistent with what
    /// you engraved" is not verification. `MultisigCompletionCtx` has no
    /// `Default` and both construction sites are exhaustive struct literals, so
    /// adding this made the compiler force each caller to choose rather than
    /// letting `verify-bundle` inherit enumeration silently.
    pub allow_enumerate: bool,
    /// `--recalibrate-threads`: ignore the recorded thread count, measure this
    /// machine, and overwrite `[search]` in `~/.mnemonic/mt.conf`.
    pub recalibrate_threads: bool,
    /// Whether the wallet that the key cards name counts. `restore` passes
    /// `true` and says the verdict itself (`tie_verdict`); it is also the search
    /// target of a run without another. `verify-bundle` passes `false`: its row
    /// `mk1_wallet_tie` compares the cards of the bundle.
    pub use_wallet_ties: bool,
    /// `--accept-tie-mismatch`.
    pub accept_tie_mismatch: bool,
}

impl MultisigCompletionCtx<'_> {
    /// The options beside the passphrase that give the own key: the account or
    /// path, where the card (`declared`) leaves it open or the flag chose one of
    /// the card's paths, and the seed.
    pub(crate) fn own_key_options(&self, declared: Option<&[DerivationPath]>) -> Vec<&'static str> {
        let (flag, typed) = if self.explicit_own_origin.is_some() {
            ("--origin", true)
        } else if self.own_account_max.is_some() {
            ("--own-account-max", true)
        } else {
            ("--account", self.accounts_typed)
        };
        let in_doubt = declared.is_none_or(|paths| {
            paths.iter().any(|p| p.is_empty()) || typed && distinct_paths(paths).len() > 1
        });
        in_doubt
            .then_some(flag)
            .into_iter()
            .chain(["the seed"])
            .collect()
    }

    /// What else than a card of another wallet a mismatch can come from.
    fn causes(&self, declared: Option<&[DerivationPath]>, last: &str) -> String {
        let options = self.own_key_options(declared);
        cause::sentence(Passphrase::of(self.passphrase), &options, last)
    }

    /// The same as a line of its own.
    fn cause_note(&self, declared: Option<&[DerivationPath]>, last: &str) -> String {
        let options = self.own_key_options(declared);
        cause::note(Passphrase::of(self.passphrase), &options, last)
    }
}

/// #28 phase 2 — the resolved output of [`complete_multisig_template`]: the
/// freshly-built, fully-keyed completed descriptor + the supplied pool + the
/// resolved slot→pool assignment. The caller (restore: emit; verify-bundle:
/// bind + recompose + report) consumes these.
pub(crate) struct MultisigCompletionOutcome {
    /// The completed, fully-keyed `md_codec::Descriptor` (the C1-fresh build).
    pub completed: md_codec::Descriptor,
    /// The supplied candidate pool (own keys + cosigners), pre-search order.
    pub pool: Vec<CandidateKey>,
    /// `assignment[i]` = the `pool` index placed at slot `@i`.
    pub assignment: Vec<usize>,
    /// WHICH completion mode produced this. SPEC §3.4a(a): `uniqueness_proven`
    /// is meaningful ONLY for an id search, and the emitter is shared by all
    /// three modes through a single call site — without a discriminant on the
    /// outcome it cannot tell them apart, and the naive implementation stamps a
    /// uniqueness claim on the one mode that proves nothing.
    pub mode: CompletionMode,
}

impl MultisigCompletionOutcome {
    /// The slot whose key this seed derives at that slot's path, if any: how a
    /// supplied `--ms1` card is checked against the completed wallet.
    pub(crate) fn slot_held_by(
        &self,
        entropy: &[u8],
        passphrase: &str,
        language: bip39::Language,
        network: CliNetwork,
    ) -> Result<Option<usize>, ToolkitError> {
        for (slot, &index) in self.assignment.iter().enumerate() {
            let key = &self.pool[index];
            let derived = crate::derive_slot::derive_bip32_from_entropy_at_path(
                entropy,
                passphrase,
                language,
                network,
                &key.origin,
            )?;
            if crate::synthesize::xpub_to_65(&derived.account_xpub) == key.key.key {
                return Ok(Some(slot));
            }
        }
        Ok(None)
    }
}

/// SPEC §3.5 — cap the rendered list. A realized space is a handful of
/// cosigners; 64 is generous, and the cap bounds a hostile or garbage input.
pub(crate) const LIST_CAP: usize = 64;

/// One row of an enumerate listing (SPEC §3.3). Deliberately carries NO
/// descriptor: a candidate must not be importable, which is the executable form
/// of §4's "the list reconstructs nothing".
pub(crate) struct CandidateRow {
    pub wallet_policy_id: String,
    /// `(slot, fingerprint)` pairs — what goes where.
    pub assignment: Vec<(usize, String)>,
    pub first_address: String,
}

/// The result of an enumerate search (SPEC §3.3/§3.4a).
pub(crate) struct CandidateList {
    pub rows: Vec<CandidateRow>,
    /// The TRUE total, which may exceed `rows.len()` when the §3.5 cap
    /// truncated. A consumer that cannot tell truncation from completeness
    /// concludes "not among my keys" for a wallet that was #65.
    pub match_count: usize,
    pub truncated: bool,
    pub prefix_hex: String,
    pub prefix_bytes: usize,
    pub required_bytes: usize,
    pub realized_space: u128,
    pub realized_space_kind: &'static str,
    /// True only when every row is the SAME wallet under a different labelling —
    /// an order-independent shape searched over FULL permutations. NOT true on
    /// the subset paths, where rows differ by key SET and are genuinely
    /// different wallets (SPEC §3.3; adversarial lens A3).
    pub order_independent: bool,
}

/// What a completion produced: one wallet, or a list of candidates. An ENUM so
/// the two are not simultaneously representable — a `Vec` beside `completed`
/// would let a caller emit a descriptor for a list, which is exactly what §4's
/// funds-safety argument forbids.
pub(crate) enum MultisigCompletion {
    Completed(MultisigCompletionOutcome),
    Listed(CandidateList),
}

/// How a multisig template completion was resolved. Carried on the outcome so
/// the shared emitter can say only what the mode actually supports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CompletionMode {
    /// `--expect-wallet-id`. `uniqueness_proven` is true only when the supplied
    /// prefix met the strength floor for the realized space: at or above it a
    /// second match is ruled out by the sizing, below it the operator was given
    /// the §3.8 warning instead.
    IdSearch {
        prefix_bytes: usize,
        required_bytes: usize,
    },
    /// `--search-address`. A full-scriptPubKey match is collision-free, but it
    /// is not a prefix claim, so no `uniqueness_proven` key is emitted.
    AddressSearch,
    /// Explicit `--cosigner @N=` placement. Proves a MATCH when an id was
    /// supplied (it is verified since v0.98.1) but never uniqueness over a
    /// space, because no space was searched.
    Explicit,
    /// Neither a target nor places: the orders in which the keys fit were tried,
    /// and the wallet is the one that a key card names, or the only one.
    WalletTie,
}

impl CompletionMode {
    /// SPEC §3.4a(a). `None` means the key is ABSENT from the envelope, and a
    /// consumer must never read absence as `true`.
    pub(crate) fn uniqueness_proven(&self) -> Option<bool> {
        match self {
            CompletionMode::IdSearch {
                prefix_bytes,
                required_bytes,
            } => Some(prefix_bytes >= required_bytes),
            CompletionMode::AddressSearch
            | CompletionMode::Explicit
            | CompletionMode::WalletTie => None,
        }
    }
}

impl MultisigCompletionOutcome {
    /// The slot whose pool entry is the operator's own key (for the annotation).
    pub(crate) fn own_position(&self) -> Option<usize> {
        self.assignment.iter().position(|&pi| self.pool[pi].is_own)
    }
}

/// Derive the watch-only scriptPubKey at `(chain, index)` from a parsed
/// multipath descriptor. Splits the `<0;1>` multipath, selects the `chain`
/// branch (0 = receive, 1 = change), derives at `index`, and returns the
/// scriptPubKey bytes. Used by the address-search evaluator.
fn script_pubkey_at(
    desc: &MsDescriptor<DescriptorPublicKey>,
    chain: u32,
    index: u32,
) -> Result<Vec<u8>, ToolkitError> {
    Ok(definite_at(desc, chain, index)?.script_pubkey().to_bytes())
}

/// The descriptor of the one address at `(chain, index)`.
fn definite_at(
    desc: &MsDescriptor<DescriptorPublicKey>,
    chain: u32,
    index: u32,
) -> Result<MsDescriptor<miniscript::descriptor::DefiniteDescriptorKey>, ToolkitError> {
    let branch = if desc.is_multipath() {
        let parts = desc
            .clone()
            .into_single_descriptors()
            .map_err(|e| bad(format!("address-search: multipath split failed: {e}")))?;
        parts
            .get(chain as usize)
            .cloned()
            .ok_or_else(|| bad(format!("address-search: no chain branch {chain}")))?
    } else if chain == 0 {
        desc.clone()
    } else {
        // A non-multipath descriptor has only the one (receive) branch.
        return Err(bad("address-search: descriptor has no change branch"));
    };
    if branch.has_wildcard() {
        branch
            .derive_at_index(index)
            .map_err(|e| bad(format!("address-search: derive_at_index({index}): {e}")))
    } else {
        MsDescriptor::<miniscript::descriptor::DefiniteDescriptorKey>::try_from(branch)
            .map_err(|e| bad(format!("address-search: definite-key: {e}")))
    }
}

/// Whether a multisig sorts its keys, and the order of [`whole_multi`].
type WholeMulti = (bool, Vec<usize>);

/// The multisig that `ms` is as a whole, if it is one: whether it sorts its keys,
/// and the order that `sortedmulti` gives them (BIP-67, by x-only key in taproot),
/// as places in the descriptor. A `multi` inside a larger script is none: there is
/// no `sortedmulti` to take for it.
fn whole_multi<Ctx: miniscript::ScriptContext>(
    ms: &miniscript::Miniscript<bitcoin::PublicKey, Ctx>,
) -> Option<WholeMulti> {
    use miniscript::Terminal;
    let (sorted, taproot) = match ms.node {
        Terminal::Multi(_) => (false, false),
        Terminal::SortedMulti(_) => (true, false),
        Terminal::MultiA(_) => (false, true),
        Terminal::SortedMultiA(_) => (true, true),
        _ => return None,
    };
    let keys: Vec<Vec<u8>> = ms
        .iter_pk()
        .map(|k| match taproot {
            true => k.inner.x_only_public_key().0.serialize().to_vec(),
            false => k.to_bytes(),
        })
        .collect();
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by(|a, b| keys[*a].cmp(&keys[*b]));
    Some((sorted, order))
}

/// [`whole_multi`] of the script at `(chain, index)`, or of each leaf in taproot.
fn whole_multis_at(
    desc: &MsDescriptor<DescriptorPublicKey>,
    chain: u32,
    index: u32,
) -> Result<Vec<Option<WholeMulti>>, ToolkitError> {
    use miniscript::descriptor::ShInner;
    let derived =
        definite_at(desc, chain, index)?.derived_descriptor(&Secp256k1::verification_only());
    Ok(match &derived {
        MsDescriptor::Wsh(wsh) => vec![whole_multi(wsh.as_inner())],
        MsDescriptor::Sh(sh) => match sh.as_inner() {
            ShInner::Wsh(wsh) => vec![whole_multi(wsh.as_inner())],
            ShInner::Ms(ms) => vec![whole_multi(ms)],
            ShInner::Wpkh(_) => vec![],
        },
        MsDescriptor::Tr(tr) => tr.leaves().map(|l| whole_multi(l.miniscript())).collect(),
        _ => vec![],
    })
}

/// The line that shows the address of [`address_apart_from_twin`].
pub(crate) fn apart_note(index: u32, address: &str) -> String {
    let ask = match index {
        0 | 1 => "compare against your wallet software before trusting.",
        _ => {
            "compare this one against your wallet software before trusting: the addresses \
             before it do not tell the two wallets apart."
        }
    };
    format!("note: address {index} (chain 0, index {index}) is {address} — {ask}")
}

/// The twin of a wallet that was found by its address: `sortedmulti` of the same
/// keys for a `multi`, and `multi` in one order for a `sortedmulti`. Both have
/// the address given. `Some`: there is one, and this is the first receive address
/// (place and text) that the two do not share.
pub(crate) fn address_apart_from_twin(
    descriptor: &str,
    ctx: &MultisigCompletionCtx,
) -> Result<Option<(u32, String)>, ToolkitError> {
    let network = ctx.network;
    let Some(given) = ctx.search_address.as_deref() else {
        return Ok(None);
    };
    let target = address_to_script_pubkey(given, network)?;
    let desc = MsDescriptor::<DescriptorPublicKey>::from_str(descriptor)
        .map_err(|e| bad(format!("completed descriptor parse: {e}")))?;
    let chains: &[u32] = match ctx.search_chain {
        CliSearchChain::Receive => &[0],
        CliSearchChain::Change => &[1],
        CliSearchChain::Both => &[0, 1],
    };
    let mut there = vec![];
    'search: for index in ctx.search_addr_min..ctx.search_addr_max {
        for &chain in chains {
            // A wallet of bare `/*` keys has no change address: no match, as in the search.
            if script_pubkey_at(&desc, chain, index).is_ok_and(|script| script == target) {
                there = whole_multis_at(&desc, chain, index)?;
                break 'search;
            }
        }
    }
    // A `multi` whose keys are not in sorted order there shares it with no other. Of one
    // key both kinds are the same script everywhere, so it never tells anything apart.
    let twins: Vec<(usize, Vec<usize>)> = there
        .into_iter()
        .enumerate()
        .filter_map(|(leaf, multi)| multi.map(|(sorted, order)| (leaf, sorted, order)))
        .filter(|(_, sorted, order)| order.len() > 1 && (*sorted || order.is_sorted()))
        .map(|(leaf, _, order)| (leaf, order))
        .collect();
    if twins.is_empty() {
        return Ok(None);
    }
    for index in 0..1000 {
        let here = whole_multis_at(&desc, 0, index)?;
        let apart = |(leaf, order): &(usize, Vec<usize>)| {
            here[*leaf].as_ref().is_some_and(|(_, now)| now != order)
        };
        if twins.iter().all(apart) {
            let address = definite_at(&desc, 0, index)?
                .address(network.to_bitcoin_network())
                .map_err(|e| bad(format!("address at index {index}: {e}")))?;
            return Ok(Some((index, address.to_string())));
        }
    }
    Ok(None)
}

/// The family template of a cosigner origin path with the ACCOUNT component
/// blanked: i.e. the path with component index 2 (the BIP-44/48/84/87 account)
/// replaced by the own `account`. For `m/87'/0'/3'` (BIP-87) → `m/87'/0'/A'`;
/// for `m/48'/0'/3'/2'` (BIP-48) → `m/48'/0'/A'/2'`. Returns `None` when the
/// path is too shallow to carry an account component (the caller falls back to
/// `canonical_origin(tree)`).
fn own_origin_from_family(family: &DerivationPath, account: u32) -> Option<DerivationPath> {
    let mut comps: Vec<ChildNumber> = family.into_iter().copied().collect();
    // The account is the 3rd path component (index 2) in every supported
    // family (BIP-44/49/84/86 single-sig and BIP-48/87 multisig).
    if comps.len() < 3 {
        return None;
    }
    comps[2] = ChildNumber::from_hardened_idx(account).ok()?;
    Some(DerivationPath::from(comps))
}

/// #28 phase 2 — the resolved `--from` seed for a multisig-template completion:
/// the (pinned) entropy + the BIP-39 passphrase + the wordlist language. The
/// mlock pins live for the lifetime of this struct (held by the caller).
pub(crate) struct TemplateSeed {
    pub entropy: zeroize::Zeroizing<Vec<u8>>,
    // cycle-14 (L22): the resolved BIP-39 passphrase scrubs on drop.
    pub passphrase: zeroize::Zeroizing<String>,
    pub derive_language: bip39::Language,
    _pin: Option<mnemonic_toolkit::mlock::PinnedPageRange>,
    _pin_pp: Option<mnemonic_toolkit::mlock::PinnedPageRange>,
}

/// #28 phase 2 — resolve a `--from` seed string (+ passphrase) for a multisig-
/// template completion, SHARED by `restore` + `verify-bundle` so the two
/// surfaces resolve the seed (argv-leak advisories, stdin-coexist gate, `@env:`
/// / stdin handling, the seed-source node gate) byte-for-byte identically. A
/// missing `--from` returns `no_from` (the surface's own floor-1(i) message
/// naming `--from`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_template_completion_seed<E: Write>(
    verb: &str,
    from_raw: Option<&str>,
    no_from: ToolkitError,
    passphrase: crate::passphrase_input::PassphraseArg<'_>,
    language: Option<CliLanguage>,
    stdin: &mut dyn Read,
    stderr: &mut E,
) -> Result<TemplateSeed, ToolkitError> {
    let from_raw = from_raw.ok_or(no_from)?;
    let from = parse_from_input(from_raw).map_err(bad)?;
    let from_uses_stdin = from.value == "-";
    if !matches!(
        from.node,
        NodeType::Ms1 | NodeType::Phrase | NodeType::Entropy | NodeType::Seedqr
    ) {
        return Err(bad(format!(
            "--from {} is not a seed source for {verb} (use ms1/phrase/entropy/seedqr)",
            from.node.as_str()
        )));
    }
    refuse_entropy_language(from.node, language)?;
    // F-687: `--passphrase -` reads stdin exactly as `--passphrase-stdin`.
    if passphrase.reads_stdin() && from_uses_stdin {
        return Err(usage(format!(
            "{} cannot coexist with --from <node>=- (a single stdin cannot serve both)",
            passphrase.stdin_spelling()
        )));
    }

    // argv-leak advisories (mirror the single-sig template path).
    if !from_uses_stdin && !crate::env_sentinel::is_private_ref(&from.value) {
        let node = from_raw.split('=').next().unwrap_or("");
        crate::secret_advisory::secret_in_argv_warning(
            stderr,
            &format!("--from {node}="),
            &format!("--from {node}=-"),
        );
    }
    passphrase.emit_argv_note(stderr);

    // --- Resolve the seed entropy --------------------------------------------
    // `stdin` is `&mut dyn Read` (unsized); reborrow as `&mut (&mut dyn Read)`
    // so the generic `<R: Read>` stdin helpers monomorphize over the sized
    // reference type.
    // cycle-14 (L22): wrap in Zeroizing (handler-scope scrub).
    // F-687: the one `--passphrase` rule (`-` = stdin, `@env:VAR` = env).
    let passphrase: zeroize::Zeroizing<String> =
        passphrase.resolve_or_empty(&mut &mut *stdin, stderr)?;
    let from_value: zeroize::Zeroizing<String> = if from_uses_stdin {
        crate::passphrase_input::read_seed_input(stdin)?
    } else {
        zeroize::Zeroizing::new(crate::env_sentinel::resolve_env_var_sentinel(
            &from.value,
            "--from",
        )?)
    };
    let (entropy, derive_language) = resolve_seed_entropy(&from.node, &from_value, language)?;
    let pin = Some(mnemonic_toolkit::mlock::pin_pages_for(&entropy[..]));
    let pin_pp = (!passphrase.is_empty())
        .then(|| mnemonic_toolkit::mlock::pin_pages_for(passphrase.as_bytes()));
    Ok(TemplateSeed {
        entropy,
        passphrase,
        derive_language,
        _pin: pin,
        _pin_pp: pin_pp,
    })
}

/// `mnemonic restore --md1 <keyless CANONICAL MULTISIG template>` — complete a
/// concrete watch-only multisig wallet from `--from` (own seed) + `--cosigner`
/// (external mk1/xpub) via the permutation-search engine. The R0-heavy
/// funds-safety core; see the section banner above.
fn run_multisig_template_completion<R: Read, W: Write, E: Write>(
    d: &md_codec::Descriptor,
    args: &RestoreArgs,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    check_template_scheme(d, args.template)?;
    if args.format.is_some() {
        return Err(ToolkitError::ModeInputViolation {
            mode: "restore",
            flag: "--format",
            message: "--format is not supported when completing a keyless multisig template md1; \
                      run without --format to print the completed descriptor",
        });
    }
    if args.expect_xpub.is_some() {
        return Err(ToolkitError::ModeViolation {
            mode: "restore",
            flag: "--expect-xpub",
            message: "--expect-xpub is single-sig only; multisig cross-check uses --from / --cosigner @N=",
        });
    }
    refuse_unread_flags(
        &[("--expect-fingerprint", args.expect_fingerprint.is_some())],
        "multisig",
        "check this wallet with --expect-wallet-id or --search-address",
    )?;
    refuse_unread_flags(
        &[(
            "--allow-mismatch",
            args.allow_mismatch && card_fingerprints(d).iter().all(Option::is_none),
        )],
        "multisig",
        "it declares no fingerprint, so there is no reference a mismatch could override",
    )?;
    let network = args.network.unwrap_or(CliNetwork::Mainnet);

    // (The `--own-account-max` I-1 gate now lives in the SHARED
    // `complete_multisig_template` core, so both restore + verify-bundle refuse
    // it uniformly.)

    // The network rule (Spec B unit 2): each `--cosigner` key against the run
    // and its own origin coin; the template itself names no network and the
    // seed is typed now (N6), so nothing else is a source.
    // The explicit own-origin override (#28 phase-1 `--origin`, reused).
    let explicit_own_origin = one_key_origin(args, OneKeyOrigin::MultisigTemplate)?;
    let mut sources = template_cosigner_sources(&args.cosigner);
    sources.extend(origin_expect_sources(args, explicit_own_origin.as_ref()));
    // Spec B unit 8b: a `--search-address` of another network than the run
    // is TX-H3 (it replaces the address's `require_network` refusal).
    if let Some(a) = args.search_address.as_deref() {
        if let Some(net) = crate::network_rule::AddrNet::of_address(a.trim()) {
            sources.push(crate::network_rule::Source::Address {
                who: "--search-address".into(),
                address: a.trim().to_string(),
                net,
            });
        }
    }
    network_check(args, sources, args.cosigner.is_empty(), stderr)?;

    // --- Floor 1(i): `--from` is REQUIRED + resolve the seed entropy ----------
    // Factored into the SHARED helper so verify-bundle's multisig-template path
    // resolves the seed identically (same argv advisories, stdin coexist gate,
    // `@env:`/stdin handling).
    let no_from = ToolkitError::ModeInputViolation {
        mode: "restore",
        flag: "--md1",
        message: "restore of a keyless MULTISIG TEMPLATE md1 requires --from <seed> \
                  (the template carries no keys; the seed derives your cosigner key, and \
                  --cosigner <mk1> supplies the others). Supply \
                  --from ms1=…/phrase=…/entropy=…/seedqr=…",
    };
    let seed = resolve_template_completion_seed(
        "restore",
        args.from.as_deref(),
        no_from,
        crate::passphrase_input::PassphraseArg::AsWritten {
            value: args.passphrase.as_deref(),
            stdin_flag: args.passphrase_stdin,
            exact: args.passphrase_exact,
        },
        args.language,
        stdin,
        stderr,
    )?;

    // --- Build the NEUTRAL completion ctx + run the SHARED engine ------------
    // Everything funds-safety-critical (cosigner parse → per-slot origin BUILD →
    // floors → mode → search → fresh-descriptor build) lives in
    // `complete_multisig_template`, shared byte-for-byte with `verify-bundle`.
    let ctx = MultisigCompletionCtx {
        allow_mismatch: args.allow_mismatch,
        network_given: args.network.is_some(),
        accept_coin_type: args.accept_coin_type_mismatch,
        entropy: &seed.entropy,
        passphrase: &seed.passphrase,
        derive_language: seed.derive_language,
        own_accounts: args.account.clone(),
        accounts_typed: args.account_given,
        explicit_own_origin,
        cosigner_specs: &args.cosigner,
        own_account_max: args.own_account_max,
        search_cosigner_subset: args.search_cosigner_subset,
        expect_wallet_id: args.expect_wallet_id.clone(),
        search_address: args.search_address.clone(),
        search_addr_min: args.search_addr_min,
        search_addr_max: args.search_addr_max,
        search_chain: args.search_chain,
        accept_search_time: args.accept_search_time.clone(),
        network,
        // restore MAY enumerate (SPEC §2) — this is the feature.
        allow_enumerate: true,
        recalibrate_threads: args.recalibrate_threads,
        use_wallet_ties: true,
        accept_tie_mismatch: args.accept_tie_mismatch,
    };
    match complete_multisig_template(d, &ctx, stderr)? {
        MultisigCompletion::Completed(outcome) => {
            for (slot, fp) in card_fingerprints(d).iter().enumerate() {
                if fp.is_some() && outcome.pool[outcome.assignment[slot]].header.is_some() {
                    writeln!(stderr, "warning: the md1 master fingerprint for @{slot} was not checked. A bare xpub does not supply it.").map_err(ToolkitError::Io)?;
                }
            }
            let (compared, checks) = tie_verdict(d, &ctx, &outcome, args, network, stderr)?;
            let used = card_fingerprints(&outcome.completed);
            let other = card_fingerprints(d)
                .iter()
                .zip(used)
                .any(|(card, key)| card.is_some() && key.is_some() && *card != key);
            let overridden = args.allow_mismatch && other;
            let status = match (overridden, compared) {
                (true, _) => "overridden",
                (false, true) => "verified",
                (false, false) => "unverified",
            };
            let verification = json!({ "status": status, "checks": checks });
            let code =
                emit_completed_multisig(&outcome, &verification, args, network, stdout, stderr)?;
            if overridden {
                writeln!(
                    stderr,
                    "✗ MISMATCH (overridden): a key of this wallet does not have the master \
                     fingerprint --md1 declares for its slot; do not use these descriptors."
                )
                .map_err(ToolkitError::Io)?;
            }
            Ok(code)
        }
        MultisigCompletion::Listed(list) => {
            emit_candidate_list(&list, args, network, stdout, stderr)
        }
    }
}

/// SPEC §3.4a(c)/(d) — the `--json` envelope for an enumerate listing.
///
/// Extracted as a pure function so the two contracts that matter can be tested
/// without a wallet fixture: there is NO `wallets` key and no per-candidate
/// `descriptor` (a candidate must not be importable), and truncation is visible
/// with the TRUE total rather than the truncated length.
pub(crate) fn candidate_list_envelope(
    list: &CandidateList,
    network: CliNetwork,
) -> serde_json::Value {
    json!({
        "network": network.human_name(),
        "completed_from": "multisig-template-md1",
        "prefix_hex": list.prefix_hex,
        "prefix_bytes": list.prefix_bytes,
        "required_bytes": list.required_bytes,
        // u128 does not round-trip through JSON numbers; a string keeps it exact.
        "realized_space": list.realized_space.to_string(),
        "realized_space_kind": list.realized_space_kind,
        "match_count": list.match_count,
        "truncated": list.truncated,
        "order_independent": list.order_independent,
        "candidates": list.rows.iter().map(|r| json!({
            "wallet_policy_id": r.wallet_policy_id,
            "assignment": r.assignment.iter().map(|(slot, fp)| json!({
                "slot": slot,
                "fingerprint": fp,
            })).collect::<Vec<_>>(),
            "first_address": r.first_address,
        })).collect::<Vec<_>>(),
    })
}

/// SPEC §3.3/§3.4a — render an enumerate listing.
///
/// The invariant this function exists to hold: it emits NO descriptor, and under
/// `--json` it emits `candidates` and NEVER `wallets`. Reusing `wallets` would
/// make `.wallets[0].descriptor` silently become candidate #1 for every script
/// already reading it; a consumer that has never heard of `candidates` gets a
/// missing key and fails loudly, which is the desired behaviour.
fn emit_candidate_list<W: Write, E: Write>(
    list: &CandidateList,
    args: &RestoreArgs,
    network: CliNetwork,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    let mut body = String::new();
    if args.json {
        let envelope = candidate_list_envelope(list, network);
        body.push_str(
            &serde_json::to_string(&envelope)
                .map_err(|e| internal(format!("json serialization: {e}")))?,
        );
        body.push('\n');
    } else {
        for (i, r) in list.rows.iter().enumerate() {
            body.push_str(&format!("  [{}] wallet-id {}\n", i + 1, r.wallet_policy_id));
            let asg = r
                .assignment
                .iter()
                .map(|(slot, fp)| format!("@{slot}={fp}"))
                .collect::<Vec<_>>()
                .join(" ");
            body.push_str(&format!("      {asg}\n"));
            body.push_str(&format!("      first recv {}\n", r.first_address));
        }
        if list.truncated {
            body.push_str(&format!(
                "  … and {} more; supply more id\n",
                list.match_count - list.rows.len()
            ));
        }
    }
    write_document(&args.output, &body, stdout)?;

    // The annotation and the summary go to stderr: stdout carries what a script
    // consumes, stderr what a human reads.
    if list.order_independent {
        let _ = writeln!(
            stderr,
            "note: this is an ORDER-INDEPENDENT (sortedmulti) template — every row below is \
             the SAME wallet under a different labelling, with identical addresses and \
             identical spending."
        );
    }
    let _ = writeln!(
        stderr,
        "{} assignments match prefix {} (of {} {} in the realized space); none reconstructed \
         — supply more id, or re-run with --search-address instead.",
        list.match_count, list.prefix_hex, list.realized_space, list.realized_space_kind
    );
    Ok(0)
}

/// Where a one-key `--origin` is read (Brian's principle of 2026-11-29,
/// permissive input): single-sig restore (no `--md1`), a keyless single-sig
/// template md1, or a keyless multisig template md1 (your key's origin).
#[derive(Clone, Copy, PartialEq, Eq)]
enum OneKeyOrigin {
    SingleSig,
    SingleSigTemplate,
    MultisigTemplate,
}

/// The one path `--origin` gives where it names one key: `m/...` (or a bare
/// path); `@0=m/...` for a one-key wallet, whose key is `@0`; the same path
/// given more than once is that path. Every refusal exits 2 (Brian's ruling
/// of 2026-11-26 17:33Z) and names the form to give.
fn one_key_origin(
    args: &RestoreArgs,
    at: OneKeyOrigin,
) -> Result<Option<DerivationPath>, ToolkitError> {
    let malformed = |message: String| ToolkitError::SlotInputViolation {
        kind: "malformed-origin",
        message,
    };
    let origin_flag = restore_flag("origin");
    let mut got: Option<(DerivationPath, &str)> = None;
    for v in &args.origin {
        let path_text = match v.strip_prefix('@') {
            Some(rest) => {
                let (n, p) = rest.split_once('=').ok_or_else(|| {
                    malformed(format!("{origin_flag} `{v}`: expected @N=m/... or m/..."))
                })?;
                let n: u8 = n
                    .parse()
                    .map_err(|_| malformed(format!("{origin_flag} `{v}`: `@{n}` is not @N")))?;
                if at == OneKeyOrigin::MultisigTemplate {
                    return Err(malformed(format!(
                        "{origin_flag} `{v}`: a keyless multisig template md1 takes your \
                         key's path without @N= (the search places your key); give \
                         {origin_flag} m/<path>"
                    )));
                }
                if n != 0 {
                    return Err(malformed(format!(
                        "{origin_flag} `{v}`: a single-sig wallet has one key, @0; give \
                         {origin_flag} m/<path> (or @0=m/<path>)"
                    )));
                }
                p
            }
            None => v.as_str(),
        };
        // Review fable N4: an empty value (an unset shell variable) is not m.
        if path_text.trim().is_empty() {
            return Err(malformed(format!(
                "{origin_flag} `{v}`: the path is empty; state m for the master node, or \
                 m/<path>"
            )));
        }
        let path = parse_origin_text(path_text)
            .map_err(|e| malformed(format!("{origin_flag} `{v}`: {e}")))?;
        match &got {
            None => got = Some((path, v.as_str())),
            Some((first, _)) if *first == path => {}
            Some((_, first)) => {
                let whose = if at == OneKeyOrigin::MultisigTemplate {
                    "your key"
                } else {
                    "the wallet's one key"
                };
                return Err(ToolkitError::SlotInputViolation {
                    kind: "conflict",
                    message: format!(
                        "{origin_flag} `{first}` and `{v}` name different paths for {whose}; \
                         give {origin_flag} once (run restore once per path to compare them)"
                    ),
                });
            }
        }
    }
    Ok(got.map(|(p, _)| p))
}

/// An `--origin` path: `m`, `m/<path>` or a bare `<path>`. Exactly one `m`
/// prefix is taken (review rulings2 final N-2): `mm` or `m/m/84'/...` is a
/// typo, refused rather than read as `m` or as the path after it.
pub(super) fn parse_origin_text(s: &str) -> Result<DerivationPath, String> {
    if s == "m" || s == "m/" {
        return Ok(DerivationPath::master());
    }
    let rest = s.strip_prefix("m/").unwrap_or(s);
    if rest.split('/').any(|c| c.starts_with('m')) {
        return Err("m may appear only once, at the start (m or m/<path>)".to_string());
    }
    DerivationPath::from_str(rest).map_err(|e| {
        format!(
            "{e}; give each step as a number, hardened with ' or h when needed (e.g. m/84'/0'/0')"
        )
    })
}

/// The paths a keyless multisig/general template declares, slot by slot
/// (`None` when the card carries none). A slot with no path is an empty entry.
pub(crate) fn declared_paths(
    d: &md_codec::Descriptor,
) -> Result<Option<Vec<DerivationPath>>, ToolkitError> {
    let paths = md_codec::canonicalize::expand_per_at_n(d)
        .map_err(ToolkitError::from)?
        .iter()
        .map(|e| origin_path_to_derivation_path(&e.origin_path))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(paths.iter().any(|p| !p.is_empty()).then_some(paths))
}

/// The distinct non-empty declared paths, in slot order.
fn distinct_paths(declared: &[DerivationPath]) -> Vec<DerivationPath> {
    let mut out: Vec<DerivationPath> = Vec::new();
    for p in declared {
        if !p.is_empty() && !out.contains(p) {
            out.push(p.clone());
        }
    }
    out
}

/// The network rule for the paths a template md1 declares. `restore` and
/// `verify-bundle` read them through this one check.
pub(crate) fn check_declared_coin_types<E: Write>(
    d: &md_codec::Descriptor,
    network: CliNetwork,
    network_given: bool,
    accept_coin_type: bool,
    stderr: &mut E,
) -> Result<(), ToolkitError> {
    use crate::network_rule::{key_coin, Input, PathWho, RunNet, Source, Thing, Who};
    let Some(paths) = declared_paths(d)? else {
        return Ok(());
    };
    let sources: Vec<Source> = paths
        .iter()
        .enumerate()
        .filter_map(|(i, p)| key_coin(PathWho::Named(Who::key(i)), p).map(Source::Coin))
        .collect();
    if sources.is_empty() {
        return Ok(());
    }
    let mut input = Input::new(RunNet::new(network, network_given), sources, Thing::Card);
    input.seed_only = true;
    input.accept_coin_type = accept_coin_type;
    crate::network_rule::enforce(&input, stderr)
}

/// The `--scheme` a template card is, if it is one of the named types.
fn template_of_card(d: &md_codec::Descriptor) -> Option<CliTemplate> {
    use md_codec::tree::{Body, InternalKey};
    use md_codec::Tag;
    if let Some(t) = crate::synthesize::cli_template_from_tree(&d.tree)
        .or_else(|| plain_template_from_tree(&d.tree, &d.use_site_path))
    {
        return Some(t);
    }
    let Body::Tr {
        internal_key: InternalKey::NumsPoint,
        tree: Some(leaf),
    } = &d.tree.body
    else {
        return None;
    };
    match leaf.tag {
        Tag::MultiA => Some(CliTemplate::TrMultiA),
        Tag::SortedMultiA => Some(CliTemplate::TrSortedMultiA),
        _ => None,
    }
}

/// The refusal of a `--scheme` that is not the card's type (`None`: a general
/// policy, which no `--scheme` names).
pub(crate) fn check_template_scheme(
    d: &md_codec::Descriptor,
    named: Option<CliTemplate>,
) -> Result<(), ToolkitError> {
    let Some(named) = named else {
        return Ok(());
    };
    let what = match d.is_wallet_policy() {
        true => "card",
        false => "template",
    };
    match template_of_card(d) {
        Some(card) if card == named => Ok(()),
        card => Err(bad(format!(
            "--md1 is a {card} {what}, and --scheme names {named}. Restore does not mix them: \
             drop --scheme to restore the card's type, or check that this is the right card. Keep the cards.",
            card = card.map_or("general policy", |c| c.human_name()),
            named = named.human_name()
        ))),
    }
}

/// Refuse the first of `given` that is set: a flag a template route does not
/// read is never accepted.
pub(crate) fn refuse_unread_flags(
    given: &[(&str, bool)],
    kind: &str,
    why: &str,
) -> Result<(), ToolkitError> {
    match given.iter().find(|(_, set)| *set) {
        Some((flag, _)) => Err(usage(format!(
            "{flag} does not apply to a {kind} template md1: {why}; drop {flag}."
        ))),
        None => Ok(()),
    }
}

/// Before the refusal of a slot without a key: two tied cards that have no wallet
/// in common (SPEC_mk1_optional_wallet_tie 5.4, N1).
fn note_different_wallets<'a, E: Write>(
    ctx: &MultisigCompletionCtx,
    keys: impl Iterator<Item = &'a CandidateKey>,
    stderr: &mut E,
) -> Result<(), ToolkitError> {
    let cards: Vec<&NamedCard> = keys.filter_map(|k| k.card.as_ref()).collect();
    match wallet_tie::different_wallets_note(&cards).filter(|_| ctx.use_wallet_ties) {
        Some(note) => writeln!(stderr, "{note}").map_err(ToolkitError::Io),
        None => Ok(()),
    }
}

/// Explicit `@N=` assignment leaves exactly one slot, for the own key.
fn assign_all_but_own() -> ToolkitError {
    ToolkitError::ModeInputViolation {
        mode: "restore",
        flag: "--cosigner",
        message: "explicit --cosigner @N= mode requires assigning every slot but the own \
                  one: assign N-1 cosigners with @N= and let --from fill the remaining slot.",
    }
}

/// `--threshold` beside a template that is a named multisig type must be the
/// card's; a general policy has no single threshold to compare.
pub(crate) fn check_template_threshold(
    d: &md_codec::Descriptor,
    named: Option<u8>,
) -> Result<(), ToolkitError> {
    fn k_of(node: &md_codec::tree::Node) -> Option<u8> {
        use md_codec::tree::Body;
        match &node.body {
            Body::MultiKeys { k, .. } | Body::Variable { k, .. } => Some(*k),
            Body::Children(children) => children.iter().find_map(k_of),
            Body::Tr { tree, .. } => tree.as_deref().and_then(k_of),
            _ => None,
        }
    }
    let Some(named) = named else {
        return Ok(());
    };
    let card = template_of_card(d).and_then(|_| k_of(&d.tree));
    match card {
        Some(k) if k == named => Ok(()),
        Some(k) => Err(bad(format!(
            "--md1 is a {k}-of-{n} template, and --threshold names {named}. Restore does not mix \
             them: drop --threshold to restore the card's, or check that this is the right card. Keep the cards.",
            n = d.n
        ))),
        None => Err(usage(
            "--threshold does not apply to a general-policy template md1: the card states its \
             own thresholds; drop --threshold.",
        )),
    }
}

/// The refusal of an input that names a path the template does not declare.
fn declared_conflict(declared: &[DerivationPath], what: &str) -> ToolkitError {
    let paths = distinct_paths(declared);
    let list = paths.iter().map(origin_text).collect::<Vec<_>>().join(", ");
    let noun = if paths.len() == 1 { "path" } else { "paths" };
    bad(format!(
        "--md1 carries the {noun} {list}, and {what}. Restore does not mix them: give an input \
         that matches the card, or check that this is the right card. Keep the cards."
    ))
}

/// The master fingerprint the card declares for each slot. 00000000 declares
/// none.
pub(crate) fn card_fingerprints(d: &md_codec::Descriptor) -> Vec<Option<Fingerprint>> {
    let mut out = vec![None; d.n as usize];
    for (i, fp) in d.tlv.fingerprints.iter().flatten() {
        if let Some(slot) = out.get_mut(*i as usize) {
            *slot = (*fp != [0u8; 4]).then(|| Fingerprint::from(*fp));
        }
    }
    out
}

/// What is said when the card's fingerprint for `@slot` is not the key's.
pub(crate) fn card_fingerprint_sentence(card: Fingerprint, slot: usize, got: &str) -> String {
    format!(
        "--md1 declares master fingerprint {card} for @{slot}, and {got}: another seed, or a \
         missing or other passphrase."
    )
}

/// A key without a fingerprint (a bare xpub) constrains nothing.
fn fingerprint_fits(card: Option<Fingerprint>, key: Fingerprint) -> bool {
    card.is_none_or(|f| key == f || key == Fingerprint::default())
}

/// The first slot whose declared fingerprint no key that could sit there has:
/// `(slot, the card's, the fingerprint found, what it came from)`.
fn card_fingerprint_mismatch(
    card: &[Option<Fingerprint>],
    declared: Option<&[DerivationPath]>,
    own: &[CandidateKey],
    assigned: &std::collections::BTreeMap<u8, CandidateKey>,
    unassigned: &[CandidateKey],
) -> Option<(usize, Fingerprint, Fingerprint, String)> {
    for (&i, key) in assigned {
        let Some(Some(f)) = card.get(i as usize) else {
            continue;
        };
        if !fingerprint_fits(Some(*f), key.fingerprint) {
            let got = format!("the --cosigner @{i}= key has {}", key.fingerprint);
            return Some((i as usize, *f, key.fingerprint, got));
        }
    }
    let seed = own.first()?.fingerprint;
    let mut got = format!("this seed gives {seed}");
    if !unassigned.is_empty() {
        let given: Vec<String> = unassigned
            .iter()
            .map(|k| k.fingerprint.to_string())
            .collect();
        got = format!("{got} and the --cosigner keys have {}", given.join(", "));
    }
    let path_fits = |key: &CandidateKey, i: usize| {
        declared.is_none_or(|p| p[i].is_empty() || key.origin.is_empty() || key.origin == p[i])
    };
    let open: Vec<usize> = (0..card.len())
        .filter(|i| !assigned.contains_key(&(*i as u8)))
        .collect();
    for &i in &open {
        let Some(f) = card[i] else { continue };
        let held = own
            .iter()
            .chain(unassigned)
            .any(|k| path_fits(k, i) && fingerprint_fits(Some(f), k.fingerprint));
        if !held {
            return Some((i, f, seed, got));
        }
    }
    // Your seed has to sit somewhere.
    let mine: Vec<usize> = open
        .into_iter()
        .filter(|&i| own.iter().any(|k| path_fits(k, i)))
        .collect();
    if mine.iter().any(|&i| fingerprint_fits(card[i], seed)) {
        return None;
    }
    let i = *mine.first()?;
    card[i].map(|f| (i, f, seed, got))
}

/// The slots for which no key was given: fewer keys than slots were given, each
/// of them fits a slot, and a slot that states a master fingerprint has no key
/// with it. Empty when a given key must be a wrong one (a mismatch), or when no
/// slot is without a key.
fn slots_without_a_key(
    card: &[Option<Fingerprint>],
    declared: Option<&[DerivationPath]>,
    own: &[CandidateKey],
    assigned: &std::collections::BTreeMap<u8, CandidateKey>,
    own_placed: &[u8],
    unassigned: &[CandidateKey],
) -> Vec<(usize, Fingerprint)> {
    let fits = |key: &CandidateKey, i: usize| {
        declared.is_none_or(|p| p[i].is_empty() || key.origin.is_empty() || key.origin == p[i])
            && fingerprint_fits(card[i], key.fingerprint)
    };
    let open: Vec<usize> = (0..card.len())
        .filter(|i| !assigned.contains_key(&(*i as u8)))
        .collect();
    let seated = |key: &CandidateKey| open.iter().any(|&i| fits(key, i));
    let assigned_fit = assigned.iter().all(|(&i, key)| {
        card.get(usize::from(i))
            .is_none_or(|f| fingerprint_fits(*f, key.fingerprint))
    });
    // With `--cosigner @N=` your own key can hold its slot (`own_placed`).
    let mine = !own_placed.is_empty();
    if !assigned_fit || !(mine || own.iter().any(seated)) || !unassigned.iter().all(seated) {
        return Vec::new();
    }
    // As many keys as slots: none is missing, so one of them is a wrong one.
    // One key given twice is one key, and so is the card of your own key.
    let given: Vec<&CandidateKey> = assigned
        .iter()
        .filter(|(i, _)| !own_placed.contains(i))
        .map(|(_, key)| key)
        .chain(unassigned)
        .collect();
    let others = (0..given.len()).filter(|&n| {
        !own.iter()
            .chain(given[..n].iter().copied())
            .any(|k| k.key.key == given[n].key.key)
    });
    if others.count() + 1 >= card.len() {
        return Vec::new();
    }
    open.iter()
        .filter(|&&i| !own.iter().chain(unassigned).any(|k| fits(k, i)))
        .filter_map(|&i| card[i].map(|f| (i, f)))
        .collect()
}

/// What is said about them. The seed is named where the card names it.
fn missing_key_cards(
    missing: &[(usize, Fingerprint)],
    card: &[Option<Fingerprint>],
    seed: Option<Fingerprint>,
) -> String {
    let slots: Vec<String> = missing
        .iter()
        .map(|(i, f)| format!("@{i} (master fingerprint {f})"))
        .collect();
    let text = format!(
        "no key was given for {}: give the mk1 key card of each with --cosigner.",
        slots.join(", ")
    );
    let named: Vec<String> = (0..card.len())
        .filter(|&i| seed.is_some() && card[i] == seed)
        .map(|i| format!("@{i}"))
        .collect();
    match seed {
        Some(seed) if !named.is_empty() => format!(
            "{text} Your seed ({seed}) is the one that the card names for {}.",
            named.join(", ")
        ),
        Some(seed) => format!(
            "{text} Your seed gives {seed}, which the card does not state: if one of these keys \
             is your own, the seed or the passphrase is another one."
        ),
        None => text,
    }
}

/// The account step (the third) of a path.
fn account_of(path: &DerivationPath) -> Option<u32> {
    match path.into_iter().nth(2) {
        Some(ChildNumber::Hardened { index }) => Some(*index),
        _ => None,
    }
}

/// The thread count of an earlier measurement, or the one that the owner wrote there.
fn recorded_threads() -> Option<usize> {
    use mnemonic_toolkit::config;
    config::get_usize(&config::load(), "search", "threads").filter(|t| *t >= 1)
}

/// The account that the paths of all keys state, for the name of a wallet file: 0 when they
/// state none or not the same one.
fn account_of_every_key(slots: &[ResolvedSlot]) -> u32 {
    let mut accounts = slots.iter().map(|s| account_of(&s.path));
    match accounts.next().flatten() {
        Some(first) if accounts.all(|a| a == Some(first)) => first,
        _ => 0,
    }
}

/// `<name>-<account>` in the 20 characters that a Coldcard or Jade file keeps: the name is
/// cut, never the number.
fn name_with_account(name: &str, account: u32) -> String {
    let number = account.to_string();
    let name: String = name.chars().take(19 - number.len()).collect();
    format!("{name}-{number}")
}

/// Seat `assignment` in the template's slots: a key sits only at a slot that
/// declares its path, or that declares none. On a card where other slots
/// declare paths, your own key sits at a slot with none only when a flag named
/// its path (`named`). With `reorder` (the order of the keys does not change
/// the script) another order may be used.
fn seat(
    declared: Option<&[DerivationPath]>,
    named: &[DerivationPath],
    pool: &[CandidateKey],
    assignment: &[usize],
    reorder: bool,
    card: &[Option<Fingerprint>],
) -> Option<Vec<usize>> {
    if card.iter().any(Option::is_some) {
        return seat_by_fingerprint(declared, named, pool, assignment, reorder, card);
    }
    let Some(declared) = declared else {
        return Some(assignment.to_vec());
    };
    let fits = |pi: usize, slot: &DerivationPath| {
        let key = &pool[pi];
        if slot.is_empty() {
            !key.is_own || named.contains(&key.origin)
        } else {
            key.origin.is_empty() || key.origin == *slot
        }
    };
    if !reorder {
        return assignment
            .iter()
            .zip(declared)
            .all(|(&pi, slot)| fits(pi, slot))
            .then(|| assignment.to_vec());
    }
    let mut left = assignment.to_vec();
    // Own keys first: they are the ones a slot without a path may not take.
    left.sort_by_key(|&pi| !pool[pi].is_own);
    let mut seated: Vec<Option<usize>> = vec![None; declared.len()];
    // Slots with a path take the keys that record it, then keys with no path;
    // the slots with none take what is left.
    for (place, slot) in seated.iter_mut().zip(declared) {
        if !slot.is_empty() {
            if let Some(i) = left.iter().position(|&pi| pool[pi].origin == *slot) {
                *place = Some(left.remove(i));
            }
        }
    }
    // Then a bare xpub whose depth and last step are those of the path.
    for (place, slot) in seated.iter_mut().zip(declared) {
        let told = |pi: usize| {
            let known = pool[pi].header.is_some_and(|(depth, _)| depth > 0);
            known && pool[pi].origin.is_empty() && header_fits(&pool[pi], slot)
        };
        if place.is_none() && !slot.is_empty() {
            if let Some(i) = left.iter().position(|&pi| told(pi)) {
                *place = Some(left.remove(i));
            }
        }
    }
    for with_path in [true, false] {
        for (place, slot) in seated.iter_mut().zip(declared) {
            if place.is_none() && slot.is_empty() != with_path {
                let i = left.iter().position(|&pi| fits(pi, slot))?;
                *place = Some(left.remove(i));
            }
        }
    }
    seated.into_iter().collect()
}

/// [`seat`] on a card that declares fingerprints: a key sits only where the
/// path and the fingerprint both fit.
fn seat_by_fingerprint(
    declared: Option<&[DerivationPath]>,
    named: &[DerivationPath],
    pool: &[CandidateKey],
    assignment: &[usize],
    reorder: bool,
    card: &[Option<Fingerprint>],
) -> Option<Vec<usize>> {
    let fits = |pi: usize, i: usize| {
        let key = &pool[pi];
        let path = declared.is_none_or(|p| {
            if p[i].is_empty() {
                !key.is_own || named.contains(&key.origin)
            } else {
                key.origin.is_empty() || key.origin == p[i]
            }
        });
        path && fingerprint_fits(card[i], key.fingerprint)
    };
    let fits_header =
        |pi: usize, i: usize| fits(pi, i) && declared.is_none_or(|p| header_fits(&pool[pi], &p[i]));
    if !reorder {
        return assignment
            .iter()
            .enumerate()
            .all(|(i, &pi)| fits(pi, i))
            .then(|| assignment.to_vec());
    }
    // A bipartite matching of keys to slots (augmenting paths).
    fn place(
        pi: usize,
        fits: &dyn Fn(usize, usize) -> bool,
        seated: &mut [Option<usize>],
        tried: &mut [bool],
    ) -> bool {
        for i in 0..seated.len() {
            if tried[i] || !fits(pi, i) {
                continue;
            }
            tried[i] = true;
            if seated[i].is_none_or(|other| place(other, fits, seated, tried)) {
                seated[i] = Some(pi);
                return true;
            }
        }
        false
    }
    let mut keys = assignment.to_vec();
    keys.sort_by_key(|&pi| !pool[pi].is_own);
    let seat_all = |fits: &dyn Fn(usize, usize) -> bool| -> Option<Vec<usize>> {
        let mut seated: Vec<Option<usize>> = vec![None; keys.len()];
        for &pi in &keys {
            let mut tried = vec![false; seated.len()];
            if !place(pi, fits, &mut seated, &mut tried) {
                return None;
            }
        }
        seated.into_iter().collect()
    };
    seat_all(&fits_header).or_else(|| seat_all(&fits))
}

/// Can `key` be the key at `path`, as far as its xpub shows? A bare xpub states
/// its depth and its last step. A key with another source states its path, and
/// one of depth 0 (as `restore` prints the keys of an md1 card) states nothing.
fn header_fits(key: &CandidateKey, path: &DerivationPath) -> bool {
    key.header.is_none_or(|(depth, child)| {
        depth == 0
            || path.is_empty()
            || (depth as usize == path.len() && path.into_iter().last() == Some(&child))
    })
}

/// The path and the master fingerprint of the key at `slot` of `seating`. A bare
/// xpub states neither: it takes what the card states for its slot. In a sorted
/// wallet (`unordered`) an address does not tell which key sits where, so the
/// key takes them only if no other bare xpub could sit there instead.
fn stated_origin(
    pool: &[CandidateKey],
    seating: &[usize],
    slot: usize,
    declared: Option<&[DerivationPath]>,
    card: &[Option<Fingerprint>],
    unordered: &dyn Fn(usize) -> bool,
) -> (DerivationPath, Fingerprint) {
    let key = &pool[seating[slot]];
    let bare = |k: &CandidateKey| k.header.is_some() && k.origin.is_empty();
    let as_given = (key.origin.clone(), key.fingerprint);
    let path_of = |i: usize| declared.map(|d| &d[i]).filter(|p| !p.is_empty());
    let fp_of = |i: usize| card.get(i).copied().flatten();
    let fits = |k: &CandidateKey, i: usize| path_of(i).is_none_or(|p| header_fits(k, p));
    if !bare(key) || !fits(key, slot) {
        return as_given;
    }
    let or_another = unordered(slot)
        && (0..seating.len()).any(|i| {
            let other = &pool[seating[i]];
            i != slot
                && unordered(i)
                && bare(other)
                && (path_of(i), fp_of(i)) != (path_of(slot), fp_of(slot))
                && fits(key, i)
                && fits(other, slot)
        });
    if or_another {
        return as_given;
    }
    (
        path_of(slot).cloned().unwrap_or(as_given.0),
        fp_of(slot).unwrap_or(as_given.1),
    )
}

/// A search that built no candidate has compared nothing: that is not "no
/// match". `target` is what was asked for, `cause` why no wallet was built.
fn not_checked(
    target: &str,
    cause: &str,
    pool: &[CandidateKey],
    declared: Option<&[DerivationPath]>,
) -> ToolkitError {
    let paths = declared.unwrap_or_default();
    let stray = pool.iter().find_map(|k| {
        let none = !paths.is_empty() && !paths.iter().any(|p| header_fits(k, p));
        k.header.filter(|_| none)
    });
    let cause = match stray {
        Some((depth, child)) => format!(
            "a --cosigner xpub states depth {depth}, child number {child}, and --md1 has no key at \
             such a path; it states {}",
            distinct_paths(paths)
                .iter()
                .map(origin_text)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        None => cause.to_string(),
    };
    bad(format!(
        "{target} was not checked: no wallet can be built from these keys ({cause}). Give the mk1 \
         key card of each cosigner, or the xpub of the path that --md1 states."
    ))
}

/// The wallet id covers the master fingerprint of every key. Without one, an id
/// that does not match says nothing about the keys.
fn wallet_id_not_checked() -> ToolkitError {
    bad(
        "--expect-wallet-id was not checked: the wallet id also covers the master fingerprint of \
         each key, and a bare xpub does not carry it. Give the mk1 key card of each cosigner, or \
         check with an address: --search-address.",
    )
}

/// [`seat`] for a sorted leaf under a trunk key: `key` sits at slot `t` if it
/// fits there, and the other keys of `assignment` in any order that fits.
fn seat_around_trunk(
    declared: Option<&[DerivationPath]>,
    named: &[DerivationPath],
    pool: &[CandidateKey],
    assignment: &[usize],
    (t, key): (usize, usize),
    card: &[Option<Fingerprint>],
) -> Option<Vec<usize>> {
    // `card` is empty when `--allow-mismatch` set the fingerprints aside.
    fn without<T: Clone>(all: &[T], t: usize) -> Vec<T> {
        let mut rest = all.to_vec();
        if t < rest.len() {
            rest.remove(t);
        }
        rest
    }
    seat(
        declared.map(|d| &d[t..=t]),
        named,
        pool,
        &[key],
        false,
        card.get(t..=t).unwrap_or_default(),
    )?;
    let others: Vec<usize> = assignment.iter().copied().filter(|&k| k != key).collect();
    let mut seated = seat(
        declared.map(|d| without(d, t)).as_deref(),
        named,
        pool,
        &others,
        true,
        &without(card, t),
    )?;
    seated.insert(t, key);
    Some(seated)
}

/// The seating of keys without places and without an id or address to search
/// for: the one whose wallet a key card names (V5), or the only wallet that the
/// keys can make. `None`: the ties decide nothing, and the run needs a target.
/// `orders` gives every seating that uses each key card, and one more than
/// `MAX_ORDERS` at most.
fn by_wallet_tie<E: Write>(
    pool: &[CandidateKey],
    orders: &dyn Fn() -> Vec<Vec<usize>>,
    build: &dyn Fn(&[usize]) -> Result<md_codec::Descriptor, ToolkitError>,
    accept: bool,
    causes: &str,
    stderr: &mut E,
) -> Result<Option<Vec<usize>>, ToolkitError> {
    let cards: Vec<&NamedCard> = pool.iter().filter_map(|k| k.card.as_ref()).collect();
    if cards.is_empty() {
        return Ok(None);
    }
    if wallet_tie::none_is_tied(&cards) {
        writeln!(stderr, "{}", wallet_tie::NO_CARD_NAMES_ITS_WALLET).map_err(ToolkitError::Io)?;
        return Ok(None);
    }
    let orders = orders();
    if orders.len() > wallet_tie::MAX_ORDERS {
        return Ok(None);
    }
    let mut wallets: Vec<(wallet_tie::Tie, &Vec<usize>)> = Vec::new();
    for seating in &orders {
        let tie = build(seating).map(|d| md_codec::compute_wallet_tie(&d));
        if let Ok(Ok(tie)) = tie {
            if wallets.iter().all(|(t, _)| *t != tie) {
                wallets.push((tie, seating));
            }
        }
    }
    let named: Vec<&Vec<usize>> = wallets
        .iter()
        .filter(|(t, _)| wallet_tie::is_named(*t, &cards))
        .map(|(_, seating)| *seating)
        .collect();
    match (named.as_slice(), wallets.as_slice()) {
        ([one], _) => Ok(Some(one.to_vec())),
        // V2 is judged on the one wallet, by the caller.
        ([], [(_, one)]) => Ok(Some(one.to_vec())),
        ([], [_, _, ..]) if !accept => {
            Err(wallet_tie::no_order_named(orders.len(), &cards, causes))
        }
        _ => Ok(None),
    }
}

/// #28 phase 2 — the SHARED, arg-struct-NEUTRAL multisig-template completion
/// engine. Given a keyless MULTISIG/general template `d` + the resolved
/// [`MultisigCompletionCtx`], runs the IDENTICAL funds-safety completion both
/// `restore` (emit) and `verify-bundle` (bind + recompose) need:
///   cosigner parse → per-slot origin BUILD (from the keys; a path the template
///   declares narrows where a key may sit and is never overridden) → the
///   every-slot + distinct-key floors → the completion mode
///   (id-search / address-search / explicit `@N=`) → the permutation search →
///   the unique assignment + a fresh fully-keyed descriptor.
///
/// On NO-MATCH / AMBIGUOUS / any floor violation it RETURNS the (refuse) error —
/// never a silent wrong wallet. `stderr` carries the explicit-mode warning + the
/// search progress line. Restore behavior is byte-identical to the pre-factor
/// inline body (the wrapper now just resolves the seed + builds the ctx + emits).
pub(crate) fn complete_multisig_template<E: Write>(
    d: &md_codec::Descriptor,
    ctx: &MultisigCompletionCtx,
    stderr: &mut E,
) -> Result<MultisigCompletion, ToolkitError> {
    use mnemonic_toolkit::permutation_search as ps;

    // FIRST, so every mode of this shared engine (restore AND verify-bundle)
    // refuses as the keyed route does.
    refuse_malformed_liana(d)?;

    let network = ctx.network;
    let n = d.n as usize;
    check_declared_coin_types(d, network, ctx.network_given, ctx.accept_coin_type, stderr)?;

    // --- P2: `--own-account-max K` (own-account RANGE subset-search). The I-1
    // refuse gate (#28 P3a) is LIFTED — the genuine own-anchored subset-search
    // has landed (SPEC §3/§4). `Some(k)` over-supplies the OWN candidates (own
    // seed derived at accounts `0..k`); the engine resolves the unique own→slot
    // assignment over the enlarged pool (own-first). §6 hard ceiling: `K ≤ 256`.
    let own_account_max: Option<usize> = match ctx.own_account_max {
        Some(k) => {
            let k = k as usize;
            if k == 0 {
                return Err(usage(
                    "--own-account-max must be ≥ 1 (it derives the own seed at accounts 0..K)",
                ));
            }
            if k > OWN_ACCOUNT_MAX_CEILING {
                return Err(usage(format!(
                    "--own-account-max {k} exceeds the hard ceiling of {OWN_ACCOUNT_MAX_CEILING} \
                     own-account candidates: narrow the range (the subset-search space grows as \
                     C(K, own-slots)·N!)."
                )));
            }
            Some(k)
        }
        None => None,
    };

    // --- L9: the SAME early refusals the non-template `run_multisig` path
    // applies BEFORE reconstruction. Hoisted here (the SHARED completion core)
    // so BOTH `restore` and `verify-bundle` refuse uniformly — matching the I-1
    // own-account-max gate's placement.
    //   (1) ANY hardened use-site (`/*h` wildcard or a hardened multipath
    //       alternative, baseline OR per-`@N` override): watch-only cannot do
    //       hardened public derivation (BIP-32), so a reconstructed descriptor
    //       would silently render an unhardened `/*` and a derive attempt fails.
    //       Refuse EARLY with the precise, actionable message instead of an
    //       opaque downstream NO-MATCH.
    //   (2) A TAPROOT override card OUTSIDE the restorable subset (#26): a
    //       sortedmulti_a tap leaf, a non-NUMS trunk key, or a hardened use-site
    //       — these route around the faithful per-`@N` arm and would mis-render.
    //       The RESTORABLE subset — non-hardened tr(NUMS, multi_a) — is admitted.
    // Named multisig templates are non-hardened today and never reach the
    // taproot-override leg, so these are defense-in-depth / latent-form guards;
    // a future bundle form emitting a hardened canonical multisig template gets
    // the precise refusal instead of a confusing NO-MATCH.
    if md_codec::to_miniscript::has_hardened_use_site(d) {
        return Err(ToolkitError::ModeInputViolation {
            mode: "restore",
            flag: "--md1",
            message: "this md1 uses a hardened use-site path (`/*h` wildcard or a hardened multipath alternative, baseline or per-cosigner) — watch-only addresses cannot be derived from it, and a reconstructed descriptor would silently render an unhardened path. Faithful reconstruction is not supported. The engraved card remains a faithful backup. Tracked: restore-md1-per-key-use-site-and-hardened-wildcard",
        });
    }
    if taproot_override_card(d) && !restorable_taproot_override_card(d) {
        return Err(ToolkitError::ModeInputViolation {
            mode: "restore",
            flag: "--md1",
            message: "this taproot md1 carries per-cosigner use-site path overrides in a shape the toolkit cannot yet reconstruct faithfully (a sortedmulti_a tap leaf, or a non-NUMS internal/trunk key). Non-hardened tr(NUMS, multi_a(...)) override cards ARE restorable; other taproot override shapes route around the per-key reconstruction path and emitting a single shared suffix would misrepresent the wallet. The engraved card remains a faithful backup. Tracked: restore-md1-taproot-use-site-override-arm",
        });
    }

    // --- Parse `--cosigner`: unassigned (search) vs assigned `@N=` (explicit) -
    // (I-B) The phase-1 `@N=` parse read only the 65-byte key for a cross-check;
    // the template completion reads the mk1's ORIGIN too, and admits the
    // UNASSIGNED form (no `@N=`), which the search places.
    // A cosigner card may be MULTI-CHUNK; the chunks arrive as separate
    // `--cosigner` values. Group them: assigned `@N=` chunks group by `@N`;
    // unassigned chunks group greedily (accumulate until `mk_codec::decode`
    // accepts the running set — the codec rejects an incomplete chunk set,
    // naming the expected count).
    let mut any_assigned = false;
    let mut assigned_chunks: std::collections::BTreeMap<u8, Vec<String>> =
        std::collections::BTreeMap::new();
    let mut unassigned_chunks: Vec<String> = Vec::new();
    for spec in ctx.cosigner_specs {
        if spec.starts_with('@') {
            let (lhs, rhs) = spec.split_once('=').ok_or_else(|| {
                // The value may be a secret pasted into the wrong flag, so it
                // is withheld (final review fable I1 of the echo fix).
                bad(
                    "--cosigner @N= expects `@N=<mk1|xpub>`; the value has no `=` \
                     (input withheld)"
                        .to_string(),
                )
            })?;
            let nn: u8 = lhs
                .trim_start_matches('@')
                .parse()
                .map_err(|_| bad(format!("--cosigner position `{lhs}` is not `@N`")))?;
            any_assigned = true;
            assigned_chunks.entry(nn).or_default().push(rhs.to_string());
        } else {
            unassigned_chunks.push(spec.clone());
        }
    }

    let mut unassigned_cosigners: Vec<CandidateKey> = Vec::new();
    let mut assigned_cosigners: std::collections::BTreeMap<u8, CandidateKey> =
        std::collections::BTreeMap::new();
    for (nn, chunks) in &assigned_chunks {
        if *nn as usize >= n {
            return Err(bad(format!(
                "--cosigner @{nn}: position out of range (wallet has {n} slots)"
            )));
        }
        let refs: Vec<&str> = chunks.iter().map(|s| s.as_str()).collect();
        assigned_cosigners.insert(*nn, decode_cosigner_card(&refs, network)?);
    }
    // Greedy-group the unassigned chunks into cards.
    {
        let mut buf: Vec<&str> = Vec::new();
        for chunk in &unassigned_chunks {
            buf.push(chunk.as_str());
            // A bare xpub (non-mk1) is a complete single value.
            let is_mk1 = chunk.to_lowercase().starts_with("mk1");
            if !is_mk1 {
                unassigned_cosigners.push(decode_cosigner_card(&buf, network)?);
                buf.clear();
                continue;
            }
            // mk1: try to decode the running set; on success it's one card.
            match crate::repair::decode_mk1(&buf) {
                Ok(card) => {
                    unassigned_cosigners.push(candidate_from_card(&buf, card));
                    buf.clear();
                }
                // A version-rule refusal is final. Appending the next
                // cosigner would hide it behind a chunk-count error.
                Err(e) if crate::repair::mk_not_read(&e) => return Err(cosigner_decode_error(e)),
                Err(_) => continue,
            }
        }
        if !buf.is_empty() {
            // Leftover chunks that never completed a card → surface the codec error.
            return Err(decode_cosigner_card(&buf, network).unwrap_err());
        }
    }

    wallet_tie::number_shared_ids(
        &mut unassigned_cosigners
            .iter_mut()
            .chain(assigned_cosigners.values_mut())
            .filter_map(|c| c.card.as_mut())
            .collect::<Vec<_>>(),
    );

    // Mixing assigned + unassigned cosigners is ambiguous (which mode?). Refuse.
    if any_assigned && !unassigned_cosigners.is_empty() {
        return Err(usage(
            "--cosigner: mix of assigned (@N=) and unassigned forms — use one or the other \
             (assigned @N= for explicit mode, unassigned for id/address search)",
        ));
    }

    // §2 open-point 7 / SPEC §5: explicit `--cosigner @N=` assignment is
    // MUTUALLY EXCLUSIVE with EITHER subset-search mode — the own-account RANGE
    // (`--own-account-max`) OR the opt-in cosigner-subset (`--search-cosigner-
    // subset`): the search PLACES keys, but @N= ASSERTS placements — combining
    // them is a contradiction. Refuse up front (BadInput).
    // scratch fix #41: refuse the combination (the address would be ignored).
    if any_assigned && ctx.search_address.is_some() {
        return Err(usage(
            "explicit @N= assignment cannot combine with --search-address: @N= asserts the \
             key→slot placement, so the address would not be checked. Drop the @N= prefixes \
             to let --search-address place the cosigners, or keep them and check the \
             placement with --expect-wallet-id instead of --search-address.",
        ));
    }
    if any_assigned && (own_account_max.is_some() || ctx.search_cosigner_subset) {
        return Err(usage(
            "explicit @N= assignment cannot combine with subset-search \
             (--own-account-max / --search-cosigner-subset): @N= asserts the key→slot \
             placement while the subset-search resolves it. Use one or the other.",
        ));
    }

    // --- The template's declared paths against the key cards ----------------
    let declared = declared_paths(d)?;
    if let Some(paths) = &declared {
        for (nn, c) in &assigned_cosigners {
            let slot = &paths[*nn as usize];
            if !c.origin.is_empty() && !slot.is_empty() && c.origin != *slot {
                return Err(bad(format!(
                    "--md1 carries the path {} for @{nn}, and the --cosigner @{nn} key card \
                     names {}. Restore does not mix them: give an input that matches the card, \
                     or check that this is the right card. Keep the cards.",
                    origin_text(slot),
                    origin_text(&c.origin)
                )));
            }
            let comps: Vec<ChildNumber> = slot.into_iter().copied().collect();
            if let Some((depth, child)) = c.header.filter(|_| !comps.is_empty()) {
                if depth as usize != comps.len() || comps.last() != Some(&child) {
                    return Err(bad(format!(
                        "--md1 carries the path {} for @{nn}, and the --cosigner @{nn} xpub \
                         states depth {depth}, child number {child}: it is not the key at that \
                         path. Give the xpub of that path, or check that this is the right card. Keep the cards.",
                        origin_text(slot)
                    )));
                }
            }
        }
        for c in &unassigned_cosigners {
            if !c.origin.is_empty() && !paths.iter().any(|p| p.is_empty() || *p == c.origin) {
                return Err(declared_conflict(
                    paths,
                    &format!("a --cosigner key card names {}", origin_text(&c.origin)),
                ));
            }
        }
    }

    // --- The cosigner origins (for the OWN origin default) -----------------
    // Any cosigner mk1 reveals a path family (BIP-87 vs BIP-48 etc.); the own
    // key shares one with the own --account substituted. Cards that name
    // different families give different candidates, never one picked silently.
    let cosigner_origins: Vec<DerivationPath> = unassigned_cosigners
        .iter()
        .chain(assigned_cosigners.values())
        .map(|c| c.origin.clone())
        .collect();

    // The explicit own-origin override (#28 phase-1 `--origin`, reused) — parsed
    // by the caller into `ctx.explicit_own_origin`.
    let explicit_own_origin = ctx.explicit_own_origin.as_ref();

    // The canonical-origin fallback (BIP-48 for canonical multisig) — used ONLY
    // in the all-own, no-`--origin`, no-cosigner-family case below. Computed
    // LAZILY: a GENERAL/thresh template (`canonical_origin().is_none()`, e.g.
    // degrade2) has no canonical origin, so an eager compute would error out
    // before checking whether `--origin`/a cosigner family already pins the own
    // origin. For the normal general case (cosigners present → `cosigner_family`
    // is `Some`) this closure is NEVER reached; when it IS reached for a general
    // template (all-own, no `--origin`, no cosigners) it yields a clear,
    // actionable error naming `--origin`.
    let canonical_fallback = || -> Result<DerivationPath, ToolkitError> {
        let op = md_codec::canonical_origin::canonical_origin(&d.tree).ok_or_else(|| {
            bad(
                "general-policy template: cannot infer the own origin family (no canonical \
                 origin, no cosigner mk1, and no --origin). Pass --origin \
                 m/<purpose>'/<coin>'/<account>' for each own key.",
            )
        })?;
        let path = origin_path_to_derivation_path(&op)?;
        // L8 — `canonical_origin(tree)` hardcodes the mainnet coin-type 0'
        // (`m/<purpose>'/0'/acct'/...`), but the bundle EMITTER writes each
        // cosigner origin at `network.coin_type()` (=1 for testnet/signet/
        // regtest). In the all-own, no-`--cosigner`, no-`--origin` case this
        // fallback is the ONLY origin source, so leaving coin at 0' on a
        // non-mainnet wallet derives every own key at the wrong path → the
        // search NEVER matches the bundle's coin-1 wallet-id (a silent
        // NO-MATCH). Substitute the network coin-type into the COIN component
        // (BIP-44/48 index 1, the second hardened element) — mirroring the
        // emitter. On mainnet (coin 0') this is the identity. md-codec's
        // `canonical_origin` is left network-agnostic (a public `.is_some()`
        // canonicity discriminator used pervasively) — the coin-type is patched
        // toolkit-side here.
        let mut comps: Vec<ChildNumber> = path.into_iter().copied().collect();
        if comps.len() >= 2 {
            comps[1] = ChildNumber::from_hardened_idx(network.coin_type()).map_err(|_| {
                bad(format!(
                    "coin-type {} out of BIP-32 hardened range",
                    network.coin_type()
                ))
            })?;
        }
        Ok(DerivationPath::from(comps))
    };

    // The own accounts. EXACT path: the `--account` LIST. OVER-SUPPLY path
    // (`--own-account-max K`): the range `0..K` (the operator does not recall
    // their own account; the subset-search resolves it). `over_supply` (own-only)
    // drives the own-anchored cardinality / enumeration; `opt_in`
    // (`--search-cosigner-subset`, P3) drives the stratified opt-in space. Both
    // build the own pool PUBLIC-ONLY and enable address-search early-exit. They
    // compose: opt-in MAY also widen the own range via `--own-account-max`.
    let opt_in = ctx.search_cosigner_subset;
    let own_accounts_storage: Vec<u32>;
    let own_accounts: &[u32] = if let Some(k) = own_account_max {
        own_accounts_storage = (0..k as u32).collect();
        &own_accounts_storage
    } else {
        &ctx.own_accounts
    };
    if own_accounts.is_empty() {
        return Err(usage("--account list is empty"));
    }
    if declared.is_none() && ctx.accounts_typed {
        if let Some(path) = explicit_own_origin {
            if own_accounts.iter().any(|&n| account_of(path) != Some(n)) {
                return Err(usage("--origin gives the whole path, account included. Drop --account or drop --origin."));
            }
        }
    }
    // A duplicate own account would derive the SAME own key twice → a guaranteed
    // duplicate-key collision (floor 2). Reject early with a clear message.
    // (The over-supply range `0..K` is distinct by construction.)
    {
        let mut seen = std::collections::BTreeSet::new();
        for a in own_accounts {
            if !seen.insert(*a) {
                return Err(usage(format!(
                    "--account: duplicate account {a} (the own seed at one account is one key)"
                )));
            }
        }
    }

    // The shape's standard path at an account.
    let standard_at = |acct: u32| -> Result<DerivationPath, ToolkitError> {
        let fb = canonical_fallback()?;
        Ok(own_origin_from_family(&fb, acct).unwrap_or(fb))
    };
    // Where a template with no path has the own key at an account: `--origin`,
    // else one path per family the key cards name, else the shape's standard.
    // The fallback is resolved lazily, so a general template with cosigners
    // never trips the "not canonical-origin" error.
    let own_origins_at = |acct: u32| -> Result<Vec<DerivationPath>, ToolkitError> {
        if let Some(o) = explicit_own_origin {
            return Ok(vec![o.clone()]);
        }
        let mut out: Vec<DerivationPath> = Vec::new();
        let any_family = cosigner_origins.iter().any(|f| !f.is_empty());
        for family in &cosigner_origins {
            let path = match own_origin_from_family(family, acct) {
                Some(path) => path,
                // scratch fix #40: substitute the account into the standard
                // path too (a bare-xpub cosigner has an empty origin).
                None if any_family || out.is_empty() => standard_at(acct)?,
                None => continue,
            };
            if !out.contains(&path) {
                out.push(path);
            }
        }
        if out.is_empty() {
            out.push(standard_at(acct)?);
        }
        Ok(out)
    };

    // --- The own origins -----------------------------------------------------
    // A template that declares paths names where the keys lie: the own seed is
    // derived there, narrowed by `--origin`, `--account` or
    // `--own-account-max`, each of which must agree with the card. A slot with
    // no path on such a card takes none from another slot: `--origin` or a
    // typed `--account` says it. A template with no path takes them from the
    // flags and the key cards.
    let uncovered: Vec<usize> = (0..n)
        .filter(|i| !assigned_cosigners.contains_key(&(*i as u8)))
        .collect();
    let own_slot = match uncovered.as_slice() {
        [i] if any_assigned => Some(*i),
        _ if any_assigned => {
            let cards = assigned_cosigners.values();
            if uncovered.len() > 1 {
                note_different_wallets(ctx, cards, stderr)?;
            }
            return Err(assign_all_but_own());
        }
        _ => None,
    };
    // The paths a flag named: the only ones your key may take to a slot that
    // declares none, on a card where other slots declare one.
    let mut named_paths: Vec<DerivationPath> = Vec::new();
    let own_origins: Vec<DerivationPath> = match &declared {
        None => {
            let mut out: Vec<DerivationPath> = Vec::new();
            for &acct in own_accounts {
                for path in own_origins_at(acct)? {
                    if !out.contains(&path) {
                        out.push(path);
                    }
                }
            }
            if any_assigned && own_accounts.len() == 1 && out.len() > 1 {
                return Err(bad(format!(
                    "the --cosigner key cards name different path families, so your key could be \
                     at {}. Give --origin for your key.",
                    out.iter().map(origin_text).collect::<Vec<_>>().join(" or ")
                )));
            }
            out
        }
        Some(paths) => {
            let pathless_own = own_slot.filter(|&i| paths[i].is_empty());
            if let Some(o) = explicit_own_origin {
                let allowed = match own_slot {
                    Some(i) => paths[i].is_empty() || paths[i] == *o,
                    None => paths.iter().any(|p| p.is_empty() || p == o),
                };
                if !allowed {
                    let at = match own_slot {
                        Some(i) => vec![paths[i].clone()],
                        None => paths.clone(),
                    };
                    return Err(declared_conflict(
                        &at,
                        &format!("--origin names {}", origin_text(o)),
                    ));
                }
                if ctx.accounts_typed && !account_of(o).is_some_and(|a| own_accounts.contains(&a)) {
                    return Err(declared_conflict(
                        paths,
                        &format!("--account names another account than {}", origin_text(o)),
                    ));
                }
                named_paths.push(o.clone());
                vec![o.clone()]
            } else if let Some(i) = pathless_own {
                if !ctx.accounts_typed {
                    let example = standard_at(0)
                        .map(|p| {
                            format!(
                                " With --account 0 the standard path would be {}.",
                                origin_text(&p)
                            )
                        })
                        .unwrap_or_default();
                    return Err(bad(format!(
                        "--md1 carries no path for @{i}, while other slots carry one. Restore \
                         does not take another slot's path for your key: give --origin.{example} Check that this is the right card. Keep the cards."
                    )));
                }
                for &acct in own_accounts {
                    named_paths.push(standard_at(acct)?);
                }
                named_paths.clone()
            } else {
                let mut at = match own_slot {
                    Some(i) => vec![paths[i].clone()],
                    None => distinct_paths(paths),
                };
                let another_is_pathless = own_slot.is_none() && paths.iter().any(|p| p.is_empty());
                // The card's paths with an account written into each.
                let named = |at: &[DerivationPath], acct: u32| {
                    let mut out: Vec<String> = Vec::new();
                    for path in at {
                        if let Some(p) = own_origin_from_family(path, acct) {
                            let text = origin_text(&p);
                            if !out.contains(&text) {
                                out.push(text);
                            }
                        }
                    }
                    match out.is_empty() {
                        true => format!("account {acct}"),
                        false => out.join(" or "),
                    }
                };
                if own_account_max.is_some() {
                    let k = own_accounts.len() as u32;
                    let all = at.clone();
                    at.retain(|p| account_of(p).is_some_and(|a| a < k));
                    if at.is_empty() {
                        return Err(declared_conflict(
                            &all,
                            &format!(
                                "--own-account-max {k} reaches only up to {}",
                                named(&all, k - 1)
                            ),
                        ));
                    }
                } else if ctx.accounts_typed {
                    let all = at.clone();
                    at.retain(|p| account_of(p).is_some_and(|a| own_accounts.contains(&a)));
                    if another_is_pathless {
                        for &acct in own_accounts {
                            let path = standard_at(acct)?;
                            if !at.contains(&path) {
                                at.push(path.clone());
                            }
                            named_paths.push(path);
                        }
                    } else {
                        for &acct in own_accounts {
                            if !all.iter().any(|p| account_of(p) == Some(acct)) {
                                return Err(declared_conflict(
                                    &all,
                                    &format!("--account {acct} names {}", named(&all, acct)),
                                ));
                            }
                        }
                    }
                }
                if another_is_pathless && named_paths.is_empty() {
                    let slots = (0..n)
                        .filter(|&i| paths[i].is_empty())
                        .map(|i| format!("@{i}"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let _ = writeln!(
                        stderr,
                        "note: --md1 carries no path for {slots}, while other slots carry one; \
                         your key is not tried there without --origin or --account."
                    );
                }
                at
            }
        }
    };
    // Which of the seed's keys sit, and how many, is open: at least one does.
    let own_choice =
        own_account_max.is_some() || declared.is_some() || own_origins.len() > own_accounts.len();
    // More own candidates than own slots: the existing own-account subset search
    // picks the ones the address or wallet id names.
    let over_supply = own_account_max.is_some()
        || ((declared.is_some() || own_origins.len() > own_accounts.len())
            && !any_assigned
            && !opt_in
            && unassigned_cosigners.len() < n
            && own_origins.len() + unassigned_cosigners.len() > n);

    // --- Build the OWN candidate keys (one per own origin) -------------------
    // SUBSET-SEARCH (`--own-account-max` over-supply OR `--search-cosigner-subset`
    // opt-in): derive the `K_own` own candidates via the PUBLIC-ONLY
    // `derive_accounts_xpub_only` (P0, SPEC §4.5) — the loop holds only public
    // xpubs and NEVER owns an `Xpriv` (else it would ship the un-scrubbed
    // residue). EXACT (`--account` list, no subset-search): keep the bare
    // `derive_bip32_from_entropy_at_path` byte-unchanged (the v0.60.0 path).
    let mut own_keys: Vec<CandidateKey> = Vec::with_capacity(own_origins.len());
    if over_supply || opt_in {
        // Derive the shared master ONCE across the origins via the fan-out. The
        // returned material is PUBLIC-ONLY.
        let pubs = crate::derive_slot::derive_accounts_xpub_only(
            ctx.entropy,
            ctx.passphrase,
            ctx.derive_language,
            network,
            &own_origins,
        )?;
        for (origin, (account_xpub, master_fingerprint)) in own_origins.into_iter().zip(pubs) {
            own_keys.push(CandidateKey {
                key: md_codec::AccountKey::from_xpub(&account_xpub),
                fingerprint: master_fingerprint,
                origin,
                is_own: true,
                header: None,
                card: None,
            });
        }
    } else {
        for origin in own_origins {
            let acct_key = crate::derive_slot::derive_bip32_from_entropy_at_path(
                ctx.entropy,
                ctx.passphrase,
                ctx.derive_language,
                network,
                &origin,
            )?;
            own_keys.push(CandidateKey {
                key: md_codec::AccountKey::from_xpub(&acct_key.account_xpub),
                fingerprint: acct_key.master_fingerprint,
                origin,
                is_own: true,
                header: None,
                card: None,
            });
        }
    }

    // ---- The fingerprints the card declares ---------------------------------
    let mut card_fps = card_fingerprints(d);
    if !ctx.allow_mismatch {
        // The places that hold your own key: by its fingerprint, or, for a key
        // that states none, by the key itself.
        let mut own_placed: Vec<u8> = Vec::new();
        for (&i, key) in &assigned_cosigners {
            let of_slot = || declared.as_deref().and_then(|p| p.get(usize::from(i)));
            let path = Some(&key.origin)
                .filter(|p| !p.is_empty())
                .or_else(of_slot)
                .filter(|p| !p.is_empty());
            let at_path = crate::derive_slot::derive_accounts_xpub_only(
                ctx.entropy,
                ctx.passphrase,
                ctx.derive_language,
                network,
                path.map(std::slice::from_ref).unwrap_or_default(),
            )?;
            if own_keys
                .iter()
                .any(|k| k.fingerprint == key.fingerprint || k.key.key == key.key.key)
                || at_path
                    .iter()
                    .any(|(x, _)| md_codec::AccountKey::from_xpub(x).key == key.key.key)
            {
                own_placed.push(i);
            }
        }
        let missing = slots_without_a_key(
            &card_fps,
            declared.as_deref(),
            &own_keys,
            &assigned_cosigners,
            &own_placed,
            &unassigned_cosigners,
        );
        if !missing.is_empty() {
            let seed = own_keys.first().map(|k| k.fingerprint);
            return Err(bad(missing_key_cards(&missing, &card_fps, seed)));
        }
    }
    if let Some((slot, card, got_fp, got)) = card_fingerprint_mismatch(
        &card_fps,
        declared.as_deref(),
        &own_keys,
        &assigned_cosigners,
        &unassigned_cosigners,
    ) {
        let sentence = card_fingerprint_sentence(card, slot, &got);
        if !ctx.allow_mismatch {
            let _ = writeln!(stderr, "\u{2717} MISMATCH");
            let _ = writeln!(stderr, "{sentence}");
            let note = match assigned_cosigners.contains_key(&(slot as u8)) {
                true => format!(
                    "note: either --cosigner @N= puts a key in the wrong place, or {}. {} {}",
                    cause::CARD_OR_KEY,
                    cause::KEEP,
                    cause::TELL
                ),
                false => {
                    let passphrase = Passphrase::of(ctx.passphrase);
                    cause::note(passphrase, &["the seed"], cause::CARD_OR_KEY)
                }
            };
            let _ = writeln!(stderr, "{note}");
            return Err(ToolkitError::RestoreMismatch {
                reference: "card fingerprint",
                derived: got_fp.to_string(),
                expected: card.to_string(),
                slot: Some(slot as u8),
            });
        }
        let _ = writeln!(stderr, "{sentence}");
    }
    if ctx.allow_mismatch {
        card_fps.clear();
    }

    // ---- EXPLICIT mode (all `--cosigner @N=`, no search) --------------------
    // (both subset-search modes are mutually exclusive with @N= — gated above —
    // so this only runs on the exact path.)
    if any_assigned {
        return complete_explicit_assignment(
            d,
            &own_keys,
            &assigned_cosigners,
            (declared.as_deref(), &card_fps),
            ctx.expect_wallet_id.as_deref().map(|id| {
                let last = format!(
                    "--expect-wallet-id is another wallet's, or --cosigner @N= puts a key in the \
                     wrong place, or {}",
                    cause::CARD_OR_KEY
                );
                (id, ctx.cause_note(declared.as_deref(), &last))
            }),
            stderr,
        )
        .map(MultisigCompletion::Completed);
    }

    // --- Build the candidate pool, OWN-FIRST ---------------------------------
    // own candidates occupy pool indices `0..k_own`, cosigner cards
    // `k_own..k_own+m` — the convention the own-anchored generator addresses.
    let k_own = own_keys.len();
    let m_cosigners = unassigned_cosigners.len();
    let mut pool: Vec<CandidateKey> = own_keys;
    pool.extend(unassigned_cosigners);

    // --- Search mode, and the ONE ordering-collapse predicate ----------------
    // These are hoisted ABOVE `realized_s` deliberately (W1). The collapse
    // decides how many candidates the engine ENUMERATES, and `realized_s` must
    // describe that same number: it feeds BOTH the `--expect-wallet-id` strength
    // floor (funds-safety) and the §6.4 cost estimate. Computing the two from
    // different predicates lets the engine scan `N!` more candidates than the
    // sizing believes — which is exactly the regression the first cut of this
    // fix introduced.
    let id_search = ctx.expect_wallet_id.is_some();
    let addr_search = ctx.search_address.is_some();
    // Without either, the wallet that the key cards name is the target. It is the
    // same for every placement of a sorted wallet, as an address is.
    let tie_search = ctx.use_wallet_ties && !id_search && !addr_search && !opt_in;
    if tie_search {
        let places = if own_choice {
            n - 1
        } else {
            n.saturating_sub(k_own)
        };
        let cards: Vec<&NamedCard> = pool.iter().filter_map(|k| k.card.as_ref()).collect();
        if places > 0 && cards.len() == m_cosigners && m_cosigners > places {
            let own: Vec<[u8; 65]> = pool[..k_own].iter().map(|k| k.key.key).collect();
            return Err(wallet_tie::more_cards_than_places(places, &cards, &own));
        }
    }
    let sorted_shape = crate::synthesize::is_order_independent(d);
    // The collapse is sound only when the SEARCH TARGET is order-independent.
    // An ADDRESS is: every placement of a sorted wallet has the same
    // scriptPubKey. A WALLET-ID is NOT: `compute_wallet_policy_id` never sorts,
    // so a recorded id pins a SPECIFIC ordering the search must still resolve.
    //
    // `!id_search` is load-bearing and NOT redundant with `addr_search` (W2).
    // The dispatch below is `if id_search { .. } else if addr_search { .. }`,
    // and nothing yet makes the two flags mutually exclusive — so when BOTH are
    // supplied the ID evaluator runs. Keying only on `addr_search` would collapse
    // orderings underneath it and leave the original defect fully live for that
    // combination.
    //
    // With a cosigner key at the trunk (`tr(@t, sortedmulti_a(…))`) only the
    // leaf's order drops out, so each set of keys stands for `n` wallets, one for
    // each key at `@t`. The enumeration still gives a set once; the address
    // evaluator tries every key of it at the trunk (`trunk_choices` in all).
    let trunk = crate::synthesize::sorted_leaf_trunk(&d.tree);
    let collapse_orderings =
        (sorted_shape || trunk.is_some()) && (addr_search || tie_search) && !id_search;
    let trunk = trunk.filter(|_| collapse_orderings);
    let trunk_choices: u128 = if trunk.is_some() { n as u128 } else { 1 };

    // --- §5a premise gates (own-only) / Floor 1(ii) every slot supplied ------
    let realized_s: u128 = if opt_in {
        // OPT-IN cosigner-subset search (P3, SPEC §4.3). The cosigner count is
        // UNCERTAIN: the pool is `k_own` own + `m_cosigners` supplied cosigner
        // candidates (which MAY exceed the wallet's true M), and the search ranges
        // over `(own-subset, cosigner-subset, ordering)` per the valid j-strata.
        // `realized_s = s_opt(k_own, m_cosigners, n, sorted)` — NOT s_own, NOT n!.
        // The own-only "refuse extra cosigners" §5a gate does NOT apply here
        // (over-supplying cosigners is the whole point). §6 ceilings (refuse
        // BEFORE cap calibration, so an over-supplied pool cannot DoS):
        //   - `k_own ≤ 256` (the OWN_ACCOUNT_MAX_CEILING — enforced for
        //     `--own-account-max` above, but an `--account`-list opt-in pool
        //     reaches here without that gate, so re-assert on the realized count),
        //   - `m_cosigners ≤ 256` (a sane per-axis cosigner-candidate bound),
        //   - `s_opt ≤ REALIZED_S_MAX` (the combinatorial DoS bound),
        //   - `s_opt` overflow (None) → refuse.
        if k_own > OWN_ACCOUNT_MAX_CEILING {
            return Err(refused(format!(
                "--search-cosigner-subset: {k_own} own-account candidates exceeds the hard \
                 ceiling of {OWN_ACCOUNT_MAX_CEILING}: narrow --account / --own-account-max."
            )));
        }
        if m_cosigners > COSIGNER_SUBSET_MAX_CANDIDATES {
            return Err(refused(format!(
                "--search-cosigner-subset: {m_cosigners} supplied cosigner candidates exceeds \
                 the hard ceiling of {COSIGNER_SUBSET_MAX_CANDIDATES}: narrow the --cosigner \
                 cards (the opt-in space grows as Σ_j C(K_own,j)·C(M_sup,N−j)·N!)."
            )));
        }
        // The opt-in space is non-empty only if SOME valid j-stratum exists:
        // `j ∈ [1, min(k_own, n−1)]` with `(n − j) ≤ m_cosigners` cosigner
        // candidates. The minimum cosigners needed is `n − min(k_own, n−1)`; if
        // even the most-own stratum needs more cosigner cards than supplied, no
        // assignment can fill the slots → NO-MATCH would be the only outcome.
        // Refuse early with an actionable message (s_opt == 0).
        // W1: the SAME predicate the enumeration uses, not the shape alone.
        let s = ps::s_opt(k_own, m_cosigners, n, collapse_orderings).ok_or_else(|| {
            refused("multisig template: opt-in subset-search candidate space overflow")
        })?;
        if s == 0 {
            return Err(ToolkitError::ModeInputViolation {
                mode: "restore",
                flag: "--search-cosigner-subset",
                message: "not enough keys to fill every slot under the opt-in cosigner-subset \
                          search: the supplied own candidates + cosigner candidates cannot fill \
                          all N slots (each assignment needs ≥1 own and ≥1 cosigner). Supply more \
                          --cosigner cards, or raise --own-account-max.",
            });
        }
        // The ceiling is on the wallets tried, the trunk's choices included.
        let tried = s.saturating_mul(trunk_choices);
        if tried > REALIZED_S_MAX {
            return Err(refused(format!(
                "opt-in cosigner-subset search space ({tried} candidates) exceeds the hard ceiling \
                 of {REALIZED_S_MAX}: narrow --own-account-max or supply fewer --cosigner cards."
            )));
        }
        s
    } else if over_supply {
        // OWN-ONLY subset-search. The OWN slots are `j = N − M`; the cosigner
        // cards must be EXACT (own-only — over-supply cosigners needs the P3
        // `--search-cosigner-subset`). Premise-violation table (SPEC §5a):
        //   M' > M (over-supplied cosigners): REFUSE up front (own-only).
        //   M' < M (under-supplied cosigners): NO-MATCH (cannot fill the slots).
        //   own key == a cosigner card: caught by the distinct-keys floor below.
        if m_cosigners >= n {
            // No own slot left (M' ≥ N): either over-supplied cosigners or a
            // degenerate request. Refuse with the own-only / --search-cosigner-
            // subset pointer (the §5a M'>M arm; M'==N leaves zero own slots).
            return Err(ToolkitError::ModeInputViolation {
                mode: "restore",
                flag: "--cosigner",
                message: "own-only subset-search needs EXACT cosigner cards (fewer than the \
                          wallet's slot count, leaving ≥1 own slot): you supplied as many or more \
                          --cosigner cards than slots. If you are unsure which/how many cosigners \
                          belong, use --search-cosigner-subset to over-supply cosigners too.",
            });
        }
        let j = n - m_cosigners; // own slots (1..=n-? ; ≥1 since m_cosigners < n)
        if k_own < j {
            note_different_wallets(ctx, pool.iter(), stderr)?;
            // Fewer own candidates than own slots → cannot fill → NO-MATCH.
            return Err(ToolkitError::ModeInputViolation {
                mode: "restore",
                flag: "--own-account-max",
                message: "not enough own-account candidates to fill the own slots: raise \
                          --own-account-max, or supply the missing --cosigner card(s) (the own \
                          seed fills N − (cosigner count) slots).",
            });
        }
        // §6 hard `realized_s` ceiling (before cap calibration). s_own overflow
        // (None) → refuse.
        // W1: the SAME predicate the enumeration uses, not the shape alone.
        let s = ps::s_own(k_own, j, m_cosigners, collapse_orderings)
            .ok_or_else(|| refused("multisig template: subset-search candidate space overflow"))?;
        let tried = s.saturating_mul(trunk_choices);
        if tried > REALIZED_S_MAX {
            return Err(refused(format!(
                "own-account subset-search space ({tried} candidates) exceeds the hard ceiling of \
                 {REALIZED_S_MAX}: narrow --own-account-max or supply more --cosigner cards."
            )));
        }
        s
    } else {
        // EXACT pool (v0.60.0): the supplied keys must EXACTLY fill the N slots.
        if pool.len() < n {
            note_different_wallets(ctx, pool.iter(), stderr)?;
            return Err(ToolkitError::ModeInputViolation {
                mode: "restore",
                flag: "--cosigner",
                message: "not enough keys to fill every cosigner slot: the count of own keys \
                          (--from at each --account) + --cosigner keys must EQUAL the wallet's \
                          cosigner count. Supply the missing --cosigner <mk1>(s).",
            });
        }
        if pool.len() > n {
            return Err(ToolkitError::ModeInputViolation {
                mode: "restore",
                flag: "--account",
                message: "too many keys for the cosigner slots: the supplied own keys (one per \
                          --account) + --cosigner keys must EXACTLY equal the wallet's cosigner \
                          count. Remove the extra key(s), or specify your exact own account(s) \
                          with --account <N[,N,…]> so the supplied keys exactly fill the N slots.",
            });
        }
        // The engine enumerates exactly n! full permutations of the n pool
        // entries (pool.len() == n), so the realized space is n! = P(n, n); one
        // placement where the order does not matter to the target.
        debug_assert_eq!(
            pool.len(),
            n,
            "the every-slot gate guarantees pool.len() == n"
        );
        if collapse_orderings {
            1
        } else {
            perm_count_u128(n, n)
                .ok_or_else(|| refused("multisig template: candidate space overflow"))?
        }
    };

    // --- Floor 2: reject duplicate supplied keys (BEFORE the search) ---------
    // On the WHOLE pool (own candidates + cosigners) — catches an own-derived key
    // byte-identical to a cosigner card (the §5a own-as-cosigner arm) AND, for
    // the over-supply path, makes distinct subsets ⇒ distinct key SETS the
    // load-bearing collision floor (SPEC §5).
    let pool_key_blobs: Vec<[u8; 65]> = pool.iter().map(|c| c.key.key).collect();
    ps::reject_duplicate_keys(&pool_key_blobs).map_err(map_search_error)?;

    // --- Select the mode + build the evaluator -------------------------------
    // (`id_search` / `addr_search` / `collapse_orderings` are computed above,
    //  because `realized_s` depends on the collapse decision.)
    // SORTED carve-out (SPEC §6.1): a `sortedmulti`/`sortedmulti_a` wallet is
    // ORDER-INDEPENDENT — every key→slot permutation yields the SAME address, so
    // an address-search would find all n! placements (→ Ambiguous) even though
    // they are the SAME wallet. Collapse n! → 1 by restricting the
    // address-search to the identity placement (pool order); the address still
    // matches because order does not change a sorted wallet's scriptPubKey.
    // (id-search is NOT collapsed: `compute_wallet_policy_id` never sorts —
    // `identity.rs` — so the recorded id pins a SPECIFIC order the search must
    // still resolve. Verified: sortedmulti AB-id ≠ BA-id.)

    // --- The enumeration the engine ranks over (SPEC §4) ---------------------
    // OPT-IN: the stratified opt-in space `s_opt` (own-subset × cosigner-subset ×
    // ordering, SPEC §4.3). OVER-SUPPLY (own-only): the own-anchored subset space
    // `s_own` (NOT n!). For a SORTED shape both drop the perm factor
    // ENUMERATION-SIDE (each subset emitted ONCE in identity order), and the
    // EXACT pool has one placement (`Identity`), not n! to be thrown away one by
    // one: 12 keys took half an hour. Otherwise EXACT is the FullPermutation space.
    let enumeration = if opt_in {
        ps::Enumeration::OptIn {
            k_own,
            m_sup: m_cosigners,
            n,
            sorted: collapse_orderings,
        }
    } else if over_supply {
        let j = n - m_cosigners; // own slots (gated ≥1 above)
        ps::Enumeration::OwnAnchored {
            k_own,
            j,
            m: m_cosigners,
            sorted: collapse_orderings,
        }
    } else if collapse_orderings {
        ps::Enumeration::Identity { n }
    } else {
        ps::Enumeration::FullPermutation { n }
    };

    // The fresh-descriptor builder shared by both evaluators: under an
    // assignment (slot → pool index) BUILD the keyed descriptor from the
    // permuted (key, origin, fp) triples. A declared path only excludes a
    // placement; it is never written over a key's own origin.
    let seated = |assignment: &[usize]| {
        seat(
            declared.as_deref(),
            &named_paths,
            &pool,
            assignment,
            collapse_orderings,
            &card_fps,
        )
    };
    // Every wallet the keys of an enumerated assignment stand for: one, or with a
    // sorted leaf under a trunk key one for each key that may sit at the trunk.
    let seatings = |assignment: &[usize]| -> Vec<Vec<usize>> {
        let Some(t) = trunk else {
            return seated(assignment).into_iter().collect();
        };
        assignment
            .iter()
            .filter_map(|&key| {
                seat_around_trunk(
                    declared.as_deref(),
                    &named_paths,
                    &pool,
                    assignment,
                    (t, key),
                    &card_fps,
                )
            })
            .collect()
    };
    let unordered = |slot: usize| collapse_orderings && trunk != Some(slot);
    let build_seated = |assignment: &[usize]| -> Result<md_codec::Descriptor, ToolkitError> {
        let triples: Vec<crate::synthesize::TemplateSlotKey> = assignment
            .iter()
            .enumerate()
            .map(|(slot, &pi)| {
                let (origin, fingerprint) = stated_origin(
                    &pool,
                    assignment,
                    slot,
                    declared.as_deref(),
                    &card_fps,
                    &unordered,
                );
                crate::synthesize::TemplateSlotKey {
                    key: pool[pi].key,
                    fingerprint: fingerprint.to_bytes(),
                    origin: crate::synthesize::derivation_path_to_origin_path(&origin),
                }
            })
            .collect();
        crate::synthesize::build_keyed_template_descriptor(d, &triples)
    };
    // The first cause why a candidate could not be built. An order that puts a
    // bare xpub at a path that is not its own is ruled out by the card; it says
    // nothing if that key has another place.
    let unbuilt: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let note_unbuilt = |seating: &[usize], cause: &ToolkitError| {
        let ruled_out = declared.as_deref().is_some_and(|paths| {
            seating.iter().zip(paths).any(|(&pi, at)| {
                !header_fits(&pool[pi], at) && paths.iter().any(|p| header_fits(&pool[pi], p))
            })
        });
        if !ruled_out {
            let _ = unbuilt.set(cause.message());
        }
    };
    let build_candidate = |assignment: &[usize]| -> Result<md_codec::Descriptor, ToolkitError> {
        let assignment = seated(assignment)
            .ok_or_else(|| bad("a key does not lie at its slot's declared path"))?;
        build_seated(&assignment)
    };

    let by_tie = if tie_search {
        let fits = |key: usize, slot: usize| {
            let path = declared.as_deref().map(|d| &d[slot..=slot]);
            let fingerprint = card_fps.get(slot..=slot).unwrap_or_default();
            seat(path, &named_paths, &pool, &[key], false, fingerprint).is_some()
        };
        let orders = || -> Vec<Vec<usize>> {
            if !collapse_orderings {
                return wallet_tie::orders(n, pool.len(), k_own..pool.len(), &fits);
            }
            // The order does not matter: a seating for each set of keys, and
            // under a trunk key for each key that may sit there.
            wallet_tie::subsets(k_own, n - m_cosigners)
                .into_iter()
                .flat_map(|own| {
                    seatings(&own.into_iter().chain(k_own..pool.len()).collect::<Vec<_>>())
                })
                .collect()
        };
        by_wallet_tie(
            &pool,
            &orders,
            &build_seated,
            ctx.accept_tie_mismatch,
            &ctx.causes(declared.as_deref(), cause::CARD_OR_KEY),
            stderr,
        )?
    } else {
        None
    };

    // Supplied prefix length, recorded for the §3.4a(a) mode. Zero on the
    // address path, which never reads it.
    let mut id_prefix_len: usize = 0;
    let outcome = if id_search {
        // ---- id-search (strong-prefix sized to the realized S) -------------
        let prefix_hex = ctx.expect_wallet_id.as_deref().unwrap();
        let prefix = decode_wallet_id_prefix(prefix_hex)?;
        id_prefix_len = prefix.len();
        // SPEC §2/§3.1: three bands, not two. Below the floor we still refuse;
        // between the floor and the space-sized threshold we ENUMERATE instead
        // of refusing; at or above it nothing changes.
        //
        // `allow_enumerate` is what keeps this restore-only. `verify-bundle`
        // passes `false` and therefore keeps today's refusal, because a verifier
        // must not report PASS on a list of candidate wallets (SPEC §5).
        // The emitter re-derives this band from the CompletionMode it already
        // carries, so it is not stored: one source, not two that can disagree.
        let strength = ps::prefix_strength(prefix.len(), realized_s);
        let enumerate =
            ctx.allow_enumerate && matches!(strength, ps::PrefixStrength::Enumerate { .. });
        if !enumerate {
            ps::validate_prefix_strength(prefix.len(), realized_s).map_err(map_search_error)?;
        }
        let evaluator = |assignment: &[usize], _addr_idx: u64| -> bool {
            let Some(seating) = seated(assignment) else {
                return false; // the card rules this order out
            };
            let id = build_seated(&seating)
                .and_then(|c| md_codec::compute_wallet_policy_id(&c).map_err(ToolkitError::from));
            match id {
                Ok(id) => {
                    let b = id.as_bytes();
                    b.len() >= prefix.len() && b[..prefix.len()] == prefix[..]
                }
                Err(e) => {
                    note_unbuilt(&seating, &e);
                    false
                }
            }
        };
        // id-search / prefix-id NEVER gets early-exit (full-scan ambiguity
        // certification — SPEC §4.4).
        run_capped_search(
            &evaluator,
            &enumeration,
            ps::SearchMode::Id,
            realized_s,
            false,
            enumerate,
            ctx.accept_search_time.as_deref(),
            ctx.recalibrate_threads,
            stderr,
        )?
    } else if addr_search {
        // ---- address-search (full scriptPubKey; collision-free) ------------
        let addr_str = ctx.search_address.as_deref().unwrap();
        let target_spk = address_to_script_pubkey(addr_str, network)?;
        if ctx.search_addr_max <= ctx.search_addr_min {
            return Err(usage(
                "--search-addr-max must be greater than --search-addr-min",
            ));
        }
        let range = ps::AddressRange {
            min: ctx.search_addr_min,
            max: ctx.search_addr_max,
            chains: ctx.search_chain.to_scope(),
        };
        let scope = ctx.search_chain;
        let at_target = |seating: &[usize], addr_idx: u64| -> bool {
            // The engine's address_index encodes (idx << 1) | chain_bit (M2).
            let idx = (addr_idx >> 1) as u32;
            let chain_bit = (addr_idx & 1) as u32;
            // For a single-chain scope the bit is always 0; map it to the real
            // chain (0 receive / 1 change). For Both, the bit IS the chain.
            let chain = match scope {
                CliSearchChain::Receive => 0,
                CliSearchChain::Change => 1,
                CliSearchChain::Both => chain_bit,
            };
            let spk = build_seated(seating)
                .and_then(|cand| candidate_descriptor_string(&cand, network))
                .and_then(|text| {
                    MsDescriptor::<DescriptorPublicKey>::from_str(&text)
                        .map_err(|e| bad(format!("candidate descriptor parse: {e}")))
                })
                .and_then(|parsed| script_pubkey_at(&parsed, chain, idx));
            match spk {
                Ok(spk) => spk == target_spk,
                Err(e) => {
                    note_unbuilt(seating, &e);
                    false
                }
            }
        };
        // Slots of a sorted leaf that differ in use-site are not interchangeable, so
        // every order is tried; two slots alike in use-site, path and fingerprint
        // are, and only their pool order is evaluated.
        let site = |i: usize| {
            let own = d.tlv.use_site_path_overrides.iter().flatten();
            own.clone()
                .find(|(s, _)| usize::from(*s) == i)
                .map_or(&d.use_site_path, |(_, p)| p)
        };
        let alike: Vec<(usize, usize)> =
            if !sorted_shape && crate::synthesize::is_order_independent_shape(&d.tree) {
                (0..n)
                    .flat_map(|j| (0..j).map(move |i| (i, j)))
                    .filter(|&(i, j)| {
                        site(i) == site(j)
                            && declared.as_ref().is_none_or(|p| p[i] == p[j])
                            && card_fps.get(i) == card_fps.get(j)
                    })
                    .collect()
            } else {
                Vec::new()
            };
        let evaluator = |assignment: &[usize], addr_idx: u64| -> bool {
            if alike.iter().any(|&(i, j)| assignment[i] > assignment[j]) {
                return false;
            }
            seatings(assignment).iter().any(|s| at_target(s, addr_idx))
        };
        // address-search is collision-free (full scriptPubKey), so where every key
        // has the same use-site a match is provably unique and first-match
        // early-exit is SAFE on EITHER subset path (own-only over-supply OR opt-in
        // cosigner-subset) — distinct subsets ⇒ distinct key SETS ⇒ distinct
        // scriptPubKey (via the whole-pool distinct-keys floor, SPEC §4.4
        // contract). With `@0/<0;1>/*` beside `@1/<0;2>/*` it is not: two orders of
        // a sorted wallet share every receive address and differ in the change, so
        // there the scan goes on for a second match. The EXACT path keeps `false`
        // (the I-5 regression guard).
        let one_use_site = d.tlv.use_site_path_overrides.is_none();
        let early_exit = (over_supply || opt_in) && one_use_site;
        let found = run_capped_search(
            &evaluator,
            &enumeration,
            ps::SearchMode::Address(range),
            realized_s,
            early_exit,
            false, // address search never enumerates: a scriptPubKey match is exact
            ctx.accept_search_time.as_deref(),
            ctx.recalibrate_threads,
            stderr,
        )?;
        // The engine names the keys; with a trunk key, name the seating too. Two
        // seatings at one address would be two wallets: ambiguous.
        match found {
            ps::SearchOutcome::Unique {
                assignment,
                address_index,
            } if trunk.is_some() => {
                let mut hits = seatings(&assignment);
                hits.retain(|s| at_target(s, address_index));
                match <[Vec<usize>; 1]>::try_from(hits) {
                    Ok([assignment]) => ps::SearchOutcome::Unique {
                        assignment,
                        address_index,
                    },
                    Err(_) => ps::SearchOutcome::Ambiguous,
                }
            }
            other => other,
        }
    } else if let Some(assignment) = by_tie {
        ps::SearchOutcome::Unique {
            assignment,
            address_index: 0,
        }
    } else {
        // ---- no mode given → refuse (SPEC §2 precedence (d)) ---------------
        return Err(ToolkitError::ModeInputViolation {
            mode: "restore",
            flag: "--md1",
            message: "supply a recorded --expect-wallet-id, a --search-address, or explicit \
                      --cosigner @N= assignments to complete a multisig template (the search \
                      needs a target to verify the unique key→slot assignment against).",
        });
    };

    // --- Resolve the outcome (SPEC §6.2 floors) ------------------------------
    let assignment = match outcome {
        ps::SearchOutcome::Unique { assignment, .. } => assignment,
        ps::SearchOutcome::None => {
            let target = match id_search {
                true => "--expect-wallet-id",
                false => "--search-address: the address",
            };
            if let Some(cause) = unbuilt.get() {
                return Err(not_checked(target, cause, &pool, declared.as_deref()));
            }
            let no_fingerprint = pool.iter().any(|k| k.fingerprint == Fingerprint::default())
                && card_fps.iter().filter(|f| f.is_some()).count() < n;
            if id_search && no_fingerprint {
                return Err(wallet_id_not_checked());
            }
            writeln!(stderr, "✗ NO MATCH").map_err(ToolkitError::Io)?;
            let target = match id_search {
                true => "--expect-wallet-id is another wallet's",
                false => "--search-address is not one of its addresses in the range searched",
            };
            // Only the chosen chain was searched.
            let other_chain = match ctx.search_chain {
                _ if id_search => "",
                CliSearchChain::Receive => {
                    " (only receive addresses were searched: for a change address add \
                     --search-chain both)"
                }
                CliSearchChain::Change => {
                    " (only change addresses were searched: for a receive address use \
                     --search-chain both)"
                }
                CliSearchChain::Both => "",
            };
            let last = format!("{target}{other_chain}, or {}", cause::CARD_OR_KEY);
            let note = ctx.cause_note(declared.as_deref(), &last);
            writeln!(stderr, "{note}").map_err(ToolkitError::Io)?;
            return Err(ToolkitError::RestoreMismatch {
                reference: "multisig-template-search",
                derived: "no key→slot assignment of the supplied keys".to_string(),
                expected: "the recorded wallet (--expect-wallet-id / --search-address)".to_string(),
                slot: None,
            });
        }
        ps::SearchOutcome::Ambiguous => {
            writeln!(stderr, "✗ AMBIGUOUS").map_err(ToolkitError::Io)?;
            if id_search {
                return Err(bad(
                    "multisig template completion is AMBIGUOUS: two or more key→slot assignments \
                     match, so the wallet is not uniquely determined. Use --search-address or a \
                     longer --expect-wallet-id.",
                ));
            }
            // Whole key cards name the wallet, where this search would read them.
            let named = |k: &CandidateKey| k.card.as_ref().is_some_and(NamedCard::names_a_wallet);
            let cards = if ctx.use_wallet_ties && !opt_in && pool.iter().any(named) {
                "You gave whole key cards (mk1): leave --search-address out, and they name the \
                 wallet. Or search"
            } else {
                "Search"
            };
            return Err(bad(format!(
                "multisig template completion is AMBIGUOUS: two or more key→slot assignments have \
                 this address and may differ in their other addresses, so the wallet is not \
                 uniquely determined. {cards} with an address of the other chain (for a change \
                 address add --search-chain change), or use --expect-wallet-id. Give the places \
                 with --cosigner @N= only if you know them: a wrong order has this address too."
            )));
        }
        ps::SearchOutcome::Enumerated { assignments } => {
            // SPEC §3.3/§3.5. The cap is applied BEFORE deriving addresses:
            // an address costs a descriptor build + a miniscript parse +
            // script_pubkey_at, paid AFTER the cost estimate, so deriving for
            // every match and truncating afterwards puts unbudgeted work outside
            // the budget.
            let match_count = assignments.len();
            let truncated = match_count > LIST_CAP;
            let mut rows: Vec<CandidateRow> = Vec::new();
            for asg in assignments.iter().take(LIST_CAP) {
                let cand = build_candidate(asg)?;
                let id = md_codec::compute_wallet_policy_id(&cand).map_err(ToolkitError::from)?;
                let descriptor = candidate_descriptor_string(&cand, network)?;
                let parsed = MsDescriptor::<DescriptorPublicKey>::from_str(&descriptor)
                    .map_err(|e| bad(format!("candidate descriptor parse: {e}")))?;
                let addrs = crate::derive_address::derive_receive_addresses(
                    &parsed,
                    1,
                    network.to_bitcoin_network(),
                )?;
                rows.push(CandidateRow {
                    wallet_policy_id: hex::encode(id.as_bytes()),
                    assignment: seated(asg)
                        .unwrap_or_else(|| asg.clone())
                        .iter()
                        .enumerate()
                        .map(|(slot, &pi)| (slot, pool[pi].fingerprint.to_string()))
                        .collect(),
                    first_address: addrs.first().cloned().unwrap_or_default(),
                });
            }
            // A3: "same wallet, different labelling" holds ONLY where matches
            // differ by ORDERING. On the subset paths they differ by key SET, so
            // claiming interchangeability there would tell the operator that
            // genuinely different wallets are the same one.
            let order_independent =
                sorted_shape && matches!(enumeration, ps::Enumeration::FullPermutation { .. });
            return Ok(MultisigCompletion::Listed(CandidateList {
                rows,
                match_count,
                truncated,
                prefix_hex: ctx.expect_wallet_id.clone().unwrap_or_default(),
                prefix_bytes: id_prefix_len,
                required_bytes: ps::required_prefix_bytes(realized_s),
                realized_space: realized_s,
                realized_space_kind: match enumeration {
                    ps::Enumeration::FullPermutation { .. } => "n_factorial",
                    ps::Enumeration::Identity { .. } => "one_placement",
                    ps::Enumeration::OwnAnchored { .. } => "own_anchored_subsets",
                    ps::Enumeration::OptIn { .. } => "opt_in_subsets",
                },
                order_independent,
            }));
        }
    };

    // --- Build the completed watch-only wallet (the caller emits/binds) ------
    // With a trunk key the assignment is seated already; to seat it again could
    // move the trunk's key.
    let assignment = match trunk {
        Some(_) => assignment,
        None => seated(&assignment)
            .ok_or_else(|| bad("a key does not lie at its slot's declared path"))?,
    };
    let completed = build_seated(&assignment)?;
    // SPEC §3.4a(a): record WHICH mode resolved this, so the shared emitter
    // claims only what the mode supports.
    let mode = if id_search {
        CompletionMode::IdSearch {
            prefix_bytes: id_prefix_len,
            required_bytes: ps::required_prefix_bytes(realized_s),
        }
    } else if tie_search {
        CompletionMode::WalletTie
    } else {
        CompletionMode::AddressSearch
    };
    Ok(MultisigCompletion::Completed(MultisigCompletionOutcome {
        completed,
        pool,
        assignment,
        mode,
    }))
}

/// Decode a `--cosigner` card — one or more `mk1` chunks, or a single bare xpub
/// — into a `CandidateKey`. mk1 carries the origin (fingerprint + path); a bare
/// xpub has no origin so it gets an EMPTY origin, and takes the one the template
/// states for its slot ([`stated_origin`]; the search still verifies via id/addr;
/// the mk1 is the norm). The fallible inner is `try_decode_cosigner_card`.
fn decode_cosigner_card(
    chunks: &[&str],
    network: CliNetwork,
) -> Result<CandidateKey, ToolkitError> {
    let first = chunks.first().copied().unwrap_or("");
    if first.to_lowercase().starts_with("mk1") {
        try_decode_cosigner_card(chunks)
    } else {
        if chunks.len() != 1 {
            return Err(bad("--cosigner: a bare xpub is a single value"));
        }
        let xpub = Xpub::from_str(first).map_err(|e| bad(format!("--cosigner xpub parse: {e}")))?;
        let _ = network; // network kind is informational for a watch-only xpub
        Ok(CandidateKey {
            key: md_codec::AccountKey::from_xpub(&xpub),
            fingerprint: Fingerprint::default(),
            origin: DerivationPath::master(),
            header: Some((xpub.depth, xpub.child_number)),
            is_own: false,
            card: None,
        })
    }
}

/// Decode a complete mk1 card (all its chunks) into a `CandidateKey`. Returns
/// the codec error verbatim (so the greedy grouper can detect an incomplete
/// set, and the leftover-chunks path can surface the real "received K chunks,
/// header declares total = M" message).
fn try_decode_cosigner_card(chunks: &[&str]) -> Result<CandidateKey, ToolkitError> {
    crate::repair::decode_mk1(chunks)
        .map(|card| candidate_from_card(chunks, card))
        .map_err(|e| crate::repair::grouped_key_error(chunks, cosigner_decode_error(e)))
}

fn cosigner_decode_error(e: mk_codec::Error) -> ToolkitError {
    bad(format!(
        "--cosigner mk1 decode: {}",
        crate::friendly::friendly_mk_codec(&e)
    ))
}

fn candidate_from_card(chunks: &[&str], kc: mk_codec::KeyCard) -> CandidateKey {
    CandidateKey {
        card: Some(NamedCard::new(chunks, &kc)),
        key: md_codec::AccountKey::from_xpub(&kc.xpub),
        fingerprint: kc.origin_fingerprint.unwrap_or_default(),
        origin: kc.origin_path,
        header: None,
        is_own: false,
    }
}

/// Parse a `--allow-search-time` duration: a positive integer with a `s`/`m`/
/// `min`/`h` suffix (e.g. `90s`, `30m`, `2h`). No suffix → seconds. The forced
/// acknowledgment for searches above the 1-hour ceiling (SPEC §6.4).
fn parse_search_duration(s: &str) -> Result<std::time::Duration, ToolkitError> {
    let s = s.trim();
    let (num_str, mult): (&str, u64) = if let Some(p) = s.strip_suffix("min") {
        (p, 60)
    } else if let Some(p) = s.strip_suffix('h') {
        (p, 3600)
    } else if let Some(p) = s.strip_suffix('m') {
        (p, 60)
    } else if let Some(p) = s.strip_suffix('s') {
        (p, 1)
    } else {
        (s, 1)
    };
    let n: u64 = num_str.trim().parse().map_err(|_| {
        usage(format!(
            "--allow-search-time `{s}`: expected e.g. 90s/30m/2h"
        ))
    })?;
    Ok(std::time::Duration::from_secs(n.saturating_mul(mult)))
}

/// P((pool), n) — the number of injective placements of `pool` distinct keys
/// into `n` slots: `pool! / (pool-n)!`. `None` on `u128` overflow or `pool < n`.
fn perm_count_u128(pool: usize, n: usize) -> Option<u128> {
    if pool < n {
        return None;
    }
    let mut p: u128 = 1;
    for i in 0..n {
        p = p.checked_mul((pool - i) as u128)?;
    }
    Some(p)
}

/// Map a `permutation_search::SearchError` to a `ToolkitError`. Floor errors
/// (duplicate keys, weak prefix, time ceiling) are funds-safety refusals (exit
/// 4); the structural ones (empty/too-large) are bad input.
fn map_search_error(e: mnemonic_toolkit::permutation_search::SearchError) -> ToolkitError {
    use mnemonic_toolkit::permutation_search::SearchError as SE;
    // Exit-code spec §3: duplicate cosigner keys are an input that breaks the
    // verb's rules (2); a prefix too short to identify a wallet, the search-time
    // ceiling and an oversized search space are guardrails (8). The message
    // keeps its "multisig-template-floor mismatch" wording.
    let floor = |e: &SE| {
        format!(
            "restore: multisig-template-floor mismatch — derived {e}, expected distinct \
             cosigner keys + a strong --expect-wallet-id prefix"
        )
    };
    match e {
        SE::DuplicateKeys { .. } => bad(floor(&e)),
        SE::PrefixTooShort { .. } => refused(floor(&e)),
        SE::SearchTimeExceedsCeiling { .. } | SE::AcceptSearchTimeTooLow { .. } => {
            refused(e.to_string())
        }
        SE::SearchSpaceTooLarge { .. } => refused(e.to_string()),
        SE::EmptySearchSpace => bad(e.to_string()),
    }
}

/// Run the engine under the adaptive cap (SPEC §6.4): calibrate per-candidate
/// cost, decide silent / progress / refuse-unless-acknowledged, then search.
///
/// `enumeration` is the rank space the engine drives — `FullPermutation` for the
/// v0.60.0 EXACT pool, `OwnAnchored` for the over-supply subset-search (SPEC
/// §4). `realized_perms` is its cardinality (`n!` / `s_own`). `early_exit` is the
/// §4.4 knob: `true` ONLY for the over-supply collision-free address-search; the
/// exact path + all id/prefix-id paths pass `false` (byte-unchanged).
#[allow(clippy::too_many_arguments)]
fn run_capped_search<Ev, E: Write>(
    evaluator: &Ev,
    enumeration: &mnemonic_toolkit::permutation_search::Enumeration,
    mode: mnemonic_toolkit::permutation_search::SearchMode,
    realized_perms: u128,
    early_exit: bool,
    collect_all: bool,
    accept_search_time: Option<&str>,
    recalibrate: bool,
    stderr: &mut E,
) -> Result<mnemonic_toolkit::permutation_search::SearchOutcome, ToolkitError>
where
    Ev: mnemonic_toolkit::permutation_search::CandidateEvaluator,
{
    use mnemonic_toolkit::permutation_search as ps;
    // The EXHAUSTIVE candidate count: the realized permutation count × the
    // address range (id-search has outer=1). The cap (SPEC §6.4) must estimate
    // the WHOLE scan, not just the permutation count — an address-search over a
    // wide range can dwarf the permutations.
    let outer: u128 = match mode {
        ps::SearchMode::Id => 1,
        ps::SearchMode::Address(range) => u128::from(range.outer_count()),
    };
    let realized_total = realized_perms.saturating_mul(outer);
    // Calibrate per-candidate cost on this machine, then cap.
    // Calibrate against the SAME enumeration the scan will walk, so the sample
    // pays the unrank cost and touches the same strata the real loop does.
    let per = ps::calibrate_per_candidate(evaluator, enumeration, 64, 0);
    // THREAD COUNT: flag > config > measure-and-record. See resolve_threads.
    // A handful of orders measures nothing: the probe would pick 1 thread and
    // record that for every later search.
    let threads = if realized_perms < PROBE_FLOOR {
        if recalibrate {
            let _ = writeln!(
                stderr,
                "note: --recalibrate-threads measured nothing: this search has fewer than \
                 {PROBE_FLOOR} orders of the keys. It uses all cores, and a recorded number stays."
            );
        }
        recorded_threads()
            .filter(|_| !recalibrate)
            .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
    } else {
        resolve_threads(evaluator, enumeration, recalibrate, stderr)
    }
    .min(usize::try_from(realized_total).unwrap_or(usize::MAX));
    let accept = match accept_search_time {
        Some(s) => Some(parse_search_duration(s)?),
        None => None,
    };
    let total = u64::try_from(realized_total).unwrap_or(u64::MAX);
    // NO TIME CEILING (operator ruling 2026-09-17). `cap_decision` no longer
    // refuses; it only decides whether the run is short enough to stay silent.
    let announce = match ps::cap_decision(total, per, threads, accept).map_err(map_search_error)? {
        ps::CapDecision::RunSilent { .. } => None,
        ps::CapDecision::RunWithProgress { estimate } => Some(estimate),
    };

    // The EXACT path + every id/prefix-id path pass `early_exit=false` (the
    // v0.60.0 full-scan-with-2nd-match ambiguity certification, byte-unchanged);
    // the over-supply collision-free address-search opts into `true` (SPEC §4.4).
    // MEASURE, DO NOT PREDICT (2026-09-17, found by running it twice).
    //
    // The first design multiplied the candidate count by a single-threaded
    // per-candidate cost and announced that as wall-clock: 201,329,664
    // candidates announced "5m 57s" and finished in 39.4s, 9.1x over-stated.
    // Dividing by the thread count then flipped it the other way -- the same
    // scan announced NOTHING and ran 39.2s in total silence, because a
    // single-threaded sample measures ~3.6us/candidate uncontended while 24
    // threads actually cost ~4.7us each once they are competing for memory
    // bandwidth. `total x per / threads` silently assumes 100% parallel
    // efficiency; the real figure here is ~77%, and it is a property of the
    // machine, not a constant worth hard-coding.
    //
    // So the announce decision is no longer a prediction. The scan starts
    // immediately, and a watcher thread derives the projection from OBSERVED
    // throughput after a short warm-up. If the projected total crosses the
    // threshold it announces THEN and keeps ticking; otherwise it stays quiet
    // and the operator never sees a number at all. The cost is that the first
    // line appears a beat late rather than instantly -- which is the right
    // trade against announcing a figure that is wrong by 9x, or staying silent
    // through a 39-second wait.
    //
    // `announce` (the pre-scan estimate) is retained ONLY as the silent-path
    // fast exit: when even the optimistic serial-derived figure is far below
    // the threshold there is no point starting a watcher.
    let _ = &announce;

    let scanned = std::sync::atomic::AtomicU64::new(0);
    let done = std::sync::atomic::AtomicBool::new(false);
    let started = std::time::Instant::now();
    let outcome = std::thread::scope(|scope| {
        let reporter_scanned = &scanned;
        let reporter_done = &done;
        scope.spawn(move || {
            // WARM-UP, then decide from measured throughput. Long enough that
            // thread start-up and cold caches do not dominate the sample, short
            // enough that a genuinely long scan is announced while the operator
            // is still looking at the terminal.
            let warmup = std::time::Duration::from_millis(WARMUP_MS);
            let tick = std::time::Duration::from_secs(PROGRESS_TICK_SECS);
            let mut announced = false;
            let mut since_tick = std::time::Duration::ZERO;
            // Poll FAST so a short search is not taxed by the watcher: the
            // scope joins this thread, so the poll interval is a floor on every
            // restore's runtime. 25ms is invisible next to a search worth
            // reporting on, and negligible for one that is not.
            let step = std::time::Duration::from_millis(25);
            loop {
                std::thread::sleep(step);
                if reporter_done.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                let elapsed = started.elapsed();
                let n = reporter_scanned.load(std::sync::atomic::Ordering::Relaxed);
                if elapsed < warmup || n == 0 {
                    continue;
                }
                // Observed throughput -> projected TOTAL wall-clock. No serial
                // model, no parallel-efficiency assumption: this is the rate the
                // machine is actually achieving, right now, with every thread
                // already contending.
                let per_obs = elapsed.as_secs_f64() / n as f64;
                let projected = std::time::Duration::from_secs_f64(total as f64 * per_obs);
                if !announced {
                    if projected < ps::SILENT_THRESHOLD {
                        // Short enough that the operator will not wonder. Stay
                        // quiet and stop watching: no number is better than a
                        // number nobody needed.
                        return;
                    }
                    eprintln!(
                        "searching {total} candidate assignment(s) — estimated {} \
                         (measured; press Ctrl-C to stop)",
                        human_duration(projected)
                    );
                    announced = true;
                    since_tick = std::time::Duration::ZERO;
                    continue;
                }
                since_tick += step;
                if since_tick < tick {
                    continue;
                }
                since_tick = std::time::Duration::ZERO;
                let pct = (n as f64 / total as f64 * 100.0).min(100.0);
                let left = (total.saturating_sub(n)) as f64 * per_obs;
                eprintln!(
                    "  …{pct:.1}% — {n}/{total} scanned, ~{} remaining",
                    human_duration(std::time::Duration::from_secs_f64(left.max(0.0)))
                );
            }
        });
        let out = ps::search_enumerated_with_progress(
            enumeration,
            evaluator,
            mode,
            early_exit,
            collect_all,
            Some(threads),
            Some(&scanned),
        );
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        out
    });
    let _ = writeln!(
        stderr,
        "  scan complete in {}",
        human_duration(started.elapsed())
    );
    outcome.map_err(map_search_error)
}

/// Resolve the search thread count: **explicit flag > recorded config >
/// measure this machine and record it**.
///
/// The optimum is not derivable from the core count: on an i7-13700K (8P+8E, 24
/// logical) the measured curve is flat from 18 to 24 threads and falls away
/// below 12. Which rung is best varies by machine, so it is measured rather than
/// ruled.
///
/// (An earlier version of this comment blamed memory bandwidth for 24 threads
/// being 25% slower than 20. That was a static-sharding straggler effect in our
/// own engine, fixed by the work queue, not a hardware limit.)
///
/// Measuring on every run would tax every short search to benefit the rare long
/// one, so the result is recorded in `~/.mnemonic/mt.conf` and reused.
///
/// EVERY failure path here falls back to the core count and carries on: a
/// tuning knob must never be able to stop a wallet recovery.
///
/// See [`recorded_threads`] for the reading side.
fn resolve_threads<Ev, E: Write>(
    evaluator: &Ev,
    enumeration: &mnemonic_toolkit::permutation_search::Enumeration,
    recalibrate: bool,
    stderr: &mut E,
) -> usize
where
    Ev: mnemonic_toolkit::permutation_search::CandidateEvaluator,
{
    use mnemonic_toolkit::{config, permutation_search as ps};

    if let Some(t) = recorded_threads().filter(|_| !recalibrate) {
        return t;
    }

    // Measure. The probe runs the REAL evaluator over real unranked assignments
    // so it pays the same per-candidate cost and suffers the same contention.
    let (best, results) = ps::probe_threads(evaluator, enumeration, PROBE_CANDIDATES);
    let _ = writeln!(
        stderr,
        "measuring search threads on this machine (one-off; \
         --recalibrate-threads to redo)…"
    );
    for (t, rate) in &results {
        let _ = writeln!(
            stderr,
            "    {t:>3} threads  {:.1}M candidates/s",
            rate / 1e6
        );
    }
    let ncpu = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    match config::store(
        "search",
        &[
            ("threads", best.to_string()),
            ("measured_logical_cores", ncpu.to_string()),
        ],
    ) {
        Some(p) => {
            let _ = writeln!(
                stderr,
                "    chose {best} threads; recorded in {}",
                p.display()
            );
        }
        None => {
            // Read-only home, no HOME set, a full disk — all fine. We measured,
            // we will use the result now, and we will measure again next time.
            let _ = writeln!(
                stderr,
                "    chose {best} threads (could not write ~/.mnemonic/mt.conf; \
                 will re-measure next run)"
            );
        }
    }
    best
}

/// Candidates swept per ladder rung when measuring.
///
/// Sized so thread start-up and cold caches do not dominate: the first cut used
/// 200,000 (~30ms/rung), far too short to rank anything. ~0.6s/rung, once per
/// machine.
const PROBE_CANDIDATES: u64 = 4_000_000;

/// The smallest search that is worth measuring threads for.
const PROBE_FLOOR: u128 = 10_000;

/// Seconds between progress lines during a long search.
const PROGRESS_TICK_SECS: u64 = 10;

/// How long to let the scan run before judging its throughput. Long enough that
/// thread start-up and cold caches do not dominate the sample; short enough that
/// a long scan is announced while the operator is still watching.
const WARMUP_MS: u64 = 1200;

/// Render a duration the way an operator reads a clock, not the way `Debug`
/// renders a `Duration` (`5461.0908s` is not an answer to "how long?").
fn human_duration(d: std::time::Duration) -> String {
    let s = d.as_secs();
    if s < 60 {
        let ms = d.as_millis();
        return if ms < 1000 {
            format!("{ms}ms")
        } else {
            format!("{:.1}s", d.as_secs_f64())
        };
    }
    if s < 3600 {
        return format!("{}m {}s", s / 60, s % 60);
    }
    if s < 86_400 {
        return format!("{}h {}m", s / 3600, (s % 3600) / 60);
    }
    format!("{}d {}h", s / 86_400, (s % 86_400) / 3600)
}

/// Convert a candidate keyed `md_codec::Descriptor` to its watch-only miniscript
/// descriptor STRING via the #25 per-`@N` multipath reconstruction
/// (`faithful_multisig_descriptor`'s engine), so the address derivation reads
/// the SAME fresh assembly the id does. `pub(crate)` so `verify-bundle`'s
/// multisig-template recompose reuses the IDENTICAL engine restore emits with
/// (funds-safety parity across the two surfaces).
pub(crate) fn candidate_descriptor_string(
    cand: &md_codec::Descriptor,
    network: CliNetwork,
) -> Result<String, ToolkitError> {
    faithful_multisig_descriptor(cand, network)
}

const EXPLICIT_WITHOUT_VERIFYING: &str = "warning: explicit --cosigner @N= mode builds the \
     wallet from the ASSERTED key→slot assignment WITHOUT verifying it against a recorded \
     id/address. A wrong assignment produces a wrong wallet silently. Record + check \
     --expect-wallet-id or a receive address.";

/// The same for keys without places: one order, or the one that a tie names.
const UNPLACED_WITHOUT_VERIFYING: &str = "warning: restore builds the wallet from the keys given \
     WITHOUT verifying it against a recorded id/address. A wrong key produces a wrong wallet \
     silently. Record + check --expect-wallet-id or a receive address.";

/// What the key cards say of the wallet that `restore` completed, before
/// anything of it is shown: V1 to V3 of SPEC_mk1_optional_wallet_tie 5.5, and
/// the "WITHOUT verifying" warning where nothing vouches for the wallet. V2 is
/// the refusal. `true`: a reference or a key card holds, so the id gets its tick.
fn tie_verdict<E: Write>(
    d: &md_codec::Descriptor,
    ctx: &MultisigCompletionCtx,
    outcome: &MultisigCompletionOutcome,
    args: &RestoreArgs,
    network: CliNetwork,
    stderr: &mut E,
) -> Result<(bool, serde_json::Value), ToolkitError> {
    use mnemonic_toolkit::permutation_search as ps;
    let explicit = outcome.mode == CompletionMode::Explicit;
    let compared = !matches!(outcome.mode, CompletionMode::WalletTie)
        && (!explicit || args.expect_wallet_id.is_some());
    // A short id prefix also fits other wallets: it does not outweigh the cards.
    let reference = match &outcome.mode {
        CompletionMode::AddressSearch => Some(wallet_tie::Reference::Address),
        CompletionMode::IdSearch {
            prefix_bytes,
            required_bytes,
        } => (prefix_bytes >= required_bytes).then_some(wallet_tie::Reference::WalletId),
        CompletionMode::Explicit => match args.expect_wallet_id.as_deref() {
            Some(prefix) => {
                let len = decode_wallet_id_prefix(prefix)?.len();
                ps::validate_prefix_strength(len, 1)
                    .is_ok()
                    .then_some(wallet_tie::Reference::WalletId)
            }
            None => None,
        },
        CompletionMode::WalletTie => None,
    };
    let asked = wallet_tie::Asked {
        one_key: false,
        causes: ctx.causes(declared_paths(d)?.as_deref(), cause::CARD_OR_KEY),
        placed: explicit,
        accept: args.accept_tie_mismatch,
        reference,
    };
    let cards: Vec<&NamedCard> = outcome
        .assignment
        .iter()
        .filter_map(|&key| outcome.pool[key].card.as_ref())
        .collect();
    let (verdict, lines) = wallet_tie::verdict(&outcome.completed, &cards, &asked)?;
    for line in lines {
        writeln!(stderr, "{line}").map_err(ToolkitError::Io)?;
    }
    let descriptor = candidate_descriptor_string(&outcome.completed, network)?;
    let shown = addresses_on_stdout(args);
    if verdict.wants_a_second_address() {
        emit_addresses_not_shown(&descriptor, shown, network, stderr)?;
    }
    // A `multi` and a `sortedmulti` wallet of the same keys can share the address
    // given, and the next one too: show one that they do not share.
    let nothing = verdict == wallet_tie::Verdict::Nothing;
    let accepted = matches!(verdict, wallet_tie::Verdict::Accepted { by_id: false });
    let apart = match asked.reference {
        Some(wallet_tie::Reference::Address) if nothing || accepted => {
            address_apart_from_twin(&descriptor, ctx)?
        }
        _ => None,
    };
    if let Some((index, address)) = apart {
        if nothing {
            let line = wallet_tie::ACCEPTED_BY_ADDRESS;
            writeln!(stderr, "warning: {line}").map_err(ToolkitError::Io)?;
        }
        // `emit_addresses_not_shown` has printed this line already, or not.
        if nothing || index >= 2 || index < shown {
            writeln!(stderr, "{}", apart_note(index, &address)).map_err(ToolkitError::Io)?;
        }
    }
    let vouched = verdict == wallet_tie::Verdict::Named;
    let strong = asked.reference.is_some();
    if !compared && !vouched {
        let warning = match explicit {
            true => EXPLICIT_WITHOUT_VERIFYING,
            false => UNPLACED_WITHOUT_VERIFYING,
        };
        writeln!(stderr, "{warning}").map_err(ToolkitError::Io)?;
    }
    let key_cards = match verdict {
        wallet_tie::Verdict::Named => Some(true),
        wallet_tie::Verdict::Doubtful | wallet_tie::Verdict::Accepted { .. } => Some(false),
        wallet_tie::Verdict::NotKnown | wallet_tie::Verdict::Nothing => None,
    };
    let given = |reference: bool| (reference && strong).then_some(true);
    let checks = json!({
        "search_address": given(args.search_address.is_some()),
        "wallet_id": given(args.expect_wallet_id.is_some()),
        "key_cards": key_cards,
    });
    Ok((strong || vouched, checks))
}

/// EXPLICIT mode (Mode B, SPEC §4.3): all `--cosigner @N=` assigned, no search.
/// Build directly from the asserted assignment + fire the §3.4 warning. No
/// verification (operator's risk) — but the every-slot gate + distinct-keys gate
/// still apply. Returns the neutral [`MultisigCompletionOutcome`] (the caller
/// emits/binds).
fn complete_explicit_assignment<E: Write>(
    d: &md_codec::Descriptor,
    own_keys: &[CandidateKey],
    assigned: &std::collections::BTreeMap<u8, CandidateKey>,
    (declared, card_fps): (Option<&[DerivationPath]>, &[Option<Fingerprint>]),
    expect_wallet_id: Option<(&str, String)>,
    stderr: &mut E,
) -> Result<MultisigCompletionOutcome, ToolkitError> {
    use mnemonic_toolkit::permutation_search as ps;
    let n = d.n as usize;
    if own_keys.len() != 1 {
        return Err(usage(
            "explicit --cosigner @N= mode supports a single own account (one --account)",
        ));
    }
    let own = &own_keys[0];

    // Place keys: each @N from `assigned`, the own key at the one slot it isn't
    // covering (inferred by the slot not in `assigned`). Every slot must be
    // covered exactly once.
    let mut slots: Vec<Option<CandidateKey>> = vec![None; n];
    for (&pos, ck) in assigned {
        slots[pos as usize] = Some(ck.clone());
    }
    // The own key fills the single uncovered slot.
    let empty: Vec<usize> = (0..n).filter(|i| slots[*i].is_none()).collect();
    if empty.len() != 1 {
        return Err(assign_all_but_own());
    }
    slots[empty[0]] = Some(own.clone());

    let placed: Vec<CandidateKey> = slots.into_iter().map(|s| s.unwrap()).collect();
    // Distinct-keys floor.
    let blobs: Vec<[u8; 65]> = placed.iter().map(|c| c.key.key).collect();
    ps::reject_duplicate_keys(&blobs).map_err(map_search_error)?;

    // §3.4: an explicit assignment that no wallet id is compared with is
    // UNVERIFIED. `restore` and `verify-bundle` say it later: the key cards may
    // vouch for the wallet.

    let seating: Vec<usize> = (0..n).collect();
    let triples: Vec<crate::synthesize::TemplateSlotKey> = placed
        .iter()
        .enumerate()
        .map(|(slot, c)| {
            let (origin, fingerprint) =
                stated_origin(&placed, &seating, slot, declared, card_fps, &|_| false);
            crate::synthesize::TemplateSlotKey {
                key: c.key,
                fingerprint: fingerprint.to_bytes(),
                origin: crate::synthesize::derivation_path_to_origin_path(&origin),
            }
        })
        .collect();
    let no_fingerprint = triples.iter().any(|t| t.fingerprint == [0u8; 4]);
    let completed = crate::synthesize::build_keyed_template_descriptor(d, &triples)?;

    // A2 (2026-09-17): HONOUR `--expect-wallet-id` HERE. This path used to
    // discard it structurally -- the prefix lives on `MultisigCompletionCtx`
    // and this function never received one -- so a WRONG assertion plus the
    // operator's TRUE recorded id emitted a DIFFERENT wallet at exit 0 under a
    // `✓ wallet-id (completed)` line. The warning of a run without an id tells
    // the operator to "Record + check --expect-wallet-id", so the one mode with
    // no other cross-check was ignoring the only check it advertises.
    //
    // Explicit mode stays UNVERIFIED when no id is supplied (that is the
    // operator's stated risk, and the warning covers it). But when an id IS
    // supplied it is an assertion about the RESULT, and a result that
    // contradicts it must refuse rather than print a success tick.
    if let Some((prefix_hex, note)) = expect_wallet_id {
        let prefix = decode_wallet_id_prefix(prefix_hex)?;
        let id = md_codec::compute_wallet_policy_id(&completed).map_err(ToolkitError::from)?;
        let got = id.as_bytes();
        if got.len() < prefix.len() || got[..prefix.len()] != prefix[..] {
            if no_fingerprint {
                return Err(wallet_id_not_checked());
            }
            let _ = writeln!(stderr, "✗ NO MATCH");
            let _ = writeln!(stderr, "{note}");
            return Err(ToolkitError::RestoreMismatch {
                reference: "multisig-template-explicit",
                derived: format!("wallet-id {}", hex::encode(got)),
                expected: format!(
                    "--expect-wallet-id {prefix_hex} — the asserted --cosigner @N= placement \
                     does NOT build the wallet you recorded; re-check the placements, or drop \
                     them and let the search resolve the assignment"
                ),
                slot: None,
            });
        }
        // A match of a few bytes is not the match of an id.
        let _ = if prefix.len() == got.len() {
            writeln!(
                stderr,
                "note: the whole wallet id given with --expect-wallet-id is this wallet's."
            )
        } else {
            writeln!(
                stderr,
                "note: --expect-wallet-id gave {} of the {} bytes of a wallet id, and this \
                 wallet's id begins with them. Another wallet's can too. The whole id is {}: \
                 compare it with your record.",
                prefix.len(),
                got.len(),
                hex::encode(got)
            )
        };
    }

    let assignment: Vec<usize> = (0..n).collect();
    Ok(MultisigCompletionOutcome {
        completed,
        pool: placed,
        assignment,
        mode: CompletionMode::Explicit,
    })
}

/// Build + emit the completed watch-only multisig wallet (text or JSON). The
/// `assignment` maps slot → `pool` index; `pool[assignment[i]]` is the key at
/// `@i`. Prints the descriptor + first receive addresses + the completed
/// `WalletPolicyId`, with a tick only when the status in `verification` is "verified": the wallet was
/// compared with a wallet id, an address, or the wallet that a key card names.
fn emit_completed_multisig<W: Write, E: Write>(
    outcome: &MultisigCompletionOutcome,
    verification: &serde_json::Value,
    args: &RestoreArgs,
    network: CliNetwork,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    // The four pieces always travel together and are exactly what the outcome
    // IS, so taking them apart at the call site only to reassemble them here was
    // four chances to pass the wrong one — and it pushed this past clippy's
    // argument limit, which was the signal rather than the problem.
    let cand = &outcome.completed;
    let pool = outcome.pool.as_slice();
    let assignment = outcome.assignment.as_slice();
    let mode = &outcome.mode;
    // SPEC §3.8 — MANDATORY and un-suppressible. It goes to stderr even under
    // `--json` (the envelope carries it too): a stderr-only warning is invisible
    // to a script reading `.wallets[0].descriptor`, and that consumer is the one
    // most likely to act on a wrong wallet unattended. No flag silences it, and
    // it is emitted BEFORE the wallet so a human reading top-down meets the
    // caveat first.
    if let CompletionMode::IdSearch {
        prefix_bytes,
        required_bytes,
    } = mode
    {
        if prefix_bytes < required_bytes {
            let _ = write!(
                stderr,
                "{}",
                uniqueness_warning_block(*prefix_bytes, *required_bytes)
            );
        }
    }
    let descriptor = candidate_descriptor_string(cand, network)?;
    let parsed = MsDescriptor::<DescriptorPublicKey>::from_str(&descriptor)
        .map_err(|e| bad(format!("completed descriptor parse: {e}")))?;
    if parsed.to_string() != descriptor {
        return Err(internal(
            "completed multisig descriptor does not survive a parse→print round-trip; refusing.",
        ));
    }
    crate::timelock_advisory::emit_wallet_notes_descriptor(
        &parsed,
        network != CliNetwork::Mainnet,
        crate::wallet_notes::Verb::Shows,
        stderr,
    );
    crate::descriptor_builder::allow::warn_sigless_branch(&parsed, stderr);
    let first_recv = crate::derive_address::derive_receive_addresses(
        &parsed,
        args.count,
        network.to_bitcoin_network(),
    )?;

    // The completed WalletPolicyId (surface it — funds-safety, SPEC §6.2).
    let id = md_codec::compute_wallet_policy_id(cand).map_err(ToolkitError::from)?;
    let id_hex = hex::encode(id.as_bytes());

    // Own position (for the annotation): the slot whose pool entry is_own.
    let own_pos: Option<usize> = assignment.iter().position(|&pi| pool[pi].is_own);

    let stdout_content: String = if args.json {
        let mut envelope = json!({
            "network": network.human_name(),
            "completed_from": "multisig-template-md1",
            "verification": verification,
            "wallet_policy_id": id_hex,
            "own_position": own_pos,
            "wallets": [json!({
                "descriptor": descriptor,
                "first_addresses": first_recv,
            })],
        });
        // SPEC §3.4a(a). The key is emitted ONLY on the id-search path; on the
        // address and explicit-@N= paths it is ABSENT, and a consumer must not
        // read absence as `true`. Stamping it unconditionally would attach a
        // uniqueness claim to a mode that cannot support one -- explicit
        // placement in particular warns, in the very same run, that a wrong
        // assignment produces a wrong wallet silently.
        if let CompletionMode::IdSearch {
            prefix_bytes,
            required_bytes,
        } = mode
        {
            // `uniqueness_proven()` IS the §3.4a(a) rule; calling it keeps one
            // source rather than a second copy that can drift from it.
            let proven = mode.uniqueness_proven().unwrap_or(false);
            if !proven {
                envelope.as_object_mut().expect("object").insert(
                    "warning".into(),
                    json!(uniqueness_warning_line(*prefix_bytes, *required_bytes)),
                );
            }
            let obj = envelope.as_object_mut().expect("envelope is an object");
            obj.insert("uniqueness_proven".into(), json!(proven));
            obj.insert("prefix_bytes".into(), json!(prefix_bytes));
            obj.insert("required_bytes".into(), json!(required_bytes));
        }
        format!(
            "{}\n",
            serde_json::to_string(&envelope)
                .map_err(|e| internal(format!("json serialization: {e}")))?
        )
    } else {
        let mut s = String::new();
        s.push_str("multisig wallet completed from template:\n");
        s.push_str(&format!("  descriptor: {descriptor}\n"));
        for addr in &first_recv {
            s.push_str(&format!("  first recv: {addr}\n"));
        }
        s
    };
    write_document(&args.output, &stdout_content, stdout)?;

    let _ = match verification["status"].as_str().unwrap_or_default() {
        "verified" => writeln!(stderr, "✓ wallet-id (completed): {id_hex}"),
        // A short id was compared, and is no proof of one wallet.
        _ if args.expect_wallet_id.is_some() => {
            writeln!(stderr, "wallet-id (completed, not verified): {id_hex}")
        }
        _ => writeln!(stderr, "wallet-id (completed, not compared): {id_hex}"),
    };
    if let Some(p) = own_pos {
        let _ = writeln!(stderr, "  your seed completes cosigner slot @{p}");
    }
    Ok(0)
}

/// Decode a bech32/base58 address string into its scriptPubKey bytes for the
/// address-search target. The network must match `--network`.
fn address_to_script_pubkey(addr: &str, network: CliNetwork) -> Result<Vec<u8>, ToolkitError> {
    let parsed = bitcoin::Address::from_str(addr.trim())
        .map_err(|e| bad(format!("--search-address parse: {e}")))?
        .require_network(network.to_bitcoin_network())
        .map_err(|e| refused(format!("--search-address network mismatch: {e}")))?;
    Ok(parsed.script_pubkey().to_bytes())
}

/// #28 — decode an `--expect-wallet-id` hex prefix into bytes. Accepts an
/// even-length lowercase/uppercase hex string (any length ≥1 byte). Odd-length
/// or non-hex → BadInput (exit 1).
pub(crate) fn decode_wallet_id_prefix(s: &str) -> Result<Vec<u8>, ToolkitError> {
    let t = s.trim();
    if t.is_empty() {
        return Err(bad("--expect-wallet-id must not be empty"));
    }
    let bytes = hex::decode(t).map_err(|e| {
        bad(format!(
            "--expect-wallet-id must be an even-length hex prefix of the WalletPolicyId: {e}"
        ))
    })?;
    // The WalletPolicyId is 16 bytes; a longer "prefix" can never match (it is
    // not a prefix of a 16-byte id). Reject it here with a clear length message
    // rather than letting it fall through to the generic MISMATCH path (M2).
    if bytes.len() > 16 {
        return Err(bad(format!(
            "--expect-wallet-id prefix is {} bytes; the WalletPolicyId is only 16 bytes — \
             supply a prefix of at most 16 bytes (32 hex chars)",
            bytes.len()
        )));
    }
    Ok(bytes)
}

/// Build the importable wallet-software payload for a single template via the
/// `export-wallet` `WalletFormatEmitter` dispatch (§3.5; Task 2.1).
///
/// Mirrors the 16-field `EmitInputs` ctor + dispatch in `cmd::export_wallet::run`
/// (`export_wallet.rs`). NOTE: `EmitInputs.script_type` is
/// `wallet_export::WalletScriptType` — a DIFFERENT enum from the
/// `convert::ScriptType` used for address rendering — so we use
/// `wallet_export::script_type_from_template`, not the convert-side helper.
fn build_import_payload(
    stderr: &mut impl Write,
    format: CliExportFormat,
    row: &WalletRow,
    network: CliNetwork,
    account: u32,
) -> Result<String, ToolkitError> {
    let script_type = wallet_export::script_type_from_template(&row.template);
    let wallet_name = format!("{}-{}", row.template.human_name(), account);
    let inputs = EmitInputs {
        canonical_descriptor: CheckedDescriptor::new(&row.descriptor)?,
        resolved_slots: std::slice::from_ref(&row.slot),
        template: Some(row.template),
        script_type,
        network,
        // Single-sig: no multisig threshold.
        threshold: None,
        threshold_user_supplied: false,
        master_xpub_at_0: row.slot.master_xpub,
        wallet_name: &wallet_name,
        wallet_name_is_non_default: false,
        wallet_name_user_supplied: false,
        taproot_internal_key: None,
        range: (0, 999),
        core_entry: Default::default(),
        // v0.47.3: genesis rescan (`0`) — the correct anchor for a recovery
        // workflow; matches export-wallet's default. restore has no --timestamp
        // flag. SPEC_timestamp_default_zero.
        timestamp: TimestampArg::Unix(0),
        bitcoin_core_version: 25,
        bsms_form: BsmsForm::default(),
        // PLAN Phase 1b: `restore` has no --count flag, so the
        // `bitcoin-core-addresses` window is the stated default. Every
        // other format ignores this field.
        address_count: crate::wallet_export::DEFAULT_ADDRESS_COUNT,
    };

    // Shared 4-way dispatch (collect_missing-first → emit) via the canonical
    // `emit_payload` helper (FOLLOWUP `restore-emit-dispatch-3way-dedup`; recon
    // corrected "3-way" → "4-way"). This reuses the export-wallet missing-info
    // channel verbatim (so e.g. `--format specter` refuses identically) AND
    // unifies the single-sig `coldcard-multisig` refusal: it now routes through
    // the helper's 6-variant template `_ =>` arm ("requires a multisig
    // --scheme …") instead of the old restore-specific "requires a multisig
    // wallet" string — exit 1 (BadInput) either way (the upfront single-sig
    // gate at the top of `run` already rejects multisig `--scheme`).
    //
    // The advice of `--format specter` is `--wallet-name`, which restore does
    // not take.
    emit_restore_payload(stderr, &inputs, format).map_err(|e| match e {
        ToolkitError::ExportWalletMissingFields { .. } if format == CliExportFormat::Specter => {
            bad(
                "--format specter requires the following missing fields: wallet_name. Restore \
                 cannot supply one. Use --format descriptor, and give what it prints to: \
                 mnemonic export-wallet --format specter --wallet-name <name> --descriptor \
                 <descriptor>",
            )
        }
        other => other,
    })
}

/// §3 outcome for a `Tag::Tr` wallet-policy md1: which reconstruction arm,
/// and the internal ("trunk") key to thread (NUMS or a real cosigner key).
enum TaprootRestore {
    /// Single-leaf `multi_a`/`sortedmulti_a` — the byte-identical template
    /// path (`build_descriptor_string`). NUMS or distinct-trunk Cosigner(idx).
    Template(CliTemplate, TaprootInternalKey),
    /// General `tr(<internal>,…)` policy, single leaf or a tap tree of any
    /// depth (depth-≥2 since the 2026-08-20 miniscript pin) — the
    /// faithful arm (`faithful_multisig_descriptor`), v0.55.1 (T3-partial of
    /// FOLLOWUP `restore-general-and-multi-leaf-taproot-roundtrip`); v0.55.3
    /// extends it to a non-NUMS (real cosigner) trunk key. `None`: Liana's
    /// unspendable key, which no `TaprootInternalKey` names (F-649).
    GeneralFaithful(Option<TaprootInternalKey>),
}

/// Classify a taproot wallet-policy md1 tree for restore. The single-leaf
/// `multi_a`/`sortedmulti_a` Template path stays byte-identical (routing
/// around md-codec's `to_miniscript`, which errors on a root `SortedMultiA`);
/// the GeneralFaithful arm re-enters `to_miniscript` via
/// `faithful_multisig_descriptor`, so its blockers are pre-gated here.
/// Supports `InternalKey::NumsPoint` (NUMS) AND `InternalKey::Slot` (real
/// cosigner trunk key), the latter for general policies at any depth (route-around) and
/// distinct-trunk multisig (Template); the `@-in-both` shape (trunk key also a
/// leaf key) refuses (`restore-non-nums-tr-internal-key-also-in-leaf`).
///
/// The GeneralFaithful arm is gated CONSERVATIVELY + STRUCTURALLY (never on
/// Display behavior):
/// - a malformed tap tree refuses ([`ensure_taptree_wellformed`]); depth ≥2 is
///   NOT refused -- that gate was lifted 2026-08-20 (see that function);
/// - `sortedmulti_a` anywhere under a `TapTree` refuses — md-codec's
///   `to_miniscript` cannot render it as a non-root tap leaf (FOLLOWUP
///   `md-codec-sortedmulti-a-to-miniscript-rendering-gap`).
fn classify_taproot_restore(tree: &md_codec::tree::Node) -> Result<TaprootRestore, ToolkitError> {
    use md_codec::tree::Body;
    use md_codec::tree::InternalKey;
    let (inner, internal_key) = match &tree.body {
        Body::Tr {
            internal_key: InternalKey::NumsPoint,
            tree: Some(inner),
        } => (inner, TaprootInternalKey::Nums),
        Body::Tr {
            internal_key: InternalKey::Slot(key_index),
            tree: Some(inner),
        } => {
            // Read the real trunk key off the wire — no inference. (key_index
            // is a 0..n placeholder index into the cosigner table; u8, and
            // TaprootInternalKey::Cosigner is also u8 — no cast.)
            (inner, TaprootInternalKey::Cosigner(*key_index))
        }
        // md-codec 0.46.0 wire kind 1: Liana's unspendable internal key, an
        // xpub DERIVED from the leaf keys (descriptor-mnemonic SPEC §2). ALWAYS
        // the faithful arm, whose renderer derives it, a single `multi_a` leaf
        // included: the Template arm can only write NUMS or a cosigner there,
        // and NUMS is a DIFFERENT wallet at DIFFERENT addresses.
        Body::Tr {
            internal_key: InternalKey::LianaUnspendable,
            tree: Some(inner),
        } => {
            ensure_taptree_wellformed(inner)?;
            return Ok(TaprootRestore::GeneralFaithful(None));
        }
        Body::Tr { tree: None, .. } => {
            return Err(bad(
                "--md1 taproot tree has no script leaf (keypath-only tr is single-sig, not multisig)",
            ));
        }
        _ => {
            return Err(internal(
                "--md1: internal error — taproot handler on a non-Tr tree",
            ))
        }
    };
    // scratch fix #53: a repeated leaf key index cannot be rebuilt by the
    // Template arm (it emits each cosigner once) -- refuse.
    if let md_codec::tree::Body::MultiKeys { indices, .. } = &inner.body {
        let mut seen = std::collections::BTreeSet::new();
        if !indices.iter().all(|i| seen.insert(*i)) {
            return Err(ToolkitError::ModeInputViolation {
                mode: "restore",
                flag: "--md1",
                message: "taproot md1 repeats a key index inside its multi_a/sortedmulti_a leaf; the toolkit cannot reconstruct it faithfully",
            });
        }
    }
    match inner.tag {
        md_codec::Tag::MultiA => {
            refuse_at_in_both(&internal_key, inner)?;
            Ok(TaprootRestore::Template(
                CliTemplate::TrMultiA,
                internal_key,
            ))
        }
        md_codec::Tag::SortedMultiA => {
            refuse_at_in_both(&internal_key, inner)?;
            Ok(TaprootRestore::Template(
                CliTemplate::TrSortedMultiA,
                internal_key,
            ))
        }
        _ => {
            if sortedmulti_a_beside_other_leaves(inner) {
                return Err(ToolkitError::ModeInputViolation {
                    mode: "restore",
                    flag: "--md1",
                    message: "taproot md1 carries sortedmulti_a under a tap-script tree — md-codec cannot yet render it back as a non-root tap leaf (FOLLOWUP md-codec-sortedmulti-a-to-miniscript-rendering-gap); the engraved card remains a faithful backup",
                });
            }
            ensure_taptree_wellformed(inner)?;
            Ok(TaprootRestore::GeneralFaithful(Some(internal_key)))
        }
    }
}

/// Refuse the `@-in-both` shape `tr(@i, multi_a/sortedmulti_a(k, …@i…))` where
/// the non-NUMS trunk key index is ALSO one of the leaf key indices. This is a
/// STRUCTURAL classify-time precondition — NEVER a post-reconstruction Display
/// check — and it is the funds-safety crux of the non-NUMS taproot cycle.
///
/// WHY structural, not Display: the Template path's `Cosigner(idx)` mode
/// reconstructs the leaf as `{all cosigners EXCEPT idx}` WITHOUT lowering `k`
/// (`wallet_export/pipeline.rs:134-156`). For an `@-in-both` card it therefore
/// emits a leaf that has dropped the trunk key. When the original leaf had `n ≥
/// 3` keys, the dropped-trunk leaf is still a VALID `k ≤ n` multisig, so the
/// reconstruction SUCCEEDS and prints a DIFFERENT, silently-wrong multisig at a
/// DIFFERENT address. The Display-fidelity guard (`restore.rs`, parse→print
/// before address derivation) provably CANNOT catch this: the Template path's
/// output is its own re-print (`pipeline.rs:28-31` `from_str().to_string()`), so
/// a wrong-but-self-consistent leaf passes parse→print. The only safe net is to
/// refuse the shape here, before any reconstruction. (For `n = 2` the dropped-
/// trunk leaf happens to be a `k > n` multisig that miniscript rejects
/// downstream — but that is coincidental, not a guarantee, so the guard refuses
/// every `@-in-both` shape uniformly.)
///
/// NUMS trunks (`is_nums:true` → `TaprootInternalKey::Nums`) are not in a
/// cosigner slot, so they never trip this. General-arm leaves never reach this
/// helper (they reconstruct via the route-around, which reads the ACTUAL tree).
fn refuse_at_in_both(
    internal_key: &TaprootInternalKey,
    leaf: &md_codec::tree::Node,
) -> Result<(), ToolkitError> {
    use md_codec::tree::Body;
    // Cosigner(u8); indices: Vec<u8> — all u8, no casts.
    if let TaprootInternalKey::Cosigner(i) = internal_key {
        if let Body::MultiKeys { indices, .. } = &leaf.body {
            if indices.iter().any(|&idx| idx == *i) {
                return Err(ToolkitError::ModeInputViolation {
                    mode: "restore",
                    flag: "--md1",
                    message: "taproot md1 has a non-NUMS internal (trunk) key that is also a leaf key (@-in-both) — the engraved card is a faithful backup, but the toolkit will not reconstruct this shape: the trunk key already spends unilaterally via the key path, so re-using it inside the script-path multisig is a degenerate construction. Refusing rather than emit a silently-different multisig (WONTFIX restore-non-nums-tr-internal-key-also-in-leaf)",
                });
            }
        }
    }
    Ok(())
}

/// Refuse a MALFORMED tap-script tree.
///
/// THE DEPTH-≥2 REFUSAL WAS LIFTED 2026-08-20, when the miniscript pin moved to
/// `ff4732e`. It never described a limit of this codec: md1 engraved depth-≥2
/// taptrees faithfully all along, and the refusal existed only because the
/// PINNED miniscript mis-printed nested taptrees on Display — it would emit
/// `{{a,b,c}}` for `{{a,b},c}`, which its own parser then rejected. Restoring
/// such a card would have produced a descriptor string no wallet could read.
///
/// PR #953 fixes that upstream and is in the pinned rev, proven by md-codec's
/// `nested_taptree_renders_with_nesting_intact`, so depth-≥2 taproot restore is
/// live. The two refusal cells in `tests/cli_restore_taproot.rs` were flipped to
/// reconstruction rather than deleted.
///
/// What REMAINS here is the defensive branch, and it must: md-codec decode
/// guarantees a TapTree body is exactly 2 children, so a malformed tree is
/// unreachable in principle — and must still REFUSE rather than be silently
/// treated as a leaf if it ever arrives.
fn ensure_taptree_wellformed(inner: &md_codec::tree::Node) -> Result<(), ToolkitError> {
    use md_codec::tree::Body;
    if inner.tag != md_codec::Tag::TapTree {
        // A single general leaf — no tree nesting possible.
        return Ok(());
    }
    // md-codec decode guarantees a TapTree body is EXACTLY 2 children
    // (tree.rs `read_node` Tag::TapTree arm), so the ≠2 refusal below is
    // defensive-only — but a malformed tree must REFUSE, never be silently
    // treated as a leaf (unlike the test-only `count_tap_leaves` pattern).
    let children = match &inner.body {
        Body::Children(c) if c.len() == 2 => c,
        _ => {
            return Err(ToolkitError::ModeInputViolation {
                mode: "restore",
                flag: "--md1",
                message: "taproot md1 tap-script tree node is malformed (a TapTree must carry exactly 2 children); refusing to reconstruct",
            })
        }
    };
    // The depth-≥2 refusal stood here. See the doc comment: it was upstream's
    // Display bug, not ours, and it is fixed at the pinned rev.
    let _ = children;
    Ok(())
}

/// Build the importable wallet payload for a MULTISIG `restore --md1 --format`
/// (FOLLOWUP `restore-multisig-format-payloads`). Mirrors `export-wallet`'s
/// `EmitInputs` (`export_wallet.rs:560-577`) using the reconstructed
/// (`template`, `slots`, `k`, `descriptor`); the dispatch goes through the
/// shared `emit_payload` helper (FOLLOWUP `restore-emit-dispatch-3way-dedup`,
/// the former 4-way dedup). `threshold_user_supplied: true` is LOAD-BEARING:
/// `k` from the md1 is authoritative, and `sparrow.rs` `collect_missing`
/// refuses a multisig template (`MissingField::Threshold`) when it is false.
///
/// `taproot_internal_key` is `Some(Nums)` or `Some(Cosigner(idx))` for a
/// taproot md1 (threaded from the §3 classification), `None` for wsh/sh-wsh and
/// for Liana's unspendable key (general arm only: the payload is `descriptor`) —
/// so the `--format` payload's emitted descriptor carries the correct internal
/// key. (Non-NUMS real-trunk support: v0.55.3.)
#[allow(clippy::too_many_arguments)]
fn build_multisig_import_payload(
    stderr: &mut impl Write,
    format: CliExportFormat,
    template: Option<CliTemplate>,
    slots: &[ResolvedSlot],
    k: Option<u8>,
    descriptor: &str,
    network: CliNetwork,
    account: u32,
    taproot_internal_key: Option<TaprootInternalKey>,
) -> Result<String, ToolkitError> {
    // General arm (`template == None`): descriptor-mode `EmitInputs` mirroring
    // `export-wallet --descriptor` — `script_type_from_descriptor` + the
    // `"imported-descriptor"` default name. Descriptor-driven formats
    // (bitcoin-core/descriptor/bsms) emit FAITHFULLY; `bip388` emits faithfully
    // for a multipath (`/<0;1>/*`) card and refuses a wildcard-only one (BIP-388
    // wallet policies require the multipath suffix) — and refuses a general-tr
    // card too (the NUMS internal key is a bare x-only `Single` with no
    // multipath suffix). Template-requiring k-of-n formats
    // (coldcard/jade/electrum/sparrow) refuse via their existing
    // `template`/`is_multisig` branches; `specter` refuses via its
    // `collect_missing → MissingField::WalletName` path (the general arm's
    // default `"imported-descriptor"` name is rejected), not a template gate.
    // `green` needs the EXPLICIT refusal
    // below for the general-tr arm (R0 I1, v0.55.1):
    // `script_type_from_descriptor` classifies a general tr without a
    // `multi_a(` substring as `P2tr` — taproot SINGLESIG — so green's
    // `is_multisig` gate would otherwise EMIT a "singlesig" payload for a
    // tap-script-tree policy. (The wsh-general arm classifies `P2wshMulti`
    // and the multi_a-bearing tr arm `P2trMulti` — both already refused by
    // green's own gate.)
    let (script_type, wallet_name) = match template {
        Some(t) => (
            wallet_export::script_type_from_template(&t),
            name_with_account(t.human_name(), account),
        ),
        None => {
            let parsed = MsDescriptor::<DescriptorPublicKey>::from_str(descriptor)
                .map_err(|e| bad(format!("--md1 reconstructed descriptor parse: {e}")))?;
            wallet_export::refuse_sh_miniscript(&parsed, format)?;
            let script_type = wallet_export::script_type_from_descriptor(&parsed)?;
            if format == CliExportFormat::Green
                && script_type == wallet_export::WalletScriptType::P2tr
            {
                return Err(ToolkitError::BadInput(
                    "--format green cannot emit a taproot policy descriptor — Green's file-import surface is singlesig-only, and this md1 restores a tap-script-tree policy. Use --format bitcoin-core or --format descriptor for a watch-only import.".into(),
                ));
            }
            if format == CliExportFormat::Bip388
                && matches!(
                    script_type,
                    wallet_export::WalletScriptType::P2tr
                        | wallet_export::WalletScriptType::P2trMulti
                )
            {
                return Err(ToolkitError::BadInput(
                    "--format bip388 cannot express this taproot policy as a BIP-388 wallet policy — a tap-script-tree reconstructed via the general route-around has no named-template form. Use --format descriptor or --format bitcoin-core for a watch-only import. (A non-NUMS distinct-trunk tr-multisig md1 DOES export bip388 via its template path.)".into(),
                ));
            }
            (script_type, "imported-descriptor".to_string())
        }
    };
    let inputs = EmitInputs {
        canonical_descriptor: CheckedDescriptor::new(descriptor)?,
        resolved_slots: slots,
        template,
        script_type,
        network,
        threshold: k,
        threshold_user_supplied: k.is_some(),
        master_xpub_at_0: slots.first().and_then(|s| s.master_xpub),
        wallet_name: &wallet_name,
        wallet_name_is_non_default: false,
        wallet_name_user_supplied: false,
        taproot_internal_key,
        range: (0, 999),
        core_entry: Default::default(),
        // v0.47.3: genesis rescan (`0`) — the correct anchor for a recovery
        // workflow; matches export-wallet's default. restore has no --timestamp
        // flag. SPEC_timestamp_default_zero.
        timestamp: TimestampArg::Unix(0),
        bitcoin_core_version: 25,
        bsms_form: BsmsForm::default(),
        // PLAN Phase 1b: `restore` has no --count flag, so the
        // `bitcoin-core-addresses` window is the stated default. Every
        // other format ignores this field.
        address_count: crate::wallet_export::DEFAULT_ADDRESS_COUNT,
    };

    // Shared 4-way dispatch (collect_missing-first → emit) via the canonical
    // `emit_payload` helper — byte-identical to the former inline copy,
    // INCLUDING the coldcard-multisig six-variant CliTemplate match.
    //
    // Review rulings2-r1 M-2: the Coldcard (and Jade) multisig refusal of a
    // cosigner at the master node advises `--slot @N.path=`, which restore
    // does not take; for restore the master node is the key's real origin
    // (proven or stated), so name no flag that would change it.
    emit_restore_payload(stderr, &inputs, format).map_err(|e| match e {
        ToolkitError::BadInput(msg)
            if msg.starts_with(wallet_export::COLDCARD_EMPTY_ORIGIN_REFUSAL_PREFIX) =>
        {
            ToolkitError::BadInput(
                "--format coldcard / jade multisig file: a cosigner of this wallet sits on its \
                 master key (origin m), and the toolkit's Coldcard multisig export does not \
                 write a cosigner at the master node, so no file is written. Use --format \
                 sparrow, --format bitcoin-core or --format descriptor for this wallet."
                    .to_string(),
            )
        }
        other => other,
    })
}

fn template_label(t: CliTemplate) -> &'static str {
    match t {
        CliTemplate::Bip44 => "bip44 (legacy P2PKH)",
        CliTemplate::Bip49 => "bip49 (nested segwit P2SH-P2WPKH)",
        CliTemplate::Bip84 => "bip84 (native segwit P2WPKH)",
        CliTemplate::Bip86 => "bip86 (taproot P2TR)",
        // Multisig templates are rejected before any WalletRow is built.
        _ => "multisig",
    }
}

// ============================================================================
// Multisig-cosigner restore (v0.44.0; SPEC_restore_multisig_cosigner.md)
// ============================================================================

/// Build a `bitcoin::bip32::Xpub` from md-codec's 65-byte `[chain_code‖pubkey]`
/// form + the `--network`-authoritative `NetworkKind` (R0-r1 I2 — the md1 is
/// network-agnostic; md-codec's own reconstruction hardcodes `Main`). Depth-0.
fn xpub_from_account_key(
    account: &md_codec::AccountKey,
    network: CliNetwork,
    origin: &DerivationPath,
) -> Result<Xpub, ToolkitError> {
    let chain_code = ChainCode::from(<[u8; 32]>::try_from(&account.key[0..32]).unwrap());
    let public_key = PublicKey::from_slice(&account.key[32..65])
        .map_err(|e| bad(format!("--md1 cosigner pubkey decode: {e}")))?;
    // DEPTH AND CHILD COME FROM THE ORIGIN, as they do in md-codec since 0.44.0.
    //
    // This used to hardcode depth 0 / child 0, so the TAPROOT WALLET-POLICY arm
    // -- the one path that renders from `ResolvedSlot.xpub` rather than through
    // md-codec's renderer -- kept emitting a master-looking key under a
    // depth-4 origin after md-codec had stopped. Measured at the time: five
    // restore shapes rendered 4/4 and `tr(NUMS,multi_a)` /
    // `tr(NUMS,sortedmulti_a)` rendered 0/4. Tracked as
    // `taproot-wallet-policy-arm-still-renders-depth0`; this closes it.
    //
    // `parent_fingerprint` is the card's; 00000000 there means "not known".
    let depth = u8::try_from(origin.len()).map_err(|_| {
        bad(format!(
            "--md1 cosigner origin depth {} exceeds 255",
            origin.len()
        ))
    })?;
    let child_number = origin
        .as_ref()
        .last()
        .copied()
        .unwrap_or(ChildNumber::Normal { index: 0 });
    Ok(Xpub {
        network: network.network_kind(),
        depth,
        // BIP 32 allows no parent at depth 0.
        parent_fingerprint: match depth {
            0 => Fingerprint::default(),
            _ => account.parent_fingerprint.into(),
        },
        child_number,
        public_key,
        chain_code,
    })
}

/// Convert md-codec's `OriginPath` to a `bitcoin` `DerivationPath` (inverse of
/// `synthesize::derivation_path_to_origin_path`). Reads the per-`@N` origin (do
/// NOT hardcode BIP-87 — sh(wsh) is `m/48'/coin'/account'/1'`).
fn origin_path_to_derivation_path(
    op: &md_codec::origin_path::OriginPath,
) -> Result<DerivationPath, ToolkitError> {
    let mut comps: Vec<ChildNumber> = Vec::with_capacity(op.components.len());
    for c in &op.components {
        let cn = if c.hardened {
            ChildNumber::from_hardened_idx(c.value)
        } else {
            ChildNumber::from_normal_idx(c.value)
        }
        .map_err(|_| {
            bad(format!(
                "--md1 origin component {} out of BIP-32 range",
                c.value
            ))
        })?;
        comps.push(cn);
    }
    Ok(comps.into())
}

/// Translator that applies the ONE caveat md-codec's
/// `to_miniscript_descriptor_multipath` leaves to the consumer: md-codec
/// hardcodes the `Main` network on its rendered xpubs. This corrects each key's
/// network kind to `--network` and passes the per-`@N` multipath GROUP through
/// unchanged (the builder already set it from each key's OWN
/// `ExpandedKey.use_site_path`, P2.2 — no baseline re-clobber). NUMS `Single`
/// internal keys pass through untouched (strict-NUMS refusal preserved).
struct ReconstructTranslator {
    network: CliNetwork,
}

/// The BIP-341 NUMS H-point as an `XOnlyPublicKey` (parsed from the shared
/// `cost::NUMS_XONLY_HEX` const; infallible on the known-good literal).
fn nums_xonly() -> bitcoin::secp256k1::XOnlyPublicKey {
    bitcoin::secp256k1::XOnlyPublicKey::from_str(crate::cost::NUMS_XONLY_HEX)
        .expect("the NUMS H-point hex literal is a valid x-only point")
}

impl miniscript::Translator<DescriptorPublicKey> for ReconstructTranslator {
    type TargetPk = DescriptorPublicKey;
    type Error = ToolkitError;

    fn pk(&mut self, pk: &DescriptorPublicKey) -> Result<DescriptorPublicKey, ToolkitError> {
        use miniscript::descriptor::SinglePubKey;
        // A `Single` key appears in exactly one card rendering: the BIP-341
        // NUMS H-point internal key of a `tr(NUMS,…)` policy (md-codec
        // `build_nums_internal_key` is the only `Single` producer; every
        // policy key is an `XPub`/`MultiXPub`). Pass it through UNCHANGED iff
        // it IS the H-point — x-only equality, never string matching — and
        // never promote it to multipath/network. Any other `Single` cannot
        // come from a toolkit wallet-policy card → refuse (strict-NUMS, v0.55.1).
        if let DescriptorPublicKey::Single(s) = pk {
            if matches!(&s.key, SinglePubKey::XOnly(x) if *x == nums_xonly()) {
                return Ok(pk.clone());
            }
            return Err(bad(
                "--md1 reconstruction: unexpected non-NUMS single key in wallet policy",
            ));
        }
        // `to_miniscript_descriptor_multipath` (P2.2) already assembled each
        // key with its OWN per-`@N` multipath group from
        // `ExpandedKey.use_site_path` — so the ONLY remaining caveat is the
        // hardcoded `Main` network. Correct the network kind in place and pass
        // the group (and wildcard/origin) through UNCHANGED — NO baseline
        // re-clobber. Be total (R0-r1 M6) — never panic: a wallet-policy key is
        // always `MultiXPub` (with a group) or `XPub` (a `None`-multipath
        // override / wildcard-only key); anything else → refuse.
        match pk {
            DescriptorPublicKey::MultiXPub(x) => {
                let mut x = x.clone();
                x.xkey.network = self.network.network_kind();
                Ok(DescriptorPublicKey::MultiXPub(x))
            }
            DescriptorPublicKey::XPub(x) => {
                let mut x = x.clone();
                x.xkey.network = self.network.network_kind();
                Ok(DescriptorPublicKey::XPub(x))
            }
            _ => Err(bad(
                "--md1 reconstruction: unexpected non-XPub key in wallet policy",
            )),
        }
    }

    translate_hash_clone!(DescriptorPublicKey);
}

// The taproot use-site-override classification predicates (`taproot_override_card`
// / `restorable_taproot_override_card`) moved to the crate-root
// `taproot_override_classify` module so `unrestorable_advisory` can reach them
// under `cfg(fuzzing)` (where `cmd` is absent) — FOLLOWUP
// `fuzz-build-broken-unrestorable-advisory-references-bin-only-cmd`. Re-exported
// here (preserving the `cmd::restore::…` path + `pub(crate)` visibility) so every
// in-module caller, the classify-reroute, and the truth-table tests below
// (`use super::*`) resolve the bare names unchanged. Logic is byte-identical —
// a pure relocation, no behavior change.
pub(crate) use crate::taproot_override_classify::{
    restorable_taproot_override_card, sortedmulti_a_beside_other_leaves, taproot_override_card,
};

/// Refuse a card with Liana's unspendable internal key in a form md1 cards do
/// not hold: a `sortedmulti_a` leaf or a nested `tr()`, which Liana never makes,
/// or a key at a use-site other than `/<0;1>/*`, which Liana does make for a
/// signer in two spending paths. The rule and its texts
/// are md-codec's, which applies it when it WRITES a card and not when it reads
/// one; so restore asks. Called at the entry of both routes that can receive
/// such a card: the keyed one (`run_multisig`) and the template engine
/// (`complete_multisig_template`). Every other card passes.
fn refuse_malformed_liana(d: &md_codec::Descriptor) -> Result<(), ToolkitError> {
    md_codec::validate::validate_unspendable_shape(d).map_err(ToolkitError::from)
}

/// Reconstruct the faithful concrete watch-only descriptor STRING from a general
/// (non-plain-template) wallet-policy md1, PRESERVING the full policy tree
/// (timelocks/hashlocks/andor/decay/…). This is the C1 fix: md-codec's
/// `to_miniscript_descriptor` already renders the faithful descriptor — keep it
/// (with the network/multipath `translate_pk` pass) instead of discarding it into
/// a plain-multi template. Errors (the `pk(@N)`/`pkh(@N)` double-Check shape,
/// PART 2) surface a CLEAR refusal naming the md-codec follow-up — never silent.
fn faithful_multisig_descriptor(
    d: &md_codec::Descriptor,
    network: CliNetwork,
) -> Result<String, ToolkitError> {
    // P2.2/C2: the multipath builder assembles each `@N`'s OWN per-key group
    // (from `ExpandedKey.use_site_path`, where `@N` == Vec position) — so a
    // divergent `@1/<2;3>/*` reconstructs to ITS group, not the baseline
    // `<0;1>` collapse the old single-path `to_miniscript_descriptor(d, 0)`
    // produced. The `ReconstructTranslator` below is now network-correction ONLY.
    // `_with_network`: the entry point that also renders Liana's derived
    // internal key (F-649).
    let ms0 = md_codec::to_miniscript::to_miniscript_descriptor_multipath_with_network(
        d,
        network.to_bitcoin_network(),
    )
    .map_err(|e| {
        // A `cannot wrap a fragment of type B` error is the known `pk(@N)`/
        // `pkh(@N)` double-Check shape (PART 2); other errors are unrelated, so
        // attribute the slug conditionally rather than blaming it for everything.
        let hint = if e.to_string().contains("cannot wrap") {
            " — this md1 encodes a key-check fragment the current md-codec cannot yet render \
             back (tracked as `to-miniscript-check-pkh-double-wrap`)"
        } else {
            ""
        };
        bad(format!(
            "--md1 → descriptor: {e}{hint}. The engraved card remains a faithful backup."
        ))
    })?;
    if crate::timelock_advisory::nobody_can_spend(&ms0) {
        return Err(refused(format!(
            "--md1: {}, so restore shows no descriptor and no address. The card still decodes: \
             `mnemonic inspect --md1 <md1>`.",
            crate::timelock_advisory::NOBODY
        )));
    }
    let mut t = ReconstructTranslator { network };
    let translated = ms0.translate_pk(&mut t).map_err(|e| match e {
        miniscript::TranslateErr::TranslatorErr(te) => te,
        miniscript::TranslateErr::OuterError(oe) => bad(format!("--md1 reconstruction: {oe}")),
    })?;
    Ok(translated.to_string())
}

/// Return `Some(template)` ONLY for a strictly-plain `wsh/sh-wsh(multi|sortedmulti)`
/// md1 with IDENTITY key indices and the standard `<0;1>` use-site — the shape the
/// existing `build_descriptor_string` path reconstructs byte-for-byte. Everything
/// else (general policy, duplicate/non-identity indices, non-standard/`None`
/// use-site) returns `None` → the faithful arm. Deliberately does NOT use
/// `template_from_descriptor` (its `Wsh(_) => WshMulti` collapse IS the C1 bug).
fn plain_template_from_tree(
    node: &md_codec::tree::Node,
    use_site: &md_codec::use_site_path::UseSitePath,
) -> Option<CliTemplate> {
    use md_codec::tree::Body;
    use md_codec::Tag;

    // Standard `<0;1>/*` use-site only; anything else (incl. `None`) → faithful.
    if *use_site != md_codec::use_site_path::UseSitePath::standard_multipath() {
        return None;
    }
    // A plain multi/sortedmulti leaf with identity indices. `Some(true)` =
    // sortedmulti, `Some(false)` = multi, `None` = not-plain (→ faithful arm,
    // incl. duplicate/non-identity indices `build_descriptor_string` would drop).
    fn plain_leaf(n: &md_codec::tree::Node) -> Option<bool> {
        match (&n.tag, &n.body) {
            (Tag::Multi | Tag::SortedMulti, Body::MultiKeys { indices, .. }) => {
                let identity = indices.iter().enumerate().all(|(i, &ix)| ix as usize == i);
                identity.then_some(matches!(n.tag, Tag::SortedMulti))
            }
            _ => None,
        }
    }
    match (&node.tag, &node.body) {
        (Tag::Wsh, Body::Children(c)) if c.len() == 1 => plain_leaf(&c[0]).map(|sorted| {
            if sorted {
                CliTemplate::WshSortedMulti
            } else {
                CliTemplate::WshMulti
            }
        }),
        (Tag::Sh, Body::Children(c)) if c.len() == 1 => match (&c[0].tag, &c[0].body) {
            (Tag::Wsh, Body::Children(gc)) if gc.len() == 1 => plain_leaf(&gc[0]).map(|sorted| {
                if sorted {
                    CliTemplate::ShWshSortedMulti
                } else {
                    CliTemplate::ShWshMulti
                }
            }),
            _ => None,
        },
        _ => None,
    }
}

/// One reconstructed cosigner position for the restore document.
struct CosignerInfo {
    idx: u8,
    fingerprint: Fingerprint,
    origin: DerivationPath,
    /// The key as the md1 holds it.
    key: md_codec::AccountKey,
    /// Cross-check verdict label (set during the cross-check pass).
    note: String,
    /// Where the printed origin comes from: `"card"` (the md1), `"mk1"` (an
    /// mk1 card given with `--cosigner @N`), `"asserted"` (the user's
    /// `--origin`/`--scheme`), `"seed-search"` (found by the `--from`
    /// seed's search) or `"master"` (an empty card origin for a key the card
    /// proves to be the master key, resolved to `m`).
    origin_source: &'static str,
}

/// What an xpub or mk1 the user gave for a key (`--cosigner @N=`) can say
/// about an origin asserted for it.
#[derive(Clone, Copy)]
enum SuppliedHeader {
    /// A raw xpub, or an mk1 recording a path: its depth, child number and
    /// parent fingerprint.
    Xpub {
        depth: u8,
        child: ChildNumber,
        parent: Fingerprint,
    },
    /// An mk1 card recording no path: its depth and child number are rebuilt
    /// from that empty path, so they say nothing about an asserted one.
    Mk1WithoutPath,
    /// A key given with `--cosigner @N` that is not the md1's key (kept only
    /// under `--allow-mismatch`): it says nothing about this key's origin.
    NotTheKey,
}

/// Bug hunt 2026-11-25 toolkit#1/#2 — the common paths a seed is searched at
/// for a keyed md1 key whose card origin is EMPTY (Brian's ruling): the master
/// key `m`; the shape's canonical origin; BIP-44/49/84/86 and BIP-87
/// `m/<purpose>'/<coin>'/<account>'` and BIP-48 `m/48'/<coin>'/<account>'/1'`
/// and `/2'` for accounts 0..=9; and the Refugium convention
/// `m/270028'/<coin>'/<n>'` for n = 32·round + seat, n in 0..=255 (rounds
/// 0..=7). 270028 is `mr_codec::layout::PURPOSE_NUMBER` (mnemonic-refugium
/// `crates/mr-codec/src/layout.rs`; `seat_path` in
/// `crates/mr-cli/src/lost_or_stolen/succ.rs`), hard-coded here so the toolkit
/// takes no dependency on mr-codec. Coin from `--network`. Deduplicated, in
/// this order.
pub(crate) fn empty_origin_search_paths(
    tree: &md_codec::tree::Node,
    network: CliNetwork,
) -> Vec<DerivationPath> {
    /// mnemonic-refugium `mr_codec::layout::PURPOSE_NUMBER`.
    const REFUGIUM_PURPOSE: u32 = 270_028;
    let coin = network.coin_type();
    let h = |i: u32| ChildNumber::from_hardened_idx(i).expect("below 2^31");
    let mut out: Vec<DerivationPath> = vec![DerivationPath::master()];
    if let Some(op) = crate::cmd::bundle::canonical_origin_for_network(tree, network) {
        if let Ok(p) = origin_path_to_derivation_path(&op) {
            out.push(p);
        }
    }
    for account in 0..=9u32 {
        for purpose in [44u32, 49, 84, 86, 87] {
            out.push(vec![h(purpose), h(coin), h(account)].into());
        }
        for script in [1u32, 2] {
            out.push(vec![h(48), h(coin), h(account), h(script)].into());
        }
    }
    // BIP-45: "m / 45' / *" ... "Hardened derivation is used at this level."
    // "Only the hardened purpose extended public key is shared", so a BIP-45
    // cosigner's key is the m/45' one (no coin or account level).
    out.push(vec![h(45)].into());
    for n in 0..=255u32 {
        out.push(vec![h(REFUGIUM_PURPOSE), h(coin), h(n)].into());
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(p.clone()));
    out
}

fn empty_origin_found_warning(idx: u8, found: &DerivationPath) -> String {
    let path = if found.is_empty() {
        "m".to_string()
    } else {
        format!("m/{found}")
    };
    let mut w = format!(
        "WARNING: md1 cosigner @{idx} carries NO origin path on the card. Its key was FOUND by \
         searching this seed's common paths, at {path}. That path is NOT on the card: record \
         it, because a signer needs it to recognise the key."
    );
    if found.is_empty() {
        w.push_str(" The key is this seed's MASTER key (m): ");
        w.push_str(MASTER_KEY_NOTE);
    }
    w
}

/// The note both master-key paths print (the seed search finding `m`, and a
/// key the card proves to be the master key).
const MASTER_KEY_NOTE: &str = "the wallet sits on the master key, which is non-standard (no \
     hardware wallet derives a wallet there), and the master xpub is on the public cards.";

/// Brian's ruling of 2026-11-26 17:33Z (`tk-bh1125-rf-decision-master-key-auto-m`):
/// the warning for an empty-origin key the card proves to be the master key.
fn master_origin_warning(idx: u8, fingerprint: Fingerprint) -> String {
    format!(
        "WARNING: md1 cosigner @{idx} carries NO origin path on the card. Its key is the master \
         key of {fp}: its own fingerprint (the first 4 bytes of the hash160 of its public key) is \
         {fp}, the fingerprint the card records for it, so its origin is m. That holds only if \
         the card's fingerprint for it is the genuine master fingerprint of the seed: a chance \
         match is about 1 in 2^32, but a card that records the key's own fingerprint instead \
         (forged, or minted with that fingerprint typed by mistake) matches too, and the \
         addresses are the same either way. Confirm it with --cosigner @{idx}=<the master xpub \
         (depth 0) from your wallet> or --from <the seed>. The key is the MASTER key (m): \
         {MASTER_KEY_NOTE}",
        fp = fingerprint.to_string().to_lowercase()
    )
}

/// An origin path as the messages print it: `m` for the master node,
/// `m/<path>` otherwise (review fable N1: never `m/`).
fn origin_text(path: &DerivationPath) -> String {
    if path.is_empty() {
        "m".to_string()
    } else {
        format!("m/{path}")
    }
}

/// The origin in a cosigner line: `m` for the master node (review fable N1:
/// never `[]`), else the path as before (`48'/0'/0'/2'`).
fn cosigner_origin_text(path: &DerivationPath) -> String {
    if path.is_empty() {
        "m".to_string()
    } else {
        path.to_string()
    }
}

/// Whether the card proves `key` to be the master key of `fingerprint`:
/// its own fingerprint (hash160 of the public key) is the card's.
fn is_master_key(
    key: &md_codec::AccountKey,
    fingerprint: Fingerprint,
    network: CliNetwork,
) -> Result<bool, ToolkitError> {
    Ok(
        xpub_from_account_key(key, network, &DerivationPath::master())?.fingerprint()
            == fingerprint,
    )
}

/// `--<long>` of the restore argument whose clap id is `id`. The messages name
/// flags through this so a rename of the argument renames them too.
fn restore_flag(id: &str) -> String {
    use clap::Args;
    let cmd = RestoreArgs::augment_args(clap::Command::new("restore"));
    let arg = cmd
        .get_arguments()
        .find(|a| a.get_id() == id)
        .unwrap_or_else(|| panic!("restore has an argument with id `{id}`"));
    format!(
        "--{}",
        arg.get_long()
            .unwrap_or_else(|| panic!("restore argument `{id}` is a long flag"))
    )
}

/// Brian's ruling of 2026-11-26 (`tk-bh1125-r1-m2-no-seed-depth0-render`):
/// the origin paths the user states for a keyed md1's keys, by `@N`, with the
/// flag that stated each. `--origin @N=m/...` (a bare `m/...` for a
/// single-key card), or a single-sig scheme (`--scheme bip84`) for a
/// single-key card whose script it names. Only a key whose card carries NO
/// origin may be given one; a card origin is never overridden.
fn asserted_origins(
    args: &RestoreArgs,
    cosigners: &[CosignerInfo],
    d: &md_codec::Descriptor,
    network: CliNetwork,
) -> Result<std::collections::BTreeMap<u8, (DerivationPath, String)>, ToolkitError> {
    let conflict = |message: String| ToolkitError::SlotInputViolation {
        kind: "conflict",
        message,
    };
    // Review fable N5: every --origin refusal exits 2.
    let malformed = |message: String| ToolkitError::SlotInputViolation {
        kind: "malformed-origin",
        message,
    };
    let mut out: std::collections::BTreeMap<u8, (DerivationPath, String)> =
        std::collections::BTreeMap::new();
    let origin_flag = restore_flag("origin");
    for v in &args.origin {
        let (idx, path_text) = match v.strip_prefix('@') {
            Some(rest) => {
                let (n, p) = rest.split_once('=').ok_or_else(|| {
                    malformed(format!("{origin_flag} `{v}`: expected @N=m/... or m/..."))
                })?;
                let n: u8 = n
                    .parse()
                    .map_err(|_| malformed(format!("{origin_flag} `{v}`: `@{n}` is not @N")))?;
                (n, p)
            }
            None if cosigners.len() == 1 => (cosigners[0].idx, v.as_str()),
            None => {
                return Err(malformed(format!(
                    "{origin_flag} {v}: this md1 has {} keys; say which one with \
                     {origin_flag} @N=m/...",
                    cosigners.len()
                )))
            }
        };
        // Review fable N4: an empty value (an unset shell variable) is not m.
        if path_text.trim().is_empty() {
            return Err(malformed(format!(
                "{origin_flag} `{v}`: the path is empty; state m for the master node, or \
                 m/<path>"
            )));
        }
        // Review rulings2 final N-1: one `error:` prefix, and the value as typed.
        let path = parse_origin_text(path_text)
            .map_err(|e| malformed(format!("{origin_flag} `{v}`: {e}")))?;
        let c = cosigners.iter().find(|c| c.idx == idx).ok_or_else(|| {
            malformed(format!(
                "{origin_flag} @{idx}: no such key (this md1 has {} keys)",
                cosigners.len()
            ))
        })?;
        if !c.origin.is_empty() {
            return Err(conflict(format!(
                "{origin_flag} @{idx}: the card already records @{idx}'s origin m/{}; \
                 {origin_flag} only states a path the card does not carry.",
                c.origin
            )));
        }
        // The same path given twice for one key is that path (Brian's
        // principle of 2026-11-29); two different paths are refused.
        match out.get(&idx) {
            Some((first, _)) if *first == path => {}
            Some((first, _)) => {
                return Err(conflict(format!(
                    "{origin_flag} @{idx} is given more than once, with different paths \
                     ({} and {}); give it once, with the path the key was made at",
                    origin_text(first),
                    origin_text(&path)
                )))
            }
            None => {
                out.insert(idx, (path, format!("{origin_flag} @{idx}")));
            }
        }
    }

    if let Some(t) = args.template {
        let scheme_flag = restore_flag("scheme");
        if t.is_multisig() {
            // Checked against the card's script already; it states no path.
            return Ok(out);
        }
        let single_empty = cosigners.len() == 1 && cosigners[0].origin.is_empty();
        if !single_empty {
            return Err(ToolkitError::ModeViolation {
                mode: "restore",
                flag: "--scheme",
                message: "--scheme (single-sig) does not apply in multisig --md1 mode; remove it \
                          (it only states the path of a single-key card that carries none)",
            });
        }
        let idx = cosigners[0].idx;
        let name = t.human_name();
        if crate::cmd::bundle::canonical_origin_for_network(&d.tree, network)
            != Some(t.md_origin_path(network, 0))
        {
            return Err(conflict(format!(
                "{scheme_flag} {name} does not describe this md1: its script is not the one \
                 {name} uses, so {name}'s path says nothing about @{idx}."
            )));
        }
        if out.contains_key(&idx) {
            return Err(conflict(format!(
                "both {scheme_flag} and {origin_flag} state @{idx}'s origin; give one."
            )));
        }
        if args.account.iter().any(|n| *n != args.account_primary()) {
            return Err(conflict(
                "--account takes one account for a single-key card. Run restore once per account."
                    .into(),
            ));
        }
        let path = t.derivation_path(network, args.account_primary());
        out.insert(idx, (path, format!("{scheme_flag} {name}")));
    }
    Ok(out)
}

/// The refusal for keys whose card carries no origin and that no seed or
/// statement of the user's places. No example path is suggested (FOLLOWUPS
/// `tk-bh1125-r3-m1-refusal-example-path`): the right one is wherever the key
/// really lives. A key the card proves to be the master key never reaches it
/// (Brian's ruling of 2026-11-26 17:33Z: it resolves to `m`).
fn missing_origin_refusal(missing: &[u8], single_key: bool, seed_given: bool) -> ToolkitError {
    let origin_flag = restore_flag("origin");
    let (subject, verb) = if missing.len() == 1 {
        ("cosigner", "carries")
    } else {
        ("cosigners", "carry")
    };
    let idx_list = missing
        .iter()
        .map(|i| format!("@{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    let seed_note = if seed_given {
        " (the --from seed does not produce it)"
    } else {
        ""
    };
    let scheme_note = if single_key {
        format!(
            ", or name the scheme the card was made with ({} bip44|bip49|bip84|bip86, with \
             --account)",
            restore_flag("scheme")
        )
    } else {
        String::new()
    };
    let extra: Vec<String> = missing
        .iter()
        .flat_map(|i| [origin_flag.clone(), format!("@{i}=m/<path>")])
        .collect();
    let (cmd, redacted) = crate::cmd::bundle::rerun_command_with(&extra, None);
    let mut message = format!(
        "--md1 {subject} {idx_list} {verb} NO origin path on the card, and without the corresponding seed \
         nothing can be derived{seed_note}. Refusing rather than show the key with no path (a \
         bare [fp]xpub claims to be the master key of fp, and this key is not). If you know \
         where the key lives, state it with {origin_flag} @N=m/<path>{scheme_note}: restore \
         then checks it against any --cosigner @N=<xpub> you give, shows it as asserted by \
         you, and exits 4. Or give the key's seed with --from to search its common paths. To \
         state each path you know, replace each <path> and run:\n  {cmd}"
    );
    if redacted {
        message.push_str(
            "\nSecret values typed on the command line are not repeated above; put yours back \
             in place of each <...>, or pass one as =- on stdin.",
        );
    }
    ToolkitError::SlotInputViolation {
        kind: "missing-origin",
        message,
    }
}

/// Check an asserted origin against what the key can say about itself: the
/// depth and child number of an xpub the user gave for it, and, for the
/// master node `m`, that the key IS the master key of its fingerprint.
fn check_asserted_origin(
    idx: u8,
    path: &DerivationPath,
    source: String,
    header: Option<SuppliedHeader>,
    xpub: &Xpub,
    fingerprint: Fingerprint,
) -> Result<(), ToolkitError> {
    let mismatch = |why: String| ToolkitError::SlotInputViolation {
        kind: "path-mismatch",
        message: format!(
            "{source} states {} for md1 cosigner @{idx}, but {why}; refusing.",
            origin_text(path)
        ),
    };
    if let Some(SuppliedHeader::Xpub {
        depth,
        child,
        parent,
    }) = header
    {
        let len = path.len();
        let last = path.as_ref().last().copied();
        if usize::from(depth) != len || (len > 0 && last != Some(child)) {
            let last_text = last.map_or_else(|| "none".to_string(), |c| c.to_string());
            return Err(mismatch(format!(
                "the xpub you gave for it (--cosigner @{idx}) has depth {depth} and child \
                 number {child}, while that path has {len} components ending in {last_text}"
            )));
        }
        // At depth 1 the parent IS the master key, whose fingerprint the md1
        // records.
        if len == 1 && parent != fingerprint {
            return Err(mismatch(format!(
                "the xpub you gave for it (--cosigner @{idx}) has parent fingerprint {}, while \
                 at depth 1 its parent is the master key {}",
                parent.to_string().to_lowercase(),
                fingerprint.to_string().to_lowercase()
            )));
        }
    }
    if path.is_empty() && xpub.fingerprint() != fingerprint {
        return Err(mismatch(format!(
            "the key is not the master key of {} (m is the master node)",
            fingerprint.to_string().to_lowercase()
        )));
    }
    // Review fable I-2: the converse. A key whose own fingerprint (hash160
    // of its public key) is the card's fingerprint IS the master key, so its
    // origin is m and no path below it can be right.
    if !path.is_empty() && xpub.fingerprint() == fingerprint {
        return Err(mismatch(format!(
            "the key is the master key of {fp} (its own fingerprint is {fp}), so its origin \
             can only be m and no path below it can be right; state {} @{idx}=m if this \
             wallet uses the master key",
            restore_flag("origin"),
            fp = fingerprint.to_string().to_lowercase()
        )));
    }
    Ok(())
}

fn asserted_origin_warning(
    idx: u8,
    path: &DerivationPath,
    source: String,
    header: Option<SuppliedHeader>,
) -> String {
    let header = match header {
        Some(SuppliedHeader::Xpub { .. }) => format!(
            " The xpub you gave for it (--cosigner @{idx}) has the depth and child number this \
             path implies; that checks only the path's length and last step, not the steps \
             before it."
        ),
        Some(SuppliedHeader::NotTheKey) => format!(
            " The key you gave for it (--cosigner @{idx}) is not the md1's key, so it says \
             nothing about this path and checked nothing."
        ),
        Some(SuppliedHeader::Mk1WithoutPath) => format!(
            " The mk1 card you gave for it (--cosigner @{idx}) records no path either, so it \
             cannot check this one."
        ),
        None => format!(
            " No --cosigner @{idx}=<xpub> was given, so not even its depth and child number \
             were checked."
        ),
    };
    format!(
        "WARNING: md1 cosigner @{idx}'s origin {} ({source}) is asserted by you, not on the \
         card.{header} An xpub header cannot confirm the purpose or coin of a path: check this \
         path against your records, and the wallet's first address, before trusting this \
         wallet.",
        origin_text(path)
    )
}

/// Write `found` as `@ci`'s origin into the descriptor's path declaration.
fn set_origin_on_descriptor(d: &mut md_codec::Descriptor, ci: usize, found: &DerivationPath) {
    use md_codec::origin_path::{OriginPath, PathComponent, PathDeclPaths};
    let op = OriginPath {
        components: found
            .into_iter()
            .map(|c| match *c {
                ChildNumber::Hardened { index } => PathComponent {
                    hardened: true,
                    value: index,
                },
                ChildNumber::Normal { index } => PathComponent {
                    hardened: false,
                    value: index,
                },
            })
            .collect(),
    };
    let n = d.n as usize;
    let mut v = match &d.path_decl.paths {
        PathDeclPaths::Shared(s) => vec![s.clone(); n],
        PathDeclPaths::Divergent(v) => v.clone(),
    };
    if ci < v.len() {
        v[ci] = op;
    }
    d.path_decl.paths = PathDeclPaths::Divergent(v);
}

/// `true` iff the card is a non-taproot `wsh` / `sh(wsh)` whose tree holds a
/// `Tag::Multi` node and no `Tag::SortedMulti` node: exactly the set the two
/// H10 arms of `emit_payload` refuse (FIX_tk_sparrow_unsorted_multi rule 5).
fn unsorted_multi_tree(root: &md_codec::tree::Node) -> bool {
    use md_codec::tree::Body;
    use md_codec::Tag;
    fn has(n: &md_codec::tree::Node, tag: Tag) -> bool {
        n.tag == tag
            || match &n.body {
                Body::Children(c) => c.iter().any(|x| has(x, tag)),
                Body::Variable { children, .. } => children.iter().any(|x| has(x, tag)),
                _ => false,
            }
    }
    let below = match (&root.tag, &root.body) {
        (Tag::Wsh, Body::Children(c)) if c.len() == 1 => &c[0],
        (Tag::Sh, Body::Children(c)) if c.len() == 1 && c[0].tag == Tag::Wsh => &c[0],
        _ => return false,
    };
    has(below, Tag::Multi) && !has(below, Tag::SortedMulti)
}

/// Guard the exact text published to the holder, including after origin recovery.
fn checked_md1_descriptor(
    descriptor: &str,
) -> Result<MsDescriptor<DescriptorPublicKey>, ToolkitError> {
    let parsed = MsDescriptor::<DescriptorPublicKey>::from_str(descriptor)
        .map_err(|e| bad(format!("--md1 descriptor parse: {e}")))?;
    if parsed.to_string() != descriptor {
        return Err(internal(
            "--md1 internal error: the reconstructed descriptor does not survive a parse→print round-trip (miniscript Display infidelity); refusing rather than print a possibly-unfaithful descriptor. The engraved card remains a faithful backup.",
        ));
    }
    Ok(parsed)
}

/// `mnemonic restore --md1 …` — reconstruct the concrete watch-only multisig
/// descriptor from a wallet-policy md1; cross-check `--from`/`--cosigner`.
fn run_multisig<R: Read, W: Write, E: Write>(
    args: &RestoreArgs,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    let network = args.network.unwrap_or(CliNetwork::Mainnet);

    // `--expect-xpub`/`--scheme` are single-sig-only here. `--format` IS
    // supported in multisig mode (v0.45.0) — emitted below via
    // `build_multisig_import_payload`.
    if args.expect_xpub.is_some() {
        return Err(ToolkitError::ModeViolation {
            mode: "restore",
            flag: "--expect-xpub",
            message: "--expect-xpub is single-sig only; multisig cross-check uses --from / --cosigner @N=",
        });
    }
    // A single-sig `--scheme` is checked once the card is decoded: it states
    // the path of a single-key card that carries none (`asserted_origins`).

    // --- 1. Reassemble the md1 card(s) ---
    let md1_refs: Vec<&str> = args.md1.iter().map(|s| s.as_str()).collect();
    let mut d = reassemble_any_form(&md1_refs).map_err(|e| bad(format!("--md1 decode: {e}")))?;

    refuse_malformed_liana(&d)?;

    // --- 2. Gate: wallet-policy requirement (taproot multisig handled in §3) ---
    if !d.is_wallet_policy() {
        return Err(ToolkitError::ModeInputViolation {
            mode: "restore",
            flag: "--md1",
            message: "--md1 is template-only (no concrete cosigner keys); multisig restore needs a wallet-policy md1 (the toolkit emits these for every cosigner set)",
        });
    }

    refuse_flags_a_keyed_card_leaves_unread(args)?;
    check_template_scheme(&d, args.template.filter(CliTemplate::is_multisig))?;

    // Use-site fidelity guard (P2.3, narrowed): faithful per-`@N` reconstruction
    // (C1 routing + C2 multipath builder) now restores non-taproot, non-hardened
    // override cards correctly — so the blanket override refusal is gone. TWO
    // residual shapes still RECONSTRUCT WRONG/UNDERIVABLE and must refuse loudly
    // (the funds-safety class this fix closes); both predicates are SHARED with
    // the engrave-surface advisory (`unrestorable_advisory.rs`) so the advisory
    // fires IFF restore refuses (exact parity).
    //
    //  (1) ANY hardened use-site (baseline OR override; `/*h` wildcard OR a
    //      hardened multipath alt) — watch-only cannot derive hardened, and a
    //      reconstructed descriptor would silently render an unhardened `/*`.
    //  (2) A TAPROOT override card OUTSIDE the restorable subset (#26): a
    //      `sortedmulti_a` leaf (md-codec render gap), a non-NUMS real trunk key
    //      (D7 out of scope), or a hardened use-site — these still route around
    //      the faithful per-`@N` arm and would mis-render, so they refuse. The
    //      RESTORABLE subset — non-hardened `tr(NUMS, multi_a)` — is ADMITTED
    //      (`restorable_taproot_override_card`) and reaches the P2.2 reroute.
    if md_codec::to_miniscript::has_hardened_use_site(&d) {
        return Err(ToolkitError::ModeInputViolation {
            mode: "restore",
            flag: "--md1",
            message: "this md1 uses a hardened use-site path (`/*h` wildcard or a hardened multipath alternative, baseline or per-cosigner) — watch-only addresses cannot be derived from it, and a reconstructed descriptor would silently render an unhardened path. Faithful reconstruction is not supported. The engraved card remains a faithful backup. Tracked: restore-md1-per-key-use-site-and-hardened-wildcard",
        });
    }
    if taproot_override_card(&d) && !restorable_taproot_override_card(&d) {
        return Err(ToolkitError::ModeInputViolation {
            mode: "restore",
            flag: "--md1",
            message: "this taproot md1 carries per-cosigner use-site path overrides in a shape the toolkit cannot yet reconstruct faithfully (a sortedmulti_a tap leaf, or a non-NUMS internal/trunk key). Non-hardened tr(NUMS, multi_a(...)) override cards ARE restorable; other taproot override shapes route around the per-key reconstruction path and emitting a single shared suffix would misrepresent the wallet. The engraved card remains a faithful backup. Tracked: restore-md1-taproot-use-site-override-arm",
        });
    }

    // --- 3. Classify: template + (taproot) NUMS internal key. ---
    // Taproot md1 (`Tag::Tr`): `classify_taproot_restore` 3-ways the tree —
    // single-leaf `multi_a`/`sortedmulti_a` → the byte-identical Template path
    // (routing AROUND md-codec's `to_miniscript`, which errors on a root
    // `SortedMultiA`; the toolkit's own miniscript rev 95fdd1c HAS
    // `Terminal::SortedMultiA`); general single-leaf or any-depth tap-tree
    // `tr(NUMS,…)` → GeneralFaithful (`template_opt = None`, falls through the
    // SAME general-policy machinery as wsh below, v0.55.1; non-NUMS real-trunk
    // reconstructs since v0.55.3; depth ≥2 since 2026-08-20); `sortedmulti_a`-under-TapTree /
    // `@-in-both` (trunk key also a leaf key) → loud structural refusals.
    // wsh/sh-wsh keep `to_miniscript_descriptor`. `template_opt = Some(_)`
    // ONLY for a strictly-plain `wsh/sh-wsh(multi|sortedmulti)` (or
    // single-leaf taproot multi_a/sortedmulti_a) md1 → the existing
    // byte-for-byte `build_descriptor_string` path. `None` = a GENERAL policy
    // (timelocks/hashlocks/andor/decay/…) → `faithful_multisig_descriptor`,
    // which keeps the full tree instead of silently collapsing it to plain
    // multisig (the C1 funds-safety fix). Discrimination is STRUCTURAL on the
    // md1 tree, NOT `template_from_descriptor` (its `Wsh(_) => WshMulti` arm IS
    // the collapse bug).
    let is_taproot = d.tree.tag == md_codec::Tag::Tr;
    let (template_opt, tap_internal_key): (Option<CliTemplate>, Option<TaprootInternalKey>) =
        if is_taproot && restorable_taproot_override_card(&d) {
            // P2.2 (#26): a RESTORABLE taproot override card — `tr(NUMS, multi_a)`
            // with per-`@N` divergent suffixes, non-hardened. The single-leaf
            // `multi_a` Template path hardcodes one shared `<0;1>` suffix per key
            // and would silently collapse `@1`'s divergent alt — so FORCE the
            // faithful arm (`template_opt = None`), exactly as the non-taproot
            // override path below does. The internal key is NUMS by the
            // predicate's `is_nums:true` conjunct. The faithful arm routes through
            // `faithful_multisig_descriptor` → md-codec's multipath builder, which
            // reconstructs each `@N`'s OWN group. (`classify_taproot_restore` is
            // tree-only and cannot see overrides, so the verdict is computed here
            // at the call site, mirroring the non-taproot override reroute.)
            (None, Some(TaprootInternalKey::Nums))
        } else if is_taproot {
            match classify_taproot_restore(&d.tree)? {
                // scratch fix #38: the Template arm hard-codes `/<0;1>/*`; a card
                // with any other baseline use-site must go the faithful arm.
                TaprootRestore::Template(_, ik)
                    if d.use_site_path
                        != md_codec::use_site_path::UseSitePath::standard_multipath() =>
                {
                    (None, Some(ik))
                }
                TaprootRestore::Template(t, ik) => (Some(t), Some(ik)),
                TaprootRestore::GeneralFaithful(ik) => (None, ik),
            }
        } else if d.tlv.use_site_path_overrides.is_some() {
            // C1 (P2.1): an override card carries per-`@N` divergent suffixes the
            // plain-template renderer cannot express (it hardcodes `<0;1>` per
            // key). Force the faithful arm (`template_opt = None`), which
            // reconstructs each `@N`'s OWN group via the md-codec multipath
            // builder. (Taproot override cards never reach here — pre-refused by
            // the use-site guard above.)
            (None, None)
        } else {
            (plain_template_from_tree(&d.tree, &d.use_site_path), None)
        };
    // The "is multisig" hard-gate applies ONLY to the plain arm (a plain
    // multi/sortedmulti tree always carries a threshold). The general arm does
    // NOT require `k` — it routes to `faithful_multisig_descriptor` regardless
    // (R0-r1 I1: the cryptic k-gate must not pre-empt the clear general refusal).
    let k_opt: Option<u8> = crate::cmd::bundle::extract_multisig_threshold(&d.tree);

    // Every taproot card that reaches here has a script leaf (a keypath-only tr
    // is refused above), and Sparrow cannot hold a taproot script path. Refuse
    // now, before any seed is read, with the emitter's own text.
    // FIX_tk_sparrow_taproot_1130 rule 6: the one argv-only usage conflict
    // (exit 64) is still checked first, before any input is read.
    // Also an unsorted multisig card (Sparrow sorts multisig keys;
    // FIX_tk_sparrow_unsorted_multi rule 5).
    let sparrow_unsorted = !is_taproot
        && args.format == Some(CliExportFormat::Sparrow)
        && unsorted_multi_tree(&d.tree);
    // Only reject shapes the destination already cannot emit. Do not
    // prompt for a seed when public card information decides this.
    let incompatible = match args.format {
        Some(CliExportFormat::Specter) => Some(bad(
            "--format specter: missing wallet name. Restore cannot supply one. Use --format descriptor.",
        )),
        Some(CliExportFormat::Green)
            if is_taproot || template_opt.is_some() || d.tree.tag == md_codec::Tag::Wsh =>
        {
            Some(bad(
                "--format green does not support multisig or taproot script policies. \
                 Its file import is singlesig-only. Use --format descriptor.",
            ))
        }
        Some(fmt @ (CliExportFormat::Coldcard | CliExportFormat::ColdcardMultisig
            | CliExportFormat::Jade | CliExportFormat::Electrum)) => {
            let name = match fmt {
                CliExportFormat::Coldcard => "coldcard",
                CliExportFormat::ColdcardMultisig => "coldcard-multisig",
                CliExportFormat::Jade => "jade",
                _ => "electrum",
            };
            match template_opt {
                Some(CliTemplate::WshMulti | CliTemplate::ShWshMulti) => {
                    Some(ToolkitError::ExportWalletUnsortedMultisigUnsupported { format: name })
                }
                Some(t) if is_taproot => Some(bad(format!(
                    "--format {name} cannot represent this md1 taproot policy ({}). Use --format descriptor.",
                    t.human_name()
                ))),
                None => Some(usage(format!(
                    "--format {name} cannot represent the general policy on this md1. Use --format descriptor."
                ))),
                _ => None,
            }
        }
        _ => None,
    };
    if incompatible.is_some()
        || (is_taproot && args.format == Some(CliExportFormat::Sparrow))
        || sparrow_unsorted
    {
        if crate::passphrase_input::reads_stdin(args.passphrase.as_deref(), args.passphrase_stdin)
            && args
                .from
                .as_deref()
                .and_then(|f| f.split_once('='))
                .map(|(_, v)| v)
                == Some("-")
        {
            return Err(usage(format!(
                "{} cannot coexist with --from <node>=- (a single stdin cannot serve both)",
                crate::passphrase_input::stdin_spelling(args.passphrase_stdin)
            )));
        }
        if let Some(error) = incompatible {
            return Err(error);
        }
        if sparrow_unsorted {
            return Err(ToolkitError::ExportWalletUnsortedMultisigUnsupported {
                format: "sparrow",
            });
        }
        return Err(ToolkitError::BadInput(
            crate::wallet_export::SPARROW_TAPROOT_SCRIPT_PATH_REFUSAL.into(),
        ));
    }

    // --- 4. Build cosigner slots from the wallet-policy keys ---
    let expanded = md_codec::canonicalize::expand_per_at_n(&d)
        .map_err(|e| bad(format!("--md1 expand: {e}")))?;
    let mut slots: Vec<ResolvedSlot> = Vec::with_capacity(expanded.len());
    let mut cosigners: Vec<CosignerInfo> = Vec::with_capacity(expanded.len());
    for e in &expanded {
        // The `is_wallet_policy()` gate guarantees `Some`; handle `None`
        // defensively rather than `unwrap` (R0-r2).
        let key = e
            .xpub
            .ok_or_else(|| bad(format!("--md1 cosigner @{} has no concrete pubkey", e.idx)))?;
        let fp_bytes = e
            .fingerprint
            .ok_or_else(|| bad(format!("--md1 cosigner @{} has no fingerprint", e.idx)))?;
        let fingerprint = Fingerprint::from(fp_bytes);
        let origin = origin_path_to_derivation_path(&e.origin_path)?;
        let xpub = xpub_from_account_key(&key, network, &origin)?;
        slots.push(ResolvedSlot {
            xpub,
            fingerprint,
            path: origin.clone(),
            entropy: None,
            master_xpub: None,
            language: None,
            _entropy_pin: None,
        });
        cosigners.push(CosignerInfo {
            idx: e.idx,
            fingerprint,
            origin,
            key,
            note: String::new(),
            origin_source: "card",
        });
    }

    check_expect_references(args)?;

    // Brian's ruling of 2026-11-26 (`tk-bh1125-r1-m2-no-seed-depth0-render`):
    // the paths the user states for keys whose card carries no origin.
    let mut asserted = asserted_origins(args, &cosigners, &d, network)?;
    // The network rule (Spec B unit 2, R2.1-R2.9): a slot with a `--cosigner`
    // card is that card's key, carrying the md1 slot's coin and the card's own;
    // a slot with none is its md1 coin alone (run form). A `--from` seed does
    // not exempt the md1 (R2.9).
    // A key whose card carries no origin has the path the user stated for it
    // (`--origin @N=`), if any: "the path <p> given with --origin @N".
    let slot_coin = |n: u8| -> Vec<crate::network_rule::KeyCoin> {
        cosigners
            .iter()
            .find(|c| c.idx == n)
            .and_then(|c| match asserted.get(&n) {
                Some((path, flag)) if c.origin.is_empty() => crate::network_rule::key_coin(
                    crate::network_rule::PathWho::Flag(flag.clone()),
                    path,
                ),
                _ => crate::network_rule::key_coin(
                    crate::network_rule::PathWho::Named(crate::network_rule::Who::key(n as usize)),
                    &c.origin,
                ),
            })
            .into_iter()
            .collect()
    };
    let parsed_cosigners = parse_positioned_cosigners(&args.cosigner, slot_coin)?;
    {
        use crate::network_rule::Source;
        let mut sources: Vec<Source> = Vec::new();
        for c in &cosigners {
            match parsed_cosigners.get(&c.idx) {
                Some(p) => sources.push(Source::Key(p.source.clone())),
                None => sources.extend(slot_coin(c.idx).into_iter().map(Source::Coin)),
            }
        }
        // A `--cosigner` position the wallet does not have is refused below.
        network_check(args, sources, false, stderr)?;
    }

    // Plain arm: existing `build_descriptor_string` (byte-for-byte unchanged —
    // `tap_internal_key` is `Some(ik)` for taproot, `None` for non-taproot,
    // exactly as before). General arm: the faithful reconstruction.
    // Bug hunt 2026-11-25 toolkit#1/#2: built through a closure so the
    // descriptor can be rebuilt once an empty-origin key's path is FOUND by the
    // seed search below (the addresses do not depend on the origin).
    let build_desc =
        |slots: &[ResolvedSlot], d: &md_codec::Descriptor| -> Result<String, ToolkitError> {
            match template_opt {
                Some(template) => build_descriptor_string(
                    template,
                    slots,
                    k_opt.expect("plain/taproot template arm always carries a threshold"),
                    tap_internal_key,
                ),
                None => faithful_multisig_descriptor(d, network),
            }
        };
    let mut descriptor = build_desc(&slots, &d)?;

    // --- 5. First receive address(es), chain 0. ---
    // Taproot AND the general arm derive from the reconstructed descriptor STRING
    // via the toolkit's miniscript (self-consistency: print and address agree).
    // The plain wsh/sh-wsh arm keeps the md-codec tree path. `d.derive_address`
    // re-enters md-codec's `to_miniscript` which errors on `SortedMultiA`, so the
    // string path is mandatory for taproot; for the general arm it guarantees the
    // address matches the FAITHFUL descriptor we print (R0 v2 C1 / crux 4).
    let first_recv: Vec<String> = if is_taproot || template_opt.is_none() {
        // Display fidelity (v0.55.1, R0 Q4) applies before deriving addresses as well.
        let parsed = checked_md1_descriptor(&descriptor)?;
        // Consensus-masked older() advisory (Adapter B, fail-closed): a bit-31
        // or zero-16-bit card would have errored at `from_str` above before
        // reaching here, so only the `Masked` consequence can fire. Non-blocking.
        let adv = crate::timelock_advisory::older_advisories_descriptor(&parsed);
        crate::timelock_advisory::emit_advisories(&adv, stderr);
        crate::timelock_advisory::emit_wallet_notes_descriptor(
            &parsed,
            network != CliNetwork::Mainnet,
            crate::wallet_notes::Verb::Shows,
            stderr,
        );
        crate::descriptor_builder::allow::warn_sigless_branch(&parsed, stderr);
        crate::derive_address::derive_receive_addresses(
            &parsed,
            args.count,
            network.to_bitcoin_network(),
        )?
    } else {
        let mut v = Vec::with_capacity(args.count as usize);
        for i in 0..args.count {
            let addr = d
                .derive_address(0, i, network.to_bitcoin_network())
                .map_err(|e| bad(format!("first receive address @{i}: {e}")))?;
            v.push(addr.assume_checked().to_string());
        }
        v
    };

    // --- 6. Cross-check (own seed via --from; cosigners via --cosigner @N=) ---
    let mut mismatch: Option<(&'static str, String, String, Option<u8>)> = None;
    let mut seed_passphrase: Option<Passphrase> = None;
    let has_reference = args.from.is_some() || !args.cosigner.is_empty();
    // Positions whose key was INDEPENDENTLY validated (own seed + each passing
    // `--cosigner @N`). C1: ONLY these may be labeled verified — never blanket-
    // label the positions that were not actually cross-checked.
    let mut verified_positions: std::collections::BTreeSet<u8> = std::collections::BTreeSet::new();

    // 6a. own seed (--from) → infer position by 65-byte match.
    let mut own_pos: Option<u8> = None;
    let mut own_seed: Option<(u8, Fingerprint)> = None;
    // Empty-origin keys whose path the seed search FOUND (it may be `m`, the
    // master node, which is an empty path too).
    let mut found_by_seed: std::collections::BTreeSet<u8> = std::collections::BTreeSet::new();
    let mut found_warnings: Vec<String> = Vec::new();
    if let Some(from_raw) = args.from.as_deref() {
        let from = parse_from_input(from_raw).map_err(bad)?;
        let from_uses_stdin = from.value == "-";
        if !matches!(
            from.node,
            NodeType::Ms1 | NodeType::Phrase | NodeType::Entropy | NodeType::Seedqr
        ) {
            return Err(bad(format!(
                "--from {} is not a seed source for restore (use ms1/phrase/entropy/seedqr)",
                from.node.as_str()
            )));
        }
        refuse_entropy_language(from.node, args.language)?;
        // F-687: `--passphrase -` reads stdin exactly as `--passphrase-stdin`.
        if crate::passphrase_input::reads_stdin(args.passphrase.as_deref(), args.passphrase_stdin)
            && from_uses_stdin
        {
            return Err(usage(format!(
                "{} cannot coexist with --from <node>=- (a single stdin cannot serve both)",
                crate::passphrase_input::stdin_spelling(args.passphrase_stdin)
            )));
        }
        if !from_uses_stdin && !crate::env_sentinel::is_private_ref(&from.value) {
            let node = from_raw.split('=').next().unwrap_or("");
            crate::secret_advisory::secret_in_argv_warning(
                stderr,
                &format!("--from {node}="),
                &format!("--from {node}=-"),
            );
        }
        crate::passphrase_input::emit_argv_note(
            args.passphrase.as_deref(),
            args.passphrase_stdin,
            stderr,
        );
        // cycle-14 (L22): wrap in Zeroizing (handler-scope scrub).
        // F-687: the one `--passphrase` rule (`-` = stdin, `@env:VAR` = env).
        let passphrase: zeroize::Zeroizing<String> = crate::passphrase_input::resolve_for_reading(
            args.passphrase.as_deref(),
            args.passphrase_stdin,
            args.passphrase_exact,
            stdin,
            stderr,
        )?
        .0;
        let from_value: zeroize::Zeroizing<String> = if from_uses_stdin {
            crate::passphrase_input::read_seed_input(stdin)?
        } else {
            zeroize::Zeroizing::new(crate::env_sentinel::resolve_env_var_sentinel(
                &from.value,
                "--from",
            )?)
        };
        let (entropy, derive_language) =
            resolve_seed_entropy(&from.node, &from_value, args.language)?;
        let _pin = mnemonic_toolkit::mlock::pin_pages_for(&entropy[..]);
        // M1: pin the passphrase too (parity with the single-sig `run` path).
        let _pin_pp = (!passphrase.is_empty())
            .then(|| mnemonic_toolkit::mlock::pin_pages_for(passphrase.as_bytes()));
        seed_passphrase = Some(Passphrase::of(&passphrase));

        // Derive the own key at each cosigner's origin; the 65-byte match is the
        // own position (stronger than a master-fp match, R0-r1 M3).
        //
        // Bug hunt 2026-11-25 toolkit#1/#2: a cosigner whose card origin is
        // EMPTY is skipped here (deriving at an empty path would silently
        // accept a master-key match as if the card said `m`); the
        // empty-origin search below handles it.
        for c in &cosigners {
            if c.origin.is_empty() {
                continue;
            }
            let acct = crate::derive_slot::derive_bip32_from_entropy_at_path(
                &entropy,
                &passphrase,
                derive_language,
                network,
                &c.origin,
            )?;
            if crate::synthesize::xpub_to_65(&acct.account_xpub) == c.key.key {
                // scratch fix #42: the engraved fingerprint must match too.
                // 00000000 states none (`card_fingerprints`).
                if !fingerprint_fits(Some(acct.master_fingerprint), c.fingerprint) {
                    mismatch = Some((
                        "cosigner-fingerprint",
                        format!(
                            "seed master fp {}",
                            acct.master_fingerprint.to_string().to_lowercase()
                        ),
                        format!(
                            "md1 cosigner @{} engraved fingerprint {}",
                            c.idx,
                            c.fingerprint.to_string().to_lowercase()
                        ),
                        Some(c.idx),
                    ));
                    break;
                }
                own_pos = Some(c.idx);
                own_seed = Some((c.idx, acct.master_fingerprint));
                verified_positions.insert(c.idx);
                break;
            }
        }
        // Bug hunt 2026-11-25 toolkit#1/#2 (Brian's ruling): the card carries
        // no origin for some key. Search this seed's common paths for an EXACT
        // key match (chain code + public key). Exactly one match: proceed with
        // that origin and warn loudly that it was found, not read. No match:
        // refuse rather than guess.
        let empty_origin: Vec<usize> = cosigners
            .iter()
            .enumerate()
            .filter(|(_, c)| c.origin.is_empty())
            .map(|(i, _)| i)
            .collect();
        if own_pos.is_none() && mismatch.is_none() && !empty_origin.is_empty() {
            let paths = empty_origin_search_paths(&d.tree, network);
            let derived = crate::derive_slot::derive_accounts_xpub_only(
                &entropy,
                &passphrase,
                derive_language,
                network,
                &paths,
            )?;
            let mut matches: Vec<(usize, DerivationPath, Fingerprint)> = Vec::new();
            for &ci in &empty_origin {
                for (p, (xpub, master_fp)) in paths.iter().zip(derived.iter()) {
                    if crate::synthesize::xpub_to_65(xpub) == cosigners[ci].key.key {
                        matches.push((ci, p.clone(), *master_fp));
                    }
                }
            }
            match matches.as_slice() {
                [(ci, found, master_fp)] => {
                    let ci = *ci;
                    let c_idx = cosigners[ci].idx;
                    if !fingerprint_fits(Some(*master_fp), cosigners[ci].fingerprint) {
                        mismatch = Some((
                            "cosigner-fingerprint",
                            format!("seed master fp {}", master_fp.to_string().to_lowercase()),
                            format!(
                                "md1 cosigner @{} engraved fingerprint {}",
                                c_idx,
                                cosigners[ci].fingerprint.to_string().to_lowercase()
                            ),
                            Some(c_idx),
                        ));
                    } else {
                        // A path the seed search FOUND is read from the seed; a
                        // different one the user asserted for the same key is
                        // refused (an equal one is no assertion). Checked
                        // before the found-path warning, so no warning about a
                        // wallet that is then not shown (review rulings2-r1 M-3).
                        if let Some((path, source)) = asserted.get(&c_idx) {
                            if path != found {
                                return Err(ToolkitError::SlotInputViolation {
                                    kind: "path-mismatch",
                                    message: format!(
                                        "{source} states {} for md1 cosigner @{c_idx}, but the \
                                         --from seed's key is at {}; remove one of them.",
                                        origin_text(path),
                                        origin_text(found)
                                    ),
                                });
                            }
                        }
                        // Review rulings2 final N-3: printed once nothing is
                        // refused (with the other origin warnings below).
                        found_warnings.push(empty_origin_found_warning(c_idx, found));
                        cosigners[ci].origin = found.clone();
                        found_by_seed.insert(c_idx);
                        slots[ci].path = found.clone();
                        slots[ci].xpub = xpub_from_account_key(&cosigners[ci].key, network, found)?;
                        set_origin_on_descriptor(&mut d, ci, found);
                        own_pos = Some(c_idx);
                        own_seed = Some((c_idx, *master_fp));
                        verified_positions.insert(c_idx);
                    }
                }
                [] => {
                    let (subject, verb) = if empty_origin.len() == 1 {
                        ("cosigner", "carries")
                    } else {
                        ("cosigners", "carry")
                    };
                    let idx_list = empty_origin
                        .iter()
                        .map(|&i| format!("@{}", cosigners[i].idx))
                        .collect::<Vec<_>>()
                        .join(", ");
                    return Err(bad(format!(
                        "--md1 {subject} {idx_list} {verb} NO origin path on the card, and no \
                         common path of this seed produces a matching key (searched: the master key m, \
                         this shape's canonical origin, BIP-44/49/84/86 and BIP-87 \
                         m/<purpose>'/<coin>'/<0..9>', BIP-48 m/48'/<coin>'/<0..9>'/1' and /2', \
                         BIP-45 m/45', and Refugium m/270028'/<coin>'/<0..255>'), and the seed \
                         matches no other \
                         cosigner. Refusing rather than guess a path: check the seed, passphrase \
                         and --network, and that this is the right card. Keep the cards."
                    )));
                }
                _ => {
                    return Err(bad(
                        "--md1: more than one path of this seed produces an empty-origin key on \
                         the card; refusing rather than guess which one is meant.",
                    ));
                }
            }
        }
        if own_pos.is_none() && mismatch.is_none() {
            // The supplied seed is not a cosigner of this wallet.
            let derived_fp = {
                // Recompute master fp once for the message (path-independent).
                let acct = crate::derive_slot::derive_bip32_from_entropy_at_path(
                    &entropy,
                    &passphrase,
                    derive_language,
                    network,
                    &cosigners[0].origin,
                )?;
                acct.master_fingerprint.to_string().to_lowercase()
            };
            mismatch = Some((
                "cosigner-seed",
                format!("seed master fp {derived_fp}"),
                "a cosigner of this md1 wallet".to_string(),
                None,
            ));
        }
    }

    // A path the seed search FOUND was checked against an asserted one above;
    // an equal one is no assertion.
    asserted.retain(|i, _| !found_by_seed.contains(i));

    // What each xpub or mk1 the user gave (--cosigner @N=) says about an
    // origin asserted for it.
    let mut supplied_headers: std::collections::BTreeMap<u8, SuppliedHeader> =
        std::collections::BTreeMap::new();
    // Seats whose key was checked and whose md1 path nothing checked.
    let mut path_unchecked: std::collections::BTreeSet<u8> = std::collections::BTreeSet::new();
    // The origin each mk1 card given with --cosigner @N records (a non-empty
    // path, and the fingerprint when the card carries one). Review r1 I1: for
    // a key whose md1 carries no origin this is a card-recorded origin.
    let mut mk1_origins: std::collections::BTreeMap<u8, (DerivationPath, Option<Fingerprint>)> =
        std::collections::BTreeMap::new();

    // 6b. explicit cosigner assertions (--cosigner @N=mk1|xpub).
    if mismatch.is_none() && !args.cosigner.is_empty() {
        // Values grouped by position N and decoded before the network rule.
        for (n, p) in &parsed_cosigners {
            let c = cosigners.iter().find(|c| c.idx == *n).ok_or_else(|| {
                bad(format!(
                    "--cosigner @{n}: position out of range (wallet has {} cosigners)",
                    cosigners.len()
                ))
            })?;
            // Review fable I-1: what the supplied key says about an origin
            // (its header, an mk1's recorded path) counts only once that key
            // IS the md1's key; under --allow-mismatch a key for another key
            // supplies and checks nothing.
            let header = p.header;
            let mk1_origin = p.mk1_origin.clone();
            let supplied65 = p.key65;
            if supplied65 != c.key.key {
                let mut matches = cosigners.iter().filter(|other| other.key.key == supplied65);
                if let (Some(other), None) = (matches.next(), matches.next()) {
                    writeln!(stderr, "note: md1 numbers keys by first occurrence. The key given for @{n} matches @{}. Check its origin before using --cosigner @{}=<key>.", other.idx, other.idx).map_err(ToolkitError::Io)?;
                }
                supplied_headers.insert(*n, SuppliedHeader::NotTheKey);
                mismatch = Some((
                    "cosigner-key",
                    format!("supplied key for @{n}"),
                    format!(
                        "md1 cosigner @{n} ({})",
                        c.fingerprint.to_string().to_lowercase()
                    ),
                    Some(*n),
                ));
                break;
            }
            // The same key under another path: the key is right, the md1's path
            // or the supplied one is not, so the seat is not cross-checked.
            // (A path the md1 does not state is settled further down.)
            // `mr` writes a key that no seed or plate gave without its place
            // (depth 0, no parent): such a header states no path.
            let states_nothing = mk1_origin.is_none()
                && matches!(header, SuppliedHeader::Xpub { depth, child, parent }
                    if crate::key_claims::header_states_nothing(depth, child, parent));
            if !c.origin.is_empty() && !found_by_seed.contains(n) {
                let own_fingerprint = {
                    use bitcoin::hashes::{hash160, Hash};
                    let id = hash160::Hash::hash(&c.key.key[32..]).to_byte_array();
                    Fingerprint::from([id[0], id[1], id[2], id[3]])
                };
                let said = match (&mk1_origin, header) {
                    (Some((path, _)), _) if *path != c.origin => {
                        Some((format!("the mk1 card given for @{n} says m/{path}"), ""))
                    }
                    // The key's own fingerprint is the one the card gives as
                    // its master's: it is a master key, and its path is m.
                    _ if states_nothing && own_fingerprint == c.fingerprint => Some((
                        format!(
                            "the xpub given for @{n} is a master key ({own_fingerprint} is its own \
                             fingerprint), whose path is m"
                        ),
                        "",
                    )),
                    (None, SuppliedHeader::Xpub { depth, child, .. })
                        if !states_nothing
                            && (usize::from(depth) != c.origin.len()
                                || c.origin.as_ref().last() != Some(&child)) =>
                    {
                        Some((
                            format!(
                                "the xpub given for @{n} says depth {depth}, child number {child}"
                            ),
                            " (a path of that many steps, ending in that number)",
                        ))
                    }
                    _ => None,
                };
                if let Some((said, note)) = said {
                    if !args.allow_mismatch {
                        writeln!(stderr, "✗ MISMATCH").map_err(ToolkitError::Io)?;
                        return Err(ToolkitError::SlotInputViolation {
                            kind: "path-mismatch",
                            message: format!(
                                "the md1 puts the key of cosigner @{n} at m/{}, but {said}{note}. \
                                 It is the same key, so one of the two paths is wrong, and a \
                                 signer given the wrong one does not find the key. Look up the \
                                 path where the key was exported. --allow-mismatch shows the \
                                 md1's wallet as it stands.",
                                c.origin
                            ),
                        });
                    }
                    mismatch = Some((
                        "cosigner-path",
                        said,
                        format!("md1 cosigner @{n} at m/{}", c.origin),
                        Some(*n),
                    ));
                    break;
                }
            }
            // The seed proved its own seat's path (`own_pos`, `found_by_seed`).
            if states_nothing
                && !c.origin.is_empty()
                && !found_by_seed.contains(n)
                && own_pos != Some(*n)
            {
                writeln!(
                    stderr,
                    "note: the xpub given for @{n} is the md1's key and states no path, so the \
                     md1's path m/{} was not checked against it",
                    c.origin
                )
                .map_err(ToolkitError::Io)?;
                path_unchecked.insert(*n);
            }
            verified_positions.insert(*n);
            supplied_headers.insert(*n, header);
            if let Some(o) = mk1_origin {
                mk1_origins.insert(*n, o);
            }
        }
    }

    // --- 7. Mismatch hard-gate (exit 1, NO) unless --allow-mismatch ---
    if let Some((reference, derived, expected, slot)) = &mismatch {
        if !args.allow_mismatch {
            writeln!(stderr, "✗ MISMATCH").map_err(ToolkitError::Io)?;
            // The paths are the card's; a key given with --cosigner has no seed.
            if let Some(passphrase) = seed_passphrase.filter(|_| *reference == "cosigner-seed") {
                let note = cause::note(passphrase, &["the seed"], cause::CARD);
                writeln!(stderr, "{note}").map_err(ToolkitError::Io)?;
            }
            return Err(ToolkitError::RestoreMismatch {
                reference,
                derived: derived.clone(),
                expected: expected.clone(),
                slot: *slot,
            });
        }
    }
    let expected_fingerprint_fits =
        check_expected_fingerprint_of_a_keyed_card(args, &cosigners, own_seed, stderr)?;

    // Brian's ruling of 2026-11-26 (`tk-bh1125-r1-m2-no-seed-depth0-render`):
    // a key still without an origin (no seed given for it, or a foreign
    // cosigner) is never printed as a depth-0 `[fp]xpub`, which claims to be the
    // master key of fp. Without a path the user states, refuse; with one, check
    // it against any xpub header given, render it as asserted, and exit 4.
    let unresolved: Vec<usize> = cosigners
        .iter()
        .enumerate()
        .filter(|(_, c)| c.origin.is_empty() && !found_by_seed.contains(&c.idx))
        .map(|(i, _)| i)
        .collect();
    // Review r1 I1: an mk1 card given for such a key (--cosigner @N) records
    // the origin. `mk1_origins` holds only mk1s whose key matched the md1's
    // (review fable I-1, including under --allow-mismatch). A path the user
    // states must equal it, and a fingerprint it records must equal the md1's.
    // The same holds for a path the seed search found.
    let path_mismatch = |message: String| ToolkitError::SlotInputViolation {
        kind: "path-mismatch",
        message,
    };
    let mut from_mk1: Vec<(usize, DerivationPath)> = Vec::new();
    for (ci, c) in cosigners.iter().enumerate() {
        let Some((mk_path, mk_fp)) = mk1_origins.get(&c.idx) else {
            continue;
        };
        if let Some(fp) = mk_fp {
            if *fp != c.fingerprint {
                return Err(path_mismatch(format!(
                    "the mk1 card you gave for md1 cosigner @{} (--cosigner @{}) records \
                     fingerprint {}, but the md1 records {}; refusing.",
                    c.idx,
                    c.idx,
                    fp.to_string().to_lowercase(),
                    c.fingerprint.to_string().to_lowercase()
                )));
            }
        }
        if !c.origin.is_empty() && !found_by_seed.contains(&c.idx) {
            if *mk_path != c.origin {
                return Err(path_mismatch(format!(
                    "the mk1 card for cosigner @{} records {}, but the md1 records {}; refusing.",
                    c.idx,
                    origin_text(mk_path),
                    origin_text(&c.origin)
                )));
            }
            continue;
        }
        if found_by_seed.contains(&c.idx) {
            if *mk_path != c.origin {
                return Err(path_mismatch(format!(
                    "the mk1 card you gave for md1 cosigner @{} (--cosigner @{}) records \
                     {}, but the --from seed's key is at {}; refusing.",
                    c.idx,
                    c.idx,
                    origin_text(mk_path),
                    origin_text(&c.origin)
                )));
            }
            continue;
        }
        // Review fable I-2 / Brian's ruling of 2026-11-26 17:33Z: a key the
        // card proves to be the master key is at m; an mk1 recording a path
        // below it contradicts the card.
        if !mk_path.is_empty() && is_master_key(&c.key, c.fingerprint, network)? {
            return Err(path_mismatch(format!(
                "the mk1 card you gave for md1 cosigner @{} (--cosigner @{}) records \
                 m/{mk_path}, but the key is the master key of {fp} (its own fingerprint is \
                 {fp}), so its origin can only be m; refusing.",
                c.idx,
                c.idx,
                fp = c.fingerprint.to_string().to_lowercase()
            )));
        }
        if let Some((path, source)) = asserted.get(&c.idx) {
            if path != mk_path {
                return Err(path_mismatch(format!(
                    "{source} states {} for md1 cosigner @{}, but the mk1 card you gave \
                     for it (--cosigner @{}) records {}; remove one of them.",
                    origin_text(path),
                    c.idx,
                    c.idx,
                    origin_text(mk_path)
                )));
            }
        }
        from_mk1.push((ci, mk_path.clone()));
    }
    let unresolved: Vec<usize> = unresolved
        .into_iter()
        .filter(|ci| !from_mk1.iter().any(|(m, _)| m == ci))
        .collect();
    // Brian's ruling of 2026-11-26 17:33Z (`tk-bh1125-rf-decision-master-key-auto-m`):
    // a key whose own fingerprint (hash160 of its public key) is the one the
    // card records for it is the master key (a chance match is about 1 in
    // 2^32), so its origin is m without a seed or an assertion. A stated m for
    // it is consistent (review fable N2); a stated path below m is refused by
    // check_asserted_origin.
    let mut masters: Vec<usize> = Vec::new();
    for &ci in &unresolved {
        let c = &cosigners[ci];
        let stated_below_m = asserted.get(&c.idx).is_some_and(|(p, _)| !p.is_empty());
        if !stated_below_m && is_master_key(&c.key, c.fingerprint, network)? {
            masters.push(ci);
        }
    }
    let unresolved: Vec<usize> = unresolved
        .into_iter()
        .filter(|ci| !masters.contains(ci))
        .collect();
    let missing: Vec<u8> = unresolved
        .iter()
        .map(|&ci| cosigners[ci].idx)
        .filter(|i| !asserted.contains_key(i))
        .collect();
    if !missing.is_empty() {
        return Err(missing_origin_refusal(
            &missing,
            cosigners.len() == 1,
            args.from.is_some(),
        ));
    }
    // Check every asserted path before printing any warning, so a refusal
    // is not preceded by a warning about a wallet that is never shown.
    let mut applied = Vec::with_capacity(unresolved.len());
    for &ci in &unresolved {
        let idx = cosigners[ci].idx;
        let (path, source) = asserted[&idx].clone();
        let xpub = xpub_from_account_key(&cosigners[ci].key, network, &path)?;
        let header = supplied_headers.get(&idx).copied();
        check_asserted_origin(
            idx,
            &path,
            source.clone(),
            header,
            &xpub,
            cosigners[ci].fingerprint,
        )?;
        applied.push((ci, path, source, header, xpub));
    }
    // A master key's m is still checked against any xpub header given for it.
    for &ci in &masters {
        let idx = cosigners[ci].idx;
        let source = asserted.get(&idx).map_or_else(
            || "the master-key check (the key's own fingerprint matches the card)".to_string(),
            |(_, s)| s.clone(),
        );
        let master = DerivationPath::master();
        let xpub = xpub_from_account_key(&cosigners[ci].key, network, &master)?;
        check_asserted_origin(
            idx,
            &master,
            source,
            supplied_headers.get(&idx).copied(),
            &xpub,
            cosigners[ci].fingerprint,
        )?;
    }
    for w in &found_warnings {
        writeln!(stderr, "{w}").map_err(ToolkitError::Io)?;
    }
    for (ci, path) in &from_mk1 {
        let idx = cosigners[*ci].idx;
        writeln!(
            stderr,
            "NOTE: md1 cosigner @{idx}'s origin m/{path} is read from the mk1 card you gave for \
             it (--cosigner @{idx}); the md1 carries none, and the mk1's key is the md1's key."
        )
        .map_err(ToolkitError::Io)?;
        let xpub = xpub_from_account_key(&cosigners[*ci].key, network, path)?;
        cosigners[*ci].origin = path.clone();
        cosigners[*ci].origin_source = "mk1";
        slots[*ci].path = path.clone();
        slots[*ci].xpub = xpub;
        set_origin_on_descriptor(&mut d, *ci, path);
    }
    for &ci in &masters {
        let idx = cosigners[ci].idx;
        writeln!(
            stderr,
            "{}",
            master_origin_warning(idx, cosigners[ci].fingerprint)
        )
        .map_err(ToolkitError::Io)?;
        let master = DerivationPath::master();
        cosigners[ci].origin = master.clone();
        cosigners[ci].origin_source = "master";
        slots[ci].path = master.clone();
        slots[ci].xpub = xpub_from_account_key(&cosigners[ci].key, network, &master)?;
        set_origin_on_descriptor(&mut d, ci, &master);
    }
    for (ci, path, source, header, xpub) in applied {
        let idx = cosigners[ci].idx;
        writeln!(
            stderr,
            "{}",
            asserted_origin_warning(idx, &path, source, header)
        )
        .map_err(ToolkitError::Io)?;
        cosigners[ci].origin = path.clone();
        cosigners[ci].origin_source = "asserted";
        slots[ci].path = path.clone();
        slots[ci].xpub = xpub;
        set_origin_on_descriptor(&mut d, ci, &path);
    }
    let any_asserted = !unresolved.is_empty();
    // These edits only affect origin metadata. Rebuild once after every source is
    // resolved and apply the display guard to the final text before export.
    if any_asserted || !from_mk1.is_empty() || !masters.is_empty() || !found_by_seed.is_empty() {
        descriptor = build_desc(&slots, &d)?;
        checked_md1_descriptor(&descriptor)?;
    }
    for c in cosigners.iter_mut() {
        if found_by_seed.contains(&c.idx) {
            c.origin_source = "seed-search";
        }
    }

    // Annotate per-cosigner notes — C1: ONLY positions in `verified_positions`
    // (own seed + each passing `--cosigner @N`) are labeled verified; every other
    // position is "from md1 (not independently verified)" even when SOME other
    // position WAS cross-checked. Never present an unchecked key as verified.
    // Review r1 I2: a key check never vouches for an asserted origin, and an
    // asserted origin is never "from md1".
    for c in cosigners.iter_mut() {
        let key_checked = verified_positions.contains(&c.idx);
        c.note = match c.origin_source {
            "asserted" if key_checked => {
                "key cross-checked; origin asserted by you, not on the card".to_string()
            }
            "asserted" => "origin asserted by you, not on the card; key not independently verified"
                .to_string(),
            "mk1" => "cross-checked; origin from its mk1 card".to_string(),
            "master" if key_checked => {
                "cross-checked; origin m: the key is the master key of its fingerprint".to_string()
            }
            "master" => "origin m: the key is the master key of its fingerprint, if the \
                         card's fingerprint is genuine; key not independently verified"
                .to_string(),
            _ if Some(c.idx) == own_pos => "← your seed (verified)".to_string(),
            _ if path_unchecked.contains(&c.idx) => {
                "key matches the card; its header states no path, so the path is the card's word"
                    .to_string()
            }
            _ if key_checked => "cross-checked".to_string(),
            _ => "from md1 (not independently verified)".to_string(),
        };
    }

    // Overall status: "verified" ONLY when EVERY cosigner position was validated;
    // "partial" when some (but not all) were; else "unverified" / "overridden".
    let all_verified = cosigners
        .iter()
        .all(|c| verified_positions.contains(&c.idx));
    // Review r1 I2: an asserted origin (exit 4) is never "verified".
    let verification_status = if mismatch.is_some() || !expected_fingerprint_fits {
        "overridden"
    } else if !has_reference || any_asserted {
        "unverified"
    } else if all_verified {
        "verified"
    } else {
        "partial"
    };

    // Build the importable payload when `--format` is set (v0.45.0). Computed
    // AFTER the step-7 mismatch hard-gate, so a non-overridden MISMATCH exits 4
    // before any payload is emitted (with `--allow-mismatch` the payload is the
    // md1's authoritative wallet + the overridden banner, mirroring single-sig).
    let import_payload: Option<String> = match args.format {
        Some(f) => Some(build_multisig_import_payload(
            stderr,
            f,
            template_opt,
            &slots,
            k_opt,
            &descriptor,
            network,
            account_of_every_key(&slots),
            tap_internal_key,
        )?),
        None => None,
    };

    // Labels (R0-r1 I4): a general policy is NOT "k-of-n multisig" (and for a
    // decay vault `extract_multisig_threshold` returns only the FIRST k, so the
    // top-level threshold is misleading). All four label sites switch on the arm.
    let n_cosigners = cosigners.len();
    // Top-level `threshold` is the WALLET's k-of-n threshold — meaningful only
    // for a plain multisig. A general policy has no single threshold (a decay
    // vault has several; `k_opt` would report only the first), so it is null.
    //
    // Seam (architect-tk-restore-label-1130): the value is
    // `bundle::plain_multisig_threshold`'s, gated by `template_opt`. It is None
    // for a taproot card whose internal key is a cosigner (that key spends
    // alone by key path), so such a card is labeled a general policy.
    let threshold_field: Option<u8> =
        template_opt.and(crate::cmd::bundle::plain_multisig_threshold(&d.tree));
    let (header_label, wallet_type_label): (String, String) = match threshold_field {
        Some(k) => (
            format!("{k}-of-{n_cosigners} multisig restore"),
            format!("{k}-of-{n_cosigners} multisig"),
        ),
        _ => {
            let noun = if n_cosigners == 1 {
                "cosigner"
            } else {
                "cosigners"
            };
            (
                format!("miniscript policy restore ({n_cosigners} {noun})"),
                "miniscript-policy".to_string(),
            )
        }
    };

    // Key-path note (architect-tk-restore-label-1130): a taproot card whose
    // internal key is a cosigner can be spent alone by that key. Printed right
    // after the header (text stdout, or stderr with `--format` or `--json`).
    let key_path_note: Option<String> = match tap_internal_key {
        Some(TaprootInternalKey::Cosigner(ik)) => Some(format!(
            "note: cosigner @{ik} is the internal key: it can spend alone by key path (general policy, not k-of-n)."
        )),
        _ => None,
    };

    // --- 8. Compose stdout content (payload | json | text) + route to --out ---
    let stdout_content: String = if args.json {
        let cos: Vec<_> = cosigners
            .iter()
            .map(|c| {
                json!({
                    "position": c.idx,
                    "fingerprint": c.fingerprint.to_string().to_lowercase(),
                    "origin": c.origin.to_string(),
                    "origin_source": c.origin_source,
                    "note": c.note,
                })
            })
            .collect();
        let mut verification = json!({ "status": verification_status });
        if let Some((reference, derived, expected, slot)) = &mismatch {
            verification["reference"] = json!(reference);
            verification["derived"] = json!(derived);
            verification["expected"] = json!(expected);
            verification["slot"] = json!(slot);
        }
        let mut envelope = json!({
            "mode": "multisig",
            "network": network.human_name(),
            "threshold": threshold_field,
            "cosigners": cosigners.len(),
            "verification": verification,
            "wallets": [json!({
                "wallet_type": wallet_type_label,
                "descriptor": descriptor,
                "first_addresses": first_recv,
                "cosigner_keys": cos,
            })],
        });
        if let Some(payload) = &import_payload {
            envelope["import_payload"] = json!(payload);
        }
        format!(
            "{}\n",
            serde_json::to_string(&envelope)
                .map_err(|e| internal(format!("json serialization: {e}")))?
        )
    } else if let Some(payload) = &import_payload {
        // `--format` without `--json`: the payload alone is stdout so it pipes
        // cleanly into wallet software; the verification doc goes to stderr below.
        format!("{payload}\n")
    } else {
        let mut s = String::new();
        s.push_str(&format!("{header_label}\n"));
        if let Some(n) = &key_path_note {
            s.push_str(&format!("{n}\n"));
        }
        s.push_str(
            "CONFIRM: before importing, compare the rule, every cosigner's whole key and the first \
             address with your records; a fingerprint proves no key.\n",
        );
        s.push_str(&format!("  descriptor: {descriptor}\n"));
        for addr in &first_recv {
            s.push_str(&format!("  first recv: {addr}\n"));
        }
        for c in &cosigners {
            s.push_str(&format!(
                "  cosigner @{}: {} [{}]  {}\n",
                c.idx,
                c.fingerprint.to_string().to_lowercase(),
                cosigner_origin_text(&c.origin),
                c.note
            ));
        }
        s
    };

    write_document(&args.output, &stdout_content, stdout)?;
    if let (true, Some(n)) = (args.json, &key_path_note) {
        writeln!(stderr, "{n}").map_err(ToolkitError::Io)?;
    }

    // When `--format` is set (and not `--json`), the human verification doc is
    // NOT the stdout content — surface it on stderr so the operator can confirm
    // each cosigner fingerprint while the payload pipes onward (mirror single-sig).
    if import_payload.is_some() && !args.json {
        writeln!(stderr, "{header_label}").map_err(ToolkitError::Io)?;
        if let Some(n) = &key_path_note {
            writeln!(stderr, "{n}").map_err(ToolkitError::Io)?;
        }
        writeln!(
            stderr,
            "CONFIRM: before importing the payload above, compare the rule, every cosigner's whole \
             key and the first address with your records; a fingerprint proves no key."
        )
        .map_err(ToolkitError::Io)?;
        writeln!(stderr, "  descriptor: {descriptor}").map_err(ToolkitError::Io)?;
        for addr in &first_recv {
            writeln!(stderr, "  first recv: {addr}").map_err(ToolkitError::Io)?;
        }
        for c in &cosigners {
            writeln!(
                stderr,
                "  cosigner @{}: {} [{}]  {}",
                c.idx,
                c.fingerprint.to_string().to_lowercase(),
                cosigner_origin_text(&c.origin),
                c.note
            )
            .map_err(ToolkitError::Io)?;
        }
    }

    // --- 9. Verification banners (stderr) ---
    // The wallet that a key card given with --cosigner names, once its key is the
    // md1's: the md1 holds every key, so the tie decides nothing (V7).
    let mut key_cards: Vec<NamedCard> = parsed_cosigners
        .iter()
        .filter(|(n, p)| {
            cosigners
                .iter()
                .any(|c| c.idx == **n && c.key.key == p.key65)
        })
        .filter_map(|(_, p)| p.card.clone())
        .collect();
    wallet_tie::number_shared_ids(&mut key_cards.iter_mut().collect::<Vec<_>>());
    let beside = wallet_tie::beside_keyed_policy(
        &d,
        &key_cards.iter().collect::<Vec<_>>(),
        mismatch.is_none(),
    )?;
    for line in &beside {
        writeln!(stderr, "{line}").map_err(ToolkitError::Io)?;
    }
    if beside.iter().any(|line| line.starts_with("warning: ")) {
        // `--format` without `--json` has the addresses on stderr, wherever the payload goes.
        let shown = match import_payload.is_some() && !args.json {
            true => args.count,
            false => addresses_on_stdout(args),
        };
        emit_addresses_not_shown(&descriptor, shown, network, stderr)?;
    }
    // Review r1 I2: no export format has a field that marks an origin as
    // asserted (renaming the wallet would break name limits and matching), so
    // say it here.
    if any_asserted && import_payload.is_some() {
        let which: Vec<String> = cosigners
            .iter()
            .filter(|c| c.origin_source == "asserted")
            .map(|c| format!("@{} {}", c.idx, origin_text(&c.origin)))
            .collect();
        writeln!(
            stderr,
            "WARNING: the exported wallet file carries an origin path asserted by you, not on \
             the card ({}), and nothing in the file marks it; check it before importing.",
            which.join(", ")
        )
        .map_err(ToolkitError::Io)?;
    }
    if let Some(("cosigner-path", said, expected, _)) = &mismatch {
        writeln!(
            stderr,
            "✗ MISMATCH (overridden): {said}, but the descriptor above has {expected}. The key is \
             the same; one of the two paths is wrong. Correct it before a signer uses this file"
        )
        .map_err(ToolkitError::Io)?;
    } else if mismatch.is_some() {
        writeln!(
            stderr,
            "✗ MISMATCH (overridden): a supplied cross-check key does NOT match the md1 wallet; \
             the descriptor above is the md1's wallet, NOT what your --from/--cosigner asserted"
        )
        .map_err(ToolkitError::Io)?;
    } else if any_asserted {
        // Review fable M-2/M-3: the same word as `--json`'s status, and the
        // line that says this exit 4 (wallet shown) is not a refused mismatch
        // (exit 1).
        let which: Vec<String> = cosigners
            .iter()
            .filter(|c| c.origin_source == "asserted")
            .map(|c| format!("@{} {}", c.idx, origin_text(&c.origin)))
            .collect();
        let unchecked: Vec<String> = cosigners
            .iter()
            .filter(|c| !verified_positions.contains(&c.idx))
            .map(|c| format!("@{}", c.idx))
            .collect();
        let unchecked_note = if unchecked.is_empty() {
            String::new()
        } else {
            format!(
                " (keys {} were NOT independently verified)",
                unchecked.join(", ")
            )
        };
        writeln!(
            stderr,
            "UNVERIFIED: an origin path is asserted by you, not on the card ({}); exit 4 here \
             means verify before trusting, not a mismatch. Cross-checked {}/{} keys{}; check \
             each asserted path and whole key against your records before importing",
            which.join(", "),
            verified_positions.len(),
            cosigners.len(),
            unchecked_note
        )
        .map_err(ToolkitError::Io)?;
    } else if !has_reference {
        writeln!(
            stderr,
            "UNVERIFIED: no --from/--cosigner cross-check supplied. {STATED_FINGERPRINT}"
        )
        .map_err(ToolkitError::Io)?;
    } else if !all_verified {
        // C1: some cosigners were cross-checked, others were not. Name the
        // unverified positions so the user does not over-trust the document.
        let unverified: Vec<String> = cosigners
            .iter()
            .filter(|c| !verified_positions.contains(&c.idx))
            .map(|c| format!("@{}", c.idx))
            .collect();
        writeln!(
            stderr,
            "PARTIAL: cross-checked {}/{} cosigners; positions {} were NOT independently \
             verified. {STATED_FINGERPRINT}",
            verified_positions.len(),
            cosigners.len(),
            unverified.join(", ")
        )
        .map_err(ToolkitError::Io)?;
    }

    // Cycle Y — LOUD funds-safety warning for a CUSTOM use-site on a
    // tr(NUMS,multi_a) card. This shape RESTORES FAITHFULLY (#26, admitted at the
    // restorable-taproot-override arm above) but has no known wallet precedent, so
    // a misconfigured user risks PERMANENT LOSS OF FUNDS. Proceed-and-warn (NOT
    // refuse): the reconstruction above is unchanged; `Ok(0)` below. Single-sourced
    // via `custom_use_site_nums_taproot_card`, so engrave and restore cannot drift.
    let fs = crate::unrestorable_advisory::funds_safety_advisories(&d);
    crate::unrestorable_advisory::emit_funds_safety_advisories(&fs, stderr);

    crate::secret_advisory::emit_output_class_advisory(
        crate::secret_advisory::OutputClass::WatchOnly,
        stderr,
    );

    // Exit 4: an origin the user asserted is shown, but nothing verified it.
    Ok(if any_asserted {
        crate::exit_code::UNVERIFIED
    } else {
        0
    })
}

/// Resolve a seed `--from` node + value to (entropy, derive-language), mirroring
/// the single-sig `run` block (ms1 wire-language wins; entropy/seedqr/phrase).
pub(crate) fn resolve_seed_entropy(
    node: &NodeType,
    from_value: &str,
    language: Option<CliLanguage>,
) -> Result<(zeroize::Zeroizing<Vec<u8>>, bip39::Language), ToolkitError> {
    Ok(match node {
        NodeType::Ms1 => {
            let res = crate::slot_ms1::resolve_ms1_slot(from_value, language, 0)?;
            (res.entropy, res.derive_language)
        }
        NodeType::Phrase => {
            let lang = language.unwrap_or_default();
            let entropy = crate::derive_slot::entropy_in_language(
                &Mnemonic::parse_in(lang.into(), from_value).map_err(ToolkitError::Bip39)?,
                lang.into(),
            );
            (entropy, lang.into())
        }
        NodeType::Seedqr => {
            let lang = language.unwrap_or_default();
            let phrase = mnemonic_toolkit::seedqr::decode(from_value)
                .map_err(|e| crate::cmd::seedqr::map_seedqr_error(e, "restore"))?;
            let entropy = crate::derive_slot::entropy_in_language(
                &Mnemonic::parse_in(lang.into(), &phrase).map_err(ToolkitError::Bip39)?,
                lang.into(),
            );
            (entropy, lang.into())
        }
        NodeType::Entropy => {
            let entropy = zeroize::Zeroizing::new(
                hex::decode(from_value.trim())
                    .map_err(|e| bad(format!("--from entropy= hex-decode: {e}")))?,
            );
            (entropy, bip39::Language::English)
        }
        _ => unreachable!("seed-node guard restricts to ms1/phrase/seedqr/entropy"),
    })
}

#[cfg(test)]
mod restored_display_tests {
    #[test]
    fn mixed_tree_is_not_the_unsorted_only_sparrow_case() {
        use md_codec::{
            tree::{Body, Node},
            Tag,
        };
        let multi = |tag, i| Node {
            tag,
            body: Body::MultiKeys {
                k: 1,
                indices: vec![i],
            },
        };
        let tree = |tag| Node {
            tag: Tag::Wsh,
            body: Body::Children(vec![Node {
                tag: Tag::OrI,
                body: Body::Children(vec![multi(Tag::Multi, 0), multi(tag, 1)]),
            }]),
        };
        assert!(unsorted_multi_tree(&tree(Tag::Multi)));
        assert!(!unsorted_multi_tree(&tree(Tag::SortedMulti)));
    }

    use super::*;
    #[test]
    fn reject_empty_origin_steps() {
        for path in ["m//", "m/84h/0h/0h/"] {
            let msg = parse_origin_text(path).unwrap_err();
            assert!(msg.contains("give each step as a number"), "{msg}");
        }
    }

    #[test]
    fn md1_rebuilt_descriptor_requires_a_stable_display() {
        let key = "0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
        let body = format!("wsh(multi(1,[aabbccdd/48'/1'/0'/2']{key}))");
        let printed = MsDescriptor::<DescriptorPublicKey>::from_str(&body)
            .unwrap()
            .to_string();
        assert!(checked_md1_descriptor(&printed).is_ok());
        // Omitting the checksum leaves a parseable but noncanonical display.
        assert!(matches!(
            checked_md1_descriptor(&body),
            Err(ToolkitError::Internal(message)) if message.contains("the reconstructed descriptor does not survive a parse→print round-trip")
        ));
    }
}

#[cfg(test)]
mod taproot_override_predicate_tests {
    //! P2.1 truth table for `restorable_taproot_override_card` — the SINGLE
    //! shared predicate that partitions every `taproot_override_card(d)` into
    //! {reroute→faithful} vs {loud-refuse+advisory}. Each `Descriptor` is built
    //! from a REAL md1 card (generated offline via `mnemonic bundle` over the
    //! fixed C0/C1/C2 phrases) and reassembled through `md_codec::chunk` — the
    //! identical wire path `restore --md1` walks — so the predicate sees exactly
    //! the on-the-wire tree/TLV shape, not a hand-forged `Descriptor` literal.
    use super::*;

    fn desc(cards: &[&str]) -> md_codec::Descriptor {
        md_codec::chunk::reassemble(cards).expect("reassemble md1 cards")
    }

    // `tr(NUMS,multi_a(2,@0/<0;1>/*,@1/<2;3>/*))` — divergent override, NUMS
    // internal, plain MultiA leaf, non-hardened → RESTORABLE (the unlock).
    const NUMS_MULTI_A_OVERRIDE: &[&str] = &[
        "md1pudq9pqqypfdsssj5qqcrfqy9qtfs9pvz7z883w6ptwrg3hcnt3fqqqqqqpwaqh2flc96mwny4j",
        "md1pudq9pq8ru59s2su80aw2q4wgdpapgfl4pkhsdyytkwl5z8lphut2hvvpp5wl4kqyzsq95r7tqf",
        "md1pudq9pqtalwd7s7d5e8l2xm3y3xzfmadfj6e20ur0anz7jwkzae8efsqqqqqznewsyn864za2n0",
        "md1pudq9pqwv58da6c23hjuw4ypg96ztz75f8wrrussm59fetnh6s7yxw3wtcr89cvxphq4w8esq92",
        "md1pudq9pqjq6k5jt8ymyydynzrv4kudj9m56mcqpxckrlzeq339uepg0p7qq6gd40a4y5weke",
    ];
    // Same shape but `sortedmulti_a` leaf — md-codec cannot render it back as a
    // non-root tap leaf (umbrella gap) → NOT restorable.
    const NUMS_SORTEDMULTI_A_OVERRIDE: &[&str] = &[
        "md1pu3zepqqypfdsssj5qqcrfyy9qtfs9pvz7z883w6ptwrg3hcnt3fqqqqqqpwaq8qjvmhjuh7yyu",
        "md1pu3zepq8ru59s2su80aw2q4wgdpapgfl4pkhsdyytkwl5z8lphut2hvvpp5wl4ngxgce5r0r9rt",
        "md1pu3zepqtalwd7s7d5e8l2xm3y3xzfmadfj6e20ur0anz7jwkzae8efsqqqqqznuxjwm7tzwqysd",
        "md1pu3zepqwv58da6c23hjuw4ypg96ztz75f8wrrussm59fetnh6s7yxw3wtcr89cfwragvls4dwxg",
        "md1pu3zepqjq6k5jt8ymyydynzrv4kudj9m56mcqpxckrlzeq339uepg0p7qqwwkwugurnakxf",
    ];
    // `tr(@0,multi_a(2,@1/<0;1>/*,@2/<2;3>/*))` — real (non-NUMS) trunk key (D7
    // out of scope) → NOT restorable.
    const NON_NUMS_MULTI_A_OVERRIDE: &[&str] = &[
        "md1pmsyd3sqyzfdsssjspzgppvq6wcqp4q2zc97v883w6pfhp5gmuv2ry2qrrtelqqqrkqw5ge3fj4ft",
        "md1pmsyd3syqqqqhwsv0jskp2rsal4egz4ep5859p875x67p5s3wem7sgluxl3d2a3sx34q9ycyg2lhh",
        "md1pmsyd3sgyx3m7halwd7s7d5e8l2xm3y3xzfmadfj6e20ur0anz7jwkzae8efgqqqxuntpqh4ypqu0",
        "md1pmsyd3svqqpfejsahhtp2x7t365s9qhgfvt63yacv0jzrws489wwl2rcse69e0qvu27lhesut5zs0",
        "md1pmsyd3ssuhzq6k5jt8ymyydynzrv4kudj9m56mcqpxckrlzeq339uepg0plqqqqqex7ds8xn8zdfp",
        "md1pmsyd3s5qqgjshlaruhytwx696ej6trer6486ajnxplvwf3eqy7pewnjclmrwq6se6h5ja7rxr772",
        "md1pmsyd3se09hdq9zxg25mzsetnyhhc2j7yvnr37vchl8xc05vf2pnnz46fgquyplc66tdpe8y",
    ];
    // `tr(NUMS,multi_a(2,@0/<0;1>/*,@1/<2;3>/*h))` — hardened alt in @1's
    // override; watch-only cannot derive it → NOT restorable.
    const NUMS_MULTI_A_HARDENED_OVERRIDE: &[&str] = &[
        "md1p3rcmpqqypfdsssj5qqcrfqy9qtfs9pwz7z883w6ptwrg3hcnt3fqqqqqqpwaq3gqd3w9y485m2",
        "md1p3rcmpq8ru59s2su80aw2q4wgdpapgfl4pkhsdyytkwl5z8lphut2hvvpp5wl4p5njkhznp87jg",
        "md1p3rcmpqtalwd7s7d5e8l2xm3y3xzfmadfj6e20ur0anz7jwkzae8efsqqqqqznw6854sajqylpw",
        "md1p3rcmpqwv58da6c23hjuw4ypg96ztz75f8wrrussm59fetnh6s7yxw3wtcr89cmjk8xzfqmf4ht",
        "md1p3rcmpqjq6k5jt8ymyydynzrv4kudj9m56mcqpxckrlzeq339uepg0p7qqlu0f2nw65zxt2",
    ];
    // `tr(NUMS,multi_a(2,@0,@1))` — NUMS plain MultiA but NO use-site override
    // → `taproot_override_card` false → predicate false (not the override leg).
    const NUMS_MULTI_A_NO_OVERRIDE: &[&str] = &[
        "md1pmmch3qqypfdsssjsp5szzshs3eutks2ms6yd7y6u2gqqqqqqthgx8egtq4pc78y0232hrqtzn",
        "md1pmmch3qy80aw2q4wgdpapgfl4pkhsdyytkwl5z8lphut2hvvpp5wl4l0mn05qfayy3grjm75zz",
        "md1pmmch3qteknylagmwyjycf8044xtt9flsdlkvt6f6cthyl9xqqqqqq2wv58dckt0827sl3kjxf",
        "md1pmmch3qwav9gmew82jq5zap9302ynhp37ggd6z5u4emag0zr8gh9upnjugr2ca20mgttuwg3tx",
        "md1pmmch3q3fykwfkgg6fxyxetdcmythf4hsqzd3v879jprztejzs7ruqytzg2fxw63hej",
    ];

    #[test]
    fn restorable_nums_multi_a_override_is_true() {
        let d = desc(NUMS_MULTI_A_OVERRIDE);
        // Sanity: the shape IS a taproot override card (the blanket #25 set).
        assert!(taproot_override_card(&d), "must be a taproot override card");
        assert!(
            restorable_taproot_override_card(&d),
            "non-hardened tr(NUMS,multi_a) override is the restorable subset"
        );
    }

    #[test]
    fn sortedmulti_a_override_is_not_restorable() {
        let d = desc(NUMS_SORTEDMULTI_A_OVERRIDE);
        assert!(taproot_override_card(&d), "must be a taproot override card");
        assert!(
            !restorable_taproot_override_card(&d),
            "sortedmulti_a leaf has no md-codec renderer — must NOT be admitted"
        );
    }

    #[test]
    fn non_nums_trunk_override_is_not_restorable() {
        let d = desc(NON_NUMS_MULTI_A_OVERRIDE);
        assert!(taproot_override_card(&d), "must be a taproot override card");
        assert!(
            !restorable_taproot_override_card(&d),
            "non-NUMS real-trunk internal key is D7 out of scope — must NOT be admitted"
        );
    }

    #[test]
    fn hardened_override_is_not_restorable() {
        let d = desc(NUMS_MULTI_A_HARDENED_OVERRIDE);
        assert!(taproot_override_card(&d), "must be a taproot override card");
        assert!(
            md_codec::to_miniscript::has_hardened_use_site(&d),
            "fixture must actually carry a hardened use-site"
        );
        assert!(
            !restorable_taproot_override_card(&d),
            "a hardened use-site override is unrestorable for watch-only — must NOT be admitted"
        );
    }

    #[test]
    fn non_override_taproot_is_not_restorable() {
        let d = desc(NUMS_MULTI_A_NO_OVERRIDE);
        assert!(
            !taproot_override_card(&d),
            "no use-site overrides → not a taproot override card at all"
        );
        assert!(
            !restorable_taproot_override_card(&d),
            "the predicate is gated on taproot_override_card → false when there is no override"
        );
    }
}

#[cfg(test)]
mod progress_render_tests {
    use super::human_duration;
    use std::time::Duration;

    #[test]
    fn human_duration_reads_like_a_clock() {
        // `Duration`'s Debug renders `5461.0908s`, which is not an answer to
        // "how long?". These are the exact strings an operator sees in the
        // estimate line and in every progress tick, so pin them.
        assert_eq!(human_duration(Duration::from_millis(12)), "12ms");
        assert_eq!(human_duration(Duration::from_millis(1500)), "1.5s");
        assert_eq!(human_duration(Duration::from_secs(59)), "59.0s");
        assert_eq!(human_duration(Duration::from_secs(60)), "1m 0s");
        assert_eq!(human_duration(Duration::from_secs(3599)), "59m 59s");
        assert_eq!(human_duration(Duration::from_secs(3600)), "1h 0m");
        assert_eq!(human_duration(Duration::from_secs(10_440)), "2h 54m");
        assert_eq!(human_duration(Duration::from_secs(86_400)), "1d 0h");
        assert_eq!(human_duration(Duration::from_secs(200_000)), "2d 7h");
    }

    #[test]
    fn human_duration_changes_unit_at_each_boundary() {
        // NOT a monotonicity test on adjacent seconds: at minute granularity
        // 3600s and 3601s SHOULD render identically ("1h 0m"), and asserting
        // otherwise tests the wrong property (the first draft of this test did,
        // and failed for being wrong rather than finding anything).
        //
        // What actually matters: the unit escalates at each boundary, so an
        // operator can tell 90 minutes from 90 seconds at a glance.
        assert!(human_duration(Duration::from_millis(999)).ends_with("ms"));
        assert!(human_duration(Duration::from_secs(1)).ends_with('s'));
        assert!(human_duration(Duration::from_secs(60)).contains('m'));
        assert!(human_duration(Duration::from_secs(3600)).contains('h'));
        assert!(human_duration(Duration::from_secs(86_400)).contains('d'));
        // And one granularity step apart must be distinguishable.
        for (a, b) in [(60u64, 120u64), (3600, 7200), (86_400, 172_800)] {
            assert_ne!(
                human_duration(Duration::from_secs(a)),
                human_duration(Duration::from_secs(b)),
                "{a}s and {b}s must not render identically"
            );
        }
    }
}

/// SPEC §3.8 — the mandatory, un-suppressible warning for a lone match found by
/// a prefix BELOW the uniqueness threshold.
///
/// Flattened to ONE line for the `--json` `warning` field so a consumer can
/// compare it exactly; the terminal rendering adds the `! ` gutter and line
/// breaks. Without pinning the JSON form, one build emits the gutter block
/// verbatim inside the string and another flattens it, and `.warning` greps
/// differ across builds.
pub(crate) fn uniqueness_warning_line(prefix_bytes: usize, required_bytes: usize) -> String {
    format!(
        "UNIQUENESS NOT PROVEN — the supplied --expect-wallet-id is {prefix_bytes} bytes; this \
         search space needs {required_bytes} to rule out a coincidental match. Exactly one \
         assignment matched and it is reported here, but a match this short can be spurious when \
         the true wallet is NOT among the keys you supplied. Before receiving to this wallet, \
         confirm the first address against a source you already trust, or re-run with \
         --search-address INSTEAD of --expect-wallet-id."
    )
}

/// The terminal rendering of [`uniqueness_warning_line`]: the same facts with a
/// `! ` gutter, so it cannot be mistaken for ordinary output.
pub(crate) fn uniqueness_warning_block(prefix_bytes: usize, required_bytes: usize) -> String {
    let mut out = String::new();
    for line in [
        format!("UNIQUENESS NOT PROVEN — the supplied --expect-wallet-id is {prefix_bytes} bytes;"),
        format!("this search space needs {required_bytes} to rule out a coincidental match."),
        "Exactly one assignment matched, and it is reported below, but a match this".to_string(),
        "short CAN be spurious when the true wallet is NOT among the keys you supplied."
            .to_string(),
        "Before receiving to this wallet, confirm the first address below against a".to_string(),
        "source you already trust, or re-run with --search-address INSTEAD.".to_string(),
    ] {
        out.push_str("! ");
        out.push_str(&line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod candidate_list_envelope_tests {
    use super::{candidate_list_envelope, CandidateList, CandidateRow, LIST_CAP};
    use crate::network::CliNetwork;

    fn row(id: &str) -> CandidateRow {
        CandidateRow {
            wallet_policy_id: id.into(),
            assignment: vec![(0, "b8688df1".into()), (1, "28645006".into())],
            first_address: "bc1qexample".into(),
        }
    }

    fn list(rows: usize, match_count: usize, truncated: bool) -> CandidateList {
        CandidateList {
            rows: (0..rows).map(|i| row(&format!("{i:032x}"))).collect(),
            match_count,
            truncated,
            prefix_hex: "e1cc".into(),
            prefix_bytes: 2,
            required_bytes: 5,
            realized_space: 6,
            realized_space_kind: "n_factorial",
            order_independent: false,
        }
    }

    #[test]
    fn a_candidate_is_not_importable() {
        // SPEC §6 vector 8. The executable form of §4's "the list reconstructs
        // nothing": no descriptor anywhere, and NO `wallets` key — reusing
        // `wallets` would make `.wallets[0].descriptor` silently become
        // candidate #1 for every script already reading it.
        let j = candidate_list_envelope(&list(3, 3, false), CliNetwork::Mainnet);
        assert!(
            j.get("wallets").is_none(),
            "`wallets` must be ABSENT when candidates are present: {j}"
        );
        let cands = j["candidates"].as_array().expect("candidates array");
        assert_eq!(cands.len(), 3);
        for c in cands {
            assert!(
                c.get("descriptor").is_none(),
                "a candidate must carry NO descriptor: {c}"
            );
        }
        // The whole serialized envelope must not contain a descriptor anywhere.
        assert!(
            !serde_json::to_string(&j).unwrap().contains("descriptor"),
            "no descriptor may appear anywhere in a listing envelope"
        );
    }

    #[test]
    fn truncation_is_visible_and_reports_the_true_total() {
        // SPEC §6 vector 9. A consumer that cannot tell truncation from
        // completeness concludes "not among my keys" for a wallet that was #65
        // — a wrong answer delivered as a complete one.
        let j = candidate_list_envelope(&list(LIST_CAP, 500, true), CliNetwork::Mainnet);
        assert_eq!(j["truncated"], serde_json::json!(true));
        assert_eq!(
            j["match_count"],
            serde_json::json!(500),
            "match_count must be the TRUE total, not the truncated row count"
        );
        assert_eq!(j["candidates"].as_array().unwrap().len(), LIST_CAP);
    }

    #[test]
    fn an_untruncated_listing_says_so() {
        let j = candidate_list_envelope(&list(3, 3, false), CliNetwork::Mainnet);
        assert_eq!(j["truncated"], serde_json::json!(false));
        assert_eq!(j["match_count"], serde_json::json!(3));
    }

    #[test]
    fn realized_space_survives_as_an_exact_string() {
        // u128 does not round-trip through a JSON number; a silently-truncated
        // space size would misstate the very figure the prefix sizing rests on.
        let mut l = list(1, 1, false);
        l.realized_space = 66_902_793_897_139_200;
        let j = candidate_list_envelope(&l, CliNetwork::Mainnet);
        assert_eq!(j["realized_space"], serde_json::json!("66902793897139200"));
    }
}

/// Keep restore and export warnings on stderr and out of importable payloads.
fn emit_restore_payload(
    stderr: &mut impl Write,
    inputs: &EmitInputs,
    format: CliExportFormat,
) -> Result<String, ToolkitError> {
    let payload = crate::cmd::export_wallet::emit_payload(inputs, format)?;
    if format != CliExportFormat::ColdcardEdge {
        for line in wallet_export::origin_warnings(inputs, wallet_export::OriginArm::Descriptor) {
            writeln!(stderr, "{line}").map_err(ToolkitError::Io)?;
        }
    }
    Ok(payload)
}

#[test]
fn unassigned_cosigner_cannot_stand_in_for_the_owners_fingerprint() {
    let key = |fingerprint, is_own| CandidateKey {
        key: md_codec::AccountKey::with_unknown_parent([0; 65]),
        fingerprint,
        origin: DerivationPath::default(),
        header: None,
        is_own,
        card: None,
    };
    let a = Fingerprint::from([1; 4]);
    let b = Fingerprint::from([2; 4]);
    let own = [key(a, true)];
    let other = [key(b, false)];
    let check =
        |f| card_fingerprint_mismatch(&[Some(f), Some(b)], None, &own, &Default::default(), &other);
    assert!(check(a).is_none());
    let (slot, wanted, got, why) = check(b).expect("only the cosigner fits both slots");
    assert_eq!((slot, wanted, got), (0, b, a));
    assert!(why.contains("this seed gives 01010101"));
}
