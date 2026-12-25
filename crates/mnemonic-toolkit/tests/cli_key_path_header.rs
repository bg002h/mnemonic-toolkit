//! `tk-bundle-single-path-against-xpub-header`: a key's own header states its
//! depth and its last path step. `bundle` refuses a stated path the header
//! contradicts, on every road a key comes in by; `verify-bundle` fails a card
//! pair that states two paths for one key; `restore` does not call such a path
//! cross-checked.

use assert_cmd::Command;
use bip39::Mnemonic;
use bitcoin::bip32::{DerivationPath, Xpriv, Xpub};
use bitcoin::secp256k1::Secp256k1;
use std::str::FromStr;

const SEED_A: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const SEED_B: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";

/// The signet key of `phrase` at `path`, and the master fingerprint.
fn key(phrase: &str, path: &str) -> (Xpub, String) {
    let secp = Secp256k1::new();
    let seed = Mnemonic::parse(phrase).unwrap().to_seed("");
    let master = Xpriv::new_master(bitcoin::NetworkKind::Test, &seed).unwrap();
    let child = master
        .derive_priv(&secp, &DerivationPath::from_str(path).unwrap())
        .unwrap();
    (
        Xpub::from_priv(&secp, &child),
        master.fingerprint(&secp).to_string(),
    )
}

/// Exit code, stdout, stderr.
fn run(args: &[String]) -> (i32, String, String) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .arg("--allow-argv-secret")
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

fn strs(args: &[&str]) -> Vec<String> {
    args.iter().map(|s| s.to_string()).collect()
}

fn slot(i: usize, xpub: &Xpub, fp: &str, path: &str) -> Vec<String> {
    vec![
        "--slot".into(),
        format!("@{i}.xpub={xpub}"),
        "--slot".into(),
        format!("@{i}.fingerprint={fp}"),
        "--slot".into(),
        format!("@{i}.path={path}"),
    ]
}

/// No card came out, and the refusal names the key, the path given and what
/// the key says.
fn assert_refused(got: (i32, String, String), key: &str, path: &str, child: &str) {
    let (code, stdout, stderr) = got;
    assert_eq!(code, 2, "stdout: {stdout}\nstderr: {stderr}");
    assert!(
        !stdout.contains("md1") && !stdout.contains("mk1"),
        "{stdout}"
    );
    for want in [key, path, child, "Nothing was made"] {
        assert!(stderr.contains(want), "no {want:?} in: {stderr}");
    }
}

#[test]
fn bundle_scheme_refuses_a_path_the_key_contradicts() {
    let (xpub, fp) = key(SEED_A, "m/84'/1'/0'");
    for (path, form) in [
        ("m/84'/1'/5'", "policy"),
        ("m/84'/1'/5'", "template"),
        ("m/84'/1'", "policy"),
        ("m/84'/1'/0'/0'", "policy"),
    ] {
        let mut args = strs(&[
            "bundle",
            "--network",
            "signet",
            "--scheme",
            "bip84",
            "--md1-form",
            form,
        ]);
        args.extend(slot(0, &xpub, &fp, path));
        assert_refused(run(&args), "@0", path, "depth 3, child number 0'");
    }
}

#[test]
fn bundle_multisig_refuses_the_one_wrong_seat_by_name() {
    let (a, fa) = key(SEED_A, "m/48'/1'/0'/2'");
    let (b, fb) = key(SEED_B, "m/48'/1'/0'/2'");
    let mut args = strs(&[
        "bundle",
        "--network",
        "signet",
        "--scheme",
        "wsh-sortedmulti",
        "--threshold",
        "2",
    ]);
    args.extend(slot(0, &a, &fa, "m/48'/1'/0'/2'"));
    args.extend(slot(1, &b, &fb, "m/48'/1'/0'/1'"));
    assert_refused(
        run(&args),
        "@1",
        "m/48'/1'/0'/1'",
        "depth 4, child number 2'",
    );
}

