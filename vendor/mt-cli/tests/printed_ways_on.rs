//! What is said of a transaction that cannot be sent, and the printed ways on, run as printed.

#![cfg(unix)]

use assert_cmd::Command;
use bitcoin::hex::DisplayHex;
use std::os::unix::fs::PermissionsExt;

mod common;
use common::exit::{INVALID, OK, REFUSED};

fn mt() -> Command {
    let mut c = Command::cargo_bin("mt").unwrap();
    c.env("PATH", "/nonexistent");
    c
}

/// A signature by its shape: `r` and `s` filled with `fill`, hash type `flag`.
fn der(fill: u8, flag: u8) -> Vec<u8> {
    let mut s = vec![0x30, 68, 2, 32];
    s.extend([fill; 32]);
    s.extend([2, 32]);
    s.extend([0x22u8; 32]);
    s.push(flag);
    s
}

/// A 2-of-2 witnessScript.
fn two_of_two() -> Vec<u8> {
    let mut s = vec![0x52];
    for k in [3u8, 4] {
        s.extend([33, 2]);
        s.extend([k; 32]);
    }
    s.extend([0x52, 0xae]);
    s
}

/// A one-input transaction with this witness.
fn spend(witness: &[Vec<u8>]) -> bitcoin::Transaction {
    bitcoin::Transaction {
        version: bitcoin::transaction::Version::TWO,
        lock_time: bitcoin::absolute::LockTime::ZERO,
        input: vec![bitcoin::TxIn {
            previous_output: bitcoin::OutPoint {
                txid: "11".repeat(32).parse().unwrap(),
                vout: 0,
            },
            script_sig: bitcoin::ScriptBuf::new(),
            sequence: bitcoin::Sequence(0xFFFF_FFFD),
            witness: bitcoin::Witness::from_slice(witness),
        }],
        output: vec![bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(999_000),
            script_pubkey: bitcoin::ScriptBuf::from(vec![0x6a]),
        }],
    }
}

fn hex(tx: &bitcoin::Transaction) -> String {
    bitcoin::consensus::serialize(tx).to_lower_hex_string()
}

/// The strings of `tx`, as an `mt` that did not check signatures engraved them.
fn strings(tx: &bitcoin::Transaction) -> Vec<String> {
    let bytes = bitcoin::consensus::serialize(tx);
    mt_codec::string_layer::pipeline::encode(&bytes, &tx.compute_wtxid().to_string()).unwrap()
}

/// `(stdout, stderr, exit code)`.
fn run(args: &[&str], stdin: &str) -> (String, String, Option<i32>) {
    let out = mt()
        .args(args)
        .write_stdin(stdin.to_string())
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code(),
    )
}

