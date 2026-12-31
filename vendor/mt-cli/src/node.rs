//! Reaching a node — by **shelling out to `bitcoin-cli -stdin`**, never by
//! speaking JSON-RPC.
//!
//! `bitcoin-cli` already holds the RPC URL, the cookie or credentials, the
//! network, the datadir and the wallet selection. So §6a's *"the operator is
//! asked for nothing"* is true **by construction** rather than by adding a flag
//! they must fill in: `mt` works exactly when the operator's node works, with no
//! second place to configure and no way for `mt`'s idea of the node to drift
//! from `bitcoin-cli`'s.
//!
//! **`-stdin` is not optional, and the reason is §8.2f.** Arguments go on stdin,
//! one per line, never on the command line: `bitcoin-cli gettxout <txid> 0 false`
//! puts the txid in `ps` for every user on the machine. That is the same leak
//! §8.2f refuses for transactions — smaller, since a txid is not a bearer
//! instrument, but free to avoid. `bitcoin-cli`'s own help calls `-stdin`
//! *"recommended for sensitive information"*.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// The `--bitcoin-cli` path the operator named, if they named one.
static NAMED: OnceLock<PathBuf> = OnceLock::new();
/// The one stderr line naming a failed helper has been printed.
static SAID: AtomicBool = AtomicBool::new(false);
/// `--offline` was given: no `bitcoin-cli` is ever run.
static OFFLINE: AtomicBool = AtomicBool::new(false);

/// Say so on stderr when a `bitcoin-cli` keeps `mt` waiting.
static SAY_WAITING: AtomicBool = AtomicBool::new(false);

/// From here on a slow answer is named on stderr, once. Not for `--json`, whose
/// document may go to that stream.
pub fn say_when_waiting() {
    SAY_WAITING.store(true, Ordering::Relaxed);
}

/// While it lives, a thread waits to say whom `mt` waits for.
fn waiting_note() -> std::sync::mpsc::Sender<()> {
    let (answered, answer) = std::sync::mpsc::channel::<()>();
    if SAY_WAITING.load(Ordering::Relaxed) {
        std::thread::spawn(move || {
            use std::io::Write;
            use std::sync::mpsc::RecvTimeoutError;
            let slow = answer.recv_timeout(std::time::Duration::from_secs(3));
            if slow == Err(RecvTimeoutError::Timeout) && SAY_WAITING.swap(false, Ordering::Relaxed)
            {
                let _ = writeln!(
                    std::io::stderr(),
                    "mt: waiting for bitcoin-cli to answer. To go on without a node, stop this\n    \
                     and run it again with --offline."
                );
            }
        });
    }
    answered
}

/// `--offline` (ruling 2026-11-26, exit-code spec §2b item 1): from here on
/// [`Node::find`] runs nothing and answers "no node", even with a
/// `bitcoin-cli` on `PATH`. The run then takes the no-node path, and its
/// warnings say no node was asked rather than that none was reachable.
pub fn go_offline() {
    OFFLINE.store(true, Ordering::Relaxed);
}

/// Was `--offline` given?
pub fn is_offline() -> bool {
    OFFLINE.load(Ordering::Relaxed)
}

/// The head of every no-node warning: under `--offline` mt asked no node,
/// which is not the same statement as "none was reachable".
pub fn no_node_headline() -> &'static str {
    if is_offline() {
        "--offline: no node was asked"
    } else {
        "no bitcoind reachable"
    }
}

/// The no-node entry of a `--json` `warnings` array.
pub fn no_node_json_warning() -> String {
    if is_offline() {
        "--offline: no node was asked; nothing here is confirmed against the chain".to_string()
    } else {
        "no bitcoind reachable: nothing here is confirmed against the chain".to_string()
    }
}

/// The operator named `--bitcoin-cli` on the command line (exit-code spec R9),
/// even as `--bitcoin-cli bitcoin-cli`: naming it makes the node required.
/// From here on, a `bitcoin-cli` that is missing, cannot be started, fails,
/// or gives a reply mt cannot use adds IO (32) to the exit code (§3 test 2,
/// "failed or gone missing"). Only the DEFAULT `bitcoin-cli` that is absent
/// or failing is the offline path, a warning that sets nothing.
pub fn helper_named(path: &Path) {
    let _ = NAMED.set(path.to_path_buf());
}

/// Was `--bitcoin-cli` named on the command line?
pub fn is_named() -> bool {
    NAMED.get().is_some()
}

