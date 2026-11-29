//! Parity harness (design/SPEC_repair_move.md §7 item 1): `mnemonic repair`
//! against each format's own `repair`, on public vectors and deterministic
//! damage.
//!
//! `#[ignore]`d: it needs the sibling binaries, named by `MT_BIN`, `MD_BIN`,
//! `MK_BIN` and `MS_BIN` (a format whose variable is unset is skipped, and
//! the test says so on stderr). Run it with
//! `MT_BIN=… MD_BIN=… MK_BIN=… MS_BIN=… cargo nextest run --locked
//! --run-ignored only -E 'test(/cli_repair_parity::/)'`.
//!
//! Exit code and stdout are compared exactly (`verdict` removed from md and
//! mk JSON); stderr after exactly these normalisations: the self-name, the
//! error and write-failure prefixes, the deprecation note and the toolkit's
//! output-class advisory. Any other difference fails.

use std::io::Write;
use std::process::{Command, Stdio};

const ALPHABET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";

const MS1: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
const MK1: [&str; 2] = [
    "mk1qprsqhpqqsq3cqtsleeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qp3yxg3dpe854wq4",
    "mk1qprsqhpp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nwa2n977sw6zh34rma0nh",
];
const MD1: [&str; 3] = [
    "md1fgdxlpqpqpm6jzzqqvqpdqw0za5zs4gyy55aq4vsmnhy4s6wyaypu34c7raqu8np",
    "md1fgdxlpqf2zcgefcpupmel75q5435j7seugaj5jr7qyur6vt76es5cdeyrq7zdy0d",
    "md1fgdxlpq3xa2dk8vwpj7gx74hwqxqdp083jehp5tdrfa0n5zdfkqcdlrvnh5r62jn",
];

fn damage_at(s: &str, positions: &[usize]) -> String {
    let mut c: Vec<char> = s.chars().collect();
    for &p in positions {
        let cur = ALPHABET.iter().position(|&a| a as char == c[p]).unwrap();
        c[p] = ALPHABET[(cur + 7) % 32] as char;
    }
    c.into_iter().collect()
}

