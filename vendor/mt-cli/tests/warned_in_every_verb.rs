//! What the holder must hear from every verb that can know it, with `--quiet` and in
//! `--json` too: a payment that is done or can never be made, coins that are thrown
//! away, a file that others can read. And the forms of input that are text to a
//! person and were not to `mt`.

use assert_cmd::Command;
use bitcoin::hex::DisplayHex;
use bitcoin::{ScriptBuf, Transaction};

mod common;
use common::exit::{INVALID, NO, OK, REFUSED};

const PARENT: &str = "1111111111111111111111111111111111111111111111111111111111111111";

/// A one-input P2WPKH spend by its shape.
fn payment() -> Transaction {
    let mut sig = vec![0x30, 68, 2, 32];
    sig.extend([0x11; 32]);
    sig.extend([2, 32]);
    sig.extend([0x22; 32]);
    sig.push(1);
    let mut key = vec![2];
    key.extend([3; 32]);
    Transaction {
        version: bitcoin::transaction::Version::TWO,
        lock_time: bitcoin::absolute::LockTime::ZERO,
        input: vec![bitcoin::TxIn {
            previous_output: bitcoin::OutPoint {
                txid: PARENT.parse().unwrap(),
                vout: 0,
            },
            script_sig: ScriptBuf::new(),
            sequence: bitcoin::Sequence(0xFFFF_FFFD),
            witness: bitcoin::Witness::from_slice(&[sig, key]),
        }],
        output: vec![bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(90_000),
            script_pubkey: ScriptBuf::from([&[0x00, 0x14][..], &[9; 20]].concat()),
        }],
    }
}

fn legacy() -> Transaction {
    let mut tx = payment();
    let items = tx.input[0].witness.to_vec();
    let mut s = Vec::new();
    for i in items {
        s.push(u8::try_from(i.len()).unwrap());
        s.extend(i);
    }
    tx.input[0].script_sig = ScriptBuf::from(s);
    tx.input[0].witness = bitcoin::Witness::new();
    tx
}

fn hex(tx: &Transaction) -> String {
    bitcoin::consensus::serialize(tx).to_lower_hex_string()
}

fn strings(tx: &Transaction) -> String {
    let bytes = bitcoin::consensus::serialize(tx);
    mt_codec::string_layer::pipeline::encode(&bytes, &tx.compute_wtxid().to_string())
        .unwrap()
        .join("\n")
}

/// `(stdout, stderr, exit code)`, stdin a pipe.
fn run(args: &[&str], stub: Option<&common::Stub>, stdin: &[u8]) -> (String, String, Option<i32>) {
    let mut c = Command::cargo_bin("mt").unwrap();
    c.args(args);
    match stub {
        Some(s) => c.arg("--bitcoin-cli").arg(s.path()),
        None => c.env("PATH", "/nonexistent"),
    };
    let o = c.write_stdin(stdin.to_vec()).output().unwrap();
    (
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
        o.status.code(),
    )
}

