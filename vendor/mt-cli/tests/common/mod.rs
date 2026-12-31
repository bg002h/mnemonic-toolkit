//! Shared test scaffolding.
//!
//! **`node_stub` lives here because it was needed in TWO files and existed in
//! one.** An independent false-PASS review mutated `mt inspect` to behave as
//! though no node were ever reachable and the entire 117-test suite plus every
//! gate stayed green: `inspect`'s node-consultation path — the one a 2040
//! recoverer actually exercises — had no coverage at all, while `inspect.rs`'s
//! own module doc claimed the tests *"run both offline and with a node"*. The
//! stub was defined in `refusals.rs` and drove only `mt encode`.
//!
//! A `tests/common/` directory is not compiled as its own test binary, so this
//! is shared scaffolding rather than a fourth suite.

#![allow(dead_code)] // each test binary uses a different subset

use bitcoin::consensus::deserialize;

/// A stand-in `bitcoin-cli` that answers from a script rather than a chain.
///
/// **Not a convenience.** §8.5 and §6a are the two refusals that cannot fire
/// without a node, so testing them against the real one would make them
/// unrunnable in CI — and untested is how a refusal that never fires looks from
/// the outside.
///
/// **IT ANSWERS `getrawtransaction` PER TXID, and that is the whole point.**
/// An earlier version answered the same for every argument, which made it model
/// *"somebody else took the input"* and *"this transaction already confirmed"*
/// IDENTICALLY — they share `gettxout -> null` and a confirmed parent, and
/// differ only in whether the TRANSACTION'S OWN txid is on chain. A live node
/// found the defect that stub could not: `encode` refused a confirmed
/// transaction with *"this transaction can never be broadcast"* and told the
/// operator to build a new one, which is advice to pay twice.
pub struct Stub {
    dir: tempfile::TempDir,
    path: std::path::PathBuf,
}

/// Build a stub. `gettxout` is the raw JSON to return (empty = Core's null:
/// no output, exit 0), and `confirmations` maps a txid PREFIX to a
/// confirmation count; any txid not listed exits 5, Core's not-found code
/// (RPC_INVALID_ADDRESS_OR_KEY), which mt reads as NOT FOUND.
pub fn node_stub(gettxout: &str, confirmations: &[(&str, u32)]) -> Stub {
    // A `case` arm per known txid, matched by prefix so a test can name a txid
    // without pasting all 64 characters.
    let mut arms = String::new();
    for (txid, n) in confirmations {
        use core::fmt::Write as _;
        let _ = writeln!(arms, "    {txid}*) echo '{{\"confirmations\": {n}}}' ;;");
    }
    let script = format!(
        r#"#!/bin/sh
# bitcoin-cli's -stdin form: one argument per line.
verb=""; arg1=""
while read -r line; do
  if [ -z "$verb" ]; then verb="$line"
  elif [ -z "$arg1" ]; then arg1="$line"
  fi
done
case "$verb" in
  getblockcount)     echo 963832 ;;
  getindexinfo)      echo '{{"txindex": {{"synced": true, "best_block_height": 963832}}}}' ;;
  getnetworkinfo) echo '{{"version": 320100}}' ;;
  signrawtransactionwithkey) echo '{{"hex": "'"$arg1"'", "complete": true}}' ;;
  getblockchaininfo) echo '{{"chain": "regtest", "mediantime": 1700000000}}' ;;
  gettxout)          {gettxout} ;;
  getrawtransaction)
    case "$arg1" in
{arms}      *) exit 5 ;;
    esac ;;
  *) exit 1 ;;
esac
"#,
        gettxout = if gettxout.is_empty() {
            "exit 0".to_string()
        } else {
            format!("echo '{gettxout}'")
        },
    );
    // A DIRECTORY, not a NamedTempFile. A NamedTempFile stays open for writing
    // for its whole lifetime, and Linux refuses to exec a file that is open for
    // writing -- ETXTBSY. The failure is silent: exec fails, Node::find returns
    // None, and every chain row reads UNKNOWN, so the test reports "no node
    // reachable" rather than "the stub could not run".
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bitcoin-cli");
    std::fs::write(&path, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    Stub { dir, path }
}

impl Stub {
    pub fn path(&self) -> &std::path::Path {
        let _ = &self.dir; // the TempDir must outlive the path
        &self.path
    }
}

