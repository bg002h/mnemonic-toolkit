//! §8.4 — the two fields, and the two failures the section was written to close.
//!
//! Both were present in the shipped binary until a spec-first review looked for
//! the code implementing them and found none. They are asserted here as
//! CONTRASTS — the same transaction with one field changed — because each
//! failure is a *wrong answer*, not a missing one, and a test that only checks
//! the right case passes against a tool that always says the same thing.

use assert_cmd::Command;
use bitcoin::consensus::{deserialize, serialize};
use std::io::Write;

/// `mt`, offline by default: no `bitcoin-cli` on the child's `PATH`, so a
/// machine with one never sends it fixture txids. A test that wants a node
/// names a stub with `--bitcoin-cli`.
fn mt() -> Command {
    let mut c = Command::cargo_bin("mt").unwrap();
    c.env("PATH", "/nonexistent");
    c
}

fn base_tx() -> bitcoin::Transaction {
    let p = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/p5_base.json");
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    let hex = v["raw_hex"].as_str().unwrap();
    let bytes: Vec<u8> = hex
        .as_bytes()
        .chunks(2)
        .map(|c| u8::from_str_radix(core::str::from_utf8(c).unwrap(), 16).unwrap())
        .collect();
    deserialize(&bytes).unwrap()
}

/// Encode a transaction offline and return the `LOCKTIME` row.
fn locktime_row(tx: &bitcoin::Transaction) -> String {
    use core::fmt::Write as _;
    let mut hex = String::new();
    for b in serialize(tx) {
        let _ = write!(hex, "{b:02x}");
    }
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(hex.as_bytes()).unwrap();
    f.flush().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(f.path(), std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    let out = mt()
        .env("PATH", "/nonexistent")
        .args(["encode", "--in"])
        .arg(f.path())
        .output()
        .unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    err.lines()
        .find(|l| l.starts_with("LOCKTIME"))
        .unwrap_or_else(|| panic!("no LOCKTIME row:\n{err}"))
        .to_string()
}

fn with_locktime(n: u32) -> bitcoin::Transaction {
    let mut tx = base_tx();
    tx.lock_time = bitcoin::absolute::LockTime::from_consensus(n);
    tx
}

fn all_inputs_final(mut tx: bitcoin::Transaction) -> bitcoin::Transaction {
    for i in &mut tx.input {
        i.sequence = bitcoin::Sequence(0xFFFF_FFFF);
    }
    tx
}

/// **A permanent falsehood.** `nLockTime = 1800000000` is a Unix TIMESTAMP —
/// 2027 — and reporting it as a block height names a block some thirty thousand
/// years out. A holder could reasonably read that as "never" and discard the
/// plate.
#[test]
fn a_timestamp_locktime_is_never_presented_as_a_height() {
    let row = locktime_row(&with_locktime(1_800_000_000));
    assert!(
        row.contains("LOCKED UNTIL 2027-"),
        "a timestamp was not rendered as a date: {row}"
    );
    assert!(
        !row.contains("1800000000"),
        "the raw timestamp leaked into the row as though it were a height: {row}"
    );
    assert!(
        !row.contains("BLOCK"),
        "a timestamp was presented as a block: {row}"
    );
}

/// The contrast, one value apart: just below the threshold it IS a height.
#[test]
fn a_value_below_the_threshold_is_a_height() {
    let row = locktime_row(&with_locktime(499_999_999));
    assert!(row.contains("LOCKED TO BLOCK 499999999"), "{row}");
    let row = locktime_row(&with_locktime(500_000_000));
    assert!(
        row.contains("LOCKED UNTIL"),
        "the threshold is exclusive on the wrong side: {row}"
    );
}

/// **False reassurance, which §8.4 calls the worst failure available here.**
/// `nLockTime` is enforced only if some input has `nSequence != 0xFFFFFFFF`; a
/// transaction with every input final ignores it, so reporting a lock would
/// describe a plate anyone can broadcast today as time-locked.
#[test]
fn a_locktime_no_input_enforces_is_reported_as_not_enforced() {
    let enforced = locktime_row(&with_locktime(96));
    let ignored = locktime_row(&all_inputs_final(with_locktime(96)));

    assert!(
        enforced.contains("LOCKED TO BLOCK 96"),
        "a non-final input must make the lock live: {enforced}"
    );
    assert!(
        ignored.contains("NOT ENFORCED (all inputs final)"),
        "a lock consensus will ignore was reported as a lock: {ignored}"
    );
    assert_ne!(
        enforced, ignored,
        "the nSequence field changed and the report did not"
    );
}

/// §8.4's spellings: five for `nLockTime`, plus `RELATIVE LOCK` (amended
/// 2026-11-25, bug hunt T1), and no other. The row is bound to the section's set,
/// and `mt` may not invent one — two `mt` versions would otherwise cut different
/// plates for one transaction, and a recoverer matching against documentation
/// would find neither.
#[test]
fn the_row_uses_only_the_ruled_spellings() {
    let rows = [
        locktime_row(&with_locktime(0)),
        locktime_row(&with_locktime(96)),
        locktime_row(&with_locktime(1_800_000_000)),
        locktime_row(&all_inputs_final(with_locktime(96))),
        locktime_row(&with_relative(0x0000_8000, 0)),
    ];
    for row in &rows {
        let body = row.trim_start_matches("LOCKTIME").trim();
        assert!(
            body.starts_with("NO TIMELOCK")
                || body.starts_with("RELATIVE LOCK ")
                || body.starts_with("LOCKED TO BLOCK ")
                || body.starts_with("LOCKED UNTIL ")
                || body.starts_with("nLockTime "),
            "a sixth spelling: {row}"
        );
        // §8.4 forbids a verdict: the report states facts and stops.
        for forbidden in ["SPENDABLE", "may be", "PASSED", "SAFE"] {
            assert!(
                !row.contains(forbidden),
                "the row rendered a verdict: {row}"
            );
        }
    }
    // mt-t1-nondiscriminating-row: the relative row takes the sixth spelling;
    // `NO TIMELOCK` would pass the list above.
    assert!(
        rows[4].contains("RELATIVE LOCK 32768 BLOCKS ON INPUT 0"),
        "{}",
        rows[4]
    );
    // `NO TIMELOCK`, that exact spelling, 11 characters, normative everywhere.
    assert_eq!("NO TIMELOCK".len(), 11);
}

/// A lock whose height is already behind this build's reference has no future
/// date to name, so §8.4 requires a warning rather than a past year.
#[test]
fn a_lock_below_the_reference_height_warns() {
    let tx = with_locktime(900_000);
    use core::fmt::Write as _;
    let mut hex = String::new();
    for b in serialize(&tx) {
        let _ = write!(hex, "{b:02x}");
    }
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(hex.as_bytes()).unwrap();
    f.flush().unwrap();
    let out = mt()
        .env("PATH", "/nonexistent")
        .args(["encode", "--in"])
        .arg(f.path())
        .output()
        .unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    let flat = err.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains("is BELOW this build's reference height 963759"),
        "no below-reference warning: {err}"
    );
    assert!(
        flat.contains("Treat it as spendable now"),
        "the warning must say what it means: {err}"
    );
    assert!(!err.contains("REFUSED"), "§8.4 says NEVER REFUSE: {err}");
}

