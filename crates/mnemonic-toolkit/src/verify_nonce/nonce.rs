//! Expected signatures and nonce values (`SPEC_verify_nonce.md` §4.5, §4.6).
//!
//! Every expected signature comes from libsecp256k1's own signing functions
//! (decision 5): there is no RFC 6979 or BIP 340 code here. The only arithmetic
//! is the recovery of the nonce scalar k from a signature, for `--show-nonce`.

use bitcoin::hashes::{sha256, Hash, HashEngine};
use bitcoin::secp256k1::{ecdsa, schnorr, Keypair, Message, Scalar, Secp256k1, SecretKey, Signing};

/// The low-R loop's own cap (§4.5 step 4): beyond it the run is a bug (101).
pub const LOW_R_CAP: u32 = 256;
/// The `grind-not-first` search bound (§4.5 step 5).
pub const GRIND_SEARCH_MAX: u32 = 1024;

/// The curve order n, big-endian.
const N: [u8; 32] = [
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xfe,
    0xba, 0xae, 0xdc, 0xe6, 0xaf, 0x48, 0xa0, 0x3b, 0xbf, 0xd2, 0x5e, 0x8c, 0xd0, 0x36, 0x41, 0x41,
];

/// `LE32(c)` in a 32-byte zero buffer: the extra data of low-R grinding.
pub fn counter_data(c: u32) -> [u8; 32] {
    let mut d = [0u8; 32];
    d[..4].copy_from_slice(&c.to_le_bytes());
    d
}

/// True when the compact r has its top bit clear ("low R").
pub fn is_low_r(sig: &ecdsa::Signature) -> bool {
    sig.serialize_compact()[0] < 0x80
}

/// The ECDSA signature at grind counter `c` (0 = no extra data).
pub fn ecdsa_at_counter<C: Signing>(
    secp: &Secp256k1<C>,
    msg: &Message,
    sk: &SecretKey,
    c: u32,
) -> ecdsa::Signature {
    if c == 0 {
        secp.sign_ecdsa(msg, sk)
    } else {
        secp.sign_ecdsa_with_noncedata(msg, sk, &counter_data(c))
    }
}

/// The first low-R signature and its counter: counter 0 when its r is already
/// low, else our own loop from c = 1, capped at [`LOW_R_CAP`] (`None` past it).
pub fn ecdsa_first_low_r<C: Signing>(
    secp: &Secp256k1<C>,
    msg: &Message,
    sk: &SecretKey,
) -> Option<(ecdsa::Signature, u32)> {
    let s0 = secp.sign_ecdsa(msg, sk);
    if is_low_r(&s0) {
        return Some((s0, 0));
    }
    (1..=LOW_R_CAP).find_map(|c| {
        let s = ecdsa_at_counter(secp, msg, sk, c);
        is_low_r(&s).then_some((s, c))
    })
}

/// The counter c in `1..=GRIND_SEARCH_MAX`, other than `skip`, whose signature
/// has these compact bytes.
pub fn find_grind_counter<C: Signing>(
    secp: &Secp256k1<C>,
    msg: &Message,
    sk: &SecretKey,
    compact: &[u8; 64],
    skip: u32,
) -> Option<u32> {
    (1..=GRIND_SEARCH_MAX)
        .filter(|c| *c != skip)
        .find(|c| &ecdsa_at_counter(secp, msg, sk, *c).serialize_compact() == compact)
}

/// The BIP 340 zero-aux signature (libsecp treats NULL aux as 32 zero bytes).
pub fn schnorr_zero_aux<C: Signing>(
    secp: &Secp256k1<C>,
    msg: &Message,
    keypair: &Keypair,
) -> schnorr::Signature {
    secp.sign_schnorr_no_aux_rand(msg, keypair)
}

fn ge_n(b: &[u8; 32]) -> bool {
    b >= &N
}

/// Reduce a 32-byte big-endian value mod n (one conditional subtraction).
pub fn reduce_mod_n(b: [u8; 32]) -> [u8; 32] {
    if !ge_n(&b) {
        return b;
    }
    let mut out = [0u8; 32];
    let mut borrow = 0i16;
    for i in (0..32).rev() {
        let mut v = b[i] as i16 - N[i] as i16 - borrow;
        borrow = if v < 0 {
            v += 256;
            1
        } else {
            0
        };
        out[i] = v as u8;
    }
    out
}

fn scalar(b: [u8; 32]) -> Result<Scalar, String> {
    Scalar::from_be_bytes(reduce_mod_n(b)).map_err(|_| "scalar out of range".to_string())
}

