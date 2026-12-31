//! `mt encode --qr` — P2 of `SPEC_engrave_transaction`.
//!
//! **`mt` owns transactions, so `mt` manufactures the `tx:` record.** `me` has
//! no verb that manufactures any other constellation string — `md1`, `mk1` and
//! `ms1` all come from their own tools and `me` only consumes them — so the
//! record it consumes must come from the tool that owns the material. This file
//! is the producer's half.
//!
//! **THE RECORD IS CONCATENATION, and that is the whole wire format.** `tx:`
//! followed by the transaction's canonical serialization in lowercase hex,
//! nothing else — `me`'s `sysw::record::TX_PREFIX` + `hex_lower`. An earlier
//! parallel implementation framed it (magic, version, form byte, txid, wtxid,
//! flags); that format is RETIRED, and the acceptance sheet records why: with
//! the txid derived and the wtxid superseded by the signature predicate,
//! nothing survives for a frame to carry.
//!
//! The other tests here are about the CHANNEL: which stream carries what, and
//! that a failing run contributes NOTHING to stdout — the invariant the whole
//! `mt … | me sysw pack` pipeline rests on, because `fish` reports a
//! pipeline's status as the LAST command's, so an upstream failure is
//! otherwise invisible.

use assert_cmd::Command;
use std::io::Write;

/// `mt`, offline by default: no `bitcoin-cli` on the child's `PATH`, so a
/// machine with one never sends it fixture txids. A test that wants a node
/// names a stub with `--bitcoin-cli`.
fn mt() -> Command {
    let mut c = Command::cargo_bin("mt").unwrap();
    c.env("PATH", "/nonexistent");
    c
}

fn corpus() -> serde_json::Value {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mt-codec/src/test_vectors/mt1_v1.json"
    );
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

/// The honest 222-byte 1-in/2-out P2WPKH spend, txid from the node that made it.
fn even() -> serde_json::Value {
    corpus()["vectors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["label"] == "even")
        .unwrap()
        .clone()
}

/// The SAME transaction with every witness stripped — 113 bytes, and its txid
/// is byte-identical to the 222-byte original because stripping the witness is
/// precisely the operation the txid is defined to ignore.
///
/// **This is the artifact §8.3 exists for.** It parses, it round-trips, and its
/// txid matches what an operator would compare against — and not one input
/// carries a signature, so a plate cut from it can never be broadcast. Derived
/// here rather than pasted, so it cannot drift from the honest vector it is the
/// stripped form of.
fn even_stripped_hex() -> String {
    let raw = hex(even()["raw_hex"].as_str().unwrap());
    let tx: bitcoin::Transaction = bitcoin::consensus::deserialize(&raw).unwrap();
    let legacy = bitcoin::Transaction {
        version: tx.version,
        lock_time: tx.lock_time,
        input: tx
            .input
            .iter()
            .map(|i| bitcoin::TxIn {
                witness: bitcoin::Witness::new(),
                ..i.clone()
            })
            .collect(),
        output: tx.output.clone(),
    };
    assert_eq!(
        legacy.compute_txid(),
        tx.compute_txid(),
        "stripping the witness must not change the txid, or this fixture is \
         not the artifact the guard exists for"
    );
    let bytes = bitcoin::consensus::serialize(&legacy);
    assert_eq!(bytes.len(), 113, "the pinned size of the stripped form");
    use core::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut acc, b| {
        let _ = write!(acc, "{b:02x}");
        acc
    })
}

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn tmp_with(bytes: &[u8]) -> tempfile::NamedTempFile {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(bytes).unwrap();
    f.flush().unwrap();
    f
}

/// Every run here is OFFLINE, so the assertions are about the record and not
/// about what a reachable node would add.
fn encode(args: &[&str], hexstr: &str) -> assert_cmd::assert::Assert {
    let f = tmp_with(hexstr.as_bytes());
    let mut c = mt();
    c.args(["encode", "--offline"]);
    c.args(args.iter());
    c.env("PATH", "/nonexistent");
    c.arg("--in").arg(f.path()).assert()
}

// ── §8.3 on the new path ─────────────────────────────────────────────────────

