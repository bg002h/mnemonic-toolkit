//! `mnemonic verify-nonce` — check a signing device's nonces against the
//! deterministic schemes, with a test seed (`design/SPEC_verify_nonce.md`).
//!
//! The engine is `crate::verify_nonce`; this file reads the inputs, builds its
//! `Config` and prints the report (§6, §6a).

use std::io::{Read, Write};
use std::str::FromStr;

use bip39::Mnemonic;
use bitcoin::bip32::{DerivationPath, Xpriv};
use bitcoin::consensus::Decodable;
use bitcoin::Transaction;
use clap::{Args, ValueEnum};
use serde_json::json;

use crate::cmd::convert::{parse_from_input, NodeType};
use crate::error::ToolkitError;
use crate::language::CliLanguage;
use crate::verify_nonce::{self as engine, Config, Loaded, OriginPath, Report, Variant};

/// `--variant` (§4.4).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum CliVariant {
    /// Infer the ECDSA variant from the deciding signatures; taproot is
    /// checked against zero aux and reported unverifiable otherwise.
    Auto,
    /// ECDSA: RFC 6979 with no low-R grinding.
    Rfc6979,
    /// ECDSA: RFC 6979 with low-R grinding, stopping at the first low-R counter.
    #[value(name = "rfc6979-low-r")]
    Rfc6979LowR,
    /// Taproot: BIP 340 with all-zero auxiliary data (any other is a mismatch).
    #[value(name = "bip340-zero-aux")]
    Bip340ZeroAux,
}

/// `mnemonic verify-nonce` arguments.
#[derive(Args, Debug)]
pub struct VerifyNonceArgs {
    /// Test seed: `phrase=<v>` | `entropy=<hex>` | `ms1=<v>` | `seedqr=<digits>`,
    /// as on `restore`. Give the value as `-` (stdin) or `@env:VAR`; a literal
    /// secret on argv is refused (exit 8) unless `--allow-argv-secret`. Use a
    /// fresh test seed, never your real one.
    #[arg(long)]
    pub from: String,

    /// BIP-39 passphrase. `-` reads it from stdin (same as
    /// `--passphrase-stdin`); `@env:VAR` reads it from an environment variable.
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
    #[arg(long, value_enum)]
    pub language: Option<CliLanguage>,

    /// The PSBT the device returned (signature source): BIP 174 v0, binary or
    /// base64; `-` = stdin. Exactly one of `--psbt` / `--signed-tx`.
    #[arg(long)]
    pub psbt: Option<String>,

    /// The PSBT you gave the device: the source of every expectation (amounts,
    /// scripts, records, requested sighash). Required with `--signed-tx`;
    /// without it the check is weaker and cannot exit 0. `-` = stdin.
    #[arg(long = "unsigned-psbt")]
    pub unsigned_psbt: Option<String>,

    /// The signed transaction the device returned, hex; its scriptSigs and
    /// witnesses are the signature source. Needs `--unsigned-psbt`. `-` = stdin.
    #[arg(long = "signed-tx")]
    pub signed_tx: Option<String>,

    /// Master-to-key path, for a key the PSBT has no derivation record for.
    /// Bare `PATH` is tried for every input; `@i=PATH` for input i only.
    /// Repeatable, also several for one input.
    #[arg(long = "origin-path", value_parser = parse_origin_path)]
    pub origin_path: Vec<OriginPathArg>,

    /// Check only this input (repeatable).
    #[arg(long)]
    pub input: Vec<usize>,

    /// Expected scheme. `auto` infers the ECDSA variant and prints it; pin it
    /// on later runs.
    #[arg(long, value_enum, default_value_t = CliVariant::Auto)]
    pub variant: CliVariant,

    /// Also print the nonce scalars k. A nonce with its signature reveals the
    /// private key: stderr then carries a private-key-material advisory.
    #[arg(long = "show-nonce")]
    pub show_nonce: bool,

    /// One JSON object instead of the text report.
    #[arg(long)]
    pub json: bool,

    /// Leave out the explanation of the nonce types.
    #[arg(long = "no-explain")]
    pub no_explain: bool,
}

/// A parsed `--origin-path`.
#[derive(Debug, Clone)]
pub struct OriginPathArg {
    pub input: Option<usize>,
    pub path: DerivationPath,
}