#[test]
fn bundle_descriptor_refuses_a_path_the_key_contradicts() {
    let (xpub, fp) = key(SEED_A, "m/84'/1'/0'");
    let base = strs(&["bundle", "--network", "signet"]);
    // The path written beside the placeholder.
    let mut inline = base.clone();
    inline.extend([
        "--descriptor".to_string(),
        format!("wpkh([{fp}/84'/1'/5']@0/<0;1>/*)"),
        "--slot".into(),
        format!("@0.xpub={xpub}"),
    ]);
    assert_refused(
        run(&inline),
        "@0",
        "m/84'/1'/5'",
        "depth 3, child number 0'",
    );
    // The path given with the slot.
    let mut typed = base.clone();
    typed.extend(["--descriptor".to_string(), "wpkh(@0/<0;1>/*)".into()]);
    typed.extend(slot(0, &xpub, &fp, "m/84'/1'/5'"));
    assert_refused(run(&typed), "@0", "m/84'/1'/5'", "depth 3, child number 0'");
    // The key written out in the descriptor.
    let mut concrete = base;
    concrete.extend([
        "--descriptor".to_string(),
        format!("wpkh([{fp}/84'/1'/5']{xpub}/<0;1>/*)"),
    ]);
    assert_refused(
        run(&concrete),
        "@0",
        "m/84'/1'/5'",
        "depth 3, child number 0'",
    );
}

#[test]
fn bundle_import_json_refuses_a_path_the_key_contradicts() {
    let (xpub, fp) = key(SEED_A, "m/84'/1'/0'");
    // A path one step short, so that the envelope's own key card (which follows
    // the key's header) and its stated path differ.
    let body = format!("wpkh([{fp}/84'/1']{xpub}/<0;1>/*)");
    let desc = miniscript::Descriptor::<miniscript::DescriptorPublicKey>::from_str(&body)
        .unwrap()
        .to_string();
    let dir = tempfile::tempdir().unwrap();
    let blob = dir.path().join("wallet.json");
    std::fs::write(
        &blob,
        serde_json::json!({"label": "w", "blockheight": 0, "descriptor": desc,
            "devices": [{"type": "other", "label": "w"}]})
        .to_string(),
    )
    .unwrap();
    let (code, envelope, stderr) = run(&strs(&[
        "import-wallet",
        "--network",
        "signet",
        "--format",
        "specter",
        "--blob",
        blob.to_str().unwrap(),
        "--json",
    ]));
    assert_eq!(code, 0, "{stderr}");
    // The import, which reads another program's file, says it.
    let warning = stderr
        .lines()
        .find(|l| l.starts_with("warning: import-wallet: key @0"))
        .unwrap_or_else(|| panic!("no warning: {stderr}"));
    assert!(
        warning.contains("m/84'/1'") && warning.contains("depth 3, child number 0'"),
        "{warning}"
    );
    let file = dir.path().join("envelope.json");
    std::fs::write(&file, envelope).unwrap();
    let file = file.to_str().unwrap();
    let args = strs(&["bundle", "--network", "signet", "--import-json", file]);
    assert_refused(run(&args), "@0", "m/84'/1'", "depth 3, child number 0'");
}

/// Warned, not refused (Brian 2026-11-29, `design/FIX_tk_export_1130.md`): a
/// path of the right length whose last step is wrong had no word.
#[test]
fn export_wallet_warns_of_a_last_step_the_key_contradicts() {
    let (xpub, fp) = key(SEED_A, "m/84'/1'/0'");
    let base = strs(&[
        "export-wallet",
        "--network",
        "signet",
        "--format",
        "descriptor",
    ]);
    let mut typed = base.clone();
    typed.extend(strs(&["--scheme", "bip84"]));
    typed.extend(slot(0, &xpub, &fp, "m/84'/1'/5'"));
    let mut written = base.clone();
    written.extend([
        "--descriptor".to_string(),
        format!("wpkh([{fp}/84'/1'/5']{xpub}/<0;1>/*)"),
    ]);
    let wrong = "whose last step is not its xpub's own (0')";
    for (args, remedy) in [
        (typed, "--slot @0.path=m/..."),
        (written, "in the descriptor"),
    ] {
        let (code, _, stderr) = run(&args);
        assert_eq!(code, 0, "{stderr}");
        let line = stderr
            .lines()
            .find(|l| l.starts_with(&format!("warning: key [{fp}/84'/1'/5']")))
            .unwrap_or_else(|| panic!("no warning: {stderr}"));
        assert!(line.contains(wrong) && line.contains(remedy), "{line}");
    }
    let mut good = base;
    good.extend([
        "--descriptor".to_string(),
        format!("wpkh([{fp}/84'/1'/0']{xpub}/<0;1>/*)"),
    ]);
    let (code, _, stderr) = run(&good);
    assert_eq!(code, 0, "{stderr}");
    assert!(!stderr.contains(wrong), "{stderr}");
}

