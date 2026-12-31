//! The short form of an origin path (`design/SPEC_mk_v0_1.md` §3.5, Cases C
//! and D): one byte for a default path, else an indicator and the account
//! number. The tables below are written out here, apart from the library's, so
//! that an exchanged indicator is seen.

use std::str::FromStr;

use bitcoin::NetworkKind;
use bitcoin::bip32::{ChainCode, ChildNumber, DerivationPath, Fingerprint, Xpub};
use bitcoin::secp256k1::{PublicKey, Secp256k1, SecretKey};
use mk_codec::bytecode::{
    ACCOUNT_PATHS, STANDARD_PATHS, decode_path, encode_bytecode, encode_path, encode_short_path,
    lookup_path, lookup_short_indicator,
};
use mk_codec::test_vectors::V0_1_JSON;
use mk_codec::test_vectors::csid_ext::CSID_EXT_JSON;
use mk_codec::{Error, KeyCard, decode, encode, encode_with_chunk_set_id};
use serde_json::Value;

/// The one-byte indicators, as `(indicator, path)`.
fn one_byte_table() -> Vec<(u8, String)> {
    let mut table: Vec<(u8, String)> = [
        (0x08, "m/48'/0'/0'/3'"),
        (0x0a, "m/270028'/0'/0'/0'"),
        (0x0b, "m/270028'/0'/0'/1'"),
        (0x18, "m/48'/1'/0'/3'"),
        (0x1a, "m/270028'/1'/0'/0'"),
        (0x1b, "m/270028'/1'/0'/1'"),
    ]
    .map(|(b, p)| (b, p.to_string()))
    .to_vec();
    for seat in 0..32u8 {
        table.push((0x40 + seat, format!("m/270028'/0'/{seat}'")));
        table.push((0x60 + seat, format!("m/270028'/1'/{seat}'")));
    }
    table
}

/// The rows with an account number, as `(indicator, path before A, path after A)`.
const ACCOUNT_TABLE: [(u8, &str, &str); 22] = [
    (0x21, "m/44'/0'", ""),
    (0x22, "m/49'/0'", ""),
    (0x23, "m/84'/0'", ""),
    (0x24, "m/86'/0'", ""),
    (0x25, "m/48'/0'", "/2'"),
    (0x26, "m/48'/0'", "/1'"),
    (0x27, "m/87'/0'", ""),
    (0x28, "m/48'/0'", "/3'"),
    (0x29, "m/270028'/0'", ""),
    (0x2a, "m/270028'/0'", "/0'"),
    (0x2b, "m/270028'/0'", "/1'"),
    (0x31, "m/44'/1'", ""),
    (0x32, "m/49'/1'", ""),
    (0x33, "m/84'/1'", ""),
    (0x34, "m/86'/1'", ""),
    (0x35, "m/48'/1'", "/2'"),
    (0x36, "m/48'/1'", "/1'"),
    (0x37, "m/87'/1'", ""),
    (0x38, "m/48'/1'", "/3'"),
    (0x39, "m/270028'/1'", ""),
    (0x3a, "m/270028'/1'", "/0'"),
    (0x3b, "m/270028'/1'", "/1'"),
];

fn path(text: &str) -> DerivationPath {
    DerivationPath::from_str(text).unwrap()
}

/// Read a path field and require that no byte is left.
fn read(bytes: &[u8]) -> Result<DerivationPath, Error> {
    let mut cur = bytes;
    let path = decode_path(&mut cur)?;
    assert!(cur.is_empty(), "{bytes:02x?}: bytes left over: {cur:02x?}");
    Ok(path)
}

