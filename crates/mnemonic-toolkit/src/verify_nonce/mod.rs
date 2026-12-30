//! `mnemonic verify-nonce` engine (`design/SPEC_verify_nonce.md`).
//!
//! Given a test seed and the PSBT (or transaction) a signing device signed, it
//! derives each signing key, re-signs each message with libsecp256k1 under the
//! deterministic schemes (RFC 6979, RFC 6979 low-R, BIP 340 zero aux), and
//! compares the device's signature with the expected one byte for byte.
//!
//! Who supplies what (§3, R1 C1): the device's file supplies only signatures;
//! every expectation comes from the operator's `--unsigned-psbt`, plus device
//! additions that bound data fixes (§4.0), and those cost the run its exit 0.

pub mod nonce;
pub mod raw;

use std::collections::{BTreeMap, BTreeSet};

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpriv};
use bitcoin::hashes::Hash;
use bitcoin::key::TapTweak;
use bitcoin::opcodes::all as op;
use bitcoin::psbt::{Input, Psbt};
use bitcoin::script::Instruction;
use bitcoin::secp256k1::{
    self, ecdsa, schnorr, All, Keypair, Message, Secp256k1, SecretKey, XOnlyPublicKey,
};
use bitcoin::sighash::{EcdsaSighashType, Prevouts, SighashCache, TapSighashType};
use bitcoin::taproot::{ControlBlock, LeafVersion, TapLeafHash};
use bitcoin::{Amount, PublicKey, Script, ScriptBuf, Transaction, TxOut, Witness};

use crate::exit_code::Bits;

/// `--variant` (§4.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Auto,
    Rfc6979,
    Rfc6979LowR,
    Bip340ZeroAux,
}

impl Variant {
    pub fn name(self) -> &'static str {
        match self {
            Variant::Auto => "auto",
            Variant::Rfc6979 => "rfc6979",
            Variant::Rfc6979LowR => "rfc6979-low-r",
            Variant::Bip340ZeroAux => "bip340-zero-aux",
        }
    }
}

/// A decoded PSBT: the typed parse and the raw key-value walk of the same bytes.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub psbt: Psbt,
    pub raw: raw::RawPsbt,
}

impl Loaded {
    /// Parse binary PSBT bytes (both walks must accept them).
    pub fn from_bytes(b: &[u8], what: &str) -> Result<Loaded, String> {
        let raw = raw::parse(b).map_err(|e| format!("{what}: {e}"))?;
        let psbt = Psbt::deserialize(b).map_err(|e| format!("{what}: malformed PSBT: {e}"))?;
        Ok(Loaded { psbt, raw })
    }
}

/// One `--origin-path`: `input` is `None` for a bare path (every input).
#[derive(Debug, Clone)]
pub struct OriginPath {
    pub input: Option<usize>,
    pub path: DerivationPath,
}

/// Everything the engine needs.
pub struct Config {
    pub master: Xpriv,
    pub device: Option<Loaded>,
    pub operator: Option<Loaded>,
    pub signed_tx: Option<Transaction>,
    pub origin_paths: Vec<OriginPath>,
    /// Inputs in scope; empty = all.
    pub inputs: Vec<usize>,
    pub variant: Variant,
    pub show_nonce: bool,
}

// Best-effort scrub of the test seed's master key when the run ends. The
// derived child keys are scrubbed where they are held (`Cand`, `derive`), but
// secp's own temporaries, the nonce scalars and the `Copy` moves of these
// types stay out of reach (as for `derive_slot::ScrubbedXpriv`, §4.6).
impl Drop for Config {
    fn drop(&mut self) {
        self.master.private_key.non_secure_erase();
        let cc = self.master.chain_code.as_mut_ptr();
        for i in 0..32 {
            // SAFETY: `cc` points at the live 32-byte chain code we hold
            // `&mut` to; each in-bounds byte is written once.
            unsafe { core::ptr::write_volatile(cc.add(i), 0u8) };
        }
    }
}

/// One reported signature (or `unsigned` signing-set member), §6.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct SigReport {
    pub input: usize,
    pub script_type: String,
    pub algorithm: String,
    pub sighash_type: Option<String>,
    pub origin_path: Option<String>,
    pub pubkey: Option<String>,
    pub expected_nonce: Option<String>,
    pub observed_nonce: Option<String>,
    pub variant: Option<String>,
    pub grind_counter: Option<u32>,
    pub verdict: String,
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_k: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observed_k: Option<String>,
    /// Taproot path, for the text header (`key path`, `script path`).
    #[serde(skip)]
    pub path_label: String,
}

/// An input-level (or map-level) error, §5: 2 for the run, the others still checked.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ErrorEntry {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<usize>,
    pub error: String,
    pub message: String,
}

/// The run's result.
#[derive(Debug, Default)]
pub struct Report {
    pub signatures: Vec<SigReport>,
    pub errors: Vec<ErrorEntry>,
    pub notes: BTreeSet<&'static str>,
    pub note_details: Vec<String>,
    pub variant_requested: &'static str,
    pub variant_inferred: Option<String>,
    pub variant_deciding: usize,
    pub variant_line: Option<String>,
    pub fingerprint: String,
    pub no_seed_signature: bool,
    pub seen: BTreeSet<&'static str>,
    pub bits: Bits,
}

impl Report {
    pub fn count(&self, verdict: &str) -> usize {
        self.signatures
            .iter()
            .filter(|s| s.verdict == verdict)
            .count()
    }
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn path_str(p: &DerivationPath) -> String {
    let s = p.to_string().replace('\'', "h");
    if s.is_empty() {
        "m".into()
    } else if s.starts_with('m') {
        s
    } else {
        format!("m/{s}")
    }
}

fn input_type_name(t: u64) -> String {
    match t {
        0x00 => "non_witness_utxo".into(),
        0x01 => "witness_utxo".into(),
        0x02 => "partial_sigs".into(),
        0x03 => "sighash_type".into(),
        0x04 => "redeem_script".into(),
        0x05 => "witness_script".into(),
        0x06 => "bip32_derivation".into(),
        0x07 => "final_script_sig".into(),
        0x08 => "final_script_witness".into(),
        0x09 => "por_commitment".into(),
        0x0a..=0x0d => "hash preimage".into(),
        0x13 => "tap_key_sig".into(),
        0x14 => "tap_script_sigs".into(),
        0x15 => "tap_scripts".into(),
        0x16 => "tap_key_origins".into(),
        0x17 => "tap_internal_key".into(),
        0x18 => "tap_merkle_root".into(),
        0x1a..=0x1c => "MuSig2 field".into(),
        0xfc => "proprietary".into(),
        t => format!("unknown type 0x{t:02x}"),
    }
}

fn output_type_name(t: u64) -> String {
    match t {
        0x00 => "redeem_script".into(),
        0x01 => "witness_script".into(),
        0x02 => "bip32_derivation".into(),
        0x05 => "tap_internal_key".into(),
        0x06 => "tap_tree".into(),
        0x07 => "tap_key_origins".into(),
        0x08 => "MuSig2 participant keys".into(),
        0xfc => "proprietary".into(),
        t => format!("unknown type 0x{t:02x}"),
    }
}

/// Input signature fields, set aside when maps are compared (§4.0).
fn is_sig_type(t: u64) -> bool {
    matches!(t, 0x02 | 0x07 | 0x08 | 0x13 | 0x14)
}

fn ecdsa_sighash_name(t: u32) -> String {
    match EcdsaSighashType::from_standard(t) {
        Ok(s) => format!("{s}"),
        Err(_) => format!("0x{t:02x}"),
    }
}

fn tap_sighash_name(t: u8) -> String {
    match TapSighashType::from_consensus_u8(t) {
        Ok(s) => format!("{s}"),
        Err(_) => format!("0x{t:02x}"),
    }
}

#[derive(Debug, Clone)]
struct InputError {
    kind: &'static str,
    message: String,
}

fn ierr(kind: &'static str, message: impl Into<String>) -> InputError {
    InputError {
        kind,
        message: message.into(),
    }
}

/// The CHECKSIG* operands of a script: 33-byte (or 65-byte, flagged) pushes
/// before OP_CHECKSIG / OP_CHECKSIGVERIFY, the keys of an `m … n
/// OP_CHECKMULTISIG(VERIFY)`, and in tapscript 32-byte pushes before
/// OP_CHECKSIG / OP_CHECKSIGVERIFY / OP_CHECKSIGADD. OP_CODESEPARATOR is
/// unsupported (§4.3).
fn operands(script: &Script, tapscript: bool) -> Result<(Vec<Vec<u8>>, bool), InputError> {
    let ins: Vec<Instruction> = script
        .instructions()
        .collect::<Result<_, _>>()
        .map_err(|e| ierr("binding", format!("script does not parse: {e}")))?;
    let mut out = Vec::new();
    let mut multisig = false;
    for (j, ins_j) in ins.iter().enumerate() {
        if let Instruction::Op(o) = ins_j {
            if *o == op::OP_CODESEPARATOR {
                return Err(ierr(
                    "op-codeseparator",
                    "a script containing OP_CODESEPARATOR is not supported",
                ));
            }
            let is_cs = *o == op::OP_CHECKSIG
                || *o == op::OP_CHECKSIGVERIFY
                || (tapscript && *o == op::OP_CHECKSIGADD);
            if is_cs && j > 0 {
                if let Instruction::PushBytes(p) = &ins[j - 1] {
                    let ok = if tapscript {
                        p.len() == 32
                    } else {
                        p.len() == 33 || p.len() == 65
                    };
                    if ok {
                        out.push(p.as_bytes().to_vec());
                    }
                }
            }
            if !tapscript
                && (*o == op::OP_CHECKMULTISIG || *o == op::OP_CHECKMULTISIGVERIFY)
                && j > 0
            {
                if let Instruction::Op(n) = &ins[j - 1] {
                    let b = n.to_u8();
                    if (0x51..=0x60).contains(&b) {
                        let n = (b - 0x50) as usize;
                        if j > n {
                            for k in &ins[j - 1 - n..j - 1] {
                                if let Instruction::PushBytes(p) = k {
                                    if p.len() == 33 || p.len() == 65 {
                                        out.push(p.as_bytes().to_vec());
                                    }
                                }
                            }
                            multisig = true;
                        }
                    }
                }
            }
        }
    }
    Ok((out, multisig))
}

/// The data pushes of a push-only script, or `None` for any opcode or a
/// push that is not minimally encoded (BIP 62 rule 3: the encoding of each
/// push is otherwise a free choice the ntxid does not cover).
fn pushes(script: &Script) -> Option<Vec<Vec<u8>>> {
    let mut v = Vec::new();
    for i in script.instructions_minimal() {
        match i.ok()? {
            Instruction::PushBytes(p) => v.push(p.as_bytes().to_vec()),
            Instruction::Op(_) => return None,
        }
    }
    Some(v)
}

/// A small-integer push (`OP_1`..`OP_16`, or a minimal number push).
fn small_int(i: &Instruction) -> Option<usize> {
    match i {
        Instruction::Op(o) if (0x51..=0x60).contains(&o.to_u8()) => {
            Some((o.to_u8() - 0x50) as usize)
        }
        Instruction::PushBytes(p) => bitcoin::script::read_scriptint(p.as_bytes())
            .ok()
            .and_then(|n| usize::try_from(n).ok()),
        _ => None,
    }
}

/// The threshold of a script that is exactly `m <key>… n OP_CHECKMULTISIG`.
fn multisig_m(script: &Script) -> Option<usize> {
    let ins: Vec<Instruction> = script.instructions().collect::<Result<_, _>>().ok()?;
    let k = ins.len().checked_sub(3)?;
    if ins.last() != Some(&Instruction::Op(op::OP_CHECKMULTISIG)) {
        return None;
    }
    let m = small_int(&ins[0])?;
    let n = small_int(&ins[k + 1])?;
    let keys_ok = ins[1..=k]
        .iter()
        .all(|i| matches!(i, Instruction::PushBytes(p) if p.len() == 33 || p.len() == 65));
    (keys_ok && n == k && (1..=n).contains(&m)).then_some(m)
}

/// The key hashes of `OP_DUP OP_HASH160 <20> OP_EQUALVERIFY OP_CHECKSIG*`
/// fragments (miniscript `pkh`): their keys arrive in the stack.
fn pkh_hashes(script: &Script) -> Vec<Vec<u8>> {
    let ins: Vec<Instruction> = match script.instructions().collect::<Result<_, _>>() {
        Ok(v) => v,
        Err(_) => return vec![],
    };
    ins.windows(5)
        .filter_map(|w| match w {
            [Instruction::Op(a), Instruction::Op(b), Instruction::PushBytes(h), Instruction::Op(c), Instruction::Op(d)]
                if *a == op::OP_DUP
                    && *b == op::OP_HASH160
                    && h.len() == 20
                    && *c == op::OP_EQUALVERIFY
                    && (*d == op::OP_CHECKSIG || *d == op::OP_CHECKSIGVERIFY) =>
            {
                Some(h.as_bytes().to_vec())
            }
            _ => None,
        })
        .collect()
}

/// Whether a script is exactly `<key> OP_CHECKSIG`.
fn single_key(script: &Script, tapscript: bool) -> bool {
    let ins: Vec<Instruction> = match script.instructions().collect::<Result<_, _>>() {
        Ok(v) => v,
        Err(_) => return false,
    };
    let len_ok = |n: usize| {
        if tapscript {
            n == 32
        } else {
            n == 33 || n == 65
        }
    };
    matches!(&ins[..], [Instruction::PushBytes(p), Instruction::Op(o)]
        if len_ok(p.len()) && *o == op::OP_CHECKSIG)
}

/// The tapscript leaf shapes whose satisfaction this verb checks: `pk(K)`
/// (`<K> OP_CHECKSIG`, threshold 1) and `multi_a(m, K1..Kn)` (`<K1>
/// OP_CHECKSIG <K2> OP_CHECKSIGADD … <m> OP_NUMEQUAL`). Keys in script order.
fn tap_leaf_shape(script: &Script) -> Option<(Vec<XOnlyPublicKey>, usize)> {
    let ins: Vec<Instruction> = script.instructions().collect::<Result<_, _>>().ok()?;
    let key = |i: &Instruction| match i {
        Instruction::PushBytes(p) if p.len() == 32 => XOnlyPublicKey::from_slice(p.as_bytes()).ok(),
        _ => None,
    };
    if single_key(script, true) {
        return Some((vec![key(&ins[0])?], 1));
    }
    if ins.len() < 4 || ins.len() % 2 != 0 || ins.last() != Some(&Instruction::Op(op::OP_NUMEQUAL))
    {
        return None;
    }
    let body = &ins[..ins.len() - 2];
    let mut keys = Vec::new();
    for (j, pair) in body.chunks(2).enumerate() {
        let want = if j == 0 {
            op::OP_CHECKSIG
        } else {
            op::OP_CHECKSIGADD
        };
        if pair[1] != Instruction::Op(want) {
            return None;
        }
        keys.push(key(&pair[0])?);
    }
    let m = small_int(&ins[ins.len() - 2])?;
    (1..=keys.len()).contains(&m).then_some((keys, m))
}

fn spk_of(view: &Input, outpoint: &bitcoin::OutPoint) -> Result<Option<TxOut>, InputError> {
    if let Some(nwu) = &view.non_witness_utxo {
        if nwu.compute_txid() != outpoint.txid {
            return Err(ierr(
                "binding",
                "non_witness_utxo does not hash to the input's prevout txid",
            ));
        }
        let o = nwu
            .output
            .get(outpoint.vout as usize)
            .cloned()
            .ok_or_else(|| {
                ierr(
                    "binding",
                    "non_witness_utxo has no output at the prevout index",
                )
            })?;
        if let Some(wu) = &view.witness_utxo {
            if *wu != o {
                return Err(ierr(
                    "binding",
                    "witness_utxo disagrees with the prevout output of non_witness_utxo",
                ));
            }
        }
        return Ok(Some(o));
    }
    Ok(view.witness_utxo.clone())
}

// ---------------------------------------------------------------------------
// §4.0 — comparing the device's PSBT with the operator's
// ---------------------------------------------------------------------------

struct Compared {
    views: Vec<Input>,
    finalized: Vec<bool>,
    input_errors: BTreeMap<usize, InputError>,
}

/// Is `key` bound to a P2PKH / P2WPKH / P2SH-P2WPKH spk or an operand of the
/// redeem / witness script?
fn ecdsa_key_bound(
    pk: &PublicKey,
    spk: &Script,
    redeem: Option<&Script>,
    ws: Option<&Script>,
) -> bool {
    if !pk.compressed {
        return false;
    }
    let p2wpkh = ScriptBuf::new_p2wpkh(&pk.wpubkey_hash().expect("compressed"));
    if *spk == *ScriptBuf::new_p2pkh(&pk.pubkey_hash()) || *spk == *p2wpkh {
        return true;
    }
    if let Some(r) = redeem {
        if *r == *p2wpkh {
            return true;
        }
    }
    for s in [redeem, ws].into_iter().flatten() {
        if let Ok((ops, _)) = operands(s, false) {
            if ops.iter().any(|o| o[..] == pk.to_bytes()[..]) {
                return true;
            }
        }
    }
    false
}

fn tap_key_bound(
    x: &XOnlyPublicKey,
    internal: Option<&XOnlyPublicKey>,
    leaves: &[ScriptBuf],
) -> bool {
    if internal == Some(x) {
        return true;
    }
    leaves.iter().any(|l| {
        operands(l, true)
            .map(|(ops, _)| ops.iter().any(|o| o[..] == x.serialize()[..]))
            .unwrap_or(false)
    })
}

fn output_key(spk: &Script) -> Option<XOnlyPublicKey> {
    if spk.is_p2tr() {
        XOnlyPublicKey::from_slice(&spk.as_bytes()[2..34]).ok()
    } else {
        None
    }
}

fn redeem_commits(spk: &Script, redeem: &Script) -> bool {
    *spk == *ScriptBuf::new_p2sh(&redeem.script_hash())
}

fn ws_commits(spk: &Script, redeem: Option<&Script>, ws: &Script) -> bool {
    let p2wsh = ScriptBuf::new_p2wsh(&ws.wscript_hash());
    *spk == *p2wsh || redeem.is_some_and(|r| *r == *p2wsh && redeem_commits(spk, r))
}

struct Engine<'a> {
    secp: Secp256k1<All>,
    cfg: &'a Config,
    fp: Fingerprint,
}

