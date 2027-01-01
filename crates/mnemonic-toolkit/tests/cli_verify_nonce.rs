//! `mnemonic verify-nonce` (`design/SPEC_verify_nonce.md` §8).
//!
//! Every fixture is built here in Rust: the PSBT, its funding transactions and
//! its signatures, signed with libsecp256k1 over sighashes computed by this
//! file's own `SighashCache` calls (not the verb's). Properties the spec asks
//! fixtures to have are found by search and asserted (R0 I7): a counter-0
//! high-r message whose first low-R counter is ≥ 2, raw high-s and low-s
//! signatures, and odd and even y for the internal key, the output key and the
//! zero-aux nonce R.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::str::FromStr;

use assert_cmd::Command;
use bitcoin::bip32::{DerivationPath, Fingerprint, Xpriv};
use bitcoin::hashes::{sha256, Hash, HashEngine};
use bitcoin::key::TapTweak;
use bitcoin::opcodes::all as op;
use bitcoin::psbt::{Psbt, PsbtSighashType};
use bitcoin::script::Builder;
use bitcoin::secp256k1::{
    ecdsa, schnorr, All, Keypair, Message, Parity, Secp256k1, SecretKey, XOnlyPublicKey,
};
use bitcoin::sighash::{EcdsaSighashType, Prevouts, SighashCache, TapSighashType};
use bitcoin::taproot::{LeafVersion, TapLeafHash, TaprootBuilder, TaprootSpendInfo};
use bitcoin::{
    absolute, transaction, Amount, OutPoint, PublicKey, ScriptBuf, Sequence, Transaction, TxIn,
    TxOut, Witness,
};
use serde_json::Value;

/// A fresh test seed made for these tests (never "abandon … about").
const ENTROPY: &str = "7c1b4e0a93d25f6847ab0c91de3f6a25";
/// A different seed, for "no signature from this seed".
const OTHER_ENTROPY: &str = "0d9a3c5e7f1b2d4c6e8a0b1c2d3e4f50";
const COS_FP: [u8; 4] = [0xde, 0xad, 0xbe, 0xef];

fn secp() -> Secp256k1<All> {
    Secp256k1::new()
}

fn master() -> Xpriv {
    let m = bip39::Mnemonic::from_entropy(&hex::decode(ENTROPY).unwrap()).unwrap();
    Xpriv::new_master(bitcoin::NetworkKind::Test, &m.to_seed("")).unwrap()
}

fn fp() -> Fingerprint {
    master().fingerprint(&secp())
}

fn path(s: &str) -> DerivationPath {
    DerivationPath::from_str(s).unwrap()
}

fn seed_sk(p: &str) -> SecretKey {
    master().derive_priv(&secp(), &path(p)).unwrap().private_key
}

fn cos_sk(n: u8) -> SecretKey {
    SecretKey::from_slice(&[0x30 + n; 32]).unwrap()
}

fn pk_of(sk: &SecretKey) -> PublicKey {
    PublicKey::new(sk.public_key(&secp()))
}

fn x_of(sk: &SecretKey) -> XOnlyPublicKey {
    sk.x_only_public_key(&secp()).0
}

/// A key of a fixture: the seed's at a path, or cosigner n's.
#[derive(Clone, Debug)]
enum Key {
    Seed(&'static str),
    Cos(u8),
}

impl Key {
    fn sk(&self) -> SecretKey {
        match self {
            Key::Seed(p) => seed_sk(p),
            Key::Cos(n) => cos_sk(*n),
        }
    }
    fn pk(&self) -> PublicKey {
        pk_of(&self.sk())
    }
    fn x(&self) -> XOnlyPublicKey {
        x_of(&self.sk())
    }
    fn source(&self) -> (Fingerprint, DerivationPath) {
        match self {
            Key::Seed(p) => (fp(), path(p)),
            Key::Cos(n) => (
                Fingerprint::from(COS_FP),
                path(&format!("m/48h/1h/0h/2h/{n}")),
            ),
        }
    }
}

#[derive(Clone, Debug)]
enum Kind {
    Pkh(Key),
    ShMulti(usize, Vec<Key>),
    Wpkh(Key),
    ShWpkh(Key),
    WshMulti(usize, Vec<Key>),
    ShWshMulti(usize, Vec<Key>),
    /// Taproot: internal key, leaves (each a single-key CHECKSIG leaf, or a
    /// multi_a). An empty leaf list is `tr(KEY)`.
    Tr(Key, Vec<Leaf>),
    /// P2WSH over an arbitrary witness script, with the keys it records.
    WshScript(ScriptBuf, Vec<Key>),
}

#[derive(Clone, Debug)]
enum Leaf {
    Pk(Key),
    MultiA(usize, Vec<Key>),
    /// An arbitrary tapscript, with the keys it records.
    Script(ScriptBuf, Vec<Key>),
}

impl Leaf {
    fn script(&self) -> ScriptBuf {
        match self {
            Leaf::Pk(k) => Builder::new()
                .push_x_only_key(&k.x())
                .push_opcode(op::OP_CHECKSIG)
                .into_script(),
            Leaf::Script(s, _) => s.clone(),
            Leaf::MultiA(m, keys) => {
                let mut b = Builder::new();
                for (n, k) in keys.iter().enumerate() {
                    b = b.push_x_only_key(&k.x()).push_opcode(if n == 0 {
                        op::OP_CHECKSIG
                    } else {
                        op::OP_CHECKSIGADD
                    });
                }
                b.push_int(*m as i64)
                    .push_opcode(op::OP_NUMEQUAL)
                    .into_script()
            }
        }
    }
    fn keys(&self) -> Vec<Key> {
        match self {
            Leaf::Pk(k) => vec![k.clone()],
            Leaf::MultiA(_, ks) | Leaf::Script(_, ks) => ks.clone(),
        }
    }
}

fn multi(m: usize, keys: &[Key]) -> ScriptBuf {
    let mut b = Builder::new().push_int(m as i64);
    for k in keys {
        b = b.push_key(&k.pk());
    }
    b.push_int(keys.len() as i64)
        .push_opcode(op::OP_CHECKMULTISIG)
        .into_script()
}

fn spend_info(internal: &Key, leaves: &[Leaf]) -> TaprootSpendInfo {
    let s = secp();
    if leaves.is_empty() {
        return TaprootBuilder::new().finalize(&s, internal.x()).unwrap();
    }
    let mut b = TaprootBuilder::new();
    // A balanced-enough tree: one leaf at depth 0, two at depth 1, three: 1,2,2.
    let depths: Vec<u8> = match leaves.len() {
        1 => vec![0],
        2 => vec![1, 1],
        3 => vec![1, 2, 2],
        _ => panic!("fixture supports up to three leaves"),
    };
    for (l, d) in leaves.iter().zip(depths) {
        b = b.add_leaf(d, l.script()).unwrap();
    }
    b.finalize(&s, internal.x()).unwrap()
}

impl Kind {
    /// spk, redeem script, witness script.
    fn scripts(&self) -> (ScriptBuf, Option<ScriptBuf>, Option<ScriptBuf>) {
        match self {
            Kind::Pkh(k) => (ScriptBuf::new_p2pkh(&k.pk().pubkey_hash()), None, None),
            Kind::ShMulti(m, ks) => {
                let r = multi(*m, ks);
                (ScriptBuf::new_p2sh(&r.script_hash()), Some(r), None)
            }
            Kind::Wpkh(k) => (
                ScriptBuf::new_p2wpkh(&k.pk().wpubkey_hash().unwrap()),
                None,
                None,
            ),
            Kind::ShWpkh(k) => {
                let r = ScriptBuf::new_p2wpkh(&k.pk().wpubkey_hash().unwrap());
                (ScriptBuf::new_p2sh(&r.script_hash()), Some(r), None)
            }
            Kind::WshMulti(m, ks) => {
                let w = multi(*m, ks);
                (ScriptBuf::new_p2wsh(&w.wscript_hash()), None, Some(w))
            }
            Kind::ShWshMulti(m, ks) => {
                let w = multi(*m, ks);
                let r = ScriptBuf::new_p2wsh(&w.wscript_hash());
                (ScriptBuf::new_p2sh(&r.script_hash()), Some(r), Some(w))
            }
            Kind::Tr(ik, leaves) => {
                let info = spend_info(ik, leaves);
                (ScriptBuf::new_p2tr_tweaked(info.output_key()), None, None)
            }
            Kind::WshScript(w, _) => (
                ScriptBuf::new_p2wsh(&w.wscript_hash()),
                None,
                Some(w.clone()),
            ),
        }
    }
    fn keys(&self) -> Vec<Key> {
        match self {
            Kind::Pkh(k) | Kind::Wpkh(k) | Kind::ShWpkh(k) => vec![k.clone()],
            Kind::ShMulti(_, ks)
            | Kind::WshMulti(_, ks)
            | Kind::ShWshMulti(_, ks)
            | Kind::WshScript(_, ks) => ks.clone(),
            Kind::Tr(ik, leaves) => {
                let mut v = vec![ik.clone()];
                for l in leaves {
                    v.extend(l.keys());
                }
                v
            }
        }
    }
    fn is_legacy(&self) -> bool {
        matches!(self, Kind::Pkh(_) | Kind::ShMulti(..))
    }
}

/// A fixture: a PSBT plus what built it.
#[derive(Clone)]
struct Fx {
    psbt: Psbt,
    kinds: Vec<Kind>,
}

fn funding(i: usize, spk: &ScriptBuf) -> Transaction {
    Transaction {
        version: transaction::Version::TWO,
        lock_time: absolute::LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint {
                txid: bitcoin::Txid::from_byte_array([i as u8 + 1; 32]),
                vout: 0,
            },
            ..Default::default()
        }],
        output: vec![TxOut {
            value: Amount::from_sat(100_000 + 1_000 * i as u64),
            script_pubkey: spk.clone(),
        }],
    }
}

fn pay_spk() -> ScriptBuf {
    ScriptBuf::new_p2wpkh(&pk_of(&cos_sk(9)).wpubkey_hash().unwrap())
}

impl Fx {
    /// A fully filled operator PSBT (UTXOs, scripts, records for every key).
    fn new(kinds: Vec<Kind>, lock: u32) -> Fx {
        let mut tx = Transaction {
            version: transaction::Version::TWO,
            lock_time: absolute::LockTime::from_consensus(lock),
            input: vec![],
            output: vec![TxOut {
                value: Amount::from_sat(50_000),
                script_pubkey: pay_spk(),
            }],
        };
        let mut fund = vec![];
        for (i, k) in kinds.iter().enumerate() {
            let f = funding(i, &k.scripts().0);
            tx.input.push(TxIn {
                previous_output: OutPoint {
                    txid: f.compute_txid(),
                    vout: 0,
                },
                sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
                ..Default::default()
            });
            fund.push(f);
        }
        let mut psbt = Psbt::from_unsigned_tx(tx).unwrap();
        for (i, k) in kinds.iter().enumerate() {
            let (spk, r, w) = k.scripts();
            let inp = &mut psbt.inputs[i];
            inp.non_witness_utxo = Some(fund[i].clone());
            if !k.is_legacy() {
                inp.witness_utxo = Some(fund[i].output[0].clone());
            }
            let _ = spk;
            inp.redeem_script = r;
            inp.witness_script = w;
            match k {
                Kind::Tr(ik, leaves) => {
                    let info = spend_info(ik, leaves);
                    inp.tap_internal_key = Some(ik.x());
                    inp.tap_merkle_root = info.merkle_root();
                    inp.tap_key_origins.insert(ik.x(), (vec![], ik.source()));
                    for l in leaves {
                        let s = l.script();
                        let cb = info
                            .control_block(&(s.clone(), LeafVersion::TapScript))
                            .unwrap();
                        inp.tap_scripts
                            .insert(cb, (s.clone(), LeafVersion::TapScript));
                        let lh = TapLeafHash::from_script(&s, LeafVersion::TapScript);
                        for key in l.keys() {
                            inp.tap_key_origins
                                .entry(key.x())
                                .or_insert((vec![], key.source()))
                                .0
                                .push(lh);
                        }
                    }
                }
                _ => {
                    for key in k.keys() {
                        inp.bip32_derivation.insert(key.pk().inner, key.source());
                    }
                }
            }
        }
        Fx { psbt, kinds }
    }

    fn prevouts(&self) -> Vec<TxOut> {
        self.psbt
            .inputs
            .iter()
            .map(|i| {
                i.witness_utxo
                    .clone()
                    .unwrap_or_else(|| i.non_witness_utxo.as_ref().unwrap().output[0].clone())
            })
            .collect()
    }

    fn msg_ecdsa(&self, i: usize, t: u32) -> Message {
        let tx = &self.psbt.unsigned_tx;
        let mut c = SighashCache::new(tx);
        let pv = &self.prevouts()[i];
        let (spk, r, w) = self.kinds[i].scripts();
        let h: [u8; 32] = match &self.kinds[i] {
            Kind::Pkh(_) => c.legacy_signature_hash(i, &spk, t).unwrap().to_byte_array(),
            Kind::ShMulti(..) => c
                .legacy_signature_hash(i, &r.unwrap(), t)
                .unwrap()
                .to_byte_array(),
            Kind::Wpkh(_) => c
                .p2wpkh_signature_hash(i, &spk, pv.value, EcdsaSighashType::from_consensus(t))
                .unwrap()
                .to_byte_array(),
            Kind::ShWpkh(_) => c
                .p2wpkh_signature_hash(
                    i,
                    &r.unwrap(),
                    pv.value,
                    EcdsaSighashType::from_consensus(t),
                )
                .unwrap()
                .to_byte_array(),
            Kind::WshMulti(..) | Kind::ShWshMulti(..) | Kind::WshScript(..) => c
                .p2wsh_signature_hash(
                    i,
                    &w.unwrap(),
                    pv.value,
                    EcdsaSighashType::from_consensus(t),
                )
                .unwrap()
                .to_byte_array(),
            Kind::Tr(..) => panic!("ecdsa on taproot"),
        };
        Message::from_digest(h)
    }

    fn msg_tap(&self, i: usize, t: u8, leaf: Option<TapLeafHash>) -> Message {
        let tx = &self.psbt.unsigned_tx;
        let mut c = SighashCache::new(tx);
        let pv = self.prevouts();
        let st = TapSighashType::from_consensus_u8(t).unwrap();
        let h = if t & 0x80 != 0 {
            c.taproot_signature_hash(
                i,
                &Prevouts::One(i, pv[i].clone()),
                None,
                leaf.map(|l| (l, 0xFFFFFFFF)),
                st,
            )
        } else {
            c.taproot_signature_hash(
                i,
                &Prevouts::All(&pv),
                None,
                leaf.map(|l| (l, 0xFFFFFFFF)),
                st,
            )
        };
        Message::from_digest(h.unwrap().to_byte_array())
    }

    fn merkle_root(&self, i: usize) -> Option<bitcoin::taproot::TapNodeHash> {
        self.psbt.inputs[i].tap_merkle_root
    }
}

/// How a test device picks an ECDSA nonce.
#[derive(Clone, Copy, Debug)]
enum N {
    /// RFC 6979 with this extra-data counter (0 = none).
    C(u32),
    /// RFC 6979 low-R: first counter giving a low r.
    LowR,
    /// A nonce from random extra data.
    Rand(u8),
}

fn counter_data(c: u32) -> [u8; 32] {
    let mut d = [0u8; 32];
    d[..4].copy_from_slice(&c.to_le_bytes());
    d
}

fn sign_at(msg: &Message, sk: &SecretKey, c: u32) -> ecdsa::Signature {
    let s = secp();
    if c == 0 {
        s.sign_ecdsa(msg, sk)
    } else {
        s.sign_ecdsa_with_noncedata(msg, sk, &counter_data(c))
    }
}

fn low_r(sig: &ecdsa::Signature) -> bool {
    sig.serialize_compact()[0] < 0x80
}

/// The first low-R counter, computed here by plain iteration.
fn first_low_r(msg: &Message, sk: &SecretKey) -> u32 {
    (0..).find(|c| low_r(&sign_at(msg, sk, *c))).unwrap()
}

fn ecdsa_sig(msg: &Message, sk: &SecretKey, n: N) -> ecdsa::Signature {
    match n {
        N::C(c) => sign_at(msg, sk, c),
        N::LowR => {
            let s = secp().sign_ecdsa_low_r(msg, sk);
            assert!(low_r(&s));
            s
        }
        N::Rand(b) => secp().sign_ecdsa_with_noncedata(msg, sk, &[b; 32]),
    }
}

fn high_s(sig: &ecdsa::Signature) -> ecdsa::Signature {
    // n - s, by negating s as a secret key.
    let c = sig.serialize_compact();
    let s = SecretKey::from_slice(&c[32..]).unwrap().negate();
    let mut out = [0u8; 64];
    out[..32].copy_from_slice(&c[..32]);
    out[32..].copy_from_slice(&s.secret_bytes());
    let h = ecdsa::Signature::from_compact(&out).unwrap();
    let mut n = h;
    n.normalize_s();
    assert_ne!(n, h, "the fixture is raw high-s");
    assert_eq!(n, *sig, "its low-s form is the original");
    h
}

