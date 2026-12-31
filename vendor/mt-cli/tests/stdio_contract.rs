//! FIX_stdio_contract (§6j J2, J3, J6, J8, J9): one test per row of
//! `design/FIX_stdio_contract.md` §5 / `.rows.tsv`. Each test runs its row's
//! command AS PRINTED in the rows file, under `bash -c` in a fresh empty
//! directory, with the `mt` binary first on PATH and stdin `/dev/null`, and
//! asserts the row's GREEN column. An `O` row is today's output that its `R`
//! row must equal. Public test data only (mt1 v1 test vector 0), signet.
//!
//! Platform gates (doc section 6): the whole file is unix-only (io-lib does not
//! see a redirected stdin or stdout on Windows, and the `(os error N)` texts are
//! Unix errnos). The pty rows (`script(1)`), R35 (`stat -c`, `/dev/stdout`), R51
//! (`/dev/shm`) and R53 (`/dev/stdin`) are Linux-only.
#![cfg(unix)]

mod common;

use common::exit::{IO, OK, REFUSED, USAGE};
use std::process::{Command, Stdio};

// A copy of the design record (kept byte-identical by hand): code must not read files under design/, which the docs-only CI skip ignores.
const ROWS: &str = include_str!("fixtures/stdio_contract.rows.tsv");

const NOTE: &str = "note: `mt repair` is deprecated and will be removed in a later release; use `mnemonic repair --mt1`, which reads the same input and exits the same way.\n";

struct Run {
    code: Option<i32>,
    out: String,
    err: String,
}

/// The command of row `id`, as printed in the rows file.
fn cmd_of(id: &str) -> String {
    for line in ROWS.lines() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        if let Some((i, c)) = line.split_once('\t') {
            if i == id {
                return c.to_string();
            }
        }
    }
    panic!("no row {id} in the rows file");
}

/// Run `cmd` under `bash -c` in a fresh empty directory, `mt` first on PATH.
fn run_cmd(cmd: &str) -> Run {
    let dir = tempfile::tempdir().unwrap();
    let bin = std::path::Path::new(env!("CARGO_BIN_EXE_mt"))
        .parent()
        .unwrap()
        .to_path_buf();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let mut bash = Command::new("bash");
    // An exported bash function (BASH_FUNC_mt%%) would shadow the build too.
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().starts_with("BASH_FUNC_") {
            bash.env_remove(k);
        }
    }
    let o = bash
        .arg("-c")
        .arg(cmd)
        .current_dir(dir.path())
        .env("PATH", path)
        // util-linux script runs the inner command with $SHELL. A user's
        // login shell can reset PATH and select an installed mt instead.
        .env("SHELL", "/bin/bash")
        .env_remove("BASH_ENV")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    Run {
        code: o.status.code(),
        out: String::from_utf8_lossy(&o.stdout).into_owned(),
        err: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

fn row(id: &str) -> Run {
    run_cmd(&cmd_of(id))
}

/// `<J2s>` (doc D2): the strings twice.
fn j2s(verb: &str, a: &str, b: &str) -> String {
    format!(
        "mt {verb}: REFUSED — §10.10, {a} and {b} both read stdin, and stdin can be read once\n\n  Both name standard input, and mt reads standard input once, to its\n  end: a second reader would find it empty.\n\n  Give `-` once.\n"
    )
}

/// `<J2t>` (doc D2): the strings and the transaction.
fn j2t(a: &str) -> String {
    format!(
        "mt verify: REFUSED — §10.10, {a} and --transaction both read stdin, and stdin can be read once\n\n  The strings and the transaction would both come from standard input,\n  and mt reads standard input once, to its end: the second reader\n  would find it empty.\n\n  Name one of them as a file: --in FILE for the strings, with no `-`\n  beside it, or --transaction FILE for the transaction.\n"
    )
}

const BEARER: &str =
    "WARNING: the strings went into r.txt — and they are BEARER, exactly like the plate.";

/// stdio-pins-no-self-test: a row runs the build whatever the caller's shell
/// carries. The test runs itself again with a fish `SHELL`, a `BASH_ENV`, an
/// exported function and both displays set, and reads a row's environment.
#[test]
fn stdio_pins_no_self_test() {
    const CHILD: &str = "MT_STDIO_PINS_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let r = run_cmd(
            "echo \"$SHELL ${DISPLAY-unset} ${WAYLAND_DISPLAY-unset}\"; type -t mt; command -v mt",
        );
        assert_eq!(
            r.out,
            format!(
                "/bin/bash unset unset\nfile\n{}\n",
                env!("CARGO_BIN_EXE_mt")
            )
        );
        assert_eq!(r.err, "");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let bash_env = dir.path().join("bash-env");
    std::fs::write(&bash_env, "echo BASH_ENV-ran >&2\n").unwrap();
    let o = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "stdio_pins_no_self_test", "--nocapture"])
        .env(CHILD, "1")
        .env("SHELL", "/usr/bin/fish")
        .env("BASH_ENV", &bash_env)
        .env("BASH_FUNC_mt%%", "() {  echo shadow\n}")
        .env("DISPLAY", ":9")
        .env("WAYLAND_DISPLAY", "wayland-9")
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(o.status.success(), "{out}{err}");
    assert!(out.contains("1 passed"), "{out}");
}

