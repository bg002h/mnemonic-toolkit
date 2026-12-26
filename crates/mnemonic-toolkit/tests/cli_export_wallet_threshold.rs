//! `export-wallet` with a multisig scheme and more than one key needs
//! `--threshold`, as `bundle` does: a threshold that nobody typed makes another
//! wallet than the one the person has.

use assert_cmd::Command;

/// Published test keys (BIP-39 test phrases) at m/48h/0h/0h/2h.
const KEYS: [(&str, &str); 3] = [
    ("73c5da0a", "xpub6DkFAXWQ2dHxq2vatrt9qyA3bXYU4ToWQwCHbf5XB2mSTexcHZCeKS1VZYcPoBd5X8yVcbXFHJR9R8UCVpt82VX1VhR28mCyxUFL4r6KFrf"),
    ("b8688df1", "xpub6FQya7zGhR92kacYsNnjreouvnHJMpXYsUXnW6NJJAJRCKsa26TzDy4LdnGhEurr3d6y1J8PJ7EEMKQp74XTqYvmGJNogYXSKDszYHtF8mX"),
    ("28645006", "xpub6DnEBNkSJKBYQmsbhS1sP9cNdtU5c9PLFGCjTJmxicxc13WB8zNNGQazabQpyFAGW5bV9tMko4uBxDxjUKL6dSAcx1tEbgEHtgSqyRsekh6"),
];
const SCHEMES: [&str; 6] = [
    "wsh-multi",
    "wsh-sortedmulti",
    "sh-wsh-multi",
    "sh-wsh-sortedmulti",
    "tr-multi-a",
    "tr-sortedmulti-a",
];
const FORMATS: [&str; 13] = [
    "bitcoin-core",
    "bitcoin-core-addresses",
    "bip388",
    "coldcard",
    "coldcard-multisig",
    "jade",
    "sparrow",
    "specter",
    "electrum",
    "green",
    "bsms",
    "descriptor",
    "coldcard-edge",
];

fn run(args: &[String]) -> (i32, String, String) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

fn slots(n: usize) -> Vec<String> {
    KEYS[..n]
        .iter()
        .enumerate()
        .flat_map(|(i, (fingerprint, xpub))| {
            [
                "--slot".to_string(),
                format!("@{i}.xpub={xpub}"),
                "--slot".to_string(),
                format!("@{i}.fingerprint={fingerprint}"),
            ]
        })
        .collect()
}

fn words(text: &str) -> Vec<String> {
    text.split(' ').map(str::to_string).collect()
}

fn error_line(stderr: &str) -> &str {
    stderr
        .lines()
        .find(|l| l.starts_with("error: "))
        .unwrap_or_else(|| panic!("no error line: {stderr}"))
}

#[test]
fn a_missing_threshold_is_refused_in_the_words_of_bundle_in_every_format() {
    let dir = tempfile::tempdir().unwrap();
    for scheme in SCHEMES {
        let family = "--multisig-path-family bip48";
        let bundle = [
            words(&format!(
                "bundle --network mainnet --scheme {scheme} {family}"
            )),
            slots(3),
        ]
        .concat();
        let (code, out, err) = run(&bundle);
        assert_eq!((code, out.as_str()), (2, ""), "{err}");
        let refusal = error_line(&err).to_string();
        for format in FORMATS {
            for n in [2, 3] {
                let file = dir.path().join(format!("{scheme}-{format}-{n}"));
                let mut args = words(&format!(
                    "export-wallet --network mainnet --scheme {scheme} {family} --format {format} \
                     --wallet-name vault --out {}",
                    file.display()
                ));
                if scheme.starts_with("tr-") {
                    args.extend(words("--taproot-internal-key nums"));
                }
                args.extend(slots(n));
                let (code, out, err) = run(&args);
                assert_eq!((code, out.as_str()), (2, ""), "{args:?}: {err}");
                assert_eq!(error_line(&err), refusal, "{args:?}");
                assert!(!file.exists(), "{args:?} wrote a file");
            }
        }
    }
}

/// Slots that do not say one wallet are refused in the words of `bundle`: a key
/// that is left out of the file, or a number that nobody gave a key for, is
/// another wallet.
#[test]
fn slots_that_bundle_refuses_are_refused_in_every_format() {
    // Published test phrases at m/84h/0h/0h.
    let single = [
        ("73c5da0a", "xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V"),
        ("b8688df1", "xpub6DNfJehqF1LUs9kwaqDu12Ajpz9psYVtbGhTykQo1CYdkkqV2vAyR4DiWXSTTDujWHzVy1AtV6ENGKWgwbLWqa4wXMZR4ZmdpRjQBG5EgTV"),
    ];
    let slot = |i: usize, (fingerprint, xpub): (&str, &str)| {
        words(&format!(
            "--slot @{i}.xpub={xpub} --slot @{i}.fingerprint={fingerprint}"
        ))
    };
    let multi = words("--scheme wsh-sortedmulti --multisig-path-family bip48 --threshold 2");
    let cases = [
        (
            "two keys, one place",
            words("--scheme bip84"),
            [slot(0, single[0]), slot(1, single[1])].concat(),
        ),
        (
            "a gap",
            multi.clone(),
            [slot(0, KEYS[0]), slot(2, KEYS[1])].concat(),
        ),
        (
            "a key typed twice",
            words("--scheme bip84"),
            [
                slot(0, single[0]),
                words(&format!("--slot @0.xpub={}", single[1].1)),
            ]
            .concat(),
        ),
    ];
    for (name, scheme, slots) in cases {
        let bundle = [
            words("bundle --network mainnet"),
            scheme.clone(),
            slots.clone(),
        ]
        .concat();
        let (code, _, err) = run(&bundle);
        assert_eq!(code, 2, "{name}: {err}");
        let refusal = error_line(&err).to_string();
        for format in FORMATS {
            let args = [
                words(&format!(
                    "export-wallet --format {format} --wallet-name vault"
                )),
                scheme.clone(),
                slots.clone(),
            ]
            .concat();
            let (code, out, err) = run(&args);
            assert_eq!((code, out.as_str()), (2, ""), "{name}, {format}: {err}");
            assert_eq!(error_line(&err), refusal, "{name}, {format}");
        }
    }
}

/// The threshold that was typed is the one in the wallet, and one key alone has
/// no choice of it.
#[test]
fn the_typed_threshold_is_exported() {
    for k in 1..=3 {
        let args = [
            words(&format!(
                "export-wallet --scheme wsh-sortedmulti --multisig-path-family bip48 \
                 --format descriptor --threshold {k}"
            )),
            slots(3),
        ]
        .concat();
        let (code, out, err) = run(&args);
        assert_eq!(code, 0, "{err}");
        assert!(out.starts_with(&format!("wsh(sortedmulti({k},")), "{out}");
    }
}
