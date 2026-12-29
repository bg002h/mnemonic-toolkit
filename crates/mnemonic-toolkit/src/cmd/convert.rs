//! `mnemonic convert` subcommand — single-format conversion utility.
//!
//! Realizes `design/SPEC_convert_v0_6.md`.

use crate::derive_slot::{
    derive_bip32_at_path, derive_bip32_from_entropy, derive_bip32_from_entropy_at_path,
};
use crate::electrum::{self, SeedVersion};
use crate::error::{BitcoinErrorKind, ToolkitError};
use crate::language::CliLanguage;
use crate::network::CliNetwork;
use crate::slip0132::{
    apply_xpub_prefix, normalize_xpub_prefix, parse_xpub_prefix_arg, XpubPrefix,
};
use crate::template::CliTemplate;
use crate::wordlists::ElectrumWordlist;
use bip38::{Decrypt, EncryptWif};
use bip39::Mnemonic;
use bitcoin::bip32;
use bitcoin::hashes::{sha256, Hash};
use bitcoin::secp256k1::Secp256k1;
use bitcoin::PrivateKey;
use clap::Args;
use serde::Serialize;
use std::io::{Read, Write};
use std::str::FromStr;

// ============================================================================
// SPEC §1 nodes
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeType {
    Phrase,
    /// v0.31.6 — SeedQR digit-string (48/60/72/84/96 ASCII digits encoding
    /// a BIP-39 phrase per the SeedSigner SeedQR spec). Secret-bearing;
    /// decoded inline via `crate::seedqr::decode` at `convert::run`
    /// stdin-resolution time (L808+), then substituted as a `Phrase` node
    /// for the downstream conversion dispatch. Closes
    /// `seedqr-digits-from-input-unification` FOLLOWUP.
    Seedqr,
    Entropy,
    Xpub,
    Xprv,
    Wif,
    Fingerprint,
    Path,
    Ms1,
    Mk1,
    Bip38,
    MiniKey,
    ElectrumPhrase,
    Address,
}

impl NodeType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Phrase => "phrase",
            Self::Seedqr => "seedqr",
            Self::Entropy => "entropy",
            Self::Xpub => "xpub",
            Self::Xprv => "xprv",
            Self::Wif => "wif",
            Self::Fingerprint => "fingerprint",
            Self::Path => "path",
            Self::Ms1 => "ms1",
            Self::Mk1 => "mk1",
            Self::Bip38 => "bip38",
            Self::MiniKey => "minikey",
            Self::ElectrumPhrase => "electrum-phrase",
            Self::Address => "address",
        }
    }

    pub fn from_token(t: &str) -> Option<Self> {
        Some(match t {
            "phrase" => Self::Phrase,
            "seedqr" => Self::Seedqr,
            "entropy" => Self::Entropy,
            "xpub" => Self::Xpub,
            "xprv" => Self::Xprv,
            "wif" => Self::Wif,
            "fingerprint" => Self::Fingerprint,
            "path" => Self::Path,
            "ms1" => Self::Ms1,
            "mk1" => Self::Mk1,
            "bip38" => Self::Bip38,
            "minikey" => Self::MiniKey,
            "electrum-phrase" => Self::ElectrumPhrase,
            "address" => Self::Address,
            _ => return None,
        })
    }

    pub fn is_secret_bearing(self) -> bool {
        matches!(
            self,
            Self::Phrase
                | Self::Seedqr
                | Self::Entropy
                | Self::Xprv
                | Self::Wif
                | Self::Ms1
                | Self::Bip38
                | Self::ElectrumPhrase
        )
    }

    /// SPEC v0.9.0 §1 item 1 — superset of `is_secret_bearing()` that adds
    /// MiniKey (Casascius mini-key — a private-key encoding). Used for the
    /// argv-leakage advisory AND (since v0.34.5) the stdout-redaction
    /// machinery — the `from_value` JSON echo + the secret-on-stdout warning
    /// both gate on THIS predicate, so a MiniKey input is redacted on stdout
    /// like any other private key. MiniKey is part of survey §5 toolkit row
    /// "convert --from minikey=". The narrower `is_secret_bearing()` remains
    /// the PERSISTENCE-class set (mirrored by `secret_taxonomy::SECRET_NODE_TYPES`);
    /// the wider set here is mirrored by `secret_taxonomy::SECRET_NODE_TYPES_ARGV`.
    pub fn is_argv_secret_bearing(self) -> bool {
        self.is_secret_bearing() || matches!(self, Self::MiniKey)
    }

    pub fn is_side_input_only(self) -> bool {
        matches!(self, Self::Path | Self::Fingerprint)
    }
}

// ============================================================================
// SPEC §5 grammar — `--from <node>=<value>`
// ============================================================================

#[derive(Debug, Clone)]
pub struct FromInput {
    pub node: NodeType,
    pub value: String,
}

pub fn parse_from_input(s: &str) -> Result<FromInput, String> {
    let eq = s
        .find('=')
        .ok_or_else(|| format!("--from must have shape <node>=<value>; got {:?}", s))?;
    let (token, after) = s.split_at(eq);
    let value = &after[1..];
    if token.is_empty() {
        return Err(format!("--from missing node name before '='; got {:?}", s));
    }
    let node = NodeType::from_token(token).ok_or_else(|| {
        format!(
            "unknown --from node {:?}; expected one of: phrase, seedqr, entropy, xpub, xprv, wif, fingerprint, path, ms1, mk1, bip38, minikey, electrum-phrase, address",
            token
        )
    })?;
    if value.is_empty() {
        return Err(format!(
            "--from {} value is empty; supply a non-empty value (or '-' to read from stdin)",
            node.as_str()
        ));
    }
    Ok(FromInput {
        node,
        value: value.to_string(),
    })
}

// ============================================================================
// CLI args
// ============================================================================

#[derive(Args, Debug, Clone)]
pub struct ConvertArgs {
    /// Input node descriptor — shape `<node>=<value>`. Repeating.
    ///
    /// `<node>` is one of:
    ///   phrase           BIP-39 mnemonic (secret)
    ///   seedqr           SeedQR digit-string, 48/60/72/84/96 ASCII digits
    ///                    encoding a BIP-39 phrase (secret; input-only)
    ///   entropy          raw entropy hex (secret)
    ///   xpub             BIP-32 extended public key
    ///   xprv             BIP-32 extended private key (secret)
    ///   wif              Wallet Import Format private key (secret)
    ///   fingerprint      4-byte master fingerprint (hex); from an xpub or xprv
    ///                    only if it is the master key (from a wif, the
    ///                    fingerprint of that one key)
    ///   path             BIP-32 derivation path
    ///   ms1              m-format constellation ms1 seed-card string (secret)
    ///   mk1              m-format constellation mk1 xpub-card string
    ///   bip38            BIP-38 encrypted private key (secret with passphrase)
    ///   minikey          Casascius mini-private-key (secret)
    ///   electrum-phrase  Electrum-format seed phrase (secret)
    ///   address          on-chain Bitcoin address
    ///
    /// `<value>` is the node's text form, or `-` to read from stdin
    /// (one stdin reader per invocation).
    #[arg(
        long = "from",
        action = clap::ArgAction::Append,
        value_parser = parse_from_input,
        required = true,
        verbatim_doc_comment,
    )]
    pub from: Vec<FromInput>,

    /// Output node type. Repeating — emit the same input across
    /// multiple targets in one invocation. Two equivalent forms:
    ///   --to xpub --to xprv
    ///   --to xpub,xprv
    /// Valid values mirror `--from` (see above).
    #[arg(
        long,
        action = clap::ArgAction::Append,
        required = true,
        value_delimiter = ',',
        value_parser = clap::builder::PossibleValuesParser::new([
            "phrase",
            "entropy",
            "xpub",
            "xprv",
            "wif",
            "fingerprint",
            "path",
            "ms1",
            "mk1",
            "bip38",
            "minikey",
            "electrum-phrase",
            "address",
        ]),
        verbatim_doc_comment,
    )]
    pub to: Vec<String>,

    #[arg(long)]
    pub network: Option<CliNetwork>,

    /// Named wallet scheme (single-sig BIP-44/49/84/86 derivation schemes, or the
    /// BIP-388 common multisig schemes); picks the derivation path (with
    /// --account) and, for --to address, the script type.
    // `--scheme` stays accepted as a hidden alias (renamed 2026-11-26).
    #[arg(
        id = "scheme",
        long = "scheme",
        value_name = "SCHEME",
        alias = "template"
    )]
    pub template: Option<CliTemplate>,

    /// BIP-32 derivation path from the master key, literal form `m/...`. Overrides the
    /// --scheme/--account path for --to xpub/xprv; required for --to wif, --to address
    /// (from a seed) and composite --to bip38. Refused where no requested target uses it.
    #[arg(long, verbatim_doc_comment)]
    pub path: Option<String>,

    /// Take --path as it stands, also when it begins with 44, 45, 48, 49, 84,
    /// 86, 87, 352 or 270028 and the purpose, coin type, account (for 270028 the
    /// seat), (for 48) script type or (for 352) the step after the account has no
    /// hardening mark (`h` or `'`); under 45 only the purpose counts. Without
    /// this flag such a path is refused (exit 2): a shell takes a `'` away when
    /// the path is not in quotes.
    #[arg(long = "path-exact")]
    pub path_exact: bool,

    #[arg(long)]
    pub language: Option<CliLanguage>,

    /// BIP-39 mnemonic-extension passphrase. Empty (default) is the
    /// common case. `-` reads it from stdin (same as `--passphrase-stdin`);
    /// `@env:VAR` reads it from an environment variable. Mutually exclusive
    /// with `--passphrase-stdin`. For BIP-38 encryption-key passphrase use
    /// `--bip38-passphrase`.
    #[arg(long)]
    pub passphrase: Option<String>,

    /// SPEC v0.8 §12.b — BIP-38 Scrypt passphrase, distinct from `--passphrase`.
    /// On composite `(phrase|entropy, bip38)` paths, `--passphrase` feeds BIP-39
    /// PBKDF2 and `--bip38-passphrase` feeds BIP-38 Scrypt independently; if
    /// `--bip38-passphrase` is unset on a composite path, the run is refused
    /// (exit 64): give `--bip38-passphrase ""` for an empty one. On direct
    /// `(wif, bip38)` and `(bip38, wif)` edges, `--bip38-passphrase` falls back
    /// to `--passphrase` when unset.
    ///
    /// F-687b: `-` reads it from stdin (same as `--bip38-passphrase-stdin`);
    /// `@env:VAR` reads it from an environment variable. Any other value is
    /// refused (exit 8) unless `--allow-argv-secret` is given: other programs
    /// and the shell history see the command line.
    #[arg(long = "bip38-passphrase")]
    pub bip38_passphrase: Option<String>,

    /// SPEC v0.8 §5.a — read the value of `--passphrase` from stdin (raw,
    /// preserving NULL bytes). Mutually exclusive with `--passphrase`. Closes
    /// the BIP-38 spec V3 NULL-byte passphrase gap (POSIX argv cannot carry
    /// U+0000). Mutually exclusive with any `--from <node>=-` (single stdin).
    #[arg(long = "passphrase-stdin", conflicts_with = "passphrase")]
    pub passphrase_stdin: bool,

    /// Use the BIP-39 passphrase exactly as given, also when it begins or ends
    /// with a space. Without this flag such a passphrase is refused (exit 8)
    /// when an output is derived from it. One outside 1 to 100 printable ASCII
    /// characters is then refused with or without this flag.
    #[arg(long = "passphrase-exact")]
    pub passphrase_exact: bool,

    /// SPEC v0.9.0 §1 item 1 — read `--bip38-passphrase` from stdin (raw,
    /// preserving NULL bytes; strips a single trailing `\r?\n`). Closes
    /// the survey §5 argv-leakage gap for the BIP-38 Scrypt passphrase
    /// channel. Mutually exclusive with `--bip38-passphrase` AND with
    /// `--passphrase-stdin` AND with `--from <node>=-` (single stdin per
    /// invocation).
    #[arg(long = "bip38-passphrase-stdin", conflicts_with = "bip38_passphrase")]
    pub bip38_passphrase_stdin: bool,

    /// BIP-32 account index (default 0). Used to compute the
    /// template-derived path when `--path` is omitted. Refused (non-zero)
    /// together with --path, or where no requested target uses it.
    #[arg(long, default_value = "0", value_parser = crate::parse::parse_account_arg)]
    pub account: u32,

    /// Master-key fingerprint (8 lowercase hex chars). No conversion reads it;
    /// a run that gets it says so.
    #[arg(long)]
    pub fingerprint: Option<String>,

    /// Emit `xpub` targets with a SLIP-0132 prefix instead of the
    /// canonical `xpub` (mainnet) / `tpub` (testnet) prefixes.
    ///
    /// Accepted values:
    ///   xpub  canonical mainnet legacy/segwit prefix (default)
    ///   ypub  BIP-49 nested-segwit single-sig
    ///   Ypub  BIP-48 nested-segwit multisig
    ///   zpub  BIP-84 native-segwit single-sig
    ///   Zpub  BIP-48 native-segwit multisig
    ///
    /// Requires explicit `--network` when non-default. (SPEC v0.6.1 §11.a)
    #[arg(long = "xpub-prefix", value_parser = parse_xpub_prefix_arg, verbatim_doc_comment)]
    pub xpub_prefix: Option<XpubPrefix>,

    /// Electrum seed-version selector for `(entropy, electrum-phrase)`
    /// encode.
    ///
    /// Accepted values:
    ///   standard  seed version 01: a legacy wallet, p2pkh addresses (default)
    ///   segwit    seed version 100: a native SegWit wallet, p2wpkh addresses
    ///
    /// 2FA versions (`standard-2fa`, `segwit-2fa`, `101`, `102`) are
    /// REFUSED at the encode layer (Electrum 2FA requires an
    /// out-of-band second factor). (SPEC v0.7 §14)
    #[arg(long = "electrum-version", value_parser = parse_electrum_version_arg, verbatim_doc_comment)]
    pub electrum_version: Option<SeedVersion>,

    /// Electrum wordlist for the `(entropy, electrum-phrase)` and
    /// `(electrum-phrase, entropy)` arms. Distinct from `--language`
    /// (BIP-39 wordlist set diverges from Electrum's). On Electrum
    /// arms, `--electrum-language` wins; `--language` is silently
    /// ignored.
    ///
    /// Accepted values:
    ///   english             default
    ///   spanish             also accepts `es`
    ///   japanese            also accepts `ja`
    ///   portuguese          also accepts `pt`
    ///   chinese-simplified  also accepts `zh-hans` / `zh`
    ///
    /// (SPEC v0.8 §14)
    #[arg(long = "electrum-language", value_parser = parse_electrum_language_arg, verbatim_doc_comment)]
    pub electrum_language: Option<ElectrumWordlist>,

    /// Script-type selector for `(xpub, address)` derivation.
    ///
    /// Accepted values:
    ///   p2pkh        legacy single-sig (BIP-44; mainnet `1...`, testnet `m/n...`)
    ///   p2wpkh       native-segwit single-sig
    ///   p2sh-p2wpkh  nested-segwit single-sig
    ///   p2tr         taproot single-sig
    ///
    /// If absent and `--scheme` is supplied, inferred from the
    /// template (`bip44` → p2pkh, `bip84` → p2wpkh, `bip49` → p2sh-p2wpkh,
    /// `bip86` → p2tr); else refused. (SPEC v0.7 §10.a; P2PKH added v0.26.0)
    #[arg(long = "script-type", value_parser = parse_script_type_arg, verbatim_doc_comment)]
    pub script_type: Option<ScriptType>,

    /// Insert a separator every N chars in emitted ms1/mk1 cards (0 = unbroken).
    /// SPEC §3. Display only; --json + non-card outputs (xpub/wif/…) stay unbroken.
    #[arg(long, default_value_t = 0)]
    pub group_size: u16,

    /// Separator: `space` (keyword) or the literal " ". Whitespace only --
    /// `hyphen` and `comma` were retired by
    /// SPEC_constellation_cli_uniformity 6c. SPEC §5.
    #[arg(long, default_value = "space", value_parser = crate::display_grouping::parse_separator)]
    pub separator: char,

    /// Emit a single JSON object on stdout instead of multi-line text.
    #[arg(long)]
    pub json: bool,

    /// Write the `phrase` output to a NEW owner-only (0600 on Unix; Windows
    /// and some mounts cannot restrict it, and say so) file in DIR instead of
    /// stdout, named `seed-<local date>-<fingerprint>[-<passphrase
    /// fingerprint>][-<language>].txt`.
    /// Needs `--to phrase`. DIR must already exist and is never created; a
    /// symlink to a directory is followed. The file holds the bare words and
    /// one newline (`bundle --slot @0.phrase=- < FILE` and `ms encode --in
    /// FILE` read it back). Nothing is ever replaced: the same words already at
    /// the name are left as they are ("already saved"); anything else there is
    /// refused. The fingerprint in the name links the file to the wallet for
    /// anyone who sees the name. The file is a plaintext seed on disk: backups,
    /// sync, root and any process running as you can read it; for a durable
    /// backup, encode it with `ms encode` and engrave the card.
    #[arg(long = "phrase-out-dir", value_name = "DIR")]
    pub phrase_out_dir: Option<std::path::PathBuf>,

    /// Add the passphrase-applied master fingerprint to the --phrase-out-dir
    /// file name, after the raw one. Needs a non-empty --passphrase, which is
    /// never written to the file or the name. WARNING: it gives anyone holding
    /// the file an offline passphrase checker (the file holds the words and the
    /// name holds the target), so a weak passphrase stops protecting a stolen
    /// file.
    #[arg(long = "name-with-passphrase-fp", requires = "phrase_out_dir")]
    pub name_with_passphrase_fp: bool,

    /// Go on when an origin path's coin type (0h or 1h) disagrees with its key or the network; the output is for the run's network, every path is kept as written, and a warning is printed each time.
    #[arg(long = "allow-coin-type-mismatch", alias = "accept-coin-type-mismatch")]
    pub accept_coin_type_mismatch: bool,
}

