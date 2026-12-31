//! `mnemonic repair --mt1` (design/SPEC_repair_move.md §2, §2.1, §3.2, §4.1,
//! §7 item 2).
//!
//! The toolkit runs `mt_cli::repair::run`, the code `mt repair` runs. The
//! parity rows call that library in this process with the self-name `mnemonic
//! repair` and compare its stdout, stderr and exit status with the
//! `mnemonic` binary's, byte for byte. The rest pin the toolkit's own layer
//! around it: the argv value-shape refusals (8), the 64 rows of §2.1, `--out`
//! and the world-readable guard, and the write-failure line.
//!
//! Public vectors only: `mt-codec/src/test_vectors/mt1_v1.json`.

use assert_cmd::Command;
use std::io::Write;

use mt_cli::repair::{run, RepairIo, RepairOutcome, RepairRequest, StdoutFacts};
use mt_codec::string_layer::bch::ALPHABET;

const OK: i32 = 0;
const INVALID: i32 = 2;
const REFUSED: i32 = 8;
const REPAIRED: i32 = 16;
const IO: i32 = 32;
const USAGE: i32 = 64;

/// A public mk1 chunk (the toolkit's own `tests/cli_repair.rs` vector).
const MK1: &str =
    "mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn";

fn mnemonic() -> Command {
    Command::cargo_bin("mnemonic").unwrap()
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
    v.iter().fold(String::new(), |mut s, l| {
        s.push_str(l);
        s.push('\n');
        s
    })
}

fn damage_at(s: &str, positions: &[usize]) -> String {
    let mut c: Vec<char> = s.chars().collect();
    for &p in positions {
        let cur = ALPHABET.iter().position(|&a| a as char == c[p]).unwrap();
        c[p] = ALPHABET[(cur + 7) % 32] as char;
    }
    c.into_iter().collect()
}

/// The "even" vector with two chunks damaged (mt's R1, 16).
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

fn writable() -> StdoutFacts {
    StdoutFacts {
        is_terminal: false,
        closed_at_start: false,
        read_only: false,
    }
}

struct Ran {
    outcome: RepairOutcome,
    stdout: Vec<u8>,
    stderr: String,
}

/// The library, in this process, as `mnemonic repair` (§4.1: only the
/// self-name changes).
fn library(req: RepairRequest, stdin: &[u8]) -> Ran {
    let mut input: &[u8] = stdin;
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let outcome = {
        let mut io = RepairIo::new(&mut input, &mut out, &mut err, writable());
        run(req, &mut io)
    };
    Ran {
        outcome,
        stdout: out,
        stderr: String::from_utf8(err).unwrap(),
    }
}

/// What `mnemonic repair --mt1` builds from its flags: `RepairArgs`'
/// defaults are `--group-size 0` and `--separator space`.
fn request() -> RepairRequest {
    let mut req = RepairRequest::new("mnemonic repair");
    req.group_size = Some(0);
    req.separator = " ".to_string();
    req.allow_world_readable = true;
    req
}

