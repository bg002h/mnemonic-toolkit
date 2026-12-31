//! A keyed md1 card holds the parent fingerprint of each key, and a template can
//! hold the master fingerprints when that is asked for.

use assert_cmd::Command;

/// Three published test phrases at m/48'/1'/0'/2': xpub, master fingerprint.
const KEYS: [(&str, &str); 3] = [
    (
        "tpubDFH9dgzveyD8zTbPUFuLrGmCydNvxehyNdUXKJAQN8x4aZ4j6UZqGfnqFrD4NqyaTVGKbvEW54tsvPTK2UoSbCC1PJY8iCNiwTL3RWZEheQ",
        "73c5da0a",
    ),
    (
        "tpubDEfobrrtptRTbKf4gysDhoabneABDTAcdj3Vbn4XwPsLE2pmqpizSPRG6zHsbAMuiSgWmWPsYCLHTKTPpyrGJ5rAoTpKoQNZcxodiPf2tSJ",
        "b8688df1",
    ),
    (
        "tpubDFPtPArj4GzBEFHohegg1Xatrc1Fi9oSox5LzuSRX91miwQxuUrEpBxpvDRsmZYJKYFhgdK3UStsjC8JKXfUbMinjFqiEM4uNwzVaCaHpys",
        "3f635a63",
    ),
];
/// The keyed 2-of-3 card of `KEYS`, as `md encode` makes it.
const CARD: [&str; 6] = [
    "md1pukqd3gqyzfds3cf2qqvzrs3pstucw0za5znwrg3hcclkxknrxhn796c9yrj820h67ajelp5avc57670n4ugw",
    "md1pukqd3g9ac5czvh6w8u7ecttn5axqwqgs9mesak5g8twusuqdtgag0nvpgezmk3k6gv88sj5s064dwvzv0r3p",
    "md1pukqd3gfrnsvqajsz7npnjl9q0jjx992d365k0kzhdknu9qjj4flxl5puadal5n2whp75s5vh6u6jpu5cdppt",
    "md1pukqd3gdyl2y4a667n6mt70rfefgf2qu3dnlz3ernec66754la7d7dd8sg9jyglu2mx3hg2yyz6enhrrk7wqn",
    "md1pukqd3gsruvktrj0d6je28wt2qf495r0n6q7qw99uv9n5zjhnweg7yju4d3k6k2t2ft0pyusnzy6cztvz43cv",
    "md1pukqd3g55jy9gp8tam8lfvjkktcc6t38nsw9s4rs4qwunumhpjm40ndg4pflhc4ycqq6j0xxsn7fm58m",
];

fn run(args: &[String]) -> (Option<i32>, String, String) {
    let out = Command::cargo_bin("mnemonic")
        .unwrap()
        .args(args)
        .output()
        .unwrap();
    let text = |b: &[u8]| String::from_utf8(b.to_vec()).unwrap();
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

/// `mnemonic bundle` of the three keys, `more` at the end.
fn bundle(more: &str) -> (Option<i32>, String, String) {
    let mut args = words("bundle --network testnet --template wsh-sortedmulti --threshold 2");
    for (i, (xpub, fp)) in KEYS.iter().enumerate() {
        args.extend(words(&format!(
            "--slot @{i}.xpub={xpub} --slot @{i}.fingerprint={fp} --slot @{i}.path=m/48'/1'/0'/2'"
        )));
    }
    args.extend(words(more));
    run(&args)
}

fn cards<'a>(stdout: &'a str, hrp: &str) -> Vec<&'a str> {
    stdout.lines().filter(|l| l.starts_with(hrp)).collect()
}

#[test]
fn bundle_makes_the_same_keyed_card_as_md() {
    let (rc, out, err) = bundle("");
    assert_eq!(rc, Some(0), "{err}");
    assert_eq!(cards(&out, "md1"), CARD);
}

#[test]
fn restore_md1_alone_gives_the_signers_xpubs() {
    let mut args = words("restore --network testnet");
    for c in CARD {
        args.extend(["--md1".to_owned(), c.to_owned()]);
    }
    let (rc, out, err) = run(&args);
    assert_eq!(rc, Some(0), "{err}");
    for (xpub, _) in KEYS {
        assert!(out.contains(xpub), "{out}");
    }
    assert!(out.contains("tb1qmv9kucx4tjtyfwddc3698p2flxqvts89n8kllr0hvdv7qs4z476s70nuf5"));
}

