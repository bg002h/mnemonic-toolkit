//! Parity harness (design/SPEC_repair_move.md §7 item 1): `mnemonic repair`
//! against each format's own `repair`, on public vectors and deterministic
//! damage.
//!
//! `#[ignore]`d: it needs the sibling binaries, named by `MT_BIN`, `MD_BIN`,
//! `MK_BIN` and `MS_BIN`. All four are required: an unset one fails the
//! test, and each format must make at least one paired run (the counts are
//! printed, for a phase-close note to quote). Run it with
//! `MT_BIN=… MD_BIN=… MK_BIN=… MS_BIN=… cargo nextest run --locked
//! --run-ignored only -E 'test(/cli_repair_parity::/)'`. The CI job is owed
//! (FOLLOWUP `toolkit-repair-parity-ci-job`).
//!
//! Exit code and stdout are compared exactly (`verdict` removed from md and
//! mk JSON), and so are an `--out` file's bytes and mode; stderr after
//! exactly these normalisations: the self-name, the error and write-failure
//! prefixes, the deprecation note, the output-class advisory for md1, mk1
//! and ms1 only (for mt1 nothing is removed, so an advisory there fails,
//! §4.2 mt-5), the reason line for a string past correction (§4.2 md-5) and
//! for a set with a duplicated chunk (md-6), and the `--out` path. `mk`'s and
//! `ms`'s `--json` failure envelope is read as its message and exit code
//! (mk-2). Any other difference fails.
//!
//! Cases (T1 review r1 I4): `--in FILE`, stdin and the bare `-` for every
//! format; clean, corrected and uncorrectable input; duplicates; `--json`;
//! `--out`; a full and a closed stdout; mt's dropped chunk, uneven set and
//! layout flags. §4.2 mt-8 and mt-9 are stated differences and not run.

use std::io::Write;
use std::process::{Command, Stdio};

const ALPHABET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";

const MS1: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
const MK1: [&str; 2] = [
    "mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l",
    "mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn",
];
const MD1: [&str; 3] = [
    "md1plmxzssqyq802gggqpsq95peutks2x4zsqqqqqqy55aq4vsmnhy4s6j40htjz6gcz6k",
    "md1plmxzss9cn5j59s3jnsrcrhnlagpftrf9apnc3m9fy8uqfc85cha4nc5ht24nzp7mkm",
    "md1plmxzssgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xc94ng595puywp4",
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

/// Lines joined with a trailing newline each.
fn join(v: &[String]) -> String {
    v.iter().fold(String::new(), |mut s, l| {
        s.push_str(l);
        s.push('\n');
        s
    })
}

fn owned(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// Where stdout goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stdout {
    Pipe,
    /// `/dev/full`: every write fails (32, or 48 after a printed correction).
    Full,
    /// Closed before the program starts (`>&-`).
    Closed,
}

/// How the input reaches the tool.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Channel {
    /// `--in FILE`.
    In,
    /// stdin, with no positional (`--ms1 -` for ms1).
    Stdin,
    /// stdin, through the bare `-` positional.
    Dash,
}

struct Out {
    code: Option<i32>,
    stdout: String,
    stderr: String,
    /// The `--out` file's bytes and mode, when one was asked for.
    file: Option<(Option<Vec<u8>>, Option<u32>)>,
}