impl Engine<'_> {
    fn derive(&self, path: &DerivationPath) -> Result<SecretKey, InputError> {
        self.cfg
            .master
            .derive_priv(&self.secp, path)
            .map(|mut x| {
                let sk = x.private_key;
                x.private_key.non_secure_erase();
                sk
            })
            .map_err(|e| {
                ierr(
                    "derivation-mismatch",
                    format!("derivation at {}: {e}", path_str(path)),
                )
            })
    }

    fn pk(&self, sk: &SecretKey) -> PublicKey {
        PublicKey::new(secp256k1::PublicKey::from_secret_key(&self.secp, sk))
    }

    /// Check a seed record for a key in some map: (fp, path) re-derives to the key.
    fn seed_record_ok(
        &self,
        key33: Option<&PublicKey>,
        x: Option<&XOnlyPublicKey>,
        path: &DerivationPath,
    ) -> bool {
        match self.derive(path) {
            Ok(sk) => {
                let pk = self.pk(&sk);
                key33.is_none_or(|k| *k == pk)
                    && x.is_none_or(|x| pk.inner.x_only_public_key().0 == *x)
            }
            Err(_) => false,
        }
    }

    fn compare(&self, op: &Loaded, dev: &Loaded, report: &mut Report) -> Compared {
        let n_in = op.psbt.inputs.len();
        let mut views: Vec<Input> = op.psbt.inputs.clone();
        let mut finalized = vec![false; n_in];
        let mut input_errors: BTreeMap<usize, InputError> = BTreeMap::new();
        let mut completed: Vec<String> = Vec::new();

        // Global map: any difference is 2.
        let g_o = &op.raw.global;
        let g_d = &dev.raw.global;
        let keys: BTreeSet<&Vec<u8>> = g_o.keys().chain(g_d.keys()).collect();
        for k in keys {
            if g_o.get(k) != g_d.get(k) {
                report.errors.push(ErrorEntry {
                    input: None,
                    output: None,
                    error: "device-altered-psbt".into(),
                    message: format!(
                        "global map: the device changed a pair of type 0x{:02x}",
                        raw::key_type(k)
                    ),
                });
            }
        }

        let tx = &op.psbt.unsigned_tx;
        let mut dropped_nwu: Vec<usize> = Vec::new();

        for i in 0..n_in {
            let o = &op.raw.inputs[i];
            let d = &dev.raw.inputs[i];
            let has_final =
                |m: &raw::RawMap| m.keys().any(|k| matches!(raw::key_type(k), 0x07 | 0x08));
            finalized[i] = has_final(d) && !has_final(o);
            let mut errs: Vec<String> = Vec::new();
            let mut added: Vec<Vec<u8>> = Vec::new();
            // Final data the operator's PSBT already holds is fixed: the
            // device's copy must be byte-identical (§4.0, changed or dropped
            // values are 2), and it may add none beside it.
            if has_final(o) {
                for t in [0x07u8, 0x08] {
                    let k = vec![t];
                    if o.get(&k) != d.get(&k) {
                        errs.push(format!(
                            "input {i}: the device changed or dropped the {} the operator's PSBT held",
                            input_type_name(t as u64)
                        ));
                    }
                }
            }
            for (k, v) in o {
                let t = raw::key_type(k);
                if is_sig_type(t) {
                    continue;
                }
                match d.get(k) {
                    Some(dv) if dv == v => {}
                    Some(_) => errs.push(format!("input {i}: changed {}", input_type_name(t))),
                    None if finalized[i] => {}
                    None if t == 0x00 => dropped_nwu.push(i),
                    None => errs.push(format!("input {i}: dropped {}", input_type_name(t))),
                }
            }
            for k in d.keys() {
                let t = raw::key_type(k);
                if !is_sig_type(t) && !o.contains_key(k) {
                    added.push(k.clone());
                }
            }
            if finalized[i] {
                completed.push(format!("input {i}: finalized by the device"));
            }
            // Order: UTXOs, then scripts and taproot data, then records.
            let rank = |k: &Vec<u8>| match raw::key_type(k) {
                0x00 | 0x01 => 0,
                0x04 | 0x05 | 0x15 | 0x17 | 0x18 => 1,
                0x06 | 0x16 => 2,
                _ => 3,
            };
            added.sort_by_key(rank);
            let dv = &dev.psbt.inputs[i];
            let outpoint = tx.input[i].previous_output;
            let mut need_tap_check = false;
            for k in &added {
                let t = raw::key_type(k);
                let view = &mut views[i];
                match t {
                    0x00 => {
                        let nwu = dv.non_witness_utxo.clone().expect("typed");
                        if nwu.compute_txid() != outpoint.txid {
                            errs.push(format!(
                                "input {i}: added non_witness_utxo does not hash to the prevout txid"
                            ));
                        } else {
                            view.non_witness_utxo = Some(nwu);
                            completed.push(format!("input {i}: added non_witness_utxo"));
                        }
                    }
                    0x01 => {
                        let wu = dv.witness_utxo.clone().expect("typed");
                        let nwu = view
                            .non_witness_utxo
                            .clone()
                            .or(dv.non_witness_utxo.clone());
                        match nwu {
                            Some(n) => {
                                if n.output.get(outpoint.vout as usize) == Some(&wu) {
                                    view.witness_utxo = Some(wu);
                                    completed.push(format!("input {i}: added witness_utxo"));
                                } else {
                                    errs.push(format!(
                                        "input {i}: added witness_utxo is not the prevout output of non_witness_utxo"
                                    ));
                                }
                            }
                            None => {
                                view.witness_utxo = Some(wu);
                                report.notes.insert("utxo-from-device");
                                completed.push(format!(
                                    "input {i}: added witness_utxo (amount and script are the device's word)"
                                ));
                            }
                        }
                    }
                    0x04 | 0x05 => {
                        let spk = spk_of(view, &outpoint)
                            .ok()
                            .flatten()
                            .map(|o| o.script_pubkey);
                        let Some(spk) = spk else {
                            errs.push(format!(
                                "input {i}: added {} with no prevout to check it against",
                                input_type_name(t)
                            ));
                            continue;
                        };
                        if t == 0x04 {
                            let r = dv.redeem_script.clone().expect("typed");
                            if redeem_commits(&spk, &r) {
                                view.redeem_script = Some(r);
                                completed.push(format!("input {i}: added redeem_script"));
                            } else {
                                errs.push(format!(
                                    "input {i}: added redeem_script does not hash to the spk"
                                ));
                            }
                        } else {
                            let w = dv.witness_script.clone().expect("typed");
                            let r = view.redeem_script.clone().or(dv.redeem_script.clone());
                            if ws_commits(&spk, r.as_deref(), &w) {
                                view.witness_script = Some(w);
                                completed.push(format!("input {i}: added witness_script"));
                            } else {
                                errs.push(format!(
                                    "input {i}: added witness_script does not commit to the spk"
                                ));
                            }
                        }
                    }
                    0x17 => {
                        view.tap_internal_key = dv.tap_internal_key;
                        need_tap_check = true;
                        completed.push(format!("input {i}: added tap_internal_key"));
                    }
                    0x18 => {
                        view.tap_merkle_root = dv.tap_merkle_root;
                        need_tap_check = true;
                        completed.push(format!("input {i}: added tap_merkle_root"));
                    }
                    0x15 => {
                        let cb = ControlBlock::decode(&k[1..]);
                        let spk = spk_of(view, &outpoint)
                            .ok()
                            .flatten()
                            .map(|o| o.script_pubkey);
                        let q = spk.as_deref().and_then(output_key);
                        match (cb, q) {
                            (Ok(cb), Some(q)) => {
                                let (s, ver) = dv.tap_scripts.get(&cb).cloned().expect("typed");
                                if cb.verify_taproot_commitment(&self.secp, q, &s) {
                                    view.tap_scripts.insert(cb, (s, ver));
                                    completed.push(format!("input {i}: added tap_scripts leaf"));
                                } else {
                                    errs.push(format!("input {i}: added tap_scripts leaf does not commit to the output key"));
                                }
                            }
                            _ => errs.push(format!(
                                "input {i}: added tap_scripts on a non-taproot input"
                            )),
                        }
                    }
                    0x06 => {
                        let pk = match secp256k1::PublicKey::from_slice(&k[1..]) {
                            Ok(p) => p,
                            Err(_) => {
                                errs.push(format!(
                                    "input {i}: added bip32_derivation with a bad key"
                                ));
                                continue;
                            }
                        };
                        let (fp, path) = dv.bip32_derivation.get(&pk).cloned().expect("typed");
                        let spk = spk_of(view, &outpoint)
                            .ok()
                            .flatten()
                            .map(|o| o.script_pubkey);
                        let bound = spk.as_ref().is_some_and(|s| {
                            ecdsa_key_bound(
                                &PublicKey::new(pk),
                                s,
                                view.redeem_script.as_deref(),
                                view.witness_script.as_deref(),
                            )
                        });
                        if !bound {
                            errs.push(format!("input {i}: added bip32_derivation for a key the script does not hold"));
                        } else if fp == self.fp {
                            if self.seed_record_ok(Some(&PublicKey::new(pk)), None, &path) {
                                view.bip32_derivation.insert(pk, (fp, path));
                                completed.push(format!("input {i}: added seed bip32_derivation"));
                            } else {
                                errs.push(format!(
                                    "input {i}: added seed bip32_derivation at {} does not derive to its key",
                                    path_str(&path)
                                ));
                            }
                        } else {
                            view.bip32_derivation.insert(pk, (fp, path));
                            report.notes.insert("record-from-device");
                            completed.push(format!("input {i}: added cosigner bip32_derivation"));
                        }
                    }
                    0x16 => {
                        let x = match XOnlyPublicKey::from_slice(&k[1..]) {
                            Ok(p) => p,
                            Err(_) => {
                                errs.push(format!(
                                    "input {i}: added tap_key_origins with a bad key"
                                ));
                                continue;
                            }
                        };
                        let rec = dv.tap_key_origins.get(&x).cloned().expect("typed");
                        let leaves: Vec<ScriptBuf> =
                            view.tap_scripts.values().map(|(s, _)| s.clone()).collect();
                        if !tap_key_bound(&x, view.tap_internal_key.as_ref(), &leaves) {
                            errs.push(format!("input {i}: added tap_key_origins for a key the script does not hold"));
                        } else if rec.1 .0 == self.fp {
                            if self.seed_record_ok(None, Some(&x), &rec.1 .1) {
                                view.tap_key_origins.insert(x, rec);
                                completed.push(format!("input {i}: added seed tap_key_origins"));
                            } else {
                                errs.push(format!(
                                    "input {i}: added seed tap_key_origins at {} does not derive to its key",
                                    path_str(&rec.1 .1)
                                ));
                            }
                        } else {
                            view.tap_key_origins.insert(x, rec);
                            report.notes.insert("record-from-device");
                            completed.push(format!("input {i}: added cosigner tap_key_origins"));
                        }
                    }
                    t => errs.push(format!("input {i}: added {}", input_type_name(t))),
                }
            }
            if need_tap_check {
                let view = &views[i];
                let spk = spk_of(view, &outpoint)
                    .ok()
                    .flatten()
                    .map(|o| o.script_pubkey);
                let ok = match (spk.as_deref().and_then(output_key), view.tap_internal_key) {
                    (Some(q), Some(ik)) => {
                        ik.tap_tweak(&self.secp, view.tap_merkle_root)
                            .0
                            .to_x_only_public_key()
                            == q
                    }
                    _ => false,
                };
                if !ok {
                    errs.push(format!(
                        "input {i}: added tap_internal_key / tap_merkle_root do not tweak to the output key"
                    ));
                }
            }
            if !errs.is_empty() {
                input_errors.insert(i, ierr("device-altered-psbt", errs.join("; ")));
            }
        }

        // Dropped non_witness_utxo: Core's own rule (§4.0).
        if !dropped_nwu.is_empty() {
            let all_v1 = (0..n_in).all(|i| {
                spk_of(&views[i], &tx.input[i].previous_output)
                    .ok()
                    .flatten()
                    .and_then(|o| o.script_pubkey.witness_version())
                    .is_some_and(|v| v.to_num() >= 1)
            });
            let acp_requested = op
                .psbt
                .inputs
                .iter()
                .any(|inp| inp.sighash_type.is_some_and(|s| s.to_u32() & 0x80 != 0));
            let acp_signed = dev.raw.inputs.iter().any(|m| {
                m.iter().any(|(k, v)| match raw::key_type(k) {
                    0x02 => v.last().is_some_and(|b| b & 0x80 != 0),
                    0x13 | 0x14 => v.len() == 65 && v[64] & 0x80 != 0,
                    _ => false,
                })
            });
            for i in dropped_nwu {
                let wu = dev.psbt.inputs[i].witness_utxo.is_some();
                if all_v1 && !acp_requested && !acp_signed && wu {
                    completed.push(format!("input {i}: dropped non_witness_utxo"));
                } else {
                    let e = input_errors
                        .entry(i)
                        .or_insert_with(|| ierr("device-altered-psbt", ""));
                    if !e.message.is_empty() {
                        e.message.push_str("; ");
                    }
                    e.message.push_str(&format!(
                        "input {i}: dropped non_witness_utxo (allowed only when every input is witness v1+, none uses ANYONECANPAY, and witness_utxo is present)"
                    ));
                }
            }
        }

        // Outputs.
        let any_final = finalized.iter().any(|f| *f);
        for j in 0..op.psbt.outputs.len() {
            let o = &op.raw.outputs[j];
            let d = &dev.raw.outputs[j];
            let dv = &dev.psbt.outputs[j];
            let spk = tx.output[j].script_pubkey.clone();
            let mut errs: Vec<String> = Vec::new();
            for (k, v) in o {
                let t = raw::key_type(k);
                match d.get(k) {
                    Some(x) if x == v => {}
                    Some(_) => errs.push(format!("output {j}: changed {}", output_type_name(t))),
                    None if any_final && matches!(t, 0x02 | 0x07) => {
                        completed.push(format!("output {j}: dropped {}", output_type_name(t)))
                    }
                    None => errs.push(format!("output {j}: dropped {}", output_type_name(t))),
                }
            }
            let mut added: Vec<&Vec<u8>> = d.keys().filter(|k| !o.contains_key(*k)).collect();
            added.sort_by_key(|k| match raw::key_type(k) {
                0x00 | 0x01 | 0x05 | 0x06 => 0,
                _ => 1,
            });
            let redeem = dv.redeem_script.clone();
            let ws = dv.witness_script.clone();
            let tree_leaves: Vec<ScriptBuf> = dv
                .tap_tree
                .as_ref()
                .map(|t| t.script_leaves().map(|l| l.script().to_owned()).collect())
                .unwrap_or_default();
            let mut tap_checked = false;
            for k in added {
                let t = raw::key_type(k);
                match t {
                    0x00 => {
                        if redeem.as_ref().is_some_and(|r| redeem_commits(&spk, r)) {
                            completed.push(format!("output {j}: added redeem_script"));
                        } else {
                            errs.push(format!(
                                "output {j}: added redeem_script does not hash to the spk"
                            ));
                        }
                    }
                    0x01 => {
                        if ws
                            .as_ref()
                            .is_some_and(|w| ws_commits(&spk, redeem.as_deref(), w))
                        {
                            completed.push(format!("output {j}: added witness_script"));
                        } else {
                            errs.push(format!(
                                "output {j}: added witness_script does not commit to the spk"
                            ));
                        }
                    }
                    0x05 | 0x06 => {
                        if tap_checked {
                            continue;
                        }
                        tap_checked = true;
                        let root = dv.tap_tree.as_ref().map(|t| t.root_hash());
                        let ok = match (output_key(&spk), dv.tap_internal_key) {
                            (Some(q), Some(ik)) => {
                                ik.tap_tweak(&self.secp, root).0.to_x_only_public_key() == q
                            }
                            _ => false,
                        };
                        if ok {
                            completed
                                .push(format!("output {j}: added tap_internal_key / tap_tree"));
                        } else {
                            errs.push(format!(
                                "output {j}: added tap_internal_key / tap_tree do not tweak to the output key"
                            ));
                        }
                    }
                    0x02 => {
                        let Ok(pk) = secp256k1::PublicKey::from_slice(&k[1..]) else {
                            errs.push(format!("output {j}: added bip32_derivation with a bad key"));
                            continue;
                        };
                        let (fp, path) = dv.bip32_derivation.get(&pk).cloned().expect("typed");
                        let pk = PublicKey::new(pk);
                        if !ecdsa_key_bound(&pk, &spk, redeem.as_deref(), ws.as_deref()) {
                            errs.push(format!("output {j}: added bip32_derivation for a key the script does not hold"));
                        } else if fp == self.fp {
                            if self.seed_record_ok(Some(&pk), None, &path) {
                                completed.push(format!("output {j}: added seed bip32_derivation"));
                            } else {
                                errs.push(format!(
                                    "output {j}: added seed bip32_derivation at {} does not derive to its key",
                                    path_str(&path)
                                ));
                            }
                        } else {
                            report.notes.insert("record-from-device");
                            completed.push(format!("output {j}: added cosigner bip32_derivation"));
                        }
                    }
                    0x07 => {
                        let Ok(x) = XOnlyPublicKey::from_slice(&k[1..]) else {
                            errs.push(format!("output {j}: added tap_key_origins with a bad key"));
                            continue;
                        };
                        let rec = dv.tap_key_origins.get(&x).cloned().expect("typed");
                        let ik = dv.tap_internal_key.or(op.psbt.outputs[j].tap_internal_key);
                        let committed = match (output_key(&spk), ik) {
                            (Some(q), Some(ik)) => {
                                let root = dv.tap_tree.as_ref().map(|t| t.root_hash());
                                ik.tap_tweak(&self.secp, root).0.to_x_only_public_key() == q
                            }
                            _ => false,
                        };
                        if !committed || !tap_key_bound(&x, ik.as_ref(), &tree_leaves) {
                            errs.push(format!("output {j}: added tap_key_origins for a key the output does not commit to"));
                        } else if rec.1 .0 == self.fp {
                            if self.seed_record_ok(None, Some(&x), &rec.1 .1) {
                                completed.push(format!("output {j}: added seed tap_key_origins"));
                            } else {
                                errs.push(format!(
                                    "output {j}: added seed tap_key_origins at {} does not derive to its key",
                                    path_str(&rec.1 .1)
                                ));
                            }
                        } else {
                            report.notes.insert("record-from-device");
                            completed.push(format!("output {j}: added cosigner tap_key_origins"));
                        }
                    }
                    t => errs.push(format!("output {j}: added {}", output_type_name(t))),
                }
            }
            for e in errs {
                report.errors.push(ErrorEntry {
                    input: None,
                    output: Some(j),
                    error: "device-altered-psbt".into(),
                    message: e,
                });
            }
        }

        if any_final {
            report.notes.insert("device-finalized-psbt");
        }
        if completed
            .iter()
            .any(|c| !c.contains("finalized by the device"))
        {
            report.notes.insert("device-completed-psbt");
        }
        report.note_details.extend(completed);
        Compared {
            views,
            finalized,
            input_errors,
        }
    }
}

