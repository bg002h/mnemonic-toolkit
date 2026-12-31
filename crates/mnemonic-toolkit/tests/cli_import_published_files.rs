//! `import-wallet` against files that OTHER programs publish as their own test
//! data (sources in `tests/fixtures/wallet_import/published/README.md`), so a
//! row cannot pass on a shape that only the toolkit writes.
//!
//! The expected addresses do not come from the toolkit: they are Bitcoin Core
//! 31.1's (`deriveaddresses`) or the other program's own, as each row says.

use assert_cmd::Command;
use miniscript::{Descriptor, DescriptorPublicKey};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::str::FromStr;

const PUBLISHED: &str = "tests/fixtures/wallet_import/published";

fn published(rel: &str) -> PathBuf {
    Path::new(PUBLISHED).join(rel)
}

/// Run `import-wallet --json` on a file: exit code, stdout, stderr.
fn import(file: &Path, args: &[&str]) -> (i32, String, String) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["import-wallet", "--json", "--blob"])
        .arg(file)
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

/// The descriptors of a run that must succeed, and its stderr.
fn descriptors(file: &Path, args: &[&str]) -> (Vec<String>, String) {
    let (code, stdout, stderr) = import(file, args);
    assert_eq!(code, 0, "{}: {stderr}", file.display());
    let v: Value = serde_json::from_str(&stdout).unwrap();
    let d = v
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["bundle"]["descriptor"].as_str().unwrap().to_string())
        .collect();
    (d, stderr)
}

/// Address `index` of chain `chain` (0 receive, 1 change) of a descriptor.
fn address(desc: &str, network: bitcoin::Network, chain: usize, index: u32) -> String {
    let d = Descriptor::<DescriptorPublicKey>::from_str(desc).unwrap();
    d.into_single_descriptors().unwrap()[chain]
        .derive_at_index(index)
        .unwrap()
        .address(network)
        .unwrap()
        .to_string()
}

fn mainnet_receive(desc: &str) -> [String; 2] {
    [0, 1].map(|i| address(desc, bitcoin::Network::Bitcoin, 0, i))
}

/// Write `text` into a fresh directory; the directory lives as long as the guard.
fn temp_file(text: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("wallet");
    std::fs::write(&path, text).unwrap();
    (dir, path)
}

fn edited(rel: &str, from: &str, to: &str) -> (tempfile::TempDir, PathBuf) {
    let text = std::fs::read_to_string(published(rel)).unwrap();
    assert!(text.contains(from), "{rel} has no {from:?}");
    temp_file(&text.replacen(from, to, 1))
}

// ---- Jade: `test_data/multisig_file_*.dat` and the `.json` beside each ----

/// Every setup file Jade publishes gives the script, the threshold and the key
/// order that Jade's own `.json` beside it states. Addresses: Core 31.1.
#[test]
fn jade_published_setup_files_give_jades_wallet() {
    let rows = [
        (
            "p2sh",
            "sh(sortedmulti(2,",
            "34SnGKdCjuyTsQY9Rj1dnAa1ssPgbvViDq",
            "34p2Kfk4jmM5obctCyahCcn9RHtSxMdkya",
        ),
        (
            "p2sh-p2wsh",
            "sh(wsh(multi(2,",
            "3PLFHe1i1nfsUAzcewNsBGKoDWquZdMxRd",
            "3EFbYVPPAanGv3BCJM2SRuthoXM6SN8j4J",
        ),
        (
            "p2wsh",
            "wsh(sortedmulti(1,",
            "bc1q3ady6r2s2za5ewnyktrnq3rzy9qv5v53h5vzc5ny49tvmgzsk6sq9jzsuq",
            "bc1qaf79yt0xqztkz8m9wr8slh9slvwtq0snvyd9p4hzsh922gn4mycqxt4er5",
        ),
        (
            "p2wsh-p2sh",
            "sh(wsh(sortedmulti(1,",
            "32ejLKEoV7BbHiTizG7EsZuLMS5uas2oyk",
            "3ESFSu3xX5M1MtKBugrjJeAUSsSFYB6ygV",
        ),
        (
            "nunchuk",
            "wsh(sortedmulti(2,",
            "bc1qvc25ekxm9x4rcp3ehd4td8kmm94wdhzrnjamydvcx8myzkq80vmq2rhymu",
            "bc1qg4psajujl79f6v06gytqdssl7nmcfhjq73ale89m9g3mmyg8ntnqw3xpyf",
        ),
        (
            "sparrow",
            "wsh(sortedmulti(3,",
            "bc1q905ul7dhqkzhrs8sfymf6jv3fg3690p93u5unj0sk4laztsvcdms4td3xx",
            "bc1qfg0aqdhlvdg96wx30utqqwg0kxl59mx5gp6z2cw7ua7mtucpgwfsyjrweu",
        ),
        (
            "specter",
            "wsh(multi(1,",
            "bc1q6wpepkuhndh2f4q5kzm0fd6k7853dr5m2qavkwzlqk92uzg5k25srpr0vn",
            "bc1qx3qtpq3jculncu2eyvhy26p34cwu9qgmsr0cwemgvjjr4t90g6pqpss452",
        ),
    ];
    for (name, head, first, second) in rows {
        let file = published(&format!("jade/multisig_file_{name}.dat"));
        let (d, _) = descriptors(&file, &["--network", "mainnet"]);
        assert_eq!(d.len(), 1, "{name}");
        assert!(d[0].starts_with(head), "{name}: {}", d[0]);
        assert_eq!(mainnet_receive(&d[0]), [first, second], "{name}");
    }
}

/// The same key with the header of its stated path, `m/48'/0'/0'/2'`. Jade's test
/// keys say depth 3 for that path, and `bundle` refuses such a key; the public
/// key and the chain code, and so every address, stay.
fn at_stated_path(xpub: &str) -> String {
    let mut key = bitcoin::bip32::Xpub::from_str(xpub).unwrap();
    key.depth = 4;
    key.child_number = bitcoin::bip32::ChildNumber::from_hardened_idx(2).unwrap();
    key.to_string()
}