// ---- J2: stdin is read once ----

#[test]
fn stdio_r1_decode_dash_dash_refused() {
    let r = row("R1");
    assert_eq!(r.code, Some(USAGE), "{}", r.err);
    assert_eq!(r.out, "");
    assert_eq!(
        r.err,
        j2s("decode", "the first positional", "the second positional")
    );
}

#[test]
fn stdio_r2_in_dash_and_dash_refused() {
    let r = row("R2");
    assert_eq!(r.code, Some(USAGE), "{}", r.err);
    assert_eq!(r.out, "");
    assert_eq!(r.err, j2s("decode", "--in", "the first positional"));
}

#[test]
fn stdio_r3_verify_dash_dash_refused() {
    let r = row("R3");
    assert_eq!(r.code, Some(USAGE), "{}", r.err);
    assert_eq!(r.out, "");
    assert_eq!(
        r.err,
        j2s("verify", "the first positional", "the second positional")
    );
}

#[test]
fn stdio_r4_inspect_dash_dash_refused() {
    let r = row("R4");
    assert_eq!(r.code, Some(USAGE), "{}", r.err);
    assert_eq!(r.out, "");
    assert_eq!(
        r.err,
        j2s("inspect", "the first positional", "the second positional")
    );
}

#[test]
fn stdio_r5_encode_dash_dash_refused() {
    let r = row("R5");
    assert_eq!(r.code, Some(USAGE), "{}", r.err);
    assert_eq!(r.out, "");
    assert_eq!(
        r.err,
        j2s("encode", "the first positional", "the second positional")
    );
}

#[test]
fn stdio_r6_encode_in_dash_and_dash_refused() {
    let r = row("R6");
    assert_eq!(r.code, Some(USAGE), "{}", r.err);
    assert_eq!(r.out, "");
    assert_eq!(r.err, j2s("encode", "--in", "the first positional"));
}

#[test]
fn stdio_r7_repair_dash_dash_refused() {
    let r = row("R7");
    assert_eq!(r.code, Some(USAGE), "{}", r.err);
    assert_eq!(r.out, "");
    assert_eq!(
        r.err,
        format!(
            "{}{NOTE}",
            j2s("repair", "the first positional", "the second positional")
        )
    );
}

#[test]
fn stdio_r8_transaction_dash_with_default_stdin_refused() {
    let r = row("R8");
    assert_eq!(r.code, Some(USAGE), "{}", r.err);
    assert_eq!(r.out, "");
    assert_eq!(r.err, j2t("the input (stdin, as none is named)"));
}