// ---------------------------------------------------------------------------
// §4.1-§4.5 — per input
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    P2pkh,
    P2sh,
    P2wpkh,
    P2shP2wpkh,
    P2wsh,
    P2shP2wsh,
    P2tr,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::P2pkh => "p2pkh",
            Kind::P2sh => "p2sh",
            Kind::P2wpkh => "p2wpkh",
            Kind::P2shP2wpkh => "p2sh-p2wpkh",
            Kind::P2wsh => "p2wsh",
            Kind::P2shP2wsh => "p2sh-p2wsh",
            Kind::P2tr => "p2tr",
        }
    }
}

#[derive(Clone)]
struct Cand {
    sk: SecretKey,
    pk: PublicKey,
    path: DerivationPath,
}

impl Drop for Cand {
    fn drop(&mut self) {
        self.sk.non_secure_erase();
    }
}

/// Where a signature is attributed.
#[derive(Clone, Debug)]
enum Who {
    /// Named ECDSA key (partial_sigs map key, P2PKH / P2WPKH pubkey element).
    Ecdsa(PublicKey),
    /// ECDSA script stack element, attributed by trial.
    TrialEcdsa,
    /// Taproot key path (named: the output key).
    TapKey,
    /// Named tapscript signature (x-only key, leaf hash).
    TapScript(XOnlyPublicKey, TapLeafHash),
    /// Tapscript stack element, attributed by trial within a leaf; the key
    /// whose stack slot it fills.
    TrialTap(TapLeafHash, Option<XOnlyPublicKey>),
}

#[derive(Clone, Debug)]
struct SigItem {
    raw: Vec<u8>,
    who: Who,
}

/// An ECDSA signature still waiting for the run's variant.
struct EcdsaOpen {
    idx: usize,
    raw: [u8; 64],
    high_s: bool,
    norm: [u8; 64],
    exp0: ecdsa::Signature,
    lowr: ecdsa::Signature,
    lowr_c: u32,
    deciding: bool,
    msg: Message,
    sk: SecretKey,
    observed: ecdsa::Signature,
}

struct Leaf {
    script: ScriptBuf,
    ver: LeafVersion,
}

struct InputOutcome {
    reports: Vec<SigReport>,
    open: Vec<(usize, EcdsaOpen)>,
    notes: Vec<&'static str>,
}

/// The signatures of one input, whichever file they come from.
enum Source {
    Stack {
        script_sig: ScriptBuf,
        witness: Witness,
    },
    Partial(raw::RawMap),
}

