//! The report — **stated once, three callers, one layout** (§1.1).
//!
//! `encode`, `decode` and `inspect` all print this. They differ only in the
//! stream they print to and, for `encode`, a two-row suffix. **No caller
//! reorders, reformats, or drops a row** — because if `encode` composed its own
//! version, the operator's pre-engraving view and the 2040 recoverer's view
//! would be two implementations of the same thing, free to disagree.
//!
//! Three rules govern every row:
//!
//! 1. **A row is never omitted for being unanswerable — it reads `UNKNOWN`.**
//!    Omission and ignorance look identical on a terminal, and a reader cannot
//!    tell a row that was skipped from one that never existed.
//! 2. **Read and verified are visually distinct, and there are THREE classes:**
//!    read off the plate, fetched from the chain, and *claimed by nobody who
//!    checked* — which is where an unverified fee sits.
//! 3. **`encode` appends, never edits.**

use crate::locktime::{self, Chain, Lock, Locks};
use crate::node::{Node, ParentState, Utxo};
use bitcoin::Transaction;
use std::fmt::Write as _;

/// Where an input's value came from.
///
/// **§10.10 rules THREE columns — verified, claimed, absent — over FIVE
/// sources**, and conflating any two of them is a defect this artifact has
/// already produced. The middle column is the one that matters: *"between them
/// sits operator-asserted **or PSBT-claimed** data, which nothing checked"*.
///
/// > **Collapsing it put an unverified number in the verified column — R6
/// > adversarial I-5.** Air-gapped `mt encode`, which is the constellation's own
/// > posture: a PSBT carries `witness_utxo` for a segwit input claiming 1.0 BTC.
/// > No node, so §6a's comparison does not run. Not legacy, so §8.2d's txid
/// > binding does not apply. **Nothing on any path checks that number**, and it
/// > is the one the operator uses to decide whether to cut at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provenance {
    /// Fetched from the chain (§6a). **Verified.**
    ChainFetched,
    /// Read from a `non_witness_utxo` whose hash reproduced the input's txid
    /// (§8.2d). **Verified** — by proof-of-work-anchored history rather than by
    /// anyone's word, and forging it would need a txid collision.
    TxidBound,
    /// Read from a PSBT's `witness_utxo`, with no node to check it against
    /// (§8.2c). **Claimed.** The wallet that wrote the PSBT said so; nothing
    /// since has agreed.
    PsbtClaimed,
    /// Supplied by the operator with `--input-value` (§8.2c). **Claimed.**
    OperatorAsserted,
    /// Not available at all.
    Unknown,
}

impl Provenance {
    /// Did anything actually check this number?
    ///
    /// The question the middle column exists to answer, asked once so no render
    /// site has to re-derive it — which is how the two classes got collapsed.
    pub fn is_verified(self) -> bool {
        matches!(self, Provenance::ChainFetched | Provenance::TxidBound)
    }

    /// How this value is labelled in the `INPUTS` rows.
    fn label(self) -> &'static str {
        match self {
            Provenance::ChainFetched => "from node",
            Provenance::TxidBound => "TXID-BOUND",
            Provenance::PsbtClaimed => "PSBT-CLAIMED — unverified",
            Provenance::OperatorAsserted => "OPERATOR-ASSERTED",
            Provenance::Unknown => "UNKNOWN",
        }
    }
}

/// Plate liveness. **EIGHT variants over §6a's five ruled states** — `Unknown`,
/// `Indeterminate`, `Unanswered` and `IndexNotSynced` are four renderings of the
/// same fifth state, *"mt cannot tell"*, kept apart because their REASONS differ
/// and the operator's next move differs with them: no node at all, a node that
/// lacks `-txindex`, a node whose call failed, or an index not reported synced.
///
/// The doc said *"five states, not four"* until an independent claim check
/// counted the variants: `Indeterminate` was added in P4 and the comment was
/// not. **A comment that states a count acquires a way to go stale for free.**
///
/// The first state is asked before any input is classified.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// This transaction itself already confirmed. **Asked first**, because
    /// otherwise the success case reports as the theft case: every input of a
    /// confirmed transaction is spent (by itself) and every parent is confirmed,
    /// which is exactly the DEAD condition.
    AlreadyConfirmed,
    /// Every input unspent in the UTXO set.
    Live,
    /// An input was spent and its parent is **confirmed** — someone else took it.
    Dead,
    /// The node knows no confirmed parent for an input: the parent is in the
    /// mempool, or a synced index has no record of it. The plate may still
    /// become live.
    Pending,
    /// No node reachable at all.
    Unknown,
    /// A node answered, but cannot distinguish DEAD from PENDING — `gettxout`
    /// is null and there is no `-txindex` to ask about the parent.
    ///
    /// Reported as its own state rather than folded into DEAD, because
    /// **printing DEAD on evidence that cannot distinguish it from PENDING is
    /// the one error that gets a live engraving thrown away.**
    Indeterminate,
    /// A node was reachable but a call failed or its reply could not be read
    /// (N6 item 3 and 5). Never DEAD. JSON-renders as `Indeterminate`.
    Unanswered,
    /// An input is null and its parent confirmed, but the node has not reported
    /// a synced `-txindex` (N6 item 5a): this transaction may already be mined.
    /// JSON-renders as `Indeterminate`.
    IndexNotSynced,
}