#[test]
fn stdio_r9_in_dash_and_transaction_dash_refused() {
    let r = row("R9");
    assert_eq!(r.code, Some(USAGE), "{}", r.err);
    assert_eq!(r.out, "");
    assert_eq!(r.err, j2t("--in"));
}

#[test]
fn stdio_r10_dash_and_transaction_dash_refused() {
    let r = row("R10");
    assert_eq!(r.code, Some(USAGE), "{}", r.err);
    assert_eq!(r.out, "");
    assert_eq!(r.err, j2t("the first positional"));
}

#[test]
fn stdio_r11_dash_places_counted_among_positionals() {
    let r = row("R11");
    assert_eq!(r.code, Some(USAGE), "{}", r.err);
    assert_eq!(r.out, "1\n");
}

#[test]
fn stdio_r12_remedy_single_dash_reads_stdin() {
    let r = row("R12");
    assert_eq!(r.code, Some(OK), "{}", r.err);
    assert_eq!(r.out, "1\n");
}

#[test]
fn stdio_r13_remedy_in_file_and_transaction_dash() {
    let r = row("R13");
    assert_eq!(r.code, Some(OK), "{}", r.err);
    assert!(r.err.contains("mt verify: OK"), "{}", r.err);
}

#[test]
fn stdio_r14_remedy_dash_and_transaction_file() {
    let r = row("R14");
    assert_eq!(r.code, Some(OK), "{}", r.err);
    assert!(r.err.contains("mt verify: OK"), "{}", r.err);
}

#[test]
fn stdio_r15_in_file_and_dash_still_two_inputs() {
    let r = row("R15");
    assert_eq!(
        r.out,
        "mt decode: REFUSED — §10.10, --in and `-` name two different inputs\n"
    );
}

#[test]
fn stdio_r16_in_file_before_j2() {
    let r = row("R16");
    assert_eq!(
        r.out,
        "mt decode: REFUSED — §10.10, --in and `-` name two different inputs\n"
    );
}

#[test]
fn stdio_r17_argv_strings_and_transaction_dash_run() {
    let r = row("R17");
    assert_eq!(r.out, "1\n");
}

#[test]
fn stdio_r18_transaction_unsupported_before_j2() {
    let r = row("R18");
    assert_eq!(
        r.out,
        "mt decode: REFUSED — §10.10, --transaction has no meaning for `decode`\n"
    );
}

#[test]
fn stdio_r19_repair_in_file_and_dash_dash_two_inputs() {
    let r = row("R19");
    assert_eq!(
        r.out,
        "mt repair: REFUSED — §10.10, --in and `-` name two different inputs\n"
    );
}

// ---- J3: the terminal hint (Linux: util-linux script(1)) ----

#[cfg(target_os = "linux")]
#[test]
fn stdio_r20_tty_hint_spec_row() {
    let r = row("R20");
    assert_eq!(r.out, "1\n", "{}", r.err);
}

#[cfg(target_os = "linux")]
#[test]
fn stdio_r21_tty_hint_decode() {
    let r = row("R21");
    assert_eq!(r.out, "1\n", "{}", r.err);
}

#[cfg(target_os = "linux")]
#[test]
fn stdio_r22_tty_hint_verify_in_dash() {
    let r = row("R22");
    assert_eq!(r.out, "1\n", "{}", r.err);
}

#[cfg(target_os = "linux")]
#[test]
fn stdio_r23_tty_hint_inspect() {
    let r = row("R23");
    assert_eq!(r.out, "1\n", "{}", r.err);
}

#[cfg(target_os = "linux")]
#[test]
fn stdio_r24_tty_hint_transaction_dash() {
    let r = row("R24");
    assert_eq!(r.out, "1\n", "{}", r.err);
}

#[cfg(target_os = "linux")]
#[test]
fn stdio_r24b_tty_no_strings_hint_with_in_file() {
    let r = row("R24b");
    assert_eq!(r.out, "0\n", "{}", r.err);
}