/// A call to a named helper failed, or its reply could not be used: note IO,
/// and say so once on stderr, naming the helper, so a typo and a node that is
/// down are told apart (R5). Core's real answers (a null `gettxout`, a
/// not-found from `getrawtransaction`, a `getindexinfo` without a txindex)
/// are answers and never come here.
fn helper_failed(reason: &dyn std::fmt::Display) {
    let Some(path) = NAMED.get() else {
        return;
    };
    crate::out::note(crate::exit::Exit::IO);
    if !SAID.swap(true, Ordering::Relaxed) {
        use std::io::Write;
        let _ = writeln!(
            std::io::stderr(),
            "mt: --bitcoin-cli {}: {reason}",
            crate::validate::shown_path("--bitcoin-cli", path)
        );
    }
}

/// `helper_failed`, then `v`: for the branches where a reply arrived but
/// carries nothing mt can use.
fn unusable<T>(v: T) -> T {
    helper_failed(&"gave a reply mt could not read");
    v
}

/// A node, or the absence of one.
#[derive(Debug, Clone)]
pub struct Node {
    cli: PathBuf,
}

/// What a node can say about an input's parent transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParentState {
    /// In a block. Combined with a null `gettxout`, this is the ONLY combination
    /// that means someone else spent the input.
    Confirmed,
    /// Found, unconfirmed. The engraving may still become live.
    InMempool,
    /// Not found. With `-txindex` this means it is genuinely not on chain;
    /// without it, the answer is simply unavailable.
    NotFound,
    /// No usable answer: the call failed with anything but Core's not-found
    /// (exit 5), or its reply is not an object whose `confirmations`, if
    /// present, is a non-negative integer. Never read as DEAD or PENDING.
    Unanswered,
}

/// What `getblockchaininfo` said about the chain (N4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainReply {
    /// A chain name mt knows (`main`, `test`, `testnet4`, `signet`, `regtest`).
    Known(bitcoin::Network),
    /// A string naming a chain mt does not know.
    Unrecognised,
    /// The call failed, or the reply is not a JSON object with a string `chain`.
    NotSaid,
}

/// One `bitcoin-cli -stdin` call: it answered (exit 0, stdout trimmed), or it
/// failed (could not run, or exited non-zero, keeping the exit code if any).
/// An empty answer is Core's null, not a failure.
enum Reply {
    Answered(String),
    Failed(Option<i32>),
}

/// What `gettxout` says about one outpoint, and what it cannot say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Utxo {
    /// Present in the UTXO set, with its value in satoshis.
    ///
    /// **"Unspent in the UTXO set", not "unspent".** `include_mempool` is
    /// `false` by ruling, so a conflicting spend already sitting unconfirmed
    /// still reads as present here.
    Unspent(u64),
    /// `gettxout` returned null: spent, or never existed, or the parent has not
    /// confirmed. Which of those it is takes a second question.
    Null,
    /// No usable answer: the call failed, or its reply was neither null nor an
    /// object whose `value` is an amount (N1, N2). Never read as `Null`.
    Unanswered,
}

/// What Bitcoin Core says of the signing data of one transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signatures {
    /// Core accepts every input with exactly the data it has.
    Right,
    /// The node has every coin, and Core does not accept these inputs, counted
    /// from 0. Empty where Core does not name one.
    Wrong(Vec<usize>),
    /// Nothing is known of them, and why.
    NotChecked(NotChecked),
}

/// Why [`Signatures::NotChecked`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotChecked {
    /// `--offline`, or no `bitcoin-cli` that answers.
    NoNode,
    /// The transaction itself is in a block, so its coins are gone.
    Confirmed,
    /// The node lacks a coin that the transaction spends.
    NoCoin,
    /// Bitcoin Core before 22.0. **Never asked there**: with a taproot input,
    /// `signrawtransactionwithkey` stops the whole of Bitcoin Core 0.21.
    OldCore,
    /// Bitcoin Core before 28.0, and an input spends a pay-to-anchor output, which
    /// needs no signature. Such a Core does not know that kind.
    OldCoreAnchor,
    /// A call failed, or its reply could not be used.
    NoAnswer,
}

impl Signatures {
    /// The one line that `encode` and `verify` print.
    pub fn line(&self) -> String {
        match self {
            Self::Right => {
                "signatures checked: Bitcoin Core accepts every one of them.".to_string()
            }
            Self::Wrong(_) => "signatures checked: Bitcoin Core does not accept them.".to_string(),
            Self::NotChecked(why) => format!("signatures not checked: {}.", why.reason()),
        }
    }
}