/// Taproot nonce mode.
#[derive(Clone, Copy, Debug)]
enum A {
    Zero,
    Aux(u8),
}

fn tap_keypair(fx: &Fx, i: usize, k: &Key, key_path: bool) -> Keypair {
    let kp = Keypair::from_secret_key(&secp(), &k.sk());
    if key_path {
        kp.tap_tweak(&secp(), fx.merkle_root(i)).to_keypair()
    } else {
        kp
    }
}

fn schnorr_sig(msg: &Message, kp: &Keypair, a: A) -> schnorr::Signature {
    match a {
        A::Zero => secp().sign_schnorr_no_aux_rand(msg, kp),
        A::Aux(b) => secp().sign_schnorr_with_aux_rand(msg, kp, &[b; 32]),
    }
}

fn leaf_hash(l: &Leaf) -> TapLeafHash {
    TapLeafHash::from_script(&l.script(), LeafVersion::TapScript)
}

// ----- signing into the PSBT -----

fn put_ecdsa(fx: &mut Fx, i: usize, k: &Key, n: N, t: u8) -> ecdsa::Signature {
    let m = fx.msg_ecdsa(i, t as u32);
    let s = ecdsa_sig(&m, &k.sk(), n);
    fx.psbt.inputs[i].partial_sigs.insert(
        k.pk(),
        bitcoin::ecdsa::Signature {
            signature: s,
            sighash_type: EcdsaSighashType::from_consensus(t as u32),
        },
    );
    s
}

fn put_key_path(fx: &mut Fx, i: usize, k: &Key, a: A, t: u8) -> schnorr::Signature {
    let m = fx.msg_tap(i, t, None);
    let kp = tap_keypair(fx, i, k, true);
    let s = schnorr_sig(&m, &kp, a);
    fx.psbt.inputs[i].tap_key_sig = Some(bitcoin::taproot::Signature {
        signature: s,
        sighash_type: TapSighashType::from_consensus_u8(t).unwrap(),
    });
    s
}

fn put_script_path(fx: &mut Fx, i: usize, k: &Key, leaf: &Leaf, a: A) -> schnorr::Signature {
    let lh = leaf_hash(leaf);
    let m = fx.msg_tap(i, 0, Some(lh));
    let kp = tap_keypair(fx, i, k, false);
    let s = schnorr_sig(&m, &kp, a);
    fx.psbt.inputs[i].tap_script_sigs.insert(
        (k.x(), lh),
        bitcoin::taproot::Signature {
            signature: s,
            sighash_type: TapSighashType::Default,
        },
    );
    s
}

// ----- the raw pair editor (test side) -----

type Pairs = Vec<(Vec<u8>, Vec<u8>)>;

fn cs(b: &[u8], p: &mut usize) -> usize {
    let f = b[*p];
    *p += 1;
    let w = match f {
        0xfd => 2,
        0xfe => 4,
        0xff => 8,
        n => return n as usize,
    };
    let mut v = 0usize;
    for k in 0..w {
        v |= (b[*p + k] as usize) << (8 * k);
    }
    *p += w;
    v
}

fn put_cs(out: &mut Vec<u8>, n: usize) {
    if n < 0xfd {
        out.push(n as u8);
    } else {
        out.push(0xfd);
        out.extend_from_slice(&(n as u16).to_le_bytes());
    }
}

/// global, inputs…, outputs… as ordered pair lists.
fn split(b: &[u8]) -> Vec<Pairs> {
    let mut p = 5;
    let mut maps = vec![];
    while p < b.len() {
        let mut m = vec![];
        loop {
            let kl = cs(b, &mut p);
            if kl == 0 {
                break;
            }
            let k = b[p..p + kl].to_vec();
            p += kl;
            let vl = cs(b, &mut p);
            let v = b[p..p + vl].to_vec();
            p += vl;
            m.push((k, v));
        }
        maps.push(m);
    }
    maps
}

fn join(maps: &[Pairs]) -> Vec<u8> {
    let mut out = b"psbt\xff".to_vec();
    for m in maps {
        for (k, v) in m {
            put_cs(&mut out, k.len());
            out.extend(k);
            put_cs(&mut out, v.len());
            out.extend(v);
        }
        out.push(0);
    }
    out
}

/// Map index of input i / output j.
fn in_map(i: usize) -> usize {
    1 + i
}
fn out_map(fx: &Fx, j: usize) -> usize {
    1 + fx.psbt.inputs.len() + j
}

fn edit(b: &[u8], map: usize, f: impl FnOnce(&mut Pairs)) -> Vec<u8> {
    let mut maps = split(b);
    f(&mut maps[map]);
    join(&maps)
}

fn set_pair(b: &[u8], map: usize, k: Vec<u8>, v: Vec<u8>) -> Vec<u8> {
    edit(b, map, |m| {
        m.retain(|(x, _)| *x != k);
        m.push((k, v));
    })
}

// ----- running the verb -----

struct Out {
    code: i32,
    json: Value,
    stdout: String,
    stderr: String,
}

struct Files {
    dir: tempfile::TempDir,
}

impl Files {
    fn new() -> Files {
        Files {
            dir: tempfile::tempdir().unwrap(),
        }
    }
    fn put(&self, name: &str, b: &[u8]) -> String {
        let p: PathBuf = self.dir.path().join(name);
        std::fs::write(&p, b).unwrap();
        p.to_str().unwrap().to_string()
    }
}

fn run_with(entropy: &str, args: &[&str], json: bool) -> Out {
    let mut cmd = Command::cargo_bin("mnemonic").unwrap();
    cmd.arg("verify-nonce")
        .arg("--from")
        .arg("entropy=-")
        .args(args);
    if json {
        cmd.arg("--json");
    }
    let o = cmd.write_stdin(entropy).output().unwrap();
    let stdout = String::from_utf8(o.stdout).unwrap();
    let json = if json {
        serde_json::from_str(&stdout).unwrap_or(Value::Null)
    } else {
        Value::Null
    };
    Out {
        code: o.status.code().unwrap(),
        json,
        stdout,
        stderr: String::from_utf8(o.stderr).unwrap(),
    }
}

fn run(args: &[&str]) -> Out {
    let o = run_with(ENTROPY, args, true);
    if o.json != Value::Null {
        assert_eq!(
            o.json["exit_code"].as_i64().unwrap() as i32,
            o.code,
            "JSON exit_code equals the process exit\n{}",
            o.stdout
        );
    }
    o
}

/// Device PSBT + operator PSBT as files, run with JSON.
fn check(dev: &[u8], op: Option<&[u8]>, extra: &[&str]) -> Out {
    let f = Files::new();
    let d = f.put("dev.psbt", dev);
    let mut a: Vec<String> = vec!["--psbt".into(), d];
    if let Some(op) = op {
        a.push("--unsigned-psbt".into());
        a.push(f.put("op.psbt", op));
    }
    a.extend(extra.iter().map(|s| s.to_string()));
    let refs: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    run(&refs)
}

fn verdicts(o: &Out) -> Vec<(String, Option<String>)> {
    o.json["signatures"]
        .as_array()
        .unwrap_or(&vec![])
        .iter()
        .map(|s| {
            (
                s["verdict"].as_str().unwrap().to_string(),
                s["reason"].as_str().map(String::from),
            )
        })
        .collect()
}

fn notes(o: &Out) -> Vec<String> {
    o.json["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap().to_string())
        .collect()
}

fn errors(o: &Out) -> Vec<String> {
    o.json["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["error"].as_str().unwrap().to_string())
        .collect()
}

fn ser(p: &Psbt) -> Vec<u8> {
    p.serialize()
}

/// `verify-nonce` reads its passphrase (uniformity spec §6j J4): the spaces at
/// its ends are removed with a note unless `--passphrase-exact`.
#[test]
fn passphrase_edge_is_removed_and_said() {
    let m = bip39::Mnemonic::from_entropy(&hex::decode(ENTROPY).unwrap()).unwrap();
    let master = Xpriv::new_master(bitcoin::NetworkKind::Test, &m.to_seed("TREZOR")).unwrap();
    let sk = master.derive_priv(&secp(), &path(P0)).unwrap().private_key;
    let mut fx = Fx::new(vec![Kind::Wpkh(Key::Cos(1))], 0);
    let spk = ScriptBuf::new_p2wpkh(&pk_of(&sk).wpubkey_hash().unwrap());
    let f0 = funding(0, &spk);
    fx.psbt.unsigned_tx.input[0].previous_output.txid = f0.compute_txid();
    let inp = &mut fx.psbt.inputs[0];
    inp.witness_utxo = Some(f0.output[0].clone());
    inp.non_witness_utxo = Some(f0);
    inp.bip32_derivation.clear();
    inp.bip32_derivation
        .insert(pk_of(&sk).inner, (master.fingerprint(&secp()), path(P0)));
    let op = ser(&fx.psbt);
    let h = SighashCache::new(&fx.psbt.unsigned_tx)
        .p2wpkh_signature_hash(0, &spk, Amount::from_sat(100_000), EcdsaSighashType::All)
        .unwrap();
    let sig = sign_at(&Message::from_digest(h.to_byte_array()), &sk, 0);
    fx.psbt.inputs[0].partial_sigs.insert(
        pk_of(&sk),
        bitcoin::ecdsa::Signature {
            signature: sig,
            sighash_type: EcdsaSighashType::All,
        },
    );

    let files = Files::new();
    let dev = files.put("dev.psbt", &ser(&fx.psbt));
    let op = files.put("op.psbt", &op);
    let go = |stdin: &str, extra: &[&str]| {
        Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["verify-nonce", "--from", "entropy=@env:E"])
            .args(["--psbt", &dev, "--unsigned-psbt", &op])
            .args(["--variant", "rfc6979", "--passphrase-stdin"])
            .args(extra)
            .env("E", ENTROPY)
            .write_stdin(stdin.to_owned())
            .output()
            .unwrap()
    };
    let note = "mnemonic: the passphrase from stdin began or ended with spaces, tabs or a byte-order mark; they were removed. If they are part of the passphrase, give --passphrase-exact; it then keeps them on every passphrase of this command.\n";
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();

    let clean = go("TREZOR\n", &[]);
    let err = text(&clean.stderr);
    assert_eq!(clean.status.code(), Some(0), "{err}");
    assert!(!err.contains("they were removed"), "{err}");

    let spaced = go("TREZOR \n", &[]);
    let err = text(&spaced.stderr);
    assert_eq!(spaced.status.code(), Some(0), "{err}");
    assert_eq!(text(&spaced.stdout), text(&clean.stdout));
    assert_eq!(err.matches(note).count(), 1, "{err}");

    let exact = go("TREZOR \n", &["--passphrase-exact"]);
    let err = text(&exact.stderr);
    assert_eq!(exact.status.code(), Some(2), "{err}");
    // The other passphrase is another seed, and this PSBT's record does not
    // fit it, so nothing shows that the key is that seed's.
    assert!(text(&exact.stdout).contains("error unexpected-signature"));
    assert!(text(&exact.stdout).contains("no signature from this seed"));
    assert!(!err.contains("they were removed"), "{err}");

    let nothing = go("   \n", &[]);
    let err = text(&nothing.stderr);
    assert_eq!(nothing.status.code(), Some(8), "{err}");
    assert!(nothing.stdout.is_empty(), "{}", text(&nothing.stdout));
    assert!(
        err.contains("error: the passphrase from stdin held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, leave out --passphrase-stdin."),
        "{err}"
    );
}

const P0: &str = "m/84h/1h/0h/0/0";
const P1: &str = "m/84h/1h/0h/0/1";
const P2: &str = "m/86h/1h/0h/0/0";
const P3: &str = "m/86h/1h/0h/0/1";

/// Find a lock time for which input i's message under key k is "deciding"
/// with a first low-R counter ≥ 2 (R0 I7), and assert it.
fn deciding_fx(kinds: Vec<Kind>, i: usize, k: &Key) -> Fx {
    for lock in 0..5000 {
        let fx = Fx::new(kinds.clone(), lock);
        let m = fx.msg_ecdsa(i, 1);
        let c = first_low_r(&m, &k.sk());
        if c >= 2 {
            assert!(!low_r(&sign_at(&m, &k.sk(), 0)), "counter-0 r is high");
            return fx;
        }
    }
    panic!("no deciding fixture found");
}

/// A fixture whose input-i message under k is NOT deciding (counter-0 r low).
fn non_deciding_fx(kinds: Vec<Kind>, i: usize, k: &Key) -> Fx {
    for lock in 0..5000 {
        let fx = Fx::new(kinds.clone(), lock);
        if low_r(&sign_at(&fx.msg_ecdsa(i, 1), &k.sk(), 0)) {
            return fx;
        }
    }
    panic!("no non-deciding fixture found");
}

fn ecdsa_kinds() -> Vec<(&'static str, Kind, Key)> {
    let s = Key::Seed(P0);
    vec![
        ("p2pkh", Kind::Pkh(s.clone()), s.clone()),
        (
            "p2sh",
            Kind::ShMulti(1, vec![Key::Cos(1), s.clone()]),
            s.clone(),
        ),
        ("p2wpkh", Kind::Wpkh(s.clone()), s.clone()),
        ("p2sh-p2wpkh", Kind::ShWpkh(s.clone()), s.clone()),
        (
            "p2wsh",
            Kind::WshMulti(1, vec![s.clone(), Key::Cos(1)]),
            s.clone(),
        ),
        (
            "p2sh-p2wsh",
            Kind::ShWshMulti(1, vec![Key::Cos(2), s.clone()]),
            s.clone(),
        ),
    ]
}

// ===========================================================================
// §8 lines
// ===========================================================================

/// §8: `match` per script type of §4.3 under `rfc6979` (counter 0 on a
/// deciding fixture, so the two ECDSA variants expect different signatures).
#[test]
fn match_per_script_type_rfc6979() {
    for (name, kind, k) in ecdsa_kinds() {
        let mut fx = deciding_fx(vec![kind], 0, &k);
        let op = ser(&fx.psbt);
        put_ecdsa(&mut fx, 0, &k, N::C(0), 1);
        let o = check(&ser(&fx.psbt), Some(&op), &["--variant", "rfc6979"]);
        assert_eq!(o.code, 0, "{name}: {}", o.stdout);
        assert_eq!(verdicts(&o), vec![("match".into(), None)], "{name}");
        assert_eq!(o.json["signatures"][0]["script_type"], name);
        // ...and auto infers rfc6979 from this one deciding signature.
        let o = check(&ser(&fx.psbt), Some(&op), &[]);
        assert_eq!(o.code, 0, "{name} auto");
        assert_eq!(o.json["variant"]["inferred"], "rfc6979");
        assert_eq!(o.json["variant"]["deciding"], 1);
    }
}

/// §8: `match` per script type under `rfc6979-low-r` (first low-R counter ≥ 2).
#[test]
fn match_per_script_type_rfc6979_low_r() {
    for (name, kind, k) in ecdsa_kinds() {
        let mut fx = deciding_fx(vec![kind], 0, &k);
        let op = ser(&fx.psbt);
        put_ecdsa(&mut fx, 0, &k, N::LowR, 1);
        let o = check(&ser(&fx.psbt), Some(&op), &["--variant", "rfc6979-low-r"]);
        assert_eq!(o.code, 0, "{name}: {}", o.stdout);
        assert_eq!(verdicts(&o), vec![("match".into(), None)], "{name}");
        assert!(o.json["signatures"][0]["grind_counter"].as_u64().unwrap() >= 2);
        let o = check(&ser(&fx.psbt), Some(&op), &[]);
        assert_eq!(o.code, 0);
        assert_eq!(o.json["variant"]["inferred"], "rfc6979-low-r");
        let text = run_with(
            ENTROPY,
            &["--psbt", &Files::new().put("d", &ser(&fx.psbt))],
            false,
        );
        assert_eq!(text.code, 4, "{name}: no --unsigned-psbt: {}", text.stdout);
        assert!(
            text.stdout.contains("verdict     match"),
            "{name}: {}",
            text.stdout
        );
        assert!(
            text.stdout.contains("rfc6979-low-r"),
            "{name}: the inferred variant is printed: {}",
            text.stdout
        );
        assert!(
            text.stdout.contains("expected r"),
            "{name}: {}",
            text.stdout
        );
    }
}

/// §8: device PSBT says NONE and signs a deterministic NONE: without
/// `--unsigned-psbt` → 5; with `--unsigned-psbt` saying ALL → 2.
#[test]
fn device_sighash_none_without_and_with_unsigned_psbt() {
    let k = Key::Seed(P0);
    let mut fx = Fx::new(vec![Kind::Wpkh(k.clone())], 7);
    let mut op = fx.psbt.clone();
    op.inputs[0].sighash_type = Some(PsbtSighashType::from(EcdsaSighashType::All));
    fx.psbt.inputs[0].sighash_type = Some(PsbtSighashType::from(EcdsaSighashType::None));
    put_ecdsa(&mut fx, 0, &k, N::LowR, 2);
    let o = check(&ser(&fx.psbt), None, &[]);
    assert_eq!(o.code, 5, "{}", o.stdout);
    assert_eq!(
        verdicts(&o),
        vec![("mismatch".into(), Some("sighash-not-requested".into()))]
    );
    assert!(notes(&o).contains(&"expectations-from-device".to_string()));
    let o = check(&ser(&fx.psbt), Some(&ser(&op)), &[]);
    assert_eq!(o.code, 2, "{}", o.stdout);
    assert!(errors(&o).contains(&"device-altered-psbt".to_string()));
}

/// §8: rewritten `witness_utxo` amount in the device PSBT → 2.
#[test]
fn rewritten_witness_utxo_amount_is_2() {
    let k = Key::Seed(P0);
    let mut fx = Fx::new(vec![Kind::Wpkh(k.clone())], 1);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &k, N::LowR, 1);
    fx.psbt.inputs[0].witness_utxo.as_mut().unwrap().value = Amount::from_sat(1);
    fx.psbt.inputs[0].non_witness_utxo = None;
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code & 2, 2, "{}", o.stdout);
    assert!(errors(&o).contains(&"device-altered-psbt".to_string()));
}

