//! A small key-value walk over BIP 174 PSBT bytes (`SPEC_verify_nonce.md`
//! §4.1, §4.0). Hand-written because rust-bitcoin's `Pair::decode` is
//! `pub(crate)`. It yields each map as a set of raw (key, value) pairs, so
//! maps can be compared pair for pair whatever order they were written in, and
//! the raw bytes of `tap_key_sig` / `tap_script_sigs` survive (the typed parse
//! maps a 65-byte `…00` to DEFAULT).

use std::collections::BTreeMap;

use bitcoin::consensus::Decodable;
use bitcoin::Transaction;

/// The binary PSBT magic, `psbt` 0xff.
pub const MAGIC: [u8; 5] = [0x70, 0x73, 0x62, 0x74, 0xff];

/// One map: raw key (type byte(s) + key data) to raw value.
pub type RawMap = BTreeMap<Vec<u8>, Vec<u8>>;

/// A walked PSBT.
#[derive(Debug, Clone)]
pub struct RawPsbt {
    pub global: RawMap,
    pub inputs: Vec<RawMap>,
    pub outputs: Vec<RawMap>,
}

fn compact_size(b: &[u8], pos: &mut usize) -> Result<u64, String> {
    let first = *b.get(*pos).ok_or("truncated PSBT (compact size)")?;
    *pos += 1;
    let width = match first {
        0xfd => 2,
        0xfe => 4,
        0xff => 8,
        n => return Ok(n as u64),
    };
    let s = b
        .get(*pos..*pos + width)
        .ok_or("truncated PSBT (compact size)")?;
    *pos += width;
    let mut v = 0u64;
    for (i, x) in s.iter().enumerate() {
        v |= (*x as u64) << (8 * i);
    }
    Ok(v)
}

fn take<'a>(b: &'a [u8], pos: &mut usize, n: u64) -> Result<&'a [u8], String> {
    let n = usize::try_from(n).map_err(|_| "PSBT length overflow".to_string())?;
    let end = pos.checked_add(n).ok_or("PSBT length overflow")?;
    let s = b.get(*pos..end).ok_or("truncated PSBT (key or value)")?;
    *pos = end;
    Ok(s)
}

fn map(b: &[u8], pos: &mut usize, what: &str) -> Result<RawMap, String> {
    let mut m = RawMap::new();
    loop {
        let klen = compact_size(b, pos)?;
        if klen == 0 {
            return Ok(m);
        }
        let key = take(b, pos, klen)?.to_vec();
        let vlen = compact_size(b, pos)?;
        let value = take(b, pos, vlen)?.to_vec();
        if m.insert(key.clone(), value).is_some() {
            return Err(format!(
                "duplicate key (type 0x{:02x}) in the {what} map",
                key[0]
            ));
        }
    }
}

/// The key type of a raw key (its first compact-size; every type this verb
/// names is one byte).
pub fn key_type(key: &[u8]) -> u64 {
    let mut p = 0;
    compact_size(key, &mut p).unwrap_or(u64::MAX)
}

/// Walk binary PSBT bytes. A PSBT v2 (BIP 370) is refused by name.
pub fn parse(b: &[u8]) -> Result<RawPsbt, String> {
    if b.len() < 5 || b[..5] != MAGIC {
        return Err("not a PSBT (no `psbt` 0xff magic)".into());
    }
    let mut pos = 5;
    let global = map(b, &mut pos, "global")?;
    if let Some(v) = global.get(&[0xfb][..]) {
        let ver = if v.len() == 4 {
            u32::from_le_bytes([v[0], v[1], v[2], v[3]])
        } else {
            return Err("malformed PSBT_GLOBAL_VERSION".into());
        };
        if ver == 2 {
            return Err("PSBT v2 (BIP 370) is not supported; give a PSBT v0 (BIP 174)".into());
        }
        if ver != 0 {
            return Err(format!("PSBT version {ver} is not supported (v0 only)"));
        }
    }
    let tx_bytes = global
        .get(&[0x00][..])
        .ok_or("PSBT has no unsigned transaction (PSBT_GLOBAL_UNSIGNED_TX)")?;
    let tx = Transaction::consensus_decode(&mut &tx_bytes[..])
        .map_err(|e| format!("PSBT unsigned transaction does not decode: {e}"))?;
    let mut inputs = Vec::with_capacity(tx.input.len());
    for i in 0..tx.input.len() {
        inputs.push(map(b, &mut pos, &format!("input {i}"))?);
    }
    let mut outputs = Vec::with_capacity(tx.output.len());
    for i in 0..tx.output.len() {
        outputs.push(map(b, &mut pos, &format!("output {i}"))?);
    }
    if pos != b.len() {
        return Err("trailing bytes after the last PSBT map".into());
    }
    Ok(RawPsbt {
        global,
        inputs,
        outputs,
    })
}

/// Decode PSBT input text: binary when the first five bytes are the magic
/// (sniffed before any whitespace handling), else trimmed base64.
pub fn decode_psbt_file(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() >= 5 && bytes[..5] == MAGIC {
        return Ok(bytes.to_vec());
    }
    use base64::Engine as _;
    let text = std::str::from_utf8(bytes).map_err(|_| "PSBT is neither binary nor base64 text")?;
    let t = text.trim_matches(|c: char| c.is_ascii_whitespace());
    base64::engine::general_purpose::STANDARD
        .decode(t)
        .map_err(|e| format!("PSBT is neither binary nor base64: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn psbt_with(global_extra: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
        let tx = Transaction {
            version: bitcoin::transaction::Version::TWO,
            lock_time: bitcoin::absolute::LockTime::ZERO,
            input: vec![],
            output: vec![],
        };
        let txb = bitcoin::consensus::serialize(&tx);
        let mut b = MAGIC.to_vec();
        let mut push = |k: &[u8], v: &[u8]| {
            b.push(k.len() as u8);
            b.extend_from_slice(k);
            b.push(v.len() as u8);
            b.extend_from_slice(v);
        };
        push(&[0x00], &txb);
        for (k, v) in global_extra {
            push(k, v);
        }
        b.push(0);
        b
    }

    #[test]
    fn v2_is_refused_by_name() {
        let e = parse(&psbt_with(&[(vec![0xfb], 2u32.to_le_bytes().to_vec())])).unwrap_err();
        assert!(e.contains("PSBT v2 (BIP 370)"), "{e}");
    }

    #[test]
    fn duplicate_key_is_refused() {
        let b = psbt_with(&[(vec![0x99], vec![1]), (vec![0x99], vec![2])]);
        assert!(parse(&b).unwrap_err().contains("duplicate"));
    }

    #[test]
    fn walk_keeps_unknown_pairs() {
        let p = parse(&psbt_with(&[(vec![0x99, 7], vec![1, 2])])).unwrap();
        assert_eq!(p.global.get(&vec![0x99, 7]), Some(&vec![1, 2]));
        assert_eq!(key_type(&[0x99, 7]), 0x99);
    }
}
