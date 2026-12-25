//! Daybreak ms-1 (design/SPEC_daybreak_ms1.md, test file K): owned secret buffers and codec errors.

use ms_codec::{combine_shares, correct_checksum, decode_with_correction, encode, Error, Payload};
use zeroize::Zeroizing;

/// T29 (spec 1.4), plan row P1-01. Mutants: `derive(Debug)` kept on `Payload`; only Entr redacted;
/// a length printed.
#[test]
fn private_types_have_structural_debug_only() {
    let entr = Payload::Entr(vec![170; 16]);
    assert_eq!(
        format!("{entr:?}"),
        r#"Payload { kind: Entr, bytes: "[REDACTED]" }"#
    );
    let mnem = Payload::Mnem {
        language: 1,
        entropy: vec![170; 16],
    };
    assert_eq!(
        format!("{mnem:?}"),
        r#"Payload { kind: Mnem, bytes: "[REDACTED]" }"#
    );
    let preimage = Payload::Preimage(Zeroizing::new([170; 32]));
    assert_eq!(
        format!("{preimage:?}"),
        r#"Payload { kind: Preimage, bytes: "[REDACTED]" }"#
    );
    for value in [entr, mnem, preimage] {
        for text in [
            format!("{value:?}"),
            format!("{value:#?}"),
            format!("{:?}", Ok::<_, ()>(value.clone())),
        ] {
            assert!(!text.contains("170"), "{text}");
            assert!(text.contains("REDACTED"), "{text}");
        }
        // The codex32 `Parts` view of the card the value encodes.
        let wire = encode(value.kind().single_tag(), &value).unwrap();
        let string = ms_codec::codex32::Codex32String::from_string(wire.clone()).unwrap();
        let parts = string.parts();
        for text in [format!("{parts:?}"), format!("{parts:#?}")] {
            assert!(text.contains(r#"data: "[REDACTED]""#), "{text}");
            assert!(!text.contains(&wire[9..17]), "{text}");
        }
    }
}

/// T30 (spec 1.5), plan row P1-02. Mutants: `into_entropy` returns the bytes only; copies the buffer
/// (the pointer changes); `Some((bytes, Some(0)))` for Entr.
#[test]
fn transferring_mnemonic_entropy_preserves_the_wiping_allocation() {
    fn wiping<T: zeroize::ZeroizeOnDrop>() {}
    wiping::<Payload>();

    let entr = Payload::Entr(vec![9; 16]);
    let ptr = entr.as_bytes().as_ptr();
    assert!(entr.clone().into_preimage().is_none());
    let (bytes, language) = entr.into_entropy().unwrap();
    assert_eq!(ptr, bytes.as_ptr());
    assert_eq!(bytes.as_slice(), &[9; 16]);
    assert_eq!(language, None);

    let mnem = Payload::Mnem {
        language: 1,
        entropy: vec![9; 16],
    };
    let ptr = mnem.as_bytes().as_ptr();
    assert!(mnem.clone().into_preimage().is_none());
    let (bytes, language) = mnem.into_entropy().unwrap();
    assert_eq!(ptr, bytes.as_ptr());
    assert_eq!(bytes.as_slice(), &[9; 16]);
    assert_eq!(language, Some(1));

    let preimage = Payload::Preimage(Zeroizing::new([1; 32]));
    assert!(preimage.clone().into_entropy().is_none());
    let owned = preimage.into_preimage().unwrap();
    assert_eq!(&owned[..], &[1u8; 32]);
}

/// The zero card `<C>`, the Japanese Mnem card `<JA>` and the hashlock plate `<PL>` of the spec notation.
const ZERO_CARD: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
const JA_PLUS_X: &str = "ms10entrsqgqsqqqqqqqqqqqqqqqqqxqqqqqqqqj9tawneveyd9j";
const PL_PLUS_X: &str =
    "ms10hashsqvqqqqqqqqqqqqqqqqqqqqqqqqqqqqqxqqqqqqqqqqqqqqqqqqqqqqhw8rk80wzr5sk";
const SHARE_50: &str = "ms12j22wq7f3qw66rtt202q3w2dlsfg5x0znh87ch7e7k2pxdm";
const TEN_LENGTHS: &[usize] = &[50, 51, 56, 58, 62, 64, 69, 70, 75, 77];

/// T36 plan leg (spec 1.12), plan row P2-02: the HRP is checked in the codec, before interpolation.
/// Mutant: the check lives in the CLI only (the codec still interpolates and returns the payload).
#[test]
fn combine_shares_names_a_non_ms_hrp() {
    let shares = [
        "xx12vs67qr23cz7seneqty0qstjpc47ywkmmwf4vc2s4z6vcge".to_string(),
        "xx12vs67psmxd8y36p6qvwzq3vkhdgyw4caa4dknw9znum06mk".to_string(),
    ];
    match combine_shares(&shares) {
        Err(Error::WrongHrp { got }) => assert_eq!(got, "xx"),
        other => panic!("expected WrongHrp {{ got: \"xx\" }}, got {other:?}"),
    }
}

/// Spec 1.18, plan row P2-12. Mutant: the codec Display left at the base sentence
/// (`... no preimage was produced`).
#[test]
fn randomness_unavailable_display_is_the_shared_sentence() {
    assert_eq!(
        Error::RandomnessUnavailable.to_string(),
        "the OS random source is unavailable. No result was produced"
    );
}

/// T70 leg (spec 1.15, MS1-W4), plan row P2-18. Mutants: `TooManyErrors` kept; `allowed` taken
/// from the string's length class instead of its kind; the list chosen by the wrong prefix byte.
#[test]
fn correct_checksum_names_no_card_length() {
    // `<C>` with an `x` before its last character (51), and `<C>` less its last character (49).
    let mut c51 = ZERO_CARD.to_string();
    c51.insert(ZERO_CARD.len() - 1, 'x');
    let c49 = ZERO_CARD[..ZERO_CARD.len() - 1].to_string();
    // `<C>` with its 10th character set to `z` and its last character removed (49): a prefix that
    // does not read, so the ten lengths.
    let mut odd = ZERO_CARD[..ZERO_CARD.len() - 1].to_string();
    odd.replace_range(9..10, "z");
    // The 50-character share with its last character removed (49).
    let share49 = SHARE_50[..SHARE_50.len() - 1].to_string();

    let cases: [(&str, usize, &[usize]); 6] = [
        (&c51, 51, &[50, 56, 62, 69, 75]),
        (&c49, 49, &[50, 56, 62, 69, 75]),
        (JA_PLUS_X, 52, &[51, 58, 64, 70, 77]),
        (PL_PLUS_X, 76, &[75]),
        (&share49, 49, TEN_LENGTHS),
        (&odd, 49, TEN_LENGTHS),
    ];
    for (input, got, allowed) in cases {
        assert_eq!(input.len(), got, "fixture length: {input}");
        let list = match allowed {
            [only] => only.to_string(),
            [init @ .., last] => format!(
                "{} or {last}",
                init.iter()
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            [] => unreachable!(),
        };
        let text = format!(
            "{got} characters is not a length this card can have ({list}): a character is extra or missing (look for a correction mark)"
        );
        match correct_checksum(input) {
            Err(e @ Error::NoCardLength { .. }) => {
                assert!(
                    matches!(&e, Error::NoCardLength { got: g, allowed: a } if *g == got && *a == allowed),
                    "{input}: {e:?}"
                );
                assert_eq!(e.to_string(), text, "{input}");
            }
            other => panic!("{input}: expected NoCardLength, got {other:?}"),
        }
        match decode_with_correction(input) {
            Err(e @ Error::NoCardLength { .. }) => assert_eq!(e.to_string(), text, "{input}"),
            other => panic!("{input}: expected NoCardLength, got {other:?}"),
        }
    }
}

/// T44 (spec 1.16), plan row P4-03. Mutants: an erasure whose true symbol was zero reported as
/// unchanged; a `?` treated as a substitution; nine `?` accepted; a `?` plus a substitution accepted.
#[test]
fn erasures_are_explicit_even_when_the_missing_symbol_was_zero() {
    for len in [16, 20, 24, 28, 32] {
        for p in [
            Payload::Entr(vec![0; len]),
            Payload::Mnem {
                language: 3,
                entropy: vec![0; len],
            },
        ] {
            let card = encode(ms_codec::Tag::ENTR, &p).unwrap();
            for k in 1..=8 {
                let mut damaged = card.to_uppercase().into_bytes();
                let last = damaged.len() - 1;
                for &pos in &[10, 3, 7, 12, 19, 22, last - 2, last][..k] {
                    damaged[pos] = b'?';
                }
                let damaged = String::from_utf8(damaged).unwrap();
                let (fixed, changes) = correct_checksum(&damaged).unwrap();
                assert_eq!(fixed, card);
                assert_eq!(changes.len(), k);
                assert!(changes.iter().all(|e| e.was == '?'));
                assert!(changes.windows(2).all(|p| p[0].position < p[1].position));
                assert_eq!(decode_with_correction(&damaged).unwrap().1, p);
            }
            let mut excess = card.clone();
            excess.replace_range(10..19, "?????????");
            assert!(correct_checksum(&excess).is_err());
            let mut mixed = card;
            mixed.replace_range(
                10..12,
                if mixed.as_bytes()[11] == b'p' {
                    "?q"
                } else {
                    "?p"
                },
            );
            assert!(correct_checksum(&mixed).is_err());
        }
    }
}

/// Row ms-bh1125-correct-checksum-length: `Ok` from `correct_checksum` means a string of a card
/// length. `decode_with_correction` keeps its own refusals.
#[test]
fn ms_bh1125_correct_checksum_length() {
    use ms_codec::codex32::{Codex32String, Fe};
    // A valid codeword of 53 characters: no ms1 secret has that length.
    let s = Codex32String::from_seed("ms", 0, "entr", Fe::S, &[0u8; 19])
        .unwrap()
        .to_string();
    assert!(
        ![50, 51, 56, 58, 62, 64, 69, 70, 75, 77].contains(&s.len()),
        "{}",
        s.len()
    );
    let mut damaged = s.clone();
    damaged.replace_range(20..21, "p");
    for input in [&s, &damaged] {
        match correct_checksum(input) {
            Err(Error::NoCardLength { got, allowed }) => {
                assert_eq!(got, s.len());
                assert_eq!(allowed, ms_codec::decode::ALL_CARD_LENGTHS);
            }
            other => panic!("expected NoCardLength, got {other:?}"),
        }
        assert!(
            !matches!(decode_with_correction(input), Err(Error::NoCardLength { allowed, .. }) if allowed == ms_codec::decode::ALL_CARD_LENGTHS),
            "decode_with_correction keeps decode's own refusal"
        );
    }
}
