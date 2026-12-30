//! `mnemonic addresses` — batch watch-only address derivation.
//!
//! Lists a wallet's receive/change addresses from an account xpub (direct) or a
//! seed source (phrase/entropy/seedqr → `--address-type`-implied account xpub).
//! Read-only public derivation: no private keys reach stdout, no signing.

use std::io::{Read, Write};
use std::str::FromStr;

use bip39::Mnemonic;
use bitcoin::bip32::{ChildNumber, DerivationPath, Xpriv, Xpub};
use bitcoin::secp256k1::Secp256k1;
use clap::Args;
use serde_json::json;

use crate::address_render::render_address_from_xpub;
use crate::cmd::convert::read_stdin_to_string;
use crate::cmd::convert::{parse_from_input, parse_script_type_arg, NodeType, ScriptType};
use crate::derive_slot::derive_bip32_from_entropy;
use crate::error::{BitcoinErrorKind, ToolkitError};
use crate::language::CliLanguage;
use crate::network::CliNetwork;
use crate::template::CliTemplate;

/// `mnemonic addresses` arguments.
#[derive(Args, Debug)]
pub struct AddressesArgs {
    /// Source: `xpub=<v>` | `phrase=<v>` | `entropy=<hex>` | `seedqr=<digits>`.
    /// Secret values support `@env:VAR` and `-` (stdin).
    #[arg(long)]
    pub from: String,

    /// Address type (required): p2pkh | p2sh-p2wpkh | p2wpkh | p2tr. For seed
    /// sources it also selects the BIP-44/49/84/86 account path.
    #[arg(long, value_parser = parse_script_type_arg)]
    pub address_type: ScriptType,

    /// Account index (seed sources only). Default 0.
    #[arg(long, default_value_t = 0, value_parser = crate::parse::parse_account_arg)]
    pub account: u32,

    /// Number of addresses per chain, from index 0 (default 10). Conflicts with `--range`.
    #[arg(long, conflicts_with = "range")]
    pub count: Option<u32>,

    /// Inclusive index range `A,B` (alternative to `--count`).
    #[arg(long, conflicts_with = "count")]
    pub range: Option<String>,

    /// Which chain(s): `receive` (0, default), `change` (1), or `both`.
    #[arg(long, value_enum, default_value = "receive")]
    pub chain: ChainSel,

    /// Bitcoin network. Defaults to mainnet; an xpub of another class is
    /// refused.
    #[arg(long, value_enum)]
    pub network: Option<CliNetwork>,

    /// BIP-39 passphrase (seed sources). `-` reads it from stdin (same as
    /// `--passphrase-stdin`); `@env:VAR` reads it from an environment variable.
    #[arg(long)]
    pub passphrase: Option<String>,

    /// Read the BIP-39 passphrase from stdin (conflicts with `--passphrase`).
    #[arg(long, conflicts_with = "passphrase")]
    pub passphrase_stdin: bool,

    /// Use the passphrase exactly as given, also when it begins or ends with a
    /// space. Without this flag such a passphrase is refused (exit 8). One
    /// outside 1 to 100 printable ASCII characters is refused with or without
    /// this flag.
    #[arg(long = "passphrase-exact")]
    pub passphrase_exact: bool,

    /// BIP-39 wordlist for `phrase=` (default English). `seedqr=` requires English.
    #[arg(long, value_enum)]
    pub language: Option<CliLanguage>,

    /// Emit a structured JSON object on stdout instead of multi-line text.
    #[arg(long)]
    pub json: bool,
}

/// Chain selector.
#[derive(Copy, Clone, Debug, PartialEq, Eq, clap::ValueEnum)]
#[clap(rename_all = "lower")]
pub enum ChainSel {
    Receive,
    Change,
    Both,
}

impl ChainSel {
    fn chains(self) -> &'static [u32] {
        match self {
            ChainSel::Receive => &[0],
            ChainSel::Change => &[1],
            ChainSel::Both => &[0, 1],
        }
    }
}