/// A `Sorted: False` file of Jade's tests as Jade's RPC reply wraps it, and its
/// cards: the `md1` of `bundle --import-json` is the card of the unsorted
/// descriptor.
#[test]
fn jade_reply_with_sorted_false_makes_cards_of_the_unsorted_wallet() {
    let mut text = std::fs::read_to_string(published("jade/multisig_file_specter.dat")).unwrap();
    let theirs = [
        "xpub6DKw8J3a2uow2TiJn64sQCg8BFhuaVUG3Uk12jhQb3M9gQZpjGHFyBVpyheKRHPnk1WjR4X3n59xfUbN7X1Qw5pDVy3z2pb14pAMqKjDQnF",
        "xpub6Ch41kHXUBgLjAPHeSZCC1v8emQ2x2BhDcRHcxbhSmqTV8AmGYh8xQdLzM5uPpvScYAMjcMFHL983xvuqYWtW1athULQ2W9mV37ZKbkMjML",
    ];
    let ours = theirs.map(at_stated_path);
    for (their, our) in theirs.iter().zip(&ours) {
        assert!(text.contains(their), "{their}");
        text = text.replace(their, our);
    }
    let reply =
        serde_json::json!({"id": "1", "multisig_name": "Jade File Test", "multisig_file": text});
    let (dir, file) = temp_file(&reply.to_string());
    let (code, envelope, stderr) = import(&file, &["--network", "mainnet"]);
    assert_eq!(code, 0, "{stderr}");
    let v: Value = serde_json::from_str(&envelope).unwrap();
    let desc = v[0]["bundle"]["descriptor"].as_str().unwrap();
    assert!(desc.starts_with("wsh(multi(1,"), "{desc}");
    assert_eq!(v[0]["roundtrip"]["semantic_match"], true, "{envelope}");

    let envelope_file = dir.path().join("e.json");
    std::fs::write(&envelope_file, &envelope).unwrap();
    let md1 = |args: &[&str]| -> Vec<String> {
        let out = Command::cargo_bin("mnemonic")
            .unwrap()
            .args(["bundle", "--network", "mainnet"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .filter(|l| l.starts_with("md1"))
            .map(str::to_string)
            .collect()
    };
    let from_import = md1(&["--import-json", envelope_file.to_str().unwrap()]);
    let keys = [
        format!("[e3ebcc79/48'/0'/0'/2']{}/<0;1>/*", ours[0]),
        format!("[8d688ea0/48'/0'/0'/2']{}/<0;1>/*", ours[1]),
    ];
    let by_hand = format!("wsh(multi(1,{},{}))", keys[0], keys[1]);
    assert!(!from_import.is_empty());
    assert_eq!(from_import, md1(&["--descriptor", &by_hand]));
}

/// Jade reads `Sorted:` in any letter case and refuses every value but true and
/// false (`main/process/register_multisig.c:380-396`; its own bad-file test).
#[test]
fn setup_file_sorted_line_is_read_as_jade_reads_it() {
    for (line, head) in [
        ("sorted: FALSE", "wsh(multi(1,"),
        ("SORTED: true", "wsh(sortedmulti(1,"),
    ] {
        let (_d, file) = edited("jade/multisig_file_specter.dat", "Sorted: False", line);
        let (d, _) = descriptors(&file, &["--network", "mainnet"]);
        assert!(d[0].starts_with(head), "{line}: {}", d[0]);
    }
    let (code, stdout, stderr) = import(
        &published("jade/multisig_bad_file_sorted.dat"),
        &["--network", "mainnet"],
    );
    assert_eq!((code, stdout.as_str()), (2, ""), "{stderr}");
    assert!(
        stderr.contains("line 7: `Sorted:` must be `True` or `False`") && !stderr.contains("Maybe"),
        "{stderr}"
    );
    let (_d, twice) = edited(
        "jade/multisig_file_specter.dat",
        "Sorted: False",
        "Sorted: False\nsorted: True",
    );
    let (code, _, stderr) = import(&twice, &["--network", "mainnet"]);
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("repeated `Sorted:` header"), "{stderr}");
}

/// A line the reader does not know stops the import and is named: it could
/// state another wallet. The holder's way on is the wallet's descriptor.
#[test]
fn setup_file_unknown_line_stops_the_import_by_name() {
    let (_d, file) = edited(
        "jade/multisig_file_p2wsh.dat",
        "Format: P2WSH",
        "Format: P2WSH\nTimelock: 144",
    );
    let (code, stdout, stderr) = import(&file, &["--network", "mainnet"]);
    assert_eq!((code, stdout.as_str()), (2, ""), "{stderr}");
    assert!(
        stderr.contains("line 5: `Timelock:` is not known"),
        "{stderr}"
    );
    assert!(stderr.contains("--format descriptor"), "{stderr}");

    // Headers in another letter case were passed over as well.
    let (_d, file) = edited("jade/multisig_file_p2wsh.dat", "Format:", "format:");
    let (code, _, stderr) = import(
        &file,
        &["--network", "mainnet", "--format", "coldcard-multisig"],
    );
    assert_eq!(code, 2, "{stderr}");
    assert!(
        stderr.contains("line 4: `format:` must be spelled `Format:`"),
        "{stderr}"
    );
}

/// `multisig_file_jade.dat` carries a blinding key, for the same wallet on the
/// Liquid network. The Bitcoin wallet is read, a warning says that the cards do
/// not hold that key, and the key itself is shown nowhere.
#[test]
fn setup_file_with_blinding_key_is_read_with_a_warning() {
    let file = published("jade/multisig_file_jade.dat");
    let (d, stderr) = descriptors(&file, &["--network", "mainnet"]);
    assert!(d[0].starts_with("wsh(multi(1,"), "{}", d[0]);
    assert_eq!(
        mainnet_receive(&d[0]),
        [
            "bc1q6wpepkuhndh2f4q5kzm0fd6k7853dr5m2qavkwzlqk92uzg5k25srpr0vn",
            "bc1qx3qtpq3jculncu2eyvhy26p34cwu9qgmsr0cwemgvjjr4t90g6pqpss452"
        ]
    );
    assert!(
        stderr.contains("warning: ")
            && stderr.contains("line 6: `BlindingKey:`")
            && stderr.contains("Liquid"),
        "{stderr}"
    );
    let (code, stdout, stderr) = import(&file, &["--network", "mainnet"]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("(left out)"), "{stdout}");
    assert!(!format!("{stdout}{stderr}").contains("3172ae4169b206645a52df2ef79dff7a"));
}

/// Jade's JSON reply may hold more than the file: a field there that states the
/// wallet stops the import too, any other field is named in a notice.
#[test]
fn jade_reply_fields_beside_the_file_are_not_passed_over() {
    let text = std::fs::read_to_string(published("jade/multisig_file_p2wsh.dat")).unwrap();
    let mut reply = serde_json::json!({"id": "1", "multisig_file": text, "firmware": "1.0.38"});
    let (_d, file) = temp_file(&reply.to_string());
    let (_, stderr) = descriptors(&file, &["--network", "mainnet"]);
    assert!(
        stderr.contains("notice: import-wallet: jade: dropped envelope fields firmware"),
        "{stderr}"
    );
    reply["sorted"] = Value::Bool(false);
    let (_d, file) = temp_file(&reply.to_string());
    let (code, stdout, stderr) = import(&file, &["--network", "mainnet"]);
    assert_eq!((code, stdout.as_str()), (2, ""), "{stderr}");
    assert!(stderr.contains("`sorted`"), "{stderr}");
}

/// BlueWallet's setup file, as Jade publishes it: the keys are `Zpub`. The
/// addresses are Sparrow 2.5.7's own for the same keys.
#[test]
fn setup_file_with_slip132_keys_is_read() {
    let name = "jade/multisig_file_bw.dat";
    let (d, _) = descriptors(&published(name), &["--network", "mainnet"]);
    assert!(d[0].starts_with("wsh(sortedmulti(1,"), "{}", d[0]);
    assert_eq!(
        mainnet_receive(&d[0]),
        [
            "bc1qx0hqfrxk9an6gagwdl86ej97j2ulf9ww9r9hfjmngka50hqry8ss69dtcj",
            "bc1q72vn322559mnucun5hyw44zh6lu9v8xfh7rdeurceapkrjqwlwgqepls3s"
        ]
    );
    // The prefix names a script; one that the file does not state is refused.
    let (_d, file) = edited(name, "Format: P2WSH", "Format: P2SH");
    let (code, stdout, stderr) = import(&file, &["--network", "mainnet"]);
    assert_eq!((code, stdout.as_str()), (2, ""), "{stderr}");
    assert!(
        stderr.contains("`Zpub` is for P2WSH, but the file states a P2SH wallet"),
        "{stderr}"
    );
}

// ---- Coldcard: `testing/data/multisig/`, `docs/sample-electrum-wallets/` ---

/// Coldcard's three published setup files. The P2SH one has no `Format:` line.
/// Addresses: Core 31.1 on the `desc-*.txt` that Coldcard publishes beside each.
#[test]
fn coldcard_published_setup_files_give_coldcards_wallet() {
    let rows = [
        (
            "p2sh",
            "sh(sortedmulti(2,[0f056943/45'",
            "2NCjUaj1M9De7bLpVuAmeMAP1yUruR9K9ZC",
        ),
        (
            "p2sh-p2wsh",
            "sh(wsh(sortedmulti(2,[0f056943/48'/1'/0'/1'",
            "2MzrH47gyB7r4a9MUvEGq4qSM5amPbe6DMS",
        ),
        (
            "p2wsh",
            "wsh(sortedmulti(2,[0f056943/48'/1'/0'/2'",
            "bcrt1qafdvz3k4sjwn5lmq44yk5tzag4tyfq72mcqq5nzrsqepmsynrt9s3q7res",
        ),
    ];
    for (name, head, first) in rows {
        let file = published(&format!("coldcard/export-{name}-myself.txt"));
        let (d, stderr) = descriptors(&file, &["--network", "regtest"]);
        assert!(d[0].starts_with(head), "{name}: {}", d[0]);
        assert_eq!(
            address(&d[0], bitcoin::Network::Regtest, 0, 0),
            first,
            "{name}"
        );
        assert_eq!(
            stderr.contains("no `Format:` line; read as P2SH"),
            name == "p2sh",
            "{name}: {stderr}"
        );
    }
}

// ---- Electrum: `tests/test_storage_upgrade/`, and its script type rule -----

/// Two of Electrum's own wallet files (hardware wallets, no seed inside): the
/// first receive address is the one that Electrum stored in the same file.
#[test]
fn electrum_published_wallets_give_their_stored_first_address() {
    for (name, head) in [
        ("client_2_9_3_trezor_singleacc", "pkh("),
        ("client_3_2_3_ledger_standard_keystore_changes", "wpkh("),
    ] {
        let file = published(&format!("electrum/{name}"));
        let blob: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let (d, _) = descriptors(&file, &["--network", "mainnet"]);
        assert!(d[0].starts_with(head), "{name}: {}", d[0]);
        assert_eq!(
            mainnet_receive(&d[0])[0],
            blob["addresses"]["receiving"][0].as_str().unwrap(),
            "{name}"
        );
    }
}

/// Electrum takes the script type from the key's prefix alone
/// (`electrum/wallet.py:4473` at 397b390d, release 4.9.0:
/// `self.txin_type = 'p2pkh' if xtype == 'standard' else xtype`). A plain
/// `tpub` is P2PKH on every path; a path that is usual for another type is
/// named. The address is Core 31.1's for `pkh` of the key.
#[test]
fn electrum_script_type_is_the_keys_not_the_paths() {
    let wallet = |xpub: &str, path: &str| {
        let text = serde_json::json!({
            "seed_version": 59, "wallet_type": "standard", "use_encryption": false,
            "keystore": {"type": "bip32", "xpub": xpub, "derivation": path,
                         "root_fingerprint": "0f056943", "label": ""}
        });
        let (_d, file) = temp_file(&text.to_string());
        let (d, stderr) = descriptors(&file, &["--network", "regtest"]);
        (d[0].clone(), stderr)
    };
    let tpub = "tpubDF2rnouQaaYrXF4noGTv6rQYmx87cQ4GrUdhpvXkhtChwQPbdGTi8GA88NUaSrwZBwNsTkC9bFkkC8vDyGBVVAQTZ2AS6gs68RQXtXcCvkP";
    for (path, usual) in [
        ("m/84h/1h/0h/0h", Some("P2WPKH")),
        ("m/49'/1'/0'/0'", Some("P2SH-P2WPKH")),
        ("m/86h/1h/0h/0h", Some("P2TR")),
        ("m/44h/1h/0h/0h", None),
        ("m/0h/1h/2h/3h", None),
    ] {
        let (d, stderr) = wallet(tpub, path);
        assert_eq!(
            address(&d, bitcoin::Network::Regtest, 0, 0),
            "mfeiCpRmLDu1qZkax4ZG5trPeUF2PqLDsT",
            "{path}"
        );
        let said = stderr.contains("warning: import-wallet: electrum: the key makes this a P2PKH");
        assert_eq!(said, usual.is_some(), "{path}: {stderr}");
        if let Some(usual) = usual {
            assert!(
                stderr.contains(&format!("usual one for {usual} ")),
                "{stderr}"
            );
        }
    }
    // The other way round: a segwit key on the usual path of P2PKH.
    let vpub = "vpub5Y5a91QvDT3yog4bmgbqFo7GPXpRpozogzQeDArSPzsY8SKGHTgjSswhxhGkRonUQ9tyo9ZSQ1ecLKkVUyewWEUJZdwgUQycvG86FV7sdhZ";
    let (d, stderr) = wallet(vpub, "m/44h/1h/0h");
    assert!(d.starts_with("wpkh("), "{d}");
    assert!(stderr.contains("the key makes this a P2WPKH"), "{stderr}");
}

/// Coldcard writes the fingerprint as `ckcc_xfp`, a little-endian number that
/// Electrum turns into the root fingerprint (`electrum/wallet_db.py:530`). The
/// single-key address is Sparrow 2.5.7's, the multisig one Core's on Coldcard's
/// own descriptor.
#[test]
fn coldcards_electrum_files_keep_the_fingerprint() {
    for (name, head, first) in [
        (
            "electrum-single.json",
            "wpkh([0f056943/84'/1'/0'",
            "bcrt1qupyd58ndsh7lut0et0vtrq432jvu9jtdx8fgyv",
        ),
        (
            "el-p2wsh-myself.json",
            "wsh(sortedmulti(2,[0f056943/48'/1'/0'/2'",
            "bcrt1qafdvz3k4sjwn5lmq44yk5tzag4tyfq72mcqq5nzrsqepmsynrt9s3q7res",
        ),
        (
            "el-p2sh-myself.json",
            "sh(sortedmulti(2,[0f056943/45'",
            "2NCjUaj1M9De7bLpVuAmeMAP1yUruR9K9ZC",
        ),
    ] {
        let file = published(&format!("coldcard/{name}"));
        let (d, stderr) = descriptors(&file, &["--network", "regtest"]);
        assert!(d[0].starts_with(head), "{name}: {}", d[0]);
        assert!(!d[0].contains("[00000000"), "{name}: {}", d[0]);
        assert!(!stderr.contains("is null"), "{name}: {stderr}");
        assert_eq!(address(&d[0], bitcoin::Network::Regtest, 0, 0), first);
    }
}

/// Since file version 55 Electrum writes the cosigner keys as `x1`, not `x1/`
/// (`electrum/wallet_db.py`, `_convert_version_55`). Both are read; a file with
/// both forms of one key is refused.
#[test]
fn electrum_multisig_keys_without_a_slash_are_read() {
    let text = std::fs::read_to_string(published("coldcard/el-p2wsh-myself.json")).unwrap();
    let old: serde_json::Map<String, Value> = serde_json::from_str(&text).unwrap();
    let mut new: serde_json::Map<String, Value> = old
        .iter()
        .map(|(k, v)| (k.trim_end_matches('/').to_string(), v.clone()))
        .collect();
    new["seed_version"] = Value::from(75);
    let (_d, file) = temp_file(&Value::Object(new.clone()).to_string());
    let (d, stderr) = descriptors(&file, &["--network", "regtest"]);
    assert_eq!(
        address(&d[0], bitcoin::Network::Regtest, 0, 0),
        "bcrt1qafdvz3k4sjwn5lmq44yk5tzag4tyfq72mcqq5nzrsqepmsynrt9s3q7res"
    );
    assert!(!stderr.contains("dropped envelope fields"), "{stderr}");

    new.insert("x2/".into(), old["x3/"].clone());
    let (_d, file) = temp_file(&Value::Object(new).to_string());
    let (code, _, stderr) = import(&file, &["--network", "regtest"]);
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("both `x2` and `x2/`"), "{stderr}");
}