/// The txids of the fixture transaction and of its inputs' parents.
pub fn fixture_txids(v: &serde_json::Value) -> (String, Vec<String>) {
    let hex = v["raw_hex"].as_str().expect("fixture has no raw_hex");
    let tx: bitcoin::Transaction = deserialize(&hex_to_bytes(hex)).unwrap();
    let own = tx.compute_txid().to_string();
    let parents = tx
        .input
        .iter()
        .map(|i| i.previous_output.txid.to_string())
        .collect();
    (own, parents)
}

/// Hex to bytes. Duplicated from the suites rather than exported from them,
/// because a `tests/common/` module cannot depend on its own consumers.
pub fn hex_to_bytes(s: &str) -> Vec<u8> {
    s.trim()
        .as_bytes()
        .chunks(2)
        .map(|p| u8::from_str_radix(core::str::from_utf8(p).unwrap(), 16).unwrap())
        .collect()
}

/// The constellation exit codes (mnemonic-engrave
/// `SPEC_constellation_exit_codes.md` §3), as the tests name them. 1 to 63 are
/// sums of the six bits; 64 and 101 never combine.
pub mod exit {
    pub const OK: i32 = 0;
    pub const NO: i32 = 1;
    pub const INVALID: i32 = 2;
    pub const UNVERIFIED: i32 = 4;
    pub const REFUSED: i32 = 8;
    pub const REPAIRED: i32 = 16;
    pub const IO: i32 = 32;
    pub const USAGE: i32 = 64;
    pub const INTERNAL: i32 = 101;
}

/// §8.2f's argv spellings, shared by `refusals.rs` (the grids) and
/// `lib_repair.rs` (the classifier-equals-binary property row).
///
/// **The L1 review's C1 table, row for row** (review-diff-l1-r1-opus.md): each
/// is a bearer string as an operator might paste it, measured to reach clap
/// and be echoed whole at exit 64 before the fold. `classified` says whether
/// `argv_carrier` now names it (refused, exit 8, and admitted by
/// `--allow-argv-secret`); the rest reach clap, which must not echo them.
/// Public vectors only: the corpus's `even` vector and `p5_base.json`.
pub mod argv_spellings {
    pub struct Spelling {
        pub name: &'static str,
        pub token: String,
        pub classified: bool,
    }

    fn corpus() -> serde_json::Value {
        serde_json::from_str::<serde_json::Value>(mt_codec::VECTORS_V1_JSON).unwrap()["vectors"][0]
            .clone()
    }

    fn p5() -> serde_json::Value {
        serde_json::from_str(include_str!("../fixtures/p5_base.json")).unwrap()
    }

    /// `s` with the first `from` at index 3 or later replaced by `to`, `n`
    /// times: a misread past the prefix, where the reader autocorrects.
    fn misread(s: &str, from: char, to: char, n: usize) -> String {
        let mut c: Vec<char> = s.chars().collect();
        let mut left = n;
        for x in c.iter_mut().skip(3) {
            if left > 0 && *x == from {
                *x = to;
                left -= 1;
            }
        }
        assert_eq!(left, 0, "{s} has fewer than {n} {from:?} past the prefix");
        c.into_iter().collect()
    }

    fn grouped(s: &str, n: usize, sep: &str) -> String {
        s.chars()
            .collect::<Vec<_>>()
            .chunks(n)
            .map(|c| c.iter().collect::<String>())
            .collect::<Vec<_>>()
            .join(sep)
    }