fn exec(
    bin: &str,
    args: &[String],
    stdin: &str,
    mode: Stdout,
    out: Option<&std::path::Path>,
) -> Out {
    let mut c = match mode {
        Stdout::Closed => {
            let mut c = Command::new("sh");
            c.arg("-c")
                .arg("exec \"$0\" \"$@\" >&-")
                .arg(bin)
                .args(args);
            c
        }
        _ => {
            let mut c = Command::new(bin);
            c.args(args);
            c
        }
    };
    c.stdin(Stdio::piped()).stderr(Stdio::piped());
    match mode {
        Stdout::Pipe => {
            c.stdout(Stdio::piped());
        }
        Stdout::Full => {
            let f = std::fs::OpenOptions::new()
                .write(true)
                .open("/dev/full")
                .unwrap();
            c.stdout(Stdio::from(f));
        }
        Stdout::Closed => {
            c.stdout(Stdio::null());
        }
    }
    let mut child = c
        .spawn()
        .unwrap_or_else(|e| panic!("cannot run {bin}: {e}"));
    // A tool that refuses before reading closes stdin; a failed write is fine.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    let o = child.wait_with_output().unwrap();
    let file = out.map(|p| {
        let bytes = std::fs::read(p).ok();
        #[cfg(unix)]
        let mode = {
            use std::os::unix::fs::PermissionsExt;
            std::fs::metadata(p)
                .ok()
                .map(|m| m.permissions().mode() & 0o777)
        };
        #[cfg(not(unix))]
        let mode = None;
        (bytes, mode)
    });
    Out {
        code: o.status.code(),
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
        file,
    }
}

/// The reason a string is past correction, as each engine words it (§4.2
/// md-5): normalised, the exit status is still compared.
fn uncorrectable(line: &str) -> bool {
    line.contains("exceeds the BCH correction capacity")
        || line.contains("BCH uncorrectable:")
        || line.contains("errors; uncorrectable")
        || line.contains("too many errors to correct uniquely")
        // ms (ms-1 1.15).
        || line.contains("uncorrectable: repair fixes up to 4 changed characters")
}

/// Why a set with a duplicated chunk does not reassemble, as each engine
/// words it (§4.2 md-6): normalised, the exit status is still compared.
fn not_one_set(line: &str) -> bool {
    line.contains("not one card's chunk set") || line.contains("the set does not reassemble")
}

/// md's `N chunks were given, but the set holds M`: the two counts.
fn set_counts(line: &str) -> Option<(String, String)> {
    let at = line.find(" chunks were given, but the set holds ")?;
    let got: String = line[..at]
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let holds = after(line, "the set holds ")?;
    (!got.is_empty()).then_some((got, holds))
}

/// The run of letters and digits right after the first `key` in `line`.
fn after(line: &str, key: &str) -> Option<String> {
    let rest = &line[line.find(key)? + key.len()..];
    let v: String = rest
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    (!v.is_empty()).then_some(v)
}

/// Marks an output-class advisory of the wrong class; any such line fails.
const WRONG_CLASS: &str = "WRONG-CLASS ADVISORY: ";