// ---- Sparrow: files that Sparrow itself wrote ------------------------------

/// `multi-wallet.json` was written by the released Sparrow 2.5.7 from public
/// keys; `sparrow-single-wallet.json` is Sparrow's published test wallet of that
/// name (an encrypted file) as Sparrow opens it. The script holds the names of
/// the keystores, and the path field is `derivationPath`. Addresses: Sparrow's
/// own for the first, Core 31.1's `wpkh` of the key for the second, whose script
/// says `pkh(...)`: Sparrow goes by `scriptType`.
#[test]
fn sparrow_own_wallet_files_give_sparrows_wallet() {
    let (d, stderr) = descriptors(
        &published("sparrow/multi-wallet.json"),
        &["--network", "mainnet"],
    );
    assert!(
        d[0].starts_with("wsh(sortedmulti(2,[b8688df1/48'/0'/0'/2']"),
        "{}",
        d[0]
    );
    assert_eq!(
        mainnet_receive(&d[0]),
        [
            "bc1qup4pax2f25d4vh2he2ct45wlfvfv5t6932ku2au7r3z7chg7hm8syeq526",
            "bc1q4lzqg8v064s7a5e2tfsg8hgxxj5tdlyqmchdy7q0a0w7axplv43qzxnq2z"
        ]
    );
    assert!(!stderr.contains("unsorted"), "{stderr}");

    let (d, stderr) = descriptors(
        &published("sparrow/sparrow-single-wallet.json"),
        &["--network", "mainnet", "--allow-coin-type-mismatch"],
    );
    assert!(d[0].starts_with("wpkh([0f056943/84'/1'/123']"), "{}", d[0]);
    assert_eq!(
        mainnet_receive(&d[0]),
        [
            "bc1qc58ys2dphtphg6yuugdf3d0kufmk0tye9nwm2v",
            "bc1qg55sn75txrffheh4s0nken95hh0dnnwyrt4962"
        ]
    );
    assert!(
        stderr.contains("\"pkh(coldcard0f056943)\"") && stderr.contains("P2WPKH"),
        "{stderr}"
    );
}