/// §8: tampered signature under a seed key in `partial_sigs` →
/// `invalid-signature` (2), not dropped; high-S in `partial_sigs` → `high-s` (1).
#[test]
fn tampered_and_high_s_partial_sigs() {
    let k = Key::Seed(P0);
    let mut fx = Fx::new(vec![Kind::Wpkh(k.clone())], 3);
    let op = ser(&fx.psbt);
    let good = put_ecdsa(&mut fx, 0, &k, N::LowR, 1);
    // Tamper: a valid signature over another message.
    let other = secp().sign_ecdsa(&Message::from_digest([7; 32]), &k.sk());
    fx.psbt.inputs[0].partial_sigs.insert(
        k.pk(),
        bitcoin::ecdsa::Signature {
            signature: other,
            sighash_type: EcdsaSighashType::All,
        },
    );
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 2, "{}", o.stdout);
    assert_eq!(
        verdicts(&o),
        vec![("invalid-signature".into(), None)],
        "reported, not dropped"
    );
    // Raw high-s of the matching signature.
    let hs = high_s(&good);
    fx.psbt.inputs[0].partial_sigs.insert(
        k.pk(),
        bitcoin::ecdsa::Signature {
            signature: hs,
            sighash_type: EcdsaSighashType::All,
        },
    );
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    assert_eq!(
        verdicts(&o),
        vec![("mismatch".into(), Some("high-s".into()))]
    );
}

/// §8: 65-byte taproot `…00` signature in `tap_key_sig` and in a witness →
/// `invalid-signature` (2).
#[test]
fn taproot_65_byte_sighash_00_is_invalid() {
    let k = Key::Seed(P2);
    let mut fx = Fx::new(vec![Kind::Tr(k.clone(), vec![])], 1);
    let op = ser(&fx.psbt);
    let s = put_key_path(&mut fx, 0, &k, A::Zero, 0);
    fx.psbt.inputs[0].tap_key_sig = None;
    let mut v = s.as_ref().to_vec();
    v.push(0x00);
    let dev = set_pair(&ser(&fx.psbt), in_map(0), vec![0x13], v.clone());
    let o = check(&dev, Some(&op), &[]);
    assert_eq!(o.code, 2, "{}", o.stdout);
    assert_eq!(verdicts(&o)[0].0, "invalid-signature");
    // In a witness (--signed-tx).
    let mut tx = fx.psbt.unsigned_tx.clone();
    tx.input[0].witness = Witness::from_slice(&[v]);
    let f = Files::new();
    let o = run(&[
        "--unsigned-psbt",
        &f.put("op", &op),
        "--signed-tx",
        &f.put(
            "tx",
            hex::encode(bitcoin::consensus::serialize(&tx)).as_bytes(),
        ),
    ]);
    assert_eq!(o.code, 2, "{}", o.stdout);
    assert_eq!(verdicts(&o)[0].0, "invalid-signature");
}

/// §8: two seed inputs, one signed and matching → 4 (`unsigned`); the same
/// with `--input` naming only the signed one → 0.
#[test]
fn unsigned_member_and_input_scope() {
    let a = Key::Seed(P0);
    let b = Key::Seed(P1);
    let mut fx = Fx::new(vec![Kind::Wpkh(a.clone()), Kind::Wpkh(b.clone())], 1);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &a, N::LowR, 1);
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 4, "{}", o.stdout);
    assert!(verdicts(&o).contains(&("unsigned".into(), None)));
    let o = check(&ser(&fx.psbt), Some(&op), &["--input", "0"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
}

/// §8: taproot input with a seed internal key and a seed leaf key: key-path
/// signature only → 0; script-path signature only → `path-not-requested` (1).
#[test]
fn taproot_seed_internal_and_leaf_key_paths() {
    let ik = Key::Seed(P2);
    let leaf = Leaf::Pk(Key::Seed(P3));
    let mut fx = Fx::new(vec![Kind::Tr(ik.clone(), vec![leaf.clone()])], 1);
    let op = ser(&fx.psbt);
    let mut kp = fx.clone();
    put_key_path(&mut kp, 0, &ik, A::Zero, 0);
    let o = check(&ser(&kp.psbt), Some(&op), &[]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    put_script_path(&mut fx, 0, &Key::Seed(P3), &leaf, A::Zero);
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(
        verdicts(&o),
        vec![("mismatch".into(), Some("path-not-requested".into()))]
    );
    assert_eq!(o.code, 1, "{}", o.stdout);
}

/// §8: no `--unsigned-psbt`, every signature matching → 4.
#[test]
fn no_unsigned_psbt_all_match_is_4() {
    let k = Key::Seed(P0);
    let mut fx = Fx::new(vec![Kind::Wpkh(k.clone())], 1);
    put_ecdsa(&mut fx, 0, &k, N::LowR, 1);
    let o = check(&ser(&fx.psbt), None, &[]);
    assert_eq!(o.code, 4);
    assert_eq!(verdicts(&o), vec![("match".into(), None)]);
    assert!(notes(&o).contains(&"expectations-from-device".to_string()));
    let t = run_with(
        ENTROPY,
        &["--psbt", &Files::new().put("d", &ser(&fx.psbt))],
        false,
    );
    assert!(t.stdout.contains("expectations taken from the device's own PSBT; give --unsigned-psbt to check against yours"));
}

fn wsh_2of3(a: Key, b: Key, c: Key) -> Kind {
    Kind::WshMulti(2, vec![a, b, c])
}

/// §8: operator PSBT already holding a cosigner's `partial_sigs`: device keeps
/// it → 0; device drops or changes it → 2.
#[test]
fn held_cosigner_signature_kept_dropped_changed() {
    let s = Key::Seed(P0);
    let mut fx = Fx::new(vec![wsh_2of3(Key::Cos(1), s.clone(), Key::Cos(2))], 1);
    let cos = put_ecdsa(&mut fx, 0, &Key::Cos(1), N::C(0), 1);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(verdicts(&o).contains(&("not-this-seed".into(), None)));
    let mut dropped = fx.clone();
    dropped.psbt.inputs[0]
        .partial_sigs
        .remove(&Key::Cos(1).pk());
    assert_eq!(check(&ser(&dropped.psbt), Some(&op), &[]).code, 2);
    let mut changed = fx.clone();
    let m = fx.msg_ecdsa(0, 1);
    let other = sign_at(&m, &cos_sk(1), 5);
    assert_ne!(other, cos);
    changed.psbt.inputs[0].partial_sigs.insert(
        Key::Cos(1).pk(),
        bitcoin::ecdsa::Signature {
            signature: other,
            sighash_type: EcdsaSighashType::All,
        },
    );
    assert_eq!(check(&ser(&changed.psbt), Some(&op), &[]).code, 2);
}

/// Strip an operator PSBT to what a minimal coordinator sends (no UTXOs, no
/// records), as the device then fills in.
fn bare_operator(fx: &Fx) -> Psbt {
    let mut p = fx.psbt.clone();
    for i in &mut p.inputs {
        i.non_witness_utxo = None;
        i.witness_utxo = None;
        i.bip32_derivation.clear();
    }
    p
}

/// A change output to the seed (P2WPKH at m/84h/1h/0h/1/0).
fn with_change(fx: &mut Fx) -> Key {
    let ck = Key::Seed("m/84h/1h/0h/1/0");
    fx.psbt.unsigned_tx.output.push(TxOut {
        value: Amount::from_sat(10_000),
        script_pubkey: ScriptBuf::new_p2wpkh(&ck.pk().wpubkey_hash().unwrap()),
    });
    fx.psbt.outputs.push(Default::default());
    ck
}

/// §8: Core-style returned PSBT → 4 (`device-completed-psbt`), not 0 and not
/// 2; added `non_witness_utxo` with a wrong hash → 2; added unknown or
/// proprietary pair → 2; added cosigner record → 4.
#[test]
fn core_style_completion() {
    let s = Key::Seed(P0);
    let mut fx = Fx::new(vec![Kind::Wpkh(s.clone())], 1);
    let ck = with_change(&mut fx);
    let op = bare_operator(&fx);
    let mut dev = fx.clone();
    dev.psbt.outputs[1]
        .bip32_derivation
        .insert(ck.pk().inner, ck.source());
    put_ecdsa(&mut dev, 0, &s, N::LowR, 1);
    let o = check(&ser(&dev.psbt), Some(&ser(&op)), &[]);
    assert_eq!(o.code, 4, "{}", o.stdout);
    assert!(notes(&o).contains(&"device-completed-psbt".to_string()));
    assert_eq!(verdicts(&o), vec![("match".into(), None)]);
    // Wrong-hash non_witness_utxo.
    let mut bad = dev.clone();
    bad.psbt.inputs[0]
        .non_witness_utxo
        .as_mut()
        .unwrap()
        .lock_time = absolute::LockTime::from_consensus(99);
    bad.psbt.inputs[0].witness_utxo = None;
    assert_eq!(check(&ser(&bad.psbt), Some(&ser(&op)), &[]).code & 2, 2);
    // Unknown and proprietary pairs.
    let b = set_pair(&ser(&dev.psbt), in_map(0), vec![0x77, 1], vec![1]);
    assert_eq!(check(&b, Some(&ser(&op)), &[]).code & 2, 2);
    let b = set_pair(
        &ser(&dev.psbt),
        in_map(0),
        vec![0xfc, 2, b'x', b'y', 0],
        vec![1],
    );
    assert_eq!(check(&b, Some(&ser(&op)), &[]).code & 2, 2);
    // Added cosigner record (P2WSH input).
    let mut fx = Fx::new(vec![wsh_2of3(s.clone(), Key::Cos(1), Key::Cos(2))], 1);
    fx.psbt.inputs[0]
        .bip32_derivation
        .remove(&Key::Cos(1).pk().inner);
    let op = ser(&fx.psbt);
    let mut dev = fx.clone();
    dev.psbt.inputs[0]
        .bip32_derivation
        .insert(Key::Cos(1).pk().inner, Key::Cos(1).source());
    put_ecdsa(&mut dev, 0, &s, N::LowR, 1);
    let o = check(&ser(&dev.psbt), Some(&op), &[]);
    assert_eq!(o.code, 4, "{}", o.stdout);
    assert!(notes(&o).contains(&"record-from-device".to_string()));
}

/// §8: `non_witness_utxo` dropped with all inputs taproot and no ACP →
/// accepted (4); dropped otherwise → 2; dropped with an ANYONECANPAY input → 2.
#[test]
fn dropped_non_witness_utxo() {
    let k = Key::Seed(P2);
    let mut fx = Fx::new(vec![Kind::Tr(k.clone(), vec![])], 1);
    let op = ser(&fx.psbt);
    put_key_path(&mut fx, 0, &k, A::Zero, 0);
    fx.psbt.inputs[0].non_witness_utxo = None;
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 4, "{}", o.stdout);
    // ACP signature: dropped is 2.
    let mut fx = Fx::new(vec![Kind::Tr(k.clone(), vec![])], 1);
    let mut opp = fx.psbt.clone();
    opp.inputs[0].sighash_type = Some(PsbtSighashType::from(TapSighashType::AllPlusAnyoneCanPay));
    fx.psbt.inputs[0].sighash_type = opp.inputs[0].sighash_type;
    put_key_path(&mut fx, 0, &k, A::Zero, 0x81);
    fx.psbt.inputs[0].non_witness_utxo = None;
    let o = check(&ser(&fx.psbt), Some(&ser(&opp)), &[]);
    assert_eq!(o.code & 2, 2, "{}", o.stdout);
    // A segwit v0 input: dropped is 2.
    let s = Key::Seed(P0);
    let mut fx = Fx::new(vec![Kind::Wpkh(s.clone())], 1);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
    fx.psbt.inputs[0].non_witness_utxo = None;
    assert_eq!(check(&ser(&fx.psbt), Some(&op), &[]).code & 2, 2);
}

/// §8: maps written in another key order → no difference reported; operator
/// PSBT already complete and device changed nothing → 0.
#[test]
fn key_order_is_not_a_difference() {
    let s = Key::Seed(P0);
    let mut fx = Fx::new(vec![wsh_2of3(s.clone(), Key::Cos(1), Key::Cos(2))], 1);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
    let dev = edit(&ser(&fx.psbt), in_map(0), |m| m.reverse());
    assert_ne!(dev, ser(&fx.psbt));
    let o = check(&dev, Some(&op), &[]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(o.json["inputs"].as_array().unwrap().is_empty());
}

/// §8: added output `tap_tree` committing to the change output key → 4; one
/// not committing → 2; added output `tap_internal_key` with no `tap_tree`
/// for `tr(KEY)` change → 4.
#[test]
fn output_tap_tree_and_internal_key() {
    let s = Key::Seed(P0);
    let mut fx = Fx::new(vec![Kind::Wpkh(s.clone())], 1);
    let cik = Key::Seed("m/86h/1h/0h/1/0");
    let leaf = Leaf::Pk(Key::Seed("m/86h/1h/0h/1/1"));
    let info = spend_info(&cik, std::slice::from_ref(&leaf));
    fx.psbt.unsigned_tx.output.push(TxOut {
        value: Amount::from_sat(10_000),
        script_pubkey: ScriptBuf::new_p2tr_tweaked(info.output_key()),
    });
    fx.psbt.outputs.push(Default::default());
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
    let tree = bitcoin::taproot::TapTree::try_from(
        TaprootBuilder::new().add_leaf(0, leaf.script()).unwrap(),
    )
    .unwrap();
    let mut good = fx.clone();
    good.psbt.outputs[1].tap_internal_key = Some(cik.x());
    good.psbt.outputs[1].tap_tree = Some(tree);
    let o = check(&ser(&good.psbt), Some(&op), &[]);
    assert_eq!(o.code, 4, "{}", o.stdout);
    let other = Leaf::Pk(Key::Cos(3));
    let mut bad = fx.clone();
    bad.psbt.outputs[1].tap_internal_key = Some(cik.x());
    bad.psbt.outputs[1].tap_tree = Some(
        bitcoin::taproot::TapTree::try_from(
            TaprootBuilder::new().add_leaf(0, other.script()).unwrap(),
        )
        .unwrap(),
    );
    assert_eq!(check(&ser(&bad.psbt), Some(&op), &[]).code & 2, 2);
    // tr(KEY) change.
    let mut fx = Fx::new(vec![Kind::Wpkh(s.clone())], 1);
    let info = spend_info(&cik, &[]);
    fx.psbt.unsigned_tx.output.push(TxOut {
        value: Amount::from_sat(10_000),
        script_pubkey: ScriptBuf::new_p2tr_tweaked(info.output_key()),
    });
    fx.psbt.outputs.push(Default::default());
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
    fx.psbt.outputs[1].tap_internal_key = Some(cik.x());
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 4, "{}", o.stdout);
}

/// §8: added seed record at a wrong path → 2; `witness_utxo` supplied only by
/// the device → 4 `utxo-from-device`.
#[test]
fn added_seed_record_wrong_path_and_utxo_from_device() {
    let s = Key::Seed(P0);
    let mut fx = Fx::new(vec![Kind::Wpkh(s.clone())], 1);
    let mut op = fx.psbt.clone();
    op.inputs[0].bip32_derivation.clear();
    put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
    let mut bad = fx.clone();
    bad.psbt.inputs[0]
        .bip32_derivation
        .insert(s.pk().inner, (fp(), path(P1)));
    let o = check(&ser(&bad.psbt), Some(&ser(&op)), &[]);
    assert_eq!(o.code & 2, 2, "{}", o.stdout);
    // utxo-from-device: the operator gave no UTXO at all.
    let mut op = fx.psbt.clone();
    op.inputs[0].witness_utxo = None;
    op.inputs[0].non_witness_utxo = None;
    op.inputs[0].partial_sigs.clear();
    let mut dev = fx.clone();
    dev.psbt.inputs[0].non_witness_utxo = None;
    let o = check(&ser(&dev.psbt), Some(&ser(&op)), &[]);
    assert_eq!(o.code, 4, "{}", o.stdout);
    assert!(notes(&o).contains(&"utxo-from-device".to_string()));
}

// ----- finalizing (test side) -----

fn finalize(fx: &Fx, i: usize, sigs: &[Vec<u8>]) -> (ScriptBuf, Witness) {
    let (_, r, w) = fx.kinds[i].scripts();
    let push = |items: &[Vec<u8>]| {
        let mut b = Builder::new();
        for it in items {
            b = b.push_slice(<&bitcoin::script::PushBytes>::try_from(&it[..]).unwrap());
        }
        b.into_script()
    };
    match &fx.kinds[i] {
        Kind::Pkh(k) => (push(&[sigs[0].clone(), k.pk().to_bytes()]), Witness::new()),
        Kind::ShMulti(..) => {
            let mut v = vec![vec![]];
            v.extend(sigs.iter().cloned());
            v.push(r.unwrap().to_bytes());
            (push(&v), Witness::new())
        }
        Kind::Wpkh(k) => (
            ScriptBuf::new(),
            Witness::from_slice(&[sigs[0].clone(), k.pk().to_bytes()]),
        ),
        Kind::ShWpkh(k) => (
            push(&[r.unwrap().to_bytes()]),
            Witness::from_slice(&[sigs[0].clone(), k.pk().to_bytes()]),
        ),
        Kind::WshMulti(..) | Kind::ShWshMulti(..) => {
            let mut v = vec![vec![]];
            v.extend(sigs.iter().cloned());
            v.push(w.unwrap().to_bytes());
            let ss = if let Some(r) = r {
                push(&[r.to_bytes()])
            } else {
                ScriptBuf::new()
            };
            (ss, Witness::from_slice(&v))
        }
        Kind::Tr(..) => (ScriptBuf::new(), Witness::from_slice(sigs)),
        Kind::WshScript(..) => {
            let mut v = sigs.to_vec();
            v.push(w.unwrap().to_bytes());
            (ScriptBuf::new(), Witness::from_slice(&v))
        }
    }
}

/// Signatures in script order for a multisig input (CHECKMULTISIG order).
fn ordered_sigs(fx: &Fx, i: usize, signers: &[Key]) -> Vec<Vec<u8>> {
    let keys = fx.kinds[i].keys();
    keys.iter()
        .filter(|k| signers.iter().any(|s| s.pk() == k.pk()))
        .map(|k| {
            let sig = &fx.psbt.inputs[i].partial_sigs[&k.pk()];
            sig.to_vec()
        })
        .collect()
}

fn as_signed_tx(fx: &Fx, finals: &[(ScriptBuf, Witness)]) -> String {
    let mut tx = fx.psbt.unsigned_tx.clone();
    for (i, (ss, w)) in finals.iter().enumerate() {
        tx.input[i].script_sig = ss.clone();
        tx.input[i].witness = w.clone();
    }
    hex::encode(bitcoin::consensus::serialize(&tx))
}

fn run_signed_tx(op: &[u8], txhex: &str, extra: &[&str]) -> Out {
    let f = Files::new();
    let mut a = vec![
        "--unsigned-psbt".to_string(),
        f.put("op", op),
        "--signed-tx".into(),
        f.put("tx", txhex.as_bytes()),
    ];
    a.extend(extra.iter().map(|s| s.to_string()));
    let r: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    run(&r)
}

/// §8: 2-of-3 finalized with a surplus cosigner signature left out → 4
/// `cosigner-signature-omitted`.
#[test]
fn finalized_2of3_surplus_cosigner_omitted() {
    let s = Key::Seed(P0);
    let mut fx = Fx::new(vec![wsh_2of3(Key::Cos(1), s.clone(), Key::Cos(2))], 1);
    put_ecdsa(&mut fx, 0, &Key::Cos(1), N::C(0), 1);
    put_ecdsa(&mut fx, 0, &Key::Cos(2), N::C(0), 1);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
    let (ss, w) = finalize(&fx, 0, &ordered_sigs(&fx, 0, &[Key::Cos(1), s.clone()]));
    let mut dev = fx.clone();
    let inp = &mut dev.psbt.inputs[0];
    inp.partial_sigs.clear();
    inp.final_script_sig = Some(ss);
    inp.final_script_witness = Some(w);
    let o = check(&ser(&dev.psbt), Some(&op), &[]);
    assert_eq!(o.code, 4, "{}", o.stdout);
    assert!(notes(&o).contains(&"cosigner-signature-omitted".to_string()));
    // The 4 is also forced by `device-finalized-psbt`, so check the rule by
    // contrast: an operator PSBT holding only the signature the stack keeps
    // has nothing omitted.
    let mut only1 = Fx::new(vec![wsh_2of3(Key::Cos(1), s.clone(), Key::Cos(2))], 1);
    put_ecdsa(&mut only1, 0, &Key::Cos(1), N::C(0), 1);
    let op1 = ser(&only1.psbt);
    let o = check(&ser(&dev.psbt), Some(&op1), &[]);
    assert_eq!(o.code, 4, "{}", o.stdout);
    let n = notes(&o);
    assert!(n.contains(&"device-finalized-psbt".to_string()), "{n:?}");
    assert!(
        !n.contains(&"cosigner-signature-omitted".to_string()),
        "{n:?}"
    );
}

/// §8: finalized device PSBT (Core removal, BIP 174 full clear, BDK clearing
/// output records, finals added with nothing removed) → 4
/// `device-finalized-psbt`, not 2; the same device's extracted transaction via
/// `--signed-tx` with `--unsigned-psbt` → 0.
#[test]
fn finalized_device_psbt_shapes_and_extracted_tx() {
    let s = Key::Seed(P0);
    let mut fx = Fx::new(vec![Kind::Wpkh(s.clone())], 1);
    let ck = with_change(&mut fx);
    fx.psbt.outputs[1]
        .bip32_derivation
        .insert(ck.pk().inner, ck.source());
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
    let sig = fx.psbt.inputs[0].partial_sigs[&s.pk()].to_vec();
    let (ss, w) = finalize(&fx, 0, &[sig]);
    type Shape<'s> = (&'s str, Box<dyn Fn(&mut Psbt)>);
    let shapes: Vec<Shape> = vec![
        (
            "core",
            Box::new(|p: &mut Psbt| {
                let i = &mut p.inputs[0];
                i.partial_sigs.clear();
                i.bip32_derivation.clear();
                i.sighash_type = None;
            }),
        ),
        (
            "bip174-full-clear",
            Box::new(|p: &mut Psbt| {
                let i = &mut p.inputs[0];
                i.partial_sigs.clear();
                i.bip32_derivation.clear();
                i.non_witness_utxo = None;
            }),
        ),
        (
            "bdk-output-records",
            Box::new(|p: &mut Psbt| {
                p.inputs[0].partial_sigs.clear();
                p.outputs[1].bip32_derivation.clear();
            }),
        ),
        ("nothing-removed", Box::new(|_p: &mut Psbt| {})),
    ];
    for (name, f) in shapes {
        let mut d = fx.psbt.clone();
        d.inputs[0].final_script_sig = Some(ss.clone());
        d.inputs[0].final_script_witness = Some(w.clone());
        f(&mut d);
        let o = check(&ser(&d), Some(&op), &[]);
        assert_eq!(o.code, 4, "{name}: {}", o.stdout);
        assert!(
            notes(&o).contains(&"device-finalized-psbt".to_string()),
            "{name}"
        );
        assert_eq!(verdicts(&o), vec![("match".into(), None)], "{name}");
    }
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[(ss, w)]), &[]);
    assert_eq!(o.code, 0, "{}", o.stdout);
}