impl NotChecked {
    /// Why, as the end of a sentence.
    pub fn reason(self) -> &'static str {
        match self {
            Self::NoNode if is_offline() => "--offline was given",
            Self::NoNode => "no bitcoind reachable",
            Self::Confirmed => "this transaction is already in a block",
            Self::NoCoin => {
                "the node does not have every coin this transaction spends (spent, not seen yet, or another network)"
            }
            Self::OldCore => "that needs Bitcoin Core 22.0 or newer",
            Self::OldCoreAnchor => "a pay-to-anchor input needs Bitcoin Core 28.0 or newer",
            Self::NoAnswer => "the node gave no usable answer",
        }
    }
}

/// `getnetworkinfo`'s number for Bitcoin Core 22.0, the first that can judge a
/// taproot signature here.
const FIRST_CORE_WITH_TAPROOT: u64 = 220_000;
/// The same for 28.0, the first that knows a pay-to-anchor output.
const FIRST_CORE_WITH_ANCHORS: u64 = 280_000;

/// Answers scoped to one transaction and one node. Share spendability
/// observations across the encode decision and the printed report, including
/// negative and failed replies. This does not freeze the chain between RPCs.
pub(crate) struct Readings<'a> {
    pub(crate) node: &'a Node,
    index: Option<bool>,
    chain: Option<ChainReply>,
    transactions: std::collections::BTreeMap<String, Found>,
    outputs: std::collections::BTreeMap<(String, u32), (Utxo, Option<bitcoin::ScriptBuf>)>,
}

impl<'a> Readings<'a> {
    pub(crate) fn new(node: &'a Node) -> Self {
        Self {
            node,
            index: None,
            chain: None,
            transactions: Default::default(),
            outputs: Default::default(),
        }
    }

    pub(crate) fn chain(&mut self) -> ChainReply {
        *self.chain.get_or_insert_with(|| self.node.chain())
    }

    pub(crate) fn has_txindex(&mut self) -> bool {
        *self.index.get_or_insert_with(|| self.node.has_txindex())
    }

    pub(crate) fn is_confirmed(&mut self, txid: &str) -> ParentState {
        self.transaction(txid).state
    }

    /// The wtxid of a transaction that the node has, by the node's word.
    pub(crate) fn wtxid(&mut self, txid: &str) -> Option<String> {
        self.transaction(txid).wtxid.clone()
    }

    /// The amount of an output in the transaction that made it, for a coin that is not
    /// in a block yet.
    pub(crate) fn parent_value(&mut self, txid: &str, vout: u32) -> Option<u64> {
        self.transaction(txid).values.get(&vout).copied()
    }

    fn transaction(&mut self, txid: &str) -> &Found {
        self.transactions
            .entry(txid.to_owned())
            .or_insert_with(|| self.node.transaction(txid))
    }

    // An input can have disappeared because this very transaction just
    // confirmed. Refresh only that fact before inferring a competing spend.
    pub(crate) fn recheck_own(&mut self, txid: &str) -> ParentState {
        let read = self.node.transaction(txid);
        let state = read.state;
        self.transactions.insert(txid.to_owned(), read);
        state
    }

    /// What the node says of one coin, and the coin's script where it has it.
    pub(crate) fn coin(&mut self, txid: &str, vout: u32) -> (Utxo, Option<bitcoin::ScriptBuf>) {
        self.outputs
            .entry((txid.to_owned(), vout))
            .or_insert_with(|| self.node.coin(txid, vout))
            .clone()
    }

    /// Whether the node has an unspent output of this transaction in a block. The first
    /// hundred are looked at: each is a call.
    pub(crate) fn has_a_coin_of(&mut self, txid: &str, outputs: usize) -> bool {
        (0..outputs.min(100) as u32).any(|k| matches!(self.coin(txid, k).0, Utxo::Unspent(_)))
    }

    /// Without a synced transaction index: the first of these coins that is gone though
    /// the transaction that made it is in a block. What shows that is another output of
    /// it, so a coin whose transaction has none left is not found. At most ten
    /// transactions are looked at in one call, since each is up to a hundred questions.
    pub(crate) fn gone_from_a_block(
        &mut self,
        coins: &[bitcoin::OutPoint],
    ) -> Option<bitcoin::OutPoint> {
        let mut looked_at = std::collections::BTreeSet::new();
        coins.iter().copied().find(|c| {
            let txid = c.txid.to_string();
            if c.is_null() || self.coin(&txid, c.vout).0 != Utxo::Null {
                return false;
            }
            match self.is_confirmed(&txid) {
                ParentState::Confirmed => true,
                ParentState::InMempool | ParentState::Unanswered => false,
                ParentState::NotFound => {
                    looked_at.insert(c.txid);
                    looked_at.len() <= 10 && self.has_a_coin_of(&txid, 100)
                }
            }
        })
    }