fn parse_origin_path(s: &str) -> Result<OriginPathArg, String> {
    let (input, path) = match s.strip_prefix('@') {
        Some(rest) => {
            let (i, p) = rest
                .split_once('=')
                .ok_or("expected @<input>=<path>, e.g. @0=m/84h/1h/0h/0/3")?;
            let i: usize = i
                .parse()
                .map_err(|_| format!("input index {i:?} is not a number"))?;
            (Some(i), p)
        }
        None => (None, s),
    };
    let path = DerivationPath::from_str(path.trim())
        .map_err(|e| format!("{path:?} is not a BIP-32 path: {e}"))?;
    Ok(OriginPathArg { input, path })
}

/// A JSON write failure: an I/O error is 32 (§6), anything else a bug.
fn json_write_error(e: serde_json::Error) -> ToolkitError {
    if e.is_io() {
        ToolkitError::Io(e.into())
    } else {
        ToolkitError::Internal(format!("verify-nonce: json serialize: {e}"))
    }
}

fn bad(m: impl Into<String>) -> ToolkitError {
    ToolkitError::VerifyNonce(m.into())
}

fn read_source<R: Read>(v: &str, stdin: &mut R, what: &str) -> Result<Vec<u8>, ToolkitError> {
    let mut buf = Vec::new();
    if v == "-" {
        stdin
            .read_to_end(&mut buf)
            .map_err(|e| ToolkitError::IoFailure(format!("{what}: stdin read: {e}")))?;
    } else {
        buf = std::fs::read(v)
            .map_err(|e| ToolkitError::IoFailure(format!("{what}: cannot read file: {e}")))?;
    }
    Ok(buf)
}

fn load_psbt<R: Read>(v: &str, stdin: &mut R, what: &str) -> Result<Loaded, ToolkitError> {
    let b = read_source(v, stdin, what)?;
    let b = engine::raw::decode_psbt_file(&b).map_err(|e| bad(format!("{what}: {e}")))?;
    Loaded::from_bytes(&b, what).map_err(bad)
}

fn reads_stdin_path(v: &Option<String>) -> bool {
    v.as_deref().is_some_and(|v| {
        v == "-" || crate::passphrase_input::path_is_stdin(std::path::Path::new(v))
    })
}