fn flat(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `says` stands once on stderr as a warning, and once in the `warnings` of `--json`.
fn both_ways(verb: &str, stub: Option<&common::Stub>, stdin: &str, says: &str) {
    let warning = format!("WARNING: {says}");
    let quiet: &[&str] = &[verb, "--quiet"];
    let plain: &[&str] = &[verb];
    let want = if says == DEAD { NO } else { OK };
    for args in [plain, quiet] {
        if verb == "inspect" && args.len() > 1 {
            continue;
        }
        let (_, err, code) = run(args, stub, stdin.as_bytes());
        assert_eq!(code, Some(want), "{args:?}: {err}");
        assert_eq!(err.matches(&warning).count(), 1, "{args:?}: {err}");
    }
    let (out, err, code) = run(&[verb, "--json"], stub, stdin.as_bytes());
    assert_eq!(code, Some(want), "{err}");
    let doc = if verb == "decode" { err } else { out };
    let doc: serde_json::Value = serde_json::from_str(&doc).unwrap();
    let said = doc["warnings"].as_array().unwrap();
    assert_eq!(said.iter().filter(|w| *w == says).count(), 1, "{doc}");
}

const DEAD: &str = "another transaction spent an input of this one, so it can never be sent.";
const DONE: &str = "this transaction is already in a block.";
const WAITS: &str = "an input spends a coin that is not in a block yet.";

/// A node of another network knows no coin of a payment that is in order.
#[test]
fn a_coin_that_the_node_does_not_know_may_be_of_another_network() {
    let stub = common::node_stub("", &[]);
    let (raw, set) = (hex(&payment()), strings(&payment()));
    for (verb, input) in [("encode", &raw), ("inspect", &raw), ("decode", &set)] {
        let (_, err, _) = run(&[verb], Some(&stub), input.as_bytes());
        let err = err.split_whitespace().collect::<Vec<_>>().join(" ");
        let says = "Check that the node is on this transaction's network: one of another \
                    network knows none of its coins.";
        assert_eq!(err.matches(says).count(), 1, "{verb}: {err}");
    }
}

/// A STATUS row is not a warning, and `--quiet` prints no row.
#[test]
fn a_payment_that_is_done_or_dead_or_waits_is_warned_of() {
    let tx = payment();
    let txid = tx.compute_txid().to_string();
    let (raw, set) = (hex(&tx), strings(&tx));
    for (stub, says) in [
        (common::node_stub("", &[(PARENT, 9)]), DEAD),
        (
            common::node_stub("", &[(PARENT, 9), (txid.as_str(), 3)]),
            DONE,
        ),
        (common::node_stub("", &[]), WAITS),
    ] {
        both_ways("decode", Some(&stub), &set, says);
        both_ways("inspect", Some(&stub), &set, says);
        both_ways("inspect", Some(&stub), &raw, says);
        if says == DEAD {
            continue;
        }
        for args in [&["encode"][..], &["encode", "--quiet"]] {
            let (_, err, code) = run(args, Some(&stub), raw.as_bytes());
            assert_eq!(code, Some(OK), "{err}");
            let warning = format!("WARNING: {says}");
            assert_eq!(err.matches(&warning).count(), 1, "{args:?}: {err}");
        }
    }
}

/// The input of a legacy payment can be spent by that same payment under another
/// txid. Whoever pays again pays twice.
#[test]
fn a_dead_legacy_payment_may_be_this_one_under_another_txid() {
    let says = "under another txid";
    let stub = common::node_stub("", &[(PARENT, 9)]);
    for (tx, wanted) in [(legacy(), true), (payment(), false)] {
        let (_, err, _) = run(&["decode"], Some(&stub), strings(&tx).as_bytes());
        assert_eq!(flat(&err).contains(says), wanted, "{err}");
        assert!(
            err.contains("DEAD — an input was spent by another transaction."),
            "{err}"
        );
        let (_, err, code) = run(&["encode"], Some(&stub), hex(&tx).as_bytes());
        assert_eq!(code, Some(common::exit::NO), "{err}");
        assert_eq!(flat(&err).contains(says), wanted, "{err}");
    }
}

#[test]
fn coins_in_an_op_return_are_warned_of() {
    let mut tx = payment();
    tx.output.push(bitcoin::TxOut {
        value: bitcoin::Amount::from_sat(950_000),
        script_pubkey: ScriptBuf::from(vec![0x6a, 1, 7]),
    });
    let says = "output 1 puts 0.00950000 BTC into an OP_RETURN: nobody can ever spend it.";
    let (raw, set) = (hex(&tx), strings(&tx));
    both_ways("decode", None, &set, says);
    both_ways("inspect", None, &set, says);
    both_ways("inspect", None, &raw, says);
    for (args, input) in [
        (&["encode", "--offline"][..], &raw),
        (&["verify"], &set),
        (&["repair"], &set),
    ] {
        let (_, err, code) = run(args, None, input.as_bytes());
        assert_eq!(code, Some(OK), "{err}");
        assert_eq!(err.matches(&format!("WARNING: {says}")).count(), 1, "{err}");
    }
    // An OP_RETURN without coins is an ordinary one.
    tx.output[1].value = bitcoin::Amount::ZERO;
    let (_, err, _) = run(&["encode", "--offline"], None, hex(&tx).as_bytes());
    assert!(!err.contains("into an OP_RETURN"), "{err}");
}

#[test]
fn too_many_coins_and_an_input_twice_are_warned_of_in_every_reading_verb() {
    let mut over = payment();
    over.output[0].value = bitcoin::Amount::from_sat(21_000_001 * 100_000_000);
    let mut twice = payment();
    twice.input.push(twice.input[0].clone());
    for (tx, says) in [
        (over, "so no node will ever accept this transaction."),
        (
            twice,
            "inputs 0 and 1 spend the same coin, so no node will ever accept this transaction.",
        ),
    ] {
        let set = strings(&tx);
        for verb in ["decode", "verify", "inspect", "repair"] {
            let (_, err, code) = run(&[verb], None, set.as_bytes());
            assert_eq!(code, Some(OK), "{verb}: {err}");
            assert_eq!(err.matches(says).count(), 1, "{verb}: {err}");
        }
        for verb in ["decode", "inspect"] {
            let (out, err, _) = run(&[verb, "--json"], None, set.as_bytes());
            let doc = if verb == "decode" { err } else { out };
            let doc: serde_json::Value = serde_json::from_str(&doc).unwrap();
            assert!(
                doc["warnings"][0].as_str().unwrap().contains(says),
                "{verb}: {doc}"
            );
        }
    }
}

/// A refused redirect has written nothing, so no strings "just left".
#[cfg(unix)]
#[test]
fn a_refused_redirect_does_not_say_that_the_strings_left() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("strings.txt");
    for (mode, code) in [(0o644, REFUSED), (0o600, OK)] {
        std::fs::write(&path, "").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        let o = std::process::Command::new(assert_cmd::cargo::cargo_bin("mt"))
            .args(["encode", "--offline", "--in"])
            .arg({
                let f = dir.path().join("tx.hex");
                std::fs::write(&f, hex(&payment())).unwrap();
                f
            })
            .env("PATH", "/nonexistent")
            .stdout(std::fs::File::create(&path).unwrap())
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(code), "{err}");
        assert_eq!(err.contains("just left this terminal"), code == OK, "{err}");
    }
}

