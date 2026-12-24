//! `slip39 combine` with more shares than are needed.
//!
//! SLIP-0039 wants exactly the threshold ("their count MUST be equal"), so a
//! surplus stays refused. The refusal used to call it "insufficient shares:
//! need 2, got 3", and a stray share of another group "need 3, got 1", which
//! sends an heir looking for shares that are not needed.

#![allow(missing_docs)]

use assert_cmd::Command;

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn slip39(args: &[&str]) -> (String, String, i32) {
    let a = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["--allow-argv-secret", "slip39"])
        .args(args)
        .assert();
    let o = a.get_output();
    (
        String::from_utf8(o.stdout.clone()).unwrap(),
        String::from_utf8(o.stderr.clone()).unwrap(),
        o.status.code().unwrap(),
    )
}

/// The shares of `--group ...`, in print order (group by group).
fn split(group_threshold: &str, groups: &[&str]) -> Vec<String> {
    let from = format!("phrase={PHRASE}");
    let mut args = vec![
        "split",
        "--from",
        &from,
        "--group-threshold",
        group_threshold,
    ];
    for g in groups {
        args.extend(["--group", g]);
    }
    let (out, err, code) = slip39(&args);
    assert_eq!(code, 0, "{err}");
    let lines = out.lines().filter(|l| l.split_whitespace().count() >= 20);
    lines.map(|l| l.trim().to_string()).collect()
}

fn combine(shares: &[&String]) -> (String, String, i32) {
    let mut args = vec!["combine", "--to", "phrase"];
    for s in shares {
        args.extend(["--share", s]);
    }
    slip39(&args)
}

fn assert_too_many(shares: &[&String], keep: &[usize], say: &str) {
    let (out, err, code) = combine(shares);
    assert_eq!((out.as_str(), code), ("", 2), "{err}");
    assert!(err.contains("slip39 combine: too many shares"), "{err}");
    assert!(err.contains(say), "{err}");
    assert!(!err.contains("insufficient"), "{err}");
    // What it says to do works.
    let kept: Vec<&String> = keep.iter().map(|i| shares[i - 1]).collect();
    let (out, err, code) = combine(&kept);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains(PHRASE), "{out}");
}

#[test]
fn all_shares_of_a_group_are_too_many() {
    let s = split("1", &["3,2"]);
    assert_eq!(s.len(), 3);
    assert_too_many(&[&s[0], &s[1], &s[2]], &[1, 2], "give only shares 1 and 2");
}

#[test]
fn a_stray_share_beside_a_complete_group_is_too_many() {
    let s = split("1", &["3,2", "5,3"]);
    assert_eq!(s.len(), 8);
    // One share of group 1 first, then two of group 0.
    assert_too_many(&[&s[3], &s[0], &s[1]], &[2, 3], "give only shares 2 and 3");
}

#[test]
fn a_whole_group_too_many() {
    let s = split("2", &["3,2", "3,2", "3,2"]);
    let given = [&s[0], &s[1], &s[3], &s[4], &s[6], &s[7]];
    assert_too_many(&given, &[1, 2, 3, 4], "give only shares 1, 2, 3 and 4");
}

/// Where shares really are missing, the message names that group and not one
/// with a surplus.
#[test]
fn a_surplus_does_not_hide_the_group_that_is_short() {
    let s = split("2", &["3,2", "3,2"]);
    let (out, err, code) = combine(&[&s[0], &s[1], &s[2], &s[3]]);
    assert_eq!((out.as_str(), code), ("", 2), "{err}");
    assert!(
        err.contains("insufficient shares for group 1: need 2, got 1"),
        "{err}"
    );
}

/// Help and manual promised that more shares than needed work.
#[test]
fn help_says_exactly() {
    let (out, _, code) = slip39(&["combine", "--help"]);
    assert_eq!(code, 0);
    assert!(!out.contains('≥'), "{out}");
    assert!(out.contains("exactly as many"), "{out}");
}
