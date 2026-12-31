//! `encode --parent`: the transactions that made the coins which the payment spends.
//!
//! A transaction names a coin by the id of the transaction that made it, and the id is
//! the hash of that transaction without its witnesses. So the bytes of a parent prove
//! the script and the amount of the coin, with no node and nobody's word: the same
//! binding as a PSBT's `non_witness_utxo` (§8.2d). It is the only way to tell the empty
//! spend of a pay-to-anchor output from an input that nobody signed, where no node
//! knows the coin because the parent has not been sent.
//!
//! It does not prove that the parent is signed, or in a block, or that the coin is
//! still unspent. Where an input of the parent is empty, `encode` warns: signing
//! an input that is not native segwit or taproot changes the id.

use crate::exit::Exit;
use crate::refusal::{Refusal, Warning};
use crate::{input, validate};
use bitcoin::{Transaction, TxOut};
use std::path::PathBuf;

/// What the `--parent` files say.
pub struct Parents {
    /// The coin of each input that spends an output of a parent.
    pub coins: Vec<Option<Coin>>,
    pub warnings: Vec<Warning>,
}

/// A coin, and the number of outputs of the transaction that made it.
pub struct Coin {
    pub out: TxOut,
    pub outputs: usize,
    /// The coins that the parent spends.
    pub spends: Vec<bitcoin::OutPoint>,
}

/// §1.1: `--parent` takes a file. Judged from the command line alone, before a read.
pub fn takes_a_file_guard(paths: &[PathBuf]) -> Result<(), Refusal> {
    // `/dev/stdin` and the like too.
    let stdin = |p: &PathBuf| crate::stdio_contract::stdio_alias_of(p) == Some(0);
    if !paths.iter().any(|p| p.as_os_str() == "-" || stdin(p)) {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::USAGE,
        "encode",
        "§1.1",
        "--parent takes a file, not standard input",
        "Standard input is for the transaction that you encode.",
    )
    .with_remedy("Save the parent's raw hex to a file and name it. A file named `-` is `./-`."))
}

/// Read each `--parent` file, and find the coin of every input that spends one.
pub fn of(paths: &[PathBuf], tx: &Transaction) -> Result<Parents, Refusal> {
    let mut coins: Vec<Option<Coin>> = tx.input.iter().map(|_| None).collect();
    let mut warnings = Vec::new();
    // Every coin that is spent here, and by whom: no two transactions can spend one.
    let mut taken: std::collections::BTreeMap<_, _> =
        tx.input.iter().map(|i| (i.previous_output, None)).collect();
    for path in paths {
        let parent = read(path)?;
        warnings.extend(validate::file_mode_warning(Some(path), "--parent"));
        let txid = parent.compute_txid();
        // First: what follows speaks of a parent that this payment needs.
        if !tx.input.iter().any(|i| i.previous_output.txid == txid) {
            return Err(Refusal::new(
                Exit::INVALID,
                "encode",
                "§8.2d",
                format!("no input spends an output of the --parent transaction {txid}"),
                "--parent is the transaction that made a coin which this payment spends. Its \
                 id must be the one that the input names. This one is another transaction, or \
                 a changed copy of the right one.",
            )
            .with_remedy(
                "Give the right parent, or leave --parent out. `mt inspect` shows the ids that \
                 the inputs of a payment name.",
            ));
        }
        can_exist_guard(&parent, &txid)?;
        let again = taken.values().any(|by| *by == Some(txid));
        if !again {
            warnings.extend(not_signed_warning(&parent, &txid));
        }
        for (n, i) in tx.input.iter().enumerate() {
            if i.previous_output.txid != txid {
                continue;
            }
            let vout = i.previous_output.vout;
            let Some(coin) = parent.output.get(vout as usize) else {
                return Err(Refusal::new(
                    Exit::INVALID,
                    "encode",
                    "§8.2d",
                    format!(
                        "input {n} spends output {vout} of {txid}, which has {} output(s)",
                        parent.output.len()
                    ),
                    "The --parent file holds that very transaction: its bytes hash to the id \
                     that the input names. It has no such output, so the coin does not exist \
                     and no node will ever accept this payment.",
                )
                .with_remedy("Build the payment again in the wallet."));
            };
            coins[n] = Some(Coin {
                out: coin.clone(),
                outputs: parent.output.len(),
                spends: parent.input.iter().map(|i| i.previous_output).collect(),
            });
        }
        // The input of a coinbase names no coin.
        for i in parent.input.iter().filter(|i| !i.previous_output.is_null()) {
            let by = taken.insert(i.previous_output, Some(txid));
            one_coin_twice_guard(&txid, &i.previous_output, by)?;
        }
    }
    Ok(Parents { coins, warnings })
}

