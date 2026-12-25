//! Review r1 of the echo/stdin fix (toolkit PR 230): a secret typed into a
//! card field is never echoed by an HRP error on any verb or spelling, and a
//! path flag naming stdin counts as a stdin reader.

use assert_cmd::Command;

const PHRASE: &str = "abandon abandon abandon abandon abandon abandon abandon \
                      abandon abandon abandon abandon about";

fn run(args: &[&str], stdin: Option<&str>) -> (i32, String, String) {
    let mut cmd = Command::cargo_bin("mnemonic").unwrap();
    cmd.arg("--allow-argv-secret").args(args);
    if let Some(s) = stdin {
        cmd.write_stdin(s.to_string());
    }
    let o = cmd.output().unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

/// Hex entropy with a `1` in it: its prefix (`3a`) reaches the HRP gate, as
/// a phrase (no `1`, spaces) mostly does not.
const HEX: &str = "3a1c9e5b7d2f40816c9ab3e4f5d60718";

fn assert_withheld(label: &str, needle: &str, (code, out, err): (i32, String, String)) {
    assert_ne!(code, 0, "{label}: {err}");
    for s in [&out, &err] {
        assert!(!s.contains(needle), "{label} echoed the secret: {s}");
    }
    assert!(
        ["withheld", "not shown"]
            .iter()
            .any(|w| out.contains(w) || err.contains(w)),
        "{label} did not reach the HRP diagnostic: {err}"
    );
}

/// I1 (review r1) and M2 (final review): a secret typed into a card field
/// reaches the HRP diagnostic and is withheld, on argv and stdin, for the
/// mk1 and ms1 slots, `inspect`, `convert` and a positional.
#[test]
fn a_secret_in_a_card_field_is_not_echoed() {
    // A phrase reaches the mk1 decoder's InvalidHrp (the whole input) and the
    // positional UnknownHrp.
    assert_withheld(
        "repair --mk1 phrase",
        "aband",
        run(&["repair", "--mk1", PHRASE], None),
    );
    assert_withheld(
        "inspect --mk1 - phrase",
        "aband",
        run(&["inspect", "--mk1", "-"], Some(PHRASE)),
    );
    assert_withheld(
        "convert --from mk1=phrase",
        "aband",
        run(
            &[
                "convert",
                "--from",
                &format!("mk1={PHRASE}"),
                "--to",
                "xpub",
            ],
            None,
        ),
    );
    assert_withheld(
        "repair positional phrase",
        "aband",
        run(&["repair", PHRASE], None),
    );
    // Hex with a `1` reaches the flag gate and repair's HrpMismatch.
    for (label, args, stdin) in [
        (
            "repair --ms1 - hex",
            vec!["repair", "--ms1", "-"],
            Some(HEX),
        ),
        (
            "repair --mk1 - hex",
            vec!["repair", "--mk1", "-"],
            Some(HEX),
        ),
        (
            "inspect --mk1 - hex",
            vec!["inspect", "--mk1", "-"],
            Some(HEX),
        ),
        ("repair --ms1 hex", vec!["repair", "--ms1", HEX], None),
        ("repair positional hex", vec!["repair", HEX], None),
    ] {
        assert_withheld(label, "3a1c", run(&args, stdin));
    }
}

/// M2 (final review): verify-bundle's decode rows render the friendly
/// message, which withholds a secret found in a card slot of the bundle.
#[test]
fn verify_bundle_decode_rows_withhold_a_secret() {
    let seed = "@0.phrase=abandon abandon abandon abandon abandon abandon abandon \
                abandon abandon abandon abandon about";
    for multi in [false, true] {
        let mut common = vec![
            "--network",
            "mainnet",
            "--scheme",
            if multi { "wsh-sortedmulti" } else { "bip84" },
            "--slot",
            seed,
        ];
        if multi {
            common.extend(["--threshold","2","--slot","@1.phrase=legal winner thank year wave sausage worth useful legal winner thank yellow"]);
        }
        let mut make = vec!["bundle"];
        make.extend_from_slice(&common);
        make.extend(["--account", "0", "--json", "--no-engraving-card"]);
        let clean = run(&make, None);
        assert_eq!(clean.0, if multi { 4 } else { 0 }, "{}", clean.2);
        for field in ["mk1", "ms1", "md1"] {
            let mut v: serde_json::Value = serde_json::from_str(&clean.1).unwrap();
            let mut first = &mut v[field];
            while first.is_array() {
                first = &mut first[0];
            }
            assert!(first.is_string(), "{field}");
            let mut damaged = first.as_str().unwrap().to_string();
            if field == "mk1" {
                damaged = HEX.into();
            } else {
                let last = damaged.pop().unwrap();
                damaged.push(if last == 'q' { 'p' } else { 'q' });
            }
            *first = serde_json::json!(damaged);
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("b.json");
            std::fs::write(&path, serde_json::to_string(&v).unwrap()).unwrap();
            for json in [false, true] {
                let mut args = vec!["--no-auto-repair", "verify-bundle"];
                args.extend_from_slice(&common);
                args.extend(["--bundle-json", path.to_str().unwrap()]);
                if json {
                    args.push("--json");
                }
                let (code, out, err) = run(&args, None);
                let shown = format!("{out}{err}");
                assert_ne!(code, 0);
                assert!(
                    shown.contains(&format!("{field}_decode")),
                    "{field} {multi} {json}: {shown}"
                );
                assert!(!shown.contains(&damaged));
                if field == "ms1" || (field == "mk1" && !multi) {
                    assert!(shown.contains("withheld"), "{shown}");
                }
                if field == "md1" {
                    assert!(shown.contains("checksum"), "{shown}");
                }
            }
        }
    }
}

/// M3: `--passphrase-candidates-file /dev/stdin` with `--phrase-stdin` is two
/// stdin readers.
#[test]
fn candidates_file_on_stdin_is_a_second_reader() {
    for path in ["/dev/stdin", "/dev/fd/0"] {
        let (code, _, err) = run(
            &[
                "xpub-search",
                "passphrase-of-xpub",
                "--phrase-stdin",
                "--passphrase-candidates-file",
                path,
                "--target-xpub",
                "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8",
            ],
            Some(PHRASE),
        );
        assert_eq!(code, 64, "{path}: {err}");
        assert!(
            err.contains("--passphrase-candidates-file /dev/stdin") && err.contains("stdin"),
            "{path}: {err}"
        );
    }
}

/// M3: import-wallet counts a token, blob or Round-1 path that names stdin.
#[test]
fn import_wallet_path_flags_on_stdin_are_counted() {
    for (a, b) in [
        ("--bsms-encryption-token", "--blob"),
        ("--bsms-encryption-token", "--bsms-round1"),
        ("--blob", "--bsms-round1"),
    ] {
        let (code, _, err) = run(
            &[
                "import-wallet",
                "--format",
                "bsms",
                a,
                "/dev/stdin",
                b,
                "/dev/fd/0",
            ],
            Some("00\n"),
        );
        assert_ne!(code, 0, "{a} {b}: {err}");
        assert!(
            err.contains("only one input can come from stdin"),
            "{a} {b}: {err}"
        );
    }
}

/// I1 (final review): `restore --cosigner` withholds a value with no `=`
/// (a seed card or phrase pasted into the cosigner field).
#[test]
fn restore_cosigner_withholds_a_bare_value() {
    let seed = format!("@0.phrase={PHRASE}");
    let (code, out, err) = run(
        &[
            "bundle",
            "--network",
            "mainnet",
            "--scheme",
            "bip84",
            "--slot",
            &seed,
            "--account",
            "0",
            "--json",
            "--no-engraving-card",
        ],
        None,
    );
    assert_eq!(code, 0, "{err}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let mut base: Vec<String> = vec![
        "restore".into(),
        "--from".into(),
        format!("phrase={PHRASE}"),
    ];
    for m in v["md1"].as_array().unwrap() {
        base.push("--md1".into());
        base.push(m.as_str().unwrap().into());
    }
    for (value, needle) in [
        (
            "ms10entrsqplh7lml0alh7lml0alh7lml0als5cclar2zmksh6",
            "ms10entrs",
        ),
        ("@1legal winner thank year wave sausage", "legal"),
    ] {
        let mut a: Vec<&str> = base.iter().map(String::as_str).collect();
        a.extend(["--cosigner", value]);
        let (code, out, err) = run(&a, None);
        assert_ne!(code, 0, "{err}");
        assert!(err.contains("input withheld"), "{err}");
        assert!(!err.contains(needle) && !out.contains(needle), "{err}");
    }
}

/// M3 (final review): bundle counts a stdin slot against a path flag that
/// names stdin; verify-bundle counts `--from <source>=-` likewise.
#[test]
fn bundle_and_verify_bundle_count_every_stdin_reader() {
    for path_flag in ["--descriptor-file", "--import-json"] {
        let (code, _, err) = run(
            &[
                "bundle",
                "--network",
                "mainnet",
                path_flag,
                "/dev/stdin",
                "--slot",
                "@0.phrase=-",
            ],
            Some(PHRASE),
        );
        assert_ne!(code, 0, "{path_flag}: {err}");
        assert!(
            err.contains("only one input can come from stdin"),
            "{path_flag}: {err}"
        );
    }
    let (code, _, err) = run(
        &[
            "verify-bundle",
            "--network",
            "mainnet",
            "--from",
            "phrase=-",
            "--bundle-json",
            "/dev/stdin",
        ],
        Some(PHRASE),
    );
    assert_ne!(code, 0, "{err}");
    assert!(
        err.contains("--from <source>=-") && err.contains("only one input"),
        "{err}"
    );
}

#[test]
fn secret_value_shaped_like_an_option_is_withheld() {
    let (rc, _, err) = run(&["convert", "--passphrase", "--correct-horse"], None);
    assert_eq!(rc, 64);
    assert!(!err.contains("correct-horse"), "{err}");
}
#[test]
fn public_card_flags_do_not_claim_to_take_a_seed() {
    for verb in ["repair", "inspect"] {
        for flag in ["--md1", "--mk1"] {
            let (_, _, err) = run(
                &[
                    verb,
                    flag,
                    "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f",
                ],
                None,
            );
            assert!(err.contains("not taken as ms1"), "{err}");
        }
    }
}
#[test]
fn unknown_prefix_never_promises_a_missing_recipe() {
    let (_, _, err) = run(&["repair", "--mk1", "unknown1xxxx"], None);
    assert!(!err.contains("recipe below"), "{err}");
}
#[test]
fn bare_ms1_source_names_its_own_channel() {
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["convert", "--from", "ms1", "--to", "phrase", "-"])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("--from ms1=-"), "{err}");
}
#[test]
fn environment_only_remedy_leaves_stdin_free() {
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "import-wallet",
            "--slot",
            "@0.phrase=X",
            "--decrypt-password",
            "Y",
        ])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        !err.contains("stdin is needed elsewhere") && err.contains("--decrypt-password -"),
        "{err}"
    );
}
#[test]
fn malformed_reference_fields_are_not_echoed() {
    for flag in ["--expect-fingerprint", "--expect-xpub"] {
        let (rc, _, err) = run(
            &[
                "restore",
                "--scheme",
                "bip84",
                "--network",
                "mainnet",
                "--from",
                "phrase=-",
                flag,
                "PRIVATE_MARKER",
            ],
            Some(PHRASE),
        );
        assert_ne!(rc, 0);
        assert!(
            !err.contains("PRIVATE_MARKER") && err.contains(flag),
            "{err}"
        );
    }
}

#[test]
fn input_read_errors_name_flag_without_path() {
    for args in [
        &[
            "verify-bundle",
            "--network",
            "mainnet",
            "--bundle-json",
            "PRIVATE_MARKER",
        ][..],
        &[
            "electrum-decrypt",
            "--ciphertext",
            "-",
            "--decrypt-password-file",
            "PRIVATE_MARKER",
        ],
        &[
            "import-wallet",
            "--blob",
            "-",
            "--format",
            "bsms",
            "--bsms-round1",
            "PRIVATE_MARKER",
        ],
    ] {
        let (rc, _, err) = run(args, Some(""));
        assert_ne!(rc, 0);
        assert!(
            err.contains(args[args.len() - 2]) && !err.contains("PRIVATE_MARKER"),
            "{err}"
        );
    }
}
