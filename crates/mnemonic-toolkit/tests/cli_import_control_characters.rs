//! Text of a wallet file never reaches the terminal with its control characters:
//! they could rewrite or hide a warning. Every string, field name and line of
//! every wallet fixture gets such characters in turn, and whatever the program
//! then says on stderr, or on stdout as text, holds none of them. A `--json`
//! document has its own escaping and is not looked at.

use serde_json::Value;
use std::io::Write as _;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

/// ESC, backspace, DEL, a C1 control, a line separator and a direction override.
const MIXED: &str = "\u{1b}[2K\u{8}\u{7f}\u{85}\u{2028}\u{202e}";
/// A carriage return by itself: a reader can take it for a line end.
const RETURN: &str = "\r";

fn run(args: &[&str], stdin: &str) -> (i32, String, String) {
    let mut child = Command::new(assert_cmd::cargo::cargo_bin("mnemonic"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A run that refuses before it reads closes the pipe.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn raw_control(text: &str) -> Option<char> {
    text.chars().find(|c| {
        (c.is_control() && !matches!(c, '\n' | '\t')) || matches!(c, '\u{2028}' | '\u{202e}')
    })
}

/// `text` with `bad` in its middle.
fn spoiled(text: &str, bad: &str) -> String {
    let at = text
        .char_indices()
        .nth(text.chars().count() / 2)
        .map_or(0, |(i, _)| i);
    format!("{}{bad}{}", &text[..at], &text[at..])
}

/// Every copy of `value` with one string or one field name spoiled.
fn spoiled_json(value: &Value, bad: &str) -> Vec<Value> {
    match value {
        Value::String(s) => vec![Value::String(spoiled(s, bad))],
        Value::Array(items) => (0..items.len())
            .flat_map(|i| {
                spoiled_json(&items[i], bad).into_iter().map(move |v| {
                    let mut copy = items.clone();
                    copy[i] = v;
                    Value::Array(copy)
                })
            })
            .collect(),
        Value::Object(fields) => {
            let mut out = Vec::new();
            for (name, v) in fields {
                for changed in spoiled_json(v, bad) {
                    let mut copy = fields.clone();
                    copy.insert(name.clone(), changed);
                    out.push(Value::Object(copy));
                }
                let mut copy = fields.clone();
                let v = copy.remove(name).unwrap();
                copy.insert(spoiled(name, bad), v);
                out.push(Value::Object(copy));
            }
            out
        }
        _ => Vec::new(),
    }
}

fn variants(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for bad in [MIXED, RETURN] {
        if let Ok(v) = serde_json::from_str::<Value>(text) {
            out.extend(spoiled_json(&v, bad).iter().map(Value::to_string));
        }
        let lines: Vec<&str> = text.lines().collect();
        if lines.len() <= 40 && !text.trim_start().starts_with(['{', '[']) {
            for i in 0..lines.len() {
                for changed in [spoiled(lines[i], bad), format!("{}{bad}", lines[i])] {
                    let mut copy: Vec<&str> = lines.clone();
                    copy[i] = &changed;
                    out.push(copy.join("\n") + "\n");
                }
            }
        }
    }
    out
}

#[test]
fn no_control_character_of_a_wallet_file_reaches_the_terminal() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/wallet_import");
    let mut jobs: Vec<(String, Vec<&'static str>, String)> = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue; // a directory
        };
        let name = path.file_name().unwrap().to_str().unwrap().to_string();
        let commands: &[&[&str]] = if name.contains("envelope") {
            &[
                &["bundle", "--import-json", "-"],
                &[
                    "export-wallet",
                    "--format",
                    "descriptor",
                    "--from-import-json",
                    "-",
                ],
                &[
                    "export-wallet",
                    "--format",
                    "bip388",
                    "--from-import-json",
                    "-",
                ],
            ]
        } else {
            &[
                &["import-wallet", "--blob", "-"],
                &["import-wallet", "--blob", "-", "--json"],
            ]
        };
        // The network of the file: the first one that does not refuse it (exit 8).
        let network = ["mainnet", "signet"]
            .into_iter()
            .find(|n| run(&[commands[0], &["--network", n][..]].concat(), &text).0 != 8)
            .unwrap_or("mainnet");
        for changed in variants(&text) {
            for command in commands {
                let args = [command, &["--network", network][..]].concat();
                jobs.push((name.clone(), args, changed.clone()));
            }
        }
    }
    assert!(jobs.len() > 2000, "only {} runs", jobs.len());
    assert_none_raw(&jobs);
}

/// The same for the cards of a wallet, a bundle's JSON and a descriptor file.
#[test]
fn no_control_character_of_a_card_reaches_the_terminal() {
    let phrase = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                  abandon abandon about";
    let make = ["bundle", "--network", "signet", "--scheme", "bip84"];
    let (code, bundle, err) = run(
        &[&make[..], &["--slot", "@0.phrase=-", "--json"]].concat(),
        phrase,
    );
    assert_eq!(code, 0, "{err}");
    let v: Value = serde_json::from_str(&bundle).unwrap();
    let strings = |name: &str| -> Vec<String> {
        let list = v[name].as_array().unwrap();
        list.iter()
            .map(|s| s.as_str().unwrap().to_string())
            .collect()
    };
    let (ms1, mk1, md1) = (strings("ms1"), strings("mk1"), strings("md1"));
    let (_, descriptor, err) = run(
        &[
            "restore",
            "--network",
            "signet",
            "--from",
            "ms1=-",
            "--scheme",
            "bip84",
        ],
        &ms1[0],
    );
    let descriptor = descriptor
        .lines()
        .find_map(|l| l.trim().strip_prefix("descriptor: "))
        .unwrap_or_else(|| panic!("no descriptor: {descriptor}{err}"))
        .to_string();

    let on = ["--network", "signet"];
    let mut jobs: Vec<(String, Vec<&'static str>, String)> = Vec::new();
    let mut add = |name: &str, commands: &[&[&'static str]], text: &str| {
        for changed in variants(text) {
            for command in commands {
                jobs.push((name.to_string(), command.to_vec(), changed.clone()));
            }
        }
    };
    add(
        "ms1",
        &[
            &["inspect", "-"],
            &["repair", "--ms1", "-"],
            &["convert", "--from", "ms1=-", "--to", "phrase"],
            &["restore", "--from", "ms1=-", "--scheme", "bip84"],
        ],
        &ms1.join("\n"),
    );
    add(
        "mk1",
        &[&["inspect", "-"], &["repair", "--mk1", "-"]],
        &mk1.join("\n"),
    );
    add(
        "md1",
        &[&["inspect", "-"], &["repair", "--md1", "-"]],
        &md1.join("\n"),
    );
    add(
        "bundle json",
        &[&["verify-bundle", on[0], on[1], "--bundle-json", "-"]],
        &bundle,
    );
    add(
        "descriptor",
        &[
            &["bundle", on[0], on[1], "--descriptor-file", "-"],
            &[
                "import-wallet",
                on[0],
                on[1],
                "--format",
                "descriptor",
                "--blob",
                "-",
            ],
        ],
        &descriptor,
    );
    assert!(jobs.len() > 40, "only {} runs", jobs.len());
    assert_none_raw(&jobs);
}

fn assert_none_raw(jobs: &[(String, Vec<&'static str>, String)]) {
    let next = AtomicUsize::new(0);
    let mut found: Vec<String> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    let mut found = Vec::new();
                    while let Some((name, args, input)) =
                        jobs.get(next.fetch_add(1, Ordering::Relaxed))
                    {
                        let (_, out, err) = run(args, input);
                        let json = args.contains(&"--json") || args.contains(&"bip388");
                        for (stream, text) in [("stdout", &out), ("stderr", &err)] {
                            if stream == "stdout" && json {
                                continue;
                            }
                            for line in text.split('\n') {
                                if let Some(c) = raw_control(line) {
                                    let head: String = line.chars().take(110).collect();
                                    found.push(format!("{stream} {c:?} {name} {args:?}: {head:?}"));
                                }
                            }
                        }
                    }
                    found
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    found.sort();
    found.dedup();
    assert!(
        found.is_empty(),
        "{} lines of {} runs hold a raw control character:\n{}",
        found.len(),
        jobs.len(),
        found.join("\n")
    );
}