fn template_for(st: ScriptType) -> CliTemplate {
    match st {
        ScriptType::P2pkh => CliTemplate::Bip44,
        ScriptType::P2wpkh => CliTemplate::Bip84,
        ScriptType::P2shP2wpkh => CliTemplate::Bip49,
        ScriptType::P2tr => CliTemplate::Bip86,
    }
}

fn bad(s: impl Into<String>) -> ToolkitError {
    ToolkitError::BadInput(s.into())
}

/// Exit-code spec decision 2: the command line alone is wrong (64).
fn usage(s: impl Into<String>) -> ToolkitError {
    ToolkitError::Usage(s.into())
}

/// Exit-code spec R13: a bug (101).
fn internal(s: impl Into<String>) -> ToolkitError {
    ToolkitError::Internal(s.into())
}

/// Run `mnemonic addresses`.
pub fn run<R: Read, W: Write, E: Write>(
    args: &AddressesArgs,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    crate::passphrase_input::making_verb();
    let from = parse_from_input(&args.from).map_err(bad)?;
    let from_uses_stdin = from.value == "-";

    // Single-stdin-per-invocation guard. F-687: `--passphrase -` reads stdin
    // exactly as `--passphrase-stdin` does, so it is counted here too.
    let pp_value = args.passphrase.as_deref();
    if crate::passphrase_input::reads_stdin(pp_value, args.passphrase_stdin) && from_uses_stdin {
        return Err(usage(format!(
            "{} cannot coexist with --from <node>=- (a single stdin cannot serve both)",
            crate::passphrase_input::stdin_spelling(args.passphrase_stdin)
        )));
    }

    // argv-leak advisories for inline secret-bearing values (mirror convert scope).
    if from.node.is_argv_secret_bearing()
        && !from_uses_stdin
        && !crate::env_sentinel::is_private_ref(&from.value)
    {
        let node = args.from.split('=').next().unwrap_or("");
        crate::secret_advisory::secret_in_argv_warning(
            stderr,
            &format!("--from {node}="),
            &format!("--from {node}=-"),
        );
    }
    // `--passphrase` only applies to seed sources (xpub rejects it below), so
    // don't fire the advisory for an xpub source that's about to be refused (M2).
    if from.node != NodeType::Xpub {
        crate::passphrase_input::emit_argv_note(pp_value, args.passphrase_stdin, stderr);
    }

    // Final review M2 (spec R2): the settings are judged before any input is
    // read, so a bad one is 64 whatever the input is.
    let indices = resolve_indices(args.count, args.range.as_deref())?;
    if from.node == NodeType::Seedqr && args.language.unwrap_or_default() != CliLanguage::English {
        return Err(usage("seedqr= requires --language english"));
    }
    if from.node == NodeType::Xpub {
        if args.account != 0 {
            return Err(usage(
                "--account does not apply to --from xpub= (the xpub is already an account key)",
            ));
        }
        if args.passphrase.is_some() || args.passphrase_stdin {
            return Err(usage(
                "--passphrase / --passphrase-stdin do not apply to --from xpub= (no BIP-39 seed)",
            ));
        }
        // English is the default, and a form may always send it.
        if args.language.is_some_and(|l| l != CliLanguage::English) {
            return Err(usage(
                "--language does not apply to --from xpub= (no BIP-39 words)",
            ));
        }
    }

    // Effective BIP-39 passphrase (stdin / @env: / inline).
    // cycle-14 (L22): wrap the passphrase / --from secret in Zeroizing so the
    // handler-scope local scrubs on drop (mlock-pinned below; mlock != scrub).
    let passphrase: zeroize::Zeroizing<String> =
        crate::passphrase_input::resolve_or_empty(pp_value, args.passphrase_stdin, stdin)?;
    // The addresses printed here are paid to: an unfit passphrase is refused (spec
    // 6j J4) on every source that uses it. An Electrum seed is always one that
    // Electrum made, perhaps with a passphrase outside the limit, and no other
    // verb reads it: only the edges are judged there.
    let pp_origin = crate::passphrase_input::origin(pp_value, args.passphrase_stdin);
    match from.node {
        NodeType::Phrase | NodeType::Entropy | NodeType::Seedqr => {
            crate::passphrase_input::refuse_unfit(
                pp_origin.as_ref(),
                args.passphrase_exact,
                &passphrase,
            )?;
        }
        NodeType::ElectrumPhrase => {
            crate::passphrase_input::refuse_edge_space(
                pp_origin.as_ref(),
                args.passphrase_exact,
                &passphrase,
            )?;
            crate::passphrase_input::warn_unseen(pp_origin.as_ref(), &passphrase, stderr);
        }
        _ => {}
    }

    // Resolved `--from` value (stdin / @env: / literal).
    let from_value: zeroize::Zeroizing<String> = if from_uses_stdin {
        if from.node.is_argv_secret_bearing() {
            crate::passphrase_input::read_seed_input(stdin)?
        } else {
            zeroize::Zeroizing::new(read_stdin_to_string(stdin)?)
        }
    } else {
        zeroize::Zeroizing::new(crate::env_sentinel::resolve_env_var_sentinel(
            &from.value,
            "--from",
        )?)
    };

    // Resolve the account xpub + effective network (+ the JSON `account` field).
    let (account_xpub, network, account_field): (Xpub, CliNetwork, Option<u32>) = match from.node {
        NodeType::Xpub => {
            // A SLIP-0132 spelling (zpub, ...) is the same key; its prefix names a script.
            let (neutral, variant) = crate::slip0132::normalize_xpub_prefix(&from_value)
                .unwrap_or_else(|_| (from_value.to_string(), None));
            let xpub = Xpub::from_str(&neutral)
                .map_err(|e| ToolkitError::Bitcoin(BitcoinErrorKind::Bip32(e)))?;
            // The network rule (Spec B R8b.1, R8b.2): the run is `--network`
            // or mainnet (D1); an xpub of the other class is refused (TX-H1).
            let input = crate::network_rule::Input::new(
                crate::network_rule::RunNet::from_opt(args.network),
                crate::network_rule::KeySource::from_text(
                    crate::network_rule::Who::plain("--from xpub"),
                    from_value.trim(),
                    vec![],
                )
                .map(crate::network_rule::Source::Key)
                .into_iter()
                .collect(),
                crate::network_rule::Thing::Key,
            );
            crate::network_rule::enforce(&input, stderr)?;
            crate::key_claims::check_address_type(variant, args.address_type.as_str())?;
            (xpub, args.network.unwrap_or(CliNetwork::Mainnet), None)
        }
        NodeType::Phrase | NodeType::Entropy | NodeType::Seedqr => {
            let language = args.language.unwrap_or_default();
            let network = args.network.unwrap_or(CliNetwork::Mainnet);
            // I1: scrub the intermediate entropy (master secret) on drop, matching
            // convert's `Zeroizing<Vec<u8>>` convention (convert.rs:1147).
            let entropy: zeroize::Zeroizing<Vec<u8>> = match from.node {
                NodeType::Phrase => crate::derive_slot::entropy_in_language(
                    &Mnemonic::parse_in(language.into(), &*from_value)
                        .map_err(ToolkitError::Bip39)?,
                    language.into(),
                ),
                NodeType::Entropy => zeroize::Zeroizing::new(
                    hex::decode(from_value.trim())
                        .map_err(|e| bad(format!("--from entropy= hex-decode: {e}")))?,
                ),
                NodeType::Seedqr => {
                    let phrase = mnemonic_toolkit::seedqr::decode(&from_value)
                        .map_err(|e| crate::cmd::seedqr::map_seedqr_error(e, "addresses"))?;
                    crate::derive_slot::entropy_in_language(
                        &Mnemonic::parse_in(language.into(), &phrase)
                            .map_err(ToolkitError::Bip39)?,
                        language.into(),
                    )
                }
                _ => unreachable!(),
            };
            let acct = derive_bip32_from_entropy(
                &entropy,
                &passphrase,
                language.into(),
                network,
                template_for(args.address_type),
                args.account,
            )?;
            (acct.account_xpub, network, Some(args.account))
        }
        NodeType::ElectrumPhrase => {
            // Electrum native-seed derivation (NOT BIP-39/BIP-44): PBKDF2 →
            // BIP-32 master; standard → m/{0,1}/i p2pkh, segwit → m/0'/{0,1}/i
            // p2wpkh. The script type + derivation are fixed by the seed
            // version, so --address-type must match it and --account is N/A.
            if args.account != 0 {
                return Err(usage(
                    "--account does not apply to --from electrum-phrase= (Electrum native derivation has no BIP-44 account level)",
                ));
            }
            let network = args.network.unwrap_or(CliNetwork::Mainnet);
            let version = crate::electrum::validate_seed_version(&from_value).map_err(|e| match e {
                crate::electrum::ElectrumError::OldSeed(also) => bad(crate::electrum::old_seed_refusal(also)),
                _ => bad("--from electrum-phrase= is not a valid Electrum native seed (unknown word or unrecognized seed version)"),
            })?;
            if version.is_2fa() {
                return Err(bad(format!(
                    "--from electrum-phrase= 2FA seeds (version {}) are not supported (Electrum 2FA requires a second factor)",
                    version.label()
                )));
            }
            let (required_type, version_name) = match version {
                crate::electrum::SeedVersion::Standard => (ScriptType::P2pkh, "standard"),
                crate::electrum::SeedVersion::Segwit => (ScriptType::P2wpkh, "segwit"),
                _ => unreachable!("2FA refused above"),
            };
            if args.address_type != required_type {
                return Err(bad(format!(
                    "Electrum {version_name} seeds derive {} addresses; --address-type {} conflicts (Electrum's script type is fixed by the seed version)",
                    required_type.as_str(),
                    args.address_type.as_str()
                )));
            }
            // PBKDF2 → master → (m/0' for segwit). xpriv scrubbed on drop.
            let seed64 = crate::electrum::electrum_seed_to_bip32_seed(&from_value, &passphrase);
            let secp_sign = Secp256k1::new();
            let master = Xpriv::new_master(network.network_kind(), seed64.as_slice())
                .map_err(|e| ToolkitError::Bitcoin(BitcoinErrorKind::Bip32(e)))?;
            let node = match version {
                crate::electrum::SeedVersion::Segwit => {
                    let path: DerivationPath =
                        vec![ChildNumber::from_hardened_idx(0)
                            .expect("0' is a valid hardened index")]
                        .into();
                    master
                        .derive_priv(&secp_sign, &path)
                        .map_err(|e| ToolkitError::Bitcoin(BitcoinErrorKind::Bip32(e)))?
                }
                _ => master,
            };
            (Xpub::from_priv(&secp_sign, &node), network, None)
        }
        other => {
            return Err(usage(format!(
                "--from {other:?} is not supported by `addresses` (use xpub/phrase/entropy/seedqr/electrum-phrase)"
            )));
        }
    };

    let secp = Secp256k1::verification_only();

    // Keep memory independent of the number of public addresses.
    // Serialize only the fixed envelope up front to preserve field order.
    let envelope = if args.json {
        let mut value = json!({"schema_version":"1","source":source_label(from.node),
            "address_type":args.address_type.as_str(),"network":network.human_name(),"addresses":[]});
        if let Some(account) = account_field {
            value["account"] = json!(account);
        }
        let text = serde_json::to_string(&value)
            .map_err(|e| internal(format!("json serialization: {e}")))?;
        let (prefix, suffix) = text
            .split_once("[]")
            .ok_or_else(|| internal("missing address array"))?;
        write!(stdout, "{prefix}[").map_err(ToolkitError::Io)?;
        Some(suffix.to_owned())
    } else {
        None
    };
    let mut first = true;
    for &chain in args.chain.chains() {
        if !args.json && matches!(args.chain, ChainSel::Both) && !indices.is_empty() {
            let label = if chain == 0 { "receive" } else { "change" };
            writeln!(stdout, "{label} (m/{chain}/i):").map_err(ToolkitError::Io)?;
        }
        for index in indices.clone() {
            let leaf = ChildNumber::from_normal_idx(index).map_err(|_| {
                bad(format!(
                    "index {index} out of BIP-32 normal range (0..2147483647)"
                ))
            })?;
            let dp: DerivationPath =
                vec![ChildNumber::from_normal_idx(chain).unwrap(), leaf].into();
            let child = account_xpub
                .derive_pub(&secp, &dp)
                .map_err(|e| ToolkitError::Bitcoin(BitcoinErrorKind::Bip32(e)))?;
            let address = render_address_from_xpub(&secp, &child, args.address_type, network);
            if args.json {
                let comma = if first { "" } else { "," };
                let item = json!({"chain":chain,"index":index,"address":address});
                write!(stdout, "{comma}{item}").map_err(ToolkitError::Io)?;
                first = false;
            } else {
                writeln!(stdout, "  {index}  {address}").map_err(ToolkitError::Io)?;
            }
        }
    }
    if let Some(suffix) = envelope {
        writeln!(stdout, "]{suffix}").map_err(ToolkitError::Io)?;
    }
    crate::secret_advisory::emit_output_class_advisory(
        crate::secret_advisory::OutputClass::WatchOnly,
        stderr,
    );
    Ok(0)
}