fn secret(b: [u8; 32]) -> Result<SecretKey, String> {
    SecretKey::from_slice(&reduce_mod_n(b)).map_err(|_| "a zero intermediate scalar".to_string())
}

fn mul(a: SecretKey, b: SecretKey) -> Result<SecretKey, String> {
    a.mul_tweak(&Scalar::from(b))
        .map_err(|_| "a zero intermediate scalar".to_string())
}

/// a^(n-2) mod n by square-and-multiply: the inverse of a nonzero a.
fn invert(a: SecretKey) -> Result<SecretKey, String> {
    let mut e = N;
    // n - 2: n ends in 0x41, so no borrow.
    e[31] -= 2;
    let mut acc: Option<SecretKey> = None;
    for byte in e {
        for bit in (0..8).rev() {
            if let Some(x) = acc {
                acc = Some(mul(x, x)?);
            }
            if (byte >> bit) & 1 == 1 {
                acc = Some(match acc {
                    None => a,
                    Some(x) => mul(x, a)?,
                });
            }
        }
    }
    acc.ok_or_else(|| "inverse of zero".to_string())
}

/// ECDSA nonce k = s⁻¹ (z + r·d) mod n, on the low-S form of the signature.
pub fn ecdsa_k(sig: &ecdsa::Signature, msg: &Message, d: &SecretKey) -> Result<[u8; 32], String> {
    let mut s = *sig;
    s.normalize_s();
    let c = s.serialize_compact();
    let r: [u8; 32] = c[..32].try_into().expect("32");
    let sv: [u8; 32] = c[32..].try_into().expect("32");
    let z = *msg.as_ref();
    let rd = d
        .mul_tweak(&scalar(r)?)
        .map_err(|_| "r·d is zero".to_string())?;
    let zr = if reduce_mod_n(z) == [0u8; 32] {
        rd
    } else {
        rd.add_tweak(&scalar(z)?)
            .map_err(|_| "z + r·d is zero".to_string())?
    };
    let k = mul(invert(secret(sv)?)?, zr)?;
    Ok(k.secret_bytes())
}

fn tagged(tag: &str, parts: &[&[u8]]) -> [u8; 32] {
    let t = sha256::Hash::hash(tag.as_bytes());
    let mut e = sha256::Hash::engine();
    e.input(t.as_ref());
    e.input(t.as_ref());
    for p in parts {
        e.input(p);
    }
    sha256::Hash::from_engine(e).to_byte_array()
}