/// §8: `--signed-tx` 2-of-3 where the operator's PSBT held cosigner
/// signatures A and C and the device holds B: stack {A,B} or {B,C} → 4
/// `cosigner-signature-omitted`; a stack carrying A altered → 2; a stack
/// carrying a verifying signature by a cosigner whose signature the
/// operator's PSBT did not hold → that signature `not-this-seed`, run
/// unaffected.
#[test]
fn signed_tx_2of3_cosigner_rule() {
    let a = Key::Cos(1);
    let b = Key::Seed(P0);
    let c = Key::Cos(2);
    let mut fx = Fx::new(vec![wsh_2of3(a.clone(), b.clone(), c.clone())], 1);
    put_ecdsa(&mut fx, 0, &a, N::C(0), 1);
    put_ecdsa(&mut fx, 0, &c, N::C(0), 1);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &b, N::LowR, 1);
    for pair in [[a.clone(), b.clone()], [b.clone(), c.clone()]] {
        let fin = finalize(&fx, 0, &ordered_sigs(&fx, 0, &pair));
        let o = run_signed_tx(&op, &as_signed_tx(&fx, &[fin]), &[]);
        assert_eq!(o.code, 4, "{pair:?}: {}", o.stdout);
        assert!(notes(&o).contains(&"cosigner-signature-omitted".to_string()));
    }
    // A altered (another valid signature by A).
    let mut alt = fx.clone();
    let m = fx.msg_ecdsa(0, 1);
    alt.psbt.inputs[0].partial_sigs.insert(
        a.pk(),
        bitcoin::ecdsa::Signature {
            signature: sign_at(&m, &a.sk(), 9),
            sighash_type: EcdsaSighashType::All,
        },
    );
    let fin = finalize(&alt, 0, &ordered_sigs(&alt, 0, &[a.clone(), b.clone()]));
    assert_eq!(run_signed_tx(&op, &as_signed_tx(&fx, &[fin]), &[]).code, 2);
    // Coordinator-merged: the operator held only C; the stack carries A and B.
    let mut fx2 = Fx::new(vec![wsh_2of3(a.clone(), b.clone(), c.clone())], 1);
    put_ecdsa(&mut fx2, 0, &c, N::C(0), 1);
    let op2 = ser(&fx2.psbt);
    put_ecdsa(&mut fx2, 0, &a, N::C(0), 1);
    put_ecdsa(&mut fx2, 0, &b, N::LowR, 1);
    let fin = finalize(&fx2, 0, &ordered_sigs(&fx2, 0, &[a.clone(), b.clone()]));
    let o = run_signed_tx(&op2, &as_signed_tx(&fx2, &[fin]), &[]);
    let v = verdicts(&o);
    assert!(
        v.contains(&("not-this-seed".into(), None)) && v.contains(&("match".into(), None)),
        "{}",
        o.stdout
    );
    // C (held) omitted as surplus: 4, from that rule alone.
    assert_eq!(o.code, 4);
    assert_eq!(notes(&o), vec!["cosigner-signature-omitted".to_string()]);
}

/// §8: P2SH-P2WPKH change with an added redeem script and no record → 4;
/// P2WSH change with a device-added `witness_script` hashing to the spk and a
/// seed record → 4; P2SH-P2WPKH change with redeem script and seed record → 4;
/// a script not hashing → 2.
#[test]
fn output_scripts_added_by_the_device() {
    let s = Key::Seed(P0);
    let base = |spk: ScriptBuf| {
        let mut fx = Fx::new(vec![Kind::Wpkh(s.clone())], 1);
        fx.psbt.unsigned_tx.output.push(TxOut {
            value: Amount::from_sat(10_000),
            script_pubkey: spk,
        });
        fx.psbt.outputs.push(Default::default());
        let op = ser(&fx.psbt);
        put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
        (fx, op)
    };
    let ck = Key::Seed("m/49h/1h/0h/1/0");
    let (_, r, _) = Kind::ShWpkh(ck.clone()).scripts();
    let (spk, _, _) = Kind::ShWpkh(ck.clone()).scripts();
    let (mut fx, op) = base(spk.clone());
    fx.psbt.outputs[1].redeem_script = r.clone();
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 4, "{}", o.stdout);
    fx.psbt.outputs[1]
        .bip32_derivation
        .insert(ck.pk().inner, ck.source());
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 4, "{}", o.stdout);
    let mut bad = fx.clone();
    bad.psbt.outputs[1].redeem_script = Some(ScriptBuf::new_p2wpkh(
        &Key::Cos(1).pk().wpubkey_hash().unwrap(),
    ));
    bad.psbt.outputs[1].bip32_derivation.clear();
    assert_eq!(check(&ser(&bad.psbt), Some(&op), &[]).code & 2, 2);
    // P2WSH change.
    let wk = Kind::WshMulti(1, vec![Key::Seed("m/48h/1h/0h/2h/1/0"), Key::Cos(1)]);
    let (spk, _, w) = wk.scripts();
    let (mut fx, op) = base(spk);
    fx.psbt.outputs[1].witness_script = w;
    let sk = Key::Seed("m/48h/1h/0h/2h/1/0");
    fx.psbt.outputs[1]
        .bip32_derivation
        .insert(sk.pk().inner, sk.source());
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 4, "{}", o.stdout);
}

/// §8: seed internal key, key path signed plus every leaf → 0; key path plus
/// some leaves → 4 (`partial-leaf-set`).
#[test]
fn seed_internal_key_with_leaf_extras() {
    let ik = Key::Seed(P2);
    let l1 = Leaf::Pk(Key::Seed(P3));
    let l2 = Leaf::Pk(Key::Seed("m/86h/1h/0h/0/2"));
    let mut fx = Fx::new(vec![Kind::Tr(ik.clone(), vec![l1.clone(), l2.clone()])], 1);
    let op = ser(&fx.psbt);
    put_key_path(&mut fx, 0, &ik, A::Zero, 0);
    put_script_path(&mut fx, 0, &Key::Seed(P3), &l1, A::Zero);
    let some = fx.clone();
    put_script_path(&mut fx, 0, &Key::Seed("m/86h/1h/0h/0/2"), &l2, A::Zero);
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert_eq!(verdicts(&o).len(), 3);
    let o = check(&ser(&some.psbt), Some(&op), &[]);
    assert_eq!(o.code, 4, "{}", o.stdout);
    assert!(notes(&o).contains(&"partial-leaf-set".to_string()));
}

/// §8: device PSBT with an extra `partial_sigs` entry under a non-operand
/// key, or an added proprietary pair → 2.
#[test]
fn extra_partial_sig_or_proprietary_pair_is_2() {
    let s = Key::Seed(P0);
    let mut fx = Fx::new(vec![Kind::Wpkh(s.clone())], 1);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
    let mut extra = fx.clone();
    put_ecdsa(&mut extra, 0, &Key::Cos(5), N::C(0), 1);
    let o = check(&ser(&extra.psbt), Some(&op), &[]);
    assert_eq!(o.code & 2, 2, "{}", o.stdout);
    assert!(errors(&o).contains(&"unexpected-signature".to_string()));
    let b = set_pair(
        &ser(&fx.psbt),
        out_map(&fx, 0),
        vec![0xfc, 1, b'a', 0],
        vec![9],
    );
    assert_eq!(check(&b, Some(&op), &[]).code & 2, 2);
}

/// §8: `--signed-tx` without `--unsigned-psbt` → 64; witness with an extra
/// element or an added annex → 2.
#[test]
fn signed_tx_usage_and_witness_shape() {
    let f = Files::new();
    let o = run(&["--signed-tx", &f.put("tx", b"00")]);
    assert_eq!(o.code, 64);
    let s = Key::Seed(P0);
    let mut fx = Fx::new(vec![Kind::Wpkh(s.clone())], 1);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
    let sig = fx.psbt.inputs[0].partial_sigs[&s.pk()].to_vec();
    let w = Witness::from_slice(&[sig.clone(), s.pk().to_bytes(), vec![1]]);
    assert_eq!(
        run_signed_tx(&op, &as_signed_tx(&fx, &[(ScriptBuf::new(), w)]), &[]).code,
        2
    );
    // Annex on a taproot key path.
    let k = Key::Seed(P2);
    let mut fx = Fx::new(vec![Kind::Tr(k.clone(), vec![])], 1);
    let op = ser(&fx.psbt);
    let sg = put_key_path(&mut fx, 0, &k, A::Zero, 0);
    let w = Witness::from_slice(&[sg.as_ref().to_vec(), vec![0x50, 1]]);
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[(ScriptBuf::new(), w)]), &[]);
    assert_eq!(o.code, 2, "{}", o.stdout);
    assert!(errors(&o).contains(&"unexpected-witness-data".to_string()));
}