/// The binary: (code, stdout, stderr).
fn binary(args: &[&str], stdin: &str) -> (Option<i32>, Vec<u8>, String) {
    let o = mnemonic().args(args).write_stdin(stdin).output().unwrap();
    (
        o.status.code(),
        o.stdout,
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

/// The elided form of the "even" set's chunks 2..: what `--elide-prefix`
/// prints, read from mt's own renderer rather than a hard-coded width.
fn elided_even() -> Vec<String> {
    let f = tmp(&lines(&strings("even")));
    let mut req = request();
    req.input = Some(f.path().to_path_buf());
    req.elide_prefix = true;
    let r = library(req, b"");
    assert_eq!(i32::from(r.outcome.code), OK, "{}", r.stderr);
    String::from_utf8(r.stdout)
        .unwrap()
        .lines()
        .skip(1)
        .map(str::to_string)
        .collect()
}

fn assert_parity(args: &[&str], stdin: &str, req: RepairRequest) {
    let (code, out, err) = binary(args, stdin);
    let r = library(req, stdin.as_bytes());
    assert_eq!(code, Some(i32::from(r.outcome.code)), "{args:?}: {err}");
    assert!(r.outcome.write_error.is_none());
    assert_eq!(
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&r.stdout),
        "{args:?}: stdout must be the library's, byte for byte"
    );
    assert_eq!(
        err, r.stderr,
        "{args:?}: stderr must be the library's, byte for byte"
    );
}

// ---- §4.1 parity: the binary is the library under the self-name ------------

#[test]
fn mt1_parity_corrected_set_from_in_file() {
    let f = tmp(&corrected_set());
    let p = f.path().to_str().unwrap();
    let mut req = request();
    req.input = Some(f.path().to_path_buf());
    assert_parity(
        &["repair", "--mt1", "--in", p, "--allow-world-readable"],
        "",
        req,
    );
    let (code, out, err) = binary(
        &["repair", "--mt1", "--in", p, "--allow-world-readable"],
        "",
    );
    assert_eq!(code, Some(REPAIRED), "{err}");
    assert_eq!(out, lines(&strings("even")).into_bytes());
    assert!(err.starts_with("mnemonic repair: CORRECTED"), "{err}");
}

#[test]
fn mt1_parity_clean_set_and_a_refusal() {
    for body in [lines(&strings("uneven")), "not a set\n".to_string()] {
        let f = tmp(&body);
        let p = f.path().to_str().unwrap();
        let mut req = request();
        req.input = Some(f.path().to_path_buf());
        assert_parity(
            &["repair", "--mt1", "--in", p, "--allow-world-readable"],
            "",
            req,
        );
    }
    let f = tmp("not a set\n");
    let p = f.path().to_str().unwrap();
    assert_eq!(
        binary(
            &["repair", "--mt1", "--in", p, "--allow-world-readable"],
            ""
        )
        .0,
        Some(INVALID)
    );
}

#[test]
fn mt1_parity_stdin_and_the_bare_dash() {
    let set = corrected_set();
    let mut req = request();
    assert_parity(&["repair", "--mt1", "--allow-world-readable"], &set, req);
    req = request();
    req.stdin_dash = true;
    assert_parity(
        &["repair", "--mt1", "-", "--allow-world-readable"],
        &set,
        req,
    );
}

#[test]
fn mt1_parity_layout_flags() {
    let set = corrected_set();
    let mut req = request();
    req.elide_prefix = true;
    req.group_size = Some(5);
    req.separator = "  ".to_string();
    assert_parity(
        &[
            "repair",
            "--mt1",
            "--allow-world-readable",
            "--elide-prefix",
            "--group-size",
            "5",
            "--separator",
            "  ",
        ],
        &set,
        req,
    );
    // The keyword `space` is one space.
    let mut req = request();
    req.group_size = Some(4);
    assert_parity(
        &[
            "repair",
            "--mt1",
            "--allow-world-readable",
            "--group-size",
            "4",
            "--separator",
            "space",
        ],
        &set,
        req,
    );
}

#[test]
fn mt1_parity_elided_set_reads_back() {
    // An elided set (chunk 1 whole, the rest elided) repairs as mt reads it.
    let mut v = vec![strings("even")[0].clone()];
    v.extend(elided_even());
    let body = lines(&v);
    assert_parity(
        &["repair", "--mt1", "--allow-world-readable"],
        &body,
        request(),
    );
}

#[test]
fn mt1_admitted_material_is_the_set() {
    // §3.2 item 6: under the override an argv mt1 token is stripped from what
    // clap sees and becomes the set.
    let s = strings("even");
    let (code, out, err) = binary(
        &[
            "--allow-argv-secret",
            "repair",
            "--mt1",
            &s[0],
            &s[1],
            &s[2],
            &s[3],
            &s[4],
            &s[5],
            "--allow-world-readable",
        ],
        "",
    );
    assert_eq!(code, Some(OK), "{err}");
    assert_eq!(out, lines(&s).into_bytes());
}

// ---- §2.1 and §3.2: the argv grid -----------------------------------------

/// Batch 5b (§3.2 item 2): an mt1 string on argv is ACCEPTED with a warning,
/// never refused (8) for being there; stderr holds the warning first and
/// never the token. A call `repair` reads prints the repaired set, which is
/// its output, not an echo, so stdout is checked only on the other verbs.
fn assert_warned_no_echo(args: &[&str], secret: &str) {
    let (code, out, err) = binary(args, "");
    assert_ne!(code, Some(REFUSED), "{args:?}: {err}");
    assert!(err.starts_with("warning: argument "), "{args:?}: {err}");
    assert!(
        !err.contains(secret),
        "{args:?}: the warning must not echo the token:\n{err}"
    );
    if args.first() != Some(&"repair") {
        let out = String::from_utf8_lossy(&out);
        assert!(!out.contains(secret), "{args:?}: stdout echoes:\n{out}");
    }
}

#[test]
fn mt1_on_argv_is_accepted_with_a_warning_on_every_verb() {
    let s = &strings("even")[0];
    let grouped = s
        .chars()
        .collect::<Vec<_>>()
        .chunks(5)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ");
    let upper = s.to_uppercase();
    let eq = format!("--md1={s}");
    let shapes: Vec<&str> = vec![s, &grouped, &upper];
    for verb in [
        vec!["repair"],
        vec!["repair", "--mt1"],
        vec!["inspect"],
        vec!["verify-bundle", "--network", "mainnet"],
        vec!["xpub-search"],
        vec!["convert"],
        vec!["bundle"],
    ] {
        for shape in &shapes {
            let mut a = verb.clone();
            a.push(shape);
            assert_warned_no_echo(&a, &s[12..40]);
        }
        let mut a = verb.clone();
        a.push(&eq);
        assert_warned_no_echo(&a, &s[12..40]);
        let mut a = verb.clone();
        a.extend(["--in", s.as_str()]);
        assert_warned_no_echo(&a, &s[12..40]);
    }
}

#[test]
fn mt1_on_argv_warning_carries_the_history_block() {
    let s = &strings("even")[0];
    let (code, _, err) = binary(&["inspect", s], "");
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(err.contains("looks like a bearer string"), "{err}");
    assert!(err.contains("It was not taken as mt1 input"), "{err}");
    assert!(
        err.contains("YOUR SHELL MAY HAVE KEPT THIS COMMAND"),
        "{err}"
    );
    assert!(err.contains("mnemonic"), "{err}");
}

#[test]
fn mt1_prefix_of_any_length_is_warned_on_the_hrp_routing_verbs() {
    for verb in [
        vec!["repair"],
        vec!["inspect"],
        vec!["verify-bundle", "--network", "mainnet"],
        vec!["xpub-search"],
    ] {
        for token in ["mt1p", "MT1P9H8", "mtlp9h8jq", "mti9h8", "mt1p9h8jo"] {
            let mut a = verb.clone();
            a.push(token);
            let (code, _, err) = binary(&a, "");
            assert_ne!(code, Some(REFUSED), "{a:?}: {err}");
            assert!(err.starts_with("warning: argument "), "{a:?}: {err}");
            assert!(!err.contains(token), "{a:?}: {err}");
        }
    }
}

#[test]
fn mt1_unquoted_groups_are_warned_on_the_hrp_routing_verbs() {
    // §3.3: an unquoted grouped string arrives one group per token; the first
    // group `mt1p…` is warned (item 8), after `--mt1` or an item 8 group every
    // later group is a line of the one set (§2.1), the reader's parse error
    // stands, and the remedy line follows it once.
    let s = &strings("even")[0];
    let groups: Vec<String> = s
        .chars()
        .collect::<Vec<_>>()
        .chunks(5)
        .map(|c| c.iter().collect())
        .collect();
    for lead in [vec!["repair"], vec!["repair", "--mt1"], vec!["inspect"]] {
        let mut a: Vec<&str> = lead.clone();
        a.extend(groups.iter().map(String::as_str));
        let (code, _, err) = binary(&a, "");
        assert_ne!(code, Some(REFUSED), "{a:?}: {err}");
        assert!(err.starts_with("warning: argument "), "{a:?}: {err}");
        assert_eq!(
            err.matches("if these are groups of one string, quote them as one argument: mnemonic repair '<group> <group> \u{2026}'")
                .count(),
            1,
            "{a:?}: {err}"
        );
        for g in &groups[1..] {
            if g.len() == 5 {
                assert!(!err.contains(&format!(" {g} ")), "{err}");
            }
        }
    }
}

/// §2.1: `--mt1=<value>` is `--mt1` followed by `<value>` as a positional of
/// the one set, whatever the value (`-` included); no switch takes a value.
#[test]
fn mt1_with_a_value_is_read_as_a_positional_of_the_set() {
    for v in ["-", "x", "", "mt1p9h8"] {
        let flag = format!("--mt1={v}");
        let (code, out, err) = binary(&["repair", &flag], "");
        assert_eq!(code, Some(INVALID), "{flag}: {err}");
        assert!(out.is_empty());
        assert!(!err.contains("takes no value"), "{err}");
    }
    // A positional other than a bare `-` is a line of the set, whatever its
    // shape: the reader's own answer. Two bare `-` are one stdin read too many.
    for extra in [vec!["foo"], vec!["0123"]] {
        let mut a = vec!["repair", "--mt1"];
        a.extend(extra.iter());
        let (code, _, err) = binary(&a, "");
        assert_eq!(code, Some(INVALID), "{a:?}: {err}");
        assert!(
            !err.contains("a value was given on the command line"),
            "{err}"
        );
    }
    let (code, _, err) = binary(&["repair", "--mt1", "-", "-"], "");
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(
        err.contains("repair: `-` was given twice; stdin can be read once. Give `-` once."),
        "{err}"
    );
}

#[test]
fn elided_mt1_chunk_is_not_refused_but_gets_the_hint_and_history_block() {
    let e = &elided_even()[0];
    for verb in [vec!["repair"], vec!["inspect"]] {
        let mut a = verb.clone();
        a.push(e);
        let (code, out, err) = binary(&a, "");
        assert_eq!(code, Some(INVALID), "{a:?}: {err}");
        assert!(out.is_empty());
        assert!(!err.contains(e.as_str()), "{err}");
        assert!(err.contains("elided `mt1` chunk"), "{err}");
        assert!(err.contains("whole set"), "{err}");
        assert!(
            err.contains("YOUR SHELL MAY HAVE KEPT THIS COMMAND"),
            "{err}"
        );
    }
}

#[test]
fn mt1_positional_without_mt1_is_routed_by_its_hrp() {
    // §2.1 (Batch 5b): an mt1 positional makes the call an mt1 call as if
    // `--mt1` were given; the override changes nothing for it.
    let s = &strings("even")[0];
    let (code, _, err) = binary(&["--allow-argv-secret", "repair", s], "");
    assert_ne!(code, Some(USAGE), "{err}");
    assert!(
        err.starts_with("warning: argument 3 (87 characters)"),
        "{err}"
    );
    assert!(!err.contains(&s[12..40]), "{err}");
}

// ---- §2.1: the 64 rows ------------------------------------------------------

#[test]
fn mt1_is_alone_in_a_call() {
    let ms1 = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
    for extra in [
        vec!["--ms1", "-"],
        vec!["--mk1", "-"],
        vec!["--md1", "-"],
        vec!["--json"],
        vec!["--max-indel", "1"],
        vec!["--max-subst", "1"],
    ] {
        let mut a = vec!["repair", "--mt1"];
        a.extend(extra.iter());
        let (code, out, err) = binary(&a, ms1);
        assert_eq!(code, Some(USAGE), "{a:?}: {err}");
        assert!(out.is_empty(), "{a:?}");
    }
}

#[test]
fn mt1_layout_flags_need_mt1() {
    let md1 = "md1pqqgqpsqw3qj3kpgceney";
    for extra in [
        vec!["--elide-prefix"],
        vec!["--group-size", "4"],
        vec!["--separator", "space"],
        vec!["--allow-world-readable"],
    ] {
        let mut a = vec!["repair", "--md1", md1];
        a.extend(extra.iter());
        let (code, _, err) = binary(&a, "");
        assert_eq!(code, Some(USAGE), "{a:?}: {err}");
        assert!(err.contains("need --mt1"), "{err}");
    }
}

#[test]
fn mt1_separator_guard_is_usage() {
    for sep in ["-", ",", "\n", "a"] {
        let (code, _, err) = binary(&["repair", "--mt1", "--separator", sep], &corrected_set());
        assert_eq!(code, Some(USAGE), "{sep:?}: {err}");
    }
}

#[test]
fn out_without_ms1_or_mt1_is_usage() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("o.txt");
    let (code, _, err) = binary(
        &[
            "repair",
            "--md1",
            "md1pqqgqpsqw3qj3kpgceney",
            "--out",
            out.to_str().unwrap(),
        ],
        "",
    );
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(!out.exists());
}

