//! `mnemonic silent-payment` — derive the BIP-352 receiver static address
//! (`sp1…`/`tsp1…`, base + labeled m≥1) from a seed-bearing secret, plus the
//! scan/spend pubkeys, derivation paths, and the scan/spend private keys
//! (advisory-gated). Sender output construction + chain scanning are OUT of
//! scope (no tx inputs / chain / signing). See `recon-silent-payments.md`.

use crate::error::ToolkitError;
use crate::network::CliNetwork;
use crate::secret_string::SecretString;
use bitcoin::bip32::Xpriv;
use clap::{ArgGroup, Args};
use std::io::{Read, Write};
use std::str::FromStr;
use zeroize::Zeroizing;

#[derive(Args, Debug)]
#[command(group(
    ArgGroup::new("secret_src")
        .required(true)
        .multiple(false)
        .args(["secret", "secret_file", "secret_stdin"]),
))]
pub struct SilentPaymentArgs {
    /// Seed-bearing secret: BIP-39 phrase / ms1 / entropy-hex / master xprv.
    /// A single private key (WIF/minikey) is refused — it cannot derive `m/352'`.
    /// SECRET — leaks via argv; prefer --secret-file / --secret-stdin, or `@env:VAR`.
    #[arg(long)]
    pub secret: Option<String>,

    /// Read the seed-bearing secret from a file (avoids argv exposure). `-` reads stdin; a file named `-` is `./-`.
    #[arg(long = "secret-file")]
    pub secret_file: Option<std::path::PathBuf>,

    /// Read the seed-bearing secret from stdin.
    #[arg(long = "secret-stdin")]
    pub secret_stdin: bool,

    /// BIP-39 mnemonic-extension passphrase ("25th word"). Applies to phrase /
    /// ms1 / entropy-hex inputs; ignored (with a warning) for an xprv input
    /// (the xprv IS the master). SECRET — leaks via argv; `-` reads it from
    /// stdin (same as --passphrase-stdin), `@env:VAR` from an environment variable.
    #[arg(long)]
    pub passphrase: Option<String>,

    /// Read the BIP-39 passphrase from stdin (whitespace-preserving; mutually
    /// exclusive with --passphrase, and with --secret-stdin — one stdin per run).
    #[arg(long = "passphrase-stdin", conflicts_with = "passphrase")]
    pub passphrase_stdin: bool,

    /// Use the passphrase exactly as given, also when it begins or ends with a
    /// space. Without this flag such a passphrase is refused (exit 8). One
    /// outside 1 to 100 printable ASCII characters is refused with or without
    /// this flag.
    #[arg(long = "passphrase-exact")]
    pub passphrase_exact: bool,

    /// Bitcoin network: mainnet → `sp` address + coin-type 0; testnet/signet/
    /// regtest → `tsp` address + coin-type 1.
    #[arg(long, value_enum, default_value_t = CliNetwork::Mainnet)]
    pub network: CliNetwork,

    /// BIP-32 account index (`m/352'/coin'/account'/…`).
    #[arg(long, default_value_t = 0, value_parser = crate::parse::parse_account_arg)]
    pub account: u32,

    /// Emit a labeled silent-payment address for label m (repeatable). m≥1;
    /// m=0 is the reserved BIP-352 change label and is refused (never publish it).
    #[arg(long = "label")]
    pub label: Vec<u32>,

    /// Also emit the BIP-352 m=0 CHANGE address. For the wallet's OWN change
    /// detection ONLY — never hand it out as a receiving address.
    #[arg(long = "change-address")]
    pub change_address: bool,

    /// Emit JSON instead of the human-readable block.
    #[arg(long)]
    pub json: bool,
}

#[derive(serde::Serialize)]
struct LabeledAddr {
    m: u32,
    address: String,
}

#[derive(serde::Serialize)]
struct SilentPaymentJson {
    network: String,
    account: u32,
    address: String, // base (unlabeled)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    labeled: Vec<LabeledAddr>,
    // BIP-352 m=0 change address (only when --change-address). The warning
    // sibling is emitted in the same envelope so a JSON consumer can't surface
    // `change_address` as a receive target.
    #[serde(skip_serializing_if = "Option::is_none")]
    change_address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    change_address_warning: Option<&'static str>,
    scan_pubkey: String,
    spend_pubkey: String,
    scan_path: String,
    spend_path: String,
    // v0.53.x: derived private keys → SecretString (zeroize on drop;
    // serializes byte-identically to the prior String).
    scan_priv: SecretString,  // online / hot
    spend_priv: SecretString, // COLD — full spending authority
}

