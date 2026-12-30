//! Batch 5/5b: an ms1, mt1 or transaction value on argv is ACCEPTED with a
//! warning, never refused for its shape (design/SPEC_repair_move.md §2.1,
//! §3.2 items 2, 4, 5, 6, §3.3; architect-argv-batch5-1130 section C, rows
//! R-tk1 .. R-tk13). Each test function carries its row name.
//!
//! Public vectors only: `mt-codec`'s `mt1_v1.json` (`even`) and the BIP-93 ms1
//! vector the toolkit's other tests use.

use assert_cmd::Command;
use std::io::Write;

const S: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn run(args: &[&str], stdin: &str) -> (Option<i32>, String, String) {
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .write_stdin(stdin.to_string())
        .output()
        .unwrap();
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

fn mt1_set() -> Vec<String> {
    let corpus: serde_json::Value = serde_json::from_str(mt_codec::VECTORS_V1_JSON).unwrap();
    corpus["vectors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["label"] == "even")
        .unwrap()["strings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

fn raw_hex() -> String {
    let corpus: serde_json::Value = serde_json::from_str(mt_codec::VECTORS_V1_JSON).unwrap();
    corpus["vectors"][0]["raw_hex"]
        .as_str()
        .unwrap()
        .to_string()
}

/// The bearer warning for argument `n` of `l` characters; `ending` is the
/// architect's `<E>`.
fn w_b(n: usize, l: usize, ending: &str) -> String {
    format!(
        "warning: argument {n} ({l} characters) looks like a bearer string (a signed \
         transaction, a PSBT or an mt1 string); it is now in your shell history. {ending}"
    )
}

/// The secret warning.
fn w_s(n: usize, l: usize, taken: bool) -> String {
    let ending = if taken {
        "It was taken as ms1 input."
    } else {
        "It was not taken as ms1 input; the channel below names what reads it."
    };
    format!(
        "warning: argument {n} ({l} characters) looks like a secret (an ms1 share); it is \
         now in your shell history. {ending}"
    )
}

const MT1_TAKEN: &str = "It was taken as mt1 input.";
const NOT_TX: &str =
    "It was not taken as a transaction or PSBT; the channel below names what reads it.";

/// The block `stderr` must start with: the warning lines, the header, the
/// channel lines at 8 spaces, a blank line, and the history block.
fn block(warnings: &[String], channels: &[&str]) -> String {
    let mut s = String::new();
    for w in warnings {
        s.push_str(w);
        s.push('\n');
    }
    s.push_str("  Use a private channel next time:\n");
    for c in channels {
        s.push_str(&format!("        {c}\n"));
    }
    s.push_str(
        "\n  While a command runs, every user of this machine can read its arguments (`ps`, /proc/$PID/cmdline), and `mnemonic` cannot prevent that. Your shell has ALREADY written the line to its history. If other people have accounts here, treat the secret as seen.\n  YOUR SHELL MAY HAVE KEPT THIS COMMAND",
    );
    s
}

fn history_blocks(stderr: &str) -> usize {
    stderr
        .matches("YOUR SHELL MAY HAVE KEPT THIS COMMAND")
        .count()
}

/// The history block for `words` on this system, one line each, at `indent`.
fn history(words: &str, indent: &str) -> String {
    crate::history_text::text(words, std::env::consts::OS).join(&format!("\n{indent}"))
}

/// No 16-symbol window of `material` (letters and digits, lowercased) in
/// `text`.
fn leaks(material: &str, text: &str) -> bool {
    let norm = |s: &str| {
        s.chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase()
    };
    let m: Vec<char> = norm(material).chars().collect();
    let t = norm(text);
    m.windows(16)
        .any(|w| t.contains(&w.iter().collect::<String>()))
}

const INSPECT_LINE: &str = "--ms1 -   (stdin)";
const REPAIR_MS1_LINE: &str = "--ms1 -   (stdin; or --ms1 @env:VAR, or --ms1 --in FILE)";
const REPAIR_MT1_LINE: &str = "mnemonic repair --mt1 < FILE   (or --mt1 --in FILE)";
const MS_SHARES_LINE: &str =
    "mnemonic ms-shares combine --share -   (stdin, one share; or --share @env:VAR, once per share)";

#[test]
fn r_tk1() {
    let (code, out, err) = run(&["inspect", "--ms1", S], "");
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out.lines().count(), 6, "{out}");
    assert!(
        err.starts_with(&block(&[w_s(3, 50, true)], &[INSPECT_LINE])),
        "{err}"
    );
    assert!(!err.contains("secret material on argv"), "{err}");
    assert_eq!(history_blocks(&err), 1, "{err}");
    // The history block names the verb the holder typed (s2 M-3).
    assert!(err.contains(&history("mnemonic inspect", "  ")), "{err}");
    assert!(!leaks(S, &err) && !leaks(S, &out), "{err}");
}

#[test]
fn r_tk2() {
    let (code, out, err) = run(&["inspect", S], "");
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out.lines().count(), 6, "{out}");
    assert!(
        err.starts_with(&block(&[w_s(2, 50, true)], &[INSPECT_LINE])),
        "{err}"
    );
    assert!(!err.contains("secret material on argv"), "{err}");
    assert!(!leaks(S, &err), "{err}");
}

#[test]
fn r_tk3() {
    let (code, _out, err) = run(&["ms-shares", "combine", "--share", S], "");
    assert_eq!(code, Some(2), "{err}");
    assert!(
        err.starts_with(&block(&[w_s(4, 50, true)], &[MS_SHARES_LINE])),
        "{err}"
    );
    assert!(err.contains("the secret share (index 's')"), "{err}");
    assert!(!err.contains("secret material on argv"), "{err}");
    assert!(!leaks(S, &err), "{err}");
}

/// tk#239 s2 I-3: the `ms-shares` channel line is chosen by the verb's
/// subcommand, wherever a global flag sits before it.
#[test]
fn r_tk3_global_flag_before_the_verb() {
    let (code, _out, err) = run(
        &["--allow-argv-secret", "ms-shares", "combine", "--share", S],
        "",
    );
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains(MS_SHARES_LINE), "{err}");
    let arg = format!("ms1={S}");
    let (_, _out, err) = run(
        &[
            "--allow-argv-secret",
            "ms-shares",
            "split",
            "--threshold",
            "2",
            "--shares",
            "3",
            "--from",
            &arg,
        ],
        "",
    );
    assert!(!err.contains(MS_SHARES_LINE), "{err}");
    assert!(
        err.contains("--from ms1=-   (stdin; or --from ms1=@env:VAR)"),
        "{err}"
    );
}

#[test]
fn r_tk4() {
    let share = format!("ms1={S}");
    let (code, _out, err) = run(
        &["seed-xor", "combine", "--share", &share, "--shares", "1"],
        "",
    );
    assert_eq!(code, Some(64), "{err}");
    let fallback = "none on `mnemonic seed-xor combine`, which takes no ms1 card; \
                    `mnemonic inspect --ms1 -` and `mnemonic repair --ms1 -` read one from stdin";
    assert!(
        err.starts_with(&block(&[w_s(4, 54, false)], &[fallback])),
        "{err}"
    );
    assert!(
        err.contains("error: seed-xor only accepts phrase=<value> or phrase=-"),
        "{err}"
    );
    assert!(!leaks(S, &err), "{err}");
}

#[test]
fn r_tk5() {
    let share = format!("entropy={}", "0".repeat(32));
    let (code, out, err) = run(
        &[
            "seed-xor", "combine", "--share", &share, "--share", "phrase=-", "--shares", "2",
        ],
        "",
    );
    assert_eq!(code, Some(8), "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(
        err.contains(
            "--share phrase=-   (stdin, one share; or --share phrase=@env:VAR, once per share"
        ),
        "{err}"
    );
    assert!(!err.contains("--share entropy=-"), "{err}");
    assert!(!err.contains("--share ms1=-"), "{err}");
}

#[test]
fn r_tk6() {
    let slot = format!("@0.ms1={S}");
    let (code, _out, err) = run(
        &[
            "export-wallet",
            "--template",
            "bip84",
            "--slot",
            &slot,
            "--format",
            "sparrow",
        ],
        "",
    );
    assert_eq!(code, Some(2), "{err}");
    let fallback = "none on `mnemonic export-wallet`, which takes no ms1 card; \
                    `mnemonic inspect --ms1 -` and `mnemonic repair --ms1 -` read one from stdin";
    assert!(
        err.starts_with(&block(&[w_s(5, 57, false)], &[fallback])),
        "{err}"
    );
    assert!(
        err.contains("error: mnemonic export-wallet is watch-only by definition;"),
        "{err}"
    );
    assert!(!leaks(S, &err), "{err}");
}

#[test]
fn r_tk7() {
    let ms1 = format!("@0.ms1={S}");
    let phrase = format!("@1.phrase={PHRASE}");
    let (code, out, err) = run(&["bundle", "--slot", &ms1, "--slot", &phrase], "");
    assert_eq!(code, Some(8), "{err}");
    assert!(out.is_empty(), "{out}");
    let head = format!(
        "{}\n  Use a private channel next time:\n        --slot @N.ms1=-\n\nmnemonic: argument 4 on ARGV (--slot @1.phrase=)",
        w_s(3, 57, false)
    );
    assert!(err.starts_with(&head), "{err}");
    assert!(!err.contains("argument 2 on ARGV"), "{err}");
    assert_eq!(history_blocks(&err), 1, "{err}");
    assert!(!leaks(S, &err) && !err.contains("abandon"), "{err}");
}

#[test]
fn r_tk8() {
    let hex = raw_hex();
    let (code, _out, err) = run(&["decode-address", &hex], "");
    assert_eq!(code, Some(2), "{err}");
    let line = "none on `mnemonic decode-address`; `mt encode --in FILE` (or `mt encode < FILE`) \
                reads a signed raw transaction or a finalized PSBT";
    assert!(
        err.starts_with(&block(&[w_b(2, hex.chars().count(), NOT_TX)], &[line])),
        "{err}"
    );
    assert!(!leaks(&hex, &err), "{err}");
}

#[test]
fn r_tk9() {
    let set = mt1_set();
    let mut args = vec!["repair"];
    args.extend(set.iter().map(String::as_str));
    let (code, out, err) = run(&args, "");
    assert_eq!(code, Some(0), "{err}");
    let want: Vec<String> = (0..6).map(|i| w_b(2 + i, 87, MT1_TAKEN)).collect();
    assert!(err.starts_with(&block(&want, &[REPAIR_MT1_LINE])), "{err}");
    assert_eq!(out.lines().count(), 6, "{out}");
    assert_eq!(history_blocks(&err), 1, "{err}");
    assert!(!leaks(&set[0], &err), "{err}");
}

#[test]
fn r_tk10() {
    let set = mt1_set();
    let mut f = tempfile::NamedTempFile::new().unwrap();
    for s in &set[1..] {
        writeln!(f, "{s}").unwrap();
    }
    let path = f.path().to_str().unwrap().to_string();
    let (code, out, err) = run(&["repair", "--mt1", &set[0], "--in", &path], "");
    assert_eq!(code, Some(0), "{err}");
    assert!(
        err.starts_with(&block(&[w_b(3, 87, MT1_TAKEN)], &[REPAIR_MT1_LINE])),
        "{err}"
    );
    assert_eq!(out.lines().count(), 6, "{out}");
    assert_eq!(
        err.matches("looks like a bearer string").count(),
        1,
        "{err}"
    );
}

#[test]
fn r_tk11() {
    let (code, _out, err) = run(&["repair", "--in", S], "");
    assert_eq!(code, Some(32), "{err}");
    assert!(
        err.starts_with(&block(&[w_s(3, 50, false)], &[REPAIR_MS1_LINE])),
        "{err}"
    );
    assert!(
        err.contains(
            "error: repair: the --in value (argument 3, 50 characters) could not be opened: "
        ),
        "{err}"
    );
    assert!(!err.contains("hint:"), "{err}");
    assert_eq!(history_blocks(&err), 1, "{err}");
    assert!(!leaks(S, &err), "{err}");
}

#[test]
fn r_tk12() {
    let (code, out, err) = run(&["inspect", "--allow-argv-secret", S], "");
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out.lines().count(), 6, "{out}");
    assert!(
        err.starts_with(&block(&[w_s(3, 50, true)], &[INSPECT_LINE])),
        "{err}"
    );
    assert!(!err.contains("secret material on argv"), "{err}");
}