/// Run `mnemonic verify-nonce`.
pub fn run<R: Read, W: Write, E: Write>(
    args: &VerifyNonceArgs,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    crate::passphrase_input::reading_verb();
    // ---- Command line alone (64), before anything is read ----
    match (&args.psbt, &args.signed_tx) {
        (None, None) | (Some(_), Some(_)) => {
            return Err(ToolkitError::Usage(
                "verify-nonce: exactly one of --psbt / --signed-tx is required".into(),
            ))
        }
        _ => {}
    }
    if args.signed_tx.is_some() && args.unsigned_psbt.is_none() {
        return Err(ToolkitError::Usage(
            "verify-nonce: --signed-tx needs --unsigned-psbt (the transaction carries no expectations)"
                .into(),
        ));
    }
    let from = parse_from_input(&args.from).map_err(ToolkitError::BadInput)?;
    let from_stdin = from.value == "-";
    crate::passphrase_input::refuse_second_stdin(&[
        (from_stdin, "--from <node>=-"),
        (
            crate::passphrase_input::reads_stdin(args.passphrase.as_deref(), args.passphrase_stdin),
            crate::passphrase_input::stdin_spelling(args.passphrase_stdin),
        ),
        (reads_stdin_path(&args.psbt), "--psbt -"),
        (reads_stdin_path(&args.unsigned_psbt), "--unsigned-psbt -"),
        (reads_stdin_path(&args.signed_tx), "--signed-tx -"),
    ])?;
    if !matches!(
        from.node,
        NodeType::Ms1 | NodeType::Phrase | NodeType::Entropy | NodeType::Seedqr
    ) {
        return Err(ToolkitError::BadInput(format!(
            "--from {} is not a seed source for verify-nonce (use phrase/entropy/ms1/seedqr)",
            from.node.as_str()
        )));
    }
    if !from_stdin && !crate::env_sentinel::is_private_ref(&from.value) {
        let node = args.from.split('=').next().unwrap_or("");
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

    // ---- The seed ----
    let passphrase = crate::passphrase_input::resolve_for_reading(
        args.passphrase.as_deref(),
        args.passphrase_stdin,
        args.passphrase_exact,
        stdin,
        stderr,
    )?
    .0;
    let from_value: zeroize::Zeroizing<String> = if from_stdin {
        crate::passphrase_input::read_seed_input(stdin)?
    } else {
        zeroize::Zeroizing::new(crate::env_sentinel::resolve_env_var_sentinel(
            &from.value,
            "--from",
        )?)
    };
    let (entropy, language): (zeroize::Zeroizing<Vec<u8>>, bip39::Language) =
        match from.node {
            NodeType::Ms1 => {
                let res = crate::slot_ms1::resolve_ms1_slot(&from_value, args.language, 0)?;
                (res.entropy, res.derive_language)
            }
            NodeType::Phrase => {
                let l = args.language.unwrap_or_default();
                let phrase_mnemonic =
                    Mnemonic::parse_in(l.into(), &*from_value).map_err(ToolkitError::Bip39)?;
                (
                    crate::derive_slot::entropy_in_language(&phrase_mnemonic, l.into()),
                    l.into(),
                )
            }
            NodeType::Seedqr => {
                let l = args.language.unwrap_or_default();
                let phrase = mnemonic_toolkit::seedqr::decode(&from_value)
                    .map_err(|e| crate::cmd::seedqr::map_seedqr_error(e, "verify-nonce"))?;
                let phrase_mnemonic =
                    Mnemonic::parse_in(l.into(), &phrase).map_err(ToolkitError::Bip39)?;
                (
                    crate::derive_slot::entropy_in_language(&phrase_mnemonic, l.into()),
                    l.into(),
                )
            }
            NodeType::Entropy => (
                zeroize::Zeroizing::new(hex::decode(from_value.trim()).map_err(|e| {
                    ToolkitError::BadInput(format!("--from entropy= hex-decode: {e}"))
                })?),
                bip39::Language::English,
            ),
            _ => unreachable!("seed-node guard above"),
        };
    let _pin = mnemonic_toolkit::mlock::pin_pages_for(&entropy[..]);
    let mnemonic = Mnemonic::from_entropy_in(language, &entropy).map_err(ToolkitError::Bip39)?;
    let seed = crate::derive_slot::derive_master_seed(&mnemonic, &passphrase);

    // ---- The files ----
    let device = match &args.psbt {
        Some(p) => Some(load_psbt(p, stdin, "--psbt")?),
        None => None,
    };
    let operator = match &args.unsigned_psbt {
        Some(p) => Some(load_psbt(p, stdin, "--unsigned-psbt")?),
        None => None,
    };
    let signed_tx = match &args.signed_tx {
        Some(p) => {
            let b = read_source(p, stdin, "--signed-tx")?;
            let t = std::str::from_utf8(&b).map_err(|_| bad("--signed-tx is not hex text"))?;
            let raw =
                hex::decode(t.trim()).map_err(|e| bad(format!("--signed-tx is not hex: {e}")))?;
            let mut s = &raw[..];
            let tx = Transaction::consensus_decode(&mut s)
                .map_err(|e| bad(format!("--signed-tx does not decode: {e}")))?;
            if !s.is_empty() {
                return Err(bad("--signed-tx has trailing bytes"));
            }
            Some(tx)
        }
        None => None,
    };

    // The master key goes straight into `cfg` (no named copy of this `Copy`
    // type), whose `Drop` scrubs it.
    let cfg = Config {
        master: Xpriv::new_master(bitcoin::NetworkKind::Test, &seed[..])
            .map_err(|e| ToolkitError::Bitcoin(crate::error::BitcoinErrorKind::Bip32(e)))?,
        device,
        operator,
        signed_tx,
        origin_paths: args
            .origin_path
            .iter()
            .map(|o| OriginPath {
                input: o.input,
                path: o.path.clone(),
            })
            .collect(),
        inputs: args.input.clone(),
        variant: match args.variant {
            CliVariant::Auto => Variant::Auto,
            CliVariant::Rfc6979 => Variant::Rfc6979,
            CliVariant::Rfc6979LowR => Variant::Rfc6979LowR,
            CliVariant::Bip340ZeroAux => Variant::Bip340ZeroAux,
        },
        show_nonce: args.show_nonce,
    };
    let report = engine::run(&cfg).map_err(|e| match e.strip_prefix("internal: ") {
        Some(m) => ToolkitError::Internal(format!("verify-nonce: {m}")),
        None => bad(e),
    })?;
    let code = report.bits.to_exit_code();

    if args.json {
        write_json(&report, args, code, stdout)?;
    } else {
        write_text(&report, args, stdout)?;
    }
    let missing: Vec<&engine::SigReport> = report
        .signatures
        .iter()
        .filter(|s| s.verdict == "unsigned")
        .collect();
    if report.no_seed_signature && missing.is_empty() {
        writeln!(
            stderr,
            "verify-nonce: no signature from this seed was found (master fingerprint {}); check the seed, the passphrase and --origin-path",
            report.fingerprint
        )
        .map_err(ToolkitError::Io)?;
    } else if report.no_seed_signature {
        writeln!(
            stderr,
            "verify-nonce: nothing checked: no seed key has signed (master fingerprint {})",
            report.fingerprint
        )
        .map_err(ToolkitError::Io)?;
    }
    for s in &missing {
        writeln!(
            stderr,
            "verify-nonce: missing signature: input {}, key {} ({})",
            s.input,
            s.pubkey.as_deref().unwrap_or("?"),
            s.origin_path.as_deref().unwrap_or("?")
        )
        .map_err(ToolkitError::Io)?;
    }
    if !missing.is_empty() {
        writeln!(stderr, "{MISSING_REMEDY}").map_err(ToolkitError::Io)?;
    }
    if args.show_nonce {
        crate::secret_advisory::emit_output_class_advisory(
            crate::secret_advisory::OutputClass::PrivateKeyMaterial,
            stderr,
        );
    }
    Ok(code)
}

const MISSING_REMEDY: &str = "verify-nonce: to get a missing signature, sign the PSBT with the device that holds that key and give the PSBT it returns as --psbt (or its transaction as --signed-tx, with --unsigned-psbt)";

const NO_UNSIGNED_LINE: &str =
    "expectations taken from the device's own PSBT; give --unsigned-psbt to check against yours";

fn header(s: &engine::SigReport) -> String {
    let mut h = format!("input {}  {}", s.input, s.script_type);
    if !s.path_label.is_empty() {
        h.push(' ');
        h.push_str(&s.path_label);
    }
    h.push_str("  ");
    h.push_str(&s.algorithm);
    if let Some(t) = &s.sighash_type {
        h.push_str("  ");
        h.push_str(t);
    }
    if let Some(p) = &s.origin_path {
        h.push_str("  ");
        h.push_str(p);
    }
    h
}

fn write_text<W: Write>(
    r: &Report,
    args: &VerifyNonceArgs,
    out: &mut W,
) -> Result<(), ToolkitError> {
    let io = ToolkitError::Io;
    for s in &r.signatures {
        writeln!(out, "{}", header(s)).map_err(io)?;
        if let Some(pk) = &s.pubkey {
            writeln!(out, "  key         {pk}").map_err(io)?;
        }
        let letter = if s.algorithm == "schnorr" { "R" } else { "r" };
        if let Some(e) = &s.expected_nonce {
            let what = match (s.algorithm.as_str(), s.verdict.as_str()) {
                ("schnorr", "unverifiable") => "zero-aux, not what the device used".to_string(),
                ("schnorr", _) => "zero-aux".to_string(),
                _ => format!(
                    "{}, counter {}",
                    s.variant.as_deref().unwrap_or("rfc6979"),
                    s.grind_counter.unwrap_or(0)
                ),
            };
            writeln!(out, "  expected {letter}  {e}  ({what})").map_err(io)?;
        }
        if let Some(o) = &s.observed_nonce {
            writeln!(out, "  observed {letter}  {o}").map_err(io)?;
        }
        if let Some(k) = &s.expected_k {
            writeln!(out, "  expected k  {k}").map_err(io)?;
        }
        if let Some(k) = &s.observed_k {
            writeln!(out, "  observed k  {k}").map_err(io)?;
        }
        match &s.reason {
            Some(reason) => writeln!(out, "  verdict     {} ({reason})", s.verdict).map_err(io)?,
            None => writeln!(out, "  verdict     {}", s.verdict).map_err(io)?,
        }
    }
    for e in &r.errors {
        let at = match (e.input, e.output) {
            (Some(i), _) => format!("input {i}"),
            (_, Some(j)) => format!("output {j}"),
            _ => "psbt".into(),
        };
        writeln!(out, "{at}  error {}: {}", e.error, e.message).map_err(io)?;
    }
    if let Some(v) = &r.variant_line {
        writeln!(out, "{v}").map_err(io)?;
    }
    if args.unsigned_psbt.is_none() {
        writeln!(out, "{NO_UNSIGNED_LINE}").map_err(io)?;
    }
    for n in &r.notes {
        writeln!(out, "note: {n}").map_err(io)?;
    }
    for d in &r.note_details {
        writeln!(out, "  {d}").map_err(io)?;
    }
    if r.notes.contains("device-finalized-psbt") {
        writeln!(out, "  remedy: sign without finalizing (Core finalize=false, BDK try_finalize: false), or extract the device's transaction and give it as --signed-tx with your --unsigned-psbt").map_err(io)?;
    }
    if r.notes.contains("device-completed-psbt") {
        writeln!(out, "  remedy: give the device a PSBT your coordinator already completed (Core: walletprocesspsbt with sign=false, bip32derivs=true)").map_err(io)?;
    }
    if r.no_seed_signature {
        writeln!(
            out,
            "no signature from this seed (master fingerprint {})",
            r.fingerprint
        )
        .map_err(io)?;
    }
    let seed_sigs = r.count("match")
        + r.count("mismatch")
        + r.count("unverifiable")
        + r.count("invalid-signature");
    writeln!(
        out,
        "summary: {} signature{} from this seed; {} match, {} mismatch, {} unverifiable, {} invalid, {} unsigned, {} not this seed",
        seed_sigs,
        if seed_sigs == 1 { "" } else { "s" },
        r.count("match"),
        r.count("mismatch"),
        r.count("unverifiable"),
        r.count("invalid-signature"),
        r.count("unsigned"),
        r.count("not-this-seed"),
    )
    .map_err(io)?;
    if !args.no_explain {
        writeln!(out).map_err(io)?;
        writeln!(out, "What the nonce types mean:").map_err(io)?;
        for (t, text) in engine::EXPLANATIONS {
            let mark = if r.seen.contains(t) { " [seen]" } else { "" };
            writeln!(out, "  {t}{mark}: {text}").map_err(io)?;
        }
    }
    Ok(())
}

fn write_json<W: Write>(
    r: &Report,
    args: &VerifyNonceArgs,
    code: u8,
    out: &mut W,
) -> Result<(), ToolkitError> {
    let mut notes: Vec<&str> = r.notes.iter().copied().collect();
    notes.sort_unstable();
    let mut v = json!({
        "schema_version": "1",
        "verb": "verify-nonce",
        "variant": {
            "requested": r.variant_requested,
            "inferred": r.variant_inferred,
            "deciding": r.variant_deciding,
        },
        "fingerprint": r.fingerprint,
        "signatures": r.signatures,
        "inputs": r.errors,
        "summary": {
            "match": r.count("match"),
            "mismatch": r.count("mismatch"),
            "unverifiable": r.count("unverifiable"),
            "invalid": r.count("invalid-signature"),
            "not_this_seed": r.count("not-this-seed"),
            "unsigned": r.count("unsigned"),
        },
        "notes": notes,
        "note_details": r.note_details,
        "exit_code": code,
    });
    if !args.no_explain {
        v["explanations"] = engine::EXPLANATIONS
            .iter()
            .map(|(t, text)| json!({"type": t, "seen": r.seen.contains(t), "text": text}))
            .collect();
    }
    serde_json::to_writer_pretty(&mut *out, &v).map_err(json_write_error)?;
    writeln!(out).map_err(ToolkitError::Io)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_error_names_flag_without_printing_typed_input() {
        for flag in ["--psbt", "--unsigned-psbt", "--signed-tx"] {
            let value = "private-placeholder\0";
            let error = read_source(value, &mut std::io::empty(), flag).unwrap_err();
            assert_eq!(error.exit_code(), 32);
            assert!(error.message().contains(flag));
            assert!(!error.message().contains("private-placeholder"));
        }
    }

    struct Full;
    impl Write for Full {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::from_raw_os_error(28))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// Review M5: a failed write of the JSON report is an I/O error (32), not
    /// a verify-nonce error (2).
    #[test]
    fn json_write_failure_is_io() {
        let e = serde_json::to_writer_pretty(Full, &json!({"a": 1})).unwrap_err();
        let t = json_write_error(e);
        assert!(matches!(t, ToolkitError::Io(_)), "{t:?}");
        assert_eq!(t.exit_code(), 32);
    }
}
