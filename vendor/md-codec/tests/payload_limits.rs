//! Public bit-count arguments must fit their backing byte slice.

use md_codec::{codex32::wrap_payload, decode::decode_payload, error::Error};

#[test]
fn decode_requires_backing_bytes() {
    for count in [9, usize::MAX] {
        assert!(matches!(
            decode_payload(&[0], count),
            Err(Error::BitStreamTruncated { requested, available: 8 }) if requested == count
        ));
    }
}

#[test]
fn wrap_requires_backing_bytes() {
    for count in [9, usize::MAX] {
        assert!(matches!(
            wrap_payload(&[0], count),
            Err(Error::BitStreamTruncated { requested, available: 8 }) if requested == count
        ));
    }
    assert!(wrap_payload(&[0], 8).is_ok());
    assert!(wrap_payload(&[0], 7).is_ok());
}
