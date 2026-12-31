//! §6b: `encode` and `verify` ask Bitcoin Core whether the signatures are right.
//! The node here is a script that answers one call at a time and writes down each
//! call it gets. That Core itself answers as these scripts do is
//! `scripts/live-smoke-test.sh`'s subject.

mod common;
use common::exit::{INVALID, IO, NO, OK, REFUSED, USAGE};

const RIGHT: &str = "signatures checked: Bitcoin Core accepts every one of them.";
const NO_COIN: &str = "signatures not checked: the node does not have every coin this \
transaction spends (spent, not seen yet, or another network).";
const OLD: &str = "signatures not checked: that needs Bitcoin Core 22.0 or newer.";
const NO_ANSWER: &str = "signatures not checked: the node gave no usable answer.";
const MINED: &str = "signatures not checked: this transaction is already in a block.";

const COIN: &str = r#"echo '{"value": 50.0, "confirmations": 5}'"#;
/// The reply of a node that finds the transaction right: the same bytes, complete.
const SAME: &str = r#"echo '{"hex": "'"$one"'", "complete": true}'"#;

struct Node {
    dir: tempfile::TempDir,
}

impl Node {
    /// `version` for `getnetworkinfo`, and what to run for the two other calls. For
    /// `gettxout` the shell has the txid in `$one`, the output in `$two` and whether
    /// the mempool counts in `$three`.
    fn new(version: &str, sign: &str, gettxout: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("calls");
        let text = format!(
            "#!/bin/sh\nread -r verb\nread -r one\nread -r two\nread -r three\n\
             while read -r _; do :; done\necho \"$verb\" >> '{}'\ncase \"$verb\" in\n\
             getblockcount) echo 200 ;;\n\
             getindexinfo) echo '{{\"txindex\": {{\"synced\": true}}}}' ;;\n\
             getblockchaininfo) echo '{{\"chain\": \"regtest\", \"mediantime\": 1700000000}}' ;;\n\
             getnetworkinfo) {version} ;;\n\
             signrawtransactionwithkey) {sign} ;;\n\
             gettxout) {gettxout} ;;\n\
             getrawtransaction) exit 5 ;;\n\
             *) exit 1 ;;\nesac\n",
            log.display()
        );
        let path = dir.path().join("bitcoin-cli");
        std::fs::write(&path, text).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        Self { dir }
    }

    fn core(sign: &str, gettxout: &str) -> Self {
        Self::new("echo '{\"version\": 320100}'", sign, gettxout)
    }

    /// It also has this answer for `getrawtransaction`, whatever the txid.
    fn with_transaction(self, reply: &str) -> Self {
        let cli = self.dir.path().join("bitcoin-cli");
        let text = std::fs::read_to_string(&cli).unwrap();
        let has = format!("getrawtransaction) echo '{reply}'");
        std::fs::write(&cli, text.replace("getrawtransaction) exit 5", &has)).unwrap();
        self
    }

    fn asked(&self, call: &str) -> bool {
        std::fs::read_to_string(self.dir.path().join("calls"))
            .unwrap_or_default()
            .lines()
            .any(|l| l == call)
    }

    fn run(&self, verb: &str, more: &[&str], input: &str) -> (Option<i32>, String, String) {
        let cli = self.dir.path().join("bitcoin-cli");
        let mut args = vec![verb, "--bitcoin-cli", cli.to_str().unwrap()];
        args.extend(more);
        mt(&args, input)
    }
}

/// `mt` with no `bitcoin-cli` on its path: exit, stdout, and stderr on one line.
fn mt(args: &[&str], input: &str) -> (Option<i32>, String, String) {
    let o = assert_cmd::Command::cargo_bin("mt")
        .unwrap()
        .env("PATH", "/nonexistent")
        .args(args)
        .write_stdin(input.to_owned())
        .output()
        .unwrap();
    let err = String::from_utf8(o.stderr).unwrap();
    let flat = err.split_whitespace().collect::<Vec<_>>().join(" ");
    (o.status.code(), String::from_utf8(o.stdout).unwrap(), flat)
}