/// pp-s2-1: the stdin- or `@env:`-resolved passphrase sits in a clone of this
/// struct as a plain `String`; scrub it when the struct drops.
impl Drop for ConvertArgs {
    fn drop(&mut self) {
        crate::passphrase_input::scrub_passphrase(&mut self.passphrase);
    }
}

/// SPEC v0.7 §10.a — script-type selector for the `(Xpub, Address)` edge.
/// Single-sig variants only; multisig templates do not infer to a single-sig
/// script-type. P2PKH (BIP-44) added v0.26.0 to round out the four standard
/// single-sig address types (closes the v0.26.0 xpub-search P3 5-site gap).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptType {
    P2pkh,
    P2wpkh,
    P2shP2wpkh,
    P2tr,
}

impl ScriptType {
    /// Canonical lowercase tag (round-trips with `parse_script_type_arg`).
    pub fn as_str(self) -> &'static str {
        match self {
            ScriptType::P2pkh => "p2pkh",
            ScriptType::P2wpkh => "p2wpkh",
            ScriptType::P2shP2wpkh => "p2sh-p2wpkh",
            ScriptType::P2tr => "p2tr",
        }
    }
}

pub fn parse_script_type_arg(s: &str) -> Result<ScriptType, String> {
    match s {
        "p2pkh" => Ok(ScriptType::P2pkh),
        "p2wpkh" => Ok(ScriptType::P2wpkh),
        "p2sh-p2wpkh" => Ok(ScriptType::P2shP2wpkh),
        "p2tr" => Ok(ScriptType::P2tr),
        _ => Err(format!(
            "--script-type must be one of: p2pkh, p2wpkh, p2sh-p2wpkh, p2tr; got {:?}",
            s,
        )),
    }
}

/// SPEC v0.7 §10.a — infer script-type from `--scheme` when `--script-type`
/// is absent. Single-sig templates (`bip44` / `bip49` / `bip84` / `bip86`)
/// map cleanly; multisig templates return None (refused upstream as
/// `refusal_address_script_type_unknown_template`).
pub(crate) fn script_type_from_template(template: CliTemplate) -> Option<ScriptType> {
    match template {
        CliTemplate::Bip44 => Some(ScriptType::P2pkh),
        CliTemplate::Bip84 => Some(ScriptType::P2wpkh),
        CliTemplate::Bip49 => Some(ScriptType::P2shP2wpkh),
        CliTemplate::Bip86 => Some(ScriptType::P2tr),
        // Multisig templates don't reduce to a single-sig script-type.
        _ => None,
    }
}

fn parse_electrum_language_arg(s: &str) -> Result<ElectrumWordlist, String> {
    match s {
        "english" => Ok(ElectrumWordlist::English),
        "spanish" | "es" => Ok(ElectrumWordlist::Spanish),
        "japanese" | "ja" => Ok(ElectrumWordlist::Japanese),
        "portuguese" | "pt" => Ok(ElectrumWordlist::Portuguese),
        "chinese-simplified" | "zh-hans" | "zh" => Ok(ElectrumWordlist::ChineseSimplified),
        _ => Err(format!(
            "--electrum-language must be one of: english, spanish, japanese, portuguese, \
             chinese-simplified; got {:?}",
            s,
        )),
    }
}

fn parse_electrum_version_arg(s: &str) -> Result<SeedVersion, String> {
    match s {
        "standard" => Ok(SeedVersion::Standard),
        "segwit" => Ok(SeedVersion::Segwit),
        "standard-2fa" | "segwit-2fa" | "101" | "102" => Err(format!(
            "--electrum-version {:?} is refused (Electrum 2FA seeds require a second factor; \
             only 'standard' and 'segwit' are supported)",
            s,
        )),
        _ => Err(format!(
            "--electrum-version must be one of: standard, segwit; got {:?}",
            s,
        )),
    }
}

// ============================================================================
// SPEC §6 JSON envelope
// ============================================================================

#[derive(Serialize)]
struct ConvertJson<'a> {
    schema_version: &'a str,
    from_node: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    from_value: Option<&'a str>,
    to: Vec<ConvertJsonEntry<'a>>,
}

#[derive(Serialize)]
struct ConvertJsonEntry<'a> {
    node: &'a str,
    // `None` only for the `--phrase-out-dir` phrase entry (schema "2").
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    already_saved: Option<bool>,
}

// ============================================================================
// SPEC §3 / §4 refusal taxonomy
// ============================================================================

fn refusal_one_way(from: NodeType, to: NodeType) -> ToolkitError {
    ToolkitError::ConvertRefusal(format!(
        "--to {} is cryptographically unrecoverable from --from {} (one-way derivation barrier)",
        to.as_str(),
        from.as_str(),
    ))
}

fn refusal_sibling_pivot(from: NodeType, to: NodeType) -> ToolkitError {
    ToolkitError::ConvertRefusal(format!(
        "--from {} --to {} is a sibling-format pivot, not a single-format conversion. Use 'mnemonic bundle' instead.",
        from.as_str(),
        to.as_str(),
    ))
}

fn refusal_xpub_to_mk1() -> ToolkitError {
    ToolkitError::ConvertRefusal(
        "--to mk1 is not offered: make a key card with mk encode, or all cards of a wallet with \
         mnemonic bundle"
            .into(),
    )
}

fn refusal_phrase_entropy_to_wif_no_path() -> ToolkitError {
    ToolkitError::Usage(
        "--to wif requires explicit --path; supply a BIP-32 path producing a leaf privkey (the toolkit does not auto-default a path from --scheme/--account).".into(),
    )
}

fn refusal_xpub_prefix_no_network() -> ToolkitError {
    ToolkitError::Usage(
        "--xpub-prefix <variant> requires explicit --network (cannot infer mainnet vs. testnet swap from defaults).".into(),
    )
}

/// Ruling R4: which (source, target) edges read `--path`.
fn reads_path(from: NodeType, to: NodeType) -> bool {
    use NodeType::*;
    match from {
        Seedqr | Phrase | Entropy => matches!(to, Xpub | Xprv | Wif | Bip38 | Address),
        Xpub => to == Address,
        _ => false,
    }
}

fn refusal_path_unused() -> ToolkitError {
    ToolkitError::Usage(
        "--path is not used by any requested --to target from this --from source; drop --path."
            .into(),
    )
}

fn refusal_account_with_path() -> ToolkitError {
    ToolkitError::Usage(
        "--account has no effect when --path is given; put the account in --path (e.g. m/84'/1'/3') or drop --path."
            .into(),
    )
}

/// One warning for each flag that no edge of this run reads, with what reads it.
fn warn_unused_flags<E: Write>(
    args: &ConvertArgs,
    from: NodeType,
    targets: &[NodeType],
    stderr: &mut E,
) {
    use NodeType::*;
    let to = |wanted: &[NodeType]| targets.iter().any(|t| wanted.contains(t));
    let reads_wordlist = to(&[ElectrumPhrase]) || (from == ElectrumPhrase && to(&[Entropy]));
    for (flag, unused, reads_it) in [
        (
            "--electrum-version",
            args.electrum_version.is_some() && !to(&[ElectrumPhrase]),
            "only --to electrum-phrase reads it",
        ),
        (
            "--electrum-language",
            args.electrum_language.is_some() && !reads_wordlist,
            "only --to electrum-phrase, and --from electrum-phrase= --to entropy, read it",
        ),
        (
            "--fingerprint",
            args.fingerprint.is_some(),
            "no conversion reads it",
        ),
        (
            "--script-type",
            args.script_type.is_some() && !to(&[Address]),
            "only --to address reads it",
        ),
        (
            "--group-size",
            args.group_size != 0 && !to(&[Ms1, Mk1]),
            "only the cards ms1 and mk1 are printed in groups",
        ),
    ] {
        if unused {
            let _ = writeln!(
                stderr,
                "warning: {flag} is not used by this conversion ({reads_it})"
            );
        }
    }
}

/// Which (source, target) edges read `--account`: a seed source's
/// template-derived xpub/xprv (with `--path` absent; R3 refuses the pair).
fn reads_account(from: NodeType, to: NodeType) -> bool {
    use NodeType::*;
    matches!(from, Seedqr | Phrase | Entropy) && matches!(to, Xpub | Xprv)
}

fn refusal_account_unused() -> ToolkitError {
    ToolkitError::Usage(
        "--account is not used by any requested --to target from this --from source (only --to xpub or --to xprv from a phrase, seedqr or entropy reads it); drop --account."
            .into(),
    )
}

fn refusal_wif_with_path() -> ToolkitError {
    ToolkitError::Usage(
        "--from wif does not retain a chain code; --path-driven derivation is impossible.".into(),
    )
}

// SPEC v0.7 §3.d, v0.8 §12.b
fn refusal_bip38_no_passphrase() -> ToolkitError {
    ToolkitError::Usage(
        "--from <bip38|wif> --to <wif|bip38> requires --passphrase or --bip38-passphrase (BIP-38 encryption is passphrase-driven).".into(),
    )
}

/// cycle-11b L21 — composite `(seedqr|phrase|entropy) → bip38` with an unset
/// `--bip38-passphrase` would silently encrypt the BIP-38 layer with the empty
/// passphrase (a SECRET footgun: `--passphrase` feeds only BIP-39 PBKDF2 on this
/// arm, and the "ignored passphrase" warning is suppressed on BIP-38 edges).
/// Refuse fail-closed; the explicit empty path is `--bip38-passphrase ""`.
fn refusal_composite_bip38_no_bip38_passphrase() -> ToolkitError {
    ToolkitError::Usage(
        "composite (seedqr|phrase|entropy)→bip38 requires --bip38-passphrase (or --bip38-passphrase-stdin); on this edge --passphrase feeds only BIP-39 PBKDF2 and the BIP-38 layer would be encrypted with the empty passphrase. To deliberately use an empty BIP-38 passphrase, pass --bip38-passphrase \"\" explicitly.".into(),
    )
}

/// Review M5 ruling: the key passed its base58check checksum, so a failed
/// address-hash check is a wrong passphrase, not corrupt data (1, NO).
fn refusal_bip38_passphrase_mismatch() -> ToolkitError {
    ToolkitError::PassphraseMismatch(
        "BIP-38 decryption failed: passphrase does not match the encrypted key (per BIP-38 §\"Decryption\" address-hash check).".into(),
    )
}

fn refusal_bip38_identity() -> ToolkitError {
    ToolkitError::ConvertRefusal(
        "--from bip38 --to bip38 is an identity pivot. To re-encrypt with a different passphrase, decrypt to wif then re-encrypt.".into(),
    )
}

// SPEC v0.7 §3.d — Casascius mini-key refusals.
// `--to minikey`: generation requires brute-forcing the typo-checksum.
fn refusal_minikey_one_way() -> ToolkitError {
    ToolkitError::ConvertRefusal(
        "--to minikey is one-way (mini-key generation requires brute-force search for typo-checksum byte; no inverse derivation).".into(),
    )
}