fn mt1_strings(label: &str) -> Vec<String> {
    let corpus: serde_json::Value = serde_json::from_str(mt_codec::VECTORS_V1_JSON).unwrap();
    corpus["vectors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["label"] == label)
        .unwrap()["strings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

struct Out {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn exec(bin: &str, args: &[&str], stdin: &str) -> Out {
    let mut c = Command::new(bin)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("cannot run {bin}: {e}"));
    c.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    Out {
        code: o.status.code(),
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

/// The §7 item 1 normalisations, and nothing else.
fn normalise_stderr(s: &str, tool: &str) -> String {
    let mut out = Vec::new();
    for line in s.lines() {
        if line.starts_with(&format!("note: `{tool} repair` is deprecated")) {
            continue;
        }
        // The output-class advisory (each tool words its own class line).
        if line.starts_with("warning: stdout carries") || line.starts_with("note: stdout is ") {
            continue;
        }
        let mut l = line
            .replace("mnemonic repair", "<repair>")
            .replace(&format!("{tool} repair"), "<repair>");
        for p in ["mnemonic: ", &format!("{tool}: "), "error: "] {
            if let Some(rest) = l.strip_prefix(p) {
                l = rest.to_string();
            }
        }
        out.push(l);
    }
    out.join("\n")
}

fn drop_verdict(stdout: &str) -> String {
    match serde_json::from_str::<serde_json::Value>(stdout) {
        Ok(mut v) => {
            if let Some(o) = v.as_object_mut() {
                o.remove("verdict");
            }
            v.to_string()
        }
        Err(_) => stdout.to_string(),
    }
}

fn file(body: &str) -> tempfile::NamedTempFile {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(body.as_bytes()).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(f.path(), std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    f
}

/// Compare one case; returns a description of the mismatch, if any.
fn compare(tool: &str, theirs: &Out, ours: &Out, json: bool) -> Option<String> {
    let (a, b) = if json {
        (drop_verdict(&theirs.stdout), drop_verdict(&ours.stdout))
    } else {
        (theirs.stdout.clone(), ours.stdout.clone())
    };
    let (ea, eb) = (
        normalise_stderr(&theirs.stderr, tool),
        normalise_stderr(&ours.stderr, tool),
    );
    if theirs.code != ours.code || a != b || ea != eb {
        return Some(format!(
            "{tool}: exit {:?} vs {:?}\n--- {tool} stdout\n{a}\n--- mnemonic stdout\n{b}\n--- {tool} stderr\n{ea}\n--- mnemonic stderr\n{eb}",
            theirs.code, ours.code
        ));
    }
    None
}

fn bins() -> Option<(String, Vec<(&'static str, String)>)> {
    let ours = assert_cmd::cargo::cargo_bin("mnemonic")
        .to_string_lossy()
        .into_owned();
    let mut v = Vec::new();
    for (tool, var) in [
        ("mt", "MT_BIN"),
        ("md", "MD_BIN"),
        ("mk", "MK_BIN"),
        ("ms", "MS_BIN"),
    ] {
        match std::env::var(var) {
            Ok(b) if !b.is_empty() => v.push((tool, b)),
            _ => eprintln!("cli_repair_parity: {var} unset; {tool} skipped"),
        }
    }
    Some((ours, v))
}

#[test]
#[ignore = "needs MT_BIN / MD_BIN / MK_BIN / MS_BIN (CI job repair-parity)"]
fn repair_parity_against_each_format() {
    let (ours, tools) = bins().unwrap();
    let mut failures = Vec::new();
    for (tool, bin) in tools {
        // (body for --in, flags for the tool, flags for mnemonic, json?)
        let mut cases: Vec<(String, Vec<&str>, Vec<&str>, bool)> = Vec::new();
        match tool {
            "mt" => {
                let even = mt1_strings("even");
                let mut d = even.clone();
                d[1] = damage_at(&d[1], &[40]);
                d[4] = damage_at(&d[4], &[20, 30, 50, 70]);
                let join = |v: &[String]| v.iter().map(|s| format!("{s}\n")).collect::<String>();
                let mut dropped = even.clone();
                dropped.remove(2);
                let mut dup = even.clone();
                dup.push(even[3].clone());
                for body in [
                    join(&even),
                    join(&d),
                    join(&dropped),
                    join(&dup),
                    join(&mt1_strings("uneven")),
                    "not a set\n".to_string(),
                ] {
                    cases.push((
                        body,
                        vec!["--allow-world-readable"],
                        vec!["--mt1", "--allow-world-readable"],
                        false,
                    ));
                }
            }
            "md" => {
                let mut d = MD1.map(str::to_string).to_vec();
                d[1] = damage_at(&d[1], &[12]);
                let join = |v: &[String]| v.iter().map(|s| format!("{s}\n")).collect::<String>();
                let clean = MD1.map(str::to_string).to_vec();
                let mut bad = clean.clone();
                bad[0] = damage_at(&bad[0], &[10, 12, 14, 16, 18]);
                for body in [join(&clean), join(&d), join(&bad)] {
                    cases.push((body.clone(), vec![], vec![], false));
                    cases.push((body, vec!["--json"], vec!["--json"], true));
                }
            }
            "mk" => {
                let mut d = MK1.map(str::to_string).to_vec();
                d[1] = damage_at(&d[1], &[20]);
                let join = |v: &[String]| v.iter().map(|s| format!("{s}\n")).collect::<String>();
                for body in [join(&MK1.map(str::to_string)), join(&d)] {
                    cases.push((body.clone(), vec![], vec![], false));
                    cases.push((body, vec!["--json"], vec!["--json"], true));
                }
            }
            "ms" => {
                for body in [
                    format!("{MS1}\n"),
                    format!("{}\n", damage_at(MS1, &[17])),
                    format!("{}\n", damage_at(MS1, &[10, 12, 14, 16, 18])),
                ] {
                    cases.push((body, vec![], vec!["--ms1"], false));
                }
            }
            _ => unreachable!(),
        }
        for (body, theirs_flags, ours_flags, json) in cases {
            let f = file(&body);
            let p = f.path().to_str().unwrap();
            let mut a = vec!["repair", "--in", p];
            a.extend(theirs_flags.iter());
            let mut b = vec!["repair", "--in", p];
            b.extend(ours_flags.iter());
            let theirs = exec(&bin, &a, "");
            let us = exec(&ours, &b, "");
            if let Some(m) = compare(tool, &theirs, &us, json) {
                failures.push(m);
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} parity difference(s):\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}
