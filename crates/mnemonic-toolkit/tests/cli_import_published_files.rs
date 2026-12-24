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
        .at_derivation_index(index)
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

/// `multisig_file_jade.dat` as Jade's RPC reply wraps it, and its cards: the
/// `md1` of `bundle --import-json` is the card of the unsorted descriptor.
#[test]
fn jade_reply_with_sorted_false_makes_cards_of_the_unsorted_wallet() {
    let text = std::fs::read_to_string(published("jade/multisig_file_specter.dat")).unwrap();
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
        "[e3ebcc79/48'/0'/0'/2']xpub6DKw8J3a2uow2TiJn64sQCg8BFhuaVUG3Uk12jhQb3M9gQZpjGHFyBVpyheKRHPnk1WjR4X3n59xfUbN7X1Qw5pDVy3z2pb14pAMqKjDQnF/<0;1>/*",
        "[8d688ea0/48'/0'/0'/2']xpub6Ch41kHXUBgLjAPHeSZCC1v8emQ2x2BhDcRHcxbhSmqTV8AmGYh8xQdLzM5uPpvScYAMjcMFHL983xvuqYWtW1athULQ2W9mV37ZKbkMjML/<0;1>/*",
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
        stderr.contains("line 7: `Sorted:` must be `True` or `False`, got `Maybe`"),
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

/// `multisig_file_jade.dat` carries a blinding key: a wallet for the Liquid
/// network. It stops by name; without that line it is the unsorted wallet.
#[test]
fn setup_file_with_blinding_key_stops_by_name() {
    let name = "jade/multisig_file_jade.dat";
    let (code, stdout, stderr) = import(&published(name), &["--network", "mainnet"]);
    assert_eq!((code, stdout.as_str()), (2, ""), "{stderr}");
    assert!(stderr.contains("line 6: `BlindingKey:`"), "{stderr}");
    assert!(stderr.contains("Liquid"), "{stderr}");
    assert!(
        !stderr.contains("3172ae4169b206645a52df2ef79dff7a"),
        "the key itself is not repeated: {stderr}"
    );

    let text = std::fs::read_to_string(published(name)).unwrap();
    let kept: Vec<&str> = text
        .lines()
        .filter(|l| !l.starts_with("BlindingKey"))
        .collect();
    let (_d, file) = temp_file(&(kept.join("\n") + "\n"));
    let (d, _) = descriptors(&file, &["--network", "mainnet"]);
    assert!(d[0].starts_with("wsh(multi(1,"), "{}", d[0]);
    assert_eq!(
        mainnet_receive(&d[0]),
        [
            "bc1q6wpepkuhndh2f4q5kzm0fd6k7853dr5m2qavkwzlqk92uzg5k25srpr0vn",
            "bc1qx3qtpq3jculncu2eyvhy26p34cwu9qgmsr0cwemgvjjr4t90g6pqpss452"
        ]
    );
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
    assert!(stderr.contains("`receive only`"), "{stderr}");
}
