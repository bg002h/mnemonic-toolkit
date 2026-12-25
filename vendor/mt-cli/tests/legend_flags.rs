//! The legend flags `--from`, `--to` and `--to-label` are one line each.

use assert_cmd::Command;

/// mt-legend-label-newline: a line break or another control character in a
/// legend flag is refused (64) before any input is read, so no second legend
/// line can be forged.
#[test]
fn mt_legend_label_newline() {
    for flag in ["--from", "--to", "--to-label"] {
        for bad in [
            "a\nTO b",
            "a\rb",
            "a\tb",
            "a\u{1b}[2Kb",
            "a\u{85}b",
            "a\u{2028}b",
            "a\u{2029}b",
        ] {
            let out = Command::cargo_bin("mt")
                .unwrap()
                .args(["encode", "--in", "/nonexistent", flag, bad])
                .output()
                .unwrap();
            let err = String::from_utf8_lossy(&out.stderr);
            let want = format!(
                "REFUSED — §10.10, {flag} must be one line; it holds a line break or another \
                 control character."
            );
            assert_eq!(out.status.code(), Some(64), "{flag} {bad:?}: {err}");
            assert!(err.contains(&want), "{flag} {bad:?}: {err}");
            assert!(out.stdout.is_empty());
        }
    }
}

/// mt-stdio-j9-out-paths: the `--out` write failure, the same-file refusal and
/// the file-mode warning name a file by its flag, never by its path (§6j J9).
#[test]
#[cfg(unix)]
fn mt_stdio_j9_out_paths() {
    use std::os::unix::fs::PermissionsExt;
    let corpus: serde_json::Value = serde_json::from_str(mt_codec::VECTORS_V1_JSON).unwrap();
    let hex = corpus["vectors"][0]["raw_hex"]
        .as_str()
        .unwrap()
        .to_string();
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("SECRETNAME-in");
    std::fs::write(&input, &hex).unwrap();
    std::fs::set_permissions(&input, std::fs::Permissions::from_mode(0o644)).unwrap();
    let run = |out: &std::path::Path| {
        let o = Command::cargo_bin("mt")
            .unwrap()
            .args(["encode", "--offline", "--in"])
            .arg(&input)
            .arg("--out")
            .arg(out)
            .output()
            .unwrap();
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    };
    let (code, err) = run(&dir.path().join("SECRETNAME-no-dir/out"));
    assert_eq!(code, Some(32), "{err}");
    assert!(err.contains("the --in file is mode 0644"), "{err}");
    assert!(err.contains("the --out file: "), "{err}");
    assert!(err.contains("Nothing was written."), "{err}");
    assert!(!err.contains("SECRETNAME"), "{err}");
    let (code, err) = run(&input);
    assert_eq!(code, Some(8), "{err}");
    assert!(
        err.contains("the --out file is the same file as the --in file"),
        "{err}"
    );
    assert!(!err.contains("SECRETNAME"), "{err}");
}