/// Encode a transaction offline and return the whole `stderr`.
fn encode_stderr(tx: &bitcoin::Transaction) -> String {
    use core::fmt::Write as _;
    let mut hex = String::new();
    for b in serialize(tx) {
        let _ = write!(hex, "{b:02x}");
    }
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(hex.as_bytes()).unwrap();
    f.flush().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(f.path(), std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    let out = mt()
        .args(["encode", "--in"])
        .arg(f.path())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stderr).unwrap()
}

/// The `SUGGESTED LEGEND` block's lines, from the header to the first blank
/// line after the fields.
fn legend_lines(err: &str) -> Vec<String> {
    let start = err
        .lines()
        .position(|l| l.starts_with("SUGGESTED LEGEND"))
        .unwrap_or_else(|| panic!("no legend:\n{err}"));
    err.lines()
        .skip(start)
        .skip_while(|l| !l.contains("BEARER"))
        .take_while(|l| !l.trim().is_empty())
        .map(|l| l.trim().to_string())
        .collect()
}

fn with_relative(seq: u32, locktime: u32) -> bitcoin::Transaction {
    let mut tx = with_locktime(locktime);
    assert_eq!(tx.version, bitcoin::transaction::Version::TWO);
    for i in &mut tx.input {
        i.sequence = bitcoin::Sequence(seq);
    }
    tx
}