/// Every verb reads a bearer transaction, so every verb says that others can read
/// the file it lies in.
#[cfg(unix)]
#[test]
fn a_file_that_others_can_read_is_warned_of_in_every_verb() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let (raw, set) = (dir.path().join("tx.hex"), dir.path().join("typed.txt"));
    std::fs::write(&raw, hex(&payment())).unwrap();
    std::fs::write(&set, strings(&payment())).unwrap();
    for mode in [0o644, 0o600] {
        let open = usize::from(mode == 0o644);
        for f in [&raw, &set] {
            std::fs::set_permissions(f, std::fs::Permissions::from_mode(mode)).unwrap();
        }
        let (raw, set) = (raw.to_str().unwrap(), set.to_str().unwrap());
        let says = |flag: &str| format!("the {flag} file is mode 0644");
        for args in [
            &["encode", "--offline", "--in", raw][..],
            &["decode", "--in", set],
            &["decode", "--quiet", "--in", set],
            &["verify", "--in", set],
            &["inspect", "--in", set],
            &["inspect", "--in", raw],
        ] {
            let (_, err, code) = run(args, None, b"");
            assert_eq!(code, Some(OK), "{args:?}: {err}");
            assert_eq!(err.matches(&says("--in")).count(), open, "{args:?}: {err}");
        }
        let (_, err, _) = run(&["verify", "--in", set, "--transaction", raw], None, b"");
        assert_eq!(err.matches(&says("--in")).count(), open, "{err}");
        assert_eq!(err.matches(&says("--transaction")).count(), open, "{err}");
        for verb in ["decode", "inspect"] {
            let (out, err, _) = run(&[verb, "--json", "--in", set], None, b"");
            let doc = if verb == "decode" { err } else { out };
            let doc: serde_json::Value = serde_json::from_str(&doc).unwrap();
            let warnings = doc["warnings"].to_string();
            assert_eq!(warnings.matches(&says("--in")).count(), open, "{warnings}");
        }
    }
}

