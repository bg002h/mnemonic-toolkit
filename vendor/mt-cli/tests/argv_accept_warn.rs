//! FIX_mt_argv_1130 (Brian, Batch 5/5b, 2026-11-29): §8.2f no longer refuses.
//! A transaction, a PSBT, an `mt1` string or an elided chunk on the command line
//! is used as given, with a warning that never echoes it; the verb's normal
//! output and exit code follow. Rows `mt_argv_aw_01` .. `mt_argv_aw_28` of
//! `design/FIX_mt_argv_1130.md` §5 (aw_18-22 are the five rows moved out of
//! `refusals.rs`).
//!
//! Public vector `even` of `mt-codec/src/test_vectors/mt1_v1.json` (6 strings of
//! 87 characters, raw hex of 444; the elided set is 87 then five of 76).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

mod common;
mod history_text;
use common::argv_spellings;
use common::exit::{INVALID, IO, OK, REFUSED, USAGE};

// ── the texts (FIX §3 items 5 and 6) ────────────────────────────────────────

const E_MT1_TAKEN: &str = "It was taken as mt1 input.";
const E_TX_TAKEN: &str = "It was taken as transaction or PSBT input.";
const E_MT1_NOT: &str = "It was not taken as mt1 input; the channel below names what reads it.";
const E_TX_NOT: &str =
    "It was not taken as a transaction or PSBT; the channel below names what reads it.";
const PURGE: &str = "YOUR SHELL MAY HAVE KEPT THIS COMMAND";
const NEW_TRANSACTION: &str = "For a transaction or an mt1 string, a new one alone does not help: whoever has a copy can send \
                               the old one until one of its coins is spent in another transaction.";

/// The history steps for `surface`, then `mt`'s own last line, two blanks in from the margin.
fn history(surface: &str) -> String {
    history_text::text(surface, std::env::consts::OS)
        .iter()
        .map(String::as_str)
        .chain([NEW_TRANSACTION])
        .fold(String::new(), |all, l| all + "  " + l + "\n")
}

fn warning(n: usize, l: usize, ending: &str) -> String {
    format!(
        "warning: argument {n} ({l} characters) looks like a bearer string (a signed \
         transaction, a PSBT or an mt1 string); it is now in your shell history. {ending}"
    )
}

fn ch_mt1(verb: &str) -> String {
    format!("mt {verb} --in FILE   (or mt {verb} < FILE)")
}

const CH_TX: &str = "mt encode --in FILE   (or mt encode < FILE)";
const CH_TX_VERIFY: &str =
    "mt verify --transaction FILE --in SET   (or mt verify --transaction FILE < SET)";

/// The block that follows the last warning: the header, one line per warned
/// kind (sorted, deduplicated, 8 spaces), a blank line, the history steps for
/// `surface`, one blank line.
fn tail(channels: &[&str], surface: &str) -> String {
    let mut c: Vec<String> = channels.iter().map(|s| s.to_string()).collect();
    c.sort();
    c.dedup();
    let mut t = String::from("  Use a private channel next time:\n");
    for l in &c {
        t.push_str(&format!("        {l}\n"));
    }
    t.push('\n');
    t.push_str(&history(surface));
    t.push('\n');
    t
}

/// Every warning, then the tail: exactly what stderr starts with.
fn head(warnings: &[String], channels: &[&str], surface: &str) -> String {
    let mut h = warnings.join("\n");
    h.push('\n');
    h.push_str(&tail(channels, surface));
    h
}

// ── the run ──────────────────────────────────────────────────────────────────

struct Run {
    rc: i32,
    out: String,
    err: String,
}

