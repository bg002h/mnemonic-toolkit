//! `encode --parent`: a coin that no node knows yet, proved by the transaction that
//! made it. The pair in the fixture is one that Bitcoin Core accepted as a package.

mod common;
use common::exit::{INVALID, IO, NO, OK, REFUSED, USAGE};
use std::path::{Path, PathBuf};

const RIGHT: &str = "signatures checked: Bitcoin Core accepts every one of them.";

struct Pair {
    dir: tempfile::TempDir,
    payment: String,
    strings: Vec<String>,
}

fn json() -> serde_json::Value {
    serde_json::from_str(include_str!("fixtures/anchor_parent_v1.json")).unwrap()
}

impl Pair {
    fn new() -> Self {
        let v = json();
        let s = |k: &str| v[k].as_str().unwrap().to_owned();
        let pair = Self {
            dir: tempfile::tempdir().unwrap(),
            payment: s("payment"),
            strings: v["strings"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| s.as_str().unwrap().to_owned())
                .collect(),
        };
        pair.file("parent", &s("parent"));
        pair.file("bare", &s("parent_without_witness"));
        pair
    }

    fn file(&self, name: &str, body: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        std::fs::write(&path, body).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        path
    }

    /// `mt encode` of `payment` with this `--parent`, and what else is given.
    fn encode(&self, payment: &str, parent: &Path, more: &[&str]) -> Said {
        let mut args = vec!["encode", "--parent", parent.to_str().unwrap()];
        args.extend(more);
        mt(&args, payment)
    }

    fn parent(&self) -> PathBuf {
        self.dir.path().join("parent")
    }

    /// A Bitcoin Core `version` that has every coin but the anchor. It accepts the
    /// signing data only when it is told of the anchor; it writes down what it is told.
    fn node(&self, version: u32) -> String {
        self.node_with(Node {
            version,
            ..Node::default()
        })
    }

    fn node_with(&self, node: Node) -> String {
        let Node {
            version,
            index,
            coin,
            late,
            block,
            late_block,
            pool,
            dumb,
            mined,
            wrong,
        } = node;
        let payment: bitcoin::Transaction =
            bitcoin::consensus::encode::deserialize_hex(&self.payment).unwrap();
        let other = payment.input[1].previous_output;
        let other = format!("{}{}", other.txid, other.vout);
        let told = self.dir.path().join("told");
        let asked = self.dir.path().join("asked");
        let asked_tx = self.dir.path().join("asked_tx");
        let coins = self.dir.path().join("coins");
        let gone = self.dir.path().join("gone");
        for file in [&asked, &asked_tx, &coins, &gone] {
            let _ = std::fs::remove_file(file);
        }
        let text = format!(
            "#!/bin/sh\nread -r verb\nread -r one\nread -r two\nread -r three\n\
             while read -r _; do :; done\ncase \"$verb\" in\n\
             getblockcount) echo 200 ;;\n\
             getindexinfo) echo '{{\"txindex\": {{\"synced\": {index}}}}}' ;;\n\
             getblockchaininfo) echo '{{\"chain\": \"regtest\", \"mediantime\": 1700000000}}' ;;\n\
             getnetworkinfo) echo '{{\"version\": {version}}}' ;;\n\
             signrawtransactionwithkey) echo \"$three\" >> '{1}'\n\
             [ -n \"$three\" ] || [ -e '{0}' ] && c=true || c=false\n\
             {wrong} && c=false\n\
             if {mined} && [ -n \"$three\" ]; then : > '{4}'; c=false; fi\n\
             echo '{{\"hex\": \"'\"$one\"'\", \"complete\": '$c'}}' ;;\n\
             gettxout) echo \"$one$two\" >> '{3}'\n\
             [ -e '{4}' ] && exit 0\n\
             case \"$one$two\" in\n\
             {other}|{coin}) echo '{{\"value\": 50.0}}' ;;\n\
             {late}) [ -e '{0}' ] && echo '{{\"value\": 0}}' || : > '{0}' ;;\nesac ;;\n\
             getrawtransaction) case \"$one\" in\n\
             {block}) ;;\n\
             {pool}) echo '{{\"vout\": []}}'; exit 0 ;;\n\
             {dumb}) exit 1 ;;\n\
             {late_block}) [ -e '{2}' ] || {{ : > '{2}'; exit 5; }} ;;\n\
             *) exit 5 ;;\nesac\n\
             echo '{{\"confirmations\": 3, \"vout\": []}}' ;;\n\
             *) exit 1 ;;\nesac\n",
            asked.display(),
            told.display(),
            asked_tx.display(),
            coins.display(),
            gone.display(),
        );
        let path = self.file("bitcoin-cli", &text);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        path.to_str().unwrap().to_owned()
    }
}

