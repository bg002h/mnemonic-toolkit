//! The `mt_cli` library's repair entry point (L1 of mnemonic-toolkit
//! `design/SPEC_repair_move.md` §1.1 and §1.2).
//!
//! `mnemonic repair --mt1` runs the code `mt repair` runs, in its own
//! process, so these rows pin three things: the library's output is the
//! binary's (apart from the self-name the caller passes), its exit bits and
//! write-error state are per call, and the facts the binary's pre-main probe
//! measures arrive as values rather than statics. Public vectors only
//! (`mt-codec/src/test_vectors/mt1_v1.json`).

use assert_cmd::Command;
use std::io::Write;

mod common;
use common::argv_spellings;
use common::exit::{INVALID, IO, OK, REFUSED, REPAIRED, USAGE};

use mt_cli::repair::{RepairIo, RepairOutcome, RepairRequest, StdoutFacts, run};
use mt_codec::string_layer::bch::ALPHABET;

fn mt() -> Command {
    let mut c = Command::cargo_bin("mt").unwrap();
    c.env("PATH", "/nonexistent");
    c
}

fn strings(label: &str) -> Vec<String> {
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

fn lines(v: &[String]) -> String {
    let mut s = String::new();
    for l in v {
        s.push_str(l);
        s.push('\n');
    }
    s
}

fn damage_at(s: &str, positions: &[usize]) -> String {
    let mut c: Vec<char> = s.chars().collect();
    for &p in positions {
        let cur = ALPHABET.iter().position(|&a| a as char == c[p]).unwrap();
        c[p] = ALPHABET[(cur + 7) % 32] as char;
    }
    c.into_iter().collect()
}

/// The "even" vector with two chunks damaged: R1, 16.
fn corrected_set() -> String {
    let mut s = strings("even");
    s[1] = damage_at(&s[1], &[40]);
    s[4] = damage_at(&s[4], &[20, 30, 50, 70]);
    lines(&s)
}

fn tmp(body: &str) -> tempfile::NamedTempFile {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(body.as_bytes()).unwrap();
    f.flush().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(f.path(), std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    f
}

/// A request that reads `path` and, like a piped stdout, takes the bearer
/// warning path; `--allow-world-readable` keeps the row independent of how
/// the test harness's own fd 1 is set up.
fn request(self_name: &'static str, path: &std::path::Path) -> RepairRequest {
    let mut req = RepairRequest::new(self_name);
    req.input = Some(path.to_path_buf());
    req.allow_world_readable = true;
    req
}

struct Ran {
    outcome: RepairOutcome,
    stdout: Vec<u8>,
    stderr: String,
}

/// A writable stdout that is not a terminal: what each caller must state.
fn writable() -> StdoutFacts {
    StdoutFacts {
        is_terminal: false,
        closed_at_start: false,
        read_only: false,
    }
}

fn run_with(req: RepairRequest, stdin: &[u8], stdout: &mut dyn Write) -> (RepairOutcome, String) {
    let mut input: &[u8] = stdin;
    let mut err: Vec<u8> = Vec::new();
    let outcome = {
        let mut io = RepairIo::new(&mut input, stdout, &mut err, writable());
        run(req, &mut io)
    };
    (outcome, String::from_utf8(err).unwrap())
}

fn ran(req: RepairRequest, stdin: &[u8]) -> Ran {
    let mut out: Vec<u8> = Vec::new();
    let (outcome, stderr) = run_with(req, stdin, &mut out);
    Ran {
        outcome,
        stdout: out,
        stderr,
    }
}

/// The binary, on the same file and flags: (code, stdout, stderr).
fn binary(path: &std::path::Path) -> (Option<i32>, Vec<u8>, String) {
    let o = mt()
        .arg("repair")
        .arg("--in")
        .arg(path)
        .arg("--allow-world-readable")
        .output()
        .unwrap();
    // The binary's one difference from the library: `mt repair`'s
    // deprecation note (SPEC_repair_move §6.1), checked in place and removed.
    (
        o.status.code(),
        o.stdout,
        common::repair_note::strip(&String::from_utf8_lossy(&o.stderr)),
    )
}

/// A writer whose every write fails with `kind`.
struct Failing(std::io::ErrorKind);
impl Write for Failing {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::from(self.0))
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A writer that records whether anything was attempted.
#[derive(Default)]
struct Untouched(bool);
impl Write for Untouched {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0 = true;
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn l1_run_matches_the_binary_on_a_corrected_set() {
    let f = tmp(&corrected_set());
    let (code, out, err) = binary(f.path());
    let r = ran(request("mt repair", f.path()), b"");
    assert_eq!(code, Some(REPAIRED), "{err}");
    assert_eq!(i32::from(r.outcome.code), REPAIRED, "{}", r.stderr);
    assert!(r.outcome.write_error.is_none());
    assert_eq!(r.stdout, out, "stdout must be the binary's, byte for byte");
    assert_eq!(r.stderr, err, "stderr must be the binary's, byte for byte");
    assert_eq!(r.stdout, lines(&strings("even")).into_bytes());
}

#[test]
fn l1_run_matches_the_binary_on_a_clean_set_and_on_a_refusal() {
    for body in [lines(&strings("uneven")), "not a set\n".to_string()] {
        let f = tmp(&body);
        let (code, out, err) = binary(f.path());
        let r = ran(request("mt repair", f.path()), b"");
        assert_eq!(Some(i32::from(r.outcome.code)), code, "{err}");
        assert_eq!(r.stdout, out);
        assert_eq!(r.stderr, err);
    }
    let f = tmp("not a set\n");
    assert_eq!(binary(f.path()).0, Some(INVALID));
    assert_eq!(
        i32::from(ran(request("mt repair", f.path()), b"").outcome.code),
        INVALID
    );
    let f = tmp(&lines(&strings("uneven")));
    assert_eq!(binary(f.path()).0, Some(OK));
}

#[test]
fn l1_reads_stdin_and_admitted_material_as_the_binary_reads_them() {
    let set = corrected_set();
    let f = tmp(&set);
    let (_, want_out, _) = binary(f.path());

    let mut req = RepairRequest::new("mt repair");
    req.allow_world_readable = true;
    let r = ran(req, set.as_bytes());
    assert_eq!(i32::from(r.outcome.code), REPAIRED, "{}", r.stderr);
    assert_eq!(r.stdout, want_out);

    let mut req = RepairRequest::new("mt repair");
    req.allow_world_readable = true;
    req.material = Some(set.clone().into_bytes());
    let r = ran(req, b"");
    assert_eq!(i32::from(r.outcome.code), REPAIRED, "{}", r.stderr);
    assert_eq!(r.stdout, want_out);
}

#[test]
fn l1_self_name_retitles_the_notice_and_refusals_only() {
    let f = tmp(&corrected_set());
    let mt = ran(request("mt repair", f.path()), b"");
    let mn = ran(request("mnemonic repair", f.path()), b"");
    assert_eq!(mn.outcome.code, mt.outcome.code);
    assert_eq!(mn.stdout, mt.stdout);
    assert!(
        mn.stderr
            .starts_with("mnemonic repair: CORRECTED — 6 chunks"),
        "{}",
        mn.stderr
    );
    // Only the self-name differs: mt's reader and `mt verify` stay named.
    assert_eq!(mn.stderr.replace("mnemonic repair", "mt repair"), mt.stderr);
    assert!(
        mn.stderr.contains("Running mt verify on plates"),
        "{}",
        mn.stderr
    );

    let f = tmp("not a set\n");
    let r = ran(request("mnemonic repair", f.path()), b"");
    assert_eq!(i32::from(r.outcome.code), INVALID);
    assert!(
        r.stderr.starts_with("mnemonic repair: REFUSED — "),
        "{}",
        r.stderr
    );
    assert!(!r.stderr.contains("mt repair"), "{}", r.stderr);
}

#[test]
fn l1_usage_and_refusals_judged_before_reading() {
    let f = tmp(&corrected_set());
    let mut req = request("mt repair", f.path());
    req.group_size = Some(4);
    req.separator = "x".into();
    let r = ran(req, b"");
    assert_eq!(i32::from(r.outcome.code), USAGE, "{}", r.stderr);
    assert!(r.stdout.is_empty());

    let mut req = request("mt repair", f.path());
    req.stdin_dash = true;
    let r = ran(req, b"");
    assert_eq!(i32::from(r.outcome.code), USAGE, "{}", r.stderr);

    // --out onto its own input (§8.2i): 8, nothing read, nothing written.
    let mut req = request("mt repair", f.path());
    req.out = Some(f.path().to_path_buf());
    let r = ran(req, b"");
    assert_eq!(i32::from(r.outcome.code), REFUSED, "{}", r.stderr);
    assert!(r.stdout.is_empty());
}

#[test]
fn l1_group_size_zero_is_ungrouped_in_the_library() {
    let f = tmp(&corrected_set());
    let mut req = request("mnemonic repair", f.path());
    req.group_size = Some(0);
    let r = ran(req, b"");
    assert_ne!(i32::from(r.outcome.code), USAGE, "{}", r.stderr);
    assert!(!r.stdout.is_empty());
}

#[test]
fn l1_a_failed_write_is_returned_once_and_not_printed() {
    let f = tmp(&corrected_set());
    let mut w = Failing(std::io::ErrorKind::Other);
    let (o, err) = run_with(request("mt repair", f.path()), b"", &mut w);
    assert_eq!(i32::from(o.code), REPAIRED | IO, "{err}");
    assert!(o.write_error.is_some());
    assert!(
        !err.contains("cannot write the output"),
        "the caller prints the line, not the library: {err}"
    );
}

#[test]
fn l1_a_closed_pipe_only_stops_the_output() {
    let f = tmp(&corrected_set());
    let mut w = Failing(std::io::ErrorKind::BrokenPipe);
    let (o, _) = run_with(request("mt repair", f.path()), b"", &mut w);
    assert_eq!(i32::from(o.code), REPAIRED);
    assert!(o.write_error.is_none());
}

#[test]
fn l1_a_read_only_or_closed_stdout_is_never_written() {
    for closed in [false, true] {
        let f = tmp(&corrected_set());
        let mut w = Untouched::default();
        let (o, err) = {
            let mut input: &[u8] = b"";
            let mut e: Vec<u8> = Vec::new();
            let o = {
                let facts = StdoutFacts {
                    is_terminal: false,
                    closed_at_start: closed,
                    read_only: !closed,
                };
                let mut io = RepairIo::new(&mut input, &mut w, &mut e, facts);
                run(request("mt repair", f.path()), &mut io)
            };
            (o, String::from_utf8(e).unwrap())
        };
        assert!(!w.0, "no stdout byte may be attempted (closed={closed})");
        assert_eq!(i32::from(o.code), REPAIRED | IO, "{err}");
        assert_eq!(
            o.write_error
                .as_ref()
                .and_then(std::io::Error::raw_os_error),
            Some(9),
            "EBADF, as the binary reports it"
        );
    }
}

#[test]
fn l1_two_runs_in_one_process_share_no_exit_state() {
    let damaged = tmp(&corrected_set());
    let clean = tmp(&lines(&strings("uneven")));
    let mut w = Failing(std::io::ErrorKind::Other);
    let (first, _) = run_with(request("mt repair", damaged.path()), b"", &mut w);
    assert_eq!(i32::from(first.code), REPAIRED | IO);
    let second = ran(request("mt repair", clean.path()), b"");
    assert_eq!(i32::from(second.outcome.code), OK, "{}", second.stderr);
    assert!(second.outcome.write_error.is_none());
    assert!(!second.stdout.is_empty(), "a later run writes again");
    let third = ran(request("mt repair", damaged.path()), b"");
    assert_eq!(i32::from(third.outcome.code), REPAIRED);
}

/// The binary still prints the line, once and last, under its own name.
#[test]
fn l1_the_binary_prints_the_write_failure_line_once_and_last() {
    let f = tmp(&corrected_set());
    let full = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();
    let o = std::process::Command::new(assert_cmd::cargo::cargo_bin("mt"))
        .env("PATH", "/nonexistent")
        .args(["repair", "--in"])
        .arg(f.path())
        .stdout(full)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(REPAIRED | IO), "{err}");
    assert_eq!(err.matches("cannot write the output").count(), 1, "{err}");
    assert!(
        err.lines()
            .last()
            .unwrap()
            .starts_with("mt: cannot write the output: "),
        "{err}"
    );
}

/// §1.2: the classifier is exported unchanged, and the binary warns about
/// exactly the tokens it classifies (FIX_mt_argv_1130: accept + warn).
#[test]
fn l1_the_exported_classifier_is_the_one_mt_warns_with() {
    use mt_cli::argv::{Carrier, argv_carrier};
    let s = strings("even");
    let grouped: String = s[0]
        .chars()
        .collect::<Vec<_>>()
        .chunks(4)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ");
    let elided = s[1][11..].to_string();
    let rows: Vec<(String, Option<Carrier>)> = vec![
        (s[0].clone(), Some(Carrier::Mt1)),
        (grouped, Some(Carrier::Mt1)),
        (s[0].to_uppercase(), Some(Carrier::Mt1)),
        (format!("--in={}", s[0]), Some(Carrier::Mt1)),
        (elided, Some(Carrier::ElidedMt1)),
        ("mt1-2026-08-23-backup.txt".into(), None),
        ("q".repeat(36), None),
        (format!("md1{}", "q".repeat(60)), None),
    ];
    for (token, want) in rows {
        assert_eq!(argv_carrier(&token), want, "{token:?}");
        let out = mt().args(["verify", &token]).output().unwrap();
        let code = out.status.code();
        let err = String::from_utf8_lossy(&out.stderr);
        // Never 8 for the argument's sake; warned exactly when classified.
        assert_ne!(code, Some(REFUSED), "{token:?}: {err}");
        assert_eq!(
            err.contains("looks like a bearer string"),
            want.is_some(),
            "{token:?}: {err}"
        );
    }
    // The display rule is exported for the toolkit's own messages.
    assert!(mt_cli::argv::dense_value(&s[0].replace('q', ".")));
    assert!(!mt_cli::argv::dense_value("/home/bcg/tx.psbt"));
    // The admitted form is the one `--allow-argv-secret` hands the verb.
    let (flag, value) = mt_cli::argv::split_flag_value("--in=mt1 qq");
    assert_eq!((flag, value), (Some("--in"), "mt1 qq"));
    assert_eq!(
        mt_cli::argv::admitted_form(Carrier::Mt1, "mt1-qqqq-pppp"),
        "mt1 qqqq pppp"
    );
}

/// The pre-main probe stays in the binary: a `link_section` static in a
/// library is dropped by the linker of whatever links it. Every `.rs` file
/// under `src/`, subdirectories included.
#[test]
fn l1_the_library_holds_no_link_section_static() {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                out.push(p);
            }
        }
    }
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let main = src.join("main.rs");
    let mut files = Vec::new();
    walk(&src, &mut files);
    assert!(files.len() > 10, "the walk found {} files", files.len());
    let mut seen_in_main = false;
    for p in files {
        let has = std::fs::read_to_string(&p)
            .unwrap()
            .contains("link_section");
        if p == main {
            seen_in_main = has;
        } else {
            assert!(!has, "{} holds a link_section static", p.display());
        }
    }
    assert!(seen_in_main, "the probe must stay in the binary's main.rs");
}

