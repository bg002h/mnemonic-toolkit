//! `mnemonic electrum-decrypt` subcommand (v0.33.0 / Cycle 18).
//!
//! Surfaces the `electrum_crypto::decrypt_field` primitive (shipped Cycle 6a,
//! previously unused-by-CLI) as a standalone subcommand: decrypt an Electrum
//! field-encrypted secret (`base64(iv || aes-cbc(plaintext + PKCS7))`,
//! key = `sha256d(password)`) and emit the recovered plaintext — an
//! Electrum-native seed phrase or a BIP-32 xprv (the wallet's keystore type
//! determines which; the wire carries no discriminator, so the output is
//! emitted opaquely).
//!
//! Architecture: dedicated subcommand (NOT a `convert` source) per the
//! Cycle-18 architecture decision — the decrypted node-type is unknowable
//! before decryption, which `convert`'s commit-types-up-front model cannot
//! express. Mirrors the `cmd/seed_xor.rs` / `cmd/slip39.rs` secret-handling
//! template (Zeroizing + mlock + argv/stdout/world-readable advisories).

use crate::cmd::convert::read_stdin_to_string;
use crate::error::ToolkitError;
use clap::{ArgGroup, Args};
use mnemonic_toolkit::electrum_crypto::{decrypt_field, ElectrumDecryptError};
use std::io::{Read, Write};
use std::path::PathBuf;

#[derive(Args, Debug)]
#[command(group(
    // Exactly one password source is required (mirrors the repair.rs /
    // inspect.rs struct-level ArgGroup form). `--decrypt-password-stdin` is a
    // bool: a `false` does not count as present in the group.
    ArgGroup::new("decrypt_password_source")
        .args(["decrypt_password", "decrypt_password_file", "decrypt_password_stdin"])
        .required(true)
        .multiple(false),
))]
pub struct ElectrumDecryptArgs {
    /// Electrum field-encrypted secret as base64 (`iv || aes-cbc(...)`).
    /// `-` reads the base64 from stdin. NOT secret (it is ciphertext).
    #[arg(long = "ciphertext", value_name = "VALUE|-")]
    pub ciphertext: String,

    /// Decryption password. `-` reads it from stdin (same as
    /// `--decrypt-password-stdin`); `@env:VAR` reads it from an environment
    /// variable. Any other value is taken literally and emits an
    /// argv-leakage advisory — prefer `-`, `@env:VAR`,
    /// `--decrypt-password-file` or `--decrypt-password-stdin`.
    #[arg(long = "decrypt-password", value_name = "VALUE")]
    pub decrypt_password: Option<String>,

    /// Read the decryption password from a file (trailing newline stripped). `-` reads stdin; a file named `-` is `./-`.
    #[arg(long = "decrypt-password-file", value_name = "PATH")]
    pub decrypt_password_file: Option<PathBuf>,

    /// Read the decryption password from stdin (raw, NULL-byte preserving).
    #[arg(long = "decrypt-password-stdin")]
    pub decrypt_password_stdin: bool,

    /// Write a JSON envelope to PATH instead of plain text on stdout.
    #[arg(long = "json-out", value_name = "PATH")]
    pub json_out: Option<PathBuf>,
}

#[derive(serde::Serialize)]
struct ElectrumDecryptEnvelope<'a> {
    schema_version: &'a str,
    operation: &'a str,
    plaintext: &'a str,
}

/// Map a library-local `ElectrumDecryptError` to a CLI-boundary
/// `ToolkitError`. The two wrong-password / corruption failure modes
/// (`AesDecryptFailure` from PKCS7-unpad refusal, `Utf8DecodeFailure` from
/// a non-UTF-8 result) are UNIFIED into one message so the CLI does not leak
/// which mode occurred.
fn map_electrum_decrypt_error(e: ElectrumDecryptError) -> ToolkitError {
    match e {
        ElectrumDecryptError::AesDecryptFailure | ElectrumDecryptError::Utf8DecodeFailure => {
            ToolkitError::BadInput(
                "electrum-decrypt: decryption failed (wrong password or corrupted ciphertext)"
                    .to_string(),
            )
        }
        other => ToolkitError::BadInput(format!("electrum-decrypt: {other}")),
    }
}