/// What a stand-in node has besides the coin of input 1. A coin is the txid and the
/// number of the output, without a space.
struct Node<'a> {
    version: u32,
    /// A synced transaction index.
    index: bool,
    /// One coin more.
    coin: &'a str,
    /// One that is there from the second question on.
    late: &'a str,
    /// The txid of a transaction in a block.
    block: &'a str,
    /// One that is in a block from the second question on.
    late_block: &'a str,
    /// One that is in the mempool.
    pool: &'a str,
    /// One for which the node gives no answer.
    dumb: &'a str,
    /// The payment gets into a block when the node is told of the coin of the parent.
    mined: bool,
    /// It never accepts the signing data.
    wrong: bool,
}

impl Default for Node<'_> {
    fn default() -> Self {
        Self {
            version: 320_100,
            index: true,
            coin: "none",
            late: "never",
            block: "none",
            late_block: "never",
            pool: "none",
            dumb: "none",
            mined: false,
            wrong: false,
        }
    }
}

fn tx(hex: &str) -> bitcoin::Transaction {
    bitcoin::consensus::encode::deserialize_hex(hex).unwrap()
}

/// Exit, the lines of stdout, and stderr on one line.
type Said = (Option<i32>, Vec<String>, String);

fn mt(args: &[&str], input: &str) -> Said {
    let o = assert_cmd::Command::cargo_bin("mt")
        .unwrap()
        .env("PATH", "/nonexistent")
        .args(args)
        .write_stdin(input.to_owned())
        .output()
        .unwrap();
    let err = String::from_utf8(o.stderr).unwrap();
    (
        o.status.code(),
        String::from_utf8(o.stdout)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect(),
        err.split_whitespace().collect::<Vec<_>>().join(" "),
    )
}

fn edited(hex: &str, f: impl Fn(&mut bitcoin::Transaction)) -> String {
    let mut tx = bitcoin::consensus::encode::deserialize_hex(hex).unwrap();
    f(&mut tx);
    bitcoin::consensus::encode::serialize_hex(&tx)
}

#[test]
fn the_parent_proves_an_anchor_without_a_node() {
    let p = Pair::new();
    let (code, _, err) = mt(&["encode", "--offline"], &p.payment);
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(err.contains("inputs carry no signature (input 0)"), "{err}");
    assert!(err.contains("with --parent"), "{err}");
    // Signed or not: the id does not cover the witnesses.
    for parent in ["parent", "bare"] {
        let parent = p.dir.path().join(parent);
        let (code, out, err) = p.encode(&p.payment, &parent, &["--offline"]);
        assert_eq!(code, Some(OK), "{err}");
        assert_eq!(out, p.strings);
        assert!(!err.contains("REFUSED"), "{err}");
    }
}

/// A signed parent is bearer material like the payment.
#[cfg(unix)]
#[test]
fn a_parent_file_that_others_can_read_is_warned_of() {
    use std::os::unix::fs::PermissionsExt;
    let p = Pair::new();
    std::fs::set_permissions(p.parent(), std::fs::Permissions::from_mode(0o644)).unwrap();
    let (code, _, err) = p.encode(&p.payment, &p.parent(), &["--offline", "--quiet"]);
    assert_eq!(code, Some(OK), "{err}");
    assert!(err.contains("the --parent file is mode 0644"), "{err}");
}

#[test]
fn the_parent_proves_the_amount() {
    let p = Pair::new();
    let with = |v: &str| p.encode(&p.payment, &p.parent(), &["--offline", "--input-value", v]);
    let (code, _, err) = with("0:0.00000001");
    assert_eq!(code, Some(NO), "{err}");
    assert!(
        err.contains("input 0: the amount given is 1 sat but the --parent transaction says 0 sat"),
        "{err}"
    );
    let (code, _, err) = with("0:0");
    assert_eq!(code, Some(OK), "{err}");
}

#[test]
fn the_amount_of_the_parent_counts_in_the_sum() {
    let p = Pair::new();
    // The parent's coin holds nothing and the other one too little.
    let more = ["--offline", "--input-value", "1:0.0001"];
    let (code, _, err) = p.encode(&p.payment, &p.parent(), &more);
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(err.contains("§8.2b"), "{err}");
}