// ---- --out, same file, world-readable --------------------------------------

#[test]
fn mt1_out_writes_the_set_and_refuses_the_input_file() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("set.txt");
    let (code, _, err) = binary(
        &[
            "repair",
            "--mt1",
            "--out",
            out.to_str().unwrap(),
            "--allow-world-readable",
        ],
        &corrected_set(),
    );
    assert_eq!(code, Some(REPAIRED), "{err}");
    assert_eq!(
        std::fs::read_to_string(&out).unwrap(),
        lines(&strings("even"))
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&out).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode & 0o077, 0, "the artifact is private: {mode:o}");
    }
    // `--out` names the `--in` file: refused before any read.
    let f = tmp(&corrected_set());
    let p = f.path().to_str().unwrap();
    let (code, _, err) = binary(&["repair", "--mt1", "--in", p, "--out", p], "");
    assert_eq!(code, Some(REFUSED), "{err}");
    assert_eq!(std::fs::read_to_string(f.path()).unwrap(), corrected_set());
}

#[cfg(unix)]
#[test]
fn mt1_out_that_is_stdout_is_refused() {
    for p in ["/dev/stdout", "/proc/self/fd/1"] {
        let (code, _, err) = binary(&["repair", "--mt1", "--out", p], &corrected_set());
        assert_eq!(code, Some(REFUSED), "{p}: {err}");
    }
}