pub fn run<R: Read, W: Write, E: Write>(
    args: &ElectrumDecryptArgs,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<u8, ToolkitError> {
    // Single-stdin-per-invocation guard: `--ciphertext -` and
    // `--decrypt-password-stdin` both consume stdin.
    let ciphertext_uses_stdin = args.ciphertext == "-";
    // F-687b: `--decrypt-password -` and a `--decrypt-password-file` that IS
    // stdin read stdin too.
    let pw_reads_stdin = crate::passphrase_input::reads_stdin(
        args.decrypt_password.as_deref(),
        args.decrypt_password_stdin,
    ) || args
        .decrypt_password_file
        .as_deref()
        .is_some_and(crate::passphrase_input::path_is_stdin);
    if ciphertext_uses_stdin && pw_reads_stdin {
        return Err(ToolkitError::Usage(if args.decrypt_password_stdin {
            "--ciphertext=- and --decrypt-password-stdin cannot both read from stdin".to_string()
        } else {
            "--ciphertext=- and --decrypt-password - (or a --decrypt-password-file that is stdin) \
             cannot both read from stdin"
                .to_string()
        }));
    }

    // Resolve the password (exactly one form per the ArgGroup). Inline form
    // emits the argv-leakage advisory.
    // F-687b: `-` / `@env:VAR` / literal / `--decrypt-password-stdin` follow
    // the shared passphrase rule; only a literal gets the argv note.
    crate::passphrase_input::emit_argv_note_for(
        &crate::passphrase_input::DECRYPT_PASSWORD,
        args.decrypt_password.as_deref(),
        args.decrypt_password_stdin,
        stderr,
    );
    // `--decrypt-password-file -` is `--decrypt-password-stdin` (FIX_in_dash_stdin D1).
    let password_file_dash =
        args.decrypt_password_file.as_deref() == Some(std::path::Path::new("-"));
    // FIX_stdio_contract D5: a `--json-out` that is the `--decrypt-password-file` file (the
    // same path, a symlink, a hard link, or an alias of its descriptor) is refused before the
    // password file is read and before anything is written. `-` is stdin, never a file.
    if let (Some(out), Some(pw)) = (
        args.json_out.as_ref(),
        args.decrypt_password_file
            .as_ref()
            .filter(|_| !password_file_dash),
    ) {
        if crate::stdio_alias::same_file(out, pw) {
            return Err(ToolkitError::Refused(
                "electrum-decrypt: the --json-out file and the --decrypt-password-file file are the same file (the same path, a symlink or a hard link), and mnemonic does not write into a file it reads its input from. Write to a new name.".to_string(),
            ));
        }
    }
    let password: zeroize::Zeroizing<String> = if let Some(path) = args
        .decrypt_password_file
        .as_ref()
        .filter(|_| !password_file_dash)
    {
        let raw = std::fs::read_to_string(path).map_err(|e| {
            crate::error::read_error(
                format!("--decrypt-password-file: cannot read {}", path.display()),
                e,
            )
        })?;
        // Strip a single trailing newline (mirrors token/file conventions).
        zeroize::Zeroizing::new(raw.strip_suffix('\n').unwrap_or(&raw).to_string())
    } else {
        // `--decrypt-password <v>` or `--decrypt-password-stdin` (the ArgGroup
        // guarantees exactly one source).
        crate::passphrase_input::resolve_for(
            &crate::passphrase_input::DECRYPT_PASSWORD,
            args.decrypt_password.as_deref(),
            args.decrypt_password_stdin || password_file_dash,
            stdin,
        )?
        .ok_or_else(|| ToolkitError::Usage("electrum-decrypt: no password source".into()))?
    };
    let _pin_pw = mnemonic_toolkit::mlock::pin_pages_for(password.as_bytes());

    // Resolve the ciphertext (inline or stdin). Not secret → no advisory.
    let ciphertext: String = if ciphertext_uses_stdin {
        read_stdin_to_string(stdin)?
    } else {
        args.ciphertext.clone()
    };

    // Decrypt via the library primitive.
    let plaintext = decrypt_field(ciphertext.trim(), password.as_bytes())
        .map_err(map_electrum_decrypt_error)?;
    let _pin_pt = mnemonic_toolkit::mlock::pin_pages_for(plaintext.as_bytes());

    if let Some(path) = &args.json_out {
        let envelope = ElectrumDecryptEnvelope {
            schema_version: "1",
            operation: "electrum-decrypt",
            plaintext: plaintext.as_str(),
        };
        let json = serde_json::to_string_pretty(&envelope).map_err(|e| {
            ToolkitError::Internal(format!("electrum-decrypt: json serialize: {e}"))
        })?;
        let existed = crate::stdio_alias::existing_regular(path);
        mnemonic_io_lib::write::write_private(path, json.as_bytes()).map_err(|e| {
            ToolkitError::IoFailure(format!("electrum-decrypt: json-out write to {path:?}: {e}"))
        })?;
        crate::stdio_alias::replace_notice(stderr, "--json-out", path, existed, None);
    } else {
        writeln!(stdout, "{}", plaintext.as_str())
            .map_err(|e| ToolkitError::IoFailure(format!("electrum-decrypt: stdout write: {e}")))?;
        crate::secret_advisory::emit_output_class_advisory(
            crate::secret_advisory::OutputClass::PrivateKeyMaterial,
            stderr,
        );
    }
    Ok(0)
}
