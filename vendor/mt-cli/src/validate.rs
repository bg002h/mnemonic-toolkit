//! §8's refusals, and the two warnings that are deliberately not refusals.
//!
//! **`mt` builds nothing, so everything it can get wrong is a failure to inspect
//! what it was handed.** Every check here runs before a single plate is cut, and
//! every refusal names the number that caused it — §8's closing line, and what
//! P5's tests assert against.
//!
//! **What is a refusal and what is a warning is a ruling, not a judgement call.**
//! §8.2c's legacy-unbound notice, §8.2g's file-mode notice and the whole of §8.4
//! are warnings *by name in the spec* — §8.4 says **"never refuse"** — and a
//! warning printed in the shape of a refusal teaches operators to skim both.

use crate::exit::Exit;
use crate::read_strings;
use crate::refusal::{Refusal, Warning};
use crate::satisfy;
use bitcoin::{Transaction, TxOut, Txid};
use std::collections::{BTreeSet, HashSet};

/// The absurd-fee ceiling, from `rust-bitcoin`'s own `DEFAULT_MAX_FEE_RATE`.
///
/// §8.2b adopts it rather than inventing a number: it is the ceiling the crate
/// this tool already depends on raises `AbsurdFeeRate` at.
pub const MAX_FEE_RATE_SAT_VB: u64 = 25_000;

/// Below this, §8.2b **warns and does not refuse.** A refusal floor would
/// hardcode today's relay policy into an artifact meant to be broadcast in 2040
/// — the same mistake as engraving a dollar figure.
pub const LOW_FEE_RATE_SAT_VB: u64 = 10;

/// Above this, Bitcoin Core's `sendrawtransaction` refuses with its default
/// `maxfeerate` of 0.10 BTC/kvB (`Fee exceeds maximum configured by user`).
pub const CORE_MAX_FEE_RATE_SAT_VB: u64 = 10_000;

/// A fee above this share of the coins spent is warned of: one part in 20.
pub const HIGH_FEE_SHARE: u64 = 20;

/// Bitcoin Core's `MAX_STANDARD_TX_WEIGHT`: a heavier transaction is not passed on
/// (`tx-size`).
pub const MAX_STANDARD_TX_WEIGHT: u64 = 400_000;

/// §8.7b's ceiling: `mt1`'s 15-bit count field.
///
/// **Re-exported, never restated.** A second literal here would be free to
/// drift from the header layout it is derived from, and the one place that
/// would show is a refusal message quoting a ceiling the codec does not use.
pub use mt_codec::consts::MAX_CHUNKS;

// ── §8.1 / §8.3 — finalization, by each payload's own vocabulary ─────────────

/// §8.1, PSBT vocabulary: **every input carries a populated
/// `PSBT_IN_FINAL_SCRIPTSIG` or `PSBT_IN_FINAL_SCRIPTWITNESS`.**
///
/// Mandatory and not overridable. Neither format makes an unfinalized
/// transaction unrepresentable, so nothing upstream of `mt` refuses it for us.
/// Is this input finalized (§8.1's test): a non-empty `final_script_sig` or
/// `final_script_witness`?
pub fn input_is_finalized(i: &bitcoin::psbt::Input) -> bool {
    let sig = i.final_script_sig.as_ref().is_some_and(|s| !s.is_empty());
    let wit = i
        .final_script_witness
        .as_ref()
        .is_some_and(|w| !w.is_empty());
    sig || wit
}

/// The indexes of the inputs that are not finalized (§8.1's test), in order. The
/// spend of a pay-to-anchor output is finished when it is empty.
pub fn unfinalized_inputs(psbt: &bitcoin::Psbt) -> Vec<usize> {
    let anchor =
        |n: usize| psbt_spent_script(psbt, n).is_some_and(|s| satisfy::is_pay_to_anchor(&s));
    psbt.inputs
        .iter()
        .enumerate()
        .filter(|(n, i)| !input_is_finalized(i) && !anchor(*n))
        .map(|(n, _)| n)
        .collect()
}

pub fn finalized_guard_psbt(psbt: &bitcoin::Psbt) -> Result<(), Refusal> {
    let bad = unfinalized_inputs(psbt);
    if bad.is_empty() {
        return Ok(());
    }
    let unnamed = |&n: &usize| {
        let input = &psbt.inputs[n];
        input.witness_utxo.is_none() && input.non_witness_utxo.is_none()
    };
    let anchor = if bad.iter().any(unnamed) {
        "\n\nA pay-to-anchor output needs no signature, and a PSBT does not finalize without \
         the output that it spends. If one of these inputs spends one, let the wallet that \
         knows the earlier transaction add that output to the PSBT. Or pass the signed \
         transaction as raw hex, and with --parent the earlier transaction."
    } else {
        ""
    };
    Err(Refusal::new(
        Exit::INVALID,
        "encode",
        "§8.1",
        format!(
            "{} of {} inputs are not finalized (input {})",
            bad.len(),
            psbt.inputs.len(),
            bad.iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        "A finalized PSBT input carries a populated PSBT_IN_FINAL_SCRIPTSIG or \
         PSBT_IN_FINAL_SCRIPTWITNESS. These inputs carry neither, so this \
         transaction cannot be broadcast — and a backup of something that cannot \
         be broadcast is not a backup. The PSBT format does not make this state \
         unrepresentable, so mt has to check it.",
    )
    .with_remedy(format!(
        "With the PSBT in tx.psbt, as base64 on one line, run this (on a command line it \
         stays in the shell history, and a long one is refused):\n\n\
         bitcoin-cli -stdin finalizepsbt < tx.psbt\n\n\
         If its answer shows `\"complete\": true`, \
         pass the value of its `hex` field (the signed transaction), not the whole \
         answer. If it shows `\"complete\": false`, the PSBT still lacks signatures: \
         sign it first (`walletprocesspsbt`), then run `finalizepsbt` again.{anchor}",
    )))
}

/// §8.3, raw-transaction vocabulary: **every input carries a non-empty
/// `scriptSig` or a non-empty witness.**
///
/// The disjunction is deliberate — §10.16 accepts legacy inputs, whose
/// satisfaction lives in the `scriptSig` and whose witness is empty.
///
/// The spend of a pay-to-anchor output is empty and finished. Only `spent` can say
/// that an input is one: an unsigned input looks the same.
pub fn finalized_guard_raw(
    tx: &Transaction,
    spent: &[Option<bitcoin::ScriptBuf>],
) -> Result<(), Refusal> {
    let bad: Vec<usize> = tx
        .input
        .iter()
        .enumerate()
        .filter(|(n, i)| {
            input_is_empty(i) && !spent_at(spent, *n).is_some_and(satisfy::is_pay_to_anchor)
        })
        .map(|(n, _)| n)
        .collect();
    if bad.is_empty() {
        return Ok(());
    }
    let anchor = if bad.iter().all(|&n| spent_at(spent, n).is_some()) {
        ""
    } else {
        "\n\nA pay-to-anchor output needs no signature. If one of these inputs spends one, \
         name the transaction it comes from with --parent, encode the PSBT that names the \
         output, or run mt with a node that knows that transaction."
    };
    Err(Refusal::new(
        Exit::INVALID,
        "encode",
        "§8.3",
        format!(
            "{} of {} inputs carry no signature (input {})",
            bad.len(),
            tx.input.len(),
            bad.iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        "Each of these inputs has an empty scriptSig AND an empty witness, so \
         nothing satisfies it. An unsigned transaction cannot be broadcast, so \
         engraving it produces a plate that is not a backup of anything.",
    )
    .with_remedy(format!(
        "Sign it in the wallet that holds the keys. With Bitcoin Core, and the hex in \
         tx.hex:\n\n\
         bitcoin-cli -stdin signrawtransactionwithwallet < tx.hex\n\n\
         If its answer \
         shows `\"complete\": true`, pass the value of its `hex` field, not the whole \
         answer.{anchor}"
    )))
}

// ── §8.2b — value-blind acceptance ───────────────────────────────────────────

/// Core's `MAX_MONEY`: 21,000,000 BTC in satoshis (`src/consensus/amount.h:26`).
pub const MAX_MONEY: u64 = 2_100_000_000_000_000;

/// Sentence S, which begins the §8.2b output-range refusal and warning bodies.
const OUTPUT_RANGE_RULE: &str = "Bitcoin's consensus rules reject a transaction with no \
    outputs, with an output above 21,000,000 BTC (2100000000000000 sat, every satoshi there \
    will ever be), or with outputs that together exceed that.";

/// Checked sum of every output value; `None` on u64 overflow. Never panics.
pub fn checked_output_total(tx: &Transaction) -> Option<u64> {
    tx.output
        .iter()
        .try_fold(0u64, |t, o| t.checked_add(o.value.to_sat()))
}

/// E1: the output-range check, in Core's `CheckTransaction` order, stopping at
/// the first hit. Returns the verdict text. Values are unsigned satoshis, so an
/// output Core reads as negative (2^63 and up) is "above MAX_MONEY" here.
pub fn output_range_verdict(tx: &Transaction) -> Option<String> {
    if tx.output.is_empty() {
        return Some("the transaction has 0 outputs".to_string());
    }
    let mut total: u64 = 0;
    for (n, o) in tx.output.iter().enumerate() {
        let v = o.value.to_sat();
        if v > MAX_MONEY {
            return Some(format!("output {n} pays {v} sat, more than 21,000,000 BTC"));
        }
        // Each term and the prior total are at most MAX_MONEY: no overflow.
        total += v;
        if total > MAX_MONEY {
            return Some(format!(
                "outputs 0 to {n} total {total} sat, more than 21,000,000 BTC"
            ));
        }
    }
    None
}

/// W1: `inspect`'s warning for an output-range hit (never a refusal).
pub fn output_range_warning(tx: &Transaction) -> Option<Warning> {
    let v = output_range_verdict(tx)?;
    Some(Warning::new(
        format!("{v}, so no node will ever accept this transaction."),
        format!(
            "{OUTPUT_RANGE_RULE} These bytes can never be broadcast, whatever the fee or the \
             node. mt shows what they say; it cannot make them valid."
        ),
    ))
}

/// What §8.2b needs and `verify_transaction` never provided.
///
/// `rust-bitcoin`'s `verify_transaction` is a per-input **script** loop: it
/// iterates `tx.input` calling `verify_script_with_flags` and never compares
/// input value against output value. Outputs exceeding inputs, duplicate inputs
/// and an empty `vin` all pass every other refusal in §8.
///
/// Also refuses an out-of-range output set (no outputs, one above
/// [`MAX_MONEY`], or a running total above it) before the duplicate check and
/// before the "values unknown" skip, so it holds on every input form.
pub fn value_guard(
    tx: &Transaction,
    input_values: &[Option<u64>],
    node_answered: bool,
) -> Result<(), Refusal> {
    // `vin` non-empty.
    if tx.input.is_empty() {
        return Err(Refusal::new(
            Exit::INVALID,
            "encode",
            "§8.2b",
            "the transaction has 0 inputs",
            "A transaction with an empty `vin` spends nothing. It is not \
             broadcastable and cannot be a backup of anything.",
        ));
    }

    // E1/R1: the output range, in Core's order (vin, vout, values, duplicates),
    // before the "values unknown" skip below so it holds on every input form.
    if let Some(v) = output_range_verdict(tx) {
        return Err(Refusal::new(
            Exit::INVALID,
            "encode",
            "§8.2b",
            v,
            format!(
                "{OUTPUT_RANGE_RULE} This transaction can never be broadcast, so \
                 engraving it produces a plate that is not a backup of anything."
            ),
        )
        .with_remedy("Re-export the transaction from the wallet that built it."));
    }

    // No duplicate outpoints. Two inputs naming one outpoint can never both be
    // spent, so the transaction is dead on arrival however well-formed it looks.
    let mut seen = std::collections::BTreeSet::new();
    for (n, i) in tx.input.iter().enumerate() {
        if !seen.insert(i.previous_output) {
            return Err(Refusal::new(
                Exit::INVALID,
                "encode",
                "§8.2b",
                format!("input {n} repeats outpoint {}", i.previous_output),
                "Two inputs name the same previous output. Only one of them can \
                 ever be spent, so this transaction can never be accepted by any \
                 node — no matter how well-formed the rest of it is.",
            ));
        }
    }

    // E1 has passed, so the total is at most MAX_MONEY and cannot be `None`.
    let Some(out_total) = checked_output_total(tx) else {
        return Ok(());
    };

    // Every input's value must be known before the arithmetic means anything.
    // Where it is not, §8.2b's checks are SKIPPED rather than guessed — §8.2e
    // rules that a raw transaction with no node is warned about, never refused.
    // An overflowing total is skipped too (no total, no number): refusing it is
    // FIX open point O3, not decided here.
    let Some(in_total) = checked_in_total(input_values).ok().flatten() else {
        return Ok(());
    };

    if in_total < out_total {
        return Err(Refusal::new(
            Exit::INVALID,
            "encode",
            "§8.2b",
            format!(
                "outputs total {} sat but inputs total only {in_total} sat",
                out_total
            ),
            "This transaction spends more than it takes in, so it is invalid by \
             consensus and no node will relay it. mt checks this because \
             rust-bitcoin's verify_transaction does not: it is a per-input SCRIPT \
             loop and never compares the two totals.",
        ));
    }

    let fee = in_total - out_total;
    let vb = vsize(tx);
    // COMPARE WITHOUT DIVIDING. `fee / vb` truncates, so a true rate of 25,000.9
    // computed as 25,000 and passed — the effective ceiling was 25,001. It also
    // made the two halves of §8.2b measure the same quantity differently, since
    // `low_fee_warning` uses f64 for it.
    let rate = fee as f64 / vb.max(1) as f64;
    if fee > MAX_FEE_RATE_SAT_VB * vb.max(1) as u64 {
        return Err(Refusal::new(
            Exit::INVALID,
            "encode",
            "§8.2b",
            format!(
                // ENOUGH PRECISION TO NOT READ AS A CONTRADICTION. At one
                // decimal a rate of 25,000.04 printed as "25000.0 sat/vB
                // exceeds 25,000" -- a refusal that appears to refute itself,
                // and an operator who does not trust the message does not act
                // on it.
                "fee rate {:.4} sat/vB exceeds {}",
                rate,
                thousands(MAX_FEE_RATE_SAT_VB)
            ),
            format!(
                "Inputs total {in_total} sat and outputs total {out_total} sat, so \
                 this transaction pays {fee} sat in fees over {vb} vB. mt refuses \
                 above {} sat/vB — rust-bitcoin's own DEFAULT_MAX_FEE_RATE — \
                 because a fee that large is almost always a mistake in the INPUT \
                 VALUES, not an intention.",
                thousands(MAX_FEE_RATE_SAT_VB)
            ),
        )
        .with_remedy(if node_answered {
            "Before retrying, check the parent transactions and each input value. If \
             they are right, mt will not encode this transaction: build one with a \
             lower fee."
        } else {
            "Check the values with --input-value <index>:<amount>, or re-run with a \
             node reachable so mt can fetch them."
        }));
    }
    Ok(())
}

/// Sum of the input values. `Ok(None)` = some value unknown (skip, as before);
/// `Err(())` = the known values overflow u64 (no total exists, so no figure).
#[allow(clippy::result_unit_err)]
pub fn checked_in_total(input_values: &[Option<u64>]) -> Result<Option<u64>, ()> {
    let Some(vals) = input_values.iter().copied().collect::<Option<Vec<u64>>>() else {
        return Ok(None);
    };
    vals.iter()
        .try_fold(0u64, |t, &v| t.checked_add(v))
        .map(Some)
        .ok_or(())
}

/// §8.2b's **warning**, not a refusal: there is no minimum fee.
///
/// The threshold is a heuristic and will age, which is fine here for a reason
/// worth stating: it is consumed **at encode time, by a human who is present**,
/// and is never engraved. A number that ages is only dangerous on steel.
pub fn low_fee_warning(tx: &Transaction, input_values: &[Option<u64>]) -> Option<Warning> {
    let in_total: u64 = checked_in_total(input_values).ok().flatten()?;
    let out_total = checked_output_total(tx)?;
    let fee = in_total.checked_sub(out_total)?;
    let vb = vsize(tx).max(1) as u64;
    let rate = fee as f64 / vb as f64;
    if rate >= LOW_FEE_RATE_SAT_VB as f64 {
        return None;
    }
    Some(Warning::new(
        format!("fee rate is {rate:.1} sat/vB ({fee} sat over {vb} vB)."),
        "This transaction may be engraved and then sit for years. A fee has to be \
         high enough to motivate a miner AT THE TIME IT IS BROADCAST, and nobody \
         knows what that will be. The rate uses the input values in the report; \
         check any marked CLAIMED. If this transaction has not been broadcast, the \
         signers can rebuild it at a higher fee and re-sign it before you engrave \
         it. If the fee turns out too low later, the holder may need CPFP -- \
         spending one of this transaction's outputs with a high-fee child, which \
         needs a key for that output but none from the original signers; the fee \
         and size above give the combined rate -- or out-of-band submission \
         directly to a miner, which bypasses relay policy entirely. Neither is \
         guaranteed.",
    ))
}

/// A fee so high that it is most often a mistake: more than one part in
/// [`HIGH_FEE_SHARE`] of the coins (at a rate that [`low_fee_warning`] does not call
/// low), or more than Bitcoin Core sends by default. Consumed at encode time, by a
/// human who is present, as [`low_fee_warning`] is. Never a refusal.
pub fn high_fee_warning(tx: &Transaction, input_values: &[Option<u64>]) -> Option<Warning> {
    let in_total: u64 = checked_in_total(input_values).ok().flatten()?;
    let fee = in_total.checked_sub(checked_output_total(tx)?)?;
    let vb = vsize(tx).max(1) as u64;
    let core_refuses = fee > CORE_MAX_FEE_RATE_SAT_VB * vb;
    let large_share = fee > in_total / HIGH_FEE_SHARE && fee >= LOW_FEE_RATE_SAT_VB * vb;
    if !core_refuses && !large_share {
        return None;
    }
    let mut body = "What no output receives goes to the miner, and nobody can get it back. A \
         fee like this is most often a forgotten change output or a wrong amount; with a small \
         payment it can be right. The figures use the input values in the report; check any \
         marked CLAIMED. If this is not what you want, do not cut the plate: build the \
         transaction again and sign it. Then destroy every copy of this one, for it can still \
         be sent."
        .to_string();
    if core_refuses {
        body.push_str(
            "\n\nBitcoin Core does not send a transaction above 10,000 sat/vB unless it is \
             told to (`Fee exceeds maximum configured by user`). To send it all the same, whoever holds the plate \
             writes its hex to tx.hex, puts a second line with only a 0 under it (the \
             maxfeerate), and runs `bitcoin-cli -stdin sendrawtransaction < tx.hex`.",
        );
    }
    Some(Warning::new(
        format!(
            "the fee is HIGH: {}, {:.1} percent of the coins this transaction spends ({:.1} sat/vB over {vb} vB).",
            btc(fee),
            fee as f64 * 100.0 / in_total as f64,
            fee as f64 / vb as f64,
        ),
        body,
    ))
}

/// A transaction that Bitcoin Core does not pass on, whatever its fee.
pub fn size_warning(tx: &Transaction) -> Option<Warning> {
    if tx.weight().to_wu() <= MAX_STANDARD_TX_WEIGHT {
        return None;
    }
    Some(Warning::new(
        format!(
            "this transaction is too large to be passed on: {} vB, and Bitcoin Core's limit is {}.",
            thousands(vsize(tx) as u64),
            thousands(MAX_STANDARD_TX_WEIGHT / 4),
        ),
        "A node with Bitcoin Core's rules refuses it (`tx-size`), whatever its fee. Only a \
         miner who takes it directly can put it in a block. Build several smaller \
         transactions, each for a part of the coins, and sign those.",
    ))
}

/// An encode-time estimate from the script and Bitcoin Core's default dust
/// relay fee (3 sat/vB). Relay policy can change. This never sets a refusal threshold.
pub fn dust_warnings(tx: &Transaction) -> impl Iterator<Item = Warning> + '_ {
    tx.output.iter().enumerate().filter_map(|(n, o)| {
        let threshold = o.script_pubkey.minimal_non_dust();
        if o.value >= threshold {
            return None;
        }
        Some(Warning::new(
            format!("possible dust at output {n} ({} sat).", o.value.to_sat()),
            format!(
                "Below {} sat, Bitcoin Core's default relay policy (dust relay fee \
                 3 sat/vB) treats this output as dust, and a node may refuse to relay \
                 this transaction. Check the output with the signing wallet before \
                 engraving. Relay policy can change.",
                threshold.to_sat()
            ),
        ))
    })
}

/// Coins sent to an OP_RETURN, which nobody can spend.
pub fn burn_warnings(tx: &Transaction) -> impl Iterator<Item = Warning> + '_ {
    tx.output.iter().enumerate().filter_map(|(n, o)| {
        if !o.script_pubkey.is_op_return() || o.value == bitcoin::Amount::ZERO {
            return None;
        }
        Some(Warning::new(
            format!(
                "output {n} puts {} into an OP_RETURN: nobody can ever spend it.",
                btc(o.value.to_sat())
            ),
            "These coins are lost when this transaction confirms. Bitcoin Core 25 and newer \
             do not send it unless the maxburnamount of sendrawtransaction allows the amount. \
             If this is not what you want, build the transaction again.",
        ))
    })
}