struct Ctx<'c> {
    i: usize,
    tx: &'c Transaction,
    view: &'c Input,
    prevouts: &'c [Option<TxOut>],
    spk: ScriptBuf,
    amount: Amount,
    kind: Kind,
    redeem: Option<ScriptBuf>,
    ws: Option<ScriptBuf>,
    q: Option<XOnlyPublicKey>,
    leaves: BTreeMap<TapLeafHash, Leaf>,
    cands: Vec<Cand>,
    requested: u32,
    /// Signatures already in the operator's PSBT for this input (cosigners'),
    /// by raw key → raw value (types 0x02 / 0x13 / 0x14).
    held: raw::RawMap,
    /// The elements of the operator's own final stack for this input, if it
    /// held one (they are held signatures too, §4.0).
    held_final: Vec<Vec<u8>>,
    /// The final stack's script or leaf shape is one whose satisfaction the
    /// verb does not check (note `unsupported-script-shape`, 4).
    unchecked_shape: bool,
}

impl Engine<'_> {
    fn cand_by_pk(&self, c: &Ctx, pk: &PublicKey) -> Option<Cand> {
        c.cands.iter().find(|x| x.pk == *pk).cloned()
    }

    fn cand_by_x(&self, c: &Ctx, x: &XOnlyPublicKey) -> Option<Cand> {
        c.cands
            .iter()
            .find(|k| k.pk.inner.x_only_public_key().0 == *x)
            .cloned()
    }

    fn ecdsa_script_code(&self, c: &Ctx) -> Option<ScriptBuf> {
        match c.kind {
            Kind::P2pkh => Some(c.spk.clone()),
            Kind::P2sh => c.redeem.clone(),
            _ => None,
        }
    }

    /// The ECDSA sighash for this input with a raw type byte.
    fn ecdsa_msg(&self, c: &Ctx, t: u8, flagged: &mut bool) -> Result<Message, String> {
        let cache = SighashCache::new(c.tx);
        let t32 = t as u32;
        let h: [u8; 32] = match c.kind {
            Kind::P2pkh | Kind::P2sh => {
                let sc = self.ecdsa_script_code(c).expect("legacy");
                if t32 & 0x1f == 3 && c.i >= c.tx.output.len() {
                    *flagged = true;
                }
                cache
                    .legacy_signature_hash(c.i, &sc, t32)
                    .map_err(|e| e.to_string())?
                    .to_byte_array()
            }
            Kind::P2wpkh | Kind::P2shP2wpkh => {
                let prog = if c.kind == Kind::P2wpkh {
                    c.spk.clone()
                } else {
                    c.redeem.clone().expect("redeem")
                };
                let mut cache = cache;
                cache
                    .p2wpkh_signature_hash(
                        c.i,
                        &prog,
                        c.amount,
                        EcdsaSighashType::from_consensus(t32),
                    )
                    .map_err(|e| e.to_string())?
                    .to_byte_array()
            }
            Kind::P2wsh | Kind::P2shP2wsh => {
                let mut cache = cache;
                cache
                    .p2wsh_signature_hash(
                        c.i,
                        c.ws.as_ref().expect("ws"),
                        c.amount,
                        EcdsaSighashType::from_consensus(t32),
                    )
                    .map_err(|e| e.to_string())?
                    .to_byte_array()
            }
            Kind::P2tr => return Err("ECDSA on a taproot input".into()),
        };
        Ok(Message::from_digest(h))
    }

    fn tap_msg(&self, c: &Ctx, t: u8, leaf: Option<TapLeafHash>) -> Result<Message, InputError> {
        let st = TapSighashType::from_consensus_u8(t)
            .map_err(|e| ierr("invalid-signature", e.to_string()))?;
        let mut cache = SighashCache::new(c.tx);
        let acp = t & 0x80 != 0;
        let h = if acp {
            let own = c.prevouts[c.i].clone().expect("own prevout");
            let p = Prevouts::One(c.i, own);
            cache.taproot_signature_hash(c.i, &p, None, leaf.map(|l| (l, 0xFFFFFFFF)), st)
        } else {
            let all: Option<Vec<TxOut>> = c.prevouts.iter().cloned().collect();
            let all = all.ok_or_else(|| {
                ierr(
                    "missing-prevout",
                    "BIP 341 needs every input's prevout (witness_utxo or non_witness_utxo); one is missing",
                )
            })?;
            let p = Prevouts::All(&all);
            cache.taproot_signature_hash(c.i, &p, None, leaf.map(|l| (l, 0xFFFFFFFF)), st)
        };
        h.map(|h| Message::from_digest(h.to_byte_array()))
            .map_err(|e| ierr("invalid-signature", e.to_string()))
    }
}

fn hex32(b: &[u8]) -> String {
    hex::encode(b)
}

/// A parsed ECDSA element: DER plus one sighash byte.
fn parse_ecdsa(raw: &[u8]) -> Option<(ecdsa::Signature, u8)> {
    let (t, der) = raw.split_last()?;
    ecdsa::Signature::from_der(der).ok().map(|s| (s, *t))
}

fn schnorr_shaped(raw: &[u8]) -> bool {
    raw.len() == 64 || raw.len() == 65
}