#[test]
fn core_is_told_of_the_coin_it_does_not_have() {
    let p = Pair::new();
    let cli = p.node(320_100);
    let (code, out, err) = p.encode(&p.payment, &p.parent(), &["--bitcoin-cli", &cli]);
    assert_eq!(code, Some(OK), "{err}");
    assert_eq!(out, p.strings);
    assert!(err.contains(RIGHT), "{err}");
    assert!(
        err.contains("the node does not have the coin of input 0."),
        "{err}"
    );
    assert!(err.contains("Keep the parent too, signed."), "{err}");
    let told = std::fs::read_to_string(p.dir.path().join("told")).unwrap();
    let told: Vec<&str> = told.lines().collect();
    assert_eq!(told[0], "", "asked first with the node's own coins");
    let coins: serde_json::Value = serde_json::from_str(told[1]).unwrap();
    assert_eq!(
        coins,
        serde_json::json!([{
            "txid": json()["parent_txid"], "vout": 1,
            "scriptPubKey": "51024e73", "amount": "0"
        }]),
        "and only of the coin that the node lacks"
    );
}

/// The anchor kind is new in 28.0: an older Core calls its empty spend wrong.
#[test]
fn an_old_core_does_not_judge_an_anchor_that_the_parent_names() {
    let p = Pair::new();
    let cli = p.node(270_000);
    let (code, out, err) = p.encode(&p.payment, &p.parent(), &["--bitcoin-cli", &cli]);
    assert_eq!((code, out.len()), (Some(REFUSED), 0), "{err}");
    assert!(
        err.contains("a pay-to-anchor input needs Bitcoin Core 28.0 or newer"),
        "{err}"
    );
}

/// An empty input is finished only where its own coin is an anchor.
#[test]
fn an_unsigned_input_is_still_refused() {
    let p = Pair::new();
    let unsigned = edited(&p.payment, |tx| tx.input[1].witness.clear());
    let (code, out, err) = p.encode(&unsigned, &p.parent(), &["--offline"]);
    assert_eq!((code, out.len()), (Some(INVALID), 0), "{err}");
    assert!(err.contains("inputs carry no signature (input 1)"), "{err}");
    let other_coin = edited(&p.payment, |tx| tx.input[0].previous_output.vout = 0);
    let (code, _, err) = p.encode(&other_coin, &p.parent(), &["--offline"]);
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(err.contains("inputs carry no signature (input 0)"), "{err}");
}

#[test]
fn a_parent_that_no_input_spends_is_refused() {
    let p = Pair::new();
    let changed = edited(&std::fs::read_to_string(p.parent()).unwrap(), |tx| {
        tx.output[1].value = bitcoin::Amount::from_sat(1);
    });
    let changed = p.file("changed", &changed);
    let (code, out, err) = p.encode(&p.payment, &changed, &["--offline"]);
    assert_eq!((code, out.len()), (Some(INVALID), 0), "{err}");
    assert!(
        err.contains("no input spends an output of the --parent transaction"),
        "{err}"
    );
    // Each one is looked at, not only the first.
    let more = ["--offline", "--parent", changed.to_str().unwrap()];
    let (code, _, err) = p.encode(&p.payment, &p.parent(), &more);
    assert_eq!(code, Some(INVALID), "{err}");
}

#[test]
fn an_output_that_the_parent_does_not_have_is_refused() {
    let p = Pair::new();
    let payment = edited(&p.payment, |tx| tx.input[0].previous_output.vout = 2);
    let (code, _, err) = p.encode(&payment, &p.parent(), &["--offline"]);
    assert_eq!(code, Some(INVALID), "{err}");
    assert!(err.contains("input 0 spends output 2 of"), "{err}");
    assert!(err.contains("which has 2 output(s)"), "{err}");
}

#[test]
fn a_parent_file_holds_one_raw_transaction() {
    let p = Pair::new();
    for (name, body) in [
        ("empty", String::new()),
        ("strings", p.strings.join("\n")),
        ("two", format!("{0}\n{0}", p.payment)),
    ] {
        let (code, _, err) = p.encode(&p.payment, &p.file(name, &body), &["--offline"]);
        assert_eq!(code, Some(INVALID), "{name}: {err}");
        assert!(
            err.contains("the --parent file is not one raw transaction in hex"),
            "{name}: {err}"
        );
    }
}