// SPEC v0.7 §3.d — `minikey → non-wif`: decode-only contract; pivot via wif intermediate.
fn refusal_minikey_decode_only(to: NodeType) -> ToolkitError {
    ToolkitError::ConvertRefusal(format!(
        "--from minikey only supports --to wif (decode-only); cannot convert to {}.",
        to.as_str()
    ))
}

fn refusal_minikey_invalid_format() -> ToolkitError {
    ToolkitError::ConvertRefusal(
        "--from minikey requires a Casascius mini-key string (22/26/30 chars, starting with uppercase 'S'); supplied value does not match.".into(),
    )
}

fn refusal_minikey_invalid_checksum() -> ToolkitError {
    // SPEC §13 wording: "invalid Casascius mini-key checksum (SHA256(key + \"?\")[0] != 0x00)".
    ToolkitError::ConvertRefusal(
        "invalid Casascius mini-key checksum (SHA256(key + \"?\")[0] != 0x00); supplied string is not a valid Casascius mini-key.".into(),
    )
}

// SPEC v0.7 §3.d — Electrum refusals.
fn refusal_electrum_2fa_unsupported() -> ToolkitError {
    ToolkitError::ConvertRefusal(
        "Electrum 2FA seed (version 101 or 102) requires a second factor not present in the phrase alone; conversion not supported. Use Electrum directly for 2FA recovery.".into(),
    )
}

fn refusal_electrum_phrase_pivot() -> ToolkitError {
    ToolkitError::ConvertRefusal(
        "--from phrase --to electrum-phrase (or reverse) is a sibling-format pivot, not a single-format conversion. BIP-39 and Electrum native seeds are different artifact classes.".into(),
    )
}

fn refusal_electrum_invalid_format() -> ToolkitError {
    ToolkitError::ConvertRefusal(
        "--from electrum-phrase value is not a valid Electrum native seed (HMAC-SHA512 prefix did not match a known seed version, or contains words outside the wordlist).".into(),
    )
}

/// FOLLOWUP `electrum-phrase-address-refusal-honest-wording`: `convert
/// (electrum-phrase, address)` is not a single-format conversion (Electrum uses
/// its own PBKDF2 salt + non-BIP-44 derivation), but as of v0.47.0 the
/// operation IS supported by `mnemonic addresses`. Redirect there rather than
/// emitting the generic (and inaccurate) "one-way barrier" message.
fn refusal_electrum_phrase_to_address() -> ToolkitError {
    ToolkitError::ConvertRefusal(
        "convert does not derive addresses from an Electrum native seed (Electrum uses its own PBKDF2 salt + non-BIP-44 derivation, not a convert edge). Use `mnemonic addresses --from electrum-phrase=- --address-type <p2pkh|p2wpkh>` and give the seed on standard input (the script type is fixed by the Electrum seed version).".into(),
    )
}

/// `--path` accepts only the literal form `m` or `m/<child>...` (SPEC_convert_v0_6
/// §4); `DerivationPath::from_str` alone also accepts "", "m/" and a missing `m/`.
fn parse_literal_path(s: &str) -> Result<bip32::DerivationPath, ToolkitError> {
    let path = bip32::DerivationPath::from_str(s)
        .map_err(|e| ToolkitError::BadInput(format!("--path parse: {e}")))?;
    if s != "m" && !(s.starts_with("m/") && s.len() > 2) {
        let e = bip32::Error::InvalidDerivationPathFormat;
        return Err(ToolkitError::BadInput(format!("--path parse: {e}")));
    }
    Ok(path)
}

// SPEC v0.7 §10.a / §3.d — Address derivation refusals.
fn refusal_address_no_path() -> ToolkitError {
    ToolkitError::Usage(
        "--to address requires --path (xpub does not carry an origin path; supply BIP-32 derivation explicitly).".into(),
    )
}

fn refusal_address_no_script_type() -> ToolkitError {
    ToolkitError::Usage(
        "--to address requires --script-type <p2pkh|p2wpkh|p2sh-p2wpkh|p2tr> or --scheme (script-type inferred from template).".into(),
    )
}

fn refusal_address_script_type_unknown_template() -> ToolkitError {
    ToolkitError::Usage(
        "--scheme does not infer a single-sig --script-type for --to address (bip44/bip49/bip84/bip86 supported; multisig templates require explicit --script-type).".into(),
    )
}

fn refusal_address_one_way() -> ToolkitError {
    ToolkitError::ConvertRefusal(
        "--from address is one-way (addresses are hashes; cannot recover xpub or any source material).".into(),
    )
}

/// Direct edges supported per SPEC §2.
/// Used as the negative-space check for the catch-all refusal: any (from, to)
/// NOT in this set is a one-way barrier.
fn is_supported_direct_edge(from: NodeType, to: NodeType) -> bool {
    use NodeType::*;
    matches!(
        (from, to),
        (Phrase, Entropy)
            | (Entropy, Phrase)
            | (Phrase, Xpub)
            | (Phrase, Xprv)
            | (Phrase, Fingerprint)
            | (Phrase, Ms1)
            | (Phrase, Wif)        // SPEC-A v0.6.1
            // v0.31.6 — SeedQR is a digit-encoded BIP-39 phrase. `seedqr`
            // decodes to a phrase then projects to any phrase-reachable
            // target. `(Seedqr, Phrase)` IS meaningful (the canonical
            // decode operation), distinguishing it from the
            // `(Phrase, Phrase)` identity barrier. Closes
            // `seedqr-digits-from-input-unification`.
            | (Seedqr, Phrase)
            | (Seedqr, Entropy)
            | (Seedqr, Xpub)
            | (Seedqr, Xprv)
            | (Seedqr, Fingerprint)
            | (Seedqr, Ms1)
            | (Seedqr, Wif)
            | (Seedqr, Bip38)
            | (Seedqr, Address)
            | (Entropy, Xpub)
            | (Entropy, Xprv)
            | (Entropy, Fingerprint)
            | (Entropy, Ms1)
            | (Entropy, Wif)       // SPEC-A v0.6.1
            | (Xprv, Xpub)
            | (Xprv, Fingerprint)
            | (Xpub, Fingerprint)
            | (Xpub, Xpub)         // SPEC v0.6.1 §2 — encoding-only normalization (§11/§11.a primitive)
            | (Wif, Xpub)
            | (Wif, Fingerprint)
            | (Ms1, Entropy)
            | (Ms1, Phrase)
            | (Mk1, Xpub)
            | (Mk1, Fingerprint)
            | (Mk1, Path)
            | (Wif, Bip38)         // SPEC v0.7 §12 — BIP-38 encrypt
            | (Bip38, Wif)         // SPEC v0.7 §12 — BIP-38 decrypt
            | (Phrase, Bip38)      // SPEC v0.7 §12 — composite via WIF intermediate
            | (Entropy, Bip38)     // SPEC v0.7 §12 — composite via WIF intermediate
            | (MiniKey, Wif)       // SPEC v0.7 §13 — Casascius mini-key decode (one-way)
            | (ElectrumPhrase, Entropy) // SPEC v0.7 §14 — Electrum seed decode
            | (Entropy, ElectrumPhrase) // SPEC v0.7 §14 — Electrum seed encode
            | (Xpub, Address)      // SPEC v0.7 §10.a — address derivation (one-way)
            | (Phrase, Address)    // SPEC v0.7 §10.a — composite via leaf xpriv
            | (Entropy, Address) // SPEC v0.7 §10.a — composite via leaf xpriv
    )
}

/// Returns Some(refusal) for a refused (from, to) edge; None when permitted.
fn classify_edge(from: NodeType, to: NodeType) -> Option<ToolkitError> {
    use NodeType::*;

    // §3.d v0.7 — BIP-38 identity-pivot refusal.
    if from == Bip38 && to == Bip38 {
        return Some(refusal_bip38_identity());
    }

    // §3.d v0.7 — `address → *` is one-way (addresses are hashes; no preimage).
    if from == Address {
        return Some(refusal_address_one_way());
    }

    // §3.d v0.7 — `* → minikey` is one-way (typo-checksum requires brute-force).
    if to == MiniKey {
        return Some(refusal_minikey_one_way());
    }
    // §3.d v0.7 — `minikey → non-wif`: decode-only contract; the only supported
    // edge from `minikey` is `(MiniKey, Wif)`. Everything else surfaces with a
    // distinct refusal pointing at the supported target.
    if from == MiniKey && to != Wif {
        return Some(refusal_minikey_decode_only(to));
    }

    // §3.c distinct xpub→mk1 message.
    if from == Xpub && to == Mk1 {
        return Some(refusal_xpub_to_mk1());
    }

    // §3.d v0.7 — Phrase ↔ ElectrumPhrase sibling-pivot refusal (distinct from
    // the generic codec-set sibling pivot below; BIP-39 vs Electrum-native
    // are different artifact classes with different validation rules).
    if matches!(
        (from, to),
        (Phrase, ElectrumPhrase) | (ElectrumPhrase, Phrase),
    ) {
        return Some(refusal_electrum_phrase_pivot());
    }

    // electrum-phrase → address: not a convert edge, but supported by
    // `mnemonic addresses --from electrum-phrase` (v0.47.0). Redirect there
    // instead of the generic one-way-barrier message (FOLLOWUP
    // `electrum-phrase-address-refusal-honest-wording`).
    if from == ElectrumPhrase && to == Address {
        return Some(refusal_electrum_phrase_to_address());
    }

    // §3.c sibling pivots between codec formats.
    let codec_set = [Ms1, Mk1];
    if codec_set.contains(&from) && codec_set.contains(&to) && from != to {
        return Some(refusal_sibling_pivot(from, to));
    }

    // §3.a/§4 catch-all: any non-supported edge is a one-way barrier.
    if !is_supported_direct_edge(from, to) {
        return Some(refusal_one_way(from, to));
    }

    None
}

// ============================================================================
// SPEC §5.a stdin
// ============================================================================

pub(crate) fn read_stdin_to_string<R: Read>(stdin: &mut R) -> Result<String, ToolkitError> {
    // wave2 T4: scrub the read_to_string SCRATCH buffer (it may hold secret
    // material — phrase/entropy/passphrase piped via `=-`). Return type stays
    // `String`: every secret-class caller already wraps the returned value, and
    // narrowing to `Zeroizing<String>` would double-wrap / type-mismatch the 42
    // reader call sites (stdin-reader-transient-buf-zeroizing).
    // T6a: read through the guarded reader so buffers retired on growth are wiped too.
    let buf = crate::passphrase_input::read_secret_to_end(stdin)
        .map_err(|e| crate::error::read_error("stdin read", e))?;
    Ok(buf.trim().to_string())
}

/// SPEC v0.8 §5.a — stdin reader for passphrase channels. F-687: the one copy
/// lives in [`crate::passphrase_input`], shared by `--passphrase -`; re-exported
/// here for the existing callers.
pub(crate) use crate::passphrase_input::read_stdin_passphrase;

// ============================================================================
// dispatch entry
// ============================================================================