impl Engine<'_> {
    fn base_report(&self, c: &Ctx, algo: &str, label: &str) -> SigReport {
        SigReport {
            input: c.i,
            script_type: c.kind.name().into(),
            algorithm: algo.into(),
            path_label: label.into(),
            ..Default::default()
        }
    }

    /// §4.5 for an ECDSA signature by a seed key. Returns the report and, when
    /// the verdict waits for the variant, the open state.
    fn check_ecdsa_seed(
        &self,
        c: &Ctx,
        cand: &Cand,
        raw: &[u8],
        notes: &mut Vec<&'static str>,
    ) -> Result<(SigReport, Option<EcdsaOpen>), InputError> {
        let mut r = self.base_report(c, "ecdsa", "");
        r.origin_path = Some(path_str(&cand.path));
        r.pubkey = Some(cand.pk.to_string());
        let Some((sig, t)) = parse_ecdsa(raw) else {
            r.verdict = "invalid-signature".into();
            r.reason = Some("not a DER signature plus a sighash byte".into());
            return Ok((r, None));
        };
        r.sighash_type = Some(ecdsa_sighash_name(t as u32));
        let mut flagged = false;
        let msg = self
            .ecdsa_msg(c, t, &mut flagged)
            .map_err(|e| ierr("binding", e))?;
        if flagged {
            notes.push("legacy-sighash-single-bug");
        }
        let mut norm = sig;
        norm.normalize_s();
        let high_s = norm != sig;
        if self.secp.verify_ecdsa(&msg, &norm, &cand.pk.inner).is_err() {
            r.verdict = "invalid-signature".into();
            return Ok((r, None));
        }
        r.observed_nonce = Some(hex32(&sig.serialize_compact()[..32]));
        if self.cfg.show_nonce {
            r.observed_k = Some(hex::encode(
                nonce::ecdsa_k(&sig, &msg, &cand.sk).map_err(|e| ierr("internal", e))?,
            ));
        }
        if t as u32 != c.requested {
            r.verdict = "mismatch".into();
            r.reason = Some("sighash-not-requested".into());
            return Ok((r, None));
        }
        let exp0 = nonce::ecdsa_at_counter(&self.secp, &msg, &cand.sk, 0);
        let (lowr, lowr_c) = nonce::ecdsa_first_low_r(&self.secp, &msg, &cand.sk)
            .ok_or_else(|| ierr("internal", "the low-R loop reached its cap of 256"))?;
        let open = EcdsaOpen {
            idx: 0,
            raw: sig.serialize_compact(),
            high_s,
            norm: norm.serialize_compact(),
            deciding: !nonce::is_low_r(&exp0),
            exp0,
            lowr,
            lowr_c,
            msg,
            sk: cand.sk,
            observed: sig,
        };
        Ok((r, Some(open)))
    }

    /// §4.5 for a Schnorr signature by a seed key (final verdict here).
    #[allow(clippy::too_many_arguments)]
    fn check_tap_seed(
        &self,
        c: &Ctx,
        cand: &Cand,
        raw: &[u8],
        leaf: Option<TapLeafHash>,
        report: &mut Report,
    ) -> Result<SigReport, InputError> {
        let label = if leaf.is_some() {
            "script path"
        } else {
            "key path"
        };
        let mut r = self.base_report(c, "schnorr", label);
        r.origin_path = Some(path_str(&cand.path));
        let kp0 = Keypair::from_secret_key(&self.secp, &cand.sk);
        let kp = if leaf.is_none() {
            kp0.tap_tweak(&self.secp, c.view.tap_merkle_root)
                .to_keypair()
        } else {
            kp0
        };
        r.pubkey = Some(kp.x_only_public_key().0.to_string());
        if !schnorr_shaped(raw) || (raw.len() == 65 && raw[64] == 0x00) {
            r.verdict = "invalid-signature".into();
            r.reason = Some(if raw.len() == 65 {
                "65-byte signature with sighash byte 0x00 (BIP 341)".into()
            } else {
                "not a 64- or 65-byte Schnorr signature".into()
            });
            return Ok(r);
        }
        let t = if raw.len() == 65 { raw[64] } else { 0 };
        r.sighash_type = Some(tap_sighash_name(t));
        let msg = match self.tap_msg(c, t, leaf) {
            Ok(m) => m,
            Err(e) if e.kind == "invalid-signature" => {
                r.verdict = "invalid-signature".into();
                r.reason = Some(e.message);
                return Ok(r);
            }
            Err(e) => return Err(e),
        };
        let sig = schnorr::Signature::from_slice(&raw[..64]);
        let ok = sig
            .as_ref()
            .map(|s| {
                self.secp
                    .verify_schnorr(s, &msg, &kp.x_only_public_key().0)
                    .is_ok()
            })
            .unwrap_or(false);
        if !ok {
            r.verdict = "invalid-signature".into();
            return Ok(r);
        }
        let sig = sig.expect("verified");
        let exp = nonce::schnorr_zero_aux(&self.secp, &msg, &kp);
        r.observed_nonce = Some(hex32(&raw[..32]));
        r.expected_nonce = Some(hex32(&exp.as_ref()[..32]));
        if self.cfg.show_nonce {
            r.observed_k = Some(hex::encode(
                nonce::schnorr_k(&sig, &msg, &kp).map_err(|e| ierr("internal", e))?,
            ));
            r.expected_k = Some(hex::encode(
                nonce::schnorr_k(&exp, &msg, &kp).map_err(|e| ierr("internal", e))?,
            ));
        }
        r.variant = Some("bip340-zero-aux".into());
        if t as u32 != c.requested {
            r.verdict = "mismatch".into();
            r.reason = Some("sighash-not-requested".into());
            report.seen.insert("sighash");
            return Ok(r);
        }
        if raw[..64] == exp.as_ref()[..] {
            r.verdict = "match".into();
            report.seen.insert("bip340-zero-aux");
        } else if self.cfg.variant == Variant::Bip340ZeroAux {
            r.verdict = "mismatch".into();
            report.seen.insert("bip340-random-aux");
        } else {
            r.verdict = "unverifiable".into();
            report.seen.insert("bip340-random-aux");
        }
        Ok(r)
    }

    /// Verify an ECDSA element against a (non-seed) key with its own sighash.
    fn ecdsa_verifies(&self, c: &Ctx, raw: &[u8], pk: &PublicKey) -> bool {
        let Some((mut sig, t)) = parse_ecdsa(raw) else {
            return false;
        };
        sig.normalize_s();
        let mut f = false;
        match self.ecdsa_msg(c, t, &mut f) {
            Ok(m) => self.secp.verify_ecdsa(&m, &sig, &pk.inner).is_ok(),
            Err(_) => false,
        }
    }

    fn tap_verifies(
        &self,
        c: &Ctx,
        raw: &[u8],
        x: &XOnlyPublicKey,
        leaf: Option<TapLeafHash>,
    ) -> bool {
        if !schnorr_shaped(raw) || (raw.len() == 65 && raw[64] == 0) {
            return false;
        }
        let t = if raw.len() == 65 { raw[64] } else { 0 };
        let Ok(m) = self.tap_msg(c, t, leaf) else {
            return false;
        };
        schnorr::Signature::from_slice(&raw[..64])
            .map(|s| self.secp.verify_schnorr(&s, &m, x).is_ok())
            .unwrap_or(false)
    }

    fn not_this_seed(&self, c: &Ctx, algo: &str, label: &str, key: String) -> SigReport {
        let mut r = self.base_report(c, algo, label);
        r.pubkey = Some(key);
        r.verdict = "not-this-seed".into();
        r
    }

    fn ecdsa_operand_keys(&self, c: &Ctx) -> Result<Vec<PublicKey>, InputError> {
        let s = match c.kind {
            Kind::P2sh => c.redeem.clone(),
            Kind::P2wsh | Kind::P2shP2wsh => c.ws.clone(),
            _ => None,
        };
        let Some(s) = s else { return Ok(vec![]) };
        let (ops, _) = operands(&s, false)?;
        ops.iter()
            .map(|o| {
                let pk = PublicKey::from_slice(o)
                    .map_err(|_| ierr("binding", "script holds a bad key"))?;
                Ok(pk)
            })
            .collect()
    }

    fn is_ecdsa_operand(&self, c: &Ctx, pk: &PublicKey) -> bool {
        if matches!(c.kind, Kind::P2pkh | Kind::P2wpkh | Kind::P2shP2wpkh) {
            return ecdsa_key_bound(pk, &c.spk, c.redeem.as_deref(), None);
        }
        if self
            .ecdsa_operand_keys(c)
            .map(|v| v.contains(pk))
            .unwrap_or(false)
        {
            return true;
        }
        // A `pkh` fragment's key (its hash is in the script).
        let s = match c.kind {
            Kind::P2sh => c.redeem.as_ref(),
            Kind::P2wsh | Kind::P2shP2wsh => c.ws.as_ref(),
            _ => None,
        };
        s.is_some_and(|s| pkh_hashes(s).contains(&pk.pubkey_hash().as_byte_array().to_vec()))
    }

    fn leaf_operands(&self, leaf: &Leaf) -> Result<Vec<XOnlyPublicKey>, InputError> {
        let (ops, _) = operands(&leaf.script, true)?;
        ops.iter()
            .map(|o| {
                XOnlyPublicKey::from_slice(o).map_err(|_| ierr("binding", "leaf holds a bad key"))
            })
            .collect()
    }

    /// Analyse one input (§4.1-§4.5).
    fn input(
        &self,
        c: &mut Ctx,
        src: Source,
        finalized_psbt: bool,
        report: &mut Report,
    ) -> Result<InputOutcome, InputError> {
        let mut out = InputOutcome {
            reports: vec![],
            open: vec![],
            notes: vec![],
        };
        let mut items: Vec<SigItem> = Vec::new();
        // Keys signed in the stack, for the cosigner rule; (bytes) present.
        let mut stack_elems: Vec<Vec<u8>> = Vec::new();
        let mut spent_leaf: Option<TapLeafHash> = None;
        let mut key_spend = false;
        let mut device_partials: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();

        match &src {
            Source::Partial(m) => {
                for (k, v) in m {
                    match raw::key_type(k) {
                        0x02 => {
                            let pk = PublicKey::from_slice(&k[1..]).map_err(|_| {
                                ierr(
                                    "unexpected-signature",
                                    "partial_sigs key is not a public key",
                                )
                            })?;
                            if !pk.compressed {
                                return Err(ierr(
                                    "uncompressed-key",
                                    "an uncompressed key is out of scope",
                                ));
                            }
                            items.push(SigItem {
                                raw: v.clone(),
                                who: Who::Ecdsa(pk),
                            });
                        }
                        0x13 => items.push(SigItem {
                            raw: v.clone(),
                            who: Who::TapKey,
                        }),
                        0x14 => {
                            if k.len() != 65 {
                                return Err(ierr(
                                    "unexpected-signature",
                                    "malformed tap_script_sigs key",
                                ));
                            }
                            let x = XOnlyPublicKey::from_slice(&k[1..33]).map_err(|_| {
                                ierr(
                                    "unexpected-signature",
                                    "tap_script_sigs key is not an x-only key",
                                )
                            })?;
                            let lh = TapLeafHash::from_slice(&k[33..65]).expect("32");
                            items.push(SigItem {
                                raw: v.clone(),
                                who: Who::TapScript(x, lh),
                            });
                        }
                        _ => {}
                    }
                }
            }
            Source::Stack {
                script_sig,
                witness,
            } => {
                let (it, elems, leaf, ks) = self.parse_stack(c, script_sig, witness)?;
                items = it;
                stack_elems = elems;
                spent_leaf = leaf;
                key_spend = ks;
                if c.unchecked_shape {
                    out.notes.push("unsupported-script-shape");
                }
                if finalized_psbt {
                    // A partial signature left beside final data must agree with it.
                    if let Some(m) = self.device_raw(c.i) {
                        for (k, v) in m {
                            if matches!(raw::key_type(k), 0x02 | 0x13 | 0x14) {
                                device_partials.push((k.clone(), v.clone()));
                            }
                        }
                    }
                }
            }
        }
        for (_, v) in &device_partials {
            if !stack_elems.contains(v) {
                return Err(ierr(
                    "device-altered-psbt",
                    format!(
                        "input {}: a partial signature disagrees with the final stack",
                        c.i
                    ),
                ));
            }
        }

        // Cosigner rule (§4.0): operator-held signatures reappear unchanged.
        // An omission counts only where the threshold left room for a cosigner
        // beside the seed's signing-set members; otherwise the drop was forced.
        let ecdsa_room = {
            let s = match c.kind {
                Kind::P2sh => c.redeem.clone(),
                Kind::P2wsh | Kind::P2shP2wsh => c.ws.clone(),
                _ => None,
            };
            let m = s.as_deref().and_then(multisig_m).unwrap_or(1);
            let members = c
                .cands
                .iter()
                .filter(|k| self.is_ecdsa_operand(c, &k.pk))
                .map(|k| k.pk)
                .collect::<BTreeSet<_>>()
                .len();
            m > members
        };
        let tap_room = |lh: &TapLeafHash| -> bool {
            let Some(leaf) = c.leaves.get(lh) else {
                return true;
            };
            match tap_leaf_shape(&leaf.script) {
                Some((keys, m)) => {
                    m > keys
                        .iter()
                        .filter(|x| self.cand_by_x(c, x).is_some())
                        .count()
                }
                None => true,
            }
        };
        if !matches!(src, Source::Partial(_)) {
            for (k, v) in &c.held.clone() {
                if stack_elems.contains(v) {
                    continue;
                }
                match raw::key_type(k) {
                    0x02 => {
                        let pk = PublicKey::from_slice(&k[1..])
                            .map_err(|_| ierr("binding", "bad key"))?;
                        if stack_elems.iter().any(|e| self.ecdsa_verifies(c, e, &pk)) {
                            return Err(ierr("device-altered-psbt", format!("input {}: the cosigner signature by {pk} the operator's PSBT held was changed", c.i)));
                        }
                        if self.is_ecdsa_operand(c, &pk) && !stack_elems.is_empty() && ecdsa_room {
                            out.notes.push("cosigner-signature-omitted");
                        }
                    }
                    0x13 => {
                        if key_spend {
                            return Err(ierr("device-altered-psbt", format!("input {}: the key-path signature the operator's PSBT held was changed", c.i)));
                        }
                    }
                    0x14 => {
                        let x = XOnlyPublicKey::from_slice(&k[1..33])
                            .map_err(|_| ierr("binding", "bad key"))?;
                        let lh = TapLeafHash::from_slice(&k[33..65]).expect("32");
                        if spent_leaf == Some(lh) {
                            if stack_elems
                                .iter()
                                .any(|e| self.tap_verifies(c, e, &x, Some(lh)))
                            {
                                return Err(ierr("device-altered-psbt", format!("input {}: the cosigner signature by {x} the operator's PSBT held was changed", c.i)));
                            }
                            if tap_room(&lh) {
                                out.notes.push("cosigner-signature-omitted");
                            }
                        }
                    }
                    _ => {}
                }
            }
        } else if let Source::Partial(m) = &src {
            for (k, v) in &c.held {
                match m.get(k) {
                    Some(x) if x == v => {}
                    Some(_) => {
                        return Err(ierr(
                            "device-altered-psbt",
                            format!(
                            "input {}: a cosigner signature the operator's PSBT held was changed",
                            c.i
                        ),
                        ))
                    }
                    None => {
                        return Err(ierr(
                            "device-altered-psbt",
                            format!(
                            "input {}: a cosigner signature the operator's PSBT held was dropped",
                            c.i
                        ),
                        ))
                    }
                }
            }
        }

        // Attribution and checks.
        let mut signed_ecdsa: BTreeSet<PublicKey> = BTreeSet::new();
        let mut key_path_sig = false;
        let mut script_sigs: Vec<(usize, XOnlyPublicKey, TapLeafHash)> = Vec::new();
        let internal_seed = c
            .view
            .tap_internal_key
            .as_ref()
            .and_then(|ik| self.cand_by_x(c, ik));
        let held_by_key = |k: &[u8]| -> Option<Vec<u8>> {
            c.held
                .iter()
                .find(|(hk, _)| hk[..] == *k)
                .map(|(_, v)| v.clone())
        };
        let multisig_stack = matches!(src, Source::Stack { .. })
            && !c.unchecked_shape
            && match c.kind {
                Kind::P2sh => c.redeem.as_deref().and_then(multisig_m).is_some(),
                Kind::P2wsh | Kind::P2shP2wsh => c.ws.as_deref().and_then(multisig_m).is_some(),
                _ => false,
            };
        let mut last_ms: Option<usize> = None;
        for item in items {
            match &item.who {
                Who::Ecdsa(pk) => {
                    if c.kind == Kind::P2tr {
                        return Err(ierr(
                            "unexpected-signature",
                            "an ECDSA signature on a taproot input",
                        ));
                    }
                    if let Some(cand) = self.cand_by_pk(c, pk) {
                        if !self.is_ecdsa_operand(c, pk) {
                            return Err(ierr(
                                "binding",
                                format!("seed key {pk} cannot spend this prevout"),
                            ));
                        }
                        let (r, open) =
                            self.check_ecdsa_seed(c, &cand, &item.raw, &mut out.notes)?;
                        signed_ecdsa.insert(*pk);
                        out.reports.push(r);
                        if let Some(o) = open {
                            out.open.push((out.reports.len() - 1, o));
                        }
                    } else if self.is_ecdsa_operand(c, pk) && self.ecdsa_verifies(c, &item.raw, pk)
                    {
                        let mut k = vec![0x02];
                        k.extend(pk.to_bytes());
                        if held_by_key(&k).is_some_and(|v| v != item.raw) {
                            return Err(ierr(
                                "device-altered-psbt",
                                "a held cosigner signature was changed",
                            ));
                        }
                        // No cosigner has a part in an input of one key: as on a
                        // taproot key path, only the operator's own signature is
                        // another key's.
                        if matches!(c.kind, Kind::P2pkh | Kind::P2wpkh | Kind::P2shP2wpkh)
                            && held_by_key(&k).is_none()
                            && !c.held_final.contains(&item.raw)
                        {
                            return Err(ierr("unexpected-signature", format!("a signature by {pk}, the only key of this input. Nothing shows that this key is the seed's (no fitting derivation record, no fitting --origin-path), and no --unsigned-psbt held this signature, so its nonce was not checked. If the key is the seed's, correct the fingerprint and path in your PSBT, or give --origin-path")));
                        }
                        out.reports
                            .push(self.not_this_seed(c, "ecdsa", "", pk.to_string()));
                    } else {
                        return Err(ierr("unexpected-signature", format!("a signature by {pk}, which is not a verifying CHECKSIG operand of this input")));
                    }
                }
                Who::TrialEcdsa => {
                    let keys = self.ecdsa_operand_keys(c)?;
                    let at = keys
                        .iter()
                        .position(|k| self.ecdsa_verifies(c, &item.raw, k));
                    // CHECKMULTISIG consumes the signatures in key order.
                    if let (Some(j), true) = (at, multisig_stack) {
                        if last_ms.is_some_and(|l| j <= l) {
                            return Err(ierr(
                                "unexpected-witness-data",
                                format!("input {}: CHECKMULTISIG signatures out of key order", c.i),
                            ));
                        }
                        last_ms = Some(j);
                    }
                    let hit = at.map(|j| keys[j]);
                    match hit {
                        Some(pk) => {
                            if let Some(cand) = self.cand_by_pk(c, &pk) {
                                let (r, open) =
                                    self.check_ecdsa_seed(c, &cand, &item.raw, &mut out.notes)?;
                                signed_ecdsa.insert(pk);
                                out.reports.push(r);
                                if let Some(o) = open {
                                    out.open.push((out.reports.len() - 1, o));
                                }
                            } else {
                                out.reports.push(self.not_this_seed(
                                    c,
                                    "ecdsa",
                                    "",
                                    pk.to_string(),
                                ));
                            }
                        }
                        None => {
                            let mut r = self.base_report(c, "ecdsa", "");
                            r.verdict = "invalid-signature".into();
                            r.reason = Some("verifies against no key of the script".into());
                            out.reports.push(r);
                        }
                    }
                }
                Who::TapKey => {
                    if c.kind != Kind::P2tr {
                        return Err(ierr(
                            "unexpected-signature",
                            "a taproot signature on a non-taproot input",
                        ));
                    }
                    let q =
                        c.q.ok_or_else(|| ierr("binding", "P2TR program is not a key"))?;
                    let seed = internal_seed.clone().filter(|cand| {
                        let (x, _) = cand.pk.inner.x_only_public_key();
                        x.tap_tweak(&self.secp, c.view.tap_merkle_root)
                            .0
                            .to_x_only_public_key()
                            == q
                    });
                    if let Some(cand) = seed {
                        let r = self.check_tap_seed(c, &cand, &item.raw, None, report)?;
                        key_path_sig = true;
                        out.reports.push(r);
                    } else if internal_seed.is_some() {
                        return Err(if c.view.tap_merkle_root.is_none() {
                            ierr("merkle-root-missing", "the no-script tweak of the seed internal key does not reproduce the spk; give tap_merkle_root")
                        } else {
                            ierr(
                                "binding",
                                "tap_tweak(internal key, merkle root) is not the output key",
                            )
                        });
                    } else if self.tap_verifies(c, &item.raw, &q, None) {
                        // Q is no CHECKSIG operand (§4.2): a verifying key-path
                        // signature by a key the seed does not derive is only the
                        // operator's own, held byte for byte.
                        let held_kp = held_by_key(&[0x13]);
                        if held_kp.as_deref() == Some(&item.raw[..])
                            || c.held_final.contains(&item.raw)
                        {
                            out.reports.push(self.not_this_seed(
                                c,
                                "schnorr",
                                "key path",
                                q.to_string(),
                            ));
                        } else if held_kp.is_some() {
                            return Err(ierr(
                                "device-altered-psbt",
                                "the held key-path signature was changed",
                            ));
                        } else {
                            return Err(ierr("unexpected-signature", "a key-path signature by an output key not known to be the seed's (no derivation record or --origin-path for its internal key) that the operator's PSBT did not hold"));
                        }
                    } else {
                        return Err(ierr("unexpected-signature", "a key-path signature that does not verify, on an input whose internal key is not the seed's"));
                    }
                }
                Who::TapScript(x, lh) => {
                    let Some(leaf) = c.leaves.get(lh) else {
                        return Err(ierr(
                            "unexpected-signature",
                            "a tap_script_sigs leaf hash that is no leaf of this input",
                        ));
                    };
                    let ops = self.leaf_operands(leaf)?;
                    if leaf.ver != LeafVersion::TapScript {
                        return Err(ierr(
                            "leaf-version",
                            "leaf version is not 0xc0 (unsupported)",
                        ));
                    }
                    if let Some(cand) = self.cand_by_x(c, x) {
                        if !ops.contains(x) {
                            return Err(ierr(
                                "binding",
                                format!("seed key {x} is not a CHECKSIG operand of the leaf"),
                            ));
                        }
                        let r = self.check_tap_seed(c, &cand, &item.raw, Some(*lh), report)?;
                        out.reports.push(r);
                        script_sigs.push((out.reports.len() - 1, *x, *lh));
                    } else if ops.contains(x) && self.tap_verifies(c, &item.raw, x, Some(*lh)) {
                        out.reports.push(self.not_this_seed(
                            c,
                            "schnorr",
                            "script path",
                            x.to_string(),
                        ));
                    } else {
                        return Err(ierr("unexpected-signature", format!("a script-path signature by {x}, which is not a verifying CHECKSIG operand of its leaf")));
                    }
                }
                Who::TrialTap(lh, slot) => {
                    let leaf = c.leaves.get(lh).expect("stack leaf registered");
                    let ops = self.leaf_operands(leaf)?;
                    let hit = ops
                        .iter()
                        .find(|x| self.tap_verifies(c, &item.raw, x, Some(*lh)))
                        .copied();
                    if slot.is_some() && hit.is_some() && hit != *slot {
                        return Err(ierr(
                            "unexpected-witness-data",
                            format!(
                                "input {}: a signature in the stack slot of another key",
                                c.i
                            ),
                        ));
                    }
                    match hit {
                        Some(x) => {
                            if let Some(cand) = self.cand_by_x(c, &x) {
                                let r =
                                    self.check_tap_seed(c, &cand, &item.raw, Some(*lh), report)?;
                                out.reports.push(r);
                                script_sigs.push((out.reports.len() - 1, x, *lh));
                            } else {
                                out.reports.push(self.not_this_seed(
                                    c,
                                    "schnorr",
                                    "script path",
                                    x.to_string(),
                                ));
                            }
                        }
                        None => {
                            // A seed key with a raw-invalid signature still gets §4.5's verdict.
                            let mut r = self.base_report(c, "schnorr", "script path");
                            r.verdict = "invalid-signature".into();
                            r.reason = Some(if item.raw.len() == 65 && item.raw[64] == 0 {
                                "65-byte signature with sighash byte 0x00 (BIP 341)".into()
                            } else {
                                "verifies against no key of the leaf".into()
                            });
                            out.reports.push(r);
                        }
                    }
                }
            }
        }

        // Signing set (§4.2).
        if c.kind == Kind::P2tr {
            if let Some(ic) = internal_seed.clone() {
                let _ = ic;
                if !key_path_sig && !script_sigs.is_empty() {
                    for (idx, _, _) in &script_sigs {
                        let r = &mut out.reports[*idx];
                        if r.verdict != "invalid-signature" {
                            r.verdict = "mismatch".into();
                            r.reason = Some("path-not-requested".into());
                        }
                    }
                } else if !key_path_sig {
                    let mut r = self.base_report(c, "schnorr", "key path");
                    r.origin_path = Some(path_str(&ic.path));
                    r.pubkey = c.q.map(|q| q.to_string());
                    r.verdict = "unsigned".into();
                    out.reports.push(r);
                } else if !script_sigs.is_empty() {
                    let mut expected: BTreeSet<(XOnlyPublicKey, TapLeafHash)> = BTreeSet::new();
                    for (lh, leaf) in &c.leaves {
                        for x in self.leaf_operands(leaf)? {
                            if self.cand_by_x(c, &x).is_some() {
                                expected.insert((x, *lh));
                            }
                        }
                    }
                    let got: BTreeSet<(XOnlyPublicKey, TapLeafHash)> =
                        script_sigs.iter().map(|(_, x, l)| (*x, *l)).collect();
                    if got != expected {
                        out.notes.push("partial-leaf-set");
                    }
                }
            } else {
                let got: BTreeSet<(XOnlyPublicKey, TapLeafHash)> =
                    script_sigs.iter().map(|(_, x, l)| (*x, *l)).collect();
                for (lh, leaf) in &c.leaves {
                    for x in self.leaf_operands(leaf)? {
                        if let Some(cand) = self.cand_by_x(c, &x) {
                            if !got.contains(&(x, *lh)) {
                                let mut r = self.base_report(c, "schnorr", "script path");
                                r.origin_path = Some(path_str(&cand.path));
                                r.pubkey = Some(x.to_string());
                                r.verdict = "unsigned".into();
                                out.reports.push(r);
                            }
                        }
                    }
                }
            }
        } else {
            for cand in &c.cands {
                if self.is_ecdsa_operand(c, &cand.pk) && !signed_ecdsa.contains(&cand.pk) {
                    let mut r = self.base_report(c, "ecdsa", "");
                    r.origin_path = Some(path_str(&cand.path));
                    r.pubkey = Some(cand.pk.to_string());
                    r.verdict = "unsigned".into();
                    out.reports.push(r);
                }
            }
        }
        Ok(out)
    }

    fn device_raw(&self, i: usize) -> Option<&raw::RawMap> {
        self.cfg.device.as_ref().map(|d| &d.raw.inputs[i])
    }

    /// Parse a scriptSig + witness (§4.1, §4.2): signature items, the stack's
    /// elements, the spent leaf (script path), and whether it is a key spend.
    #[allow(clippy::type_complexity)]
    fn parse_stack(
        &self,
        c: &mut Ctx,
        script_sig: &Script,
        witness: &Witness,
    ) -> Result<(Vec<SigItem>, Vec<Vec<u8>>, Option<TapLeafHash>, bool), InputError> {
        let ci = c.i;
        let bad = |m: &str| ierr("unexpected-witness-data", format!("input {ci}: {m}"));
        let ss = pushes(script_sig)
            .ok_or_else(|| bad("scriptSig is not push-only with minimal pushes"))?;
        let w: Vec<Vec<u8>> = witness.to_vec();
        let mut items = Vec::new();
        if ss.is_empty() && w.is_empty() {
            return Ok((items, vec![], None, false));
        }
        let named_pair =
            |sig: &[u8], pk: &[u8], items: &mut Vec<SigItem>| -> Result<(), InputError> {
                let pk =
                    PublicKey::from_slice(pk).map_err(|_| bad("pubkey element is not a key"))?;
                if !pk.compressed {
                    return Err(ierr(
                        "uncompressed-key",
                        "an uncompressed key is out of scope",
                    ));
                }
                if parse_ecdsa(sig).is_none() {
                    return Err(bad("signature element is not DER plus a sighash byte"));
                }
                items.push(SigItem {
                    raw: sig.to_vec(),
                    who: Who::Ecdsa(pk),
                });
                Ok(())
            };
        // ECDSA script stack: a valid satisfaction of `m … n CHECKMULTISIG`
        // (the empty dummy, then exactly m distinct signatures in key order)
        // or of `<key> CHECKSIG` (one signature). For any other shape the
        // satisfaction is not checked: its signatures are still judged (a
        // signature followed by the key of a `pkh` fragment is named by it),
        // its other elements are not, and it returns `true` (4).
        let script_stack = |elems: &[Vec<u8>],
                            script: &Script,
                            items: &mut Vec<SigItem>|
         -> Result<bool, InputError> {
            let sigs: &[Vec<u8>] = if let Some(m) = multisig_m(script) {
                if elems.first().is_none_or(|e| !e.is_empty()) {
                    return Err(bad("CHECKMULTISIG stack without its empty dummy element"));
                }
                if elems.len() != m + 1 {
                    return Err(bad(&format!(
                        "CHECKMULTISIG stack with {} signature element(s) where the script takes exactly {m}",
                        elems.len() - 1
                    )));
                }
                &elems[1..]
            } else if single_key(script, false) {
                if elems.len() != 1 {
                    return Err(bad(
                        "a single-key script stack must be exactly one signature",
                    ));
                }
                elems
            } else {
                let hashes = pkh_hashes(script);
                for (n, e) in elems.iter().enumerate() {
                    if e.is_empty() || parse_ecdsa(e).is_none() {
                        continue;
                    }
                    if elems[..n].contains(e) {
                        return Err(bad("the same signature twice in one stack"));
                    }
                    let named = elems.get(n + 1).and_then(|k| {
                        let pk = PublicKey::from_slice(k).ok().filter(|p| p.compressed)?;
                        hashes
                            .contains(&pk.pubkey_hash().as_byte_array().to_vec())
                            .then_some(pk)
                    });
                    items.push(SigItem {
                        raw: e.clone(),
                        who: named.map_or(Who::TrialEcdsa, Who::Ecdsa),
                    });
                }
                return Ok(true);
            };
            for (n, e) in sigs.iter().enumerate() {
                if e.is_empty() {
                    return Err(bad("an empty element that is not the CHECKMULTISIG dummy"));
                }
                if parse_ecdsa(e).is_none() {
                    return Err(bad("a non-signature element in the script stack"));
                }
                if sigs[..n].contains(e) {
                    return Err(bad("the same signature twice in one stack"));
                }
                items.push(SigItem {
                    raw: e.clone(),
                    who: Who::TrialEcdsa,
                });
            }
            Ok(false)
        };
        let check_script =
            |have: &Option<ScriptBuf>, got: &[u8], what: &str| -> Result<ScriptBuf, InputError> {
                let s = ScriptBuf::from_bytes(got.to_vec());
                if have.as_ref().is_some_and(|h| *h != s) {
                    return Err(ierr(
                        "binding",
                        format!("input {}: the stack's {what} differs from the PSBT's", c.i),
                    ));
                }
                Ok(s)
            };
        match c.kind {
            Kind::P2pkh => {
                if !w.is_empty() || ss.len() != 2 {
                    return Err(bad(
                        "P2PKH spend must be scriptSig [sig, pubkey] and no witness",
                    ));
                }
                named_pair(&ss[0], &ss[1], &mut items)?;
            }
            Kind::P2wpkh | Kind::P2shP2wpkh => {
                if c.kind == Kind::P2wpkh && !ss.is_empty() {
                    return Err(bad("native segwit spend with a non-empty scriptSig"));
                }
                if c.kind == Kind::P2shP2wpkh
                    && (ss.len() != 1
                        || Some(&ss[0][..]) != c.redeem.as_ref().map(|r| r.as_bytes()))
                {
                    return Err(bad(
                        "P2SH-P2WPKH scriptSig must be exactly the redeem script",
                    ));
                }
                if w.len() != 2 {
                    return Err(bad("P2WPKH witness must be [sig, pubkey]"));
                }
                named_pair(&w[0], &w[1], &mut items)?;
            }
            Kind::P2sh => {
                if !w.is_empty() || ss.is_empty() {
                    return Err(bad(
                        "bare P2SH spend must be a scriptSig ending in the redeem script",
                    ));
                }
                let r = check_script(&c.redeem, ss.last().expect("non-empty"), "redeem script")?;
                c.unchecked_shape = script_stack(&ss[..ss.len() - 1], &r, &mut items)?;
            }
            Kind::P2wsh | Kind::P2shP2wsh => {
                if c.kind == Kind::P2wsh && !ss.is_empty() {
                    return Err(bad("native segwit spend with a non-empty scriptSig"));
                }
                if c.kind == Kind::P2shP2wsh
                    && (ss.len() != 1
                        || Some(&ss[0][..]) != c.redeem.as_ref().map(|r| r.as_bytes()))
                {
                    return Err(bad(
                        "P2SH-P2WSH scriptSig must be exactly the redeem script",
                    ));
                }
                if w.is_empty() {
                    return Err(bad("P2WSH witness is empty"));
                }
                let s = check_script(&c.ws, w.last().expect("non-empty"), "witness script")?;
                c.unchecked_shape = script_stack(&w[..w.len() - 1], &s, &mut items)?;
            }
            Kind::P2tr => {
                if !ss.is_empty() {
                    return Err(bad("taproot spend with a non-empty scriptSig"));
                }
                if w.len() >= 2 && w.last().is_some_and(|e| e.first() == Some(&0x50)) {
                    return Err(bad("an annex the operator's PSBT did not carry"));
                }
                if w.len() == 1 {
                    if !schnorr_shaped(&w[0]) {
                        return Err(bad("key-path witness element is not a Schnorr signature"));
                    }
                    items.push(SigItem {
                        raw: w[0].clone(),
                        who: Who::TapKey,
                    });
                    return Ok((items, w, None, true));
                }
                let cb = ControlBlock::decode(w.last().expect("2+"))
                    .map_err(|_| bad("last witness element is not a control block"))?;
                let script = ScriptBuf::from_bytes(w[w.len() - 2].clone());
                if cb.leaf_version != LeafVersion::TapScript {
                    return Err(ierr(
                        "leaf-version",
                        "leaf version is not 0xc0 (unsupported)",
                    ));
                }
                let q =
                    c.q.ok_or_else(|| ierr("binding", "P2TR program is not a key"))?;
                if !cb.verify_taproot_commitment(&self.secp, q, &script) {
                    return Err(ierr(
                        "binding",
                        "the control block does not commit to the output key",
                    ));
                }
                let lh = TapLeafHash::from_script(&script, cb.leaf_version);
                c.leaves.entry(lh).or_insert(Leaf {
                    script: script.clone(),
                    ver: cb.leaf_version,
                });
                let elems = &w[..w.len() - 2];
                // A leaf shape whose satisfaction the verb does not check: its
                // signatures are judged by trial, its other elements are not (4).
                let Some((keys, m)) = tap_leaf_shape(&script) else {
                    for (n, e) in elems.iter().enumerate() {
                        if !schnorr_shaped(e) {
                            continue;
                        }
                        if elems[..n].contains(e) {
                            return Err(bad("the same signature twice in one stack"));
                        }
                        items.push(SigItem {
                            raw: e.clone(),
                            who: Who::TrialTap(lh, None),
                        });
                    }
                    c.unchecked_shape = true;
                    return Ok((items, w, Some(lh), false));
                };
                // A valid satisfaction (BIP 342): one element per CHECKSIG*
                // operand, the last key's first; empty only where that key did
                // not sign, and exactly the threshold signed.
                if elems.len() != keys.len() {
                    return Err(bad(&format!(
                        "tapscript stack with {} element(s) for a leaf of {} key(s)",
                        elems.len(),
                        keys.len()
                    )));
                }
                let signed = elems.iter().filter(|e| !e.is_empty()).count();
                if signed != m {
                    return Err(bad(&format!(
                        "tapscript stack with {signed} signature(s) for a threshold of {m}"
                    )));
                }
                for (j, e) in elems.iter().enumerate() {
                    if e.is_empty() {
                        continue;
                    }
                    if !schnorr_shaped(e) {
                        return Err(bad("a non-signature element in the tapscript stack"));
                    }
                    items.push(SigItem {
                        raw: e.clone(),
                        who: Who::TrialTap(lh, Some(keys[keys.len() - 1 - j])),
                    });
                }
                return Ok((items, w, Some(lh), false));
            }
        }
        let mut elems = ss;
        elems.extend(w);
        Ok((items, elems, None, false))
    }
}

