//! `mnemonic derive-child` subcommand — BIP-85 deterministic derivation.
//!
//! Realizes `design/SPEC_derive_child_v0_7.md` §2 (grammar), §3 (primitive),
//! §4 (in-scope apps), §5 (out-of-scope refusal), §7 (refusal taxonomy)
//! plus v0.8 extensions: §3 phrase-master input, language-code dispatch,
//! testnet emission, stdin-master sentinel.

use crate::bip85;
use crate::cmd::convert::{parse_from_input, FromInput, NodeType};
use crate::error::{BitcoinErrorKind, ToolkitError};
use crate::language::CliLanguage;
use crate::network::CliNetwork;
use bip39::Mnemonic;
use bitcoin::bip32::Xpriv;
use bitcoin::NetworkKind;
use clap::Args;
use std::io::{Read, Write};
use std::str::FromStr;

#[derive(Args, Debug, Clone)]
pub struct DeriveChildArgs {
    /// Master source — shape `<node>=<value>`.
    ///
    /// `<node>` is one of:
    ///   xprv    BIP-32 extended private key (secret)
    ///   phrase  BIP-39 mnemonic (secret; combine with --passphrase
    ///           and --language)
    ///   entropy, ms1, seedqr
    ///           the same seed in another form (secret). entropy, and an
    ///           ms1 card that names no language, are read as English
    ///           words and refuse another --language
    ///
    /// `<value>` is the node's text form, or `-` to read from stdin.
    #[arg(
        long = "from",
        value_parser = parse_from_input,
        required = true,
        verbatim_doc_comment,
    )]
    pub from: FromInput,

    /// BIP-85 application. Accepted values:
    ///
    ///   bip39             BIP-85 application 39' — derives a child
    ///                     BIP-39 mnemonic of `--length` words (12 /
    ///                     15 / 18 / 21 / 24)
    ///   hd-seed           BIP-85 application 2' — derives a private
    ///                     key, printed as a compressed WIF, at
    ///                     m/83696968'/2'/<index>' (`--length 0`)
    ///   xprv              BIP-85 application 32' — derives a child
    ///                     xprv at m/83696968'/32'/<index>'
    ///                     (`--length 0`)
    ///   hex               BIP-85 application 128169' — derives
    ///                     `--length` bytes of hex (16..=64)
    ///   password-base64   BIP-85 application 707764' — derives
    ///                     `--length` chars of base64 password (20..=86)
    ///   password-base85   BIP-85 application 707785' — derives
    ///                     `--length` chars of base85 password (10..=80)
    ///   dice              BIP-85 application 89101' — derives
    ///                     `--length` rolls (1..=2^31-1) of a
    ///                     `--dice-sides`-sided die
    ///   rsa               BIP-85 application 828365' — RSA key
    ///                     derivation; REFUSED at runtime
    ///                     (RUSTSEC-2023-0071)
    ///   rsa-gpg           BIP-85 application 828365' (RSA-GPG
    ///                     key scheme); REFUSED at runtime
    #[arg(long = "application", required = true, verbatim_doc_comment)]
    pub application: String,

    /// Per-app `--length` validator (range varies; see SPEC §4).
    /// Required at clap level for grammar-uniformity (SPEC §2). For
    /// `hd-seed` / `xprv` the value is irrelevant unless non-zero, in which
    /// case the SPEC §7 not-applicable refusal fires; pass `--length 0` as
    /// the sentinel to satisfy clap without triggering the refusal.
    #[arg(long = "length", required = true)]
    pub length: u32,

    /// Hardened child index (`0..2^31`).
    #[arg(long = "index", required = true)]
    pub index: u32,

    /// SPEC v0.8 §4 — network for emitted `--application <hd-seed|xprv>`.
    /// Defaults to mainnet (matches BIP-85 §"Test Vectors"). Testnet emits
    /// `c…` WIF and `tprv…` xprv prefixes.
    #[arg(long)]
    pub network: Option<CliNetwork>,

    /// Language of the child phrase of `--application bip39` (its BIP-39
    /// wordlist and BIP-85 language code), and of the words of `--from
    /// phrase=`. Defaults to English (BIP-85 code 0). For a child in another
    /// language than the seed, use `--from xprv=` with the seed's master key.
    #[arg(long)]
    pub language: Option<CliLanguage>,

    /// BIP-39 passphrase of the seed (`phrase=`, `entropy=`, `ms1=`,
    /// `seedqr=`). Empty by default. Ignored on `--from xprv=…`.
    /// `-` reads it from stdin (same as `--passphrase-stdin`); `@env:VAR`
    /// reads it from an environment variable.
    #[arg(long)]
    pub passphrase: Option<String>,

    /// SPEC v0.9.0 §1 item 1 — read `--passphrase` from stdin (raw,
    /// preserving NULL bytes; strips a single trailing `\r?\n`).
    /// Mutually exclusive with `--passphrase` AND with any
    /// `--from <node>=-` (single stdin per invocation).
    /// Mirrors `convert.rs:181` precedent.
    #[arg(long = "passphrase-stdin", conflicts_with = "passphrase")]
    pub passphrase_stdin: bool,

    /// Use the passphrase exactly as given, also when it begins or ends with a
    /// space. Without this flag such a passphrase is refused (exit 8). One
    /// outside 1 to 100 printable ASCII characters is refused with or without
    /// this flag.
    #[arg(long = "passphrase-exact")]
    pub passphrase_exact: bool,

    /// SPEC v0.8 §4 — number of sides for `--application dice`. Required
    /// when `--application dice`, refused with another one. Range: 2..=2^31-1.
    #[arg(long = "dice-sides")]
    pub dice_sides: Option<u32>,
}