/// **`--qr` inherits §8.3, and this is what the move BUYS.**
///
/// Before it, the producer (`me tx`) emitted a record for a witness-stripped
/// transaction at exit 0 and `me sysw pack` refused the same bytes at exit 4
/// one step later — two commands, two answers, with the operator shown a
/// success first. `mt` already refuses an input carrying neither scriptSig nor
/// witness, per input, so moving the verb here makes the disagreement
/// unconstructible: the producer never emits what the consumer will refuse.
#[test]
fn the_qr_form_inherits_the_signature_guard() {
    let stripped = even_stripped_hex();
    let a = encode(&["--qr"], &stripped).failure();
    let err = String::from_utf8_lossy(&a.get_output().stderr).to_string();
    assert!(
        err.contains("§8.3"),
        "the guard must name its section: {err}"
    );
    assert!(
        err.contains("carry no signature") && err.contains("input 0"),
        "and name WHICH inputs: {err}"
    );
    assert!(
        a.get_output().stdout.is_empty(),
        "no record for an unbroadcastable transaction"
    );
    // The control: the SAME transaction with its witnesses intact passes, so
    // the refusal is about the signatures and not about the fixture.
    let ok = encode(&["--qr"], even()["raw_hex"].as_str().unwrap()).success();
    assert!(
        String::from_utf8_lossy(&ok.get_output().stdout).starts_with("tx:"),
        "the honest form still produces a record"
    );
}

// ── The pipeline invariant ───────────────────────────────────────────────────

/// **THE PIPELINE INVARIANT** (spec §1.1, §7): `mt` contributes NOTHING to
/// stdout on any failure path.
///
/// `fish` reports a pipeline's status as the LAST command's — `false | true`
/// gives `status=0` — so a failed `mt encode` is invisible to the operator
/// unless its stdout is empty and `me sysw pack` therefore refuses.
#[test]
fn a_failing_run_contributes_nothing_to_stdout() {
    let cases: Vec<(&str, Vec<String>)> = vec![
        ("a retired flag", vec!["encode".into(), "--record".into()]),
        (
            "a file that does not exist",
            vec![
                "encode".into(),
                "--qr".into(),
                "--in".into(),
                "/nonexistent/tx.hex".into(),
            ],
        ),
        (
            "input that is not a transaction",
            vec!["encode".into(), "--qr".into()],
        ),
        // FIX_mt_argv_1130: a transaction on argv (§8.2f) is used as given and
        // succeeds, so it is no longer a failing case.
    ];
    for (name, args) in cases {
        let mut c = mt();
        c.args(args.iter());
        c.env("PATH", "/nonexistent");
        let a = c
            .write_stdin("not a transaction at all\n")
            .assert()
            .failure();
        assert!(
            a.get_output().stdout.is_empty(),
            "{name}: {} bytes reached stdout on a failing run — `fish` reports \
             only the LAST command's status, so this is how a failed encode \
             becomes an engraved plate",
            a.get_output().stdout.len()
        );
    }
}

// ── What the QR form says it made ───────────────────────────────────────────