/// A coin of a transaction that no node will take never exists.
fn can_exist_guard(parent: &Transaction, txid: &bitcoin::Txid) -> Result<(), Refusal> {
    let mut spent = std::collections::BTreeSet::new();
    let twice = parent
        .input
        .iter()
        .position(|i| !spent.insert(i.previous_output));
    let why = if parent.input.is_empty() {
        "it has 0 inputs".to_owned()
    } else if let Some(v) = validate::output_range_verdict(parent) {
        v
    } else if let Some(n) = twice {
        format!("its input {n} spends a coin that another input spends too")
    } else {
        return Ok(());
    };
    Err(Refusal::new(
        Exit::INVALID,
        "encode",
        "§8.2b",
        format!("the --parent transaction {txid} can never be valid: {why}"),
        "No node will take that transaction, so its coin will never exist and this payment \
         can never be sent.",
    )
    .with_remedy("Build the parent and the payment again in the wallet."))
}

/// Signing an input that takes a scriptSig changes the id, and the payment then names a
/// transaction that will never exist.
fn not_signed_warning(parent: &Transaction, txid: &bitcoin::Txid) -> Option<Warning> {
    let empty: Vec<usize> = (0..)
        .zip(&parent.input)
        .filter(|(_, i)| validate::input_is_empty(i))
        .map(|(n, _)| n)
        .collect();
    let which = match &empty[..] {
        [] => return None,
        [n] => format!("its input {n} is empty"),
        all => {
            let n: Vec<String> = all.iter().map(usize::to_string).collect();
            format!("its inputs {} are empty", n.join(", "))
        }
    };
    Some(Warning::new(
        format!("the --parent transaction {txid} is perhaps not signed: {which}."),
        "Where such an input spends a pay-to-anchor output, nothing is missing. Where it \
         spends a legacy or a nested segwit coin, signing it gives the transaction another \
         id, and this payment can then never be sent: sign the parent first, build and sign \
         this payment on the signed one, and name the signed file. Where it spends a native \
         segwit or taproot coin, the id stays as it is.",
    ))
}

fn read(path: &std::path::Path) -> Result<Transaction, Refusal> {
    let raw = std::fs::read(path).map_err(|e| {
        Refusal::new(
            Exit::IO,
            "encode",
            "§8.2e",
            "cannot read the --parent file",
            format!("The file could not be opened: {e}."),
        )
        .with_purge_if(validate::dense_value(&path.to_string_lossy()))
    })?;
    let raw = input::without_mark(raw);
    // Before any message can name a byte of it.
    validate::secret_guard(&raw, "encode")?;
    // Whether it is signed is not asked: the id does not cover the witnesses.
    std::str::from_utf8(&raw)
        .ok()
        .map(|t| t.split_whitespace().collect::<String>())
        .and_then(|t| bitcoin::consensus::encode::deserialize_hex(&t).ok())
        .ok_or_else(|| {
            Refusal::new(
                Exit::INVALID,
                "encode",
                "§8.2e",
                "the --parent file is not one raw transaction in hex",
                "mt reads the parent as the hex of one whole transaction, signed or not.",
            )
            .with_remedy(
                "With Bitcoin Core: `bitcoin-cli getrawtransaction <txid>` for a parent that \
                 is sent, or the `hex` field of the answer that signed it.",
            )
        })
}

/// §6a: an amount from elsewhere that the parent disproves.
pub fn amount_guard(n: usize, claimed: u64, made: u64) -> Result<(), Refusal> {
    if claimed == made {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::NO,
        "encode",
        "§6a",
        format!("input {n}: the amount given is {claimed} sat but the --parent transaction says {made} sat"),
        "The parent's bytes hash to the id that the input names, so its amount is the \
         right one. The fee would be wrong by the difference.",
    )
    .with_remedy(
        "If you typed the amount with --input-value, check it, or leave it out. If a PSBT \
         names it, export the PSBT again from the wallet that built it.",
    ))
}

/// Core has judged the signatures, with coins that it does not have itself.
pub fn coins_not_seen_warning(inputs: &[usize]) -> Warning {
    let (coin, why) = if let [n] = inputs {
        (
            format!("the coin of input {n}"),
            "it. The transaction that made it has not been sent yet or was replaced by another \
             one, or that coin is spent already",
        )
    } else {
        let n: Vec<String> = inputs.iter().map(usize::to_string).collect();
        (
            format!("the coins of inputs {}", n.join(", ")),
            "them. A transaction that made one of them has not been sent yet or was replaced by \
             another one, or one of those coins is spent already",
        )
    };
    Warning::new(
        format!("the node does not have {coin}."),
        format!(
            "The signatures were checked with what --parent says of {why}, or this node is not \
             synced or is on another network: mt cannot tell which. {KEEP_THE_PARENT}"
        ),
    )
}