/// `key` with the SLIP-0132 version bytes of `prefix` (testnet).
fn with_prefix(key: &Xpub, prefix: &str) -> String {
    let version: [u8; 4] = match prefix {
        "upub" => [0x04, 0x4a, 0x52, 0x62],
        "Upub" => [0x02, 0x42, 0x89, 0xef],
        "vpub" => [0x04, 0x5f, 0x1c, 0xf6],
        "Vpub" => [0x02, 0x57, 0x54, 0x83],
        _ => return key.to_string(),
    };
    let mut raw = key.encode();
    raw[..4].copy_from_slice(&version);
    let text = bitcoin::base58::encode_check(&raw);
    assert!(text.starts_with(prefix), "{text}");
    text
}

/// Every testnet prefix under every scheme: made only where both name one
/// script. A plain `tpub` names none.
#[test]
fn a_key_of_another_script_type_is_refused_under_every_scheme() {
    let schemes = [
        ("bip44", "m/44'/1'/0'", ""),
        ("bip49", "m/49'/1'/0'", "upub"),
        ("bip84", "m/84'/1'/0'", "vpub"),
        ("bip86", "m/86'/1'/0'", ""),
        ("wsh-multi", "m/48'/1'/0'/2'", "Vpub"),
        ("wsh-sortedmulti", "m/48'/1'/0'/2'", "Vpub"),
        ("sh-wsh-multi", "m/48'/1'/0'/1'", "Upub"),
        ("sh-wsh-sortedmulti", "m/48'/1'/0'/1'", "Upub"),
        ("tr-multi-a", "m/48'/1'/0'/3'", ""),
        ("tr-sortedmulti-a", "m/48'/1'/0'/3'", ""),
    ];
    for (scheme, path, own) in schemes {
        let seeds: &[&str] = if scheme.starts_with("bip") {
            &[SEED_A]
        } else {
            &[SEED_A, SEED_B]
        };
        for prefix in ["tpub", "upub", "Upub", "vpub", "Vpub"] {
            for verb in ["bundle", "export-wallet"] {
                let mut args = strs(&[verb, "--network", "signet", "--scheme", scheme]);
                if seeds.len() > 1 {
                    args.extend(strs(&["--threshold", "2"]));
                }
                if verb == "export-wallet" {
                    args.extend(strs(&["--format", "descriptor"]));
                    if scheme.starts_with("tr-") {
                        args.extend(strs(&["--taproot-internal-key", "nums"]));
                    }
                }
                for (i, seed) in seeds.iter().enumerate() {
                    let (xpub, fp) = key(seed, path);
                    let mut one = slot(i, &xpub, &fp, path);
                    one[1] = format!("@{i}.xpub={}", with_prefix(&xpub, prefix));
                    args.extend(one);
                }
                let (code, stdout, stderr) = run(&args);
                let case = format!("{verb} {scheme} {prefix}");
                if prefix == "tpub" || prefix == own {
                    assert_eq!(code, 0, "{case}: {stderr}");
                    continue;
                }
                assert_eq!(code, 2, "{case}: {stdout}\n{stderr}");
                assert_eq!(stdout, "", "{case}");
                assert!(
                    stderr.contains(&format!("key @0 is a {prefix}: its prefix says")),
                    "{case}: {stderr}"
                );
            }
        }
    }
}