/// Resolve a seed-bearing secret string → master `Xpriv`. Value-sniff order:
/// xprv/tprv → ms1 → BIP-39 phrase → entropy-hex → else refuse (covers WIF/minikey).
/// `passphrase` is the BIP-39 mnemonic-extension passphrase ("25th word"), applied
/// to the phrase/ms1/entropy paths; the xprv path is passphrase-independent (the
/// xprv IS the master) and warns if a passphrase was nonetheless supplied.
fn resolve_master_xpriv<E: Write>(
    secret: &str,
    passphrase: &str,
    network: CliNetwork,
    stderr: &mut E,
) -> Result<Xpriv, ToolkitError> {
    let s = secret.trim();
    let to_master = |entropy: &[u8], lang: bip39::Language| -> Result<Xpriv, ToolkitError> {
        let mnemonic = bip39::Mnemonic::from_entropy_in(lang, entropy)
            .map_err(|e| ToolkitError::SilentPayment(format!("entropy → BIP-39 mnemonic: {e}")))?;
        let seed = crate::derive_slot::derive_master_seed(&mnemonic, passphrase);
        Xpriv::new_master(network.network_kind(), &seed[..])
            .map_err(|e| ToolkitError::SilentPayment(format!("master xpriv: {e}")))
    };

    // 1. xprv/tprv master (unambiguous base58check + version prefix).
    if let Ok(xpriv) = Xpriv::from_str(s) {
        if xpriv.depth != 0 {
            return Err(ToolkitError::SilentPayment(format!(
                "the xprv/tprv is at depth {}, not a master key (depth 0); supply the master \
                 xprv/tprv, or the seed phrase, ms1 or entropy it came from",
                xpriv.depth
            )));
        }
        // The network rule (Spec B unit 8b, TX-H1): the master's own version
        // against the run, before it drives coin_type()/sp_hrp(). The
        // ms1/phrase/entropy branches below mint the master at the run's
        // network (a seed typed now, N6).
        let source = crate::network_rule::KeySource::from_text(
            crate::network_rule::Who::plain("--secret"),
            s,
            vec![],
        );
        let input = crate::network_rule::Input::new(
            crate::network_rule::RunNet::from_defaulted(network),
            source
                .map(crate::network_rule::Source::Key)
                .into_iter()
                .collect(),
            crate::network_rule::Thing::Key,
        );
        crate::network_rule::enforce(&input, stderr)?;
        if !passphrase.is_empty() {
            writeln!(
                stderr,
                "warning: --passphrase ignored — an xprv/tprv input is already the master key \
                 (BIP-39 passphrase applies only to phrase/ms1/entropy inputs)"
            )
            .map_err(ToolkitError::Io)?;
        }
        return Ok(xpriv);
    }
    // 2. ms1 → entropy (unambiguous bech32 `ms` HRP). Case-insensitive
    // PROBE (v0.53.3 audit M11); the original passes to ms-codec, the case
    // authority (its envelope layer rejects uppercase until the
    // `ms1-envelope-uppercase-bip173` companion ships — the error is then
    // correctly ms-codec-attributed instead of the generic refusal).
    if s.to_lowercase().starts_with("ms1") {
        // In groups or over several lines, as it stands on a plate or a page.
        let s = Zeroizing::new(crate::display_grouping::strip_display_separators(s));
        let (_tag, mut payload) = ms_codec::decode(&s).map_err(ToolkitError::from)?;
        // ms mnem Phase 3: per-card wire language (mnem) or English (entr/legacy).
        // silent-payment has no --language flag; entr cards default to English.
        let lang = crate::language::payload_bip39_language(
            &payload,
            crate::language::CliLanguage::English,
        )?;
        let entropy: Zeroizing<Vec<u8>> = match &mut payload {
            ms_codec::Payload::Entr(b) => Zeroizing::new(std::mem::take(b)),
            ms_codec::Payload::Mnem { entropy, .. } => Zeroizing::new(std::mem::take(entropy)),
            _ => {
                return Err(ToolkitError::SilentPayment(
                    "ms1 decoded to an unknown payload kind".into(),
                ))
            }
        };
        return to_master(&entropy, lang);
    }
    // 3. BIP-39 phrase (whitespace-separated words; checksum-validated).
    //    v0.53.x (`silentpayment-phrase-english-only`): English-FIRST, then
    //    auto-detect. parse_in(English) preserves the exact prior behavior for
    //    English phrases (incl. any word-ambiguous across wordlists); only
    //    English-FAILURES fall through to `parse(s)` (NFKD-normalize +
    //    language_of auto-detect over the `all-languages` set), so non-English
    //    phrases (Japanese/Spanish/…) now derive correctly instead of being
    //    wrongly refused. Both parse()/parse_in() NFKD-normalize. A genuinely
    //    ambiguous non-English phrase surfaces `AmbiguousLanguages` (no
    //    --language flag to disambiguate → a clear refusal is correct).
    if s.split_whitespace().count() >= 2 {
        let mnemonic = bip39::Mnemonic::parse_in(bip39::Language::English, s)
            .or_else(|_| bip39::Mnemonic::parse(s))
            .map_err(|e| {
                ToolkitError::SilentPayment(format!(
                    "BIP-39 phrase: {}",
                    crate::friendly::bip39_why(&e)
                ))
            })?;
        let seed = crate::derive_slot::derive_master_seed(&mnemonic, passphrase);
        return Xpriv::new_master(network.network_kind(), &seed[..])
            .map_err(|e| ToolkitError::SilentPayment(format!("master xpriv: {e}")));
    }
    // 4. entropy hex (BIP-39-valid lengths only). No wire language — English.
    if let Ok(bytes) = hex::decode(s) {
        if matches!(bytes.len(), 16 | 20 | 24 | 28 | 32) {
            let entropy = Zeroizing::new(bytes);
            return to_master(&entropy, bip39::Language::English);
        }
    }
    // 5. refuse single-key / unrecognized.
    Err(ToolkitError::SilentPayment(
        "expected a seed-bearing secret (BIP-39 phrase / ms1 / entropy-hex / xprv); \
         a single private key (WIF/minikey) cannot derive m/352'"
            .into(),
    ))
}