#[test]
fn a_parent_file_that_is_not_there_is_refused() {
    let p = Pair::new();
    let gone = p.dir.path().join("gone");
    let (code, _, err) = p.encode(&p.payment, &gone, &["--offline"]);
    assert_eq!(code, Some(IO), "{err}");
    assert!(err.contains("cannot read the --parent file"), "{err}");
}

#[test]
fn the_parent_is_not_read_from_standard_input() {
    let p = Pair::new();
    let mut names = vec!["-"];
    if cfg!(unix) {
        names.push("/dev/stdin");
    }
    for name in names {
        let (code, _, err) = p.encode(&p.payment, Path::new(name), &["--offline"]);
        assert_eq!(code, Some(USAGE), "{name}: {err}");
        assert!(err.contains("--parent takes a file"), "{name}: {err}");
    }
}

#[test]
fn the_parent_is_never_the_output() {
    let p = Pair::new();
    let before = std::fs::read(p.parent()).unwrap();
    let link = p.dir.path().join("link");
    std::fs::hard_link(p.parent(), &link).unwrap();
    for out in [p.parent(), link] {
        let more = ["--offline", "--out", out.to_str().unwrap()];
        let (code, _, err) = p.encode(&p.payment, &p.parent(), &more);
        assert_eq!(code, Some(REFUSED), "{err}");
        let want = "the --out file is the same file as the --parent file";
        assert!(err.contains(want), "{err}");
        assert_eq!(std::fs::read(p.parent()).unwrap(), before);
    }
}

/// Signing an input that takes a scriptSig gives the parent another id.
#[test]
fn a_parent_that_is_not_signed_is_warned_of() {
    let p = Pair::new();
    let says = "is perhaps not signed: its input 0 is empty.";
    for (parent, warned) in [("bare", true), ("parent", false)] {
        let parent = p.dir.path().join(parent);
        // Once, though the file is given twice.
        let more = ["--offline", "--quiet", "--parent", parent.to_str().unwrap()];
        let (code, _, err) = p.encode(&p.payment, &parent, &more);
        assert_eq!(code, Some(OK), "{err}");
        assert_eq!(err.matches(says).count(), usize::from(warned), "{err}");
    }
}

#[test]
fn without_a_node_the_parent_is_named() {
    let p = Pair::new();
    let (code, _, err) = p.encode(&p.payment, &p.parent(), &["--offline", "--quiet"]);
    assert_eq!(code, Some(OK), "{err}");
    let want = "input 0 spends a coin of a --parent transaction. Without a node mt cannot tell";
    assert!(err.contains(want), "{err}");
    assert!(err.contains("Keep the parent too, signed."), "{err}");
}

#[test]
fn a_parent_that_can_never_exist_is_refused() {
    let p = Pair::new();
    let parent = std::fs::read_to_string(p.parent()).unwrap();
    let rich = edited(&parent, |tx| {
        tx.output[0].value = bitcoin::Amount::from_sat(2_100_000_000_000_001);
    });
    let twice = edited(&parent, |tx| tx.input.push(tx.input[0].clone()));
    for (body, why) in [
        (
            rich,
            "output 0 pays 2100000000000001 sat, more than 21,000,000 BTC",
        ),
        (
            twice,
            "its input 1 spends a coin that another input spends too",
        ),
    ] {
        let id = tx(&body).compute_txid();
        let on_it = edited(&p.payment, |tx| tx.input[0].previous_output.txid = id);
        let (code, out, err) = p.encode(&on_it, &p.file("never", &body), &["--offline"]);
        assert_eq!((code, out.len()), (Some(INVALID), 0), "{err}");
        assert!(err.contains(&format!("can never be valid: {why}")), "{err}");
    }
}