/// L1 review r1 M6: **the binary warns about exactly the tokens the exported
/// classifier names, and on `verify` the `mt1`-prefixed ones** (S4: an `mt1`,
/// `mtl` or `mti` prefix of any length on the four reading verbs), over every
/// spelling of the C1 table and the controls, and no token reaches stderr
/// whatever the exit.
#[test]
fn l1_the_binary_warns_on_what_the_classifier_or_the_mt1_prefix_names() {
    use mt_cli::argv::argv_carrier;
    // The seven tokens of the table and controls that `mt1_prefixed` names
    // and `argv_carrier` does not (no new export).
    const PREFIXED: [&str; 6] = [
        "mt1-2026-08-23-cold-storage-transfer-copy-for-the-bank-box",
        "mt1-plates-scanned-twenty-third-august-at-the-bank",
        "mtl-transfer-to-the-cold-wallet-at-the-safe-deposit",
        "MTL quarterly payment and the rent due next week sent at dawn",
        "mt1 quarterly payment and the rent due next week sent at dawn",
        "m t 1 quarterly payment and the rent due next week sent at dawn",
    ];
    let mut tokens: Vec<String> = argv_spellings::bearer()
        .into_iter()
        .map(|s| s.token)
        .collect();
    let bearer = tokens.len();
    tokens.extend(argv_spellings::controls());
    for (i, t) in tokens.iter().enumerate() {
        let o = mt().args(["verify", t]).output().unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        // `five confusables` (an unclassified bearer spelling) is also
        // `mt1`-prefixed.
        let prefixed = PREFIXED.contains(&t.as_str())
            || argv_spellings::bearer()
                .iter()
                .any(|s| s.name == "five confusables" && s.token == *t);
        assert_eq!(
            err.contains("looks like a bearer string"),
            argv_carrier(t).is_some() || prefixed,
            "{t:?}: the classifier, the prefix and the binary disagree\n{err}"
        );
        assert_ne!(o.status.code(), Some(REFUSED), "{t:?}\n{err}");
        if i < bearer {
            assert!(
                !argv_spellings::leaks(t, &err),
                "{t:?} reached stderr\n{err}"
            );
        } else {
            assert!(argv_carrier(t).is_none(), "control {t:?} is classified");
            assert!(
                !err.contains("looks like a bearer string") || PREFIXED.contains(&t.as_str()),
                "control {t:?} is warned\n{err}"
            );
        }
    }
}

