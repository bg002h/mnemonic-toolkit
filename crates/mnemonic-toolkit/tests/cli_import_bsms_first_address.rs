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
        .derive_at_index(0)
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
            assert!(!err.contains("its descriptor gives"), "{err}");
        }
        let other = address(wallet, if chain == 0 { 1 } else { 0 });
        let record = format!("BSMS 1.0\n{descriptor}\n{limit}\n{other}\n");
        let (code, out, err) = import(&record, &[]);
        assert_eq!((code, out.as_str()), (2, ""), "{tail}, {limit}: {err}");
    }
}

/// A record of the four-line or the six-line shape with `limit` on its path
/// line: line 3 of the first, line 4 of the second.
fn record(shape: u8, descriptor: &str, limit: &str, address: &str) -> String {
    match shape {
        4 => format!("BSMS 1.0\n{descriptor}\n{limit}\n{address}\n"),
        6 => format!("BSMS 1.0\ndeadbeef\n{descriptor}\n{limit}\n{address}\nH/sig=\n"),
        _ => unreachable!("four or six lines"),
    }
}

/// Both shapes hold the same path limit, on line 3 and on line 4. The six-line
/// shape may hold an origin path there instead, so it takes a line that does
/// not begin with `/` for no limit. Per row: the line, the chain of the first
/// address in the four-line shape, and in the six-line shape (`None`: refused).
#[test]
fn both_shapes_allow_and_refuse_the_same_path_limits() {
    let wallet = [0, 1];
    let descriptor = descriptor(wallet, "<0;1>/*");
    for (limit, four, six) in [
        ("", Some(0), Some(0)),
        ("No path restrictions", Some(0), Some(0)),
        ("no path restrictions", Some(0), Some(0)),
        ("/0/*,/1/*", Some(0), Some(0)),
        ("/0/*, /1/*", Some(0), Some(0)),
        ("/1/*,/0/*", Some(1), Some(1)),
        ("/0/*", Some(0), Some(0)),
        ("/1/*", Some(1), Some(1)),
        ("/2/*,/3/*", None, None),
        ("/0/*,/2/*", None, None),
        ("/2/*", None, None),
        (" /2/*,/3/*", None, None),
        ("/0", None, None),
        ("/**", None, None),
        ("/0/*,receive", None, None),
        ("/0/*,", None, None),
        ("receive only", None, Some(0)),
        ("m/48'/0'/0'/2'", None, Some(0)),
    ] {
        for (shape, line, expected) in [(4, "line 3", four), (6, "line 4", six)] {
            let chain = expected.unwrap_or(0);
            let said = address(wallet, chain);
            let (code, out, err) = import(&record(shape, &descriptor, limit, &said), &[]);
            let what = format!("{shape}-line, {limit:?}: {err}");
            match expected {
                Some(_) => {
                    assert_eq!(code, 0, "{what}");
                    assert!(out.contains("cosigners=2"), "{what}");
                }
                None => {
                    assert_eq!((code, out.as_str()), (2, ""), "{what}");
                    assert!(
                        err.contains(&format!("{line} limits the wallet to ")),
                        "{what}"
                    );
                }
            }
        }
    }
}

/// The rule, written a second time: the chain of the first address, or `None`
/// for a record that is refused for its path line.
fn expected_chain(shape: u8, line: &str, chains: &[u32]) -> Option<u32> {
    let line = line.trim();
    if shape == 6 && !line.starts_with('/') {
        return Some(chains[0]);
    }
    if line.is_empty() || line.eq_ignore_ascii_case("No path restrictions") {
        return Some(chains[0]);
    }
    let mut named = Vec::new();
    for item in line.split(',') {
        let chain = chains.iter().find(|c| item.trim() == format!("/{c}/*"))?;
        named.push(*chain);
    }
    named.first().copied()
}

/// Random records of both shapes against [`expected_chain`], with addresses
/// from miniscript. The start is fixed and printed.
#[test]
fn random_records_of_both_shapes_follow_the_path_limit_rule() {
    use rand::{Rng, SeedableRng};
    const START: u64 = 20261231;
    println!("random records, start {START}");
    let mut rng = rand::rngs::StdRng::seed_from_u64(START);
    let odd = [
        "/**",
        "/0",
        "0/*",
        "m/48'/0'/0'/2'",
        "receive",
        "",
        "No path restrictions",
        "/0'/*",
    ];
    // [read, refused for the path line, refused for the address], per shape.
    let mut seen = [[0usize; 3]; 2];
    for case in 0..400 {
        let shape: u8 = if case % 2 == 0 { 4 } else { 6 };
        let wallet = [[0, 1], [1, 2], [0, 2]][rng.gen_range(0..3)];
        let (tail, chains) = if rng.gen_bool(0.2) {
            ("**".to_string(), [0, 1])
        } else {
            let a = rng.gen_range(0..4u32);
            let b = (a + rng.gen_range(1..4u32)) % 4;
            (format!("<{a};{b}>/*"), [a, b])
        };
        let descriptor = descriptor(wallet, &tail);
        let items: Vec<String> = (0..rng.gen_range(1..4))
            .map(|_| match rng.gen_range(0..10) {
                0..=5 => format!("/{}/*", chains[rng.gen_range(0..2)]),
                6 | 7 => format!("/{}/*", rng.gen_range(0..6u32)),
                _ => odd[rng.gen_range(0..odd.len())].to_string(),
            })
            .collect();
        let mut limit = items.join(if rng.gen_bool(0.5) { "," } else { ", " });
        if rng.gen_bool(0.1) {
            limit = format!(" {limit} ");
        }
        let expected = expected_chain(shape, &limit, &chains);
        let declared = match expected {
            Some(chain) if rng.gen_bool(0.7) => chain,
            _ => chains[rng.gen_range(0..2)],
        };
        let said = address(wallet, declared);
        let (code, out, err) = import(&record(shape, &descriptor, &limit, &said), &[]);
        let what = format!("case {case}: {shape}-line, {tail}, {limit:?}, chain {declared}: {err}");
        let line = if shape == 4 { "line 3" } else { "line 4" };
        let outcome = match expected {
            None => {
                assert_eq!((code, out.as_str()), (2, ""), "{what}");
                assert!(
                    err.contains(&format!("{line} limits the wallet to ")),
                    "{what}"
                );
                1
            }
            Some(chain) if chain == declared => {
                assert_eq!(code, 0, "{what}");
                assert!(out.contains("cosigners=2"), "{what}");
                0
            }
            Some(_) => {
                assert_eq!((code, out.as_str()), (2, ""), "{what}");
                assert!(err.contains("first address"), "{what}");
                2
            }
        };
        seen[usize::from(shape == 6)][outcome] += 1;
    }
    println!("four-line, six-line [read, path line, address]: {seen:?}");
    assert!(seen.iter().flatten().all(|n| *n >= 10), "{seen:?}");
}