/// §8: pinned `bip340-zero-aux` with random aux → 1; pinned `rfc6979` with a
/// first-low-R deciding signature → `variant-not-pinned`.
#[test]
fn pinned_variants() {
    let k = Key::Seed(P2);
    let mut fx = Fx::new(vec![Kind::Tr(k.clone(), vec![])], 1);
    let op = ser(&fx.psbt);
    put_key_path(&mut fx, 0, &k, A::Aux(3), 0);
    let o = check(&ser(&fx.psbt), Some(&op), &["--variant", "bip340-zero-aux"]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    let s = Key::Seed(P0);
    let mut fx = deciding_fx(vec![Kind::Wpkh(s.clone())], 0, &s);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
    let o = check(&ser(&fx.psbt), Some(&op), &["--variant", "rfc6979"]);
    assert_eq!(o.code, 1);
    assert_eq!(
        verdicts(&o),
        vec![("mismatch".into(), Some("variant-not-pinned".into()))]
    );
}

/// §8: script path with leaf version ≠ 0xc0 → 2.
#[test]
fn leaf_version_other_than_c0_is_2() {
    let ik = Key::Cos(4);
    let leaf_key = Key::Seed(P3);
    let script = Leaf::Pk(leaf_key.clone()).script();
    let ver = LeafVersion::from_consensus(0xc2).unwrap();
    let info = TaprootBuilder::new()
        .add_leaf_with_ver(0, script.clone(), ver)
        .unwrap()
        .finalize(&secp(), ik.x())
        .unwrap();
    let mut fx = Fx::new(vec![Kind::Tr(ik.clone(), vec![])], 1);
    let spk = ScriptBuf::new_p2tr_tweaked(info.output_key());
    let f = funding(0, &spk);
    fx.psbt.unsigned_tx.input[0].previous_output = OutPoint {
        txid: f.compute_txid(),
        vout: 0,
    };
    let i = &mut fx.psbt.inputs[0];
    i.non_witness_utxo = Some(f.clone());
    i.witness_utxo = Some(f.output[0].clone());
    i.tap_merkle_root = info.merkle_root();
    let cb = info.control_block(&(script.clone(), ver)).unwrap();
    i.tap_scripts.insert(cb, (script, ver));
    i.tap_key_origins
        .insert(leaf_key.x(), (vec![], leaf_key.source()));
    let op = ser(&fx.psbt);
    let o = check(&op, Some(&op), &[]);
    assert_eq!(o.code & 2, 2, "{}", o.stdout);
    assert!(errors(&o).contains(&"leaf-version".to_string()));
}

/// Search a fixture lock time so the taproot key-path facts hold, and assert.
fn taproot_parity_fx(
    leaves: Vec<Leaf>,
    want_odd_internal: bool,
    want_odd_output: bool,
    want_odd_r: bool,
) -> (Fx, Key) {
    for idx in 0..200u32 {
        let p: &'static str = Box::leak(format!("m/86h/1h/0h/0/{idx}").into_boxed_str());
        let ik = Key::Seed(p);
        let (_, ip) = ik.sk().x_only_public_key(&secp());
        if (ip == Parity::Odd) != want_odd_internal {
            continue;
        }
        let info = spend_info(&ik, &leaves);
        if (info.output_key_parity() == Parity::Odd) != want_odd_output {
            continue;
        }
        for lock in 0..50 {
            let fx = Fx::new(vec![Kind::Tr(ik.clone(), leaves.clone())], lock);
            let kp = tap_keypair(&fx, 0, &ik, true);
            let m = fx.msg_tap(0, 0, None);
            if bip340_raw_r_is_odd(&kp, &m) == want_odd_r {
                return (fx, ik);
            }
        }
    }
    panic!("no fixture with those parities");
}

/// BIP 340's nonce before its even-R negation, computed here independently
/// (zero aux): R' = k'·G with k' = H_nonce(d' XOR H_aux(0³²) ‖ P ‖ m).
fn bip340_raw_r_is_odd(kp: &Keypair, m: &Message) -> bool {
    let tagged = |tag: &str, parts: &[&[u8]]| {
        let t = sha256::Hash::hash(tag.as_bytes());
        let mut e = sha256::Hash::engine();
        e.input(t.as_ref());
        e.input(t.as_ref());
        for p in parts {
            e.input(p);
        }
        sha256::Hash::from_engine(e).to_byte_array()
    };
    let (px, parity) = kp.x_only_public_key();
    let mut d = SecretKey::from_keypair(kp);
    if parity == Parity::Odd {
        d = d.negate();
    }
    let aux = tagged("BIP0340/aux", &[&[0u8; 32]]);
    let mut t = d.secret_bytes();
    for (a, b) in t.iter_mut().zip(aux) {
        *a ^= b;
    }
    let k = tagged("BIP0340/nonce", &[&t, &px.serialize(), m.as_ref()]);
    let k = SecretKey::from_slice(&k).unwrap();
    k.public_key(&secp()).x_only_public_key().1 == Parity::Odd
}

/// §8: taproot key path (with and without a merkle root) and script path,
/// zero aux → `match`; random aux → `unverifiable` (4). Fixtures cover odd and
/// even y for the internal key, the output key and the nonce R.
#[test]
fn taproot_zero_aux_and_random_aux() {
    let leaf = || vec![Leaf::Pk(Key::Cos(6))];
    for (leaves, oi, oo, or) in [
        (vec![], false, false, false),
        (vec![], true, true, true),
        (leaf(), true, false, true),
        (leaf(), false, true, false),
    ] {
        let (mut fx, ik) = taproot_parity_fx(leaves.clone(), oi, oo, or);
        let op = ser(&fx.psbt);
        let mut rnd = fx.clone();
        put_key_path(&mut fx, 0, &ik, A::Zero, 0);
        let o = check(&ser(&fx.psbt), Some(&op), &[]);
        assert_eq!(o.code, 0, "{oi}{oo}{or}: {}", o.stdout);
        put_key_path(&mut rnd, 0, &ik, A::Aux(1), 0);
        let o = check(&ser(&rnd.psbt), Some(&op), &[]);
        assert_eq!(o.code, 4);
        assert_eq!(verdicts(&o), vec![("unverifiable".into(), None)]);
    }
    // Script path (internal key a cosigner's).
    let lk = Key::Seed(P3);
    let leaf = Leaf::Pk(lk.clone());
    let mut fx = Fx::new(vec![Kind::Tr(Key::Cos(7), vec![leaf.clone()])], 1);
    let op = ser(&fx.psbt);
    let mut rnd = fx.clone();
    put_script_path(&mut fx, 0, &lk, &leaf, A::Zero);
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    put_script_path(&mut rnd, 0, &lk, &leaf, A::Aux(2));
    assert_eq!(check(&ser(&rnd.psbt), Some(&op), &[]).code, 4);
}

/// §8: mixed run (one deciding signature ground, one not) under `auto` →
/// `variant-inconsistent` (1); pinned variant against the other → 1.
#[test]
fn mixed_variants_under_auto() {
    let a = Key::Seed(P0);
    let b = Key::Seed(P1);
    let kinds = vec![Kind::Wpkh(a.clone()), Kind::Wpkh(b.clone())];
    let fx = (0..5000)
        .map(|l| Fx::new(kinds.clone(), l))
        .find(|fx| {
            first_low_r(&fx.msg_ecdsa(0, 1), &a.sk()) >= 2
                && first_low_r(&fx.msg_ecdsa(1, 1), &b.sk()) >= 1
        })
        .unwrap();
    let op = ser(&fx.psbt);
    let mut fx = fx;
    put_ecdsa(&mut fx, 0, &a, N::LowR, 1);
    put_ecdsa(&mut fx, 1, &b, N::C(0), 1);
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    assert_eq!(
        verdicts(&o),
        vec![("mismatch".into(), Some("variant-inconsistent".into())); 2]
    );
    let o = check(&ser(&fx.psbt), Some(&op), &["--variant", "rfc6979-low-r"]);
    assert_eq!(o.code, 1);
    assert_eq!(verdicts(&o)[0], ("match".into(), None));
}

/// §8: signature with a non-requested sighash type → `sighash-not-requested`;
/// taproot 65-byte ALL where DEFAULT implied → same.
#[test]
fn non_requested_sighash_types() {
    let s = Key::Seed(P0);
    let mut fx = Fx::new(vec![Kind::Wpkh(s.clone())], 1);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &s, N::LowR, 0x83);
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(
        verdicts(&o),
        vec![("mismatch".into(), Some("sighash-not-requested".into()))]
    );
    let k = Key::Seed(P2);
    let mut fx = Fx::new(vec![Kind::Tr(k.clone(), vec![])], 1);
    let op = ser(&fx.psbt);
    put_key_path(&mut fx, 0, &k, A::Zero, 1);
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 1);
    assert_eq!(
        verdicts(&o),
        vec![("mismatch".into(), Some("sighash-not-requested".into()))]
    );
}

/// §8: later grind counter → `grind-not-first`; random-nonce ECDSA →
/// `mismatch` and the run finishes in under 2 s.
#[test]
fn later_grind_counter_and_random_nonce() {
    let s = Key::Seed(P0);
    let fx0 = deciding_fx(vec![Kind::Wpkh(s.clone())], 0, &s);
    let first = first_low_r(&fx0.msg_ecdsa(0, 1), &s.sk());
    let later = (first + 1..)
        .find(|c| low_r(&sign_at(&fx0.msg_ecdsa(0, 1), &s.sk(), *c)))
        .unwrap();
    let op = ser(&fx0.psbt);
    let mut fx = fx0.clone();
    put_ecdsa(&mut fx, 0, &s, N::C(later), 1);
    let o = check(&ser(&fx.psbt), Some(&op), &["--variant", "rfc6979-low-r"]);
    assert_eq!(o.code, 1);
    assert_eq!(
        verdicts(&o),
        vec![("mismatch".into(), Some("grind-not-first".into()))]
    );
    assert_eq!(o.json["signatures"][0]["grind_counter"], later);
    let mut fx = fx0.clone();
    put_ecdsa(&mut fx, 0, &s, N::Rand(0xa5), 1);
    let t = std::time::Instant::now();
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert!(
        t.elapsed() < std::time::Duration::from_secs(2),
        "{:?}",
        t.elapsed()
    );
    assert_eq!(o.code, 1);
    assert_eq!(verdicts(&o), vec![("mismatch".into(), None)]);
}

/// §8: tampered signature → `invalid-signature` (2); no seed signature → 2
/// with the fingerprint in the message.
#[test]
fn tampered_and_no_seed_signature() {
    let s = Key::Seed(P0);
    let mut fx = Fx::new(vec![wsh_2of3(s.clone(), Key::Cos(1), Key::Cos(2))], 1);
    let op = ser(&fx.psbt);
    let sig = put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
    let mut c = sig.serialize_compact();
    c[40] ^= 1;
    let t = ecdsa::Signature::from_compact(&c).unwrap();
    fx.psbt.inputs[0].partial_sigs.insert(
        s.pk(),
        bitcoin::ecdsa::Signature {
            signature: t,
            sighash_type: EcdsaSighashType::All,
        },
    );
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 2);
    assert_eq!(verdicts(&o), vec![("invalid-signature".into(), None)]);
    // Another seed.
    let f = Files::new();
    let p = f.put("d", &ser(&fx.psbt));
    let other_fp = {
        let m = bip39::Mnemonic::from_entropy(&hex::decode(OTHER_ENTROPY).unwrap()).unwrap();
        Xpriv::new_master(bitcoin::NetworkKind::Test, &m.to_seed(""))
            .unwrap()
            .fingerprint(&secp())
    };
    let o = run_with(
        OTHER_ENTROPY,
        &[
            "--psbt",
            &p,
            "--unsigned-psbt",
            &f.put("o", &op),
            "--origin-path",
            P0,
        ],
        true,
    );
    assert_eq!(o.code & 2, 2, "{}", o.stdout);
    assert!(o.stderr.contains(&other_fp.to_string()), "{}", o.stderr);
}