/// Without a transaction index the node cannot say that the parent or the payment is in a
/// block, but an output of it can.
#[test]
fn a_coin_that_is_gone_from_a_parent_in_a_block_is_refused() {
    let p = Pair::new();
    let parent = json()["parent_txid"].as_str().unwrap().to_owned();
    // The parent with a third output, and a payment that spends the anchor of that one.
    let more = std::fs::read_to_string(p.parent()).unwrap();
    let more = edited(&more, |tx| tx.output.push(tx.output[0].clone()));
    let more_id = tx(&more).compute_txid();
    let on_more = edited(&p.payment, |tx| tx.input[0].previous_output.txid = more_id);
    let more = p.file("more", &more);
    let index = false;
    let coins = [
        (&p.payment, p.parent(), format!("{parent}0"), "none"),
        (&on_more, more, format!("{more_id}2"), "none"),
        // An output of the payment itself.
        (
            &p.payment,
            p.parent(),
            format!("{}0", tx(&p.payment).compute_txid()),
            "none",
        ),
        // The index is being built, and has the parent already.
        (&p.payment, p.parent(), "none".to_owned(), &parent),
    ];
    for (payment, file, coin, block) in &coins {
        let gone = p.node_with(Node {
            index,
            coin,
            block,
            ..Node::default()
        });
        let (code, out, err) = p.encode(payment, file, &["--bitcoin-cli", &gone]);
        assert_eq!((code, out.len()), (Some(NO), 0), "{err}");
        assert!(err.contains("§8.5, input 0 ("), "{err}");
        assert!(err.contains(") is spent already"), "{err}");
        assert!(err.contains("a second payment would pay twice"), "{err}");
    }
    // No output of it is there: it may not have been sent.
    let unsent = p.node_with(Node {
        index,
        ..Node::default()
    });
    let (code, _, err) = p.encode(&p.payment, &p.parent(), &["--bitcoin-cli", &unsent]);
    assert_eq!(code, Some(OK), "{err}");
    assert!(err.contains("mt cannot tell which."), "{err}");
    // The parent came into a block after the coin was asked for: it is there now.
    let now = p.node_with(Node {
        index,
        coin: &format!("{parent}0"),
        late: &format!("{parent}1"),
        ..Node::default()
    });
    let (code, _, err) = p.encode(&p.payment, &p.parent(), &["--bitcoin-cli", &now]);
    assert!(!err.contains("spent already"), "{err}");
    assert_eq!(code, Some(OK), "{err}");
}

/// A higher fee replaces the parent: its own coin is gone, and it is nowhere.
#[test]
fn a_parent_that_was_replaced_is_refused() {
    let p = Pair::new();
    let parent = tx(&std::fs::read_to_string(p.parent()).unwrap());
    let own = parent.input[0].previous_output;
    let block = own.txid.to_string();
    let coin = format!("{}{}", own.txid, own.vout);
    let id = parent.compute_txid().to_string();
    // What is there at the second question got into a block just now.
    for (coin, late, late_block, code) in [
        ("none", "never", "never", Some(NO)),
        (&*coin, "never", "never", Some(OK)),
        ("none", &*coin, "never", Some(OK)),
        ("none", "never", &*id, Some(OK)),
    ] {
        let node = p.node_with(Node {
            coin,
            late,
            late_block,
            block: &block,
            ..Node::default()
        });
        let (got, out, err) = p.encode(&p.payment, &p.parent(), &["--bitcoin-cli", &node]);
        assert_eq!((got, out.is_empty()), (code, code == Some(NO)), "{err}");
        let want = format!(
            ") can never exist: its --parent transaction spends {own}, which is spent already or never existed"
        );
        let refused = err.contains(&want)
            && err.contains("If the payment was already made again")
            && err.contains("by that transaction itself, on it, or from other coins")
            && err.contains("do not build another one: it would pay twice")
            && err.contains("on that transaction if it replaces the parent, else from other");
        assert_eq!(refused, code == Some(NO), "{err}");
    }
}