/// An outpoint that two inputs spend: `encode` refuses it (§8.2b).
fn twice_spent_warning(tx: &Transaction) -> Option<Warning> {
    let mut seen = std::collections::BTreeMap::new();
    tx.input.iter().enumerate().find_map(|(n, i)| {
        let first = seen.insert(i.previous_output, n)?;
        Some(Warning::new(
            format!(
                "inputs {first} and {n} spend the same coin, so no node will ever accept this \
                 transaction."
            ),
            "These bytes can never be broadcast, whatever the fee or the node.",
        ))
    })
}

/// What the amounts and the inputs alone say against a transaction, for the verbs
/// that read one: [`output_range_warning`] first.
pub fn money_warnings(tx: &Transaction) -> Vec<Warning> {
    output_range_warning(tx)
        .into_iter()
        .chain(twice_spent_warning(tx))
        .chain(burn_warnings(tx))
        .collect()
}

/// Call after `non_witness_utxo_guard` has checked every full parent.
/// Exact script reuse is observable even though wallet ownership is unknown.
/// As with input values, prefer the full parent to the witness record.
pub fn source_script_warnings(psbt: &bitcoin::Psbt) -> Vec<Warning> {
    let tx = &psbt.unsigned_tx;
    let mut sources = std::collections::BTreeMap::new();
    for (n, (txin, input)) in tx.input.iter().zip(&psbt.inputs).enumerate() {
        if let Some(parent) = &input.non_witness_utxo {
            if let Some(prev) = parent.output.get(txin.previous_output.vout as usize) {
                // A bound match takes precedence over an earlier claimed one.
                sources.insert(
                    prev.script_pubkey.as_bytes(),
                    (n, "in its previous transaction"),
                );
            }
        } else if let Some(prev) = &input.witness_utxo {
            sources
                .entry(prev.script_pubkey.as_bytes())
                .or_insert((n, "as claimed by the PSBT"));
        }
    }
    tx.output
        .iter()
        .enumerate()
        .filter_map(|(n, o)| {
            let (input, source) = sources.get(o.script_pubkey.as_bytes())?;
            Some(Warning::new(
                format!("output {n} matches input {input}'s script {source}."),
                format!(
                    "This may send {} sat back to the source. If the source wallet \
                     becomes unavailable, that amount may be inaccessible. Check the \
                     intended recipient and recovery path before engraving. Script \
                     equality alone cannot identify a wallet or detect other change.",
                    o.value.to_sat()
                ),
            ))
        })
        .collect()
}

// ── §8.2d — non_witness_utxo must hash to the input's txid ───────────────────

/// §8.2d: where a PSBT input carries `non_witness_utxo` — the **whole previous
/// transaction**, which BIP-174 requires for legacy inputs — hash it and require
/// the result to equal that input's `previous_output.txid`.
///
/// **This is a hash comparison, not script evaluation**, so it sits inside
/// §8.4's scope ruling: `mt` never executes a script and learns nothing about
/// the wallet's policy. Forging a passing value would need a txid collision.
///
/// A record whose hash matches but which has no output at the input's `vout`
/// is refused always: it proves the outpoint does not exist.
///
/// It exists because §8.6 accepts legacy inputs on the grounds that
/// `non_witness_utxo` *binds the amount* — true of the mechanism, and false of
/// `mt` until something performed the check.
pub fn non_witness_utxo_guard(psbt: &bitcoin::Psbt) -> Result<(), Refusal> {
    for n in 0..psbt.inputs.len() {
        match record_fault(psbt, n) {
            None => {}
            Some(RecordFault::HashMismatch { got, want }) => {
                return Err(Refusal::new(
                    Exit::INVALID,
                    "encode",
                    "§8.2d",
                    format!("input {n}'s non_witness_utxo hashes to {got}, not {want}"),
                    "A PSBT input's non_witness_utxo is the WHOLE previous transaction, \
                     and hashing it must reproduce that input's previous_output txid. \
                     These differ, so the record does not describe the output being \
                     spent — and the value mt would read from it would be the wrong \
                     one. The fee absorbs any such error in full.",
                )
                .with_remedy("Re-export the PSBT from the wallet that built it."));
            }
            Some(RecordFault::NoOutput {
                want,
                vout,
                outputs,
            }) => {
                return Err(Refusal::new(
                    Exit::INVALID,
                    "encode",
                    "§8.2d",
                    format!(
                        "input {n} spends output {vout} of {want}, which has {outputs} output(s)"
                    ),
                    format!(
                        "This input's non_witness_utxo is the WHOLE previous transaction, and it \
                         hashes to the input's txid, so it IS that transaction. It has no output \
                         {vout}, so the output this input spends does not exist and no node will \
                         ever accept the transaction. No value supplied with --input-value, and no \
                         witness_utxo, can change that: the record proves the output is not there."
                    ),
                )
                .with_remedy("Re-export the PSBT from the wallet that built it."));
            }
        }
    }
    Ok(())
}

/// What is wrong with an input's `non_witness_utxo` (§8.2d).
///
/// **The one place the §8.2d predicate lives.** `non_witness_utxo_guard` maps
/// the first fault to its refusal; `inspect` maps every fault to its warning
/// (`psbt_findings`). The two cannot drift.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordFault {
    /// The record's hash is not the input's `previous_output.txid`.
    HashMismatch { got: Txid, want: Txid },
    /// The record hashes to the input's txid but has no output at its vout.
    NoOutput {
        want: Txid,
        vout: u32,
        outputs: usize,
    },
}

/// The §8.2d fault of input `n`'s `non_witness_utxo`, if it has one. `None`
/// where there is no record or it is sound.
pub fn record_fault(psbt: &bitcoin::Psbt, n: usize) -> Option<RecordFault> {
    let prev = psbt.inputs.get(n)?.non_witness_utxo.as_ref()?;
    let op = psbt.unsigned_tx.input.get(n)?.previous_output;
    let got = prev.compute_txid();
    if got != op.txid {
        return Some(RecordFault::HashMismatch { got, want: op.txid });
    }
    // E6: the hash matched, so the record IS the previous transaction. If it
    // has no output at this vout the outpoint does not exist, and no
    // witness_utxo or --input-value can make it valid.
    if prev.output.get(op.vout as usize).is_none() {
        return Some(RecordFault::NoOutput {
            want: op.txid,
            vout: op.vout,
            outputs: prev.output.len(),
        });
    }
    None
}

/// Read an input's value from whichever UTXO record the PSBT carries.
///
/// **`non_witness_utxo` is preferred, and the order is the whole point.** Core
/// puts BOTH records on a segwit input — it has since the 2020 fee-attack
/// disclosure — and the two are not equally trustworthy: §8.2d has just hashed
/// the `non_witness_utxo` and matched it to this input's txid, while nothing
/// anywhere has checked the `witness_utxo`. Reading the weaker record while
/// labelling the row `TXID-BOUND` would put an unverified number under a
/// verified heading, which is R6 adversarial I-5 wearing a different hat.
///
/// `None` where neither is present — which §8.2c turns into a requirement to
/// supply the value, and §8.2c's warning into a live one.
pub fn psbt_input_value(psbt: &bitcoin::Psbt, n: usize) -> Option<(u64, ValueSource)> {
    let inp = psbt.inputs.get(n)?;
    let op = psbt.unsigned_tx.input.get(n)?.previous_output;
    if let Some(prev) = &inp.non_witness_utxo {
        if let Some(o) = prev.output.get(op.vout as usize) {
            // Q2: only a record that hashes to the input's txid is TXID-BOUND.
            // A mismatched one still says what the PSBT claims, and no more.
            let src = if prev.compute_txid() == op.txid {
                ValueSource::TxidBound
            } else {
                ValueSource::PsbtClaimed
            };
            return Some((o.value.to_sat(), src));
        }
        // The record is present but has no output at this vout -- so it does
        // NOT describe the outpoint being spent, and falling through to
        // witness_utxo here is fine as long as the LABEL falls through with
        // it. Returning the source alongside the number is what makes that
        // structural.
    }
    inp.witness_utxo
        .as_ref()
        .map(|w: &TxOut| (w.value.to_sat(), ValueSource::PsbtClaimed))
}

/// Which record a PSBT value came from — returned WITH the number, never
/// derived separately.
///
/// **The caller used to pick the label from `non_witness_utxo.is_some()` while
/// this function picked the number.** An adversarial review found the gap: §8.2d
/// hashes the record and matches the txid, but nothing checked that the record
/// has an output at the input's `vout`. A record that matches the txid and is
/// too short falls back to `witness_utxo` for the value — while the caller,
/// seeing `non_witness_utxo` present, labelled it `TXID-BOUND`. An **unverified**
/// number under a **verified** heading, which is the exact defect the three
/// provenance columns exist to prevent, reached through a different door.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueSource {
    /// Read from a `non_witness_utxo` whose hash reproduced the input's txid
    /// **and** which has an output at that vout.
    TxidBound,
    /// Read from a `witness_utxo`, which nothing has checked, or from a
    /// `non_witness_utxo` whose hash is not the input's txid (Q2).
    PsbtClaimed,
}

// ── What `inspect` REPORTS about a PSBT that `encode` refuses ───────────────

/// Is input `n` native SegWit or Taproot, so that signing does not change the
/// txid? Reads the spent scriptPubKey from `witness_utxo`, else from the
/// `non_witness_utxo`'s output at the vout **only if that record hashes to the
/// input's txid**. An input with neither is not native SegWit (mt cannot tell).
pub fn input_is_native_segwit(psbt: &bitcoin::Psbt, n: usize) -> bool {
    let (Some(inp), Some(txin)) = (psbt.inputs.get(n), psbt.unsigned_tx.input.get(n)) else {
        return false;
    };
    if let Some(w) = &inp.witness_utxo {
        return w.script_pubkey.is_witness_program();
    }
    match &inp.non_witness_utxo {
        Some(prev) if prev.compute_txid() == txin.previous_output.txid => prev
            .output
            .get(txin.previous_output.vout as usize)
            .is_some_and(|o| o.script_pubkey.is_witness_program()),
        _ => false,
    }
}

/// The inputs whose txid contribution signing will change: not finalized, and
/// not native SegWit (a legacy or P2SH-wrapped input, whose scriptSig signing
/// fills, or one mt cannot classify).
pub fn provisional_inputs(psbt: &bitcoin::Psbt) -> Vec<usize> {
    (0..psbt.inputs.len())
        .filter(|&n| !input_is_finalized(&psbt.inputs[n]) && !input_is_native_segwit(psbt, n))
        .collect()
}

/// One thing `inspect` says about a PSBT, in `encode`'s guard order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PsbtFinding {
    /// §8.1's condition: some inputs are not finalized.
    NotFinalized {
        unfinalized: Vec<usize>,
        total: usize,
        provisional: Vec<usize>,
    },
    /// §8.2d, a record that is not the transaction the input spends (Q2).
    Mismatch {
        n: usize,
        got: Txid,
        want: Txid,
        vout: u32,
        /// What the PSBT claims for the input, when it says.
        amount: Option<u64>,
    },
    /// §8.2d, a matching record without the spent output (Q3).
    NoOutput {
        n: usize,
        want: Txid,
        vout: u32,
        outputs: usize,
    },
}

/// Everything `inspect` reports about a PSBT, in `encode`'s guard order: the
/// §8.1 condition first, then each input's §8.2d fault in index order. Uses
/// [`record_fault`], the predicate `non_witness_utxo_guard` refuses on.
pub fn psbt_findings(psbt: &bitcoin::Psbt) -> Vec<PsbtFinding> {
    let mut out = Vec::new();
    let unfinalized = unfinalized_inputs(psbt);
    if !unfinalized.is_empty() {
        out.push(PsbtFinding::NotFinalized {
            unfinalized,
            total: psbt.inputs.len(),
            provisional: provisional_inputs(psbt),
        });
    }
    for n in 0..psbt.inputs.len() {
        match record_fault(psbt, n) {
            None => {}
            Some(RecordFault::HashMismatch { got, want }) => out.push(PsbtFinding::Mismatch {
                n,
                got,
                want,
                vout: psbt.unsigned_tx.input[n].previous_output.vout,
                amount: psbt_input_value(psbt, n).map(|(v, _)| v),
            }),
            Some(RecordFault::NoOutput {
                want,
                vout,
                outputs,
            }) => out.push(PsbtFinding::NoOutput {
                n,
                want,
                vout,
                outputs,
            }),
        }
    }
    out
}

// ── §8.2c — require values a PSBT lacks; warn on an UNBOUND legacy input ─────

/// §8.2c: where a UTXO record is absent **from a PSBT**, `mt` requires the
/// operator to supply that input's value, **per input**.
///
/// **The two words "from a PSBT" are load-bearing.** Read without them this
/// clause would refuse a raw transaction with no node, contradicting §8.2e's
/// *"mt never refuses the bytes"*.
pub fn require_psbt_input_values(
    psbt: &bitcoin::Psbt,
    supplied: &[(u32, u64)],
) -> Result<(), Refusal> {
    let missing: Vec<usize> = (0..psbt.inputs.len())
        .filter(|&n| {
            psbt_input_value(psbt, n).is_none() && !supplied.iter().any(|(i, _)| *i as usize == n)
        })
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::INVALID,
        "encode",
        "§8.2c",
        format!(
            "input {} carries no UTXO record and no supplied value",
            missing
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        "A finalized PSBT normally carries every input's UTXO record, so mt \
         computes the fee itself and asks for nothing. This one does not, and \
         without the value §8.2b cannot check that inputs cover outputs or that \
         the fee is not absurd.",
    )
    .with_remedy(
        "Supply it per input: --input-value 0:0.05000000. Or pass the signed transaction as \
         raw hex, and with --parent the transaction that made the coin.",
    ))
}

/// §8.2c's legacy warning — **fires only when the value is bound by NOTHING**,
/// and every clause is derived rather than asserted.
///
/// **It was wrong in six ways at once, and an adversarial review found all of
/// them by building the legacy PSBT nobody had built.** It gated on
/// `witness.is_empty()` — *is this input non-witness* — and never consulted the
/// provenance the caller had already resolved. So:
///
/// 1. It fired on the COMMON legacy path: a PSBT input carrying
///    `non_witness_utxo`, which Core always attaches, which §8.2d hashes and
///    matches. The report printed `TXID-BOUND` for that same input five lines
///    below.
/// 2. Its body said *"This input carries no non_witness_utxo"* about an input
///    that carried one.
/// 3. It said *"You have told mt it holds"* about a number the operator never
///    supplied — it came from the PSBT record.
/// 4. It printed a HARDCODED *"9.01 BTC"* illustration as though it described
///    the numbers on screen.
/// 5. Its fee arithmetic was one input minus **all** outputs, so on any
///    multi-input transaction it saturated to zero and asserted a fee of
///    `0.00000000 BTC` twenty lines above the real `FEE` row.
/// 6. And the inversion was complete: the genuinely unverified case got no
///    warning at all.
///
/// The doc-comment it replaced *already argued* the cost correctly — *"a warning
/// that cries wolf on the normal path has negative value, because it trains the
/// operator to ignore the rare case where it is true"* — and described a
/// provenance test that was never in the code. **Prose asserting more than the
/// code does, inside the very function it describes.**
pub fn legacy_unbound_warning(
    n: usize,
    claimed_sat: u64,
    supplied_by_operator: bool,
    out_total_sat: u64,
    fee_sat: Option<u64>,
) -> Warning {
    let source = if supplied_by_operator {
        "you supplied it with --input-value"
    } else {
        "it came from the PSBT's witness_utxo, which nothing has checked"
    };
    // THE FEE mt ACTUALLY SHOWS, or nothing. A number labelled "the fee" that
    // disagrees with the FEE row is worse than no number: the operator is
    // reading both, twenty lines apart, immediately before cutting steel.
    let fee_line = match fee_sat {
        Some(f) => format!("mt therefore shows a fee of  {}", btc(f)),
        None => "mt cannot show a fee at all: another input's value is unknown too.".to_string(),
    };
    Warning::new(
        format!("input {n} is a legacy (pre-SegWit) input whose value NOTHING has verified."),
        format!(
            "Outputs total                {}   (certain — it is in the transaction)\n\
             Claimed for input {n}          {}   ({source})\n\
             {fee_line}\n\
             \n\
             This input carries no non_witness_utxo, so mt could not bind the \
             value by txid (see 8.2d) — and a LEGACY signature does not commit \
             to the amount either. So a wrong value still produces a perfectly \
             valid transaction, and THE FEE ABSORBS THE ENTIRE DIFFERENCE: every \
             satoshi this input really holds beyond the {} claimed above is paid \
             to a miner, and nothing in Bitcoin rejects it.\n\
             \n\
             Verify the input value out of band before you cut this plate.",
            btc(out_total_sat),
            btc(claimed_sat),
            btc(claimed_sat),
        ),
    )
}

// ── §8.2f — a bearer artifact passed as a command-line argument ──────────────