#[cfg(unix)]
fn sh(script: &str, stdin: &str) -> (Option<i32>, String) {
    let bin = assert_cmd::cargo::cargo_bin("mnemonic");
    let o = std::process::Command::new("sh")
        .arg("-c")
        .arg(script)
        .arg(bin)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut c| {
            c.stdin.take().unwrap().write_all(stdin.as_bytes())?;
            c.wait_with_output()
        })
        .unwrap();
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

#[cfg(unix)]
#[test]
fn mt1_world_readable_stdout_file_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("plain.txt");
    std::fs::write(&out, "").unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    let script = format!("exec \"$0\" repair --mt1 > '{}'", out.display());
    let (code, err) = sh(&script, &corrected_set());
    assert_eq!(code, Some(REFUSED), "{err}");
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "");
    let script = format!(
        "exec \"$0\" repair --mt1 --allow-world-readable > '{}'",
        out.display()
    );
    let (code, err) = sh(&script, &corrected_set());
    assert_eq!(code, Some(REPAIRED), "{err}");
}

// ---- the write-failure line -------------------------------------------------

#[cfg(unix)]
#[test]
fn mt1_failed_writes_print_exactly_one_line_last() {
    let lead = "mnemonic: cannot write the output:";
    // `/dev/full` is Linux only: macOS has none, and `>/dev/full` there fails
    // in the shell before `mnemonic` runs (exit 1, "Permission denied").
    let mut redirects = vec![(">&-", REPAIRED | IO), ("1</dev/null", REPAIRED | IO)];
    if cfg!(target_os = "linux") {
        redirects.push((">/dev/full", REPAIRED | IO));
    }
    for (redirect, want) in redirects {
        let script = format!("exec \"$0\" repair --mt1 --allow-world-readable {redirect}");
        let (code, err) = sh(&script, &corrected_set());
        assert_eq!(code, Some(want), "{redirect}: {err}");
        assert_eq!(err.matches(lead).count(), 1, "{redirect}: {err}");
        assert!(
            err.trim_end().lines().last().unwrap().starts_with(lead),
            "{redirect}: the write-failure line is last:\n{err}"
        );
        assert!(
            err.starts_with("mnemonic repair: CORRECTED"),
            "{redirect}: the notice still leads:\n{err}"
        );
    }
    // A clean set and a failed write: 32 alone.
    if !cfg!(target_os = "linux") {
        return;
    }
    let script = "exec \"$0\" repair --mt1 --allow-world-readable >/dev/full";
    let (code, err) = sh(script, &lines(&strings("uneven")));
    assert_eq!(code, Some(IO), "{err}");
}