const KEEP_THE_PARENT: &str = "This payment can only be sent after its parent, or together \
     with it. Keep the parent too, signed. mt has not judged the parent itself: encode it too.";

/// `--offline`: nobody knows whether the parent is in a block.
pub fn depends_on_a_parent_warning(coins: &[Option<Coin>]) -> Option<Warning> {
    let inputs: Vec<String> = (0..coins.len())
        .filter(|&n| coins[n].is_some())
        .map(|n| n.to_string())
        .collect();
    let named = match &inputs[..] {
        [] => return None,
        [n] => format!("input {n} spends a coin"),
        all => format!("inputs {} spend coins", all.join(", ")),
    };
    Some(Warning::new(
        format!("{named} of a --parent transaction."),
        format!(
            "Without a node mt cannot tell whether that transaction is in a block or was \
             replaced by another one, or whether the coin is still there. {KEEP_THE_PARENT}"
        ),
    ))
}

/// The node has the parent, or an output of it or of this payment, in a block, so a coin
/// of the parent that the node does not have is spent. Without a transaction index the
/// node cannot say by what.
pub fn coin_gone_guard(n: usize, outpoint: &str, gone: bool) -> Result<(), Refusal> {
    if !gone {
        return Ok(());
    }
    Err(Refusal::new(
        Exit::NO,
        "encode",
        "§8.5",
        format!("input {n} ({outpoint}) is spent already"),
        "The node has the --parent transaction, or this payment, in a block. So the coin that \
         this payment takes was there and is gone. Another payment took it, or this very \
         payment is in a block already. mt cannot tell which: the node has no synced \
         transaction index.",
    )
    .with_remedy(LOOK_IT_UP))
}

const LOOK_IT_UP: &str = "Look up this payment's txid before you build another one: if it is \
     in a block, a second payment would pay twice. Look for its outputs too: made again on \
     another parent, or with a legacy input, the payment is there under another txid. If it is \
     not there, build a new transaction from outputs that are still unspent.";

/// The same, seen one step further back: a coin that the parent spends was in a block and is
/// gone, and the coin of the parent is not there.
pub fn own_coin_gone_guard(
    n: usize,
    outpoint: &str,
    gone: Option<bitcoin::OutPoint>,
) -> Result<(), Refusal> {
    let Some(coin) = gone else { return Ok(()) };
    Err(Refusal::new(
        Exit::NO,
        "encode",
        "§8.5",
        format!("input {n} ({outpoint}) is spent already or can never exist"),
        format!(
            "Its --parent transaction spends {coin}. The transaction that made that coin is in \
             a block, and the coin is not there. So another transaction took it, as one with a \
             higher fee does that replaces the parent. Or the parent was in a block, and the \
             coin that this payment takes is spent, perhaps by this very payment. Or that \
             transaction never had such an output, or it is one that nobody can spend. mt cannot \
             tell which: the node has no synced transaction index."
        ),
    )
    .with_remedy(LOOK_IT_UP))
}

/// The payment and all its parents must get into the chain, and one coin is spent once.
/// `by`: who spends it already, the payment (`Some(None)`) or a parent.
fn one_coin_twice_guard(
    parent: &bitcoin::Txid,
    coin: &bitcoin::OutPoint,
    by: Option<Option<bitcoin::Txid>>,
) -> Result<(), Refusal> {
    let other = match by {
        None => return Ok(()),
        Some(Some(same)) if same == *parent => return Ok(()),
        Some(Some(other)) => format!("the --parent transaction {other}"),
        Some(None) => "this payment".to_owned(),
    };
    Err(Refusal::new(
        Exit::INVALID,
        "encode",
        "§8.2b",
        format!("the --parent transaction {parent} and {other} spend the same coin ({coin})"),
        "Only one of the two can ever be in a block. This payment needs all its parents in one, \
         so it can never be sent.",
    )
    .with_remedy("Build the payment again in the wallet, from other coins."))
}

/// §8.5: a parent that is not sent, and whose own coin is spent in a block, never comes.
pub fn parent_dead_guard(
    n: usize,
    outpoint: &str,
    dead: Option<bitcoin::OutPoint>,
) -> Result<(), Refusal> {
    let Some(coin) = dead else { return Ok(()) };
    Err(Refusal::new(
        Exit::NO,
        "encode",
        "§8.5",
        format!("input {n} ({outpoint}) can never exist: its --parent transaction spends {coin}, which is spent already or never existed"),
        "The transaction that made that coin is in a block, and the coin is not there. Most often \
         another transaction took it, as one with a higher fee does that replaces the parent.",
    )
    .with_remedy(
        "Look for the transaction that took it. If the payment was already made again, by \
         that transaction itself, on it, or from other coins, do not build another one: it would \
         pay twice. If it was \
         not, build it again: on that transaction if it replaces the parent, else from other coins.",
    ))
}