pub fn run<R: Read, W: Write, E: Write>(
    args: &SilentPaymentArgs,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    crate::passphrase_input::making_verb();
    // m=0 is the reserved change label — refuse before any derivation.
    if args.label.contains(&0) {
        return Err(ToolkitError::SilentPayment(
            "--label 0 is the reserved BIP-352 change label and must never be published; use m≥1"
                .into(),
        ));
    }
    // Single stdin per invocation — refuse the two-readers case BEFORE any read.
    // F-687: `--passphrase -` reads stdin too, so it counts.
    let pp_value = args.passphrase.as_deref();
    // F-687 fold 1 (M1): a `--secret-file` that IS stdin is a stdin reader too.
    let secret_reads_stdin = args.secret_stdin
        || args
            .secret_file
            .as_deref()
            .is_some_and(crate::passphrase_input::path_is_stdin);
    if crate::passphrase_input::reads_stdin(pp_value, args.passphrase_stdin) && secret_reads_stdin {
        return Err(ToolkitError::SilentPayment(format!(
            "{} cannot be combined with --secret-stdin or a --secret-file that is stdin (single stdin per invocation)",
            crate::passphrase_input::stdin_spelling(args.passphrase_stdin)
        )));
    }

    // Resolve the seed-bearing secret (with argv-leak advisory for inline).
    let secret: Zeroizing<String> = if let Some(s) = &args.secret {
        crate::seed_from::read_flag(s, "--secret", "--secret-stdin", stderr)?
    } else if let Some(path) = args
        .secret_file
        .as_ref()
        .filter(|p| p.as_path() != std::path::Path::new("-"))
    {
        // FIX_stdio_contract D2.2 (§6j J9): the file is named by its flag, never by its path.
        // Read as bytes into a zeroizing buffer, checked as UTF-8 in place, and the trimmed
        // slice copied once into the zeroizing string the verb holds.
        let bytes: Zeroizing<Vec<u8>> = Zeroizing::new(std::fs::read(path).map_err(|e| {
            ToolkitError::IoFailure(format!(
                "silent-payment: cannot read the --secret-file file: {e}"
            ))
        })?);
        let text = std::str::from_utf8(&bytes).map_err(|_| {
            ToolkitError::BadInput(
                "silent-payment: the --secret-file file is not UTF-8 text".to_string(),
            )
        })?;
        Zeroizing::new(text.trim().to_string())
    } else if args.secret_stdin || args.secret_file.is_some() {
        // `--secret-file -` is `--secret-stdin` (FIX_in_dash_stdin D1).
        crate::passphrase_input::read_seed_input(stdin)?
    } else {
        return Err(ToolkitError::SilentPayment(
            "exactly one of --secret / --secret-file / --secret-stdin is required".into(),
        ));
    };
    let _pin = mnemonic_toolkit::mlock::pin_pages_for(secret.as_bytes());

    // Resolve the BIP-39 passphrase. Whitespace is SIGNIFICANT (PBKDF2 salt) —
    // read via read_stdin_passphrase (NOT .trim()) for the stdin path.
    // F-687: one rule for `--passphrase` (`-` = stdin, `@env:VAR` = env).
    crate::passphrase_input::emit_argv_note(pp_value, args.passphrase_stdin, stderr);
    let passphrase: Zeroizing<String> =
        crate::passphrase_input::resolve_or_empty(pp_value, args.passphrase_stdin, stdin)?;
    let _pin_pass = mnemonic_toolkit::mlock::pin_pages_for(passphrase.as_bytes());
    // An address to be paid is made here. An xprv/tprv ignores the passphrase
    // (warned below), so there is nothing to refuse for one.
    if Xpriv::from_str(secret.trim()).is_err() {
        crate::passphrase_input::refuse_unfit(
            crate::passphrase_input::origin(pp_value, args.passphrase_stdin).as_ref(),
            args.passphrase_exact,
            &passphrase,
        )?;
    }

    let secp = bitcoin::secp256k1::Secp256k1::new();
    let master = resolve_master_xpriv(&secret, &passphrase, args.network, stderr)?;
    let coin = args.network.coin_type();
    let (b_scan, b_spend) =
        crate::silent_payment::derive_scan_spend(&secp, &master, coin, args.account)?;
    let b_scan_pub = b_scan.public_key(&secp);
    let b_spend_pub = b_spend.public_key(&secp);
    let hrp = crate::silent_payment::sp_hrp(args.network.to_bitcoin_network());

    let base = crate::silent_payment::encode_sp_address(hrp, &b_scan_pub, &b_spend_pub);
    let mut labeled: Vec<LabeledAddr> = Vec::with_capacity(args.label.len());
    for &m in &args.label {
        let b_m = crate::silent_payment::labeled_spend_key(&secp, &b_scan, b_spend_pub, m)?;
        labeled.push(LabeledAddr {
            m,
            address: crate::silent_payment::encode_sp_address(hrp, &b_scan_pub, &b_m),
        });
    }

    // BIP-352 m=0 CHANGE address (opt-in; additive). Internal change-detection
    // ONLY — must never be handed out as a receiving address.
    const CHANGE_WARNING: &str =
        "BIP-352 m=0 change label — internal change detection only; never publish as a receiving address";
    let change_address: Option<String> = if args.change_address {
        let b_m0 = crate::silent_payment::labeled_spend_key(&secp, &b_scan, b_spend_pub, 0)?;
        Some(crate::silent_payment::encode_sp_address(
            hrp,
            &b_scan_pub,
            &b_m0,
        ))
    } else {
        None
    };
    let change_address_warning: Option<&'static str> =
        change_address.as_ref().map(|_| CHANGE_WARNING);

    let scan_path = format!("m/352'/{coin}'/{}'/1'/0", args.account);
    let spend_path = format!("m/352'/{coin}'/{}'/0'/0", args.account);
    let scan_priv = SecretString::new(hex::encode(b_scan.secret_bytes()));
    let spend_priv = SecretString::new(hex::encode(b_spend.secret_bytes()));

    if args.json {
        let envelope = SilentPaymentJson {
            network: args.network.human_name().to_string(),
            account: args.account,
            address: base,
            labeled,
            change_address,
            change_address_warning,
            scan_pubkey: hex::encode(b_scan_pub.serialize()),
            spend_pubkey: hex::encode(b_spend_pub.serialize()),
            scan_path,
            spend_path,
            scan_priv,
            spend_priv,
        };
        serde_json::to_writer_pretty(&mut *stdout, &envelope)
            .map_err(|e| ToolkitError::SilentPayment(format!("json serialize: {e}")))?;
        writeln!(stdout).map_err(ToolkitError::Io)?;
    } else {
        writeln!(
            stdout,
            "silent-payment ({}, account {})",
            args.network.human_name(),
            args.account
        )
        .map_err(ToolkitError::Io)?;
        writeln!(stdout, "  address:      {base}").map_err(ToolkitError::Io)?;
        for l in &labeled {
            writeln!(stdout, "  label {:<7} {}", l.m, l.address).map_err(ToolkitError::Io)?;
        }
        if let Some(ch) = &change_address {
            writeln!(stdout, "  change_addr:  {ch}   (BIP-352 m=0 CHANGE — internal change detection ONLY; never hand out as a receiving address)").map_err(ToolkitError::Io)?;
        }
        writeln!(
            stdout,
            "  scan_pubkey:  {}",
            hex::encode(b_scan_pub.serialize())
        )
        .map_err(ToolkitError::Io)?;
        writeln!(
            stdout,
            "  spend_pubkey: {}",
            hex::encode(b_spend_pub.serialize())
        )
        .map_err(ToolkitError::Io)?;
        writeln!(stdout, "  scan_path:    {scan_path}").map_err(ToolkitError::Io)?;
        writeln!(stdout, "  spend_path:   {spend_path}").map_err(ToolkitError::Io)?;
        writeln!(stdout, "  scan_priv:    {scan_priv}   (online / hot key)")
            .map_err(ToolkitError::Io)?;
        writeln!(
            stdout,
            "  spend_priv:   {spend_priv}   (COLD — full spending authority)"
        )
        .map_err(ToolkitError::Io)?;
    }
    // N12: the scan/spend keys come from the seed or xprv this run read.
    crate::network_rule::record_secret_run(
        crate::network_rule::RunNet::from_defaulted(args.network),
        true,
        true,
    );
    crate::secret_advisory::emit_output_class_advisory(
        crate::secret_advisory::OutputClass::PrivateKeyMaterial,
        stderr,
    );
    Ok(0)
}

