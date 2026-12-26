//! `word-card --decode` names every word of the card that is wrong.
//!
//! Wrong words in the parity part used to go unseen: with 10 of 20 parity words
//! wrong the report said `erasures_filled: 0`, exit 0. The holder keeps a card
//! that looks whole and has lost its reserve.

#![allow(missing_docs)]

use assert_cmd::Command;
use serde_json::Value;

/// The `abandon ... about` seed's bip84 key card (public).
const MK1: &str = "mk1pppv6epqpcqjfn5hrpeutks2qvzg3vs70mejhk622ws2kgdemj2cd8zwj2skzx2wq0qw70l4q99vdyh5x0z8v4yslsp8qfq9m5rv830gej4l mk1pppv6epp0f30mtxzd65mvwcur9usdatwuqvq6z70r9nwrgk6xn6l8gy6nv9ntxxnk03cwradr3dwn";

fn word_card(args: &[&str]) -> (String, String, i32) {
    let a = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("word-card")
        .args(args)
        .assert();
    let o = a.get_output();
    (
        String::from_utf8(o.stdout.clone()).unwrap(),
        String::from_utf8(o.stderr.clone()).unwrap(),
        o.status.code().unwrap(),
    )
}

/// The words of a card with 20 parity words.
fn card() -> Vec<String> {
    let (out, err, code) = word_card(&["--from", MK1, "--parity-words", "20", "--json"]);
    assert_eq!(code, 0, "{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let words = v["cards"][0]["words"].as_array().unwrap().iter();
    words.map(|w| w.as_str().unwrap().to_string()).collect()
}

fn other(word: &str) -> &'static str {
    if word == "zoo" {
        "zone"
    } else {
        "zoo"
    }
}

/// `--decode` of `words`: the text and the JSON answer.
fn decode(words: &[String]) -> ((String, String, i32), (Value, i32)) {
    let words = words.join(" ");
    let text = word_card(&["--decode", &words]);
    let (json, _, code) = word_card(&["--decode", "--json", &words]);
    (text, (serde_json::from_str(&json).unwrap(), code))
}

#[test]
fn a_whole_card_has_no_wrong_words() {
    let ((out, err, code), (json, json_code)) = decode(&card());
    assert_eq!((code, json_code), (0, 0), "{err}");
    assert!(out.contains("\nwrong_words: 0\n"), "{out}");
    assert_eq!(json["wrong_words"], serde_json::json!([]));
    assert!(!err.contains("wrong"), "{err}");
}

/// Ten of the twenty parity words are wrong: each is named, with the word the
/// card should have, and the exit code says "repaired" (16).
#[test]
fn wrong_parity_words_are_named() {
    let right = card();
    let mut words = right.clone();
    let end = words.len() - 2; // the stop sign is the last two
    let damaged: Vec<usize> = (end - 20..end - 10).collect();
    for &i in &damaged {
        words[i] = other(&right[i]).to_string();
    }
    let ((out, err, code), (json, json_code)) = decode(&words);
    assert_eq!((code, json_code), (16, 16), "{out}{err}");
    assert!(out.contains("\nwrong_words: 10\n"), "{out}");
    let listed = json["wrong_words"].as_array().unwrap();
    assert_eq!(listed.len(), 10, "{json}");
    for (row, &i) in listed.iter().zip(&damaged) {
        let want = serde_json::json!({
            "position": i + 1, "given": other(&right[i]), "correct": right[i],
        });
        assert_eq!(row, &want);
        let line = format!(
            "  word {}: `{}` should be `{}`\n",
            i + 1,
            other(&right[i]),
            right[i]
        );
        assert!(out.contains(&line), "{line}{out}");
    }
    assert!(err.contains("10 words of this card are wrong"), "{err}");
    assert!(err.contains("stamp the card again"), "{err}");
}

/// A word left out and a lost end are named too.
#[test]
fn missing_words_are_named() {
    let right = card();
    let mut words = right.clone();
    let lost = right.len() - 30; // among the data words
    words.remove(lost);
    let ((out, err, code), _) = decode(&words);
    assert_eq!(code, 16, "{out}{err}");
    assert!(out.contains("wrong_words: "), "{out}");
    assert!(
        out.contains(&format!("is missing: `{}`\n", right[lost])),
        "{out}"
    );

    let short = &right[..right.len() - 5];
    let ((out, err, code), _) = decode(short);
    assert_eq!(code, 16, "{out}{err}");
    assert!(out.contains("truncated: true\n"), "{out}");
    assert!(out.contains("\nwrong_words: 5\n"), "{out}");
    let last = format!(
        "  word {} is missing: `{}`\n",
        right.len(),
        right[right.len() - 1]
    );
    assert!(out.contains(&last), "{last}{out}");
}

/// The plates of a RAID array: the plate and its wrong words.
#[test]
fn wrong_words_of_a_raid_plate_are_named() {
    const MK2: &str = "mk1ppk3jvpqpcq5jxya3kux3r03qvzg3vs7afghae0rhwz39k4sk9ejeku6jn6z5ng97tlv6kn0ru5kswgtdzmrgpk7l5pz7jnhar28lzzhj9sy mk1ppk3jvpp450k4vmqvakpywv7pkdanhr5g2a605szqzpgggzzg55fzuu4zj6xfsn20zn5wmf608vjn";
    let (out, err, code) = word_card(&[
        "--from",
        MK1,
        "--from",
        MK2,
        "--raid",
        "1",
        "--parity-words",
        "8",
        "--json",
    ]);
    assert_eq!(code, 0, "{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let mut plates: Vec<Vec<String>> = Vec::new();
    for plate in v["cards"].as_array().unwrap() {
        let words = plate["words"].as_array().unwrap().iter();
        plates.push(words.map(|w| w.as_str().unwrap().to_string()).collect());
    }
    let at = plates[1].len() - 3;
    let right = plates[1][at].clone();
    plates[1][at] = other(&right).to_string();
    let joined: Vec<String> = plates.iter().map(|p| p.join(" ")).collect();
    let mut args = vec!["--decode"];
    for plate in &joined {
        args.extend(["--decode-plate", plate]);
    }
    let (out, err, code) = word_card(&args);
    assert_eq!(code, 16, "{out}{err}");
    let line = format!(
        "  plate given 2, word {}: `{}` should be `{right}`\n",
        at + 1,
        other(&right)
    );
    assert!(out.contains(&line), "{line}{out}");
    args.push("--json");
    let (out, _, code) = word_card(&args);
    assert_eq!(code, 16);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        v["wrong_words"],
        serde_json::json!([{
            "plate_given": 2, "position": at + 1, "given": other(&right), "correct": right,
        }])
    );
}