/// The same without a transaction index: another output of the transaction that made the
/// parent's own coin shows that it is in a block.
#[test]
fn a_parent_whose_own_coin_is_gone_is_refused_without_an_index() {
    let p = Pair::new();
    let parent = tx(&std::fs::read_to_string(p.parent()).unwrap());
    let own = parent.input[0].previous_output;
    let coin = |vout: u32| format!("{}{vout}", own.txid);
    let (its, another, last) = (coin(own.vout), coin(own.vout + 1), coin(99));
    let anchor = format!("{}1", parent.compute_txid());
    let block = own.txid.to_string();
    for (coin, late, block, code) in [
        (&*another, "never", "none", Some(NO)),
        (&*last, "never", "none", Some(NO)),
        // The index is being built, and has that transaction already.
        ("none", "never", &*block, Some(NO)),
        // Nothing of it is there: it may not have been sent.
        ("none", "never", "none", Some(OK)),
        (&*its, "never", "none", Some(OK)),
        // What is there at the second question got into a block just now: that coin, or
        // the parent, which spends it.
        (&*another, &*its, "none", Some(OK)),
        (&*another, &*anchor, "none", Some(OK)),
    ] {
        let node = p.node_with(Node {
            index: false,
            coin,
            late,
            block,
            ..Node::default()
        });
        let (got, out, err) = p.encode(&p.payment, &p.parent(), &["--bitcoin-cli", &node]);
        assert_eq!((got, out.is_empty()), (code, code == Some(NO)), "{err}");
        let id = parent.compute_txid();
        let refused = err.contains(&format!(
            "§8.5, input 0 ({id}:1) is spent already or can never exist"
        )) && err.contains(&format!("Its --parent transaction spends {own}."))
            && err
                .contains("Or that transaction never had such an output, or it is one that nobody")
            && err.contains("a second payment would pay twice")
            && err.contains("made again on another parent");
        assert_eq!(refused, code == Some(NO), "{err}");
    }
    // An output of the parent is there too, so the parent is in a block: that is said.
    let both = format!("{another}|{}0", parent.compute_txid());
    let node = p.node_with(Node {
        index: false,
        coin: &both,
        ..Node::default()
    });
    let (code, _, err) = p.encode(&p.payment, &p.parent(), &["--bitcoin-cli", &node]);
    assert_eq!(code, Some(NO), "{err}");
    assert!(err.contains(":1) is spent already"), "{err}");
    assert!(!err.contains("can never exist"), "{err}");
}

#[test]
fn a_wrong_signature_beside_a_coin_of_the_parent_is_called_wrong() {
    let p = Pair::new();
    let node = p.node_with(Node {
        wrong: true,
        ..Node::default()
    });
    let (code, out, err) = p.encode(&p.payment, &p.parent(), &["--bitcoin-cli", &node]);
    assert_eq!((code, out.len()), (Some(NO), 0), "{err}");
    assert!(err.contains("does not accept the signing data"), "{err}");
}

#[test]
fn a_payment_that_gets_into_a_block_meanwhile_is_not_called_wrong() {
    let p = Pair::new();
    let node = p.node_with(Node {
        mined: true,
        ..Node::default()
    });
    let (code, out, err) = p.encode(&p.payment, &p.parent(), &["--bitcoin-cli", &node]);
    assert_eq!((code, out.len()), (Some(REFUSED), 0), "{err}");
    assert!(
        err.contains("signatures not checked: the node does not have every coin"),
        "{err}"
    );
    assert!(!err.contains("does not accept"), "{err}");
}

/// What shows nothing, and which coins of the parent are looked at.
#[test]
fn a_coin_of_the_parent_that_shows_nothing_is_passed_over() {
    let p = Pair::new();
    let parent = tx(&std::fs::read_to_string(p.parent()).unwrap());
    let own = parent.input[0].previous_output;
    let sibling = format!("{}{}", own.txid, own.vout + 1);
    let block = own.txid.to_string();
    // Its maker is in the mempool, or the node gave no answer for it.
    for (pool, dumb) in [(&*block, "none"), ("none", &*block)] {
        let node = p.node_with(Node {
            index: false,
            pool,
            dumb,
            ..Node::default()
        });
        let (_, _, err) = p.encode(&p.payment, &p.parent(), &["--bitcoin-cli", &node]);
        assert!(!err.contains("REFUSED"), "{err}");
    }
    // Asked again: the coin of the parent first, that of the payment last.
    let node = p.node_with(Node {
        index: false,
        coin: &sibling,
        ..Node::default()
    });
    let (code, _, err) = p.encode(&p.payment, &p.parent(), &["--bitcoin-cli", &node]);
    assert_eq!(code, Some(NO), "{err}");
    let asked = std::fs::read_to_string(p.dir.path().join("coins")).unwrap();
    let asked: Vec<&str> = asked.lines().collect();
    let last = [
        format!("{}{}", own.txid, own.vout),
        format!("{}1", parent.compute_txid()),
    ];
    assert_eq!(asked[asked.len() - 2..], last);
    // The coin that is gone stands behind a null outpoint and `n` coins, of as many
    // unsent transactions or of one.
    let hex = std::fs::read_to_string(p.parent()).unwrap();
    for (n, one, code) in [
        (0u8, false, NO),
        (9, false, NO),
        (10, false, OK),
        (10, true, NO),
    ] {
        let more = edited(&hex, |t| {
            let mut first = vec![t.input[0].clone()];
            first[0].previous_output = bitcoin::OutPoint::null();
            for k in 0..n {
                let mut i = t.input[0].clone();
                let id = bitcoin::hashes::Hash::from_byte_array([if one { 1 } else { k + 1 }; 32]);
                let vout = if one { u32::from(k) } else { 0 };
                i.previous_output = bitcoin::OutPoint::new(bitcoin::Txid::from_raw_hash(id), vout);
                first.push(i);
            }
            t.input.splice(0..0, first);
        });
        let id = tx(&more).compute_txid();
        let payment = edited(&p.payment, |t| t.input[0].previous_output.txid = id);
        // An old Core refuses the number of a null outpoint, a new one says "not there":
        // it is not asked for.
        let node = p.node_with(Node {
            index: false,
            coin: &sibling,
            ..Node::default()
        });
        let (got, _, err) = p.encode(&payment, &p.file("more", &more), &["--bitcoin-cli", &node]);
        assert_eq!(got, Some(code), "{n}: {err}");
        let asked = std::fs::read_to_string(p.dir.path().join("coins")).unwrap();
        assert!(!asked.contains(&"0".repeat(64)), "{asked}");
        assert!(
            !asked.contains(&format!("{}100", "01".repeat(32))),
            "{asked}"
        );
    }
    // A coin that is there does not hide one behind it that is gone.
    let first = bitcoin::OutPoint::new(own.txid, own.vout + 1);
    let more = edited(&hex, |t| {
        let mut i = t.input[0].clone();
        i.previous_output = first;
        t.input.insert(0, i);
    });
    let id = tx(&more).compute_txid();
    let payment = edited(&p.payment, |t| t.input[0].previous_output.txid = id);
    let node = p.node_with(Node {
        index: false,
        coin: &sibling,
        ..Node::default()
    });
    let (code, _, err) = p.encode(&payment, &p.file("two", &more), &["--bitcoin-cli", &node]);
    assert_eq!(code, Some(NO), "{err}");
    assert!(
        err.contains(&format!("Its --parent transaction spends {own}.")),
        "{err}"
    );
}