#[cfg(test)]
mod phrase_language_tests {
    //! `silentpayment-phrase-english-only` — `resolve_master_xpriv` now
    //! auto-detects the BIP-39 phrase language (English-first, then `parse`).
    use super::resolve_master_xpriv;
    use crate::network::CliNetwork;

    // The all-zeros-entropy 12-word phrase in each wordlist (constructed via
    // the crate so no hardcoded wordlist is trusted).
    fn phrase(lang: bip39::Language) -> String {
        bip39::Mnemonic::from_entropy_in(lang, &[0u8; 16])
            .unwrap()
            .to_string()
    }

    /// T1 — a NON-English (Japanese) phrase now resolves (the fix).
    /// RED before the fix: the bare `parse_in(English, jp)` Errs on Japanese
    /// words, so this returned `Err`.
    #[test]
    fn non_english_phrase_resolves() {
        let jp = phrase(bip39::Language::Japanese);
        let r = resolve_master_xpriv(&jp, "", CliNetwork::Mainnet, &mut std::io::sink());
        assert!(
            r.is_ok(),
            "a valid Japanese BIP-39 phrase must resolve; got {r:?}"
        );
    }

    /// T2 — the seed derives from the phrase WORDS, not from re-encoding
    /// entropy to English: the Japanese and English phrases for the SAME
    /// entropy produce DISTINCT master xprivs.
    #[test]
    fn language_changes_the_derived_xpriv() {
        let jp = resolve_master_xpriv(
            &phrase(bip39::Language::Japanese),
            "",
            CliNetwork::Mainnet,
            &mut std::io::sink(),
        )
        .unwrap();
        let en = resolve_master_xpriv(
            &phrase(bip39::Language::English),
            "",
            CliNetwork::Mainnet,
            &mut std::io::sink(),
        )
        .unwrap();
        assert_ne!(
            jp.to_string(),
            en.to_string(),
            "same-entropy Japanese vs English phrases must derive DIFFERENT seeds (words-based)"
        );
    }

    /// T3 — English no-regression, pinned to an EXTERNAL oracle (non-circular):
    /// the famous all-zeros English phrase "abandon … about" + empty
    /// passphrase has a widely-published BIP-32 mainnet root xprv.
    #[test]
    fn english_phrase_matches_external_bip39_vector() {
        let en = phrase(bip39::Language::English);
        assert!(en.starts_with("abandon abandon"), "sanity: {en}");
        let xprv =
            resolve_master_xpriv(&en, "", CliNetwork::Mainnet, &mut std::io::sink()).unwrap();
        assert_eq!(
            xprv.to_string(),
            "xprv9s21ZrQH143K3GJpoapnV8SFfukcVBSfeCficPSGfubmSFDxo1kuHnLisriDvSnRRuL2Qrg5ggqHKNVpxR86QEC8w35uxmGoggxtQTPvfUu",
            "English-first must preserve the canonical BIP-39 derivation"
        );
    }
}