    /// The script of an output, by the node's word: from the coin where the node has
    /// it, else from the transaction that made it, which the node may know after the
    /// coin was spent or before it confirms.
    pub(crate) fn spent_script(&mut self, txid: &str, vout: u32) -> Option<bitcoin::ScriptBuf> {
        match self.coin(txid, vout) {
            (Utxo::Null, _) => self.transaction(txid).scripts.get(&vout).cloned(),
            (_, script) => script,
        }
    }
}

/// What a node says of one transaction. The maps go by the index of the output.
struct Found {
    state: ParentState,
    scripts: std::collections::BTreeMap<u32, bitcoin::ScriptBuf>,
    values: std::collections::BTreeMap<u32, u64>,
    wtxid: Option<String>,
}

impl Node {
    /// Locate `bitcoin-cli`. Absent or not runnable is **not a refusal** —
    /// §6a's posture is that offline operation is the constellation's default
    /// and an absent node is an absent answer, not a bad one. (A NAMED helper
    /// that is absent still adds IO to the exit code, R9.)
    pub fn find(cli: &Path) -> Option<Self> {
        // `--offline`: nothing is run, not even a `bitcoin-cli` on `PATH`.
        if is_offline() {
            return None;
        }
        let node = Self {
            cli: cli.to_path_buf(),
        };
        match node.call(&["getblockcount"]) {
            // A reply that is no block height is no node: a named helper that
            // gives one has failed (R9), and the run takes the no-node path
            // with its warning.
            Reply::Answered(s) if s.parse::<u64>().is_err() => unusable(None),
            Reply::Answered(_) => Some(node),
            Reply::Failed(_) => None,
        }
    }

    fn answer(&self, args: &[&str]) -> Option<String> {
        match self.call(args) {
            Reply::Answered(s) => Some(s),
            Reply::Failed(_) => None,
        }
    }