fn flat(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What `verify` warns of, for each transaction that cannot be sent as it is.
fn unsendable() -> [(bitcoin::Transaction, &'static str); 4] {
    [
        (spend(&[]), "input 0's satisfaction carries no signature"),
        (
            spend(&[vec![0xab; 4], vec![0x51]]),
            "input 0's satisfaction carries no signature",
        ),
        (
            spend(&[vec![], der(0x11, 1), two_of_two()]),
            "input 0 is half-signed: 1 of 2 required signatures present",
        ),
        (
            spend(&[der(0x11, 2), vec![2; 33]]),
            "input 0 is signed with sighash 0x02, not SIGHASH_ALL",
        ),
    ]
}

/// `decode`, loud, `--quiet` and `--json`, says what `verify` says.
#[test]
fn decode_warns_of_every_signature_finding() {
    for (tx, head) in unsendable() {
        let set = strings(&tx).join("\n");
        let (_, err, _) = run(&["verify"], &set);
        assert!(err.contains(&format!("WARNING: {head}")), "verify: {err}");
        for args in [&["decode"][..], &["decode", "--quiet"]] {
            let (out, err, rc) = run(args, &set);
            assert_eq!(rc, Some(OK), "{err}");
            assert_eq!(out.trim_end(), hex(&tx));
            assert!(err.contains(&format!("WARNING: {head}")), "{args:?}: {err}");
        }
        let (_, err, rc) = run(&["decode", "--json"], &set);
        assert_eq!(rc, Some(OK), "{err}");
        assert!(json_warnings(&err).iter().any(|w| w == head), "{err}");
    }
}

/// `inspect` says it of a set and of the raw transaction.
#[test]
fn inspect_warns_of_every_signature_finding() {
    for (tx, head) in unsendable() {
        for subject in [strings(&tx).join("\n"), hex(&tx)] {
            let (_, err, rc) = run(&["inspect"], &subject);
            assert_eq!(rc, Some(OK), "{err}");
            assert!(err.contains(&format!("WARNING: {head}")), "{err}");
            let (out, _, rc) = run(&["inspect", "--json"], &subject);
            assert_eq!(rc, Some(OK));
            assert!(json_warnings(&out).iter().any(|w| w == head), "{out}");
        }
    }
}

/// The control: a signed transaction gets no signature warning.
#[test]
fn a_signed_transaction_gets_no_signature_warning() {
    let tx = spend(&[der(0x11, 1), vec![2; 33]]);
    for verb in ["decode", "inspect"] {
        for args in [&[verb][..], &[verb, "--json"]] {
            let (out, err, rc) = run(args, &strings(&tx).join("\n"));
            assert_eq!(rc, Some(OK), "{err}");
            let all = format!("{out}{err}");
            assert!(!all.contains("carries no signature"), "{all}");
            assert!(!all.contains("half-signed"), "{all}");
            assert!(!all.contains("sighash 0x"), "{all}");
        }
    }
}

fn json_warnings(doc: &str) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(doc).unwrap();
    v["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap().to_string())
        .collect()
}

/// The line of `text` that offers `umask 077`, and what follows it on that line.
fn umask_way(text: &str) -> String {
    text.lines()
        .find(|l| l.trim_start().starts_with("umask 077"))
        .unwrap_or_else(|| panic!("no umask way:\n{text}"))
        .to_string()
}

/// The refusal's `umask 077` way on, done as its line says it: into a
/// new file where the line says so, else the same command again.
#[test]
fn the_umask_way_on_works_as_printed() {
    let bin = assert_cmd::cargo::cargo_bin("mt");
    let dir = tempfile::tempdir().unwrap();
    let tx = spend(&[der(0x11, 1), vec![2; 33]]);
    let input = dir.path().join("tx.hex");
    std::fs::write(&input, hex(&tx)).unwrap();
    let set = dir.path().join("set.txt");
    std::fs::write(&set, strings(&tx).join("\n")).unwrap();
    for (verb, from, first) in [("encode --offline", &input, REFUSED), ("decode", &set, OK)] {
        let sh = |umask: &str, name: &str| {
            std::process::Command::new("/bin/sh")
                .current_dir(dir.path())
                .env("PATH", "/nonexistent")
                .arg("-c")
                .arg(format!(
                    "umask {umask}; exec \"$0\" {verb} --in \"$1\" > {name}"
                ))
                .arg(&bin)
                .arg(from)
                .output()
                .unwrap()
        };
        let name = verb.split(' ').next().unwrap();
        let one = format!("{name}.1");
        let o = sh("022", &one);
        assert_eq!(o.status.code(), Some(first));
        let way = umask_way(&String::from_utf8_lossy(&o.stderr));
        let again = if way.contains("NEW file") {
            format!("{name}.2")
        } else {
            one
        };
        let o = sh("077", &again);
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_eq!(o.status.code(), Some(OK), "{verb}, {way}:\n{err}");
        let mode = std::fs::metadata(dir.path().join(&again))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "{verb}, {way}");
    }
}

/// The command that stands on a line of its own in `text`, for `method`.
fn own_line_command(text: &str, method: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .find(|l| {
            (l.starts_with("bitcoin-cli -stdin ") || l.starts_with("awk ")) && l.contains(method)
        })
        .map(str::to_string)
}

/// The first command the §8.3 remedy names, run on the raw hex that was
/// refused, against a stand-in that answers as Bitcoin Core 25.0 did (regtest).
#[test]
fn the_unsigned_raw_transaction_remedy_takes_the_raw_hex() {
    let raw = hex(&spend(&[]));
    let (_, err, rc) = run(&["encode"], &raw);
    assert_eq!(rc, Some(INVALID), "{err}");
    let text = flat(&err);
    let named = own_line_command(&err, "transaction").unwrap_or_else(|| {
        let mut quoted = text.split('`').skip(1).step_by(2);
        quoted.next().expect("a command in the remedy").to_string()
    });
    // The remedy may give a whole command, or a method's name alone.
    let asked = if named.starts_with("bitcoin-cli ") {
        named.to_string()
    } else {
        format!("bitcoin-cli {named} {raw}")
    };
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("tx.hex"), format!("{raw}\n")).unwrap();
    let stub = dir.path().join("bitcoin-cli");
    std::fs::write(
        &stub,
        "#!/bin/sh\nif [ \"$1\" = -stdin ]; then shift; read -r tx; else tx=$2; fi\n\
         if [ \"$1\" = signrawtransactionwithwallet ]; then echo \"$tx\"; exit 0; fi\n\
         echo 'error code: -22' >&2\necho 'TX decode failed Invalid PSBT magic bytes' >&2\n\
         exit 22\n",
    )
    .unwrap();
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o700)).unwrap();
    let o = std::process::Command::new("/bin/sh")
        .args(["-c", &asked])
        .current_dir(dir.path())
        .env("PATH", dir.path())
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&o.stdout).trim(),
        raw,
        "`{asked}`: {}",
        String::from_utf8_lossy(&o.stderr)
    );
}

