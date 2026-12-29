//! `@fd:N`: a secret on an open file descriptor, on every input that takes
//! `@env:VAR` (`src/fd_ref.rs`).

/// Every place in the sources that treats `@env:VAR` specially asks
/// `env_sentinel::is_private_ref`, so that `@fd:N` cannot be forgotten there.
#[test]
fn no_source_file_looks_for_the_variable_form_alone() {
    // These four treat the two forms apart, each in a line of its own.
    let knows = [
        "address_of_seed.rs",
        "argv_guard.rs",
        "env_sentinel.rs",
        "passphrase_input.rs",
    ];
    let mut dirs = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    let mut found = Vec::new();
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                dirs.push(path);
            } else if name.ends_with(".rs") && !knows.contains(&name.as_str()) {
                let text = std::fs::read_to_string(&path).unwrap();
                if ["starts_with(\"@env:", "strip_prefix(\"@env:"]
                    .iter()
                    .any(|look| text.contains(look))
                {
                    found.push(path);
                }
            }
        }
    }
    assert!(found.is_empty(), "ask is_private_ref instead: {found:?}");
}

#[cfg(not(unix))]
#[test]
fn a_descriptor_is_refused_where_there_are_none() {
    let mut c = assert_cmd::Command::cargo_bin("mnemonic").unwrap();
    let out = c.args(["inspect", "--ms1", "@fd:3"]).output().unwrap();
    assert_eq!(out.status.code(), Some(64));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("@fd:3 works on Linux, macOS and other Unix systems only"));
}

#[cfg(unix)]
mod unix {
    use std::io::Write;
    use std::process::{Command, Stdio};

    const SEED: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    const SEED_11: &str =
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon";
    const SEED_B: &str =
        "letter advice cage absurd amount doctor acoustic avoid letter advice cage above";
    const ENTROPY: &str = "00000000000000000000000000000000";
    const MS1: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
    const SEEDQR: &str = "000000000000000000000000000000000000000000000003";
    const WIF: &str = "KyZpNDKnfs94vbrwhJneDi77V6jF64PWPF8x5cdJb8ifgg2DUc9d";
    const NSEC: &str = "0000000000000000000000000000000000000000000000000000000000000001";
    const SHARES: [&str; 2] = [
        "ms127776qw8m0z2uqfrdpxhc2q7v88ys6l25qum46xfaug68t2",
        "ms127776p47az8mrqts9hf0dmqyj77w32nmlqxsl6m0f3zgdar",
    ];
    /// BIP-84 account-0 xpub of SEED.
    const XPUB: &str = "xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V";
    /// BIP-84 account-0 xpub of SEED + "TREZOR".
    const XPUB_PW: &str = "xpub6Crgkie5Rb7wDabkf4Uf6A2qnuERMA3p2QrnmHNQDrsXTaGvz9zugU38Apne8WqrcbSjdLwbhtfHrzWjNCJPVAkkNoQhMfzhBm8rKMA8KxH";
    const ADDRESS: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";

    struct Run {
        code: Option<i32>,
        out: String,
        err: String,
    }

    /// Run `mnemonic <args>` as `sh` starts it with `redirect`, `stdin` on
    /// stdin and `env` set. `$D` is a directory with one file for each of
    /// `files`, named 0, 1, ...
    fn sh(redirect: &str, args: &[String], stdin: &[u8], files: &[&[u8]], env: &[&str]) -> Run {
        let dir = tempfile::tempdir().unwrap();
        for (i, bytes) in files.iter().enumerate() {
            std::fs::write(dir.path().join(i.to_string()), bytes).unwrap();
        }
        let mut c = Command::new("/bin/sh");
        c.arg("-c").arg(format!("exec \"$0\" \"$@\" {redirect}"));
        c.arg(assert_cmd::cargo::cargo_bin("mnemonic")).args(args);
        c.env("D", dir.path());
        for (i, value) in env.iter().enumerate() {
            c.env(format!("S{i}"), value);
        }
        c.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = c.stderr(Stdio::piped()).spawn().unwrap();
        let _ = child.stdin.take().unwrap().write_all(stdin);
        let o = child.wait_with_output().unwrap();
        Run {
            code: o.status.code(),
            out: String::from_utf8_lossy(&o.stdout).into_owned(),
            err: String::from_utf8_lossy(&o.stderr).into_owned(),
        }
    }

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    /// `line` with every `{n}` as `@env:S<n>` and as `@fd:<n+3>`, the values
    /// from `secrets`.
    fn both_ways(line: &str, secrets: &[&str]) -> (Run, Run) {
        let mut by_env = line.to_string();
        let mut by_fd = line.to_string();
        let mut redirect = String::new();
        let mut files = Vec::new();
        for (i, secret) in secrets.iter().enumerate() {
            by_env = by_env.replace(&format!("{{{i}}}"), &format!("@env:S{i}"));
            by_fd = by_fd.replace(&format!("{{{i}}}"), &format!("@fd:{}", i + 3));
            redirect.push_str(&format!(" {}<\"$D/{i}\"", i + 3));
            files.push([secret.as_bytes(), b"\n"].concat());
        }
        let files: Vec<&[u8]> = files.iter().map(Vec::as_slice).collect();
        (
            sh("", &words(&by_env), b"", &[], secrets),
            sh(&redirect, &words(&by_fd), b"", &files, &[]),
        )
    }