// ---- 2a: prefix damage under the elided shape ------------------------------

#[test]
fn prefix_damaged_md1_positionals_are_unknown_hrp_with_hint() {
    let e = &elided_even()[0];
    let tail = &e[2..];
    for tok in [format!("mdqq{tail}"), format!("mdlqq{tail}")] {
        let (code, out, err) = binary(&["repair", &tok], "");
        assert_eq!(code, Some(INVALID), "{tok}: {err}");
        assert!(out.is_empty());
        assert!(!err.contains(&tok[4..30]), "{err}");
        assert!(err.contains("--max-indel 1"), "{err}");
        assert!(
            err.contains("YOUR SHELL MAY HAVE KEPT THIS COMMAND"),
            "{err}"
        );
    }
}

#[test]
fn hrp_mismatch_does_not_echo_the_value() {
    let e = &elided_even()[0];
    let tok = format!("mdqq{}", &e[2..]);
    for verb in [
        vec!["repair"],
        vec!["inspect"],
        vec!["verify-bundle", "--network", "mainnet", "--mk1", MK1],
    ] {
        let mut a = verb.clone();
        a.extend(["--md1", tok.as_str()]);
        let (code, _, err) = binary(&a, "");
        assert_eq!(code, Some(INVALID), "{a:?}: {err}");
        assert!(err.contains("has no recognisable HRP"), "{a:?}: {err}");
        assert!(!err.contains(&tok[4..30]), "{a:?}: {err}");
    }
    // A known HRP is still named.
    let (code, _, err) = binary(&["repair", "--md1", MK1], "");
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(err.contains("got 'mk'"), "{err}");
    assert!(!err.contains("qprsqhpp0f30"), "{err}");
}

#[test]
fn in_file_lines_are_routed_and_never_echoed() {
    // An mt1 line in a file is read as an mt1 line (a file is a private
    // channel, §2.1): the reader's own answer, nothing echoed on stderr.
    let s = &strings("even")[0];
    let f = tmp(&format!("{s}\n"));
    let (code, _, err) = binary(&["repair", "--in", f.path().to_str().unwrap()], "");
    assert_ne!(code, Some(REFUSED), "{err}");
    assert!(!err.contains(&s[12..40]), "{err}");
    // An unroutable line: UnknownHrp, by line number.
    let f = tmp("\n  \nzzqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq\n");
    let (code, _, err) = binary(&["repair", "--in", f.path().to_str().unwrap()], "");
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(err.contains("line 3 of"), "{err}");
    assert!(!err.contains("zzqqq"), "{err}");
    // A path that cannot be opened: 32.
    let (code, _, err) = binary(&["repair", "--in", "/nonexistent/x.txt"], "");
    assert_eq!(code, Some(IO), "{err}");
}

#[test]
fn in_with_a_dense_path_value_is_not_echoed() {
    // §3.2 item 9: a dense `--in` value (here an elided mt1 chunk, which is
    // not refused on argv) is named by position only.
    let e = &elided_even()[0];
    let (code, _, err) = binary(&["repair", "--in", e], "");
    assert_eq!(code, Some(IO), "{err}");
    assert!(!err.contains(e.as_str()), "{err}");
    assert!(err.contains("could not be opened"), "{err}");
    let card = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
    let (code, _, err) = binary(&["repair", &format!("--in={card}")], "");
    assert_eq!(code, Some(IO));
    assert_eq!(err.matches("50 characters").count(), 2, "{err}");
    assert!(!err.contains(card));
}

#[test]
fn two_stdin_readers_are_usage() {
    let (code, _, err) = binary(&["repair", "--ms1", "-", "-"], "");
    assert_eq!(code, Some(USAGE), "{err}");
}

// ---- T1 whole-diff review r1 ------------------------------------------------

/// The bits line `mnemonic repair --help` ends with (§4.2, exit-code R11:
/// "its line names 2, 4, 8, 16, 32 and 64").
const REPAIR_BITS: &str = "Exit status: 0, 64 or 101, or the sum of: 2 an input is invalid; \
4 verify the result before trusting it; 8 refused; 16 a correction was applied or a damaged \
copy needs re-cutting; 32 a file or device failed.";

/// I3: `mnemonic repair --help` ends with the bits line, exact (whitespace
/// normalised: clap may wrap it).
#[test]
fn repair_help_ends_with_the_exit_bits_line() {
    let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    for flag in ["--help", "-h"] {
        let (code, out, err) = binary(&["repair", flag], "");
        assert_eq!(code, Some(OK), "{err}");
        let out = String::from_utf8(out).unwrap();
        assert!(
            norm(&out).ends_with(&norm(REPAIR_BITS)),
            "{flag}: the help must end with the bits line:\n{out}"
        );
    }
}