/// Bug hunt 2026-11-25 T1 (engrave E2). A pre-signed recovery spend through an
/// `older(32768)` path has `nLockTime = 0` and `nSequence = 0x00008000`: BIP-68
/// keeps it out of every block until 32,768 blocks after its input confirmed.
/// `mt` reported and suggested engraving `NO TIMELOCK`.
#[test]
fn bh1125_t1_a_bip68_relative_lock_is_never_engraved_no_timelock() {
    let err = encode_stderr(&with_relative(0x0000_8000, 0));
    let row = err.lines().find(|l| l.starts_with("LOCKTIME")).unwrap();
    assert!(
        row.contains("RELATIVE LOCK 32768 BLOCKS ON INPUT 0"),
        "the relative lock is not reported: {row}"
    );
    let legend = legend_lines(&err);
    assert!(
        legend
            .iter()
            .any(|l| l == "RELATIVE LOCK 32768 BLOCKS ON INPUT 0"),
        "the legend does not carry the relative lock: {legend:?}"
    );
    assert!(
        !err.contains("NO TIMELOCK"),
        "NO TIMELOCK printed for a relative-locked transaction:\n{err}"
    );

    // The contrast, one bit apart: the disable flag set, nothing locks.
    let err = encode_stderr(&with_relative(0x8000_8000, 0));
    assert!(
        legend_lines(&err).iter().any(|l| l == "NO TIMELOCK"),
        "{err}"
    );
    assert!(!err.contains("RELATIVE LOCK"), "{err}");
}

/// Both locks: the `nLockTime` row stays and the relative row follows it, on
/// the report and on the legend.
#[test]
fn bh1125_t1_absolute_and_relative_rows_both_print() {
    let err = encode_stderr(&with_relative(0x0040_0064, 96));
    let at = err.lines().position(|l| l.starts_with("LOCKTIME")).unwrap();
    let lines: Vec<&str> = err.lines().collect();
    assert!(lines[at].contains("LOCKED TO BLOCK 96"), "{}", lines[at]);
    assert!(
        lines[at + 1]
            .trim_start()
            .starts_with("RELATIVE LOCK 51200 SECONDS ON INPUT 0"),
        "{}",
        lines[at + 1]
    );
    let legend = legend_lines(&err);
    assert!(
        legend.iter().any(|l| l == "LOCKED TO BLOCK 96"),
        "{legend:?}"
    );
    assert!(
        legend
            .iter()
            .any(|l| l == "RELATIVE LOCK 51200 SECONDS ON INPUT 0"),
        "{legend:?}"
    );
}

/// `text` with every run of white space as one space.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// mt-t1-node-relative-answer: with no node, neither `encode`'s warning nor the
/// recovery-time one promises that a node answers for a relative lock. A
/// transaction without one reads as before.
#[test]
fn mt_t1_node_relative_answer_no_node_texts_do_not_promise() {
    let encode = flat(&encode_stderr(&with_relative(0x0000_0090, 0)));
    assert!(
        encode.contains(
            "how far away is the locktime, in real blocks? (nLockTime only: \
             mt does not check a relative lock, with a node or without)"
        ),
        "{encode}"
    );

    let inspect = |tx: &bitcoin::Transaction| {
        let f = hex_file(tx);
        let out = mt()
            .args(["inspect", "--in"])
            .arg(f.path())
            .output()
            .unwrap();
        flat(&String::from_utf8(out.stderr).unwrap())
    };
    let locked = inspect(&with_relative(0x0000_0090, 0));
    assert!(
        locked.contains(
            "(mt does not answer a relative lock, with a node or without: it does \
             not compare it with when the coin each input spends confirmed)"
        ),
        "{locked}"
    );
    assert!(
        locked.contains("TO RESOLVE ALL BUT THE RELATIVE LOCK, either:"),
        "{locked}"
    );
    assert!(!locked.contains("ALL FOUR"), "{locked}");

    let plain = inspect(&with_locktime(96));
    assert!(
        plain.contains("TO RESOLVE ALL FOUR AT ONCE, either:"),
        "{plain}"
    );
    assert!(!plain.contains("relative lock"), "{plain}");
    let plain = flat(&encode_stderr(&with_locktime(96)));
    assert!(!plain.contains("relative lock"), "{plain}");
}