/// §8: `--unsigned-psbt` + `--signed-tx` P2SH-P2WPKH → `match` (ntxid);
/// different ntxid → 2; neither or both of `--psbt` / `--signed-tx` → 64.
#[test]
fn signed_tx_p2sh_p2wpkh_and_ntxid() {
    let s = Key::Seed(P0);
    let mut fx = Fx::new(vec![Kind::ShWpkh(s.clone())], 1);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
    let sig = fx.psbt.inputs[0].partial_sigs[&s.pk()].to_vec();
    let fin = finalize(&fx, 0, &[sig]);
    let hx = as_signed_tx(&fx, &[fin.clone()]);
    let o = run_signed_tx(&op, &hx, &[]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert_eq!(verdicts(&o), vec![("match".into(), None)]);
    let mut other = fx.clone();
    other.psbt.unsigned_tx.lock_time = absolute::LockTime::from_consensus(77);
    let o = run_signed_tx(&op, &as_signed_tx(&other, &[fin]), &[]);
    assert_eq!(o.code, 2);
    let f = Files::new();
    let p = f.put("p", &op);
    assert_eq!(run(&[]).code, 64);
    assert_eq!(
        run(&[
            "--psbt",
            &p,
            "--signed-tx",
            &f.put("t", hx.as_bytes()),
            "--unsigned-psbt",
            &p
        ])
        .code,
        64
    );
}

/// §8: finalized P2WSH 2-of-3 holding two seed keys, via `--origin-path @0=…
/// @0=…` → two `match`es; finalized with no records and no path →
/// `no-key-info` (2).
#[test]
fn finalized_two_seed_keys_by_origin_path() {
    let a = Key::Seed(P0);
    let b = Key::Seed(P1);
    let mut fx = Fx::new(vec![wsh_2of3(a.clone(), Key::Cos(1), b.clone())], 1);
    put_ecdsa(&mut fx, 0, &a, N::LowR, 1);
    put_ecdsa(&mut fx, 0, &b, N::LowR, 1);
    let fin = finalize(&fx, 0, &ordered_sigs(&fx, 0, &[a.clone(), b.clone()]));
    let mut dev = fx.psbt.clone();
    let i = &mut dev.inputs[0];
    i.partial_sigs.clear();
    i.bip32_derivation.clear();
    i.witness_script = None;
    i.final_script_witness = Some(fin.1);
    let o = check(
        &ser(&dev),
        None,
        &[
            "--origin-path",
            &format!("@0={P0}"),
            "--origin-path",
            &format!("@0={P1}"),
        ],
    );
    assert_eq!(
        verdicts(&o),
        vec![("match".into(), None), ("match".into(), None)],
        "{}",
        o.stdout
    );
    let o = check(&ser(&dev), None, &[]);
    assert_eq!(o.code & 2, 2);
    assert!(errors(&o).contains(&"no-key-info".to_string()));
}

/// §8: legacy SIGHASH_SINGLE bug; `non_witness_utxo` hash mismatch → 2;
/// missing taproot prevout → 2, and with ACP → checked.
#[test]
fn sighash_single_bug_nwu_mismatch_and_taproot_prevouts() {
    // Two P2PKH inputs, one output: input 1 SIGHASH_SINGLE has no output.
    let a = Key::Seed(P0);
    let b = Key::Seed(P1);
    let mut fx = Fx::new(vec![Kind::Pkh(a.clone()), Kind::Pkh(b.clone())], 1);
    let mut op = fx.psbt.clone();
    op.inputs[1].sighash_type = Some(PsbtSighashType::from(EcdsaSighashType::Single));
    fx.psbt.inputs[1].sighash_type = op.inputs[1].sighash_type;
    put_ecdsa(&mut fx, 0, &a, N::LowR, 1);
    let m = fx.msg_ecdsa(1, 3);
    assert_eq!(m.as_ref()[0], 1, "the consensus value 1 (little-endian)");
    put_ecdsa(&mut fx, 1, &b, N::LowR, 3);
    let o = check(&ser(&fx.psbt), Some(&ser(&op)), &[]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(notes(&o).contains(&"legacy-sighash-single-bug".to_string()));
    // non_witness_utxo that hashes to another txid (in both copies).
    let mut bad = Fx::new(vec![Kind::Pkh(a.clone())], 1);
    bad.psbt.inputs[0]
        .non_witness_utxo
        .as_mut()
        .unwrap()
        .version = transaction::Version::ONE;
    let opb = ser(&bad.psbt);
    let o = check(&opb, Some(&opb), &[]);
    assert_eq!(o.code & 2, 2);
    // Taproot with another input's prevout missing.
    let k = Key::Seed(P2);
    let mut fx = Fx::new(
        vec![Kind::Tr(k.clone(), vec![]), Kind::Wpkh(Key::Cos(1))],
        1,
    );
    put_key_path(&mut fx, 0, &k, A::Zero, 0);
    let mut acp = Fx::new(
        vec![Kind::Tr(k.clone(), vec![]), Kind::Wpkh(Key::Cos(1))],
        1,
    );
    acp.psbt.inputs[0].sighash_type =
        Some(PsbtSighashType::from(TapSighashType::AllPlusAnyoneCanPay));
    put_key_path(&mut acp, 0, &k, A::Zero, 0x81);
    for f in [&mut fx, &mut acp] {
        f.psbt.inputs[1].witness_utxo = None;
        f.psbt.inputs[1].non_witness_utxo = None;
    }
    let mut op = fx.psbt.clone();
    op.inputs[0].tap_key_sig = None;
    let o = check(&ser(&fx.psbt), Some(&ser(&op)), &["--input", "0"]);
    assert_eq!(o.code, 2, "{}", o.stdout);
    assert!(errors(&o).contains(&"missing-prevout".to_string()));
    let mut op = acp.psbt.clone();
    op.inputs[0].tap_key_sig = None;
    let o = check(&ser(&acp.psbt), Some(&ser(&op)), &["--input", "0"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
}

/// §8: `--origin-path` fallback; disagreeing with a record → 2; `--input` out
/// of range → 2; two stdin readers → 64.
#[test]
fn origin_path_input_range_and_stdin() {
    let s = Key::Seed(P0);
    let mut fx = Fx::new(vec![Kind::Wpkh(s.clone())], 1);
    put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
    let mut norec = fx.psbt.clone();
    norec.inputs[0].bip32_derivation.clear();
    let o = check(&ser(&norec), Some(&ser(&norec)), &["--origin-path", P0]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    let o = check(
        &ser(&fx.psbt),
        None,
        &["--origin-path", "@0=m/84h/1h/0h/0/0"],
    );
    assert_eq!(o.code, 4, "agreeing path: {}", o.stdout);
    // A record with another fingerprint for the key the path derives.
    let mut lie = fx.psbt.clone();
    lie.inputs[0]
        .bip32_derivation
        .insert(s.pk().inner, (Fingerprint::from(COS_FP), path(P0)));
    let o = check(&ser(&lie), None, &["--origin-path", P0]);
    assert_eq!(o.code & 2, 2);
    assert!(errors(&o).contains(&"origin-path-disagrees".to_string()));
    let o = check(&ser(&fx.psbt), None, &["--input", "3"]);
    assert_eq!(o.code, 2);
    assert!(o.stdout.is_empty(), "no report: {}", o.stdout);
    assert_eq!(check(&ser(&fx.psbt), None, &["--input", "x"]).code, 64);
    assert_eq!(
        check(&ser(&fx.psbt), None, &["--origin-path", "m/zz"]).code,
        2
    );
    let o = run(&["--psbt", "-"]);
    assert_eq!(o.code, 64, "--from …=- and --psbt - both read stdin");
}

/// §8: binary PSBT containing 0x09/0x0a/0x20 reads intact; PSBT v2 → 2 named.
#[test]
fn binary_psbt_whitespace_bytes_and_v2() {
    let s = Key::Seed(P0);
    let mut found = None;
    for lock in 0..2000 {
        let mut fx = Fx::new(vec![Kind::Wpkh(s.clone())], lock);
        put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
        let b = ser(&fx.psbt);
        if [0x09u8, 0x0a, 0x20].iter().all(|x| b.contains(x)) && b.last() != Some(&0x20) {
            found = Some((fx, b));
            break;
        }
    }
    let (fx, b) = found.unwrap();
    assert!(b.ends_with(&[0]), "a PSBT ends with a map separator");
    let o = check(&b, None, &[]);
    assert_eq!(o.code, 4, "{}", o.stdout);
    // base64 with surrounding whitespace.
    use base64::Engine as _;
    let t = format!(
        "\n  {}\n",
        base64::engine::general_purpose::STANDARD.encode(&b)
    );
    assert_eq!(check(t.as_bytes(), None, &[]).code, 4);
    // v2.
    let v2 = set_pair(&b, 0, vec![0xfb], 2u32.to_le_bytes().to_vec());
    let o = check(&v2, None, &[]);
    assert_eq!(o.code, 2);
    assert!(o.stderr.contains("PSBT v2 (BIP 370)"), "{}", o.stderr);
    let _ = fx;
}

/// §8: secret on argv → 8, nothing printed; `--show-nonce` prints k and the
/// advisory line, exit unchanged.
#[test]
fn argv_secret_and_show_nonce() {
    let o = Command::cargo_bin("mnemonic")
        .unwrap()
        .args([
            "verify-nonce",
            "--from",
            &format!("entropy={ENTROPY}"),
            "--psbt",
            "x",
        ])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(8));
    assert!(o.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&o.stderr).contains(ENTROPY));
    let s = Key::Seed(P0);
    let mut fx = Fx::new(vec![Kind::Wpkh(s.clone())], 1);
    let op = ser(&fx.psbt);
    let sig = put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
    let o = check(&ser(&fx.psbt), Some(&op), &["--show-nonce"]);
    assert_eq!(o.code, 0);
    let k = o.json["signatures"][0]["observed_k"].as_str().unwrap();
    assert_eq!(k, o.json["signatures"][0]["expected_k"].as_str().unwrap());
    let kp = SecretKey::from_slice(&hex::decode(k).unwrap()).unwrap();
    assert_eq!(
        &kp.public_key(&secp()).serialize()[1..],
        &sig.serialize_compact()[..32],
        "k·G has x = r"
    );
    assert!(
        o.stderr
            .contains("warning: stdout carries private key material"),
        "{}",
        o.stderr
    );
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert!(o.json["signatures"][0].get("observed_k").is_none());
    // The advisory follows the report: one merged stream, in write order.
    let f = Files::new();
    let d = f.put("d", &ser(&fx.psbt));
    let u = f.put("u", &op);
    let bin = assert_cmd::cargo::cargo_bin("mnemonic");
    let o = std::process::Command::new("sh")
        .arg("-c")
        .arg(format!(
            "printf %s {ENTROPY} | '{}' verify-nonce --from entropy=- --psbt '{d}' --unsigned-psbt '{u}' --show-nonce 2>&1",
            bin.display()
        ))
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(0));
    let all = String::from_utf8(o.stdout).unwrap();
    let report_end = all.find("summary:").expect("report summary");
    let advisory = all
        .find("warning: stdout carries private key material")
        .expect("advisory");
    assert!(advisory > report_end, "{all}");
}

/// §8: mismatch + unverifiable → 5; JSON `exit_code` equals the process exit.
#[test]
fn mismatch_plus_unverifiable_is_5() {
    let s = Key::Seed(P0);
    let k = Key::Seed(P2);
    let mut fx = Fx::new(vec![Kind::Wpkh(s.clone()), Kind::Tr(k.clone(), vec![])], 1);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &s, N::Rand(1), 1);
    put_key_path(&mut fx, 1, &k, A::Aux(1), 0);
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 5, "{}", o.stdout);
    assert_eq!(o.json["exit_code"], 5);
}

/// §8: explanation: all eight entries with the right `seen` marks in text and
/// JSON; `--no-explain` removes them and nothing else.
#[test]
fn explanation_entries_and_no_explain() {
    let s = Key::Seed(P0);
    let k = Key::Seed(P2);
    let mut fx = non_deciding_fx(
        vec![Kind::Wpkh(s.clone()), Kind::Tr(k.clone(), vec![])],
        0,
        &s,
    );
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &s, N::C(0), 1);
    put_key_path(&mut fx, 1, &k, A::Aux(1), 0);
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    let ex = o.json["explanations"].as_array().unwrap();
    let types: Vec<&str> = ex.iter().map(|e| e["type"].as_str().unwrap()).collect();
    assert_eq!(
        types,
        [
            "nonce",
            "rfc6979",
            "rfc6979-low-r",
            "ecdsa-other",
            "bip340-zero-aux",
            "bip340-random-aux",
            "sighash",
            "scope"
        ]
    );
    let seen: BTreeMap<&str, bool> = ex
        .iter()
        .map(|e| (e["type"].as_str().unwrap(), e["seen"].as_bool().unwrap()))
        .collect();
    assert_eq!(
        seen,
        BTreeMap::from([
            ("nonce", true),
            ("rfc6979", true),
            ("rfc6979-low-r", false),
            ("ecdsa-other", false),
            ("bip340-zero-aux", false),
            ("bip340-random-aux", true),
            ("sighash", false),
            ("scope", true)
        ])
    );
    let f = Files::new();
    let d = f.put("d", &ser(&fx.psbt));
    let u = f.put("o", &op);
    let t = run_with(ENTROPY, &["--psbt", &d, "--unsigned-psbt", &u], false);
    assert!(t.stdout.contains("  rfc6979 [seen]: Legacy and segwit v0"));
    assert!(t.stdout.contains("  rfc6979-low-r: Bitcoin Core"));
    assert!(t
        .stdout
        .contains("  bip340-random-aux [seen]: BIP 340 recommends"));
    let n = run_with(
        ENTROPY,
        &["--psbt", &d, "--unsigned-psbt", &u, "--no-explain"],
        false,
    );
    assert_eq!(t.code, n.code);
    let cut = t.stdout.find("\nWhat the nonce types mean:").unwrap();
    assert_eq!(
        &t.stdout[..cut],
        n.stdout,
        "--no-explain removes the explanation and nothing else"
    );
    let nj = check(&ser(&fx.psbt), Some(&op), &["--no-explain"]);
    assert!(nj.json.get("explanations").is_none());
    let mut a = o.json.clone();
    a.as_object_mut().unwrap().remove("explanations");
    assert_eq!(a, nj.json);
}

/// §8 (spec §6 text form): the per-signature block and summary line.
#[test]
fn text_report_shape() {
    let s = Key::Seed(P0);
    let mut fx = deciding_fx(vec![Kind::Wpkh(s.clone())], 0, &s);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
    let f = Files::new();
    let t = run_with(
        ENTROPY,
        &[
            "--psbt",
            &f.put("d", &ser(&fx.psbt)),
            "--unsigned-psbt",
            &f.put("o", &op),
        ],
        false,
    );
    assert_eq!(t.code, 0);
    assert!(
        t.stdout
            .starts_with("input 0  p2wpkh  ecdsa  SIGHASH_ALL  m/84h/1h/0h/0/0\n"),
        "{}",
        t.stdout
    );
    assert!(t.stdout.contains("  verdict     match\n"));
    assert!(t.stdout.contains("variant: rfc6979-low-r (inferred from 1 deciding signature); pin --variant rfc6979-low-r on later runs"));
    assert!(t.stdout.contains(
        "summary: 1 signature from this seed; 1 match, 0 mismatch, 0 unverifiable, 0 invalid"
    ));
}

/// §4.2 trial attribution in a tapscript stack and §4.0's cosigner rule on
/// `tap_script_sigs`: a 2-of-3 `multi_a` leaf under a cosigner internal key,
/// spent through `--signed-tx`. Operator held A's signature; stack {A, seed}
/// → 0. Operator held A and C; stack {A, seed} → 4 `cosigner-signature-omitted`;
/// stack with A altered → 2.
#[test]
fn tapscript_multi_a_signed_tx() {
    let a = Key::Cos(1);
    let b = Key::Seed(P3);
    let c = Key::Cos(2);
    let leaf = Leaf::MultiA(2, vec![a.clone(), b.clone(), c.clone()]);
    let base = Fx::new(vec![Kind::Tr(Key::Cos(8), vec![leaf.clone()])], 1);
    let info = spend_info(&Key::Cos(8), std::slice::from_ref(&leaf));
    let cb = info
        .control_block(&(leaf.script(), LeafVersion::TapScript))
        .unwrap()
        .serialize();
    let stack = |sa: &[u8], sb: &[u8], sc: &[u8]| {
        // multi_a consumes the last key's slot first: [sig_c, sig_b, sig_a, script, cb].
        Witness::from_slice(&[
            sc.to_vec(),
            sb.to_vec(),
            sa.to_vec(),
            leaf.script().to_bytes(),
            cb.clone(),
        ])
    };
    let mut fx = base.clone();
    let sa = put_script_path(&mut fx, 0, &a, &leaf, A::Zero);
    let op_a = ser(&fx.psbt);
    let mut fx_ac = fx.clone();
    let sc = put_script_path(&mut fx_ac, 0, &c, &leaf, A::Zero);
    let op_ac = ser(&fx_ac.psbt);
    let sb = put_script_path(&mut fx, 0, &b, &leaf, A::Zero);
    let w = stack(sa.as_ref(), sb.as_ref(), &[]);
    let o = run_signed_tx(
        &op_a,
        &as_signed_tx(&fx, &[(ScriptBuf::new(), w.clone())]),
        &[],
    );
    assert_eq!(o.code, 0, "{}", o.stdout);
    let v = verdicts(&o);
    assert!(
        v.contains(&("match".into(), None)) && v.contains(&("not-this-seed".into(), None)),
        "{v:?}"
    );
    let o = run_signed_tx(&op_ac, &as_signed_tx(&fx, &[(ScriptBuf::new(), w)]), &[]);
    assert_eq!(o.code, 4, "{}", o.stdout);
    assert!(notes(&o).contains(&"cosigner-signature-omitted".to_string()));
    let _ = sc;
    let m = fx.msg_tap(0, 0, Some(leaf_hash(&leaf)));
    let alt = schnorr_sig(&m, &tap_keypair(&fx, 0, &a, false), A::Aux(4));
    let w = stack(alt.as_ref(), sb.as_ref(), &[]);
    assert_eq!(
        run_signed_tx(&op_a, &as_signed_tx(&fx, &[(ScriptBuf::new(), w)]), &[]).code,
        2
    );
}

// ----- whole-diff review fold (agent-reports/whole-diff-verify-nonce.md) -----

/// Re-encode the scriptSig's push at `idx` with OP_PUSHDATA1.
fn pushdata1_at(ss: &ScriptBuf, idx: usize) -> ScriptBuf {
    let mut out = Vec::new();
    for (n, ins) in ss.instructions().enumerate() {
        let d = match ins.unwrap() {
            bitcoin::script::Instruction::PushBytes(p) => p.as_bytes().to_vec(),
            bitcoin::script::Instruction::Op(_) => panic!("push-only"),
        };
        if n == idx {
            out.push(0x4c);
            out.push(d.len() as u8);
        } else {
            out.extend(
                Builder::new()
                    .push_slice(<&bitcoin::script::PushBytes>::try_from(&d[..]).unwrap())
                    .into_script()
                    .as_bytes(),
            );
            continue;
        }
        out.extend(d);
    }
    ScriptBuf::from_bytes(out)
}

/// Review I1: a scriptSig push is minimally encoded; OP_PUSHDATA1 for a short
/// element is a free channel the ntxid does not cover → 2.
#[test]
fn nonminimal_scriptsig_push_is_2() {
    let k = Key::Seed(P0);
    for kind in [Kind::ShWpkh(k.clone()), Kind::Pkh(k.clone())] {
        let mut fx = Fx::new(vec![kind.clone()], 1);
        let op = ser(&fx.psbt);
        put_ecdsa(&mut fx, 0, &k, N::LowR, 1);
        let (ss, w) = finalize(&fx, 0, &[fx.psbt.inputs[0].partial_sigs[&k.pk()].to_vec()]);
        let o = run_signed_tx(&op, &as_signed_tx(&fx, &[(ss.clone(), w.clone())]), &[]);
        assert_eq!(o.code, 0, "{kind:?} minimal: {}", o.stdout);
        let o = run_signed_tx(&op, &as_signed_tx(&fx, &[(pushdata1_at(&ss, 0), w)]), &[]);
        assert_eq!(o.code, 2, "{kind:?} PUSHDATA1: {}", o.stdout);
        assert_eq!(errors(&o), vec!["unexpected-witness-data".to_string()]);
    }
}

/// An operator PSBT whose input 1 is already final (a cosigner's P2WPKH).
fn operator_final_fx() -> (Fx, Vec<u8>, Key) {
    let a = Key::Seed(P0);
    let c = Key::Cos(1);
    let mut fx = Fx::new(vec![Kind::Wpkh(a.clone()), Kind::Wpkh(c.clone())], 1);
    let cs = put_ecdsa(&mut fx, 1, &c, N::C(0), 1);
    let mut v = cs.serialize_der().to_vec();
    v.push(1);
    fx.psbt.inputs[1].partial_sigs.clear();
    fx.psbt.inputs[1].final_script_witness = Some(Witness::from_slice(&[v, c.pk().to_bytes()]));
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &a, N::LowR, 1);
    (fx, op, c)
}

/// Review I2: final data already in the operator's PSBT must come back
/// byte-identical; a changed or dropped final stack → 2 `device-altered-psbt`.
#[test]
fn operator_final_data_kept_changed_dropped() {
    let (fx, op, c) = operator_final_fx();
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 0, "kept: {}", o.stdout);
    let other = sign_at(&fx.msg_ecdsa(1, 1), &c.sk(), 7);
    let mut v2 = other.serialize_der().to_vec();
    v2.push(1);
    let changed = Witness::from_slice(&[v2, c.pk().to_bytes()]);
    let mut dev = fx.clone();
    dev.psbt.inputs[1].final_script_witness = Some(changed.clone());
    let o = check(&ser(&dev.psbt), Some(&op), &[]);
    assert_eq!(o.code, 2, "changed: {}", o.stdout);
    assert_eq!(errors(&o), vec!["device-altered-psbt".to_string()]);
    let mut dev = fx.clone();
    dev.psbt.inputs[1].final_script_witness = None;
    let o = check(&ser(&dev.psbt), Some(&op), &[]);
    assert_eq!(o.code, 2, "dropped: {}", o.stdout);
    assert_eq!(errors(&o), vec!["device-altered-psbt".to_string()]);
    // The same through --signed-tx: input 1's witness must be the operator's.
    let sig0 = fx.psbt.inputs[0].partial_sigs[&Key::Seed(P0).pk()].to_vec();
    let f0 = finalize(&fx, 0, &[sig0]);
    let kept = fx.psbt.inputs[1].final_script_witness.clone().unwrap();
    let o = run_signed_tx(
        &op,
        &as_signed_tx(&fx, &[f0.clone(), (ScriptBuf::new(), kept)]),
        &[],
    );
    assert_eq!(o.code, 0, "signed-tx kept: {}", o.stdout);
    let o = run_signed_tx(
        &op,
        &as_signed_tx(&fx, &[f0, (ScriptBuf::new(), changed)]),
        &[],
    );
    assert_eq!(o.code, 2, "signed-tx changed: {}", o.stdout);
    assert_eq!(errors(&o), vec!["device-altered-psbt".to_string()]);
}