impl Status {
    /// The status string `--json` prints. Not `{:?}`: the two new variants render
    /// as `Indeterminate` (N7) and their Rust names must not leak.
    pub fn json_name(self) -> &'static str {
        match self {
            Self::AlreadyConfirmed => "AlreadyConfirmed",
            Self::Live => "Live",
            Self::Dead => "Dead",
            Self::Pending => "Pending",
            Self::Unknown => "Unknown",
            Self::Indeterminate | Self::Unanswered | Self::IndexNotSynced => "Indeterminate",
        }
    }

    fn render(self) -> &'static str {
        match self {
            Self::AlreadyConfirmed => "SPENT — ALREADY CONFIRMED (this transaction is in a block)",
            Self::Live => {
                "LIVE — every input unspent in the UTXO set (mempool not consulted;\n          \
                 a conflicting spend may already be in flight)"
            }
            Self::Dead => {
                "DEAD — an input was spent by another transaction. The engraving is scrap"
            }
            Self::Pending => {
                "PENDING — this node knows no confirmed parent for an input.\n          \
                 If the node is still syncing, wait and run mt again"
            }
            Self::Unknown if crate::node::is_offline() => "UNKNOWN — --offline: no node was asked",
            Self::Unknown => "UNKNOWN — no node reachable",
            Self::Indeterminate => {
                "UNKNOWN — an input is not in the UTXO set, and without -txindex\n                           this node cannot tell whether its parent confirmed. mt will not\n                           guess DEAD on evidence that cannot distinguish it from PENDING"
            }
            Self::Unanswered => {
                "UNKNOWN — the node did not answer every question: a call failed or\n                           its reply could not be read. mt will not guess DEAD from a missing\n                           answer. Check the node, then run mt again"
            }
            Self::IndexNotSynced => {
                "UNKNOWN — an input is not in the UTXO set, its parent confirmed, and this\n                           node has not reported its -txindex synced: mt cannot tell whether this\n                           transaction is already mined or someone else spent the input. mt will\n                           not guess DEAD. Run mt again once getindexinfo shows the txindex synced\n                           (Bitcoin Core before 0.21 has no getindexinfo: point mt at a newer node)"
            }
        }
    }
}

/// What a legacy payment that looks dead may be, and what a second payment is then.
pub const MAY_BE_THIS_ONE: &str = "It may be this very payment: with a legacy input a transaction \
     can confirm under another txid. Look for its outputs before you pay again, or you pay twice.";

/// A payment that is done, can never be made, or has to wait: said as a warning, for
/// `--quiet` prints no `STATUS` row.
pub fn status_warning(status: Status, tx: &Transaction) -> Option<crate::refusal::Warning> {
    use crate::refusal::Warning;
    match status {
        Status::AlreadyConfirmed => Some(Warning::new(
            "this transaction is already in a block.",
            "The payment is done: there is nothing left to send or to engrave.",
        )),
        Status::Dead => Some(Warning::new(
            "another transaction spent an input of this one, so it can never be sent.",
            if tx.input.iter().any(|i| i.witness.is_empty()) {
                format!("The engraving is scrap. {MAY_BE_THIS_ONE}")
            } else {
                "The engraving is scrap.".to_string()
            },
        )),
        Status::Pending => Some(Warning::new(
            "an input spends a coin that is not in a block yet.",
            "This transaction cannot confirm before the one that makes the coin does. If \
             that one never does, this one is worth nothing. Check that the node is on \
             this transaction's network: one of another network knows none of its coins.",
        )),
        _ => None,
    }
}

/// Everything the report can say.
pub struct Report {
    /// The **txid** — witness-stripped, and *not* the hash of the engraved bytes.
    pub txid: String,
    /// True when signing will change the txid (an unfinalized input that is
    /// not native SegWit): the TX row says so, and JSON `txid_provisional`.
    pub txid_provisional: bool,
    /// Strings in the set, when the caller had strings.
    pub set: Option<(usize, usize)>,
    /// The 20-bit `chunk_set_id` every string in this set carries.
    ///
    /// **Printed, because it is what an operator groups plates BY.** The row
    /// said only how many strings were present, so someone holding two
    /// engravings had nothing on screen to match against their steel — and the
    /// `PREFIX` mt prints at encode time is derived from exactly this id.
    /// The 8 characters after `mt1` that every string in this set shares.
    ///
    /// **The form that is ON THE STEEL.** The row first printed the 20-bit id in
    /// HEX, which is a true fact about the set and appears nowhere an operator
    /// can see — they are holding plates, and what those plates share is the
    /// PREFIX. `encode` already prints exactly this at cutting time, so the two
    /// ends of the tool now name the set the same way.
    pub set_prefix: Option<String>,
    /// Outputs, as (address-or-script, satoshis).
    pub outputs: Vec<(String, u64)>,
    /// The network the addresses above are rendered for, when a node said so.
    ///
    /// `None` means no node was reachable and mainnet was ASSUMED — which the
    /// `OUT` row states, because an address under the wrong HRP is not an
    /// address on any network.
    pub network: Option<bitcoin::Network>,
    /// What the node said about its chain, when one was reachable. Tells the
    /// `OUT` row why `network` is `None` with a node (N8).
    pub chain_reply: Option<crate::node::ChainReply>,
    /// Fee in satoshis, and the weakest provenance of any input.
    pub fee: Option<(u64, Provenance)>,
    /// `nLockTime` and every input's BIP-68 relative lock, and the chain
    /// height if a node answered.
    pub locktime: (Locks, Chain),
    /// Inputs, as (outpoint, value, provenance).
    pub inputs: Vec<(String, Option<u64>, Provenance)>,
    /// Liveness.
    pub status: Status,
    /// [`signed_copy`] of the transaction, or `None` where it is not signed yet: a
    /// PSBT that is not finalized.
    pub signed_copy: Option<String>,
    /// The virtual size, for the fee rate, or `None` where it is not final: a PSBT
    /// that is not finalized, or an input that is empty, gets larger when it is signed.
    pub vsize: Option<usize>,
    /// The script of the output each input spends, where a node named it.
    pub spent_scripts: Vec<Option<bitcoin::ScriptBuf>>,
}