/// The hunt's own case: a BIP-49 key under `--scheme bip84` with no path typed.
/// The refusal's last remedy runs as printed.
#[test]
fn a_ypub_under_bip84_is_refused_and_the_printed_command_gives_the_plain_key() {
    let (xpub, fp) = key(SEED_A, "m/49'/1'/0'");
    let upub = with_prefix(&xpub, "upub");
    for verb in ["bundle", "export-wallet"] {
        let mut args = strs(&[verb, "--network", "signet", "--scheme", "bip84"]);
        if verb == "export-wallet" {
            args.extend(strs(&["--format", "descriptor"]));
        }
        args.extend(strs(&["--slot", &format!("@0.xpub={upub}")]));
        args.extend(strs(&["--slot", &format!("@0.fingerprint={fp}")]));
        let (code, stdout, stderr) = run(&args);
        assert_eq!(code, 2, "{verb}: {stdout}\n{stderr}");
        assert_eq!(stdout, "", "{verb}");
        assert!(stderr.contains("sh(wpkh)") && stderr.contains("BIP-49"));
        let (_, printed) = stderr.split_once("mnemonic convert ").unwrap();
        let printed = printed.lines().next().unwrap().replace("<KEY>", &upub);
        let mut convert = vec!["convert".to_string()];
        convert.extend(printed.split_whitespace().map(String::from));
        let (code, stdout, stderr) = run(&convert);
        assert_eq!(code, 0, "{stderr}");
        assert!(stdout.contains(&xpub.to_string()), "{stdout}");
    }
}

#[test]
fn a_key_of_another_script_type_is_refused_in_a_descriptor() {
    let (xpub, fp) = key(SEED_A, "m/49'/1'/0'");
    let upub = with_prefix(&xpub, "upub");
    let origin = format!("[{fp}/49'/1'/0']");
    for verb in ["bundle", "verify-bundle"] {
        let mut base = strs(&[verb, "--network", "signet"]);
        if verb == "verify-bundle" {
            base.extend(strs(&["--mk1", "mk1x", "--md1", "md1x"]));
        }
        let mut written = base.clone();
        written.extend(strs(&[
            "--descriptor",
            &format!("wpkh({origin}{upub}/<0;1>/*)"),
        ]));
        let mut slotted = base;
        slotted.extend(strs(&[
            "--descriptor",
            &format!("wpkh({origin}@0/<0;1>/*)"),
            "--slot",
            &format!("@0.xpub={upub}"),
        ]));
        for args in [written, slotted] {
            let (code, stdout, stderr) = run(&args);
            assert_eq!(code, 2, "{verb}: {stdout}\n{stderr}");
            assert!(
                stderr.contains("key @0 is a upub: its prefix says"),
                "{verb}: {stderr}"
            );
        }
    }
    // The prefix fits the script here, and the path is another script's.
    let vpub = with_prefix(&xpub, "vpub");
    let args = strs(&[
        "bundle",
        "--network",
        "signet",
        "--descriptor",
        &format!("wpkh({origin}{vpub}/<0;1>/*)"),
    ]);
    let (code, _, stderr) = run(&args);
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("m/49'/1'/0'"), "{stderr}");
}

#[test]
fn bundle_takes_a_path_the_key_agrees_with() {
    let (xpub, fp) = key(SEED_A, "m/84'/1'/5'");
    let mut args = strs(&["bundle", "--network", "signet", "--scheme", "bip84"]);
    args.extend(slot(0, &xpub, &fp, "m/84'/1'/5'"));
    let (code, stdout, stderr) = run(&args);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("md1") && stdout.contains("mk1"), "{stdout}");
}