/// Review I3: a key-path signature by an output key the seed does not derive
/// is `not-this-seed` only when it is the operator's own held `tap_key_sig`;
/// otherwise 2 `unexpected-signature`.
#[test]
fn key_path_signature_by_non_seed_key() {
    // P3: seed internal key with no record; random-aux key path + zero-aux leaf.
    let ik = Key::Seed(P2);
    let lk = Key::Seed(P3);
    let leaf = Leaf::Pk(lk.clone());
    let mut fx = Fx::new(vec![Kind::Tr(ik.clone(), vec![leaf.clone()])], 1);
    fx.psbt.inputs[0].tap_key_origins.remove(&ik.x());
    let op = ser(&fx.psbt);
    put_key_path(&mut fx, 0, &ik, A::Aux(9), 0);
    put_script_path(&mut fx, 0, &lk, &leaf, A::Zero);
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 2, "P3: {}", o.stdout);
    assert_eq!(errors(&o), vec!["unexpected-signature".to_string()]);
    // P7: cosigner internal key; the device adds a key-path signature.
    let ik = Key::Cos(5);
    let mut fx = Fx::new(vec![Kind::Tr(ik.clone(), vec![leaf.clone()])], 1);
    let base = fx.clone();
    let op = ser(&fx.psbt);
    put_script_path(&mut fx, 0, &lk, &leaf, A::Zero);
    put_key_path(&mut fx, 0, &ik, A::Aux(3), 0);
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 2, "P7: {}", o.stdout);
    assert_eq!(errors(&o), vec!["unexpected-signature".to_string()]);
    // Held by the operator and kept: `not-this-seed`, run unaffected.
    let mut held = base.clone();
    put_key_path(&mut held, 0, &ik, A::Aux(3), 0);
    let op = ser(&held.psbt);
    put_script_path(&mut held, 0, &lk, &leaf, A::Zero);
    let o = check(&ser(&held.psbt), Some(&op), &[]);
    assert_eq!(o.code, 0, "held: {}", o.stdout);
    assert!(
        verdicts(&o).contains(&("not-this-seed".into(), None)),
        "{:?}",
        verdicts(&o)
    );
}

/// Review I4: a stack must be a valid satisfaction. CHECKMULTISIG takes
/// exactly m signatures with no repeat; a tapscript stack has one element per
/// CHECKSIG* operand, empty only for an operand that did not sign → 2.
#[test]
fn stack_must_be_a_satisfaction() {
    // P5: 1-of-2, the seed signature twice; and both keys signing (m + 1).
    let a = Key::Seed(P0);
    let b = Key::Cos(1);
    let mut fx = Fx::new(vec![Kind::WshMulti(1, vec![a.clone(), b.clone()])], 1);
    let op = ser(&fx.psbt);
    let sa = put_ecdsa(&mut fx, 0, &a, N::LowR, 1);
    let mut v = sa.serialize_der().to_vec();
    v.push(1);
    let (ss, w) = finalize(&fx, 0, std::slice::from_ref(&v));
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[(ss, w)]), &[]);
    assert_eq!(o.code, 0, "1-of-2 honest: {}", o.stdout);
    let (ss, w) = finalize(&fx, 0, &[v.clone(), v.clone()]);
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[(ss, w)]), &[]);
    assert_eq!(o.code, 2, "duplicate: {}", o.stdout);
    assert_eq!(errors(&o), vec!["unexpected-witness-data".to_string()]);
    put_ecdsa(&mut fx, 0, &b, N::C(0), 1);
    let (ss, w) = finalize(&fx, 0, &ordered_sigs(&fx, 0, &[a.clone(), b.clone()]));
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[(ss, w)]), &[]);
    assert_eq!(o.code, 2, "m + 1 signatures: {}", o.stdout);
    assert_eq!(errors(&o), vec!["unexpected-witness-data".to_string()]);

    // P4: pk() leaf with extra empty elements.
    let ik = Key::Cos(5);
    let lk = Key::Seed(P3);
    let leaf = Leaf::Pk(lk.clone());
    let mut fx = Fx::new(vec![Kind::Tr(ik.clone(), vec![leaf.clone()])], 1);
    let op = ser(&fx.psbt);
    let s = put_script_path(&mut fx, 0, &lk, &leaf, A::Zero);
    let info = spend_info(&ik, std::slice::from_ref(&leaf));
    let cb = info
        .control_block(&(leaf.script(), LeafVersion::TapScript))
        .unwrap()
        .serialize();
    let good = Witness::from_slice(&[s.as_ref().to_vec(), leaf.script().to_bytes(), cb.clone()]);
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[(ScriptBuf::new(), good)]), &[]);
    assert_eq!(o.code, 0, "pk leaf honest: {}", o.stdout);
    let bad = Witness::from_slice(&[
        vec![],
        vec![],
        s.as_ref().to_vec(),
        vec![],
        leaf.script().to_bytes(),
        cb,
    ]);
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[(ScriptBuf::new(), bad)]), &[]);
    assert_eq!(o.code, 2, "extra empties: {}", o.stdout);
    assert_eq!(errors(&o), vec!["unexpected-witness-data".to_string()]);

    // multi_a 2-of-3: the seed signature alone (one signature short of m) and
    // an extra empty element.
    let a = Key::Cos(1);
    let b = Key::Seed(P3);
    let c = Key::Cos(2);
    let leaf = Leaf::MultiA(2, vec![a.clone(), b.clone(), c.clone()]);
    let mut fx = Fx::new(vec![Kind::Tr(Key::Cos(8), vec![leaf.clone()])], 1);
    let op = ser(&fx.psbt);
    let sb = put_script_path(&mut fx, 0, &b, &leaf, A::Zero);
    let cb = spend_info(&Key::Cos(8), std::slice::from_ref(&leaf))
        .control_block(&(leaf.script(), LeafVersion::TapScript))
        .unwrap()
        .serialize();
    let short = Witness::from_slice(&[
        vec![],
        sb.as_ref().to_vec(),
        vec![],
        leaf.script().to_bytes(),
        cb.clone(),
    ]);
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[(ScriptBuf::new(), short)]), &[]);
    assert_eq!(o.code, 2, "multi_a short of m: {}", o.stdout);
    assert_eq!(errors(&o), vec!["unexpected-witness-data".to_string()]);
    let extra = Witness::from_slice(&[
        vec![],
        vec![],
        sb.as_ref().to_vec(),
        vec![],
        leaf.script().to_bytes(),
        cb,
    ]);
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[(ScriptBuf::new(), extra)]), &[]);
    assert_eq!(o.code, 2, "multi_a extra element: {}", o.stdout);
    assert_eq!(errors(&o), vec!["unexpected-witness-data".to_string()]);
}

/// Review M1: a held cosigner signature the threshold leaves no room for (both
/// seed keys of a 2-of-3 must sign) is a forced drop, not counted → 0.
#[test]
fn forced_cosigner_drop_two_seed_keys_is_0() {
    let a = Key::Seed(P0);
    let b = Key::Seed(P1);
    let c = Key::Cos(1);
    let mut fx = Fx::new(
        vec![Kind::WshMulti(2, vec![a.clone(), b.clone(), c.clone()])],
        1,
    );
    put_ecdsa(&mut fx, 0, &c, N::C(0), 1);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &a, N::LowR, 1);
    put_ecdsa(&mut fx, 0, &b, N::LowR, 1);
    let (ss, w) = finalize(&fx, 0, &ordered_sigs(&fx, 0, &[a.clone(), b.clone()]));
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[(ss, w)]), &[]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(!notes(&o).contains(&"cosigner-signature-omitted".to_string()));
}

/// Review M2: a P2TR program that is not an x-only key → 2, not a panic.
#[test]
fn invalid_p2tr_program_is_2() {
    let k = Key::Seed(P2);
    let mut fx = Fx::new(vec![Kind::Tr(k.clone(), vec![])], 1);
    fx.psbt.inputs[0].non_witness_utxo = None;
    fx.psbt.inputs[0].witness_utxo = None;
    let op = ser(&fx.psbt);
    let mut dev = fx.clone();
    let mut spk = vec![0x51, 0x20];
    spk.extend([0xffu8; 32]);
    dev.psbt.inputs[0].witness_utxo = Some(TxOut {
        value: Amount::from_sat(1000),
        script_pubkey: ScriptBuf::from_bytes(spk),
    });
    dev.psbt.inputs[0].tap_key_sig = Some(bitcoin::taproot::Signature {
        signature: schnorr::Signature::from_slice(&[1u8; 64]).unwrap(),
        sighash_type: TapSighashType::Default,
    });
    let o = check(&ser(&dev.psbt), Some(&op), &[]);
    // 2 for the input; nothing was checked, so the device-supplied
    // `witness_utxo` note is listed but adds no 4 (Q6: nothing checked is exactly 2).
    assert_eq!(o.code, 2, "{}\n{}", o.stdout, o.stderr);
    assert_eq!(errors(&o), vec!["binding".to_string()]);
    assert!(notes(&o).contains(&"utxo-from-device".to_string()));
}

/// Review M3: the held-signature rule covers inputs outside `--input`.
#[test]
fn held_cosigner_check_covers_inputs_outside_scope() {
    let s = Key::Seed(P0);
    let c = Key::Cos(1);
    let mut fx = Fx::new(vec![Kind::Wpkh(s.clone()), Kind::Wpkh(c.clone())], 1);
    put_ecdsa(&mut fx, 1, &c, N::C(0), 1);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
    let o = check(&ser(&fx.psbt), Some(&op), &["--input", "0"]);
    assert_eq!(o.code, 0, "kept: {}", o.stdout);
    let mut dev = fx.clone();
    dev.psbt.inputs[1].partial_sigs.clear();
    let o = check(&ser(&dev.psbt), Some(&op), &["--input", "0"]);
    assert_eq!(o.code, 2, "dropped outside the scope: {}", o.stdout);
    assert_eq!(errors(&o), vec!["device-altered-psbt".to_string()]);
}

/// Review M5: an unwritable stdout is 32, in JSON and in text.
#[cfg(target_os = "linux")]
#[test]
fn unwritable_stdout_is_32() {
    // Enough inputs that the report outgrows any stdout buffer, so the write
    // itself fails (not only the final flush).
    let s = Key::Seed(P0);
    let n = 40;
    let mut fx = Fx::new(vec![Kind::Wpkh(s.clone()); n], 1);
    let op = ser(&fx.psbt);
    for i in 0..n {
        put_ecdsa(&mut fx, i, &s, N::LowR, 1);
    }
    let f = Files::new();
    let d = f.put("d", &ser(&fx.psbt));
    let u = f.put("u", &op);
    for json in [true, false] {
        let mut cmd = std::process::Command::new(assert_cmd::cargo::cargo_bin("mnemonic"));
        cmd.args([
            "verify-nonce",
            "--from",
            "entropy=-",
            "--psbt",
            &d,
            "--unsigned-psbt",
            &u,
        ]);
        if json {
            cmd.arg("--json");
        }
        let full = std::fs::OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .unwrap();
        let mut child = cmd
            .stdin(std::process::Stdio::piped())
            .stdout(full)
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write as _;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(ENTROPY.as_bytes())
            .unwrap();
        let o = child.wait_with_output().unwrap();
        assert_eq!(
            o.status.code(),
            Some(32),
            "json={json}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
    }
}

// ----- re-review fold (agent-reports/whole-diff-verify-nonce-R1.md) -----

/// `and_v(v:pk(K),older(N))`: `<K> OP_CHECKSIGVERIFY <N> OP_CSV`.
fn pk_older(k: &Key, n: i64, tapscript: bool) -> ScriptBuf {
    let b = if tapscript {
        Builder::new().push_x_only_key(&k.x())
    } else {
        Builder::new().push_key(&k.pk())
    };
    b.push_opcode(op::OP_CHECKSIGVERIFY)
        .push_int(n)
        .push_opcode(op::OP_CSV)
        .into_script()
}

/// Liana-style `or_d(pk(A),and_v(v:pkh(B),older(N)))`.
fn or_d_pk_pkh_older(a: &Key, b: &Key, n: i64) -> ScriptBuf {
    Builder::new()
        .push_key(&a.pk())
        .push_opcode(op::OP_CHECKSIG)
        .push_opcode(op::OP_IFDUP)
        .push_opcode(op::OP_NOTIF)
        .push_opcode(op::OP_DUP)
        .push_opcode(op::OP_HASH160)
        .push_slice(b.pk().pubkey_hash())
        .push_opcode(op::OP_EQUALVERIFY)
        .push_opcode(op::OP_CHECKSIGVERIFY)
        .push_int(n)
        .push_opcode(op::OP_CSV)
        .push_opcode(op::OP_ENDIF)
        .into_script()
}

/// Review R1-I1: a final stack for a script or leaf shape whose satisfaction
/// the verb does not check is not refused: its nonces are judged, and the run
/// gets 4 with the note `unsupported-script-shape`.
#[test]
fn unsupported_script_shape_is_4_with_nonces_judged() {
    let a = Key::Seed(P0);
    let b = Key::Cos(1);
    let shapes = [
        (
            "or_d",
            Kind::WshScript(or_d_pk_pkh_older(&a, &b, 144), vec![a.clone(), b.clone()]),
        ),
        (
            "and_v",
            Kind::WshScript(pk_older(&a, 144, false), vec![a.clone()]),
        ),
    ];
    for (name, kind) in shapes {
        let mut fx = Fx::new(vec![kind], 1);
        let op = ser(&fx.psbt);
        let mut rnd = fx.clone();
        put_ecdsa(&mut fx, 0, &a, N::LowR, 1);
        let f = finalize(&fx, 0, &[fx.psbt.inputs[0].partial_sigs[&a.pk()].to_vec()]);
        let o = run_signed_tx(&op, &as_signed_tx(&fx, &[f]), &[]);
        assert_eq!(o.code, 4, "{name}: {}", o.stdout);
        assert_eq!(verdicts(&o), vec![("match".into(), None)], "{name}");
        assert!(
            notes(&o).contains(&"unsupported-script-shape".to_string()),
            "{name}"
        );
        assert!(errors(&o).is_empty(), "{name}: {:?}", errors(&o));
        // A random nonce in it is still a mismatch: 1 + 4.
        put_ecdsa(&mut rnd, 0, &a, N::Rand(3), 1);
        let f = finalize(
            &rnd,
            0,
            &[rnd.psbt.inputs[0].partial_sigs[&a.pk()].to_vec()],
        );
        let o = run_signed_tx(&op, &as_signed_tx(&rnd, &[f]), &[]);
        assert_eq!(o.code, 5, "{name} random nonce: {}", o.stdout);
    }
    // or_d's recovery branch, the seed as the `pkh` key: [sigB, pkB, <>].
    let cos = Key::Cos(1);
    let seed_b = Key::Seed(P1);
    let kind = Kind::WshScript(
        or_d_pk_pkh_older(&cos, &seed_b, 144),
        vec![cos.clone(), seed_b.clone()],
    );
    let mut fx = Fx::new(vec![kind], 1);
    let op = ser(&fx.psbt);
    let sg = put_ecdsa(&mut fx, 0, &seed_b, N::LowR, 1);
    let mut v = sg.serialize_der().to_vec();
    v.push(1);
    let ws = fx.kinds[0].scripts().2.unwrap();
    let w = Witness::from_slice(&[v, seed_b.pk().to_bytes(), vec![], ws.to_bytes()]);
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[(ScriptBuf::new(), w)]), &[]);
    assert_eq!(o.code, 4, "or_d recovery branch: {}", o.stdout);
    assert_eq!(verdicts(&o), vec![("match".into(), None)]);
    assert!(notes(&o).contains(&"unsupported-script-shape".to_string()));

    // Tapscript `and_v(v:pk(K),older(N))` leaf under a cosigner internal key.
    let ik = Key::Cos(5);
    let lk = Key::Seed(P3);
    let leaf = Leaf::Script(pk_older(&lk, 144, true), vec![lk.clone()]);
    let mut fx = Fx::new(vec![Kind::Tr(ik.clone(), vec![leaf.clone()])], 1);
    let op = ser(&fx.psbt);
    let s = put_script_path(&mut fx, 0, &lk, &leaf, A::Zero);
    let cb = spend_info(&ik, std::slice::from_ref(&leaf))
        .control_block(&(leaf.script(), LeafVersion::TapScript))
        .unwrap()
        .serialize();
    let w = Witness::from_slice(&[s.as_ref().to_vec(), leaf.script().to_bytes(), cb]);
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[(ScriptBuf::new(), w)]), &[]);
    assert_eq!(o.code, 4, "tapscript and_v: {}", o.stdout);
    assert_eq!(verdicts(&o), vec![("match".into(), None)]);
    assert!(notes(&o).contains(&"unsupported-script-shape".to_string()));
}