/// §8.2f: a PSBT, transaction or `mt1` string passed as a command-line
/// argument is **used as given, with a warning** (Brian, Batch 5/5b,
/// 2026-11-29; FIX_mt_argv_1130).
///
/// A finalized transaction is a **bearer** artifact: anyone holding it can
/// broadcast it, exactly like the plate it becomes. As an argument it lands in
/// the shell's history file in plaintext and in `ps` output for every user on
/// the machine. mt no longer refuses it (the refusal was exit 8); it warns,
/// never printing the value, names the private channel and the purge recipe,
/// and gives the verb's normal output and exit code.
///
/// **It is still a CHANNEL on raw argv, and that is forced rather than
/// chosen.** No `mt` verb takes material positionally: the only positional on
/// any verb is the hidden `[-]`, whose `value_parser` admits the literal `-`
/// and nothing else, and a token left in argv would reach clap, whose error
/// would echo it. Hence: **strip every token mt uses as input, hand it to the
/// verb as `--in` content, and give clap what is left.** A classified token
/// that is the value of an option the verb defines stays in argv and is that
/// option's value (engrave I-5); it is warned about and not taken.
pub struct ArgvIntake {
    /// argv with every token mt takes as input removed. This is what clap
    /// parses.
    pub argv: Vec<String>,
    /// The material taken from argv, in argument order, newline-joined: the
    /// bytes the verb reads, as if they had arrived by `--in`. `None` when
    /// nothing was taken.
    pub material: Option<Vec<u8>>,
    /// One entry per warned token, in argument order.
    pub warned: Vec<Warned>,
    /// The verb, when argv[1] is one of [`VERBS`].
    pub verb: Option<String>,
    /// (position, characters) of the first token taken as input: what the
    /// encode §10.10 refusal names.
    pub first_taken: Option<(usize, usize)>,
    /// §3.3 / ruling S5: the call holds a warned positional and a later one
    /// that was not warned (a continuation group), so a reader refusal (2)
    /// is followed by the quote-them-as-one-argument line.
    pub quote_remedy: bool,
}

/// What a warned token is, for the channel line it earns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarnKind {
    /// An mt1 string, an elided chunk, or an `mt1` prefix of any length.
    Mt1,
    /// A raw transaction or a PSBT.
    Transaction,
}

/// One warned argument. The value is never kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warned {
    /// Position in the raw command line (argv[0] is 0).
    pub n: usize,
    /// `chars().count()` of the whole raw token.
    pub len: usize,
    pub kind: WarnKind,
    /// Stripped from argv and handed to the verb as input (so "taken" once
    /// the call is read); false for the value of an option.
    pub handed: bool,
    /// The long option whose value this token is, when it is one.
    pub option: Option<String>,
}

/// The reading verbs, whose positionals `mt1_prefixed` also judges.
fn reads_mt1(verb: Option<&str>) -> bool {
    matches!(verb, Some("decode" | "verify" | "inspect" | "repair"))
}

/// Compute the intake from raw argv. **Runs before clap**, and does not parse
/// beyond naming each token's role. `value_options` is the typed verb's list
/// of long options that take a value (read from its clap definition), and
/// `prefixed` is `cli::mt1_prefixed`.
pub fn argv_intake(
    args: &[String],
    value_options: &[String],
    prefixed: fn(&str) -> bool,
) -> ArgvIntake {
    #[derive(Clone, PartialEq)]
    enum Role {
        Verb,
        Option,
        /// The value of this option (the next token, or the `=` part).
        Value(String),
        Positional,
        Dash,
    }
    let verb = args.get(1).filter(|a| VERBS.contains(&a.as_str())).cloned();
    let reading = reads_mt1(verb.as_deref());
    let takes_value = |name: &str| verb.is_some() && value_options.iter().any(|o| o == name);

    let mut roles: Vec<Role> = Vec::with_capacity(args.len());
    let mut pending: Option<String> = None;
    for (i, a) in args.iter().enumerate() {
        let role = if i == 0 {
            Role::Option // argv[0] is never judged
        } else if let Some(opt) = pending.take() {
            Role::Value(opt)
        } else if i == 1 && verb.is_some() {
            Role::Verb
        } else if a == "-" {
            Role::Dash
        } else if a.starts_with("--") {
            match a.split_once('=') {
                Some((name, _)) if takes_value(name) => Role::Value(name.to_string()),
                Some(_) => Role::Option,
                None => {
                    if takes_value(a) {
                        pending = Some(a.clone());
                    }
                    Role::Option
                }
            }
        } else if a.starts_with('-') {
            Role::Option
        } else {
            Role::Positional
        };
        roles.push(role);
    }

    // Pass 1: which tokens warn, and which of them mt takes.
    let mut warned: Vec<Warned> = Vec::new();
    // For each token: Some(input form) when it goes to the verb as input.
    let mut taken: Vec<Option<String>> = vec![None; args.len()];
    let mut flag_kept: Vec<Option<String>> = vec![None; args.len()];
    for (i, a) in args.iter().enumerate().skip(1) {
        let carrier = match roles[i] {
            Role::Verb | Role::Dash => None,
            _ => argv_carrier(a),
        };
        match (&roles[i], carrier) {
            (Role::Value(opt), Some(c)) => warned.push(Warned {
                n: i,
                len: a.chars().count(),
                kind: kind_of(c),
                handed: false,
                option: Some(opt.clone()),
            }),
            (Role::Value(_), None) => {}
            (_, Some(c)) => {
                let (flag, value) = split_flag_value(a);
                // `--in=<material>` on a flag that takes no value: the
                // material goes and the FLAG stays, so clap sees what
                // `--in <material>` leaves it. `in=<material>` (no `--`) is no
                // flag clap knows: the whole token goes.
                if let Some(flag) = flag.filter(|f| f.starts_with("--")) {
                    flag_kept[i] = Some(flag.to_string());
                }
                taken[i] = Some(admitted_form(c, value));
                warned.push(Warned {
                    n: i,
                    len: a.chars().count(),
                    kind: kind_of(c),
                    handed: true,
                    option: None,
                });
            }
            (Role::Positional, None) if reading && prefixed(a) => {
                taken[i] = Some(a.clone());
                warned.push(Warned {
                    n: i,
                    len: a.chars().count(),
                    kind: WarnKind::Mt1,
                    handed: true,
                    option: None,
                });
            }
            _ => {}
        }
    }

    // Pass 2 (decode, verify, inspect, repair): once any token is taken, every
    // positional except a bare `-` is a line of the one set (S3, S5).
    let any_handed = warned.iter().any(|w| w.handed);
    let mut quote_remedy = false;
    if reading && any_handed {
        let first_warned_positional =
            (1..args.len()).find(|&i| roles[i] == Role::Positional && taken[i].is_some());
        for i in 1..args.len() {
            if roles[i] == Role::Positional && taken[i].is_none() {
                taken[i] = Some(args[i].clone());
                if first_warned_positional.is_some_and(|f| i > f) {
                    quote_remedy = true;
                }
            }
        }
    }

    let mut kept: Vec<String> = Vec::with_capacity(args.len());
    let mut lines: Vec<String> = Vec::new();
    for (i, a) in args.iter().enumerate() {
        match (&taken[i], &flag_kept[i]) {
            (Some(form), flag) => {
                if let Some(f) = flag {
                    kept.push(f.clone());
                }
                lines.push(form.clone());
            }
            _ => kept.push(a.clone()),
        }
    }
    let first_taken = (1..args.len())
        .find(|&i| warned.iter().any(|w| w.n == i && w.handed))
        .map(|i| (i, args[i].chars().count()));
    ArgvIntake {
        argv: kept,
        material: (!lines.is_empty()).then(|| lines.join("\n").into_bytes()),
        warned,
        verb,
        first_taken,
        quote_remedy,
    }
}

fn kind_of(c: Carrier) -> WarnKind {
    match c {
        Carrier::Transaction => WarnKind::Transaction,
        Carrier::Mt1 | Carrier::ElidedMt1 => WarnKind::Mt1,
    }
}

const WARNING_HEAD: &str = "warning: argument";

/// The stderr block for a call that warned (FIX_mt_argv_1130 §3 items 5, 6):
/// every warning, in argument order, then once the channel header and one line
/// per warned kind (sorted, deduplicated), a blank line, the purge block for
/// `argv`'s surface and one blank line. `reading` is true when the call went
/// on to read what it took (the "taken" endings); false for a clap error, a
/// UTF-8 refusal, a call with no verb or a refusal before any read.
pub fn warning_block(
    warned: &[Warned],
    verb: Option<&str>,
    argv: &[String],
    reading: bool,
) -> String {
    if warned.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    let mut channels: Vec<String> = Vec::new();
    for w in warned {
        let ending = if reading && w.handed {
            if verb == Some("encode") {
                "It was taken as transaction or PSBT input."
            } else {
                "It was taken as mt1 input."
            }
        } else {
            match w.kind {
                WarnKind::Mt1 => {
                    "It was not taken as mt1 input; the channel below names what reads it."
                }
                WarnKind::Transaction => {
                    "It was not taken as a transaction or PSBT; the channel below names what reads it."
                }
            }
        };
        out.push_str(&format!(
            "{WARNING_HEAD} {} ({} characters) looks like a bearer string (a signed \
             transaction, a PSBT or an mt1 string); it is now in your shell history. {ending}\n",
            w.n, w.len
        ));
        channels.push(match w.kind {
            WarnKind::Mt1 => {
                let v = match verb {
                    Some(v) if reads_mt1(Some(v)) => v,
                    _ => "decode",
                };
                format!("mt {v} --in FILE   (or mt {v} < FILE)")
            }
            WarnKind::Transaction => {
                if verb == Some("verify") && w.option.as_deref() == Some("--transaction") {
                    "mt verify --transaction FILE --in SET   (or mt verify --transaction FILE < SET)"
                        .to_string()
                } else {
                    "mt encode --in FILE   (or mt encode < FILE)".to_string()
                }
            }
        });
    }
    channels.sort();
    channels.dedup();
    out.push_str("  Use a private channel next time:\n");
    for c in &channels {
        out.push_str(&format!("        {c}\n"));
    }
    out.push('\n');
    for l in crate::refusal::purge_block(&purge_surface(argv)).lines() {
        out.push_str(&format!("  {l}\n"));
    }
    out.push('\n');
    out
}

/// The line that follows a reader refusal (2) when the call held a warned
/// positional and a later one that was not (ruling S5).
pub fn quote_remedy_line(verb: &str) -> String {
    format!(
        "if these are groups of one string, quote them as one argument: mt {verb} '<group> <group> …'\n"
    )
}

/// `mt`'s verbs: the allowlist the pre-clap guards name a refusal after, and
/// the only words a purge recipe may carry besides `mt`. ONE list for both
/// guards, so a new verb cannot reach one and miss the other (`repair` was
/// added 2026-11-28, `SPEC_mt_v0_1.md` decision 1f).
pub const VERBS: [&str; 5] = ["encode", "decode", "verify", "inspect", "repair"];

/// §10.10, T22 (I24): the command line is read as text, so every argument must
/// be valid UTF-8.
///
/// The standard `env::args` iterator PANICS on a non-UTF-8 argument (exit 101,
/// a backtrace pointing into the standard library). This takes the raw `OsString`s instead
/// and refuses the first bad one BY POSITION, exit 64 (decided by the caller),
/// AFTER `argv_intake` has inspected the lossy argv (X2), so bearer
/// material beside a bad argument still gets its purge recipe.
///
/// argv[0] (the program path) is converted lossily and never refused: it is not
/// an argument the holder typed, and clap's name is fixed to `mt`. Arguments
/// 1.. are converted with `OsString::into_string`; only the FIRST failure is
/// reported. The refusal never prints the argument, lossy or otherwise, so a
/// bearer value next to a bad argument is not echoed.
pub fn utf8_argv_guard(args: Vec<std::ffi::OsString>) -> Result<Vec<String>, Refusal> {
    let mut out: Vec<String> = Vec::with_capacity(args.len());
    for (n, a) in args.into_iter().enumerate() {
        if n == 0 {
            out.push(a.to_string_lossy().into_owned());
            continue;
        }
        match a.into_string() {
            Ok(s) => out.push(s),
            Err(_) => {
                // The verb as `argv_intake` chooses it: argv[1] if it is
                // valid UTF-8 and one of the verbs, otherwise `encode`.
                let verb = out
                    .get(1)
                    .filter(|v| VERBS.contains(&v.as_str()))
                    .cloned()
                    .unwrap_or_else(|| "encode".to_string());
                return Err(Refusal::new(
                    Exit::USAGE,
                    verb,
                    "§10.10",
                    format!("argument {n} is not valid UTF-8"),
                    format!(
                        "mt reads its command line as text, and argument {n} holds bytes that \
                         are not UTF-8. mt reads nothing until every argument is text, and it \
                         does not print the argument back."
                    ),
                )
                .with_remedy(
                    "If the argument is a file name, rename the file or make a link to it \
                     under a UTF-8 name, and pass that name instead. For a new file or other argument, retype the value in UTF-8.",
                ));
            }
        }
    }
    Ok(out)
}

/// The command a purge recipe matches on: `mt`, plus the verb only if one
/// of [`VERBS`] was typed as argv[1] (see `argv_intake`). Shared with
/// `cli::clap_error_text`, whose recipe has to match the same history line.
pub fn purge_surface(args: &[String]) -> String {
    match args.get(1).filter(|a| VERBS.contains(&a.as_str())) {
        Some(v) => format!("mt {v}"),
        None => "mt".to_string(),
    }
}

/// What a raw argv token carries, as §8.2f classifies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Carrier {
    /// A PSBT (base64) or a raw transaction (hex).
    Transaction,
    /// An mt1 string, by its prefix (`mt1`, or the `1` misread as `l`/`i`).
    Mt1,
    /// A bare run of bech32 symbols long enough to be an elided mt1 chunk.
    ElidedMt1,
}

/// `--flag=value` splits into (`Some("--flag")`, `value`), and so does
/// `name=value` with no `--` (`in=<x>`, `-i=<x>`: a name of a letter and up
/// to 31 letters, digits, `-` or `_`), since an operator who drops the dashes
/// still pasted the material after the `=` (L1 review r1 C1). Anything else
/// is (`None`, the whole token). The value is where the material would be, so
/// it is what is classified.
pub fn split_flag_value(a: &str) -> (Option<&str>, &str) {
    if let Some(i) = a.find('=') {
        let name = &a[..i];
        let bare = name.trim_start_matches('-');
        let named = name.starts_with("--")
            || (name.len() - bare.len() <= 1
                && bare.len() <= 32
                && bare.starts_with(|c: char| c.is_ascii_alphabetic())
                && bare
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        if named {
            return (Some(name), &a[i + 1..]);
        }
    }
    (None, a)
}

/// The dash family an operator's keyboard, word processor or chat window
/// puts where a `-` was meant: `-`, U+2010..U+2015 (hyphen, non-breaking
/// hyphen, figure dash, en and em dash, horizontal bar), U+2212 minus, and
/// the small and full-width hyphen-minus.
fn is_dash(c: char) -> bool {
    matches!(
        c,
        '-' | '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{FE63}' | '\u{FF0D}'
    )
}

/// The Unicode format (`Cf`) characters a paste carries invisibly: the soft
/// hyphen, the Arabic letter mark, the Mongolian vowel separator, the zero
/// width space and joiners and the direction marks, the word joiner and
/// invisible operators, the isolates, and the byte-order mark.
fn is_format(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206F}'
            | '\u{FEFF}'
    )
}

/// What a paste wraps a string in or leaves after it: quotes (straight and
/// typographic), backticks, brackets, and sentence punctuation.
fn is_edge(c: char) -> bool {
    matches!(
        c,
        '\'' | '"'
            | '`'
            | '\u{2018}'
            | '\u{2019}'
            | '\u{201C}'
            | '\u{201D}'
            | '('
            | ')'
            | '['
            | ']'
            | '<'
            | '>'
            | '.'
            | ','
            | ';'
            | ':'
    )
}

/// The candidate as §8.2f reads it: every whitespace character, format
/// character and dash removed, then a leading and trailing run of edge
/// punctuation trimmed. Wider than the reader on purpose (`read_strings`
/// strips whitespace only, and not `-`): the guard has to catch what an
/// operator copies, not only what mt prints. Case is kept: the PSBT stem is
/// case-sensitive, and the mt1 arms lowercase for themselves.
fn squash(v: &str) -> String {
    v.chars()
        .filter(|c| !c.is_whitespace() && !is_format(*c) && !is_dash(*c))
        .collect::<String>()
        .trim_matches(is_edge)
        .to_string()
}

/// Groups of one length with the last no longer (or none, or one).
fn even(groups: &[usize]) -> bool {
    match groups.split_last() {
        None => true,
        Some((last, rest)) => {
            rest.windows(2).all(|w| w[0] == w[1]) && rest.first().is_none_or(|n| last <= n)
        }
    }
}

/// The raw value's groups: split at whitespace and dashes, each trimmed of
/// edge punctuation, format characters dropped.
fn groups(v: &str) -> impl Iterator<Item = String> + '_ {
    v.split(|c: char| c.is_whitespace() || is_dash(c))
        .map(|g| {
            g.chars()
                .filter(|c| !is_format(*c))
                .collect::<String>()
                .trim_matches(is_edge)
                .to_string()
        })
        .filter(|g| !g.is_empty())
}

/// I2: is the raw value laid out as mt prints an elided chunk or an operator
/// copies one? Each line unbroken, or split at whitespace or dashes into
/// groups of one length with the last no longer. Prose has ragged words.
fn laid_out_as_a_chunk(v: &str) -> bool {
    v.lines()
        .all(|line| even(&groups(line).map(|g| g.chars().count()).collect::<Vec<_>>()))
}

/// L1 review r2 I-2: the same rule for a value holding `mt1` strings. A new
/// string starts at each group that begins `mt1` (or `mtl`/`mti`), a group
/// that IS the prefix is not counted (`mt1 p9h8 …`), and each string's groups
/// must be even. A set grouped on one line passes; `mt1-plates-scanned-…`
/// and `MTL quarterly payment …` are ragged and do not.
fn laid_out_as_strings(v: &str) -> bool {
    let mut strings: Vec<Vec<usize>> = Vec::new();
    for g in groups(v) {
        let lower = g.to_ascii_lowercase();
        let starts = ["mt1", "mtl", "mti"].iter().any(|p| lower.starts_with(p));
        if starts || strings.is_empty() {
            strings.push(Vec::new());
        }
        if starts && g.chars().count() == 3 {
            continue;
        }
        if let Some(last) = strings.last_mut() {
            last.push(g.chars().count());
        }
    }
    strings.iter().all(|s| even(s))
}

/// L1 review r2 I-1: does a value the operator typed carry a bearer-dense
/// run? With every character but ASCII letters and digits removed, 37 or
/// more remain (bech32 plus the confusables `1`, `b`, `i`, `o` is every
/// letter and digit), or 100 or more hex digits. Such a value is never
/// printed in mt's own messages, whatever separates its groups.
pub fn dense_value(v: &str) -> bool {
    v.chars().filter(char::is_ascii_alphanumeric).count() >= 37
}

/// How mt's own messages show a value typed for `flag`: `None` to print it
/// as typed, or *the `--in` value (argument 3, 85 characters)* for a
/// [`dense_value`], numbered in the process's own command line (where it was
/// typed, so the toolkit's numbers are its own).
pub fn dense_name(flag: &str, v: &str) -> Option<String> {
    if !dense_value(v) {
        return None;
    }
    let argv: Vec<String> = std::env::args_os()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let n = v.chars().count();
    let joined = format!("{flag}={v}");
    let at = argv
        .iter()
        .enumerate()
        .skip(1)
        .find(|(i, a)| {
            **a == joined || (a.as_str() == v && argv.get(i - 1).is_some_and(|f| f == flag))
        })
        .or_else(|| {
            argv.iter()
                .enumerate()
                .skip(1)
                .find(|(_, a)| a.as_str() == v)
        })
        .map(|(i, _)| i);
    Some(match at {
        Some(i) => format!("the {flag} value (argument {i}, {n} characters)"),
        None => format!("the {flag} value ({n} characters)"),
    })
}