    /// Most commands. Others are in the tests below; `verify-nonce`, which needs
    /// a PSBT, has none here.
    #[test]
    fn it_gives_what_the_variable_gives() {
        let rows: &[(&str, &[&str])] = &[
            ("addresses --address-type p2wpkh --count 1 --from phrase={0} --passphrase {1}", &[SEED, "TREZOR"]),
            ("bundle --network mainnet --scheme bip84 --slot @0.phrase={0} --passphrase {1}", &[SEED, "TREZOR"]),
            ("bundle --network mainnet --scheme wsh-multi --threshold 2 --slot @0.entropy={0} --slot @1.phrase={1}", &[ENTROPY, SEED_B]),
            ("convert --from phrase={0} --to xpub --scheme bip84 --passphrase {1}", &[SEED, "TREZOR"]),
            ("convert --from wif={0} --to bip38 --bip38-passphrase {1}", &[WIF, "TREZOR"]),
            ("derive-child --from phrase={0} --application bip39 --length 12 --index 0 --passphrase {1}", &[SEED, "TREZOR"]),
            ("electrum-decrypt --ciphertext ABEiM0RVZneImaq7zN3u/zY0181f7qAY/NWiVQFLdHE= --decrypt-password {0}", &["test-password"]),
            ("final-word --from phrase={0}", &[SEED_11]),
            ("inspect --ms1 {0}", &[MS1]),
            ("ms-shares combine --to phrase --share {0} --share {1}", &SHARES),
            ("nostr --secret {0}", &[NSEC]),
            ("repair --ms1 {0}", &[MS1]),
            ("restore --from ms1={0} --scheme bip84 --passphrase {1}", &[MS1, "TREZOR"]),
            ("seed-xor split --from phrase={0} --shares 2 --deterministic-from-master", &[SEED]),
            ("seed-xor combine --shares 2 --share phrase={0} --share phrase={1}", &[SEED, SEED_B]),
            ("seedqr encode --from phrase={0}", &[SEED]),
            ("seedqr decode --from seedqr={0}", &[SEEDQR]),
            ("silent-payment --secret {0} --passphrase {1}", &[SEED, "TREZOR"]),
            (&format!("xpub-search path-of-xpub --target-xpub {XPUB_PW} --phrase {{0}} --passphrase {{1}}"), &[SEED, "TREZOR"]),
        ];
        for (line, secrets) in rows {
            let (env, fd) = both_ways(line, secrets);
            assert!(!env.out.is_empty(), "{line}: {}", env.err);
            assert_eq!(
                (fd.code, &fd.out),
                (env.code, &env.out),
                "{line}: {}",
                fd.err
            );
            // stderr is not compared: `bundle` repeats its command line there,
            // and with it the reference.
            assert!(!fd.err.contains("argv"), "{line}: {}", fd.err);
        }
    }