impl Report {
    /// Build the report for a transaction, consulting a node when one is there.
    pub fn build(
        tx: &Transaction,
        txid: &str,
        node: Option<&Node>,
        claimed: &[(u32, u64, Provenance)],
    ) -> Self {
        let mut readings = node.map(crate::node::Readings::new);
        Self::build_with_readings(tx, txid, readings.as_mut(), claimed)
    }

    pub(crate) fn build_with_readings(
        tx: &Transaction,
        txid: &str,
        mut readings: Option<&mut crate::node::Readings<'_>>,
        claimed: &[(u32, u64, Provenance)],
    ) -> Self {
        let node = readings.as_ref().map(|r| r.node);
        // The operator's network, from the node. With none reachable mt falls
        // back to mainnet and SAYS SO in the row — an address rendered under the
        // wrong HRP is not an address anywhere, and silently showing one is
        // worse than admitting the assumption.
        let chain_reply = readings.as_deref_mut().map(crate::node::Readings::chain);
        let chain = match chain_reply {
            Some(crate::node::ChainReply::Known(n)) => Some(n),
            _ => None,
        };
        let network = chain.unwrap_or(bitcoin::Network::Bitcoin);
        // ASKED FIRST: did THIS transaction already confirm? Every other row is
        // a guess about *why* the inputs are gone; this answers it exactly.
        // Whether "not found" is informative at all depends on the index.
        // Read BEFORE the own question (architect I-1).
        let txindex = readings.as_deref_mut().is_some_and(|n| n.has_txindex());
        let own = readings.as_deref_mut().map(|n| n.is_confirmed(txid));
        let already = own == Some(ParentState::Confirmed);
        let own_unanswered = own == Some(ParentState::Unanswered);
        let mut any_unanswered = false;
        let mut any_index_not_synced = false;

        let mut inputs = Vec::new();
        let mut spent_scripts = vec![None; tx.input.len()];
        // None once the known values overflow u64: no total, so no fee figure.
        let mut total_in: Option<u64> = Some(0);
        let mut all_known = true;
        let mut any_dead = false;
        let mut any_pending = false;
        let mut any_unknown = false;
        let mut operator_supplied = false;

        for (idx, i) in tx.input.iter().enumerate() {
            let idx = idx as u32;
            let op = format!("{}:{}", i.previous_output.txid, i.previous_output.vout);
            match readings.as_deref_mut() {
                Some(n) => {
                    let prev = i.previous_output.txid.to_string();
                    let (coin, _) = n.coin(&prev, i.previous_output.vout);
                    spent_scripts[idx as usize] = n.spent_script(&prev, i.previous_output.vout);
                    match coin {
                        Utxo::Unspent(sats) => {
                            total_in = total_in.and_then(|t| t.checked_add(sats));
                            inputs.push((op, Some(sats), Provenance::ChainFetched));
                        }
                        Utxo::Unanswered => {
                            any_unanswered = true;
                            match claimed.iter().find(|(i, _, _)| *i == idx) {
                                Some(&(_, sats, prov)) => {
                                    total_in = total_in.and_then(|t| t.checked_add(sats));
                                    if !prov.is_verified() {
                                        operator_supplied = true;
                                    }
                                    inputs.push((op.clone(), Some(sats), prov));
                                }
                                None => {
                                    all_known = false;
                                    inputs.push((op.clone(), None, Provenance::Unknown));
                                }
                            }
                        }
                        Utxo::Null => {
                            // FALL BACK, do not terminate. `include_mempool` is
                            // false by ruling, so `Null` is the EXPECTED answer
                            // for an unconfirmed parent -- it is a lookup that
                            // did not find the outpoint, NOT evidence that the
                            // value is unknown. Discarding a txid-bound record
                            // here made reaching a node STRICTLY WORSE than
                            // being offline: the same PSBT showed its fee with
                            // no node and UNKNOWN with one.
                            //
                            // §1.1's row table makes FEE present "when a node is
                            // reachable OR the input was a PSBT carrying
                            // values"; that OR was implemented as an either/or.
                            match claimed.iter().find(|(i, _, _)| *i == idx) {
                                Some(&(_, sats, prov)) => {
                                    total_in = total_in.and_then(|t| t.checked_add(sats));
                                    if !prov.is_verified() {
                                        operator_supplied = true;
                                    }
                                    inputs.push((op.clone(), Some(sats), prov));
                                }
                                None => {
                                    all_known = false;
                                    inputs.push((op.clone(), None, Provenance::Unknown));
                                }
                            }

                            // DEAD requires the parent to be CONFIRMED, not merely
                            // found: getrawtransaction finds a mempool transaction
                            // too, and only confirmation means someone else took it.
                            match n.is_confirmed(&i.previous_output.txid.to_string()) {
                                ParentState::Confirmed if txindex => any_dead = true,
                                ParentState::Confirmed => any_index_not_synced = true,
                                ParentState::InMempool => any_pending = true,
                                // Not found WITH an index means genuinely not on
                                // chain — PENDING. Without one it is unanswerable,
                                // and mt says UNKNOWN rather than guessing DEAD.
                                ParentState::NotFound if txindex => any_pending = true,
                                ParentState::NotFound => any_unknown = true,
                                ParentState::Unanswered => any_unanswered = true,
                            }
                        }
                    }
                }
                None => {
                    // No node — but the value may still be known, and by a
                    // route that is NOT the chain: a PSBT's own UTXO record, a
                    // txid-bound non_witness_utxo, or the operator's word.
                    // Which one it was decides the column it renders in.
                    match claimed.iter().find(|(i, _, _)| *i == idx) {
                        Some(&(_, sats, prov)) => {
                            total_in = total_in.and_then(|t| t.checked_add(sats));
                            if !prov.is_verified() {
                                operator_supplied = true;
                            }
                            inputs.push((op, Some(sats), prov));
                        }
                        None => {
                            all_known = false;
                            inputs.push((op, None, Provenance::Unknown));
                        }
                    }
                }
            }
        }

        let total_out: Option<u64> = crate::validate::checked_output_total(tx);
        // The FEE carries the WEAKEST provenance of any input. If one value was
        // asserted rather than fetched, the whole figure is claimed — and it is
        // the number the operator uses to decide whether to cut at all.
        let fee = if let Some((total_out, total_in)) =
            total_out.zip(total_in).filter(|(o, i)| all_known && i >= o)
        {
            // The WEAKEST provenance of any input. One claimed value makes the
            // whole figure claimed — it is a sum, so it is exactly as trustworthy
            // as its least trustworthy term.
            let prov = if operator_supplied {
                inputs
                    .iter()
                    .map(|(_, _, p)| *p)
                    .find(|p| !p.is_verified())
                    .unwrap_or(Provenance::OperatorAsserted)
            } else {
                Provenance::ChainFetched
            };
            Some((total_in - total_out, prov))
        } else {
            None
        };

        // For inspect and decode, recheck a provisional DEAD before
        // telling someone the plate is scrap.
        let final_own = if any_dead && !already && !own_unanswered {
            readings.map(|n| n.recheck_own(txid))
        } else {
            own
        };
        let status = if final_own == Some(ParentState::Confirmed) {
            Status::AlreadyConfirmed
        } else if node.is_none() {
            Status::Unknown
        } else if final_own == Some(ParentState::Unanswered) {
            Status::Unanswered
        } else if any_dead {
            Status::Dead
        } else if any_unanswered {
            Status::Unanswered
        } else if any_index_not_synced {
            Status::IndexNotSynced
        } else if any_unknown {
            Status::Indeterminate
        } else if any_pending {
            Status::Pending
        } else if all_known {
            Status::Live
        } else {
            Status::Indeterminate
        };

        Self {
            txid: txid.to_string(),
            txid_provisional: false,
            set: None,
            set_prefix: None,
            network: chain,
            chain_reply,
            outputs: tx
                .output
                .iter()
                .map(|o| {
                    let spk = bitcoin::Address::from_script(&o.script_pubkey, network)
                        .map_or_else(|_| o.script_pubkey.to_string(), |a| a.to_string());
                    (spk, o.value.to_sat())
                })
                .collect(),
            fee,
            // §8.4 reads TWO fields, not one: nLockTime AND every input's
            // nSequence. Reading nLockTime alone reported `LOCKED TO BLOCK 96`
            // for a transaction whose every input is final -- one anybody can
            // broadcast today, and §8.4 calls that the worst failure available.
            locktime: (
                Locks {
                    reference: locktime::Reference::of(chain_reply),
                    ..locktime::read(tx)
                },
                Chain {
                    height: node.and_then(Node::block_count),
                    // Only fetched when a timestamp lock actually needs it:
                    // §8.4 compares like with like, and a height lock has no
                    // use for MTP.
                    mtp: match locktime::read_absolute(tx) {
                        Lock::Time(_) => node.and_then(Node::median_time),
                        _ => None,
                    },
                },
            ),
            inputs,
            status,
            signed_copy: Some(signed_copy(tx)),
            vsize: tx
                .input
                .iter()
                .all(|i| !i.script_sig.is_empty() || !i.witness.is_empty())
                .then(|| tx.vsize()),
            spent_scripts,
        }
    }

