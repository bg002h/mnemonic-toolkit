//! The note for a wallet that nobody signed: whoever made or changed the text
//! chose every key, and wrote each `[fingerprint]` without proof.

use miniscript::{Descriptor, DescriptorPublicKey, ForEachKey};
use std::io::Write;

use crate::error::ToolkitError;

/// What to compare, and with whom. `thing` names what was given: a file or a
/// descriptor. `one_key` is the key of a wallet that has one.
pub(crate) fn unsigned_note(
    thing: &str,
    one_key: Option<String>,
    descriptor: &str,
    first_address: Option<String>,
) -> String {
    let (compare, shown) = match one_key {
        Some(key) => (
            "the whole key and the address with what your own signing device or seed gives",
            format!("key {key}"),
        ),
        None => (
            "the rule, every whole key and the address with every other signer",
            format!("rule {}", rule_text(descriptor)),
        ),
    };
    let address = first_address.map_or(String::new(), |a| format!(", first address {a}"));
    format!(
        "note: nothing in this {thing} proves who made it, and a [fingerprint] proves no key. \
         Compare {compare} before the wallet receives coins: {shown}{address}"
    )
}

/// The note for a wallet known by its descriptor with the keys in it.
pub(crate) fn show_for_descriptor<E: Write>(
    thing: &str,
    descriptor: &str,
    network: bitcoin::Network,
    stderr: &mut E,
) -> Result<(), ToolkitError> {
    let expanded = crate::parse_descriptor::expand_literal_double_star(descriptor);
    let parsed = crate::parse_descriptor::parse_descriptor_lenient(expanded.as_ref()).ok();
    let one_key = parsed.as_ref().and_then(only_key);
    let address = parsed
        .as_ref()
        .and_then(|d| crate::derive_address::derive_first_address(d, network).ok());
    let note = unsigned_note(thing, one_key, descriptor, address);
    writeln!(stderr, "{note}").map_err(ToolkitError::Io)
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
