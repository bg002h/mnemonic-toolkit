//! The set number comes from the wtxid, so it covers the signing data: two signings
//! of one transaction have two prefixes, a string of the one is refused in the set of
//! the other, and so is a wrong BCH correction in a signature.

use assert_cmd::Command;
use serde_json::Value;

fn fixture() -> Value {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/two_signings.json"
    );
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

/// `mt` without a node; returns the exit code and stderr in one line of words.
fn mt(args: &[&str], input: &str) -> (i32, String) {
    let o = Command::cargo_bin("mt")
        .unwrap()
        .env("PATH", "/nonexistent")
        .args(args)
        .write_stdin(input.to_owned())
        .output()
        .unwrap();
    let err = String::from_utf8(o.stderr).unwrap();
    let words: Vec<&str> = err.split_whitespace().collect();
    (o.status.code().unwrap(), words.join(" "))
}

#[test]
fn verify_says_that_it_did_not_check_the_signatures() {
    let f = fixture();
    let (code, err) = mt(&["verify"], &strings(&f["strings_12"]).join("\n"));
    assert_eq!(code, 0, "{err}");
    assert!(
        err.contains("signatures not checked: no bitcoind reachable."),
        "{err}"
    );
}

/// A set of the other signing is whole; only the file shows that it is not the one
/// that was engraved. One string of it in this set is refused without the file.
#[test]
fn verify_with_the_transaction_finds_the_other_signing() {
    let f = fixture();
    let set = strings(&f["strings_12"]);
    let mut file = tempfile::NamedTempFile::new().unwrap();
    std::io::Write::write_all(&mut file, f["hex_12"].as_str().unwrap().as_bytes()).unwrap();
    let path = file.path().to_str().unwrap().to_owned();
    let (code, err) = mt(&["verify", "--transaction", &path], &set.join("\n"));
    assert_eq!(code, 0, "{err}");
    let other = strings(&f["strings_13"]);
    let (code, err) = mt(&["verify", "--transaction", &path], &other.join("\n"));
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains("the signing data (the witness) differs"),
        "{err}"
    );
    let mut mixed = set.clone();
    mixed[6].clone_from(&other[6]);
    let (code, err) = mt(&["verify"], &mixed.join("\n"));
    assert_eq!(code, 2, "{err}");
}

#[test]
fn encode_names_the_check_of_every_byte_for_the_string_plate() {
    let f = fixture();
    let (code, err) = mt(&["encode", "--offline"], f["hex_12"].as_str().unwrap());
    assert_eq!(code, 0, "{err}");
    assert!(
        err.contains("mt verify --transaction tx.psbt < typed-from-steel.txt"),
        "{err}"
    );
    assert!(
        err.contains("That checks every byte, the signatures included, against the set number"),
        "{err}"
    );
}

/// `s` with `n` wrong characters in its data.
fn damage(s: &str, n: usize) -> String {
    let mut c: Vec<u8> = s.bytes().collect();
    for k in 0..n {
        let at = 20 + 7 * k;
        c[at] = if c[at] == b'q' { b'p' } else { b'q' };
    }
    String::from_utf8(c).unwrap()
}

/// The plate is right and five characters were typed wrong. "Re-cut it" alone
/// would have a good plate cut again from a wrong string.
#[test]
fn at_the_limit_the_string_is_read_again_before_it_is_cut_again() {
    let f = fixture();
    let mut set = strings(&f["strings_12"]);
    set[6] = f["five_wrong"].as_str().unwrap().to_owned();
    let (code, err) = mt(&["verify"], &set.join("\n"));
    assert_eq!(code, 18, "the wrong string is found: {err}");
    // Four wrong characters are put right, and the advice stands.
    set[6] = damage(&strings(&f["strings_12"])[6], 4);
    for verb in ["verify", "decode"] {
        let (code, err) = mt(&[verb], &set.join("\n"));
        assert_eq!(code, 16, "{err}");
        let again = err.find("FIRST read every string marked NO MARGIN LEFT from the steel again");
        let cut = err.find("Re-cut it.");
        assert!(again.is_some(), "{verb}: {err}");
        assert!(again < cut, "{verb}: {err}");
        assert!(err.contains("KEEP the old plate"), "{verb}: {err}");
    }
}