    /// The `OUT` row: how many outputs, and on which chain their addresses
    /// are shown when that is not simply the node's mainnet.
    fn out_row(&self) -> String {
        let count = self.outputs.len();
        match self.network {
            Some(bitcoin::Network::Bitcoin) => format!("OUT       {count} output(s)"),
            Some(n) => format!("OUT       {count} output(s)   ({n})"),
            None => {
                let why = match self.chain_reply {
                    Some(crate::node::ChainReply::Unrecognised) => {
                        "the node named a chain mt does not know"
                    }
                    Some(crate::node::ChainReply::NotSaid) => {
                        "the node did not say which chain it is on"
                    }
                    _ => "no node to ask",
                };
                format!("OUT       {count} output(s)   (addresses shown as MAINNET — {why})")
            }
        }
    }

    /// Render. Rows are never omitted — an unanswerable row reads `UNKNOWN`.
    pub fn render(&self) -> String {
        let mut s = String::new();
        if let Some((n, _)) = self.set {
            let _ = match &self.set_prefix {
                Some(p) => writeln!(
                    s,
                    "mt1 SET   {n} strings, 1..{n} all present, all begin mt1{p}"
                ),
                None => writeln!(s, "mt1 SET   {n} strings, 1..{n} all present"),
            };
        }
        if self.txid_provisional {
            let _ = writeln!(
                s,
                "TX        {}   (PROVISIONAL — changes when the PSBT is signed)",
                self.txid
            );
        } else {
            let _ = writeln!(s, "TX        {}", self.txid);
        }

        match &self.signed_copy {
            Some(n) => {
                let _ = writeln!(s, "SIGNED COPY {n}");
            }
            None => {
                let _ = writeln!(s, "SIGNED COPY UNKNOWN   (this PSBT is not finalized)");
            }
        }

        let _ = writeln!(s, "{}", self.out_row());
        for (addr, sats) in &self.outputs {
            let _ = writeln!(s, "            {addr}   {}", btc(*sats));
        }

        // The rate only where the size is final: signing makes a PSBT larger.
        let rate = |sats: u64| match self.vsize {
            Some(vb) => format!("   ({:.1} sat/vB over {vb} vB)", sats as f64 / vb as f64),
            None => String::new(),
        };
        match self.fee {
            Some((sats, p)) if p.is_verified() => {
                let _ = writeln!(s, "FEE       {}{}", btc(sats), rate(sats));
            }
            Some((sats, _)) => {
                let qualifier = if self.inputs.iter().any(|(_, _, prov)| prov.is_verified()) {
                    "at least one input value unverified"
                } else {
                    "no input value verified"
                };
                let _ = writeln!(
                    s,
                    "FEE       {}{}   (CLAIMED — {qualifier})",
                    btc(sats),
                    rate(sats)
                );
            }
            None => {
                let _ = writeln!(
                    s,
                    "FEE       UNKNOWN   (needs input values, which the transaction\n          \
                     does not carry)"
                );
            }
        }

        // §8.4's spellings only. NEVER a verdict like "PASSED": mt reads the
        // lock FIELDS (nLockTime, and each input's BIP-68 relative lock in
        // nSequence) and does not evaluate scripts, so it cannot make a claim
        // about spendability.
        let (lock, chain) = &self.locktime;
        for (i, row) in lock.report_rows(*chain).iter().enumerate() {
            let head = if i == 0 { "LOCKTIME" } else { "" };
            let _ = writeln!(s, "{head:<8}  {row}");
        }

        let _ = writeln!(s, "INPUTS    {} input(s)", self.inputs.len());
        for (op, val, prov) in &self.inputs {
            let v = match val {
                Some(sats) => format!("{}   {}", btc(*sats), prov.label()),
                None => "UNKNOWN".to_string(),
            };
            let short: String = op.chars().take(16).collect();
            let _ = writeln!(s, "            {short}…   {v}");
        }

        let _ = writeln!(s, "STATUS    {}", self.status.render());
        s
    }
}