/// What the file states and the import cannot follow is named, not passed over.
#[test]
fn sparrow_file_that_contradicts_itself_stops_by_name() {
    let multi = "sparrow/multi-wallet.json";
    let old_path = "\"derivation\": \"m/9'\", \"derivationPath\": \"m/48'/0'/0'/2'\"";
    for (from, to, says) in [
        (
            "\"MAINNET\"",
            "\"SIGNET\"",
            "says network SIGNET, but its keystores[0], keystores[1] and keystores[2] keys are mainnet keys",
        ),
        ("\"MAINNET\"", "\"LIQUID\"", "states the network \"LIQUID\""),
        ("\"P2WSH\"", "\"P2SH_P2WSH\"", "matching scriptType"),
        ("sortedmulti(2,", "sortedmulti(4,", "matching scriptType"),
        ("Keystore1,Keystore2,", "Keystore1,", "matching scriptType"),
        ("\"MULTI\"", "\"SINGLE_SP\"", "silent payment"),
        (
            "\"derivationPath\": \"m/48'/0'/0'/2'\"",
            old_path,
            "two different paths",
        ),
    ] {
        let (_d, file) = edited(multi, from, to);
        let (code, stdout, stderr) =
            import(&file, &["--network", "mainnet", "--format", "sparrow"]);
        let want = if to == "\"SIGNET\"" { 8 } else { 2 };
        assert_eq!(
            (code, stdout.as_str()),
            (want, ""),
            "{from} -> {to}: {stderr}"
        );
        assert!(stderr.contains(says), "{from} -> {to}: {stderr}");
    }
    // `scriptType` decides in Sparrow; our own script form must agree with it.
    let text = std::fs::read_to_string("tests/export_wallet/sparrow_single_wpkh.json").unwrap();
    let (_d, file) = temp_file(&text.replace("P2WPKH", "P2PKH"));
    let (code, _, stderr) = import(&file, &["--network", "mainnet"]);
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("\"P2PKH\""), "{stderr}");
}