// ---------------------------------------------------------------------------
// The run
// ---------------------------------------------------------------------------

/// Whole-run failure (§6: the error only, no report).
pub type RunError = String;

/// Run the check. `Err` is a whole-run failure (exit 2, the error only).
pub fn run(cfg: &Config) -> Result<Report, RunError> {
    let secp = Secp256k1::new();
    let fp = cfg.master.fingerprint(&secp);
    let eng = Engine { secp, cfg, fp };
    let mut report = Report {
        variant_requested: cfg.variant.name(),
        fingerprint: fp.to_string(),
        ..Default::default()
    };

    // The expectation source.
    let exp: &Loaded = cfg
        .operator
        .as_ref()
        .or(cfg.device.as_ref())
        .ok_or("no PSBT given")?;
    let tx = &exp.psbt.unsigned_tx;
    if let (Some(op), Some(dev)) = (&cfg.operator, &cfg.device) {
        if op.psbt.unsigned_tx != dev.psbt.unsigned_tx {
            return Err("the device's PSBT has a different unsigned transaction from --unsigned-psbt (device-altered-psbt)".into());
        }
    }
    if let Some(stx) = &cfg.signed_tx {
        if stx.compute_ntxid() != tx.compute_ntxid() {
            return Err(
                "--signed-tx is not the transaction of --unsigned-psbt (its ntxid differs)".into(),
            );
        }
    }
    for i in &cfg.inputs {
        if *i >= tx.input.len() {
            return Err(format!(
                "--input {i} is out of range: the PSBT has {} input(s)",
                tx.input.len()
            ));
        }
    }

    let (views, finalized, mut input_errors) = match (&cfg.operator, &cfg.device) {
        (Some(op), Some(dev)) => {
            let c = eng.compare(op, dev, &mut report);
            (c.views, c.finalized, c.input_errors)
        }
        _ => (
            exp.psbt.inputs.clone(),
            vec![false; tx.input.len()],
            BTreeMap::new(),
        ),
    };
    if cfg.operator.is_none() {
        report.notes.insert("expectations-from-device");
    }

    // Prevouts of every input.
    let prevouts: Vec<Option<TxOut>> = (0..tx.input.len())
        .map(|i| {
            spk_of(&views[i], &tx.input[i].previous_output)
                .ok()
                .flatten()
        })
        .collect();

    let scope: Vec<usize> = if cfg.inputs.is_empty() {
        (0..tx.input.len()).collect()
    } else {
        let s: BTreeSet<usize> = cfg.inputs.iter().copied().collect();
        s.into_iter().collect()
    };

    let mut open_all: Vec<EcdsaOpen> = Vec::new();
    // §4.0's held-signature rule covers every input, `--input` or not: an input
    // outside the scope contributes only that rule's error or note.
    if cfg.operator.is_some() {
        let outside: Vec<usize> = (0..tx.input.len())
            .filter(|i| !scope.contains(i) && !input_errors.contains_key(i))
            .collect();
        for i in outside {
            let mut scratch = Report::default();
            match eng.one_input(i, tx, &views, &prevouts, finalized[i], &mut scratch) {
                Ok(o) => {
                    if o.notes.contains(&"cosigner-signature-omitted") {
                        report.notes.insert("cosigner-signature-omitted");
                    }
                }
                Err(e) if e.kind == "device-altered-psbt" => {
                    input_errors.insert(i, e);
                }
                Err(_) => {
                    if let Some(e) = eng.held_present(i) {
                        input_errors.insert(i, e);
                    }
                }
            }
        }
    }
    for i in scope {
        if let Some(e) = input_errors.remove(&i) {
            report.errors.push(ErrorEntry {
                input: Some(i),
                output: None,
                error: e.kind.into(),
                message: e.message,
            });
            continue;
        }
        match eng.one_input(i, tx, &views, &prevouts, finalized[i], &mut report) {
            Ok(o) => {
                let base = report.signatures.len();
                for (idx, mut open) in o.open {
                    open.idx = base + idx;
                    open_all.push(open);
                }
                report.signatures.extend(o.reports);
                for n in o.notes {
                    report.notes.insert(n);
                }
            }
            Err(e) => {
                if e.kind == "internal" {
                    return Err(format!("internal: {}", e.message));
                }
                report.errors.push(ErrorEntry {
                    input: Some(i),
                    output: None,
                    error: e.kind.into(),
                    message: e.message,
                });
            }
        }
    }
    // Errors on inputs outside the scope still count (§4.0 compares every map).
    for (i, e) in input_errors {
        report.errors.push(ErrorEntry {
            input: Some(i),
            output: None,
            error: e.kind.into(),
            message: e.message,
        });
    }

    eng.resolve_variant(&mut report, open_all)?;
    finish(&mut report);
    Ok(report)
}