/// A list with numbers in front: `decode` and `verify` read it, and so `inspect`.
#[test]
fn inspect_reads_a_numbered_list() {
    let set = strings(&payment());
    for style in ["1. ", "1) ", "(1) ", "1: ", "1 ", "- "] {
        let list: Vec<String> = set
            .lines()
            .enumerate()
            .map(|(n, l)| format!("{}{l}", style.replace('1', &(n + 1).to_string())))
            .collect();
        for verb in ["decode", "verify", "inspect"] {
            let (_, err, code) = run(&[verb], None, list.join("\n").as_bytes());
            assert_eq!(code, Some(OK), "{verb}, {style:?}: {err}");
        }
    }
}

/// `>` in Windows PowerShell 5.1 writes UTF-16, and some editors begin a UTF-8 file
/// with a byte order mark.
#[test]
fn a_byte_order_mark_is_read_and_utf_16_is_named() {
    let (raw, set) = (hex(&payment()), strings(&payment()));
    let every = [
        ("encode", &raw),
        ("inspect", &raw),
        ("inspect", &set),
        ("decode", &set),
        ("verify", &set),
    ];
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("tx.txt");
    for (verb, text) in every {
        let marked = [&[0xef, 0xbb, 0xbf][..], text.as_bytes()].concat();
        let offline: &[&str] = if verb == "encode" {
            &["--offline"]
        } else {
            &[]
        };
        let (_, err, code) = run(&[&[verb], offline].concat(), None, &marked);
        assert_eq!(code, Some(OK), "{verb}: {err}");
        for big in [false, true] {
            let mut wide = if big {
                vec![0xfe, 0xff]
            } else {
                vec![0xff, 0xfe]
            };
            for u in text.encode_utf16() {
                wide.extend(if big {
                    u.to_be_bytes()
                } else {
                    u.to_le_bytes()
                });
            }
            std::fs::write(&file, &wide).unwrap();
            let path = file.to_str().unwrap();
            for args in [&[verb][..], &[verb, "--in", path]] {
                let (out, err, code) = run(args, None, &wide);
                assert_eq!(code, Some(INVALID), "{verb}: {err}");
                assert!(out.is_empty(), "{out}");
                assert!(
                    err.contains(&format!(
                        "mt {verb}: REFUSED — §8.2e, the input is UTF-16 text"
                    )),
                    "{err}"
                );
                let command = format!("iconv -f UTF-16 -t UTF-8 tx.txt | mt {verb}");
                assert!(err.lines().any(|l| l.trim() == command), "{err}");
            }
        }
    }
    // The file that the strings are compared with.
    let marked = [&[0xef, 0xbb, 0xbf][..], raw.as_bytes()].concat();
    std::fs::write(&file, marked).unwrap();
    let path = file.to_str().unwrap();
    let (_, err, code) = run(&["verify", "--transaction", path], None, set.as_bytes());
    assert_eq!(code, Some(OK), "{err}");
}

/// The printed way out of a UTF-16 file, run as printed.
#[cfg(unix)]
#[test]
fn the_printed_iconv_command_runs() {
    let dir = tempfile::tempdir().unwrap();
    let mut wide = vec![0xff, 0xfe];
    for u in hex(&payment()).encode_utf16() {
        wide.extend(u.to_le_bytes());
    }
    let file = dir.path().join("tx.txt");
    std::fs::write(&file, &wide).unwrap();
    std::fs::write(dir.path().join("typed-from-steel.txt"), strings(&payment())).unwrap();
    let mt = assert_cmd::cargo::cargo_bin("mt");
    let as_printed = |err: &str, more: &str| {
        let command = err
            .lines()
            .map(str::trim)
            .find(|l| l.starts_with("iconv "))
            .unwrap();
        std::process::Command::new("sh")
            .args(["-c", &format!("{command}{more}")])
            .current_dir(dir.path())
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", mt.parent().unwrap().display()),
            )
            .output()
            .unwrap()
    };
    let (_, err, _) = run(
        &["verify", "--transaction", file.to_str().unwrap()],
        None,
        strings(&payment()).as_bytes(),
    );
    let o = as_printed(&err, "");
    let said = String::from_utf8_lossy(&o.stderr);
    assert!(o.status.success(), "{said}");
    assert!(
        said.contains("  --transaction matches, on the full txid.\n"),
        "{said}"
    );
    let (_, err, _) = run(&["encode"], None, &wide);
    let o = as_printed(&err, " --offline");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(
        String::from_utf8_lossy(&o.stdout).trim(),
        strings(&payment())
    );
}