    /// Run `bitcoin-cli -stdin`, passing every argument on **stdin**.
    ///
    /// Core's own error replies are answers, not a failing helper, but only
    /// from the call that gives them: 5 (not-found, RPC_INVALID_ADDRESS_OR_KEY)
    /// from `getrawtransaction`, and 89 (an older Core's method-not-found,
    /// -32601) from `getindexinfo`. Any other non-zero exit is a failure.
    fn call(&self, args: &[&str]) -> Reply {
        use std::io::Write;
        let mut child = match Command::new(&self.cli)
            .arg("-stdin")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            // Missing or not startable. For the default `bitcoin-cli` that is
            // the offline path; for a named one it is a failure (R9).
            Err(e) => {
                helper_failed(&format_args!("could not be started: {e}"));
                return Reply::Failed(None);
            }
        };
        let _answered = waiting_note();
        let mut broke = None;
        if let Some(stdin) = child.stdin.as_mut() {
            for a in args {
                if let Err(e) = writeln!(stdin, "{a}") {
                    broke = Some(e);
                    break;
                }
            }
        }
        let out = match child.wait_with_output() {
            Ok(o) => o,
            Err(e) => {
                helper_failed(&format_args!("could not be run: {e}"));
                return Reply::Failed(None);
            }
        };
        if !out.status.success() {
            let answer = match args.first() {
                Some(&"getrawtransaction") => Some(5),
                Some(&"getindexinfo") => Some(89),
                _ => None,
            };
            let code = out.status.code();
            if code.is_none() || code != answer {
                match code {
                    Some(n) => helper_failed(&format_args!("exited {n}")),
                    None => helper_failed(&"was stopped by a signal"),
                }
            }
            return Reply::Failed(code);
        }
        if let Some(e) = broke {
            helper_failed(&format_args!("did not read its arguments: {e}"));
            return Reply::Failed(None);
        }
        Reply::Answered(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    /// Current chain height.
    pub fn block_count(&self) -> Option<u64> {
        self.answer(&["getblockcount"])?
            .parse()
            .map_or_else(|_| unusable(None), Some)
    }

    /// Is this outpoint in the UTXO set?
    ///
    /// `include_mempool` is **false**: a plate sits in a drawer for years, and
    /// the mempool is a statement about the last few hours. The cost is that a
    /// mempool-spent input reads as unspent, which is why `LIVE` says *"unspent
    /// in the UTXO set"* rather than *"unspent"*.
    ///
    /// With it comes the script of an unspent output, where the reply holds one.
    pub fn coin(&self, txid: &str, vout: u32) -> (Utxo, Option<bitcoin::ScriptBuf>) {
        let vout = vout.to_string();
        match self.call(&["gettxout", txid, &vout, "false"]) {
            Reply::Failed(_) => (Utxo::Unanswered, None),
            Reply::Answered(s) if s.is_empty() => (Utxo::Null, None),
            Reply::Answered(s) => match serde_json::from_str::<serde_json::Value>(&s) {
                Ok(serde_json::Value::Null) => (Utxo::Null, None),
                Ok(v) => match extract_value_sats(&v) {
                    Some(sats) => (Utxo::Unspent(sats), script_of(&v)),
                    None => unusable((Utxo::Unanswered, None)),
                },
                Err(_) => unusable((Utxo::Unanswered, None)),
            },
        }
    }

    /// Are the signatures of `tx` right? Core is given the transaction and **no
    /// key**, so it can only judge the data that is there; it signs nothing, keeps
    /// nothing and sends nothing. A lock that has not passed yet does not matter.
    ///
    /// Three traps, each seen on Bitcoin Core 32.1 (0.21.1 for the first):
    /// 1. 0.21 stops altogether on a taproot input, so the version comes first.
    /// 2. `complete` speaks of the transaction in the reply. Where the data here is
    ///    wrong and a script needs no key, Core puts its own in, and says `true`.
    /// 3. Where one coin is missing, Core calls a good taproot signature on another
    ///    input wrong. So nothing is wrong unless the node has every coin.
    ///
    /// `known` holds the coins that `--parent` proved, by input. Core is told of those
    /// that it does not have; the second answer names their inputs.
    pub fn signatures(
        &self,
        tx: &bitcoin::Transaction,
        known: &[Option<crate::parents::Coin>],
    ) -> (Signatures, Vec<usize>) {
        let mut told = Vec::new();
        let said = self.judge(tx, known, &mut told);
        (said, told)
    }

    fn judge(
        &self,
        tx: &bitcoin::Transaction,
        known: &[Option<crate::parents::Coin>],
        told: &mut Vec<usize>,
    ) -> Signatures {
        use bitcoin::consensus::encode::serialize_hex;
        let no_answer = Signatures::NotChecked(NotChecked::NoAnswer);
        let Some(info) = self.answer(&["getnetworkinfo"]) else {
            return no_answer;
        };
        let version = serde_json::from_str::<serde_json::Value>(&info)
            .ok()
            .and_then(|v| v.get("version")?.as_u64());
        let version = match version {
            None => return unusable(no_answer),
            Some(v) if v < FIRST_CORE_WITH_TAPROOT => {
                return Signatures::NotChecked(NotChecked::OldCore);
            }
            Some(v) => v,
        };
        let hex = serialize_hex(tx);
        // What Core answers, and whether that is an acceptance of these very bytes.
        let ask = |coins: &str| -> Option<(bool, serde_json::Value)> {
            let mut call = vec!["signrawtransactionwithkey", &hex, "[]"];
            if coins != "[]" {
                call.push(coins);
            }
            let reply = self.answer(&call)?;
            let Ok(reply) = serde_json::from_str::<serde_json::Value>(&reply) else {
                return unusable(None);
            };
            let (Some(complete), Some(back)) = (
                reply.get("complete").and_then(serde_json::Value::as_bool),
                reply.get("hex").and_then(serde_json::Value::as_str),
            ) else {
                return unusable(None);
            };
            let right = complete && back.eq_ignore_ascii_case(&hex);
            Some((right, reply))
        };
        match ask("[]") {
            None => return no_answer,
            Some((true, _)) => return Signatures::Right,
            Some((false, _)) => {}
        }
        // Core does not accept it. That is a verdict only where the node has every
        // coin, with the mempool or without it.
        let coin_at = |at: bitcoin::OutPoint| -> Option<Option<String>> {
            let (txid, vout) = (at.txid.to_string(), at.vout.to_string());
            for mempool in ["false", "true"] {
                let s = self.answer(&["gettxout", &txid, &vout, mempool])?;
                if !s.is_empty() && s != "null" {
                    return Some(Some(s));
                }
            }
            Some(None)
        };
        let mut coins = Vec::new();
        for (n, i) in tx.input.iter().enumerate() {
            let Some(coin) = coin_at(i.previous_output) else {
                return no_answer;
            };
            let script = match (coin, known.get(n)) {
                (Some(coin), _) => serde_json::from_str(&coin).ok().and_then(|v| script_of(&v)),
                (None, Some(Some(made))) => {
                    let Some(coin) = prevtx(i, &made.out) else {
                        return Signatures::Wrong(vec![n]);
                    };
                    told.push(n);
                    coins.push(coin);
                    Some(made.out.script_pubkey.clone())
                }
                (None, _) => return Signatures::NotChecked(NotChecked::NoCoin),
            };
            // Before 28.0 Core calls the empty spend of a pay-to-anchor output wrong.
            if version < FIRST_CORE_WITH_ANCHORS
                && script.is_some_and(|s| crate::satisfy::is_pay_to_anchor(&s))
            {
                return Signatures::NotChecked(NotChecked::OldCoreAnchor);
            }
        }
        // Asked again, now that every coin is known to be there: one may have come
        // between the first question and the coins, and then the first "no" was of that.
        let reply = match ask(&serde_json::Value::from(coins).to_string()) {
            None => return no_answer,
            Some((true, _)) => return Signatures::Right,
            Some((false, reply)) => reply,
        };
        // And the coins once more: where one is gone, this payment may have come into a
        // block just now, and the second "no" was of that. Core was told of the others.
        for (n, i) in tx.input.iter().enumerate() {
            if told.contains(&n) {
                continue;
            }
            match coin_at(i.previous_output) {
                None => return no_answer,
                Some(None) => return Signatures::NotChecked(NotChecked::NoCoin),
                Some(Some(_)) => {}
            }
        }
        let named = reply.get("errors").and_then(serde_json::Value::as_array);
        let wrong = (0..tx.input.len())
            .filter(|&n| {
                let at = tx.input[n].previous_output;
                named.into_iter().flatten().any(|e| {
                    e.get("txid").and_then(serde_json::Value::as_str)
                        == Some(at.txid.to_string().as_str())
                        && e.get("vout").and_then(serde_json::Value::as_u64)
                            == Some(u64::from(at.vout))
                })
            })
            .collect();
        Signatures::Wrong(wrong)
    }

    /// The chain's current **median-time-past**.
    ///
    /// §8.4's *"compare like with like"*: a timestamp `nLockTime` is compared
    /// against MTP, never against a block height and never against the header
    /// stamp. MTP is what consensus actually enforces a time-lock against, and
    /// it is monotonic; a header `nTime` may run up to two hours fast.
    pub fn median_time(&self) -> Option<u64> {
        // JSON, and only a non-negative integer counts (N5b): `1.7e9` is no MTP.
        let json = self.answer(&["getblockchaininfo"])?;
        let t = serde_json::from_str::<serde_json::Value>(&json)
            .ok()
            .and_then(|v| v.get("mediantime")?.as_u64());
        if t.is_none() {
            helper_failed(&"gave a reply mt could not read");
        }
        t
    }

    /// Which chain this node is on.
    ///
    /// **So the report's addresses are addresses on the operator's network.**
    /// A `scriptPubKey` carries no network, so mt cannot know from the
    /// transaction alone — it rendered every output with MAINNET parameters, and
    /// a regtest transaction therefore showed `bc1q…` for an output the node
    /// calls `bcrt1q…`: the same witness program under a different HRP, so the
    /// printed string is not an address anywhere.
    ///
    /// Read from the node rather than asked of the operator, which is §6a's
    /// posture: `bitcoin-cli` already knows, so mt does not add a flag they
    /// must remember to set correctly.
    pub fn chain(&self) -> ChainReply {
        let Some(json) = self.answer(&["getblockchaininfo"]) else {
            return ChainReply::NotSaid;
        };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&json) else {
            return unusable(ChainReply::NotSaid);
        };
        match v.get("chain").and_then(serde_json::Value::as_str) {
            Some("main") => ChainReply::Known(bitcoin::Network::Bitcoin),
            Some("test") => ChainReply::Known(bitcoin::Network::Testnet),
            Some("testnet4") => ChainReply::Known(bitcoin::Network::Testnet4),
            Some("signet") => ChainReply::Known(bitcoin::Network::Signet),
            Some("regtest") => ChainReply::Known(bitcoin::Network::Regtest),
            Some(_) => ChainReply::Unrecognised,
            None => unusable(ChainReply::NotSaid),
        }
    }