/// The cards an earlier release made from a contradicted path: the `md1` of
/// `stated` paths, and key cards at the keys' own paths, bound to that `md1`.
fn old_cards(descriptor_args: &[String], stated: &[&str]) -> (Vec<String>, Vec<Vec<String>>) {
    let mut args = descriptor_args.to_vec();
    args.push("--json".into());
    let (code, stdout, stderr) = run(&args);
    assert_eq!(code, 0, "{stderr}");
    let good: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let list = |v: &serde_json::Value| -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().to_string())
            .collect()
    };
    let md1 = list(&good["md1"]);
    let refs: Vec<&str> = md1.iter().map(String::as_str).collect();
    let mut d = md_codec::chunk::reassemble(&refs).unwrap();
    let path = |p: &str| md_codec::origin_path::OriginPath {
        components: DerivationPath::from_str(p)
            .unwrap()
            .into_iter()
            .map(|c| match *c {
                bitcoin::bip32::ChildNumber::Hardened { index } => {
                    md_codec::origin_path::PathComponent {
                        hardened: true,
                        value: index,
                    }
                }
                bitcoin::bip32::ChildNumber::Normal { index } => {
                    md_codec::origin_path::PathComponent {
                        hardened: false,
                        value: index,
                    }
                }
            })
            .collect(),
    };
    d.path_decl.paths = if stated.len() == 1 {
        md_codec::origin_path::PathDeclPaths::Shared(path(stated[0]))
    } else {
        md_codec::origin_path::PathDeclPaths::Divergent(stated.iter().map(|p| path(p)).collect())
    };
    let id = md_codec::compute_wallet_policy_id(&d).unwrap();
    let mut stub = [0u8; 4];
    stub.copy_from_slice(&id.as_bytes()[..4]);
    let groups: Vec<Vec<String>> = if stated.len() == 1 {
        vec![list(&good["mk1"])]
    } else {
        good["mk1"].as_array().unwrap().iter().map(list).collect()
    };
    let mk1 = groups
        .iter()
        .enumerate()
        .map(|(i, chunks)| {
            let refs: Vec<&str> = chunks.iter().map(String::as_str).collect();
            let card = mk_codec::decode(&refs).unwrap();
            let card = mk_codec::KeyCard::new(
                vec![stub; stated.len()],
                card.origin_fingerprint,
                card.origin_path.clone(),
                card.xpub,
            );
            let csi = (u32::from_be_bytes([0, stub[0], stub[1], stub[2]]) >> 4) ^ i as u32;
            mk_codec::encode_with_chunk_set_id(&card, csi).unwrap()
        })
        .collect();
    (md_codec::chunk::split(&d).unwrap(), mk1)
}

fn flag_all(flag: &str, values: &[String]) -> Vec<String> {
    values
        .iter()
        .flat_map(|v| [flag.to_string(), v.clone()])
        .collect()
}

fn single_pair() -> (Vec<String>, Vec<String>, Xpub, String) {
    let (xpub, fp) = key(SEED_A, "m/84'/1'/0'");
    let mut args = strs(&["bundle", "--network", "signet", "--scheme", "bip84"]);
    args.extend(slot(0, &xpub, &fp, "m/84'/1'/0'"));
    let (md1, mk1) = old_cards(&args, &["m/84'/1'/5'"]);
    (md1, mk1.concat(), xpub, fp)
}

/// The wallet cards, the key cards by slot, the keys with their fingerprints.
type MultiPair = (Vec<String>, Vec<Vec<String>>, [(Xpub, String); 2]);

fn multi_pair() -> MultiPair {
    let p = "m/48'/1'/0'/2'";
    let (a, b) = (key(SEED_A, p), key(SEED_B, p));
    let mut args = strs(&[
        "bundle",
        "--network",
        "signet",
        "--scheme",
        "wsh-sortedmulti",
        "--threshold",
        "2",
    ]);
    args.extend(slot(0, &a.0, &a.1, p));
    args.extend(slot(1, &b.0, &b.1, p));
    let (md1, mk1) = old_cards(&args, &[p, "m/48'/1'/7'/1'"]);
    (md1, mk1, [a, b])
}

