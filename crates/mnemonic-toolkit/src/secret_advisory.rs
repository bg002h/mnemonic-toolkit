//! Stderr advisory helpers for secret material.
//!
//! Two advisory classes live here:
//!
//! 1. **argv-leakage class** ([`secret_in_argv_warning`]) — emits a
//!    uniform `warning: secret material on argv (<flag>) — pipe via
//!    <alternative> to avoid /proc/$PID/cmdline exposure` line to stderr
//!    for each inline-secret occurrence. No dedup; callers emit one
//!    advisory per (flag, slot-index) so the user sees every leak site.
//!
//! 2. **stdout output-class** ([`emit_output_class_advisory`]) — emits a
//!    single stderr line classifying the worst-case security nature of what
//!    the command wrote to stdout (`PrivateKeyMaterial` / `WatchOnly` /
//!    `Template`). Added Cycle B (v0.38.2). The legacy D9
//!    `secret_on_stdout_warning{,_unconditional}` helpers were removed in
//!    Cycle B P3 (all call sites migrated to `emit_output_class_advisory`).
//!
//! Authoritative reference:
//! `design/SPEC_output_type_advisory.md`
//! `design/SPEC_secret_memory_hygiene_v0_9_0.md` §1 item 1 + survey §6
//! cross-cutting observation 4.

use std::io::Write;

/// Emit a `secret-in-argv` advisory naming `flag` and pointing at the
/// `alternative` stdin route. Errors writing to `stderr` are silently
/// swallowed (advisory is best-effort; users get a degraded warning if
/// stderr is closed, never a fatal).
pub fn secret_in_argv_warning<W: Write>(stderr: &mut W, flag: &str, alternative: &str) {
    // §3.2 item 4 (Batch 5b, Q5): an ms1 argument the value-shape layer already
    // warned about gets no second line from this advisory.
    if flag.contains("ms1") && crate::argv_shape::secret_warned() {
        return;
    }
    let _ = writeln!(
        stderr,
        "warning: secret material on argv ({flag}) — pipe via {alternative} to avoid /proc/$PID/cmdline exposure",
    );
}

/// Security class of what a command wrote to stdout. Variant declaration order
/// is ascending sensitivity (Template < MaybePublicKeys < WatchOnly < PrivateKeyMaterial) so
/// `#[derive(Ord)]`'s `.max()` returns the most-sensitive class. "inert" is the
/// ABSENCE of a class (modeled as `Option::None`), not a variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutputClass {
    Template,
    /// Strings of an md1 card that do not make the whole card: they do not tell
    /// whether it holds public keys.
    MaybePublicKeys,
    WatchOnly,
    PrivateKeyMaterial,
}

/// Max over the artifacts a command wrote to stdout; `None` == all-inert → no line.
pub fn worst_class_on_stdout(artifacts: &[OutputClass]) -> Option<OutputClass> {
    artifacts.iter().copied().max()
}

/// The output class of a repaired/inspected card, from its kind and `strings`,
/// the ones shown. An md1 card with public keys is watch-only, as `md repair`
/// says of it; only its content tells it from a keyless one.
pub fn card_class(kind: crate::repair::CardKind, strings: &[&str]) -> OutputClass {
    match kind {
        crate::repair::CardKind::Ms1 => OutputClass::PrivateKeyMaterial,
        crate::repair::CardKind::Mk1 => OutputClass::WatchOnly,
        crate::repair::CardKind::Md1 => {
            let opts = md_codec::DecodeOpts::partial();
            let card = match strings {
                [single] => md_codec::decode_md1_string_with_opts(single, opts),
                _ => md_codec::reassemble_with_opts(strings, opts),
            };
            match card {
                Ok(d) if d.tlv.pubkeys.as_ref().is_some_and(|k| !k.is_empty()) => {
                    OutputClass::WatchOnly
                }
                Ok(_) => OutputClass::Template,
                Err(_) => OutputClass::MaybePublicKeys,
            }
        }
    }
}

/// Emit the one-line stderr class advisory. Inert outputs do NOT call this.
pub fn emit_output_class_advisory<W: Write + ?Sized>(class: OutputClass, stderr: &mut W) {
    let line = match class {
        OutputClass::PrivateKeyMaterial =>
            "warning: stdout carries private key material (can spend) — encrypt it (e.g. '| age -e ...') or write it owner-only (e.g. 'umask 077; set -o noclobber' first, then '> file.txt')",
        OutputClass::WatchOnly => "note: stdout is watch-only — public keys only, cannot spend",
        OutputClass::MaybePublicKeys => "note: stdout may carry public keys (the strings printed cannot be read as a whole card); it cannot spend",
        OutputClass::Template => "note: stdout is a keyless descriptor template (no keys)",
    };
    let _ = writeln!(stderr, "{line}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warning_byte_exact_for_simple_flag() {
        let mut buf: Vec<u8> = Vec::new();
        secret_in_argv_warning(&mut buf, "--passphrase", "--passphrase-stdin");
        let s = String::from_utf8(buf).unwrap();
        assert_eq!(
            s,
            "warning: secret material on argv (--passphrase) — pipe via --passphrase-stdin to avoid /proc/$PID/cmdline exposure\n"
        );
    }

    #[test]
    fn warning_shape_for_slot_flag() {
        let mut buf: Vec<u8> = Vec::new();
        secret_in_argv_warning(&mut buf, "--slot @0.phrase=", "--slot @0.phrase=-");
        let s = String::from_utf8(buf).unwrap();
        assert!(s.starts_with("warning: secret material on argv (--slot @0.phrase=)"));
        assert!(s.contains("--slot @0.phrase=-"));
        assert!(s.ends_with("/proc/$PID/cmdline exposure\n"));
    }

    #[test]
    fn output_class_lattice_and_lines() {
        use super::{emit_output_class_advisory, worst_class_on_stdout, OutputClass::*};
        assert_eq!(worst_class_on_stdout(&[]), None);
        assert_eq!(
            worst_class_on_stdout(&[Template, WatchOnly]),
            Some(WatchOnly)
        );
        assert_eq!(
            worst_class_on_stdout(&[WatchOnly, PrivateKeyMaterial, Template]),
            Some(PrivateKeyMaterial)
        );
        let mut b = Vec::new();
        emit_output_class_advisory(PrivateKeyMaterial, &mut b);
        assert_eq!(String::from_utf8(b).unwrap(),
            "warning: stdout carries private key material (can spend) — encrypt it (e.g. '| age -e ...') or write it owner-only (e.g. 'umask 077; set -o noclobber' first, then '> file.txt')\n");
        let mut b = Vec::new();
        emit_output_class_advisory(WatchOnly, &mut b);
        assert_eq!(
            String::from_utf8(b).unwrap(),
            "note: stdout is watch-only — public keys only, cannot spend\n"
        );
        let mut b = Vec::new();
        emit_output_class_advisory(Template, &mut b);
        assert_eq!(
            String::from_utf8(b).unwrap(),
            "note: stdout is a keyless descriptor template (no keys)\n"
        );
    }

    #[test]
    fn card_kind_maps_to_class() {
        use super::{card_class, OutputClass};
        use crate::repair::CardKind;
        // md1 by its content: `tests/cli_repair_md1_class.rs`.
        assert_eq!(
            card_class(CardKind::Ms1, &[]),
            OutputClass::PrivateKeyMaterial
        );
        assert_eq!(card_class(CardKind::Mk1, &[]), OutputClass::WatchOnly);
    }
}