    #[test]
    fn import_wallet_takes_a_card_and_a_slot() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("wallet");
        std::fs::write(&file, format!("wpkh([73c5da0a/84h/0h/0h]{XPUB}/<0;1>/*)")).unwrap();
        let file = file.display();
        for (secret, value) in [("--ms1", MS1), ("--slot @0.phrase=", SEED)] {
            let join = if secret.ends_with('=') { "" } else { " " };
            let line = format!(
                "import-wallet --json --format descriptor --blob {file} {secret}{join}{{0}}"
            );
            let (env, fd) = both_ways(&line, &[value]);
            assert_eq!(
                (env.code, fd.code),
                (Some(0), Some(0)),
                "{line}: {}",
                fd.err
            );
            assert!(fd.out.contains(MS1), "{line}: the card is in the bundle");
            assert_eq!(fd.out, env.out, "{line}");
        }
    }

    #[test]
    fn a_terminal_is_refused() {
        let (mut ours, mut theirs) = (0, 0);
        let mut name = [0; 128];
        let made = unsafe {
            libc::openpty(
                &mut ours,
                &mut theirs,
                name.as_mut_ptr(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        assert_eq!(made, 0, "a terminal can be made");
        let name = unsafe { std::ffi::CStr::from_ptr(name.as_ptr()) };
        let r = fingerprint("@fd:3", &format!("3<{}", name.to_str().unwrap()), b"");
        assert_eq!((r.code, r.out.as_str()), (Some(64), ""), "{}", r.err);
        assert!(r.err.contains(
            "--passphrase: descriptor 3 is a terminal; @fd: takes a pipe, a socket or a file"
        ));
        unsafe {
            libc::close(ours);
            libc::close(theirs);
        }
    }

    fn cards(json: &str) -> String {
        let v: serde_json::Value = serde_json::from_str(json).unwrap();
        let of = |k: &str| {
            let list = v[k].as_array().unwrap();
            let all: Vec<&str> = list.iter().map(|c| c.as_str().unwrap()).collect();
            format!(" --{k} {}", all.join(" "))
        };
        of("mk1") + &of("md1")
    }

    #[test]
    fn a_card_and_two_secrets_check_a_bundle() {
        let make =
            "bundle --network mainnet --scheme bip84 --json --slot @0.phrase={0} --passphrase {1}";
        let (_, made) = both_ways(make, &[SEED, "TREZOR"]);
        let v: serde_json::Value = serde_json::from_str(&made.out).unwrap();
        let line = format!(
            "verify-bundle --network mainnet --scheme bip84 --ms1 {{0}} --slot @0.phrase={{1}} --passphrase {{2}}{}",
            cards(&made.out)
        );
        let secrets = [v["ms1"][0].as_str().unwrap(), SEED, "TREZOR"];
        let (env, fd) = both_ways(&line, &secrets);
        assert_eq!((env.code, fd.code), (Some(0), Some(0)), "{}", fd.err);
        assert_eq!(fd.out, env.out);
    }

    /// Two groups of random shares differ; what they give back does not.
    #[test]
    fn slip39_takes_its_seed_shares_and_passphrase() {
        let (_, made) = both_ways(
            "slip39 split --from phrase={0} --passphrase {1} --group-threshold 1 --group 2,2",
            &[SEED, "TREZOR"],
        );
        let shares: Vec<&str> = made
            .out
            .lines()
            .filter(|l| l.split(' ').count() >= 20)
            .collect();
        assert_eq!(shares.len(), 2, "{}{}", made.out, made.err);
        let (env, fd) = both_ways(
            "slip39 combine --share {0} --share {1} --passphrase {2}",
            &[shares[0], shares[1], "TREZOR"],
        );
        assert_eq!((fd.code, &fd.out), (Some(0), &env.out), "{}", fd.err);
        assert_eq!(fd.out.trim(), ENTROPY);
    }

    /// The command that `address-of-seed` prints is for a later run, when the
    /// descriptor is gone.
    #[test]
    fn address_of_seed_prints_no_descriptor() {
        let line =
            format!("xpub-search address-of-seed --target-address {ADDRESS} --from phrase={{0}}");
        let (_, fd) = both_ways(&line, &[SEED]);
        assert_eq!(fd.code, Some(0), "{}", fd.err);
        assert!(fd.out.contains("mnemonic bundle "), "{}", fd.out);
        assert!(!fd.out.contains("@fd:"), "{}", fd.out);
    }

    /// `convert` to the fingerprint of SEED with `passphrase` as typed, the
    /// seed on stdin, and `bytes` in the file `$D/0`.
    fn fingerprint(passphrase: &str, redirect: &str, bytes: &[u8]) -> Run {
        let mut args = words("convert --scheme bip84 --to fingerprint --from phrase=-");
        args.extend(["--passphrase".into(), passphrase.into()]);
        sh(redirect, &args, SEED.as_bytes(), &[bytes], &[])
    }

    #[test]
    fn one_line_end_is_not_part_of_the_secret() {
        for bytes in ["TREZOR", "TREZOR\n", "TREZOR\r\n"] {
            let r = fingerprint("@fd:3", "3<\"$D/0\"", bytes.as_bytes());
            assert_eq!(
                (r.code, r.out.trim()),
                (Some(0), "fingerprint: b4e3f5ed"),
                "{bytes:?} {}",
                r.err
            );
            assert_eq!(r.err, "");
        }
        // The second one is, and is refused as in a variable.
        let r = fingerprint("@fd:3", "3<\"$D/0\"", b"TREZOR\n\n");
        assert_eq!(r.code, Some(8), "{}", r.err);
        assert!(r.err.contains("descriptor 3"), "{}", r.err);
    }

    #[test]
    fn what_it_holds_is_never_read_as_another_reference() {
        let r = fingerprint("@fd:3", "3<\"$D/0\"", b"@env:NOPE");
        assert_eq!(
            (r.code, r.out.trim()),
            (Some(0), "fingerprint: 34761ef5"),
            "{}",
            r.err
        );
    }

    #[test]
    fn what_cannot_be_taken_is_refused_and_not_shown() {
        let big = vec![b'a'; (1 << 20) + 1];
        let rows: &[(&str, &str, &[u8], i32, &str)] = &[
            ("@fd:3", "3<\"$D/0\"", b"", 2, "--passphrase: descriptor 3 held nothing, so nothing was done: what was to give the secret gave none"),
            ("@fd:3", "3<\"$D/0\"", b"\n", 2, "--passphrase: descriptor 3 held nothing, so nothing was done"),
            ("@fd:3", "3<\"$D/0\"", b"\xff\xfe", 2, "--passphrase: what descriptor 3 holds is not valid UTF-8"),
            ("@fd:3", "3<\"$D/0\"", &big, 2, "--passphrase: descriptor 3 holds more than 1 MiB"),
            ("@fd:3", "3<&-", b"", 32, "--passphrase: descriptor 3 was not open when mnemonic started"),
            ("@fd:3", "3<\"$D\"", b"", 32, "--passphrase: descriptor 3 could not be read: "),
            ("@fd:3", "3>>\"$D/0\"", b"", 32, "--passphrase: descriptor 3 could not be read: "),
            // Not a number: it may be a passphrase that was typed.
            ("@fd:hunter2", "", b"", 8, "--passphrase"),
            ("@fd:0", "", b"", 8, "--passphrase"),
            ("@fd:03", "3<\"$D/0\"", b"x", 8, "--passphrase"),
        ];
        for (value, redirect, bytes, code, says) in rows {
            let r = fingerprint(value, redirect, bytes);
            assert_eq!(r.code, Some(*code), "{value} {redirect}: {}", r.err);
            assert_eq!(r.out, "", "{value} {redirect}");
            assert!(r.err.contains(says), "{value} {redirect}: {}", r.err);
            assert!(
                !r.err.contains("hunter2") && !r.err.contains("aaaa"),
                "{}",
                r.err
            );
        }
    }

    #[test]
    fn let_through_the_guard_it_is_still_no_passphrase() {
        let mut args =
            words("convert --allow-argv-secret --scheme bip84 --to fingerprint --from phrase=-");
        args.extend(["--passphrase".into(), "@fd:hunter2".into()]);
        let r = sh("", &args, SEED.as_bytes(), &[], &[]);
        assert_eq!((r.code, r.out.as_str()), (Some(64), ""), "{}", r.err);
        assert!(r.err.contains(
            "--passphrase: after @fd: comes the number of an open descriptor, 3 or higher"
        ));
        assert!(!r.err.contains("hunter2"), "{}", r.err);
    }

    #[test]
    fn a_descriptor_gives_one_secret() {
        let args =
            words("convert --scheme bip84 --to fingerprint --from phrase=@fd:3 --passphrase @fd:3");
        let r = sh("3<\"$D/0\"", &args, b"", &[SEED.as_bytes()], &[]);
        assert_eq!((r.code, r.out.as_str()), (Some(64), ""), "{}", r.err);
        assert!(r.err.contains("descriptor 3 is named twice; it can be read only once. Give every secret a descriptor of its own"));
        assert!(!r.err.contains("abandon"), "{}", r.err);
    }
}