#[test]
fn verify_bundle_fails_a_pair_that_states_two_paths_for_one_key() {
    let (md1, mk1, xpub, fp) = single_pair();
    let mut args = strs(&["verify-bundle", "--network", "signet", "--scheme", "bip84"]);
    args.extend(slot(0, &xpub, &fp, "m/84'/1'/5'"));
    args.extend(flag_all("--mk1", &mk1));
    args.extend(flag_all("--md1", &md1));
    let (code, stdout, stderr) = run(&args);
    assert_eq!(code, 1, "{stdout}\n{stderr}");
    assert!(stdout.contains("result: mismatch"), "{stdout}");
    let row = stdout
        .lines()
        .find(|l| l.starts_with("mk1_path_match: fail"))
        .unwrap_or_else(|| panic!("no failed path row: {stdout}"));
    assert!(
        row.contains("m/84'/1'/0'") && row.contains("m/84'/1'/5'"),
        "{row}"
    );
}

#[test]
fn verify_bundle_multisig_fails_the_seat_with_two_paths() {
    let (md1, mk1, [a, b]) = multi_pair();
    let mut args = strs(&[
        "verify-bundle",
        "--network",
        "signet",
        "--scheme",
        "wsh-sortedmulti",
        "--threshold",
        "2",
    ]);
    args.extend(slot(0, &a.0, &a.1, "m/48'/1'/0'/2'"));
    args.extend(slot(1, &b.0, &b.1, "m/48'/1'/7'/1'"));
    args.extend(flag_all("--mk1", &mk1.concat()));
    args.extend(flag_all("--md1", &md1));
    let (code, stdout, stderr) = run(&args);
    assert_eq!(code, 1, "{stdout}\n{stderr}");
    assert!(stdout.contains("mk1_path_match[0]: ok"), "{stdout}");
    assert!(stdout.contains("mk1_path_match[1]: fail"), "{stdout}");
    assert!(stdout.contains("m/48'/1'/7'/1'"), "{stdout}");
}

#[test]
fn restore_does_not_call_a_contradicted_path_cross_checked() {
    let (md1, mk1, xpub, _) = single_pair();
    let mk1_specs: Vec<String> = mk1.iter().map(|c| format!("@0={c}")).collect();
    for cosigner in [mk1_specs, vec![format!("@0={xpub}")]] {
        let mut args = strs(&["restore", "--network", "signet"]);
        args.extend(flag_all("--md1", &md1));
        args.extend(flag_all("--cosigner", &cosigner));
        let (code, stdout, stderr) = run(&args);
        assert_eq!(code, 1, "{stdout}\n{stderr}");
        assert!(!stdout.contains("cross-checked"), "{stdout}");
        assert!(
            stderr.contains("@0") && stderr.contains("m/84'/1'/5'"),
            "{stderr}"
        );
        assert!(stderr.contains("0'"), "{stderr}");

        // Shown on request, and still not called checked.
        args.push("--allow-mismatch".into());
        let (code, stdout, stderr) = run(&args);
        assert_eq!(code, 0, "{stdout}\n{stderr}");
        assert!(stdout.contains("not independently verified"), "{stdout}");
        assert!(!stdout.contains("cross-checked"), "{stdout}");
        assert!(stderr.contains("MISMATCH (overridden)"), "{stderr}");
        assert!(stderr.contains("path"), "{stderr}");
    }
}

#[test]
fn restore_multisig_names_the_seat_with_two_paths() {
    let (md1, mk1, _) = multi_pair();
    let mut args = strs(&["restore", "--network", "signet"]);
    args.extend(flag_all("--md1", &md1));
    for (i, card) in mk1.iter().enumerate() {
        let specs: Vec<String> = card.iter().map(|c| format!("@{i}={c}")).collect();
        args.extend(flag_all("--cosigner", &specs));
    }
    let (code, stdout, stderr) = run(&args);
    assert_eq!(code, 1, "{stdout}\n{stderr}");
    assert!(
        stderr.contains("@1") && stderr.contains("m/48'/1'/0'/2'"),
        "{stderr}"
    );
    assert!(stderr.contains("m/48'/1'/7'/1'"), "{stderr}");
}