/// The check number of the whole signed transaction: the first 8 characters of its
/// wtxid. Its first 5 are the set number of the strings; a QR plate has no other
/// number that covers the signatures.
pub fn signed_copy(tx: &Transaction) -> String {
    tx.compute_wtxid().to_string().chars().take(8).collect()
}

fn btc(sats: u64) -> String {
    format!("{}.{:08} BTC", sats / 100_000_000, sats % 100_000_000)
}

/// The report as JSON, for `--json`.
///
/// **The flag parsed and did nothing**, so a caller who passed it got prose and
/// no error — worse than the flag not existing, because a script that asks for
/// machine output and receives human output will parse *something* out of it.
///
/// Hand-rolled rather than derived: mt-cli takes `serde_json` only to read
/// `getindexinfo` (node.rs), not serde's derive, and every value here is a
/// number or a string mt already formats. Provenance is emitted as a STRING
/// per input rather than folded away, because the whole point of the three
/// columns is that a consumer can tell a fetched value from a claimed one.
pub fn render_json(r: &Report, warnings: &[String]) -> String {
    use core::fmt::Write as _;
    let mut s = String::new();
    let esc = |v: &str| {
        let mut o = String::with_capacity(v.len());
        for c in v.chars() {
            match c {
                '\\' => o.push_str("\\\\"),
                '"' => o.push_str("\\\""),
                '\n' => o.push_str("\\n"),
                '\r' => o.push_str("\\r"),
                '\t' => o.push_str("\\t"),
                '\u{8}' => o.push_str("\\b"),
                '\u{c}' => o.push_str("\\f"),
                c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
                c => o.push(c),
            }
        }
        o
    };
    let _ = writeln!(s, "{{");
    let _ = writeln!(s, "  \"txid\": \"{}\",", esc(&r.txid));
    let _ = writeln!(s, "  \"txid_provisional\": {},", r.txid_provisional);
    let copy = r
        .signed_copy
        .as_ref()
        .map_or("null".into(), |n| format!("\"{n}\""));
    let _ = writeln!(s, "  \"signed_copy\": {copy},");
    match r.set {
        Some((n, _)) => {
            let _ = writeln!(s, "  \"strings\": {n},");
        }
        None => {
            let _ = writeln!(s, "  \"strings\": null,");
        }
    }
    match &r.set_prefix {
        Some(p) => {
            let _ = writeln!(s, "  \"set_prefix\": \"{p}\",");
        }
        None => {
            let _ = writeln!(s, "  \"set_prefix\": null,");
        }
    }
    // The chain the node named, in the text report's words. `null` is the
    // MAINNET assumption, and the OUT row joins the warnings below.
    match r.network {
        Some(bitcoin::Network::Bitcoin) => {
            let _ = writeln!(s, "  \"network\": \"MAINNET\",");
        }
        Some(n) => {
            let _ = writeln!(s, "  \"network\": \"{n}\",");
        }
        None => {
            let _ = writeln!(s, "  \"network\": null,");
        }
    }
    let _ = writeln!(s, "  \"outputs\": [");
    for (i, (addr, sats)) in r.outputs.iter().enumerate() {
        let comma = if i + 1 == r.outputs.len() { "" } else { "," };
        let _ = writeln!(
            s,
            "    {{ \"to\": \"{}\", \"sats\": {sats} }}{comma}",
            esc(addr)
        );
    }
    let _ = writeln!(s, "  ],");
    match r.fee {
        Some((sats, p)) => {
            let _ = writeln!(
                s,
                "  \"fee\": {{ \"sats\": {sats}, \"verified\": {} }},",
                p.is_verified()
            );
        }
        None => {
            let _ = writeln!(s, "  \"fee\": null,");
        }
    }
    let (lock, chain) = &r.locktime;
    let _ = writeln!(
        s,
        "  \"locktime\": {{ \"legend\": \"{}\", \"relative\": [{}], \"height\": {}, \"mtp\": {} }},",
        esc(&lock.legend().join("\n")),
        lock.relative
            .iter()
            .map(|r| format!(
                "{{ \"input\": {}, \"{}\": {} }}",
                r.input,
                if r.time { "seconds" } else { "blocks" },
                if r.time {
                    r.seconds()
                } else {
                    u32::from(r.value)
                }
            ))
            .collect::<Vec<_>>()
            .join(", "),
        chain.height.map_or("null".into(), |h| h.to_string()),
        chain.mtp.map_or("null".into(), |m| m.to_string()),
    );
    let _ = writeln!(s, "  \"inputs\": [");
    for (i, (op, val, prov)) in r.inputs.iter().enumerate() {
        let comma = if i + 1 == r.inputs.len() { "" } else { "," };
        let _ = writeln!(
            s,
            "    {{ \"outpoint\": \"{}\", \"sats\": {}, \"provenance\": \"{:?}\", \
             \"verified\": {} }}{comma}",
            esc(op),
            val.map_or("null".into(), |v| v.to_string()),
            prov,
            prov.is_verified()
        );
    }
    let _ = writeln!(s, "  ],");
    // The STATUS string, not a boolean. §6a rules five states and collapsing
    // them is how "pending" becomes "dead".
    let _ = writeln!(s, "  \"status\": \"{}\",", r.status.json_name());
    // WARNINGS GO INSIDE THE DOCUMENT. `decode --json` wrote valid JSON and then
    // plain prose to the SAME stream, so the thing a caller actually receives
    // does not parse -- in the tool's core offline scenario. A machine-readable
    // flag whose output must be sliced before it parses is not machine-readable.
    let _ = writeln!(s, "  \"warnings\": [");
    let mut warnings = warnings.to_vec();
    if r.network.is_none() {
        warnings.push(r.out_row());
    }
    for (i, w) in warnings.iter().enumerate() {
        let comma = if i + 1 == warnings.len() { "" } else { "," };
        let _ = writeln!(s, "    \"{}\"{comma}", esc(w));
    }
    let _ = writeln!(s, "  ]");
    let _ = writeln!(s, "}}");
    s
}