/// **THE RAW FORM MUST NOT DESCRIBE THE ARTIFACT IT DID NOT MAKE.**
///
/// Found by regenerating `mnemonic-engrave`'s host journey against the new
/// verb and reading the transcript, which is the only place it is visible:
/// every unit test passed while `--qr` printed the whole `mt1`
/// apparatus. It emits ONE `tx:` record for a QR plate, and stderr said
///
/// - *"mt corrects up to 4 wrong CHARACTERS per string … strings 1-6 are 87"*
///   — BCH per-string correction, on an artifact carrying no `mt1` string;
/// - *"Type the strings back from the steel and run `mt verify`"* — you cannot
///   type a QR symbol back, and there are no strings on the plate;
/// - `CUT 6 strings, 522 characters` and `PREFIX all 6 strings begin mt1p64chqq9`;
/// - a legend reading `FORMAT: mt1 - github.com/bg002h/mnemonic-transaction` and *"on EACH plate, its number:
///   1/6, 2/6, … 6/6"* — for a job that produces one plate of a different kind.
///
/// Every one of those is an instruction for a **21-minute-per-plate,
/// irreversible** operation, and each names a different artifact than the one
/// on stdout. The strings are still computed (the pipeline builds them either
/// way); they are simply not what this run emitted.
#[test]
fn the_qr_form_does_not_describe_the_mt1_strings_it_did_not_emit() {
    let v = even();
    let raw_hex = v["raw_hex"].as_str().unwrap();
    let raw = encode(&["--qr"], raw_hex).success();
    let err = String::from_utf8_lossy(&raw.get_output().stderr).to_string();

    // Each of these is a claim about `mt1` strings. NONE may appear.
    for lie in [
        "corrects up to 4 wrong CHARACTERS",
        "typed-from-steel",
        "mt verify <",
        "mt1 - github.com/bg002h/mnemonic-transaction",
        "1/6",
        "CUT       6 strings",
        "PREFIX    all 6 strings",
        "strings 1-6 are 87",
    ] {
        assert!(
            !err.contains(lie),
            "the raw form printed {lie:?}, which describes the mt1 strings it \
             did NOT emit:\n{err}"
        );
    }

    // …and it must say what it DID make, and how to check it. `mt inspect`
    // over a scanned QR is the command the device's own post-cut screen names.
    assert!(err.contains("RECORD"), "say what was produced: {err}");
    assert!(
        err.contains("mt inspect"),
        "the post-cut check for a QR plate is `mt inspect` over what the \
         scanner hands back — `mt verify` reads mt1 strings: {err}"
    );

    // THE CONTROL, on the same fixture: the STRINGS form still says all of it,
    // so this is about the FORM and not about a block that was deleted. Bare
    // `mt encode` IS that form -- which is why `--chunks` was deleted.
    let chunks = encode(&[], raw_hex).success();
    let cerr = String::from_utf8_lossy(&chunks.get_output().stderr).to_string();
    for kept in [
        "corrects up to 4 wrong CHARACTERS",
        "typed-from-steel",
        "mt verify",
        "mt1 - github.com/bg002h/mnemonic-transaction",
        "1/6",
        "CUT       6 strings",
        "PREFIX    all 6 strings",
    ] {
        assert!(
            cerr.contains(kept),
            "the chunks form must keep {kept:?} — it DOES cut six strings:\n{cerr}"
        );
    }
    assert!(
        !cerr.contains("mt inspect"),
        "chunks are verified by typing back"
    );
}

/// The post-cut advice does not stop at the txid, which another signing shares: it
/// prints a command that compares every byte. The command is taken from stderr and run:
/// the scanned plate matches, and a scan with another signature under the same txid
/// does not.
#[test]
fn the_qr_advice_checks_the_signatures_too() {
    let v = even();
    let raw_hex = v["raw_hex"].as_str().unwrap();
    let ok = encode(&["--qr"], raw_hex).success();
    let err = String::from_utf8_lossy(&ok.get_output().stderr).to_string();
    let line = err
        .lines()
        .map(str::trim)
        .find(|l| l.contains("| mt verify --transaction"))
        .unwrap_or_else(|| panic!("no byte check in the post-cut advice: {err}"));
    assert_eq!(
        line,
        "mt encode --offline < scanned.hex | mt verify --transaction tx.psbt"
    );
    // The last byte of the signature's s, inside the witness.
    let mut other = raw_hex.to_string();
    let at = other.len() - 79;
    let c = if &other[at..=at] == "0" { "1" } else { "0" };
    other.replace_range(at..=at, c);
    for (scanned, code) in [(raw_hex, 0), (other.as_str(), 1)] {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("scanned.hex"), scanned).unwrap();
        std::fs::write(dir.path().join("tx.psbt"), raw_hex).unwrap();
        let out = std::process::Command::new("/bin/sh")
            .args(["-c", &line.replace("mt ", "\"$MT\" ")])
            .env("MT", assert_cmd::cargo::cargo_bin("mt"))
            .env("PATH", "/nonexistent")
            .current_dir(dir.path())
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        assert_eq!(out.status.code(), Some(code), "{err}");
        let last = err.trim_end().lines().last().unwrap().trim();
        assert_eq!(
            last.starts_with("--transaction matches"),
            code == 0,
            "{err}"
        );
    }
}