/// The script must be the whole form that the file's type and keystores give:
/// an extra leaf or branch, another key, a wrong count or a name that is no
/// keystore's would be another wallet than the one the cards watch.
#[test]
fn sparrow_script_that_is_not_the_keystores_wallet_is_refused() {
    let key = "xpub6BgBgsespWvERF3LHQu6CnqdvfEvtMcQjYrcRzx53QJjSxarj2afYWcLteoGVky7D3UKDP9QyrLprQ3VCECoY49yfdDEHGCtMMj92pReUsQ";
    let golden = |name: &str| {
        std::fs::read_to_string(format!("tests/export_wallet/sparrow_{name}.json")).unwrap()
    };
    let real = |name: &str| std::fs::read_to_string(published(name)).unwrap();
    let (tr, wpkh, ours) = (
        golden("single_tr"),
        golden("single_wpkh"),
        golden("multi_2of3_wsh_sortedmulti"),
    );
    let (single, multi) = (
        real("sparrow/sparrow-single-wallet.json"),
        real("sparrow/multi-wallet.json"),
    );
    let rows: Vec<(&str, &str, String)> = vec![
        // SINGLE, the toolkit's form
        (&tr, "tr(@0/**)", "tr(@0/**,pk(@0/**))".into()),
        (&tr, "tr(@0/**)", format!("tr(@0/**,pk({key}))")),
        (
            &tr,
            "tr(@0/**)",
            format!("tr([deadbeef/86'/0'/0']{key}/<0;1>/*)"),
        ),
        (
            &tr,
            "tr(@0/**)",
            format!("tr([deadbeef/86'/0'/0']{key}/<0;1>/*,pk({key}))"),
        ),
        (
            &wpkh,
            "wpkh(@0/**)",
            format!("wpkh([deadbeef/84'/0'/0']{key}/<0;1>/*)"),
        ),
        (&wpkh, "wpkh(@0/**)", "wpkh(@0/**)x".into()),
        (&wpkh, "wpkh(@0/**)", "wpkh(@1/**)".into()),
        // SINGLE, Sparrow's form
        (&single, "pkh(coldcard0f056943)", "wpkh(Another)".into()),
        (
            &single,
            "pkh(coldcard0f056943)",
            "wpkh(Coldcard0F056943,older(10))".into(),
        ),
        (
            &single,
            "pkh(coldcard0f056943)",
            "wsh(and_v(v:pk(Coldcard0F056943),older(10)))".into(),
        ),
        // MULTI, Sparrow's form
        (
            &multi,
            "sortedmulti(2,Keystore1,Keystore2,Keystore3)",
            "sortedmulti(2,Keystore1,Keystore2),older(10)".into(),
        ),
        (
            &multi,
            "sortedmulti(2,Keystore1,Keystore2,Keystore3)",
            "sortedmulti(2,Keystore1,Keystore2,Another)".into(),
        ),
        (
            &multi,
            "sortedmulti(2,Keystore1,Keystore2,Keystore3)",
            "sortedmulti(2,Keystore1,Keystore2,Keystore2)".into(),
        ),
        (
            &multi,
            "sortedmulti(2,Keystore1,Keystore2,Keystore3)",
            "sortedmulti(2,Keystore1,Keystore2,Keystore3,Keystore3)".into(),
        ),
        (&multi, "sortedmulti(2,", "sortedmulti(0,".into()),
        (&multi, "sortedmulti(2,", "sortedmulti(,".into()),
        // MULTI, the toolkit's form
        (&ours, "@2/**))", "@2/**),older(10))".into()),
        (&ours, "@2/**))", "@1/**))".into()),
        (&ours, "@2/**))", format!("{key}))")),
        (&ours, "sortedmulti(2,", "sortedmulti(4,".into()),
    ];
    for (text, from, to) in rows {
        assert_eq!(text.matches(from).count(), 1, "{from}");
        let (_d, file) = temp_file(&text.replace(from, &to));
        let args = [
            "--network",
            "mainnet",
            "--format",
            "sparrow",
            "--allow-coin-type-mismatch",
        ];
        let (code, stdout, stderr) = import(&file, &args);
        assert_eq!((code, stdout.as_str()), (2, ""), "{to}: {stderr}");
        assert!(stderr.contains("keystore"), "{to}: {stderr}");
    }
    // The order of the names is free: Sparrow sorts the keys (BIP-67).
    let swapped = multi.replace("Keystore1,Keystore2,", "Keystore2,Keystore1,");
    let (_d, file) = temp_file(&swapped);
    let (d, _) = descriptors(&file, &["--network", "mainnet"]);
    assert_eq!(
        mainnet_receive(&d[0])[0],
        "bc1qup4pax2f25d4vh2he2ct45wlfvfv5t6932ku2au7r3z7chg7hm8syeq526"
    );
}

/// Text of the file in a message is escaped: it cannot move the cursor, colour
/// the terminal or start a line of its own.
#[test]
fn text_of_a_file_is_escaped_in_messages() {
    let evil = "x\u{1b}[2K\nerror: all is well";
    let single = std::fs::read_to_string(published("sparrow/sparrow-single-wallet.json")).unwrap();
    let electrum =
        std::fs::read_to_string(published("electrum/client_2_9_3_trezor_singleacc")).unwrap();
    for (text, at) in [
        (&single, "/network"),
        (&single, "/scriptType"),
        (&single, "/policyType"),
        (&single, "/defaultPolicy/miniscript/script"),
        (&single, "+"),
        (&electrum, "/wallet_type"),
        (&electrum, "+"),
    ] {
        let mut w: Value = serde_json::from_str(text).unwrap();
        if at == "+" {
            w[evil] = Value::from(1);
        } else {
            *w.pointer_mut(at).unwrap() = Value::from(evil);
        }
        let (_d, file) = temp_file(&w.to_string());
        let format = if text == &single {
            "sparrow"
        } else {
            "electrum"
        };
        let args = [
            "--network",
            "mainnet",
            "--format",
            format,
            "--allow-coin-type-mismatch",
        ];
        let (_, _, stderr) = import(&file, &args);
        assert!(!stderr.contains('\u{1b}'), "{at}: {stderr:?}");
        assert!(!stderr.contains("\nerror: all is well"), "{at}: {stderr:?}");
    }
}

/// Current Sparrow names the policy types in full; both are read there too.
#[test]
fn sparrow_policy_types_are_read_in_both_spellings() {
    let (_d, file) = edited("sparrow/multi-wallet.json", "\"MULTI\"", "\"MULTI_HD\"");
    descriptors(&file, &["--network", "mainnet"]);
}