/// pp-s2-1: the stdin- or `@env:`-resolved passphrase sits in a clone of this
/// struct as a plain `String`; scrub it when the struct drops.
impl Drop for DeriveChildArgs {
    fn drop(&mut self) {
        crate::passphrase_input::scrub_passphrase(&mut self.passphrase);
    }
}

pub fn run<R: Read, W: Write, E: Write>(
    args: &DeriveChildArgs,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<(), ToolkitError> {
    crate::passphrase_input::making_verb();
    // SPEC v0.9.0 §1 item 1 — argv-leakage closure (advisories first).
    // v0.26.0 §I1 fold: emit BEFORE `@env:` sentinel resolution so
    // sentinel-bearing flag values are skipped.
    emit_secret_in_argv_advisories(args, stderr);
    // F-687: decide stdin-vs-literal from the value AS WRITTEN, before `@env:`
    // resolution — a variable whose value is `-` is that literal passphrase.
    let pp_reads_stdin =
        crate::passphrase_input::reads_stdin(args.passphrase.as_deref(), args.passphrase_stdin);
    let pp_spelling = crate::passphrase_input::stdin_spelling(args.passphrase_stdin);
    let pp_origin =
        crate::passphrase_input::origin(args.passphrase.as_deref(), args.passphrase_stdin);
    // bh-tk-I5 (R-1): `--from <node>=-` is judged on the value as written; an
    // `@env:` variable whose value is `-` is that literal value, not stdin.
    let from_reads_stdin = args.from.value == "-";

    // v0.26.0 §3 — resolve `@env:<VAR>` sentinels on `--passphrase` and
    // secret-bearing `--from <node>=` values before downstream consumption.
    let env_resolved_owned;
    let args: &DeriveChildArgs = if needs_env_sentinel_resolution(args) {
        env_resolved_owned = resolve_env_sentinels(args)?;
        &env_resolved_owned
    } else {
        args
    };

    // SPEC v0.9.0 §1 item 1 — single-stdin-per-invocation. `--from <node>=-`
    // and `--passphrase-stdin` both want stdin; refuse the combination.
    if pp_reads_stdin && from_reads_stdin {
        return Err(ToolkitError::Usage(format!(
            "{pp_spelling} cannot be used with --from <node>=- (single stdin per invocation)"
        )));
    }

    // Final review M2 (spec R2): every setting is judged before any input
    // is read, so a bad `--length` is 64 whatever the input is.
    check_settings(args)?;

    // SPEC §2 + v0.8 §3 — `--from` accepts xprv= or phrase=. Stdin via `=-`.
    // SPEC v0.9.0 §1 item 2 — wrap the OWNED secret string in Zeroizing so
    // it scrubs on drop after seed derivation.
    let from_value: zeroize::Zeroizing<String> = if from_reads_stdin {
        crate::passphrase_input::read_seed_input(stdin)?
    } else {
        zeroize::Zeroizing::new(args.from.value.clone())
    };

    // SPEC v0.9.0 §1 item 1 — read --passphrase from stdin when set.
    // Preserves NULL bytes; strips a single trailing `\r?\n`.
    // SPEC v0.9.0 §1 item 2 — wrap the OWNED stdin buffer in Zeroizing so
    // the BIP-39 passphrase scrubs on drop at function exit.
    // F-687: `--passphrase -` shares this read, byte for byte.
    let stdin_passphrase: Option<zeroize::Zeroizing<String>> = if pp_reads_stdin {
        Some(zeroize::Zeroizing::new(
            crate::passphrase_input::read_stdin_passphrase(stdin)?,
        ))
    } else {
        None
    };

    // Cycle B Phase 3a Site 1 — pin secret-bearing heap pages for the
    // remainder of the handler scope. from_value and stdin_passphrase are
    // both Zeroizing<String>; we pin the underlying String's heap data
    // (via .as_bytes()), and rely on Zeroizing for scrub-on-drop.
    let _pin_from = mnemonic_toolkit::mlock::pin_pages_for(from_value.as_bytes());
    let _pin_pp = stdin_passphrase
        .as_ref()
        .map(|s| mnemonic_toolkit::mlock::pin_pages_for(s.as_bytes()));

    let master = match args.from.node {
        NodeType::Xprv => {
            let x = Xpriv::from_str(&from_value)
                .map_err(|e| ToolkitError::Bitcoin(BitcoinErrorKind::Bip32(e)))?;
            // BIP-85 derives from "a single BIP32 master root key"; a
            // non-master xprv/tprv would give a child no wallet reproduces
            // from the seed (FIX_tk_derive_child_master_depth, bh-tk-I4).
            if x.depth != 0 {
                return Err(ToolkitError::BadInput(format!(
                    "derive-child: the xprv/tprv is at depth {}, not a master key (depth 0); supply the master xprv/tprv, or the seed phrase it came from (with its --passphrase, if it has one)",
                    x.depth,
                )));
            }
            x
        }
        node if crate::seed_from::holds_seed(node) => {
            // SAFETY: third-party-blocked — `bip39::Mnemonic` +
            // `bitcoin::bip32::Xpriv` have no Drop+Zeroize. FOLLOWUPS:
            // `rust-bip39-mnemonic-zeroize-upstream`,
            // `rust-bitcoin-xpriv-zeroize-upstream`.
            let crate::seed_from::Seed {
                phrase,
                language,
                names_language,
            } = crate::seed_from::seed(node, &from_value, args.language)?;
            let _pin_phrase = mnemonic_toolkit::mlock::pin_pages_for(phrase.as_bytes());
            if !names_language {
                if let Some(text) = refuse_language_of_bare_entropy(args) {
                    return Err(ToolkitError::BadInput(text));
                }
            }
            // `--language` is also the language of a bip39 child, which is part
            // of its path: another language is another child. A card names the
            // language of its own words only, so the child's must be typed.
            if args.application == "bip39"
                && args.language.is_none()
                && language != CliLanguage::English
            {
                return Err(ToolkitError::BadInput(format!(
                    "derive-child: this ms1 card holds words in {l}. The language of the child is \
                     part of its derivation, so say it: add --language {l}",
                    l = language.human_name()
                )));
            }
            // SAFETY: third-party-blocked — `bip39::Mnemonic` has no Drop+Zeroize;
            // FOLLOWUP `rust-bip39-mnemonic-zeroize-upstream`.
            let mnemonic = Mnemonic::parse_in(language.into(), phrase.as_str())
                .map_err(ToolkitError::Bip39)?;
            let passphrase: &str = stdin_passphrase
                .as_ref()
                .map(|z| z.as_str())
                .or(args.passphrase.as_deref())
                .unwrap_or("");
            crate::passphrase_input::refuse_unfit(
                pp_origin.as_ref(),
                args.passphrase_exact,
                passphrase,
            )?;
            let seed = crate::derive_slot::derive_master_seed(&mnemonic, passphrase);
            // BIP-85 spec test vectors are network-agnostic at the entropy
            // level; the master xprv's network field doesn't affect any
            // BIP-85 derivation byte. Use Main as a stable internal default;
            // emission-side network is driven by `--network` per SPEC §4.
            // SAFETY: third-party-blocked — `bitcoin::bip32::Xpriv` is Copy
            // + no Drop; FOLLOWUP `rust-bitcoin-xpriv-zeroize-upstream`.
            Xpriv::new_master(NetworkKind::Main, &seed[..])
                .map_err(|e| ToolkitError::Bitcoin(BitcoinErrorKind::Bip32(e)))?
        }
        _ => unreachable!("check_settings refuses a --from node that holds no seed"),
    };
    if (args.passphrase.is_some() || args.passphrase_stdin)
        && !crate::seed_from::holds_seed(args.from.node)
    {
        let _ = writeln!(
            stderr,
            "warning: --passphrase ignored on --from xprv (no BIP-39 mnemonic to extend)",
        );
    }

    // The network rule (Spec B R8a.18, R8a.19): an xprv/tprv master's version
    // against the run, for every `--application` (N4), before any output.
    // A phrase typed now names no network (N6).
    let rule_run = crate::network_rule::RunNet::from_opt(args.network);
    {
        let sources: Vec<crate::network_rule::Source> = if args.from.node == NodeType::Xprv {
            crate::network_rule::KeySource::from_text(
                crate::network_rule::Who::plain("--from xprv"),
                from_value.trim(),
                vec![],
            )
            .map(crate::network_rule::Source::Key)
            .into_iter()
            .collect()
        } else {
            vec![]
        };
        let mut input =
            crate::network_rule::Input::new(rule_run, sources, crate::network_rule::Thing::Key);
        input.seed_only = crate::seed_from::holds_seed(args.from.node);
        crate::network_rule::enforce(&input, stderr)?;
    }
    // N12: every in-scope application prints secret material from secret input.
    crate::network_rule::record_secret_run(rule_run, true, false);

    let emit_network = args.network.unwrap_or(CliNetwork::Mainnet).network_kind();

    // cycle-15t — every `format_*` returns `SecretString` (length-only
    // redacting Debug; Display/Deref render verbatim so `writeln!` below is
    // byte-identical), so the rendered child secret scrubs on drop.
    let output: crate::secret_string::SecretString = match args.application.as_str() {
        "bip39" => {
            let words = args.length;
            let cli_lang = args.language.unwrap_or_default();
            let (lang_code, bip39_lang) = resolve_bip85_language(cli_lang)?;
            bip85::format_bip39_phrase(&master, lang_code, bip39_lang, words, args.index)?
        }
        "hd-seed" => bip85::format_hd_seed_wif(&master, args.index, emit_network)?,
        "xprv" => bip85::format_xprv_child(&master, args.index, emit_network)?,
        "hex" => {
            let n = args.length;
            bip85::format_hex_bytes(&master, n, args.index)?
        }
        "password-base64" => {
            let n = args.length;
            bip85::format_password_base64(&master, n, args.index)?
        }
        "password-base85" => {
            let n = args.length;
            bip85::format_password_base85(&master, n, args.index)?
        }
        "dice" => {
            let rolls = args.length;
            let sides = args
                .dice_sides
                .expect("check_settings refuses dice without --dice-sides");
            // The rolls are written as they are drawn (constant memory in
            // `--length`); no aggregate secret is built.
            let written = bip85::write_dice_rolls(&master, sides, rolls, args.index, stdout)
                .and_then(|()| writeln!(stdout).map_err(ToolkitError::Io));
            // Even a short prefix requires the private-output advisory.
            match written {
                Ok(()) => {}
                Err(ToolkitError::Io(e)) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
                Err(e) => return Err(e),
            }
            crate::network_rule::record_private_out();
            // Keep this early return in sync with the private-output tail below.
            crate::secret_advisory::emit_output_class_advisory(
                crate::secret_advisory::OutputClass::PrivateKeyMaterial,
                stderr,
            );
            return Ok(());
        }
        other => unreachable!("check_settings refuses --application {other:?}"),
    };

    writeln!(stdout, "{output}").map_err(ToolkitError::Io)?;
    crate::network_rule::record_private_out();
    // SPEC §4 — every in-scope app emits secret material; classify on stdout.
    crate::secret_advisory::emit_output_class_advisory(
        crate::secret_advisory::OutputClass::PrivateKeyMaterial,
        stderr,
    );
    Ok(())
}

/// `--language` names the language of the child, and for `phrase=` that of the
/// typed words too. Bare entropy (`entropy=`, an ms1 card that names no
/// language) has no words yet: wording it in the child's language would give
/// another seed. So the holder says which words the seed has, and this is the
/// refusal that names the way for each answer. `None`: nothing to refuse.
fn refuse_language_of_bare_entropy(args: &DeriveChildArgs) -> Option<String> {
    let language = args
        .language
        .filter(|l| *l != CliLanguage::English)?
        .human_name();
    let net = args
        .network
        .map(|n| format!(" --network {}", n.human_name()))
        .unwrap_or_default();
    let (source, node, to_key) = match args.from.node {
        NodeType::Entropy => (
            "--from entropy=",
            "entropy",
            "make its master key with `mnemonic convert --from entropy=- --to xprv",
        ),
        NodeType::Ms1 => (
            "this ms1 card",
            "ms1",
            "make the phrase with `mnemonic convert --from ms1=- --to phrase`, then its master key \
             with `mnemonic convert --from phrase=- --to xprv",
        ),
        _ => return None,
    };
    // Only a bip39 child has a language of its own.
    let english = if args.application == "bip39" {
        format!(
            "{to_key} --path m{net}` (with its --passphrase, if it has one), and use --from \
             xprv=- --language {language}"
        )
    } else {
        "drop --language".to_string()
    };
    Some(format!(
        "derive-child: {source} does not say which language its words are in, and another language \
         gives another seed. If its words are in english, {english}. If its words are in \
         {language}, make the phrase with `mnemonic convert --from {node}=- --to phrase --language \
         {language}`, and use --from phrase=- --language {language} (with its --passphrase, if it \
         has one)."
    ))
}

/// Final review M2 (spec R2): the settings, judged before any input is read.
/// The `--from` node, the application (SPEC §5 + §7: `rsa` and `rsa-gpg`
/// stay out of scope), its `--length` range and dice's `--dice-sides`.
fn check_settings(args: &DeriveChildArgs) -> Result<(), ToolkitError> {
    if args.from.node != NodeType::Xprv && !crate::seed_from::holds_seed(args.from.node) {
        return Err(ToolkitError::Usage(format!(
            "derive-child: --from must be xprv=<master-xprv>, phrase=, entropy=, ms1= or seedqr=; got {}",
            args.from.node.as_str(),
        )));
    }
    // BIP-85 hardens the index: it must be a valid BIP-32 child number.
    if args.index >= 0x8000_0000 {
        return Err(ToolkitError::Usage(format!(
            "derive-child: --index {} is out of range; BIP-85 indices are 0..=2147483647",
            args.index,
        )));
    }
    if args.dice_sides.is_some() && args.application != "dice" {
        return Err(ToolkitError::Usage(format!(
            "--dice-sides is used only with --application dice, not with --application {}; drop \
             --dice-sides.",
            args.application
        )));
    }
    // An ms1 card is judged in `run`, once it is read: it may name its language.
    if args.from.node == NodeType::Entropy {
        if let Some(text) = refuse_language_of_bare_entropy(args) {
            return Err(ToolkitError::Usage(text));
        }
    }
    let length = args.length;
    let range = |app: &'static str, ok: bool, valid_text: &'static str| {
        if ok {
            Ok(())
        } else {
            Err(ToolkitError::DeriveChildLengthOutOfRange {
                app,
                length,
                valid_text,
            })
        }
    };
    match args.application.as_str() {
        "rsa" | "rsa-gpg" => Err(ToolkitError::DeriveChildUnsupportedApp),
        "bip39" => range(
            "bip39",
            matches!(length, 12 | 15 | 18 | 21 | 24),
            "12 | 15 | 18 | 21 | 24 words",
        ),
        "hd-seed" | "xprv" => reject_length(length),
        "hex" => range("hex", (16..=64).contains(&length), "16..=64 bytes"),
        "password-base64" => range(
            "password-base64",
            (20..=86).contains(&length),
            "20..=86 chars",
        ),
        "password-base85" => range(
            "password-base85",
            (10..=80).contains(&length),
            "10..=80 chars",
        ),
        "dice" => {
            range(
                "dice",
                (1..=bip85::DICE_MAX_ROLLS).contains(&length),
                "1..=2^31-1 rolls",
            )?;
            if args.dice_sides.is_none() {
                return Err(ToolkitError::Usage(
                    "--application dice requires --dice-sides <N> (number of sides; >=2)".into(),
                ));
            }
            Ok(())
        }
        other => Err(ToolkitError::BadInput(format!(
            "derive-child: --application {other:?} is not recognized; \
             expected one of: bip39, hd-seed, xprv, hex, password-base64, \
             password-base85, dice (or out-of-scope: rsa, rsa-gpg)",
        ))),
    }
}

/// SPEC §7 — `hd-seed` / `xprv` ignore `--length 0` (sentinel for grammar-
/// uniformity); any non-zero value triggers the not-applicable refusal.
fn reject_length(length: u32) -> Result<(), ToolkitError> {
    if length != 0 {
        return Err(ToolkitError::DeriveChildLengthNotApplicable);
    }
    Ok(())
}

/// SPEC v0.8 §4 — map `CliLanguage` → (BIP-85 path language code,
/// `bip39::Language` for wordlist selection). BIP-85 language codes per
/// <https://github.com/bitcoin/bips/blob/master/bip-0085.mediawiki> §"Application: BIP39":
///
/// | Code | Language               |
/// |------|------------------------|
/// | 0    | English                |
/// | 1    | Japanese               |
/// | 2    | Korean                 |
/// | 3    | Spanish                |
/// | 4    | Chinese (Simplified)   |
/// | 5    | Chinese (Traditional)  |
/// | 6    | French                 |
/// | 7    | Italian                |
/// | 8    | Czech                  |
/// | 9    | Portuguese             |
fn resolve_bip85_language(lang: CliLanguage) -> Result<(u32, bip39::Language), ToolkitError> {
    Ok(match lang {
        CliLanguage::English => (0, bip39::Language::English),
        CliLanguage::Japanese => (1, bip39::Language::Japanese),
        CliLanguage::Korean => (2, bip39::Language::Korean),
        CliLanguage::Spanish => (3, bip39::Language::Spanish),
        CliLanguage::SimplifiedChinese => (4, bip39::Language::SimplifiedChinese),
        CliLanguage::TraditionalChinese => (5, bip39::Language::TraditionalChinese),
        CliLanguage::French => (6, bip39::Language::French),
        CliLanguage::Italian => (7, bip39::Language::Italian),
        CliLanguage::Czech => (8, bip39::Language::Czech),
        CliLanguage::Portuguese => (9, bip39::Language::Portuguese),
    })
}

// ============================================================================
// SPEC v0.9.0 §1 item 1 — argv-leakage closure helpers
// ============================================================================

/// Per-occurrence `secret-in-argv` stderr advisory emission for
/// `derive-child`. The two inline-secret sites are `--from <node>=<inline>`
/// (xprv or phrase) and `--passphrase <inline>`; each fires its own
/// advisory if the inline form is used.
fn emit_secret_in_argv_advisories<E: Write>(args: &DeriveChildArgs, stderr: &mut E) {
    use crate::secret_advisory::secret_in_argv_warning;
    // v0.26.0 §I1 fold: skip sentinel-bearing values; user opted into
    // the @env: leak-mitigation channel.
    if args.from.value != "-" && !crate::env_sentinel::is_private_ref(&args.from.value) {
        let node = args.from.node.as_str();
        let flag = format!("--from {node}=");
        let alt = format!("--from {node}=-");
        secret_in_argv_warning(stderr, &flag, &alt);
    }
    crate::passphrase_input::emit_argv_note(
        args.passphrase.as_deref(),
        args.passphrase_stdin,
        stderr,
    );
}

/// v0.26.0 §3 — cheap pre-check for `@env:` sentinels on `derive-child`'s
/// secret-bearing flag surfaces (`--passphrase`, secret-bearing
/// `--from <node>=`).
fn needs_env_sentinel_resolution(args: &DeriveChildArgs) -> bool {
    let pp = args
        .passphrase
        .as_deref()
        .map(crate::env_sentinel::is_private_ref)
        .unwrap_or(false);
    let from =
        args.from.node.is_secret_bearing() && crate::env_sentinel::is_private_ref(&args.from.value);
    pp || from
}

/// v0.26.0 §3 — resolve `@env:<VAR>` sentinels across `derive-child`'s
/// secret-bearing flag surfaces.
fn resolve_env_sentinels(args: &DeriveChildArgs) -> Result<DeriveChildArgs, ToolkitError> {
    use crate::env_sentinel::resolve_env_var_sentinel;
    let mut owned = args.clone();
    if let Some(pp) = owned.passphrase.as_ref() {
        // F-687: only `@env:` resolves here; `-` is stdin, read in `run`.
        if crate::env_sentinel::is_private_ref(pp) {
            owned.passphrase = Some(crate::passphrase_input::resolve_env(pp)?);
        }
    }
    if owned.from.node.is_secret_bearing() {
        let flag = format!("--from {}=", owned.from.node.as_str());
        owned.from.value = resolve_env_var_sentinel(&owned.from.value, &flag)?;
    }
    Ok(owned)
}

// ============================================================================
// Path B-lite Site 1 — derive-child handler-scope pin coverage.
//
// Tests assert `attempts_for_test() > baseline` after a production code path
// that should pin. record_attempt fires unconditionally on every
// pin_pages_for call (mlock.rs:97), independent of the FAIL_MODE harness
// and cfg(test) gating (per-crate-not-per-build, RFC 1604).
//
// derive_child::run is the canonical Site 1 exemplar; bundle / verify_bundle
// / convert handlers follow the same pattern (R1 reviewer verifies them by
// reading source — they're 1-3 pin lines each per SPEC §2 row 5).
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// Test BIP-32 master xprv (BIP-32 §"Test Vectors" m at depth 0).
    /// Stable; deterministically derives to a valid bip39 entropy at index 0.
    const TEST_XPRV: &str =
        "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";

    /// Site 1 — `derive_child::run` pins `from_value` and `stdin_passphrase`
    /// after they're bound (post `derive_child.rs:122`). The cascading
    /// Site 4 pin inside `format_bip39_phrase` also fires along this path.
    /// The test only asserts `> baseline`, so any pin call along the path
    /// passes — R1 reviewer separately verifies Site 1 pin specifically by
    /// reading source.
    #[test]
    fn site_1_derive_child_run_invokes_pin() {
        use std::io::Cursor;
        let args = DeriveChildArgs {
            from: FromInput {
                node: NodeType::Xprv,
                value: TEST_XPRV.to_string(),
            },
            application: "bip39".to_string(),
            length: 12,
            index: 0,
            network: None,
            language: None,
            passphrase: None,
            passphrase_stdin: false,
            passphrase_exact: false,
            dice_sides: None,
        };
        let mut stdin = Cursor::new(Vec::<u8>::new());
        let mut stdout = Vec::<u8>::new();
        let mut stderr = Vec::<u8>::new();
        let baseline = mnemonic_toolkit::mlock::attempts_for_test();
        let _ = run(&args, &mut stdin, &mut stdout, &mut stderr);
        assert!(
            mnemonic_toolkit::mlock::attempts_for_test() > baseline,
            "derive_child::run must invoke pin_pages_for along the cmd-handler path; \
             attempts counter did not increment",
        );
    }
}