/// §6a's no-node warning, in its **recovery-time** wording.
///
/// The encode-time version closes *"consider re-running with a node before
/// cutting"*, which is useless to a recoverer: the engraving already exists, so
/// that names a decision made years ago. Their decision is **broadcast or
/// don't** — irreversible in the other direction.
/// Where the transaction under report came from.
///
/// The warning names it TWICE, and both sentences were written for the strings
/// path. `mt inspect` over a scanned raw transaction has no strings at all, and
/// telling that operator mt "read this transaction from the strings" describes
/// a step they did not take -- on the one screen a recoverer reads in a panic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadFrom {
    /// An `mt1` chunk set, typed or scanned back off steel.
    Strings,
    /// Raw transaction (or PSBT) bytes the operator supplied directly.
    SuppliedBytes,
}

impl ReadFrom {
    /// The noun for "mt read this transaction from the ___".
    fn noun(self) -> &'static str {
        match self {
            ReadFrom::Strings => "strings",
            ReadFrom::SuppliedBytes => "bytes you supplied",
        }
    }

    /// The noun for "everything above this line was read from ___".
    fn origin(self) -> &'static str {
        match self {
            ReadFrom::Strings => "the engraving itself",
            ReadFrom::SuppliedBytes => "those bytes",
        }
    }
}