/// The payment needs its parents in the chain, and one coin is spent once.
#[test]
fn a_parent_that_spends_a_coin_of_the_payment_is_refused() {
    let p = Pair::new();
    let parent = tx(&std::fs::read_to_string(p.parent()).unwrap());
    let id = parent.compute_txid();
    let coin = parent.input[0].previous_output;
    let own = edited(&p.payment, |tx| tx.input[1].previous_output = coin);
    let said = format!("§8.2b, the --parent transaction {id} and this payment spend the same coin");
    let (code, out, err) = p.encode(&own, &p.parent(), &["--offline"]);
    assert_eq!((code, out.len()), (Some(INVALID), 0), "{err}");
    assert!(err.contains(&format!("{said} ({coin})")), "{err}");
    // Two parents of one payment.
    let hex = std::fs::read_to_string(p.parent()).unwrap();
    let second = edited(&hex, |tx| tx.output[0].value = bitcoin::Amount::from_sat(7));
    let second_id = tx(&second).compute_txid();
    let both = edited(&p.payment, |tx| {
        tx.input[1].previous_output = bitcoin::OutPoint::new(second_id, 0);
    });
    let second = p.file("second", &second);
    let more = ["--offline", "--parent", second.to_str().unwrap()];
    let (code, out, err) = p.encode(&both, &p.parent(), &more);
    assert_eq!((code, out.len()), (Some(INVALID), 0), "{err}");
    let want = format!(
        "the --parent transaction {second_id} and the --parent transaction {id} spend the \
         same coin ({coin})"
    );
    assert!(err.contains(&want), "{err}");
}

/// A redeem script that is not that of the coin: Core would refuse the call.
#[test]
fn a_script_that_is_not_that_of_the_coin_is_wrong() {
    let p = Pair::new();
    let program = |n: &str| bitcoin::ScriptBuf::from_hex(&format!("0014{}", n.repeat(20))).unwrap();
    let hex = std::fs::read_to_string(p.parent()).unwrap();
    let parent = edited(&hex, |tx| {
        tx.output[0].script_pubkey = program("07").to_p2sh();
    });
    let id = tx(&parent).compute_txid();
    let parent = p.file("nested", &parent);
    for (n, code) in [("07", OK), ("08", NO)] {
        let payment = edited(&p.payment, |tx| {
            tx.input[0].previous_output.txid = id;
            tx.input[1].previous_output = bitcoin::OutPoint::new(id, 0);
            let push = bitcoin::script::PushBytesBuf::try_from(program(n).to_bytes()).unwrap();
            let script = bitcoin::script::Builder::new().push_slice(push);
            tx.input[1].script_sig = script.into_script();
        });
        let _ = std::fs::remove_file(p.dir.path().join("told"));
        let node = p.node(320_100);
        let (got, _, err) = p.encode(&payment, &parent, &["--bitcoin-cli", &node]);
        assert_eq!(got, Some(code), "{err}");
        let told = std::fs::read_to_string(p.dir.path().join("told")).unwrap();
        assert_eq!(
            told.lines().count(),
            if code == OK { 2 } else { 1 },
            "{told}"
        );
        let want = "Bitcoin Core does not accept the signing data of input 1";
        assert_eq!(err.contains(want), code == NO, "{err}");
    }
}