impl Engine<'_> {
    /// The held-signature rule without the input's analysis (for an input the
    /// analysis cannot reach): each signature the operator's PSBT held is in
    /// the device's copy unchanged, or among the elements of its final stack.
    fn held_present(&self, i: usize) -> Option<InputError> {
        let op = self.cfg.operator.as_ref()?;
        let mut elems: Vec<Vec<u8>> = Vec::new();
        let mut partial: Option<&raw::RawMap> = None;
        if let Some(stx) = &self.cfg.signed_tx {
            elems = pushes(&stx.input[i].script_sig).unwrap_or_default();
            elems.extend(stx.input[i].witness.to_vec());
        } else if let Some(dev) = &self.cfg.device {
            let din = &dev.psbt.inputs[i];
            if let Some(ss) = &din.final_script_sig {
                elems = pushes(ss).unwrap_or_default();
            }
            if let Some(w) = &din.final_script_witness {
                elems.extend(w.to_vec());
            }
            partial = Some(&dev.raw.inputs[i]);
        }
        for (k, v) in &op.raw.inputs[i] {
            if !matches!(raw::key_type(k), 0x02 | 0x13 | 0x14) {
                continue;
            }
            if partial.is_some_and(|m| m.get(k) == Some(v)) || elems.contains(v) {
                continue;
            }
            return Some(ierr(
                "device-altered-psbt",
                format!("input {i}: a cosigner signature the operator's PSBT held is not in the device's copy"),
            ));
        }
        None
    }

    fn one_input(
        &self,
        i: usize,
        tx: &Transaction,
        views: &[Input],
        prevouts: &[Option<TxOut>],
        finalized: bool,
        report: &mut Report,
    ) -> Result<InputOutcome, InputError> {
        let view = &views[i];
        let outpoint = tx.input[i].previous_output;
        let utxo = spk_of(view, &outpoint)?.ok_or_else(|| {
            ierr(
                "missing-prevout",
                format!("input {i} has no witness_utxo or non_witness_utxo"),
            )
        })?;
        let spk = utxo.script_pubkey.clone();

        // The signature source.
        let src = if let Some(stx) = &self.cfg.signed_tx {
            Source::Stack {
                script_sig: stx.input[i].script_sig.clone(),
                witness: stx.input[i].witness.clone(),
            }
        } else {
            let dev = self.cfg.device.as_ref().expect("psbt mode");
            let din = &dev.psbt.inputs[i];
            if din.final_script_sig.is_some() || din.final_script_witness.is_some() {
                Source::Stack {
                    script_sig: din.final_script_sig.clone().unwrap_or_default(),
                    witness: din.final_script_witness.clone().unwrap_or_default(),
                }
            } else {
                Source::Partial(dev.raw.inputs[i].clone())
            }
        };
        let finalized_psbt = self.cfg.signed_tx.is_none() && matches!(src, Source::Stack { .. });
        let _ = finalized;

        // Final data the operator's PSBT already held is fixed (§4.0). In PSBT
        // mode `compare` checks the pairs; a signed transaction must carry it
        // byte for byte.
        let op_in = self.cfg.operator.as_ref().map(|op| &op.psbt.inputs[i]);
        let op_final = op_in
            .filter(|o| o.final_script_sig.is_some() || o.final_script_witness.is_some())
            .map(|o| {
                (
                    o.final_script_sig.clone().unwrap_or_default(),
                    o.final_script_witness.clone().unwrap_or_default(),
                )
            });
        if let (Some((fss, fw)), Some(stx)) = (&op_final, &self.cfg.signed_tx) {
            if stx.input[i].script_sig != *fss || stx.input[i].witness != *fw {
                return Err(ierr(
                    "device-altered-psbt",
                    format!("input {i}: the transaction's scriptSig or witness differs from the final data the operator's PSBT held"),
                ));
            }
        }
        let held_final: Vec<Vec<u8>> = match &op_final {
            Some((fss, fw)) => {
                let mut v = pushes(fss).unwrap_or_default();
                v.extend(fw.to_vec());
                v
            }
            None => vec![],
        };

        // Script type and scripts (PSBT first; a hash-fixed script from the stack otherwise).
        let (ss_pushes, wit): (Vec<Vec<u8>>, Vec<Vec<u8>>) = match &src {
            Source::Stack {
                script_sig,
                witness,
            } => (pushes(script_sig).unwrap_or_default(), witness.to_vec()),
            _ => (vec![], vec![]),
        };
        let mut redeem = view.redeem_script.clone();
        let mut ws = view.witness_script.clone();
        let kind = if spk.is_p2pkh() {
            Kind::P2pkh
        } else if spk.is_p2wpkh() {
            Kind::P2wpkh
        } else if spk.is_p2wsh() {
            if ws.is_none() {
                ws = wit.last().map(|b| ScriptBuf::from_bytes(b.clone()));
            }
            let w = ws
                .clone()
                .ok_or_else(|| ierr("binding", "P2WSH input with no witness script"))?;
            if !ws_commits(&spk, None, &w) {
                return Err(ierr(
                    "binding",
                    "witness script does not hash to the P2WSH program",
                ));
            }
            Kind::P2wsh
        } else if spk.is_p2tr() {
            Kind::P2tr
        } else if spk.is_p2sh() {
            if redeem.is_none() {
                redeem = ss_pushes.last().map(|b| ScriptBuf::from_bytes(b.clone()));
            }
            let r = redeem
                .clone()
                .ok_or_else(|| ierr("binding", "P2SH input with no redeem script"))?;
            if !redeem_commits(&spk, &r) {
                return Err(ierr(
                    "binding",
                    "redeem script does not hash to the P2SH spk",
                ));
            }
            if r.is_p2wpkh() {
                Kind::P2shP2wpkh
            } else if r.is_p2wsh() {
                if ws.is_none() {
                    ws = wit.last().map(|b| ScriptBuf::from_bytes(b.clone()));
                }
                let w = ws
                    .clone()
                    .ok_or_else(|| ierr("binding", "P2SH-P2WSH input with no witness script"))?;
                if !ws_commits(&spk, Some(&r), &w) {
                    return Err(ierr(
                        "binding",
                        "witness script does not commit to the P2SH-P2WSH spk",
                    ));
                }
                Kind::P2shP2wsh
            } else {
                Kind::P2sh
            }
        } else {
            return Err(ierr("binding", "unsupported scriptPubKey type"));
        };
        // §4.3: a legacy prevout is bound through non_witness_utxo (its amount
        // and spk are not committed to by a legacy sighash).
        if matches!(kind, Kind::P2pkh | Kind::P2sh) && view.non_witness_utxo.is_none() {
            return Err(ierr(
                "binding",
                format!("input {i} is legacy and has no non_witness_utxo to bind its prevout"),
            ));
        }
        // OP_CODESEPARATOR anywhere in the executed script is unsupported.
        for s in [&redeem, &ws].into_iter().flatten() {
            if matches!(kind, Kind::P2sh | Kind::P2wsh | Kind::P2shP2wsh) {
                operands(s, false)?;
            }
        }
        let q = output_key(&spk);
        if kind == Kind::P2tr && q.is_none() {
            return Err(ierr(
                "binding",
                format!("input {i}: the P2TR program is not a valid x-only key"),
            ));
        }
        let mut leaves: BTreeMap<TapLeafHash, Leaf> = BTreeMap::new();
        if kind == Kind::P2tr {
            for (cb, (s, ver)) in &view.tap_scripts {
                if *ver != LeafVersion::TapScript {
                    return Err(ierr(
                        "leaf-version",
                        "a leaf with version other than 0xc0 (unsupported)",
                    ));
                }
                if !cb.verify_taproot_commitment(
                    &self.secp,
                    q.ok_or_else(|| ierr("binding", "P2TR program is not a key"))?,
                    s,
                ) {
                    return Err(ierr(
                        "binding",
                        "a tap_scripts control block does not commit to the output key",
                    ));
                }
                operands(s, true)?;
                leaves.insert(
                    TapLeafHash::from_script(s, *ver),
                    Leaf {
                        script: s.clone(),
                        ver: *ver,
                    },
                );
            }
        }

        // Candidate seed keys (§4.2).
        let mut cands: Vec<Cand> = Vec::new();
        let mut any_record = false;
        if kind == Kind::P2tr {
            for (x, (_, (fp, path))) in &view.tap_key_origins {
                any_record = true;
                if *fp == self.fp {
                    let sk = self.derive(path)?;
                    let pk = self.pk(&sk);
                    if pk.inner.x_only_public_key().0 != *x {
                        return Err(ierr(
                            "derivation-mismatch",
                            format!(
                                "input {i}: the seed record at {} derives to another key",
                                path_str(path)
                            ),
                        ));
                    }
                    cands.push(Cand {
                        sk,
                        pk,
                        path: path.clone(),
                    });
                }
            }
        } else {
            for (k, (fp, path)) in &view.bip32_derivation {
                any_record = true;
                if *fp == self.fp {
                    let sk = self.derive(path)?;
                    let pk = self.pk(&sk);
                    if pk.inner != *k {
                        return Err(ierr(
                            "derivation-mismatch",
                            format!(
                                "input {i}: the seed record at {} derives to another key",
                                path_str(path)
                            ),
                        ));
                    }
                    cands.push(Cand {
                        sk,
                        pk,
                        path: path.clone(),
                    });
                }
            }
        }
        let mut any_origin = false;
        for o in &self.cfg.origin_paths {
            if o.input.is_some_and(|x| x != i) {
                continue;
            }
            any_origin = true;
            let sk = self.derive(&o.path)?;
            let pk = self.pk(&sk);
            let x = pk.inner.x_only_public_key().0;
            // A record for this key must agree with the path.
            let rec = if kind == Kind::P2tr {
                view.tap_key_origins.get(&x).map(|(_, ks)| ks.clone())
            } else {
                view.bip32_derivation.get(&pk.inner).cloned()
            };
            if let Some((fp, path)) = rec {
                if fp != self.fp || path != o.path {
                    return Err(ierr("origin-path-disagrees", format!(
                        "input {i}: --origin-path {} disagrees with the PSBT's record for that key ({} {})",
                        path_str(&o.path), fp, path_str(&path)
                    )));
                }
                continue;
            }
            if !cands.iter().any(|c| c.pk == pk) {
                cands.push(Cand {
                    sk,
                    pk,
                    path: o.path.clone(),
                });
            }
        }
        if !any_record && !any_origin {
            return Err(ierr("no-key-info", format!(
                "input {i} has no derivation record and no --origin-path; give --signed-tx with your --unsigned-psbt (which keeps the records), or --origin-path"
            )));
        }

        let requested = match &self.cfg.operator {
            Some(op) => op.psbt.inputs[i].sighash_type.map(|s| s.to_u32()),
            None => None,
        }
        .unwrap_or(if kind == Kind::P2tr { 0 } else { 1 });

        let held: raw::RawMap = match &self.cfg.operator {
            Some(op) => op.raw.inputs[i]
                .iter()
                .filter(|(k, _)| matches!(raw::key_type(k), 0x02 | 0x13 | 0x14))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            None => raw::RawMap::new(),
        };

        let mut c = Ctx {
            i,
            tx,
            view,
            prevouts,
            spk,
            amount: utxo.value,
            kind,
            redeem,
            ws,
            q,
            leaves,
            cands,
            requested,
            held,
            held_final,
            unchecked_shape: false,
        };
        // Seed keys must be able to spend the prevout (§4.3) — checked per signature.
        self.input(&mut c, src, finalized_psbt, report)
    }

    /// §4.4 variant and §4.5 step 5 for ECDSA.
    fn resolve_variant(&self, report: &mut Report, open: Vec<EcdsaOpen>) -> Result<(), String> {
        let pinned = match self.cfg.variant {
            Variant::Rfc6979 => Some(false),
            Variant::Rfc6979LowR => Some(true),
            _ => None,
        };
        // Votes: deciding signatures that have not already failed.
        let mut votes: Vec<bool> = Vec::new();
        let mut deciding = 0;
        for o in &open {
            if !o.deciding || o.high_s {
                continue;
            }
            deciding += 1;
            if o.raw == o.exp0.serialize_compact() {
                votes.push(false);
            } else if o.raw == o.lowr.serialize_compact() {
                votes.push(true);
            }
        }
        report.variant_deciding = deciding;
        let inconsistent =
            pinned.is_none() && votes.iter().any(|v| *v) && votes.iter().any(|v| !*v);
        let run_low_r = match pinned {
            Some(p) => p,
            None => votes.first().copied().unwrap_or(false),
        };
        if pinned.is_none() && !open.is_empty() {
            if inconsistent {
                report.variant_line =
                    Some("variant: inconsistent (deciding signatures disagree)".into());
            } else if votes.is_empty() {
                report.variant_inferred = Some("rfc6979".into());
                report.variant_line =
                    Some("variant: rfc6979 (low-R not distinguishable in this run)".into());
            } else {
                let v = if run_low_r {
                    "rfc6979-low-r"
                } else {
                    "rfc6979"
                };
                report.variant_inferred = Some(v.into());
                report.variant_line = Some(format!(
                    "variant: {v} (inferred from {} deciding signature{}); pin --variant {v} on later runs",
                    votes.len(),
                    if votes.len() == 1 { "" } else { "s" }
                ));
            }
        } else if let Some(p) = pinned {
            report.variant_line = Some(format!(
                "variant: {} (pinned)",
                if p { "rfc6979-low-r" } else { "rfc6979" }
            ));
        }
        for o in open {
            let (exp, c) = if run_low_r {
                (o.lowr, o.lowr_c)
            } else {
                (o.exp0, 0)
            };
            let other = if run_low_r { o.exp0 } else { o.lowr };
            let r = &mut report.signatures[o.idx];
            r.expected_nonce = Some(hex32(&exp.serialize_compact()[..32]));
            r.variant = Some(
                if run_low_r {
                    "rfc6979-low-r"
                } else {
                    "rfc6979"
                }
                .into(),
            );
            r.grind_counter = Some(c);
            if self.cfg.show_nonce {
                r.expected_k = Some(hex::encode(
                    nonce::ecdsa_k(&exp, &o.msg, &o.sk).map_err(|e| format!("internal: {e}"))?,
                ));
            }
            let raw = o.raw;
            if o.high_s {
                r.verdict = "mismatch".into();
                if o.norm == exp.serialize_compact() || o.norm == other.serialize_compact() {
                    r.reason = Some("high-s".into());
                }
                continue;
            }
            if inconsistent && o.deciding {
                r.verdict = "mismatch".into();
                r.reason = Some("variant-inconsistent".into());
                continue;
            }
            if raw == exp.serialize_compact() {
                r.verdict = "match".into();
                report
                    .seen
                    .insert(if c == 0 { "rfc6979" } else { "rfc6979-low-r" });
                continue;
            }
            r.verdict = "mismatch".into();
            if pinned.is_some() && o.deciding && raw == other.serialize_compact() {
                r.reason = Some("variant-not-pinned".into());
                report.seen.insert(if run_low_r {
                    "rfc6979"
                } else {
                    "rfc6979-low-r"
                });
                continue;
            }
            if let Some(g) = nonce::find_grind_counter(&self.secp, &o.msg, &o.sk, &raw, o.lowr_c) {
                r.reason = Some("grind-not-first".into());
                r.grind_counter = Some(g);
                report.seen.insert("rfc6979-low-r");
                continue;
            }
            let _ = o.observed;
            report.seen.insert("ecdsa-other");
        }
        Ok(())
    }
}

