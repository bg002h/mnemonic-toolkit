//! "Clean" means that every word of the card was compared.

use wc_codec::{decode, encode, EncodeOpts, SourceKind};

fn card(parity_words: usize) -> (Vec<u8>, Vec<&'static str>) {
    let payload: Vec<u8> = (0..73u8)
        .map(|i| i.wrapping_mul(37).wrapping_add(11))
        .collect();
    let opts = EncodeOpts {
        parity_words,
        ..Default::default()
    };
    let words = encode(SourceKind::Mk1Xpub, &payload, 8 * payload.len(), &opts).unwrap();
    (payload, words)
}

/// One wrong word at every position, for no, few and many parity words: the
/// card is refused, or the word is named with the right one.
#[test]
fn one_wrong_word_anywhere_is_refused_or_named() {
    for parity in [0, 4, 20] {
        let (payload, right) = card(parity);
        let clean = decode(&right).unwrap();
        assert_eq!(clean.payload, payload);
        assert!(clean.wrong_words.is_empty(), "{:?}", clean.wrong_words);
        let mut named = 0;
        for i in 0..right.len() {
            for other in ["zoo", "abandon"] {
                if right[i] == other {
                    continue;
                }
                let mut words = right.clone();
                words[i] = other;
                let Ok(d) = decode(&words) else { continue };
                assert_eq!(d.payload, payload, "parity {parity}, word {i}");
                let got: Vec<_> = d
                    .wrong_words
                    .iter()
                    .map(|w| (w.position, w.given.as_deref(), w.correct.as_deref()))
                    .collect();
                assert_eq!(
                    got,
                    [(i + 1, Some(other), Some(right[i]))],
                    "parity {parity}, word {i}"
                );
                named += 1;
            }
        }
        // The ledger and the stop sign at least, and the parity with them.
        assert!(named >= 2 * (parity + 2), "parity {parity}: {named}");
    }
}

/// A word too few or too many, wherever the card still decodes.
#[test]
fn a_word_too_few_or_too_many_is_named() {
    let (_, right) = card(20);
    let (mut few, mut many) = (0, 0);
    for i in 0..right.len() {
        let mut words = right.clone();
        words.remove(i);
        if let Ok(d) = decode(&words) {
            // Among equal neighbours the first or the last may be the lost one.
            assert_eq!(d.wrong_words.len(), 1, "word {i}: {:?}", d.wrong_words);
            assert_eq!(d.wrong_words[0].given, None);
            assert_eq!(d.wrong_words[0].correct.as_deref(), Some(right[i]));
            few += 1;
        }
        let mut words = right.clone();
        words.insert(i, "zoo");
        if let Ok(d) = decode(&words) {
            assert_eq!(d.wrong_words.len(), 1, "word {i}: {:?}", d.wrong_words);
            assert_eq!(d.wrong_words[0].given.as_deref(), Some("zoo"));
            assert_eq!(d.wrong_words[0].correct, None);
            many += 1;
        }
    }
    assert!(few > 0 && many > 0, "{few} {many}");
}

/// A card cut off at its end: the lost words are named, and no other word is
/// called wrong.
#[test]
fn a_card_cut_off_names_only_the_lost_words() {
    let (payload, right) = card(20);
    for lost in 1..=20 {
        let left = right.len() - lost;
        let d = decode(&right[..left]).unwrap();
        assert_eq!(d.payload, payload);
        let got: Vec<_> = d
            .wrong_words
            .iter()
            .map(|w| (w.position, w.given.as_deref(), w.correct.as_deref()))
            .collect();
        let want: Vec<_> = (left..right.len())
            .map(|i| (i + 1, None, Some(right[i])))
            .collect();
        assert_eq!(got, want, "{lost} lost");
    }
}