/// The `finalizepsbt` commands of `encode`'s refusals and of `inspect`'s
/// warnings, each run as printed on a PSBT too long for a command line. The
/// stand-in takes what Bitcoin Core 25.0 took: `-stdin`, one argument on a line.
#[test]
fn the_finalizepsbt_commands_take_a_long_psbt_and_keep_it_off_the_command_line() {
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/p5_base.json");
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(fixture).unwrap()).unwrap();
    let psbt = v["unfinalized_psbt_b64"].as_str().unwrap();
    let txid = "ab".repeat(32);
    let dir = tempfile::tempdir().unwrap();
    let long = "A".repeat(150_000);
    std::fs::write(dir.path().join("tx.psbt"), format!("{long}\n")).unwrap();
    let stub = dir.path().join("bitcoin-cli");
    std::fs::write(
        &stub,
        "#!/bin/sh\n[ \"$1 $2 $#\" = '-stdin finalizepsbt 2' ] || exit 9\nread -r psbt\n\
         read -r extract || extract=true\necho \"${#psbt} $extract\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o700)).unwrap();

    for (verb, given, answer) in [
        ("encode", psbt, "150000 true"),
        ("encode", &txid, "150000 true"),
        ("inspect", psbt, "150000 false"),
    ] {
        let (_, err, _) = run(&[verb], given);
        let text = flat(&err);
        // On a line of its own; else between backticks, or at its warning's end.
        let quoted = || {
            text.split('`')
                .skip(1)
                .step_by(2)
                .find(|c| c.contains("bitcoin-cli") && c.contains("finalizepsbt"))
        };
        let last = || {
            let from = text.find("input values")?;
            let rest = text[from..].split(" WARNING: ").next()?;
            rest.split_once(": ").map(|(_, c)| c)
        };
        let named = own_line_command(&err, "finalizepsbt")
            .or_else(|| quoted().or_else(last).map(str::to_string))
            .unwrap_or_else(|| panic!("{verb}: no command in {err}"));
        let asked = named.replace("<psbt>", &long);
        let o = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg("eval \"$(cat)\"")
            .current_dir(dir.path())
            .env("PATH", format!("{}:/usr/bin:/bin", dir.path().display()))
            .stdin({
                let f = dir.path().join("asked");
                std::fs::write(&f, &asked).unwrap();
                std::fs::File::open(&f).unwrap()
            })
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&o.stdout).trim(),
            answer,
            "{verb}: `{named}`: {}",
            String::from_utf8_lossy(&o.stderr)
        );
    }
}

/// `encode` at a terminal asks for a paste. The terminal hands over 4,095
/// characters of a line (Linux; 1,024 on macOS) and drops the rest, so a longer
/// transaction never arrives whole; `encode` says so before the paste.
#[cfg(target_os = "linux")]
#[test]
fn the_paste_invitation_names_the_longest_line_a_terminal_gives() {
    use std::io::Write;
    let bin = assert_cmd::cargo::cargo_bin("mt");
    let mut tx = spend(&[der(0x11, 1), vec![2; 33]]);
    let output = tx.output[0].clone();
    tx.output.resize(400, output);
    let pasted = hex(&tx);
    assert!(pasted.len() > 4_095);
    let (_, err, rc) = run(&["encode", "--offline"], &pasted);
    assert_eq!(rc, Some(OK), "by a pipe: {err}");

    let dir = tempfile::tempdir().unwrap();
    let typescript = dir.path().join("typescript");
    let mut p = std::process::Command::new("/usr/bin/script")
        .args(["-qec", &format!("{} encode", bin.display())])
        .arg(&typescript)
        .env("PATH", "/nonexistent")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .expect("script (util-linux) gives mt a terminal");
    let mut to = p.stdin.take().unwrap();
    to.write_all(format!("{pasted}\n").as_bytes()).unwrap();
    // Ctrl-D, pressed until mt ends: one pressed before mt has read the line is lost.
    let mut status = None;
    for _ in 0..150 {
        std::thread::sleep(std::time::Duration::from_millis(200));
        status = p.try_wait().unwrap();
        if status.is_some() {
            break;
        }
        let _ = to.write_all(b"\x04");
    }
    let _ = p.kill();
    let said = flat(&String::from_utf8_lossy(
        &std::fs::read(&typescript).unwrap(),
    ));
    let said = &said[said.find("mt encode: reading").unwrap_or(0)..];
    assert_eq!(
        status.and_then(|s| s.code()),
        Some(INVALID),
        "at a terminal: {said}"
    );
    assert!(
        said.contains("keeps 4,095 characters of a pasted line (1,024 on macOS)"),
        "{said}"
    );
}
