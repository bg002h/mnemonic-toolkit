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

use std::io::{IsTerminal, Write};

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

/// The advisory line for `class` (ms-cli `SPEC_daybreak_ms1.md` 1.1 DP1; the
/// same four private-key lines as `ms`). `PrivateKeyMaterial` is picked by
/// where fd 1 goes and by whether the verb takes `--out FILE`; the other
/// classes ignore both. No line names a shell redirect: `set -o noclobber`
/// fails in fish, and `>` then overwrote an existing file at its old mode.
fn advisory_line(class: OutputClass, offers_out_file: bool, on_terminal: bool) -> &'static str {
    match (class, on_terminal, offers_out_file) {
        (OutputClass::PrivateKeyMaterial, true, true) =>
            "warning: stdout carries private key material (can spend) — it is on this screen and in the terminal's scrollback: clear both when done (or rerun with --out FILE)",
        (OutputClass::PrivateKeyMaterial, true, false) =>
            "warning: stdout carries private key material (can spend) — it is on this screen and in the terminal's scrollback: clear both when done",
        (OutputClass::PrivateKeyMaterial, false, true) =>
            "warning: stdout carries private key material (can spend) — encrypt it (e.g. '| age -e ...') or rerun with --out FILE, which writes it owner-only",
        (OutputClass::PrivateKeyMaterial, false, false) =>
            "warning: stdout carries private key material (can spend) — encrypt it (e.g. '| age -e ...')",
        (OutputClass::WatchOnly, _, _) => "note: stdout is watch-only — public keys only, cannot spend",
        (OutputClass::MaybePublicKeys, _, _) => "note: stdout may carry public keys (the strings printed cannot be read as a whole card); it cannot spend",
        (OutputClass::Template, _, _) => "note: stdout is a keyless descriptor template (no keys)",
    }
}

fn write_advisory<W: Write + ?Sized>(class: OutputClass, offers_out_file: bool, stderr: &mut W) {
    let on_terminal = std::io::stdout().is_terminal();
    let line = advisory_line(class, offers_out_file, on_terminal);
    let _ = writeln!(stderr, "{line}");
}

/// Emit the one-line stderr class advisory for a verb with no `--out FILE`
/// for its secret. Inert outputs do NOT call this.
pub fn emit_output_class_advisory<W: Write + ?Sized>(class: OutputClass, stderr: &mut W) {
    write_advisory(class, false, stderr);
}

/// The same for `mnemonic repair`, the one verb whose secret `--out FILE`
/// takes.
pub fn emit_output_class_advisory_offering_out<W: Write + ?Sized>(
    class: OutputClass,
    stderr: &mut W,
) {
    write_advisory(class, true, stderr);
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
        // The four DP1 lines, byte for byte as `ms` prints them.
        let line = |offers, terminal| super::advisory_line(PrivateKeyMaterial, offers, terminal);
        assert_eq!(line(true, true), "warning: stdout carries private key material (can spend) \u{2014} it is on this screen and in the terminal's scrollback: clear both when done (or rerun with --out FILE)");
        assert_eq!(line(false, true), "warning: stdout carries private key material (can spend) \u{2014} it is on this screen and in the terminal's scrollback: clear both when done");
        assert_eq!(line(true, false), "warning: stdout carries private key material (can spend) \u{2014} encrypt it (e.g. '| age -e ...') or rerun with --out FILE, which writes it owner-only");
        assert_eq!(line(false, false), "warning: stdout carries private key material (can spend) \u{2014} encrypt it (e.g. '| age -e ...')");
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

#[test]
fn manual_private_output_quotes_match_advisories() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/manual/src");
    let manual = std::fs::read_to_string(root.join("40-cli-reference/41-mnemonic.md"))
        .unwrap()
        .replace("\\|", "|");
    let quick = std::fs::read_to_string(root.join("20-quickstart/24-recover.md")).unwrap();
    let line = |file, tty| advisory_line(OutputClass::PrivateKeyMaterial, file, tty);
    assert!(quick.lines().any(|l| l == line(false, false)));
    for (file, tty, count) in [
        (false, false, 4),
        (false, true, 1),
        (true, false, 1),
        (true, true, 1),
    ] {
        let quoted = format!("`{}`", line(file, tty));
        assert_eq!(manual.matches(&quoted).count(), count, "{quoted}");
    }
}