#[test]
fn template_with_fingerprints_states_them() {
    let (rc, out, err) = bundle("--md1-form template-with-fingerprints");
    assert_eq!(rc, Some(0), "{err}");
    assert_eq!(
        cards(&out, "md1"),
        ["md1p7cjdqqqyzfds3cf2qqvzrs3pstucw0za5znwrg3hcclkxknrq2m0rjkeltgfnm"]
    );
    for line in [
        "notice: this template states the master fingerprint of your keys — keep it for this one wallet and do not share it.",
        "note: the md1 card says which key goes in which slot, by master fingerprint and path.",
    ] {
        assert!(err.lines().any(|l| l == line), "{err}");
    }
    // The plain template states none, and says so as before.
    let (_, plain, err) = bundle("--md1-form template");
    let card = md_codec::chunk::reassemble(&cards(&plain, "md1")).unwrap();
    assert_eq!(card.tlv.fingerprints, None);
    assert!(
        err.contains("notice: this is a SHAREABLE TEMPLATE"),
        "{err}"
    );
}

#[test]
fn template_with_fingerprints_refusals() {
    let (rc, out, err) = bundle("--md1-form template-with-fingerprints --privacy-preserving");
    assert_eq!((rc, out.as_str()), (Some(2), ""));
    assert_eq!(
        err.trim_end(),
        "error: --md1-form=template-with-fingerprints writes master fingerprints on the md1 card and --privacy-preserving leaves them out: give one of the two"
    );
    let mut none = words("bundle --network testnet --template wsh-sortedmulti --threshold 2 --md1-form template-with-fingerprints");
    for (i, (xpub, _)) in KEYS.iter().enumerate() {
        none.extend(words(&format!(
            "--slot @{i}.xpub={xpub} --slot @{i}.path=m/48'/1'/0'/2'"
        )));
    }
    let (rc, out, err) = run(&none);
    assert_eq!((rc, out.as_str()), (Some(2), ""));
    assert!(err.lines().any(|l| l == "error: --md1-form=template-with-fingerprints needs the master fingerprint of at least one key, and none was given"), "{err}");
    none.extend(words("--slot @1.fingerprint=b8688df1"));
    let (rc, _, err) = run(&none);
    assert_eq!(rc, Some(0), "{err}");
    assert!(err.lines().any(|l| l == "notice: this template states the master fingerprint of 1 of your 3 keys — keep it for this one wallet and do not share it."), "{err}");
    // The first phrase's key at m/84'/1'/0'.
    let one = "bundle --network testnet --template bip84 --slot @0.xpub=tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M --slot @0.fingerprint=73c5da0a --slot @0.path=m/84'/1'/0' --md1-form template-with-fingerprints";
    let (rc, out, err) = run(&words(one));
    assert_eq!((rc, out.as_str()), (Some(2), ""));
    assert!(err.lines().any(|l| l == "error: --md1-form=template-with-fingerprints is for a wallet with two or more keys; for one key use --md1-form=template"), "{err}");
}