/// I3: the verb's description names mt1, in the root help and its own.
#[test]
fn repair_description_names_mt1() {
    for args in [vec!["--help"], vec!["repair", "--help"]] {
        let (_, out, _) = binary(&args, "");
        let out = String::from_utf8(out).unwrap();
        assert!(
            out.contains("ms1 / mk1 / md1 / mt1"),
            "{args:?}: the description names mt1:\n{out}"
        );
    }
}

/// M1: `--out` naming the `--in` file names the `--out` argument by its own
/// position, once, with the history block for a dense value; naming stdout
/// does not claim the input came from `--in`.
#[test]
fn out_conflict_names_the_out_argument() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir
        .path()
        .join("platesetseventeencopyforthesafedepositboxnumberone.txt");
    std::fs::write(&p, corrected_set()).unwrap();
    let p = p.to_str().unwrap();
    let (code, out, err) = binary(&["repair", "--mt1", "--in", p, "--out", p], "");
    assert_eq!(code, Some(REFUSED), "{err}");
    assert!(out.is_empty());
    assert!(!err.contains(p), "{err}");
    assert!(
        err.contains("argument 6"),
        "the --out value is argument 6:\n{err}"
    );
    assert!(!err.contains("--out the --out value"), "{err}");
    assert!(
        err.contains("YOUR SHELL MAY HAVE KEPT THIS COMMAND"),
        "a dense value gets the history block:\n{err}"
    );
    for args in [
        vec!["repair", "--mt1", "--out", "/dev/stdout"],
        vec!["repair", "--ms1", "-", "--out", "/dev/stdout"],
    ] {
        let (code, _, err) = binary(&args, &corrected_set());
        assert_eq!(code, Some(REFUSED), "{args:?}: {err}");
        assert!(!err.contains("read from --in"), "{args:?}: {err}");
        assert!(err.contains("stdout"), "{args:?}: {err}");
    }
}

// ---- tk#239 whole-diff review s1 I-1: positionals first, routed lines -------

/// `even`'s chunk `i`, with six characters changed (more than the code
/// corrects).
fn unreadable(i: usize) -> String {
    damage_at(&strings("even")[i], &[10, 20, 30, 40, 50, 60])
}

#[test]
fn mt1_positionals_come_before_the_in_lines() {
    // §2.1 / Batch 5b (2): the positionals first, in argument order, then the
    // `--in` lines. The unreadable plate is argument 2 and the first string,
    // not the last one (the file's).
    let e = strings("even");
    let f = tmp(&lines(&e[1..]));
    let bad = unreadable(0);
    for extra in [&["repair", "--mt1"][..], &["repair"][..]] {
        let mut a = extra.to_vec();
        a.push(&bad);
        a.extend(["--in", f.path().to_str().unwrap()]);
        let (code, out, err) = binary(&a, "");
        assert_eq!(code, Some(INVALID), "{a:?}: {err}");
        assert!(out.is_empty(), "{a:?}");
        assert!(err.contains("string 1 could not be read"), "{a:?}: {err}");
        assert!(!err.contains("string 6"), "{a:?}: {err}");
    }
}

#[test]
fn mt1_dash_puts_its_stdin_lines_at_its_place() {
    // §2.1: a bare `-` is a positional and puts its stdin lines at its place:
    // `E0 - BAD5` is E0, the four stdin lines, then BAD5 as string 6.
    let e = strings("even");
    let bad = unreadable(5);
    let (code, _, err) = binary(&["repair", "--mt1", &e[0], "-", &bad], &lines(&e[1..5]));
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(err.contains("string 6 could not be read"), "{err}");
}

#[test]
fn mt1_other_kind_in_an_in_file_is_refused_alone() {
    // §2.1 "another kind in an mt1 call": without `--mt1` typed, an `--in`
    // line the toolkit routes as md1 is refused (2, after the read) with the
    // "alone" text, and nothing is repaired.
    let e = strings("even");
    let md1 = format!("md1{}", "q".repeat(64));
    let mut body = lines(&e[1..]);
    body.push_str(&format!("\n{md1}\n"));
    let f = tmp(&body);
    let (code, out, err) = binary(&["repair", &e[0], "--in", f.path().to_str().unwrap()], "");
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(out.is_empty());
    assert!(
        err.contains(
            "repair: an mt1 set is repaired alone, and line 7 of --in (67 characters) is md1 \
             input (argument 2 is an mt1 string); nothing was repaired. Run `mnemonic repair` \
             once for the mt1 strings and once for the others."
        ),
        "{err}"
    );
    assert!(!err.contains(&md1), "{err}");
}

#[test]
fn mt1_other_kind_on_stdin_is_refused_alone() {
    // The same row for a `-` line: "line K of stdin".
    let e = strings("even");
    let md1 = format!("md1{}", "q".repeat(64));
    let (code, out, err) = binary(
        &["repair", &e[0], "-"],
        &format!("{}{md1}\n", lines(&e[1..])),
    );
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(out.is_empty());
    assert!(
        err.contains(
            "and line 6 of stdin (67 characters) is md1 input (argument 2 is an mt1 string)"
        ),
        "{err}"
    );
}