#[cfg(target_os = "linux")]
#[test]
fn stdio_r24c_tty_no_stdin_hint_decode_with_in_file() {
    let r = row("R24c");
    assert_eq!(r.out, "0\n", "{}", r.err);
}

#[cfg(target_os = "linux")]
#[test]
fn stdio_r24d_tty_no_strings_hint_with_argv_strings() {
    let r = row("R24d");
    assert_eq!(r.out, "0\n", "{}", r.err);
}

#[test]
fn stdio_r25_no_hint_off_a_terminal() {
    let r = row("R25");
    assert_eq!(r.out, "0\n", "{}", r.err);
}

#[cfg(target_os = "linux")]
#[test]
fn stdio_r26_typed_mt1_is_shown() {
    let r = row("R26");
    assert_eq!(r.out, "1\n", "{}", r.err);
}

#[cfg(target_os = "linux")]
#[test]
fn stdio_r27_dash_dash_refused_before_hint() {
    let r = row("R27");
    assert_eq!(r.out, "1\n", "{}", r.err);
}

#[cfg(target_os = "linux")]
#[test]
fn stdio_r28_encode_welcome_kept() {
    // Count each line independently. R28's combined grep also counts a
    // generic J3 hint in place of the required encode welcome.
    let cmd = cmd_of("R28");
    let (pty, _) = cmd.rsplit_once(" | grep ").unwrap();
    let r = run_cmd(pty);
    assert_eq!(
        r.out
            .lines()
            .filter(|l| l.starts_with("mt encode: reading a transaction from stdin."))
            .count(),
        1,
        "{}",
        r.err
    );
    assert!(!r.out.contains("end with Ctrl-D. (Or"));
}

#[cfg(target_os = "linux")]
#[test]
fn stdio_r29_repair_no_hint() {
    let r = row("R29");
    assert_eq!(r.out, "0\n", "{}", r.err);
}

// ---- J6: `--out -` ----

#[test]
fn stdio_r30_out_dash_is_stdout() {
    let (r, o) = (row("R30"), row("O30"));
    assert_eq!(o.code, Some(OK), "O30: {}", o.err);
    assert!(!o.out.is_empty() || !o.err.is_empty());
    assert_eq!(r.code, o.code, "{}", r.err);
    assert_eq!(r.out, o.out);
    assert_eq!(r.err, o.err);
    assert!(!r.out.contains("a file ./- exists"));
}

#[test]
fn stdio_r31_out_dash_world_readable_refused() {
    // the stderr line is `mt encode: REFUSED — §8.2h`; the row counts it.
    let r = row("R31");
    assert_eq!(r.code, Some(REFUSED), "{}", r.err);
    assert_eq!(r.out, "1\n");
}

#[test]
fn repair_out_dash_world_readable_refused() {
    // Use R33's public strings with R31's redirect instead of the pipe.
    let cmd = cmd_of("R33");
    let (setup, _) = cmd.split_once("set -o pipefail;").unwrap();
    let r = run_cmd(&format!(
        "{setup} umask 022; mt repair --out - < v0.txt > f; e=$?; test ! -s f && test ! -e ./- || exit 99; exit $e"
    ));
    assert_eq!(r.code, Some(REFUSED), "{}", r.err);
    assert!(r.err.contains("mt repair: REFUSED — §8.2h"));
    assert!(r.out.is_empty());
}

#[test]
fn stdio_r32_dot_slash_dash_is_a_file() {
    let r = row("R32");
    assert_eq!(r.code, Some(OK), "{}", r.err);
    assert_eq!(r.out, "a file ./- exists\n");
}

#[test]
fn stdio_r33_repair_out_dash_is_stdout() {
    let (r, o) = (row("R33"), row("O33"));
    assert_eq!(o.code, Some(OK), "O33: {}", o.err);
    assert!(!o.out.is_empty() || !o.err.is_empty());
    assert_eq!(r.code, o.code, "{}", r.err);
    assert_eq!(r.out, o.out);
    assert_eq!(r.err, o.err);
    assert!(!r.out.contains("a file ./- exists"));
}