pub fn run<R: Read, W: Write, E: Write>(
    args: &ConvertArgs,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
    no_auto_repair: bool,
) -> Result<u8, ToolkitError> {
    // v0.25.0 §2.B — TTY-conditional auto-fire (mirrors verify_bundle's
    // v0.22.1 D18 contract). See `crate::repair::resolve_no_auto_repair` for
    // the full public-API contract: `MNEMONIC_FORCE_TTY={0,1}` forces the
    // gate; unset → runtime `is_terminal()` detection. Computed once at
    // function entry and threaded to the downstream auto-fire call so
    // piped consumers (no TTY) see the typed decode error instead of
    // the repair short-circuit (which exits with the repair's own status).
    let effective_no_auto_repair = crate::repair::resolve_no_auto_repair(no_auto_repair);

    // SPEC v0.9.0 §1 item 1 — argv-leakage closure (advisories first).
    // v0.26.0 §I1 fold: emit BEFORE `@env:` sentinel resolution so
    // sentinel-bearing flag values are skipped.
    crate::passphrase_input::making_verb();
    emit_secret_in_argv_advisories(args, stderr);
    // F-687: the `--passphrase` value as written, before `@env:` resolution —
    // a variable whose VALUE is `-` is that literal passphrase, not stdin.
    let pp_argv: Option<&str> = args.passphrase.as_deref();
    // F-687b: the same, for `--bip38-passphrase` (`-` = stdin, `@env:` = env).
    let bip38_argv: Option<&str> = args.bip38_passphrase.as_deref();
    // bh-tk-I5 (R-1): whether `--from` reads stdin is decided from the value as
    // written, before `@env:` resolution — a variable whose value is `-` is that
    // literal value, not stdin.
    let from_dash_as_written: Vec<bool> = args.from.iter().map(|f| f.value == "-").collect();

    // v0.26.0 §3 — resolve `@env:<VAR>` sentinels before downstream
    // consumption.
    let env_resolved_owned;
    let args: &ConvertArgs = if needs_env_sentinel_resolution(args) {
        env_resolved_owned = resolve_env_sentinels(args)?;
        &env_resolved_owned
    } else {
        args
    };

    // 1) Single-from-value constraint (§5).
    let mut primaries: Vec<(&FromInput, bool)> = args
        .from
        .iter()
        .zip(from_dash_as_written.iter().copied())
        .filter(|(f, _)| !f.node.is_side_input_only())
        .collect();
    if primaries.is_empty() {
        return Err(ToolkitError::Usage(
            "--from requires at least one primary value-bearing node (phrase, entropy, xpub, xprv, wif, ms1, mk1)".into(),
        ));
    }
    if primaries.len() > 1 {
        return Err(ToolkitError::Usage(format!(
            "--from accepts at most one primary value-bearing node in v0.6; got {} ({})",
            primaries.len(),
            primaries
                .iter()
                .map(|(f, _)| f.node.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        )));
    }
    let (primary, primary_dash_as_written) = primaries.pop().unwrap();

    // 2.a) SPEC v0.8 §5.a + v0.9.0 §1 — single-stdin-per-invocation. The
    // three potential stdin consumers (`--passphrase-stdin`,
    // `--bip38-passphrase-stdin`, `--from <node>=-`) are pairwise mutually
    // exclusive; clap-level locks cover `--{,bip38-}passphrase-stdin`
    // against their inline counterparts, runtime locks cover the
    // stdin-vs-stdin cases below.
    let primary_uses_stdin = primary_dash_as_written;
    // F-687: `--passphrase -` reads stdin exactly as `--passphrase-stdin`.
    let pp_reads_stdin = crate::passphrase_input::reads_stdin(pp_argv, args.passphrase_stdin);
    let pp_spelling = crate::passphrase_input::stdin_spelling(args.passphrase_stdin);
    if pp_reads_stdin && primary_uses_stdin {
        return Err(ToolkitError::Usage(format!(
            "{pp_spelling} cannot coexist with --from <node>=- (a single stdin cannot serve both); use --passphrase @env:VAR instead",
        )));
    }
    let bip38_reads_stdin =
        crate::passphrase_input::reads_stdin(bip38_argv, args.bip38_passphrase_stdin);
    let bip38_spelling = crate::passphrase_input::stdin_spelling_for(
        &crate::passphrase_input::BIP38_PASSPHRASE,
        args.bip38_passphrase_stdin,
    );
    if bip38_reads_stdin && primary_uses_stdin {
        return Err(ToolkitError::Usage(format!(
            "{bip38_spelling} cannot coexist with --from <node>=- (a single stdin cannot serve both); use --bip38-passphrase @env:VAR instead",
        )));
    }
    if pp_reads_stdin && bip38_reads_stdin {
        return Err(ToolkitError::Usage(format!(
            "{pp_spelling} and {bip38_spelling} cannot both be set (single stdin per invocation); pick the channel that needs the NULL-byte-preserving route",
        )));
    }
    // Steps 3-5 judge the command line alone (R2: a usage error exits 64
    // before any input is read), so they run before stdin is read.
    // 3) Parse `--to`.
    let mut targets: Vec<NodeType> = Vec::new();
    for chunk in &args.to {
        for tok in chunk.split(',') {
            let t = tok.trim();
            if t.is_empty() {
                return Err(ToolkitError::Usage(format!(
                    "--to value contains an empty token; got {:?}",
                    chunk
                )));
            }
            let n = NodeType::from_token(t).ok_or_else(|| {
                ToolkitError::Usage(format!(
                    "unknown --to node {:?}; expected one of: phrase, entropy, xpub, xprv, wif, fingerprint, path, ms1, mk1, bip38, minikey, electrum-phrase, address",
                    t
                ))
            })?;
            // NB: `seedqr` is intentionally absent from the `--to`
            // PossibleValuesParser list (L207) — it is an INPUT-only node
            // (`--from seedqr=`), so clap rejects `--to seedqr` at parse-time
            // (clap's raw exit 2 is remapped to exit 64 / EX_USAGE by the
            // sysexits main wrapper). Emitting a SeedQR digit-string is the
            // job of `mnemonic seedqr encode`.
            targets.push(n);
        }
    }
    if targets.is_empty() {
        return Err(ToolkitError::Usage(
            "--to requires at least one node".into(),
        ));
    }

    // SPEC_convert_phrase_out_dir §2.1 — `(Phrase, Phrase)` is admitted only
    // under `--phrase-out-dir` (it re-renders the typed words canonically);
    // without the flag the identity-barrier refusal stays byte-identical.
    let out_dir: Option<&std::path::Path> = args.phrase_out_dir.as_deref();

    // 4) §3 refusal pre-check.
    for &t in &targets {
        if out_dir.is_some() && primary.node == NodeType::Phrase && t == NodeType::Phrase {
            continue;
        }
        if let Some(e) = classify_edge(primary.node, t) {
            return Err(e);
        }
    }

    // 5) §4 WIF + --path guard.
    if primary.node == NodeType::Wif && args.path.is_some() {
        return Err(refusal_wif_with_path());
    }

    // 5.0a) Ruling R4: `--path` must be read by at least one requested target.
    if args.path.is_some() && !targets.iter().any(|&t| reads_path(primary.node, t)) {
        return Err(refusal_path_unused());
    }

    // 5.0b) Ruling R3: a non-zero `--account` is refused together with `--path`.
    if args.path.is_some() && args.account != 0 {
        return Err(refusal_account_with_path());
    }

    // 5.0c) A non-zero `--account` must be read by at least one requested target.
    if args.account != 0 && !targets.iter().any(|&t| reads_account(primary.node, t)) {
        return Err(refusal_account_unused());
    }

    // 5.0d) A known purpose with a hardening mark lost (the shell took the `'`).
    // A path that does not parse is refused where it is used.
    if let Some(Ok(path)) = args.path.as_deref().map(parse_literal_path) {
        crate::key_claims::check_purpose_mark(
            &path,
            args.path_exact,
            "",
            primary.node == NodeType::Xpub,
        )?;
    }

    // 5.a) SPEC §11.a — `--xpub-prefix` (non-default) requires explicit `--network`.
    if let Some(prefix) = args.xpub_prefix {
        if !prefix.is_default() && args.network.is_none() {
            return Err(refusal_xpub_prefix_no_network());
        }
    }

    // 5.b) SPEC v0.7 §12 + v0.8 §12.b — BIP-38 edges require some passphrase
    //      (`--passphrase`, `--passphrase-stdin`, or `--bip38-passphrase`).
    let bip38_edge =
        primary.node == NodeType::Bip38 || targets.iter().any(|t| *t == NodeType::Bip38);
    // Whether each passphrase channel will be set, judged from argv (the
    // values themselves are read below).
    let pp_given = pp_reads_stdin || args.passphrase.is_some();
    let bip38_pp_given = bip38_reads_stdin || args.bip38_passphrase.is_some();
    if bip38_edge && !pp_given && !bip38_pp_given {
        return Err(refusal_bip38_no_passphrase());
    }

    // 5.c) R2 (review I6): the per-target setting checks `compute_outputs`
    //      makes, run here so they exit 64 before any input is read.
    precheck_target_settings(primary.node, &targets, args, bip38_pp_given)?;

    // 5.d) SPEC_convert_phrase_out_dir §2.5 — `--phrase-out-dir` refusals,
    //      before anything is computed or written. Exit-code spec: the flag
    //      combinations are judged from argv (64, test 1); a directory that is
    //      missing or not a directory is a system failure (32, test 2). A
    //      passphrase that is given but empty is an input value, checked
    //      once the passphrase is read (below).
    if let Some(dir) = out_dir {
        if !targets.contains(&NodeType::Phrase) {
            return Err(ToolkitError::Usage(
                "--phrase-out-dir needs --to phrase (it saves the phrase output to a file)".into(),
            ));
        }
        if args.name_with_passphrase_fp && !pp_given {
            return Err(ToolkitError::Usage(NAME_WITH_PP_FP_NEEDS_PASSPHRASE.into()));
        }
        crate::phrase_file::check_dir(dir)?;
        if let Some(w) = crate::phrase_file::dir_writable_warning(dir) {
            let _ = writeln!(stderr, "{w}");
        }
    }

    // cycle-14 (L22): wrap the stdin/argv passphrase secret in Zeroizing so it
    // scrubs on drop (these handler-scope locals linger for the whole run() and
    // are mlock-pinned below — mlock prevents swap-out but does NOT scrub).
    // `args.passphrase` is already `@env:`-resolved (above); `pp_argv` is the
    // value as the operator wrote it, which is what decides stdin-vs-literal.
    let effective_passphrase: Option<zeroize::Zeroizing<String>> = if pp_reads_stdin {
        Some(zeroize::Zeroizing::new(read_stdin_passphrase(stdin)?))
    } else {
        args.passphrase.clone().map(zeroize::Zeroizing::new)
    };

    // SPEC_convert_phrase_out_dir §2.5 — the passphrase was given on argv
    // (checked above) but its value is empty: an input that cannot serve the
    // verb (spec test 6, exit 2).
    if args.name_with_passphrase_fp
        && out_dir.is_some()
        && effective_passphrase.as_deref().is_none_or(|p| p.is_empty())
    {
        return Err(ToolkitError::BadInput(
            NAME_WITH_PP_FP_NEEDS_PASSPHRASE.into(),
        ));
    }

    // What convert derives from a BIP-39 passphrase is paid to or built on: an
    // unfit passphrase is refused (spec 6j J4) when an output, or the
    // `--name-with-passphrase-fp` file name, is derived from it.
    let uses_bip39_passphrase = matches!(
        primary.node,
        NodeType::Seedqr | NodeType::Phrase | NodeType::Entropy
    ) && (args.name_with_passphrase_fp
        || targets.iter().any(|t| {
            matches!(
                t,
                NodeType::Xpub
                    | NodeType::Xprv
                    | NodeType::Fingerprint
                    | NodeType::Wif
                    | NodeType::Address
                    | NodeType::Bip38
            )
        }));
    let pp_origin = crate::passphrase_input::origin(pp_argv, args.passphrase_stdin);
    let pp_text = effective_passphrase.as_deref().map_or("", String::as_str);
    if uses_bip39_passphrase {
        crate::passphrase_input::refuse_unfit(pp_origin.as_ref(), args.passphrase_exact, pp_text)?;
    } else if bip38_edge {
        crate::passphrase_input::warn_unseen(pp_origin.as_ref(), pp_text, stderr);
    }

    // SPEC v0.9.0 §1 item 1 — `--bip38-passphrase-stdin` populates the
    // BIP-38 Scrypt passphrase channel from stdin (preserves NULLs).
    let effective_bip38_passphrase: Option<zeroize::Zeroizing<String>> = if bip38_reads_stdin {
        Some(zeroize::Zeroizing::new(
            crate::passphrase_input::read_stdin_secret(
                &crate::passphrase_input::BIP38_PASSPHRASE,
                stdin,
            )?,
        ))
    } else {
        args.bip38_passphrase.clone().map(zeroize::Zeroizing::new)
    };

    // 2.b) Stdin if `--from <node>=-`.
    let primary_value: zeroize::Zeroizing<String> = if primary_uses_stdin {
        if primary.node.is_argv_secret_bearing() {
            crate::passphrase_input::read_seed_input(stdin)?
        } else {
            zeroize::Zeroizing::new(read_stdin_to_string(stdin)?)
        }
    } else {
        zeroize::Zeroizing::new(primary.value.clone())
    };

    // Cycle B Phase 3a Site 1 — pin secret-bearing heap pages for the
    // remainder of the handler scope. convert.rs has no apply_stdin_substitutions;
    // instead three local secret-bearing String bindings (effective_passphrase,
    // effective_bip38_passphrase, primary_value) are populated above. Pin
    // each post-binding so the pin covers the actual secret bytes consumed
    // downstream (per SPEC §4 P3a + per-handler anchor lock).
    let _pin_pp = effective_passphrase
        .as_ref()
        .map(|s| mnemonic_toolkit::mlock::pin_pages_for(s.as_bytes()));
    let _pin_bip38 = effective_bip38_passphrase
        .as_ref()
        .map(|s| mnemonic_toolkit::mlock::pin_pages_for(s.as_bytes()));
    let _pin_primary = mnemonic_toolkit::mlock::pin_pages_for(primary_value.as_bytes());

    // 6) §8 --passphrase warning when not on PBKDF2 edge.
    //    SPEC-A v0.6.1: `Wif` joins the PBKDF2-bearing target set so
    //    `--from phrase --to wif --passphrase x` does NOT spuriously
    //    fire the ignored-passphrase warning (phrase → seed → master
    //    → derive at path → leaf privkey → WIF traverses PBKDF2).
    // v0.31.6 — Seedqr decodes to a BIP-39 phrase, so it traverses the
    // same PBKDF2 (phrase → seed) path as Phrase for derivation targets.
    let edge_uses_pbkdf2 = matches!(
        primary.node,
        NodeType::Seedqr | NodeType::Phrase | NodeType::Entropy
    ) && targets.iter().any(|t| {
        matches!(
            t,
            NodeType::Xpub
                | NodeType::Xprv
                | NodeType::Fingerprint
                | NodeType::Wif
                | NodeType::Address
        )
    });
    // SPEC v0.7 §12 — BIP-38 uses Scrypt (not PBKDF2) but the passphrase IS
    // meaningful; suppress the "ignored" warning for BIP-38 edges.
    // SPEC_convert_phrase_out_dir §2.4 — `--name-with-passphrase-fp` uses the
    // passphrase for the file name's second fingerprint.
    let edge_uses_passphrase = edge_uses_pbkdf2 || bip38_edge || args.name_with_passphrase_fp;
    if effective_passphrase.is_some() && !edge_uses_passphrase {
        let _ = writeln!(
            stderr,
            "warning: --passphrase ignored on this edge (not a PBKDF2-bearing conversion)",
        );
    }
    // SPEC v0.8 §12.b — `--bip38-passphrase` is BIP-38-only; warn if supplied
    // on a non-BIP-38 edge.
    if effective_bip38_passphrase.is_some() && !bip38_edge {
        let _ = writeln!(
            stderr,
            "warning: --bip38-passphrase ignored on this edge (no BIP-38 source/target)",
        );
    }
    warn_unused_flags(args, primary.node, &targets, stderr);

    // Before the network rule, whose advice for this key ends in a refusal too.
    if primary.node == NodeType::Wif
        && targets.contains(&NodeType::Bip38)
        && PrivateKey::from_wif(&primary_value)
            .is_ok_and(|k| k.network == bitcoin::NetworkKind::Test)
    {
        return Err(ToolkitError::BadInput(
            "--from wif: this is a test-network key, and BIP-38 has no form for a test-network \
             key. Nothing was written."
                .into(),
        ));
    }

    // 7.b) The network rule (Spec B unit 8a, R8a.3-R8a.5, R8a.13-R8a.17,
    // R8a.24): a key source's version against the run (every `--to`, N4), an
    // mk1's own origin coin type against its key, a seed's `--path` coin type
    // against the run. Before any output and before step 7's advisory.
    let rule_run = crate::network_rule::RunNet::from_opt(args.network);
    {
        let sources = convert_network_sources(primary.node, &primary_value, args.path.as_deref());
        let mut input =
            crate::network_rule::Input::new(rule_run, sources, crate::network_rule::Thing::Key);
        // A seed typed now names no network (N6); no other input of convert
        // is read as a kept artifact without a network (reading in the plan's
        // implementation notes).
        input.reads_kept = false;
        input.seed_only = true;
        input.accept_coin_type = args.accept_coin_type_mismatch;
        crate::network_rule::enforce(&input, stderr)?;
    }

    // 7) §2 wif→xpub sentinel warning (chain-code zeroed; not BIP-32 derivable).
    if primary.node == NodeType::Wif && targets.iter().any(|t| *t == NodeType::Xpub) {
        let _ = writeln!(
            stderr,
            "warning: wif → xpub emits a depth-0 sentinel with a zeroed chain code; this xpub is not BIP-32 derivable",
        );
    }

    // 8) Compute outputs. cycle-14 (L22): Deref Zeroizing<String> → &str for
    // the compute_outputs &str params (no behavior change).
    let pbkdf2_passphrase = effective_passphrase
        .as_deref()
        .map(String::as_str)
        .unwrap_or("");
    let bip38_passphrase = effective_bip38_passphrase.as_deref().map(String::as_str);
    let computed = compute_outputs(
        primary.node,
        &primary_value,
        &targets,
        args,
        pbkdf2_passphrase,
        bip38_passphrase,
    );
    let (mut outputs, input_variant, electrum_seed_version, path_hint, phrase_language) =
        match computed {
            Ok(o) => o,
            Err(orig) => {
                // v0.22.0 auto-fire — on Ms1 / Mk1 sibling-codec decode failures,
                // attempt BCH correction and short-circuit with the repair's status on success.
                // Falls through to typed `orig` if repair fails or the original
                // error wasn't a decode-class failure. Per D6 / §2.5 standalone
                // `repair` subcommand ignores --no-auto-repair; here we honor it.
                // v0.25.0 §2.B — use `effective_no_auto_repair` (TTY-aware) so
                // piped invocations skip auto-fire by default; see top-of-fn.
                if !effective_no_auto_repair {
                    let repair_kind = match primary.node {
                        NodeType::Ms1 => Some(crate::repair::CardKind::Ms1),
                        NodeType::Mk1 => Some(crate::repair::CardKind::Mk1),
                        _ => None,
                    };
                    let is_codec_decode_err =
                        matches!(&orig, ToolkitError::MsCodec(_) | ToolkitError::MkCodec(_));
                    if let (Some(kind), true) = (repair_kind, is_codec_decode_err) {
                        let chunks: Vec<String> = if kind == crate::repair::CardKind::Mk1 {
                            primary_value
                                .split_whitespace()
                                .map(|s| s.to_string())
                                .collect()
                        } else {
                            // cycle-14 (L22): Deref Zeroizing<String> → owned String
                            // so both arms unify to Vec<String> (no behavior change).
                            vec![primary_value.to_string()]
                        };
                        // try_repair_and_short_circuit is always-Err on
                        // repair-success; `?` propagates RepairShortCircuit
                        // (the repair's status) up to main.rs's special-case. v0.22.1 D20:
                        // pass `args.json` so the auto-fire emits a JSON
                        // envelope on stdout when the caller expected JSON.
                        crate::repair::try_repair_and_short_circuit(
                            kind, &chunks, stdout, stderr, args.json,
                        )?;
                    }
                }
                return Err(orig);
            }
        };

    // v0.37.11 — non-English BIP-39 wordlist advisory (path A of the `mnem`
    // footgun): a language-agnostic target — raw entropy OR an ms1 card — drops
    // the wordlist language (carries only the entropy bytes). Placed AFTER
    // compute_outputs succeeds so a malformed phrase errors before advising;
    // derived-key targets (xpub/xprv/wif/fingerprint) bake the language in and
    // do not fire. Two distinct forms → at most one advisory per form present.
    if targets.contains(&NodeType::Entropy) {
        // An ms1 card names its own language, which wins over the flag.
        let language = phrase_language
            .and_then(|l| crate::language::wire_code_to_cli(crate::language::bip39_to_wire_code(l)))
            .or(args.language)
            .unwrap_or_default();
        if let Some(msg) = crate::language::non_english_seed_advisory(language, "raw entropy") {
            let _ = writeln!(stderr, "{msg}");
        }
    }
    // ms mnem Phase 3 Step 6: suppress the ms1-target advisory when the emitted
    // card is a self-describing `mnem` card (non-English source → mnem → no language
    // loss). After Step 5, a non-English source ALWAYS emits `mnem` for the ms1
    // target, so the advisory is suppressed when language != English.
    // Keep the advisory for `Entropy` target (entropy output is always language-losing).
    if targets.contains(&NodeType::Ms1) {
        let run_lang = args.language.unwrap_or_default();
        // emits_mnem: non-English phrase/entropy → mnem card (self-describing, no loss).
        let emits_mnem = run_lang != crate::language::CliLanguage::English;
        if !emits_mnem {
            if let Some(msg) = crate::language::non_english_seed_advisory(run_lang, "an ms1 card") {
                let _ = writeln!(stderr, "{msg}");
            }
        }
    }

    // SPEC v0.6.1 §11 + v0.6.2 §5.5.a — informational note when SLIP-0132 input was normalized.
    if let Some(variant) = input_variant {
        let _ = writeln!(
            stderr,
            "{}",
            crate::slip0132::render_slip0132_info_line(variant)
        );
    }

    // C6 (v0.58.1) — path-implied SLIP-0132 hint when reading an mk1 card whose
    // origin path conventionally implies a non-neutral variant. Stdout stays the
    // neutral xpub; this only points at `--xpub-prefix`. Suppressed when the user
    // already chose a form (`--xpub-prefix` present, including explicit-neutral).
    if args.xpub_prefix.is_none() {
        if let Some(prefix) = path_hint {
            let _ = writeln!(
                stderr,
                "{}",
                crate::slip0132::render_path_implied_hint(prefix)
            );
        }
    }

    // SPEC v0.8 §14 — Electrum decode emits detected SeedVersion to stderr.
    if let Some(version) = electrum_seed_version {
        let _ = writeln!(
            stderr,
            "note: detected Electrum SeedVersion {} ({})",
            version.label(),
            match version {
                SeedVersion::Standard => "standard",
                SeedVersion::Segwit => "segwit",
                SeedVersion::Standard2FA => "standard-2fa",
                SeedVersion::Segwit2FA => "segwit-2fa",
            },
        );
    }

    // 8.a) SPEC §11.a — apply --xpub-prefix to xpub-typed outputs. The flag
    //      is silently ignored when no xpub target is present (per §11.a).
    if let Some(prefix) = args.xpub_prefix {
        if !prefix.is_default() {
            // §5.a refusal already enforced --network presence above; safe to
            // unwrap_or default for the swap-target lookup.
            let network = args.network.unwrap_or(CliNetwork::Mainnet);
            for (node, value) in outputs.iter_mut() {
                if *node == NodeType::Xpub {
                    let xpub = bip32::Xpub::from_str(value)
                        .map_err(|e| ToolkitError::Bitcoin(BitcoinErrorKind::Bip32(e)))?;
                    // M14: the network rule (step 7.b) refused a key source
                    // of another class than the run, so this xpub agrees.
                    *value = apply_xpub_prefix(&xpub, prefix, network);
                }
            }
        }
    }

    // 8.b) SPEC_convert_phrase_out_dir §2.2 — the file write (or the "already
    //      saved" verdict) happens before a single stdout byte. The phrase
    //      leaves `outputs`, so it is never printed and the stdout
    //      private-material advisory below no longer counts it.
    let saved = match out_dir {
        Some(dir) => Some(save_phrase_file(
            dir,
            &mut outputs,
            phrase_language,
            args.name_with_passphrase_fp.then_some(pbkdf2_passphrase),
            crate::phrase_file::Faults::default(),
            stderr,
        )?),
        None => None,
    };

    // 9) Emit.
    if args.json {
        // v0.34.5: redact via the WIDER `is_argv_secret_bearing` (adds MiniKey,
        // a Casascius private-key carrier) so `--from minikey= --json` does not
        // echo the private key in `from_value`. Closes `convert-minikey-stdout-redaction`.
        let from_value = if primary.node.is_argv_secret_bearing() {
            None
        } else {
            Some(primary_value.as_str())
        };
        let mut entries: Vec<ConvertJsonEntry> = outputs
            .iter()
            .map(|(node, value)| ConvertJsonEntry {
                node: node.as_str(),
                value: Some(value.clone()),
                path: None,
                already_saved: None,
            })
            .collect();
        // One phrase entry however many times `--to phrase` was given, at the
        // first phrase target's position; schema "2" only under the flag.
        if let Some(sv) = &saved {
            entries.insert(
                sv.index.min(entries.len()),
                ConvertJsonEntry {
                    node: NodeType::Phrase.as_str(),
                    value: None,
                    path: Some(sv.path.clone()),
                    already_saved: Some(sv.already_saved),
                },
            );
        }
        let env = ConvertJson {
            schema_version: if saved.is_some() { "2" } else { "1" },
            from_node: primary.node.as_str(),
            from_value,
            to: entries,
        };
        serde_json::to_writer(&mut *stdout, &env)
            .map_err(|e| ToolkitError::Io(std::io::Error::from(e)))?;
        writeln!(stdout).map_err(ToolkitError::Io)?;
    } else {
        // mstring display-grouping (SPEC §6): group ONLY the codex32 card outputs
        // (ms1/mk1); xpub/wif/descriptor/etc. emit raw. --json stays unbroken.
        for (node, value) in &outputs {
            let rendered = match node {
                NodeType::Ms1 | NodeType::Mk1 => crate::display_grouping::render_grouped(
                    value,
                    args.group_size as usize,
                    args.separator,
                ),
                _ => value.clone(),
            };
            writeln!(stdout, "{}: {}", node.as_str(), rendered).map_err(ToolkitError::Io)?;
        }
    }

    // 10) §7 output-class advisory. Map each output NodeType to its class
    // (P if argv-secret-bearing, None if side-input-only like path/fingerprint,
    // W otherwise) and emit the worst. All-inert → no line (None).
    let classes: Vec<crate::secret_advisory::OutputClass> = outputs
        .iter()
        .filter_map(|(n, _)| convert_target_class(*n))
        .collect();
    if let Some(c) = crate::secret_advisory::worst_class_on_stdout(&classes) {
        if c == crate::secret_advisory::OutputClass::PrivateKeyMaterial {
            // N12: secret output can only come from secret input here.
            crate::network_rule::record_secret_run(rule_run, true, true);
        }
        crate::secret_advisory::emit_output_class_advisory(c, stderr);
    }
    if let Some(note) = child_key_note(primary.node, &targets, args.path.as_deref()) {
        writeln!(stderr, "{note}").map_err(ToolkitError::Io)?;
    }

    Ok(0)
}

/// What to say when a private key below an account leaves the seed: with the
/// public key above it, a child made by a step that is not hardened gives the
/// private key above it (BIP-32, "Implications"). `None` for any other run.
fn child_key_note(from: NodeType, targets: &[NodeType], path: Option<&str>) -> Option<String> {
    use NodeType::*;
    let private = targets.iter().any(|t| matches!(t, Wif | Bip38 | Xprv));
    if !private || !targets.iter().any(|&t| reads_path(from, t)) {
        return None;
    }
    let path = parse_literal_path(path?).ok()?;
    let steps: &[bip32::ChildNumber] = path.as_ref();
    if !steps.last()?.is_normal() {
        return None;
    }
    let kept = steps
        .iter()
        .rposition(|s| s.is_hardened())
        .map_or(0, |i| i + 1);
    let above = match kept {
        0 => "m".to_string(),
        _ => format!("m/{}", bip32::DerivationPath::from(&steps[..kept])),
    };
    Some(format!(
        "note: this private key is not the key of one address alone. With the extended public key \
         of {above} it gives the private key of {above}, and so every private key under it: in a \
         wallet with one key, every coin. The mk1 card of {above}, an md1 card with keys and every \
         watch-only wallet made from it hold that public key. Guard this private key as you guard \
         the seed."
    ))
}

/// What `--phrase-out-dir` did, for the JSON envelope.
struct SavedPhrase {
    path: String,
    already_saved: bool,
    /// Position of the first `phrase` target among the outputs.
    index: usize,
}

/// SPEC_convert_phrase_out_dir §3/§4: take the `phrase` outputs out of
/// `outputs`, name the file, write it (never replacing anything) and report on
/// stderr. `passphrase` is `Some` only under `--name-with-passphrase-fp`.
fn save_phrase_file<E: Write>(
    dir: &std::path::Path,
    outputs: &mut Vec<Output>,
    language: Option<bip39::Language>,
    passphrase: Option<&str>,
    faults: crate::phrase_file::Faults,
    stderr: &mut E,
) -> Result<SavedPhrase, ToolkitError> {
    use crate::phrase_file;
    let index = outputs
        .iter()
        .position(|(n, _)| *n == NodeType::Phrase)
        .ok_or_else(|| ToolkitError::Internal("--phrase-out-dir needs --to phrase".into()))?;
    let mut words: Option<zeroize::Zeroizing<String>> = None;
    let mut kept = Vec::with_capacity(outputs.len());
    for (n, v) in outputs.drain(..) {
        if n == NodeType::Phrase {
            let v = zeroize::Zeroizing::new(v);
            if words.is_none() {
                words = Some(v);
            }
        } else {
            kept.push((n, v));
        }
    }
    *outputs = kept;
    let words = words.expect("index found a phrase output");
    let _pin_words = mnemonic_toolkit::mlock::pin_pages_for(words.as_bytes());
    let language = language.ok_or_else(|| {
        ToolkitError::Internal("--phrase-out-dir: no wordlist for the phrase output".into())
    })?;

    // §3: the fingerprints are of the words actually written.
    let fp = crate::derive_slot::master_fingerprint_of_words(&words, language, "")?;
    let fp_pass = match passphrase {
        Some(p) => Some(crate::derive_slot::master_fingerprint_of_words(
            &words, language, p,
        )?),
        None => None,
    };
    let suffix = (language != bip39::Language::English)
        .then(|| crate::language::wire_code_to_cli(crate::language::bip39_to_wire_code(language)))
        .flatten()
        .and_then(|l| clap::ValueEnum::to_possible_value(&l))
        .map(|v| v.get_name().to_string());
    let (date, note) = phrase_file::today();
    if let Some(n) = note {
        let _ = writeln!(stderr, "{n}");
    }
    let name = phrase_file::file_name(&date, &fp, fp_pass.as_deref(), suffix.as_deref());
    for n in phrase_file::stale_copy_notes(dir, &fp, &name) {
        let _ = writeln!(stderr, "{n}");
    }

    // §4: the words as rust-bip39 renders them, then one `\n`.
    let mut bytes: zeroize::Zeroizing<Vec<u8>> =
        zeroize::Zeroizing::new(Vec::with_capacity(words.len() + 1));
    bytes.extend_from_slice(words.as_bytes());
    bytes.push(b'\n');
    let _pin_bytes = mnemonic_toolkit::mlock::pin_pages_for(&bytes);

    let outcome = phrase_file::write_new(dir, &name, &bytes, faults)?;
    let path = dir.join(&name);
    let (already_saved, mode) = match outcome {
        phrase_file::Outcome::Written { mode, leftover } => {
            let _ = match &fp_pass {
                None => writeln!(
                    stderr,
                    "saved phrase to {} (fingerprint {fp}, without passphrase)",
                    path.display()
                ),
                Some(fpp) => writeln!(
                    stderr,
                    "saved phrase to {} (fingerprint {fp} without passphrase, {fpp} with it)",
                    path.display()
                ),
            };
            if let Some(t) = leftover {
                let _ = writeln!(
                    stderr,
                    "warning: could not remove the temporary copy {}; delete it (it holds the words)",
                    t.display()
                );
            }
            (false, mode)
        }
        phrase_file::Outcome::AlreadySaved { mode } => {
            let _ = writeln!(stderr, "already saved: {}", path.display());
            (true, mode)
        }
    };
    if let Some(w) = phrase_file::permissions_warning(phrase_file::Platform::current(), mode, &path)
    {
        let _ = writeln!(stderr, "{w}");
    }
    Ok(SavedPhrase {
        path: path.display().to_string(),
        already_saved,
        index,
    })
}

/// The network-rule sources of a convert input (Spec B unit 8a): `--from
/// xpub=`/`xprv=`/`mk1=` is a key (`--from xpub`, ...; an mk1 carries its own
/// origin coin), `--from wif=` a WIF, and a seed with `--path` a coin with no
/// key (`the path <p> given with --path`). A value that does not decode is no
/// source: compute reports it as today.
fn convert_network_sources(
    node: NodeType,
    value: &str,
    path: Option<&str>,
) -> Vec<crate::network_rule::Source> {
    use crate::network_rule::{key_coin, mk1_key_source, KeySource, PathWho, Source, Who};
    let value = value.trim();
    match node {
        NodeType::Xpub | NodeType::Xprv => {
            let who = format!("--from {}", node.as_str());
            KeySource::from_text(Who::plain(who), value, vec![])
                .map(Source::Key)
                .into_iter()
                .collect()
        }
        NodeType::Mk1 => {
            let cleaned: String = value.chars().filter(|c| *c != '-' && *c != ',').collect();
            let tokens: Vec<&str> = cleaned.split_whitespace().collect();
            mk_codec::decode(&tokens)
                .ok()
                .map(|card| Source::Key(mk1_key_source(Who::plain("--from mk1"), &card)))
                .into_iter()
                .collect()
        }
        NodeType::Wif => {
            // Only the version byte is kept; the decoded buffer is scrubbed.
            let data = bitcoin::base58::decode_check(value).map(zeroize::Zeroizing::new);
            match data.as_ref().ok().and_then(|d| d.first()) {
                Some(128) => vec![Source::Wif {
                    class: crate::network_rule::Class::Main,
                    version: 128,
                }],
                Some(239) => vec![Source::Wif {
                    class: crate::network_rule::Class::Test,
                    version: 239,
                }],
                _ => vec![],
            }
        }
        NodeType::Phrase
        | NodeType::Seedqr
        | NodeType::Entropy
        | NodeType::Ms1
        | NodeType::ElectrumPhrase => path
            .and_then(|p| bitcoin::bip32::DerivationPath::from_str(p).ok())
            .and_then(|p| key_coin(PathWho::Flag("--path".into()), &p))
            .map(Source::Coin)
            .into_iter()
            .collect(),
        _ => vec![],
    }
}

/// Map a convert output NodeType to its advisory class.
/// Returns None for side-input-only nodes (Path, Fingerprint) that are
/// never "output" artifacts in the watch-only/private sense.
fn convert_target_class(t: NodeType) -> Option<crate::secret_advisory::OutputClass> {
    if t.is_argv_secret_bearing() {
        Some(crate::secret_advisory::OutputClass::PrivateKeyMaterial)
    } else if t.is_side_input_only() {
        None
    } else {
        Some(crate::secret_advisory::OutputClass::WatchOnly)
    }
}

// ============================================================================
// edge dispatch
// ============================================================================

type Output = (NodeType, String);

// SPEC v0.8 §12.b — `pbkdf2_passphrase` feeds BIP-39 PBKDF2 (mnemonic extension);
// resolved upstream from `--passphrase` or stdin (`--passphrase-stdin`).
// `bip38_passphrase` is `Some` only when the user passed `--bip38-passphrase`.
// Edge-specific fallback rules: composite `(phrase|entropy, bip38)` does NOT
// fall back to `pbkdf2_passphrase` (BREAKING CHANGE); direct `(wif, bip38)` /
// `(bip38, wif)` falls back when unset.
//
// Return-shape tuple decoded as `ComputeOutputsResult` below.
// 4th element (C6): the SLIP-0132 variant the source mk1 card's path conventionally
// implies, when `--to xpub` was requested and the path is non-neutral. `run()`
// renders it as a stderr hint (stdout stays the neutral xpub).
// 5th element: the wordlist a `phrase` output is written in (the ms1 Mnem
// card's wire language wins over `--language`), for `--phrase-out-dir`.
type ComputeOutputsResult = (
    Vec<Output>,
    Option<&'static str>,
    Option<SeedVersion>,
    Option<crate::slip0132::XpubPrefix>,
    Option<bip39::Language>,
);

fn compute_outputs(
    from: NodeType,
    value: &str,
    targets: &[NodeType],
    args: &ConvertArgs,
    pbkdf2_passphrase: &str,
    bip38_passphrase: Option<&str>,
) -> Result<ComputeOutputsResult, ToolkitError> {
    use NodeType::*;
    let language = args.language.unwrap_or_default();
    let network = args.network.unwrap_or(CliNetwork::Mainnet);
    let secp = Secp256k1::new();

    match from {
        Seedqr | Phrase | Entropy => {
            // BIP-39 source — derive once, project. v0.31.6: Seedqr decodes
            // its digit-string to a BIP-39 phrase, then folds into the same
            // entropy-projection path. Unlike (Phrase, Phrase), the
            // (Seedqr, Phrase) edge IS permitted (the canonical decode).
            // SAFETY: third-party-blocked — `bip39::Mnemonic` has no
            // Drop+Zeroize; tracked by FOLLOWUP
            // `rust-bip39-mnemonic-zeroize-upstream`.
            let entropy: zeroize::Zeroizing<Vec<u8>> = match from {
                Seedqr => {
                    let phrase = mnemonic_toolkit::seedqr::decode(value).map_err(|e| {
                        ToolkitError::BadInput(format!("seedqr: convert: decode: {e}"))
                    })?;
                    let m = Mnemonic::parse_in(language.into(), &phrase)
                        .map_err(ToolkitError::Bip39)?;
                    // F-579: not `m.to_entropy()`, which re-detects the
                    // language and panics on an English/French-ambiguous phrase.
                    crate::derive_slot::entropy_in_language(&m, language.into())
                }
                Phrase => {
                    // SAFETY: third-party-blocked — `bip39::Mnemonic` has no
                    // Drop+Zeroize; FOLLOWUP `rust-bip39-mnemonic-zeroize-upstream`.
                    let m =
                        Mnemonic::parse_in(language.into(), value).map_err(ToolkitError::Bip39)?;
                    // F-579 (see the seedqr arm).
                    crate::derive_slot::entropy_in_language(&m, language.into())
                }
                _ => zeroize::Zeroizing::new(hex::decode(value).map_err(|e| {
                    ToolkitError::BadInput(format!("--from entropy hex-decode: {e}"))
                })?),
            };

            let needs_derive = targets
                .iter()
                .any(|t| matches!(t, Xpub | Xprv | Fingerprint));
            let derived = if needs_derive && args.path.is_some() {
                // Ruling R1: --path overrides the template path; R2: the
                // fingerprint stays the master fingerprint.
                let path_str = args.path.as_deref().unwrap_or_default();
                let path = parse_literal_path(path_str)?;
                Some(derive_bip32_from_entropy_at_path(
                    &entropy,
                    pbkdf2_passphrase,
                    language.into(),
                    network,
                    &path,
                )?)
            } else if needs_derive {
                // A fingerprint-only request does not read --path (R4), so the
                // refusal names --scheme alone there.
                let reads_path = targets.iter().any(|t| matches!(t, Xpub | Xprv));
                let template = args.template.ok_or_else(|| {
                    ToolkitError::Usage(if reads_path {
                        "--scheme or --path is required for derivation targets (xpub/xprv/fingerprint)"
                            .into()
                    } else {
                        "--scheme is required for --to fingerprint (the master fingerprint; --path is not read)"
                            .into()
                    })
                })?;
                Some(derive_bip32_from_entropy(
                    &entropy,
                    pbkdf2_passphrase,
                    language.into(),
                    network,
                    template,
                    args.account,
                )?)
            } else {
                None
            };

            let mut out = Vec::with_capacity(targets.len());
            for &t in targets {
                let v = match t {
                    Phrase => {
                        // SAFETY: third-party-blocked — `bip39::Mnemonic`
                        // has no Drop+Zeroize;
                        // FOLLOWUP `rust-bip39-mnemonic-zeroize-upstream`.
                        Mnemonic::from_entropy_in(language.into(), &entropy[..])
                            .map_err(ToolkitError::Bip39)?
                            .to_string()
                    }
                    Entropy => hex::encode(&entropy[..]),
                    Xpub => derived.as_ref().unwrap().account_xpub.to_string(),
                    // wave2 T1: read through the controlled string-only escape
                    // hatch (SecretString — redacting Debug, scrub-on-drop);
                    // `.to_string()` yields the SAME bytes the old
                    // `account_xpriv.to_string()` did (byte-identical golden:
                    // tests/cli_convert_happy_paths.rs::entropy_to_xprv_bip84_mainnet).
                    Xprv => derived
                        .as_ref()
                        .unwrap()
                        .account_xpriv
                        .expose_xprv_string()
                        .to_string(),
                    Fingerprint => derived
                        .as_ref()
                        .unwrap()
                        .master_fingerprint
                        .to_string()
                        .to_lowercase(),
                    Ms1 => {
                        // ms mnem Phase 3 Step 5: emit mnem for non-English sources.
                        let ms1_payload = if language == crate::language::CliLanguage::English {
                            ms_codec::Payload::Entr((*entropy).clone())
                        } else {
                            ms_codec::Payload::Mnem {
                                language: crate::language::cli_language_to_wire_code(language),
                                entropy: (*entropy).clone(),
                            }
                        };
                        ms_codec::encode(ms_codec::Tag::ENTR, &ms1_payload)
                            .map_err(ToolkitError::from)?
                    }
                    Wif => {
                        // SPEC-A v0.6.1: phrase/entropy → wif requires explicit
                        // --path. `needs_derive` deliberately does NOT include
                        // Wif, so --scheme is not required for this edge.
                        let path_str = args
                            .path
                            .as_deref()
                            .ok_or_else(refusal_phrase_entropy_to_wif_no_path)?;
                        let path = parse_literal_path(path_str)?;
                        let leaf_xpriv = derive_bip32_at_path(
                            &entropy,
                            pbkdf2_passphrase,
                            language.into(),
                            network,
                            &path,
                        )?;
                        // BIP-32 §4 mandates compressed pubkeys for derived
                        // keys; WIF compression follows the BIP-32 contract.
                        let pk = PrivateKey {
                            compressed: true,
                            network: network.network_kind(),
                            inner: leaf_xpriv.private_key,
                        };
                        pk.to_wif()
                    }
                    Path => {
                        return Err(ToolkitError::Usage(
                            "--to path is informational; not emitted as a value".into(),
                        ))
                    }
                    Seedqr => {
                        unreachable!("--to seedqr is refused at target-parse in convert::run")
                    }
                    Mk1 => unreachable!(
                        "classify_edge intercepts (Phrase|Entropy, Mk1) as one-way barrier"
                    ),
                    Bip38 => {
                        // SPEC v0.7 §12 + v0.8 §12.b — composite phrase/entropy → wif → bip38.
                        // Same --path requirement as the direct phrase→wif edge.
                        // BREAKING (v0.8): on this composite arm `--passphrase`
                        // feeds BIP-39 PBKDF2 only; `--bip38-passphrase` feeds
                        // BIP-38 Scrypt independently.
                        //
                        // cycle-11b L21 — POSITION-BASED refusal. This sub-arm sits
                        // inside the outer `Seedqr | Phrase | Entropy =>` arm, so
                        // reaching it already proves `from ∈ {Seedqr,Phrase,Entropy}`
                        // — no `from`-set test (a written list could drop Seedqr).
                        // When `--bip38-passphrase` is unset, the BIP-38 layer would
                        // silently encrypt with `""` (the `unwrap_or("")` below) and
                        // the "ignored passphrase" warning is suppressed on BIP-38
                        // edges → a silent empty-passphrase card. Refuse fail-closed
                        // BEFORE the empty encrypt. `bip38_passphrase` is the in-scope
                        // `Option<&str>` param (== `effective_bip38_passphrase
                        // .as_deref()`); `.is_none()` (NOT `.is_empty()`) preserves
                        // the explicit `--bip38-passphrase ""` (Some("")) encrypt path.
                        if bip38_passphrase.is_none() {
                            return Err(refusal_composite_bip38_no_bip38_passphrase());
                        }
                        let path_str = args
                            .path
                            .as_deref()
                            .ok_or_else(refusal_phrase_entropy_to_wif_no_path)?;
                        let path = parse_literal_path(path_str)?;
                        let leaf_xpriv = derive_bip32_at_path(
                            &entropy,
                            pbkdf2_passphrase,
                            language.into(),
                            network,
                            &path,
                        )?;
                        let pk = PrivateKey {
                            compressed: true,
                            network: network.network_kind(),
                            inner: leaf_xpriv.private_key,
                        };
                        let wif = pk.to_wif();
                        let scrypt_pp = bip38_passphrase.unwrap_or("");
                        wif.as_str()
                            .encrypt_wif(scrypt_pp)
                            .map_err(map_bip38_error)?
                    }
                    MiniKey => unreachable!("classify_edge intercepts (*, MiniKey) as one-way"),
                    ElectrumPhrase => {
                        // SPEC v0.7 §14 — `(Entropy, ElectrumPhrase)` direct;
                        // `(Phrase, ElectrumPhrase)` is intercepted as sibling
                        // pivot in classify_edge, so this arm is reached only
                        // for from == Entropy.
                        debug_assert_eq!(from, Entropy);
                        let version = args.electrum_version.unwrap_or(SeedVersion::Standard);
                        let wl = args.electrum_language.unwrap_or(ElectrumWordlist::English);
                        electrum::entropy_to_phrase(&entropy, version, wl)
                            .map_err(map_electrum_error)?
                    }
                    Address => {
                        // SPEC v0.7 §10.a — composite phrase/entropy → address.
                        // `--path` is mandatory and applied from MASTER (NOT
                        // relative to a template-derived account xpub), matching
                        // the semantics of the `phrase|entropy → wif` edge:
                        // the user supplies a path that derives directly to the
                        // leaf pubkey. `--script-type` (or `--scheme`-inferred)
                        // selects the address dispatch.
                        let path_str = args.path.as_deref().ok_or_else(refusal_address_no_path)?;
                        let path = parse_literal_path(path_str)?;
                        let script_type = resolve_script_type(args)?;
                        let leaf_xpriv = derive_bip32_at_path(
                            &entropy,
                            pbkdf2_passphrase,
                            language.into(),
                            network,
                            &path,
                        )?;
                        let leaf_xpub = bip32::Xpub::from_priv(&secp, &leaf_xpriv);
                        crate::address_render::render_address_from_xpub(
                            &secp,
                            &leaf_xpub,
                            script_type,
                            network,
                        )
                    }
                };
                out.push((t, v));
            }
            Ok((out, None, None, None, Some(language.into())))
        }
        Xprv => {
            let xprv = bip32::Xpriv::from_str(value)
                .map_err(|e| ToolkitError::Bitcoin(BitcoinErrorKind::Bip32(e)))?;
            let xpub = bip32::Xpub::from_priv(&secp, &xprv);
            let mut out = Vec::with_capacity(targets.len());
            for &t in targets {
                let v = match t {
                    Xpub => xpub.to_string(),
                    Fingerprint => crate::master_fingerprint::of_master_key(&xpub)?.to_string(),
                    _ => {
                        return Err(ToolkitError::BadInput(format!(
                            "--from xprv --to {} is not a defined edge",
                            t.as_str()
                        )))
                    }
                };
                out.push((t, v));
            }
            Ok((out, None, None, None, None))
        }
        Xpub => {
            // SPEC v0.6.1 §11 — accept SLIP-0132 prefix variants on input.
            let (value, input_variant) = normalize_xpub_prefix(value)?;
            let xpub = bip32::Xpub::from_str(&value)
                .map_err(|e| ToolkitError::Bitcoin(BitcoinErrorKind::Bip32(e)))?;
            let mut out = Vec::with_capacity(targets.len());
            for &t in targets {
                let v = match t {
                    Fingerprint => crate::master_fingerprint::of_master_key(&xpub)?.to_string(),
                    // SPEC v0.6.1 §2 — encoding-only normalization. Default
                    // emit is the neutral xpub/tpub; any --xpub-prefix swap
                    // happens in run() after compute_outputs.
                    Xpub => xpub.to_string(),
                    Address => {
                        // SPEC v0.7 §10.a — derive child xpub at --path,
                        // build address per --script-type, on the run
                        // network.
                        let path_str = args.path.as_deref().ok_or_else(refusal_address_no_path)?;
                        let path = parse_literal_path(path_str)?;
                        let script_type = resolve_script_type(args)?;
                        crate::key_claims::check_address_type(input_variant, script_type.as_str())?;
                        let child = xpub
                            .derive_pub(&secp, &path)
                            .map_err(|e| ToolkitError::Bitcoin(BitcoinErrorKind::Bip32(e)))?;
                        // The run network (D1): the network rule (step 7.b)
                        // refused an xpub of another class.
                        let net = network;
                        crate::address_render::render_address_from_xpub(
                            &secp,
                            &child,
                            script_type,
                            net,
                        )
                    }
                    _ => {
                        return Err(ToolkitError::BadInput(format!(
                            "--from xpub --to {} is not a defined edge",
                            t.as_str()
                        )))
                    }
                };
                out.push((t, v));
            }
            Ok((out, input_variant, None, None, None))
        }
        Wif => {
            let pk = PrivateKey::from_wif(value)
                .map_err(|e| ToolkitError::BadInput(format!("--from wif parse: {e}")))?;
            // L11: the network rule (step 7.b, TX-H5) refused a WIF of
            // another class than the run, so the sentinel's network agrees.
            let pubkey = pk.public_key(&secp);
            let sentinel_xpub = bip32::Xpub {
                network: network.network_kind(),
                depth: 0,
                parent_fingerprint: bip32::Fingerprint::default(),
                child_number: bip32::ChildNumber::Normal { index: 0 },
                public_key: pubkey.inner,
                chain_code: bip32::ChainCode::from([0u8; 32]),
            };
            let mut out = Vec::with_capacity(targets.len());
            for &t in targets {
                let v = match t {
                    Xpub => sentinel_xpub.to_string(),
                    Fingerprint => sentinel_xpub.fingerprint().to_string().to_lowercase(),
                    Bip38 => {
                        // SPEC v0.7 §12 + v0.8 §12.b — direct (wif, bip38) Scrypt
                        // encrypt. Per v0.8 lock, `--bip38-passphrase` falls back
                        // to `--passphrase` (effective) on this direct edge.
                        // Passphrase presence is enforced earlier in run().
                        let scrypt_pp = bip38_passphrase.unwrap_or(pbkdf2_passphrase);
                        value.encrypt_wif(scrypt_pp).map_err(map_bip38_error)?
                    }
                    _ => {
                        return Err(ToolkitError::BadInput(format!(
                            "--from wif --to {} is not a defined edge",
                            t.as_str()
                        )))
                    }
                };
                out.push((t, v));
            }
            Ok((out, None, None, None, None))
        }
        Bip38 => {
            // SPEC v0.7 §12 + v0.8 §12.b — decrypt to raw key + compress flag,
            // then build WIF with the user's --network (the crate's
            // decrypt_to_wif always emits mainnet; per Phase 1 security review
            // caveat 2). Per v0.8 lock, `--bip38-passphrase` falls back to
            // `--passphrase` (effective) on this direct edge.
            let scrypt_pp = bip38_passphrase.unwrap_or(pbkdf2_passphrase);
            let (raw, compressed) =
                <str as Decrypt>::decrypt(value, scrypt_pp).map_err(map_bip38_error)?;
            // SAFETY: third-party-blocked — `secp256k1::SecretKey` is stack-
            // bound, no Drop+Zeroize; FOLLOWUP `rust-secp256k1-secretkey-zeroize-upstream`.
            let inner = bitcoin::secp256k1::SecretKey::from_slice(&raw)
                .map_err(|e| ToolkitError::BadInput(format!("BIP-38 decrypted key parse: {e}")))?;
            let pk = PrivateKey {
                compressed,
                network: network.network_kind(),
                inner,
            };
            let mut out = Vec::with_capacity(targets.len());
            for &t in targets {
                let v = match t {
                    Wif => pk.to_wif(),
                    _ => {
                        return Err(ToolkitError::BadInput(format!(
                            "--from bip38 --to {} is not a defined edge",
                            t.as_str()
                        )))
                    }
                };
                out.push((t, v));
            }
            Ok((out, None, None, None, None))
        }
        Ms1 => {
            // mstring display-grouping (SPEC §3.2): strip separators (ms1 is
            // single-string — full strip).
            let value = crate::display_grouping::strip_display_separators(value);
            let (_tag, mut payload) = ms_codec::decode(&value).map_err(ToolkitError::from)?;
            // SAFETY: third-party-blocked — `bip39::Mnemonic` has no
            // Drop+Zeroize; FOLLOWUP `rust-bip39-mnemonic-zeroize-upstream`.
            // ms_codec::Payload::Entr ships a Vec<u8> the codec doesn't
            // scrub (tracked at sibling FOLLOWUPS `secret-memory-hygiene-v0_9-cycle-a`
            // ms-codec rows); the local wrap below protects the duplicate.
            // ms mnem Phase 3: bind Mnem payloads so --from ms1 --to phrase
            // reconstructs the phrase in the card's wire language, not --language.
            let (entropy, payload_lang) = match &mut payload {
                ms_codec::Payload::Entr(bytes) => {
                    let l: bip39::Language = language.into();
                    (zeroize::Zeroizing::new(std::mem::take(bytes)), l)
                }
                ms_codec::Payload::Mnem {
                    entropy,
                    language: wire_lang,
                    ..
                } => {
                    let lang = crate::language::wire_code_to_bip39(*wire_lang)?;
                    (zeroize::Zeroizing::new(std::mem::take(entropy)), lang)
                }
                _ => {
                    return Err(ToolkitError::BadInput(
                        "ms1 decoded to an unknown payload kind".into(),
                    ))
                }
            };
            let mut out = Vec::with_capacity(targets.len());
            for &t in targets {
                let v = match t {
                    Entropy => hex::encode(&entropy[..]),
                    Phrase => {
                        // SAFETY: third-party-blocked — `bip39::Mnemonic` has
                        // no Drop+Zeroize; FOLLOWUP
                        // `rust-bip39-mnemonic-zeroize-upstream`.
                        Mnemonic::from_entropy_in(payload_lang, &entropy[..])
                            .map_err(ToolkitError::Bip39)?
                            .to_string()
                    }
                    _ => {
                        return Err(ToolkitError::BadInput(format!(
                            "--from ms1 --to {} is not a defined edge",
                            t.as_str()
                        )))
                    }
                };
                out.push((t, v));
            }
            Ok((out, None, None, None, Some(payload_lang)))
        }
        Mk1 => {
            // mstring display-grouping (SPEC §3.2): mk1 multi-chunk input is
            // WHITESPACE-delimited (SPEC §5.a), so whitespace stays the chunk
            // separator; strip only the non-whitespace grouping chars (`-`/`,`)
            // so a hyphen/comma-grouped chunk re-ingests. (Space-grouped mk1 is
            // served by `mk decode`; here space delimits chunks.)
            let cleaned: String = value.chars().filter(|c| *c != '-' && *c != ',').collect();
            let tokens: Vec<&str> = cleaned.split_whitespace().collect();
            let card = crate::repair::decode_mk1(&tokens)
                .map_err(|e| crate::repair::grouped_key_error(&tokens, e.into()))?;
            let mut out = Vec::with_capacity(targets.len());
            for &t in targets {
                let v = match t {
                    Xpub => card.xpub.to_string(),
                    Fingerprint => card
                        .origin_fingerprint
                        .map(|f| f.to_string().to_lowercase())
                        .ok_or_else(|| {
                            ToolkitError::BadInput(
                                "mk1 card has no origin_fingerprint; cannot project --to fingerprint".into(),
                            )
                        })?,
                    Path => card.origin_path.to_string(),
                    _ => {
                        return Err(ToolkitError::BadInput(format!(
                            "--from mk1 --to {} is not a defined edge",
                            t.as_str()
                        )))
                    }
                };
                out.push((t, v));
            }
            // C6 — path-implied SLIP-0132 hint (stderr-only; stdout xpub stays
            // neutral). Set only when `--to xpub` was requested AND the card's
            // origin path is conventionally a non-neutral variant; `run()` gates
            // the actual emit on `args.xpub_prefix.is_none()`.
            let path_hint = if targets.contains(&Xpub) {
                let p = crate::slip0132::path_implied_xpub_prefix(&card.origin_path);
                (!p.is_default()).then_some(p)
            } else {
                None
            };
            Ok((out, None, None, path_hint, None))
        }
        Fingerprint | Path => Err(ToolkitError::Usage(format!(
            "--from {} is not a primary value-bearing node",
            from.as_str()
        ))),
        MiniKey => {
            // SPEC v0.7 §13 — Casascius mini-private-key decode.
            // Format: 22/26/30 chars, starts with 'S'.
            // Self-checksum: SHA256(key + "?")[0] == 0x00 (typo detection).
            // Privkey: SHA256(key) (32-byte scalar). Compressed flag is false
            // (Casascius predates BIP-32 compressed-pubkey convention).
            let len = value.len();
            if !(matches!(len, 22 | 26 | 30) && value.starts_with('S')) {
                return Err(refusal_minikey_invalid_format());
            }
            let mut buf = Vec::with_capacity(len + 1);
            buf.extend_from_slice(value.as_bytes());
            buf.push(b'?');
            if sha256::Hash::hash(&buf).as_byte_array()[0] != 0x00 {
                return Err(refusal_minikey_invalid_checksum());
            }
            let raw = sha256::Hash::hash(value.as_bytes()).to_byte_array();
            // SAFETY: third-party-blocked — `secp256k1::SecretKey` is stack-
            // bound, no Drop+Zeroize; FOLLOWUP `rust-secp256k1-secretkey-zeroize-upstream`.
            let inner = bitcoin::secp256k1::SecretKey::from_slice(&raw).map_err(|e| {
                ToolkitError::BadInput(format!("Casascius decoded scalar parse: {e}"))
            })?;
            let pk = PrivateKey {
                compressed: false,
                network: network.network_kind(),
                inner,
            };
            let mut out = Vec::with_capacity(targets.len());
            for &t in targets {
                let v = match t {
                    Wif => pk.to_wif(),
                    _ => unreachable!("classify_edge intercepts (MiniKey, !Wif)"),
                };
                out.push((t, v));
            }
            Ok((out, None, None, None, None))
        }
        ElectrumPhrase => {
            // SPEC v0.7 §14 + v0.8 §14 — validate via HMAC-SHA512 prefix;
            // refuse 2FA; decode via per-wordlist base-N mapping; surface the
            // detected SeedVersion to the caller for the §14 stderr info-line.
            let version = electrum::validate_seed_version(value).map_err(map_electrum_error)?;
            if version.is_2fa() {
                return Err(refusal_electrum_2fa_unsupported());
            }
            let detected_version = Some(version);
            let wl = args.electrum_language.unwrap_or(ElectrumWordlist::English);
            let entropy = electrum::phrase_to_entropy(value, wl).map_err(map_electrum_error)?;
            let mut out = Vec::with_capacity(targets.len());
            for &t in targets {
                let v = match t {
                    Entropy => hex::encode(&entropy),
                    _ => unreachable!("classify_edge intercepts (ElectrumPhrase, !Entropy)"),
                };
                out.push((t, v));
            }
            Ok((out, None, detected_version, None, None))
        }
        Address => unreachable!("classify_edge intercepts (Address, *) as one-way"),
    }
}

/// Map `bip38::Error` variants to ToolkitError per SPEC v0.7 §12.
fn map_bip38_error(e: bip38::Error) -> ToolkitError {
    match e {
        bip38::Error::Pass => refusal_bip38_passphrase_mismatch(),
        other => ToolkitError::BadInput(format!("bip38: {other}")),
    }
}

/// Map `electrum::ElectrumError` variants to ToolkitError per SPEC v0.7 §14.
/// `Empty`, `UnknownWord`, and `InvalidVersion` all surface as a single
/// invalid-format refusal — the user-facing distinction is "this isn't an
/// Electrum native seed."
fn map_electrum_error(e: electrum::ElectrumError) -> ToolkitError {
    match e {
        electrum::ElectrumError::OldSeed(also) => {
            ToolkitError::ConvertRefusal(electrum::old_seed_refusal(also))
        }
        _ => refusal_electrum_invalid_format(),
    }
}

/// R2 (review I6): the setting checks `compute_outputs` makes per target,
/// judged from argv alone, so `run` can refuse before reading any input.
/// Each mirrors the check at its use site (which stays, as a backstop) in
/// the same order, with the same error.
const NAME_WITH_PP_FP_NEEDS_PASSPHRASE: &str = "--name-with-passphrase-fp needs a non-empty --passphrase (the second fingerprint is the passphrase-applied one)";

fn precheck_target_settings(
    from: NodeType,
    targets: &[NodeType],
    args: &ConvertArgs,
    bip38_pp_given: bool,
) -> Result<(), ToolkitError> {
    use NodeType::*;
    match from {
        Seedqr | Phrase | Entropy => {
            let needs_derive = targets
                .iter()
                .any(|t| matches!(t, Xpub | Xprv | Fingerprint));
            if needs_derive && args.path.is_none() && args.template.is_none() {
                let reads_path = targets.iter().any(|t| matches!(t, Xpub | Xprv));
                return Err(ToolkitError::Usage(if reads_path {
                    "--scheme or --path is required for derivation targets (xpub/xprv/fingerprint)"
                        .into()
                } else {
                    "--scheme is required for --to fingerprint (the master fingerprint; --path is not read)"
                        .into()
                }));
            }
            for &t in targets {
                match t {
                    Wif if args.path.is_none() => {
                        return Err(refusal_phrase_entropy_to_wif_no_path())
                    }
                    Path => {
                        return Err(ToolkitError::Usage(
                            "--to path is informational; not emitted as a value".into(),
                        ))
                    }
                    Bip38 if !bip38_pp_given => {
                        return Err(refusal_composite_bip38_no_bip38_passphrase())
                    }
                    Bip38 if args.path.is_none() => {
                        return Err(refusal_phrase_entropy_to_wif_no_path())
                    }
                    Address if args.path.is_none() => return Err(refusal_address_no_path()),
                    Address => {
                        resolve_script_type(args)?;
                    }
                    _ => {}
                }
            }
        }
        Xpub => {
            for &t in targets {
                if t == Address {
                    if args.path.is_none() {
                        return Err(refusal_address_no_path());
                    }
                    resolve_script_type(args)?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// SPEC v0.7 §10.a — resolve the `--script-type` from explicit flag, then
/// `--scheme` inference, then refuse. Callers reach this only on the
/// `(*, Address)` edge where the resolved type is mandatory.
fn resolve_script_type(args: &ConvertArgs) -> Result<ScriptType, ToolkitError> {
    if let Some(st) = args.script_type {
        return Ok(st);
    }
    if let Some(template) = args.template {
        return script_type_from_template(template)
            .ok_or_else(refusal_address_script_type_unknown_template);
    }
    Err(refusal_address_no_script_type())
}

// `build_address_from_xpub` moved to `crate::address_render` (de-duplicated
// with the former xpub-search copies); `network_from_xpub` was deleted with
// the network rule (D1).

// ============================================================================
// SPEC v0.9.0 §1 item 1 — argv-leakage closure helpers
// ============================================================================

/// `convert`'s per-occurrence advisory emission. Iterates `args.from`
/// (a `Vec<FromInput>` via `ArgAction::Append`) and emits one advisory
/// per inline-secret `--from <node>=` occurrence, plus advisories for
/// `--passphrase <inline>` and `--bip38-passphrase <inline>`. The
/// argv-secret tag is provided by `NodeType::is_argv_secret_bearing()`
/// which widens `is_secret_bearing()` to include MiniKey (Casascius
/// mini-key encoding) per survey §5 row "convert --from minikey=".
fn emit_secret_in_argv_advisories<E: Write>(args: &ConvertArgs, stderr: &mut E) {
    use crate::secret_advisory::secret_in_argv_warning;
    for f in &args.from {
        if !f.node.is_argv_secret_bearing() {
            continue;
        }
        if f.value == "-" {
            continue;
        }
        // v0.26.0 §I1 fold: skip sentinel-bearing values; user opted into
        // the @env: leak-mitigation channel.
        if crate::env_sentinel::is_private_ref(&f.value) {
            continue;
        }
        let node = f.node.as_str();
        let flag = format!("--from {node}=");
        let alt = format!("--from {node}=-");
        secret_in_argv_warning(stderr, &flag, &alt);
    }
    crate::passphrase_input::emit_argv_note(
        args.passphrase.as_deref(),
        args.passphrase_stdin,
        stderr,
    );
    crate::passphrase_input::emit_argv_note_for(
        &crate::passphrase_input::BIP38_PASSPHRASE,
        args.bip38_passphrase.as_deref(),
        args.bip38_passphrase_stdin,
        stderr,
    );
}

/// v0.26.0 §3 — cheap pre-check for `@env:` sentinels on `convert`'s
/// secret-bearing flag surfaces (`--passphrase`, `--bip38-passphrase`, and
/// secret-bearing `--from <node>=` values).
fn needs_env_sentinel_resolution(args: &ConvertArgs) -> bool {
    let pp = args
        .passphrase
        .as_deref()
        .map(crate::env_sentinel::is_private_ref)
        .unwrap_or(false);
    let bip38_pp = args
        .bip38_passphrase
        .as_deref()
        .map(crate::env_sentinel::is_private_ref)
        .unwrap_or(false);
    let from = args
        .from
        .iter()
        .any(|f| f.node.is_argv_secret_bearing() && crate::env_sentinel::is_private_ref(&f.value));
    pp || bip38_pp || from
}

/// v0.26.0 §3 — resolve `@env:<VAR>` sentinels across `convert`'s
/// secret-bearing flag surfaces. Per SPEC §3.2, resolution is opt-in
/// per-callsite: only secret-bearing flags are scanned.
fn resolve_env_sentinels(args: &ConvertArgs) -> Result<ConvertArgs, ToolkitError> {
    use crate::env_sentinel::resolve_env_var_sentinel;
    let mut owned = args.clone();
    if let Some(pp) = owned.passphrase.as_ref() {
        // F-687: `-` is stdin, resolved in `run`, never an env lookup.
        if crate::env_sentinel::is_private_ref(pp) {
            owned.passphrase = Some(crate::passphrase_input::resolve_env(pp)?);
        }
    }
    if let Some(bp) = owned.bip38_passphrase.as_ref() {
        // F-687b: the shared rule (one newline stripped, empty warned); `-`
        // is stdin, read in `run`.
        if crate::env_sentinel::is_private_ref(bp) {
            owned.bip38_passphrase = Some(crate::passphrase_input::resolve_env_for(
                &crate::passphrase_input::BIP38_PASSPHRASE,
                bp,
            )?);
        }
    }
    for f in owned.from.iter_mut() {
        // `is_argv_secret_bearing` (not `is_secret_bearing`): it adds MiniKey, so
        // `--from minikey=@env:VAR` resolves like every other secret node
        // (secret row tk-bughunt-g2-25-minikey-env-sentinel).
        if f.node.is_argv_secret_bearing() {
            let flag = format!("--from {}=", f.node.as_str());
            f.value = resolve_env_var_sentinel(&f.value, &flag)?;
        }
    }
    Ok(owned)
}

#[cfg(test)]
mod secret_taxonomy_parity_tests {
    use super::NodeType;
    use mnemonic_toolkit::secret_taxonomy::{SECRET_NODE_TYPES, SECRET_NODE_TYPES_ARGV};

    /// Declare the complete list of `NodeType` variants exactly once.
    /// This macro produces BOTH (a) the `ALL_NODE_TYPE_VARIANTS` const
    /// array and (b) a `#[cfg(test)] fn _exhaustiveness_check` that
    /// pattern-matches every variant via `|`-alternatives — no wildcard.
    ///
    /// **Why this shape**: the array literal and the match share a
    /// single source-of-truth list. Adding a new `NodeType::FooBar`
    /// variant to the enum makes `_exhaustiveness_check`'s match
    /// non-exhaustive → **compile error**. The contributor MUST
    /// extend the macro's input list to fix the compile error, which
    /// AUTOMATICALLY extends `ALL_NODE_TYPE_VARIANTS` too (same input
    /// expands to both outputs). The parity tests then iterate
    /// `ALL_NODE_TYPE_VARIANTS` — guaranteed to include every enum
    /// variant — and assert each variant's `as_str()` membership in
    /// `SECRET_NODE_TYPES` matches its `is_secret_bearing()` predicate.
    ///
    /// Net guarantee: a future contributor cannot add a secret-bearing
    /// `NodeType` variant without also updating `SECRET_NODE_TYPES` in
    /// `secret_taxonomy.rs`. The parity-test assertion fires.
    macro_rules! declare_node_type_variants {
        ( $( $variant:ident ),* $(,)? ) => {
            const ALL_NODE_TYPE_VARIANTS: &[NodeType] =
                &[ $( NodeType::$variant ),* ];

            #[allow(dead_code)]
            fn _exhaustiveness_check(v: NodeType) {
                match v {
                    $( NodeType::$variant )|* => (),
                }
            }
        };
    }

    declare_node_type_variants!(
        Phrase,
        Seedqr,
        Entropy,
        Xpub,
        Xprv,
        Wif,
        Fingerprint,
        Path,
        Ms1,
        Mk1,
        Bip38,
        MiniKey,
        ElectrumPhrase,
        Address,
    );

    #[test]
    fn secret_taxonomy_parity_with_is_secret_bearing() {
        for &v in ALL_NODE_TYPE_VARIANTS {
            let predicate = v.is_secret_bearing();
            let in_taxonomy = SECRET_NODE_TYPES.contains(&v.as_str());
            assert_eq!(
                predicate,
                in_taxonomy,
                "drift: NodeType::{:?}.is_secret_bearing()={} but \
                 secret_taxonomy::SECRET_NODE_TYPES.contains({:?})={}. \
                 If you added a NodeType variant, the macro expansion \
                 above means `ALL_NODE_TYPE_VARIANTS` already includes \
                 it — so this assertion is firing because the variant's \
                 secret-class status disagrees between \
                 `is_secret_bearing()` (`cmd/convert.rs`) and \
                 `secret_taxonomy::SECRET_NODE_TYPES` \
                 (`src/secret_taxonomy.rs`). Bring them into agreement.",
                v,
                predicate,
                v.as_str(),
                in_taxonomy,
            );
        }
    }

    #[test]
    fn secret_taxonomy_argv_parity_with_is_argv_secret_bearing() {
        for &v in ALL_NODE_TYPE_VARIANTS {
            let predicate = v.is_argv_secret_bearing();
            let in_taxonomy = SECRET_NODE_TYPES_ARGV.contains(&v.as_str());
            assert_eq!(
                predicate,
                in_taxonomy,
                "drift: NodeType::{:?}.is_argv_secret_bearing()={} but \
                 secret_taxonomy::SECRET_NODE_TYPES_ARGV.contains({:?})={}. \
                 The wider argv-leakage set must equal SECRET_NODE_TYPES + MiniKey.",
                v,
                predicate,
                v.as_str(),
                in_taxonomy
            );
        }
    }

    #[test]
    fn secret_taxonomy_entries_round_trip_via_from_token() {
        for &token in SECRET_NODE_TYPES {
            let parsed = NodeType::from_token(token).unwrap_or_else(|| {
                panic!(
                    "secret_taxonomy::SECRET_NODE_TYPES entry {:?} does \
                     not parse as a NodeType via from_token — drift",
                    token
                )
            });
            assert_eq!(parsed.as_str(), token);
            assert!(
                parsed.is_secret_bearing(),
                "secret_taxonomy::SECRET_NODE_TYPES contains {:?} but \
                 NodeType::{:?}.is_secret_bearing()=false — drift",
                token,
                parsed,
            );
        }
    }

    /// MiniKey is intentionally excluded from `SECRET_NODE_TYPES` even
    /// though `is_argv_secret_bearing()` includes it — see
    /// SPEC_secret_memory_hygiene §1 and the
    /// `convert-minikey-stdout-redaction` FOLLOWUP. This test pins the
    /// intentional asymmetry so a future refactor that widens
    /// `is_secret_bearing()` to include MiniKey forces a coordinated
    /// update of the persistence-class consumers.
    #[test]
    fn minikey_intentionally_excluded_from_persistence_taxonomy() {
        assert!(!NodeType::MiniKey.is_secret_bearing());
        assert!(NodeType::MiniKey.is_argv_secret_bearing());
        assert!(!SECRET_NODE_TYPES.contains(&"minikey"));
    }
}

#[cfg(test)]
mod script_type_tests {
    use super::*;

    #[test]
    fn script_type_as_str_round_trips() {
        for st in [
            ScriptType::P2pkh,
            ScriptType::P2wpkh,
            ScriptType::P2shP2wpkh,
            ScriptType::P2tr,
        ] {
            assert_eq!(parse_script_type_arg(st.as_str()).unwrap(), st);
        }
    }
}

#[cfg(test)]
mod read_stdin_to_string_tests {
    use super::*;

    /// T6a: the stdin reader shares the guarded growing reader, so multibyte text split across
    /// reads survives, the result is trimmed, and bad UTF-8 is refused.
    #[test]
    fn read_stdin_to_string_grows_preserves_multibyte_trims_and_rejects_bad_utf8() {
        let text = format!("{}é\r\n{}", "a".repeat(4095), "x".repeat(17000));
        let padded = format!("  {text}\n");
        let got = read_stdin_to_string(&mut padded.as_bytes()).unwrap();
        assert_eq!(got, text.trim());
        let mut invalid = text.into_bytes();
        invalid.push(0xff);
        let err = read_stdin_to_string(&mut &invalid[..]).unwrap_err();
        assert!(matches!(err, ToolkitError::BadInput(_)), "{err:?}");
    }
}

#[cfg(unix)]
#[test]
fn leftover_temp_warning_names_the_extra_copy() {
    let dir = tempfile::tempdir().unwrap();
    let words = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let mut output = vec![(NodeType::Phrase, words.to_owned())];
    let mut warnings = Vec::new();
    let saved = save_phrase_file(
        dir.path(),
        &mut output,
        Some(bip39::Language::English),
        None,
        crate::phrase_file::Faults {
            unlink_temp: true,
            ..Default::default()
        },
        &mut warnings,
    )
    .unwrap();
    let temp = dir
        .path()
        .read_dir()
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p != std::path::Path::new(&saved.path))
        .expect("extra link");
    let warnings = String::from_utf8(warnings).unwrap();
    assert!(!warnings.contains("abandon"));
    assert!(warnings.lines().any(|line| line
        == format!(
            "warning: could not remove the temporary copy {}; delete it (it holds the words)",
            temp.display()
        )));
}