/// Review R1-M1: CHECKMULTISIG signatures in an order other than the keys'
/// → 2 (the stack is no satisfaction).
#[test]
fn checkmultisig_signature_order() {
    let a = Key::Seed(P0);
    let c = Key::Cos(1);
    let mut fx = Fx::new(vec![Kind::WshMulti(2, vec![a.clone(), c.clone()])], 1);
    put_ecdsa(&mut fx, 0, &c, N::C(0), 1);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &a, N::LowR, 1);
    let ord = ordered_sigs(&fx, 0, &[a.clone(), c.clone()]);
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[finalize(&fx, 0, &ord)]), &[]);
    assert_eq!(o.code, 0, "in order: {}", o.stdout);
    let rev: Vec<Vec<u8>> = ord.iter().rev().cloned().collect();
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[finalize(&fx, 0, &rev)]), &[]);
    assert_eq!(o.code, 2, "swapped: {}", o.stdout);
    assert_eq!(errors(&o), vec!["unexpected-witness-data".to_string()]);
    // Two seed keys, swapped.
    let b = Key::Seed(P1);
    let mut fx = Fx::new(vec![Kind::WshMulti(2, vec![a.clone(), b.clone()])], 1);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &a, N::LowR, 1);
    put_ecdsa(&mut fx, 0, &b, N::LowR, 1);
    let ord = ordered_sigs(&fx, 0, &[a.clone(), b.clone()]);
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[finalize(&fx, 0, &ord)]), &[]);
    assert_eq!(o.code, 0, "two seed keys in order: {}", o.stdout);
    let rev: Vec<Vec<u8>> = ord.iter().rev().cloned().collect();
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[finalize(&fx, 0, &rev)]), &[]);
    assert_eq!(o.code, 2, "two seed keys swapped: {}", o.stdout);
    assert_eq!(errors(&o), vec!["unexpected-witness-data".to_string()]);
    // A gap (2-of-3 signed by keys 0 and 2), P2WSH and bare P2SH.
    let c2 = Key::Cos(2);
    for kind in [
        Kind::WshMulti(2, vec![a.clone(), c.clone(), c2.clone()]),
        Kind::ShMulti(2, vec![a.clone(), c.clone(), c2.clone()]),
    ] {
        let mut fx = Fx::new(vec![kind.clone()], 1);
        put_ecdsa(&mut fx, 0, &c2, N::C(0), 1);
        let op = ser(&fx.psbt);
        put_ecdsa(&mut fx, 0, &a, N::LowR, 1);
        let ord = ordered_sigs(&fx, 0, &[a.clone(), c2.clone()]);
        let o = run_signed_tx(&op, &as_signed_tx(&fx, &[finalize(&fx, 0, &ord)]), &[]);
        assert_eq!(o.code, 0, "{kind:?} keys 0 and 2 in order: {}", o.stdout);
        let rev: Vec<Vec<u8>> = ord.iter().rev().cloned().collect();
        let o = run_signed_tx(&op, &as_signed_tx(&fx, &[finalize(&fx, 0, &rev)]), &[]);
        assert_eq!(o.code, 2, "{kind:?} keys 2 and 0: {}", o.stdout);
        assert_eq!(errors(&o), vec!["unexpected-witness-data".to_string()]);
    }
}

/// `and_v(v:pkh(A),pkh(B))`: both keys arrive in the stack, not the script.
fn pkh_and_pkh(a: &Key, b: &Key) -> ScriptBuf {
    let mut bld = Builder::new();
    for (n, k) in [a, b].into_iter().enumerate() {
        bld = bld
            .push_opcode(op::OP_DUP)
            .push_opcode(op::OP_HASH160)
            .push_slice(k.pk().pubkey_hash())
            .push_opcode(op::OP_EQUALVERIFY)
            .push_opcode(if n == 0 {
                op::OP_CHECKSIGVERIFY
            } else {
                op::OP_CHECKSIG
            });
    }
    bld.into_script()
}

/// Review R2-M1: a `pkh` fragment's key is a script key in partial-signature
/// mode too (signing set, binding): A only → 4 `unsigned`; A and B → 0.
#[test]
fn pkh_keys_are_script_keys_in_partial_mode() {
    let a = Key::Seed(P0);
    let b = Key::Seed(P1);
    let mut fx = Fx::new(
        vec![Kind::WshScript(
            pkh_and_pkh(&a, &b),
            vec![a.clone(), b.clone()],
        )],
        1,
    );
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &a, N::LowR, 1);
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 4, "A only: {}", o.stdout);
    let v = verdicts(&o);
    assert!(v.contains(&("match".into(), None)), "{v:?}");
    assert!(v.contains(&("unsigned".into(), None)), "{v:?}");
    put_ecdsa(&mut fx, 0, &b, N::LowR, 1);
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 0, "A and B: {}", o.stdout);
    assert_eq!(
        verdicts(&o),
        vec![("match".into(), None), ("match".into(), None)]
    );
}

/// Review R1-M2: the taproot forced-drop rule in a `multi_a` leaf. Two seed
/// keys fill the 2-of-3, so the held cosigner's drop is forced (0); one seed
/// key with two held cosigners leaves a choice (4); swapped slots → 2.
#[test]
fn multi_a_forced_and_surplus_drop() {
    let a = Key::Cos(1);
    let b = Key::Seed(P2);
    let d = Key::Seed(P3);
    let ik = Key::Cos(8);
    let leaf = Leaf::MultiA(2, vec![a.clone(), b.clone(), d.clone()]);
    let mut fx = Fx::new(vec![Kind::Tr(ik.clone(), vec![leaf.clone()])], 1);
    put_script_path(&mut fx, 0, &a, &leaf, A::Zero);
    let op = ser(&fx.psbt);
    let sb = put_script_path(&mut fx, 0, &b, &leaf, A::Zero);
    let sd = put_script_path(&mut fx, 0, &d, &leaf, A::Zero);
    let cb = spend_info(&ik, std::slice::from_ref(&leaf))
        .control_block(&(leaf.script(), LeafVersion::TapScript))
        .unwrap()
        .serialize();
    // Last key's element first: [d, b, a].
    let w = Witness::from_slice(&[
        sd.as_ref().to_vec(),
        sb.as_ref().to_vec(),
        vec![],
        leaf.script().to_bytes(),
        cb.clone(),
    ]);
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[(ScriptBuf::new(), w)]), &[]);
    assert_eq!(o.code, 0, "forced drop: {}", o.stdout);
    assert!(!notes(&o).contains(&"cosigner-signature-omitted".to_string()));
    let w = Witness::from_slice(&[
        sb.as_ref().to_vec(),
        sd.as_ref().to_vec(),
        vec![],
        leaf.script().to_bytes(),
        cb,
    ]);
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[(ScriptBuf::new(), w)]), &[]);
    assert_eq!(o.code, 2, "swapped slots: {}", o.stdout);
    assert_eq!(errors(&o), vec!["unexpected-witness-data".to_string()]);

    let c = Key::Cos(2);
    let leaf = Leaf::MultiA(2, vec![a.clone(), b.clone(), c.clone()]);
    let mut fx = Fx::new(vec![Kind::Tr(ik.clone(), vec![leaf.clone()])], 1);
    let sa = put_script_path(&mut fx, 0, &a, &leaf, A::Zero);
    put_script_path(&mut fx, 0, &c, &leaf, A::Zero);
    let op = ser(&fx.psbt);
    let sb = put_script_path(&mut fx, 0, &b, &leaf, A::Zero);
    let cb = spend_info(&ik, std::slice::from_ref(&leaf))
        .control_block(&(leaf.script(), LeafVersion::TapScript))
        .unwrap()
        .serialize();
    let w = Witness::from_slice(&[
        vec![],
        sb.as_ref().to_vec(),
        sa.as_ref().to_vec(),
        leaf.script().to_bytes(),
        cb,
    ]);
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[(ScriptBuf::new(), w)]), &[]);
    assert_eq!(o.code, 4, "surplus drop: {}", o.stdout);
    assert!(notes(&o).contains(&"cosigner-signature-omitted".to_string()));
}

// ----- Q6 (Brian 2026-11-29): a seed signature the PSBT lacks -----

const Q6_REMEDY: &str = "verify-nonce: to get a missing signature, sign the PSBT with the device that holds that key and give the PSBT it returns as --psbt (or its transaction as --signed-tx, with --unsigned-psbt)";

fn q6_missing(i: usize, pubkey: &str, p: &str) -> String {
    format!("verify-nonce: missing signature: input {i}, key {pubkey} ({p})")
}

/// Q6: no seed signature to check because the PSBT lacks it → exactly 2,
/// naming each missing key and how to get it; never the wrong-seed hint.
#[test]
fn q6_nothing_checked_missing_signature_is_2() {
    let a = Key::Seed(P0);
    let fx = Fx::new(vec![Kind::Wpkh(a.clone())], 1);
    let op = ser(&fx.psbt);
    for with_op in [true, false] {
        let o = check(&op, if with_op { Some(&op) } else { None }, &[]);
        assert_eq!(o.code, 2, "op={with_op}\n{}\n{}", o.stdout, o.stderr);
        assert!(
            o.stderr.contains(&format!(
                "verify-nonce: nothing checked: no seed key has signed (master fingerprint {})",
                fp()
            )),
            "{}",
            o.stderr
        );
        assert!(
            o.stderr.contains(&q6_missing(0, &a.pk().to_string(), P0)),
            "{}",
            o.stderr
        );
        assert!(o.stderr.contains(Q6_REMEDY), "{}", o.stderr);
        assert!(
            !o.stderr.contains("check the seed, the passphrase"),
            "{}",
            o.stderr
        );
        assert_eq!(verdicts(&o), vec![("unsigned".into(), None)]);
    }
    // Without --unsigned-psbt the note is still listed; it adds no bit.
    let o = check(&op, None, &[]);
    assert!(notes(&o).contains(&"expectations-from-device".to_string()));
}

/// Q6, --signed-tx: the transaction carries only the cosigners' signatures → 2.
#[test]
fn q6_signed_tx_without_seed_signature_is_2() {
    let a = Key::Cos(1);
    let b = Key::Seed(P0);
    let c = Key::Cos(2);
    let mut fx = Fx::new(vec![wsh_2of3(a.clone(), b.clone(), c.clone())], 1);
    let op = ser(&fx.psbt);
    put_ecdsa(&mut fx, 0, &a, N::C(0), 1);
    put_ecdsa(&mut fx, 0, &c, N::C(0), 1);
    let fin = finalize(&fx, 0, &ordered_sigs(&fx, 0, &[a.clone(), c.clone()]));
    let o = run_signed_tx(&op, &as_signed_tx(&fx, &[fin]), &[]);
    assert_eq!(o.code, 2, "{}\n{}", o.stdout, o.stderr);
    assert!(
        o.stderr.contains(&q6_missing(0, &b.pk().to_string(), P0)),
        "{}",
        o.stderr
    );
    assert!(o.stderr.contains(Q6_REMEDY), "{}", o.stderr);
}

/// Q6: some seed signatures checked → their results, plus 4 for the missing
/// one with the same note (4; 5 with a mismatch; 6 with an invalid signature).
#[test]
fn q6_some_checked_missing_signature_adds_4() {
    let a = Key::Seed(P0);
    let b = Key::Seed(P1);
    for (n, want) in [(N::LowR, 4), (N::Rand(7), 5)] {
        let mut fx = Fx::new(vec![Kind::Wpkh(a.clone()), Kind::Wpkh(b.clone())], 1);
        let op = ser(&fx.psbt);
        put_ecdsa(&mut fx, 0, &a, n, 1);
        let o = check(&ser(&fx.psbt), Some(&op), &[]);
        assert_eq!(o.code, want, "{}\n{}", o.stdout, o.stderr);
        assert!(
            o.stderr.contains(&q6_missing(1, &b.pk().to_string(), P1)),
            "{}",
            o.stderr
        );
        assert!(o.stderr.contains(Q6_REMEDY), "{}", o.stderr);
        assert!(!o.stderr.contains("nothing checked"), "{}", o.stderr);
    }
    // An invalid signature on input 0 is checked: 2 + 4 = 6.
    let mut fx = Fx::new(vec![Kind::Wpkh(a.clone()), Kind::Wpkh(b.clone())], 1);
    let op = ser(&fx.psbt);
    let sig = put_ecdsa(&mut fx, 0, &a, N::LowR, 1);
    let mut c = sig.serialize_compact();
    c[40] ^= 1;
    fx.psbt.inputs[0].partial_sigs.insert(
        a.pk(),
        bitcoin::ecdsa::Signature {
            signature: ecdsa::Signature::from_compact(&c).unwrap(),
            sighash_type: EcdsaSighashType::All,
        },
    );
    let o = check(&ser(&fx.psbt), Some(&op), &[]);
    assert_eq!(o.code, 6, "{}\n{}", o.stdout, o.stderr);
    assert!(
        o.stderr.contains(&q6_missing(1, &b.pk().to_string(), P1)),
        "{}",
        o.stderr
    );
}

/// Q6 rule "nothing checked is exactly 2": the wrong seed without
/// --unsigned-psbt is 2 (not 6) and keeps its own hint.
#[test]
fn q6_wrong_seed_nothing_checked_is_exactly_2() {
    let a = Key::Seed(P0);
    let mut fx = Fx::new(vec![Kind::Wpkh(a.clone())], 1);
    put_ecdsa(&mut fx, 0, &a, N::LowR, 1);
    let f = Files::new();
    let p = f.put("d", &ser(&fx.psbt));
    let o = run_with(OTHER_ENTROPY, &["--psbt", &p], true);
    assert_eq!(o.code, 2, "{}\n{}", o.stdout, o.stderr);
    assert!(
        o.stderr
            .contains("check the seed, the passphrase and --origin-path"),
        "{}",
        o.stderr
    );
    assert!(!o.stderr.contains("missing signature"), "{}", o.stderr);
}

/// An input of one key has no cosigner. A signature by its key that is not known to be the
/// seed's, and that the operator's PSBT did not hold, is an error and not a note: a random
/// nonce in it is just what the check is for.
#[test]
fn signature_by_the_only_key_that_is_not_the_seeds() {
    let s = Key::Seed(P0);
    for (label, kind) in [
        ("P2PKH", Kind::Pkh(Key::Seed(P1))),
        ("P2WPKH", Kind::Wpkh(Key::Seed(P1))),
        ("P2SH-P2WPKH", Kind::ShWpkh(Key::Seed(P1))),
    ] {
        let mut fx = Fx::new(vec![Kind::Wpkh(s.clone()), kind], 1);
        let k = Key::Seed(P1);
        // The key's record names another master: the seed is not known to make it.
        for (f, _) in fx.psbt.inputs[1].bip32_derivation.values_mut() {
            *f = Fingerprint::from([0xde, 0xad, 0xbe, 0xef]);
        }
        let op = ser(&fx.psbt);
        put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
        put_ecdsa(&mut fx, 1, &k, N::C(7), 1);
        let dev = ser(&fx.psbt);
        let o = check(&dev, Some(&op), &[]);
        assert_eq!(o.code, 2, "{label}: {}", o.stdout);
        assert_eq!(
            errors(&o),
            vec!["unexpected-signature".to_string()],
            "{label}"
        );
        // The operator had it before: it stays another key's signature.
        fx.psbt.inputs[0].partial_sigs.clear();
        let o = check(&dev, Some(&ser(&fx.psbt)), &[]);
        assert_eq!(errors(&o), Vec::<String>::new(), "{label}: {}", o.stdout);
        // The same when the operator had it as final data.
        if label == "P2WPKH" {
            let sig = fx.psbt.inputs[1].partial_sigs.values().next().unwrap();
            let witness = Witness::from_slice(&[sig.to_vec(), k.pk().to_bytes()]);
            fx.psbt.inputs[1].partial_sigs.clear();
            fx.psbt.inputs[1].final_script_witness = Some(witness);
            let op = ser(&fx.psbt);
            put_ecdsa(&mut fx, 0, &s, N::LowR, 1);
            let o = check(&ser(&fx.psbt), Some(&op), &[]);
            assert_eq!(errors(&o), Vec::<String>::new(), "{label}: {}", o.stdout);
        }
    }
}