/// How the legend shows `--from`, `--to` or `--to-label` (§8.2f): the
/// operator's own words, so a label is printed as typed unless it is a
/// [`dense_value`] **and** holds a word (split at whitespace and dashes) of
/// 16 or more letters and digits, punctuation removed, that is not a hex id
/// under 100 digits. Prose has no such word and a fingerprint or wallet id is
/// hex. The one bearer shape it prints is a chunk split into ragged groups
/// of under 16 by spaces or dashes, which §8.2f states.
pub fn shown_label(flag: &str, v: &str) -> String {
    let bearer_word = v.split(|c: char| c.is_whitespace() || is_dash(c)).any(|w| {
        let a: String = w.chars().filter(char::is_ascii_alphanumeric).collect();
        a.len() >= 16 && !(a.len() < 100 && a.chars().all(|c| c.is_ascii_hexdigit()))
    });
    match dense_name(flag, v) {
        Some(named) if bearer_word => named,
        _ => v.to_string(),
    }
}

/// [`dense_name`] for a path, falling back to its display.
pub fn shown_path(flag: &str, p: &std::path::Path) -> String {
    let v = p.to_string_lossy();
    dense_name(flag, &v).unwrap_or_else(|| p.display().to_string())
}

/// What `--allow-argv-secret` hands the verb for an admitted token: the bytes
/// `--in` would have read. A transaction is squashed (whitespace, dashes and
/// edge punctuation mean nothing in hex or base64). An mt1 string keeps its
/// line structure, with a dash or a piece's edge punctuation read as the
/// space it stands for and a format character dropped, so `read_strings`
/// splits and strips it exactly as it does a file.
pub fn admitted_form(carrier: Carrier, value: &str) -> String {
    match carrier {
        Carrier::Transaction => squash(value),
        Carrier::Mt1 | Carrier::ElidedMt1 => value
            .chars()
            .filter(|c| !is_format(*c))
            .map(|c| if is_dash(c) || is_edge(c) { ' ' } else { c })
            .collect::<String>()
            .trim()
            .to_string(),
    }
}

/// Recognise the shapes §8.2f is about, and nothing else, in a RAW argv token.
///
/// Deliberately narrow: a false positive here refuses a legitimate flag value.
/// What it does not name reaches clap, whose errors `cli::clap_error_text`
/// replaces so that no argument value is printed (L1 review r1 C1): this is
/// the refusal and the `--allow-argv-secret` admission, not the only thing
/// between a bearer string and stderr.
///
/// **`mt1` strings belong here, and the siblings are exactly why they are easy
/// to miss.** `md verify <STRINGS>…` and `mk verify [MK1_STRINGS]…` both take
/// their material positionally — but `md1`/`mk1` are watch-only public material,
/// where a leak costs privacy, while an `mt1` set is the engraved transaction
/// itself, where it costs the money. Same shape, different hazard class, and an
/// operator carrying the habit across reaches for it first.
///
/// **ONE normalisation, here, for both callers** (F-274, widened by C2 and by
/// the L1 review's C1): the value of a `--flag=value` or `name=value` token,
/// squashed of whitespace, format characters and dashes, edge punctuation
/// trimmed. `argv_intake` calls this on the raw
/// token, so they cannot disagree about what a candidate is.
pub fn argv_carrier(a: &str) -> Option<Carrier> {
    const ALPHABET: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    let bech32 = |s: &str| s.chars().all(|c| ALPHABET.contains(c));
    // The reader's confusables (`read_strings::candidates_for`): `1` and `i`
    // read as `l`, `o` as `0`, `b` as `6` or `8`. At most 4 to a piece, BCH's
    // t: a piece needing more is past correction, and the cap is what keeps a
    // long `mt1…` file name out (`…-copy-for-the-bank-box` carries 7).
    let mt1_piece = |s: &str| {
        let s = s.trim_matches(is_edge);
        s.chars()
            .all(|c| ALPHABET.contains(c) || matches!(c, '1' | 'b' | 'i' | 'o'))
            && s.chars()
                .filter(|c| matches!(c, '1' | 'b' | 'i' | 'o'))
                .count()
                <= 4
    };
    let value = split_flag_value(a).1;
    let s = squash(value);
    if s.starts_with(crate::input::PSBT_BASE64_STEM) {
        return Some(Carrier::Transaction);
    }
    // An mt1 string: the bearer artifact in the form an operator has typed off
    // steel. The shortest real one measured is 83 characters.
    //
    // **THE CHARSET TEST IS NOT OPTIONAL, and leaving it out refused a
    // legitimate input.** `mt verify --in mt1-2026-08-23-cold-storage-transfer.txt`
    // is a recovery-path invocation with a perfectly sensible FILENAME — 40
    // characters, beginning `mt1` — and a length-and-prefix rule called it a
    // bearer leak, with a verdict line stating something false about what the
    // operator had done. **An over-correction that blocks a valid path is worse
    // than the silence it replaced**, because it stops someone who is doing
    // everything right, at the moment they are trying to recover money.
    //
    // A real mt1 string is `mt1` followed by bech32 symbols and NOTHING else.
    // `.`, `/` and `_` are outside that alphabet (and `-` is squashed out above,
    // which that filename survives: its `.`, `o` and `1`s are still there), and
    // `1`, `b`, `i` and `o` are absent from it too, because they are
    // confusable when engraved. `mtl`/`mti` are the `1` misread, which
    // `read_strings` repairs, so the guard reads them as the prefix as well.
    //
    // A token may hold SEVERAL strings -- the whole set quoted as one argument,
    // or lines pasted with their newlines -- so it is split at each `mt1`, as
    // `read_strings` splits a line. Every piece must be bech32 or the reader's
    // confusables (at most 4), once its own edge punctuation is trimmed: `S, S`
    // is two strings (L1 review r1 C1). The filename above stays out: its `.`
    // is inside a piece.
    let mut lower = s.to_ascii_lowercase();
    if lower.starts_with("mtl") || lower.starts_with("mti") {
        lower.replace_range(2..3, "1");
    }
    let mut pieces = lower.split("mt1");
    let head = pieces.next().unwrap_or("");
    let bodies: Vec<&str> = pieces.collect();
    if head.is_empty()
        && bodies.iter().all(|b| mt1_piece(b))
        && bodies.iter().any(|b| b.trim_matches(is_edge).len() >= 37)
        && laid_out_as_strings(value)
    {
        return Some(Carrier::Mt1);
    }
    if bech32(head) && bodies.iter().all(|b| bech32(b)) {
        if bodies.iter().any(|b| b.len() >= 37) && (!head.is_empty() || laid_out_as_strings(value))
        {
            return Some(Carrier::Mt1);
        }
        // AN ELIDED CHUNK (C2): `--elide-prefix` prints strings 2..n without
        // `mt1` and the 8 invariant header symbols, so what is left is the
        // 3-symbol index, the payload and the 13-symbol checksum, 76 symbols
        // for a full 40-byte chunk -- and no prefix to recognise. mt takes NO
        // material positionally, so the rule can be a shape rule:
        //
        //   37 or more symbols, ALL bech32, and NOT all hex.
        //
        // - 37 is the mt1 arm's body threshold. Every chunk but a set's last
        //   carries at least 21 payload bytes (§3b's balanced split), so its
        //   elided form is at least 3 + 34 + 13 = 50 symbols and always
        //   caught. A LAST chunk can be shorter (down to 18 symbols for a
        //   1-byte remainder); below 37 it holds at most 12 bytes of a
        //   transaction, which is not a bearer artifact on its own, and any
        //   other chunk on the same command line still refuses the whole
        //   invocation.
        // - "All bech32" is the false-positive filter, and a strong one: `1`,
        //   `b`, `i`, `o`, `.`, `/`, `_`, `:` and every other character a
        //   path, a number, an `INDEX:AMOUNT` or a sentence is made of are
        //   outside it. Any HRP'd bech32 string (md1, mk1, ms1, bc1) carries a
        //   `1`, so another format's string is never taken for an elided mt1
        //   chunk.
        // - "Not all hex" keeps a txid or a fingerprint out (§10.10's
        //   business, not §8.2f's). A 37+ symbol chunk that happens to be all
        //   hex has probability (15/32)^37, below 1e-12.
        //
        // - LAID OUT AS A CHUNK (L1 review r1 I2): each line unbroken, or
        //   groups of one length with the last no longer. "the rent and the
        //   tax payment due next week sent at dawn" is 44 letters with no `b`,
        //   `i`, `o` or `1`, and a `--to-label` of it was refused; its words
        //   are ragged, a chunk's groups are not.
        //
        // No confusables here: with no prefix to anchor it, accepting them
        // would accept every lowercase word. What this leaves (an elided chunk
        // with a misread in it) reaches clap, which does not echo it.
        if head.len() >= 37
            && !head.chars().all(|c| c.is_ascii_hexdigit())
            && (!bodies.is_empty() || laid_out_as_a_chunk(value))
        {
            return Some(if bodies.is_empty() {
                Carrier::ElidedMt1
            } else {
                Carrier::Mt1
            });
        }
    }
    let body = s.strip_prefix("0x").unwrap_or(&s);
    // A raw transaction is at least a version, a counted input, an output and a
    // locktime; nothing legitimate on mt's command line is 100+ hex characters.
    // Of EITHER parity (L1 review r1 C1): one character lost in the copy is
    // still the transaction, and clap echoed it.
    (body.len() >= 100 && body.chars().all(|c| c.is_ascii_hexdigit()))
        .then_some(Carrier::Transaction)
}

// ── F-260 — WORDS DERIVED FROM THE MODE, not from the rule's name ────────────

/// What a measured mode actually grants, as a clause: *"grant read to group and
/// others"*, *"grant write to the group"*, *"grant read and write to the group
/// and read to others"*.
///
/// **Both of mt's mode messages were hard-coded to a rule's NAME**, and the rule
/// they named was not even mt's: the refusal said *"grant read to group or
/// others"* and the warning said *"grant read to group **and** others"*, while
/// mt's mask is `0o077`. At mode **0620** both are false -- `0620 & 0o044 == 0`,
/// so no read bit is set outside the owner -- and the warning's spelling is
/// false twice over, because 0620 grants nothing to `other` at all. A false
/// statement of fact inside a refusal teaches an operator to stop reading them.
///
/// mt is right to refuse 0620. Its reason is a different one, and it is the
/// reason mt's mask is wider than me's: someone who can WRITE the file can alter
/// the strings between here and the plate.
///
/// **This vocabulary is NOT in the shared crate**, and that is measured rather
/// than assumed: `observation.rs` shipped F-259's half of its stated argument --
/// a payload-kind type -- and not F-260's, so there is nothing there that turns
/// an observed mode into words. `me`'s own refusal still hard-codes *"grant read
/// to group or others"*, which is true for `me`'s `0o044` and false for mt's
/// `0o077`. Hoisting this is F-276, owned by the crate's next version.
///
/// Total by construction, including the `0o077 == 0` case the call sites never
/// reach, so it cannot be the thing that panics on a funds path.
pub fn mode_grants(mode: u32) -> String {
    fn bits(b: u32) -> String {
        let mut v = Vec::new();
        if b & 0o4 != 0 {
            v.push("read");
        }
        if b & 0o2 != 0 {
            v.push("write");
        }
        if b & 0o1 != 0 {
            v.push("execute");
        }
        match v.len() {
            0 => String::new(),
            1 => v[0].to_string(),
            2 => format!("{} and {}", v[0], v[1]),
            _ => format!("{}, {} and {}", v[0], v[1], v[2]),
        }
    }
    let group = (mode >> 3) & 0o7;
    let other = mode & 0o7;
    match (group, other) {
        (0, 0) => "grant nothing to group or others".to_string(),
        (g, o) if g == o => format!("grant {} to group and others", bits(g)),
        (g, 0) => format!("grant {} to the group", bits(g)),
        (0, o) => format!("grant {} to others", bits(o)),
        (g, o) => format!("grant {} to the group and {} to others", bits(g), bits(o)),
    }
}

/// The mode grants READ outside the owner. `me`'s whole mask; one bit of mt's.
pub fn grants_read(mode: u32) -> bool {
    mode & 0o044 != 0
}

/// The mode grants WRITE outside the owner — the half `0o044` cannot see, and
/// the reason mt refuses a destination `me` permits.
pub fn grants_write(mode: u32) -> bool {
    mode & 0o022 != 0
}

// ── §8.2g — a source file readable by anyone but its owner ───────────────────

/// §8.2g: **warn loudly** — never refuse — when the source file's mode has any
/// group or other bit set.
///
/// It works in more cases than "a named file", which was worth checking: with
/// `mt encode < tx.psbt` an `fstat` on fd 0 still returns the underlying file's
/// mode, so the redirect form is checkable too. Piped input gives a FIFO and
/// typed input gives no file — in both, the permissions are **unknown** rather
/// than silently skipped.
/// Non-POSIX platforms: SAY that the check did not happen.
///
/// There are no `0o077` mode bits to inspect here, so §8.2g cannot run. The
/// first version of this arm returned `None` -- the same thing the unix arm
/// returns when it cannot stat the source -- and that was wrong in a way worth
/// naming: on unix, `None` means "this input has no mode to read" (a pipe, a
/// terminal), which is genuinely nothing to report. On Windows it would have
/// meant "mt did not look", rendered identically to "mt looked and it was
/// fine". Silence that is indistinguishable from an all-clear is the failure
/// mode this whole module exists to avoid.
///
/// So it warns, every run, and states the mechanism rather than the caution.
/// The real check here is an NTFS ACL inspection, not a mode mask -- different
/// work than a cfg arm, tracked in design/FOLLOWUPS.md.
///
/// Every other refusal and warning mt makes is platform-independent and
/// unaffected; this is the ONE check that does not run here.
#[cfg(not(unix))]
pub fn file_mode_warning(path: Option<&std::path::Path>, flag: &str) -> Option<Warning> {
    let what = match path {
        Some(_) => format!("the {flag} file"),
        None => "the redirected input".to_string(),
    };
    Some(Warning::new(
        "file permissions were NOT checked on this platform.",
        format!(
            "On Unix, mt reads the source's mode and warns loudly when a PSBT is \
             readable by anyone but its owner (SPEC 8.2g). That check inspects \
             POSIX `0o077` bits, which do not exist on Windows, so it did not \
             run against {what}.\n\nNothing is known either way: the file may be \
             perfectly restricted, or readable by every account on this machine. \
             Check its permissions yourself before treating this transaction as \
             private. Every OTHER check mt makes ran normally."
        ),
    ))
}

#[cfg(unix)]
pub fn file_mode_warning(path: Option<&std::path::Path>, flag: &str) -> Option<Warning> {
    use std::os::unix::io::AsRawFd;

    let (md, label) = match path {
        // §6j J9: a file is named by its flag, never by its path.
        Some(p) => (std::fs::metadata(p).ok()?, format!("the {flag} file")),
        None => {
            let f = std::io::stdin();
            let md = std::fs::File::from(
                // SAFETY: borrowed, not owned -- into_raw_fd would close stdin.
                unsafe { std::os::unix::io::BorrowedFd::borrow_raw(f.as_raw_fd()) }
                    .try_clone_to_owned()
                    .ok()?,
            )
            .metadata()
            .ok()?;
            (md, "the redirected input file".to_string())
        }
    };
    // THE MECHANISM IS THE SHARED CRATE'S; THE MASK STAYS HERE (P1 row 9).
    //
    // `fd::mode_of` returns the raw `mode & 0o777`, or `None` for a character
    // device -- a terminal and `/dev/null` persist nothing, so neither can leak,
    // and `/dev/null` is 0666, so a mode-only test would report the most
    // ordinary redirect there is.
    //
    // **IT REPLACES AN `is_file()` KEYING THAT THIS FILE ALREADY RECORDED AS
    // FALSE.** The old code skipped anything that was not a regular file,
    // saying "a FIFO or a TTY is not a file whose mode means anything here" --
    // and §8.2h's comment, a few dozen lines below, records the measurement that
    // contradicts it: a NAMED fifo carries a mode (`mkfifo` gives 0666) and a
    // third party reading it really does receive the bytes. The ANONYMOUS pipe
    // behind `|` has no name, so nobody can open it: Linux gives it 0600 and
    // passes the mode test, macOS gives 0660 with st_nlink 0 and io-lib exempts it. The
    // correction was made to the refusal at R0 round 0 and never to the warning
    // that shares its mask; this is that ruling reaching its second site.
    //
    // `0o077` -- every group and other bit, not just the read ones -- is mt's
    // OWN policy and stays at this call site, exactly as `me` keeps `0o044` at
    // `crates/me-cli/src/main.rs:1093`. The crate publishes no disqualifying
    // mask precisely so adoption cannot settle that disagreement by accident.
    let mode = mnemonic_io_lib::fd::mode_of(&md)?;
    if mode & 0o077 == 0 {
        return None;
    }
    // F-260: the sentence is BUILT FROM THE MODE. At 0620 the shipped wording
    // -- "grant read to group and others" -- was false about the permission and
    // false about which classes hold it, and the hazard sentence below claimed
    // a read nobody outside the owner has.
    let hazard = match (grants_read(mode), grants_write(mode)) {
        (true, true) => {
            "Anyone who can read this file can broadcast it — and \
             anyone who can write it could have changed the transaction before \
             mt read it."
        }
        (true, false) => "Anyone who can read this file can broadcast it.",
        (false, true) => {
            "Nobody outside its owner can READ it — but the bits \
             that are set let them CHANGE it, and this file is what mt just read \
             the transaction from."
        }
        (false, false) => {
            "The bits that are set grant neither read nor write; \
             mt warns on any group or other bit, because the ones it cannot \
             name today are the ones a later chmod widens."
        }
    };
    Some(Warning::new(
        format!(
            "{label} is mode {mode:04o} — its permissions {}.",
            mode_grants(mode)
        ),
        format!(
            "A finalized transaction is BEARER. {hazard} It is exactly as \
         dangerous as the plate.\n\nWHAT THIS DID NOT CHECK (F-252): only the file's own mode was \
         measured. If a directory above it denies search to others — a 0700 home \
         directory does — then nobody else can open it today, and this warning is \
         about a mode that becomes dangerous the moment the file is moved, copied \
         or its parent relaxed.\n\nIt also says nothing about who read the file \
         BEFORE now, nor about backups. It is the check that is available, not a \
         guarantee."
        ),
    ))
}