    /// Does this node have `-txindex`?
    ///
    /// **It decides whether "not found" means PENDING or UNKNOWN.** Without the
    /// index, `getrawtransaction` searches only the mempool, so a miss cannot
    /// distinguish "never broadcast" from "confirmed long ago" — and §6a forbids
    /// printing DEAD on evidence that cannot tell those apart, because telling a
    /// recoverer their engraving is scrap when it is merely early is the worst
    /// error available.
    ///
    /// The reply is parsed as JSON and only txindex's own boolean
    /// `synced: true` counts; anything else, a parse failure included, is "no
    /// index", which reads UNKNOWN (§6a's fail-safe direction), because another
    /// synced index once made an unsynced txindex read as synced (bug hunt #5).
    pub fn has_txindex(&self) -> bool {
        // `{}` (no txindex) is a real answer; a reply that is not JSON is not.
        self.answer(&["getindexinfo"]).is_some_and(|s| {
            match serde_json::from_str::<serde_json::Value>(s.trim()) {
                Ok(v) => {
                    v.get("txindex").and_then(|t| t.get("synced"))
                        == Some(&serde_json::Value::Bool(true))
                }
                Err(_) => unusable(false),
            }
        })
    }

    /// Has this transaction **confirmed**?
    ///
    /// Not merely "is it findable": `getrawtransaction` finds a transaction in
    /// the mempool too, and **found is not confirmed**. Only one of those means
    /// someone else took the money — which is why `DEAD` requires this and not
    /// the weaker question.
    ///
    /// With it come its wtxid and the scripts and amounts of its outputs, where the
    /// reply holds them.
    fn transaction(&self, txid: &str) -> Found {
        let without = |state: ParentState| Found {
            state,
            scripts: Default::default(),
            values: Default::default(),
            wtxid: None,
        };
        let json = match self.call(&["getrawtransaction", txid, "true"]) {
            Reply::Failed(Some(5)) => return without(ParentState::NotFound),
            Reply::Failed(_) => return without(ParentState::Unanswered),
            Reply::Answered(json) => json,
        };
        let Ok(serde_json::Value::Object(o)) = serde_json::from_str::<serde_json::Value>(&json)
        else {
            return unusable(without(ParentState::Unanswered));
        };
        let state = match o.get("confirmations").map(serde_json::Value::as_u64) {
            None | Some(Some(0)) => ParentState::InMempool,
            Some(Some(_)) => ParentState::Confirmed,
            Some(None) => return unusable(without(ParentState::Unanswered)),
        };
        let mut found = without(state);
        found.wtxid = o
            .get("hash")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        let outputs = o.get("vout").and_then(serde_json::Value::as_array);
        for v in outputs.into_iter().flatten() {
            let n = v.get("n").and_then(serde_json::Value::as_u64);
            let Some(n) = n.and_then(|n| u32::try_from(n).ok()) else {
                continue;
            };
            found.scripts.extend(script_of(v).map(|s| (n, s)));
            found
                .values
                .extend(extract_value_sats(v).map(|sat| (n, sat)));
        }
        found
    }
}