fn leb128(mut value: u32) -> Vec<u8> {
    let mut out = Vec::new();
    while value > 0x7F {
        out.push((value & 0x7F) as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
    out
}

/// A card at `at` with a key that fits it.
fn card_at(at: &str) -> KeyCard {
    let origin_path = path(at);
    let secp = Secp256k1::new();
    let secret = SecretKey::from_slice(&[7u8; 32]).unwrap();
    let steps: Vec<ChildNumber> = origin_path.into_iter().copied().collect();
    let xpub = Xpub {
        network: NetworkKind::Test,
        depth: steps.len() as u8,
        parent_fingerprint: if steps.is_empty() {
            Fingerprint::from([0u8; 4])
        } else {
            Fingerprint::from([0xAA, 0xBB, 0xCC, 0xDD])
        },
        child_number: steps
            .last()
            .copied()
            .unwrap_or(ChildNumber::Normal { index: 0 }),
        public_key: PublicKey::from_secret_key(&secp, &secret),
        chain_code: ChainCode::from([0x55u8; 32]),
    };
    KeyCard::new(vec![[0x7c, 0xb2, 0x7e, 0xbf]], None, origin_path, xpub)
}

struct Example {
    name: &'static str,
    path: &'static str,
    xpub: &'static str,
    path_bytes: &'static [u8],
    set_id: u32,
    strings: &'static [&'static str],
}

const E1_LONG: [&str; 3] = [
    "mk1ppsdv9zqpcqhevn7haeutks2lcztpqyqsqygrqyqsqygpqyqsqyg8qyqsqyqgdv8e7avzjpe5atps4cfpcj6s2kca4q7g3p5gcrlyd58fxuw",
    "mk1ppsdv9zplesunlrnjptll5nqh65de99r8uezm0qrnv8x7mq3tu7rcgtc58kcfymtdkgfdkfztzyakqdlvrkhdmcg3gccxxwjx4y6jnqnjy3k",
    "mk1ppsdv9zztp0pcf66ts4cllgxt9",
];

const EXAMPLES: [Example; 8] = [
    Example {
        name: "E1",
        path: "m/48'/1'/0'/3'",
        xpub: "tpubDFH9dgzveyD94P86sEzUzWtd2wxFkUoK78rSBqSWyXNuFq46dy4HbPTEZEP4fbSY4L5Vb2LFnm23JeGQppq5SPcPDNuHZU3JQwMSFXLdudh",
        path_bytes: &[0x18],
        set_id: 0xe9904,
        strings: &[
            "mk1ppaxgypqpcqhevn7haeutks2rqzrtp70htq5swd82cv9wzgwyk5z4k8dg8j0ucwfl3eeq4ll6fsta2xujj3n7v3dhspekjm8q0vcqtpzjzyt",
            "mk1ppaxgypppehkcy2l8s7zz79pakzfx6mdjztdjgjc38dsr0mqa4mw7zy2x85eqnut84rlx9jkwczqc",
        ],
    },
    Example {
        name: "E2",
        path: "m/270028'/1'/2'",
        xpub: "tpubDCmd3DF5NCwVZuRHo7Rc3SpV3PCYVFgkESKQcvA596qyxUFm1tqYSj33WNoN7AiXguFjQQqHTBVNyupRT4gf2HJLbdVSsqnMy9wkvbyzzjN",
        path_bytes: &[0x62],
        set_id: 0x25c53,
        strings: &[
            "mk1ppyhznpqpcqhevn7haeutks2vgzrtp70v43adwktu8q706npzrp2wynw9t9w9ve0pxqf9m7ky7lc8y8xxjdufn7eagpzqa4zk3tp2um3xvvq",
            "mk1ppyhznppxcag9lc97athxf3pzg2p8jz72g3fuuhsdn5pkrlgsw746cl5muju2v94few9nv6fxg78y",
        ],
    },
    Example {
        name: "E3",
        path: "m/48'/1'/1'/2'",
        xpub: "tpubDEYM1BmQ5rp2PWKvCgvQxNeUrEv8gu5819xRdmu6S23fYpS8x2icwAeoVaBTLyN3fGWJQcWoaiKMduTXWKtG9bXNpVrZPRF7XVxrANtAEcR",
        path_bytes: &[0x35, 0x01],
        set_id: 0xbf3aa,
        strings: &[
            "mk1pphua2pqpcqhevn7haeutks2x5qsgdv8eat9julfecdn7k23zsqzp08rxv5j2x8wj78337c4h6uca4dfkqn4rp8dqu9sytkwx73t92wkd4jl",
            "mk1pphua2ppkujtcjmpq3qjhtke63865crkay8cyg828daxw9l3k2hq009tstnm7w40xce3p33wqycs0em",
        ],
    },
    Example {
        name: "E4",
        path: "m/270028'/1'/33'",
        xpub: "tpubDCmd3DF5NCwWvYgoVo2GuuNqVrz8ZQVBmt1tL6LJ1TMpF3j4zYisxpxXDoeNHnKm4bYWxcovxVGeAtKs1TrErKZcTuPZe18WsLqQg7PUoAX",
        path_bytes: &[0x39, 0x21],
        set_id: 0x748b1,
        strings: &[
            "mk1ppwj93pqpcqhevn7haeutks28yssgdv8eajk84465mwl2uhrg0xukr23xukaqr3yh3ek0una2sy7t2tmpp29lrs76musy7pq0xz4vsnffpsc",
            "mk1ppwj93ppmqev6m24s05weukpvd2h28h6p3qaetll5avfu92xuqjjz9uw5rkhfzcjfsazrxcql5dzu4v",
        ],
    },
    Example {
        name: "E5",
        path: "m/270028'/1'/0'/0'",
        xpub: "tpubDEtkqZFUcdLHkxLkCqC6ZkJEMEP3QHYbTS6FzsthPVgFrnu6Cs3VEbCGP48reVDprWVhbcugwRddXKxURkGZ7GgUP2Y2qaruis3ti96omhZ",
        path_bytes: &[0x1a],
        set_id: 0xef86b,
        strings: &[
            "mk1ppa7rtpqpcqhevn7haeutks2rgzrtp70scarux82y9ygq8ut5h4glknagmlpdwyyquqnpspsfpjgjyju3vu7fml7lypejlf89q9jagetzxvr",
            "mk1ppa7rtpp02czz0uzf7a5uaf9j7udm96mppvz5z0xarzl20j2cxly9lqxx8hcdwy6ljhm45rwjjk4y",
        ],
    },
    Example {
        name: "E6",
        path: "m/270028'/1'/8'/0'",
        xpub: "tpubDEzibMDACfDD19zn67GpPseQCM9z4pWQkhY4Lg16Lh522oyZS8fvcbfsmpHXETraxh8gunoiyFZb4ZNv46ELKmhCRjuxGMQtCUMb1WPe8GR",
        path_bytes: &[0x3a, 0x08],
        set_id: 0xd1f66,
        strings: &[
            "mk1pp68mxpqpcqhevn7haeutks28gyqgdv8e72rvqwssu7weapl0ukwhd4d82rw9rm7v2y509mjy7vjvj4krya06xxqpjwqy03y2eualrm7hg8q",
            "mk1pp68mxppjxyz3qxvr773cdpq8380u8vv8vvdwhsl07zct5q2nudw9xwzkkudran0pgzu2pvpm4qvwwk",
        ],
    },
    Example {
        name: "E7",
        path: "m/84'/1'/200'",
        xpub: "tpubDC8msFGeGuww7mqxd6znkCEW1MJBhtBZ4MSxsXEMyPx1YvMPvKwFVwpUCpQn7t1ifrrRgXQa99cLbWHBz8XR95XohGTFKwNDjSRZNoYNDGS",
        path_bytes: &[0x33, 0xc8, 0x01],
        set_id: 0xdb03c,
        strings: &[
            "mk1ppmvpupqpcqhevn7haeutks2x0yqzpp4sl8saa9347yn25702kp6n6syehvd9za4tnm8k47yzza5v4zrhdn2gjenxs43k7wq2kvyk7d66a0m",
            "mk1ppmvpuppq2yn396ha9x5v6z2sg8dj2mphxvxf68m39dkvdyehqndzexv52xwpkcressss372c0cg6t6ux",
        ],
    },
    Example {
        name: "E8",
        path: "m/48'/0'/0'/3'",
        xpub: "xpub6DkFAXWQ2dHxr7LX1ByDVebj6u3C5KSKTVXWkiVKb3tdYfh9t7FhXzvUVSxNSikoVTRb2bGjvYoW8PqYBReMeswi3megtqDwRCeVs3vxMeH",
        path_bytes: &[0x08],
        set_id: 0x9905b,
        strings: &[
            "mk1ppnyzmpqpcqhevn7haeutks2pqzg3vs7rnefw938kc27mzhsme0tj0emujwme0w4xn65eg5g7fttuc4uyp0u8se3lqpev2pf2p3hq5jlm20q",
            "mk1ppnyzmppx9fn0d4jnuw7trxprw9qc4yl7vvxugp0av5mc5nppyd7f7vmyxvstw5jg68x9dfgacfsn",
        ],
    },
];

#[test]
fn short_path_examples() {
    for e in &EXAMPLES {
        let mut card = KeyCard::new(
            vec![[0x7c, 0xb2, 0x7e, 0xbf]],
            Some(Fingerprint::from([0x73, 0xc5, 0xda, 0x0a])),
            path(e.path),
            Xpub::from_str(e.xpub).unwrap(),
        );
        card.short_path = true;

        let strings = encode(&card).unwrap_or_else(|err| panic!("{}: {err}", e.name));
        assert_eq!(strings, e.strings, "{}", e.name);

        // header, count of ties, tie, fingerprint; then the path.
        let content = encode_bytecode(&card).unwrap();
        assert_eq!(
            &content[10..10 + e.path_bytes.len()],
            e.path_bytes,
            "{}",
            e.name
        );
        assert_eq!(
            mk_codec::derive_chunk_set_id(&content),
            e.set_id,
            "{}",
            e.name
        );

        assert_eq!(decode(e.strings).unwrap(), card, "{}", e.name);
    }
}

#[test]
fn one_byte_paths() {
    let table = one_byte_table();
    assert_eq!(table.len(), 70);
    for b in 0..=255u8 {
        let want = table.iter().find(|row| row.0 == b).map(|row| path(&row.1));
        assert_eq!(lookup_short_indicator(b), want, "0x{b:02x}");
        let Some(at) = want else { continue };
        assert_eq!(encode_short_path(&at), Some(vec![b]), "0x{b:02x}");
        assert_eq!(read(&[b]).unwrap(), at, "0x{b:02x}");
        assert_eq!(lookup_path(&at), None, "0x{b:02x}");
        let written_out = encode_path(&at).unwrap();
        assert_eq!(written_out[0], 0xFE, "0x{b:02x}");
        assert_eq!(read(&written_out).unwrap(), at, "0x{b:02x}");
    }
}

#[test]
fn account_paths() {
    let accounts: Vec<u32> = (0..300)
        .chain([
            16383, 16384, 2097151, 2097152, 268435455, 268435456, 2147483647,
        ])
        .collect();
    let one_byte = one_byte_table();
    let (mut all, mut refused) = (0, 0);
    for (indicator, before, after) in ACCOUNT_TABLE {
        for &account in &accounts {
            all += 1;
            let text = format!("{before}/{account}'{after}");
            let at = path(&text);
            let mut long_way = vec![indicator];
            long_way.extend(leb128(account));
            // The one byte of this path, in today's table or among the short ones.
            let has = lookup_path(&at).or_else(|| {
                one_byte
                    .iter()
                    .find(|row| path(&row.1) == at)
                    .map(|row| row.0)
            });
            match has {
                Some(byte) => {
                    refused += 1;
                    let want = lookup_path(&at).is_none().then(|| vec![byte]);
                    assert_eq!(encode_short_path(&at), want, "{text}");
                    let err = read(&long_way).expect_err(&text);
                    assert_eq!(err.name(), "InvalidPathComponent", "{text}");
                    assert_eq!(
                        err.to_string(),
                        format!(
                            "invalid path component: the path is written with an account number, \
                             but the table has it as 0x{byte:02x}"
                        ),
                        "{text}"
                    );
                }
                None => {
                    assert_eq!(encode_short_path(&at), Some(long_way.clone()), "{text}");
                    assert_eq!(read(&long_way).unwrap(), at, "{text}");
                }
            }
            if lookup_path(&at).is_none() {
                assert_eq!(read(&encode_path(&at).unwrap()).unwrap(), at, "{text}");
            }
        }
    }
    assert_eq!((all, refused), (6754, 84));
}

#[test]
fn short_path_refusals() {
    let table_has = |byte: &str| {
        format!(
            "invalid path component: the path is written with an account number, but the table \
             has it as {byte}"
        )
    };
    let cases: [(&[u8], String, &str); 12] = [
        (&[0x23, 0x00], table_has("0x03"), "InvalidPathComponent"),
        (&[0x28, 0x00], table_has("0x08"), "InvalidPathComponent"),
        (&[0x39, 0x1f], table_has("0x7f"), "InvalidPathComponent"),
        (
            &[0x23, 0x80, 0x80, 0x80, 0x80, 0x08],
            "invalid path component: account number 2147483648 is out of the BIP 32 range 0..2^31"
                .to_string(),
            "InvalidPathComponent",
        ),
        (
            &[0x23, 0x81, 0x00],
            "invalid path component: LEB128 number with a needless zero byte".to_string(),
            "InvalidPathComponent",
        ),
        (
            &[0x23, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01],
            "invalid path component: LEB128 overflow at shift 35".to_string(),
            "InvalidPathComponent",
        ),
        (
            &[0x23, 0xff, 0xff, 0xff, 0xff, 0x1f],
            "invalid path component: LEB128 value 8589934591 > u32::MAX".to_string(),
            "InvalidPathComponent",
        ),
        (
            &[0x2c, 0x01],
            "invalid path indicator byte: 0x2c".to_string(),
            "InvalidPathIndicator",
        ),
        (
            &[0x09],
            "invalid path indicator byte: 0x09".to_string(),
            "InvalidPathIndicator",
        ),
        (
            &[0x23],
            "unexpected end of bytecode".to_string(),
            "UnexpectedEnd",
        ),
        (
            &[0x23, 0x80],
            "unexpected end of bytecode".to_string(),
            "UnexpectedEnd",
        ),
        // The number is read before its range is looked at.
        (
            &[0x23, 0x80, 0x80, 0x80, 0x80, 0x88, 0x00],
            "invalid path component: LEB128 overflow at shift 35".to_string(),
            "InvalidPathComponent",
        ),
    ];
    for (bytes, text, name) in cases {
        let mut cur = bytes;
        let err = decode_path(&mut cur).expect_err(&format!("{bytes:02x?} was read"));
        assert_eq!(err.to_string(), text, "{bytes:02x?}");
        assert_eq!(err.name(), name, "{bytes:02x?}");
    }
}

#[test]
fn short_path_none() {
    for at in [
        "m",
        "m/45'/0",
        "m/84'/2'/1'",
        "m/84'/1'/1",
        "m/48'/1'/1'",
        "m/48'/1'/1'/4'",
        "m/270028'/1'/8'/2'",
        "m/84'/1'/1'/0'",
        "m/270028/1/0",
        "m/48'/1'/0'/3",
    ] {
        assert_eq!(encode_short_path(&path(at)), None, "{at}");
        let mut card = card_at(at);
        card.validate().unwrap_or_else(|e| panic!("{at}: {e}"));
        card.short_path = true;
        assert!(matches!(encode(&card), Err(Error::NoShortPath)), "{at}");
        assert!(matches!(card.validate(), Err(Error::NoShortPath)), "{at}");
    }
}

#[test]
fn standard_paths_did_not_grow() {
    let one_byte: Vec<u8> = (0..=255u8)
        .filter(|b| lookup_short_indicator(*b).is_some())
        .collect();
    assert_eq!(STANDARD_PATHS.len(), 14);
    assert_eq!(one_byte.len(), 70);
    assert_eq!(ACCOUNT_PATHS.len(), 22);

    let mut used: Vec<u8> = STANDARD_PATHS.iter().map(|row| row.0).collect();
    used.extend(&one_byte);
    used.extend(ACCOUNT_PATHS.iter().map(|row| row.0));
    used.sort_unstable();
    let all = used.len();
    used.dedup();
    assert_eq!(used.len(), all, "a byte stands in two tables");
    assert!(!used.contains(&0xFE));

    let mut reserved = 0;
    for b in (0..=255u8).filter(|b| *b != 0xFE && !used.contains(b)) {
        reserved += 1;
        let err = read(&[b]).expect_err("a reserved byte was read");
        assert_eq!(err.name(), "InvalidPathIndicator", "0x{b:02x}");
        assert_eq!(
            err.to_string(),
            format!("invalid path indicator byte: 0x{b:02x}")
        );
    }
    assert_eq!(reserved, 149);

    let doc: Value = serde_json::from_str(CSID_EXT_JSON).unwrap();
    let rows = |prefix: &str| {
        doc["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["name"].as_str().unwrap().starts_with(prefix))
            .count()
    };
    assert_eq!((rows("SP"), rows("SB"), rows("SH")), (14, 10, 22));
}

#[test]
fn existing_long_cards_are_read() {
    let card = decode(&E1_LONG).unwrap();
    assert!(!card.short_path);
    assert_eq!(card.origin_path, path("m/48'/1'/0'/3'"));
    assert_eq!(encode(&card).unwrap(), E1_LONG);

    let doc: Value = serde_json::from_str(V0_1_JSON).unwrap();
    let v26 = doc["vectors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["name"] == "V26_bip48_taproot_testnet_long_path")
        .expect("V26 in the corpus");
    let strings: Vec<&str> = v26["expected"]["strings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect();
    let card = decode(&strings).unwrap();
    assert!(!card.short_path);
    assert_eq!(card.origin_path, path("m/48'/1'/0'/3'"));
    let set_id = u32::try_from(v26["input"]["chunk_set_id"].as_u64().unwrap()).unwrap();
    assert_eq!(encode_with_chunk_set_id(&card, set_id).unwrap(), strings);
}