/// `mr` writes a key that no seed or plate gave with depth 0 and no parent:
/// that header states no path, so it cannot call the md1's path wrong.
#[test]
fn restore_takes_the_key_as_mr_writes_it_without_its_place() {
    let p = "m/84'/1'/0'";
    let (xpub, fp) = key(SEED_A, p);
    let mut args = strs(&[
        "bundle",
        "--network",
        "signet",
        "--scheme",
        "bip84",
        "--json",
    ]);
    args.extend(slot(0, &xpub, &fp, p));
    let (code, stdout, stderr) = run(&args);
    assert_eq!(code, 0, "{stderr}");
    let cards: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let md1: Vec<String> = cards["md1"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_string())
        .collect();
    let bare = Xpub {
        depth: 0,
        parent_fingerprint: Default::default(),
        child_number: 0.into(),
        ..xpub
    };
    let mut args = strs(&["restore", "--network", "signet"]);
    args.extend(flag_all("--md1", &md1));
    args.extend(flag_all("--cosigner", &[format!("@0={bare}")]));
    let (code, stdout, stderr) = run(&args);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert!(!stderr.contains("MISMATCH"), "{stderr}");
    assert!(
        stderr.contains("states no path") && stderr.contains("m/84'/1'/0' was not checked"),
        "{stderr}"
    );
    // The seat's own note says it too, in the text and in the JSON, and
    // nothing calls the seat plainly cross-checked.
    let word = "key matches the card; its header states no path, so the path is the card's word";
    assert!(
        stdout.contains(word) && !stdout.contains("cross-checked"),
        "{stdout}"
    );
    args.push("--json".into());
    let (code, stdout, stderr) = run(&args);
    assert_eq!(code, 0, "{stderr}");
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["wallets"][0]["cosigner_keys"][0]["note"], word);
    assert_eq!(report["verification"]["status"], "verified");
}

/// The same header beside a card whose origin fingerprint is the key's OWN:
/// that is a master key at an account path, and one of the two is wrong.
#[test]
fn restore_refuses_a_master_key_at_an_account_path() {
    let (xpub, _) = key(SEED_A, "m/84'/1'/0'");
    let own = xpub.fingerprint().to_string();
    let bare = Xpub {
        depth: 0,
        parent_fingerprint: Default::default(),
        child_number: 0.into(),
        ..xpub
    };
    // Cards of this key with its own fingerprint as the origin's.
    let md1: Vec<String> = include_str!("fixtures/own_fingerprint_origin_0.113.1.txt")
        .lines()
        .filter(|l| l.starts_with("md1"))
        .map(String::from)
        .collect();
    let mut args = strs(&["restore", "--network", "signet"]);
    args.extend(flag_all("--md1", &md1));
    args.extend(flag_all("--cosigner", &[format!("@0={bare}")]));
    let (code, stdout, stderr) = run(&args);
    assert_eq!((code, stdout.as_str()), (1, ""), "{stderr}");
    for want in [
        "MISMATCH",
        "m/84'/1'/0'",
        &format!("is a master key ({own} is its own fingerprint), whose path is m"),
    ] {
        assert!(stderr.contains(want), "no {want:?} in: {stderr}");
    }
    assert!(!stderr.contains("was not checked"), "{stderr}");
}

/// A master key (depth 0, its own fingerprint) under a BIP-48 origin: no
/// stated path is a master key's, so `bundle` makes nothing.
#[test]
fn bundle_refuses_a_depth0_key_under_a_48h_origin() {
    let xpub = "xpub661MyMwAqRbcEZVB4dScxMAdx6d4nFc9nvyvH3v4gJL378CSRZiYmhRoP7mBy6gSPSCYk6SzXPTf3ND1cZAceL7SfJ1Z3GC8vBgp2epUt13";
    let desc = format!("wpkh([41d63b50/48h/0h/0h/2h]{xpub}/<0;1>/*)");
    let (code, stdout, stderr) = run(&strs(&[
        "bundle",
        "--network",
        "mainnet",
        "--descriptor",
        &desc,
    ]));
    assert_eq!((code, stdout.as_str()), (2, ""), "{stderr}");
    for want in [
        "key @0",
        "depth 0, child number 0",
        "it is a master key, whose path is m",
    ] {
        assert!(stderr.contains(want), "no {want:?} in: {stderr}");
    }
}