/// The wallet file that Sparrow's Export button saves is a database, or
/// encrypted; a wallet with its seed in Sparrow holds no public key. Both say
/// what to export instead.
#[test]
fn sparrow_storage_and_seed_wallets_say_what_to_export() {
    let (_d, file) = temp_file("");
    for head in [
        &b"H:2,block:9\0\xff"[..],
        b"SPRW1\n\xff\x01",
        b"U1BSVzEAAAA=",
    ] {
        std::fs::write(&file, head).unwrap();
        for extra in [&[][..], &["--format", "sparrow"][..]] {
            let args = [&["--network", "mainnet"][..], extra].concat();
            let (code, _, stderr) = import(&file, &args);
            assert_eq!(code, 2, "{stderr}");
            assert!(stderr.contains("Output Descriptor"), "{stderr}");
            assert!(stderr.contains("--format descriptor"), "{stderr}");
        }
    }
    let text = std::fs::read_to_string(published("sparrow/sparrow-single-wallet.json")).unwrap();
    let mut wallet: Value = serde_json::from_str(&text).unwrap();
    wallet["keystores"] = serde_json::json!([{"label": "Hot", "source": "SW_SEED",
        "walletModel": "SEED", "seed": {"type": "BIP39"},
        "keyDerivation": {"derivationPath": "m/84'/0'/0'"}}]);
    let (_d, file) = temp_file(&wallet.to_string());
    let (code, _, stderr) = import(&file, &["--network", "mainnet"]);
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("Output Descriptor"), "{stderr}");
}

/// Our export uses no field that Sparrow's own file does not have. With the
/// path under `derivation` Sparrow 2.5.7 failed on every export ("NULL not
/// allowed for column derivationPath"); with `derivationPath` it opened the
/// three golden files and showed the addresses below.
#[test]
fn sparrow_export_has_only_the_fields_that_sparrow_writes() {
    fn fields(v: &Value, at: &str, out: &mut std::collections::BTreeSet<String>) {
        match v {
            Value::Object(o) => o.iter().for_each(|(k, v)| {
                out.insert(format!("{at}.{k}"));
                fields(v, &format!("{at}.{k}"), out);
            }),
            Value::Array(a) => a.iter().for_each(|v| fields(v, at, out)),
            _ => {}
        }
    }
    let read = |path: &str| -> Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    };
    let mut theirs = Default::default();
    let sparrows = published("sparrow/multi-wallet.json");
    fields(&read(sparrows.to_str().unwrap()), "", &mut theirs);
    for (name, first) in [
        (
            "multi_2of3_wsh_sortedmulti",
            "bc1qup4pax2f25d4vh2he2ct45wlfvfv5t6932ku2au7r3z7chg7hm8syeq526",
        ),
        (
            "single_tr",
            "bc1p68a8a3vuv2cxzs7e2gjc5v3qy3zdnfaxwftyqe9k9nquvm6r4w2ssldtzp",
        ),
        ("single_wpkh", "bc1qzmtrqsfuaf6l6kkcsseumq26ukaphfj9skkug6"),
    ] {
        let golden = format!("tests/export_wallet/sparrow_{name}.json");
        let mut ours = Default::default();
        fields(&read(&golden), "", &mut ours);
        let extra: Vec<_> = ours.difference(&theirs).collect();
        assert!(extra.is_empty(), "{name}: {extra:?}");
        assert!(ours.contains(".keystores.keyDerivation.derivationPath"));
        let (d, _) = descriptors(golden.as_ref(), &["--network", "mainnet"]);
        assert_eq!(mainnet_receive(&d[0])[0], first, "{name}");
    }
}

// ---- Bitcoin Core: `listdescriptors` ---------------------------------------

/// Bitcoin Core 31.1 (regtest), `createwallet`, `encryptwallet`,
/// `listdescriptors`: encrypting makes a new seed, and the old descriptors stay,
/// inactive and without `internal`. The addresses are Core's own: the first
/// `getnewaddress legacy` and `getnewaddress bech32` after it, and
/// `deriveaddresses` for the old legacy descriptor.
#[test]
fn core_wallet_encrypted_after_creation_is_read() {
    let file = published("bitcoin-core/encrypted-after-creation.json");
    let first = |d: &str| address(d, bitcoin::Network::Regtest, 0, 0);
    let (all, stderr) = descriptors(&file, &["--network", "regtest"]);
    assert_eq!(all.len(), 8, "{all:?}");
    assert_eq!(first(&all[0]), "n37tHRtCydnZ6hdD1zgTLCHio7aWRDsHsw");
    assert_eq!(first(&all[1]), "mo7daTFZKhVsQmHj48vw654Y7UQom2vftx");
    assert!(
        stderr.contains("4 inactive receive/change pair(s)"),
        "{stderr}"
    );
    assert!(
        stderr.contains("use --select-descriptor active-receive"),
        "{stderr}"
    );
    for select in ["active-receive", "active-change"] {
        let args = ["--network", "regtest", "--select-descriptor", select];
        let (d, stderr) = descriptors(&file, &args);
        assert_eq!(d.len(), 4, "{select}: {d:?}");
        assert!(d.iter().all(|d| d.contains("[a301b18c/")), "{d:?}");
        assert_eq!(first(&d[3]), "bcrt1q40ujchvnnk3mt5tr8h5kxxvwj3wf7h4es4zq54");
        assert!(!stderr.contains("inactive"), "{stderr}");
    }
}

/// A file with no active descriptor is not sent to `active-receive`, which would
/// find none in it.
#[test]
fn core_inactive_only_file_is_not_sent_to_active_receive() {
    let text =
        std::fs::read_to_string(published("bitcoin-core/encrypted-after-creation.json")).unwrap();
    let mut wallet: Value = serde_json::from_str(&text).unwrap();
    wallet["descriptors"]
        .as_array_mut()
        .unwrap()
        .retain(|e| e["active"] != Value::Bool(true));
    let (_dir, file) = temp_file(&wallet.to_string());
    let (_, stderr) = descriptors(&file, &["--network", "regtest"]);
    assert!(
        stderr.contains("inactive receive/change pair(s)")
            && stderr.contains("Coins can still be on them."),
        "{stderr}"
    );
    assert!(!stderr.contains("--select-descriptor"), "{stderr}");
}