/// A coin as `signrawtransactionwithkey` takes one that the node does not have. For a
/// script hash Core wants the script as well, which the input itself holds as the last
/// item of its scriptSig and of its witness. `None` where that is not the script that the
/// coin names: Core would refuse the call, and the input can never be valid.
fn prevtx(input: &bitcoin::TxIn, coin: &bitcoin::TxOut) -> Option<serde_json::Value> {
    use bitcoin::script::{Instruction, Script};
    let mut script = coin.script_pubkey.as_script();
    let mut v = serde_json::json!({
        "txid": input.previous_output.txid.to_string(),
        "vout": input.previous_output.vout,
        "scriptPubKey": script.to_hex_string(),
        "amount": coin.value.to_string_in(bitcoin::Denomination::Bitcoin),
    });
    if script.is_p2sh() {
        let Some(Ok(Instruction::PushBytes(redeem))) = input.script_sig.instructions().last()
        else {
            return None;
        };
        let redeem = Script::from_bytes(redeem.as_bytes());
        if redeem.to_p2sh() != *script {
            return None;
        }
        v["redeemScript"] = redeem.to_hex_string().into();
        script = redeem;
    }
    if script.is_p2wsh() {
        let witness = Script::from_bytes(input.witness.last()?);
        if witness.to_p2wsh() != *script {
            return None;
        }
        v["witnessScript"] = witness.to_hex_string().into();
    }
    Some(v)
}

/// The output script in `gettxout`'s JSON, or in one `vout` of
/// `getrawtransaction`'s.
fn script_of(v: &serde_json::Value) -> Option<bitcoin::ScriptBuf> {
    bitcoin::ScriptBuf::from_hex(v.get("scriptPubKey")?.get("hex")?.as_str()?).ok()
}