/// §8.2h — refuse when stdout is a **world-readable file**.
///
/// §8.2g's other half, ruled 2026-08-24 from the Goal 1 journey walk (F-244).
/// `mt` warned in detail that the INPUT file was readable by others and then
/// wrote the strings -- *the engraving itself* -- to a file it never mentioned
/// again.
///
/// **WARN ON INPUT, REFUSE ON OUTPUT.** An input file's exposure has already
/// happened, so refusing to read it prevents nothing and blocks the operator's
/// work. An output file's exposure is one `write` away, so declining to create
/// it badly is the whole remedy. You warn about damage done and refuse damage
/// you are about to do.
///
/// **KEYED ON MODE BITS, NOT ON `is_file()`** -- R0 round 0, finding I3. The
/// first version asked `is_file()`, and this comment claimed a FIFO "is not a
/// file whose mode means anything". **Measured false:** a NAMED fifo carries a
/// mode (`mkfifo` gives 0666) and a third party reading it really does receive
/// the bytes. The ANONYMOUS pipe behind `|` has no name, so nobody can open it:
/// Linux gives it 0600 and the mode test passes it; macOS gives 0660 with
/// st_nlink 0 and io-lib exempts a FIFO with st_nlink 0.
///
/// **CHARACTER DEVICES ARE EXEMPT, and that exemption is load-bearing:**
/// `/dev/null` is mode **0666**, so a mode-only check would refuse
/// `mt encode … > /dev/null`. A terminal and `/dev/null` persist nothing, so
/// neither can leak. There are tests for the FIFO, for `/dev/null`, and for the
/// anonymous pipe.
///
/// `verb` names the refusal: `encode`'s strings or record, or `repair`'s
/// corrected strings (`SPEC_mt_v0_1.md` decision 1f), which are as much the
/// engraving as `encode`'s.
pub fn world_readable_stdout_guard(
    allow: bool,
    form: crate::blocks::Form,
    verb: &str,
) -> Result<(), Refusal> {
    if allow {
        return Ok(());
    }
    #[cfg(unix)]
    {
        // THE MECHANISM IS THE SHARED CRATE'S; THE MASK STAYS HERE (P1 row 9).
        //
        // `fd::stdout_mode` is the block that used to be written out here, byte
        // for byte and comment sentences included: `ManuallyDrop` on fd 1 --
        // because dropping the File would CLOSE stdout out from under the
        // strings we are about to write -- the character-device exemption, and
        // the fail-OPEN on a failed `fstat`, since unreadable stdout is not
        // evidence of exposure. All three are mechanism, and `me` shipped the
        // identical three.
        //
        // What does NOT move is `0o077`. See `file_mode_warning` above for why.
        let Some(mode) = mnemonic_io_lib::fd::stdout_mode() else {
            return Ok(());
        };
        if mode & 0o077 == 0 {
            return Ok(());
        }
        // F-260, as above: the verdict names what was MEASURED. mt's mask is
        // `0o077`, and the sentence it printed described `0o044` -- me's.
        let hazard = match (grants_read(mode), grants_write(mode)) {
            (true, true) => {
                "anyone who can read that file can broadcast it, and \
                 anyone who can write it can change the strings before they reach \
                 the plate"
            }
            (true, false) => "anyone who can read that file can broadcast it",
            (false, true) => {
                "nobody outside its owner can READ it — but the bits \
                 that are set let them CHANGE it, and what is written there is \
                 what gets cut into metal"
            }
            (false, false) => {
                "the bits that are set grant neither read nor \
                 write, and mt declines any group or other bit on the file the \
                 engraving is written to"
            }
        };
        return Err(Refusal::new(
            Exit::REFUSED,
            verb,
            "§8.2h",
            format!(
                "stdout is a file of mode {mode:04o} — its permissions {}.",
                mode_grants(mode)
            ),
            // THE NOUN IS THIS RUN'S ARTIFACT. `--qr` puts ONE
            // `tx:` record on stdout, and an operator reading "these strings"
            // beside a file they can see holding one line is being told about
            // a different run. Same defect as the block warnings above it,
            // found in the same journey transcript.
            format!(
                "{} the engraving, and a finalized transaction is BEARER: {hazard}.",
                match form {
                    crate::blocks::Form::Strings => "These strings ARE",
                    crate::blocks::Form::RawRecord => "This record IS",
                }
            ),
        )
        .with_remedy(
            // §6b, P1 row 10. This used to say "mt has no --out: stdout IS the
            // strings, by design (§3b)" -- and the spec fold CHECKED that
            // citation: §3b rules WHICH STREAM carries the artifact, not
            // whether a file channel exists. So the sentence contradicted
            // nothing but mt's own restatement of §3b, and `--out` is now the
            // FIRST remedy because it is the only one that creates the file
            // 0600 rather than asking the operator to arrange it.
            "Only the file's OWN mode was checked. If a directory above it \
             denies search to others -- a 0700 home directory does -- nobody \
             else can open it today; the mode still becomes dangerous the \
             moment the file is moved, copied, or its parent relaxed \
             (F-252).\n\nFour ways on:\n\n  \
             --out <FILE>              mt creates it owner-only (0600)\n  \
             umask 077                 then re-run into a NEW file; it is made 0600\n  \
             chmod 600 <file>          then re-run -- `>` truncates but keeps the mode\n  \
             --allow-world-readable    proceed anyway",
        ));
    }
    #[allow(unreachable_code)]
    Ok(())
}

// ── F-275 — `mt decode` writing bearer hex into a world-readable stdout ──────

/// **WARN, DO NOT REFUSE.** The operator's ruling, 2026-08-27.
///
/// `mt encode` REFUSES a mode-0644 stdout at §8.2h. `mt decode` wrote
/// broadcastable hex into the identical destination at exit 0, with no guard and
/// no warning — measured: 445 bytes, rc 0, stderr empty. **The inconsistency is
/// itself the hazard**, because an operator who learned that mt refuses a
/// world-readable output will believe `decode` is protected too.
///
/// **Why this is not the encode refusal.** The default umask is 022, so
/// `mt decode > tx.hex` creates the file 0644 — the ordinary invocation, on
/// every default machine. An encode-style refusal here would reject it, and a
/// refusal that fires on the normal path is one an operator learns to override
/// by reflex. `encode` can refuse because the operator has `--out`, `umask` and
/// `chmod` to reach for and the artifact is about to be cut into metal; the
/// recovery path has no such second chance.
///
/// **And `--out` is not what closes it.** §6b's `--out` ruling reasons entirely
/// about the refusal `encode` prints; giving `decode` the channel would
/// half-close a hazard while reading as a whole fix. Out of scope by name.
///
/// The mode is taken from [`mnemonic_io_lib::fd::stdout_mode`], so the char
/// device exemption and the fail-open on a failed `fstat` are the shared ones —
/// a terminal and `/dev/null` persist nothing, and an ANONYMOUS pipe has no name
/// (0600 on Linux; 0660 with st_nlink 0 on macOS, exempt), so the documented
/// pipeline stays silent.
///
/// The wording is DERIVED (F-260), so this new site does not reintroduce the
/// defect the other two just lost.
pub fn stdout_mode_warning(mode: Option<u32>) -> Option<Warning> {
    let mode = mode?;
    if mode & 0o077 == 0 {
        return None;
    }
    let hazard = match (grants_read(mode), grants_write(mode)) {
        (true, true) => {
            "Anyone who can read that file can broadcast this \
             transaction — and anyone who can write it can replace the hex with \
             a DIFFERENT transaction before you broadcast it."
        }
        (true, false) => {
            "Anyone who can read that file can broadcast this \
             transaction."
        }
        (false, true) => {
            "Nobody outside its owner can READ that file — but the \
             bits that are set let them CHANGE it, and what you broadcast is \
             whatever is in it when you read it back."
        }
        (false, false) => {
            "The bits that are set grant neither read nor write; \
             mt says so on any group or other bit, because the ones it cannot \
             name today are the ones a later chmod widens."
        }
    };
    Some(Warning::new(
        format!(
            "stdout is a file of mode {mode:04o} — its permissions {}.",
            mode_grants(mode)
        ),
        format!(
            "{hazard} This is the decoded transaction itself, in the most \
             broadcastable form there is.\n\nmt WARNED rather than refused, and \
             that is deliberate: the usual umask is 022, so `mt decode > tx.hex` \
             creates the file exactly like this, and a refusal here would reject \
             the ordinary command on a default machine. mt encode refuses the \
             same destination because what it writes is about to be cut into \
             metal.\n\nTo change it:\n\n  \
             chmod 600 <file>          the file already exists; this is the fix\n  \
             umask 077                 then re-run into a NEW file; it is made 0600\n\n\
             Only the file's OWN mode was checked. If a directory above it \
             denies search to others -- a 0700 home directory does -- nobody \
             else can open it today; the mode still becomes dangerous the moment \
             the file is moved, copied, or its parent relaxed (F-252)."
        ),
    ))
}

// ── §8.5 / §6a — what a node says about the inputs ───────────────────────────

/// §8.5: `gettxout` returns `null` for an input **AND the parent is confirmed**
/// → refuse. The output was spent or never existed.
///
/// **The `and the parent is confirmed` clause is not a refinement, it is the
/// difference between a true and a false refusal message.** Refusing on `null`
/// alone told an operator *"the output is spent or never existed"* — for a
/// parent sitting unconfirmed in the mempool that is a false statement of fact
/// inside a refusal, since `include_mempool` is `false` by ruling and `null` is
/// the *expected* answer there. **A mempool-only parent is a WARNING.**
pub fn spent_input_guard(
    n: usize,
    outpoint: &str,
    parent_confirmed: bool,
    legacy: bool,
) -> Result<(), Refusal> {
    if !parent_confirmed {
        return Ok(());
    }
    let maybe = if legacy {
        format!(" {}", crate::report::MAY_BE_THIS_ONE)
    } else {
        String::new()
    };
    Err(Refusal::new(
        Exit::NO,
        "encode",
        "§8.5",
        format!("input {n} ({outpoint}) is not in the UTXO set"),
        format!(
            "gettxout returned null for this outpoint AND its parent transaction is \
             confirmed, so the output was spent or never existed. This transaction \
             can never be broadcast — engraving it would produce a plate that looks \
             like a backup and is not one.{maybe}"
        ),
    )
    .with_remedy("Build a new transaction from outputs that are still unspent."))
}

/// §6a: compare the value the chain returns against the PSBT's own UTXO record
/// and **refuse on mismatch, naming both numbers.**
///
/// **This is normative and sits outside §8's numbering** — which is exactly why
/// P5's exhaustiveness gate reads a committed list rather than parsing §8. A
/// script over §8's item numbers is structurally unable to see this one.
///
/// Since §8.2's removal, the chain's own answer is the only value check `mt` has
/// for a segwit input, and an earlier draft acted only on whether the result was
/// `null` — throwing it away. This is a comparison of two integers, not script
/// evaluation, so it sits inside §8.4's scope ruling.
pub fn value_mismatch_guard(n: usize, claimed_sat: u64, chain_sat: u64) -> Result<(), Refusal> {
    if claimed_sat == chain_sat {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::NO,
        "encode",
        "§6a",
        format!(
            "input {n}: the record says {} but the chain says {}",
            btc(claimed_sat),
            btc(chain_sat)
        ),
        "mt asked the node for this coin, and the value it returned does not match \
         the one carried alongside it. One of the two is wrong, \
         and mt cannot tell which. Every fee figure derived from the wrong one is \
         wrong by the difference — and the fee absorbs it in full.",
    )
    .with_remedy(
        "If you typed the amount with --input-value, check it, or leave it out: mt then \
         counts what the node says. If a PSBT names it, export the PSBT again from the \
         wallet that built it, and compare.",
    ))
}

// ── §8.6 — the satisfaction must bind the outputs ────────────────────────────

/// What a witness element looks like, structurally.
///
/// **Limited by §8.2's removal, and the spec does not claim otherwise.** Without
/// a script engine `mt` can tell that an element is *shaped* like a signature —
/// a 64- or 65-byte Schnorr element in a taproot witness, or a DER-encoded ECDSA
/// element (9 to 73 bytes) elsewhere — but not that the script it satisfies actually **requires** one. A
/// crafted witness carrying a signature-shaped element the script never checks
/// would pass. This is a structural heuristic, not a proof.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SigShape {
    /// 64 bytes: a BIP-340 Schnorr signature with implicit `SIGHASH_DEFAULT`.
    SchnorrDefault,
    /// 65 bytes: Schnorr plus an explicit sighash byte.
    SchnorrExplicit(u8),
    /// DER-encoded ECDSA plus a trailing sighash byte.
    Ecdsa(u8),
}

impl SigShape {
    /// The sighash byte, or `None` for taproot's implicit `SIGHASH_DEFAULT`.
    fn sighash(self) -> Option<u8> {
        match self {
            SigShape::SchnorrDefault => None,
            SigShape::SchnorrExplicit(b) | SigShape::Ecdsa(b) => Some(b),
        }
    }
}

/// Where an element sits, which decides the only signature kinds it can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SigCtx {
    /// A taproot witness (key path or script path): BIP-340 Schnorr only.
    Taproot,
    /// Any other witness (segwit v0) or a scriptSig: DER ECDSA only.
    Ecdsa,
}

/// Recognise a signature-shaped element.
pub fn sig_shape(e: &[u8], ctx: SigCtx) -> Option<SigShape> {
    match ctx {
        SigCtx::Taproot => match e.len() {
            64 => Some(SigShape::SchnorrDefault),
            65 => Some(SigShape::SchnorrExplicit(e[64])),
            _ => None,
        },
        // DER: 0x30 <len> 0x02 <r> 0x02 <s>, then one sighash byte.
        SigCtx::Ecdsa => {
            let n = e.len();
            if (9..=73).contains(&n) && e[0] == 0x30 && e[1] as usize == n - 3 {
                Some(SigShape::Ecdsa(e[n - 1]))
            } else {
                None
            }
        }
    }
}

/// Is this laid out as BIP-66 lays out a DER signature with its hash type byte: both
/// integers where their lengths put them? No Schnorr signature is, but for one in
/// 2^40.
fn is_der_signature(e: &[u8]) -> bool {
    let n = e.len();
    if sig_shape(e, SigCtx::Ecdsa).is_none() || e[2] != 0x02 {
        return false;
    }
    let r = usize::from(e[3]);
    r > 0 && r + 6 < n && e[r + 4] == 0x02 && e[r + 5] > 0 && r + usize::from(e[r + 5]) + 7 == n
}

/// The elements of an input's satisfaction that can be signatures.
///
/// **`scriptSig` AND witness alike.** An earlier version named only the witness,
/// written when legacy inputs were refused; §10.16 now accepts them, and a
/// legacy input's signature lives in the `scriptSig`. A `SIGHASH_NONE` legacy
/// input would otherwise pass with its outputs unbound.
///
/// **A taproot script-path witness is recognised BY SHAPE**, because the
/// structural recognizer is ambiguous and this repo's own fixture proves it: a
/// Schnorr signature with an explicit sighash byte is 65 bytes, and a BIP-341
/// control block is `33 + 32m`, so at `m = 1` it is **also 65 bytes**. A
/// keyless leaf spent at depth 1 yields `[preimage, script, control-block(65)]`
/// — and a length-based recognizer counts the control block as the signature it
/// is looking for. So: last element is the control block, second-last the leaf
/// script, and signatures are counted only among the rest.
///
/// `spent` is the spent output's script where the input came with one (a PSBT).
/// Only a witness program of version 1 or higher can be spent the taproot way.
/// A segwit v0 (bare or in P2SH) or legacy script rules it out: a one-element v0
/// witness is then the witnessScript alone, not a 64- or 65-byte key-path
/// signature. Without the script (raw hex) the witness's shape is all there is.
pub fn satisfaction_elements(
    input: &bitcoin::TxIn,
    spent: Option<&bitcoin::Script>,
) -> Vec<(Vec<u8>, SigCtx)> {
    // A version-0 witness program begins with OP_0.
    // BIP-141: a native witness program's scriptSig is exactly empty, and BIP-341
    // has no P2SH-wrapped taproot, so a scriptSig rules taproot out without `spent`.
    let may_be_taproot = input.script_sig.is_empty()
        && spent.is_none_or(|s| s.is_witness_program() && s.as_bytes().first() != Some(&0x00));
    let mut v: Vec<(Vec<u8>, SigCtx)> = Vec::new();

    if !input.witness.is_empty() {
        let mut w: Vec<Vec<u8>> = input.witness.iter().map(<[u8]>::to_vec).collect();
        // Strip an annex first (BIP-341: present iff >=2 elements and the last
        // begins 0x50), then the control block and leaf script.
        if w.len() >= 2 && w.last().is_some_and(|e| e.first() == Some(&0x50)) {
            w.pop();
        }
        // The context is fixed before the script-path pops.
        let script_path = may_be_taproot && script_path(input, spent).is_some();
        // BIP-360: "Fail if the witness stack does not have two or more elements."
        // Without `spent`, a lone item built as an ECDSA signature is one, and the
        // public key that belongs beside it is missing.
        let key_path = w.len() == 1
            && !spent.is_some_and(is_p2mr)
            && (spent.is_some() || !is_der_signature(&w[0]));
        let ctx = if may_be_taproot && (key_path || script_path) {
            SigCtx::Taproot
        } else {
            SigCtx::Ecdsa
        };
        if script_path {
            w.pop(); // control block
            w.pop(); // leaf script
        } else if ctx == SigCtx::Ecdsa {
            // BIP-141: the last item of a v0 witness with two or more items
            // is its witnessScript (P2WSH) or public key (P2WPKH), never a
            // signature.
            w.pop();
        }
        v.extend(w.into_iter().map(|e| (e, ctx)));
    }

    // A legacy or wrapped-segwit scriptSig: a sequence of pushes.
    for push in script_sig_pushes(input.script_sig.as_bytes()) {
        v.push((push, SigCtx::Ecdsa));
    }
    v
}

/// A BIP-360 output: `OP_2` and a 32-byte program.
fn is_p2mr(s: &bitcoin::Script) -> bool {
    s.len() == 34 && s.as_bytes().starts_with(&[0x52, 0x20])
}

/// Some(true) means there is a plausible path, but signature recognition
/// relies on a new control form or a leaf version mt cannot interpret.
fn script_path(input: &bitcoin::TxIn, spent: Option<&bitcoin::Script>) -> Option<bool> {
    let w = &input.witness;
    if !input.script_sig.is_empty() || w.len() < 2 {
        return None;
    }
    let annex = w.last()?.first() == Some(&0x50);
    let count = w.len() - usize::from(annex);
    if count < 2 {
        return None;
    }
    let control = if annex {
        w.second_to_last()?
    } else {
        w.last()?
    };
    let tag = *control.first()?;
    let leaf = tag & 0xfe;
    if leaf == 0x50 || (control.len() - 1) % 32 != 0 {
        return None;
    }
    let hashes = (control.len() - 1) / 32;
    let v2 = spent.is_some_and(is_p2mr);
    let v1 = spent.is_some_and(bitcoin::Script::is_p2tr);
    let classic = leaf == 0xc0 && (1..=129).contains(&hashes);
    if v2 {
        if tag & 1 == 0 || hashes > 128 {
            return None;
        }
    } else if v1 {
        if !(1..=129).contains(&hashes) {
            return None;
        }
    } else if !classic {
        // The spent script is unknown, so this may be a segwit v0 witness whose
        // last element is a witnessScript of 1 + 32m bytes (m-of-15 is 513).
        // Only the leaf versions BIP-341 lists as compliant can never begin a
        // P2WPKH public key or a P2WSH script.
        let never_v0 = matches!(leaf, 0x66 | 0x7e | 0x80 | 0x84 | 0x96 | 0x98 | 0xba..=0xfe);
        if spent.is_some() || !never_v0 || count < 3 || hashes > 129 || (hashes == 0 && tag != 0xc1)
        {
            return None;
        }
    }
    Some(!classic)
}

pub fn uncertain_script_path(input: &bitcoin::TxIn, spent: Option<&bitcoin::Script>) -> bool {
    script_path(input, spent) == Some(true)
}

/// Is this, by its shape alone, a taproot script path of the leaf version that
/// BIP-342 defines?
pub fn plain_tapscript_path(input: &bitcoin::TxIn) -> bool {
    script_path(input, None) == Some(false)
}

/// §8.1: a multisig with fewer signatures than its template needs can never
/// pass, so it is not a backup. An input with none at all is §8.6(b)'s.
pub fn multisig_complete_guard(
    tx: &Transaction,
    spent: &[Option<bitcoin::ScriptBuf>],
) -> Result<(), Refusal> {
    match half_signed_inputs(tx, spent).next() {
        Some((_, r)) => Err(r),
        None => Ok(()),
    }
}

/// Every input [`multisig_complete_guard`] refuses, with its refusal.
fn half_signed_inputs<'a>(
    tx: &'a Transaction,
    spent: &'a [Option<bitcoin::ScriptBuf>],
) -> impl Iterator<Item = (usize, Refusal)> + 'a {
    tx.input.iter().enumerate().filter_map(|(n, input)| {
        let (filled, required) =
            multisig_shortfall(input, spent_at(spent, n)).filter(|(f, r)| f < r)?;
        let r = Refusal::new(
            Exit::INVALID,
            "encode",
            "§8.1",
            format!("input {n} is half-signed: {filled} of {required} required signatures present"),
            "Its multisig script needs every one of them, so no node will accept this \
             transaction.",
        )
        .with_remedy("Finish signing in the wallet, then encode the finalized PSBT.");
        Some((n, r))
    })
}