/// `tx` as raw hex in a private file.
fn hex_file(tx: &bitcoin::Transaction) -> tempfile::NamedTempFile {
    use core::fmt::Write as _;
    let mut hex = String::new();
    for b in serialize(tx) {
        let _ = write!(hex, "{b:02x}");
    }
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(hex.as_bytes()).unwrap();
    f.flush().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(f.path(), std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    f
}

/// mt-t1-report-row-width: the report row still says which confirmation the
/// lock counts from, and is no wider than the rows around it.
#[test]
fn mt_t1_report_row_width_the_relative_row_is_short() {
    let row = locktime_row(&with_relative(0x0000_FFFF, 0));
    assert_eq!(
        row,
        "LOCKTIME  RELATIVE LOCK 65535 BLOCKS ON INPUT 0  after its coin confirms"
    );
    assert!(row.chars().count() <= 76, "{}: {row}", row.chars().count());
}

/// mt-t1-time-lock-wording: a 512-second lock is measured by the median time of
/// past blocks (BIP-68), and the report says so once, after the relative rows.
/// Block locks alone do not carry the line, and the legend never does.
#[test]
fn mt_t1_time_lock_wording_seconds_are_median_time() {
    const NOTE: &str = "SECONDS are measured by the median time of past blocks";
    let mut tx = with_relative(0x0040_0064, 0);
    assert!(tx.input.len() >= 2);
    tx.input[0].sequence = bitcoin::Sequence(0x0000_0090);
    let err = encode_stderr(&tx);
    let lines: Vec<&str> = err.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.starts_with("LOCKTIME"))
        .unwrap();
    assert!(
        lines[at + tx.input.len() - 1].contains("SECONDS ON INPUT"),
        "{err}"
    );
    assert_eq!(lines[at + tx.input.len()].trim(), NOTE, "{err}");
    // One line however many inputs are locked.
    assert_eq!(err.matches(NOTE).count(), 1, "{err}");
    assert!(
        !legend_lines(&err).iter().any(|l| l.contains("median")),
        "{err}"
    );

    let blocks_only = encode_stderr(&with_relative(0x0000_0090, 0));
    assert!(!blocks_only.contains("median"), "{blocks_only}");
}

/// mt-t1-json-relative-untested mt-t1-json-legend-shape: `--json` keeps the
/// legend as one string of newline-joined lines, and names each relative
/// lock's size by its unit, `blocks` or `seconds`.
#[test]
fn mt_t1_json_relative_untested_mixed_units_and_several_legend_lines() {
    let mut tx = with_relative(0x0040_0064, 1_383_520);
    assert_eq!(tx.input.len(), 2);
    tx.input[0].sequence = bitcoin::Sequence(0x0000_0090);
    let f = hex_file(&tx);
    let out = mt()
        .args(["inspect", "--json", "--in"])
        .arg(f.path())
        .output()
        .unwrap();
    let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        doc["locktime"],
        serde_json::json!({
            "legend": "LOCKED TO BLOCK 1383520 ~SUMMER 2034\n\
                       RELATIVE LOCK 144 BLOCKS ON INPUT 0\n\
                       RELATIVE LOCK 51200 SECONDS ON INPUT 1",
            "relative": [
                { "input": 0, "blocks": 144 },
                { "input": 1, "seconds": 51200 },
            ],
            "height": null,
            "mtp": null,
        })
    );
}