/// Without a node: what an explorer answers and what it does not, and the coins to
/// look up.
#[test]
fn the_explorer_advice_names_the_coins_and_what_not_found_means() {
    let mut tx = payment();
    for args in [&["decode"][..], &["inspect"]] {
        let (_, err, _) = run(args, None, strings(&tx).as_bytes());
        let all = flat(&err);
        assert!(
            all.contains("\"Not found\" is what a transaction that was never sent looks like"),
            "{err}"
        );
        assert!(err.contains(&format!("{PARENT}:0")), "{err}");
        assert!(!err.contains("ALL FOUR AT ONCE, either"), "{err}");
    }
    let one = tx.input[0].clone();
    for vout in 1..14 {
        let mut i = one.clone();
        i.previous_output.vout = vout;
        tx.input.push(i);
    }
    let (_, err, _) = run(&["inspect"], None, hex(&tx).as_bytes());
    assert!(err.contains(&format!("{PARENT}:9")), "{err}");
    assert!(!err.contains(&format!("{PARENT}:10")), "{err}");
    assert!(
        flat(&err).contains("and 4 more: mt inspect --json lists them all"),
        "{err}"
    );
}

/// A helper that does not answer: `mt` says whom it waits for, and `--json` stays one
/// document.
#[cfg(unix)]
#[test]
fn a_node_that_does_not_answer_is_named_while_mt_waits() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let slow = dir.path().join("bitcoin-cli");
    std::fs::write(&slow, "#!/bin/sh\nsleep 5\nexit 1\n").unwrap();
    std::fs::set_permissions(&slow, std::fs::Permissions::from_mode(0o700)).unwrap();
    let go = |args: &[&str]| {
        let o = Command::cargo_bin("mt")
            .unwrap()
            .args(args)
            .env("PATH", format!("{}:/usr/bin:/bin", dir.path().display()))
            .write_stdin(strings(&payment()))
            .output()
            .unwrap();
        String::from_utf8_lossy(&o.stderr).into_owned()
    };
    let says = "mt: waiting for bitcoin-cli to answer. To go on without a node, stop this and \
                run it again with --offline.";
    assert_eq!(flat(&go(&["decode"])).matches(says).count(), 1);
    let err = go(&["decode", "--json"]);
    assert!(
        serde_json::from_str::<serde_json::Value>(&err).is_ok(),
        "{err}"
    );
}

/// What is said of a file that holds the strings: no command is named that does not
/// do what is said of it.
#[test]
fn the_advice_to_destroy_a_file_is_true_on_each_system() {
    let (_, err, _) = run(&["encode", "--offline"], None, hex(&payment()).as_bytes());
    let all = flat(&err);
    for says in [
        "On Linux `shred -u <file>` overwrites it, but not on btrfs, ZFS or another file \
         system that writes changes to a new place.",
        "macOS and Windows have no command that overwrites one file: `rm -P` does nothing.",
        "only an encrypted disk hides them.",
    ] {
        assert!(all.contains(says), "{says}: {err}");
    }
}

/// The root help says which of the shared legend's examples of 8 `mt` has, and that
/// `inspect` takes more than strings.
#[test]
fn the_help_says_what_mt_does() {
    let (out, _, _) = run(&["--help"], None, b"");
    assert!(
        flat(&out).contains(
            "Of the reasons for 8 below, mt has unsafe output: a file that others can read or \
             that is also the input. encode gives 8 also where no Bitcoin Core could check \
             the signatures and --offline was not given. mt has no network check"
        ),
        "{out}"
    );
    let (out, _, _) = run(&["inspect", "--help"], None, b"");
    assert!(
        flat(&out).contains("(`inspect` also a PSBT or a raw transaction)"),
        "{out}"
    );
}