/// The §7 item 1 normalisations, and nothing else.
fn normalise_stderr(s: &str, tool: &str, out: Option<&std::path::Path>) -> String {
    let mut lines = Vec::new();
    for line in s.lines() {
        if line.starts_with(&format!("note: `{tool} repair` is deprecated")) {
            continue;
        }
        // The output-class advisory, for md1, mk1 and ms1 only (md-3): each
        // tool words its own class line, so the line is removed, but its
        // CLASS is checked: secret for ms1, public for md1 and mk1 (T1
        // re-review r2 m3). For mt1 it is kept (mt-5).
        if tool != "mt"
            && (line.starts_with("warning: stdout carries") || line.starts_with("note: stdout is "))
        {
            let secret = line.contains("private key material") || line.contains("can spend");
            if secret != (tool == "ms") {
                lines.push(format!("{WRONG_CLASS}{line}"));
            }
            continue;
        }
        let mut l = line
            .replace("mnemonic repair", "<repair>")
            .replace(&format!("{tool} repair"), "<repair>");
        if let Some(p) = out.and_then(|p| p.to_str()) {
            l = l.replace(p, "<out>");
        }
        loop {
            let before = l.clone();
            for p in [
                "mnemonic: ",
                &format!("{tool}: "),
                "error: ",
                "repair: ",
                "post-correction decode failed: ",
            ] {
                if let Some(rest) = l.strip_prefix(p) {
                    l = rest.to_string();
                }
            }
            if l == before {
                break;
            }
        }
        // The wording is normalised; which chunk, and which set, are kept
        // (T1 re-review r2 m2). A single-string ms1 names no chunk: chunk 0.
        // mk's uncorrectable line names no chunk either, though its sets have
        // two, so for mk1 the chunk cannot be compared and is dropped.
        if uncorrectable(&l) {
            l = match (tool, after(&l, "chunk ")) {
                ("mk", _) => "<uncorrectable>".to_string(),
                (_, Some(chunk)) => format!("<uncorrectable chunk {chunk}>"),
                (_, None) => "<uncorrectable chunk 0>".to_string(),
            };
        } else if not_one_set(&l) {
            // mk names the set id, md the two counts (T1 re-review r3
            // R3-m1): each is kept.
            l = match (after(&l, "chunk_set_id "), set_counts(&l)) {
                (Some(id), _) => format!("<not-one-set {id}>"),
                (None, Some((got, holds))) => format!("<not-one-set {got} given, holds {holds}>"),
                (None, None) => "<not-one-set>".to_string(),
            };
        }
        lines.push(l);
    }
    lines.join("\n")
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

fn file(dir: &std::path::Path, body: &str) -> std::path::PathBuf {
    let p = dir.join("input.txt");
    std::fs::write(&p, body).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    p
}

/// One case: the input body, each side's extra flags, `--json`, `--out`.
struct Case {
    body: String,
    theirs: Vec<String>,
    ours: Vec<String>,
    json: bool,
    out: bool,
}

fn case(body: String, theirs: &[&str], ours: &[&str], json: bool, out: bool) -> Case {
    Case {
        body,
        theirs: owned(theirs),
        ours: owned(ours),
        json,
        out,
    }
}

/// The input flags each side takes for `channel`.
fn channel_args(tool: &str, channel: Channel, path: &str) -> (Vec<String>, Vec<String>) {
    let ours_kind: &[&str] = match tool {
        "mt" => &["--mt1"],
        _ => &[],
    };
    let (theirs, ours): (Vec<&str>, Vec<&str>) = match (tool, channel) {
        ("ms", Channel::In) => (vec!["--in", path], vec!["--ms1", "--in", path]),
        ("ms", Channel::Stdin) => (vec!["--ms1", "-"], vec!["--ms1", "-"]),
        // ms has no bare `-`; the toolkit's routes the ms1 line the same way.
        ("ms", Channel::Dash) => (vec!["--ms1", "-"], vec!["-"]),
        ("md" | "mk", Channel::Stdin) => (vec!["-"], vec!["-"]),
        (_, Channel::In) => (vec!["--in", path], vec!["--in", path]),
        (_, Channel::Stdin) => (vec![], vec![]),
        (_, Channel::Dash) => (vec!["-"], vec!["-"]),
    };
    let mut o = owned(ours_kind);
    o.extend(owned(&ours));
    (owned(&theirs), o)
}

fn cases(tool: &str) -> Vec<Case> {
    let mut v = Vec::new();
    match tool {
        "mt" => {
            let even = mt1_strings("even");
            let mut d = even.clone();
            d[1] = damage_at(&d[1], &[40]);
            d[4] = damage_at(&d[4], &[20, 30, 50, 70]);
            let mut bad = even.clone();
            bad[2] = damage_at(&bad[2], &[10, 14, 18, 22, 26, 30]);
            let mut dropped = even.clone();
            dropped.remove(2);
            let mut dup = even.clone();
            dup.push(even[3].clone());
            for body in [
                join(&even),
                join(&d),
                join(&bad),
                join(&dropped),
                join(&dup),
                join(&mt1_strings("uneven")),
                "not a set\n".to_string(),
                String::new(),
            ] {
                v.push(case(body, &[], &[], false, false));
            }
            v.push(case(join(&d), &[], &[], false, true));
            v.push(case(
                join(&d),
                &["--elide-prefix"],
                &["--elide-prefix"],
                false,
                false,
            ));
            v.push(case(
                join(&d),
                &["--group-size", "4", "--separator", "\t"],
                &["--group-size", "4", "--separator", "\t"],
                false,
                false,
            ));
        }
        "md" => {
            let clean = owned(&MD1);
            let mut d = clean.clone();
            d[1] = damage_at(&d[1], &[12]);
            let mut bad = clean.clone();
            bad[0] = damage_at(&bad[0], &[10, 12, 14, 16, 18]);
            let mut dup = d.clone();
            dup.push(d[1].clone());
            for body in [join(&clean), join(&d), join(&bad), join(&dup)] {
                v.push(case(body.clone(), &[], &[], false, false));
                v.push(case(body, &["--json"], &["--json"], true, false));
            }
        }
        "mk" => {
            let clean = owned(&MK1);
            let mut d = clean.clone();
            d[1] = damage_at(&d[1], &[20]);
            let mut bad = clean.clone();
            bad[1] = damage_at(&bad[1], &[10, 12, 14, 16, 18]);
            let mut dup = d.clone();
            dup.push(d[1].clone());
            for body in [join(&clean), join(&d), join(&bad), join(&dup)] {
                v.push(case(body.clone(), &[], &[], false, false));
                v.push(case(body, &["--json"], &["--json"], true, false));
            }
        }
        "ms" => {
            let fixed = format!("{}\n", damage_at(MS1, &[17]));
            for body in [
                format!("{MS1}\n"),
                fixed.clone(),
                format!("{}\n", damage_at(MS1, &[10, 12, 14, 16, 18])),
            ] {
                v.push(case(body.clone(), &[], &[], false, false));
                v.push(case(body, &["--json"], &["--json"], true, false));
            }
            v.push(case(fixed, &[], &[], false, true));
        }
        _ => unreachable!(),
    }
    v
}

/// §4.2 mk-2: `mk` and `ms` print a `--json` failure envelope on stdout,
/// where the toolkit prints nothing on stdout and the message on stderr. The
/// envelope is read as that: its message on stderr, its exit code, an empty
/// stdout. `None` when `out` is no failure envelope.
fn envelope(out: &Out) -> Option<Out> {
    let v: serde_json::Value = serde_json::from_str(&out.stdout).ok()?;
    let e = v.get("error")?;
    Some(Out {
        code: e["exit_code"].as_i64().map(|c| c as i32),
        stdout: String::new(),
        stderr: format!("{}\n{}", e["message"].as_str()?, out.stderr),
        file: out.file.clone(),
    })
}

/// Compare one run; returns a description of the mismatch, if any.
fn compare(
    what: &str,
    tool: &str,
    (theirs, t_out): (&Out, Option<&std::path::Path>),
    (ours, o_out): (&Out, Option<&std::path::Path>),
    json: bool,
) -> Option<String> {
    let (a, b) = if json {
        (drop_verdict(&theirs.stdout), drop_verdict(&ours.stdout))
    } else {
        (theirs.stdout.clone(), ours.stdout.clone())
    };
    let (ea, eb) = (
        normalise_stderr(&theirs.stderr, tool, t_out),
        normalise_stderr(&ours.stderr, tool, o_out),
    );
    if ea.contains(WRONG_CLASS) || eb.contains(WRONG_CLASS) {
        return Some(format!(
            "{what}: an output-class advisory of the wrong class\n--- {tool} stderr\n{ea}\n--- mnemonic stderr\n{eb}"
        ));
    }
    if theirs.code != ours.code || a != b || ea != eb || theirs.file != ours.file {
        return Some(format!(
            "{what}: exit {:?} vs {:?}; --out {:?} vs {:?}\n--- {tool} stdout\n{a}\n--- mnemonic stdout\n{b}\n--- {tool} stderr\n{ea}\n--- mnemonic stderr\n{eb}",
            theirs.code, ours.code, theirs.file, ours.file
        ));
    }
    None
}

fn bins() -> (String, Vec<(&'static str, String)>) {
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
        // All four are required: a harness that skipped a tool would pass
        // having compared nothing for it (T1 re-review r2 I-1).
        match std::env::var(var) {
            Ok(b) if !b.is_empty() => v.push((tool, b)),
            _ => panic!(
                "cli_repair_parity: {var} is unset; the harness needs MT_BIN, MD_BIN, MK_BIN \
                 and MS_BIN, and compares nothing without them"
            ),
        }
    }
    (ours, v)
}

#[test]
#[ignore = "needs MT_BIN / MD_BIN / MK_BIN / MS_BIN (FOLLOWUP toolkit-repair-parity-ci-job)"]
fn repair_parity_against_each_format() {
    let (ours, tools) = bins();
    let mut failures = Vec::new();
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for (tool, bin) in tools {
        let mut runs = 0usize;
        for c in cases(tool) {
            for channel in [Channel::In, Channel::Stdin, Channel::Dash] {
                // ms has no bare `-`, and the toolkit's `--out` needs `--ms1`
                // (§2.1): the Stdin channel is that run.
                if c.out && tool == "ms" && channel == Channel::Dash {
                    continue;
                }
                let mut envelope_case = false;
                for mode in [Stdout::Pipe, Stdout::Full, Stdout::Closed] {
                    // `--out` and the stdout modes: the file run is enough
                    // on a piped stdout. A failure envelope (mk-2) is a
                    // stated difference on stdout, so a failing stdout is
                    // not compared for it either.
                    if (c.out || envelope_case) && mode != Stdout::Pipe {
                        continue;
                    }
                    let dir = tempfile::tempdir().unwrap();
                    let path = file(dir.path(), &c.body);
                    let p = path.to_str().unwrap();
                    let stdin = if channel == Channel::In {
                        ""
                    } else {
                        c.body.as_str()
                    };
                    let (mut a, mut b) = channel_args(tool, channel, p);
                    a.extend(c.theirs.iter().cloned());
                    b.extend(c.ours.iter().cloned());
                    let (ta, tb) = (dir.path().join("theirs.out"), dir.path().join("ours.out"));
                    if c.out {
                        a.extend(["--out".to_string(), ta.to_string_lossy().into_owned()]);
                        b.extend(["--out".to_string(), tb.to_string_lossy().into_owned()]);
                    }
                    let mut ra = vec!["repair".to_string()];
                    ra.extend(a);
                    let mut rb = vec!["repair".to_string()];
                    rb.extend(b);
                    let (oa, ob) = (c.out.then_some(ta.as_path()), c.out.then_some(tb.as_path()));
                    let mut theirs = exec(&bin, &ra, stdin, mode, oa);
                    if c.json {
                        if let Some(e) = envelope(&theirs) {
                            // The envelope's exit field must be the process
                            // status (T1 re-review r2 m1).
                            if e.code != theirs.code {
                                failures.push(format!(
                                    "{tool} {:?}: the envelope says exit {:?}, the process exited {:?}",
                                    &ra[1..],
                                    e.code,
                                    theirs.code
                                ));
                            }
                            theirs = e;
                            envelope_case = true;
                        }
                    }
                    let us = exec(&ours, &rb, stdin, mode, ob);
                    runs += 1;
                    let what = format!("{tool} {channel:?} {mode:?} {:?}", &rb[1..]);
                    if let Some(m) = compare(&what, tool, (&theirs, oa), (&us, ob), c.json) {
                        failures.push(m);
                    }
                }
            }
        }
        counts.push((tool, runs));
    }
    for (tool, runs) in &counts {
        eprintln!("cli_repair_parity: {tool}: {runs} paired runs");
        assert!(*runs > 0, "{tool}: no paired run was made");
    }
    assert_eq!(counts.len(), 4, "every format is compared: {counts:?}");
    eprintln!(
        "cli_repair_parity: {} paired runs in all",
        counts.iter().map(|(_, n)| n).sum::<usize>()
    );
    assert!(
        failures.is_empty(),
        "{} parity difference(s):\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}