/// The vector `uneven`, one input, as hex and as strings.
fn uneven() -> (String, String) {
    let v: serde_json::Value = serde_json::from_str(mt_codec::VECTORS_V1_JSON).unwrap();
    let v = v["vectors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["label"] == "uneven")
        .unwrap()
        .clone();
    let strings: Vec<&str> = v["strings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect();
    (
        v["raw_hex"].as_str().unwrap().to_owned(),
        strings.join("\n"),
    )
}

/// What `errors` of a real node names: the input by the coin it spends.
fn wrong(hex: &str) -> String {
    let tx: bitcoin::Transaction = bitcoin::consensus::encode::deserialize_hex(hex).unwrap();
    let coin = tx.input[0].previous_output;
    format!(
        "echo '{{\"hex\": \"'\"$one\"'\", \"complete\": false, \"errors\": [{{\"txid\": \"{}\", \
         \"vout\": {}, \"error\": \"Witness program hash mismatch\"}}]}}'",
        coin.txid, coin.vout
    )
}

#[test]
fn right_signatures_are_said_to_be_checked() {
    let (hex, strings) = uneven();
    let node = Node::core(SAME, COIN);
    let (code, out, err) = node.run("verify", &[], &strings);
    assert_eq!((code, out.as_str()), (Some(OK), ""), "{err}");
    assert!(err.contains("mt verify: OK"), "{err}");
    assert!(err.contains(RIGHT), "{err}");
    let (code, out, err) = node.run("encode", &[], &hex);
    assert_eq!(code, Some(OK), "{err}");
    assert_eq!(out.trim_end(), strings);
    assert!(err.contains(RIGHT), "{err}");
    assert!(!err.contains("signatures not checked"), "{err}");
}

#[test]
fn a_wrong_signature_is_refused_by_both_verbs() {
    let (hex, strings) = uneven();
    let node = Node::core(&wrong(&hex), COIN);
    for (verb, input) in [("encode", &hex), ("verify", &strings)] {
        let (code, out, err) = node.run(verb, &[], input);
        assert_eq!((code, out.as_str()), (Some(NO), ""), "{verb}: {err}");
        let head = format!(
            "mt {verb}: REFUSED — §6b, Bitcoin Core does not accept the signing data of input 0"
        );
        assert!(err.contains(&head), "{err}");
        assert!(!err.contains("mt verify: OK"), "{err}");
        // Core's own words mislead (this is a wrong signature, not a wrong hash).
        assert!(!err.contains("hash mismatch"), "{err}");
    }
    let (code, out, err) = mt(&["encode", "--offline"], &hex);
    assert_eq!(code, Some(OK), "nobody is asked: {err}");
    assert_eq!(out.trim_end(), strings);
}

/// `complete` speaks of the transaction in the reply, not of ours.
#[test]
fn complete_with_other_bytes_is_not_an_acceptance() {
    let (_, strings) = uneven();
    let node = Node::core("echo '{\"hex\": \"00\", \"complete\": true}'", COIN);
    let (code, _, err) = node.run("verify", &[], &strings);
    assert_eq!(code, Some(NO), "{err}");
    assert!(
        err.contains("Bitcoin Core does not accept the signing data of at least one input"),
        "{err}"
    );
}

/// Without every coin, a node calls right signatures wrong.
#[test]
fn a_node_without_the_coin_proves_nothing() {
    let (hex, strings) = uneven();
    let node = Node::core(&wrong(&hex), "exit 0");
    let (code, _, err) = node.run("verify", &[], &strings);
    assert_eq!(code, Some(OK), "{err}");
    assert!(err.contains(NO_COIN), "{err}");
}

/// A coin of a payment that is still in the mempool, and one that a transaction in
/// the mempool spends, are both coins that the node has.
#[test]
fn a_coin_only_with_or_without_the_mempool_is_a_coin() {
    let (hex, strings) = uneven();
    for only in ["true", "false"] {
        let node = Node::core(
            &wrong(&hex),
            &format!("if [ \"$three\" = {only} ]; then {COIN}; fi"),
        );
        let (code, _, err) = node.run("verify", &[], &strings);
        assert_eq!(code, Some(NO), "{only}: {err}");
    }
}

/// Bitcoin Core 0.21 stops on this call where an input is taproot.
#[test]
fn an_old_core_is_never_asked() {
    let (hex, strings) = uneven();
    for version in ["210100", "219999"] {
        let node = Node::new(&format!("echo '{{\"version\": {version}}}'"), SAME, COIN);
        for (verb, input) in [("encode", &hex), ("verify", &strings)] {
            let (code, out, err) = node.run(verb, &[], input);
            let stops = if verb == "encode" { REFUSED } else { OK };
            assert_eq!((code, out.as_str()), (Some(stops), ""), "{err}");
            assert!(err.contains(OLD.trim_end_matches('.')), "{err}");
        }
        assert!(!node.asked("signrawtransactionwithkey"));
    }
    let node = Node::new("echo '{\"version\": 220000}'", SAME, COIN);
    let (_, _, err) = node.run("verify", &[], &strings);
    assert!(err.contains(RIGHT), "{err}");
}

#[test]
fn a_call_that_fails_is_not_an_answer() {
    let (_, strings) = uneven();
    for node in [
        Node::new("exit 1", SAME, COIN),
        Node::new("echo '{}'", SAME, COIN),
        Node::core("exit 22", COIN),
        Node::core("echo nonsense", COIN),
        Node::core("echo '{\"complete\": false}'", "exit 1"),
    ] {
        let (code, _, err) = node.run("verify", &[], &strings);
        assert!(err.contains("mt verify: OK"), "{err}");
        assert!(err.contains(NO_ANSWER), "{err}");
        assert!(code == Some(OK) || code == Some(IO), "{code:?}: {err}");
    }
    let (code, _, err) = Node::core("exit 22", COIN).run("verify", &[], &strings);
    assert_eq!(code, Some(IO), "a named node that fails adds 32: {err}");
}

/// Without `--offline`, `encode` makes nothing that nobody has judged.
#[test]
fn encode_makes_no_strings_that_nobody_has_judged() {
    let (hex, _) = uneven();
    for more in [&[][..], &["--quiet"], &["--qr"]] {
        let (code, out, err) = mt(&[&["encode"], more].concat(), &hex);
        assert_eq!((code, out.as_str()), (Some(REFUSED), ""), "{more:?}: {err}");
        let head = "mt encode: REFUSED — §6b, signatures not checked: no bitcoind reachable";
        assert!(err.contains(head), "{more:?}: {err}");
        assert!(err.contains("add --offline"), "{more:?}: {err}");
        assert!(!err.contains("WARNING: no bitcoind reachable"), "{err}");
        let (code, out, err) = Node::core(&wrong(&hex), "exit 0").run("encode", more, &hex);
        assert_eq!((code, out.as_str()), (Some(REFUSED), ""), "{more:?}: {err}");
        assert!(err.contains(NO_COIN.trim_end_matches('.')), "{err}");
        // A named node that is not there: two bits, and still no strings.
        let more = [more, &["--bitcoin-cli", "/no/such/bitcoin-cli"]].concat();
        let (code, out, err) = mt(&[&["encode"], &more[..]].concat(), &hex);
        assert_eq!((code, out.as_str()), (Some(IO | REFUSED), ""), "{err}");
    }
    // Nothing is made, and what is there stays.
    let dir = tempfile::tempdir().unwrap();
    let (old, new) = (dir.path().join("old"), dir.path().join("new"));
    std::fs::write(&old, "KEEP").unwrap();
    for file in [&old, &new] {
        let (code, _, err) = mt(&["encode", "--out", file.to_str().unwrap()], &hex);
        assert_eq!(code, Some(REFUSED), "{err}");
    }
    assert_eq!(std::fs::read_to_string(&old).unwrap(), "KEEP");
    assert!(!new.exists());
}

/// The warning stands on `encode` with `--quiet` too: it is about scrap steel.
#[test]
fn encode_says_that_nothing_was_checked() {
    let (hex, _) = uneven();
    for args in [
        &["encode", "--offline"][..],
        &["encode", "--offline", "--quiet"],
        &["encode", "--offline", "--qr"],
    ] {
        let (code, _, err) = mt(args, &hex);
        assert_eq!(code, Some(OK), "{err}");
        let line = "WARNING: signatures not checked: --offline was given. mt sees that signatures";
        assert!(err.contains(line), "{args:?}: {err}");
        assert!(
            err.contains("Bitcoin Core 22.0 or newer (28.0 for a pay-to-anchor input)"),
            "{args:?}: {err}"
        );
    }
}

/// A set that is wrong by itself is refused before any node is asked.
#[test]
fn the_strings_come_first() {
    let (_, strings) = uneven();
    let node = Node::core(SAME, COIN);
    let seven: Vec<&str> = strings.lines().skip(1).collect();
    let (code, _, err) = node.run("verify", &[], &seven.join("\n"));
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(!node.asked("signrawtransactionwithkey"), "{err}");
}

#[test]
fn a_transaction_in_a_block_is_not_judged() {
    let (tx, hex, _) = made(|_| ());
    // The bytes in the block are these.
    let mined = format!(
        r#"{{"confirmations": 3, "hash": "{}"}}"#,
        tx.compute_wtxid()
    );
    let dir = Node::core(SAME, "exit 0").with_transaction(&mined);
    let (code, _, err) = dir.run("encode", &[], &hex);
    assert_eq!(code, Some(OK), "{err}");
    assert!(err.contains(MINED), "{err}");
    assert!(!err.contains("Before you cut, run mt again where"), "{err}");
    assert!(!dir.asked("signrawtransactionwithkey"));
    // The same payment with other signing data: that was judged by nobody, and the
    // coins that could settle it are spent.
    let other = r#"{"confirmations": 3, "hash": "00"}"#;
    let dir = Node::core(&wrong(&hex), "exit 0").with_transaction(other);
    let (code, out, err) = dir.run("encode", &[], &hex);
    assert_eq!((code, out.as_str()), (Some(REFUSED), ""), "{err}");
    assert!(err.contains(NO_COIN.trim_end_matches('.')), "{err}");
}

/// §8.2b holds for a coin whose transaction still waits for a block: that transaction
/// names the amount.
#[test]
fn a_coin_in_the_mempool_counts_in_the_sum() {
    let (tx, hex, _) = made(|_| ());
    let out: u64 = tx.output.iter().map(|o| o.value.to_sat()).sum();
    let vout = tx.input[0].previous_output.vout;
    for (each, code) in [
        (out, OK),
        // Over 10,000 sat/vB, and under the rate at which `encode` refuses.
        (out + 3_000_000, OK),
        (out / tx.input.len() as u64 - 1, INVALID),
    ] {
        let each = bitcoin::Amount::from_sat(each).to_btc();
        let parent = format!(r#"{{"vout": [{{"n": {vout}, "value": {each:.8}}}]}}"#);
        let dir = Node::core(SAME, "exit 0").with_transaction(&parent);
        let (got, out, err) = dir.run("encode", &[], &hex);
        assert_eq!((got, out.is_empty()), (Some(code), code != OK), "{err}");
        assert_eq!(err.contains("inputs total only"), code != OK, "{err}");
        // The rate would name the amount that the report does not.
        assert!(!err.contains("fee rate is"), "{err}");
        assert!(!err.contains("the fee is HIGH"), "{err}");
    }
    // A typed amount does not go before the one that the node has proved.
    let parent = format!(r#"{{"vout": [{{"n": {vout}, "value": 0.00000001}}]}}"#);
    let dir = Node::core(SAME, "exit 0").with_transaction(&parent);
    let typed = format!("0:{:.8}", bitcoin::Amount::from_sat(out + 5000).to_btc());
    let same = Node::core(SAME, "exit 0").with_transaction(&format!(
        r#"{{"vout": [{{"n": {vout}, "value": {}}}]}}"#,
        &typed[2..]
    ));
    // The same amount is verified by that, and said to be.
    let (got, _, err) = same.run("encode", &["--input-value", &typed], &hex);
    assert_eq!(got, Some(OK), "{err}");
    assert!(!err.contains("OPERATOR-ASSERTED"), "{err}");
    let (got, text, err) = dir.run("encode", &["--input-value", &typed], &hex);
    assert_eq!((got, text.as_str()), (Some(NO), ""), "{err}");
    assert!(err.contains("but the chain says 0.00000001 BTC"), "{err}");
}

#[test]
fn offline_and_a_named_node_contradict_each_other() {
    let (_, strings) = uneven();
    let (code, _, err) = Node::core(SAME, COIN).run("verify", &["--offline"], &strings);
    assert_eq!(code, Some(USAGE), "{err}");
}

/// `uneven` made over by `f`, as hex and as strings.
fn made(f: impl Fn(&mut bitcoin::Transaction)) -> (bitcoin::Transaction, String, String) {
    let mut tx: bitcoin::Transaction =
        bitcoin::consensus::encode::deserialize_hex(&uneven().0).unwrap();
    f(&mut tx);
    let bytes = bitcoin::consensus::serialize(&tx);
    let strings = mt_codec::encode(&bytes, &tx.compute_wtxid().to_string()).unwrap();
    let hex = bitcoin::consensus::encode::serialize_hex(&tx);
    (tx, hex, strings.join("\n"))
}

/// Two inputs, and the node lacks only the coin of the second: no verdict. With both
/// coins there, the refusal names the input that Core names, and no other.
#[test]
fn every_input_is_looked_up_and_only_the_wrong_one_is_named() {
    let (tx, _, strings) = made(|tx| {
        let mut second = tx.input[0].clone();
        second.previous_output.vout += 7;
        tx.input.push(second);
    });
    let at = tx.input[1].previous_output;
    let no = format!(
        "echo '{{\"hex\": \"'\"$one\"'\", \"complete\": false, \"errors\": [{{\"txid\": \"{}\", \
         \"vout\": {}, \"error\": \"x\"}}]}}'",
        at.txid, at.vout
    );
    let node = Node::core(
        &no,
        &format!("if [ \"$two\" != {} ]; then {COIN}; fi", at.vout),
    );
    let (code, _, err) = node.run("verify", &[], &strings);
    assert_eq!(code, Some(OK), "{err}");
    assert!(err.contains(NO_COIN), "{err}");
    let (code, _, err) = Node::core(&no, COIN).run("verify", &[], &strings);
    assert_eq!(code, Some(NO), "{err}");
    assert!(err.contains("the signing data of input 1 "), "{err}");
    let zero = tx.input[0].previous_output;
    let both = no.replace(
        "\"errors\": [",
        &format!(
            "\"errors\": [{{\"txid\": \"{}\", \"vout\": {}}}, ",
            zero.txid, zero.vout
        ),
    );
    let (_, _, err) = Node::core(&both, COIN).run("verify", &[], &strings);
    assert!(err.contains("the signing data of inputs 0, 1 "), "{err}");
}

/// S10. The script that says how many signatures are needed is in the coin, so `mt`
/// doubts by itself. Where Core said "right" that doubt is not printed.
#[test]
fn what_core_answered_is_no_longer_doubted() {
    let (_, hex, strings) = made(|tx| {
        let sig = tx.input[0].witness.nth(0).unwrap().to_vec();
        tx.input[0].witness = bitcoin::Witness::new();
        let sig = bitcoin::script::PushBytesBuf::try_from(sig).unwrap();
        tx.input[0].script_sig = bitcoin::script::Builder::new()
            .push_int(0)
            .push_slice(&sig)
            .into_script();
    });
    const DOUBT: &str = "mt cannot see how many signatures input 0 needs.";
    for (verb, input) in [("encode", &hex), ("verify", &strings)] {
        let (code, _, err) = mt(&[verb, "--offline"], input);
        assert_eq!(code, Some(OK), "{err}");
        assert!(err.contains(DOUBT), "{verb}: {err}");
        let (code, _, err) = Node::core(SAME, COIN).run(verb, &[], input);
        assert_eq!(code, Some(OK), "{err}");
        assert!(err.contains(RIGHT) && !err.contains(DOUBT), "{verb}: {err}");
    }
}

/// S7. A set that is not the file's is refused by that, and no node is asked.
#[test]
fn the_file_is_compared_before_any_node_is_asked() {
    let (_, strings) = uneven();
    let (_, other, _) = made(|tx| tx.output[0].script_pubkey = tx.output[1].script_pubkey.clone());
    let node = Node::core(SAME, COIN);
    let file = node.dir.path().join("tx.hex");
    std::fs::write(&file, other).unwrap();
    let more = ["--transaction", file.to_str().unwrap()];
    let (code, _, err) = node.run("verify", &more, &strings);
    assert_eq!(code, Some(NO), "{err}");
    assert!(!err.contains("signatures "), "{err}");
    assert!(!node.asked("signrawtransactionwithkey"), "{err}");
}

/// Bitcoin Core before 28.0 does not know a pay-to-anchor output and calls its empty
/// spend wrong.
#[test]
fn an_anchor_is_not_judged_by_a_core_before_28() {
    let (hex, strings) = uneven();
    let anchor = r#"echo '{"value": 0.1, "scriptPubKey": {"hex": "51024e73"}}'"#;
    for (version, code) in [("279900", OK), ("280000", NO)] {
        let version = format!("echo '{{\"version\": {version}}}'");
        let (got, _, err) = Node::new(&version, &wrong(&hex), anchor).run("verify", &[], &strings);
        assert_eq!(got, Some(code), "{err}");
        let why = "signatures not checked: a pay-to-anchor input needs Bitcoin Core 28.0 or newer.";
        assert_eq!(err.contains(why), code == OK, "{err}");
    }
}

/// `decode` and `inspect` look at the coins, and never put the question.
#[test]
fn decode_and_inspect_do_not_ask_about_signatures() {
    let (_, strings) = uneven();
    for verb in ["decode", "inspect"] {
        let node = Node::core(SAME, COIN);
        let (code, _, err) = node.run(verb, &[], &strings);
        assert_eq!(code, Some(OK), "{err}");
        assert!(node.asked("gettxout"), "{verb}");
        assert!(!node.asked("signrawtransactionwithkey"), "{verb}");
    }
}

/// The coin comes between the question and the look at the coins: asked again.
#[test]
fn a_coin_that_comes_late_makes_no_signature_wrong() {
    let (hex, strings) = uneven();
    let sign = format!(
        "if [ -e \"$0.once\" ]; then {SAME}; else : > \"$0.once\"; {}; fi",
        wrong(&hex)
    );
    let (code, _, err) = Node::core(&sign, COIN).run("verify", &[], &strings);
    assert_eq!(code, Some(OK), "{err}");
    assert!(err.contains(RIGHT), "{err}");
}

/// After the second "no" the coin is asked for once more (S5). `gone` is what the node
/// then does: it answers nothing, or it fails.
#[test]
fn the_coin_is_asked_for_after_the_second_no() {
    let (hex, strings) = uneven();
    let sign = format!(
        "{}; [ -e \"$0.1\" ] && : > \"$0.2\"; : > \"$0.1\"",
        wrong(&hex)
    );
    for (gone, says) in [("exit 0", NO_COIN), ("exit 1", NO_ANSWER)] {
        let node = Node::core(&sign, &format!("[ -e \"$0.2\" ] && {gone}\n{COIN}"));
        let (_, _, err) = node.run("verify", &[], &strings);
        assert!(err.contains(says), "{err}");
        assert!(!err.contains("does not accept"), "{err}");
    }
}

/// Where `verify` says that the node does not have every coin, the block about the coins
/// says that one may be spent already. In every other case it keeps its own first line.
#[test]
fn verify_says_that_a_coin_may_be_spent_already() {
    const SPENT: &str = "\n\n  A coin may be spent already: the node does not have every one (line above).\n  \
        A plate is worthless once one of its coins is spent in another transaction.\n  \
        Run mt inspect on the same strings: it asks your node, or lists the coins to\n  \
        look up.\n\n";
    const OTHER: &str = "NOT CHECKED: whether the coins are still unspent.";
    let (hex, strings) = uneven();
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), &hex).unwrap();
    let path = file.path().to_str().unwrap();
    let node = Node::core(&wrong(&hex), "exit 0");
    let cli = node.dir.path().join("bitcoin-cli");
    let raw = |args: &[&str]| {
        let o = assert_cmd::Command::cargo_bin("mt")
            .unwrap()
            .env("PATH", "/nonexistent")
            .args(["verify", "--bitcoin-cli", cli.to_str().unwrap()])
            .args(args)
            .write_stdin(strings.clone())
            .output()
            .unwrap();
        assert_eq!(o.status.code(), Some(OK));
        String::from_utf8(o.stderr).unwrap()
    };
    for args in [&[][..], &["--transaction", path]] {
        let err = raw(args);
        assert!(err.contains(SPENT), "{err}");
        assert!(
            err.find("signatures not checked:") < err.find(SPENT),
            "{err}"
        );
        assert!(!err.contains(OTHER), "{err}");
        assert!(!err.contains("\n\n\n"), "{err}");
    }
    assert!(raw(&["--transaction", path]).ends_with(&format!(
        "{SPENT}  --transaction matches, on the full txid.\n"
    )));

    // Another reason why nobody checked, and signatures that were checked.
    for (_, _, err) in [
        mt(&["verify", "--offline"], &strings),
        Node::core(SAME, COIN).run("verify", &[], &strings),
    ] {
        assert!(err.contains(OTHER), "{err}");
        assert!(!err.contains("may be spent already"), "{err}");
    }
}
