//! What `--json-out <PATH>` names: a symbolic link is refused, so the file behind
//! it is never replaced by one that holds a secret; and `/dev/stdout` of a run
//! whose stdout is closed is an error, not a lost document.
//! Published test phrases only.
#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Command, Stdio};

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const PARTIAL: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon";
const LEGAL: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const DIGITS: &str = "000000000000000000000000000000000000000000000003";

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str], env: &[(String, String)], redirect: &str) -> Out {
    let out = Command::new("sh")
        .arg("-c")
        .arg(format!("exec \"$0\" \"$@\" {redirect}"))
        .arg(assert_cmd::cargo::cargo_bin("mnemonic"))
        .args(args)
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    Out {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8(out.stdout).unwrap(),
        stderr: String::from_utf8(out.stderr).unwrap(),
    }
}

/// Every verb with `--json-out`, up to the path, with its environment.
#[allow(clippy::type_complexity)]
fn verbs() -> Vec<(Vec<&'static str>, Vec<(String, String)>)> {
    let env = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
        let own = pairs.iter();
        own.map(|(k, v)| (k.to_string(), v.to_string())).collect()
    };
    let slip39 = [
        "slip39",
        "split",
        "--from",
        "phrase=@env:S",
        "--group-threshold",
        "1",
        "--group",
        "2,2",
    ];
    let split = run(&slip39, &env(&[("S", PHRASE)]), "");
    assert_eq!(split.code, 0, "{}", split.stderr);
    let shares: Vec<&str> = split.stdout.lines().collect();
    let combine = ["combine", "--share"];
    vec![
        (
            vec!["seedqr", "encode", "--from", "phrase=@env:S"],
            env(&[("S", PHRASE)]),
        ),
        (
            vec!["seedqr", "decode", "--from", "seedqr=@env:S"],
            env(&[("S", DIGITS)]),
        ),
        (
            vec!["final-word", "--from", "phrase=@env:S"],
            env(&[("S", PARTIAL)]),
        ),
        (
            vec![
                "electrum-decrypt",
                "--ciphertext",
                "ABEiM0RVZneImaq7zN3u/zY0181f7qAY/NWiVQFLdHE=",
                "--decrypt-password",
                "@env:S",
            ],
            env(&[("S", "test-password")]),
        ),
        (
            [
                &["seed-xor"],
                &combine[..],
                &["phrase=@env:S", "--share", "phrase=@env:T"],
                &["--shares", "2"],
            ]
            .concat(),
            env(&[("S", PHRASE), ("T", LEGAL)]),
        ),
        (
            [&["slip39"], &combine[..], &["@env:S", "--share", "@env:T"]].concat(),
            env(&[("S", shares[0]), ("T", shares[1])]),
        ),
        (
            vec![
                "seed-xor",
                "split",
                "--from",
                "phrase=@env:S",
                "--shares",
                "2",
            ],
            env(&[("S", PHRASE)]),
        ),
        (slip39.to_vec(), env(&[("S", PHRASE)])),
    ]
}

#[test]
fn a_link_is_refused_and_the_file_behind_it_stays() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real.json");
    let live = dir.path().join("live.json");
    let dangling = dir.path().join("dangling.json");
    let absent = dir.path().join("absent.json");
    std::fs::write(&real, "old").unwrap();
    std::os::unix::fs::symlink(&real, &live).unwrap();
    std::os::unix::fs::symlink(&absent, &dangling).unwrap();
    for (verb, env) in verbs() {
        for link in [&live, &dangling] {
            let args = [&verb[..], &["--json-out", link.to_str().unwrap()]].concat();
            let o = run(&args, &env, "");
            assert_eq!(o.code, 32, "{verb:?}: {}", o.stderr);
            assert!(
                o.stderr.contains("is a symbolic link; "),
                "{verb:?}: {}",
                o.stderr
            );
            assert!(link.is_symlink(), "{verb:?}");
        }
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "old", "{verb:?}");
        assert!(!absent.exists(), "{verb:?}");
        // The file itself is written, or refused as an existing one, as before.
        let new = dir.path().join("new.json");
        let args = [&verb[..], &["--json-out", new.to_str().unwrap()]].concat();
        let o = run(&args, &env, "");
        assert_eq!(o.code, 0, "{verb:?}: {}", o.stderr);
        assert!(std::fs::read_to_string(&new)
            .unwrap()
            .contains("\"schema_version\""));
        std::fs::remove_file(&new).unwrap();
    }
}

/// `/dev/stdout` is itself a link; it stays open for the verbs that write into it.
#[test]
fn a_closed_stdout_loses_no_document() {
    for (verb, env) in verbs().iter().filter(|(v, _)| v[1] != "split") {
        for path in ["/dev/stdout", "/dev/fd/1", "/proc/self/fd/1"] {
            let args = [&verb[..], &["--json-out", path]].concat();
            let o = run(&args, env, ">&-");
            assert_eq!(o.code, 32, "{verb:?} {path}: {}", o.stderr);
            assert!(
                o.stderr.contains("Bad file descriptor"),
                "{verb:?} {path}: {}",
                o.stderr
            );
            assert!(Path::new("/dev/null").exists());
            let o = run(&args, env, "");
            assert_eq!(o.code, 0, "{verb:?} {path}: {}", o.stderr);
            assert!(o.stdout.contains("\"schema_version\""), "{}", o.stdout);
        }
    }
}
