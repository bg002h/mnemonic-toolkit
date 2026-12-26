//! `import-wallet --json`, then `export-wallet --from-import-json`: what a
//! Bitcoin Core file says of a descriptor (active or not, receive or change,
//! the range it watches) stays, or a line says what the new file cannot hold.
//! A descriptor without `*` gives each address once.

use serde_json::{json, Value};

/// Phrase `abandon ... about` at m/84'/1'/0'.
const KEY: &str = "[73c5da0a/84'/1'/0']tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M";

fn checked(body: &str) -> String {
    let mut engine = miniscript::descriptor::checksum::Engine::new();
    engine.input(body).unwrap();
    format!("{body}#{}", engine.checksum())
}

fn run(args: &[&str], stdin: &str) -> (String, String) {
    let out = assert_cmd::Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .write_stdin(stdin)
        .output()
        .unwrap();
    let text = |b: &[u8]| String::from_utf8(b.to_vec()).unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    (text(&out.stdout), text(&out.stderr))
}

/// A `listdescriptors` file with the pair (active, active, range end).
fn core_file(receive_active: bool, change_active: bool, last: u32) -> String {
    let entry = |step: u32, active: bool| {
        json!({"desc": checked(&format!("wpkh({KEY}/{step}/*)")), "timestamp": 1_700_000_000,
               "active": active, "internal": step == 1, "range": [0, last], "next": 0, "next_index": 0})
    };
    json!({"wallet_name": "old", "descriptors": [entry(0, receive_active), entry(1, change_active)]})
        .to_string()
}

fn import(file: &str, more: &[&str]) -> (String, String) {
    let base = [
        "import-wallet",
        "--blob",
        "-",
        "--format",
        "bitcoin-core",
        "--network",
        "signet",
        "--json",
    ];
    run(&[&base[..], more].concat(), file)
}

fn export(envelope: &str, more: &[&str]) -> (String, String) {
    let base = [
        "export-wallet",
        "--from-import-json",
        "-",
        "--network",
        "signet",
    ];
    run(&[&base[..], more].concat(), envelope)
}

fn entries(out: &str) -> Vec<Value> {
    serde_json::from_str(out).unwrap()
}

#[test]
fn the_active_flag_and_the_range_of_a_core_file_stay() {
    for active in [false, true] {
        let (envelope, _) = import(&core_file(active, active, 1999), &[]);
        let (out, err) = export(&envelope, &["--format", "bitcoin-core"]);
        let entries = entries(&out);
        assert_eq!(entries.len(), 2);
        for (e, internal) in entries.iter().zip([false, true]) {
            assert_eq!(e["active"], active, "{out}");
            assert_eq!(e["range"], json!([0, 1999]), "{out}");
            assert_eq!(e["internal"], internal, "{out}");
        }
        assert!(!err.contains("Bitcoin Core file"), "{err}");
    }
}

#[test]
fn a_typed_range_wins() {
    let (envelope, _) = import(&core_file(true, true, 1999), &[]);
    let (out, _) = export(&envelope, &["--format", "bitcoin-core", "--range", "0,49"]);
    assert_eq!(entries(&out)[0]["range"], json!([0, 49]));
}

#[test]
fn a_change_descriptor_alone_stays_a_change_descriptor() {
    let mut file: Value = serde_json::from_str(&core_file(true, true, 1999)).unwrap();
    file["descriptors"].as_array_mut().unwrap().remove(0);
    file["descriptors"][0]["desc"] = json!(checked(&format!("wpkh({KEY}/*)")));
    let (envelope, _) = import(&file.to_string(), &[]);
    for format in ["bitcoin-core", "bitcoin-core-addresses"] {
        let (out, _) = export(&envelope, &["--format", format, "--count", "2"]);
        for e in entries(&out) {
            assert_eq!(e["internal"], true, "{out}");
            // Core refuses a label beside internal.
            assert!(e.get("label").is_none(), "{out}");
        }
    }
}

#[test]
fn a_file_that_cannot_hold_them_gets_a_line() {
    let (envelope, _) = import(&core_file(false, false, 1999), &[]);
    for format in ["descriptor", "green", "specter", "bip388"] {
        let (_, err) = export(&envelope, &["--format", format]);
        assert!(
            err.contains(&format!(
                "note: the Bitcoin Core file says that this descriptor is not active, so Core \
                 gives no new addresses from it. A {format} file cannot say that."
            )),
            "{err}"
        );
        assert!(
            err.contains(&format!(
                "note: the Bitcoin Core file watches addresses 0 to 1999. A {format} file cannot \
                 say that"
            )),
            "{err}"
        );
    }
    let (_, err) = export(&envelope, &["--format", "bitcoin-core-addresses"]);
    assert!(
        err.contains("this list stops at address 19. Add --count 2000 to list them all."),
        "{err}"
    );
    let (out, err) = export(
        &envelope,
        &["--format", "bitcoin-core-addresses", "--count", "2000"],
    );
    assert_eq!(entries(&out).len(), 4000);
    assert!(!err.contains("this list stops"), "{err}");
    // An active one with the range that Core makes itself: nothing to say.
    let (envelope, _) = import(&core_file(true, true, 999), &[]);
    let (_, err) = export(&envelope, &["--format", "descriptor"]);
    assert!(!err.contains("Bitcoin Core file"), "{err}");
}

#[test]
fn a_pair_with_one_active_descriptor_is_said() {
    for (receive, change, on, off) in [
        (true, false, "receive", "change"),
        (false, true, "change", "receive"),
    ] {
        let (_, err) = import(&core_file(receive, change, 999), &[]);
        assert!(
            err.contains(&format!("the file holds the {on} descriptor as active and the {off} descriptor as not active")),
            "{err}"
        );
    }
    assert!(!import(&core_file(true, true, 999), &[])
        .1
        .contains("not active"));
}

#[test]
fn a_fixed_path_gives_each_address_once() {
    for (path, want) in [("0/7", 1), ("<0;1>/7", 2)] {
        let desc = format!("wpkh({KEY}/{path})");
        let (out, err) = run(
            &[
                "export-wallet",
                "--descriptor",
                &desc,
                "--network",
                "signet",
                "--format",
                "bitcoin-core-addresses",
                "--count",
                "3",
            ],
            "",
        );
        let entries = entries(&out);
        assert_eq!(entries.len(), want, "{out}");
        let label = entries[0]["label"].as_str().unwrap();
        assert!(label.contains("has no *, so it gives no more"), "{label}");
        assert!(!label.contains("--count"), "{label}");
        assert!(
            err.contains("this descriptor has no *, so it gives one address"),
            "{err}"
        );
    }
}
