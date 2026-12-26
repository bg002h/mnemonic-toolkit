//! `export-wallet --taproot-internal-key @N`: the holder of that key can empty
//! the wallet alone (BIP-341: "A Taproot output can be spent with the secret key
//! corresponding to the internal_pubkey"). Every such run says so; `nums` has no
//! such key and prints nothing about it.

use assert_cmd::Command;

/// Published test keys (fingerprint, origin path, xpub).
const KEYS: [(&str, &str, &str); 3] = [
    ("b8688df1", "m/48'/0'/0'/2'", "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX"),
    ("28645006", "m/48'/0'/0'/2'", "xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6"),
    ("5436d724", "m/87'/0'/0'", "xpub6Buxw9MmbkJr4iAw8SACNci2hQNuPCMwt9P7HkK62ZQAW9UcJaQ2bc6ARD892TToQQ9Rp6AHujHxBLXqAsvn5fRnLfnhKSRfz8qtaoyKUYx"),
];

/// The formats that hold a taproot multisig with a cosigner as internal key.
const FORMATS: [&str; 4] = ["bitcoin-core", "bip388", "descriptor", "coldcard-edge"];

fn export(scheme: &str, format: &str, internal: &str) -> (i32, String, String) {
    let mut args: Vec<String> = [
        "export-wallet",
        "--format",
        format,
        "--scheme",
        scheme,
        "--threshold",
        "2",
        "--multisig-path-family",
        "bip48",
        "--taproot-internal-key",
        internal,
    ]
    .map(String::from)
    .to_vec();
    for (i, (fingerprint, path, xpub)) in KEYS.iter().enumerate() {
        for value in [
            format!("@{i}.xpub={xpub}"),
            format!("@{i}.fingerprint={fingerprint}"),
            format!("@{i}.path={path}"),
        ] {
            args.extend(["--slot".to_string(), value]);
        }
    }
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(&args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn a_cosigner_as_the_internal_key_is_said_to_spend_alone() {
    for scheme in ["tr-multi-a", "tr-sortedmulti-a"] {
        for format in FORMATS {
            for n in 0..3 {
                let (code, out, err) = export(scheme, format, &format!("@{n}"));
                assert_eq!(code, 0, "{scheme}, {format}, @{n}: {err}");
                assert!(!out.is_empty(), "{scheme}, {format}, @{n}");
                let line = format!(
                    "warning: Key @{n} alone can spend, whatever the threshold. \
                     Choose nums to always need the threshold."
                );
                assert_eq!(
                    err.lines().filter(|l| *l == line).count(),
                    1,
                    "{scheme}, {format}, @{n}: {err}"
                );
            }
        }
    }
}

#[test]
fn nums_prints_nothing_about_a_key_that_spends_alone() {
    for scheme in ["tr-multi-a", "tr-sortedmulti-a"] {
        for format in ["bitcoin-core", "descriptor"] {
            let (code, _, err) = export(scheme, format, "nums");
            assert_eq!(code, 0, "{scheme}, {format}: {err}");
            assert!(!err.contains("alone"), "{scheme}, {format}: {err}");
        }
    }
}
