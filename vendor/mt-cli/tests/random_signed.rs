//! Signed payments made at random (script kinds, inputs, amounts, locks), a part of
//! them damaged in one way each, as Bitcoin Core judged them on regtest: what `mt`
//! says of the signatures and of the set number against that. The node here replays
//! the stored answers, so this needs no Core.

mod common;
use common::exit::{NO, OK};
use mt_codec::string_layer::pipeline;

const RIGHT: &str = "signatures checked: Bitcoin Core accepts every one of them.";
const WRONG: &str = "Bitcoin Core does not accept the signing data";

struct Case {
    label: String,
    hex: String,
    wtxid: String,
    allowed: bool,
    /// The exit codes of the live run: `encode` and `verify` with the node, and
    /// `encode --offline`.
    encode: i32,
    verify: i32,
    encode_offline: i32,
    coins: Vec<serde_json::Value>,
    sign_reply: serde_json::Value,
}

impl Case {
    fn strings(&self) -> String {
        let tx: bitcoin::Transaction =
            bitcoin::consensus::encode::deserialize_hex(&self.hex).unwrap();
        let bytes = bitcoin::consensus::serialize(&tx);
        let mut text = pipeline::encode(&bytes, &self.wtxid).unwrap().join("\n");
        text.push('\n');
        text
    }
}

fn cases() -> Vec<Case> {
    let v: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/random_signed.json")).unwrap();
    let text = |v: &serde_json::Value| v.as_str().unwrap().to_owned();
    let number = |v: &serde_json::Value| i32::try_from(v.as_i64().unwrap()).unwrap();
    v["cases"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(n, c)| Case {
            label: format!("case {n}: {} {}", c["kinds"], c["damage"]),
            hex: text(&c["hex"]),
            wtxid: text(&c["wtxid"]),
            allowed: c["core"] == "allowed",
            encode: number(&c["encode"]),
            verify: number(&c["verify"]),
            encode_offline: number(&c["encode_offline"]),
            coins: c["coins"].as_array().unwrap().clone(),
            sign_reply: c["sign_reply"].clone(),
        })
        .collect()
}

/// `mt` with no `bitcoin-cli` on its path: exit, stdout, and stderr on one line.
fn mt(args: &[&str], input: &str) -> (i32, String, String) {
    let o = assert_cmd::Command::cargo_bin("mt")
        .unwrap()
        .env("PATH", "/nonexistent")
        .args(args)
        .write_stdin(input.to_owned())
        .output()
        .unwrap();
    let err = String::from_utf8(o.stderr).unwrap();
    let flat = err.split_whitespace().collect::<Vec<_>>().join(" ");
    (
        o.status.code().unwrap(),
        String::from_utf8(o.stdout).unwrap(),
        flat,
    )
}

/// A `bitcoin-cli` that answers for the coins and the signatures of one case.
fn node(case: &Case) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().display().to_string();
    std::fs::write(dir.path().join("sign"), case.sign_reply.to_string()).unwrap();
    for c in &case.coins {
        let coin = format!(
            r#"{{"value": {}, "confirmations": 20, "scriptPubKey": {{"hex": {}}}}}"#,
            c["value"].as_str().unwrap(),
            c["scriptPubKey"]
        );
        let name = format!("coin-{}-{}", c["txid"].as_str().unwrap(), c["vout"]);
        std::fs::write(dir.path().join(name), coin).unwrap();
    }
    let script = format!(
        // Builtins only: `mt` hands its own path, which is empty here, to the helper.
        "#!/bin/sh\nread -r verb\nread -r one\nread -r two\nwhile read -r _; do :; done\n\
         say() {{ IFS= read -r line < \"$1\"; printf '%s\\n' \"$line\"; }}\n\
         case \"$verb\" in\n\
         getblockcount) echo 500 ;;\n\
         getindexinfo) echo '{{\"txindex\": {{\"synced\": true}}}}' ;;\n\
         getblockchaininfo) echo '{{\"chain\": \"regtest\", \"mediantime\": 1700000000}}' ;;\n\
         getnetworkinfo) echo '{{\"version\": 310100}}' ;;\n\
         signrawtransactionwithkey) say '{at}/sign' ;;\n\
         gettxout) say \"{at}/coin-$one-$two\" ;;\n\
         getrawtransaction) exit 5 ;;\n\
         *) exit 1 ;;\nesac\n"
    );
    let path = dir.path().join("bitcoin-cli");
    std::fs::write(&path, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    dir
}

/// The strings are built here with the wtxid that Core showed. `verify` derives the
/// set number from the bytes, and passes only where the two agree.
#[test]
fn the_set_number_is_that_of_the_wtxid_that_core_showed() {
    let cases = cases();
    assert!(cases.iter().any(|c| c.allowed) && cases.iter().any(|c| !c.allowed));
    for case in &cases {
        let (code, _, err) = mt(&["verify", "--offline"], &case.strings());
        assert_eq!(code, OK, "{}: {err}", case.label);
        let set = format!("set 0x{},", &case.wtxid[..5]);
        let copy = format!("SIGNED COPY {}", &case.wtxid[..8]);
        assert!(
            err.contains(&set) && err.contains(&copy),
            "{}: {err}",
            case.label
        );
    }
}

/// Without a node `mt` goes by the shape of the signing data. It must take all that
/// Core takes, and answers the rest as it did in the live run.
#[test]
fn without_a_node_nothing_that_core_takes_is_refused() {
    for case in &cases() {
        let (code, out, err) = mt(&["encode", "--offline"], &case.hex);
        assert_eq!(code, case.encode_offline, "{}: {err}", case.label);
        if case.allowed {
            assert_eq!(code, OK, "{}: {err}", case.label);
        }
        let strings = if code == OK {
            case.strings()
        } else {
            String::new()
        };
        assert_eq!(out, strings, "{}", case.label);
    }
}

#[cfg(unix)]
#[test]
fn what_is_said_of_the_signatures_is_what_core_said() {
    for case in &cases() {
        let dir = node(case);
        let cli = dir.path().join("bitcoin-cli");
        let cli = cli.to_str().unwrap();
        let (code, out, err) = mt(&["encode", "--bitcoin-cli", cli], &case.hex);
        assert_eq!(code, case.encode, "{}: {err}", case.label);
        let (seen, _, said) = mt(&["verify", "--bitcoin-cli", cli], &case.strings());
        assert_eq!(seen, case.verify, "{}: {said}", case.label);
        if case.allowed {
            assert_eq!((code, seen), (OK, OK), "{}: {err}", case.label);
            assert_eq!(out, case.strings(), "{}", case.label);
            assert!(err.contains(RIGHT), "{}: {err}", case.label);
            assert!(said.contains(RIGHT), "{}: {said}", case.label);
        } else {
            assert_ne!(code, OK, "{}: {err}", case.label);
            assert_eq!(out, "", "{}", case.label);
            assert_eq!(seen, NO, "{}: {said}", case.label);
            assert!(said.contains(WRONG), "{}: {said}", case.label);
        }
    }
}