/// Pull `"value": 0.00123` out of `gettxout`'s JSON and convert to satoshis.
///
/// §6a rules the value is USED, not merely its null-ness: `gettxout` returns
/// both `value` and `scriptPubKey`, which is the stated reason for choosing it
/// over a bare existence check.
fn extract_value_sats(v: &serde_json::Value) -> Option<u64> {
    let n = v.as_object()?.get("value")?;
    if !n.is_number() {
        return None;
    }
    let f = n.as_f64()?;
    if f.is_sign_negative() {
        return None;
    }
    let a = bitcoin::Amount::from_btc(f).ok()?;
    (a <= bitcoin::Amount::MAX_MONEY).then_some(a.to_sat())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_binary_is_absence_not_a_node() {
        assert!(
            Node::find(Path::new("/nonexistent/bitcoin-cli")).is_none(),
            "an absent bitcoin-cli must yield None, never panic"
        );
    }

    #[test]
    fn parses_a_value_into_satoshis() {
        let json = r#"{ "bestblock": "0000", "confirmations": 3, "value": 0.05000000, "scriptPubKey": {} }"#;
        assert_eq!(
            extract_value_sats(&serde_json::from_str(json).unwrap()),
            Some(5_000_000)
        );
    }

    #[test]
    fn parses_a_whole_btc_value() {
        assert_eq!(
            extract_value_sats(&serde_json::from_str(r#"{"value": 1.00000000}"#).unwrap()),
            Some(100_000_000)
        );
    }

    #[test]
    fn absent_value_is_none() {
        assert_eq!(
            extract_value_sats(&serde_json::from_str(r#"{"bestblock":"0000"}"#).unwrap()),
            None
        );
    }
}

#[cfg(test)]
mod told_coins {
    use super::prevtx;
    use bitcoin::script::{Builder, PushBytesBuf};
    use bitcoin::{Amount, ScriptBuf, TxIn, TxOut, Witness};

    fn told(
        coin: &ScriptBuf,
        redeem: Option<&ScriptBuf>,
        witness: &[&[u8]],
    ) -> Option<[String; 2]> {
        let mut input = TxIn::default();
        if let Some(redeem) = redeem {
            let push = PushBytesBuf::try_from(redeem.to_bytes()).unwrap();
            input.script_sig = Builder::new().push_int(0).push_slice(push).into_script();
        }
        input.witness = Witness::from_slice(witness);
        let value = Amount::from_sat(150_000_001);
        let script_pubkey = coin.clone();
        let v = prevtx(
            &input,
            &TxOut {
                value,
                script_pubkey,
            },
        )?;
        assert_eq!(v["scriptPubKey"], coin.to_hex_string());
        assert_eq!(v["amount"], "1.50000001");
        Some(["redeemScript", "witnessScript"].map(|k| v[k].as_str().unwrap_or("").to_owned()))
    }

    /// Core refuses the call for a script hash without its script.
    #[test]
    fn core_is_told_the_scripts_of_a_script_hash() {
        // Any script does: only the hash is compared.
        let script = ScriptBuf::from_hex(
            "5121020202020202020202020202020202020202020202020202020202020202020202025151ae",
        )
        .unwrap();
        let other = ScriptBuf::from_hex("51").unwrap();
        let (raw, hex) = (script.as_bytes(), script.to_hex_string());
        let nested = script.to_p2wsh();
        let key_hash = ScriptBuf::from_hex(&format!("0014{}", "07".repeat(20))).unwrap();
        let s = String::new;
        let rows = [
            (script.to_p2sh(), Some(&script), vec![], [hex.clone(), s()]),
            (
                nested.to_p2sh(),
                Some(&nested),
                vec![raw],
                [nested.to_hex_string(), hex.clone()],
            ),
            (
                key_hash.to_p2sh(),
                Some(&key_hash),
                vec![raw],
                [key_hash.to_hex_string(), s()],
            ),
            (nested.clone(), None, vec![raw], [s(), hex]),
            (key_hash.clone(), None, vec![raw], [s(), s()]),
        ];
        for (coin, redeem, witness, want) in rows {
            assert_eq!(told(&coin, redeem, &witness), Some(want), "{coin}");
        }
        assert_eq!(told(&script.to_p2sh(), Some(&other), &[]), None);
        assert_eq!(told(&script.to_p2sh(), None, &[]), None);
        assert_eq!(told(&nested, None, &[other.as_bytes()]), None);
        assert_eq!(told(&nested, None, &[]), None);
    }
}
