//! A character that cannot be read on the steel is typed as `?`. The code puts up to
//! 4 such places in a string right, so `mt` must not call the plate past repair, and
//! must say what to type. The advice is followed here to the letter.

use assert_cmd::Command;
use serde_json::Value;

fn fixture() -> Value {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/two_signings.json"
    );
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn mt(verb: &str, input: &str) -> (i32, String, String) {
    let o = Command::cargo_bin("mt")
        .unwrap()
        .env("PATH", "/nonexistent")
        .arg(verb)
        .write_stdin(input.to_owned())
        .output()
        .unwrap();
    let err = String::from_utf8(o.stderr).unwrap();
    let words: Vec<&str> = err.split_whitespace().collect();
    (
        o.status.code().unwrap(),
        String::from_utf8(o.stdout).unwrap(),
        words.join(" "),
    )
}

#[test]
fn an_unread_character_is_not_called_past_repair() {
    let f = fixture();
    let set: Vec<String> = serde_json::from_value(f["strings_12"].clone()).unwrap();
    // String 7, and the last one, which is shorter than the others.
    for (n, places) in [(6, &[40][..]), (6, &[20, 40, 41, 70][..]), (15, &[41][..])] {
        let mut typed = set.clone();
        for &p in places {
            typed[n].replace_range(p..=p, "?");
        }
        let typed = typed.join("\n");
        for verb in ["verify", "decode", "repair"] {
            let (code, _, err) = mt(verb, &typed);
            assert_eq!(code, 2, "{verb}: {err}");
            assert!(!err.contains("past what BCH can repair"), "{verb}: {err}");
            assert!(
                err.contains("type any letter of the strings in its place, for example q"),
                "{verb}: {err}"
            );
        }
        // Done as printed.
        let (code, out, err) = mt("decode", &typed.replace('?', "q"));
        assert_eq!(code, 16, "{err}");
        assert_eq!(out.trim(), f["hex_12"].as_str().unwrap(), "{err}");
    }
}