#[test]
fn r_tk13() {
    let (code, out, err) = run(&["repair", "--mt1=x"], "");
    assert_eq!(code, Some(2), "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(!err.contains("takes no value"), "{err}");
    assert!(!err.contains("warning:"), "{err}");
}

/// rv-tk259-i2-ms1-channel-restore (architect-secret-rest-1208 Q3): `restore
/// --from ms1=<v>` uses the share, so the warning says it was taken and names
/// the verb's own private channel.
const FROM_MS1_LINE: &str = "--from ms1=-   (stdin; or --from ms1=@env:VAR)";

#[test]
fn r_tk14_restore_from_ms1_is_taken() {
    let arg = format!("ms1={S}");
    let (code, out, err) = run(
        &[
            "restore",
            "--from",
            &arg,
            "--network",
            "signet",
            "--scheme",
            "bip84",
        ],
        "",
    );
    assert_eq!(code, Some(0), "{err}");
    assert!(out.contains("master fingerprint: 73c5da0a"), "{out}");
    assert!(
        err.starts_with(&block(&[w_s(3, 54, true)], &[FROM_MS1_LINE])),
        "{err}"
    );
    assert!(!err.contains("which takes no ms1 card"), "{err}");
    assert_eq!(history_blocks(&err), 1, "{err}");
    assert!(!leaks(S, &err) && !leaks(S, &out), "{err}");
}

#[test]
fn r_tk15_verify_nonce_from_ms1_is_taken() {
    let arg = format!("ms1={S}");
    let d = tempfile::tempdir().unwrap();
    let missing = d.path().join("absent.psbt");
    let (code, _out, err) = run(
        &[
            "verify-nonce",
            "--from",
            &arg,
            "--psbt",
            missing.to_str().unwrap(),
        ],
        "",
    );
    // The seed is read before the PSBT file (verify_nonce.rs, "The seed" then
    // "The files"); the missing file is the exit-32 error after it.
    assert_eq!(code, Some(32), "{err}");
    assert!(
        err.starts_with(&block(&[w_s(3, 54, true)], &[FROM_MS1_LINE])),
        "{err}"
    );
    assert!(!err.contains("which takes no ms1 card"), "{err}");
    assert!(!leaks(S, &err), "{err}");
}

/// The `--out` value of restore is a file name, never an ms1 read.
#[test]
fn r_tk16_restore_output_value_is_not_taken() {
    // In a temporary directory: the --out value is a real file name.
    let d = tempfile::tempdir().unwrap();
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .current_dir(d.path())
        .args([
            "restore",
            "--from",
            "phrase=-",
            "--network",
            "signet",
            "--scheme",
            "bip84",
            "--out",
            S,
        ])
        .write_stdin(format!("{PHRASE}\n"))
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert_eq!(o.status.code(), Some(0), "{err}");
    assert!(
        d.path().join(S).is_file(),
        "the --out value is used as the path"
    );
    assert!(
        err.starts_with(&block(&[w_s(9, 50, false)], &[FROM_MS1_LINE])),
        "{err}"
    );
}

/// The history block is that of `tests/history_text`, word for word, wherever it is printed: in
/// a warning two blanks in, in a refusal six. No step of it edits or clears a history by itself.
#[test]
fn the_history_text_is_word_for_word_in_warnings_and_refusals() {
    let set = mt1_set();
    let elided = format!("mtq{}", &set[0][3..]);
    let phrase = format!("phrase={PHRASE}");
    let broken = format!("{S}\n{S}");
    for (args, words, indent) in [
        (vec!["inspect", "--ms1", S], "mnemonic inspect", "  "),
        (vec!["repair", "--in", S], "mnemonic repair", "  "),
        (vec!["inspect", &elided], "mnemonic inspect", "  "),
        (vec![S], "mnemonic", "  "),
        (
            vec!["convert", "--from", &phrase, "--to", "xpub"],
            "mnemonic",
            "      ",
        ),
        (vec!["inspect", &broken], "mnemonic inspect", "  "),
    ] {
        let (_, _, err) = run(&args, "");
        let block = format!("\n{indent}{}\n", history(words, indent));
        assert_eq!(err.matches(&block).count(), 1, "{words}: {err}");
        for old in [
            "sed -i",
            "clear-session",
            "history -c",
            "history -d",
            "fc -",
            "TO PURGE",
            "Then look at your history",
        ] {
            assert!(!err.contains(old), "{old}: {err}");
        }
        assert_eq!(history_blocks(&err), 1, "{err}");
        let line = "A line break was typed inside an argument of that command, so bash and zsh \
                    keep it on more than one line: delete every one of them.";
        let want = usize::from(args.iter().any(|a| a.contains('\n')));
        assert_eq!(err.matches(line).count(), want, "{err}");
    }
}

/// A new transaction does not undo one that was typed: the history block of an
/// mt1 string or a transaction says so, once, and that of a seed does not. So
/// does a refusal of a call that holds one.
#[test]
fn a_typed_transaction_is_not_undone_by_a_new_one() {
    const ALONE: &str = "For a transaction or an mt1 string, a new one alone does not help: \
                         whoever has a copy can send the old one until one of its coins is spent \
                         in another transaction.";
    let set = mt1_set();
    let elided = format!("mtq{}", &set[0][3..]);
    let hex = raw_hex();
    let mut repair = vec!["repair", "--mt1"];
    repair.extend(set.iter().map(String::as_str));
    for (args, words) in [
        (repair, "mnemonic repair"),
        (vec!["inspect", &set[0]], "mnemonic inspect"),
        (vec!["inspect", &elided], "mnemonic inspect"),
        (vec!["decode-address", &hex], "mnemonic decode-address"),
    ] {
        let (_, _, err) = run(&args, "");
        let block = format!("\n  {}\n  {ALONE}\n", history(words, "  "));
        assert_eq!(err.matches(&block).count(), 1, "{words}: {err}");
        assert_eq!(err.matches(ALONE).count(), 1, "{words}: {err}");
    }
    for args in [["inspect", "--ms1", S], ["repair", "--ms1", S]] {
        let (_, _, err) = run(&args, "");
        assert_eq!(history_blocks(&err), 1, "{err}");
        assert!(!err.contains(ALONE), "{err}");
    }

    // A `--out` that is the `--in` file and reads as an ms1 card: no line.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("in.txt");
    std::fs::write(&file, set.join("\n")).unwrap();
    std::fs::hard_link(&file, dir.path().join(S)).unwrap();
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["repair", "--mt1", "--in", "in.txt", "--out", S])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(8), "{err}");
    assert!(err.contains("is the --in file"), "{err}");
    assert!(history_blocks(&err) >= 1, "{err}");
    assert!(!err.contains(ALONE), "{err}");

    // A refused call: the refusal's own block has the line, six blanks in, when
    // an mt1 string or a transaction stands on the same command line.
    let phrase = format!("phrase={PHRASE}");
    let block = format!("\n      {}\n      {ALONE}\n", history("mnemonic", "      "));
    let convert = ["convert", "--from", &phrase, "--to"];
    for args in [
        [&convert[..], &["xpub", &set[0]]].concat(),
        [&convert[..], &[&hex]].concat(),
        vec!["verify-bundle", "--network", "mainnet", "--ms1", &set[0]],
    ] {
        let (code, _, err) = run(&args, "");
        assert_eq!(code, Some(8), "{err}");
        assert_eq!(err.matches(&block).count(), 1, "{err}");
    }
    let (code, _, err) = run(&[&convert[..], &["xpub"]].concat(), "");
    assert_eq!(code, Some(8), "{err}");
    assert!(!err.contains(ALONE), "{err}");
}