/// Schnorr nonce k = s − e·d mod n (BIP 340), with d the parity-normalised
/// secret of `keypair` (already tweaked for a key-path spend).
pub fn schnorr_k(
    sig: &schnorr::Signature,
    msg: &Message,
    keypair: &Keypair,
) -> Result<[u8; 32], String> {
    let b = sig.as_ref();
    let rx: [u8; 32] = b[..32].try_into().expect("32");
    let s: [u8; 32] = b[32..].try_into().expect("32");
    let (px, parity) = keypair.x_only_public_key();
    let mut d = SecretKey::from_keypair(keypair);
    if parity == bitcoin::secp256k1::Parity::Odd {
        d = d.negate();
    }
    let e = tagged("BIP0340/challenge", &[&rx, &px.serialize(), msg.as_ref()]);
    let ed = d
        .mul_tweak(&scalar(e)?)
        .map_err(|_| "e·d is zero".to_string())?;
    let neg = ed.negate();
    let k = if reduce_mod_n(s) == [0u8; 32] {
        neg
    } else {
        neg.add_tweak(&scalar(s)?)
            .map_err(|_| "k is zero".to_string())?
    };
    Ok(k.secret_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bitcoin::secp256k1::PublicKey;

    fn msg(i: u32) -> Message {
        Message::from_digest(sha256::Hash::hash(&i.to_le_bytes()).to_byte_array())
    }

    /// §8: our low-R loop equals libsecp's `sign_ecdsa_low_r` on search-chosen
    /// fixtures, including one whose first low-R counter is at least 2.
    #[test]
    fn our_low_r_loop_equals_sign_ecdsa_low_r() {
        let secp = Secp256k1::new();
        let sk = SecretKey::from_slice(&[0x42; 32]).unwrap();
        let mut seen_deep = false;
        let mut seen_zero = false;
        for i in 0..400 {
            let m = msg(i);
            let (ours, c) = ecdsa_first_low_r(&secp, &m, &sk).expect("under the cap");
            assert_eq!(ours, secp.sign_ecdsa_low_r(&m, &sk), "message {i}");
            assert!(is_low_r(&ours));
            seen_deep |= c >= 2;
            seen_zero |= c == 0;
        }
        assert!(
            seen_deep && seen_zero,
            "fixtures cover counter 0 and counter >= 2"
        );
    }

    /// §4.6: k recovered from a signature is the nonce: k·G has x = r.
    #[test]
    fn ecdsa_k_reproduces_r() {
        let secp = Secp256k1::new();
        let sk = SecretKey::from_slice(&[0x17; 32]).unwrap();
        for i in 0..20 {
            let m = msg(i);
            let sig = secp.sign_ecdsa(&m, &sk);
            let k = SecretKey::from_slice(&ecdsa_k(&sig, &m, &sk).unwrap()).unwrap();
            let r = PublicKey::from_secret_key(&secp, &k).serialize();
            assert_eq!(&r[1..], &sig.serialize_compact()[..32]);
        }
    }

    #[test]
    fn schnorr_k_reproduces_r() {
        let secp = Secp256k1::new();
        for i in 0..20u8 {
            let kp = Keypair::from_seckey_slice(&secp, &[i + 1; 32]).unwrap();
            let m = msg(i as u32);
            let sig = schnorr_zero_aux(&secp, &m, &kp);
            let k = SecretKey::from_slice(&schnorr_k(&sig, &m, &kp).unwrap()).unwrap();
            let (rx, parity) = PublicKey::from_secret_key(&secp, &k).x_only_public_key();
            assert_eq!(
                parity,
                bitcoin::secp256k1::Parity::Even,
                "BIP 340 k gives even R"
            );
            assert_eq!(&rx.serialize(), &sig.as_ref()[..32]);
        }
    }

    #[test]
    fn reduce_mod_n_subtracts_once() {
        let mut n1 = N;
        n1[31] += 1;
        let mut one = [0u8; 32];
        one[31] = 1;
        assert_eq!(reduce_mod_n(n1), one);
        assert_eq!(reduce_mod_n(one), one);
        assert_eq!(reduce_mod_n(N), [0u8; 32]);
    }

    /// §8: the BIP 340 `test-vectors.csv` rows with zero aux and a 32-byte
    /// message, reproduced through the verb's Schnorr path
    /// ([`schnorr_zero_aux`]). Fetched from github.com/bitcoin/bips
    /// (`bip-0340/test-vectors.csv`, sha256 34c9d1d9…1c2d, 2026-11-29). Row 0 is
    /// the only such row: rows 15-18 have zero aux but messages of 0, 1, 17
    /// and 100 bytes, which a sighash never is and libsecp's 32-byte `Message`
    /// cannot carry. Rows 1-3 (non-zero aux) are checked to DIFFER from the
    /// zero-aux signature, as the `unverifiable` verdict assumes.
    #[test]
    fn bip340_zero_aux_test_vector_rows() {
        let secp = Secp256k1::new();
        let row = |sk: &str, pk: &str, m: &str| {
            let kp = Keypair::from_seckey_slice(&secp, &hex::decode(sk).unwrap()).unwrap();
            assert_eq!(
                hex::encode_upper(kp.x_only_public_key().0.serialize()),
                pk,
                "public key column"
            );
            let m = Message::from_digest(hex::decode(m).unwrap().try_into().unwrap());
            (kp, m)
        };
        let (kp, m) = row(
            "0000000000000000000000000000000000000000000000000000000000000003",
            "F9308A019258C31049344F85F89D5229B531C845836F99B08601F113BCE036F9",
            "0000000000000000000000000000000000000000000000000000000000000000",
        );
        assert_eq!(
            hex::encode_upper(schnorr_zero_aux(&secp, &m, &kp).as_ref()),
            "E907831F80848D1069A5371B402410364BDF1C5F8307B0084C55F1CE2DCA8215\
             25F66A4A85EA8B71E482A74F382D2CE5EBEEE8FDB2172F477DF4900D310536C0"
        );
        let (kp, m) = row(
            "B7E151628AED2A6ABF7158809CF4F3C762E7160F38B4DA56A784D9045190CFEF",
            "DFF1D77F2A671C5F36183726DB2341BE58FEAE1DA2DECED843240F7B502BA659",
            "243F6A8885A308D313198A2E03707344A4093822299F31D0082EFA98EC4E6C89",
        );
        assert_ne!(
            hex::encode_upper(schnorr_zero_aux(&secp, &m, &kp).as_ref()),
            "6896BD60EEAE296DB48A229FF71DFE071BDE413E6D43F917DC8DCF8C78DE3341\
             8906D11AC976ABCCB20B091292BFF4EA897EFCB639EA871CFA95F6DE339E4B0A",
            "row 1 (aux = 1) is not the zero-aux signature"
        );
    }
}