pub fn no_node_warning(
    lock: &Locks,
    txid: &str,
    has_legacy: bool,
    fee_known: bool,
    coins: &[(String, Option<u64>, Provenance)],
    from: ReadFrom,
) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "WARNING: {}. mt read this transaction from the",
        crate::node::no_node_headline()
    );
    let _ = writeln!(
        s,
        "         {}, but could confirm NOTHING about it against the chain:",
        from.noun()
    );
    let _ = writeln!(s);
    let _ = writeln!(
        s,
        "           - do these inputs still exist, or were they spent?  UNKNOWN"
    );
    let _ = writeln!(
        s,
        "           - was this transaction already broadcast?           UNKNOWN"
    );
    // ROUTED THROUGH `Lock`, not the raw u32. This line interpolated
    // `nLockTime` unconditionally, so a transaction whose own LOCKTIME row read
    // `NO TIMELOCK` was told, a few lines later in the SAME run, that it was
    // "locked to block 0" — mt contradicting itself about the one fact §8.4
    // calls the most actionable on the plate.
    // A relative lock leaves the question open too: it counts from the block
    // that confirmed each input's coin, and mt does not compare them.
    let relative = !lock.relative.is_empty();
    let _ = writeln!(
        s,
        "           - has the locktime passed?                          {}",
        if lock.is_unlocked() { "N/A" } else { "UNKNOWN" }
    );
    for row in lock.report_rows(Chain::default()) {
        let _ = writeln!(s, "             {row}");
    }
    if relative {
        let _ = writeln!(
            s,
            "             (mt does not answer a relative lock, with a node or without:\n\
             \x20             it does not compare it with when the coin each input spends confirmed)"
        );
    }
    if fee_known {
        let _ = writeln!(
            s,
            "           - what fee does it pay?                             FROM THE PSBT"
        );
        let _ = writeln!(
            s,
            "             (the PSBT's own input records give it: see the FEE row)"
        );
    } else {
        let _ = writeln!(
            s,
            "           - what fee does it pay?                             UNKNOWN"
        );
        let _ = writeln!(
            s,
            "             (the fee needs input values, which are not in the tx)"
        );
    }
    let _ = writeln!(s);
    let _ = writeln!(
        s,
        "         Everything above this line was read from {}",
        from.origin()
    );
    let _ = writeln!(
        s,
        "         and is what the transaction SAYS. None of it is confirmed."
    );
    let _ = writeln!(s);
    let resolves = if relative {
        "ALL BUT THE RELATIVE LOCK"
    } else {
        "ALL FOUR AT ONCE"
    };
    let _ = writeln!(s, "         TO RESOLVE {resolves}:");
    if crate::node::is_offline() {
        let _ = writeln!(
            s,
            "           - run mt inspect again without --offline, with a bitcoind reachable"
        );
    } else {
        let _ = writeln!(
            s,
            "           - run mt inspect again with a bitcoind reachable"
        );
    }
    let _ = writeln!(s);
    let _ = writeln!(s, "         WITHOUT A NODE, look up in any block explorer:");
    let _ = writeln!(
        s,
        "           - this txid. If it is there, the payment was sent. \"Not found\" is\n\
         \x20            what a transaction that was never sent looks like: it says nothing\n\
         \x20            of the coins"
    );
    let _ = writeln!(s, "               {txid}");
    let _ = writeln!(
        s,
        "           - the coins it spends: was one of them spent already?"
    );
    const NAMED: usize = 10;
    for (coin, _, _) in coins.iter().take(NAMED) {
        let _ = writeln!(s, "               {coin}");
    }
    if coins.len() > NAMED {
        let _ = writeln!(
            s,
            "               and {} more: mt inspect --json lists them all",
            coins.len() - NAMED
        );
    }
    // §10.20's caveat, at the ONE moment it is asked: the explorer has just been
    // named, and "no such transaction" is about to look like lost money.
    // ONLY WHERE IT CAN HAPPEN. Third-party malleability is a LEGACY-input
    // property: a segwit signature commits to its own encoding, so a
    // segwit-only transaction's txid cannot be altered this way. Printing the
    // caveat regardless asserts a hazard the transaction does not have, on the
    // one screen a recoverer reads in a panic.
    if has_legacy {
        let _ = writeln!(s);
        let _ = write!(s, "{}", crate::blocks::malleability_caveat());
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locktime_never_renders_a_verdict() {
        for (lt, h) in [
            (Lock::Height(900_000), Some(963_663u64)),
            (Lock::Height(900_000), None),
            (Lock::None, Some(1)),
            (Lock::NotEnforced(900_000), Some(963_663)),
            (Lock::Time(1_800_000_000), Some(963_663)),
        ] {
            let r = Report {
                txid: "a".into(),
                txid_provisional: false,
                set: None,
                set_prefix: None,
                outputs: vec![],
                network: None,
                chain_reply: None,
                fee: None,
                locktime: (lt.into(), Chain { height: h, mtp: h }),
                inputs: vec![],
                status: Status::Unknown,
                signed_copy: None,
                vsize: None,
                spent_scripts: vec![],
            };
            let out = r.render();
            assert!(
                !out.contains("PASSED"),
                "the report rendered a verdict §8.4 forbids"
            );
            assert!(
                !out.contains("SPENDABLE"),
                "the report claimed spendability"
            );
        }
    }

    /// Rule 1: never omitted, always `UNKNOWN`. Omission and ignorance look
    /// identical on a terminal.
    #[test]
    fn no_row_is_omitted_when_unanswerable() {
        let r = Report {
            txid: "abc".into(),
            txid_provisional: false,
            set: None,
            set_prefix: None,
            outputs: vec![],
            network: None,
            chain_reply: None,
            fee: None,
            locktime: (Lock::Height(900_000).into(), Chain::default()),
            inputs: vec![("x:0".into(), None, Provenance::Unknown)],
            status: Status::Unknown,
            signed_copy: None,
            vsize: None,
            spent_scripts: vec![],
        };
        let out = r.render();
        for row in [
            "TX ",
            "SIGNED COPY ",
            "OUT ",
            "FEE ",
            "LOCKTIME ",
            "INPUTS ",
            "STATUS ",
        ] {
            assert!(out.contains(row), "row {row:?} was omitted");
        }
        // FIVE rows unanswerable, and each says so in its own section's words:
        // SIGNED COPY is unknown of a PSBT that is not finalized;
        // FEE and INPUTS use `UNKNOWN`, STATUS uses `UNKNOWN — no node
        // reachable`, and LOCKTIME uses §8.4's `unknown (no node)`. Counting one
        // spelling across all would force mt to invent a sixth.
        assert_eq!(out.matches("UNKNOWN").count(), 4, "got:\n{out}");
        assert!(
            out.contains("current height unknown (no node)"),
            "got:\n{out}"
        );
    }

    /// LIVE means "unspent in the UTXO set", not "unspent" — `include_mempool`
    /// is false, so a conflicting unconfirmed spend still reads as present.
    #[test]
    fn live_is_qualified() {
        assert!(Status::Live.render().contains("in the UTXO set"));
        assert!(Status::Live.render().contains("mempool not consulted"));
    }

    /// The success case must not read as the theft case.
    #[test]
    fn already_confirmed_is_distinct_from_dead() {
        assert!(
            Status::AlreadyConfirmed
                .render()
                .contains("ALREADY CONFIRMED")
        );
        assert!(
            !Status::AlreadyConfirmed
                .render()
                .contains("another transaction")
        );
        assert!(Status::Dead.render().contains("another transaction"));
    }

    #[test]
    fn no_node_warning_names_both_ways_out() {
        let w = no_node_warning(
            &Lock::Height(900_000).into(),
            "deadbeef",
            true,
            false,
            &[],
            ReadFrom::Strings,
        );
        assert!(w.contains("run mt inspect again with a bitcoind"));
        assert!(w.contains("block explorer"));
        assert!(
            w.contains("deadbeef"),
            "the txid must be printed for lookup"
        );
        assert!(w.contains("None of it is confirmed"));
    }

    /// Bug hunt FIX-C, grade R9: `render_json` escapes U+0000-U+001F (RFC 8259
    /// §7), so a warning carrying a control character stays one valid string.
    #[test]
    fn bughunt_mt_10e_render_json_escapes_control_characters() {
        let r = Report {
            txid: "abc".into(),
            txid_provisional: false,
            set: None,
            set_prefix: None,
            outputs: vec![],
            network: None,
            chain_reply: None,
            fee: None,
            locktime: (Lock::None.into(), Chain::default()),
            inputs: vec![],
            status: Status::Unknown,
            signed_copy: None,
            vsize: None,
            spent_scripts: vec![],
        };
        let w = "a\nb\rc\td\u{8}e\u{c}f\u{0}g\u{1}h\u{1f}i\"j\\k".to_string();
        let out = render_json(&r, std::slice::from_ref(&w));
        for esc in ["\\n", "\\r", "\\t", "\\b", "\\f"] {
            assert!(out.contains(esc), "{esc} not escaped:\n{out}");
        }
        // Architect QC5: `\u00XX` is lowercase hex.
        for esc in ["\\u0000", "\\u0001", "\\u001f"] {
            assert!(out.contains(esc), "{esc} not escaped:\n{out}");
        }
        let doc: serde_json::Value = serde_json::from_str(&out)
            .unwrap_or_else(|e| panic!("render_json emitted invalid JSON ({e}):\n{out:?}"));
        assert_eq!(doc["warnings"][0].as_str(), Some(w.as_str()));
    }
}