fn mt_run(args: &[&str], stdin: Option<&[u8]>, dir: Option<&Path>) -> Run {
    let mut c = Command::new(assert_cmd::cargo::cargo_bin("mt"));
    c.env("PATH", "/nonexistent").args(args);
    if let Some(d) = dir {
        c.current_dir(d);
    }
    c.stdin(if stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    if let Some(bytes) = stdin {
        let _ = child.stdin.take().unwrap().write_all(bytes);
    }
    let o = child.wait_with_output().unwrap();
    Run {
        rc: o.status.code().unwrap(),
        out: String::from_utf8_lossy(&o.stdout).into_owned(),
        err: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

/// No 16 consecutive characters of `token` appear in `err` (FIX §3 item 8).
fn assert_no_echo(token: &str, err: &str, row: &str) {
    let chars: Vec<char> = token.chars().collect();
    for w in chars.windows(16) {
        let s: String = w.iter().collect();
        assert!(!err.contains(&s), "{row}: stderr echoes {s:?}\n{err}");
    }
}

fn flat(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn lines(s: &str) -> usize {
    s.lines().count()
}

struct Fx {
    _dir: tempfile::TempDir,
    dir: PathBuf,
    hex: String,
    s: Vec<String>,
    e: Vec<String>,
}

impl Fx {
    fn new() -> Fx {
        let corpus: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../mt-codec/src/test_vectors/mt1_v1.json"
            ))
            .unwrap(),
        )
        .unwrap();
        let v = corpus["vectors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["label"] == "even")
            .unwrap();
        let strs = |k: &str| -> Vec<String> {
            v[k].as_array()
                .unwrap()
                .iter()
                .map(|s| s.as_str().unwrap().to_string())
                .collect()
        };
        let d = tempfile::tempdir().unwrap();
        let fx = Fx {
            dir: d.path().to_path_buf(),
            hex: v["raw_hex"].as_str().unwrap().to_string(),
            s: strs("strings"),
            e: strs("strings_elided"),
            _dir: d,
        };
        fx.put("even.hex", &fx.hex);
        fx.put("even.mt1", &fx.s.join("\n"));
        fx.put("even.rest", &fx.s[1..].join("\n"));
        fx
    }

    fn put(&self, name: &str, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        let p = self.dir.join(name);
        std::fs::write(&p, format!("{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).unwrap();
    }

    fn run(&self, args: &[&str]) -> Run {
        mt_run(args, None, Some(&self.dir))
    }

    fn run_stdin(&self, args: &[&str], stdin: &str) -> Run {
        mt_run(args, Some(stdin.as_bytes()), Some(&self.dir))
    }
}

// ── aw_01 .. aw_07: every verb, the carrier it takes ─────────────────────────

#[test]
fn mt_argv_aw_01_encode_positional_hex_used_and_warned() {
    let fx = Fx::new();
    let base = ["encode", "--offline", "--input-value", "0:50"];
    let mut args = base.to_vec();
    args.push(&fx.hex);
    let r = fx.run(&args);
    let mut file_args = base.to_vec();
    file_args.extend(["--in", "even.hex"]);
    let f = fx.run(&file_args);
    assert_eq!(f.rc, OK, "{}", f.err);
    assert_eq!(r.rc, OK, "{}", r.err);
    assert_eq!(lines(&r.out), 6, "{}", r.err);
    assert_eq!(r.out, f.out, "stdout is byte-identical to --in FILE");
    let h = head(&[warning(5, 444, E_TX_TAKEN)], &[CH_TX], "mt encode");
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert_no_echo(&fx.hex, &r.err, "aw_01");
}

#[test]
fn mt_argv_aw_02_decode_positional_set_used_and_warned() {
    let fx = Fx::new();
    let mut args = vec!["decode", "--offline"];
    args.extend(fx.s.iter().map(String::as_str));
    let r = fx.run(&args);
    assert_eq!(r.rc, OK, "{}", r.err);
    assert_eq!(lines(&r.out), 1);
    let w: Vec<String> = (3..=8).map(|n| warning(n, 87, E_MT1_TAKEN)).collect();
    let h = head(&w, &[&ch_mt1("decode")], "mt decode");
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    for s in &fx.s {
        assert_no_echo(s, &r.err, "aw_02");
    }
    // §3 item 7: --quiet does not suppress it.
    let mut q = vec!["decode", "--offline", "--quiet"];
    q.extend(fx.s.iter().map(String::as_str));
    let r = fx.run(&q);
    assert_eq!(r.rc, OK, "{}", r.err);
    let w: Vec<String> = (4..=9).map(|n| warning(n, 87, E_MT1_TAKEN)).collect();
    let h = head(&w, &[&ch_mt1("decode")], "mt decode");
    assert!(r.err.starts_with(&h), "--quiet: got:\n{}", r.err);
}

#[test]
fn mt_argv_aw_03_verify_positional_set_used_and_warned() {
    let fx = Fx::new();
    let mut args = vec!["verify"];
    args.extend(fx.s.iter().map(String::as_str));
    let r = fx.run(&args);
    assert_eq!(r.rc, OK, "{}", r.err);
    let w: Vec<String> = (2..=7).map(|n| warning(n, 87, E_MT1_TAKEN)).collect();
    let h = head(&w, &[&ch_mt1("verify")], "mt verify");
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(
        r.err
            .contains("mt verify: OK — 6 chunks, set 0xd5717, transaction re-derives."),
        "{}",
        r.err
    );
    for s in &fx.s {
        assert_no_echo(s, &r.err, "aw_03");
    }
}

#[test]
fn mt_argv_aw_04_inspect_positional_set_used_and_warned() {
    let fx = Fx::new();
    let mut args = vec!["inspect", "--offline"];
    args.extend(fx.s.iter().map(String::as_str));
    let r = fx.run(&args);
    assert_eq!(r.rc, OK, "{}", r.err);
    assert_eq!(lines(&r.out), 12, "{}", r.out);
    let w: Vec<String> = (3..=8).map(|n| warning(n, 87, E_MT1_TAKEN)).collect();
    let h = head(&w, &[&ch_mt1("inspect")], "mt inspect");
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    for s in &fx.s {
        assert_no_echo(s, &r.err, "aw_04");
    }
}

#[test]
fn mt_argv_aw_05_repair_positional_set_used_and_warned() {
    let fx = Fx::new();
    let mut args = vec!["repair"];
    args.extend(fx.s.iter().map(String::as_str));
    let r = fx.run(&args);
    assert_eq!(r.rc, OK, "{}", r.err);
    assert_eq!(lines(&r.out), 6);
    let w: Vec<String> = (2..=7).map(|n| warning(n, 87, E_MT1_TAKEN)).collect();
    let h = head(&w, &[&ch_mt1("repair")], "mt repair");
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(
        r.err.contains("mt repair: no correction applied — "),
        "{}",
        r.err
    );
    for s in &fx.s {
        assert_no_echo(s, &r.err, "aw_05");
    }
}

#[test]
fn mt_argv_aw_06_decode_elided_set_used_and_warned() {
    let fx = Fx::new();
    let mut args = vec!["decode", "--offline"];
    args.extend(fx.e.iter().map(String::as_str));
    let r = fx.run(&args);
    assert_eq!(r.rc, OK, "{}", r.err);
    assert_eq!(lines(&r.out), 1);
    let w: Vec<String> =
        fx.e.iter()
            .enumerate()
            .map(|(i, s)| warning(3 + i, s.chars().count(), E_MT1_TAKEN))
            .collect();
    assert!(w[0].contains("(87 characters)"));
    assert!(w[1].contains("(76 characters)"));
    let h = head(&w, &[&ch_mt1("decode")], "mt decode");
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    for s in &fx.e {
        assert_no_echo(s, &r.err, "aw_06");
    }
}

#[test]
fn mt_argv_aw_07_encode_psbt_shape_used_and_warned() {
    let fx = Fx::new();
    let psbt = format!("cHNidP8BAHECAAAAAQ{}", "A".repeat(80));
    let r = fx.run(&["encode", "--offline", "--input-value", "0:50", &psbt]);
    assert_eq!(r.rc, INVALID, "{}", r.err);
    assert_eq!(lines(&r.out), 0);
    let h = head(&[warning(5, 98, E_TX_TAKEN)], &[CH_TX], "mt encode");
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(
        r.err.contains(
            "mt encode: REFUSED — §8.2e, input carries the PSBT magic but does not parse"
        ),
        "{}",
        r.err
    );
    assert_no_echo(&psbt, &r.err, "aw_07");
}

// ── aw_08 .. aw_12: the ending names the reader; the channel names the kind ──

#[test]
fn mt_argv_aw_08_decode_positional_hex_used_and_warned() {
    let fx = Fx::new();
    let r = fx.run(&["decode", "--offline", &fx.hex]);
    assert_eq!(r.rc, INVALID, "{}", r.err);
    assert_eq!(lines(&r.out), 0);
    let h = head(&[warning(3, 444, E_MT1_TAKEN)], &[CH_TX], "mt decode");
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(
        r.err.contains(
            "mt decode: REFUSED — §1.1e, this input is not an mt1 set (1 line(s), none of them mt1)"
        ),
        "{}",
        r.err
    );
    assert_no_echo(&fx.hex, &r.err, "aw_08");
}

#[test]
fn mt_argv_aw_09_encode_positional_mt1_used_and_warned() {
    let fx = Fx::new();
    let r = fx.run(&["encode", "--offline", "--input-value", "0:50", &fx.s[0]]);
    assert_eq!(r.rc, INVALID, "{}", r.err);
    assert_eq!(lines(&r.out), 0);
    let h = head(
        &[warning(5, 87, E_TX_TAKEN)],
        &[&ch_mt1("decode")],
        "mt encode",
    );
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(
        r.err.contains(
            "mt encode: REFUSED — §8.2e, input is 1 `mt1` string — that is mt encode's OUTPUT, not its input"
        ),
        "{}",
        r.err
    );
    assert_no_echo(&fx.s[0], &r.err, "aw_09");
}

#[test]
fn mt_argv_aw_10_no_verb_warns_not_taken() {
    let fx = Fx::new();
    let r = fx.run(&[&fx.s[0]]);
    assert_eq!(r.rc, USAGE, "{}", r.err);
    assert_eq!(lines(&r.out), 0);
    let h = head(&[warning(1, 87, E_MT1_NOT)], &[&ch_mt1("decode")], "mt");
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(r.err.contains("The mt CLI"), "{}", r.err);
    assert_no_echo(&fx.s[0], &r.err, "aw_10");
}

#[test]
fn mt_argv_aw_11_label_value_used_and_warned() {
    let fx = Fx::new();
    let r = fx.run(&[
        "encode",
        "--offline",
        "--input-value",
        "0:50",
        "--in",
        "even.hex",
        "--to-label",
        &fx.s[0],
    ]);
    assert_eq!(r.rc, OK, "{}", r.err);
    assert_eq!(lines(&r.out), 6);
    let h = head(
        &[warning(8, 87, E_MT1_NOT)],
        &[&ch_mt1("decode")],
        "mt encode",
    );
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(
        r.err.contains("argument 8"),
        "the legend names the label by position:\n{}",
        r.err
    );
    assert_no_echo(&fx.s[0], &r.err, "aw_11");
}

#[test]
fn mt_argv_aw_12_in_value_used_and_warned() {
    let fx = Fx::new();
    let r = fx.run(&["decode", "--offline", "--in", &fx.s[0]]);
    assert_eq!(r.rc, IO, "{}", r.err);
    let h = head(
        &[warning(4, 87, E_MT1_NOT)],
        &[&ch_mt1("decode")],
        "mt decode",
    );
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(r.err.contains("cannot read the --in file"), "{}", r.err);
    assert_eq!(r.err.matches(PURGE).count(), 1, "{}", r.err);
    assert!(!r.err.contains("as below"), "{}", r.err);
    assert_no_echo(&fx.s[0], &r.err, "aw_12");
}

// ── aw_13 .. aw_17 ───────────────────────────────────────────────────────────

#[test]
fn mt_argv_aw_13_override_is_accepted_and_changes_nothing() {
    let fx = Fx::new();
    let mut args = vec!["decode", "--offline", "--allow-argv-secret"];
    args.extend(fx.s.iter().map(String::as_str));
    let r = fx.run(&args);
    assert_eq!(r.rc, OK, "{}", r.err);
    assert_eq!(lines(&r.out), 1);
    let w: Vec<String> = (4..=9).map(|n| warning(n, 87, E_MT1_TAKEN)).collect();
    let h = head(&w, &[&ch_mt1("decode")], "mt decode");
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    let plain = fx.run(&["decode", "--offline", "--in", "even.mt1"]);
    assert_eq!(r.out, plain.out);
}

#[test]
fn mt_argv_aw_14_unquoted_groups_warn_and_name_the_remedy() {
    let fx = Fx::new();
    let r = fx.run(&["repair", "mt1p", "9h8j", "qq9q", "qqqq"]);
    assert_eq!(r.rc, INVALID, "{}", r.err);
    assert_eq!(lines(&r.out), 0);
    let h = head(
        &[warning(2, 4, E_MT1_TAKEN)],
        &[&ch_mt1("repair")],
        "mt repair",
    );
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(
        r.err
            .contains("mt repair: REFUSED — §3b, the full string is only 4 characters"),
        "{}",
        r.err
    );
    assert_eq!(
        r.err.lines().last().unwrap(),
        "if these are groups of one string, quote them as one argument: mt repair '<group> <group> …'",
        "{}",
        r.err
    );
}

#[test]
fn mt_argv_aw_15_short_mt1_prefix_positional() {
    let fx = Fx::new();
    let r = fx.run(&["decode", "--offline", "mt1abc"]);
    assert_eq!(r.rc, INVALID, "{}", r.err);
    let h = head(
        &[warning(3, 6, E_MT1_TAKEN)],
        &[&ch_mt1("decode")],
        "mt decode",
    );
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(
        r.err
            .contains("mt decode: REFUSED — §3b, the full string is only 6 characters"),
        "{}",
        r.err
    );
    assert!(!r.err.contains("quote them as one argument"), "{}", r.err);
}

#[test]
fn mt_argv_aw_16_stdin_and_in_lines_never_warn() {
    let fx = Fx::new();
    let a = fx.run_stdin(&["decode", "--offline", "-"], &fx.s.join("\n"));
    assert_eq!(a.rc, OK, "{}", a.err);
    assert_eq!(lines(&a.out), 1);
    assert!(!a.err.contains("warning: argument"), "{}", a.err);
    let b = fx.run(&["decode", "--offline", "--in", "even.mt1"]);
    assert_eq!(b.rc, OK, "{}", b.err);
    assert_eq!(lines(&b.out), 1);
    assert!(!b.err.contains("warning: argument"), "{}", b.err);
}

#[test]
fn mt_argv_aw_17_in_file_and_argv_material_are_one_set() {
    let fx = Fx::new();
    let r = fx.run(&["decode", "--offline", "--in", "even.rest", &fx.s[0]]);
    assert_eq!(r.rc, OK, "{}", r.err);
    assert_eq!(lines(&r.out), 1);
    let h = head(
        &[warning(5, 87, E_MT1_TAKEN)],
        &[&ch_mt1("decode")],
        "mt decode",
    );
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(!r.err.contains("--in was given too"), "{}", r.err);
    assert_no_echo(&fx.s[0], &r.err, "aw_17");
}

// ── aw_18 .. aw_22: the five rows moved out of refusals.rs ───────────────────

fn corpus_even() -> (String, Vec<String>) {
    let fx = Fx::new();
    (fx.hex.clone(), fx.s.clone())
}

#[test]
fn mt_argv_aw_18_transaction_on_argv_is_used_and_warned() {
    let fx = Fx::new();
    // The raw transaction as the VALUE of `--to-label`: used as given (a
    // label), warned, and the file `--in` is what encode reads.
    let r = fx.run(&[
        "encode",
        "--offline",
        "--input-value",
        "0:50",
        "--to-label",
        &fx.hex,
        "--in",
        "even.hex",
    ]);
    let control = fx.run(&[
        "encode",
        "--offline",
        "--input-value",
        "0:50",
        "--to-label",
        "x",
        "--in",
        "even.hex",
    ]);
    assert_eq!(r.rc, control.rc, "{}", r.err);
    assert_ne!(r.rc, REFUSED, "{}", r.err);
    assert_eq!(r.out, control.out);
    let h = head(&[warning(6, 444, E_TX_NOT)], &[CH_TX], "mt encode");
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(r.err.contains("shell history"), "{}", r.err);
    assert_no_echo(&fx.hex, &r.err, "aw_18");
}

#[test]
fn mt_argv_aw_19_a_real_mt1_string_on_argv_still_warns() {
    let fx = Fx::new();
    let r = fx.run(&["verify", &fx.s[0]]);
    fx.put("one.mt1", &fx.s[0]);
    let control = fx.run(&["verify", "--in", "one.mt1"]);
    assert_eq!(r.rc, control.rc, "{}", r.err);
    assert_ne!(r.rc, REFUSED, "{}", r.err);
    let h = head(
        &[warning(2, 87, E_MT1_TAKEN)],
        &[&ch_mt1("verify")],
        "mt verify",
    );
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(!r.err.contains("§8.2f"), "{}", r.err);
}

/// 5 verbs x 2 classes x 4 spellings; the warning, one purge block, no echo,
/// never exit 8.
#[test]
fn mt_argv_aw_20_no_spelling_of_a_bearer_argument_reaches_stderr() {
    let (raw, strs) = corpus_even();
    let mt1 = strs[0].clone();
    let mut rows = 0;
    for verb in ["encode", "decode", "verify", "inspect", "repair"] {
        for (class, carrier) in [("an mt1 string", &mt1), ("a raw transaction", &raw)] {
            for (spelling, arg) in [
                ("canonical", carrier.to_string()),
                ("leading-space", format!(" {carrier}")),
                ("trailing-space", format!("{carrier} ")),
                ("UPPERCASE", carrier.to_uppercase()),
            ] {
                rows += 1;
                let mut a = vec![verb, &arg];
                if verb == "encode" {
                    a.push("--offline");
                }
                let r = mt_run(&a, None, None);
                let where_ = format!("{verb} / {class} / {spelling}");
                let l = arg.chars().count();
                assert!(
                    r.err.starts_with(&format!(
                        "warning: argument 2 ({l} characters) looks like a bearer string"
                    )),
                    "{where_}: no warning first\n{}",
                    r.err
                );
                assert_eq!(r.err.matches(PURGE).count(), 1, "{where_}\n{}", r.err);
                assert!(
                    !argv_spellings::leaks(arg.trim(), &r.err),
                    "{where_}: the bearer material reached stderr\n{}",
                    r.err
                );
                assert_ne!(
                    r.rc, REFUSED,
                    "{where_}: no §8.2f refusal remains\n{}",
                    r.err
                );
            }
        }
    }
    assert_eq!(rows, 40);
}

fn grouped(s: &str, n: usize, sep: &str) -> String {
    s.chars()
        .collect::<Vec<_>>()
        .chunks(n)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(sep)
}

/// 5 verbs x 11 grouped and elided spellings: warned, never echoed, never 8.
#[test]
fn mt_argv_aw_21_grouped_and_elided_mt1_on_argv_warns_and_never_echoes() {
    let fx = Fx::new();
    let full = fx.s[0].clone();
    let elided = fx.e[1].clone();
    assert!(!elided.starts_with("mt1"));
    let all: Vec<String> = fx.s.iter().map(|s| grouped(s, 4, " ")).collect();
    let spellings: Vec<(&str, Vec<String>)> = vec![
        ("grouped 4, space", vec![grouped(&full, 4, " ")]),
        ("grouped 5, tab", vec![grouped(&full, 5, "\t")]),
        ("grouped 4, dash", vec![grouped(&full, 4, "-")]),
        (
            "grouped, UPPERCASE",
            vec![grouped(&full, 4, " ").to_uppercase()],
        ),
        (
            "grouped, `1` read as `l`",
            vec![grouped(&full.replacen("mt1", "mtl", 1), 4, " ")],
        ),
        ("elided", vec![elided.clone()]),
        ("elided, grouped 4", vec![grouped(&elided, 4, " ")]),
        (
            "elided, grouped, UPPERCASE",
            vec![grouped(&elided, 6, " ").to_uppercase()],
        ),
        ("the whole set, one token", vec![all.join(" ")]),
        (
            "--in <grouped>",
            vec!["--in".into(), grouped(&full, 4, " ")],
        ),
        (
            "--in=<grouped>",
            vec![format!("--in={}", grouped(&full, 4, " "))],
        ),
    ];
    let mut rows = 0;
    for verb in ["encode", "decode", "verify", "inspect", "repair"] {
        for (spelling, args) in &spellings {
            rows += 1;
            let mut a: Vec<&str> = vec![verb];
            a.extend(args.iter().map(String::as_str));
            let r = fx.run(&a);
            let where_ = format!("{verb} / {spelling}");
            let material = args.last().unwrap();
            let n = if args.len() == 2 { 3 } else { 2 };
            let l = material.chars().count();
            assert!(
                r.err.starts_with(&format!(
                    "warning: argument {n} ({l} characters) looks like a bearer string"
                )),
                "{where_}: no warning first\n{}",
                r.err
            );
            assert_eq!(r.err.matches(PURGE).count(), 1, "{where_}\n{}", r.err);
            assert!(
                !argv_spellings::leaks(material, &r.err),
                "{where_}: the bearer material reached stderr\n{}",
                r.err
            );
            assert_ne!(r.rc, REFUSED, "{where_}\n{}", r.err);
        }
    }
    assert_eq!(rows, 55);
}

/// 23 spellings x 5 verbs x {plain, with the override}: warned, never echoed.
#[test]
fn mt_argv_aw_22_reader_spellings_on_argv_warn_and_never_echo() {
    let mut rows = 0;
    for sp in argv_spellings::bearer()
        .into_iter()
        .filter(|s| s.classified)
    {
        for verb in ["encode", "decode", "verify", "inspect", "repair"] {
            for allow in [false, true] {
                rows += 1;
                let mut a: Vec<&str> = vec![verb];
                if allow {
                    a.push("--allow-argv-secret");
                }
                a.push(&sp.token);
                if verb == "encode" {
                    a.push("--offline");
                }
                let r = mt_run(&a, None, None);
                let where_ = format!("{verb} / {} / override {allow}", sp.name);
                let n = if allow { 3 } else { 2 };
                let l = sp.token.chars().count();
                assert!(
                    r.err.starts_with(&format!(
                        "warning: argument {n} ({l} characters) looks like a bearer string"
                    )),
                    "{where_}: no warning first\n{}",
                    r.err
                );
                assert_eq!(r.err.matches(PURGE).count(), 1, "{where_}\n{}", r.err);
                assert!(
                    !argv_spellings::leaks(&sp.token, &r.err),
                    "{where_}: the bearer material reached stderr\n{}",
                    r.err
                );
                assert_ne!(r.rc, REFUSED, "{where_}\n{}", r.err);
            }
        }
    }
    assert_eq!(rows, 23 * 5 * 2);
}

// ── aw_23 .. aw_28: the rows the architect's rulings and the review added ────

#[test]
fn mt_argv_aw_23_encode_argv_with_in_is_two_inputs() {
    let fx = Fx::new();
    let r = fx.run(&[
        "encode",
        "--offline",
        "--input-value",
        "0:50",
        "--in",
        "even.hex",
        &fx.hex,
    ]);
    assert_eq!(Some(r.rc), Some(USAGE), "{}", r.err);
    assert_eq!(lines(&r.out), 0);
    let h = head(&[warning(7, 444, E_TX_NOT)], &[CH_TX], "mt encode");
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(
        r.err
            .contains("mt encode: REFUSED — §10.10, --in and argument 7 name two different inputs"),
        "{}",
        r.err
    );
    let f = flat(&r.err);
    assert!(
        f.contains("Drop argument 7 to read the file, or drop --in to read argument 7."),
        "{}",
        r.err
    );
    assert!(
        f.contains(
            "`--in` names a file and argument 7 (444 characters) is a transaction typed on the command line, and mt reads exactly one input. Picking either one silently could give you the answer for the input you did not mean, at exit 0. mt refuses rather than choosing for you."
        ),
        "{}",
        r.err
    );
    assert_no_echo(&fx.hex, &r.err, "aw_23");
}

#[test]
fn mt_argv_aw_24_encode_argv_with_dash_is_two_inputs() {
    let fx = Fx::new();
    let r = fx.run_stdin(
        &["encode", "--offline", "--input-value", "0:50", "-", &fx.hex],
        &fx.hex,
    );
    assert_eq!(Some(r.rc), Some(USAGE), "{}", r.err);
    assert_eq!(lines(&r.out), 0);
    let h = head(&[warning(6, 444, E_TX_NOT)], &[CH_TX], "mt encode");
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(
        r.err
            .contains("mt encode: REFUSED — §10.10, `-` and argument 6 name two different inputs"),
        "{}",
        r.err
    );
    let f = flat(&r.err);
    assert!(
        f.contains("Drop argument 6 to read standard input, or drop `-` to read argument 6."),
        "{}",
        r.err
    );
    assert!(
        f.contains(
            "`-` names standard input and argument 6 (444 characters) is a transaction typed on the command line, and mt reads exactly one input."
        ),
        "{}",
        r.err
    );
    assert_no_echo(&fx.hex, &r.err, "aw_24");
}

#[test]
fn mt_argv_aw_25_repair_in_file_and_argv_material_are_one_set() {
    let fx = Fx::new();
    let r = fx.run(&["repair", "--in", "even.rest", &fx.s[0]]);
    assert_eq!(r.rc, OK, "{}", r.err);
    assert_eq!(lines(&r.out), 6);
    let want: Vec<&str> = fx.s.iter().map(String::as_str).collect();
    assert_eq!(r.out.lines().collect::<Vec<_>>(), want, "index order");
    let h = head(
        &[warning(4, 87, E_MT1_TAKEN)],
        &[&ch_mt1("repair")],
        "mt repair",
    );
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
}

#[test]
fn mt_argv_aw_26_group_size_value_warns_and_is_not_a_number() {
    let fx = Fx::new();
    let r = fx.run(&["encode", "--offline", "--group-size", &fx.s[0]]);
    assert_eq!(r.rc, USAGE, "{}", r.err);
    let h = head(
        &[warning(4, 87, E_MT1_NOT)],
        &[&ch_mt1("decode")],
        "mt encode",
    );
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(
        r.err.contains(
            "error: argument 4 (87 characters) is not a value mt accepts for '--group-size <N>'"
        ),
        "{}",
        r.err
    );
    assert_eq!(r.err.matches(PURGE).count(), 1, "{}", r.err);
    assert_no_echo(&fx.s[0], &r.err, "aw_26");
}

#[test]
fn mt_argv_aw_27_five_whole_strings_get_no_quote_remedy() {
    let fx = Fx::new();
    let mut args = vec!["decode", "--offline"];
    args.extend(fx.s[..5].iter().map(String::as_str));
    let r = fx.run(&args);
    assert_eq!(r.rc, INVALID, "{}", r.err);
    let w: Vec<String> = (3..=7).map(|n| warning(n, 87, E_MT1_TAKEN)).collect();
    let h = head(&w, &[&ch_mt1("decode")], "mt decode");
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(
        r.err
            .contains("mt decode: REFUSED — §1.1, the set does not verify"),
        "{}",
        r.err
    );
    assert!(!r.err.contains("quote them as one argument"), "{}", r.err);
}

#[test]
fn mt_argv_aw_28_verify_transaction_value_warns_with_verify_channel() {
    let fx = Fx::new();
    let r = fx.run(&["verify", "--in", "even.mt1", "--transaction", &fx.hex]);
    assert_eq!(r.rc, IO, "{}", r.err);
    let h = head(&[warning(5, 444, E_TX_NOT)], &[CH_TX_VERIFY], "mt verify");
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert!(
        r.err
            .contains("mt verify: REFUSED — §1.1, cannot read the --transaction file"),
        "{}",
        r.err
    );
    assert_eq!(r.err.matches(PURGE).count(), 1, "{}", r.err);
    assert_no_echo(&fx.hex, &r.err, "aw_28");
}

// ── aw_29, aw_30: `-` beside argv material reads stdin (FIX §3 item 3) ──────

#[test]
fn mt_argv_aw_29_decode_dash_beside_argv_material_reads_stdin() {
    let fx = Fx::new();
    let rest = fx.s[1..].join("\n");
    let r = fx.run_stdin(&["decode", "--offline", "-", &fx.s[0]], &rest);
    assert_eq!(r.rc, OK, "{}", r.err);
    assert_eq!(lines(&r.out), 1);
    let h = head(
        &[warning(4, 87, E_MT1_TAKEN)],
        &[&ch_mt1("decode")],
        "mt decode",
    );
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
    assert_no_echo(&fx.s[0], &r.err, "aw_29");
}

#[test]
fn mt_argv_aw_30_repair_dash_beside_argv_material_reads_stdin() {
    let fx = Fx::new();
    let rest = fx.s[1..].join("\n");
    let r = fx.run_stdin(&["repair", "-", &fx.s[0]], &rest);
    assert_eq!(r.rc, OK, "{}", r.err);
    assert_eq!(lines(&r.out), 6);
    let want: Vec<&str> = fx.s.iter().map(String::as_str).collect();
    assert_eq!(r.out.lines().collect::<Vec<_>>(), want, "index order");
    let h = head(
        &[warning(3, 87, E_MT1_TAKEN)],
        &[&ch_mt1("repair")],
        "mt repair",
    );
    assert!(r.err.starts_with(&h), "got:\n{}\nwant head:\n{h}", r.err);
}

/// Duplicate options fail before a verb runs, even for a dense value that
/// the carrier classifier did not recognise. Keep the purge recipe singular.
#[test]
fn conflicting_options_warn_once_for_dense_values_only() {
    let fx = Fx::new();
    let dotted = grouped(&fx.s[0], 4, ".");
    for (value, count) in [
        ("ordinary.txt", 0),
        (dotted.as_str(), 1),
        (fx.s[0].as_str(), 1),
    ] {
        for joined in [false, true] {
            let option = format!("--in={value}");
            let mut args = vec!["decode", "--in", "first.txt"];
            if joined {
                args.push(&option);
            } else {
                args.extend(["--in", value]);
            }
            let r = fx.run(&args);
            assert_eq!(r.rc, USAGE);
            assert!(r.out.is_empty());
            assert!(r.err.contains("cannot be used multiple times"));
            assert!(!r.err.contains(value));
            assert_eq!(r.err.matches(PURGE).count(), count);
        }
    }
}

#[test]
fn decode_in_dash_reads_stdin_alongside_argv_material() {
    let fx = Fx::new();
    let rest = fx.s[1..].join("\n");
    let r = fx.run_stdin(&["decode", "--offline", "--in", "-", &fx.s[0]], &rest);
    assert_eq!(r.rc, OK, "{}", r.err);
    assert_eq!(lines(&r.out), 1);
    assert_no_echo(&fx.s[0], &r.err, "decode --in -");
}

/// MT-03 (plant mt03-emptysurface): the purge recipe on the ArgumentConflict path
/// matches the verb that was typed, not bare `mt`.
#[test]
fn conflict_purge_recipe_matches_the_typed_verb() {
    let fx = Fx::new();
    // A dotted value is dense but not a recognised carrier, so only the
    // ArgumentConflict path can warn about it (an `mt1` value is caught earlier).
    let dotted = grouped(&fx.s[0], 4, ".");
    let r = fx.run(&["decode", "--in", "first.txt", "--in", dotted.as_str()]);
    assert_eq!(r.rc, USAGE);
    assert_eq!(r.err.matches(PURGE).count(), 1, "{}", r.err);
    assert!(
        r.err.contains(r#"history delete --contains "mt decode""#),
        "{}",
        r.err
    );
}

/// mt-argconflict-purge-after-footer: the purge paragraph stands before
/// clap's closing line, which is printed once and last.
#[test]
fn mt_argconflict_purge_after_footer() {
    const FOOTER: &str = "For more information, try '--help'.";
    let fx = Fx::new();
    let dotted = grouped(&fx.s[0], 4, ".");
    let r = fx.run(&["decode", "--in", "first.txt", "--in", dotted.as_str()]);
    assert_eq!(r.rc, USAGE);
    assert_eq!(r.err.matches(FOOTER).count(), 1, "{}", r.err);
    assert!(r.err.ends_with(&format!("\n\n{FOOTER}\n")), "{}", r.err);
    assert!(r.err.contains(PURGE), "{}", r.err);
}