/// A PSBT that does not name the anchor never finalizes, and says no amount.
#[test]
fn a_psbt_that_does_not_name_the_coin_gets_a_way_on() {
    let p = Pair::new();
    let signed: bitcoin::Transaction =
        bitcoin::consensus::encode::deserialize_hex(&p.payment).unwrap();
    let mut bare = signed.clone();
    bare.input[1].witness.clear();
    let mut psbt = bitcoin::Psbt::from_unsigned_tx(bare).unwrap();
    psbt.inputs[1].final_script_witness = Some(signed.input[1].witness.clone());
    let says = |psbt: &bitcoin::Psbt, want: &str| {
        let file = p.dir.path().join("psbt");
        std::fs::write(&file, psbt.serialize()).unwrap();
        let more = ["--offline", "--in", file.to_str().unwrap()];
        let (code, _, err) = p.encode("", &p.parent(), &more);
        assert_eq!(code, Some(INVALID), "{err}");
        assert!(err.contains(want), "{err}");
        assert!(err.contains("as raw hex, and with --parent"), "{err}");
    };
    says(&psbt, "§8.1, 1 of 2 inputs are not finalized (input 0)");
    psbt.inputs[0].final_script_sig = Some(bitcoin::ScriptBuf::from_hex("0100").unwrap());
    says(&psbt, "§8.2c, input 0, 1 carries no UTXO record");
}

/// What is wrong with a transaction that this payment does not need says nothing of it.
#[test]
fn a_parent_that_no_input_names_does_not_condemn_the_payment() {
    let p = Pair::new();
    let hex = std::fs::read_to_string(p.parent()).unwrap();
    let old = edited(&hex, |tx| tx.output[0].value = bitcoin::Amount::from_sat(7));
    let twice = edited(&hex, |tx| tx.input.push(tx.input[0].clone()));
    let sibling = edited(&p.payment, |tx| {
        tx.output[0].value = bitcoin::Amount::from_sat(7);
    });
    for body in [old, twice, sibling] {
        let other = p.file("other", &body);
        let more = ["--offline", "--parent", other.to_str().unwrap()];
        let (code, _, err) = p.encode(&p.payment, &p.parent(), &more);
        assert_eq!(code, Some(INVALID), "{err}");
        assert!(err.contains("§8.2d, no input spends an output of"), "{err}");
        assert!(!err.contains("never be sent"), "{err}");
    }
}

/// The input of a coinbase names no coin: two of them do not spend the same one.
#[test]
fn two_coinbase_parents_are_taken() {
    let p = Pair::new();
    let hex = std::fs::read_to_string(p.parent()).unwrap();
    let coinbase = |n: u8| {
        edited(&hex, |tx| {
            tx.input.truncate(1);
            tx.input[0].previous_output = bitcoin::OutPoint::null();
            tx.input[0].script_sig = bitcoin::ScriptBuf::from_bytes(vec![1, n]);
            tx.input[0].witness = bitcoin::Witness::new();
        })
    };
    let (one, two) = (coinbase(1), coinbase(2));
    let payment = edited(&p.payment, |t| {
        t.input[0].previous_output.txid = tx(&one).compute_txid();
        t.input[1].previous_output = bitcoin::OutPoint::new(tx(&two).compute_txid(), 1);
        t.input[1].witness = bitcoin::Witness::new();
        t.output[0].value = bitcoin::Amount::ZERO;
    });
    let two = p.file("two", &two);
    let more = ["--offline", "--parent", two.to_str().unwrap()];
    let (code, _, err) = p.encode(&payment, &p.file("one", &one), &more);
    assert_eq!(code, Some(OK), "{err}");
}