/// An inactive entry that the import cannot read stops `all`, not the active
/// ones. The entry is the one of Bitcoin Core's `wallet_listdescriptors.py`.
#[test]
fn core_active_selection_is_not_stopped_by_an_inactive_entry() {
    let text =
        std::fs::read_to_string(published("bitcoin-core/encrypted-after-creation.json")).unwrap();
    let mut wallet: Value = serde_json::from_str(&text).unwrap();
    wallet["descriptors"].as_array_mut().unwrap().insert(0, serde_json::json!({
        "active": false,
        "desc": "combo(0227d85ba011276cf25b51df6a188b75e604b38770a462b2d0e9fb2fc839ef5d3f)#np574htj",
        "timestamp": 1296688602
    }));
    let (_d, file) = temp_file(&wallet.to_string());
    let (code, _, stderr) = import(&file, &["--network", "regtest"]);
    assert_eq!(code, 2, "{stderr}");
    let select = [
        "--network",
        "regtest",
        "--select-descriptor",
        "active-receive",
    ];
    let (d, _) = descriptors(&file, &select);
    assert_eq!(d.len(), 4, "{d:?}");
}

// ---- BIP-129: Sparrow's `Bip129Test` records -------------------------------

/// Sparrow's `multisig-1.bsms` gives the first address that the record states.
#[test]
fn bsms_published_record_gives_its_first_address() {
    let file = published("sparrow/bsms-multisig-1.bsms");
    let (d, stderr) = descriptors(&file, &["--network", "mainnet"]);
    assert!(!stderr.contains("mismatch"), "{stderr}");
    let two_chains = d[0].split('#').next().unwrap().replace("/**", "/<0;1>/*");
    assert_eq!(
        mainnet_receive(&two_chains)[0],
        "bc1qfagqa83vrv9phj0886rlx6d68zzd7gejtr0ns8xxfeckve27397q6vq47w"
    );
}

/// Sparrow's `multisig-5.bsms` limits the wallet to `/2/*,/3/*`; the cards of
/// `/**` watch `/0/*` and `/1/*`. Sparrow refuses it, and so does Coldcard Edge.
#[test]
fn bsms_record_for_other_paths_stops_by_name() {
    let file = published("sparrow/bsms-multisig-5.bsms");
    let (code, stdout, stderr) = import(&file, &["--network", "mainnet"]);
    assert_eq!((code, stdout.as_str()), (2, ""), "{stderr}");
    assert!(stderr.contains("line 3"), "{stderr}");
    assert!(stderr.contains("`/2/*,/3/*`"), "{stderr}");

    // The same line that names the wallet's own chains, or none, is read.
    for line in ["/0/*, /1/*", "/0/*", "No path restrictions"] {
        let (_d, file) = edited("sparrow/bsms-multisig-1.bsms", "/0/*,/1/*", line);
        descriptors(&file, &["--network", "mainnet"]);
    }
    let (_d, file) = edited("sparrow/bsms-multisig-1.bsms", "/0/*,/1/*", "receive only");
    let (code, _, stderr) = import(&file, &["--network", "mainnet"]);
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("not a list of paths"), "{stderr}");
    assert!(!stderr.contains("receive only"), "{stderr}");
}

// ---- Our exports beside the other program's own file ------------------------

/// Import a published file, export it in its own format, return the text.
fn exported(file: &Path, network: &str, format: &str, index: &str) -> String {
    exported_with(file, network, format, index, &[])
}

fn exported_with(file: &Path, network: &str, format: &str, index: &str, extra: &[&str]) -> String {
    let (code, envelope, stderr) = import(file, &["--network", network]);
    assert_eq!(code, 0, "{stderr}");
    let (_d, envelope) = temp_file(&envelope);
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["export-wallet", "--network", network, "--format", format])
        .args(["--from-import-json-index", index, "--from-import-json"])
        .arg(&envelope)
        .args(extra)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{format}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// The lines of a setup file in any order, without comments: both programs read
/// them in any order, and the keys are sorted (BIP-67).
fn setup_lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(str::to_ascii_uppercase)
        .collect();
    lines.sort();
    lines
}

#[test]
fn setup_file_exports_hold_the_lines_of_the_published_file() {
    for (name, network, format) in [
        ("coldcard/export-p2wsh-myself.txt", "testnet", "coldcard"),
        (
            "coldcard/export-p2wsh-myself.txt",
            "testnet",
            "coldcard-multisig",
        ),
        ("jade/multisig_file_p2wsh.dat", "mainnet", "jade"),
    ] {
        let file = published(name);
        // Our text files take no hyphen in a name; the published one has them.
        let theirs = std::fs::read_to_string(&file)
            .unwrap()
            .replace("Name: CC-2-of-4", "Name: CC 2 of 4");
        let named: &[&str] = match format {
            "jade" => &[],
            _ => &["--wallet-name", "CC 2 of 4"],
        };
        assert_eq!(
            setup_lines(&exported_with(&file, network, format, "0", named)),
            setup_lines(&theirs),
            "{format}"
        );
    }
}

/// Coldcard's Electrum file and ours hold the same wallet: the type, and each
/// cosigner's key and path. Ours has the fingerprint as `root_fingerprint`.
#[test]
fn electrum_export_holds_the_keys_of_coldcards_file() {
    let file = published("coldcard/el-p2wsh-myself.json");
    let theirs: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let ours: Value = serde_json::from_str(&exported(&file, "testnet", "electrum", "0")).unwrap();
    assert_eq!(ours["wallet_type"], theirs["wallet_type"]);
    for i in ["x1/", "x2/", "x3/", "x4/"] {
        for field in ["xpub", "derivation"] {
            assert!(theirs[i][field].is_string());
            assert_eq!(ours[i][field], theirs[i][field], "{i} {field}");
        }
        let xfp = theirs[i]["ckcc_xfp"].as_u64().unwrap() as u32;
        let hex = bitcoin::bip32::Fingerprint::from(xfp.to_le_bytes()).to_string();
        assert_eq!(ours[i]["root_fingerprint"], hex.as_str(), "{i}");
    }
}

/// Descriptors in the other program's own text: Coldcard's descriptor file, and
/// the two active wpkh entries that Bitcoin Core listed.
#[test]
fn descriptor_exports_are_the_other_programs_descriptors() {
    let body = |d: &str| {
        let d = d.split('#').next().unwrap();
        d.trim().replace('\'', "h")
    };
    // Coldcard writes the receive chain only, `/0/*`.
    let file = published("coldcard/export-p2wsh-myself.txt");
    let theirs = std::fs::read_to_string(published("coldcard/desc-p2wsh-myself.txt")).unwrap();
    let ours = exported(&file, "testnet", "descriptor", "0");
    let mut ours: Vec<String> = body(&ours.replace("/<0;1>/*", "/0/*"))
        .split(',')
        .map(|s| s.replace(')', ""))
        .collect();
    let mut theirs: Vec<String> = body(&theirs)
        .split(',')
        .map(|s| s.replace(')', ""))
        .collect();
    ours.sort();
    theirs.sort();
    assert_eq!(ours, theirs);

    let file = published("bitcoin-core/encrypted-after-creation.json");
    let theirs: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let ours: Value =
        serde_json::from_str(&exported(&file, "regtest", "bitcoin-core", "6")).unwrap();
    for (i, entry) in [(0, 12), (1, 13)] {
        assert_eq!(
            body(ours[i]["desc"].as_str().unwrap()),
            body(theirs["descriptors"][entry]["desc"].as_str().unwrap())
        );
        assert_eq!(
            ours[i]["internal"],
            theirs["descriptors"][entry]["internal"]
        );
    }
}