/// The signatures an exact CHECKMULTISIG template finds and those it needs, where
/// it does not find enough. It reads the last `required` items and no others, so
/// an empty item among them is a signature it does not find, however many the
/// input holds. This counts signature shapes; it never verifies a signature.
fn multisig_shortfall(
    input: &bitcoin::TxIn,
    spent: Option<&bitcoin::Script>,
) -> Option<(usize, usize)> {
    let mut items = if input.witness.is_empty() {
        script_sig_pushes(input.script_sig.as_bytes())
    } else {
        if spent.is_some_and(|s| !s.is_p2wsh() && !s.is_p2sh()) {
            return None;
        }
        input.witness.to_vec()
    };
    // A bare multisig's script is the spent output's own, not a push.
    let bare = spent
        .filter(|s| input.witness.is_empty() && multisig_template_required(s.as_bytes()).is_some());
    let script = match bare {
        Some(s) => s.to_bytes(),
        None => items.pop()?,
    };
    // Without the script's own word for it, the items may be another script's.
    if bare.is_none() && !items.first()?.is_empty() {
        return None;
    }
    let required = multisig_template_required(&script)?;
    let signatures = |items: &[Vec<u8>]| {
        items
            .iter()
            .filter(|e| sig_shape(e, SigCtx::Ecdsa).is_some())
            .count()
    };
    let filled = signatures(&items);
    let read = signatures(&items[items.len().saturating_sub(required)..]);
    (filled > 0 && read < required).then_some((filled, required))
}

/// The signatures `<m> <key>... <n> OP_CHECKMULTISIG` needs, for that exact
/// template and nothing else. A P2WSH script holds up to 20 keys
/// (`MAX_PUBKEYS_PER_MULTISIG`), and a count above 16 is a one-byte push.
fn multisig_template_required(script: &[u8]) -> Option<usize> {
    fn count(b: &[u8]) -> Option<(usize, &[u8])> {
        match b {
            [op @ 0x51..=0x60, rest @ ..] => Some((usize::from(op - 0x50), rest)),
            [0x01, n @ 17..=20, rest @ ..] => Some((usize::from(*n), rest)),
            _ => None,
        }
    }
    let (required, mut rest) = count(script)?;
    let mut keys = 0usize;
    while let [len @ (33 | 65), tail @ ..] = rest {
        rest = tail.get(usize::from(*len)..)?;
        keys += 1;
    }
    let (n, end) = count(rest)?;
    (n == keys && end == [0xae] && required <= keys).then_some(required)
}

/// Pull the pushed data out of a `scriptSig`. Every push opcode counts: `OP_0`,
/// direct pushes, `OP_PUSHDATA1/2/4`, `OP_1NEGATE` and `OP_1`-`OP_16`; any other
/// opcode ends the walk.
fn script_sig_pushes(mut b: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    while let Some(&op) = b.first() {
        let (skip, len) = match op {
            0x00 => (1usize, 0usize),
            0x01..=0x4b => (1, op as usize),
            0x4c if b.len() >= 2 => (2, b[1] as usize),
            0x4d if b.len() >= 3 => (3, u16::from_le_bytes([b[1], b[2]]) as usize),
            0x4e if b.len() >= 5 => (5, u32::from_le_bytes([b[1], b[2], b[3], b[4]]) as usize),
            0x4f => {
                out.push(vec![0x81]);
                b = &b[1..];
                continue;
            }
            0x51..=0x60 => {
                out.push(vec![op - 0x50]);
                b = &b[1..];
                continue;
            }
            _ => return out,
        };
        if b.len() < skip + len {
            return out;
        }
        out.push(b[skip..skip + len].to_vec());
        b = &b[skip + len..];
    }
    out
}

/// §8.6: **every input's satisfaction must bind the outputs.** Two cases, and
/// the previous draft caught only the first.
///
/// a. **A signature with a non-`ALL` sighash.** A `SIGHASH_NONE` input leaves
///    the outputs unbound, so a holder — or anyone who photographs the plate —
///    can redirect the funds while the signature stays valid, and the legend's
///    `TO` line becomes false.
///
/// b. **NO signature at all.** The previous rule was written over *signatures*
///    and silently assumed every input has one. **A miniscript satisfaction need
///    not** — this project's own RCW fixture had a tier that was `after(N) AND
///    sha256(H)`, a timelock and a hash preimage with no key, and stock
///    rust-miniscript accepted it. An input satisfied by preimage alone commits
///    to **nothing**: any holder can rewrite every output and re-satisfy it.
///    That is strictly worse than (a), which at least binds the inputs.
pub fn satisfaction_guard(
    tx: &Transaction,
    spent: &[Option<bitcoin::ScriptBuf>],
) -> Result<(), Refusal> {
    has_signature_guard(tx, spent)?;
    sighash_all_guard(tx, spent)?;
    Ok(())
}

/// The script of the output input `n` of a PSBT spends, when the PSBT says:
/// from `non_witness_utxo` if it hashes to the input's txid, else from
/// `witness_utxo`.
pub fn psbt_spent_script(psbt: &bitcoin::Psbt, n: usize) -> Option<bitcoin::ScriptBuf> {
    let inp = psbt.inputs.get(n)?;
    let prevout = psbt.unsigned_tx.input.get(n)?.previous_output;
    let bound = inp
        .non_witness_utxo
        .as_ref()
        .filter(|p| p.compute_txid() == prevout.txid)
        .and_then(|p| p.output.get(prevout.vout as usize));
    bound
        .or(inp.witness_utxo.as_ref())
        .map(|o| o.script_pubkey.clone())
}

/// Does this input's signature rest on its length alone? True where the whole
/// witness is one 64- or 65-byte element, no spent script is known, and the
/// element also reads as a script: a segwit v0 witness of that shape is the
/// witnessScript and nothing else. A script whose pushes do not parse can never
/// succeed, so an element that does not read as one is no witnessScript.
pub fn signature_by_length_alone(input: &bitcoin::TxIn, spent: Option<&bitcoin::Script>) -> bool {
    if spent.is_some() || !input.script_sig.is_empty() || input.witness.len() != 1 {
        return false;
    }
    let e = input.witness.nth(0).unwrap_or_default();
    matches!(e.len(), 64 | 65) && may_succeed_as_v0(bitcoin::Script::from_bytes(e))
}

/// Could this element be a segwit v0 script that succeeds? Its pushes must
/// parse, and an opcode past `OP_NOP10` (the last v0 opcode) fails a script
/// only where it is executed: inside `OP_IF`/`OP_NOTIF` it may never be.
fn may_succeed_as_v0(script: &bitcoin::Script) -> bool {
    use bitcoin::script::Instruction;
    let mut depth = 0usize;
    for i in script.instructions() {
        match i {
            Ok(Instruction::PushBytes(_)) => {}
            Ok(Instruction::Op(o)) => match o.to_u8() {
                0x63 | 0x64 => depth += 1,
                0x68 => depth = depth.saturating_sub(1),
                0xba.. if depth == 0 => return false,
                _ => {}
            },
            Err(_) => return false,
        }
    }
    true
}

/// Said for each input [`signature_by_length_alone`] names.
pub fn length_alone_warning(n: usize) -> Warning {
    Warning::new(
        format!("input {n} may NOT be signed: mt cannot see what it spends."),
        "Its whole witness is one element of a taproot signature's length, but the \
         element also reads as a script. If this input spends a segwit v0 output, that \
         is the script alone, with no signature, and the transaction can never be \
         broadcast. Check that the signing wallet said `\"complete\": true`, or encode \
         the finalized PSBT instead.",
    )
}

/// Entry `n` of a per-input list of spent scripts; a short list knows nothing.
pub fn spent_at(spent: &[Option<bitcoin::ScriptBuf>], n: usize) -> Option<&bitcoin::Script> {
    spent.get(n)?.as_deref()
}

/// §8.6 **(b)**: every input must carry at least one signature.
///
/// **Split from (a) so each is mutable by name.** `tests/refusals.toml` gives
/// one entry per refusal and `scripts/mutate-refusals.sh` neuters the named
/// check — two refusals sharing one function would make one of the two
/// mutations untargeted, and an untargeted control is the vacuous kind this
/// project has already paid for twice.
pub fn has_signature_guard(
    tx: &Transaction,
    spent: &[Option<bitcoin::ScriptBuf>],
) -> Result<(), Refusal> {
    for (n, inp) in tx.input.iter().enumerate() {
        if !unsigned_input(inp, spent_at(spent, n)) {
            continue;
        }
        return Err(no_signature_refusal(n, inp, spent_at(spent, n)));
    }
    Ok(())
}

/// Nothing in this input is shaped like a signature, and it needs one: the spend of
/// a pay-to-anchor output does not.
fn unsigned_input(input: &bitcoin::TxIn, spent: Option<&bitcoin::Script>) -> bool {
    if input_is_empty(input) && spent.is_some_and(satisfy::is_pay_to_anchor) {
        return false;
    }
    !satisfaction_elements(input, spent)
        .iter()
        .any(|(e, c)| sig_shape(e, *c).is_some())
}

pub fn input_is_empty(input: &bitcoin::TxIn) -> bool {
    input.script_sig.is_empty() && input.witness.is_empty()
}

/// An empty input whose spent output nothing names.
pub fn may_spend_an_anchor(input: &bitcoin::TxIn, spent: Option<&bitcoin::Script>) -> bool {
    input_is_empty(input) && spent.is_none()
}

/// Said where [`may_spend_an_anchor`] holds.
pub const ANCHOR_NOTE: &str = " A pay-to-anchor output is the exception: it needs no signature, \
     and mt cannot see here whether this input spends one.";

/// §8.6 (b)'s refusal of input `n`.
fn no_signature_refusal(
    n: usize,
    input: &bitcoin::TxIn,
    spent: Option<&bitcoin::Script>,
) -> Refusal {
    if input.witness.len() == 1 && is_der_signature(&input.witness[0]) {
        return Refusal::new(
            Exit::INVALID,
            "encode",
            "§8.6",
            format!("input {n} holds a signature and not the public key that goes with it"),
            "Its whole witness is one signature. A segwit v0 input needs the public key or \
             the script beside it, so no node will accept this transaction.",
        )
        .with_remedy("Finish signing in the wallet, then encode the finalized PSBT.");
    }
    let anchor = if may_spend_an_anchor(input, spent) {
        ANCHOR_NOTE
    } else {
        ""
    };
    Refusal::new(
        Exit::INVALID,
        "encode",
        "§8.6",
        format!("input {n}'s satisfaction carries no signature"),
        format!(
            "Nothing in this input's witness or scriptSig is shaped like a signature. If this path requires a key, finish signing in the wallet. If it requires only a timelock and a hash preimage, no signature binds the outputs and another holder can rewrite them.{anchor}"
        ),
    )
}

/// §8.6 (b)'s refusal of input `n` where it holds some signatures and not all.
fn some_signatures_refusal(n: usize) -> Refusal {
    Refusal::new(
        Exit::INVALID,
        "encode",
        "§8.6",
        format!("input {n} carries only some of its signatures"),
        "An empty item stands where a multisig script reads a signature, so no node \
         will accept this transaction.",
    )
    .with_remedy("Finish signing in the wallet, then encode the finalized PSBT.")
}

/// Is this a bare output's scriptSig that is NOT fully signed? me and the device
/// are to take this same rule. It is, when all three hold:
///
/// 1. its first item is empty (CHECKMULTISIG's dummy);
/// 2. a later item is empty too;
/// 3. every item with bytes is a DER signature with its hash type byte.
///
/// The items are the scriptSig's pushes, and the witness is empty. Condition 3
/// leaves no room for a script, so only the spend of a bare output (no redeem
/// script) can meet all three. A DER signature is read by its shape, as
/// [`sig_shape`] reads it: 9 to 73 bytes, `0x30`, then the length of what
/// follows, less the hash type byte.
///
/// The rule is for a reader that does not know the spent script. Two things it
/// cannot tell:
///
/// - without an empty item (1 and 3 hold, 2 does not) the input is finished where
///   the script needs that many signatures and half-signed where it needs more:
///   [`signature_count_unknown`];
/// - a bare script of another kind, which no wallet makes, may read the last empty
///   item as a branch and be finished.
///
/// Where the spent script is known (a PSBT, a node), it decides, and this rule
/// does not: see [`inputs_signed_in_part`].
///
/// The rows are `tests/fixtures/bare_multisig_signed_v1.json`: `script_sig_alone`
/// is this rule's answer, `signed` is Bitcoin Core's.
pub fn bare_script_sig_not_fully_signed(input: &bitcoin::TxIn) -> bool {
    if !input.witness.is_empty() {
        return false;
    }
    let items = script_sig_pushes(input.script_sig.as_bytes());
    let Some((dummy, later)) = items.split_first() else {
        return false;
    };
    dummy.is_empty()
        && later.iter().any(Vec::is_empty)
        && later
            .iter()
            .all(|e| e.is_empty() || sig_shape(e, SigCtx::Ecdsa).is_some())
}

/// The signatures in a scriptSig that is an empty item, then signatures and
/// perhaps more empty items, and nothing else: the form of a bare multisig's.
/// `None` for any other input, and for one without a signature.
pub fn bare_multisig_form(input: &bitcoin::TxIn) -> Option<usize> {
    if !input.witness.is_empty() {
        return None;
    }
    let items = script_sig_pushes(input.script_sig.as_bytes());
    let (dummy, later) = items.split_first()?;
    let signatures = later
        .iter()
        .filter(|e| sig_shape(e, SigCtx::Ecdsa).is_some())
        .count();
    let empty = later.iter().filter(|e| e.is_empty()).count();
    (dummy.is_empty() && signatures > 0 && signatures + empty == later.len()).then_some(signatures)
}

/// The signatures this input holds, where nothing says how many it needs: a bare
/// multisig's form without an empty item among the signatures, and no spent
/// script. `0 <signature>` is a finished 1-of-2 and a half-signed 2-of-2.
pub fn signature_count_unknown(
    input: &bitcoin::TxIn,
    spent: Option<&bitcoin::Script>,
) -> Option<usize> {
    if spent.is_some() || bare_script_sig_not_fully_signed(input) {
        return None;
    }
    bare_multisig_form(input)
}

/// Said for each input [`signature_count_unknown`] names. The command it names
/// takes strings, raw hex and a PSBT alike, so every verb can say it.
pub fn signature_count_warning(n: usize, signatures: usize) -> Warning {
    let s = if signatures == 1 { "" } else { "s" };
    Warning::new(
        format!("mt cannot see how many signatures input {n} needs."),
        format!(
            "Its scriptSig holds {signatures} signature{s}, and the script that says how \
             many are needed is in the coin it spends. If that script needs more, the \
             input is half-signed and no node will accept this transaction. To find \
             out, run mt inspect on this transaction with a node that has the coin, or \
             on its finalized PSBT: it warns if the input is half-signed."
        ),
    )
}

/// What a [`SignatureFinding`] is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingKind {
    /// The input has no signature, or not all of them.
    NotSigned,
    /// The script asks for a later lock than the transaction has.
    Locked,
    /// A hash type other than ALL.
    HashType,
    /// `mt` cannot tell.
    Doubt,
}

/// One thing `encode` says of the signatures in a transaction.
pub struct SignatureFinding {
    /// The input it is about.
    pub input: usize,
    /// What kind of thing it is.
    pub kind: FindingKind,
    /// What `encode` says of it.
    pub warning: Warning,
}

/// A refusal's verdict and mechanism, for a verb that warns and does not refuse.
fn as_warning(r: Refusal) -> Warning {
    Warning::new(r.verdict, r.mechanism)
}

/// Everything `encode`'s signature guards find in `tx`, each different finding
/// once, in the order `encode` runs the guards, then what it cannot tell: for the
/// reading verbs and `repair`, which warn of it and do not refuse it. The strings
/// say nothing of the spent scripts; a PSBT or a node does.
pub fn signature_findings(
    tx: &Transaction,
    spent: &[Option<bitcoin::ScriptBuf>],
) -> Vec<SignatureFinding> {
    let finding = |kind: FindingKind| {
        move |(input, warning): (usize, Warning)| SignatureFinding {
            input,
            kind,
            warning,
        }
    };
    let refused = |(n, r): (usize, Refusal)| (n, as_warning(r));
    let mut all: Vec<SignatureFinding> = Vec::new();
    let mut said: HashSet<String> = HashSet::new();
    for f in inputs_without_signature(tx, spent)
        .into_iter()
        .map(|n| (n, no_signature_refusal(n, &tx.input[n], spent_at(spent, n))))
        .map(refused)
        .chain(
            inputs_signed_in_part(tx, spent)
                .map(|n| (n, some_signatures_refusal(n)))
                .map(refused),
        )
        .map(finding(FindingKind::NotSigned))
        .chain(
            sighash_not_all_inputs(tx, spent)
                .map(refused)
                .map(finding(FindingKind::HashType)),
        )
        .chain(
            half_signed_inputs(tx, spent)
                .map(refused)
                .map(finding(FindingKind::NotSigned)),
        )
    {
        if said.insert(f.warning.headline.clone()) {
            all.push(f);
        }
    }
    let judged: HashSet<usize> = all
        .iter()
        .filter(|f| f.kind == FindingKind::NotSigned)
        .map(|f| f.input)
        .collect();
    let mut doubts = signature_doubts(tx, spent);
    doubts.retain(|f| !judged.contains(&f.input));
    all.extend(doubts);
    all
}

/// Said for each input judged by a script that only a PSBT's `witness_utxo` names:
/// no signature and no txid covers that record.
pub fn claimed_script_warning(n: usize) -> Warning {
    Warning::new(
        format!(
            "input {n}: the script this was checked against is the PSBT's claim; mt did not \
             see the coin."
        ),
        "If the coin has another script, the signatures may not fit it. To check it, run mt \
         with a node that has the coin.",
    )
}

/// The inputs of a finalized PSBT whose spent script is only a `witness_utxo`'s.
pub fn claimed_scripts(psbt: &bitcoin::Psbt) -> BTreeSet<usize> {
    (0..psbt.inputs.len())
        .filter(|&n| {
            let i = &psbt.inputs[n];
            let bound = i.non_witness_utxo.is_some() && record_fault(psbt, n).is_none();
            i.witness_utxo.is_some() && !bound
        })
        .collect()
}

/// For each input what `mt` cannot tell of its signatures, or that its script fails
/// with what it holds or can never run (`encode` refuses the second, `script_holds_guard`). One finding
/// for an input at most. All scripts are walked by [`satisfy`], under its limits, and the
/// work they may take is that of the whole transaction.
pub fn signature_doubts(
    tx: &Transaction,
    spent: &[Option<bitcoin::ScriptBuf>],
) -> Vec<SignatureFinding> {
    let mut work = satisfy::Work::of(tx);
    tx.input
        .iter()
        .enumerate()
        .filter_map(|(input, i)| {
            let (kind, warning) = signature_doubt(input, i, spent_at(spent, input), &mut work)?;
            Some(SignatureFinding {
                input,
                kind,
                warning,
            })
        })
        .collect()
}

