//! BIP-129, Round 2: "The Signer verifies that the wallet's first address is
//! valid", because "an attacker who tampers with the multisig configuration
//! must also change the wallet's first address". `import-wallet` refuses a
//! record whose first address is not that of its descriptor, and names both.

use assert_cmd::Command;
use miniscript::{Descriptor, DescriptorPublicKey};
use std::str::FromStr;

/// Published test keys (fingerprint, xpub), origin path m/48'/0'/0'/2'.
const KEYS: [(&str, &str); 3] = [
    ("b8688df1", "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX"),
    ("28645006", "xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6"),
    ("73c5da0a", "xpub6DkFAXWQ2dHxq2vatrt9qyA3bXYU4ToWQwCHbf5XB2mSTexcHZCeKS1VZYcPoBd5X8yVcbXFHJR9R8UCVpt82VX1VhR28mCyxUFL4r6KFrf"),
];

fn descriptor(signers: [usize; 2], tail: &str) -> String {
    let key = |i: usize| {
        let (fingerprint, xpub) = KEYS[i];
        format!("[{fingerprint}/48'/0'/0'/2']{xpub}/{tail}")
    };
    format!(
        "wsh(sortedmulti(2,{},{}))",
        key(signers[0]),
        key(signers[1])
    )
}

/// The address at `/<chain>/0`, by miniscript and not by the toolkit.
fn address(signers: [usize; 2], chain: u32) -> String {
    let text = descriptor(signers, &format!("{chain}/*"));
    Descriptor::<DescriptorPublicKey>::from_str(&text)
        .unwrap()
        .at_derivation_index(0)
        .unwrap()
        .address(bitcoin::Network::Bitcoin)
        .unwrap()
        .to_string()
}

fn import(record: &str, more: &[&str]) -> (i32, String, String) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(["import-wallet", "--blob", "-", "--format", "bsms"])
        .args(more)
        .write_stdin(record)
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

/// The record of an attacker who exchanged one key and left the address.
#[test]
fn a_record_with_an_exchanged_key_is_refused_and_both_addresses_named() {
    let declared = address([0, 1], 0);
    let computed = address([0, 2], 0);
    let exchanged = descriptor([0, 2], "<0;1>/*");
    for record in [
        format!("BSMS 1.0\n{exchanged}\n/0/*,/1/*\n{declared}\n"),
        format!("BSMS 1.0\n{exchanged}\nNo path restrictions\n{declared}\n"),
        format!("BSMS 1.0\ndeadbeef\n{exchanged}\nm/48'/0'/0'/2'\n{declared}\nH/sig=\n"),
    ] {
        for more in [&[][..], &["--json"]] {
            let (code, out, err) = import(&record, more);
            assert_eq!((code, out.as_str()), (2, ""), "{err}");
            assert!(
                err.contains(&format!(
                    "the record says the wallet's first address is \"{declared}\", \
                     but its descriptor gives {computed}"
                )),
                "{err}"
            );
        }
    }
}

/// "If there are path restrictions, use the first address from the first path
/// restriction." An address in capitals (BIP-173) is the same address.
#[test]
fn a_right_first_address_is_accepted_as_bip_129_defines_it() {
    let wallet = [0, 1];
    for (tail, limit, chain) in [
        ("<0;1>/*", "/0/*,/1/*", 0),
        ("<0;1>/*", "/1/*,/0/*", 1),
        ("<0;1>/*", "/1/*", 1),
        ("**", "/1/*,/0/*", 1),
        ("**", "No path restrictions", 0),
        ("<4;5>/*", "/5/*,/4/*", 5),
        ("<4;5>/*", "No path restrictions", 4),
    ] {
        let descriptor = descriptor(wallet, tail);
        let right = address(wallet, chain);
        for said in [right.clone(), right.to_uppercase(), format!(" {right} ")] {
            let record = format!("BSMS 1.0\n{descriptor}\n{limit}\n{said}\n");
            let (code, out, err) = import(&record, &[]);
            assert_eq!(code, 0, "{tail}, {limit}, {said:?}: {err}");
            assert!(out.contains("cosigners=2"), "{out}");
            assert!(!err.contains("first address"), "{err}");
        }
        let other = address(wallet, if chain == 0 { 1 } else { 0 });
        let record = format!("BSMS 1.0\n{descriptor}\n{limit}\n{other}\n");
        let (code, out, err) = import(&record, &[]);
        assert_eq!((code, out.as_str()), (2, ""), "{tail}, {limit}: {err}");
    }
}
