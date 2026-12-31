//! The note for a wallet that nobody signed: whoever made or changed the text
//! chose every key, and wrote each `[fingerprint]` without proof.

use miniscript::{Descriptor, DescriptorPublicKey, ForEachKey};
use std::io::Write;

use crate::error::ToolkitError;

/// What to compare, and with whom. `thing` names what was given: a file or a
/// descriptor. `one_key` is the key of a wallet that has one, and `seed_gives_it`
/// says that the program derived that key from the reader's own seed. `None` when
/// the seed has proved all that the wallet holds: a plain wallet of that key. A
/// condition beside the key (a wait, a hash) no seed proves.
pub(crate) fn unsigned_note(
    thing: &str,
    one_key: Option<String>,
    seed_gives_it: bool,
    descriptor: &str,
    first_address: Option<String>,
) -> Option<String> {
    const FINGERPRINT: &str = ", and a [fingerprint] proves no key";
    const SEED: &str = ". The seed that you gave proves the key, not the rule";
    let rule = || format!("rule {}", rule_text(descriptor));
    let (known, compare, shown) = match one_key {
        Some(_) if seed_gives_it && is_plain_single_key(descriptor) => return None,
        Some(_) if seed_gives_it => (
            SEED,
            "the rule and the address with your own records",
            rule(),
        ),
        Some(key) if is_plain_single_key(descriptor) => (
            FINGERPRINT,
            "the whole key and the address with what your own signing device or seed gives",
            format!("key {key}"),
        ),
        Some(key) => (
            FINGERPRINT,
            "the rule, the whole key and the address with your own records",
            format!("{}, key {key}", rule()),
        ),
        None => (
            FINGERPRINT,
            "the rule, every whole key and the address with every other signer",
            rule(),
        ),
    };
    let address = address_text(first_address);
    Some(format!(
        "note: nothing in this {thing} proves who made it{known}. Compare {compare} before the \
         wallet receives coins: {shown}{address}"
    ))
}

/// The end of a note that asks for the address. One that cannot be computed (a
/// hardened step after the public key) is named, not left out in silence.
pub(crate) fn address_text(first_address: Option<String>) -> String {
    match first_address {
        Some(address) => format!(", first address {address}"),
        None => ". The first address could not be computed here: take it from your own signing \
                 device"
            .to_string(),
    }
}

/// `pkh`, `wpkh`, `sh(wpkh)` or `tr` of a key and nothing beside it. A text that
/// does not parse is not known to be one.
fn is_plain_single_key(descriptor: &str) -> bool {
    use miniscript::descriptor::ShInner;
    match parsed(descriptor) {
        Some(Descriptor::Pkh(_) | Descriptor::Wpkh(_)) => true,
        Some(Descriptor::Sh(sh)) => matches!(sh.as_inner(), ShInner::Wpkh(_)),
        Some(Descriptor::Tr(tr)) => tr.tap_tree().is_none(),
        _ => false,
    }
}

fn parsed(descriptor: &str) -> Option<Descriptor<DescriptorPublicKey>> {
    let body = descriptor.split('#').next().unwrap_or(descriptor);
    let neutral = crate::wallet_import::pipeline::with_neutral_keys(body);
    let expanded = crate::parse_descriptor::expand_literal_double_star(&neutral);
    crate::parse_descriptor::parse_descriptor_lenient(expanded.as_ref()).ok()
}

/// The note for a wallet known by its descriptor with the keys in it.
/// `seed_gives_the_key`: as in [`unsigned_note`], for a wallet of one key.
pub(crate) fn show_for_descriptor<E: Write>(
    thing: &str,
    descriptor: &str,
    seed_gives_the_key: bool,
    network: bitcoin::Network,
    stderr: &mut E,
) -> Result<(), ToolkitError> {
    let parsed = parsed(descriptor);
    let one_key = parsed.as_ref().and_then(only_key);
    let address = parsed
        .as_ref()
        .and_then(|d| crate::derive_address::derive_first_address(d, network).ok());
    match unsigned_note(thing, one_key, seed_gives_the_key, descriptor, address) {
        Some(note) => writeln!(stderr, "{note}").map_err(ToolkitError::Io),
        None => Ok(()),
    }
}

/// The key of a descriptor that has one, wherever it stands. The internal key
/// that nobody can spend with is not a key of the wallet.
fn only_key(descriptor: &Descriptor<DescriptorPublicKey>) -> Option<String> {
    let mut keys = std::collections::BTreeSet::new();
    descriptor.for_each_key(|k| {
        let key = match k {
            DescriptorPublicKey::Single(k) => match &k.key {
                miniscript::descriptor::SinglePubKey::FullKey(k) => k.to_string(),
                miniscript::descriptor::SinglePubKey::XOnly(k) => k.to_string(),
            },
            DescriptorPublicKey::XPub(k) => k.xkey.to_string(),
            DescriptorPublicKey::MultiXPub(k) => k.xkey.to_string(),
        };
        if key != crate::cost::NUMS_XONLY_HEX {
            keys.insert(key);
        }
        true
    });
    match keys.len() {
        1 => keys.pop_first(),
        _ => None,
    }
}

/// The descriptor with its keys written `@0[fingerprint]`, `@1[fingerprint]`, … in
/// their order. The fingerprint says whose key stands where, and shows a signer
/// who has more than one place.
pub(crate) fn rule_text(descriptor: &str) -> String {
    let body = descriptor.split('#').next().unwrap_or(descriptor);
    match crate::wallet_import::pipeline::concrete_keys_to_placeholders(body) {
        Ok((placeholders, ..)) => {
            static ORIGIN: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
            let origin = ORIGIN.get_or_init(|| {
                regex::Regex::new(r"(@\d+\[[0-9a-fA-F]{8})[^\]]*\]").expect("origin regex is fixed")
            });
            origin.replace_all(&placeholders, "$1]").into_owned()
        }
        Err(_) => body.to_string(),
    }
}