fn signature_doubt(
    n: usize,
    input: &bitcoin::TxIn,
    spent: Option<&bitcoin::Script>,
    work: &mut satisfy::Work,
) -> Option<(FindingKind, Warning)> {
    let doubt = |w: Warning| Some((FindingKind::Doubt, w));
    if signature_by_length_alone(input, spent) {
        return doubt(length_alone_warning(n));
    }
    if let Some(held) = signature_count_unknown(input, spent) {
        return doubt(signature_count_warning(n, held));
    }
    if uncertain_script_path(input, spent) {
        return doubt(Warning::new(
            format!("input {n}: signature recognition is uncertain."),
            "The witness may use a new script path or leaf version. Confirm in the signing \
             wallet that the transaction is fully signed.",
        ));
    }
    match satisfy::verdict(input, spent, work) {
        satisfy::Verdict::Holds | satisfy::Verdict::Unknown => return None,
        satisfy::Verdict::TooMuch => {
            return doubt(Warning::new(
                format!("mt cannot judge the script of input {n}."),
                "The scripts of this transaction take more steps than mt runs, so mt does not \
                 know whether this input is fully signed. Confirm it in the signing wallet.",
            ));
        }
        satisfy::Verdict::Locked => {
            return Some((
                FindingKind::Locked,
                Warning::new(
                    format!(
                        "input {n}: its script asks for a later lock than this transaction has."
                    ),
                    "The transaction names its own lock: nLockTime, or the sequence number of \
                     the input. It is earlier than the lock that the script checks, or of \
                     another kind, or switched off. Waiting does not mend that, so no node \
                     will ever accept this transaction. Set the lock in the wallet, sign \
                     again, then encode the finalized PSBT.",
                ),
            ));
        }
        satisfy::Verdict::Fails => {}
    }
    let held = satisfaction_elements(input, spent)
        .iter()
        .filter(|(e, c)| sig_shape(e, *c).is_some())
        .count();
    let s = if held == 1 { "" } else { "s" };
    Some((
        FindingKind::NotSigned,
        Warning::new(
            format!(
                "input {n} is not fully signed, or its signatures do not fit: its script \
                 fails with the {held} signature{s} it holds."
            ),
            "No node will accept this transaction, even if each signature is good. Finish \
             signing in the wallet, or check the transaction there, then encode the \
             finalized PSBT.",
        ),
    ))
}

/// §8.6 (b) for a multisig with only a part of its signatures where
/// [`multisig_complete_guard`] has no counts to name: it holds a signature, so
/// [`has_signature_guard`] passes it. An input with none at all is not this
/// guard's: each verb says that in its own way.
pub fn bare_signatures_complete_guard(
    tx: &Transaction,
    spent: &[Option<bitcoin::ScriptBuf>],
) -> Result<(), Refusal> {
    match inputs_signed_in_part(tx, spent).next() {
        Some(n) => Err(some_signatures_refusal(n)),
        None => Ok(()),
    }
}

/// Every input [`bare_signatures_complete_guard`] refuses. A known multisig
/// script decides for itself: refused here where the input holds enough
/// signatures and an empty item stands among those the script reads. A known bare
/// script of another kind may read an empty item as a branch, so nothing is said
/// of it. For the rest it is [`bare_script_sig_not_fully_signed`].
fn inputs_signed_in_part<'a>(
    tx: &'a Transaction,
    spent: &'a [Option<bitcoin::ScriptBuf>],
) -> impl Iterator<Item = usize> + 'a {
    let in_part = |n: usize, i: &bitcoin::TxIn| {
        let script = spent_at(spent, n);
        if let Some((filled, required)) = multisig_shortfall(i, script) {
            return filled >= required;
        }
        let rule_decides = script
            .is_none_or(|s| s.is_p2sh() || s.is_p2pkh() || s.is_p2pk() || s.is_witness_program());
        rule_decides && bare_multisig_form(i).is_some() && bare_script_sig_not_fully_signed(i)
    };
    tx.input
        .iter()
        .enumerate()
        .filter(move |(n, i)| in_part(*n, i))
        .map(|(n, _)| n)
}

/// The indexes of the inputs whose scriptSig and witness hold nothing shaped like
/// a signature, in order: §8.6 (b)'s test, for `mt verify --transaction`. An
/// unsigned input is one, and so is a nested segwit input that has its redeem
/// script and no witness.
pub fn inputs_without_signature(
    tx: &Transaction,
    spent: &[Option<bitcoin::ScriptBuf>],
) -> Vec<usize> {
    (0..tx.input.len())
        .filter(|&n| unsigned_input(&tx.input[n], spent_at(spent, n)))
        .collect()
}

/// §8.6 **(a)**: every signature must be `SIGHASH_ALL`, or taproot's
/// `SIGHASH_DEFAULT`.
///
/// A `SIGHASH_NONE` input leaves the outputs unbound, so a holder — or anyone
/// who photographs the plate — can redirect the funds while the signature stays
/// valid, and the legend's `TO` line becomes false.
pub fn sighash_all_guard(
    tx: &Transaction,
    spent: &[Option<bitcoin::ScriptBuf>],
) -> Result<(), Refusal> {
    match sighash_not_all_inputs(tx, spent).next() {
        Some((_, r)) => Err(r),
        None => Ok(()),
    }
}

/// Every signature [`sighash_all_guard`] refuses: its input, and the refusal.
fn sighash_not_all_inputs<'a>(
    tx: &'a Transaction,
    spent: &'a [Option<bitcoin::ScriptBuf>],
) -> impl Iterator<Item = (usize, Refusal)> + 'a {
    tx.input.iter().enumerate().flat_map(move |(n, inp)| {
        satisfaction_elements(inp, spent_at(spent, n))
            .into_iter()
            .filter_map(|(e, c)| sig_shape(&e, c))
            // `None` is SIGHASH_DEFAULT.
            .filter_map(|s| s.sighash())
            .filter(|&byte| byte != 0x01)
            .map(move |byte| {
                let r = Refusal::new(
                    Exit::INVALID,
                    "encode",
                    "§8.6",
                    format!("input {n} is signed with sighash 0x{byte:02x}, not SIGHASH_ALL"),
                    format!(
                        "{} {} Accepted: SIGHASH_ALL, and taproot's SIGHASH_DEFAULT.",
                        sighash_name(byte),
                        match byte {
                            0x81 => "binds all outputs but does not commit to the other inputs.",
                            0x02 | 0x82 =>
                                "leaves all outputs UNBOUND. The payment can be redirected.",
                            0x03 | 0x83 =>
                                "can bind only the corresponding output, leaving the others unprotected.",
                            _ => "is unsupported. mt cannot establish which outputs are bound.",
                        }
                    ),
                );
                (n, r)
            })
    })
}

/// Name a sighash byte, so the refusal says what it saw.
fn sighash_name(b: u8) -> &'static str {
    match b {
        0x01 => "SIGHASH_ALL",
        0x02 => "SIGHASH_NONE",
        0x03 => "SIGHASH_SINGLE",
        0x81 => "SIGHASH_ALL|ANYONECANPAY",
        0x82 => "SIGHASH_NONE|ANYONECANPAY",
        0x83 => "SIGHASH_SINGLE|ANYONECANPAY",
        _ => "This sighash flag",
    }
}

// ── §8.7b — the 32,768-chunk ceiling ─────────────────────────────────────────

/// §8.7b: over the ceiling → refuse, **naming the chunk count and the ceiling.**
///
/// **Deliberately unreachable for anything broadcastable.** 32,768 chunks is
/// 1,310,720 bytes, and Bitcoin's own standardness limit is ~100,000 vbytes — so
/// a transaction large enough to trip this could not be relayed even if `mt`
/// engraved it. It exists for completeness. For scale, the largest artifact
/// measured in §3b is **89 chunks, 2.2% of the ceiling.**
pub fn chunk_ceiling_guard(chunks: usize) -> Result<(), Refusal> {
    if chunks <= MAX_CHUNKS {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::INVALID,
        "encode",
        "§8.7b",
        format!(
            "{} chunks exceeds the ceiling of {}",
            thousands(chunks as u64),
            thousands(MAX_CHUNKS as u64)
        ),
        "mt1's header carries a 15-bit chunk count, so a set cannot exceed 32,768 \
         chunks. Both verbs share the limit, since both use the same header. A \
         transaction this large could not be relayed by any node even if mt \
         engraved it — Bitcoin's standardness limit is roughly 100,000 vbytes.",
    ))
}

// ── §8.9 — secrets ───────────────────────────────────────────────────────────

const BECH32: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";

/// Is `s` (lowercase, no whitespace) a string of an mt1 set, as written or
/// after the reader's positional autocorrect?
fn reads_as_mt1(s: &str) -> bool {
    mt_codec::string_layer::pipeline::check_string(s).is_ok()
        || read_strings::positional_autocorrect(s)
            .iter()
            .any(|c| read_strings::checksum_holds(c))
}

/// Cut the input at the lines that are strings of an mt1 set, full or elided,
/// so that a note's words are never read on into the set. The flag says
/// whether any such line was there.
fn outside_the_set(text: &str) -> (Vec<String>, bool) {
    // Longer than any mt1 string; a longer line is never one.
    const LONGEST: usize = 200;
    let joined: Vec<Option<String>> = text
        .lines()
        .map(|l| {
            let j: String = l
                .split(read_strings::is_grouping_whitespace)
                .take(LONGEST)
                .collect();
            (j.len() < LONGEST).then_some(j)
        })
        .collect();
    let full: Vec<bool> = joined
        .iter()
        .map(|j| {
            j.as_deref()
                .is_some_and(|j| j.starts_with("mt1") && reads_as_mt1(j))
        })
        .collect();
    // `mt1` and the set's 8 invariant characters, which an elided line lacks.
    let prefixes: std::collections::BTreeSet<&str> = joined
        .iter()
        .zip(&full)
        .filter(|(_, f)| **f)
        .filter_map(|(j, _)| j.as_deref()?.get(..11))
        .take(4)
        .collect();
    let mut segments = vec![String::new()];
    for ((line, j), &f) in text.lines().zip(&joined).zip(&full) {
        let elided = j.as_deref().is_some_and(|j| {
            // More than a checksum's 13 symbols, and no punctuation.
            j.len() > 13
                && j.chars().all(|c| c.is_ascii_alphanumeric())
                && !j.starts_with("mt1")
                && prefixes.iter().any(|p| reads_as_mt1(&format!("{p}{j}")))
        });
        if f || elided {
            segments.push(String::new());
        } else if let Some(last) = segments.last_mut() {
            last.push_str(line);
            last.push('\n');
        }
    }
    (segments, !prefixes.is_empty())
}

/// A written share can be grouped by any mark, quoted, or attached to a
/// label. `text` is lowercase. `beside_a_set`: the input also holds strings
/// of an mt1 set, so what could be prose is left alone. No body bytes are
/// included in a diagnostic.
fn ms1_written_in(text: &str, beside_a_set: bool) -> bool {
    let chars: Vec<char> = text.chars().collect();
    // Only letters and digits count; every mark between them is a grouping.
    let at: Vec<usize> = (0..chars.len())
        .filter(|&i| chars[i].is_alphanumeric())
        .collect();
    let symbols: Vec<char> = at.iter().map(|&i| chars[i]).collect();
    let bech32 = |c: &char| BECH32.contains(*c);
    let line_edge = |c: Option<&char>| c.is_none_or(|&c| c == '\n');
    let blank = |c: &char| *c != '\n' && c.is_whitespace();
    (0..symbols.len().saturating_sub(2)).any(|k| {
        if symbols[k..k + 3] != ['m', 's', '1'] {
            return false;
        }
        let m = at[k];
        let glued = m > 0 && chars[m - 1].is_ascii_alphanumeric();

        // The characters attached to the prefix, when they are all bech32.
        if at[k + 2] == m + 2 {
            let run = chars[m + 3..].iter().take_while(|c| bech32(c)).count();
            let end = m + 3 + run;
            if run > 0 && !chars.get(end).is_some_and(|c| c.is_alphanumeric()) {
                // 45: the body of the shortest share, whatever it is glued to.
                if run >= 45 {
                    return true;
                }
                let alone = line_edge(chars[..m].iter().rev().find(|c| !blank(c)))
                    && line_edge(chars[end..].iter().find(|c| !blank(c)));
                let share_like = run >= 8 || (run >= 4 && (chars[m + 3].is_ascii_digit() || alone));
                if !glued && (!beside_a_set || share_like) {
                    return true;
                }
            }
        }
        if glued {
            return false;
        }

        // A written share: up to the 45 symbols the shortest one has, ending
        // where an `mt1` string begins.
        let mut body = &symbols[k + 3..symbols.len().min(k + 3 + 45)];
        if let Some(n) = body.windows(3).position(|w| w == ['m', 't', '1']) {
            body = &body[..n];
        }
        if body.len() < 20 {
            return false;
        }
        let wrong = |b: &[char]| b.iter().filter(|c| !bech32(c)).count();
        let typos = wrong(&body[..20]);
        if typos > 2 || (typos == 2 && wrong(body) > 4) {
            return false;
        }
        // A share has digits all through it, and starts with one.
        let digit = |c: &char| c.is_ascii_digit() && *c != '1';
        let runs = usize::from(digit(&body[0]))
            + body
                .windows(2)
                .filter(|w| !digit(&w[0]) && digit(&w[1]))
                .count();
        if runs < if digit(&body[0]) { 2 } else { 3 } {
            return false;
        }
        !beside_a_set || written_as_a_share(&chars[at[k + 3]..=at[k + 2 + body.len()]])
    })
}

/// A long unbroken piece, or five groups in a row of one length. Words of a
/// note are neither.
fn written_as_a_share(span: &[char]) -> bool {
    let lengths: Vec<usize> = span
        .split(|c| !c.is_alphanumeric())
        .map(<[char]>::len)
        .filter(|&n| n > 0)
        .collect();
    lengths.iter().any(|&n| n >= 16) || lengths.windows(5).any(|w| w.iter().all(|&n| n == w[0]))
}

/// **A binary PSBT is not scanned for ms1 text.** It is recognised first,
/// exactly as §8.2e's sniff does (outer whitespace trim only, then the magic
/// `psbt\xff`), because `0x09`, `0x0a` and `0x20` are ordinary bytes inside one
/// and no "line" or "token" of it is text: bytes that happened to read
/// `\nms1` inside a PSBT would otherwise refuse a valid transaction.
fn is_binary_psbt(raw: &[u8]) -> bool {
    let start = raw
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(raw.len());
    raw[start..].starts_with(b"psbt\xff")
}

/// §8.9: **refuse secret material, as `me` already does for `ms1`.**
///
/// **This must run BEFORE §8.2e.** Both refuse, and neither shows a byte of the
/// input, but only this one can say what is wrong: that an `ms1` string is a
/// secret and not a transaction.
pub fn secret_guard(raw: &[u8], verb: &str) -> Result<(), Refusal> {
    refuse_ms1(raw, verb, false)
}

/// [`secret_guard`] for the verbs that read mt1 strings, where a note may
/// stand beside the set.
pub fn strings_secret_guard(raw: &[u8], verb: &str) -> Result<(), Refusal> {
    refuse_ms1(raw, verb, true)
}

fn refuse_ms1(raw: &[u8], verb: &str, reads_strings: bool) -> Result<(), Refusal> {
    if is_binary_psbt(raw) {
        return Ok(());
    }
    let text = String::from_utf8_lossy(raw).to_ascii_lowercase();
    let (segments, has_set) = outside_the_set(&text);
    // The first 64 bytes are also judged by their start alone, so that nothing
    // beginning `ms1`, however mangled, reaches a refusal that quotes its first
    // bytes (§8.2e). Beside a set a reading verb quotes none, and `ms1 is in
    // the safe` is a note.
    let head: String = raw
        .iter()
        .take(64)
        .map(|&b| (b as char).to_ascii_lowercase())
        .collect();
    let by_head = !(reads_strings && has_set)
        && (head.trim_start().starts_with("ms1") || head.contains("\nms1"));
    if !by_head && !segments.iter().any(|s| ms1_written_in(s, has_set)) {
        return Ok(());
    }
    // A line break may put an incidental ms1 at a base64 boundary.
    // Only a complete parsed object establishes that every byte belongs to it.
    if let Ok(crate::input::Input::Psbt(bytes)) = crate::input::sniff(raw) {
        let mut rest = bytes.as_slice();
        if bitcoin::Psbt::deserialize_from_reader(&mut rest).is_ok() && rest.is_empty() {
            return Ok(());
        }
    }
    // The refusal NEVER interpolates the input. Not a prefix, not a length in
    // characters, not "what was seen" -- an ms1 body is secret seed entropy and
    // this message is the second place it would land.
    Err(Refusal::new(
        Exit::INVALID,
        verb,
        "§8.9",
        "the input is ms1 — SECRET seed entropy",
        "ms1 is a codex32 secret share: whoever holds enough of them holds the \
         wallet. mt engraves TRANSACTIONS, which are bearer but spend only what \
         they already commit to; a seed is bearer over everything, forever. mt \
         will not read it, will not echo it, and has not printed any part of it \
         above.",
    )
    .with_remedy(
        "If you meant to engrave a seed, that is `me` with a SeedHammer, entered by \
         hand on the device — never through a tool that could log it.",
    ))
}

// ── helpers ─────────────────────────────────────────────────────────────────

/// Virtual size, for the fee rate. Weight units, rounded up to vbytes.
fn vsize(tx: &Transaction) -> usize {
    tx.weight().to_vbytes_ceil() as usize
}

/// Satoshis as BTC, in the 8-decimal form every refusal message uses.
fn btc(sat: u64) -> String {
    format!("{}.{:08} BTC", sat / 100_000_000, sat % 100_000_000)
}

/// Thousands separators, so a big number in a verdict line is readable.
fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// io-lib 0.1.5 writes a stream alias through the descriptor, but compares
/// it by path. On macOS fdesc paths need not identify the underlying file.
/// Use the writer's alias rules and compare the open regular file instead.
#[cfg(unix)]
fn stream_output_matches(fd: i32, input: mnemonic_io_lib::write::Endpoint<'_>) -> bool {
    use mnemonic_io_lib::write::Endpoint;
    use std::os::fd::{AsFd, FromRawFd, OwnedFd};
    use std::os::unix::fs::MetadataExt;

    fn descriptor_metadata(fd: i32) -> Option<std::fs::Metadata> {
        let owned = match fd {
            0 => std::io::stdin().as_fd().try_clone_to_owned().ok()?,
            1 => std::io::stdout().as_fd().try_clone_to_owned().ok()?,
            2 => std::io::stderr().as_fd().try_clone_to_owned().ok()?,
            _ => {
                // SAFETY: this fcntl command takes an integer minimum fd.
                // An invalid descriptor returns -1. Never own the caller's fd.
                let dup = unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 3) };
                if dup < 0 {
                    return None;
                }
                // SAFETY: fcntl returned a fresh descriptor owned here.
                unsafe { OwnedFd::from_raw_fd(dup) }
            }
        };
        std::fs::File::from(owned).metadata().ok()
    }

    let Some(out) = descriptor_metadata(fd).filter(|m| m.is_file()) else {
        return false;
    };
    let source = match input {
        Endpoint::Stdin => descriptor_metadata(0),
        Endpoint::Stdout => descriptor_metadata(1),
        Endpoint::Path(p) => match crate::stdio_contract::stdio_alias_of(p) {
            Some(n) => descriptor_metadata(n),
            None => std::fs::metadata(p).ok(),
        },
    };
    source.is_some_and(|m| m.is_file() && m.dev() == out.dev() && m.ino() == out.ino())
}