    pub fn bearer() -> Vec<Spelling> {
        let v = corpus();
        let s = v["strings"][0].as_str().unwrap().to_string();
        let s2 = v["strings"][1].as_str().unwrap().to_string();
        let e = v["strings_elided"][1].as_str().unwrap().to_string();
        let hex = v["raw_hex"].as_str().unwrap().to_string();
        let psbt = p5()["finalized_psbt_b64"].as_str().unwrap().to_string();
        let mut zw = s.clone();
        zw.insert(40, '\u{200B}');
        let row = |name, token: String, classified| Spelling {
            name,
            token,
            classified,
        };
        vec![
            row("one `0` typed as `o`", misread(&s, '0', 'o', 1), true),
            row("one `l` typed as `1`", misread(&s, 'l', '1', 1), true),
            row("one `l` typed as `i`", misread(&s, 'l', 'i', 1), true),
            row("one `q` typed as `b`", misread(&s, 'q', 'b', 1), true),
            row("four confusables", misread(&s, 'q', 'o', 4), true),
            row(
                "UPPERCASE with an `O`",
                misread(&s, '0', 'o', 1).to_uppercase(),
                true,
            ),
            row("a trailing `.`", format!("{s}."), true),
            row("a trailing `,`", format!("{s},"), true),
            row("two strings joined by `,`", format!("{s},{s2}"), true),
            row("two strings joined by `; `", format!("{s}; {s2}"), true),
            row("curly quotes", format!("\u{201C}{s}\u{201D}"), true),
            row("backticks", format!("`{s}`"), true),
            row("parentheses", format!("({s})"), true),
            row("angle brackets", format!("<{s}>"), true),
            row("a U+200B inside", zw, true),
            row("a U+FEFF before", format!("\u{FEFF}{s}"), true),
            row("grouped with U+2011", grouped(&s, 4, "\u{2011}"), true),
            row("grouped with U+2013", grouped(&s, 4, "\u{2013}"), true),
            row("`in=` without `--`", format!("in={s}"), true),
            row(
                "raw hex, one character lost",
                hex[..hex.len() - 1].to_string(),
                true,
            ),
            row("raw hex, quoted", format!("\"{hex}\""), true),
            row("raw hex and `;`", format!("{hex};"), true),
            row("a stray quote before a PSBT", format!("'{psbt}"), true),
            // Past the classifier: no shape rule reaches these without
            // refusing ordinary values, so the parser must not echo them.
            row("grouped with `.`", grouped(&s, 4, "."), false),
            row("grouped with `/`", grouped(&s, 4, "/"), false),
            row("grouped with `_`", grouped(&s, 4, "_"), false),
            row("grouped with `:`", grouped(&s, 4, ":"), false),
            row("five confusables", misread(&s, 'q', 'o', 5), false),
            row(
                "an elided chunk with one `o`",
                misread(&e, '0', 'o', 1),
                false,
            ),
            row(
                "an elided chunk, ragged groups",
                {
                    let (a, b) = e.split_at(5);
                    let (b, c) = b.split_at(9);
                    format!("{a} {b} {c}")
                },
                false,
            ),
        ]
    }

    /// Values that are no carrier: none may be classified or refused.
    pub fn controls() -> Vec<String> {
        vec![
            "the rent and the tax payment due next week sent at dawn".into(),
            "the-rent-and-the-tax-payment-due-next-week-sent-at-dawn".into(),
            "the\trent\tand\tthe\ttax\tpayment\tdue\tnext\tweek\tsent\tat\tdawn".into(),
            "pay the rest to the cold wallet next week after the fee drops".into(),
            "mt1-2026-08-23-cold-storage-transfer.txt".into(),
            "mt1-2026-08-23-cold-storage-transfer-copy-for-the-bank-box".into(),
            "plate-set-seventeen-copy-for-the-safe-deposit-box".into(),
            "ca5e".repeat(16),
            "qpzry9x8gf2tvdw0s3jn54khce6mua7lqpzr".into(),
            format!("md1{}", "q".repeat(60)),
            // L1 review r2 I-2: `mt1-`/`mtl-` names and labels with at most 4
            // confusables, which the widened mt1 arm refused before it asked
            // a confusable piece for a string's layout.
            "mt1-plates-scanned-twenty-third-august-at-the-bank".into(),
            "mtl-transfer-to-the-cold-wallet-at-the-safe-deposit".into(),
            "MTL quarterly payment and the rent due next week sent at dawn".into(),
            "mt1 quarterly payment and the rent due next week sent at dawn".into(),
            "m t 1 quarterly payment and the rent due next week sent at dawn".into(),
        ]
    }

    /// Where a flag-value row reads its input from.
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum Stdin {
        /// The corpus vector's mt1 set.
        Set,
        /// The corpus vector's raw transaction.
        Tx,
    }