#[test]
fn stdio_r34_encode_json_out_dash_refused() {
    let r = row("R34");
    assert_eq!(r.code, Some(USAGE), "{}", r.err);
    assert_eq!(r.out, "");
    assert!(
        r.err
            .starts_with("mt encode: REFUSED — §10.10, --json has no meaning for `encode`"),
        "{}",
        r.err
    );
}

#[cfg(target_os = "linux")]
#[test]
fn stdio_r35_out_dev_stdout_redirect_pin() {
    let r = row("R35");
    assert_eq!(r.code, Some(OK), "{}", r.err);
    assert_eq!(r.out, "0\n600\n6\n");
}

// ---- J8: the replace notice ----

#[test]
fn stdio_r40_replaced_line_spec_row() {
    let r = row("R40");
    assert_eq!(r.out, "1\n", "{}", r.err);
}

#[test]
fn stdio_r41_replaced_line_above_bearer_warning() {
    let r = row("R41");
    assert_eq!(
        r.out,
        format!("mt: replaced r.txt\n{BEARER}\n6\n"),
        "{}",
        r.err
    );
}

#[test]
fn stdio_r42_no_replaced_line_for_a_new_file() {
    let r = row("R42");
    assert_eq!(r.out, "0\n", "{}", r.err);
}

#[test]
fn stdio_r43_replaced_path_single_quoted() {
    let r = row("R43");
    assert_eq!(r.out, "mt: replaced 'a b.txt'\n", "{}", r.err);
}

#[test]
fn stdio_r44_replaced_leading_dash_gets_dot_slash() {
    let r = row("R44");
    assert_eq!(r.out, "mt: replaced ./-r.txt\n", "{}", r.err);
}

#[test]
fn stdio_r45_replaced_unprintable_path_named_by_flag() {
    let r = row("R45");
    assert_eq!(r.out, "mt: replaced the --out file\n", "{}", r.err);
}

#[test]
fn stdio_r46_replaced_symlink_named_as_given() {
    let r = row("R46");
    assert_eq!(
        r.out, "mt: replaced l.txt\nl.txt is still a link\n",
        "{}",
        r.err
    );
}

#[test]
fn stdio_r47_replaced_dense_path_named_by_position() {
    let r = row("R47");
    assert_eq!(
        r.out, "mt: replaced the --out value (argument 6, 40 characters)\n",
        "{}",
        r.err
    );
}

#[test]
fn stdio_r48_repair_replaced_line() {
    let r = row("R48");
    assert_eq!(
        r.out,
        format!("mt: replaced r.txt\n{BEARER}\n{NOTE}"),
        "{}",
        r.err
    );
}

#[test]
fn stdio_r49_no_replaced_line_on_a_failed_write() {
    let r = row("R49");
    assert_eq!(
        r.out, "mt: cannot write the output: the --out file: Is a directory (os error 21)\n",
        "{}",
        r.err
    );
}

#[cfg(target_os = "linux")]
#[test]
fn stdio_r51_replaced_line_for_a_regular_file_under_dev_shm() {
    let r = row("R51");
    assert_eq!(r.out, "1\n", "{}", r.err);
}

#[test]
fn stdio_r52_in_equals_out_still_refused() {
    let r = row("R52");
    assert_eq!(
        r.out, "mt encode: REFUSED — §8.2i, the --out file is the same file as the --in file\n1\n",
        "{}",
        r.err
    );
}

#[cfg(target_os = "linux")]
#[test]
fn stdio_r53_out_dev_stdin_still_refused() {
    let r = row("R53");
    assert_eq!(
        r.out, "mt encode: REFUSED — §8.2i, the --out file is the same file as standard input\n",
        "{}",
        r.err
    );
}

#[test]
fn stdio_r54_stdout_same_as_stdin_still_refused() {
    let r = row("R54");
    assert_eq!(
        r.out, "mt decode: REFUSED — §8.2i, standard output is the same file as standard input\n",
        "{}",
        r.err
    );
}

