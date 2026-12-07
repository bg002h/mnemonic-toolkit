//! ms-codex32-error-debug-full-string: the vendored `codex32::Error` Debug never
//! echoes a String field (the input ms1, an HRP or an id); every other variant
//! renders exactly as the upstream derived Debug did (ms_codec's Display prints
//! `codex32 parse error: {safe:?}` for those, so their text is pinned).

use ms_codec::codex32::{Codex32String, Error, Fe};

/// A valid ms1 (the bh1119 C12 card) with its last character changed: a bad checksum.
const BAD: &str = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7g";

#[test]
fn ms_codex32_error_debug_withholds_the_input() {
    let e = Codex32String::from_string(BAD.to_string()).unwrap_err();
    let d = format!("{e:?}");
    assert!(!d.contains("qqqqqqqq"), "Debug echoed the input: {d}");
    assert_eq!(
        d,
        format!(
            "InvalidChecksum {{ checksum: \"short\", string: [REDACTED; {} chars] }}",
            BAD.chars().count()
        )
    );
}

#[test]
fn ms_codex32_error_debug_withholds_hrp_and_id() {
    let h = format!("{:?}", Error::MismatchedHrp("ms".into(), "mx".into()));
    assert_eq!(h, "MismatchedHrp([REDACTED; 2 chars], [REDACTED; 2 chars])");
    let i = format!("{:?}", Error::MismatchedId("test".into(), "tesu".into()));
    assert_eq!(i, "MismatchedId([REDACTED; 4 chars], [REDACTED; 4 chars])");
}

/// Control (passes before and after): the safe variants keep the derived text.
#[test]
fn ms_codex32_error_debug_safe_variants_unchanged() {
    let rows: Vec<(Error, &str)> = vec![
        (Error::IdNotLength4(3), "IdNotLength4(3)"),
        (Error::IncompleteGroup(5), "IncompleteGroup(5)"),
        (Error::InvalidLength(5), "InvalidLength(5)"),
        (Error::InvalidChar('!'), "InvalidChar('!')"),
        (Error::InvalidThreshold('1'), "InvalidThreshold('1')"),
        (Error::InvalidThresholdN(10), "InvalidThresholdN(10)"),
        (Error::InvalidShareIndex(Fe::Q), "InvalidShareIndex(Fe(0))"),
        (Error::MismatchedLength(48, 49), "MismatchedLength(48, 49)"),
        (
            Error::MismatchedThreshold(2, 3),
            "MismatchedThreshold(2, 3)",
        ),
        (Error::RepeatedIndex(Fe::Q), "RepeatedIndex(Fe(0))"),
        (
            Error::ThresholdNotPassed {
                threshold: 2,
                n_shares: 1,
            },
            "ThresholdNotPassed { threshold: 2, n_shares: 1 }",
        ),
    ];
    for (e, want) in rows {
        assert_eq!(format!("{e:?}"), want);
    }
}

#[test]
fn ms_codex32_error_debug_invalidcase_unchanged() {
    use ms_codec::codex32::Case;
    assert_eq!(
        format!("{:?}", Error::InvalidCase(Case::Upper, 'a')),
        "InvalidCase(Upper, 'a')"
    );
    let e = Codex32String::from_string(
        "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7B".to_string(),
    )
    .unwrap_err();
    assert_eq!(format!("{e:?}"), "InvalidCase(Lower, 'B')");
}
