//! cc1205 ms#1 (cc1205-ms1-share-one-bit): BIP-93 l.324 draws each of the
//! ceil(bitlength / 5) data characters of a random share "uniformly at
//! random". A share whose final symbol keeps zero pad bits lets a
//! sub-threshold set of shares learn bits of the secret (BIP-93 l.35).
//! Public API only. Statistical rows with a stated false-failure bound.
use ms_codec::{combine_shares, encode_shares, Payload, Tag, Threshold};
use std::collections::BTreeSet;

/// ms1 + threshold + 4-char id + share index.
const HEADER: usize = 9;
/// Short codex32 checksum (every ms payload here is under 81 characters).
const CHECKSUM: usize = 13;

/// Every payload kind and length `encode_shares` accepts: entr 16/20/24/28/32
/// (wire 17..33 bytes), mnem the same entropy lengths (wire 18..34), and the
/// 32-byte hashlock preimage (wire 33).
fn every_secret() -> Vec<(String, Tag, Payload)> {
    let mut v = Vec::new();
    for len in [16usize, 20, 24, 28, 32] {
        v.push((
            format!("entr {len}"),
            Tag::ENTR,
            Payload::Entr(vec![0xa5; len]),
        ));
        v.push((
            format!("mnem {len}"),
            Tag::ENTR,
            Payload::Mnem {
                language: 0,
                entropy: vec![0x5a; len],
            },
        ));
    }
    v.push((
        "preimage 32".to_string(),
        Tag::HASH,
        Payload::Preimage(zeroize::Zeroizing::new([0x3c; 32])),
    ));
    v
}

fn data_symbols(share: &str) -> Vec<char> {
    let c: Vec<char> = share.chars().collect();
    c[HEADER..c.len() - CHECKSUM].to_vec()
}

/// For every K in 2..=9 and every secret length, each data symbol of the
/// k-1 random defining shares takes all 32 values. Samples per position:
/// 1024 * (K-1) >= 1024. False-failure bound: per position
/// 32 * (31/32)^1024 < 2.5e-13; at most 55 positions x 88 cases: < 1.3e-9.
#[test]
fn cc1205_ms1_share_one_bit_every_filler_symbol_takes_all_32_values() {
    let mut failures = Vec::new();
    for k in 2u8..=9 {
        for (name, tag, secret) in every_secret() {
            let mut seen: Vec<BTreeSet<char>> = Vec::new();
            for _ in 0..1024 {
                let shares =
                    encode_shares(tag, Threshold::new(k).unwrap(), k as usize, &secret).unwrap();
                // The k-1 defining shares come first (shares.rs step 3); with
                // n = k the last share is the one interpolated share.
                for share in &shares[..k as usize - 1] {
                    let d = data_symbols(share);
                    if seen.is_empty() {
                        seen = vec![BTreeSet::new(); d.len()];
                    }
                    for (i, c) in d.into_iter().enumerate() {
                        seen[i].insert(c);
                    }
                }
                let (_, back) = combine_shares(&shares).unwrap();
                assert_eq!(back, secret, "K={k} {name}: round trip");
            }
            for (i, s) in seen.iter().enumerate() {
                if s.len() != 32 {
                    failures.push(format!(
                        "K={k} {name}: data symbol {i} of {} takes {} values",
                        seen.len(),
                        s.len()
                    ));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} restricted symbols:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

fn interpolated_final_symbols(last_byte: u8) -> BTreeSet<char> {
    let mut e = vec![0u8; 16];
    e[15] = last_byte;
    let mut set = BTreeSet::new();
    for _ in 0..600 {
        let shares = encode_shares(
            Tag::ENTR,
            Threshold::new(2).unwrap(),
            3,
            &Payload::Entr(e.clone()),
        )
        .unwrap();
        // shares[0] is the random defining share; shares[1] is interpolated.
        set.insert(*data_symbols(&shares[1]).last().unwrap());
    }
    set
}

/// The triage's row (K=2, 128-bit entropy): ONE interpolated share's final
/// symbol must not separate two secrets that differ only in the last bit.
/// False-failure bound: P(fewer than 28 of 32 values in 600 draws) < 1e-9.
#[test]
fn cc1205_ms1_share_one_bit_interpolated_share_hides_the_final_bit() {
    let a = interpolated_final_symbols(0x00);
    let b = interpolated_final_symbols(0x01);
    assert!(
        a.len() >= 28 && b.len() >= 28,
        "final symbol is restricted: {} / {} values: {a:?} / {b:?}",
        a.len(),
        b.len()
    );
    assert!(
        !a.is_disjoint(&b),
        "the final symbol separates the two secrets"
    );
}