/// The symbol holds the raw transaction bytes, which `mt` does not read. A reader
/// that saves them is followed through the advice as printed: each command line,
/// in order. Where the advice gives no conversion, the bytes are saved under the
/// name its commands read.
#[test]
fn the_qr_advice_works_from_the_scanned_bytes() {
    let v = even();
    let raw_hex = v["raw_hex"].as_str().unwrap();
    let ok = encode(&["--qr"], raw_hex).success();
    let err = String::from_utf8_lossy(&ok.get_output().stderr).to_string();
    let commands: Vec<&str> = err
        .lines()
        .map(str::trim)
        .filter(|l| {
            ["umask ", "xxd ", "mt inspect"]
                .iter()
                .any(|c| l.starts_with(c))
                || l.contains("| mt ")
        })
        .collect();
    // The lines are typed into one shell, so an `umask` holds for the next.
    let umask = commands[0];
    assert_eq!(umask, "umask 077");
    let commands = &commands[1..];

    let dir = tempfile::tempdir().unwrap();
    let converts = commands.iter().any(|l| l.starts_with("xxd "));
    let saved = if converts {
        "scanned.bin"
    } else {
        "scanned.hex"
    };
    std::fs::write(dir.path().join(saved), hex(raw_hex)).unwrap();
    std::fs::write(dir.path().join("tx.psbt"), raw_hex).unwrap();

    let mut last = String::new();
    for line in commands {
        let typed = format!("{umask}\n{}", line.replace("mt ", "\"$MT\" "));
        let out = std::process::Command::new("/bin/sh")
            .args(["-c", &typed])
            .env("MT", assert_cmd::cargo::cargo_bin("mt"))
            // `xxd` is found here; the `mt` lines name the binary under test.
            .env(
                "PATH",
                if line.starts_with("xxd ") {
                    "/usr/bin:/bin"
                } else {
                    "/nonexistent"
                },
            )
            .current_dir(dir.path())
            .output()
            .unwrap();
        last = String::from_utf8_lossy(&out.stderr).to_string();
        assert_eq!(out.status.code(), Some(0), "{line}: {last}");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let made = std::fs::metadata(dir.path().join("scanned.hex")).unwrap();
        assert_eq!(made.permissions().mode() & 0o077, 0);
    }
    let last = last.trim_end().lines().last().unwrap().trim();
    assert!(last.starts_with("--transaction matches"), "{last}");
}

/// The advice says what `scanned.hex` is before the first command that reads it.
#[test]
fn the_qr_advice_names_the_conversion() {
    let ok = encode(&["--qr"], even()["raw_hex"].as_str().unwrap()).success();
    let err = String::from_utf8_lossy(&ok.get_output().stderr).to_string();
    // The block is wrapped, so the sentences are compared word by word.
    let words = err.split_whitespace().collect::<Vec<_>>().join(" ");
    let note = "SCAN the cut symbol with an ordinary QR reader. \
                The QR holds the raw transaction bytes. If your reader saves those \
                bytes, write them as hex first. The first line keeps other users from \
                reading the file: umask 077 xxd -p scanned.bin > scanned.hex \
                mt refuses the unconverted bytes; that refusal says nothing against \
                the plate. Then run: mt inspect --in scanned.hex";
    assert!(words.contains(note), "{err}");
    assert!(
        err.lines()
            .any(|l| l.trim() == "xxd -p scanned.bin > scanned.hex"),
        "the conversion is a command line of its own: {err}"
    );
}

/// The bearer warning about a redirected stdout names the right NOUN. It is
/// the same hazard either way — the artifact copies itself — but "the strings
/// just left this terminal" after emitting one record is the wording that
/// makes an operator look for six of something.
#[test]
fn the_redirected_warning_names_what_actually_left() {
    let v = even();
    let raw_hex = v["raw_hex"].as_str().unwrap();
    let raw = encode(&["--qr"], raw_hex).success();
    let err = String::from_utf8_lossy(&raw.get_output().stderr).to_string();
    assert!(err.contains("the record just left this terminal"), "{err}");
    // …and the BODY agrees with the subject. The first substitution left
    // "so the record went somewhere that keeps them".
    assert!(
        err.contains("the record went somewhere that keeps it"),
        "{err}"
    );
    assert!(
        !err.contains("keeps them"),
        "singular subject, singular body: {err}"
    );
    let chunks = encode(&[], raw_hex).success();
    let cerr = String::from_utf8_lossy(&chunks.get_output().stderr).to_string();
    assert!(
        cerr.contains("the strings just left this terminal"),
        "{cerr}"
    );
}