#[test]
fn stdio_q55_encode_in_dash_out_equals_stdin_replaced() {
    let r = row("Q55");
    assert_eq!(r.code, Some(OK), "{}", r.err);
    assert_eq!(r.out, "1\nmt1p\n");
}

#[test]
fn stdio_q56_encode_out_equals_stdin_replaced() {
    let r = row("Q56");
    assert_eq!(r.code, Some(OK), "{}", r.err);
    assert_eq!(r.out, "1\nmt1p\n");
}

#[test]
fn stdio_q57_repair_out_equals_stdin_still_refused() {
    let r = row("Q57");
    assert_eq!(r.code, Some(REFUSED), "{}", r.err);
    assert_eq!(
        r.out,
        "mt repair: REFUSED — §8.2i, the --out file is the same file as standard input\nunchanged\n"
    );
}

#[test]
fn stdio_q58_repair_dash_out_equals_stdin_still_refused() {
    let r = row("Q58");
    assert_eq!(r.code, Some(REFUSED), "{}", r.err);
    assert_eq!(
        r.out,
        "mt repair: REFUSED — §8.2i, the --out file is the same file as standard input\nunchanged\n"
    );
}

#[test]
fn stdio_q59_repair_in_dash_out_equals_stdin_still_refused() {
    let r = row("Q59");
    assert_eq!(r.code, Some(REFUSED), "{}", r.err);
    assert_eq!(
        r.out,
        "mt repair: REFUSED — §8.2i, the --out file is the same file as standard input\nunchanged\n"
    );
}

// ---- J9: an unreadable file is named by its flag ----

#[test]
fn stdio_r60_cannot_read_spec_row() {
    let r = row("R60");
    assert_eq!(r.out, "0\n", "{}", r.err);
}

#[test]
fn stdio_r61_decode_cannot_read_the_in_file() {
    let r = row("R61");
    assert_eq!(r.code, Some(IO), "{}", r.err);
    assert_eq!(r.out, "");
    assert_eq!(
        r.err,
        "mt decode: REFUSED — §1.1e, cannot read the --in file\n\n  The file could not be opened: No such file or directory (os error\n  2).\n"
    );
}

#[test]
fn stdio_r62_encode_cannot_read_the_in_file() {
    let r = row("R62");
    assert_eq!(r.code, Some(IO), "{}", r.err);
    assert_eq!(
        r.err,
        "mt encode: REFUSED — §8.2e, cannot read the --in file\n\n  The file could not be opened: No such file or directory (os error\n  2).\n"
    );
}

#[test]
fn stdio_r63_verify_cannot_read_the_transaction_file() {
    let r = row("R63");
    assert_eq!(r.code, Some(IO), "{}", r.err);
    // The strings' own file is readable by others here, which is said first.
    assert!(
        r.err.ends_with(
            "mt verify: REFUSED — §1.1, cannot read the --transaction file\n\n  No such file or directory (os error 2)\n"
        ),
        "{}",
        r.err
    );
}

#[test]
fn stdio_r64_verify_inspect_repair_cannot_read_the_in_file() {
    let r = row("R64");
    assert_eq!(
        r.out,
        "mt verify: REFUSED — §1.1e, cannot read the --in file\nmt inspect: REFUSED — §1.1e, cannot read the --in file\nmt repair: REFUSED — §1.1e, cannot read the --in file\n",
        "{}",
        r.err
    );
}

#[test]
fn stdio_r65_dense_in_named_by_flag() {
    let r = row("R65");
    assert_eq!(r.out, "1\n0\n", "{}", r.err);
}

#[test]
fn stdio_r66_dot_slash_dash_cannot_read_the_in_file() {
    let r = row("R66");
    assert_eq!(
        r.out, "mt decode: REFUSED — §1.1e, cannot read the --in file\n",
        "{}",
        r.err
    );
}