/// A key card that was not given is asked for; the seed is not blamed.
#[test]
fn template_with_fingerprints_names_the_missing_key_cards() {
    let (rc, out, err) = bundle("--md1-form template-with-fingerprints");
    assert_eq!(rc, Some(0), "{err}");
    let md1 = cards(&out, "md1")[0];
    let mk1 = cards(&out, "mk1");
    let abandon = "abandon ".repeat(11) + "about";
    let restore = |cosigners: &[&str]| {
        let mut args = words("--allow-argv-secret restore --network testnet --md1");
        args.push(md1.to_owned());
        args.push("--from".to_owned());
        args.push(format!("phrase={abandon}"));
        for card in cosigners {
            args.extend(["--cosigner".to_owned(), (*card).to_owned()]);
        }
        run(&args)
    };
    // @1 is KEYS[1], @2 is KEYS[2]; each key card is two strings.
    let card = |i: usize| &mk1[2 * i..2 * i + 2];
    let (rc, _, err) = restore(&[]);
    assert_eq!(rc, Some(2), "{err}");
    assert!(err.lines().any(|l| l == "error: no key was given for @1 (master fingerprint b8688df1), @2 (master fingerprint 3f635a63): give the mk1 key card of each with --cosigner. Your seed (73c5da0a) is the one that the card names for @0."), "{err}");
    let (rc, _, err) = restore(card(2));
    assert_eq!(rc, Some(2), "{err}");
    assert!(err.lines().any(|l| l == "error: no key was given for @1 (master fingerprint b8688df1): give the mk1 key card of each with --cosigner. Your seed (73c5da0a) is the one that the card names for @0."), "{err}");
    let (rc, out, err) = restore(&mk1[2..6]);
    assert_eq!(rc, Some(0), "{err}");
    // The seed's own xpub and those of the key cards, as the signers export them.
    for (xpub, _) in KEYS {
        assert!(out.contains(xpub), "{out}");
    }
    // The card of the own seed, or one card given twice, is no further key.
    let twice = [card(1), card(1)].concat();
    for given in [&mk1[0..4], &twice[..]] {
        let (rc, _, err) = restore(given);
        assert_eq!(rc, Some(2), "{err}");
        assert!(err.lines().any(|l| l == "error: no key was given for @2 (master fingerprint 3f635a63): give the mk1 key card of each with --cosigner. Your seed (73c5da0a) is the one that the card names for @0."), "{err}");
    }

    // Nor is it with a place: `--cosigner @0=` the card of the own seed.
    let at = |i: usize| card(i).iter().map(move |c| format!("@{i}={c}"));
    let placed: Vec<String> = at(0).chain(at(1)).collect();
    let (rc, _, err) = restore(&placed.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(rc, Some(2), "{err}");
    assert!(err.lines().any(|l| l == "error: no key was given for @2 (master fingerprint 3f635a63): give the mk1 key card of each with --cosigner. Your seed (73c5da0a) is the one that the card names for @0."), "{err}");

    // Nor when the own key states no fingerprint: its bare xpub at its place.
    let placed: Vec<String> = [format!("@0={}", KEYS[0].0)]
        .into_iter()
        .chain(at(1))
        .collect();
    let (rc, _, err) = restore(&placed.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(rc, Some(2), "{err}");
    assert!(err.lines().any(|l| l == "error: no key was given for @2 (master fingerprint 3f635a63): give the mk1 key card of each with --cosigner. Your seed (73c5da0a) is the one that the card names for @0."), "{err}");

    // A card that states @0 only, and a wrong passphrase. It must not hide.
    let mut some = md_codec::chunk::reassemble(&[md1]).unwrap();
    some.tlv.fingerprints.as_mut().unwrap().truncate(1);
    let some = md_codec::chunk::split(&some).unwrap();
    let wrong = |cosigners: &[&str]| {
        let mut args = words("--allow-argv-secret restore --network testnet --passphrase wrong");
        for c in &some {
            args.extend(["--md1".to_owned(), c.clone()]);
        }
        args.extend(["--from".to_owned(), format!("phrase={abandon}")]);
        for card in cosigners {
            args.extend(["--cosigner".to_owned(), (*card).to_owned()]);
        }
        run(&args)
    };
    let (rc, _, err) = wrong(&[]);
    assert_eq!(rc, Some(2), "{err}");
    assert!(err.lines().any(|l| l == "error: no key was given for @0 (master fingerprint 73c5da0a): give the mk1 key card of each with --cosigner. Your seed gives bb6b4acd, which the card does not state: if one of these keys is your own, the seed or the passphrase is another one."), "{err}");
    let (rc, _, err) = wrong(&mk1[2..6]);
    assert_eq!(rc, Some(1), "{err}");
    assert!(
        err.contains("another seed, or a missing or other passphrase"),
        "{err}"
    );
}

#[test]
fn verify_bundle_names_two_parents_of_one_key() {
    let (_, out, _) = bundle("");
    let mut card = md_codec::chunk::reassemble(&CARD).unwrap();
    card.tlv.pubkeys.as_mut().unwrap()[0].1.parent_fingerprint = [0xde, 0xad, 0xbe, 0xef];
    let other = md_codec::chunk::split(&card).unwrap();
    card.tlv.fingerprints.as_mut().unwrap()[0].1 = [0x11; 4];
    let other_master = md_codec::chunk::split(&card).unwrap();
    let verify = |md1: Vec<String>| {
        let mut args =
            words("verify-bundle --network testnet --template wsh-sortedmulti --threshold 2");
        for (i, (xpub, fp)) in KEYS.iter().enumerate() {
            args.extend(words(&format!(
                "--slot @{i}.xpub={xpub} --slot @{i}.fingerprint={fp} --slot @{i}.path=m/48'/1'/0'/2'"
            )));
        }
        for c in cards(&out, "mk1") {
            args.extend(["--mk1".to_owned(), c.to_owned()]);
        }
        for c in md1 {
            args.extend(["--md1".to_owned(), c]);
        }
        run(&args)
    };
    let text = "does not match the md1's";
    let (rc, _, err) = verify(CARD.map(str::to_owned).to_vec());
    assert_eq!(rc, Some(0), "{err}");
    assert!(!err.contains(text), "{err}");
    let (rc, _, err) = verify(other.clone());
    assert_eq!(rc, Some(0), "{err}");
    assert!(err.lines().any(|l| l == "warning: cosigner[0] mk1 xpub parent_fingerprint (bac14839) does not match the md1's (deadbeef); the keys and the addresses are the same, but only one of the two xpub texts is the signer's own: compare them with the signer"), "{err}");
    // The wallet given as a descriptor says the same.
    let of = |i: usize| format!("[{}/48'/1'/0'/2']{}/<0;1>/*", KEYS[i].1, KEYS[i].0);
    let descriptor = format!("wsh(sortedmulti(2,{},{},{}))", of(0), of(1), of(2));
    let mut args = words("verify-bundle --network testnet --descriptor");
    args.push(descriptor);
    for c in cards(&out, "mk1") {
        args.extend(["--mk1".to_owned(), c.to_owned()]);
    }
    for c in other {
        args.extend(["--md1".to_owned(), c]);
    }
    let (rc, _, err) = run(&args);
    assert_eq!(rc, Some(0), "{err}");
    assert!(err.contains("cosigner[0] mk1 xpub parent_fingerprint (bac14839) does not match the md1's (deadbeef)"), "{err}");
    // It hides no other difference of that key.
    let (rc, out, _) = verify(other_master);
    assert_eq!(rc, Some(1));
    assert!(
        out.contains("@0: expected master fingerprint 73c5da0a, card declares 11111111"),
        "{out}"
    );
}

/// One key is one key, whether or not its xpub knows the parent fingerprint.
#[test]
fn one_key_with_two_parents_is_a_repeated_key() {
    use std::str::FromStr;
    let mut unknown = bitcoin::bip32::Xpub::from_str(KEYS[0].0).unwrap();
    unknown.parent_fingerprint = Default::default();
    let origin = format!("[{}/48'/1'/0'/2']", KEYS[0].1);
    let descriptor = |second: &str| {
        let first = KEYS[0].0;
        format!(
            "wsh(or_d(pk({origin}{first}/<0;1>/*),and_v(v:pk({origin}{second}/<2;3>/*),older(52560))))"
        )
    };
    let (_, bundled, _) = bundle("");
    for verb in ["bundle", "verify-bundle"] {
        let run = |second: &str| {
            let mut args = words(&format!("{verb} --network testnet --descriptor"));
            args.push(descriptor(second));
            if verb == "verify-bundle" {
                for c in CARD {
                    args.extend(["--md1".to_owned(), c.to_owned()]);
                }
                for c in cards(&bundled, "mk1") {
                    args.extend(["--mk1".to_owned(), c.to_owned()]);
                }
            }
            run(&args)
        };
        let same = run(KEYS[0].0);
        assert_eq!(same.0, Some(2), "{verb}: {}", same.2);
        assert!(
            same.2.contains("BIP-388 distinct-key"),
            "{verb}: {}",
            same.2
        );
        assert_eq!(run(&unknown.to_string()), same, "{verb}");
    }
}

/// A card without a path whose key is the master key: the xpub has depth 0, and
/// BIP 32 gives it no parent, whatever the card states.
#[test]
fn a_key_of_depth_0_has_no_parent() {
    const MASTER: &str = "tpubD6NzVbkrYhZ4XYa9MoLt4BiMZ4gkt2faZ4BcmKu2a9te4LDpQmvEz2L2yDERivHxFPnxXXhqDRkUNnQCpZggCyEZLBktV7VaSmwayqMJy1s";
    let (code, out, err) = bundle("--no-engraving-card");
    assert_eq!(code, Some(0), "{err}");
    let mut d = md_codec::chunk::reassemble(&cards(&out, "md1")).unwrap();
    d.path_decl.paths =
        md_codec::origin_path::PathDeclPaths::Shared(md_codec::origin_path::OriginPath {
            components: Vec::new(),
        });
    let mut key = md_codec::AccountKey::from_xpub(&MASTER.parse().unwrap());
    key.parent_fingerprint = [0xde, 0xad, 0xbe, 0xef];
    d.tlv.pubkeys.as_mut().unwrap()[0].1 = key;
    let mut args = words(
        "restore --network testnet --json --origin @0=m --origin @1=m/48'/1'/0'/2' --origin @2=m/48'/1'/0'/2'",
    );
    for card in md_codec::chunk::split(&d).unwrap() {
        args.extend(["--md1".to_owned(), card]);
    }
    let (code, out, err) = run(&args);
    assert!(matches!(code, Some(0 | 4)), "{code:?} {out}{err}");
    assert!(out.contains(&format!("[73c5da0a]{MASTER}/")), "{out}");
    assert_eq!(
        out.matches("tpubD6NzV").count(),
        out.matches(MASTER).count()
    );
}

/// A key and its own child make one public key at one address: `<0;5>/*` of the
/// first is `/*` of the second.
#[test]
fn a_key_beside_its_own_child_is_a_repeated_key() {
    const CHILD: &str = "tpubDGFvf87P9a13gTezmCVu5QxsH4dtAoiHuG5Qk3AVuFVJ6tFVuzFsneTYkGMZw1F1QCoczZgtGDvfBw7sWPSN7QsbhjqYQ7qcnA7VAyXPwQE";
    let (xpub, fp) = KEYS[0];
    let mut args = words("bundle --network testnet --no-engraving-card --descriptor");
    args.push(format!(
        "wsh(multi(2,[{fp}/48'/1'/0'/2']{xpub}/<0;5>/*,[{fp}/48'/1'/0'/2'/5]{CHILD}/*))"
    ));
    let (code, out, err) = run(&args);
    assert_eq!((code, out.as_str()), (Some(2), ""), "{err}");
    assert!(
        err.contains("slots @0 and @1 give the same public key at the same address"),
        "{err}"
    );
}

/// The child number that an xpub states is compared, not only its key.
#[test]
fn an_xpub_with_another_child_number_is_not_the_one_of_the_key_card() {
    use bitcoin::bip32::{ChildNumber, Xpub};
    let (_, out, _) = bundle("");
    let mut other: Xpub = KEYS[0].0.parse().unwrap();
    other.child_number = ChildNumber::from_hardened_idx(1).unwrap();
    let verify = |first: &str| {
        let mut args = words("verify-bundle --network testnet --descriptor");
        let key = |i: usize, xpub: &str| format!("[{}/48'/1'/0'/2']{xpub}/<0;1>/*", KEYS[i].1);
        args.push(format!(
            "wsh(sortedmulti(2,{},{},{}))",
            key(0, first),
            key(1, KEYS[1].0),
            key(2, KEYS[2].0)
        ));
        for c in CARD {
            args.extend(["--md1".to_owned(), c.to_owned()]);
        }
        for c in cards(&out, "mk1") {
            args.extend(["--mk1".to_owned(), c.to_owned()]);
        }
        run(&args)
    };
    let (rc, rows, err) = verify(KEYS[0].0);
    assert_eq!(rc, Some(0), "{rows}{err}");
    let (rc, rows, err) = verify(&other.to_string());
    assert_eq!(rc, Some(1), "{rows}{err}");
    assert!(rows.contains("mk1_xpub_match[0]: fail"), "{rows}");
}

/// Field `0x02` held a key without its parent fingerprint. It is a field like
/// any other that this release does not read.
#[test]
fn a_card_with_field_02_is_refused() {
    let card = [
        "md1pean9ssqyq802gggqpsq95peutks2z4qsjjn5z4jrwwujkrfcn5x7u88nrnyrygv",
        "md1pean9ss99gtpr98q8s808l6szjkxjt6r83rk2jg0cqns0f30mtxq4agmphnztunt",
        "md1pean9ssgym4fkca3cxteqm6kacqcp59u7xtxux3d5d847wsf4xclsk42kngjkxqx",
    ];
    for (verb, flag) in [
        ("restore", "--md1"),
        ("repair", "--md1"),
        ("word-card", "--from"),
    ] {
        let mut args = words(verb);
        for c in card {
            args.extend([flag.to_owned(), c.to_owned()]);
        }
        let (rc, out, err) = run(&args);
        assert_eq!((rc, out.as_str()), (Some(2), ""), "{verb}: {err}");
        assert!(
            err.contains("md1 field 0x02 is not one this release reads"),
            "{verb}: {err}"
        );
    }
}

/// The keys of `restore --format bip388` carry each signer's parent fingerprint,
/// from cards that `bundle` makes, with the key cards given or not. A signer
/// that compares the whole extended key finds its own.
#[test]
fn restore_bip388_keeps_the_parent_fingerprint_of_each_key() {
    let parents_are_stated = |xpub: &str| {
        let key: bitcoin::bip32::Xpub = xpub.parse().unwrap();
        key.parent_fingerprint != bitcoin::bip32::Fingerprint::default()
    };
    assert!(KEYS.iter().all(|(xpub, _)| parents_are_stated(xpub)));

    let (rc, out, err) = bundle("");
    assert_eq!(rc, Some(0), "{err}");
    let md1 = cards(&out, "md1");
    let mk1 = cards(&out, "mk1");
    assert_eq!(mk1.len(), 6, "{out}");
    let cosigners: Vec<(usize, &str)> = mk1.iter().enumerate().map(|(i, c)| (i / 2, *c)).collect();
    for given in [&cosigners[..0], &cosigners[..]] {
        let mut args = words("restore --network testnet --format bip388");
        for card in &md1 {
            args.extend(["--md1".to_owned(), (*card).to_owned()]);
        }
        for (slot, card) in given {
            args.extend(["--cosigner".to_owned(), format!("@{slot}={card}")]);
        }
        let (rc, out, err) = run(&args);
        assert_eq!(rc, Some(0), "{err}");
        let policy: serde_json::Value = serde_json::from_str(&out).unwrap();
        let expected: Vec<String> = KEYS
            .iter()
            .map(|(xpub, fp)| format!("[{fp}/48'/1'/0'/2']{xpub}"))
            .collect();
        assert_eq!(policy["keys_info"], serde_json::json!(expected), "{out}");
    }

    // One key, its card made from the seed itself.
    let abandon = "abandon ".repeat(11) + "about";
    let mut args = words("--allow-argv-secret bundle --network testnet --template bip84 --slot");
    args.push(format!("@0.phrase={abandon}"));
    let (rc, out, err) = run(&args);
    assert_eq!(rc, Some(0), "{err}");
    let mut args = words("restore --network testnet --format bip388");
    for card in cards(&out, "md1") {
        args.extend(["--md1".to_owned(), card.to_owned()]);
    }
    let (rc, out, err) = run(&args);
    assert_eq!(rc, Some(0), "{err}");
    let policy: serde_json::Value = serde_json::from_str(&out).unwrap();
    // The first phrase's key at m/84'/1'/0'.
    assert_eq!(
        policy["keys_info"],
        serde_json::json!(["[73c5da0a/84'/1'/0']tpubDC8msFGeGuwnKG9Upg7DM2b4DaRqg3CUZa5g8v2SRQ6K4NSkxUgd7HsL2XVWbVm39yBA4LAxysQAm397zwQSQoQgewGiYZqrA9DsP4zbQ1M"]),
        "{out}"
    );
}