/// L1 review r1 M2: a request's `Debug` shows how much material it holds,
/// never the material.
#[test]
fn l1_a_request_does_not_print_its_material() {
    let s = strings("even");
    let mut req = RepairRequest::new("mnemonic repair");
    req.material = Some(lines(&s).into_bytes());
    let n = lines(&s).len();
    let shown = format!("{req:?}");
    assert!(shown.contains(&format!("{n} bytes")), "{shown}");
    assert!(!shown.contains(&s[0][..20]), "{shown}");
    assert!(!argv_spellings::leaks(&s[0], &shown), "{shown}");
}

/// L1 review r1 M1: the self-name is set before the text is wrapped, and
/// only in the header: a refusal's lines after its first are the same bytes
/// under either name.
#[test]
fn l1_the_self_name_changes_only_the_header_line() {
    let f = tmp("not a set\n");
    let mt = ran(request("mt repair", f.path()), b"");
    let mn = ran(request("mnemonic repair", f.path()), b"");
    let (mt_head, mt_rest) = mt.stderr.split_once('\n').unwrap();
    let (mn_head, mn_rest) = mn.stderr.split_once('\n').unwrap();
    assert!(mt_head.starts_with("mt repair: REFUSED — "), "{mt_head}");
    assert_eq!(mn_head.replacen("mnemonic repair", "mt repair", 1), mt_head);
    assert_eq!(mn_rest, mt_rest);
}