    /// One of mt's own flags taking an unclassified spelling as its value
    /// (L1 review r2 I-1, r3 I-1 and m-2). mt's own refusals, warnings and
    /// legend print these values, so each must be shown by position and
    /// length, never as typed.
    pub struct Placement {
        pub verb: &'static str,
        pub before: &'static [&'static str],
        pub flag: &'static str,
        /// `--flag=value` rather than `--flag value`.
        pub joined: bool,
        /// Put in front of the spelling (`0:` for `--input-value`).
        pub prefix: &'static str,
        pub stdin: Stdin,
        /// `--in <the set>` as well (for `--transaction`, `--bitcoin-cli`).
        pub with_in: bool,
    }

    pub fn flag_placements() -> Vec<Placement> {
        let p = |verb, before, flag, joined, prefix, stdin, with_in| Placement {
            verb,
            before,
            flag,
            joined,
            prefix,
            stdin,
            with_in,
        };
        vec![
            p("encode", &[], "--in", false, "", Stdin::Set, false),
            p("verify", &[], "--in", true, "", Stdin::Set, false),
            p("repair", &[], "--in", false, "", Stdin::Set, false),
            p("decode", &[], "--in", true, "", Stdin::Set, false),
            p("inspect", &[], "--in", false, "", Stdin::Set, false),
            p(
                "encode",
                &["--group-size", "4"],
                "--separator",
                false,
                "",
                Stdin::Tx,
                false,
            ),
            p(
                "repair",
                &["--group-size", "4"],
                "--separator",
                true,
                "",
                Stdin::Set,
                false,
            ),
            p("repair", &[], "--out", false, "", Stdin::Set, false),
            p("repair", &[], "--out", true, "", Stdin::Set, false),
            p("verify", &[], "--transaction", false, "", Stdin::Set, true),
            p("decode", &[], "--bitcoin-cli", false, "", Stdin::Set, true),
            p(
                "encode",
                &[],
                "--input-value",
                false,
                "0:",
                Stdin::Tx,
                false,
            ),
            p("encode", &[], "--input-value", true, "0:", Stdin::Tx, false),
            p("encode", &[], "--to-label", false, "", Stdin::Tx, false),
            p("encode", &[], "--from", true, "", Stdin::Tx, false),
            p("encode", &[], "--to", false, "", Stdin::Tx, false),
        ]
    }

    /// Lowercased with everything but ASCII letters and digits removed: the
    /// form a leak is measured in, so an echo regrouped, reflowed or split by
    /// any separator is still caught.
    fn alnum(s: &str) -> String {
        s.chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase()
    }

    /// Does any 16-symbol window of `material` appear in `stderr`?
    pub fn leaks(material: &str, stderr: &str) -> bool {
        let m: Vec<char> = alnum(material).chars().collect();
        let e = alnum(stderr);
        m.windows(16)
            .any(|w| e.contains(&w.iter().collect::<String>()))
    }
}

/// `mt repair` is hidden and deprecated (mnemonic-toolkit
/// `design/SPEC_repair_move.md` §6.1, H-mt). Once it has parsed it prints one
/// note on stderr: after decision 1f's notice (never first) and before the
/// write-failure line (which stays last, out.rs S1). Rows that pin `mt
/// repair`'s stderr go through [`repair_note::strip`].
#[allow(dead_code)]
pub mod repair_note {
    /// The note, exactly.
    pub const NOTE: &str = "note: `mt repair` is deprecated and will be removed in a later \
        release; use `mnemonic repair --mt1`, which reads the same input and exits the same way.";

    /// `stderr` without the note's line. Panics unless the note appears once,
    /// as a whole line, and is followed by nothing or by the one
    /// write-failure line.
    pub fn strip(stderr: &str) -> String {
        assert_eq!(
            stderr.matches(NOTE).count(),
            1,
            "the deprecation note appears exactly once:\n{stderr}"
        );
        let line = format!("{NOTE}\n");
        let at = stderr
            .find(&line)
            .unwrap_or_else(|| panic!("the note is a whole line:\n{stderr}"));
        let after = &stderr[at + line.len()..];
        assert!(
            after.is_empty()
                || (after.starts_with("mt: cannot write the output:")
                    && after.matches('\n').count() == 1
                    && after.ends_with('\n')),
            "only the write-failure line may follow the note:\n{stderr}"
        );
        format!("{}{}", &stderr[..at], after)
    }
}