/// §8.2i — the output is never one of the inputs (FIX_bh1119_mt_output_writes
/// Q1). `output` is `encode`'s or `repair`'s `--out` (else standard output) or
/// the standard output of `decode` and `inspect`; `input` is `--in`, else standard input, or
/// `None` when argv material was admitted and there is no input to compare. `flag` is the
/// one that names the input: `--in`, or `encode`'s `--parent`.
/// Identity is `mnemonic_io_lib::write::same_file`'s (dev and ino, symlinks
/// followed, hard links equal).
pub fn same_file_guard(
    verb: &str,
    output: mnemonic_io_lib::write::Endpoint<'_>,
    input: Option<mnemonic_io_lib::write::Endpoint<'_>>,
    flag: &str,
) -> Result<(), Refusal> {
    use mnemonic_io_lib::write::{Endpoint, same_file};
    let Some(input) = input else {
        return Ok(());
    };
    // A stream alias is decided ONLY by the descriptor comparison (N1-a, as
    // md's S3): it is never also run through `same_file`, so Linux CI runs the
    // code macOS runs. A descriptor that cannot be duplicated is no match.
    // Every other output keeps the library's `same_file`.
    #[cfg(unix)]
    let alias = match output {
        Endpoint::Path(p) => crate::stdio_contract::stdio_alias_of(p),
        _ => None,
    };
    #[cfg(not(unix))]
    let alias: Option<i32> = None;
    let same = match alias {
        #[cfg(unix)]
        Some(fd) => stream_output_matches(fd, input),
        _ => same_file(output, &[input]).is_some(),
    };
    if !same {
        return Ok(());
    }
    // §6j J9: a file is named by its flag, never by its path.
    let name = |e: &Endpoint<'_>, flag: &str, std_name: &str| match e {
        Endpoint::Path(_) => format!("the {flag} file"),
        _ => std_name.to_string(),
    };
    let out = name(&output, "--out", "standard output");
    let inp = name(&input, flag, "standard input");
    let mechanism = if matches!(output, Endpoint::Path(_)) {
        "They are one file (the same path, a symlink, a hard link or a redirected stream), so \
         writing the output would replace the input mt is reading."
    } else {
        "They are one file (the same path, a symlink, a hard link or a redirected stream), so the \
         output would go into the file mt reads its input from. A > redirect \
         empties that file before mt starts and a >> redirect appends to it, so \
         check that it still holds what you expect."
    };
    Err(Refusal::new(
        Exit::REFUSED,
        verb,
        "§8.2i",
        format!("{out} is the same file as {inp}"),
        mechanism,
    )
    .with_remedy("Write to a new name.")
    .with_purge_if(
        [&output, &input]
            .iter()
            .any(|e| matches!(e, Endpoint::Path(p) if dense_value(&p.to_string_lossy()))),
    ))
}

#[cfg(test)]
mod mode_wording_tests {
    use super::{grants_read, grants_write, mode_grants};

    /// **The table is the gate, and 0620 is the row that matters.**
    ///
    /// Every other row passes under the shipped hard-coded sentence too — they
    /// are here so a "fix" that merely renamed the constant cannot pass, and so
    /// the asymmetric case, which no single sentence can describe, has a pinned
    /// answer.
    #[test]
    fn every_clause_is_true_of_the_mode_it_describes() {
        for (mode, want) in [
            // The shipped sentence was right about this one and only this one.
            (0o644, "grant read to group and others"),
            // THE ROW THE OLD WORDING GOT WRONG TWICE: not read, and not
            // `other` at all.
            (0o620, "grant write to the group"),
            (0o640, "grant read to the group"),
            (0o604, "grant read to others"),
            // 0660 is the GROUP alone -- `other` is 0. Written wrong on the
            // first pass ("group and others") and caught here, which is the
            // point of pinning the strings rather than eyeballing them.
            (0o660, "grant read and write to the group"),
            (0o666, "grant read and write to group and others"),
            // ASYMMETRIC. One clause cannot cover it, which is why the classes
            // are described separately rather than with a shared adjective.
            (
                0o664,
                "grant read and write to the group and read to others",
            ),
            (0o710, "grant execute to the group"),
            (0o777, "grant read, write and execute to group and others"),
            // Never reached from either call site -- both mask on `0o077`
            // first -- and total anyway, so the wording cannot be what panics
            // on a funds path.
            (0o600, "grant nothing to group or others"),
        ] {
            assert_eq!(
                mode_grants(mode),
                want,
                "mode {mode:04o} is described as something it is not"
            );
        }
    }

    /// The two predicates the hazard sentences branch on, at the mode that
    /// separates mt's mask from me's.
    #[test]
    fn the_write_only_mode_is_exactly_the_one_a_read_mask_cannot_see() {
        assert!(!grants_read(0o620), "0620 & 0o044 == 0");
        assert!(grants_write(0o620), "...and it is group-WRITABLE");
        assert!(grants_read(0o644));
        assert!(!grants_write(0o644));
        assert!(!grants_read(0o600) && !grants_write(0o600));
    }
}

#[cfg(test)]
mod argv_carrier_tests {
    use super::{Carrier, argv_carrier};

    /// C2: the elided arm's threshold is 37 squashed symbols, its exclusions
    /// are a `1`/`b`/`i`/`o` anywhere and an all-hex run, and the grouped forms
    /// are read through the same squash the reader uses.
    #[test]
    fn c2_the_elided_arm_starts_at_37_bech32_symbols() {
        assert_eq!(argv_carrier(&"q".repeat(36)), None);
        assert_eq!(argv_carrier(&"q".repeat(37)), Some(Carrier::ElidedMt1));
        // Grouped: 37 symbols across groups is the same run.
        let g = "qqqq ".repeat(9) + "q";
        assert_eq!(argv_carrier(&g), Some(Carrier::ElidedMt1));
        // One symbol outside the charset anywhere and it is not a chunk.
        for bad in ['1', 'b', 'i', 'o', '.', '/', '_'] {
            let s = format!("{}{bad}{}", "q".repeat(20), "q".repeat(20));
            assert_eq!(argv_carrier(&s), None, "{bad:?}");
        }
        // All hex (a txid, a fingerprint run): never a chunk.
        assert_eq!(argv_carrier(&"ca5e".repeat(16)), None);
        // An HRP'd bech32 string of another format carries a `1`.
        assert_eq!(argv_carrier(&format!("md1{}", "q".repeat(60))), None);
    }

    #[test]
    fn c2_grouped_prefixed_and_flag_joined_forms_are_mt1() {
        let body = "q".repeat(40);
        for s in [
            format!("mt1{body}"),
            format!("MT1 {}", "QQQQ ".repeat(10)),
            format!("mt1-{}", "qqqq-".repeat(10)),
            format!("mtl{body}"),
            format!("  mt1 {body}\n"),
            format!("--in=mt1 {body}"),
        ] {
            assert_eq!(argv_carrier(&s), Some(Carrier::Mt1), "{s:?}");
        }
        // The filename control: `.` and `1`s in the body keep it out.
        assert_eq!(
            argv_carrier("mt1-2026-08-23-cold-storage-transfer.txt"),
            None
        );
        // A short flag value is never a carrier.
        assert_eq!(argv_carrier("--separator= "), None);
    }

    /// L1 review r1 C1: the reader's confusables, at most 4 to a piece, in the
    /// prefixed arm; never in the elided arm.
    #[test]
    fn c1_the_mt1_arm_takes_up_to_four_of_the_readers_confusables() {
        let body = "q".repeat(40);
        for c in ['1', 'b', 'i', 'o'] {
            let one = format!("mt1{c}{body}");
            assert_eq!(argv_carrier(&one), Some(Carrier::Mt1), "{c:?}");
        }
        let four = format!("mt1oibq{body}1");
        assert_eq!(argv_carrier(&four), Some(Carrier::Mt1));
        let five = format!("mt1oibq{body}11");
        assert_eq!(argv_carrier(&five), None);
        // Per piece: two strings with 4 each are both still strings.
        let two = format!("mt1oooo{body} mt1bbbb{body}");
        assert_eq!(argv_carrier(&two), Some(Carrier::Mt1));
        // The elided arm stays strict.
        assert_eq!(argv_carrier(&format!("o{}", "q".repeat(40))), None);
    }

    /// L1 review r1 C1: format characters and the dash family are dropped,
    /// edge punctuation trimmed, each piece's edges too.
    #[test]
    fn c1_format_characters_dashes_and_edge_punctuation_are_not_material() {
        let s = format!("mt1{}", "q".repeat(40));
        for t in [
            format!("{s}."),
            format!("{s},"),
            format!("\"{s}\""),
            format!("'{s}'"),
            format!("`{s}`"),
            format!("({s})"),
            format!("[{s}]"),
            format!("<{s}>;"),
            format!("\u{201C}{s}\u{201D}"),
            format!("\u{2018}{s}\u{2019}"),
            format!("\u{FEFF}{s}"),
            format!("mt1{}\u{200B}{}", "q".repeat(20), "q".repeat(20)),
            format!("mt1{}\u{00AD}{}", "q".repeat(20), "q".repeat(20)),
            format!("mt1{}\u{2011}{}", "q".repeat(20), "q".repeat(20)),
            format!("mt1{}\u{2013}{}", "q".repeat(20), "q".repeat(20)),
            format!("mt1{}\u{2212}{}", "q".repeat(20), "q".repeat(20)),
            format!("{s},{s}"),
            format!("{s}; {s}"),
        ] {
            assert_eq!(argv_carrier(&t), Some(Carrier::Mt1), "{t:?}");
        }
        // Punctuation INSIDE a piece is not trimmed: that is a filename.
        assert_eq!(
            argv_carrier(&format!("mt1{}.{}", "q".repeat(20), "q".repeat(20))),
            None
        );
    }

    /// L1 review r1 C1: `name=value` without `--`, and odd-length hex.
    #[test]
    fn c1_name_equals_value_and_odd_hex_are_read() {
        let s = format!("mt1{}", "q".repeat(40));
        assert_eq!(argv_carrier(&format!("in={s}")), Some(Carrier::Mt1));
        assert_eq!(argv_carrier(&format!("-i={s}")), Some(Carrier::Mt1));
        assert_eq!(
            super::split_flag_value(&format!("in={s}")),
            (Some("in"), s.as_str())
        );
        let hex = "02".repeat(60);
        assert_eq!(argv_carrier(&hex), Some(Carrier::Transaction));
        assert_eq!(argv_carrier(&hex[1..]), Some(Carrier::Transaction));
        assert_eq!(
            argv_carrier(&format!("\"{hex}\";")),
            Some(Carrier::Transaction)
        );
        assert_eq!(
            argv_carrier(&format!("'cHNidP8{}", "A".repeat(80))),
            Some(Carrier::Transaction)
        );
        // 99 hex digits is not.
        assert_eq!(argv_carrier(&hex[..99]), None);
    }

    /// L1 review r1 I2: an elided chunk is laid out as mt prints one or an
    /// operator copies one: unbroken, or groups of one length, the last no
    /// longer, line by line. Prose has ragged words.
    #[test]
    fn i2_an_elided_chunk_must_be_laid_out_as_a_chunk() {
        let q = "q".repeat(44);
        let grouped = |n: usize, sep: &str| {
            q.chars()
                .collect::<Vec<_>>()
                .chunks(n)
                .map(|c| c.iter().collect::<String>())
                .collect::<Vec<_>>()
                .join(sep)
        };
        assert_eq!(argv_carrier(&q), Some(Carrier::ElidedMt1));
        for (n, sep) in [(4, " "), (5, "\t"), (6, "-"), (7, "  ")] {
            assert_eq!(
                argv_carrier(&grouped(n, sep)),
                Some(Carrier::ElidedMt1),
                "{n} {sep:?}"
            );
        }
        // Two lines, each grouped on its own.
        let two = format!("{}\n{}", grouped(4, " "), grouped(5, " "));
        assert_eq!(argv_carrier(&two), Some(Carrier::ElidedMt1));
        // Ragged: prose, and a last group longer than the rest.
        assert_eq!(
            argv_carrier("the rent and the tax payment due next week sent at dawn"),
            None
        );
        assert_eq!(
            argv_carrier("the-rent-and-the-tax-payment-due-next-week-sent-at-dawn"),
            None
        );
        let longer_last = format!("{} {}", "qqqq ".repeat(9).trim_end(), "qqqqqqqq");
        assert_eq!(argv_carrier(&longer_last), None);
    }

    /// L1 review r2 I-2: a piece that uses a confusable must also be laid
    /// out as a string; the one shape still refused is stated in §8.2f.
    #[test]
    fn i2r2_a_confusable_piece_needs_a_strings_layout() {
        for t in [
            "mt1-plates-scanned-twenty-third-august-at-the-bank",
            "mtl-transfer-to-the-cold-wallet-at-the-safe-deposit",
            "MTL quarterly payment and the rent due next week sent at dawn",
            "m t 1 quarterly payment and the rent due next week sent at dawn",
        ] {
            assert_eq!(argv_carrier(t), None, "{t:?}");
        }
        // A string with a typo keeps its grouping, so it is still a string.
        let body = "qpzr".repeat(10);
        let typo = format!(
            "mt1o {}",
            body.chars()
                .collect::<Vec<_>>()
                .chunks(4)
                .map(|c| c.iter().collect::<String>())
                .collect::<Vec<_>>()
                .join(" ")
        );
        assert_eq!(argv_carrier(&typo), Some(Carrier::Mt1), "{typo:?}");
        // The residual: an unbroken name with at most 4 confusables.
        assert_eq!(
            argv_carrier("mt1strings2026augusttwentythirdcopyatthebank"),
            Some(Carrier::Mt1)
        );
    }

    /// L1 review r2 I-1: the one rule for showing a typed value.
    #[test]
    fn i1r2_a_dense_value_is_named_by_position() {
        use super::dense_value;
        assert!(!dense_value("/home/bcg/tx.psbt"));
        assert!(!dense_value(" "));
        assert!(dense_value(&format!("mt1p.{}", "qq8q.".repeat(10))));
        assert!(dense_value(&format!("mt1p/{}", "qq8q/".repeat(10))));
        assert!(dense_value(&"ab".repeat(19)));
        // Under 37 letters and digits, shown as typed.
        assert!(!dense_value(&"ab.".repeat(18)));
    }

    /// L1 review r3 I-1: the legend's label rule.
    #[test]
    fn i1r3_a_label_is_printed_unless_it_holds_a_bearer_word() {
        use super::shown_label;
        for l in [
            "the rent and the tax payment due next week sent at dawn",
            "the-rent-and-the-tax-payment-due-next-week-sent-at-dawn",
            &"ab12".repeat(16),
        ] {
            assert_eq!(shown_label("--to-label", l), l);
        }
        let dotted = format!("mt1p.{}", "qq8q.".repeat(12));
        assert!(shown_label("--to-label", &dotted).starts_with("the --to-label value ("));
    }

    /// What `--allow-argv-secret` hands the verb: dashes and edge punctuation
    /// read as spaces, format characters dropped.
    #[test]
    fn c1_the_admitted_form_is_what_the_reader_reads() {
        use super::admitted_form;
        assert_eq!(
            admitted_form(
                Carrier::Mt1,
                "\u{201C}mt1-qqqq\u{2013}pp\u{200B}pp.\u{201D}"
            ),
            "mt1 qqqq pppp"
        );
        assert_eq!(admitted_form(Carrier::Mt1, "mt1qq,mt1pp"), "mt1qq mt1pp");
        assert_eq!(
            admitted_form(Carrier::Transaction, "\"02 00-ab\";"),
            "0200ab"
        );
    }
}

#[cfg(test)]
mod ms1_charset_tests {
    use super::ms1_written_in;

    /// mt-t1-t2-unpinned-conditions: what follows `ms1` is a share only when
    /// it is mostly bech32. The first row is the control of the second.
    #[test]
    fn mt_t1_t2_unpinned_conditions_bech32_charset() {
        assert!(ms1_written_in("x ms1 a2a3a4a5a6a7a8a9a0a2a3x", false));
        assert!(!ms1_written_in("x ms1 b2b3b4b5b6b7b8b9b0b2b3x", false));
    }
}

#[cfg(test)]
mod half_signed_multisig_tests {
    /// A P2WSH multisig may hold 20 keys (`MAX_PUBKEYS_PER_MULTISIG`), and a count
    /// above 16 is a one-byte push, not `OP_1`..`OP_16`. A bare multisig's script is
    /// the spent output's. No signature at all is not "half-signed".
    #[test]
    fn mt_half_signed_multisig_large_and_bare() {
        let mut der = vec![0x30, 68, 2, 32];
        der.extend([0x11u8; 32]);
        der.extend([2, 32]);
        der.extend([0x22u8; 32]);
        der.push(1);
        let count = |n: u8| {
            if n > 16 { vec![1, n] } else { vec![0x50 + n] }
        };
        let script = |m: u8, n: u8| {
            let mut s = count(m);
            for i in 1..=n {
                s.extend([33, 2]);
                s.extend([i; 32]);
            }
            s.extend(count(n));
            s.push(0xae);
            s
        };
        let judge = |witness: bitcoin::Witness, script_sig: Vec<u8>, spent: Option<Vec<u8>>| {
            let tx = bitcoin::Transaction {
                version: bitcoin::transaction::Version::TWO,
                lock_time: bitcoin::absolute::LockTime::ZERO,
                input: vec![bitcoin::TxIn {
                    script_sig: script_sig.into(),
                    witness,
                    ..Default::default()
                }],
                output: vec![],
            };
            super::multisig_complete_guard(&tx, &[spent.map(Into::into)])
                .err()
                .map(|r| r.verdict)
        };
        let short = |filled: u8, m: u8| {
            Some(format!(
                "input 0 is half-signed: {filled} of {m} required signatures present"
            ))
        };
        for (m, n) in [(2, 3), (16, 16), (2, 17), (11, 20), (17, 18), (20, 20)] {
            let wsh = |filled: u8| {
                let mut w = vec![vec![]];
                w.extend((0..m).map(|i| if i < filled { der.clone() } else { vec![] }));
                w.push(script(m, n));
                judge(bitcoin::Witness::from_slice(&w), vec![], None)
            };
            assert_eq!(wsh(m - 1), short(m - 1, m), "{m} of {n}");
            assert_eq!(wsh(m), None, "{m} of {n} finished");
            assert_eq!(
                wsh(0),
                None,
                "{m} of {n} unsigned: the no-signature check's"
            );
        }
        let sig_script = |filled: usize| {
            let mut s = vec![0u8];
            for _ in 0..filled {
                s.push(der.len() as u8);
                s.extend(&der);
            }
            s
        };
        let bare = |filled| {
            judge(
                bitcoin::Witness::new(),
                sig_script(filled),
                Some(script(2, 3)),
            )
        };
        assert_eq!(bare(1), short(1, 2));
        assert_eq!(bare(2), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A transaction without witness whose one output script is `len` bytes.
    fn with_script_of(len: usize) -> Transaction {
        Transaction {
            version: bitcoin::transaction::Version::TWO,
            lock_time: bitcoin::absolute::LockTime::ZERO,
            input: vec![bitcoin::TxIn::default()],
            output: vec![bitcoin::TxOut {
                value: bitcoin::Amount::ZERO,
                script_pubkey: bitcoin::ScriptBuf::from(vec![0x6a; len]),
            }],
        }
    }

    #[test]
    fn the_relay_limit_is_400_000_weight_units() {
        let at = with_script_of(99_936);
        assert_eq!(at.weight().to_wu(), 400_000);
        assert!(size_warning(&at).is_none());
        let over = with_script_of(99_937);
        assert_eq!(over.weight().to_wu(), 400_004);
        let headline = size_warning(&over).unwrap().headline;
        assert!(headline.contains("100,001 vB"), "{headline}");
    }
}
