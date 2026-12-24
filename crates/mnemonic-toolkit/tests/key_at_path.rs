//! Test keys that agree with their paths. `bundle` refuses a key whose own
//! header contradicts the path it is given, and many older fixtures pair a key
//! with some other key's path. Only the header changes here: the public key and
//! the chain code stay, so every address and script stays too.

use bitcoin::base58;
use miniscript::descriptor::checksum::Engine;

/// Whether every `warning:` line in `stderr` is `import-wallet`'s line on a
/// path that the key's own header contradicts.
pub fn warns_only_of_paths(stderr: &str) -> bool {
    let mut warnings = stderr.lines().filter(|l| l.starts_with("warning:"));
    warnings.all(|l| l.contains("is not the path of this key"))
}

/// `xpub` with the header (depth, child number) of a key at `path`.
pub fn key_at(xpub: &str, path: &str) -> String {
    let steps: Vec<u32> = path
        .trim_start_matches("m/")
        .split('/')
        .map(|s| {
            let hardened = s.ends_with(['\'', 'h', 'H']);
            let n: u32 = s.trim_end_matches(['\'', 'h', 'H']).parse().unwrap();
            n | (u32::from(hardened) << 31)
        })
        .collect();
    let mut raw = base58::decode_check(xpub).unwrap();
    raw[4] = u8::try_from(steps.len()).unwrap();
    if raw[5..9] == [0; 4] {
        raw[5..9].copy_from_slice(&[1, 2, 3, 4]);
    }
    raw[9..13].copy_from_slice(&steps.last().unwrap().to_be_bytes());
    base58::encode_check(&raw)
}

/// `text` (a descriptor, or a wallet file) with [`key_at`] done for every
/// extended public key, at the path in the bracket before it or, with no
/// bracket, at `path`; and with each BIP-380 checksum made again.
pub fn keys_at_their_paths(text: &str, path: &str) -> String {
    let mut out = text.to_string();
    for (i, _) in text.match_indices("pub") {
        let Some(at) = i.checked_sub(1).filter(|at| text.is_char_boundary(*at)) else {
            continue;
        };
        let key = &text[at..];
        let end = key
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(key.len());
        if end < 100 {
            continue;
        }
        let bracket = text[..at]
            .strip_suffix(']')
            .and_then(|before| before.rsplit_once('['))
            .and_then(|(_, origin)| origin.split_once('/'));
        let own = bracket.map_or(path, |(_, own)| own);
        out = out.replace(&key[..end], &key_at(&key[..end], own));
    }
    let mut done = String::new();
    let mut rest = out.as_str();
    while let Some(hash) = rest.find('#') {
        let (before, after) = rest.split_at(hash);
        let start = before.rfind(['"', '\n']).map_or(0, |i| i + 1);
        let sum = after.get(1..9).unwrap_or_default();
        done.push_str(before);
        if before[start..].contains("pub") && sum.chars().all(|c| c.is_ascii_alphanumeric()) {
            let mut engine = Engine::new();
            engine.input(&before[start..]).unwrap();
            done.push_str(&format!("#{}", engine.checksum()));
            rest = &after[9..];
        } else {
            done.push('#');
            rest = &after[1..];
        }
    }
    done + rest
}