/// `--count N` → `0..N`; `--range A,B` → `A..=B`; neither → `0..10`. Validates
/// the BIP-32 normal-index ceiling (`< 2^31`) BEFORE allocating.
fn resolve_indices(
    count: Option<u32>,
    range: Option<&str>,
) -> Result<std::ops::Range<u32>, ToolkitError> {
    const MAX_PLUS1: u32 = 1u32 << 31; // valid normal indices 0..=2^31-1
    match (count, range) {
        (Some(_), Some(_)) => unreachable!("clap conflicts_with"),
        (Some(c), None) => {
            if c > MAX_PLUS1 {
                return Err(usage(format!(
                    "--count {c} exceeds the BIP-32 normal-index ceiling (max 2147483648)"
                )));
            }
            Ok(0..c)
        }
        (None, Some(r)) => {
            let (a, b) = r
                .split_once(',')
                .ok_or_else(|| usage(format!("--range expects `A,B`, got {r:?}")))?;
            let a: u32 = a
                .trim()
                .parse()
                .map_err(|e| usage(format!("--range start {a:?}: {e}")))?;
            let b: u32 = b
                .trim()
                .parse()
                .map_err(|e| usage(format!("--range end {b:?}: {e}")))?;
            if a > b {
                return Err(usage(format!("--range start {a} must be <= end {b}")));
            }
            if b >= MAX_PLUS1 {
                return Err(usage(format!(
                    "--range end {b} exceeds the BIP-32 normal-index ceiling (2147483647)"
                )));
            }
            Ok(a..b + 1)
        }
        (None, None) => Ok(0..10),
    }
}

fn source_label(node: NodeType) -> &'static str {
    // The `addresses`-supported sources (every other NodeType is refused before
    // `emit_json` is reached, so the `_` arm is defensive/unreachable).
    match node {
        NodeType::Xpub => "xpub",
        NodeType::Phrase => "phrase",
        NodeType::Entropy => "entropy",
        NodeType::Seedqr => "seedqr",
        NodeType::ElectrumPhrase => "electrum-phrase",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ceiling_boundary_unit() {
        // 2^31 accepted (highest index 2^31-1); 2^31+1 rejected. Both forms stay lazy.
        assert_eq!(
            resolve_indices(Some(2_147_483_648), None)
                .unwrap()
                .next_back(),
            Some(2147483647)
        );
        assert_eq!(
            resolve_indices(None, Some("0,2147483647")).unwrap().len(),
            2147483648
        );
        assert!(resolve_indices(Some(2_147_483_649), None).is_err());
        assert!(resolve_indices(None, Some("0,2147483648")).is_err());
        assert!(resolve_indices(None, Some("5,2")).is_err());
        assert_eq!(resolve_indices(None, None).unwrap().len(), 10);
    }
}