/// The §8.2h refusal names the artifact THAT RUN produced.
///
/// It said *"These **strings** ARE the engraving"* and *"stdout IS the
/// strings"* on a run that emitted one `tx:` record — the same defect class as
/// the block above, in the one message an operator meets while their file
/// already exists. Reached by the commonest divergence there is: `mt encode
/// --qr > rec.txt`, where `>` creates the file 0644 under the usual
/// umask.
///
/// **THE REMEDY HALF IS GONE, and that is P1 row 10 rather than a weakening.**
/// This test used to pin *"stdout IS the record"* and *"stdout IS the strings"*
/// — fragments of the sentence *"mt has no --out: stdout IS the strings, by
/// design (§3b)"*. §6b gave mt `--out`, so that sentence is now false; the
/// citation was false already, because §3b rules WHICH STREAM carries the
/// artifact and not whether a file channel exists. The form-specific noun
/// survives where it is still form-specific — in the MECHANISM — and the
/// remedy, which is the same four lines whatever was emitted, is asserted as
/// naming `--out` instead.
#[test]
fn the_world_readable_refusal_names_the_artifact_this_run_made() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let f = tmp_with(even()["raw_hex"].as_str().unwrap().as_bytes());

    // `std::process::Command`, not `assert_cmd`: the refusal under test is
    // about the MODE OF FD 1, so stdout has to be a real 0644 file.
    let out = |label: &str, extra: &[&str]| -> String {
        let sink = dir.path().join(format!("out{label}.txt"));
        let handle = std::fs::File::create(&sink).unwrap();
        std::fs::set_permissions(&sink, std::fs::Permissions::from_mode(0o644)).unwrap();
        let o = std::process::Command::new(assert_cmd::cargo::cargo_bin("mt"))
            .args(["encode", "--offline"])
            .args(extra.iter())
            .env("PATH", "/nonexistent")
            .arg("--in")
            .arg(f.path())
            .stdout(std::process::Stdio::from(handle))
            .stderr(std::process::Stdio::piped())
            .output()
            .unwrap();
        assert!(
            !o.status.success(),
            "{label}: §8.2h must refuse a 0644 stdout"
        );
        assert_eq!(
            std::fs::metadata(&sink).unwrap().len(),
            0,
            "{label}: a refusal must leave no artifact"
        );
        String::from_utf8_lossy(&o.stderr).into_owned()
    };

    let raw = out("qr", &["--qr"]);
    assert!(raw.contains("§8.2h"), "{raw}");
    assert!(raw.contains("This record IS the engraving"), "{raw}");
    assert!(
        !raw.contains("These strings ARE"),
        "the raw form emitted ONE record, not strings: {raw}"
    );
    assert!(
        raw.contains("--out <FILE>"),
        "the remedy names the channel that creates the file 0600: {raw}"
    );

    // THE CONTROL: the strings form keeps the plural, because it is true there.
    let chunks = out("strings", &[]);
    assert!(
        chunks.contains("These strings ARE the engraving"),
        "{chunks}"
    );
    assert!(
        !chunks.contains("This record IS"),
        "and the strings form must not claim a record: {chunks}"
    );
}

// ── `--qr`: one flag, after the record family collapsed ──────────────────────

/// **`--qr` IS the SeedHammer path.** `tx:` + the transaction's hex and nothing
/// else, asserted as one string equality: a framed record would satisfy every
/// `contains` check here and still be the retired format.
#[test]
fn the_qr_form_is_the_prefix_and_the_transaction_hex_and_nothing_else() {
    let v = even();
    let raw_hex = v["raw_hex"].as_str().unwrap();
    let a = encode(&["--qr"], raw_hex).success();
    let out = String::from_utf8_lossy(&a.get_output().stdout).to_string();
    assert_eq!(
        out,
        format!("tx:{raw_hex}\n"),
        "the record IS concatenation"
    );
    assert_eq!(out.lines().count(), 1, "ONE record, one line");
}