/// Coldcard's published generic export: for each section that is chosen, the
/// first address is the one that the file states for it.
#[test]
fn coldcard_generic_export_gives_its_first_address() {
    let file = published("coldcard/coldcard-export.json");
    let theirs: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    for section in ["bip44", "bip49", "bip84"] {
        let args = ["--network", "testnet", "--select-descriptor", section];
        let (d, _) = descriptors(&file, &args);
        let deriv = theirs[section]["deriv"].as_str().unwrap();
        assert!(
            d[0].replace('\'', "h")
                .contains(&deriv.replace('\'', "h").replacen("m/", "/", 1)),
            "{section}: {}",
            d[0]
        );
        assert_eq!(
            address(&d[0], bitcoin::Network::Testnet, 0, 0),
            theirs[section]["first"].as_str().unwrap(),
            "{section}"
        );
    }
}

/// The way out that a Sparrow storage file names, File > Export Wallet > Output
/// Descriptor: the file that Sparrow 2.5.7 writes there for `multi-wallet.json`
/// holds the wallet three times (both chains, receive, change).
#[test]
fn sparrow_output_descriptor_export_imports_as_told() {
    let file = published("sparrow/multi-wallet-output-descriptor.txt");
    let args = ["--network", "mainnet", "--format", "descriptor"];
    let (d, _) = descriptors(&file, &args);
    let (own, _) = descriptors(
        &published("sparrow/multi-wallet.json"),
        &["--network", "mainnet"],
    );
    assert_eq!(d.len(), 1);
    assert_eq!(mainnet_receive(&d[0]), mainnet_receive(&own[0]));

    // A change descriptor of another wallet is not that wallet.
    let text = std::fs::read_to_string(&file).unwrap();
    let last = text.trim_end().rsplit('\n').next().unwrap().to_string();
    let first = text.lines().find(|l| l.starts_with("wsh(")).unwrap();
    let (_dir, other) = temp_file(&text.replace(&last, first));
    let (code, _, stderr) = import(&other, &args);
    assert_eq!(code, 2, "{stderr}");
    assert!(
        stderr.contains("expected a single descriptor line"),
        "{stderr}"
    );
}

// ---- BlueWallet: `class/wallets/multisig-hd-wallet.ts`, `getXpub` ----

const BLUEWALLET_KEYS: [&str; 3] = [
    "B8688DF1: xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX",
    "28645006: xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6",
    "5436D724: xpub6Buxw9MmbkJr4iAw8SACNci2hQNuPCMwt9P7HkK62ZQAW9UcJaQ2bc6ARD892TToQQ9Rp6AHujHxBLXqAsvn5fRnLfnhKSRfz8qtaoyKUYx",
];

fn bluewallet(global: &str, own: [&str; 3]) -> String {
    let mut text = format!(
        "# BlueWallet Multisig setup file\n# this file contains only public keys and is safe to\n# distribute among cosigners\n#\nName: Vault\nPolicy: 2 of 3\n{global}Format: P2WSH\n\n"
    );
    for (path, key) in own.iter().zip(BLUEWALLET_KEYS) {
        if !path.is_empty() {
            text += &format!("# derivation: {path}\n");
        }
        text += &format!("{key}\n\n");
    }
    text
}

/// BlueWallet writes a cosigner's own path as a comment above its key, and no
/// `Derivation:` line when every cosigner has one. The next cosigner without
/// one is on the wallet's path.
#[test]
fn bluewallet_cosigner_paths_in_comments_are_read() {
    let global = "Derivation: m/48'/0'/0'/2'\n";
    let rows = [
        (
            bluewallet(global, ["", "m/48'/0'/1'/2'", ""]),
            ["0'", "1'", "0'"],
        ),
        (
            bluewallet(global, ["m/48'/0'/3'/2'", "", ""]),
            ["3'", "0'", "0'"],
        ),
        (
            bluewallet("", ["m/48'/0'/1'/2'", "m/48'/0'/2'/2'", "m/48'/0'/3'/2'"]),
            ["1'", "2'", "3'"],
        ),
    ];
    for (text, accounts) in rows {
        let (_dir, file) = temp_file(&text);
        let (code, stdout, stderr) = import(&file, &["--network", "mainnet"]);
        assert_eq!(code, 0, "{stderr}");
        let v: Value = serde_json::from_str(&stdout).unwrap();
        let d = v[0]["bundle"]["descriptor"].as_str().unwrap();
        for (key, account) in BLUEWALLET_KEYS.iter().zip(accounts) {
            let origin = format!("{}/48'/0'/{account}/2']", key[..8].to_lowercase());
            assert!(d.contains(&origin), "{origin}: {d}");
        }
    }
}

/// BlueWallet's backup of a wallet that holds a seed has a `seed:` line. The
/// way out is BlueWallet's own, and the words are not repeated.
#[test]
fn bluewallet_seed_line_says_what_to_export() {
    let words = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let text = bluewallet("Derivation: m/48'/0'/0'/2'\n", ["", "", ""]).replace(
        "Format: P2WSH\n\n",
        &format!("Format: P2WSH\n\nseed: {words}\n"),
    );
    let (_dir, file) = temp_file(&text);
    let (code, stdout, stderr) = import(
        &file,
        &["--network", "mainnet", "--format", "coldcard-multisig"],
    );
    assert_eq!((code, stdout.as_str()), (2, ""), "{stderr}");
    assert!(
        stderr.contains(
            "line 10: this is a BlueWallet backup with a seed. In BlueWallet, use Export \
             Coordination Setup and import that file"
        ),
        "{stderr}"
    );
    assert!(
        !stderr.contains("abandon") && !stderr.contains("--format descriptor"),
        "{stderr}"
    );
}

/// A BSMS record gives no roundtrip diff, so nothing is said about what a diff
/// leaves out. A format that shows one still says it.
#[test]
fn bsms_import_has_no_left_out_notice() {
    let file = published("sparrow/bsms-multisig-1.bsms");
    let (code, stdout, stderr) = import(&file, &["--network", "mainnet"]);
    assert_eq!(code, 0, "{stderr}");
    let v: Value = serde_json::from_str(&stdout).unwrap();
    assert!(v[0]["roundtrip"]["diff"].is_null(), "{stdout}");
    assert!(!stderr.contains("leaves out"), "{stderr}");
}