// ---- tk#239 whole-diff review s1 I-2, M-2: help texts say what runs -------

/// The `--help` text of `args`, whitespace-normalised.
fn help(args: &[&str]) -> String {
    let (code, out, err) = binary(args, "");
    assert_eq!(code, Some(OK), "{err}");
    String::from_utf8(out)
        .unwrap()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn repair_out_help_says_where_the_ms1_goes() {
    // I-2 (SECRET): the help says where the repaired string goes. With --ms1
    // --out it is not on stdout (ms-1 DP3), as `ms repair --out`.
    let h = help(&["repair", "--help"]);
    assert!(!h.contains("stdout still carries"), "{h}");
    assert!(
        h.contains(
            "Write the repaired ms1 (or, with --mt1, the repaired mt1 set) to FILE, \
             created 0600. With --ms1, stdout carries no report and no repaired ms1, and \
             --json prints only public fields (as `ms repair --out`); with --mt1, nothing \
             goes to stdout. Only with --ms1 or --mt1. A corrected string that is not a \
             card or share, or a candidate that is not confirmed, is not written (ms1 only; with \
             --mt1 the file is written as `mt repair` writes it)"
        ),
        "{h}"
    );
}

#[test]
fn argv_card_help_no_longer_says_refused() {
    // M-2 (SECRET): an inline card or mt1 string on argv is used as given,
    // with a warning (Batch 5/5b); no help says it is refused or never read
    // from the command line.
    let h = help(&["repair", "--help"]);
    assert!(!h.contains("never from the command line"), "{h}");
    for verb in ["verify-bundle", "import-wallet"] {
        let h = help(&[verb, "--help"]);
        assert!(!h.contains("REFUSED"), "{verb}: {h}");
        assert!(
            h.contains("An inline card on argv is used as given, with a warning"),
            "{verb}: {h}"
        );
    }
}

// ---- tk#239 whole-diff review s1 M-1 ----------------------------------------

#[test]
fn in_equals_dense_value_prints_one_history_block() {
    // §2.1 `--in` row: a value the call's warning already named prints alone.
    // The inline `--in=<value>` form gets the same: one history block (the
    // warning's), and the open error without a second hint.
    let s = &strings("even")[0];
    for args in [
        vec!["repair".to_string(), format!("--in={s}")],
        vec!["repair".to_string(), "--in".to_string(), s.clone()],
    ] {
        let a: Vec<&str> = args.iter().map(String::as_str).collect();
        let (code, _, err) = binary(&a, "");
        assert_eq!(code, Some(IO), "{a:?}: {err}");
        assert_eq!(
            err.matches("YOUR SHELL MAY HAVE KEPT THIS COMMAND").count(),
            1,
            "{a:?}: {err}"
        );
    }
}

// ---- tk#239 whole-diff review s1 N-2 ----------------------------------------

#[test]
fn bare_dash_twice_prints_the_spec_text_without_mt1() {
    // §2.1 bare-`-` row: 64, printed exactly as the mt1 path prints it.
    let (code, out, err) = binary(&["repair", "-", "-"], "");
    assert_eq!(code, Some(USAGE), "{err}");
    assert!(out.is_empty());
    assert!(
        err.contains("repair: `-` was given twice; stdin can be read once. Give `-` once."),
        "{err}"
    );
}

#[test]
fn implicit_mt1_keeps_comments() {
    let e = strings("even");
    for note in ["# ms1 backup is elsewhere", "my ms1 share: see other plate"] {
        for elided in [false, true] {
            let tail: Vec<_> = e[1..]
                .iter()
                .map(|v| {
                    if elided {
                        v[11..].to_owned()
                    } else {
                        v.clone()
                    }
                })
                .collect();
            let f = tmp(&format!("{note}\n{}", lines(&tail)));
            let (code, out, err) =
                binary(&["repair", &e[0], "--in", f.path().to_str().unwrap()], "");
            assert_eq!(code, Some(0), "{err}");
            assert!(!out.is_empty());
        }
    }
}

#[test]
fn typed_elided_remedy_keeps_route() {
    let e = &elided_even()[0];
    let (code, _, err) = binary(&["repair", "--mt1", e, "qqqqq"], "");
    assert_ne!(code, Some(OK));
    assert!(
        err.contains("mnemonic repair --mt1 '<group> <group>"),
        "{err}"
    );
    assert!(!err.contains(e));
}

#[test]
fn typed_mt1_refuses_two_inputs_and_a_lone_descriptor() {
    let line = "md1pea8jsqqyq802gggqpsg5q4uj85r53yu404\n";
    let f = tmp(line);
    let path = f.path().to_str().unwrap();
    for (args, input, rc, message) in [
        (
            vec!["repair", "--mt1", "-", "--in", path],
            "",
            64,
            "two different inputs",
        ),
        (
            vec!["repair", "--mt1", "--in", path],
            "",
            2,
            "not an mt1 set",
        ),
        (vec!["repair", "--mt1"], line, 2, "not an mt1 set"),
    ] {
        let (code, out, err) = binary(&args, input);
        assert_eq!(code, Some(rc), "{err}");
        assert!(out.is_empty() && err.contains(message), "{err}");
    }
}

/// How many times the history steps are printed, in either wording: that of
/// `mnemonic` and the present `mt-cli`, or that of an earlier `mt-cli`.
fn history_blocks(err: &str) -> usize {
    err.matches("YOUR SHELL MAY HAVE KEPT THIS COMMAND").count()
        + err.matches("TO PURGE WHAT ALREADY LEAKED").count()
}

/// An `--out` path that cannot be written and that holds an mt1 string: the
/// library's refusal of it names a typed value.
fn unwritable_out_with_a_string(dir: &std::path::Path) -> String {
    let path = dir.join("no-such-folder").join(&strings("even")[0]);
    path.to_str().unwrap().to_string()
}

/// `mnemonic` prints the history steps for a warned argument itself, and the
/// library it runs says nothing of them a second time.
#[test]
fn repair_mt1_prints_the_history_steps_once() {
    let first = &strings("even")[0];
    let (code, stdout, err) = binary(&["repair", "--mt1", "--in", first], "");
    assert_eq!(code, Some(IO), "{err}");
    assert!(stdout.is_empty(), "{err}");
    assert!(err.starts_with("warning: argument"), "{err}");
    assert_eq!(history_blocks(&err), 1, "{err}");
}

/// `mnemonic` warned about nothing, so the steps are the library's: the
/// present ones, with no `sed` line.
#[test]
fn repair_mt1_out_path_holding_a_string_prints_no_sed_line() {
    let f = tmp(&lines(&strings("even")));
    let dir = tempfile::tempdir().unwrap();
    let out = unwritable_out_with_a_string(dir.path());

    let (code, stdout, err) = binary(
        &[
            "repair",
            "--mt1",
            "--in",
            f.path().to_str().unwrap(),
            "--out",
            &out,
        ],
        "",
    );
    assert_eq!(code, Some(IO), "{err}");
    assert!(stdout.is_empty(), "{err}");
    assert!(!err.contains("sed -i"), "{err}");
    assert!(
        err.contains(r#"f=$HISTFILE; unset HISTFILE; nano "$f""#),
        "{err}"
    );
    assert_eq!(history_blocks(&err), 1, "{err}");
}

/// `mnemonic` warned about nothing, and the library refuses a typed value: the
/// steps are the library's, so they are told once and not left out.
#[test]
fn repair_mt1_leaves_the_history_steps_to_the_library_where_it_warned_of_nothing() {
    let path = unwritable_out_with_a_string(tempfile::tempdir().unwrap().path());
    let (code, stdout, err) = binary(&["repair", "--mt1", "--in", &path], "");
    assert_eq!(code, Some(IO), "{err}");
    assert!(stdout.is_empty(), "{err}");
    assert!(!err.contains("warning: argument"), "{err}");
    assert_eq!(history_blocks(&err), 1, "{err}");
}

/// Stored sets of two random regtest payments, damaged, with a string missing
/// or twice, of two signings mixed, with the set number of the txid, and with a
/// signature byte changed under right checksums. Whatever is called a whole set
/// is the original one; everything else is a part that says so, or a refusal.
/// The expected exit status and stdout are those of `mt repair`.
#[test]
fn repair_mt1_stored_random_sets_give_the_original_or_refuse() {
    let file: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/repair_mt1_random_v1.json")).unwrap();
    let list = |v: &serde_json::Value| -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().to_string())
            .collect()
    };
    let cases = file["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 26);
    for (n, case) in cases.iter().enumerate() {
        let name = case["name"].as_str().unwrap();
        let input = list(&case["input"]);
        let body = lines(&input);
        let f = tmp(&body);
        // By turns from a file, from stdin and from the arguments.
        let (code, stdout, err) = match n % 3 {
            0 => binary(&["repair", "--mt1", "--in", f.path().to_str().unwrap()], ""),
            1 => binary(&["repair", "--mt1", "-"], &body),
            _ => {
                let mut args = vec!["repair", "--mt1"];
                args.extend(input.iter().map(String::as_str));
                binary(&args, "")
            }
        };
        let got: Vec<String> = String::from_utf8(stdout)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect();
        assert_eq!(code.map(i64::from), case["exit"].as_i64(), "{name}: {err}");
        assert_eq!(got, list(&case["stdout"]), "{name}: {err}");
        let original = list(&case["original"]);
        let says = case["says"].as_str().unwrap();
        assert_eq!(
            err.contains("transaction re-derives its id."),
            says == "whole",
            "{name}: {err}"
        );
        // The check number of the whole transaction, and never of a part.
        assert_eq!(
            err.contains("\nSIGNED COPY "),
            says == "whole",
            "{name}: {err}"
        );
        match says {
            "whole" => assert_eq!(got, original, "{name}"),
            "partial" => {
                assert!(err.contains("PARTIAL"), "{name}: {err}");
                assert!(got.iter().all(|s| original.contains(s)), "{name}");
            }
            "refused" => {
                assert!(err.contains("REFUSED"), "{name}: {err}");
                assert!(got.is_empty(), "{name}");
            }
            other => panic!("{name}: {other}"),
        }
    }
}