/// **The record family is GONE, not merely deprecated.** `--record` and
/// `--chunks` were no-ops on every input — `--chunks` re-emitted exactly what
/// bare `mt encode` already gives you, and `--record` gated a choice that no
/// longer has two sides. `--raw` was renamed to the flag an operator reached
/// for cold. Each must now be an UNKNOWN argument: a silently-accepted alias
/// would let a stale script keep running while meaning something else.
#[test]
fn the_retired_record_family_is_unknown_to_the_parser() {
    for dead in ["--record", "--raw", "--chunks"] {
        let a = encode(&[dead], even()["raw_hex"].as_str().unwrap()).failure();
        let err = String::from_utf8_lossy(&a.get_output().stderr).to_string();
        assert!(
            err.contains("unexpected argument") && err.contains(dead),
            "{dead} must be unknown to clap, not accepted: {err}"
        );
        assert!(a.get_output().stdout.is_empty(), "{dead}: stdout");
    }
}

/// `--qr` emits ONE record, so there are no strings to group or elide. Both
/// refusals were attached to `--record`; they must have followed the behaviour
/// to `--qr` rather than being dropped with the flag that used to carry them.
#[test]
fn the_qr_form_cannot_be_grouped_or_elided() {
    for extra in [vec!["--group-size", "4"], vec!["--elide-prefix"]] {
        let mut args = vec!["--qr"];
        args.extend(extra.iter());
        let a = encode(&args, even()["raw_hex"].as_str().unwrap()).failure();
        let err = String::from_utf8_lossy(&a.get_output().stderr).to_string();
        // NOT merely `contains("error:")` -- that is satisfied by `--qr` being
        // an unknown argument, so the assertion would pass in a world where the
        // conflict was never wired at all. Name the conflict.
        assert!(
            err.contains("cannot be used with") && err.contains("--qr"),
            "{args:?} must be refused as a CONFLICT with --qr: {err}"
        );
        assert!(a.get_output().stdout.is_empty(), "{args:?}: stdout");
    }
}

// ── F-252: the refusal must state the MODE, not assert reachability ──────────

/// **§8.2h checks a MODE and must not claim a FACT it never established.**
///
/// The guard is `fstat(1)` + `mode & 0o077`. POSIX requires search permission on
/// every directory in a path, so a 0644 file beneath a 0700 ancestor cannot be
/// opened by anyone else — and `$HOME` is 0700 on the operator's machine, which
/// makes *"readable by other users on this machine"* false for the commonest
/// destination there is. Measured 2026-08-25: a `mktemp -d` (0700) holding a
/// 0644 file is unreachable, and `mt` refused it anyway.
///
/// **The guard stays.** A 0644 file is a latent hazard the moment it is moved,
/// tarred, backed up, or its parent is chmod'd. Only the SENTENCE changes: say
/// what was measured, so the refusal does not cry wolf in the majority case and
/// train the operator to reach for `--allow-world-readable` by reflex.
#[test]
fn the_world_readable_refusal_states_the_mode_and_claims_no_more() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let f = tmp_with(even()["raw_hex"].as_str().unwrap().as_bytes());
    let sink = dir.path().join("out.txt");
    let handle = std::fs::File::create(&sink).unwrap();
    std::fs::set_permissions(&sink, std::fs::Permissions::from_mode(0o644)).unwrap();
    let o = std::process::Command::new(assert_cmd::cargo::cargo_bin("mt"))
        .args(["encode", "--offline", "--qr"])
        .env("PATH", "/nonexistent")
        .arg("--in")
        .arg(f.path())
        .stdout(std::process::Stdio::from(handle))
        .stderr(std::process::Stdio::piped())
        .output()
        .unwrap();
    assert!(!o.status.success(), "§8.2h must still refuse");
    let err = String::from_utf8_lossy(&o.stderr).to_string();

    assert!(
        err.contains("0644"),
        "it must name the mode it measured: {err}"
    );
    assert!(
        !err.contains("readable by other users on this machine"),
        "it must NOT assert reachability the guard never checked -- the \
         containing directory is 0700 here, so no other user can open this \
         file at all: {err}"
    );
    assert!(
        err.contains("a directory above it") || err.contains("directory above"),
        "and it must say what it did NOT check, so the operator can judge: {err}"
    );
}
