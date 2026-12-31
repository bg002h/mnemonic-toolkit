//! Each origin path of the standard table has one form on the wire; every other form is refused.
//!
//! A second form is not harmless: the set id is the hash of the bytes, so a
//! plate in another form is told that its id "was not derived from its
//! content", and two readers of the format disagree about the same metal.

use std::str::FromStr;

use bitcoin::bip32::DerivationPath;
use mk_codec::Error;
use mk_codec::bytecode::path::{STANDARD_PATHS, decode_path, encode_path};

fn read(bytes: &[u8]) -> Result<DerivationPath, Error> {
    let mut cur = bytes;
    let path = decode_path(&mut cur)?;
    assert!(cur.is_empty(), "bytes left over: {cur:02x?}");
    Ok(path)
}

/// The `0xFE` form of a path, written without looking at the table.
fn written_out(path: &DerivationPath) -> Vec<u8> {
    let mut out = vec![0xFE, path.len() as u8];
    for step in path {
        let mut v = u32::from(*step);
        while v > 0x7F {
            out.push((v & 0x7F) as u8 | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }
    out
}

#[test]
fn a_table_path_written_out_is_refused() {
    for (indicator, text) in STANDARD_PATHS {
        let path = DerivationPath::from_str(text).unwrap();
        assert_eq!(read(&[*indicator]).unwrap(), path);
        assert!(
            matches!(
                read(&written_out(&path)),
                Err(Error::InvalidPathComponent(_))
            ),
            "{text}: the written-out form was read"
        );
    }
}

#[test]
fn a_needless_leb128_byte_is_refused() {
    for bytes in [
        &[0xFE, 0x01, 0x80, 0x00][..],
        &[0xFE, 0x01, 0x80, 0x80, 0x80, 0x80, 0x00],
        &[0xFE, 0x01, 0xFF, 0x80, 0x00],
        &[0xFE, 0x02, 0x00, 0x81, 0x00],
    ] {
        assert!(
            matches!(read(bytes), Err(Error::InvalidPathComponent(_))),
            "{bytes:02x?} was read"
        );
    }
}

#[test]
fn what_the_encoder_writes_is_still_read() {
    for text in [
        "m",
        "m/0",
        "m/127",
        "m/128",
        "m/16384",
        "m/2147483647",
        "m/0'",
        "m/2147483647'",
        "m/48'/0'/0'",
        "m/48'/0'/0'/2'/0",
        "m/84'/0'/1'",
        "m/0/1/2/3/4/5/6/7/8/9",
    ] {
        let path = DerivationPath::from_str(text).unwrap();
        let bytes = encode_path(&path).unwrap();
        assert_eq!(bytes, written_out(&path), "{text}");
        assert_eq!(read(&bytes).unwrap(), path, "{text}");
    }
}