/// The run's exit bits (§6) and the remaining `seen` marks.
fn finish(report: &mut Report) {
    let mut bits = Bits::OK;
    let seed_sigs = report
        .signatures
        .iter()
        .filter(|s| {
            matches!(
                s.verdict.as_str(),
                "match" | "mismatch" | "unverifiable" | "invalid-signature"
            ) && s.origin_path.is_some()
        })
        .count();
    for s in &report.signatures {
        match s.verdict.as_str() {
            "mismatch" => bits |= Bits::NO,
            "invalid-signature" => bits |= Bits::INVALID,
            "unverifiable" | "unsigned" => bits |= Bits::UNVERIFIED,
            _ => {}
        }
        if s.reason.as_deref() == Some("sighash-not-requested") {
            report.seen.insert("sighash");
        }
        if s.verdict == "match" {
            report.seen.insert("scope");
        }
    }
    if !report.errors.is_empty() {
        bits |= Bits::INVALID;
    }
    for n in [
        "expectations-from-device",
        "device-completed-psbt",
        "utxo-from-device",
        "record-from-device",
        "cosigner-signature-omitted",
        "device-finalized-psbt",
        "partial-leaf-set",
        "unsupported-script-shape",
    ] {
        if report.notes.contains(n) {
            bits |= Bits::UNVERIFIED;
        }
    }
    let invalid_any = report
        .signatures
        .iter()
        .any(|s| s.verdict == "invalid-signature");
    if seed_sigs == 0 && !invalid_any {
        // Nothing checked is exactly 2 (Brian Q6, 2026-11-29): no bit 4,
        // since bit 4 says a check ran and could not confirm.
        report.no_seed_signature = true;
        bits = Bits::INVALID;
    }
    if seed_sigs > 0 || invalid_any {
        report.seen.insert("nonce");
    }
    report.bits = bits;
}

/// The eight explanation entries of §6a, in order.
pub const EXPLANATIONS: [(&str, &str); 8] = [
    ("nonce", "Every Bitcoin signature uses a one-time secret number, the nonce. Anyone who knows the nonce of a signature can compute the private key, and a device that chooses its nonces can hide your seed in them: as few as two signatures can carry the whole seed, in transactions that look normal. A deterministic nonce is computed from the key and the transaction alone, so there is nothing left to choose and nothing to hide in."),
    ("rfc6979", "Legacy and segwit v0 inputs sign with ECDSA. RFC 6979 makes the nonce a fixed function of the private key and the transaction hash. Signing the same transaction twice gives the same signature, and this tool can recompute it exactly."),
    ("rfc6979-low-r", "Bitcoin Core and others re-sign with a counter until the signature's r value is small, which saves one byte. It stays deterministic only if the device always grinds and always stops at the first counter that works. This tool checks both, but a single run cannot rule out a device that chooses per run whether to grind: pin --variant on later runs."),
    ("ecdsa-other", "Some devices use a random nonce, or an anti-exfil protocol where your computer adds randomness the device must commit to. Both are legitimate designs, but they are not deterministic, so this tool reports them as a mismatch. Ask the vendor which scheme the device documents."),
    ("bip340-zero-aux", "Taproot inputs sign with Schnorr (BIP 340). Its nonce is computed from the key, the transaction and 32 bytes of auxiliary data. When the device sets that data to zero, the nonce is deterministic and this tool checks it exactly."),
    ("bip340-random-aux", "BIP 340 recommends fresh random auxiliary data, as protection against side-channel and fault attacks. A device that follows it makes a nonce no one outside the device can predict, so this tool reports unverifiable: neither a pass nor a fail."),
    ("sighash", "The device must also sign with the sighash type the PSBT asked for. Any other type changes what the signature authorises and is a free choice that could carry hidden bits, so it is a mismatch."),
    ("scope", "A match covers only the signatures tested here, with this test seed. It cannot show how the device behaves with your real seed or in future, so never treat it as a certificate."),
];
