//! `design/FIX_stdio_contract.run-rows.sh`, the hand runner of the stdio rows,
//! and the copy of its rows file.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

fn repo(path: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

/// A directory `dir/name` holding an `mt` that prints `says`.
fn fake_mt(dir: &Path, name: &str, says: &str) -> std::path::PathBuf {
    let bin = dir.join(name);
    std::fs::create_dir(&bin).unwrap();
    let mt = bin.join("mt");
    std::fs::write(&mt, format!("#!/bin/sh\necho {says}\n")).unwrap();
    std::fs::set_permissions(&mt, std::fs::Permissions::from_mode(0o755)).unwrap();
    bin
}

/// Run the runner over the one row `mt`, with another `mt` installed on PATH,
/// naming the build's directory `bindir`. Returns the exit code and report.
fn run_rows(bindir: &str, bash_env: Option<&str>) -> (Option<i32>, String) {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fake_mt(d, "build", "BUILD");
    let installed = fake_mt(d, "installed", "INSTALLED");
    std::fs::write(d.join("rows.tsv"), "R1\tmt\n").unwrap();
    let mut bash = Command::new("bash");
    bash.arg(repo("design/FIX_stdio_contract.run-rows.sh"))
        .args(["rows.tsv", bindir, "out"])
        .current_dir(d)
        .env(
            "PATH",
            format!("{}:{}", installed.display(), std::env::var("PATH").unwrap()),
        )
        .env("ROWTMP", d.join("tmp"))
        .env_remove("BASH_ENV");
    if let Some(script) = bash_env {
        let f = d.join("bash-env");
        std::fs::write(&f, script).unwrap();
        bash.env("BASH_ENV", f);
    }
    let code = bash.output().unwrap().status.code();
    let out = std::fs::read_to_string(d.join("out")).unwrap_or_default();
    (code, out)
}

fn assert_the_build_ran(case: &str, (code, out): (Option<i32>, String)) {
    assert_eq!(code, Some(0), "{case}: {out}");
    assert!(out.contains("--- stdout\nBUILD\n"), "{case}: {out}");
}

/// stdio-runner-relative-bindir: a relative BIN_DIR runs the build, and one
/// that names no directory, or a directory without `mt`, stops the runner.
#[test]
fn stdio_runner_relative_bindir() {
    assert_the_build_ran("relative", run_rows("build", None));
    for bad in ["no-such-dir", "", "."] {
        let (code, out) = run_rows(bad, None);
        assert_eq!(code, Some(2), "{bad:?}: {out}");
        assert_eq!(out, "", "{bad:?}");
    }
}

/// A relative BIN_DIR is read from the caller's directory, not from `CDPATH`.
#[test]
fn stdio_runner_ignores_cdpath() {
    let other = tempfile::tempdir().unwrap();
    fake_mt(other.path(), "build", "OTHER");
    let cdpath = format!("export CDPATH={}\n", other.path().display());
    assert_the_build_ran("CDPATH", run_rows("build", Some(&cdpath)));
}

/// stdio-runner-bash-env-preamble: a caller's BASH_ENV cannot put anything
/// between a row and the build.
#[test]
fn stdio_runner_bash_env_preamble() {
    for (case, script) in [
        (
            "locked function",
            "mt() { echo SHADOW; }\nexport -f mt\nreadonly -f mt\n",
        ),
        (
            "env alias",
            "shopt -s expand_aliases\nalias env='echo SHADOW;:'\n",
        ),
    ] {
        assert_the_build_ran(case, run_rows("build", Some(script)));
    }
}

/// mt-test-stdio-rows-copy-drift: the rows the tests run are the design's.
#[test]
fn mt_test_stdio_rows_copy_drift() {
    let design = std::fs::read_to_string(repo("design/FIX_stdio_contract.rows.tsv")).unwrap();
    assert!(
        design == include_str!("fixtures/stdio_contract.rows.tsv"),
        "tests/fixtures/stdio_contract.rows.tsv differs from design/FIX_stdio_contract.rows.tsv"
    );
}
